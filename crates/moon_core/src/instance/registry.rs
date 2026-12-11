//! Removing and renaming instances: the instance manager's commands.
//!
//! An instance's rows are its config plus three namespace trees (profiles, load orders,
//! backups), changed in one transaction. Its data folders (mods, downloads, overwrite) are
//! never deleted here: they may be an MO2 instance's, used in place.

use crate::{
    AppHome,
    error::{Error, IoAt as _, Result},
    home::ns,
    session::validate_name,
};

/// The namespace trees holding an instance's rows besides its config.
fn trees(name: &str) -> [String; 3] {
    [ns::profiles(name), format!("{}/{name}", ns::PLUGINS), format!("{}/{name}", ns::BACKUP)]
}

impl AppHome {
    /// Forget an instance: its config, profiles, load orders and backups. Its folders stay.
    ///
    /// # Errors
    /// Fails on a store error.
    pub fn remove_instance(&self, name: &str) -> Result<()> {
        self.store().batch(|b| {
            b.remove(ns::INSTANCE, name)?;
            for tree in trees(name) {
                b.clear_tree(&tree)?;
            }
            Ok(())
        })?;
        Ok(())
    }

    /// Rename an instance. Its default folder in the home moves too (mods stored there keep
    /// their place in it); folders elsewhere are not touched.
    ///
    /// # Errors
    /// Fails on an invalid or taken name, a folder that cannot be renamed, or a store error.
    pub fn rename_instance(&self, from: &str, to: &str) -> Result<()> {
        let to = validate_name(to)?;
        if to == from {
            return Ok(());
        }
        let config: crate::InstanceConfig =
            self.store().get(ns::INSTANCE, from)?.ok_or_else(|| Error::Invalid(format!("no instance `{from}`")))?;
        let (old_dir, new_dir) = (self.instance_dir(from), self.instance_dir(to));
        // A case-only rename is the same folder on Windows.
        let same = from.eq_ignore_ascii_case(to);
        if (self.store().contains(ns::INSTANCE, to)? || new_dir.exists()) && !same {
            return Err(Error::InstanceExists(to.to_owned()));
        }
        let moved = old_dir.exists();
        if moved {
            std::fs::rename(&old_dir, &new_dir).at(&old_dir)?;
        }
        let renamed = self.store().batch(|b| {
            b.remove(ns::INSTANCE, from)?;
            b.put(ns::INSTANCE, to, &config)?;
            for (old, new) in trees(from).iter().zip(trees(to)) {
                b.rename_tree(old, &new)?;
            }
            Ok(())
        });
        if let Err(e) = renamed {
            // Put the folder back: the rows still name the old instance.
            if moved {
                let _ = std::fs::rename(&new_dir, &old_dir);
            }
            return Err(e.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::{AppHome, GameRegistry, Instance, InstanceConfig, ModList};

    #[test]
    fn rename_moves_every_row_and_remove_forgets_them() {
        let tmp = tempfile::tempdir().unwrap();
        let home = AppHome::open(tmp.path().join(".moon_vfs")).unwrap();
        let games = GameRegistry::default();
        let config = InstanceConfig::new("skyrimse", tmp.path().join("game"));
        let instance = Instance::create(&home, &games, "A", config).unwrap();
        instance.create_profile("P", ModList::new()).unwrap();
        std::fs::create_dir_all(home.instance_dir("A").join("mods")).unwrap();

        home.rename_instance("A", "B").unwrap();
        assert_eq!(home.instance_names().unwrap(), ["B"]);
        let b = Instance::open(&home, &games, "B").unwrap();
        assert_eq!(b.profile_names().unwrap(), ["Default", "P"]);
        assert!(home.instance_dir("B").join("mods").is_dir());

        home.remove_instance("B").unwrap();
        assert!(home.instance_names().unwrap().is_empty());
        assert!(home.store().keys(&crate::home::ns::profiles("B")).unwrap().is_empty());
        assert!(home.instance_dir("B").is_dir(), "folders stay");
    }
}
