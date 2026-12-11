//! Small modal dialogs: a name prompt, a confirmation, and the profile manager.
//!
//! A dialog only collects input; on OK it pushes the [`Manage`] request it was opened for.

use egui::{Key, RichText, Ui};
use egui_glass::{Button, Palette, widgets};
use moon_core::{ModId, Side};

use crate::app::{Action, App, Manage, SendTo};

#[derive(Debug, Clone)]
pub(crate) enum Dialog {
    /// Ask for a name, then run `then` with it.
    Prompt {
        title: &'static str,
        text: String,
        then: Then,
    },
    /// Ask before doing something that cannot be undone from inside the app.
    Confirm {
        title: &'static str,
        message: String,
        then: Manage,
    },
    Profiles {
        selected: Option<String>,
    },
    /// Pick a backup of the mod list or load order to restore or delete.
    Backups {
        kind: moon_core::BackupKind,
        keys: Vec<String>,
        selected: Option<usize>,
    },
    /// Install an archive: the name (guessed from the file name) can be edited.
    Install {
        archive: std::path::PathBuf,
        guess: moon_core::install::Guess,
        exists: bool,
        replace: bool,
    },
}

/// What a name prompt does with the name.
#[derive(Debug, Clone)]
pub(crate) enum Then {
    NewMod(Option<(ModId, Side)>),
    NewSeparator(Option<(ModId, Side)>),
    Rename(ModId),
    NewProfile,
    CopyProfile(String),
    RenameProfile(String),
    /// Move mods to the priority typed in.
    Priority(Vec<ModId>),
}

impl Then {
    fn request(self, name: String) -> Manage {
        match self {
            Self::NewMod(near) => Manage::CreateMod { name, near, separator: false },
            Self::NewSeparator(near) => Manage::CreateMod { name, near, separator: true },
            Self::Rename(id) => Manage::Rename(id, name),
            Self::NewProfile => Manage::CreateProfile(name),
            Self::CopyProfile(from) => Manage::CopyProfile(from, name),
            Self::RenameProfile(from) => Manage::RenameProfile(from, name),
            // Not a number: to the bottom, where MO2 also clamps large values.
            Self::Priority(ids) => Manage::SendTo(ids, SendTo::Priority(name.parse().unwrap_or(usize::MAX))),
        }
    }
}

/// What the dialog asks for after this frame.
enum Outcome {
    Stay,
    Close,
    /// OK pressed: run what the prompt or confirmation was opened for.
    Ok,
    /// Replace this dialog with another (the profile manager opening a prompt).
    Open(Dialog),
}

impl App {
    pub(super) fn dialog_window(&mut self) {
        let Some(mut dialog) = self.dialog.take() else { return };
        let mut open = true;
        let title = match &dialog {
            Dialog::Prompt { title, .. } | Dialog::Confirm { title, .. } => *title,
            Dialog::Profiles { .. } => "Profiles",
            Dialog::Install { .. } => "Install mod",
            Dialog::Backups { kind: moon_core::BackupKind::Mods, .. } => "Mod list backups",
            Dialog::Backups { .. } => "Load order backups",
        };
        let mut outcome = Outcome::Stay;
        egui::Window::new(title)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .open(&mut open)
            .show(&self.ctx, |ui| {
                outcome = match &mut dialog {
                    Dialog::Prompt { text, .. } => prompt(ui, text),
                    Dialog::Confirm { message, .. } => confirm(ui, message),
                    Dialog::Profiles { selected } => profiles(ui, &self.profiles, selected),
                    Dialog::Install { archive, guess, exists, replace } => {
                        install(ui, archive, guess, *exists, replace)
                    }
                    Dialog::Backups { kind, keys, selected } => match super::backups::ui(ui, *kind, keys, selected) {
                        super::backups::Picked::None => Outcome::Stay,
                        super::backups::Picked::Close => Outcome::Close,
                        super::backups::Picked::Run(request) => {
                            self.actions.push(Action::Manage(request));
                            Outcome::Close
                        }
                    },
                };
            });
        match outcome {
            Outcome::Stay if open => self.dialog = Some(dialog),
            Outcome::Stay | Outcome::Close => {}
            Outcome::Open(next) => self.dialog = Some(next),
            Outcome::Ok => {
                let request = match dialog {
                    Dialog::Prompt { text, then, .. } => then.request(text.trim().to_owned()),
                    Dialog::Confirm { then, .. } => then,
                    Dialog::Profiles { .. } | Dialog::Backups { .. } => return,
                    Dialog::Install { archive, mut guess, replace, .. } => {
                        guess.name = guess.name.trim().to_owned();
                        self.actions.push(Action::Install(archive, guess, replace));
                        return;
                    }
                };
                self.actions.push(Action::Manage(request));
            }
        }
    }
}

fn prompt(ui: &mut Ui, text: &mut String) -> Outcome {
    let edit = ui.add(egui::TextEdit::singleline(text).desired_width(320.0));
    edit.request_focus();
    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    let mut outcome = buttons(ui, !text.trim().is_empty(), "OK");
    if enter && !text.trim().is_empty() {
        outcome = Outcome::Ok;
    }
    outcome
}

fn install(
    ui: &mut Ui,
    archive: &std::path::Path,
    guess: &mut moon_core::install::Guess,
    exists: bool,
    replace: &mut bool,
) -> Outcome {
    let p = Palette::get(ui.ctx());
    ui.label(RichText::new(archive.display().to_string()).small().color(p.text3));
    egui::Grid::new("install").num_columns(2).show(ui, |ui| {
        ui.label("Name");
        ui.add(egui::TextEdit::singleline(&mut guess.name).desired_width(320.0));
        ui.end_row();
        ui.label("Version");
        ui.add(egui::TextEdit::singleline(&mut guess.version));
        ui.end_row();
    });
    if exists {
        ui.add(egui_glass::Switch::new(replace, "Replace the installed mod of this name"));
    }
    let ok = !guess.name.trim().is_empty() && (!exists || *replace);
    buttons(ui, ok, "Install")
}

fn confirm(ui: &mut Ui, message: &str) -> Outcome {
    ui.label(message);
    ui.add_space(6.0);
    buttons(ui, true, "Yes")
}

fn buttons(ui: &mut Ui, can_ok: bool, ok_label: &str) -> Outcome {
    let mut outcome = Outcome::Stay;
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        if ui.add_enabled(can_ok, Button::new(ok_label).primary()).clicked() {
            outcome = Outcome::Ok;
        }
        if ui.add(Button::new("Cancel").ghost()).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
            outcome = Outcome::Close;
        }
    });
    outcome
}

fn profiles(ui: &mut Ui, names: &[String], selected: &mut Option<String>) -> Outcome {
    let p = Palette::get(ui.ctx());
    let mut outcome = Outcome::Stay;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(240.0);
            widgets::section_label(ui, "PROFILES");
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
            if ui.add(Button::new("Create…")).clicked() {
                outcome = prompt("New profile", String::new(), Then::NewProfile);
            }
            let Some(name) = selected.clone() else {
                ui.label(RichText::new("Select a profile").color(p.text3));
                return;
            };
            if ui.add(Button::new("Copy…")).clicked() {
                outcome = prompt("Copy profile", format!("{name} copy"), Then::CopyProfile(name.clone()));
            }
            if ui.add(Button::new("Rename…")).clicked() {
                outcome = prompt("Rename profile", name.clone(), Then::RenameProfile(name.clone()));
            }
            if ui.add(Button::new("Delete…").danger()).clicked() {
                outcome = Outcome::Open(Dialog::Confirm {
                    title: "Delete profile",
                    message: format!("Delete profile `{name}`? Its mod order is lost (mods are kept)."),
                    then: Manage::RemoveProfile(name.clone()),
                });
            }
        });
    });
    outcome
}
