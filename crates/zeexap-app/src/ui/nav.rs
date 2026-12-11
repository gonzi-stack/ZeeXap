use eframe::egui::{self, RichText};
use zeexap_core::service::ServiceId;

use crate::state::{Action, AppView, Confirm, Tab};
use crate::theme;
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    egui::Panel::left("zeexap-nav")
        .resizable(false)
        .exact_size(218.0)
        .show(ui, |ui| {
            egui::Panel::bottom("zeexap-nav-actions")
                .resizable(false)
                .show(ui, |ui| footer(ui, view, actions));

            egui::Panel::top("zeexap-nav-header")
                .resizable(false)
                .show(ui, |ui| {
                    brand(ui);
                    tabs(ui, view, actions);
                });

            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    phpmyadmin_block(ui, view, actions);
                    services_summary(ui, view);
                });
        });
}

fn brand(ui: &mut egui::Ui) {
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        widgets::status_dot(ui, theme::ACCENT);
        ui.label(RichText::new("zeexap").size(21.0).strong());
    });
    widgets::muted(ui, "Panel de desarrollo local");
    ui.add_space(6.0);
}

fn tabs(ui: &mut egui::Ui, view: &AppView, actions: &mut Vec<Action>) {
    for tab in Tab::ALL {
        let selected = view.tab == tab;
        let fill = match selected {
            true => theme::ACCENT.gamma_multiply(0.30),
            false => egui::Color32::TRANSPARENT,
        };
        let button = egui::Button::new(RichText::new(tab.label()).size(14.0).strong())
            .min_size(egui::vec2(186.0, 30.0))
            .fill(fill);

        if ui.add(button).clicked() {
            actions.push(Action::SwitchTab(tab));
        }
    }
}

fn phpmyadmin_block(ui: &mut egui::Ui, view: &AppView, actions: &mut Vec<Action>) {
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(8.0);
    widgets::field_label(ui, "phpMyAdmin");

    ui.add_enabled_ui(view.snapshot.phpmyadmin_available, |ui| {
        if ui
            .add_sized([186.0, 30.0], egui::Button::new("Abrir phpMyAdmin"))
            .clicked()
        {
            actions.push(Action::OpenPhpMyAdmin);
        }
    });

    if view.snapshot.phpmyadmin_installed {
        return;
    }

    if ui
        .add_sized([186.0, 30.0], egui::Button::new("Instalar phpMyAdmin"))
        .clicked()
    {
        actions.push(Action::RequestConfirm(Confirm::InstallPhpMyAdmin));
    }
}

fn services_summary(ui: &mut egui::Ui, view: &AppView) {
    ui.add_space(12.0);
    widgets::field_label(ui, "Resumen");

    let running = view.snapshot.running_count();
    let total = view.snapshot.services.len();
    widgets::muted(ui, &format!("{running} de {total} servicios activos"));

    for id in ServiceId::ALL {
        let status = match view.snapshot.status(id) {
            Some(status) => status,
            None => continue,
        };

        ui.horizontal(|ui| {
            widgets::status_dot(ui, theme::status_color(&status.state));
            ui.label(RichText::new(id.label()).size(12.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::muted(ui, &status.port.to_string());
            });
        });
    }
}

fn footer(ui: &mut egui::Ui, view: &AppView, actions: &mut Vec<Action>) {
    ui.add_space(4.0);

    if widgets::danger_button(ui, "Salir y detener todo").clicked() {
        actions.push(Action::RequestConfirm(Confirm::ExitAll));
    }

    if ui
        .add_sized([180.0, 30.0], egui::Button::new("Detener servicios"))
        .clicked()
    {
        actions.push(Action::RequestConfirm(Confirm::StopAll));
    }

    widgets::muted(ui, &format!("zeexap {}", zeexap_core::APP_VERSION));

    let active = view.snapshot.any_active();
    let label = match active {
        true => "servicios activos en segundo plano",
        false => "sin servicios activos",
    };
    widgets::muted(ui, label);
    ui.add_space(2.0);
}
