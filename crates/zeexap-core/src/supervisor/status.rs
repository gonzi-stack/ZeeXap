use std::path::PathBuf;

use crate::config::{self, RenderedConfigs, ServicePorts};
use crate::error::Result;
use crate::fsutil;
use crate::service::{ServiceId, ServiceState, ServiceStatus, SupervisorSnapshot};

use super::Supervisor;

const LOG_TAIL_LINES: usize = 60;

const CRASH_NOISE: [&str; 11] = [
    "minidump written",
    "writing a core file",
    "the manual page at",
    "information that should help",
    "trying to get some variables",
    "some pointers may be invalid",
    "connection id",
    "optimizer switch",
    "full-stack-trace",
    "status: not_killed",
    "aborting",
];

pub(crate) fn failure_reason_from_logs(lines: &[String], port: u16) -> String {
    let relevant: Vec<String> = lines
        .iter()
        .map(|line| line.trim().to_string())
        .filter(|line| !line.is_empty() && !is_crash_noise(line))
        .collect();

    let errors: Vec<String> = relevant
        .iter()
        .filter(|line| line.to_lowercase().contains("error"))
        .cloned()
        .collect();

    let mut picks: Vec<String> = match errors.is_empty() {
        true => relevant.iter().rev().take(3).cloned().collect(),
        false => errors.iter().rev().take(3).cloned().collect(),
    };

    if picks.is_empty() {
        return format!("no respondio en el puerto {port}");
    }

    picks.reverse();
    format!("no respondio en el puerto {port}: {}", picks.join(" | "))
}

fn is_crash_noise(line: &str) -> bool {
    let lower = line.to_lowercase();
    if lower.contains(".dll!") {
        return true;
    }

    CRASH_NOISE.iter().any(|needle| lower.contains(needle))
}

fn exists(path: &Option<std::path::PathBuf>) -> bool {
    path.as_ref().map(|value| value.is_file()).unwrap_or(false)
}

pub(crate) fn preferred_mysql_port(
    settings: &crate::settings::Settings,
    stack: &Option<crate::layout::StackLayout>,
) -> u16 {
    if settings.mysql_port_custom {
        return settings.port_for(ServiceId::Mysql);
    }

    let from_config = stack.as_ref().and_then(|stack| stack.mysql_config_port);

    match from_config {
        Some(port) => port,
        None => settings.port_for(ServiceId::Mysql),
    }
}

impl Supervisor {
    pub fn effective_port(&self, id: ServiceId) -> u16 {
        match self.slots.get(&id) {
            Some(slot) => slot.port,
            None => self.preferred_port(id),
        }
    }

    pub(crate) fn preferred_port(&self, id: ServiceId) -> u16 {
        match id {
            ServiceId::Mysql => preferred_mysql_port(&self.settings, &self.stack),
            ServiceId::Tomcat => self
                .stack
                .as_ref()
                .and_then(|stack| stack.tomcat_config_port)
                .unwrap_or_else(|| self.settings.port_for(id)),
            _ => self.settings.port_for(id),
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
        let path = crate::logging::primary_service_log(&self.paths.logs_dir(), id);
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
                preferred_port: self.preferred_port(id),
                pid: slot.pid,
                external: slot.external,
                restarts: slot.restarts,
                uptime_seconds: slot
                    .started_at
                    .map(|started| started.elapsed().as_secs())
                    .unwrap_or(0),
                last_error: slot.last_error.clone(),
                log_tail: self.log_tail(id),
                log_file: Some(
                    crate::logging::primary_service_log(&self.paths.logs_dir(), id)
                        .display()
                        .to_string(),
                ),
            });
        }

        let http_port = self.effective_port(ServiceId::Apache);
        let apache_running = self.is_running(ServiceId::Apache);
        let mysql_running = self.is_running(ServiceId::Mysql);
        let phpmyadmin_dir = self
            .stack
            .as_ref()
            .and_then(|stack| stack.phpmyadmin.clone());

        SupervisorSnapshot {
            services,
            phpmyadmin_available: apache_running && mysql_running && phpmyadmin_dir.is_some(),
            phpmyadmin_installed: phpmyadmin_dir.is_some(),
            phpmyadmin_url: apache_running
                .then(|| format!("http://127.0.0.1:{http_port}/phpmyadmin/")),
            site_url: apache_running.then(|| format!("http://127.0.0.1:{http_port}/")),
            stack_root: self
                .stack
                .as_ref()
                .map(|stack| stack.root.display().to_string()),
            stack_valid: self.stack.is_some(),
            htdocs: self
                .stack
                .as_ref()
                .map(|stack| stack.htdocs.display().to_string()),
            mysql_data_dir: self
                .stack
                .as_ref()
                .map(|stack| stack.mysql_data.display().to_string()),
            mysql_config_file: self
                .stack
                .as_ref()
                .and_then(|stack| stack.mysql_config.as_ref())
                .map(|config| config.display().to_string()),
            local_databases: self
                .stack
                .as_ref()
                .map(|stack| crate::schemas::user_databases(&stack.mysql_data))
                .unwrap_or_default(),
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

    pub(crate) fn slot_is_external(&self, id: ServiceId) -> bool {
        self.slots
            .get(&id)
            .map(|slot| slot.external)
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

    pub(crate) fn service_installed(&self, id: ServiceId) -> bool {
        let stack = match self.stack.as_ref() {
            Some(stack) => stack,
            None => return false,
        };

        match id {
            ServiceId::Apache => stack.apache_exe.is_file(),
            ServiceId::Mysql => stack.mysql_exe.is_file(),
            ServiceId::Php => stack
                .php_exe
                .as_ref()
                .map(|exe| exe.is_file())
                .unwrap_or(false),
            ServiceId::FileZilla => exists(&stack.filezilla_exe),
            ServiceId::Mercury => exists(&stack.mercury_exe),
            ServiceId::Tomcat => exists(&stack.tomcat_exe),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn keeps_real_error_and_drops_crash_noise() {
        let log = lines(&[
            "2026-12-11 19:27:26 0 [ERROR] InnoDB: Unable to lock ./ibdata1 error: 13",
            "Minidump written to C:\\xampp\\mysql\\data\\mysqld.dmp",
            "Writing a core file at C:\\xampp\\mysql\\data",
            "ntdll.dll!RtlUserThreadStart()",
        ]);

        let reason = failure_reason_from_logs(&log, 3307);
        assert!(reason.contains("Unable to lock"));
        assert!(!reason.contains("Minidump"));
        assert!(!reason.contains("dll!"));
    }

    #[test]
    fn falls_back_to_port_when_only_noise() {
        let log = lines(&[
            "Minidump written to file",
            "KERNEL32.DLL!BaseThreadInitThunk()",
        ]);
        assert_eq!(
            failure_reason_from_logs(&log, 3307),
            "no respondio en el puerto 3307"
        );
    }

    #[test]
    fn falls_back_to_last_lines_without_errors() {
        let log = lines(&["st line", "second line", "third line"]);
        let reason = failure_reason_from_logs(&log, 9000);
        assert!(reason.contains("third line"));
    }
}
