use std::collections::BTreeMap;

use eframe::egui::{self, Color32, CornerRadius, FontId, Stroke, TextStyle, Vec2};

pub const BG: Color32 = Color32::from_rgb(0xF4, 0xF7, 0xFB);
pub const CARD: Color32 = Color32::WHITE;
pub const BORDER: Color32 = Color32::from_rgb(0xDC, 0xE3, 0xED);
pub const TEXT: Color32 = Color32::from_rgb(0x02, 0x0B, 0x22);
pub const MUTED: Color32 = Color32::from_rgb(0x6B, 0x76, 0x8C);
pub const NAVY: Color32 = Color32::from_rgb(0x0B, 0x1B, 0x3A);
pub const CYAN: Color32 = Color32::from_rgb(0x00, 0xDD, 0xFC);
pub const DANGER: Color32 = Color32::from_rgb(0xC0, 0x3A, 0x3A);
pub const OK: Color32 = Color32::from_rgb(0x1C, 0x96, 0x6A);
pub const SOFT: Color32 = Color32::from_rgb(0xE7, 0xEF, 0xFA);

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Light);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(8.0, 8.0);
        style.spacing.button_padding = Vec2::new(16.0, 9.0);
        style.visuals.override_text_color = Some(TEXT);
        style.visuals.panel_fill = BG;
        style.visuals.window_fill = CARD;
        style.visuals.faint_bg_color = Color32::from_rgb(0xEE, 0xF2, 0xF8);
        style.visuals.extreme_bg_color = CARD;
        style.visuals.selection.bg_fill = NAVY;
        style.visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        style.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);
        style.visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
        style.visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
        style.visuals.widgets.active.corner_radius = CornerRadius::same(8);
        style.visuals.widgets.inactive.bg_fill = CARD;
        style.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER);
        style.visuals.widgets.hovered.bg_fill = SOFT;
        style.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, NAVY);
        style.visuals.widgets.active.bg_fill = SOFT;
        style.visuals.widgets.active.bg_stroke = Stroke::new(1.0, NAVY);
        style.text_styles = text_styles();
    });
}

fn text_styles() -> BTreeMap<TextStyle, FontId> {
    [
        (TextStyle::Heading, FontId::proportional(26.0)),
        (TextStyle::Body, FontId::proportional(14.0)),
        (TextStyle::Button, FontId::proportional(14.0)),
        (TextStyle::Small, FontId::proportional(12.0)),
        (TextStyle::Monospace, FontId::monospace(13.0)),
    ]
    .into()
}
