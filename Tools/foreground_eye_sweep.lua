-- The foreground eyes / eyebrows (<Parent>_Fg, KKPreviewRuntimeMaterials.inl) over every CrowdAPNG card, to pick a
-- safe ok.ForegroundNear. **One reader for the whole run**, cards changed inside it (the user, 2026-11-30: do not keep
-- starting and stopping programs; a reader per card also hides a dirty card switch instead of showing it).
--
--   Tools\lua\lua.exe Tools\foreground_eye_sweep.lua --out FILE (--cards C025,C026 | --list FILE [--skip FILE])
--       [--near 12,3,2] [--lane NAME] [--dir CARD_DIR] --images DIR [--mcp EXE] [--minutes N] [--mark]
--
--   --skip   a file of card names already measured (one per line); those are left out
--   --mark   also write, per card and Near, the marked picture image_diff draws (green circles, red = changed outside
--            them, blue = changed inside): the evidence that the mask sat on her eyes and not on her ear
--
-- WHAT IT MEASURES, and why the first two rounds (2026-12-01, Saved/fg_sweep_unfrozen.txt and Saved/fg_sweep.txt) had
-- to be thrown away. Everything here is image_diff(ok.ForegroundThrough 0, ok.ForegroundThrough 0.5): the pixels this
-- feature paints by itself. The mistake was taking that total as the answer. **A total says how MUCH the feature
-- painted, never whether it painted in the right PLACE** -- and seeing her eye through her own hair is exactly what the
-- feature is for, so "the number went down" was scoring correct behaviour as a fault. So the painted pixels are split:
--   in   inside the eye / eyebrow circles  -> the feature working. Must NOT collapse when Near is reduced, or cards
--        with a long fringe go blind behind their own hair.
--   out  outside them                      -> the bleed: an eyewhite on her nose bridge, her cheek, a thigh in front
--        of her face. Must drop.
-- The circles come from the reader's own answer to "where is her face": measure now returns a `face` block (her eyes,
-- her eyebrows and which way she looks) and a "screen" position per landmark (OKCharacterMCPGeometry), and the
-- projection scale is fitted from those bones, so no camera FOV is assumed anywhere. Most cards' body skeleton has no
-- eye bones at all, which is why this is asked of the engine instead of guessed from bone names. One circle per eye and eyebrow, never one box round the lot: **her nose bridge sits
-- BETWEEN her eyes**, so a box holding both eyes holds the bleed too.
--
-- Three more things the earlier rounds got wrong, each enough to void the numbers:
--   * `slomo 0` freezes the body and the hair, NOT her blinking -- the face clock is its own. Two shots seconds apart
--     could be one open-eyed and one shut (C010's "240->105 collapse" was a blink). `ok.Reader.AutoBlink 0` holds her
--     eyes open; it is set after every load.
--   * the side view used an absolute `yaw -90`, and she does not always face the same way: half the cards were
--     photographed from behind the head (Saved/fg_side_0.png). The views are now **relative to her face**: her facing
--     is the `face.forward` the reader reports, front looks straight at it, side is 90 degrees round from there.
--   * the camera focus was a face bone; it is now the midpoint of her eyeballs, so the eyes are in the same place on
--     every card's picture.
--
-- A dirty card switch is reported, never worked around: the Through-0 front view of each card is diffed against the
-- previous card's, and an (almost) identical picture is written `<card> SAMEASPREV mean=..` -- that is the reader not
-- changing character, a bug of its own. Two cards of the SAME character trip it as well (C041 / C042 are both
-- [Makise]Yvonne), so it is checked by measuring that card again after a different one, not by restarting.
--
-- Lines, one per card per Near:
--   <card> FG near=<v> front_in=<n> front_out=<n> side_in=<n> side_out=<n> front_tile=<n> side_tile=<n>
--     ... STALE_VIEW  when "outside" is far bigger than any eye can account for: the shot caught the old framing
-- and per card:
--   <card> GEOM yaw=<deg> px_per_cm=<n> fit_err=<px> circles=<n>
--   <card> RESULT <pass|card_fail> retries=N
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
    if k == "--mark" then args.mark = true; i = i + 1
    elseif k:sub(1, 2) == "--" then args[k:sub(3)] = arg[i + 1]; i = i + 2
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
local reader_log = ""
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
local function slot(cmd, reason, extra)
  local p = io.popen(("%s %s %s %s %s 2>&1"):format(SLOT, cmd, owner, reason and q(reason) or "", extra or ""))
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
  for Try = 1, 80 do
    launched = call_once("reader_launch", ('{"lane":"%s","no_build":true,"extra":["-NoCloud","-LiveCoding=false"],"timeout_s":450}'):format(tag))
    if not launched:find("Unreal processes already run", 1, true) then break end
    emit(("WAIT the machine already runs 2 Unreal processes (%d min so far); trying again in 30 s"):format(Try // 2)); sleep(30)
  end
  pid = launched:match('"pid"%s*:%s*(%d+)')
  if not pid then error({ EnvAbort, "reader " .. tag .. " never came up: " .. launched:gsub("%s+", " "):sub(1, 200) }) end
  reader_log = (launched:match('"log"%s*:%s*"([^"]+)"') or ""):gsub("\\\\", "/")
  emit(("READER pid=%s lane=%s log=%s"):format(pid, tag, reader_log ~= "" and reader_log or "?"))
  sleep(10)
  -- Temporal anti-aliasing jitters every edge sub-pixel by sub-pixel, so two shots of a still view differ along every
  -- hair strand and every contour: 142 to 513 changed pixels on her face with nothing changed at all (2026-12-01),
  -- the same order as the feature being measured. Off for the whole run; the NOISE line says whether it worked.
  call("ui_exec", '{"command":"r.AntiAliasingMethod 0"}')
end

-- ---------------------------------------------------------------------------------------------------------------
-- Her skeleton as the picture sees it. `measure` gives every bone its world position in cm and, under the camera as
-- it stands, its position in viewport pixels; `face` gives her eyes, her eyebrows and which way she looks, worked out
-- by the reader itself (OKCharacterMCPGeometry). The face part is not optional dressing: most cards' body skeleton has
-- NO eye bones at all, and nothing in a list of bone positions says which way she faces.
local function landmarks()
  local text = call("reader_call", '{"action":"measure","timeout_s":120}')
  local m = {}
  -- One landmark per object; they hold arrays but no nested objects, so this does not need a JSON parser.
  for item in text:gmatch('{[^{}]*"bone"[^{}]*}') do
    local name = item:match('"bone"%s*:%s*"([^"]+)"')
    local x, y, z = item:match('"position"%s*:%s*%[%s*([%-%d.eE+]+)%s*,%s*([%-%d.eE+]+)%s*,%s*([%-%d.eE+]+)')
    local sx, sy = item:match('"screen"%s*:%s*%[%s*([%-%d.eE+]+)%s*,%s*([%-%d.eE+]+)')
    if name and x then m[name] = { x = tonumber(x), y = tonumber(y), z = tonumber(z), sx = tonumber(sx), sy = tonumber(sy) } end
  end
  local vw, vh = text:match('"viewport"%s*:%s*%[%s*([%d.]+)%s*,%s*([%d.]+)')
  local face
  local block = text:match('"face"%s*:%s*(%b{})')
  if block then
    local function point(key)
      local o = block:match('"' .. key .. '"%s*:%s*(%b{})')
      if not o then return nil end
      local x, y, z = o:match('"position"%s*:%s*%[%s*([%-%d.eE+]+)%s*,%s*([%-%d.eE+]+)%s*,%s*([%-%d.eE+]+)')
      if not x then return nil end
      return { x = tonumber(x), y = tonumber(y), z = tonumber(z) }
    end
    local fx, fy, fz = block:match('"forward"%s*:%s*%[%s*([%-%d.eE+]+)%s*,%s*([%-%d.eE+]+)%s*,%s*([%-%d.eE+]+)')
    face = {
      from = block:match('"eyes_from"%s*:%s*"([^"]*)"'),
      forward = fx and { x = tonumber(fx), y = tonumber(fy), z = tonumber(fz) },
      eye_left = point("eye_left"), eye_right = point("eye_right"),
      brow_left = point("brow_left"), brow_right = point("brow_right"),
    }
    if not (face.forward and face.eye_left and face.eye_right) then face = nil end
  end
  return m, tonumber(vw), tonumber(vh), face
end

local function sub(a, b) return { x = a.x - b.x, y = a.y - b.y, z = a.z - b.z } end
local function dot(a, b) return a.x * b.x + a.y * b.y + a.z * b.z end
local function cross(a, b)
  return { x = a.y * b.z - a.z * b.y, y = a.z * b.x - a.x * b.z, z = a.x * b.y - a.y * b.x }
end
local function unit(v) local l = math.sqrt(dot(v, v)); return l > 1e-6 and { x = v.x / l, y = v.y / l, z = v.z / l } or nil end

-- Standing where her face points: ApplyOrbitCamera puts the camera at focus + (sin yaw, cos yaw) * distance, so her
-- forward vector is the front view's yaw and 90 degrees round from it is the side view. Never an absolute angle.
local function face_views(face)
  local yaw = math.deg(math.atan(face.forward.x, face.forward.y))
  local l, r = face.eye_left, face.eye_right
  return yaw, { x = (l.x + r.x) / 2, y = (l.y + r.y) / 2, z = (l.z + r.z) / 2 }
end

-- The camera as ApplyOrbitCamera builds it, and the picture scale fitted from the bones themselves: screen_x is a
-- straight line in (right / depth) and screen_y in (up / depth), so a least squares over every bone that has both a
-- world position and a screen position gives the scale with no FOV anywhere. Returns a projector for any world point.
local function projector(m, yaw, pitch, dist, focus)
  local ry, rp = math.rad(yaw), math.rad(pitch)
  local cp = math.cos(rp)
  local cam = { x = focus.x + math.sin(ry) * cp * dist, y = focus.y + math.cos(ry) * cp * dist, z = focus.z + math.sin(rp) * dist }
  local fwd = unit({ x = -math.sin(ry) * cp, y = -math.cos(ry) * cp, z = -math.sin(rp) })
  local right = unit({ x = math.cos(ry), y = -math.sin(ry), z = 0 })
  local up = unit(cross(right, fwd))
  local sx = { n = 0, sa = 0, sb = 0, sab = 0, saa = 0 }
  local sy = { n = 0, sa = 0, sb = 0, sab = 0, saa = 0 }
  local function add(acc, a, b)
    acc.n = acc.n + 1; acc.sa = acc.sa + a; acc.sb = acc.sb + b; acc.sab = acc.sab + a * b; acc.saa = acc.saa + a * a
  end
  local samples = {}
  for _, p in pairs(m) do
    if p.sx and p.sy then
      local v = sub(p, cam)
      local d = dot(v, fwd)
      if d > 5 then
        local a, b = dot(v, right) / d, dot(v, up) / d
        add(sx, a, p.sx); add(sy, b, p.sy)
        samples[#samples + 1] = { a = a, b = b, sx = p.sx, sy = p.sy, d = d }
      end
    end
  end
  local function fit(acc)
    local den = acc.n * acc.saa - acc.sa * acc.sa
    if acc.n < 8 or math.abs(den) < 1e-9 then return nil end
    local slope = (acc.n * acc.sab - acc.sa * acc.sb) / den
    return slope, (acc.sb - slope * acc.sa) / acc.n
  end
  local kx, cx = fit(sx)
  local ky, cy = fit(sy)
  if not kx or not ky then return nil end
  local err = 0
  for _, s in ipairs(samples) do
    err = math.max(err, math.abs(cx + kx * s.a - s.sx), math.abs(cy + ky * s.b - s.sy))
  end
  return {
    err = err,
    -- pixels per centimetre at the focus plane, the number a radius in cm is turned with
    scale = math.abs(kx) / dist,
    point = function(p)
      local v = sub(p, cam)
      local d = dot(v, fwd)
      if d <= 5 then return nil end
      return cx + kx * dot(v, right) / d, cy + ky * dot(v, up) / d, math.abs(kx) / d
    end,
  }
end

-- The eye / eyebrow circles for the current camera, as image_diff wants them: [cx, cy, r] in fractions of the
-- picture's width and height. Radii in centimetres: an eye opening with its lashes is about 3 cm across, an eyebrow
-- about the same, and her nose bridge is some 3 cm from either eyeball, so these do not reach it. One circle each,
-- never one box round the lot -- the bridge sits BETWEEN her eyes and a box would count the bleed as correct.
local CIRCLES = { { "eye_left", 1.9 }, { "eye_right", 1.9 }, { "brow_left", 1.7 }, { "brow_right", 1.7 } }
-- Everything the diff is allowed to look at: a box round her head. Outside it are the reader's own panels and its FPS
-- read-out, and those change by themselves -- 500 changed pixels between two shots of the same still view, more than
-- this feature paints (2026-12-01). The bleed being hunted (nose, cheek, a thigh held in front of her face) is inside.
local function clip_box(focus, proj, vw, vh, cm)
  -- 7 cm each way from her eyes: her whole head and anything held in front of her face, and nothing of the reader's
  -- own panels. 13 cm was 700 pixels at this distance, wider than the 3D view, and let the FPS read-out back in --
  -- which is the whole of the noise (2026-12-01: 448 changed pixels with nothing changed, all of them those digits).
  cm = cm or 7
  -- Measured on the picture, not in world axes: a box built from world X and Z collapses to a line on the side view,
  -- where X is the way the camera looks (2026-12-01, every side reading came out 0).
  local x, y, ppc = proj.point(focus)
  if not x then return nil end
  local r = cm * ppc
  return ("[%.5f,%.5f,%.5f,%.5f]"):format(math.max(x - r, 0) / vw, math.max(y - r, 0) / vh,
    math.min(x + r, vw) / vw, math.min(y + r, vh) / vh)
end
local function circles(face, proj, vw, vh)
  local list = {}
  for _, c in ipairs(CIRCLES) do
    local p = face[c[1]]
    if p then
      local x, y, ppc = proj.point(p)
      if x and x > -200 and x < vw + 200 and y > -200 and y < vh + 200 then
        list[#list + 1] = ("[%.5f,%.5f,%.5f]"):format(x / vw, y / vh, c[2] * ppc / vw)
      end
    end
  end
  return list
end
-- ---------------------------------------------------------------------------------------------------------------

-- Front and side head close-ups. `screenshot` with target viewport, not the three-view `views` action: `views` crops
-- to the character, so turning the feature on changes the picture's SIZE (painted pixels widen the crop) and
-- image_diff refuses it ("sizes differ", 2026-12-01). The viewport is always 1600x1000, and the reader's panels are
-- identical in both pictures so they add nothing to the difference.
local DIST = 45
local function shoot(tag, i)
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
  g:write(b); g:close()
  return to
end
local function aim(yaw, focus)
  call("reader_call", ('{"action":"camera","focus":[%.2f,%.2f,%.2f],"distance":%d,"yaw":%.2f,"pitch":0}')
    :format(focus.x, focus.y, focus.z, DIST, yaw))
end
local function diff(a, b, mask, mark, clip)
  local extra = mask and #mask > 0 and (',"circles":[' .. table.concat(mask, ",") .. "]") or ""
  if clip then extra = extra .. ',"clip":' .. clip end
  if mark then extra = extra .. (',"mark":"%s"'):format(mark) end
  local t = call_once("image_diff", ('{"a":"%s","b":"%s"%s}'):format(a, b, extra))
  return {
    mean = t:match('"mean"%s*:%s*([%d.]+)') or "?",
    tile = t:match('"tile"%s*:%s*([%d.]+)') or "?",
    inside = t:match('"changed_in"%s*:%s*(%d+)') or "?",
    outside = t:match('"changed_out"%s*:%s*(%d+)') or "?",
  }
end

-- Why a card would not open. `reader_call action=load` answers with the reader's SCREEN state, so a card whose open
-- fails comes back as "wrong_screen" -- the open failed, the previous character was retired, and the reader is no
-- longer on an edit screen. That reads like a flaky reader; the real reason is in the reader's own log.
local function why_the_open_failed(c)
  if reader_log == "" then return nil end
  local f = io.open(reader_log, "rb"); if not f then return nil end
  local size = f:seek("end"); f:seek("set", math.max(0, size - 400000))
  local tail = f:read("a") or ""; f:close()
  local last
  for line in tail:gmatch("[^\r\n]+") do
    if line:find(c .. ".png", 1, true) and (line:find("load3d result ok=0", 1, true) or line:find("LogOkExtract: Error", 1, true)) then last = line end
  end
  return last and last:gsub("%s+", " "):sub(1, 400) or nil
end

local previous_off -- the last card's Through-0 front view, to catch a card switch that changed nothing
local function check_card(c)
  retries = 0
  call("ui_exec", '{"command":"slomo 1"}') -- in case the card before this one bailed out while frozen
  local text, code = call("reader_call", ('{"action":"load","path":"%s/%s.png","timeout_s":240}'):format(dir, c))
  if code or not text:find(c .. ".png", 1, true) then
    emit(("%s LOAD %s"):format(c, (text:gsub("%s+", " "):sub(1, 150))))
    local why = why_the_open_failed(c)
    if why then emit(("%s LOADWHY %s"):format(c, why)) end
    return "card_fail"
  end
  idle()
  -- Hold her still: `slomo 0` for the body and the hair, ok.Reader.AutoBlink 0 for the face clock, which slomo does
  -- not touch. Both are needed, and the blink one has to be set again after every load.
  sleep(3) -- let the hair stop swinging from the load before we stop the clock
  call("ui_exec", '{"command":"slomo 0"}')
  call("ui_exec", '{"command":"ok.Reader.AutoBlink 0"}'); sleep(1)

  local _, _, _, face = landmarks()
  if not face then emit(("%s NOFACE measure returned no face geometry (an old reader build?)"):format(c)); return "card_fail" end
  local yaw, focus = face_views(face)

  call("ui_exec", '{"command":"ok.ForegroundThrough 0"}'); sleep(1)
  local off, mask, clip, noise = {}, {}, {}, {}
  for i, view_yaw in ipairs({ yaw, yaw + 90 }) do
    aim(view_yaw, focus)
    sleep(1)
    -- The mask is worked out once per view, with the camera already where the shots are taken from; the Near values
    -- never move the camera, so the same circles serve all of them.
    local lm, vw, vh, lmface = landmarks()
    local proj = vw and projector(lm, view_yaw, 0, DIST, focus)
    if not proj then emit(("%s NOPROJ view %d: too few bones with a screen position to fit the projection"):format(c, i)); return "card_fail" end
    mask[i] = circles(lmface or face, proj, vw, vh)
    clip[i] = clip_box(focus, proj, vw, vh)
    if i == 1 then emit(("%s GEOM yaw=%.1f eyes=%s px_per_cm=%.2f fit_err=%.2f circles=%d"):format(c, yaw, face.from or "?", proj.scale, proj.err, #mask[i])) end
    if #mask[i] == 0 then emit(("%s NOMASK view %d: no eye or eyebrow circle landed on the picture"):format(c, i)); return "card_fail" end
    off[i] = shoot(c .. "_off", i)
    if not off[i] then emit(("%s NOVIEW view %d gave no image"):format(c, i)); return "card_fail" end
    -- The noise floor, measured and not assumed: a second shot of the same view with nothing changed. Every number
    -- below is a difference of two pictures taken seconds apart, so a reading near this one means nothing.
    local again = shoot(c .. "_off2", i)
    if again then
      local n = diff(off[i], again, mask[i], nil, clip[i])
      noise[i] = ("in=%s out=%s"):format(n.inside, n.outside)
    end
  end
  -- The card really changed: this card's picture against the one before it. Identical means the reader kept the old
  -- character -- a dirty card switch, reported, not worked around with a restart.
  if previous_off then
    local mean = diff(previous_off, off[1], nil, nil, clip[1]).mean
    if (tonumber(mean) or 99) < 1 then emit(("%s SAMEASPREV mean=%s (the reader did not change character)"):format(c, mean)) end
  end
  previous_off = off[1]
  emit(("%s NOISE front %s | side %s (two shots, nothing changed)"):format(c, noise[1] or "?", noise[2] or "?"))

  call("ui_exec", '{"command":"ok.ForegroundThrough 0.5"}')
  for _, n in ipairs(nears) do
    -- A step is either a value for ok.ForegroundNear, or "occ0" / "occ1" for ok.ForegroundOcclusion with Near left at
    -- its shipped 12: the occlusion photo is the other way of answering "is the thing in front of her eye hair?", and
    -- it is measured on the same two views, with the same circles and the same noise floor (2026-12-01).
    if n:sub(1, 3) == "occ" then call("ui_exec", ('{"command":"ok.ForegroundOcclusion %s"}'):format(n:sub(4)))
    else call("ui_exec", ('{"command":"ok.ForegroundNear %s"}'):format(n)) end
    sleep(1)
    local tag = ("%s_on%s"):format(c, (n:gsub("%.", "p")))
    local on, bad = {}, false
    for i, view_yaw in ipairs({ yaw, yaw + 90 }) do
      aim(view_yaw, focus)
      on[i] = shoot(tag, i)
      if not on[i] then bad = true end
    end
    if bad then emit(("%s FG near=%s NOVIEW"):format(c, n))
    else
      local marks = args.mark and { ("%s/%s_front_mark.png"):format(args.images, tag), ("%s/%s_side_mark.png"):format(args.images, tag) } or {}
      local f = diff(off[1], on[1], mask[1], marks[1], clip[1])
      local s = diff(off[2], on[2], mask[2], marks[2], clip[2])
      local STALE = 20000
      local stale = (tonumber(f.outside) or 0) > STALE or (tonumber(s.outside) or 0) > STALE
      emit(("%s FG near=%s front_in=%s front_out=%s side_in=%s side_out=%s front_tile=%s side_tile=%s%s")
        :format(c, n, f.inside, f.outside, s.inside, s.outside, f.tile, s.tile,
          stale and " STALE_VIEW (shot before the view finished turning; do not use this row)" or ""))
    end
  end
  -- Back to the shipped values so the next card is measured from the same place.
  call("ui_exec", '{"command":"ok.ForegroundNear 12"}')
  call("ui_exec", '{"command":"ok.ForegroundOcclusion 1"}')
  call("ui_exec", '{"command":"slomo 1"}')
  emit(("%s RESULT pass retries=%d"):format(c, retries))
  return "pass"
end

os.execute(('if not exist "%s" mkdir "%s"'):format(args.images:gsub("/", "\\"), args.images:gsub("/", "\\")))
slot("claim", "foreground eye sweep, one reader for " .. #cards .. " cards", "--wait")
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
        slot("claim", "foreground eye sweep, carrying on at " .. cards[i + 1], "--wait")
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
