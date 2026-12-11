//! The left pane, as in MO2: the profile and the active count above the mod list, the filter
//! below it.

use egui::{Align, Layout, RichText, Ui, vec2};
use egui_glass::{Button, Palette, widgets};
use moon_grid::can_drag;
use moon_i18n::t;

use moon_core::{AppHome, BackupKind, Session};

use crate::{
    app::{Action, App, Manage},
    ui::icons::{self, Icon},
};

/// Height of the filter row under the grid.
const FILTER_H: f32 = 32.0;

impl App {
    pub(super) fn mod_pane(&mut self, ui: &mut Ui) {
        let p = Palette::get(&self.ctx);
        let Some(session) = &self.session else { return };
        ui.horizontal(|ui| {
            ui.label(t("ui.profile"));
            // Profile names are read when the instance opens, not every frame.
            let current = session.profile.name.as_str();
            // Room for the buttons after the combo and the active counter on the right.
            let width = (ui.available_width() - 290.0).clamp(140.0, 520.0);
            egui::ComboBox::from_id_salt("profile").selected_text(current).width(width).show_ui(ui, |ui| {
                for profile in &self.profiles {
                    if ui.selectable_label(profile == current, profile).clicked() && profile != current {
                        self.actions.push(Action::SwitchProfile(profile.clone()));
                    }
                }
            });
            if ui.add(icons::small(Icon::Profiles)).on_hover_text(t("ui.manage_profiles")).clicked() {
                self.actions.push(Action::Open(crate::ui::dialogs::Dialog::Profiles { selected: None, options: None }));
            }
            // MO2's buttons between the profile and the counter: list options, open folder,
            // restore backup, create backup.
            icons::menu(ui, Icon::Menu, t("ui.list_options"), |ui| list_options(ui, session, &mut self.actions));
            icons::menu(ui, Icon::Folder, t("ui.open_folder"), |ui| {
                open_folders(ui, session, &self.home, &mut self.actions);
            });
            if ui.add(icons::small(Icon::Restore)).on_hover_text(t("ui.restore_a_mod_list_backup")).clicked() {
                self.actions.push(Action::Backups(BackupKind::Mods));
            }
            if ui.add(icons::small(Icon::Save)).on_hover_text(t("ui.back_up_the_mod_list")).clicked() {
                self.actions.push(Action::Manage(Manage::Backup(BackupKind::Mods)));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let active = session.mods().active_layers().count();
                ui.label(RichText::new(active.to_string()).size(20.0).monospace().color(p.text));
                ui.label(RichText::new(t("ui.active")).color(p.text2));
            });
        });
        ui.add_space(4.0);

        let grid_h = (ui.available_height() - FILTER_H).max(60.0);
        ui.allocate_ui(vec2(ui.available_width(), grid_h), |ui| self.grid(ui));

        ui.horizontal(|ui| {
            let view = &mut self.settings.view;
            widgets::search_field(ui, &mut view.filter, t("ui.filter"), (ui.available_width() - 140.0).max(120.0));
            if !can_drag(view)
                && ui
                    .add(Button::new(t("ui.unlock_order")).icon(Icon::Lock.image(), vec2(14.0, 14.0)).small())
                    .on_hover_text(t("ui.clear_the_filter_and_sort_by_priority_to_drag_ro"))
                    .clicked()
            {
                view.reset_order();
            }
        });
    }
}

/// A menu entry that queues an action.
fn entry(ui: &mut Ui, actions: &mut Vec<Action>, label: &str, action: Action) {
    if ui.add(egui_glass::MenuItem::new(label)).clicked() {
        actions.push(action);
        ui.close();
    }
}

/// MO2's list options menu (its wrench button): the row menu's "All mods", and backups.
fn list_options(ui: &mut Ui, session: &Session, actions: &mut Vec<Action>) {
    crate::ui::mod_menu::all_mods(ui, session, None, actions);
    ui.separator();
    entry(ui, actions, t("ui.create_backup"), Action::Manage(Manage::Backup(BackupKind::Mods)));
    entry(ui, actions, t("ui.restore_backup"), Action::Backups(BackupKind::Mods));
}

/// MO2's open folder menu: every directory the instance uses.
fn open_folders(ui: &mut Ui, session: &Session, home: &AppHome, actions: &mut Vec<Action>) {
    let instance = &session.instance;
    let mut open = |label: &str, path: std::path::PathBuf| {
        let exists = path.is_dir();
        let response =
            ui.add_enabled(exists, egui_glass::MenuItem::new(label)).on_hover_text(path.display().to_string());
        if response.clicked() {
            actions.push(Action::Manage(Manage::OpenPath(path)));
            ui.close();
        }
    };
    open(t("ui.game_folder"), instance.config.game_dir.clone());
    open(t("ui.game_data_folder"), instance.target_dir());
    // Bethesda games keep their INIs and saves in Documents/My Games/<name>.
    if let (Some(rules), Some(docs)) = (&instance.game.plugins, moon_core::instance::documents_dir()) {
        open(t("ui.my_games_folder"), docs.join("My Games").join(&rules.appdata));
    }
    open(t("ui.instance_folder"), instance.config.base(instance.dir()));
    open(t("ui.mods_folder"), instance.mods_dir());
    open(t("ui.profile_folder"), instance.profiles_dir().join(&session.profile.name));
    open(t("ui.downloads_folder"), instance.downloads_dir());
    open(t("ui.overwrite_folder"), instance.overwrite_dir());
    open("moon_vfs home folder", home.root().to_path_buf());
}
