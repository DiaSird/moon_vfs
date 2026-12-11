//! The "restore backup" dialog of the mod list and the plugins tab: the backups of the
//! open profile, newest first, with restore and delete.

use egui::{RichText, ScrollArea, Ui};
use egui_glass::{Button, Palette};
use moon_core::{BackupKind, backup_label};
use moon_i18n::{k, t};

use crate::app::Manage;

/// What the dialog asks for after this frame.
pub(crate) enum Picked {
    None,
    Close,
    Run(Manage),
}

/// `keys`: read when the dialog opens (and after a delete), never per frame.
pub(crate) fn ui(ui: &mut Ui, kind: BackupKind, keys: &[String], selected: &mut Option<usize>) -> Picked {
    let p = Palette::get(ui.ctx());
    if keys.is_empty() {
        ui.label(RichText::new(t(k::backups::NO_BACKUPS_YET_CREATE_ONE_WITH_THE_SAVE_BUTTON)).color(p.text3));
    }
    ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
        for (i, key) in keys.iter().enumerate() {
            if ui.selectable_label(*selected == Some(i), backup_label(key)).clicked() {
                *selected = Some(i);
            }
        }
    });
    let key = selected.and_then(|i| keys.get(i));
    let mut picked = Picked::None;
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.add_enabled(key.is_some(), Button::new(t(k::backups::RESTORE)).primary()).clicked()
            && let Some(key) = key
        {
            picked = Picked::Run(Manage::RestoreBackup(kind, key.clone()));
        }
        if ui.add_enabled(key.is_some(), Button::new(t(k::backups::DELETE)).danger().ghost()).clicked()
            && let Some(key) = key
        {
            picked = Picked::Run(Manage::RemoveBackup(kind, key.clone()));
        }
        if ui.add(Button::new(t(k::backups::CLOSE)).ghost()).clicked() {
            picked = Picked::Close;
        }
    });
    picked
}
