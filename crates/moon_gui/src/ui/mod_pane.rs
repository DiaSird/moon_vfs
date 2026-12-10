//! The left pane, as in MO2: the profile and the active count above the mod list, the filter
//! below it.

use egui::{Align, Layout, RichText, Ui, vec2};
use egui_glass::{Button, Palette, widgets};
use moon_grid::can_drag;

use crate::app::{Action, App};

/// Height of the filter row under the grid.
const FILTER_H: f32 = 32.0;

impl App {
    pub(super) fn mod_pane(&mut self, ui: &mut Ui) {
        let p = Palette::get(&self.ctx);
        let Some(session) = &self.session else { return };
        ui.horizontal(|ui| {
            ui.label("Profile");
            // Profile names are read when the instance opens, not every frame.
            let current = session.profile.name.as_str();
            let width = (ui.available_width() - 160.0).clamp(160.0, 520.0);
            egui::ComboBox::from_id_salt("profile").selected_text(current).width(width).show_ui(ui, |ui| {
                for profile in &self.profiles {
                    if ui.selectable_label(profile == current, profile).clicked() && profile != current {
                        self.actions.push(Action::SwitchProfile(profile.clone()));
                    }
                }
            });
            if ui.add(Button::new("⚙").small().ghost()).on_hover_text("Manage profiles").clicked() {
                self.actions.push(Action::Open(crate::ui::dialogs::Dialog::Profiles { selected: None }));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let active = session.mods().active_layers().count();
                ui.label(RichText::new(active.to_string()).size(20.0).monospace().color(p.text));
                ui.label(RichText::new("Active:").color(p.text2));
            });
        });
        ui.add_space(4.0);

        let grid_h = (ui.available_height() - FILTER_H).max(60.0);
        ui.allocate_ui(vec2(ui.available_width(), grid_h), |ui| self.grid(ui));

        ui.horizontal(|ui| {
            let view = &mut self.settings.view;
            widgets::search_field(ui, &mut view.filter, "Filter", (ui.available_width() - 140.0).max(120.0));
            if !can_drag(view)
                && ui
                    .add(Button::new("🔒 Unlock order").small())
                    .on_hover_text("Clear the filter and sort by priority to drag rows")
                    .clicked()
            {
                view.reset_order();
            }
        });
    }
}
