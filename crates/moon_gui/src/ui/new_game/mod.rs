//! "Add a game": the GUI replacement for MO2's per-game Python plugins.
//!
//! 1. **Pick** a Steam app (every installed one, not only known games) or any folder.
//! 2. **Configure**: the directory to virtualize (browsed as a folder tree), the programs to
//!    start, the instance name and where its data lives (any drive).
//!
//! Finishing saves the game as `<home>/games/<id>.toml` (unless it is a built-in game used
//! unchanged) and creates the instance, so the next instance of that game needs no setup.

mod configure;
mod pick;

use std::path::PathBuf;

use egui_glass::Palette;
use moon_core::{GameDef, Instance, InstanceConfig, instance::Executable};

use self::{configure::Configure, pick::Pick};
use crate::app::{Action, App};

#[derive(Debug)]
pub(crate) struct NewGame {
    step: Step,
    error: Option<String>,
}

#[derive(Debug)]
enum Step {
    Pick(Pick),
    Configure(Box<Configure>),
}

/// What a step asks for after this frame.
pub(super) enum Next {
    Stay,
    /// Go on with a game at this directory: (definition, is it a known game unchanged).
    Configure(GameDef, PathBuf, bool),
    Back,
    Create,
}

impl NewGame {
    pub(crate) fn start() -> Self {
        Self { step: Step::Pick(Pick::load()), error: None }
    }
}

impl App {
    pub(super) fn new_game_window(&mut self) {
        let Some(mut wizard) = self.new_game.take() else { return };
        let p = Palette::get(&self.ctx);
        let mut open = true;
        let mut next = Next::Stay;
        egui::Window::new("Add a game")
            .collapsible(false)
            .resizable(true)
            .default_size([560.0, 480.0])
            .open(&mut open)
            .show(&self.ctx, |ui| {
                if let Some(error) = &wizard.error {
                    ui.colored_label(p.danger, error);
                }
                next = match &mut wizard.step {
                    Step::Pick(pick) => pick.ui(ui, &self.games),
                    Step::Configure(config) => config.ui(ui),
                };
            });
        match next {
            Next::Stay => {}
            Next::Configure(def, dir, known) => {
                wizard.step = Step::Configure(Box::new(Configure::new(def, dir, known)));
                wizard.error = None;
            }
            Next::Back => wizard.step = Step::Pick(Pick::load()),
            Next::Create => {
                if let Step::Configure(config) = &wizard.step {
                    match self.create_instance(config) {
                        Ok(name) => {
                            self.actions.push(Action::OpenInstance(name));
                            return; // closes the wizard
                        }
                        Err(e) => wizard.error = Some(e),
                    }
                }
            }
        }
        if open {
            self.new_game = Some(wizard);
        }
    }

    fn create_instance(&mut self, c: &Configure) -> Result<String, String> {
        let def = c.definition();
        // A built-in game used as is needs no file; anything else is saved for next time.
        if !c.is_unchanged_known() {
            self.games.save_user_game(&self.home.games_dir(), def.clone()).map_err(|e| e.to_string())?;
        }
        let mut config = InstanceConfig::new(&def.id, c.game_dir());
        if !c.base_dir.trim().is_empty() {
            config.base_dir = Some(PathBuf::from(c.base_dir.trim()));
        }
        config.executables = def
            .executables
            .iter()
            .map(|e| Executable {
                title: e.title.clone(),
                binary: format!("{}/{}", moon_core::instance::config::GAME_DIR, e.binary),
                ..Executable::default()
            })
            .collect();
        let instance =
            Instance::create(&self.home, &self.games, c.instance_name.trim(), config).map_err(|e| e.to_string())?;
        self.instances = self.home.instance_names().unwrap_or_default();
        Ok(instance.name().to_owned())
    }
}
