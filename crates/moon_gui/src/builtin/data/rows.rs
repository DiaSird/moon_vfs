//! The visible rows of the Data tree and the folding: walks over the open folders only, so
//! the cost follows what is shown, not the size of the tree.

use rustc_hash::FxHashSet;

use super::tree::{Row, Tree};

impl Tree {
    /// The rows to show: the open folders' contents, or the matches as a flat list when
    /// filtering (opening folders to find matches is slow).
    pub(super) fn rows(&self, needle: &str, only_conflicts: bool, out: &mut Vec<Row>) {
        out.clear();
        if needle.is_empty() {
            self.walk(0, only_conflicts, out);
        } else {
            self.matches(0, needle, only_conflicts, out);
        }
    }

    /// Every matching file below `node` in tree order (open or not), as flat rows.
    fn matches(&self, node: u32, needle: &str, only_conflicts: bool, out: &mut Vec<Row>) {
        let n = &self.nodes[node as usize];
        for &dir in &n.dirs {
            self.matches(dir, needle, only_conflicts, out);
        }
        for &item in &n.files {
            let i = &self.items[item as usize];
            if (!only_conflicts || !i.hidden.is_empty()) && i.key.contains(needle) {
                out.push(Row::File { item, depth: 0 });
            }
        }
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
