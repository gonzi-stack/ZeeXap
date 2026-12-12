use eframe::egui::{self, RichText};
use zeexap_core::connections::Connection;
use zeexap_core::sql::QueryResult;

use crate::state::{Action, AppView};
use crate::theme;
use crate::ui::widgets;

const MAX_TABLE_ROWS: usize = 200;
pub const RESULT_LIMIT: usize = 500;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    top_bar(ui, view, actions);
    ui.add_space(8.0);
    editor(ui, view);
    ui.add_space(8.0);
    schema_bar(ui, view, actions);
    ui.add_space(8.0);
    results(ui, view, actions);
}

fn selected_connection(view: &AppView) -> Option<&Connection> {
    let id = view.sql_connection_id.as_ref()?;
    view.connections.iter().find(|entry| entry.id == *id)
}

fn top_bar(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            widgets::field_label(ui, "Conexion");

            let selected = selected_connection(view)
                .map(|connection| connection.name.clone())
                .unwrap_or_else(|| String::from("elige una conexion"));

            egui::ComboBox::from_id_salt("zeexap-sql-connection")
                .selected_text(selected)
                .width(190.0)
                .show_ui(ui, |ui| {
                    for connection in &view.connections {
                        let label = format!("{} - {}", connection.name, connection.endpoint());
                        let is_selected = view.sql_connection_id.as_deref() == Some(connection.id.as_str());
                        if ui.selectable_label(is_selected, label).clicked() {
                            view.sql_connection_id = Some(connection.id.clone());
                            view.sql_schema = None;
                            actions.push(Action::RefreshSqlSchema);
                        }
                    }
                });

            widgets::field_label(ui, "Base de datos");
            ui.add(
                egui::TextEdit::singleline(&mut view.sql_database)
                    .hint_text("tonitrus")
                    .desired_width(140.0),
            );
        });

        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            if widgets::accent_button(ui, "Ejecutar").clicked() {
                actions.push(Action::RunSql);
            }

            if ui.button("Limpiar").clicked() {
                view.sql_text.clear();
            }

            widgets::muted(ui, "Ctrl+Enter ejecuta la consulta");
        });

        if view.connections.is_empty() {
            ui.add_space(6.0);
            widgets::notice_box(
                ui,
                "Primero agrega una conexion en la seccion Conexiones.",
                theme::WARN,
            );
        }
    });
}

fn editor(ui: &mut egui::Ui, view: &mut AppView) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Consulta").size(17.0).strong());
        ui.add_space(6.0);

        ui.add(
            egui::TextEdit::multiline(&mut view.sql_text)
                .code_editor()
                .desired_rows(8)
                .desired_width(f32::INFINITY)
                .hint_text("SELECT * FROM tabla LIMIT 20;"),
        );
    });
}

fn schema_bar(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Estructura").size(15.0).strong());
            widgets::muted(ui, "toca una tabla o columna para insertarla en la consulta");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Recargar").clicked() {
                    actions.push(Action::RefreshSqlSchema);
                }
            });
        });

        ui.add_space(6.0);

        let schema = match view.sql_schema.as_ref() {
            Some(schema) => schema.clone(),
            None => {
                widgets::muted(ui, "Sin estructura cargada.");
                return;
            }
        };

        if schema.tables.is_empty() {
            widgets::muted(ui, &format!("La base {} no tiene tablas.", schema.database));
            return;
        }

        egui::ScrollArea::vertical()
            .max_height(120.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for table in &schema.tables {
                    ui.horizontal_wrapped(|ui| {
                        if ui.selectable_label(false, &table.name).clicked() {
                            insert_name(&mut view.sql_text, &table.name);
                        }

                        for column in &table.columns {
                            if ui.small_button(column).clicked() {
                                insert_name(&mut view.sql_text, column);
                            }
                        }
                    });
                }
            });
    });
}

fn insert_name(sql: &mut String, name: &str) {
    if !sql.is_empty() && !sql.ends_with(' ') {
        sql.push(' ');
    }

    sql.push_str(name);
}

fn results(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Resultado").size(15.0).strong());

            let summary = match view.sql_result.as_ref() {
                Some(result) => result.summary(),
                None => String::from("sin ejecutar"),
            };
            widgets::muted(ui, &summary);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let can_export = view
                    .sql_result
                    .as_ref()
                    .map(|result| result.is_table())
                    .unwrap_or(false);

                ui.add_enabled_ui(can_export, |ui| {
                    if ui.button("Exportar CSV").clicked() {
                        actions.push(Action::ExportSqlCsv);
                    }
                });

                ui.add_enabled_ui(!view.sql_history.is_empty(), |ui| {
                    egui::ComboBox::from_id_salt("zeexap-sql-history")
                        .selected_text("Historial")
                        .show_ui(ui, |ui| {
                            let history = view.sql_history.clone();
                            for entry in history {
                                if ui.selectable_label(false, truncate(&entry, 70)).clicked() {
                                    view.sql_text = entry;
                                }
                            }
                        });
                });
            });
        });

        ui.add_space(6.0);

        let result = match view.sql_result.as_ref() {
            Some(result) => result.clone(),
            None => {
                widgets::muted(ui, "Ejecuta una consulta para ver los datos.");
                return;
            }
        };

        if !result.message.is_empty() && !result.is_table() {
            widgets::notice_box(ui, &result.message, theme::ACCENT);
            return;
        }

        if !result.is_table() {
            widgets::muted(ui, &result.message);
            return;
        }

        table(ui, &result);
    });
}

fn table(ui: &mut egui::Ui, result: &QueryResult) {
    let rows = result.rows.len().min(MAX_TABLE_ROWS);

    egui::ScrollArea::both()
        .max_height(280.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            egui::Grid::new("zeexap-sql-result")
                .striped(true)
                .spacing(egui::vec2(14.0, 4.0))
                .show(ui, |ui| {
                    for column in &result.columns {
                        ui.label(RichText::new(column).strong().size(12.0));
                    }
                    ui.end_row();

                    for row in result.rows.iter().take(rows) {
                        for cell in row {
                            ui.label(RichText::new(cell).monospace().size(11.5));
                        }
                        ui.end_row();
                    }
                });
        });

    if result.rows.len() > rows {
        widgets::muted(ui, &format!("Mostrando {rows} filas de {}", result.rows.len()));
    }
}

fn truncate(value: &str, limit: usize) -> String {
    let single_line: String = value.split_whitespace().collect::<Vec<&str>>().join(" ");
    if single_line.chars().count() <= limit {
        return single_line;
    }

    let shortened: String = single_line.chars().take(limit).collect();
    format!("{shortened}...")
}


