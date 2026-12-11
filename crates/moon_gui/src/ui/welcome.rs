//! The screen without an open instance: pick one, or create one in the ways a user may start
//! (a Steam game, an MO2 instance, any game folder). MO2 users find their instances here
//! directly: moving from MO2 is the first thing most of them do.

use egui::{Id, RichText, Ui};
use egui_glass::{Button, Palette, widgets};
use moon_core::mo2::instances::FoundInstance;

use crate::{
    app::{Action, App},
    ui::new_game::{NewGame, Next, pick_mo2_folder},
};

const COLUMN: f32 = 560.0;
/// The MO2 list's height before it scrolls: about six instances.
const MO2_LIST: f32 = 240.0;

impl App {
    pub(super) fn welcome(&mut self, ui: &mut Ui, p: &Palette) {
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.welcome_column(ui, p));
    }

    /// A centered column of [`COLUMN`] width.
    fn welcome_column(&mut self, ui: &mut Ui, p: &Palette) {
        let margin = ((ui.available_width() - COLUMN) / 2.0).max(0.0);
        ui.add_space(ui.available_height() * 0.06);
        ui.horizontal_top(|ui| {
            ui.add_space(margin);
            ui.vertical(|ui| {
                ui.set_width(COLUMN.min(ui.available_width()));
                title(ui);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Pick an instance, or add a game.").color(p.text2));
                });
                ui.add_space(18.0);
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
                ui.add_space(10.0);
                self.mo2_card(ui, p);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ui.add(Button::new("Add game…").primary()).clicked() {
                        self.new_game = Some(NewGame::start());
                    }
                    if ui.add(Button::new("Detect Steam games")).clicked() {
                        self.actions.push(Action::DetectSteam);
                    }
                    if ui.add(Button::new("Import MO2 game plugins…")).clicked() {
                        self.actions.push(Action::ImportMo2Games);
                    }
                });
            });
        });
    }

    /// MO2's instances not imported yet, each opened as it is in one click, and the whole
    /// setup at once.
    fn mo2_card(&mut self, ui: &mut Ui, p: &Palette) {
        // Read once and kept: listing reads every instance's ini.
        let found: Vec<FoundInstance> = ui.data_mut(|d| {
            d.get_temp_mut_or_insert_with(Id::unique("welcome_mo2"), moon_core::mo2::instances::global_instances)
                .clone()
        });
        let missing: Vec<&FoundInstance> =
            found.iter().filter(|f| !self.instances.iter().any(|i| i.eq_ignore_ascii_case(&f.name))).collect();
        let mut next: Option<Next> = None;
        widgets::card(ui, |ui| {
            widgets::section_label(ui, "MOVE FROM MOD ORGANIZER 2");
            let note = "Mods, downloads and overwrite are used in place (nothing copied); profiles, \
                        backups and settings are imported.";
            ui.label(RichText::new(note).small().color(p.text3));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let all = Button::new(format!("Import all MO2 instances ({})", missing.len())).primary();
                if ui.add_enabled(!missing.is_empty(), all).clicked() {
                    next = Some(Next::Mo2All(missing.iter().map(|f| (*f).clone()).collect()));
                }
                let hover = "A portable MO2 instance, its data folder, or a folder of instances";
                if ui.add(Button::new("Other MO2 folder…")).on_hover_text(hover).clicked() {
                    next = pick_mo2_folder();
                }
            });
            ui.add_space(4.0);
            // A long list scrolls on its own, keeping the buttons below in view.
            egui::ScrollArea::vertical().id_salt("welcome_mo2").max_height(MO2_LIST).show(ui, |ui| {
                for f in &missing {
                    let sub = f.base.display().to_string();
                    if widgets::nav_item(ui, false, &f.name, &sub, None).clicked() {
                        next = Some(Next::Mo2Open(f.dir.clone(), f.name.clone()));
                    }
                }
            });
        });
        if let Some(next) = next
            && let Some(error) = self.run_mo2(next)
        {
            self.error(error);
        }
    }
}

/// The app icon beside the name, centered as one.
fn title(ui: &mut Ui) {
    const LOGO: f32 = 40.0;
    let name = egui::WidgetText::from(RichText::new("moon_vfs").size(28.0).strong()).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    ui.horizontal(|ui| {
        let gap = ui.spacing().item_spacing.x;
        ui.add_space(((ui.available_width() - LOGO - gap - name.size().x) / 2.0 - gap).max(0.0));
        let logo = egui::Image::new(egui::include_image!("../../../../assets/icon.svg"));
        ui.add(logo.fit_to_exact_size(egui::vec2(LOGO, LOGO)));
        ui.label(name);
    });
}
