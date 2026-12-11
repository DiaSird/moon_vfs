//! Controls with state: segmented control (sliding thumb), switch (sliding knob), search field.
//! The thumb and knob are animated so a change reads as motion, not as a jump.

use egui::{
    Color32, CornerRadius, Frame, Margin, Response, RichText, Role, Sense, Stroke, StrokeKind, TextStyle, Ui, Widget,
    WidgetInfo, WidgetText, pos2, vec2,
};

use super::Button;
use crate::{Palette, paint::lighten};

/// A segmented control: one of `labels`, with a sliding thumb. Returns whether it changed.
pub fn segmented<S: AsRef<str>>(ui: &mut Ui, id_salt: &str, value: &mut usize, labels: &[S], small: bool) -> Response {
    segmented_with(ui, id_salt, value, labels, &[], small)
}

/// [`segmented`] where segment `i` can be chosen only if `enabled[i]` (missing: enabled).
pub fn segmented_with<S: AsRef<str>>(
    ui: &mut Ui,
    id_salt: &str,
    value: &mut usize,
    labels: &[S],
    enabled: &[bool],
    small: bool,
) -> Response {
    let on = |i: usize| enabled.get(i).copied().unwrap_or(true);
    let p = Palette::get(ui.ctx());
    let style = if small { TextStyle::Small } else { TextStyle::Button };
    let (h, pad) = if small { (22.0, 10.0) } else { (28.0, 14.0) };
    let galleys: Vec<_> = labels
        .iter()
        .map(|l| {
            WidgetText::from(RichText::new(l.as_ref()).strong()).into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                style.clone(),
            )
        })
        .collect();
    let seg_w = galleys.iter().map(|g| g.size().x).fold(0.0, f32::max) + pad * 2.0;
    #[expect(clippy::cast_precision_loss, reason = "few segments")]
    let n = labels.len().max(1) as f32;
    let (rect, mut resp) = ui.allocate_exact_size(vec2(seg_w * n + 4.0, h), Sense::click());
    let id = ui.make_persistent_id(id_salt);
    if resp.clicked()
        && let Some(pos) = resp.interact_pointer_pos()
    {
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped index")]
        let i = (((pos.x - rect.left() - 2.0) / seg_w).floor().max(0.0) as usize).min(labels.len().saturating_sub(1));
        if i != *value && on(i) {
            *value = i;
            resp.mark_changed();
        }
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(8), p.fill2);
        #[expect(clippy::cast_precision_loss, reason = "few segments")]
        let x = ui.ctx().animate_value_with_time(id, *value as f32, 0.2);
        let thumb =
            egui::Rect::from_min_size(pos2(rect.left() + 2.0 + x * seg_w, rect.top() + 2.0), vec2(seg_w, h - 4.0));
        painter.add(
            egui::Shadow { offset: [0, 1], blur: 3, spread: 0, color: p.shadow.gamma_multiply(0.5) }.as_shape(thumb, 6),
        );
        let thumb_fill = if p.dark { lighten(p.wall_base, 0.22) } else { Color32::WHITE };
        painter.rect(thumb, CornerRadius::same(6), thumb_fill, Stroke::new(0.5, p.line_strong), StrokeKind::Inside);
        let hover_i = resp.hover_pos().map(|pos| ((pos.x - rect.left() - 2.0) / seg_w).floor());
        for (i, g) in galleys.into_iter().enumerate() {
            #[expect(clippy::cast_precision_loss, reason = "few segments")]
            let fi = i as f32;
            let c =
                egui::Rect::from_min_size(pos2(rect.left() + 2.0 + fi * seg_w, rect.top()), vec2(seg_w, h)).center();
            let color = if !on(i) && i != *value {
                p.text3.gamma_multiply(0.6)
            } else if i == *value || hover_i == Some(fi) {
                p.text
            } else {
                p.text2
            };
            painter.galley(c - g.size() / 2.0, g, color);
        }
    }
    resp
}

/// A macOS switch with a label on its right.
#[derive(Debug)]
pub struct Switch<'a> {
    on: &'a mut bool,
    label: WidgetText,
}

impl<'a> Switch<'a> {
    pub fn new(on: &'a mut bool, label: impl Into<WidgetText>) -> Self {
        Self { on, label: label.into() }
    }
}

impl Widget for Switch<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = Palette::get(ui.ctx());
        let galley = self.label.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, TextStyle::Body);
        let track = vec2(30.0, 18.0);
        let gap = if galley.size().x > 0.0 { 8.0 } else { 0.0 };
        let size = vec2(track.x + gap + galley.size().x, track.y.max(galley.size().y));
        let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
        if resp.clicked() {
            *self.on = !*self.on;
            resp.mark_changed();
        }
        resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), *self.on, galley.text()));
        if ui.is_rect_visible(rect) {
            let t = ui.ctx().animate_bool_with_time(resp.id, *self.on, 0.18);
            let tr = egui::Rect::from_min_size(pos2(rect.left(), rect.center().y - track.y / 2.0), track);
            let painter = ui.painter();
            let fill = crate::paint::lerp(p.fill2, p.ok, t);
            let enabled = ui.is_enabled();
            let fill = if enabled { fill } else { fill.gamma_multiply(0.4) };
            painter.rect(tr, CornerRadius::same(9), fill, Stroke::new(0.5, p.line_strong), StrokeKind::Inside);
            let knob_x = egui::lerp((tr.left() + 9.0)..=(tr.right() - 9.0), t);
            let c = pos2(knob_x, tr.center().y);
            painter.circle_filled(c + vec2(0.0, 0.5), 7.5, Color32::from_black_alpha(50));
            painter.circle_filled(c, 7.0, Color32::WHITE);
            let text_color = if enabled { p.text2 } else { p.text3 };
            painter.galley(pos2(tr.right() + gap, rect.center().y - galley.size().y / 2.0), galley, text_color);
        }
        resp
    }
}

/// A search field: a magnifier and a frameless text edit on a soft fill.
pub fn search_field(ui: &mut Ui, text: &mut String, hint: &str, width: f32) -> Response {
    let p = Palette::get(ui.ctx());
    Frame::new()
        .fill(p.fill2)
        .corner_radius(7)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                let painter = ui.painter();
                let stroke = Stroke::new(1.4, p.text2);
                painter.circle_stroke(r.center() - vec2(1.0, 1.0), 4.2, stroke);
                painter.line_segment([r.center() + vec2(2.0, 2.0), r.center() + vec2(5.5, 5.5)], stroke);
                let resp = ui.add(
                    egui::TextEdit::singleline(text)
                        .frame(egui::Frame::NONE)
                        // Text sits on its baseline; without descenders ("Filter") it looks
                        // high when centered on the line box, so it is set a little lower.
                        .margin(Margin { left: 0, right: 0, top: 3, bottom: 1 })
                        .hint_text(RichText::new(hint).color(p.text3))
                        .desired_width(width - 40.0),
                );
                if !text.is_empty() && ui.add(Button::new("✕").ghost().small()).clicked() {
                    text.clear();
                }
                resp
            })
            .inner
        })
        .inner
}
