use eframe::egui::{self, RichText};

use crate::state::AppView;
use crate::ui::{sql_complete, widgets};

const HEADER_HEIGHT: f32 = 74.0;
const LINE_HEIGHT: f32 = 18.0;
const MIN_LINES: usize = 4;
const MAX_LINES: usize = 16;

pub const COLLAPSED_HEIGHT: f32 = 76.0;

pub fn height(view: &AppView, budget: f32) -> f32 {
    if view.sql_editor.collapsed {
        return COLLAPSED_HEIGHT;
    }

    let lines = line_count(&view.sql_text).clamp(MIN_LINES, MAX_LINES);
    let wanted = HEADER_HEIGHT + lines as f32 * LINE_HEIGHT;
    let floor = HEADER_HEIGHT + 40.0;

    wanted.min(budget).max(floor)
}

pub fn draw(ui: &mut egui::Ui, view: &mut AppView, height: f32) {
    widgets::card_sized(ui, height, |ui| {
        header(ui, view);

        if view.sql_editor.collapsed {
            widgets::muted(ui, &preview(&view.sql_text));
            return;
        }

        ui.add_space(6.0);

        let pending = sql_complete::detect(
            &view.sql_text,
            view.sql_editor.cursor,
            view.sql_schema.as_ref(),
        );
        let open = pending.is_some() && view.sql_editor.focused && !view.sql_editor.hidden;
        let jump = apply_key(ui, view, pending.as_ref(), open);

        let rows = line_count(&view.sql_text).clamp(MIN_LINES, MAX_LINES);
        let output = egui::ScrollArea::vertical()
            .id_salt("zeexap-sql-editor")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::TextEdit::multiline(&mut view.sql_text)
                    .code_editor()
                    .desired_rows(rows)
                    .desired_width(f32::INFINITY)
                    .hint_text("SELECT * FROM clientes LIMIT 20;")
                    .show(ui)
            })
            .inner;

        view.sql_editor.focused = output.response.has_focus();
        store_cursor(ui, view, &output, jump);
        show_completion(ui, view, &output);
    });
}

fn header(ui: &mut egui::Ui, view: &mut AppView) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Consulta").size(16.0).strong());
        widgets::muted(ui, "Ctrl+Enter ejecuta, Tab completa");

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let label = match view.sql_editor.collapsed {
                true => "Desplegar",
                false => "Plegar",
            };

            if ui.button(label).clicked() {
                view.sql_editor.collapsed = !view.sql_editor.collapsed;
            }

            widgets::muted(ui, &format!("{} caracteres", view.sql_text.chars().count()));
        });
    });
}

fn line_count(text: &str) -> usize {
    text.lines().count().max(1)
}

fn preview(text: &str) -> String {
    let first_line = text.lines().next().unwrap_or("").trim();

    if first_line.is_empty() {
        return String::from("La consulta esta plegada y se conserva tal cual.");
    }

    truncate(first_line, 110)
}

fn truncate(value: &str, limit: usize) -> String {
    let single_line: String = value.split_whitespace().collect::<Vec<&str>>().join(" ");
    if single_line.chars().count() <= limit {
        return single_line;
    }

    let shortened: String = single_line.chars().take(limit).collect();
    format!("{shortened}...")
}

fn store_cursor(
    ui: &egui::Ui,
    view: &mut AppView,
    output: &egui::text_edit::TextEditOutput,
    jump: Option<usize>,
) {
    let mut state = output.state.clone();

    if let Some(target) = jump {
        let cursor = egui::text::CCursor::new(target);
        state
            .cursor
            .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
        state.store(ui.ctx(), output.response.id);
        view.sql_editor.cursor = target;
        view.sql_editor.hidden = true;
        return;
    }

    if let Some(range) = output.cursor_range {
        view.sql_editor.cursor = range.primary.index.0;
    }
}

fn show_completion(
    ui: &mut egui::Ui,
    view: &mut AppView,
    output: &egui::text_edit::TextEditOutput,
) {
    let completion = match sql_complete::detect(
        &view.sql_text,
        view.sql_editor.cursor,
        view.sql_schema.as_ref(),
    ) {
        Some(completion) => completion,
        None => {
            view.sql_editor.prefix.clear();
            view.sql_editor.popup_open = false;
            return;
        }
    };

    if completion.prefix != view.sql_editor.prefix {
        view.sql_editor.prefix = completion.prefix.clone();
        view.sql_editor.selected = 0;
        view.sql_editor.hidden = false;
    }

    let visible = !view.sql_editor.hidden
        && (view.sql_editor.focused || output.response.has_focus() || view.sql_editor.popup_open);

    if !visible {
        view.sql_editor.popup_open = false;
        return;
    }

    let caret = output
        .galley
        .pos_from_cursor(egui::text::CCursor::new(view.sql_editor.cursor));
    let anchor = output.galley_pos + caret.left_bottom().to_vec2();

    let result = sql_complete::popup(ui.ctx(), anchor, &completion, view.sql_editor.selected);
    view.sql_editor.popup_open = true;

    if let Some(index) = result.chosen {
        accept(ui, view, output, &completion, index);
        return;
    }

    if clicked_outside(ui, result.rect) {
        view.sql_editor.popup_open = false;
    }
}

fn clicked_outside(ui: &egui::Ui, rect: egui::Rect) -> bool {
    let pointer = match ui.ctx().pointer_latest_pos() {
        Some(position) => position,
        None => return false,
    };

    if rect.contains(pointer) {
        return false;
    }

    ui.input(|input| input.pointer.any_click())
}

fn accept(
    ui: &egui::Ui,
    view: &mut AppView,
    output: &egui::text_edit::TextEditOutput,
    completion: &sql_complete::Completion,
    index: usize,
) {
    let choice = match completion.items.get(index) {
        Some(choice) => choice.clone(),
        None => return,
    };

    let target = sql_complete::apply(&mut view.sql_text, completion, &choice);
    let cursor = egui::text::CCursor::new(target);
    let mut state = output.state.clone();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(cursor)));
    state.store(ui.ctx(), output.response.id);
    output.response.request_focus();

    view.sql_editor.cursor = target;
    view.sql_editor.hidden = true;
    view.sql_editor.popup_open = false;
    view.sql_editor.focused = true;
    view.sql_editor.collapsed = false;
}

enum CompletionKey {
    Accept,
    Next,
    Previous,
    Dismiss,
}

fn apply_key(
    ui: &mut egui::Ui,
    view: &mut AppView,
    completion: Option<&sql_complete::Completion>,
    open: bool,
) -> Option<usize> {
    if !open {
        return None;
    }

    let completion = completion?;
    let key = read_key(ui)?;

    match key {
        CompletionKey::Accept => {
            let index = view.sql_editor.selected.min(completion.items.len() - 1);
            let choice = completion.items[index].clone();
            Some(sql_complete::apply(&mut view.sql_text, completion, &choice))
        }
        CompletionKey::Next => {
            view.sql_editor.selected = (view.sql_editor.selected + 1) % completion.items.len();
            None
        }
        CompletionKey::Previous => {
            let last = completion.items.len() - 1;
            view.sql_editor.selected = match view.sql_editor.selected {
                0 => last,
                value => value - 1,
            };
            None
        }
        CompletionKey::Dismiss => {
            view.sql_editor.hidden = true;
            None
        }
    }
}

fn read_key(ui: &mut egui::Ui) -> Option<CompletionKey> {
    ui.input_mut(|input| {
        let none = egui::Modifiers::NONE;

        if input.consume_key(none, egui::Key::Tab) {
            return Some(CompletionKey::Accept);
        }

        if input.consume_key(none, egui::Key::ArrowDown) {
            return Some(CompletionKey::Next);
        }

        if input.consume_key(none, egui::Key::ArrowUp) {
            return Some(CompletionKey::Previous);
        }

        if input.consume_key(none, egui::Key::Escape) {
            return Some(CompletionKey::Dismiss);
        }

        None
    })
}
