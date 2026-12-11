//! The mod information window (MO2's "Information…", also opened by a double click): the
//! mod's file conflicts path by path, and its meta data (version, notes).
//!
//! The conflicts are computed when the window opens or moves to another mod, not per frame.

use egui::{CollapsingHeader, RichText, ScrollArea, Ui};
use egui_glass::{Button, Palette, widgets};
use moon_core::{ModId, ModMeta, Session, session::FileConflicts};

use crate::app::{Action, App, Manage};

const ROW: f32 = 20.0;

#[derive(Debug)]
pub(crate) struct ModInfo {
    id: ModId,
    tab: usize,
    conflicts: FileConflicts,
    /// Edited meta data; saved with the Save button.
    meta: ModMeta,
    filter: String,
}

impl ModInfo {
    pub(crate) fn new(session: &Session, id: ModId) -> Self {
        Self {
            id,
            tab: 0,
            conflicts: session.file_conflicts(id),
            meta: session.meta(id).cloned().unwrap_or_default(),
            filter: String::new(),
        }
    }
}

/// The name of the other side of a conflict.
fn name_of(session: &Session, other: Option<ModId>) -> &str {
    other.and_then(|id| session.mods().get(id)).map_or("Overwrite", |e| e.name.as_str())
}

/// One section of paths: a header with the count, the rows on demand.
fn section(ui: &mut Ui, title: &str, open: bool, rows: &[(&str, String)], p: &Palette) {
    CollapsingHeader::new(format!("{title} ({})", rows.len())).default_open(open).show(ui, |ui| {
        if rows.is_empty() {
            ui.label(RichText::new("None").color(p.text3));
            return;
        }
        ScrollArea::vertical().id_salt(title).max_height(220.0).auto_shrink([false, true]).show_rows(
            ui,
            ROW,
            rows.len(),
            |ui, range| {
                for (path, other) in &rows[range] {
                    ui.horizontal(|ui| {
                        ui.set_height(ROW);
                        ui.add(egui::Label::new(RichText::new(*path).color(p.text)).truncate());
                        if !other.is_empty() {
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(RichText::new(other).small().color(p.text3));
                            });
                        }
                    });
                }
            },
        );
    });
}

impl App {
    pub(super) fn mod_info_window(&mut self) {
        let Some(mut info) = self.mod_info.take() else { return };
        let Some(session) = &self.session else { return };
        let Some(entry) = session.mods().get(info.id) else { return };
        let p = Palette::get(&self.ctx);
        let mut open = true;
        let mut go: Option<ModId> = None;
        let mut save = false;
        egui::Window::new(format!("{} · information", entry.name))
            .id(egui::Id::unique("mod_info"))
            .collapsible(false)
            .resizable(true)
            .default_size([640.0, 520.0])
            .open(&mut open)
            .show(&self.ctx, |ui| {
                widgets::segmented(ui, "mod_info_tab", &mut info.tab, &["Conflicts", "General"], false);
                ui.add_space(6.0);
                if info.tab == 0 {
                    conflicts_tab(ui, session, &mut info, &p);
                } else {
                    save = general_tab(ui, &mut info.meta);
                }
                ui.add_space(8.0);
                ui.separator();
                // Previous / next in the grid's order, as in MO2.
                ui.horizontal(|ui| {
                    let ids = self.rows.visible_ids();
                    let at = ids.iter().position(|i| *i == info.id);
                    let prev = at.and_then(|a| a.checked_sub(1)).and_then(|a| ids.get(a));
                    let next = at.and_then(|a| ids.get(a + 1));
                    if ui.add_enabled(prev.is_some(), Button::new("‹ Previous").ghost()).clicked() {
                        go = prev.copied();
                    }
                    if ui.add_enabled(next.is_some(), Button::new("Next ›").ghost()).clicked() {
                        go = next.copied();
                    }
                });
            });
        if save {
            self.actions.push(Action::Manage(Manage::SetMeta(info.id, Box::new(info.meta.clone()))));
        }
        if let Some(id) = go {
            info = ModInfo { tab: info.tab, ..ModInfo::new(session, id) };
            self.selection.click(id, false, false, &[]);
        }
        if open {
            self.mod_info = Some(info);
        }
    }
}

fn conflicts_tab(ui: &mut Ui, session: &Session, info: &mut ModInfo, p: &Palette) {
    if session.layer_of(info.id).is_none() {
        ui.label(RichText::new("Not active: enable the mod to see its conflicts.").color(p.text3));
        return;
    }
    widgets::search_field(ui, &mut info.filter, "Filter paths", ui.available_width());
    ui.add_space(4.0);
    let needle = info.filter.trim().to_lowercase();
    let keep = |path: &str| needle.is_empty() || path.to_lowercase().contains(&needle);
    let c = &info.conflicts;
    // Built per frame from the filtered lists: only the names of the other mods are joined.
    let winning: Vec<(&str, String)> = c
        .winning
        .iter()
        .filter(|(path, _)| keep(path))
        .map(|(path, losers)| {
            let names: Vec<&str> = losers.iter().map(|l| name_of(session, *l)).collect();
            (&**path, names.join(", "))
        })
        .collect();
    let losing: Vec<(&str, String)> = c
        .losing
        .iter()
        .filter(|(path, _)| keep(path))
        .map(|(path, winner)| (&**path, name_of(session, *winner).to_owned()))
        .collect();
    let unique: Vec<(&str, String)> =
        c.unique.iter().filter(|path| keep(path)).map(|path| (&**path, String::new())).collect();
    ScrollArea::vertical().id_salt("mod_info_conflicts").show(ui, |ui| {
        section(ui, "Winning file conflicts", true, &winning, p);
        section(ui, "Losing file conflicts", true, &losing, p);
        section(ui, "No conflict", false, &unique, p);
    });
}

/// Returns whether Save was pressed.
fn general_tab(ui: &mut Ui, meta: &mut ModMeta) -> bool {
    egui::Grid::new("mod_info_general").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label("Version");
        ui.add(egui::TextEdit::singleline(&mut meta.version).desired_width(200.0));
        ui.end_row();
        ui.label("Nexus ID");
        let mut id = meta.nexus_id.map(|n| n.to_string()).unwrap_or_default();
        if ui.add(egui::TextEdit::singleline(&mut id).desired_width(120.0)).changed() {
            meta.nexus_id = id.trim().parse().ok();
        }
        ui.end_row();
        ui.label("Comments");
        ui.add(egui::TextEdit::singleline(&mut meta.comments).desired_width(380.0));
        ui.end_row();
    });
    ui.label("Notes");
    ui.add(egui::TextEdit::multiline(&mut meta.notes).desired_width(f32::INFINITY).desired_rows(8));
    ui.add_space(4.0);
    ui.add(Button::new("Save").primary()).clicked()
}
