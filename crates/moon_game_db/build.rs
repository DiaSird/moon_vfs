//! Turns `data/mo2_games.toml` into static tables (`$OUT_DIR/games.rs`): the program reads no
//! TOML at run time, and a broken file fails the build instead of a start.
#![allow(clippy::expect_used, reason = "a build script reports errors by panicking")]

use std::{fmt::Write as _, path::Path};

use serde::Deserialize;

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    game: Vec<Game>,
}

#[derive(Deserialize)]
struct Game {
    id: String,
    name: String,
    #[serde(default)]
    steam_ids: Vec<u32>,
    #[serde(default)]
    data_dir: String,
    #[serde(default)]
    mo2_names: Vec<String>,
    #[serde(default)]
    nexus_domain: String,
    #[serde(default)]
    nexus_id: u32,
    #[serde(default)]
    executables: Vec<Exe>,
    #[serde(default)]
    documents_dir: String,
    #[serde(default)]
    saves_dir: String,
    #[serde(default)]
    save_ext: String,
}

#[derive(Deserialize)]
struct Exe {
    title: String,
    binary: String,
}

fn main() {
    let source = "data/mo2_games.toml";
    println!("cargo::rerun-if-changed={source}");
    let text = std::fs::read_to_string(source).expect("read data/mo2_games.toml");
    let mut file: File = toml::from_str(&text).expect("parse data/mo2_games.toml");
    // Sorted by id: lookups are a binary search.
    file.game.sort_by(|a, b| a.id.cmp(&b.id));
    if let Some(pair) = file.game.windows(2).find(|w| w[0].id == w[1].id) {
        panic!("data/mo2_games.toml: game id `{}` twice", pair[0].id);
    }

    let mut out = String::from("/// Every game, sorted by id.\npub static GAMES: &[Game] = &[\n");
    for g in &file.game {
        let exes: String =
            g.executables.iter().map(|e| format!("Exe {{ title: {:?}, binary: {:?} }}, ", e.title, e.binary)).collect();
        writeln!(
            out,
            "    Game {{ id: {:?}, name: {:?}, steam_ids: &{:?}, data_dir: {:?}, mo2_names: &{:?}, \
             nexus_domain: {:?}, nexus_id: {}, executables: &[{exes}], documents_dir: {:?}, \
             saves_dir: {:?}, save_ext: {:?} }},",
            g.id,
            g.name,
            g.steam_ids,
            g.data_dir,
            g.mo2_names,
            g.nexus_domain,
            g.nexus_id,
            g.documents_dir,
            g.saves_dir,
            g.save_ext,
        )
        .expect("write to a String");
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("games.rs");
    std::fs::write(dest, out).expect("write games.rs");
}
