-- Her hair's colours changed on screen are the card opened again with them, and nothing loads her for it.
--   Tools\lua\lua.exe Tools\tests\reader_live_hair_smoke.lua --cards <png[,png...]> [--sets kk,kks,classic] [--reverse] [--low-memory] [--lang zh-CN] [--keep]
-- For every card and interface: her under-hair gets a colour of its own, the page's button gives it to her hair and her brows
-- (kk, kks), the brows' page does the same from theirs, then single colours of single hairs are set as a slider sets them; what is drawn is kept and compared with the
-- working card opened again (`ok.LiveBody keep | reopen | diff`: her body, face and every part that has her hair's colours).
-- --reverse (ok.LiveBody.Hold 1: taken and not shown) must fail. Cards and logs are private: they stay on this machine.
local ok = require "ok"
local fs, path, proc, json = require "okfs", require "ok.path", require "ok.proc", ok.json

local function has(flag) for _, v in ipairs(arg) do if v == flag then return true end end return false end
local cards = ok.args.value(arg, "--cards")
local sets = ok.args.value(arg, "--sets", "kk,kks,classic")
local reverse, keep = has("--reverse"), has("--keep")
if not cards then io.stderr:write("--cards <png,...>\n") os.exit(2) end
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local PAGE = "體毛"
-- The buttons go by what they say, in the language the reader is set to (ui_text.toml: reader.hair.*).
local BUTTON = { "將體毛顏色套用到頭髮及眉毛", "将体毛颜色应用到头发和眉毛", "Apply body hair colour to hair and eyebrows", "陰毛の色を髪と眉に反映する" }
local BROWS = { "將眉色套用到頭髮及體毛", "将眉色应用到头发和体毛", "Apply eyebrow colour to hair and body hair", "眉の色を髪と陰毛に反映する" }
local lang = ok.args.value(arg, "--lang")

local pid  -- the reader's: said to every call, which otherwise looks for the game first (four seconds each)
local function call(tool, params)
  local r = proc.run({ MCP, "call", tool, json.encode(params) }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local gone = false
local function exec(command)
  local said = call("ui_exec", { command = command })
  -- A reader that is no more ends the run: every wait for it would hold the slot for nothing.
  if not gone and said:find("no game answers", 1, true) then gone = true error("the reader is gone", 0) end
  return said
end

local function press(names)
  local said = ""
  for _, name in ipairs(names) do said = exec("ok.ReaderScreen press " .. name) if said:find("ok tab", 1, true) then break end end
  return said
end

local function press(names)
  local said = ""
  for _, name in ipairs(names) do said = exec("ok.ReaderScreen press " .. name) if said:find("ok tab", 1, true) then break end end
  return said
end

local failed = 0
local function check(good, what, more)
  if not good then failed = failed + 1 end
  print((good and "ok    " or "FAIL  ") .. what .. (more and "  (" .. more .. ")" or ""))
  return good
end

local first = cards:match("[^,]+")
local started = call("reader_launch", { lane = "livehair", no_build = true, card_directory = path.parent(path.abs(first)), width = 1600, height = 900,
  extra = has("--low-memory") and { "-OKLowMemory" } or nil })
pid = started:match('"pid"%s*:%s*(%d+)')
local log = started:match('"log"%s*:%s*"([^"]+)"')
pid = started:match('"pid"%s*:%s*(%d+)')
if not log then print(started) os.exit(1) end
log = log:gsub("\\\\", "/")
if not path.is_file(log) then log = path.abs(log) end
log = require("ok.reader").own(log, call)
print("log " .. log)
local function read() local f = assert(io.open(log, "rb")); local t = f:read("a"); f:close(); return t end
local function wait_for(pattern, from, seconds)
  for _ = 1, seconds * 5 do
    local hit = read():sub(from + 1):match(pattern)
    if hit then return hit end
    fs.sleep(.2)
  end
end
-- One value set as soon as she can take it (her lists are read back after an open).
local function set(key, value, seconds)
  for _ = 1, (seconds or 20) * 4 do
    local at = #read()
    exec(("ok.LiveBody set %s %g"):format(key, value))
    if wait_for("OK live body set: key=" .. key:gsub("%.", "%%.") .. " taken=(%d)", at, 3) == "1" then return true end
    local since = read():sub(at + 1)
    local why = since:match("OK live hair: opened again (%b())")
    if why then return false, why end
    if since:find("OK live edit: her card has no " .. key, 1, true) then print("      this card has no " .. key) return true end
    fs.sleep(.25)
  end
end

local was
local done, problem = pcall(function()
  if lang then
    was = exec("ok.ReaderLang state"):match("ok lang=([%w%-]+)")
    check(exec("ok.ReaderLang use " .. lang):find("ok lang=" .. lang, 1, true), "the reader is in " .. lang, "was " .. tostring(was))
    fs.sleep(2)
  end
  if reverse then exec("ok.LiveBody.Hold 1") end
  for card in cards:gmatch("[^,]+") do
    card = path.abs(card)
    local name = card:match("[^/\\]+$")
    for ui in sets:gmatch("[^,]+") do
      exec("ok.ReaderUI use " .. ui)
      local at = #read()
      -- (the reader answers before its card list is there)
      for _ = 1, 120 do
        if call("reader_call", { action = "load", path = card }):find('"card"', 1, true) then break end
        fs.sleep(.5)
      end
      if not check(wait_for("OK load3d result ok=(1)", at, 180), name .. " " .. ui .. ": opens") then break end
      wait_for("OK progressive material final_ms=", at, 20)
      -- Her values are read when a page of her body is up.
      exec("ok.ReaderScreen category 身子") exec("ok.ReaderScreen sub " .. (ui == "classic" and "皮膚" or PAGE)) fs.sleep(1)
      check(set("body.underhairColor.0", 0.15, 30) and set("body.underhairColor.1", 0.45) and set("body.underhairColor.2", 0.75), "her under-hair takes a colour")
      fs.sleep(2)
      -- From the working card on: an OK card is opened from its own pack, the working card from the library and the mods, and
      -- where those two say different things of a part, that is no matter of these colours.
      exec("ok.LiveBody keep")
      at = #read()
      exec("ok.LiveBody reopen")
      wait_for("OK live body reopen: done", at, 90)
      wait_for("OK progressive material final_ms=", at, 6)
      fs.sleep(2)
      at = #read()
      exec("ok.LiveBody diff")
      local apart = wait_for("OK live body diff: [^\r\n]*", at, 60) or "no answer"
      if not apart:find("max_error=0 pixels=0 .- values=0 .- lacking=0") then print("      the card itself and its working card, no hair touched: " .. apart:gsub("^OK live body diff: ", "")) end
      exec("ok.ReaderScreen category 身子") exec("ok.ReaderScreen sub " .. (ui == "classic" and "皮膚" or PAGE)) fs.sleep(2)
      at = #read()
      local frames = {}
      if ui ~= "classic" then
        check(press(BUTTON):find("ok tab", 1, true), "the page's button is pressed")
        local shown = wait_for("OK live body shown: edit=%d+ what=hair [^\r\n]*", at, 10)
        -- (every hair of hers coloured by Material Editor: nothing to show)
        frames[#frames + 1] = shown and shown:match("frames=(%d+)") or "none"
        fs.sleep(2)
        -- And the brows' own button, from another colour.
        exec("ok.ReaderScreen category 臉") exec("ok.ReaderScreen sub 眉毛") fs.sleep(1.5)
        check(set("face.eyebrowColor.0", 0.55) and set("face.eyebrowColor.1", 0.2), "her brows take a colour")
        fs.sleep(1)
        local before = #read()
        local said = press(BROWS)
        -- (Her under-hair changes in the same frame: the line names either.)
        shown = wait_for("OK live body shown: edit=%d+ what=[^\r\n]*", before, 10)
        check(said:find("ok tab", 1, true) and (shown or frames[#frames] == "none"), "the brows' button is pressed", shown and shown:match("frames=%d+") or "nothing shown")
        fs.sleep(2)
      end
      check(set("hair.parts.0.baseColor.0", 0.9) and set("hair.parts.1.startColor.1", 0.7) and set("hair.parts.1.baseColor.2", 0.3)
, "single colours of her hair are taken")
      -- Outline and gloss: a part with a graph of its own has them built in, and says so.
      for _, key in ipairs { "hair.parts.0.outlineColor.0", "hair.parts.1.glossColor.2" } do
        local taken, why = set(key, 0.35)
        if not taken then print("      " .. key .. " needs an open: " .. tostring(why)) end
      end
      fs.sleep(3)
      local since = read():sub(at + 1)
      local texture = since:match("what=hair texture [^\r\n]*frames=(%d+)")
      check(not since:find("OK load3d card=", 1, true), "nothing loaded her again", "button in " .. (frames[1] or "-") .. " frames, texture in " .. (texture or "-"))
      exec("ok.LiveBody keep")
      at = #read()
      exec("ok.LiveBody reopen")
      check(wait_for("OK live body reopen: done", at, 90), "the working card opens again")
      wait_for("OK progressive material final_ms=", at, 6)
      fs.sleep(3)
      at = #read()
      exec("ok.LiveBody diff")
      local diff = wait_for("OK live body diff: [^\r\n]*", at, 60) or "no answer"
      -- Pictures of her face are the face's live edit (its own tests), not her hair: said, not counted.
      local face, others = {}, 0
      for name, n in read():sub(at + 1):gmatch("OK live body picture: part %d+ (%S+)[^\r\n]- differs in (%d+)") do
        if name:find("^cf_O") or name:find("^o_tang") then face[#face + 1] = name .. " " .. n else others = others + 1 end
      end
      if #face > 0 then print("      her face, not her hair, differs (pixels): " .. table.concat(face, ", ")) end
      if not check((diff:find("max_error=0 ", 1, true) or (#face > 0 and others == 0)) and diff:find(" values=0 ", 1, true) and diff:find("lacking=0", 1, true), "it draws the same hair", diff:gsub("^OK live body diff: ", "")) then
        local n = 0
        for line in read():sub(at + 1):gmatch("OK live body [vp][ai][lc][^:]*: [^\r\n]*") do n = n + 1 if n <= 6 then print("      " .. line) end end
      end
    end
  end
end)
if not done then check(false, "the run", tostring(problem)) end
if was then exec("ok.ReaderLang use " .. was) end  -- the choice is saved
if not keep then call("reader_stop", { lane = "livehair" }) end
if reverse then print("reverse: " .. failed .. " checks failed") os.exit(failed > 0 and 0 or 1) end
print(failed .. " failed")
os.exit(failed == 0 and 0 or 1)
