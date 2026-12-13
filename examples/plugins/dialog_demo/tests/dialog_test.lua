local t = require("moon.test")
local plugin = require("init")
local tool = assert(plugin.tool)

t.case("shows the answers", function()
  local ctx = t.ctx { answers = { { name = "paks", count = 2, loud = true, color = "red" }, 3, true } }
  tool.run(ctx)
  t.eq(ctx.calls[#ctx.calls], { "notify", "PAKS × 2, RED, KIWI" })
end)

t.case("stops when the form is cancelled", function()
  local ctx = t.ctx { answers = { false } }
  tool.run(ctx)
  t.eq(ctx.calls, { { "ask", "Dialog demo" }, { "notify", "Dialog demo: cancelled" } })
end)
