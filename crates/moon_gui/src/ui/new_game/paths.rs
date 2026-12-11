//! Step 3: the instance's name and where its data lives (MO2's Paths), or the paths of an
//! existing MO2 instance to use in place.
//!
//! Nothing is created on disk by this step: mods and downloads usually live on another
//! drive, so the directories appear only when something is first written to them.

use std::path::PathBuf;

use egui::{RichText, Ui};
use egui_glass::{Button, Palette, widgets};
use moon_core::{AppHome, GameRegistry, InstanceConfig, game::ExecutableDef, instance::Executable, mo2};
use moon_i18n::t;

use super::configure::{Configure, Mo2Source};
use crate::ui::paths_form::PathsForm;

#[derive(Debug)]
pub(super) struct Paths {
    pub(super) configure: Box<Configure>,
    pub(super) instance_name: String,
    form: PathsForm,
    error: Option<String>,
}

impl Paths {
    pub(super) fn new(configure: Box<Configure>) -> Self {
        let (instance_name, config) = match &configure.mo2 {
            Some(m) => (dir_name(&m.dir), m.config.clone()),
            None => (configure.definition().name, InstanceConfig::new("", configure.game_dir())),
        };
        Self { form: PathsForm::new(&config), configure, instance_name, error: None }
    }

    /// The configuration to create the instance with.
    pub(super) fn config(&self, game_id: &str, executables: &[ExecutableDef]) -> InstanceConfig {
        let mut config = match &self.configure.mo2 {
            Some(m) => m.config.clone(),
            None => InstanceConfig::new(game_id, self.configure.game_dir()),
        };
        self.form.apply(&mut config);
        // MO2's own executables list wins; otherwise the programs chosen in step 2.
        if config.executables.is_empty() {
            config.executables = executables
                .iter()
                .map(|e| Executable {
                    title: e.title.clone(),
                    binary: format!("{}/{}", moon_core::instance::config::GAME_DIR, e.binary),
                    ..Executable::default()
                })
                .collect();
        }
        config
    }

    /// Take the paths (and profiles) of an MO2 instance of the same game.
    fn use_mo2(&mut self, games: &GameRegistry, dir: PathBuf) {
        let game = self.configure.definition().id;
        match mo2::read_config(games, &dir) {
            Ok(config) if config.game != game => {
                self.error = Some(format!("{} is an MO2 instance of another game ({})", dir.display(), config.game));
            }
            Ok(config) => {
                self.form = PathsForm::new(&config);
                self.instance_name = dir_name(&dir);
                self.configure.mo2 = Some(Mo2Source { dir, config });
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    /// Whether "Create instance" may be pressed.
    pub(super) fn ready(&self) -> bool {
        !self.instance_name.trim().is_empty() && !self.form.game_dir.trim().is_empty()
    }

    pub(super) fn ui(&mut self, ui: &mut Ui, home: &AppHome, games: &GameRegistry) {
        let p = Palette::get(ui.ctx());

        widgets::section_label(ui, t("ui.source"));
        ui.horizontal(|ui| {
            let mo2 = self.configure.mo2.is_some();
            if ui.add(Button::new(t("ui.new_paths")).small().selected(!mo2)).clicked() && mo2 {
                self.configure.mo2 = None;
                self.form = PathsForm::new(&InstanceConfig::new("", self.configure.game_dir()));
            }
            if ui.add(Button::new(t("ui.existing_mo2_instance")).small().selected(mo2)).clicked()
                && let Some(dir) = rfd::FileDialog::new().set_title("MO2 instance or its data folder").pick_folder()
            {
                // The data folder of a global instance has no INI: find the instance using it.
                match mo2::instances::find(&dir) {
                    Some(found) => self.use_mo2(games, found.dir),
                    None => self.error = Some(format!("No MO2 instance uses {}", dir.display())),
                }
            }
        });
        let note = match &self.configure.mo2 {
            Some(m) => format!(
                "Uses {} in place: mods stay where they are, profiles and load orders are copied.",
                m.dir.display()
            ),
            None => "Choose where mods, downloads and profiles go. Empty base directory = portable.".to_owned(),
        };
        ui.label(RichText::new(note).small().color(p.text3));
        if let Some(error) = &self.error {
            ui.colored_label(p.danger, error);
        }

        widgets::section_label(ui, t("ui.instance"));
        ui.horizontal(|ui| {
            ui.label(t("ui.name"));
            ui.add(egui::TextEdit::singleline(&mut self.instance_name));
        });

        widgets::section_label(ui, t("ui.paths"));
        let name = self.instance_name.trim();
        self.form.ui(ui, &home.instance_dir(if name.is_empty() { "_" } else { name }));
    }
}

fn dir_name(dir: &std::path::Path) -> String {
    dir.file_name().map_or_else(|| "MO2".to_owned(), |n| n.to_string_lossy().into_owned())
}
