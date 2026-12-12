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

pub fn start_menu_dir() -> Result<PathBuf, String> {
    let app_data =
        std::env::var_os("APPDATA").ok_or_else(|| String::from("no encontre APPDATA"))?;

    Ok(PathBuf::from(app_data)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs"))
}

pub fn desktop_dir() -> Result<PathBuf, String> {
    let profile =
        std::env::var_os("USERPROFILE").ok_or_else(|| String::from("no encontre USERPROFILE"))?;
    let plain = PathBuf::from(&profile).join("Desktop");

    if plain.is_dir() {
        return Ok(plain);
    }

    let onedrive = PathBuf::from(&profile).join("OneDrive").join("Desktop");

    match onedrive.is_dir() {
        true => Ok(onedrive),
        false => Ok(plain),
    }
}

pub fn setup_log() -> PathBuf {
    std::env::temp_dir().join("zeexap-setup.log")
}
