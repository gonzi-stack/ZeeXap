use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::error::{Result, ZeexapError};
use crate::fsutil;

#[derive(Clone, Debug, Default)]
pub struct ZipStats {
    pub files: usize,
    pub skipped: Vec<String>,
    pub bytes: u64,
}

pub fn compress(zip_path: &Path, entries: &[(PathBuf, String)]) -> Result<ZipStats> {
    let file = File::create(zip_path).map_err(|error| ZeexapError::io_at(zip_path, error))?;
    let mut writer = ZipWriter::new(file);
    let mut stats = ZipStats::default();

    for (source, prefix) in entries {
        add_entry(&mut writer, source, prefix, &mut stats)?;
    }

    writer
        .finish()
        .map_err(|error| ZeexapError::Archive(error.to_string()))?;

    Ok(stats)
}

fn add_entry(
    writer: &mut ZipWriter<File>,
    source: &Path,
    prefix: &str,
    stats: &mut ZipStats,
) -> Result<()> {
    if !source.exists() {
        stats.skipped.push(source.display().to_string());
        return Ok(());
    }

    if source.is_file() {
        return add_file(writer, source, prefix, stats);
    }

    let entries = match std::fs::read_dir(source) {
        Ok(entries) => entries,
        Err(error) => {
            stats
                .skipped
                .push(format!("{} ({error})", source.display()));
            return Ok(());
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        add_entry(writer, &path, &format!("{prefix}/{name}"), stats)?;
    }

    Ok(())
}

fn add_file(
    writer: &mut ZipWriter<File>,
    source: &Path,
    prefix: &str,
    stats: &mut ZipStats,
) -> Result<()> {
    let data = match std::fs::read(source) {
        Ok(data) => data,
        Err(error) => {
            stats
                .skipped
                .push(format!("{} ({error})", source.display()));
            return Ok(());
        }
    };

    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    if let Err(error) = writer.start_file(prefix, options) {
        return Err(ZeexapError::Archive(error.to_string()));
    }

    if let Err(error) = writer.write_all(&data) {
        return Err(ZeexapError::io_at(source, error));
    }

    stats.files += 1;
    stats.bytes += data.len() as u64;
    Ok(())
}

pub fn extract(zip_path: &Path, target: &Path, flatten_root: bool) -> Result<usize> {
    let file = File::open(zip_path).map_err(|error| ZeexapError::io_at(zip_path, error))?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| ZeexapError::Archive(error.to_string()))?;

    fsutil::ensure_dir(target)?;
    let mut extracted = 0;

    for index in 0..archive.len() {
        let mut entry = match archive.by_index(index) {
            Ok(entry) => entry,
            Err(error) => return Err(ZeexapError::Archive(error.to_string())),
        };

        let raw_name = match entry.enclosed_name() {
            Some(name) => name.to_path_buf(),
            None => continue,
        };

        let relative = match flatten_root {
            true => strip_first_component(&raw_name),
            false => Some(raw_name.clone()),
        };

        let relative = match relative {
            Some(path) => path,
            None => continue,
        };

        let destination = target.join(relative);
        if entry.is_dir() {
            fsutil::ensure_dir(&destination)?;
            continue;
        }

        if let Some(parent) = destination.parent() {
            fsutil::ensure_dir(parent)?;
        }

        let mut output =
            File::create(&destination).map_err(|error| ZeexapError::io_at(&destination, error))?;

        std::io::copy(&mut entry, &mut output)
            .map_err(|error| ZeexapError::io_at(&destination, error))?;

        extracted += 1;
    }

    Ok(extracted)
}

fn strip_first_component(path: &Path) -> Option<PathBuf> {
    let mut components = path.components();
    components.next()?;

    let rest: PathBuf = components.as_path().to_path_buf();
    if rest.as_os_str().is_empty() {
        return None;
    }

    Some(rest)
}

pub fn extract_named(zip_path: &Path, name: &str, destination: &Path) -> Result<()> {
    let file = File::open(zip_path).map_err(|error| ZeexapError::io_at(zip_path, error))?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| ZeexapError::Archive(error.to_string()))?;

    let mut entry = archive
        .by_name(name)
        .map_err(|error| ZeexapError::Archive(error.to_string()))?;

    if let Some(parent) = destination.parent() {
        fsutil::ensure_dir(parent)?;
    }

    let mut output =
        File::create(destination).map_err(|error| ZeexapError::io_at(destination, error))?;

    std::io::copy(&mut entry, &mut output)
        .map_err(|error| ZeexapError::io_at(destination, error))?;

    Ok(())
}

pub fn read_manifest<T: DeserializeOwned>(zip_path: &Path, name: &str) -> Result<T> {
    let file = File::open(zip_path).map_err(|error| ZeexapError::io_at(zip_path, error))?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| ZeexapError::Archive(error.to_string()))?;

    let mut entry = archive
        .by_name(name)
        .map_err(|error| ZeexapError::Archive(error.to_string()))?;

    let mut buffer = String::new();
    std::io::Read::read_to_string(&mut entry, &mut buffer)
        .map_err(|error| ZeexapError::Archive(error.to_string()))?;

    serde_json::from_str(&buffer).map_err(|error| ZeexapError::Archive(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_archive() {
        let root = std::env::temp_dir().join("zeexap-archive-test");
        let _ = fsutil::remove_if_exists(&root);
        let source = root.join("source");
        let _ = fsutil::ensure_dir(&source.join("sub"));
        let _ = fsutil::atomic_write(&source.join("sub/archivo.txt"), "contenido");

        let zip_path = root.join("paquete.zip");
        let stats =
            compress(&zip_path, &[(source.clone(), String::from("source"))]).expect("compresion");
        assert_eq!(stats.files, 1);

        let target = root.join("destino");
        let count = extract(&zip_path, &target, true).expect("extraccion");
        assert_eq!(count, 1);
        assert!(target.join("sub").join("archivo.txt").is_file());

        let _ = fsutil::remove_if_exists(&root);
    }
}
