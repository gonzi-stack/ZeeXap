use std::path::PathBuf;

use crate::identity::APP_NAME;

pub fn default_install_dir() -> PathBuf {
    let local_app_data = std::env::var_os("LOCALAPPDATA");

    match local_app_data {
        Some(value) => PathBuf::from(value).join("Programs").join(APP_NAME),
        None => PathBuf::from("C:\\Program Files").join(APP_NAME),
    }
}

pub fn install_dir() -> PathBuf {
    let env_path = std::env::var_os("ZEEXAP_INSTALL_DIR");

    match env_path {
        Some(value) => PathBuf::from(value),
        None => default_install_dir(),
    }
}

pub fn setup_log() -> PathBuf {
    std::env::temp_dir().join("zeexap-setup.log")
}
