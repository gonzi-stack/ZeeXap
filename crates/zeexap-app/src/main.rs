#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent;
mod app;
mod app_sql;
mod bridge;
mod diagnose;
mod state;
mod theme;
mod ui;
mod worker;

use zeexap_core::layout::AppPaths;
use zeexap_core::logging::AppLog;
use zeexap_core::settings::Settings;

fn window_size() -> [f32; 2] {
    let fallback = [940.0, 640.0];
    let value = match std::env::var("ZEEXAP_WINDOW_SIZE") {
        Ok(value) => value,
        Err(_) => return fallback,
    };

    let (width, height) = match value.split_once('x') {
        Some(parts) => parts,
        None => return fallback,
    };

    let parsed_width = width.trim().parse::<f32>().unwrap_or(fallback[0]);
    let parsed_height = height.trim().parse::<f32>().unwrap_or(fallback[1]);

    [
        parsed_width.clamp(680.0, 4000.0),
        parsed_height.clamp(480.0, 3000.0),
    ]
}

const TAB_ARGUMENTS: [(&str, state::Tab); 9] = [
    ("consola", state::Tab::Console),
    ("registros", state::Tab::Logs),
    ("sql", state::Tab::Sql),
    ("respaldos", state::Tab::Backups),
    ("reparacion", state::Tab::Repair),
    ("conexiones", state::Tab::Connections),
    ("despliegue", state::Tab::Deploy),
    ("ajustes", state::Tab::Settings),
    ("panel", state::Tab::Dashboard),
];

pub fn startup_tab() -> state::Tab {
    let arguments: Vec<String> = std::env::args()
        .skip(1)
        .map(|argument| argument.to_lowercase())
        .collect();

    for (needle, tab) in TAB_ARGUMENTS {
        if arguments.iter().any(|value| value.contains(needle)) {
            return tab;
        }
    }

    state::Tab::Dashboard
}

fn main() -> eframe::Result<()> {
    let paths = AppPaths::resolve();
    let _ = paths.ensure();

    let log = AppLog::new(paths.app_log());
    log.info(&format!(
        "iniciando zeexap {} en {}",
        zeexap_core::APP_VERSION,
        paths.data().display()
    ));

    let settings = Settings::load(&paths.settings_file());

    let arguments: Vec<String> = std::env::args().collect();

    if arguments.iter().any(|argument| argument == "--diagnostico") {
        std::process::exit(diagnose::run(&paths, &settings));
    }

    if arguments
        .iter()
        .any(|argument| argument == "--preparar-phpmyadmin")
    {
        std::process::exit(diagnose::prepare_phpmyadmin(&paths, &settings));
    }

    if let Some(position) = arguments
        .iter()
        .position(|argument| argument == "--ejecutar-sql")
    {
        let rest = arguments[position + 1..].to_vec();
        std::process::exit(diagnose::run_sql(&paths, &settings, &rest));
    }

    if arguments
        .iter()
        .any(|argument| argument == "--plan-despliegue")
    {
        std::process::exit(diagnose::deploy_plan(&paths));
    }

    if let Some(position) = arguments
        .iter()
        .position(|argument| argument == "--probar-conexion")
    {
        let rest = arguments[position + 1..].to_vec();
        std::process::exit(diagnose::probe_connection(&settings, &rest));
    }

    let window_title = format!("zeexap {}", zeexap_core::APP_VERSION);
    let ui_state = paths.data().join("ui");

    let initial_size = window_size();

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size(initial_size)
            .with_min_inner_size([820.0, 540.0])
            .with_title(window_title),
        centered: true,
        persist_window: false,
        persistence_path: Some(ui_state),
        ..Default::default()
    };

    let result = eframe::run_native(
        "zeexap",
        options,
        Box::new(move |cc| Ok(Box::new(app::ZeexapApp::new(cc, paths, settings, log)))),
    );

    if let Err(error) = &result {
        eprintln!("zeexap no pudo iniciar la interfaz: {error}");
    }

    result
}
