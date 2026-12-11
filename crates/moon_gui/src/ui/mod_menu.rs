//! The mod list's menus, laid out like MO2's: the row context menu (mod, separator, foreign
//! content each get theirs) and the "All mods" menu it shares with the list options button.

use egui::Ui;
use egui_glass::MenuItem;
use moon_core::{ModId, ModKind, Session, Side};
use moon_grid::Selection;
use moon_i18n::{k, t, tf};

use crate::{
    app::{Action, Manage, ModTool, SendTo},
    ui::dialogs::{Dialog, Then},
};

/// A menu entry that queues an action.
fn act(ui: &mut Ui, out: &mut Vec<Action>, label: &str, action: Action) {
    if ui.add(MenuItem::new(label)).clicked() {
        out.push(action);
        ui.close();
    }
}

/// An archive to install, picked in the downloads directory.
fn pick_archive(session: &Session) -> Option<std::path::PathBuf> {
    pick_archive_in(&session.instance.downloads_dir())
}

/// An archive to install, the file dialog opening in `downloads` when it exists.
pub(crate) fn pick_archive_in(downloads: &std::path::Path) -> Option<std::path::PathBuf> {
    let dialog = rfd::FileDialog::new().add_filter(t(k::common::ARCHIVES), &["zip", "7z", "rar"]);
    let dialog = if downloads.is_dir() { dialog.set_directory(downloads) } else { dialog };
    dialog.pick_file()
}

fn prompt(title: &'static str, text: String, then: Then) -> Action {
    Action::Open(Dialog::Prompt { title, text, then })
}

/// MO2's "All mods" menu (also its list options button). `near`: the row it was opened on,
/// where new mods go (above it); `None` for the list as a whole.
pub(crate) fn all_mods(ui: &mut Ui, session: &Session, near: Option<ModId>, out: &mut Vec<Action>) {
    if ui
        .add(MenuItem::new(if near.is_some() {
            t(k::mods::INSTALL_MOD_ABOVE)
        } else {
            t(k::mods::INSTALL_MOD_ELLIPSIS)
        }))
        .clicked()
    {
        ui.close();
        if let Some(file) = pick_archive(session) {
            out.push(Action::ModTool(match near {
                Some(id) => ModTool::InstallNear(file, id, Side::Before),
                None => ModTool::Install(file),
            }));
        }
    }
    if let Some(id) = near
        && ui.add(MenuItem::new(t(k::mods::INSTALL_MOD_BELOW))).clicked()
    {
        ui.close();
        if let Some(file) = pick_archive(session) {
            out.push(Action::ModTool(ModTool::InstallNear(file, id, Side::After)));
        }
    }
    let place = near.map(|id| (id, Side::Before));
    let (mod_label, sep_label) = if near.is_some() {
        (t(k::mods::CREATE_EMPTY_MOD_ABOVE), t(k::mods::CREATE_SEPARATOR_ABOVE))
    } else {
        (t(k::menu::tools::NEW_MOD), t(k::menu::tools::NEW_SEPARATOR))
    };
    act(ui, out, mod_label, prompt(t(k::dialog::NEW_MOD), String::new(), Then::NewMod(place)));
    // On a row the row's menu has it at the top already (see `row`).
    if near.is_none() {
        act(ui, out, sep_label, prompt(t(k::dialog::NEW_SEPARATOR), String::new(), Then::NewSeparator(place)));
    }
    ui.separator();
    act(ui, out, t(k::mods::COLLAPSE_ALL), Action::Manage(Manage::SetAllCollapsed(true)));
    act(ui, out, t(k::mods::EXPAND_ALL), Action::Manage(Manage::SetAllCollapsed(false)));
    ui.separator();
    act(ui, out, t(k::mods::ENABLE_ALL_VISIBLE), Action::Manage(Manage::SetAllVisible(true)));
    act(ui, out, t(k::mods::DISABLE_ALL_VISIBLE), Action::Manage(Manage::SetAllVisible(false)));
    ui.separator();
    act(ui, out, t(k::common::REFRESH), Action::Rescan);
    // MO2 offers it without a Nexus account too; the action then says how to connect.
    if !session.instance.game.nexus_domain.is_empty() {
        act(ui, out, t(k::mods::CHECK_UPDATES), Action::CheckUpdates(None));
    }
    if ui.add(MenuItem::new(t(k::mods::EXPORT_TO_CSV))).clicked() {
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
    ui.menu_button(t(k::mods::ALL_MODS), |ui| all_mods(ui, session, Some(id), &mut out));
    // Used often while sorting a list: out of the submenu.
    let separator = prompt(t(k::dialog::NEW_SEPARATOR), String::new(), Then::NewSeparator(Some((id, Side::Before))));
    act(ui, &mut out, t(k::mods::CREATE_SEPARATOR_ABOVE), separator);
    ui.separator();
    let open = Action::Manage(Manage::OpenPath(session.mod_dir(&entry.dir_name())));
    match entry.kind {
        ModKind::Regular => {
            act(ui, &mut out, t(k::common::ENABLE_SELECTED), Action::SetEnabled(ids.clone(), true));
            act(ui, &mut out, t(k::common::DISABLE_SELECTED), Action::SetEnabled(ids.clone(), false));
            ui.separator();
            send_to(ui, session, &ids, &mut out);
            ui.separator();
            act(
                ui,
                &mut out,
                t(k::mods::RENAME_MOD),
                prompt(t(k::mods::RENAME_TITLE), entry.name.clone(), Then::Rename(id)),
            );
            act(ui, &mut out, t(k::mods::REINSTALL_MOD), Action::ModTool(ModTool::Reinstall(id)));
            remove(ui, &ids, &entry.name, t(k::mods::REMOVE_MOD), &mut out);
            act(ui, &mut out, t(k::mods::CREATE_BACKUP), Action::ModTool(ModTool::Backup(id)));
            // Only offered when there is something to restore, as MO2 does.
            if ids.iter().any(|&m| session.files(m).is_some_and(|f| !f.hidden().is_empty())) {
                act(ui, &mut out, t(k::mods::RESTORE_HIDDEN_FILES), Action::Manage(Manage::RestoreHidden(ids.clone())));
            }
            ui.separator();
            act(ui, &mut out, t(k::mods::OPEN_IN_EXPLORER), open);
            act(ui, &mut out, t(k::mods::INFORMATION), Action::ModInfo(id));
            let domain = &session.instance.game.nexus_domain;
            // MO2's "Force update check" for the selected mods: those with a Nexus id.
            if !domain.is_empty() && ids.iter().any(|&m| session.meta(m).is_some_and(|m| m.nexus_id.is_some())) {
                act(ui, &mut out, t(k::mods::CHECK_UPDATE_SELECTED), Action::CheckUpdates(Some(ids.clone())));
            }
            // MO2's "Visit web page" for a mod with its own page (not on Nexus).
            if let Some(url) = session.meta(id).and_then(|m| m.web_page())
                && ui.add(MenuItem::new(t(k::mods::VISIT_WEB_PAGE))).on_hover_text(url).clicked()
            {
                ui.close();
                let _ = open::that_detached(url);
            }
            if let Some(nexus_id) = session.meta(id).and_then(|m| m.nexus_id).filter(|_| !domain.is_empty()) {
                let url = format!("https://www.nexusmods.com/{domain}/mods/{nexus_id}");
                // The address on hover: a link should say where it goes before it is opened.
                if ui.add(MenuItem::new(t(k::mods::VISIT_ON_NEXUS))).on_hover_text(&url).clicked() {
                    ui.close();
                    let _ = open::that_detached(url);
                }
            }
            // MO2's "Query info": the archive it came from, found on Nexus by its MD5. Shown
            // only while that archive is in the downloads: without it there is nothing to hash.
            if !domain.is_empty() && crate::app::nexus_info::mod_archive(session, id).is_some() {
                act(ui, &mut out, t(k::nexus::QUERY_INFO), Action::QueryNexus(id));
            }
        }
        ModKind::Separator => {
            // "Inside": right after the separator, the top of its group.
            if ui.add(MenuItem::new(t(k::mods::INSTALL_MOD_INSIDE))).clicked() {
                ui.close();
                if let Some(file) = pick_archive(session) {
                    out.push(Action::ModTool(ModTool::InstallNear(file, id, Side::After)));
                }
            }
            let inside = Then::NewMod(Some((id, Side::After)));
            act(
                ui,
                &mut out,
                t(k::mods::CREATE_EMPTY_MOD_INSIDE),
                prompt(t(k::dialog::NEW_MOD), String::new(), inside),
            );
            ui.separator();
            act(ui, &mut out, t(k::mods::COLLAPSE_ALL), Action::Manage(Manage::SetAllCollapsed(true)));
            act(ui, &mut out, t(k::mods::COLLAPSE_OTHERS), Action::ModTool(ModTool::CollapseOthers(id)));
            act(ui, &mut out, t(k::mods::EXPAND_ALL), Action::Manage(Manage::SetAllCollapsed(false)));
            ui.separator();
            act(
                ui,
                &mut out,
                t(k::mods::RENAME_SEPARATOR),
                prompt(t(k::mods::RENAME_TITLE), entry.name.clone(), Then::Rename(id)),
            );
            remove(ui, &ids, &entry.name, t(k::mods::REMOVE_SEPARATOR), &mut out);
            ui.separator();
            send_to(ui, session, &ids, &mut out);
            ui.separator();
            let current = session.meta(id).and_then(|m| m.color);
            color_item(ui, id, current, &mut out);
            act(ui, &mut out, t(k::mods::RESET_COLOR), Action::Manage(Manage::SetColor(id, None)));
        }
        // Not ours to edit (DLC, hand-installed files): it can only be moved and looked at.
        ModKind::Foreign => {
            send_to(ui, session, &ids, &mut out);
            ui.separator();
            act(ui, &mut out, t(k::mods::OPEN_IN_EXPLORER), open);
        }
    }
    out.pop()
}

fn remove(ui: &mut Ui, ids: &[ModId], name: &str, label: &str, out: &mut Vec<Action>) {
    let what = if ids.len() == 1 { format!("`{name}`") } else { tf(k::mods::N_MODS, &[("n", &ids.len().to_string())]) };
    let confirm = Dialog::Confirm {
        title: t(k::mods::REMOVE_MODS),
        message: tf(k::mods::MOVE_TO_BIN_Q, &[("what", &what)]),
        then: Manage::Remove(ids.to_vec()),
    };
    act(ui, out, label, Action::Open(confirm));
}

/// A separator's colour before one is picked: MO2's default yellow.
const DEFAULT_COLOR: [u8; 3] = [0xff, 0xf5, 0x7a];

/// Where the picker keeps the colour being chosen, with the pass it was last shown in.
fn preview_key(id: ModId) -> egui::Id {
    egui::Id::unique(("separator_color", id))
}

/// The colour being picked for separator `id`, while its picker is open: the row shows it
/// at once, before OK writes it.
pub(crate) fn color_preview(ctx: &egui::Context, id: ModId) -> Option<[u8; 3]> {
    let (color, pass) = ctx.data(|d| d.get_temp::<(egui::Color32, u64)>(preview_key(id)))?;
    // Shown this pass or the last: a picker closed without OK leaves the saved colour.
    (ctx.cumulative_pass_nr().saturating_sub(pass) <= 1).then(|| [color.r(), color.g(), color.b()])
}

/// Show `color` on separator `id` for this pass and the next (the picker calls it each pass).
pub(crate) fn preview_color(ctx: &egui::Context, id: ModId, color: egui::Color32) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(preview_key(id), (color, pass)));
}

/// "Select color" with the current colour as a swatch; it opens the picker in a window of
/// its own (the menu closes: a picker inside a menu is cramped and closes on a stray click).
fn color_item(ui: &mut Ui, id: ModId, current: Option<[u8; 3]>, out: &mut Vec<Action>) {
    let [r, g, b] = current.unwrap_or(DEFAULT_COLOR);
    let color = egui::Color32::from_rgb(r, g, b);
    let response = ui.add(MenuItem::new(t(k::mods::SELECT_COLOR)));
    let swatch =
        egui::Rect::from_center_size(response.rect.right_center() - egui::vec2(18.0, 0.0), egui::vec2(22.0, 12.0));
    ui.painter().rect(
        swatch,
        3.0,
        color,
        egui::Stroke::new(1.0, egui::Color32::from_white_alpha(90)),
        egui::StrokeKind::Inside,
    );
    if response.clicked() {
        out.push(Action::Open(Dialog::Color { id, color }));
        ui.close();
    }
}

/// MO2's "Send to" submenu: top, bottom, a priority, a separator's group.
fn send_to(ui: &mut Ui, session: &Session, ids: &[ModId], out: &mut Vec<Action>) {
    // A multi-selection can be put in name order among itself.
    if ids.len() > 1 {
        ui.menu_button(t(k::mods::SORT_SELECTED), |ui| {
            let sort = |descending| Action::Manage(Manage::SortByName(ids.to_vec(), descending));
            act(ui, out, t(k::mods::SORT_ASCENDING), sort(false));
            act(ui, out, t(k::mods::SORT_DESCENDING), sort(true));
        });
    }
    ui.menu_button(t(k::common::SEND_TO), |ui| {
        let send = |to| Action::Manage(Manage::SendTo(ids.to_vec(), to));
        act(ui, out, t(k::common::TOP), send(SendTo::Top));
        act(ui, out, t(k::common::BOTTOM), send(SendTo::Bottom));
        // Offered only when there is a conflict to go to.
        if session.conflict_bounds(ids).is_some() {
            act(ui, out, t(k::mods::FIRST_CONFLICT), send(SendTo::FirstConflict));
            act(ui, out, t(k::mods::LAST_CONFLICT), send(SendTo::LastConflict));
        }
        let ask =
            Dialog::Prompt { title: t(k::mods::SET_PRIORITY), text: String::new(), then: Then::Priority(ids.to_vec()) };
        act(ui, out, t(k::mods::PRIORITY), Action::Open(ask));
        ui.menu_button(t(k::mods::SEPARATOR), |ui| {
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for sep in session.mods().entries().iter().filter(|e| e.kind == ModKind::Separator) {
                    act(ui, out, &sep.name, send(SendTo::Separator(sep.id)));
                }
            });
        });
    });
}
