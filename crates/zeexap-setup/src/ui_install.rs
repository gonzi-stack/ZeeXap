use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui::{self, RichText};

use crate::brand::{self, Logo};
use crate::install::{self, Options, Progress};
use crate::theme;
use crate::ui as shared;

const WINDOW_SIZE: [f32; 2] = [560.0, 368.0];
const POLL_INTERVAL: Duration = Duration::from_millis(120);
const ROLE: &str = "Instalador";

#[derive(Clone)]
enum Stage {
    Configure,
    Running,
    Done,
    Failed(String),
}

pub fn run() -> i32 {
    let logo = brand::load();
    let options = Options::defaults();
    let native = shared::window_options("Instalacion de zeexap", WINDOW_SIZE, &logo);
    let creator = Box::new(move |context: &eframe::CreationContext<'_>| {
        Ok(Box::new(InstallApp::new(context, options, logo)) as Box<dyn eframe::App>)
    });

    match eframe::run_native("zeexap-setup", native, creator) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

struct InstallApp {
    options: Options,
    dir_text: String,
    stage: Stage,
    logo: Logo,
    texture: Option<egui::TextureHandle>,
    receiver: Option<Receiver<Progress>>,
    progress: f32,
    status: String,
}

impl eframe::App for InstallApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();

        self.poll(&context);
        let texture = self.texture(&context);

        let panel = egui::Frame::new()
            .fill(theme::BG)
            .inner_margin(egui::Margin::symmetric(22, 18));

        panel.show(ui, |ui| {
            shared::header(ui, &texture, ROLE);
            ui.add_space(14.0);
            self.body(ui);
            ui.add_space(12.0);
            self.footer(ui, &context);
        });
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        theme::BG.to_normalized_gamma_f32()
    }
}

impl InstallApp {
    fn new(context: &eframe::CreationContext<'_>, options: Options, logo: Logo) -> Self {
        theme::apply(&context.egui_ctx);

        Self {
            dir_text: options.dir.display().to_string(),
            options,
            stage: Stage::Configure,
            logo,
            texture: None,
            receiver: None,
            progress: 0.0,
            status: String::from("Listo para instalar"),
        }
    }

    fn texture(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        let ready = self.texture.clone();

        if let Some(texture) = ready {
            return texture;
        }

        let texture = shared::texture(ctx, &self.logo);
        self.texture = Some(texture.clone());

        texture
    }

    fn body(&mut self, ui: &mut egui::Ui) {
        let stage = self.stage.clone();

        match stage {
            Stage::Configure => self.configure(ui),
            Stage::Running => running_panel(ui, self.progress, &self.status),
            Stage::Done => done_panel(ui),
            Stage::Failed(error) => failed_panel(ui, &error),
        }
    }

    fn configure(&mut self, ui: &mut egui::Ui) {
        shared::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Carpeta de instalacion").strong());

            ui.horizontal(|ui| {
                let width = ui.available_width() - 122.0;
                let edit = egui::TextEdit::singleline(&mut self.dir_text).desired_width(width);
                ui.add(edit);

                if shared::secondary(ui, "Examinar").clicked() {
                    self.pick_folder();
                }
            });

            ui.add_space(6.0);
            ui.checkbox(
                &mut self.options.desktop_shortcut,
                "Crear acceso directo en el escritorio",
            );
            ui.checkbox(&mut self.options.launch_after, "Abrir zeexap al finalizar");
            ui.add_space(8.0);
            shared::label_muted(
                ui,
                "zeexap queda registrado en Agregar o quitar programas de Windows.",
            );
        });
    }

    fn footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let stage = self.stage.clone();
            self.buttons(ui, ctx, &stage);
        });
    }

    fn buttons(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, stage: &Stage) {
        match stage {
            Stage::Configure => {
                let install_clicked = shared::primary(ui, "Instalar").clicked();
                let cancel_clicked = shared::secondary(ui, "Cancelar").clicked();

                if install_clicked {
                    self.start();
                }

                if cancel_clicked {
                    close(ctx);
                }
            }
            Stage::Running => {
                ui.add_enabled(false, egui::Button::new("Instalando..."));
                shared::label_muted(ui, "Espera un momento");
            }
            Stage::Done => {
                let launch_clicked =
                    self.options.launch_after && shared::primary(ui, "Abrir zeexap").clicked();
                let close_clicked = shared::secondary(ui, "Cerrar").clicked();

                if launch_clicked {
                    install::launch(&self.options.dir);
                    close(ctx);
                    return;
                }

                if close_clicked {
                    close(ctx);
                }
            }
            Stage::Failed(_) => {
                let retry_clicked = shared::primary(ui, "Reintentar").clicked();
                let close_clicked = shared::secondary(ui, "Cerrar").clicked();

                if retry_clicked {
                    self.start();
                }

                if close_clicked {
                    close(ctx);
                }
            }
        }
    }

    fn pick_folder(&mut self) {
        let selected = rfd::FileDialog::new()
            .set_title("Elegi la carpeta de instalacion")
            .set_directory(&self.options.dir)
            .pick_folder();
        let folder = match selected {
            Some(folder) => folder,
            None => return,
        };

        self.dir_text = folder.display().to_string();
    }

    fn start(&mut self) {
        let dir = self.dir_text.trim().to_owned();

        if dir.is_empty() {
            self.stage = Stage::Failed(String::from("Elegi una carpeta de instalacion"));
            return;
        }

        self.options.dir = PathBuf::from(dir);
        self.progress = 0.0;
        self.status = String::from("Preparando la instalacion");
        self.stage = Stage::Running;
        self.receiver = Some(install::install_thread(self.options.clone()));
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let receiver = match self.receiver.take() {
            Some(receiver) => receiver,
            None => return,
        };

        while let Ok(progress) = receiver.try_recv() {
            self.apply(progress);
        }

        if !matches!(self.stage, Stage::Running) {
            return;
        }

        self.receiver = Some(receiver);
        ctx.request_repaint_after(POLL_INTERVAL);
    }

    fn apply(&mut self, progress: Progress) {
        match progress {
            Progress::Step(fraction, text) => {
                self.progress = fraction;
                self.status = text;
            }
            Progress::Done => {
                self.progress = 1.0;
                self.stage = Stage::Done;
            }
            Progress::Failed(error) => {
                self.stage = Stage::Failed(error);
            }
        }
    }
}

fn running_panel(ui: &mut egui::Ui, progress: f32, status: &str) {
    shared::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("Instalando zeexap").strong());
        ui.add_space(10.0);

        let bar = egui::ProgressBar::new(progress)
            .desired_width(ui.available_width())
            .desired_height(10.0)
            .fill(theme::CYAN)
            .corner_radius(egui::CornerRadius::same(5));
        ui.add(bar);

        ui.add_space(8.0);
        ui.label(RichText::new(status).size(13.0).color(theme::MUTED));
    });
}

fn done_panel(ui: &mut egui::Ui) {
    shared::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("Instalacion completa")
                .size(18.0)
                .strong()
                .color(theme::OK),
        );
        ui.add_space(6.0);
        ui.label("zeexap ya se puede abrir desde el menu Inicio o desde el escritorio.");
    });
}

fn failed_panel(ui: &mut egui::Ui, error: &str) {
    shared::card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("No se pudo instalar")
                .size(18.0)
                .strong()
                .color(theme::DANGER),
        );
        ui.add_space(6.0);
        ui.label(error);
        ui.add_space(6.0);
        shared::label_muted(ui, "Revisa los permisos de la carpeta y volve a intentar.");
    });
}

fn close(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}
