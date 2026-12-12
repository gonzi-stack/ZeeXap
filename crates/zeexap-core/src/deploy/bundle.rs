use std::path::{Path, PathBuf};

use crate::backup;
use crate::error::Result;
use crate::fsutil;
use crate::layout::StackLayout;

use super::compose;
use super::Profile;

#[derive(Clone, Debug)]
pub struct Bundle {
    pub directory: PathBuf,
    pub databases: Vec<String>,
}

pub fn build(
    stack: &StackLayout,
    conf_my_ini: &Path,
    profile: &Profile,
    databases: &[String],
) -> Result<Bundle> {
    let directory = std::env::temp_dir().join("zeexap-deploy-bundle");
    let _ = fsutil::remove_if_exists(&directory);
    fsutil::ensure_dir(&directory)?;

    let htdocs = directory.join("htdocs");
    fsutil::copy_tree(&stack.htdocs, &htdocs)?;

    let dump = directory.join("database.sql");
    if databases.is_empty() {
        fsutil::atomic_write(&dump, "")?;
    } else {
        backup::dump_databases(stack, conf_my_ini, &dump, databases)?;
        append_extra_sql(&dump, &profile.extra_sql)?;
    }

    let compose_text = compose::compose(profile, &first_database(databases));
    fsutil::atomic_write(&directory.join("docker-compose.yml"), &compose_text)?;
    fsutil::atomic_write(&directory.join("Dockerfile"), &compose::dockerfile())?;

    Ok(Bundle {
        directory,
        databases: databases.to_vec(),
    })
}

fn first_database(databases: &[String]) -> String {
    databases
        .first()
        .cloned()
        .unwrap_or_else(|| String::from("app"))
}

fn append_extra_sql(path: &Path, extra: &str) -> Result<()> {
    let trimmed = extra.trim();
    if trimmed.is_empty() {
        return Ok(());
    }

    let mut content = fsutil::read_text_optional(path).unwrap_or_default();
    content.push_str("\n\n");
    content.push_str(trimmed);
    content.push('\n');
    fsutil::atomic_write(path, &content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extra_sql_is_appended_once() {
        let dir = std::env::temp_dir().join("zeexap-deploy-extra");
        let _ = fsutil::remove_if_exists(&dir);
        let _ = fsutil::ensure_dir(&dir);
        let file = dir.join("database.sql");
        let _ = fsutil::atomic_write(&file, "CREATE TABLE a (id INT);\n");

        append_extra_sql(&file, "INSERT INTO a VALUES (1);").expect("sql");
        let content = fsutil::read_text(&file).expect("lectura");

        assert!(content.contains("CREATE TABLE a"));
        assert!(content.contains("INSERT INTO a VALUES (1);"));

        let _ = fsutil::remove_if_exists(&dir);
    }

    #[test]
    fn empty_extra_sql_changes_nothing() {
        let dir = std::env::temp_dir().join("zeexap-deploy-extra-empty");
        let _ = fsutil::remove_if_exists(&dir);
        let _ = fsutil::ensure_dir(&dir);
        let file = dir.join("database.sql");
        let _ = fsutil::atomic_write(&file, "SELECT 1;\n");

        append_extra_sql(&file, "   ").expect("sql");
        assert_eq!(fsutil::read_text(&file).expect("lectura"), "SELECT 1;\n");

        let _ = fsutil::remove_if_exists(&dir);
    }
}
