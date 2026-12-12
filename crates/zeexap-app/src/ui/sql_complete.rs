use eframe::egui::{self, RichText};
use zeexap_core::sql::SchemaInfo;

pub const KEYWORDS: &[&str] = &[
    "ADD",
    "AFTER",
    "ALL",
    "ALTER",
    "AND",
    "AS",
    "ASC",
    "AUTO_INCREMENT",
    "AVG",
    "BEGIN",
    "BETWEEN",
    "BY",
    "CASE",
    "CAST",
    "CHANGE",
    "CHARSET",
    "COLLATE",
    "COLUMNS",
    "COMMIT",
    "CONCAT",
    "COUNT",
    "CREATE",
    "CROSS",
    "DATABASES",
    "DATE",
    "DATETIME",
    "DECIMAL",
    "DEFAULT",
    "DELETE",
    "DESC",
    "DESCRIBE",
    "DISTINCT",
    "DROP",
    "ELSE",
    "END",
    "ENGINE",
    "EXISTS",
    "EXPLAIN",
    "FOREIGN",
    "FROM",
    "FULL",
    "FUNCTION",
    "GROUP",
    "HAVING",
    "IF",
    "IN",
    "INDEX",
    "INDEXES",
    "INNER",
    "INSERT",
    "INT",
    "INTO",
    "IS",
    "JOIN",
    "KEY",
    "LEFT",
    "LIKE",
    "LIMIT",
    "MAX",
    "MIN",
    "MODIFY",
    "NOT",
    "NOW",
    "NULL",
    "OFFSET",
    "ON",
    "OR",
    "ORDER",
    "OUTER",
    "PRIMARY",
    "PROCEDURE",
    "REFERENCES",
    "RENAME",
    "REPLACE",
    "RIGHT",
    "ROLLBACK",
    "SELECT",
    "SET",
    "SHOW",
    "START",
    "SUM",
    "TABLES",
    "TEXT",
    "THEN",
    "TRANSACTION",
    "TRIGGER",
    "TRUNCATE",
    "UNION",
    "UNIQUE",
    "UPDATE",
    "USE",
    "VALUES",
    "VARCHAR",
    "VIEW",
    "WHEN",
    "WHERE",
];

const MAX_ITEMS: usize = 8;
const VISIBLE_ITEMS: usize = 5;
const POPUP_WIDTH: f32 = 230.0;
const POPUP_HEIGHT: f32 = 190.0;

pub struct Completion {
    pub start: usize,
    pub cursor: usize,
    pub prefix: String,
    pub items: Vec<String>,
}

pub fn detect(text: &str, cursor: usize, schema: Option<&SchemaInfo>) -> Option<Completion> {
    let chars: Vec<char> = text.chars().collect();
    let cursor = cursor.min(chars.len());
    let start = word_start(&chars, cursor);
    let prefix: String = chars[start..cursor].iter().collect();

    if prefix.is_empty() {
        return None;
    }

    let mut items = collect(&prefix, schema);
    if items.is_empty() {
        return None;
    }

    items.truncate(MAX_ITEMS);
    Some(Completion {
        start,
        cursor,
        prefix,
        items,
    })
}

pub fn apply(text: &mut String, completion: &Completion, choice: &str) -> usize {
    let mut chars: Vec<char> = text.chars().collect();
    let end = completion.cursor.min(chars.len());
    let start = completion.start.min(end);
    let replacement: Vec<char> = choice.chars().collect();

    chars.splice(start..end, replacement.iter().copied());
    *text = chars.into_iter().collect();
    start + replacement.len()
}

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

fn word_start(chars: &[char], cursor: usize) -> usize {
    let mut start = cursor;

    while start > 0 && is_word_char(chars[start - 1]) {
        start -= 1;
    }

    start
}

fn is_word_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_' || character == '.'
}

fn collect(prefix: &str, schema: Option<&SchemaInfo>) -> Vec<String> {
    let needle = prefix.to_uppercase();
    let lower = prefix.to_lowercase();
    let mut items: Vec<String> = Vec::new();

    for keyword in KEYWORDS {
        if !keyword.starts_with(&needle) || keyword == &needle {
            continue;
        }

        push_unique(&mut items, (*keyword).to_string());
    }

    let schema = match schema {
        Some(schema) => schema,
        None => return items,
    };

    for table in &schema.tables {
        if table.name.to_lowercase().starts_with(&lower) {
            push_unique(&mut items, table.name.clone());
        }
    }

    for table in &schema.tables {
        for column in &table.columns {
            if !column.to_lowercase().starts_with(&lower) {
                continue;
            }

            push_unique(&mut items, column.clone());
        }
    }

    items
}

fn push_unique(items: &mut Vec<String>, candidate: String) {
    if items.contains(&candidate) {
        return;
    }

    items.push(candidate);
}
