use std::path::{Path, PathBuf};

use crate::config::RenderedConfigs;
use crate::error::{Result, ZeexapError};
use crate::fsutil;
use crate::layout::{AppPaths, StackLayout};
use crate::platform;
use crate::process::SpawnSpec;
use crate::service::ServiceId;

const MYSQL_DEFAULT_PASSWORD_HINT: &str = "usuario root sin contrasena";

pub fn mysql_data_ready(data_dir: &Path) -> bool {
    if data_dir.join("mysql").is_dir() {
        return true;
    }

    if data_dir.join("ibdata1").is_file() {
        return true;
    }

    data_dir.join("aria_log_control").is_file()
}

pub fn initialize_mysql(stack: &StackLayout) -> Result<()> {
    if mysql_data_ready(&stack.mysql_data) {
        return Ok(());
    }

    if !fsutil::is_dir_empty(&stack.mysql_data) {
        return Err(ZeexapError::Config(format!(
            "la carpeta de datos {} tiene contenido incompleto; usa Reparacion para reconstruirla",
            stack.mysql_data.display()
        )));
    }

    fsutil::ensure_dir(&stack.mysql_data)?;

    let datadir_arg = format!("--datadir={}", stack.mysql_data.display());
    let basedir_arg = format!("--basedir={}", stack.mysql_root.display());

    let output = match stack.mysql_install.as_ref() {
        Some(install) => {
            let args = vec![datadir_arg.clone()];
            platform::run_output(install, &args, Some(&stack.mysql_root))?
        }
        None => {
            let args = vec![
                String::from("--initialize-insecure"),
                datadir_arg,
                basedir_arg,
            ];
            platform::run_output(&stack.mysql_exe, &args, Some(&stack.mysql_root))?
        }
    };

    if output.status.success() {
        return Ok(());
    }

    let details = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(ZeexapError::Config(format!(
        "no se pudo inicializar el motor de base de datos ({MYSQL_DEFAULT_PASSWORD_HINT}): {details}"
    )))
}

pub fn build_spec(
    id: ServiceId,
    stack: &StackLayout,
    port: u16,
    configs: &RenderedConfigs,
    paths: &AppPaths,
) -> Result<SpawnSpec> {
    let log_file = paths.logs_dir().join(format!("{}.log", id.slug()));

    match id {
        ServiceId::Apache => Ok(SpawnSpec {
            exe: stack.apache_exe.clone(),
            args: vec![
                String::from("-f"),
                configs.httpd_conf.display().to_string(),
            ],
            workdir: stack.apache_root.clone(),
            log_file,
        }),
        ServiceId::Mysql => Ok(SpawnSpec {
            exe: stack.mysql_exe.clone(),
            args: mysql_args(&configs.my_ini, port),
            workdir: stack.mysql_root.clone(),
            log_file,
        }),
        ServiceId::Php => {
            let exe = match stack.php_exe.as_ref() {
                Some(exe) => exe.clone(),
                None => {
                    return Err(ZeexapError::ServiceUnavailable(String::from(
                        "PHP no esta instalado en la pila detectada",
                    )))
                }
            };

            Ok(SpawnSpec {
                exe: exe.clone(),
                args: vec![
                    String::from("-c"),
                    configs.php_ini.display().to_string(),
                    String::from("-b"),
                    format!("127.0.0.1:{port}"),
                ],
                workdir: exe.parent().map(Path::to_path_buf).unwrap_or_else(|| stack.root.clone()),
                log_file,
            })
        }
        ServiceId::FileZilla => auxiliary_spec(
            stack.filezilla_exe.as_ref(),
            "FileZilla",
            Vec::new(),
            log_file,
        ),
        ServiceId::Mercury => auxiliary_spec(
            stack.mercury_exe.as_ref(),
            "Mercury",
            Vec::new(),
            log_file,
        ),
        ServiceId::Tomcat => tomcat_spec(stack, log_file),
    }
}

fn auxiliary_spec(
    exe: Option<&PathBuf>,
    label: &str,
    args: Vec<String>,
    log_file: PathBuf,
) -> Result<SpawnSpec> {
    let exe = match exe {
        Some(exe) => exe.clone(),
        None => {
            return Err(ZeexapError::ServiceUnavailable(format!(
                "{label} no esta instalado en la pila detectada"
            )))
        }
    };

    let workdir = exe.parent().map(Path::to_path_buf).unwrap_or_default();

    Ok(SpawnSpec {
        exe,
        args,
        workdir,
        log_file,
    })
}

fn tomcat_spec(stack: &StackLayout, log_file: PathBuf) -> Result<SpawnSpec> {
    let launcher = match stack.tomcat_exe.as_ref() {
        Some(path) => path.clone(),
        None => {
            return Err(ZeexapError::ServiceUnavailable(String::from(
                "Tomcat no esta instalado en la pila detectada",
            )))
        }
    };

    let workdir = match launcher.parent() {
        Some(dir) => dir.to_path_buf(),
        None => stack.root.clone(),
    };

    let is_script = launcher
        .extension()
        .map(|ext| {
            let text = ext.to_string_lossy().to_lowercase();
            text == "bat" || text == "sh"
        })
        .unwrap_or(false);

    if !is_script {
        return Ok(SpawnSpec {
            exe: launcher,
            args: Vec::new(),
            workdir,
            log_file,
        });
    }

    let script = match launcher.file_name() {
        Some(name) => name.to_string_lossy().to_string(),
        None => {
            return Err(ZeexapError::ServiceUnavailable(String::from(
                "el lanzador de Tomcat no tiene nombre de archivo",
            )))
        }
    };

    Ok(SpawnSpec {
        exe: PathBuf::from("cmd"),
        args: vec![String::from("/c"), script],
        workdir,
        log_file,
    })
}

pub fn mysql_args(my_ini: &Path, port: u16) -> Vec<String> {
    let mut args = vec![
        format!("--defaults-file={}", my_ini.display()),
        format!("--port={port}"),
    ];

    #[cfg(windows)]
    args.push(String::from("--console"));

    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_data_dir_is_not_ready() {
        let dir = std::env::temp_dir().join("zeexap-mysql-ready-empty");
        let _ = fsutil::ensure_dir(&dir);
        assert!(!mysql_data_ready(&dir));
        let _ = fsutil::remove_if_exists(&dir);
    }

    #[test]
    fn system_schema_marks_ready() {
        let dir = std::env::temp_dir().join("zeexap-mysql-ready-full");
        let _ = fsutil::ensure_dir(&dir.join("mysql"));
        assert!(mysql_data_ready(&dir));
        let _ = fsutil::remove_if_exists(&dir);
    }
}
