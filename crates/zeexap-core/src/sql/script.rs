use std::path::PathBuf;

use crate::connections::Connection;
use crate::error::{Result, ZeexapError};
use crate::fsutil;
use crate::layout::StackLayout;
use crate::platform;

use super::{QueryResult, SchemaInfo, TableInfo};

const QUERY_SCRIPT: &str = r#"<?php
mysqli_report(MYSQLI_REPORT_OFF);
$host = $argv[1];
$port = (int) $argv[2];
$user = $argv[3];
$password = $argv[4];
$database = $argv[5];
$sql = $argv[6];
$limit = (int) $argv[7];

$started = microtime(true);
$link = @new mysqli($host, $user, $password, $database, $port);
if ($link->connect_errno) {
    fwrite(STDERR, $link->connect_error);
    exit(1);
}

if (!$link->multi_query($sql)) {
    fwrite(STDERR, $link->error);
    exit(2);
}

$result = ["columns" => [], "rows" => [], "affected" => 0, "message" => "", "truncated" => false];
$affected = 0;

do {
    $handle = @$link->store_result();
    if ($handle instanceof mysqli_result && $handle->field_count > 0) {
        $result["columns"] = [];
        $result["rows"] = [];
        $result["truncated"] = false;

        foreach ($handle->fetch_fields() as $field) {
            $result["columns"][] = $field->name;
        }

        while ($row = $handle->fetch_row()) {
            if (count($result["rows"]) >= $limit) {
                $result["truncated"] = true;
                break;
            }

            $result["rows"][] = array_map(static function ($value) {
                if ($value === null) {
                    return "NULL";
                }
                if (is_string($value) && strlen($value) > 400) {
                    return substr($value, 0, 400) . "...";
                }
                return (string) $value;
            }, $row);
        }

        $handle->free();
        $result["message"] = "Consulta ejecutada";
    } else {
        $affected += $link->affected_rows;
    }
} while (@$link->more_results() && @$link->next_result());

$result["affected"] = $affected;
if ($result["columns"] === []) {
    $result["message"] = $affected > 0 ? "Sentencia aplicada" : "Sin cambios";
}

$result["elapsed_ms"] = (int) round((microtime(true) - $started) * 1000);
echo json_encode($result);
"#;

const SCHEMA_SCRIPT: &str = r#"<?php
mysqli_report(MYSQLI_REPORT_OFF);
$host = $argv[1];
$port = (int) $argv[2];
$user = $argv[3];
$password = $argv[4];
$database = $argv[5];

$link = @new mysqli($host, $user, $password, "", $port);
if ($link->connect_errno) {
    fwrite(STDERR, $link->connect_error);
    exit(1);
}

$result = ["database" => $database, "tables" => []];
$escaped = $link->real_escape_string($database);

$tables = $link->query("SELECT TABLE_NAME FROM information_schema.TABLES WHERE TABLE_SCHEMA = '" . $escaped . "' ORDER BY TABLE_NAME");
if (!$tables) {
    echo json_encode($result);
    exit(0);
}

while ($row = $tables->fetch_row()) {
    $result["tables"][] = ["name" => $row[0], "columns" => []];
}

$columns = $link->query("SELECT TABLE_NAME, COLUMN_NAME FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = '" . $escaped . "' ORDER BY ORDINAL_POSITION");
if ($columns) {
    while ($row = $columns->fetch_row()) {
        foreach ($result["tables"] as $index => $table) {
            if ($table["name"] !== $row[0]) {
                continue;
            }
            $result["tables"][$index]["columns"][] = $row[1];
        }
    }
}

echo json_encode($result);
"#;

pub fn run_query(
    stack: &StackLayout,
    connection: &Connection,
    password: &str,
    database: &str,
    sql: &str,
    limit: usize,
) -> Result<QueryResult> {
    let text = run_script(
        stack,
        QUERY_SCRIPT,
        &[
            connection.host.clone(),
            connection.port.to_string(),
            connection.user.clone(),
            password.to_string(),
            database.to_string(),
            sql.to_string(),
            limit.max(1).to_string(),
        ],
    )?;

    let parsed: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| ZeexapError::Config(format!("respuesta invalida: {error}")))?;

    Ok(QueryResult {
        columns: read_strings(&parsed["columns"]),
        rows: read_rows(&parsed["rows"]),
        affected: parsed["affected"].as_u64().unwrap_or(0),
        message: parsed["message"].as_str().unwrap_or_default().to_string(),
        truncated: parsed["truncated"].as_bool().unwrap_or(false),
        elapsed_ms: parsed["elapsed_ms"].as_u64().unwrap_or(0),
    })
}

pub fn load_schema(
    stack: &StackLayout,
    connection: &Connection,
    password: &str,
    database: &str,
) -> Result<SchemaInfo> {
    let text = run_script(
        stack,
        SCHEMA_SCRIPT,
        &[
            connection.host.clone(),
            connection.port.to_string(),
            connection.user.clone(),
            password.to_string(),
            database.to_string(),
        ],
    )?;

    let parsed: serde_json::Value = serde_json::from_str(&text)
        .map_err(|error| ZeexapError::Config(format!("respuesta invalida: {error}")))?;

    let tables = parsed["tables"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| TableInfo {
                    name: item["name"].as_str().unwrap_or_default().to_string(),
                    columns: read_strings(&item["columns"]),
                })
                .collect()
        })
        .unwrap_or_default();

    Ok(SchemaInfo {
        database: parsed["database"]
            .as_str()
            .unwrap_or(database)
            .to_string(),
        tables,
    })
}

fn run_script(stack: &StackLayout, script_text: &str, args: &[String]) -> Result<String> {
    let php = stack
        .php_cli()
        .ok_or_else(|| ZeexapError::ServiceUnavailable(String::from("no hay php de consola")))?;

    let workdir: PathBuf = std::env::temp_dir().join("zeexap-sql");
    fsutil::ensure_dir(&workdir)?;

    let script = workdir.join("query.php");
    fsutil::atomic_write(&script, script_text)?;

    let mut full_args = vec![script.display().to_string()];
    full_args.extend(args.iter().cloned());

    let output = platform::run_output(&php, &full_args, Some(&workdir))?;

    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }

    Err(ZeexapError::Config(
        String::from_utf8_lossy(&output.stderr).trim().to_string(),
    ))
}

fn read_strings(value: &serde_json::Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .map(|item| item.as_str().unwrap_or_default().to_string())
                .collect()
        })
        .unwrap_or_default()
}

fn read_rows(value: &serde_json::Value) -> Vec<Vec<String>> {
    value
        .as_array()
        .map(|items| items.iter().map(read_strings).collect())
        .unwrap_or_default()
}
