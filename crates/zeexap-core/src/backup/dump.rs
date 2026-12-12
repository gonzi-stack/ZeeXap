use std::path::Path;

use crate::archive;
use crate::error::{Result, ZeexapError};
use crate::fsutil;
use crate::layout::StackLayout;
use crate::platform;
use crate::service::ServiceId;
use crate::supervisor::Supervisor;

use super::DUMP_NAME;

const IMPORT_SCRIPT: &str = r#"<?php
mysqli_report(MYSQLI_REPORT_OFF);
$file = $argv[1];
$port = (int) $argv[2];
$link = @new mysqli("127.0.0.1", "root", "", "", $port);
if ($link->connect_errno) {
    fwrite(STDERR, "conexion: " . $link->connect_error);
    exit(1);
}
$sql = file_get_contents($file);
if ($sql === false) {
    fwrite(STDERR, "no se pudo leer el volcado");
    exit(1);
}
if (!@$link->multi_query($sql)) {
    fwrite(STDERR, "importacion: " . $link->error);
    exit(1);
}
while (@$link->more_results() && @$link->next_result()) {
    $result = @$link->store_result();
    if ($result !== false) {
        $result->free();
    }
}
if ($link->errno) {
    fwrite(STDERR, "importacion: " . $link->error);
    exit(1);
}
echo "ok";
"#;

pub fn dump_databases(
    stack: &StackLayout,
    my_ini: &Path,
    target: &Path,
    databases: &[String],
) -> Result<()> {
    let dump = match stack.mysql_dump.as_ref() {
        Some(tool) => tool,
        None => {
            return Err(ZeexapError::Backup(String::from(
                "no se encontro mysqldump en la pila",
            )))
        }
    };

    let mut args = vec![
        format!("--defaults-file={}", my_ini.display()),
        String::from("--single-transaction"),
        String::from("--quick"),
        String::from("--routines"),
        String::from("--events"),
        String::from("--triggers"),
        String::from("--user=root"),
        format!("--result-file={}", target.display()),
        String::from("--databases"),
    ];

    for database in databases {
        args.push(database.clone());
    }

    let output = platform::run_output(dump, &args, None)?;
    if output.status.success() {
        return Ok(());
    }

    let details = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(ZeexapError::Backup(format!(
        "mysqldump fallo, revisa la cuenta root: {details}"
    )))
}

pub fn restore_dump(supervisor: &mut Supervisor, stack: &StackLayout, backup: &Path) -> Result<()> {
    let staging = std::env::temp_dir().join("zeexap-restore");
    let _ = fsutil::remove_if_exists(&staging);
    fsutil::ensure_dir(&staging)?;

    let dump_path = staging.join(DUMP_NAME);
    archive::extract_named(backup, DUMP_NAME, &dump_path)?;

    supervisor.start(ServiceId::Mysql)?;
    supervisor.tick();

    let port = supervisor.effective_port(ServiceId::Mysql);
    let my_ini = supervisor.paths().conf_dir().join("my.ini");

    let client_error = match import_with_client(stack, &my_ini, &dump_path) {
        Ok(()) => {
            let _ = fsutil::remove_if_exists(&staging);
            return Ok(());
        }
        Err(error) => error,
    };

    let php_error = match import_with_php(stack, &staging, &dump_path, port) {
        Ok(()) => {
            let _ = fsutil::remove_if_exists(&staging);
            return Ok(());
        }
        Err(error) => error,
    };

    let _ = fsutil::remove_if_exists(&staging);
    Err(ZeexapError::Backup(format!(
        "la importacion fallo con el cliente mysql ({client_error}) y con php ({php_error})"
    )))
}

fn import_with_client(stack: &StackLayout, my_ini: &Path, dump_path: &Path) -> Result<()> {
    let client = stack
        .tool("mysql")
        .ok_or_else(|| ZeexapError::Backup(String::from("no se encontro el cliente mysql")))?;

    let args = vec![
        format!("--defaults-file={}", my_ini.display()),
        String::from("--user=root"),
    ];

    let output = platform::run_with_stdin(&client, &args, dump_path)?;
    if output.status.success() {
        return Ok(());
    }

    Err(ZeexapError::Backup(
        String::from_utf8_lossy(&output.stderr).trim().to_string(),
    ))
}

fn import_with_php(stack: &StackLayout, staging: &Path, dump_path: &Path, port: u16) -> Result<()> {
    let php = stack
        .php_cli()
        .ok_or_else(|| ZeexapError::Backup(String::from("no hay php de consola disponible")))?;

    let script_path = staging.join("import.php");
    fsutil::atomic_write(&script_path, IMPORT_SCRIPT)?;

    let args = vec![
        script_path.display().to_string(),
        dump_path.display().to_string(),
        port.to_string(),
    ];

    let output = platform::run_output(&php, &args, Some(staging))?;
    if output.status.success() {
        return Ok(());
    }

    Err(ZeexapError::Backup(
        String::from_utf8_lossy(&output.stderr).trim().to_string(),
    ))
}
