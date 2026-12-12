use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use zeexap_core::commands::{ConsoleLevel, ConsoleLine, Event};
use zeexap_core::service::ServiceId;

use super::Worker;

const MAX_LINES_PER_TICK: usize = 40;

struct LogSource {
    id: ServiceId,
    path: PathBuf,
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

impl Worker {
    pub(super) fn announce_start(&mut self) {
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

        self.console_ok(format!(
            "Instalacion encontrada en {}",
            stack.root.display()
        ));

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

    pub(super) fn start_service(&mut self, id: ServiceId) {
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

    pub(super) fn stop_service(&mut self, id: ServiceId) {
        match self.supervisor.stop(id) {
            Ok(()) => self.console_ok(format!("{} detenido", id.label())),
            Err(error) => self.console_error(format!("{} no pudo detenerse: {error}", id.label())),
        }
    }

    pub(super) fn report_batch(&mut self, failures: Vec<(ServiceId, String)>, success: String) {
        if failures.is_empty() {
            self.console_ok(success);
            return;
        }

        for (id, error) in failures {
            self.console_error(format!("{} no pudo iniciarse: {error}", id.label()));
        }
    }

    pub(super) fn restart_apache_if_running(&mut self) {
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

    pub(super) fn start_autostart(&mut self) {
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

    pub(super) fn seed_tails(&mut self) {
        for source in self.log_sources() {
            let length = std::fs::metadata(&source.path)
                .map(|meta| meta.len())
                .unwrap_or(0);
            self.tails.insert(source.path, length);
        }
    }

    pub(super) fn tail_services(&mut self) {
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
}
