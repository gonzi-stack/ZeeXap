use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum ZeexapError {
    #[error("error de entrada/salida: {source}")]
    Io { source: std::io::Error },
    #[error("error de entrada/salida en {path}: {source}")]
    IoAt {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("ruta no encontrada: {0}")]
    MissingPath(PathBuf),
    #[error("ejecutable no encontrado: {0}")]
    MissingExecutable(PathBuf),
    #[error("servicio no disponible: {0}")]
    ServiceUnavailable(String),
    #[error("no hay puerto libre a partir de {0}")]
    NoPortAvailable(u16),
    #[error("operacion invalida: {0}")]
    Invalid(String),
    #[error("configuracion invalida: {0}")]
    Config(String),
    #[error("error de backup: {0}")]
    Backup(String),
    #[error("error de red: {0}")]
    Network(String),
    #[error("error de archivo comprimido: {0}")]
    Archive(String),
    #[error("error al ejecutar proceso: {0}")]
    Process(String),
    #[error("error de estado persistido: {0}")]
    State(String),
}

pub type Result<T> = std::result::Result<T, ZeexapError>;

impl ZeexapError {
    pub fn io_at(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::IoAt {
            path: path.into(),
            source,
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }

    pub fn process(message: impl Into<String>) -> Self {
        Self::Process(message.into())
    }
}

impl From<std::io::Error> for ZeexapError {
    fn from(source: std::io::Error) -> Self {
        Self::Io { source }
    }
}

impl From<zip::result::ZipError> for ZeexapError {
    fn from(source: zip::result::ZipError) -> Self {
        Self::Archive(source.to_string())
    }
}

impl From<serde_json::Error> for ZeexapError {
    fn from(source: serde_json::Error) -> Self {
        Self::State(source.to_string())
    }
}
