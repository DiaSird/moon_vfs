//! The record of a deployment, so it can be undone exactly.
//!
//! Without it, undeploying would have to guess which files in the game directory came from
//! mods, and a wrong guess deletes game files. The manifest is written even when a deployment
//! fails half way, because the half that succeeded still has to be removable.
//!
//! Stored as MessagePack with field names: a deployment of a large mod setup lists hundreds of
//! thousands of paths, which is several times faster to read and write than JSON, while a
//! record written by an older version still reads after a field is added.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, IoAt as _, Result};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    /// The directory deployed into.
    pub target: PathBuf,
    /// Files placed into `target` (relative, `/` separated).
    pub files: Vec<String>,
    /// Of those, the ones that replaced an existing file; the original is in the backup dir.
    pub backups: Vec<String>,
    /// Directories created in `target`, parents before children.
    pub dirs: Vec<String>,
}

impl Manifest {
    /// Read a manifest; `None` when there is none (nothing deployed).
    ///
    /// # Errors
    /// Fails when the file exists but cannot be read or parsed.
    pub fn load(path: &Path) -> Result<Option<Self>> {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).at(path),
        };
        rmp_serde::from_slice(&bytes)
            .map(Some)
            .map_err(|source| Error::ManifestDecode { path: path.to_path_buf(), source })
    }

    /// # Errors
    /// Fails when the file cannot be written.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).at(dir)?;
        }
        let bytes = rmp_serde::to_vec_named(self)
            .map_err(|source| Error::ManifestEncode { path: path.to_path_buf(), source })?;
        std::fs::write(path, bytes).at(path)
    }
}
