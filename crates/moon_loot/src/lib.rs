// SPDX-License-Identifier: GPL-3.0-or-later
//
// Written with reference to Mod Organizer 2's LOOT integration
// (https://github.com/ModOrganizer2/modorganizer, src/loot.cpp and lootcli): which games LOOT
// supports, where LOOT keeps its masterlist, and sorting with the mods' folders as extra
// data folders.

//! Sort a Bethesda game's plugins with LOOT, as MO2's "Sort" button does.
//!
//! Plugins live in the mods' folders, not in the game's data folder, so each plugin is given
//! by its real path and the mods' folders are passed as extra data folders (for the
//! masterlist's file conditions and the plugins' archives). The rules come from the
//! masterlist the LOOT application keeps in `%LOCALAPPDATA%/LOOT/games/<game>/`; this crate
//! does not download anything.
//!
//! Loading whole plugins is the slow part (seconds for a large load order): call [`sort`]
//! off the UI thread.

use std::path::{Path, PathBuf};

use libloot::{Game, GameType};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("LOOT does not support this game")]
    Unsupported,
    #[error("no LOOT masterlist at {0}: run LOOT once for this game to download it")]
    NoMasterlist(PathBuf),
    #[error("LOOT: {0}")]
    Loot(String),
}

/// A game LOOT knows: its type and the folder name LOOT uses for it.
#[derive(Debug, Clone, Copy)]
pub struct LootGame {
    kind: GameType,
    folder: &'static str,
}

impl LootGame {
    /// The LOOT game for one of this app's game ids.
    pub fn for_id(id: &str) -> Option<Self> {
        let (kind, folder) = match id {
            "skyrimse" => (GameType::SkyrimSE, "Skyrim Special Edition"),
            "skyrimvr" => (GameType::SkyrimVR, "Skyrim VR"),
            "skyrim" => (GameType::Skyrim, "Skyrim"),
            "enderalse" => (GameType::SkyrimSE, "Enderal Special Edition"),
            "oblivion" => (GameType::Oblivion, "Oblivion"),
            "morrowind" => (GameType::Morrowind, "Morrowind"),
            "fallout3" => (GameType::Fallout3, "Fallout3"),
            "falloutnv" => (GameType::FalloutNV, "FalloutNV"),
            "fallout4" => (GameType::Fallout4, "Fallout4"),
            "fallout4vr" => (GameType::Fallout4VR, "Fallout4VR"),
            "starfield" => (GameType::Starfield, "Starfield"),
            _ => return None,
        };
        Some(Self { kind, folder })
    }

    /// LOOT's data folder for this game (masterlist, userlist).
    pub fn data_dir(self) -> Option<PathBuf> {
        Some(dirs::data_local_dir()?.join("LOOT").join("games").join(self.folder))
    }
}

/// What a sort needs, gathered from the session on the UI thread.
#[derive(Debug, Clone)]
pub struct Request {
    pub game: LootGame,
    /// The folder with the game's executable.
    pub game_dir: PathBuf,
    /// The game's folder in `%LOCALAPPDATA%` (where it reads `plugins.txt`).
    pub local_dir: Option<PathBuf>,
    /// Every plugin in the current load order: name and real path.
    pub plugins: Vec<(String, PathBuf)>,
    /// The active mods' folders, highest priority first.
    pub data_dirs: Vec<PathBuf>,
}

/// The masterlist, userlist and prelude to load, from LOOT's folders.
fn metadata_files(game: LootGame) -> Result<(PathBuf, Option<PathBuf>, Option<PathBuf>), Error> {
    let dir = game.data_dir().ok_or(Error::Unsupported)?;
    let masterlist = dir.join("masterlist.yaml");
    if !masterlist.is_file() {
        return Err(Error::NoMasterlist(masterlist));
    }
    let userlist = Some(dir.join("userlist.yaml")).filter(|p| p.is_file());
    let prelude =
        dirs::data_local_dir().map(|d| d.join("LOOT").join("prelude").join("prelude.yaml")).filter(|p| p.is_file());
    Ok((masterlist, userlist, prelude))
}

fn loot<E: std::fmt::Display>(e: E) -> Error {
    Error::Loot(e.to_string())
}

/// The sorted load order (plugin names), or why it could not be computed.
///
/// # Errors
/// Unsupported game, no masterlist, or a LOOT error (unreadable plugin, cyclic rules).
pub fn sort(request: &Request) -> Result<Vec<String>, Error> {
    let (masterlist, userlist, prelude) = metadata_files(request.game)?;
    let mut game = match &request.local_dir {
        Some(local) => Game::with_local_path(request.game.kind, &request.game_dir, local),
        None => Game::new(request.game.kind, &request.game_dir),
    }
    .map_err(loot)?;
    game.set_additional_data_paths(request.data_dirs.clone()).map_err(loot)?;
    {
        let database = game.database();
        let mut database = database.write().map_err(loot)?;
        match &prelude {
            Some(prelude) => database.load_masterlist_with_prelude(&masterlist, prelude),
            None => database.load_masterlist(&masterlist),
        }
        .map_err(loot)?;
        if let Some(userlist) = &userlist {
            database.load_userlist(userlist).map_err(loot)?;
        }
    }
    let paths: Vec<&Path> = request.plugins.iter().map(|(_, p)| p.as_path()).collect();
    game.load_plugins(&paths).map_err(loot)?;
    let names: Vec<&str> = request.plugins.iter().map(|(n, _)| n.as_str()).collect();
    game.sort_plugins(&names).map_err(loot)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_games_map_to_loot_folders() {
        assert_eq!(LootGame::for_id("enderalse").map(|g| g.folder), Some("Enderal Special Edition"));
        assert!(LootGame::for_id("cyberpunk2077").is_none());
    }
}
