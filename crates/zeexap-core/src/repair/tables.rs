use std::path::{Path, PathBuf};

use crate::layout::StackLayout;
use crate::platform;
use crate::service::{ServiceId, ServiceState};
use crate::supervisor::Supervisor;

use super::{trim_message, RepairReport, RepairStatus};

const MAX_TABLE_FILES: usize = 400;

pub fn repair_storage_engines(
    report: &mut RepairReport,
    supervisor: &Supervisor,
    stack: &StackLayout,
) {
    if service_is_running(supervisor, ServiceId::Mysql) {
        report.push(
            "Tablas MyISAM y Aria",
            RepairStatus::Ok,
            String::from("el motor esta en ejecucion, se revisa con mysqlcheck"),
        );
        return;
    }

    let myisam = stack.tool("myisamchk");
    let aria = stack.tool("aria_chk");
    if myisam.is_none() && aria.is_none() {
        report.push(
            "Tablas MyISAM y Aria",
            RepairStatus::Warning,
            String::from("myisamchk y aria_chk no estan disponibles en la pila"),
        );
        return;
    }

    let tables = collect_user_tables(&stack.mysql_data, MAX_TABLE_FILES);
    if tables.is_empty() {
        report.push(
            "Tablas MyISAM y Aria",
            RepairStatus::Ok,
            String::from("no hay tablas de usuario de esos motores que revisar"),
        );
        return;
    }

    let mut repaired = 0;
    let mut failures = Vec::new();
    for table in &tables {
        let tool = match table.extension().and_then(|ext| ext.to_str()) {
            Some("MAI") => aria.as_ref().or(myisam.as_ref()),
            _ => myisam.as_ref(),
        };

        let tool = match tool {
            Some(tool) => tool,
            None => continue,
        };

        let args = vec![
            String::from("--force"),
            String::from("--force"),
            String::from("--recover"),
            table.display().to_string(),
        ];

        match platform::run_output(tool, &args, None) {
            Ok(output) => record_table_result(&mut repaired, &mut failures, table, &output),
            Err(error) => failures.push(error.to_string()),
        }
    }

    if failures.is_empty() {
        report.push(
            "Tablas MyISAM y Aria",
            RepairStatus::Fixed,
            format!("{repaired} tablas revisadas y consolidadas"),
        );
        return;
    }

    report.push(
        "Tablas MyISAM y Aria",
        RepairStatus::Warning,
        format!(
            "{repaired} tablas consolidadas, {} con problemas: {}",
            failures.len(),
            failures.join(" | ")
        ),
    );
}

fn record_table_result(
    repaired: &mut usize,
    failures: &mut Vec<String>,
    table: &Path,
    output: &std::process::Output,
) {
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
    .to_lowercase();

    let has_problem = combined.contains("error") || combined.contains("not fixed");
    if !has_problem {
        *repaired += 1;
        return;
    }

    let name = table
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default();

    failures.push(format!("{name}: {}", trim_message(&combined, 160)));
}

pub fn check_tables(report: &mut RepairReport, supervisor: &Supervisor, stack: &StackLayout) {
    if !service_is_running(supervisor, ServiceId::Mysql) {
        report.push(
            "Verificacion de tablas en linea",
            RepairStatus::Warning,
            String::from(
                "el motor esta detenido, inicia el servicio y repite para verificar en linea",
            ),
        );
        return;
    }

    let databases = crate::schemas::user_databases(&stack.mysql_data);
    if databases.is_empty() {
        report.push(
            "Verificacion de tablas en linea",
            RepairStatus::Ok,
            String::from("no hay bases de datos de usuario que verificar"),
        );
        return;
    }

    let client = match stack.tool("mysqlcheck") {
        Some(client) => client,
        None => {
            report.push(
                "Verificacion de tablas en linea",
                RepairStatus::Warning,
                String::from("mysqlcheck no esta disponible"),
            );
            return;
        }
    };

    let mut args = vec![
        format!(
            "--defaults-file={}",
            supervisor.paths().conf_dir().join("my.ini").display()
        ),
        String::from("--user=root"),
        String::from("--auto-repair"),
        String::from("--databases"),
    ];

    for database in &databases {
        args.push(database.clone());
    }

    match platform::run_output(&client, &args, None) {
        Ok(output) if output.status.success() => report.push(
            "Verificacion de tablas en linea",
            RepairStatus::Fixed,
            format!("mysqlcheck reviso {}", databases.join(", ")),
        ),
        Ok(output) => report.push(
            "Verificacion de tablas en linea",
            RepairStatus::Warning,
            trim_message(&String::from_utf8_lossy(&output.stdout), 320),
        ),
        Err(error) => report.push(
            "Verificacion de tablas en linea",
            RepairStatus::Failed,
            error.to_string(),
        ),
    }
}

fn collect_user_tables(data_dir: &Path, limit: usize) -> Vec<PathBuf> {
    let entries = match std::fs::read_dir(data_dir) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };

    let mut tables = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let name = entry.file_name().to_string_lossy().to_string();
        if crate::schemas::is_system(&name) {
            continue;
        }

        collect_tables_into(&path, limit, &mut tables);
    }

    tables
}

fn collect_tables_into(directory: &Path, limit: usize, tables: &mut Vec<PathBuf>) {
    if tables.len() >= limit {
        return;
    }

    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_tables_into(&path, limit, tables);
            continue;
        }

        let is_table = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext == "MYI" || ext == "MAI")
            .unwrap_or(false);

        if !is_table {
            continue;
        }

        tables.push(path);
        if tables.len() >= limit {
            return;
        }
    }
}

fn service_is_running(supervisor: &Supervisor, id: ServiceId) -> bool {
    supervisor
        .snapshot()
        .status(id)
        .map(|status| status.state == ServiceState::Running)
        .unwrap_or(false)
}
