// SPDX-License-Identifier: GPL-3.0-or-later

//! Reloaded-II work in the background.

use moon_core::Session;

use super::{Done, Jobs};

impl Jobs {
    /// Take the open game's mods out of Reloaded-II's mods folder (see
    /// `Session::import_reloaded`): thousands of files are linked, so not on the UI thread.
    pub(crate) fn import_reloaded(&mut self, mut session: Session) {
        self.spawn("reloaded-import", move || {
            let result = session.import_reloaded().map_err(|e| e.to_string());
            Done::ReloadedImported(Box::new(session), result)
        });
    }
}
