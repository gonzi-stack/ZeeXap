use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::error::{Result, ZeexapError};

pub fn ensure_dir(path: &Path) -> Result<()> {
    fs::create_dir_all(path).map_err(|error| ZeexapError::io_at(path, error))
}

pub fn atomic_write(path: &Path, contents: &str) -> Result<()> {
    let parent = match path.parent() {
        Some(parent) => parent,
        None => {
            return Err(ZeexapError::invalid(format!(
                "ruta sin carpeta padre: {}",
                path.display()
            )))
        }
    };

    ensure_dir(parent)?;

    let staging = path.with_extension("zeexap-staging");
    write_file(&staging, contents.as_bytes())?;

    replace_file(&staging, path)
}

pub fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create(path).map_err(|error| ZeexapError::io_at(path, error))?;
    file.write_all(bytes)
        .map_err(|error| ZeexapError::io_at(path, error))?;
    file.sync_all()
        .map_err(|error| ZeexapError::io_at(path, error))
}

pub fn replace_file(source: &Path, target: &Path) -> Result<()> {
    if fs::rename(source, target).is_ok() {
        return Ok(());
    }

    if target.exists() {
        fs::remove_file(target).map_err(|error| ZeexapError::io_at(target, error))?;
    }

    fs::rename(source, target).map_err(|error| ZeexapError::io_at(target, error))
}

pub fn read_text(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|error| ZeexapError::io_at(path, error))
}

pub fn read_text_optional(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}

pub fn exists(path: &Path) -> bool {
    path.exists()
}

pub fn is_dir_empty(path: &Path) -> bool {
    match fs::read_dir(path) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => true,
    }
}

pub fn remove_if_exists(path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }

    if path.is_dir() {
        return fs::remove_dir_all(path).map_err(|error| ZeexapError::io_at(path, error));
    }

    fs::remove_file(path).map_err(|error| ZeexapError::io_at(path, error))
}

pub fn copy_tree(source: &Path, target: &Path) -> Result<()> {
    if !source.exists() {
        return Err(ZeexapError::MissingPath(source.to_path_buf()));
    }

    ensure_dir(target)?;

    let entries = fs::read_dir(source).map_err(|error| ZeexapError::io_at(source, error))?;
    for entry in entries {
        let entry = entry.map_err(|error| ZeexapError::io_at(source, error))?;
        let path = entry.path();
        let destination = target.join(entry.file_name());

        if path.is_dir() {
            copy_tree(&path, &destination)?;
            continue;
        }

        copy_file(&path, &destination)?;
    }

    Ok(())
}

pub fn copy_file(source: &Path, target: &Path) -> Result<()> {
    fs::copy(source, target).map_err(|error| ZeexapError::io_at(target, error))?;
    Ok(())
}

pub fn move_tree(source: &Path, target: &Path) -> Result<()> {
    if fs::rename(source, target).is_ok() {
        return Ok(());
    }

    copy_tree(source, target)?;
    remove_if_exists(source)
}

pub fn sibling_with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let name = match path.file_name() {
        Some(name) => name.to_string_lossy().to_string(),
        None => String::from("zeexap"),
    };

    match path.parent() {
        Some(parent) => parent.join(format!("{name}{suffix}")),
        None => PathBuf::from(format!("{name}{suffix}")),
    }
}

pub fn tail_lines(path: &Path, max_lines: usize) -> Vec<String> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(_) => return Vec::new(),
    };

    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    if lines.len() <= max_lines {
        return lines;
    }

    lines.drain(0..lines.len() - max_lines);
    lines
}

pub fn write_lines(path: &Path, lines: &[String]) -> Result<()> {
    let mut contents = String::new();
    for line in lines {
        contents.push_str(line);
        contents.push('\n');
    }

    atomic_write(path, &contents)
}
