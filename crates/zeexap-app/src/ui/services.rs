use eframe::egui::{self, RichText};
use zeexap_core::service::{ServiceId, ServiceState};

use crate::state::{Action, AppView};
use crate::theme;
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    for id in ServiceId::ALL {
        service_panel(ui, view, id, actions);
        ui.add_space(12.0);
    }
}

fn service_panel(ui: &mut egui::Ui, view: &mut AppView, id: ServiceId, actions: &mut Vec<Action>) {
    let status = match view.snapshot.status(id) {
        Some(status) => status.clone(),
        None => return,
    };

    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            widgets::status_dot(ui, theme::status_color(&status.state));
            ui.label(RichText::new(id.label()).size(17.0).strong());
            widgets::state_pill(ui, &status.state);
            if status.embedded {
                widgets::pill(ui, "Integrado", theme::ACCENT);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut autostart = view.draft.is_autostart(id);
                if ui.checkbox(&mut autostart, "Iniciar con zeexap").changed() {
                    view.draft.toggle_autostart(id, autostart);
                    view.settings_dirty = true;
                }
            });
        });

        ui.add_space(4.0);
        widgets::muted(ui, id.hint());

        ui.horizontal_wrapped(|ui| {
            widgets::port_line(ui, &status);
            widgets::key_value(
                ui,
                "Proceso",
                &match status.pid {
                    Some(pid) => format!("PID {pid}"),
                    None => String::from("sin proceso"),
                },
            );
            widgets::key_value(
                ui,
                "Activo hace",
                &widgets::uptime_label(status.uptime_seconds),
            );
            widgets::key_value(ui, "Reinicios", &status.restarts.to_string());
        });

        if status.external && !status.embedded {
            ui.add_space(6.0);
            widgets::notice_box(
                ui,
                "Proceso activo fuera de zeexap, por ejemplo iniciado por XAMPP. Puedes detenerlo desde aqui y zeexap no lo reiniciara solo.",
                theme::WARN,
            );
        }

        if status.embedded {
            ui.add_space(6.0);
            widgets::notice_box(
                ui,
                "PHP se carga como modulo de Apache: inicia o detiene Apache para controlarlo.",
                theme::ACCENT,
            );
            return;
        }

        if let ServiceState::Failed(reason) = &status.state {
            ui.add_space(6.0);
            widgets::notice_box(ui, reason, theme::DANGER);
        }

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            let active = status.state.is_active();
            ui.add_enabled_ui(!active && status.installed, |ui| {
                if ui.button("Iniciar").clicked() {
                    actions.push(Action::Start(id));
                }
            });
            ui.add_enabled_ui(active, |ui| {
                if ui.button("Detener").clicked() {
                    actions.push(Action::Stop(id));
                }
            });
            ui.add_enabled_ui(active, |ui| {
                if ui.button("Reiniciar").clicked() {
                    actions.push(Action::Restart(id));
                }
            });

            if id == ServiceId::Apache {
                ui.add_enabled_ui(view.snapshot.phpmyadmin_available, |ui| {
                    if ui.button("Abrir phpMyAdmin").clicked() {
                        actions.push(Action::OpenPhpMyAdmin);
                    }
                });
                ui.add_enabled_ui(view.snapshot.site_url.is_some(), |ui| {
                    if ui.button("Abrir sitio").clicked() {
                        actions.push(Action::OpenSite);
                    }
                });
            }
        });

        if status.log_tail.is_empty() {
            return;
        }

        ui.add_space(8.0);
        ui.collapsing("Ultimas lineas del registro", |ui| {
            egui::ScrollArea::vertical()
                .max_height(140.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for line in &status.log_tail {
                        ui.label(RichText::new(line).monospace().size(11.5));
                    }
                });
        });
    });
}
