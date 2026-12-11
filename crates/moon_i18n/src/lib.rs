//! UI translations.
//!
//! A translation is a JSON file of nested objects, so keys group by screen or feature
//! instead of one flat list that grows without order:
//!
//! ```json
//! { "menu": { "file": { "title": "File" } } }
//! ```
//!
//! The build turns the English file into typed keys with the same nesting
//! (`k::menu::file::TITLE`), so a wrong key does not compile, an editor completes them, and a
//! key's doc is its English. A key is an index: a lookup is one array read, not a hash.
//!
//! English is built in and is the fallback for every missing key, so a partial translation
//! works. Other languages are read when picked, from the user's locales directory first, and
//! read again when their file changes ([`reload_if_changed`]), so a translator sees an edit
//! without restarting.
//!
//! Strings live for the whole program (`&'static str`): they are drawn every frame, and a
//! catalog is replaced only when the language or its file changes, so the few kilobytes of the
//! previous one are leaked instead of being reference counted on every lookup.

mod files;

use std::sync::{PoisonError, RwLock};

use rustc_hash::FxHashMap;
use serde_json::Value;

pub use self::files::{DEV_DIR, languages, load, reload_if_changed, system_language, watching};

include!(concat!(env!("OUT_DIR"), "/keys.rs"));

/// A text of the UI: a constant of [`k`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(u16);

impl Key {
    /// The dotted name, as in the JSON (`menu.file.title`).
    pub const fn name(self) -> &'static str {
        NAMES[self.0 as usize]
    }
}

/// One language: a text per key, `None` where it has none.
#[derive(Debug)]
pub struct Catalog {
    texts: Box<[Option<&'static str>]>,
    /// Keys English does not have: a typo or a removed text, which would never show.
    unknown: Vec<String>,
}

impl Catalog {
    /// Parse a translation file.
    ///
    /// # Errors
    /// When the text is not JSON or its top level is not an object.
    pub fn parse(json: &str) -> Result<Self, String> {
        let value: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let Value::Object(_) = value else { return Err("a translation must be a JSON object".into()) };
        let index: FxHashMap<&str, usize> = NAMES.iter().enumerate().map(|(i, n)| (*n, i)).collect();
        let mut catalog = Self { texts: vec![None; NAMES.len()].into(), unknown: Vec::new() };
        flatten(&value, &mut String::new(), &mut |key, text| match index.get(key) {
            Some(&i) => catalog.texts[i] = Some(Box::leak(text.into())),
            None => catalog.unknown.push(key.to_owned()),
        });
        Ok(catalog)
    }

    pub fn get(&self, key: Key) -> Option<&'static str> {
        self.texts.get(key.0 as usize).copied().flatten()
    }

    /// The keys of the file that English lacks.
    pub fn unknown(&self) -> &[String] {
        &self.unknown
    }
}

fn flatten(value: &Value, prefix: &mut String, out: &mut impl FnMut(&str, &str)) {
    match value {
        Value::Object(map) => {
            // `"_note"` and the like are comments for translators.
            for (key, child) in map.iter().filter(|(key, _)| !key.starts_with('_')) {
                let len = prefix.len();
                if !prefix.is_empty() {
                    prefix.push('.');
                }
                prefix.push_str(key);
                flatten(child, prefix, out);
                prefix.truncate(len);
            }
        }
        Value::String(text) => out(prefix, text),
        // Numbers, lists and nulls are not texts: skipped, so comments as `"_note": 1` work.
        _ => {}
    }
}

/// The built-in English texts: the fallback, and the reference for translators.
pub const ENGLISH_JSON: &str = include_str!("../locales/en.json");

struct State {
    english: &'static Catalog,
    current: Option<&'static Catalog>,
}

static STATE: RwLock<Option<State>> = RwLock::new(None);

/// Tests that change the global language take turns.
#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn english() -> &'static Catalog {
    // The built-in file is what the keys are made from, so it always parses.
    let catalog = Catalog::parse(ENGLISH_JSON).unwrap_or_else(|_| Catalog { texts: Box::new([]), unknown: Vec::new() });
    Box::leak(Box::new(catalog))
}

/// Use `catalog` for every lookup from now on; `None` = English only.
pub fn set(catalog: Option<Catalog>) {
    let mut state = STATE.write().unwrap_or_else(PoisonError::into_inner);
    let english = state.as_ref().map_or_else(english, |s| s.english);
    *state = Some(State { english, current: catalog.map(|c| &*Box::leak(Box::new(c))) });
}

/// The text of `key` in the current language, else English.
pub fn t(key: Key) -> &'static str {
    let state = STATE.read().unwrap_or_else(PoisonError::into_inner);
    let found = match &*state {
        Some(s) => s.current.and_then(|c| c.get(key)).or_else(|| s.english.get(key)),
        None => {
            drop(state);
            set(None);
            return t(key);
        }
    };
    found.unwrap_or_else(|| key.name())
}

/// [`t`] with `{name}` placeholders replaced: `tf(k::saves::COUNT, &[("n", "3")])`.
pub fn tf(key: Key, args: &[(&str, &str)]) -> String {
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
        let c = Catalog::parse(r#"{ "menu": { "file": { "title": "Fichier" } }, "typo": "x", "_note": "y" }"#).unwrap();
        assert_eq!(c.get(k::menu::file::TITLE), Some("Fichier"));
        assert_eq!(c.get(k::menu::view::TITLE), None);
        assert_eq!(c.unknown(), ["typo"]);
        assert_eq!(k::menu::file::TITLE.name(), "menu.file.title");
    }

    #[test]
    fn english_is_complete_and_the_fallback() {
        let english = Catalog::parse(ENGLISH_JSON).unwrap();
        assert!(english.texts.iter().all(Option::is_some));
        let _turn = TEST_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        set(Some(Catalog::parse(r#"{ "menu": { "file": { "title": "ファイル" } } }"#).unwrap()));
        assert_eq!(t(k::menu::file::TITLE), "ファイル");
        assert_eq!(t(k::menu::view::TITLE), "View");
        assert_eq!(tf(k::saves::COUNT, &[("n", "3")]), "3 saves");
        set(None);
    }
}
