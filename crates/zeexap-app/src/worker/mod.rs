mod backups;
mod deployment;
mod servers;
mod services;
mod shell;
mod sql;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use eframe::egui::Context;
use zeexap_core::commands::{
    Command, ConsoleLevel, ConsoleLine, Event, Notice, NoticeLevel, WorkerMessage,
};
use zeexap_core::connections::{self, Connection, ConnectionStore};
use zeexap_core::deploy::{self, Profile};
use zeexap_core::layout::AppPaths;
use zeexap_core::logging::AppLog;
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

fn effective_password(connection: &Connection, provided: &str) -> String {
    if !connection.password.is_empty() {
        return connection.password.clone();
    }

    provided.to_string()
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
    worker.detect_servers();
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
                self.delete_backup(&path);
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
            Command::Deploy(request) => self.with_busy(String::from("Desplegando"), |worker| {
                worker.deploy(*request);
            }),
            Command::InstallStack => {
                self.with_busy(String::from("Descargando la pila"), |worker| {
                    worker.install_stack();
                })
            }
            Command::DetectServers => {
                self.detect_servers();
                Control::Continue
            }
            Command::InspectServer(profile) => {
                self.with_busy(String::from("Conectando con el servidor"), |worker| {
                    worker.inspect_server(*profile);
                })
            }
            Command::ListServerFiles(dir) => {
                self.with_busy(String::from("Leyendo archivos del servidor"), |worker| {
                    worker.list_server_files(dir);
                })
            }
            Command::CompareServer(dir) => {
                self.with_busy(String::from("Comparando con el servidor"), |worker| {
                    worker.compare_server(dir);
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

    fn console_info(&mut self, message: impl Into<String>) {
        self.console(ConsoleLevel::Info, message);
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
            level: notice_level(level),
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
}

fn notice_level(level: ConsoleLevel) -> NoticeLevel {
    match level {
        ConsoleLevel::Info | ConsoleLevel::Warning => NoticeLevel::Info,
        ConsoleLevel::Success => NoticeLevel::Success,
        ConsoleLevel::Error => NoticeLevel::Error,
    }
}
