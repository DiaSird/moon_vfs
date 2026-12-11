//! The menu bar, laid out like MO2's (File, View, Tools, Run, Help), so MO2 users find every
//! command where they expect it. Each entry only pushes an [`Action`].

use egui::Ui;
use moon_grid::GridMode;

use crate::{
    app::{Action, App},
    ui::new_game::NewGame,
};

impl App {
    pub(super) fn menu_bar(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| self.file_menu(ui));
            ui.menu_button("View", |ui| self.view_menu(ui));
            ui.menu_button("Tools", |ui| self.tools_menu(ui));
            if self.session.is_some() {
                ui.menu_button("Run", |ui| self.run_menu(ui));
            }
            ui.menu_button("Help", |ui| {
                if ui.add(egui_glass::MenuItem::new("Project page")).clicked() {
                    let _ = open::that_detached(env!("CARGO_PKG_REPOSITORY"));
                    ui.close();
                }
                ui.label(crate::APP_TITLE);
            });
        });
    }

    fn file_menu(&mut self, ui: &mut Ui) {
        let mut push = |ui: &mut Ui, label: &str, action: Action| {
            if ui.add(egui_glass::MenuItem::new(label)).clicked() {
                self.actions.push(action);
                ui.close();
            }
        };
        if self.session.is_some() {
            push(ui, "Change instance…", Action::CloseInstance);
        }
        push(ui, "Import MO2 instance…", Action::ImportMo2);
        if self.session.is_some() {
            push(ui, "Export to MO2…", Action::ExportMo2);
        }
        push(ui, "Import MO2 game plugins…", Action::ImportMo2Games);
        ui.separator();
        if ui.add(egui_glass::MenuItem::new("Exit")).clicked() {
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn view_menu(&mut self, ui: &mut Ui) {
        let view = &mut self.settings.view;
        ui.radio_value(&mut view.mode, GridMode::Relative, "Relative order (MO2)");
        ui.radio_value(&mut view.mode, GridMode::Absolute, "Absolute priorities");
        ui.separator();
        if ui.add(egui_glass::MenuItem::new("Reset sort and filter")).clicked() {
            view.reset_order();
            ui.close();
        }
    }

    fn tools_menu(&mut self, ui: &mut Ui) {
        if self.session.is_some() && ui.add(egui_glass::MenuItem::new("Refresh mods")).clicked() {
            self.actions.push(Action::Rescan);
            ui.close();
        }
        if self.session.is_some() {
            use crate::ui::dialogs::{Dialog, Then};
            for (label, title, then) in [
                ("Create empty mod…", "New mod", Then::NewMod(None)),
                ("Create separator…", "New separator", Then::NewSeparator(None)),
            ] {
                if ui.add(egui_glass::MenuItem::new(label)).clicked() {
                    self.dialog = Some(Dialog::Prompt { title, text: String::new(), then });
                    ui.close();
                }
            }
            if ui.add(egui_glass::MenuItem::new("Profiles…")).clicked() {
                self.dialog = Some(Dialog::Profiles { selected: None });
                ui.close();
            }
            let hover = "Read the modlist.txt files of the profiles folder again (order, separators, \
                         checks); profiles of the same name are replaced";
            if ui.add(egui_glass::MenuItem::new("Import MO2 profiles")).on_hover_text(hover).clicked() {
                self.actions.push(Action::ImportMo2Profiles);
                ui.close();
            }
            ui.separator();
            if ui.add(egui_glass::MenuItem::new("Paths…")).clicked() {
                self.actions.push(Action::OpenSettings(crate::ui::settings_window::tab::PATHS));
                ui.close();
            }
            if ui.add(egui_glass::MenuItem::new("Executables…")).clicked() {
                self.actions.push(Action::EditExecutables(self.run_index));
                ui.close();
            }
            ui.separator();
        }
        if ui.add(egui_glass::MenuItem::new("Add game…")).clicked() {
            self.new_game = Some(NewGame::start());
            ui.close();
        }
        if ui.add(egui_glass::MenuItem::new("Detect Steam games")).clicked() {
            self.actions.push(Action::DetectSteam);
            ui.close();
        }
        ui.separator();
        if ui.add(egui_glass::MenuItem::new("Settings…")).clicked() {
            self.actions.push(Action::OpenSettings(crate::ui::settings_window::tab::GENERAL));
            ui.close();
        }
    }

    fn run_menu(&mut self, ui: &mut Ui) {
        let Some(session) = &self.session else { return };
        for (i, exe) in session.instance.config.executables.iter().enumerate().filter(|(_, e)| !e.hidden) {
            if ui.add_enabled(!self.jobs.is_busy(), egui_glass::MenuItem::new(&exe.title)).clicked() {
                self.actions.push(Action::Run(i));
                ui.close();
            }
        }
        ui.separator();
        if ui.add(egui_glass::MenuItem::new("Edit executables…")).clicked() {
            self.actions.push(Action::EditExecutables(self.run_index));
            ui.close();
        }
    }
}
