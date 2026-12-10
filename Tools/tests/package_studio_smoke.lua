-- Does OK Studio in a PACKAGE still work? One shortest round trip, driven the way a person would drive it.
--
--   Tools\lua\lua.exe Tools\tests\package_studio_smoke.lua <package folder> [--scene <file>] [--keep]
--
-- The reader has one of these already (package_reader_smoke.lua); this is the same walk for the scene editor,
-- for the same reason: a page of data that never got staged, a setting that cannot be saved, a loose file
-- nobody put in the package -- none of it fails in the checkout, where the project is right there.
--
-- The walk: starts → its catalogue has entries → builds a smallest scene → saves it → opens it again →
-- picture → stops. Each step prints ok/FAIL, and a failure prints the command to repeat it.
--
-- How it drives: `OK_ROOT=<package>` plus the ok-game-mcp CLI (studio_*). A package registers its control
-- channels under ITS OWN root, which is the whole mechanism -- nothing is added to the game
-- (Docs/STREET_SOCIAL_GAME_MCP.md "驅動套件裡的遊戲／讀卡器").
--
-- What it leaves behind: the scene it saved, under the studio's own scene folder, named smoke-<time>. With
-- --keep the studio stays open too.
local ok = require "ok"
local path, proc, json = ok.path, ok.proc, ok.json
local smoke = require "package_smoke"

local pkg, args = smoke.start(arg, "package_studio_smoke.lua", { scene = "", keep = false })
local mcp = smoke.mcp(pkg)
local call = smoke.caller(pkg, mcp)
local step = smoke.step
local walk_started = os.time()

-- OK Studio reads these with ordinary file IO, not out of the pak. Missing, the studio still starts: the
-- effect library just has nothing in it and the interface falls back to its ids. That is what makes them worth
-- a check of their own (Docs/READER_LOOSE_FILES_IN_PACKAGE.md).
local loose = {
  { "Content/IndependentResources/OKStudio/effects.json", "the effect library" },
  { "Content/IndependentResources/Studio/Localization/zh/studio.toml", "the interface text" },
}

io.write(("package %s\n  OK Studio driven with OK_ROOT + %s\n\n"):format(smoke.win(pkg), mcp))

for _, f in ipairs(loose) do
  step("has " .. f[2], function()
    if path.is_file(path.join(pkg, f[1])) then return true, f[1] end
    return false, "not in the package: " .. f[1], ""
  end)
end

local started = step("starts and answers", function()
  local out, repro = call("studio_launch", { timeout_s = 420 })
  if out:find("already answers", 1, true) then return false, "another OK Studio is on this port; studio_stop it first", repro end
  if not out:find('"pid"', 1, true) and not out:find("ok", 1, true) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
  return true, (out:match('"pid"%s*:%s*(%d+)') or "")
end)

if started then
  local scene_file
  step("its catalogue has entries", function()
    local out, repro = call("studio_catalog", { kind = "item" })
    local groups = out:match('"groups"%s*:%s*%[(.-)%]')
    if not groups or groups:gsub("%s+", "") == "" then
      return false, "no item groups -- the catalogue data is not in the package: " .. out:gsub("%s+", " "):sub(1, 160), repro
    end
    local n = select(2, groups:gsub("{", "{"))
    -- The effects are a loose file of their own (effects.json). Without it the studio still starts and the item
    -- catalogue is still full -- only this list is empty, which is exactly the silent kind.
    -- The effect catalogue answers with categories and entries (it has no groups layer).
    local fx, frepro = call("studio_catalog", { kind = "effect" })
    local entries = fx:match('"entries"%s*:%s*%[(.-)%]%s*[,}]')
    if not entries or entries:gsub("%s+", "") == "" then
      return false, ("%d item groups, but the effect list is empty -- effects.json is not being read: %s"):format(n, fx:gsub("%s+", " "):sub(1, 140)), frepro
    end
    return true, ("%d item groups, %d effects"):format(n, select(2, entries:gsub('"effect"', '"effect"')))
  end)

  step("adds an object", function()
    -- A folder: no card, no mod, no base library, so this works in a program-only package too.
    local out, repro = call("studio_spawn", { kind = "folder", name = "smoke" })
    local id = out:match('"id"%s*:%s*(%-?%d+)')
    if not id then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    return true, "id " .. id
  end)

  local name = "smoke-" .. os.date("%Y%m%d-%H%M%S")
  step("saves the scene", function()
    local out, repro = call("studio_save", { name = name })
    scene_file = out:match('"file"%s*:%s*"(.-)"')
    if not scene_file then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    scene_file = scene_file:gsub("\\\\", "/")
    if not path.is_file(scene_file) then return false, "studio_save named a file that is not there: " .. scene_file, repro end
    return true, path.name(scene_file)
  end)

  step("opens it again", function()
    if not scene_file then return false, "nothing was saved", "" end
    local out, repro = call("studio_load", { path = scene_file })
    if out:find('"error"', 1, true) or out:find("^Error", 1, false) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    local state = call("studio_state", {})
    local file = state:match('"scene_file"%s*:%s*"(.-)"') or ""
    if not file:gsub("\\\\", "/"):lower():find(name:lower(), 1, true) then
      return false, ("opened, but the studio says its scene is %s"):format(file ~= "" and file or "(none)"), repro
    end
    return true, "scene_file matches"
  end)

  step("takes a picture", function()
    local out, repro = call("studio_capture", {})
    local shot = out:match('([%a]:[^"]-%.png)') or out:match('(%S+%.png)')
    if not shot then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    return true, shot
  end)

  -- A part whose shared parent is not in the studio's root (StudioDisplay31) is dropped in a cooked build with one
  -- log line; the checkout's editor draws it with its own graph and looks fine (package_smoke.no_part_left_out).
  -- This walk only adds a folder, so it usually builds no part and says the guard was not exercised.
  step("draws every part (none left out)", function()
    local logs = smoke.logs_since({ path.join(pkg, "Saved/Logs"), path.join(pkg, "Saved/Studio") }, walk_started)
    return smoke.no_part_left_out(logs, false)
  end)

  if not args.keep then
    step("stops", function()
      -- discard: the scene was just saved, but an opened scene always counts as edited, and the unsaved-changes
      -- dialog would hold the quit (studio_stop's own note).
      local out, repro = call("studio_stop", { discard = true, force = true })
      if not out:find('"stopped"', 1, true) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
      return true, ""
    end)
  end
end

smoke.finish()
