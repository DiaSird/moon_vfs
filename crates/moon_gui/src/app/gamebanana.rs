// SPDX-License-Identifier: GPL-3.0-or-later

//! GameBanana's mods of a Reloaded-II game: searched, previewed and downloaded on threads of
//! their own (see `moon_reloaded::gamebanana`), shown by `ui::gamebanana`. A finished
//! download goes to the install dialog, as a downloaded archive does.

use std::{
    io::{Read as _, Write as _},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use moon_core::moon_reloaded::{app_config, gamebanana as gb};
use rustc_hash::FxHashMap;

use super::App;

/// A picture: being fetched, shown, or not to be had.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Picture {
    Loading,
    Ready,
    Failed,
}

/// A download of the window.
#[derive(Debug)]
pub(crate) struct Download {
    pub name: String,
    pub done: u64,
    pub total: u64,
    /// The archive, or why it failed; `None` while it runs.
    pub result: Option<Result<PathBuf, String>>,
    /// Handed to the install dialog already.
    pub handled: bool,
}

/// What the threads write and the window reads.
#[derive(Debug, Default)]
pub(crate) struct Shared {
    pub searching: bool,
    /// A finished search: its mods, whether they follow the ones shown (a next page), or the error.
    pub found: Option<(Result<Vec<gb::Mod>, String>, bool)>,
    pub pictures: FxHashMap<String, Picture>,
    pub downloads: Vec<Download>,
}

/// The GameBanana window.
#[derive(Debug)]
pub(crate) struct Banana {
    /// The game's GameBanana id.
    pub game: u32,
    pub query: String,
    /// The last page asked for (from 1).
    pub page: u32,
    pub mods: Vec<gb::Mod>,
    pub selected: Option<usize>,
    /// The preview picture shown large.
    pub picture: usize,
    pub downloads_dir: PathBuf,
    pub shared: Arc<Mutex<Shared>>,
}

/// Lock, ignoring a panicked thread (the data stays usable).
pub(crate) fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

impl App {
    /// Open the window for the open Reloaded-II game.
    pub(crate) fn open_gamebanana(&mut self) {
        let Some(session) = &self.session else { return };
        let Some(exe) = session.instance.game.executables.first() else { return };
        let program = session.instance.config.game_dir.join(&exe.binary);
        let config = session
            .instance
            .reloaded_loader()
            .and_then(|loader| app_config::find(&loader.apps_dir, &program))
            .and_then(|path| std::fs::read(path).ok());
        let known = Some(session.instance.game.gamebanana).filter(|&id| id != 0);
        let Some(game) = config.as_deref().and_then(gb::game_id).or(known) else {
            let name = session.instance.game.name.clone();
            self.error(format!("{name}: GameBanana has no Reloaded-II mods listed for this game"));
            return;
        };
        let mut banana = Banana {
            game,
            query: String::new(),
            page: 1,
            mods: Vec::new(),
            selected: None,
            picture: 0,
            downloads_dir: session.instance.downloads_dir(),
            shared: Arc::default(),
        };
        banana.search(&self.ctx, false);
        self.gamebanana = Some(Box::new(banana));
    }

    /// Finished downloads go to the install dialog, one at a time.
    pub(crate) fn poll_gamebanana(&mut self) {
        let Some(banana) = &self.gamebanana else { return };
        if self.dialog.is_some() {
            return;
        }
        let archive = {
            let mut shared = lock(&banana.shared);
            shared.downloads.iter_mut().find(|d| !d.handled && matches!(d.result, Some(Ok(_)))).and_then(|d| {
                d.handled = true;
                d.result.as_ref()?.as_ref().ok().cloned()
            })
        };
        if let Some(archive) = archive {
            self.downloads.finished += 1;
            self.ask_install(archive);
        }
    }
}

impl Banana {
    /// Search (the first page, or the next one when `more`).
    pub(crate) fn search(&mut self, ctx: &egui::Context, more: bool) {
        self.page = if more { self.page + 1 } else { 1 };
        let (game, page, query) = (self.game, self.page, self.query.clone());
        let (shared, ctx) = (self.shared.clone(), ctx.clone());
        lock(&shared).searching = true;
        let _ = std::thread::Builder::new().name("gamebanana-search".into()).spawn(move || {
            let mut found: Vec<gb::Mod> = Vec::new();
            let mut error = None;
            for category in gb::CATEGORIES {
                match get(&gb::search_url(game, category, page, &query)) {
                    Ok(bytes) => found.extend(gb::parse(&bytes)),
                    Err(e) => error = Some(e),
                }
            }
            found.sort_by_key(|m| std::cmp::Reverse(m.id));
            found.dedup_by_key(|m| m.id);
            let result = match error {
                Some(e) if found.is_empty() => Err(e),
                _ => Ok(found),
            };
            let mut shared = lock(&shared);
            shared.searching = false;
            shared.found = Some((result, more));
            ctx.request_repaint();
        });
    }

    /// Take a finished search into the list.
    pub(crate) fn take_found(&mut self) -> Option<String> {
        let (result, more) = lock(&self.shared).found.take()?;
        match result {
            Ok(mods) => {
                if !more {
                    self.mods.clear();
                    self.selected = None;
                }
                let known: rustc_hash::FxHashSet<u64> = self.mods.iter().map(|m| m.id).collect();
                self.mods.extend(mods.into_iter().filter(|m| !known.contains(&m.id)));
                if self.selected.is_none() && !self.mods.is_empty() {
                    self.selected = Some(0);
                    self.picture = 0;
                }
                None
            }
            Err(e) => Some(e),
        }
    }

    /// The picture at `url` for `egui::Image`, fetched once.
    pub(crate) fn picture(&self, ctx: &egui::Context, url: &str) -> Picture {
        let mut shared = lock(&self.shared);
        if let Some(&state) = shared.pictures.get(url) {
            return state;
        }
        shared.pictures.insert(url.to_owned(), Picture::Loading);
        drop(shared);
        let (shared, ctx, url) = (self.shared.clone(), ctx.clone(), url.to_owned());
        let _ = std::thread::Builder::new().name("gamebanana-picture".into()).spawn(move || {
            let state = match get(&url) {
                Ok(bytes) => {
                    ctx.include_bytes(url.clone(), bytes);
                    Picture::Ready
                }
                Err(_) => Picture::Failed,
            };
            lock(&shared).pictures.insert(url, state);
            ctx.request_repaint();
        });
        Picture::Loading
    }

    /// Download `file` into the downloads folder.
    pub(crate) fn download(&self, ctx: &egui::Context, file: &gb::File) {
        let index = {
            let mut shared = lock(&self.shared);
            shared.downloads.push(Download {
                name: file.name.clone(),
                done: 0,
                total: file.size,
                result: None,
                handled: false,
            });
            shared.downloads.len() - 1
        };
        let (shared, ctx) = (self.shared.clone(), ctx.clone());
        let (url, dest) = (file.url.clone(), self.downloads_dir.join(safe_name(&file.name)));
        let _ = std::thread::Builder::new().name("gamebanana-download".into()).spawn(move || {
            let progress = |done: u64| {
                lock(&shared).downloads[index].done = done;
                ctx.request_repaint();
            };
            let result = fetch_to(&url, &dest, progress);
            lock(&shared).downloads[index].result = Some(result.map(|()| dest));
            ctx.request_repaint();
        });
    }
}

/// A file name from the site, kept to its last part (no folders).
fn safe_name(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name).trim();
    if name.is_empty() || name == "." || name == ".." { "download".to_owned() } else { name.to_owned() }
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().user_agent(crate::APP_NAME).build().into()
}

fn get(url: &str) -> Result<Vec<u8>, String> {
    agent()
        .get(url)
        .call()
        .map_err(|e| format!("{url}: {e}"))?
        .body_mut()
        .with_config()
        .limit(64 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| format!("{url}: {e}"))
}

/// Stream `url` into `dest` (written aside first, so a broken download leaves nothing).
fn fetch_to(url: &str, dest: &Path, progress: impl Fn(u64)) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("{url}: {e}");
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| fail(&e))?;
    }
    let mut response = agent().get(url).call().map_err(|e| fail(&e))?;
    let mut reader = response.body_mut().as_reader();
    let part = dest.with_extension("part");
    let mut file = std::fs::File::create(&part).map_err(|e| fail(&e))?;
    let mut buffer = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader.read(&mut buffer).map_err(|e| fail(&e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n]).map_err(|e| fail(&e))?;
        done += n as u64;
        progress(done);
    }
    drop(file);
    std::fs::rename(&part, dest).map_err(|e| fail(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_in_the_downloads_folder() {
        assert_eq!(safe_name("mod1_0.7z"), "mod1_0.7z");
        assert_eq!(safe_name("../../evil.7z"), "evil.7z");
        assert_eq!(safe_name(".."), "download");
    }
}
