//! One row of the grid: background (stripe, hover, selection, drag), cells, input.
//!
//! Hover and selection fade instead of switching, and rows being dragged dim out: the motion
//! tells the user what is happening without extra labels.

use egui::{Align, Layout, Rect, Sense, Ui, UiBuilder, pos2, vec2};
use egui_glass::{Palette, paint::lerp};
use moon_core::{ModKind, Session};
use moon_grid::{DropTarget, Selection, ViewState, drop_side};
use moon_plugin::{Registry, RowAction, RowCtx};

use super::ROW_H;
use crate::app::{Action, Drag};

pub(super) struct Row<'a> {
    pub session: &'a Session,
    pub registry: &'a Registry,
    pub view: &'a ViewState,
    pub widths: &'a [f32],
    /// Index in the mod list.
    pub index: usize,
    pub stripe: bool,
    pub links: &'a super::links::Links,
    /// Space before the first column (the conflict-link gutter).
    pub left: f32,
}

/// What a row reports back to the grid.
#[derive(Default)]
pub(super) struct RowOut {
    pub action: Option<Action>,
    /// Where the insertion line goes, if the drag is over this row.
    pub drop_line: Option<f32>,
}

impl Row<'_> {
    pub(super) fn show(
        self,
        ui: &mut Ui,
        selection: &mut Selection,
        drag: &mut Option<Drag>,
        visible: &[moon_core::ModId],
        draggable: bool,
    ) -> RowOut {
        let p = Palette::get(ui.ctx());
        let list = self.session.mods();
        let entry = &list.entries()[self.index];
        let id = entry.id;
        let (full, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::hover());
        let rect = Rect::from_min_max(pos2(full.left() + self.left, full.top()), full.max);
        let resp = ui.interact(rect, ui.scope_id().with(("row", id)), Sense::click_and_drag());
        let mut out = RowOut::default();

        // --- input ---------------------------------------------------------------------------
        if resp.clicked() {
            let m = ui.input(|i| i.modifiers);
            selection.click(id, m.command, m.shift, visible);
        }
        if draggable && resp.drag_started() {
            if !selection.contains(id) {
                selection.click(id, false, false, visible);
            }
            *drag = Some(Drag { ids: selection.drag_set(id, list), target: None });
        }
        if let Some(state) = drag.as_mut()
            && let Some(pos) = ui.ctx().pointer_latest_pos()
            && pos.y >= rect.top()
            && pos.y < rect.bottom()
        {
            let side = drop_side(pos.y, rect.top(), rect.bottom());
            state.target = Some(DropTarget { row: id, side });
            out.drop_line = Some(if side == moon_core::Side::Before { rect.top() } else { rect.bottom() });
        }
        let dragged = drag.as_ref().is_some_and(|d| d.ids.contains(&id));

        // --- background ----------------------------------------------------------------------
        let ctx = ui.ctx();
        let hover = ctx.animate_bool_with_time(resp.id.with("hover"), resp.hovered() && drag.is_none(), 0.10);
        let selected = ctx.animate_bool_with_time(resp.id.with("sel"), selection.contains(id), 0.12);
        let fade = ctx.animate_bool_with_time(resp.id.with("drag"), dragged, 0.12);
        let base = match (entry.kind, self.stripe) {
            (ModKind::Separator, _) => p.fill2,
            (_, true) => p.fill,
            (_, false) => egui::Color32::TRANSPARENT,
        };
        let base = self.links.tint(&p, id).unwrap_or(base);
        let fill = lerp(lerp(base, p.fill2, hover), p.accent.gamma_multiply(0.32), selected);
        ui.painter().rect_filled(rect.shrink2(vec2(2.0, 0.5)), 6, fill);

        // --- cells ---------------------------------------------------------------------------
        let row_ctx =
            RowCtx { entry, priority: self.index, session: self.session, collapsed: self.view.collapsed.contains(&id) };
        let mut x = rect.left();
        let opacity = 1.0 - 0.55 * fade;
        // A separator is a band up to the priority column (MO2 keeps that column visible).
        let separator = entry.kind == ModKind::Separator;
        let mut band_end = rect.right();
        for (column, &width) in self.registry.columns().iter().zip(self.widths) {
            let cell = Rect::from_min_max(pos2(x + 6.0, rect.top()), pos2(x + width - 2.0, rect.bottom()));
            if separator {
                if column.id() != "priority" {
                    x += width;
                    continue;
                }
                band_end = band_end.min(x);
            }
            x += width;
            if !ui.is_rect_visible(cell) {
                continue;
            }
            let builder = UiBuilder::new().max_rect(cell).layout(Layout::left_to_right(Align::Center));
            // A child that does not take space in the parent: the row already did.
            let mut cell_ui = ui.new_child(builder);
            cell_ui.set_opacity(opacity);
            let acted = column.cell(&mut cell_ui, &row_ctx);
            out.action = out.action.or(acted.map(|a| to_action(a, selection)));
        }

        if separator {
            let band = Rect::from_min_max(rect.min, pos2(band_end, rect.bottom()));
            out.action = out.action.or(super::separator::show(ui, band, entry, !row_ctx.collapsed));
        }
        resp.context_menu(|ui| menu(ui, self.session, selection, id, &mut out));
        out
    }
}

/// A cell action becomes an app action. Toggling a selected row toggles the whole selection,
/// which is how bulk enable/disable works without a separate menu.
fn to_action(action: RowAction, selection: &Selection) -> Action {
    match action {
        RowAction::ToggleEnabled(id) => {
            let ids = if selection.contains(id) { selection.ids().to_vec() } else { vec![id] };
            Action::Toggle(ids, id)
        }
        RowAction::ToggleCollapsed(id) => Action::ToggleCollapsed(id),
    }
}

fn menu(ui: &mut Ui, session: &Session, selection: &Selection, id: moon_core::ModId, out: &mut RowOut) {
    let ids = if selection.contains(id) { selection.ids().to_vec() } else { vec![id] };
    if ui.button("Enable").clicked() {
        out.action = Some(Action::SetEnabled(ids.clone(), true));
        ui.close();
    }
    if ui.button("Disable").clicked() {
        out.action = Some(Action::SetEnabled(ids, false));
        ui.close();
    }
    if let Some(entry) = session.mods().get(id)
        && ui.button("Open folder").clicked()
    {
        let _ = open::that_detached(session.mod_dir(&entry.dir_name()));
        ui.close();
    }
}
