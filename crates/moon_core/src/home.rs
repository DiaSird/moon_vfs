//! The manager's own directory.
//!
//! Portable by design: everything the manager itself owns (instance definitions, themes, user
//! game definitions, GUI settings) lives in `.moon_vfs` next to the executable, so the manager can
//! be carried on a USB drive or kept per game without touching the user profile or registry.
//! The heavy data (mods, downloads, profiles) is *not* stored here: each instance points at its
//! own directories, which may be on other drives (as MO2 does with `base_directory`).
//!
//! ```text
//! <exe dir>/.moon_vfs/
//!   instances/<name>/instance.toml   one file per instance (see `instance::config`)
//!   games/*.toml                     extra game definitions (see `game`)
//!   themes/*.toml                    GUI themes
//!   gui.toml                         GUI state
//! ```

use std::path::{Path, PathBuf};

use crate::error::{IoAt as _, Result};

/// Name of the manager directory next to the executable.
pub const HOME_DIR_NAME: &str = ".moon_vfs";

/// Environment variable that overrides the home directory (tests, several setups side by side).
pub const HOME_ENV: &str = "MOON_VFS_HOME";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppHome {
    root: PathBuf,
}

impl AppHome {
    /// `$MOON_VFS_HOME`, or `<exe dir>/.moon_vfs`.
    ///
    /// # Errors
    /// Fails when the executable's path cannot be determined and no override is set.
    pub fn portable() -> Result<Self> {
        if let Some(root) = std::env::var_os(HOME_ENV) {
            return Ok(Self::at(root));
        }
        let exe = std::env::current_exe().at("<current exe>")?;
        let dir = exe.parent().unwrap_or(Path::new("."));
        Ok(Self::at(dir.join(HOME_DIR_NAME)))
    }

    /// A home at an explicit directory.
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn instances_dir(&self) -> PathBuf {
        self.root.join("instances")
    }

    pub fn instance_dir(&self, name: &str) -> PathBuf {
        self.instances_dir().join(name)
    }

    pub fn games_dir(&self) -> PathBuf {
        self.root.join("games")
    }

    pub fn themes_dir(&self) -> PathBuf {
        self.root.join("themes")
    }

    /// A settings file of a front end (`gui.toml`, ...).
    pub fn settings_file(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    /// Names of the instances, sorted. Missing home = no instances.
    ///
    /// # Errors
    /// Fails when the instances directory exists but cannot be listed.
    pub fn instance_names(&self) -> Result<Vec<String>> {
        let dir = self.instances_dir();
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e).at(dir),
        };
        let mut names: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter(|e| e.path().join(crate::instance::CONFIG_FILE).is_file())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        // Cached key: one lowercase copy per name, not one per comparison.
        names.sort_by_cached_key(|n| n.to_lowercase());
        Ok(names)
    }
}
