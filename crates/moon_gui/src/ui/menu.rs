//! The menu bar, laid out like MO2's (File, View, Tools, Run, Help), so MO2 users find every
//! command where they expect it. Each entry only pushes an [`Action`].

use egui::Ui;
use moon_grid::GridMode;
use moon_i18n::t;

use crate::{
    app::{Action, App},
    ui::new_game::NewGame,
};

impl App {
    pub(super) fn menu_bar(&mut self, ui: &mut Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(t("menu.file.title"), |ui| self.file_menu(ui));
            ui.menu_button(t("menu.view.title"), |ui| self.view_menu(ui));
            ui.menu_button(t("menu.tools.title"), |ui| self.tools_menu(ui));
            if self.session.is_some() {
                ui.menu_button(t("menu.run.title"), |ui| self.run_menu(ui));
            }
            ui.menu_button(t("menu.help.title"), |ui| {
                if ui.add(egui_glass::MenuItem::new(t("menu.help.project_page"))).clicked() {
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
            push(ui, t("menu.file.change_instance"), Action::CloseInstance);
        }
        push(ui, t("menu.file.import_mo2"), Action::ImportMo2);
        if self.session.is_some() {
            push(ui, t("menu.file.export_mo2"), Action::ExportMo2);
        }
        push(ui, t("menu.file.import_mo2_games"), Action::ImportMo2Games);
        ui.separator();
        if ui.add(egui_glass::MenuItem::new(t("menu.file.exit"))).clicked() {
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn view_menu(&mut self, ui: &mut Ui) {
        let view = &mut self.settings.view;
        ui.radio_value(&mut view.mode, GridMode::Relative, t("menu.view.relative"));
        ui.radio_value(&mut view.mode, GridMode::Absolute, t("menu.view.absolute"));
        ui.separator();
        if ui.add(egui_glass::MenuItem::new(t("menu.view.reset"))).clicked() {
            view.reset_order();
            ui.close();
        }
    }

    fn tools_menu(&mut self, ui: &mut Ui) {
        if self.session.is_some() && ui.add(egui_glass::MenuItem::new(t("menu.tools.refresh"))).clicked() {
            self.actions.push(Action::Rescan);
            ui.close();
        }
        if self.session.is_some() {
            use crate::ui::dialogs::{Dialog, Then};
            for (label, title, then) in [
                (t("menu.tools.new_mod"), t("dialog.new_mod"), Then::NewMod(None)),
                (t("menu.tools.new_separator"), t("dialog.new_separator"), Then::NewSeparator(None)),
            ] {
                if ui.add(egui_glass::MenuItem::new(label)).clicked() {
                    self.dialog = Some(Dialog::Prompt { title, text: String::new(), then });
                    ui.close();
                }
            }
            if ui.add(egui_glass::MenuItem::new(t("menu.tools.profiles"))).clicked() {
                self.dialog = Some(Dialog::Profiles { selected: None, options: None });
                ui.close();
            }
            let item = egui_glass::MenuItem::new(t("menu.tools.import_profiles"));
            if ui.add(item).on_hover_text(t("menu.tools.import_profiles_hint")).clicked() {
                self.actions.push(Action::ImportMo2Profiles);
                ui.close();
            }
            ui.separator();
            if ui.add(egui_glass::MenuItem::new(t("menu.tools.paths"))).clicked() {
                self.actions.push(Action::OpenSettings(crate::ui::settings_window::tab::PATHS));
                ui.close();
            }
            if ui.add(egui_glass::MenuItem::new(t("menu.tools.executables"))).clicked() {
                self.actions.push(Action::EditExecutables(self.run_index));
                ui.close();
            }
            ui.separator();
        }
        if ui.add(egui_glass::MenuItem::new(t("menu.tools.add_game"))).clicked() {
            self.new_game = Some(NewGame::start());
            ui.close();
        }
        if ui.add(egui_glass::MenuItem::new(t("menu.tools.detect_steam"))).clicked() {
            self.actions.push(Action::DetectSteam);
            ui.close();
        }
        ui.separator();
        if ui.add(egui_glass::MenuItem::new(t("menu.tools.settings"))).clicked() {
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
        if ui.add(egui_glass::MenuItem::new(t("menu.run.edit_executables"))).clicked() {
            self.actions.push(Action::EditExecutables(self.run_index));
            ui.close();
        }
    }
}
