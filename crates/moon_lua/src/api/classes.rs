//! The classes of the plugin API: the plugin table `init.lua` returns, `ctx`, and the values
//! calls hand over.

use super::{Class, Prop};

const fn p(name: &'static str, ty: &'static str, doc: &'static str) -> Prop {
    Prop { name, ty, doc }
}

pub(super) const ALL: &[Class] = &[
    Class {
        name: "moon.Plugin",
        summary: "What `init.lua` returns: the plugin's description and its functions.\n\n\
                  Annotate the table (`---@type moon.Plugin` above `return`) for completion inside it.\n\n\
                  # Example\n```lua\nreturn {\n  id = \"my_tool\",\n  \
                  name = \"My tool\",\n  license = \"MIT OR Apache-2.0\",\n  \
                  tool = { title = \"Hello\", run = function(ctx) ctx.ui.notify(\"hi\") end },\n}\n```",
        fields: &[
            p("id", "string?", "Unique; settings are stored under it. Default: the folder name."),
            p("name", "string?", "Shown in Settings › Plugins. Default: the id."),
            p("version", "string?", ""),
            p("author", "string?", ""),
            p("description", "string?", ""),
            p("license", "string?", "An SPDX expression, as in Cargo.toml: `MIT OR Apache-2.0` is suggested."),
            p("games", "string[]?", "Game ids it is for (`skyrimse`, `mhrise`); absent or empty: every game."),
            p("settings", "moon.Field[]?", "Settings the user edits in Settings › Plugins; read as `ctx.settings`."),
            p("installer", "moon.Installer?", "Installs archives the built-in installer gets wrong."),
            p("tool", "moon.Tool?", "An entry in the Tools menu."),
            p("on", "moon.Events?", "Functions called on events."),
        ],
    },
    Class {
        name: "moon.Field",
        summary: "A setting, or a field of `ctx.ui.ask`.",
        fields: &[
            p("id", "string", "The key in `ctx.settings` or in the answer."),
            p("kind", "(\"text\"|\"bool\"|\"number\"|\"choice\")?", "Default: `text`."),
            p("label", "string?", "Default: the id."),
            p("default", "(string|boolean|number)?", "Default: empty, false, 0 (or `min`), the first choice."),
            p("min", "number?", "`number` only."),
            p("max", "number?", "`number` only."),
            p("choices", "string[]?", "`choice` only."),
        ],
    },
    Class {
        name: "moon.Installer",
        summary: "An installer: asked before the built-in ones, highest priority first.\n\n\
                  # Note\nWith a FOMOD installer in the archive only priorities above 100 are asked.\n\
                  An installer that raises an error is skipped.",
        fields: &[
            p("priority", "integer?", "Higher is asked first. Default: 50; the built-in FOMOD installer is 100."),
            p(
                "supported",
                "(fun(tree: moon.Tree, ctx: moon.Ctx): boolean)?",
                "Whether it takes the archive. Absent: every archive.",
            ),
            p(
                "install",
                "fun(tree: moon.Tree, ctx: moon.Ctx): moon.Tree?",
                "Rearrange the tree and return it; `nil` cancels the install.",
            ),
        ],
    },
    Class {
        name: "moon.Tool",
        summary: "An entry in the Tools menu.",
        fields: &[
            p("title", "string?", "The menu entry. Default: the plugin id."),
            p("run", "fun(ctx: moon.Ctx)", "Called when the entry is clicked."),
        ],
    },
    Class {
        name: "moon.Events",
        summary: "Functions called on events, for the plugins of the open game.",
        fields: &[
            p("instance_opened", "(fun(ctx: moon.Ctx))?", "An instance was opened."),
            p("profile_changed", "(fun(ctx: moon.Ctx, old: string, new: string))?", "Another profile was opened."),
            p("installed", "(fun(ctx: moon.Ctx, name: string))?", "A mod was installed."),
            p(
                "mod_toggled",
                "(fun(ctx: moon.Ctx, names: string[], enabled: boolean))?",
                "Mods were checked or unchecked.",
            ),
            p(
                "before_run",
                "(fun(ctx: moon.Ctx, run: moon.Run): boolean?)?",
                "A program is about to start: change `run`; return `false` to cancel.",
            ),
            p("after_run", "(fun(ctx: moon.Ctx, run: moon.Run, exit_code: integer?))?", "A program ended."),
        ],
    },
    Class {
        name: "moon.Ctx",
        summary: "What a call sees of moon_vfs, and what it may ask for. Valid for that call only.",
        fields: &[
            p("game", "moon.Game", ""),
            p("instance", "moon.Instance", ""),
            p("profile", "moon.Profile", ""),
            p("mods", "moon.Mods", "The mods of the open profile."),
            p(
                "settings",
                "table<string, any>",
                "The plugin's settings, by id (each of the type its field kind gives).",
            ),
            p("log", "moon.Log", "Lines for the log window."),
            p("ui", "moon.Ui", "Messages and dialogs."),
        ],
    },
    Class {
        name: "moon.Game",
        summary: "The game of the open instance.",
        fields: &[
            p("id", "string", "`skyrimse`, `mhrise`, …"),
            p("name", "string", ""),
            p("dir", "string", "The game folder."),
            p("data_dir", "string", "Where mods go (`Data` of Bethesda games; else the game folder)."),
            p("documents_dir", "string", "Its folder in Documents (INIs); may be empty."),
            p("saves_dir", "string", "May be empty."),
        ],
    },
    Class {
        name: "moon.Instance",
        summary: "The open instance.",
        fields: &[
            p("name", "string", ""),
            p("dir", "string", ""),
            p("mods_dir", "string", ""),
            p("downloads_dir", "string", ""),
            p("overwrite_dir", "string", ""),
        ],
    },
    Class {
        name: "moon.Profile",
        summary: "The open profile.",
        fields: &[
            p("name", "string", ""),
            p("dir", "string", ""),
            p("local_inis", "boolean", "The profile has its own INI files."),
            p("local_saves", "boolean", "The profile has its own saves."),
        ],
    },
    Class {
        name: "moon.Mod",
        summary: "A mod of the open profile.",
        fields: &[
            p("name", "string", "Folder name of the mod."),
            p("enabled", "boolean", "Checked in the open profile."),
            p("priority", "integer", "0 is the lowest; higher wins a file conflict."),
            p("version", "string", ""),
            p("nexus_id", "integer?", ""),
            p("kind", "\"regular\"|\"separator\"|\"foreign\"", ""),
        ],
    },
    Class { name: "moon.Mods", summary: "The mods of the open profile.", fields: &[] },
    Class { name: "moon.Log", summary: "Lines for the log window, prefixed with the plugin id.", fields: &[] },
    Class { name: "moon.Ui", summary: "Messages and dialogs.", fields: &[] },
    Class {
        name: "moon.Run",
        summary: "A program about to start, or that ended.",
        fields: &[
            p("program", "string", "Read only: what the user chose to run."),
            p("args", "string[]", ""),
            p("env", "table<string, string>", "Variables added to the environment."),
            p("cwd", "string", "Empty: the program's folder."),
        ],
    },
    Class {
        name: "moon.Tree",
        summary: "An archive's files as paths (`/` between folders; letter case ignored). Moving them \
                  changes where they are installed; nothing on disk changes while the plugin runs.",
        fields: &[],
    },
    Class { name: "moon.Entry", summary: "A file or a folder of a [moon.Tree].", fields: &[] },
];
