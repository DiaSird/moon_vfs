//! The conflicting files of one mod, file by file: MO2's mod information › Conflicts tab
//! ("winning file conflicts", "losing file conflicts", files without conflicts).

use std::sync::Arc;

use super::Session;
use crate::ModId;

#[derive(Debug, Clone, Default)]
/// The other side of each conflict is a mod, or `None` for the overwrite directory.
pub struct FileConflicts {
    /// Files this mod provides that also exist in lower mods: (path, the mods it beats).
    pub winning: Vec<(Arc<str>, Vec<Option<ModId>>)>,
    /// Files of this mod that a higher mod provides: (path, the winner).
    pub losing: Vec<(Arc<str>, Option<ModId>)>,
    /// Files no other active mod has.
    pub unique: Vec<Arc<str>>,
}

impl Session {
    /// The conflicts of a mod, by file. Empty for a mod that is not active: inactive mods
    /// take no part in the overlay. Computed on demand (one lookup per file of the mod).
    pub fn file_conflicts(&self, id: ModId) -> FileConflicts {
        let mut out = FileConflicts::default();
        let (Some(layer), Some(files)) = (self.layer_of(id), self.files(id)) else { return out };
        let other = |l: u32| self.mod_of_layer(l);
        for file in files.iter() {
            let Some(slot) = self.overlay().get(&file.key) else { continue };
            if slot.winner == layer {
                if slot.hidden.is_empty() {
                    out.unique.push(file.rel.clone());
                } else {
                    out.winning.push((file.rel.clone(), slot.hidden.iter().map(|&l| other(l)).collect()));
                }
            } else {
                out.losing.push((file.rel.clone(), other(slot.winner)));
            }
        }
        out
    }
}
