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
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if tool(ui, "⚙", "Settings") {
                self.show_settings = true;
            }
            if self.jobs.is_busy() {
                ui.label(RichText::new("running…").size(11.5).color(p.text2));
            }
        });
    }
}
