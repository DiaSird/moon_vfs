local t = require("moon.test")
local plugin = require("init")

t.case("adds each game with a program and a save folder", function()
  local ids = {}
  for _, game in ipairs(assert(plugin.game_db)) do
    ids[#ids + 1] = game.id
    t.eq(#assert(game.executables), 1)
    t.eq(assert(game.saves_dir):sub(1, 1), "%")
  end
  t.eq(ids, { "stellarblade", "liesofp" })
end)
