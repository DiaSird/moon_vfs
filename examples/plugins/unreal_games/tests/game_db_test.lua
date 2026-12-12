local t = require("moon.test")
local plugin = require("init")

t.case("adds each game with a program and a save folder", function()
  local ids = {}
  for _, game in ipairs(plugin.game_db) do
    ids[#ids + 1] = game.id
    t.eq(#game.executables, 1)
    t.eq(game.saves_dir:find("%LOCALAPPDATA%", 1, true), 1)
  end
  t.eq(ids, { "stellarblade", "liesofp" })
end)
