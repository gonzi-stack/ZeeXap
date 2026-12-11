use eframe::egui::{self, RichText};
use zeexap_core::service::ServiceId;

use crate::state::{Action, AppView};
use crate::theme;
use crate::ui::widgets;

fn friendly(id: ServiceId) -> &'static str {
    id.label()
}

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Registros").size(18.0).strong());
                widgets::muted(ui, "Salida guardada de cada servicio.");
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Actualizar").clicked() {
                    actions.push(Action::Refresh);
                }
            });
        });
    });

    ui.add_space(12.0);

    for id in ServiceId::SHOWN {
        let status = match view.snapshot.status(id) {
            Some(status) => status,
            None => continue,
        };

        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::status_dot(ui, theme::status_color(&status.state));
                ui.label(RichText::new(friendly(id)).size(16.0).strong());
                widgets::state_pill(ui, &status.state);
            });

            if status.log_tail.is_empty() {
                ui.add_space(6.0);
                widgets::muted(ui, "Todavia no hay lineas registradas.");
                return;
            }

            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .max_height(220.0)
                .auto_shrink([false, true])
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for line in &status.log_tail {
                        ui.label(RichText::new(line).monospace().size(11.5));
                    }
                });
        });

        ui.add_space(12.0);
    }
}
