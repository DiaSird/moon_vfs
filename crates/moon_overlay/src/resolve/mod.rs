//! Combining scanned mods into one virtual directory.
//!
//! Input: layers in ascending priority (index 0 is the lowest). Output: for every virtual file,
//! the layer that wins it and the layers it hides. This is the same rule as MO2 and usvfs: a
//! later (higher priority) layer replaces a file of an earlier one.

mod conflict;

use std::sync::Arc;

use rustc_hash::FxHashMap;
use smallvec::SmallVec;

pub use self::conflict::{ConflictState, LayerConflicts};
use crate::scan::ModFiles;

/// Who provides one virtual file.
#[derive(Debug, Clone)]
pub struct Slot {
    /// Display path of the winning layer's file.
    pub rel: Arc<str>,
    /// Index of the winning layer.
    pub winner: u32,
    /// Lower priority layers that also provide the file, lowest first. Inline storage for two:
    /// most conflicting files are shared by two or three mods, so this rarely allocates.
    pub hidden: SmallVec<u32, 2>,
}

/// The resolved virtual directory.
///
/// Holds only `Arc<str>` clones of the scanned keys, so it is cheap to rebuild after every
/// reorder and does not borrow the scans (the GUI can keep both without lifetimes).
#[derive(Debug, Clone, Default)]
pub struct Overlay {
    files: FxHashMap<Arc<str>, Slot>,
    conflicts: Vec<LayerConflicts>,
}

impl Overlay {
    /// Resolve `layers`, given in ascending priority.
    ///
    /// Cost: one hash insert per file of every layer; no I/O. A layer may be empty (a disabled
    /// slot is better left out by the caller, but an empty one is harmless).
    pub fn resolve<'a>(layers: impl IntoIterator<Item = &'a ModFiles>) -> Self {
        let layers: Vec<&ModFiles> = layers.into_iter().collect();
        let capacity = layers.iter().map(|l| l.len()).sum();
        let mut files: FxHashMap<Arc<str>, Slot> = FxHashMap::with_capacity_and_hasher(capacity, Default::default());

        for (index, layer) in layers.iter().enumerate() {
            let index = index as u32;
            for file in layer.iter() {
                // Cloning the key is a refcount increment, not an allocation.
                files
                    .entry(Arc::clone(&file.key))
                    .and_modify(|slot| {
                        slot.hidden.push(slot.winner);
                        slot.winner = index;
                        slot.rel = Arc::clone(&file.rel);
                    })
                    .or_insert_with(|| Slot { rel: Arc::clone(&file.rel), winner: index, hidden: SmallVec::new() });
            }
        }

        let file_counts: Vec<u32> = layers.iter().map(|l| l.len() as u32).collect();
        let conflicts = conflict::compute(&file_counts, files.values());
        Self { files, conflicts }
    }

    /// The slot of a folded key (see [`crate::path::fold`]).
    pub fn get(&self, key: &str) -> Option<&Slot> {
        self.files.get(key)
    }

    /// The layer that provides a folded key.
    pub fn winner(&self, key: &str) -> Option<u32> {
        self.get(key).map(|slot| slot.winner)
    }

    /// Every virtual file and its slot, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (&Arc<str>, &Slot)> {
        self.files.iter()
    }

    /// Number of virtual files.
    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Conflict summary of a layer, `None` for an index that was not resolved.
    pub fn conflicts(&self, layer: u32) -> Option<&LayerConflicts> {
        self.conflicts.get(layer as usize)
    }

    /// Conflict summaries of all layers, by layer index.
    pub fn all_conflicts(&self) -> &[LayerConflicts] {
        &self.conflicts
    }
}
