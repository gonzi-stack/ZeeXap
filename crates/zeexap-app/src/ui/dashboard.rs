use eframe::egui::{self, RichText};
use zeexap_core::service::{ServiceId, ServiceState};

use crate::state::{Action, AppView, Tab};
use crate::theme;
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    for id in ServiceId::SHOWN {
        service_card(ui, view, id, actions);
        ui.add_space(10.0);
    }

    more_options(ui, actions);
}

fn service_card(ui: &mut egui::Ui, view: &AppView, id: ServiceId, actions: &mut Vec<Action>) {
    let status = match view.snapshot.status(id) {
        Some(status) => status,
        None => return,
    };

    let running = status.state.is_running();
    let busy = status.state.is_busy();

    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            widgets::status_dot(ui, theme::status_color(&status.state));
            ui.label(RichText::new(id.label()).size(19.0).strong());
            widgets::state_pill(ui, &status.state);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::muted(ui, &connection(id, &status));
            });
        });

        if let ServiceState::Failed(reason) = &status.state {
            ui.add_space(8.0);
            widgets::notice_box(ui, &short(reason), theme::DANGER);
        }

        if !status.installed {
            ui.add_space(8.0);
            widgets::notice_box(
                ui,
                "No encontrado en la instalacion.",
                theme::WARN,
            );
        }

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if !running {
                ui.add_enabled_ui(!busy && status.installed, |ui| {
                    if widgets::primary_button(ui, "Iniciar").clicked() {
                        actions.push(Action::Start(id));
                    }
                });
                return;
            }

            ui.add_enabled_ui(!busy, |ui| {
                if widgets::primary_button(ui, "Detener").clicked() {
                    actions.push(Action::Stop(id));
                }
            });

            ui.add_enabled_ui(!busy, |ui| {
                if widgets::secondary_button(ui, "Reiniciar").clicked() {
                    actions.push(Action::Restart(id));
                }
            });

            if id != ServiceId::Apache {
                return;
            }

            if ui.button("Abrir sitio").clicked() {
                actions.push(Action::OpenSite);
            }
        });
    });
}

fn connection(id: ServiceId, status: &zeexap_core::service::ServiceStatus) -> String {
    if !status.state.is_active() {
        return String::from("detenido");
    }

    match id {
        ServiceId::Apache => format!("http://127.0.0.1:{}", status.port),
        _ => format!("puerto {}", status.port),
    }
}

fn short(reason: &str) -> String {
    let mut text: String = reason.chars().take(240).collect();
    if reason.chars().count() > 240 {
        text.push_str("...");
    }
    text
}

fn more_options(ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    ui.add_space(2.0);
    widgets::field_label(ui, "Mas opciones");

    ui.horizontal_wrapped(|ui| {
        if widgets::secondary_button(ui, "Respaldos").clicked() {
            actions.push(Action::SwitchTab(Tab::Backups));
        }

        if widgets::secondary_button(ui, "Reparacion").clicked() {
            actions.push(Action::SwitchTab(Tab::Repair));
        }

        if widgets::secondary_button(ui, "Ajustes").clicked() {
            actions.push(Action::SwitchTab(Tab::Settings));
        }
    });
}
