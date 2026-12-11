use std::path::Path;

use crate::archive;
use crate::error::{Result, ZeexapError};
use crate::fsutil;
use crate::layout::StackLayout;

pub fn restore_data_files(stack: &StackLayout, backup: &Path) -> Result<()> {
    let staging = fsutil::sibling_with_suffix(&stack.mysql_data, ".restore");
    let _ = fsutil::remove_if_exists(&staging);
    fsutil::ensure_dir(&staging)?;

    archive::extract(backup, &staging, false)?;
    let incoming = staging.join("data");
    if !incoming.is_dir() {
        let _ = fsutil::remove_if_exists(&staging);
        return Err(ZeexapError::Backup(String::from(
            "el respaldo no contiene la carpeta data",
        )));
    }

    let suffix = format!(".antes-{}", chrono::Local::now().format("%Y%m%d-%H%M%S"));
    let previous = fsutil::sibling_with_suffix(&stack.mysql_data, &suffix);

    fsutil::move_tree(&stack.mysql_data, &previous)?;
    fsutil::move_tree(&incoming, &stack.mysql_data)?;
    let _ = fsutil::remove_if_exists(&staging);
    Ok(())
}

pub fn restore_htdocs(backup: &Path, staging: &Path, stack: &StackLayout) -> Result<()> {
    let _ = fsutil::remove_if_exists(staging);
    fsutil::ensure_dir(staging)?;
    archive::extract(backup, staging, false)?;

    let incoming = staging.join("htdocs");
    if !incoming.is_dir() {
        let _ = fsutil::remove_if_exists(staging);
        return Ok(());
    }

    let suffix = format!(".antes-{}", chrono::Local::now().format("%Y%m%d-%H%M%S"));
    let previous = fsutil::sibling_with_suffix(&stack.htdocs, &suffix);

    fsutil::move_tree(&stack.htdocs, &previous)?;
    fsutil::move_tree(&incoming, &stack.htdocs)?;
    let _ = fsutil::remove_if_exists(staging);
    Ok(())
}
