use std::path::PathBuf;

use crate::backup::BackupInfo;
use crate::connections::Connection;
use crate::deploy::detect::DetectedServer;
use crate::deploy::files::{CompareReport, RemoteEntry};
use crate::deploy::inspect::Report;
use crate::deploy::Profile;
use crate::repair::RepairReport;
use crate::service::{ServiceId, SupervisorSnapshot};
use crate::settings::Settings;
use crate::sql::{QueryResult, SchemaInfo};

#[derive(Clone, Debug)]
pub enum Command {
    Start(ServiceId),
    Stop(ServiceId),
    Restart(ServiceId),
    StartAll,
    Refresh,
    CreateBackup,
    RestoreBackup(PathBuf),
    DeleteBackup(PathBuf),
    RunRepair,
    AddConnection(Box<Connection>),
    RemoveConnection(String),
    OpenConnection(String),
    RefreshConnections,
    SaveDeployProfile(Box<Profile>),
    TestDeploy(Box<DeployRequest>),
    Deploy(Box<DeployRequest>),
    DetectServers,
    InstallStack,
    InspectServer(Box<Profile>),
    ListServerFiles(String),
    CompareServer(String),
    RunSql(Box<SqlRequest>),
    LoadSqlSchema(Box<SqlRequest>),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleLevel {
    Info,
    Success,
    Warning,
    Error,
}

impl ConsoleLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Success => "OK",
            Self::Warning => "AVISO",
            Self::Error => "ERROR",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ConsoleLine {
    pub level: ConsoleLevel,
    pub stamp: String,
    pub source: String,
    pub message: String,
}

impl ConsoleLine {
    pub fn new(level: ConsoleLevel, source: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            level,
            stamp: chrono::Local::now().format("%H:%M:%S").to_string(),
            source: source.into(),
            message: message.into(),
        }
    }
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
    Connections(Vec<Connection>),
    DeployProfile(Box<Profile>),
    DetectedServers(Vec<DetectedServer>),
    ServerReport(Box<Report>),
    ServerFiles(Box<RemoteListing>),
    ServerCompare(Box<CompareReport>),
    SqlResult(Box<QueryResult>),
    SqlSchema(Box<SchemaInfo>),
    Repair(Box<RepairReport>),
    Settings(Box<Settings>),
    Notice(Notice),
    Console(ConsoleLine),
    Busy(Option<String>),
    Finished,
}

#[derive(Clone, Debug)]
pub struct SqlRequest {
    pub connection_id: String,
    pub database: String,
    pub sql: String,
    pub password: String,
    pub limit: usize,
}

#[derive(Clone, Debug)]
pub struct DeployRequest {
    pub profile: Profile,
    pub database_password: String,
    pub simulate: bool,
}

#[derive(Clone, Debug)]
pub struct RemoteListing {
    pub dir: String,
    pub entries: Vec<RemoteEntry>,
}

impl RemoteListing {
    pub fn files(&self) -> usize {
        self.entries.iter().filter(|entry| !entry.is_dir).count()
    }

    pub fn folders(&self) -> usize {
        self.entries.iter().filter(|entry| entry.is_dir).count()
    }

    pub fn summary(&self) -> String {
        format!("{} archivos y {} carpetas", self.files(), self.folders())
    }
}

#[derive(Clone, Debug)]
pub enum WorkerMessage {
    Command(Command),
}
