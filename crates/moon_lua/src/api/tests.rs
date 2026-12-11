use mlua::{Lua, Table, Value};

use super::*;
use crate::{ctx, manifest::Values, snapshot::Snapshot, tree::Tree};

/// `ctx.x.y` of every function in the `ctx` a call gets.
fn ctx_functions(prefix: &str, t: &Table, out: &mut Vec<String>) {
    for pair in t.pairs::<String, Value>() {
        let (key, value) = pair.unwrap();
        match value {
            Value::Function(_) => out.push(format!("{prefix}.{key}")),
            Value::Table(inner) => ctx_functions(&format!("{prefix}.{key}"), &inner, out),
            _ => {}
        }
    }
}

#[test]
fn every_ctx_binding_is_described_and_the_other_way() {
    let lua = Lua::new();
    let ctx = ctx::build(&lua, &Snapshot::default(), &Values::new()).unwrap();
    let mut bound = Vec::new();
    ctx_functions("ctx", &ctx, &mut bound);
    bound.sort();
    let mut described: Vec<String> =
        funcs().iter().filter(|f| f.binding.starts_with("ctx")).map(|f| format!("{}.{}", f.binding, f.name)).collect();
    described.sort();
    assert_eq!(bound, described);
}

#[test]
fn described_tree_methods_exist() {
    let lua = Lua::new();
    let tree = Tree::new(&["a/b.txt".to_owned()]);
    lua.globals().set("tree", crate::tree::userdata(&lua, &tree).unwrap()).unwrap();
    lua.load("entry = tree:find('a')").exec().unwrap();
    for f in funcs().iter().filter(|f| !f.binding.starts_with("ctx")) {
        let kind: String = lua.load(format!("return type({}.{})", f.binding, f.name)).eval().unwrap();
        assert_eq!(kind, "function", "{}:{}", f.binding, f.name);
    }
}

#[test]
fn every_function_has_an_example_that_parses() {
    let lua = Lua::new();
    for f in funcs() {
        assert!(!f.example.is_empty() && !f.summary.is_empty(), "{}.{}", f.class, f.name);
        let chunk = lua.load(f.example).set_name(format!("{}.{}", f.class, f.name));
        assert!(chunk.into_function().is_ok(), "{}.{}: the example does not parse", f.class, f.name);
        assert!(classes().iter().any(|c| c.name == f.class), "{}: no such class", f.class);
    }
}

/// The definitions in `examples/plugins/types` follow the table; `cargo xtask lua-types`
/// writes them again. The version line is left out: a release bumps it.
#[test]
fn the_example_definitions_are_current() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugins/types/moon.lua");
    let on_disk = std::fs::read_to_string(file).unwrap_or_default();
    let skip_stamp = |s: &str| s.lines().filter(|l| !l.starts_with("-- moon_vfs ")).collect::<Vec<_>>().join("\n");
    assert!(skip_stamp(&on_disk) == skip_stamp(&luals()), "stale: run `cargo xtask lua-types`");
}
