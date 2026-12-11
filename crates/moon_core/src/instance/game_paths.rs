//! The game's own folders outside the game directory (documents, saves), from the path
//! templates of its definition, in MO2's placeholders.

use std::path::{Component, Path, PathBuf};

use super::Instance;

/// Expand `template`: `%GAME_PATH%`, `%GAME_DOCUMENTS%`, `%DOCUMENTS%`, `%USERPROFILE%`,
/// `%LOCALAPPDATA%`, `%APPDATA%`. `None` when it uses a folder that is unknown here, or is
/// empty. `..` is resolved, as MO2's templates use it (`%GAME_DOCUMENTS%/../../SaveGames`).
pub(crate) fn expand(template: &str, game: &Path, game_documents: Option<&Path>) -> Option<PathBuf> {
    if template.trim().is_empty() {
        return None;
    }
    let template = template.replace('\\', "/");
    let vars: [(&str, Option<PathBuf>); 6] = [
        ("%GAME_PATH%", Some(game.to_path_buf())),
        ("%GAME_DOCUMENTS%", game_documents.map(Path::to_path_buf)),
        ("%DOCUMENTS%", dirs::document_dir()),
        ("%USERPROFILE%", dirs::home_dir()),
        ("%LOCALAPPDATA%", dirs::data_local_dir()),
        ("%APPDATA%", dirs::data_dir()),
    ];
    let (base, rest) = match vars.iter().find(|(var, _)| template.starts_with(var)) {
        Some((var, dir)) => (dir.clone()?, &template[var.len()..]),
        None if template.contains('%') => return None,
        None => (PathBuf::new(), template.as_str()),
    };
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
    Some(out)
}

impl Instance {
    /// The game's documents folder (Bethesda: `Documents/My Games/<game>`).
    pub fn game_documents_dir(&self) -> Option<PathBuf> {
        expand(&self.game.documents_dir, &self.config.game_dir, None)
    }

    /// Where the game writes its saves.
    pub fn saves_dir(&self) -> Option<PathBuf> {
        let docs = self.game_documents_dir();
        expand(&self.game.saves_dir, &self.config.game_dir, docs.as_deref())
    }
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
}
