//! The status bar: the last message (fading out), and a pulsing dot while jobs run.

use std::time::Duration;

use egui::{Align, Layout, Margin, RichText};
use egui_glass::{Palette, widgets};

use crate::app::App;

/// Messages fade out over this time after appearing; errors stay.
const FADE: Duration = Duration::from_secs(6);

impl App {
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let p = Palette::get(&self.ctx);
        egui::Panel::bottom("status")
            .exact_size(26.0)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.inner_margin(Margin::symmetric(12, 0)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    if self.jobs.is_busy() {
                        widgets::dot(ui, p.accent, true);
                    }
                    if let Some(status) = &self.status {
                        let (color, alpha) = if status.error {
                            (p.danger, 1.0)
                        } else {
                            let left = FADE.saturating_sub(status.at.elapsed()).as_secs_f32() / FADE.as_secs_f32();
                            (p.text2, left.clamp(0.0, 1.0))
                        };
                        ui.label(RichText::new(&status.text).size(11.5).color(color.gamma_multiply(alpha)));
                    }
                    if let Some(session) = &self.session {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let enabled = session.mods().active_layers().count();
                            ui.label(
                                RichText::new(format!(
                                    "{enabled}/{} active · {} files",
                                    session.mods().len(),
                                    session.overlay().len()
                                ))
                                .size(11.5)
                                .color(p.text3),
                            );
                        });
                    }
                });
            });
    }
}
