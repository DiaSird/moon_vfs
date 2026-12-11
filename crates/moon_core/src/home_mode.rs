//! Where the home is: beside the executable (portable, carried with it) or in the user's
//! data folder (`%LOCALAPPDATA%\moon_vfs`, `~/Library/Application Support/moon_vfs`,
//! `~/.local/share/moon_vfs`). One home, moved between the two on request, as xbolt does:
//! no separate global and portable instances as in MO2.
//!
//! The choice lives in `<config dir>/moon_vfs/storage.json`, outside the store: it says
//! where the store is. The store is open while the program runs, so a move is recorded
//! there and done at the next start, before the store opens.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    AppHome,
    error::{Error, IoAt as _, Result},
    home::{HOME_DIR_NAME, HOME_ENV},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HomeMode {
    Portable,
    User,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Choice {
    mode: Option<HomeMode>,
    /// The home to move to the folder of `mode` at the next start.
    #[serde(default)]
    move_from: Option<PathBuf>,
}

fn choice_file() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("moon_vfs").join("storage.json"))
}

fn read_choice() -> Choice {
    choice_file()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn write_choice(choice: &Choice) -> Result<()> {
    let file = choice_file().ok_or_else(|| Error::Invalid("no configuration folder".into()))?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).at(dir)?;
    }
    let text = serde_json::to_string_pretty(choice).map_err(|e| Error::Invalid(e.to_string()))?;
    std::fs::write(&file, text).at(&file)
}

/// The home folder of `mode`.
pub fn dir_of(mode: HomeMode) -> Option<PathBuf> {
    match mode {
        HomeMode::Portable => Some(std::env::current_exe().ok()?.parent()?.join(HOME_DIR_NAME)),
        HomeMode::User => Some(dirs::data_local_dir()?.join("moon_vfs")),
    }
}

/// The mode in use: the one chosen, portable until a choice is made (as before there was one).
pub fn mode() -> HomeMode {
    read_choice().mode.unwrap_or(HomeMode::Portable)
}

/// Whether a move waits for the next start: where to.
pub fn pending_move() -> Option<HomeMode> {
    let choice = read_choice();
    choice.move_from.and(choice.mode)
}

/// Move the home to the folder of `to` at the next start (`from`: the home in use).
///
/// # Errors
/// The choice cannot be saved.
pub fn request_move(from: &Path, to: HomeMode) -> Result<()> {
    write_choice(&Choice { mode: Some(to), move_from: Some(from.to_path_buf()) })
}

/// Forget a requested move: the home stays where it is.
///
/// # Errors
/// The choice cannot be saved.
pub fn cancel_move(current: HomeMode) -> Result<()> {
    write_choice(&Choice { mode: Some(current), move_from: None })
}

impl AppHome {
    /// The home: `$MOON_VFS_HOME` if set, else the folder of the chosen [`HomeMode`], after a
    /// move requested last time. Returns the home and the move's error, to show (the old
    /// home is used then).
    ///
    /// # Errors
    /// The home cannot be opened.
    pub fn locate() -> Result<(Self, Option<String>)> {
        if let Some(root) = std::env::var_os(HOME_ENV) {
            return Ok((Self::open(root)?, None));
        }
        let mut choice = read_choice();
        let mut error = None;
        if let (Some(from), Some(to)) = (choice.move_from.take(), choice.mode) {
            if let Err(e) = move_home(&from, to) {
                error = Some(e.to_string());
                // Back to where the data still is.
                choice.mode =
                    [HomeMode::Portable, HomeMode::User].into_iter().find(|&m| dir_of(m).as_deref() == Some(&from));
            }
            write_choice(&choice)?;
        }
        let mode = choice.mode.unwrap_or(HomeMode::Portable);
        let root = dir_of(mode).ok_or_else(|| Error::Invalid("no folder for the home".into()))?;
        Ok((Self::open(root)?, error))
    }
}

/// Move `from` to the folder of `to`.
fn move_home(from: &Path, to: HomeMode) -> Result<()> {
    let dest = dir_of(to).ok_or_else(|| Error::Invalid("no folder for the home".into()))?;
    move_dir(from, &dest)
}

/// Move the home `from` to `dest`; a `dest` that already holds something is used as it is
/// (and `from` stays). Across drives: copied, then removed; a failed copy is undone.
fn move_dir(from: &Path, dest: &Path) -> Result<()> {
    let empty = std::fs::read_dir(dest).map_or(true, |mut d| d.next().is_none());
    if dest == from || !empty || !from.is_dir() {
        return Ok(());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).at(parent)?;
    }
    // An empty folder in the way would fail the rename.
    let _ = std::fs::remove_dir(dest);
    if std::fs::rename(from, dest).is_err() {
        if let Err(e) = crate::copy_dir(from, dest) {
            // Half a home would be taken for the home at the next start.
            let _ = std::fs::remove_dir_all(dest);
            return Err(e);
        }
        std::fs::remove_dir_all(from).at(from)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn moves_into_an_empty_folder_and_keeps_a_used_one() {
        let tmp = tempfile::tempdir().unwrap();
        let (from, dest) = (tmp.path().join("a/.moon_vfs"), tmp.path().join("b/moon_vfs"));
        fs::create_dir_all(from.join("instances/I")).unwrap();
        fs::write(from.join("moon_vfs.db"), b"db").unwrap();
        fs::create_dir_all(&dest).unwrap();
        move_dir(&from, &dest).unwrap();
        assert!(dest.join("instances/I").is_dir() && !from.exists());

        // Back, onto a folder that holds a home already: nothing moves.
        fs::create_dir_all(&from).unwrap();
        fs::write(from.join("moon_vfs.db"), b"other").unwrap();
        move_dir(&dest, &from).unwrap();
        assert_eq!(fs::read(from.join("moon_vfs.db")).unwrap(), b"other");
        assert!(dest.is_dir());
    }
}
