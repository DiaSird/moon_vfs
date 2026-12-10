//! An instance: one game with its mods, profiles and overwrite directory.
//!
//! The layout below the directories is MO2's (`mods/<name>/`, `profiles/<name>/modlist.txt`,
//! `overwrite/`), so an MO2 instance can be opened in place and the other way around.

mod auto;
pub mod config;
mod profile;

use std::path::{Path, PathBuf};

pub(crate) use self::profile::{MODLIST_FILE, write_atomic};
pub use self::{
    auto::create_from_steam,
    config::{Executable, InstanceConfig},
    profile::Profile,
};
use crate::{
    AppHome, GameDef, GameRegistry,
    error::{Error, IoAt as _, Result, read_toml, write_toml},
};

/// Name of the instance file inside `<home>/instances/<name>/`.
pub const CONFIG_FILE: &str = "instance.toml";

#[derive(Debug, Clone)]
pub struct Instance {
    name: String,
    /// `<home>/instances/<name>`.
    dir: PathBuf,
    pub config: InstanceConfig,
    pub game: GameDef,
}

impl Instance {
    /// Create a new instance and its directories, with an empty `Default` profile.
    ///
    /// # Errors
    /// Fails when the name is taken, the game is unknown, or a directory cannot be created.
    pub fn create(home: &AppHome, games: &GameRegistry, name: &str, config: InstanceConfig) -> Result<Self> {
        let dir = home.instance_dir(name);
        if dir.join(CONFIG_FILE).exists() {
            return Err(Error::InstanceExists(name.to_owned()));
        }
        let game = games.get(&config.game).cloned().ok_or_else(|| Error::UnknownGame(config.game.clone()))?;
        let instance = Self { name: name.to_owned(), dir, config, game };
        instance.save()?;
        for dir in [instance.mods_dir(), instance.overwrite_dir(), instance.downloads_dir()] {
            std::fs::create_dir_all(&dir).at(dir)?;
        }
        let profile = instance.config.selected_profile.clone();
        instance.create_profile(&profile)?;
        Ok(instance)
    }

    /// Open an instance of the home.
    ///
    /// # Errors
    /// Fails when the instance file is missing or invalid, or its game is unknown.
    pub fn open(home: &AppHome, games: &GameRegistry, name: &str) -> Result<Self> {
        let dir = home.instance_dir(name);
        let config: InstanceConfig = read_toml(&dir.join(CONFIG_FILE))?;
        let game = games.get(&config.game).cloned().ok_or_else(|| Error::UnknownGame(config.game.clone()))?;
        Ok(Self { name: name.to_owned(), dir, config, game })
    }

    /// Write `instance.toml`.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn save(&self) -> Result<()> {
        write_toml(&self.dir.join(CONFIG_FILE), &self.config)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn expand(&self, template: &str) -> PathBuf {
        self.config.expand(template, &self.dir)
    }

    pub fn mods_dir(&self) -> PathBuf {
        self.expand(&self.config.mods_dir)
    }

    pub fn profiles_dir(&self) -> PathBuf {
        self.expand(&self.config.profiles_dir)
    }

    pub fn overwrite_dir(&self) -> PathBuf {
        self.expand(&self.config.overwrite_dir)
    }

    pub fn downloads_dir(&self) -> PathBuf {
        self.expand(&self.config.downloads_dir)
    }

    /// The directory the game reads mods from: what the VFS overlays.
    pub fn target_dir(&self) -> PathBuf {
        let data = self.config.data_dir.as_deref().unwrap_or(&self.game.data_dir);
        if data.is_empty() { self.config.game_dir.clone() } else { self.config.game_dir.join(data) }
    }

    /// Directory names in the mods directory, sorted case-insensitively.
    ///
    /// # Errors
    /// Fails when the mods directory cannot be listed.
    pub fn installed_mods(&self) -> Result<Vec<String>> {
        list_dirs(&self.mods_dir())
    }

    /// Profile names, sorted.
    ///
    /// # Errors
    /// Fails when the profiles directory cannot be listed.
    pub fn profile_names(&self) -> Result<Vec<String>> {
        list_dirs(&self.profiles_dir())
    }

    /// Load a profile and reconcile it with the installed mods.
    ///
    /// # Errors
    /// Fails when the profile does not exist or cannot be read.
    pub fn load_profile(&self, name: &str) -> Result<Profile> {
        let dir = self.profiles_dir().join(name);
        if !dir.is_dir() {
            return Err(Error::UnknownProfile(name.to_owned()));
        }
        let mut profile = Profile::load(name, dir)?;
        let installed = self.installed_mods()?;
        profile.mods.reconcile(installed.iter().map(String::as_str));
        Ok(profile)
    }

    /// Create an empty profile (all installed mods, disabled).
    ///
    /// # Errors
    /// Fails when the profile directory cannot be written.
    pub fn create_profile(&self, name: &str) -> Result<Profile> {
        let dir = self.profiles_dir().join(name);
        std::fs::create_dir_all(&dir).at(&dir)?;
        let mut profile = Profile::empty(name, dir);
        profile.mods.reconcile(self.installed_mods()?.iter().map(String::as_str));
        profile.save()?;
        Ok(profile)
    }
}

/// Subdirectory names of `dir`; a missing directory has none.
fn list_dirs(dir: &Path) -> Result<Vec<String>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).at(dir),
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    // Cached key: one lowercase copy per name, not one per comparison.
    names.sort_by_cached_key(|n| n.to_lowercase());
    Ok(names)
}
