//! The toolbar: instance and profile, run, search, grid mode, settings.

use egui::{Align, Layout};
use egui_glass::{Button, widgets};
use moon_grid::{GridMode, can_drag};

use crate::app::{Action, App};

impl App {
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.x = 6.0;
        let Some(session) = &self.session else {
            if ui.add(Button::new("Settings").small().ghost()).clicked() {
                self.show_settings = true;
            }
            return;
        };

        if ui.add(Button::new("‹ Instances").small().ghost()).clicked() {
            self.actions.push(Action::CloseInstance);
        }
        // Profile names are read from disk when the instance opens, not every frame.
        let current = session.profile.name.as_str();
        egui::ComboBox::from_id_salt("profile").selected_text(current).width(140.0).show_ui(ui, |ui| {
            for profile in &self.profiles {
                if ui.selectable_label(profile == current, profile).clicked() && profile != current {
                    self.actions.push(Action::SwitchProfile(profile.clone()));
                }
            }
        });

        let exes = &session.instance.config.executables;
        if !exes.is_empty() {
            let busy = self.jobs.is_busy();
            if ui.add_enabled(!busy, Button::new(format!("▶ {}", exes[0].title)).primary()).clicked() {
                self.actions.push(Action::Run(0));
            }
            if exes.len() > 1 {
                ui.menu_button("▾", |ui| {
                    for (i, exe) in exes.iter().enumerate().skip(1) {
                        if ui.button(&exe.title).clicked() {
                            self.actions.push(Action::Run(i));
                            ui.close();
                        }
                    }
                });
            }
        }
        if ui.add(Button::new("⟳").small()).on_hover_text("Rescan mods").clicked() {
            self.actions.push(Action::Rescan);
        }
        if ui.add(Button::new("Export to MO2…").small().ghost()).clicked() {
            self.actions.push(Action::ExportMo2);
        }

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui.add(Button::new("⚙").small().ghost()).on_hover_text("Settings").clicked() {
                self.show_settings = true;
            }
            let view = &mut self.settings.view;
            // The two grid modes; see `moon_grid`.
            let mut mode = usize::from(view.mode == GridMode::Absolute);
            if widgets::segmented(ui, "grid_mode", &mut mode, &["Relative", "Absolute"], true).changed() {
                view.mode = if mode == 1 { GridMode::Absolute } else { GridMode::Relative };
            }
            if !can_drag(view)
                && ui
                    .add(Button::new("🔒 Unlock order").small())
                    .on_hover_text("Clear filter and sort by priority to drag rows")
                    .clicked()
            {
                view.reset_order();
            }
            widgets::search_field(ui, &mut view.filter, "Filter mods", 220.0);
        });
    }
}
