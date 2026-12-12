use zeexap_core::commands::Event;
use zeexap_core::connections::{self, Connection, ConnectionStore};
use zeexap_core::platform;
use zeexap_core::service::ServiceId;

use super::Worker;

impl Worker {
    pub(super) fn load_connections(&mut self) {
        self.connections = ConnectionStore::load(&self.connections_path);
        let added = self.connections.detect_local();

        if added > 0 {
            let _ = self.connections.save(&self.connections_path);
            self.console_info(format!("{added} servidor(es) local(es) detectado(s)"));
        }

        self.apply_phpmyadmin_servers();
    }

    pub(super) fn save_connections(&mut self) {
        match self.connections.save(&self.connections_path) {
            Ok(()) => {}
            Err(error) => self.console_error(format!("No pude guardar las conexiones: {error}")),
        }

        self.apply_phpmyadmin_servers();
        self.emit_connections();
    }

    pub(super) fn add_connection(&mut self, connection: Connection) {
        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => {
                self.console_error("No hay instalacion detectada para probar la conexion");
                return;
            }
        };

        self.emit(Event::Busy(Some(String::from("Probando conexion"))));
        let candidate = connection.normalized();
        let result = connections::probe::probe(&stack, &candidate);
        self.emit(Event::Busy(None));

        match result {
            Ok(version) => {
                let label = candidate.name.clone();
                let endpoint = candidate.endpoint();
                self.connections.upsert(candidate);
                self.save_connections();
                self.console_ok(format!(
                    "Conexion agregada: {label} ({endpoint}, {version})"
                ));
            }
            Err(error) => {
                self.console_error(format!("No pude conectar con esa base: {error}"));
            }
        }
    }

    pub(super) fn remove_connection(&mut self, id: &str) {
        if !self.connections.remove(id) {
            return;
        }

        self.save_connections();
        self.console_ok("Conexion eliminada");
    }

    pub(super) fn open_connection(&mut self, id: &str) {
        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => return,
        };

        let index = match connections::server_index(&self.connections, &stack, id) {
            Some(index) => index,
            None => return,
        };

        let port = self.supervisor.effective_port(ServiceId::Apache);
        let running = self
            .supervisor
            .snapshot()
            .status(ServiceId::Apache)
            .map(|status| status.state.is_running())
            .unwrap_or(false);

        if !running {
            self.console_warn("Inicia Apache para abrir phpMyAdmin");
            return;
        }

        let url = format!("http://127.0.0.1:{port}/phpmyadmin/index.php?server={index}");
        match platform::open_target(&url) {
            Ok(()) => self.console_info(format!("Abriendo {url}")),
            Err(error) => self.console_error(format!("No pude abrir el navegador: {error}")),
        }
    }

    pub(super) fn emit_connections(&mut self) {
        let connections = self.connections.connections.clone();
        self.emit(Event::Connections(connections));
    }

    pub(super) fn connection_for(&self, id: &str) -> Option<Connection> {
        self.connections.find(id).cloned()
    }

    fn apply_phpmyadmin_servers(&mut self) {
        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => return,
        };

        if let Err(error) = connections::phpmyadmin_block::apply(&stack, &self.connections) {
            self.console_warn(format!("No pude actualizar phpMyAdmin: {error}"));
        }
    }
}
