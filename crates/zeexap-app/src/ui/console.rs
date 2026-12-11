use eframe::egui::{self, Color32, RichText};
use zeexap_core::commands::ConsoleLevel;

use crate::state::{Action, AppView};
use crate::ui::widgets;

const CONSOLE_BG: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0B);
const CONSOLE_TEXT: Color32 = Color32::from_rgb(0xD8, 0xD8, 0xD8);

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        if ui.button("Limpiar").clicked() {
            actions.push(Action::ClearConsole);
        }

        widgets::muted(ui, "salida en vivo de los servicios");
    });

    ui.add_space(6.0);

    let height = (ui.available_height() - 12.0).max(260.0);

    egui::Frame::new()
        .fill(CONSOLE_BG)
        .stroke(egui::Stroke::new(1.0, Color32::from_rgb(0x22, 0x22, 0x22)))
        .corner_radius(6)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(height)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if view.console.is_empty() {
                        ui.label(
                            RichText::new("esperando salida de los servicios...")
                                .monospace()
                                .size(12.5)
                                .color(Color32::from_rgb(0x77, 0x77, 0x77)),
                        );
                        return;
                    }

                    for line in &view.console {
                        ui.label(
                            RichText::new(format!(
                                "{}  {}  {:<9}  {}",
                                line.stamp,
                                line.level.label(),
                                line.source,
                                line.message
                            ))
                            .monospace()
                            .size(12.5)
                            .color(color(line.level)),
                        );
                    }
                });
        });
}

fn color(level: ConsoleLevel) -> Color32 {
    match level {
        ConsoleLevel::Info => CONSOLE_TEXT,
        ConsoleLevel::Success => Color32::from_rgb(0x6D, 0xD5, 0x8C),
        ConsoleLevel::Warning => Color32::from_rgb(0xE8, 0xC0, 0x5A),
        ConsoleLevel::Error => Color32::from_rgb(0xE8, 0x74, 0x74),
    }
}
