-- One leg of the anisotropic-filtering comparison over every CrowdAPNG card.
--
--   Tools\lua\lua.exe Tools\aniso_card_sweep.lua --images DIR [--aniso 1] [--lane NAME] [--dir CARD_DIR]
--       [--cards C001,C002] [--minutes N] [--mcp EXE]
--
-- Run it twice into two directories (--aniso 0 and --aniso 1), then diff the pairs: that is the gate on whether
-- making anisotropy the default changes anything it should not (ramp/LUT sampling, skin seams, irises, outlines).
-- The switch is an environment variable because card textures are cached by pixel identity and the identity does not
-- carry the filter, so a cvar flipped after the first load reaches nothing (2026-12-02, Docs/ERROR_LOG.md).
--
-- **One reader for the whole leg**, cards changed inside it (the user, 2026-11-30: do not keep starting and stopping
-- programs; a reader per card also hides a dirty card switch instead of showing it). `ok.Reader.AutoBlink 0` is sent
-- after every load so the face clock does not blink into a shot.
--
-- This used to send `slomo 0` too and say the idle animation was held still by it. **It never was**: `slomo` is not a
-- command in this build (`ui_exec` answers `Error: not a known command`) and the script threw the answer away
-- (2026-12-02). What the two legs' comparability actually rests on is the measured A-vs-A noise floor -- two runs of
-- the SAME configuration, 31 cards, worst 24x24 tile 0.39 and not one pixel past 80. Every `ui_exec` here now reads
-- its answer back and says so when the command is not known, so the next such claim cannot be silent.
-- A card whose picture is (almost) identical to the previous card's is reported `SAMEASPREV`: that is the reader not
-- changing character, a bug of its own, never something to explain away (2026-12-01, Docs/ERROR_LOG.md).
--
-- Slot: one claim, given back every --minutes (default 20, the slot rule's cap) and re-claimed.

local lfs = require("lfs")

local function sleep(s) os.execute(("ping -n %d 127.0.0.1 >nul"):format(math.max(1, math.floor(s + 0.5)) + 1)) end

local args = {}
do
  local i = 1
  while arg[i] do
    local k = arg[i]
    if k:sub(1, 2) == "--" then args[k:sub(3)] = arg[i + 1]; i = i + 2 else error("unexpected argument " .. k) end
  end
end
if not args.images then io.stderr:write("--images is required\n"); os.exit(1) end
local aniso = args.aniso or "0"
local lane = args.lane or ("aniso" .. aniso)
local mcp = args.mcp or "Tools/ok-game-mcp/target/release/ok-game-mcp.exe"
local minutes = tonumber(args.minutes or "20")
local root = (io.popen("cd"):read("l") or "."):gsub("\\", "/")
local dir = (args.dir or "Content/CharacterCards/CrowdAPNG"):gsub("\\", "/")
if not dir:match("^%a:") then dir = root .. "/" .. dir end
lfs.mkdir(args.images)

local cards = {}
if args.cards then
  for c in args.cards:gmatch("[^,]+") do cards[#cards + 1] = c end
else
  for f in lfs.dir(dir) do local n = f:match("^(.+)%.png$"); if n then cards[#cards + 1] = n end end
  table.sort(cards)
end

local function q(s) return '"' .. s:gsub('"', '\\"') .. '"' end
local pid
local function call(tool, json)
  local p = io.popen(("set OK_GAME_PID=%s&& %s call %s %s 2>&1"):format(pid or "", q(mcp), tool, q(json)))
  local t = p:read("a"); p:close(); return t
end
-- A console command whose answer nobody reads is a command that may never have run: `slomo 0` sat here for a whole
-- 101-card comparison answering `Error: not a known command` (2026-12-02). Say it out loud instead.
local function exec(command)
  local answer = call("ui_exec", ('{"command":"%s"}'):format(command))
  if answer:find("not a known command", 1, true) or answer:match("^Error") then
    print(("EXECFAIL %s -> %s"):format(command, answer:gsub("%s+", " "):sub(1, 120)))
    return false
  end
  return true
end
local function field(text, key)
  return text:match('"' .. key .. '"%s*:%s*"([^"]*)"') or text:match('"' .. key .. '"%s*:%s*([%d%.%-]+)')
end

local slot = "C:/portable/OpenKoikatsu/Tools/unreal_slot.lua"
local function slot_cmd(verb)
  local p = io.popen(("Tools\\lua\\lua.exe %s %s %s 2>&1"):format(q(slot), verb, lane))
  local t = p:read("a"); p:close(); return t
end

print(slot_cmd("claim " .. lane .. " --wait"))
local claimed = os.time()

-- Launch the reader for this leg. The switch has to be in its environment before the first texture is built.
local function alive(p)
  if not p then return false end
  local h = io.popen(('tasklist /FI "PID eq %s" /NH 2>nul'):format(p)); local t = h:read("a"); h:close()
  return t:find(" " .. p .. " ", 1, true) ~= nil
end
local function start_reader(why)
  local launch = ('set OK_TEXTURE_FORCEANISO=%s&& %s call reader_launch "{\\"lane\\":\\"%s\\",\\"card\\":\\"%s\\",\\"no_build\\":true,\\"width\\":1600,\\"height\\":1000}" 2>&1')
      :format(aniso, q(mcp), lane, dir .. "/" .. cards[1] .. ".png")
  local lp = io.popen(launch); local ltext = lp:read("a"); lp:close()
  pid = field(ltext, "pid")
  if not pid then io.stderr:write(ltext .. "\nreader did not start (" .. why .. ")\n"); slot_cmd("release " .. lane); os.exit(1) end
  print(("reader pid=%s aniso=%s (%s)"):format(pid, aniso, why))
  -- `open` is the way into character edit mode, which every other action (screenshot included) needs to be in.
  call("reader_call", '{"action":"open"}')
  exec("ok.Reader.AutoBlink 0")
end
start_reader("start")

local prev, layout
for index, card in ipairs(cards) do
  if os.time() - claimed > minutes * 60 then
    slot_cmd("release " .. lane); print(slot_cmd("claim " .. lane .. " --wait")); claimed = os.time()
  end
  -- A reader that stopped answering is restarted and said so, never run past: a first pass had it die at C018 and
  -- every card after that recorded a failure against a process that was not there (ok-game-mcp had ended it after
  -- /screenshot went 60 s without an answer).
  if not alive(pid) then start_reader("restarted, the previous reader stopped answering before " .. card) end
  local state = call("reader_call", '{"action":"state"}')
  local session, revision = field(state, "session"), field(state, "revision")
  if not session or not revision then
    print(card .. " NOSTATE " .. state:gsub("%s+", " "):sub(1, 120))
    start_reader("restarted, no state before " .. card)
    state = call("reader_call", '{"action":"state"}')
    session, revision = field(state, "session"), field(state, "revision")
    if not session or not revision then print(card .. " NOSTATE2"); goto continue end
  end
  local path = dir .. "/" .. card .. ".png"
  local loaded = call("reader_call", ('{"action":"load","session":"%s","revision":%s,"path":"%s"}'):format(session, revision, path))
  if loaded:match("^Error") then print(card .. " LOADFAIL " .. loaded:gsub("%s+", " "):sub(1, 160)); goto continue end
  -- Wait for the reader to actually be showing THIS card and to have settled. Sleeping a fixed time instead is how
  -- the first run came out with one card's picture saved under the next card's name (the shot was taken while the
  -- previous character was still on screen, and SAMEASPREV is what caught it).
  do
    local ready = false
    for _ = 1, 40 do
      sleep(1)
      local s = call("reader_call", '{"action":"state"}')
      local shown = (field(s, "card") or ""):gsub("\\\\", "/"):gsub("\\", "/")
      if shown:lower():find(card:lower() .. ".png", 1, true)
          and field(s, "busy") ~= "true" and s:find('"materials_ready": true', 1, true)
          and s:find('"shaders_compiling": false', 1, true) and s:find('"shape_dirty": false', 1, true) then
        ready = true; break
      end
    end
    if not ready then print(card .. " NOTREADY"); goto continue end
  end
  sleep(1)
  -- The blink clock is re-armed per load, so it is set again after every card, not once at the start.
  exec("ok.Reader.AutoBlink 0")
  -- The whole window, NOT `reader_call screenshot`. The reader's own capture crops to the character's bounds, and
  -- that rectangle is not stable between runs: a first pass had 58 of 101 cards come back at a different size in the
  -- second leg (673x929 vs 673x881), so they could not be compared at all, and cropping both to the common size does
  -- not fix it -- the two rectangles are not even anchored the same (a top-left crop of C005 diffed at mean 21.3).
  -- The window is always 1600x1000. `ui:false` is NOT passed: it hides the panels, the 3D view then fills the whole
  -- window, and whether the shot catches the hidden or the shown layout is a race -- a run with it produced
  -- alternating layouts (left strip mean 33.4 with panels, 137.0 without), which silently reframes the character.
  -- So every shot is taken with the panels up, and the left strip is measured to prove the layout really is the
  -- same one as the first card's. A reframed shot is rejected, never averaged in.
  do
    local src, out = nil, args.images .. "/" .. card .. ".png"
    local strip
    for attempt = 1, 3 do
      local shot = call("ui_screenshot", "{}")
      src = shot:match("(%a:[/\\][^\r\n\"]-%.png)")
      if not src then print(card .. " NOSHOT " .. shot:gsub("%s+", " "):sub(1, 120)); goto continue end
      os.execute(('copy /y "%s" "%s" >nul'):format(src:gsub("/", "\\"), out:gsub("/", "\\")))
      local s = call("image_stats", ('{"file":"%s","region":[0,0,0.32,1]}'):format(root .. "/" .. out))
      strip = tonumber(field(s, "mean") or "")
      if not strip then print(card .. " NOSTATS " .. s:gsub("%s+", " "):sub(1, 120)); goto continue end
      if not layout then layout = strip end
      if math.abs(strip - layout) < 2 then break end
      if attempt == 3 then
        print(("%s LAYOUT strip=%.1f expected=%.1f"):format(card, strip, layout)); goto continue
      end
      sleep(2)
    end
    if prev then
      local d = call("image_diff", ('{"a":"%s","b":"%s"}'):format(prev, out))
      local mean = tonumber(field(d, "mean") or "1") or 1
      if mean < 0.5 then print(card .. " SAMEASPREV mean=" .. mean) end
    end
    prev = out
    print(("%s OK %d/%d"):format(card, index, #cards))
  end
  ::continue::
end

call("reader_stop", ('{"pid":%s}'):format(pid))
slot_cmd("release " .. lane)
print("done " .. args.images)
