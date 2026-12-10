//! The screen without an open instance: pick one, or create one in the ways a user may start
//! (a Steam game, an MO2 instance, any game folder).

use egui::{RichText, Ui};
use egui_glass::{Button, Palette, widgets};

use crate::{
    app::{Action, App},
    ui::new_game::NewGame,
};

impl App {
    pub(super) fn welcome(&mut self, ui: &mut Ui, p: &Palette) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.12);
            ui.label(RichText::new("moon_vfs").size(28.0).strong());
            ui.label(RichText::new("Pick an instance, or add a game.").color(p.text2));
            ui.add_space(18.0);

            ui.set_max_width(420.0);
            widgets::card(ui, |ui| {
                widgets::section_label(ui, "INSTANCES");
                if self.instances.is_empty() {
                    ui.label(RichText::new("None yet.").color(p.text3));
                }
                for name in &self.instances {
                    if widgets::nav_item(ui, false, name, "", None).clicked() {
                        self.actions.push(Action::OpenInstance(name.clone()));
                    }
                }
            });
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add(Button::new("Add game…").primary()).clicked() {
                    self.new_game = Some(NewGame::start());
                }
                if ui.add(Button::new("Detect Steam games")).clicked() {
                    self.actions.push(Action::DetectSteam);
                }
                if ui.add(Button::new("Import MO2…")).clicked() {
                    self.actions.push(Action::ImportMo2);
                }
                if ui.add(Button::new("Import MO2 game plugins…")).clicked() {
                    self.actions.push(Action::ImportMo2Games);
                }
            });
        });
    }
}
