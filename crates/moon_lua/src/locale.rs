//! A plugin's translations: `locales/<lang>.json` in its folder, in the format of moon_vfs's
//! own locales (keys to text, nested objects joined with `.`, `{name}` placeholders).
//! `ctx.tr(key, args)` reads them in the UI language; labels of the manifest, the settings
//! and the dialogs that start with `@` are keys.

use std::{collections::BTreeMap, path::Path, rc::Rc};

use mlua::{Lua, Table};

use crate::api::bind;

/// Every language of one plugin: language code to key to text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Locales(BTreeMap<String, BTreeMap<String, String>>);

impl Locales {
    /// The `locales/*.json` of the plugin folder `dir`. A broken file is an error: its author
    /// wants to know, and the plugin falls back to keys silently otherwise.
    ///
    /// # Errors
    /// A file that is not JSON of objects and strings.
    pub fn load(dir: &Path) -> Result<Self, String> {
        let mut out = BTreeMap::new();
        for entry in std::fs::read_dir(dir.join("locales")).into_iter().flatten().filter_map(Result::ok) {
            let path = entry.path();
            if path.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let Some(lang) = path.file_stem().map(|s| s.to_string_lossy().to_lowercase()) else { continue };
            let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let json: serde_json::Value =
                serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
            let mut keys = BTreeMap::new();
            flatten("", &json, &mut keys).map_err(|e| format!("{}: {e}", path.display()))?;
            out.insert(lang, keys);
        }
        Ok(Self(out))
    }

    /// The text of `key` in `lang` (`ja-JP` also tries `ja`), else English.
    pub fn text(&self, lang: &str, key: &str) -> Option<&str> {
        let lang = lang.to_lowercase();
        let base = lang.split(['-', '_']).next().unwrap_or("");
        [lang.as_str(), base, "en"].into_iter().find_map(|l| self.0.get(l)?.get(key)).map(String::as_str)
    }

    /// A label as shown: `@key` is looked up (the key itself when missing), anything else is
    /// plain text.
    pub fn label(&self, lang: &str, label: &str) -> String {
        match label.strip_prefix('@') {
            Some(key) => self.text(lang, key).unwrap_or(key).to_owned(),
            None => label.to_owned(),
        }
    }
}

fn flatten(prefix: &str, json: &serde_json::Value, out: &mut BTreeMap<String, String>) -> Result<(), String> {
    match json {
        serde_json::Value::String(s) => {
            out.insert(prefix.to_owned(), s.clone());
        }
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                let key = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
                flatten(&key, v, out)?;
            }
        }
        _ => return Err(format!("`{prefix}`: only texts and objects of them")),
    }
    Ok(())
}

/// `{name}` in `text` replaced by `args.name`.
fn fill(text: &str, args: Option<&Table>) -> mlua::Result<String> {
    let Some(args) = args else { return Ok(text.to_owned()) };
    let mut out = text.to_owned();
    for pair in args.pairs::<String, mlua::Value>() {
        let (k, v) = pair?;
        let v = match v {
            mlua::Value::String(s) => s.to_str()?.to_owned(),
            other => other.to_string()?,
        };
        out = out.replace(&format!("{{{k}}}"), &v);
    }
    Ok(out)
}

/// The running call's language and translations (Lua app data).
pub(crate) struct Tr {
    pub(crate) lang: String,
    pub(crate) locales: Rc<Locales>,
}

/// `@key` labels of a dialog in the running call's language.
pub(crate) fn label(lua: &Lua, text: &str) -> String {
    match lua.app_data_ref::<Tr>() {
        Some(tr) => tr.locales.label(&tr.lang, text),
        None => text.strip_prefix('@').unwrap_or(text).to_owned(),
    }
}

/// Add `ctx.tr`.
pub(crate) fn add(lua: &Lua, ctx: &Table) -> mlua::Result<()> {
    bind::function(lua, ctx, "moon.Ctx", "tr", |lua, (key, args): (String, Option<Table>)| {
        let text = match lua.app_data_ref::<Tr>() {
            Some(tr) => tr.locales.text(&tr.lang, &key).unwrap_or(&key).to_owned(),
            None => key,
        };
        fill(&text, args.as_ref())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_to_the_base_language_then_english_then_the_key() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("locales")).unwrap();
        std::fs::write(tmp.path().join("locales/en.json"), r#"{ "a": "A", "g": { "b": "B {n}" } }"#).unwrap();
        std::fs::write(tmp.path().join("locales/ja.json"), r#"{ "a": "エー" }"#).unwrap();
        let l = Locales::load(tmp.path()).unwrap();
        assert_eq!(l.text("ja-JP", "a"), Some("エー"));
        assert_eq!(l.text("ja", "g.b"), Some("B {n}"));
        assert_eq!(l.label("ja", "@missing"), "missing");
        assert_eq!(l.label("ja", "plain"), "plain");
        let lua = Lua::new();
        let args = lua.create_table().unwrap();
        args.set("n", 3).unwrap();
        assert_eq!(fill("B {n}", Some(&args)).unwrap(), "B 3");
        std::fs::write(tmp.path().join("locales/de.json"), r#"{ "a": 1 }"#).unwrap();
        assert!(Locales::load(tmp.path()).is_err());
    }
}
