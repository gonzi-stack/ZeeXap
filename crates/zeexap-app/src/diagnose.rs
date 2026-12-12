use zeexap_core::fsutil;
use zeexap_core::layout::{AppPaths, StackLayout};
use zeexap_core::settings::Settings;
use zeexap_core::supervisor::Supervisor;

const REPORT_FILE: &str = "diagnostico.txt";

pub fn prepare_phpmyadmin(paths: &AppPaths, settings: &Settings) -> i32 {
    let stack = match StackLayout::detect(settings.stack_root.as_deref()) {
        Some(stack) => stack,
        None => {
            println!("no hay instalacion detectada");
            return 1;
        }
    };

    let supervisor = Supervisor::new(paths.clone(), settings.clone());
    let port = supervisor.effective_port(zeexap_core::service::ServiceId::Mysql);

    match zeexap_core::phpmyadmin::ensure_control_user(&stack, port) {
        Ok(true) => {
            println!("usuario interno de phpMyAdmin preparado");
            0
        }
        Ok(false) => {
            println!("la configuracion de phpMyAdmin no usa usuario interno");
            0
        }
        Err(error) => {
            println!("error: {error}");
            1
        }
    }
}

pub fn probe_connection(settings: &Settings, args: &[String]) -> i32 {
    let stack = match StackLayout::detect(settings.stack_root.as_deref()) {
        Some(stack) => stack,
        None => {
            println!("no hay instalacion detectada");
            return 1;
        }
    };

    let host = args
        .first()
        .cloned()
        .unwrap_or_else(|| String::from("127.0.0.1"));
    let port = args
        .get(1)
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(3306);
    let user = args.get(2).cloned().unwrap_or_else(|| String::from("root"));
    let password = args.get(3).cloned().unwrap_or_default();

    let connection = zeexap_core::connections::Connection {
        host,
        port,
        user,
        password,
        ..zeexap_core::connections::Connection::default()
    };

    match zeexap_core::connections::probe::probe(&stack, &connection) {
        Ok(version) => {
            println!("conexion correcta, servidor {version}");
            0
        }
        Err(error) => {
            println!("conexion fallida: {error}");
            1
        }
    }
}

pub fn run_sql(paths: &AppPaths, settings: &Settings, args: &[String]) -> i32 {
    let stack = match StackLayout::detect(settings.stack_root.as_deref()) {
        Some(stack) => stack,
        None => {
            println!("no hay instalacion detectada");
            return 1;
        }
    };

    let mut store = zeexap_core::connections::ConnectionStore::load(
        &zeexap_core::connections::store_path(&paths.data()),
    );
    store.detect_local();

    let connection = match store
        .connections
        .iter()
        .find(|entry| entry.detected && entry.enabled)
        .cloned()
    {
        Some(connection) => connection,
        None => {
            println!("no hay conexiones detectadas");
            return 1;
        }
    };

    let sql = match args.first() {
        Some(sql) => sql.clone(),
        None => String::from("SELECT VERSION()"),
    };
    let database = args.get(1).cloned().unwrap_or_default();
    let password = args.get(2).cloned().unwrap_or_default();

    match zeexap_core::sql::execute(&stack, &connection, &password, &database, &sql, 50) {
        Ok(result) => {
            println!("{}", result.summary());
            for column in &result.columns {
                print!("{column}\t");
            }
            println!();
            for row in &result.rows {
                for cell in row {
                    print!("{cell}\t");
                }
                println!();
            }
            0
        }
        Err(error) => {
            println!("error: {error}");
            1
        }
    }
}

pub fn deploy_plan(paths: &AppPaths) -> i32 {
    let profile = zeexap_core::deploy::load(&zeexap_core::deploy::store_path(&paths.data()));

    if !profile.is_ready() {
        println!("el perfil de despliegue no tiene host o usuario");
        return 1;
    }

    println!("{}", zeexap_core::deploy::run::plan(&profile));
    0
}

pub fn run(paths: &AppPaths, settings: &Settings) -> i32 {
    let report = build_report(paths, settings);
    println!("{report}");
    let _ = fsutil::atomic_write(&paths.logs_dir().join(REPORT_FILE), &report);
    0
}

fn build_report(paths: &AppPaths, settings: &Settings) -> String {
    let mut lines: Vec<String> = Vec::new();
    lines.push(format!("zeexap {}", zeexap_core::APP_VERSION));
    lines.push(format!("datos: {}", paths.data().display()));

    let stack = match StackLayout::detect(settings.stack_root.as_deref()) {
        Some(stack) => stack,
        None => {
            lines.push(String::from("pila: no detectada"));
            return lines.join("\n");
        }
    };

    lines.push(format!("pila: {}", stack.root.display()));
    lines.push(format!("apache: {}", stack.apache_exe.display()));
    lines.push(format!("mysql: {}", stack.mysql_exe.display()));
    lines.push(format!(
        "config mysql de la pila: {}",
        describe(&stack.mysql_config)
    ));
    lines.push(format!("datadir mysql: {}", stack.mysql_data.display()));
    lines.push(format!("htdocs: {}", stack.htdocs.display()));
    lines.push(format!("php: {}", describe(&stack.php_exe)));
    lines.push(format!("phpmyadmin: {}", describe(&stack.phpmyadmin)));
    lines.push(format!("filezilla: {}", describe(&stack.filezilla_exe)));
    lines.push(format!("mercury: {}", describe(&stack.mercury_exe)));
    lines.push(format!(
        "tomcat: {} (puerto {})",
        describe(&stack.tomcat_exe),
        match stack.tomcat_config_port {
            Some(port) => port.to_string(),
            None => String::from("sin definir"),
        }
    ));

    let supervisor = Supervisor::new(paths.clone(), settings.clone());
    match supervisor.ensure_configs() {
        Ok(configs) => {
            lines.push(format!("httpd.conf: {}", configs.httpd_conf.display()));
            lines.push(format!("my.ini: {}", configs.my_ini.display()));
            lines.push(format!("php.ini: {}", configs.php_ini.display()));
            lines.push(summarize_my_ini(&configs.my_ini));
        }
        Err(error) => lines.push(format!("error al generar configuraciones: {error}")),
    }

    lines.join("\n")
}

fn summarize_my_ini(path: &std::path::Path) -> String {
    let text = match fsutil::read_text_optional(path) {
        Some(text) => text,
        None => return String::from("my.ini generado: no legible"),
    };

    let mut parts = Vec::new();
    for key in [
        "datadir",
        "innodb_log_file_size",
        "innodb_data_file_path",
        "innodb_data_home_dir",
    ] {
        if let Some(found) = zeexap_core::mysql_ini::parse_value(&text, key) {
            parts.push(format!("{key}={found}"));
        }
    }

    if let Some(port) = zeexap_core::mysql_ini::parse_value_last(&text, "port") {
        parts.push(format!("port={port}"));
    }

    format!("my.ini efectivo: {}", parts.join(", "))
}

fn describe(path: &Option<std::path::PathBuf>) -> String {
    match path {
        Some(path) => path.display().to_string(),
        None => String::from("no encontrado"),
    }
}
