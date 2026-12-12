use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::error::{Result, ZeexapError};

use super::{ssh, Profile};

const MAX_ENTRIES: usize = 4000;
const MAX_DEPTH: usize = 8;
const SKIPPED: [&str; 7] = [
    ".git",
    "node_modules",
    ".idea",
    "vendor",
    ".svn",
    "target",
    ".DS_Store",
];

#[derive(Clone, Debug)]
pub struct RemoteEntry {
    pub path: String,
    pub size: u64,
    pub is_dir: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Nuevo,
    Modificado,
    SoloRemoto,
    Igual,
}

impl ChangeKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Nuevo => "nuevo",
            Self::Modificado => "modificado",
            Self::SoloRemoto => "solo en el servidor",
            Self::Igual => "igual",
        }
    }

    pub fn marker(self) -> &'static str {
        match self {
            Self::Nuevo => "+",
            Self::Modificado => "~",
            Self::SoloRemoto => "-",
            Self::Igual => "=",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Change {
    pub path: String,
    pub kind: ChangeKind,
    pub local_size: u64,
    pub remote_size: u64,
}

#[derive(Clone, Debug)]
pub struct CompareReport {
    pub local_root: String,
    pub remote_root: String,
    pub changes: Vec<Change>,
    pub added: usize,
    pub modified: usize,
    pub removed: usize,
    pub same: usize,
}

impl CompareReport {
    pub fn pending(&self) -> usize {
        self.added + self.modified + self.removed
    }

    pub fn summary(&self) -> String {
        format!(
            "{} nuevos, {} modificados, {} solo en el servidor",
            self.added, self.modified, self.removed
        )
    }

    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }
}

pub fn list_remote(profile: &Profile, remote_dir: &str) -> Result<Vec<RemoteEntry>> {
    let dir = quote(remote_dir)?;
    let command = format!(
        "cd {dir} 2>/dev/null || {{ echo '##sin-carpeta'; exit 0; }}\n\
         find . -mindepth 1 -maxdepth {MAX_DEPTH} \
         \\( -name .git -o -name node_modules -o -name vendor \\) -prune -o \
         -printf '%y|%s|%p\\n' 2>/dev/null | head -n {MAX_ENTRIES}"
    );

    let text = ssh::run_checked(profile, &command)?;
    if text.trim_start().starts_with("##sin-carpeta") {
        return Err(ZeexapError::Network(format!(
            "la carpeta {remote_dir} no existe en el servidor"
        )));
    }

    let mut entries: Vec<RemoteEntry> = text.lines().filter_map(parse_entry).collect();

    entries.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(entries)
}

pub fn list_local(root: &Path) -> Result<Vec<RemoteEntry>> {
    if !root.is_dir() {
        return Err(ZeexapError::ServiceUnavailable(format!(
            "la carpeta {} no existe en tu equipo",
            root.display()
        )));
    }

    let mut entries = Vec::new();
    walk_local(root, root, 0, &mut entries);
    entries.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(entries)
}

pub fn compare(profile: &Profile, local_root: &Path, remote_dir: &str) -> Result<CompareReport> {
    let remote = list_remote(profile, remote_dir)?;
    let local = list_local(local_root)?;

    let remote_files = files_map(&remote);
    let local_files = files_map(&local);

    let mut changes: Vec<Change> = Vec::new();
    let mut added = 0;
    let mut modified = 0;
    let mut removed = 0;
    let mut same = 0;

    for (path, local_size) in &local_files {
        match remote_files.get(path) {
            Some(remote_size) if remote_size == local_size => {
                same += 1;
                changes.push(Change {
                    path: path.clone(),
                    kind: ChangeKind::Igual,
                    local_size: *local_size,
                    remote_size: *remote_size,
                });
            }
            Some(remote_size) => {
                modified += 1;
                changes.push(Change {
                    path: path.clone(),
                    kind: ChangeKind::Modificado,
                    local_size: *local_size,
                    remote_size: *remote_size,
                });
            }
            None => {
                added += 1;
                changes.push(Change {
                    path: path.clone(),
                    kind: ChangeKind::Nuevo,
                    local_size: *local_size,
                    remote_size: 0,
                });
            }
        }
    }

    for (path, remote_size) in &remote_files {
        if local_files.contains_key(path) {
            continue;
        }

        removed += 1;
        changes.push(Change {
            path: path.clone(),
            kind: ChangeKind::SoloRemoto,
            local_size: 0,
            remote_size: *remote_size,
        });
    }

    changes.sort_by(|left, right| {
        priority(left.kind)
            .cmp(&priority(right.kind))
            .then_with(|| left.path.cmp(&right.path))
    });

    Ok(CompareReport {
        local_root: local_root.display().to_string(),
        remote_root: remote_dir.to_string(),
        changes,
        added,
        modified,
        removed,
        same,
    })
}

fn priority(kind: ChangeKind) -> u8 {
    match kind {
        ChangeKind::Modificado => 0,
        ChangeKind::Nuevo => 1,
        ChangeKind::SoloRemoto => 2,
        ChangeKind::Igual => 3,
    }
}

fn files_map(entries: &[RemoteEntry]) -> BTreeMap<String, u64> {
    entries
        .iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| (entry.path.clone(), entry.size))
        .collect()
}

fn parse_entry(line: &str) -> Option<RemoteEntry> {
    let mut parts = line.splitn(3, '|');
    let kind = parts.next()?.trim();
    let size = parts.next()?.trim().parse().unwrap_or(0);
    let path = parts.next()?.trim();

    if path.is_empty() {
        return None;
    }

    let path = path.trim_start_matches("./").to_string();
    if path.is_empty() || path.contains("..") {
        return None;
    }

    Some(RemoteEntry {
        path,
        size,
        is_dir: kind == "d",
    })
}

fn walk_local(root: &Path, dir: &Path, depth: usize, entries: &mut Vec<RemoteEntry>) {
    if depth > MAX_DEPTH || entries.len() >= MAX_ENTRIES {
        return;
    }

    let read = match std::fs::read_dir(dir) {
        Ok(read) => read,
        Err(_) => return,
    };

    for entry in read.flatten() {
        if entries.len() >= MAX_ENTRIES {
            return;
        }

        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        if SKIPPED.contains(&name.as_str()) {
            continue;
        }

        let relative = relative_path(root, &path);
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(_) => continue,
        };

        if metadata.is_dir() {
            entries.push(RemoteEntry {
                path: relative,
                size: 0,
                is_dir: true,
            });
            walk_local(root, &path, depth + 1, entries);
            continue;
        }

        entries.push(RemoteEntry {
            path: relative,
            size: metadata.len(),
            is_dir: false,
        });
    }
}

fn relative_path(root: &Path, path: &Path) -> String {
    let stripped = path.strip_prefix(root).unwrap_or(path);
    let parts: Vec<String> = stripped
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .filter(|part| !part.is_empty())
        .collect();

    parts.join("/")
}

fn quote(value: &str) -> Result<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(ZeexapError::ServiceUnavailable(String::from(
            "falta la carpeta remota",
        )));
    }

    if trimmed.contains('\'') || trimmed.contains('\n') {
        return Err(ZeexapError::ServiceUnavailable(String::from(
            "la carpeta remota tiene caracteres no permitidos",
        )));
    }

    Ok(format!("'{trimmed}'"))
}

pub fn default_remote_dir(profile: &Profile) -> PathBuf {
    PathBuf::from(profile.remote_dir.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_find_output() {
        let entry = parse_entry("f|1234|./css/app.css").expect("archivo");
        assert_eq!(entry.path, "css/app.css");
        assert_eq!(entry.size, 1234);
        assert!(!entry.is_dir);

        let dir = parse_entry("d|0|./css").expect("carpeta");
        assert!(dir.is_dir);
    }

    #[test]
    fn ignores_broken_lines() {
        assert!(parse_entry("basura").is_none());
        assert!(parse_entry("f|1|").is_none());
        assert!(parse_entry("f|1|../fuera.txt").is_none());
    }

    #[test]
    fn compares_local_against_remote() {
        let root = std::env::temp_dir().join("zeexap-files-compare");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::create_dir_all(root.join("sub"));
        let _ = std::fs::write(root.join("index.php"), "uno");
        let _ = std::fs::write(root.join("sub/estilo.css"), "dos");
        let _ = std::fs::write(root.join("solo-local.txt"), "tres");

        let local = list_local(&root).expect("listado local");
        let files = files_map(&local);

        assert_eq!(files.get("index.php"), Some(&3));
        assert_eq!(files.get("sub/estilo.css"), Some(&3));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_quotes_in_remote_dir() {
        assert!(quote("/var/www/html").is_ok());
        assert!(quote("/var/www/it's").is_err());
        assert!(quote("   ").is_err());
    }
}

#[cfg(test)]
mod probe {
    #[test]
    fn real_compare_probe() {
        let path = std::env::var("APPDATA")
            .map(|dir| format!("{dir}\\zeexap\\deploy.json"))
            .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let profile: super::super::Profile = serde_json::from_str(&text).unwrap();

        let remote = super::list_remote(&profile, "/var/www/html");
        match &remote {
            Ok(entries) => {
                println!("remoto: {} entradas", entries.len());
                for entry in entries.iter().take(8) {
                    println!("  {} {} {}", entry.path, entry.size, entry.is_dir);
                }
            }
            Err(error) => println!("error remoto: {error}"),
        }

        match super::compare(
            &profile,
            std::path::Path::new("C:/xampp/htdocs"),
            "/var/www/html",
        ) {
            Ok(report) => {
                println!("resumen: {}", report.summary());
                for change in report.changes.iter().take(12) {
                    println!(
                        "  {} {} {:?} local={} remoto={}",
                        change.kind.marker(),
                        change.path,
                        change.kind,
                        change.local_size,
                        change.remote_size
                    );
                }
            }
            Err(error) => println!("error comparar: {error}"),
        }
    }
}
