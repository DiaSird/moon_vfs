// SPDX-License-Identifier: GPL-3.0-or-later
//
// Written with reference to Reloaded-II (GPL-3.0, https://github.com/Reloaded-Project/Reloaded-II):
// - source/Reloaded.Mod.Loader.Update/Providers/GameBanana/Structures/GameBananaMod.cs (the
//   API v7 requests, the fields read, the `R2:` download links of the Reloaded-II
//   integration)
// - source/Reloaded.Mod.Loader.Update/Providers/GameBanana/GameBananaPackageProvider.cs (a
//   file is offered when GameBanana's Reloaded-II integration names it)
// - source/Reloaded.Mod.Loader.Update/Providers/GameBanana/GameBananaPackageProviderFactory.cs
//   (the game's id in `PluginData.GBPackageProvider.GameId` of its `AppConfig.json`)

//! Browsing a game's mods on [GameBanana](https://gamebanana.com), as Reloaded-II's
//! "Download Mods" does: the requests to make and their answers, parsed. No network here: the
//! caller fetches (and shows) what these name.

use serde::Deserialize;

/// The categories Reloaded-II searches (mods, sounds, works in progress).
pub const CATEGORIES: [&str; 3] = ["Mod", "Sound", "Wip"];
/// Items per request (GameBanana's maximum for API v7).
pub const PER_PAGE: u32 = 50;
const FIELDS: &str = "_idRow,_sName,_aFiles,_aModManagerIntegrations,_sText,_aPreviewMedia,_aSubmitter,_sProfileUrl,_nViewCount,_nLikeCount,_nDownloadCount";
/// The prefix of a Reloaded-II download link.
const RELOADED_PROTOCOL: &str = "R2:";

/// The search request of `page` (from 1) in `category` for `game`: the newest mods, or those
/// whose name contains `text`.
pub fn search_url(game: u32, category: &str, page: u32, text: &str) -> String {
    let text = text.trim();
    let common = format!("_nPerpage={PER_PAGE}&_nPage={page}&_csvProperties={FIELDS}");
    if text.is_empty() {
        format!("https://gamebanana.com/apiv7/{category}/ByGame?{common}&_aGameRowIds[]={game}")
    } else {
        format!("https://gamebanana.com/apiv7/{category}/ByName?{common}&_sName=*{}*&_idGameRow={game}", encode(text))
    }
}

/// `text` for a query string.
fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A mod on GameBanana.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Mod {
    pub id: u64,
    pub name: String,
    /// The description as plain text.
    pub text: String,
    /// The mod's page.
    pub page: String,
    pub author: String,
    pub likes: u64,
    pub downloads: u64,
    pub views: u64,
    /// Preview pictures: `(thumbnail, full size)` URLs.
    pub images: Vec<(String, String)>,
    /// The files Reloaded-II would install.
    pub files: Vec<File>,
}

/// A downloadable file of a mod.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct File {
    pub id: u64,
    pub name: String,
    pub size: u64,
    pub description: String,
    /// Where to download it.
    pub url: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawMod {
    #[serde(rename = "_idRow")]
    id: u64,
    #[serde(rename = "_sName")]
    name: Option<String>,
    #[serde(rename = "_sText")]
    text: Option<String>,
    #[serde(rename = "_sProfileUrl")]
    page: Option<String>,
    #[serde(rename = "_aSubmitter")]
    submitter: Option<RawSubmitter>,
    #[serde(rename = "_nLikeCount")]
    likes: u64,
    #[serde(rename = "_nDownloadCount")]
    downloads: u64,
    #[serde(rename = "_nViewCount")]
    views: u64,
    #[serde(rename = "_aPreviewMedia")]
    preview: Option<RawPreview>,
    #[serde(rename = "_aFiles")]
    files: Option<Vec<RawFile>>,
    /// File id → integrations; GameBanana sends `[]` when there are none.
    #[serde(rename = "_aModManagerIntegrations")]
    integrations: Option<serde_json::Value>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawSubmitter {
    #[serde(rename = "_sName")]
    name: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawPreview {
    #[serde(rename = "_aImages")]
    images: Vec<RawImage>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawImage {
    #[serde(rename = "_sBaseUrl")]
    base: String,
    #[serde(rename = "_sFile")]
    file: String,
    #[serde(rename = "_sFile220")]
    file220: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawFile {
    #[serde(rename = "_idRow")]
    id: u64,
    #[serde(rename = "_sFile")]
    name: String,
    #[serde(rename = "_nFilesize")]
    size: u64,
    #[serde(rename = "_sDescription")]
    description: String,
}

/// The mods of a search answer (a JSON array); an answer that is not one gives none. Each
/// record is read alone: one the site writes oddly (an empty object sent as `[]`) is left out,
/// not the whole page.
pub fn parse(bytes: &[u8]) -> Vec<Mod> {
    let raw: Vec<serde_json::Value> = serde_json::from_slice(bytes).unwrap_or_default();
    raw.into_iter()
        .filter_map(|record| {
            let mut record = record;
            // An empty object comes as `[]`: as if absent.
            if let Some(map) = record.as_object_mut() {
                map.retain(|_, v| !v.as_array().is_some_and(Vec::is_empty));
            }
            serde_json::from_value::<RawMod>(record).ok()
        })
        .map(Mod::from)
        .filter(|m| !m.files.is_empty())
        .collect()
}

impl From<RawMod> for Mod {
    fn from(raw: RawMod) -> Self {
        let files = raw.files.unwrap_or_default();
        let mut out_files = Vec::new();
        if let Some(serde_json::Value::Object(map)) = &raw.integrations {
            for (file_id, list) in map {
                let urls = list.as_array().into_iter().flatten().filter_map(|i| i.get("_sDownloadUrl")?.as_str());
                for url in urls {
                    let Some(url) = reloaded_url(url) else { continue };
                    let Some(file) = files.iter().find(|f| f.id.to_string() == *file_id) else { continue };
                    out_files.push(File {
                        id: file.id,
                        name: file.name.clone(),
                        size: file.size,
                        description: file.description.clone(),
                        url: url.to_owned(),
                    });
                }
            }
        }
        out_files.sort_by_key(|f| std::cmp::Reverse(f.id));
        let images = raw
            .preview
            .map(|p| p.images)
            .unwrap_or_default()
            .into_iter()
            .filter(|i| !i.base.is_empty() && !i.file.is_empty())
            .map(|i| {
                let full = format!("{}/{}", i.base, i.file);
                let thumb = i.file220.map_or_else(|| full.clone(), |t| format!("{}/{t}", i.base));
                (thumb, full)
            })
            .collect();
        Self {
            id: raw.id,
            name: raw.name.unwrap_or_default(),
            text: plain_text(raw.text.as_deref().unwrap_or_default()),
            page: raw.page.unwrap_or_default(),
            author: raw.submitter.map(|s| s.name).unwrap_or_default(),
            likes: raw.likes,
            downloads: raw.downloads,
            views: raw.views,
            images,
            files: out_files,
        }
    }
}

/// The download link of a Reloaded-II integration (`R2:https://...`), without the prefix.
fn reloaded_url(url: &str) -> Option<&str> {
    let head = url.get(..RELOADED_PROTOCOL.len())?;
    head.eq_ignore_ascii_case(RELOADED_PROTOCOL).then(|| &url[RELOADED_PROTOCOL.len()..])
}

/// HTML as plain text: tags dropped, line breaks kept, entities decoded.
pub fn plain_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            rest = "";
            break;
        };
        let tag = rest[start + 1..start + end].trim_start_matches('/').to_ascii_lowercase();
        let name = tag.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
        if matches!(name, "br" | "p" | "div" | "li" | "h1" | "h2" | "h3" | "h4" | "tr") && !out.ends_with('\n') {
            out.push('\n');
        }
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    let decoded = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    let mut text = String::with_capacity(decoded.len());
    for line in decoded.lines().map(str::trim) {
        if line.is_empty() && (text.is_empty() || text.ends_with("\n\n")) {
            continue;
        }
        text.push_str(line);
        text.push('\n');
    }
    text.trim_end().to_owned()
}

/// The game's GameBanana id from its `AppConfig.json` (`PluginData.GBPackageProvider.GameId`).
pub fn game_id(app_config: &[u8]) -> Option<u32> {
    let json: serde_json::Value = serde_json::from_slice(crate::text::strip_bom(app_config)).ok()?;
    let id = json.get("PluginData")?.get("GBPackageProvider")?.get("GameId")?;
    id.as_u64().and_then(|v| u32::try_from(v).ok()).or_else(|| id.as_str()?.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: &str = r#"[{
        "_idRow": 7, "_sName": "Mod A", "_sText": "Line<br>two &amp; <b>bold</b>",
        "_sProfileUrl": "https://gamebanana.com/mods/7", "_nLikeCount": 3, "_nDownloadCount": 9,
        "_aSubmitter": {"_sName": "someone"},
        "_aPreviewMedia": {"_aImages": [{"_sBaseUrl": "https://img/ss", "_sFile": "a.jpg", "_sFile220": "220-a.jpg"}]},
        "_aFiles": [{"_idRow": 11, "_sFile": "a.7z", "_nFilesize": 100}, {"_idRow": 12, "_sFile": "meta.json"}],
        "_aModManagerIntegrations": {"11": [{"_sDownloadUrl": "R2:https://gamebanana.com/mmdl/11"},
                                            {"_sDownloadUrl": "https://other/manager"}]}
    }, {
        "_idRow": 8, "_sName": "No Reloaded file", "_aFiles": [{"_idRow": 1, "_sFile": "x.zip"}],
        "_aModManagerIntegrations": []
    }, {
        "_idRow": 9, "_sName": "Odd record", "_aPreviewMedia": [], "_aSubmitter": [],
        "_aFiles": [{"_idRow": 2, "_sFile": "b.7z"}],
        "_aModManagerIntegrations": {"2": [{"_sDownloadUrl": "R2:https://gamebanana.com/mmdl/2"}]}
    }]"#;

    #[test]
    fn mods_with_their_reloaded_files() {
        let mods = parse(ANSWER.as_bytes());
        assert_eq!(mods.len(), 2, "a mod without a Reloaded-II file is not offered");
        assert_eq!((mods[1].name.as_str(), mods[1].images.len()), ("Odd record", 0));
        let m = &mods[0];
        assert_eq!((m.id, m.name.as_str(), m.author.as_str(), m.likes), (7, "Mod A", "someone", 3));
        assert_eq!(m.text, "Line\ntwo & bold");
        assert_eq!(m.images, vec![("https://img/ss/220-a.jpg".to_owned(), "https://img/ss/a.jpg".to_owned())]);
        assert_eq!(m.files.len(), 1);
        assert_eq!((m.files[0].name.as_str(), m.files[0].url.as_str()), ("a.7z", "https://gamebanana.com/mmdl/11"));
        assert!(parse(b"{\"error\": 1}").is_empty());
    }

    #[test]
    fn requests_by_game_or_by_name() {
        assert!(search_url(5, "Mod", 2, " ").contains("/Mod/ByGame?_nPerpage=50&_nPage=2&"));
        let by_name = search_url(5, "Wip", 1, "a b");
        assert!(
            by_name.contains("/Wip/ByName?") && by_name.contains("_sName=*a%20b*") && by_name.contains("_idGameRow=5")
        );
    }

    #[test]
    fn the_game_id_from_the_app_config() {
        assert_eq!(game_id(br#"{"PluginData": {"GBPackageProvider": {"GameId": 16951}}}"#), Some(16951));
        assert_eq!(game_id(br#"{"PluginData": {}}"#), None);
    }
}
