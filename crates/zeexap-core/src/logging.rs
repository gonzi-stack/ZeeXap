use std::path::PathBuf;

use crate::fsutil;

const MAX_LOG_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug)]
pub struct AppLog {
    path: PathBuf,
}

impl AppLog {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> PathBuf {
        self.path.clone()
    }

    pub fn info(&self, message: &str) {
        self.write("INFO", message);
    }

    pub fn warn(&self, message: &str) {
        self.write("AVISO", message);
    }

    pub fn error(&self, message: &str) {
        self.write("ERROR", message);
    }

    pub fn write(&self, level: &str, message: &str) {
        self.rotate_if_needed();

        let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let line = format!("[{stamp}] [{level}] {message}\n");
        self.append(&line);
    }

    fn append(&self, line: &str) {
        use std::io::Write;

        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path);

        let mut file = match file {
            Ok(file) => file,
            Err(_) => return,
        };

        let _ = file.write_all(line.as_bytes());
    }

    fn rotate_if_needed(&self) {
        let size = match std::fs::metadata(&self.path) {
            Ok(metadata) => metadata.len(),
            Err(_) => return,
        };

        if size < MAX_LOG_BYTES {
            return;
        }

        let backup = self.path.with_extension("log.old");
        let _ = fsutil::remove_if_exists(&backup);
        let _ = std::fs::rename(&self.path, &backup);
    }

    pub fn tail(&self, max_lines: usize) -> Vec<String> {
        fsutil::tail_lines(&self.path, max_lines)
    }
}
