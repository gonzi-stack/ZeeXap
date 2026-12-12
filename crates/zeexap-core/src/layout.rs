use std::env;
use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::fsutil;
use crate::APP_NAME;

const APACHE_RELATIVE: [&str; 4] = [
    "apache/bin/httpd.exe",
    "bin/httpd.exe",
    "apache2/bin/httpd",
    "bin/httpd",
];

const MYSQL_RELATIVE: [&str; 4] = [
    "mysql/bin/mysqld.exe",
    "mariadb/bin/mysqld.exe",
    "bin/mysqld.exe",
    "bin/mysqld",
];

const PHP_RELATIVE: [&str; 6] = [
    "php/php-cgi.exe",
    "php/php.exe",
    "bin/php-cgi.exe",
    "bin/php-cgi",
    "php/bin/php-cgi",
    "bin/php",
];

const DOCROOT_RELATIVE: [&str; 4] = ["htdocs", "www", "apache/htdocs", "public"];

const FILEZILLA_RELATIVE: [&str; 3] = [
    "FileZillaFTP/FileZillaServer.exe",
    "FileZillaFTP/FileZilla server.exe",
    "FileZillaFTP/filezilla_server.exe",
];

const FILEZILLA_CONFIG: [&str; 2] = [
    "FileZillaFTP/FileZillaServer.xml",
    "FileZillaFTP/FileZilla Server.xml",
];

const MERCURY_RELATIVE: [&str; 2] = ["MercuryMail/mercury.exe", "MercuryMail/Mercury.exe"];

const MERCURY_CONFIG: [&str; 2] = ["MercuryMail/MERCURY.INI", "MercuryMail/mercury.ini"];

const TOMCAT_RELATIVE: [&str; 3] = [
    "tomcat/bin/startup.bat",
    "tomcat/bin/startup.sh",
    "tomcat/bin/tomcat8.exe",
];

const TOMCAT_CONFIG: [&str; 1] = ["tomcat/conf/server.xml"];

#[derive(Clone, Debug)]
pub struct AppPaths {
    data: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> Self {
        if let Some(custom) = read_env_path("ZEEXAP_DATA_DIR") {
            return Self { data: custom };
        }

        if let Some(appdata) = read_env_path("APPDATA") {
            return Self {
                data: appdata.join(APP_NAME),
            };
        }

        if let Some(home) = read_env_path("HOME") {
            return Self {
                data: home.join(".local/share").join(APP_NAME),
            };
        }

        Self {
            data: env::temp_dir().join(APP_NAME),
        }
    }

    pub fn data(&self) -> PathBuf {
        self.data.clone()
    }

    pub fn conf_dir(&self) -> PathBuf {
        self.data.join("conf")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.data.join("logs")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.data.join("backups")
    }

    pub fn run_dir(&self) -> PathBuf {
        self.data.join("run")
    }

    pub fn state_file(&self) -> PathBuf {
        self.data.join("state.json")
    }

    pub fn settings_file(&self) -> PathBuf {
        self.data.join("settings.json")
    }

    pub fn app_log(&self) -> PathBuf {
        self.logs_dir().join("zeexap.log")
    }

    pub fn ensure(&self) -> Result<()> {
        fsutil::ensure_dir(&self.data)?;
        fsutil::ensure_dir(&self.conf_dir())?;
        fsutil::ensure_dir(&self.logs_dir())?;
        fsutil::ensure_dir(&self.backups_dir())?;
        fsutil::ensure_dir(&self.run_dir())
    }
}

fn read_env_path(key: &str) -> Option<PathBuf> {
    let value = env::var_os(key)?;
    let text = value.to_string_lossy().trim().to_string();
    if text.is_empty() {
        return None;
    }

    Some(PathBuf::from(text))
}

#[derive(Clone, Debug)]
pub struct PhpModule {
    pub module_dll: PathBuf,
    pub load_files: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
pub struct StackLayout {
    pub root: PathBuf,
    pub apache_exe: PathBuf,
    pub apache_root: PathBuf,
    pub apache_modules: PathBuf,
    pub mysql_exe: PathBuf,
    pub mysql_root: PathBuf,
    pub mysql_data: PathBuf,
    pub mysql_dump: Option<PathBuf>,
    pub mysql_check: Option<PathBuf>,
    pub mysql_install: Option<PathBuf>,
    pub mysql_config: Option<PathBuf>,
    pub mysql_config_port: Option<u16>,
    pub php_exe: Option<PathBuf>,
    pub php_ini: Option<PathBuf>,
    pub php_module: Option<PhpModule>,
    pub filezilla_exe: Option<PathBuf>,
    pub filezilla_config: Option<PathBuf>,
    pub mercury_exe: Option<PathBuf>,
    pub mercury_config: Option<PathBuf>,
    pub tomcat_exe: Option<PathBuf>,
    pub tomcat_config: Option<PathBuf>,
    pub tomcat_config_port: Option<u16>,
    pub htdocs: PathBuf,
    pub phpmyadmin: Option<PathBuf>,
}

impl StackLayout {
    pub fn from_root(root: &Path) -> Option<Self> {
        let apache_exe = first_existing(root, &APACHE_RELATIVE)?;
        let mysql_exe = first_existing(root, &MYSQL_RELATIVE)?;

        let apache_root = apache_exe.parent()?.parent()?.to_path_buf();
        let mysql_root = mysql_exe.parent()?.parent()?.to_path_buf();
        let php_exe = first_existing(root, &PHP_RELATIVE);
        let php_module = detect_php_module(&php_exe);
        let mysql_config = crate::mysql_ini::find_config(&mysql_root);
        let mysql_config_port = mysql_config_port(mysql_config.as_deref());
        let mysql_data = resolve_mysql_datadir(&mysql_root, mysql_config.as_deref());

        Some(Self {
            root: root.to_path_buf(),
            apache_modules: apache_root.join("modules"),
            apache_exe,
            apache_root,
            mysql_data,
            mysql_dump: probe_tool(&mysql_root, "mysqldump"),
            mysql_check: probe_tool(&mysql_root, "mysqlcheck"),
            mysql_install: probe_install_tool(&mysql_root),
            mysql_exe,
            mysql_root,
            mysql_config,
            mysql_config_port,
            php_ini: php_exe
                .as_ref()
                .and_then(|exe| exe.parent())
                .map(|dir| dir.join("php.ini")),
            php_exe,
            php_module,
            filezilla_exe: first_existing(root, &FILEZILLA_RELATIVE),
            filezilla_config: first_existing(root, &FILEZILLA_CONFIG),
            mercury_exe: first_existing(root, &MERCURY_RELATIVE),
            mercury_config: first_existing(root, &MERCURY_CONFIG),
            tomcat_exe: first_existing(root, &TOMCAT_RELATIVE),
            tomcat_config: first_existing(root, &TOMCAT_CONFIG),
            tomcat_config_port: tomcat_connector_port(Some(root)),
            htdocs: resolve_docroot(root),
            phpmyadmin: locate_phpmyadmin(root),
        })
    }

    pub fn detect(explicit: Option<&Path>) -> Option<Self> {
        if let Some(root) = explicit {
            return Self::from_root(root);
        }

        for candidate in detection_candidates() {
            if !candidate.is_dir() {
                continue;
            }

            if let Some(layout) = Self::from_root(&candidate) {
                return Some(layout);
            }
        }

        None
    }

    pub fn supports_php(&self) -> bool {
        self.php_exe.is_some()
    }

    pub fn apache_document_root(&self) -> PathBuf {
        self.htdocs.clone()
    }

    pub fn phpmyadmin_dir(&self) -> Option<PathBuf> {
        self.phpmyadmin.clone()
    }

    pub fn php_ini_effective(&self) -> Option<PathBuf> {
        let path = self.php_ini.as_ref()?;
        if path.is_file() {
            return Some(path.clone());
        }

        None
    }

    pub fn tool(&self, name: &str) -> Option<PathBuf> {
        probe_tool(&self.mysql_root, name)
    }

    pub fn php_embedded(&self) -> bool {
        self.php_module.is_some()
    }

    pub fn php_cli(&self) -> Option<PathBuf> {
        let dir = self.php_exe.as_ref()?.parent()?;
        let candidates = [dir.join("php.exe"), dir.join("php")];
        candidates.into_iter().find(|path| path.is_file())
    }
}

fn detection_candidates() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(exe_dir) = env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
    {
        candidates.push(exe_dir.join("runtime"));
        candidates.push(exe_dir.join("stack"));
        candidates.push(exe_dir.join("xampp"));
        if let Some(parent) = exe_dir.parent() {
            candidates.push(parent.join("runtime"));
        }
    }

    candidates.push(PathBuf::from("C:/xampp"));
    candidates.push(PathBuf::from("D:/xampp"));
    candidates.push(PathBuf::from("/opt/lampp"));
    candidates.push(PathBuf::from("/usr/local/xampp"));

    if let Some(program_files) = read_env_path("ProgramFiles") {
        candidates.push(program_files.join("xampp"));
    }

    if let Some(system_drive) = read_env_path("SystemDrive") {
        candidates.push(system_drive.join("xampp"));
    }

    candidates
}

fn first_existing(root: &Path, relatives: &[&str]) -> Option<PathBuf> {
    for relative in relatives {
        let candidate = root.join(relative);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

fn probe_tool(mysql_root: &Path, name: &str) -> Option<PathBuf> {
    let candidates = [
        mysql_root.join("bin").join(format!("{name}.exe")),
        mysql_root.join("bin").join(name),
    ];

    candidates.into_iter().find(|path| path.is_file())
}

fn tomcat_connector_port(root: Option<&Path>) -> Option<u16> {
    let root = root?;
    let text = fsutil::read_text_optional(&root.join("tomcat/conf/server.xml"))?;
    let marker = "<Connector port=";
    let start = text.find(marker)? + marker.len();
    let rest = text.get(start..)?;
    let digits: String = rest
        .trim_start()
        .trim_start_matches('"')
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect();

    if digits.is_empty() {
        return None;
    }

    digits.parse::<u16>().ok()
}

fn probe_install_tool(mysql_root: &Path) -> Option<PathBuf> {
    let candidates = [
        mysql_root.join("bin/mysql_install_db.exe"),
        mysql_root.join("bin/mariadb-install-db.exe"),
        mysql_root.join("scripts/mysql_install_db.exe"),
    ];

    candidates.into_iter().find(|path| path.is_file())
}

fn mysql_config_port(config: Option<&Path>) -> Option<u16> {
    let text = fsutil::read_text_optional(config?)?;
    crate::mysql_ini::parse_port(&text)
}

fn resolve_mysql_datadir(mysql_root: &Path, config: Option<&Path>) -> PathBuf {
    let fallback = mysql_root.join("data");
    let config_path = match config {
        Some(path) => path,
        None => return fallback,
    };

    let text = match fsutil::read_text_optional(config_path) {
        Some(text) => text,
        None => return fallback,
    };

    match crate::mysql_ini::parse_datadir(&text, mysql_root) {
        Some(datadir) => datadir,
        None => fallback,
    }
}

fn detect_php_module(php_exe: &Option<PathBuf>) -> Option<PhpModule> {
    let php_dir = php_exe.as_ref()?.parent()?;
    let entries = std::fs::read_dir(php_dir).ok()?;

    let mut module_dll: Option<PathBuf> = None;
    let mut load_files: Vec<PathBuf> = Vec::new();

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.ends_with("apache2_4.dll") {
            module_dll = Some(path);
            continue;
        }

        let is_thread_safe = name.starts_with("php") && name.ends_with("ts.dll");
        let is_support = name == "libpq.dll" || name == "libsqlite3.dll";
        if is_thread_safe || is_support {
            load_files.push(path);
        }
    }

    module_dll.map(|module_dll| PhpModule {
        module_dll,
        load_files,
    })
}

fn resolve_docroot(root: &Path) -> PathBuf {
    let existing = first_existing_dir(root, &DOCROOT_RELATIVE);
    match existing {
        Some(path) => path,
        None => root.join("htdocs"),
    }
}

fn first_existing_dir(root: &Path, relatives: &[&str]) -> Option<PathBuf> {
    for relative in relatives {
        let candidate = root.join(relative);
        if candidate.is_dir() {
            return Some(candidate);
        }
    }

    None
}

fn locate_phpmyadmin(root: &Path) -> Option<PathBuf> {
    let direct = [
        "phpmyadmin",
        "phpMyAdmin",
        "apps/phpmyadmin",
        "htdocs/phpmyadmin",
    ];
    if let Some(path) = first_existing_dir(root, &direct) {
        return Some(path);
    }

    let entries = std::fs::read_dir(root).ok()?;
    for entry in entries.flatten() {
        if !entry.path().is_dir() {
            continue;
        }

        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.contains("phpmyadmin") {
            return Some(entry.path());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_paths_are_stable() {
        let paths = AppPaths::resolve();
        assert!(paths.state_file().ends_with("state.json"));
        assert!(paths.settings_file().ends_with("settings.json"));
        assert!(paths.backups_dir().ends_with("backups"));
    }

    #[test]
    fn missing_stack_returns_none() {
        let layout = StackLayout::from_root(Path::new("C:/ruta/que/no/existe/zeexap"));
        assert!(layout.is_none());
    }
}
