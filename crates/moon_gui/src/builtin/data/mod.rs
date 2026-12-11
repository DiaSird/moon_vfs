//! The Data tab: the game's data directory as the game will see it (MO2's data tab). Every
//! virtual file with the mod it comes from, as a folder tree.
//!
//! Large instances have tens of thousands of files, so nothing is laid out per frame beyond
//! the visible rows: the tree is built (or patched) when the session changes, the visible
//! rows when a folder opens or the filter changes, and rows are painted directly instead of
//! through nested layouts.

mod rows;
mod tree;

use std::{path::PathBuf, sync::Arc};

use egui::{
    Align2, FontId, Galley, Rangef, Rect, RichText, ScrollArea, Sense, TextStyle, Ui, pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use egui_glass::{
    Button, Palette, Switch,
    widgets::{Column, SortBy, Width, list_header},
};
use moon_core::Session;
use moon_i18n::{t, tf};
use moon_plugin::{Panel, PanelCtx, Request};
use rustc_hash::FxHashSet;

use self::tree::{Row, Tree};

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
    if menu_item(ui, t("tree.expand_all")) {
        *fold = Some(Fold::All(true));
    }
    if menu_item(ui, t("tree.collapse_all")) {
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
    fn toolbar(&mut self, ui: &mut Ui, session: &Session, fold: &mut Option<Fold>) {
        ui.horizontal(|ui| {
            if ui.add(Button::new(t("tree.expand_all")).small().ghost()).clicked() {
                *fold = Some(Fold::All(true));
            }
            if ui.add(Button::new(t("tree.collapse_all")).small().ghost()).clicked() {
                *fold = Some(Fold::All(false));
            }
            self.dirty |= ui.add(Switch::new(&mut self.only_conflicts, t("tree.only_conflicts"))).changed();
        });
        // The clear button empties the text without a `changed` response: compare lengths.
        let n = session.overlay().len().to_string();
        let hint = format!("{} ({})", t("tree.filter"), tf("tree.files", &[("n", &n)]));
        let before = self.filter.len();
        let edited =
            // The file count lives in the hint: the tool bar has no room left in a narrow pane.
            egui_glass::widgets::search_field(ui, &mut self.filter, &hint, ui.available_width()).changed();
        self.dirty |= edited || self.filter.len() != before;
    }

    fn dir_row(&self, ui: &mut Ui, ctx: &mut PanelCtx<'_>, node: u32, cols: &[Rangef], fold: &mut Option<Fold>) {
        let p = &Palette::get(ui.ctx());
        let n = &self.tree.nodes[node as usize];
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(rect, 4.0, p.fill2);
        }
        let x = rect.left() + f32::from(n.depth - 1) * INDENT + 4.0;
        let arrow = if n.open { "⏷" } else { "⏵" };
        let font = TextStyle::Body.resolve(ui.style());
        ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, arrow, font.clone(), p.text3);
        let mut right = cols[NAME].max;
        if n.conflicts > 0 {
            let small = TextStyle::Small.resolve(ui.style());
            let count = ui.painter().layout_no_wrap(n.conflicts.to_string(), small, p.warn);
            right -= count.size().x;
            ui.painter().galley(pos2(right, rect.center().y - count.size().y / 2.0), count, p.warn);
            right -= 8.0;
        }
        let name = elided(ui, &n.name, font, p.text, right - x - 16.0);
        ui.painter().galley(pos2(x + 16.0, rect.center().y - name.size().y / 2.0), name, p.text);
        if response.clicked() {
            *fold = Some(Fold::Toggle(node));
        }
        response.context_menu(|ui| {
            let label = if n.open { t("tree.collapse") } else { t("tree.expand") };
            if menu_item(ui, label) {
                *fold = Some(Fold::Toggle(node));
            }
            if menu_item(ui, t("tree.expand_below")) {
                *fold = Some(Fold::Below(node, true));
            }
            if menu_item(ui, t("tree.collapse_below")) {
                *fold = Some(Fold::Below(node, false));
            }
            ui.separator();
            tree_menu(ui, fold);
            ui.separator();
            // The folder as it is in the mod that wins one of its files.
            let path = source_of(ctx.session, n.sample, &n.rel);
            if menu_item(ui, t("tree.open_folder")) {
                ctx.requests.push(Request::OpenPath(path.clone()));
            }
            if menu_item(ui, t("tree.reveal")) {
                ctx.requests.push(Request::Reveal(path));
            }
        });
    }

    fn file_row(
        &self,
        ui: &mut Ui,
        ctx: &mut PanelCtx<'_>,
        (item, depth): (u32, u16),
        cols: &[Rangef],
        fold: &mut Option<Fold>,
    ) {
        let p = &Palette::get(ui.ctx());
        let session = ctx.session;
        let it = &self.tree.items[item as usize];
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(rect, 4.0, p.fill2);
        }
        let x = rect.left() + f32::from(depth) * INDENT + 20.0;
        let small = TextStyle::Small.resolve(ui.style());
        let mid = rect.center().y;
        // The origin in its column; the name column ends with the loser count.
        let origin = elided(ui, layer_name(session, it.winner), small.clone(), p.text3, cols[ORIGIN].span());
        ui.painter().galley(pos2(cols[ORIGIN].min, mid - origin.size().y / 2.0), origin, p.text3);
        let mut right = cols[NAME].max;
        if !it.hidden.is_empty() {
            let count = ui.painter().layout_no_wrap(format!("+{}", it.hidden.len()), small, p.warn);
            right -= count.size().x + 8.0;
            ui.painter().galley(pos2(right, mid - count.size().y / 2.0), count, p.warn);
        }
        let shown = if depth == 0 && !self.filter.trim().is_empty() { &*it.rel } else { it.name() };
        let color = if it.hidden.is_empty() { p.text2 } else { p.ok };
        let name = elided(ui, shown, TextStyle::Body.resolve(ui.style()), color, right - x - 12.0);
        let clip = Rect::from_x_y_ranges(x..=right - 8.0, rect.y_range());
        ui.painter().with_clip_rect(clip).galley(pos2(x, mid - name.size().y / 2.0), name, color);

        // Names and origins are cut to fit: the tooltip has them whole.
        let response = response.on_hover_ui(|ui| {
            ui.label(&*it.rel);
            ui.label(RichText::new(layer_name(session, it.winner)).color(p.text3));
            if !it.hidden.is_empty() {
                let losers: Vec<&str> = it.hidden.iter().map(|&l| layer_name(session, l)).collect();
                ui.label(RichText::new(tf("tree.also_in", &[("mods", &losers.join(", "))])).color(p.warn));
            }
        });
        let path = source_of(session, it.winner, &it.rel);
        let origin = session.mod_of_layer(it.winner);
        response.context_menu(|ui| {
            if menu_item(ui, t("tree.open")) {
                ctx.requests.push(Request::OpenPath(path.clone()));
            }
            if menu_item(ui, t("tree.reveal")) {
                ctx.requests.push(Request::Reveal(path.clone()));
            }
            if let Some(origin) = origin {
                if menu_item(ui, t("tree.select_origin")) {
                    ctx.requests.push(Request::Select(origin));
                }
                if menu_item(ui, t("tree.hide")) {
                    ctx.requests.push(Request::HideFiles(origin, vec![it.rel.to_string()]));
                }
            }
            if self.filter.trim().is_empty() {
                ui.separator();
                tree_menu(ui, fold);
            }
        });
        if response.double_clicked() {
            ctx.requests.push(Request::OpenPath(path));
        }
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
        "Data"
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
        self.toolbar(ui, ctx.session, &mut fold);
        let columns = [Column::new("Name", Width::Fill), Column::new("Mod", Width::Share(ORIGIN_SHARE))];
        let (cols, sorted) = list_header(ui, &columns, &mut self.sort);
        if sorted {
            self.order(ctx.session);
        }
        if let Some(fold) = fold.take() {
            self.apply(fold);
        }
        if self.dirty {
            let needle = self.filter.trim().to_lowercase();
            self.tree.rows(&needle, self.only_conflicts, &mut self.rows);
            self.dirty = false;
        }
        if self.rows.is_empty() {
            ui.label(RichText::new("No files from mods.").color(p.text3));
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
