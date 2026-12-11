//! The Data tab: the game's data directory as the game will see it (MO2's data tab). Every
//! virtual file with the mod it comes from, as a folder tree.
//!
//! Large instances have tens of thousands of files, so nothing is laid out per frame beyond
//! the visible rows: the tree is built (or patched) when the session changes, the visible
//! rows when a folder opens or the filter changes, and rows are painted directly instead of
//! through nested layouts.

mod row;
mod rows;
mod tree;

use std::{path::PathBuf, sync::Arc};

use crate::plugin_api::{Panel, PanelCtx, Request};
use egui::{
    FontId, Galley, RichText, ScrollArea, Ui,
    text::{LayoutJob, TextWrapping},
};
use egui_glass::{Button, Palette, Switch, widgets::SortBy};
use moon_core::Session;
use moon_i18n::{k, t, tf};
use rustc_hash::FxHashSet;

use self::tree::{Row, Tree};
use super::list::{self, Col, Width};

const ROW: f32 = 22.0;
const INDENT: f32 = 16.0;
/// The origin column never takes more than this share of the row: long mod names are
/// elided instead of running over the file name.
const ORIGIN_SHARE: f32 = 0.4;
/// The header's columns: name, and the mod that provides the file.
const NAME: usize = 0;
const ORIGIN: usize = 1;

#[derive(Debug, Default)]
pub(super) struct DataPanel {
    /// Generation the tree was built for.
    key: Option<u64>,
    tree: Tree,
    rows: Vec<Row>,
    /// Open folders, by folded path; kept across rebuilds.
    open: FxHashSet<Box<str>>,
    filter: String,
    only_conflicts: bool,
    sort: SortBy,
    /// The rows must be rebuilt (folder toggled, filter changed).
    dirty: bool,
}

/// What a row asked for, applied once the rows are drawn.
#[derive(Debug, Clone, Copy)]
enum Fold {
    Toggle(u32),
    Below(u32, bool),
    All(bool),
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
    if menu_item(ui, t(k::tree::EXPAND_ALL)) {
        *fold = Some(Fold::All(true));
    }
    if menu_item(ui, t(k::tree::COLLAPSE_ALL)) {
        *fold = Some(Fold::All(false));
    }
}

/// `text` on one line, cut with an ellipsis to fit `width`.
fn elided(ui: &Ui, text: &str, font: FontId, color: egui::Color32, width: f32) -> Arc<Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width.max(0.0));
    ui.painter().layout_job(job)
}

/// The real file behind a virtual path: in the mod of `layer` or the overwrite directory.
fn source_of(session: &Session, layer: u32, rel: &str) -> PathBuf {
    let dir = match session.mod_of_layer(layer).and_then(|id| session.mods().get(id)) {
        Some(entry) => session.mod_dir(&entry.dir_name()),
        None => session.instance.overwrite_dir(),
    };
    moon_overlay::path::join(&dir, rel)
}

fn layer_name(session: &Session, layer: u32) -> &str {
    session.mod_of_layer(layer).and_then(|m| session.mods().get(m)).map_or("Overwrite", |e| e.name.as_str())
}

impl DataPanel {
    /// Returns whether Refresh was pressed.
    fn toolbar(&mut self, ui: &mut Ui, session: &Session, fold: &mut Option<Fold>) -> bool {
        let mut refresh = false;
        // Wraps in a narrow pane instead of pushing it wider.
        ui.horizontal_wrapped(|ui| {
            let icon = crate::ui::icons::Icon::Refresh.image();
            refresh = ui
                .add(Button::new(t(k::tree::REFRESH)).icon(icon, egui::vec2(14.0, 14.0)).small())
                .on_hover_text(tf(k::tree::REFRESH_HINT, &[("app", crate::APP_NAME)]))
                .clicked();
            if ui.add(Button::new(t(k::tree::EXPAND_ALL)).small().ghost()).clicked() {
                *fold = Some(Fold::All(true));
            }
            if ui.add(Button::new(t(k::tree::COLLAPSE_ALL)).small().ghost()).clicked() {
                *fold = Some(Fold::All(false));
            }
            self.dirty |= ui.add(Switch::new(&mut self.only_conflicts, t(k::tree::ONLY_CONFLICTS))).changed();
        });
        // The clear button empties the text without a `changed` response: compare lengths.
        let n = session.overlay().len().to_string();
        let hint = format!("{} ({})", t(k::tree::FILTER), tf(k::tree::FILES, &[("n", &n)]));
        let before = self.filter.len();
        let edited =
            // The file count lives in the hint: the tool bar has no room left in a narrow pane.
            egui_glass::widgets::search_field(ui, &mut self.filter, &hint, ui.available_width()).changed();
        self.dirty |= edited || self.filter.len() != before;
        refresh
    }

    /// Re-sort the tree by the header's column.
    fn order(&mut self, session: &Session) {
        let by_mod = self.sort.column == ORIGIN;
        self.tree.order(self.sort.descending, |item| {
            if by_mod { layer_name(session, item.winner).to_lowercase() } else { String::new() }
        });
        self.dirty = true;
    }

    fn apply(&mut self, fold: Fold) {
        let (node, value, below) = match fold {
            Fold::Toggle(node) => (node, !self.tree.nodes[node as usize].open, false),
            Fold::Below(node, value) => (node, value, true),
            Fold::All(value) => (0, value, true),
        };
        self.tree.set_open(node, value, below, &mut self.open);
        self.dirty = true;
    }
}

impl Panel for DataPanel {
    fn id(&self) -> &'static str {
        "data"
    }

    fn title(&self) -> &str {
        t(k::tree::TAB_DATA)
    }

    fn ui(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>) {
        let p = Palette::get(ui.ctx());
        if self.key != Some(ctx.generation) {
            // A toggle or a move keeps the file set: patch the winners instead of rebuilding.
            if self.key.is_none() || !self.tree.patch(ctx.session) {
                self.tree = Tree::build(ctx.session, &self.open);
            }
            self.key = Some(ctx.generation);
            if self.sort != SortBy::default() {
                self.order(ctx.session);
            }
            self.dirty = true;
        }
        let mut fold = None;
        if self.toolbar(ui, ctx.session, &mut fold) {
            // Files changed on disk outside the app: every mod is scanned again.
            ctx.requests.push(Request::Rescan);
        }
        let columns = [
            Col::new("name", t(k::common::COL_NAME), Width::Fill),
            Col::new("mod", t(k::common::COL_MOD), Width::Share(ORIGIN_SHARE)),
        ];
        let view = ctx.lists.entry("data".to_owned()).or_default();
        let head = list::header(ui, &columns, view, SortBy::default());
        if head.sort != self.sort {
            self.sort = head.sort;
            self.order(ctx.session);
        }
        let cols = head.cols;
        if let Some(fold) = fold.take() {
            self.apply(fold);
        }
        if self.dirty {
            let needle = self.filter.trim().to_lowercase();
            self.tree.rows(&needle, self.only_conflicts, &mut self.rows);
            self.dirty = false;
        }
        if self.rows.is_empty() {
            ui.label(RichText::new(t(k::tree::NO_FILES_FROM_MODS)).color(p.text3));
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, self.rows.len(), |ui, range| {
            for &row in &self.rows[range] {
                match row {
                    Row::Dir(node) => self.dir_row(ui, ctx, node, &cols, &mut fold),
                    Row::File { item, depth } => self.file_row(ui, ctx, (item, depth), &cols, &mut fold),
                }
            }
        });
        if let Some(fold) = fold {
            self.apply(fold);
        }
    }
}
