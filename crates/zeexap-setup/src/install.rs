use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};

use crate::identity::{APP_EXE, UNINSTALLER_EXE, VERSION};
use crate::paths;
use crate::registry;
use crate::shortcuts;

const APP_BYTES: &[u8] = include_bytes!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/release/zeexap.exe"
));

pub enum Progress {
    Step(f32, String),
    Done,
    Failed(String),
}

#[derive(Clone)]
pub struct Options {
    pub dir: PathBuf,
    pub desktop_shortcut: bool,
    pub launch_after: bool,
}

impl Options {
    pub fn defaults() -> Self {
        Self {
            dir: paths::install_dir(),
            desktop_shortcut: true,
            launch_after: true,
        }
    }
}

pub fn install_thread(options: Options) -> Receiver<Progress> {
    let (sender, receiver) = channel();

    std::thread::spawn(move || run_thread(&sender, &options));

    receiver
}

pub fn run_silent() -> i32 {
    let options = Options::defaults();
    let log = paths::setup_log();
    let notify = |_: f32, text: &str| append_log(&log, text);

    match apply(&options, &notify) {
        Ok(()) => 0,
        Err(error) => {
            append_log(&log, &format!("error: {error}"));
            1
        }
    }
}

pub fn launch(dir: &Path) {
    let app = dir.join(APP_EXE);
    let _ = Command::new(&app).current_dir(dir).spawn();
}

fn run_thread(sender: &Sender<Progress>, options: &Options) {
    let notify = |fraction: f32, text: &str| {
        let _ = sender.send(Progress::Step(fraction, text.to_owned()));
    };

    match apply(options, &notify) {
        Ok(()) => {
            let _ = sender.send(Progress::Done);
        }
        Err(error) => {
            let _ = sender.send(Progress::Failed(error));
        }
    }
}

fn apply(options: &Options, notify: &dyn Fn(f32, &str)) -> Result<(), String> {
    let dir = options.dir.clone();

    notify(0.05, "Creando la carpeta de instalacion");
    std::fs::create_dir_all(&dir).map_err(|error| format!("no pude crear la carpeta: {error}"))?;

    notify(0.2, "Copiando el ejecutable de zeexap");
    write_app(&dir)?;

    notify(0.65, "Copiando el desinstalador");
    write_uninstaller(&dir)?;
    write_version(&dir)?;

    notify(0.75, "Creando accesos directos");
    create_shortcuts(options)?;

    notify(0.9, "Registrando en Agregar o quitar programas");
    registry::register_uninstall(&dir)?;

    notify(1.0, "Instalacion completa");

    Ok(())
}

fn write_app(dir: &Path) -> Result<(), String> {
    let app = dir.join(APP_EXE);

    std::fs::write(&app, APP_BYTES).map_err(|error| format!("no pude copiar {APP_EXE}: {error}"))
}

fn write_uninstaller(dir: &Path) -> Result<(), String> {
    let source = std::env::current_exe().map_err(|error| error.to_string())?;
    let target = dir.join(UNINSTALLER_EXE);

    std::fs::copy(&source, &target)
        .map_err(|error| format!("no pude copiar el desinstalador: {error}"))
        .map(|_| ())
}

fn write_version(dir: &Path) -> Result<(), String> {
    std::fs::write(dir.join("version.txt"), VERSION)
        .map_err(|error| format!("no pude escribir la version: {error}"))
}

fn create_shortcuts(options: &Options) -> Result<(), String> {
    shortcuts::create_start_menu(&options.dir)?;

    if !options.desktop_shortcut {
        return Ok(());
    }

    shortcuts::create_desktop(&options.dir)
}

fn append_log(path: &Path, text: &str) {
    let line = format!("{text}\n");
    let written = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut file| file.write_all(line.as_bytes()));

    let _ = written;
}
