-- The body pages by hand: on every page a slider, a colour, a tile and a button, each with the mouse inside the game (ui_mouse: the OS cursor is never moved). No load, no bar.
--
--   Tools\lua\lua.exe Tools\tests\reader_body_mouse.lua [--card <png>] [--sets kk,kks,classic] [--pages 體毛,指甲]
--                                                       [--lane bodymouse] [--out <report.md>] [--reverse] [--keep]
--
-- Starts its own reader (stopped at the end). What the mouse reaches and where it is comes from `ok.ReaderScreen places`, the
-- colour window's square from `ok.ReaderScreen colourwindow`; the mouse is ui_mouse (through Slate). A thing worked is right when
-- the reader took it ("OK live body shown", "OK live edit: N values saved"), nothing was loaded ("OK load3d card=") and no
-- bar was up at any look taken meanwhile. A page without one of the four says "-" in the report; it is not counted as good.
-- --reverse: with `ok.LiveBody.Off 1` and `ok.Looks 0` the skin's controls load as they used to: the run is right only when some do.
-- `reader_body_sweep.lua` goes through every control of these pages, without the mouse.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
require("ok.reader").takes_the_mouse(arg)
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C033.png"))
local sets, lane = ok.args.value(arg, "--sets", "kk,kks,classic"), ok.args.value(arg, "--lane", "bodymouse")
local out, only = ok.args.value(arg, "--out", "Saved/Reports/reader-body-mouse.md"), ok.args.value(arg, "--pages", "")
local reverse, keep = false, false
for _, a in ipairs(arg) do if a == "--reverse" then reverse = true elseif a == "--keep" then keep = true end end

local MCP = path.abs(ok.args.value(arg, "--mcp", "Tools/ok-game-mcp/target/release/ok-game-mcp.exe")):gsub("/", "\\")
local pid
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, json.encode(payload) }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command) return (call("ui_exec", { command = command }):gsub("\\r", ""):gsub("\\n", "\n")) end
local started = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900 })
local log = started:match('"log"%s*:%s*"([^"]+)"')
pid = started:match('"pid"%s*:%s*(%d+)')
if not log then io.write("the reader did not start:\n" .. started .. "\n"); os.exit(1) end
log = log:gsub("\\\\", "/"); if not path.is_file(log) then log = path.abs(log) end
log = require("ok.reader").own(log, call)
io.write("log " .. log .. "\n")
local function size() local f = assert(io.open(log, "rb")); local n = f:seek("end"); f:close(); return n end
local function since(at) local f = assert(io.open(log, "rb")); f:seek("set", at); local s = f:read("a") or ""; f:close(); return s end

local rows, failed, worked = {}, 0, 0
local last_group
local function places(filter)
  local list, text = {}, exec("ok.ReaderScreen places " .. filter)
  for x, y, w, h, at, p in text:gmatch("PLACE (%-?%d+) (%-?%d+) (%d+) (%d+)( ?=?[%-%.%d]*)  ([^\n]*)") do
    list[#list + 1] = { x = tonumber(x), y = tonumber(y), w = tonumber(w), h = tonumber(h), path = p, at = tonumber((at:match("=(.+)"))) }
  end
  return list, text
end
local function slides(c, on)
  return call("ui_mouse", { action = "drag", x = c.x - c.w // 6, y = c.y, to_x = c.x + (on or c.w // 5), to_y = c.y })
end

-- A bar that is up before anything is worked is the page's own (its lists are read the first time): waited for, and said.
local function idle(what)
  local bar
  for _ = 1, 150 do
    local busy = exec("ok.ReaderScreen places __none__"):match("busy=(%S+)")
    if not busy or busy == "-" then break end
    bar = busy; fs.sleep(.2)
  end
  if bar then io.write(("      %s: \"%s\" was up before anything was worked\n"):format(what, bar)) end
end
-- Works `act` and says what the reader did of it.
local function work(ui, page, kind, name, act, moved)
  local at, bar, how = size(), nil, nil
  act()
  for i = 1, 60 do
    local state = exec("ok.ReaderScreen places __none__")
    -- (OKBusyProgress.h: what is done within half a second shows no bar.)
    local busy, seconds = state:match("busy=(%S+) ([%d.]+)s")
    if busy and tonumber(seconds) >= .5 then bar = ("%s %s s"):format(busy, seconds) end
    local text = since(at)
    if text:find("OK load3d card=", 1, true) then
      how = "load"
      if text:find("OK load3d result", 1, true) then break end
    elseif text:find("OK live body shown", 1, true) or text:match("OK live edit: %d+ values saved") or text:find("OK live face shown", 1, true) or text:find("OK looks shown", 1, true) then
      how = "live"
      if i >= 4 then break end
    elseif i >= 25 then break end
    fs.sleep(.1)
  end
  -- A shape is moved in the frame itself and says nothing: its slider stands elsewhere.
  how = how or (moved and moved() and "live" or "nothing")
  worked = worked + 1
  local good = how == "live" and not bar
  if not good then failed = failed + 1; io.write(("FAIL  %s › %s › %s %s: %s%s\n"):format(ui, page, kind, name, how, bar and ", bar " .. bar or "")); io.flush() end
  rows[#rows + 1] = { ui, page, kind, name, how .. (bar and " (bar " .. bar .. ")" or "") }
  return good
end

-- The parts of a control's path (a Lua set works on bytes, and the sign is three of them).
local function parts(p)
  local list, from = {}, 1
  while true do
    local a, b = p:find("›", from, true)
    list[#list + 1] = p:sub(from, (a or 0) - 1)
    if not a then return list end
    from = b + 1
  end
end
local BUTTONS = { "%.reset$" }
for _, id in ipairs { "appearance.random", "ctl.reset", "hair.underhair_to_hair_eyebrow", "hair.use_eyebrow_color", "hair.use_hair_color" } do
  for _, text in ipairs(require("ok.reader").texts("reader." .. id)) do BUTTONS[#BUTTONS + 1] = (text:gsub("%p", "%%%0")) end
end
local function short(p) local all = parts(p) return all[1] == "身子" and #all > 2 and table.concat(all, "›", 3) or p end
local function page_walk(ui, page)
  local have = {}
  idle(ui .. " › " .. page)
  local function look(want)
    for _, scroll in ipairs { 0, .25, .5, .75, 1 } do
      exec("ok.ReaderScreen scroll " .. scroll); fs.sleep(.15)
      local list = places("")
      for _, c in ipairs(list) do if want(c, list) then return c, list end end
    end
  end
  -- (A page that takes a while to come leaves the last one's controls up. Its group can be written another way than its tab.)
  local function group() for _, c in ipairs(places("身子›")) do local all = parts(c.path) if #all > 2 then return all[2] end end end
  for _ = 1, 40 do local now = group() if now and now ~= last_group then break end fs.sleep(.25) end
  last_group = group()
  local function on_page(c) local all = parts(c.path) return all[1] == "身子" and #all > 2 and all[2] == last_group end
  local function stands(p) for _, c in ipairs(places(p)) do if c.path == p then return c.at end end end

  local slider = look(function(c) return on_page(c) and c.at and c.w >= 60 and not c.path:find("hsv", 1, true) end)
  if slider then have.slider = work(ui, page, "slider", short(slider.path), function() slides(slider) end, function() return stands(slider.path) ~= slider.at end) or false end

  -- A colour: its swatch opens a window with a square (kk, kks) or three sliders under the row (classic).
  local colour = look(function(c) return on_page(c) and (c.path:find("%.palette$") or c.path:find("color_picker.", 1, true)) end)
  if colour then
    call("ui_mouse", { action = "click", x = colour.x, y = colour.y }); fs.sleep(.8)
    local function square() return exec("ok.ReaderScreen colourwindow"):match("SQUARE (%-?%d+) (%-?%d+) (%d+) (%d+)") end
    local x, y, w, h = square()
    if not x and colour.path:find("%.palette$") then
      -- The page was laid out anew under the mouse: where it is now.
      for _, c in ipairs(places(colour.path)) do if c.path == colour.path then colour = c end end
      call("ui_mouse", { action = "click", x = colour.x, y = colour.y }); fs.sleep(1)
      x, y, w, h = square()
    end
    if x then
      x, y, w, h = tonumber(x), tonumber(y), tonumber(w), tonumber(h)
      have.colour = work(ui, page, "colour", short(colour.path), function()
        call("ui_mouse", { action = "drag", x = x - w // 4, y = y - h // 4, to_x = x - w // 8, to_y = y - h // 3 })
      end) or false
    else
      -- (Opened under the row, it can be below the view. Not the hue: a white has none to change.)
      local hue = look(function(c) return c.at and (c.path:find("%.hsv%.1") or c.path:find("彩度", 1, true)) end)
      if hue then have.colour = work(ui, page, "colour", short(colour.path), function() slides(hue) end) or false
      else have.colour = false; failed = failed + 1; io.write(("FAIL  %s › %s › colour %s: nothing opened\n"):format(ui, page, short(colour.path))) end
    end
  end

  -- A tile; where the kinds are folded the row is clicked first.
  local function is_tile(c) return c.path:find(" · ", 1, true) and not c.path:find("▶", 1, true) and c.h >= 40 end
  local tile = look(is_tile)
  if not tile then
    local row = look(function(c) return on_page(c) and c.path:find("maker%.[%w_]+%.[%w_]+$") and not c.path:find("material", 1, true) end)
    if row then
      call("ui_mouse", { action = "click", x = row.x, y = row.y })
      for _ = 1, 40 do
        for _, c in ipairs(places(" · ")) do if is_tile(c) then tile = c; break end end
        if tile then break end
        fs.sleep(.25)
      end
      if not tile then tile = look(is_tile) end
    end
  end
  if tile then have.tile = work(ui, page, "tile", short(tile.path), function() call("ui_mouse", { action = "click", x = tile.x, y = tile.y }) end) or false end

  for _, name in ipairs(BUTTONS) do
    local button = look(function(c) return not c.at and c.path:find("身子›", 1, true) == 1 and c.path:find(name) and not c.path:find("%.value$") end)
    if button then
      -- A slider's own reset: that slider is moved first, and has to go back.
      local own = button.path:match("^(.+)›重置$") or button.path:match("^(.+)%.reset$")
      local bar
      for _, c in ipairs(own and places(own) or {}) do if c.at and (c.path == own or c.path == own .. "›Slider") then bar = c end end
      if bar then slides(bar, bar.w // 3); fs.sleep(.8) end
      local stood = bar and stands(bar.path)
      have.button = work(ui, page, "button", short(button.path), function() call("ui_mouse", { action = "click", x = button.x, y = button.y }) end,
        bar and function() return stands(bar.path) ~= stood end) or false
      break
    end
  end
  -- The overlay page has none of these: a picture is put on her skin and taken off again (with a file named no dialog comes).
  local import = look(function(c) return c.path:find("ksox%.1%.import$") end)
  if import then
    local file = path.abs("Saved/Reports/reader-body-overlay.png")
    require("ok.image").new(256, 256, "RGBA", { 40, 80, 220, 128 }):save(file)
    exec("ok.ReaderScreen set " .. import.path:gsub("ksox%.1%.import$", "ksox.import_path") .. "=" .. file); fs.sleep(.5)
    for _, name in ipairs { "ksox%.1%.import$", "ksox%.1%.clear$" } do
      -- (The page is laid out again after the import.)
      local c
      for _ = 1, 20 do c = look(function(o) return o.path:find(name) end) if c then break end fs.sleep(.5) end
      if not c then failed = failed + 1; io.write(("FAIL  %s › %s › %s is not on the page\n"):format(ui, page, name)) end
      local good = c and work(ui, page, "button", short(c.path), function() call("ui_mouse", { action = "click", x = c.x, y = c.y }) end)
      have.button = (have.button ~= false and good) or false
      fs.sleep(1)
    end
  end
  local said = {}
  for _, kind in ipairs { "slider", "colour", "tile", "button" } do said[#said + 1] = kind .. "=" .. (have[kind] == nil and "-" or have[kind] and "ok" or "FAIL") end
  io.write(("   %s %s › %s: %s\n"):format(os.date("%H:%M:%S"), ui, page, table.concat(said, " "))); io.flush()
end

local good, why = xpcall(function()
  local loaded = ""
  for _ = 1, 240 do loaded = call("reader_call", { action = "load", path = card }); if loaded:find('"card"', 1, true) then break end fs.sleep(.5) end
  assert(loaded:find('"card"', 1, true), "the card did not open")
  if reverse then exec("ok.LiveBody.Off 1") exec("ok.Looks 0") end
  for ui in sets:gmatch("[^,]+") do
    exec("ok.ReaderUI use " .. ui); fs.sleep(3)
    exec("ok.ReaderScreen category 身子"); fs.sleep(2)
    local loads, pages = select(2, since(0):gsub("OK load3d card=", "")), {}
    -- (all of them, the one that is up and those scrolled out of the row as well)
    for line in exec("ok.ReaderScreen controls 身子›"):gmatch("[^\n]+") do
      local all = parts((line:gsub("  %[.*$", ""):gsub("\"?,?%s*$", "")))
      local name = #all == 2 and all[1]:sub(-#"身子") == "身子" and all[2]
      if name and not pages[name] then pages[name] = true; pages[#pages + 1] = name end
    end
    assert(#pages > 0, ui .. ": no pages")
    io.write(("== %s: %d pages: %s\n"):format(ui, #pages, table.concat(pages, ",")))
    for _, page in ipairs(pages) do if only == "" or ("," .. only .. ","):find("," .. page .. ",", 1, true) then
      local turned = exec("ok.ReaderScreen sub " .. page); fs.sleep(1.5)
      if not turned:find("ok tab=", 1, true) then
        -- (A page whose tab is written another way than its name.)
        for _, c in ipairs(places("身子›" .. page)) do if c.path == "身子›" .. page then call("ui_mouse", { action = "click", x = c.x, y = c.y }); fs.sleep(1.5) break end end
      end
      page_walk(ui, page)
    end end
    local now = select(2, since(0):gsub("OK load3d card=", ""))
    if now ~= loads then failed = failed + 1 end
    io.write(("%s  %s: %d pages, the model was loaded %d times\n"):format(now == loads and "ok   " or "FAIL ", ui, #pages, now - loads)); io.flush()
  end
end, debug.traceback)
if not keep then call("reader_stop", { lane = lane }) end
local f = assert(io.open(out, "wb"))
f:write("# 讀卡器身體頁面：真實滑鼠\n\n| 介面 | 頁 | 種類 | 控件 | 結果 |\n|---|---|---|---|---|\n")
for _, r in ipairs(rows) do f:write("| " .. table.concat(r, " | ") .. " |\n") end
f:close()
io.write(("%d things worked with the mouse, %d failed; %s\n"):format(worked, failed, path.abs(out)))
if not good then io.write("the walk stopped: " .. tostring(why) .. "\n"); os.exit(1) end
if reverse then io.write("reverse: " .. failed .. " failed\n"); os.exit(failed > 0 and 0 or 1) end
os.exit(failed == 0 and worked > 0 and 0 or 1)
