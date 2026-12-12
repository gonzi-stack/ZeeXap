use super::Profile;

const DOCKERFILE: &str = r#"FROM php:8.2-apache
RUN docker-php-ext-install mysqli pdo_mysql
"#;

pub fn dockerfile() -> String {
    DOCKERFILE.to_string()
}

pub fn compose(profile: &Profile, database: &str) -> String {
    let mut text = String::new();
    text.push_str("services:\n");
    text.push_str("  web:\n");
    text.push_str("    build: .\n");
    text.push_str("    restart: unless-stopped\n");
    text.push_str("    ports:\n");
    text.push_str(&format!("      - \"{}:80\"\n", profile.web_port));
    text.push_str("    volumes:\n");
    text.push_str("      - ./htdocs:/var/www/html\n");
    text.push_str("    depends_on:\n");
    text.push_str("      - db\n");
    text.push('\n');
    text.push_str("  db:\n");
    text.push_str("    image: mariadb:10.11\n");
    text.push_str("    restart: unless-stopped\n");
    text.push_str("    environment:\n");
    text.push_str("      MARIADB_ROOT_PASSWORD: \"${MARIADB_ROOT_PASSWORD}\"\n");
    text.push_str(&format!("      MARIADB_DATABASE: \"{database}\"\n"));
    text.push_str("    volumes:\n");
    text.push_str("      - ./data:/var/lib/mysql\n");

    text
}

pub fn env_file(password: &str) -> String {
    format!("MARIADB_ROOT_PASSWORD={password}\n")
}

pub fn compose_command(profile: &Profile, rest: &str) -> String {
    format!("{} compose {rest}", profile.engine.binary())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compose_exposes_web_port_and_keeps_db_private() {
        let profile = Profile {
            web_port: 8088,
            ..Profile::default()
        };
        let text = compose(&profile, "mi_base");

        assert!(text.contains("\"8088:80\""));
        assert!(text.contains("MARIADB_DATABASE: \"mi_base\""));
        assert!(!text.contains("3306:3306"));
    }

    #[test]
    fn compose_appends_engine_binary() {
        let profile = Profile {
            engine: super::super::Engine::Podman,
            ..Profile::default()
        };
        assert!(compose_command(&profile, "up -d").starts_with("podman compose"));
    }
}
