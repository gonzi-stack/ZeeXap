use std::sync::mpsc::Sender;

use serde::Serialize;
use serde_json::{json, Value};

use crate::commands::WorkerMessage;

#[derive(Clone, Debug, Default, Serialize)]
pub struct ServiceView {
    pub id: String,
    pub label: String,
    pub state: String,
    pub port: u16,
    pub url: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ConsoleView {
    pub stamp: String,
    pub level: String,
    pub source: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct LogView {
    pub service: String,
    pub path: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ResultView {
    pub summary: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub message: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct DeployView {
    pub host: String,
    pub user: String,
    pub port: u16,
    pub key_path: String,
    pub remote_dir: String,
    pub domain: String,
    pub web_port: u16,
    pub browse_dir: String,
    pub detected: Vec<String>,
    pub report_title: Option<String>,
    pub report_sections: Vec<(String, Vec<(String, String)>)>,
    pub files: Option<String>,
    pub compare: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct AgentState {
    pub app_version: String,
    pub tab: String,
    pub busy: Option<String>,
    pub stack_root: Option<String>,
    pub htdocs: Option<String>,
    pub phpmyadmin_url: Option<String>,
    pub site_url: Option<String>,
    pub services: Vec<ServiceView>,
    pub console: Vec<ConsoleView>,
    pub logs: Vec<LogView>,
    pub database: String,
    pub sql_text: String,
    pub sql_result: Option<ResultView>,
    pub schema: Vec<(String, Vec<String>)>,
    pub deploy: DeployView,
}

impl AgentState {
    pub fn to_json(&self) -> Value {
        json!(self)
    }

    pub fn service(&self, id: &str) -> Option<&ServiceView> {
        self.services
            .iter()
            .find(|service| service.id == id || service.label.eq_ignore_ascii_case(id))
    }

    pub fn log_path(&self, service: &str) -> Option<String> {
        self.logs
            .iter()
            .find(|log| log.service.eq_ignore_ascii_case(service))
            .map(|log| log.path.clone())
    }
}

impl ConsoleView {
    pub fn render(&self) -> String {
        format!(
            "{} {} {}: {}",
            self.stamp, self.level, self.source, self.message
        )
    }
}

#[derive(Clone, Debug)]
pub enum UiAction {
    SwitchTab(String),
    SetField { field: String, value: String },
    Run(String),
}

#[derive(Debug)]
pub struct McpConfig {
    pub enabled: bool,
    pub port: u16,
    pub token: String,
}

impl McpConfig {
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}/mcp", self.port)
    }
}

pub struct McpShared {
    pub state: AgentState,
    pub ui_actions: Vec<UiAction>,
    pub commands: Sender<WorkerMessage>,
}

pub type Bridge = std::sync::Arc<std::sync::Mutex<McpShared>>;

pub fn bridge(commands: Sender<WorkerMessage>, version: &str) -> Bridge {
    let state = AgentState {
        app_version: version.to_string(),
        ..AgentState::default()
    };

    std::sync::Arc::new(std::sync::Mutex::new(McpShared {
        state,
        ui_actions: Vec::new(),
        commands,
    }))
}
