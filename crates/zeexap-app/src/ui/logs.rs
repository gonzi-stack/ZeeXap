use eframe::egui::{self, RichText};

use zeexap_core::service::ServiceId;

use crate::state::{Action, AppView};
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Registros de servicios").size(17.0).strong());
                widgets::muted(
                    ui,
                    "Salida de los procesos y errores recientes generados por zeexap.",
                );
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Actualizar").clicked() {
                    actions.push(Action::Refresh);
                }
            });
        });
    });

    ui.add_space(12.0);

    for id in ServiceId::ALL {
        let status = match view.snapshot.status(id) {
            Some(status) => status,
            None => continue,
        };

        widgets::card(ui, |ui| {
            ui.horizontal(|ui| {
                widgets::status_dot(ui, crate::theme::status_color(&status.state));
                ui.label(RichText::new(id.label()).size(15.0).strong());
                widgets::state_pill(ui, &status.state);
            });

            if status.log_tail.is_empty() {
                ui.add_space(6.0);
                widgets::muted(ui, "Sin lineas registradas.");
                return;
            }

            ui.add_space(6.0);
            egui::ScrollArea::vertical()
                .max_height(200.0)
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
