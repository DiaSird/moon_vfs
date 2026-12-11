//! The load order of a Bethesda game's plugins (`.esp`, `.esm`, `.esl`): MO2's plugins tab.
//!
//! The list is stored per profile (in the home's store) as names in load order with their
//! enabled state. It is reconciled with the plugins that exist (game data directory plus the
//! active mods' roots) whenever the mod list changes, as MO2 does:
//!
//! * the game's primary plugins (`Skyrim.esm`, ...) come first and are always enabled;
//! * masters (ESM/ESL or master-flagged) load before the other plugins;
//! * new plugins are appended, disabled; plugins that are gone are dropped.

mod header;
pub mod txt;

use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};

pub use self::header::Header;
use crate::ModId;

/// One plugin of the load order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plugin {
    pub name: String,
    pub enabled: bool,
    /// The mod that provides it; `None` for the game's own data directory.
    pub origin: Option<ModId>,
    pub header: Header,
    /// A primary plugin of the game: loaded first, cannot be disabled.
    pub primary: bool,
}

impl Plugin {
    /// Loaded before regular plugins (ESM, ESL, or master flag).
    pub const fn is_master(&self) -> bool {
        self.header.master
    }
}

/// A plugin that exists, found while reconciling.
#[derive(Debug, Clone)]
pub struct Found {
    pub name: String,
    pub origin: Option<ModId>,
    pub header: Header,
}

/// The stored form: names in load order and whether they are enabled.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored(pub Vec<(String, bool)>);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PluginList {
    plugins: Vec<Plugin>,
}

impl PluginList {
    pub fn plugins(&self) -> &[Plugin] {
        &self.plugins
    }

    pub fn stored(&self) -> Stored {
        Stored(self.plugins.iter().map(|p| (p.name.clone(), p.enabled)).collect())
    }

    /// Bring the list in line with the plugins that exist, keeping the stored order and
    /// states (`order`: the stored list, or the current one).
    pub fn reconcile(&mut self, order: &Stored, found: Vec<Found>, primary: &[String]) {
        let mut by_name: FxHashMap<String, Found> = found.into_iter().map(|f| (f.name.to_lowercase(), f)).collect();
        let mut plugins = Vec::with_capacity(by_name.len());
        // Primaries first, in the game's order, when they exist.
        for name in primary {
            if let Some(f) = by_name.remove(&name.to_lowercase()) {
                plugins.push(Plugin { name: f.name, enabled: true, origin: f.origin, header: f.header, primary: true });
            }
        }
        for (name, enabled) in &order.0 {
            if let Some(f) = by_name.remove(&name.to_lowercase()) {
                plugins.push(Plugin {
                    name: f.name,
                    enabled: *enabled,
                    origin: f.origin,
                    header: f.header,
                    primary: false,
                });
            }
        }
        // New plugins: in a stable order (masters first, then by name), disabled.
        let mut new: Vec<Found> = by_name.into_values().collect();
        new.sort_by(|a, b| {
            b.header.master.cmp(&a.header.master).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        plugins.extend(new.into_iter().map(|f| Plugin {
            name: f.name,
            enabled: false,
            origin: f.origin,
            header: f.header,
            primary: false,
        }));
        // Masters before regular plugins; a stable sort keeps the user's order within each.
        plugins.sort_by_key(|p| (!p.primary, !p.is_master()));
        self.plugins = plugins;
    }

    /// Enable or disable plugins by name (primaries stay enabled).
    pub fn set_enabled(&mut self, names: &[String], enabled: bool) {
        let names: FxHashSet<String> = names.iter().map(|n| n.to_lowercase()).collect();
        for p in &mut self.plugins {
            if !p.primary && names.contains(&p.name.to_lowercase()) {
                p.enabled = enabled;
            }
        }
    }

    /// Move plugins (by name) to `index` in the list; masters stay above regular plugins.
    pub fn move_to(&mut self, names: &[String], index: usize) {
        let names: FxHashSet<String> = names.iter().map(|n| n.to_lowercase()).collect();
        let (moved, mut rest): (Vec<Plugin>, Vec<Plugin>) =
            self.plugins.drain(..).partition(|p| !p.primary && names.contains(&p.name.to_lowercase()));
        let at = index.min(rest.len());
        rest.splice(at..at, moved);
        rest.sort_by_key(|p| (!p.primary, !p.is_master()));
        self.plugins = rest;
    }

    /// Put the plugins in `order` (names, any case), as a sorter (LOOT) computed it. Plugins
    /// not named keep their relative order after the named ones; primaries stay first and
    /// masters above regular plugins whatever the order says.
    pub fn set_order(&mut self, order: &[String]) {
        let rank: FxHashMap<String, usize> = order.iter().enumerate().map(|(i, n)| (n.to_lowercase(), i)).collect();
        self.plugins.sort_by_key(|p| rank.get(&p.name.to_lowercase()).copied().unwrap_or(usize::MAX));
        self.plugins.sort_by_key(|p| (!p.primary, !p.is_master()));
    }

    /// The load order index shown in the list: `0A` for regular slots, `FE:01F` for light
    /// plugins (which share slot FE), `None` for disabled plugins.
    pub fn indexes(&self, light_supported: bool) -> Vec<Option<String>> {
        let (mut regular, mut light) = (0u32, 0u32);
        self.plugins
            .iter()
            .map(|p| {
                if !p.enabled {
                    return None;
                }
                if light_supported && p.header.light {
                    light += 1;
                    Some(format!("FE:{:03X}", light - 1))
                } else {
                    regular += 1;
                    Some(format!("{:02X}", regular - 1))
                }
            })
            .collect()
    }

    /// Masters an enabled plugin needs that are not enabled before it, per plugin.
    pub fn missing_masters(&self) -> Vec<Vec<&str>> {
        let mut loaded: FxHashSet<String> = FxHashSet::default();
        self.plugins
            .iter()
            .map(|p| {
                let missing = if p.enabled {
                    p.header
                        .masters
                        .iter()
                        .filter(|m| !loaded.contains(&m.to_lowercase()))
                        .map(String::as_str)
                        .collect()
                } else {
                    Vec::new()
                };
                if p.enabled {
                    loaded.insert(p.name.to_lowercase());
                }
                missing
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(name: &str, master: bool) -> Found {
        Found { name: name.into(), origin: None, header: Header { master, ..Header::default() } }
    }

    #[test]
    fn primaries_first_masters_before_plugins_and_new_ones_disabled() {
        let mut list = PluginList::default();
        let stored = Stored(vec![("b.esp".into(), true), ("Mod.esm".into(), true), ("gone.esp".into(), true)]);
        let found =
            vec![found("Skyrim.esm", true), found("b.esp", false), found("Mod.esm", true), found("new.esp", false)];
        list.reconcile(&stored, found, &["Skyrim.esm".into()]);
        let names: Vec<_> = list.plugins().iter().map(|p| (p.name.as_str(), p.enabled)).collect();
        assert_eq!(names, [("Skyrim.esm", true), ("Mod.esm", true), ("b.esp", true), ("new.esp", false)]);

        list.set_enabled(&["new.esp".into(), "Skyrim.esm".into()], true);
        list.move_to(&["new.esp".into()], 0);
        let names: Vec<_> = list.plugins().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Skyrim.esm", "Mod.esm", "new.esp", "b.esp"]);
        assert_eq!(list.indexes(true), [Some("00".into()), Some("01".into()), Some("02".into()), Some("03".into())]);
    }

    #[test]
    fn light_plugins_get_fe_slots_and_missing_masters_are_found() {
        let mut list = PluginList::default();
        let mut light = found("l.esp", false);
        light.header.light = true;
        light.header.masters = vec!["Absent.esm".into()];
        list.reconcile(
            &Stored(vec![("l.esp".into(), true)]),
            vec![found("Skyrim.esm", true), light],
            &["Skyrim.esm".into()],
        );
        assert_eq!(list.indexes(true), [Some("00".into()), Some("FE:000".into())]);
        assert_eq!(list.missing_masters()[1], ["Absent.esm"]);
    }

    #[test]
    fn set_order_follows_the_sorter_but_keeps_masters_first() {
        let plugin = |name: &str, master| Plugin {
            name: name.to_owned(),
            enabled: true,
            origin: None,
            header: Header { master, ..Header::default() },
            primary: false,
        };
        let mut list =
            PluginList { plugins: vec![plugin("a.esm", true), plugin("b.esp", false), plugin("c.esp", false)] };
        list.set_order(&["C.esp".to_owned(), "b.esp".to_owned(), "a.esm".to_owned()]);
        let names: Vec<&str> = list.plugins().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["a.esm", "c.esp", "b.esp"]);
    }
}
