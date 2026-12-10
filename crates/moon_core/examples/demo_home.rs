//! Create a demo home with one instance, mods, separators and conflicts, for trying the GUI:
//!
//! ```sh
//! cargo run -p moon_core --example demo_home -- <dir>
//! MOON_VFS_HOME=<dir>/.moon_vfs cargo run
//! ```

use moon_core::{AppHome, GameRegistry, Instance, InstanceConfig, ModKind, ModList};

/// A separator and its mods with their files.
type Group = (&'static str, &'static [(&'static str, &'static [&'static str])]);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).ok_or("usage: demo_home <dir>")?);
    let home = AppHome::open(dir.join(".moon_vfs"))?;
    let games = GameRegistry::default();
    let game_dir = dir.join("game");
    std::fs::create_dir_all(game_dir.join("Data"))?;
    let mut config = InstanceConfig::new("skyrimse", &game_dir);
    config.executables = vec![moon_core::instance::Executable {
        title: "SKSE".into(),
        binary: "%GAME_DIR%/skse64_loader.exe".into(),
        ..Default::default()
    }];
    let instance = match Instance::open(&home, &games, "Demo") {
        Ok(i) => i,
        Err(_) => Instance::create(&home, &games, "Demo", config)?,
    };
    let groups: [Group; 3] = [
        (
            "Textures",
            &[
                ("Noble Skyrim", &["textures/a.dds", "textures/b.dds"]),
                ("Skyland", &["textures/a.dds", "textures/c.dds"]),
            ],
        ),
        (
            "Animations",
            &[("Dynamic Animation Replacer", &["meshes/x.hkx"]), ("Paraglider", &["meshes/x.hkx", "meshes/y.hkx"])],
        ),
        (
            "Gameplay",
            &[
                ("SkyUI 日本語化", &["interface/skyui.swf"]),
                ("Precision", &["meshes/y.hkx", "precision.esp"]),
                ("Flinching", &["textures/b.dds"]),
            ],
        ),
    ];
    let mut list = ModList::new();
    for (group, mods) in groups {
        list.push(&format!("{group}_separator"), false, ModKind::Regular);
        std::fs::create_dir_all(instance.mods_dir().join(format!("{group}_separator")))?;
        for (name, files) in mods {
            for file in *files {
                let path = instance.mods_dir().join(name).join(file);
                std::fs::create_dir_all(path.parent().ok_or("no parent")?)?;
                std::fs::write(path, name)?;
            }
            list.push(name, true, ModKind::Regular);
        }
    }
    instance.create_profile("Default", list)?;
    #[derive(serde::Serialize)]
    struct Gui<'a> {
        last_instance: &'a str,
    }
    home.store().put(moon_core::home::ns::SETTINGS, "gui", &Gui { last_instance: "Demo" })?;
    println!("{}", home.root().display());
    Ok(())
}
