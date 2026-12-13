//! The last install step: the extracted files become the mod, next to or over a mod of the
//! same name (MO2's "merge / replace / rename" question).

use std::path::{Path, PathBuf};

use super::{Extracted, Guess, Installed, data_root, data_root_in, layout};
use crate::{
    ModMeta,
    error::{Error, IoAt as _, Result},
    session::validate_name,
};

/// What to do when a mod of the chosen name exists. A rename is a different name: the
/// caller asks for one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OnExisting {
    /// Fail: the user has not decided.
    #[default]
    Refuse,
    /// Move the old mod to the recycle bin first.
    Replace,
    /// Add the new files to the old mod, replacing files of the same path; the rest of the
    /// old mod (its meta.ini, files the update dropped) stays.
    Merge,
}

impl Extracted {
    /// Install the archive's data root (wrapper folders skipped) as mod `guess.name`.
    ///
    /// # Errors
    /// An invalid name, a taken one with [`OnExisting::Refuse`], or a file system error.
    pub fn place(self, guess: &Guess, on: OnExisting) -> Result<Installed> {
        let root = data_root(&self.tmp);
        let target = self.put(&root, guess, on)?;
        self.finish(target, guess)
    }

    /// [`Self::place`] for a game with placement rules (see [`layout`]): folders the data
    /// folder `data_dir` has are not wrappers, and loose files go where the rules say.
    ///
    /// # Errors
    /// As [`Self::place`].
    pub fn place_with(
        self,
        guess: &Guess,
        on: OnExisting,
        rules: &[layout::PlaceRule],
        data_dir: &Path,
    ) -> Result<Installed> {
        let root = data_root_in(&self.tmp, Some(data_dir));
        layout::apply(&root, rules)?;
        let target = self.put(&root, guess, on)?;
        self.finish(target, guess)
    }

    /// Extensions of loose files no rule places (see [`layout::unplaced`]): ask where they go.
    pub fn unplaced(&self, rules: &[layout::PlaceRule], data_dir: &Path) -> Vec<String> {
        layout::unplaced(&data_root_in(&self.tmp, Some(data_dir)), rules, data_dir)
    }

    /// Install the files a FOMOD wizard chose (see [`moon_fomod::Wizard::plan`]).
    ///
    /// # Errors
    /// As [`Self::place`], and a file the installer names but the archive lacks.
    pub fn place_fomod(self, plan: &[moon_fomod::FileEntry], guess: &Guess, on: OnExisting) -> Result<Installed> {
        let Some(fomod) = &self.fomod else { return Err(Error::Invalid("no FOMOD installer".into())) };
        // Assembled inside the temporary folder, then moved: no half-mod on failure.
        let out = self.tmp.join(".moon_out");
        std::fs::create_dir_all(&out).at(&out)?;
        moon_fomod::apply(plan, &fomod.root, &out).map_err(|e| Error::Invalid(e.to_string()))?;
        let target = self.put(&out, guess, on)?;
        self.finish(target, guess)
    }

    /// Every file of the archive, as a path with `/`: what an installer plugin sees.
    pub fn files(&self) -> Vec<String> {
        fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().filter_map(|e| e.ok()) {
                let name = entry.file_name().to_string_lossy().into_owned();
                let path = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    walk(&entry.path(), &path, out);
                } else {
                    out.push(path);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.tmp, "", &mut out);
        out
    }

    /// Install the files an installer plugin chose: `(archive path, path in the mod)` each.
    ///
    /// # Errors
    /// As [`Self::place`], and a path that leaves the archive or the mod.
    pub fn place_moves(self, moves: &[(String, String)], guess: &Guess, on: OnExisting) -> Result<Installed> {
        // Assembled inside the temporary folder, then moved: no half-mod on failure.
        let out = self.tmp.join(".moon_out");
        for (from, to) in moves {
            let (source, target) = (self.tmp.join(inside(from)?), out.join(inside(to)?));
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent).at(parent)?;
            }
            if target.is_file() {
                std::fs::remove_file(&target).at(&target)?;
            }
            std::fs::rename(&source, &target).at(&source)?;
        }
        std::fs::create_dir_all(&out).at(&out)?;
        let target = self.put(&out, guess, on)?;
        self.finish(target, guess)
    }

    /// Move `from` to the mod directory of `guess.name`.
    fn put(&self, from: &Path, guess: &Guess, on: OnExisting) -> Result<PathBuf> {
        let name = validate_name(&guess.name)?;
        let target = self.mods_dir.join(name);
        if target.exists() {
            match on {
                OnExisting::Refuse => return Err(Error::Invalid(format!("mod `{name}` already exists"))),
                OnExisting::Replace => {
                    trash::delete(&target).map_err(|e| Error::Invalid(format!("{}: {e}", target.display())))?;
                }
                OnExisting::Merge => {
                    merge(from, &target)?;
                    return Ok(target);
                }
            }
        }
        std::fs::rename(from, &target).at(from)?;
        Ok(target)
    }

    /// Record where the mod came from.
    fn finish(&self, dir: PathBuf, guess: &Guess) -> Result<Installed> {
        let meta = ModMeta {
            version: guess.version.clone(),
            nexus_id: guess.nexus_id,
            installation_file: self.archive.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            ..ModMeta::read(&dir)
        };
        meta.write(&dir)?;
        let name = dir.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        // A folder install has no archive for a Nexus lookup by MD5.
        let archive = self.archive.is_file().then(|| self.archive.clone());
        Ok(Installed { name, dir, archive })
    }
}

/// A relative path that stays inside its folder; the plugin thread checks too, but a file
/// placed outside the mod would be written anywhere on disk.
fn inside(path: &str) -> Result<&Path> {
    let p = Path::new(path);
    let ok = !path.is_empty() && p.components().all(|c| matches!(c, std::path::Component::Normal(_)));
    if ok { Ok(p) } else { Err(Error::Invalid(format!("`{path}` is not a path inside the mod"))) }
}

/// Move the files of `from` into `to`, replacing files of the same path. Renames only: both
/// are in the mods directory, on one volume.
pub(super) fn merge(from: &Path, to: &Path) -> Result<()> {
    for entry in std::fs::read_dir(from).at(from)? {
        let entry = entry.at(from)?;
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type().at(&source)?.is_dir() && target.is_dir() {
            merge(&source, &target)?;
            continue;
        }
        if target.is_dir() {
            std::fs::remove_dir_all(&target).at(&target)?;
        } else if target.exists() {
            std::fs::remove_file(&target).at(&target)?;
        }
        std::fs::rename(&source, &target).at(&source)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn merge_replaces_same_paths_and_keeps_the_rest() {
        let tmp = tempfile::tempdir().unwrap();
        let (new, old) = (tmp.path().join("new"), tmp.path().join("old"));
        for (dir, files) in [(&new, ["textures/a.dds", "b.esp"]), (&old, ["textures/a.dds", "textures/c.dds"])] {
            for file in files {
                let path = dir.join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, dir.file_name().unwrap().to_string_lossy().as_bytes()).unwrap();
            }
        }
        merge(&new, &old).unwrap();
        assert_eq!(fs::read_to_string(old.join("textures/a.dds")).unwrap(), "new");
        assert_eq!(fs::read_to_string(old.join("textures/c.dds")).unwrap(), "old");
        assert_eq!(fs::read_to_string(old.join("b.esp")).unwrap(), "new");
    }

    #[test]
    fn moves_place_files_and_paths_out_are_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let mods = tmp.path().join("mods");
        fs::create_dir_all(&mods).unwrap();
        let archive = tmp.path().join("m.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        zip.start_file("W/a.pak", zip::write::SimpleFileOptions::default()).unwrap();
        zip.finish().unwrap();
        let guess = Guess { name: "M".into(), version: String::new(), nexus_id: None };
        let extracted = super::super::extract(&archive, &mods).unwrap();
        assert_eq!(extracted.files(), ["W/a.pak"]);
        let bad = [("W/a.pak".to_owned(), "../x.pak".to_owned())];
        assert!(super::super::extract(&archive, &mods).unwrap().place_moves(&bad, &guess, OnExisting::Refuse).is_err());
        let moves = [("W/a.pak".to_owned(), "paks/a.pak".to_owned())];
        extracted.place_moves(&moves, &guess, OnExisting::Refuse).unwrap();
        assert!(mods.join("M/paks/a.pak").is_file());
    }

    #[test]
    fn an_existing_mod_is_refused_unless_told() {
        let tmp = tempfile::tempdir().unwrap();
        let mods = tmp.path().join("mods");
        fs::create_dir_all(mods.join("M")).unwrap();
        fs::write(mods.join("M/old.txt"), "old").unwrap();
        let archive = tmp.path().join("m.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        zip.start_file("new.txt", zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut zip, b"new").unwrap();
        zip.finish().unwrap();
        let guess = Guess { name: "M".into(), version: String::new(), nexus_id: None };
        let extract = || super::super::extract(&archive, &mods).unwrap();
        assert!(extract().place(&guess, OnExisting::Refuse).is_err());
        extract().place(&guess, OnExisting::Merge).unwrap();
        assert!(mods.join("M/old.txt").is_file() && mods.join("M/new.txt").is_file());
    }
}
