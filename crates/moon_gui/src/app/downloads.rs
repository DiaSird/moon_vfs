//! Nexus downloads: `nxm://` links from the command line or passed on by another process,
//! downloaded on job threads into the open instance's downloads directory (MO2's downloads
//! tab with Nexus).

use std::sync::{Arc, atomic::Ordering};

use moon_i18n::{k, t, tf};
use moon_nexus::{NxmLink, Progress};

use super::{App, nxm_ipc::Inbox};
use crate::jobs::Done;

/// The downloads of this window.
#[derive(Debug, Default)]
pub(crate) struct Downloads {
    /// Links from other processes; `None` when listening failed.
    pub inbox: Option<Inbox>,
    /// Links that came before the Nexus login finished.
    waiting: Vec<String>,
    active: Vec<Active>,
    next_id: u64,
    /// Downloads finished so far: the downloads tab reads its folder again when it changes.
    pub finished: u64,
}

#[derive(Debug)]
struct Active {
    id: u64,
    name: String,
    progress: Arc<Progress>,
    /// Failed: shown until dismissed.
    error: Option<String>,
}

impl App {
    /// Start a download for `link` (as the browser passed it).
    pub(crate) fn nxm_link(&mut self, link: String) {
        // At start the saved key is still being checked, or the instance still opening.
        if self.nexus.checking || (self.session.is_none() && self.jobs.is_busy()) {
            self.downloads.waiting.push(link);
            return;
        }
        let parsed = match NxmLink::parse(&link) {
            Ok(parsed) => parsed,
            Err(e) => return self.error(e.to_string()),
        };
        let Some(client) = self.nexus.client.clone() else {
            return self.error(t(k::nexus::DOWNLOAD_NEEDS_LOGIN));
        };
        let Some(session) = &self.session else { return self.error(t(k::nexus::DOWNLOAD_NEEDS_INSTANCE)) };
        let domain = &session.instance.game.nexus_domain;
        if !domain.is_empty() && !domain.eq_ignore_ascii_case(&parsed.game) {
            let args = [("game", parsed.game.as_str()), ("instance", session.instance.name())];
            return self.error(tf(k::nexus::DOWNLOAD_OTHER_GAME, &args));
        }
        let dir = session.instance.downloads_dir();
        let id = self.downloads.next_id;
        self.downloads.next_id += 1;
        let progress = Arc::new(Progress::default());
        let name = format!("{} {}/{}", parsed.game, parsed.mod_id, parsed.file_id);
        self.downloads.active.push(Active { id, name, progress: progress.clone(), error: None });
        self.info(tf(k::nexus::DOWNLOAD_STARTED, &[("mod", &parsed.mod_id.to_string())]));
        let started = self.jobs.spawn_quiet("download", move || {
            let result = client.download(&parsed, &dir, &progress).map_err(|e| e.to_string());
            Done::Downloaded { id, result: result.map(|d| d.archive) }
        });
        if !started {
            self.downloads.active.retain(|a| a.id != id);
        }
    }

    /// Links that waited for the login.
    pub(super) fn nxm_after_login(&mut self) {
        for link in std::mem::take(&mut self.downloads.waiting) {
            self.nxm_link(link);
        }
    }

    /// Links passed on by other processes since the last frame.
    pub(super) fn poll_links(&mut self) {
        let links = self.downloads.inbox.as_ref().map(Inbox::take).unwrap_or_default();
        for link in links {
            self.nxm_link(link);
        }
    }

    pub(super) fn downloaded(&mut self, id: u64, result: Result<std::path::PathBuf, String>) {
        match result {
            Ok(archive) => {
                self.downloads.active.retain(|a| a.id != id);
                self.downloads.finished += 1;
                let name = archive.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                self.info(tf(k::nexus::DOWNLOADED, &[("name", &name)]));
            }
            Err(e) => {
                let cancelled =
                    self.downloads.active.iter().any(|a| a.id == id && a.progress.cancel.load(Ordering::Relaxed));
                if cancelled {
                    self.downloads.active.retain(|a| a.id != id);
                } else if let Some(active) = self.downloads.active.iter_mut().find(|a| a.id == id) {
                    active.error = Some(e.clone());
                    let text = format!("{}: {e}", active.name);
                    self.error(text);
                }
            }
        }
    }

    /// Stop a running download, or forget a failed one.
    pub(crate) fn cancel_download(&mut self, id: u64) {
        if let Some(active) = self.downloads.active.iter().find(|a| a.id == id) {
            if active.error.is_some() {
                self.downloads.active.retain(|a| a.id != id);
            } else {
                active.progress.cancel.store(true, Ordering::Relaxed);
            }
        }
    }

    /// What the downloads tab shows of the running and failed downloads.
    pub(crate) fn transfers(&self) -> Vec<moon_plugin::Transfer> {
        self.downloads
            .active
            .iter()
            .map(|a| {
                let (received, total) = a.progress.get();
                moon_plugin::Transfer { id: a.id, name: a.name.clone(), received, total, error: a.error.clone() }
            })
            .collect()
    }

    /// Whether a download runs: the window redraws for its progress.
    pub(super) fn downloading(&self) -> bool {
        self.downloads.active.iter().any(|a| a.error.is_none())
    }

    /// Make this program open `nxm://` links (Settings → Nexus).
    pub(crate) fn register_nxm_handler(&mut self) {
        let result = std::env::current_exe()
            .map_err(|e| e.to_string())
            .and_then(|exe| moon_nexus::handler::register(&exe).map_err(|e| e.to_string()));
        match result {
            Ok(()) => self.info(t(k::nexus::HANDLER_REGISTERED)),
            Err(e) => self.error(e),
        }
    }
}
