local t = require("moon.test")
local plugin = require("init")
local tool = assert(plugin.tool)

t.case("counts the enabled mods", function()
  local ctx = t.ctx { mods = { "A", { name = "B", enabled = false }, "C" } }
  tool.run(ctx)
  t.eq(ctx.calls, { { "notify", "Hello! Test game / Default: 2 mods" } })
end)

t.case("counts every mod when told", function()
  local ctx = t.ctx { mods = { "A", { name = "B", enabled = false } }, settings = { only_enabled = false } }
  tool.run(ctx)
  t.eq(ctx.calls[1][2], "Hello! Test game / Default: 2 mods")
end)

t.case("speaks the UI language", function()
  local ctx = t.ctx { lang = "ja", mods = { "A" } }
  tool.run(ctx)
  t.eq(ctx.calls[1][2], "Hello! Test game / Default: mod 1 個")
end)
