use crate::fsutil;
use crate::supervisor::Supervisor;

use super::{trim_message, RepairReport, RepairStatus};

const LOG_SCAN_LINES: usize = 400;

pub fn scan_logs(report: &mut RepairReport, supervisor: &Supervisor) {
    let mut findings = Vec::new();
    for name in ["mysql-error.log", "apache-error.log"] {
        let path = supervisor.paths().logs_dir().join(name);
        let matches: Vec<String> = fsutil::tail_lines(&path, LOG_SCAN_LINES)
            .into_iter()
            .filter(|line| is_problem_line(line))
            .take(2)
            .collect();

        if matches.is_empty() {
            continue;
        }

        findings.push(format!("{name}: {}", matches.join(" | ")));
    }

    if findings.is_empty() {
        report.push(
            "Analisis de registros",
            RepairStatus::Ok,
            String::from("sin errores de corrupcion en los ultimos registros"),
        );
        return;
    }

    report.push(
        "Analisis de registros",
        RepairStatus::Warning,
        trim_message(&findings.join(" ;; "), 420),
    );
}

fn is_problem_line(line: &str) -> bool {
    let lower = line.to_lowercase();
    [
        "corrupt",
        "crashed",
        "innodb: error",
        "checksum",
        "malformed",
        "cannot open",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}
