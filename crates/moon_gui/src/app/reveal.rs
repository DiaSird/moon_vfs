//! "Reveal": show a file selected in the system's file manager.

use std::{io, path::Path};

/// Open the file manager on `path`'s folder with `path` selected. Where the file manager has
/// no way to select (most Linux ones), the folder is opened.
///
/// # Errors
/// Fails when the file manager cannot be started.
pub(crate) fn reveal(path: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        // `explorer /select,<path>` takes the rest of the command line as is: a quoted path
        // with backslashes, passed raw (Rust's quoting of `arg` is not what explorer parses).
        let native = path.to_string_lossy().replace('/', "\\");
        std::process::Command::new("explorer").raw_arg(format!("/select,\"{native}\"")).spawn().map(drop)
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg("-R").arg(path).spawn().map(drop)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let dir = if path.is_dir() { path } else { path.parent().unwrap_or(path) };
        open::that_detached(dir)
    }
}
