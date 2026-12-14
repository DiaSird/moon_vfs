//! The header of a side panel list, with what the mod grid's header offers: click a title to
//! sort (again: reverse), drag a title to reorder, drag an edge to resize (double click:
//! default width), right click to show or hide columns. The layout and the sort are kept
//! per list in the settings (`PanelCtx::lists`).
//!
//! Also the cell painter the lists share: text cut with "…" to its column, and a tooltip
//! with the full text of every cut cell when the row is hovered.

use egui::{
    Align2, Color32, CursorIcon, FontId, Rangef, Rect, Response, Sense, Stroke, TextStyle, Ui, pos2,
    text::{LayoutJob, TextWrapping},
    vec2,
};
use egui_glass::{MenuItem, Palette, widgets::SortBy};
use moon_grid::{ListView, SortKey};
use moon_i18n::{k, t};

const HEADER_H: f32 = 24.0;
const EDGE: f32 = 6.0;
const DRAG_START: f32 = 6.0;
const GAP: f32 = 8.0;
/// Room for the list's floating scroll bar on the right.
const SCROLL_BAR: f32 = 12.0;

/// How wide a column is by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Width {
    Fixed(f32),
    /// A share of the row.
    Share(f32),
    /// The rest; the list's main column, always shown.
    Fill,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Col<'a> {
    pub(super) id: &'static str,
    pub(super) title: &'a str,
    pub(super) width: Width,
    pub(super) sortable: bool,
}

impl<'a> Col<'a> {
    pub(super) const fn new(id: &'static str, title: &'a str, width: Width) -> Self {
        Self { id, title, width, sortable: true }
    }
}

/// The header's result: the x range of each column (by index into the columns given;
/// `None` when hidden) and the sort order.
pub(super) struct Header {
    pub(super) cols: Vec<Option<Rangef>>,
    pub(super) sort: SortBy,
}

impl Header {
    /// The cell of column `c` in `row`, when shown.
    pub(super) fn cell(&self, c: usize, row: Rect) -> Option<Rect> {
        self.cols[c].map(|x| Rect::from_x_y_ranges(x, row.y_range()))
    }
}

/// Paint the header. `default_sort`: the column index and direction when the user never
/// chose one.
pub(super) fn header(ui: &mut Ui, columns: &[Col<'_>], view: &mut ListView, default_sort: SortBy) -> Header {
    let p = Palette::get(ui.ctx());
    let (rect, back) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER_H), Sense::click());
    let ids: Vec<&str> = columns.iter().map(|c| c.id).collect();
    // The fill column is never hidden: it is the list itself.
    let order: Vec<usize> =
        view.columns.order(&ids).into_iter().chain(columns.iter().position(|c| c.width == Width::Fill)).fold(
            Vec::new(),
            |mut v, i| {
                if !v.contains(&i) {
                    v.push(i);
                }
                v
            },
        );
    let row = Rangef::new(rect.left() + 6.0, rect.right() - SCROLL_BAR);
    let width_of = |i: usize| match (view.columns.width(columns[i].id), columns[i].width) {
        (_, Width::Fill) => 0.0,
        (Some(w), _) => w,
        (None, Width::Fixed(w)) => w,
        (None, Width::Share(s)) => row.span() * s,
    };
    let fixed: f32 = order.iter().map(|&i| width_of(i)).sum::<f32>() + GAP * order.len().saturating_sub(1) as f32;
    let fill = (row.span() - fixed).max(40.0);
    let mut cols = vec![None; columns.len()];
    let mut x = row.min;
    for &i in &order {
        let w = if columns[i].width == Width::Fill { fill } else { width_of(i) };
        cols[i] = Some(Rangef::new(x, x + w));
        x += w + GAP;
    }

    let sort = view
        .sort
        .as_ref()
        .and_then(|k| ids.iter().position(|id| *id == k.column).map(|c| SortBy::new(c, k.descending)))
        .unwrap_or(default_sort);
    let font = TextStyle::Small.resolve(ui.style());
    let shown: Vec<&str> = order.iter().map(|&i| columns[i].id).collect();
    let cells: Vec<Rect> =
        order.iter().filter_map(|&i| cols[i]).map(|x| Rect::from_x_y_ranges(x, rect.y_range())).collect();
    let mut reorder = None;
    for (at, &i) in order.iter().enumerate() {
        let column = &columns[i];
        let cell = cells[at];
        let id = ui.scope_id().with(("list_title", column.id));
        let resp = ui.interact(cell.with_max_x(cell.right() - EDGE / 2.0), id, Sense::click_and_drag());
        let active = sort.column == i;
        let color = if active || resp.hovered() { p.text } else { p.text3 };
        let arrow = match (active, sort.descending) {
            (false, _) => "",
            (true, false) => " ⏶",
            (true, true) => " ⏷",
        };
        let title = format!("{}{arrow}", column.title);
        ui.painter().with_clip_rect(cell).text(cell.left_center(), Align2::LEFT_CENTER, title, font.clone(), color);
        if column.sortable && resp.clicked() {
            let descending = active && !sort.descending;
            view.sort = Some(SortKey { column: column.id.to_owned(), descending });
        }
        // The press origin is kept here: egui clears its own on the release frame, the one
        // frame where the move is applied.
        if resp.drag_started()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            ui.data_mut(|d| d.insert_temp(id, pos.x));
        }
        if (resp.dragged() || resp.drag_stopped())
            && let (Some(origin), Some(pos)) =
                (ui.data(|d| d.get_temp::<f32>(id)), ui.input(|i| i.pointer.latest_pos()))
            && (pos.x - origin).abs() > DRAG_START
        {
            reorder = Some((column.id, pos.x));
        }
        resp.context_menu(egui_glass::frost::menu_contents(|ui| menu(ui, columns, view)));
    }
    // A border between titles, as a table has.
    for cell in cells.iter().skip(1) {
        let x = cell.left() - GAP / 2.0;
        ui.painter().vline(x, rect.y_range().shrink(4.0), Stroke::new(1.0, p.line));
    }
    // Edges after every title: where they overlap the later widget wins, and an edge reaches
    // into the next title (a resize must not turn into a reorder). Right of the fill column the
    // columns are pinned to the right side, so a border there sizes the column after it: the
    // border then follows the pointer. The last border there has nothing to size.
    let fill_at = order.iter().position(|&i| columns[i].width == Width::Fill).unwrap_or(usize::MAX);
    for (at, &i) in order.iter().enumerate() {
        match order.get(at + 1) {
            Some(&n) if at >= fill_at => resize(ui, cells[at], cells[at + 1], true, &ids, columns[n].id, view),
            None if at >= fill_at => {}
            _ => resize(ui, cells[at], cells[at], false, &ids, columns[i].id, view),
        }
    }
    if let Some((id, x)) = reorder {
        let to = cells.iter().position(|c| x < c.center().x).unwrap_or(cells.len());
        let gap = cells.get(to).map_or_else(|| cells.last().map_or(0.0, |c| c.right()), |c| c.left() - GAP / 2.0);
        ui.painter().vline(gap, rect.y_range(), Stroke::new(2.0, p.accent));
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        if ui.input(|i| i.pointer.any_released()) {
            let from = shown.iter().position(|c| *c == id).unwrap_or(0);
            view.columns.move_to(&shown, id, if to > from { to - 1 } else { to });
        }
    }
    back.context_menu(egui_glass::frost::menu_contents(|ui| menu(ui, columns, view)));
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p.line));
    let sort = view
        .sort
        .as_ref()
        .and_then(|k| ids.iter().position(|id| *id == k.column).map(|c| SortBy::new(c, k.descending)))
        .unwrap_or(default_sort);
    Header { cols, sort }
}

/// The draggable border after `edge_of`, sizing `sized` (`inverse`: the column after the
/// border, which a drag to the right makes narrower).
fn resize(ui: &Ui, edge_of: Rect, sized: Rect, inverse: bool, ids: &[&str], id: &'static str, view: &mut ListView) {
    let edge = Rect::from_center_size(pos2(edge_of.right() + GAP / 2.0, edge_of.center().y), vec2(EDGE, HEADER_H));
    let resp = ui.interact(edge, ui.scope_id().with(("list_edge", id, inverse)), Sense::click_and_drag());
    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
    }
    if resp.dragged() {
        let delta = resp.drag_delta().x;
        let width = if inverse { sized.width() - delta } else { sized.width() + delta };
        view.columns.set_width(ids, id, width.max(24.0));
    }
    if resp.double_clicked() {
        view.columns.reset_width(id);
    }
}

fn menu(ui: &mut Ui, columns: &[Col<'_>], view: &mut ListView) {
    for column in columns.iter().filter(|c| c.width != Width::Fill) {
        let shown = !view.columns.is_hidden(column.id);
        if ui.add(MenuItem::new(column.title).trailing(if shown { "✔" } else { "" })).clicked() {
            let ids: Vec<&str> = columns.iter().map(|c| c.id).collect();
            view.columns.set_hidden(&ids, column.id, shown);
        }
    }
    ui.separator();
    if ui.add(MenuItem::new(t(k::mods::RESET_COLUMNS))).clicked() {
        // Columns only: a tree or flat display stays as chosen.
        *view = ListView { flat: view.flat, ..ListView::default() };
        ui.close();
    }
}

/// Cells of one row: paints text cut to its cell and remembers what was cut, for the
/// row's tooltip.
pub(super) struct Cells {
    cut: Vec<String>,
}

impl Cells {
    pub(super) fn new() -> Self {
        Self { cut: Vec::new() }
    }

    /// `text` left (or right) aligned in `cell`, cut with "…" when it does not fit.
    pub(super) fn text(&mut self, ui: &Ui, cell: Option<Rect>, text: &str, font: FontId, color: Color32, right: bool) {
        let Some(cell) = cell else { return };
        let mut job = LayoutJob::simple_singleline(text.to_owned(), font, color);
        job.wrap = TextWrapping::truncate_at_width(cell.width().max(0.0));
        let galley = ui.painter().layout_job(job);
        if galley.elided {
            self.cut.push(text.to_owned());
        }
        let x = if right { cell.right() - galley.size().x } else { cell.left() };
        ui.painter().galley(pos2(x, cell.center().y - galley.size().y / 2.0), galley, color);
    }

    /// Body-sized text.
    pub(super) fn body(&mut self, ui: &Ui, cell: Option<Rect>, text: &str, color: Color32) {
        self.text(ui, cell, text, TextStyle::Body.resolve(ui.style()), color, false);
    }

    /// Small text.
    pub(super) fn small(&mut self, ui: &Ui, cell: Option<Rect>, text: &str, color: Color32, right: bool) {
        self.text(ui, cell, text, TextStyle::Small.resolve(ui.style()), color, right);
    }

    /// The row's tooltip: the full text of every cut cell, then `extra` lines (`has_extra`:
    /// whether there are any; no tooltip at all when nothing was cut and there are none).
    pub(super) fn tooltip(self, response: Response, has_extra: bool, extra: impl FnOnce(&mut Ui)) -> Response {
        if self.cut.is_empty() && !has_extra {
            return response;
        }
        response.on_hover_ui(egui_glass::frost::tooltip_contents(|ui| {
            for text in &self.cut {
                ui.label(text);
            }
            if has_extra {
                extra(ui);
            }
        }))
    }
}
