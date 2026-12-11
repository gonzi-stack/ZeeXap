use crate::backup;
use crate::fsutil;
use crate::layout::StackLayout;
use crate::ports;
use crate::supervisor::launch::initialize_mysql;
use crate::supervisor::Supervisor;

use super::{RepairReport, RepairStatus};

pub fn check_binaries(report: &mut RepairReport, stack: &StackLayout) {
    let apache = stack.apache_exe.is_file();
    let mysql = stack.mysql_exe.is_file();
    let php = stack
        .php_exe
        .as_ref()
        .map(|exe| exe.is_file())
        .unwrap_or(false);

    if !apache || !mysql {
        report.push(
            "Ejecutables principales",
            RepairStatus::Failed,
            format!(
                "apache: {}, base de datos: {}; revisa la carpeta raiz en Ajustes",
                status_word(apache),
                status_word(mysql)
            ),
        );
        return;
    }

    let status = match php {
        true => RepairStatus::Ok,
        false => RepairStatus::Warning,
    };

    report.push(
        "Ejecutables principales",
        status,
        format!(
            "apache y base de datos disponibles, php: {}",
            status_word(php)
        ),
    );
}

pub fn regenerate_configs(
    report: &mut RepairReport,
    supervisor: &Supervisor,
    stack: &StackLayout,
) {
    match supervisor.ensure_configs() {
        Ok(configs) => report.push(
            "Configuraciones regeneradas",
            RepairStatus::Fixed,
            format!(
                "httpd.conf, my.ini y php.ini reescritos en {} (phpMyAdmin: {})",
                configs
                    .httpd_conf
                    .parent()
                    .map(|dir| dir.display().to_string())
                    .unwrap_or_default(),
                stack.phpmyadmin.is_some()
            ),
        ),
        Err(error) => report.push(
            "Configuraciones regeneradas",
            RepairStatus::Failed,
            error.to_string(),
        ),
    }
}

pub fn check_directories(
    report: &mut RepairReport,
    supervisor: &Supervisor,
    stack: &StackLayout,
) {
    let mut created = Vec::new();
    for directory in [
        stack.htdocs.clone(),
        stack.mysql_data.clone(),
        supervisor.paths().logs_dir(),
        supervisor.paths().backups_dir(),
        supervisor.paths().data().join("tmp"),
    ] {
        if directory.is_dir() {
            continue;
        }

        if fsutil::ensure_dir(&directory).is_ok() {
            created.push(directory.display().to_string());
        }
    }

    if created.is_empty() {
        report.push(
            "Carpetas esenciales",
            RepairStatus::Ok,
            String::from("htdocs, datos, registros y respaldos presentes"),
        );
        return;
    }

    report.push(
        "Carpetas esenciales",
        RepairStatus::Fixed,
        format!("creadas: {}", created.join(", ")),
    );
}

pub fn check_mysql_data(report: &mut RepairReport, stack: &StackLayout) {
    if crate::supervisor::launch::mysql_data_ready(&stack.mysql_data) {
        report.push(
            "Integridad del directorio de datos",
            RepairStatus::Ok,
            format!("{} contiene un esquema valido", stack.mysql_data.display()),
        );
        return;
    }

    match initialize_mysql(stack) {
        Ok(()) => report.push(
            "Integridad del directorio de datos",
            RepairStatus::Fixed,
            String::from("se inicializo un directorio de datos nuevo con root sin contrasena"),
        ),
        Err(error) => report.push(
            "Integridad del directorio de datos",
            RepairStatus::Failed,
            error.to_string(),
        ),
    }
}

pub fn clean_stale_runtime(report: &mut RepairReport, supervisor: &Supervisor) {
    let mut removed = Vec::new();
    for name in ["httpd.pid", "mysql.pid"] {
        let path = supervisor.paths().run_dir().join(name);
        if !path.is_file() {
            continue;
        }

        if fsutil::remove_if_exists(&path).is_ok() {
            removed.push(name.to_string());
        }
    }

    let stack = match supervisor.stack() {
        Some(stack) => stack,
        None => return,
    };

    for dump in ["mysqld.dmp", "mysqld.err"] {
        let path = stack.mysql_data.join(dump);
        if !path.is_file() {
            continue;
        }

        if fsutil::remove_if_exists(&path).is_ok() {
            removed.push(dump.to_string());
        }
    }

    let status = match removed.is_empty() {
        true => RepairStatus::Ok,
        false => RepairStatus::Fixed,
    };

    let detail = match removed.is_empty() {
        true => String::from("sin archivos de bloqueo huerfanos"),
        false => format!("eliminados: {}", removed.join(", ")),
    };

    report.push("Bloqueos y volcados de fallos", status, detail);
}

pub fn check_ports(report: &mut RepairReport, supervisor: &Supervisor) {
    let snapshot = supervisor.snapshot();
    let mut conflicts = Vec::new();

    for status in &snapshot.services {
        if status.state.is_active() || status.embedded {
            continue;
        }

        if ports::is_free(status.preferred_port) {
            continue;
        }

        conflicts.push(format!(
            "{}: puerto {} ocupado, se asignara otro al iniciar",
            status.id.label(),
            status.preferred_port
        ));
    }

    if conflicts.is_empty() {
        report.push(
            "Puertos disponibles",
            RepairStatus::Ok,
            String::from("no hay conflictos de puertos"),
        );
        return;
    }

    report.push(
        "Puertos disponibles",
        RepairStatus::Warning,
        conflicts.join(" | "),
    );
}

pub fn safety_backup(report: &mut RepairReport, supervisor: &mut Supervisor, stack: &StackLayout) {
    if fsutil::is_dir_empty(&stack.mysql_data) {
        report.push(
            "Respaldo previo de seguridad",
            RepairStatus::Warning,
            String::from("no hay datos que respaldar todavia"),
        );
        return;
    }

    match backup::create(supervisor, false) {
        Ok(info) => report.push(
            "Respaldo previo de seguridad",
            RepairStatus::Fixed,
            format!("guardado en {}", info.file_name),
        ),
        Err(error) => report.push(
            "Respaldo previo de seguridad",
            RepairStatus::Warning,
            format!("no se pudo crear el respaldo: {error}"),
        ),
    }
}

fn status_word(value: bool) -> &'static str {
    match value {
        true => "presente",
        false => "ausente",
    }
}
