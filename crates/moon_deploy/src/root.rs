//! Mods' files for the game folder (a mod's `%GAME_DIR%/`, MO2 Root Builder's `Root/`), placed as real files for a
//! run and taken away after it, whichever backend shows the data folder.
//!
//! They cannot be virtual: the Windows loader reads a game's DLLs (ENB's `d3d11.dll`) before
//! any hook exists, and a program (the SKSE loader) must exist to be started. They are
//! linked like the link backend does, recorded in its own state folder, so a crashed run is
//! undone by the next one.
//!
//! What the game writes there is kept, as Root Builder does: a placed file it replaced and
//! the files it created in the placed folders (ENB's shader cache, its settings saved from
//! its in-game menu) are moved to the save folder (`<overwrite>/%GAME_DIR%`) before the files are
//! taken away. Files of the game's own in those folders stay where they are.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};

use moon_overlay::{PlannedFile, path::join};

use crate::{
    Backend as _,
    error::{IoAt as _, Result},
    link::{LinkBackend, LinkMode},
};

#[derive(Debug)]
pub struct RootDeploy {
    link: LinkBackend,
    /// What is placed for the current run; `None` when nothing is.
    placed: Option<Placed>,
}

#[derive(Debug)]
struct Placed {
    target: PathBuf,
    save_to: PathBuf,
    files: Vec<PlannedFile>,
    /// Top folders of the placed files (relative), watched for files the game creates.
    dirs: Vec<String>,
    /// Files in `dirs` before the run (lowercase relative paths): the game's own.
    before: BTreeSet<String>,
}

impl RootDeploy {
    /// `state_dir`: a folder of its own for the record (not one another deployment uses).
    pub fn new(state_dir: impl Into<PathBuf>, mode: LinkMode) -> Self {
        Self { link: LinkBackend::new(state_dir, mode), placed: None }
    }

    /// Place `files` in the game folder `target`, after undoing a previous run's that was
    /// not (a crash). `save_to` receives what the game writes there (see the module), except
    /// in `data_dir` (the data folder, `%GAME_DIR%/Data/...`): too big to watch, and what the game
    /// writes there is the overlay's.
    ///
    /// # Errors
    /// A file system error; what was placed is taken away again first.
    pub fn mount(&mut self, target: &Path, files: Vec<PlannedFile>, save_to: PathBuf, data_dir: &Path) -> Result<()> {
        self.link.unmount()?;
        if files.is_empty() {
            return Ok(());
        }
        let dirs: Vec<String> = files
            .iter()
            .filter_map(|f| f.rel.split_once('/').map(|(top, _)| top.to_owned()))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .filter(|dir| !same_path(&join(target, dir), data_dir))
            .collect();
        let mut before = BTreeSet::new();
        for dir in &dirs {
            list_files(&join(target, dir), dir, &mut before);
        }
        if let Err(e) = self.link.mount_files(target, &files) {
            let _ = self.link.unmount();
            return Err(e);
        }
        self.placed = Some(Placed { target: target.to_path_buf(), save_to, files, dirs, before });
        Ok(())
    }

    /// Keep what the game wrote, then take the placed files away. Returns the files kept
    /// (relative to the save folder).
    ///
    /// # Errors
    /// A file the game wrote cannot be kept (it is left in the game folder), or the placed
    /// files cannot be taken away.
    pub fn unmount(&mut self) -> Result<Vec<String>> {
        let Some(placed) = self.placed.take() else { return self.link.unmount().map(|()| Vec::new()) };
        let kept = placed.keep_written();
        let unmounted = self.link.unmount();
        let kept = kept?;
        unmounted?;
        Ok(kept)
    }
}

impl Drop for RootDeploy {
    fn drop(&mut self) {
        let _ = self.unmount();
    }
}

impl Placed {
    fn keep_written(&self) -> Result<Vec<String>> {
        let mut kept = Vec::new();
        let mut first_error = None;
        // Placed files the game replaced (a save that writes a new file and renames it over
        // the old one breaks a hard link): their new content.
        for file in &self.files {
            let dest = join(&self.target, &file.rel);
            if changed(&file.source, &dest) {
                match keep(&dest, &join(&self.save_to, &file.rel), false) {
                    Ok(()) => kept.push(file.rel.clone()),
                    Err(e) => first_error = first_error.or(Some(e)),
                }
            }
        }
        // Files the game created in the placed folders.
        let placed: BTreeSet<String> = self.files.iter().map(|f| f.rel.to_lowercase()).collect();
        let mut now = BTreeSet::new();
        let mut cased = Vec::new();
        for dir in &self.dirs {
            list_files_cased(&join(&self.target, dir), dir, &mut cased);
        }
        for rel in cased {
            let key = rel.to_lowercase();
            if !now.insert(key.clone()) || placed.contains(&key) || self.before.contains(&key) {
                continue;
            }
            match keep(&join(&self.target, &rel), &join(&self.save_to, &rel), true) {
                Ok(()) => kept.push(rel),
                Err(e) => first_error = first_error.or(Some(e)),
            }
        }
        match first_error {
            Some(e) => Err(e),
            None => Ok(kept),
        }
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| p.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
    norm(a) == norm(b)
}

/// Whether the file at `dest` is no longer the one placed from `source`: another size or
/// time, and other bytes (a hard link edited in place is the source itself: unchanged).
fn changed(source: &Path, dest: &Path) -> bool {
    let (Ok(a), Ok(b)) = (std::fs::metadata(source), std::fs::metadata(dest)) else { return false };
    if a.len() == b.len() && a.modified().ok() == b.modified().ok() {
        return false;
    }
    std::fs::read(source).ok() != std::fs::read(dest).ok()
}

/// Copy (`moved`: move) `from` to `to`, replacing what is there.
fn keep(from: &Path, to: &Path, moved: bool) -> Result<()> {
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir).at(dir)?;
    }
    if moved && std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    std::fs::copy(from, to).at(from)?;
    if moved {
        std::fs::remove_file(from).at(from)?;
    }
    Ok(())
}

/// The files below `dir`, as lowercase paths starting with `rel` (`/` separated).
fn list_files(dir: &Path, rel: &str, out: &mut BTreeSet<String>) {
    let mut cased = Vec::new();
    list_files_cased(dir, rel, &mut cased);
    out.extend(cased.into_iter().map(|r| r.to_lowercase()));
}

/// The files below `dir`, as paths starting with `rel`, casing as on disk.
fn list_files_cased(dir: &Path, rel: &str, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.filter_map(|e| e.ok()) {
        let Ok(name) = entry.file_name().into_string() else { continue };
        let child = format!("{rel}/{name}");
        match entry.file_type() {
            Ok(t) if t.is_dir() => list_files_cased(&entry.path(), &child, out),
            Ok(_) => out.push(child),
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn places_for_the_run_and_keeps_what_the_game_wrote() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, mod_dir, save) = (tmp.path().join("game"), tmp.path().join("mod/Root"), tmp.path().join("ow/Root"));
        write(&game.join("SkyrimSE.exe"), "game");
        write(&game.join("d3d11.dll"), "system copy");
        write(&game.join("enbcache/old.bin"), "game's own");
        write(&mod_dir.join("d3d11.dll"), "enb");
        write(&mod_dir.join("enbseries/a.ini"), "a");
        write(&mod_dir.join("enbcache/x.bin"), "x");
        let files: Vec<PlannedFile> = ["d3d11.dll", "enbseries/a.ini", "enbcache/x.bin"]
            .iter()
            .map(|rel| PlannedFile { rel: (*rel).to_owned(), source: join(&mod_dir, rel) })
            .collect();

        let mut root = RootDeploy::new(tmp.path().join("state"), LinkMode::Copy);
        root.mount(&game, files, save.clone(), &game.join("Data")).unwrap();
        assert_eq!(fs::read_to_string(game.join("d3d11.dll")).unwrap(), "enb");
        // The game runs: a new cache file, a setting saved over the placed copy.
        write(&game.join("enbcache/new.bin"), "new");
        write(&game.join("enbseries/a.ini"), "edited");

        let mut kept = root.unmount().unwrap();
        kept.sort();
        assert_eq!(kept, ["enbcache/new.bin", "enbseries/a.ini"]);
        assert_eq!(fs::read_to_string(save.join("enbseries/a.ini")).unwrap(), "edited");
        assert_eq!(fs::read_to_string(save.join("enbcache/new.bin")).unwrap(), "new");
        // The game folder is as before the run.
        assert_eq!(fs::read_to_string(game.join("d3d11.dll")).unwrap(), "system copy");
        assert_eq!(fs::read_to_string(game.join("enbcache/old.bin")).unwrap(), "game's own");
        assert!(!game.join("enbcache/new.bin").exists() && !game.join("enbcache/x.bin").exists());
        assert!(!game.join("enbseries").exists());
        // The mod is untouched.
        assert_eq!(fs::read_to_string(mod_dir.join("enbseries/a.ini")).unwrap(), "a");
    }
}
