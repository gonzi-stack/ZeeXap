use std::path::Path;
use std::process::Output;

use crate::error::{Result, ZeexapError};
use crate::platform;

use super::Profile;

const CONNECT_TIMEOUT_SECONDS: u32 = 15;

pub fn run(profile: &Profile, command: &str) -> Result<Output> {
    let mut args = base_options(profile);
    args.push(target(profile));
    args.push(String::from("--"));
    args.push(command.to_string());

    platform::run_output(Path::new("ssh"), &args, None)
}

pub fn run_script(profile: &Profile, script: &Path) -> Result<Output> {
    let mut args = base_options(profile);
    args.push(target(profile));
    args.push(String::from("--"));
    args.push(String::from("sh -s"));

    platform::run_with_stdin(Path::new("ssh"), &args, script)
}

pub fn run_checked(profile: &Profile, command: &str) -> Result<String> {
    let output = run(profile, command)?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }

    Err(ZeexapError::Network(format!(
        "el servidor rechazo el comando: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

pub fn upload(profile: &Profile, local: &Path, remote: &str, recursive: bool) -> Result<()> {
    let mut args = base_options(profile);
    args.insert(0, String::from("-P"));
    args.insert(1, profile.ssh_port.to_string());

    if recursive {
        args.insert(0, String::from("-r"));
    }

    if let Some(key) = profile.key_argument() {
        let key_flag = vec![String::from("-i"), key];
        let mut merged = key_flag;
        merged.extend(args);
        args = merged;
    }

    args.push(local.display().to_string());
    args.push(format!("{}:{}", target(profile), remote));

    let output = platform::run_output(Path::new("scp"), &args, None)?;
    if output.status.success() {
        return Ok(());
    }

    Err(ZeexapError::Network(format!(
        "no pude copiar {}: {}",
        local.display(),
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

pub fn test(profile: &Profile) -> Result<String> {
    let output = run(profile, "echo zeexap-ok && uname -srm")?;
    if !output.status.success() {
        return Err(ZeexapError::Network(hint(
            &String::from_utf8_lossy(&output.stderr),
        )));
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn base_options(profile: &Profile) -> Vec<String> {
    let mut args = vec![
        String::from("-o"),
        String::from("BatchMode=yes"),
        String::from("-o"),
        String::from("StrictHostKeyChecking=accept-new"),
        String::from("-o"),
        format!("ConnectTimeout={CONNECT_TIMEOUT_SECONDS}"),
        String::from("-p"),
        profile.ssh_port.to_string(),
    ];

    if let Some(key) = profile.key_argument() {
        args.push(String::from("-i"));
        args.push(key);
    }

    args
}

fn target(profile: &Profile) -> String {
    format!("{}@{}", profile.user, profile.host)
}

fn hint(stderr: &str) -> String {
    let text = stderr.trim();
    let lower = text.to_lowercase();

    if lower.contains("host key verification failed") {
        return String::from(
            "el servidor no esta en tus hosts conocidos: conectate una vez con ssh desde una terminal para aceptar su huella",
        );
    }

    if lower.contains("permission denied") {
        return String::from("el servidor rechazo la llave; revisa la ruta y los permisos");
    }

    if lower.contains("could not resolve") || lower.contains("name or service not known") {
        return String::from("no pude resolver el nombre del servidor; revisa el host");
    }

    if text.is_empty() {
        return String::from("la conexion SSH fallo sin mensaje del servidor");
    }

    format!("conexion SSH fallida: {text}")
}
