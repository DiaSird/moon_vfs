//! MO2's "Sort" button of the plugins tab: LOOT sorts the load order on a job thread, and the
//! result replaces the order after a backup of the old one (undo is "Restore backup").

use egui_glass::widgets::ToastLevel;
use moon_loot::{LootGame, Request};

use super::App;

/// The key of the sort's toast: "sorting…" turns into the result.
const TOAST: &str = "loot";

impl App {
    /// Start sorting the open profile's plugins.
    pub(super) fn loot_sort(&mut self) {
        if self.sorting {
            return;
        }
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
        self.notify(Some(TOAST), ToastLevel::Busy, "Sorting plugins with LOOT…".to_owned());
        self.sorting = true;
        self.jobs.loot_sort(request);
    }

    /// LOOT's answer: apply the order, or say why it could not sort.
    pub(super) fn loot_done(&mut self, result: Result<Vec<String>, String>) {
        self.sorting = false;
        let message = match result {
            Ok(order) => self.loot_sorted(&order),
            Err(e) => Err(format!("LOOT: {e}")),
        };
        match message {
            Ok(text) => self.notify(Some(TOAST), ToastLevel::Success, text),
            Err(text) => self.notify(Some(TOAST), ToastLevel::Error, text),
        }
    }

    /// Apply LOOT's order, keeping the old one as a backup; the message to show.
    fn loot_sorted(&mut self, order: &[String]) -> Result<String, String> {
        let Some(session) = &mut self.session else { return Err("No open profile".to_owned()) };
        let before: Vec<String> = session.plugins().plugins().iter().map(|p| p.name.clone()).collect();
        let after: Vec<String> = {
            let mut list = session.plugins().clone();
            list.set_order(order);
            list.plugins().iter().map(|p| p.name.clone()).collect()
        };
        let moved = before.iter().zip(&after).filter(|(b, a)| b != a).count();
        if moved == 0 {
            // Nothing to store: no backup either, or every press would add an identical one.
            return Ok("Already sorted: LOOT keeps the current order".to_owned());
        }
        session.create_backup(moon_core::BackupKind::Plugins).map_err(|e| format!("Backup before sorting: {e}"))?;
        session.edit_plugins(|list| list.set_order(order)).map_err(|e| format!("Plugins: {e}"))?;
        // The plugins tab caches per-position columns by generation: make it recompute.
        self.rows.invalidate();
        Ok(format!("Sorted with LOOT: {moved} plugins moved (the old order is in the backups)"))
    }
}
