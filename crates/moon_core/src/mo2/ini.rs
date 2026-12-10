// SPDX-License-Identifier: GPL-3.0-or-later
//
// Written with reference to Mod Organizer 2 (https://github.com/ModOrganizer2/modorganizer):
// - src/settings.cpp (keys of ModOrganizer.ini, written through Qt's QSettings IniFormat)

//! The subset of Qt's `QSettings` INI format that `ModOrganizer.ini` uses.
//!
//! Why not a generic INI crate: QSettings has its own value encoding (`@ByteArray(...)`
//! wrappers, `\\` escapes, quoted strings) and keys with `\` (`1\title`), which generic parsers
//! get wrong. Supporting just these rules is small and keeps the dependency list short.
//!
//! Unknown sections and keys are preserved, so updating an existing `ModOrganizer.ini` never
//! loses settings MO2 needs.

/// An INI document, keeping section and key order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ini {
    sections: Vec<(String, Vec<(String, String)>)>,
}

impl Ini {
    pub fn parse(text: &str) -> Self {
        let mut ini = Self::default();
        let mut current = String::new();
        for line in text.lines().map(str::trim) {
            if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                current = name.to_owned();
                ini.section_mut(&current);
            } else if let Some((key, raw)) = line.split_once('=') {
                ini.section_mut(&current).push((key.trim().to_owned(), raw.trim().to_owned()));
            }
        }
        ini
    }

    /// A decoded value (see [`decode`]).
    pub fn get(&self, section: &str, key: &str) -> Option<String> {
        let (_, entries) = self.sections.iter().find(|(name, _)| name == section)?;
        entries.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, raw)| decode(raw))
    }

    /// The value as written, without decoding (for QSettings types such as `@Variant`).
    pub fn get_raw(&self, section: &str, key: &str) -> Option<&str> {
        let (_, entries) = self.sections.iter().find(|(name, _)| name == section)?;
        entries.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, raw)| raw.as_str())
    }

    /// Set an already encoded value.
    pub fn set_raw(&mut self, section: &str, key: &str, raw: String) {
        let entries = self.section_mut(section);
        match entries.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
            Some(entry) => entry.1 = raw,
            None => entries.push((key.to_owned(), raw)),
        }
    }

    /// Set a value, encoding it (see [`encode`]); replaces an existing key in place.
    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        let raw = encode(value);
        let entries = self.section_mut(section);
        match entries.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(key)) {
            Some(entry) => entry.1 = raw,
            None => entries.push((key.to_owned(), raw)),
        }
    }

    /// Remove a whole section (used to rewrite list-like sections such as executables).
    pub fn remove_section(&mut self, section: &str) {
        self.sections.retain(|(name, _)| name != section);
    }

    fn section_mut(&mut self, name: &str) -> &mut Vec<(String, String)> {
        let index = match self.sections.iter().position(|(n, _)| n == name) {
            Some(index) => index,
            None => {
                self.sections.push((name.to_owned(), Vec::new()));
                self.sections.len() - 1
            }
        };
        &mut self.sections[index].1
    }
}

impl std::fmt::Display for Ini {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (name, entries) in &self.sections {
            writeln!(f, "[{name}]")?;
            for (key, raw) in entries {
                writeln!(f, "{key}={raw}")?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}

/// Decode a raw QSettings value: `@ByteArray(x)` → `x`, `"a\"b"` → `a"b`, `a\\b` → `a\b`.
pub fn decode(raw: &str) -> String {
    let raw = raw.strip_prefix("@ByteArray(").and_then(|r| r.strip_suffix(')')).unwrap_or(raw);
    let raw = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"')).unwrap_or(raw);
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Encode a value so QSettings reads it back unchanged. Quoted only when needed, to keep the
/// file readable for users who edit it by hand.
pub fn encode(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    let needs_quotes = value.contains([';', ',', '=', '"']) || value.starts_with(' ') || value.ends_with(' ');
    if needs_quotes { format!("\"{escaped}\"") } else { escaped }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_qsettings_values() {
        let ini = Ini::parse(
            "[General]\ngamePath=@ByteArray(C:\\\\Games\\\\Skyrim)\nname=\"a, b\"\n[customExecutables]\n1\\title=SKSE\n",
        );
        assert_eq!(ini.get("General", "gamePath").unwrap(), r"C:\Games\Skyrim");
        assert_eq!(ini.get("General", "name").unwrap(), "a, b");
        assert_eq!(ini.get("customExecutables", r"1\title").unwrap(), "SKSE");
    }

    #[test]
    fn set_roundtrips_and_keeps_unknown_keys() {
        let mut ini = Ini::parse("[General]\nother=1\n");
        ini.set("General", "path", r#"C:\x "y", z"#);
        let again = Ini::parse(&ini.to_string());
        assert_eq!(again.get("General", "path").unwrap(), r#"C:\x "y", z"#);
        assert_eq!(again.get("General", "other").unwrap(), "1");
    }
}
