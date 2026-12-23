-- A kind of her face picked the moment she is on screen, while her materials still compile, is the card opened again with it.
--   Tools\lua\lua.exe Tools\tests\reader_live_pick_early_smoke.lua [--card <png>] [--lane pickearly] [--reverse] [--keep]
-- Her final materials are held queued behind their stand-ins (ok.HoldStandIns 1), kinds are picked -- the face's own live ones,
-- and one only her looks show -- and then the materials are let in: every picture and value of her head and body must be those
-- of the working card opened again (ok.LiveEdit keep | reopen | diff), and nothing may load her. On 2026-12-23 what was written
-- while she was drawn with stand-ins was lost when the final materials came. --reverse (ok.LiveFace.Hold 1: picked and not
-- drawn) must fail. Card pictures and logs are private: they stay on this machine.
local ok = require "ok"
local proc, path, json, args = require "ok.proc", require "ok.path", ok.json, ok.args
local fs = require "okfs"
local function has(flag) for _, v in ipairs(arg) do if v == flag then return true end end return false end
local card, lane = path.abs(args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C050.png")), args.value(arg, "--lane", "pickearly")
local reverse, keep = has("--reverse"), has("--keep")
local MCP, pid = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\"), nil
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
local started = call("reader_launch", { lane = lane, no_build = true, card_directory = path.parent(card), width = 1600, height = 900,
  -- Held before she is opened, and opened by the launch: a load asked for here is answered only when every material is in.
  card = card, extra = { "-FORCELOGFLUSH", "-ExecCmds=ok.HoldStandIns 1" } })
local log = started:match('"log"%s*:%s*"([^"]+)"')
pid = started:match('"pid"%s*:%s*(%d+)')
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
-- The stand-ins still in place, as the log last counted them.
local function pending(from)
  local n
  for v in read():sub(from + 1):gmatch("OK progressive material %S+ [^\r\n]-pending=(%d+)") do n = tonumber(v) end
  return n or 0
end
local done, problem = pcall(function()
  local at = 0
  if not check(wait_for("OK load3d result ok=1", at, 240), "she is on screen") then return end
  fs.sleep(3)
  if reverse then exec("ok.LiveFace.Hold 1") end
  for _, pick in ipairs { { "cheek", 3 }, { "lip", 3 }, { "eyeshadow", 3 }, { "eyeline_down", 3 }, { "nose", 3 }, { "eyebrow", 3 }, { "eyebrow", 4 }, { "mole", 3 } } do
    local target = pick[1]
    call("reader_call", { action = "catalog", target = target, limit = 1 })
    local from
    for _ = 1, 40 do  -- (the kind's list can still be on its way)
      from = #read()
      exec("ok.LiveEdit pick " .. target .. " " .. pick[2])
      if not wait_for("OK live edit pick: the list is being read", from, 1) then break end
    end
    local how = wait_for("OK (l%S+ [^\r\n]*shown): ", from, 20) or wait_for("OK (live edit: %d+ values saved)", from, 5)
    check(how or reverse, target .. ": picked while she wears stand-ins", (how or "nothing") .. ", " .. pending(at) .. " slots queued")
  end
  -- Values of the materials alone: no picture is drawn for them.
  for _, key in ipairs { "face.baseMakeup.lipColor.0", "face.lipGlossPower", "face.eyelineColor.1" } do
    local from = #read()
    exec("ok.LiveEdit drag " .. key .. " 0.2 0.85 20")
    check(wait_for("OK live edit drag: key=[^\r\n]*", from, 20) and wait_for("OK live edit: %d+ values saved", from, 20), key .. ": moved while she wears stand-ins")
  end
  check(pending(at) > 0, "her final materials were still queued", pending(at) .. " slots")
  fs.sleep(2)
  local mark = #read()
  exec("ok.HoldStandIns 0")
  check(wait_for("OK progressive material final_ms=[%d.]+", mark, 240), "her final materials came")
  fs.sleep(3)
  exec("ok.LiveEdit keep")
  local loads = select(2, read():sub(at + 1):gsub("OK load3d card=", ""))
  check(loads <= 1, "nothing loaded her again", loads .. " loads")
  mark = #read()
  exec("ok.LiveEdit reopen")
  check(wait_for("OK live edit reopen: done", mark, 120), "the working card opens again")
  wait_for("OK progressive material final_ms=", mark, 15)  -- (none when every shader is there already)
  fs.sleep(2)
  mark = #read()
  exec("ok.LiveEdit diff")
  local diff = wait_for("OK live edit diff: [^\r\n]*", mark, 30) or "no answer"
  check(diff:find("max_error=0 ", 1, true) and diff:find("values=0 of", 1, true) and diff:find("unmatched=0 ", 1, true), "she is drawn the same", diff:gsub("^OK live edit diff: ", ""):sub(1, 300))
end)
if not done then check(false, "the run", tostring(problem)) end
if not keep then call("reader_stop", { lane = lane }) end
if reverse then print("reverse: " .. failed .. " checks failed") os.exit(failed > 0 and 0 or 1) end
print(failed .. " failed")
os.exit(failed == 0 and 0 or 1)
