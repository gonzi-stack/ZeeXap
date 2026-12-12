use std::collections::VecDeque;
use std::path::{Path, PathBuf};

const CONFIG_NAME: &str = "mobaxterm.ini";
const MAX_DIRS: usize = 2000;
const MAX_DEPTH: usize = 4;
const SKIPPED_DIRS: [&str; 8] = [
    "node_modules",
    "target",
    ".git",
    "vendor",
    ".gradle",
    "build",
    "dist",
    ".cargo",
];

#[derive(Clone, Debug)]
pub struct DetectedServer {
    pub label: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub key_path: String,
    pub origin: String,
}

impl DetectedServer {
    pub fn endpoint(&self) -> String {
        format!("{}@{}:{}", self.user, self.host, self.port)
    }

    pub fn has_key(&self) -> bool {
        !self.key_path.is_empty() && Path::new(&self.key_path).is_file()
    }
}

pub fn detect_servers() -> Vec<DetectedServer> {
    let mut servers: Vec<DetectedServer> = Vec::new();

    for config in config_files() {
        let text = match std::fs::read_to_string(&config) {
            Ok(text) => text,
            Err(_) => continue,
        };

        let origin = config.display().to_string();
        for server in parse_entries(&text, &resolve_placeholder) {
            if servers.iter().any(|entry| same_server(entry, &server)) {
                continue;
            }

            servers.push(DetectedServer {
                origin: origin.clone(),
                ..server
            });
        }
    }

    servers.sort_by(|left, right| {
        right
            .has_key()
            .cmp(&left.has_key())
            .then_with(|| left.label.cmp(&right.label))
    });
    servers
}

fn same_server(left: &DetectedServer, right: &DetectedServer) -> bool {
    left.host == right.host && left.port == right.port && left.user == right.user
}

fn config_files() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    let mut queue: VecDeque<(PathBuf, usize)> = search_roots()
        .into_iter()
        .map(|root| (root, 0usize))
        .collect();
    let mut visited = 0;

    while let Some((dir, depth)) = queue.pop_front() {
        if visited >= MAX_DIRS {
            break;
        }

        visited += 1;

        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(_) => continue,
        };

        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_lowercase();

            if path.is_dir() {
                let skip = depth >= MAX_DEPTH
                    || SKIPPED_DIRS.contains(&name.as_str())
                    || name.starts_with('.');

                if !skip {
                    queue.push_back((path, depth + 1));
                }
                continue;
            }

            if name == CONFIG_NAME && !found.contains(&path) {
                found.push(path);
            }
        }
    }

    found
}

fn search_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();

    if let Some(home) = home_dir() {
        roots.push(home.join("OneDrive").join("Desktop"));
        roots.push(home.join("Desktop"));
        roots.push(home.join("Documents"));
        roots.push(home.join("Downloads"));
    }

    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(appdata).join("MobaXterm"));
    }

    roots.retain(|root| root.is_dir());
    roots
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

fn resolve_placeholder(token: &str) -> Option<String> {
    let trimmed = token.trim();
    let cut = trimmed.find(['\\', '/'])?;
    let (prefix, rest) = trimmed.split_at(cut);
    let base = match prefix {
        "_ProfileDir_" | "_HomeDir_" => home_dir()?,
        "_DesktopDir_" => desktop_dir()?,
        "_DocumentsDir_" => documents_dir()?,
        "_DownloadsDir_" => home_dir()?.join("Downloads"),
        "_AppDataDir_" => PathBuf::from(std::env::var_os("APPDATA")?),
        _ => return None,
    };

    let relative = rest.trim_start_matches(['\\', '/']).replace('\\', "/");
    if relative.is_empty() {
        return None;
    }

    let joined = base.join(relative);
    Some(joined.display().to_string().replace('/', "\\"))
}

fn desktop_dir() -> Option<PathBuf> {
    let home = home_dir()?;
    let onedrive = home.join("OneDrive").join("Desktop");
    if onedrive.is_dir() {
        return Some(onedrive);
    }

    Some(home.join("Desktop"))
}

fn documents_dir() -> Option<PathBuf> {
    let home = home_dir()?;
    let onedrive = home.join("OneDrive").join("Documents");
    if onedrive.is_dir() {
        return Some(onedrive);
    }

    Some(home.join("Documents"))
}

fn parse_entries(text: &str, resolve: &dyn Fn(&str) -> Option<String>) -> Vec<DetectedServer> {
    let mut servers = Vec::new();
    let mut in_bookmarks = false;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_bookmarks = trimmed.eq_ignore_ascii_case("[Bookmarks]");
            continue;
        }

        if !in_bookmarks {
            continue;
        }

        let (label, value) = match trimmed.split_once('=') {
            Some(pair) => pair,
            None => continue,
        };

        if let Some(server) = parse_entry(label.trim(), value.trim(), resolve) {
            servers.push(server);
        }
    }

    servers
}

fn parse_entry(
    label: &str,
    value: &str,
    resolve: &dyn Fn(&str) -> Option<String>,
) -> Option<DetectedServer> {
    if !value.starts_with("#109#") {
        return None;
    }

    let fields: Vec<&str> = value.split('%').collect();
    if fields.len() < 5 {
        return None;
    }

    let host = fields[1].trim();
    let user = fields[3].trim();
    if host.is_empty() || user.is_empty() {
        return None;
    }

    let port = fields[2].trim().parse().unwrap_or(22);
    let key_path = fields
        .iter()
        .skip(4)
        .find_map(|field| key_candidate(field, resolve))
        .unwrap_or_default();

    let label = match label.is_empty() {
        true => format!("{user}@{host}"),
        false => label.to_string(),
    };

    Some(DetectedServer {
        label,
        host: host.to_string(),
        port,
        user: user.to_string(),
        key_path,
        origin: String::new(),
    })
}

fn key_candidate(field: &str, resolve: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let text = field.trim();
    if text.is_empty() {
        return None;
    }

    let lowered = text.to_lowercase();
    let looks_like_key = lowered.contains(".key")
        || lowered.contains(".pem")
        || lowered.contains("id_rsa")
        || lowered.contains("id_ed25519")
        || lowered.contains("id_ecdsa");

    if !looks_like_key {
        return None;
    }

    let resolved = match text.starts_with('_') {
        true => resolve(text)?,
        false => text.to_string(),
    };

    Some(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed(token: &str) -> Option<String> {
        match token.starts_with("_ProfileDir_") {
            true => Some(String::from(
                "C:/Users/tester/Downloads/ssh-key-2026-06-11.key",
            )),
            false => None,
        }
    }

    const TEXT: &str = "[Misc]\nLastSession=ignored\n\n[Bookmarks]\n\
        SubRep=\n\
        146.235.201.160 (ubuntu)=#109#0%146.235.201.160%22%ubuntu%%-1%-1%%%%%0%-1%0%_ProfileDir_\\Downloads\\ssh-key-2026-06-11.key%%-1\n\
        solo password=#109#0%10.0.0.5%22%root%%-1%-1%%%%%0%-1%0%%%%-1\n\
        ftp=#91#0%files.local%21%user%%-1\n";

    #[test]
    fn reads_ssh_bookmarks_with_key() {
        let servers = parse_entries(TEXT, &fixed);
        assert_eq!(servers.len(), 2);
        assert_eq!(servers[0].host, "146.235.201.160");
        assert_eq!(servers[0].port, 22);
        assert_eq!(servers[0].user, "ubuntu");
        assert!(servers[0].key_path.ends_with("ssh-key-2026-06-11.key"));
        assert!(servers[1].key_path.is_empty());
    }

    #[test]
    fn ignores_entries_outside_bookmarks() {
        let servers = parse_entries("146.235.201.160=#109#0%1.2.3.4%22%ubuntu%%", &fixed);
        assert!(servers.is_empty());
    }

    #[test]
    fn rejects_empty_user_or_host() {
        let text = "[Bookmarks]\nsin host=#109#0%%22%ubuntu%%\nsin user=#109#0%host%22%%\n";
        assert!(parse_entries(text, &fixed).is_empty());
    }

    #[test]
    fn endpoint_and_key_state() {
        let server = DetectedServer {
            label: String::from("uno"),
            host: String::from("1.2.3.4"),
            port: 2222,
            user: String::from("root"),
            key_path: String::new(),
            origin: String::new(),
        };

        assert_eq!(server.endpoint(), "root@1.2.3.4:2222");
        assert!(!server.has_key());
    }
}
