//! MO2's "Check for updates": the latest version of every mod with a Nexus id, one request
//! per mod on a job thread, recorded in each `meta.ini` as MO2 does (`newestVersion`). The
//! version column then shows the mods with an update.

use moon_i18n::{k, t, tf};

use super::App;
use crate::jobs::Done;

impl App {
    /// `only`: the mods to check (the row menu); `None`: every mod.
    pub(crate) fn check_updates(&mut self, only: Option<&[moon_core::ModId]>) {
        let Some(client) = self.nexus.client.clone() else { return self.error(t(k::nexus::DOWNLOAD_NEEDS_LOGIN)) };
        let Some(session) = &self.session else { return };
        let game = session.instance.game.nexus_domain.clone();
        if game.is_empty() || self.nexus.checking_updates {
            return;
        }
        let mut ids: Vec<u64> = session
            .mods()
            .entries()
            .iter()
            .filter(|e| only.is_none_or(|only| only.contains(&e.id)))
            .filter_map(|e| session.meta(e.id)?.nexus_id)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            return self.info(t(k::nexus::UPDATES_NO_IDS));
        }
        self.info(tf(k::nexus::UPDATES_CHECKING, &[("n", &ids.len().to_string())]));
        self.nexus.checking_updates = self.jobs.spawn_quiet("updates", move || {
            let mut found = Vec::with_capacity(ids.len());
            for id in ids {
                match client.mod_info(&game, id) {
                    Ok(info) => found.push((id, info.version)),
                    // The account or the limit: every further request fails the same way.
                    Err(e @ (moon_nexus::Error::BadKey | moon_nexus::Error::RateLimited)) => {
                        return Done::Updates(Err(e.to_string()));
                    }
                    // A removed or hidden page: nothing to compare.
                    Err(_) => {}
                }
            }
            Done::Updates(Ok(found))
        });
    }

    pub(super) fn updates_done(&mut self, result: Result<Vec<(u64, String)>, String>) {
        self.nexus.checking_updates = false;
        let Some(session) = &mut self.session else { return };
        match result.and_then(|found| session.set_newest_versions(&found).map_err(|e| e.to_string())) {
            Ok(updates) if updates.is_empty() => self.info(t(k::nexus::UPDATES_NONE)),
            Ok(updates) => self.info(tf(k::nexus::UPDATES_FOUND, &[("n", &updates.len().to_string())])),
            Err(e) => self.error(format!("Nexus: {e}")),
        }
    }
}
