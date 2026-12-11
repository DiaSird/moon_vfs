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
    /// Columns to draw, in order: (index in the registry, width).
    pub cols: &'a [(usize, f32)],
    /// Index in the mod list.
    pub index: usize,
    pub stripe: bool,
    pub links: &'a super::links::Links,
    /// Space before the first column (the conflict-link gutter).
    pub left: f32,
}

/// Vertical move (points) before a press on a row becomes a drag: half a row.
const DRAG_START: f32 = super::ROW_H * 0.5;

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
        // MO2 opens the mod information on a double click.
        let mut info = None;
        if resp.double_clicked() && entry.kind == ModKind::Regular {
            info = Some(Action::ModInfo(id));
        }
        // A drag starts only after a real move: a press on a checkbox that wiggles a few
        // pixels (or is held a moment) must not move the row.
        let moved = ui.input(|i| match (i.pointer.press_origin(), i.pointer.latest_pos()) {
            (Some(a), Some(b)) => (b.y - a.y).abs() > DRAG_START,
            _ => false,
        });
        if draggable && drag.is_none() && resp.dragged() && moved {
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
        let columns = self.registry.columns();
        for (at, &(index, width)) in self.cols.iter().enumerate() {
            let column = &columns[index];
            let cell = Rect::from_min_max(pos2(x + 6.0, rect.top()), pos2(x + width - 2.0, rect.bottom()));
            if separator {
                // The band stops before the priority column when that is the last one;
                // elsewhere the band covers the whole row.
                if column.id() != "priority" || at + 1 != self.cols.len() {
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
            out.action = out.action.or(super::separator::show(
                ui,
                band,
                entry,
                !row_ctx.collapsed,
                self.session.meta(id).and_then(|m| m.color),
            ));
        }
        resp.context_menu(|ui| menu(ui, self.session, selection, id, &mut out));
        out.action = out.action.or(info);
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

/// A menu entry that sets the menu's result.
fn act(ui: &mut Ui, slot: &mut Option<Action>, label: &str, action: Action) {
    if ui.add(egui_glass::MenuItem::new(label)).clicked() {
        *slot = Some(action);
        ui.close();
    }
}

/// Separator colors offered in the menu (MO2 lets any color be picked; these cover the usual
/// "group by kind" uses and look right on the glass themes).
const SEPARATOR_COLORS: [[u8; 3]; 8] = [
    [0xff, 0xf5, 0x7a],
    [0xf0, 0xa0, 0x40],
    [0xe0, 0x5a, 0x5a],
    [0xc0, 0x6e, 0xd8],
    [0x5a, 0x8e, 0xe8],
    [0x4c, 0xb8, 0xc4],
    [0x5c, 0xc0, 0x6c],
    [0xe8, 0xe8, 0xe8],
];

/// The row's context menu, laid out like MO2's: create, edit, enable, open.
fn menu(ui: &mut Ui, session: &Session, selection: &Selection, id: moon_core::ModId, out: &mut RowOut) {
    use moon_core::Side;

    use crate::{
        app::Manage,
        ui::dialogs::{Dialog, Then},
    };
    let ids = if selection.contains(id) { selection.ids().to_vec() } else { vec![id] };
    let Some(entry) = session.mods().get(id) else { return };
    let slot = &mut out.action;
    let prompt = |title, text: String, then| Action::Open(Dialog::Prompt { title, text, then });
    if entry.kind == moon_core::ModKind::Regular {
        act(ui, slot, "Information…", Action::ModInfo(id));
        ui.separator();
    }

    act(ui, slot, "Create empty mod above", prompt("New mod", String::new(), Then::NewMod(Some((id, Side::Before)))));
    act(ui, slot, "Create empty mod below", prompt("New mod", String::new(), Then::NewMod(Some((id, Side::After)))));
    act(
        ui,
        slot,
        "Create separator above",
        prompt("New separator", String::new(), Then::NewSeparator(Some((id, Side::Before)))),
    );
    act(
        ui,
        slot,
        "Create separator below",
        prompt("New separator", String::new(), Then::NewSeparator(Some((id, Side::After)))),
    );
    ui.separator();
    send_to(ui, session, &ids, slot);
    ui.separator();
    if entry.kind != moon_core::ModKind::Foreign {
        act(ui, slot, "Rename…", prompt("Rename", entry.name.clone(), Then::Rename(id)));
        let what = if ids.len() == 1 { format!("`{}`", entry.name) } else { format!("{} mods", ids.len()) };
        act(
            ui,
            slot,
            "Remove…",
            Action::Open(Dialog::Confirm {
                title: "Remove mods",
                message: format!("Move {what} to the recycle bin?"),
                then: Manage::Remove(ids.clone()),
            }),
        );
    }
    // Only offered when there is something to restore, as MO2 does.
    if ids.iter().any(|&m| session.files(m).is_some_and(|f| !f.hidden().is_empty())) {
        act(ui, slot, "Restore hidden files", Action::Manage(Manage::RestoreHidden(ids.clone())));
    }
    if entry.kind == moon_core::ModKind::Separator {
        ui.menu_button("Color", |ui| {
            ui.horizontal(|ui| {
                for rgb in SEPARATOR_COLORS {
                    let [r, g, b] = rgb;
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
                    ui.painter().rect_filled(rect, 4, egui::Color32::from_rgb(r, g, b));
                    if resp.clicked() {
                        *slot = Some(Action::Manage(Manage::SetColor(id, Some(rgb))));
                        ui.close();
                    }
                }
            });
            if ui.add(egui_glass::MenuItem::new("Reset")).clicked() {
                *slot = Some(Action::Manage(Manage::SetColor(id, None)));
                ui.close();
            }
        });
    }
    ui.separator();
    act(ui, slot, "Enable selected", Action::SetEnabled(ids.clone(), true));
    act(ui, slot, "Disable selected", Action::SetEnabled(ids, false));
    act(ui, slot, "Enable all visible", Action::Manage(Manage::SetAllVisible(true)));
    act(ui, slot, "Disable all visible", Action::Manage(Manage::SetAllVisible(false)));
    ui.separator();
    act(ui, slot, "Expand all", Action::Manage(Manage::SetAllCollapsed(false)));
    act(ui, slot, "Collapse all", Action::Manage(Manage::SetAllCollapsed(true)));
    ui.separator();
    act(ui, slot, "Open in explorer", Action::Manage(Manage::OpenPath(session.mod_dir(&entry.dir_name()))));
}

/// MO2's "Send to" submenu: top, bottom, a priority, a separator's group.
fn send_to(ui: &mut Ui, session: &Session, ids: &[moon_core::ModId], slot: &mut Option<Action>) {
    use crate::{
        app::{Manage, SendTo},
        ui::dialogs::{Dialog, Then},
    };
    ui.menu_button("Send to", |ui| {
        let send = |to| Action::Manage(Manage::SendTo(ids.to_vec(), to));
        act(ui, slot, "Top", send(SendTo::Top));
        act(ui, slot, "Bottom", send(SendTo::Bottom));
        let ask = Dialog::Prompt { title: "Set priority", text: String::new(), then: Then::Priority(ids.to_vec()) };
        act(ui, slot, "Priority…", Action::Open(ask));
        ui.menu_button("Separator", |ui| {
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for sep in session.mods().entries().iter().filter(|e| e.kind == moon_core::ModKind::Separator) {
                    act(ui, slot, &sep.name, send(SendTo::Separator(sep.id)));
                }
            });
        });
    });
}
