//! The left pane, as in MO2: the profile and the active count above the mod list, the filter
//! below it.

use egui::{Align, Layout, RichText, Ui, vec2};
use egui_glass::{Button, Palette, widgets};
use moon_grid::can_drag;
use moon_i18n::{k, t, tf};

use moon_core::{AppHome, BackupKind, Session};

use crate::{
    app::{Action, App, Manage},
    ui::icons::{self, Icon},
};

/// Width of the conflict jump buttons (`▲ 2/5 ▼`) right of the filter.
const JUMP_W: f32 = 96.0;
/// Height of the filter row under the grid.
const FILTER_H: f32 = 32.0;

impl App {
    pub(super) fn mod_pane(&mut self, ui: &mut Ui) {
        let p = Palette::get(&self.ctx);
        let Some(session) = &self.session else { return };
        ui.horizontal(|ui| {
            ui.label(t(k::mods::PROFILE));
            // Profile names are read when the instance opens, not every frame.
            let current = session.profile.name.as_str();
            // Room for the buttons after the combo and the active counter on the right.
            let width = (ui.available_width() - 370.0).clamp(80.0, 520.0);
            egui::ComboBox::from_id_salt("profile").selected_text(current).width(width).show_ui(ui, |ui| {
                for profile in &self.profiles {
                    if ui.selectable_label(profile == current, profile).clicked() && profile != current {
                        self.actions.push(Action::SwitchProfile(profile.clone()));
                    }
                }
            });
            if ui.add(icons::small(Icon::Profiles)).on_hover_text(t(k::mods::MANAGE_PROFILES)).clicked() {
                self.actions.push(Action::Open(crate::ui::dialogs::Dialog::Profiles { selected: None, options: None }));
            }
            // MO2's buttons between the profile and the counter: list options, open folder,
            // restore backup, create backup.
            icons::menu(ui, Icon::Menu, t(k::mods::LIST_OPTIONS), |ui| list_options(ui, session, &mut self.actions));
            icons::menu(ui, Icon::Folder, t(k::common::OPEN_FOLDER), |ui| {
                open_folders(ui, session, &self.home, &mut self.actions);
            });
            if ui.add(icons::small(Icon::Restore)).on_hover_text(t(k::mods::RESTORE_A_MOD_LIST_BACKUP)).clicked() {
                self.actions.push(Action::Backups(BackupKind::Mods));
            }
            if ui.add(icons::small(Icon::Save)).on_hover_text(t(k::mods::BACK_UP_THE_MOD_LIST)).clicked() {
                self.actions.push(Action::Manage(Manage::Backup(BackupKind::Mods)));
            }
            if ui
                .add(icons::small(Icon::Export))
                .on_hover_ui(egui_glass::frost::tooltip_contents(|ui| {
                    ui.label(super::mod_menu::Command::Export.tooltip());
                }))
                .clicked()
            {
                super::mod_menu::export_csv(session, &mut self.actions);
            }
            if ui
                .add_enabled(!session.instance.game.nexus_domain.is_empty(), icons::small(Icon::Refresh))
                .on_hover_ui(egui_glass::frost::tooltip_contents(|ui| {
                    ui.label(super::mod_menu::Command::CheckUpdates.tooltip());
                }))
                .clicked()
            {
                self.actions.push(Action::CheckUpdates(None));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let active = session.mods().active_layers().count();
                ui.label(RichText::new(active.to_string()).size(20.0).monospace().color(p.text));
                ui.label(RichText::new(t(k::mods::ACTIVE)).color(p.text2));
            });
        });
        ui.add_space(4.0);

        let grid_h = (ui.available_height() - FILTER_H - super::overwrite_row::ROW_H).max(60.0);
        ui.allocate_ui(vec2(ui.available_width(), grid_h), |ui| self.grid(ui));
        if let Some(session) = &self.session {
            let tint = self.rows.overwrite_tint(&p);
            super::overwrite_row::overwrite_row(ui, session, self.overwrite_selected, tint, &mut self.actions);
        }

        ui.horizontal(|ui| {
            let view = &mut self.settings.view;
            widgets::search_field(
                ui,
                &mut view.filter,
                t(k::common::FILTER),
                // Room for the unlock and the conflict jump buttons.
                (ui.available_width() - 220.0).max(120.0),
            );
            if !can_drag(view)
                && ui
                    .add(Button::new(t(k::mods::UNLOCK_ORDER)).icon(Icon::Lock.image(), vec2(14.0, 14.0)).small())
                    .on_hover_text(t(k::mods::CLEAR_THE_FILTER_AND_SORT_BY_PRIORITY_TO_DRAG_RO))
                    .clicked()
            {
                view.reset_order();
            }
            // Right-aligned by hand: a right-to-left layout would mirror ▲ and ▼.
            ui.add_space((ui.available_width() - JUMP_W).max(0.0));
            self.rows.conflict_jump(ui);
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
    entry(ui, actions, t(k::mods::CREATE_BACKUP), Action::Manage(Manage::Backup(BackupKind::Mods)));
    entry(ui, actions, t(k::mods::RESTORE_BACKUP), Action::Backups(BackupKind::Mods));
    ui.separator();
    let others: Vec<String> = session.instance.profile_names().unwrap_or_default();
    let others: Vec<String> = others.into_iter().filter(|n| *n != session.profile.name).collect();
    ui.add_enabled_ui(!others.is_empty(), |ui| {
        ui.menu_button(t(k::mods::ORDER_LIKE_PROFILE), |ui| {
            for name in others {
                let response = ui.add(egui_glass::MenuItem::new(&name));
                if response.on_hover_text(t(k::mods::ORDER_LIKE_PROFILE_HINT)).clicked() {
                    actions.push(Action::Manage(Manage::OrderLike(name)));
                    ui.close();
                }
            }
        });
    });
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
    open(t(k::common::GAME_FOLDER), instance.config.game_dir.clone());
    open(t(k::mods::GAME_DATA_FOLDER), instance.target_dir());
    // Bethesda games keep their INIs and saves in Documents/My Games/<name>.
    if let (Some(rules), Some(docs)) = (&instance.game.plugins, moon_core::instance::documents_dir()) {
        open(t(k::mods::MY_GAMES_FOLDER), docs.join("My Games").join(&rules.appdata));
    }
    open(t(k::mods::INSTANCE_FOLDER), instance.config.base(instance.dir()));
    open(t(k::mods::MODS_FOLDER), instance.mods_dir());
    open(t(k::mods::PROFILE_FOLDER), instance.profiles_dir().join(&session.profile.name));
    open(t(k::mods::DOWNLOADS_FOLDER), instance.downloads_dir());
    open(t(k::mods::OVERWRITE_FOLDER), instance.overwrite_dir());
    open(&tf(k::mods::HOME_FOLDER, &[("app", crate::APP_NAME)]), home.root().to_path_buf());
}
