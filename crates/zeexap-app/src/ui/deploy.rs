use eframe::egui::{self, RichText};
use zeexap_core::deploy::files::ChangeKind;
use zeexap_core::deploy::{Engine, Profile};

use crate::state::{Action, AppView};
use crate::theme;
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    detected_card(ui, view, actions);
    ui.add_space(12.0);
    report_card(ui, view, actions);
    ui.add_space(12.0);
    files_card(ui, view, actions);
    ui.add_space(12.0);
    server_form(ui, view, actions);
    ui.add_space(12.0);
    project_form(ui, view);
    ui.add_space(12.0);
    actions_row(ui, view, actions);

    request_report(view, actions);
}

fn files_card(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Archivos en el servidor").size(17.0).strong());

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::secondary_button(ui, "Comparar").clicked() {
                    actions.push(Action::CompareServer);
                }

                if ui.button("Ver archivos").clicked() {
                    actions.push(Action::ListServerFiles);
                }
            });
        });

        widgets::muted(
            ui,
            "Comparar mirra tu htdocs y la carpeta del servidor: no sube ni borra nada.",
        );

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            widgets::field_label(ui, "Carpeta en el servidor");
            ui.add(
                egui::TextEdit::singleline(&mut view.server_browse_dir)
                    .hint_text("/var/www/html")
                    .desired_width(320.0),
            );
        });

        if let Some(listing) = view.server_files.clone() {
            ui.add_space(8.0);
            widgets::muted(ui, &format!("{} - {}", listing.dir, listing.summary()));

            egui::ScrollArea::vertical()
                .id_salt("zeexap-server-files")
                .max_height(200.0)
                .min_scrolled_height(200.0)
                .show(ui, |ui| {
                    for entry in &listing.entries {
                        let icon = match entry.is_dir {
                            true => String::from("carpeta"),
                            false => size_label(entry.size),
                        };

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&entry.path)
                                    .monospace()
                                    .size(12.0),
                            );
                            widgets::muted(ui, &icon);
                        });
                    }
                });
        }

        compare_block(ui, view);
    });
}

fn compare_block(ui: &mut egui::Ui, view: &AppView) {
    let report = match view.server_compare.as_ref() {
        Some(report) => report,
        None => return,
    };

    ui.add_space(10.0);
    ui.label(RichText::new("Que cambiaria al desplegar").size(15.0).strong());
    widgets::muted(
        ui,
        &format!(
            "{}. Local {} contra servidor {}",
            report.summary(),
            report.local_root,
            report.remote_root
        ),
    );

    ui.add_space(6.0);
    egui::ScrollArea::vertical()
        .id_salt("zeexap-server-compare")
        .max_height(260.0)
        .min_scrolled_height(260.0)
        .show(ui, |ui| {
            for change in &report.changes {
                let color = match change.kind {
                    ChangeKind::Nuevo => theme::OK,
                    ChangeKind::Modificado => theme::WARN,
                    ChangeKind::SoloRemoto => theme::DANGER,
                    ChangeKind::Igual => theme::MUTED,
                };

                ui.horizontal(|ui| {
                    ui.label(RichText::new(change.kind.marker()).color(color).monospace());
                    ui.label(RichText::new(&change.path).monospace().size(12.0));
                    widgets::muted(ui, change.kind.label());
                });
            }
        });

    ui.add_space(4.0);
    widgets::muted(ui, "+ nuevo   ~ modificado   - solo en el servidor   = igual");
}

fn size_label(size: u64) -> String {
    match size {
        0..=1023 => format!("{size} B"),
        1024..=1_048_575 => format!("{:.1} KB", size as f32 / 1024.0),
        _ => format!("{:.1} MB", size as f32 / 1_048_576.0),
    }
}

fn request_report(view: &mut AppView, actions: &mut Vec<Action>) {
    if view.deploy_auto_inspected || view.server_report.is_some() {
        return;
    }

    if !view.deploy_profile.is_ready() {
        return;
    }

    view.deploy_auto_inspected = true;
    actions.push(Action::InspectServer);
}

fn detected_card(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Servidores en tu equipo").size(17.0).strong());

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Buscar ahora").clicked() {
                    actions.push(Action::DetectServers);
                }
            });
        });

        widgets::muted(
            ui,
            "zeexap busca conexiones SSH guardadas en tu equipo (MobaXterm, PuTTY, llaves en Descargas).",
        );

        if view.deploy_detected.is_empty() {
            ui.add_space(6.0);
            widgets::muted(ui, "Todavia no busque nada. Pulsa Buscar ahora.");
            return;
        }

        ui.add_space(6.0);

        for (index, server) in view.deploy_detected.clone().iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&server.label).size(14.0).strong());
                widgets::muted(ui, &server.endpoint());

                match server.has_key() {
                    true => ui.label(RichText::new("llave lista").color(theme::OK).size(12.0)),
                    false => ui.label(
                        RichText::new("falta la llave")
                            .color(theme::WARN)
                            .size(12.0),
                    ),
                };

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if widgets::secondary_button(ui, "Conectar y ver").clicked() {
                        actions.push(Action::UseDetectedServer(index));
                    }

                    if ui.button("Usar datos").clicked() {
                        actions.push(Action::ApplyDetectedServer(index));
                    }
                });
            });

            if !server.key_path.is_empty() {
                widgets::muted(ui, &format!("llave: {}", server.key_path));
            }
        }
    });
}

fn report_card(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    let report = match view.server_report.clone() {
        Some(report) => report,
        None => return,
    };

    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Que hay en el servidor").size(17.0).strong());
            widgets::muted(ui, &report.title());

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Volver a conectar").clicked() {
                    actions.push(Action::InspectServer);
                }
            });
        });

        if report.sections.is_empty() {
            widgets::notice_box(
                ui,
                &report
                    .lines
                    .first()
                    .cloned()
                    .unwrap_or_else(|| String::from("sin datos")),
                theme::DANGER,
            );
            return;
        }

        ui.add_space(6.0);

        egui::ScrollArea::vertical()
            .id_salt("zeexap-deploy-report")
            .max_height(340.0)
            .min_scrolled_height(340.0)
            .show(ui, |ui| {
                for section in &report.sections {
                    ui.label(RichText::new(&section.title).size(14.0).strong());
                    ui.add_space(2.0);

                    egui::Grid::new(format!("zeexap-deploy-{}", section.title))
                        .num_columns(2)
                        .spacing(egui::vec2(14.0, 4.0))
                        .show(ui, |ui| {
                            for item in &section.items {
                                widgets::field_label(ui, &item.key);
                                ui.label(RichText::new(&item.value).size(12.5));
                                ui.end_row();
                            }
                        });

                    ui.add_space(8.0);
                }
            });

        ui.add_space(4.0);
        widgets::muted(ui, "Todavia no se subio nada: esto es solo una revision del servidor.");
    });
}

fn server_form(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Servidor").size(17.0).strong());
        widgets::muted(
            ui,
            "zeexap se conecta con tu OpenSSH y tu llave. La llave nunca se copia ni se guarda: solo la ruta.",
        );

        ui.add_space(8.0);
        let profile = &mut view.deploy_profile;

        egui::Grid::new("zeexap-deploy-server")
            .num_columns(2)
            .spacing(egui::vec2(12.0, 8.0))
            .show(ui, |ui| {
                widgets::field_label(ui, "Host o IP");
                ui.add(
                    egui::TextEdit::singleline(&mut profile.host)
                        .hint_text("mi-servidor.com")
                        .desired_width(260.0),
                );
                ui.end_row();

                widgets::field_label(ui, "Puerto SSH");
                ui.add(egui::DragValue::new(&mut profile.ssh_port).range(1..=65535));
                ui.end_row();

                widgets::field_label(ui, "Usuario SSH");
                ui.add(
                    egui::TextEdit::singleline(&mut profile.user)
                        .hint_text("root")
                        .desired_width(260.0),
                );
                ui.end_row();

                widgets::field_label(ui, "Llave privada");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut profile.key_path)
                            .hint_text("C:/Users/tu-usuario/.ssh/id_ed25519")
                            .desired_width(220.0),
                    );

                    if ui.button("Elegir").clicked() {
                        actions.push(Action::PickSshKey);
                    }
                });
                ui.end_row();

                widgets::field_label(ui, "Carpeta remota");
                ui.add(
                    egui::TextEdit::singleline(&mut profile.remote_dir)
                        .desired_width(260.0),
                );
                ui.end_row();

                widgets::field_label(ui, "Dominio publico");
                ui.add(
                    egui::TextEdit::singleline(&mut profile.domain)
                        .hint_text("midominio.com (opcional)")
                        .desired_width(260.0),
                );
                ui.end_row();

                widgets::field_label(ui, "Puerto web");
                ui.add(egui::DragValue::new(&mut profile.web_port).range(80..=65535));
                ui.end_row();
            });

        ui.add_space(6.0);
        widgets::field_label(ui, "Motor de contenedores");
        ui.horizontal(|ui| {
            for engine in Engine::ALL {
                let selected = view.deploy_profile.engine == engine;
                if ui.selectable_label(selected, engine.label()).clicked() {
                    view.deploy_profile.engine = engine;
                }
            }
        });
    });
}

fn project_form(ui: &mut egui::Ui, view: &mut AppView) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Proyecto").size(17.0).strong());
        widgets::muted(
            ui,
            "Se sube la carpeta htdocs y las bases marcadas. Las tablas se crean solas al importar.",
        );

        ui.add_space(8.0);
        widgets::field_label(ui, "Bases de datos a desplegar");

        let available = view.snapshot.local_databases.clone();
        if available.is_empty() {
            widgets::muted(ui, "No encontre bases de datos locales con datos.");
        }

        ui.horizontal_wrapped(|ui| {
            for database in available {
                let mut selected = view.deploy_profile.databases.contains(&database);
                if ui.checkbox(&mut selected, &database).changed() {
                    toggle_database(&mut view.deploy_profile, &database, selected);
                }
            }
        });

        ui.add_space(8.0);
        widgets::field_label(ui, "Contrasena de la base en el servidor");
        ui.add(
            egui::TextEdit::singleline(&mut view.deploy_password)
                .password(true)
                .hint_text("se guarda solo en el servidor")
                .desired_width(260.0),
        );

        ui.add_space(8.0);
        widgets::field_label(ui, "SQL adicional (opcional)");
        ui.add(
            egui::TextEdit::multiline(&mut view.deploy_profile.extra_sql)
                .hint_text("INSERT INTO ...; UPDATE ...;")
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        );

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            widgets::field_label(ui, "Respaldos a conservar en el servidor");
            ui.add(egui::DragValue::new(&mut view.deploy_profile.keep_backups).range(1..=20));
        });
    });
}

fn actions_row(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if widgets::accent_button(ui, "Conectar y ver").clicked() {
                actions.push(Action::InspectServer);
            }

            if ui.button("Probar conexion").clicked() {
                actions.push(Action::TestDeploy);
            }

            if ui.button("Guardar perfil").clicked() {
                actions.push(Action::SaveDeployProfile(Box::new(
                    view.deploy_profile.clone(),
                )));
            }

            let mut simulate = view.deploy_simulate;
            if ui
                .checkbox(&mut simulate, "Solo simular (no sube nada)")
                .changed()
            {
                view.deploy_simulate = simulate;
            }

            if ui.button("Desplegar ahora").clicked() {
                actions.push(Action::RunDeploy);
            }
        });

        ui.add_space(6.0);
        widgets::muted(
            ui,
            "Conectar y ver solo lee el servidor: no sube nada. El despliegue respalda la base del servidor antes de tocar nada.",
        );
    });
}

fn toggle_database(profile: &mut Profile, database: &str, selected: bool) {
    profile.databases.retain(|entry| entry != database);
    if selected {
        profile.databases.push(database.to_string());
    }
    profile.databases.sort();
    profile.databases.dedup();
}
