use serde::{Deserialize, Serialize};

use crate::settings::{
    DEFAULT_FTP_PORT, DEFAULT_HTTP_PORT, DEFAULT_MAIL_PORT, DEFAULT_MYSQL_PORT, DEFAULT_PHP_PORT,
    DEFAULT_TOMCAT_PORT,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ServiceId {
    Apache,
    Mysql,
    Php,
    FileZilla,
    Mercury,
    Tomcat,
}

impl ServiceId {
    pub const ALL: [ServiceId; 6] = [
        ServiceId::Apache,
        ServiceId::Mysql,
        ServiceId::FileZilla,
        ServiceId::Mercury,
        ServiceId::Tomcat,
        ServiceId::Php,
    ];

    pub const SHOWN: [ServiceId; 5] = [
        ServiceId::Apache,
        ServiceId::Mysql,
        ServiceId::FileZilla,
        ServiceId::Mercury,
        ServiceId::Tomcat,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Apache => "Apache",
            Self::Mysql => "MySQL",
            Self::Php => "PHP",
            Self::FileZilla => "FileZilla",
            Self::Mercury => "Mercury",
            Self::Tomcat => "Tomcat",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Apache => "apache",
            Self::Mysql => "mysql",
            Self::Php => "php",
            Self::FileZilla => "filezilla",
            Self::Mercury => "mercury",
            Self::Tomcat => "tomcat",
        }
    }

    pub fn default_port(self) -> u16 {
        match self {
            Self::Apache => DEFAULT_HTTP_PORT,
            Self::Mysql => DEFAULT_MYSQL_PORT,
            Self::Php => DEFAULT_PHP_PORT,
            Self::FileZilla => DEFAULT_FTP_PORT,
            Self::Mercury => DEFAULT_MAIL_PORT,
            Self::Tomcat => DEFAULT_TOMCAT_PORT,
        }
    }

    pub fn hint(self) -> &'static str {
        match self {
            Self::Apache => "Servidor web",
            Self::Mysql => "Base de datos",
            Self::Php => "Interprete PHP",
            Self::FileZilla => "Servidor FTP",
            Self::Mercury => "Servidor de correo",
            Self::Tomcat => "Servidor de aplicaciones Java",
        }
    }

    pub fn is_auxiliary(self) -> bool {
        matches!(self, Self::FileZilla | Self::Mercury | Self::Tomcat)
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|service| service.slug() == slug)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServiceState {
    Stopped,
    Starting,
    Running,
    Stopping,
    Failed(String),
}

impl ServiceState {
    pub fn label(&self) -> String {
        match self {
            Self::Stopped => String::from("Detenido"),
            Self::Starting => String::from("Iniciando"),
            Self::Running => String::from("En ejecucion"),
            Self::Stopping => String::from("Deteniendo"),
            Self::Failed(reason) => format!("Fallo: {reason}"),
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(self, Self::Starting | Self::Stopping)
    }

    pub fn is_running(&self) -> bool {
        matches!(self, Self::Running)
    }

    pub fn is_active(&self) -> bool {
        match self {
            Self::Running | Self::Starting | Self::Stopping => true,
            Self::Stopped | Self::Failed(_) => false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ServiceStatus {
    pub id: ServiceId,
    pub state: ServiceState,
    pub installed: bool,
    pub embedded: bool,
    pub port: u16,
    pub preferred_port: u16,
    pub pid: Option<u32>,
    pub external: bool,
    pub restarts: u32,
    pub uptime_seconds: u64,
    pub last_error: Option<String>,
    pub log_tail: Vec<String>,
    pub log_file: Option<String>,
}

impl ServiceStatus {
    pub fn placeholder(id: ServiceId, preferred_port: u16) -> Self {
        Self {
            id,
            state: ServiceState::Stopped,
            installed: false,
            embedded: false,
            port: preferred_port,
            preferred_port,
            pid: None,
            external: false,
            restarts: 0,
            uptime_seconds: 0,
            last_error: None,
            log_tail: Vec::new(),
            log_file: None,
        }
    }

    pub fn port_changed(&self) -> bool {
        self.port != self.preferred_port
    }
}

#[derive(Clone, Debug, Default)]
pub struct SupervisorSnapshot {
    pub services: Vec<ServiceStatus>,
    pub phpmyadmin_available: bool,
    pub phpmyadmin_installed: bool,
    pub phpmyadmin_url: Option<String>,
    pub site_url: Option<String>,
    pub stack_root: Option<String>,
    pub stack_valid: bool,
    pub htdocs: Option<String>,
    pub mysql_data_dir: Option<String>,
    pub mysql_config_file: Option<String>,
    pub local_databases: Vec<String>,
}

impl SupervisorSnapshot {
    pub fn status(&self, id: ServiceId) -> Option<&ServiceStatus> {
        self.services.iter().find(|status| status.id == id)
    }

    pub fn any_active(&self) -> bool {
        self.services.iter().any(|status| status.state.is_active())
    }

    pub fn running_count(&self) -> usize {
        self.services
            .iter()
            .filter(|status| status.state.is_running())
            .count()
    }
}
