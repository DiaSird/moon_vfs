//! The push button: frosted, accent (primary) or ghost, with a press animation.

use egui::{
    Color32, CornerRadius, Response, Role, Sense, Stroke, StrokeKind, TextStyle, Ui, Widget, WidgetInfo, WidgetText,
    vec2,
};

use crate::{
    Palette,
    paint::{gradient_rect, lighten},
};

/// The look of a [`Button`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Variant {
    /// A frosted control.
    #[default]
    Default,
    /// The accent gradient: the main action.
    Primary,
    /// No background until hovered.
    Ghost,
}

/// A push button.
#[derive(Debug)]
pub struct Button {
    text: WidgetText,
    variant: Variant,
    danger: bool,
    small: bool,
    selected: bool,
}

impl Button {
    pub fn new(text: impl Into<WidgetText>) -> Self {
        Self { text: text.into(), variant: Variant::Default, danger: false, small: false, selected: false }
    }

    pub const fn primary(mut self) -> Self {
        self.variant = Variant::Primary;
        self
    }

    /// Red text: destructive actions (combines with [`Self::ghost`]).
    pub const fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub const fn ghost(mut self) -> Self {
        self.variant = Variant::Ghost;
        self
    }

    pub const fn small(mut self) -> Self {
        self.small = true;
        self
    }

    /// Shown pressed (a toggle that is on).
    pub const fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

impl Widget for Button {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = Palette::get(ui.ctx());
        let (h, pad, style) = if self.small { (22.0, 8.0, TextStyle::Small) } else { (28.0, 12.0, TextStyle::Button) };
        let galley = self.text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, style);
        let size = vec2(galley.size().x + pad * 2.0, h);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), galley.text()));
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let enabled = ui.is_enabled();
        let press = ui.ctx().animate_bool_with_time(resp.id.with("press"), resp.is_pointer_button_down_on(), 0.08);
        let rect = rect.shrink2(rect.size() * 0.02 * press);
        let hover = enabled && resp.hovered();
        let cr = CornerRadius::same(if self.small { 6 } else { 7 });
        let painter = ui.painter();
        let dim = |c: Color32| if enabled { c } else { c.gamma_multiply(0.4) };
        let fg = if self.danger { p.danger } else { p.text };
        let text_color = match self.variant {
            Variant::Primary => {
                let (top, bottom) = if hover {
                    (lighten(p.accent, 0.3), lighten(p.accent, 0.1))
                } else {
                    (lighten(p.accent, 0.18), p.accent)
                };
                if enabled {
                    painter.add(
                        egui::Shadow { offset: [0, 1], blur: 3, spread: 0, color: p.accent.gamma_multiply(0.45) }
                            .as_shape(rect, cr),
                    );
                }
                gradient_rect(painter, rect, cr, dim(top), dim(bottom));
                p.on_accent()
            }
            Variant::Ghost => {
                if hover || self.selected {
                    painter.rect_filled(rect, cr, p.fill2);
                }
                fg
            }
            Variant::Default => {
                let fill = if self.selected {
                    p.accent.gamma_multiply(0.28)
                } else if hover {
                    p.fill2
                } else {
                    p.control
                };
                let stroke = if self.selected { p.accent.gamma_multiply(0.6) } else { p.line_strong };
                painter.rect(rect, cr, dim(fill), Stroke::new(1.0, dim(stroke)), StrokeKind::Inside);
                fg
            }
        };
        let pos = rect.center() - galley.size() / 2.0;
        painter.galley(pos, galley, dim(text_color));
        resp
    }
}
