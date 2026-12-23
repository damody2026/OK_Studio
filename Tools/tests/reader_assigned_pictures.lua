-- Is a picture assigned on the Material Editor page of her body hers, without loading her again, and still hers when her card is opened?
--
--   Tools\lua\lua.exe Tools\tests\reader_assigned_pictures.lua [--card <png>] [--lane pictures] [--ui kk] [--rows cf_m_body/liquidmask,cf_m_body/MainTex] [--reverse]
--   Tools\lua\lua.exe Tools\tests\reader_assigned_pictures.lua --page --ui classic|swiss
--
-- The page's own button opens Windows' file dialog, which reader_face_controls.lua does not press. Here `ok.MaterialEdit` sends what
-- the page sends once a file was chosen. Starts its own reader (stopped at the end), without a window and without the mouse. After
-- each picture `ok.LiveEdit diff` has to name it among what changed on her; then her card is opened in full, and every picture and
-- value of her face and body has to be as she was shown. --reverse: `ok.Looks 0`, she is loaded again, and the checks have to say so.
-- --page: classic and swiss have no Material Editor page, only the list of the card's pictures (材質貼圖) with a field for the file's
-- path. Each picture of her face and body there is assigned, scaled and cleared with the game's own mouse; none may load her.
-- A picture nothing of her is drawn with is said as such ("nothing drawn with it"), not counted as good.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C050.png"))
local lane, ui = ok.args.value(arg, "--lane", "pictures"), ok.args.value(arg, "--ui", "kk")
local rows = ok.args.value(arg, "--rows", "cf_m_body/liquidmask,cf_m_body/MainTex")
local reverse, by_page = false, false; for _, a in ipairs(arg) do reverse = reverse or a == "--reverse"; by_page = by_page or a == "--page" end
if by_page then require("ok.reader").mouse_in_game() end
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")

-- A picture that is another one upside down or mirrored: a slope downwards, two halves across.
local function picture(file, r, g, b, side)
  local crcs = {}
  for n = 0, 255 do local c = n; for _ = 1, 8 do c = c & 1 == 1 and 0xEDB88320 ~ (c >> 1) or c >> 1 end crcs[n] = c end
  local function crc(s) local c = 0xFFFFFFFF; for i = 1, #s do c = crcs[(c ~ s:byte(i)) & 255] ~ (c >> 8) end return c ~ 0xFFFFFFFF end
  local function chunk(kind, data) return (">I4"):pack(#data) .. kind .. data .. (">I4"):pack(crc(kind .. data)) end
  local raw = {}; side = side or 64
  for y = 0, side - 1 do local v = (g + y * 200 // side) % 256; raw[#raw + 1] = "\0" .. string.char(r, v, b, 255):rep(side // 2) .. string.char(255 - r, v, b, 255):rep(side - side // 2) end
  raw = table.concat(raw)
  local x, y = 1, 0
  for i = 1, #raw do x = (x + raw:byte(i)) % 65521; y = (y + x) % 65521 end
  local body = { "\x78\x01" }
  for i = 1, #raw, 65535 do local part = raw:sub(i, i + 65534); body[#body + 1] = ("<BI2I2"):pack(i + 65535 > #raw and 1 or 0, #part, ~#part & 0xFFFF) .. part end
  body = table.concat(body) .. (">I4"):pack(y << 16 | x)
  local f = assert(io.open(file, "wb"))
  f:write("\137PNG\r\n\26\n" .. chunk("IHDR", (">I4I4BBBBB"):pack(side, side, 8, 6, 0, 0, 0)) .. chunk("IDAT", body) .. chunk("IEND", "")); f:close()
end

local pid, log
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, json.encode(payload) }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command) return call("ui_exec", { command = command }) end
local function read(from) local f = assert(io.open(log, "rb")); f:seek("set", from or 0); local s = f:read("a"); f:close(); return s end
local function wait(from, patterns, seconds)
  local till = os.time() + seconds
  repeat local s = read(from); for _, p in ipairs(patterns) do if s:find(p) then fs.sleep(.2); return read(from), true end end; fs.sleep(.2) until os.time() > till
  return read(from), false
end
local failed, checks = 0, 0
local function check(good, what, detail)
  checks = checks + 1; if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and "  (" .. detail .. ")" or "")); io.flush()
end
local function diff()
  local at = #read(); exec("ok.LiveEdit diff")
  local s = wait(at, { "OK live edit diff: [^\n]*\n" }, 20)
  -- A picture of another size is told of in a line of its own.
  local others = {}; for one in s:gmatch("OK live edit picture: ([^\r\n]+)") do others[#others + 1] = one end
  return (s:match("OK live edit diff: ([^\r\n]+)") or "none") .. (#others > 0 and "; " .. table.concat(others, "; ") or "")
end
local function settle()
  for _ = 1, 60 do if exec("ok.ReaderScreen places __none__"):find("looks=0", 1, true) then break end fs.sleep(.5) end
  for _ = 1, 60 do if (read():match(".*OK progressive material replace count=%d+ pending=(%d+)") or "0") == "0" then break end fs.sleep(.5) end
end
-- What a change came to: she was loaded, her looks were taken, or nothing of her was read again.
local function outcome(from)
  -- (An edit can wait for what is being read behind her, so it is waited for longer than a click takes.)
  if not select(2, wait(from, { "OK card pictures: %d+ changes sent" }, 10)) then return "not sent" end
  local s = wait(from, { "OK card pictures: written", "OK card pictures: not written" }, 60)
  if not s:find("OK card pictures: written", 1, true) then return s:match("OK card pictures: (not written[^\r\n]*)") or "not written" end
  -- The log is written behind the game (a line in 14 ms with -FORCELOGFLUSH, four seconds behind an open): asked what the game says
  -- of itself, she was ready long before her line was there. Every taking says so, also one that changed nothing (parts=0).
  s = wait(from, { "OK looks shown: [^\r\n]*[\r\n]", "OK load3d card=" }, 60)
  if s:find("OK load3d card=", 1, true) then wait(from, { "OK load3d result" }, 120); return "loaded" end
  local parts, ms = s:match("OK looks shown: parts=(%d+)[^\r\n]*total=(%d+ ms)")
  local frames = s:match("OK live body shown: [^\r\n]*what=picture[^\r\n]*frames=(%d+)")
  return not parts and "stuck" or parts == "0" and "nothing" or "shown", (ms or "") .. (frames and ", on her after " .. frames .. " frames" or "")
end
-- The page of the card's pictures, worked with the game's own mouse.
local function page()
  local category = ui == "classic" and "材質貼圖" or "配件"; local prefix = category .. "›材質貼圖›"
  local function places()
    local list = {}
    for x, y, p in exec("ok.ReaderScreen places " .. prefix):gsub("\\r", ""):gsub("\\n", "\n"):gmatch("PLACE (%-?%d+) (%-?%d+) %d+ %d+ ?=?[%-%.%d]*  ([^\n]*)") do list[#list + 1] = { x = tonumber(x), y = tonumber(y), name = p:sub(#prefix + 1) } end
    return list
  end
  local function open() exec("ok.ReaderScreen category " .. category); fs.sleep(1); exec("ok.ReaderScreen sub 材質貼圖"); fs.sleep(1) end
  open()
  local rows
  for _ = 1, 40 do
    rows = {}
    for step = 0, 8 do exec("ok.ReaderScreen scroll " .. step / 40); fs.sleep(.2); for _, c in ipairs(places()) do local id = c.name:match("^(character .-)（"); if id and not rows[id] then rows[id] = true; rows[#rows + 1] = id end end end
    if #rows > 0 then break end fs.sleep(1)
  end
  io.write(("== %s: %d pictures of her face and body\n"):format(ui, #rows)); check(#rows > 0, "the page lists her pictures")
  -- The button of a row: the first of its name under the row's caption.
  local function button(row, name)
    -- (The list is read again after each change, and the page is empty meanwhile.)
    for try = 0, 90 do
      local step = try % 13
      exec("ok.ReaderScreen scroll " .. step / 40); fs.sleep(.3)
      local under
      for _, c in ipairs(places()) do
        if c.name:sub(1, #row) == row and c.name:sub(#row + 1):find("^（") then under = c.y elseif under and c.y > under and c.name:find(name, 1, true) then
          -- Where it stays: a page still being laid out moves its rows.
          fs.sleep(.4); for _, d in ipairs(places()) do if d.name == c.name and d.x == c.x and d.y == c.y then return c end end
          break
        end
      end
    end
  end
  local file = path.abs("Saved/Reports") .. "/assigned-" .. lane .. "-page.png"; picture(file, 110, 160, 120)
  local worked, unseen = 0, {}
  for _, row in ipairs(rows) do for _, act in ipairs { "指派", "套用偏移", "清除" } do
    if act == "指派" then exec("ok.ReaderScreen set " .. prefix .. "Input=" .. file) end
    if act == "套用偏移" then
      local b = button(row, act); local boxes = {}
      for _, c in ipairs(b and places() or {}) do if c.y == b.y and c.name:find("Input", 1, true) then boxes[#boxes + 1] = c end end
      for i, c in ipairs(boxes) do exec("ok.ReaderScreen set " .. prefix .. c.name .. "=" .. (i <= 2 and "0" or "2")) end
    end
    local b = button(row, act); local from = #read()
    if b then call("ui_mouse", { action = "click", x = b.x, y = b.y }) end
    local how, ms = "no button"; if b then how, ms = outcome(from) end
    if how == "not sent" then b = button(row, act); if b then call("ui_mouse", { action = "click", x = b.x, y = b.y }); how, ms = outcome(from) end end
    worked = worked + (b and 1 or 0); if how == "nothing" then unseen[#unseen + 1] = row .. " " .. act end
    if how ~= "nothing" then check(how == "shown", row .. " " .. act, ms or how) else io.write("      " .. row .. " " .. act .. ": in the card, nothing of her changed\n") end
    settle()
  end end
  io.write(("%d buttons worked with the mouse, %d of them changed only the card\n"):format(worked, #unseen))
end
local fine, why = xpcall(function()
  local started = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900,
    extra = { "-RenderOffScreen", "-FORCELOGFLUSH" } })
  local at = started:match('"log"%s*:%s*"([^"]+)"'); pid = started:match('"pid"%s*:%s*(%d+)')
  if not at then error("the reader did not start:\n" .. started) end
  log = require("ok.reader").own(at:gsub("\\\\", "/"), call); io.write("log " .. log .. "\n")
  assert(select(2, wait(0, { "OK load3d result ok=1" }, 180)), "she was not loaded")
  exec("ok.ReaderUI use " .. ui); fs.sleep(2); exec("ok.Looks " .. (reverse and 0 or 1))
  for _ = 1, 60 do local from = #read(); exec("ok.MaterialEdit list"); if (wait(from, { "OK material edit: [^\r\n]+[\r\n]" }, 30)):find("OK material edit: %d+ rows") then break end fs.sleep(1) end
  settle()
  exec("ok.LiveEdit keep"); fs.sleep(1)
  local first = diff(); check(first:find("max_error=0 ", 1, true) and first:find("unmatched=0 ", 1, true), "nothing changed, nothing named", first:sub(1, 160))
  local dir, n = path.abs("Saved/Reports"), 0
  if by_page then page() end
  for material, property in (by_page and "" or rows):gmatch("([^/,]+)/([^,]+)") do
    n = n + 1
    local file = ("%s/assigned-%s-%d.png"):format(dir, lane, n); picture(file, 60 + 50 * n, 200 - 40 * n, 120)
    exec("ok.LiveEdit keep"); fs.sleep(1)
    local from = #read(); exec(("ok.MaterialEdit texture|%s|%s|0|%s"):format(material, property, file))
    local s = wait(from, { "OK looks shown: [^\r\n]*[\r\n]", "OK load3d card=", "OK material edit: no such row" }, 60)
    local loaded = s:find("OK load3d card=", 1, true) ~= nil
    check(s:find("OK material edit: sent %s*[\r\n]") ~= nil, material .. " " .. property .. ": sent")
    check(not loaded and s:find("OK looks shown", 1, true) ~= nil, material .. " " .. property .. ": on her without loading her again", loaded and "loaded" or (s:match("total=(%d+ ms)") or "not shown"))
    if loaded then wait(from, { "OK load3d result" }, 120) end
    -- (Kept while the picture put on ahead is on her, if it was: what her looks bring then may differ in nothing.)
    local ahead = s:match("OK live picture: [^\r\n]*")
    if ahead then io.write("      " .. ahead .. "; frames=" .. (s:match("OK live body shown: [^\r\n]*what=picture[^\r\n]*frames=(%d+)") or "?") .. "\n") end
    settle()
    local now = diff()
    local there = now:lower():find("/_" .. property:lower(), 1, true) ~= nil
    -- An open does not read a card's `_liquidmask` for her body (extract.rs ME_BODY_SLOTS): said, not hidden.
    if not there and property == "liquidmask" then io.write("GAP   " .. material .. " " .. property .. ": in the card, and nothing of her is drawn with it (an open does not read it either)\n")
    else check(there, material .. " " .. property .. ": her material has another picture there", now:sub(1, 300)) end
  end
  -- What is put on ahead is what an open makes of the file: kept while it is all there is, compared when her looks have come.
  for _, side in ipairs(by_page and {} or { 64, 1024, 2048 }) do
    local file = ("%s/assigned-%s-%dpx.png"):format(dir, lane, side); picture(file, 200, 150, 90 + side // 64, side)
    exec("ok.LiveEdit keep"); fs.sleep(1)
    local from = #read(); exec("ok.MaterialEdit texture|cf_m_body|MainTex|0|" .. file); fs.sleep(side > 1000 and .3 or .15); exec("ok.LiveEdit keep")
    local s = wait(from, { "OK looks shown: [^\r\n]*[\r\n]", "OK load3d card=" }, 60)
    local put, kept, taken = s:find("OK live picture: ", 1, true), s:find("OK live edit keep: ok=1", 1, true), s:find("OK looks taken", 1, true)
    local frames = tonumber(s:match("what=picture[^\r\n]*frames=(%d+)") or "")
    check(put ~= nil and frames ~= nil, side .. " px: on her ahead of her looks", (s:match("OK live picture: ([^\r\n]*)") or "no") .. "; frames=" .. tostring(frames))
    if put and kept and taken and put < kept and kept < taken then settle(); local now = diff(); check(now:find("max_error=0 ", 1, true) and now:find("unmatched=0 ", 1, true) and now:find("values=0 of", 1, true), side .. " px: the same as her looks bring", now:sub(1, 200))
    else io.write("      " .. side .. " px: not caught between the two\n"); settle() end
  end
  exec("ok.LiveEdit keep"); local from = #read(); exec("ok.LiveEdit reopen")
  check(select(2, wait(from, { "OK live edit reopen: done" }, 120)), "her card opens in full"); fs.sleep(1)
  wait(from, { "OK plain looks: ready[^\r\n]*[\r\n]", "OK plain looks: none[^\r\n]*[\r\n]" }, 15); settle()
  local again = diff()
  check(again:find("max_error=0 ", 1, true) and again:find("values=0 of", 1, true) and again:find("unmatched=0 ", 1, true), "opened in full she looks the same: every picture and value", again:sub(1, 300))
end, debug.traceback)
if not fine then check(false, "ran to its end", why) end
if pid then call("reader_stop", { pid = tonumber(pid) }) end
if reverse then io.write(("reverse: %d of %d checks failed\n"):format(failed, checks)); os.exit(failed > 0 and 0 or 1) end
io.write(("%d checks, %d failed\n"):format(checks, failed)); os.exit(failed == 0 and 0 or 1)
