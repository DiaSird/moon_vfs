//! The mod information window (MO2's "Information…", also opened by a double click): the
//! mod's file conflicts path by path, and its meta data (version, notes).
//!
//! The conflicts are computed when the window opens or moves to another mod, not per frame.

use std::path::{Path, PathBuf};

use egui::{Align2, FontId, RichText, ScrollArea, Sense, Ui, vec2};
use egui_glass::{Button, MenuItem, Palette, widgets};
use moon_core::{ModId, ModMeta, Session, session::FileConflicts};
use moon_i18n::t;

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
    /// Which sections of the conflicts list are unfolded.
    open: [bool; 3],
}

impl ModInfo {
    pub(crate) fn new(session: &Session, id: ModId) -> Self {
        Self {
            id,
            tab: 0,
            conflicts: session.file_conflicts(id),
            meta: session.meta(id).cloned().unwrap_or_default(),
            filter: String::new(),
            open: [true, true, false],
        }
    }
}

/// The name of the other side of a conflict.
fn name_of(session: &Session, other: Option<ModId>) -> &str {
    other.and_then(|id| session.mods().get(id)).map_or("Overwrite", |e| e.name.as_str())
}

/// The directory of a mod, or the overwrite directory for `None`.
fn dir_of(session: &Session, id: Option<ModId>) -> PathBuf {
    match id.and_then(|id| session.mods().get(id)) {
        Some(entry) => session.mod_dir(&entry.dir_name()),
        None => session.instance.overwrite_dir(),
    }
}

/// One line of the conflicts list: the three sections share one scroll area, so the window
/// keeps its size and scrolling never jumps between nested areas.
enum Line<'a> {
    Header { section: usize, count: usize },
    Path { path: &'a str, others: String, other: Option<Option<ModId>> },
}

const SECTIONS: [&str; 3] = ["Winning file conflicts", "Losing file conflicts", "No conflict"];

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
                    for request in conflicts_tab(ui, session, &mut info, &p) {
                        match request {
                            Clicked::Manage(m) => self.actions.push(Action::Manage(m)),
                            Clicked::Select(id) => go = Some(id),
                        }
                    }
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
            info = ModInfo { tab: info.tab, open: info.open, ..ModInfo::new(session, id) };
            self.selection.click(id, false, false, &[]);
        }
        if open {
            self.mod_info = Some(info);
        }
    }
}

/// What a click in the conflicts list asks for.
enum Clicked {
    Manage(Manage),
    /// Move the window (and the grid's selection) to another mod.
    Select(ModId),
}

fn conflicts_tab(ui: &mut Ui, session: &Session, info: &mut ModInfo, p: &Palette) -> Vec<Clicked> {
    let mut clicked = Vec::new();
    if session.layer_of(info.id).is_none() {
        ui.label(RichText::new("Not active: enable the mod to see its conflicts.").color(p.text3));
        return clicked;
    }
    widgets::search_field(ui, &mut info.filter, "Filter paths", ui.available_width());
    ui.add_space(4.0);
    let needle = info.filter.trim().to_lowercase();
    let keep = |path: &str| needle.is_empty() || path.to_lowercase().contains(&needle);
    let c = &info.conflicts;
    // Built per frame from the filtered lists; the joined names only for unfolded sections.
    let mut lines = Vec::new();
    let winning: Vec<_> = c.winning.iter().filter(|(path, _)| keep(path)).collect();
    lines.push(Line::Header { section: 0, count: winning.len() });
    if info.open[0] {
        lines.extend(winning.iter().map(|(path, losers)| {
            let names: Vec<&str> = losers.iter().map(|l| name_of(session, *l)).collect();
            Line::Path { path, others: names.join(", "), other: None }
        }));
    }
    let losing: Vec<_> = c.losing.iter().filter(|(path, _)| keep(path)).collect();
    lines.push(Line::Header { section: 1, count: losing.len() });
    if info.open[1] {
        lines.extend(losing.iter().map(|(path, winner)| Line::Path {
            path,
            others: name_of(session, *winner).to_owned(),
            other: Some(*winner),
        }));
    }
    let unique: Vec<_> = c.unique.iter().filter(|path| keep(path)).collect();
    lines.push(Line::Header { section: 2, count: unique.len() });
    if info.open[2] {
        lines.extend(unique.iter().map(|path| Line::Path { path, others: String::new(), other: None }));
    }

    let own = dir_of(session, Some(info.id));
    ui.spacing_mut().item_spacing.y = 0.0;
    // Leaves room for the previous / next row below.
    let height = (ui.available_height() - 48.0).max(120.0);
    ScrollArea::vertical().id_salt("mod_info_conflicts").auto_shrink(false).max_height(height).show_rows(
        ui,
        ROW,
        lines.len(),
        |ui, range| {
            for line in &lines[range] {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                if response.hovered() {
                    ui.painter().rect_filled(rect, 4.0, p.fill2);
                }
                let left = rect.left_center() + vec2(6.0, 0.0);
                match line {
                    Line::Header { section, count } => {
                        let arrow = if info.open[*section] { "⏷" } else { "⏵" };
                        let text = format!("{arrow}  {} ({count})", SECTIONS[*section]);
                        ui.painter().text(left, Align2::LEFT_CENTER, text, FontId::proportional(13.0), p.text);
                        if response.clicked() {
                            info.open[*section] ^= true;
                        }
                    }
                    Line::Path { path, others, other } => {
                        let font = FontId::proportional(12.5);
                        let right = ui.painter().text(
                            rect.right_center() - vec2(6.0, 0.0),
                            Align2::RIGHT_CENTER,
                            others,
                            FontId::proportional(11.5),
                            p.text3,
                        );
                        let clip = rect.with_max_x(right.left() - 8.0);
                        ui.painter().with_clip_rect(clip).text(
                            left + vec2(16.0, 0.0),
                            Align2::LEFT_CENTER,
                            *path,
                            font,
                            p.text,
                        );
                        let mine = moon_overlay::path::join(&own, path);
                        let theirs = other.map(|o| (o, moon_overlay::path::join(&dir_of(session, o), path)));
                        path_menu(&response, &mine, theirs.as_ref(), session, &mut clicked);
                        if response.double_clicked() {
                            clicked.push(Clicked::Manage(Manage::OpenPath(mine)));
                        }
                    }
                }
            }
        },
    );
    clicked
}

/// The context menu of a path: open or reveal this mod's file, and for a losing file the
/// winning one, as MO2's conflict lists do.
fn path_menu(
    response: &egui::Response,
    mine: &Path,
    theirs: Option<&(Option<ModId>, PathBuf)>,
    session: &Session,
    clicked: &mut Vec<Clicked>,
) {
    response.context_menu(|ui| {
        let mut item = |ui: &mut Ui, label: &str, then: Clicked| {
            if ui.add(MenuItem::new(label)).clicked() {
                clicked.push(then);
                ui.close();
            }
        };
        item(ui, t("tree.open"), Clicked::Manage(Manage::OpenPath(mine.to_path_buf())));
        item(ui, t("tree.reveal"), Clicked::Manage(Manage::Reveal(mine.to_path_buf())));
        if let Some((other, path)) = theirs {
            ui.separator();
            let name = name_of(session, *other);
            item(ui, &format!("Open the winning file ({name})"), Clicked::Manage(Manage::OpenPath(path.clone())));
            item(ui, "Reveal the winning file", Clicked::Manage(Manage::Reveal(path.clone())));
            if let Some(id) = other {
                item(ui, &format!("Go to {name}"), Clicked::Select(*id));
            }
        }
        ui.separator();
        if ui.add(MenuItem::new(t("tree.copy_path"))).clicked() {
            ui.ctx().copy_text(mine.display().to_string());
            ui.close();
        }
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
