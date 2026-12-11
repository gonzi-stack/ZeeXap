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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_points_to_local_server() {
        assert_eq!(url(8080), "http://127.0.0.1:8080/phpmyadmin/");
    }
}
