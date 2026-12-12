use zeexap_core::commands::{ConsoleLevel, ConsoleLine, DeployRequest, Event};
use zeexap_core::deploy::{self, Profile};

use super::Worker;

impl Worker {
    pub(super) fn save_deploy_profile(&mut self, profile: Profile) {
        self.deploy_profile = profile;
        self.deploy_profile.normalize();

        match deploy::save(&self.deploy_path, &self.deploy_profile) {
            Ok(()) => self.console_ok("Perfil de despliegue guardado"),
            Err(error) => self.console_error(format!("No pude guardar el perfil: {error}")),
        }

        self.emit_deploy_profile();
    }

    pub(super) fn test_deploy(&mut self, request: DeployRequest) {
        let mut profile = request.profile;
        profile.normalize();

        self.console_info(format!(
            "Probando {}@{}:{}",
            profile.user, profile.host, profile.ssh_port
        ));

        match deploy::ssh::test(&profile) {
            Ok(hello) => self.console_ok(format!("Conexion SSH correcta: {hello}")),
            Err(error) => self.console_error(error.to_string()),
        }
    }

    pub(super) fn deploy(&mut self, request: DeployRequest) {
        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => {
                self.console_error("No hay instalacion detectada");
                return;
            }
        };

        if let Err(error) = self.supervisor.ensure_configs() {
            self.console_error(format!("No pude preparar la configuracion: {error}"));
            return;
        }

        let my_ini = self.paths.conf_dir().join("my.ini");
        let options = deploy::run::Options {
            profile: request.profile,
            database_password: request.database_password,
            simulate: request.simulate,
        };

        let events = self.events.clone();
        let mut progress = |message: &str| {
            let entry = ConsoleLine::new(
                ConsoleLevel::Info,
                String::from("despliegue"),
                message.to_string(),
            );
            let _ = events.send(Event::Console(entry));
        };

        match deploy::run::run(&stack, &my_ini, &options, &mut progress) {
            Ok(summary) if summary.simulated => {
                self.console_info(format!("Simulacion: se publicaria en {}", summary.url));
            }
            Ok(summary) => {
                if let Some(backup) = summary.backup.clone() {
                    self.console_info(format!("Respaldo previo en el servidor: {backup}"));
                }
                self.console_ok(format!("Despliegue completado en {}", summary.url));
            }
            Err(error) => self.console_error(format!("El despliegue fallo: {error}")),
        }
    }

    pub(super) fn emit_deploy_profile(&mut self) {
        let profile = self.deploy_profile.clone();
        self.emit(Event::DeployProfile(Box::new(profile)));
    }
}
