//! The tree model of the Data tab: the sorted virtual files, the visible rows and the open
//! folders.

use std::{cmp::Ordering, sync::Arc};

use moon_core::Session;

use super::DataPanel;

/// One virtual file.
#[derive(Debug)]
pub(super) struct Item {
    /// Display path, `/` separated.
    pub(super) rel: Arc<str>,
    pub(super) winner: u32,
    /// Layers that also have the file and lose it.
    pub(super) hidden: Box<[u32]>,
}

/// A visible row.
#[derive(Debug, Clone, Copy)]
pub(super) enum Row {
    /// Folder `comp` (component index) of `items[item].rel`.
    Dir {
        item: usize,
        comp: usize,
        open: bool,
    },
    File {
        item: usize,
        depth: usize,
    },
}

/// Paths ordered as a file browser shows them: in each folder, subfolders first, then files,
/// each by name ignoring case.
pub(super) fn tree_order(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.split('/').peekable(), b.split('/').peekable());
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) => {
                let (x_dir, y_dir) = (a.peek().is_some(), b.peek().is_some());
                let by_kind = y_dir.cmp(&x_dir);
                let by_name = || x.to_lowercase().cmp(&y.to_lowercase());
                match by_kind.then_with(by_name) {
                    Ordering::Equal => {}
                    other => return other,
                }
            }
            (x, y) => return x.is_some().cmp(&y.is_some()),
        }
    }
}

/// The case-folded path of the first `comps + 1` components of `rel`.
pub(super) fn prefix(rel: &str, comps: usize) -> String {
    rel.split('/').take(comps + 1).collect::<Vec<_>>().join("/").to_lowercase()
}

impl DataPanel {
    pub(super) fn rebuild_items(&mut self, session: &Session) {
        self.items = session
            .overlay()
            .iter()
            .map(|(_, slot)| Item {
                rel: slot.rel.clone(),
                winner: slot.winner,
                hidden: slot.hidden.iter().copied().collect(),
            })
            .collect();
        self.items.sort_unstable_by(|a, b| tree_order(&a.rel, &b.rel));
        self.dirty = true;
    }

    pub(super) fn rebuild_rows(&mut self) {
        self.rows.clear();
        let needle = self.filter.trim().to_lowercase();
        let keep = |item: &Item| {
            (!self.only_conflicts || !item.hidden.is_empty())
                && (needle.is_empty() || item.rel.to_lowercase().contains(&needle))
        };
        // Searching shows the matches as a flat list: opening folders to find them is slow.
        if !needle.is_empty() {
            let items = self.items.iter().enumerate().filter(|(_, i)| keep(i));
            self.rows.extend(items.map(|(item, _)| Row::File { item, depth: 0 }));
            self.dirty = false;
            return;
        }
        // Folders currently entered: (case-folded name, open and all parents open).
        let mut stack: Vec<(String, bool)> = Vec::new();
        for (index, item) in self.items.iter().enumerate() {
            if !keep(item) {
                continue;
            }
            let comps: Vec<&str> = item.rel.split('/').collect();
            let dirs = &comps[..comps.len() - 1];
            let common = stack.iter().zip(dirs).take_while(|((s, _), d)| *s == d.to_lowercase()).count();
            stack.truncate(common);
            for (comp, name) in dirs.iter().enumerate().skip(common) {
                let parent_open = stack.last().is_none_or(|(_, open)| *open);
                let open = parent_open && self.open.contains(&prefix(&item.rel, comp));
                if parent_open {
                    self.rows.push(Row::Dir { item: index, comp, open });
                }
                stack.push((name.to_lowercase(), open));
            }
            if stack.last().is_none_or(|(_, open)| *open) {
                self.rows.push(Row::File { item: index, depth: dirs.len() });
            }
        }
        self.dirty = false;
    }

    /// Open every folder below `under` (a case-folded folder path; empty: the whole tree),
    /// `under` included.
    pub(super) fn expand_below(&mut self, under: &str) {
        for item in &self.items {
            let depth = item.rel.matches('/').count();
            for comp in 0..depth {
                let key = prefix(&item.rel, comp);
                if under.is_empty() || key == under || key.starts_with(&format!("{under}/")) {
                    self.open.insert(key);
                }
            }
        }
        self.dirty = true;
    }

    /// Close every folder below `under` (empty: all), `under` included.
    pub(super) fn collapse_below(&mut self, under: &str) {
        if under.is_empty() {
            self.open.clear();
        } else {
            let inner = format!("{under}/");
            self.open.retain(|key| key != under && !key.starts_with(&inner));
        }
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_come_before_files_at_every_level() {
        let mut paths = vec!["b.txt", "A/z.txt", "a/B/c.txt", "c.esp", "a/a.txt"];
        paths.sort_by(|a, b| tree_order(a, b));
        assert_eq!(paths, ["a/B/c.txt", "a/a.txt", "A/z.txt", "b.txt", "c.esp"]);
    }

    #[test]
    fn prefix_is_case_folded() {
        assert_eq!(prefix("Meshes/Armor/x.nif", 1), "meshes/armor");
    }
}
