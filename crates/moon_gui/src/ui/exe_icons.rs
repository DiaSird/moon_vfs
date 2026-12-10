//! Icons of the instance's programs, for the run list, the editor and the tool bar.
//!
//! Extracting an icon is a shell call that touches the disk, so each program is read once
//! and its texture (or the lack of one) kept until the executables change.

use std::path::{Path, PathBuf};

use egui::{Context, TextureHandle, TextureOptions};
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
