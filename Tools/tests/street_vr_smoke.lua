-- The street through a headset without one (-OKVR=fake): is he where the person is, and do the sticks, the hands and the board work?
--
--   Tools\lua\lua.exe Tools\tests\street_vr_smoke.lua --stage <stage> [--place cafe] [--plain] [--keep] [--no-slot] [--wait-shaders 600]
--
-- Starts its own street from a packaged stage, each eye drawn on its own (-OKVREyesApart: a package has no shaders for both eyes
-- in one go), low-memory settings, one heroine, no cloud, its own ports; stopped at the end. --editor: from the project, both
-- eyes in one go; the city in the editor's program commits about 97 GB, so it asks for 105. Head, hands and buttons are given with `ok.VR`; no OpenXR
-- runtime is touched, no mouse, no key of the desktop's.
-- Reverse, inside the run: a teleport thrown beyond his reach, one let go while he talks with her, and a stick held over must do nothing.
-- --plain: without -OKVR: the same street has to be as it was (no board, the following camera, his keys).
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local has = {}; for _, a in ipairs(arg) do has[a] = true end
local place, PORT = ok.args.value(arg, "--place", "cafe"), 48360
local shaders = tonumber(ok.args.value(arg, "--wait-shaders", "600"))
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local lua, slot = path.join(ok.root, "Tools/lua/lua.exe"), path.join(ok.root, "Tools/unreal_slot.lua")
fs.setenv("OK_CONTROL_PORT", tostring(PORT + 10))
local pid
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, payload and next(payload) and json.encode(payload) or "{}" }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or ""), r.ok
end
local function vr(command)
  local text = call("ui_exec", { command = "ok.VR " .. (command or "state") })
  text = ((text:match('"output"%s*:%s*"(.-)"%s*\n') or text):gsub("\\r", ""):gsub("\\n", "\n"):gsub("\\t", "\t"):gsub('\\"', '"'))
  local from = text:find("{", 1, true); local good, value = pcall(json.decode, from and text:sub(from) or ""); return good and value or {}, text
end
local function him() local good, t = pcall(json.decode, (call("game_state", { full = true }))); t = good and type(t) == "table" and t or {}; return t.player or {}, t end
local failed, checks = 0, 0
local function check(good, what, detail)
  checks = checks + 1; if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and ("  (" .. tostring(detail):sub(1, 260) .. ")") or "")); io.flush()
end
local function far(a, b) return a and b and math.sqrt((a[1] - b[1]) ^ 2 + (a[2] - b[2]) ^ 2) or math.huge end
local function at(p) return p.x and { p.x, p.y } end
local function turned(a, b) return a and b and ((b - a + 540) % 360 - 180) end

-- Grown-up characters only (the coordinator, 2026-12-24): never the shipped roster, nobody has been through it.
local heroines = path.abs("Saved/StreetSocial/vr-test-heroines.json")
do
  local cards = {}; for _, n in ipairs { "C087", "C091", "C035", "C004", "C077" } do cards[#cards + 1] = path.abs("Content/CharacterCards/CrowdAPNG/" .. n .. ".png") end
  path.mkdir(path.parent(heroines), true); path.write_text(heroines, json.encode({ cards = cards }))
end
local slotted = false
if not has["--no-slot"] then slotted = proc.run({ lua, slot, "claim", "c-lowspec", "street VR smoke (fake)", "--wait", "--need-gb", has["--editor"] and "105" or "35" }).ok; if not slotted then os.exit(1) end end
local fine, why = pcall(function()
  local cmd = { lua, path.join(ok.root, "Tools/run_street_social_development.lua"), "-LowMemory", "-Clock", "14", "-SelectionFile", heroines, "-MaxHeroines", "1", "-NoCloud", "-Control", "-Sandbox", "VRSmoke", "-PortBase", tostring(PORT), "-Window", "1600x900" }
  if has["--editor"] then cmd[#cmd + 1] = "-Editor" else cmd[#cmd + 1] = "-Stage"; cmd[#cmd + 1] = assert(ok.args.value(arg, "--stage", nil), "--stage <stage>, or --editor") end
  if not has["--plain"] then cmd[#cmd + 1] = "-GameArgs"; cmd[#cmd + 1] = "-EnablePlugins=OKVR -OKVR=fake " .. (has["--editor"] and "" or "-OKVREyesApart ") .. "-RenderOffScreen -ForceRes" else cmd[#cmd + 1] = "-GameArgs"; cmd[#cmd + 1] = "-RenderOffScreen -ForceRes" end
  local text = proc.run(cmd, { capture = true }).stdout or ""; pid = text:match("game pid (%d+)"); if not pid then error("the street did not start:\n" .. text) end
  local log; for line in text:gmatch("[^\r\n]+") do if path.is_file(path.join(line, "selection.json")) then log = path.join(line, "game.log") end end
  io.write("pid " .. pid .. ", log " .. tostring(log) .. "\n"); io.flush()
  local till = os.time() + 600
  repeat fs.sleep(3); local t = log and path.is_file(log) and path.read_text(log) or "" until t:find("Load map complete", 1, true) and select(2, call("game_state")) or os.time() > till
  call("game_warp", { place = place }); fs.sleep(20)
  local s, raw = vr()
  if has["--plain"] then
    check(s.wanted == false and s.active == false, "no VR was asked for", raw)
    local a = him(); call("game_key", { key = "W", seconds = 1 }); local b = him(); check(far(at(a), at(b)) > 60, "W walks him", far(at(a), at(b)))
    check(not path.read_text(log):find("Street VR:", 1, true), "nothing of the street's VR ran"); return
  end
  check(s.active and s.fake and s.instanced_stereo == (has["--editor"] or false), "both eyes are drawn", raw); check(s.openxr_loaded == false, "no OpenXR runtime")
  for _ = 1, shaders // 5 do if (vr().shaders_left or 0) == 0 then break end; fs.sleep(5) end
  check((vr().shaders_left or 0) == 0, "the stereo shaders are made", vr().shaders_left)
  vr("head 0 0 165 0 0 0"); vr("hand right 25 20 120 -35 0 0"); fs.sleep(.5)
  local p = him(); s = vr()
  check(s.head and far(s.head.at, at(p)) < 15, "his eyes are over his feet", s.head and far(s.head.at, at(p)))
  check(s.head and math.abs(s.head.at[3] - p.z - 165) < 5, "at the person's own height", s.head and s.head.at[3] - p.z)
  check((s.panels or 0) >= 1, "the street's panels are on a board", s.panels)
  -- A step in the room is a step in the street.
  vr("head 0 45 165 0 0 0"); fs.sleep(.7); local q = him(); s = vr()
  check(math.abs(far(at(p), at(q)) - 45) < 12, "45 cm in the room are 45 cm in the street", far(at(p), at(q)))
  -- Turning, off the middle of the room: the head stays.
  local before = s.head; vr("stick right 1 0"); fs.sleep(1); local after = vr().head; vr("stick right 0 0"); fs.sleep(.3)
  check(before and after and math.abs(turned(before.turned[2], after.turned[2]) - 30) < 1, "a stick held over turns him 30 degrees, once", before and after and turned(before.turned[2], after.turned[2]))
  check(before and after and far(before.at, after.at) < 2, "and his head stays where it was", before and after and far(before.at, after.at))
  -- Teleport.
  local function teleport(pitch) vr(("hand right 25 20 120 %d 0 0"):format(pitch)); vr("stick right 0 1"); fs.sleep(.8); local shot = call("ui_screenshot", { ui = false }):match("[^%s\"]+%.png"); vr("stick right 0 0"); fs.sleep(1); return shot end
  local moved, shot = 0; for _ = 1, 4 do p = him(); shot = teleport(-35); q = him(); moved = far(at(p), at(q)); if moved > 50 then break end; vr("stick right 1 0"); fs.sleep(.3); vr("stick right 0 0"); fs.sleep(.3) end
  check(moved > 50 and moved < 610, "a teleport puts him where the hand points", moved); io.write("aiming " .. tostring(shot) .. "\n")
  s = vr(); check(s.head and far(s.head.at, at(q)) < 15, "and the person with him", s.head and far(s.head.at, at(q)))
  p = him(); teleport(41); check(far(at(p), at(him())) < 5, "not beyond his reach", far(at(p), at(him()))) -- thrown at 41 degrees it comes down at 6.3 m, his reach is 6
  -- Her: the trigger begins a talk, and nobody teleports out of it.
  call("game_warp", { girl = 1 }); fs.sleep(3)
  -- Turned to her, for the pictures: both eyes have to show the same of her.
  local _, all = him(); local her = (all.girls or all.heroines or all.characters or {})[1]; local head = vr().head
  if her and her.x and head then
    local want = math.deg(math.atan(her.y - head.at[2], her.x - head.at[1])); vr(("head 0 0 160 -5 %.1f 0"):format(turned(vr("head 0 0 160 -5 0 0").head.turned[2], want))); fs.sleep(1)
    io.write(("she is %.0f cm away\n"):format(far({ her.x, her.y }, head.at)))
  end
  io.write("with her " .. tostring(call("ui_screenshot", { ui = false }):match("[^%s\"]+%.png")) .. "\n")
  vr("hand right 25 20 120 80 0 0"); vr("button right trigger 1"); fs.sleep(.2); vr("button right trigger 0"); fs.sleep(4)
  local _, t = him(); check(t.target == 1 or type(t.activity) == "table" and t.activity.target == 1, "the trigger begins a talk with her", json.encode(t.activity or {}))
  p = him(); teleport(-35); check(far(at(p), at(him())) < 5, "no teleport out of a talk", far(at(p), at(him())))
  io.write("the board " .. tostring(call("ui_screenshot", {}):match("[^%s\"]+%.png")) .. "\n")
end)
if not fine then check(false, tostring(why)) end
if pid and not has["--keep"] then proc.run({ "taskkill", "/PID", pid, "/T", "/F" }, { hide = true, capture = true }) end
if slotted then proc.run({ lua, slot, "release", "c-lowspec" }) end
io.write(("%d checks, %d failed\n"):format(checks, failed)); os.exit(failed == 0 and 0 or 1)
