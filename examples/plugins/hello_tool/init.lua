-- A Tools menu entry with settings: shows what a plugin sees of the open instance.
---The settings below, as `ctx.settings` holds them.
---@class hello_tool.Settings
---@field greeting string
---@field only_enabled boolean

---@type moon.Plugin<hello_tool.Settings>
return {
  id = "hello_tool",
  name = "Hello tool",
  version = "1.0.0",
  author = "moon_vfs",
  description = "Tools menu › Hello: counts the mods of the profile. Try its settings.",
  license = "MIT OR Apache-2.0",

  settings = {
    { id = "greeting", kind = "text", label = "Greeting", default = "Hello" },
    { id = "only_enabled", kind = "bool", label = "Count only enabled mods", default = true },
  },

  tool = {
    title = "Hello",
    run = function(ctx)
      local count = 0
      for _, mod in ipairs(ctx.mods.list()) do
        if mod.enabled or not ctx.settings.only_enabled then count = count + 1 end
      end
      ctx.ui.notify(("%s! %s / %s: %d mods"):format(ctx.settings.greeting, ctx.game.name, ctx.profile.name, count))
    end,
  },

  on = {
    instance_opened = function(ctx) ctx.log.info("opened " .. ctx.instance.name) end,
    mod_toggled = function(ctx, names, enabled)
      ctx.log.info(table.concat(names, ", ") .. (enabled and " on" or " off"))
    end,
  },
}
