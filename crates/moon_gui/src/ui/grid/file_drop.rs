//! Archives dragged from the file manager over the rows: an insertion line where the mod
//! will go, as MO2 does; dropped outside the rows, it goes to the bottom.

use egui::{Pos2, Rect, Ui};
use egui_glass::Palette;
use moon_core::ModId;
use moon_grid::{DropTarget, drop_side};

use super::ROW_H;

/// Where the pointer is while files are dragged over the window.
///
/// winit sends no pointer moves during a drag from another program (on Windows the drag
/// runs in OLE's loop), so the system cursor is read there instead.
pub(super) fn pointer(ui: &Ui) -> Option<Pos2> {
    #[cfg(windows)]
    {
        let mut point = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
        // SAFETY: `point` is a valid, writable POINT for the call's duration.
        if unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&raw mut point) } != 0 {
            let inner = ui.ctx().input(|i| i.viewport().inner_rect)?;
            #[expect(clippy::cast_precision_loss, reason = "screen coordinates, far below 2^24")]
            let screen = egui::pos2(point.x as f32, point.y as f32) / ui.ctx().pixels_per_point();
            return Some(screen - inner.min.to_vec2());
        }
    }
    ui.ctx().pointer_latest_pos()
}

/// The row the files would be dropped on, while files are dragged over `area`; and the
/// insertion line painted for it. `top`: screen y of row 0.
pub(super) fn target(ui: &Ui, area: Rect, top: f32, ids: &[ModId]) -> Option<DropTarget> {
    let pos = pointer(ui).filter(|p| area.contains(*p))?;
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a row index on screen")]
    let row = ((pos.y - top) / ROW_H).floor().max(0.0) as usize;
    let id = *ids.get(row)?;
    #[expect(clippy::cast_precision_loss, reason = "row counts, far below 2^24")]
    let row_top = (row as f32).mul_add(ROW_H, top);
    let side = drop_side(pos.y, row_top, row_top + ROW_H);
    let y = if side == moon_core::Side::Before { row_top } else { row_top + ROW_H };
    let p = Palette::get(ui.ctx());
    let painter = ui.painter_at(area);
    painter.line_segment([egui::pos2(area.left() + 4.0, y), egui::pos2(area.right() - 4.0, y)], (2.0, p.accent));
    painter.circle_filled(egui::pos2(area.left() + 4.0, y), 3.5, p.accent);
    ui.ctx().request_repaint();
    Some(DropTarget { row: id, side })
}
