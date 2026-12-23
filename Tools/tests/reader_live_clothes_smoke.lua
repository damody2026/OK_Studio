-- Her skin changed after her clothes were: what is drawn is the card opened again.
--   Tools\lua\lua.exe Tools\tests\reader_live_clothes_smoke.lua --card <png> [--set kk] [--reverse] [--low-memory] [--keep]
-- She is put in the next outfit, then in another garment, then in the next outfit again; after each the skin's colour, its gloss
-- and a kind are changed as the page does, and compared with the working card opened again (`ok.LiveBody keep | reopen | diff`).
-- A card whose stockings show skin (KK_384915, Faelynn) also has garments drawn with the body's own material.
-- --reverse (ok.LiveBody.Hold 1: taken and not shown) must fail. Cards and logs are private: they stay on this machine.
local ok = require "ok"
local fs, path, proc, json = require "okfs", require "ok.path", require "ok.proc", ok.json

local function has(flag) for _, v in ipairs(arg) do if v == flag then return true end end return false end
local card, ui = ok.args.value(arg, "--card"), ok.args.value(arg, "--set", "kk")
local garment = ok.args.value(arg, "--garment", "clothes1")
local reverse, keep = has("--reverse"), has("--keep")
if not card then io.stderr:write("--card <png>\n") os.exit(2) end
card = path.abs(card)
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local pid  -- named, a call does not look for the game first (1.2 s to 0.05 s)
local function call(tool, params)
  local r = proc.run({ MCP, "call", tool, json.encode(params) }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command) return call("ui_exec", { command = command }) end
local failed = 0
local function check(good, what, more)
  if not good then failed = failed + 1 end
  print((good and "ok    " or "FAIL  ") .. what .. (more and "  (" .. more .. ")" or ""))
  return good
end

local started = call("reader_launch", { lane = "liveclothes", no_build = true, card_directory = path.parent(card), width = 1600, height = 900,
  extra = has("--low-memory") and { "-OKLowMemory" } or nil })
pid = started:match('"pid"%s*:%s*(%d+)')
local log = started:match('"log"%s*:%s*"([^"]+)"')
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
local function set(key, value)
  for _ = 1, 40 do
    local at = #read()
    exec(("ok.LiveBody set %s %g"):format(key, value))
    if wait_for("OK live body set: key=" .. key:gsub("%.", "%%.") .. " taken=(%d)", at, 3) == "1" then return true end
    fs.sleep(.5)
  end
end
local function page() exec("ok.ReaderScreen category 身子") exec("ok.ReaderScreen sub 全身") fs.sleep(1) end

local round = 0
local function skin(what)
  round = round + 1
  page()
  local from = #read()
  check(set("body.skinMainColor.0", 0.5 + 0.1 * round) and set("body.skinMainColor.1", 0.8 - 0.1 * round) and set("body.skinGlossPower", 0.2 * round), what .. ": her skin takes the values")
  exec("ok.LiveEdit pick nipple " .. round + 1)
  local picked = wait_for("OK live edit pick: ([^\r\n]*)", from, 10) or "no answer"
  if picked:find("being read", 1, true) then fs.sleep(12) local at = #read() exec("ok.LiveEdit pick nipple " .. round + 1) picked = wait_for("OK live edit pick: ([^\r\n]*)", at, 10) or "no answer" end
  check(picked:find("old_way=0", 1, true), "a kind is taken", picked:sub(1, 90))
  fs.sleep(4)
  check(not read():sub(from + 1):find("OK load3d card=", 1, true), "nothing loaded her again")
  exec("ok.LiveBody keep")
  local function camera() return exec("ok.ReaderScreen look"):match("camera yaw=%S+ pitch=%S+") or "?" end
  local camera_before = camera()
  local at = #read()
  exec("ok.LiveBody reopen")
  check(wait_for("OK live body reopen: done", at, 90), "the working card opens again")
  wait_for("OK progressive material final_ms=", at, 6)
  fs.sleep(3)
  print("      camera " .. camera_before .. ", opened again " .. camera())
  at = #read()
  exec("ok.LiveBody diff")
  local diff = wait_for("OK live body diff: [^\r\n]*", at, 60) or "no answer"
  check(diff:find("max_error=0 ", 1, true) and diff:find(" values=0 ", 1, true) and diff:find("lacking=0", 1, true), "it draws the same body", diff:gsub("^OK live body diff: ", ""))
end
local function opened(from, what)
  local done = wait_for("OK load3d result ok=(%d)", from, 120)
  wait_for("OK progressive material final_ms=", from, 10)
  local copies = select(2, read():sub(from + 1):gsub("copy body material %->", ""))
  return check(done == "1", what, copies .. " garments drawn with her skin")
end

local done, problem = pcall(function()
  exec("ok.ReaderUI use " .. ui)
  if reverse then exec("ok.LiveBody.Hold 1") end
  local at = #read()
  -- (the reader answers before its card list is there)
  for _ = 1, 120 do
    if call("reader_call", { action = "load", path = card }):find('"card"', 1, true) then break end
    fs.sleep(.5)
  end
  if not opened(at, "she opens") then return end
  local function outfit()
    for _ = 1, 20 do
      local from = #read()
      exec("ok.LiveBody outfit")
      if wait_for("OK load3d card=", from, 3) then return opened(from, "she is in the next outfit " .. (read():sub(from + 1):match("OK live body outfit: now (%d+)") or "?")) end
      fs.sleep(1)
    end
    return check(false, "she is in the next outfit")
  end
  if outfit() then skin("after another outfit") end
  local from = #read()
  exec("ok.LiveEdit pick " .. garment .. " 5")
  if wait_for("OK load3d card=", from, 20) and opened(from, "she wears another garment (" .. garment .. ")") then skin("after another garment")
  else check(false, "she wears another garment", read():sub(from + 1):match("OK live edit pick: [^\r\n]*") or "no answer") end
  -- On to an outfit with garments that are drawn with her skin, where the card has one.
  for _ = 1, 7 do
    local begun = #read()
    if not outfit() then return end
    if read():sub(begun + 1):find("copy body material ->", 1, true) then break end
  end
  skin("after more outfits")
end)
if not done then check(false, "the run", tostring(problem)) end
if not keep then call("reader_stop", { lane = "liveclothes" }) end
if reverse then print("reverse: " .. failed .. " checks failed") os.exit(failed > 0 and 0 or 1) end
print(failed .. " failed")
os.exit(failed == 0 and 0 or 1)
