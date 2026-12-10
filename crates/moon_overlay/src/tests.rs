//! Scan + resolve on real temporary directories: the path the manager takes at run time.

use std::{fs, path::Path};

use crate::{ConflictState, MountPlan, Overlay, path::fold, scan_dir, scan_dirs};

fn write(root: &Path, rel: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, rel).unwrap();
}

#[test]
fn scan_skips_meta_ini_and_folds_keys() {
    let dir = tempfile::tempdir().unwrap();
    write(dir.path(), "meta.ini");
    write(dir.path(), "Textures/A.dds");
    write(dir.path(), "sub/meta.ini"); // only the root one belongs to the manager

    let files = scan_dir(dir.path()).unwrap();
    let keys: Vec<&str> = files.iter().map(|f| &*f.key).collect();
    assert_eq!(keys, ["sub/meta.ini", "textures/a.dds"]);
    assert_eq!(&*files.get("textures/a.dds").unwrap().rel, "Textures/A.dds");
}

#[test]
fn higher_layer_wins_and_states_follow_mo2() {
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    // low: a, b      mid: A (case differs), c      high: a, b
    write(dirs[0].path(), "a.txt");
    write(dirs[0].path(), "b.txt");
    write(dirs[1].path(), "A.TXT");
    write(dirs[1].path(), "c.txt");
    write(dirs[2].path(), "a.txt");
    write(dirs[2].path(), "b.txt");

    let roots: Vec<_> = dirs.iter().map(|d| d.path().to_path_buf()).collect();
    let scans: Vec<_> = scan_dirs(&roots).into_iter().map(Result::unwrap).collect();
    let overlay = Overlay::resolve(&scans);

    assert_eq!(overlay.len(), 3);
    assert_eq!(overlay.winner(&fold("A.txt")), Some(2));
    assert_eq!(&overlay.get("a.txt").unwrap().hidden[..], [0, 1]);

    let state = |i| overlay.conflicts(i).unwrap().state;
    assert_eq!(state(0), ConflictState::Redundant);
    assert_eq!(state(1), ConflictState::Overwritten);
    assert_eq!(state(2), ConflictState::Overwrite);
    assert_eq!(overlay.conflicts(2).unwrap().wins_over, [0, 1]);
}

#[test]
fn plan_lists_winning_sources_with_overwrite_on_top() {
    let (mod_dir, overwrite) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    write(mod_dir.path(), "x/y.esp");
    write(overwrite.path(), "x/Y.esp");

    let plan = MountPlan {
        target: "target".into(),
        layers: vec![mod_dir.path().to_path_buf()],
        overwrite: Some(overwrite.path().to_path_buf()),
    };
    let scans: Vec<_> = plan.all_layers().map(|p| scan_dir(p).unwrap()).collect();
    let files = plan.files(&Overlay::resolve(&scans));

    assert_eq!(files.len(), 1);
    assert_eq!(files[0].rel, "x/Y.esp");
    assert_eq!(files[0].source, overwrite.path().join("x").join("Y.esp"));
}

#[test]
fn mixed_state() {
    let dirs: Vec<_> = (0..3).map(|_| tempfile::tempdir().unwrap()).collect();
    write(dirs[0].path(), "a");
    write(dirs[1].path(), "a");
    write(dirs[1].path(), "b");
    write(dirs[2].path(), "b");
    let scans: Vec<_> = dirs.iter().map(|d| scan_dir(d.path()).unwrap()).collect();
    let overlay = Overlay::resolve(&scans);
    assert_eq!(overlay.conflicts(1).unwrap().state, ConflictState::Mixed);
}
