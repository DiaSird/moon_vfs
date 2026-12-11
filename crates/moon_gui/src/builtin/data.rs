//! The Data tab: the game's data directory as the game will see it (MO2's data tab). Every
//! virtual file with the mod it comes from, as a folder tree.
//!
//! Large instances have hundreds of thousands of files, so nothing is laid out per frame
//! beyond the visible rows: the file list is rebuilt when the session changes, the visible
//! rows when a folder opens or the filter changes, and only the rows on screen are drawn.

use std::{cmp::Ordering, path::PathBuf, sync::Arc};

use egui::{Align, Layout, RichText, ScrollArea, Sense, Ui, UiBuilder, vec2};
use egui_glass::{Button, Palette, Switch};
use moon_core::Session;
use moon_plugin::{Panel, PanelCtx, Request};
use rustc_hash::FxHashSet;

const ROW: f32 = 20.0;
const INDENT: f32 = 14.0;

/// One virtual file.
#[derive(Debug)]
struct Item {
    /// Display path, `/` separated.
    rel: Arc<str>,
    winner: u32,
    /// Layers that also have the file and lose it.
    hidden: Box<[u32]>,
}

/// A visible row.
#[derive(Debug, Clone, Copy)]
enum Row {
    /// Folder `comp` (component index) of `items[item].rel`.
    Dir {
        item: usize,
        comp: usize,
        open: bool,
    },
    File {
        item: usize,
        depth: usize,
    },
}

#[derive(Debug, Default)]
pub(super) struct DataPanel {
    /// Generation the items were built for.
    key: Option<u64>,
    items: Vec<Item>,
    rows: Vec<Row>,
    /// Open folders, by case-folded path.
    open: FxHashSet<String>,
    filter: String,
    only_conflicts: bool,
    /// The rows must be rebuilt (folder toggled, filter changed).
    dirty: bool,
}

/// Paths ordered as a file browser shows them: in each folder, subfolders first, then files,
/// each by name ignoring case.
fn tree_order(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.split('/').peekable(), b.split('/').peekable());
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) => {
                let (x_dir, y_dir) = (a.peek().is_some(), b.peek().is_some());
                let by_kind = y_dir.cmp(&x_dir);
                let by_name = || x.to_lowercase().cmp(&y.to_lowercase());
                match by_kind.then_with(by_name) {
                    Ordering::Equal => {}
                    other => return other,
                }
            }
            (x, y) => return x.is_some().cmp(&y.is_some()),
        }
    }
}

/// The case-folded path of the first `comps + 1` components of `rel`.
fn prefix(rel: &str, comps: usize) -> String {
    rel.split('/').take(comps + 1).collect::<Vec<_>>().join("/").to_lowercase()
}

impl DataPanel {
    fn rebuild_items(&mut self, session: &Session) {
        self.items = session
            .overlay()
            .iter()
            .map(|(_, slot)| Item {
                rel: slot.rel.clone(),
                winner: slot.winner,
                hidden: slot.hidden.iter().copied().collect(),
            })
            .collect();
        self.items.sort_unstable_by(|a, b| tree_order(&a.rel, &b.rel));
        self.dirty = true;
    }

    fn rebuild_rows(&mut self) {
        self.rows.clear();
        let needle = self.filter.trim().to_lowercase();
        let keep = |item: &Item| {
            (!self.only_conflicts || !item.hidden.is_empty())
                && (needle.is_empty() || item.rel.to_lowercase().contains(&needle))
        };
        // Searching shows the matches as a flat list: opening folders to find them is slow.
        if !needle.is_empty() {
            let items = self.items.iter().enumerate().filter(|(_, i)| keep(i));
            self.rows.extend(items.map(|(item, _)| Row::File { item, depth: 0 }));
            self.dirty = false;
            return;
        }
        // Folders currently entered: (case-folded name, open and all parents open).
        let mut stack: Vec<(String, bool)> = Vec::new();
        for (index, item) in self.items.iter().enumerate() {
            if !keep(item) {
                continue;
            }
            let comps: Vec<&str> = item.rel.split('/').collect();
            let dirs = &comps[..comps.len() - 1];
            let common = stack.iter().zip(dirs).take_while(|((s, _), d)| *s == d.to_lowercase()).count();
            stack.truncate(common);
            for (comp, name) in dirs.iter().enumerate().skip(common) {
                let parent_open = stack.last().is_none_or(|(_, open)| *open);
                let open = parent_open && self.open.contains(&prefix(&item.rel, comp));
                if parent_open {
                    self.rows.push(Row::Dir { item: index, comp, open });
                }
                stack.push((name.to_lowercase(), open));
            }
            if stack.last().is_none_or(|(_, open)| *open) {
                self.rows.push(Row::File { item: index, depth: dirs.len() });
            }
        }
        self.dirty = false;
    }

    fn toolbar(&mut self, ui: &mut Ui, session: &Session) {
        ui.horizontal(|ui| {
            if ui.add(Button::new("Expand all").small().ghost()).clicked() {
                for item in &self.items {
                    let depth = item.rel.matches('/').count();
                    self.open.extend((0..depth).map(|c| prefix(&item.rel, c)));
                }
                self.dirty = true;
            }
            if ui.add(Button::new("Collapse all").small().ghost()).clicked() {
                self.open.clear();
                self.dirty = true;
            }
            self.dirty |= ui.add(Switch::new(&mut self.only_conflicts, "Only conflicts")).changed();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{} files", session.overlay().len())).small());
            });
        });
        // The clear button empties the text without a `changed` response: compare lengths.
        let before = self.filter.len();
        let edited = egui_glass::widgets::search_field(ui, &mut self.filter, "Filter", ui.available_width()).changed();
        self.dirty |= edited || self.filter.len() != before;
    }

    /// The real file behind a virtual path: in the winning mod or the overwrite directory.
    fn source(session: &Session, item: &Item) -> PathBuf {
        let dir = match session.mod_of_layer(item.winner).and_then(|id| session.mods().get(id)) {
            Some(entry) => session.mod_dir(&entry.dir_name()),
            None => session.instance.overwrite_dir(),
        };
        moon_overlay::path::join(&dir, &item.rel)
    }

    fn row(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>, row: Row, p: &Palette) {
        let session = ctx.session;
        let name_of = |layer: u32| {
            session.mod_of_layer(layer).and_then(|m| session.mods().get(m)).map_or("Overwrite", |e| e.name.as_str())
        };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(rect, 4.0, p.fill2);
        }
        let mut child = ui.new_child(UiBuilder::new().max_rect(rect).layout(Layout::left_to_right(Align::Center)));
        match row {
            Row::Dir { item, comp, open } => {
                child.add_space(comp as f32 * INDENT + 4.0);
                let name = self.items[item].rel.split('/').nth(comp).unwrap_or_default();
                let arrow = if open { "⏷" } else { "⏵" };
                child.label(RichText::new(format!("{arrow} {name}")).color(p.text));
                if response.clicked() {
                    let key = prefix(&self.items[item].rel, comp);
                    if !self.open.remove(&key) {
                        self.open.insert(key);
                    }
                    self.dirty = true;
                }
            }
            Row::File { item, depth } => {
                let it = &self.items[item];
                child.add_space(depth as f32 * INDENT + 18.0);
                let shown = if depth == 0 { &*it.rel } else { it.rel.rsplit('/').next().unwrap_or_default() };
                let color = if it.hidden.is_empty() { p.text2 } else { p.ok };
                child.add(egui::Label::new(RichText::new(shown).color(color)).truncate());
                child.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add_space(6.0);
                    if !it.hidden.is_empty() {
                        let losers: Vec<&str> = it.hidden.iter().map(|&l| name_of(l)).collect();
                        ui.label(RichText::new(format!("+{}", it.hidden.len())).small().color(p.warn))
                            .on_hover_text(format!("Also in: {}", losers.join(", ")));
                    }
                    ui.label(RichText::new(name_of(it.winner)).small().color(p.text3));
                });
                let path = Self::source(session, it);
                let origin = session.mod_of_layer(it.winner);
                response.context_menu(|ui| {
                    let mut push = |ui: &mut Ui, label: &str, request: Request| {
                        if ui.add(egui_glass::MenuItem::new(label)).clicked() {
                            ctx.requests.push(request);
                            ui.close();
                        }
                    };
                    push(ui, "Open", Request::OpenPath(path.clone()));
                    if let Some(dir) = path.parent() {
                        push(ui, "Reveal in Explorer", Request::OpenPath(dir.to_path_buf()));
                    }
                    if let Some(origin) = origin {
                        push(ui, "Select origin mod", Request::Select(origin));
                    }
                });
                if response.double_clicked() {
                    ctx.requests.push(Request::OpenPath(path));
                }
            }
        }
    }
}

impl Panel for DataPanel {
    fn id(&self) -> &'static str {
        "data"
    }

    fn title(&self) -> &str {
        "Data"
    }

    fn ui(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>) {
        let p = Palette::get(ui.ctx());
        if self.key != Some(ctx.generation) {
            self.rebuild_items(ctx.session);
            self.key = Some(ctx.generation);
        }
        self.toolbar(ui, ctx.session);
        if self.dirty {
            self.rebuild_rows();
        }
        if self.rows.is_empty() {
            ui.label(RichText::new("No files from mods.").color(p.text3));
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        let rows = std::mem::take(&mut self.rows);
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, rows.len(), |ui, range| {
            for &row in &rows[range] {
                self.row(ui, ctx, row, &p);
            }
        });
        // A click may have asked for new rows; otherwise keep these.
        if !self.dirty {
            self.rows = rows;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_come_before_files_at_every_level() {
        let mut paths = vec!["b.txt", "A/z.txt", "a/B/c.txt", "c.esp", "a/a.txt"];
        paths.sort_by(|a, b| tree_order(a, b));
        assert_eq!(paths, ["a/B/c.txt", "a/a.txt", "A/z.txt", "b.txt", "c.esp"]);
    }

    #[test]
    fn prefix_is_case_folded() {
        assert_eq!(prefix("Meshes/Armor/x.nif", 1), "meshes/armor");
    }
}
