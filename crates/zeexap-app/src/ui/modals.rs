use eframe::egui::{self, RichText};

use crate::state::{Action, AppView, Confirm};
use crate::theme;
use crate::ui::widgets;

pub fn busy(ui: &mut egui::Ui, view: &AppView) {
    let message = match view.busy.as_ref() {
        Some(message) => message,
        None => return,
    };

    egui::Frame::new()
        .fill(theme::ACCENT.gamma_multiply(0.18))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(RichText::new(message).size(12.5));
            });
        });
    ui.add_space(6.0);
}

pub fn confirm(ui: &mut egui::Ui, confirm: &Confirm, actions: &mut Vec<Action>) {
    let description = describe(confirm);

    widgets::card(ui, |ui| {
        ui.label(RichText::new(description.title).size(18.0).strong());
        ui.add_space(6.0);
        ui.label(RichText::new(description.body).size(13.0));
        ui.add_space(12.0);

        ui.horizontal(|ui| {
            let accept = egui::Button::new(
                RichText::new(description.accept).color(egui::Color32::WHITE).strong(),
            )
            .fill(match description.danger {
                true => theme::DANGER,
                false => theme::ACCENT,
            })
            .min_size(egui::vec2(170.0, 32.0));

            if ui.add(accept).clicked() {
                actions.push(Action::ConfirmAccept);
            }

            if ui
                .add_sized([140.0, 32.0], egui::Button::new("Cancelar"))
                .clicked()
            {
                actions.push(Action::CancelConfirm);
            }
        });
    });

    if description.project_link {
        ui.add_space(8.0);
        if ui.link("Abrir la pagina oficial de phpMyAdmin").clicked() {
            actions.push(Action::OpenPhpMyAdminProject);
        }
    }
}

pub fn toast(ui: &mut egui::Ui, view: &AppView) {
    let toast = match view.toast.as_ref() {
        Some(toast) => toast,
        None => return,
    };

    ui.add_space(10.0);
    widgets::notice_box(
        ui,
        &toast.notice.text,
        theme::notice_color(toast.notice.level),
    );
}

struct Description {
    title: &'static str,
    body: String,
    accept: &'static str,
    danger: bool,
    project_link: bool,
}

fn describe(confirm: &Confirm) -> Description {
    match confirm {
        Confirm::RestoreBackup { label, .. } => Description {
            title: "Restaurar respaldo",
            body: format!(
                "Se reemplazaran los datos actuales de la base de datos por el contenido de {label}. Los servicios se detendran durante el proceso."
            ),
            accept: "Restaurar ahora",
            danger: true,
            project_link: false,
        },
        Confirm::DeleteBackup { label, .. } => Description {
            title: "Eliminar respaldo",
            body: format!("El archivo {label} se borrara de forma permanente."),
            accept: "Eliminar",
            danger: true,
            project_link: false,
        },
        Confirm::InstallPhpMyAdmin => Description {
            title: "Instalar phpMyAdmin",
            body: String::from(
                "Se descargara la ultima version oficial en la carpeta raiz de la pila. Requiere conexion a internet.",
            ),
            accept: "Descargar e instalar",
            danger: false,
            project_link: true,
        },
        Confirm::StopAll => Description {
            title: "Detener todos los servicios",
            body: String::from(
                "Apache, la base de datos y PHP dejaran de responder. Los datos ya guardados no se pierden. Los procesos que zeexap no inicio, como los de XAMPP, se dejan intactos.",
            ),
            accept: "Detener todo",
            danger: true,
            project_link: false,
        },
        Confirm::CloseWithServices => Description {
            title: "Cerrar el panel",
            body: String::from(
                "Hay servicios activos. Al cerrar la ventana seguiran funcionando en segundo plano; vuelve a abrir zeexap para controlarlos o usa Salir para detenerlos.",
            ),
            accept: "Cerrar panel",
            danger: false,
            project_link: false,
        },
        Confirm::ExitAll => Description {
            title: "Salir y detener todo",
            body: String::from(
                "Se detendran los servicios que zeexap inicio y la aplicacion se cerrara. Los procesos de otras instalaciones, como XAMPP, siguen activos.",
            ),
            accept: "Salir",
            danger: true,
            project_link: false,
        },
    }
}
