use std::path::PathBuf;
use std::process::Child;

use crate::error::Result;
use crate::fsutil;
use crate::platform;

#[derive(Clone, Debug)]
pub struct SpawnSpec {
    pub exe: PathBuf,
    pub args: Vec<String>,
    pub workdir: PathBuf,
    pub log_file: PathBuf,
}

#[derive(Debug)]
pub struct ServiceProcess {
    child: Child,
    pid: u32,
    log_file: PathBuf,
}

impl ServiceProcess {
    pub fn spawn(spec: &SpawnSpec) -> Result<Self> {
        if let Some(parent) = spec.log_file.parent() {
            fsutil::ensure_dir(parent)?;
        }

        let child = platform::spawn_logged(&spec.exe, &spec.args, &spec.workdir, &spec.log_file)?;
        let pid = child.id();

        Ok(Self {
            child,
            pid,
            log_file: spec.log_file.clone(),
        })
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn is_running(&mut self) -> bool {
        match self.child.try_wait() {
            Ok(Some(_)) => false,
            Ok(None) => true,
            Err(_) => false,
        }
    }

    pub fn stop(&mut self) -> Result<()> {
        if !self.is_running() {
            return Ok(());
        }

        platform::kill_tree(self.pid)?;
        let _ = self.child.wait();
        Ok(())
    }

    pub fn log_tail(&self, max_lines: usize) -> Vec<String> {
        fsutil::tail_lines(&self.log_file, max_lines)
    }

    pub fn log_file(&self) -> PathBuf {
        self.log_file.clone()
    }
}
