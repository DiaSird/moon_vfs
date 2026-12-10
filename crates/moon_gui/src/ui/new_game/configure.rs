//! Step 2: what to virtualize and what to run.

use std::path::{Path, PathBuf};

use egui::{RichText, ScrollArea, Ui};
use egui_glass::{Button, Palette, Switch, widgets};
use moon_core::{
    GameDef,
    game::{ExecutableDef, author},
};

use super::Next;

#[derive(Debug)]
pub(super) struct Configure {
    original: GameDef,
    known: bool,
    game_dir: PathBuf,
    name: String,
    /// The data directory being browsed, as components below the game directory.
    data: Vec<String>,
    /// Subdirectories of `data`, read when `data` changes (not every frame).
    subdirs: Vec<String>,
    /// Programs found in the game directory and whether to add them.
    programs: Vec<(String, bool)>,
    pub(super) instance_name: String,
    /// Where mods and profiles go; empty = inside the portable home.
    pub(super) base_dir: String,
}

impl Configure {
    pub(super) fn new(def: GameDef, game_dir: PathBuf, known: bool) -> Self {
        let data: Vec<String> = def.data_dir.split('/').filter(|c| !c.is_empty()).map(str::to_owned).collect();
        let listed: Vec<&str> = def.executables.iter().map(|e| e.binary.as_str()).collect();
        let mut programs: Vec<(String, bool)> =
            author::find_programs(&game_dir).into_iter().map(|p| (p.clone(), listed.contains(&p.as_str()))).collect();
        // Keep the definition's programs even when the search did not reach them.
        for exe in &def.executables {
            if !programs.iter().any(|(p, _)| *p == exe.binary) {
                programs.push((exe.binary.clone(), true));
            }
        }
        let mut this = Self {
            name: def.name.clone(),
            instance_name: def.name.clone(),
            original: def,
            known,
            game_dir,
            data,
            subdirs: Vec::new(),
            programs,
            base_dir: String::new(),
        };
        this.reload_subdirs();
        this
    }

    fn reload_subdirs(&mut self) {
        let dir = self.data.iter().fold(self.game_dir.clone(), |d, c| d.join(c));
        self.subdirs = author::subdirs(&dir);
    }

    pub(super) fn game_dir(&self) -> &Path {
        &self.game_dir
    }

    /// The definition as edited.
    pub(super) fn definition(&self) -> GameDef {
        let executables = self
            .programs
            .iter()
            .filter(|(_, on)| *on)
            .map(|(binary, _)| {
                let title = self.original.executables.iter().find(|e| e.binary == *binary).map_or_else(
                    || binary.rsplit('/').next().unwrap_or(binary).trim_end_matches(".exe").to_owned(),
                    |e| e.title.clone(),
                );
                ExecutableDef { title, binary: binary.clone() }
            })
            .collect();
        GameDef { name: self.name.clone(), data_dir: self.data.join("/"), executables, ..self.original.clone() }
    }

    pub(super) fn is_unchanged_known(&self) -> bool {
        self.known && self.definition() == self.original
    }

    pub(super) fn ui(&mut self, ui: &mut Ui) -> Next {
        let p = Palette::get(ui.ctx());
        let mut next = Next::Stay;
        ui.label(RichText::new(self.game_dir.display().to_string()).size(11.5).color(p.text3));
        ui.horizontal(|ui| {
            ui.label("Game name");
            ui.text_edit_singleline(&mut self.name);
        });

        widgets::section_label(ui, "DIRECTORY TO VIRTUALIZE");
        ui.horizontal_wrapped(|ui| {
            let mut cut = None;
            if ui.add(Button::new("game root").small().selected(self.data.is_empty())).clicked() {
                cut = Some(0);
            }
            for (i, part) in self.data.iter().enumerate() {
                ui.label(RichText::new("›").color(p.text3));
                if ui.add(Button::new(part.as_str()).small().selected(i + 1 == self.data.len())).clicked() {
                    cut = Some(i + 1);
                }
            }
            if let Some(len) = cut {
                self.data.truncate(len);
                self.reload_subdirs();
            }
        });
        let mut enter = None;
        ScrollArea::vertical().id_salt("subdirs").max_height(140.0).show(ui, |ui| {
            for dir in &self.subdirs {
                if widgets::nav_item(ui, false, &format!("📁 {dir}"), "", None).clicked() {
                    enter = Some(dir.clone());
                }
            }
        });
        if let Some(dir) = enter {
            self.data.push(dir);
            self.reload_subdirs();
        }

        widgets::section_label(ui, "PROGRAMS TO START");
        ScrollArea::vertical().id_salt("programs").max_height(120.0).show(ui, |ui| {
            for (program, on) in &mut self.programs {
                ui.add(Switch::new(on, program.as_str()));
            }
        });

        widgets::section_label(ui, "INSTANCE");
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut self.instance_name);
        });
        ui.horizontal(|ui| {
            ui.label("Data folder");
            ui.add(egui::TextEdit::singleline(&mut self.base_dir).hint_text("inside .moon_vfs (portable)"));
            if ui.add(Button::new("Browse…").small()).clicked()
                && let Some(dir) =
                    rfd::FileDialog::new().set_title("Mods, profiles and downloads go here").pick_folder()
            {
                self.base_dir = dir.display().to_string();
            }
        });

        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if ui.add(Button::new("‹ Back").ghost()).clicked() {
                next = Next::Back;
            }
            let ready = !self.instance_name.trim().is_empty() && !self.name.trim().is_empty();
            if ui.add_enabled(ready, Button::new("Create instance").primary()).clicked() {
                next = Next::Create;
            }
        });
        next
    }
}
