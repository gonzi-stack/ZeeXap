use eframe::egui::{self, RichText};
use zeexap_core::deploy::{Engine, Profile};

use crate::state::{Action, AppView};
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    server_form(ui, view, actions);
    ui.add_space(12.0);
    project_form(ui, view);
    ui.add_space(12.0);
    actions_row(ui, view, actions);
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
            if widgets::accent_button(ui, "Desplegar ahora").clicked() {
                actions.push(Action::RunDeploy);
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
        });

        ui.add_space(6.0);
        widgets::muted(
            ui,
            "El despliegue respalda la base actual del servidor antes de tocar nada, y muestra cada paso en la Consola.",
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
