use serde_json::Value;

use crate::commands::{Command, SqlRequest, WorkerMessage};
use crate::service::ServiceId;

use super::super::state::{Bridge, UiAction};
use super::vps::profile_from;
use super::{arg_str, lock};

const WRITABLE_FIELDS: [&str; 11] = [
    "sql_text",
    "sql_database",
    "deploy_host",
    "deploy_user",
    "deploy_port",
    "deploy_key",
    "deploy_remote_dir",
    "deploy_domain",
    "deploy_web_port",
    "server_browse_dir",
    "deploy_databases",
];

pub(super) fn servicio(bridge: &Bridge, args: &Value) -> Result<String, String> {
    let name = arg_str(args, "servicio").ok_or_else(|| String::from("falta el servicio"))?;
    let action = arg_str(args, "accion").ok_or_else(|| String::from("falta la accion"))?;

    let id = ServiceId::from_slug(&name.to_lowercase())
        .ok_or_else(|| format!("servicio desconocido: {name}"))?;

    let command = match action.to_lowercase().as_str() {
        "iniciar" | "start" => Command::Start(id),
        "detener" | "stop" => Command::Stop(id),
        "reiniciar" | "restart" => Command::Restart(id),
        other => return Err(format!("accion desconocida: {other}")),
    };

    let shared = lock(bridge);
    shared
        .commands
        .send(WorkerMessage::Command(command))
        .map_err(|error| error.to_string())?;

    Ok(format!("Pedido enviado: {action} {}", id.label()))
}

pub(super) fn accion(bridge: &Bridge, args: &Value) -> Result<String, String> {
    let name = arg_str(args, "nombre").ok_or_else(|| String::from("falta el nombre"))?;
    let shared = lock(bridge);
    let state = &shared.state;

    let command = match name.to_lowercase().as_str() {
        "respaldo" => Some(Command::CreateBackup),
        "reparar" => Some(Command::RunRepair),
        "phpmyadmin" => Some(Command::OpenPhpMyAdmin),
        "abrir_sitio" => Some(Command::OpenSite),
        "detectar_vps" => Some(Command::DetectServers),
        "instalar_pila" => Some(Command::InstallStack),
        "conectar_vps" => Some(Command::InspectServer(Box::new(profile_from(state)))),
        "comparar" => Some(Command::CompareServer(state.deploy.browse_dir.clone())),
        "ejecutar_sql" => Some(Command::RunSql(Box::new(SqlRequest {
            connection_id: String::new(),
            database: state.database.clone(),
            sql: state.sql_text.clone(),
            password: String::new(),
            limit: 500,
        }))),
        _ => None,
    };

    if let Some(command) = command {
        shared
            .commands
            .send(WorkerMessage::Command(command))
            .map_err(|error| error.to_string())?;

        return Ok(format!("Accion encolada: {name}"));
    }

    let ui = match name.to_lowercase().as_str() {
        "limpiar_consulta" => UiAction::Run(String::from("limpiar_sql")),
        "guardar_ajustes" => UiAction::Run(String::from("guardar_ajustes")),
        "guardar_perfil" => UiAction::Run(String::from("guardar_perfil")),
        other => return Err(format!("accion desconocida: {other}")),
    };

    drop(shared);
    push_ui(bridge, ui)?;
    Ok(format!("Accion aplicada en la interfaz: {name}"))
}

pub(super) fn pestana(bridge: &Bridge, args: &Value) -> Result<String, String> {
    let name = arg_str(args, "nombre").ok_or_else(|| String::from("falta el nombre"))?;
    let normalized = match name.to_lowercase().as_str() {
        "panel" | "inicio" => "panel",
        "consola" => "consola",
        "registros" | "logs" => "registros",
        "respaldos" | "backups" => "respaldos",
        "reparacion" | "reparar" => "reparacion",
        "conexiones" => "conexiones",
        "despliegue" | "vps" => "despliegue",
        "ajustes" | "configuracion" => "ajustes",
        "sql" | "editor" => "sql",
        other => return Err(format!("pestana desconocida: {other}")),
    };

    push_ui(bridge, UiAction::SwitchTab(normalized.to_string()))?;
    Ok(format!("Pestana cambiada a {normalized}"))
}

pub(super) fn escribir(bridge: &Bridge, args: &Value) -> Result<String, String> {
    let field = arg_str(args, "campo").ok_or_else(|| String::from("falta el campo"))?;
    let value = arg_str(args, "valor").unwrap_or_default();

    if !WRITABLE_FIELDS.contains(&field.as_str()) {
        return Err(format!(
            "campo no editable: {field}. Usa uno de: {}",
            WRITABLE_FIELDS.join(", ")
        ));
    }

    push_ui(
        bridge,
        UiAction::SetField {
            field: field.clone(),
            value,
        },
    )?;

    Ok(format!("Campo {field} actualizado"))
}

fn push_ui(bridge: &Bridge, action: UiAction) -> Result<(), String> {
    let mut shared = lock(bridge);
    if shared.ui_actions.len() >= 32 {
        shared.ui_actions.remove(0);
    }

    shared.ui_actions.push(action);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::mpsc::channel;

    fn bridge() -> (Bridge, std::sync::mpsc::Receiver<WorkerMessage>) {
        let (sender, receiver) = channel();
        (
            super::super::super::state::bridge(sender, "0.1.0"),
            receiver,
        )
    }

    #[test]
    fn escribir_rejects_unknown_field() {
        let (bridge, _receiver) = bridge();
        let args = json!({ "campo": "password", "valor": "x" });
        assert!(escribir(&bridge, &args).is_err());
    }

    #[test]
    fn escribir_queues_ui_action() {
        let (bridge, _receiver) = bridge();
        let args = json!({ "campo": "sql_text", "valor": "SELECT 1;" });
        escribir(&bridge, &args).expect("escribir");

        let shared = lock(&bridge);
        assert_eq!(shared.ui_actions.len(), 1);
    }

    #[test]
    fn service_command_is_queued() {
        let (bridge, receiver) = bridge();
        let args = json!({ "servicio": "apache", "accion": "iniciar" });
        servicio(&bridge, &args).expect("servicio");

        match receiver.try_recv().expect("comando") {
            WorkerMessage::Command(Command::Start(id)) => assert_eq!(id, ServiceId::Apache),
            other => panic!("comando inesperado: {other:?}"),
        }
    }
}
