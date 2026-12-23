-- Does a makeup slider move her face at once in the card reader, and is what it leaves the card opened again?
--
--   Tools\lua\lua.exe Tools\tests\reader_live_edit_smoke.lua --card <png> [--sets classic,kk,kks] [--frames 90]
--                                                            [--lane liveface] [--fps 60] [--only white] [--reverse] [--keep]
--
-- Starts its own reader (stopped at the end, by its lane), and for every UI set drags each key once per frame with
-- `ok.LiveEdit drag`, the call a slider makes. Read from the reader's log, not from the screen:
--   * every value was taken live and no load ran (taken = frames, busy = 0);
--   * every drawn edit was on screen within 2 frames: "OK live face shown ... frames=N", written on the render thread when a
--     view that has the new pixels starts to render (Docs/READER_LIVE_EDIT.md);
--   * the frames of the drag are not noticeably longer than the idle ones just before it;
--   * the save behind it finished, and the card opened again draws the same face, pixel for pixel. That comparison is
--     asked to tell two faces apart first (a moved value against the kept one), or its 0 would mean nothing.
-- --reverse: ok.LiveFace.Hold 1 takes the edits without drawing them; the run is right only when the two-frame check FAILS.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"

local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C050.png"))
local sets = ok.args.value(arg, "--sets", "classic,kk,kks")
local frames = tonumber(ok.args.value(arg, "--frames", "90"))
local memory = {}; for _, a in ipairs(arg) do if a == "--low" then memory = { "-OKLowMemory" } end end  -- --low: on a machine of little memory
local lane = ok.args.value(arg, "--lane", "liveface")
local fps = tonumber(ok.args.value(arg, "--fps", "60"))  -- t.MaxFPS; 0: as fast as it runs
-- Uncapped, a frame of the drag waits for its drawing (the two frames above are the point): it may take up to a 60 FPS frame.
local roof = fps == 0 and 17 or 0
local reverse, keep = false, false
for _, a in ipairs(arg) do if a == "--reverse" then reverse = true elseif a == "--keep" then keep = true end end

-- { key, from, to }
local KEYS = {
  { "face.baseMakeup.paintLayout.0.0", 0.2, 0.8 }, { "face.baseMakeup.paintLayout.0.3", 0.3, 0.7 },
  { "face.moleLayout.0", 0.3, 0.6 }, { "face.baseMakeup.cheekColor.0", 0.2, 0.9 },
  { "face.baseMakeup.lipColor.0", 0.2, 0.9 }, { "face.cheekGlossPower", 0.1, 0.9 }, { "face.eyelineColor.0", 0.1, 0.8 },
  { "face.pupil.0.baseColor.0", 0.1, 0.8 }, { "face.pupil.1.gradOffsetY", 0.2, 0.8 }, { "face.whiteSubColor.0", 0.3, 0.9 },
  { "face.hlUpColor.0", 0.2, 0.9 }, { "face.hlUpY", 0.3, 0.7 }, { "face.pupilX", 0.35, 0.6 }, { "face.pupilWidth", 0.7, 0.9 },
}
local only = ok.args.value(arg, "--only", "")  -- the keys with this in them
if only ~= "" then for i = #KEYS, 1, -1 do if not KEYS[i][1]:find(only, 1, true) then table.remove(KEYS, i) end end end
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local pid  -- the reader's: said to every call, which otherwise looks for the game first (four seconds each)
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, json.encode(payload) }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command) return call("ui_exec", { command = command }) end

local failed, checks = 0, 0
local function check(good, what, detail)
  checks = checks + 1
  if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and ("  (" .. detail .. ")") or "")); io.flush()
end

local started = call("reader_launch", { extra = memory, lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900, env = { OK_LIVE_FACE_PROFILE = "1" } })
local log = started:match('"log"%s*:%s*"([^"]+)"')
pid = started:match('"pid"%s*:%s*(%d+)')
if not log then io.write("the reader did not start:\n" .. started .. "\n"); os.exit(1) end
log = log:gsub("\\\\", "/")
if not path.is_file(log) then log = path.abs(log) end
log = require("ok.reader").own(log, call)
io.write("log " .. log .. "\n")

local function read() local f = assert(io.open(log, "rb"), log); local s = f:read("a"); f:close(); return s end
local function mark() return #read() end
-- The log's new text once `pattern` is in it (or what there is after `seconds`).
local function wait_for(from, pattern, seconds)
  for _ = 1, seconds * 5 do
    local s = read():sub(from + 1)
    if s:find(pattern) then return s, true end
    fs.sleep(0.2)
  end
  return read():sub(from + 1), false
end

local function run()
  local loaded = ""
  for _ = 1, 240 do
    loaded = call("reader_call", { action = "load", path = card })
    if loaded:find('"card"', 1, true) then break end
    fs.sleep(0.5)
  end
  check(loaded:find('"card"', 1, true) ~= nil, "the card opens", loaded:sub(1, 160))
  exec("t.MaxFPS " .. fps)
  exec("ok.LiveFace.Hold " .. (reverse and 1 or 0))
  local flip = 0
  for set in sets:gmatch("[^,]+") do
    exec("ok.ReaderUI use " .. set); fs.sleep(2)
    check(exec("ok.ReaderUI state"):find("ui=" .. set, 1, true) ~= nil, set .. ": the interface is up")
    -- Glyphs the pages show for the first time grow the font atlas: one frame of 50 to 150 ms each time, whatever is dragged then
    -- (2026-12-23). Not what is measured here: it is left to end first, and said how often it came.
    do
      local grown = function() return select(2, read():gsub("AddAtlasSlice", "")) end
      local n, quiet = grown(), 0
      for _ = 1, 30 do fs.sleep(1); local now = grown(); quiet = now == n and quiet + 1 or 0; n = now; if quiet >= 6 then break end end
      print("      the font atlas grew " .. n .. " times so far")
    end
    local save_from = mark()
    for _, k in ipairs(KEYS) do
      -- The other way round every second set: a drag that ends where the card already is would show nothing.
      local a, b = k[2], k[3]; if flip % 2 == 1 then a, b = b, a end
      local at = mark()
      exec(("ok.LiveEdit drag %s %s %s %d"):format(k[1], a, b, frames))
      local text, done = wait_for(at, "OK live edit drag: [^\n]*\n", 60)
      fs.sleep(0.3); text = read():sub(at + 1)
      local name = set .. " " .. k[1]
      local taken, busy = text:match("taken=(%d+) busy=(%d+)")
      check(done and tonumber(taken) == frames and tonumber(busy) == 0, name .. ": taken live, no load", ("taken %s of %d, busy %s"):format(taken, frames, busy))
      do
        local n, worst, sum = 0, 0, 0
        for f in text:gmatch("OK live face shown: [^\n]- frames=(%-?%d+)") do f = tonumber(f); n = n + 1; sum = sum + f; worst = math.max(worst, f) end
        -- A Material Editor picture over her eye white is what the card draws, whatever the sliders say.
        local parts; for line in read():gmatch("LIVEFACE parts ([^\n]+)") do parts = line end
        if k[1]:find("white", 1, true) and parts and not parts:find(":hitomi_L=own", 1, true) then
          check(n == 0, name .. ": Material Editor's picture stands over it, nothing to show")
        else check(n > 0 and worst <= 2, name .. ": on screen within 2 frames", ("%d shown, worst %d, mean %.2f frames"):format(n, worst, n > 0 and sum / n or 0)) end
      end
      local i50, i95, m50, m95, mx = text:match("idle_ms p50=([%d.]+) p95=([%d.]+) moving_ms p50=([%d.]+) p95=([%d.]+) max=([%d.]+)")
      check(m95 and tonumber(m50) <= math.max(tonumber(i50) * 1.25 + 1, roof) and tonumber(m95) <= math.max(tonumber(i95) * 1.25 + 4, roof), name .. ": the frames stay as long",
        ("idle %s/%s ms, dragging %s/%s ms, longest %s"):format(i50, i95, m50, m95, mx))
    end
    flip = flip + 1
    local _, saved = wait_for(save_from, "OK live edit: %d+ values saved to the working card", 60)
    check(saved, set .. ": written to the working card behind it")
  end
  if reverse then return end
  -- The last values' save, then the card opened again.
  fs.sleep(3)
  exec("ok.LiveEdit keep")
  local at = mark()
  exec("ok.LiveEdit drag face.moleLayout.0 0.6 0.3 30"); wait_for(at, "OK live edit drag: ", 60); fs.sleep(3)
  at = mark(); exec("ok.LiveEdit diff")
  local other = tonumber(wait_for(at, "OK live edit diff: [^\n]*\n", 20):match("max_error=(%d+)") or "-1")
  check(other > 0, "the comparison tells a moved face from the kept one", "max_error " .. other)
  exec("ok.LiveEdit keep")
  at = mark(); exec("ok.LiveEdit reopen")
  local _, opened = wait_for(at, "OK live edit reopen: done", 120)
  check(opened, "the working card opens again")
  at = mark(); exec("ok.LiveEdit diff")
  local text = wait_for(at, "OK live edit diff: [^\n]*\n", 20)
  check(text:find("max_error=0 ", 1, true) ~= nil and text:find("values=0 of", 1, true) ~= nil and text:find("unmatched=0 ", 1, true) ~= nil, "opened again, her face and eyes are the live ones, pixel for pixel and value for value",
    (text:match("OK live edit diff: ([^\r\n]+)") or "none"))
end
local good, why = xpcall(run, debug.traceback)
if not good then check(false, "the walk ran to its end", why) end
if not keep then call("reader_stop", { lane = lane }) end
if reverse then
  io.write(("reverse: %d of %d checks failed\n"):format(failed, checks))
  os.exit(failed > 0 and 0 or 1)
end
io.write(("%d checks, %d failed\n"):format(checks, failed))
os.exit(failed == 0 and 0 or 1)
