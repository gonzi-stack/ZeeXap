pub mod backups;
pub mod connections;
pub mod console;
pub mod dashboard;
pub mod deploy;
pub mod logs;
pub mod modals;
pub mod nav;
pub mod repair;
pub mod settings;
pub mod sql;
pub mod sql_complete;
pub mod sql_editor;
pub mod widgets;

use eframe::egui::{self, RichText};

use crate::state::{Action, AppView, Tab};


pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    nav::draw(ui, view, actions);

    let frame = egui::Frame::central_panel(&ui.style())
        .inner_margin(egui::Margin::symmetric(14, 12));

    egui::CentralPanel::default().frame(frame).show(ui, |ui| {
        if view.tab != Tab::Dashboard {
            header(ui, view, actions);
        }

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
        if !Tab::NAV.contains(&view.tab) {
            if ui.button("< Volver").clicked() {
                actions.push(Action::SwitchTab(Tab::Dashboard));
            }

            ui.add_space(4.0);
        }
        ui.vertical(|ui| {
            ui.label(RichText::new(view.tab.label()).size(20.0).strong());
            widgets::muted(ui, view.tab.caption());
        });
    });

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);
}

fn body(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    if view.tab == Tab::Sql {
        sql::draw(ui, view, actions);
        return;
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            match view.tab {
                Tab::Dashboard => dashboard::draw(ui, view, actions),
                Tab::Console => console::draw(ui, view, actions),
                Tab::Logs => logs::draw(ui, view, actions),
                Tab::Backups => backups::draw(ui, view, actions),
                Tab::Repair => repair::draw(ui, view, actions),
                Tab::Settings => settings::draw(ui, view, actions),
                Tab::Connections => connections::draw(ui, view, actions),
                Tab::Deploy => deploy::draw(ui, view, actions),
                Tab::Sql => {}
            }
        });
}
