//! `cargo xtask dist`: the release package, one zip to unpack anywhere (the program is
//! portable: its data goes in `.moon_vfs` next to it).

use std::{io::Write as _, path::Path};

use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{Result, root, target_dir, usvfs, workspace_version};

const EXE: &str = if cfg!(windows) { "moon_vfs.exe" } else { "moon_vfs" };

pub(crate) fn run(usvfs_dir: Option<&Path>) -> Result<()> {
    let version = workspace_version()?;
    crate::run("cargo", &["build", "--release", "--locked", "-p", "moon_gui"])?;

    let target = target_dir();
    let exe = target.join("release").join(EXE);
    let mut files = vec![(EXE.to_owned(), read(&exe)?)];
    // The usvfs hooks are Windows-only; elsewhere links or copies deploy the mods.
    if cfg!(windows) {
        files.extend(usvfs::files(usvfs_dir, &target.join("xtask"))?);
    }
    files.push(("LICENSE".into(), read(&root().join("LICENSE"))?));
    files.push(("README.md".into(), read(&root().join("README.md"))?));

    let name = package_name(&version);
    let out = target.join("dist").join(format!("{name}.zip"));
    write_zip(&out, &name, &files)?;
    println!("packed {}", out.display());
    for (path, bytes) in &files {
        println!("  {path} ({} KiB)", bytes.len() / 1024);
    }
    Ok(())
}

fn read(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// `moon_vfs-0.1.0-windows-x86_64`: what and for which system, as the release asset's name.
fn package_name(version: &str) -> String {
    format!("moon_vfs-{version}-{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

/// Everything goes under one top folder, so unpacking never scatters files.
fn write_zip(out: &Path, top: &str, files: &[(String, Vec<u8>)]) -> Result<()> {
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let file = std::fs::File::create(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let mut zip = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (path, bytes) in files {
        // Executable bits for the Unix build; Windows ignores them.
        let mode = if path == EXE || path.ends_with(".exe") { 0o755 } else { 0o644 };
        zip.start_file(format!("{top}/{path}"), options.unix_permissions(mode)).map_err(|e| e.to_string())?;
        zip.write_all(bytes).map_err(|e| e.to_string())?;
    }
    zip.finish().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    #[test]
    fn files_go_under_one_folder() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("p.zip");
        write_zip(&out, "top", &[("a.txt".into(), b"A".to_vec()), ("licenses/b".into(), b"B".to_vec())]).unwrap();
        let mut archive = zip::ZipArchive::new(std::fs::File::open(&out).unwrap()).unwrap();
        let mut text = String::new();
        archive.by_name("top/licenses/b").unwrap().read_to_string(&mut text).unwrap();
        assert_eq!(text, "B");
        assert_eq!(archive.len(), 2);
    }

    #[test]
    fn package_name_has_version_and_system() {
        assert!(package_name("1.2.3").starts_with("moon_vfs-1.2.3-"));
    }
}
