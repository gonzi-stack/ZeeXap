use eframe::egui::{self, RichText};
use zeexap_core::connections::Connection;

use crate::state::{Action, AppView};
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    new_form(ui, view, actions);
    ui.add_space(12.0);
    list(ui, view, actions);
}

fn new_form(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.label(
            RichText::new("Agregar una base de datos")
                .size(17.0)
                .strong(),
        );
        widgets::muted(
            ui,
            "Completa los datos del servidor y pulsa Probar y guardar. zeexap verifica la conexion y la deja disponible en phpMyAdmin.",
        );

        ui.add_space(8.0);
        let draft = &mut view.connection_draft;

        egui::Grid::new("zeexap-connection-form")
            .num_columns(2)
            .spacing(egui::vec2(12.0, 8.0))
            .show(ui, |ui| {
                widgets::field_label(ui, "Nombre");
                ui.add(
                    egui::TextEdit::singleline(&mut draft.name)
                        .hint_text("Servidor de la nube")
                        .desired_width(260.0),
                );
                ui.end_row();

                widgets::field_label(ui, "Host");
                ui.add(
                    egui::TextEdit::singleline(&mut draft.host)
                        .hint_text("127.0.0.1 o db.ejemplo.com")
                        .desired_width(260.0),
                );
                ui.end_row();

                widgets::field_label(ui, "Puerto");
                ui.add(egui::DragValue::new(&mut draft.port).range(1024..=65535));
                ui.end_row();

                widgets::field_label(ui, "Usuario");
                ui.add(
                    egui::TextEdit::singleline(&mut draft.user)
                        .hint_text("root")
                        .desired_width(260.0),
                );
                ui.end_row();

                widgets::field_label(ui, "Contrasena");
                ui.add(
                    egui::TextEdit::singleline(&mut draft.password)
                        .password(true)
                        .desired_width(260.0),
                );
                ui.end_row();
            });

        ui.checkbox(
            &mut view.connection_draft.save_password,
            "Guardar la contrasena en este equipo",
        );

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if widgets::accent_button(ui, "Probar y guardar").clicked() {
                actions.push(Action::AddConnection(Box::new(
                    view.connection_draft.clone(),
                )));
            }

            if ui.button("Limpiar").clicked() {
                view.connection_draft = Connection::default();
            }
        });
    });
}

fn list(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Conexiones disponibles").size(17.0).strong());
                widgets::muted(
                    ui,
                    "Las locales se detectan solas; las demas las agregas tu.",
                );
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Buscar locales").clicked() {
                    actions.push(Action::RefreshConnections);
                }
            });
        });

        ui.add_space(8.0);

        if view.connections.is_empty() {
            widgets::muted(ui, "Sin conexiones todavia.");
            return;
        }

        for connection in &view.connections {
            row(ui, connection, actions);
            ui.add_space(6.0);
        }
    });
}

fn row(ui: &mut egui::Ui, connection: &Connection, actions: &mut Vec<Action>) {
    egui::Frame::new()
        .fill(ui.visuals().faint_bg_color)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&connection.name).size(14.0).strong());
                widgets::muted(ui, &connection.endpoint());
                widgets::muted(ui, &format!("usuario {}", connection.user));

                if connection.detected {
                    widgets::muted(ui, "detectada");
                }
            });

            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Abrir en phpMyAdmin").clicked() {
                    actions.push(Action::OpenConnection(connection.id.clone()));
                }

                if !connection.detected && ui.button("Eliminar").clicked() {
                    actions.push(Action::RemoveConnection(connection.id.clone()));
                }
            });
        });
}
