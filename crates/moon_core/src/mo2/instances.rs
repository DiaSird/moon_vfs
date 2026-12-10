// SPDX-License-Identifier: GPL-3.0-or-later
//
// Written with reference to Mod Organizer 2 (https://github.com/ModOrganizer2/modorganizer):
// - src/instancemanager.cpp (global instances in %LOCALAPPDATA%/ModOrganizer)

//! MO2's global instances: one folder per instance in `%LOCALAPPDATA%/ModOrganizer`, each
//! with its `ModOrganizer.ini`. Listed so they can be imported with one click; the INI
//! usually points mods, downloads and profiles at other drives, which import keeps.

use std::path::{Path, PathBuf};

use super::{INI_FILE, ini::Ini};

/// An MO2 instance found on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundInstance {
    /// The folder name: MO2's instance name.
    pub name: String,
    /// The folder holding `ModOrganizer.ini`.
    pub dir: PathBuf,
    /// MO2's game name (`gameName`).
    pub game: String,
    /// Where the instance keeps its data (`base_directory`, or `dir`).
    pub base: PathBuf,
}

/// Where MO2 keeps global instances (`%LOCALAPPDATA%/ModOrganizer`).
pub fn global_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("ModOrganizer"))
}

/// The global instances of MO2, sorted by name. Empty when MO2 was never used.
pub fn global_instances() -> Vec<FoundInstance> {
    global_dir().map_or_else(Vec::new, |dir| instances_in(&dir))
}

/// Instances in `dir`: each subfolder with a readable `ModOrganizer.ini` naming a game.
pub fn instances_in(dir: &Path) -> Vec<FoundInstance> {
    let mut found: Vec<FoundInstance> =
        std::fs::read_dir(dir).into_iter().flatten().filter_map(|e| e.ok()).filter_map(|e| read(&e.path())).collect();
    found.sort_by_cached_key(|f| f.name.to_lowercase());
    found
}

fn read(dir: &Path) -> Option<FoundInstance> {
    let text = std::fs::read_to_string(dir.join(INI_FILE)).ok()?;
    let ini = Ini::parse(&text);
    let game = ini.get("General", "gameName").filter(|g| !g.is_empty())?;
    let base = ini
        .get("Settings", "base_directory")
        .filter(|b| !b.is_empty())
        .map_or_else(|| dir.to_path_buf(), PathBuf::from);
    Some(FoundInstance { name: dir.file_name()?.to_string_lossy().into_owned(), dir: dir.to_path_buf(), game, base })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_folders_with_an_ini() {
        let tmp = tempfile::tempdir().unwrap();
        let sse = tmp.path().join("SkyrimSE");
        std::fs::create_dir_all(&sse).unwrap();
        std::fs::write(
            sse.join(INI_FILE),
            "[General]\ngameName=Skyrim Special Edition\n[Settings]\nbase_directory=D:/GAME/MO SSE\n",
        )
        .unwrap();
        std::fs::create_dir_all(tmp.path().join("cache")).unwrap();
        let found = instances_in(tmp.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "SkyrimSE");
        assert_eq!(found[0].game, "Skyrim Special Edition");
        assert_eq!(found[0].base, PathBuf::from("D:/GAME/MO SSE"));
    }
}
