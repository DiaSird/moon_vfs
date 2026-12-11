//! A profile: one mod list (order + enabled state) of an instance.
//!
//! Stored in the home's store (one row per profile), not as a file: the grid saves after every
//! edit, and a row update is atomic and cheap. MO2's `modlist.txt` is only read and written
//! by import and export (see `mo2`).

use std::path::PathBuf;

use moon_store::Store;
use serde::{Deserialize, Serialize, Serializer, ser::SerializeSeq as _};

use crate::{Instance, ModKind, ModList, error::Result};

#[derive(Debug, Clone)]
pub struct Profile {
    pub name: String,
    /// `<profiles dir>/<name>`: where per-profile game files (INIs, plugin lists) go.
    pub dir: PathBuf,
    pub mods: ModList,
    store: Store,
    /// Store namespace of the instance's profiles.
    ns: String,
}

/// One stored entry. Ids are not stored: they are assigned again on load.
#[derive(Serialize, Deserialize)]
struct Row<S> {
    name: S,
    enabled: bool,
    kind: ModKind,
}

/// Serializes the entries as rows without copying the names.
struct Rows<'a>(&'a ModList);

impl Serialize for Rows<'_> {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        let mut seq = s.serialize_seq(Some(self.0.len()))?;
        for e in self.0.entries() {
            seq.serialize_element(&Row { name: e.name.as_str(), enabled: e.enabled, kind: e.kind })?;
        }
        seq.end()
    }
}

impl Profile {
    pub(crate) const fn new(name: String, dir: PathBuf, mods: ModList, store: Store, ns: String) -> Self {
        Self { name, dir, mods, store, ns }
    }

    /// The stored list; `None` when the profile does not exist.
    pub(crate) fn read(store: &Store, ns: &str, name: &str) -> Result<Option<ModList>> {
        let Some(rows) = store.get::<Vec<Row<String>>>(ns, name)? else { return Ok(None) };
        let mut mods = ModList::new();
        for row in rows {
            mods.push(&row.name, row.enabled, row.kind);
        }
        Ok(Some(mods))
    }

    /// Write the list (one atomic row update).
    ///
    /// # Errors
    /// Fails on a store error.
    pub fn save(&self) -> Result<()> {
        Ok(self.store.put(&self.ns, &self.name, &Rows(&self.mods))?)
    }

    /// Write the list under another namespace and key (backups).
    pub(crate) fn save_as(&self, ns: &str, key: &str) -> Result<()> {
        Ok(self.store.put(ns, key, &Rows(&self.mods))?)
    }
}

impl Instance {
    /// Rename a mod or separator entry in every stored profile except `skip` (the open one,
    /// which the session saves itself). Like MO2: without this the other profiles would drop
    /// the old name and pick the new directory up as a new, disabled mod at the end.
    ///
    /// # Errors
    /// Fails on a store error; profiles before the failing one are already updated.
    pub fn rename_in_profiles(&self, from: &str, to: &str, kind: ModKind, skip: &str) -> Result<()> {
        for name in self.profile_names()? {
            if name == skip {
                continue;
            }
            let Some(mut mods) = Profile::read(&self.store, &self.profiles_ns, &name)? else { continue };
            let id = mods.entries().iter().find(|e| e.kind == kind && e.name.eq_ignore_ascii_case(from)).map(|e| e.id);
            let Some(entry) = id.and_then(|id| mods.get_mut(id)) else { continue };
            to.clone_into(&mut entry.name);
            self.profile(&name, mods).save()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{AppHome, GameRegistry, Instance, InstanceConfig, ModKind, ModList};

    #[test]
    fn list_round_trips_through_the_store() {
        let tmp = tempfile::tempdir().unwrap();
        let home = AppHome::open(tmp.path()).unwrap();
        let config = InstanceConfig::new("skyrimse", tmp.path().join("game"));
        let instance = Instance::create(&home, &GameRegistry::default(), "I", config).unwrap();
        assert_eq!(instance.config.selected_profile, "Default");
        for dir in ["a", "Group_separator"] {
            std::fs::create_dir_all(instance.mods_dir().join(dir)).unwrap();
        }
        let mut mods = ModList::new();
        mods.push("DLC", true, ModKind::Foreign);
        mods.push("Group_separator", false, ModKind::Regular);
        mods.push("a", true, ModKind::Regular);
        instance.create_profile("P", mods.clone()).unwrap();

        let loaded = instance.load_profile("P").unwrap();
        let view = |l: &ModList| l.entries().iter().map(|e| (e.name.clone(), e.enabled, e.kind)).collect::<Vec<_>>();
        assert_eq!(view(&loaded.mods), view(&mods));
        assert_eq!(instance.profile_names().unwrap(), ["Default", "P"]);
        assert_eq!(home.instance_names().unwrap(), ["I"]);

        let mut instance = instance;
        instance.copy_profile("P", "Q").unwrap();
        assert!(instance.copy_profile("P", "Q").is_err());
        instance.rename_profile("Default", "Main").unwrap();
        assert_eq!(instance.config.selected_profile, "Main");
        instance.remove_profile("Q").unwrap();
        assert_eq!(instance.profile_names().unwrap(), ["Main", "P"]);

        instance.rename_in_profiles("A", "b", ModKind::Regular, "Main").unwrap();
        let names = |p: &str| {
            let mods = super::Profile::read(&instance.store, &instance.profiles_ns, p).unwrap().unwrap();
            mods.entries().iter().map(|e| (e.name.clone(), e.enabled)).collect::<Vec<_>>()
        };
        let renamed = [("DLC".to_owned(), true), ("Group".to_owned(), false), ("b".to_owned(), true)];
        assert_eq!(names("P"), renamed);
        assert_ne!(names("Main"), names("P"));
    }
}
