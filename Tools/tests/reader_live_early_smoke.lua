-- A body setting changed the moment she is on screen, while her materials still compile, is the card opened again with it.
--   Tools\lua\lua.exe Tools\tests\reader_live_early_smoke.lua --card <png> [--reverse] [--keep]
-- The slider is moved as soon as the reader can edit her (her final materials are then still queued behind stand-ins), the
-- skin's kinds after it; once every material is in, what is drawn is compared with the working card opened again
-- (`ok.LiveBody keep | reopen | diff`). Nothing may load her again. --reverse (ok.LiveBody.Hold 1: set and not shown) must fail.
-- Card pictures and logs are private: they stay on this machine.
local ok = require "ok"
local args, fs, path, proc, json = require "ok.args", require "okfs", require "ok.path", require "ok.proc", ok.json

local function has(flag) for _, v in ipairs(arg) do if v == flag then return true end end return false end
local o = { card = args.value(arg, "--card", nil), reverse = has("--reverse"), keep = has("--keep") }
if not o.card then io.stderr:write("--card <png>\n") os.exit(2) end
local card = path.abs(o.card)
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")

local function call(tool, params)
  local r = proc.run({ MCP, "call", tool, json.encode(params) }, { capture = true })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command) return call("ui_exec", { command = command }) end

local failed = 0
local function check(good, what, more)
  if not good then failed = failed + 1 end
  print((good and "ok    " or "FAIL  ") .. what .. (more and "  (" .. more .. ")" or ""))
  return good
end

local started = call("reader_launch", { lane = "bodyearly", no_build = true, card_directory = path.parent(card), width = 1600, height = 900 })
local log = started:match('"log"%s*:%s*"([^"]+)"')
if not log then print(started) os.exit(1) end
log = log:gsub("\\\\", "/")
if not path.is_file(log) then log = path.abs(log) end
log = require("ok.reader").own(log, call)
print("log " .. log)
local function read() local f = assert(io.open(log, "rb")); local t = f:read("a"); f:close(); return t end
local function wait_for(pattern, from, seconds)
  for _ = 1, seconds * 10 do
    local hit = read():sub(from + 1):match(pattern)
    if hit then return hit end
    fs.sleep(.1)
  end
end

local done, problem = pcall(function()
  if o.reverse then exec("ok.LiveBody.Hold 1") end
  -- Armed before she is opened: a command from here takes longer than her materials do.
  exec("ok.HoldStandIns 1")
  exec("ok.LiveBody early body.skinMainColor.0 0.55 body.skinMainColor.1 0.35 body.skinGlossPower 0.9 body.nipColor.0 0.7")
  local at = #read()
  call("reader_call", { action = "load", path = card })
  local queued = wait_for("OK live body early: taken with queued=(%d+)", at, 240)
  if not check(queued, "she takes an edit") then return end
  check(tonumber(queued) > 0, "her materials were still queued", queued .. " slots")
  fs.sleep(3)
  exec("ok.HoldStandIns 0")
  local final = wait_for("OK progressive material final_ms=[%d.]+", at, 240)
  check(final, "her final materials came", final)
  fs.sleep(4)
  exec("ok.LiveBody keep")
  local loads = select(2, read():sub(at + 1):gsub("OK load3d card=", ""))
  check(loads <= 1, "nothing loaded her again", loads .. " loads")
  local mark = #read()
  exec("ok.LiveBody reopen")
  check(wait_for("OK live body reopen: done", mark, 60), "the working card opens again")
  wait_for("OK progressive material final_ms=", mark, 15)	-- (none when every shader is there already)
  fs.sleep(2)
  mark = #read()
  exec("ok.LiveBody diff")
  local diff = wait_for("OK live body diff: [^\r\n]*", mark, 30) or "no answer"
  check(diff:find("max_error=0 ", 1, true) and diff:find(" values=0 ", 1, true) and diff:find("lacking=0", 1, true), "it draws the same body", diff:gsub("^OK live body diff: ", ""))
end)
if not done then check(false, "the run", tostring(problem)) end
if not o.keep then call("reader_stop", { lane = "bodyearly" }) end
if o.reverse then
  print("reverse: " .. failed .. " checks failed")
  os.exit(failed > 0 and 0 or 1)
end
print(failed .. " failed")
os.exit(failed == 0 and 0 or 1)
