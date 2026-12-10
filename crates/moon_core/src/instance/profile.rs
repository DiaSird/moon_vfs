//! A profile: one mod list (order + enabled state) of an instance.
//!
//! Stored as MO2's `modlist.txt` so profiles stay interchangeable with MO2 (see `mo2`).

use std::path::{Path, PathBuf};

use crate::{
    ModList,
    error::{IoAt as _, Result},
    mo2::modlist_txt,
};

pub(crate) const MODLIST_FILE: &str = "modlist.txt";

#[derive(Debug, Clone)]
pub struct Profile {
    pub name: String,
    pub dir: PathBuf,
    pub mods: ModList,
}

impl Profile {
    pub(crate) fn empty(name: &str, dir: PathBuf) -> Self {
        Self { name: name.to_owned(), dir, mods: ModList::new() }
    }

    /// Read `<dir>/modlist.txt`; a profile without one has an empty list.
    pub(crate) fn load(name: &str, dir: PathBuf) -> Result<Self> {
        let file = dir.join(MODLIST_FILE);
        let mods = match std::fs::read_to_string(&file) {
            Ok(text) => modlist_txt::parse(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => ModList::new(),
            Err(e) => return Err(e).at(file),
        };
        Ok(Self { name: name.to_owned(), dir, mods })
    }

    /// Write `modlist.txt` atomically.
    ///
    /// Written to a temporary file and renamed: the grid saves after every edit, and a crash
    /// in the middle of a write must not leave a truncated list behind.
    ///
    /// # Errors
    /// Fails when the file cannot be written.
    pub fn save(&self) -> Result<()> {
        write_atomic(&self.dir.join(MODLIST_FILE), &modlist_txt::write(&self.mods))
    }
}

pub(crate) fn write_atomic(path: &Path, text: &str) -> Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).at(&tmp)?;
    std::fs::rename(&tmp, path).at(path)
}
