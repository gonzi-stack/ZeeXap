use std::path::Path;
use std::process::Command;

use crate::identity::{APP_EXE, APP_NAME, PUBLISHER, UNINSTALLER_EXE, UNINSTALL_KEY, VERSION};

pub fn register_uninstall(dir: &Path) -> Result<(), String> {
    let app = dir.join(APP_EXE);
    let uninstaller = dir.join(UNINSTALLER_EXE);

    add_value("DisplayName", APP_NAME)?;
    add_value("DisplayVersion", VERSION)?;
    add_value("Publisher", PUBLISHER)?;
    add_value("InstallLocation", &dir.display().to_string())?;
    add_value("DisplayIcon", &format!("{},0", app.display()))?;
    add_value(
        "UninstallString",
        &format!("\"{}\" --uninstall", uninstaller.display()),
    )?;
    add_value(
        "QuietUninstallString",
        &format!("\"{}\" --uninstall --silent", uninstaller.display()),
    )?;
    add_value("NoModify", "1")?;
    add_value("NoRepair", "1")
}

pub fn unregister_uninstall() -> Result<(), String> {
    let output = run_reg(&["delete", UNINSTALL_KEY, "/f"])
        .map_err(|error| format!("no pude borrar el registro: {error}"))?;

    match output.status.success() {
        true => Ok(()),
        false => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
    }
}

fn add_value(name: &str, value: &str) -> Result<(), String> {
    let output = run_reg(&[
        "add",
        UNINSTALL_KEY,
        "/v",
        name,
        "/t",
        "REG_SZ",
        "/d",
        value,
        "/f",
    ])
    .map_err(|error| format!("no pude escribir el registro: {error}"))?;

    match output.status.success() {
        true => Ok(()),
        false => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
    }
}

fn run_reg(arguments: &[&str]) -> std::io::Result<std::process::Output> {
    Command::new("reg").args(arguments).output()
}
