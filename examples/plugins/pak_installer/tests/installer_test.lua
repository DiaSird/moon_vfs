local t = require("moon.test")
local plugin = require("init")
local installer = assert(plugin.installer)
local supported = assert(installer.supported)

local GAME <const> = { "LiesofP/Content/Paks/pakchunk0.pak", "Engine/Content/Paks/x.pak", "LOP.exe" }

---@param tree moon.Tree
---@return string[]
local function paths(tree)
  local out = {}
  for _, file in ipairs(tree:files()) do out[#out + 1] = file:path() end
  return out
end

t.case("puts paks with their io store files in ~mods, and drops the readme", function()
  local ctx = t.ctx { game_files = GAME }
  local tree = t.tree { "MyMod v1/MyMod_P.pak", "MyMod v1/MyMod_P.utoc", "MyMod v1/MyMod_P.ucas", "readme.txt" }
  t.ok(supported(tree, ctx))
  local out = assert(installer.install(tree, ctx))
  t.eq(paths(out), {
    "LiesofP/Content/Paks/~mods/MyMod_P.pak",
    "LiesofP/Content/Paks/~mods/MyMod_P.ucas",
    "LiesofP/Content/Paks/~mods/MyMod_P.utoc",
  })
  t.eq(ctx.calls, { { "log", "info", "paks placed in LiesofP/Content/Paks/~mods" } })
end)

t.case("follows the folder setting", function()
  local ctx = t.ctx { game_files = GAME, settings = { folder = "LogicMods" } }
  local out = assert(installer.install(t.tree { "a.pak" }, ctx))
  t.eq(paths(out), { "LiesofP/Content/Paks/LogicMods/a.pak" })
end)

t.case("leaves archives with other files, and games without paks, alone", function()
  t.ok(not supported(t.tree { "a.pak", "ue4ss/main.lua" }, t.ctx { game_files = GAME }))
  t.ok(not supported(t.tree { "a.pak" }, t.ctx { game_files = { "game.exe" } }))
end)
