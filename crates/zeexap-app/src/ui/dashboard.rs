use eframe::egui::{self, RichText};
use zeexap_core::service::{ServiceId, ServiceState};

use crate::state::{Action, AppView, Tab};
use crate::theme;
use crate::ui::widgets;

const VISIBLE: [ServiceId; 2] = [ServiceId::Apache, ServiceId::Mysql];

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    for id in VISIBLE {
        service_card(ui, view, id, actions);
        ui.add_space(12.0);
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
            ui.label(RichText::new(title(id)).size(19.0).strong());
            widgets::state_pill(ui, &status.state);
        });

        ui.add_space(4.0);
        ui.label(RichText::new(description(id, running)).size(14.5));
        ui.add_space(2.0);
        widgets::muted(ui, &summary(id, &status));

        if let ServiceState::Failed(reason) = &status.state {
            ui.add_space(8.0);
            widgets::notice_box(ui, &short(reason), theme::DANGER);
        }

        if !status.installed {
            ui.add_space(8.0);
            widgets::notice_box(
                ui,
                "No encontre este programa en la instalacion. Revisa la carpeta en Ajustes.",
                theme::WARN,
            );
        }

        ui.add_space(12.0);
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

fn title(id: ServiceId) -> &'static str {
    match id {
        ServiceId::Apache => "Servidor web",
        _ => "Base de datos",
    }
}

fn description(id: ServiceId, running: bool) -> &'static str {
    match (id, running) {
        (ServiceId::Apache, true) => "Tu sitio web esta funcionando.",
        (ServiceId::Apache, false) => {
            "El servidor web esta detenido. Pulsa Iniciar para publicar tu sitio."
        }
        (_, true) => "La base de datos esta funcionando.",
        (_, false) => "La base de datos esta detenida. Pulsa Iniciar para poder usarla.",
    }
}

fn summary(id: ServiceId, status: &zeexap_core::service::ServiceStatus) -> String {
    if !status.state.is_active() {
        return String::from("Sin conexion");
    }

    match id {
        ServiceId::Apache => format!("Disponible en http://127.0.0.1:{}", status.port),
        _ => format!("Escucha en el puerto {}", status.port),
    }
}

fn short(reason: &str) -> String {
    let mut text: String = reason.chars().take(300).collect();
    if reason.chars().count() > 300 {
        text.push_str("...");
    }
    text
}

fn more_options(ui: &mut egui::Ui, actions: &mut Vec<Action>) {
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
