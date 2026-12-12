use eframe::egui::{self, RichText};

pub use zeexap_core::sql::complete::{apply, detect, Completion};

const VISIBLE_ITEMS: usize = 5;
const POPUP_WIDTH: f32 = 230.0;
const POPUP_HEIGHT: f32 = 190.0;

pub struct PopupResult {
    pub chosen: Option<usize>,
    pub rect: egui::Rect,
}

pub fn popup(
    ctx: &egui::Context,
    anchor: egui::Pos2,
    completion: &Completion,
    selected: usize,
) -> PopupResult {
    let mut chosen = None;

    let response = egui::Area::new(egui::Id::unique("zeexap-sql-completion"))
        .order(egui::Order::Foreground)
        .fixed_pos(anchor)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(POPUP_WIDTH);

                if completion.items.len() <= VISIBLE_ITEMS {
                    chosen = list(ui, &completion.items, selected);
                    return;
                }

                chosen = egui::ScrollArea::vertical()
                    .id_salt("zeexap-sql-completion-list")
                    .max_height(POPUP_HEIGHT)
                    .show(ui, |ui| list(ui, &completion.items, selected))
                    .inner;
            });
        });

    PopupResult {
        chosen,
        rect: response.response.rect,
    }
}

fn list(ui: &mut egui::Ui, items: &[String], selected: usize) -> Option<usize> {
    let mut chosen = None;

    for (index, item) in items.iter().enumerate() {
        let label = RichText::new(item).size(13.0);
        if ui.selectable_label(index == selected, label).clicked() {
            chosen = Some(index);
        }
    }

    chosen
}
