-- The foreground eyes / eyebrows (<Parent>_Fg, KKPreviewRuntimeMaterials.inl) over every CrowdAPNG card, to pick a
-- safe ok.ForegroundNear. **One reader for the whole run**, cards changed inside it (the user, 2026-11-30: do not keep
-- starting and stopping programs; a reader per card also hides a dirty card switch instead of showing it).
--
--   Tools\lua\lua.exe Tools\foreground_eye_sweep.lua --out FILE (--cards C025,C026 | --list FILE [--skip FILE])
--       [--near 12,3,2] [--lane NAME] [--dir CARD_DIR] --images DIR [--mcp EXE] [--minutes N]
--
--   --skip   a file of card names already measured (one per line); those are left out
--
-- What it measures, per card and per candidate Near, without anybody looking at a picture:
--   the feature's own contribution D = image_diff(ok.ForegroundThrough 0, ok.ForegroundThrough 0.5) at that Near.
--   Through 0 turns the hair term off entirely and does not depend on Near, so it is captured once per card.
--   D is the eyes / eyelines / eyebrows that the "show through her own hair" term paints, and nothing else.
-- Two directions, as the two ways a wrong Near breaks (Docs/FOREGROUND_EYES_NEAR.md):
--   front  the intended effect: front hair over her eyes. D_front must NOT collapse when Near is reduced, or cards
--          with a long fringe go blind behind their own hair.
--   side   where the bleed lives: a lock lying on her nose / cheek has the same depth as the skin, so the hair term
--          fires and an eyewhite is painted on the nose. D_side must drop.
--
-- A dirty card switch is reported, never worked around: the Through-0 front view of each card is diffed against the
-- previous card's, and an (almost) identical picture is written `<card> SAMEASPREV mean=..` -- that is the reader not
-- changing character, a bug of its own. The run goes on so the whole set is still measured; the line says which cards
-- to distrust.
--
-- Lines, one per card per Near:
--   <card> FG near=<v> front_tile=<n> front_mean=<n> side_tile=<n> side_mean=<n>
-- and one per card:
--   <card> RESULT <pass|card_fail> head=<bone> retries=N
--
-- Slot: one claim, and every --minutes (default 20, the slot rule's cap) it is given back. If another group is queued
-- at that moment the reader is stopped too and the run waits for them, then starts a fresh reader and goes on (that
-- restart is printed with its reason). With nobody queued the slot is re-claimed at once and the same reader is kept.

local function sleep(s) os.execute(("ping -n %d 127.0.0.1 >nul"):format(math.max(1, math.floor(s + 0.5)) + 1)) end

local args = {}
do
  local i = 1
  while arg[i] do
    local k = arg[i]
    if k:sub(1, 2) == "--" then args[k:sub(3)] = arg[i + 1]; i = i + 2
    else error("unexpected argument " .. k) end
  end
end
local function usage(msg) io.stderr:write(msg .. "\n(see the top of Tools/foreground_eye_sweep.lua)\n"); os.exit(1) end
if not args.out then usage("--out is required") end
if not args.images then usage("--images is required (image_diff reads the view files)") end
local lane = args.lane or "fg"
local dir = (args.dir or "Content/CharacterCards/CrowdAPNG"):gsub("\\", "/")
local mcp = args.mcp or "Tools/ok-game-mcp/target/release/ok-game-mcp.exe"
local minutes = tonumber(args.minutes or "20")
local root = (io.popen("cd"):read("l") or "."):gsub("\\", "/")
if not dir:match("^%a:") then dir = root .. "/" .. dir end
local nears = {}
for v in (args.near or "12,3,2"):gmatch("[^,]+") do nears[#nears + 1] = v end

local skip = {}
if args.skip then for l in io.lines(args.skip) do l = l:gsub("%s+$", ""); if l ~= "" then skip[l] = true end end end
local cards = {}
if args.cards then
  for c in args.cards:gmatch("[^,]+") do if not skip[c] then cards[#cards + 1] = c end end
elseif args.list then
  for l in io.lines(args.list) do l = l:gsub("%s+$", ""); if l ~= "" and not skip[l] then cards[#cards + 1] = l end end
else usage("--cards or --list is required") end

local out = assert(io.open(args.out, "ab"))
local function emit(line) out:write(line, "\n"); out:flush(); print(line) end
local function q(s) return '"' .. s:gsub('"', '\\"') .. '"' end
-- JSON text for a command line: non-ASCII as \u escapes (the console code page would mangle them).
local function json_arg(s)
  local t, i = {}, 1
  while i <= #s do
    local c = s:byte(i)
    if c < 0x80 then t[#t + 1] = string.char(c); i = i + 1
    else
      local n = c >= 0xF0 and 4 or c >= 0xE0 and 3 or 2
      local cp = c & (n == 2 and 0x1F or n == 3 and 0x0F or 0x07)
      for k = 1, n - 1 do cp = (cp << 6) | (s:byte(i + k) & 0x3F) end
      if cp >= 0x10000 then cp = cp - 0x10000; t[#t + 1] = ("\\u%04x\\u%04x"):format(0xD800 | (cp >> 10), 0xDC00 | (cp & 0x3FF))
      else t[#t + 1] = ("\\u%04x"):format(cp) end
      i = i + n
    end
  end
  return '"' .. table.concat(t):gsub('"', '\\"') .. '"'
end

local pid, retries = nil, 0
local function call_once(tool, json)
  local p = io.popen(("set OK_GAME_PID=%s&& %s call %s %s 2>&1"):format(pid or "", q(mcp), tool, json_arg(json)))
  local text = p:read("a"); p:close()
  local code = text:match("^Error: ([%w_]+):") or text:match("\nError: ([%w_]+):")
  if not code and text:match("^Error:") then code = "refused" end
  return text, code
end
local EnvAbort = {}
local function alive(p)
  local h = io.popen(('tasklist /FI "PID eq %s" /NH 2>nul'):format(p)); local t = h:read("a"); h:close()
  return t:find(" " .. p .. " ", 1, true) ~= nil
end
local function call(tool, json)
  local wait = 1
  for _ = 1, 8 do
    local text, code = call_once(tool, json)
    if code == "not_ready" and pid and not alive(pid) then error({ EnvAbort, "the reader (pid " .. pid .. ") exited" }) end
    if code == "busy" or code == "not_ready" then retries = retries + 1; sleep(wait); wait = math.min(wait * 2, 16)
    elseif code == "no_reader" or code == "ambiguous_target" then error({ EnvAbort, code .. ": " .. (text:match("Error: (.-)%s*$") or text) })
    else return text, code end
  end
  return "still busy after 8 tries", "busy"
end
local function state() return (call("reader_call", '{"action":"state"}')) end
local function idle() for _ = 1, 60 do if state():find('"busy": false', 1, true) then return true end sleep(2) end return false end
local function kill(p) if p then call_once("reader_stop", ('{"pid":%s}'):format(p)) end end

local SLOT = "C:/portable/OpenKoikatsu/Tools/lua/lua.exe C:/portable/OpenKoikatsu/Tools/unreal_slot.lua"
local owner = "fg-eye-" .. lane
local function slot(cmd, reason)
  local p = io.popen(("%s %s %s %s 2>&1"):format(SLOT, cmd, owner, reason and q(reason) or ""))
  local t = p:read("a"); p:close(); return t
end
-- Other groups queued for a slot right now (ours is not one of them).
local function others_queued()
  local p = io.popen(SLOT .. " status 2>&1"); local st = p:read("a"); p:close()
  local names = {}
  for item in (st:match("queue:([^\n]*)") or ""):gmatch("[^,]+") do
    local name = item:match("^%s*(%S+)")
    if name and name ~= owner and not item:find("stale", 1, true) then names[#names + 1] = name end
  end
  return names
end

local function launch()
  local tag = ("%s-%d"):format(lane, math.random(10000, 99999))
  pid = nil
  local launched
  for _ = 1, 20 do
    launched = call_once("reader_launch", ('{"lane":"%s","no_build":true,"extra":["-NoCloud","-LiveCoding=false"],"timeout_s":450}'):format(tag))
    if not launched:find("Unreal processes already run", 1, true) then break end
    emit("WAIT the machine already runs 2 Unreal processes; trying again in 30 s"); sleep(30)
  end
  pid = launched:match('"pid"%s*:%s*(%d+)')
  if not pid then error({ EnvAbort, "reader " .. tag .. " never came up: " .. launched:gsub("%s+", " "):sub(1, 200) }) end
  emit(("READER pid=%s lane=%s log=%s"):format(pid, tag, (launched:match('"log"%s*:%s*"([^"]+)"') or "?"):gsub("\\\\", "/")))
  sleep(10)
end

-- Her head in world cm, from the posed skeleton (measure -> landmarks).
local function head()
  local text = call("reader_call", '{"action":"measure","timeout_s":120}')
  local best, bestname
  for bone, x, y, z in text:gmatch('"bone"%s*:%s*"([^"]+)"%s*,%s*"position"%s*:%s*%[%s*([%-%d.e]+)%s*,%s*([%-%d.e]+)%s*,%s*([%-%d.e]+)') do
    local rank = bone == "cf_J_FaceUp_ty" and 3 or bone == "cf_J_FaceBase" and 2 or bone == "cf_J_Head_s" and 1 or 0
    if rank > 0 and (not best or rank > best.rank) then
      best = { rank = rank, x = tonumber(x), y = tonumber(y), z = tonumber(z) }; bestname = bone
    end
  end
  if not best then return nil end
  return best, bestname
end

-- Front and side head close-ups. `screenshot` with target viewport, not the three-view `views` action: `views` crops
-- to the character, so turning the feature on changes the picture's SIZE (painted pixels widen the crop) and
-- image_diff refuses it ("sizes differ", 2026-12-01). The viewport is always 1600x1000, and the reader's panels are
-- identical in both pictures so they add nothing to the difference.
local function views(at, tag)
  local kept = {}
  for i, yaw in ipairs({ 0, -90 }) do
    call("reader_call", ('{"action":"camera","focus":[%.2f,%.2f,%.2f],"distance":45,"yaw":%d,"pitch":0}'):format(at.x, at.y, at.z, yaw))
    local text = call("reader_call", '{"action":"screenshot","target":"viewport","timeout_s":180}')
    local image = text:match('"image"%s*:%s*"([^"]+)"')
    if not image then return nil end
    -- `image` is the file's name, not a path: it lands in this reader's own images directory (older builds wrote to
    -- the shared one).
    image = image:gsub("\\\\", "/"):gsub("^.*/", "")
    local from = root .. "/Saved/CharacterMCP/instances/" .. pid .. "/images/"
    if not io.open(from .. image, "rb") then from = root .. "/Saved/CharacterMCP/images/" end
    local f = io.open(from .. image, "rb"); if not f then return nil end
    local b = f:read("a"); f:close()
    local to = ("%s/%s_%s.png"):format(args.images, tag, i == 1 and "front" or "side")
    local g = io.open(to, "wb"); if not g then return nil end
    g:write(b); g:close(); kept[i] = to
  end
  return kept
end
local function diff(a, b)
  local t = call_once("image_diff", ('{"a":"%s","b":"%s"}'):format(a, b))
  return t:match('"mean"%s*:%s*([%d.]+)') or "?", t:match('"tile"%s*:%s*([%d.]+)') or "?"
end

local previous_off -- the last card's Through-0 front view, to catch a card switch that changed nothing
local function check_card(c)
  retries = 0
  call("ui_exec", '{"command":"slomo 1"}') -- in case the card before this one bailed out while frozen
  local text, code = call("reader_call", ('{"action":"load","path":"%s/%s.png","timeout_s":240}'):format(dir, c))
  if code or not text:find(c .. ".png", 1, true) then
    emit(("%s LOAD %s"):format(c, (text:gsub("%s+", " "):sub(1, 150))))
    return "card_fail"
  end
  idle()
  local at, bone = head()
  if not at then emit(("%s NOHEAD no face bone in the posed skeleton"):format(c)); return "card_fail" end
  -- Freeze her before measuring. Every number here is image_diff(Through 0, Through 0.5), two pictures taken
  -- seconds apart; with the clock running her hair and chest keep moving, so the difference is mostly her having
  -- moved, not the feature drawing. The first run (2026-12-01) showed it: 32 of 101 cards read MORE through a
  -- SMALLER Near, which cannot happen.
  sleep(3) -- let the hair stop swinging from the load before we stop the clock
  call("ui_exec", '{"command":"slomo 0"}'); sleep(1)
  call("ui_exec", '{"command":"ok.ForegroundThrough 0"}'); sleep(1)
  local off = views(at, c .. "_off")
  if not off then emit(("%s NOVIEW the three-view capture gave no images"):format(c)); return "card_fail" end
  -- The card really changed: this card's picture against the one before it. Identical means the reader kept the old
  -- character -- a dirty card switch, reported, not worked around with a restart.
  if previous_off then
    local mean = (diff(previous_off, off[1]))
    if (tonumber(mean) or 99) < 1 then emit(("%s SAMEASPREV mean=%s (the reader did not change character)"):format(c, mean)) end
  end
  previous_off = off[1]
  call("ui_exec", '{"command":"ok.ForegroundThrough 0.5"}')
  for _, n in ipairs(nears) do
    call("ui_exec", ('{"command":"ok.ForegroundNear %s"}'):format(n)); sleep(1)
    local on = views(at, ("%s_on%s"):format(c, (n:gsub("%.", "p"))))
    if not on then emit(("%s FG near=%s NOVIEW"):format(c, n))
    else
      local fm, ft = diff(off[1], on[1])
      local sm, st = diff(off[2], on[2])
      emit(("%s FG near=%s front_tile=%s front_mean=%s side_tile=%s side_mean=%s"):format(c, n, ft, fm, st, sm))
    end
  end
  -- Back to the shipped values so the next card is measured from the same place.
  call("ui_exec", '{"command":"ok.ForegroundNear 12"}')
  call("ui_exec", '{"command":"slomo 1"}')
  emit(("%s RESULT pass head=%s retries=%d"):format(c, bone, retries))
  return "pass"
end

os.execute(('if not exist "%s" mkdir "%s"'):format(args.images:gsub("/", "\\"), args.images:gsub("/", "\\")))
slot("claim", "foreground eye sweep, one reader for " .. #cards .. " cards")
local status = 0
local ok, err = pcall(function()
  launch()
  local since = os.time()
  for i = 1, #cards do
    local c = cards[i]
    local r = check_card(c)
    if r == "card_fail" then emit(("%s RESULT card_fail retries=%d"):format(c, retries)) end
    -- The slot's 20-minute rule, without closing the reader unless somebody actually wants the machine.
    if os.time() - since >= minutes * 60 and i < #cards then
      local waiting = others_queued()
      slot("release")
      if #waiting > 0 then
        emit(("YIELD %s queued; stopping the reader and waiting for them (restart after: that is why)"):format(table.concat(waiting, " ")))
        kill(pid); pid = nil; previous_off = nil
        for _ = 1, 120 do
          local now = others_queued(); local left = false
          for _, w in ipairs(waiting) do for _, n in ipairs(now) do if n == w then left = true end end end
          if not left then break end
          sleep(30)
        end
        slot("claim", "foreground eye sweep, carrying on at " .. cards[i + 1])
        launch()
      else
        slot("claim", "foreground eye sweep, carrying on at " .. cards[i + 1])
      end
      since = os.time()
    end
  end
end)
kill(pid); pid = nil
slot("release")
if not ok then
  if type(err) == "table" and err[1] == EnvAbort then emit(("RUN env_abort: %s"):format(err[2])); status = 2
  else emit(("RUN error: %s"):format(tostring(err))); status = 1 end
end
out:close()
os.exit(status)
