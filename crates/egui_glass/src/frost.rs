//! Frosted glass for floating surfaces (dialogs) without a backdrop blur, which egui lacks.
//!
//! A CSS glass sheet blurs what is behind it. Here the window's own background (the painted
//! wallpaper: soft colour blobs, so already as smooth as a heavy blur) is painted again
//! under the sheet at the same screen place, and the sheet's tint goes over it lighter than
//! an opaque sheet would. The busy content between (lists, text) is left out, as a heavy blur
//! would leave it: the sheet stays readable and takes the wallpaper's colour.
//!
//! ```text
//!   ╭─────────────────────╮  <- glass_hi: a light line along the top edge
//!   │ wallpaper           │
//!   │ + window glass      │  <- what the main window shows there, without its content
//!   │ + sheet, lighter    │
//!   ╰─────────────────────╯
//! ```
//!
//! Under an OS backdrop or a picture there is nothing smooth to sample: [`paint_sheet`] then
//! paints the opaque sheet as before.

use egui::{Color32, Context, CornerRadius, Id, Painter, Rect, Stroke, TextureHandle, epaint::RectShape, pos2};

use crate::Palette;

/// How much of the sheet's opacity a frosted sheet keeps: the wallpaper shows through.
const SHEET_SHARE: f32 = 0.6;

/// What the window painted under its glass this frame, for frosted surfaces to sample.
#[derive(Clone)]
struct Source {
    /// The screen area the wallpaper covers.
    screen: Rect,
    /// UVs of the wallpaper shown over `screen` (cropped to keep its aspect).
    uv: Rect,
    texture: TextureHandle,
    /// The window's glass over it.
    glass: Color32,
}

fn key() -> Id {
    Id::unique("egui_glass_frost")
}

/// Remember the wallpaper the window shows (`None`: something else, nothing to sample).
pub(crate) fn set_source(ctx: &Context, source: Option<(Rect, Rect, TextureHandle, Color32)>) {
    ctx.data_mut(|d| match source {
        Some((screen, uv, texture, glass)) => d.insert_temp(key(), Some(Source { screen, uv, texture, glass })),
        None => d.insert_temp::<Option<Source>>(key(), None),
    });
}

/// A dialog's sheet over `rect`: frosted when the wallpaper can be sampled, else the opaque
/// sheet; then the light line along the top edge, as CSS glass has (`inset 0 1px 0`).
pub fn paint_sheet(painter: &Painter, rect: Rect, radius: CornerRadius) {
    let ctx = painter.ctx();
    let p = Palette::get(ctx);
    let source = ctx.data(|d| d.get_temp::<Option<Source>>(key())).flatten();
    match source {
        Some(s) => {
            let t = |x: f32, lo: f32, hi: f32| (x - lo) / (hi - lo).max(1.0);
            let uv = Rect::from_min_max(
                pos2(
                    egui::lerp(s.uv.x_range(), t(rect.left(), s.screen.left(), s.screen.right())),
                    egui::lerp(s.uv.y_range(), t(rect.top(), s.screen.top(), s.screen.bottom())),
                ),
                pos2(
                    egui::lerp(s.uv.x_range(), t(rect.right(), s.screen.left(), s.screen.right())),
                    egui::lerp(s.uv.y_range(), t(rect.bottom(), s.screen.top(), s.screen.bottom())),
                ),
            );
            painter.add(RectShape::filled(rect, radius, Color32::WHITE).with_texture(s.texture.id(), uv));
            painter.rect_filled(rect, radius, s.glass);
            painter.rect_filled(rect, radius, p.sheet.gamma_multiply(SHEET_SHARE));
        }
        None => {
            painter.rect_filled(rect, radius, p.sheet);
        }
    }
    let r = f32::from(radius.nw.max(radius.ne));
    painter.hline((rect.left() + r)..=(rect.right() - r), rect.top() + 1.0, Stroke::new(1.0, p.glass_hi));
}
