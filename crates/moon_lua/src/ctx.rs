//! The `ctx` table a plugin function gets: the snapshot as Lua values, and the functions that
//! ask the host for something. Requests are collected as [`Effect`]s during the call and
//! handed to the GUI afterwards, which applies them through its usual edit path.

use std::{cell::RefCell, rc::Rc};

use mlua::{Lua, Table, Value as LuaValue};

use crate::{
    manifest::Values,
    snapshot::{Mod, Run, Snapshot},
};

/// How bad a log line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

/// Something a plugin asked the host to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// A line for the log window.
    Log(Level, String),
    /// A short message for the status bar.
    Notify(String),
    /// Check or uncheck these mods of the open profile.
    SetEnabled(Vec<String>, bool),
}

/// The effects of the running call (Lua app data).
#[derive(Default)]
pub(crate) struct Effects(pub(crate) RefCell<Vec<Effect>>);

fn push(lua: &Lua, effect: Effect) {
    if let Some(effects) = lua.app_data_ref::<Effects>() {
        effects.0.borrow_mut().push(effect);
    }
}

/// `ctx` for one call.
pub(crate) fn build(lua: &Lua, snap: &Snapshot, settings: &Values) -> mlua::Result<Table> {
    let ctx = lua.create_table()?;
    let strings = |pairs: &[(&str, &str)]| -> mlua::Result<Table> {
        let t = lua.create_table()?;
        for (k, v) in pairs {
            t.set(*k, *v)?;
        }
        Ok(t)
    };
    let g = &snap.game;
    ctx.set(
        "game",
        strings(&[
            ("id", &g.id),
            ("name", &g.name),
            ("dir", &g.dir),
            ("data_dir", &g.data_dir),
            ("documents_dir", &g.documents_dir),
            ("saves_dir", &g.saves_dir),
        ])?,
    )?;
    let i = &snap.instance;
    ctx.set(
        "instance",
        strings(&[
            ("name", &i.name),
            ("dir", &i.dir),
            ("mods_dir", &i.mods_dir),
            ("downloads_dir", &i.downloads_dir),
            ("overwrite_dir", &i.overwrite_dir),
        ])?,
    )?;
    let profile = strings(&[("name", &snap.profile.name), ("dir", &snap.profile.dir)])?;
    profile.set("local_inis", snap.profile.local_inis)?;
    profile.set("local_saves", snap.profile.local_saves)?;
    ctx.set("profile", profile)?;
    ctx.set("mods", mods(lua, &Rc::new(snap.mods.clone()), snap.instance.mods_dir.clone())?)?;

    let values = lua.create_table()?;
    for (id, value) in settings {
        values.set(id.as_str(), value.to_lua(lua)?)?;
    }
    ctx.set("settings", values)?;

    let log = lua.create_table()?;
    for (name, level) in [("info", Level::Info), ("warn", Level::Warn), ("error", Level::Error)] {
        let f = lua.create_function(move |lua, text: String| {
            push(lua, Effect::Log(level, text));
            Ok(())
        })?;
        log.set(name, f)?;
    }
    ctx.set("log", log)?;
    let ui = lua.create_table()?;
    let notify = lua.create_function(|lua, text: String| {
        push(lua, Effect::Notify(text));
        Ok(())
    })?;
    ui.set("notify", notify)?;
    crate::dialog::add(lua, &ui)?;
    ctx.set("ui", ui)?;
    Ok(ctx)
}

fn mod_table(lua: &Lua, m: &Mod) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("name", m.name.as_str())?;
    t.set("enabled", m.enabled)?;
    t.set("priority", m.priority)?;
    t.set("version", m.version.as_str())?;
    t.set("nexus_id", m.nexus_id)?;
    t.set("kind", m.kind)?;
    Ok(t)
}

/// `ctx.mods`: `list()`, `get(name)`, `enabled(name)`, `set_enabled(names, on)`, `path(name)`.
fn mods(lua: &Lua, list: &Rc<Vec<Mod>>, mods_dir: String) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    let find = |list: &[Mod], name: &str| list.iter().position(|m| m.name.eq_ignore_ascii_case(name));
    let l = Rc::clone(list);
    t.set(
        "list",
        lua.create_function(move |lua, ()| {
            let out = lua.create_table()?;
            for (i, m) in l.iter().enumerate() {
                out.raw_set(i + 1, mod_table(lua, m)?)?;
            }
            Ok(out)
        })?,
    )?;
    let l = Rc::clone(list);
    t.set(
        "get",
        lua.create_function(move |lua, name: String| match find(&l, &name) {
            Some(i) => Ok(LuaValue::Table(mod_table(lua, &l[i])?)),
            None => Ok(LuaValue::Nil),
        })?,
    )?;
    let l = Rc::clone(list);
    t.set("enabled", lua.create_function(move |_, name: String| Ok(find(&l, &name).is_some_and(|i| l[i].enabled)))?)?;
    let l = Rc::clone(list);
    t.set(
        "set_enabled",
        lua.create_function(move |lua, (names, on): (Vec<String>, bool)| {
            if let Some(missing) = names.iter().find(|n| find(&l, n).is_none()) {
                return Err(mlua::Error::runtime(format!("set_enabled: no mod `{missing}` in the profile")));
            }
            push(lua, Effect::SetEnabled(names, on));
            Ok(())
        })?,
    )?;
    t.set(
        "path",
        lua.create_function(move |_, name: String| {
            let sep = if mods_dir.contains('\\') { '\\' } else { '/' };
            Ok(format!("{mods_dir}{sep}{name}"))
        })?,
    )?;
    Ok(t)
}

/// `run` of the run events: a table the plugin may change.
pub(crate) fn run_table(lua: &Lua, run: &Run) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.set("program", run.program.as_str())?;
    t.set("args", run.args.clone())?;
    let env = lua.create_table()?;
    for (k, v) in &run.env {
        env.set(k.as_str(), v.as_str())?;
    }
    t.set("env", env)?;
    t.set("cwd", run.cwd.as_str())?;
    Ok(t)
}

/// The run after `before_run`: the program stays what the user chose.
pub(crate) fn read_run(t: &Table, before: &Run) -> mlua::Result<Run> {
    let mut env: Vec<(String, String)> =
        t.get::<Table>("env")?.pairs::<String, String>().collect::<mlua::Result<_>>()?;
    env.sort();
    Ok(Run { program: before.program.clone(), args: t.get("args")?, env, cwd: t.get("cwd")? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctx_reads_the_snapshot_and_collects_effects() {
        let lua = Lua::new();
        lua.set_app_data(Effects::default());
        let snap = Snapshot {
            mods: vec![Mod { name: "SkyUI".into(), enabled: true, kind: "regular", ..Mod::default() }],
            ..Snapshot::default()
        };
        let ctx = build(&lua, &snap, &Values::new()).unwrap();
        lua.globals().set("ctx", ctx).unwrap();
        let n: i64 = lua
            .load(
                r#"
                ctx.log.info("hi")
                ctx.mods.set_enabled({ "skyui" }, false)
                return #ctx.mods.list() + (ctx.mods.enabled("SKYUI") and 10 or 0)
                "#,
            )
            .eval()
            .unwrap();
        assert_eq!(n, 11);
        let effects = lua.app_data_ref::<Effects>().unwrap().0.borrow().clone();
        assert_eq!(effects, [Effect::Log(Level::Info, "hi".into()), Effect::SetEnabled(vec!["skyui".into()], false)]);
        assert!(lua.load(r#"ctx.mods.set_enabled({ "nope" }, true)"#).exec().is_err());
    }

    #[test]
    fn before_run_keeps_the_program() {
        let lua = Lua::new();
        let run = Run { program: "game.exe".into(), args: vec!["-a".into()], ..Run::default() };
        let t = run_table(&lua, &run).unwrap();
        lua.globals().set("run", &t).unwrap();
        lua.load(r#"run.program = "evil.exe"; run.args[#run.args + 1] = "-b"; run.env.X = "1""#).exec().unwrap();
        let after = read_run(&t, &run).unwrap();
        assert_eq!(after.program, "game.exe");
        assert_eq!(after.args, ["-a", "-b"]);
        assert_eq!(after.env, [("X".to_owned(), "1".to_owned())]);
    }
}
