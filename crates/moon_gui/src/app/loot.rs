//! MO2's "Sort" button of the plugins tab: LOOT sorts the load order on a job thread, and the
//! result replaces the order after a backup of the old one (undo is "Restore backup").

use moon_loot::{LootGame, Request};

use super::App;

impl App {
    /// Start sorting the open profile's plugins.
    pub(super) fn loot_sort(&mut self) {
        let Some(session) = &self.session else { return };
        let instance = &session.instance;
        let Some(game) = LootGame::for_id(&instance.game.id) else {
            self.error("LOOT does not support this game");
            return;
        };
        let data = instance.target_dir();
        let plugins = session
            .plugins()
            .plugins()
            .iter()
            .map(|p| {
                // The plugin as the game will see it: in the mod providing it, or in Data.
                let dir = match p.origin.and_then(|id| session.mods().get(id)) {
                    Some(entry) => session.mod_dir(&entry.dir_name()),
                    None => data.clone(),
                };
                (p.name.clone(), dir.join(&p.name))
            })
            .collect();
        // Highest priority first: the folder whose copy of a file wins comes first.
        let data_dirs = session
            .mods()
            .entries()
            .iter()
            .rev()
            .filter(|e| e.enabled && e.kind == moon_core::ModKind::Regular)
            .map(|e| session.mod_dir(&e.dir_name()))
            .collect();
        let local_dir =
            instance.game.plugins.as_ref().and_then(|rules| dirs::data_local_dir().map(|d| d.join(&rules.appdata)));
        let request = Request { game, game_dir: instance.config.game_dir.clone(), local_dir, plugins, data_dirs };
        self.info("Sorting with LOOT…");
        self.jobs.loot_sort(request);
    }

    /// Apply LOOT's order, keeping the old one as a backup.
    pub(super) fn loot_sorted(&mut self, order: Vec<String>) {
        let Some(session) = &mut self.session else { return };
        let before: Vec<String> = session.plugins().plugins().iter().map(|p| p.name.clone()).collect();
        if let Err(e) = session.create_backup(moon_core::BackupKind::Plugins) {
            self.error(format!("Backup before sorting: {e}"));
            return;
        }
        if let Err(e) = session.edit_plugins(|list| list.set_order(&order)) {
            self.error(format!("Plugins: {e}"));
            return;
        }
        // The plugins tab caches per-position columns by generation: make it recompute.
        self.rows.invalidate();
        let Some(session) = &self.session else { return };
        let after = session.plugins().plugins();
        let moved = before.iter().zip(after).filter(|(b, a)| **b != a.name).count();
        self.info(format!("Sorted with LOOT: {moved} plugins moved (the old order is in the backups)"));
    }
}
