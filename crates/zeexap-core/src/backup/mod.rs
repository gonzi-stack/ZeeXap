use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::archive;
use crate::error::{Result, ZeexapError};
use crate::fsutil;
use crate::layout::StackLayout;
use crate::schedule;
use crate::service::ServiceId;
use crate::supervisor::Supervisor;
use crate::APP_VERSION;

mod dump;
mod files;

const MANIFEST_NAME: &str = "zeexap-backup.json";
const DUMP_NAME: &str = "database.sql";
const MAX_LIST: usize = 200;
const TEMP_DUMP: &str = ".zeexap-dump.sql";
const TEMP_MANIFEST: &str = ".zeexap-manifest.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BackupKind {
    Dump,
    DataFiles,
}

impl BackupKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dump => "Volcado SQL",
            Self::DataFiles => "Archivos de datos",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupManifest {
    pub created_at: String,
    pub app_version: String,
    pub kind: BackupKind,
    pub includes_htdocs: bool,
}

impl Default for BackupManifest {
    fn default() -> Self {
        Self {
            created_at: String::new(),
            app_version: APP_VERSION.to_string(),
            kind: BackupKind::DataFiles,
            includes_htdocs: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BackupInfo {
    pub path: PathBuf,
    pub file_name: String,
    pub size_bytes: u64,
    pub created_at: Option<DateTime<Utc>>,
    pub kind: BackupKind,
    pub includes_htdocs: bool,
}

impl BackupInfo {
    pub fn display_date(&self) -> String {
        match self.created_at {
            Some(stamp) => schedule::format_local(&stamp),
            None => String::from("sin fecha"),
        }
    }

    pub fn display_size(&self) -> String {
        let megabytes = self.size_bytes as f64 / (1024.0 * 1024.0);
        format!("{megabytes:.1} MB")
    }

    pub fn display_kind(&self) -> String {
        let extra = match self.includes_htdocs {
            true => " + htdocs",
            false => "",
        };
        format!("{}{extra}", self.kind.label())
    }
}

pub fn create(supervisor: &Supervisor, include_htdocs: bool) -> Result<BackupInfo> {
    let stack = supervisor.require_stack()?;
    let directory = supervisor.paths().backups_dir();
    fsutil::ensure_dir(&directory)?;

    let created = schedule::now();
    let stamp = format!("zeexap-{}.zip", created.format("%Y%m%d-%H%M%S"));
    let target = unique_target(&directory, &stamp);
    let file_name = target
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or(stamp);

    let (entries, kind) = collect_entries(supervisor, &stack, &directory, include_htdocs)?;
    let manifest = BackupManifest {
        created_at: created.to_rfc3339(),
        app_version: APP_VERSION.to_string(),
        kind,
        includes_htdocs: include_htdocs,
    };

    let manifest_path = directory.join(TEMP_MANIFEST);
    let manifest_text = serde_json::to_string_pretty(&manifest)
        .map_err(|error| ZeexapError::State(error.to_string()))?;
    fsutil::atomic_write(&manifest_path, &manifest_text)?;

    let mut all_entries = entries;
    all_entries.push((manifest_path, MANIFEST_NAME.to_string()));

    let result = archive::compress(&target, &all_entries);
    cleanup_temp(&directory);

    if let Err(error) = result {
        let _ = fsutil::remove_if_exists(&target);
        return Err(error);
    }

    let size_bytes = std::fs::metadata(&target)
        .map(|metadata| metadata.len())
        .unwrap_or(0);

    Ok(BackupInfo {
        path: target,
        file_name,
        size_bytes,
        created_at: Some(created),
        kind,
        includes_htdocs: include_htdocs,
    })
}

fn collect_entries(
    supervisor: &Supervisor,
    stack: &StackLayout,
    directory: &Path,
    include_htdocs: bool,
) -> Result<(Vec<(PathBuf, String)>, BackupKind)> {
    let mut entries = Vec::new();
    let databases = crate::schemas::user_databases(&stack.mysql_data);
    let mysql_running = supervisor
        .snapshot()
        .status(ServiceId::Mysql)
        .map(|status| status.state.is_running())
        .unwrap_or(false);

    let can_dump = mysql_running && stack.mysql_dump.is_some() && !databases.is_empty();
    let kind = match can_dump {
        true => {
            let dump_path = directory.join(TEMP_DUMP);
            let my_ini = supervisor.paths().conf_dir().join("my.ini");
            dump::dump_databases(stack, &my_ini, &dump_path, &databases)?;
            entries.push((dump_path, DUMP_NAME.to_string()));
            BackupKind::Dump
        }
        false => {
            entries.push((stack.mysql_data.clone(), String::from("data")));
            BackupKind::DataFiles
        }
    };

    if include_htdocs {
        entries.push((stack.htdocs.clone(), String::from("htdocs")));
    }

    Ok((entries, kind))
}

fn cleanup_temp(directory: &Path) {
    let _ = fsutil::remove_if_exists(&directory.join(TEMP_DUMP));
    let _ = fsutil::remove_if_exists(&directory.join(TEMP_MANIFEST));
}

fn unique_target(directory: &Path, file_name: &str) -> PathBuf {
    let stem = file_name.strip_suffix(".zip").unwrap_or(file_name);
    let mut candidate = directory.join(file_name);
    let mut index = 1;

    while candidate.exists() {
        candidate = directory.join(format!("{stem}-{index}.zip"));
        index += 1;
    }

    candidate
}

pub fn list(directory: &Path) -> Vec<BackupInfo> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };

    let mut backups: Vec<BackupInfo> = entries
        .flatten()
        .filter(|entry| {
            entry
                .path()
                .extension()
                .map(|ext| ext == "zip")
                .unwrap_or(false)
        })
        .filter_map(|entry| inspect(&entry.path()))
        .collect();

    backups.sort_by_key(|backup| std::cmp::Reverse(backup.created_at));
    backups.truncate(MAX_LIST);
    backups
}

fn inspect(path: &Path) -> Option<BackupInfo> {
    let metadata = std::fs::metadata(path).ok()?;
    let file_name = path.file_name()?.to_string_lossy().to_string();
    let manifest: Option<BackupManifest> = archive::read_manifest(path, MANIFEST_NAME).ok();

    let (created_at, kind, includes_htdocs) = match manifest {
        Some(manifest) => (
            schedule::parse_timestamp(&manifest.created_at),
            manifest.kind,
            manifest.includes_htdocs,
        ),
        None => (None, BackupKind::DataFiles, false),
    };

    Some(BackupInfo {
        path: path.to_path_buf(),
        file_name,
        size_bytes: metadata.len(),
        created_at,
        kind,
        includes_htdocs,
    })
}

pub fn restore(supervisor: &mut Supervisor, backup: &Path) -> Result<()> {
    if !backup.is_file() {
        return Err(ZeexapError::MissingPath(backup.to_path_buf()));
    }

    let stack = supervisor.require_stack()?;
    let manifest: BackupManifest = archive::read_manifest(backup, MANIFEST_NAME)?;
    let _ = supervisor.stop(ServiceId::Mysql);

    match manifest.kind {
        BackupKind::Dump => dump::restore_dump(supervisor, &stack, backup)?,
        BackupKind::DataFiles => files::restore_data_files(&stack, backup)?,
    }

    if manifest.includes_htdocs {
        let staging = backup.with_extension("htdocs-staging");
        files::restore_htdocs(backup, &staging, &stack)?;
    }

    Ok(())
}

pub fn dump_databases(
    stack: &StackLayout,
    my_ini: &Path,
    target: &Path,
    databases: &[String],
) -> Result<()> {
    dump::dump_databases(stack, my_ini, target, databases)
}

pub fn delete(backup: &Path) -> Result<()> {
    fsutil::remove_if_exists(backup)
}

pub fn prune(directory: &Path, keep: usize) -> Result<usize> {
    let backups = list(directory);
    if backups.len() <= keep {
        return Ok(0);
    }

    let mut removed = 0;
    for backup in backups.into_iter().skip(keep) {
        fsutil::remove_if_exists(&backup.path)?;
        removed += 1;
    }

    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_directory_lists_nothing() {
        let dir = std::env::temp_dir().join("zeexap-backup-empty");
        let _ = fsutil::remove_if_exists(&dir);
        let _ = fsutil::ensure_dir(&dir);
        assert!(list(&dir).is_empty());
        let _ = fsutil::remove_if_exists(&dir);
    }

    #[test]
    fn prune_with_fewer_files_does_nothing() {
        let dir = std::env::temp_dir().join("zeexap-backup-prune");
        let _ = fsutil::remove_if_exists(&dir);
        let _ = fsutil::ensure_dir(&dir);
        assert_eq!(prune(&dir, 3).expect("purga"), 0);
        let _ = fsutil::remove_if_exists(&dir);
    }

    #[test]
    fn unique_target_avoids_collisions() {
        let dir = std::env::temp_dir().join("zeexap-backup-unique");
        let _ = fsutil::remove_if_exists(&dir);
        let _ = fsutil::ensure_dir(&dir);
        let first = unique_target(&dir, "zeexap-20260101-000000.zip");
        let _ = fsutil::atomic_write(&first, "x");
        let second = unique_target(&dir, "zeexap-20260101-000000.zip");
        assert_ne!(first, second);
        assert!(second.to_string_lossy().contains("-1"));
        let _ = fsutil::remove_if_exists(&dir);
    }
}
