//! UI translations.
//!
//! A translation is a JSON file of nested objects, so keys group by screen or feature
//! instead of one flat list that grows without order:
//!
//! ```json
//! { "menu": { "file": "File", "tools": { "paths": "Paths…" } } }
//! ```
//!
//! The nesting is flattened once at load (`menu.tools.paths`), so a lookup is one hash probe.
//! English is built in and is the fallback for every missing key, so a partial translation
//! works; a key missing from English too shows the key itself, which a test catches.
//!
//! Strings live for the whole program (`&'static str`): they are drawn every frame, and a
//! catalog is replaced only when the user picks another language, so the few kilobytes of the
//! previous one are leaked instead of being reference counted on every lookup.

use std::{
    path::Path,
    sync::{PoisonError, RwLock},
};

use rustc_hash::FxHashMap;
use serde_json::Value;

/// One language: flat key → text.
#[derive(Debug, Default)]
pub struct Catalog {
    texts: FxHashMap<Box<str>, &'static str>,
}

impl Catalog {
    /// Parse a translation file.
    ///
    /// # Errors
    /// When the text is not JSON or its top level is not an object.
    pub fn parse(json: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let Value::Object(_) = value else { return Err("a translation must be a JSON object".into()) };
        let mut texts = FxHashMap::default();
        flatten(&value, &mut String::new(), &mut texts);
        Ok(Self { texts })
    }

    pub fn get(&self, key: &str) -> Option<&'static str> {
        self.texts.get(key).copied()
    }

    /// Every key, for checks.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.texts.keys().map(|k| &**k)
    }
}

fn flatten(value: &Value, prefix: &mut String, out: &mut FxHashMap<Box<str>, &'static str>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let len = prefix.len();
                if !prefix.is_empty() {
                    prefix.push('.');
                }
                prefix.push_str(key);
                flatten(child, prefix, out);
                prefix.truncate(len);
            }
        }
        Value::String(text) => {
            out.insert(prefix.as_str().into(), Box::leak(text.clone().into_boxed_str()));
        }
        // Numbers, lists and nulls are not texts: skipped, so comments as `"_note": 1` work.
        _ => {}
    }
}

/// The built-in English texts: the fallback, and the reference for translators.
pub const ENGLISH_JSON: &str = include_str!("../locales/en.json");

/// Translations shipped with the program; a file of the same name in the user's locales
/// directory replaces one.
const BUILT_IN: [(&str, &str); 1] = [("ja", include_str!("../locales/ja.json"))];

struct State {
    english: &'static Catalog,
    current: Option<&'static Catalog>,
}

static STATE: RwLock<Option<State>> = RwLock::new(None);

fn english() -> &'static Catalog {
    // The built-in file is checked by a test, so it always parses.
    Box::leak(Box::new(Catalog::parse(ENGLISH_JSON).unwrap_or_default()))
}

/// Use `catalog` for every lookup from now on; `None` = English only.
pub fn set(catalog: Option<Catalog>) {
    let mut state = STATE.write().unwrap_or_else(PoisonError::into_inner);
    let english = state.as_ref().map_or_else(english, |s| s.english);
    *state = Some(State { english, current: catalog.map(|c| &*Box::leak(Box::new(c))) });
}

/// Load the language `lang` (a file stem such as `ja` or `pt-BR`) from `dir`, falling back
/// to its base language (`pt`) and then English. `en` (or a missing file) is English.
///
/// # Errors
/// When the file exists but cannot be read or parsed; English stays in use.
pub fn load(dir: &Path, lang: &str) -> Result<(), String> {
    let base = lang.split(['-', '_']).next().unwrap_or(lang);
    for name in [lang, base] {
        if name.eq_ignore_ascii_case("en") {
            break;
        }
        let path = dir.join(format!("{name}.json"));
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => match BUILT_IN.iter().find(|(l, _)| l.eq_ignore_ascii_case(name)) {
                Some((_, json)) => (*json).to_owned(),
                None => continue,
            },
        };
        let catalog = Catalog::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        set(Some(catalog));
        return Ok(());
    }
    set(None);
    Ok(())
}

/// The language of the system, as `ll` or `ll-CC` (for the "system" setting).
pub fn system_language() -> String {
    sys_locale::get_locale().unwrap_or_else(|| "en".into())
}

/// The languages available: built in and in `dir` (file stems), English first.
pub fn languages(dir: &Path) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let path = e.path();
            (path.extension()? == "json").then(|| path.file_stem()?.to_str().map(str::to_owned))?
        })
        .filter(|l| l != "en")
        .collect();
    found.extend(BUILT_IN.iter().map(|(l, _)| (*l).to_owned()));
    found.sort();
    found.dedup();
    found.insert(0, "en".into());
    found
}

/// The text of `key` in the current language, else English, else the key itself.
pub fn t(key: &str) -> &str {
    let state = STATE.read().unwrap_or_else(PoisonError::into_inner);
    let found = match &*state {
        Some(s) => s.current.and_then(|c| c.get(key)).or_else(|| s.english.get(key)),
        None => {
            drop(state);
            set(None);
            return t(key);
        }
    };
    found.unwrap_or(key)
}

/// [`t`] with `{name}` placeholders replaced: `tf("status.saved", &[("name", "Default")])`.
pub fn tf(key: &str, args: &[(&str, &str)]) -> String {
    let mut text = t(key).to_owned();
    for (name, value) in args {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_keys_are_flattened() {
        let c = Catalog::parse(r#"{ "menu": { "file": "Fichier", "tools": { "paths": "Chemins" } }, "_n": 1 }"#)
            .unwrap();
        assert_eq!(c.get("menu.file"), Some("Fichier"));
        assert_eq!(c.get("menu.tools.paths"), Some("Chemins"));
        assert_eq!(c.get("_n"), None);
    }

    #[test]
    fn english_parses_and_is_the_fallback() {
        assert!(Catalog::parse(ENGLISH_JSON).is_ok());
        for (lang, json) in BUILT_IN {
            let catalog = Catalog::parse(json).unwrap_or_else(|e| panic!("{lang}: {e}"));
            let english = Catalog::parse(ENGLISH_JSON).unwrap();
            // A built-in translation has no key English lacks (a typo would never show).
            for key in catalog.keys() {
                assert!(english.get(key).is_some(), "{lang}: unknown key {key}");
            }
        }
        set(Some(Catalog::parse(r#"{ "menu": { "file": { "title": "ファイル" } } }"#).unwrap()));
        assert_eq!(t("menu.file.title"), "ファイル");
        assert_eq!(t("menu.view.title"), "View");
        assert_eq!(t("no.such.key"), "no.such.key");
        assert_eq!(tf("test.args", &[("n", "3")]), "test.args");
        set(None);
    }
}
