//! "Add a game": the GUI replacement for MO2's per-game Python plugins.
//!
//! 1. **Pick** a Steam app (every installed one, not only known games), any folder, or an
//!    existing MO2 instance.
//! 2. **Configure**: the directory to virtualize (browsed as a folder tree) and the programs
//!    to start.
//! 3. **Paths**: the instance name and where its data lives (any drive), as MO2 asks when an
//!    instance is created; or an MO2 instance's paths, used in place.
//!
//! Finishing stores the game in the home (unless it is a built-in game used unchanged) and
//! creates the instance, so the next instance of that game needs no setup.

mod configure;
mod paths;
mod pick;

use std::path::PathBuf;

use egui_glass::Palette;
use moon_core::{GameDef, GameRegistry, Instance, mo2};

use self::{
    configure::{Configure, Mo2Source},
    paths::Paths,
    pick::Pick,
};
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
    Paths(Box<Paths>),
    /// Only while moving between steps.
    Moving,
}

/// What a step asks for after this frame.
pub(super) enum Next {
    Stay,
    /// Go on with a game at this directory: (definition, is it a known game unchanged).
    Configure(Box<GameDef>, PathBuf, bool),
    /// Choose an MO2 instance to import.
    Mo2,
    Paths,
    Back,
    Create,
}

impl NewGame {
    pub(crate) fn start() -> Self {
        Self { step: Step::Pick(Pick::load()), error: None }
    }

    /// Start at the paths step with an MO2 instance chosen by the user; `None` when the
    /// folder dialog was cancelled.
    ///
    /// # Errors
    /// The INI cannot be read or names a game that is not known.
    pub(crate) fn from_mo2(games: &GameRegistry) -> Result<Option<Self>, String> {
        Ok(mo2_step(games)?.map(|step| Self { step, error: None }))
    }
}

/// Ask for an MO2 instance folder and build the paths step for it.
fn mo2_step(games: &GameRegistry) -> Result<Option<Step>, String> {
    let Some(dir) = rfd::FileDialog::new().set_title("MO2 instance (folder with ModOrganizer.ini)").pick_folder()
    else {
        return Ok(None);
    };
    let config = mo2::read_config(games, &dir).map_err(|e| e.to_string())?;
    let def = games.get(&config.game).cloned().ok_or_else(|| format!("unknown game `{}`", config.game))?;
    let game_dir = config.game_dir.clone();
    let configure = Configure::new(def, game_dir, true, Some(Mo2Source { dir, config }));
    Ok(Some(Step::Paths(Box::new(Paths::new(Box::new(configure))))))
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
                    Step::Paths(paths) => paths.ui(ui, &self.home, &self.games),
                    Step::Moving => Next::Stay,
                };
            });
        match next {
            Next::Stay => {}
            Next::Configure(def, dir, known) => {
                wizard.step = Step::Configure(Box::new(Configure::new(*def, dir, known, None)));
                wizard.error = None;
            }
            Next::Mo2 => match mo2_step(&self.games) {
                Ok(Some(step)) => (wizard.step, wizard.error) = (step, None),
                Ok(None) => {}
                Err(e) => wizard.error = Some(e),
            },
            Next::Paths => {
                if let Step::Configure(c) = std::mem::replace(&mut wizard.step, Step::Moving) {
                    wizard.step = Step::Paths(Box::new(Paths::new(c)));
                }
            }
            Next::Back => {
                wizard.step = match std::mem::replace(&mut wizard.step, Step::Moving) {
                    Step::Paths(paths) => Step::Configure(paths.configure),
                    _ => Step::Pick(Pick::load()),
                };
                wizard.error = None;
            }
            Next::Create => {
                if let Step::Paths(paths) = &wizard.step {
                    match self.create_instance(paths) {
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

    fn create_instance(&mut self, paths: &Paths) -> Result<String, String> {
        let c = &paths.configure;
        let def = c.definition();
        // A built-in game used as is needs no file; anything else is saved for next time.
        if !c.is_unchanged_known() {
            self.games.save_user_game(&self.home, def.clone()).map_err(|e| e.to_string())?;
        }
        let config = paths.config(&def.id, &def.executables);
        let name = paths.instance_name.trim();
        let instance = match c.mo2 {
            Some(_) => mo2::import_config(&self.home, &self.games, name, config),
            None => Instance::create(&self.home, &self.games, name, config),
        }
        .map_err(|e| e.to_string())?;
        self.instances = self.home.instance_names().unwrap_or_default();
        Ok(instance.name().to_owned())
    }
}
