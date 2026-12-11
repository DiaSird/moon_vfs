//! The theme pickers' list: built-in and user themes, grouped under "Light" and "Dark" (a
//! name alone does not say which).

use std::path::Path;

use egui::{RichText, Ui};
use egui_glass::{PRESETS, palette};
use moon_i18n::{k, t};

/// Theme names with whether each is dark (`None`: `system`, or a file that cannot be read).
pub(crate) type Themes = Vec<(String, Option<bool>)>;

/// The built-in themes, then the files of `dir`. Reads every theme file: build it once per
/// opening of a picker, not per frame.
pub(crate) fn list(dir: &Path) -> Themes {
    PRESETS
        .iter()
        .map(|s| (*s).to_owned())
        .chain(palette::user_themes(dir))
        .map(|name| {
            let dark = palette::is_dark(&name, dir);
            (name, dark)
        })
        .collect()
}

/// The entries of a picker's popup: themes without a tone first (`system`), then the light
/// and the dark ones under their headings. Returns the name clicked.
pub(crate) fn entries(ui: &mut Ui, themes: &Themes, current: &str) -> Option<String> {
    let mut picked = None;
    let mut item = |ui: &mut Ui, name: &str| {
        if ui.selectable_label(current == name, name).clicked() {
            picked = Some(name.to_owned());
        }
    };
    for (name, _) in themes.iter().filter(|(_, d)| d.is_none()) {
        item(ui, name);
    }
    for (title, dark) in [(t(k::settings::LIGHT_THEMES), false), (t(k::settings::DARK_THEMES), true)] {
        let mut group = themes.iter().filter(|(_, d)| *d == Some(dark)).peekable();
        if group.peek().is_none() {
            continue;
        }
        ui.separator();
        ui.label(RichText::new(title).small().weak());
        for (name, _) in group {
            item(ui, name);
        }
    }
    picked
}
