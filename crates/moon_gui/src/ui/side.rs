//! The side panel: tabs contributed by plugins (the built-in ones included).

use egui::Margin;
use egui_glass::{Palette, widgets};
use moon_plugin::PanelCtx;

use crate::app::App;

impl App {
    pub(super) fn side_panel(&mut self, ui: &mut egui::Ui) {
        let p = Palette::get(&self.ctx);
        let Some(session) = &self.session else { return };
        egui::Panel::right("side")
            .resizable(true)
            .default_size(300.0)
            .size_range(220.0..=520.0)
            .frame(egui::Frame::NONE.fill(p.fill).inner_margin(Margin::symmetric(10, 8)))
            .show(ui, |ui| {
                let panels = self.registry.panels_mut();
                if panels.is_empty() {
                    return;
                }
                let titles: Vec<&str> = panels.iter().map(|panel| panel.title()).collect();
                let mut tab = self.side_tab.min(titles.len() - 1);
                widgets::segmented(ui, "side_tab", &mut tab, &titles, true);
                self.side_tab = tab;
                ui.add_space(8.0);
                let ctx = PanelCtx { session, selection: self.selection.ids() };
                panels[tab].ui(ui, &ctx);
            });
    }
}
