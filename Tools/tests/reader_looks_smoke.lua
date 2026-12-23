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
-- --low: as a PC with little memory (-OKLowMemory: textures at 512, their copy in memory let go once uploaded).
-- --reverse: with `ok.Looks 0` every setting loads the model: the run is right only when the no-load checks FAIL.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C050.png"))
local ui, lane, only = ok.args.value(arg, "--ui", "kk"), ok.args.value(arg, "--lane", "looks"), ok.args.value(arg, "--only", "")
local reverse, keep, low = false, false, false
for _, a in ipairs(arg) do if a == "--reverse" then reverse = true elseif a == "--keep" then keep = true elseif a == "--low" then low = true end end

local TARGETS = { "eyeshadow", "cheek", "lip", "facepaint0", "facepaint_layout0", "mole", "mole_layout", "lipline", "nose", "face_detail",
  "eyebrow", "eyeline_up", "eyeline_down", "eye_white", "eye_hi_up", "eye_hi_down", "pupil0", "gradation1", "body_detail", "sunburn",
  "nipple", "underhair", "bodypaint0", "bodypaint_layout0", "head", "eyebrow", "lip", "pupil0", "head" }
if reverse then TARGETS = { "eyeshadow", "head" } end
if only ~= "" then TARGETS = {}; for t in only:gmatch("[^,]+") do if t ~= "switches" and t ~= "blend" then TARGETS[#TARGETS + 1] = t end end end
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
  if reverse then return end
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
    for _, m in ipairs { { "body", "o_body_a" }, { "face", "cf_O_face" } } do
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
  fs.sleep(1)
  local at = #read(); exec("ok.LiveEdit diff")
  local text = wait_for(at, { "OK live edit diff: [^\n]*\n" }, 20)
  local before = text:match("OK live edit diff: ([^\r\n]+)") or "none"
  check(tonumber(before:match("max_error=(%d+)") or "0") > 0 or (only == "blend" and tonumber(before:match("values=(%d+)") or "0") > 0), "the comparison tells her new looks from the old", before:sub(1, 200))
  exec("ok.LiveEdit keep"); at = #read(); exec("ok.LiveEdit reopen")
  local _, opened = wait_for(at, { "OK live edit reopen: done" }, 120)
  check(opened ~= nil, "the working card opens in full"); fs.sleep(1)
  -- What waits for its shader is shown by a stand-in until then.
  for _ = 1, 60 do if (read():match(".*OK progressive material replace count=%d+ pending=(%d+)") or "0") == "0" then break end fs.sleep(0.5) end
  at = #read(); exec("ok.LiveEdit diff"); text = wait_for(at, { "OK live edit diff: [^\n]*\n" }, 20)
  -- An OK card shown with the body of its own pack keeps that mesh (looks.rs), and with it the mask cut for it: the installation's
  -- body has another (klara.png: 2694 pixels, on the surface and on the outline, with no edit at all). Nothing but the mask may differ.
  local where = text:match("unmatched=%d+ in ([^\r\n]*)") or ""
  local own_mask = where ~= "" and read():find("LOOKS her body mesh is kept", 1, true) ~= nil
  for one in where:gmatch("%S+") do own_mask = own_mask and one:find("^o_body_a/.*/_AlphaMask$") ~= nil end
  if own_mask then io.write("      her own body's mask differs from the installation's: " .. text:match("pixels=%d+") .. "\n") end
  check((own_mask or text:find("max_error=0 ", 1, true) ~= nil) and text:find("values=0 of", 1, true) ~= nil and text:find("unmatched=0 ", 1, true) ~= nil, "opened in full, she looks the same: every picture and value of her head and body",
    (text:match("OK live edit diff: ([^\r\n]+)") or "none"):sub(1, 400))
end
local good, why = xpcall(run, debug.traceback)
if not good then check(false, "the walk ran to its end", why) end
if not keep then call("reader_stop", { lane = lane }) end
if reverse then io.write(("reverse: %d of %d checks failed\n"):format(failed, checks)); os.exit(failed > 0 and 0 or 1) end
io.write(("%d checks, %d failed\n"):format(checks, failed)); os.exit(failed == 0 and 0 or 1)
