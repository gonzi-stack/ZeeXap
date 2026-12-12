use eframe::egui::{self, RichText};
use zeexap_core::connections::Connection;
use zeexap_core::sql::QueryResult;

use crate::state::{Action, AppView};
use crate::theme;
use crate::ui::widgets;

pub const RESULT_LIMIT: usize = 500;

const TOOLBAR_HEIGHT: f32 = 108.0;
const STRUCTURE_HEIGHT: f32 = 124.0;
const SECTION_GAP: f32 = 10.0;
const MIN_EDITOR_HEIGHT: f32 = 132.0;
const MIN_RESULTS_HEIGHT: f32 = 168.0;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    ui.spacing_mut().item_spacing.y = 0.0;

    let available = ui.available_height();
    let fixed = TOOLBAR_HEIGHT + STRUCTURE_HEIGHT + 3.0 * SECTION_GAP;
    let flexible = (available - fixed).max(MIN_EDITOR_HEIGHT + MIN_RESULTS_HEIGHT);
    let results_height = (flexible * 0.52).clamp(MIN_RESULTS_HEIGHT, 460.0);
    let editor_height = (flexible - results_height).max(MIN_EDITOR_HEIGHT);

    toolbar(ui, view, actions);
    ui.add_space(SECTION_GAP);
    editor(ui, view, editor_height);
    ui.add_space(SECTION_GAP);
    structure(ui, view, actions);
    ui.add_space(SECTION_GAP);
    results(ui, view, actions, results_height);
}

fn selected_connection(view: &AppView) -> Option<&Connection> {
    let id = view.sql_connection_id.as_ref()?;
    view.connections.iter().find(|entry| entry.id == *id)
}

fn toolbar(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card_sized(ui, TOOLBAR_HEIGHT, |ui| {
        ui.horizontal(|ui| {
            widgets::field_label(ui, "Conexion");

            let selected = selected_connection(view)
                .map(|connection| connection.name.clone())
                .unwrap_or_else(|| String::from("elige una conexion"));

            egui::ComboBox::from_id_salt("zeexap-sql-connection")
                .selected_text(selected)
                .width(210.0)
                .show_ui(ui, |ui| {
                    for connection in &view.connections {
                        let label = format!("{} - {}", connection.name, connection.endpoint());
                        let is_selected =
                            view.sql_connection_id.as_deref() == Some(connection.id.as_str());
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
                    .desired_width(160.0),
            );
        });

        ui.add_space(8.0);

        ui.horizontal(|ui| {
            if widgets::accent_button(ui, "Ejecutar").clicked() {
                actions.push(Action::RunSql);
            }

            if ui.button("Limpiar consulta").clicked() {
                view.sql_text.clear();
            }

            if ui.button("Recargar estructura").clicked() {
                actions.push(Action::RefreshSqlSchema);
            }

            if view.connections.is_empty() {
                widgets::muted(ui, "Agrega una conexion en la seccion Conexiones.");
            }
        });
    });
}

fn editor(ui: &mut egui::Ui, view: &mut AppView, height: f32) {
    widgets::card_sized(ui, height, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Consulta").size(16.0).strong());
            widgets::muted(ui, "Ctrl+Enter ejecuta");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                widgets::muted(ui, &format!("{} caracteres", view.sql_text.chars().count()));
            });
        });

        ui.add_space(6.0);

        egui::ScrollArea::vertical()
            .id_salt("zeexap-sql-editor")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut view.sql_text)
                        .code_editor()
                        .desired_rows(12)
                        .desired_width(f32::INFINITY)
                        .hint_text("SELECT * FROM clientes LIMIT 20;"),
                );
            });
    });
}

fn structure(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card_sized(ui, STRUCTURE_HEIGHT, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Estructura").size(15.0).strong());
            widgets::muted(ui, "toca una tabla o columna para insertarla");

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("Recargar").clicked() {
                    actions.push(Action::RefreshSqlSchema);
                }
            });
        });

        ui.add_space(4.0);

        let schema = match view.sql_schema.as_ref() {
            Some(schema) => schema.clone(),
            None => {
                widgets::muted(ui, "Sin estructura cargada: elige conexion y base de datos.");
                return;
            }
        };

        if schema.tables.is_empty() {
            widgets::muted(ui, &format!("La base {} no tiene tablas.", schema.database));
            return;
        }

        egui::ScrollArea::vertical()
            .id_salt("zeexap-sql-structure")
            .auto_shrink([false, false])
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

fn results(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>, height: f32) {
    widgets::card_sized(ui, height, |ui| {
        let summary = match view.sql_result.as_ref() {
            Some(result) => result.summary(),
            None => String::from("sin ejecutar"),
        };

        let can_export = view
            .sql_result
            .as_ref()
            .map(|result| result.is_table())
            .unwrap_or(false);

        ui.horizontal(|ui| {
            ui.label(RichText::new("Resultado").size(15.0).strong());
            widgets::muted(ui, &summary);

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(!view.sql_history.is_empty(), |ui| {
                    egui::ComboBox::from_id_salt("zeexap-sql-history")
                        .selected_text("Historial")
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            let history = view.sql_history.clone();
                            for entry in history {
                                if ui.selectable_label(false, truncate(&entry, 90)).clicked() {
                                    view.sql_text = entry;
                                }
                            }
                        });
                });

                ui.add_enabled_ui(can_export, |ui| {
                    if ui.button("Exportar CSV").clicked() {
                        actions.push(Action::ExportSqlCsv);
                    }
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

        if !result.is_table() {
            let color = match result.message.to_lowercase().contains("error") {
                true => theme::DANGER,
                false => theme::ACCENT,
            };
            widgets::notice_box(ui, &result.message, color);
            return;
        }

        table(ui, &result);
    });
}

fn table(ui: &mut egui::Ui, result: &QueryResult) {
    egui::ScrollArea::both()
        .id_salt("zeexap-sql-rows")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let widths = column_widths(result);

            egui::Grid::new("zeexap-sql-result")
                .striped(true)
                .spacing(egui::vec2(16.0, 6.0))
                .show(ui, |ui| {
                    for (index, column) in result.columns.iter().enumerate() {
                        let text = RichText::new(column).strong().size(12.0);
                        cell(ui, width(&widths, index), egui::Label::new(text).truncate());
                    }
                    ui.end_row();

                    for row in &result.rows {
                        for (index, cell_text) in row.iter().enumerate() {
                            let text = RichText::new(cell_text).monospace().size(11.5);
                            let response =
                                cell(ui, width(&widths, index), egui::Label::new(text).truncate());
                            response.on_hover_text(cell_text);
                        }
                        ui.end_row();
                    }
                });
        });
}

const MIN_COLUMN_WIDTH: f32 = 64.0;
const MAX_COLUMN_WIDTH: f32 = 280.0;
const CHAR_WIDTH: f32 = 7.2;
const CELL_HEIGHT: f32 = 18.0;

fn cell(ui: &mut egui::Ui, width: f32, label: egui::Label) -> egui::Response {
    ui.allocate_ui_with_layout(
        egui::vec2(width, CELL_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| ui.add(label),
    )
    .inner
}

fn column_widths(result: &QueryResult) -> Vec<f32> {
    let mut widths: Vec<f32> = result
        .columns
        .iter()
        .map(|column| column.chars().count() as f32)
        .collect();

    if widths.is_empty() {
        return widths;
    }

    for row in &result.rows {
        for (index, cell) in row.iter().enumerate() {
            if index >= widths.len() {
                break;
            }

            widths[index] = widths[index].max(cell.chars().count() as f32);
        }
    }

    widths
        .into_iter()
        .map(|chars| (chars * CHAR_WIDTH + 20.0).clamp(MIN_COLUMN_WIDTH, MAX_COLUMN_WIDTH))
        .collect()
}

fn width(widths: &[f32], index: usize) -> f32 {
    widths.get(index).copied().unwrap_or(MIN_COLUMN_WIDTH)
}

fn insert_name(sql: &mut String, name: &str) {
    if !sql.is_empty() && !sql.ends_with(' ') {
        sql.push(' ');
    }

    sql.push_str(name);
}

fn truncate(value: &str, limit: usize) -> String {
    let single_line: String = value.split_whitespace().collect::<Vec<&str>>().join(" ");
    if single_line.chars().count() <= limit {
        return single_line;
    }

    let shortened: String = single_line.chars().take(limit).collect();
    format!("{shortened}...")
}


