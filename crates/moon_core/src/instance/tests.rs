//! Instance life cycle on a temporary home: create, open a session, MO2 round trip.

use std::fs;

use crate::{AppHome, GameRegistry, Instance, InstanceConfig, ModKind, Session, mo2};

fn setup() -> (tempfile::TempDir, AppHome, GameRegistry) {
    let tmp = tempfile::tempdir().unwrap();
    let home = AppHome::at(tmp.path().join(".moon_vfs"));
    (tmp, home, GameRegistry::default())
}

fn add_mod(instance: &Instance, name: &str, files: &[&str]) {
    for file in files {
        let path = instance.mods_dir().join(name).join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, name).unwrap();
    }
}

#[test]
fn data_on_another_drive_and_session_resolves() {
    let (tmp, home, games) = setup();
    let mut config = InstanceConfig::new("skyrimse", tmp.path().join("game"));
    config.base_dir = Some(tmp.path().join("other_drive")); // stands in for e.g. `E:\Modding`
    let instance = Instance::create(&home, &games, "Skyrim", config).unwrap();

    assert!(tmp.path().join("other_drive/mods").is_dir());
    assert_eq!(instance.target_dir(), tmp.path().join("game").join("Data"));
    assert_eq!(home.instance_names().unwrap(), ["Skyrim"]);

    add_mod(&instance, "A", &["a.esp", "shared.txt"]);
    add_mod(&instance, "B", &["SHARED.txt"]);
    let mut session = Session::open(instance, "Default").unwrap();
    // New mods arrive disabled.
    assert_eq!(session.overlay().len(), 0);

    let ids: Vec<_> = session.mods().entries().iter().map(|e| e.id).collect();
    session.edit(|m| m.set_enabled(&ids, true));
    session.save().unwrap();
    assert_eq!(session.overlay().winner("shared.txt").and_then(|l| session.mod_of_layer(l)), Some(ids[1]));

    // Reorder: A above B now wins.
    session.edit(|m| m.move_to(&[ids[0]], 1));
    assert_eq!(session.overlay().winner("shared.txt").and_then(|l| session.mod_of_layer(l)), Some(ids[0]));
    assert_eq!(session.plan().layers.len(), 2);
}

#[test]
fn mo2_export_then_import_shares_the_data() {
    let (tmp, home, games) = setup();
    let instance =
        Instance::create(&home, &games, "Src", InstanceConfig::new("fallout4", tmp.path().join("fo4"))).unwrap();
    add_mod(&instance, "Mod_separator", &[]);
    fs::create_dir_all(instance.mods_dir().join("Mod_separator")).unwrap();

    let mo2_dir = tmp.path().join("mo2");
    mo2::export(&instance, &mo2_dir).unwrap();
    let imported = mo2::import(&home, &games, &mo2_dir, "Imported").unwrap();

    assert_eq!(imported.game.id, "fallout4");
    assert_eq!(imported.mods_dir(), instance.mods_dir());
    let profile = imported.load_profile("Default").unwrap();
    assert_eq!(profile.mods.entries()[0].kind, ModKind::Separator);
}

#[test]
fn steam_detection_creates_one_instance_per_game() {
    let (tmp, home, games) = setup();
    let steam_root = tmp.path().join("steam");
    let apps = steam_root.join("steamapps");
    fs::create_dir_all(apps.join("common/Fallout 4")).unwrap();
    fs::write(apps.join("appmanifest_377160.acf"), r#""AppState" { "name" "Fallout 4" "installdir" "Fallout 4" }"#)
        .unwrap();
    let steam = moon_steam::Steam::from_root(steam_root);

    let created = crate::instance::create_from_steam(&home, &games, &steam).unwrap();
    assert_eq!(created.len(), 1);
    assert_eq!(created[0].name(), "Fallout 4");
    assert!(created[0].config.executables[0].binary.starts_with("%GAME_DIR%"));
    // Second run: already there.
    assert!(crate::instance::create_from_steam(&home, &games, &steam).unwrap().is_empty());
}
