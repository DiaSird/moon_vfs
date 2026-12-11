//! MO2's `<archive>.meta` beside a download: the Nexus mod name, version and id the download
//! came with, better than what the file name tells.

use std::path::Path;

use super::Guess;

/// The guess from `<archive>.meta`, if it names the mod.
pub(super) fn read(archive: &Path) -> Option<Guess> {
    let mut name = archive.as_os_str().to_owned();
    name.push(".meta");
    let text = std::fs::read_to_string(Path::new(&name)).ok()?;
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
}
