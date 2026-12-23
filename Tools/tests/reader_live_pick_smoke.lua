-- Does another kind of makeup answer the click in the card reader, and is what it leaves the card opened again?
--
--   Tools\lua\lua.exe Tools\tests\reader_live_pick_smoke.lua --card <png> [--second 5] [--lane livepick] [--reverse] [--keep]
--
-- --eyes "<scale> <hide> <hue> <saturation> <value> [<mark>]": the same with her eyes dulled, recoloured or marked, as a scene
-- leaves them (ok.LiveEdit eyes); the card opened again gets them too before it is compared.
-- --second: the other item picked (one of the game's own for a card kept in the other game's folder: there a mod's item is
-- opened as before).
-- Starts its own reader (stopped at the end, by its lane) and picks with `ok.LiveEdit pick <target> <n>`, the call a tile
-- makes. Per target: item n for the first time (its texture is read then: the time is printed, no load may run), another
-- one, and n again -- read already, so on screen within 2 frames. "None" too where the list has it. Then every texture of
-- her face and thin parts (main, lip, eyeshadow: size, mips, sampling, pixels of three mips) must be the same after the
-- working card is opened again; the comparison is asked to tell two faces apart first.
-- A place Material Editor's texture lies over is live too: what is under it is read behind the picture. Then what has no tile:
-- the eyes' overlays laid on and taken off, one eye copied to the other, her double teeth. Her model is never loaded again. --reverse: ok.LiveFace.Hold 1 draws nothing; right only when the checks FAIL.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C050.png"))
local memory = {}; for _, a in ipairs(arg) do if a == "--low" then memory = { "-OKLowMemory" } end end  -- --low: on a machine of little memory
local eyes = ok.args.value(arg, "--eyes", "")
local lane = ok.args.value(arg, "--lane", "livepick")
local second = tonumber(ok.args.value(arg, "--second", "5"))
local reverse, keep = false, false
for _, a in ipairs(arg) do if a == "--reverse" then reverse = true elseif a == "--keep" then keep = true end end
-- { target, must be live, a "none" }
local TARGETS = {
  { "cheek", true, true }, { "facepaint0", true, true }, { "facepaint1", true, true }, { "mole", true, true }, { "lipline", true, true },
  { "lip", true, true }, { "eyeshadow", true, true }, { "facepaint_layout0", true }, { "facepaint_layout1", true }, { "mole_layout", true },
  { "eyebrow", true }, { "eyeline_up", true }, { "eyeline_down", true }, { "eye_white", true }, { "pupil0", true }, { "pupil1", true },
  { "gradation0", true }, { "gradation1", true }, { "eye_hi_up", true }, { "eye_hi_down", true },
  { "nose", true },
}
local only = ok.args.value(arg, "--only", "")  -- some of them, comma separated
if only ~= "" then local some = {}; for _, t in ipairs(TARGETS) do if ("," .. only .. ","):find("," .. t[1] .. ",", 1, true) then some[#some + 1] = t end end; TARGETS = some end
local overlay = path.abs(ok.args.value(arg, "--overlay", "Saved/Reports/reader-face-overlay.png"))
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local pid  -- the reader's: said to every call, which otherwise looks for the game first (seconds each)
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
local started = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900, extra = { "-FORCELOGFLUSH", table.unpack(memory) } })  -- what is written can be read at once
pid = started:match('"pid"%s*:%s*(%d+)')
local log = started:match('"log"%s*:%s*"([^"]+)"')
if not log then io.write("the reader did not start:\n" .. started .. "\n"); os.exit(1) end
log = log:gsub("\\\\", "/")
if not path.is_file(log) then log = path.abs(log) end
log = require("ok.reader").own(log, call)
io.write("log " .. log .. "\n")
local function read() local f = assert(io.open(log, "rb"), log); local s = f:read("a"); f:close(); return s end
local function mark() return #read() end
local function wait_for(from, pattern, seconds)
  for _ = 1, seconds * 20 do
    local s = read():sub(from + 1)
    if s:find(pattern) then return s, true end
    fs.sleep(0.05)
  end
  return read():sub(from + 1), false
end
local SHOWN = "OK live face shown: [^\n]- frames=(%-?%d+) ms=([%d.]+)"
-- One click. Returns "live", frames, ms, read ms (nil: read already) | "old" | "none".
local function pick_one(target, n)
  local at = mark()
  exec(("ok.LiveEdit pick %s %d"):format(target, n))
  local text = wait_for(at, "OK live edit pick: [^\n]*\n", 20)
  if text:find("no such item", 1, true) then return "none" end
  if text:find("old_way=1", 1, true) then return "old" end
  local key = text:match("OK live edit pick: target=[^\n]-item=(%S*)")
  text = wait_for(at, "OK live kind: [^\n]*\n", 5)
  if not text:find("finds no mod", 1, true) then text = wait_for(at, SHOWN, 5) end
  if text:find("finds no mod", 1, true) then return "absent" end
  if text:find("worn=0", 1, true) then return "old" end
  local frames, ms = text:match(SHOWN)
  return frames and "live" or "unseen", tonumber(frames), tonumber(ms), tonumber(text:match("OK live kind: [^\n]-read ([%d.]+) ms")), key
end
local function settle(at)  -- a pick the face could not show itself: until her looks are changed
  local text, shown = wait_for(at, "OK looks shown", 60)
  fs.sleep(0.5)
  return shown and tonumber(text:match("OK looks shown: [^\n]-total=(%d+)"))
end
-- A card opened from another game folder: a kind of a mod that folder has not is what an open of her card would show,
-- through her looks. It is seen to be shown, and one from the head of the list, which both games have, is picked instead.
local instead, absent, looks = {}, 0, {}
local function pick(target, n)
  for step = 0, 6 do
    local at = mark()
    if step > 0 then instead[target .. n] = ({ 1, 2, 4, 5, 6, 7 })[step] end
    local to = instead[target .. n] or n
    local how, frames, ms, read_ms, key = pick_one(target, to)
    if how ~= "absent" then return how, frames, ms, read_ms, key end
    absent = absent + 1
    if not settle(at) then return "unseen" end
  end
  return "old"
end
-- A layer whose colour is clear shows no kind at all: its colour is made opaque first, live.
local OPAQUE = { cheek = "face.baseMakeup.cheekColor.3", facepaint0 = "face.baseMakeup.paintColor.0.3", facepaint1 = "face.baseMakeup.paintColor.1.3",
  gradation0 = "face.pupil.0.gradBlend", gradation1 = "face.pupil.1.gradBlend",
  mole = "face.moleColor.3", lipline = "face.lipLineColor.3" }
-- The digest's own lines (wait_for: until they are all there).
local LINES = "digest[^\n]*\n" .. ("cf_o[^\n]*\n"):rep(8)
local function digest()
  local at = mark(); exec("ok.LiveEdit digest")
  local text = wait_for(at, LINES, 20)
  local rows = {}
  for row in text:gmatch("cf_o[^\r\n]+") do rows[#rows + 1] = row end
  return table.concat(rows, "\n")
end
local function run()
  local loaded = ""
  for _ = 1, 240 do
    loaded = call("reader_call", { action = "load", path = card })
    if loaded:find('"card"', 1, true) or not (loaded:find("busy", 1, true) or loaded:find("stale", 1, true)) then break end
    fs.sleep(0.5)
  end
  check(loaded:find('"card"', 1, true) ~= nil, "the card opens", loaded:sub(1, 160))
  exec("t.MaxFPS 60")
  exec("log LogOkExtract Warning")  -- every line of it is written at once here (10 ms each): frames would be the log's
  exec("ok.LiveFace.Hold " .. (reverse and 1 or 0))
  local listed = false
  for _ = 1, 60 do
    local at = mark(); exec("ok.LiveEdit pick nothing 1")
    local text = wait_for(at, "OK live edit pick: [^\n]*\n", 5)
    if text:find("no such item", 1, true) then listed = true; break end
    fs.sleep(1)
  end
  check(listed, "the kinds are listed")
  fs.sleep(2)
  if eyes ~= "" then local at = mark(); exec("ok.LiveEdit eyes " .. eyes); wait_for(at, "OK live edit eyes: 1", 10); fs.sleep(1) end
  local from, live, firsts, repeats = mark(), 0, {}, 0
  local from0 = from
  for _, t in ipairs(TARGETS) do
    local target, must = t[1], t[2]
    local at = mark()
    local how, frames, ms, read_ms = pick(target, 3)
    local settled = how == "old" and settle(at)
    if settled then
      -- Material Editor's texture was over this place: the pick took it off. Live from here on.
      io.write(("--    %s: through her looks once, %d ms\n"):format(target, settled))
      at = mark(); how, frames, ms, read_ms = pick(target, 3)
    end
    if how == "old" then
      -- (Her eye under Material Editor's texture, whose own iris is of a mod her folder has not: every pick of it goes this way.)
      looks[target] = absent > 0
      check(settled and settle(at) and (not must or looks[target]), target .. ": not one this card shows live, shown through her looks")
    else
      check(how == "live", target .. ": the first click shows it, no load", ("%s, read %s ms, on screen after %s ms / %s frames"):format(how, read_ms or "already", ms, frames))
      if how == "live" then
        live = live + 1; firsts[#firsts + 1] = ms
        local worst, all, changed = 0, true, false
        if OPAQUE[target] then local a = mark(); exec(("ok.LiveEdit drag %s 0.5 1 3"):format(OPAQUE[target])); wait_for(a, "OK live edit drag: ", 10); fs.sleep(0.3) end
        local before = digest()
        local list = t[3] and { second, 3, 0, second, 3 } or { second, 3, second, 3 }
        for i, n in ipairs(list) do
          local from_here = mark()
          local h, f, _, again = pick(target, n)
          if h == "old" and not must and settle(from_here) then h, f = "live", 0 end  -- the nose line's other material
          if again then firsts[#firsts + 1] = select(3, h, f, _) or 0 else repeats = repeats + 1; worst = math.max(worst, f or 99) end
          all = all and h == "live"
          if i == 1 then changed = digest() ~= before end
        end
        -- Under an overlay that hides it (C003) another kind is no other picture; then the reopened card has the word.
        if changed or card:find("C050.png", 1, true) then check(changed, target .. ": the other kind is another picture on her face")
        else io.write("--    " .. target .. ": the other kind looks the same on this card\n") end
        check(all and worst <= 2, target .. ": a kind read already is on screen within 2 frames", "worst " .. worst)
      elseif reverse then return end
    end
  end
  -- Twenty nose lines, some opaque in places and some nowhere: her line's material is the same for both (LiveAlphaFits).
  if not reverse and (only == "" or only:find("nose", 1, true)) then
    local at, all, worst = mark(), 0, 0
    for n = 1, 20 do local how, frames, _, again = pick_one("nose", n)
      if how == "absent" then absent = absent + 1; settle(at); at = mark(); how, frames, again = "live", 0, nil end
      if how == "live" then all = all + 1 end; if not again then worst = math.max(worst, frames or 99) end; fs.sleep(.2) end
    local text = read():sub(at + 1)
    check(all == 20 and not text:find("OK looks shown", 1, true) and worst <= 2, "twenty nose lines, none through her looks", ("%d live, worst repeat %d frames"):format(all, worst))
    pick("nose", 3)
  end
  if absent > 0 then io.write(("--    %d kinds of mods her card's folder has not: shown through her looks\n"):format(absent)) end
  table.sort(firsts)
  if #firsts > 0 then io.write(("      first clicks: %d, median %.0f ms, longest %.0f ms; repeats: %d\n"):format(#firsts, firsts[(#firsts + 1) // 2], firsts[#firsts], repeats)) end
  -- What has no tile of its own. Each has to be another picture (the teeth: another part) and within two frames of being known.
  local function act(what, command, write)
    fs.sleep(1.5)
    local before, at = digest(), nil
    at = mark(); exec("ok.LiveEdit " .. command)
    local text = wait_for(at, SHOWN, 15)
    local frames, ms = text:match(SHOWN)
    -- Material Editor's textures hide an iris or an eye line until another kind is picked (C003): taken live, nothing drawn.
    local hidden = only ~= "" and not frames and text:find("live kind: target=overlays:0 [^\n]*worn=1") and not text:find("OK looks", 1, true)
    if hidden then frames, ms = "0", "0" end
    check(frames and not text:find("OK looks", 1, true) and not text:find("live=0", 1, true) and (write or tonumber(frames) <= 2), what .. ": on her without her looks made again",
      ("%s frames, %s ms"):format(frames or "?", ms or "?"))
    if command:find("overlay 7 ", 1, true) and looks.pupil0 then io.write("--    " .. what .. ": her left eye has no iris to lay it on\n")
    elseif not command:find("tooth", 1, true) then
      if hidden then io.write("--    " .. what .. ": nothing of it to see, the reopened card has the word\n")
      else check(digest() ~= before, what .. ": another picture") end
    end
    wait_for(at, write and "Eye overlay" or "values saved to the working card", 15)
  end
  if only == "" or only:find("overlay", 1, true) then
    if path.is_file(overlay) then
      for _, n in ipairs({ 7, 10, 2, 20, 30 }) do act("overlay " .. n .. " laid on", ("overlay %d %s"):format(n, overlay), true) end
      act("overlay 7 taken off", "overlay 7 -", true)
    else check(false, "an overlay picture to lay on (--overlay)", overlay) end
    exec("ok.LiveEdit pick pupil1 9"); fs.sleep(2)
    act("the left eye copied to the right", "copy 0")
    act("her double teeth shown", "tooth 1")
    fs.sleep(2)
  end
  -- Three clicks before the first is read: only the last is worn, and nothing waits for the ones it replaced.
  fs.sleep(2); from = mark()
  exec("ok.LiveEdit pick eyeshadow 7 8 9")
  local quick, worn = wait_for(from, "OK live edit: %d+ values saved to the working card %(%d+ kinds", 20)
  local _, kinds = quick:gsub("OK live kind: target=eyeshadow[^\n]*worn=1", "")
  check(worn and kinds == 1, "clicked three times at once: the last one is worn and saved", kinds .. " worn")
  local saved = worn
  check(saved and (live > 0 or only ~= ""), "written to the working card behind it")
  fs.sleep(4)
  local at = mark(); exec("ok.LiveEdit digest keep"); wait_for(at, "digest kept", 20)
  pick("cheek", second); fs.sleep(1)
  at = mark(); exec("ok.LiveEdit digest")
  check(wait_for(at, "digest: same=%d", 20):find("digest: same=0", 1, true) ~= nil, "the comparison tells another kind from the kept one")
  pick("cheek", 3); fs.sleep(4)
  check(not read():find("not saved to the working card", 1, true), "no save failed")
  check(not read():sub(from0 + 1):find("OK load3d card=", 1, true), "her model was never loaded again")
  at = mark(); exec("ok.LiveEdit digest keep"); local kept = wait_for(at, LINES, 20)
  at = mark(); exec("ok.LiveEdit keep"); wait_for(at, "OK live edit keep: ", 30)
  at = mark(); exec("ok.LiveEdit reopen")
  local _, opened = wait_for(at, "OK live edit reopen: done", 120)
  check(opened, "the working card opens again")
  if eyes ~= "" then at = mark(); exec("ok.LiveEdit eyes " .. eyes); wait_for(at, "OK live edit eyes: 1", 10); fs.sleep(1) end
  at = mark(); exec("ok.LiveEdit digest")
  local text = wait_for(at, LINES, 20)
  local same = text:find("digest: same=1", 1, true) ~= nil
  -- An OK card made before the opens asked for her face detail is drawn without it; its working card is opened with the
  -- game's folder and has it (docs: READER_LIVE_EDIT.md, 臉部細節). Those two textures of her face are not compared then.
  local late = read():find("was made before okLt cat 400 ", 1, true) ~= nil
  local function rest(t) return (t:match("cf_o.*") or ""):gsub("cf_o_face _LineMask[^\n]*\n", ""):gsub("cf_o_face _NormalMapDetail[^\n]*\n", "") end
  if late and not same then same = #rest(kept) > 400 and rest(kept) == rest(text); io.write("--    her card recorded no face detail: not compared\n") end
  check(same, "opened again, every texture of her face is the live one's", text:match("lines=%d+"))
  at = mark(); exec("ok.LiveEdit diff")
  local diff = wait_for(at, "OK live edit diff: [^\n]*\n", 40)
  local fine = diff:find("diff: max_error=0 [^\n]-values=0 of %d+ unmatched=0") ~= nil
  if late and not fine then
    local _, values = diff:gsub("live edit value: cf_O_face/[^\n]-/_LineMask ", ""); local _, more = diff:gsub("live edit value: cf_O_face/[^\n]-/_NormalMapDetail ", "")
    fine = diff:find(("diff: max_error=0 [^\n]-values=%d of %%d+ unmatched=%d"):format(values + more, values + more)) ~= nil
  end
  check(fine, "and so is every picture and value of her head and body", diff:match("OK live edit diff: ([^\r\n]*)"))
  if not diff:find("max_error=0", 1, true) or not diff:find("values=0 of", 1, true) or not diff:find("unmatched=0", 1, true) then io.write(diff) end
  if not same then io.write("live:\n" .. kept .. "\nopened again:\n" .. text .. "\n") end
end
local good, why = xpcall(run, debug.traceback)
if not good then check(false, "the walk ran to its end", why) end
if not keep then call("reader_stop", { lane = lane }) end
if reverse then io.write(("reverse: %d of %d checks failed\n"):format(failed, checks)); os.exit(failed > 0 and 0 or 1) end
io.write(("%d checks, %d failed\n"):format(checks, failed))
os.exit(failed == 0 and 0 or 1)
