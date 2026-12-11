//! DLLs the Windows loader needs before any hook can show them.
//!
//! A game's static imports (`dinput8.dll` in MH Rise's import table, the usual proxy of
//! REFramework) are loaded from the executable's folder while the process starts, before
//! usvfs hooks the file calls: a DLL that only the VFS shows there is never found (MO2 has
//! the same limit; its Root Builder plugin copies such files). These few files are linked into
//! the real folder for the run instead, and removed after it; everything else stays virtual.
//! Games that load their DLLs later (`LoadLibrary`, as packed executables do) need nothing.

use std::path::Path;

use moon_overlay::{MountPlan, Overlay, PlannedFile};

/// The files of `plan` the loader of `program` reads at start: DLLs at the program's folder
/// that its import table names. Empty when the program is outside the target.
pub fn early_files(plan: &MountPlan, overlay: &Overlay, program: &Path) -> Vec<PlannedFile> {
    let Some(dir) = program.parent().and_then(|d| d.strip_prefix(&plan.target).ok()) else { return Vec::new() };
    let imports = static_imports(program);
    if imports.is_empty() {
        return Vec::new();
    }
    let prefix = dir.to_string_lossy().replace('\\', "/");
    let prefix = if prefix.is_empty() { prefix } else { format!("{prefix}/") };
    plan.files(overlay)
        .into_iter()
        .filter(|f| {
            f.rel.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(&prefix))
                && imports.contains(&f.rel[prefix.len()..].to_ascii_lowercase())
        })
        .collect()
}

/// Names of the DLLs in the import table of the PE file at `path`, lowercase. Empty for a
/// file that is not a readable PE (or a packed one whose table is filled at run time).
pub fn static_imports(path: &Path) -> Vec<String> {
    std::fs::read(path).ok().and_then(|data| parse_imports(&data)).unwrap_or_default()
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

fn parse_imports(d: &[u8]) -> Option<Vec<String>> {
    let pe = u32_at(d, 0x3c)? as usize;
    if d.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let sections = usize::from(u16_at(d, pe + 6)?);
    let opt = pe + 24;
    let opt_size = usize::from(u16_at(d, opt - 4)?);
    // The data directories follow 96 (PE32) or 112 (PE32+) bytes of the optional header;
    // the import table is the second entry.
    let dirs = opt + if u16_at(d, opt)? == 0x20b { 112 } else { 96 };
    let import_rva = u32_at(d, dirs + 8)?;
    let table = opt + opt_size;
    let offset = |rva: u32| -> Option<usize> {
        (0..sections).find_map(|i| {
            let s = table + i * 40;
            let (size, va, raw) = (u32_at(d, s + 8)?.max(u32_at(d, s + 16)?), u32_at(d, s + 12)?, u32_at(d, s + 20)?);
            (va..va.checked_add(size)?).contains(&rva).then(|| (rva - va + raw) as usize)
        })
    };
    let mut at = offset(import_rva)?;
    let mut out = Vec::new();
    // Descriptors of 20 bytes, ended by a zeroed one; the name RVA is at +12.
    while let Some(entry) = d.get(at..at + 20).filter(|e| e.iter().any(|&b| b != 0)) {
        let name = offset(u32_at(entry, 12)?)?;
        let end = d.get(name..)?.iter().position(|&b| b == 0)?;
        out.push(String::from_utf8_lossy(&d[name..name + end]).to_ascii_lowercase());
        at += 20;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PE32+ file with one section holding an import table naming `dlls`.
    fn pe(dlls: &[&str]) -> Vec<u8> {
        let mut d = vec![0u8; 0x400];
        d[0x3c..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        d[0x80..0x84].copy_from_slice(b"PE\0\0");
        d[0x86..0x88].copy_from_slice(&1u16.to_le_bytes()); // sections
        d[0x94..0x96].copy_from_slice(&240u16.to_le_bytes()); // optional header size
        let opt = 0x98;
        d[opt..opt + 2].copy_from_slice(&0x20bu16.to_le_bytes());
        // Import directory: RVA 0x1000 (the section's start).
        d[opt + 120..opt + 124].copy_from_slice(&0x1000u32.to_le_bytes());
        let section = opt + 240;
        d[section + 8..section + 12].copy_from_slice(&0x200u32.to_le_bytes()); // virtual size
        d[section + 12..section + 16].copy_from_slice(&0x1000u32.to_le_bytes()); // VA
        d[section + 16..section + 20].copy_from_slice(&0x200u32.to_le_bytes()); // raw size
        d[section + 20..section + 24].copy_from_slice(&0x200u32.to_le_bytes()); // raw offset
        let names = 0x200 + 20 * (dlls.len() + 1);
        let mut name_at = names;
        for (i, dll) in dlls.iter().enumerate() {
            let rva = 0x1000 + (name_at - 0x200) as u32;
            d[0x200 + i * 20 + 12..0x200 + i * 20 + 16].copy_from_slice(&rva.to_le_bytes());
            d[name_at..name_at + dll.len()].copy_from_slice(dll.as_bytes());
            name_at += dll.len() + 1;
        }
        d
    }

    #[test]
    fn reads_the_import_table() {
        assert_eq!(parse_imports(&pe(&["KERNEL32.dll", "DINPUT8.dll"])).unwrap(), ["kernel32.dll", "dinput8.dll"]);
        assert_eq!(parse_imports(b"MZ not a pe"), None);
    }

    #[test]
    fn picks_imported_dlls_at_the_program_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let (game, m) = (tmp.path().join("game"), tmp.path().join("mod"));
        std::fs::create_dir_all(&game).unwrap();
        std::fs::create_dir_all(m.join("sub")).unwrap();
        std::fs::write(game.join("Game.exe"), pe(&["KERNEL32.dll", "DINPUT8.dll"])).unwrap();
        for f in ["dinput8.dll", "other.dll", "sub/dinput8.dll"] {
            std::fs::write(m.join(f), b"x").unwrap();
        }
        let plan = MountPlan { target: game.clone(), layers: vec![m.clone()], ..MountPlan::default() };
        let overlay = Overlay::resolve(&[moon_overlay::scan_dir(&m).unwrap()]);
        let files = early_files(&plan, &overlay, &game.join("Game.exe"));
        assert_eq!(files.iter().map(|f| f.rel.as_str()).collect::<Vec<_>>(), ["dinput8.dll"]);
    }
}
