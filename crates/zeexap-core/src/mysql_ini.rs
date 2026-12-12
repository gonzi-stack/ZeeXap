use std::path::{Path, PathBuf};

const CONFIG_CANDIDATES: [&str; 4] = ["bin/my.ini", "bin/my.cnf", "my.ini", "data/my.ini"];

pub fn find_config(mysql_root: &Path) -> Option<PathBuf> {
    for relative in CONFIG_CANDIDATES {
        let candidate = mysql_root.join(relative);
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

pub fn parse_datadir(text: &str, mysql_root: &Path) -> Option<PathBuf> {
    let value = parse_value(text, "datadir")?;
    let raw = PathBuf::from(value.replace('\\', "/"));

    if raw.is_absolute() {
        return Some(raw);
    }

    Some(mysql_root.join(raw))
}

pub fn parse_port(text: &str) -> Option<u16> {
    let value = parse_section_value(text, "mysqld", "port")?;
    value.trim().parse::<u16>().ok()
}

pub fn parse_section_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut current = String::new();
    let mut found: Option<String> = None;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }

        if trimmed.starts_with('[') {
            current = trimmed
                .trim_start_matches('[')
                .trim_end_matches(']')
                .trim()
                .to_lowercase();
            continue;
        }

        if current != section.to_lowercase() {
            continue;
        }

        let (name, value) = match trimmed.split_once('=') {
            Some(parts) => parts,
            None => continue,
        };

        if !name.trim().eq_ignore_ascii_case(key) {
            continue;
        }

        if let Some(parsed) = clean_value(value) {
            found = Some(parsed);
        }
    }

    found
}

pub fn parse_value(text: &str, key: &str) -> Option<String> {
    find_value(text, key, false)
}

pub fn parse_value_last(text: &str, key: &str) -> Option<String> {
    find_value(text, key, true)
}

fn find_value(text: &str, key: &str, keep_last: bool) -> Option<String> {
    let mut found: Option<String> = None;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }

        if trimmed.starts_with('[') {
            continue;
        }

        let (name, value) = match trimmed.split_once('=') {
            Some(parts) => parts,
            None => continue,
        };

        if !name.trim().eq_ignore_ascii_case(key) {
            continue;
        }

        let parsed = match clean_value(value) {
            Some(parsed) => parsed,
            None => continue,
        };

        if !keep_last {
            return Some(parsed);
        }

        found = Some(parsed);
    }

    found
}

pub fn parse_log_file_size(text: &str) -> Option<u64> {
    let value = parse_value(text, "innodb_log_file_size")?;
    parse_size(&value)
}

pub fn parse_size(value: &str) -> Option<u64> {
    let trimmed = value.trim();
    let (digits, multiplier) = match trimmed.chars().last() {
        Some(suffix) if suffix.is_ascii_alphabetic() => {
            let factor = match suffix.to_ascii_uppercase() {
                'K' => 1024,
                'M' => 1024 * 1024,
                'G' => 1024 * 1024 * 1024,
                _ => 1,
            };
            (&trimmed[..trimmed.len() - 1], factor)
        }
        _ => (trimmed, 1),
    };

    digits
        .trim()
        .parse::<u64>()
        .ok()
        .map(|number| number * multiplier)
}

fn clean_value(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }

    let unquoted = trimmed.trim_matches('"').trim_matches('\'').trim();
    if unquoted.is_empty() || unquoted.eq_ignore_ascii_case("null") {
        return None;
    }

    Some(unquoted.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
[client]
port=3306
socket="C:/xampp/mysql/mysql.sock"

[mysqld]
port=3306
basedir="C:/xampp/mysql"
tmpdir="C:/xampp/tmp"
datadir="C:/xampp/mysql/data_tonitrus_20261211"
innodb_data_home_dir="C:/xampp/mysql/data_tonitrus_20261211"
innodb_log_file_size=5M
"#;

    fn root() -> PathBuf {
        PathBuf::from("C:/xampp/mysql")
    }

    #[test]
    fn reads_absolute_datadir() {
        let datadir = parse_datadir(SAMPLE, &root()).expect("datadir");
        assert_eq!(
            datadir,
            PathBuf::from("C:/xampp/mysql/data_tonitrus_20261211")
        );
    }

    #[test]
    fn resolves_relative_datadir() {
        let text = "[mysqld]\ndatadir=data\n";
        let datadir = parse_datadir(text, &root()).expect("datadir");
        assert_eq!(datadir, PathBuf::from("C:/xampp/mysql/data"));
    }

    #[test]
    fn ignores_commented_lines() {
        let text = "[mysqld]\n# datadir=C:/otro\n; datadir=C:/viejo\n";
        assert!(parse_datadir(text, &root()).is_none());
    }

    #[test]
    fn reads_sizes_with_suffix() {
        assert_eq!(parse_size("5M"), Some(5 * 1024 * 1024));
        assert_eq!(parse_size("512K"), Some(512 * 1024));
        assert_eq!(parse_size("1048576"), Some(1_048_576));
        assert_eq!(parse_size("nada"), None);
    }

    #[test]
    fn reads_log_file_size() {
        assert_eq!(parse_log_file_size(SAMPLE), Some(5 * 1024 * 1024));
    }

    #[test]
    fn missing_key_returns_none() {
        assert!(parse_value("[mysqld]\nport=3306\n", "datadir").is_none());
    }

    #[test]
    fn reads_port_from_mysqld_section() {
        let text = "[client]\nport=3307\n\n[mysqld]\nport=3306\n";
        assert_eq!(parse_port(text), Some(3306));
    }

    #[test]
    fn ignores_port_outside_mysqld_section() {
        let text = "[client]\nport=3307\n";
        assert_eq!(parse_port(text), None);
    }

    #[test]
    fn last_value_in_section_wins() {
        let text = "[mysqld]\nport=3306\nport=3310\n";
        assert_eq!(parse_port(text), Some(3310));
    }
}
