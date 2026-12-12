//! The game's own folders outside the game directory (documents, saves), from the path
//! templates of its definition, in MO2's placeholders.
//!
//! A template may name folders by pattern (`*`, `?`): Steam keeps cloud saves under the
//! user's account number, `%STEAM%/userdata/*/<app id>/remote`, which no template can spell
//! (MO2's game plugins list those folders in code).

use std::path::{Component, Path, PathBuf};

use super::Instance;
use crate::GameDef;

/// The variables a path template may start with, in the order [`expand`] tries them. Plugin
/// types and the game editor offer them; a test keeps the plugin types in step.
pub const PATH_VARIABLES: [&str; 7] =
    ["%GAME_PATH%", "%GAME_DOCUMENTS%", "%DOCUMENTS%", "%USERPROFILE%", "%LOCALAPPDATA%", "%APPDATA%", "%STEAM%"];

/// Expand `template`, which may start with one of [`PATH_VARIABLES`]: the game folder, the
/// game's documents folder, Documents, the user's folder, `AppData/Local`, `AppData/Roaming`,
/// the Steam client's folder. `None` when it uses a folder that is unknown here, or is
/// empty. `..` is resolved, as MO2's templates use it (`%GAME_DOCUMENTS%/../../SaveGames`).
pub(crate) fn expand(template: &str, game: &Path, game_documents: Option<&Path>) -> Option<PathBuf> {
    if template.trim().is_empty() {
        return None;
    }
    let template = template.replace('\\', "/");
    let Some(at) = PATH_VARIABLES.iter().position(|var| template.starts_with(var)) else {
        if template.contains('%') {
            return None;
        }
        return Some(below(PathBuf::new(), &template));
    };
    let base = match at {
        0 => Some(game.to_path_buf()),
        1 => game_documents.map(Path::to_path_buf),
        2 => dirs::document_dir(),
        3 => dirs::home_dir(),
        4 => dirs::data_local_dir(),
        5 => dirs::data_dir(),
        _ => moon_steam::steam_roots().into_iter().next(),
    }?;
    Some(below(base, &template[PATH_VARIABLES[at].len()..]))
}

/// `rest` below `base`, with `..` resolved.
fn below(base: PathBuf, rest: &str) -> PathBuf {
    let mut out = base;
    for part in Path::new(rest.trim_start_matches('/')).components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(name) => out.push(name),
            _ => {}
        }
    }
    out
}

impl GameDef {
    /// The game's documents folder (Bethesda: `Documents/My Games/<game>`), for the game
    /// installed in `game_dir`.
    pub fn documents_dir_in(&self, game_dir: &Path) -> Option<PathBuf> {
        expand(&self.documents_dir, game_dir, None)
    }

    /// The saves template in use: the definition's, else the Steam Cloud folder of a Steam
    /// game.
    pub fn saves_template(&self) -> String {
        match (self.saves_dir.trim(), self.steam_ids.first()) {
            ("", Some(id)) => format!("%STEAM%/userdata/*/{id}/remote"),
            (template, _) => template.to_owned(),
        }
    }

    /// Where the game installed in `game_dir` writes its saves. Patterns pick the folder
    /// written last (the Steam account played last, on a shared computer).
    pub fn saves_dir_in(&self, game_dir: &Path) -> Option<PathBuf> {
        let docs = self.documents_dir_in(game_dir);
        resolve(expand(&self.saves_template(), game_dir, docs.as_deref())?)
    }
}

impl Instance {
    /// The game's documents folder (Bethesda: `Documents/My Games/<game>`).
    pub fn game_documents_dir(&self) -> Option<PathBuf> {
        self.game.documents_dir_in(&self.config.game_dir)
    }

    /// Where the game writes its saves. A Steam game without a saves folder in its definition
    /// gets its Steam Cloud folder, when there is one.
    pub fn saves_dir(&self) -> Option<PathBuf> {
        self.game.saves_dir_in(&self.config.game_dir)
    }

    /// Whether the game has a saves folder to show, without looking for it.
    pub fn has_saves(&self) -> bool {
        !self.game.saves_dir.trim().is_empty() || !self.game.steam_ids.is_empty()
    }
}

/// `path` with its pattern parts (`*`, `?`) matched against the folders on disk: the most
/// recently changed existing match. A path without patterns is returned as it is.
fn resolve(path: PathBuf) -> Option<PathBuf> {
    let is_pattern = |s: &str| s.contains(['*', '?']);
    if !is_pattern(&path.to_string_lossy()) {
        return Some(path);
    }
    let mut found = vec![PathBuf::new()];
    for part in path.components() {
        let name = part.as_os_str().to_string_lossy();
        if !is_pattern(&name) {
            found.iter_mut().for_each(|f| f.push(part));
            continue;
        }
        found = found
            .iter()
            .filter_map(|dir| std::fs::read_dir(dir).ok())
            .flatten()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .filter(|e| wildcard(&name, &e.file_name().to_string_lossy()))
            .map(|e| e.path())
            .collect();
    }
    found.into_iter().filter(|p| p.is_dir()).max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
}

/// `name` matches `pattern` (`*` any run, `?` one character), ignoring case.
pub fn wildcard(pattern: &str, name: &str) -> bool {
    let (p, n): (Vec<char>, Vec<char>) =
        (pattern.to_lowercase().chars().collect(), name.to_lowercase().chars().collect());
    // Classic two-pointer match with backtracking to the last `*`.
    let (mut i, mut j, mut star, mut mark) = (0, 0, None, 0);
    while j < n.len() {
        if i < p.len() && (p[i] == '?' || p[i] == n[j]) {
            (i, j) = (i + 1, j + 1);
        } else if i < p.len() && p[i] == '*' {
            (star, mark, i) = (Some(i), j, i + 1);
        } else if let Some(s) = star {
            (i, mark, j) = (s + 1, mark + 1, mark + 1);
        } else {
            return false;
        }
    }
    p[i..].iter().all(|&c| c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_and_resolves_parents() {
        let game = Path::new("/games/g");
        let docs = Path::new("/docs/My Games/G");
        assert_eq!(expand("%GAME_PATH%/Saves", game, None).unwrap(), Path::new("/games/g/Saves"));
        assert_eq!(expand("%GAME_DOCUMENTS%/../../SaveGames", game, Some(docs)).unwrap(), Path::new("/docs/SaveGames"));
        assert_eq!(expand("%GAME_DOCUMENTS%/Saves", game, None), None);
        assert_eq!(expand("%UNKNOWN%/x", game, None), None);
        assert_eq!(expand("", game, None), None);
    }

    #[test]
    fn patterns_match_folders_on_disk() {
        assert!(wildcard("*", "406621538") && wildcard("data?", "DATA1") && wildcard("a*c", "abbc"));
        assert!(!wildcard("a*c", "abd") && !wildcard("?", ""));
        let tmp = tempfile::tempdir().unwrap();
        let saves = tmp.path().join("userdata/123/2246340/remote");
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::create_dir_all(tmp.path().join("userdata/456/other")).unwrap();
        assert_eq!(resolve(tmp.path().join("userdata/*/2246340/remote")), Some(saves));
        assert_eq!(resolve(tmp.path().join("userdata/*/1/remote")), None);
        assert_eq!(resolve(tmp.path().join("plain")), Some(tmp.path().join("plain")));
    }
}
