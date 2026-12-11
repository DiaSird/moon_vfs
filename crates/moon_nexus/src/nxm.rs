//! `nxm://` links: the site's "Mod Manager Download" button opens one in the registered
//! manager. Its key and expiry let a free account get the file's download link.
//!
//! `nxm://skyrimspecialedition/mods/266/files/1000?key=abc&expires=1700000000&user_id=7`

use crate::{Error, Result};

/// A parsed `nxm://` link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NxmLink {
    /// The game's site name, lowercase.
    pub game: String,
    pub mod_id: u64,
    pub file_id: u64,
    /// Present on links from the button; collections and premium links may lack them.
    pub key: Option<String>,
    pub expires: Option<u64>,
    pub user_id: Option<u64>,
}

impl NxmLink {
    /// Read a link as the browser hands it over.
    ///
    /// # Errors
    ///
    /// Not `nxm://<game>/mods/<id>/files/<id>`.
    pub fn parse(link: &str) -> Result<Self> {
        let bad = || Error::BadLink(link.to_owned());
        let rest = link.trim();
        let rest = rest.get(..6).filter(|s| s.eq_ignore_ascii_case("nxm://")).map(|_| &rest[6..]).ok_or_else(bad)?;
        let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
        let parts: Vec<&str> = path.trim_end_matches('/').split('/').collect();
        let [game, "mods", mod_id, "files", file_id] = parts[..] else { return Err(bad()) };
        let mut out = Self {
            game: game.to_ascii_lowercase(),
            mod_id: mod_id.parse().map_err(|_| bad())?,
            file_id: file_id.parse().map_err(|_| bad())?,
            key: None,
            expires: None,
            user_id: None,
        };
        if out.game.is_empty() {
            return Err(bad());
        }
        for pair in query.split('&') {
            let Some((name, value)) = pair.split_once('=') else { continue };
            match name {
                "key" if !value.is_empty() => out.key = Some(value.to_owned()),
                "expires" => out.expires = value.parse().ok(),
                "user_id" => out.user_id = value.parse().ok(),
                _ => {}
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_download_button_link() {
        let link = NxmLink::parse("nxm://SkyrimSpecialEdition/mods/266/files/1000?key=abc&expires=17&user_id=7")
            .expect("valid link");
        assert_eq!(link.game, "skyrimspecialedition");
        assert_eq!((link.mod_id, link.file_id), (266, 1000));
        assert_eq!(link.key.as_deref(), Some("abc"));
        assert_eq!((link.expires, link.user_id), (Some(17), Some(7)));
    }

    #[test]
    fn a_link_without_a_key_still_names_the_file() {
        let link = NxmLink::parse("nxm://fallout4/mods/1/files/2").expect("valid link");
        assert_eq!((link.mod_id, link.file_id, link.key), (1, 2, None));
    }

    #[test]
    fn rejects_other_links() {
        for bad in
            ["https://x/mods/1/files/2", "nxm://fallout4/mods/x/files/2", "nxm://fallout4/collections/abc", "nxm://"]
        {
            assert!(NxmLink::parse(bad).is_err(), "{bad}");
        }
    }
}
