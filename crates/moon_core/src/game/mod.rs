//! Supported games.
//!
//! A game definition is data, not code: adding a game must not need a new release. Built-in
//! definitions cover the common games; users add or override games with TOML files in
//! `<home>/games/*.toml`:
//!
//! ```toml
//! [[game]]
//! id = "mygame"
//! name = "My Game"
//! steam_app_id = 123456
//! data_dir = "Data"          # "" when mods go into the game's root directory
//! mo2_names = ["My Game"]    # MO2's `gameName`, used when importing MO2 instances
//! executables = [{ title = "My Game", binary = "MyGame.exe" }]
//! ```

pub mod author;
mod builtin;

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{IoAt as _, Result, read_toml};

/// A program a game ships with, relative to the game directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutableDef {
    pub title: String,
    pub binary: String,
}

/// Everything the manager needs to know about a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameDef {
    /// Short stable id stored in instance files (`skyrimse`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Used to find the game automatically (see `moon_steam`).
    #[serde(default)]
    pub steam_app_id: Option<u32>,
    /// Directory below the game root that mods are overlaid onto; empty = the root itself.
    #[serde(default)]
    pub data_dir: String,
    /// MO2's names for the game (`gameName` in `ModOrganizer.ini`).
    #[serde(default)]
    pub mo2_names: Vec<String>,
    #[serde(default)]
    pub executables: Vec<ExecutableDef>,
}

/// The content of a `games/*.toml` file.
#[derive(Debug, Serialize, Deserialize)]
struct GameFile {
    #[serde(default)]
    game: Vec<GameDef>,
}

/// All known games: built-in ones, then user files (a user definition with a built-in id
/// replaces it, so a wrong built-in can be fixed without waiting for a release).
#[derive(Debug, Clone)]
pub struct GameRegistry {
    games: Vec<GameDef>,
}

impl Default for GameRegistry {
    fn default() -> Self {
        Self { games: builtin::games() }
    }
}

impl GameRegistry {
    /// Built-in games, then the hand-written `<home>/games/*.toml`, then the games made in a
    /// front end (stored), each replacing an earlier one with the same id.
    ///
    /// # Errors
    /// Fails on an unreadable or invalid file: a silently ignored typo would make a game
    /// "disappear" with no hint why.
    pub fn load(home: &crate::AppHome) -> Result<Self> {
        let mut registry = Self::from_dir(&home.games_dir())?;
        let store = home.store();
        for id in store.keys(crate::home::ns::GAME)? {
            if let Some(game) = store.get(crate::home::ns::GAME, &id)? {
                registry.insert(game);
            }
        }
        Ok(registry)
    }

    /// Built-in games plus every `*.toml` in `dir` (a missing directory is fine).
    ///
    /// # Errors
    /// See [`Self::load`].
    pub fn from_dir(dir: &Path) -> Result<Self> {
        let mut registry = Self::default();
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(registry),
            Err(e) => return Err(e).at(dir),
        };
        let mut files: Vec<_> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        files.retain(|p| p.extension().is_some_and(|x| x == "toml"));
        files.sort(); // deterministic override order
        for file in files {
            let parsed: GameFile = read_toml(&file)?;
            parsed.game.into_iter().for_each(|g| registry.insert(g));
        }
        Ok(registry)
    }

    /// Add a game, replacing one with the same id.
    pub fn insert(&mut self, game: GameDef) {
        match self.games.iter_mut().find(|g| g.id == game.id) {
            Some(slot) => *slot = game,
            None => self.games.push(game),
        }
    }

    pub fn all(&self) -> &[GameDef] {
        &self.games
    }

    pub fn get(&self, id: &str) -> Option<&GameDef> {
        self.games.iter().find(|g| g.id.eq_ignore_ascii_case(id))
    }

    /// The game MO2 calls `mo2_name`.
    pub fn by_mo2_name(&self, mo2_name: &str) -> Option<&GameDef> {
        self.games.iter().find(|g| g.mo2_names.iter().any(|n| n.eq_ignore_ascii_case(mo2_name)))
    }

    /// Games installed through Steam, with their install directories.
    pub fn detect_steam(&self, steam: &moon_steam::Steam) -> Vec<(&GameDef, moon_steam::AppInstall)> {
        self.games.iter().filter_map(|g| Some((g, steam.find_app(g.steam_app_id?)?))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_file_overrides_builtin() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("a.toml"),
            "[[game]]\nid = \"skyrimse\"\nname = \"Custom\"\n\n[[game]]\nid = \"new\"\nname = \"New\"\n",
        )
        .unwrap();
        let reg = GameRegistry::from_dir(dir.path()).unwrap();
        assert_eq!(reg.get("skyrimse").unwrap().name, "Custom");
        assert!(reg.get("new").is_some());
        assert_eq!(reg.by_mo2_name("Fallout 4").unwrap().id, "fallout4");
    }
}
