use std::path::{Path, PathBuf};

use crate::archive;
use crate::download;
use crate::error::{Result, ZeexapError};
use crate::fsutil;
use crate::layout::StackLayout;
use crate::platform;

pub const DOWNLOAD_URL: &str =
    "https://www.phpmyadmin.net/downloads/phpMyAdmin-latest-all-languages.zip";
pub const PROJECT_URL: &str = "https://www.phpmyadmin.net/";
pub const DIRECTORY_NAME: &str = "phpmyadmin";

pub fn url(http_port: u16) -> String {
    format!("http://127.0.0.1:{http_port}/phpmyadmin/")
}

pub fn open(http_port: u16) -> Result<()> {
    platform::open_target(&url(http_port))
}

pub fn open_project_page() -> Result<()> {
    platform::open_target(PROJECT_URL)
}

pub fn installed(stack: &StackLayout) -> Option<PathBuf> {
    stack.phpmyadmin.clone()
}

pub fn install(stack: &StackLayout) -> Result<PathBuf> {
    if let Some(existing) = installed(stack) {
        return Ok(existing);
    }

    let staging_root = std::env::temp_dir().join("zeexap-phpmyadmin");
    let _ = fsutil::remove_if_exists(&staging_root);
    fsutil::ensure_dir(&staging_root)?;

    let archive_path = staging_root.join("phpmyadmin.zip");
    download::fetch_file(DOWNLOAD_URL, &archive_path)?;

    let target = stack.root.join(DIRECTORY_NAME);
    let extracted_root = staging_root.join("content");
    let count = archive::extract(&archive_path, &extracted_root, true)?;
    if count == 0 {
        let _ = fsutil::remove_if_exists(&staging_root);
        return Err(ZeexapError::Archive(String::from(
            "el paquete descargado no contiene archivos utiles",
        )));
    }

    if !has_entry_point(&extracted_root) {
        let _ = fsutil::remove_if_exists(&staging_root);
        return Err(ZeexapError::Archive(String::from(
            "el paquete descargado no contiene index.php",
        )));
    }

    let _ = fsutil::remove_if_exists(&target);
    fsutil::move_tree(&extracted_root, &target)?;
    let _ = fsutil::remove_if_exists(&staging_root);

    Ok(target)
}

fn has_entry_point(root: &Path) -> bool {
    root.join("index.php").is_file()
}

pub fn summary(stack: &StackLayout) -> String {
    match installed(stack) {
        Some(path) => format!("phpMyAdmin listo en {}", path.display()),
        None => String::from("phpMyAdmin no esta instalado en la pila"),
    }
}

pub fn declares_control_user(stack: &StackLayout) -> bool {
    let config = match installed(stack) {
        Some(directory) => directory.join("config.inc.php"),
        None => return false,
    };

    match fsutil::read_text_optional(&config) {
        Some(text) => text.contains("controluser"),
        None => false,
    }
}

const CONTROL_USER_SCRIPT: &str = r#"<?php
mysqli_report(MYSQLI_REPORT_OFF);
$port = (int) $argv[1];
$schema = $argv[2];
$link = @new mysqli("127.0.0.1", "root", "", "", $port);
if ($link->connect_errno) {
    fwrite(STDERR, "conexion: " . $link->connect_error);
    exit(1);
}
if (!@$link->query("CREATE DATABASE IF NOT EXISTS phpmyadmin DEFAULT CHARACTER SET utf8 COLLATE utf8_general_ci")) {
    fwrite(STDERR, "base: " . $link->error);
    exit(1);
}
foreach (["127.0.0.1", "localhost"] as $host) {
    @$link->query("CREATE USER IF NOT EXISTS 'pma'@'" . $host . "'");
    @$link->query("GRANT SELECT, INSERT, UPDATE, DELETE ON phpmyadmin.* TO 'pma'@'" . $host . "'");
}
$link->query("FLUSH PRIVILEGES");
if (is_file($schema)) {
    $sql = file_get_contents($schema);
    if ($sql !== false) {
        @$link->multi_query($sql);
        while (@$link->more_results() && @$link->next_result()) {
            $result = @$link->store_result();
            if ($result !== false) {
                $result->free();
            }
        }
    }
}
echo "ok";
"#;

pub fn ensure_control_user(stack: &StackLayout, port: u16) -> Result<bool> {
    if !declares_control_user(stack) {
        return Ok(false);
    }

    let php = stack
        .php_cli()
        .ok_or_else(|| ZeexapError::ServiceUnavailable(String::from("no hay php de consola")))?;

    let workdir = std::env::temp_dir().join("zeexap-phpmyadmin-setup");
    fsutil::ensure_dir(&workdir)?;

    let script = workdir.join("setup.php");
    fsutil::atomic_write(&script, CONTROL_USER_SCRIPT)?;

    let schema = match installed(stack) {
        Some(directory) => directory.join("sql").join("create_tables.sql"),
        None => PathBuf::new(),
    };

    let args = vec![
        script.display().to_string(),
        port.to_string(),
        schema.display().to_string(),
    ];

    let output = platform::run_output(&php, &args, Some(&workdir))?;
    let _ = fsutil::remove_if_exists(&workdir);

    if output.status.success() {
        return Ok(true);
    }

    Err(ZeexapError::Config(format!(
        "no pude preparar el usuario interno de phpMyAdmin: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_points_to_local_server() {
        assert_eq!(url(8080), "http://127.0.0.1:8080/phpmyadmin/");
    }
}
