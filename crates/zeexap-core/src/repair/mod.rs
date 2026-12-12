mod checks;
mod logs;
mod tables;

use crate::supervisor::Supervisor;

pub use checks::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepairStatus {
    Ok,
    Fixed,
    Warning,
    Failed,
}

impl RepairStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ok => "Correcto",
            Self::Fixed => "Reparado",
            Self::Warning => "Aviso",
            Self::Failed => "Fallo",
        }
    }

    pub fn is_problem(self) -> bool {
        matches!(self, Self::Warning | Self::Failed)
    }
}

#[derive(Clone, Debug)]
pub struct RepairStep {
    pub title: String,
    pub status: RepairStatus,
    pub detail: String,
}

#[derive(Clone, Debug, Default)]
pub struct RepairReport {
    pub steps: Vec<RepairStep>,
}

impl RepairReport {
    pub fn push(
        &mut self,
        title: impl Into<String>,
        status: RepairStatus,
        detail: impl Into<String>,
    ) {
        self.steps.push(RepairStep {
            title: title.into(),
            status,
            detail: detail.into(),
        });
    }

    pub fn problems(&self) -> usize {
        self.steps
            .iter()
            .filter(|step| step.status.is_problem())
            .count()
    }

    pub fn fixed(&self) -> usize {
        self.steps
            .iter()
            .filter(|step| step.status == RepairStatus::Fixed)
            .count()
    }

    pub fn summary(&self) -> String {
        format!(
            "{} verificaciones, {} reparaciones, {} avisos",
            self.steps.len(),
            self.fixed(),
            self.problems()
        )
    }
}

pub fn run(supervisor: &mut Supervisor) -> RepairReport {
    let mut report = RepairReport::default();

    let stack = match supervisor.require_stack() {
        Ok(stack) => stack,
        Err(error) => {
            report.push(
                "Deteccion de la pila",
                RepairStatus::Failed,
                error.to_string(),
            );
            return report;
        }
    };

    checks::check_binaries(&mut report, &stack);
    checks::regenerate_configs(&mut report, supervisor, &stack);
    checks::check_directories(&mut report, supervisor, &stack);
    checks::check_mysql_data(&mut report, &stack);
    checks::clean_stale_runtime(&mut report, supervisor);
    checks::check_ports(&mut report, supervisor);
    checks::safety_backup(&mut report, supervisor, &stack);
    tables::repair_storage_engines(&mut report, supervisor, &stack);
    tables::check_tables(&mut report, supervisor, &stack);
    logs::scan_logs(&mut report, supervisor);

    report
}

pub(crate) fn trim_message(message: &str, limit: usize) -> String {
    let trimmed = message.trim();
    if trimmed.chars().count() <= limit {
        return trimmed.to_string();
    }

    let shortened: String = trimmed.chars().take(limit).collect();
    format!("{shortened}...")
}
