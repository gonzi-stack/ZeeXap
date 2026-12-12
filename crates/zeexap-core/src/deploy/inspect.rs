use std::path::PathBuf;

use crate::error::{Result, ZeexapError};
use crate::fsutil;

use super::{ssh, Profile};

const SCRIPT: &str = r#"echo '##sistema'
echo "host=$(hostname 2>/dev/null)"
echo "os=$(. /etc/os-release 2>/dev/null && echo "$PRETTY_NAME")"
echo "kernel=$(uname -r)"
echo "arch=$(uname -m)"
echo "uptime=$(uptime -p 2>/dev/null)"
echo '##recursos'
echo "cpu=$(nproc 2>/dev/null)"
free -h 2>/dev/null | awk '/^Mem:/ {print "memoria=" $3 " de " $2}'
df -h / 2>/dev/null | awk 'NR==2 {print "disco=" $3 " de " $2 " (" $5 " usado)"}'
echo "grupos=$(id -nG 2>/dev/null)"
echo '##contenedores'
for e in docker podman; do
  p=$(command -v "$e" 2>/dev/null) && echo "$e=$($e --version 2>/dev/null | head -n1)"
done
echo '##servicios'
for s in apache2 nginx php mariadb mysqld mysql postgresql; do
  p=$(command -v "$s" 2>/dev/null) && echo "$s=$p"
done
echo '##web'
code=$(curl -s -o /dev/null -w '%{http_code}' --max-time 4 http://127.0.0.1/ 2>/dev/null)
echo "http_local=${code:-sin respuesta}"
echo '##sitios'
ls -1 /etc/nginx/sites-enabled 2>/dev/null | head -n 20 | sed 's/^/nginx=/'
ls -1 /var/www 2>/dev/null | head -n 20 | sed 's/^/www=/'
echo '##puertos'
ss -ltn 2>/dev/null | awk 'NR>1 {print $4}' | sed 's/.*://' | sort -n -u | tr '\n' ' '
echo
echo '##carpetas'
ls -1 "$HOME" 2>/dev/null | head -n 40
echo '##sudo'
sudo -n true 2>/dev/null && echo 'sin_contrasena=si' || echo 'sin_contrasena=no'
echo '##fin'
"#;

const EMPTY_SECTIONS: [(&str, &str); 3] = [
    ("contenedores", "sin Docker ni Podman"),
    ("servicios", "ninguno de los servidores habituales"),
    ("sitios", "sin sitios publicados"),
];

#[derive(Clone, Debug)]
pub struct Item {
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug)]
pub struct Section {
    pub title: String,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub host: String,
    pub user: String,
    pub sections: Vec<Section>,
    pub lines: Vec<String>,
}

impl Report {
    pub fn title(&self) -> String {
        format!("{} ({})", self.host, self.user)
    }

    pub fn summary(&self) -> String {
        let mut parts = Vec::new();

        for section in &self.sections {
            for item in &section.items {
                if item.key == "os" || item.key == "uptime" {
                    parts.push(item.value.clone());
                }
            }
        }

        match parts.is_empty() {
            true => self.title(),
            false => format!("{} - {}", self.title(), parts.join(" - ")),
        }
    }

    pub fn console_lines(&self) -> Vec<String> {
        let mut lines = vec![format!("Servidor {} conectado", self.title())];

        for section in &self.sections {
            let items = section
                .items
                .iter()
                .map(|item| format!("{}: {}", item.key, item.value))
                .collect::<Vec<String>>()
                .join(" | ");

            lines.push(format!("{} - {}", section.title, items));
        }

        lines
    }
}

pub fn inspect(profile: &Profile) -> Result<Report> {
    if !profile.is_ready() {
        return Err(ZeexapError::ServiceUnavailable(String::from(
            "falta el host o el usuario SSH",
        )));
    }

    let script = script_path()?;
    fsutil::atomic_write(&script, SCRIPT)?;

    let output = ssh::run_script(profile, &script);
    let _ = fsutil::remove_if_exists(&script);

    let output = output?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(ZeexapError::Network(match stderr.is_empty() {
            true => String::from("el servidor no respondio al diagnostico"),
            false => stderr,
        }));
    }

    let text = String::from_utf8_lossy(&output.stdout).to_string();
    Ok(parse(&text, &profile.host, &profile.user))
}

pub fn parse(text: &str, host: &str, user: &str) -> Report {
    let mut sections: Vec<Section> = Vec::new();
    let mut current: Option<Section> = None;
    let mut lines: Vec<String> = Vec::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if let Some(title) = trimmed.strip_prefix("##") {
            if title.eq_ignore_ascii_case("fin") {
                break;
            }

            if let Some(section) = current.take() {
                sections.push(section);
            }

            current = Some(Section {
                title: String::from(title),
                items: Vec::new(),
            });
            continue;
        }

        lines.push(trimmed.to_string());

        let section = match current.as_mut() {
            Some(section) => section,
            None => continue,
        };

        let item = match trimmed.split_once('=') {
            Some((key, value)) => Item {
                key: key.trim().to_string(),
                value: value.trim().to_string(),
            },
            None => Item {
                key: String::from("valor"),
                value: trimmed.to_string(),
            },
        };

        section.items.push(item);
    }

    if let Some(section) = current.take() {
        sections.push(section);
    }

    fill_ports(&mut sections);
    name_loose_items(&mut sections);
    fill_empty(&mut sections);

    Report {
        host: host.to_string(),
        user: user.to_string(),
        sections,
        lines,
    }
}

fn fill_ports(sections: &mut [Section]) {
    for section in sections.iter_mut() {
        if section.title != "puertos" {
            continue;
        }

        let ports = section
            .items
            .iter()
            .map(|item| item.value.clone())
            .collect::<Vec<String>>()
            .join(" ");

        section.items = vec![Item {
            key: String::from("abiertos"),
            value: match ports.trim().is_empty() {
                true => String::from("ninguno"),
                false => ports.trim().to_string(),
            },
        }];
    }
}

fn name_loose_items(sections: &mut [Section]) {
    for section in sections.iter_mut() {
        let label = match section.title.as_str() {
            "carpetas" => "carpeta",
            "sitios" => "sitio",
            "puertos" => "puerto",
            _ => continue,
        };

        for item in section.items.iter_mut() {
            if item.key == "valor" {
                item.key = String::from(label);
            }
        }
    }
}

fn fill_empty(sections: &mut [Section]) {
    for section in sections.iter_mut() {
        if !section.items.is_empty() {
            continue;
        }

        let fallback = EMPTY_SECTIONS
            .iter()
            .find(|(name, _)| *name == section.title)
            .map(|(_, text)| (*text).to_string());

        let value = match fallback {
            Some(text) => text,
            None => String::from("nada que mostrar"),
        };

        section.items.push(Item {
            key: String::from("nota"),
            value,
        });
    }
}

fn script_path() -> Result<PathBuf> {
    let dir = std::env::temp_dir().join("zeexap-inspect");
    fsutil::ensure_dir(&dir)?;
    Ok(dir.join("inspect.sh"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "##sistema\nhost=alfredbot\nos=Ubuntu 24.04.4 LTS\n\
        ##contenedores\n##puertos\n22 53 80 3306\n##fin\n";

    #[test]
    fn groups_lines_into_sections() {
        let report = parse(SAMPLE, "1.2.3.4", "ubuntu");
        let titles: Vec<&str> = report
            .sections
            .iter()
            .map(|section| section.title.as_str())
            .collect();

        assert_eq!(titles, vec!["sistema", "contenedores", "puertos"]);
        assert_eq!(report.sections[0].items[1].value, "Ubuntu 24.04.4 LTS");
    }

    #[test]
    fn joins_ports_and_fills_empty_sections() {
        let report = parse(SAMPLE, "1.2.3.4", "ubuntu");
        let ports = &report.sections[2].items[0];
        assert_eq!(ports.key, "abiertos");
        assert_eq!(ports.value, "22 53 80 3306");

        let empty = &report.sections[1].items[0];
        assert_eq!(empty.value, "sin Docker ni Podman");
    }

    #[test]
    fn stops_at_end_marker() {
        let report = parse(SAMPLE, "1.2.3.4", "ubuntu");
        assert!(!report.lines.iter().any(|line| line.contains("##fin")));
        assert_eq!(report.lines.len(), 3);
    }

    #[test]
    fn summary_uses_os_and_uptime() {
        let report = parse(
            "##sistema\nos=Debian 12\nuptime=up 3 days\n##fin\n",
            "mi.vps",
            "root",
        );
        assert!(report.summary().contains("mi.vps"));
        assert!(report.summary().contains("Debian 12"));
    }
}
