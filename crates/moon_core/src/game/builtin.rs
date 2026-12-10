//! Built-in game definitions.
//!
//! The games MO2 supports with C++ plugins (the Bethesda games); the others come from MO2's
//! basic games plugins (`mo2_games.toml`).
//!
//! Kept as a compact table instead of a TOML file embedded at build time: the compiler checks
//! it, and adding a row is one line. Steam app ids are public store ids; `mo2_names` are the
//! names MO2 writes as `gameName`, so imported MO2 instances map to the right game.

use super::{ExecutableDef, GameDef};

/// `(id, name, steam app id, data dir, MO2 names, main executable)`
type Row = (&'static str, &'static str, u32, &'static str, &'static [&'static str], &'static str);

#[rustfmt::skip]
const GAMES: &[Row] = &[
    ("skyrimse",     "Skyrim Special Edition", 489_830,   "Data", &["Skyrim Special Edition"], "SkyrimSE.exe"),
    ("skyrimvr",     "Skyrim VR",              611_670,   "Data", &["Skyrim VR"],              "SkyrimVR.exe"),
    ("skyrim",       "Skyrim",                 72_850,    "Data", &["Skyrim"],                 "TESV.exe"),
    ("enderalse",    "Enderal Special Edition", 976_620,  "Data", &["Enderal Special Edition"], "SkyrimSE.exe"),
    ("oblivion",     "Oblivion",               22_330,    "Data", &["Oblivion"],               "Oblivion.exe"),
    ("morrowind",    "Morrowind",              22_320,    "Data Files", &["Morrowind"],        "Morrowind.exe"),
    ("fallout3",     "Fallout 3",              22_300,    "Data", &["Fallout 3"],              "Fallout3.exe"),
    ("falloutnv",    "Fallout New Vegas",      22_380,    "Data", &["New Vegas", "Fallout New Vegas"], "FalloutNV.exe"),
    ("fallout4",     "Fallout 4",              377_160,   "Data", &["Fallout 4"],              "Fallout4.exe"),
    ("fallout4vr",   "Fallout 4 VR",           611_660,   "Data", &["Fallout 4 VR"],           "Fallout4VR.exe"),
    ("starfield",    "Starfield",              1_716_740, "Data", &["Starfield"],              "Starfield.exe"),
];

pub(super) fn games() -> Vec<GameDef> {
    GAMES
        .iter()
        .map(|&(id, name, app, data, mo2, exe)| GameDef {
            id: id.into(),
            name: name.into(),
            steam_ids: vec![app],
            data_dir: data.into(),
            mo2_names: mo2.iter().map(|&n| n.into()).collect(),
            executables: vec![ExecutableDef { title: name.into(), binary: exe.into() }],
        })
        .collect()
}
