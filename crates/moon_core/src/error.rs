//! Errors of the model.
//!
//! Every I/O error carries the path it happened on: "file not found" alone is useless to a user
//! whose mods are spread over several drives.

use std::path::PathBuf;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },

    #[error("{path}: invalid TOML: {source}")]
    TomlDe { path: PathBuf, source: Box<toml::de::Error> },

    #[error("cannot serialize settings: {0}")]
    TomlSer(#[from] toml::ser::Error),

    #[error("unknown game `{0}`")]
    UnknownGame(String),

    #[error("instance `{0}` already exists")]
    InstanceExists(String),

    #[error("profile `{0}` does not exist")]
    UnknownProfile(String),

    #[error("{0}")]
    Invalid(String),
}

/// Attach a path to an I/O result: `fs::read(&p).at(&p)?`.
pub(crate) trait IoAt<T> {
    fn at(self, path: impl Into<PathBuf>) -> Result<T>;
}

impl<T> IoAt<T> for std::io::Result<T> {
    fn at(self, path: impl Into<PathBuf>) -> Result<T> {
        self.map_err(|source| Error::Io { path: path.into(), source })
    }
}

/// Read and parse a TOML file.
pub(crate) fn read_toml<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Result<T> {
    let text = std::fs::read_to_string(path).at(path)?;
    toml::from_str(&text).map_err(|source| Error::TomlDe { path: path.to_path_buf(), source: Box::new(source) })
}

/// Serialize and write a TOML file, creating its directory.
pub(crate) fn write_toml<T: serde::Serialize>(path: &std::path::Path, value: &T) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).at(dir)?;
    }
    std::fs::write(path, toml::to_string_pretty(value)?).at(path)
}
