use crate::error::{Result, ZeexapError};
use crate::fsutil;
use crate::layout::StackLayout;
use crate::platform;

use super::Connection;

const PROBE_SCRIPT: &str = r#"<?php
mysqli_report(MYSQLI_REPORT_OFF);
$host = $argv[1];
$port = (int) $argv[2];
$user = $argv[3];
$password = $argv[4];
$link = @new mysqli($host, $user, $password, "", $port);
if ($link->connect_errno) {
    fwrite(STDERR, $link->connect_error);
    exit(1);
}
echo $link->server_info;
"#;

pub fn probe(stack: &StackLayout, connection: &Connection) -> Result<String> {
    let php = stack
        .php_cli()
        .ok_or_else(|| ZeexapError::ServiceUnavailable(String::from("no hay php de consola")))?;

    let workdir = std::env::temp_dir().join("zeexap-connection-probe");
    fsutil::ensure_dir(&workdir)?;

    let script = workdir.join("probe.php");
    fsutil::atomic_write(&script, PROBE_SCRIPT)?;

    let args = vec![
        script.display().to_string(),
        connection.host.clone(),
        connection.port.to_string(),
        connection.user.clone(),
        connection.password.clone(),
    ];

    let output = platform::run_output(&php, &args, Some(&workdir))?;
    let _ = fsutil::remove_if_exists(&workdir);

    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }

    Err(ZeexapError::Network(
        String::from_utf8_lossy(&output.stderr).trim().to_string(),
    ))
}
