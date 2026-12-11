//! The profile manager (MO2's profiles dialog): create, copy, rename, delete, and the
//! selected profile's options.

use egui::{RichText, Ui};
use egui_glass::{Button, Palette, Switch, widgets};
use moon_core::{Session, instance::ProfileSettings};
use moon_i18n::t;

/// One width for the action buttons, so they line up.
const WIDE: egui::Vec2 = egui::vec2(110.0, 0.0);

use super::dialogs::{Dialog, Outcome, Then};
use crate::app::Manage;

/// The profile list with its actions, and the options of the selected profile (MO2's
/// profile dialog). Returns the outcome and options the user changed.
pub(super) fn ui(
    ui: &mut Ui,
    names: &[String],
    selected: &mut Option<String>,
    options: &mut Option<(String, ProfileSettings)>,
    session: Option<&Session>,
) -> (Outcome, Option<(String, ProfileSettings)>) {
    let mut changed = None;
    // Opened without a choice: the open profile, as MO2 does.
    if selected.is_none() {
        *selected = session.map(|s| s.profile.name.clone());
    }
    let p = Palette::get(ui.ctx());
    let mut outcome = Outcome::Stay;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(240.0);
            widgets::section_label(ui, t("ui.profiles"));
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for name in names {
                    let on = selected.as_deref() == Some(name.as_str());
                    if widgets::nav_item(ui, on, name, "", None).clicked() {
                        *selected = Some(name.clone());
                    }
                }
            });
        });
        ui.vertical(|ui| {
            let prompt = |title, text: String, then| Outcome::Open(Dialog::Prompt { title, text, then });
            if ui.add(Button::new(t("ui.create")).min_size(WIDE)).clicked() {
                outcome = prompt("New profile", String::new(), Then::NewProfile);
            }
            let Some(name) = selected.clone() else {
                ui.label(RichText::new(t("ui.select_a_profile")).color(p.text3));
                return;
            };
            if ui.add(Button::new(t("ui.copy")).min_size(WIDE)).clicked() {
                outcome = prompt("Copy profile", format!("{name} copy"), Then::CopyProfile(name.clone()));
            }
            if ui.add(Button::new(t("ui.rename")).min_size(WIDE)).clicked() {
                outcome = prompt("Rename profile", name.clone(), Then::RenameProfile(name.clone()));
            }
            if ui.add(Button::new(t("ui.delete_2")).danger().min_size(WIDE)).clicked() {
                outcome = Outcome::Open(Dialog::Confirm {
                    title: t("ui.delete_profile"),
                    message: format!("Delete profile `{name}`? Its mod order is lost (mods are kept)."),
                    then: Manage::RemoveProfile(name.clone()),
                });
            }
            let Some(session) = session else { return };
            if options.as_ref().is_none_or(|(n, _)| *n != name) {
                *options = Some((name.clone(), session.instance.profile_settings(&name).unwrap_or_default()));
            }
            let Some((_, settings)) = options.as_mut() else { return };
            ui.add_space(10.0);
            widgets::section_label(ui, t("ui.options"));
            let mut edited = false;
            edited |= ui
                .add(Switch::new(&mut settings.local_inis, t("ui.profile_specific_game_ini_files")))
                .on_hover_text(t("ui.the_game_reads_the_inis_in_the_profile_folder_in"))
                .changed();
            edited |= ui
                .add(Switch::new(&mut settings.local_saves, t("ui.profile_specific_save_games")))
                .on_hover_text(t("ui.the_game_saves_into_profile_saves_usvfs"))
                .changed();
            edited |= ui
                .add(Switch::new(&mut settings.archive_invalidation, t("ui.automatic_archive_invalidation")))
                .changed();
            if edited {
                changed = Some((name.clone(), settings.clone()));
            }
        });
    });
    (outcome, changed)
}
