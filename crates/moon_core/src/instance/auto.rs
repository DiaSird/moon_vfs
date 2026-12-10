//! Creating instances automatically from the games Steam has installed.
//!
//! A new user should get a working instance per game without typing a path. Only games that
//! have no instance yet are created, so running detection again is safe.

use crate::{AppHome, GameRegistry, Instance, InstanceConfig, error::Result};

/// Create an instance for every Steam game without one and return the new instances.
///
/// `steam` is passed in (not located here) so callers can show "Steam not found" themselves and
/// tests can use a fake library.
///
/// # Errors
/// Fails when listing the home or creating an instance fails.
pub fn create_from_steam(home: &AppHome, games: &GameRegistry, steam: &moon_steam::Steam) -> Result<Vec<Instance>> {
    let existing: Vec<Instance> =
        home.instance_names()?.iter().filter_map(|name| Instance::open(home, games, name).ok()).collect();

    let mut created = Vec::new();
    for (game, app) in games.detect_steam(steam) {
        if existing.iter().chain(&created).any(|i: &Instance| i.game.id == game.id) {
            continue;
        }
        let name = unique_name(home, &sanitize(&game.name));
        let mut config = InstanceConfig::new(&game.id, app.path);
        config.executables = game
            .executables
            .iter()
            .map(|e| crate::instance::Executable {
                title: e.title.clone(),
                binary: format!("{}/{}", crate::instance::config::GAME_DIR, e.binary),
                ..Default::default()
            })
            .collect();
        created.push(Instance::create(home, games, &name, config)?);
    }
    Ok(created)
}

/// A directory-safe instance name (game names contain `'` or `:`).
fn sanitize(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_') { c } else { '_' }).collect()
}

fn unique_name(home: &AppHome, base: &str) -> String {
    (1..)
        .map(|n| if n == 1 { base.to_owned() } else { format!("{base} {n}") })
        .find(|name| !home.instance_dir(name).exists())
        .unwrap_or_else(|| base.to_owned())
}
