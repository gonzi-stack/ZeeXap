use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

use crate::brand::Logo;
use crate::identity::VERSION;
use crate::theme;

const LOGO_SIDE: f32 = 72.0;
const BUTTON_HEIGHT: f32 = 34.0;

pub fn window_options(title: &str, size: [f32; 2], logo: &Logo) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(title)
            .with_inner_size(size)
            .with_min_inner_size(size)
            .with_max_inner_size(size)
            .with_resizable(false)
            .with_icon(logo.icon.clone()),
        centered: true,
        persist_window: false,
        ..Default::default()
    }
}

pub fn header(ui: &mut egui::Ui, texture: &egui::TextureHandle, role: &str) {
    ui.horizontal(|ui| {
        let size = Vec2::splat(LOGO_SIDE);
        ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(
            texture.id(),
            size,
        )));
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.add_space(6.0);
            ui.label(
                RichText::new("zeexap")
                    .size(30.0)
                    .strong()
                    .color(theme::TEXT),
            );
            ui.label(
                RichText::new(format!("{role} {VERSION}"))
                    .size(13.0)
                    .color(theme::MUTED),
            );
        });
    });
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(16, 14))
}

pub fn primary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let button = egui::Button::new(RichText::new(text).color(Color32::WHITE))
        .fill(theme::NAVY)
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(120.0, BUTTON_HEIGHT));

    ui.add(button)
}

pub fn secondary(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let button = egui::Button::new(RichText::new(text).color(theme::TEXT))
        .fill(theme::CARD)
        .stroke(Stroke::new(1.0, theme::BORDER))
        .corner_radius(CornerRadius::same(8))
        .min_size(Vec2::new(110.0, BUTTON_HEIGHT));

    ui.add(button)
}

pub fn label_muted(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(12.0).color(theme::MUTED));
}

pub fn texture(ctx: &egui::Context, logo: &Logo) -> egui::TextureHandle {
    ctx.load_texture(
        "zeexap-logo",
        logo.image.clone(),
        egui::TextureOptions::LINEAR,
    )
}
