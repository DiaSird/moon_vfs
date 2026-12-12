//! The plugin API described once. The functions are what the bindings register (see
//! [`bind`]): their names and Lua types come from the Rust code. The prose (summary, `# Errors`,
//! `# Note`, `# Example`) and the argument names are written in `funcs.rs`, the classes in
//! `classes.rs` and `game_classes.rs`. From both comes the LuaLS (sumneko) definition file.

pub(crate) mod bind;
mod classes;
mod funcs;
mod game_classes;

use std::{fmt::Write as _, path::Path};

/// A field of a class, an argument or a return value. For a function, `ty` is empty (the
/// type comes from the binding) except where the binding takes or gives a bare table or any
/// value: there it says what shape.
#[derive(Debug, Clone, Copy)]
pub struct Prop {
    pub name: &'static str,
    pub ty: &'static str,
    pub doc: &'static str,
}

/// A class (`---@class`); one with functions also gets a Lua table to hang them on.
#[derive(Debug, Clone, Copy)]
pub struct Class {
    /// Its type parameter (`S`, the plugin's settings class), or empty.
    pub generic: &'static str,
    /// Written out as a table type where a field names it, not as a class of its own:
    /// LuaLS (3.19) does not carry a type parameter into a generic class nested in another,
    /// so `moon.Plugin<S>` spells out `on`, `tool` and `installer` for `ctx` to get `S`.
    pub inline: bool,
    /// The class it extends (`---@class a: b`), or empty.
    pub extends: &'static str,
    /// `moon.Mods`: the table is named after the last part.
    pub name: &'static str,
    pub summary: &'static str,
    pub fields: &'static [Prop],
}

/// The prose of a function the bindings register as `class`.`name`.
#[derive(Debug, Clone, Copy)]
pub struct Func {
    pub class: &'static str,
    pub name: &'static str,
    pub summary: &'static str,
    pub errors: &'static str,
    pub note: &'static str,
    /// Lua code, without the fence.
    pub example: &'static str,
    /// One per argument, in order.
    pub params: &'static [Prop],
    /// One per return value, in order (the names are not used); may be left empty.
    pub returns: &'static [Prop],
}

impl Func {
    const EMPTY: Self =
        Self { class: "", name: "", summary: "", errors: "", note: "", example: "", params: &[], returns: &[] };
}

/// Every class, in the order the file lists them.
pub fn classes() -> &'static [Class] {
    static ALL: std::sync::LazyLock<Vec<Class>> =
        std::sync::LazyLock::new(|| [classes::ALL, game_classes::ALL].concat());
    &ALL
}

/// Every function.
pub fn funcs() -> &'static [Func] {
    funcs::ALL
}

/// The first line after `---@meta`: which moon_vfs wrote the file.
fn stamp() -> String {
    format!("-- moon_vfs {}: written by moon_vfs, changes are overwritten.", env!("CARGO_PKG_VERSION"))
}

/// Doc lines: `---` before each line (an empty line stays `---`).
fn doc(out: &mut String, text: &str) {
    for line in text.trim().lines() {
        let _ = writeln!(out, "---{line}");
    }
}

fn section(out: &mut String, title: &str, body: &str, code: bool) {
    if body.is_empty() {
        return;
    }
    out.push_str("---\n");
    let _ = writeln!(out, "---# {title}");
    if code {
        out.push_str("---```lua\n");
        doc(out, body);
        out.push_str("---```\n");
    } else {
        doc(out, body);
    }
}

/// The LuaLS definition file (`types/moon.lua`).
pub fn luals() -> String {
    let records = bind::record();
    let mut out = format!("---@meta\n{}\n\n{REQUIRE}", stamp());
    for class in classes().iter().filter(|c| !c.inline) {
        out.push('\n');
        doc(&mut out, class.summary);
        // The fields written out inline keep their doc here, in the class's hover.
        for f in class.fields {
            if let Some(inner) = inline_class(f.ty) {
                out.push_str("---\n");
                let _ = writeln!(out, "---# `{}`", f.name);
                doc(&mut out, inner.summary);
                for g in inner.fields {
                    let _ = writeln!(out, "{}", format!("---- `{}`: {}", g.name, g.doc).trim_end());
                }
            }
        }
        let generic = if class.generic.is_empty() { String::new() } else { format!("<{}>", class.generic) };
        let extends = if class.extends.is_empty() { String::new() } else { format!(": {}", class.extends) };
        let _ = writeln!(out, "---@class {}{generic}{extends}", class.name);
        for f in class.fields {
            let ty = inline_class(f.ty).map_or_else(|| f.ty.to_owned(), |inner| inline_type(inner, f.ty));
            let _ = writeln!(out, "{}", format!("---@field {} {ty} {}", f.name, f.doc).trim_end());
        }
        let own: Vec<(&Func, &bind::Record)> = funcs()
            .iter()
            .filter(|f| f.class == class.name)
            .filter_map(|f| Some((f, records.iter().find(|r| r.class == f.class && r.name == f.name)?)))
            .collect();
        if own.is_empty() {
            continue;
        }
        let table = class.name.rsplit('.').next().unwrap_or(class.name);
        let _ = writeln!(out, "local {table} = {{}}");
        for (f, r) in own {
            out.push('\n');
            doc(&mut out, f.summary);
            section(&mut out, "Errors", f.errors, false);
            section(&mut out, "Note", f.note, false);
            section(&mut out, "Example", f.example, true);
            for (i, ty) in r.params.iter().enumerate() {
                let p = f.params.get(i).copied().unwrap_or(Prop { name: "arg", ty: "", doc: "" });
                let ty = if p.ty.is_empty() { ty.as_str() } else { p.ty };
                let _ = writeln!(out, "{}", format!("---@param {} {ty} {}", p.name, p.doc).trim_end());
            }
            for (i, ty) in r.returns.iter().enumerate() {
                let p = f.returns.get(i).copied().unwrap_or(Prop { name: "", ty: "", doc: "" });
                let ty = if p.ty.is_empty() { ty.as_str() } else { p.ty };
                let _ = writeln!(out, "{}", format!("---@return {ty} {}", p.doc).trim_end());
            }
            let names: Vec<&str> = f.params.iter().map(|p| p.name).collect();
            let sep = if r.method { ':' } else { '.' };
            let _ = writeln!(out, "function {table}{sep}{}({}) end", f.name, names.join(", "));
        }
    }
    out.push_str(&crate::paths::luals());
    out
}

/// The inline class a field type names (`moon.Events?`), if any.
fn inline_class(ty: &str) -> Option<&'static Class> {
    classes().iter().find(|c| c.inline && ty.trim_end_matches('?') == c.name)
}

/// `{ a: A, b: B }` for an inline class, optional when the field type is.
fn inline_type(class: &Class, ty: &str) -> String {
    let fields: Vec<String> = class.fields.iter().map(|f| format!("{}: {}", f.name, f.ty)).collect();
    let optional = if ty.ends_with('?') { "?" } else { "" };
    format!("{{ {} }}{optional}", fields.join(", "))
}

/// The sandbox's `require` (Lua's own is not there: `package` is disabled in `.luarc.json`).
const REQUIRE: &str = "\
---Load a module of the plugin's folder: `name.lua`, `lib/name.lua` or `name/init.lua` (dots are
---folders), run once and kept. `require(\"init\")` is the plugin's table; `require(\"moon.test\")`
---the test module, in tests.
---
---# Errors
---When no such file is in the plugin's folder, or the name leaves it.
---@param name string
---@return any
function require(name) end
";

/// `types/moon/test.lua`: what LuaLS finds for `require("moon.test")`.
pub const TEST_MODULE: &str = "---@meta\n---@type moon.Test\nlocal t\nreturn t\n";

/// `.luarc.json` of the plugins folder: Lua 5.4, the definitions, and none of the libraries
/// the sandbox leaves out (so completion does not offer `io.open`).
pub const LUARC: &str = r#"{
  "$schema": "https://raw.githubusercontent.com/LuaLS/vscode-lua/master/setting/schema.json",
  "runtime.version": "Lua 5.4",
  "runtime.builtin": { "io": "disable", "os": "disable", "debug": "disable", "package": "disable", "ffi": "disable" },
  "workspace.library": ["types"],
  "workspace.checkThirdParty": false
}
"#;

/// Write `types/moon.lua` into the plugins folder `dir` when it differs, and `.luarc.json`
/// when it is missing (the user may have changed it). `dir` must exist.
///
/// # Errors
/// A file system error.
pub fn write_types(dir: &Path) -> std::io::Result<()> {
    let types = dir.join("types");
    std::fs::create_dir_all(&types)?;
    let file = types.join("moon.lua");
    let text = luals();
    if std::fs::read_to_string(&file).ok().as_deref() != Some(text.as_str()) {
        std::fs::write(&file, text)?;
    }
    let module = types.join("moon");
    std::fs::create_dir_all(&module)?;
    if std::fs::read_to_string(module.join("test.lua")).ok().as_deref() != Some(TEST_MODULE) {
        std::fs::write(module.join("test.lua"), TEST_MODULE)?;
    }
    let luarc = dir.join(".luarc.json");
    if !luarc.exists() {
        std::fs::write(luarc, LUARC)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
