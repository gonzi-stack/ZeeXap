use eframe::egui::{self, RichText};
use zeexap_core::service::{ServiceId, ServiceState};

use crate::state::{Action, AppView};
use crate::theme;
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    hero(ui, view, actions);
    ui.add_space(12.0);
    overview(ui, view, actions);
    ui.add_space(12.0);
    footer(ui, view);
}

fn hero(ui: &mut egui::Ui, view: &AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Entorno local listo para trabajar").size(20.0).strong());
                let stack = view
                    .snapshot
                    .stack_root
                    .clone()
                    .unwrap_or_else(|| String::from("sin detectar"));
                widgets::muted(ui, &format!("Pila: {stack}"));
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::muted(
                    ui,
                    &format!("{} servicios activos", view.snapshot.running_count()),
                );
            });
        });

        if !view.snapshot.stack_valid {
            ui.add_space(8.0);
            widgets::notice_box(
                ui,
                "No se detecto una pila con Apache y base de datos. Define la carpeta raiz en Ajustes.",
                theme::WARN,
            );
        }

        ui.add_space(10.0);
        ui.horizontal_wrapped(|ui| {
            if widgets::accent_button(ui, "Levantar todo").clicked() {
                actions.push(Action::StartAll);
            }

            if ui
                .add_sized([160.0, 32.0], egui::Button::new("Detener todo"))
                .clicked()
            {
                actions.push(Action::RequestConfirm(crate::state::Confirm::StopAll));
            }
        });

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(view.snapshot.phpmyadmin_available, |ui| {
                if ui
                    .add_sized([180.0, 30.0], egui::Button::new("Abrir phpMyAdmin"))
                    .clicked()
                {
                    actions.push(Action::OpenPhpMyAdmin);
                }
            });

            ui.add_enabled_ui(view.snapshot.site_url.is_some(), |ui| {
                if ui
                    .add_sized([140.0, 30.0], egui::Button::new("Abrir sitio"))
                    .clicked()
                {
                    actions.push(Action::OpenSite);
                }
            });

            let install_visible = !view.snapshot.phpmyadmin_installed;
            if install_visible
                && ui
                    .add_sized([180.0, 30.0], egui::Button::new("Instalar phpMyAdmin"))
                    .clicked()
            {
                actions.push(Action::RequestConfirm(crate::state::Confirm::InstallPhpMyAdmin));
            }
        });

        if let Some(url) = view.snapshot.phpmyadmin_url.as_ref() {
            ui.add_space(8.0);
            widgets::key_value(ui, "phpMyAdmin", url);
        }

        if let Some(url) = view.snapshot.site_url.as_ref() {
            widgets::key_value(ui, "Sitio local", url);
        }
    });
}

fn overview(ui: &mut egui::Ui, view: &AppView, actions: &mut Vec<Action>) {
    if ui.available_width() < 840.0 {
        for id in ServiceId::ALL {
            service_card(ui, view, id, actions);
            ui.add_space(10.0);
        }
        return;
    }

    ui.columns(3, |columns| {
        for (index, id) in ServiceId::ALL.iter().enumerate() {
            let column = &mut columns[index];
            service_card(column, view, *id, actions);
        }
    });
}

fn service_card(ui: &mut egui::Ui, view: &AppView, id: ServiceId, actions: &mut Vec<Action>) {
    let status = match view.snapshot.status(id) {
        Some(status) => status,
        None => return,
    };

    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            widgets::status_dot(ui, theme::status_color(&status.state));
            ui.label(RichText::new(id.label()).size(15.0).strong());
        });

        ui.add_space(4.0);
        widgets::state_pill(ui, &status.state);
        widgets::muted(ui, id.hint());
        widgets::port_line(ui, status);

        if status.state.is_running() {
            widgets::key_value(ui, "Activo hace", &widgets::uptime_label(status.uptime_seconds));
        }

        if !status.installed {
            ui.add_space(6.0);
            widgets::notice_box(ui, "No instalado en la pila", theme::DANGER);
        }

        if status.embedded {
            ui.add_space(6.0);
            widgets::notice_box(
                ui,
                "Modulo PHP integrado en Apache: se activa al iniciar el servidor web.",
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
        });
    });
}

fn footer(ui: &mut egui::Ui, view: &AppView) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Resumen del entorno").size(15.0).strong());
        widgets::key_value(ui, "Respaldos guardados", &view.backups.len().to_string());
        widgets::key_value(
            ui,
            "Respaldo automatico",
            &match view.settings.auto_backup_enabled {
                true => format!(
                    "cada {}",
                    zeexap_core::schedule::humanize_minutes(view.settings.auto_backup_interval_minutes)
                ),
                false => String::from("desactivado"),
            },
        );
        widgets::key_value(
            ui,
            "Reinicio tras fallo",
            &match view.settings.auto_restart_crashes {
                true => String::from("activado"),
                false => String::from("desactivado"),
            },
        );
        widgets::key_value(
            ui,
            "Al cerrar la ventana",
            &match view.settings.keep_running_on_close {
                true => String::from("los servicios siguen activos"),
                false => String::from("se detienen los servicios"),
            },
        );
    });
}
