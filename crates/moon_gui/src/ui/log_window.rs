//! The log: every status message of this run, newest last (MO2's log dock). The status bar
//! shows one message for a few seconds; what scrolled by is here.

use std::{collections::VecDeque, time::Instant};

use egui::{RichText, ScrollArea};
use egui_glass::{Button, Palette, widgets::ToastLevel};
use moon_i18n::{k, t};

use crate::app::App;

mod writer;

/// Lines kept: a long session with many installs stays small.
const KEEP: usize = 2000;

#[derive(Debug)]
pub(crate) struct LogLine {
    pub level: ToastLevel,
    pub text: String,
    pub at: Instant,
}

/// The messages of this run.
#[derive(Debug)]
pub(crate) struct Log {
    lines: VecDeque<LogLine>,
    start: Instant,
    pub open: bool,
    pub scroll_latest: bool,
    writer: Option<writer::Writer>,
}

impl Log {
    pub(crate) fn new(home: &moon_core::AppHome) -> Self {
        Self {
            lines: VecDeque::new(),
            start: Instant::now(),
            open: false,
            scroll_latest: false,
            writer: writer::Writer::start(home.root().join("logs")),
        }
    }

    pub(crate) fn push(&mut self, level: ToastLevel, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(writer) = &self.writer {
            writer.push(level, text);
        }
        if self.lines.len() == KEEP {
            self.lines.pop_front();
        }
        self.lines.push_back(LogLine { level, text: text.to_owned(), at: Instant::now() });
    }

    /// `mm:ss` (or `h:mm:ss`) since the program started.
    fn stamp(&self, at: Instant) -> String {
        let s = at.duration_since(self.start).as_secs();
        if s >= 3600 {
            format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
        } else {
            format!("{:02}:{:02}", s / 60, s % 60)
        }
    }

    fn text(&self) -> String {
        self.lines.iter().map(|l| format!("{} {:?} {}\n", self.stamp(l.at), l.level, l.text)).collect()
    }
}

impl App {
    pub(super) fn log_window(&mut self) {
        if !self.log.open {
            return;
        }
        let mut open = true;
        let log = &mut self.log;
        egui_glass::GlassWindow::new("log", t(k::log::TITLE)).size(640.0, 320.0).show(&self.ctx, &mut open, |ui| {
            let p = Palette::get(ui.ctx());
            ui.horizontal(|ui| {
                if ui.add(Button::new(t(k::log::COPY)).small()).clicked() {
                    ui.ctx().copy_text(log.text());
                }
                if ui.add(Button::new(t(k::log::CLEAR)).small().ghost()).clicked() {
                    log.lines.clear();
                }
            });
            ui.add_space(4.0);
            if log.lines.is_empty() {
                ui.label(RichText::new(t(k::log::EMPTY)).color(p.text3));
                return;
            }
            let latest = std::mem::take(&mut log.scroll_latest);
            ScrollArea::vertical().auto_shrink(false).stick_to_bottom(true).show(ui, |ui| {
                for line in &log.lines {
                    let color = match line.level {
                        ToastLevel::Error => p.danger,
                        ToastLevel::Busy => p.text2,
                        _ => p.text,
                    };
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(log.stamp(line.at)).monospace().small().color(p.text3));
                        ui.label(RichText::new(&line.text).color(color));
                    });
                }
                if latest {
                    ui.scroll_to_cursor(Some(egui::Align::BOTTOM));
                }
            });
        });
        self.log.open = open;
    }
}
