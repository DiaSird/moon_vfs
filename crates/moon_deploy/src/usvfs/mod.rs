// SPDX-License-Identifier: GPL-3.0-or-later
//
// Written with reference to Mod Organizer 2 (https://github.com/ModOrganizer2/modorganizer):
// - src/usvfsconnector.cpp (link order: mods by priority, then overwrite as create target)

//! The hooking backend (Windows): a usvfs-compatible DLL shows the overlay to the game.
//!
//! Mods are linked as whole directories, lowest priority first; the DLL resolves files itself
//! when the game opens them (a later link wins). The overwrite directory is linked last with
//! `CREATETARGET`, so files the game creates land there instead of in the game directory.
//!
//! Recommended DLL: <https://github.com/SARDONYX-sard/vfs> (`usvfs_x64.dll`, a fast drop-in
//! usvfs replacement); MO2's own `usvfs_x64.dll` works too.

mod ffi;
mod process;

use std::{
    ffi::{CString, OsStr},
    os::windows::ffi::OsStrExt as _,
    path::{Path, PathBuf},
};

use moon_overlay::{ExtraKind, MountPlan, Overlay};

use self::ffi::{Api, LINKFLAG_CREATETARGET, LINKFLAG_RECURSIVE};
use crate::{
    Backend, LaunchSpec, Running,
    error::{Error, Result},
};

/// Default DLL name, looked up next to the manager executable.
pub const DLL_NAME: &str = "usvfs_x64.dll";

#[derive(Debug)]
pub struct UsvfsBackend {
    api: Api,
    instance: CString,
    connected: bool,
}

impl UsvfsBackend {
    /// Load the DLL. `instance` names the shared memory of this VFS; use one name per manager
    /// instance so two running managers do not see each other's mods.
    ///
    /// # Errors
    /// Fails when the DLL cannot be loaded or lacks a required export.
    pub fn load(dll: &Path, instance: &str) -> Result<Self> {
        let api = Api::load(dll)?;
        let instance = CString::new(instance.replace('\0', "")).unwrap_or_default();
        Ok(Self { api, instance, connected: false })
    }

    /// `<exe dir>/usvfs_x64.dll`.
    pub fn default_dll() -> Option<PathBuf> {
        Some(std::env::current_exe().ok()?.parent()?.join(DLL_NAME))
    }

    fn link(&self, source: &Path, target: &Path, flags: u32) -> Result<()> {
        let (source, target) = (wide(source.as_os_str()), wide(target.as_os_str()));
        // SAFETY: both strings are NUL-terminated and live for the call.
        let ok = unsafe { (self.api.virtual_link_directory_static)(source.as_ptr(), target.as_ptr(), flags) };
        if ok == 0 { Err(last_error("usvfsVirtualLinkDirectoryStatic")) } else { Ok(()) }
    }
}

impl UsvfsBackend {
    fn link_file(&self, source: &Path, target: &Path) -> Result<()> {
        let Some(link_file) = self.api.virtual_link_file else {
            return Err(Error::Library {
                path: self.api.path.clone(),
                message: "usvfsVirtualLinkFile is not exported: profile-local INIs need it".into(),
            });
        };
        let (source, target) = (wide(source.as_os_str()), wide(target.as_os_str()));
        // SAFETY: both strings are NUL-terminated and live for the call.
        let ok = unsafe { link_file(source.as_ptr(), target.as_ptr(), 0) };
        if ok == 0 { Err(last_error("usvfsVirtualLinkFile")) } else { Ok(()) }
    }
}

impl Backend for UsvfsBackend {
    fn name(&self) -> &'static str {
        "usvfs"
    }

    fn mount(&mut self, plan: &MountPlan, _overlay: &Overlay) -> Result<()> {
        if !self.connected {
            if !self.api.create(&self.instance) {
                return Err(last_error("usvfsCreateVFS"));
            }
            self.connected = true;
        }
        // SAFETY: no arguments; valid after usvfsCreateVFS.
        unsafe { (self.api.clear_virtual_mappings)() };
        for layer in &plan.layers {
            self.link(layer, &plan.target, LINKFLAG_RECURSIVE)?;
        }
        if let Some(overwrite) = &plan.overwrite {
            // Created on first launch, not with the instance: the user picks where data goes.
            std::fs::create_dir_all(overwrite)
                .map_err(|source| crate::error::Error::Io { path: overwrite.clone(), source })?;
            self.link(overwrite, &plan.target, LINKFLAG_RECURSIVE | LINKFLAG_CREATETARGET)?;
        }
        for extra in &plan.extra {
            match extra.kind {
                ExtraKind::File => self.link_file(&extra.source, &extra.target)?,
                ExtraKind::Folder => {
                    std::fs::create_dir_all(&extra.source)
                        .map_err(|source| crate::error::Error::Io { path: extra.source.clone(), source })?;
                    self.link(&extra.source, &extra.target, LINKFLAG_RECURSIVE | LINKFLAG_CREATETARGET)?;
                }
            }
        }
        Ok(())
    }

    fn launch(&mut self, spec: &LaunchSpec) -> Result<Running> {
        process::create_hooked(&self.api, spec)
    }

    fn unmount(&mut self) -> Result<()> {
        if std::mem::take(&mut self.connected) {
            // SAFETY: no arguments; balanced with the usvfsCreateVFS in `mount`.
            unsafe { (self.api.disconnect_vfs)() };
        }
        Ok(())
    }
}

impl Drop for UsvfsBackend {
    fn drop(&mut self) {
        let _ = self.unmount();
    }
}

/// A NUL-terminated UTF-16 copy of an OS string.
pub(crate) fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(Some(0)).collect()
}

pub(crate) fn last_error(call: &'static str) -> Error {
    let code = std::io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
    Error::Usvfs { call, code }
}
