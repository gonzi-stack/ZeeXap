use std::time::Instant;

use crate::error::Result;
use crate::ports;
use crate::service::{ServiceId, ServiceState};
use crate::PORT_SEARCH_SPAN;

use super::status::failure_reason_from_logs;
use super::{
    ServiceSlot, Supervisor, HEALTH_PROBE_INTERVAL, MAX_AUTO_RESTARTS, PORT_MISSING_GRACE,
    STARTUP_GRACE,
};

impl Supervisor {
    pub(crate) fn resolve_port(&self, id: ServiceId) -> Result<u16> {
        let preferred = self.preferred_port(id);
        let mut reserved = Vec::new();
        for other in ServiceId::ALL {
            if other == id {
                continue;
            }

            reserved.push(self.effective_port(other));
        }

        ports::find_free(preferred, &reserved, PORT_SEARCH_SPAN)
    }
    pub(crate) fn tick_service(&mut self, id: ServiceId) {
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

    pub(crate) fn tick_starting(&mut self, id: ServiceId, port: u16) {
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

    pub(crate) fn tick_running(&mut self, id: ServiceId, port: u16, external: bool) {
        if external && self.external_still_alive(id) {
            return;
        }

        if !external && self.process_exited(id) {
            self.fail_running(id, port);
            return;
        }

        let probe_due = self
            .slots
            .get(&id)
            .and_then(|slot| slot.last_port_check)
            .map(|when| when.elapsed() >= HEALTH_PROBE_INTERVAL)
            .unwrap_or(true);

        if !probe_due {
            return;
        }

        self.slot_mut(id).last_port_check = Some(Instant::now());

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

        let missing_since = match self.slots.get(&id).and_then(|slot| slot.port_missing_since) {
            Some(since) => since,
            None => {
                let slot = self.slot_mut(id);
                slot.port_missing_since = Some(Instant::now());
                return;
            }
        };

        if missing_since.elapsed() < PORT_MISSING_GRACE {
            return;
        }

        self.fail_running(id, port);
    }

    fn fail_running(&mut self, id: ServiceId, port: u16) {
        let reason = self.failure_reason(id, port);
        self.discard_process(id, port);
        self.handle_crash(id, reason);
    }

    fn external_still_alive(&mut self, id: ServiceId) -> bool {
        let pid = match self.slots.get(&id).and_then(|slot| slot.pid) {
            Some(pid) => pid,
            None => return false,
        };

        if crate::platform::pid_alive(pid) {
            return true;
        }

        self.state.remove(id);
        self.save_state();
        self.mark_stopped(id);
        true
    }

    pub(crate) fn tick_stopping(&mut self, id: ServiceId, port: u16) {
        if ports::is_listening(port) {
            return;
        }

        self.mark_stopped(id);
    }

    pub(crate) fn handle_crash(&mut self, id: ServiceId, reason: String) {
        let slot = self.slot_mut(id);
        slot.restarts = slot.restarts.saturating_add(1);
        slot.last_error = Some(reason);

        if !self.settings.auto_restart_crashes {
            self.set_failure(
                id,
                String::from("el servicio se detuvo de forma inesperada"),
            );
            return;
        }

        let attempts = self
            .slots
            .get(&id)
            .map(|slot| slot.auto_restarts)
            .unwrap_or(0);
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

    pub(crate) fn discard_process(&mut self, id: ServiceId, port: u16) {
        let process = self.slots.get_mut(&id).and_then(|slot| slot.process.take());
        if let Some(mut process) = process {
            let _ = process.stop();
        }

        self.terminate_remaining(id, port);
        self.state.remove(id);
        self.save_state();
    }

    pub(crate) fn process_exited(&mut self, id: ServiceId) -> bool {
        match self
            .slots
            .get_mut(&id)
            .and_then(|slot| slot.process.as_mut())
        {
            Some(process) => !process.is_running(),
            None => true,
        }
    }

    pub(crate) fn failure_reason(&self, id: ServiceId, port: u16) -> String {
        failure_reason_from_logs(&self.log_tail(id), port)
    }

    pub(crate) fn mark_running(&mut self, id: ServiceId) {
        let slot = self.slot_mut(id);
        slot.state = ServiceState::Running;
        slot.started_at = Some(Instant::now());
        slot.starting_since = None;
        slot.port_missing_since = None;
        slot.last_port_check = Some(Instant::now());
        slot.auto_restarts = 0;
        slot.last_error = None;
    }

    pub(crate) fn mark_stopped(&mut self, id: ServiceId) {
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

    pub(crate) fn set_failure(&mut self, id: ServiceId, reason: String) {
        let slot = self.slot_mut(id);
        slot.state = ServiceState::Failed(reason.clone());
        slot.last_error = Some(reason);
        slot.process = None;
        slot.pid = None;
        slot.started_at = None;
        slot.starting_since = None;
        slot.port_missing_since = None;
    }

    pub(crate) fn set_state(&mut self, id: ServiceId, state: ServiceState) {
        self.slot_mut(id).state = state;
    }

    pub(crate) fn set_port(&mut self, id: ServiceId, port: u16) {
        self.slot_mut(id).port = port;
    }

    pub(crate) fn slot_mut(&mut self, id: ServiceId) -> &mut ServiceSlot {
        self.slots
            .entry(id)
            .or_insert_with(|| ServiceSlot::new(self.settings.port_for(id)))
    }
}
