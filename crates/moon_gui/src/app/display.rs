//! Applying the theme and the window backdrop when the settings change.
//!
//! Installing a style or a backdrop every frame would be wasteful (and backdrops flicker), so
//! the last applied values are remembered and compared first.

use egui_glass::{Backdrop, Palette, chrome, palette};

use super::App;

#[derive(Debug, Default)]
pub(super) struct Applied {
    theme: Option<(String, u32)>,
    backdrop: Option<(Backdrop, bool)>,
}

impl App {
    pub(super) fn apply_display(&mut self, frame: &eframe::Frame) {
        // A zoom scales text, rows and buttons alike, so a layout made at 1.0 stays balanced.
        let scale = self.settings.ui_scale.clamp(0.75, 2.0);
        if self.ctx.zoom_factor() != scale {
            self.ctx.set_zoom_factor(scale);
        }
        let opacity = self.settings.glass_opacity.to_bits();
        // Compare by reference: no per-frame clone of the theme name.
        let changed = self.applied.theme.as_ref().is_none_or(|(t, o)| *t != self.settings.theme || *o != opacity);
        if changed {
            let theme = (self.settings.theme.clone(), opacity);
            let (light, dark) = match palette::load(&theme.0, &self.home.themes_dir()) {
                Ok(pair) => pair,
                Err(e) => {
                    self.error(e);
                    (Palette::light(), Palette::dark())
                }
            };
            Palette::install(&self.ctx, light, dark, self.settings.glass_opacity);
            self.applied.theme = Some(theme);
        }

        let p = Palette::get(&self.ctx);
        let want = (self.settings.backdrop, p.dark);
        if self.applied.backdrop == Some(want) {
            return;
        }
        let was_os = self.applied.backdrop.is_some_and(|(b, _)| b.is_os());
        self.applied.backdrop = Some(want);
        if !want.0.is_os() && !was_os {
            return;
        }
        if want.0.is_os() && !self.settings.transparent {
            self.error("OS backdrops need a transparent window (Settings), then a restart.");
            return;
        }
        if let Err(e) = chrome::apply_backdrop(frame, want.0, &p) {
            self.error(format!("backdrop {}: {e}", want.0.label()));
        }
    }
}
