//! Step 1: choose the game from the installed Steam apps, any folder, or an MO2 instance.

use egui::{RichText, ScrollArea, Ui};
use egui_glass::{Button, Palette, widgets};
use moon_core::{GameDef, GameRegistry};
use moon_steam::{AppInstall, Steam};

use super::Next;

const ROW_H: f32 = 40.0;

#[derive(Debug)]
pub(super) struct Pick {
    /// Read once when the step opens: listing every library is disk work.
    apps: Vec<AppInstall>,
    steam_found: bool,
    filter: String,
}

impl Pick {
    pub(super) fn load() -> Self {
        let steam = Steam::locate();
        Self {
            steam_found: steam.is_some(),
            apps: steam.map(|s| s.installed_apps()).unwrap_or_default(),
            filter: String::new(),
        }
    }

    pub(super) fn ui(&mut self, ui: &mut Ui, games: &GameRegistry) -> Next {
        let p = Palette::get(ui.ctx());
        let mut next = Next::Stay;
        ui.horizontal(|ui| {
            widgets::search_field(ui, &mut self.filter, "Filter Steam games", 260.0);
            if ui.add(Button::new("Other folder…")).clicked()
                && let Some(dir) = rfd::FileDialog::new().set_title("Game folder").pick_folder()
            {
                let name = dir.file_name().map_or_else(|| "Game".to_owned(), |n| n.to_string_lossy().into_owned());
                next = Next::Configure(Box::new(GameDef::guess(&name, None, &dir)), dir, false);
            }
            if ui.add(Button::new("Import MO2 instance…")).clicked() {
                next = Next::Mo2;
            }
        });
        if !self.steam_found {
            ui.label(RichText::new("Steam was not found; use “Other folder…”.").color(p.text3));
        }
        ui.add_space(6.0);

        let needle = self.filter.trim().to_lowercase();
        let shown: Vec<&AppInstall> =
            self.apps.iter().filter(|a| needle.is_empty() || a.name.to_lowercase().contains(&needle)).collect();
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW_H, shown.len(), |ui, range| {
            for app in &shown[range] {
                let known = games.by_steam_id(app.app_id);
                let sub = known.map_or_else(|| format!("app {}", app.app_id), |g| format!("supported · {}", g.name));
                if widgets::nav_item(ui, false, &app.name, &sub, None).clicked() {
                    next = match known {
                        Some(def) => Next::Configure(Box::new(def.clone()), app.path.clone(), true),
                        None => Next::Configure(
                            Box::new(GameDef::guess(&app.name, Some(app.app_id), &app.path)),
                            app.path.clone(),
                            false,
                        ),
                    };
                }
            }
        });
        next
    }
}
