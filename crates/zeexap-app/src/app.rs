use std::time::{Duration, Instant};

use eframe::egui;
use zeexap_core::commands::{Command, Event};
use zeexap_core::layout::AppPaths;
use zeexap_core::logging::AppLog;
use zeexap_core::phpmyadmin;
use zeexap_core::platform;
use zeexap_core::settings::Settings;

use crate::bridge::Bridge;
use crate::state::{Action, AppView, Confirm};
use crate::theme;
use crate::ui;

const REPAINT_INTERVAL: Duration = Duration::from_millis(500);

pub struct ZeexapApp {
    view: AppView,
    bridge: Bridge,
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
        let bridge = Bridge::spawn(paths, settings.clone(), log.clone(), cc.egui_ctx.clone());
        let mut view = AppView::new(settings);
        view.tab = crate::startup_tab();

        if let Some(error) = bridge.start_error() {
            log.error(error);
            view.notify(zeexap_core::commands::Notice::error(error.to_string()));
        }

        Self {
            view,
            bridge,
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
            Event::Connections(connections) => self.view.connections = connections,
            Event::DeployProfile(profile) => self.view.deploy_profile = *profile,
            Event::Busy(busy) => self.view.busy = busy,
            Event::Finished => {
                if self.exit_requested {
                    self.allow_close = true;
                    self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
        }
    }

    fn apply_settings_event(&mut self, settings: Settings) {
        if settings.theme != self.view.settings.theme {
            theme::apply(&self.ctx, settings.theme);
        }

        if !self.view.settings_dirty {
            self.view.draft = settings.clone();
        }

        self.view.settings = settings;
    }

    fn handle_actions(&mut self, actions: Vec<Action>) {
        for action in actions {
            self.handle_action(action);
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
            Action::TestDeploy => self.bridge.send(Command::TestDeploy(Box::new(self.deploy_request()))),
            Action::RunDeploy => self.bridge.send(Command::Deploy(Box::new(self.deploy_request()))),
            Action::PickSshKey => self.pick_ssh_key(),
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
                    self.view.notify(zeexap_core::commands::Notice::error(error.to_string()));
                }
            }
        }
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
        self.view.notify(zeexap_core::commands::Notice::info("Deteniendo servicios y saliendo"));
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

        self.ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);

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
            .send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(
                24.0, 24.0,
            )));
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

        let mut actions = Vec::new();
        ui::draw(ui, &mut self.view, &mut actions);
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
