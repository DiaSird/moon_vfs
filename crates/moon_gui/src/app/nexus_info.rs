//! MO2's "Query info": what an archive downloaded by hand is, found on Nexus by its MD5.
//! Runs after an install that knows no Nexus id (when logged in), and from the mod and
//! download menus. A mod gets its Nexus id, version and newest version in `meta.ini`; a
//! download gets a `.meta`, as if it had come through an `nxm://` link.
//!
//! What is sent: the file's MD5 and the game. Nothing else of the file leaves the machine.

use std::path::PathBuf;

use moon_core::install::download_meta::{self, NexusFile};
use moon_i18n::{k, t, tf};
use moon_nexus::Md5Match;

use super::App;
use crate::jobs::Done;

/// What a lookup is for.
#[derive(Debug, Clone)]
pub(crate) enum NexusTarget {
    /// An installed mod, by name.
    Mod(String),
    /// A download; also fills the installed mods made from it that have no id.
    Download,
}

/// The archive mod `id` was installed from, when it is still in the downloads folder: what
/// "Query info" hashes. MO2 records the file name only, so it is looked for there.
pub(crate) fn mod_archive(session: &moon_core::Session, id: moon_core::ModId) -> Option<std::path::PathBuf> {
    let file = session.meta(id).map(|m| m.installation_file.clone()).filter(|f| !f.is_empty())?;
    Some(session.instance.downloads_dir().join(file)).filter(|p| p.is_file())
}

impl App {
    /// Look `archive` up on Nexus by its MD5. `quiet`: after an install, where a missing
    /// login or an unknown file is no news worth showing.
    pub(crate) fn query_nexus(&mut self, target: NexusTarget, archive: PathBuf, quiet: bool) {
        let Some(client) = self.nexus.client.clone() else {
            if !quiet {
                self.error(t(k::nexus::DOWNLOAD_NEEDS_LOGIN));
            }
            return;
        };
        let Some(game) = self.session.as_ref().map(|s| s.instance.game.nexus_domain.clone()) else { return };
        if game.is_empty() {
            if !quiet {
                self.error(t(k::nexus::NO_GAME_DOMAIN));
            }
            return;
        }
        let name = archive.file_name().unwrap_or_default().to_string_lossy().into_owned();
        self.info(tf(k::nexus::QUERYING, &[("name", &name)]));
        self.jobs.spawn_quiet("nexus_md5", move || {
            let result = moon_nexus::md5_file(&archive)
                .and_then(|md5| client.md5_search(&game, &md5))
                .map(|found| pick(found, &name).map(Box::new))
                .map_err(|e| e.to_string());
            Done::NexusFound { target, archive, game, quiet, result }
        });
    }

    pub(super) fn nexus_found(
        &mut self,
        (target, archive, game, quiet): (NexusTarget, PathBuf, String, bool),
        result: Result<Option<Box<Md5Match>>, String>,
    ) {
        let name = archive.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let found = match result {
            Ok(Some(found)) => found,
            Ok(None) if quiet => return,
            Ok(None) => return self.info(tf(k::nexus::NOT_ON_NEXUS, &[("name", &name)])),
            Err(e) => return self.error(format!("Nexus: {e}")),
        };
        let file = NexusFile {
            game,
            mod_id: found.mod_info.mod_id,
            file_id: found.file_details.file_id,
            name: found.file_details.name.clone(),
            mod_name: found.mod_info.name.clone(),
            version: found.file_details.version.clone(),
        };
        if matches!(target, NexusTarget::Download) {
            let (path, text) = download_meta::with_nexus(&archive, &file);
            if let Err(e) = std::fs::write(&path, text) {
                return self.error(format!("{}: {e}", path.display()));
            }
        }
        let Some(session) = &mut self.session else { return };
        // The mod named, or every mod installed from this archive that has no id yet.
        let ids: Vec<_> = session
            .mods()
            .entries()
            .iter()
            .filter(|e| match &target {
                NexusTarget::Mod(mod_name) => e.name == *mod_name,
                NexusTarget::Download => session
                    .meta(e.id)
                    .is_some_and(|m| m.nexus_id.is_none() && m.installation_file.eq_ignore_ascii_case(&name)),
            })
            .map(|e| e.id)
            .collect();
        for id in ids {
            let mut meta = session.meta(id).cloned().unwrap_or_default();
            meta.nexus_id = Some(file.mod_id);
            if meta.version.is_empty() {
                meta.version.clone_from(&file.version);
            }
            meta.newest_version.clone_from(&found.mod_info.version);
            if let Err(e) = session.set_meta(id, meta) {
                return self.error(e.to_string());
            }
        }
        self.rows.invalidate();
        self.info(tf(k::nexus::FOUND_ON_NEXUS, &[("name", &name), ("mod", &file.mod_name)]));
    }
}

/// The match for a file named `name`: the one whose file name is it, else the first (one
/// file can be uploaded to more than one mod page).
fn pick(found: Vec<Md5Match>, name: &str) -> Option<Md5Match> {
    let at = found.iter().position(|m| m.file_details.file_name.eq_ignore_ascii_case(name)).unwrap_or(0);
    found.into_iter().nth(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_match_named_like_the_file_wins() {
        let m = |id, file: &str| {
            let mut m = Md5Match::default();
            m.mod_info.mod_id = id;
            file.clone_into(&mut m.file_details.file_name);
            m
        };
        assert_eq!(pick(vec![m(1, "x.zip"), m(2, "A.zip")], "a.zip").map(|m| m.mod_info.mod_id), Some(2));
        assert_eq!(pick(vec![m(1, "x.zip")], "a.zip").map(|m| m.mod_info.mod_id), Some(1));
        assert!(pick(Vec::new(), "a.zip").is_none());
    }
}
