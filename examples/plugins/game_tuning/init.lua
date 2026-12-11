-- Gives every program started from moon_vfs (and a game its launcher starts) the CPUs and
-- the priority below. Needs the `process` permission: moon_vfs asks once when it is turned on.
---@class game_tuning.Settings
---@field cpus integer
---@field priority "idle"|"below_normal"|"normal"|"above_normal"|"high"

---@type moon.Plugin<game_tuning.Settings>
return {
  id = "game_tuning",
  name = "Game tuning",
  version = "1.0.0",
  author = "moon_vfs",
  description = "Runs the programs moon_vfs starts on the first CPUs, at the priority below. 0 CPUs keeps them all.",
  license = "MIT OR Apache-2.0",
  permissions = { "process" },

  settings = {
    { id = "cpus", kind = "number", label = "CPUs (0 = all)", default = 0, min = 0, max = 63 },
    {
      id = "priority",
      kind = "choice",
      label = "Priority",
      choices = { "idle", "below_normal", "normal", "above_normal", "high" },
      default = "normal",
    },
  },

  on = {
    started = function(ctx, run, pid)
      local process = ctx.unsafe and ctx.unsafe.process
      if not process then
        ctx.log.warn("game_tuning: the process permission is off; nothing changed")
        return
      end
      local cpus = math.floor(ctx.settings.cpus)
      if cpus > 0 then
        -- The first `cpus` CPUs: bits 0..cpus-1.
        process.set_affinity(pid, (1 << cpus) - 1)
      end
      if ctx.settings.priority ~= "normal" then
        process.set_priority(pid, ctx.settings.priority)
      end
      ctx.log.info(("game_tuning: %s (%d) tuned"):format(run.program, pid))
    end,
  },
}
