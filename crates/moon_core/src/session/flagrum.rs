// SPDX-License-Identifier: GPL-3.0-or-later
//
// Written with reference to Flagrum (GPL-3.0, https://github.com/Kizari/Flagrum):
// - src/Flagrum.Application/Features/ModManager/Services/ModManagerServiceBase.cs (enabling a
//   mod applies it to the game folder)

//! A run of a Flagrum game (see [`moon_flagrum`]).
//!
//! A Flagrum mod is a folder with a project (`project.fproj`) and its fragments. The VFS does
//! not show those: for a run the enabled Flagrum mods are built into the archives Flagrum would
//! write into the game's `datas` folder ([`Instance::flagrum_build_dir`]), and that build is
//! shown there, above the other (plain file) mods. A build is reused while the mods and their
//! order are unchanged.
//!
//! [`Instance::flagrum_build_dir`]: crate::Instance::flagrum_build_dir

use std::path::{Path, PathBuf};
use std::sync::Arc;

use moon_flagrum::{FlagrumDir, ModDir, Project, earc, import};
use moon_overlay::{ModFiles, Overlay, scan_dir};
use rayon::prelude::*;

use super::Session;

/// What a run needs to build a Flagrum game's mods: owned, so the launch job builds it off the
/// UI thread.
#[derive(Debug, Clone)]
pub struct FlagrumRun {
    /// The enabled mods' folders, highest priority first.
    mods: Vec<PathBuf>,
    game_data: PathBuf,
    out: PathBuf,
    /// The plain mods' files (the plan's layers below the build), then the overwrite layer
    /// above it, for the overlay.
    plain: Vec<Arc<ModFiles>>,
    overwrite: Arc<ModFiles>,
}

impl FlagrumRun {
    /// Builds the mods into the build folder unless an earlier build of the same mods is
    /// there, and returns the overlay of the plan's layers (the plain mods, the build, then
    /// overwrite) with what could not be built.
    ///
    /// # Errors
    /// A project cannot be read, or the build cannot be written.
    pub fn build(&self) -> Result<(Overlay, Vec<String>), String> {
        let bytes: Vec<Vec<u8>> = self
            .mods
            .par_iter()
            .map(|dir| moon_flagrum::project::read(dir).map_err(|e| format!("{}: {e}", dir.display())))
            .collect::<Result<_, _>>()?;
        let projects: Vec<Project<'_>> = bytes
            .iter()
            .zip(&self.mods)
            .map(|(b, dir)| Project::parse(b).map_err(|e| format!("{}: {e}", dir.display())))
            .collect::<Result<_, _>>()?;
        let mods: Vec<ModDir<'_>> =
            self.mods.iter().zip(&projects).map(|(dir, project)| ModDir { dir, project }).collect();
        let stamp_path = self.out.with_extension("stamp");
        let stamp = moon_flagrum::stamp(&mods, &self.game_data);
        let mut skipped = Vec::new();
        if std::fs::read_to_string(&stamp_path).ok().as_deref() != Some(stamp.as_str()) || !self.out.is_dir() {
            // A build cut short must not pass for a finished one.
            let _ = std::fs::remove_file(&stamp_path);
            let report = moon_flagrum::build(&mods, &self.game_data, &self.out).map_err(|e| e.to_string())?;
            std::fs::write(&stamp_path, &stamp).map_err(|e| format!("{}: {e}", stamp_path.display()))?;
            skipped = report.skipped;
        }
        let built = scan_dir(&self.out).map_err(|e| format!("{}: {e}", self.out.display()))?;
        let layers = self.plain.iter().map(|s| &**s).chain([&built, &*self.overwrite]);
        Ok((Overlay::resolve(layers), skipped))
    }
}

impl Session {
    /// The build of this run's mods, for a Flagrum game.
    pub fn flagrum_run(&self) -> Option<FlagrumRun> {
        if !self.instance.game.flagrum {
            return None;
        }
        let mods_dir = self.instance.mods_dir();
        let (mut mods, mut plain) = (Vec::new(), Vec::new());
        for entry in self.profile.mods.active_layers() {
            let dir = mods_dir.join(&*entry.name);
            if is_flagrum_mod(&dir) {
                mods.push(dir);
            } else {
                plain.push(self.scans.get(&entry.id).cloned().unwrap_or_default());
            }
        }
        mods.reverse();
        Some(FlagrumRun {
            mods,
            plain,
            game_data: self.instance.target_dir(),
            out: self.instance.flagrum_build_dir(),
            overwrite: self.overwrite.clone(),
        })
    }

    /// Why a Flagrum game cannot run through the VFS: Flagrum's own archives in the game
    /// folder (mods enabled in Flagrum) would still be read under the build.
    pub fn flagrum_problem(&self) -> Option<String> {
        if !self.instance.game.flagrum {
            return None;
        }
        let patch = self.instance.target_dir().join("patch");
        flagrum_archive_in(&patch).map(|found| {
            format!(
                "Flagrum's mods are applied to the game folder ({}): disable all mods in Flagrum first, \
                 moon_vfs builds them for each run instead",
                found.display()
            )
        })
    }

    /// Takes the mods of Flagrum's current profile (see [`moon_flagrum::import`]): each becomes
    /// a mod of this profile, after the current ones, enabled as in Flagrum. Mods already in
    /// the list are left alone. Saves the list and scans. Returns how many mods were added.
    ///
    /// # Errors
    /// Not a Flagrum game, Flagrum not found, or a file could not be placed (the mods placed
    /// until then are kept).
    pub fn import_flagrum(&mut self) -> crate::Result<usize> {
        let fail = |what: String| crate::Error::Invalid(what);
        if !self.instance.game.flagrum {
            return Err(fail(format!("{} is not modded through Flagrum", self.instance.game.name)));
        }
        let flagrum = self.instance.flagrum_dir().ok_or_else(|| {
            fail("Flagrum's folder was not found: set it as the mod loader folder in the instance's paths".to_owned())
        })?;
        self.import_flagrum_from(&flagrum)
    }

    fn import_flagrum_from(&mut self, flagrum: &FlagrumDir) -> crate::Result<usize> {
        let fail = |what: String| crate::Error::Invalid(what);
        let plan = import::plan(flagrum).map_err(|e| fail(e.to_string()))?;
        let mods_dir = self.instance.mods_dir();
        let mut added = 0;
        let mut result = Ok(());
        for m in &plan {
            if self.profile.mods.find(&m.name).is_some() {
                continue;
            }
            if let Err(e) = moon_reloaded::import::link_tree(&m.dir, &mods_dir.join(&m.name)) {
                result = Err(fail(format!("{}: {e}", m.dir.display())));
                break;
            }
            self.profile.mods.push(&m.name, m.enabled, crate::ModKind::Regular);
            added += 1;
        }
        if added > 0 {
            self.save()?;
            self.rescan_all();
        }
        result.map(|()| added)
    }
}

/// Whether the mod at `dir` is a Flagrum mod (built, not shown as files).
pub(super) fn is_flagrum_mod(dir: &Path) -> bool {
    dir.join(moon_flagrum::PROJECT_FILE).is_file()
}

/// The first archive Flagrum built found below `dir`.
fn flagrum_archive_in(dir: &Path) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("earc"))
                && earc::is_flagrum_archive(&path).unwrap_or(false)
            {
                return Some(path);
            }
        }
    }
    None
}

#[cfg(test)]
#[path = "flagrum_tests.rs"]
mod tests;
