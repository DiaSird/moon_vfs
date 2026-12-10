use super::*;

/// A list `a b c d e` (lowest first), all enabled, and its ids.
fn list(names: &[&str]) -> (ModList, Vec<ModId>) {
    let mut list = ModList::new();
    let ids = names.iter().map(|n| list.push(n, true, ModKind::Regular)).collect();
    (list, ids)
}

fn names(list: &ModList) -> Vec<&str> {
    list.entries().iter().map(|e| e.name.as_str()).collect()
}

#[test]
fn move_relative_keeps_block_order() {
    let (mut l, id) = list(&["a", "b", "c", "d", "e"]);
    assert!(l.move_relative(&[id[3], id[0]], id[1], Side::After));
    assert_eq!(names(&l), ["b", "a", "d", "c", "e"]);
}

#[test]
fn move_relative_onto_itself_or_noop_is_rejected() {
    let (mut l, id) = list(&["a", "b", "c"]);
    assert!(!l.move_relative(&[id[1]], id[1], Side::Before));
    assert!(!l.move_relative(&[id[1]], id[2], Side::Before)); // already right before c
    assert_eq!(names(&l), ["a", "b", "c"]);
}

#[test]
fn move_to_absolute_priority() {
    let (mut l, id) = list(&["a", "b", "c", "d"]);
    assert!(l.move_to(&[id[0]], 2));
    assert_eq!(names(&l), ["b", "c", "a", "d"]);
    assert!(l.move_to(&[id[1]], 99)); // clamped to the end
    assert_eq!(names(&l), ["c", "a", "d", "b"]);
}

#[test]
fn apply_order_puts_unlisted_last() {
    let (mut l, id) = list(&["a", "b", "c"]);
    l.apply_order(&[id[2], id[0]]);
    assert_eq!(names(&l), ["c", "a", "b"]);
}

#[test]
fn separators_group_following_entries_and_cannot_be_enabled() {
    let mut l = ModList::new();
    let sep = l.push("Graphics_separator", true, ModKind::Regular);
    let a = l.push("a", true, ModKind::Regular);
    l.push("Audio_separator", false, ModKind::Regular);
    l.push("b", true, ModKind::Regular);

    let s = l.get(sep).unwrap();
    assert_eq!((s.kind, s.name.as_str(), s.enabled), (ModKind::Separator, "Graphics", false));
    assert_eq!(l.separator_group(sep), Some(1..2));
    assert_eq!(l.separator_of(a), Some(sep));
    assert_eq!(l.active_layers().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["a", "b"]);
}

#[test]
fn reconcile_drops_missing_and_appends_new_disabled() {
    let mut l = ModList::new();
    l.push("kept", true, ModKind::Regular);
    l.push("gone", true, ModKind::Regular);
    l.push("DLC: Dawnguard", true, ModKind::Foreign);
    l.reconcile(["Kept", "new_mod", "Group_separator"]);

    assert_eq!(names(&l), ["kept", "DLC: Dawnguard", "new_mod", "Group"]);
    assert!(!l.find("new_mod").unwrap().enabled);
}
