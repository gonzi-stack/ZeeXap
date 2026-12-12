use crate::error::Result;
use crate::layout::StackLayout;

pub mod complete;
pub mod script;

use crate::connections::Connection;

#[derive(Clone, Debug, Default)]
pub struct QueryResult {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub affected: u64,
    pub message: String,
    pub truncated: bool,
    pub elapsed_ms: u64,
}

impl QueryResult {
    pub fn is_table(&self) -> bool {
        !self.columns.is_empty()
    }

    pub fn summary(&self) -> String {
        let mut parts = Vec::new();

        if self.is_table() {
            parts.push(format!("{} fila(s)", self.rows.len()));
        }

        if self.affected > 0 {
            parts.push(format!("{} afectada(s)", self.affected));
        }

        parts.push(format!("{} ms", self.elapsed_ms));

        if self.truncated {
            parts.push(String::from("resultado recortado"));
        }

        parts.join(" - ")
    }

    pub fn to_csv(&self) -> String {
        let mut text = String::new();
        text.push_str(&self.columns.join(","));
        text.push('\n');

        for row in &self.rows {
            let cells: Vec<String> = row.iter().map(|cell| escape_csv(cell)).collect();
            text.push_str(&cells.join(","));
            text.push('\n');
        }

        text
    }
}

fn escape_csv(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') {
        return format!("\"{}\"", value.replace('"', "\"\""));
    }

    value.to_string()
}

#[derive(Clone, Debug, Default)]
pub struct TableInfo {
    pub name: String,
    pub columns: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct SchemaInfo {
    pub database: String,
    pub tables: Vec<TableInfo>,
}

pub fn execute(
    stack: &StackLayout,
    connection: &Connection,
    password: &str,
    database: &str,
    sql: &str,
    limit: usize,
) -> Result<QueryResult> {
    script::run_query(stack, connection, password, database, sql, limit)
}

pub fn schema(
    stack: &StackLayout,
    connection: &Connection,
    password: &str,
    database: &str,
) -> Result<SchemaInfo> {
    script::load_schema(stack, connection, password, database)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_escapes_special_characters() {
        let result = QueryResult {
            columns: vec![String::from("nombre"), String::from("nota")],
            rows: vec![vec![
                String::from("Gonza, el dev"),
                String::from("dice \"hola\""),
            ]],
            ..QueryResult::default()
        };

        let csv = result.to_csv();
        assert!(csv.starts_with("nombre,nota\n"));
        assert!(csv.contains("\"Gonza, el dev\""));
        assert!(csv.contains("\"dice \"\"hola\"\"\""));
    }

    #[test]
    fn summary_reports_rows_and_time() {
        let result = QueryResult {
            columns: vec![String::from("id")],
            rows: vec![vec![String::from("1")], vec![String::from("2")]],
            elapsed_ms: 12,
            ..QueryResult::default()
        };

        let summary = result.summary();
        assert!(summary.contains("2 fila"));
        assert!(summary.contains("12 ms"));
    }
}
