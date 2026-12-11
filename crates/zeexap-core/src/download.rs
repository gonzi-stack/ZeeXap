use std::path::Path;

use crate::error::{Result, ZeexapError};
use crate::fsutil;
use crate::platform;

const DOWNLOAD_TIMEOUT_SECONDS: u32 = 900;

pub fn fetch_file(url: &str, destination: &Path) -> Result<()> {
    if let Some(parent) = destination.parent() {
        fsutil::ensure_dir(parent)?;
    }

    match fetch_with_curl(url, destination) {
        Ok(()) => Ok(()),
        Err(curl_error) => fetch_with_powershell(url, destination).map_err(|fallback| {
            ZeexapError::Network(format!("{curl_error} / {fallback}"))
        }),
    }
}

fn fetch_with_curl(url: &str, destination: &Path) -> Result<()> {
    let args = vec![
        String::from("-f"),
        String::from("-L"),
        String::from("--silent"),
        String::from("--show-error"),
        String::from("--max-time"),
        DOWNLOAD_TIMEOUT_SECONDS.to_string(),
        String::from("-o"),
        destination.display().to_string(),
        url.to_string(),
    ];

    let output = platform::run_output(Path::new("curl"), &args, None)?;
    if output.status.success() && file_has_content(destination) {
        return Ok(());
    }

    Err(ZeexapError::Network(
        String::from_utf8_lossy(&output.stderr).trim().to_string(),
    ))
}

fn fetch_with_powershell(url: &str, destination: &Path) -> Result<()> {
    let script = format!(
        "$ProgressPreference='SilentlyContinue'; Invoke-WebRequest -UseBasicParsing -Uri '{}' -OutFile '{}'",
        url,
        destination.display()
    );

    let args = vec![
        String::from("-NoProfile"),
        String::from("-NonInteractive"),
        String::from("-Command"),
        script,
    ];

    let output = platform::run_output(Path::new("powershell"), &args, None)?;
    if output.status.success() && file_has_content(destination) {
        return Ok(());
    }

    Err(ZeexapError::Network(
        String::from_utf8_lossy(&output.stderr).trim().to_string(),
    ))
}

fn file_has_content(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|metadata| metadata.len() > 0)
        .unwrap_or(false)
}
