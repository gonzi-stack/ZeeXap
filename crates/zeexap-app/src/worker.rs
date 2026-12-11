use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

use eframe::egui::Context;
use zeexap_core::backup;
use zeexap_core::commands::{Command, Event, Notice, WorkerMessage};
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
}

pub fn run(
    commands: Receiver<WorkerMessage>,
    events: Sender<Event>,
    paths: AppPaths,
    settings: Settings,
    log: AppLog,
    ctx: Context,
) {
    let mut worker = Worker {
        supervisor: Supervisor::new(paths.clone(), settings.clone()),
        settings,
        paths,
        events,
        log,
    };

    worker.emit_settings();
    worker.emit_backups();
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
                let result = worker.supervisor.start(id);
                worker.report(result, format!("{} en ejecucion", id.label()), format!("{} no pudo iniciarse", id.label()));
            }),
            Command::Stop(id) => self.with_busy(format!("Deteniendo {}", id.label()), |worker| {
                worker.report_stop(id);
            }),
            Command::Restart(id) => self.with_busy(format!("Reiniciando {}", id.label()), |worker| {
                let result = worker.supervisor.restart(id);
                worker.report(result, format!("{} reiniciado", id.label()), format!("{} no pudo reiniciarse", id.label()));
            }),
            Command::StartAll => self.with_busy(String::from("Levantando servicios"), |worker| {
                let failures = worker.supervisor.start_all();
                worker.report_batch(failures, String::from("Todos los servicios estan activos"));
            }),
            Command::StopAll => self.with_busy(String::from("Deteniendo servicios"), |worker| {
                let failures = worker.supervisor.stop_all();
                worker.report_batch(failures, String::from("Todos los servicios se detuvieron"));
                worker.notify_external_left();
            }),
            Command::Refresh => {
                self.reload_stack_if_needed();
                self.emit_snapshot();
                self.emit_backups();
                Control::Continue
            }
            Command::CreateBackup => self.with_busy(String::from("Creando respaldo"), |worker| {
                worker.create_backup(false);
            }),
            Command::RestoreBackup(path) => self.with_busy(String::from("Restaurando respaldo"), |worker| {
                worker.restore_backup(&path);
            }),
            Command::DeleteBackup(path) => {
                match backup::delete(&path) {
                    Ok(()) => self.notify(Notice::success("Respaldo eliminado")),
                    Err(error) => self.notify(Notice::error(error.to_string())),
                }
                self.emit_backups();
                Control::Continue
            }
            Command::RunRepair => self.with_busy(String::from("Analizando bases de datos"), |worker| {
                worker.run_repair();
            }),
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
                self.refresh_phpmyadmin_state();
                self.emit_snapshot();
                self.notify(Notice::info("Pila de servidores recargada"));
                Control::Continue
            }
            Command::Shutdown => {
                self.notify(Notice::info("Deteniendo servicios antes de salir"));
                self.supervisor.stop_all();
                self.notify_external_left();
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

    fn report(&mut self, result: zeexap_core::Result<()>, success: String, failure: String) {
        match result {
            Ok(()) => self.notify(Notice::success(success)),
            Err(error) => {
                self.log.error(&format!("{failure}: {error}"));
                self.notify(Notice::error(format!("{failure}: {error}")));
            }
        }
    }

    fn report_stop(&mut self, id: ServiceId) {
        match self.supervisor.stop(id) {
            Ok(()) => self.notify(Notice::success(format!("{} detenido", id.label()))),
            Err(error) => self.notify(Notice::error(format!("{} no pudo detenerse: {error}", id.label()))),
        }
    }

    fn report_batch(&mut self, failures: Vec<(ServiceId, String)>, success: String) {
        if failures.is_empty() {
            self.notify(Notice::success(success));
            return;
        }

        let details = failures
            .iter()
            .map(|(id, error)| format!("{}: {error}", id.label()))
            .collect::<Vec<String>>()
            .join(" | ");

        self.log.error(&details);
        self.notify(Notice::error(details));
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
                self.notify(Notice::success(format!("{prefix}: {}", info.file_name)));
            }
            Err(error) => {
                self.log.error(&format!("respaldo fallido: {error}"));
                self.notify(Notice::error(format!("No se pudo crear el respaldo: {error}")));
            }
        }
    }

    fn restore_backup(&mut self, path: &std::path::Path) {
        match backup::restore(&mut self.supervisor, path) {
            Ok(()) => {
                self.supervisor.reload_stack();
                self.notify(Notice::success("Respaldo restaurado, inicia los servicios"));
            }
            Err(error) => {
                self.log.error(&format!("restauracion fallida: {error}"));
                self.notify(Notice::error(format!("No se pudo restaurar: {error}")));
            }
        }
    }

    fn run_repair(&mut self) {
        let report = repair::run(&mut self.supervisor);
        let summary = report.summary();
        self.emit(Event::Repair(Box::new(report)));
        self.emit_backups();
        self.notify(Notice::success(format!("Analisis completado: {summary}")));
    }

    fn open_phpmyadmin(&mut self) {
        let snapshot = self.supervisor.snapshot();
        if !snapshot.phpmyadmin_available {
            self.notify(Notice::error(
                "Inicia Apache y asegurate de tener phpMyAdmin instalado",
            ));
            return;
        }

        let url = match snapshot.phpmyadmin_url {
            Some(url) => url,
            None => return,
        };

        match platform::open_target(&url) {
            Ok(()) => self.notify(Notice::info(format!("Abriendo {url}"))),
            Err(error) => self.notify(Notice::error(error.to_string())),
        }
    }

    fn install_phpmyadmin(&mut self) {
        let stack = match self.supervisor.stack() {
            Some(stack) => stack.clone(),
            None => {
                self.notify(Notice::error("Define la carpeta raiz de la pila en Ajustes"));
                return;
            }
        };

        self.emit(Event::Busy(Some(String::from("Descargando phpMyAdmin"))));
        let result = phpmyadmin::install(&stack);
        self.emit(Event::Busy(None));

        match result {
            Ok(path) => {
                self.supervisor.reload_stack();
                self.notify(Notice::success(format!("phpMyAdmin instalado en {}", path.display())));
                self.restart_apache_if_running();
            }
            Err(error) => self.notify(Notice::error(format!("Instalacion fallida: {error}"))),
        }

        self.emit_snapshot();
    }

    fn open_site(&mut self) {
        let port = self.supervisor.effective_port(ServiceId::Apache);
        let url = zeexap_core::ports::probe_url("localhost", port);
        match platform::open_target(&url) {
            Ok(()) => self.notify(Notice::info(format!("Abriendo {url}"))),
            Err(error) => self.notify(Notice::error(error.to_string())),
        }
    }

    fn save_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.settings.normalize();

        match self.settings.save(&self.paths.settings_file()) {
            Ok(()) => self.notify(Notice::success("Ajustes guardados")),
            Err(error) => self.notify(Notice::error(format!("No se pudieron guardar: {error}"))),
        }

        self.supervisor.apply_settings(self.settings.clone());
        self.refresh_phpmyadmin_state();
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
    }

    fn reload_stack_if_needed(&mut self) {
        if self.supervisor.stack_root_path() != self.settings.stack_root {
            self.supervisor.reload_stack();
        }
    }

    fn refresh_phpmyadmin_state(&mut self) {
        self.supervisor.reload_stack();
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

        self.log.info("iniciando respaldo automatico");
        self.create_backup(true);
    }

    fn notify_external_left(&mut self) {
        let external = self.supervisor.external_services();
        if external.is_empty() {
            return;
        }

        let names = external
            .iter()
            .map(|id| id.label())
            .collect::<Vec<&str>>()
            .join(", ");

        self.notify(Notice::info(format!(
            "{names} sigue activo porque lo inicio otro programa"
        )));
    }

    fn notify(&mut self, notice: Notice) {
        self.emit(Event::Notice(notice));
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
