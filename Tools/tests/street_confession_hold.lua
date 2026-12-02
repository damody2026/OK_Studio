-- Guard for 攻略 R2 #29: every line of the confession script stays up for a reading time that grows with its length,
-- on the confession script's own path (AdvanceRelationshipDialogue), not on topic dialogue.
--
-- Needs a running StreetSocial game with a talk open (game_goto her, E). It plays her personality's confession
-- script, accept and refuse, through the real playback with nothing committed (ok.Street.Test confess), then reads the
-- game log:
--   "Street relationship hold: part i/n [his line only ]chars=C hold=H s"   what the script gave each of his lines
--   "Street galgame: his line read R s ... chars=C"                           how long his line was actually up
-- Each H must be the reading time for C characters, and each R at least that (scene seconds: a pause is not reading).
-- Reverse test: `ok.Street.HoldHisLine 0` (the old 1.2 s) makes it FAIL.
--
--   Tools\lua\lua.exe Tools\tests\street_confession_hold.lua [--log <game.log>] [--mcp <ok-game-mcp.exe>]
local ok = require "ok"
local path, proc, json = ok.path, ok.proc, ok.json

local args = { log = nil, mcp = path.join(ok.root, "Tools/ok-game-mcp/target/release/ok-game-mcp.exe") }
local i = 1
while i <= #arg do
  if arg[i] == "--log" then args.log = arg[i + 1]; i = i + 2
  elseif arg[i] == "--mcp" then args.mcp = arg[i + 1]; i = i + 2
  else io.stderr:write("unknown argument " .. arg[i] .. "\n"); os.exit(2) end
end

local function call(tool, payload)
  local r = proc.run({ args.mcp, "call", tool, json.encode(payload or {}) }, { capture = true })
  return (r.stdout or "") .. (r.stderr or "")
end

-- The game's log: given, or the one game_log names.
if not args.log then
  local out = call("game_log", { lines = 1 })
  args.log = out:match("([%w]:[^\r\n]-game%.log)")
end
if not args.log then io.stderr:write("no game log (is a game running?)\n"); os.exit(2) end

local function lines_of(file)
  local t = {}
  local f = io.open(file, "r")
  if not f then return t end
  for l in f:lines() do t[#t + 1] = l end
  f:close()
  return t
end

local function expected(chars) return math.min(5.0, math.max(1.2, 0.8 + 0.12 * chars)) end

local failures, checked, longest = {}, 0, 0
for _, mode in ipairs({ "accept", "refuse" }) do
  local start = #lines_of(args.log)
  call("game_exec", { command = "ok.Street.Test confess " .. mode })
  -- The inspector's answer goes to the log, not back through the console: find it there.
  local started, refused = false, nil
  for _ = 1, 10 do -- the log is flushed a moment later
    for k, l in ipairs(lines_of(args.log)) do
      if k > start and l:find("ok.Street.Test confess: actor=", 1, true) then started = true end
      if k > start and l:find("ok.Street.Test confess: ", 1, true) and not l:find("actor=", 1, true) then refused = l:match("confess: (.*)$") end
    end
    if started or refused then break end
    call("game_wait", { seconds = 1 })
  end
  if not started then
    failures[#failures + 1] = mode .. ": the dry run did not start: " .. (refused or "no answer in the log")
  else
    local done = false
    for _ = 1, 30 do
      call("game_wait", { seconds = 3 })
      local all = lines_of(args.log)
      for k = start + 1, #all do
        if all[k]:find("Street relationship dry run finished", 1, true) then done = true end
      end
      if done then break end
    end
    if not done then failures[#failures + 1] = mode .. ": the dry run did not finish in 90 s" end
    local all = lines_of(args.log)
    for k = start + 1, #all do
      local l = all[k]
      local c, h = l:match("Street relationship hold: part %d+/%d+ [%a ]*chars=(%d+) hold=([%d%.]+) s")
      if c and tonumber(c) > 0 then -- 0: a part where only she speaks
        c, h = tonumber(c), tonumber(h)
        local want = expected(c)
        if l:find("his line only", 1, true) then want = math.max(2.0, want) end
        checked = checked + 1
        longest = math.max(longest, c)
        if math.abs(h - want) > 0.15 then
          failures[#failures + 1] = ("%s: his line of %d characters held %.1f s, its reading time is %.1f s"):format(mode, c, h, want)
        end
      end
      local r, rc = l:match("Street galgame: his line read ([%d%.]+) s before her answer %(wall [%d%.]+ s, chars=(%d+)")
      if r then
        r, rc = tonumber(r), tonumber(rc)
        if r + 0.15 < expected(rc) then
          failures[#failures + 1] = ("%s: his line of %d characters was up %.1f s before her answer, its reading time is %.1f s"):format(mode, rc, r, expected(rc))
        end
      end
    end
  end
end

if checked < 2 then failures[#failures + 1] = ("only %d confession lines were seen in %s"):format(checked, args.log) end
if longest < 10 then failures[#failures + 1] = ("no confession line of 10+ characters was checked (longest %d): a short line cannot tell 1.2 s from a reading time"):format(longest) end

print(("confession lines checked: %d (longest %d characters), log %s"):format(checked, longest, args.log))
if #failures == 0 then
  print("PASS: every confession line stays up its reading time")
  os.exit(0)
end
print("FAIL:")
for _, f in ipairs(failures) do print("  " .. f) end
os.exit(1)
