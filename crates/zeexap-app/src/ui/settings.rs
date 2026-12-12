use eframe::egui::{self, RichText};
use zeexap_core::service::ServiceId;
use zeexap_core::settings::ThemeChoice;

use crate::state::{Action, AppView};
use crate::theme;
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    stack_card(ui, view, actions);
    ui.add_space(12.0);
    ports_card(ui, view);
    ui.add_space(12.0);
    behavior_card(ui, view, actions);
    ui.add_space(12.0);
    agent_card(ui, view);
    ui.add_space(12.0);
    about_card(ui, view);
}

fn agent_card(ui: &mut egui::Ui, view: &mut AppView) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Agentes de IA (MCP)").size(17.0).strong());
        widgets::muted(
            ui,
            "Un agente puede leer la consola, los registros y el VPS, y pedir acciones. El servidor queda solo en tu equipo.",
        );

        ui.add_space(8.0);

        let mut enabled = view.draft.mcp_enabled;
        if ui
            .checkbox(&mut enabled, "Permitir que un agente se conecte")
            .changed()
        {
            view.draft.mcp_enabled = enabled;
            view.settings_dirty = true;
        }

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            widgets::field_label(ui, "Puerto");
            if ui
                .add(egui::DragValue::new(&mut view.draft.mcp_port).range(1024..=65535))
                .changed()
            {
                view.settings_dirty = true;
            }

            widgets::field_label(ui, "Token (opcional)");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut view.draft.mcp_token)
                        .hint_text("sin token")
                        .desired_width(220.0),
                )
                .changed()
            {
                view.settings_dirty = true;
            }

            if ui.button("Generar token").clicked() {
                view.draft.mcp_token = new_token();
                view.settings_dirty = true;
            }
        });

        ui.add_space(6.0);
        let url = format!("http://127.0.0.1:{}/mcp", view.draft.mcp_port);
        widgets::key_value(ui, "URL del MCP", &url);
        ui.horizontal(|ui| {
            if ui.button("Copiar URL").clicked() {
                ui.ctx().copy_text(url.clone());
            }

            widgets::muted(
                ui,
                "Se configura en tu agente como servidor MCP de tipo http.",
            );
        });

        ui.add_space(6.0);
        let status = match (view.draft.mcp_enabled, view.mcp_running) {
            (false, _) => String::from("apagado"),
            (true, true) => String::from("escuchando"),
            (true, false) => String::from("no pudo abrir el puerto"),
        };

        widgets::key_value(ui, "Estado", &status);

        if let Some(error) = view.mcp_error.clone() {
            widgets::notice_box(ui, &error, theme::DANGER);
        }

        ui.add_space(4.0);
        widgets::muted(
            ui,
            "Herramientas: estado, consola, registro, servicio, accion, pestana, escribir, leer, sugerencias, vps_archivos y vps_comparar.",
        );
    });
}

fn new_token() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);

    format!("zx{:x}{:x}", nanos as u64, nanos.rotate_left(17) as u32)
}

fn stack_card(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Carpeta raiz de la pila").size(17.0).strong());
        widgets::muted(
            ui,
            "Debe contener apache, mysql o mariadb y php. Se detecta automaticamente si esta en una ruta conocida.",
        );
        ui.add_space(8.0);

        let root = match view.draft.stack_root.as_ref() {
            Some(path) => path.display().to_string(),
            None => String::from("deteccion automatica"),
        };

        widgets::key_value(ui, "Actual", &root);
        widgets::key_value(
            ui,
            "Estado",
            match view.snapshot.stack_valid {
                true => "pila valida",
                false => "no se detecto",
            },
        );
        widgets::key_value(
            ui,
            "Datos de MariaDB",
            view.snapshot
                .mysql_data_dir
                .as_deref()
                .unwrap_or("deteccion automatica"),
        );
        for id in ServiceId::SHOWN {
            let installed = view
                .snapshot
                .status(id)
                .map(|status| status.installed)
                .unwrap_or(false);

            widgets::key_value(
                ui,
                id.label(),
                match installed {
                    true => "encontrado",
                    false => "no encontrado",
                },
            );
        }

        widgets::key_value(
            ui,
            "Configuracion base",
            view.snapshot
                .mysql_config_file
                .as_deref()
                .unwrap_or("plantilla interna de zeexap"),
        );

        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Elegir carpeta").clicked() {
                actions.push(Action::PickStackRoot);
            }

            if ui.button("Usar deteccion automatica").clicked() {
                actions.push(Action::ClearStackRoot);
            }

            if ui.button("Volver a detectar").clicked() {
                actions.push(Action::ReloadStack);
            }
        });

        if view.snapshot.stack_valid {
            return;
        }

        ui.add_space(10.0);
        widgets::notice_box(
            ui,
            "No encontre Apache, PHP ni MariaDB en este equipo. zeexap puede descargarlos desde sus sitios oficiales y dejarlos listos en su propia carpeta.",
            theme::WARN,
        );

        ui.add_space(6.0);
        if widgets::accent_button(ui, "Descargar Apache, PHP y MariaDB").clicked() {
            actions.push(Action::InstallStack);
        }

        ui.add_space(4.0);
        widgets::muted(
            ui,
            "Se instala en una carpeta runtime junto a zeexap. Si ya tenias XAMPP, zeexap lo sigue respetando y no toca sus carpetas.",
        );
    });
}

fn ports_card(ui: &mut egui::Ui, view: &mut AppView) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Puertos preferidos").size(17.0).strong());
        widgets::muted(
            ui,
            "Apache y MySQL buscan otro puerto si el elegido esta ocupado. FileZilla, Mercury y Tomcat usan el puerto de su propia configuracion.",
        );
        ui.add_space(8.0);

        egui::Grid::new("zeexap-ports")
            .num_columns(3)
            .spacing(egui::vec2(14.0, 8.0))
            .show(ui, |ui| {
                for id in ServiceId::SHOWN {
                    ui.label(RichText::new(id.label()).size(13.0));
                    let mut port = view.draft.port_for(id);
                    let changed = ui
                        .add(egui::DragValue::new(&mut port).range(1024..=65535))
                        .changed();
                    if changed {
                        view.draft.set_port(id, port);
                        if id == ServiceId::Mysql {
                            view.draft.mysql_port_custom = true;
                        }
                        view.settings_dirty = true;
                    }
                    widgets::muted(
                        ui,
                        &format!(
                            "actual {}",
                            view.snapshot
                                .status(id)
                                .map(|status| status.port)
                                .unwrap_or(port)
                        ),
                    );
                    ui.end_row();
                }
            });
    });
}

fn behavior_card(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Comportamiento").size(17.0).strong());
        ui.add_space(8.0);

        if ui
            .checkbox(
                &mut view.draft.keep_running_on_close,
                "Mantener los servicios en segundo plano al cerrar la ventana",
            )
            .changed()
        {
            view.settings_dirty = true;
        }

        if ui
            .checkbox(
                &mut view.draft.auto_restart_crashes,
                "Reiniciar automaticamente un servicio que se cae",
            )
            .changed()
        {
            view.settings_dirty = true;
        }

        if ui
            .checkbox(
                &mut view.draft.open_browser_after_start,
                "Abrir el navegador al levantar los servicios",
            )
            .changed()
        {
            view.settings_dirty = true;
        }

        ui.add_space(8.0);
        widgets::field_label(ui, "Tema de la interfaz");
        ui.horizontal(|ui| {
            for choice in ThemeChoice::ALL {
                let selected = view.draft.theme == choice;
                if ui.selectable_label(selected, choice.label()).clicked() {
                    view.draft.theme = choice;
                    theme::apply(ui.ctx(), choice);
                    view.settings_dirty = true;
                }
            }
        });

        ui.add_space(8.0);
        widgets::field_label(ui, "Inicio automatico al abrir zeexap");
        ui.horizontal_wrapped(|ui| {
            for id in ServiceId::ALL {
                let mut enabled = view.draft.is_autostart(id);
                if ui.checkbox(&mut enabled, id.label()).changed() {
                    view.draft.toggle_autostart(id, enabled);
                    view.settings_dirty = true;
                }
            }
        });

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            let save = egui::Button::new(
                RichText::new("Guardar ajustes")
                    .color(egui::Color32::WHITE)
                    .strong(),
            )
            .fill(theme::ACCENT)
            .min_size(egui::vec2(160.0, 32.0));

            if ui.add(save).clicked() {
                actions.push(Action::SaveSettings);
            }

            if ui.button("Restablecer valores").clicked() {
                actions.push(Action::ResetSettings);
            }
        });
    });
}

fn about_card(ui: &mut egui::Ui, view: &AppView) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Acerca de zeexap").size(17.0).strong());
        widgets::key_value(ui, "Version", zeexap_core::APP_VERSION);
        widgets::key_value(ui, "Licencia", "ZAL-1.0 con atribucion obligatoria");
        widgets::key_value(ui, "Autor", "gonzi-stack, https://github.com/gonzi-stack");
        widgets::key_value(ui, "Carpeta de datos", &view.data_dir.display().to_string());
        widgets::key_value(
            ui,
            "Carpeta de la pila",
            &match view.settings.stack_root.as_ref() {
                Some(path) => path.display().to_string(),
                None => match view.snapshot.stack_root.as_deref() {
                    Some(path) => format!("{path} (detectada)"),
                    None => String::from("sin detectar"),
                },
            },
        );
        ui.add_space(6.0);
        widgets::muted(ui, zeexap_core::ATTRIBUTION);
    });
}
