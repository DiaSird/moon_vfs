//! A dialog window in the style of macOS sheets: the title at the top left with an optional
//! subtitle, a round close button, roomy margins, and a size that does not change while the
//! content does (only when the user drags its border). Replaces egui's window title bar (a centered title over a rule), which looks
//! like a debug panel next to the glass widgets.

use egui::{Align, Align2, Context, Id, Layout, RichText, Sense, Stroke, Ui, Vec2, vec2};

use crate::Palette;

/// A dialog window. `show` returns the content's value while the window is open.
#[derive(Debug)]
pub struct GlassWindow {
    id: Id,
    title: String,
    subtitle: Option<String>,
    size: Vec2,
    /// Share of the screen height to use instead of `size.y`.
    tall: Option<f32>,
    scroll: bool,
}

/// Room between the window's edge and its content.
const MARGIN: i8 = 18;
const RADIUS: u8 = 14;

/// The screen share [`GlassWindow::tall`] uses: high enough for long lists, low enough to
/// leave the main window visible around it.
pub const TALL_SHARE: f32 = 0.7;

impl GlassWindow {
    /// `id_salt` keeps the window's place while its title changes (a mod's name).
    pub fn new(id_salt: &str, title: impl Into<String>) -> Self {
        Self {
            id: Id::unique(("glass_window", id_salt)),
            title: title.into(),
            subtitle: None,
            size: vec2(520.0, 0.0),
            tall: None,
            scroll: false,
        }
    }

    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.subtitle = Some(text.into());
        self
    }

    /// The initial size of the content area. A height of 0 sizes to the content (small
    /// prompts); otherwise the window keeps this size whatever the content. Every window can
    /// be resized by the user: a fixed size never fits every screen, font and translation.
    pub const fn size(mut self, width: f32, height: f32) -> Self {
        self.size = vec2(width, height);
        self
    }

    /// A fixed height of [`TALL_SHARE`] of the screen: windows with tabs keep their height
    /// whichever tab is shown (content that does not fit scrolls, see [`Self::scroll`]).
    pub const fn tall(mut self) -> Self {
        self.tall = Some(TALL_SHARE);
        self
    }

    /// Put the content in a scroll area filling the window (for a fixed height).
    pub const fn scroll(mut self) -> Self {
        self.scroll = true;
        self
    }

    /// Show the window; `open` is cleared by the close button and by Escape.
    pub fn show<R>(self, ctx: &Context, open: &mut bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        if !*open {
            return None;
        }
        let p = Palette::get(ctx);
        let mut size = self.size;
        if let Some(share) = self.tall {
            // The frame's margins (18 each side) are outside the size.
            size.y = (ctx.content_rect().height() * share - 36.0).max(240.0);
        }
        // The sheet is painted by `frost::paint_sheet` (first thing in the content, so under
        // it); the frame keeps the border and the shadow.
        let frame = egui::Frame::window(&ctx.global_style())
            .inner_margin(MARGIN)
            .corner_radius(RADIUS)
            .fill(egui::Color32::TRANSPARENT);
        let window = egui::Window::new(&self.title)
            .id(self.id)
            .title_bar(false)
            .collapsible(false)
            .frame(frame)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .resizable(true)
            .min_size(vec2(280.0_f32.min(size.x), 80.0));
        let fixed = size.y > 0.0;
        let window = if fixed { window.default_size(size) } else { window.default_width(size.x) };
        let mut close = false;
        let out = window.show(ctx, |ui| {
            let sheet = ui.max_rect().expand(f32::from(MARGIN));
            let painter = ui.ctx().layer_painter(ui.layer_id()).with_clip_rect(sheet);
            crate::frost::paint_sheet(&painter, sheet, egui::CornerRadius::same(RADIUS));
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(&self.title).size(17.0).strong().color(p.text));
                    if let Some(sub) = &self.subtitle {
                        ui.label(RichText::new(sub).size(12.0).color(p.text3));
                    }
                });
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| close = close_button(ui, &p));
            });
            ui.add_space(10.0);
            if !fixed {
                return add(ui);
            }
            // The body takes exactly the room left: a short tab does not shrink the window
            // and a long one does not grow it (it scrolls or clips).
            // Only the body's rect is allocated, whatever the content takes: a resizable window
            // grows to its content, and content sized from the room left would grow it again
            // every frame.
            // egui's first (invisible) sizing pass has almost no width; grids keep the column
            // widths they get there, so that pass is given the initial size.
            let width = if ui.is_sizing_pass() { size.x } else { ui.available_width() };
            let body = egui::Rect::from_min_size(ui.cursor().min, vec2(width, ui.available_height().max(0.0)));
            let builder = egui::UiBuilder::new().max_rect(body).layout(Layout::top_down(Align::Min));
            let mut child = ui.new_child(builder);
            child.set_clip_rect(body.intersect(ui.clip_rect()));
            let inner = if self.scroll {
                egui::ScrollArea::vertical().auto_shrink(false).show(&mut child, add).inner
            } else {
                add(&mut child)
            };
            ui.allocate_rect(body, Sense::hover());
            inner
        });
        // Escape closes the top dialog, unless a popup (menu, combo box) is open in it.
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !egui::Popup::is_any_open(ctx);
        let on_top = ctx.top_layer_id() == out.as_ref().map(|o| o.response.layer_id);
        if close || (escape && on_top) {
            *open = false;
        }
        out.and_then(|o| o.inner)
    }
}

/// A round × button. Returns whether it was clicked.
fn close_button(ui: &mut Ui, p: &Palette) -> bool {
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
