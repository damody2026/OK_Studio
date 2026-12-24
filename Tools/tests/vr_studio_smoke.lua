-- OK Studio by hand in VR, without a headset (-OKVR=fake): the panel on its board pressed, an object picked through it, its
-- guide dragged, a list opened.
--
--   Tools\lua\lua.exe Tools\tests\vr_studio_smoke.lua [--keep]
--
-- Reverse, inside the run: pointed at nothing, a press must pick nothing.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local PORT = os.getenv("OK_STUDIO_PORT") or "47990"
local keep = arg[1] == "--keep"
local pid
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, payload and next(payload) and json.encode(payload) or "{}" }, { capture = true, env = { OK_STUDIO_PORT = PORT, OK_GAME_PID = pid } })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command)
  local text = call("ui_exec", { command = command })
  return ((text:match('"output"%s*:%s*"(.-)"%s*\n') or text):gsub("\\r", ""):gsub("\\n", "\n"):gsub("\\t", "\t"):gsub('\\"', '"'))
end
local function state() local t = call("studio_state"); local good, v = pcall(json.decode, t:sub(t:find("{", 1, true) or 1)); return good and v or {} end
local failed, checks = 0, 0
local function check(good, what, detail)
  checks = checks + 1; if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail ~= nil and ("  (" .. tostring(detail) .. ")") or "")); io.flush()
end
local function picture(name) io.write(name .. " " .. (call("ui_screenshot"):match("[^%s\"]+%.png") or "none") .. "\n") end

-- The studio remembers which windows were open and opens them again, over what is to be picked: the arrangement in use is put
-- aside for the run and put back after it.
local LAYOUT = path.abs("Saved/OKStudio/ui_layout.json")
local layout = path.is_file(LAYOUT) and path.read_text(LAYOUT)
if layout then os.remove(LAYOUT) end
local function put_back() if layout then path.write_text(LAYOUT, layout) end end

local text = call("studio_launch", { no_build = true, width = 1600, height = 900, timeout_s = 240, options = { "-OKVR=fake" } })
pid = text:match('"pid"%s*:%s*(%d+)')
if not pid then io.write("the studio did not start:\n" .. text .. "\n"); put_back(); os.exit(1) end
for _ = 1, 100 do if exec("ok.VR state"):find('"shaders_left": 0', 1, true) then break end; fs.sleep(5) end
fs.sleep(3)
exec("ok.VR hand right 0 20 130 0 0 0")
local function at(px, py) exec(("ok.VR point right %d %d"):format(px, py)); fs.sleep(.3) end
local function trigger(v) exec("ok.VR button right trigger " .. v); fs.sleep(.3) end
local function pixel(words) local x, y, w, h = exec(words):match("at (%-?%d+) (%-?%d+) of (%d+) (%d+)"); return tonumber(x), tonumber(y), tonumber(w), tonumber(h) end
local function object(id) for _, o in ipairs(state().objects or {}) do if o.id == id then return o end end end
local function selected() return table.concat(state().selection or {}, ",") end

local id = tonumber(call("studio_spawn", { kind = "light", light_type = "point", location = { 0, 0, 100 } }):match('"id"%s*:%s*(%d+)'))
check(id, "a light to pick is there", id)
call("studio_select", { ids = {} }); fs.sleep(.5)
local x, y, w, h = pixel("ok.VR seen 0 0 100")
check(x and x > 0 and x < w and y > 0 and y < h, "it is seen through the board", x and (x .. " " .. y .. " of " .. w .. " " .. h))
picture("start")
at(x + 90, y + 60); trigger(1); trigger(0)
check(selected() == "", "a press beside it picks nothing", selected())
at(x, y); trigger(1); trigger(0); fs.sleep(.5)
check(selected() == tostring(id), "a press on it picks it", selected())
picture("picked")
-- An arm of its guide: along each axis, near and far, until one is taken.
local before = object(id); local moved
for _, d in ipairs { { 15, 0, 0 }, { 25, 0, 0 }, { 0, 0, 15 }, { 0, 0, 25 }, { 40, 0, 0 }, { 0, 0, 40 } } do
  local ax, ay = pixel(("ok.VR seen %d %d %d"):format(d[1], d[2], 100 + d[3]))
  at(ax, ay); trigger(1); at(ax + (ax - x), ay + (ay - y)); at(ax + 2 * (ax - x), ay + 2 * (ay - y)); trigger(0); fs.sleep(.3)
  local now = object(id)
  if now and json.encode(now.location) ~= json.encode(before.location) then moved = json.encode(before.location) .. " -> " .. json.encode(now.location) .. " by the arm at " .. table.concat(d, " "); break end
  if selected() ~= tostring(id) then call("studio_select", { ids = { id } }) end
end
check(moved, "its guide is dragged by hand", moved)
picture("dragged")
-- A button by its words opens a window, and a list in it drops down over the panel.
local bx, by = pixel("ok.VR where 選地圖")
check(bx, "a button is found by its words", bx and (bx .. " " .. by))
local texts = function() return tonumber(exec("ok.VR words"):match("words=(%d+)")) or 0 end
local less = texts()
if bx then at(bx, by); trigger(1); trigger(0); fs.sleep(2) end
check(texts() > less + 3, "pressed, its window opens on the board", less .. " -> " .. texts() .. " words")
-- The scene's page has lists of its own: opened, a row chosen by its words, and left without choosing.
call("studio_cmd", { id = "window.close", arg = "maps" }); call("studio_cmd", { id = "page.scene" }); fs.sleep(1.5)
local sx, sy = pixel("ok.VR where 環境／天空")
if sx then at(sx, sy); trigger(1); trigger(0); fs.sleep(1) end
local function lists() local t = call("studio_combo"); local good, v = pcall(json.decode, t:sub(t:find("{", 1, true) or 1)); return good and v.combos or {} end
local shown = lists(); local cx, cy = pixel("ok.VR where combo")
check(cx and shown[1], "the scene's page has a list", shown[1] and shown[1].current)
if cx and shown[1] then
  local list = shown[1]; local want
  for _, o in ipairs(list.options) do if o ~= list.current and not exec("ok.VR where " .. o):find("at ", 1, true) then want = o; break end end
  at(cx, cy); trigger(1); trigger(0); fs.sleep(1); picture("list")
  local rx, ry = pixel("ok.VR where " .. want); check(rx, "it drops down on the board", want)
  if rx then at(rx, ry); trigger(1); trigger(0); fs.sleep(1) end
  check((lists()[1] or {}).current == want, "a row of it is chosen by hand", list.current .. " -> " .. tostring((lists()[1] or {}).current))
  cx, cy = pixel("ok.VR where combo"); at(cx, cy); trigger(1); trigger(0); fs.sleep(.7)
  local less = texts(); at(800, 880); trigger(1); trigger(0); fs.sleep(.7)
  check(texts() < less and (lists()[1] or {}).current == want, "a press beside it closes it and chooses nothing", less .. " -> " .. texts() .. " words")
  cx, cy = pixel("ok.VR where combo"); at(cx, cy); trigger(1); trigger(0); fs.sleep(1)
  rx, ry = pixel("ok.VR where " .. list.current); if rx then at(rx, ry); trigger(1); trigger(0); fs.sleep(1) end
  check((lists()[1] or {}).current == list.current, "and a row the second time", want .. " -> " .. tostring((lists()[1] or {}).current))
  -- The page itself pressed there and back: each is made anew.
  local fx, fy = pixel("ok.VR where 霧"); local first = #lists()
  if fx then at(fx, fy); trigger(1); trigger(0); fs.sleep(1) end; local away = #lists()
  if sx then at(sx, sy); trigger(1); trigger(0); fs.sleep(1) end; local home = #lists()
  if fx then at(fx, fy); trigger(1); trigger(0); fs.sleep(1) end
  check(fx and away ~= first and home == first and #lists() == away, "the page's tabs, three times", first .. " " .. away .. " " .. home .. " " .. #lists() .. " lists")
end
if not keep then call("studio_stop", { discard = true }); fs.sleep(1); put_back() end
io.write(("%d checks, %d failed\n"):format(checks, failed))
os.exit(failed == 0 and 0 or 1)
