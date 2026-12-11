//! The tool bar below the menu: MO2's row of large icon buttons, for the commands used most.

use egui::{Align, Layout, RichText, Ui, vec2};
use egui_glass::{Button, Palette};
use moon_i18n::t;

use crate::{
    app::{Action, App},
    ui::{
        icons::{Icon, TOOL},
        new_game::NewGame,
    },
};

/// An icon button with a hover text: the tool bar shows icons only, like MO2.
fn tool(ui: &mut Ui, icon: Icon, hover: &str) -> bool {
    ui.add(Button::image(icon.image(), TOOL).min_size(vec2(40.0, 34.0))).on_hover_text(hover).clicked()
}

impl App {
    pub(super) fn toolbar(&mut self, ui: &mut Ui) {
        let p = Palette::get(&self.ctx);
        ui.spacing_mut().item_spacing.x = 6.0;
        let open = self.session.is_some();
        if open && tool(ui, Icon::Instance, t("ui.change_instance")) {
            self.actions.push(Action::CloseInstance);
        }
        if open && tool(ui, Icon::Refresh, t("ui.refresh_mods")) {
            self.actions.push(Action::Rescan);
        }
        if tool(ui, Icon::AddGame, t("ui.add_game_tip")) {
            self.new_game = Some(NewGame::start());
        }
        if tool(ui, Icon::Search, t("ui.detect_steam_games")) {
            self.actions.push(Action::DetectSteam);
        }
        if tool(ui, Icon::Import, t("ui.import_mo2_instance")) {
            self.actions.push(Action::ImportMo2);
        }
        if open && tool(ui, Icon::Export, t("ui.export_to_mo2")) {
            self.actions.push(Action::ExportMo2);
        }
        if open && tool(ui, Icon::Executables, "Executables") {
            self.actions.push(Action::EditExecutables(self.run_index));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if tool(ui, Icon::Settings, "Settings") {
                self.actions.push(Action::OpenSettings(crate::ui::settings_window::tab::GENERAL));
            }
            // MO2 puts the pinned programs at the right, apart from the manager's own tools.
            self.pinned_programs(ui);
            if self.jobs.is_busy() {
                ui.label(RichText::new(t("ui.running")).size(11.5).color(p.text2));
            }
        });
    }

    /// Programs pinned to the tool bar (MO2's executable shortcuts): their icon, one click runs.
    /// Laid out right to left, so walked backwards to read in the list's order.
    fn pinned_programs(&mut self, ui: &mut Ui) {
        let Some(session) = &self.session else { return };
        let exes = &session.instance.config.executables;
        let mut any = false;
        for (i, exe) in exes.iter().enumerate().rev().filter(|(_, e)| e.toolbar) {
            if !std::mem::replace(&mut any, true) {
                ui.separator();
            }
            let texture = self.exe_icons.get(&self.ctx, &session.instance.expand(&exe.binary));
            let image = crate::ui::exe_icons::image(texture.as_ref(), 22.0).unwrap_or_else(|| Icon::Program.image());
            let button = Button::image(image, TOOL);
            let busy = self.jobs.is_busy();
            let response =
                ui.add_enabled(!busy, button.min_size(vec2(40.0, 34.0))).on_hover_text(format!("Run {}", exe.title));
            if response.clicked() {
                self.actions.push(Action::Run(i));
            }
            response.context_menu(|ui| {
                if ui.add(egui_glass::MenuItem::new(t("ui.remove_from_tool_bar"))).clicked() {
                    self.actions.push(Action::PinExecutable(i, false));
                    ui.close();
                }
            });
        }
    }
}
