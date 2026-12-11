//! The grid header: column titles that sort on click, with an animated direction arrow.

use egui::{Align2, Sense, Stroke, TextStyle, Ui, pos2, vec2};
use egui_glass::Palette;
use moon_grid::{SortBy, ViewState};
use moon_plugin::Registry;

const HEADER_H: f32 = 26.0;

/// `left`: space before the first column (the conflict-link gutter). `all_enabled`: whether
/// the visible mods are all enabled (`Some(true)`), none (`Some(false)`) or some (`None`);
/// drawn as a check box over the enabled column. Returns the state the user clicked it to.
pub(super) fn show(
    ui: &mut Ui,
    registry: &Registry,
    widths: &[f32],
    view: &mut ViewState,
    left: f32,
    all_enabled: Option<bool>,
) -> Option<bool> {
    let mut set_all = None;
    let p = Palette::get(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEADER_H), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.hline(rect.x_range(), rect.bottom() - 0.5, Stroke::new(1.0, p.line));

    let font = TextStyle::Small.resolve(ui.style());
    let mut x = rect.left() + left;
    for (column, &width) in registry.columns().iter().zip(widths) {
        let cell = egui::Rect::from_min_size(pos2(x, rect.top()), vec2(width, HEADER_H));
        x += width;
        // The priority column sorts by the list order itself; others by their values. Compared
        // without building a `SortBy` (which owns a String): this runs every frame.
        let is_priority = column.id() == "priority";
        let sortable = is_priority || column.sortable();
        let active = match &view.sort {
            SortBy::Priority => is_priority,
            SortBy::Column(id) => id == column.id(),
        };
        if column.id() == "enabled" {
            // MO2-style "check all": checks or unchecks every visible mod.
            let mut checked = all_enabled == Some(true);
            let indeterminate = all_enabled.is_none();
            let builder = egui::UiBuilder::new()
                .max_rect(cell.shrink2(vec2(6.0, 0.0)))
                .layout(egui::Layout::left_to_right(egui::Align::Center));
            let mut child = ui.new_child(builder);
            let check = egui::Checkbox::without_text(&mut checked).indeterminate(indeterminate);
            if child.add(check).on_hover_text("Enable or disable all visible mods").changed() {
                set_all = Some(checked);
            }
            continue;
        }
        let resp = ui.interact(cell, ui.scope_id().with(("header", column.id())), Sense::click());
        let color = if active || resp.hovered() { p.text } else { p.text2 };
        painter.text(
            pos2(cell.left() + 8.0, cell.center().y),
            Align2::LEFT_CENTER,
            column.title(),
            font.clone(),
            color,
        );

        if active {
            // Rotates between up and down when the direction flips.
            let t = ui.ctx().animate_bool_with_time(ui.scope_id().with("sort_dir"), view.ascending, 0.15);
            let c = pos2(cell.right() - 12.0, cell.center().y);
            let dy = egui::lerp(3.0..=-3.0, t);
            painter.line_segment([c + vec2(-3.5, -dy * 0.5), c + vec2(0.0, dy * 0.5)], Stroke::new(1.4, p.accent));
            painter.line_segment([c + vec2(0.0, dy * 0.5), c + vec2(3.5, -dy * 0.5)], Stroke::new(1.4, p.accent));
        }
        if sortable && resp.clicked() {
            view.click_header(if is_priority { SortBy::Priority } else { SortBy::Column(column.id().to_owned()) });
        }
    }
    set_all
}
