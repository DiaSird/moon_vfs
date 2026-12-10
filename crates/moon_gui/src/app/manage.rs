//! Mod and profile management actions: what the context menu and the dialogs ask for.
//!
//! The model does the work (`Session`, `Instance`); this module reports the result and keeps
//! the GUI caches (rows, profile names) in step.

use std::path::PathBuf;

use moon_core::{ModId, Side};

use super::App;

/// A management request.
#[derive(Debug, Clone)]
pub(crate) enum Manage {
    CreateMod {
        name: String,
        near: Option<(ModId, Side)>,
        separator: bool,
    },
    Rename(ModId, String),
    Remove(Vec<ModId>),
    SetColor(ModId, Option<[u8; 3]>),
    /// Enable or disable every visible regular mod (MO2's "enable all visible").
    SetAllVisible(bool),
    OpenPath(PathBuf),
    CreateProfile(String),
    CopyProfile(String, String),
    RenameProfile(String, String),
    RemoveProfile(String),
}

impl App {
    pub(super) fn manage(&mut self, request: Manage) {
        if let Manage::OpenPath(path) = &request {
            if let Err(e) = open::that_detached(path) {
                self.error(format!("{}: {e}", path.display()));
            }
            return;
        }
        let result = match request {
            Manage::OpenPath(_) => Ok(String::new()),
            Manage::CreateMod { name, near, separator } => self.with_session(|s| {
                let id = if separator { s.create_separator(&name, near) } else { s.create_mod(&name, near) };
                id.map(|_| format!("Created {name}"))
            }),
            Manage::Rename(id, name) => {
                self.with_session(|s| s.rename_mod(id, &name).map(|()| format!("Renamed to {name}")))
            }
            Manage::Remove(ids) => {
                let result =
                    self.with_session(|s| s.remove_mods(&ids).map(|n| format!("Moved {n} mods to the recycle bin")));
                if let Some(session) = &self.session {
                    self.selection.retain_existing(session.mods());
                }
                result
            }
            Manage::SetColor(id, color) => self.with_session(|s| {
                let mut meta = s.meta(id).cloned().unwrap_or_default();
                meta.color = color;
                s.set_meta(id, meta).map(|()| String::new())
            }),
            Manage::SetAllVisible(enabled) => {
                let ids = self.rows.visible_ids().to_vec();
                self.with_session(|s| {
                    s.edit(|list| list.set_enabled(&ids, enabled));
                    s.save().map(|()| String::new())
                })
            }
            Manage::CreateProfile(name) => {
                self.with_instance(|i| i.create_profile(&name, Default::default()).map(drop))
            }
            Manage::CopyProfile(from, to) => self.with_instance(|i| i.copy_profile(&from, &to).map(drop)),
            Manage::RenameProfile(from, to) => {
                let renamed = self.with_instance(|i| i.rename_profile(&from, &to));
                // The open profile keeps its list; only its name changes.
                if renamed.is_ok()
                    && let Some(session) = &mut self.session
                    && session.profile.name == from
                {
                    to.trim().clone_into(&mut session.profile.name);
                }
                renamed
            }
            Manage::RemoveProfile(name) => {
                if self.session.as_ref().is_some_and(|s| s.profile.name == name) {
                    Err("the open profile cannot be deleted; switch first".to_owned())
                } else {
                    self.with_instance(|i| i.remove_profile(&name))
                }
            }
        };
        self.rows.invalidate();
        match result {
            Ok(message) if !message.is_empty() => self.info(message),
            Ok(_) => {}
            Err(e) => self.error(e),
        }
    }

    fn with_session(
        &mut self,
        f: impl FnOnce(&mut moon_core::Session) -> moon_core::Result<String>,
    ) -> Result<String, String> {
        let Some(session) = &mut self.session else { return Ok(String::new()) };
        f(session).map_err(|e| e.to_string())
    }

    /// Run a profile operation, then refresh the profile names.
    fn with_instance(
        &mut self,
        f: impl FnOnce(&mut moon_core::Instance) -> moon_core::Result<()>,
    ) -> Result<String, String> {
        let Some(session) = &mut self.session else { return Ok(String::new()) };
        f(&mut session.instance).map_err(|e| e.to_string())?;
        self.profiles = session.instance.profile_names().unwrap_or_default();
        Ok(String::new())
    }
}

impl App {
    /// Carry out a panel's request.
    pub(super) fn request(&mut self, request: moon_plugin::Request) {
        match request {
            moon_plugin::Request::Install(archive) => self.ask_install(archive),
            moon_plugin::Request::OpenPath(path) => self.manage(Manage::OpenPath(path)),
            moon_plugin::Request::Select(id) => self.selection.click(id, false, false, &[]),
            moon_plugin::Request::SetPluginsEnabled(names, enabled) => {
                self.edit_plugins(|list| list.set_enabled(&names, enabled));
            }
            moon_plugin::Request::MovePlugins(names, index) => self.edit_plugins(|list| list.move_to(&names, index)),
            _ => {}
        }
    }

    /// Change the load order and store it; a failure goes to the status line.
    fn edit_plugins(&mut self, edit: impl FnOnce(&mut moon_core::plugins::PluginList)) {
        let Some(session) = &mut self.session else { return };
        if let Err(e) = session.edit_plugins(edit) {
            self.error(format!("Plugins: {e}"));
        }
    }

    /// Open the install dialog for an archive, with the name guessed from the file name.
    pub(crate) fn ask_install(&mut self, archive: PathBuf) {
        let Some(session) = &self.session else { return };
        let guess = moon_core::install::guess(&archive);
        let exists = session.mod_dir(&guess.name).exists();
        self.dialog = Some(crate::ui::dialogs::Dialog::Install { archive, guess, exists, replace: false });
    }

    /// Archives dropped onto the window are installed, as in MO2. One archive opens the
    /// install dialog; several are installed under their guessed names.
    pub(super) fn take_dropped_files(&mut self) {
        let dropped: Vec<PathBuf> = self.ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path())
                .filter(|p| moon_archive::is_archive(p))
                .map(PathBuf::from)
                .collect()
        });
        if self.session.is_none() {
            return;
        }
        match dropped.as_slice() {
            [] => {}
            [one] => self.ask_install(one.clone()),
            many => {
                for archive in many {
                    let guess = moon_core::install::guess(archive);
                    self.actions.push(super::Action::Install(archive.clone(), guess, false));
                }
            }
        }
    }
}
