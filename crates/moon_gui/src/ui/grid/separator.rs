//! A separator row, drawn as MO2 does: a band across the row with the title centered and a
//! collapse arrow, instead of cells.

use egui::{Align2, Rect, Sense, Shape, Stroke, TextStyle, Ui, vec2};
use egui_glass::Palette;
use moon_core::ModEntry;

use crate::app::Action;

/// Paint the band over `band` and handle the arrow; `open`: the group is expanded.
pub(super) fn show(ui: &mut Ui, band: Rect, entry: &ModEntry, open: bool) -> Option<Action> {
    let p = Palette::get(ui.ctx());
    ui.painter().rect_filled(band.shrink2(vec2(2.0, 1.0)), 5, p.accent.gamma_multiply(0.22));

    let arrow = Rect::from_min_size(band.min, vec2(22.0, band.height()));
    let resp = ui.interact(arrow, ui.scope_id().with(("sep_arrow", entry.id)), Sense::click());
    // 0 = folded (pointing right), 1 = open (pointing down).
    let t = ui.ctx().animate_bool_with_time(resp.id, open, 0.15);
    let angle = t * std::f32::consts::FRAC_PI_2;
    let (sin, cos) = angle.sin_cos();
    let c = arrow.center();
    let rot = |x: f32, y: f32| c + vec2(x * cos - y * sin, x * sin + y * cos);
    let color = if resp.hovered() { p.text } else { p.text2 };
    ui.painter().add(Shape::line(vec![rot(-2.5, -4.0), rot(3.0, 0.0), rot(-2.5, 4.0)], Stroke::new(1.6, color)));

    let font = TextStyle::Body.resolve(ui.style());
    let text = ui.painter().layout_no_wrap(entry.name.clone(), font, p.text);
    let pos = Align2::CENTER_CENTER.anchor_size(band.center(), text.size()).min;
    ui.painter().with_clip_rect(band.shrink2(vec2(24.0, 0.0))).galley(pos, text, p.text);

    resp.clicked().then_some(Action::ToggleCollapsed(entry.id))
}
