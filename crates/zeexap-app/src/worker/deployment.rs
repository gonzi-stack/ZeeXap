use zeexap_core::commands::{ConsoleLevel, ConsoleLine, DeployRequest, Event, RemoteListing};
use zeexap_core::deploy::detect::DetectedServer;
use zeexap_core::deploy::files::ChangeKind;
use zeexap_core::deploy::{self, Profile};

use super::Worker;

fn profile_from(server: &DetectedServer) -> Profile {
    let mut profile = Profile {
        name: server.label.clone(),
        host: server.host.clone(),
        ssh_port: server.port,
        user: server.user.clone(),
        key_path: server.key_path.clone(),
        ..Profile::default()
    };

    profile.normalize();
    profile
}

impl Worker {
    pub(super) fn detect_servers(&mut self) {
        let servers = deploy::detect::detect_servers();
        let total = servers.len();

        match total {
            0 => self.console_warn("No encontre conexiones SSH guardadas en este equipo"),
            _ => self.console_info(format!("Encontre {total} servidor(es) guardado(s)")),
        }

        let adopt = !self.deploy_profile.is_ready();
        let first = servers.first().cloned();

        self.emit(Event::DetectedServers(servers));

        if !adopt {
            return;
        }

        let server = match first {
            Some(server) => server,
            None => return,
        };

        self.deploy_profile = profile_from(&server);
        let _ = deploy::save(&self.deploy_path, &self.deploy_profile);
        self.emit_deploy_profile();
        self.console_ok(format!(
            "Use {} con la llave {}",
            self.deploy_profile.host, self.deploy_profile.key_path
        ));
    }

    pub(super) fn inspect_server(&mut self, profile: Profile) {
        let mut profile = profile;
        profile.normalize();

        if !profile.is_ready() {
            self.console_error("Completa el host y el usuario SSH antes de conectar");
            return;
        }

        self.console_info(format!("Conectando a {}", profile.host));
        let started = std::time::Instant::now();

        match deploy::inspect::inspect(&profile) {
            Ok(report) => {
                for line in report.console_lines() {
                    self.console_info(line);
                }

                self.console_ok(format!(
                    "{} respondio en {:.1}s",
                    profile.host,
                    started.elapsed().as_secs_f32()
                ));
                self.emit(Event::ServerReport(Box::new(report)));
            }
            Err(error) => {
                self.console_error(format!("No pude conectarme: {error}"));
                self.emit(Event::ServerReport(Box::new(deploy::inspect::Report {
                    host: profile.host.clone(),
                    user: profile.user.clone(),
                    sections: Vec::new(),
                    lines: vec![error.to_string()],
                })));
            }
        }

        self.emit_deploy_profile();
    }

    pub(super) fn list_server_files(&mut self, remote_dir: String) {
        let profile = self.deploy_profile.clone();
        if !profile.is_ready() {
            self.console_error("Primero completa el servidor en Despliegue");
            return;
        }

        self.console_info(format!("Leyendo {remote_dir} en el servidor"));

        match deploy::files::list_remote(&profile, &remote_dir) {
            Ok(entries) => {
                self.console_ok(format!(
                    "{} entradas en {remote_dir}",
                    entries.len()
                ));
                self.emit(Event::ServerFiles(Box::new(RemoteListing {
                    dir: remote_dir,
                    entries,
                })));
            }
            Err(error) => self.console_error(format!("No pude leer el servidor: {error}")),
        }
    }

    pub(super) fn compare_server(&mut self, remote_dir: String) {
        let profile = self.deploy_profile.clone();
        if !profile.is_ready() {
            self.console_error("Primero completa el servidor en Despliegue");
            return;
        }

        let local_root = match self.supervisor.stack() {
            Some(stack) => stack.htdocs.clone(),
            None => {
                self.console_error("No hay instalacion detectada para comparar");
                return;
            }
        };

        self.console_info(format!(
            "Comparando {} con {remote_dir}",
            local_root.display()
        ));

        match deploy::files::compare(&profile, &local_root, &remote_dir) {
            Ok(report) => {
                self.console_ok(format!("Diferencias: {}", report.summary()));

                for change in report.changes.iter().filter(|change| change.kind != ChangeKind::Igual).take(20) {
                    self.console_info(format!(
                        "{} {}",
                        change.kind.marker(),
                        change.path
                    ));
                }

                self.emit(Event::ServerCompare(Box::new(report)));
            }
            Err(error) => self.console_error(format!("No pude comparar: {error}")),
        }
    }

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
