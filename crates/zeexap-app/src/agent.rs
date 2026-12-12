use std::path::PathBuf;

use zeexap_core::mcp::{
    self, AgentState, ConsoleView, DeployView, LogView, McpConfig, ResultView, Server, ServiceView,
    UiAction,
};
use zeexap_core::service::{ServiceId, ServiceStatus};
use zeexap_core::settings::Settings;

use crate::bridge::Bridge;
use crate::state::AppView;

const MAX_CONSOLE: usize = 120;

pub struct Agent {
    bridge: mcp::Bridge,
    server: Option<Server>,
    data_dir: PathBuf,
    error: Option<String>,
    running: bool,
    signature: String,
}

impl Agent {
    pub fn new(bridge: &Bridge, settings: &Settings, data_dir: PathBuf) -> Self {
        let shared = mcp::bridge(bridge.sender(), zeexap_core::APP_VERSION);
        let mut agent = Self {
            bridge: shared,
            server: None,
            data_dir,
            error: None,
            running: false,
            signature: String::new(),
        };

        agent.apply_settings(settings);
        agent
    }

    pub fn apply_settings(&mut self, settings: &Settings) {
        let config = McpConfig {
            enabled: settings.mcp_enabled,
            port: settings.mcp_port,
            token: settings.mcp_token.clone(),
        };

        let signature = format!("{}:{}:{}", config.enabled, config.port, config.token);
        if signature == self.signature {
            return;
        }

        self.signature = signature;
        self.server = None;
        self.running = false;
        self.error = None;

        if !config.enabled {
            return;
        }

        match Server::start(config, self.bridge.clone(), self.data_dir.clone()) {
            Ok(server) => {
                self.running = true;
                self.server = Some(server);
            }
            Err(error) => {
                self.error = Some(error.to_string());
            }
        }
    }

    pub fn sync(&self, view: &AppView) {
        let state = self.build_state(view);
        let mut shared = match self.bridge.lock() {
            Ok(shared) => shared,
            Err(poisoned) => poisoned.into_inner(),
        };

        shared.state = state;
    }

    pub fn drain(&self) -> Vec<UiAction> {
        let mut shared = match self.bridge.lock() {
            Ok(shared) => shared,
            Err(poisoned) => poisoned.into_inner(),
        };

        std::mem::take(&mut shared.ui_actions)
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    fn build_state(&self, view: &AppView) -> AgentState {
        let mut state = AgentState {
            app_version: zeexap_core::APP_VERSION.to_string(),
            tab: view.tab.slug().to_string(),
            busy: view.busy.clone(),
            stack_root: view.snapshot.stack_root.clone(),
            htdocs: view.snapshot.htdocs.clone(),
            phpmyadmin_url: view.snapshot.phpmyadmin_url.clone(),
            site_url: view.snapshot.site_url.clone(),
            services: view
                .snapshot
                .services
                .iter()
                .map(|status| service_view(status, view))
                .collect(),
            console: view
                .console
                .iter()
                .rev()
                .take(MAX_CONSOLE)
                .rev()
                .map(|line| ConsoleView {
                    stamp: line.stamp.clone(),
                    level: line.level.label().to_string(),
                    source: line.source.clone(),
                    message: line.message.clone(),
                })
                .collect(),
            logs: view
                .snapshot
                .services
                .iter()
                .filter_map(|status| {
                    status.log_file.as_ref().map(|path| LogView {
                        service: status.id.slug().to_string(),
                        path: path.clone(),
                    })
                })
                .collect(),
            database: view.sql_database.clone(),
            sql_text: view.sql_text.clone(),
            sql_result: view.sql_result.as_ref().map(|result| ResultView {
                summary: result.summary(),
                columns: result.columns.clone(),
                rows: result.rows.iter().take(20).cloned().collect(),
                message: result.message.clone(),
            }),
            schema: view
                .sql_schema
                .as_ref()
                .map(|schema| {
                    schema
                        .tables
                        .iter()
                        .map(|table| (table.name.clone(), table.columns.clone()))
                        .collect()
                })
                .unwrap_or_default(),
            deploy: DeployView {
                host: view.deploy_profile.host.clone(),
                user: view.deploy_profile.user.clone(),
                port: view.deploy_profile.ssh_port,
                key_path: view.deploy_profile.key_path.clone(),
                remote_dir: view.deploy_profile.remote_dir.clone(),
                domain: view.deploy_profile.domain.clone(),
                web_port: view.deploy_profile.web_port,
                browse_dir: view.server_browse_dir.clone(),
                detected: view
                    .deploy_detected
                    .iter()
                    .map(|server| format!("{} {}", server.label, server.endpoint()))
                    .collect(),
                report_title: view.server_report.as_ref().map(|report| report.title()),
                report_sections: view
                    .server_report
                    .as_ref()
                    .map(|report| {
                        report
                            .sections
                            .iter()
                            .map(|section| {
                                let items = section
                                    .items
                                    .iter()
                                    .map(|item| (item.key.clone(), item.value.clone()))
                                    .collect::<Vec<(String, String)>>();
                                (section.title.clone(), items)
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                files: view
                    .server_files
                    .as_ref()
                    .map(|listing| format!("{} - {}", listing.dir, listing.summary())),
                compare: view
                    .server_compare
                    .as_ref()
                    .map(|report| report.summary()),
            },
        };

        state.services.shrink_to_fit();
        state
    }
}

fn service_view(status: &ServiceStatus, view: &AppView) -> ServiceView {
    let url = match status.id {
        ServiceId::Apache => view.snapshot.site_url.clone(),
        _ => None,
    };

    ServiceView {
        id: status.id.slug().to_string(),
        label: status.id.label().to_string(),
        state: status.state.label(),
        port: status.port,
        url,
    }
}
