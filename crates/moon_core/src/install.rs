//! Installing a mod from an archive: extract, find the data root, move it into the mods
//! directory, record where it came from in `meta.ini`.
//!
//! Extraction goes to a temporary directory *inside* the mods directory, so the final step is
//! a rename on the same volume (instant) and a failed install leaves no half-mod behind.

use std::path::{Path, PathBuf};

use crate::{
    ModMeta,
    error::{Error, IoAt as _, Result},
    session::validate_name,
};

/// Names that mark a directory as game data, not a wrapper folder: when an archive holds one
/// folder whose name is not one of these, the folder is a wrapper and is skipped.
const DATA_NAMES: &[&str] = &[
    "textures",
    "meshes",
    "scripts",
    "interface",
    "skse",
    "f4se",
    "sfse",
    "obse",
    "nvse",
    "sound",
    "music",
    "seq",
    "strings",
    "video",
    "lodsettings",
    "shadersfx",
    "grass",
    "dyndolod",
    "nemesis_engine",
    "source",
    "materials",
    "vis",
    "terrain",
    "lod",
    "mods",
    "bin",
    "archive",
    "r6",
    "red4ext",
    "plugins",
];
/// File extensions of game data at the root (plugins, archives).
const DATA_EXTENSIONS: &[&str] = &["esp", "esm", "esl", "bsa", "ba2", "dll", "pak", "ini"];

/// What a Nexus-style file name tells: `SkyUI_5_2_SE-12604-5-2SE-1573598547.7z` is mod
/// "SkyUI_5_2_SE", Nexus id 12604, version 5.2SE (MO2 reads names the same way).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guess {
    pub name: String,
    pub version: String,
    pub nexus_id: Option<u64>,
}

pub fn guess(archive: &Path) -> Guess {
    let stem = archive.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let mut parts: Vec<&str> = stem.split('-').collect();
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if parts.len() >= 3 && parts.last().is_some_and(|t| digits(t) && t.len() >= 9) {
        parts.pop(); // upload timestamp
        if let Some(i) = (1..parts.len()).find(|&i| digits(parts[i])) {
            return Guess {
                name: parts[..i].join("-").trim().to_owned(),
                version: parts[i + 1..].join("."),
                nexus_id: parts[i].parse().ok(),
            };
        }
    }
    Guess { name: stem.trim().to_owned(), version: String::new(), nexus_id: None }
}

/// The result of [`install`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub name: String,
    pub dir: PathBuf,
}

/// Install `archive` as mod `name` in `mods_dir`. `replace`: move an existing mod of that name
/// to the recycle bin first (otherwise an existing name is an error).
///
/// # Errors
/// Fails on an invalid name, an existing mod (without `replace`), a FOMOD installer (not
/// supported yet), or an extraction or file system error.
pub fn install(archive: &Path, mods_dir: &Path, guess: &Guess, replace: bool) -> Result<Installed> {
    let name = validate_name(&guess.name)?.to_owned();
    let target = mods_dir.join(&name);
    if target.exists() && !replace {
        return Err(Error::Invalid(format!("mod `{name}` already exists")));
    }
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let tmp = mods_dir.join(format!(".moon_install-{}-{nanos}", std::process::id()));
    let result = extract_and_place(archive, &tmp, &target, replace);
    // Clean up whatever is left of the temporary directory, success or not.
    let _ = std::fs::remove_dir_all(&tmp);
    result?;

    let meta = ModMeta {
        version: guess.version.clone(),
        nexus_id: guess.nexus_id,
        installation_file: archive.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        ..ModMeta::read(&target)
    };
    meta.write(&target)?;
    Ok(Installed { name, dir: target })
}

fn extract_and_place(archive: &Path, tmp: &Path, target: &Path, replace: bool) -> Result<()> {
    moon_archive::extract(archive, tmp).map_err(|e| Error::Invalid(e.to_string()))?;
    let root = data_root(tmp);
    if root.join("fomod").join("ModuleConfig.xml").is_file() || tmp.join("fomod").join("ModuleConfig.xml").is_file() {
        return Err(Error::Invalid(
            "this archive uses a FOMOD installer, which is not supported yet; extract it by hand".into(),
        ));
    }
    if replace && target.exists() {
        trash::delete(target).map_err(|e| Error::Invalid(format!("{}: {e}", target.display())))?;
    }
    std::fs::rename(&root, target).at(&root)
}

/// The directory to install: skip wrapper folders (an archive holding a single folder that is
/// not itself game data, such as `MyMod v1.2/` or `Data/`).
pub fn data_root(dir: &Path) -> PathBuf {
    let mut root = dir.to_path_buf();
    for _ in 0..8 {
        let Ok(entries) = std::fs::read_dir(&root) else { break };
        let entries: Vec<_> = entries.filter_map(|e| e.ok()).collect();
        let dirs: Vec<_> = entries.iter().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).collect();
        let has_data_file = entries.iter().any(|e| {
            let path = e.path();
            path.is_file()
                && path
                    .extension()
                    .and_then(|x| x.to_str())
                    .is_some_and(|x| DATA_EXTENSIONS.contains(&x.to_ascii_lowercase().as_str()))
        });
        let [only] = dirs.as_slice() else { break };
        let name = only.file_name().to_string_lossy().to_ascii_lowercase();
        if has_data_file || DATA_NAMES.contains(&name.as_str()) || name == "fomod" {
            break;
        }
        root = only.path();
    }
    root
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn guesses_nexus_names() {
        let g = guess(Path::new("SkyUI_5_2_SE-12604-5-2SE-1573598547.7z"));
        assert_eq!(g, Guess { name: "SkyUI_5_2_SE".into(), version: "5.2SE".into(), nexus_id: Some(12604) });
        let g = guess(Path::new("My-Mod-Name-123-1-0-1700000000.zip"));
        assert_eq!((g.name.as_str(), g.version.as_str(), g.nexus_id), ("My-Mod-Name", "1.0", Some(123)));
        assert_eq!(guess(Path::new("Plain Mod.rar")).name, "Plain Mod");
    }

    #[test]
    fn installs_a_zip_into_the_mods_directory() {
        use std::io::Write as _;
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("Cool Mod-42-1-1-1700000000.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&archive).unwrap());
        zip.start_file("Cool Mod/textures/a.dds", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"x").unwrap();
        zip.finish().unwrap();

        let mods = dir.path().join("mods");
        fs::create_dir_all(&mods).unwrap();
        let g = guess(&archive);
        let installed = install(&archive, &mods, &g, false).unwrap();
        assert!(installed.dir.join("textures/a.dds").is_file());
        let meta = ModMeta::read(&installed.dir);
        assert_eq!((meta.version.as_str(), meta.nexus_id), ("1.1", Some(42)));
        assert!(install(&archive, &mods, &g, false).is_err());
        // Nothing temporary is left behind.
        assert_eq!(fs::read_dir(&mods).unwrap().count(), 1);
    }

    #[test]
    fn skips_wrapper_folders_but_not_data() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("Wrapper v1/Data/textures")).unwrap();
        assert_eq!(data_root(root), root.join("Wrapper v1/Data"));

        let other = tempfile::tempdir().unwrap();
        fs::create_dir_all(other.path().join("meshes")).unwrap();
        assert_eq!(data_root(other.path()), other.path());
    }
}
