use std::path::PathBuf;

use zeexap_core::backup::BackupInfo;
use zeexap_core::commands::{ConsoleLine, Notice};
use zeexap_core::repair::RepairReport;
use zeexap_core::service::SupervisorSnapshot;
use zeexap_core::settings::Settings;

const MAX_CONSOLE_LINES: usize = 800;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Dashboard,
    Console,
    Logs,
    Backups,
    Repair,
    Settings,
    Connections,
    Deploy,
    Sql,
}

impl Tab {
    pub const NAV: [Tab; 9] = [
        Tab::Dashboard,
        Tab::Console,
        Tab::Sql,
        Tab::Logs,
        Tab::Backups,
        Tab::Repair,
        Tab::Connections,
        Tab::Deploy,
        Tab::Settings,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Dashboard => "panel",
            Self::Console => "consola",
            Self::Logs => "registros",
            Self::Backups => "respaldos",
            Self::Repair => "reparacion",
            Self::Settings => "ajustes",
            Self::Connections => "conexiones",
            Self::Deploy => "despliegue",
            Self::Sql => "sql",
        }
    }

    pub fn from_slug(name: &str) -> Option<Self> {
        let normalized = name.trim().to_lowercase();

        Self::NAV.into_iter().find(|tab| tab.slug() == normalized)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Panel",
            Self::Console => "Consola",
            Self::Logs => "Registros",
            Self::Backups => "Respaldos",
            Self::Repair => "Reparacion",
            Self::Settings => "Ajustes",
            Self::Connections => "Conexiones",
            Self::Deploy => "Despliegue",
            Self::Sql => "Editor SQL",
        }
    }

    pub fn caption(self) -> &'static str {
        match self {
            Self::Dashboard => "Estado de los servicios",
            Self::Console => "Todo lo que hace zeexap, paso a paso",
            Self::Logs => "Archivos de registro de cada servicio",
            Self::Backups => "Copias de seguridad y restauracion",
            Self::Repair => "Buscar y corregir problemas",
            Self::Settings => "Rutas, puertos y comportamiento",
            Self::Connections => "Bases de datos locales y remotas",
            Self::Deploy => "Sube tu proyecto a un servidor con Docker o Podman",
            Self::Sql => "Consulta tus bases de datos sin salir de zeexap",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Confirm {
    RestoreBackup { path: PathBuf, label: String },
    DeleteBackup { path: PathBuf, label: String },
    InstallPhpMyAdmin,
    CloseWithServices,
}

#[derive(Clone, Debug)]
pub enum Action {
    Start(zeexap_core::service::ServiceId),
    Stop(zeexap_core::service::ServiceId),
    Restart(zeexap_core::service::ServiceId),
    OpenPhpMyAdmin,
    OpenPhpMyAdminProject,
    OpenSite,
    CreateBackup,
    RunRepair,
    SwitchTab(Tab),
    SaveSettings,
    ResetSettings,
    PickStackRoot,
    ClearStackRoot,
    ReloadStack,
    Refresh,
    ClearConsole,
    OpenLogFile(PathBuf),
    AddConnection(Box<zeexap_core::connections::Connection>),
    RemoveConnection(String),
    OpenConnection(String),
    RefreshConnections,
    SaveDeployProfile(Box<zeexap_core::deploy::Profile>),
    TestDeploy,
    RunDeploy,
    PickSshKey,
    DetectServers,
    InstallStack,
    UseDetectedServer(usize),
    ApplyDetectedServer(usize),
    InspectServer,
    ListServerFiles,
    CompareServer,
    RunSql,
    RefreshSqlSchema,
    ExportSqlCsv,
    RequestConfirm(Confirm),
    CancelConfirm,
    ConfirmAccept,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub notice: Notice,
    pub age_seconds: f64,
}

#[derive(Default)]
pub struct SqlEditorState {
    pub cursor: usize,
    pub focused: bool,
    pub selected: usize,
    pub prefix: String,
    pub hidden: bool,
    pub collapsed: bool,
    pub popup_open: bool,
}

pub struct AppView {
    pub snapshot: SupervisorSnapshot,
    pub backups: Vec<BackupInfo>,
    pub repair: Option<RepairReport>,
    pub settings: Settings,
    pub draft: Settings,
    pub settings_dirty: bool,
    pub busy: Option<String>,
    pub toast: Option<Toast>,
    pub confirm: Option<Confirm>,
    pub tab: Tab,
    pub console: Vec<ConsoleLine>,
    pub connections: Vec<zeexap_core::connections::Connection>,
    pub connection_draft: zeexap_core::connections::Connection,
    pub deploy_profile: zeexap_core::deploy::Profile,
    pub deploy_password: String,
    pub deploy_simulate: bool,
    pub sql_text: String,
    pub sql_database: String,
    pub sql_password: String,
    pub sql_connection_id: Option<String>,
    pub sql_result: Option<zeexap_core::sql::QueryResult>,
    pub sql_schema: Option<zeexap_core::sql::SchemaInfo>,
    pub sql_history: Vec<String>,
    pub sql_defaults_done: bool,
    pub sql_editor: SqlEditorState,
    pub deploy_detected: Vec<zeexap_core::deploy::detect::DetectedServer>,
    pub server_report: Option<zeexap_core::deploy::inspect::Report>,
    pub deploy_auto_inspected: bool,
    pub server_files: Option<zeexap_core::commands::RemoteListing>,
    pub server_compare: Option<zeexap_core::deploy::files::CompareReport>,
    pub server_browse_dir: String,
    pub data_dir: std::path::PathBuf,
    pub mcp_running: bool,
    pub mcp_error: Option<String>,
}

impl AppView {
    pub fn new(settings: Settings) -> Self {
        Self {
            snapshot: SupervisorSnapshot::default(),
            backups: Vec::new(),
            repair: None,
            draft: settings.clone(),
            settings,
            settings_dirty: false,
            busy: None,
            toast: None,
            confirm: None,
            tab: Tab::Dashboard,
            console: Vec::new(),
            connections: Vec::new(),
            connection_draft: zeexap_core::connections::Connection::default(),
            deploy_profile: zeexap_core::deploy::Profile::default(),
            deploy_password: String::new(),
            deploy_simulate: false,
            sql_text: String::new(),
            sql_database: String::new(),
            sql_password: String::new(),
            sql_connection_id: None,
            sql_result: None,
            sql_schema: None,
            sql_history: Vec::new(),
            sql_defaults_done: false,
            sql_editor: SqlEditorState::default(),
            deploy_detected: Vec::new(),
            server_report: None,
            deploy_auto_inspected: false,
            server_files: None,
            server_compare: None,
            server_browse_dir: String::from("/var/www/html"),
            data_dir: std::path::PathBuf::new(),
            mcp_running: false,
            mcp_error: None,
        }
    }

    pub fn push_console(&mut self, line: ConsoleLine) {
        self.console.push(line);
        if self.console.len() > MAX_CONSOLE_LINES {
            let excess = self.console.len() - MAX_CONSOLE_LINES;
            self.console.drain(0..excess);
        }
    }

    pub fn notify(&mut self, notice: Notice) {
        self.toast = Some(Toast {
            notice,
            age_seconds: 0.0,
        });
    }

    pub fn tick_toast(&mut self, delta_seconds: f64) {
        let toast = match self.toast.as_mut() {
            Some(toast) => toast,
            None => return,
        };

        toast.age_seconds += delta_seconds;
        if toast.age_seconds > 8.0 {
            self.toast = None;
        }
    }

    pub fn sync_from_settings(&mut self) {
        self.settings = self.draft.clone();
        self.settings_dirty = false;
    }
}
