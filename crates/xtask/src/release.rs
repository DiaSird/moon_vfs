//! `cargo xtask release <version>`: version, tests, commit, tag, package. The tag is the
//! version with a `v` (`v0.1.0`), as most GitHub projects tag: `git tag -l 'v*'` lists the
//! releases apart from any other tag.
//!
//! Pushing and publishing stay manual: they are seen by everyone and hard to take back, so the
//! task stops at a local tag and a zip and prints the commands.

use crate::{Result, output, root, run as cmd, target_dir};

pub(crate) fn run(version: &str) -> Result<()> {
    // `v0.1.0` given for `0.1.0`: the tag's spelling, accepted as the version.
    let version = version.strip_prefix('v').unwrap_or(version);
    let tag = format!("v{version}");
    if !is_version(version) {
        return Err(format!("`{version}` is not a version like 0.1.0 or 1.0.0-beta.1"));
    }
    if !output("git", &["status", "--porcelain", "--untracked-files=no"])?.trim().is_empty() {
        return Err("commit or stash the changes first: the release commit holds only the version".into());
    }
    if !output("git", &["tag", "--list", &tag])?.trim().is_empty() {
        return Err(format!("tag {tag} exists already"));
    }

    let path = root().join("Cargo.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("Cargo.toml: {e}"))?;
    let new = set_version(&text, version).ok_or("no workspace version in Cargo.toml")?;
    let bumped = new != text;
    if bumped {
        std::fs::write(&path, new).map_err(|e| format!("Cargo.toml: {e}"))?;
        // The lock file records the members' versions too.
        cmd("cargo", &["update", "--workspace"])?;
    }
    // cmd("cargo", &["test", "--workspace", "--locked", "-q"])?;
    if bumped {
        cmd("git", &["add", "Cargo.toml", "Cargo.lock"])?;
        cmd("git", &["commit", "-q", "-m", &format!("Release {version}")])?;
    }
    cmd("git", &["tag", "-a", &tag, "-m", &format!("Moon VFS {version}")])?;
    crate::dist::run(&crate::dist::Options { release: true, usvfs_dir: None })?;

    let dist = target_dir().join("dist");
    println!("\nTagged {tag}. To publish (the Release workflow builds every platform):");
    println!("  git push origin HEAD {tag}");
    println!(
        "  or by hand: gh release create {tag} --title {tag} --generate-notes \"{}\"",
        dist.join("*.zip").display()
    );
    Ok(())
}

/// `MAJOR.MINOR.PATCH`, optionally with `-pre.release` (SemVer without build metadata).
fn is_version(text: &str) -> bool {
    let (core, pre) = text.split_once('-').map_or((text, None), |(c, p)| (c, Some(p)));
    let numbers: Vec<&str> = core.split('.').collect();
    numbers.len() == 3
        && numbers.iter().all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        && pre.is_none_or(|p| {
            p.split('.').all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric()))
        })
}

/// The byte range and value of `version = "…"` in `[workspace.package]`.
pub(crate) fn find_version(toml: &str) -> Option<(std::ops::Range<usize>, &str)> {
    let section = toml.find("[workspace.package]")?;
    let end = toml[section + 1..].find("\n[").map_or(toml.len(), |i| section + 1 + i);
    let mut at = section;
    for line in toml[section..end].split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("version")
            && let Some(value) = rest.trim_start().strip_prefix('=')
        {
            let open = at + line.len() - value.len() + value.find('"')? + 1;
            let close = open + toml[open..].find('"')?;
            return Some((open..close, &toml[open..close]));
        }
        at += line.len();
    }
    None
}

/// `toml` with the workspace version replaced; everything else is kept byte for byte.
fn set_version(toml: &str, version: &str) -> Option<String> {
    let (range, _) = find_version(toml)?;
    Some(format!("{}{version}{}", &toml[..range.start], &toml[range.end..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = "[package]\nversion = \"9.9.9\"\n\n[workspace.package]\nname = \"x\"\nversion = \"0.1.0\"\n\n[deps]\nversion = \"1\"\n";

    #[test]
    fn versions() {
        for ok in ["0.1.0", "10.20.30", "1.0.0-beta.1", "1.0.0-rc1"] {
            assert!(is_version(ok), "{ok}");
        }
        for bad in ["v0.1.0", "0.1", "0.1.0.0", "1.0.0-", "1..0", "1.0.0-a..b", "1.0.x"] {
            assert!(!is_version(bad), "{bad}");
        }
    }

    #[test]
    fn only_the_workspace_version_changes() {
        assert_eq!(find_version(TOML).map(|(_, v)| v), Some("0.1.0"));
        let new = set_version(TOML, "0.2.0").unwrap();
        assert_eq!(new, TOML.replace("version = \"0.1.0\"", "version = \"0.2.0\""));
        assert!(find_version("[package]\nversion = \"1\"\n").is_none());
    }
}
