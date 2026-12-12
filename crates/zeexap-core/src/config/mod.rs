pub mod apache;
pub mod mysql;
pub mod php;

use std::path::PathBuf;

use crate::error::Result;
use crate::layout::{AppPaths, StackLayout};

#[derive(Clone, Copy, Debug)]
pub struct ServicePorts {
    pub http: u16,
    pub mysql: u16,
    pub php: u16,
}

#[derive(Clone, Debug)]
pub struct RenderedConfigs {
    pub httpd_conf: PathBuf,
    pub my_ini: PathBuf,
    pub php_ini: PathBuf,
}

pub fn render_all(
    paths: &AppPaths,
    stack: &StackLayout,
    ports: ServicePorts,
) -> Result<RenderedConfigs> {
    Ok(RenderedConfigs {
        httpd_conf: apache::render(paths, stack, ports)?,
        my_ini: mysql::render(paths, stack, ports)?,
        php_ini: php::render(paths, stack, ports)?,
    })
}

pub fn replace_tokens(template: &str, values: &[(&str, String)]) -> String {
    let mut output = template.to_string();
    for (token, value) in values {
        let needle = format!("{{{{{token}}}}}");
        output = output.replace(&needle, value);
    }

    output
}

pub fn to_unix(path: &std::path::Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

pub fn to_native(path: &std::path::Path) -> String {
    path.to_string_lossy().replace('/', "\\")
}
