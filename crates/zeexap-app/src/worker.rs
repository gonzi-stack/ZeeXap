use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use eframe::egui::Context;
use zeexap_core::backup;
use zeexap_core::connections::{self, Connection, ConnectionStore};
use zeexap_core::deploy::{self, Profile};
use zeexap_core::commands::{
    Command, ConsoleLevel, ConsoleLine, DeployRequest, Event, Notice, NoticeLevel, SqlRequest,
    WorkerMessage,
};
use zeexap_core::layout::AppPaths;
use zeexap_core::logging::AppLog;
use zeexap_core::phpmyadmin;
use zeexap_core::platform;
use zeexap_core::repair;
use zeexap_core::schedule;
use zeexap_core::service::ServiceId;
use zeexap_core::settings::Settings;
use zeexap_core::supervisor::Supervisor;

const TICK: Duration = Duration::from_millis(700);

enum Control {
    Continue,
    Shutdown,
}

struct Worker {
    supervisor: Supervisor,
    settings: Settings,
    paths: AppPaths,
    events: Sender<Event>,
    log: AppLog,
    tails: BTreeMap<PathBuf, u64>,
    connections: ConnectionStore,
    connections_path: PathBuf,
    deploy_profile: Profile,
    deploy_path: PathBuf,
}

const MAX_LINES_PER_TICK: usize = 40;

struct LogSource {
    id: ServiceId,
    path: PathBuf,
}

fn effective_password(connection: &Connection, provided: &str) -> String {
    if !connection.password.is_empty() {
        return connection.password.clone();
    }

    provided.to_string()
}

fn runtime_level(line: &str) -> ConsoleLevel {
    let lower = line.to_lowercase();

    if lower.contains("[warning]") || lower.contains("[note]") || lower.contains("aviso") {
        return ConsoleLevel::Warning;
    }

    if lower.contains("error") || lower.contains("fatal") || lower.contains("failed") {
        return ConsoleLevel::Error;
    }

    if lower.contains("warn") {
        return ConsoleLevel::Warning;
    }

    ConsoleLevel::Info
}

pub fn run(
    commands: Receiver<WorkerMessage>,
    events: Sender<Event>,
    paths: AppPaths,
    settings: Settings,
    log: AppLog,
    ctx: Context,
) {
    let connections_path = connections::store_path(&paths.data());
    let deploy_path = deploy::store_path(&paths.data());
    let mut worker = Worker {
        supervisor: Supervisor::new(paths.clone(), settings.clone()),
        settings,
        paths,
        events,
        log,
        tails: BTreeMap::new(),
        connections: ConnectionStore::default(),
        connections_path,
        deploy_profile: deploy::load(&deploy_path),
        deploy_path,
    };

    worker.load_connections();
    worker.announce_start();
    worker.emit_settings();
    worker.emit_backups();
    worker.emit_connections();
    worker.emit_deploy_profile();
    worker.emit_snapshot();
    worker.start_autostart();

    loop {
        let control = match commands.recv_timeout(TICK) {
            Ok(WorkerMessage::Command(command)) => worker.handle(command),
            Err(RecvTimeoutError::Timeout) => Control::Continue,
            Err(RecvTimeoutError::Disconnected) => Control::Shutdown,
        };

        worker.supervisor.tick();
        worker.auto_backup_if_due();
        worker.tail_services();
        worker.emit_snapshot();
        ctx.request_repaint();

        if matches!(control, Control::Shutdown) {
            break;
        }
    }

    worker.supervisor.save_state();
    let _ = worker.events.send(Event::Finished);
}

impl Worker {
    fn load_connections(&mut self) {
        self.connections = ConnectionStore::load(&self.connections_path);
        let added = self.connections.detect_local();

        if added > 0 {
            let _ = self.connections.save(&self.connections_path);
            self.console_info(format!("{added} servidor(es) local(es) detectado(s)"));
        }

        self.apply_phpmyadmin_servers();
    }

    fn save_connections(&mut self) {
        match self.connections.save(&self.connections_path) {
            Ok(()) => {}
            Err(error) => self.console_error(format!("No pude guardar las conexiones: {error}")),
        }

        self.apply_phpmyadmin_servers();
        self.emit_connections();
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

    fn add_connection(&mut self, connection: Connection) {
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
                self.console_ok(format!("Conexion agregada: {label} ({endpoint}, {version})"));
            }
            Err(error) => {
                self.console_error(format!("No pude conectar con esa base: {error}"));
            }
        }
    }

    fn remove_connection(&mut self, id: &str) {
        if !self.connections.remove(id) {
            return;
        }

        self.save_connections();
        self.console_ok("Conexion eliminada");
    }

    fn open_connection(&mut self, id: &str) {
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

    fn emit_connections(&mut self) {
        let connections = self.connections.connections.clone();
        self.emit(Event::Connections(connections));
    }

    fn save_deploy_profile(&mut self, profile: Profile) {
        self.deploy_profile = profile;
        self.deploy_profile.normalize();

        match deploy::save(&self.deploy_path, &self.deploy_profile) {
            Ok(()) => self.console_ok("Perfil de despliegue guardado"),
            Err(error) => self.console_error(format!("No pude guardar el perfil: {error}")),
        }

        self.emit_deploy_profile();
    }

    fn test_deploy(&mut self, request: DeployRequest) {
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

    fn deploy(&mut self, request: DeployRequest) {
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

    fn emit_deploy_profile(&mut self) {
        let profile = self.deploy_profile.clone();
        self.emit(Event::DeployProfile(Box::new(profile)));
    }

    fn connection_for(&self, id: &str) -> Option<Connection> {
        self.connections.find(id).cloned()
    }

    fn run_sql(&mut self, request: SqlRequest) {
        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => {
                self.console_error("No hay instalacion detectada");
                return;
            }
        };

        let connection = match self.connection_for(&request.connection_id) {
            Some(connection) => connection,
            None => {
                self.console_error("Esa conexion ya no existe");
                return;
            }
        };

        let password = effective_password(&connection, &request.password);
        let result = zeexap_core::sql::execute(
            &stack,
            &connection,
            &password,
            &request.database,
            &request.sql,
            request.limit,
        );

        match result {
            Ok(result) => {
                self.console_ok(format!(
                    "Consulta en {}: {}",
                    connection.name,
                    result.summary()
                ));
                self.emit(Event::SqlResult(Box::new(result)));
            }
            Err(error) => {
                self.console_error(format!("Error de SQL: {error}"));
                self.emit(Event::SqlResult(Box::new(zeexap_core::sql::QueryResult {
                    message: error.to_string(),
                    ..zeexap_core::sql::QueryResult::default()
                })));
            }
        }
    }

    fn load_sql_schema(&mut self, request: SqlRequest) {
        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => return,
        };

        let connection = match self.connection_for(&request.connection_id) {
            Some(connection) => connection,
            None => return,
        };

        let password = effective_password(&connection, &request.password);
        match zeexap_core::sql::schema(&stack, &connection, &password, &request.database) {
            Ok(schema) => self.emit(Event::SqlSchema(Box::new(schema))),
            Err(error) => self.console_warn(format!("No pude leer la estructura: {error}")),
        }
    }

    fn announce_start(&mut self) {
        self.seed_tails();
        self.console_info(format!("zeexap {} iniciado", zeexap_core::APP_VERSION));

        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => {
                self.console_error(
                    "No encontre Apache, MariaDB y PHP. Revisa la carpeta en Ajustes.",
                );
                return;
            }
        };

        self.console_ok(format!("Instalacion encontrada en {}", stack.root.display()));

        let snapshot = self.supervisor.snapshot();
        for status in &snapshot.services {
            if status.id == ServiceId::Php || !status.external {
                continue;
            }

            self.console_info(format!(
                "{} ya estaba en ejecucion (puerto {})",
                status.id.label(),
                status.port
            ));
        }
    }

    fn handle(&mut self, command: Command) -> Control {
        match command {
            Command::Start(id) => self.with_busy(format!("Iniciando {}", id.label()), |worker| {
                worker.start_service(id);
            }),
            Command::Stop(id) => self.with_busy(format!("Deteniendo {}", id.label()), |worker| {
                worker.stop_service(id);
            }),
            Command::Restart(id) => {
                self.with_busy(format!("Reiniciando {}", id.label()), |worker| {
                    worker.stop_service(id);
                    worker.start_service(id);
                })
            }
            Command::StartAll => self.with_busy(String::from("Levantando servicios"), |worker| {
                let failures = worker.supervisor.start_all();
                worker.report_batch(failures, String::from("Servicios iniciados"));
            }),
            Command::Refresh => {
                self.supervisor.reload_stack();
                self.emit_snapshot();
                self.emit_backups();
                Control::Continue
            }
            Command::CreateBackup => self.with_busy(String::from("Creando respaldo"), |worker| {
                worker.create_backup(false);
            }),
            Command::RestoreBackup(path) => {
                self.with_busy(String::from("Restaurando respaldo"), |worker| {
                    worker.restore_backup(&path);
                })
            }
            Command::DeleteBackup(path) => {
                match backup::delete(&path) {
                    Ok(()) => self.console_ok("Respaldo eliminado"),
                    Err(error) => self.console_error(format!("No pude borrar el respaldo: {error}")),
                }
                self.emit_backups();
                Control::Continue
            }
            Command::RunRepair => self.with_busy(String::from("Revisando el entorno"), |worker| {
                worker.run_repair();
            }),
            Command::AddConnection(connection) => {
                self.add_connection(*connection);
                Control::Continue
            }
            Command::RemoveConnection(id) => {
                self.remove_connection(&id);
                Control::Continue
            }
            Command::OpenConnection(id) => {
                self.open_connection(&id);
                Control::Continue
            }
            Command::RefreshConnections => {
                self.load_connections();
                self.emit_connections();
                Control::Continue
            }
            Command::SaveDeployProfile(profile) => {
                self.save_deploy_profile(*profile);
                Control::Continue
            }
            Command::TestDeploy(request) => {
                self.with_busy(String::from("Probando el servidor"), |worker| {
                    worker.test_deploy(*request);
                })
            }
            Command::RunSql(request) => {
                self.with_busy(String::from("Ejecutando consulta"), |worker| {
                    worker.run_sql(*request);
                })
            }
            Command::LoadSqlSchema(request) => {
                self.with_busy(String::from("Leyendo la estructura"), |worker| {
                    worker.load_sql_schema(*request);
                })
            }
            Command::Deploy(request) => {
                self.with_busy(String::from("Desplegando"), |worker| {
                    worker.deploy(*request);
                })
            }
            Command::OpenPhpMyAdmin => {
                self.open_phpmyadmin();
                Control::Continue
            }
            Command::InstallPhpMyAdmin => {
                self.install_phpmyadmin();
                Control::Continue
            }
            Command::OpenSite => {
                self.open_site();
                Control::Continue
            }
            Command::SaveSettings(settings) => {
                self.save_settings(*settings);
                Control::Continue
            }
            Command::SetStackRoot(root) => {
                self.set_stack_root(root);
                Control::Continue
            }
            Command::ReloadStack => {
                self.supervisor.reload_stack();
                self.emit_snapshot();
                self.console_info("Instalacion vuelta a detectar");
                Control::Continue
            }
            Command::Shutdown => {
                self.supervisor.stop_all();
                self.supervisor.save_state();
                Control::Shutdown
            }
        }
    }

    fn with_busy(&mut self, message: String, task: impl FnOnce(&mut Self)) -> Control {
        self.emit(Event::Busy(Some(message)));
        task(self);
        self.emit(Event::Busy(None));
        self.emit_snapshot();
        Control::Continue
    }

    fn seed_tails(&mut self) {
        for source in self.log_sources() {
            let length = std::fs::metadata(&source.path)
                .map(|meta| meta.len())
                .unwrap_or(0);
            self.tails.insert(source.path, length);
        }
    }

    fn start_service(&mut self, id: ServiceId) {
        let preferred = self.supervisor.effective_port(id);

        match self.supervisor.start(id) {
            Ok(()) => {
                let port = self.supervisor.effective_port(id);
                if port != preferred {
                    self.console_warn(format!(
                        "{} no pudo usar el puerto {preferred}; se asigno el {port}",
                        id.label()
                    ));
                }
                self.console_ok(format!("{} en ejecucion (puerto {port})", id.label()));
            }
            Err(error) => {
                self.console_error(format!("{} no pudo iniciarse: {error}", id.label()));
            }
        }
    }

    fn stop_service(&mut self, id: ServiceId) {
        match self.supervisor.stop(id) {
            Ok(()) => self.console_ok(format!("{} detenido", id.label())),
            Err(error) => self.console_error(format!("{} no pudo detenerse: {error}", id.label())),
        }
    }

    fn report_batch(&mut self, failures: Vec<(ServiceId, String)>, success: String) {
        if failures.is_empty() {
            self.console_ok(success);
            return;
        }

        for (id, error) in failures {
            self.console_error(format!("{} no pudo iniciarse: {error}", id.label()));
        }
    }

    fn create_backup(&mut self, automatic: bool) {
        match backup::create(&self.supervisor, self.settings.auto_backup_include_htdocs) {
            Ok(info) => {
                let _ = backup::prune(&self.paths.backups_dir(), self.settings.auto_backup_keep);
                self.supervisor.state_mut().last_backup = Some(schedule::now().to_rfc3339());
                self.supervisor.save_state();
                self.emit_backups();
                let prefix = match automatic {
                    true => "Respaldo automatico listo",
                    false => "Respaldo creado",
                };
                self.console_ok(format!("{prefix}: {}", info.file_name));
            }
            Err(error) => {
                self.console_error(format!("No pude crear el respaldo: {error}"));
            }
        }
    }

    fn restore_backup(&mut self, path: &std::path::Path) {
        match backup::restore(&mut self.supervisor, path) {
            Ok(()) => {
                self.supervisor.reload_stack();
                self.console_ok("Respaldo restaurado. Inicia los servicios para usarlo.");
            }
            Err(error) => self.console_error(format!("No pude restaurar: {error}")),
        }
    }

    fn run_repair(&mut self) {
        let report = repair::run(&mut self.supervisor);
        let summary = report.summary();
        self.emit(Event::Repair(Box::new(report)));
        self.emit_backups();
        self.console_info(format!("Revision completada: {summary}"));
    }

    fn open_phpmyadmin(&mut self) {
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

    fn install_phpmyadmin(&mut self) {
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

    fn open_site(&mut self) {
        let port = self.supervisor.effective_port(ServiceId::Apache);
        let url = zeexap_core::ports::probe_url("localhost", port);
        match platform::open_target(&url) {
            Ok(()) => self.console_info(format!("Abriendo {url}")),
            Err(error) => self.console_error(format!("No pude abrir el navegador: {error}")),
        }
    }

    fn save_settings(&mut self, settings: Settings) {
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

    fn set_stack_root(&mut self, root: Option<std::path::PathBuf>) {
        self.settings.stack_root = root;
        self.save_settings(self.settings.clone());
    }

    fn restart_apache_if_running(&mut self) {
        let running = self
            .supervisor
            .snapshot()
            .status(ServiceId::Apache)
            .map(|status| status.state.is_active())
            .unwrap_or(false);

        if !running {
            return;
        }

        let _ = self.supervisor.restart(ServiceId::Apache);
        self.console_info("Apache reiniciado para aplicar la nueva configuracion");
    }

    fn start_autostart(&mut self) {
        let autostart = self.settings.autostart.clone();
        if autostart.is_empty() {
            return;
        }

        for id in autostart {
            let _ = self.supervisor.start(id);
        }

        self.supervisor.tick();
        self.emit_snapshot();
        self.console_info("Servicios de inicio automatico procesados");
    }

    fn auto_backup_if_due(&mut self) {
        if !self.settings.auto_backup_enabled {
            return;
        }

        let last = self
            .supervisor
            .state()
            .last_backup
            .clone()
            .and_then(|value| schedule::parse_timestamp(&value));

        if !schedule::is_due(last, self.settings.auto_backup_interval_minutes, schedule::now()) {
            return;
        }

        self.console_info("Iniciando respaldo automatico");
        self.create_backup(true);
    }

    fn tail_services(&mut self) {
        for source in self.log_sources() {
            self.tail_file(&source);
        }
    }

    fn log_sources(&self) -> Vec<LogSource> {
        let mut sources = Vec::new();

        for id in ServiceId::SHOWN {
            sources.push(self.source(id, id.slug()));

            match id {
                ServiceId::Apache => sources.push(self.source(id, "apache-error.log")),
                ServiceId::Mysql => sources.push(self.source(id, "mysql-error.log")),
                _ => {}
            }
        }

        sources
    }

    fn source(&self, id: ServiceId, name: &str) -> LogSource {
        let file = match name.contains('.') {
            true => name.to_string(),
            false => format!("{name}.log"),
        };

        LogSource {
            id,
            path: self.paths.logs_dir().join(file),
        }
    }

    fn tail_file(&mut self, source: &LogSource) {
        let mut file = match std::fs::File::open(&source.path) {
            Ok(file) => file,
            Err(_) => return,
        };

        let length = match file.metadata() {
            Ok(metadata) => metadata.len(),
            Err(_) => return,
        };

        let offset = self.tails.get(&source.path).copied().unwrap_or(0);
        if length <= offset {
            return;
        }

        if file.seek(SeekFrom::Start(offset)).is_err() {
            return;
        }

        let mut buffer = String::new();
        if file.read_to_string(&mut buffer).is_err() {
            return;
        }

        self.tails.insert(source.path.clone(), length);

        let mut emitted = 0;
        for line in buffer.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            let level = runtime_level(trimmed);
            let entry = ConsoleLine::new(level, source.id.label(), trimmed.to_string());
            self.emit(Event::Console(entry));

            emitted += 1;
            if emitted >= MAX_LINES_PER_TICK {
                break;
            }
        }
    }

    fn console_info(&mut self, message: impl Into<String>) {        self.console(ConsoleLevel::Info, message);
    }

    fn console_ok(&mut self, message: impl Into<String>) {
        self.console(ConsoleLevel::Success, message);
    }

    fn console_warn(&mut self, message: impl Into<String>) {
        self.console(ConsoleLevel::Warning, message);
    }

    fn console_error(&mut self, message: impl Into<String>) {
        self.console(ConsoleLevel::Error, message);
    }

    fn console(&mut self, level: ConsoleLevel, message: impl Into<String>) {
        let text = message.into();
        match level {
            ConsoleLevel::Info | ConsoleLevel::Success => self.log.info(&text),
            ConsoleLevel::Warning => self.log.warn(&text),
            ConsoleLevel::Error => self.log.error(&text),
        }

        self.emit(Event::Console(ConsoleLine::new(
            level,
            String::from("zeexap"),
            text.clone(),
        )));
        self.emit(Event::Notice(Notice {
            level: match level {
                ConsoleLevel::Info | ConsoleLevel::Warning => NoticeLevel::Info,
                ConsoleLevel::Success => NoticeLevel::Success,
                ConsoleLevel::Error => NoticeLevel::Error,
            },
            text,
        }));
    }

    fn emit(&mut self, event: Event) {
        let _ = self.events.send(event);
    }

    fn emit_snapshot(&mut self) {
        let snapshot = self.supervisor.snapshot();
        self.emit(Event::Snapshot(Box::new(snapshot)));
    }

    fn emit_backups(&mut self) {
        let backups = backup::list(&self.paths.backups_dir());
        self.emit(Event::Backups(backups));
    }

    fn emit_settings(&mut self) {
        self.emit(Event::Settings(Box::new(self.settings.clone())));
    }
}
