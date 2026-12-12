use std::path::Path;

use crate::identity::{APP_EXE, SHORTCUT_DESCRIPTION, SHORTCUT_NAME};
use crate::process;

const PROGRAMS_FOLDER: &str = "Programs";
const DESKTOP_FOLDER: &str = "Desktop";

pub fn create_start_menu(dir: &Path) -> Result<(), String> {
    create(dir, PROGRAMS_FOLDER)
}

pub fn create_desktop(dir: &Path) -> Result<(), String> {
    create(dir, DESKTOP_FOLDER)
}

pub fn remove_all() {
    let script = format!(
        "foreach ($folder in @([Environment]::GetFolderPath('{PROGRAMS_FOLDER}'), \
         [Environment]::GetFolderPath('{DESKTOP_FOLDER}'))) {{ \
         $path = Join-Path $folder '{SHORTCUT_NAME}'; \
         if (Test-Path $path) {{ Remove-Item -Force $path }} }}"
    );

    let _ = run_powershell(&script);
}

fn create(dir: &Path, folder: &str) -> Result<(), String> {
    let app = dir.join(APP_EXE);
    let script = format!(
        "$shell = New-Object -ComObject WScript.Shell; \
         $folder = [Environment]::GetFolderPath('{folder}'); \
         $link = $shell.CreateShortcut((Join-Path $folder '{SHORTCUT_NAME}')); \
         $link.TargetPath = '{app}'; \
         $link.WorkingDirectory = '{dir}'; \
         $link.IconLocation = '{app},0'; \
         $link.Description = '{SHORTCUT_DESCRIPTION}'; \
         $link.Save()",
        app = app.display(),
        dir = dir.display(),
    );

    run_powershell(&script)
}

fn run_powershell(script: &str) -> Result<(), String> {
    let output = process::hidden("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .output()
        .map_err(|error| format!("no pude crear el acceso directo: {error}"))?;

    match output.status.success() {
        true => Ok(()),
        false => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
    }
}
