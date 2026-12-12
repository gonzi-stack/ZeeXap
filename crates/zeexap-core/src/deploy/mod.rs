use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::fsutil;

pub mod bundle;
pub mod compose;
pub mod detect;
pub mod files;
pub mod inspect;
pub mod run;
pub mod ssh;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Engine {
    Docker,
    Podman,
}

impl Engine {
    pub fn label(self) -> &'static str {
        match self {
            Self::Docker => "Docker",
            Self::Podman => "Podman",
        }
    }

    pub fn binary(self) -> &'static str {
        match self {
            Self::Docker => "docker",
            Self::Podman => "podman",
        }
    }

    pub const ALL: [Engine; 2] = [Engine::Docker, Engine::Podman];
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub host: String,
    pub ssh_port: u16,
    pub user: String,
    pub key_path: String,
    pub remote_dir: String,
    pub domain: String,
    pub web_port: u16,
    pub engine: Engine,
    pub databases: Vec<String>,
    pub extra_sql: String,
    pub keep_backups: usize,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: String::from("Mi servidor"),
            host: String::new(),
            ssh_port: 22,
            user: String::from("root"),
            key_path: String::new(),
            remote_dir: String::from("/opt/zeexap-app"),
            domain: String::new(),
            web_port: 80,
            engine: Engine::Docker,
            databases: Vec::new(),
            extra_sql: String::new(),
            keep_backups: 3,
        }
    }
}

impl Profile {
    pub fn normalize(&mut self) {
        self.host = self.host.trim().to_string();
        self.user = self.user.trim().to_string();
        self.key_path = self.key_path.trim().to_string();

        if self.user.is_empty() {
            self.user = String::from("root");
        }

        if self.ssh_port == 0 {
            self.ssh_port = 22;
        }

        let trimmed = self.remote_dir.trim().trim_end_matches('/').to_string();
        self.remote_dir = match trimmed.is_empty() {
            true => String::from("/opt/zeexap-app"),
            false => trimmed,
        };

        if self.web_port < 1024 {
            self.web_port = 80;
        }

        if self.keep_backups < 1 {
            self.keep_backups = 1;
        }

        if self.keep_backups > 20 {
            self.keep_backups = 20;
        }

        let mut databases = self
            .databases
            .iter()
            .map(|entry| entry.trim().to_string())
            .filter(|entry| !entry.is_empty())
            .collect::<Vec<String>>();

        databases.sort();
        databases.dedup();
        self.databases = databases;
    }

    pub fn is_ready(&self) -> bool {
        !self.host.is_empty() && !self.user.is_empty()
    }

    pub fn site_url(&self) -> String {
        match self.domain.trim().is_empty() {
            true => format!("http://{}", self.host),
            false => format!("http://{}", self.domain.trim()),
        }
    }

    pub fn key_argument(&self) -> Option<String> {
        let path = self.key_path.trim();
        if path.is_empty() {
            return None;
        }

        Some(path.to_string())
    }
}

pub fn store_path(data_dir: &Path) -> PathBuf {
    data_dir.join("deploy.json")
}

pub fn load(path: &Path) -> Profile {
    let text = match fsutil::read_text_optional(path) {
        Some(text) => text,
        None => return Profile::default(),
    };

    let mut profile: Profile = serde_json::from_str(&text).unwrap_or_default();
    profile.normalize();
    profile
}

pub fn save(path: &Path, profile: &Profile) -> Result<()> {
    let mut normalized = profile.clone();
    normalized.normalize();

    let text = serde_json::to_string_pretty(&normalized)
        .map_err(|error| crate::error::ZeexapError::State(error.to_string()))?;

    fsutil::atomic_write(path, &text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_paths_and_ports() {
        let mut profile = Profile {
            ssh_port: 0,
            remote_dir: String::from("  /srv/app/  "),
            keep_backups: 0,
            ..Profile::default()
        };
        profile.normalize();

        assert_eq!(profile.ssh_port, 22);
        assert_eq!(profile.remote_dir, "/srv/app");
        assert_eq!(profile.keep_backups, 1);
    }

    #[test]
    fn deduplicates_databases() {
        let mut profile = Profile {
            databases: vec![
                String::from(" b "),
                String::from("a"),
                String::from("a"),
                String::new(),
            ],
            ..Profile::default()
        };
        profile.normalize();

        assert_eq!(profile.databases, vec![String::from("a"), String::from("b")]);
    }

    #[test]
    fn ready_requires_host_and_user() {
        let mut profile = Profile::default();
        assert!(!profile.is_ready());
        profile.host = String::from("mi.vps.com");
        assert!(profile.is_ready());
    }

    #[test]
    fn key_argument_ignores_blank() {
        let mut profile = Profile::default();
        assert!(profile.key_argument().is_none());
        profile.key_path = String::from("  C:/keys/id_ed25519 ");
        assert_eq!(
            profile.key_argument(),
            Some(String::from("C:/keys/id_ed25519"))
        );
    }

    #[test]
    fn engine_commands() {
        assert_eq!(Engine::Docker.binary(), "docker");
        assert_eq!(Engine::Podman.binary(), "podman");
    }
}
