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
    /// Choose an MO2 instance folder to import.
    Mo2,
    /// Import the MO2 instance in this folder.
    Mo2Dir(PathBuf),
    /// Use the MO2 instance in this folder as it is (named `.1`), skipping the steps; an
    /// instance of that name already here is just opened.
    Mo2Open(PathBuf, String),
    Paths,
    Back,
    Create,
}

impl NewGame {
    pub(crate) fn start() -> Self {
        Self { step: Step::Pick(Pick::load()), error: None }
    }

    /// Show the MO2 instances in the first step.
    pub(crate) fn show_mo2(&mut self) {
        if let Step::Pick(pick) = &mut self.step {
            pick.source = 1;
        }
    }
}

/// Ask for an MO2 instance folder and build the next step for it.
fn mo2_step(games: &GameRegistry) -> Result<Option<Step>, String> {
    let Some(dir) = rfd::FileDialog::new().set_title("MO2 instance (folder with ModOrganizer.ini)").pick_folder()
    else {
        return Ok(None);
    };
    mo2_dir_step(games, dir).map(Some)
}

/// The step for importing the MO2 instance in `dir`: the paths step for a known game; for a
/// game known only to the user's MO2 plugins, the configure step with a guessed definition,
/// so the directory to virtualize can be checked first.
fn mo2_dir_step(games: &GameRegistry, dir: PathBuf) -> Result<Step, String> {
    let (game_name, mut config) = mo2::read_raw(&dir).map_err(|e| e.to_string())?;
    let (def, known) = match games.by_mo2_name(&game_name) {
        Some(def) => (def.clone(), true),
        None => (GameDef::guess(&game_name, None, &config.game_dir), false),
    };
    config.game.clone_from(&def.id);
    let game_dir = config.game_dir.clone();
    let configure = Box::new(Configure::new(def, game_dir, known, Some(Mo2Source { dir, config })));
    Ok(if known { Step::Paths(Box::new(Paths::new(configure))) } else { Step::Configure(configure) })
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
                    Step::Pick(pick) => pick.ui(ui, &self.games, &self.instances),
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
            Next::Mo2Dir(dir) => match mo2_dir_step(&self.games, dir) {
                Ok(step) => (wizard.step, wizard.error) = (step, None),
                Err(e) => wizard.error = Some(e),
            },
            Next::Mo2Open(dir, name) => match self.open_mo2(&dir, &name) {
                Ok(name) => {
                    self.actions.push(Action::OpenInstance(name));
                    return; // closes the wizard
                }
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

    /// Quick import: every MO2 setting kept (mods, downloads and overwrite read in place, no
    /// copy), profiles copied; an unknown game gets its guessed definition.
    fn open_mo2(&mut self, dir: &std::path::Path, name: &str) -> Result<String, String> {
        if self.instances.iter().any(|i| i == name) {
            return Ok(name.to_owned());
        }
        let (game_name, mut config) = mo2::read_raw(dir).map_err(|e| e.to_string())?;
        let id = match self.games.by_mo2_name(&game_name) {
            Some(def) => def.id.clone(),
            None => {
                let def = GameDef::guess(&game_name, None, &config.game_dir);
                let id = def.id.clone();
                self.games.save_user_game(&self.home, def).map_err(|e| e.to_string())?;
                id
            }
        };
        config.game = id;
        let instance = mo2::import_config(&self.home, &self.games, name, config).map_err(|e| e.to_string())?;
        self.instances = self.home.instance_names().unwrap_or_default();
        Ok(instance.name().to_owned())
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
