//! The tree model of the Data tab: folders as nodes built once per overlay, the visible rows
//! walked from the open folders only.
//!
//! An instance of 50k+ files must stay responsive: the tree is built in one pass over the
//! overlay (a hash lookup per folder level, no path sorting), each folder sorts only its own
//! children, and when only the winners change (a mod toggled or moved but the file set is
//! the same) the existing tree is patched instead of rebuilt.

use std::sync::Arc;

use moon_core::Session;
use rustc_hash::{FxHashMap, FxHashSet};

/// One virtual file.
#[derive(Debug)]
pub(super) struct Item {
    /// Folded path, also what the filter matches against (it is already lowercase).
    pub(super) key: Arc<str>,
    /// Display path, `/` separated.
    pub(super) rel: Arc<str>,
    pub(super) winner: u32,
    /// Layers that also have the file and lose it.
    pub(super) hidden: Box<[u32]>,
    parent: u32,
}

impl Item {
    pub(super) fn name(&self) -> &str {
        self.rel.rsplit('/').next().unwrap_or_default()
    }
}

/// One folder. Node 0 is the root (the data directory itself).
#[derive(Debug)]
pub(super) struct Node {
    pub(super) name: Box<str>,
    /// Folded path; the open state is remembered by it across rebuilds.
    pub(super) key: Box<str>,
    /// Display path of the folder.
    pub(super) rel: Box<str>,
    pub(super) depth: u16,
    pub(super) open: bool,
    /// Files in this folder and below that more than one mod provides.
    pub(super) conflicts: u32,
    /// The winner of a file below: the mod whose copy of the folder is shown on "open".
    pub(super) sample: u32,
    parent: u32,
    dirs: Vec<u32>,
    files: Vec<u32>,
}

/// A visible row.
#[derive(Debug, Clone, Copy)]
pub(super) enum Row {
    Dir(u32),
    /// A file at `depth` (0 with a filter: the full path is shown).
    File {
        item: u32,
        depth: u16,
    },
}

#[derive(Debug, Default)]
pub(super) struct Tree {
    pub(super) nodes: Vec<Node>,
    pub(super) items: Vec<Item>,
    /// Item index by folded key, for patching winners in place.
    by_key: FxHashMap<Arc<str>, u32>,
}

impl Tree {
    /// Build the tree of the session's overlay; `open` lists the open folders' keys.
    pub(super) fn build(session: &Session, open: &FxHashSet<Box<str>>) -> Self {
        let overlay = session.overlay();
        let mut tree = Self {
            nodes: vec![Node {
                name: "".into(),
                key: "".into(),
                rel: "".into(),
                depth: 0,
                open: true,
                conflicts: 0,
                sample: 0,
                parent: 0,
                dirs: Vec::new(),
                files: Vec::new(),
            }],
            items: Vec::with_capacity(overlay.len()),
            by_key: FxHashMap::with_capacity_and_hasher(overlay.len(), Default::default()),
        };
        // Folder by folded path; the keys borrow the overlay, which outlives this build.
        let mut dirs: FxHashMap<&str, u32> = FxHashMap::default();
        for (key, slot) in overlay.iter() {
            let mut parent = 0u32;
            // Walk the folded key and the display path together: same separators.
            let mut end = 0;
            let mut rel_end = 0;
            let (mut kparts, mut rparts) = (key.split('/'), slot.rel.split('/'));
            let comps = key.matches('/').count();
            for _ in 0..comps {
                let (k, r) = (kparts.next().unwrap_or_default(), rparts.next().unwrap_or_default());
                end += k.len() + usize::from(end != 0);
                rel_end += r.len() + usize::from(rel_end != 0);
                let folder = &key[..end];
                parent = match dirs.get(folder) {
                    Some(&node) => node,
                    None => {
                        let node = tree.nodes.len() as u32;
                        tree.nodes.push(Node {
                            name: r.into(),
                            key: folder.into(),
                            rel: slot.rel[..rel_end].into(),
                            depth: tree.nodes[parent as usize].depth + 1,
                            open: open.contains(folder),
                            conflicts: 0,
                            sample: slot.winner,
                            parent,
                            dirs: Vec::new(),
                            files: Vec::new(),
                        });
                        tree.nodes[parent as usize].dirs.push(node);
                        dirs.insert(folder, node);
                        node
                    }
                };
            }
            let item = tree.items.len() as u32;
            tree.nodes[parent as usize].files.push(item);
            tree.by_key.insert(Arc::clone(key), item);
            tree.items.push(Item {
                key: Arc::clone(key),
                rel: Arc::clone(&slot.rel),
                winner: slot.winner,
                hidden: slot.hidden.iter().copied().collect(),
                parent,
            });
        }
        tree.sort();
        tree.count_conflicts();
        tree
    }

    /// Patch winners and losers when the overlay has the same files as the tree. Returns
    /// false (and changes nothing) when the file set differs: the caller rebuilds.
    pub(super) fn patch(&mut self, session: &Session) -> bool {
        let overlay = session.overlay();
        if overlay.len() != self.items.len() || overlay.iter().any(|(key, _)| !self.by_key.contains_key(key)) {
            return false;
        }
        for (key, slot) in overlay.iter() {
            let item = &mut self.items[self.by_key[key] as usize];
            item.winner = slot.winner;
            item.rel = Arc::clone(&slot.rel);
            if item.hidden[..] != slot.hidden[..] {
                item.hidden = slot.hidden.iter().copied().collect();
            }
        }
        self.count_conflicts();
        true
    }

    /// Order each folder's children by name ignoring case (folders and files apart: folders
    /// are listed first, as file browsers do).
    fn sort(&mut self) {
        let Self { nodes, items, .. } = self;
        let names: Vec<String> = nodes.iter().map(|n| n.name.to_lowercase()).collect();
        for node in nodes.iter_mut() {
            node.dirs.sort_unstable_by(|&a, &b| names[a as usize].cmp(&names[b as usize]));
            node.files.sort_by_cached_key(|&i| items[i as usize].name().to_lowercase());
        }
    }

    fn count_conflicts(&mut self) {
        for node in &mut self.nodes {
            node.conflicts = 0;
        }
        for item in &self.items {
            if item.hidden.is_empty() {
                continue;
            }
            let mut node = item.parent;
            loop {
                self.nodes[node as usize].conflicts += 1;
                if node == 0 {
                    break;
                }
                node = self.nodes[node as usize].parent;
            }
        }
    }

    /// The rows to show: the open folders' contents, or the matches as a flat list when
    /// filtering (opening folders to find matches is slow).
    pub(super) fn rows(&self, needle: &str, only_conflicts: bool, out: &mut Vec<Row>) {
        out.clear();
        if !needle.is_empty() {
            let matches = self
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| (!only_conflicts || !i.hidden.is_empty()) && i.key.contains(needle));
            out.extend(matches.map(|(item, _)| Row::File { item: item as u32, depth: 0 }));
            return;
        }
        self.walk(0, only_conflicts, out);
    }

    fn walk(&self, node: u32, only_conflicts: bool, out: &mut Vec<Row>) {
        let n = &self.nodes[node as usize];
        for &dir in &n.dirs {
            let d = &self.nodes[dir as usize];
            if only_conflicts && d.conflicts == 0 {
                continue;
            }
            out.push(Row::Dir(dir));
            if d.open {
                self.walk(dir, only_conflicts, out);
            }
        }
        for &item in &n.files {
            if !only_conflicts || !self.items[item as usize].hidden.is_empty() {
                out.push(Row::File { item, depth: n.depth });
            }
        }
    }

    /// Open or close `node` and, with `below`, every folder under it; `open` mirrors it.
    pub(super) fn set_open(&mut self, node: u32, value: bool, below: bool, open: &mut FxHashSet<Box<str>>) {
        let mut stack = vec![node];
        while let Some(at) = stack.pop() {
            let n = &mut self.nodes[at as usize];
            if at != 0 {
                n.open = value;
                if value {
                    open.insert(n.key.clone());
                } else {
                    open.remove(&n.key);
                }
            }
            if below {
                stack.extend_from_slice(&self.nodes[at as usize].dirs);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(tree: &Tree, rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| match *row {
                Row::Dir(n) => format!("{}/", tree.nodes[n as usize].rel),
                Row::File { item, .. } => tree.items[item as usize].rel.to_string(),
            })
            .collect()
    }

    fn sample() -> Tree {
        let mut tree = Tree::default();
        tree.nodes.push(Node {
            name: "".into(),
            key: "".into(),
            rel: "".into(),
            depth: 0,
            open: true,
            conflicts: 0,
            sample: 0,
            parent: 0,
            dirs: vec![1],
            files: vec![1],
        });
        tree.nodes.push(Node {
            name: "Meshes".into(),
            key: "meshes".into(),
            rel: "Meshes".into(),
            depth: 1,
            open: false,
            conflicts: 0,
            sample: 0,
            parent: 0,
            dirs: Vec::new(),
            files: vec![0],
        });
        let item = |rel: &str, parent, hidden: &[u32]| Item {
            key: rel.to_lowercase().into(),
            rel: rel.into(),
            winner: 1,
            hidden: hidden.into(),
            parent,
        };
        tree.items = vec![item("Meshes/a.nif", 1, &[0]), item("b.esp", 0, &[])];
        tree.count_conflicts();
        tree
    }

    #[test]
    fn closed_folders_hide_their_files_and_filters_list_flat() {
        let mut tree = sample();
        let mut rows = Vec::new();
        tree.rows("", false, &mut rows);
        assert_eq!(names(&tree, &rows), ["Meshes/", "b.esp"]);

        let mut open = FxHashSet::default();
        tree.set_open(0, true, true, &mut open);
        tree.rows("", false, &mut rows);
        assert_eq!(names(&tree, &rows), ["Meshes/", "Meshes/a.nif", "b.esp"]);
        assert!(open.contains("meshes"));

        tree.rows("", true, &mut rows);
        assert_eq!(names(&tree, &rows), ["Meshes/", "Meshes/a.nif"]);
        tree.rows("b.e", false, &mut rows);
        assert_eq!(names(&tree, &rows), ["b.esp"]);
    }

    #[test]
    fn conflicts_count_up_to_the_root() {
        let tree = sample();
        assert_eq!(tree.nodes[0].conflicts, 1);
        assert_eq!(tree.nodes[1].conflicts, 1);
    }
}
