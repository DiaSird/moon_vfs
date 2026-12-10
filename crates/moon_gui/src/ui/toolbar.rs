//! The tool bar below the menu: MO2's row of large icon buttons, for the commands used most.

use egui::{Align, Layout, RichText, Ui, vec2};
use egui_glass::{Button, Palette};

use crate::{
    app::{Action, App},
    ui::new_game::NewGame,
};

/// An icon button with a hover text: the tool bar shows icons only, like MO2.
fn tool(ui: &mut Ui, icon: &str, hover: &str) -> bool {
    ui.add_sized(vec2(40.0, 34.0), Button::new(RichText::new(icon).size(17.0))).on_hover_text(hover).clicked()
}

impl App {
    pub(super) fn toolbar(&mut self, ui: &mut Ui) {
        let p = Palette::get(&self.ctx);
        ui.spacing_mut().item_spacing.x = 6.0;
        let open = self.session.is_some();
        if open && tool(ui, "🗄", "Change instance") {
            self.actions.push(Action::CloseInstance);
        }
        if open && tool(ui, "⟳", "Refresh mods") {
            self.actions.push(Action::Rescan);
        }
        if tool(ui, "➕", "Add game") {
            self.new_game = Some(NewGame::start());
        }
        if tool(ui, "🔍", "Detect Steam games") {
            self.actions.push(Action::DetectSteam);
        }
        if tool(ui, "📥", "Import MO2 instance") {
            self.actions.push(Action::ImportMo2);
        }
        if open && tool(ui, "📤", "Export to MO2") {
            self.actions.push(Action::ExportMo2);
        }
        if open && tool(ui, "🛠", "Executables") {
            self.actions.push(Action::InstanceSettings(crate::ui::instance_settings::EXECUTABLES, self.run_index));
        }
        self.pinned_programs(ui);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if tool(ui, "⚙", "Settings") {
                self.show_settings = true;
            }
            if self.jobs.is_busy() {
                ui.label(RichText::new("running…").size(11.5).color(p.text2));
            }
        });
    }

    /// Programs pinned to the tool bar (MO2's executable shortcuts): their icon, one click runs.
    fn pinned_programs(&mut self, ui: &mut Ui) {
        let Some(session) = &self.session else { return };
        let exes = &session.instance.config.executables;
        let mut first = true;
        for (i, exe) in exes.iter().enumerate().filter(|(_, e)| e.toolbar) {
            if std::mem::take(&mut first) {
                ui.separator();
            }
            let texture = self.exe_icons.get(&self.ctx, &session.instance.expand(&exe.binary));
            let button = match crate::ui::exe_icons::image(texture.as_ref(), 22.0) {
                Some(image) => Button::image(image),
                None => Button::new(RichText::new("▶").size(17.0)),
            };
            let busy = self.jobs.is_busy();
            let response =
                ui.add_enabled(!busy, button.min_size(vec2(40.0, 34.0))).on_hover_text(format!("Run {}", exe.title));
            if response.clicked() {
                self.actions.push(Action::Run(i));
            }
            response.context_menu(|ui| {
                if ui.button("Remove from tool bar").clicked() {
                    self.actions.push(Action::PinExecutable(i, false));
                    ui.close();
                }
            });
        }
    }
}
