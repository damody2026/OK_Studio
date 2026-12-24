-- Does a plate pressed on her bust dent it and bulge it around, and does nothing move when nothing touches her?
-- Docs/SOFT_BODY_SQUEEZE_PLAN.md 11.4 (the cells and their thresholds are that section's; change them there first).
--
--   Tools\lua\lua.exe Tools\tests\squeeze_smoke.lua [--card <png>]... [--lane squeeze] [--yaw 55] [--keep] [--pictures]
--
-- Starts its own reader (stopped at the end, by its lane) and drives it through ok-game-mcp only: no real mouse, no
-- focus. Without --card it runs the three cards of section 10A. The cards are adults, confirmed by who they are and
-- how they look before any number was read (section 10A): a card given with --card has to pass the same first.
--
-- The press is judged by squeeze_stats alone: what the solver found, and that its moves were handed to the renderer
-- (set_shown, uploads). SHE IS ALWAYS DRESSED IN THE PICTURES: no picture of this feature is taken with her clothes
-- hidden, not even one only a program compares (it stays on the disk). Her clothes do not follow the press yet
-- (phase 2), so a pressed picture is not asked to differ; the pictures only say that nothing moved when nothing
-- should (image_diff's worst tile: the mean |luma diff| of the 24 px tile that changed most), and the pressed one's
-- difference is written down without a threshold.
-- NO PICTURE IS TAKEN UNLESS --pictures IS GIVEN, and it may be given only for cards whose outfit shown has whole cloth
-- over her chest and hips (looked at first; C035's outfit 0 has not, so it is judged by numbers alone). Without it
-- every cell is judged by squeeze_stats and nothing is written to the disk.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"

local DEFAULT = { "Content/CharacterCards/CrowdAPNG/C087.png", "Content/CharacterCards/CrowdAPNG/C091.png", "Content/CharacterCards/CrowdAPNG/C035.png" }
local cards, lane, yaw, keep, pictures = {}, "squeeze", 55, false, false
do
  local i = 1
  while i <= #arg do
    local a = arg[i]
    if a == "--card" then cards[#cards + 1] = arg[i + 1]; i = i + 1
    elseif a == "--lane" then lane = arg[i + 1]; i = i + 1
    elseif a == "--yaw" then yaw = tonumber(arg[i + 1]); i = i + 1
    elseif a == "--keep" then keep = true
    elseif a == "--pictures" then pictures = true
    else io.write("unknown argument " .. a .. "\n"); os.exit(2) end
    i = i + 1
  end
end
if #cards == 0 then cards = DEFAULT end
for i, c in ipairs(cards) do
  cards[i] = path.abs(c)
  if not path.is_file(cards[i]) then io.write("no such card: " .. cards[i] .. "\n"); os.exit(2) end
end

local HALF, RADIUS, KEEP = { 0.06, 0.06, 0.005 }, 0.003, 0.9
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local game_pid
local function raw(tool, payload)
  local r = proc.run({ MCP, "call", tool, json.encode(payload) }, { capture = true, env = game_pid and { OK_GAME_PID = game_pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
-- The answer's JSON (its "result" when it has one), or nil and the text.
local function call(tool, payload)
  local text = raw(tool, payload)
  local from = text:find("{", 1, true)
  local good, v = pcall(json.decode, from and text:sub(from) or "")
  if not good or type(v) ~= "table" then return nil, text end
  if v.ok == false then return nil, text end
  return v.result or v, text
end
local function exec(command) return raw("ui_exec", { command = command }) end

local failed, checks = 0, 0
local function check(good, what, detail)
  checks = checks + 1
  if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and ("  (" .. detail .. ")") or "")); io.flush()
  return good
end
local function note(text) io.write("      " .. text .. "\n"); io.flush() end
local function frames(n) fs.sleep(n / 60 + 0.25) end

local started = raw("reader_launch", { lane = lane, no_build = true, card = cards[1], card_directory = path.parent(cards[1]), width = 1600, height = 900 })
local log = started:match('"log"%s*:%s*"([^"]+)"')
if not log then io.write("the reader did not start:\n" .. started .. "\n"); os.exit(1) end
log = log:gsub("\\\\", "/")
if not path.is_file(log) then log = path.abs(log) end
log = require("ok.reader").own(log, raw)
game_pid = started:match('"pid"%s*:%s*(%d+)')
io.write("log " .. log .. (game_pid and ("  pid " .. game_pid) or "") .. "\n")

local function stats() return call("reader_call", { action = "squeeze_stats", timeout_s = 20 }) end
local function place(depth, slide, params)
  -- No lag unless a cell asks for it: the press is drawn at once, as these cells' numbers expect (section 12.3).
  params = params or {}; params.volume_keep = KEEP
  if params.press_tau_s == nil then params.press_tau_s = -1 end
  -- Nor friction (the reader's own is ok.Squeeze.Friction 0.5 where none is given): these cells' numbers are without.
  -- (friction = false: none given, for the cell that asks for the reader's own.)
  if params.friction == nil then params.friction = 0 elseif params.friction == false then params.friction = nil end
  return call("reader_call", { action = "squeeze_set", timeout_s = 20, params = params,
    place = { region = "bust_L", depth_m = depth, slide_m = { slide or 0, 0 }, half = HALF, radius = RADIUS } })
end
local function clear(params) return call("reader_call", { action = "squeeze_set", timeout_s = 20, clear = true, params = params or { press_tau_s = -1 } }) end
-- Her skin's lag on by this test's own clock: `n` solves of `dt` seconds each (under ok.Squeeze.Manual 1).
local function step(dt, n) return call("reader_call", { action = "squeeze_step", dt_s = dt, steps = n, timeout_s = 60 }) end

-- A picture of her alone, the plate hidden; the file's path.
local images
local function shot()
  if not pictures then return nil end
  exec("ok.Squeeze.Show 0"); frames(3)
  local r, text = call("reader_call", { action = "screenshot", target = "preview", timeout_s = 30 })
  exec("ok.Squeeze.Show 1")
  if not r or not r.image then error("no screenshot: " .. tostring(text):sub(1, 200)) end
  if not images then
    for _, root in ipairs { "Saved/CharacterMCP/lanes/" .. lane, "Saved/CharacterMCP" } do
      if path.is_file(path.abs(root .. "/images/" .. r.image)) then images = path.abs(root .. "/images") end
    end
    if not images then
      local dir = log:match("%-CharacterMCPDir=\"?([^\"%s]+)") or (function() local f = io.open(log, "rb"); local h = f:read(262144) or ""; f:close(); return h:match("%-CharacterMCPDir=\"?([^\"%s]+)") end)()
      if dir and path.is_file(dir:gsub("\\", "/") .. "/images/" .. r.image) then images = dir:gsub("\\", "/") .. "/images" end
    end
    if not images then error("the screenshot " .. r.image .. " is in none of the mailbox folders this test knows") end
  end
  return images .. "/" .. r.image
end
local function diff(a, b)
  if not (a and b) then return 0, 0 end
  local r, text = call("image_diff", { a = a, b = b })
  if not r or not r.tile then error("image_diff: " .. tostring(text):sub(1, 200)) end
  return r.tile, r.mean
end

local function still(s) return s.contact_verts == 0 and s.moved_verts == 0 and s.max_move_m == 0 and s.set_shown == false end
local function still_text(s) return ("contact %d, moved %d, max move %.6f m, set shown %s"):format(s.contact_verts, s.moved_verts, s.max_move_m, tostring(s.set_shown)) end

-- The conditions of a press of d (section 11.4, P2), as a list of { good, what, detail }.
local function pressed(s, d)
  local want = math.min(d, s.cap_m)
  local rest, now = s.region_rest_m3.bust_L, s.region_volume_m3.bust_L
  local ratio = s.dent_volume_m3 > 0 and s.bulge_volume_m3 / s.dent_volume_m3 or 0
  local change = rest > 0 and math.abs(now / rest - 1) or 1
  local list = {
    { s.contact_verts > 0, "vertices touched", ("%d"):format(s.contact_verts) },
    { math.abs(s.max_depth_m - d) <= 0.001, "the depth seen is the depth asked", ("%.4f m of %.4f"):format(s.max_depth_m, d) },
    { s.max_move_m >= 0.9 * want - 0.001 and s.max_move_m <= want + 0.001, "the largest move is the press", ("%.4f m, wanted %.4f"):format(s.max_move_m, want) },
    { ratio >= 0.8 and ratio <= 1.0, "what bulges is 0.8 to 1.0 of what is dented", ("%.3f"):format(ratio) },
    { change <= 0.05, "the bust keeps its volume within 5%", ("%.2f%%"):format(change * 100) },
    { s.region_moved.bust_R == 0, "the other bust does not move", ("%d"):format(s.region_moved.bust_R) },
    { s.solve_ms <= 4.0, "solved within 4 ms", ("%.2f ms"):format(s.solve_ms) },
  }
  if d <= s.cap_m then list[#list + 1] = { s.residual_depth_m <= 0.0005, "nothing left inside the plate", ("%.4f m"):format(s.residual_depth_m) } end
  return list
end

local function one(card)
  local name = path.name and path.name(card) or card:match("[^/\\]+$")
  io.write("\n== " .. card .. "\n")
  local loaded = ""
  for _ = 1, 240 do
    loaded = raw("reader_call", { action = "load", path = card })
    if loaded:find('"card"', 1, true) or not (loaded:find("busy", 1, true) or loaded:find("stale", 1, true)) then break end
    fs.sleep(0.5)
  end
  if not check(loaded:find('"card"', 1, true) ~= nil, name .. ": the card opens", loaded:sub(1, 160)) then return end
  for _ = 1, 240 do  -- the open has settled
    local s = call("reader_call", { action = "state" })
    if s and s.busy == false then break end
    fs.sleep(0.5)
  end
  exec("t.MaxFPS 60"); exec("ok.Squeeze 0"); exec("ok.Squeeze.Show 1"); clear()
  local _, cam_text = call("reader_call", { action = "camera", yaw = yaw, pitch = 0 })
  note("camera: " .. tostring(cam_text):sub(1, 120):gsub("%s+", " "))
  fs.sleep(3)

  -- Base: off, nothing set.
  local s, text = stats()
  if not check(s ~= nil, name .. " base: squeeze_stats answers", not s and tostring(text):sub(1, 200) or nil) then return end
  check(s.enabled == false, name .. " base: ok.Squeeze 0 reads as off")
  local base = shot(); frames(20)
  -- She breathes and blinks: the floor is the most two of three untouched pictures differ.
  local N, Nmean = diff(base, shot())
  frames(40)
  N = math.max(N, (diff(base, shot())), 0.1)
  if pictures then note(("noise floor N: worst tile %.1f (whole image mean %.2f)"):format(N, Nmean)) else note("no pictures (--pictures not given): judged by the numbers alone") end
  local function same(what, d) if pictures then check(d <= 2 * N, what, ("%.1f, 2N = %.1f"):format(d, 2 * N)) end end

  -- P0: on, nothing set.
  exec("ok.Squeeze 1"); frames(30)
  s = stats()
  check(s and s.enabled == true, name .. " P0: ok.Squeeze 1 reads as on")
  check(s and still(s), name .. " P0: nothing moves with no collider", s and still_text(s))
  local d0 = diff(base, shot())
  same(name .. " P0: the picture is the base", d0)
  note(("body_verts %d  region_verts.bust_L %d  prepare_ms %.2f"):format(s.body_verts, s.region_verts.bust_L, s.prepare_ms))

  -- P1: the plate 2 cm off her, slid across.
  local hover = true
  for step = 0, 8 do
    local r = place(-0.02, -0.08 + 0.02 * step); frames(3)
    r = stats() or r
    if not (r and still(r)) then hover = false; note(("slide %.2f: %s"):format(-0.08 + 0.02 * step, r and still_text(r) or "no answer")) end
  end
  check(hover, name .. " P1: a plate 2 cm away moves nothing, in 9 places")
  local d1 = diff(base, shot())
  same(name .. " P1: the picture is the base", d1)

  -- P2: three depths.
  local seen, last_shot, uploads = {}, nil, s.uploads or 0
  for _, d in ipairs { 0.01, 0.02, 0.03 } do
    place(d); frames(10)
    s = stats()
    local tag = ("%s P2 d=%.2f"):format(name, d)
    if not s then check(false, tag .. ": squeeze_stats answers")
    elseif d > s.cap_m + 0.008 then note(("%s: 超出范围 (cap_m %.4f)"):format(tag, s.cap_m))
    else
      for _, c in ipairs(pressed(s, d)) do check(c[1], tag .. ": " .. c[2], c[3]) end
      note(("%s: solve_ms %.2f  upload_ms %.2f  moved %d  cap_m %.4f  dent %.3e m3  bulge %.3e m3"):format(tag, s.solve_ms, s.upload_ms or -1, s.moved_verts, s.cap_m, s.dent_volume_m3, s.bulge_volume_m3))
      check(s.set_shown == true and (s.uploads or 0) > uploads, tag .. ": the moves were handed to the renderer", ("set shown %s, uploads %s after %s"):format(tostring(s.set_shown), tostring(s.uploads), tostring(uploads)))
      uploads = s.uploads or uploads
      seen[#seen + 1] = { d = d, move = s.max_move_m, dent = s.dent_volume_m3 }
      last_shot = shot()
    end
  end
  check(#seen >= 2, name .. " P2: at least two depths are in range", ("%d"):format(#seen))
  local rising = #seen >= 2
  for i = 2, #seen do if seen[i].move < seen[i - 1].move or seen[i].dent < seen[i - 1].dent then rising = false end end
  if #seen >= 2 then
    check(rising and seen[#seen].move > seen[1].move and seen[#seen].dent > seen[1].dent, name .. " P2: deeper presses move and dent more")
    if pictures then note(("P2: the deepest press, dressed, differs from the base by %.1f (N = %.1f; no threshold while her clothes do not follow)"):format(diff(base, last_shot), N)) end
  end

  -- Her softness times a scale (section 12.2): it changes how far the press reaches, not how deep it goes.
  do
    local d, got = 0.02, {}
    local function at(tag, params) place(d, 0, params); frames(6); local r = stats(); got[tag] = r; return r end
    local plain = at("plain"); local card = plain and plain.softness_used
    for _, k in ipairs { 0.5, 1, 2 } do
      local r = at(k, { softness_scale = k })
      local want = card and math.min(card * k, 1.5)
      check(r and want and math.abs(r.softness_used - want) < 1e-4, ("%s scale %.1f: the softness used is the card's times it"):format(name, k), r and ("%.3f, card %.3f"):format(r.softness_used, card or -1))
      check(r and r.max_move_m >= 0.9 * d - 0.001 and r.max_move_m <= d + 0.001, ("%s scale %.1f: the press is as deep"):format(name, k), r and ("%.4f m"):format(r.max_move_m))
    end
    local a, b, c = got[0.5], got[1], got[2]
    if a and b and c then
      check(a.moved_verts <= b.moved_verts and b.moved_verts <= c.moved_verts and (c.moved_verts > a.moved_verts or card * 0.5 >= 1.5), name .. " scale: a softer bust moves further round the press", ("%d, %d, %d vertices"):format(a.moved_verts, b.moved_verts, c.moved_verts))
      check(b.moved_verts == plain.moved_verts and b.max_move_m == plain.max_move_m and b.bulge_volume_m3 == plain.bulge_volume_m3, name .. " scale: none given is 1")
    end
    local top, held = at("top", { softness = 1.5 }), at("held", { softness = 1, softness_scale = 100 })
    -- ok.Squeeze.Softness turned while she is pressed: the same press, softer, with no new squeeze_set.
    place(d, 0); frames(6)
    exec("ok.Squeeze.Softness 2"); frames(10)
    local live = stats()
    exec("ok.Squeeze.Softness 1"); frames(10)
    local back = stats()
    check(live and card and math.abs(live.softness_used - math.min(card * 2, 1.5)) < 1e-4 and back and math.abs(back.softness_used - card) < 1e-4,
      name .. " scale: ok.Squeeze.Softness 2 doubles it while she is pressed, 1 puts it back", live and back and ("%.3f then %.3f, card %.3f"):format(live.softness_used, back.softness_used, card))
    check(top and held and held.softness_used == 1.5 and held.moved_verts == top.moved_verts and held.bulge_volume_m3 == top.bulge_volume_m3, name .. " scale: 100 is held at 1.5", held and ("%.3f"):format(held.softness_used))
  end

  -- Her skin's lag (section 12.3), on a clock of this test's own: quickly in, slower out, a long press stays a while.
  do
    local d, lag = 0.02, { press_tau_s = 0 }
    clear(); frames(6)
    exec("ok.Squeeze.Manual 1"); frames(3)
    -- What is handed out is in the mesh's own space: off the press's depth by her bones' scale. The lag is measured
    -- against what the same press hands out with no lag.
    place(d, 0); local whole = step(0.01, 1); local full = whole and whole.filtered_move_m or 0
    check(full > 0.5 * d and full < 1.5 * d, name .. " lag: with none, the press is handed out whole at once", ("%.4f m"):format(full))
    clear(); step(0.01, 1)
    place(d, 0, lag)
    local a, b, c = step(0.01, 3), step(0.01, 7), step(0.01, 20)
    check(a and a.filtered_move_m / full >= 0.55 and a.filtered_move_m / full <= 0.72, name .. " lag: 0.03 s into a press, about two thirds of it", a and ("%.3f"):format(a.filtered_move_m / full))
    check(b and b.filtered_move_m / full >= 0.93 and c and c.filtered_move_m / full >= 0.99, name .. " lag: nearly all of it by 0.1 s, all by 0.3 s", b and c and ("%.3f, %.3f"):format(b.filtered_move_m / full, c.filtered_move_m / full))
    check(c and c.max_move_m >= 0.9 * d - 0.001 and c.set_shown == true, name .. " lag: the press itself is as it was, and drawn", c and ("%.4f m"):format(c.max_move_m))
    clear(lag)
    local short = step(0.01, 20)
    check(short and short.filtered_move_m <= 0.05 * full, name .. " lag: 0.2 s after a short press under a twentieth is left", short and ("%.4f of it"):format(short.filtered_move_m / full))
    step(0.01, 600)
    place(d, 0, lag); local long = step(0.01, 500)
    check(long and long.creep_charge >= 0.75 and long.creep_charge <= 0.85, name .. " lag: 5 s of pressing builds up", long and ("%.3f"):format(long.creep_charge))
    clear(lag)
    local left = step(0.01, 50)
    check(left and left.filtered_move_m >= 0.03 * full and left.filtered_move_m <= 0.20 * full, name .. " lag: 0.5 s after a long press its dent is still there", left and ("%.3f of it"):format(left.filtered_move_m / full))
    local gone = step(0.01, 600)
    check(gone and gone.filtered_move_m == 0 and gone.moved_verts == 0 and gone.set_shown == false, name .. " lag: and 6 s later it is gone", gone and still_text(gone))
    -- The other way round: no creep, and the same long press leaves nothing 0.5 s on.
    local none = { press_tau_s = 0, creep = -1 }
    step(0.01, 600)
    place(d, 0, none); step(0.01, 500); clear(none)
    local bare = step(0.01, 50)
    check(bare and bare.filtered_move_m < 0.03 * full, name .. " lag: with no creep the long press leaves nothing (what stayed above was the creep)", bare and ("%.4f of it"):format(bare.filtered_move_m / full))
    step(0.01, 600)
    exec("ok.Squeeze.Manual 0"); frames(3)
  end

  -- Friction (section 12.4): her held skin goes along with a plate that slides, and slides off past what it holds.
  do
    local d = 0.02
    local function run(friction, depth)
      clear(); frames(4)
      local r
      for i = 0, 10 do place(depth or d, 0.002 * i, { friction = friction }); frames(3); r = stats() or r end
      return r
    end
    local half = run(0.5)
    check(half and half.tangent_mean_m > 0.002 and half.tangent_mean_m < 0.020, name .. " friction 0.5: a plate sliding 2 cm takes her skin along", half and ("mean %.4f m, most %.4f m, %d sliding off"):format(half.tangent_mean_m, half.tangent_max_m, half.slipping_verts))
    check(half and half.tangent_max_m <= 0.5 * d + 0.001 and half.slipping_verts > 0, name .. " friction 0.5: no further than it holds, and past that it slides off")
    check(half and math.abs(half.max_depth_m - d) <= 0.001 and half.residual_depth_m <= 0.0005, name .. " friction 0.5: the press is as deep", half and ("%.4f m, %.4f left"):format(half.max_depth_m, half.residual_depth_m))
    local full = run(1)
    check(full and half and full.tangent_mean_m > half.tangent_mean_m, name .. " friction 1: more of it", full and ("%.4f m"):format(full.tangent_mean_m))
    local off = run(0.5, -0.02)
    check(off and off.contact_verts == 0 and off.tangent_mean_m == 0, name .. " friction: a plate 2 cm away drags nothing")
    -- The other way round: none, and the same slide drags nothing at all.
    -- None given: the reader's own, ok.Squeeze.Friction (0.5); turned to 0 while she is pressed, her skin is let go.
    local own = run(false)
    check(own and half and math.abs(own.tangent_mean_m - half.tangent_mean_m) < 0.0005, name .. " friction: none given is ok.Squeeze.Friction, 0.5", own and ("%.4f m"):format(own.tangent_mean_m))
    exec("ok.Squeeze.Friction 0"); frames(10)
    local live = stats()
    exec("ok.Squeeze.Friction 0.5")
    check(live and live.contact_verts > 0 and live.tangent_mean_m == 0, name .. " friction: ok.Squeeze.Friction 0 lets her skin go while she is pressed", live and ("%.6f m"):format(live.tangent_mean_m))
    local none = run(0)
    check(none and none.contact_verts > 0 and none.tangent_mean_m == 0 and none.tangent_max_m == 0 and none.slipping_verts == 0, name .. " friction 0: the same slide drags nothing", none and ("%.6f m"):format(none.tangent_mean_m))
  end

  -- Her clothes (section 12.5): the garments on her body skeleton over her pressed skin go in and out with it.
  do
    clear(); frames(6)
    place(0.03, 0); frames(10)
    local on = stats()
    if on then note(("clothes: %d over her bust, %d left out; %d vertices moved in %.2f ms; skin the press put through its cloth %d (plain count unpressed %d)"):format(on.cloth_parts, on.cloth_unfollowed_parts, on.cloth_moved_verts, on.cloth_ms, on.cloth_poke_verts, on.cloth_poke_rest)) end
    check(on and on.cloth_parts > 0, name .. " clothes: some garment lies over her bust", on and ("%d"):format(on.cloth_parts))
    if on and on.cloth_parts > 0 then
      check(on.cloth_moved_verts > 0 and on.cloth_shown >= 1 and on.cloth_shown <= on.cloth_parts, name .. " clothes: they go along with her pressed skin, and are drawn", ("%d vertices, %d of %d garments"):format(on.cloth_moved_verts, on.cloth_shown, on.cloth_parts))
      check(on.cloth_unfollowed_parts == 0, name .. " clothes: none of her garments is left out", ("%d left out"):format(on.cloth_unfollowed_parts))
      -- (Not the plain count of skin vertices past the cloth tied to them: that is in the hundreds with nothing pressed,
      -- and was 493 -> 502 while 36 vertices really came through. What the press itself did: 0.5 mm further out than unpressed.)
      check(on.cloth_poke_verts == 0, name .. " clothes: the press puts none of her skin through her cloth", ("%d vertices"):format(on.cloth_poke_verts))
      check(on.cloth_ms <= 1.0, name .. " clothes: within 1 ms", ("%.2f ms"):format(on.cloth_ms))
      check(math.abs(on.max_depth_m - 0.03) <= 0.001 and on.residual_depth_m <= 0.0005, name .. " clothes: the press on her skin is as it was")
      -- The other way round: told not to, the same press moves none of them.
      place(0.03, 0, { cloth = -1 }); frames(10)
      local left = stats()
      check(left and left.contact_verts > 0 and left.cloth_moved_verts == 0 and left.cloth_shown == 0, name .. " clothes: with cloth -1 the same press leaves them where they are", left and ("%d vertices, %d garments drawn"):format(left.cloth_moved_verts, left.cloth_shown))
      place(0.03, 0); frames(10)
      clear(); frames(10)
      local gone = stats()
      check(gone and gone.cloth_moved_verts == 0 and gone.cloth_shown == 0, name .. " clothes: let go, none is moved or drawn any more")
    end
  end

  -- Let go.
  clear(); frames(10)
  s = stats()
  check(s and still(s), name .. " let go: nothing is moved any more", s and still_text(s))
  local d3 = diff(base, shot())
  same(name .. " let go: the picture is the base again", d3)

  -- The other way round: off, the same press. P2's conditions must fail, or this test cannot tell on from off.
  exec("ok.Squeeze 0"); frames(5)
  place(0.02); frames(10)
  s = stats()
  if check(s ~= nil, name .. " off: squeeze_stats answers") then
    local broken = 0
    for _, c in ipairs(pressed(s, 0.02)) do if not c[1] then broken = broken + 1 end end
    check(broken > 0 and s.contact_verts == 0 and s.set_shown == false, name .. " off: the press's conditions fail with ok.Squeeze 0", ("%d fail, contact %d, set shown %s"):format(broken, s.contact_verts, tostring(s.set_shown)))
    local d4 = diff(base, shot())
    same(name .. " off: the picture is the base", d4)
  end
  clear()
end

local good, err = pcall(function() for _, c in ipairs(cards) do one(c) end end)
exec("ok.Squeeze 0"); exec("ok.Squeeze.Manual 0")
if not keep then raw("reader_stop", { lane = lane }) end
if not good then io.write("stopped: " .. tostring(err) .. "\n"); os.exit(1) end
io.write(("\n%d checks, %d failed\n"):format(checks, failed))
os.exit(failed == 0 and 0 or 1)
