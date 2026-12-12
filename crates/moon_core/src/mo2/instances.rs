// SPDX-License-Identifier: GPL-3.0-or-later
//
// Written with reference to Mod Organizer 2 (https://github.com/ModOrganizer2/modorganizer):
// - src/instancemanager.cpp (global instances in %LOCALAPPDATA%/ModOrganizer)
// - src/nxmhandler (nxmhandler.ini: the MO2 installations registered for nxm links)

//! MO2's instances on this machine, listed so they can be imported with one click; the INI
//! usually points mods, downloads and profiles at other drives, which import keeps.
//!
//! * Global ones: one folder per instance in `%LOCALAPPDATA%/ModOrganizer`, each with its
//!   `ModOrganizer.ini`.
//! * Portable ones: the `ModOrganizer.ini` next to an MO2 installation. Nothing lists those
//!   installations but `nxmhandler.ini`, where every MO2 that took `nxm://` links is
//!   recorded with its executable.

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
    /// The game's folder (`gamePath`), when set.
    pub game_dir: Option<PathBuf>,
}

/// Where MO2 keeps global instances (`%LOCALAPPDATA%/ModOrganizer`).
pub fn global_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("ModOrganizer"))
}

/// The global instances of MO2, sorted by name. Empty when MO2 was never used.
pub fn global_instances() -> Vec<FoundInstance> {
    global_dir().map_or_else(Vec::new, |dir| instances_in(&dir))
}

/// Every MO2 instance found: the global ones, then the portable ones of the installations
/// `nxmhandler.ini` names (one whose folder is a global instance's data folder is that
/// instance, not another).
pub fn known_instances() -> Vec<FoundInstance> {
    let Some(global) = global_dir() else { return Vec::new() };
    let mut found = instances_in(&global);
    for dir in installation_dirs() {
        let same = |f: &FoundInstance| normalize(&f.base) == normalize(&dir) || normalize(&f.dir) == normalize(&dir);
        if !found.iter().any(same)
            && let Some(portable) = read(&dir)
        {
            found.push(portable);
        }
    }
    found
}

/// The MO2 installations on this machine: the folders of the executables `nxmhandler.ini`
/// lists. Empty when MO2 never handled an `nxm://` link.
pub fn installation_dirs() -> Vec<PathBuf> {
    let Some(global) = global_dir() else { return Vec::new() };
    std::fs::read_to_string(global.join("nxmhandler.ini")).map(|t| installations(&t)).unwrap_or_default()
}

/// The folders of the MO2 executables `nxmhandler.ini` lists (`[handlers]`, `N\executable`).
fn installations(text: &str) -> Vec<PathBuf> {
    let ini = Ini::parse(text);
    let count = ini.get("handlers", "size").and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    (1..=count)
        .filter_map(|i| ini.get("handlers", &format!("{i}\\executable")))
        // Windows paths, cut by hand: `Path::parent` knows no `\` off Windows (tests on CI).
        .filter_map(|exe| exe.trim_matches('"').rsplit_once(['\\', '/']).map(|(dir, _)| PathBuf::from(dir)))
        .collect()
}

/// Instances in `dir`: each subfolder with a readable `ModOrganizer.ini` naming a game.
pub fn instances_in(dir: &Path) -> Vec<FoundInstance> {
    let mut found: Vec<FoundInstance> =
        std::fs::read_dir(dir).into_iter().flatten().filter_map(|e| e.ok()).filter_map(|e| read(&e.path())).collect();
    found.sort_by_cached_key(|f| f.name.to_lowercase());
    found
}

/// The MO2 instance a folder belongs to, as a user picks it: the instance folder itself
/// (with `ModOrganizer.ini`, portable or global), or the data folder of a global instance
/// (its `base_directory`, which has no INI) or any folder inside that (`mods`, `profiles`).
pub fn find(dir: &Path) -> Option<FoundInstance> {
    find_in(dir, &known_instances())
}

fn find_in(dir: &Path, globals: &[FoundInstance]) -> Option<FoundInstance> {
    if let Some(found) = read(dir) {
        return Some(found);
    }
    let picked = normalize(dir);
    // The deepest base containing the folder: a base inside another base wins.
    globals
        .iter()
        .filter(|f| {
            let base = normalize(&f.base);
            picked == base || picked.starts_with(&format!("{base}/"))
        })
        .max_by_key(|f| f.base.as_os_str().len())
        .cloned()
}

/// A path for comparing: `/` separated, no trailing `/`, case-folded (MO2 runs on Windows,
/// where paths ignore case).
fn normalize(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase()
}

fn read(dir: &Path) -> Option<FoundInstance> {
    let text = std::fs::read_to_string(dir.join(INI_FILE)).ok()?;
    let ini = Ini::parse(&text);
    let game = ini.get("General", "gameName").filter(|g| !g.is_empty())?;
    let base = ini
        .get("Settings", "base_directory")
        .filter(|b| !b.is_empty())
        .map_or_else(|| dir.to_path_buf(), PathBuf::from);
    let game_dir = ini.get("General", "gamePath").filter(|g| !g.is_empty()).map(PathBuf::from);
    Some(FoundInstance {
        name: dir.file_name()?.to_string_lossy().into_owned(),
        dir: dir.to_path_buf(),
        game,
        base,
        game_dir,
    })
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

        // The data folder (no INI) and folders inside it lead to the instance.
        for picked in ["D:\\GAME\\MO SSE", "d:/game/mo sse/mods/", "D:/GAME/MO SSE/profiles/Default"] {
            assert_eq!(find_in(Path::new(picked), &found).map(|f| f.name), Some("SkyrimSE".into()), "{picked}");
        }
        assert_eq!(find_in(Path::new("D:/GAME/MO SSE2"), &found), None);
        assert_eq!(find_in(&sse, &[]).map(|f| f.name), Some("SkyrimSE".into()));
    }

    #[test]
    fn reads_the_installations_of_nxmhandler_ini() {
        let ini = "[General]\nnoregister=true\n\n[handlers]\nsize=2\n1\\games=\"skyrimse\"\n\
                   1\\executable=D:\\\\GAME\\\\MO2 SSE\\\\ModOrganizer.exe\n2\\executable=E:/MO2/ModOrganizer.exe\n";
        assert_eq!(installations(ini), [PathBuf::from("D:\\GAME\\MO2 SSE"), PathBuf::from("E:/MO2")]);
    }
}
