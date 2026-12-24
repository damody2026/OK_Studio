-- Are the street's lamps drawn in one go (clustered), and does the picture stay the same as with one draw per lamp?
--
--   Tools\lua\lua.exe Tools\tests\street_clustered_lights.lua --stage <stage> [--places cafe,campus_ee,department] [--clock 20] [--no-slot] [--old]
--                                                               [--switch "r.Shadow.CSMCaching 0 1"] [--running]
--
-- The street asks for r.UseClusteredDeferredShading; with Nanite off the engine took no notice of it and drew every lamp by itself,
-- without a word (from 2026-11-15; Tools/EnginePatches/ClusteredShadingWithoutVsm.patch). One launch, no VR, the switch turned back and forth:
--   1. ProfileGPU has the clustered pass with it, and one pass a lamp without it.
--   2. Each view with it against the same view without it (off, on, on, off: what drifts cancels), next to what two pictures of
--      the same setting differ by. The mean colour of three areas beside him has to stay within half a step of 255: it sees what
--      a whole picture's difference does not (he breathes, people walk). It found the ambient occlusion the clustered pass left
--      out: +5.6 on the cafe's book shelves (2026-12-24). The pictures stay in the run's control_shots.
-- --old: a stage from before the patch: 1 has to fail there with the switch on (the reverse of this check).
-- --switch: another switch that must not show in the picture, instead of the lamps' (part 1 is left out). --running: the clock
-- and the people go on (the sun turns once a second), for what is kept from one frame to the next.
-- At night (--clock 20) the lamps are what lights the street. No heroine is looked at: the views are the place's own.
local ok = require "ok"
local proc, path, json, fs = ok.proc, ok.path, ok.json, require "okfs"
local has = {}; for _, a in ipairs(arg) do has[a] = true end
local PORT = 48460
local stage = assert(ok.args.value(arg, "--stage", nil), "--stage <stage>")
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local lua, slot = path.join(ok.root, "Tools/lua/lua.exe"), path.join(ok.root, "Tools/unreal_slot.lua")
fs.setenv("OK_CONTROL_PORT", tostring(PORT + 10))
local pid, log
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, payload and next(payload) and json.encode(payload) or "{}" }, { capture = true, hide = true })
  return (r.stdout or ""), r.ok
end
local function exec(c) return call("game_exec", { command = c }) end
local failed, checks = 0, 0
local function check(good, what, detail) checks = checks + 1; if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and "  (" .. detail .. ")" or "")); io.flush() end
local other = ok.args.value(arg, "--switch", nil)
local SWITCH, OFF, ON = "r.UseClusteredDeferredShading_ToBeRemoved ", "0", "1"
if other then SWITCH, OFF, ON = other:match("^(%S+ )(%S+) (%S+)$"); assert(ON, "--switch \"<variable> <off> <on>\"") end
local slotted = has["--no-slot"] or proc.run({ lua, slot, "claim", "c-lowspec", "street lamps in one go", "--wait", "--need-gb", "35" }).ok
if not slotted then os.exit(1) end
local fine, why = pcall(function()
  local text = proc.run({ lua, path.join(ok.root, "Tools/run_street_social_development.lua"), "-Sandbox", "Lamps", "-SelectionFile", path.abs("Saved/StreetSocial/vr-test-heroines.json"), "-MaxHeroines", "1", "-PortBase", tostring(PORT), "-NoCloud", "-Control",
    "-Clock", ok.args.value(arg, "--clock", "20"), "-Window", "1920x1080", "-NoLowMemory", "-Stage", stage, "-GameArgs", "-RenderOffScreen -ForceRes" }, { capture = true }).stdout or ""
  pid = text:match("game pid (%d+)"); if not pid then error("the street did not start:\n" .. text, 0) end
  for line in text:gmatch("[^\r\n]+") do if path.is_file(path.join(line, "selection.json")) then log = path.join(line, "game.log") end end
  io.write("pid ", pid, ", log ", tostring(log), "\n"); io.flush()
  local till = os.time() + 420
  repeat fs.sleep(3); local t = log and path.is_file(log) and path.read_text(log) or "" until t:find("Load map complete", 1, true) and select(2, call("game_state")) or os.time() > till
  fs.sleep(20)
  -- What ProfileGPU wrote: the clustered pass, and the passes that name a single lamp.
  local function profile(value)
    exec(SWITCH .. value); fs.sleep(1); local from = #path.read_text(log); exec("ProfileGPU"); fs.sleep(4)
    local t = path.read_text(log):sub(from + 1); local lamps = 0
    path.write_text(path.join(path.parent(log), "gpu-" .. value .. ".txt"), t)
    for line in t:gmatch("[^\r\n]+") do if line:find("RenderLight ", 1, true) then lamps = lamps + 1 end end
    return t:find("ClusteredDeferredShading", 1, true) ~= nil, lamps, #t
  end
  local FF = path.abs("Tools/ffmpeg/ffmpeg.exe")
  local function areas(shot)
    local o = {}
    for _, r in ipairs { "360:180:400:380", "500:130:420:20", "300:200:460:760" } do
      local t = proc.run({ FF, "-loglevel", "error", "-i", shot, "-vf", "crop=" .. r .. ",format=rgb48le,scale=1:1:flags=area", "-f", "rawvideo", "-" }, { capture = true, hide = true }).stdout or ""
      if #t < 6 then error("no colour out of " .. tostring(shot), 0) end
      local x, y, z = string.unpack("<I2I2I2", t); o[#o + 1] = x / 257; o[#o + 1] = y / 257; o[#o + 1] = z / 257
    end
    return o
  end
  for i, place in ipairs((function() local o = {}; for p in ok.args.value(arg, "--places", "cafe,campus_ee,department"):gmatch("[^,]+") do o[#o + 1] = p end return o end)()) do
    call("game_warp", { place = place }); fs.sleep(12)
    if i == 1 and not other then
      local one, single, size = profile("0"); check(size > 500 and not one and single > 0, "switched off: a pass for each lamp", ("%d of them, clustered %s"):format(single, tostring(one)))
      one, single = profile("1"); check(one, "switched on: the lamps in one pass", ("clustered %s, %d lamps by themselves"):format(tostring(one), single))
      if has["--old"] then return end
    end
    if not has["--running"] then call("game_clock", { paused = true }); exec("slomo 0.0001") end; fs.sleep(1)
    for yaw = 0, 270, 90 do
      call("game_look", { yaw = yaw, pitch = -5 }); fs.sleep(2)
      local shot = {}
      for n, v in ipairs { OFF, ON, ON, OFF } do exec(SWITCH .. v); fs.sleep(1.2); shot[n] = call("game_screenshot"):match("(%a:[^\r\n\"]-%.png)") end
      local function diff(a, b) local t = call("image_diff", { a = shot[a], b = shot[b] }); local good, d = pcall(json.decode, t); return good and type(d) == "table" and d or {}, t end
      local c = {}; for n = 1, 4 do c[n] = areas(shot[n]) end
      local moved, still, brighter = 0, 0, {}
      for k = 1, 9 do
        local d = (c[2][k] + c[3][k] - c[1][k] - c[4][k]) / 2; brighter[k] = ("%+.1f"):format(d)
        moved = math.max(moved, math.abs(d)); still = math.max(still, math.abs(c[1][k] - c[4][k]), math.abs(c[2][k] - c[3][k]))
      end
      check(moved <= math.max(.5, still), ("%s %d: the same light"):format(place, yaw), ("areas %s, same setting up to %.1f; whole picture %.2f switched, %.2f same setting"):format(table.concat(brighter, " "), still, diff(1, 2).mean or -1, diff(2, 3).mean or -1))
      io.write("      ", shot[1], "\n      ", shot[2], "\n")
    end
    exec("slomo 1"); exec(SWITCH .. ON)
  end
end)
if pid then proc.run({ "taskkill", "/PID", pid, "/T", "/F" }, { capture = true, hide = true }) end
if not has["--no-slot"] then proc.run({ lua, slot, "release", "c-lowspec" }) end
if not fine then io.write("stopped: ", tostring(why), "\n"); os.exit(1) end
io.write(("%d checks, %d failed\n"):format(checks, failed)); os.exit(failed == 0 and 0 or 1)
