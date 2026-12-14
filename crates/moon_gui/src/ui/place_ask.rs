//! "Where do these files go?": an archive has loose files of a kind the game has no rule for
//! (its data folder is the game folder, so the top of a mod proves nothing). The user names a
//! folder per extension; the answer is remembered for the game.
//!
//! ```text
//!  Where do these files go?
//!  MyMod: Lies of P has no rule for these files.
//!  .lua   [LiesofP/Binaries/Win64/ue4ss/Mods    ] [Browse…]
//!  [x] Remember for this game
//!                                 [Install] [Cancel]
//! ```

use egui::{RichText, Ui};
use egui_glass::{Button, Palette};
use moon_core::install::layout::{self, PlaceRule};
use moon_i18n::{k, t, tf};

use crate::{app::App, jobs::PlaceAsk};

/// The question about one extracted archive.
pub(crate) struct PlaceAskWindow {
    ask: PlaceAsk,
    /// Per extension of `ask.exts`: the folder typed or picked, relative to the data folder.
    dirs: Vec<String>,
    remember: bool,
    /// A picked folder outside the data folder.
    error: Option<String>,
}

enum Choice {
    Stay,
    Install,
    Cancel,
}

impl App {
    pub(crate) fn place_asked(&mut self, ask: PlaceAsk) {
        let dirs = vec![String::new(); ask.exts.len()];
        self.place_ask = Some(Box::new(PlaceAskWindow { ask, dirs, remember: true, error: None }));
    }

    pub(super) fn place_ask_window(&mut self) {
        let Some(window) = &mut self.place_ask else { return };
        let mut open = true;
        let game = self.session.as_ref().map(|s| s.instance.game.name.clone()).unwrap_or_default();
        let choice = egui_glass::GlassWindow::new("place_ask", t(k::install::WHERE_TITLE))
            .size(560.0, 0.0)
            .show(&self.ctx, &mut open, |ui| window.ui(ui, &game))
            .unwrap_or(Choice::Stay);
        match (choice, open) {
            (Choice::Install, _) => {
                let Some(mut window) = self.place_ask.take() else { return };
                let game_id = self.session.as_ref().map(|s| s.instance.game.id.clone()).unwrap_or_default();
                for (ext, dir) in window.ask.exts.iter().zip(&window.dirs) {
                    let rule = PlaceRule { ext: ext.clone(), dir: dir.trim().trim_matches('/').to_owned() };
                    if window.remember
                        && let Err(e) = layout::remember(&self.home, &game_id, rule.clone())
                    {
                        self.error(e.to_string());
                    }
                    window.ask.layout.rules.insert(0, rule);
                }
                self.info(format!("Installing {}…", window.ask.guess.name));
                self.jobs.place_asked(window.ask);
            }
            (Choice::Cancel, _) | (Choice::Stay, false) => {
                // The extracted copy can be large: deleted off the UI thread.
                if let Some(window) = self.place_ask.take() {
                    std::thread::spawn(move || drop(window));
                }
            }
            (Choice::Stay, true) => {}
        }
    }
}

impl PlaceAskWindow {
    fn ui(&mut self, ui: &mut Ui, game: &str) -> Choice {
        let p = Palette::get(ui.ctx());
        let name = &self.ask.guess.name;
        ui.label(tf(k::install::WHERE_MESSAGE, &[("mod", name), ("game", game)]));
        ui.label(RichText::new(t(k::install::WHERE_HINT)).small().color(p.text2));
        ui.add_space(6.0);
        let data_dir = self.ask.layout.data_dir.clone();
        egui::Grid::new("place_ask_grid").num_columns(3).spacing([8.0, 6.0]).show(ui, |ui| {
            for (ext, dir) in self.ask.exts.iter().zip(&mut self.dirs) {
                ui.label(RichText::new(format!(".{ext}")).monospace());
                ui.add(egui::TextEdit::singleline(dir).desired_width(330.0).hint_text(t(k::install::WHERE_TOP)));
                if ui.add(Button::new(t(k::install::BROWSE)).small()).clicked()
                    && let Some(picked) = rfd::FileDialog::new().set_directory(&data_dir).pick_folder()
                {
                    match picked.strip_prefix(&data_dir) {
                        Ok(rel) => {
                            *dir = rel.to_string_lossy().replace('\\', "/");
                            self.error = None;
                        }
                        Err(_) => {
                            self.error =
                                Some(tf(k::install::WHERE_OUTSIDE, &[("dir", &data_dir.display().to_string())]));
                        }
                    }
                }
                ui.end_row();
            }
        });
        if let Some(error) = &self.error {
            ui.label(RichText::new(error).color(p.danger));
        }
        egui_glass::widgets::checkbox(ui, &mut self.remember, t(k::install::WHERE_REMEMBER));
        ui.add_space(8.0);
        let mut choice = Choice::Stay;
        ui.horizontal(|ui| {
            if ui.add(Button::new(t(k::common::INSTALL)).primary()).clicked() {
                choice = Choice::Install;
            }
            if ui.add(Button::new(t(k::common::CANCEL))).clicked() {
                choice = Choice::Cancel;
            }
        });
        choice
    }
}
