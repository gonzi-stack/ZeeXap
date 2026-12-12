use std::time::{Duration, Instant};

use eframe::egui;
use zeexap_core::commands::{Command, Event};
use zeexap_core::layout::AppPaths;
use zeexap_core::logging::AppLog;
use zeexap_core::phpmyadmin;
use zeexap_core::platform;
use zeexap_core::settings::Settings;

use crate::agent::Agent;
use crate::bridge::Bridge;
use crate::state::{Action, AppView, Confirm};
use crate::theme;
use crate::ui;

const REPAINT_INTERVAL: Duration = Duration::from_millis(500);

pub struct ZeexapApp {
    pub(crate) view: AppView,
    pub(crate) bridge: Bridge,
    agent: Agent,
    ctx: egui::Context,
    allow_close: bool,
    exit_requested: bool,
    last_frame: Option<Instant>,
    window_clamped: bool,
}

impl ZeexapApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        paths: AppPaths,
        settings: Settings,
        log: AppLog,
    ) -> Self {
        theme::apply(&cc.egui_ctx, settings.theme);
        let bridge = Bridge::spawn(
            paths.clone(),
            settings.clone(),
            log.clone(),
            cc.egui_ctx.clone(),
        );
        let agent = Agent::new(&bridge, &settings, paths.data());
        let mut view = AppView::new(settings);
        view.tab = crate::startup_tab();
        view.data_dir = paths.data();

        if let Some(error) = bridge.start_error() {
            log.error(error);
            view.notify(zeexap_core::commands::Notice::error(error.to_string()));
        }

        Self {
            view,
            bridge,
            agent,
            ctx: cc.egui_ctx.clone(),
            allow_close: false,
            exit_requested: false,
            last_frame: None,
            window_clamped: false,
        }
    }

    fn drain_events(&mut self) {
        let events = self.bridge.poll();
        for event in events {
            self.apply_event(event);
        }
    }

    fn apply_event(&mut self, event: Event) {
        match event {
            Event::Snapshot(snapshot) => self.view.snapshot = *snapshot,
            Event::Backups(backups) => self.view.backups = backups,
            Event::Repair(report) => self.view.repair = Some(*report),
            Event::Settings(settings) => self.apply_settings_event(*settings),
            Event::Notice(notice) => self.view.notify(notice),
            Event::Console(line) => self.view.push_console(line),
            Event::Connections(connections) => self.apply_connections(connections),
            Event::DeployProfile(profile) => self.view.deploy_profile = *profile,
            Event::DetectedServers(servers) => self.view.deploy_detected = servers,
            Event::ServerReport(report) => self.view.server_report = Some(*report),
            Event::ServerFiles(listing) => {
                self.view.server_browse_dir = listing.dir.clone();
                self.view.server_files = Some(*listing);
            }
            Event::ServerCompare(report) => self.view.server_compare = Some(*report),
            Event::SqlResult(result) => self.apply_sql_result(*result),
            Event::SqlSchema(schema) => self.view.sql_schema = Some(*schema),
            Event::Busy(busy) => self.view.busy = busy,
            Event::Finished => {
                if self.exit_requested {
                    self.allow_close = true;
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }

        self.ensure_sql_defaults();
    }

    fn ensure_sql_defaults(&mut self) {
        if self.view.sql_defaults_done {
            return;
        }

        if self.view.sql_connection_id.is_none() {
            self.view.sql_connection_id = self
                .view
                .connections
                .first()
                .map(|connection| connection.id.clone());
        }

        if self.view.sql_database.is_empty() {
            if let Some(name) = self.default_sql_database() {
                self.view.sql_database = name;
            }
        }

        if self.view.sql_connection_id.is_none() || self.view.sql_database.is_empty() {
            return;
        }

        self.view.sql_defaults_done = true;
        self.refresh_sql_schema();
    }

    fn apply_connections(&mut self, connections: Vec<zeexap_core::connections::Connection>) {
        self.view.connections = connections;
    }

    fn default_sql_database(&self) -> Option<String> {
        let databases = &self.view.snapshot.local_databases;

        databases
            .iter()
            .find(|name| !name.eq_ignore_ascii_case("test"))
            .or_else(|| databases.first())
            .cloned()
    }

    fn apply_settings_event(&mut self, settings: Settings) {
        if settings.theme != self.view.settings.theme {
            theme::apply(&self.ctx, settings.theme);
        }

        if !self.view.settings_dirty {
            self.view.draft = settings.clone();
        }

        self.agent.apply_settings(&settings);
        self.view.settings = settings;
    }

    fn handle_actions(&mut self, actions: Vec<Action>) {
        for action in actions {
            self.handle_action(action);
        }
    }

    fn apply_agent_requests(&mut self) {
        let requests = self.agent.drain();
        if requests.is_empty() {
            return;
        }

        let mut actions = Vec::new();

        for request in requests {
            match request {
                zeexap_core::mcp::UiAction::SwitchTab(name) => {
                    if let Some(tab) = crate::state::Tab::from_slug(&name) {
                        self.view.tab = tab;
                    }
                }
                zeexap_core::mcp::UiAction::SetField { field, value } => {
                    self.set_field(&field, value);
                }
                zeexap_core::mcp::UiAction::Run(name) => match name.as_str() {
                    "limpiar_sql" => self.view.sql_text.clear(),
                    "guardar_ajustes" => actions.push(Action::SaveSettings),
                    "guardar_perfil" => actions.push(Action::SaveDeployProfile(Box::new(
                        self.view.deploy_profile.clone(),
                    ))),
                    _ => {}
                },
            }
        }

        if !actions.is_empty() {
            self.handle_actions(actions);
        }
    }

    fn set_field(&mut self, field: &str, value: String) {
        let profile = &mut self.view.deploy_profile;

        match field {
            "sql_text" => self.view.sql_text = value,
            "sql_database" => self.view.sql_database = value,
            "deploy_host" => profile.host = value,
            "deploy_user" => profile.user = value,
            "deploy_port" => profile.ssh_port = value.trim().parse().unwrap_or(profile.ssh_port),
            "deploy_key" => profile.key_path = value,
            "deploy_remote_dir" => profile.remote_dir = value,
            "deploy_domain" => profile.domain = value,
            "deploy_web_port" => {
                profile.web_port = value.trim().parse().unwrap_or(profile.web_port)
            }
            "deploy_databases" => {
                profile.databases = value
                    .split(',')
                    .map(|entry| entry.trim().to_string())
                    .filter(|entry| !entry.is_empty())
                    .collect();
            }
            "server_browse_dir" => self.view.server_browse_dir = value,
            _ => {}
        }
    }

    fn handle_action(&mut self, action: Action) {
        match action {
            Action::Start(id) => self.bridge.send(Command::Start(id)),
            Action::Stop(id) => self.bridge.send(Command::Stop(id)),
            Action::Restart(id) => self.bridge.send(Command::Restart(id)),
            Action::OpenPhpMyAdmin => self.bridge.send(Command::OpenPhpMyAdmin),
            Action::OpenSite => self.bridge.send(Command::OpenSite),
            Action::CreateBackup => self.bridge.send(Command::CreateBackup),
            Action::RunRepair => self.bridge.send(Command::RunRepair),
            Action::Refresh => self.bridge.send(Command::Refresh),
            Action::ReloadStack => self.bridge.send(Command::ReloadStack),
            Action::ClearStackRoot => self.bridge.send(Command::SetStackRoot(None)),
            Action::SwitchTab(tab) => self.view.tab = tab,
            Action::SaveSettings => self.save_settings(),
            Action::ResetSettings => {
                self.view.draft = Settings::default();
                self.view.settings_dirty = true;
            }
            Action::PickStackRoot => self.pick_stack_root(),
            Action::ClearConsole => self.view.console.clear(),
            Action::AddConnection(draft) => self.add_connection(*draft),
            Action::RemoveConnection(id) => self.bridge.send(Command::RemoveConnection(id)),
            Action::OpenConnection(id) => self.bridge.send(Command::OpenConnection(id)),
            Action::RefreshConnections => self.bridge.send(Command::RefreshConnections),
            Action::SaveDeployProfile(profile) => {
                self.bridge.send(Command::SaveDeployProfile(profile));
            }
            Action::TestDeploy => self
                .bridge
                .send(Command::TestDeploy(Box::new(self.deploy_request()))),
            Action::RunDeploy => self
                .bridge
                .send(Command::Deploy(Box::new(self.deploy_request()))),
            Action::PickSshKey => self.pick_ssh_key(),
            Action::DetectServers => self.bridge.send(Command::DetectServers),
            Action::InstallStack => self.bridge.send(Command::InstallStack),
            Action::UseDetectedServer(index) => {
                if self.apply_detected_server(index) {
                    self.inspect_server();
                }
            }
            Action::ApplyDetectedServer(index) => {
                self.apply_detected_server(index);
            }
            Action::InspectServer => self.inspect_server(),
            Action::ListServerFiles => {
                let dir = self.view.server_browse_dir.trim().to_string();
                self.bridge.send(Command::ListServerFiles(dir));
            }
            Action::CompareServer => {
                let dir = self.view.server_browse_dir.trim().to_string();
                self.bridge.send(Command::CompareServer(dir));
            }
            Action::RunSql => self.run_sql(),
            Action::RefreshSqlSchema => self.refresh_sql_schema(),
            Action::ExportSqlCsv => self.export_sql_csv(),
            Action::OpenLogFile(path) => {
                if let Err(error) = platform::open_target(&path.display().to_string()) {
                    self.view
                        .notify(zeexap_core::commands::Notice::error(error.to_string()));
                }
            }
            Action::RequestConfirm(confirm) => self.view.confirm = Some(confirm),
            Action::CancelConfirm => self.view.confirm = None,
            Action::ConfirmAccept => self.accept_confirm(),
            Action::OpenPhpMyAdminProject => {
                if let Err(error) = phpmyadmin::open_project_page() {
                    self.view
                        .notify(zeexap_core::commands::Notice::error(error.to_string()));
                }
            }
        }
    }

    fn apply_detected_server(&mut self, index: usize) -> bool {
        let server = match self.view.deploy_detected.get(index) {
            Some(server) => server.clone(),
            None => return false,
        };

        let profile = &mut self.view.deploy_profile;
        profile.name = server.label.clone();
        profile.host = server.host.clone();
        profile.ssh_port = server.port;
        profile.user = server.user.clone();

        if !server.key_path.is_empty() {
            profile.key_path = server.key_path.clone();
        }

        profile.normalize();

        self.bridge
            .send(Command::SaveDeployProfile(Box::new(profile.clone())));
        true
    }

    fn inspect_server(&mut self) {
        self.view.deploy_auto_inspected = true;
        self.bridge.send(Command::InspectServer(Box::new(
            self.view.deploy_profile.clone(),
        )));
    }

    fn deploy_request(&self) -> zeexap_core::commands::DeployRequest {
        zeexap_core::commands::DeployRequest {
            profile: self.view.deploy_profile.clone(),
            database_password: self.view.deploy_password.clone(),
            simulate: self.view.deploy_simulate,
        }
    }

    fn pick_ssh_key(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title("Selecciona tu llave privada")
            .pick_file();

        if let Some(path) = picked {
            self.view.deploy_profile.key_path = path.display().to_string();
        }
    }

    fn add_connection(&mut self, draft: zeexap_core::connections::Connection) {
        self.bridge.send(Command::AddConnection(Box::new(draft)));
        self.view.connection_draft = zeexap_core::connections::Connection::default();
    }

    fn save_settings(&mut self) {
        self.view.sync_from_settings();
        let settings = Box::new(self.view.settings.clone());
        self.bridge.send(Command::SaveSettings(settings));
    }

    fn pick_stack_root(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title("Selecciona la carpeta raiz de la pila")
            .pick_folder();

        if let Some(path) = picked {
            self.bridge.send(Command::SetStackRoot(Some(path)));
        }
    }

    fn request_exit(&mut self) {
        self.exit_requested = true;
        self.view.confirm = None;
        self.bridge.request_shutdown();
        self.view.notify(zeexap_core::commands::Notice::info(
            "Deteniendo servicios y saliendo",
        ));
    }

    fn accept_confirm(&mut self) {
        let confirm = match self.view.confirm.take() {
            Some(confirm) => confirm,
            None => return,
        };

        match confirm {
            Confirm::RestoreBackup { path, .. } => {
                self.bridge.send(Command::RestoreBackup(path));
            }
            Confirm::DeleteBackup { path, .. } => {
                self.bridge.send(Command::DeleteBackup(path));
            }
            Confirm::InstallPhpMyAdmin => self.bridge.send(Command::InstallPhpMyAdmin),
            Confirm::CloseWithServices => {
                self.allow_close = true;
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    fn handle_close_request(&mut self) {
        let requested = self.ctx.input(|input| input.viewport().close_requested());
        if !requested {
            return;
        }

        if self.allow_close {
            return;
        }

        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::CancelClose);

        if !self.view.snapshot.any_active() {
            self.allow_close = true;
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        if self.view.settings.keep_running_on_close {
            self.view.confirm = Some(Confirm::CloseWithServices);
            return;
        }

        self.request_exit();
    }

    fn clamp_window_size(&mut self) {
        if self.window_clamped {
            return;
        }

        self.window_clamped = true;

        let info = self.ctx.input(|input| input.viewport().clone());
        let monitor = match info.monitor_size {
            Some(size) => size,
            None => return,
        };
        let inner = match info.inner_rect {
            Some(rect) => rect.size(),
            None => return,
        };

        let limit = egui::vec2(monitor.x * 0.94, monitor.y * 0.86);
        if inner.x <= limit.x && inner.y <= limit.y {
            return;
        }

        let target = egui::vec2(inner.x.min(limit.x), inner.y.min(limit.y));
        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::InnerSize(target));
        self.ctx
            .send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(24.0, 24.0)));
    }

    fn tick_timers(&mut self) {
        let now = Instant::now();
        let delta = match self.last_frame {
            Some(last) => (now - last).as_secs_f64(),
            None => 0.0,
        };

        self.last_frame = Some(now);
        self.view.tick_toast(delta);
    }
}

impl eframe::App for ZeexapApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.tick_timers();
        self.clamp_window_size();
        self.handle_close_request();
        self.drain_events();
        self.view.mcp_running = self.agent.is_running();
        self.view.mcp_error = self.agent.error().map(|error| error.to_string());
        self.agent.sync(&self.view);

        let mut actions = Vec::new();
        ui::draw(ui, &mut self.view, &mut actions);

        let run_shortcut = self.view.tab == crate::state::Tab::Sql
            && self
                .ctx
                .input(|input| input.modifiers.command && input.key_pressed(egui::Key::Enter));

        if run_shortcut {
            actions.push(crate::state::Action::RunSql);
        }

        self.apply_agent_requests();
        self.handle_actions(actions);

        self.ctx.request_repaint_after(REPAINT_INTERVAL);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        let fill = match visuals.dark_mode {
            true => theme::DARK_BG,
            false => theme::LIGHT_BG,
        };
        fill.to_normalized_gamma_f32()
    }
}
