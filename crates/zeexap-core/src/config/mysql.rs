use std::path::Path;
use std::path::PathBuf;

use crate::error::Result;
use crate::fsutil;
use crate::layout::{AppPaths, StackLayout};

use super::{replace_tokens, to_unix, ServicePorts};

const TEMPLATE: &str = include_str!("../../templates/my.ini.tmpl");
const OVERRIDES: &str = include_str!("../../templates/my-overrides.tmpl");
const REDO_LOG_FILE: &str = "ib_logfile0";

pub fn render(paths: &AppPaths, stack: &StackLayout, ports: ServicePorts) -> Result<PathBuf> {
    let conf_dir = paths.conf_dir();
    fsutil::ensure_dir(&conf_dir)?;
    fsutil::ensure_dir(&stack.mysql_data)?;

    let log_dir = paths.logs_dir();
    fsutil::ensure_dir(&log_dir)?;
    fsutil::ensure_dir(&paths.run_dir())?;

    let tmp_dir = paths.data().join("tmp");
    fsutil::ensure_dir(&tmp_dir)?;

    let configured = stack
        .mysql_config
        .as_ref()
        .and_then(|config| fsutil::read_text_optional(config));

    let base = match configured {
        Some(text) => text,
        None => base_template(stack, ports),
    };

    let overrides = replace_tokens(
        OVERRIDES,
        &[
            ("MYSQL_PORT", ports.mysql.to_string()),
            ("TMP_DIR", to_unix(&tmp_dir)),
            ("ERROR_LOG", to_unix(&log_dir.join("mysql-error.log"))),
            ("PID_FILE", to_unix(&paths.run_dir().join("mysql.pid"))),
            ("EXTRA_SETTINGS", extra_settings(&stack.mysql_data)),
        ],
    );

    let content = format!("{base}\n{overrides}");
    let target = conf_dir.join("my.ini");
    fsutil::atomic_write(&target, &content)?;
    Ok(target)
}

fn base_template(stack: &StackLayout, ports: ServicePorts) -> String {
    replace_tokens(
        TEMPLATE,
        &[
            ("MYSQL_ROOT", to_unix(&stack.mysql_root)),
            ("DATA_DIR", to_unix(&stack.mysql_data)),
            ("TMP_DIR", to_unix(&stack.mysql_data.join("tmp"))),
            ("MYSQL_PORT", ports.mysql.to_string()),
            ("ERROR_LOG", to_unix(&paths_error_log(stack))),
            ("PID_FILE", to_unix(&paths_pid_file(stack))),
        ],
    )
}

fn paths_error_log(stack: &StackLayout) -> PathBuf {
    stack.mysql_data.join("mysql-error.log")
}

fn paths_pid_file(stack: &StackLayout) -> PathBuf {
    stack.mysql_data.join("mysql.pid")
}

fn extra_settings(datadir: &Path) -> String {
    let log_file = datadir.join(REDO_LOG_FILE);
    let size = match std::fs::metadata(&log_file) {
        Ok(metadata) => metadata.len(),
        Err(_) => return String::new(),
    };

    if size == 0 {
        return String::new();
    }

    format!("innodb_log_file_size={size}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_settings_without_redo_log_is_empty() {
        let dir = std::env::temp_dir().join("zeexap-myini-empty");
        let _ = fsutil::remove_if_exists(&dir);
        let _ = fsutil::ensure_dir(&dir);

        assert!(extra_settings(&dir).is_empty());

        let _ = fsutil::remove_if_exists(&dir);
    }

    #[test]
    fn extra_settings_matches_existing_redo_log() {
        let dir = std::env::temp_dir().join("zeexap-myini-redo");
        let _ = fsutil::remove_if_exists(&dir);
        let _ = fsutil::ensure_dir(&dir);
        let _ = fsutil::write_file(&dir.join(REDO_LOG_FILE), &[0u8; 1024]);

        assert_eq!(extra_settings(&dir), "innodb_log_file_size=1024");

        let _ = fsutil::remove_if_exists(&dir);
    }
}
