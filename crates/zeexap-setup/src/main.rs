use std::path::{Path, PathBuf};
use std::process::Command;

const APP_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/release/zeexap.exe"
));

const APP_NAME: &str = "zeexap";
const VERSION: &str = env!("CARGO_PKG_VERSION");
const PUBLISHER: &str = "gonzi-stack";
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\ZeeXap";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let silent = arguments.iter().any(|value| value == "--silent");
    let uninstall_mode = arguments.iter().any(|value| value == "--uninstall");

    println!("zeexap {VERSION} - instalador");

    let result = match uninstall_mode {
        true => uninstall(silent),
        false => install(silent),
    };

    match result {
        Ok(()) => {
            if !silent {
                println!();
                println!("Listo. Podes abrir zeexap desde el menu Inicio o el escritorio.");
                pause();
            }
        }
        Err(error) => {
            eprintln!("Error: {error}");
            if !silent {
                pause();
            }
            std::process::exit(1);
        }
    }
}

fn install(silent: bool) -> Result<(), String> {
    let dir = install_dir()?;
    println!("Instalando en {}", dir.display());

    std::fs::create_dir_all(&dir).map_err(|error| format!("no pude crear la carpeta: {error}"))?;

    let app = dir.join("zeexap.exe");
    std::fs::write(&app, APP_BYTES)
        .map_err(|error| format!("no pude copiar zeexap.exe: {error}"))?;
    println!("  zeexap.exe copiado ({} MB)", APP_BYTES.len() / 1_048_576);

    let uninstaller = dir.join("desinstalar.exe");
    let self_path = std::env::current_exe().map_err(|error| error.to_string())?;
    std::fs::copy(&self_path, &uninstaller)
        .map_err(|error| format!("no pude copiar el desinstalador: {error}"))?;

    std::fs::write(dir.join("version.txt"), VERSION)
        .map_err(|error| format!("no pude escribir la version: {error}"))?;

    println!("  creando accesos directos");
    let start_menu = start_menu_dir()?.join("zeexap.lnk");
    let desktop = desktop_dir()?.join("zeexap.lnk");
    create_shortcut(&dir, &start_menu)?;
    create_shortcut(&dir, &desktop)?;

    println!("  registrando en Agregar o quitar programas");
    register_uninstall(&dir)?;

    println!("Instalacion completa.");

    if silent {
        return Ok(());
    }

    println!("Abriendo zeexap");
    let _ = Command::new(&app).current_dir(&dir).spawn();
    Ok(())
}

fn uninstall(silent: bool) -> Result<(), String> {
    let detached = std::env::args().any(|value| value == "--detached");
    let dir = install_dir()?;

    if !detached {
        return spawn_detached_copy();
    }

    println!("Desinstalando de {}", dir.display());
    let _ = unregister_uninstall();

    for shortcut in [
        start_menu_dir().map(|path| path.join("zeexap.lnk")),
        desktop_dir().map(|path| path.join("zeexap.lnk")),
    ] {
        if let Ok(shortcut) = shortcut {
            let _ = std::fs::remove_file(shortcut);
        }
    }

    println!("  borrando archivos");
    let removed = remove_with_retries(&dir)?;
    if !removed {
        return Err(String::from(
            "no pude borrar todos los archivos; cerra zeexap y volve a intentar",
        ));
    }

    schedule_self_removal();

    if silent {
        return Ok(());
    }

    println!("Desinstalacion completa.");
    Ok(())
}

fn spawn_detached_copy() -> Result<(), String> {
    let source = std::env::current_exe().map_err(|error| error.to_string())?;
    let target = std::env::temp_dir().join("zeexap-desinstalar.exe");

    std::fs::copy(&source, &target)
        .map_err(|error| format!("no pude preparar el desinstalador: {error}"))?;

    let mut command = Command::new(&target);
    command.args(["--uninstall", "--detached", "--silent"]);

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

fn install_dir() -> Result<PathBuf, String> {
    let local =
        std::env::var_os("LOCALAPPDATA").ok_or_else(|| String::from("no encontre LOCALAPPDATA"))?;

    Ok(PathBuf::from(local).join("Programs").join(APP_NAME))
}

fn start_menu_dir() -> Result<PathBuf, String> {
    let appdata = std::env::var_os("APPDATA").ok_or_else(|| String::from("no encontre APPDATA"))?;

    Ok(PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs"))
}

fn desktop_dir() -> Result<PathBuf, String> {
    let profile =
        std::env::var_os("USERPROFILE").ok_or_else(|| String::from("no encontre USERPROFILE"))?;
    let plain = PathBuf::from(&profile).join("Desktop");

    if plain.is_dir() {
        return Ok(plain);
    }

    let onedrive = PathBuf::from(&profile).join("OneDrive").join("Desktop");

    match onedrive.is_dir() {
        true => Ok(onedrive),
        false => Ok(plain),
    }
}

fn create_shortcut(dir: &Path, shortcut: &Path) -> Result<(), String> {
    let app = dir.join("zeexap.exe");
    let script = format!(
        "$shell = New-Object -ComObject WScript.Shell; \
         $link = $shell.CreateShortcut('{}'); \
         $link.TargetPath = '{}'; \
         $link.WorkingDirectory = '{}'; \
         $link.IconLocation = '{},0'; \
         $link.Description = 'Panel de control de servidores zeexap'; \
         $link.Save()",
        shortcut.display(),
        app.display(),
        dir.display(),
        app.display()
    );

    run_powershell(&script)
}

fn register_uninstall(dir: &Path) -> Result<(), String> {
    let app = dir.join("zeexap.exe");
    let uninstaller = dir.join("desinstalar.exe");

    add_reg("DisplayName", APP_NAME)?;
    add_reg("DisplayVersion", VERSION)?;
    add_reg("Publisher", PUBLISHER)?;
    add_reg("InstallLocation", &dir.display().to_string())?;
    add_reg("DisplayIcon", &format!("{},0", app.display()))?;
    add_reg(
        "UninstallString",
        &format!("\"{}\" --uninstall", uninstaller.display()),
    )?;
    add_reg(
        "QuietUninstallString",
        &format!("\"{}\" --uninstall --silent", uninstaller.display()),
    )?;
    add_reg("NoModify", "1")?;
    add_reg("NoRepair", "1")
}

fn add_reg(name: &str, value: &str) -> Result<(), String> {
    let output = Command::new("reg")
        .args([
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
        .output()
        .map_err(|error| format!("no pude escribir el registro: {error}"))?;

    match output.status.success() {
        true => Ok(()),
        false => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
    }
}

fn unregister_uninstall() -> Result<(), String> {
    let output = Command::new("reg")
        .args(["delete", UNINSTALL_KEY, "/f"])
        .output()
        .map_err(|error| format!("no pude borrar el registro: {error}"))?;

    match output.status.success() {
        true => Ok(()),
        false => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
    }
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

fn pause() {
    println!();
    println!("Presiona Enter para cerrar.");
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
}
