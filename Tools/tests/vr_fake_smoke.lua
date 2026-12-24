-- The VR base without a headset (-OKVR=fake): both eyes, the head and hands, a board and the reader's own screen on one; and
-- that a start without -OKVR is left alone, the machine's OpenXR runtime above all.
--
--   Tools\lua\lua.exe Tools\tests\vr_fake_smoke.lua [--card <png>] [--lane vrfake] [--apart] [--plain] [--keep]
--
-- --plain: only the start without -OKVR. --apart: each eye in a pass of its own (-OKVREyesApart), to compare pictures with.
-- Reverse, inside the run: the hand pointed off the board must press nothing, and the two eyes must differ.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C012.png"))
local lane = ok.args.value(arg, "--lane", "vrfake")
local has = {}; for _, a in ipairs(arg) do has[a] = true end
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local pid
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, next(payload) and json.encode(payload) or "{}" }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command)
  local text = call("ui_exec", { command = command })
  return ((text:match('"output"%s*:%s*"(.-)"%s*\n') or text):gsub("\\r", ""):gsub("\\n", "\n"):gsub("\\t", "\t"):gsub('\\"', '"'))
end
local function vr(command)
  local text = exec("ok.VR " .. (command or "state")); local from = text:find("{", 1, true)
  local good, value = pcall(json.decode, from and text:sub(from) or ""); return good and value or {}, text
end
local failed, checks = 0, 0
local function check(good, what, detail)
  checks = checks + 1; if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and ("  (" .. tostring(detail) .. ")") or "")); io.flush()
end
local function start(extra)
  pid = nil
  local text = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900, extra = extra })
  pid = text:match('"pid"%s*:%s*(%d+)')
  if not pid then io.write("the reader did not start:\n" .. text .. "\n"); os.exit(1) end
  for _ = 1, 240 do if exec("ok.ReaderScreen where 衣服"):find("at %-?%d+ %-?%d+ of") then break end; fs.sleep(1) end
  fs.sleep(6)
end
local function stop() if not has["--keep"] then call("reader_stop", { lane = lane }) end end
local function near(a, b, by) return a and b and math.abs(a - b) <= (by or .05) end

-- A start nobody asked VR of.
start({})
local s, text = vr()
check(s.wanted == false and s.active == false, "without -OKVR there is no VR", text:sub(1, 200))
check(s.openxr_reachable == false and s.openxr_loaded == false, "and nothing of the engine can reach the OpenXR runtime")
check(s.instanced_stereo == false, "and the shaders are the flat ones")
stop()
if has["--plain"] then io.write(("%d checks, %d failed\n"):format(checks, failed)); os.exit(failed == 0 and 0 or 1) end

fs.sleep(3)
start(has["--apart"] and { "-OKVR=fake", "-OKVREyesApart" } or { "-OKVR=fake" })
s, text = vr()
check(s.active and s.fake, "-OKVR=fake draws both eyes", text:sub(1, 300))
check(s.openxr_reachable == false and s.openxr_loaded == false and s.system == "none", "and does not reach the runtime either")
check(s.instanced_stereo == not has["--apart"], "both eyes in one go")

-- The head: a step to the side in the room is one in the world, and the view goes with it.
exec("ok.VR stand 0 -300 0 90")
local a = vr("head 0 0 160 0 0 0"); local b = vr("head 10 0 170 0 30 0")
check(a.head and near(a.head.at[3], 160, .1) and near(a.head.turned[2], 90, .1), "standing: her viewer's own height, facing where the scene said", a.head and table.concat(a.head.at, " "))
check(b.head and near(b.head.at[2] - a.head.at[2], 10, .1) and near(b.head.turned[2], 120, .1), "a step and a turn of the head", b.head and table.concat(b.head.at, " "))
local c = vr("turn 30")
check(c.head and near(c.head.at[1], b.head.at[1], .1) and near(c.head.at[2], b.head.at[2], .1) and near(c.head.turned[2], 150, .1), "turning by the stick does not move the person")
vr("follow"); vr("recenter")
vr("head 0 0 160 0 0 0"); vr("recenter")

-- The board: pressed where it is pointed at, once a press, and by nothing that points beside it.
exec("ok.VR hand right 0 20 130 0 0 0"); exec("ok.VR panel"); fs.sleep(1)
local function trial() local t = exec("ok.VR panel"); return tonumber(t:match("pressed=(%d+)")), tonumber(t:match("slider=([%d.]+)")), t end
local function press() exec("ok.VR button right trigger 1"); fs.sleep(.3); exec("ok.VR button right trigger 0"); fs.sleep(.3) end
exec("ok.VR point right 300 200"); fs.sleep(.3)
s = vr()
check(s.right and s.right.points_at_pixel and near(s.right.points_at_pixel[1], 300, 3) and near(s.right.points_at_pixel[2], 200, 3), "the hand points at the pixel asked for", s.right and s.right.points_at_pixel and table.concat(s.right.points_at_pixel, " "))
press(); check(trial() == 1, "the trigger presses the button under the beam once", select(3, trial()))
press(); check(trial() == 2, "and once more")
exec("ok.VR hand right 0 20 130 80 0 0"); fs.sleep(.3); press()
check(trial() == 2, "pointed at the ceiling it presses nothing", trial())
exec("ok.VR hand right 0 20 130 0 0 0"); exec("ok.VR point right 100 370"); fs.sleep(.3)
exec("ok.VR button right trigger 1"); fs.sleep(.2); exec("ok.VR point right 450 370"); fs.sleep(.4); exec("ok.VR button right trigger 0"); fs.sleep(.3)
local _, slid = trial(); check((slid or 0) > .5, "the slider is dragged", slid)

-- A board put at a place in the world stays there, whatever the person does; the line bends to a landing place.
local put = exec("ok.VR place 30 40 120 45")
check(put:find("X=30.000 Y=40.000 Z=120.000", 1, true) and put:find("Y=45", 1, true), "a board is put at a place in the world", put)
vr("turn 40"); fs.sleep(.3)
local still = exec("getall WidgetComponent RelativeLocation")
check(still:find("X=30.000000,Y=40.000000,Z=120.000000", 1, true), "and stays there when the person turns", still)
vr("turn -40")
exec("ok.VR hand right 0 20 130 -20 0 0"); fs.sleep(.3)
check(vr().right.ray_pieces == 1, "a hand has a straight line")
exec("ok.VR arc right"); fs.sleep(.3)
check(vr().right.ray_pieces == 21, "thrown, it is bent and has a mark where it lands", vr().right.ray_pieces)
exec("ok.VR arc right off"); fs.sleep(.3)
check(vr().right.ray_pieces == 1, "and straight again after")
exec("ok.VR panel 0"); fs.sleep(.5)

-- The pad of digits: 480x600, keys at quarters of its width.
local function key(px, py) exec(("ok.VR point right %d %d"):format(px, py)); fs.sleep(.2); press() end
local function pad() return exec("ok.VR pad said") end
exec("ok.VR hand right 0 20 130 0 0 0"); exec("ok.VR pad 5 0 200 0"); fs.sleep(1)
key(75, 415); key(185, 540)	-- 1, 0
if has["--pictures"] then io.write("pad " .. (call("ui_screenshot", {}):match("[^%s\"]+%.png") or "none") .. "\n") end
key(405, 540)
check(pad():find("done 10", 1, true), "digits pressed on the pad are given back", pad())
exec("ok.VR pad 5 0 200 0"); fs.sleep(1)
key(75, 200); key(75, 200); key(75, 200); key(405, 540)	-- 777: over the most
check(pad():find("open", 1, true), "a number over the most cannot be confirmed", pad())
key(405, 310); check(pad():find("cancelled", 1, true), "and the pad can be left", pad())

-- The reader's own screen on its board: a tab clicked by hand changes the page.
local function page() return exec("ok.ReaderScreen pagefit"):match("category=(%S*)") end
local before = page()
local x, y = exec("ok.ReaderScreen where 衣服"):match("at (%-?%d+) (%-?%d+) of")
s = vr(); check((s.panels or 0) >= 1, "the reader's screen is on a board", s.panels)
if x then exec(("ok.VR point right %s %s"):format(x, y)); fs.sleep(.5); press(); fs.sleep(1.5) end
check(x and page() ~= before, "a tab pressed by hand changes the page", tostring(before) .. " -> " .. tostring(page()))
-- And again: a page added to the screen made a new, empty root of it, and only the first press after that worked.
local other = page()
local bx, by = exec("ok.ReaderScreen where 臉"):match("at (%-?%d+) (%-?%d+) of [^\n]*分類›臉")
if bx then exec(("ok.VR point right %s %s"):format(bx, by)); fs.sleep(.5); press(); fs.sleep(1.5) end
check(bx and page() ~= other, "and a second one changes it again", tostring(other) .. " -> " .. tostring(page()))
-- Which interface: chosen on the board by hand, there and back (the old one is not offered: it has no screen for a board).
local function on_board(words, nth)
  local n = 0; for px, py in exec("ok.VR where " .. words):gmatch("at (%-?%d+) (%-?%d+) of") do n = n + 1; if n == nth then return px, py end end
end
local function click(words, nth)
  local px, py = on_board(words, nth); if not px then return false end
  exec(("ok.VR point right %s %s"):format(px, py)); fs.sleep(.5); press(); fs.sleep(.5); return true
end
local function active() return exec("ok.ReaderUI state"):match("ui=(%S+)") end
local first = active()
check(on_board("KK 介面", 1) and not on_board("KKS 介面", 1), "the choice of interface is on the board, its list closed")
check(click("KK 介面", 1) and on_board("KKS 介面", 1), "pressed, the list opens")
check(not on_board("舊版 UMG", 1), "the old interface is not in it")
click("KKS 介面", 1); fs.sleep(6)
check(active() ~= first, "one pressed in it changes the interface", tostring(first) .. " -> " .. tostring(active()))
check(on_board("KKS 介面", 1) and not on_board("KK 介面", 1), "and the board says so, its list closed again")
click("KKS 介面", 1); click("KK 介面", 1); fs.sleep(6)
check(active() == first, "and back", active())
if active() ~= first then exec("ok.ReaderUI use kk") end
-- The stereo shaders are a set of their own, made the first time: a picture before that has no board and a grey face.
for _ = 1, 100 do if (vr().shaders_left or 0) == 0 then break end; fs.sleep(5) end
fs.sleep(3)
io.write("picture " .. (call("ui_screenshot", {}):match("[^%s]+%.png") or "none") .. "\n")
-- Fading out leaves nothing to see.
exec("ok.VR fade 1 0"); fs.sleep(.5)
io.write("faded " .. (call("ui_screenshot", {}):match("[^%s]+%.png") or "none") .. "\n")
exec("ok.VR fade 0 0")
stop()
io.write(("%d checks, %d failed\n"):format(checks, failed))
os.exit(failed == 0 and 0 or 1)
