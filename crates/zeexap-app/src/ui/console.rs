use eframe::egui::{self, Color32, RichText};
use zeexap_core::commands::ConsoleLevel;

use crate::state::{Action, AppView};
use crate::theme;
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Consola de zeexap").size(18.0).strong());
                widgets::muted(ui, "Cada accion queda registrada aqui con su nivel.");
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Limpiar").clicked() {
                    actions.push(Action::ClearConsole);
                }

                if ui.button("Actualizar").clicked() {
                    actions.push(Action::Refresh);
                }
            });
        });

        ui.add_space(8.0);
        legend(ui);
        ui.add_space(8.0);
        lines(ui, view);
    });
}

fn legend(ui: &mut egui::Ui) {
    ui.horizontal_wrapped(|ui| {
        for level in [
            ConsoleLevel::Info,
            ConsoleLevel::Success,
            ConsoleLevel::Warning,
            ConsoleLevel::Error,
        ] {
            widgets::pill(ui, level.label(), color(level));
        }
    });
}

fn lines(ui: &mut egui::Ui, view: &AppView) {
    if view.console.is_empty() {
        widgets::notice_box(
            ui,
            "Todavia no hay actividad. Inicia un servicio o abre phpMyAdmin para ver mensajes.",
            theme::ACCENT,
        );
        return;
    }

    egui::ScrollArea::vertical()
        .max_height(520.0)
        .auto_shrink([false, true])
        .stick_to_bottom(true)
        .show(ui, |ui| {
            for line in &view.console {
                egui::Frame::new()
                    .fill(ui.visuals().faint_bg_color)
                    .corner_radius(6)
                    .inner_margin(egui::Margin::symmetric(8, 5))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(&line.stamp)
                                    .monospace()
                                    .size(11.5)
                                    .color(theme::MUTED),
                            );
                            widgets::pill(ui, line.level.label(), color(line.level));
                            ui.label(RichText::new(&line.message).size(13.0));
                        });
                    });
                ui.add_space(4.0);
            }
        });
}

fn color(level: ConsoleLevel) -> Color32 {
    match level {
        ConsoleLevel::Info => theme::ACCENT,
        ConsoleLevel::Success => theme::OK,
        ConsoleLevel::Warning => theme::WARN,
        ConsoleLevel::Error => theme::DANGER,
    }
}
