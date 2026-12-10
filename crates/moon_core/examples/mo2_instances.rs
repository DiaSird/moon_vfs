//! List MO2's global instances and what an import would use, without importing:
//!
//! ```sh
//! cargo run -p moon_core --example mo2_instances
//! ```

use moon_core::{GameRegistry, mo2};

fn main() {
    let games = GameRegistry::default();
    for found in mo2::instances::global_instances() {
        match mo2::read_config(&games, &found.dir) {
            Ok(c) => println!(
                "{}: {} | game {} | base {:?} | mods {} | profile {}",
                found.name,
                c.game,
                c.game_dir.display(),
                c.base_dir,
                c.mods_dir,
                c.selected_profile
            ),
            Err(e) => println!("{}: {} ({e})", found.name, found.game),
        }
    }
}
