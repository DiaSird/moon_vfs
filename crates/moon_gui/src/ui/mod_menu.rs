//! The mod list's menus, laid out like MO2's: the row context menu (mod, separator, foreign
//! content each get theirs) and the "All mods" menu it shares with the list options button.

use egui::{Sense, Ui};
use egui_glass::MenuItem;
use moon_core::{ModId, ModKind, Session, Side};
use moon_grid::Selection;
use moon_i18n::{t, tf};

use crate::{
    app::{Action, Manage, ModTool, SendTo},
    ui::dialogs::{Dialog, Then},
};

/// Separator colors offered in the menu (MO2 lets any color be picked; these cover the usual
/// "group by kind" uses and look right on the glass themes).
const SEPARATOR_COLORS: [[u8; 3]; 8] = [
    [0xff, 0xf5, 0x7a],
    [0xf0, 0xa0, 0x40],
    [0xe0, 0x5a, 0x5a],
    [0xc0, 0x6e, 0xd8],
    [0x5a, 0x8e, 0xe8],
    [0x4c, 0xb8, 0xc4],
    [0x5c, 0xc0, 0x6c],
    [0xe8, 0xe8, 0xe8],
];

/// A menu entry that queues an action.
fn act(ui: &mut Ui, out: &mut Vec<Action>, label: &str, action: Action) {
    if ui.add(MenuItem::new(label)).clicked() {
        out.push(action);
        ui.close();
    }
}

fn prompt(title: &'static str, text: String, then: Then) -> Action {
    Action::Open(Dialog::Prompt { title, text, then })
}

/// MO2's "All mods" menu (also its list options button). `near`: the row it was opened on,
/// where new mods go (above it); `None` for the list as a whole.
pub(crate) fn all_mods(ui: &mut Ui, session: &Session, near: Option<ModId>, out: &mut Vec<Action>) {
    if ui
        .add(MenuItem::new(if near.is_some() { t("ui.install_mod_above") } else { t("ui.install_mod_ellipsis") }))
        .clicked()
    {
        ui.close();
        let downloads = session.instance.downloads_dir();
        let dialog = rfd::FileDialog::new().add_filter(t("ui.archives"), &["zip", "7z", "rar"]);
        let dialog = if downloads.is_dir() { dialog.set_directory(downloads) } else { dialog };
        if let Some(file) = dialog.pick_file() {
            out.push(Action::ModTool(
                near.map_or(ModTool::Install(file.clone()), |id| ModTool::InstallAbove(file, id)),
            ));
        }
    }
    let place = near.map(|id| (id, Side::Before));
    let (mod_label, sep_label) = if near.is_some() {
        (t("ui.create_empty_mod_above"), t("ui.create_separator_above"))
    } else {
        (t("menu.tools.new_mod"), t("menu.tools.new_separator"))
    };
    act(ui, out, mod_label, prompt(t("dialog.new_mod"), String::new(), Then::NewMod(place)));
    act(ui, out, sep_label, prompt(t("dialog.new_separator"), String::new(), Then::NewSeparator(place)));
    ui.separator();
    act(ui, out, t("ui.collapse_all"), Action::Manage(Manage::SetAllCollapsed(true)));
    act(ui, out, t("ui.expand_all"), Action::Manage(Manage::SetAllCollapsed(false)));
    ui.separator();
    act(ui, out, t("ui.enable_all_visible"), Action::Manage(Manage::SetAllVisible(true)));
    act(ui, out, t("ui.disable_all_visible"), Action::Manage(Manage::SetAllVisible(false)));
    ui.separator();
    act(ui, out, t("ui.refresh"), Action::Rescan);
    if ui.add(MenuItem::new(t("ui.export_to_csv"))).clicked() {
        ui.close();
        let file = format!("{}.csv", session.profile.name);
        if let Some(path) = rfd::FileDialog::new().add_filter("CSV", &["csv"]).set_file_name(file).save_file() {
            out.push(Action::ModTool(ModTool::ExportCsv(path)));
        }
    }
}

/// The row's context menu. Acts on the selection when the row is part of it.
pub(crate) fn row(ui: &mut Ui, session: &Session, selection: &Selection, id: ModId) -> Option<Action> {
    let entry = session.mods().get(id)?;
    let ids = if selection.contains(id) { selection.ids().to_vec() } else { vec![id] };
    let mut out = Vec::new();
    ui.menu_button(t("ui.all_mods"), |ui| all_mods(ui, session, Some(id), &mut out));
    ui.separator();
    let open = Action::Manage(Manage::OpenPath(session.mod_dir(&entry.dir_name())));
    match entry.kind {
        ModKind::Regular => {
            act(ui, &mut out, t("ui.enable_selected"), Action::SetEnabled(ids.clone(), true));
            act(ui, &mut out, t("ui.disable_selected"), Action::SetEnabled(ids.clone(), false));
            ui.separator();
            send_to(ui, session, &ids, &mut out);
            ui.separator();
            act(ui, &mut out, t("ui.rename_mod"), prompt("Rename", entry.name.clone(), Then::Rename(id)));
            act(ui, &mut out, t("ui.reinstall_mod"), Action::ModTool(ModTool::Reinstall(id)));
            remove(ui, &ids, &entry.name, t("ui.remove_mod"), &mut out);
            act(ui, &mut out, t("ui.create_backup"), Action::ModTool(ModTool::Backup(id)));
            // Only offered when there is something to restore, as MO2 does.
            if ids.iter().any(|&m| session.files(m).is_some_and(|f| !f.hidden().is_empty())) {
                act(ui, &mut out, t("ui.restore_hidden_files"), Action::Manage(Manage::RestoreHidden(ids.clone())));
            }
            ui.separator();
            act(ui, &mut out, t("ui.open_in_explorer"), open);
            act(ui, &mut out, t("ui.information"), Action::ModInfo(id));
        }
        ModKind::Separator => {
            act(ui, &mut out, t("ui.collapse_all"), Action::Manage(Manage::SetAllCollapsed(true)));
            act(ui, &mut out, t("ui.collapse_others"), Action::ModTool(ModTool::CollapseOthers(id)));
            act(ui, &mut out, t("ui.expand_all"), Action::Manage(Manage::SetAllCollapsed(false)));
            ui.separator();
            act(ui, &mut out, t("ui.rename_separator"), prompt("Rename", entry.name.clone(), Then::Rename(id)));
            remove(ui, &ids, &entry.name, t("ui.remove_separator"), &mut out);
            ui.separator();
            send_to(ui, session, &ids, &mut out);
            ui.separator();
            ui.menu_button(t("ui.select_color"), |ui| colors(ui, id, &mut out));
            act(ui, &mut out, t("ui.reset_color"), Action::Manage(Manage::SetColor(id, None)));
        }
        // Not ours to edit (DLC, hand-installed files): it can only be moved and looked at.
        ModKind::Foreign => {
            send_to(ui, session, &ids, &mut out);
            ui.separator();
            act(ui, &mut out, t("ui.open_in_explorer"), open);
        }
    }
    out.pop()
}

fn remove(ui: &mut Ui, ids: &[ModId], name: &str, label: &str, out: &mut Vec<Action>) {
    let what = if ids.len() == 1 { format!("`{name}`") } else { tf("ui.n_mods", &[("n", &ids.len().to_string())]) };
    let confirm = Dialog::Confirm {
        title: t("ui.remove_mods"),
        message: tf("ui.move_to_bin_q", &[("what", &what)]),
        then: Manage::Remove(ids.to_vec()),
    };
    act(ui, out, label, Action::Open(confirm));
}

fn colors(ui: &mut Ui, id: ModId, out: &mut Vec<Action>) {
    ui.horizontal(|ui| {
        for rgb in SEPARATOR_COLORS {
            let [r, g, b] = rgb;
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(18.0, 18.0), Sense::click());
            ui.painter().rect_filled(rect, 4, egui::Color32::from_rgb(r, g, b));
            if resp.clicked() {
                out.push(Action::Manage(Manage::SetColor(id, Some(rgb))));
                ui.close();
            }
        }
    });
}

/// MO2's "Send to" submenu: top, bottom, a priority, a separator's group.
fn send_to(ui: &mut Ui, session: &Session, ids: &[ModId], out: &mut Vec<Action>) {
    ui.menu_button(t("ui.send_to"), |ui| {
        let send = |to| Action::Manage(Manage::SendTo(ids.to_vec(), to));
        act(ui, out, t("ui.top"), send(SendTo::Top));
        act(ui, out, t("ui.bottom"), send(SendTo::Bottom));
        let ask =
            Dialog::Prompt { title: t("ui.set_priority"), text: String::new(), then: Then::Priority(ids.to_vec()) };
        act(ui, out, t("ui.priority"), Action::Open(ask));
        ui.menu_button(t("ui.separator"), |ui| {
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for sep in session.mods().entries().iter().filter(|e| e.kind == ModKind::Separator) {
                    act(ui, out, &sep.name, send(SendTo::Separator(sep.id)));
                }
            });
        });
    });
}
