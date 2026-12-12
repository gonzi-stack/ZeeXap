use std::path::Path;

use crate::error::{Result, ZeexapError};
use crate::fsutil;
use crate::layout::StackLayout;

use super::ConnectionStore;

const BEGIN_MARK: &str = "/* zeexap:begin */";
const END_MARK: &str = "/* zeexap:end */";
const BACKUP_SUFFIX: &str = ".zeexap-backup";

pub fn config_path(stack: &StackLayout) -> Option<std::path::PathBuf> {
    let admin = stack.phpmyadmin.as_ref()?;
    let config = admin.join("config.inc.php");

    if config.is_file() {
        return Some(config);
    }

    None
}

pub fn apply(stack: &StackLayout, store: &ConnectionStore) -> Result<()> {
    let config = match config_path(stack) {
        Some(path) => path,
        None => return Ok(()),
    };

    let original = fsutil::read_text(&config)?;
    let backup = backup_path(&config);

    if !backup.is_file() {
        fsutil::atomic_write(&backup, &original)?;
    }

    let clean = strip_block(&original);

    if store.remote_for(stack).is_empty() {
        return match clean == original {
            true => Ok(()),
            false => fsutil::atomic_write(&config, &clean),
        };
    }

    let block = render_block(store, stack);
    let content = match clean.trim_end().ends_with("?>") {
        true => replace_closing_tag(&clean, &block),
        false => format!("{}\n{}\n", clean.trim_end(), block),
    };

    fsutil::atomic_write(&config, &content)
}

fn backup_path(config: &Path) -> std::path::PathBuf {
    let name = match config.file_name() {
        Some(name) => format!("{}{BACKUP_SUFFIX}", name.to_string_lossy()),
        None => format!("config.inc.php{BACKUP_SUFFIX}"),
    };

    config.with_file_name(name)
}

fn strip_block(text: &str) -> String {
    let start = match text.find(BEGIN_MARK) {
        Some(index) => index,
        None => return text.to_string(),
    };

    let end = match text.find(END_MARK) {
        Some(index) => index + END_MARK.len(),
        None => return text.to_string(),
    };

    let mut cleaned = String::new();
    cleaned.push_str(&text[..start]);
    cleaned.push_str(&text[end..]);
    cleaned
}

fn replace_closing_tag(text: &str, block: &str) -> String {
    let position = match text.rfind("?>") {
        Some(index) => index,
        None => return format!("{}\n{}\n", text.trim_end(), block),
    };

    let mut result = String::new();
    result.push_str(&text[..position]);
    result.push_str(&format!("{block}\n"));
    result.push_str(&text[position..]);
    result
}

fn render_block(store: &ConnectionStore, stack: &StackLayout) -> String {
    let mut block = String::new();
    block.push_str(BEGIN_MARK);
    block.push('\n');

    for connection in store.remote_for(stack) {
        block.push_str(&format!(
            "$i++;\n$cfg['Servers'][$i]['verbose'] = '{}';\n$cfg['Servers'][$i]['host'] = '{}';\n$cfg['Servers'][$i]['port'] = '{}';\n",
            escape(&connection.name),
            escape(&connection.host),
            connection.port
        ));

        if connection.save_password {
            block.push_str(&format!(
                "$cfg['Servers'][$i]['auth_type'] = 'config';\n$cfg['Servers'][$i]['user'] = '{}';\n$cfg['Servers'][$i]['password'] = '{}';\n",
                escape(&connection.user),
                escape(&connection.password)
            ));
        } else {
            block.push_str("$cfg['Servers'][$i]['auth_type'] = 'cookie';\n");
        }

        block.push_str("$cfg['Servers'][$i]['AllowNoPassword'] = true;\n");
    }

    block.push_str(END_MARK);
    block
}

fn escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\'', "\\'")
}

pub fn ensure_config_dir(stack: &StackLayout) -> Result<()> {
    let path = match config_path(stack) {
        Some(path) => path,
        None => {
            return Err(ZeexapError::MissingPath(std::path::PathBuf::from(
                "phpmyadmin/config.inc.php",
            )))
        }
    };

    check_writable(&path)
}

fn check_writable(path: &Path) -> Result<()> {
    match path.parent() {
        Some(parent) if parent.is_dir() => Ok(()),
        _ => Err(ZeexapError::MissingPath(path.to_path_buf())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::connections::Connection;

    fn store_with_one() -> ConnectionStore {
        let mut store = ConnectionStore::default();
        store.upsert(Connection {
            id: String::from("remota"),
            name: String::from("Servidor nube"),
            host: String::from("db.ejemplo.com"),
            port: 3306,
            user: String::from("root"),
            password: String::new(),
            save_password: false,
            detected: false,
            enabled: true,
        });
        store
    }

    #[test]
    fn block_defines_server_with_cookie_auth() {
        let block = render_block(&store_with_one(), &super::super::test_stack());
        assert!(block.contains("$cfg['Servers'][$i]['host'] = 'db.ejemplo.com';"));
        assert!(block.contains("auth_type'] = 'cookie'"));
        assert!(block.starts_with(BEGIN_MARK));
        assert!(block.ends_with(END_MARK));
    }

    #[test]
    fn block_with_saved_password_uses_config_auth() {
        let mut store = store_with_one();
        store.connections[0].save_password = true;
        store.connections[0].password = String::from("clave");
        let block = render_block(&store, &super::super::test_stack());
        assert!(block.contains("auth_type'] = 'config'"));
        assert!(block.contains("password'] = 'clave'"));
    }

    #[test]
    fn strip_removes_previous_block() {
        let text = format!("<?php\n$a = 1;\n{BEGIN_MARK}\n$i++;\n{END_MARK}");
        let cleaned = strip_block(&text);
        assert!(!cleaned.contains(BEGIN_MARK));
        assert!(cleaned.contains("$a = 1;"));
    }
}
