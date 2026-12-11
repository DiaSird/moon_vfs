-- An installer: archives of loose .pak files get them under pak_mods/, the rest dropped
-- when it is only documentation.
---@type moon.Plugin
return {
  id = "pak_installer",
  name = "Pak installer",
  version = "1.0.0",
  author = "moon_vfs",
  description = "Installs archives that hold .pak files and nothing else of use: the paks go to pak_mods/.",
  license = "MIT OR Apache-2.0",

  installer = {
    priority = 50,
    supported = function(tree)
      for _, file in ipairs(tree:files()) do
        local ext = file:name():match("%.([^.]+)$")
        ext = ext and ext:lower()
        if ext ~= "pak" and ext ~= "txt" and ext ~= "md" then return false end
      end
      return #tree:glob("**/*.pak") > 0
    end,
    install = function(tree, ctx)
      for _, file in ipairs(tree:files()) do
        if file:name():lower():match("%.pak$") then
          file:move_to("pak_mods/" .. file:name())
        else
          file:remove()
        end
      end
      ctx.log.info("pak_installer placed the paks")
      return tree
    end,
  },
}
