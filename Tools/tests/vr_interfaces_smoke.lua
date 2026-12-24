-- Every interface of the reader used by hand on its board (-OKVR=fake): a tab, the wheel, a slider, a list, a text box with the
-- shared keyboard, a colour; and the board itself carried, sized, and the VR settings.
--
--   Tools\lua\lua.exe Tools\tests\vr_interfaces_smoke.lua [--sets classic,swiss,kk,kks] [--card <png>] [--pictures]
--
-- The card is copied first: what is changed here is saved in the background. Reverse, inside the run: a press beside an open
-- list must choose nothing, a key without a text box must have no board, and the grip pointed at nothing must carry nothing.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local lane, pid = "vrfaces", nil
local has = {}; for _, a in ipairs(arg) do has[a] = true end
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, payload and next(payload) and json.encode(payload) or "{}" }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command)
  local text = call("ui_exec", { command = command }); local from = text:find("{", 1, true)
  local good, v = pcall(json.decode, from and text:sub(from) or ""); return good and v and v.output and (v.output:gsub("\r", "")) or text
end
local function vr(command) local t = exec("ok.VR " .. (command or "state")); local good, v = pcall(json.decode, t:sub(t:find("{", 1, true) or 1)); return good and v or {} end
local failed, checks = 0, 0
local function check(good, what, detail)
  checks = checks + 1; if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail ~= nil and ("  (" .. tostring(detail) .. ")") or "")); io.flush()
end
local function picture(name) if has["--pictures"] then io.write(name .. " " .. (call("ui_screenshot"):match("[^%s\"]+%.png") or "none") .. "\n") end end
local function at(x, y) exec(("ok.VR point right %d %d"):format(x, y)); fs.sleep(.25) end
local function button(name, v, hand) exec(("ok.VR button %s %s %d"):format(hand or "right", name, v)); fs.sleep(.25) end
local function press(x, y) at(x, y); button("trigger", 1); button("trigger", 0); fs.sleep(.5) end
local function drag(x, y, tx, ty) at(x, y); button("trigger", 1); at((x + tx) // 2, (y + ty) // 2); at(tx, ty); button("trigger", 0); fs.sleep(.5) end
local function places()
  local list, rows = {}, {}
  for line in exec("ok.ReaderScreen places"):gmatch("[^\n]+") do
    local r, x, y, w, h = line:match("^ROW (%d+) (%-?%d+) (%-?%d+) (%-?%d+) (%-?%d+)")
    if r then rows[tonumber(r)] = { x = tonumber(x), y = tonumber(y), w = tonumber(w), h = tonumber(h) } end
    local px, py, pw, ph, more = line:match("^PLACE (%-?%d+) (%-?%d+) (%-?%d+) (%-?%d+)(.*)$")
    if px then
      local value, name = more:match("^(.-)  (.+)$")
      list[#list + 1] = { x = tonumber(px), y = tonumber(py), w = tonumber(pw), h = tonumber(ph), name = name or more, slider = tonumber((value or ""):match("=(%-?[%d.]+)")), on = tonumber((value or ""):match("#(%-?%d+)/")), of = tonumber((value or ""):match("#%-?%d+/(%d+)")), open = (value or ""):find("open", 1, true) and true or false, text = (value or ""):match('"(.*)"') }
    end
  end
  return list, rows
end
local function find(test) for _, p in ipairs((places())) do if test(p) then return p end end end
local function named(name) return find(function(p) return p.name == name end) end
local function category() return exec("ok.ReaderScreen pagefit"):match("category=(%S*)") end

local source = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C012.png"))
local dir = path.abs("Saved/Tests/VrInterfaces"); path.mkdir(dir)
local card = path.join(dir, path.name(source))
do local i = assert(io.open(source, "rb")); local o = assert(io.open(card, "wb")); o:write(i:read("a")); i:close(); o:close() end
local text = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = dir, width = 1600, height = 900, extra = { "-OKVR=fake" } })
pid = text:match('"pid"%s*:%s*(%d+)')
if not pid then io.write("the reader did not start:\n" .. text .. "\n"); os.exit(1) end
for _ = 1, 240 do if exec("ok.ReaderScreen where 衣服"):find("at %-?%d+ %-?%d+ of") then break end; fs.sleep(1) end
fs.sleep(6)
local first = exec("ok.ReaderUI list"):match("%* (%S+)") or "classic"
exec("ok.VR hand right 0 20 130 0 0 0"); exec("ok.VR hand left 0 -20 130 80 0 0")

for set in ok.args.value(arg, "--sets", "classic,swiss,kk,kks"):gmatch("[^,]+") do
  exec("ok.ReaderUI use " .. set); fs.sleep(3); exec("ok.ReaderScreen category 臉"); fs.sleep(1.5)
  io.write("-- " .. set .. "\n")
  local was = category()
  local tab = find(function(p) return p.name:find("^分類›") and p.name:find("身", 1, true) end)
  if tab then press(tab.x, tab.y); fs.sleep(1) end
  check(tab and category() ~= was, set .. ": a tab", tostring(was) .. " -> " .. tostring(category()))
  -- Again and again: each page is made anew, and what is pressed after that must still answer (2026-12-24: only the first did).
  local back = find(function(p) return p.name:find("^分類›臉") end)
  local pressed = {}
  for n = 1, 4 do
    local to = n % 2 == 1 and back or find(function(p) return p.name:find("^分類›") and p.name:find("衣", 1, true) end)
    if to then press(to.x, to.y); fs.sleep(1) end
    pressed[#pressed + 1] = tostring(category())
  end
  check(back and pressed[1] == was and pressed[2] ~= was and pressed[3] == was and pressed[4] ~= was, set .. ": the tabs, four more times", table.concat(pressed, " "))
  exec("ok.ReaderScreen category 臉"); fs.sleep(1.5)
  -- The left page's own sliders: the first that is under a title of the page.
  local s = find(function(p) return p.slider and p.x < 800 and p.w > 40 end) or find(function(p) return p.slider and p.w > 40 end)
  if s then
    local to = s.slider < .5 and .8 or .2
    drag(s.x, s.y, math.floor(s.x + (to - .5) * s.w * .8), s.y); fs.sleep(.5)
    local now = named(s.name); check(now and now.slider and math.abs(now.slider - s.slider) > .15, set .. ": a slider", s.name .. " " .. s.slider .. " -> " .. tostring(now and now.slider))
    if now and now.slider then
      drag(s.x, s.y, math.floor(s.x + (.5 - to) * s.w * .8), s.y); fs.sleep(.5)
      local again = named(s.name); check(again and again.slider and math.abs(again.slider - now.slider) > .15, set .. ": and the slider again", now.slider .. " -> " .. tostring(again and again.slider))
    end
  else check(false, set .. ": a slider", "none shown") end
  -- The wheel over a page that is longer than its window.
  for _, c in ipairs { "臉", "身子", "衣服", "頭髮", "配件" } do
    if (tonumber(exec("ok.ReaderScreen pagefit"):match("scroll_end=(%d+)")) or 0) > 60 then break end
    exec("ok.ReaderScreen category " .. c); fs.sleep(1.5)
  end
  local on = category()
  local low = find(function(p) return p.x < 420 and p.y > 200 and p.y < 600 and p.name:find(on .. "›", 1, true) == 1 end)
  if low then
    at(low.x, low.y + 60); exec("ok.VR stick right 0 -1"); fs.sleep(1); exec("ok.VR stick right 0 0"); fs.sleep(.7)
    local now = named(low.name); check(not now or now.y ~= low.y, set .. ": the stick scrolls the page", low.y .. " -> " .. (now and now.y or "away"))
    exec("ok.ReaderScreen scroll 0"); exec("ok.ReaderScreen category 臉"); fs.sleep(1.5)
  else check(false, set .. ": the stick scrolls the page", "nothing to scroll") end
  -- A list: opened, one of its rows chosen, put back; and left without choosing.
  local list = find(function(p) return p.of and p.of > 1 and p.of < 60 and not p.name:find("設定", 1, true) and not (set:find("^kk") and p.y < 40) end)
  if list then
    press(list.x, list.y); local open = named(list.name); local _, rows = places(); picture(set .. " list")
    local want = list.on == 0 and 1 or 0
    check(open and open.open and rows[want], set .. ": a list opens", list.name)
    if rows[want] then press(rows[want].x, rows[want].y); fs.sleep(1) end
    local now = named(list.name); check(now and now.on == want and not now.open, set .. ": and a row is chosen", tostring(list.on) .. " -> " .. tostring(now and now.on))
    if now then
      press(now.x, now.y); press(800, 450); local after = named(list.name)
      check(after and not after.open and after.on == now.on, set .. ": a press beside it closes it and chooses nothing", after and after.on)
      press(now.x, now.y); _, rows = places(); local other = want == 0 and 1 or 0
      if rows[other] then press(rows[other].x, rows[other].y); fs.sleep(1) end
      after = named(list.name); check(after and after.on == other, set .. ": and another row the second time", tostring(now.on) .. " -> " .. tostring(after and after.on))
    end
  else io.write("      " .. set .. ": no list on this page\n") end
  -- A text box: the board of letters comes, types, and goes.
  local boards = vr().panels
  local box
  for _, c in ipairs { "臉", "人物卡總欄", "身子", "資料" } do box = find(function(p) return p.text and p.w > 30 and p.x < 1200 end); if box then break end; exec("ok.ReaderScreen category " .. c); fs.sleep(1.5) end
  if box then
    press(box.x, box.y); fs.sleep(.6)
    check(vr().panels == boards + 1, set .. ": a text box brings the letters", box.name)
    if vr().panels == boards + 1 then
      local function key(word) local x, y = exec("ok.VR where " .. word):match("at (%-?%d+) (%-?%d+) of"); if x then press(tonumber(x), tonumber(y)) end; return x end
      key("7"); picture(set .. " letters"); key("3")
      local typed = named(box.name); check(typed and typed.text and typed.text:find("73", 1, true), set .. ": and they type into it", box.text .. " -> " .. tostring(typed and typed.text))
      key("<"); typed = named(box.name); check(typed and typed.text and not typed.text:find("73", 1, true) and typed.text:find("7", 1, true), set .. ": and take back", typed and typed.text)
      key("OK"); fs.sleep(.6); check(vr().panels == boards, set .. ": and go when done", vr().panels)
      press(box.x, box.y); fs.sleep(.6); check(vr().panels == boards + 1, set .. ": and come a second time", vr().panels)
      key("X"); fs.sleep(.6); check(vr().panels == boards, set .. ": and are put away", vr().panels)
    end
  else io.write("      " .. set .. ": no text box shown\n") end
  -- A colour.
  local dye
  for _, c in ipairs { "頭髮", "身子", "臉", "衣服" } do
    exec("ok.ReaderScreen category " .. c); fs.sleep(1.5)
    dye = find(function(p) return p.name:find("palette", 1, true) end); if dye then break end
    for sub in exec("ok.ReaderScreen places " .. c .. "›"):gmatch(c .. "›([^›\n]+)\n") do
      exec("ok.ReaderScreen sub " .. sub); fs.sleep(1); dye = find(function(p) return p.name:find("palette", 1, true) end); if dye then break end
    end
    if dye then break end
  end
  if dye then
    local before = {}; for _, p in ipairs((places())) do before[p.name] = true end
    press(dye.x, dye.y); fs.sleep(.7); picture(set .. " colour")
    local window = exec("ok.ReaderScreen colourwindow"); local x, y, w, h = window:match("SQUARE (%-?%d+) (%-?%d+) (%-?%d+) (%-?%d+)")
    if x then
      x, y, w, h = tonumber(x), tonumber(y), tonumber(w), tonumber(h)
      local function hex() local p = find(function(p) return p.name:find("window_hex", 1, true) end); return p and p.text end
      local was = hex(); drag(x - w // 4, y - h // 4, x + w // 4, y + h // 4); local one = hex()
      if one == was then drag(x + w // 4, y + h // 4, x - w // 4, y - h // 4); one = hex() end
      check(was and one and one ~= was, set .. ": the colour square", tostring(was) .. " -> " .. tostring(one))
      drag(x, y, x - w // 3, y + h // 3); local two = hex(); check(two and two ~= one, set .. ": and the colour square again", tostring(one) .. " -> " .. tostring(two))
    else
      local bar = find(function(p) return p.slider and not before[p.name] end)
      if bar then local to = bar.slider < .5 and .8 or .2; drag(math.floor(bar.x + (bar.slider - .5) * bar.w * .8), bar.y, math.floor(bar.x + (to - .5) * bar.w * .8), bar.y) end
      local now = bar and named(bar.name); check(now and math.abs(now.slider - bar.slider) > .15, set .. ": the colour's sliders", bar and (bar.name .. " " .. bar.slider .. " -> " .. tostring(now and now.slider)) or "none came")
    end
  else	-- the sets without a colour window: its code in a box, typed as any text is
    local box
    for _, c in ipairs { "頭髮", "材質貼圖", "身子", "衣服" } do
      exec("ok.ReaderScreen category " .. c); fs.sleep(1.5)
      box = find(function(p) return p.text and p.text:find("^#%x%x%x%x%x%x$") end); if box then break end
    end
    if box then
      press(box.x, box.y); fs.sleep(.6); check(vr().panels == boards + 1, set .. ": a colour's code can be typed", box.name)
      local x, y = exec("ok.VR where X"):match("at (%-?%d+) (%-?%d+) of"); if x then press(tonumber(x), tonumber(y)); fs.sleep(.6) end
    else io.write("      " .. set .. ": no colour shown\n") end
  end
end
exec("ok.ReaderUI use " .. first); fs.sleep(2)

io.write("-- the board, the settings\n")
local function board() local x, y, z, s = exec("ok.VR board"):match("at (%S+) (%S+) (%S+) wide (%S+)"); return { tonumber(x), tonumber(y), tonumber(z), tonumber(s) } end
local function apart(a, b) return math.sqrt((a[1] - b[1]) ^ 2 + (a[2] - b[2]) ^ 2 + (a[3] - b[3]) ^ 2) end
local a = board(); exec("ok.VR hand right 0 20 130 80 0 0"); fs.sleep(.3); button("grip", 1); exec("ok.VR hand right 0 40 130 80 0 0"); fs.sleep(.3); button("grip", 0)
check(a[1] and apart(a, board()) < .1, "the grip pointed at nothing carries nothing")
exec("ok.VR hand right 0 20 130 0 0 0"); fs.sleep(.3); button("grip", 1); exec("ok.VR hand right 0 50 130 0 0 0"); fs.sleep(.3)
local b = board(); check(a[1] and math.abs(apart(a, b) - 30) < 1, "the grip carries the board with the hand", a[1] and apart(a, b))
exec("ok.VR hand left 0 20 130 0 0 0"); fs.sleep(.3); button("grip", 1, "left"); exec("ok.VR hand left 0 5 130 0 0 0"); fs.sleep(.4)
local c = board(); check(b[4] and math.abs(c[4] / b[4] - 1.5) < .05, "two hands apart make it wider", b[4] and (b[4] .. " -> " .. c[4]))
button("grip", 0, "left"); button("grip", 0); exec("ok.VR hand left 0 -20 130 80 0 0"); exec("ok.VR hand right 0 20 130 0 0 0")
button("menu", 1, "left"); button("menu", 0, "left"); fs.sleep(.4)

local kept = vr().settings or {}
button("menu", 1, "left"); fs.sleep(1); button("menu", 0, "left"); fs.sleep(.5); picture("settings")
local function word(id) return exec("ok.VR where " .. id):match("at (%-?%d+) (%-?%d+) of") end
local zh = { less = "-", more = "+" }
local x, y = word(zh.less); check(x, "the menu button held opens the settings")
if x then
  press(tonumber(x), tonumber(y)); local now = vr().settings
  check(math.abs(now.canvas - (kept.canvas - .1)) < .02 and exec("r.ScreenPercentage"):find(tostring(math.floor(now.canvas * 100 + .5)), 1, true), "the canvas is made smaller, and drawn so", kept.canvas .. " -> " .. now.canvas .. "; " .. exec("r.ScreenPercentage"):gsub("%s+", " "):sub(1, 60))
end
exec("ok.VR.Canvas " .. (kept.canvas or 1))
exec("ok.VR.Light 1"); fs.sleep(.3); check(exec("r.BloomQuality"):find('"0"', 1, true), "the light quality takes the glow away")
exec("ok.VR.Light 0"); fs.sleep(.3); check(not exec("r.BloomQuality"):find('"0"', 1, true), "and it comes back")
-- Sitting: eyes 110 cm above the room's floor become a standing person's.
exec("ok.VR stand 0 -300 0 90"); exec("ok.VR head 0 0 110 0 0 0"); exec("ok.VR.EyeHeight 160"); exec("ok.VR.Seated 1"); vr("recenter"); fs.sleep(.3)
local z = vr().head.at[3]; check(math.abs(z - 160) < .5, "sitting, the eyes are at the height set", z)
exec("ok.VR.Seated 0"); vr("recenter"); fs.sleep(.3); z = vr().head.at[3]; check(math.abs(z - 110) < .5, "standing, at their own", z)
exec("ok.VR.LeftHanded 1"); check(vr().settings.left_handed == true, "the main hand is changed")
for name, v in pairs { LeftHanded = kept.left_handed and 1 or 0, Light = kept.light and 1 or 0, Seated = kept.seated and 1 or 0, EyeHeight = kept.eye_height or 160 } do exec("ok.VR." .. name .. " " .. v) end
call("reader_stop", { lane = lane })
io.write(("%d checks, %d failed\n"):format(checks, failed))
os.exit(failed == 0 and 0 or 1)
