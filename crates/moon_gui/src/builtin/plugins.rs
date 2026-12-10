//! The Plugins tab: the load order of a Bethesda game's `.esp`/`.esm`/`.esl` files, as in
//! MO2. Check a plugin to enable it, drag rows (or use the move buttons) to reorder.
//!
//! Load order indexes and missing masters depend on the whole list, so they are computed
//! when the list changes (session generation or an edit from this tab), not every frame.

use egui::{Align, Layout, RichText, ScrollArea, Sense, Ui, UiBuilder, vec2};
use egui_glass::{Button, Palette};
use moon_core::Session;
use moon_plugin::{Panel, PanelCtx, Request};
use rustc_hash::FxHashSet;

const ROW: f32 = 22.0;

/// What is shown per plugin besides the list itself.
#[derive(Debug, Default)]
struct Derived {
    /// `0A`, `FE:001`, or empty for disabled plugins.
    index: Vec<String>,
    /// Missing masters, joined for the tooltip; empty when none.
    missing: Vec<String>,
    /// The providing mod's name, or `<data>` for the game's own files.
    origin: Vec<String>,
}

impl Derived {
    fn new(session: &Session) -> Self {
        let list = session.plugins();
        let light = session.instance.game.plugins.as_ref().is_some_and(|r| r.light);
        let mods = session.mods();
        Self {
            index: list.indexes(light).into_iter().map(Option::unwrap_or_default).collect(),
            missing: list.missing_masters().into_iter().map(|m| m.join(", ")).collect(),
            origin: list
                .plugins()
                .iter()
                .map(|p| {
                    p.origin.and_then(|id| mods.get(id)).map_or_else(|| "<data>".to_owned(), |e| e.name.to_string())
                })
                .collect(),
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct PluginsPanel {
    /// The generation `derived` was computed for; `None` after an edit from this tab.
    key: Option<u64>,
    derived: Derived,
    /// Selected plugins, by lowercase name (names survive reordering, indexes do not).
    selected: FxHashSet<String>,
    filter: String,
}

impl PluginsPanel {
    fn selected_names(&self, session: &Session) -> Vec<String> {
        session
            .plugins()
            .plugins()
            .iter()
            .filter(|p| self.selected.contains(&p.name.to_lowercase()))
            .map(|p| p.name.clone())
            .collect()
    }

    /// Queue a request that changes the list; the derived columns follow next frame.
    fn push(&mut self, ctx: &mut PanelCtx<'_>, request: Request) {
        ctx.requests.push(request);
        self.key = None;
    }

    fn toolbar(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>) {
        ui.horizontal(|ui| {
            let names = self.selected_names(ctx.session);
            let any = !names.is_empty();
            let first =
                ctx.session.plugins().plugins().iter().position(|p| self.selected.contains(&p.name.to_lowercase()));
            if ui.add_enabled(any, Button::new("Enable").small()).clicked() {
                self.push(ctx, Request::SetPluginsEnabled(names.clone(), true));
            }
            if ui.add_enabled(any, Button::new("Disable").small().ghost()).clicked() {
                self.push(ctx, Request::SetPluginsEnabled(names.clone(), false));
            }
            if let Some(first) = first {
                if ui.add(Button::new("⏶").small().ghost()).on_hover_text("Move up").clicked() {
                    self.push(ctx, Request::MovePlugins(names.clone(), first.saturating_sub(1)));
                }
                if ui.add(Button::new("⏷").small().ghost()).on_hover_text("Move down").clicked() {
                    self.push(ctx, Request::MovePlugins(names, first + 1));
                }
            }
            let list = ctx.session.plugins().plugins();
            let active = list.iter().filter(|p| p.enabled).count();
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("Active {active} / {}", list.len())).small());
            });
        });
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter").desired_width(f32::INFINITY));
    }

    /// One row: checkbox, name, origin, badges, index; click selects, drag reorders.
    fn row(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>, i: usize, p: &Palette) {
        let plugin = &ctx.session.plugins().plugins()[i];
        let key = plugin.name.to_lowercase();
        let selected = self.selected.contains(&key);
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click_and_drag());
        if selected {
            ui.painter().rect_filled(rect, 4.0, p.sel);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 4.0, p.fill2);
        }
        let mut child = ui.new_child(
            UiBuilder::new().max_rect(rect.shrink2(vec2(6.0, 0.0))).layout(Layout::left_to_right(Align::Center)),
        );
        let mut enabled = plugin.enabled;
        if child.add_enabled(!plugin.primary, egui::Checkbox::without_text(&mut enabled)).changed() {
            self.push(ctx, Request::SetPluginsEnabled(vec![plugin.name.clone()], enabled));
        }
        let missing = &self.derived.missing[i];
        let color = match () {
            () if !missing.is_empty() => p.danger,
            () if !plugin.enabled => p.text3,
            () => p.text,
        };
        let name = child.add(egui::Label::new(RichText::new(&plugin.name).color(color)).truncate());
        if !missing.is_empty() {
            name.on_hover_text(format!("Missing masters: {missing}"));
        }
        child.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_sized([52.0, ROW], egui::Label::new(RichText::new(&self.derived.index[i]).monospace().small()));
            let ext = plugin.name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
            let badge = match () {
                () if plugin.header.light || ext == "esl" => Some(("ESL", p.ok)),
                () if plugin.header.master => Some(("ESM", p.accent)),
                () => None,
            };
            if let Some((text, c)) = badge {
                ui.label(RichText::new(text).small().strong().color(c));
            }
            ui.add(egui::Label::new(RichText::new(&self.derived.origin[i]).small().color(p.text2)).truncate());
        });

        if response.clicked() {
            let ctrl = ui.input(|i| i.modifiers.command);
            if !ctrl {
                self.selected.clear();
            }
            if !self.selected.remove(&key) || !ctrl {
                self.selected.insert(key.clone());
            }
            if let Some(origin) = plugin.origin {
                ctx.requests.push(Request::Select(origin));
            }
        }
        if response.drag_started() && !selected {
            self.selected.clear();
            self.selected.insert(key);
        }
        response.dnd_set_drag_payload(i);
        // Dropped here: the selection goes before this row. `move_to` counts positions in
        // the list without the moved plugins, so the selected rows above this one are subtracted.
        if response.dnd_release_payload::<usize>().is_some() {
            let list = ctx.session.plugins().plugins();
            let above = list[..i].iter().filter(|p| self.selected.contains(&p.name.to_lowercase())).count();
            let names = self.selected_names(ctx.session);
            self.push(ctx, Request::MovePlugins(names, i - above));
        }
        if response.dnd_hover_payload::<usize>().is_some() {
            let y = rect.top();
            ui.painter().hline(rect.x_range(), y, egui::Stroke::new(2.0, p.accent));
        }
    }
}

impl Panel for PluginsPanel {
    fn id(&self) -> &'static str {
        "plugins"
    }

    fn title(&self) -> &str {
        "Plugins"
    }

    fn ui(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>) {
        let p = Palette::get(ui.ctx());
        if ctx.session.instance.game.plugins.is_none() {
            ui.label(RichText::new("This game has no plugin load order.").color(p.text3));
            return;
        }
        if self.key != Some(ctx.generation) || self.derived.index.len() != ctx.session.plugins().plugins().len() {
            self.derived = Derived::new(ctx.session);
            self.key = Some(ctx.generation);
        }
        self.toolbar(ui, ctx);
        let needle = self.filter.to_lowercase();
        let shown: Vec<usize> = ctx
            .session
            .plugins()
            .plugins()
            .iter()
            .enumerate()
            .filter(|(_, pl)| needle.is_empty() || pl.name.to_lowercase().contains(&needle))
            .map(|(i, _)| i)
            .collect();
        if shown.is_empty() {
            ui.label(RichText::new("No plugins").color(p.text3));
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, shown.len(), |ui, range| {
            for &i in &shown[range] {
                self.row(ui, ctx, i, &p);
            }
        });
    }
}
