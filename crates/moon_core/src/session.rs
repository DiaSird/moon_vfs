//! An opened profile: the mod list plus its scanned files and resolved overlay.
//!
//! The session is the one place that ties the model to `moon_overlay`. It keeps one scan per
//! mod directory and rebuilds only the overlay after an edit, so dragging a mod in a list of
//! thousands costs a hash pass over the files, never a disk scan.

use std::{path::PathBuf, sync::Arc};

use moon_overlay::{LayerConflicts, ModFiles, MountPlan, Overlay, scan_dir, scan_dirs};
use rustc_hash::FxHashMap;

use crate::{Instance, ModId, ModKind, ModList, Profile, error::Result};

#[derive(Debug)]
pub struct Session {
    pub instance: Instance,
    pub profile: Profile,
    /// Scans by lowercased directory name (names compare case-insensitively).
    scans: FxHashMap<String, Arc<ModFiles>>,
    overwrite: Arc<ModFiles>,
    overlay: Overlay,
    /// Mod of each overlay layer, by layer index; the last layer is the overwrite directory.
    layers: Vec<ModId>,
}

impl Session {
    /// Load a profile, scan every mod and resolve.
    ///
    /// # Errors
    /// Fails when the profile cannot be loaded.
    pub fn open(instance: Instance, profile: &str) -> Result<Self> {
        let profile = instance.load_profile(profile)?;
        let mut session = Self {
            instance,
            profile,
            scans: FxHashMap::default(),
            overwrite: Arc::default(),
            overlay: Overlay::default(),
            layers: Vec::new(),
        };
        session.rescan_all();
        Ok(session)
    }

    pub fn mods(&self) -> &ModList {
        &self.profile.mods
    }

    /// Edit the mod list, then re-resolve. Returns what `edit` returns.
    ///
    /// Going through this method is what guarantees the overlay never shows a stale order.
    pub fn edit<R>(&mut self, edit: impl FnOnce(&mut ModList) -> R) -> R {
        let result = edit(&mut self.profile.mods);
        self.resolve();
        result
    }

    /// Persist the mod list.
    ///
    /// # Errors
    /// Fails when `modlist.txt` cannot be written.
    pub fn save(&self) -> Result<()> {
        self.profile.save()
    }

    /// Directory of a mod.
    pub fn mod_dir(&self, name: &str) -> PathBuf {
        self.instance.mods_dir().join(name)
    }

    /// Scan every mod directory again (in parallel) and resolve.
    ///
    /// A directory that cannot be read counts as empty: the grid still shows the mod, and the
    /// error is visible as a mod without files rather than a session that fails to open.
    pub fn rescan_all(&mut self) {
        let names: Vec<String> =
            self.profile.mods.entries().iter().filter(|e| e.kind == ModKind::Regular).map(|e| e.dir_name()).collect();
        let dirs: Vec<PathBuf> = names.iter().map(|n| self.mod_dir(n)).collect();
        let scans = scan_dirs(&dirs);
        self.scans =
            names.into_iter().zip(scans).map(|(n, s)| (n.to_lowercase(), Arc::new(s.unwrap_or_default()))).collect();
        self.overwrite = Arc::new(scan_dir(&self.instance.overwrite_dir()).unwrap_or_default());
        self.resolve();
    }

    /// Scan one mod again (after installing or editing its files) and resolve.
    pub fn rescan(&mut self, id: ModId) {
        if let Some(entry) = self.profile.mods.get(id) {
            let name = entry.dir_name();
            let files = scan_dir(&self.mod_dir(&name)).unwrap_or_default();
            self.scans.insert(name.to_lowercase(), Arc::new(files));
            self.resolve();
        }
    }

    /// Rebuild the overlay from the current order. No I/O.
    pub fn resolve(&mut self) {
        let empty = ModFiles::default();
        let mut layers = Vec::new();
        let mut files: Vec<&ModFiles> = Vec::new();
        for entry in self.profile.mods.active_layers() {
            layers.push(entry.id);
            files.push(self.scans.get(&entry.dir_name().to_lowercase()).map_or(&empty, |s| s));
        }
        files.push(&self.overwrite);
        self.overlay = Overlay::resolve(files);
        self.layers = layers;
    }

    pub fn overlay(&self) -> &Overlay {
        &self.overlay
    }

    /// Overlay layer index of a mod, `None` when it is not an active layer.
    pub fn layer_of(&self, id: ModId) -> Option<u32> {
        self.layers.iter().position(|l| *l == id).map(|i| i as u32)
    }

    /// Mod of an overlay layer; `None` for the overwrite layer.
    pub fn mod_of_layer(&self, layer: u32) -> Option<ModId> {
        self.layers.get(layer as usize).copied()
    }

    /// Conflict summary of an active mod.
    pub fn conflicts(&self, id: ModId) -> Option<&LayerConflicts> {
        self.overlay.conflicts(self.layer_of(id)?)
    }

    /// Scanned files of a mod (also of disabled ones, for the info panel).
    pub fn files(&self, id: ModId) -> Option<&ModFiles> {
        let entry = self.profile.mods.get(id)?;
        self.scans.get(&entry.dir_name().to_lowercase()).map(|s| &**s)
    }

    /// The mount plan of the current order. Layer indexes match [`Self::overlay`].
    pub fn plan(&self) -> MountPlan {
        let mods_dir = self.instance.mods_dir();
        MountPlan {
            target: self.instance.target_dir(),
            layers: self.profile.mods.active_layers().map(|e| mods_dir.join(e.dir_name())).collect(),
            overwrite: Some(self.instance.overwrite_dir()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use crate::{AppHome, GameRegistry, Instance, InstanceConfig, Session};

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
}
