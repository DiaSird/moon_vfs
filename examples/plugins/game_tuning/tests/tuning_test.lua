local t = require("moon.test")
local plugin = require("init")
local started = assert(assert(plugin.on).started)

t.case("sets the CPUs and the priority", function()
  local ctx = t.ctx {
    permissions = { "process" },
    started = { 42 },
    settings = { cpus = 4, priority = "high" },
  }
  started(ctx, t.run { program = "game.exe" }, 42)
  t.eq(ctx.calls, {
    { "tune", 42, 15, nil },
    { "tune", 42, nil, "high" },
    { "log", "info", "game_tuning: game.exe (42) tuned" },
  })
end)

t.case("changes nothing without the permission", function()
  local ctx = t.ctx { started = { 42 }, settings = { cpus = 4, priority = "high" } }
  started(ctx, t.run(), 42)
  t.eq(ctx.calls, { { "log", "warn", "game_tuning: the process permission is off; nothing changed" } })
end)

t.case("refuses a program moon_vfs did not start", function()
  local ctx = t.ctx { permissions = { "process" }, started = { 42 }, settings = { cpus = 2, priority = "normal" } }
  t.ok(not pcall(started, ctx, t.run(), 7))
end)
