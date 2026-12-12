use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::fsutil;
use crate::service::ServiceId;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedState {
    pub services: Vec<PersistedService>,
    pub last_backup: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PersistedService {
    pub id: String,
    pub pid: u32,
    pub port: u16,
}

impl PersistedState {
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

    pub fn upsert(&mut self, service: ServiceId, pid: u32, port: u16) {
        self.services.retain(|entry| entry.id != service.slug());
        self.services.push(PersistedService {
            id: service.slug().to_string(),
            pid,
            port,
        });
    }

    pub fn remove(&mut self, service: ServiceId) {
        self.services.retain(|entry| entry.id != service.slug());
    }

    pub fn find(&self, service: ServiceId) -> Option<&PersistedService> {
        self.services
            .iter()
            .find(|entry| entry.id == service.slug())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_replaces_previous_entries() {
        let mut state = PersistedState::default();
        state.upsert(ServiceId::Apache, 100, 8080);
        state.upsert(ServiceId::Apache, 200, 8090);

        assert_eq!(state.services.len(), 1);
        assert_eq!(
            state.find(ServiceId::Apache).map(|entry| entry.pid),
            Some(200)
        );
    }

    #[test]
    fn remove_clears_entry() {
        let mut state = PersistedState::default();
        state.upsert(ServiceId::Mysql, 300, 3307);
        state.remove(ServiceId::Mysql);
        assert!(state.find(ServiceId::Mysql).is_none());
    }
}
