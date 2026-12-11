//! A row of the plugins list: checkbox and name, origin mod, flags, priority, load order
//! index, painted in the header's columns; click selects, drag reorders, right click opens
//! MO2's plugin menu.

use egui::{Align2, Rangef, Rect, RichText, Sense, TextStyle, Ui, pos2, vec2};
use egui_glass::Palette;
use moon_plugin::{PanelCtx, Request};

use super::{PluginsPanel, ROW};

/// The columns, as in MO2 plus the origin mod.
pub(super) const NAME: usize = 0;
pub(super) const ORIGIN: usize = 1;
pub(super) const FLAGS: usize = 2;
pub(super) const PRIORITY: usize = 3;
pub(super) const INDEX: usize = 4;

impl PluginsPanel {
    /// One row of plugin `i`; `can_drag` is false while sorted by anything but priority
    /// (a drop position in a sorted view would not be a load order position).
    pub(super) fn row(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>, i: usize, cols: &[Rangef], can_drag: bool) {
        let p = Palette::get(ui.ctx());
        let plugin = &ctx.session.plugins().plugins()[i];
        let key = plugin.name.to_lowercase();
        let selected = self.selected.contains(&key);
        let sense = if can_drag { Sense::click_and_drag() } else { Sense::click() };
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), sense);
        if selected {
            ui.painter().rect_filled(rect, 4.0, p.sel);
        } else if response.hovered() {
            ui.painter().rect_filled(rect, 4.0, p.fill2);
        }
        let cell = |c: usize| Rect::from_x_y_ranges(cols[c], rect.y_range());
        let mid = rect.center().y;

        // Checkbox, then the name in the rest of the first column.
        let name_cell = cell(NAME);
        let check = Rect::from_center_size(pos2(name_cell.left() + 9.0, mid), vec2(18.0, 18.0));
        let mut enabled = plugin.enabled;
        if ui.put(check, egui::Checkbox::without_text(&mut enabled)).changed() && !plugin.primary {
            self.push(ctx, Request::SetPluginsEnabled(vec![plugin.name.clone()], enabled));
        }
        let missing = &self.derived.missing[i];
        let color = match () {
            () if !missing.is_empty() => p.danger,
            () if !plugin.enabled => p.text3,
            () => p.text,
        };
        let body = TextStyle::Body.resolve(ui.style());
        let small = TextStyle::Small.resolve(ui.style());
        let text = |ui: &Ui, c: usize, s: &str, font: egui::FontId, color, left: f32| {
            let r = cell(c);
            let mut job = egui::text::LayoutJob::simple_singleline(s.to_owned(), font, color);
            job.wrap = egui::text::TextWrapping::truncate_at_width((r.width() - left).max(0.0));
            let galley = ui.painter().layout_job(job);
            ui.painter().galley(pos2(r.left() + left, mid - galley.size().y / 2.0), galley, color);
        };
        text(ui, NAME, &plugin.name, body, color, 24.0);
        text(ui, ORIGIN, &self.derived.origin[i], small.clone(), p.text2, 0.0);
        let ext = plugin.name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
        let badge = match () {
            () if plugin.header.light || ext == "esl" => Some(("ESL", p.ok)),
            () if plugin.header.master => Some(("ESM", p.accent)),
            () => None,
        };
        if let Some((label, c)) = badge {
            text(ui, FLAGS, label, small.clone(), c, 0.0);
        }
        let priority = i.to_string();
        ui.painter().text(cell(PRIORITY).right_center(), Align2::RIGHT_CENTER, priority, small.clone(), p.text2);
        let index = &self.derived.index[i];
        ui.painter().text(
            cell(INDEX).right_center(),
            Align2::RIGHT_CENTER,
            index,
            egui::FontId::monospace(11.5),
            p.text,
        );
        let response = if missing.is_empty() {
            response
        } else {
            response.on_hover_text(RichText::new(format!("Missing masters: {missing}")).color(p.danger))
        };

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
        response.context_menu(|ui| self.menu(ui, ctx, &key, plugin.origin));
        if !can_drag {
            return;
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
            ui.painter().hline(rect.x_range(), rect.top(), egui::Stroke::new(2.0, p.accent));
        }
    }

    /// MO2's plugin context menu: enable / disable, move, open the origin.
    fn menu(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>, key: &str, origin: Option<moon_core::ModId>) {
        if !self.selected.contains(key) {
            self.selected.clear();
            self.selected.insert(key.to_owned());
        }
        // A copy of the shared reference: the closure below borrows `ctx` mutably.
        let session = ctx.session;
        let names = self.selected_names(session);
        let all: Vec<String> = session.plugins().plugins().iter().map(|p| p.name.clone()).collect();
        let mut push = |this: &mut Self, ui: &mut Ui, label: &str, request: Request| {
            if ui.add(egui_glass::MenuItem::new(label)).clicked() {
                this.push(ctx, request);
                ui.close();
            }
        };
        push(self, ui, "Enable selected", Request::SetPluginsEnabled(names.clone(), true));
        push(self, ui, "Disable selected", Request::SetPluginsEnabled(names.clone(), false));
        ui.separator();
        push(self, ui, "Enable all", Request::SetPluginsEnabled(all.clone(), true));
        push(self, ui, "Disable all", Request::SetPluginsEnabled(all, false));
        ui.separator();
        ui.menu_button("Send to", |ui| {
            push(self, ui, "Top", Request::MovePlugins(names.clone(), 0));
            push(self, ui, "Bottom", Request::MovePlugins(names.clone(), usize::MAX));
        });
        ui.separator();
        if let Some(origin) = origin
            && let Some(entry) = session.mods().get(origin)
        {
            push(self, ui, "Open origin in Explorer", Request::OpenPath(session.mod_dir(&entry.dir_name())));
            push(self, ui, "Select origin mod", Request::Select(origin));
        } else {
            push(self, ui, "Open game data folder", Request::OpenPath(session.instance.target_dir()));
        }
    }
}
