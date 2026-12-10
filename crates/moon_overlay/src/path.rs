//! Relative virtual paths and their case-folded keys.
//!
//! Why fold: the games this manager targets run on Windows file systems, where `Textures/A.dds`
//! and `textures/a.DDS` are the same file. Two mods shipping those two spellings conflict, so the
//! overlay must compare folded keys, not the raw names. On Linux/macOS the same rule is applied
//! on purpose: a mod setup must resolve identically on every OS (e.g. under Proton).
//!
//! Format of a key: components joined by `/`, no leading or trailing separator, lowercased.
//! `/` is used even on Windows so that keys are byte-identical across platforms and can be
//! stored or compared without conversion.

/// The separator used inside keys and relative display paths.
pub const SEP: char = '/';

/// Append the folded form of `rel` to `out`.
///
/// `rel` may use `/` or `\`. Writing into a caller buffer lets a scan reuse one allocation for
/// every file instead of creating a temporary `String` per path.
pub fn fold_into(rel: &str, out: &mut String) {
    out.reserve(rel.len());
    // ASCII is by far the common case in mod files; it avoids `char::to_lowercase`, which
    // returns an iterator per character.
    if rel.is_ascii() {
        out.extend(rel.bytes().map(|b| if b == b'\\' { SEP } else { char::from(b.to_ascii_lowercase()) }));
        return;
    }
    for c in rel.chars() {
        if c == '\\' {
            out.push(SEP);
        } else {
            out.extend(c.to_lowercase());
        }
    }
}

/// The folded key of `rel`. See [`fold_into`].
pub fn fold(rel: &str) -> String {
    let mut out = String::new();
    fold_into(rel, &mut out);
    out
}

/// Join a relative display path onto a base directory using the OS separator.
///
/// Keys and display paths always use `/`; this is the one place where they become real paths.
pub fn join(base: &std::path::Path, rel: &str) -> std::path::PathBuf {
    let mut path = base.to_path_buf();
    path.extend(rel.split(SEP));
    path
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folds_case_and_separators() {
        assert_eq!(fold(r"Textures\Armor\A.DDS"), "textures/armor/a.dds");
        assert_eq!(fold("Ä/Ö.txt"), "ä/ö.txt");
    }

    #[test]
    fn join_splits_on_sep() {
        let joined = join(std::path::Path::new("base"), "a/b.txt");
        assert_eq!(joined, std::path::Path::new("base").join("a").join("b.txt"));
    }
}
