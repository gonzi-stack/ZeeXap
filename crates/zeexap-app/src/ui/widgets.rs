use eframe::egui::{self, Color32, Response, RichText, Sense, Vec2};
use zeexap_core::service::{ServiceState, ServiceStatus};

use crate::theme;

pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    theme::card_frame(ui).show(ui, add)
}

pub fn status_dot(ui: &mut egui::Ui, color: Color32) -> Response {
    let size = Vec2::splat(12.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter().circle_filled(rect.center(), rect.height() * 0.32, color);
    response
}

pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    let label = RichText::new(text).color(Color32::WHITE).size(12.0).strong();
    ui.horizontal(|ui| {
        egui::Frame::new()
            .fill(color)
            .corner_radius(10)
            .inner_margin(egui::Margin::symmetric(8, 3))
            .show(ui, |ui| {
                ui.label(label);
            });
    });
}

pub fn state_pill(ui: &mut egui::Ui, state: &ServiceState) {
    pill(ui, &state.label(), theme::status_color(state));
}

pub fn muted(ui: &mut egui::Ui, text: &str) -> Response {
    ui.label(RichText::new(text).color(theme::MUTED).size(12.0))
}

pub fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(theme::MUTED).size(12.0));
}

pub fn key_value(ui: &mut egui::Ui, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).color(theme::MUTED).size(12.0));
        ui.label(RichText::new(value).size(12.0));
    });
}

pub fn port_line(ui: &mut egui::Ui, status: &ServiceStatus) {
    if status.embedded {
        key_value(ui, "Conexion", "se ejecuta dentro de Apache");
        return;
    }

    let text = match status.port_changed() {
        true => format!(
            "puerto {} (preferido {} ocupado)",
            status.port, status.preferred_port
        ),
        false => format!("puerto {}", status.port),
    };

    key_value(ui, "Conexion", &text);
}

pub fn uptime_label(seconds: u64) -> String {
    if seconds < 60 {
        return format!("{seconds}s");
    }

    let minutes = seconds / 60;
    if minutes < 60 {
        return format!("{minutes}m");
    }

    let hours = minutes / 60;
    let rest = minutes % 60;
    format!("{hours}h {rest}m")
}

pub fn danger_button(ui: &mut egui::Ui, text: &str) -> Response {
    let button = egui::Button::new(RichText::new(text).color(Color32::WHITE))
        .fill(theme::DANGER);
    ui.add_sized([180.0, 32.0], button)
}

pub fn accent_button(ui: &mut egui::Ui, text: &str) -> Response {
    let button = egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
        .fill(theme::ACCENT);
    ui.add_sized([180.0, 32.0], button)
}

pub fn notice_box(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.16))
        .stroke(egui::Stroke::new(1.0, color))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.5).color(color));
        });
}
