-- Card reader shots at the cameras of a KK (Koikatsu 1) CharaStudio run (Tools/GamePoseProbe/run_kk_card_shot.lua), so
-- the two can be laid side by side at full size (B line of Docs/KK_CARD_COMPAT_PLAN_20261203.md, E tree).
--
--   Tools\lua\lua.exe Tools\kk_reader_shots.lua --ref Saved/Tests/<probe tag> --cards <folder of c01.png..> --game <KK install>
--       --out Saved/Tests/<tag> [--views full,head,torso,back] [--scale 100] [--offset 0] [--k 1000] [--only 1,3] [--lane f-yvonne]
--
-- Both sides are orthographic (AGENTS.md: comparing with the original, use orthographic on both sides). The probe
-- writes each view's centre (Unity metres) and orthographic size (half the visible height); the reader camera is put
-- at focus z = scale * y + offset (UE cm), x = -scale * x, ortho_width = k * scale * size / 500, where k is the
-- reader's pixels per (cm of ortho width x cm): measured, not assumed (the 1600 px screenshot is not ortho_width wide,
-- 2026-12-03). --calibrate shoots the full view three times (as given, focus z + 10, ortho_width x 1.25) and prints the
-- figure's pixel box in each and in the probe's picture, from which scale/offset/k follow.
-- The reader's ortho_width spans the window's HEIGHT (1000 px: bone screen positions from reader_call measure give
-- 1000/w px per cm on both axes, 2026-12-04), and the probe's picture is 1000 px for 2 x size: so both sides have the
-- same px per cm when w = 200 * size, i.e. k = 1000 (k = 1000 x reader height / probe height in general). The 980 used
-- through 2026-12-04 came from fitting the figure's box (hair included) and made every reader shot 2.04 % too large.
--
-- The reader is started through ok-game-mcp (reader_launch, lane marker), its game folder set to --game with
-- ok.ReaderScreen gameroot and set back to what it was at the end. Every command's answer is read: a card that did not
-- open, a camera that did not take, a screenshot that did not come back print FAIL / noshot, never a number.
local ok = require "ok"
local path, json, image = ok.path, ok.json, require("ok.image")

-- [OKGameRoot] Root=<value> in the reader's GameUserSettings.ini (KKGameRoot.cpp), written while no reader runs;
-- "default" removes the key as `ok.ReaderScreen gameroot default` does. Other lines are kept as they are.
local function write_root_ini(ini, value)
  local f = io.open(ini, "rb")
  local text = f and f:read("a") or ""
  if f then f:close() end
  local out, in_section, done = {}, false, false
  for line in (text .. "\n"):gmatch("(.-)\r?\n") do
    local section = line:match("^%[(.-)%]%s*$")
    if section then
      if in_section and not done and value ~= "default" then out[#out + 1] = "Root=" .. value; done = true end
      in_section = section == "OKGameRoot"
      out[#out + 1] = line
    elseif in_section and line:match("^Root=") then
      if value ~= "default" then out[#out + 1] = "Root=" .. value end
      done = true
    else
      out[#out + 1] = line
    end
  end
  while out[#out] == "" do out[#out] = nil end
  if in_section and not done and value ~= "default" then out[#out + 1] = "Root=" .. value; done = true end
  if not done and value ~= "default" then out[#out + 1] = "[OKGameRoot]"; out[#out + 1] = "Root=" .. value end
  local w = io.open(ini, "wb")
  if not w then return false end
  w:write(table.concat(out, "\r\n") .. "\r\n"); w:close()
  return true
end

local function main()
  -- Every FAIL / noshot line is counted and any of them makes the exit code non-zero (2026-12-04: a run whose reader
  -- died printed FAIL for 11 of 12 cards and still exited 0, so anything reading the exit code saw a pass).
  local real_print, failed, failed_n, other_fails, tried = print, {}, 0, 0, 0
  local ambg_landed = {}
  print = function(...)
    local parts = {}
    for i = 1, select("#", ...) do parts[i] = tostring((select(i, ...))) end
    local s = table.concat(parts, "\t")
    if s:find("FAIL", 1, true) or s:find("%f[%w]noshot%f[%W]") then
      local tag = s:match("^(Card%d+)\t")
      if tag then
        if not failed[tag] then failed[tag] = true; failed_n = failed_n + 1 end
      else
        other_fails = other_fails + 1
      end
    end
    return real_print(...)
  end
  local p = ok.args.parser("Card reader shots matching a KK CharaStudio probe run")
  p:opt("--ref", { help = "the KK probe run (required unless --card-list with --auto-views)" })
  p:opt("--cards", { help = "folder of c01.png.. (required unless --card-list)" })
  p:opt("--card-list", { help = "TSV of <tag>\\t<absolute card path>: cards without a KK probe run (e.g. the KKS k02..k12)" })
  p:opt("--auto-views", { help = "name=ortho_width[,name=ortho_width]: front views at the reader's own focus, no --ref needed" })
  p:opt("--exec", { help = "console command(s) run after each open (after the blink freeze), ';;'-separated; each whole answer goes to <tag>.execN.txt" })
  p:opt("--variants", { help = "'label=command;;label=command': after each view's shot, run each command (they stack) and shoot <view>.<label>.png" })
  p:flag("--widgets", { help = "after each open, write reader_call controls and ui_widgets whole to <tag>.controls.txt / .widgets.txt" })
  p:opt("--control", { help = "'key=value;;key=value': reader controls set after each open (e.g. the outfit), read back before shooting" })
  p:opt("--game", { required = true })
  p:opt("--root-after", { help = "the reader's game folder to set back at the end (a folder or 'default'); without it, the one read at start" })
  p:opt("--out", { required = true })
  p:opt("--views", { default = "full,head,torso,back" })
  p:opt("--yaw-sign", { default = "1", help = "sign applied to a probe view's turn (not 0/180) when it becomes the reader's yaw" })
  p:opt("--scale", { default = "100" })
  p:opt("--offset", { default = "0" })
  p:opt("--offset-x", { default = "0" })
  p:opt("--k", { default = "1000" })
  p:opt("--focus-y", { default = "-37.18" })
  p:opt("--only", { help = "comma-separated card numbers (1-based)" })
  p:opt("--lane", { default = "f-yvonne" })
  p:opt("--mcp", { default = "Tools/ok-game-mcp/target/release/ok-game-mcp.exe" })
  p:flag("--calibrate")
  p:flag("--no-freeze-blink", { help = "leave the reader's automatic blink on (the reverse test of the blink freeze)" })
  p:flag("--no-warmup", { help = "do not open the first card once before shooting (the reverse test of the warm-up rule)" })
  p:opt("--check", { nargs = "+", help = "only test these PNGs with the bare-view guard and exit" })
  p:opt("--register-check", { nargs = "+", help = "<probe png> [<reader png> <guard dy>]: the sub-pixel registration's reverse test (known shifts of the probe picture must come back within 0.1 row), then the real pair's registration; exits" })
  p:opt("--bg-hi", { default = "155", help = "the bare-view guard's upper bound per channel; the background is brighter with the display LUT off (OK_NO_LUT=1: 154,162,158), so those runs pass 170" })
  p:opt("--launch-env", { help = "NAME=VALUE[;NAME=VALUE...] set for the reader only (e.g. OK_BASE_LIBRARY=X:/none: no base library, so an original card opens from the game folder as the CLI does)" })
  p:opt("--launch-extra", { help = "';;'-separated arguments for the reader itself (reader_launch extra), e.g. -ini:Game:[OpenKoikatsu.CharacterDisplay]:EnableShadows=True" })
  local a = p:parse(arg)
  local scale, offset, offx, K, fy = tonumber(a.scale), tonumber(a.offset), tonumber(a.offset_x), tonumber(a.k), tonumber(a.focus_y)
  local out = path.abs(a.out)
  path.mkdir(out)
  local mcp = path.abs(a.mcp)
  local pid

  local function json_arg(s)
    local t, i = {}, 1
    while i <= #s do
      local c = s:byte(i)
      if c < 0x80 then t[#t + 1] = string.char(c); i = i + 1
      else
        local n = c >= 0xF0 and 4 or c >= 0xE0 and 3 or 2
        local cp = c & (n == 2 and 0x1F or n == 3 and 0x0F or 0x07)
        for k = 1, n - 1 do cp = (cp << 6) | (s:byte(i + k) & 0x3F) end
        t[#t + 1] = ("\\u%04x"):format(cp); i = i + n
      end
    end
    return '"' .. table.concat(t):gsub('"', '\\"') .. '"'
  end
  -- One call; the whole answer text, and false when ok-game-mcp exited non-zero (a refusal, a tool error).
  local function call(tool, body)
    local text = json.encode(body)
    local env = ""
    if tool == "reader_launch" and a.launch_env then
      -- NAME=VALUE[;NAME=VALUE...]: OK_GAME_ROOT and an experiment's switch together (2026-12-04, the five arms).
      for pair in a.launch_env:gmatch("[^;]+") do
        if not pair:match("^[%w_]+=[^&|\"]*$") then error("--launch-env: expected NAME=VALUE[;NAME=VALUE...], got " .. pair, 0) end
        env = env .. "set " .. pair .. "&& "
      end
    end
    local h = io.popen(('%sset OK_GAME_PID=%s&& "%s" call %s %s 2>&1'):format(env, pid or "", mcp, tool, json_arg(text)))
    local answer = h:read("a"); local good = h:close()
    return answer, good and not answer:match("^Error:")
  end
  local function state()
    local t = call("reader_call", { action = "state" })
    local body = t:match("(%b{})")
    return body and json.decode(body) or nil, t
  end
  local function wait_idle(seconds)
    local until_ = ok.time.time() + (seconds or 400)
    while ok.time.time() < until_ do
      local s = state(); if s and s.busy == false then return s end
      ok.time.sleep(1)
    end
    return nil
  end
  -- The 3D view's background is the flat gray the camera clears to; a corner that is not means a panel, a progress
  -- bar or another screen is in the picture (2026-12-04, E's reader: 5 of 12 `ui:false` shots had the UI or the
  -- street-heroine list in them).
  -- 2026-12-08 (ledger 264-20): with the display LUT off the clear color is 154,162,158, so g>155 rejected all 7 clean
  -- shots of every OK_NO_LUT=1 run as "ui-visible" -- the bound was calibrated on the LUT-on gray only. It is raised only
  -- when asked (--bg-hi), so a default run still guards the same band.
  local BG_HI = tonumber(a.bg_hi) or 155
  local function bare_view(file)
    local img = image.load(file, "RGB")
    -- Only the top corners: the panels reach them in every layout, and a close-up's bottom corners can be her arms.
    for _, c in ipairs({ { 2, 2 }, { img.width - 3, 2 } }) do
      local r, g, b = img:get(c[1], c[2])
      if r < 120 or r > BG_HI or g < 120 or g > BG_HI or b < 120 or b > BG_HI or math.abs(r - b) > 12 then return false, ("%d,%d,%d"):format(r, g, b) end
    end
    return true
  end
  -- What the reader is still doing: OKBusy's running jobs as `ok.ReaderScreen state` prints them ("busy=-" when none,
  -- else "label 12.3s stage..."). Every noshot of the 2026-12-04 04:3x run had busy=整理動畫清單 while
  -- `reader_call state` already said busy:false, so that flag is not enough to know when to press the shutter.
  local function screen_busy()
    local t = call("ui_exec", { command = "ok.ReaderScreen state" })
    local b = t:match("busy=(.-) looks=%d+ notice=") or t:match("busy=(.-) notice=") -- `looks=` stands between since 2026-12-23
    if not b then return "unreadable: " .. t:gsub("%s+", " "):sub(1, 120) end -- never read as idle
    if b == "-" then return nil end
    return b
  end
  local function shot(file)
    local why = "no screenshot"
    -- Wait for the reader to finish what it is doing (up to 180 s); a timeout is a noshot that says which stage.
    local busy, t0 = screen_busy(), ok.time.time()
    local first = busy
    while busy and ok.time.time() < t0 + 180 do ok.time.sleep(2); busy = screen_busy() end
    if first then print(("  waited %.0f s for: %s"):format(ok.time.time() - t0, first)) end
    if busy then return false, "still busy after 180 s: " .. busy end
    -- 5 tries, waiting 1..4 s between them: 3 tries 1 s apart left whole cells as noshot (2026-12-04: c01 default B,
    -- c09 OK_ME_NORMAL_SRGB=1), every rejected frame the same known cause (the UI still drawn in a ui=false shot).
    for try = 1, 5 do
      local t = call("ui_screenshot", { ui = false })
      local png = t:match("([A-Za-z]:/[^\"%s]+%.png)")
      if png then
        local ok_, corner = bare_view(png)
        if ok_ then
          path.copy(png, file)
          -- The frame the picture was read back on (OKGameControl /screenshot writes <png>.frame in that frame). Two
          -- shots byte-identical from the same frame index read as a floor of 0 (2026-12-08, c11 torso, ERROR_LOG
          -- 264-31): printed per shot so a pair can be told apart. Not there within 5 s: "unread", never a number.
          local frame, t1 = nil, ok.time.time()
          repeat
            local h = io.open(png .. ".frame", "r")
            if h then frame = h:read("l"); h:close() end
            if not frame then ok.time.sleep(0.2) end
          until frame or ok.time.time() > t1 + 5
          if frame then
            local fh = io.open(file .. ".frame", "w"); fh:write(frame, "\n"); fh:close()
            local n = tonumber(frame:match("^frame=(%d+)"))
            print(("  %s %s mod8=%s"):format(file, frame, n and tostring(n % 8) or "?"))
          else
            print(("  %s frame=unread (no %s.frame)"):format(file, png))
          end
          return true
        end
        why = "ui-visible corner " .. corner .. " busy=" .. (screen_busy() or "-")
        -- Kept, not thrown away: a frame the guard rejected while the reader was idle (2026-12-04, 3 of them) is either
        -- a real short-lived overlay or a misjudging guard, and only the picture tells which.
        -- Answered 2026-12-04 06:0x: all 4 rejected frames held the whole reader UI (both side panels, the missing-mod
        -- notice) although `ui = false` was asked and busy was "-" -- so a ui=false screenshot taken right away can still
        -- carry the UI, and any single shot without this corner guard may hide it silently. Keep the guard.
        -- In `why`, "busy=-" means OKBusy's job list was EMPTY (OKReaderScreen.cpp BusyState returns "-" for no jobs);
        -- a state that could not be read prints "busy=unreadable: ..." instead (screen_busy never reads that as idle).
        local rejected = file:gsub("%.png$", ("." .. "rejected-%d.png"):format(try))
        path.copy(png, rejected)
        print(("  rejected %d: %s -> %s"):format(try, why, rejected))
      end
      ok.time.sleep(try)
    end
    return false, why
  end
  if a.check then
    -- --check <png>...: run only the bare-view guard on existing shots (its reverse test).
    for _, f in ipairs(a.check) do local good, corner = bare_view(f); print((good and "bare\t" or ("UI\t" .. corner .. "\t")) .. f) end
    return
  end
  -- The figure's pixel box: pixels that differ from the corner (the background) by more than 40 in R+G+B, every 2nd.
  local function box(file)
    local img = image.load(file, "RGB")
    local br, bg, bb = img:get(4, 4)
    local x0, y0, x1, y1 = img.width, img.height, -1, -1
    for y = 0, img.height - 1, 2 do for x = 0, img.width - 1, 2 do
      local r, g, b = img:get(x, y)
      if math.abs(r - br) + math.abs(g - bg) + math.abs(b - bb) > 40 then
        if x < x0 then x0 = x end; if x > x1 then x1 = x end; if y < y0 then y0 = y end; if y > y1 then y1 = y end
      end
    end end
    if x1 < 0 then return nil end
    return { x0, y0, x1, y1 }
  end

  -- Sub-pixel vertical registration (2026-12-12, ERROR_LOG 264-274-F addendum 238): the frame guard's dy above is the
  -- difference of the two silhouette tops, sampled every 2nd row (so always even) on the top hair point; it was off by
  -- 1.0-1.3 rows on c01 / c06 / c07 and that offset was read as "our eyeline sits 1-2 rows low". This finds the shift s
  -- with ours(x, y + s) = probe(x, y) by zero-mean normalised correlation of luma, in several bands of the probe's silhouette box that
  -- stay away from the eyes (hair top, below the eyes, chin), to 0.02 row, and reports every band:
  -- only a small spread is a registration to trust. Reported, never used to move anything.
  local function luma_rows(get, w, ylo, yhi)
    local G = {}
    for y = ylo, yhi do
      local row = {}
      for x = 0, w - 1 do row[x] = get(x, y) end
      G[y] = row
    end
    return G
  end
  local function register_fn(getA, getB, w, h, bx, s0, s1)
    local bw, bh = bx[3] - bx[1], bx[4] - bx[2]
    local xa, xb = math.max(0, math.floor(bx[1] + 0.2 * bw)), math.min(w - 1, math.floor(bx[3] - 0.2 * bw))
    local bands = {}
    for _, f in ipairs({ { "hair", 0.0, 0.12 }, { "mid", 0.55, 0.70 }, { "low", 0.70, 0.88 } }) do
      local ya = math.floor(bx[2] + f[2] * bh) + 1
      local yb = math.min(math.floor(bx[2] + f[3] * bh), h - 2)
      if ya + math.min(s0, 0) >= 0 and yb + math.max(s1, 0) + 1 <= h - 1 and yb - ya >= 8 then
        bands[#bands + 1] = { f[1], ya, yb }
      end
    end
    local out = {}
    local c = math.floor((s0 + s1) / 2)
    local R = math.max(c - s0, s1 - c)
    for _, b in ipairs(bands) do
      local A = luma_rows(getA, w, math.max(0, b[2] - R), math.min(h - 1, b[3] + R))
      local B = luma_rows(getB, w, math.max(0, b[2] + c - R), math.min(h - 1, b[3] + c + R))
      local n = (b[3] - b[2] + 1) * (xb - xa + 1)
      local function lerp_row(T, yy)
        local yi = math.floor(yy)
        return T[yi], T[yi + 1] or T[yi], yy - yi
      end
      -- Zero-mean normalised correlation at shift s = c + r. Both sides are resampled half way (probe at y - r/2,
      -- ours at y + c + r/2), so both carry the same interpolation blur at every r: resampling only one side blurs it
      -- more between rows than on them and pulls the answer toward whole rows (up to 0.16 row; the reverse test below
      -- caught it). A gain or an offset between the two pictures' brightness does not move it.
      local function ncc(r)
        local sa, sb, saa, sbb, sab = 0, 0, 0, 0, 0
        for y = b[2], b[3] do
          local a0, a1, fa = lerp_row(A, y - r / 2)
          local b0, b1, fb = lerp_row(B, y + c + r / 2)
          if not (a0 and b0) then return -math.huge end
          for x = xa, xb do
            local av = a0[x] * (1 - fa) + a1[x] * fa
            local bv = b0[x] * (1 - fb) + b1[x] * fb
            sa, sb, saa, sbb, sab = sa + av, sb + bv, saa + av * av, sbb + bv * bv, sab + av * bv
          end
        end
        local cov = sab - sa * sb / n
        return cov / math.sqrt((saa - sa * sa / n) * (sbb - sb * sb / n) + 1e-12)
      end
      local best, br = -math.huge, 0
      for r = s0 - c, s1 - c do local v = ncc(r); if v > best then best, br = v, r end end
      local sub = br
      for k = -50, 50 do
        local r = br + k * 0.02
        if k ~= 0 and r >= s0 - c and r <= s1 - c then local v = ncc(r); if v > best then best, sub = v, r end end
      end
      out[#out + 1] = { name = b[1], s = c + sub }
    end
    return out
  end  local function luma_getter(img)
    return function(x, y) local r, g, b = img:get(x, y); return 0.299 * r + 0.587 * g + 0.114 * b end
  end
  local function register(ref, file, ob, dy0)
    local A, B = image.load(ref, "RGB"), image.load(file, "RGB")
    local res = register_fn(luma_getter(A), luma_getter(B), A.width, A.height, ob, dy0 - 6, dy0 + 6)
    if #res == 0 then return nil end
    local lo, hi, sum, parts = math.huge, -math.huge, 0, {}
    for _, r in ipairs(res) do
      lo, hi, sum = math.min(lo, r.s), math.max(hi, r.s), sum + r.s
      parts[#parts + 1] = ("%s %.2f"):format(r.name, r.s)
    end
    return sum / #res, hi - lo, table.concat(parts, ", ")
  end
  if a.register_check then
    -- --register-check <probe png> [<reader png> <guard dy>]: the registration's reverse test. A copy of the probe
    -- picture shifted by a known fraction of a row (linear between rows) must come back within 0.1 row; then, if a
    -- reader picture is given, print the real pair's registration next to the guard's dy.
    local ref = a.register_check[1]
    local A = image.load(ref, "RGB")
    local getA, ob = luma_getter(A), box(ref)
    -- Known sub-row shifts d, made so that both test pictures carry the same interpolation blur: the first is the
    -- probe picture resampled at y + d/2, the second at y - d/2 (linear between rows; the two fractions mirror each
    -- other), so the second is the first moved by exactly d. Resampling only one of them would blur it more and test
    -- the blur, not the registration.
    local bad = 0
    local function resampled(off)
      return function(x, y)
        local t = y + off
        local y0 = math.floor(t)
        local f = t - y0
        if y0 < 0 or y0 + 1 >= A.height then return 0 end
        return getA(x, y0) * (1 - f) + getA(x, y0 + 1) * f
      end
    end
    for _, d in ipairs({ 2.4, -1.7, 0.5, 2.6 }) do
      local res = register_fn(resampled(d / 2), resampled(-d / 2), A.width, A.height, ob, -6, 6)
      for _, r in ipairs(res) do
        local good = math.abs(r.s - d) <= 0.1
        if not good then bad = bad + 1 end
        print(("register-check shift %.2f band %s found %.2f %s"):format(d, r.name, r.s, good and "ok" or "FAIL"))
      end
      if #res == 0 then bad = bad + 1; print(("register-check shift %.2f FAIL no band fits"):format(d)) end
    end    if a.register_check[2] then
      local dy0 = tonumber(a.register_check[3] or "0")
      local rs, spread, parts = register(ref, a.register_check[2], ob, dy0)
      print(("register pair: guard dy %d, register dy %s spread %s (%s)"):format(dy0, rs and ("%.2f"):format(rs) or "none",
        spread and ("%.2f"):format(spread) or "-", parts or ""))
    end
    os.exit(bad == 0 and 0 or 1)
  end

  local cards, card_path, card_tag = {}, {}, {}
  if a.card_list then
    for line in io.lines(a.card_list) do
      local t, f = line:match("^([^\t]+)\t(.+)$")
      if t then cards[#cards + 1] = f; card_path[f] = f:gsub("\\", "/"); card_tag[f] = t end
    end
    if #cards == 0 then error("--card-list: no <tag>\\t<path> line in " .. a.card_list, 0) end
  else
    if not a.cards then error("--cards or --card-list is required", 0) end
    for _, name in ipairs(path.list(a.cards)) do if name:lower():match("^c%d+%.png$") then cards[#cards + 1] = name end end
  end
  if not a.auto_views and not a.ref then error("--ref is required unless --auto-views", 0) end
  local auto
  if a.auto_views then
    auto = {}
    -- name=width, or name=width@fx:fy:fz:yaw[:tpose]: a fixed orthographic camera (focus in UE cm, distance 300), so a
    -- shot made at a known framing (e.g. the 2026-12-02 head close-up) can be repeated exactly.
    for spec in a.auto_views:gmatch("[^,]+") do
      local n, w, at = spec:match("^%s*([^=]+)=([%d.]+)@?(.*)$")
      if n then
        local v = { name = n, w = tonumber(w) }
        if at ~= "" then
          local fx, fy, fz, yaw, tp = at:match("^([%-%d.]+):([%-%d.]+):([%-%d.]+):([%-%d.]+):?(%a*)$")
          if not fx then error("--auto-views: expected name=width@fx:fy:fz:yaw[:tpose], got " .. spec, 0) end
          v.focus = { tonumber(fx), tonumber(fy), tonumber(fz) }; v.yaw = tonumber(yaw); v.tpose = tp == "tpose"
        end
        auto[#auto + 1] = v
      end
    end
    if #auto == 0 then error("--auto-views: expected name=width[,name=width]", 0) end
    a.views = table.concat((function() local t = {} for _, v in ipairs(auto) do t[#t + 1] = v.name end return t end)(), ",")
  end
  local function abs_card(name) return card_path[name] or path.abs(path.join(a.cards, name)):gsub("\\", "/") end
  local only
  if a.only then only = {}; for n in a.only:gmatch("%d+") do only[tonumber(n)] = true end end
  local wanted = {}
  for v in a.views:gmatch("[^,]+") do wanted[v] = true end

  local launch = { lane = a.lane, no_build = true, force = true }
  if a.launch_extra then
    launch.extra = {}
    for arg_ in (a.launch_extra .. ";;"):gmatch("(.-);;") do if arg_ ~= "" then launch.extra[#launch.extra + 1] = arg_ end end
  end
  local r = call("reader_launch", launch)
  pid = r:match('"pid":%s*(%d+)')
  if not pid then error("reader_launch: " .. r, 0) end
  print("reader pid " .. pid)
  local reader_log = (r:match('"log":%s*"(.-)"') or ""):gsub("\\\\", "/")
  -- Which experiment these pictures belong to stays in the run's own output, not in anyone's memory.
  print("launch env: " .. (a.launch_env or "<none>") .. "  launch extra: " .. (a.launch_extra or "<none>")
    .. "  warmup: " .. (a.no_warmup and "off" or "on"))
  local before
  local okv, err = xpcall(function()
    -- "gameroot=<folder> user=yes|no" (OKReaderScreen.cpp): a folder that was not the user's own goes back to "default".
    -- reader_launch can return while the UI channel is not listening yet: the 4th "no game answers on the UI
    -- channel" of 2026-12-12 stopped the reader 5 s after launch with its log still in engine init (264-274-F
    -- addendum 39). So the first question is retried for up to 60 s, each retry printed; it still fails if the
    -- channel never answers.
    local g, root, user
    local t_first = ok.time.time()
    while true do
      g = call("ui_exec", { command = "ok.ReaderScreen gameroot" })
      root, user = g:match("gameroot=(.-) user=(%a+)")
      if root or ok.time.time() > t_first + 60 then break end
      print(("UI channel not answering yet (%.0f s after launch), retrying"):format(ok.time.time() - t_first))
      ok.time.sleep(3)
    end
    if not root then error("cannot read the reader's game folder: " .. g, 0) end
    before = user == "yes" and root or "default"
    print("game root before: " .. root .. " user=" .. user)
    -- A run stopped from outside (2026-12-08: TaskStop on the lua process) never reaches the restore below, and the
    -- next run then reads the KK folder as "before" and restores to it. --root-after names the value to go back to
    -- before the run starts, whatever the reader holds now; without it, a "before" equal to --game is called out.
    if root:gsub("\\", "/"):lower() == a.game:gsub("\\", "/"):lower() then
      print("WARN game root before is already --game: an earlier run did not restore it" .. (a.root_after and "" or "; pass --root-after"))
    end
    if a.root_after then before = a.root_after; print("game root after the run: " .. before .. " (--root-after)") end
    local s = call("ui_exec", { command = "ok.ReaderScreen gameroot " .. a.game })
    local now = s:match("gameroot=(.-) user=")
    if not now or now:gsub("\\", "/"):lower() ~= a.game:gsub("\\", "/"):lower() then error("game folder not set: " .. s, 0) end
    print("game root set: " .. s:gsub("%s+", " "):sub(1, 200))
    call("ui_exec", { command = "ok.ForgeAlphaDepth 1" })
    -- The first card of a run is opened once without shooting: Card01 full came back with the reader panel in the top
    -- corners (104,106,111) in all three runs of 2026-12-04, always as the first card. --no-warmup keeps the old
    -- behaviour (the reverse test of this rule).
    if not a.no_warmup then
      local first
      for i, name in ipairs(cards) do if not only or only[i] then first = name; break end end
      if first then
        local wcard = abs_card(first)
        local wo, wgood = call("reader_call", { action = "open", path = wcard, timeout_s = 500 })
        print(("warmup\t%s\t%s"):format(first, wgood and "opened" or ("FAIL " .. wo:gsub("%s+", " "):sub(1, 200))))
        wait_idle()
      end
    end
    for i, name in ipairs(cards) do
      if not only or only[i] then
        local tag = card_tag[name] or ("Card%02d"):format(i)
        tried = tried + 1
        local views = {}
        if auto then
          for _, v in ipairs(auto) do views[#views + 1] = { name = v.name, auto_w = v.w, focus = v.focus, yaw = v.yaw, tpose = v.tpose } end
        else
          for line in io.lines(path.join(a.ref, tag .. ".shots.tsv")) do
            local n, c, size, pitch = line:match("^view\t([^\t]+)\t([^\t]+)\t([^\t]+)\t([^\t]+)")
            if n then
              local x, y = c:match("^([^,]+),([^,]+)")
              views[#views + 1] = { name = n, x = tonumber(x), y = tonumber(y), size = tonumber(size), pitch = tonumber(pitch) }
            end
          end
        end
        local card = abs_card(name) -- the reader takes absolute paths only
        local o, opened = call("reader_call", { action = "open", path = card, timeout_s = 500 })
        -- A failed open answers load_failed (OKCharacterMCP.cpp, 4c8ac8a57) while the state's card already names the
        -- selected one, so the card check below cannot catch it: the answer is read here.
        if not opened then print(tag .. "\tFAIL open: " .. o:gsub("%s+", " "):sub(1, 300)) goto continue end
        local s = wait_idle()
        if not s then print(tag .. "\tFAIL open: still busy " .. o:sub(1, 200)) goto continue end
        call("reader_call", { action = "control_set", key = "control.LightingPresetCombo", value = "原作預設" })
        wait_idle(60)
        -- Bloom as it stands, per card, so an arm (OK_NO_BLOOM=1) is read back rather than assumed (ledger 一之三百五十):
        -- every post-process volume's bOverride_BloomIntensity and BloomIntensity. A volume the answer cannot be parsed
        -- for prints "unread", never a value.
        do
          local pp = call("ui_exec", { command = "getall PostProcessVolume Settings" })
          local n = 0
          for vol, body in pp:gmatch("PostProcessVolume ([^%s]-)%.Settings = (.-)\\r\\n") do
            n = n + 1
            local ov = body:match("bOverride_BloomIntensity=(%a+)")
            local bi = body:match("[,(]BloomIntensity=([%d.%-]+)")
            print(("%s\tbloom %s override=%s intensity=%s"):format(tag, vol:match("[^.:]+$") or vol, ov or "unread", bi or "unread"))
          end
          if n == 0 then print(tag .. "\tbloom unread: " .. pp:gsub("%s+", " "):sub(1, 200)) end
        end
        -- --widgets: the reader's controls (reader_call controls) and everything on screen (ui_widgets), whole, to files,
        -- to find a control's key before driving it.
        if a.widgets then
          for _, which in ipairs({ { "controls", "reader_call", { action = "controls" } }, { "widgets", "ui_widgets", {} } }) do
            local w = call(which[2], which[3])
            local wfile = path.join(out, ("%s.%s.txt"):format(tag, which[1]))
            path.write_text(wfile, (w:gsub("\\r\\n", "\n")))
            print(("%s\t%s %d chars -> %s"):format(tag, which[1], #w, wfile))
          end
        end
        -- --control "key=value[;;key=value]": set a reader control after the open (e.g. the outfit), wait for the reload,
        -- then read the control list back and print the line for that key. Not found in the read-back = FAIL, and the
        -- card is not shot (a picture of the wrong outfit would look like a pass).
        if a.control then
          local bad = false
          for spec in (a.control .. ";;"):gmatch("(.-);;") do
            local key, value = spec:match("^%s*([^=]-)%s*=%s*(.-)%s*$")
            if key and key ~= "" then
              -- key=#N: the Nth choice (from 0) of the control's own list, so a non-ASCII choice ("服裝 4") never has to
              -- cross the command line.
              local pick = value:match("^#(%d+)$")
              if pick then
                local before = call("reader_call", { action = "controls" })
                local kat = before:find('"' .. key .. '"', 1, true)
                -- choices come before the key inside the same object: take the last "choices" list before the key.
                local list
                if kat then
                  local head = before:sub(math.max(1, kat - 2000), kat)
                  for l in head:gmatch('"choices":%s*(%b[])') do list = l end
                end
                local choices = {}
                if list then for c in list:gmatch('"([^"]*)"') do choices[#choices + 1] = c end end
                value = choices[tonumber(pick) + 1]
                if not value then print(("%s\tFAIL control: %s has no choice #%s (%d choices)"):format(tag, key, pick, #choices)) goto continue end
              end
              local num = tonumber(value)
              local r, good = call("reader_call", { action = "control_set", key = key, value = num or value })
              wait_idle(500)
              local back = call("reader_call", { action = "controls" })
              local at = back:find('"' .. key .. '"', 1, true)
              local got = at and back:sub(at, at + 600):match('"value":%s*"([^"]*)"')
              if got == nil and at then got = back:sub(at, at + 600):match('"value":%s*([%-%d%.]+)') end
              print(("%s\tcontrol %s=%s -> %s%s | read back value=%s"):format(tag, key, value, good and "" or "FAILED ",
                r:gsub("%s+", " "):sub(1, 160), got and ('"' .. got .. '"') or "NOT FOUND"))
              if not good or got ~= value then bad = true end
            end
          end
          if bad then print(tag .. "\tFAIL control: not set or not read back, not shot") goto continue end
        end
        for _ = 1, 3 do
          local st = state()
          if st and st.preview_ticking then call("reader_call", { action = "action", command = "pause" }); ok.time.sleep(0.5) end
        end
        -- Eyes held open: the reader blinks on its own clock, so two runs of the same card differed only in the eyelid
        -- tile (2026-12-04 c01/c02: 156/178 px). ok.Reader.AutoBlink acts on the character on screen, so it is set
        -- again after every open; its log line ("ok.Reader.AutoBlink 0 (eyes held open)") is the proof it ran.
        if not a.no_freeze_blink then
          local fb = call("ui_exec", { command = "ok.Reader.AutoBlink 0" })
          print(("%s\tblink held open: %s"):format(tag, fb:gsub("%s+", " "):sub(1, 120)))
          ok.time.sleep(0.5)
        end
        if a.exec then
          -- Several commands separated by ";;", each answer to its own file.
          local n = 0
          for cmd in (a.exec .. ";;"):gmatch("(.-);;") do
            cmd = cmd:match("^%s*(.-)%s*$")
            if cmd ~= "" then
              n = n + 1
              local ex, exgood = call("ui_exec", { command = cmd })
              -- Whole answer to a file, never cut: printing it cut at 8000 chars dropped the end of every `ok.Mat show`
              -- answer (2026-12-04, all six at 8048 chars, no closing "ok N material slot(s)"), and the body could be in
              -- the part that was cut. The printed line says whether the command's own last line came back.
              local exfile = path.join(out, ("%s.exec%d.txt"):format(tag, n))
              path.write_text(exfile, cmd .. "\n" .. (ex:gsub("\\r\\n", "\n")))
              local last = ex:match("(ok %d+ [%w%s()]+)") or ex:match("(OK parts listed=%d+)") or ex:match("(failed[^\\\"]*)")
              -- A cvar or command this build does not have is a reading ("absent"), not a failed arm: it used to print
              -- FAILED and turn every card of the run into a failure (R41-5, 2026-12-09 r.PostProcessAAQuality 6/6).
              if ex:find("not a known command", 1, true) then
                print(("%s\texec %s -> absent (not a command or cvar in this build) -> %s"):format(tag, cmd, exfile))
              else
                print(("%s\texec %s -> %s%d chars, end: %s -> %s"):format(tag, cmd, exgood and "" or "FAILED ", #ex,
                  last or "NO closing line (cut or failed)", exfile))
              end
            end
          end
        end
        -- OK_ARM_AMBSHADOW: what landed at the downstream end (every body MID), not only what the arm says it set
        -- (ERROR_LOG 264-71: a guard that reads one end is consistent with "set" and "landed" disagreeing). Checked
        -- against the arm's own "set" values from the reader log at the end of the run.
        if (a.launch_env or ""):match("OK_ARM_AMBSHADOW=") then
          local mat = call("ui_exec", { command = "ok.Mat show o_body_a" })
          local seen, list = {}, {}
          for v in mat:gmatch("v _ambientshadowG = ([%d%.%-]+ [%d%.%-]+ [%d%.%-]+ [%d%.%-]+)") do
            if not seen[v] then seen[v] = true; list[#list + 1] = v end
          end
          print(("%s\tarm landed (MID) _ambientshadowG: %s"):format(tag, #list > 0 and table.concat(list, " | ") or "unread"))
          if #list == 0 then print(tag .. "\tFAIL arm landed: no _ambientshadowG in ok.Mat show o_body_a") end
          for _, v in ipairs(list) do ambg_landed[#ambg_landed + 1] = { tag = tag, v = v } end
        end
        local st = state()
        local loaded = st and (st.card or st.card_path or st.path) or "?"
        print(("%s\t%s\tloaded=%s\tticking=%s"):format(tag, name, tostring(loaded), tostring(st and st.preview_ticking)))
        -- The reader can stay on the previous card (2026-12-04: c07 asked, C000 shown): never shoot someone else.
        if tostring(loaded):gsub("\\", "/"):lower() ~= card:lower() then
          print(("%s\tFAIL open: reader shows %s, open answered %s"):format(tag, tostring(loaded), o:gsub("%s+", " "):sub(1, 300)))
          goto continue
        end
        for _, v in ipairs(views) do
          if wanted[v.name] then
            local runs = { { suffix = "", dz = 0, wk = 1 } }
            if a.calibrate and v.name == "full" then runs[#runs + 1] = { suffix = "-dz10", dz = 10, wk = 1 }; runs[#runs + 1] = { suffix = "-w125", dz = 0, wk = 1.25 } end
            for _, run in ipairs(runs) do
              local z, w, cam
              if v.auto_w then
                -- No probe camera: front, orthographic, at the reader's own focus (set when the card opened).
                z, w = 0, v.auto_w
                cam = { action = "camera", pitch = 0, yaw = 0, projection = "orthographic", ortho_width = w }
                if v.focus then cam.focus = v.focus; cam.distance = 300; cam.yaw = v.yaw end
                if v.tpose then cam.tpose = true end
              else
                z = scale * v.y + offset + run.dz
                w = K * scale * v.size / 500 * run.wk
                -- Probe views turned about the vertical (KKCardShot OK_KK_YAW, 264-86) keep their angle; --yaw-sign maps
                -- the probe's turn onto the reader's yaw (Unity x and UE x are opposite), checked by the silhouette fit.
                local yaw = (v.pitch == 180 or v.pitch == 0) and v.pitch or (v.pitch or 0) * tonumber(a.yaw_sign)
                cam = { action = "camera", focus = { -scale * v.x + offx, fy, z }, distance = 300, pitch = 0, yaw = yaw,
                  projection = "orthographic", ortho_width = w }
              end
              local c, good = call("reader_call", cam)
              ok.time.sleep(1.2)
              local after = state()
              local cw = after and after.camera and after.camera.ortho_width
              local file = path.join(out, tag .. ".shot-" .. v.name .. run.suffix .. ".png")
              if not good or not cw or math.abs(cw - w) > 0.01 or after.camera.projection ~= "orthographic" then
                print(("%s\t%s%s\tFAIL camera (asked w=%.3f, state %s) %s"):format(tag, v.name, run.suffix, w, tostring(cw), c:gsub("%s+", " "):sub(1, 160)))
              elseif not (function() local good, why = shot(file); if not good then print(("%s\t%s%s\tnoshot %s"):format(tag, v.name, run.suffix, tostring(why))) end; return good end)() then
                -- printed above
              elseif not (function()
                -- Framing guard (2026-12-08, ledger 264-16): a shot can pass the camera read-back and the corner guard
                -- and still be framed wrong (SH_On1a c01: EXIT=0, the camera stopped on the torso, head cut off, top y 0
                -- against the probe's 392; only that cell's launch-to-launch floor caught it). The silhouette's top y is
                -- compared with the probe picture of the same view: the normal gap on 7 cards was -38..+62 px, the bad
                -- frame -354, so more than FRAME_DY px is a misframe. The camera is sent again and the view retaken, at
                -- most twice; each rejected frame is kept as <file>.badframe-<n>.png. No probe picture of the same size
                -- prints that the guard did not run, it never passes silently.
                if v.auto_w then return true end
                local FRAME_DY = 150
                local ref = path.join(a.ref, tag .. ".shot-" .. v.name .. ".png")
                local ob = path.exists(ref) and box(ref)
                if not ob then print(("%s\t%s%s\tframe guard not run: no probe picture %s"):format(tag, v.name, run.suffix, ref)); return true end
                -- Size guard (2026-12-08, ledger 264-20): the reader's view changed size inside a run (LT_G1_1a and LT_G0_0a:
                -- c10..c12 came out 1136x696, an earlier LT_G0_1a frame 2247 wide, against the probe's 1600x1000) and the
                -- top-y test passed some of them, the floors then jumping to 20 hp. A shot whose size is not the probe's is a
                -- misframe too.
                local function dims(f) local im = image.load(f, "RGB"); return im.width, im.height end
                local pw, ph = dims(ref)
                for try = 0, 2 do
                  local rb = box(file)
                  local dy = rb and (rb[2] - ob[2])
                  local sw, sh = dims(file)
                  if sw ~= pw or sh ~= ph then
                    print(("%s\t%s%s\tframe size %dx%d, probe %dx%d"):format(tag, v.name, run.suffix, sw, sh, pw, ph))
                    rb = nil
                  end
                  if rb and math.abs(dy) <= FRAME_DY then
                    print(("%s\t%s%s\tframe ok dy=%d (probe top %d, reader top %d, tries %d)"):format(tag, v.name, run.suffix, dy, ob[2], rb[2], try))
                    -- The guard's dy is a silhouette-top difference on every 2nd row; comparisons across the two
                    -- pictures must use this registration instead (ERROR_LOG 264-274-F addendum 238).
                    local okr, rs, spread, parts = pcall(register, ref, file, ob, dy)
                    if okr and rs then
                      print(("%s\t%s%s\tregister dy=%.2f spread %.2f (%s)%s"):format(tag, v.name, run.suffix, rs, spread, parts,
                        spread > 0.5 and "  WARN bands disagree: do not align on this" or ""))
                    else
                      print(("%s\t%s%s\tregister none (%s)"):format(tag, v.name, run.suffix, okr and "no band fits" or tostring(rs)))
                    end
                    return true
                  end
                  local kept = file:gsub("%.png$", "") .. ".badframe-" .. (try + 1) .. ".png"
                  path.copy(file, kept)
                  print(("%s\t%s%s\tframe off dy=%s (probe top %d, reader top %s), kept %s"):format(tag, v.name, run.suffix, tostring(dy), ob[2], rb and tostring(rb[2]) or "none", kept))
                  -- A steady large dy with the same head size is usually ground-snap, not a broken render: we put the
                  -- feet on the floor and the original may float a card (c06 / c07: 8.87 / 5.92 cm, ERROR_LOG 264-272-F
                  -- addendum 9). Say so here, so nobody takes it for a product regression (2026-12-12).
                  if try == 0 and type(dy) == "number" and math.abs(dy) > 40 then
                    print(("%s\t%s%s\thint: if every try shows this same dy, the card likely needs a per-card --offset (ground-snap; read the full view's dy and convert to cm, ERROR_LOG 264-272-F addendum 9)"):format(tag, v.name, run.suffix))
                  end
                  if try == 2 then break end
                  call("reader_call", cam)
                  ok.time.sleep(2)
                  if not shot(file) then break end
                end
                print(("%s\t%s%s\tFAIL frame: still off after 2 retakes"):format(tag, v.name, run.suffix))
                os.remove(file)
                return false
              end)() then
                -- printed above
              else
                local line = ("%s\t%s%s\tz=%.2f\tw=%.3f\t%s"):format(tag, v.name, run.suffix, z, w, file)
                if a.calibrate and v.name == "full" then
                  local rb = box(file)
                  local ref = path.join(a.ref, tag .. ".shot-full.graded.png")
                  if not path.exists(ref) then ref = path.join(a.ref, tag .. ".shot-full.png") end
                  local ob = box(ref)
                  line = line .. ("\treader_box=%s\tprobe_box=%s"):format(rb and table.concat(rb, ",") or "none", ob and table.concat(ob, ",") or "none")
                end
                print(line)
                -- --variants "label=command;;label=command": after the plain shot, each command in turn (they stack, so a
                -- list ends by setting things back), its answer read back, then the same view as <view>.<label>.png.
                if a.variants and run.suffix == "" then
                  -- ok.Debug.DumpParts answers, per view: the first one and the latest, keyed actor/component -> visible.
                  -- "{GONE}" in a command = the part names visible in the first dump and not in the latest (what a
                  -- hide in between actually hid), so a second path can hide the same names (hide_hair's check).
                  local first_dump, last_dump
                  local function parse_dump(text)
                    local t = {}
                    for name, actor, comp, vis in text:gmatch("OK part (%S+) actor=(%S+) component=(%S+) class=%S+ visible=(%d)") do
                      t[actor .. "/" .. comp] = { name = name, visible = vis == "1" }
                    end
                    return t
                  end
                  for spec in (a.variants .. ";;"):gmatch("(.-);;") do
                    local label, cmd = spec:match("^%s*([%w_%-]+)%s*=%s*(.-)%s*$")
                    -- A piece with no "label=" is not a variant: it is almost always a second command written inside a
                    -- variant, which ";;" cut off and which used to be dropped without a word (2026-12-09: a hide arm
                    -- never ran and its shot equalled the base). Say so; one variant is one command.
                    if not label and spec:match("%S") then
                      print(("%s\t%s\tFAIL variant: '%s' has no label= (one command per variant; ';;' separates variants), not run"):format(tag, v.name, spec:sub(1, 120)))
                    end
                    if label then
                      if cmd:find("{GONE}", 1, true) then
                        local names, seen = {}, {}
                        if first_dump and last_dump then
                          for k, row in pairs(first_dump) do
                            local now = last_dump[k]
                            if row.visible and now and not now.visible and not seen[row.name] then seen[row.name] = true; names[#names + 1] = row.name end
                          end
                        end
                        table.sort(names)
                        if #names == 0 then
                          print(("%s\t%s.%s\tFAIL {GONE}: no part went from visible to hidden between the dumps (or a dump is missing); not sent"):format(tag, v.name, label))
                          goto next_variant
                        end
                        cmd = cmd:gsub("{GONE}", table.concat(names, ","))
                      end
                      local vr, vgood
                      local camargs = cmd:match("^camera%s+(.+)$")
                      if camargs then
                        -- "camera key=value ...": the reader's camera action (hide_hair, tpose, ...), not a console
                        -- command. key=value, not JSON: Windows PowerShell 5.1 drops inner double quotes on the way here.
                        local body = { action = "camera" }
                        for k, val in camargs:gmatch("([%w_]+)=(%S+)") do
                          if val:find(",", 1, true) then
                            -- a list of numbers, e.g. focus=0,0,102.29 (the reader's camera wants focus as [x, y, z])
                            local list = {}
                            for n in val:gmatch("[^,]+") do list[#list + 1] = tonumber(n) or n end
                            body[k] = list
                          else
                            body[k] = (val == "true" and true) or (val == "false" and false) or tonumber(val) or val
                          end
                        end
                        vr, vgood = call("reader_call", body)
                      else
                        vr, vgood = call("ui_exec", { command = cmd })
                      end
                      -- Whole answer to a file; the printed line is cut (and says so).
                      local afile = path.join(out, tag .. ".shot-" .. v.name .. "." .. label .. ".txt")
                      path.write_text(afile, cmd .. "\n" .. (vr:gsub("\\r\\n", "\n")))
                      if cmd:match("^ok%.Debug%.DumpParts") then
                        local d = parse_dump(vr)
                        local listed = vr:match("OK parts listed=(%d+)")
                        local nvis = 0
                        for _, row in pairs(d) do if row.visible then nvis = nvis + 1 end end
                        if not listed then print(("%s\t%s.%s\tFAIL dump: no 'OK parts listed=' line"):format(tag, v.name, label))
                        else
                          print(("%s\t%s.%s\tdump listed=%s visible=%d"):format(tag, v.name, label, listed, nvis))
                          first_dump = first_dump or d
                          last_dump = d
                        end
                      end
                      local flat = vr:gsub("\\r\\n", " | "):gsub("%s+", " ")
                      print(("%s\t%s.%s\tcmd %s -> %s%s%s"):format(tag, v.name, label, cmd:sub(1, 200), vgood and "" or "FAILED ", flat:sub(1, 300),
                        #flat > 300 and (" [cut, whole answer in " .. afile .. "]") or ""))
                      ok.time.sleep(1.5)
                      local vfile = path.join(out, tag .. ".shot-" .. v.name .. "." .. label .. ".png")
                      local vok, vwhy = shot(vfile)
                      print(("%s\t%s.%s\t%s"):format(tag, v.name, label, vok and vfile or ("noshot " .. tostring(vwhy))))
                    end
                    ::next_variant::
                  end
                end
              end
            end
          end
        end
        ::continue::
      end
    end
  end, debug.traceback)
  if before and before ~= "" then
    local s = call("ui_exec", { command = "ok.ReaderScreen gameroot " .. before })
    if s:match("gameroot=") then
      print("game root restored: " .. s:gsub("%s+", " "):sub(1, 200))
    else
      -- The reader died mid-run (2026-12-04: c07 hung the GPU and the run's own restore reached nobody, so the next
      -- reader came up on the KK install). It is gone now, so its saved choice is written straight into the ini it
      -- reads at start ([OKGameRoot] Root=, KKGameRoot.cpp); "default" removes the key as the reader's own command does.
      local ini = ok.root .. "/Saved/Config/WindowsEditor/GameUserSettings.ini"
      if write_root_ini(ini, before) then
        print("game root restored in the ini (the reader did not answer: " .. s:gsub("%s+", " "):sub(1, 120) .. "): Root=" .. before)
      else
        print("FAIL game root NOT restored: the reader did not answer and " .. ini .. " could not be written")
      end
    end
  else
    print("game root NOT restored: the previous value was not read")
  end
  -- Which arms this run actually ran on, read back from the reader's own log rather than taken from --launch-env
  -- (ERROR_LOG 264-67: an arm that silently drops out leaves every table of that run claiming a matched component it
  -- did not have). Every arm (an OK_NO_* / OK_ARM_* variable) logs "OK arm NAME=VALUE" when it takes effect; a
  -- requested arm with no such line is a FAIL, and the lines found are printed whether or not they were requested.
  do
    local text
    if reader_log ~= "" then local f = io.open(reader_log, "rb"); if f then text = f:read("a"); f:close() end end
    if not text then
      print("FAIL arms: cannot read the reader log '" .. reader_log .. "'")
    else
      local seen, list = {}, {}
      for name, value in text:gmatch("OK arm (OK_[%w_]+)=([^%s:]+)") do
        local k = name .. "=" .. value
        if not seen[k] then seen[k] = true; list[#list + 1] = k end
      end
      print("arms in the reader log: " .. (#list > 0 and table.concat(list, " ") or "<none>") .. "  (" .. reader_log .. ")")
      -- The ambient-shadow arm's "set" value against what landed in each card's MIDs (above).
      if #ambg_landed > 0 then
        local sr, sg, sb, sa = text:match("OK arm OK_ARM_AMBSHADOW=[%w_]+: _ambientshadowG [^\n]-set rgb=([%d%.%-]+),([%d%.%-]+),([%d%.%-]+) a=([%d%.%-]+)")
        if not sr then print("FAIL arm landed: the reader log has no 'set rgb=' value for OK_ARM_AMBSHADOW") else
          local want = { tonumber(sr), tonumber(sg), tonumber(sb), tonumber(sa) }
          for _, l in ipairs(ambg_landed) do
            local got, k, worst = {}, 0, 0
            for x in l.v:gmatch("[%d%.%-]+") do k = k + 1; got[k] = tonumber(x) end
            for c = 1, 4 do worst = math.max(worst, math.abs((got[c] or 1e9) - want[c])) end
            print(("%s\tarm set %s,%s,%s,%s vs landed %s: max diff %.2g %s"):format(l.tag, sr, sg, sb, sa, l.v, worst,
              worst <= 1e-5 and "ok" or "FAIL arm landed differs from set"))
          end
        end
      end
      for pair in (a.launch_env or ""):gmatch("[^;]+") do
        local name, value = pair:match("^(OK_[%w_]+)=(.*)$")
        if name and (name:match("^OK_NO_") or name:match("^OK_ARM_")) then
          if seen[name .. "=" .. value] then print("arm confirmed: " .. name .. "=" .. value)
          else print("FAIL arm " .. name .. "=" .. value .. " requested but no 'OK arm " .. name .. "=" .. value .. "' line in the reader log") end
        end
      end
    end
  end
  -- By pid: reader_stop with neither pid nor lane stops nothing (2026-12-04, the first run left its reader running).
  local stopped = call("reader_stop", { pid = tonumber(pid) })
  print("reader stop: " .. stopped:gsub("%s+", " "):sub(1, 160))
  print = real_print
  print(("cards: %d failed / %d tried; other FAIL lines: %d"):format(failed_n, tried, other_fails))
  if not okv then error(err, 0) end
  if failed_n > 0 or other_fails > 0 then error(("%d card(s) and %d other line(s) FAILed"):format(failed_n, other_fails), 0) end
end

ok.main(main)
