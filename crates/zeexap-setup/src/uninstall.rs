use std::path::Path;
use std::process::Command;

use crate::paths;
use crate::registry;
use crate::shortcuts;

const DETACHED_ARGUMENT: &str = "--detached";

pub fn run_silent() -> i32 {
    let detached = std::env::args().any(|value| value == DETACHED_ARGUMENT);

    if !detached {
        return report(start_detached());
    }

    report(remove_everything())
}

pub fn start_detached() -> Result<(), String> {
    let source = std::env::current_exe().map_err(|error| error.to_string())?;
    let target = std::env::temp_dir().join("zeexap-desinstalar.exe");

    std::fs::copy(&source, &target)
        .map_err(|error| format!("no pude preparar el desinstalador: {error}"))?;

    let mut command = Command::new(&target);
    command.args(["--uninstall", DETACHED_ARGUMENT, "--silent"]);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }

    command
        .spawn()
        .map_err(|error| format!("no pude iniciar el desinstalador: {error}"))?;

    Ok(())
}

fn report(result: Result<(), String>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Error: {error}");
            1
        }
    }
}

fn remove_everything() -> Result<(), String> {
    let dir = paths::install_dir();

    let _ = registry::unregister_uninstall();
    shortcuts::remove_all();

    let removed = remove_with_retries(&dir)?;

    if !removed {
        return Err(String::from(
            "no pude borrar todos los archivos; cerra zeexap y volve a intentar",
        ));
    }

    schedule_self_removal();

    Ok(())
}

fn remove_with_retries(dir: &Path) -> Result<bool, String> {
    for attempt in 0..8 {
        if !dir.exists() {
            return Ok(true);
        }

        match std::fs::remove_dir_all(dir) {
            Ok(()) => return Ok(true),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(300 + attempt * 200)),
        }
    }

    Ok(!dir.exists())
}

fn schedule_self_removal() {
    let source = match std::env::current_exe() {
        Ok(path) => path,
        Err(_) => return,
    };

    let script = format!(
        "Start-Sleep -Seconds 3; Remove-Item -Force -ErrorAction SilentlyContinue '{}'",
        source.display()
    );

    let mut command = Command::new("powershell");
    command.args([
        "-NoProfile",
        "-NonInteractive",
        "-WindowStyle",
        "Hidden",
        "-Command",
        &script,
    ]);

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }

    let _ = command.spawn();
}
