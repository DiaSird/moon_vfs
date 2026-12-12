//! The game's own data folder for the real data view: scanned on a thread (a data folder with
//! loose files from manual installs holds tens of thousands of them, too slow for a frame),
//! kept until Refresh or another folder.

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError, channel},
    },
};

use moon_overlay::ModFiles;

#[derive(Debug, Default)]
pub(super) struct GameData {
    /// The folder the files (or the scan running) are of.
    dir: Option<PathBuf>,
    files: Option<Arc<ModFiles>>,
    scan: Option<Receiver<ModFiles>>,
}

impl GameData {
    /// The files of `dir`, starting a scan when there are none for it yet. Returns whether a
    /// finished scan brought new files (the tree must be rebuilt).
    pub(super) fn poll(&mut self, dir: &Path) -> bool {
        if self.dir.as_deref() != Some(dir) {
            self.start(dir.to_path_buf());
            return false;
        }
        let Some(rx) = &self.scan else { return false };
        match rx.try_recv() {
            Ok(files) => {
                self.files = Some(Arc::new(files));
                self.scan = None;
                true
            }
            Err(TryRecvError::Empty) => false,
            // The thread died without a result: shown as an empty folder, not a scan forever.
            Err(TryRecvError::Disconnected) => {
                self.files = Some(Arc::default());
                self.scan = None;
                true
            }
        }
    }

    /// Scan again at the next poll (Refresh: files changed on disk).
    pub(super) fn forget(&mut self) {
        *self = Self::default();
    }

    pub(super) fn files(&self) -> Option<&ModFiles> {
        self.files.as_deref()
    }

    pub(super) const fn scanning(&self) -> bool {
        self.scan.is_some()
    }

    fn start(&mut self, dir: PathBuf) {
        let (tx, rx) = channel();
        let root = dir.clone();
        std::thread::spawn(move || {
            // A missing folder holds no file; the view then shows the mods alone.
            let _ = tx.send(moon_overlay::scan_dir(&root).unwrap_or_default());
        });
        *self = Self { dir: Some(dir), files: None, scan: Some(rx) };
    }
}
