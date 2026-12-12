use super::SchemaInfo;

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

#[derive(Clone, Debug)]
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

pub fn suggestions(prefix: &str, schema: Option<&SchemaInfo>) -> Vec<String> {
    let mut items = collect(prefix, schema);
    items.truncate(MAX_ITEMS);
    items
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sql::TableInfo;

    fn schema() -> SchemaInfo {
        SchemaInfo {
            database: String::from("tonitrus"),
            tables: vec![TableInfo {
                name: String::from("clientes"),
                columns: vec![String::from("id"), String::from("cliente_id")],
            }],
        }
    }

    #[test]
    fn suggests_keywords_for_prefix() {
        let completion = detect("DESC", 4, None).expect("sugerencias");
        assert!(completion.items.contains(&String::from("DESCRIBE")));
        assert_eq!(completion.start, 0);
    }

    #[test]
    fn includes_tables_and_columns() {
        let schema = schema();
        let items = suggestions("cli", Some(&schema));
        assert!(items.contains(&String::from("clientes")));
        assert!(items.contains(&String::from("cliente_id")));
    }

    #[test]
    fn ignores_empty_prefix() {
        assert!(detect("select ", 7, None).is_none());
    }

    #[test]
    fn applies_completion_and_moves_cursor() {
        let mut text = String::from("DESC");
        let completion = detect(&text, 4, None).expect("sugerencias");
        let cursor = apply(&mut text, &completion, "DESCRIBE");
        assert_eq!(text, "DESCRIBE");
        assert_eq!(cursor, 8);
    }
}
