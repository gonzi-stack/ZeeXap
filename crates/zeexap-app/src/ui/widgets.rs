use eframe::egui::{self, Color32, Response, RichText, Sense, Vec2};
use zeexap_core::service::ServiceState;

use crate::theme;

pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> egui::InnerResponse<R> {
    theme::card_frame(ui).show(ui, |ui| {
        let width = ui.available_width().max(200.0);
        ui.set_min_width(width);
        ui.set_max_width(width);
        add(ui)
    })
}

pub fn card_sized<R>(ui: &mut egui::Ui, height: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let width = ui.available_width().max(240.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let (fill, border) = theme::card_colors(ui);

    ui.painter().rect(
        rect,
        egui::CornerRadius::same(10),
        fill,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Inside,
    );

    let inner = rect.shrink2(Vec2::new(16.0, 12.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(inner);
    add(&mut child)
}

pub fn service_card<R>(
    ui: &mut egui::Ui,
    state: &ServiceState,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let (fill, border) = theme::card_colors(ui);
    let shape = egui::Frame::new()
        .fill(fill)
        .stroke(egui::Stroke::new(1.0, border))
        .corner_radius(egui::CornerRadius {
            nw: 5,
            sw: 5,
            ne: 10,
            se: 10,
        })
        .inner_margin(egui::Margin::symmetric(18, 12));

    let response = shape.show(ui, |ui| {
        let width = ui.available_width().max(200.0);
        ui.set_min_width(width);
        ui.set_max_width(width);
        add(ui)
    });

    paint_state_stripe(ui, response.response.rect, state);
    response
}

fn paint_state_stripe(ui: &mut egui::Ui, rect: egui::Rect, state: &ServiceState) {
    let color = match state {
        ServiceState::Running => Color32::from_rgb(0x2E, 0xC4, 0x6B),
        ServiceState::Starting | ServiceState::Stopping => Color32::from_rgb(0xE8, 0xC0, 0x5A),
        ServiceState::Stopped => Color32::from_rgb(0xC0, 0x3A, 0x3A),
        ServiceState::Failed(_) => Color32::from_rgb(0x8A, 0x2A, 0x2A),
    };

    let stripe = egui::Rect::from_min_max(
        egui::pos2(rect.left() + 1.0, rect.top() + 1.0),
        egui::pos2(rect.left() + 6.0, rect.bottom() - 1.0),
    );

    ui.painter().rect_filled(
        stripe,
        egui::CornerRadius {
            nw: 5,
            sw: 5,
            ne: 0,
            se: 0,
        },
        color,
    );
}

pub fn status_dot(ui: &mut egui::Ui, color: Color32) -> Response {
    let size = Vec2::splat(14.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .circle_filled(rect.center(), rect.height() * 0.32, color);
    response
}

pub fn pill(ui: &mut egui::Ui, text: &str, color: Color32) {
    let label = RichText::new(text)
        .color(Color32::WHITE)
        .size(12.0)
        .strong();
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
    filled_button(ui, text, theme::ACCENT)
}

pub fn danger_button(ui: &mut egui::Ui, text: &str) -> Response {
    filled_button(ui, text, theme::DANGER)
}

fn filled_button(ui: &mut egui::Ui, text: &str, fill: Color32) -> Response {
    let button = egui::Button::new(
        RichText::new(text)
            .size(15.0)
            .color(Color32::WHITE)
            .strong(),
    )
    .fill(fill)
    .corner_radius(5)
    .min_size(Vec2::new(120.0, 36.0));

    ui.add(button)
}

pub fn secondary_button(ui: &mut egui::Ui, text: &str) -> Response {
    ui.add_sized(
        [116.0, 36.0],
        egui::Button::new(RichText::new(text).size(14.0)).corner_radius(5),
    )
}

pub fn accent_button(ui: &mut egui::Ui, text: &str) -> Response {
    let button = egui::Button::new(
        RichText::new(text)
            .size(14.0)
            .color(Color32::WHITE)
            .strong(),
    )
    .fill(theme::ACCENT)
    .corner_radius(5)
    .min_size(Vec2::new(150.0, 34.0));

    ui.add(button)
}
