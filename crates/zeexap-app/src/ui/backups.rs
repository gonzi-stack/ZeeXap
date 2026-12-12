use eframe::egui::{self, RichText};

use crate::state::{Action, AppView, Confirm};
use crate::theme;
use crate::ui::widgets;

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    schedule_card(ui, view, actions);
    ui.add_space(12.0);
    list_card(ui, view, actions);
}

fn schedule_card(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Respaldos automaticos").size(17.0).strong());
        widgets::muted(
            ui,
            "Se guardan comprimidos en la carpeta de datos de zeexap y se purgan los mas antiguos.",
        );
        ui.add_space(8.0);

        if ui
            .checkbox(
                &mut view.draft.auto_backup_enabled,
                "Crear respaldos automaticos",
            )
            .changed()
        {
            view.settings_dirty = true;
            actions.push(Action::SaveSettings);
        }

        ui.add_enabled_ui(view.draft.auto_backup_enabled, |ui| {
            ui.horizontal(|ui| {
                widgets::field_label(ui, "Cada");
                let changed = ui
                    .add(
                        egui::DragValue::new(&mut view.draft.auto_backup_interval_minutes)
                            .range(5..=20160)
                            .suffix(" min"),
                    )
                    .changed();
                widgets::muted(
                    ui,
                    &format!(
                        "({})",
                        zeexap_core::schedule::humanize_minutes(
                            view.draft.auto_backup_interval_minutes
                        )
                    ),
                );
                if changed {
                    view.settings_dirty = true;
                }
            });

            ui.horizontal(|ui| {
                widgets::field_label(ui, "Conservar");
                let changed = ui
                    .add(
                        egui::DragValue::new(&mut view.draft.auto_backup_keep)
                            .range(1..=60)
                            .suffix(" copias"),
                    )
                    .changed();
                if changed {
                    view.settings_dirty = true;
                }
            });

            if ui
                .checkbox(
                    &mut view.draft.auto_backup_include_htdocs,
                    "Incluir tambien la carpeta htdocs",
                )
                .changed()
            {
                view.settings_dirty = true;
            }
        });

        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if widgets::accent_button(ui, "Crear respaldo ahora").clicked() {
                actions.push(Action::CreateBackup);
            }

            if view.settings_dirty && ui.button("Guardar cambios").clicked() {
                actions.push(Action::SaveSettings);
            }

            if ui.button("Actualizar lista").clicked() {
                actions.push(Action::Refresh);
            }
        });

        ui.add_space(6.0);
        widgets::muted(ui, &last_backup_hint(view));
    });
}

fn last_backup_hint(view: &AppView) -> String {
    let last = match view.backups.first() {
        Some(backup) => backup,
        None => return String::from("Todavia no hay respaldos guardados."),
    };

    format!(
        "Ultimo respaldo: {} ({})",
        last.display_date(),
        last.display_size()
    )
}

fn list_card(ui: &mut egui::Ui, view: &mut AppView, actions: &mut Vec<Action>) {
    widgets::card(ui, |ui| {
        ui.label(RichText::new("Respaldos disponibles").size(17.0).strong());
        widgets::muted(
            ui,
            "Restaurar reemplaza los datos actuales del motor de base de datos.",
        );
        ui.add_space(8.0);

        if view.backups.is_empty() {
            widgets::notice_box(
                ui,
                "Sin respaldos. Crea el primero con el boton de arriba.",
                theme::WARN,
            );
            return;
        }

        egui::ScrollArea::vertical()
            .max_height(360.0)
            .auto_shrink([false, true])
            .show(ui, |ui| {
                for backup in &view.backups {
                    egui::Frame::new()
                        .fill(ui.visuals().faint_bg_color)
                        .corner_radius(8)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&backup.file_name).size(13.0).strong());
                                    widgets::muted(
                                        ui,
                                        &format!(
                                            "{} - {} - {}",
                                            backup.display_date(),
                                            backup.display_size(),
                                            backup.display_kind()
                                        ),
                                    );
                                });

                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.button("Eliminar").clicked() {
                                            actions.push(Action::RequestConfirm(
                                                Confirm::DeleteBackup {
                                                    path: backup.path.clone(),
                                                    label: backup.file_name.clone(),
                                                },
                                            ));
                                        }

                                        if ui.button("Restaurar").clicked() {
                                            actions.push(Action::RequestConfirm(
                                                Confirm::RestoreBackup {
                                                    path: backup.path.clone(),
                                                    label: backup.file_name.clone(),
                                                },
                                            ));
                                        }
                                    },
                                );
                            });
                        });
                    ui.add_space(6.0);
                }
            });
    });
}
