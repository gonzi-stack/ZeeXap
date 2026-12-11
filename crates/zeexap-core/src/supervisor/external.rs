use crate::error::{Result, ZeexapError};
use crate::platform;
use crate::service::{ServiceId, ServiceState};
use crate::supervisor::Supervisor;

impl Supervisor {
    pub(crate) fn adopt_external_mysql(&mut self) {
        if self.slot_is_active(ServiceId::Mysql) {
            return;
        }

        let external = match self.external_mysql() {
            Some(external) => external,
            None => return,
        };
        let started_at = Some(std::time::Instant::now());

        let slot = self.slot_mut(ServiceId::Mysql);
        slot.state = ServiceState::Running;
        slot.port = external.port;
        slot.pid = Some(external.pid);
        slot.external = true;
        slot.started_at = started_at;
        slot.starting_since = None;
        slot.port_missing_since = None;
        slot.last_error = None;
    }

    pub(crate) fn external_mysql(&self) -> Option<ExternalMysql> {
        let stack = self.stack.as_ref()?;
        let pids = platform::processes_with_executable("mysqld.exe", &stack.mysql_exe);

        for pid in pids {
            let port = match platform::listening_port_of(pid) {
                Some(port) => port,
                None => continue,
            };

            return Some(ExternalMysql { pid, port });
        }

        None
    }

    pub(crate) fn ensure_mysql_not_duplicated(&self) -> Result<()> {
        let external = match self.external_mysql() {
            Some(external) => external,
            None => return Ok(()),
        };

        let known = self.effective_port(ServiceId::Mysql) == external.port;
        if known {
            return Ok(());
        }

        Err(ZeexapError::ServiceUnavailable(format!(
            "el motor de esta instalacion ya esta en ejecucion (PID {}, puerto {}); usa Detener antes de iniciar otra instancia",
            external.pid, external.port
        )))
    }
}

pub struct ExternalMysql {
    pub pid: u32,
    pub port: u16,
}
