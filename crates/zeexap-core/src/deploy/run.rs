use std::path::Path;
use std::time::{Duration, Instant};

use crate::error::{Result, ZeexapError};
use crate::layout::StackLayout;

use super::bundle;
use super::compose;
use super::ssh;
use super::Profile;

const DB_START_ATTEMPT: Duration = Duration::from_secs(3);
const DB_START_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Clone, Debug)]
pub struct Options {
    pub profile: Profile,
    pub database_password: String,
    pub simulate: bool,
}

#[derive(Clone, Debug)]
pub struct Summary {
    pub url: String,
    pub backup: Option<String>,
    pub databases: Vec<String>,
    pub simulated: bool,
}

pub fn run(
    stack: &StackLayout,
    my_ini: &Path,
    options: &Options,
    progress: &mut dyn FnMut(&str),
) -> Result<Summary> {
    let profile = &options.profile;

    if !profile.is_ready() {
        return Err(ZeexapError::Config(String::from(
            "completa el host y el usuario SSH",
        )));
    }

    if options.simulate {
        for line in plan(profile).lines() {
            progress(line);
        }
        progress("Simulacion completada, no se subio nada");
        return Ok(simulate(profile));
    }

    validate(profile, &options.database_password)?;

    progress("Comprobando la conexion con el servidor");
    let hello = ssh::test(profile)?;
    progress(&format!("Servidor disponible ({hello})"));

    let remote = profile.remote_dir.clone();

    progress("Verificando el motor de contenedores");
    ssh::run_checked(
        profile,
        &format!(
            "cd {remote} 2>/dev/null || mkdir -p {remote}; cd {remote} && {} version",
            profile.engine.binary()
        ),
    )?;
    progress(&format!(
        "{} disponible en el servidor",
        profile.engine.label()
    ));

    let password = remote_password(profile, &options.database_password)?;
    progress("Escribiendo la configuracion del servidor");
    write_remote_config(profile, &password)?;

    let backup = remote_backup(profile, progress)?;

    progress("Empaquetando tu proyecto y la base de datos");
    let bundle = bundle::build(stack, my_ini, profile, &profile.databases)?;

    progress("Subiendo archivos");
    upload_bundle(profile, &bundle.directory)?;

    progress("Levantando los contenedores (puede tardar unos minutos)");
    ssh::run_checked(
        profile,
        &format!(
            "cd {remote} && {}",
            compose::compose_command(profile, "up -d --build")
        ),
    )?;

    progress("Esperando a la base de datos");
    wait_database(profile)?;

    if !bundle.databases.is_empty() {
        progress("Creando bases de datos");
        create_databases(profile, &bundle.databases)?;

        progress("Importando tablas y datos");
        import_dump(profile)?;
    }

    progress("Reiniciando el sitio publicado");
    let _ = ssh::run(
        profile,
        &format!(
            "cd {remote} && {}",
            compose::compose_command(profile, "restart web")
        ),
    );

    let _ = crate::fsutil::remove_if_exists(&bundle.directory);

    Ok(Summary {
        url: profile.site_url(),
        backup,
        databases: bundle.databases,
        simulated: false,
    })
}

fn validate(profile: &Profile, password: &str) -> Result<()> {
    if !profile.is_ready() {
        return Err(ZeexapError::Config(String::from(
            "completa el host y el usuario SSH",
        )));
    }

    if profile.remote_dir.chars().any(|character| {
        !(character.is_ascii_alphanumeric()
            || character == '/'
            || character == '.'
            || character == '-'
            || character == '_')
    }) {
        return Err(ZeexapError::Config(String::from(
            "la carpeta remota solo admite letras, numeros, punto, guion y barra",
        )));
    }

    if password.trim().is_empty() {
        return Err(ZeexapError::Config(String::from(
            "escribe la contrasena de la base de datos del servidor",
        )));
    }

    Ok(())
}

pub fn plan(profile: &Profile) -> String {
    let mut text = String::new();
    text.push_str(&format!(
        "1. Conectar por SSH a {}@{}:{}\n",
        profile.user, profile.host, profile.ssh_port
    ));
    text.push_str(&format!("2. Crear la carpeta {}\n", profile.remote_dir));
    text.push_str(&format!(
        "3. Comprobar {} en el servidor\n",
        profile.engine.binary()
    ));
    text.push_str("4. Respaldar la base actual del servidor (si ya existe)\n");
    text.push_str("5. Empaquetar htdocs y el volcado de las bases marcadas\n");
    text.push_str(&format!(
        "6. Subir los archivos a {} y escribir .env\n",
        profile.remote_dir
    ));
    text.push_str(&format!(
        "7. {} compose up -d --build\n",
        profile.engine.binary()
    ));
    text.push_str("8. Esperar a la base, crear las bases e importar database.sql\n");
    text.push_str(&format!(
        "9. Reiniciar el sitio y publicarlo en {}\n",
        profile.site_url()
    ));
    text
}

fn simulate(profile: &Profile) -> Summary {
    Summary {
        url: profile.site_url(),
        backup: None,
        databases: profile.databases.clone(),
        simulated: true,
    }
}

fn remote_password(profile: &Profile, provided: &str) -> Result<String> {
    let remote = &profile.remote_dir;
    let output = ssh::run(profile, &format!("cat {remote}/.env 2>/dev/null"))?;

    if !output.status.success() {
        return Ok(provided.trim().to_string());
    }

    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        if let Some(value) = line.trim().strip_prefix("MARIADB_ROOT_PASSWORD=") {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return Ok(trimmed.to_string());
            }
        }
    }

    Ok(provided.trim().to_string())
}

fn write_remote_config(profile: &Profile, password: &str) -> Result<()> {
    let remote = &profile.remote_dir;
    let env = compose::env_file(password);

    ssh::run_checked(profile, &format!("mkdir -p {remote}/backups"))?;
    ssh::run_checked(
        profile,
        &format!(
            "printf '%s' '{env}' > {remote}/.env && chmod 600 {remote}/.env",
            env = env.replace('\'', "'\\''")
        ),
    )?;

    Ok(())
}

fn remote_backup(profile: &Profile, progress: &mut dyn FnMut(&str)) -> Result<Option<String>> {
    let remote = &profile.remote_dir;
    let exists = ssh::run(profile, &format!("test -d {remote}/data && echo si"))?;
    let has_data = String::from_utf8_lossy(&exists.stdout).contains("si");

    if !has_data {
        progress("Primera instalacion: no hay nada que respaldar en el servidor");
        return Ok(None);
    }

    if profile.databases.is_empty() {
        return Ok(None);
    }

    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let name = format!("zeexap-{stamp}.sql");
    progress("Respaldando la base actual del servidor");

    let mut command = format!("cd {remote} && . ./.env && ");
    for database in &profile.databases {
        command.push_str(&format!(
            "{} exec -T -e MYSQL_PWD=\"$MARIADB_ROOT_PASSWORD\" db mariadb-dump -uroot --routines --events --triggers {database} >> backups/{name} 2>/dev/null; ",
            compose::compose_command(profile, "")
        ));
    }

    command.push_str(&format!(
        "ls -1t backups | tail -n +{} | xargs -r rm -f",
        profile.keep_backups + 1
    ));

    let _ = ssh::run(profile, &command);

    Ok(Some(format!("{remote}/backups/{name}")))
}

fn upload_bundle(profile: &Profile, directory: &Path) -> Result<()> {
    let remote = &profile.remote_dir;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");

    let _ = ssh::run(
        profile,
        &format!("cd {remote} && mv htdocs htdocs.antes-{stamp} 2>/dev/null; true"),
    );

    for item in ["htdocs", "database.sql", "docker-compose.yml", "Dockerfile"] {
        let local = directory.join(item);
        ssh::upload(profile, &local, remote, item == "htdocs")?;
    }

    Ok(())
}

fn wait_database(profile: &Profile) -> Result<()> {
    let remote = &profile.remote_dir;
    let deadline = Instant::now() + DB_START_TIMEOUT;

    while Instant::now() < deadline {
        let command = format!(
            "cd {remote} && . ./.env && {} exec -T db mariadb-admin ping -uroot -p\"$MARIADB_ROOT_PASSWORD\" 2>/dev/null",
            compose::compose_command(profile, "")
        );

        let output = ssh::run(profile, &command)?;
        let text = String::from_utf8_lossy(&output.stdout).to_lowercase();
        if output.status.success() && text.contains("alive") {
            return Ok(());
        }

        std::thread::sleep(DB_START_ATTEMPT);
    }

    Err(ZeexapError::Network(String::from(
        "la base de datos del servidor no respondio a tiempo",
    )))
}

fn create_databases(profile: &Profile, databases: &[String]) -> Result<()> {
    let remote = &profile.remote_dir;
    let mut sql = String::new();
    for database in databases {
        sql.push_str(&format!("CREATE DATABASE IF NOT EXISTS `{database}`; "));
    }

    let command = format!(
        "cd {remote} && . ./.env && {} exec -T -e MYSQL_PWD=\"$MARIADB_ROOT_PASSWORD\" db mariadb -uroot -e '{sql}'",
        compose::compose_command(profile, "")
    );

    ssh::run_checked(profile, &command).map(|_| ())
}

fn import_dump(profile: &Profile) -> Result<()> {
    let remote = &profile.remote_dir;
    let command = format!(
        "cd {remote} && . ./.env && {} exec -T -e MYSQL_PWD=\"$MARIADB_ROOT_PASSWORD\" db mariadb -uroot < database.sql",
        compose::compose_command(profile, "")
    );

    ssh::run_checked(profile, &command).map(|_| ())
}
