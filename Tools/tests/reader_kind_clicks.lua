-- Every kind of her face in the card reader, picked with a real mouse: is her model left alone and is there no bar?
--
--   Tools\lua\lua.exe Tools\tests\reader_kind_clicks.lua [--card <png>] [--sets kk,kks,classic] [--only <kind>] [--lane kindclicks] [--keep]
--
-- The operator's own way: the page's tab, the kind's row, a tile, each clicked with the mouse (ui_mouse, through Slate) where
-- `ok.ReaderScreen where` says it is drawn. Per kind: something of hers changed on screen ("OK live face shown": her face
-- itself; "OK looks shown": her looks made again), nothing was loaded ("OK load3d card=") and no bar was up. Then "none", a
-- random one and the reset of the kind. `--head` picks her head's shape instead; with `--reverse` her looks are off (ok.Looks 0),
-- and another head must then load her.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
require("ok.reader").takes_the_mouse(arg)
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C050.png"))
local sets, lane = ok.args.value(arg, "--sets", "kk,kks,classic"), ok.args.value(arg, "--lane", "kindclicks")
local keep, head, reverse = false, false, false
for _, a in ipairs(arg) do if a == "--keep" then keep = true elseif a == "--head" then head = true elseif a == "--reverse" then head, reverse = true, true end end
local KINDS = { eyeshadow = 1, cheek = 1, lip = 1, facepaint0 = 1, facepaint_layout0 = 1, facepaint1 = 1, facepaint_layout1 = 1, mole = 1, mole_layout = 1,
  lipline = 1, nose = 1, face_detail = 1, eyebrow = 1, eyeline_up = 1, eyeline_down = 1, eye_white = 1, eye_hi_up = 1, eye_hi_down = 1, pupil0 = 1,
  pupil1 = 1, gradation0 = 1, gradation1 = 1, pupil = 1, gradation = 1 }
if head then KINDS = { head = 1 } end
local PAGES = { ["眼睛"] = { "eyeline_up", "eyeline_down", "eyeshadow" }, ["瞳"] = { "pupil0", "pupil1", "gradation0", "gradation1", "eye_white", "eye_hi_up", "eye_hi_down" },
  ["脸颊"] = { "cheek" }, ["脸颈"] = { "cheek", "mole", "mole_layout" }, ["嘴巴"] = { "lip", "lipline" },
  -- Not the head itself: another head is another mesh (`--head`).
  ["头型与肤质"] = { "face_detail", "facepaint0", "facepaint_layout0", "facepaint1", "facepaint_layout1" } }
local only = ok.args.value(arg, "--only", "")
if only ~= "" then KINDS = { [only] = 1 } end
local memory = {}; for _, a in ipairs(arg) do if a == "--low" then memory = { "-OKLowMemory" } end end  -- --low: on a machine of little memory
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local pid
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, json.encode(payload) }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command)
  local text = call("ui_exec", { command = command })
  return ((text:match('"output"%s*:%s*"(.-)"%s*\n') or text):gsub("\\r", ""):gsub("\\n", "\n"))
end
local failed, checks = 0, 0
local function check(good, what, detail)
  checks = checks + 1
  if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and ("  (" .. detail .. ")") or "")); io.flush()
end
local started = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900, extra = { "-FORCELOGFLUSH", table.unpack(memory) } })
local log = started:match('"log"%s*:%s*"([^"]+)"')
pid = started:match('"pid"%s*:%s*(%d+)')
if not log then io.write("the reader did not start:\n" .. started .. "\n"); os.exit(1) end
log = log:gsub("\\\\", "/")
if not path.is_file(log) then log = path.abs(log) end
log = require("ok.reader").own(log, call)
io.write("log " .. log .. "\n")
local function read() local f = assert(io.open(log, "rb"), log); local s = f:read("a"); f:close(); return s end

-- Shown controls whose path has `text`: { path, x, y }.
local function where(text)
  local all = {}
  for x, y, name in exec("ok.ReaderScreen where " .. text):gmatch("at (%-?%d+) (%-?%d+) of %d+x%d+ ([^\n]+)") do all[#all + 1] = { name, tonumber(x), tonumber(y) } end
  return all
end
local function click(c) call("ui_mouse", { x = c[2], y = c[3] }) end
-- Where the page is scrolled so that the control is in it: the wheel, as a hand would.
local TOP, BOTTOM = 90, 760  -- well inside the page: a row cut by its edge takes no click
local function bring(text, pick)
  for _ = 1, 25 do
    local c = pick(where(text))
    if not c then return nil end
    if c[3] > TOP and c[3] < BOTTOM then return c end
    call("ui_mouse", { x = 290, y = 500, action = "wheel", notches = c[3] >= BOTTOM and -2 or 2 }); fs.sleep(0.4)
  end
end
local function named(name) return function(all) for _, c in ipairs(all) do if c[1]:sub(-#name) == name then return c end end end end
local function wait_shown(from, seconds)
  for _ = 1, seconds * 10 do
    local s = read():sub(from + 1)
    if s:find("OK load3d card=", 1, true) then return s, "loaded" end
    local frames, ms = s:match("OK live face shown: [^\n]-frames=(%-?%d+) ms=([%d.]+)"); if ms then return s, "face", ms, tonumber(frames) end
    local total = s:match("OK looks shown: [^\n]-total=(%d+)"); if total then return s, "looks", total end
    fs.sleep(0.1)
  end
  return read():sub(from + 1), "nothing"
end
-- ahead: the page of the kinds was read before the click (WarmPageOfKinds): then it is on her within two frames, the first too.
local slow, quick = 0, 0
local function step(what, c, ahead)
  local from = #read()
  click(c)
  -- Another reader's test may take the cursor (there is one on the machine): a click that no page saw is made once more
  -- and said. One the page took and did nothing with stays a failure.
  fs.sleep(0.7)
  local seen = read():sub(from + 1)
  if not (seen:find("OK live", 1, true) or seen:find("appearance", 1, true) or seen:find("OK load3d", 1, true)) then
    io.write("--    " .. what .. ": the click reached nothing, once more\n"); click(c)
  end
  local busy = exec("ok.ReaderScreen pagefit"):match("busy=(.-) looks=")
  -- One that ran before the click is not the click's (the list of poses, read when the set is shown).
  if (tonumber((busy or ""):match("([%d.]+)s ")) or 0) > 2 then io.write("--    " .. what .. ": a bar from before it, " .. busy .. "\n"); busy = "-" end
  local text, how, ms, frames = wait_shown(from, 20)
  fs.sleep(0.3)
  text = read():sub(from + 1)
  check((how == "face" or how == "looks") and not text:find("OK load3d card=", 1, true) and (busy == "-" or busy == "" or busy == nil), what,
    ("%s %s ms, %s frames, bar %s"):format(how, ms or "-", frames or "-", busy or "?"))
  if ahead then if how == "face" and frames and frames <= 2 then quick = quick + 1 else slow = slow + 1; io.write("--    " .. what .. ": later than two frames\n") end end
  return how
end
local function tiles() return where(" · ") end
-- The nth tile in view that is not the chosen one.
local function tile(n)
  local all = {}
  for _, c in ipairs(tiles()) do if c[3] > TOP and c[3] < BOTTOM and not c[1]:find("▶", 1, true) then all[#all + 1] = c end end
  return all[math.min(n, #all)]
end
local function kind(set, what, extra, open, target)
  local c
  for _ = 1, 40 do c = tile(3); if c then break end; fs.sleep(0.25) end
  if not c and #tiles() > 0 then bring(" · ", function(all) return all[math.min(3, #all)] end); c = tile(3) end  -- opened below the view
  if not c and open then io.write("--    " .. what .. ": its list did not open, once more\n"); click(open); for _ = 1, 40 do c = tile(3); if c then break end; fs.sleep(0.25) end end
  if not c then check(false, set .. " " .. what .. ": a tile to click"); return end
  local name, ahead = target or what, false
  if name == "pupil" or name == "gradation" then name = name .. "0" end  -- the left eye's
  -- The one picker of a page with one kind (a tab's name, not a kind's): whichever was read last. face_detail is the head's own picture: her looks.
  if not name:find("^[%w_]+$") then name = "[%w_]+" end
  if name ~= "face_detail" and not what:find("頭型與膚質", 1, true) then
    for _ = 1, 100 do if read():find("OK live kinds ready: target=" .. name .. " [1-9]%d* of") then ahead = true; break end; fs.sleep(0.1) end
    if not head then check(ahead, set .. " " .. what .. ": its page was read ahead") end
  end
  local from = #read()
  local how = step(set .. " " .. what .. ": a tile", c, ahead)
  if target then
    local text = read():sub(from + 1)
    local got = text:match("OK live kind: target=(%S+)") or text:match("appearance apply (%S+) read=")
    check(got == target, set .. " " .. what .. ": it is this kind that changed", tostring(got))
  end
  if how == "looks" or how == "face" then local d = tile(4); if d then step(set .. " " .. what .. ": another tile", d, ahead) end end
  if not extra then return end
  for _, n in ipairs(tiles()) do if n[1]:find("なし", 1, true) and n[3] > TOP and n[3] < BOTTOM then step(set .. " " .. what .. ": none", n); break end end
  for _, b in ipairs({ "随机", "重置类型" }) do local r = bring(b, named(b)); if r then step(set .. " " .. what .. ": " .. b, r); fs.sleep(1) end end
end
local function run()
  local loaded = ""
  for _ = 1, 240 do
    loaded = call("reader_call", { action = "load", path = card })
    if loaded:find('"card"', 1, true) then break end
    fs.sleep(0.5)
  end
  check(loaded:find('"card"', 1, true) ~= nil, "the card opens")
  for set in sets:gmatch("[^,]+") do
    exec("t.MaxFPS 60"); exec("log LogOkExtract Warning")  -- every line of it is written at once here: frames would be the log's
    exec("ok.ReaderUI use " .. set); fs.sleep(3)
    if reverse then exec("ok.Looks 0") end
    local face = bring("分類›脸", named("分類›脸")); if face then click(face); fs.sleep(3) end
    local tabs = {}
    for _, c in ipairs(where("臉›")) do local tab = c[1]:match("^臉›([^›]+)$"); 
      -- Not the overlay page: opening it reads the whole card for seconds (its own bar), and a pick after it waits for that.
      if tab and not tab:find("Overlay", 1, true) and not tab:find("覆盖", 1, true) then tabs[#tabs + 1] = c end end
    check(#tabs > 0, set .. ": the face's pages", #tabs .. " tabs")
    local done, seen = 0, {}  -- each kind once: a page that did not turn shows the last one again
    for _, tab in ipairs(tabs) do
      click(tab); fs.sleep(1.5)
      local rows = {}
      for _, c in ipairs(where("maker.")) do
        local group, k = c[1]:match("maker%.(%l+)%.([%w_]+)$")
        if k and (group == "face" or group == "asset" or group == "eye") and KINDS[k] and not seen[k] then seen[k] = true; rows[#rows + 1] = { k, "maker." .. group .. "." .. k } end
      end
      if #rows > 0 then
        for _, r in ipairs(rows) do
          local k, row = r[1], r[2]
          local c = bring(row, named(row))
          if c then
            click(c); fs.sleep(1.2)
            kind(set, k, k == "eyeshadow", c); done = done + 1
            c = bring(row, named(row)); if c then click(c); fs.sleep(0.6) end  -- folded again
          else check(false, set .. " " .. k .. ": its row is on the page") end
        end
      elseif not head and only == "" and #tiles() > 0 then
        -- One picker for all the kinds of the page: each of its list, then the mouse on a tile.
        for _, k in ipairs(PAGES[tab[1]:match("[^›]+$")] or { false }) do
          if k then
            -- (asked again: while she is written the reader answers "busy")
            local label, answer
            for _ = 1, 10 do
              answer = call("reader_call", { action = "catalog", target = k, limit = 1 })
              label = answer:match('"key"%s*:%s*"' .. k .. '"%s*,%s*"label"%s*:%s*"([^"]+)"')
              if label then break end
              fs.sleep(0.5)
            end
            if not label then io.write("--    " .. k .. ": its name was not answered: " .. answer:sub(1, 200) .. "\n") end
            local list
            for _, c in ipairs(where("›Choice")) do if c[1]:match("^臉›[^›]+›Choice$") then list = c[1]; break end end
            local said = list and label and exec("ok.ReaderScreen set " .. list .. " = " .. label) or "no list"
            if not said:find("ok tab", 1, true) then check(false, set .. " " .. k .. ": chosen in the page's list", tostring(label) .. " " .. said:sub(1, 120)) end
            fs.sleep(1.5)
          end
          local c = tiles()[1]
          if c then bring(c[1], named(c[1])) end
          kind(set, tab[1] .. (k and " " .. k or ""), k == "eyeshadow", nil, k); done = done + 1
        end
      end
    end
    check(done > 0, set .. ": kinds were clicked", done .. " kinds")
  end
end
local good, why = xpcall(run, debug.traceback)
if not good then check(false, "the walk ran to its end", why) end
if not keep then exec("ok.ReaderUI use classic"); fs.sleep(1); call("reader_stop", { lane = lane }) end
if not head and not reverse then
  -- A machine at work misses one now and then; a page that is not read ahead misses most.
  check(quick > 0 and slow <= (quick + slow) * 0.05, "clicks on her within two frames, first ones too", ("%d of %d"):format(quick, quick + slow))
end
io.write(("%d checks, %d failed\n"):format(checks, failed))
if reverse then print("reverse: " .. failed .. " checks failed") os.exit(failed > 0 and 0 or 1) end
os.exit(failed == 0 and 0 or 1)
