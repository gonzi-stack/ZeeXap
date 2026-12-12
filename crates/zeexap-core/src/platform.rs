use std::fs::OpenOptions;
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};

use crate::error::{Result, ZeexapError};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn configure_hidden(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
}

pub fn spawn_logged(exe: &Path, args: &[String], workdir: &Path, log_file: &Path) -> Result<Child> {
    ensure_executable(exe)?;

    let mut command = Command::new(exe);
    command.args(args).current_dir(workdir);
    configure_hidden(&mut command);
    attach_log(&mut command, log_file);

    command
        .spawn()
        .map_err(|error| ZeexapError::io_at(exe, error))
}

fn ensure_executable(exe: &Path) -> Result<()> {
    if exe.components().count() > 1 && !exe.exists() {
        return Err(ZeexapError::MissingExecutable(exe.to_path_buf()));
    }

    Ok(())
}

fn attach_log(command: &mut Command, log_file: &Path) {
    if let Some(parent) = log_file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let stdout = open_append(log_file);
    let stderr = match log_file.exists() {
        true => open_append(log_file),
        false => None,
    };

    command.stdout(stdout.unwrap_or_else(Stdio::null));
    command.stderr(stderr.unwrap_or_else(Stdio::null));
}

fn open_append(path: &Path) -> Option<Stdio> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .ok()?;
    Some(Stdio::from(file))
}

pub fn run_output(exe: &Path, args: &[String], workdir: Option<&Path>) -> Result<Output> {
    ensure_executable(exe)?;

    let mut command = Command::new(exe);
    command.args(args);
    if let Some(workdir) = workdir {
        command.current_dir(workdir);
    }
    configure_hidden(&mut command);

    command
        .output()
        .map_err(|error| ZeexapError::io_at(exe, error))
}

pub fn run_with_stdin(exe: &Path, args: &[String], stdin_file: &Path) -> Result<Output> {
    ensure_executable(exe)?;

    let input =
        std::fs::File::open(stdin_file).map_err(|error| ZeexapError::io_at(stdin_file, error))?;

    let mut command = Command::new(exe);
    command.args(args).stdin(Stdio::from(input));
    configure_hidden(&mut command);

    command
        .output()
        .map_err(|error| ZeexapError::io_at(exe, error))
}

pub fn kill_tree(pid: u32) -> Result<()> {
    #[cfg(windows)]
    {
        let args = vec![
            String::from("/PID"),
            pid.to_string(),
            String::from("/T"),
            String::from("/F"),
        ];
        let output = run_output(Path::new("taskkill"), &args, None)?;
        if output.status.success() {
            return Ok(());
        }

        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        if stderr.contains("not found") || stderr.contains("no se encuentra") {
            return Ok(());
        }

        Err(ZeexapError::process(stderr))
    }

    #[cfg(unix)]
    {
        let args = vec![String::from("-TERM"), pid.to_string()];
        let _ = run_output(Path::new("kill"), &args, None);
        for _ in 0..30 {
            if !pid_alive(pid) {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }

        let hard = vec![String::from("-KILL"), pid.to_string()];
        let _ = run_output(Path::new("kill"), &hard, None);
        Ok(())
    }
}

pub fn pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }

    #[cfg(windows)]
    {
        let args = vec![
            String::from("/FI"),
            format!("PID eq {pid}"),
            String::from("/NH"),
            String::from("/FO"),
            String::from("CSV"),
        ];
        let output = match run_output(Path::new("tasklist"), &args, None) {
            Ok(output) => output,
            Err(_) => return false,
        };

        let text = String::from_utf8_lossy(&output.stdout);
        text.contains(&format!("\"{pid}\""))
    }

    #[cfg(unix)]
    {
        let args = vec![String::from("-0"), pid.to_string()];
        match run_output(Path::new("kill"), &args, None) {
            Ok(output) => output.status.success(),
            Err(_) => false,
        }
    }
}

pub fn listening_port_of(pid: u32) -> Option<u16> {
    #[cfg(windows)]
    {
        let args = vec![
            String::from("-ano"),
            String::from("-p"),
            String::from("tcp"),
        ];
        let output = run_output(Path::new("netstat"), &args, None).ok()?;
        let text = String::from_utf8_lossy(&output.stdout);

        for line in text.lines() {
            if !line.contains("LISTENING") {
                continue;
            }

            let owner = line.split_whitespace().last()?.parse::<u32>().ok()?;
            if owner != pid {
                continue;
            }

            let local = line.split_whitespace().nth(1)?;
            let port = local.rsplit(':').next()?.parse::<u16>().ok()?;
            return Some(port);
        }

        None
    }

    #[cfg(unix)]
    {
        let args = vec![String::from("-ltnp")];
        let output = run_output(Path::new("ss"), &args, None).ok()?;
        let text = String::from_utf8_lossy(&output.stdout);
        let needle = format!("pid={pid},");

        for line in text.lines() {
            if !line.contains(&needle) {
                continue;
            }

            let local = line.split_whitespace().nth(3)?;
            let port = local.rsplit(':').next()?.parse::<u16>().ok()?;
            return Some(port);
        }

        None
    }
}

pub fn processes_with_executable(image_name: &str, target: &Path) -> Vec<u32> {
    let expected = target.to_string_lossy().to_lowercase().replace('/', "\\");

    #[cfg(windows)]
    {
        let script = format!(
            "Get-CimInstance Win32_Process -Filter \"name='{image_name}'\" | ForEach-Object {{ \"$($_.ProcessId)|$($_.ExecutablePath)\" }}"
        );
        let args = vec![
            String::from("-NoProfile"),
            String::from("-NonInteractive"),
            String::from("-Command"),
            script,
        ];

        let output = match run_output(Path::new("powershell"), &args, None) {
            Ok(output) => output,
            Err(_) => return Vec::new(),
        };

        parse_process_list(&String::from_utf8_lossy(&output.stdout), &expected)
    }

    #[cfg(unix)]
    {
        let args = vec![String::from("-eo"), String::from("pid=,args=")];
        let output = match run_output(Path::new("ps"), &args, None) {
            Ok(output) => output,
            Err(_) => return Vec::new(),
        };

        let text = String::from_utf8_lossy(&output.stdout);
        let mut pids = Vec::new();
        for line in text.lines() {
            let mut parts = line.split_whitespace();
            let pid = match parts.next().and_then(|value| value.parse::<u32>().ok()) {
                Some(pid) => pid,
                None => continue,
            };

            if !line.contains(&expected) {
                continue;
            }

            pids.push(pid);
        }

        pids
    }
}

#[cfg(windows)]
fn parse_process_list(text: &str, expected_path: &str) -> Vec<u32> {
    let mut pids = Vec::new();
    for line in text.lines() {
        let mut parts = line.splitn(2, '|');
        let pid = match parts
            .next()
            .and_then(|value| value.trim().parse::<u32>().ok())
        {
            Some(pid) => pid,
            None => continue,
        };

        let executable = parts
            .next()
            .unwrap_or_default()
            .trim()
            .to_lowercase()
            .replace('/', "\\");
        if executable != expected_path {
            continue;
        }

        pids.push(pid);
    }

    pids
}

pub fn pid_on_port(port: u16) -> Option<u32> {
    #[cfg(windows)]
    {
        parse_pid_from_netstat(port)
    }

    #[cfg(unix)]
    {
        return parse_pid_from_ss(port);
    }
}

#[cfg(windows)]
fn parse_pid_from_netstat(port: u16) -> Option<u32> {
    let args = vec![
        String::from("-ano"),
        String::from("-p"),
        String::from("tcp"),
    ];
    let output = run_output(Path::new("netstat"), &args, None).ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let needle = format!(":{port} ");

    for line in text.lines() {
        if !line.contains("LISTENING") {
            continue;
        }
        if !line.contains(&needle) {
            continue;
        }

        let pid = line.split_whitespace().last()?.parse::<u32>().ok()?;
        return Some(pid);
    }

    None
}

#[cfg(unix)]
fn parse_pid_from_ss(port: u16) -> Option<u32> {
    let args = vec![String::from("-ltnp")];
    let output = run_output(Path::new("ss"), &args, None).ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let needle = format!(":{port} ");

    for line in text.lines() {
        if !line.contains(&needle) {
            continue;
        }
        let start = line.find("pid=")? + 4;
        let rest = &line[start..];
        let end = rest.find(',')?;
        return rest[..end].parse::<u32>().ok();
    }

    None
}

pub fn open_target(target: &str) -> Result<()> {
    #[cfg(windows)]
    {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", "", target]);
        configure_hidden(&mut command);
        command
            .spawn()
            .map(|_| ())
            .map_err(|error| ZeexapError::process(error.to_string()))
    }

    #[cfg(unix)]
    {
        Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map(|_| ())
            .map_err(|error| ZeexapError::process(error.to_string()))
    }
}

pub fn shell_quote(value: &str) -> String {
    format!("\"{value}\"")
}
