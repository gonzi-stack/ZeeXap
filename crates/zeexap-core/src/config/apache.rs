use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::fsutil;
use crate::layout::{AppPaths, StackLayout};

use super::{replace_tokens, to_unix, ServicePorts};

const TEMPLATE: &str = include_str!("../../templates/httpd.conf.tmpl");

const KNOWN_MODULES: [(&str, &str); 24] = [
    ("mod_authn_core.so", "authn_core_module"),
    ("mod_authn_file.so", "authn_file_module"),
    ("mod_authz_core.so", "authz_core_module"),
    ("mod_authz_host.so", "authz_host_module"),
    ("mod_authz_user.so", "authz_user_module"),
    ("mod_auth_basic.so", "auth_basic_module"),
    ("mod_access_compat.so", "access_compat_module"),
    ("mod_dir.so", "dir_module"),
    ("mod_mime.so", "mime_module"),
    ("mod_log_config.so", "log_config_module"),
    ("mod_alias.so", "alias_module"),
    ("mod_autoindex.so", "autoindex_module"),
    ("mod_rewrite.so", "rewrite_module"),
    ("mod_proxy.so", "proxy_module"),
    ("mod_proxy_fcgi.so", "proxy_fcgi_module"),
    ("mod_fcgid.so", "fcgid_module"),
    ("mod_env.so", "env_module"),
    ("mod_setenvif.so", "setenvif_module"),
    ("mod_filter.so", "filter_module"),
    ("mod_deflate.so", "deflate_module"),
    ("mod_headers.so", "headers_module"),
    ("mod_expires.so", "expires_module"),
    ("mod_actions.so", "actions_module"),
    ("mod_negotiation.so", "negotiation_module"),
];

const PROXY_HANDLER: &str = r#"<IfModule proxy_fcgi_module>
    ProxyTimeout 300
    {{PHPMYADMIN_FCGI}}
    ProxyPassMatch "^/(.*\.php(/.*)?)$" "fcgi://127.0.0.1:{{PHP_PORT}}/{{DOCROOT}}/$1"
</IfModule>
"#;

const FCGID_HANDLER: &str = r#"<IfModule fcgid_module>
    FcgidIOTimeout 300
    FcgidBusyTimeout 300
    FcgidInitialEnv PHPRC "{{CONF_DIR}}"
    <FilesMatch "\.php$">
        SetHandler fcgid-script
    </FilesMatch>
    FcgidWrapper "{{PHP_CGI}}" .php
</IfModule>
"#;

const DISABLED_HANDLER: &str = r#"<IfModule proxy_fcgi_module>
    <FilesMatch "\.php$">
        SetHandler none
    </FilesMatch>
</IfModule>
"#;

const PHPMYADMIN_BLOCK: &str = r#"<IfModule alias_module>
    Alias /phpmyadmin "{{PHPMYADMIN_DIR}}"
    <Directory "{{PHPMYADMIN_DIR}}">
        Options Indexes FollowSymLinks
        AllowOverride All
        Require all granted
    </Directory>
</IfModule>
"#;

pub fn render(paths: &AppPaths, stack: &StackLayout, ports: ServicePorts) -> Result<PathBuf> {
    let conf_dir = paths.conf_dir();
    fsutil::ensure_dir(&conf_dir)?;
    fsutil::ensure_dir(&conf_dir.join("extra"))?;

    let document_root = stack.apache_document_root();
    fsutil::ensure_dir(&document_root)?;

    let log_dir = paths.logs_dir();
    fsutil::ensure_dir(&log_dir)?;

    let content = replace_tokens(
        TEMPLATE,
        &[
            ("APACHE_ROOT", to_unix(&stack.apache_root)),
            ("CONF_DIR", to_unix(&conf_dir)),
            ("LISTEN", format!("127.0.0.1:{}", ports.http)),
            ("SERVER_NAME", format!("localhost:{}", ports.http)),
            ("DOCROOT", to_unix(&document_root)),
            ("ERROR_LOG", to_unix(&log_dir.join("apache-error.log"))),
            ("ACCESS_LOG", to_unix(&log_dir.join("apache-access.log"))),
            ("PID_FILE", to_unix(&paths.run_dir().join("httpd.pid"))),
            ("MODULES_BLOCK", modules_block(stack)),
            ("MIME_TYPES_BLOCK", mime_types_block(stack)),
            (
                "PHP_HANDLER",
                php_handler(stack, &conf_dir, &document_root, ports),
            ),
            ("PHPMYADMIN_ALIAS", phpmyadmin_alias(stack)),
        ],
    );

    let target = conf_dir.join("httpd.conf");
    fsutil::atomic_write(&target, &content)?;
    Ok(target)
}

fn modules_block(stack: &StackLayout) -> String {
    let mut block = String::new();
    for (file, identifier) in KNOWN_MODULES {
        let path = stack.apache_modules.join(file);
        if !path.is_file() {
            continue;
        }

        block.push_str(&format!("LoadModule {identifier} \"{}\"\n", to_unix(&path)));
    }

    block
}

fn mime_types_block(stack: &StackLayout) -> String {
    let path = stack.apache_root.join("conf").join("mime.types");
    if !path.is_file() {
        return String::new();
    }

    format!("TypesConfig \"{}\"\n", to_unix(&path))
}

const MODULE_HANDLER: &str = r#"{{PHP_LOAD_FILES}}
LoadModule php_module "{{PHP_MODULE}}"

<IfModule php_module>
    PHPINIDir "{{CONF_DIR}}"
    <FilesMatch "\.php$">
        SetHandler application/x-httpd-php
    </FilesMatch>
    <FilesMatch "\.phps$">
        SetHandler application/x-httpd-php-source
    </FilesMatch>
    AddType text/html .php .phps
</IfModule>
"#;

fn php_handler(
    stack: &StackLayout,
    conf_dir: &Path,
    document_root: &Path,
    ports: ServicePorts,
) -> String {
    if stack.php_module.is_some() {
        return php_module_handler(stack, conf_dir);
    }

    let php_cgi = match stack.php_exe.as_ref() {
        Some(exe) => to_unix(exe),
        None => return DISABLED_HANDLER.to_string(),
    };

    if !has_module(stack, "mod_proxy_fcgi.so") {
        return replace_tokens(
            FCGID_HANDLER,
            &[("PHP_CGI", php_cgi), ("CONF_DIR", to_unix(conf_dir))],
        );
    }

    replace_tokens(
        PROXY_HANDLER,
        &[
            ("PHP_PORT", ports.php.to_string()),
            ("DOCROOT", to_unix(document_root)),
            ("PHPMYADMIN_FCGI", phpmyadmin_rule(stack, ports)),
        ],
    )
}

fn php_module_handler(stack: &StackLayout, conf_dir: &Path) -> String {
    let module = match stack.php_module.as_ref() {
        Some(module) => module,
        None => return DISABLED_HANDLER.to_string(),
    };

    let load_files = module
        .load_files
        .iter()
        .map(|path| format!("LoadFile \"{}\"\n", to_unix(path)))
        .collect::<String>();

    replace_tokens(
        MODULE_HANDLER,
        &[
            ("PHP_LOAD_FILES", load_files.trim_end().to_string()),
            ("PHP_MODULE", to_unix(&module.module_dll)),
            ("CONF_DIR", to_unix(conf_dir)),
        ],
    )
}

fn phpmyadmin_rule(stack: &StackLayout, ports: ServicePorts) -> String {
    let directory = match stack.phpmyadmin.as_ref() {
        Some(directory) => to_unix(directory),
        None => return String::new(),
    };

    format!(
        "    ProxyPassMatch \"^/phpmyadmin/(.*\\.php(/.*)?)$\" \"fcgi://127.0.0.1:{}/{}/$1\"",
        ports.php, directory
    )
}

fn has_module(stack: &StackLayout, module_file: &str) -> bool {
    stack.apache_modules.join(module_file).is_file()
}

fn phpmyadmin_alias(stack: &StackLayout) -> String {
    let directory = match stack.phpmyadmin.as_ref() {
        Some(directory) => directory,
        None => return String::new(),
    };

    replace_tokens(PHPMYADMIN_BLOCK, &[("PHPMYADMIN_DIR", to_unix(directory))])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_replacement_is_exact() {
        let rendered = replace_tokens("Listen {{PORT}}\n", &[("PORT", String::from("8080"))]);
        assert_eq!(rendered, "Listen 8080\n");
    }

    #[test]
    fn disabled_handler_has_no_placeholders() {
        assert!(!DISABLED_HANDLER.contains("{{"));
    }

    #[test]
    fn module_identifiers_match_files() {
        for (file, identifier) in KNOWN_MODULES {
            assert!(file.starts_with("mod_"));
            assert!(identifier.ends_with("_module"));
        }
    }
}
