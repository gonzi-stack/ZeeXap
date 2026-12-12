use eframe::egui::{self, RichText};

use zeexap_core::repair::RepairStatus;

use crate::state::{Action, AppView};
use crate::theme;
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.label(
            RichText::new("Diagnostico y reparacion")
                .size(17.0)
                .strong(),
        );
        widgets::muted(
            ui,
            "Verifica binarios, configuraciones, carpetas, puertos, tablas MyISAM/Aria y corrupcion en los registros.",
        );
        ui.add_space(10.0);

        ui.horizontal(|ui| {
            if widgets::accent_button(ui, "Analizar y reparar").clicked() {
                actions.push(Action::RunRepair);
            }

            if ui.button("Actualizar").clicked() {
                actions.push(Action::Refresh);
            }
        });

        ui.add_space(6.0);
        widgets::notice_box(
            ui,
            "El analisis crea un respaldo de seguridad antes de tocar los datos y nunca borra bases de datos.",
            theme::ACCENT,
        );
    });

    ui.add_space(12.0);
    results_card(ui, view);
}

fn results_card(ui: &mut egui::Ui, view: &AppView) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Resultado").size(17.0).strong());

        let report = match view.repair.as_ref() {
            Some(report) => report,
            None => {
                ui.add_space(6.0);
                widgets::muted(ui, "Sin analisis ejecutado en esta sesion.");
                return;
            }
        };

        widgets::muted(ui, &report.summary());
        ui.add_space(8.0);

        egui::ScrollArea::vertical()
            .max_height(420.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for step in &report.steps {
                    egui::Frame::new()
                        .fill(ui.visuals().faint_bg_color)
                        .corner_radius(8)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                widgets::status_dot(ui, color_for(step.status));
                                ui.label(RichText::new(&step.title).size(13.0).strong());
                                widgets::pill(ui, step.status.label(), color_for(step.status));
                            });
                            ui.label(RichText::new(&step.detail).size(12.0).color(theme::MUTED));
                        });
                    ui.add_space(6.0);
                }
            });
    });
}

fn color_for(status: RepairStatus) -> egui::Color32 {
    match status {
        RepairStatus::Ok => theme::OK,
        RepairStatus::Fixed => theme::ACCENT,
        RepairStatus::Warning => theme::WARN,
        RepairStatus::Failed => theme::DANGER,
    }
}
