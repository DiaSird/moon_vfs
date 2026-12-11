//! Game definitions generated from MO2's basic games plugins (`data/mo2_games.toml`).
//!
//! The TOML is turned into static tables when the crate is built, so starting the program
//! parses nothing: the tables are plain data in the executable. Regenerate the TOML with
//! `cargo run -p moon_core --example mo2_games` (see there).

/// A game, as MO2's basic games plugin describes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Game {
    /// Short stable id (`baldursgate3`).
    pub id: &'static str,
    pub name: &'static str,
    pub steam_ids: &'static [u32],
    /// Below the game folder; empty: the folder itself.
    pub data_dir: &'static str,
    /// MO2's `gameName` values.
    pub mo2_names: &'static [&'static str],
    pub nexus_domain: &'static str,
    /// 0: unknown.
    pub nexus_id: u32,
    pub executables: &'static [Exe],
    pub documents_dir: &'static str,
    pub saves_dir: &'static str,
    pub save_ext: &'static str,
}

/// A program a game ships with, relative to the game folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exe {
    pub title: &'static str,
    pub binary: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/games.rs"));

/// The game with `id`.
pub fn get(id: &str) -> Option<&'static Game> {
    GAMES.binary_search_by(|g| g.id.cmp(id)).ok().map(|i| &GAMES[i])
}

#[cfg(test)]
mod tests {
    #[test]
    fn games_are_sorted_and_found() {
        assert!(super::GAMES.windows(2).all(|w| w[0].id < w[1].id));
        let bg3 = super::get("baldursgate3").unwrap();
        assert_eq!(bg3.steam_ids, [1_086_940]);
        assert_eq!(bg3.executables[0].binary, "bin/bg3.exe");
        assert!(super::get("no such game").is_none());
    }
}
