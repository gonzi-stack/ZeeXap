use std::path::PathBuf;

use crate::backup::BackupInfo;
use crate::repair::RepairReport;
use crate::service::{ServiceId, SupervisorSnapshot};
use crate::settings::Settings;

#[derive(Clone, Debug)]
pub enum Command {
    Start(ServiceId),
    Stop(ServiceId),
    Restart(ServiceId),
    StartAll,
    StopAll,
    Refresh,
    CreateBackup,
    RestoreBackup(PathBuf),
    DeleteBackup(PathBuf),
    RunRepair,
    OpenPhpMyAdmin,
    InstallPhpMyAdmin,
    OpenSite,
    SaveSettings(Box<Settings>),
    SetStackRoot(Option<PathBuf>),
    ReloadStack,
    Shutdown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoticeLevel {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub level: NoticeLevel,
    pub text: String,
}

impl Notice {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            level: NoticeLevel::Info,
            text: text.into(),
        }
    }

    pub fn success(text: impl Into<String>) -> Self {
        Self {
            level: NoticeLevel::Success,
            text: text.into(),
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            level: NoticeLevel::Error,
            text: text.into(),
        }
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Snapshot(Box<SupervisorSnapshot>),
    Backups(Vec<BackupInfo>),
    Repair(Box<RepairReport>),
    Settings(Box<Settings>),
    Notice(Notice),
    Busy(Option<String>),
    Finished,
}

#[derive(Clone, Debug)]
pub enum WorkerMessage {
    Command(Command),
}
