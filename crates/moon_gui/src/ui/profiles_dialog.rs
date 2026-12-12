//! The profile manager (MO2's profiles dialog): create, copy, rename, delete, and the
//! selected profile's options.

use egui::{RichText, Ui};
use egui_glass::{Button, Palette, Switch, widgets};
use moon_core::{Session, instance::ProfileSettings};
use moon_i18n::{k, t, tf};

/// One width for the action buttons, so they line up.
const WIDE: egui::Vec2 = egui::vec2(110.0, 0.0);

use super::dialogs::{Dialog, Outcome, Then};
use crate::app::{Action, Manage};

/// The profile list with its actions, and the options of the selected profile (MO2's
/// profile dialog). Returns the outcome and options the user changed.
pub(super) fn ui(
    ui: &mut Ui,
    names: &[String],
    selected: &mut Option<String>,
    options: &mut Option<(String, ProfileSettings)>,
    session: Option<&Session>,
    actions: &mut Vec<Action>,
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
            widgets::section_label(ui, t(k::profiles::PROFILES));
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
            if ui.add(Button::new(t(k::profiles::CREATE)).min_size(WIDE)).clicked() {
                outcome = prompt(t(k::profiles::NEW_PROFILE), String::new(), Then::NewProfile);
            }
            let Some(name) = selected.clone() else {
                ui.label(RichText::new(t(k::profiles::SELECT_A_PROFILE)).color(p.text3));
                return;
            };
            if ui.add(Button::new(t(k::profiles::COPY)).min_size(WIDE)).clicked() {
                outcome = prompt(
                    t(k::profiles::COPY_PROFILE),
                    tf(k::profiles::COPY_NAME, &[("name", &name)]),
                    Then::CopyProfile(name.clone()),
                );
            }
            if ui.add(Button::new(t(k::profiles::RENAME)).min_size(WIDE)).clicked() {
                outcome = prompt(t(k::profiles::RENAME_PROFILE), name.clone(), Then::RenameProfile(name.clone()));
            }
            if ui.add(Button::new(t(k::profiles::DELETE_2)).danger().min_size(WIDE)).clicked() {
                outcome = Outcome::Open(Dialog::Confirm {
                    title: t(k::profiles::DELETE_PROFILE),
                    message: tf(k::profiles::DELETE_PROFILE_Q, &[("name", &name)]),
                    then: Manage::RemoveProfile(name.clone()),
                });
            }
            let Some(session) = session else { return };
            // Only the order of the selected profile, into the open one; checks stay.
            let other = name != session.profile.name;
            let response = ui
                .add_enabled(other, Button::new(t(k::profiles::USE_ITS_ORDER)).min_size(WIDE))
                .on_hover_text(tf(k::profiles::USE_ITS_ORDER_HINT, &[("name", &name)]))
                .on_disabled_hover_text(t(k::profiles::USE_ITS_ORDER_OPEN));
            if response.clicked() {
                actions.push(Action::Manage(Manage::OrderLike(name.clone())));
            }
            if options.as_ref().is_none_or(|(n, _)| *n != name) {
                *options = Some((name.clone(), session.instance.profile_settings(&name).unwrap_or_default()));
            }
            let Some((_, settings)) = options.as_mut() else { return };
            ui.add_space(10.0);
            widgets::section_label(ui, t(k::common::OPTIONS));
            let mut edited = false;
            edited |= ui
                .add(Switch::new(&mut settings.local_inis, t(k::profiles::PROFILE_SPECIFIC_GAME_INI_FILES)))
                .on_hover_text(t(k::profiles::THE_GAME_READS_THE_INIS_IN_THE_PROFILE_FOLDER_IN))
                .changed();
            edited |= ui
                .add(Switch::new(&mut settings.local_saves, t(k::profiles::PROFILE_SPECIFIC_SAVE_GAMES)))
                .on_hover_text(t(k::profiles::THE_GAME_SAVES_INTO_PROFILE_SAVES_USVFS))
                .changed();
            edited |= ui
                .add(Switch::new(&mut settings.archive_invalidation, t(k::profiles::AUTOMATIC_ARCHIVE_INVALIDATION)))
                .changed();
            edited |= ui
                .add(Switch::new(&mut settings.sync_order, t(k::profiles::SYNC_ORDER)))
                .on_hover_text(t(k::profiles::SYNC_ORDER_HINT))
                .changed();
            if edited {
                changed = Some((name.clone(), settings.clone()));
            }
        });
    });
    (outcome, changed)
}
