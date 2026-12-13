local t = require("moon.test")
local plugin = require("init")
local before_run = assert(assert(plugin.on).before_run)

t.case("adds the arguments", function()
  local run = t.run { args = { "-windowed" } }
  before_run(t.ctx { settings = { args = "-skipintro -dx12" } }, run)
  t.eq(run.args, { "-windowed", "-skipintro", "-dx12" })
end)

t.case("cancels when told, and says so", function()
  local ctx = t.ctx { settings = { cancel = true } }
  t.eq(before_run(ctx, t.run()), false)
  t.eq(ctx.calls, { { "notify", "launch_args: launch cancelled" } })
end)
