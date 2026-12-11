//! Where loose files of an archive go, for games whose mods are not laid out like the game:
//! a `.pak` at the top of an Unreal Engine mod belongs in `<Game>/Content/Paks/~mods` (the
//! folder UE games load mod paks from), not next to the executable. Rules come from the game
//! folder (detected) and from the user (asked once per game and extension, then remembered).
//!
//! ```text
//!  archive              rule                                mod
//!  MyMod_P.pak     pak → LiesofP/Content/Paks/~mods    LiesofP/Content/Paks/~mods/MyMod_P.pak
//!  MyMod/x.pak     pak → LiesofP/Content/Paks/~mods    LiesofP/Content/Paks/~mods/MyMod/x.pak
//!  ~mods/x.pak     (a folder of Paks itself)           LiesofP/Content/Paks/~mods/x.pak
//!  LogicMods/x.pak (a folder of Paks itself)           LiesofP/Content/Paks/LogicMods/x.pak
//!  LiesofP/...     (already in place)                  LiesofP/...
//! ```

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    AppHome,
    error::{IoAt as _, Result},
    home::ns,
};

/// Files with extension `ext` (lowercase, no dot) go in `dir`, relative to the game's data
/// folder, `/`-separated; empty: they stay where the archive has them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceRule {
    pub ext: String,
    pub dir: String,
}

/// Files nobody needs placed: documentation and pictures beside the mod.
const DOCS: &[&str] = &["txt", "md", "pdf", "rtf", "doc", "docx", "htm", "html", "url", "jpg", "jpeg", "png", "gif"];

/// Unreal Engine games: `<Project>/Content/Paks` holds the packages (`.pak`, and the IoStore
/// pair `.utoc`/`.ucas` of UE5), mods in its `~mods`; `<Project>/Binaries/Win64` the
/// executable and its DLLs. The engine's own `Engine/` project is not the game.
pub fn detect(data_dir: &Path) -> Vec<PlaceRule> {
    let mut rules = Vec::new();
    let Ok(entries) = std::fs::read_dir(data_dir) else { return rules };
    for entry in entries.filter_map(|e| e.ok()).filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
        let project = entry.file_name().to_string_lossy().into_owned();
        if project.eq_ignore_ascii_case("Engine") {
            continue;
        }
        if entry.path().join("Content/Paks").is_dir() {
            for ext in ["pak", "utoc", "ucas"] {
                rules.push(PlaceRule { ext: ext.into(), dir: format!("{project}/Content/Paks/{MODS}") });
            }
            if entry.path().join("Binaries/Win64").is_dir() {
                rules.push(PlaceRule { ext: "dll".into(), dir: format!("{project}/Binaries/Win64") });
            }
        }
    }
    rules
}

/// The rules of a game: the user's first (remembered answers win), then the detected ones.
pub fn rules(home: &AppHome, game: &str, data_dir: &Path) -> Vec<PlaceRule> {
    let mut rules = remembered(home, game);
    let detected: Vec<PlaceRule> =
        detect(data_dir).into_iter().filter(|d| !rules.iter().any(|r| r.ext == d.ext)).collect();
    rules.extend(detected);
    rules
}

fn remembered(home: &AppHome, game: &str) -> Vec<PlaceRule> {
    home.store().get(ns::PLACE_RULES, game).ok().flatten().unwrap_or_default()
}

/// Remember where files of `rule.ext` go for `game`, replacing an earlier answer.
///
/// # Errors
/// A store error.
pub fn remember(home: &AppHome, game: &str, rule: PlaceRule) -> Result<()> {
    let mut rules = remembered(home, game);
    rules.retain(|r| r.ext != rule.ext);
    rules.push(rule);
    Ok(home.store().put(ns::PLACE_RULES, game, &rules)?)
}

/// The folder in `Content/Paks` UE games load mod paks from.
const MODS: &str = "~mods";

/// A folder that belongs in `Content/Paks` as it is: `~mods` itself, another `~` folder
/// (loaded the same way), or `LogicMods` (Blueprint mods, loaded by UE4SS).
fn is_paks_folder(name: &str) -> bool {
    name.starts_with('~') || name.eq_ignore_ascii_case("LogicMods")
}

fn ext_of(path: &Path) -> Option<String> {
    path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase)
}

/// Every file below `path` (or `path` itself), by extension; `None` when empty.
fn exts_below(path: &Path) -> Vec<Option<String>> {
    if path.is_file() {
        return vec![ext_of(path)];
    }
    let mut out = Vec::new();
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).into_iter().flatten().filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_dir() { stack.push(path) } else { out.push(ext_of(&path)) }
        }
    }
    out
}

/// The rule that claims a top-level entry of a mod: every file under it has the rule's
/// extension (a lone `.pak`, or a `~mods/` folder of them). An entry named like the start of
/// the rule's folder is in place already.
fn claim<'a>(entry: &Path, rules: &'a [PlaceRule]) -> Option<&'a PlaceRule> {
    let name = entry.file_name()?.to_string_lossy();
    let exts = exts_below(entry);
    let first = exts.first()?.as_deref()?;
    // An empty folder: the user said these stay at the mod's top.
    let rule = rules.iter().find(|r| r.ext == first).filter(|r| !r.dir.is_empty())?;
    // Files of a rule's sibling extensions (`.utoc` beside `.ucas`) go to the same folder.
    let same_dir =
        |ext: &Option<String>| ext.as_deref().is_some_and(|e| rules.iter().any(|r| r.ext == e && r.dir == rule.dir));
    let in_place = rule.dir.split('/').next().is_some_and(|start| start.eq_ignore_ascii_case(&name));
    (!in_place && exts.iter().all(same_dir)).then_some(rule)
}

/// Move the top-level entries of `root` that a rule claims into the rule's folder.
///
/// # Errors
/// A file system error.
pub fn apply(root: &Path, rules: &[PlaceRule]) -> Result<()> {
    let entries: Vec<PathBuf> = std::fs::read_dir(root).at(root)?.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    for entry in entries {
        let (Some(rule), Some(name)) = (claim(&entry, rules), entry.file_name()) else { continue };
        // `~mods/x.pak` goes into Paks as it is, not into `~mods/~mods`.
        let paks = rule.dir.strip_suffix(&format!("/{MODS}")).filter(|_| entry.is_dir());
        let dir = match paks {
            Some(paks) if is_paks_folder(&name.to_string_lossy()) => root.join(paks),
            _ => root.join(&rule.dir),
        };
        std::fs::create_dir_all(&dir).at(&dir)?;
        let target = dir.join(name);
        if target.is_dir() && entry.is_dir() {
            // A loose pak placed before made `~mods` already: the two join.
            super::place::merge(&entry, &target)?;
            std::fs::remove_dir_all(&entry).at(&entry)?;
        } else {
            std::fs::rename(&entry, &target).at(&entry)?;
        }
    }
    Ok(())
}

/// Extensions of top-level files that no rule places, that are not documentation, and that
/// the data folder does not explain (no file of that name in it): what to ask the user about.
pub fn unplaced(root: &Path, rules: &[PlaceRule], data_dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(root).into_iter().flatten().filter_map(|e| e.ok()) {
        let path = entry.path();
        let Some(ext) = ext_of(&path).filter(|_| path.is_file()) else { continue };
        let known = DOCS.contains(&ext.as_str())
            || rules.iter().any(|r| r.ext == ext)
            || data_dir.join(entry.file_name()).exists();
        if !known && !out.contains(&ext) {
            out.push(ext);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn ue_game() -> tempfile::TempDir {
        let game = tempfile::tempdir().unwrap();
        fs::create_dir_all(game.path().join("LiesofP/Content/Paks")).unwrap();
        fs::create_dir_all(game.path().join("LiesofP/Binaries/Win64")).unwrap();
        fs::write(game.path().join("LOP.exe"), b"").unwrap();
        game
    }

    #[test]
    fn detects_unreal_folders() {
        let game = ue_game();
        let rules = detect(game.path());
        let dir = |ext: &str| rules.iter().find(|r| r.ext == ext).map(|r| r.dir.as_str());
        assert_eq!(dir("pak"), Some("LiesofP/Content/Paks/~mods"));
        assert_eq!(dir("dll"), Some("LiesofP/Binaries/Win64"));
    }

    #[test]
    fn moves_loose_files_and_folders_of_them_but_not_placed_ones() {
        let game = ue_game();
        let rules = detect(game.path());
        let m = tempfile::tempdir().unwrap();
        let root = m.path();
        fs::write(root.join("A_P.pak"), b"").unwrap();
        fs::create_dir_all(root.join("~mods")).unwrap();
        fs::write(root.join("~mods/B_P.utoc"), b"").unwrap();
        fs::write(root.join("~mods/B_P.ucas"), b"").unwrap();
        fs::create_dir_all(root.join("liesofp/Content/Movies")).unwrap();
        fs::write(root.join("liesofp/Content/Movies/x.pak"), b"").unwrap();
        fs::write(root.join("readme.txt"), b"").unwrap();
        fs::create_dir_all(root.join("LogicMods")).unwrap();
        fs::write(root.join("LogicMods/C.pak"), b"").unwrap();
        fs::create_dir_all(root.join("MyMod")).unwrap();
        fs::write(root.join("MyMod/D.pak"), b"").unwrap();
        apply(root, &rules).unwrap();
        assert!(root.join("LiesofP/Content/Paks/~mods/A_P.pak").is_file());
        assert!(root.join("LiesofP/Content/Paks/~mods/B_P.ucas").is_file());
        assert!(root.join("LiesofP/Content/Paks/LogicMods/C.pak").is_file());
        assert!(root.join("LiesofP/Content/Paks/~mods/MyMod/D.pak").is_file());
        assert!(root.join("liesofp/Content/Movies/x.pak").is_file());
        assert!(root.join("readme.txt").is_file());
    }

    #[test]
    fn asks_only_about_unexplained_files() {
        let game = ue_game();
        let m = tempfile::tempdir().unwrap();
        for name in ["readme.txt", "LOP.exe", "x.pak", "tweak.lua"] {
            fs::write(m.path().join(name), b"").unwrap();
        }
        assert_eq!(unplaced(m.path(), &detect(game.path()), game.path()), ["lua"]);
    }

    #[test]
    fn remembered_rules_win() {
        let tmp = tempfile::tempdir().unwrap();
        let home = AppHome::open(tmp.path().join(".moon_vfs")).unwrap();
        let game = ue_game();
        remember(&home, "lop", PlaceRule { ext: "pak".into(), dir: "LiesofP/Content/Paks/~mods".into() }).unwrap();
        let rules = rules(&home, "lop", game.path());
        assert_eq!(rules.iter().filter(|r| r.ext == "pak").count(), 1);
        assert_eq!(rules[0].dir, "LiesofP/Content/Paks/~mods");
    }
}
