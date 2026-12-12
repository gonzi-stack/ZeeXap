use eframe::egui::{self, Color32, CornerRadius, Stroke, ThemePreference, Vec2};
use zeexap_core::commands::NoticeLevel;
use zeexap_core::service::ServiceState;
use zeexap_core::settings::ThemeChoice;

pub const ACCENT: Color32 = Color32::from_rgb(0x3B, 0x82, 0xF6);
pub const OK: Color32 = Color32::from_rgb(0x33, 0xA8, 0x6E);
pub const WARN: Color32 = Color32::from_rgb(0xD9, 0x9A, 0x2B);
pub const DANGER: Color32 = Color32::from_rgb(0xD4, 0x54, 0x54);
pub const MUTED: Color32 = Color32::from_rgb(0x8B, 0x94, 0xA6);
pub const DARK_BG: Color32 = Color32::from_rgb(0x11, 0x14, 0x1A);
pub const DARK_CARD: Color32 = Color32::from_rgb(0x1A, 0x1F, 0x28);
pub const DARK_BORDER: Color32 = Color32::from_rgb(0x2A, 0x31, 0x3D);
pub const LIGHT_BG: Color32 = Color32::from_rgb(0xF6, 0xF7, 0xFA);
pub const LIGHT_CARD: Color32 = Color32::from_rgb(0xFF, 0xFF, 0xFF);
pub const LIGHT_BORDER: Color32 = Color32::from_rgb(0xDD, 0xE2, 0xEB);

pub fn apply(ctx: &egui::Context, choice: ThemeChoice) {
    let preference = match choice {
        ThemeChoice::System => ThemePreference::System,
        ThemeChoice::Dark => ThemePreference::Dark,
        ThemeChoice::Light => ThemePreference::Light,
    };

    ctx.set_theme(preference);
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = Vec2::new(10.0, 8.0);
        style.spacing.button_padding = Vec2::new(12.0, 7.0);
        style.visuals.window_corner_radius = CornerRadius::same(10);
        style.visuals.menu_corner_radius = CornerRadius::same(10);
        style.visuals.widgets.inactive.corner_radius = CornerRadius::same(6);
        style.visuals.widgets.hovered.corner_radius = CornerRadius::same(6);
        style.visuals.widgets.active.corner_radius = CornerRadius::same(6);
        style.visuals.selection.bg_fill = ACCENT;
        style.visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        style.visuals.hyperlink_color = ACCENT;
        style.visuals.interact_cursor = Some(egui::CursorIcon::PointingHand);

        let dark = style.visuals.dark_mode;
        if dark {
            style.visuals.panel_fill = DARK_BG;
            style.visuals.window_fill = DARK_CARD;
            style.visuals.faint_bg_color = Color32::from_rgb(0x16, 0x1A, 0x22);
            style.visuals.extreme_bg_color = Color32::from_rgb(0x0D, 0x10, 0x15);
            return;
        }

        style.visuals.panel_fill = LIGHT_BG;
        style.visuals.window_fill = LIGHT_CARD;
        style.visuals.faint_bg_color = Color32::from_rgb(0xEE, 0xF1, 0xF6);
        style.visuals.extreme_bg_color = Color32::WHITE;
    });
}

pub fn card_colors(ui: &egui::Ui) -> (Color32, Color32) {
    let dark = ui.visuals().dark_mode;
    let fill = match dark {
        true => DARK_CARD,
        false => LIGHT_CARD,
    };
    let border = match dark {
        true => DARK_BORDER,
        false => LIGHT_BORDER,
    };

    (fill, border)
}

pub fn card_frame(ui: &egui::Ui) -> egui::Frame {
    let (fill, border) = card_colors(ui);

    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(14, 12))
}

pub fn status_color(state: &ServiceState) -> Color32 {
    match state {
        ServiceState::Running => OK,
        ServiceState::Starting | ServiceState::Stopping => WARN,
        ServiceState::Stopped => MUTED,
        ServiceState::Failed(_) => DANGER,
    }
}

pub fn notice_color(level: NoticeLevel) -> Color32 {
    match level {
        NoticeLevel::Info => ACCENT,
        NoticeLevel::Error => DANGER,
        NoticeLevel::Success => OK,
    }
}
