//! The status bar: the last message with an icon (a spinner while its work runs), and a
//! pulsing dot while other jobs run. Messages stay here rather than in toasts: scans and
//! installs report often, and cards over the list would get in the way.

use std::time::Duration;

use egui::{Align, Layout, Margin, RichText};
use egui_glass::{
    Palette,
    widgets::{self, ToastLevel},
};

use crate::app::App;

/// Info and success messages stay this long, then fade; errors and work in progress stay.
const LIFE: Duration = Duration::from_secs(10);
const FADE: Duration = Duration::from_secs(2);

impl App {
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let p = Palette::get(&self.ctx);
        egui::Panel::bottom("status")
            .exact_size(26.0)
            .show_separator_line(false)
            .frame(egui::Frame::NONE.inner_margin(Margin::symmetric(12, 0)))
            .show(ui, |ui| {
                ui.horizontal_centered(|ui| {
                    let busy_message = self.status.as_ref().is_some_and(|s| s.level == ToastLevel::Busy);
                    if self.jobs.is_busy() && !busy_message {
                        widgets::dot(ui, p.accent, true);
                    }
                    let mut dismiss = false;
                    if let Some(status) = &self.status {
                        let alpha = match status.level {
                            ToastLevel::Error | ToastLevel::Busy => 1.0,
                            ToastLevel::Info | ToastLevel::Success => {
                                let left = LIFE.saturating_sub(status.at.elapsed()).as_secs_f32();
                                (left / FADE.as_secs_f32()).min(1.0)
                            }
                        };
                        if alpha > 0.0 {
                            let (icon, text) = match status.level {
                                ToastLevel::Error => (p.danger, p.danger),
                                ToastLevel::Success => (p.ok, p.text),
                                ToastLevel::Info | ToastLevel::Busy => (p.accent, p.text),
                            };
                            ui.spacing_mut().item_spacing.x = 6.0;
                            if status.level == ToastLevel::Busy {
                                ui.add(egui::Spinner::new().size(13.0).color(icon));
                            } else {
                                widgets::notice_icon_sized(ui, status.level, icon.gamma_multiply(alpha), 14.0);
                            }
                            let label = egui::Label::new(
                                RichText::new(&status.text).size(12.0).color(text.gamma_multiply(alpha)),
                            )
                            .truncate()
                            .sense(egui::Sense::click());
                            let response = ui.add(label);
                            // An error stays until read: a click clears it.
                            if status.level == ToastLevel::Error && response.on_hover_text("Click to dismiss").clicked()
                            {
                                dismiss = true;
                            }
                            if alpha < 1.0 {
                                ui.ctx().request_repaint();
                            } else if matches!(status.level, ToastLevel::Info | ToastLevel::Success) {
                                ui.ctx().request_repaint_after(
                                    LIFE.saturating_sub(FADE).saturating_sub(status.at.elapsed()),
                                );
                            }
                        }
                    }
                    if dismiss {
                        self.status = None;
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
