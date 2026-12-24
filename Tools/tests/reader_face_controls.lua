-- Which controls of the face pages load the character again?  Goal: none.
--
--   Tools\lua\lua.exe Tools\tests\reader_face_controls.lua [--sets classic,kk,kks] [--card <png>] [--lane faceui] [--out <report.md>]
--                                                          [--pages 痣,眉毛] [--reverse] [--low] [--half 1|2]
--                                                          [--material body,face] [--game <installation>]
--
-- Starts its own reader (stopped at the end). On every page of 臉, everything a mouse reaches (`ok.ReaderScreen places`) is
-- worked with the mouse inside the game (ui_mouse: the OS cursor is never moved): a slider is dragged, anything else clicked, the page scrolled down as it
-- goes; a grid's first tiles are picked. What the reader's log says decides:
--   load    "OK load3d card=": the model was loaded again -- a failure
--   looks   "OK looks shown": her materials or her head changed, the model stayed
--   live    her face was drawn again in the frame of the drag, or her shape moved: nothing is logged
-- Controls that open a file dialog or leave the page are named in the report as not worked, never counted as good.
-- --material: the Material Editor pages of her body or face instead (opened from 臉 › 全体, in kk or kks), each program of the skin too.
-- --low: as a PC with little memory (-OKLowMemory).
-- --reverse: with `ok.Looks 0` the kinds and switches load: the run is right only when some do.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
require("ok.reader").mouse_in_game()
local sets = ok.args.value(arg, "--sets", "classic,kk,kks")
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C050.png"))
local lane = ok.args.value(arg, "--lane", "faceui")
local out = ok.args.value(arg, "--out", "Saved/Reports/reader-face-controls.md")
local only = ok.args.value(arg, "--pages", "")
local material = ok.args.value(arg, "--material", "")
local half = ok.args.value(arg, "--half", "")  -- 1 or 2: the upper or the lower half of a long material page, for a run that fits one slot
local reverse, low = false, false
for _, a in ipairs(arg) do if a == "--reverse" then reverse = true elseif a == "--low" then low = true end end

local MCP = path.abs(ok.args.value(arg, "--mcp", "Tools/ok-game-mcp/target/release/ok-game-mcp.exe")):gsub("/", "\\")
-- A half-transparent blue square, for the overlays.
local overlay = path.abs("Saved/Reports/reader-face-overlay.png")
do
  local crcs = {}
  for n = 0, 255 do local c = n; for _ = 1, 8 do c = c & 1 == 1 and 0xEDB88320 ~ (c >> 1) or c >> 1 end crcs[n] = c end
  local function crc(s) local c = 0xFFFFFFFF; for i = 1, #s do c = crcs[(c ~ s:byte(i)) & 255] ~ (c >> 8) end return c ~ 0xFFFFFFFF end
  local function chunk(kind, data) return (">I4"):pack(#data) .. kind .. data .. (">I4"):pack(crc(kind .. data)) end
  local raw, side = {}, 256
  for _ = 1, side do raw[#raw + 1] = "\0" .. ("\40\80\220\128"):rep(side) end
  raw = table.concat(raw)
  local a, b, body = 1, 0, { "\x78\x01" }
  for i = 1, #raw do a = (a + raw:byte(i)) % 65521; b = (b + a) % 65521 end
  for i = 1, #raw, 65535 do local part = raw:sub(i, i + 65534); body[#body + 1] = ("<BI2I2"):pack(i + 65535 > #raw and 1 or 0, #part, ~#part & 0xFFFF) .. part end
  body[#body + 1] = (">I4"):pack(b << 16 | a)
  local f = assert(io.open(overlay, "wb"))
  f:write("\137PNG\r\n\26\n" .. chunk("IHDR", (">I4I4BBBBB"):pack(side, side, 8, 6, 0, 0, 0)) .. chunk("IDAT", table.concat(body)) .. chunk("IEND", "")); f:close()
end
local pid
local extra, game = low and { "-OKLowMemory" } or {}, ok.args.value(arg, "--game", "")
if game ~= "" then extra[#extra + 1] = "-GameRoot=" .. game end  -- this start only, not the reader's setting
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, json.encode(payload) }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command) return (call("ui_exec", { command = command }):gsub("\\r", ""):gsub("\\n", "\n")) end
local started = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900, extra = extra })
local log = started:match('"log"%s*:%s*"([^"]+)"')
pid = started:match('"pid"%s*:%s*(%d+)')
if not log then io.write("the reader did not start:\n" .. started .. "\n"); os.exit(1) end
log = log:gsub("\\\\", "/"); if not path.is_file(log) then log = path.abs(log) end
log = require("ok.reader").own(log, call)
io.write("log " .. log .. "\n")
-- Only what was written since: a long run's log is tens of megabytes.
local function size() local f = assert(io.open(log, "rb")); local n = f:seek("end"); f:close(); return n end
local function since(at) local f = assert(io.open(log, "rb")); f:seek("set", at); local s = f:read("a") or ""; f:close(); return s end

-- A file dialog holds the game until a person answers it; the others leave the page.
local DIALOG = { "%.export$", "匯出", "汇出", "导出", "導出", "選擇圖", "选择图", "浏览", "瀏覽", "載入貼圖", "载入贴图", "指派" }
-- Material Editor's page: what is put into a field before its 应用 is clicked (an unchanged value would show nothing).
local function other_value(field)
  if field:find("material.shader.", 1, true) then return "KKUSSalpha" end
  if field:find("material.queue.", 1, true) then return "3100" end
  if field:find("material.color.", 1, true) then return "0.9,0.3,0.4,1" end
  if field:find("material.float.", 1, true) then return "0.35" end
  if field:find("material.rename.", 1, true) then return "zz_other_name" end
end
local rows, failed, worked, skipped = {}, 0, 0, 0
-- Written after every page: a run cut short still says what it saw.
local function report()
  local f = assert(io.open(out, "wb"))
  f:write("# 讀卡器臉部頁面：每個控件會不會重新載入模型\n\n| 介面 | 頁 | 控件 | 操作 | 結果 |\n|---|---|---|---|---|\n")
  for _, r in ipairs(rows) do f:write("| " .. table.concat(r, " | ") .. " |\n") end
  f:close()
end
local function note(ui, page, name, act, result) rows[#rows + 1] = { ui, page, name, act, result } end
-- A number or a colour of the material page is on her at once (KKPreviewLiveMaterial.cpp); her looks, made again behind it, say in
-- "moved:" what they still had to put right -- nothing, when what was put on her was what an open makes.
local once = { shown = 0, late = 0, exact = 0, laid = 0, wrong = {}, waited = {} }
local function at_once(text)
  local most
  for n in text:gmatch("OK live body shown: edit=%d+ what=%a+ [^\r\n]*frames=(%d+)") do most = math.max(most or 0, tonumber(n)) end
  local moved = ""
  for names in text:gmatch("OK looks taken: [^\r\n]*moved:([^\r\n]*)") do moved = names end
  -- (Not at once: a setting of another kind, or one her program does not use -- then nothing of her moves.)
  if not most then
    if moved:find("%S") and text:find("OK live material:", 1, true) then once.waited[#once.waited + 1] = moved end
    return moved:find("%S") and ("; when her looks were made:" .. moved) or ""
  end
  once.shown = once.shown + 1; if most > 2 then once.late = once.late + 1 end
  if not moved:find("%S") then once.exact = once.exact + 1; return ("; at once, %d frames"):format(most) end
  -- A line's first colour: on the material at once, and an open lays it into the picture and leaves the material white. The two
  -- are some 7/255 apart at most, on the darkest of the line. A second colour over the first one is what must not be: this walk
  -- gives each control one, reader_material_colours.lua gives three in a row.
  if moved:find("^%s*_Color=[^>]*%->1,1,1,1%s*$") and text:find("OK looks taken: [^\r\n]*pictures:[^\r\n]*_MainTex[^\r\n]*moved:") then
    once.laid = once.laid + 1; return ("; at once, %d frames; then the colour went into the picture"):format(most)
  end
  once.wrong[#once.wrong + 1] = moved
  return ("; at once, %d frames; then put right:%s"):format(most, moved)
end
-- Waits until the change is on her (or 0.6 s pass without anything beginning), and says which way it went.
local function settle(at)
  local began = 0
  for i = 1, 300 do
    fs.sleep(0.1)
    local text = since(at)
    if text:find("OK load3d card=", 1, true) then
      if text:find("OK load3d result", 1, true) then return "load", text:match("OK looks: she is loaded instead ([^\r\n]+)") or text:match("OK load3d card=[^\r\n]+") end
      began = i
    elseif text:find("OK looks shown", 1, true) then return "looks", text:match("total=(%d+) ms") .. " ms" .. at_once(text)
    else
      -- What lies under Material Editor's textures is read by an open for looks too, in the background, and shows nothing.
      local opens, under = select(2, text:gsub("LOOKS open steps", "")), select(2, text:gsub("OK live face: what lies under", ""))
      -- So is what a reset on the material page goes back to.
      under = under + select(2, text:gsub("OK plain looks: made", ""))
      if text:find("written in", 1, true) or opens > under then if began == 0 then began = i end else began = 0 end
    end
    if began == 0 and i >= 6 then
      -- A write of the card that has not reached the log yet says so on the page.
      local state = exec("ok.ReaderScreen places __none__")
      if not state:find("busy=", 1, true) then error("the reader does not answer: a dialog, or it stopped") end
      if (tonumber(state:match("last tick ([%d%.]+) s ago")) or 0) > 5 then error("the reader's window is not drawn (minimized, or covered by a full-screen one): nothing can be put on her") end
      if state:find("busy=%- looks=0") then
        -- What finished between the log read above and this answer.
        if not since(at):find("OK looks shown", 1, true) and not since(at):find("OK load3d card=", 1, true) then return "live", "" end
      end
    end
    if began > 0 and i - began > 150 then return "stuck", (exec("ok.ReaderScreen places __none__"):match("busy=.*looks=[^\n]*") or "") end
  end
  return "stuck", ""
end
local function places(prefix)
  local list, seen = {}, {}
  for x, y, w, h, at, p in exec("ok.ReaderScreen places " .. prefix):gmatch("PLACE (%-?%d+) (%-?%d+) (%d+) (%d+)( ?=?[%-%.%d]*)  ([^\n]*)") do
    if p:sub(1, #prefix) == prefix and not seen[p] then seen[p] = true; list[#list + 1] = { x = tonumber(x), y = tonumber(y), w = tonumber(w), h = tonumber(h), path = p, at = tonumber((at:match("=(.+)"))) }; seen[p] = list[#list] end
  end
  return list, seen
end
-- Whether the brightness slider beside this saturation slider stands at 0.
local function dark(path)
  local own = path:match("([^›]+)%.reader%.props%.saturation$")
  for p, c in pairs(own and select(2, places("臉›")) or {}) do if p:find(own .. ".reader.props.value", 1, true) then return c.at == 0 end end
  return false
end
local function walk(ui)
  exec("ok.ReaderUI use " .. ui); fs.sleep(3)
  exec("ok.Looks " .. (reverse and 0 or 1))
  exec("ok.ReaderScreen category 臉"); fs.sleep(2)
  local loads = select(2, since(0):gsub("OK load3d card=", ""))
  local pages = {}
  for _, c in ipairs((places("臉›"))) do local name = c.path:match("^臉›(.+)$"); if not name:find("›", 1, true) then pages[#pages + 1] = name end end
  io.write(("== %s: %d pages: %s\n"):format(ui, #pages, table.concat(pages, ",")))
  if #pages == 0 then error("the reader does not answer, or shows no page of her face: " .. exec("ok.ReaderScreen places __none__"):sub(1, 200)) end
  if material ~= "" then pages = {}; for m in material:gmatch("[^,]+") do pages[#pages + 1] = m end end
  for _, page in ipairs(pages) do if only == "" or ("," .. only .. ","):find("," .. page .. ",", 1, true) then
    exec("ok.ReaderScreen sub " .. (material ~= "" and "全体" or page)); fs.sleep(1.5)
    -- (A page's group can be written another way than its button: 脸型, 臉型.)
    local prefix, done, tiles, before, lost = "臉›", {}, 0, worked, {}
    local stops = { 0, 0.25, 0.5, 0.75, 1 }
    if material ~= "" then
      -- What the page has without the editor is the ordinary walk's.
      for _, scroll in ipairs(stops) do exec("ok.ReaderScreen scroll " .. scroll); fs.sleep(0.3); for _, c in ipairs((places(prefix))) do done[c.path] = true end end
      exec("ok.ReaderScreen press 臉›全体›maker.face.material." .. page); fs.sleep(3)
      if page == "face" then
        -- Her face itself, not the first of its list.
        for i = 0, 40 do exec("ok.ReaderScreen set 臉›全体›material.active=" .. i); fs.sleep(0.7); if #places("臉›全体›material.renderer_state.cf_O_face.") > 0 then break end end
      end
      stops = {}; for i = 0, 40 do if half == "" or (half == "1") == (i <= 20) or i == 20 then stops[#stops + 1] = i / 40 end end
    end
    for _, scroll in ipairs(stops) do
      exec("ok.ReaderScreen scroll " .. scroll); fs.sleep(0.3)
      local again, last = true, ""
      while again do
        again = false
        local list, seen = places(prefix)
        -- After a change some pages are read again, and stand empty meanwhile.
        for _ = 1, last == "looks" and 20 or 0 do
          local left = #list > 0
          for _, c in ipairs(list) do left = left and not c.path:find("正在读取", 1, true) end
          if left then break end
          fs.sleep(0.5); list, seen = places(prefix)
        end
        for _, c in ipairs(list) do if not done[c.path] and c.path:find("›", #prefix + 1, true) then
          done[c.path] = true
          local group, name = c.path:match("^臉›(.-)›(.+)$")
          local slider = c.at ~= nil
          -- One tile of a grid stands for all of them (hundreds): three after each control that opens or changes one.
          local alike = 0
          for _, o in ipairs(list) do if o.w == c.w and o.h == c.h then alike = alike + 1 end end
          local tile = not slider and c.h >= 40 and c.w <= 160 and alike >= 4
          local dialog = false
          for _, d in ipairs(DIALOG) do dialog = dialog or name:find(d) ~= nil end
          -- With a file named, an overlay's import asks no dialog.
          if name:find("^ksox%.%d+%.import$") then dialog = not exec("ok.ReaderScreen set " .. prefix .. group .. "›ksox.import_path=" .. overlay):find("^%s*{?.-ok tab=") end
          local field = material ~= "" and name:match("^(.+)›应用$")
          if field then for _, o in ipairs(list) do if o.path:find(prefix .. group .. "›" .. field .. "›", 1, true) and other_value(o.path) then exec("ok.ReaderScreen set " .. o.path .. "=" .. other_value(o.path)) end end
          elseif name:find("^material%.rename.+%.apply$") or name:find("›material%.rename.+%.apply$") then exec("ok.ReaderScreen set " .. c.path:gsub("%.apply$", "") .. "=zz_other_name") end
          if name == "material.active" then -- another material of the page: not a setting
          elseif dialog then skipped = skipped + 1; note(ui, page, name, "-", "not worked: opens a file dialog")
          elseif seen[c.path .. "›Slider"] or name:find("Input") or name:find("%.value$") then -- a caption, or the number beside a slider (the slider is worked)
          elseif tile and tiles >= 3 then
          else
            if tile then tiles = tiles + 1 elseif not slider then tiles = 0 end
            -- The slider a reset is for, where it stands now.
            -- Where it is when it is pressed: a palette that closed above it, or a line of text less, moves the rows after the list
            -- was read, and the row below was pressed under this one's name (2026-12-23).
            local here = select(2, places(c.path))[c.path]
            for _ = 1, 12 do
              fs.sleep(0.1)
              local next_ = select(2, places(c.path))[c.path]
              if here and next_ and here.x == next_.x and here.y == next_.y then break end
              here = next_
            end
            if not here then lost[c.path] = (lost[c.path] or 0) + 1; done[c.path] = lost[c.path] > 2 or nil; again = true; break end
            c = here
            local own = c.path:match("^(.+)›重置$") or c.path:match("^(.+)%.reset$")
            own = own and (seen[own .. "›Slider"] or seen[own])
            local stood = own and own.at and select(2, places(own.path))[own.path]
            local at = size()
            if slider then call("ui_mouse", { action = "drag", x = c.x - c.w // 6, y = c.y, to_x = c.x + c.w // 5, to_y = c.y })
            else call("ui_mouse", { action = "click", x = c.x, y = c.y }) end
            local how, detail = settle(at)
            if slider then
              local now = select(2, places(c.path))[c.path]
              if now and now.at == c.at then
                -- The rows move up a line when the text above them gets shorter: once more, where it is now.
                call("ui_mouse", { action = "drag", x = now.x - now.w // 6, y = now.y, to_x = now.x + now.w // 5, to_y = now.y })
                how, detail = settle(at); now = select(2, places(c.path))[c.path]
              end
              -- A grey has no hue to turn.
              if now and now.at == c.at and c.path:find("props.hue", 1, true) then how, detail = "nothing loaded", "a grey"
              -- Nor a black (the colour's own brightness is 0) a saturation.
              elseif now and now.at == c.at and c.at == 0 and c.path:find("props.saturation", 1, true) and dark(c.path) then how, detail = "nothing loaded", "a black"
              elseif now and now.at == c.at then how, detail = "untouched", "the drag did not move it from " .. c.at end
            elseif how == "live" then
              how = "nothing loaded"
              -- A reset right after its slider was dragged has to move the slider back.
              local now = stood and select(2, places(own.path))[own.path]
              if now then if now.at ~= stood.at then how, detail = "live", ("%g → %g"):format(stood.at, now.at) else how, detail = "untouched", "the reset left it at " .. stood.at end end
            end
            worked = worked + 1; last = how
            if how == "load" or how == "stuck" or how == "untouched" then failed = failed + 1; io.write(("FAIL  %s › %s › %s: %s %s\n"):format(ui, page, name, how, (detail or ""):sub(1, 200))); io.flush() end
            note(ui, page, name, slider and "drag" or "click", how .. (detail ~= "" and (" (" .. detail:gsub("[\r\n|]", " "):sub(1, 160) .. ")") or ""))
            -- A click can open a grid under itself or build the page again: where things are is asked again.
            again = true; break
          end
        end end
      end
    end
    if worked == before then failed = failed + 1; io.write(("FAIL  %s › %s: no control was reached\n"):format(ui, page)) end
    io.write(("   %s %s: %d controls\n"):format(os.date("%H:%M:%S"), page, worked - before)); io.flush(); report()
  end end
  -- Whatever was put down to which control: the whole walk's own count.
  local now = select(2, since(0):gsub("OK load3d card=", ""))
  io.write(("%s  %s: the model was loaded %d times during the walk\n"):format(now == loads and "ok   " or "FAIL ", ui, now - loads))
  if now ~= loads then failed = failed + 1 end
end
local good, why = xpcall(function()
  -- A window that is covered or minimized answers nothing: a slot is not held for it.
  local since_start, loaded = os.time(), false
  while not loaded and os.time() - since_start < 120 do
    loaded = call("reader_call", { action = "load", path = card, timeout_s = 30 }):find('"card"', 1, true) ~= nil
    if not loaded then fs.sleep(0.5) end
  end
  if not loaded then error("the reader opened no card within two minutes: its window is covered or minimized, or it stopped") end
  for ui in sets:gmatch("[^,]+") do walk(ui) end
end, debug.traceback)
call("reader_stop", { pid = tonumber(pid) })  -- by its pid: another checkout's reader can have the same lane
report()
if material ~= "" then io.write(("%d of them on her at once (%d after more than 2 frames), %d of those exactly as an open has it, %d first colours an open lays into the picture; %d numbers or colours waited for an open\n"):format(once.shown, once.late, once.exact, once.laid, #once.waited)) end
io.write(("%d controls worked with the mouse, %d not worked, %d loaded the model or never finished; %s\n"):format(worked, skipped, failed, path.abs(out)))
if not good then io.write("the walk stopped: " .. tostring(why) .. "\n"); os.exit(1) end
-- Put on her at once and then changed again: for most of a second she showed what the card is not.
for _, names in ipairs(once.wrong) do failed = failed + 1; io.write("FAIL  put right after it was shown:" .. names .. "\n") end
if reverse then io.write("reverse: " .. failed .. " loads\n"); os.exit(failed > 0 and 0 or 1) end
os.exit(failed == 0 and worked > 0 and 0 or 1)
