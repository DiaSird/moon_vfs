// SPDX-License-Identifier: GPL-3.0-or-later
//
// Written with reference to the UESP file format pages (https://en.uesp.net/wiki/Skyrim_Mod:Mod_File_Format)
// and Mod Organizer 2's plugin list (src/pluginlist.cpp: master/light flags).

//! The header record (`TES4`) of a Bethesda plugin: its flags and masters.
//!
//! Only the first record is read (a few hundred bytes), never the whole plugin: the plugins
//! tab must list hundreds of plugins instantly.

use std::{io::Read as _, path::Path};

/// Record flag: the plugin is a master (ESM).
const FLAG_MASTER: u32 = 0x1;
/// Record flag: the plugin is light (ESL), loaded in the FE slot (Skyrim SE, Fallout 4, Starfield).
const FLAG_LIGHT: u32 = 0x200;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Header {
    pub master: bool,
    pub light: bool,
    /// Plugins this one needs loaded before it.
    pub masters: Vec<String>,
}

impl Header {
    /// Read the header of `path`. `record_len`: 20 for Oblivion, 24 for later games.
    /// The extension counts as the games count it: `.esm` is a master, `.esl` master and light.
    /// An unreadable file gives the flags of its extension and no masters.
    pub fn read(path: &Path, record_len: usize) -> Self {
        let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
        let mut header = parse(path, record_len).unwrap_or_default();
        match ext.as_deref() {
            Some("esm") => header.master = true,
            Some("esl") => (header.master, header.light) = (true, true),
            _ => {}
        }
        header
    }
}

fn parse(path: &Path, record_len: usize) -> Option<Header> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = [0u8; 24];
    file.read_exact(&mut head[..record_len]).ok()?;
    if &head[..4] != b"TES4" {
        return None;
    }
    let size = u32::from_le_bytes(head[4..8].try_into().ok()?) as usize;
    let flags = u32::from_le_bytes(head[8..12].try_into().ok()?);
    // The header record of a plugin is small; a huge size means a broken file.
    if size > 1 << 20 {
        return None;
    }
    let mut data = vec![0u8; size];
    file.read_exact(&mut data).ok()?;

    let mut masters = Vec::new();
    let mut at = 0;
    while at + 6 <= data.len() {
        let kind = &data[at..at + 4];
        let len = u16::from_le_bytes([data[at + 4], data[at + 5]]) as usize;
        let body = data.get(at + 6..at + 6 + len)?;
        if kind == b"MAST" {
            let end = body.iter().position(|&b| b == 0).unwrap_or(body.len());
            // Plugin names are Windows-1252; ASCII covers practically all of them.
            masters.push(body[..end].iter().map(|&b| char::from(b)).collect());
        }
        at += 6 + len;
    }
    Some(Header { master: flags & FLAG_MASTER != 0, light: flags & FLAG_LIGHT != 0, masters })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal TES4 record with the given flags and masters (24-byte record header).
    fn plugin(flags: u32, masters: &[&str]) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend(b"HEDR");
        data.extend(12u16.to_le_bytes());
        data.extend([0u8; 12]);
        for m in masters {
            data.extend(b"MAST");
            data.extend(((m.len() + 1) as u16).to_le_bytes());
            data.extend(m.as_bytes());
            data.push(0);
            data.extend(b"DATA");
            data.extend(8u16.to_le_bytes());
            data.extend([0u8; 8]);
        }
        let mut out = Vec::new();
        out.extend(b"TES4");
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(flags.to_le_bytes());
        out.extend([0u8; 12]);
        out.extend(data);
        out
    }

    #[test]
    fn reads_flags_and_masters() {
        let dir = tempfile::tempdir().unwrap();
        let esp = dir.path().join("a.esp");
        std::fs::write(&esp, plugin(FLAG_LIGHT, &["Skyrim.esm", "Update.esm"])).unwrap();
        let h = Header::read(&esp, 24);
        assert_eq!((h.master, h.light), (false, true));
        assert_eq!(h.masters, ["Skyrim.esm", "Update.esm"]);

        let esm = dir.path().join("b.esm");
        std::fs::write(&esm, b"not a plugin").unwrap();
        assert!(Header::read(&esm, 24).master);
    }
}
