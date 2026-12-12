use std::path::Path;

use serde_json::{json, Value};

use crate::deploy::files;
use crate::deploy::Profile;

use super::super::state::{AgentState, Bridge};
use super::{arg_str, lock};

pub(super) fn archivos(bridge: &Bridge, data_dir: &Path, args: &Value) -> Result<String, String> {
    let profile = load_profile(bridge, data_dir)?;
    let dir = arg_str(args, "ruta")
        .or_else(|| {
            let shared = lock(bridge);
            Some(shared.state.deploy.browse_dir.clone())
        })
        .unwrap_or_else(|| String::from("/var/www/html"));

    let entries = files::list_remote(&profile, &dir).map_err(|error| error.to_string())?;
    let listing = entries
        .iter()
        .map(|entry| {
            json!({
                "ruta": entry.path,
                "tipo": match entry.is_dir { true => "carpeta", false => "archivo" },
                "bytes": entry.size,
            })
        })
        .collect::<Vec<Value>>();

    serde_json::to_string_pretty(&json!({ "carpeta": dir, "entradas": listing }))
        .map_err(|error| error.to_string())
}

pub(super) fn comparar(bridge: &Bridge, data_dir: &Path, args: &Value) -> Result<String, String> {
    let profile = load_profile(bridge, data_dir)?;

    let (remote, local) = {
        let shared = lock(bridge);
        let remote =
            arg_str(args, "carpeta").unwrap_or_else(|| shared.state.deploy.browse_dir.clone());
        let local = shared
            .state
            .htdocs
            .clone()
            .ok_or_else(|| String::from("no hay htdocs detectado"))?;
        (remote, local)
    };

    let report =
        files::compare(&profile, Path::new(&local), &remote).map_err(|error| error.to_string())?;

    let changes = report
        .changes
        .iter()
        .filter(|change| change.kind != files::ChangeKind::Igual)
        .take(120)
        .map(|change| {
            json!({
                "ruta": change.path,
                "cambio": change.kind.label(),
                "marca": change.kind.marker(),
                "bytes_local": change.local_size,
                "bytes_servidor": change.remote_size,
            })
        })
        .collect::<Vec<Value>>();

    serde_json::to_string_pretty(&json!({
        "local": report.local_root,
        "servidor": report.remote_root,
        "resumen": report.summary(),
        "nuevos": report.added,
        "modificados": report.modified,
        "solo_en_servidor": report.removed,
        "iguales": report.same,
        "cambios": changes,
    }))
    .map_err(|error| error.to_string())
}

pub(super) fn profile_from(state: &AgentState) -> Profile {
    let mut profile = Profile {
        name: state.deploy.host.clone(),
        host: state.deploy.host.clone(),
        ssh_port: state.deploy.port,
        user: state.deploy.user.clone(),
        key_path: state.deploy.key_path.clone(),
        remote_dir: state.deploy.remote_dir.clone(),
        domain: state.deploy.domain.clone(),
        web_port: state.deploy.web_port,
        ..Profile::default()
    };

    profile.normalize();
    profile
}

fn load_profile(bridge: &Bridge, data_dir: &Path) -> Result<Profile, String> {
    let stored = crate::deploy::load(&crate::deploy::store_path(data_dir));
    if stored.is_ready() {
        return Ok(stored);
    }

    let shared = lock(bridge);
    let profile = profile_from(&shared.state);

    if !profile.is_ready() {
        return Err(String::from(
            "todavia no hay un VPS configurado en Despliegue",
        ));
    }

    Ok(profile)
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
    fn without_profile_the_vps_tools_fail() {
        let bridge = bridge();
        let shared = lock(&bridge);
        let profile = profile_from(&shared.state);
        drop(shared);

        assert!(!profile.is_ready());
    }
}
