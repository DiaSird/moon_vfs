// SPDX-License-Identifier: GPL-3.0-or-later
//
// Written with reference to the UESP wiki (https://en.uesp.net/), CC BY-SA 2.5:
// - Skyrim Mod:Save File Format (plugin info, Skyrim SE's light plugins)
// - Fallout 4 Mod:Save File Format

//! The plugins a save was made with: the start of the game state after the screenshot,
//! compressed in Skyrim SE saves.

use std::io::{self, Read};

use crate::{Error, SaveGame, u16, u32, wstring};

/// The plugins a save needs, in its load order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SavePlugins {
    pub regular: Vec<String>,
    /// Light plugins (ESL), listed apart by Skyrim SE and Fallout 4.
    pub light: Vec<String>,
}

impl SavePlugins {
    /// Every plugin, regular ones first.
    pub fn all(&self) -> impl Iterator<Item = &str> {
        self.regular.iter().chain(&self.light).map(String::as_str)
    }
}

/// Bodies larger than this are rejected as corrupt (saves of big load orders reach ~100 MB).
const MAX_BODY: u32 = 1 << 30;
/// Skyrim SE's body compression.
const LZ4: u16 = 2;
const NONE: u16 = 0;

/// Read the plugin list; `r` is just after the screenshot. `compression`: Skyrim SE's.
pub(crate) fn read(r: &mut impl Read, game: SaveGame, compression: Option<u16>) -> Result<SavePlugins, Error> {
    match compression {
        Some(LZ4) => {
            let (plain, packed) = (u32(r)?, u32(r)?);
            if plain > MAX_BODY || packed > MAX_BODY {
                return Err(Error::Invalid("body size"));
            }
            let mut data = vec![0u8; packed as usize];
            r.read_exact(&mut data)?;
            let body = lz4_flex::block::decompress(&data, plain as usize).map_err(|_| Error::Invalid("lz4 body"))?;
            list(&mut body.as_slice(), game)
        }
        Some(NONE) => {
            let _sizes = (u32(r)?, u32(r)?);
            list(r, game)
        }
        // zlib, written only by some old SE builds: not worth a dependency.
        Some(_) => Err(Error::Invalid("compression")),
        None => list(r, game),
    }
}

fn list(r: &mut impl Read, game: SaveGame) -> Result<SavePlugins, Error> {
    let form_version = byte(r)?;
    if game == SaveGame::Fallout4 {
        let _game_version = wstring(r)?;
    }
    let _info_size = u32(r)?;
    let count = byte(r)?;
    let regular = names(r, usize::from(count))?;
    // Light plugins came with form version 78 (Skyrim SE 1.5.80) and 68 (Fallout 4).
    let light_from = if game == SaveGame::Fallout4 { 68 } else { 78 };
    let light = if form_version >= light_from {
        let count = u16(r)?;
        names(r, usize::from(count))?
    } else {
        Vec::new()
    };
    Ok(SavePlugins { regular, light })
}

fn names(r: &mut impl Read, count: usize) -> io::Result<Vec<String>> {
    (0..count).map(|_| wstring(r)).collect()
}

fn byte(r: &mut impl Read) -> io::Result<u8> {
    let mut b = [0u8; 1];
    r.read_exact(&mut b)?;
    Ok(b[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(form_version: u8, regular: &[&str], light: &[&str]) -> Vec<u8> {
        let mut v = vec![form_version];
        v.extend(0u32.to_le_bytes());
        v.push(regular.len() as u8);
        let add = |v: &mut Vec<u8>, s: &str| {
            v.extend((s.len() as u16).to_le_bytes());
            v.extend(s.as_bytes());
        };
        regular.iter().for_each(|s| add(&mut v, s));
        if form_version >= 78 {
            v.extend((light.len() as u16).to_le_bytes());
            light.iter().for_each(|s| add(&mut v, s));
        }
        v
    }

    #[test]
    fn reads_lz4_bodies_with_light_plugins() {
        let plain = body(78, &["Skyrim.esm", "A.esp"], &["L.esl"]);
        let packed = lz4_flex::block::compress(&plain);
        let mut v = (plain.len() as u32).to_le_bytes().to_vec();
        v.extend((packed.len() as u32).to_le_bytes());
        v.extend(packed);
        let p = read(&mut v.as_slice(), SaveGame::Skyrim, Some(LZ4)).unwrap();
        assert_eq!(p.all().collect::<Vec<_>>(), ["Skyrim.esm", "A.esp", "L.esl"]);
    }

    #[test]
    fn reads_plain_old_bodies() {
        let v = body(74, &["Skyrim.esm"], &[]);
        let p = read(&mut v.as_slice(), SaveGame::Skyrim, None).unwrap();
        assert_eq!((p.regular.as_slice(), p.light.len()), (["Skyrim.esm".to_owned()].as_slice(), 0));
    }
}
