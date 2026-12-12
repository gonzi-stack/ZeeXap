use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::fsutil;
use crate::ports;

pub mod phpmyadmin_block;
pub mod probe;

const LOCAL_PORTS: [u16; 4] = [3306, 3307, 3308, 3312];
const DEFAULT_PORT: u16 = 3306;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Connection {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub password: String,
    pub save_password: bool,
    pub detected: bool,
    pub enabled: bool,
}

impl Default for Connection {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            host: String::from("127.0.0.1"),
            port: DEFAULT_PORT,
            user: String::from("root"),
            password: String::new(),
            save_password: false,
            detected: false,
            enabled: true,
        }
    }
}

impl Connection {
    pub fn endpoint(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    pub fn normalized(mut self) -> Self {
        self.host = self.host.trim().to_string();
        if self.host.is_empty() {
            self.host = String::from("127.0.0.1");
        }

        if self.port < 1024 {
            self.port = DEFAULT_PORT;
        }

        self.user = self.user.trim().to_string();
        if self.user.is_empty() {
            self.user = String::from("root");
        }

        if self.name.trim().is_empty() {
            self.name = format!("MariaDB {}", self.endpoint());
        }

        if self.id.trim().is_empty() {
            self.id = build_id(&self.name, &self.host, self.port);
        }

        if !self.save_password {
            self.password.clear();
        }

        self
    }
}

pub fn build_id(name: &str, host: &str, port: u16) -> String {
    let base = format!("{host}-{port}-{name}");
    let mut id = String::new();

    for character in base.chars() {
        if character.is_ascii_alphanumeric() {
            id.push(character.to_ascii_lowercase());
            continue;
        }

        id.push('-');
    }

    id.trim_matches('-').to_string()
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ConnectionStore {
    pub connections: Vec<Connection>,
}

impl ConnectionStore {
    pub fn load(path: &Path) -> Self {
        let text = match fsutil::read_text_optional(path) {
            Some(text) => text,
            None => return Self::default(),
        };

        serde_json::from_str(&text).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = serde_json::to_string_pretty(self)
            .map_err(|error| crate::error::ZeexapError::State(error.to_string()))?;
        fsutil::atomic_write(path, &text)
    }

    pub fn upsert(&mut self, connection: Connection) {
        let connection = connection.normalized();
        self.connections.retain(|entry| entry.id != connection.id);
        self.connections.push(connection);
        self.sort();
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.connections.len();
        self.connections.retain(|entry| entry.id != id);
        before != self.connections.len()
    }

    pub fn find(&self, id: &str) -> Option<&Connection> {
        self.connections.iter().find(|entry| entry.id == id)
    }

    pub fn enabled(&self) -> Vec<Connection> {
        self.connections
            .iter()
            .filter(|entry| entry.enabled)
            .cloned()
            .collect()
    }

    pub fn remote_for(&self, stack: &crate::layout::StackLayout) -> Vec<Connection> {
        self.enabled()
            .into_iter()
            .filter(|entry| !is_stack_server(entry, stack))
            .collect()
    }

    pub fn detect_local(&mut self) -> usize {
        let mut added = 0;

        for port in LOCAL_PORTS {
            if !ports::is_listening(port) {
                continue;
            }

            let exists = self
                .connections
                .iter()
                .any(|entry| entry.host == "127.0.0.1" && entry.port == port);

            if exists {
                continue;
            }

            self.connections.push(Connection {
                id: build_id("MariaDB local", "127.0.0.1", port),
                name: format!("MariaDB local (puerto {port})"),
                host: String::from("127.0.0.1"),
                port,
                user: String::from("root"),
                password: String::new(),
                save_password: false,
                detected: true,
                enabled: true,
            });

            added += 1;
        }

        self.sort();
        added
    }

    fn sort(&mut self) {
        self.connections.sort_by(|left, right| {
            right
                .detected
                .cmp(&left.detected)
                .then_with(|| left.name.cmp(&right.name))
        });
    }
}

pub fn store_path(data_dir: &Path) -> PathBuf {
    data_dir.join("connections.json")
}

pub fn server_index(
    store: &ConnectionStore,
    stack: &crate::layout::StackLayout,
    id: &str,
) -> Option<usize> {
    let connection = store.find(id)?;
    if is_stack_server(connection, stack) {
        return Some(1);
    }

    store
        .remote_for(stack)
        .iter()
        .position(|entry| entry.id == id)
        .map(|position| position + 2)
}

fn is_stack_server(connection: &Connection, stack: &crate::layout::StackLayout) -> bool {
    let local = connection.host == "127.0.0.1" || connection.host.eq_ignore_ascii_case("localhost");
    local && Some(connection.port) == stack.mysql_config_port
}

#[cfg(test)]
pub fn test_stack() -> crate::layout::StackLayout {
    let root = std::env::temp_dir().join("zeexap-conn-test-stack");
    let _ = std::fs::create_dir_all(root.join("apache/bin"));
    let _ = std::fs::create_dir_all(root.join("mysql/bin"));
    let _ = std::fs::write(root.join("apache/bin/httpd.exe"), "");
    let _ = std::fs::write(root.join("mysql/bin/mysqld.exe"), "");
    let _ = std::fs::write(root.join("mysql/bin/my.ini"), "[mysqld]\nport=3306\n");

    match crate::layout::StackLayout::from_root(&root) {
        Some(stack) => stack,
        None => panic!("no se pudo construir la pila de prueba"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_empty_fields() {
        let connection = Connection {
            name: String::new(),
            host: String::new(),
            port: 0,
            user: String::new(),
            ..Connection::default()
        }
        .normalized();

        assert_eq!(connection.host, "127.0.0.1");
        assert_eq!(connection.port, DEFAULT_PORT);
        assert_eq!(connection.user, "root");
        assert!(connection.name.contains("3306"));
        assert!(!connection.id.is_empty());
    }

    #[test]
    fn drops_password_when_not_saved() {
        let connection = Connection {
            password: String::from("secreto"),
            save_password: false,
            ..Connection::default()
        }
        .normalized();

        assert!(connection.password.is_empty());
    }

    #[test]
    fn upsert_replaces_same_id() {
        let mut store = ConnectionStore::default();
        store.upsert(Connection {
            id: String::from("principal"),
            name: String::from("Principal"),
            ..Connection::default()
        });
        store.upsert(Connection {
            id: String::from("principal"),
            name: String::from("Principal 2"),
            ..Connection::default()
        });

        assert_eq!(store.connections.len(), 1);
        assert_eq!(store.connections[0].name, "Principal 2");
    }

    #[test]
    fn server_index_starts_at_two() {
        let mut store = ConnectionStore::default();
        store.upsert(Connection {
            id: String::from("remota"),
            host: String::from("10.0.0.5"),
            ..Connection::default()
        });

        let stack = test_stack();
        assert_eq!(server_index(&store, &stack, "remota"), Some(2));
        assert_eq!(server_index(&store, &stack, "otro"), None);
    }

    #[test]
    fn remove_reports_change() {
        let mut store = ConnectionStore::default();
        store.upsert(Connection {
            id: String::from("uno"),
            ..Connection::default()
        });

        assert!(store.remove("uno"));
        assert!(!store.remove("uno"));
    }
}
