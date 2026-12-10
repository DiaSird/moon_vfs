//! Deploy into a fake game directory and undo it: the game must end up byte-identical.

use std::{fs, path::Path};

use moon_overlay::{MountPlan, Overlay, scan_dir};

use super::*;

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn read(root: &Path, rel: &str) -> Option<String> {
    fs::read_to_string(root.join(rel)).ok()
}

#[test]
fn deploy_and_undeploy_restore_game_files() {
    for mode in [LinkMode::Hardlink, LinkMode::Symlink, LinkMode::Copy] {
        let tmp = tempfile::tempdir().unwrap();
        let (game, low, high, state) =
            (tmp.path().join("game"), tmp.path().join("low"), tmp.path().join("high"), tmp.path().join("state"));
        write(&game, "Skyrim.esm", "original");
        write(&low, "Skyrim.esm", "low");
        write(&low, "textures/a/b.dds", "low");
        write(&high, "textures/a/b.dds", "high");

        let plan = MountPlan { target: game.clone(), layers: vec![low, high], overwrite: None };
        let scans: Vec<_> = plan.all_layers().map(|p| scan_dir(p).unwrap()).collect();
        let overlay = Overlay::resolve(&scans);

        let mut backend = LinkBackend::new(&state, mode);
        backend.mount(&plan, &overlay).unwrap();
        assert!(backend.is_deployed());
        assert_eq!(read(&game, "Skyrim.esm").as_deref(), Some("low"), "{mode:?}");
        assert_eq!(read(&game, "textures/a/b.dds").as_deref(), Some("high"));

        // Mounting again first undoes the previous deployment (no double backup).
        backend.mount(&plan, &overlay).unwrap();
        backend.unmount().unwrap();
        assert!(!backend.is_deployed());
        assert_eq!(read(&game, "Skyrim.esm").as_deref(), Some("original"));
        assert!(!game.join("textures").exists());
    }
}

#[test]
fn unmount_without_deployment_is_a_no_op() {
    let tmp = tempfile::tempdir().unwrap();
    LinkBackend::new(tmp.path(), LinkMode::Hardlink).unmount().unwrap();
}
