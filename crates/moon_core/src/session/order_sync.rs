//! Profiles that share one mod order: a move in one of them reorders the others the same
//! way, each keeping its own checks (`ProfileSettings::sync_order`). Also the one-off
//! "order like another profile".
//!
//! Spread on save, only when the order changed since the last spread: a toggle saves too,
//! and reading every synced profile for it would be wasted work.

use std::{
    hash::{Hash as _, Hasher as _},
    sync::atomic::Ordering,
};

use rustc_hash::FxHasher;

use super::Session;
use crate::{ModList, error::Result};

/// The order of a list, enabled states left out.
fn order_hash(list: &ModList) -> u64 {
    let mut h = FxHasher::default();
    for e in list.entries() {
        e.kind.hash(&mut h);
        e.name.to_lowercase().hash(&mut h);
    }
    h.finish()
}

impl Session {
    /// The current order counts as spread (a freshly opened profile).
    pub(super) fn mark_order_synced(&self) {
        self.synced_order.store(order_hash(self.mods()), Ordering::Relaxed);
    }

    /// Give the open profile's order to every other profile that syncs it, when the open one
    /// syncs too; `force` also when the order did not change (sync was just switched on).
    ///
    /// # Errors
    /// Fails on a store error; profiles before the failing one are already reordered.
    pub fn sync_order(&self, force: bool) -> Result<()> {
        let hash = order_hash(self.mods());
        if self.synced_order.swap(hash, Ordering::Relaxed) == hash && !force {
            return Ok(());
        }
        let instance = &self.instance;
        if !instance.profile_settings(&self.profile.name)?.sync_order {
            return Ok(());
        }
        for name in instance.profile_names()? {
            if name == self.profile.name || !instance.profile_settings(&name)?.sync_order {
                continue;
            }
            let mut other = instance.load_profile(&name)?;
            if other.mods.order_like(self.mods()) {
                other.save()?;
            }
        }
        Ok(())
    }

    /// Reorder the open profile like profile `name`, keeping the checks; then save (which
    /// spreads it when this profile syncs). Returns whether anything moved.
    ///
    /// # Errors
    /// Fails when the profile cannot be read or the list saved.
    pub fn order_like_profile(&mut self, name: &str) -> Result<bool> {
        let other = self.instance.load_profile(name)?;
        let moved = self.edit(|list| list.order_like(&other.mods));
        if moved {
            self.save()?;
        }
        Ok(moved)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        AppHome, GameRegistry, Instance, InstanceConfig, ModKind, ModList, Session, instance::ProfileSettings,
    };

    fn names(list: &ModList) -> Vec<(String, bool)> {
        list.entries().iter().map(|e| (e.name.clone(), e.enabled)).collect()
    }

    #[test]
    fn order_like_keeps_checks_and_places_unknown_entries_after_their_neighbor() {
        let mut mine = ModList::new();
        for (n, on) in [("a", true), ("b", false), ("x", true), ("c", true)] {
            mine.push(n, on, ModKind::Regular);
        }
        let mut other = ModList::new();
        for n in ["C", "a", "b"] {
            other.push(n, false, ModKind::Regular);
        }
        assert!(mine.order_like(&other));
        // x followed b: it stays after b.
        let want = [("c", true), ("a", true), ("b", false), ("x", true)];
        assert_eq!(names(&mine), want.map(|(n, on)| (n.to_owned(), on)));
        assert!(!mine.order_like(&other), "already in order");
    }

    #[test]
    fn a_move_in_a_synced_profile_reorders_the_other_synced_ones() {
        let tmp = tempfile::tempdir().unwrap();
        let home = AppHome::open(tmp.path().join(".moon_vfs")).unwrap();
        let config = InstanceConfig::new("skyrimse", tmp.path().join("game"));
        let instance = Instance::create(&home, &GameRegistry::default(), "I", config).unwrap();
        for m in ["a", "b"] {
            std::fs::create_dir_all(instance.mods_dir().join(m)).unwrap();
        }
        let mut list = ModList::new();
        list.push("a", true, ModKind::Regular);
        list.push("b", false, ModKind::Regular);
        let sync = ProfileSettings { sync_order: true, ..ProfileSettings::default() };
        for p in ["P", "Q", "R"] {
            instance.create_profile(p, list.clone()).unwrap();
        }
        instance.save_profile_settings("P", &sync).unwrap();
        instance.save_profile_settings("Q", &sync).unwrap();

        let mut session = Session::open(instance.clone(), "P").unwrap();
        session.edit(|l| {
            let a = l.find("a").unwrap().id;
            l.move_to(&[a], 1)
        });
        session.save().unwrap();

        let order = |p: &str| names(&instance.load_profile(p).unwrap().mods);
        let moved = vec![("b".to_owned(), false), ("a".to_owned(), true)];
        assert_eq!(order("Q"), moved);
        assert_eq!(order("R"), vec![("a".to_owned(), true), ("b".to_owned(), false)], "R does not sync");
    }
}
