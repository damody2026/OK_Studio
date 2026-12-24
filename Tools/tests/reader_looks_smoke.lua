-- Does picking a kind (or a preset, a switch) of her face or body in the card reader change only how she looks?
--
--   Tools\lua\lua.exe Tools\tests\reader_looks_smoke.lua --card <png> [--ui kk] [--lane looks] [--only eyeshadow,mole,switches] [--reverse] [--keep] [--low] [--game <installation>]
--
-- Starts its own reader (stopped at the end, by its lane). Every kind of the face and body pages is picked as the grid picks
-- it, then the switches and the copy of one eye to the other. Read from the reader's log:
--   * no load ran ("OK load3d card=" never appears) and the looks were shown ("OK looks shown");
--   * at the end the working card is opened in full, and every picture and value her head and body are drawn with is the same.
--     That comparison is asked to tell two looks apart first, or its 0 would mean nothing.
--   * what changed was put into materials she is drawn with (on 2026-12-23 picks made while her shaders were still being compiled
--     changed the card and nothing on the screen, and only the log line "materials=0" said so).
-- The head is another mesh: its parts are put on her ("OK head taken"), and the picks after it act on the new head.
-- --only blend: her body and her face drawn by programs that blend otherwise, set on the Material Editor page (kk). A body cut under
-- her top is drawn masked whatever its program, so this start leaves her whole (OK_NO_BODY_COVER).
-- --only copy: her body's material copied, the copy taken off, copied again (the page's own buttons): one more surface each time.
-- --only resets: the card's own rows of her Material Editor page taken off one by one, a picture put on and off, her renderers' settings:
-- each on her within two frames, with nothing for her looks made behind it to put right.
-- --only values: numbers of her body's and face's material pages set one right after the other, each while the looks of the ones
-- before are still being made: every one is on her at once and stays, and at the end she is the card opened in full.
-- --from-work: she is changed and opened in full once before the test starts. An OK card is shown from its own pack and opened
-- again from the installation, whose body can be another with another program (klara.png): what differs then is not the picks'.
-- --low: as a PC with little memory (-OKLowMemory: textures at 512, their copy in memory let go once uploaded).
-- --reverse: with `ok.Looks 0` every setting loads the model (with --only values: a number is taken and not shown, `ok.LiveBody.Hold 1`):
-- the run is right only when checks FAIL.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C050.png"))
local ui, lane, only = ok.args.value(arg, "--ui", "kk"), ok.args.value(arg, "--lane", "looks"), ok.args.value(arg, "--only", "")
local reverse, keep, low, from_work = false, false, false, false
for _, a in ipairs(arg) do if a == "--reverse" then reverse = true elseif a == "--keep" then keep = true elseif a == "--low" then low = true elseif a == "--from-work" then from_work = true end end

local TARGETS = { "eyeshadow", "cheek", "lip", "facepaint0", "facepaint_layout0", "mole", "mole_layout", "lipline", "nose", "face_detail",
  "eyebrow", "eyeline_up", "eyeline_down", "eye_white", "eye_hi_up", "eye_hi_down", "pupil0", "gradation1", "body_detail", "sunburn",
  "nipple", "underhair", "bodypaint0", "bodypaint_layout0", "head", "eyebrow", "lip", "pupil0", "head" }
if reverse then TARGETS = { "eyeshadow", "head" } end
if only ~= "" then TARGETS = {}; for t in only:gmatch("[^,]+") do if t ~= "switches" and t ~= "blend" and t ~= "copy" and t ~= "values" and t ~= "resets" then TARGETS[#TARGETS + 1] = t end end end
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local pid  -- the reader's: said to every call, which otherwise looks for the game first (four seconds each)
local extra, game = low and { "-OKLowMemory" } or {}, ok.args.value(arg, "--game", "")
if game ~= "" then extra[#extra + 1] = "-GameRoot=" .. game end  -- this start only, not the reader's setting
local function call(tool, payload) local r = proc.run({ MCP, "call", tool, json.encode(payload) }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil }); return (r.stdout or "") .. (r.stderr or "") end
local function exec(command) return call("ui_exec", { command = command }) end
local failed, checks = 0, 0
local function check(good, what, detail)
  checks = checks + 1; if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and ("  (" .. detail .. ")") or "")); io.flush()
end
local started = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900, extra = extra, env = only == "blend" and { OK_NO_BODY_COVER = "1" } or nil })
local log = started:match('"log"%s*:%s*"([^"]+)"')
pid = started:match('"pid"%s*:%s*(%d+)')
if not log then io.write("the reader did not start:\n" .. started .. "\n"); os.exit(1) end
log = log:gsub("\\\\", "/"); if not path.is_file(log) then log = path.abs(log) end
log = require("ok.reader").own(log, call)
io.write("log " .. log .. "\n")
local function read() local f = assert(io.open(log, "rb"), log); local s = f:read("a"); f:close(); return s end
local function wait_for(from, patterns, seconds)
  for _ = 1, seconds * 10 do
    local s = read():sub(from + 1)
    for _, p in ipairs(patterns) do if s:find(p) then return s, p end end
    fs.sleep(0.1)
  end
  return read():sub(from + 1)
end
-- One change: `ask` starts it; it must end in shown looks, or on her face itself (OKGalleryLiveEdit.cpp TryLivePick, the
-- kinds a frame or two can show), without a load.
local function change(name, ask)
  local at = #read()
  local answer = ask()
  local text, how = wait_for(at, { "OK looks shown: [^\n]*\n", "%(%d+ kinds, snapshot[^\n]*\n", "OK load3d card=" }, 30)
  check(how and how ~= "OK load3d card=" and not text:find("OK load3d card=", 1, true), name .. ": no load",
    text:match("OK looks shown: ([^\r\n]+)") or text:match("OK live face shown: ([^\r\n]+)") or text:match("OK looks: she is loaded instead ([^\r\n]+)") or text:match("OK appearance apply timings ([^\r\n]+)") or "nothing in the log")
  for parts, materials in text:gmatch("OK looks taken: parts=(%d+) materials=(%d+)") do
    check(parts == "0" or materials ~= "0", name .. ": her materials changed", "parts=" .. parts .. " materials=" .. materials)
  end
  if name == "head" then check(text:find("OK head taken:", 1, true) ~= nil or reverse, "head: put on her", text:match("OK head taken: ([^\r\n]+)") or "not taken")
    exec("ok.ReaderScreen camera face"); fs.sleep(1); io.write("      picture " .. (call("ui_screenshot", { ui = false }):match('[A-Za-z]:[^"%c]+%.png') or "none") .. "\n") end
  if text:find("OK load3d card=", 1, true) then wait_for(at, { "OK load3d result" }, 60) end
end
local function run()
  local loaded = ""
  for _ = 1, 240 do
    loaded = call("reader_call", { action = "load", path = card })
    if loaded:find('"card"', 1, true) then break end
    fs.sleep(0.5)
  end
  check(loaded:find('"card"', 1, true) ~= nil, "the card opens")
  if low then check(read():find("low-memory mode on", 1, true) ~= nil, "it runs as a PC with little memory", read():match("[^\r\n]*[Ll]ow%-memory[^\r\n]*")) end
  exec("ok.ReaderUI use " .. ui); fs.sleep(2)
  exec("ok.Looks " .. (reverse and 0 or 1))
  if reverse and (only == "values" or only == "resets") then exec("ok.Looks 1"); exec("ok.LiveBody.Hold 1") end  -- taken and not shown
  if from_work then
    local key = call("reader_call", { action = "catalog", target = "mole", limit = 3 }):match('"key"%s*:%s*"([^"]+)"')
    change("mole (before the test)", function() return call("reader_call", { action = "appearance", target = "mole", item = key }) end)
    fs.sleep(2); local at = #read(); exec("ok.LiveEdit reopen")
    local _, opened = wait_for(at, { "OK live edit reopen: done" }, 120)
    check(opened ~= nil, "she is opened from her working card"); fs.sleep(2)
  end
  exec("ok.LiveEdit keep")
  local last = {}
  for _, target in ipairs(TARGETS) do
    local keys, page = {}, call("reader_call", { action = "catalog", target = target, limit = 12 })
    for key in page:gmatch('"key"%s*:%s*"([^"]+)"') do keys[#keys + 1] = key end
    local current = page:match('"current_item"%s*:%s*"([^"]*)"')
    local item = keys[math.min(#keys, 3)]
    if item == current or item == last[target] then item = keys[1] end
    last[target] = item
    if not item then check(false, target .. ": has items", page:sub(1, 200))
    else change(target, function() return call("reader_call", { action = "appearance", target = target, item = item }) end) end
  end
  if reverse and only ~= "values" and only ~= "resets" then return end
  if only == "" or only:find("switches", 1, true) then
    for _, e in ipairs { { "face.doubleTooth", true }, { "face.foregroundEyebrow", 1 }, { "face.foregroundEyes", 1 } } do
      change(e[1], function()
        call("reader_call", { action = "set", edits = { { key = e[1], value = e[2] } } })
        return call("reader_call", { action = "apply" })
      end)
    end
    change("eye_copy", function() return call("reader_call", { action = "ops", ops = { { op = "eye_copy", from = 0 } } }) end)
  end
  if only == "blend" then
    exec("ok.ReaderScreen category 臉"); fs.sleep(2); exec("ok.ReaderScreen sub 全体"); fs.sleep(2)
    local blends = {}
    for _, m in ipairs(reverse and { { "body", "o_body_a" } } or { { "body", "o_body_a" }, { "face", "cf_O_face" } }) do
      exec("ok.ReaderScreen press 臉›全体›maker.face.material." .. m[1]); fs.sleep(6)
      for i = 0, m[1] == "face" and 40 or -1 do exec("ok.ReaderScreen set 臉›全体›material.active=" .. i); fs.sleep(1.2); if exec("ok.ReaderScreen places 臉›全体›material.rename"):find(m[2], 1, true) then break end end
      for _, shader in ipairs { "KKUSS", "KKUSSalpha" } do
        local at = #read()
        change(m[1] .. " " .. shader, function() exec("ok.ReaderScreen set 臉›全体›着色器›material.shader.Shader=" .. shader); return exec("ok.ReaderScreen press 臉›全体›着色器›应用") end)
        for b in read():sub(at + 1):gmatch("LOOKS drawn otherwise: ([^\r\n]+)") do blends[#blends + 1] = b end
        fs.sleep(3)
      end
      io.write("      picture " .. (call("ui_screenshot", { ui = false }):match('[A-Za-z]:[^"%c]+%.png') or "none") .. "\n")
    end
    check(#blends > 0, "her body blended otherwise", table.concat(blends, "; "))
  end
  if only == "resets" then
    local rows
    local function ready(from)
      for _ = 1, 40 do
        exec("ok.MaterialEdit list")
        local s = wait_for(from, { "OK material edit: [^\r\n]*[\r\n]" }, 3)
        if s:find("OK material edit: %d+ rows") then rows = {}; for row, saved in s:gmatch("OK material row: ([^\r\n]-) saved=(%d)") do rows[#rows + 1] = { row, saved == "1" } end; break end
        from = #read(); fs.sleep(0.5)
      end
    end
    local first = #read(); ready(first)
    check(rows ~= nil and #rows > 0, "the page lists her rows", rows and #rows .. " of the card's own or of a renderer")
    local text, noted = wait_for(first, { "OK plain looks: ready[^\r\n]*[\r\n]", "OK plain looks: none[^\r\n]*[\r\n]" }, 30)
    check(noted ~= nil and noted:find("ready", 1, true) ~= nil, "what she goes back to is ready behind the page", (text:match("OK plain looks: [^\r\n]+") or "nothing said") .. "; " .. (text:match("OK plain looks: made in [^\r\n]+") or ""))
    -- One edit: on her within two frames (`now`), and her looks made behind it find nothing to put right.
    local tally = { sent = 0, once = 0, late = 0, right = 0, unused = 0 }
    -- What every picture of her face holds, by its contents ("cf_o_face _MainTex 1024x1024 ... crc crc crc").
    local function digest()
      local at = #read(); exec("ok.LiveEdit digest")
      local s = wait_for(at, { "OK live edit digest: same=%d lines=%d+[^\n]*\n.-\n%[%d%d%d%d" }, 10)
      local lines = {}
      for line in (s:match("OK live edit digest: same=%d lines=%d+[^\n]*\n(.*)") or ""):gmatch("[^\r\n]+") do
        local name = line:match("^(cf_%S+ %S+) %d+x%d+ "); if not name then break end
        lines[name] = (lines[name] or "") .. line:match("^%S+ %S+ (.*)") .. ";"
      end
      return lines
    end
    -- The page's list is read again behind each edit and is another one when it comes (an OK card is listed from its own pack, her
    -- working card beside the installation: not the same rows). Asked in between, a row was there one second and gone the next.
    local function settled()
      local was
      for _ = 1, 12 do
        local at = #read(); exec("ok.MaterialEdit list")
        local s = wait_for(at, { "OK material edit: %d+ rows", "OK material edit: being read" }, 10)
        local now = {}; for one in s:gmatch("OK material row: ([^\r\n]+)") do now[#now + 1] = one end
        now = table.concat(now, "\n"); if now ~= "" and now == was then return end
        was = now; fs.sleep(2)
      end
    end
    -- A row that was there and is not: what the page lists of that material now, and whether it is back 3 s later.
    local function missing_row(row, value)
      local at = #read(); exec("ok.MaterialEdit list"); fs.sleep(0.5)
      local kind, material = row:match("^([^|]+)|([^|]+)|"); local n = 0
      for one in read():sub(at + 1):gmatch("OK material row: ([^\r\n]+)") do if one:find(kind .. "|" .. material .. "|", 1, true) then n = n + 1; io.write("      listed: " .. one .. "\n") end end
      fs.sleep(3); at = #read(); exec("ok.MaterialEdit " .. row .. "|" .. value); fs.sleep(0.5)
      io.write("      " .. row .. ": no such row (" .. n .. " of its kind listed); 3 s later " .. (read():sub(at + 1):find("no such row", 1, true) and "still none" or "it is there") .. "\n")
    end
    local function edit(row, value, now, optional)
      local of_face = row:match("^texture|cf_m_face_00|(%w+)|")
      local before = now and of_face and digest()
      local at = #read()
      exec("ok.MaterialEdit " .. row .. "|" .. value)
      local s = wait_for(at, { "OK looks shown: [^\n]*\n", "OK load3d card=", "OK material edit: no such row" }, 30)
      if optional and s:find("OK material edit: no such row", 1, true) then return "absent" end
      if s:find("OK material edit: no such row", 1, true) then missing_row(row, value) end
      local frames = s:match("OK live body shown: edit=%d+ what=%a+ [^\r\n]*frames=(%d+)")
      local moved, pictures = s:match("moved:([^\r\n]*)") or "", s:match("pictures:(.-) moved:") or ""
      -- The first edit of an OK card's material reads her base picture from the installation instead of the card's pack: another
      -- object of the same picture, whatever was edited. A row that is a picture is asked about pictures; those come after the others.
      if before and pictures:find("%S") then
        -- Another object of a picture is the same picture when it holds the same: only the row's own may hold something else.
        local after, others, seen = digest(), "", 0
        for name, was in pairs(before) do seen = seen + 1; if after[name] ~= was and not name:lower():find(" _" .. of_face:lower(), 1, true) then others = others .. " " .. name end end
        check(seen > 3 and others == "", row .. ": no other picture of her face holds anything else", seen .. " looked at, changed:" .. (others == "" and " none" or others))
        moved = moved .. (" " .. pictures .. " "):gsub(" _MainTex%f[ ]", "")
      elseif row:find("^texture") then moved = moved .. pictures elseif pictures:find("%S") then io.write("      " .. row .. ": read anew:" .. pictures .. "\n") end
      tally.sent = tally.sent + 1
      if s:find("OK load3d card=", 1, true) or not s:find("OK looks shown", 1, true) then check(false, row .. " = " .. value .. ": no load", s:match("she is loaded instead ([^\r\n]+)") or s:match("no such row") or "no answer"); wait_for(at, { "OK load3d result" }, 60); return end
      if not now then io.write(("      %s = %s: %s ms\n"):format(row, path.name(value), s:match("total=(%d+) ms") or "?")); return s end
      if frames then tally.once = tally.once + 1; if tonumber(frames) > 2 then tally.late = tally.late + 1 end
      elseif moved:find("%S") then check(false, row .. " = " .. value .. ": at once", "only when her looks were made:" .. moved:sub(1, 160))
      else tally.unused = tally.unused + 1 end
      if frames and moved:find("%S") then tally.right = tally.right + 1; check(false, row .. " = " .. value .. ": what was put on her is what an open makes", "put right:" .. moved:sub(1, 200)) end
      return s
    end
    -- The card's own rows, each taken off.
    for _, pictures in ipairs { false, true } do
      for _, r in ipairs(rows or {}) do if r[2] and not r[1]:find("^renderer") and (r[1]:find("^texture") ~= nil) == pictures then edit(r[1], "reset", true) end end
    end
    check(tally.once > 0 and tally.late == 0, "a reset is on her at once", ("%d rows, %d at once, %d late, %d her program does not use"):format(tally.sent, tally.once, tally.late, tally.unused))
    if not reverse then
      -- A keyword her program has no variant for: the card keeps it, nothing is read again (the full open at the end is the same).
      local asked = 0; settled()
      for _, material in ipairs { "cf_m_face_00", "cf_m_body" } do
        for _, name in ipairs { "ALPHA_A_ON", "ALPHA_B_ON", "LINETEXON_ON", "NIP_ON", "USELIGHTCOLORSPECULAR_ON" } do
          local at = #read()
          exec("ok.MaterialEdit keyword|" .. material .. "|" .. name .. "|0|1")
          local s = wait_for(at, { "OK looks shown: [^\n]*\n", "OK load3d card=", "OK material edit: no such row", "OK material edit: being read" }, 30)
          if s:find("no such row", 1, true) and name:find("^ALPHA_[AB]_ON$") and material == "cf_m_face_00" then missing_row("keyword|" .. material .. "|" .. name .. "|0", 1) end
          if not s:find("no such row", 1, true) then
            asked = asked + 1
            fs.sleep(1.5); s = read():sub(at + 1)
            check(s:find("in the card only", 1, true) ~= nil and not s:find("LOOKS open steps", 1, true) and not s:find("OK load3d card=", 1, true), "keyword " .. material .. " " .. name .. ": in the card only", s:match("OK looks shown: ([^\r\n]+)") or "nothing said")
          end
          fs.sleep(0.5)
        end
      end
      check(asked > 0, "a keyword was there to be asked", tostring(asked))
      -- A picture put on, and off again.
      local png = path.abs("Saved/Reports/reset-smoke.png")
      if not path.is_file(png) then call("ui_screenshot", { ui = false }); local shot = call("ui_screenshot", { ui = false }):match('[A-Za-z]:[^"%c]+%.png'); local f = assert(io.open((shot:gsub("\\\\", "/")), "rb")); local b = f:read("a"); f:close(); f = assert(io.open(png, "wb")); f:write(b); f:close() end
      local before = tally.once
      for _, row in ipairs { "texture|cf_m_face_00|DetailMask|0", "texture|cf_m_body|DetailMask|0", "texture|cf_m_body|MainTex|0" } do edit(row, png); fs.sleep(3); edit(row, "reset", true); fs.sleep(2) end
      check(tally.once - before == 3, "a picture taken off is off her at once", (tally.once - before) .. " of 3")
      -- Her renderers. (3: her normals recalculated; 1 = 3: her shadow only.)
      -- (Whether a renderer's shadow mode is listed is the card's: only where its default is known.)
      before = tally.once; local absent = 0
      for _, r in ipairs { { "cf_m_face_00|cf_O_face", "face" }, { "cf_m_body|o_body_a", "body" } } do
        edit("renderer_state|" .. r[1] .. "|3", 1, true); io.write("      picture, normals recalculated " .. (call("ui_screenshot", { ui = false }):match('[A-Za-z]:[^"%c]+%.png') or "none") .. "\n")
        edit("renderer_state|" .. r[1] .. "|3", "reset", true)
        settled()
        if edit("renderer_state|" .. r[1] .. "|1", 3, true, true) == "absent" then absent = absent + 2
        else
          settled(); io.write("      picture, shadow only " .. (call("ui_screenshot", { ui = false }):match('[A-Za-z]:[^"%c]+%.png') or "none") .. "\n")
          edit("renderer_state|" .. r[1] .. "|1", "reset", true)
        end
        edit("renderer|" .. r[1] .. "|0", 0, true); io.write("      picture, off " .. (call("ui_screenshot", { ui = false }):match('[A-Za-z]:[^"%c]+%.png') or "none") .. "\n")
        fs.sleep(3); edit("renderer|" .. r[1] .. "|0", 1, true); fs.sleep(3)
      end
      check(absent <= 2 and tally.once - before == 12 - absent, "her renderers' settings are on her at once", (tally.once - before) .. " of " .. 12 - absent .. ", " .. absent .. " not listed for this card")
    end
  end
  if only == "values" then
    exec("ok.ReaderScreen category 臉"); fs.sleep(2); exec("ok.ReaderScreen sub 全体"); fs.sleep(2)
    for _, m in ipairs(reverse and { { "body", "o_body_a" } } or { { "body", "o_body_a" }, { "face", "cf_O_face" } }) do
      exec("ok.ReaderScreen press 臉›全体›maker.face.material." .. m[1]); fs.sleep(6)
      exec("ok.ReaderScreen scroll 0"); fs.sleep(0.5)
      for i = 0, m[1] == "face" and 40 or -1 do exec("ok.ReaderScreen set 臉›全体›material.active=" .. i); fs.sleep(1.2); if exec("ok.ReaderScreen places 臉›全体›material.re"):find(m[2], 1, true) then break end end
      local paths, seen = {}, {}
      for down = 0, 40 do
        exec("ok.ReaderScreen scroll " .. down / 40); fs.sleep(0.2)
        for p in exec("ok.ReaderScreen places material.float."):gsub("\\r", ""):gsub("\\n", "\n"):gmatch("(臉›[^\n\"]*material%.float%.[^\n\"]-%.slider)") do if not seen[p] then seen[p] = true; paths[#paths + 1] = p end end
      end
      -- One without a range has a box and a button.
      local boxes = {}
      for down = 0, m[1] == "face" and 40 or -1 do
        exec("ok.ReaderScreen scroll " .. down / 40); fs.sleep(0.2)
        for p, name in exec("ok.ReaderScreen places 臉›全体›"):gsub("\\r", ""):gsub("\\n", "\n"):gmatch("(臉›[^\n\"]*material%.float%.([^\n\"%.]+))\n") do if not seen[p] then seen[p] = true; boxes[#boxes + 1] = { p, name } end end
      end
      local at = #read()
      -- The page can be built again under it: a control not found is looked for a little longer, and then said.
      local lost = {}
      local function set(p, k)
        local said
        for _ = 1, 10 do
          said = exec("ok.ReaderScreen set " .. p .. "=" .. (k % 2 == 0 and 0.35 or 0.65))
          if said:find("ok tab=", 1, true) then return end
          local low, high = said:match("out of range (%-?[%d%.]+)%.%.(%-?[%d%.]+)")
          if low then
            low, high = tonumber(low), tonumber(high)
            said = exec("ok.ReaderScreen set " .. p .. "=" .. low + (high - low) * (k % 2 == 0 and 0.35 or 0.65))
            if said:find("ok tab=", 1, true) then return end
            break
          end
          fs.sleep(0.5)
        end
        lost[#lost + 1] = p .. " " .. said:gsub("%s+", " "):sub(1, 160)
      end
      for k, b in ipairs(boxes) do set(b[1], k); exec("ok.ReaderScreen press 臉›全体›" .. b[2] .. "›应用"); fs.sleep(0.05) end
      for k, p in ipairs(paths) do set(p, k); fs.sleep(0.05) end
      for _ = 1, 120 do fs.sleep(0.5); if exec("ok.ReaderScreen places __none__"):find("looks=0", 1, true) then break end end
      local text = read():sub(at + 1)
      local shown, worst, right = 0, 0, ""
      for n in text:gmatch("OK live body shown: edit=%d+ what=material [^\r\n]*frames=(%d+)") do shown = shown + 1; worst = math.max(worst, tonumber(n)) end
      -- (The takes before the last are of cards without the newest numbers, which are put on again over them.)
      for names in text:gmatch("OK looks taken: [^\r\n]*moved:([^\r\n]*)") do right = names end
      check(#lost == 0, m[1] .. ": the page took every number", #lost == 0 and "" or #lost .. " not, as " .. lost[1])
      check(shown > 0 and worst <= 2, m[1] .. ": her numbers are on her at once", ("%d numbers set, %d shown, %d frames at most"):format(#paths + #boxes, shown, worst))
      check(not text:find("OK load3d card=", 1, true), m[1] .. ": no load")
      check(not right:find("%S"), m[1] .. ": what was put on her is what an open makes", right == "" and "nothing to put right" or "put right:" .. right:sub(1, 300))
    end
  end
  if only == "copy" then
    exec("ok.ReaderScreen category 臉"); fs.sleep(2); exec("ok.ReaderScreen sub 全体"); fs.sleep(2)
    exec("ok.ReaderScreen press 臉›全体›maker.face.material.body"); fs.sleep(6)
    for _, step in ipairs { { "add", 1, 0 }, { "remove", 0, 1 }, { "add", 1, 0 } } do
      local button
      -- The page lists her body's materials only: the copy is the last of them.
      -- (It is there once the page has been read again, a few seconds after she is drawn with it.)
      for _ = 1, 3 do
        for _ = 1, 40 do
          if exec("ok.ReaderScreen set 臉›全体›material.active=" .. (step[1] == "remove" and 1 or 0)):find("ok tab", 1, true) then break end
          fs.sleep(0.5)
        end
        fs.sleep(1.5)
        -- (Listed only where the page is scrolled to it.)
        for _, down in ipairs { 0, 0.05, 0.1, 0.15, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1 } do
          exec("ok.ReaderScreen scroll " .. down); fs.sleep(0.2)
          button = exec("ok.ReaderScreen places material.copy." .. step[1]):match('([^%s"]*material%.copy%.' .. step[1] .. ")")
          if button then break end
        end
        if button then break end
      end
      check(button ~= nil, "copy: the page has its button to " .. step[1])
      if not button then
        exec("ok.ReaderScreen scroll 0"); fs.sleep(0.5)
        io.write("      the page " .. (call("ui_screenshot", { ui = true }):match('[A-Za-z]:[^"%c]+%.png') or "none") .. "\n"); break
      end
      local at = #read()
      change("copy " .. step[1], function() return exec("ok.ReaderScreen press " .. button) end)
      local gone, added = read():sub(at + 1):match("OK head taken: gone=(%d+) added=(%d+)")
      check(tonumber(added) == step[2] and tonumber(gone) == step[3], "copy " .. step[1] .. ": one surface", ("gone=%s added=%s"):format(gone, added))
      fs.sleep(3)
    end
    io.write("      picture " .. (call("ui_screenshot", { ui = false }):match('[A-Za-z]:[^"%c]+%.png') or "none") .. "\n")
  end
  fs.sleep(1)
  local at = #read(); exec("ok.LiveEdit diff")
  local text = wait_for(at, { "OK live edit diff: [^\n]*\n" }, 20)
  local before = text:match("OK live edit diff: ([^\r\n]+)") or "none"
  check(tonumber(before:match("max_error=(%d+)") or "0") > 0 or ((only == "blend" or only == "copy" or only == "values" or only == "resets") and tonumber(before:match("values=(%d+)") or "0") + tonumber(before:match("unmatched=(%d+)") or "0") > 0), "the comparison tells her new looks from the old", before:sub(1, 200))
  exec("ok.LiveEdit keep"); at = #read(); exec("ok.LiveEdit reopen")
  local _, opened = wait_for(at, { "OK live edit reopen: done" }, 120)
  check(opened ~= nil, "the working card opens in full"); fs.sleep(1)
  -- With the material page up, what a reset goes back to is built behind her, unregistered and over several frames. Read in the
  -- middle of it there is a second body (klara.png, 2026-12-23: 14 pictures "there now only"), so it is waited for.
  wait_for(at, { "OK plain looks: ready[^\r\n]*[\r\n]", "OK plain looks: none[^\r\n]*[\r\n]" }, 15)
  -- What waits for its shader is shown by a stand-in until then.
  for _ = 1, 60 do if (read():match(".*OK progressive material replace count=%d+ pending=(%d+)") or "0") == "0" then break end fs.sleep(0.5) end
  at = #read(); exec("ok.LiveEdit diff"); text = wait_for(at, { "OK live edit diff: [^\n]*\n" }, 20)
  -- An OK card shown with the body of its own pack keeps that mesh (looks.rs), and with it the mask cut for it: the installation's
  -- body has another (klara.png: 2694 pixels, on the surface and on the outline, with no edit at all). Nothing but the mask may differ.
  local where = text:match("unmatched=%d+ in ([^\r\n]*)") or ""
  local own_mask = where ~= "" and read():find("LOOKS her body mesh is kept", 1, true) ~= nil
  for one in where:gmatch("%S+") do own_mask = own_mask and one:find("^o_body_a/.*/_AlphaMask#?%d*$") ~= nil end
  if own_mask then io.write("      her own body's mask differs from the installation's: " .. text:match("pixels=%d+") .. "\n") end
  -- Nor do her outlines' widths come from her: they are the settings of the PC her OK card was made on, then this one's.
  local others, widths = 0, 0
  for one in text:gmatch("OK live edit value: (%S+)") do if one:find("/_linewidthG$") then widths = widths + 1 else others = others + 1 end end
  if widths > 0 then io.write("      her outlines' width is this PC's setting now: " .. widths .. " values\n") end
  check((own_mask or text:find("max_error=0 ", 1, true) ~= nil) and (text:find("values=0 of", 1, true) ~= nil or (own_mask and widths > 0 and others == 0)) and text:find("unmatched=0 ", 1, true) ~= nil, "opened in full, she looks the same: every picture and value of her head and body",
    (text:match("OK live edit diff: ([^\r\n]+)") or "none"):sub(1, 400))
end
local good, why = xpcall(run, debug.traceback)
if not good then check(false, "the walk ran to its end", why) end
if not keep then call("reader_stop", { pid = tonumber(pid) }) end  -- by its pid: another checkout's reader can have the same lane
if reverse then io.write(("reverse: %d of %d checks failed\n"):format(failed, checks)); os.exit(failed > 0 and 0 or 1) end
io.write(("%d checks, %d failed\n"):format(checks, failed)); os.exit(failed == 0 and 0 or 1)
