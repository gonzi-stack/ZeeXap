use std::path::PathBuf;

use crate::config::{self, RenderedConfigs, ServicePorts};
use crate::error::Result;
use crate::fsutil;
use crate::service::{ServiceId, ServiceState, ServiceStatus, SupervisorSnapshot};

use super::Supervisor;

const LOG_TAIL_LINES: usize = 60;

impl Supervisor {
    pub fn effective_port(&self, id: ServiceId) -> u16 {
        match self.slots.get(&id) {
            Some(slot) => slot.port,
            None => self.settings.port_for(id),
        }
    }

    pub fn service_ports(&self) -> ServicePorts {
        ServicePorts {
            http: self.effective_port(ServiceId::Apache),
            mysql: self.effective_port(ServiceId::Mysql),
            php: self.effective_port(ServiceId::Php),
        }
    }

    pub fn ensure_configs(&self) -> Result<RenderedConfigs> {
        let stack = self.require_stack()?;
        config::render_all(&self.paths, &stack, self.service_ports())
    }

    pub fn log_tail(&self, id: ServiceId) -> Vec<String> {
        let path = self.paths.logs_dir().join(format!("{}.log", id.slug()));
        let from_process = self
            .slots
            .get(&id)
            .and_then(|slot| slot.process.as_ref())
            .map(|process| process.log_tail(LOG_TAIL_LINES))
            .unwrap_or_default();

        if !from_process.is_empty() {
            return from_process;
        }

        fsutil::tail_lines(&path, LOG_TAIL_LINES)
    }

    pub fn snapshot(&self) -> SupervisorSnapshot {
        let mut services = Vec::new();
        let embedded = self.php_embedded();
        let apache_state = self
            .slots
            .get(&ServiceId::Apache)
            .map(|slot| slot.state.clone())
            .unwrap_or(ServiceState::Stopped);

        for id in ServiceId::ALL {
            let slot = match self.slots.get(&id) {
                Some(slot) => slot,
                None => continue,
            };

            let is_embedded = embedded && id == ServiceId::Php;
            let state = match is_embedded {
                true => apache_state.clone(),
                false => slot.state.clone(),
            };

            services.push(ServiceStatus {
                id,
                state,
                installed: self.service_installed(id),
                embedded: is_embedded,
                port: slot.port,
                preferred_port: self.settings.port_for(id),
                pid: slot.pid,
                external: slot.external,
                restarts: slot.restarts,
                uptime_seconds: slot
                    .started_at
                    .map(|started| started.elapsed().as_secs())
                    .unwrap_or(0),
                last_error: slot.last_error.clone(),
                log_tail: self.log_tail(id),
            });
        }

        let http_port = self.effective_port(ServiceId::Apache);
        let apache_running = self.is_running(ServiceId::Apache);
        let phpmyadmin_dir = self.stack.as_ref().and_then(|stack| stack.phpmyadmin.clone());

        SupervisorSnapshot {
            services,
            phpmyadmin_available: apache_running && phpmyadmin_dir.is_some(),
            phpmyadmin_installed: phpmyadmin_dir.is_some(),
            phpmyadmin_url: apache_running
                .then(|| format!("http://127.0.0.1:{http_port}/phpmyadmin/")),
            site_url: apache_running.then(|| format!("http://127.0.0.1:{http_port}/")),
            stack_root: self.stack.as_ref().map(|stack| stack.root.display().to_string()),
            stack_valid: self.stack.is_some(),
        }
    }

    pub fn stack_root_path(&self) -> Option<PathBuf> {
        self.stack.as_ref().map(|stack| stack.root.clone())
    }

    pub fn require_stack(&self) -> Result<crate::layout::StackLayout> {
        match self.stack.as_ref() {
            Some(stack) => Ok(stack.clone()),
            None => Err(crate::error::ZeexapError::ServiceUnavailable(String::from(
                "no se detecto una pila de servidores; define la carpeta raiz en Ajustes",
            ))),
        }
    }

    pub(crate) fn slot_is_active(&self, id: ServiceId) -> bool {
        self.slots
            .get(&id)
            .map(|slot| slot.state.is_active())
            .unwrap_or(false)
    }

    pub(crate) fn is_running(&self, id: ServiceId) -> bool {
        self.slots
            .get(&id)
            .map(|slot| slot.state.is_running())
            .unwrap_or(false)
    }

    pub(crate) fn php_embedded(&self) -> bool {
        self.stack
            .as_ref()
            .map(|stack| stack.php_embedded())
            .unwrap_or(false)
    }

    pub(crate) fn service_installed(&self, id: ServiceId) -> bool {        let stack = match self.stack.as_ref() {
            Some(stack) => stack,
            None => return false,
        };

        match id {
            ServiceId::Apache => stack.apache_exe.is_file(),
            ServiceId::Mysql => stack.mysql_exe.is_file(),
            ServiceId::Php => stack.php_exe.as_ref().map(|exe| exe.is_file()).unwrap_or(false),
        }
    }
}
