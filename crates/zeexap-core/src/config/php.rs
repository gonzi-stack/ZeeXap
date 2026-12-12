use std::path::PathBuf;

use crate::error::Result;
use crate::fsutil;
use crate::layout::{AppPaths, StackLayout};

use super::{replace_tokens, to_unix, ServicePorts};

const FALLBACK_BASE: &str = include_str!("../../templates/php.ini.tmpl");
const OVERRIDES: &str = include_str!("../../templates/php-overrides.tmpl");

pub fn render(paths: &AppPaths, stack: &StackLayout, ports: ServicePorts) -> Result<PathBuf> {
    let conf_dir = paths.conf_dir();
    fsutil::ensure_dir(&conf_dir)?;

    let log_dir = paths.logs_dir();
    fsutil::ensure_dir(&log_dir)?;

    let extension_dir = stack
        .php_exe
        .as_ref()
        .and_then(|exe| exe.parent())
        .map(|dir| dir.join("ext"))
        .unwrap_or_else(|| PathBuf::from("ext"));

    let base = match stack.php_ini_effective() {
        Some(path) => {
            fsutil::read_text_optional(&path).unwrap_or_else(|| FALLBACK_BASE.to_string())
        }
        None => FALLBACK_BASE.to_string(),
    };

    let upload_dir = paths.data().join("tmp");
    fsutil::ensure_dir(&upload_dir)?;

    let overrides = replace_tokens(
        OVERRIDES,
        &[
            ("EXTENSION_DIR", to_unix(&extension_dir)),
            ("ERROR_LOG", to_unix(&log_dir.join("php-error.log"))),
            ("MYSQL_PORT", ports.mysql.to_string()),
            ("UPLOAD_DIR", to_unix(&upload_dir)),
        ],
    );

    let content = format!("{base}\n{overrides}");
    let target = conf_dir.join("php.ini");
    fsutil::atomic_write(&target, &content)?;
    Ok(target)
}
