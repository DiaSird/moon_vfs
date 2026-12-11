//! The instance manager's commands: Steam candidates, create, rename, remove.

use moon_core::instance::SteamCandidate;
use moon_i18n::{k, t, tf};

use super::App;
use crate::ui::instance_manager::InstanceManager;

#[derive(Debug, Clone)]
pub(crate) enum InstanceOp {
    /// Make an instance of a Steam game the manager listed.
    Create(Box<SteamCandidate>),
    Rename(String, String),
    /// Forget an instance; its folders stay, except the mods folder given (moved to the
    /// recycle bin; only one `AppHome::own_mods_dir` allows).
    Remove(String, Option<std::path::PathBuf>),
}

impl App {
    /// Open the instance manager on the open instance.
    pub(super) fn open_instance_manager(&mut self) {
        if self.instance_manager.is_none() {
            let current = self.session.as_ref().map(|s| s.instance.name().to_owned());
            self.instance_manager = Some(InstanceManager::new(current));
        }
    }

    /// List the Steam games without an instance in the manager; nothing is created.
    pub(super) fn detect_steam(&mut self) {
        let Some(steam) = moon_steam::Steam::locate() else {
            self.error(t(k::status::STEAM_NOT_FOUND));
            return;
        };
        match moon_core::instance::steam_candidates(&self.home, &self.games, &steam) {
            Ok(found) => {
                self.open_instance_manager();
                if let Some(manager) = &mut self.instance_manager {
                    manager.candidates = Some(found);
                }
            }
            Err(e) => self.error(e.to_string()),
        }
    }

    pub(super) fn instance_op(&mut self, op: InstanceOp) {
        let result = match op {
            InstanceOp::Create(candidate) => candidate.create(&self.home, &self.games).map(|instance| {
                let name = instance.name().to_owned();
                if let Some(m) = &mut self.instance_manager {
                    if let Some(found) = m.candidates.as_mut() {
                        found.retain(|c| c.game.id != candidate.game.id);
                    }
                    m.select(Some(name.clone()));
                }
                tf(k::instances::CREATED, &[("name", &name)])
            }),
            InstanceOp::Rename(from, to) => self.rename_instance(&from, &to),
            InstanceOp::Remove(name, mods) => {
                if self.session.as_ref().is_some_and(|s| s.instance.name() == name) {
                    self.apply(super::Action::CloseInstance);
                }
                self.home.remove_instance(&name).and_then(|()| {
                    // After the rows are gone: a failed move leaves files, never a half instance.
                    if let Some(dir) = mods {
                        trash::delete(&dir)
                            .map_err(|e| moon_core::Error::Invalid(format!("{}: {e}", dir.display())))?;
                    }
                    Ok(tf(k::instances::REMOVED, &[("name", &name)]))
                })
            }
        };
        self.instances = self.home.instance_names().unwrap_or_default();
        match result {
            Ok(message) => self.info(message),
            Err(e) => self.error(e.to_string()),
        }
    }

    /// Rename, closing the instance first when it is the open one and opening it again after.
    fn rename_instance(&mut self, from: &str, to: &str) -> moon_core::Result<String> {
        let reopen = self.session.as_ref().is_some_and(|s| s.instance.name() == from);
        if reopen {
            self.apply(super::Action::CloseInstance);
        }
        let renamed = self.home.rename_instance(from, to);
        let to = to.trim();
        let open = if renamed.is_ok() { to } else { from };
        if reopen {
            self.open_instance(open);
        }
        renamed?;
        if let Some(m) = &mut self.instance_manager {
            m.select(Some(to.to_owned()));
        }
        Ok(tf(k::instances::RENAMED, &[("from", from), ("to", to)]))
    }
}
