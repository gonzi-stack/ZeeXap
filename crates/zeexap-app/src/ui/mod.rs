pub mod backups;
pub mod dashboard;
pub mod logs;
pub mod modals;
pub mod nav;
pub mod repair;
pub mod services;
pub mod settings;
pub mod widgets;

use eframe::egui::{self, RichText};

use crate::state::{Action, AppView};
use crate::theme;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    nav::draw(ui, view, actions);

    egui::CentralPanel::default().show(ui, |ui| {
        header(ui, view, actions);
        ui.add_space(8.0);
        modals::busy(ui, view);

        let confirm = view.confirm.clone();
        match confirm {
            Some(confirm) => modals::confirm(ui, &confirm, actions),
            None => body(ui, view, actions),
        }

        modals::toast(ui, view);
    });
}

fn header(ui: &mut egui::Ui, view: &AppView, actions: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new(view.tab.label()).size(22.0).strong());
            widgets::muted(ui, view.tab.caption());
        });
    });

    if !view.settings_dirty {
        ui.add_space(4.0);
        ui.separator();
        return;
    }

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let save = egui::Button::new(
            RichText::new("Guardar cambios")
                .color(egui::Color32::WHITE)
                .strong(),
        )
        .fill(theme::ACCENT)
        .min_size(egui::vec2(150.0, 30.0));

        if ui.add(save).clicked() {
            actions.push(Action::SaveSettings);
        }

        if ui.button("Descartar").clicked() {
            actions.push(Action::ResetSettings);
        }

        widgets::muted(ui, "hay cambios sin guardar");
    });

    ui.add_space(4.0);
    ui.separator();
}

fn body(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            match view.tab {
                crate::state::Tab::Dashboard => dashboard::draw(ui, view, actions),
                crate::state::Tab::Services => services::draw(ui, view, actions),
                crate::state::Tab::Backups => backups::draw(ui, view, actions),
                crate::state::Tab::Repair => repair::draw(ui, view, actions),
                crate::state::Tab::Settings => settings::draw(ui, view, actions),
                crate::state::Tab::Logs => logs::draw(ui, view, actions),
            }
        });
}
