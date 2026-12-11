//! The Data tab: the game's data directory as the game will see it (MO2's data tab). Every
//! virtual file with the mod it comes from, as a folder tree.
//!
//! Large instances have hundreds of thousands of files, so nothing is laid out per frame
//! beyond the visible rows: the file list is rebuilt when the session changes, the visible
//! rows when a folder opens or the filter changes, and only the rows on screen are drawn.

mod tree;

use std::path::PathBuf;

use egui::{Align, Layout, RichText, ScrollArea, Sense, Ui, UiBuilder, vec2};
use egui_glass::{Button, Palette, Switch};
use moon_core::Session;
use moon_i18n::t;
use moon_plugin::{Panel, PanelCtx, Request};
use rustc_hash::FxHashSet;

use self::tree::{Item, Row, prefix};

const ROW: f32 = 20.0;
const INDENT: f32 = 14.0;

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

/// A folding asked from a context menu, applied after the row is drawn.
#[derive(Debug, Clone, Copy)]
enum Fold {
    Toggle,
    ExpandBelow,
    CollapseBelow,
    ExpandAll,
    CollapseAll,
}

/// A context menu entry; closes the menu when clicked.
fn menu_item(ui: &mut Ui, label: &str) -> bool {
    let clicked = ui.add(egui_glass::MenuItem::new(label)).clicked();
    if clicked {
        ui.close();
    }
    clicked
}

/// The whole-tree entries every row's menu has (tree views fold from anywhere).
fn tree_menu(ui: &mut Ui, fold: &mut Option<Fold>) {
    if menu_item(ui, t("tree.expand_all")) {
        *fold = Some(Fold::ExpandAll);
    }
    if menu_item(ui, t("tree.collapse_all")) {
        *fold = Some(Fold::CollapseAll);
    }
}

impl DataPanel {
    fn toolbar(&mut self, ui: &mut Ui, session: &Session) {
        ui.horizontal(|ui| {
            if ui.add(Button::new("Expand all").small().ghost()).clicked() {
                self.expand_below("");
            }
            if ui.add(Button::new("Collapse all").small().ghost()).clicked() {
                self.collapse_below("");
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
        Self::source_of(session, item.winner, &item.rel)
    }

    /// `rel` in the directory of `layer` (a mod or the overwrite directory).
    fn source_of(session: &Session, layer: u32, rel: &str) -> PathBuf {
        let dir = match session.mod_of_layer(layer).and_then(|id| session.mods().get(id)) {
            Some(entry) => session.mod_dir(&entry.dir_name()),
            None => session.instance.overwrite_dir(),
        };
        moon_overlay::path::join(&dir, rel)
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
                let key = prefix(&self.items[item].rel, comp);
                if response.clicked() {
                    if !self.open.remove(&key) {
                        self.open.insert(key.clone());
                    }
                    self.dirty = true;
                }
                // The folder as it is in the mod that wins its first file.
                let it = &self.items[item];
                let rel: Vec<&str> = it.rel.split('/').take(comp + 1).collect();
                let path = Self::source_of(session, it.winner, &rel.join("/"));
                let mut fold = None;
                response.context_menu(|ui| {
                    let label = if open { t("tree.collapse") } else { t("tree.expand") };
                    if menu_item(ui, label) {
                        fold = Some(Fold::Toggle);
                    }
                    if menu_item(ui, t("tree.expand_below")) {
                        fold = Some(Fold::ExpandBelow);
                    }
                    if menu_item(ui, t("tree.collapse_below")) {
                        fold = Some(Fold::CollapseBelow);
                    }
                    ui.separator();
                    tree_menu(ui, &mut fold);
                    ui.separator();
                    if menu_item(ui, t("tree.open_folder")) {
                        ctx.requests.push(Request::OpenPath(path.clone()));
                    }
                    if menu_item(ui, t("tree.reveal")) {
                        ctx.requests.push(Request::Reveal(path));
                    }
                });
                match fold {
                    Some(Fold::Toggle) => {
                        if !self.open.remove(&key) {
                            self.open.insert(key);
                        }
                        self.dirty = true;
                    }
                    Some(Fold::ExpandBelow) => self.expand_below(&key),
                    Some(Fold::CollapseBelow) => self.collapse_below(&key),
                    Some(Fold::ExpandAll) => self.expand_below(""),
                    Some(Fold::CollapseAll) => self.collapse_below(""),
                    None => {}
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
                let mut fold = None;
                response.context_menu(|ui| {
                    if menu_item(ui, t("tree.open")) {
                        ctx.requests.push(Request::OpenPath(path.clone()));
                    }
                    if menu_item(ui, t("tree.reveal")) {
                        ctx.requests.push(Request::Reveal(path.clone()));
                    }
                    if let Some(origin) = origin
                        && menu_item(ui, t("tree.select_origin"))
                    {
                        ctx.requests.push(Request::Select(origin));
                    }
                    if self.filter.trim().is_empty() {
                        ui.separator();
                        tree_menu(ui, &mut fold);
                    }
                });
                match fold {
                    Some(Fold::ExpandAll) => self.expand_below(""),
                    Some(Fold::CollapseAll) => self.collapse_below(""),
                    _ => {}
                }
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
