//! The instance's MOD menu editor in Settings.

use egui::{ComboBox, ScrollArea, Ui};
use egui_glass::{Button, widgets};
use moon_i18n::{k, t, tf};

use super::mod_menu::{Command, Menu};
use crate::app::App;

#[derive(Clone, Default)]
struct Editor {
    menu: Menu,
    selected: Option<usize>,
    search: String,
}

impl App {
    pub(super) fn mod_menu_tab(&mut self, ui: &mut Ui) {
        let Some(session) = &self.session else {
            ui.label(t(k::mod_menu::OPEN_INSTANCE));
            return;
        };
        let actions = self.lua_mod_actions(&session.instance.game.id);
        let instance = &session.instance;
        let id = ui.make_persistent_id(("mod_menu_editor", instance.name()));
        let mut editor: Editor = ui.data_mut(|data| data.get_temp(id)).unwrap_or_default();

        ui.label(tf(k::mod_menu::INSTANCE, &[("instance", instance.name())]));
        let previous = editor.menu;
        ComboBox::from_id_salt("mod_menu_kind").selected_text(editor.menu.title()).show_ui(ui, |ui| {
            for menu in Menu::ALL {
                ui.selectable_value(&mut editor.menu, menu, menu.title());
            }
        });
        if editor.menu != previous {
            editor.selected = None;
            editor.search.clear();
        }

        let menu = editor.menu;
        let mut items = menu.items(&instance.config, &actions);
        editor.selected = editor.selected.filter(|&index| index < items.len());
        let changed = ui.columns(2, |columns| {
            let (left, right) = columns.split_at_mut(1);
            let moved = editor.contents(&mut left[0], &mut items, &actions);
            let added = editor.catalog(&mut right[0], &mut items, &actions);
            moved || added
        });

        let custom = instance.config.mod_menu_layout(menu.key()).is_some();
        let reset = ui.add_enabled(custom, Button::new(t(k::mod_menu::RESET)).ghost()).clicked();
        if reset {
            editor.selected = None;
        }
        ui.data_mut(|data| data.insert_temp(id, editor));

        if (changed || reset)
            && let Some(session) = &mut self.session
            && let Err(error) = session.instance.set_mod_menu_layout(menu.key(), (!reset).then_some(items))
        {
            self.error(error.to_string());
        }
    }
}

impl Editor {
    fn contents(&mut self, ui: &mut Ui, items: &mut Vec<String>, actions: &[(String, String)]) -> bool {
        widgets::section_label(ui, t(k::mod_menu::CONTENTS));
        ScrollArea::vertical().id_salt("contents").max_height(250.0).min_scrolled_height(250.0).show(ui, |ui| {
            for (index, key) in items.iter().enumerate() {
                let title = self.menu.item_title(key, actions);
                if ui.selectable_label(self.selected == Some(index), title).clicked() {
                    self.selected = Some(index);
                }
            }
        });

        ui.horizontal(|ui| {
            let up = self.selected.filter(|&index| index > 0);
            let down = self.selected.filter(|&index| index + 1 < items.len());
            let up_clicked = ui.add_enabled(up.is_some(), Button::new(t(k::plugins::MOVE_UP))).clicked();
            let down_clicked = ui.add_enabled(down.is_some(), Button::new(t(k::plugins::MOVE_DOWN))).clicked();
            let remove = ui.add_enabled(self.selected.is_some(), Button::new(t(k::mod_menu::REMOVE))).clicked();

            if let Some(index) = up.filter(|_| up_clicked) {
                items.swap(index, index - 1);
                self.selected = Some(index - 1);
            } else if let Some(index) = down.filter(|_| down_clicked) {
                items.swap(index, index + 1);
                self.selected = Some(index + 1);
            } else if let Some(index) = self.selected.filter(|_| remove) {
                items.remove(index);
                self.selected = index.checked_sub(1).or_else(|| (!items.is_empty()).then_some(0));
            } else {
                return false;
            }
            true
        })
        .inner
    }

    fn catalog(&mut self, ui: &mut Ui, items: &mut Vec<String>, actions: &[(String, String)]) -> bool {
        widgets::section_label(ui, t(k::mod_menu::COMMANDS));
        widgets::search_field(ui, &mut self.search, t(k::common::FILTER), ui.available_width());
        let filter = self.search.trim().to_lowercase();

        ScrollArea::vertical()
            .id_salt("commands")
            .max_height(250.0)
            .min_scrolled_height(250.0)
            .show(ui, |ui| {
                for key in self.menu.catalog(actions) {
                    let title = self.menu.item_title(&key, actions);
                    if !title.to_lowercase().contains(&filter) {
                        continue;
                    }

                    let divider = self.menu.command(&key) == Some(Command::Divider);
                    let available = divider || !items.contains(&key);
                    let label = format!("+ {title}");
                    if ui.add_enabled(available, Button::new(label).ghost()).clicked() {
                        let index = self.selected.map_or(items.len(), |index| index + 1);
                        items.insert(index, key);
                        self.selected = Some(index);
                        return true;
                    }
                }
                false
            })
            .inner
    }
}
