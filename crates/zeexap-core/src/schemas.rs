use std::path::Path;

pub const SYSTEM: [&str; 4] = ["mysql", "performance_schema", "information_schema", "sys"];

pub const INTERNAL: [&str; 1] = ["phpmyadmin"];

pub fn is_system(name: &str) -> bool {
    SYSTEM.contains(&name)
}

pub fn is_internal(name: &str) -> bool {
    INTERNAL.contains(&name)
}

pub fn user_databases(data_dir: &Path) -> Vec<String> {
    let entries = match std::fs::read_dir(data_dir) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };

    let mut databases: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|name| !is_system(name))
        .filter(|name| !is_internal(name))
        .filter(|name| !name.starts_with('#'))
        .collect();

    databases.sort();
    databases
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_system_schemas() {
        assert!(is_system("mysql"));
        assert!(is_system("performance_schema"));
        assert!(!is_system("mi_proyecto"));
    }

    #[test]
    fn lists_user_databases_only() {
        let root = std::env::temp_dir().join("zeexap-schemas-test");
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::create_dir_all(root.join("mysql"));
        let _ = std::fs::create_dir_all(root.join("phpmyadmin"));
        let _ = std::fs::create_dir_all(root.join("mi_proyecto"));
        let _ = std::fs::write(root.join("ibdata1"), "x");

        let databases = user_databases(&root);
        assert_eq!(databases, vec![String::from("mi_proyecto")]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
