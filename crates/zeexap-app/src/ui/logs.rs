use eframe::egui::{self, RichText};
use zeexap_core::service::ServiceId;

use crate::state::{Action, AppView};
use crate::ui::widgets;

const VISIBLE_LINES: usize = 25;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        if ui.button("Actualizar").clicked() {
            actions.push(Action::Refresh);
        }

        widgets::muted(ui, "se guardan como archivos .txt en la carpeta de datos");
    });

    ui.add_space(8.0);

    for id in ServiceId::SHOWN {
        let status = match view.snapshot.status(id) {
            Some(status) => status,
            None => continue,
        };

        widgets::card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(id.label()).size(17.0).strong());

                if let Some(path) = status.log_file.as_ref() {
                    widgets::muted(ui, path);
                }
            });

            ui.add_space(6.0);

            if status.log_tail.is_empty() {
                widgets::muted(ui, "Sin actividad registrada todavia.");
            } else {
                let recent: Vec<&String> =
                    status.log_tail.iter().rev().take(VISIBLE_LINES).collect();

                for line in recent {
                    ui.label(RichText::new(line).monospace().size(11.5));
                }

                if status.log_tail.len() > VISIBLE_LINES {
                    ui.add_space(4.0);
                    widgets::muted(
                        ui,
                        &format!(
                            "y {} lineas mas en el archivo completo",
                            status.log_tail.len() - VISIBLE_LINES
                        ),
                    );
                }
            }

            ui.add_space(6.0);
            let file = status.log_file.clone();
            let enabled = file
                .as_ref()
                .map(|path| std::path::Path::new(path).is_file())
                .unwrap_or(false);
            ui.add_enabled_ui(enabled, |ui| {
                if ui.button("Ver log completo").clicked() {
                    if let Some(path) = file {
                        actions.push(Action::OpenLogFile(std::path::PathBuf::from(path)));
                    }
                }
            });
        });

        ui.add_space(10.0);
    }
}
