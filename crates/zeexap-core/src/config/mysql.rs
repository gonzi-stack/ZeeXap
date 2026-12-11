use std::path::PathBuf;

use crate::error::Result;
use crate::fsutil;
use crate::layout::{AppPaths, StackLayout};

use super::{replace_tokens, to_unix, ServicePorts};

const TEMPLATE: &str = include_str!("../../templates/my.ini.tmpl");

pub fn render(paths: &AppPaths, stack: &StackLayout, ports: ServicePorts) -> Result<PathBuf> {
    let conf_dir = paths.conf_dir();
    fsutil::ensure_dir(&conf_dir)?;
    fsutil::ensure_dir(&stack.mysql_data)?;

    let log_dir = paths.logs_dir();
    fsutil::ensure_dir(&log_dir)?;
    fsutil::ensure_dir(&paths.run_dir())?;

    let tmp_dir = paths.data().join("tmp");
    fsutil::ensure_dir(&tmp_dir)?;

    let content = replace_tokens(
        TEMPLATE,
        &[
            ("MYSQL_ROOT", to_unix(&stack.mysql_root)),
            ("DATA_DIR", to_unix(&stack.mysql_data)),
            ("TMP_DIR", to_unix(&tmp_dir)),
            ("MYSQL_PORT", ports.mysql.to_string()),
            ("ERROR_LOG", to_unix(&log_dir.join("mysql-error.log"))),
            ("PID_FILE", to_unix(&paths.run_dir().join("mysql.pid"))),
        ],
    );

    let target = conf_dir.join("my.ini");
    fsutil::atomic_write(&target, &content)?;
    Ok(target)
}
