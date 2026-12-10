//! The right pane, as in MO2: the program to start and the Run button on top, then tabs
//! contributed by plugins (the built-in ones included).

use egui::{Margin, RichText, vec2};
use egui_glass::{Button, Palette, widgets};
use moon_plugin::PanelCtx;

use crate::app::{Action, App};

impl App {
    pub(super) fn side_panel(&mut self, ui: &mut egui::Ui) {
        let p = Palette::get(&self.ctx);
        let Some(session) = &self.session else { return };
        let available = ui.available_width();
        egui::Panel::right("side")
            .resizable(true)
            .default_size(available * 0.38)
            .size_range(260.0..=available * 0.6)
            .frame(egui::Frame::NONE.fill(p.fill).inner_margin(Margin::symmetric(10, 8)))
            .show(ui, |ui| {
                // --- program + Run ------------------------------------------------------------
                let exes = &session.instance.config.executables;
                ui.horizontal(|ui| {
                    let mut index = self.run_index.min(exes.len().saturating_sub(1));
                    let title = exes.get(index).map_or("No program", |e| e.title.as_str());
                    egui::ComboBox::from_id_salt("program")
                        .selected_text(RichText::new(title).strong())
                        .width((ui.available_width() - 110.0).max(100.0))
                        .show_ui(ui, |ui| {
                            for (i, exe) in exes.iter().enumerate() {
                                ui.selectable_value(&mut index, i, &exe.title);
                            }
                        });
                    self.run_index = index;
                    let can_run = !exes.is_empty() && !self.jobs.is_busy();
                    let run = Button::new(RichText::new("▶  Run").size(15.0)).primary();
                    if ui.add_enabled(can_run, run).clicked() {
                        self.actions.push(Action::Run(index));
                    }
                });
                ui.add_space(10.0);

                // --- tabs ---------------------------------------------------------------------
                let panels = self.registry.panels_mut();
                if panels.is_empty() {
                    return;
                }
                let titles: Vec<&str> = panels.iter().map(|panel| panel.title()).collect();
                let mut tab = self.side_tab.min(titles.len() - 1);
                widgets::segmented(ui, "side_tab", &mut tab, &titles, true);
                self.side_tab = tab;
                ui.add_space(6.0);
                let mut requests = Vec::new();
                ui.allocate_ui(vec2(ui.available_width(), ui.available_height()), |ui| {
                    let mut ctx = PanelCtx {
                        session,
                        selection: self.selection.ids(),
                        generation: self.rows.generation(),
                        requests: &mut requests,
                    };
                    panels[tab].ui(ui, &mut ctx);
                });
                self.pending_requests = requests;
            });
    }
}
