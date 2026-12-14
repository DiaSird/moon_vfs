//! Comparing mod versions as authors write them: `1.2`, `v1.2.10`, `2.0.0b`, `5.2SE`.
//!
//! The numbers decide (`1.10` is newer than `1.9`); text after them only breaks a tie when
//! the numbers cannot be read at all, so `5.2SE` and `5.2` count as the same release.

use std::cmp::Ordering;

/// The numbers of a version: `v1.2.10-beta` → `[1, 2, 10]`.
fn numbers(version: &str) -> Vec<u64> {
    let start = version.find(|c: char| c.is_ascii_digit()).unwrap_or(version.len());
    let mut out = Vec::new();
    for part in version[start..].split(['.', '_', ',']) {
        let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
        match digits.parse() {
            Ok(n) => out.push(n),
            Err(_) => break,
        }
        if digits.len() < part.len() {
            break; // `0b`, `2SE`: the number ends the version
        }
    }
    // `1.2` and `1.2.0` are the same version.
    while out.len() > 1 && out.last() == Some(&0) {
        out.pop();
    }
    out
}

/// Compare readable versions; missing or unparseable versions are unknown.
pub fn compare(candidate: &str, installed: &str) -> Option<Ordering> {
    let (c, i) = (numbers(candidate.trim()), numbers(installed.trim()));
    (!c.is_empty() && !i.is_empty()).then(|| c.cmp(&i))
}

/// Whether `candidate` is a newer version than `installed`. Unknown versions are never
/// newer: a false "update available" is worse than a missed one.
pub fn is_newer(candidate: &str, installed: &str) -> bool {
    let (c, i) = (candidate.trim(), installed.trim());
    if c.is_empty() || i.is_empty() {
        return false;
    }
    let (cn, in_) = (numbers(c), numbers(i));
    if cn.is_empty() || in_.is_empty() {
        return false;
    }
    cn.cmp(&in_) == Ordering::Greater
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_decide() {
        assert!(is_newer("1.10", "1.9"));
        assert!(is_newer("v2.0", "1.99.3"));
        assert!(is_newer("1.2.1", "1.2"));
        assert!(!is_newer("1.2.0", "1.2"));
        assert!(!is_newer("5.2SE", "5.2"));
        assert!(!is_newer("1.0", "1.0b"));
        assert!(!is_newer("1.0", "2.0"));
    }

    #[test]
    fn unknown_is_never_newer() {
        assert!(!is_newer("", "1.0"));
        assert!(!is_newer("1.0", ""));
        assert!(!is_newer("final", "beta"));
    }
}
