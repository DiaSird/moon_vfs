//! `ctx.game.glob(pattern)`: what the game's data folder holds, read only. An installer
//! needs it to put files where this game reads them (an Unreal game's `*/Content/Paks`).

use std::path::Path;

use mlua::{Lua, Table};
use moon_glob::Pattern;

use crate::{api::bind, tree};

/// The most paths one call returns: a pattern like `*/*` on a large game stays cheap.
const LIMIT: usize = 1000;

/// Add `glob` to the `ctx.game` table. `fake`: the listing a test gives instead of the disk.
pub(crate) fn add(lua: &Lua, game: &Table, data_dir: String, fake: Option<Vec<String>>) -> mlua::Result<()> {
    bind::function(lua, game, "moon.Game", "glob", move |_, pattern: String| {
        let pattern = tree::clean(&pattern)?;
        let parts: Vec<&str> = pattern.split('/').collect();
        if parts.contains(&"**") {
            return Err(mlua::Error::runtime("glob: `**` reads the whole game; name each folder (`*` matches one)"));
        }
        let parts = compile(&parts).map_err(mlua::Error::external)?;
        Ok(match &fake {
            Some(files) => in_listing(files, &parts),
            None => on_disk(Path::new(&data_dir), &parts),
        })
    })
}

fn compile(parts: &[&str]) -> Result<Vec<Pattern>, moon_glob::PatternError> {
    parts.iter().map(|part| Pattern::new(part)).collect()
}

/// Walk folder by folder: only the folders a pattern part matches are read.
fn on_disk(root: &Path, parts: &[Pattern]) -> Vec<String> {
    let mut found = vec![String::new()];
    for part in parts {
        let mut next = Vec::new();
        for rel in &found {
            let Ok(entries) = std::fs::read_dir(root.join(rel)) else { continue };
            for entry in entries.filter_map(Result::ok) {
                let name = entry.file_name().to_string_lossy().into_owned();
                if part.matches(&name) && next.len() < LIMIT {
                    next.push(if rel.is_empty() { name } else { format!("{rel}/{name}") });
                }
            }
        }
        found = next;
    }
    found.sort_by_cached_key(|p| p.to_lowercase());
    found
}

/// [`on_disk`] over a test's list of files (their folders count as entries too).
fn in_listing(files: &[String], parts: &[Pattern]) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for file in files {
        let segments: Vec<&str> = file.split('/').collect();
        if segments.len() < parts.len() {
            continue;
        }
        let path = segments[..parts.len()].join("/");
        let hit = parts.iter().zip(&segments).all(|(p, s)| p.matches(s));
        if hit && !found.iter().any(|f| f.eq_ignore_ascii_case(&path)) {
            found.push(path);
        }
    }
    found.sort_by_cached_key(|p| p.to_lowercase());
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_folder_by_folder() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("Game/Content/Paks")).unwrap();
        std::fs::create_dir_all(tmp.path().join("Engine/Content")).unwrap();
        assert_eq!(on_disk(tmp.path(), &compile(&["*", "Content", "Paks"]).unwrap()), ["Game/Content/Paks"]);
        let listing = ["Game/Content/Paks/a.pak".to_owned(), "Engine/Binaries/x.dll".to_owned()];
        assert_eq!(in_listing(&listing, &compile(&["*", "content", "paks"]).unwrap()), ["Game/Content/Paks"]);
    }
}
