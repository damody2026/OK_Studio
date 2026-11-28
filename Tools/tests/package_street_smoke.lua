-- Does the street in a PACKAGE still work? One shortest round trip, driven the way a player would.
--
--   Tools\lua\lua.exe Tools\tests\package_street_smoke.lua <package folder> [--slot 98] [--keep]
--
-- Same walk and the same rules as package_reader_smoke.lua / package_studio_smoke.lua: starts → walks to a
-- heroine → says one thing to her → saves and loads → picture → stops. Each step prints ok/FAIL, and a
-- failure prints the command that repeats it. Driven with `OK_ROOT=<package>` and the ok-game-mcp CLI, so
-- nothing is added to the game.
--
-- **A Studio package has no street** (package_street_social.lua --studio leaves StreetSocial.cmd and the
-- street's own data out on purpose, and its self-check fails if they are there). That is this package not
-- having the thing, not the thing being broken: the walk is skipped and says so.
--
-- It saves into its own slot (--slot, 98 by default) so the player's saves are untouched.
local ok = require "ok"
local path = ok.path
local smoke = require "package_smoke"

local pkg, args = smoke.start(arg, "package_street_smoke.lua", { slot = "98", keep = false })
local mcp = smoke.mcp(pkg)
local call = smoke.caller(pkg, mcp)
local step = smoke.step

-- The street reads these with ordinary file IO. Without them it still starts; it just has no dialogue, no
-- rules, no names (Docs/READER_LOOSE_FILES_IN_PACKAGE.md is the reader's list; this is the street's).
local loose = {
  { "Content/IndependentResources/StreetSocialData/Launch/runtime.json", "the launch manifest" },
  { "Content/IndependentResources/StreetSocialData/RuntimeV2/topics.json", "the conversation topics" },
  { "Content/IndependentResources/StreetSocialData/rules", "the rules data" },
}

local has_street = path.is_file(path.join(pkg, "StreetSocial.cmd"))
io.write(("package %s\n  street driven with OK_ROOT + %s\n  %s\n\n"):format(smoke.win(pkg), mcp,
  has_street and "StreetSocial.cmd is here" or "no StreetSocial.cmd: a Studio package has no street, so the walk is skipped"))

if not has_street then
  step("has a street at all", function()
    return true, "skipped: this package is a Studio package (no StreetSocial.cmd, by design)"
  end)
  smoke.finish()
end

for _, f in ipairs(loose) do
  step("has " .. f[2], function()
    if path.exists(path.join(pkg, f[1])) then return true, f[1] end
    return false, "not in the package: " .. f[1], ""
  end)
end

local started = step("starts and answers", function()
  local out, repro = call("game_launch", { timeout_s = 600 })
  if not out:find('"pid"', 1, true) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
  return true, "pid " .. (out:match('"pid"%s*:%s*(%d+)') or "?")
end)

if started then
  local girl
  step("tells him about the heroines", function()
    local out, repro = call("game_state", { girls = 5 })
    girl = out:match('"name"%s*:%s*"(.-)"')
    if not girl then return false, "game_state named no heroine: " .. out:gsub("%s+", " "):sub(1, 200), repro end
    return true, "nearest " .. girl
  end)

  step("walks to her", function()
    local out, repro = call("game_goto", { target = "girl" })
    if out:find('"error"', 1, true) or out:find("^Error", 1, false) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    return true, ""
  end)

  step("talks to her once", function()
    call("game_key", { key = "E" })
    local out, repro = call("game_talk", {})
    if out:find('"error"', 1, true) or out:find("^Error", 1, false) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    -- A line of hers, or the talk state: either way she answered.
    if not out:find("%a") then return false, "she said nothing: " .. out:sub(1, 160), repro end
    return true, (out:gsub("%s+", " "):sub(1, 60))
  end)

  step("saves and loads its own slot", function()
    local out, repro = call("game_call", { path = "/saves", body = { op = "save", slot = args.slot } })
    if out:find('"error"', 1, true) or out:find("^Error", 1, false) then return false, "save: " .. out:gsub("%s+", " "):sub(1, 160), repro end
    local back, brepro = call("game_call", { path = "/saves", body = { op = "load", slot = args.slot } })
    if back:find('"error"', 1, true) or back:find("^Error", 1, false) then return false, "load: " .. back:gsub("%s+", " "):sub(1, 160), brepro end
    return true, "slot " .. args.slot
  end)

  step("takes a screenshot", function()
    local out, repro = call("game_screenshot", {})
    local shot = out:match('([%a]:[^"]-%.png)') or out:match('(%S+%.png)')
    if not shot then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    return true, shot
  end)

  if not args.keep then
    step("stops", function()
      local out, repro = call("game_stop", {})
      if out:find('"error"', 1, true) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
      return true, ""
    end)
  end
end

smoke.finish()
