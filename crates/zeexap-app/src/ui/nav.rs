use eframe::egui::{self, RichText};

use crate::state::{Action, AppView, Tab};
use crate::theme;
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    egui::Panel::left("zeexap-nav")
        .resizable(false)
        .exact_size(216.0)
        .show(ui, |ui| {
            ui.add_space(10.0);
            brand(ui);
            ui.add_space(12.0);
            items(ui, view, actions);
            ui.add_space(16.0);
            phpmyadmin(ui, view, actions);
        });
}

fn brand(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        widgets::status_dot(ui, theme::ACCENT);
        ui.label(RichText::new("zeexap").size(22.0).strong());
    });
}

fn items(ui: &mut egui::Ui, view: &AppView, actions: &mut Vec<Action>) {
    for tab in Tab::NAV {
        let selected = view.tab == tab;
        let fill = match selected {
            true => theme::ACCENT.gamma_multiply(0.30),
            false => egui::Color32::TRANSPARENT,
        };

        let button = egui::Button::new(RichText::new(tab.label()).size(15.0))
            .min_size(egui::vec2(184.0, 34.0))
            .fill(fill);

        if ui.add(button).clicked() {
            actions.push(Action::SwitchTab(tab));
        }
    }
}

fn phpmyadmin(ui: &mut egui::Ui, view: &AppView, actions: &mut Vec<Action>) {
    widgets::field_label(ui, "Base de datos");

    let label = RichText::new("Abrir phpMyAdmin")
        .size(14.0)
        .color(egui::Color32::WHITE)
        .strong();
    let enabled = view.snapshot.phpmyadmin_available;
    let fill = match enabled {
        true => theme::ACCENT,
        false => theme::ACCENT.gamma_multiply(0.35),
    };

    let button = egui::Button::new(label)
        .fill(fill)
        .min_size(egui::vec2(184.0, 36.0));

    if ui.add_enabled(enabled, button).clicked() {
        actions.push(Action::OpenPhpMyAdmin);
    }

    if !view.snapshot.phpmyadmin_installed && ui.button("Instalar phpMyAdmin").clicked() {
        actions.push(Action::RequestConfirm(crate::state::Confirm::InstallPhpMyAdmin));
    }

    let hint = match enabled {
        true => "Abre la administracion de MariaDB en el navegador.",
        false => "Necesita Apache y MariaDB en ejecucion.",
    };
    widgets::muted(ui, hint);
}
