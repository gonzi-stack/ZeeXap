use std::path::PathBuf;
use std::time::{Duration, Instant};

use zeexap_core::backup;
use zeexap_core::layout::AppPaths;
use zeexap_core::repair;
use zeexap_core::service::{ServiceId, ServiceState};
use zeexap_core::settings::Settings;
use zeexap_core::supervisor::Supervisor;

const QUERY_SCRIPT: &str = r#"<?php
$file = $argv[1];
$port = (int) $argv[2];
$link = @new mysqli("127.0.0.1", "root", "", "", $port);
if ($link->connect_errno) {
    fwrite(STDERR, "conexion: " . $link->connect_error);
    exit(1);
}
$sql = file_get_contents($file);
$result = @$link->query($sql);
if ($result === false) {
    fwrite(STDERR, "sql: " . $link->error);
    exit(1);
}
if ($result === true) {
    echo "ok";
    exit(0);
}
while ($row = $result->fetch_row()) {
    echo implode("|", array_map("strval", $row)) . "\n";
}
"#;

fn main() {
    let paths = AppPaths::resolve();
    if let Err(error) = paths.ensure() {
        println!("no se pudo preparar la carpeta de datos: {error}");
        return;
    }

    let root = std::env::var("ZEEXAP_STACK_ROOT").ok().map(PathBuf::from);
    let settings = Settings {
        stack_root: root,
        auto_restart_crashes: true,
        ..Settings::default()
    };

    let mut supervisor = Supervisor::new(paths, settings.clone());
    println!("pila: {:?}", supervisor.stack_root_path());

    let stack = match supervisor.stack() {
        Some(stack) => stack.clone(),
        None => {
            println!("no hay pila detectada, define ZEEXAP_STACK_ROOT");
            return;
        }
    };

    start_and_wait(&mut supervisor, ServiceId::Mysql);
    let port = supervisor.effective_port(ServiceId::Mysql);
    let client = stack.php_cli();

    run_query(&client, port, "CREATE DATABASE IF NOT EXISTS zeexap_check");
    run_query(
        &client,
        port,
        "CREATE TABLE IF NOT EXISTS zeexap_check.prueba (id INT PRIMARY KEY, nota VARCHAR(40))",
    );
    run_query(
        &client,
        port,
        "INSERT INTO zeexap_check.prueba VALUES (1, 'hola')",
    );
    println!(
        "conteo inicial: {:?}",
        run_query(&client, port, "SELECT COUNT(*) FROM zeexap_check.prueba")
    );

    println!("respaldo en caliente:");
    let hot_backup = report_backup(&mut supervisor);

    run_query(&client, port, "DROP TABLE zeexap_check.prueba");
    println!(
        "conteo tras borrar: {:?}",
        run_query(&client, port, "SELECT COUNT(*) FROM zeexap_check.prueba")
    );

    if let Some(path) = hot_backup {
        println!("restauracion de {}:", path.display());
        match backup::restore(&mut supervisor, &path) {
            Ok(()) => {
                supervisor.tick();
                println!("  restauracion completada");
                println!(
                    "  conteo restaurado: {:?}",
                    run_query(&client, port, "SELECT COUNT(*) FROM zeexap_check.prueba")
                );
            }
            Err(error) => println!("  restauracion fallida: {error}"),
        }
    }

    stop_service(&mut supervisor, ServiceId::Mysql);
    println!("respaldo en frio:");
    report_backup(&mut supervisor);

    start_and_wait(&mut supervisor, ServiceId::Apache);
    check_http(&mut supervisor);

    println!("analisis de reparacion:");
    let report = repair::run(&mut supervisor);
    for step in &report.steps {
        println!(
            "  [{}] {} - {}",
            step.status.label(),
            step.title,
            step.detail
        );
    }

    for id in [ServiceId::Apache, ServiceId::Php, ServiceId::Mysql] {
        stop_service(&mut supervisor, id);
    }

    for status in &supervisor.snapshot().services {
        println!("final {}: {:?}", status.id.label(), status.state);
    }
}

fn run_query(client: &Option<PathBuf>, port: u16, sql: &str) -> Option<String> {
    let php = client.as_ref()?;
    let script_dir = std::env::temp_dir().join("zeexap-selfcheck");
    let _ = std::fs::create_dir_all(&script_dir);
    let script_path = script_dir.join("query.php");
    let sql_path = script_dir.join("query.sql");
    let _ = std::fs::write(&script_path, QUERY_SCRIPT);
    let _ = std::fs::write(&sql_path, sql);

    let args = vec![
        script_path.display().to_string(),
        sql_path.display().to_string(),
        port.to_string(),
    ];

    match zeexap_core::platform::run_output(php, &args, Some(&script_dir)) {
        Ok(output) if output.status.success() => {
            Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
        }
        Ok(output) => Some(format!(
            "error: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )),
        Err(error) => Some(format!("error: {error}")),
    }
}

fn start_and_wait(supervisor: &mut Supervisor, id: ServiceId) {
    match supervisor.start(id) {
        Ok(()) => println!("{}: arranque solicitado", id.label()),
        Err(error) => println!("{}: no arranco: {error}", id.label()),
    }

    let deadline = Instant::now() + Duration::from_secs(90);
    while Instant::now() < deadline {
        supervisor.tick();
        let state = supervisor
            .snapshot()
            .status(id)
            .map(|status| status.state.clone())
            .unwrap_or(ServiceState::Stopped);

        match state {
            ServiceState::Running => {
                println!("{}: en ejecucion", id.label());
                return;
            }
            ServiceState::Failed(reason) => {
                println!("{}: fallo {reason}", id.label());
                return;
            }
            _ => std::thread::sleep(Duration::from_millis(500)),
        }
    }

    println!("{}: tiempo de espera agotado", id.label());
}

fn stop_service(supervisor: &mut Supervisor, id: ServiceId) {
    match supervisor.stop(id) {
        Ok(()) => println!("{}: detenido", id.label()),
        Err(error) => println!("{}: error al detener: {error}", id.label()),
    }
}

fn report_backup(supervisor: &mut Supervisor) -> Option<PathBuf> {
    match backup::create(supervisor, true) {
        Ok(info) => {
            println!(
                "  respaldo {} tipo {} ({})",
                info.file_name,
                info.display_kind(),
                info.display_size()
            );
            Some(info.path)
        }
        Err(error) => {
            println!("  respaldo fallido: {error}");
            None
        }
    }
}

fn check_http(supervisor: &mut Supervisor) {
    let port = supervisor.effective_port(ServiceId::Apache);
    println!(
        "http /: {}",
        http_get(port, "/index.html").unwrap_or_else(|| String::from("sin respuesta"))
    );
    println!(
        "http /info.php: {}",
        http_get(port, "/info.php").unwrap_or_else(|| String::from("sin respuesta"))
    );
}

fn http_get(port: u16, path: &str) -> Option<String> {
    use std::io::{Read, Write};
    use std::net::TcpStream;

    let mut stream = TcpStream::connect(("127.0.0.1", port)).ok()?;
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .ok()?;
    let request = format!("GET {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\n\r\n");
    stream.write_all(request.as_bytes()).ok()?;

    let mut buffer = Vec::new();
    stream.take(65536).read_to_end(&mut buffer).ok()?;
    let text = String::from_utf8_lossy(&buffer).to_string();
    let status = text.lines().next().unwrap_or_default();
    let body = text.rsplit("\r\n\r\n").next().unwrap_or_default();
    Some(format!("{status} | {}", body.trim()))
}
