//! Defining a new game from its install directory, without code.
//!
//! In MO2 supporting a new game means writing a Python plugin. Here a game is data
//! ([`GameDef`]), and this module provides what a "new game" dialog needs to fill it in from
//! a Steam app the user picks: guesses for the directory to virtualize and the executables,
//! and saving the result as `<home>/games/<id>.toml` so it behaves like a built-in game.

use std::path::{Path, PathBuf};

use super::{ExecutableDef, GameDef, GameFile, GameRegistry};
use crate::error::{Result, write_toml};

/// Data directory names used by popular engines, most specific first.
const DATA_DIR_GUESSES: &[&str] = &["Data", "Data Files", "Content/Paks/~mods", "Mods", "mods"];

/// File name endings of programs worth offering as executables.
const PROGRAM_SUFFIXES: &[&str] = &[".exe", ".sh", ".x86_64"];

/// How deep below the game root programs are searched (`bin/x64/Game.exe` is depth 3).
const PROGRAM_DEPTH: usize = 3;

impl GameDef {
    /// A definition with guessed values for a game installed at `game_dir`.
    pub fn guess(name: &str, steam_app_id: Option<u32>, game_dir: &Path) -> Self {
        let executables = find_programs(game_dir)
            .into_iter()
            .map(|binary| ExecutableDef { title: title_of(&binary), binary })
            .collect();
        Self {
            id: slug(name),
            name: name.to_owned(),
            steam_app_id,
            data_dir: guess_data_dir(game_dir),
            mo2_names: vec![name.to_owned()],
            executables,
        }
    }
}

impl GameRegistry {
    /// Save a user definition as `<games_dir>/<id>.toml` and register it.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn save_user_game(&mut self, games_dir: &Path, game: GameDef) -> Result<PathBuf> {
        let path = games_dir.join(format!("{}.toml", game.id));
        write_toml(&path, &GameFile { game: vec![game.clone()] })?;
        self.insert(game);
        Ok(path)
    }
}

/// The first well-known data directory that exists, or `""` (the game root).
pub fn guess_data_dir(game_dir: &Path) -> String {
    DATA_DIR_GUESSES.iter().find(|d| game_dir.join(d).is_dir()).map_or_else(String::new, |d| (*d).to_owned())
}

/// Subdirectories of `dir`, sorted: one level of the folder picker.
pub fn subdirs(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    // Cached key: one lowercase copy per name, not one per comparison.
    names.sort_by_cached_key(|n| n.to_lowercase());
    names
}

/// Programs below `game_dir` (relative, `/` separated), shallow ones first.
pub fn find_programs(game_dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut level = vec![String::new()];
    for _ in 0..PROGRAM_DEPTH {
        let mut next = Vec::new();
        for rel in level {
            let Ok(entries) = std::fs::read_dir(game_dir.join(&rel)) else { continue };
            for entry in entries.filter_map(|e| e.ok()) {
                let Ok(name) = entry.file_name().into_string() else { continue };
                let child = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    next.push(child);
                } else if is_program(&name) {
                    found.push(child);
                }
            }
        }
        level = next;
    }
    found
}

fn is_program(name: &str) -> bool {
    let lower = name.to_lowercase();
    // Installers and crash reporters are never what the user wants to start.
    let noise = ["unins", "crash", "redist", "vc_", "dxsetup", "setup"].iter().any(|n| lower.contains(n));
    !noise && PROGRAM_SUFFIXES.iter().any(|s| lower.ends_with(s))
}

fn title_of(binary: &str) -> String {
    let file = binary.rsplit('/').next().unwrap_or(binary);
    file.rsplit_once('.').map_or(file, |(stem, _)| stem).to_owned()
}

/// A stable id from a display name: lowercase ASCII letters and digits.
pub fn slug(name: &str) -> String {
    let id: String = name.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_lowercase()).collect();
    if id.is_empty() { "game".to_owned() } else { id }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_from_install_dir_and_saves() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("game");
        std::fs::create_dir_all(game.join("Data")).unwrap();
        std::fs::create_dir_all(game.join("bin/x64")).unwrap();
        for f in ["bin/x64/My Game.exe", "unins000.exe", "readme.txt"] {
            std::fs::write(game.join(f), "").unwrap();
        }

        let def = GameDef::guess("My Game: Remastered", Some(42), &game);
        assert_eq!(def.id, "mygameremastered");
        assert_eq!(def.data_dir, "Data");
        assert_eq!(def.executables, [ExecutableDef { title: "My Game".into(), binary: "bin/x64/My Game.exe".into() }]);

        let games_dir = dir.path().join("games");
        let mut registry = GameRegistry::default();
        registry.save_user_game(&games_dir, def.clone()).unwrap();
        assert_eq!(GameRegistry::load(&games_dir).unwrap().get(&def.id), Some(&def));
        assert_eq!(subdirs(&game), ["bin", "Data"]);
    }
}
