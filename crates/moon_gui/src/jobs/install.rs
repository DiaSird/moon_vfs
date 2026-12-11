//! Install jobs: extract an archive (with progress), then place it as a mod, or hand it to
//! the FOMOD wizard or to the "where do these files go" question first.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

use moon_core::install::{Extracted, Guess, OnExisting, layout::PlaceRule};
use moon_lua::InstallPlan;

use super::{Done, Jobs};

/// An extracted archive waiting for its installer's wizard.
#[derive(Debug)]
pub(crate) struct FomodReady {
    pub extracted: Extracted,
    pub guess: Guess,
    pub on: OnExisting,
}

/// Where the game's files go: its placement rules, and its data folder.
#[derive(Debug, Clone)]
pub(crate) struct InstallLayout {
    pub rules: Vec<PlaceRule>,
    pub data_dir: PathBuf,
    /// Ask about loose files no rule places: only where the data folder is the game folder
    /// (a `Data/` folder explains any file at a mod's top).
    pub ask: bool,
}

/// An extracted archive with loose files of extensions `exts` that no rule places.
#[derive(Debug)]
pub(crate) struct PlaceAsk {
    pub extracted: Extracted,
    pub guess: Guess,
    pub on: OnExisting,
    pub layout: InstallLayout,
    pub exts: Vec<String>,
}

impl Jobs {
    /// Install a mod from an archive: extraction can take minutes for large texture packs.
    /// An archive with a FOMOD installer comes back extracted, for the wizard; one with
    /// loose files nobody knows the place of, for the question.
    pub(crate) fn install(
        &mut self,
        archive: PathBuf,
        mods_dir: PathBuf,
        guess: Guess,
        on: OnExisting,
        layout: InstallLayout,
        lua: Option<(moon_lua::Host, moon_lua::Snapshot)>,
    ) {
        let extracting = Arc::clone(&self.extracting);
        self.spawn("install", move || {
            let fail = |e: moon_core::Error| format!("{}: {e}", archive.display());
            // This install's share of the shared counters: its total once, then each step.
            let (seen, counted) = (AtomicU64::new(0), AtomicBool::new(false));
            let progress = |done: u64, total: u64| {
                if !counted.swap(true, Ordering::Relaxed) {
                    extracting[1].fetch_add(total, Ordering::Relaxed);
                }
                let before = seen.swap(done, Ordering::Relaxed);
                extracting[0].fetch_add(done.saturating_sub(before), Ordering::Relaxed);
            };
            let extracted = match moon_core::install::extract_with(&archive, &mods_dir, &progress) {
                Ok(extracted) => extracted,
                Err(e) => return Done::Installed(Err(fail(e))),
            };
            // Installer plugins come first: they are there for layouts the built-in install
            // gets wrong.
            if let Some((host, snap)) = lua {
                match host.install(extracted.files(), extracted.fomod.is_some(), snap) {
                    InstallPlan::Builtin => {}
                    InstallPlan::Cancel { plugin } => {
                        return Done::Installed(Err(format!("{}: cancelled by plugin {plugin}", guess.name)));
                    }
                    InstallPlan::Moves { moves, .. } => {
                        return Done::Installed(extracted.place_moves(&moves, &guess, on).map_err(fail));
                    }
                }
            }
            if extracted.fomod.is_some() {
                return Done::Fomod(Box::new(FomodReady { extracted, guess, on }));
            }
            let exts = if layout.ask { extracted.unplaced(&layout.rules, &layout.data_dir) } else { Vec::new() };
            if exts.is_empty() {
                Done::Installed(extracted.place_with(&guess, on, &layout.rules, &layout.data_dir).map_err(fail))
            } else {
                Done::AskPlace(Box::new(PlaceAsk { extracted, guess, on, layout, exts }))
            }
        });
    }

    /// Place an archive the user has answered for (`ask.layout.rules` holds the answers).
    pub(crate) fn place_asked(&mut self, ask: PlaceAsk) {
        self.spawn("install", move || {
            let PlaceAsk { extracted, guess, on, layout, .. } = ask;
            let placed = extracted.place_with(&guess, on, &layout.rules, &layout.data_dir);
            Done::Installed(placed.map_err(|e| format!("{}: {e}", guess.name)))
        });
    }

    /// Copy a mod's directory to a new mod (MO2's "Create backup"); done as an install.
    pub(crate) fn copy_mod(&mut self, source: PathBuf, target: PathBuf, name: String) {
        self.spawn("copy", move || {
            let copied = moon_core::copy_dir(&source, &target);
            let installed = || moon_core::install::Installed { name, dir: target.clone(), archive: None };
            Done::Installed(copied.map(|()| installed()).map_err(|e| e.to_string()))
        });
    }

    /// Install the files a FOMOD wizard chose.
    pub(crate) fn place_fomod(&mut self, ready: FomodReady, plan: Vec<moon_fomod::FileEntry>) {
        self.spawn("install", move || {
            let FomodReady { extracted, guess, on } = ready;
            Done::Installed(extracted.place_fomod(&plan, &guess, on).map_err(|e| format!("{}: {e}", guess.name)))
        });
    }
}
