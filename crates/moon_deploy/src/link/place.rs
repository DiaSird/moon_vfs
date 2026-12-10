//! Putting one file into the target directory.

use std::{fs, io, path::Path};

use serde::{Deserialize, Serialize};

/// How a mod file appears in the game directory.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkMode {
    /// Hard link, or a copy when source and target are on different volumes.
    ///
    /// The default: instant, no extra disk space, and games cannot tell it from a real file
    /// (some refuse symlinks). Editing the deployed file edits the mod file, which is what MO2
    /// users expect from the VFS too.
    #[default]
    Hardlink,
    /// Symbolic link, or a copy when not permitted (Windows without developer mode).
    Symlink,
    /// Always copy: slow, but works on every file system.
    Copy,
}

/// Place `source` at `dest` (which must not exist) using `mode`, falling back to a copy.
pub(super) fn place(source: &Path, dest: &Path, mode: LinkMode) -> io::Result<()> {
    let linked = match mode {
        LinkMode::Hardlink => fs::hard_link(source, dest),
        LinkMode::Symlink => symlink(source, dest),
        LinkMode::Copy => return fs::copy(source, dest).map(drop),
    };
    // Any link error (other volume, no privilege, FAT32) falls back to the slow but universal way.
    linked.or_else(|_| fs::copy(source, dest).map(drop))
}

#[cfg(unix)]
fn symlink(source: &Path, dest: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(source, dest)
}

#[cfg(windows)]
fn symlink(source: &Path, dest: &Path) -> io::Result<()> {
    std::os::windows::fs::symlink_file(source, dest)
}

#[cfg(not(any(unix, windows)))]
fn symlink(_: &Path, _: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// Move a file, also across volumes (rename cannot).
pub(super) fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(dir) = to.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::rename(from, to).or_else(|_| {
        fs::copy(from, to)?;
        fs::remove_file(from)
    })
}
