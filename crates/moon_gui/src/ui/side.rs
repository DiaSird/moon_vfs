//! The right pane, as in MO2: the program to start and the Run button on top, then tabs
//! contributed by plugins (the built-in ones included).

use egui::{Margin, RichText, vec2};
use egui_glass::{Button, Palette, widgets};
use moon_plugin::PanelCtx;

use crate::{
    app::{Action, App, shortcut::Place},
    ui::icons::Icon,
};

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
                    // Hidden programs are skipped; the index stays the one in the full list.
                    let visible: Vec<usize> = (0..exes.len()).filter(|&i| !exes[i].hidden).collect();
                    let mut index = if visible.contains(&self.run_index) {
                        self.run_index
                    } else {
                        visible.first().copied().unwrap_or(0)
                    };
                    let ctx = &self.ctx;
                    let icon = |icons: &mut crate::ui::exe_icons::ExeIcons, i: usize| {
                        icons.get(ctx, &session.instance.expand(&exes[i].binary))
                    };
                    let current = visible.contains(&index).then(|| icon(&mut self.exe_icons, index)).flatten();
                    let image =
                        crate::ui::exe_icons::image(current.as_ref(), 22.0).unwrap_or_else(|| Icon::Program.image());
                    ui.add(image.fit_to_exact_size(vec2(22.0, 22.0)));
                    let title = exes.get(index).filter(|e| !e.hidden).map_or("No program", |e| e.title.as_str());
                    let combo = egui::ComboBox::from_id_salt("program")
                        .selected_text(RichText::new(title).strong())
                        .width((ui.available_width() - 150.0).max(100.0))
                        .show_ui(ui, |ui| {
                            for &i in &visible {
                                let exe = &exes[i];
                                let texture = icon(&mut self.exe_icons, i);
                                let row = ui.horizontal(|ui| {
                                    let image = crate::ui::exe_icons::image(texture.as_ref(), 16.0)
                                        .unwrap_or_else(|| Icon::Program.image());
                                    ui.add(image.fit_to_exact_size(vec2(16.0, 16.0)));
                                    ui.selectable_value(&mut index, i, &exe.title)
                                });
                                row.inner.context_menu(|ui| {
                                    let pin = if exe.toolbar { "Remove from tool bar" } else { "Add to tool bar" };
                                    if ui.button(pin).clicked() {
                                        self.actions.push(Action::PinExecutable(i, !exe.toolbar));
                                        ui.close();
                                    }
                                });
                            }
                            ui.separator();
                            if ui.selectable_label(false, "<Edit…>").clicked() {
                                self.actions.push(Action::EditExecutables(index));
                            }
                        });
                    combo.response.on_hover_text("Right-click a program in the list to pin it to the tool bar");
                    self.run_index = index;
                    let can_run = !visible.is_empty() && !self.jobs.is_busy();
                    let run = Button::new(RichText::new("Run").size(15.0))
                        .icon(Icon::Run.image(), vec2(18.0, 18.0))
                        .primary();
                    if ui.add_enabled(can_run, run).clicked() {
                        self.actions.push(Action::Run(index));
                    }
                    // MO2's shortcut button: tool bar, desktop, Start menu.
                    if let Some(exe) = exes.get(index).filter(|_| !visible.is_empty()) {
                        crate::ui::icons::menu(ui, Icon::Link, "Shortcut", |ui| {
                            let pin = if exe.toolbar { "Remove from tool bar" } else { "Add to tool bar" };
                            if ui.button(pin).clicked() {
                                self.actions.push(Action::PinExecutable(index, !exe.toolbar));
                                ui.close();
                            }
                            for place in [Place::Desktop, Place::StartMenu] {
                                if ui.button(format!("Create {} shortcut", place.label())).clicked() {
                                    self.actions.push(Action::Shortcut(index, place));
                                    ui.close();
                                }
                            }
                        });
                    }
                });
                ui.add_space(10.0);

                // --- tabs ---------------------------------------------------------------------
                let panels = self.registry.panels_mut();
                if panels.is_empty() {
                    return;
                }
                let titles: Vec<&str> = panels.iter().map(|panel| panel.title()).collect();
                let current = panels.iter().position(|panel| panel.id() == self.settings.side_tab).unwrap_or(0);
                let mut tab = current;
                widgets::segmented(ui, "side_tab", &mut tab, &titles, true);
                if tab != current {
                    panels[tab].id().clone_into(&mut self.settings.side_tab);
                    self.actions.push(Action::SaveSettings);
                }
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
