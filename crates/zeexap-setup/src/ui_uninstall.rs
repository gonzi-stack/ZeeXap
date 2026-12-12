use std::path::PathBuf;

use eframe::egui::{self, RichText};

use crate::brand::{self, Logo};
use crate::paths;
use crate::theme;
use crate::ui as shared;
use crate::uninstall;

const WINDOW_SIZE: [f32; 2] = [520.0, 316.0];
const ROLE: &str = "Desinstalador";

pub fn run() -> i32 {
    let logo = brand::load();
    let native = shared::window_options("Desinstalacion de zeexap", WINDOW_SIZE, &logo);
    let creator = Box::new(move |context: &eframe::CreationContext<'_>| {
        Ok(Box::new(UninstallApp::new(context, logo)) as Box<dyn eframe::App>)
    });

    match eframe::run_native("zeexap-desinstalar", native, creator) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

struct UninstallApp {
    logo: Logo,
    texture: Option<egui::TextureHandle>,
    dir: PathBuf,
    error: Option<String>,
}

impl eframe::App for UninstallApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let context = ui.ctx().clone();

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

impl UninstallApp {
    fn new(context: &eframe::CreationContext<'_>, logo: Logo) -> Self {
        theme::apply(&context.egui_ctx);

        Self {
            logo,
            texture: None,
            dir: paths::install_dir(),
            error: None,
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
        shared::card_frame().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new("Se va a desinstalar zeexap").strong());
            ui.add_space(4.0);
            ui.label(
                RichText::new(self.dir.display().to_string())
                    .monospace()
                    .size(12.0),
            );
            ui.add_space(8.0);
            shared::label_muted(
                ui,
                "Se borran los archivos, los accesos directos y el registro de Windows.",
            );
            shared::label_muted(ui, "Tus bases de datos y tu configuracion no se tocan.");
        });

        if let Some(error) = &self.error {
            ui.add_space(6.0);
            ui.label(RichText::new(error).size(12.0).color(theme::DANGER));
        }
    }

    fn footer(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let remove_clicked = shared::primary(ui, "Desinstalar").clicked();
            let cancel_clicked = shared::secondary(ui, "Cancelar").clicked();

            if remove_clicked {
                self.remove(ctx);
            }

            if cancel_clicked {
                close(ctx);
            }
        });
    }

    fn remove(&mut self, ctx: &egui::Context) {
        match uninstall::start_detached() {
            Ok(()) => close(ctx),
            Err(error) => self.error = Some(error),
        }
    }
}

fn close(ctx: &egui::Context) {
    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
}
