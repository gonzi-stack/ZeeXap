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
}

impl Tab {
    pub const NAV: [Tab; 3] = [Tab::Dashboard, Tab::Console, Tab::Logs];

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
    RequestConfirm(Confirm),
    CancelConfirm,
    ConfirmAccept,
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub notice: Notice,
    pub age_seconds: f64,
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
