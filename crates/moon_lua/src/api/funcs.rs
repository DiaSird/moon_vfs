//! The functions of the plugin API, with their doc. Every binding has an entry here (a test
//! checks), and every example is valid Lua (another test parses them).

use super::{Func, Prop};

const fn p(name: &'static str, ty: &'static str, doc: &'static str) -> Prop {
    Prop { name, ty, doc }
}

const MODS: Func = Func { class: "moon.Mods", binding: "ctx.mods", ..Func::EMPTY };
const LOG: Func = Func { class: "moon.Log", binding: "ctx.log", params: &[p("text", "string", "")], ..Func::EMPTY };
const UI: Func = Func { class: "moon.Ui", binding: "ctx.ui", ..Func::EMPTY };
const TREE: Func = Func { class: "moon.Tree", binding: "tree", method: true, ..Func::EMPTY };
const ENTRY: Func = Func { class: "moon.Entry", binding: "entry", method: true, ..Func::EMPTY };
const PATH_ERROR: &str = "When a path leaves the mod (`..`, a drive, an absolute path).";

pub(super) const ALL: &[Func] = &[
    Func {
        name: "list",
        summary: "Every mod of the open profile, lowest priority first.",
        note: "A snapshot taken for this call: changes made by `set_enabled` show in the next call.",
        example: "for _, mod in ipairs(ctx.mods.list()) do\n  if mod.enabled then ctx.log.info(mod.name) end\nend",
        returns: &[("moon.Mod[]", "")],
        ..MODS
    },
    Func {
        name: "get",
        summary: "The mod of that name (letter case ignored), or `nil`.",
        example: "local skyui = ctx.mods.get(\"SkyUI\")\nif skyui then ctx.log.info(skyui.version) end",
        params: &[p("name", "string", "Mod folder name.")],
        returns: &[("moon.Mod?", "")],
        ..MODS
    },
    Func {
        name: "enabled",
        summary: "Whether the mod of that name is checked; `false` when there is none.",
        example: "if not ctx.mods.enabled(\"SKSE\") then ctx.ui.notify(\"SKSE is off\") end",
        params: &[p("name", "string", "Mod folder name.")],
        returns: &[("boolean", "")],
        ..MODS
    },
    Func {
        name: "set_enabled",
        summary: "Check or uncheck mods; saved like a click in the mod list.",
        errors: "When a name is not a mod of the open profile (nothing changes then).",
        note: "Applied when the call ends.",
        example: "ctx.mods.set_enabled({ \"SkyUI\", \"SKSE\" }, true)",
        params: &[p("names", "string[]", "Mod folder names."), p("enabled", "boolean", "")],
        ..MODS
    },
    Func {
        name: "path",
        summary: "The folder of the mod of that name (it may not exist).",
        example: "local dir = ctx.mods.path(\"SkyUI\")",
        params: &[p("name", "string", "Mod folder name.")],
        returns: &[("string", "")],
        ..MODS
    },
    Func { name: "info", summary: "A line for the log window.", example: "ctx.log.info(\"done\")", ..LOG },
    Func { name: "warn", summary: "A warning for the log window.", example: "ctx.log.warn(\"odd\")", ..LOG },
    Func { name: "error", summary: "An error for the log window.", example: "ctx.log.error(\"failed\")", ..LOG },
    Func {
        name: "notify",
        summary: "A short message in the status bar.",
        note: "Shown when the call ends.",
        example: "ctx.ui.notify(\"3 mods renamed\")",
        params: &[p("text", "string", "")],
        ..UI
    },
    Func {
        name: "ask",
        summary: "A form; waits for the user. Returns every field's value by id, or `nil` when cancelled.",
        note: "The plugin's other calls wait meanwhile (a `before_run` that asks holds the launch).",
        example: "local answer = ctx.ui.ask {\n  title = \"Rename\",\n  fields = { { id = \"prefix\", label = \"Prefix\", default = \"zz_\" } },\n}\nif answer then ctx.log.info(answer.prefix) end",
        params: &[p("form", "{ title: string?, fields: moon.Field[] }", "")],
        returns: &[("table<string, string|boolean|number>?", "")],
        ..UI
    },
    Func {
        name: "confirm",
        summary: "OK or Cancel; waits for the user. `true` for OK.",
        example: "if ctx.ui.confirm { title = \"Rename\", text = \"Rename 3 mods?\" } then end",
        params: &[p("question", "string|{ title: string?, text: string }", "")],
        returns: &[("boolean", "")],
        ..UI
    },
    Func {
        name: "choose",
        summary: "One of the choices; waits for the user. The index (from 1) and the text, or `nil`.",
        errors: "When there are no choices.",
        example: "local i, name = ctx.ui.choose { text = \"Which?\", choices = { \"a\", \"b\" } }",
        params: &[p("question", "{ title: string?, text: string?, choices: string[] }", "")],
        returns: &[("integer?", ""), ("string?", "")],
        ..UI
    },
    Func {
        name: "files",
        summary: "Every file, sorted.",
        example: "for _, file in ipairs(tree:files()) do print(file:path()) end",
        returns: &[("moon.Entry[]", "")],
        ..TREE
    },
    Func {
        name: "entries",
        summary: "Every folder, then every file.",
        example: "for _, e in ipairs(tree:entries()) do if e:is_dir() then print(e:path()) end end",
        returns: &[("moon.Entry[]", "")],
        ..TREE
    },
    Func {
        name: "find",
        summary: "The file at that path, else the folder, else `nil`.",
        errors: PATH_ERROR,
        example: "local natives = tree:find(\"natives\")",
        params: &[p("path", "string", "")],
        returns: &[("moon.Entry?", "")],
        ..TREE
    },
    Func {
        name: "glob",
        summary: "The files whose path matches: `*` and `?` inside a folder, `**` across folders \
                  (`**/` also matches no folder).",
        example: "for _, pak in ipairs(tree:glob(\"**/*.pak\")) do pak:move_to(\"paks/\" .. pak:name()) end",
        params: &[p("pattern", "string", "")],
        returns: &[("moon.Entry[]", "")],
        ..TREE
    },
    Func {
        name: "merge",
        summary: "Move a folder's content up into its parent (drop a wrapper folder).",
        errors: PATH_ERROR,
        example: "tree:merge(\"MyMod v1.2\")",
        params: &[p("dir", "string", "")],
        ..TREE
    },
    Func {
        name: "move",
        summary: "Move a file, or a folder and all in it.",
        errors: "When nothing is at `from`, or a path leaves the mod (`..`, a drive, an absolute path).",
        example: "tree:move(\"readme.txt\", \"docs/readme.txt\")",
        params: &[p("from", "string", ""), p("to", "string", "")],
        ..TREE
    },
    Func {
        name: "remove",
        summary: "Leave a file, or a folder and all in it, out of the install. Nothing there: nothing happens.",
        errors: PATH_ERROR,
        example: "tree:remove(\"screenshots\")",
        params: &[p("path", "string", "")],
        ..TREE
    },
    Func {
        name: "name",
        summary: "The last part of the path.",
        example: "local n = entry:name()",
        returns: &[("string", "")],
        ..ENTRY
    },
    Func {
        name: "path",
        summary: "The whole path, with `/`.",
        example: "local p = entry:path()",
        returns: &[("string", "")],
        ..ENTRY
    },
    Func {
        name: "is_dir",
        summary: "Whether it is a folder.",
        example: "local d = entry:is_dir()",
        returns: &[("boolean", "")],
        ..ENTRY
    },
    Func {
        name: "parent",
        summary: "The folder it is in; `nil` at the top.",
        example: "local up = entry:parent()",
        returns: &[("moon.Entry?", "")],
        ..ENTRY
    },
    Func {
        name: "children",
        summary: "The folders, then the files, right inside this folder.",
        example: "for _, c in ipairs(entry:children()) do print(c:name()) end",
        returns: &[("moon.Entry[]", "")],
        ..ENTRY
    },
    Func {
        name: "move_to",
        summary: "Move it (a folder: with all in it) to a new path.",
        errors: PATH_ERROR,
        example: "entry:move_to(\"pak_mods/\" .. entry:name())",
        params: &[p("path", "string", "")],
        ..ENTRY
    },
    Func {
        name: "rename",
        summary: "Rename it in its folder.",
        errors: "When the name has a `/` (use `move_to`).",
        example: "entry:rename(\"natives\")",
        params: &[p("name", "string", "")],
        ..ENTRY
    },
    Func {
        name: "remove",
        summary: "Leave it (a folder: with all in it) out of the install.",
        example: "entry:remove()",
        ..ENTRY
    },
];
