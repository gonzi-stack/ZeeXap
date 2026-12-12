mod actions;
mod read;
mod vps;

use std::path::Path;
use std::sync::MutexGuard;

use serde_json::{json, Value};

use super::state::{Bridge, McpShared};

pub fn definitions() -> Value {
    json!([
        {
            "name": "estado",
            "description": "Resumen de zeexap: servicios, puertos, URLs, carpeta de la pila, pestana activa y ultimas lineas de la consola.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "consola",
            "description": "Ultimas lineas de la consola de zeexap (salida en vivo de los servicios).",
            "inputSchema": {
                "type": "object",
                "properties": { "limite": { "type": "number", "description": "Cuantas lineas devolver (maximo 40)" } }
            }
        },
        {
            "name": "registro",
            "description": "Ultimas lineas del archivo de registro .txt de un servicio (apache, mysql, filezilla, mercury, tomcat).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "servicio": { "type": "string" },
                    "limite": { "type": "number" }
                },
                "required": ["servicio"]
            }
        },
        {
            "name": "servicio",
            "description": "Inicia, detiene o reinicia un servicio (apache, mysql, filezilla, mercury, tomcat).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "servicio": { "type": "string" },
                    "accion": { "type": "string", "enum": ["iniciar", "detener", "reiniciar"] }
                },
                "required": ["servicio", "accion"]
            }
        },
        {
            "name": "accion",
            "description": "Ejecuta una accion de zeexap: respaldo, reparar, phpmyadmin, abrir_sitio, detectar_vps, instalar_pila, conectar_vps, comparar, ejecutar_sql, limpiar_consulta, guardar_ajustes, guardar_perfil.",
            "inputSchema": {
                "type": "object",
                "properties": { "nombre": { "type": "string" } },
                "required": ["nombre"]
            }
        },
        {
            "name": "pestana",
            "description": "Cambia la pestana visible: panel, consola, registros, respaldos, reparacion, conexiones, despliegue, ajustes, sql.",
            "inputSchema": {
                "type": "object",
                "properties": { "nombre": { "type": "string" } },
                "required": ["nombre"]
            }
        },
        {
            "name": "escribir",
            "description": "Escribe en un campo de la interfaz. Campos: sql_text, sql_database, deploy_host, deploy_user, deploy_port, deploy_key, deploy_remote_dir, deploy_domain, deploy_web_port, server_browse_dir, deploy_databases.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "campo": { "type": "string" },
                    "valor": { "type": "string" }
                },
                "required": ["campo", "valor"]
            }
        },
        {
            "name": "leer",
            "description": "Lee un valor de la interfaz: consulta, base, resultado, informe_vps, detectados, archivos_vps, comparacion.",
            "inputSchema": {
                "type": "object",
                "properties": { "campo": { "type": "string" } },
                "required": ["campo"]
            }
        },
        {
            "name": "sugerencias",
            "description": "Autocompletado de SQL: devuelve palabras clave, tablas y columnas que empiezan con el prefijo del cursor.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "texto": { "type": "string" },
                    "cursor": { "type": "number", "description": "Posicion del cursor en caracteres (por defecto el final)" }
                },
                "required": ["texto"]
            }
        },
        {
            "name": "vps_archivos",
            "description": "Lista los archivos y carpetas de una carpeta del VPS conectado.",
            "inputSchema": {
                "type": "object",
                "properties": { "ruta": { "type": "string" } }
            }
        },
        {
            "name": "vps_comparar",
            "description": "Compara el htdocs local con una carpeta del VPS y devuelve que archivos son nuevos, modificados o solo existen en el servidor. No sube nada.",
            "inputSchema": {
                "type": "object",
                "properties": { "carpeta": { "type": "string" } }
            }
        }
    ])
}

pub fn call(bridge: &Bridge, data_dir: &Path, name: &str, args: &Value) -> Result<String, String> {
    match name {
        "estado" => read::estado(bridge),
        "consola" => read::consola(bridge, args),
        "registro" => read::registro(bridge, data_dir, args),
        "leer" => read::leer(bridge, args),
        "sugerencias" => read::sugerencias(bridge, args),
        "servicio" => actions::servicio(bridge, args),
        "accion" => actions::accion(bridge, args),
        "pestana" => actions::pestana(bridge, args),
        "escribir" => actions::escribir(bridge, args),
        "vps_archivos" => vps::archivos(bridge, data_dir, args),
        "vps_comparar" => vps::comparar(bridge, data_dir, args),
        _ => Err(format!("herramienta desconocida: {name}")),
    }
}

pub(super) fn lock(bridge: &Bridge) -> MutexGuard<'_, McpShared> {
    match bridge.lock() {
        Ok(shared) => shared,
        Err(poisoned) => poisoned.into_inner(),
    }
}

pub(super) fn arg_str(args: &Value, key: &str) -> Option<String> {
    let value = args.get(key)?;

    if let Some(text) = value.as_str() {
        return Some(text.to_string());
    }

    if value.is_number() || value.is_boolean() {
        return Some(value.to_string());
    }

    None
}

pub(super) fn arg_usize(args: &Value, key: &str) -> Option<usize> {
    args.get(key)?.as_u64().map(|value| value as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    fn bridge() -> Bridge {
        let (sender, _receiver) = channel();
        super::super::state::bridge(sender, "0.1.0")
    }

    #[test]
    fn lists_all_tools() {
        let tools = definitions();
        let names = tools
            .as_array()
            .expect("lista")
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect::<Vec<&str>>();

        assert_eq!(names.len(), 11);
        assert!(names.contains(&"estado"));
        assert!(names.contains(&"vps_comparar"));
    }

    #[test]
    fn unknown_tool_fails() {
        let bridge = bridge();
        let error = call(&bridge, Path::new("."), "no-existe", &json!({}));
        assert!(error.is_err());
    }
}
