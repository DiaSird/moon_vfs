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
            ui.label("Profile");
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
            if ui.add(icons::small(Icon::Profiles)).on_hover_text("Manage profiles").clicked() {
                self.actions.push(Action::Open(crate::ui::dialogs::Dialog::Profiles { selected: None, options: None }));
            }
            // MO2's buttons between the profile and the counter: list options, open folder,
            // restore backup, create backup.
            let downloads = session.instance.downloads_dir();
            icons::menu(ui, Icon::Menu, "List options", |ui| {
                list_options(ui, &mut self.actions, &mut self.pending_requests, &downloads);
            });
            icons::menu(ui, Icon::Folder, "Open folder", |ui| open_folders(ui, session, &self.home, &mut self.actions));
            if ui.add(icons::small(Icon::Restore)).on_hover_text("Restore a mod list backup").clicked() {
                self.actions.push(Action::Backups(BackupKind::Mods));
            }
            if ui.add(icons::small(Icon::Save)).on_hover_text("Back up the mod list").clicked() {
                self.actions.push(Action::Manage(Manage::Backup(BackupKind::Mods)));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let active = session.mods().active_layers().count();
                ui.label(RichText::new(active.to_string()).size(20.0).monospace().color(p.text));
                ui.label(RichText::new("Active:").color(p.text2));
            });
        });
        ui.add_space(4.0);

        let grid_h = (ui.available_height() - FILTER_H).max(60.0);
        ui.allocate_ui(vec2(ui.available_width(), grid_h), |ui| self.grid(ui));

        ui.horizontal(|ui| {
            let view = &mut self.settings.view;
            widgets::search_field(ui, &mut view.filter, "Filter", (ui.available_width() - 140.0).max(120.0));
            if !can_drag(view)
                && ui
                    .add(Button::new("Unlock order").icon(Icon::Lock.image(), vec2(14.0, 14.0)).small())
                    .on_hover_text("Clear the filter and sort by priority to drag rows")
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

/// MO2's list options menu (its wrench button).
fn list_options(
    ui: &mut Ui,
    actions: &mut Vec<Action>,
    requests: &mut Vec<moon_plugin::Request>,
    downloads: &std::path::Path,
) {
    use crate::ui::dialogs::{Dialog, Then};
    if ui.add(egui_glass::MenuItem::new("Install mod…")).clicked() {
        ui.close();
        let dialog = rfd::FileDialog::new().add_filter("Archives", &["zip", "7z", "rar"]);
        let dialog = if downloads.is_dir() { dialog.set_directory(downloads) } else { dialog };
        if let Some(file) = dialog.pick_file() {
            requests.push(moon_plugin::Request::Install(file));
        }
    }
    for (label, title, then) in [
        (t("menu.tools.new_mod"), t("dialog.new_mod"), Then::NewMod(None)),
        (t("menu.tools.new_separator"), t("dialog.new_separator"), Then::NewSeparator(None)),
    ] {
        entry(ui, actions, label, Action::Open(Dialog::Prompt { title, text: String::new(), then }));
    }
    ui.separator();
    entry(ui, actions, "Expand all separators", Action::Manage(Manage::SetAllCollapsed(false)));
    entry(ui, actions, "Collapse all separators", Action::Manage(Manage::SetAllCollapsed(true)));
    ui.separator();
    entry(ui, actions, "Enable all visible", Action::Manage(Manage::SetAllVisible(true)));
    entry(ui, actions, "Disable all visible", Action::Manage(Manage::SetAllVisible(false)));
    ui.separator();
    entry(ui, actions, "Create backup", Action::Manage(Manage::Backup(BackupKind::Mods)));
    entry(ui, actions, "Restore backup…", Action::Backups(BackupKind::Mods));
    ui.separator();
    entry(ui, actions, "Refresh", Action::Rescan);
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
    open("Game folder", instance.config.game_dir.clone());
    open("Game data folder", instance.target_dir());
    // Bethesda games keep their INIs and saves in Documents/My Games/<name>.
    if let (Some(rules), Some(docs)) = (&instance.game.plugins, moon_core::instance::documents_dir()) {
        open("My Games folder", docs.join("My Games").join(&rules.appdata));
    }
    open("Instance folder", instance.config.base(instance.dir()));
    open("Mods folder", instance.mods_dir());
    open("Profile folder", instance.profiles_dir().join(&session.profile.name));
    open("Downloads folder", instance.downloads_dir());
    open("Overwrite folder", instance.overwrite_dir());
    open("moon_vfs home folder", home.root().to_path_buf());
}
