# Lua plugins (design)

Status: design only, nothing implemented yet. This page is the plan to build from; change it
as decisions change.

## Why

MO2's plugins are what make it useful for games its authors never touched: a user drops a
Python file into `plugins/` and MO2 gains an installer for a new archive layout, a tool, a
check, or a whole game. A plugin system only has value if it works at run time, without
rebuilding moon_vfs. The compiled-in `plugin_api` traits of `moon_gui` (grid columns, side panels,
built-in tools) stay as they are: they are the internal seams. Lua plugins are the
external ones.

Lua (through `mlua`, Lua 5.4) because:
- it is small, embeds without a runtime to install (MO2 ships a whole Python);
- it is fast enough for what plugins do: walking a file tree, comparing versions;
- it can be sandboxed: a plugin sees only the functions we hand it.

## What MO2 plugins do

Counted from the plugins of a real MO2 install (`plugins/` of MO2 2.5, with basic_games and
the common third-party ones):

- `IPluginInstallerSimple`: installers for layouts MO2 does not understand (MH Wilds,
  Unreal pak mods, Witcher 3, installer wizards). The most common kind after games.
- `IPluginTool`: an entry in the Tools menu that opens a dialog.
- `IPluginGame`: a game definition, with code where the data is not enough (basic_games
  turns most of these into data, which moon_vfs already reads).
- `IPluginDiagnose`: a problem shown with the warning icon, with an optional fix.
- `IPluginFileMapper`: extra mappings into the VFS (SKSE log redirection).
- `IPluginPreview`: a preview of a file type in the data tab.
- Plain `IPlugin` with callbacks: `onAboutToRun`, `onFinishedRun`,
  `onUserInterfaceInitialized`, mod and profile changes.

The APIs they use most: `IFileTree` (by far), plugin settings, the managed game's
directories, the mod list, the plugin list, the profile, `findFiles` and
`getFileOrigins`.

## Layout on disk

```
<home>/plugins/
  wilds_installer/
    init.lua        -- returns the plugin table
    README.md       -- optional
  my_tool/
    init.lua
    lib/helpers.lua -- `require "helpers"` resolves inside the plugin folder only
```

One folder per plugin. `init.lua` is run once at load and returns a table that describes
the plugin and holds its functions:

```lua
return {
  id = "wilds_installer",          -- unique; settings are stored under it
  name = "MH Wilds installer",
  version = "1.0.0",
  author = "someone",
  description = "Puts REFramework scripts and pak mods where the game reads them.",
  license = "MIT OR Apache-2.0",   -- SPDX, as in Cargo.toml; MIT OR Apache-2.0 is suggested
  games = { "monsterhunterwilds" }, -- empty or absent: every game

  settings = { ... },               -- see Settings
  installer = { ... },              -- any of the kinds below
  tool = { ... },
  on = { ... },
}
```

A plugin that fails to load (syntax error, wrong table) is listed in Settings › Plugins
with its error and stays off; the rest of moon_vfs is not affected.

Working examples are in `examples/plugins/` (a tool with settings, dialogs, launch
arguments, a pak installer, games added through `game_db`): copy a folder into `<home>/plugins/`, then turn it on in Settings › Plugins.

## Kinds

### Installer (phase 1)

Asked, in priority order, before the built-in installers. MO2's
`IPluginInstallerSimple`.

```lua
installer = {
  priority = 50,                   -- higher first; the built-in FOMOD installer is 100
  supported = function(tree) return tree:find("reframework") ~= nil end,
  install = function(tree, ctx)
    -- move things around, return the tree to install, or nil to cancel
    for _, pak in ipairs(tree:glob("**/*.pak")) do
      pak:move_to("pak_mods/" .. pak:name())
    end
    return tree
  end,
}
```

`tree` is the archive's files as paths (`/` between folders, letter case ignored). The
plugin moves, renames and drops paths; the files themselves do not move while it runs:
- `tree:files()`, `tree:entries()` (folders, then files), `tree:find(path)` (entry or nil),
  `tree:glob(pattern)` (files; `*`, `?`, `**`, `**/` also matches no folder)
- `tree:merge(dir)` (move a folder's content up into its parent), `tree:move(from, to)`,
  `tree:remove(path)`
- an entry: `name()`, `path()`, `is_dir()`, `parent()`, `children()`, `move_to(path)`,
  `rename(name)`, `remove()`

A path that leaves the mod (`..`, a drive, an absolute path) is an error. `supported(tree,
ctx)` is optional (absent: every archive). `install` returning `nil` cancels the install; an
installer that fails is skipped and the next one, or the built-in install, gets the archive.
With a FOMOD installer in the archive only installers of priority above 100 are asked.

What the returned tree holds becomes the list of moves applied to the extracted archive,
the same way the FOMOD installer's plan is; the placement rules are not applied after it.

### Tool (phase 1)

An entry in the Tools menu. MO2's `IPluginTool`.

```lua
tool = {
  title = "Rename pak mods",
  run = function(ctx)
    local answer = ctx.ui.ask {
      title = "Rename pak mods",
      fields = {
        { id = "prefix", kind = "text", label = "Prefix", default = "zz_" },
        { id = "dry", kind = "bool", label = "Only show what changes" },
      },
    }
    if not answer then return end
    ...
  end,
}
```

Dialogs are declarative (`ctx.ui.ask`, `ctx.ui.confirm`, `ctx.ui.choose`, `ctx.ui.notify`)
so they look like the rest of moon_vfs and need no GUI code in the plugin. A free-form UI
is phase 3.

- `ctx.ui.ask { title, fields }`: fields as in Settings; returns a table of every field's
  value by id, or `nil` when cancelled.
- `ctx.ui.confirm(text)` or `ctx.ui.confirm { title, text }`: `true` for OK, `false` when
  cancelled.
- `ctx.ui.choose { title, text, choices }`: returns the index (from 1) and the text of the
  choice, or `nil` when cancelled.
- `ctx.ui.notify(text)`: a status bar message, shown when the call ends.

The plugin waits while a dialog is open; the 5 s budget stops meanwhile. Dialogs work in
tools, installers and events alike, but the other calls to plugins wait for them too: a
`before_run` that asks holds the launch until the user answers.

### Events (phase 1)

```lua
on = {
  before_run = function(ctx, run)   -- run.program, run.args, run.env, run.cwd
    run.args[#run.args + 1] = "-skipintro"
    -- return false to cancel the launch
  end,
  after_run = function(ctx, run, exit_code) end,
  installed = function(ctx, mod) end,
  mod_toggled = function(ctx, mod, enabled) end,
  profile_changed = function(ctx, old, new) end,
  instance_opened = function(ctx) end,
}
```

`before_run` may change the arguments, the environment and the working directory; the
program itself only through the executables list, so the user always sees what runs.

### Diagnose (phase 2)

```lua
diagnose = {
  check = function(ctx)
    if not ctx.game.file_exists("dinput8.dll") and ctx.mods.enabled("REFramework") then
      return {{
        short = "REFramework is enabled but dinput8.dll is missing",
        long = "...",
        fix = function(ctx) ... end,   -- optional; adds a Fix button
      }}
    end
  end,
}
```

Shown with the existing problems indicator. Checks run after refresh, on a job thread.

### Game definition

Done (as data): `game_db` in the plugin table lists games with the fields of a TOML game
definition (`moon.GameDef` in the types, so LuaLS completes them):

```lua
game_db = {
  {
    id = "mygame",
    name = "My Game",
    steam_ids = { 123456 },
    data_dir = "MyGame/Content/Paks/~mods",
    executables = { { title = "My Game", binary = "MyGame.exe" } },
    saves_dir = moon.path.LOCALAPPDATA .. "/MyGame/Saved/SaveGames/*",
  },
},
```

Paths start with a `moon.path` constant (`GAME_PATH`, `GAME_DOCUMENTS`, `DOCUMENTS`,
`USERPROFILE`, `LOCALAPPDATA`, `APPDATA`, `STEAM`): the `%NAME%` of the TOML format, with
completion.

Read while the plugin is on, again whenever the plugins reload. A plugin's game replaces a
built-in one with the same id; the user's own `<home>/games.toml` and the games edited in
the GUI replace a plugin's. An entry that does not fit is reported and skipped. At startup
an instance whose game is unknown waits for the plugins to load before failing.

Phase 2: optional functions where data is not enough: `detect(dir)`, `save_dir(ctx)`,
`data_checker(tree)`.

### File mapper (phase 2)

```lua
mapper = {
  mappings = function(ctx)
    return {{ source = ctx.paths.overwrite .. "/SKSE", target = ctx.paths.documents .. "/SKSE", create = true }}
  end,
}
```

Added to `MountPlan.extra` at launch, the place the documents folder INIs go now.

### Preview (phase 3)

`preview = { extensions = { "lua", "txt" }, text = function(path) ... end }`: a text or
image preview in the data tab.

## The `ctx` API

Every function above gets `ctx`, valid for that call only.

- `ctx.game`: `id`, `name`, `dir`, `data_dir`, `documents_dir`, `saves_dir`,
  `file_exists(rel)`
- `ctx.instance`: `name`, `dir`, `mods_dir`, `downloads_dir`, `overwrite_dir`
- `ctx.profile`: `name`, `dir`, `local_inis`, `local_saves`
- `ctx.mods`: `list()` (name, enabled, priority, version, nexus id, kind),
  `get(name)`, `enabled(name)`, `set_enabled(names, bool)`, `path(name)`
- `ctx.plugins`: the plugin list (name, enabled, load index, master, light)
- `ctx.vfs`: `find(pattern)`, `origin(rel)` (the winning mod), `origins(rel)` (all mods
  providing it): what MO2's `findFiles` and `getFileOrigins` give
- `ctx.settings`: the plugin's own settings, read and written
- `ctx.log.info/warn/error(text)`: into the log window, prefixed with the plugin id
- `ctx.ui`: the dialogs above, `notify(text)`
- `ctx.fs`: `read`, `write`, `list`, `exists`, `copy`, `move`, `remove`, limited to the
  game, instance and home folders
- `ctx.run(program, args)`: start a program; asks the user once per plugin and program
- `ctx.version.compare(a, b)`: the comparison the update check uses

Writes to the mod list or profile go through the same edit path as the GUI (undo, save,
refresh), never to files behind its back.

### Editor support: LuaLS type definitions

The definitions are generated, not written. Every binding is registered through
`moon_lua::api::bind` (`function`, `method`), which takes the Lua types of the arguments and
return values from the Rust signature (`Vec<String>` is `string[]`, `Option<T>` is `T?`). By
hand there is only prose, in `moon_lua::api` (`funcs.rs`: summary, sections, argument names;
`classes.rs`: classes and fields); a written type is allowed only where the binding takes or
gives a bare table. Tests fail when a binding has no prose or prose no binding, when a class
does not match the table `ctx` really holds, or when an example does not parse.
`cargo xtask lua-types` writes the [LuaLS](https://luals.github.io/) (sumneko) definition
file into `examples/plugins/types`, and moon_vfs writes the same file into the plugins folder at start (when the folder exists)
and when Settings › Plugins opens it. `.luarc.json` is written only when missing. Above the `return` of `init.lua`, declare a class of the plugin's settings and type the
table with it; `ctx` in every function of the table then has `ctx.settings` of that class
(a plugin without settings writes `---@type moon.Plugin`):

```lua
---@class launch_args.Settings
---@field args string
---@field cancel boolean

---@type moon.Plugin<launch_args.Settings>
return { ... }
```

LuaLS (3.19) does not carry a type parameter into a generic class nested in another, so the
generated `moon.Plugin<S>` spells out `installer`, `tool` and `on` as table types; their doc
is in the hover of `moon.Plugin`. An answer of `ctx.ui.ask` is typed the same way: a class
of the plugin, with `---@type my.Answer?` above the `local` that takes it.

The layout:

```text
plugins/
  .luarc.json          Lua 5.4, `types` as library, io/os/debug/package disabled
  types/moon.lua       ---@meta definitions of ctx, the manifest and the settings
```

Doc comments follow rustdoc: a summary line, then the sections that apply, in this order:
`# Errors` (what raises and why), `# Note` (pitfalls, cost, permissions) and `# Example`.
LuaLS renders them as Markdown in hover and completion.

````lua
---@meta

---A mod of the open profile.
---@class moon.Mod
---@field name string Folder name of the mod.
---@field enabled boolean Checked in the open profile.
---@field priority integer 0 is the lowest; higher wins a file conflict.

---@class moon.Mods
local Mods = {}

---Every mod of the open profile, lowest priority first.
---
---# Note
---A snapshot taken for this call: changes made by `set_enabled` show in the next call.
---
---# Example
---```lua
---for _, mod in ipairs(ctx.mods.list()) do
---  if mod.enabled then ctx.log.info(mod.name) end
---end
---```
---@return moon.Mod[]
function Mods.list() end

---Check or uncheck mods; saved like a click in the mod list.
---
---# Errors
---When a name is not a mod of the open profile (nothing changes then).
---
---# Example
---```lua
---ctx.mods.set_enabled({ "SkyUI", "SKSE" }, true)
---```
---@param names string[] Mod folder names.
---@param enabled boolean
function Mods.set_enabled(names, enabled) end
````

Opening the plugins folder in VS Code (or any editor with LuaLS) then completes `ctx.` and
checks types. In this repository `.vscode/settings.json` points LuaLS at
`examples/plugins/types` (LuaLS reads `.luarc.json` only at the workspace root).

### Translations

A plugin may ship `locales/<lang>.json` in the format of moon_vfs's own locales (keys to
text; nested objects are joined with `.`; `{name}` placeholders). `ctx.tr(key, args)`
returns the text in the UI language (`ja-JP` also tries `ja`), else English, else the key.
Texts of the manifest (`name`, `description`, the tool's `title`), of `settings` labels and
of dialogs (titles, labels, texts, the choices of `choose`) that start with `@` are keys:
`label = "@settings.prefix"`. A form's `choice` values are not translated: they are what the
plugin gets back. A plugin without locales writes plain text. In tests, `t.ctx { lang = "ja" }`.
`examples/plugins/hello_tool` is translated. (MO2 needs Qt `.qm` files per plugin for this.)

### Unsafe APIs

Some useful things cannot be sandboxed: setting a launched game's CPU affinity or priority,
reading the registry, calling a DLL. They live in `ctx.unsafe` and need a permission named
in the manifest:

```lua
permissions = { "process" },
on = {
  -- A program Moon VFS started runs (also a game its launcher started).
  started = function(ctx, run, pid)
    if ctx.unsafe and ctx.unsafe.process then
      ctx.unsafe.process.set_affinity(pid, 0xF)      -- CPUs 0-3
      ctx.unsafe.process.set_priority(pid, "high")   -- idle .. high
    end
  end,
},
```

| permission | gives                                                                   |
| ---------- | ----------------------------------------------------------------------- |
| `process`  | `ctx.unsafe.process.{set_affinity, set_priority}` for pids of `started` |

- Without the permission the module is absent (`ctx.unsafe.process == nil`), not an error at
  call time.
- Loading a plugin that is on and asks for permissions not answered yet shows them and asks
  once (Allow / Deny); Settings › Plugins has a switch per permission afterwards. A plugin
  update that asks for more asks again, for the new ones only.
- In tests, `t.ctx { permissions = { "process" }, started = { 42 } }`; the calls are
  `{ "tune", pid, mask, nil }` and `{ "tune", pid, nil, level }`.
  `examples/plugins/game_tuning` uses it.
- Each permission is narrow (`process` covers only processes moon_vfs started, not any pid).
- Common needs become built-in instead: CPU affinity and priority per program belong in the
  program editor, with no plugin at all. `ctx.unsafe` is for the rest.

### Testing

`moon_vfs --test-plugin <dir>` (and `cargo xtask test-plugin <dir>` while developing moon_vfs)
runs a plugin's `tests/*.lua` without the GUI and without a game, prints `ok` / `FAILED`
lines and exits non-zero on a failure, for a plugin's CI:

```lua
-- tests/installer_test.lua
local t = require("moon.test")
local plugin = require("init")   -- the plugin's table; LuaLS follows it, types included

t.case("puts paks in ~mods", function()
  local ctx = t.ctx { game_files = { "LiesofP/Content/Paks/pakchunk0.pak" } }
  local tree = assert(plugin.installer.install(t.tree { "MyMod/a.pak", "readme.txt" }, ctx))
  t.eq(tree:files()[1]:path(), "LiesofP/Content/Paks/~mods/a.pak")
  t.eq(ctx.calls, { { "log", "info", "paks placed in LiesofP/Content/Paks/~mods" } })
end)
```

- `t.ctx(spec)` is a real `ctx` over a made-up instance (game, instance, profile, mods,
  settings, the files `ctx.game.glob` sees, the dialogs' answers in order). What the plugin
  asks for (`set_enabled`, `notify`, log lines, dialogs) is listed in `ctx.calls` instead of
  being done: a test asserts what the plugin asked for.
- `t.tree(files)`, `t.run(spec)`, `t.eq` (tables by content), `t.ok`, `t.case`.
- The same sandbox and time budget as a real run, so a test that passes behaves the same in
  the app.
- The examples in `examples/plugins` have tests; moon_vfs's own tests run them.

## Settings

Declared, typed, stored in the home's SQLite store under `plugin_settings/<plugin id>`.
Settings › Plugins builds their UI; the plugin never draws it.

```lua
settings = {
  { id = "rename_paks", kind = "bool", label = "Rename pak files on launch", default = false },
  { id = "prefix", kind = "text", label = "Prefix", default = "zz_" },
  { id = "mode", kind = "choice", label = "Mode", choices = { "fast", "safe" }, default = "safe" },
  { id = "limit", kind = "number", label = "Limit", default = 10, min = 0, max = 100 },
}
```

Settings › Plugins also lists every plugin (on/off, version, author, load error) and
has a button to open the plugins folder and one to reload them.

## Sandbox and safety

- Only the safe standard libraries: `string`, `table`, `math`, `utf8`, `coroutine`. No
  `io`, `os.execute`, `debug`, `load` of binary chunks, or `package.loadlib`. File and
  process access only through `ctx.fs` and `ctx.run`.
- `require` resolves inside the plugin's own folder.
- A call has a time budget (instruction-count hook); a plugin stuck in a loop is stopped,
  reported and turned off for the session.
- A plugin error never crashes moon_vfs: it is logged with the plugin id and the Lua trace,
  and the step it took part in falls back to the built-in behavior (an installer error
  goes to the next installer).
- Plugins are code from strangers. The first time a plugin is found, it is listed as new
  and stays off until the user turns it on.

## Running them

- One Lua state per plugin, owned by a plugin thread; the GUI sends requests to it and gets
  answers back, like the job threads. The GUI thread never runs Lua, so a slow plugin
  cannot freeze the window.
- `ctx` data is a snapshot taken for the call; changes come back as requests the GUI applies
  (the `plugin_api::Request` path used by the built-in tools).
- Plugins load at start and when Reload is pressed; editing `init.lua` and pressing Reload is
  the development loop.

## Crates

- `moon_lua`: the mlua embedding, the sandbox, the `ctx` bindings, the file tree view, the
  plugin thread, the test runner. Depends on neither `moon_core` nor the GUI: calls get a
  snapshot, and what plugins ask for comes back as effects the GUI applies.
- `moon_gui`: Settings › Plugins, the Tools menu entries, the dialog renderer for
  `ctx.ui`, the event calls at the existing seams (launch, install, toggle, profile).

## Phases

1. Loading, settings, installer, tool, events. Enough for the MO2 plugins people use most
   (installers for new layouts, launch hooks, small tools).
2. Diagnose, game definition, file mapper.
3. Preview, free-form UI.

## Open questions

- Plugin updates and sharing: a folder is enough at first; a list fetched from somewhere
  is a later question.
- Whether installers may run code after extraction (on real files) or only plan moves.
  Planned moves only for now: they can be shown and undone.
- The permission list beyond `process` (registry, network, native libraries), and whether
  network access should exist at all.
- Whether to also read MO2's Python plugins. Not planned: it needs a Python runtime, and the
  data-only part (basic_games) is read already.
