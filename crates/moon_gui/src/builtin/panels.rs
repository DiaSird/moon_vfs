//! The built-in side panel tabs: conflicts and files of the selected mod.

use egui::{RichText, ScrollArea, Ui};
use egui_glass::{Palette, widgets};
use moon_plugin::{Panel, PanelCtx};

/// Rows of a long list are laid out only when visible.
const ROW: f32 = 18.0;

/// Which mods the selected one wins against and loses to: the question users ask most when
/// ordering mods ("why is my texture not showing?").
#[derive(Debug, Default)]
pub(super) struct ConflictsPanel;

impl Panel for ConflictsPanel {
    fn id(&self) -> &'static str {
        "conflicts"
    }

    fn title(&self) -> &str {
        "Conflicts"
    }

    fn ui(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>) {
        let p = Palette::get(ui.ctx());
        let Some(&id) = ctx.selection.first() else {
            ui.label(RichText::new("Select a mod.").color(p.text3));
            return;
        };
        let session = ctx.session;
        let Some(conflicts) = session.conflicts(id) else {
            ui.label(RichText::new("Not active: enable it to see its conflicts.").color(p.text3));
            return;
        };
        let name_of = |layer: &u32| {
            session.mod_of_layer(*layer).and_then(|m| session.mods().get(m)).map_or("Overwrite", |e| e.name.as_str())
        };
        ui.label(format!(
            "{} files · overwrites {} · overwritten {}",
            conflicts.files, conflicts.overwrites, conflicts.overwritten
        ));
        ui.add_space(6.0);
        widgets::section_label(ui, "WINS OVER");
        for layer in &conflicts.wins_over {
            ui.label(RichText::new(name_of(layer)).color(p.ok));
        }
        ui.add_space(6.0);
        widgets::section_label(ui, "LOSES TO");
        for layer in &conflicts.loses_to {
            ui.label(RichText::new(name_of(layer)).color(p.danger));
        }
    }
}

/// The files of the selected mod, each marked when another mod wins it.
#[derive(Debug, Default)]
pub(super) struct FilesPanel;

impl Panel for FilesPanel {
    fn id(&self) -> &'static str {
        "files"
    }

    fn title(&self) -> &str {
        "Files"
    }

    fn ui(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>) {
        let p = Palette::get(ui.ctx());
        let session = ctx.session;
        let Some(files) = ctx.selection.first().and_then(|id| session.files(*id)) else {
            ui.label(RichText::new("Select a mod.").color(p.text3));
            return;
        };
        let layer = ctx.selection.first().and_then(|id| session.layer_of(*id));
        let overlay = session.overlay();
        let all = files.as_slice();
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, all.len(), |ui, range| {
            for file in &all[range] {
                // Lost = active, and the winner of the file is another layer.
                let lost = layer.is_some_and(|l| overlay.winner(&file.key).is_some_and(|w| w != l));
                let color = if lost { p.text3 } else { p.text };
                // Exactly `ROW` high: `show_rows` computes the scroll range from it.
                let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW), egui::Sense::hover());
                ui.painter().text(
                    rect.left_center(),
                    egui::Align2::LEFT_CENTER,
                    &*file.rel,
                    egui::FontId::proportional(12.0),
                    color,
                );
            }
        });
    }
}
