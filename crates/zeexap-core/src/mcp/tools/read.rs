use std::path::Path;

use serde_json::{json, Value};

use crate::fsutil;
use crate::sql::complete;
use crate::sql::{SchemaInfo, TableInfo};

use super::super::state::Bridge;
use super::{arg_str, arg_usize, lock};

const MAX_CONSOLE: usize = 40;
const MAX_LOG_LINES: usize = 80;

pub(super) fn estado(bridge: &Bridge) -> Result<String, String> {
    let shared = lock(bridge);
    let state = &shared.state;

    let services = state
        .services
        .iter()
        .map(|service| {
            json!({
                "servicio": service.id,
                "estado": service.state,
                "puerto": service.port,
                "url": service.url,
            })
        })
        .collect::<Vec<Value>>();

    let console = state
        .console
        .iter()
        .rev()
        .take(12)
        .map(|line| line.render())
        .collect::<Vec<String>>()
        .into_iter()
        .rev()
        .collect::<Vec<String>>();

    let value = json!({
        "version": state.app_version,
        "pestana": state.tab,
        "ocupado": state.busy,
        "pila": state.stack_root,
        "htdocs": state.htdocs,
        "phpmyadmin": state.phpmyadmin_url,
        "sitio": state.site_url,
        "base_de_datos": state.database,
        "consulta": state.sql_text,
        "servicios": services,
        "consola": console,
        "vps": {
            "host": state.deploy.host,
            "usuario": state.deploy.user,
            "carpeta": state.deploy.remote_dir,
            "detectados": state.deploy.detected,
        }
    });

    serde_json::to_string_pretty(&value).map_err(|error| error.to_string())
}

pub(super) fn consola(bridge: &Bridge, args: &Value) -> Result<String, String> {
    let limit = arg_usize(args, "limite")
        .unwrap_or(MAX_CONSOLE)
        .min(MAX_CONSOLE);
    let shared = lock(bridge);

    let lines: Vec<String> = shared
        .state
        .console
        .iter()
        .rev()
        .take(limit)
        .map(|line| line.render())
        .collect::<Vec<String>>()
        .into_iter()
        .rev()
        .collect();

    match lines.is_empty() {
        true => Ok(String::from("La consola esta vacia")),
        false => Ok(lines.join("\n")),
    }
}

pub(super) fn registro(bridge: &Bridge, data_dir: &Path, args: &Value) -> Result<String, String> {
    let service = arg_str(args, "servicio").ok_or_else(|| String::from("falta el servicio"))?;
    let limit = arg_usize(args, "limite")
        .unwrap_or(MAX_LOG_LINES)
        .min(MAX_LOG_LINES);

    let path = {
        let shared = lock(bridge);
        shared.state.log_path(&service)
    };

    let path = path.unwrap_or_else(|| {
        let slug = service.to_lowercase();
        data_dir
            .join("logs")
            .join(format!("{slug}.log"))
            .display()
            .to_string()
    });

    let lines = fsutil::tail_lines(Path::new(&path), limit);
    if lines.is_empty() {
        return Ok(format!(
            "El registro de {service} esta vacio o no existe ({path})"
        ));
    }

    Ok(format!("{path}\n{}", lines.join("\n")))
}

pub(super) fn leer(bridge: &Bridge, args: &Value) -> Result<String, String> {
    let field = arg_str(args, "campo").ok_or_else(|| String::from("falta el campo"))?;
    let shared = lock(bridge);
    let state = &shared.state;

    let value = match field.to_lowercase().as_str() {
        "consulta" => json!(state.sql_text),
        "base" => json!(state.database),
        "resultado" => json!(state.sql_result),
        "informe_vps" => json!(state.deploy.report_sections),
        "detectados" => json!(state.deploy.detected),
        "archivos_vps" => json!(state.deploy.files),
        "comparacion" => json!(state.deploy.compare),
        other => return Err(format!("campo desconocido: {other}")),
    };

    serde_json::to_string_pretty(&value).map_err(|error| error.to_string())
}

pub(super) fn sugerencias(bridge: &Bridge, args: &Value) -> Result<String, String> {
    let text = arg_str(args, "texto").ok_or_else(|| String::from("falta el texto"))?;
    let cursor = arg_usize(args, "cursor").unwrap_or(text.chars().count());

    let schema = {
        let shared = lock(bridge);
        build_schema(&shared.state.schema)
    };

    let items = match complete::detect(&text, cursor, schema.as_ref()) {
        Some(completion) => completion.items,
        None => Vec::new(),
    };

    serde_json::to_string_pretty(&json!({ "sugerencias": items }))
        .map_err(|error| error.to_string())
}

fn build_schema(tables: &[(String, Vec<String>)]) -> Option<SchemaInfo> {
    if tables.is_empty() {
        return None;
    }

    Some(SchemaInfo {
        database: String::new(),
        tables: tables
            .iter()
            .map(|(name, columns)| TableInfo {
                name: name.clone(),
                columns: columns.clone(),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn bridge() -> Bridge {
        let (sender, _receiver) = channel();
        super::super::super::state::bridge(sender, "0.1.0")
    }

    #[test]
    fn sugerencias_use_sql_keywords() {
        let bridge = bridge();
        let args = json!({ "texto": "DESC" });
        let text = sugerencias(&bridge, &args).expect("sugerencias");
        assert!(text.contains("DESCRIBE"));
    }

    #[test]
    fn consola_says_empty_when_no_lines() {
        let bridge = bridge();
        let text = consola(&bridge, &json!({})).expect("consola");
        assert!(text.contains("vacia"));
    }
}
