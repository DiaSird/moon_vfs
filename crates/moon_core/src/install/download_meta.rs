//! MO2's `<archive>.meta` beside a download: the Nexus mod name, version and id the download
//! came with, better than what the file name tells.

use std::path::{Path, PathBuf};

use super::Guess;
use crate::mo2::ini::Ini;

/// What the downloads tab shows of a `.meta`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadInfo {
    /// Nexus game domain and mod id, when the download came from Nexus.
    pub nexus: Option<(String, u64)>,
    /// Hidden from the list (MO2's `removed`).
    pub hidden: bool,
}

/// `<archive>.meta`.
pub fn meta_path(archive: &Path) -> PathBuf {
    let mut name = archive.as_os_str().to_owned();
    name.push(".meta");
    PathBuf::from(name)
}

/// The `.meta` of a download; defaults without one.
pub fn info(archive: &Path) -> DownloadInfo {
    std::fs::read_to_string(meta_path(archive)).map(|text| parse_info(&text)).unwrap_or_default()
}

fn parse_info(text: &str) -> DownloadInfo {
    let ini = Ini::parse(text);
    let get = |key| ini.get("General", key).filter(|v| !v.is_empty());
    let id = get("modID").and_then(|id| id.parse().ok()).filter(|&id| id > 0);
    DownloadInfo {
        nexus: get("gameName").zip(id),
        hidden: get("removed").is_some_and(|v| v.eq_ignore_ascii_case("true")),
    }
}

/// The `.meta` text with the download hidden or shown again; MO2 reads the same key. A
/// download without one gets a `.meta` holding only that.
pub fn with_hidden(archive: &Path, hidden: bool) -> (PathBuf, String) {
    let path = meta_path(archive);
    let mut ini = std::fs::read_to_string(&path).map(|text| Ini::parse(&text)).unwrap_or_default();
    ini.set_raw("General", "removed", hidden.to_string());
    (path, ini.to_string())
}

/// The guess from `<archive>.meta`, if it names the mod.
pub(super) fn read(archive: &Path) -> Option<Guess> {
    let text = std::fs::read_to_string(meta_path(archive)).ok()?;
    parse(&text)
}

fn parse(text: &str) -> Option<Guess> {
    let value = |key: &str| {
        text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('=')).map(|v| v.trim().trim_matches('"').to_owned())
    };
    let name = value("modName").filter(|n| !n.is_empty()).or_else(|| value("name").filter(|n| !n.is_empty()))?;
    Some(Guess {
        name,
        version: value("version").unwrap_or_default(),
        nexus_id: value("modID").and_then(|id| id.parse().ok()).filter(|&id| id > 0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_mo2_download_meta() {
        let g = parse(
            "[General]\ngameName=skyrimse\nmodID=12604\nfileID=1\nname=SkyUI main\nmodName=SkyUI\nversion=5.2SE\n",
        );
        assert_eq!(g, Some(Guess { name: "SkyUI".into(), version: "5.2SE".into(), nexus_id: Some(12604) }));
        let g = parse("[General]\nmodID=0\nname=Some File\n").unwrap();
        assert_eq!((g.name.as_str(), g.nexus_id), ("Some File", None));
        assert_eq!(parse("[General]\nmodID=3\n"), None);
    }

    #[test]
    fn hiding_keeps_the_rest_of_the_meta() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.7z");
        assert_eq!(info(&archive), DownloadInfo::default());
        std::fs::write(meta_path(&archive), "[General]\ngameName=skyrimse\nmodID=12604\n").unwrap();
        let (path, text) = with_hidden(&archive, true);
        std::fs::write(path, text).unwrap();
        let shown = info(&archive);
        assert_eq!(shown, DownloadInfo { nexus: Some(("skyrimse".into(), 12604)), hidden: true });
        assert!(!parse_info(&with_hidden(&archive, false).1).hidden);
    }
}
