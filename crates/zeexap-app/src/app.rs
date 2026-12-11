use std::time::{Duration, Instant};

use eframe::egui;
use zeexap_core::commands::{Command, Event};
use zeexap_core::layout::AppPaths;
use zeexap_core::logging::AppLog;
use zeexap_core::phpmyadmin;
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
            Action::StartAll => self.bridge.send(Command::StartAll),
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
            Confirm::StopAll => self.bridge.send(Command::StopAll),
            Confirm::CloseWithServices => {
                self.allow_close = true;
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            Confirm::ExitAll => self.request_exit(),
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
