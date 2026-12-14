//! The tool bar below the menu: MO2's row of large icon buttons, in MO2's order. Instance
//! work (adding games, Steam, MO2 import and export) lives in the instance manager, as in MO2.

use egui::{Align, Layout, Popup, RichText, Ui, vec2};
use egui_glass::{Button, Palette};
use moon_i18n::{k, t};

use crate::{
    app::{Action, App, ModTool},
    ui::{
        dialogs::Dialog,
        icons::{Icon, TOOL},
    },
};

/// An icon button with a hover text: the tool bar shows icons only, like MO2.
fn tool_button(ui: &mut Ui, icon: Icon, hover: &str) -> egui::Response {
    ui.add(Button::image(icon.image(), TOOL).min_size(vec2(40.0, 34.0))).on_hover_text(hover)
}

fn tool(ui: &mut Ui, icon: Icon, hover: &str) -> bool {
    tool_button(ui, icon, hover).clicked()
}

impl App {
    pub(super) fn toolbar(&mut self, ui: &mut Ui) {
        let p = Palette::get(&self.ctx);
        ui.spacing_mut().item_spacing.x = 6.0;
        if tool(ui, Icon::Instance, t(k::toolbar::INSTANCE_MANAGER)) {
            self.actions.push(Action::InstanceManager);
        }
        if let Some(session) = &self.session {
            let nexus = session.instance.game.nexus_domain.clone();
            let downloads = session.instance.downloads_dir();
            if tool(ui, Icon::Install, t(k::toolbar::INSTALL_MOD))
                && let Some(file) = crate::ui::mod_menu::pick_archive_in(&downloads)
            {
                self.actions.push(Action::ModTool(ModTool::Install(file)));
            }
            if !nexus.is_empty() {
                let url = format!("https://www.nexusmods.com/{nexus}");
                // The address on hover: a link should say where it goes.
                let hover = format!("{}\n{url}", t(k::menu::file::VISIT_NEXUS));
                if tool(ui, Icon::Nexus, &hover) {
                    let _ = open::that_detached(url);
                }
            }
            if tool(ui, Icon::Profiles, t(k::toolbar::PROFILES)) {
                self.dialog = Some(Dialog::Profiles { selected: None, options: None });
            }
            if tool(ui, Icon::Refresh, t(k::toolbar::REFRESH_MODS)) {
                self.actions.push(Action::Rescan);
            }
            if tool(ui, Icon::Executables, t(k::executables::EXECUTABLES)) {
                self.actions.push(Action::EditExecutables(self.run_index));
            }
            let tools = tool_button(ui, Icon::Tools, t(k::menu::tools::TOOL_PLUGINS));
            Popup::menu(&tools).show(egui_glass::frost::menu_contents(|ui| self.tool_plugins_menu(ui)));
        }
        if tool(ui, Icon::Settings, t(k::settings::SETTINGS)) {
            self.actions.push(Action::OpenSettings(self.settings_tab));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // MO2 puts the pinned programs at the right, apart from the manager's own tools.
            self.pinned_programs(ui);
            if self.jobs.is_busy() {
                ui.label(RichText::new(t(k::toolbar::RUNNING)).size(11.5).color(p.text2));
            }
        });
    }

    /// Programs pinned to the tool bar (MO2's executable shortcuts): their icon, one click runs.
    /// Laid out right to left, so walked backwards to read in the list's order.
    fn pinned_programs(&mut self, ui: &mut Ui) {
        let Some(session) = &self.session else { return };
        let exes = &session.instance.config.executables;
        for (i, exe) in exes.iter().enumerate().rev().filter(|(_, e)| e.toolbar) {
            let texture = self.exe_icons.get(&self.ctx, &session.instance.expand(&exe.binary));
            let image = crate::ui::exe_icons::image(texture.as_ref(), 22.0).unwrap_or_else(|| Icon::Program.image());
            let button = Button::image(image, TOOL);
            let busy = self.jobs.is_busy();
            let response = ui.add_enabled(!busy, button.min_size(vec2(40.0, 34.0))).on_hover_text(&exe.title);
            if response.clicked() {
                self.actions.push(Action::Run(i));
            }
            response.context_menu(egui_glass::frost::menu_contents(|ui| {
                if ui.add(egui_glass::MenuItem::new(t(k::common::REMOVE_FROM_TOOL_BAR))).clicked() {
                    self.actions.push(Action::PinExecutable(i, false));
                    ui.close();
                }
            }));
        }
    }
}
