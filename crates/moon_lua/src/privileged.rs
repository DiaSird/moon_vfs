//! `ctx.unsafe`: what cannot be sandboxed, for plugins the user gave a permission. Each
//! permission is narrow: `process` reaches only programs Moon VFS started (their pids are in
//! the snapshot), never any pid. The changes come back as effects; the GUI checks the pid
//! again before applying them.

use std::collections::BTreeSet;

use mlua::{Lua, Table};

use crate::{api::bind, ctx::Effect, snapshot::Snapshot};

/// Every permission a manifest may ask for, with what it allows.
pub const PERMISSIONS: &[(&str, &str)] = &[
    ("process", "Change the CPUs and the priority of programs Moon VFS started."),
    (MOD_FILES_READ, "List the files in a mod you open from its context menu."),
    (MOD_FILES_WRITE, "Rename and edit files in a mod you open from its context menu."),
];

pub const MOD_FILES_READ: &str = "mod_files_read";
pub const MOD_FILES_WRITE: &str = "mod_files_write";

/// A process priority `set_priority` takes, as Moon VFS's program editor offers them
/// (no realtime: it can freeze the system).
pub const PRIORITIES: &[&str] = &["idle", "below_normal", "normal", "above_normal", "high"];

/// Add `ctx.unsafe` with the modules of the `granted` permissions; nothing without one.
pub(crate) fn add(lua: &Lua, ctx: &Table, snap: &Snapshot, granted: &BTreeSet<String>) -> mlua::Result<()> {
    if granted.is_empty() {
        return Ok(());
    }
    let module = lua.create_table()?;
    if granted.contains("process") {
        let process = lua.create_table()?;
        let started = snap.started.clone();
        let ours = move |pid: u32| {
            if started.contains(&pid) {
                Ok(())
            } else {
                Err(mlua::Error::runtime(format!("process {pid} was not started by Moon VFS")))
            }
        };
        let check = ours.clone();
        bind::function(lua, &process, "moon.Process", "set_affinity", move |lua, (pid, mask): (u32, u64)| {
            check(pid)?;
            if mask == 0 {
                return Err(mlua::Error::runtime("set_affinity: a mask without any CPU"));
            }
            crate::ctx::push(lua, Effect::Tune { pid, affinity: Some(mask), priority: None });
            Ok(())
        })?;
        bind::function(lua, &process, "moon.Process", "set_priority", move |lua, (pid, level): (u32, String)| {
            ours(pid)?;
            let Some(level) = PRIORITIES.iter().find(|p| **p == level) else {
                return Err(mlua::Error::runtime(format!("set_priority: `{level}` is not one of {PRIORITIES:?}")));
            };
            crate::ctx::push(lua, Effect::Tune { pid, affinity: None, priority: Some((*level).to_owned()) });
            Ok(())
        })?;
        module.set("process", process)?;
    }
    if granted.contains(MOD_FILES_WRITE) {
        crate::mod_action::add(lua, &module)?;
    }
    ctx.set("unsafe", module)
}
