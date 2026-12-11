use eframe::egui::{self, Color32, Response, RichText, Sense, Vec2};
use zeexap_core::service::ServiceState;

use crate::theme;

const CARD_HORIZONTAL_MARGIN: f32 = 16.0;

pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    let inner_width = (ui.available_width() - CARD_HORIZONTAL_MARGIN).max(180.0);

    theme::card_frame(ui).show(ui, |ui| {
        ui.set_width(inner_width);
        add(ui)
    })
}

pub fn status_dot(ui: &mut egui::Ui, color: Color32) -> Response {
    let size = Vec2::splat(14.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), rect.height() * 0.32, color);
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
    pill(ui, &friendly_state(state), theme::status_color(state));
}

fn friendly_state(state: &ServiceState) -> String {
    match state {
        ServiceState::Running => String::from("Funcionando"),
        ServiceState::Starting => String::from("Arrancando"),
        ServiceState::Stopping => String::from("Deteniendo"),
        ServiceState::Stopped => String::from("Detenido"),
        ServiceState::Failed(_) => String::from("Con problemas"),
    }
}

pub fn muted(ui: &mut egui::Ui, text: &str) -> Response {
    ui.label(RichText::new(text).color(theme::MUTED).size(12.5))
}

pub fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).color(theme::MUTED).size(12.0));
}

pub fn key_value(ui: &mut egui::Ui, key: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(key).color(theme::MUTED).size(12.5));
        ui.label(RichText::new(value).size(12.5));
    });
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

pub fn primary_button(ui: &mut egui::Ui, text: &str) -> Response {
    let button = egui::Button::new(
        RichText::new(text)
            .size(15.0)
            .color(Color32::WHITE)
            .strong(),
    )
    .fill(theme::ACCENT)
    .min_size(Vec2::new(120.0, 36.0));

    ui.add(button)
}

pub fn secondary_button(ui: &mut egui::Ui, text: &str) -> Response {
    ui.add_sized([116.0, 36.0], egui::Button::new(RichText::new(text).size(14.0)))
}

pub fn accent_button(ui: &mut egui::Ui, text: &str) -> Response {
    let button = egui::Button::new(
        RichText::new(text)
            .size(14.0)
            .color(Color32::WHITE)
            .strong(),
    )
    .fill(theme::ACCENT)
    .min_size(Vec2::new(150.0, 34.0));

    ui.add(button)
}
