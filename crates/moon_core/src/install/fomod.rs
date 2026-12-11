//! Finding a FOMOD installer in an extracted archive.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};

/// A FOMOD installer and where its paths start.
#[derive(Debug, Clone)]
pub struct Fomod {
    /// The folder holding `fomod/`: the installer's paths are relative to it.
    pub root: PathBuf,
    pub config: moon_fomod::Config,
    /// `fomod/info.xml`, when present and readable.
    pub info: Option<moon_fomod::Info>,
}

impl Fomod {
    /// A path the installer names (an image), found without case as on Windows.
    /// `None` for a file that is not there, and for an empty path (`<image path=""/>`, which
    /// some installers write for "no picture").
    pub fn file(&self, rel: &str) -> Option<PathBuf> {
        rel.split(['/', '\\'])
            .filter(|p| !p.is_empty())
            .try_fold(self.root.clone(), |dir, part| child(&dir, part))
            .filter(|path| path.is_file())
    }
}

/// The installer below `dir`: in it or in a wrapper folder or two (`MyMod/fomod/`).
pub(super) fn find(dir: &Path) -> Result<Option<Fomod>> {
    let mut level = vec![dir.to_path_buf()];
    for _ in 0..3 {
        let mut next = Vec::new();
        for dir in level {
            if let Some(fomod) = child(&dir, "fomod")
                && let Some(config) = child(&fomod, "ModuleConfig.xml")
            {
                return load(dir, &fomod, &config).map(Some);
            }
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            next.extend(
                entries.filter_map(|e| e.ok()).filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()),
            );
        }
        level = next;
    }
    Ok(None)
}

fn load(root: PathBuf, fomod: &Path, config: &Path) -> Result<Fomod> {
    let read = |path: &Path| std::fs::read(path).map(|b| moon_fomod::decode(&b));
    let text = read(config).map_err(|e| Error::Invalid(format!("{}: {e}", config.display())))?;
    let config = moon_fomod::parse_config(&text).map_err(|e| Error::Invalid(e.to_string()))?;
    let info = child(fomod, "info.xml").and_then(|p| read(&p).ok()).and_then(|t| moon_fomod::parse_info(&t).ok());
    Ok(Fomod { root, config, info })
}

/// The entry of `dir` named `name`, ignoring case.
fn child(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.exists() {
        return Some(exact);
    }
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(name))
        .map(|e| e.path())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn finds_an_installer_in_a_wrapper_folder() {
        let dir = tempfile::tempdir().unwrap();
        let fomod = dir.path().join("My Mod/FOMOD");
        fs::create_dir_all(&fomod).unwrap();
        fs::write(fomod.join("moduleconfig.xml"), "<config><moduleName>M</moduleName></config>").unwrap();
        fs::create_dir_all(dir.path().join("My Mod/Images")).unwrap();
        fs::write(dir.path().join("My Mod/Images/A.png"), "").unwrap();

        let found = find(dir.path()).unwrap().expect("installer");
        assert_eq!(found.root, dir.path().join("My Mod"));
        assert_eq!(found.config.name, "M");
        assert!(found.file("images/a.png").is_some());
        assert!(find(&dir.path().join("My Mod/Images")).unwrap().is_none());
    }

    #[test]
    fn installs_the_chosen_files_of_an_archive() {
        use std::io::Write as _;
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("Opt-1-1-0-1700000000.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        let config = r#"<config><moduleName>Opt</moduleName><installSteps><installStep name="S">
            <optionalFileGroups><group name="G" type="SelectExactlyOne"><plugins>
            <plugin name="A"><description/><files><folder source="a" destination=""/></files>
              <typeDescriptor><type name="Optional"/></typeDescriptor></plugin>
            <plugin name="B"><description/><files><folder source="b" destination=""/></files>
              <typeDescriptor><type name="Recommended"/></typeDescriptor></plugin>
            </plugins></group></optionalFileGroups></installStep></installSteps></config>"#;
        for (name, data) in [("fomod/ModuleConfig.xml", config), ("a/textures/x.dds", "a"), ("b/textures/x.dds", "b")] {
            zip.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(data.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
        let mods = dir.path().join("mods");
        fs::create_dir_all(&mods).unwrap();

        let guess = super::super::guess(&archive);
        assert!(
            super::super::install(&archive, &mods, &guess, super::super::OnExisting::Refuse).is_err(),
            "needs the wizard"
        );
        let extracted = super::super::extract(&archive, &mods).unwrap();
        let fomod = extracted.fomod.clone().expect("installer");
        let wizard = moon_fomod::Wizard::new(fomod.config, []);
        let installed = extracted.place_fomod(&wizard.plan(), &guess, super::super::OnExisting::Refuse).unwrap();
        assert_eq!(fs::read_to_string(installed.dir.join("textures/x.dds")).unwrap(), "b");
        assert!(!installed.dir.join("fomod").exists());
        assert_eq!(fs::read_dir(&mods).unwrap().count(), 1, "nothing temporary left");
    }
}
