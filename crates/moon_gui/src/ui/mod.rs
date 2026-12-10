//! Drawing: the window is a title bar, a toolbar, the grid with a side panel, a status bar.
//! Without an open instance the grid area shows the welcome screen instead.

pub(crate) mod grid;
pub(crate) mod new_game;
mod settings_window;
mod side;
mod status;
mod title_bar;
mod toolbar;
mod welcome;

use egui::{Margin, Ui};
use egui_glass::Palette;

use crate::app::App;

impl App {
    pub(crate) fn draw(&mut self, ui: &mut Ui) {
        self.title_bar(ui);
        self.status_bar(ui);
        if self.session.is_some() {
            self.side_panel(ui);
        }
        let p = Palette::get(&self.ctx);
        egui::CentralPanel::no_frame().show(ui, |ui| {
            egui::Frame::NONE.inner_margin(Margin::symmetric(10, 6)).show(ui, |ui| {
                if self.session.is_some() {
                    self.grid(ui);
                } else {
                    self.welcome(ui, &p);
                }
            });
        });
        self.new_game_window();
        self.settings_window();
    }

    fn grid(&mut self, ui: &mut Ui) {
        let Some(session) = &self.session else { return };
        grid::Grid {
            session,
            registry: &self.registry,
            view: &mut self.settings.view,
            selection: &mut self.selection,
            drag: &mut self.drag,
            cache: &mut self.rows,
            actions: &mut self.actions,
        }
        .show(ui);
    }
}
