use zeexap_core::backup;
use zeexap_core::commands::Event;
use zeexap_core::repair;
use zeexap_core::schedule;

use super::Worker;

impl Worker {
    pub(super) fn create_backup(&mut self, automatic: bool) {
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

    pub(super) fn restore_backup(&mut self, path: &std::path::Path) {
        match backup::restore(&mut self.supervisor, path) {
            Ok(()) => {
                self.supervisor.reload_stack();
                self.console_ok("Respaldo restaurado. Inicia los servicios para usarlo.");
            }
            Err(error) => self.console_error(format!("No pude restaurar: {error}")),
        }
    }

    pub(super) fn delete_backup(&mut self, path: &std::path::Path) {
        match backup::delete(path) {
            Ok(()) => self.console_ok("Respaldo eliminado"),
            Err(error) => self.console_error(format!("No pude borrar el respaldo: {error}")),
        }

        self.emit_backups();
    }

    pub(super) fn auto_backup_if_due(&mut self) {
        if !self.settings.auto_backup_enabled {
            return;
        }

        let last = self
            .supervisor
            .state()
            .last_backup
            .clone()
            .and_then(|value| schedule::parse_timestamp(&value));

        if !schedule::is_due(
            last,
            self.settings.auto_backup_interval_minutes,
            schedule::now(),
        ) {
            return;
        }

        self.console_info("Iniciando respaldo automatico");
        self.create_backup(true);
    }

    pub(super) fn run_repair(&mut self) {
        let report = repair::run(&mut self.supervisor);
        let summary = report.summary();
        self.emit(Event::Repair(Box::new(report)));
        self.emit_backups();
        self.console_info(format!("Revision completada: {summary}"));
    }

    pub(super) fn emit_backups(&mut self) {
        let backups = backup::list(&self.paths.backups_dir());
        self.emit(Event::Backups(backups));
    }
}
