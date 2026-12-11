//! Icons of programs: the instance's (run list, editor, tool bar) and games' own (the
//! instance lists, the game picker).
//!
//! Extracting an icon is a shell call that touches the disk, so each program is read once
//! and its texture (or the lack of one) kept until the executables change.

use std::path::{Path, PathBuf};

use egui::{Context, TextureHandle, TextureOptions};
use moon_core::{GameDef, GameRegistry, mo2::instances::FoundInstance};
use rustc_hash::FxHashMap;

/// Pixel size the icons are extracted at: crisp at the sizes shown, on high-DPI screens too.
const SIZE: u32 = 32;

#[derive(Default)]
pub(crate) struct ExeIcons(FxHashMap<PathBuf, Option<TextureHandle>>);

impl std::fmt::Debug for ExeIcons {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("ExeIcons").field(&self.0.len()).finish()
    }
}

impl ExeIcons {
    /// The icon of `program` (a cheap handle clone), loading it on first use.
    pub(crate) fn get(&mut self, ctx: &Context, program: &Path) -> Option<TextureHandle> {
        self.0
            .entry(program.to_path_buf())
            .or_insert_with(|| {
                let icon = exe_icon::load(program, SIZE)?;
                let size = [icon.width as usize, icon.height as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, &icon.rgba);
                Some(ctx.load_texture(program.to_string_lossy(), image, TextureOptions::LINEAR))
            })
            .clone()
    }

    /// Forget every icon (the programs were edited or another instance opened).
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }
}

/// An icon image of `size` points, or `None` to let the caller draw a glyph.
pub(crate) fn image(texture: Option<&TextureHandle>, size: f32) -> Option<egui::Image<'static>> {
    texture.map(|t| egui::Image::new((t.id(), egui::vec2(size, size))))
}

/// The program of a game in `dir`: the known game's own, or a guess named like it.
pub(crate) fn game_program(known: Option<&GameDef>, dir: &Path, name: &str) -> Option<PathBuf> {
    known.and_then(|g| g.program(dir)).filter(|p| p.is_file()).or_else(|| guess_program(dir, name))
}

/// The game program of an MO2 instance (its `gamePath`).
pub(crate) fn mo2_program(games: &GameRegistry, found: &FoundInstance) -> Option<PathBuf> {
    game_program(games.by_mo2_name(&found.game), found.game_dir.as_deref()?, &found.game)
}

/// The program in `dir` named like the game (`MonsterHunterWilds.exe` for "Monster Hunter
/// Wilds"), else the shallowest one: a folder often holds tools and launchers too.
fn guess_program(dir: &Path, game: &str) -> Option<PathBuf> {
    let squash = |s: &str| s.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    let game = squash(game);
    let programs = moon_core::game::author::find_programs(dir);
    let named = programs.iter().find(|rel| {
        let file = rel.rsplit('/').next().unwrap_or(rel);
        let stem = squash(file.rsplit_once('.').map_or(file, |(stem, _)| stem));
        !stem.is_empty() && (game.contains(&stem) || stem.contains(&game))
    });
    named.or(programs.first()).map(|rel| dir.join(rel))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_the_program_named_like_the_game() {
        let tmp = tempfile::tempdir().unwrap();
        for file in ["Capcom.exe", "MonsterHunterWilds.exe"] {
            std::fs::write(tmp.path().join(file), b"").unwrap();
        }
        let found = guess_program(tmp.path(), "Monster Hunter Wilds").unwrap();
        assert!(found.ends_with("MonsterHunterWilds.exe"), "{}", found.display());
        assert!(guess_program(tmp.path(), "Other").is_some());
    }
}
