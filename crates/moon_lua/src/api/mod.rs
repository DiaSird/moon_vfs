//! The plugin API described once: classes, fields and functions with rustdoc-style doc
//! (summary, `# Errors`, `# Note`, `# Example`). From it come the LuaLS (sumneko) definition
//! file plugin authors get completion and hover from, and tests that keep the description and
//! the bindings in step.

mod classes;
mod funcs;

use std::{fmt::Write as _, path::Path};

/// A field of a class: `---@field name type doc`.
#[derive(Debug, Clone, Copy)]
pub struct Prop {
    pub name: &'static str,
    pub ty: &'static str,
    pub doc: &'static str,
}

/// A class (`---@class`); one with functions also gets a Lua table to hang them on.
#[derive(Debug, Clone, Copy)]
pub struct Class {
    /// `moon.Mods`: the table is named after the last part.
    pub name: &'static str,
    pub summary: &'static str,
    pub fields: &'static [Prop],
}

/// A function of a class. `binding`: where it lives at run time, for the binding test
/// (`ctx.mods`, `tree`, `entry`).
#[derive(Debug, Clone, Copy)]
pub struct Func {
    pub class: &'static str,
    pub binding: &'static str,
    pub name: &'static str,
    /// Called with `:` (a userdata method).
    pub method: bool,
    pub summary: &'static str,
    pub errors: &'static str,
    pub note: &'static str,
    /// Lua code, without the fence.
    pub example: &'static str,
    pub params: &'static [Prop],
    /// `(type, doc)` of each return value.
    pub returns: &'static [(&'static str, &'static str)],
}

impl Func {
    const EMPTY: Self = Self {
        class: "",
        binding: "",
        name: "",
        method: false,
        summary: "",
        errors: "",
        note: "",
        example: "",
        params: &[],
        returns: &[],
    };
}

/// Every class, in the order the file lists them.
pub fn classes() -> &'static [Class] {
    classes::ALL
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
    let mut out = format!("---@meta\n{}\n", stamp());
    for class in classes() {
        out.push('\n');
        doc(&mut out, class.summary);
        let _ = writeln!(out, "---@class {}", class.name);
        for f in class.fields {
            let _ = writeln!(out, "{}", format!("---@field {} {} {}", f.name, f.ty, f.doc).trim_end());
        }
        let own: Vec<&Func> = funcs().iter().filter(|f| f.class == class.name).collect();
        if own.is_empty() {
            continue;
        }
        let table = class.name.rsplit('.').next().unwrap_or(class.name);
        let _ = writeln!(out, "local {table} = {{}}");
        for f in own {
            out.push('\n');
            doc(&mut out, f.summary);
            section(&mut out, "Errors", f.errors, false);
            section(&mut out, "Note", f.note, false);
            section(&mut out, "Example", f.example, true);
            for p in f.params {
                let _ = writeln!(out, "{}", format!("---@param {} {} {}", p.name, p.ty, p.doc).trim_end());
            }
            for (ty, d) in f.returns {
                let _ = writeln!(out, "{}", format!("---@return {ty} {d}").trim_end());
            }
            let names: Vec<&str> = f.params.iter().map(|p| p.name.trim_end_matches('?')).collect();
            let sep = if f.method { ':' } else { '.' };
            let _ = writeln!(out, "function {table}{sep}{}({}) end", f.name, names.join(", "));
        }
    }
    out
}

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
    let luarc = dir.join(".luarc.json");
    if !luarc.exists() {
        std::fs::write(luarc, LUARC)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
