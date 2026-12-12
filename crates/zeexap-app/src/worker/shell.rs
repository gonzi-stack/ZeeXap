use zeexap_core::commands::{ConsoleLevel, ConsoleLine, Event};
use zeexap_core::phpmyadmin;
use zeexap_core::platform;
use zeexap_core::service::ServiceId;
use zeexap_core::settings::Settings;

use super::Worker;

impl Worker {
    pub(super) fn open_phpmyadmin(&mut self) {
        let snapshot = self.supervisor.snapshot();
        if !snapshot.phpmyadmin_available {
            self.console_warn(
                "phpMyAdmin necesita Apache y MariaDB en ejecucion. Inicia los dos servicios.",
            );
            return;
        }

        let url = match snapshot.phpmyadmin_url {
            Some(url) => url,
            None => return,
        };

        self.prepare_phpmyadmin();

        match platform::open_target(&url) {
            Ok(()) => self.console_info(format!("Abriendo {url}")),
            Err(error) => self.console_error(format!("No pude abrir el navegador: {error}")),
        }
    }

    pub(super) fn install_phpmyadmin(&mut self) {
        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => {
                self.console_error("Primero define la carpeta de la instalacion en Ajustes.");
                return;
            }
        };

        self.emit(Event::Busy(Some(String::from("Descargando phpMyAdmin"))));
        self.console_info("Descargando phpMyAdmin desde el sitio oficial");
        let result = phpmyadmin::install(&stack);
        self.emit(Event::Busy(None));

        match result {
            Ok(path) => {
                self.supervisor.reload_stack();
                self.console_ok(format!("phpMyAdmin instalado en {}", path.display()));
                self.restart_apache_if_running();
            }
            Err(error) => self.console_error(format!("No pude instalar phpMyAdmin: {error}")),
        }

        self.emit_snapshot();
    }

    pub(super) fn open_site(&mut self) {
        let port = self.supervisor.effective_port(ServiceId::Apache);
        let url = zeexap_core::ports::probe_url("localhost", port);
        match platform::open_target(&url) {
            Ok(()) => self.console_info(format!("Abriendo {url}")),
            Err(error) => self.console_error(format!("No pude abrir el navegador: {error}")),
        }
    }

    pub(super) fn save_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.settings.normalize();

        match self.settings.save(&self.paths.settings_file()) {
            Ok(()) => self.console_ok("Ajustes guardados"),
            Err(error) => self.console_error(format!("No pude guardar los ajustes: {error}")),
        }

        self.supervisor.apply_settings(self.settings.clone());
        self.emit_settings();
        self.emit_snapshot();
    }

    pub(super) fn set_stack_root(&mut self, root: Option<std::path::PathBuf>) {
        self.settings.stack_root = root;
        self.save_settings(self.settings.clone());
    }

    pub(super) fn emit_settings(&mut self) {
        self.emit(Event::Settings(Box::new(self.settings.clone())));
    }

    pub(super) fn install_stack(&mut self) {
        let root = zeexap_core::stack::target_root();
        self.console_info(format!(
            "Descargando Apache, PHP y MariaDB en {}",
            root.display()
        ));

        let events = self.events.clone();
        let mut progress = |message: &str| {
            let entry = ConsoleLine::new(
                ConsoleLevel::Info,
                String::from("zeexap"),
                message.to_string(),
            );
            let _ = events.send(Event::Console(entry));
        };

        match zeexap_core::stack::install(&root, &mut progress) {
            Ok(installed) => {
                self.settings.stack_root = Some(installed.root.clone());
                let _ = self.settings.save(&self.paths.settings_file());
                self.supervisor.apply_settings(self.settings.clone());
                self.emit_settings();
                self.emit_snapshot();
                self.console_ok(format!(
                    "Pila lista en {}. htdocs: {}",
                    installed.root.display(),
                    installed.htdocs.display()
                ));
            }
            Err(error) => self.console_error(format!("No pude descargar la pila: {error}")),
        }
    }

    fn prepare_phpmyadmin(&mut self) {
        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => return,
        };

        if !phpmyadmin::declares_control_user(&stack) {
            return;
        }

        let port = self.supervisor.effective_port(ServiceId::Mysql);
        match phpmyadmin::ensure_control_user(&stack, port) {
            Ok(true) => self.console_ok("Usuario interno de phpMyAdmin preparado"),
            Ok(false) => {}
            Err(error) => self.console_warn(format!("phpMyAdmin usara modo basico: {error}")),
        }
    }
}
