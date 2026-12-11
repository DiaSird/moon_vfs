//! The theme pickers' list: built-in and user themes, each labelled light or dark from the
//! theme's own `dark` flag (a name alone does not say which; names stay as they are, so saved
//! settings and theme files keep working).

use std::path::Path;

use egui::Ui;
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

/// How a picker shows theme `name`: with its tone, read from the theme itself
/// (`sardonyx (Dark)`); `system` and unreadable files as they are.
pub(crate) fn label(themes: &Themes, name: &str) -> String {
    match themes.iter().find(|(n, _)| n == name).and_then(|(_, d)| *d) {
        Some(true) => format!("{name} ({})", t(k::settings::DARK_THEMES)),
        Some(false) => format!("{name} ({})", t(k::settings::LIGHT_THEMES)),
        None => name.to_owned(),
    }
}

/// The entries of a picker's popup: themes without a tone first (`system`), then the dark
/// ones, then the light ones, each labelled, a separator between the groups. Returns the
/// name clicked.
pub(crate) fn entries(ui: &mut Ui, themes: &Themes, current: &str) -> Option<String> {
    let mut picked = None;
    let mut first = true;
    for tone in [None, Some(true), Some(false)] {
        let mut group = themes.iter().filter(|(_, d)| *d == tone).peekable();
        if group.peek().is_none() {
            continue;
        }
        if !std::mem::take(&mut first) {
            ui.separator();
        }
        for (name, _) in group {
            if ui.selectable_label(current == name, label(themes, name)).clicked() {
                picked = Some(name.clone());
            }
        }
    }
    picked
}
