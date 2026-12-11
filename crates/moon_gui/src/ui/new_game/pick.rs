//! Step 1: choose the game from the installed Steam apps, any folder, or an MO2 instance.

use egui::{RichText, ScrollArea, Ui};
use egui_glass::{Button, Palette, widgets};
use moon_core::{GameDef, GameRegistry, mo2::instances::FoundInstance};
use moon_steam::{AppInstall, Steam};

use super::Next;

/// The height of a `nav_item` with a subtitle: `show_rows` must know the real row height, or
/// the scroll range changes while scrolling and the list shakes.
const ROW_H: f32 = 38.0;

#[derive(Debug)]
pub(super) struct Pick {
    /// Read once when the step opens: listing every library is disk work.
    apps: Vec<AppInstall>,
    steam_found: bool,
    /// MO2's global instances (`%LOCALAPPDATA%/ModOrganizer`), read once.
    mo2: Vec<FoundInstance>,
    /// 0: Steam games, 1: MO2 instances.
    pub(super) source: usize,
    filter: String,
}

impl Pick {
    pub(super) fn load() -> Self {
        let steam = Steam::locate();
        let mo2 = moon_core::mo2::instances::global_instances();
        Self {
            steam_found: steam.is_some(),
            apps: steam.map(|s| s.installed_apps()).unwrap_or_default(),
            // MO2 users mostly want their instances: show them first when there are any.
            source: usize::from(!mo2.is_empty()),
            mo2,
            filter: String::new(),
        }
    }

    pub(super) fn ui(&mut self, ui: &mut Ui, games: &GameRegistry, existing: &[String]) -> Next {
        let p = Palette::get(ui.ctx());
        let mut next = Next::Stay;
        let titles = [format!("Steam games ({})", self.apps.len()), format!("MO2 instances ({})", self.mo2.len())];
        widgets::segmented(ui, "pick_source", &mut self.source, &titles, false);
        ui.add_space(6.0);
        if self.source == 1 {
            return self.mo2_ui(ui, games, existing);
        }
        ui.horizontal(|ui| {
            widgets::search_field(ui, &mut self.filter, "Filter Steam games", 260.0);
            if ui.add(Button::new("Other folder…")).clicked()
                && let Some(dir) = rfd::FileDialog::new().set_title("Game folder").pick_folder()
            {
                let name = dir.file_name().map_or_else(|| "Game".to_owned(), |n| n.to_string_lossy().into_owned());
                next = Next::Configure(Box::new(GameDef::guess(&name, None, &dir)), dir, false);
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

    /// MO2's global instances: one click imports one (its paths are kept).
    fn mo2_ui(&mut self, ui: &mut Ui, games: &GameRegistry, existing: &[String]) -> Next {
        let p = Palette::get(ui.ctx());
        let mut next = Next::Stay;
        ui.horizontal(|ui| {
            widgets::search_field(ui, &mut self.filter, "Filter MO2 instances", 260.0);
            let missing: Vec<FoundInstance> = self
                .mo2
                .iter()
                .filter(|f| !existing.iter().any(|e| e.eq_ignore_ascii_case(&f.name)))
                .cloned()
                .collect();
            let all = Button::new(format!("Import all ({})", missing.len())).primary();
            let hover = "Move the whole MO2 setup over: every instance used as it is, profiles, backups \
                         and settings imported, nothing copied";
            if ui.add_enabled(!missing.is_empty(), all).on_hover_text(hover).clicked() {
                next = Next::Mo2All(missing);
            }
            let hover = "A portable MO2 instance, or the data folder of an instance (mods, profiles…): \
                         the instance using it is found and opened as it is";
            if ui.add(Button::new("Other MO2 folder…")).on_hover_text(hover).clicked()
                && let Some(dir) = rfd::FileDialog::new().set_title("MO2 instance or its data folder").pick_folder()
            {
                // A folder of instances (MO2's `%LOCALAPPDATA%/ModOrganizer`): all of them.
                let many = moon_core::mo2::instances::instances_in(&dir);
                next = match moon_core::mo2::instances::find(&dir) {
                    _ if !many.is_empty() => Next::Mo2All(many),
                    Some(found) => Next::Mo2Open(found.dir, found.name),
                    None => Next::Error(format!(
                        "No MO2 instance uses {}: pick the folder with ModOrganizer.ini or the instance's \
                         base directory",
                        dir.display()
                    )),
                };
            }
        });
        if self.mo2.is_empty() {
            ui.label(
                RichText::new("No MO2 instance in %LOCALAPPDATA%/ModOrganizer; use “Other MO2 folder…”.")
                    .color(p.text3),
            );
        }
        ui.add_space(6.0);
        let needle = self.filter.trim().to_lowercase();
        let shown: Vec<&FoundInstance> = self
            .mo2
            .iter()
            .filter(|f| {
                needle.is_empty() || f.name.to_lowercase().contains(&needle) || f.game.to_lowercase().contains(&needle)
            })
            .collect();
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW_H, shown.len(), |ui, range| {
            for found in &shown[range] {
                let known = if games.by_mo2_name(&found.game).is_some() { "" } else { " · new game" };
                let imported =
                    if existing.iter().any(|e| e.eq_ignore_ascii_case(&found.name)) { " · imported" } else { "" };
                let sub = format!("{}{known}{imported} · {}", found.game, found.base.display());
                // Exactly one row high: a bare right-to-left layout would take the whole height.
                let row = egui::vec2(ui.available_width(), ROW_H);
                ui.allocate_ui_with_layout(row, egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let review = Button::new("⚙").ghost().min_size(egui::vec2(30.0, 30.0));
                    if ui.add(review).on_hover_text("Review the paths before creating the instance").clicked() {
                        next = Next::Mo2Dir(found.dir.clone());
                    }
                    let hover = "Use this MO2 instance as it is: mods, downloads and overwrite are used in \
                                 place (no copy), profiles are imported. Paths can be changed later in Settings.";
                    if widgets::nav_item(ui, false, &found.name, &sub, None).on_hover_text(hover).clicked() {
                        next = Next::Mo2Open(found.dir.clone(), found.name.clone());
                    }
                });
            }
        });
        next
    }
}
