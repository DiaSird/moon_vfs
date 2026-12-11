local t = require("moon.test")
local plugin = require("init")

t.case("counts the enabled mods", function()
  local ctx = t.ctx { mods = { "A", { name = "B", enabled = false }, "C" } }
  plugin.tool.run(ctx)
  t.eq(ctx.calls, { { "notify", "Hello! Test game / Default: 2 mods" } })
end)

t.case("counts every mod when told", function()
  local ctx = t.ctx { mods = { "A", { name = "B", enabled = false } }, settings = { only_enabled = false } }
  plugin.tool.run(ctx)
  t.eq(ctx.calls[1][2], "Hello! Test game / Default: 2 mods")
end)

t.case("speaks the UI language", function()
  local ctx = t.ctx { lang = "ja", mods = { "A" } }
  plugin.tool.run(ctx)
  t.eq(ctx.calls[1][2], "Hello! Test game / Default: mod 1 個")
end)
