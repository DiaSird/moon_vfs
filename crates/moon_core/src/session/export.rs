//! Copies of the mod list for elsewhere: MO2's "Export to csv" and "Create backup" of a mod.

use std::{fmt::Write as _, path::Path};

use crate::{
    ModId, ModKind, Session,
    error::{Error, IoAt as _, Result},
};

impl Session {
    /// The mod list as CSV, with MO2's column names: priority, status, name, Nexus id,
    /// version, archive. Separators and foreign content are left out, as MO2 does.
    pub fn mods_csv(&self) -> String {
        let mut out =
            String::from("#Mod_Priority,#Mod_Status,#Mod_Name,#Nexus_ID,#Mod_Version,#Download_File_Name\r\n");
        for (priority, entry) in self.mods().entries().iter().enumerate() {
            if entry.kind != ModKind::Regular {
                continue;
            }
            let meta = self.meta(entry.id);
            let status = if entry.enabled { "+" } else { "-" };
            let nexus = meta.and_then(|m| m.nexus_id).map(|n| n.to_string()).unwrap_or_default();
            let version = meta.map_or("", |m| m.version.as_str());
            let archive = meta.map_or("", |m| m.installation_file.as_str());
            let _ = write!(
                out,
                "{priority:04},{status},{},{nexus},{},{}\r\n",
                quote(&entry.name),
                quote(version),
                quote(archive)
            );
        }
        out
    }

    /// The name and directory for a copy of mod `id`: `<name>_backup<n>`, the first free one
    /// (MO2's naming), with the source directory.
    ///
    /// # Errors
    /// Fails for a mod that has no directory of its own (a separator, foreign content).
    pub fn backup_target(&self, id: ModId) -> Result<(String, std::path::PathBuf, std::path::PathBuf)> {
        let entry = self.mods().get(id).ok_or_else(|| Error::Invalid("no such mod".into()))?;
        if entry.kind != ModKind::Regular {
            return Err(Error::Invalid(format!("`{}` is not a mod", entry.name)));
        }
        let source = self.mod_dir(&entry.dir_name());
        let name = (1..)
            .map(|n| format!("{}_backup{n}", entry.name))
            .find(|n| !self.mod_dir(n).exists() && self.mods().find(n).is_none())
            .unwrap_or_default();
        let target = self.mod_dir(&name);
        Ok((name, source, target))
    }
}

/// Copy the directory `from` to `to` (which must not exist), recursively.
///
/// # Errors
/// Fails on the first file that cannot be copied; what was copied stays.
pub fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    std::fs::create_dir(to).at(to)?;
    for entry in std::fs::read_dir(from).at(from)? {
        let entry = entry.at(from)?;
        let (src, dst) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type().at(&src)?.is_dir() {
            copy_dir(&src, &dst)?;
        } else {
            std::fs::copy(&src, &dst).at(&src)?;
        }
    }
    Ok(())
}

/// A CSV field, quoted when it holds a comma, a quote or a line break.
fn quote(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_only_when_needed() {
        assert_eq!(quote("Noble Skyrim"), "Noble Skyrim");
        assert_eq!(quote("a, \"b\""), "\"a, \"\"b\"\"\"");
    }

    #[test]
    fn copies_a_tree() {
        let tmp = tempfile::tempdir().unwrap();
        let from = tmp.path().join("a");
        std::fs::create_dir_all(from.join("x/y")).unwrap();
        std::fs::write(from.join("x/y/f.txt"), "1").unwrap();
        copy_dir(&from, &tmp.path().join("b")).unwrap();
        assert_eq!(std::fs::read_to_string(tmp.path().join("b/x/y/f.txt")).unwrap(), "1");
    }
}
