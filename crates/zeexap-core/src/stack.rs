use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::archive;
use crate::download;
use crate::error::{Result, ZeexapError};
use crate::fsutil;

const APACHE_PAGE: &str = "https://www.apachelounge.com/download/";
const APACHE_BASE: &str = "https://www.apachelounge.com";
const PHP_JSON: &str = "https://windows.php.net/downloads/releases/releases.json";
const PHP_BASE: &str = "https://windows.php.net/downloads/releases";
const MARIADB_JSON: &str = "https://downloads.mariadb.org/rest-api/mariadb/10.11/";

pub const INDEX_PHP: &str = r#"<?php
echo "<h1>zeexap funciona</h1>";
echo "<p>Apache, PHP y MariaDB ya estan corriendo.</p>";
echo "<p>PHP " . phpversion() . "</p>";
"#;

#[derive(Clone, Debug)]
pub struct Plan {
    pub apache: String,
    pub php: String,
    pub mariadb: String,
}

#[derive(Clone, Debug)]
pub struct Installed {
    pub root: PathBuf,
    pub htdocs: PathBuf,
}

pub fn target_root() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));

    match exe_dir {
        Some(dir) => dir.join("runtime"),
        None => std::env::temp_dir().join("zeexap-runtime"),
    }
}

pub fn is_ready(root: &Path) -> bool {
    root.join("apache/bin/httpd.exe").is_file()
        && root.join("php/php-cgi.exe").is_file()
        && root.join("mysql/bin/mysqld.exe").is_file()
}

pub fn plan(workdir: &Path) -> Result<Plan> {
    fsutil::ensure_dir(workdir)?;

    Ok(Plan {
        apache: resolve_apache(workdir)?,
        php: resolve_php(workdir)?,
        mariadb: resolve_mariadb(workdir)?,
    })
}

pub fn install(root: &Path, mut step: impl FnMut(&str)) -> Result<Installed> {
    let workdir = crate::layout::AppPaths::resolve()
        .data()
        .join("tmp")
        .join("pila");
    fsutil::ensure_dir(&workdir)?;

    step("Buscando la ultima version de Apache, PHP y MariaDB");
    let plan = plan(&workdir)?;

    fsutil::ensure_dir(root)?;

    step("Descargando Apache");
    let apache_zip = workdir.join("apache.zip");
    download::fetch_file(&plan.apache, &apache_zip)?;

    step("Descargando PHP");
    let php_zip = workdir.join("php.zip");
    download::fetch_file(&plan.php, &php_zip)?;

    step("Descargando MariaDB");
    let mariadb_zip = workdir.join("mariadb.zip");
    download::fetch_file(&plan.mariadb, &mariadb_zip)?;

    step("Descomprimiendo Apache");
    let apache_dir = root.join("apache");
    let _ = std::fs::remove_dir_all(&apache_dir);
    fsutil::ensure_dir(&apache_dir)?;
    archive::extract(&apache_zip, &apache_dir, true)?;

    step("Descomprimiendo PHP");
    let php_dir = root.join("php");
    let _ = std::fs::remove_dir_all(&php_dir);
    fsutil::ensure_dir(&php_dir)?;
    archive::extract(&php_zip, &php_dir, false)?;

    step("Descomprimiendo MariaDB");
    let mysql_dir = root.join("mysql");
    let _ = std::fs::remove_dir_all(&mysql_dir);
    fsutil::ensure_dir(&mysql_dir)?;
    archive::extract(&mariadb_zip, &mysql_dir, true)?;

    for file in [&apache_zip, &php_zip, &mariadb_zip] {
        let _ = fsutil::remove_if_exists(file);
    }

    let htdocs = root.join("htdocs");
    fsutil::ensure_dir(&htdocs)?;
    let index = htdocs.join("index.php");
    if !index.is_file() {
        fsutil::atomic_write(&index, INDEX_PHP)?;
    }

    step("Comprobando la instalacion");
    if !is_ready(root) {
        return Err(ZeexapError::ServiceUnavailable(String::from(
            "la descarga termino pero faltan binarios; revisa la carpeta runtime",
        )));
    }

    Ok(Installed {
        root: root.to_path_buf(),
        htdocs,
    })
}

fn resolve_apache(workdir: &Path) -> Result<String> {
    let page = workdir.join("apache.html");
    download::fetch_file(APACHE_PAGE, &page)?;

    let text = fsutil::read_text_optional(&page)
        .ok_or_else(|| ZeexapError::Network(String::from("no pude leer la pagina de Apache")))?;
    let _ = fsutil::remove_if_exists(&page);

    let newest = newest_apache_link(&text)
        .ok_or_else(|| ZeexapError::Network(String::from("no encontre el zip de Apache")))?;

    Ok(format!("{APACHE_BASE}{newest}"))
}

fn resolve_php(workdir: &Path) -> Result<String> {
    let file = workdir.join("php.json");
    download::fetch_file(PHP_JSON, &file)?;

    let text = fsutil::read_text_optional(&file)
        .ok_or_else(|| ZeexapError::Network(String::from("no pude leer el listado de PHP")))?;
    let _ = fsutil::remove_if_exists(&file);

    let value: Value = serde_json::from_str(&text)
        .map_err(|error| ZeexapError::State(format!("listado de PHP invalido: {error}")))?;

    let path = newest_php_zip(&value)
        .ok_or_else(|| ZeexapError::Network(String::from("no encontre el zip de PHP")))?;

    Ok(format!("{PHP_BASE}/{path}"))
}

fn resolve_mariadb(workdir: &Path) -> Result<String> {
    let file = workdir.join("mariadb.json");
    download::fetch_file(MARIADB_JSON, &file)?;

    let text = fsutil::read_text_optional(&file)
        .ok_or_else(|| ZeexapError::Network(String::from("no pude leer el listado de MariaDB")))?;
    let _ = fsutil::remove_if_exists(&file);

    let value: Value = serde_json::from_str(&text)
        .map_err(|error| ZeexapError::State(format!("listado de MariaDB invalido: {error}")))?;

    let url = newest_mariadb_zip(&value)
        .ok_or_else(|| ZeexapError::Network(String::from("no encontre el zip de MariaDB")))?;

    Ok(url)
}

fn newest_apache_link(html: &str) -> Option<String> {
    let mut best: Option<(u32, String)> = None;

    for chunk in html.split("href=\"").skip(1) {
        let link = match chunk.split('"').next() {
            Some(link) => link,
            None => continue,
        };

        if !link.starts_with("/download/VS") || !link.contains("Win64") || !link.ends_with(".zip") {
            continue;
        }

        let version = match apache_version(link) {
            Some(version) => version,
            None => continue,
        };

        let replace = match best.as_ref() {
            Some((current, _)) => version > *current,
            None => true,
        };

        if replace {
            best = Some((version, link.to_string()));
        }
    }

    best.map(|(_, link)| link)
}

fn apache_version(link: &str) -> Option<u32> {
    let start = link.find("httpd-2.4.")? + "httpd-2.4.".len();
    let rest = link.get(start..)?;
    let digits: String = rest
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

fn newest_php_zip(value: &Value) -> Option<String> {
    let branches = value.as_object()?;
    let mut candidates: Vec<(&str, &Value)> = Vec::new();

    for (branch, entry) in branches {
        if entry.get("nts-vs17-x64").is_some() {
            candidates.push((branch.as_str(), entry));
        }
    }

    candidates.sort_by(|left, right| compare_versions(right.0, left.0));

    for (_, entry) in candidates {
        let path = entry
            .get("nts-vs17-x64")
            .and_then(|build| build.get("zip"))
            .and_then(|zip| zip.get("path"))
            .and_then(Value::as_str);

        if let Some(path) = path {
            return Some(path.to_string());
        }
    }

    None
}

fn newest_mariadb_zip(value: &Value) -> Option<String> {
    let releases = value.get("releases")?.as_object()?;
    let mut versions: Vec<&String> = releases.keys().collect();
    versions.sort_by(|left, right| compare_versions(right, left));

    for version in versions {
        let files = match releases.get(version).and_then(|entry| entry.get("files")) {
            Some(files) => files,
            None => continue,
        };

        let entry = files.as_array()?.iter().find(|file| {
            let name = file.get("file_name").and_then(Value::as_str).unwrap_or("");
            let os = file.get("os").and_then(Value::as_str).unwrap_or("");
            let cpu = file.get("cpu").and_then(Value::as_str).unwrap_or("");

            name.ends_with("-winx64.zip") && os.eq_ignore_ascii_case("windows") && cpu == "x86_64"
        });

        let url = entry
            .and_then(|file| file.get("file_download_url"))
            .and_then(Value::as_str)?;

        return Some(url.replace("http://", "https://"));
    }

    None
}

fn compare_versions(left: &str, right: &str) -> std::cmp::Ordering {
    let parse = |value: &str| -> Vec<u32> {
        value
            .split('.')
            .map(|part| part.parse::<u32>().unwrap_or(0))
            .collect()
    };

    parse(left).cmp(&parse(right))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const APACHE_HTML: &str = r#"
        <a href="/download/VS18/binaries/httpd-2.4.72-261209-Win64-VS18.zip">x</a>
        <a href="/download/VS17/binaries/httpd-2.4.63-250207-Win64-VS17.zip">y</a>
        <a href="/download/VS18/binaries/httpd-2.4.72-261209-win32-vs18.zip">z</a>
    "#;

    const PHP_JSON_SAMPLE: &str = r#"{
        "8.3": { "version": "8.3.14", "nts-vs17-x64": { "zip": { "path": "php-8.3.14-nts-Win32-vs17-x64.zip" } } },
        "8.4": { "version": "8.4.28", "nts-vs17-x64": { "zip": { "path": "php-8.4.28-nts-Win32-vs17-x64.zip" } } }
    }"#;

    const MARIADB_JSON_SAMPLE: &str = r#"{
        "releases": {
            "10.11.19": { "files": [ { "file_name": "mariadb-10.11.19-winx64.zip", "os": "Windows", "cpu": "x86_64", "file_download_url": "http://viejo" } ] },
            "10.11.20": { "files": [
                { "file_name": "mariadb-10.11.20-winx64.msi", "os": "Windows", "cpu": "x86_64", "file_download_url": "http://msi" },
                { "file_name": "mariadb-10.11.20-winx64.zip", "os": "Windows", "cpu": "x86_64", "file_download_url": "http://downloads.mariadb.org/x.zip" }
            ] }
        }
    }"#;

    #[test]
    fn picks_newest_apache_link() {
        let link = newest_apache_link(APACHE_HTML).expect("enlace");
        assert!(link.contains("2.4.72"));
        assert!(link.contains("Win64"));
    }

    #[test]
    fn picks_newest_php_branch() {
        let value: Value = serde_json::from_str(PHP_JSON_SAMPLE).expect("json");
        let zip = newest_php_zip(&value).expect("zip");
        assert_eq!(zip, "php-8.4.28-nts-Win32-vs17-x64.zip");
    }

    #[test]
    fn picks_windows_zip_for_mariadb() {
        let value: Value = serde_json::from_str(MARIADB_JSON_SAMPLE).expect("json");
        let url = newest_mariadb_zip(&value).expect("url");
        assert_eq!(url, "https://downloads.mariadb.org/x.zip");
    }

    #[test]
    fn compares_versions_numerically() {
        assert_eq!(
            compare_versions("8.4.10", "8.3.20"),
            std::cmp::Ordering::Greater
        );
        assert_eq!(
            compare_versions("2.4.9", "2.4.72"),
            std::cmp::Ordering::Less
        );
    }

    #[test]
    fn index_php_is_valid_template() {
        assert!(INDEX_PHP.contains("<?php"));
        assert!(INDEX_PHP.contains("phpversion"));
    }

    #[test]
    fn target_root_ends_with_runtime() {
        assert!(target_root().ends_with("runtime"));
    }

    #[test]
    fn ready_needs_the_three_binaries() {
        let root = std::env::temp_dir().join("zeexap-stack-ready");
        let _ = std::fs::remove_dir_all(&root);
        assert!(!is_ready(&root));

        let _ = std::fs::create_dir_all(root.join("apache/bin"));
        let _ = std::fs::write(root.join("apache/bin/httpd.exe"), "x");
        assert!(!is_ready(&root));

        let _ = std::fs::create_dir_all(root.join("php"));
        let _ = std::fs::write(root.join("php/php-cgi.exe"), "x");
        let _ = std::fs::create_dir_all(root.join("mysql/bin"));
        let _ = std::fs::write(root.join("mysql/bin/mysqld.exe"), "x");
        assert!(is_ready(&root));

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plan_rejects_broken_json() {
        let value: Value = json!({ "releases": {} });
        assert!(newest_mariadb_zip(&value).is_none());
    }
}
