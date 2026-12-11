//! Instances suggested from the games Steam has installed.
//!
//! Detection only *suggests*: the user picks the games to make instances of. Creating one per
//! installed game unasked filled the list with games the user never mods.

use std::path::PathBuf;

use crate::{AppHome, GameDef, GameRegistry, Instance, InstanceConfig, error::Result};

/// A known game Steam has installed that has no instance yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamCandidate {
    pub game: GameDef,
    /// The game's directory.
    pub path: PathBuf,
}

/// The known games Steam has installed that have no instance yet.
///
/// `steam` is passed in (not located here) so callers can show "Steam not found" themselves and
/// tests can use a fake library.
///
/// # Errors
/// Fails when the home's instances cannot be listed.
pub fn steam_candidates(
    home: &AppHome,
    games: &GameRegistry,
    steam: &moon_steam::Steam,
) -> Result<Vec<SteamCandidate>> {
    let existing: Vec<Instance> =
        home.instance_names()?.iter().filter_map(|name| Instance::open(home, games, name).ok()).collect();
    let mut found: Vec<SteamCandidate> = Vec::new();
    for (game, app) in games.detect_steam(steam) {
        let taken = existing.iter().any(|i| i.game.id == game.id) || found.iter().any(|c| c.game.id == game.id);
        if !taken {
            found.push(SteamCandidate { game: game.clone(), path: app.path });
        }
    }
    found.sort_by_cached_key(|c| c.game.name.to_lowercase());
    Ok(found)
}

impl SteamCandidate {
    /// Make the instance, named after the game, with the game's programs.
    ///
    /// # Errors
    /// Fails when the instance cannot be created.
    pub fn create(&self, home: &AppHome, games: &GameRegistry) -> Result<Instance> {
        let name = unique_name(home, &sanitize(&self.game.name));
        let mut config = InstanceConfig::new(&self.game.id, self.path.clone());
        config.executables = self
            .game
            .executables
            .iter()
            .map(|e| crate::instance::Executable {
                title: e.title.clone(),
                binary: format!("{}/{}", crate::instance::config::GAME_DIR, e.binary),
                ..Default::default()
            })
            .collect();
        Instance::create(home, games, &name, config)
    }
}

/// A directory-safe instance name (game names contain `'` or `:`).
fn sanitize(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect()
}

fn unique_name(home: &AppHome, base: &str) -> String {
    (1..)
        .map(|n| if n == 1 { base.to_owned() } else { format!("{base} {n}") })
        .find(|name| {
            !home.instance_dir(name).exists() && !home.store().contains(crate::home::ns::INSTANCE, name).unwrap_or(true)
        })
        .unwrap_or_else(|| base.to_owned())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::{AppHome, GameRegistry};

    #[test]
    fn detection_suggests_and_creates_only_when_asked() {
        let tmp = tempfile::tempdir().unwrap();
        let home = AppHome::open(tmp.path().join(".moon_vfs")).unwrap();
        let games = GameRegistry::default();
        let steam_root = tmp.path().join("steam");
        let apps = steam_root.join("steamapps");
        fs::create_dir_all(apps.join("common/Fallout 4")).unwrap();
        fs::write(apps.join("appmanifest_377160.acf"), r#""AppState" { "name" "Fallout 4" "installdir" "Fallout 4" }"#)
            .unwrap();
        let steam = moon_steam::Steam::from_root(steam_root);

        let found = super::steam_candidates(&home, &games, &steam).unwrap();
        assert_eq!(found.len(), 1);
        assert!(home.instance_names().unwrap().is_empty(), "nothing is created by detection");
        let created = found[0].create(&home, &games).unwrap();
        assert_eq!(created.name(), "Fallout 4");
        assert!(created.config.executables[0].binary.starts_with("%GAME_DIR%"));
        assert!(super::steam_candidates(&home, &games, &steam).unwrap().is_empty());
    }
}
