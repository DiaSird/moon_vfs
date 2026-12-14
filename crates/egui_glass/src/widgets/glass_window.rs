//! Glass-styled windows and modal dialogs.

use egui::{
    Align, Align2, Color32, Context, Frame, Id, Layout, Rect, RichText, Sense, Stroke, Ui, UiBuilder, Vec2, vec2,
};

use crate::Palette;

const MARGIN: i8 = 18;
const RADIUS: u8 = 14;

/// The screen height used by [`GlassWindow::tall`].
pub const TALL_SHARE: f32 = 0.7;

/// A resizable window or a centered modal dialog.
#[derive(Debug)]
#[must_use = "Call `show` to draw the window"]
pub struct GlassWindow {
    id: Id,
    title: String,
    subtitle: Option<String>,
    size: Vec2,
    percent: Option<Vec2>,
    min_width: f32,
    tall: bool,
    modal_share: Option<f32>,
    backdrop_rect: Option<Rect>,
    scroll: bool,
}

impl GlassWindow {
    pub fn new(id_salt: &str, title: impl Into<String>) -> Self {
        Self {
            id: Id::unique(("glass_window", id_salt)),
            title: title.into(),
            subtitle: None,
            size: vec2(520.0, 0.0),
            percent: None,
            min_width: 280.0,
            tall: false,
            modal_share: None,
            backdrop_rect: None,
            scroll: false,
        }
    }

    #[inline]
    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.subtitle = Some(text.into());
        self
    }

    /// The initial content size in points.
    /// A height of zero fits the content.
    #[inline]
    pub const fn size(mut self, width: f32, height: f32) -> Self {
        self.size = vec2(width, height);
        self
    }

    /// The content size as a fraction of the viewport.
    /// Takes precedence over [`Self::size`].
    #[inline]
    pub const fn percent(mut self, percent: Vec2) -> Self {
        self.percent = Some(percent);
        self
    }

    /// The minimum width in points.
    #[inline]
    pub const fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    /// Uses [`TALL_SHARE`] of the viewport height.
    #[inline]
    pub const fn tall(mut self) -> Self {
        self.tall = true;
        self
    }

    /// Opens a fixed, centered modal.
    #[inline]
    pub const fn modal(mut self, share: f32) -> Self {
        self.modal_share = Some(share);
        self
    }

    /// Restricts the modal backdrop to the given rectangle.
    ///
    /// Use the client area to exclude a custom application title bar.
    #[inline]
    pub const fn backdrop_rect(mut self, rect: Rect) -> Self {
        self.backdrop_rect = Some(rect);
        self
    }

    /// Scrolls the content vertically.
    #[inline]
    pub const fn scroll(mut self) -> Self {
        self.scroll = true;
        self
    }

    /// Shows the window and returns the content's value.
    pub fn show<R>(self, ctx: &Context, open: &mut bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        if !*open {
            return None;
        }

        let frame = Frame::window(&ctx.global_style()).inner_margin(MARGIN).corner_radius(RADIUS);

        if self.modal_share.is_some() {
            return Some(self.show_modal(ctx, open, frame, add));
        }

        let size = self.content_size(ctx.content_rect().size());

        self.show_window(ctx, open, frame, size, add)
    }

    /// Shows a regular, resizable window.
    fn show_window<R>(
        &self,
        ctx: &Context,
        open: &mut bool,
        frame: Frame,
        size: Vec2,
        add: impl FnOnce(&mut Ui) -> R,
    ) -> Option<R> {
        let fixed_height = size.y > 0.0;

        let window = egui::Window::new(&self.title)
            .id(self.id)
            .open(open)
            .frame(frame)
            .collapsible(false)
            .resizable(true)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .default_width(size.x)
            .min_width(self.min_width.min(size.x));

        let window = if fixed_height { window.default_height(size.y).min_height(80.0) } else { window };

        let response = window.show(ctx, |ui| {
            let bounds = ui.available_rect_before_wrap();

            self.show_subtitle(ui);

            if fixed_height {
                let min = ui.cursor().min;
                let body = Rect::from_min_max(min, bounds.max.max(min));

                self.show_body(ui, body, add)
            } else {
                self.show_auto_body(ui, add)
            }
        });

        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let popup_open = egui::Popup::is_any_open(ctx);
        let on_top = response.as_ref().is_some_and(|r| ctx.top_layer_id() == Some(r.response.layer_id));

        if escape && !popup_open && on_top {
            *open = false;
        }

        response.and_then(|r| r.inner)
    }

    /// Shows a modal whose size is independent of its contents.
    fn show_modal<R>(&self, ctx: &Context, open: &mut bool, frame: Frame, add: impl FnOnce(&mut Ui) -> R) -> R {
        let viewport = ctx.content_rect();
        let backdrop = self.backdrop_rect.unwrap_or(viewport).intersect(viewport);

        let size = self.content_size(backdrop.size());
        let mut close = false;

        let area = egui::Modal::default_area(self.id).constrain_to(backdrop);

        // Paint only the requested backdrop region.
        // The native modal backdrop is kept transparent.
        ctx.layer_painter(area.layer()).with_clip_rect(backdrop).rect_filled(
            backdrop,
            0.0,
            Color32::from_black_alpha(160),
        );

        let response =
            egui::Modal::new(self.id).area(area).frame(frame).backdrop_color(Color32::TRANSPARENT).show(ctx, |ui| {
                // Establish finite bounds before laying out content.
                ui.set_min_size(size);
                ui.set_max_size(size);

                let bounds = Rect::from_min_size(ui.cursor().min, size);

                close = self.show_header(ui);

                self.show_subtitle(ui);
                ui.add_space(10.0);

                let min = ui.cursor().min;
                let body = Rect::from_min_max(min, bounds.max.max(min));

                self.show_body(ui, body, add)
            });

        if close || response.should_close() {
            *open = false;
        }

        response.inner
    }

    /// Shows the modal title and close button.
    fn show_header(&self, ui: &mut Ui) -> bool {
        ui.horizontal_top(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                let close = close_button(ui);

                ui.with_layout(Layout::left_to_right(Align::Min), |ui| {
                    ui.add(egui::Label::new(RichText::new(&self.title).size(17.0).strong()).truncate());
                });

                close
            })
            .inner
        })
        .inner
    }

    /// Shows the optional subtitle.
    fn show_subtitle(&self, ui: &mut Ui) {
        if let Some(subtitle) = &self.subtitle {
            let p = Palette::get(ui.ctx());

            ui.label(RichText::new(subtitle).size(12.0).color(p.text3));

            ui.add_space(8.0);
        }
    }

    /// Shows content inside a bounded, isolated child UI.
    ///
    /// The child's measured size is not propagated to the parent.
    fn show_body<R>(&self, ui: &mut Ui, rect: Rect, add: impl FnOnce(&mut Ui) -> R) -> R {
        let mut body =
            ui.new_child(UiBuilder::new().id_salt("body").max_rect(rect).layout(Layout::top_down(Align::Min)));

        body.set_clip_rect(rect.intersect(ui.clip_rect()));

        let inner = if self.scroll {
            egui::ScrollArea::vertical().auto_shrink(false).show(&mut body, add).inner
        } else {
            add(&mut body)
        };

        // Allocate the original bounds, not the child's measured size.
        // This prevents content growth from feeding back into window size.
        ui.allocate_rect(rect, Sense::hover());

        inner
    }

    /// Shows content that determines its own height.
    fn show_auto_body<R>(&self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        if self.scroll { egui::ScrollArea::vertical().auto_shrink(true).show(ui, add).inner } else { add(ui) }
    }

    /// Resolves the content size independently of previous frames.
    fn content_size(&self, viewport: Vec2) -> Vec2 {
        let margin = Vec2::splat(f32::from(MARGIN) * 2.0);
        let available = (viewport - margin).max(Vec2::ZERO);

        let mut size = if let Some(percent) = self.percent {
            viewport * percent - margin
        } else if let Some(share) = self.modal_share {
            viewport * share - margin
        } else {
            self.size
        };

        if self.percent.is_none() && self.modal_share.is_none() && self.tall {
            size.y = viewport.y * TALL_SHARE - margin.y;
        }

        size.x = size.x.max(self.min_width).min(available.x);

        size.y = if self.modal_share.is_some() {
            size.y.max(80.0).min(available.y)
        } else {
            size.y.max(0.0).min(available.y)
        };

        size
    }
}

/// A round × button. Returns whether it was clicked.
fn close_button(ui: &mut Ui) -> bool {
    let p = Palette::get(ui.ctx());

    let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
    ui.painter().circle_filled(rect.center(), 11.0, p.fill2.gamma_multiply(0.6 + 0.4 * hover));
    let c = rect.center();
    let d = 3.6;
    let stroke = Stroke::new(1.5, if resp.hovered() { p.text } else { p.text2 });
    ui.painter().line_segment([c + vec2(-d, -d), c + vec2(d, d)], stroke);
    ui.painter().line_segment([c + vec2(-d, d), c + vec2(d, -d)], stroke);
    resp.on_hover_text("Close (Esc)").clicked()
}
