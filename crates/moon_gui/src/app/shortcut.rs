//! Shortcuts that start a program of an instance through moon_vfs, as MO2's shortcut
//! button does: on the tool bar, the desktop or the Start menu.
//!
//! A desktop or Start menu shortcut runs `moon_vfs --instance <name> --run <title>`: the
//! instance opens and the program starts with the virtual file system, like a click on Run.

use moon_i18n::{k, t};
use std::path::PathBuf;

/// Where a shortcut goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Desktop,
    StartMenu,
}

impl Place {
    fn dir(self) -> Option<PathBuf> {
        match self {
            Self::Desktop => dirs::desktop_dir(),
            Self::StartMenu => dirs::data_dir().map(|d| d.join("Microsoft/Windows/Start Menu/Programs")),
        }
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Desktop => t(k::status::SHORTCUT_DESKTOP),
            Self::StartMenu => t(k::status::SHORTCUT_START_MENU),
        }
    }
}

/// The command line arguments a shortcut passes.
pub(crate) fn arguments(instance: &str, title: &str) -> String {
    format!("--instance \"{instance}\" --run \"{title}\"")
}

/// Create `<place>/<instance> - <title>.lnk`, with the program's icon. Returns its path.
pub(crate) fn create(place: Place, instance: &str, title: &str, icon: &std::path::Path) -> Result<PathBuf, String> {
    let dir = place.dir().ok_or_else(|| format!("no {} folder", place.label()))?;
    // Characters Windows does not allow in file names.
    let name: String = format!("{instance} - {title}")
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    let path = dir.join(format!("{name}.lnk"));
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    write(&exe, &arguments(instance, title), icon, &path)?;
    Ok(path)
}

#[cfg(windows)]
fn write(exe: &std::path::Path, args: &str, icon: &std::path::Path, path: &std::path::Path) -> Result<(), String> {
    let mut link = mslnk::ShellLink::new(exe).map_err(|e| e.to_string())?;
    link.set_arguments(Some(args.to_owned()));
    link.set_working_dir(exe.parent().map(|d| d.display().to_string()));
    if icon.is_file() {
        link.set_icon_location(Some(icon.display().to_string()));
    }
    link.create_lnk(path).map_err(|e| e.to_string())
}

#[cfg(not(windows))]
fn write(_: &std::path::Path, _: &str, _: &std::path::Path, _: &std::path::Path) -> Result<(), String> {
    Err("shortcuts are only supported on Windows".to_owned())
}

/// What the command line asks for: `--instance <name>`, `--run <program title>` and an
/// `nxm://` link.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Startup {
    pub(crate) instance: Option<String>,
    pub(crate) run: Option<String>,
    /// An `nxm://` link: the browser's "Mod Manager Download".
    pub(crate) nxm: Option<String>,
}

impl Startup {
    pub(crate) fn parse(args: impl IntoIterator<Item = String>) -> Self {
        let mut startup = Self::default();
        let mut args = args.into_iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--instance" | "-i" => startup.instance = args.next(),
                "--run" | "-r" => startup.run = args.next(),
                link if link.get(..6).is_some_and(|s| s.eq_ignore_ascii_case("nxm://")) => {
                    startup.nxm = Some(link.to_owned());
                }
                _ => {}
            }
        }
        startup
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_shortcut_arguments() {
        let args = ["--instance", "Skyrim SE", "--run", "SKSE"].map(String::from);
        let startup = Startup::parse(args);
        assert_eq!(startup.instance.as_deref(), Some("Skyrim SE"));
        assert_eq!(startup.run.as_deref(), Some("SKSE"));
        assert_eq!(Startup::parse([]), Startup::default());
        let link = Startup::parse(["NXM://skyrimspecialedition/mods/1/files/2".to_owned()]).nxm;
        assert_eq!(link.as_deref(), Some("NXM://skyrimspecialedition/mods/1/files/2"));
    }
}
