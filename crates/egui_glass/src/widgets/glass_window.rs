//! A dialog window in the style of macOS sheets: the title at the top left with an optional
//! subtitle, a round close button, roomy margins, and a size that does not change while the
//! content does. Replaces egui's window title bar (a centered title over a rule), which looks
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
    resizable: bool,
}

impl GlassWindow {
    /// `id_salt` keeps the window's place while its title changes (a mod's name).
    pub fn new(id_salt: &str, title: impl Into<String>) -> Self {
        Self {
            id: Id::unique(("glass_window", id_salt)),
            title: title.into(),
            subtitle: None,
            size: vec2(520.0, 0.0),
            resizable: false,
        }
    }

    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.subtitle = Some(text.into());
        self
    }

    /// The size of the content area. A height of 0 sizes to the content (small prompts);
    /// otherwise the window keeps this size whatever the content.
    pub const fn size(mut self, width: f32, height: f32) -> Self {
        self.size = vec2(width, height);
        self
    }

    /// Let the user resize the window (the size is then the initial one).
    pub const fn resizable(mut self) -> Self {
        self.resizable = true;
        self
    }

    /// Show the window; `open` is cleared by the close button and by Escape.
    pub fn show<R>(self, ctx: &Context, open: &mut bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        if !*open {
            return None;
        }
        let p = Palette::get(ctx);
        let frame = egui::Frame::window(&ctx.global_style()).inner_margin(18).corner_radius(14);
        let mut window = egui::Window::new(&self.title)
            .id(self.id)
            .title_bar(false)
            .collapsible(false)
            .frame(frame)
            .pivot(Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .resizable(self.resizable);
        let fixed = self.size.y > 0.0;
        window = match (fixed, self.resizable) {
            (true, false) => window.fixed_size(self.size),
            (true, true) => window.default_size(self.size).min_size(vec2(320.0, 200.0)),
            (false, _) => window.min_width(self.size.x).max_width(self.size.x),
        };
        let mut close = false;
        let out = window.show(ctx, |ui| {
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
            if fixed && !self.resizable {
                // Fill the fixed size, so the window keeps it however short the content is.
                ui.set_min_size(vec2(self.size.x, ui.available_height().max(0.0)));
            }
            add(ui)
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
