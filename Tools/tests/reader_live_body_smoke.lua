-- Do the body page's sliders move her at once in the card reader, and is what they leave the card opened again?
--
--   Tools\lua\lua.exe Tools\tests\reader_live_body_smoke.lua --card <png> [--sets classic,kk,kks] [--frames 60]
--                                                            [--lane livebody] [--fps 60] [--paint] [--reverse] [--keep]
--
-- Starts its own reader (stopped at the end, by its lane), and for every UI set drags each key once per frame with
-- `ok.LiveBody drag`, the call a slider makes. Read from the reader's log, not from the screen:
--   * every value was taken live and no load ran (taken = frames, busy = 0: no progress bar);
--   * every edit was on screen within 2 frames: "OK live body shown ... frames=N", written on the render thread when a view
--     that has the new pixels or values starts to render (Docs/READER_LIVE_EDIT_BODY.md);
--   * the save behind it finished, and the card opened again draws the same body: its texture pixel for pixel and every
--     value of its materials. That comparison is asked to tell two bodies apart first, or its 0 would mean nothing.
-- --reverse: ok.LiveBody.Hold 1 takes the edits without drawing them; the run is right only when the two-frame check FAILS.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"

local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C033.png"))
local sets = ok.args.value(arg, "--sets", "classic,kk,kks")
local frames = tonumber(ok.args.value(arg, "--frames", "60"))
local lane = ok.args.value(arg, "--lane", "livebody")
local fps = tonumber(ok.args.value(arg, "--fps", "60"))
local reverse, keep, paint = false, false, false
for _, a in ipairs(arg) do if a == "--reverse" then reverse = true elseif a == "--keep" then keep = true elseif a == "--paint" then paint = true end end

-- { key, from, to, what is shown: texture, values, bones; false: nothing to see on this card }
local KEYS = {
  { "body.skinMainColor.*", 0.6, 0.9, "texture", skin = true }, { "body.skinSubColor.*", 0.3, 0.8, "texture", skin = true }, { "body.nailColor.*", 0.2, 0.9, "texture" },
  { "body.detailPower", 0.1, 0.9, "values" }, { "body.skinGlossPower", 0.1, 0.9, "values" }, { "body.nailGlossPower", 0.1, 0.9, "values" },
  { "body.areolaSize", 0.2, 0.8, "values" }, { "body.nipGlossPower", 0.2, 0.8, "values" }, { "body.underhairColor.0", 0.1, 0.8, "values" },
  { "body.sunburnColor.0", 0.1, 0.8, false },
  -- The card's paints (needs a card with a paint on both layers: --paint).
  { "body.paintLayout.0.0", 0.3, 0.7, "texture", paint = true }, { "body.paintLayout.0.3", 0.3, 0.7, "texture", paint = true }, { "body.paintColor.0.0", 0.1, 0.9, "texture", paint = true },
}
local SWITCHES = { { "body.typeBone", 1, "bones" }, { "body.typeBone", 0, "bones" }, { "body.drawAddLine", 1, "values" }, { "body.drawAddLine", 0, "values" } }

-- The skin's colour is live only in a tree that has the live face as well (the two meet at her neck).
local face = path.is_file(path.abs("Plugins/KKUnityBundle/Source/KKUnityBundle/Public/KKPreviewLiveFace.h"))
if not face then io.write("no live face in this tree: the skin's colour is not tested\n") end

local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, json.encode(payload) }, { capture = true })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command) return call("ui_exec", { command = command }) end

local failed, checks = 0, 0
local function check(good, what, detail)
  checks = checks + 1
  if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and ("  (" .. detail .. ")") or "")); io.flush()
end

local started = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900 })
local log = started:match('"log"%s*:%s*"([^"]+)"')
if not log then io.write("the reader did not start:\n" .. started .. "\n"); os.exit(1) end
log = log:gsub("\\\\", "/")
if not path.is_file(log) then log = path.abs(log) end
log = require("ok.reader").own(log, call)
io.write("log " .. log .. "\n")

local function read() local f = assert(io.open(log, "rb"), log); local s = f:read("a"); f:close(); return s end
local function mark() return #read() end
-- The log's new text once `pattern` is in it (or what there is after `seconds`).
local function wait_for(from, pattern, seconds)
  for _ = 1, seconds * 10 do
    local s = read():sub(from + 1)
    if s:find(pattern) then return s, true end
    fs.sleep(0.1)
  end
  return read():sub(from + 1), false
end
-- How many edits of this kind were shown in `text`, and the most frames one took.
local function shown(text, what)
  local n, worst, ms = 0, 0, 0
  for f, t in text:gmatch("OK live body shown: edit=%d+ what=" .. what .. " [^\n]- frames=(%-?%d+) ms=([%d.]+)") do
    n = n + 1; worst = math.max(worst, tonumber(f)); ms = math.max(ms, tonumber(t))
  end
  return n, worst, ms
end

local function run()
  local loaded = ""
  for _ = 1, 240 do
    loaded = call("reader_call", { action = "load", path = card })
    if loaded:find('"card"', 1, true) or not (loaded:find("busy", 1, true) or loaded:find("stale", 1, true)) then break end
    fs.sleep(0.5)
  end
  check(loaded:find('"card"', 1, true) ~= nil, "the card opens", loaded:sub(1, 160))
  exec("t.MaxFPS " .. fps)
  exec("ok.LiveBody.Hold " .. (reverse and 1 or 0)); exec("ok.LiveFace.Hold " .. (reverse and 1 or 0))
  local flip = 0
  for set in sets:gmatch("[^,]+") do
    exec("ok.ReaderUI use " .. set); fs.sleep(2)
    check(exec("ok.ReaderUI state"):find("ui=" .. set, 1, true) ~= nil, set .. ": the interface is up")
    call("reader_call", { action = "parameters", query = "body." }); fs.sleep(1)  -- the page's rows are read
    local save_from = mark()
    for _, k in ipairs(KEYS) do if (not k.paint or paint) and (not k.skin or face) then
      -- The other way round every second set: a drag that ends where the card already is would show nothing.
      local a, b = k[2], k[3]; if flip % 2 == 1 then a, b = b, a end
      local at = mark()
      exec(("ok.LiveBody drag %s %s %s %d"):format(k[1], a, b, frames))
      local text, done = wait_for(at, "OK live body drag: [^\n]*\n", 60)
      fs.sleep(0.3); text = read():sub(at + 1)
      local name = set .. " " .. k[1]
      if k.skin then  -- her face is the other half of it
        local n, worst = 0, 0
        for f in text:gmatch("OK live face shown: [^\n]- frames=(%-?%d+)") do n = n + 1; worst = math.max(worst, tonumber(f)) end
        check(n > 0 and worst <= 2, name .. ": her face within 2 frames too", ("%d shown, worst %d"):format(n, worst))
      end
      local taken, busy = text:match("taken=(%d+) busy=(%d+)")
      check(done and tonumber(taken) == frames and tonumber(busy) == 0, name .. ": taken live, no load", ("taken %s of %d, busy %s"):format(taken, frames, busy))
      if k[4] then
        local n, worst, ms = shown(text, k[4])
        local i50, m50, m95 = text:match("idle_ms p50=([%d.]+) p95=[%d.]+ moving_ms p50=([%d.]+) p95=([%d.]+)")
        check(n > 0 and worst <= 2, name .. ": on screen within 2 frames", ("%d shown, worst %d frames / %.0f ms; a frame idle %s ms, dragging %s / %s ms"):format(n, worst, ms, i50, m50, m95))
      end
    end end
    for _, k in ipairs(SWITCHES) do
      local at = mark()
      exec(("ok.LiveBody set %s %d"):format(k[1], k[2]))
      local text = wait_for(at, "OK live body set: [^\n]*\n", 20); fs.sleep(0.3); text = read():sub(at + 1)
      local name = ("%s %s=%d"):format(set, k[1], k[2])
      check(text:find("taken=1 busy=0", 1, true) ~= nil, name .. ": taken live, no load")
      local n, worst = shown(text, k[3])
      check(n > 0 and worst <= 2, name .. ": on screen within 2 frames", ("%d shown, worst %d"):format(n, worst))
    end
    flip = flip + 1
    local _, saved = wait_for(save_from, "OK live edit: %d+ values saved to the working card", 60)
    check(saved, set .. ": written to the working card behind it")
  end
  if reverse then return end
  fs.sleep(3)
  exec("ok.LiveBody keep")
  local at = mark()
  exec("ok.LiveBody drag body.nailColor.0 0.9 0.5 10"); wait_for(at, "OK live body drag: ", 60)
  exec("ok.LiveBody set body.areolaSize 0.37"); fs.sleep(3)
  at = mark(); exec("ok.LiveBody diff")
  local other = wait_for(at, "OK live body diff: [^\n]*\n", 20)
  check(tonumber(other:match("max_error=(%d+)") or "0") > 0 and tonumber(other:match(" values=(%d+) of") or "0") > 0, "the comparison tells a moved body from the kept one", other:match("OK live body diff: ([^\r\n]*)"))
  exec("ok.LiveBody keep")
  at = mark(); exec("ok.LiveBody reopen")
  local _, opened = wait_for(at, "OK live body reopen: done", 120)
  check(opened, "the working card opens again")
  fs.sleep(2)
  at = mark(); exec("ok.LiveBody diff")
  local text = wait_for(at, "OK live body diff: [^\n]*\n", 20)
  local same = text:find("max_error=0 pixels=0 of [1-9]") ~= nil and text:find(" values=0 of [1-9]%d* value_error=%S+ lacking=0") ~= nil
  -- An OK card made before the opens asked for her face detail is drawn without it; its working card has it (READER_LIVE_EDIT.md,
  -- 臉部細節). Only those two of her face's are let off, and only on such a card.
  if not same and read():find("was made before okLt cat 400 ", 1, true) then
    local late, all = 0, 0
    for line in text:gmatch("OK live body value: [^\r\n]*") do all = all + 1; if line:find(" _NormalMapDetail ", 1, true) or line:find(" _LineMask ", 1, true) then late = late + 1 end end
    same = late > 0 and late == all and tonumber(text:match("lacking=(%d+)") or "9") <= 2 and text:find(("max_error=0 pixels=0 of [1-9]%%d* .-values=%d of "):format(late)) ~= nil
    if same then io.write("--    her card recorded no face detail: not compared\n") end
  end
  check(same,
    "the card opened again draws the same body", text:match("OK live body diff: ([^\r\n]*)"))
  for line in text:gmatch("OK live body value: [^\r\n]*") do io.write("      " .. line .. "\n") end
end

local good, err = pcall(run)
if not keep then call("reader_stop", { lane = lane }) end
if not good then io.write("stopped: " .. tostring(err) .. "\n"); os.exit(1) end
if reverse then
  io.write(("reverse: %d of %d checks failed\n"):format(failed, checks))
  os.exit(failed > 0 and 0 or 1)
end
io.write(("%d checks, %d failed\n"):format(checks, failed))
os.exit(failed == 0 and 0 or 1)
