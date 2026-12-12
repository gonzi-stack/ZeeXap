use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::fsutil;
use crate::service::ServiceId;

pub const DEFAULT_HTTP_PORT: u16 = 8080;
pub const DEFAULT_MYSQL_PORT: u16 = 3307;
pub const DEFAULT_PHP_PORT: u16 = 9000;
pub const DEFAULT_FTP_PORT: u16 = 21;
pub const DEFAULT_MAIL_PORT: u16 = 25;
pub const DEFAULT_TOMCAT_PORT: u16 = 8081;
pub const DEFAULT_MCP_PORT: u16 = 8790;
pub const MIN_PORT: u16 = 1024;
pub const MIN_BACKUP_INTERVAL: u32 = 5;
pub const MAX_BACKUP_INTERVAL: u32 = 20_160;
pub const MIN_BACKUP_KEEP: usize = 1;
pub const MAX_BACKUP_KEEP: usize = 60;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeChoice {
    #[default]
    System,
    Dark,
    Light,
}

impl ThemeChoice {
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "Sistema",
            Self::Dark => "Oscuro",
            Self::Light => "Claro",
        }
    }

    pub const ALL: [ThemeChoice; 3] = [ThemeChoice::System, ThemeChoice::Dark, ThemeChoice::Light];
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub stack_root: Option<PathBuf>,
    pub http_port: u16,
    pub mysql_port: u16,
    pub mysql_port_custom: bool,
    pub php_port: u16,
    pub ftp_port: u16,
    pub mail_port: u16,
    pub tomcat_port: u16,
    pub auto_backup_enabled: bool,
    pub auto_backup_interval_minutes: u32,
    pub auto_backup_keep: usize,
    pub auto_backup_include_htdocs: bool,
    pub auto_restart_crashes: bool,
    pub autostart: Vec<ServiceId>,
    pub open_browser_after_start: bool,
    pub keep_running_on_close: bool,
    pub theme: ThemeChoice,
    pub mcp_enabled: bool,
    pub mcp_port: u16,
    pub mcp_token: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            stack_root: None,
            http_port: DEFAULT_HTTP_PORT,
            mysql_port: DEFAULT_MYSQL_PORT,
            mysql_port_custom: false,
            php_port: DEFAULT_PHP_PORT,
            ftp_port: DEFAULT_FTP_PORT,
            mail_port: DEFAULT_MAIL_PORT,
            tomcat_port: DEFAULT_TOMCAT_PORT,
            auto_backup_enabled: false,
            auto_backup_interval_minutes: 720,
            auto_backup_keep: 5,
            auto_backup_include_htdocs: false,
            auto_restart_crashes: true,
            autostart: Vec::new(),
            open_browser_after_start: false,
            keep_running_on_close: true,
            theme: ThemeChoice::System,
            mcp_enabled: false,
            mcp_port: DEFAULT_MCP_PORT,
            mcp_token: String::new(),
        }
    }
}

impl Settings {
    pub fn load(path: &Path) -> Self {
        let text = match fsutil::read_text_optional(path) {
            Some(text) => text,
            None => return Self::default(),
        };

        let mut settings: Self = match serde_json::from_str(&text) {
            Ok(settings) => settings,
            Err(_) => return Self::default(),
        };

        settings.normalize();
        settings
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let mut normalized = self.clone();
        normalized.normalize();

        let text = serde_json::to_string_pretty(&normalized)
            .map_err(|error| crate::error::ZeexapError::State(error.to_string()))?;

        fsutil::atomic_write(path, &text)
    }

    pub fn normalize(&mut self) {
        self.http_port = clamp_port(self.http_port, DEFAULT_HTTP_PORT);
        self.mysql_port = clamp_port(self.mysql_port, DEFAULT_MYSQL_PORT);
        self.php_port = clamp_port(self.php_port, DEFAULT_PHP_PORT);
        self.ftp_port = clamp_port(self.ftp_port, DEFAULT_FTP_PORT);
        self.mail_port = clamp_port(self.mail_port, DEFAULT_MAIL_PORT);
        self.tomcat_port = clamp_port(self.tomcat_port, DEFAULT_TOMCAT_PORT);
        self.mcp_port = clamp_port(self.mcp_port, DEFAULT_MCP_PORT);
        self.mcp_token = self.mcp_token.trim().to_string();
        self.auto_backup_interval_minutes = self
            .auto_backup_interval_minutes
            .clamp(MIN_BACKUP_INTERVAL, MAX_BACKUP_INTERVAL);
        self.auto_backup_keep = self
            .auto_backup_keep
            .clamp(MIN_BACKUP_KEEP, MAX_BACKUP_KEEP);
        self.autostart.sort();
        self.autostart.dedup();
    }

    pub fn port_for(&self, service: ServiceId) -> u16 {
        match service {
            ServiceId::Apache => self.http_port,
            ServiceId::Mysql => self.mysql_port,
            ServiceId::Php => self.php_port,
            ServiceId::FileZilla => self.ftp_port,
            ServiceId::Mercury => self.mail_port,
            ServiceId::Tomcat => self.tomcat_port,
        }
    }

    pub fn set_port(&mut self, service: ServiceId, port: u16) {
        match service {
            ServiceId::Apache => self.http_port = clamp_port(port, DEFAULT_HTTP_PORT),
            ServiceId::Mysql => self.mysql_port = clamp_port(port, DEFAULT_MYSQL_PORT),
            ServiceId::Php => self.php_port = clamp_port(port, DEFAULT_PHP_PORT),
            ServiceId::FileZilla => self.ftp_port = clamp_port(port, DEFAULT_FTP_PORT),
            ServiceId::Mercury => self.mail_port = clamp_port(port, DEFAULT_MAIL_PORT),
            ServiceId::Tomcat => self.tomcat_port = clamp_port(port, DEFAULT_TOMCAT_PORT),
        }
    }

    pub fn is_autostart(&self, service: ServiceId) -> bool {
        self.autostart.contains(&service)
    }

    pub fn toggle_autostart(&mut self, service: ServiceId, enabled: bool) {
        self.autostart.retain(|entry| *entry != service);
        if enabled {
            self.autostart.push(service);
        }
    }
}

fn clamp_port(port: u16, fallback: u16) -> u16 {
    if port < MIN_PORT {
        return fallback;
    }

    port
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        let settings = Settings::default();
        assert!(settings.http_port >= MIN_PORT);
        assert!(settings.mysql_port >= MIN_PORT);
        assert!(settings.php_port >= MIN_PORT);
    }

    #[test]
    fn normalize_repairs_invalid_values() {
        let mut settings = Settings {
            http_port: 80,
            auto_backup_keep: 0,
            auto_backup_interval_minutes: 1,
            ..Settings::default()
        };
        settings.normalize();

        assert_eq!(settings.http_port, DEFAULT_HTTP_PORT);
        assert_eq!(settings.auto_backup_keep, MIN_BACKUP_KEEP);
        assert_eq!(settings.auto_backup_interval_minutes, MIN_BACKUP_INTERVAL);
    }

    #[test]
    fn autostart_is_deduplicated() {
        let mut settings = Settings::default();
        settings.toggle_autostart(ServiceId::Apache, true);
        settings.toggle_autostart(ServiceId::Apache, true);
        settings.normalize();
        assert_eq!(settings.autostart.len(), 1);

        settings.toggle_autostart(ServiceId::Apache, false);
        assert!(settings.autostart.is_empty());
    }

    #[test]
    fn corrupted_file_falls_back_to_defaults() {
        let dir = std::env::temp_dir().join("zeexap-settings-test");
        let path = dir.join("settings.json");
        let _ = fsutil::ensure_dir(&dir);
        let _ = fsutil::atomic_write(&path, "{ esto no es json ");

        let settings = Settings::load(&path);
        assert_eq!(settings.http_port, DEFAULT_HTTP_PORT);
        let _ = fsutil::remove_if_exists(&dir);
    }
}
