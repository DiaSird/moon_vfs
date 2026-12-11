//! The menu bar, laid out like MO2's (File, View, Tools, Run, Help), so MO2 users find every
//! command where they expect it. Entries push an [`Action`] or open a window.

use egui::{Key, Ui};
use egui_glass::MenuItem;
use moon_grid::GridMode;
use moon_i18n::t;

use crate::{
    app::{Action, App, ModTool},
    ui::{
        dialogs::{Dialog, Then},
        new_game::NewGame,
    },
};

impl App {
    pub(super) fn menu_bar(&mut self, ui: &mut Ui) {
        // MO2's F5: refresh, from anywhere but a text field.
        if self.session.is_some() && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(Key::F5)) {
            self.actions.push(Action::Rescan);
        }
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button(t("menu.file.title"), |ui| self.file_menu(ui));
            ui.menu_button(t("menu.view.title"), |ui| self.view_menu(ui));
            ui.menu_button(t("menu.tools.title"), |ui| self.tools_menu(ui));
            if self.session.is_some() {
                ui.menu_button(t("menu.run.title"), |ui| self.run_menu(ui));
            }
            ui.menu_button(t("menu.help.title"), |ui| {
                if ui.add(MenuItem::new(t("menu.help.project_page"))).clicked() {
                    let _ = open::that_detached(env!("CARGO_PKG_REPOSITORY"));
                    ui.close();
                }
                ui.label(crate::APP_TITLE);
            });
        });
    }

    /// A menu entry that queues `action`.
    fn item(&mut self, ui: &mut Ui, label: &str, action: Action) {
        if ui.add(MenuItem::new(label)).clicked() {
            self.actions.push(action);
            ui.close();
        }
    }

    fn file_menu(&mut self, ui: &mut Ui) {
        if let Some(session) = &self.session {
            let nexus = session.instance.game.nexus_domain.clone();
            let downloads = session.instance.downloads_dir();
            self.item(ui, t("menu.file.change_instance"), Action::CloseInstance);
            if ui.add(MenuItem::new(t("menu.file.install_mod"))).clicked() {
                ui.close();
                let dialog = rfd::FileDialog::new().add_filter("Archives", &["zip", "7z", "rar"]);
                let dialog = if downloads.is_dir() { dialog.set_directory(downloads) } else { dialog };
                if let Some(file) = dialog.pick_file() {
                    self.actions.push(Action::ModTool(ModTool::Install(file)));
                }
            }
            if ui.add_enabled(!nexus.is_empty(), MenuItem::new(t("menu.file.visit_nexus"))).clicked() {
                let _ = open::that_detached(format!("https://www.nexusmods.com/{nexus}"));
                ui.close();
            }
            ui.separator();
        }
        self.item(ui, t("menu.file.import_mo2"), Action::ImportMo2);
        if self.session.is_some() {
            self.item(ui, t("menu.file.export_mo2"), Action::ExportMo2);
        }
        self.item(ui, t("menu.file.import_mo2_games"), Action::ImportMo2Games);
        ui.separator();
        if ui.add(MenuItem::new(t("menu.file.exit"))).clicked() {
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn view_menu(&mut self, ui: &mut Ui) {
        if self.session.is_some() {
            if ui.add(MenuItem::new(t("menu.view.refresh")).trailing("F5")).clicked() {
                self.actions.push(Action::Rescan);
                ui.close();
            }
            ui.separator();
        }
        let view = &mut self.settings.view;
        ui.radio_value(&mut view.mode, GridMode::Relative, t("menu.view.relative"));
        ui.radio_value(&mut view.mode, GridMode::Absolute, t("menu.view.absolute"));
        ui.separator();
        if ui.add(MenuItem::new(t("menu.view.reset"))).clicked() {
            view.reset_order();
            ui.close();
        }
    }

    fn tools_menu(&mut self, ui: &mut Ui) {
        if self.session.is_some() {
            if ui.add(MenuItem::new(t("menu.tools.profiles"))).clicked() {
                self.dialog = Some(Dialog::Profiles { selected: None, options: None });
                ui.close();
            }
            self.item(ui, t("menu.tools.executables"), Action::EditExecutables(self.run_index));
            ui.menu_button(t("menu.tools.tool_plugins"), |ui| self.tool_plugins_menu(ui));
            ui.separator();
            for (label, title, then) in [
                (t("menu.tools.new_mod"), t("dialog.new_mod"), Then::NewMod(None)),
                (t("menu.tools.new_separator"), t("dialog.new_separator"), Then::NewSeparator(None)),
            ] {
                if ui.add(MenuItem::new(label)).clicked() {
                    self.dialog = Some(Dialog::Prompt { title, text: String::new(), then });
                    ui.close();
                }
            }
            let item = MenuItem::new(t("menu.tools.import_profiles"));
            if ui.add(item).on_hover_text(t("menu.tools.import_profiles_hint")).clicked() {
                self.actions.push(Action::ImportMo2Profiles);
                ui.close();
            }
            self.item(ui, t("menu.tools.paths"), Action::OpenSettings(crate::ui::settings_window::tab::PATHS));
            ui.separator();
        }
        if ui.add(MenuItem::new(t("menu.tools.add_game"))).clicked() {
            self.new_game = Some(NewGame::start());
            ui.close();
        }
        self.item(ui, t("menu.tools.detect_steam"), Action::DetectSteam);
        ui.separator();
        self.item(ui, t("menu.tools.settings"), Action::OpenSettings(crate::ui::settings_window::tab::GENERAL));
    }

    /// The tools of every plugin that apply to the open instance.
    fn tool_plugins_menu(&mut self, ui: &mut Ui) {
        let Some(session) = &self.session else { return };
        let tools: Vec<(&'static str, String)> = self
            .registry
            .tools()
            .iter()
            .filter(|tool| tool.applies(session))
            .map(|tool| (tool.id(), tool.title().to_owned()))
            .collect();
        if tools.is_empty() {
            ui.label(t("ui.none_for_this_game"));
        }
        for (id, title) in tools {
            if ui.add(MenuItem::new(title)).clicked() {
                self.open_tool(id);
                ui.close();
            }
        }
    }

    fn run_menu(&mut self, ui: &mut Ui) {
        let Some(session) = &self.session else { return };
        for (i, exe) in session.instance.config.executables.iter().enumerate().filter(|(_, e)| !e.hidden) {
            if ui.add_enabled(!self.jobs.is_busy(), MenuItem::new(&exe.title)).clicked() {
                self.actions.push(Action::Run(i));
                ui.close();
            }
        }
        ui.separator();
        self.item(ui, t("menu.run.edit_executables"), Action::EditExecutables(self.run_index));
    }
}
