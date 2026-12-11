//! Turns `locales/en.json` into typed keys: one module per JSON object, one constant per text,
//! documented with its English. A typo or a removed key is then a compile error, an editor
//! completes the keys, and hovering one shows its text; the JSON keeps its grouping.

#![allow(clippy::expect_used, reason = "a build script reports a failure by panicking")]

use std::{fmt::Write as _, path::PathBuf};

use serde_json::{Map, Value};

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let en = dir.join("locales/en.json");
    println!("cargo::rerun-if-changed={}", en.display());
    let text = std::fs::read_to_string(&en).expect("locales/en.json is readable");
    let Value::Object(root) = serde_json::from_str(&text).expect("locales/en.json is JSON") else {
        panic!("locales/en.json must be an object");
    };

    let mut names = Vec::new();
    let mut module = String::new();
    write_module(&root, &mut String::new(), 0, &mut names, &mut module);

    let mut out = String::from("/// The typed keys of `locales/en.json`, grouped as in the file.\npub mod k {\n");
    out.push_str(&module);
    out.push_str("}\n\n/// The dotted name of each key, by index.\n");
    let _ = writeln!(out, "pub(crate) const NAMES: [&str; {}] = [", names.len());
    for name in &names {
        let _ = writeln!(out, "    {name:?},");
    }
    out.push_str("];\n");

    let path = PathBuf::from(std::env::var("OUT_DIR").expect("set by cargo")).join("keys.rs");
    std::fs::write(path, out).expect("OUT_DIR is writable");
}

fn write_module(
    map: &Map<String, Value>,
    prefix: &mut String,
    depth: usize,
    names: &mut Vec<String>,
    out: &mut String,
) {
    let pad = "    ".repeat(depth + 1);
    // `"_note": "…"` is a comment for translators, not a text.
    for (key, value) in map.iter().filter(|(key, _)| !key.starts_with('_')) {
        let len = prefix.len();
        if !prefix.is_empty() {
            prefix.push('.');
        }
        prefix.push_str(key);
        match value {
            Value::Object(child) => {
                let _ = writeln!(out, "{pad}pub mod {} {{", ident(key));
                write_module(child, prefix, depth + 1, names, out);
                let _ = writeln!(out, "{pad}}}");
            }
            Value::String(text) => {
                // Each line of the English as a doc line: what an editor shows on hover.
                for line in text.lines() {
                    let _ = writeln!(out, "{pad}#[doc = {:?}]", format!(" {line}"));
                }
                let _ = writeln!(out, "{pad}pub const {}: crate::Key = crate::Key({});", constant(key), names.len());
                names.push(prefix.clone());
            }
            // `"_note": 1` and the like are comments, not texts.
            _ => {}
        }
        prefix.truncate(len);
    }
}

const KEYWORDS: [&str; 12] = ["as", "box", "fn", "impl", "in", "loop", "match", "mod", "move", "ref", "type", "use"];

fn ident(key: &str) -> String {
    if KEYWORDS.contains(&key) { format!("r#{key}") } else { key.to_owned() }
}

fn constant(key: &str) -> String {
    let upper = key.to_ascii_uppercase();
    if upper.starts_with(|c: char| c.is_ascii_digit()) { format!("_{upper}") } else { upper }
}
