use std::path::{Path, PathBuf};
use std::process::Command;

use crate::identity::{APP_EXE, SHORTCUT_DESCRIPTION, SHORTCUT_NAME};
use crate::paths;

pub fn create_start_menu(dir: &Path) -> Result<(), String> {
    let shortcut = paths::start_menu_dir()?.join(SHORTCUT_NAME);
    create(dir, &shortcut)
}

pub fn create_desktop(dir: &Path) -> Result<(), String> {
    let shortcut = paths::desktop_dir()?.join(SHORTCUT_NAME);
    create(dir, &shortcut)
}

pub fn remove_all() {
    for shortcut in [start_menu_path(), desktop_path()].into_iter().flatten() {
        let _ = std::fs::remove_file(shortcut);
    }
}

fn start_menu_path() -> Option<PathBuf> {
    paths::start_menu_dir()
        .ok()
        .map(|dir| dir.join(SHORTCUT_NAME))
}

fn desktop_path() -> Option<PathBuf> {
    paths::desktop_dir().ok().map(|dir| dir.join(SHORTCUT_NAME))
}

fn create(dir: &Path, shortcut: &Path) -> Result<(), String> {
    let app = dir.join(APP_EXE);
    let script = format!(
        "$shell = New-Object -ComObject WScript.Shell; \
         $link = $shell.CreateShortcut('{}'); \
         $link.TargetPath = '{}'; \
         $link.WorkingDirectory = '{}'; \
         $link.IconLocation = '{},0'; \
         $link.Description = '{}'; \
         $link.Save()",
        shortcut.display(),
        app.display(),
        dir.display(),
        app.display(),
        SHORTCUT_DESCRIPTION
    );

    run_powershell(&script)
}

fn run_powershell(script: &str) -> Result<(), String> {
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|error| format!("no pude crear el acceso directo: {error}"))?;

    match output.status.success() {
        true => Ok(()),
        false => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
    }
}
