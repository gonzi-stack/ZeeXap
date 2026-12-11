pub mod external;
pub mod launch;
pub mod status;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use crate::error::{Result, ZeexapError};
use crate::layout::{AppPaths, StackLayout};
use crate::platform;
use crate::ports;
use crate::process::ServiceProcess;
use crate::service::{ServiceId, ServiceState};
use crate::settings::Settings;
use crate::state::PersistedState;
use crate::PORT_SEARCH_SPAN;

use launch::{build_spec, initialize_mysql};
use status::failure_reason_from_logs;

const STARTUP_GRACE: Duration = Duration::from_secs(60);
const PORT_MISSING_GRACE: Duration = Duration::from_secs(10);
const STOP_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_AUTO_RESTARTS: u32 = 3;

struct ServiceSlot {
    state: ServiceState,
    port: u16,
    pid: Option<u32>,
    external: bool,
    process: Option<ServiceProcess>,
    started_at: Option<Instant>,
    starting_since: Option<Instant>,
    port_missing_since: Option<Instant>,
    restarts: u32,
    auto_restarts: u32,
    last_error: Option<String>,
}

impl ServiceSlot {
    fn new(port: u16) -> Self {
        Self {
            state: ServiceState::Stopped,
            port,
            pid: None,
            external: false,
            process: None,
            started_at: None,
            starting_since: None,
            port_missing_since: None,
            restarts: 0,
            auto_restarts: 0,
            last_error: None,
        }
    }
}

pub struct Supervisor {
    paths: AppPaths,
    settings: Settings,
    stack: Option<StackLayout>,
    slots: BTreeMap<ServiceId, ServiceSlot>,
    state: PersistedState,
    rendered_php_port: Option<u16>,
}

impl Supervisor {
    pub fn new(paths: AppPaths, settings: Settings) -> Self {
        let stack = StackLayout::detect(settings.stack_root.as_deref());
        let state = PersistedState::load(&paths.state_file());

        let mut slots = BTreeMap::new();
        for id in ServiceId::ALL {
            slots.insert(id, ServiceSlot::new(settings.port_for(id)));
        }

        let mut supervisor = Self {
            paths,
            settings,
            stack,
            slots,
            state,
            rendered_php_port: None,
        };

        supervisor.adopt_persisted();
        supervisor.adopt_external_mysql();
        supervisor
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn stack(&self) -> Option<&StackLayout> {
        self.stack.as_ref()
    }

    pub fn state(&self) -> &PersistedState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut PersistedState {
        &mut self.state
    }

    pub fn apply_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.reload_stack();
    }

    pub fn reload_stack(&mut self) {
        self.stack = StackLayout::detect(self.settings.stack_root.as_deref());
    }

    pub fn save_state(&self) {
        let _ = self.state.save(&self.paths.state_file());
    }

    pub fn start(&mut self, id: ServiceId) -> Result<()> {
        if self.php_embedded() && id == ServiceId::Php {
            return Ok(());
        }

        if self.slot_is_active(id) {
            return Ok(());
        }

        self.set_state(id, ServiceState::Starting);
        let result = self.launch(id);
        if let Err(error) = result {
            self.set_failure(id, error.to_string());
            return Err(error);
        }

        if id == ServiceId::Php {
            self.refresh_apache_if_stale()?;
        }

        Ok(())
    }

    pub fn start_all(&mut self) -> Vec<(ServiceId, String)> {
        let mut failures = Vec::new();
        for id in [ServiceId::Mysql, ServiceId::Php, ServiceId::Apache] {
            if let Err(error) = self.start(id) {
                failures.push((id, error.to_string()));
            }
        }

        failures
    }

    pub fn stop(&mut self, id: ServiceId) -> Result<()> {
        if self.php_embedded() && id == ServiceId::Php {
            return Ok(());
        }

        if !self.slot_is_active(id) {
            return Ok(());
        }

        let port = self.effective_port(id);
        self.set_state(id, ServiceState::Stopping);

        let process = self.slots.get_mut(&id).and_then(|slot| slot.process.take());
        if let Some(mut process) = process {
            let _ = process.stop();
        }

        self.terminate_remaining(id, port);

        let closed = ports::await_closed(port, STOP_TIMEOUT);
        self.state.remove(id);
        self.save_state();

        if !closed {
            let message = format!("{} sigue ocupando el puerto {port}", id.label());
            self.set_failure(id, message.clone());
            return Err(ZeexapError::process(message));
        }

        self.mark_stopped(id);
        Ok(())
    }

    pub fn stop_all(&mut self) -> Vec<(ServiceId, String)> {
        let mut failures = Vec::new();
        for id in [ServiceId::Apache, ServiceId::Php, ServiceId::Mysql] {
            if self.slot_is_external(id) {
                continue;
            }

            if let Err(error) = self.stop(id) {
                failures.push((id, error.to_string()));
            }
        }

        failures
    }

    pub fn external_services(&self) -> Vec<ServiceId> {
        ServiceId::ALL
            .into_iter()
            .filter(|id| self.slot_is_external(*id))
            .filter(|id| self.slot_is_active(*id))
            .collect()
    }

    pub fn restart(&mut self, id: ServiceId) -> Result<()> {
        self.stop(id)?;
        self.start(id)
    }

    pub fn tick(&mut self) {
        for id in ServiceId::ALL {
            self.tick_service(id);
        }
    }

    fn launch(&mut self, id: ServiceId) -> Result<()> {
        let stack = self.require_stack()?;
        let port = self.resolve_port(id)?;
        self.set_port(id, port);

        let configs = self.ensure_configs()?;
        if id == ServiceId::Mysql {
            self.ensure_mysql_not_duplicated()?;
            initialize_mysql(&stack)?;
        }

        let spec = build_spec(id, &stack, port, &configs, &self.paths)?;
        let process = ServiceProcess::spawn(&spec)?;
        let pid = process.pid();

        self.rendered_php_port = Some(self.effective_port(ServiceId::Php));

        let slot = self.slot_mut(id);
        slot.process = Some(process);
        slot.pid = Some(pid);
        slot.external = false;
        slot.state = ServiceState::Starting;
        slot.starting_since = Some(Instant::now());
        slot.port_missing_since = None;
        slot.last_error = None;

        self.state.upsert(id, pid, port);
        self.save_state();
        Ok(())
    }

    fn resolve_port(&self, id: ServiceId) -> Result<u16> {
        let preferred = self.settings.port_for(id);
        let mut reserved = Vec::new();
        for other in ServiceId::ALL {
            if other == id {
                continue;
            }

            reserved.push(self.effective_port(other));
        }

        ports::find_free(preferred, &reserved, PORT_SEARCH_SPAN)
    }

    fn refresh_apache_if_stale(&mut self) -> Result<()> {
        if !self.is_running(ServiceId::Apache) {
            return Ok(());
        }

        let current = Some(self.effective_port(ServiceId::Php));
        if current == self.rendered_php_port {
            return Ok(());
        }

        self.restart(ServiceId::Apache)
    }

    fn terminate_remaining(&mut self, id: ServiceId, port: u16) {
        let known = self.slots.get(&id).and_then(|slot| slot.pid);
        if let Some(pid) = known {
            let _ = platform::kill_tree(pid);
        }

        if !ports::is_listening(port) {
            return;
        }

        let owner = platform::pid_on_port(port);
        if let Some(owner) = owner {
            let _ = platform::kill_tree(owner);
        }
    }

    fn adopt_persisted(&mut self) {
        let entries = self.state.services.clone();
        for entry in entries {
            let id = match ServiceId::from_slug(&entry.id) {
                Some(id) => id,
                None => continue,
            };

            if !platform::pid_alive(entry.pid) {
                self.state.remove(id);
                continue;
            }

            if !ports::is_listening(entry.port) {
                self.state.remove(id);
                continue;
            }

            let slot = self.slot_mut(id);
            slot.state = ServiceState::Running;
            slot.port = entry.port;
            slot.pid = Some(entry.pid);
            slot.external = true;
            slot.started_at = Some(Instant::now());
        }

        self.save_state();
    }

    fn tick_service(&mut self, id: ServiceId) {
        if self.php_embedded() && id == ServiceId::Php {
            return;
        }

        let (state, port, external) = match self.slots.get(&id) {
            Some(slot) => (slot.state.clone(), slot.port, slot.external),
            None => return,
        };

        match state {
            ServiceState::Starting => self.tick_starting(id, port),
            ServiceState::Running => self.tick_running(id, port, external),
            ServiceState::Stopping => self.tick_stopping(id, port),
            ServiceState::Stopped | ServiceState::Failed(_) => {}
        }
    }

    fn tick_starting(&mut self, id: ServiceId, port: u16) {
        if ports::is_listening(port) {
            self.mark_running(id);
            return;
        }

        let exited = self.process_exited(id);
        let expired = self
            .slots
            .get(&id)
            .and_then(|slot| slot.starting_since)
            .map(|since| since.elapsed() > STARTUP_GRACE)
            .unwrap_or(true);

        if !exited && !expired {
            return;
        }

        let reason = self.failure_reason(id, port);
        self.discard_process(id, port);
        self.set_failure(id, reason);
    }

    fn tick_running(&mut self, id: ServiceId, port: u16, external: bool) {
        if ports::is_listening(port) {
            let slot = self.slot_mut(id);
            slot.port_missing_since = None;
            return;
        }

        if external {
            self.state.remove(id);
            self.save_state();
            self.mark_stopped(id);
            return;
        }

        let exited = self.process_exited(id);

        let missing_since = match self.slots.get(&id).and_then(|slot| slot.port_missing_since) {
            Some(since) => since,
            None => {
                let slot = self.slot_mut(id);
                slot.port_missing_since = Some(Instant::now());
                return;
            }
        };

        if !exited && missing_since.elapsed() < PORT_MISSING_GRACE {
            return;
        }

        let reason = self.failure_reason(id, port);
        self.discard_process(id, port);
        self.handle_crash(id, reason);
    }

    fn tick_stopping(&mut self, id: ServiceId, port: u16) {
        if ports::is_listening(port) {
            return;
        }

        self.mark_stopped(id);
    }

    fn handle_crash(&mut self, id: ServiceId, reason: String) {
        let slot = self.slot_mut(id);
        slot.restarts = slot.restarts.saturating_add(1);
        slot.last_error = Some(reason);

        if !self.settings.auto_restart_crashes {
            self.set_failure(id, String::from("el servicio se detuvo de forma inesperada"));
            return;
        }

        let attempts = self.slots.get(&id).map(|slot| slot.auto_restarts).unwrap_or(0);
        if attempts >= MAX_AUTO_RESTARTS {
            self.set_failure(
                id,
                format!("reinicio automatico cancelado tras {MAX_AUTO_RESTARTS} intentos"),
            );
            return;
        }

        self.slot_mut(id).auto_restarts = attempts + 1;
        self.set_state(id, ServiceState::Starting);

        if let Err(error) = self.launch(id) {
            self.set_failure(id, error.to_string());
        }
    }

    fn discard_process(&mut self, id: ServiceId, port: u16) {
        let process = self.slots.get_mut(&id).and_then(|slot| slot.process.take());
        if let Some(mut process) = process {
            let _ = process.stop();
        }

        self.terminate_remaining(id, port);
        self.state.remove(id);
        self.save_state();
    }

    fn process_exited(&mut self, id: ServiceId) -> bool {
        match self.slots.get_mut(&id).and_then(|slot| slot.process.as_mut()) {
            Some(process) => !process.is_running(),
            None => true,
        }
    }

    fn failure_reason(&self, id: ServiceId, port: u16) -> String {
        failure_reason_from_logs(&self.log_tail(id), port)
    }

    fn mark_running(&mut self, id: ServiceId) {
        let slot = self.slot_mut(id);
        slot.state = ServiceState::Running;
        slot.started_at = Some(Instant::now());
        slot.starting_since = None;
        slot.port_missing_since = None;
        slot.auto_restarts = 0;
        slot.last_error = None;
    }

    fn mark_stopped(&mut self, id: ServiceId) {
        let slot = self.slot_mut(id);
        slot.state = ServiceState::Stopped;
        slot.process = None;
        slot.pid = None;
        slot.external = false;
        slot.started_at = None;
        slot.starting_since = None;
        slot.port_missing_since = None;
        slot.auto_restarts = 0;
    }

    fn set_failure(&mut self, id: ServiceId, reason: String) {
        let slot = self.slot_mut(id);
        slot.state = ServiceState::Failed(reason.clone());
        slot.last_error = Some(reason);
        slot.process = None;
        slot.pid = None;
        slot.started_at = None;
        slot.starting_since = None;
        slot.port_missing_since = None;
    }

    fn set_state(&mut self, id: ServiceId, state: ServiceState) {
        self.slot_mut(id).state = state;
    }

    fn set_port(&mut self, id: ServiceId, port: u16) {
        self.slot_mut(id).port = port;
    }

    fn slot_mut(&mut self, id: ServiceId) -> &mut ServiceSlot {
        self.slots.entry(id).or_insert_with(|| ServiceSlot::new(self.settings.port_for(id)))
    }
}
