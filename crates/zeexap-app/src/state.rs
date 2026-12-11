use std::path::PathBuf;

use zeexap_core::backup::BackupInfo;
use zeexap_core::commands::Notice;
use zeexap_core::repair::RepairReport;
use zeexap_core::service::SupervisorSnapshot;
use zeexap_core::settings::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Dashboard,
    Services,
    Backups,
    Repair,
    Settings,
    Logs,
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Dashboard,
        Tab::Services,
        Tab::Backups,
        Tab::Repair,
        Tab::Settings,
        Tab::Logs,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Panel",
            Self::Services => "Servicios",
            Self::Backups => "Respaldos",
            Self::Repair => "Reparacion",
            Self::Settings => "Ajustes",
            Self::Logs => "Registros",
        }
    }

    pub fn caption(self) -> &'static str {
        match self {
            Self::Dashboard => "Estado general y accesos rapidos",
            Self::Services => "Arranque y parada de cada servicio",
            Self::Backups => "Copias automaticas y restauracion",
            Self::Repair => "Diagnostico de bases y corrupcion",
            Self::Settings => "Rutas, puertos y comportamiento",
            Self::Logs => "Ultimas lineas de cada servicio",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Confirm {
    RestoreBackup { path: PathBuf, label: String },
    DeleteBackup { path: PathBuf, label: String },
    InstallPhpMyAdmin,
    StopAll,
    CloseWithServices,
    ExitAll,
}

#[derive(Clone, Debug)]
pub enum Action {
    Start(zeexap_core::service::ServiceId),
    Stop(zeexap_core::service::ServiceId),
    Restart(zeexap_core::service::ServiceId),
    StartAll,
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
