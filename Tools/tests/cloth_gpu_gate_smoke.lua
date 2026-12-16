-- Does the cloth GPU gate (`ok.ClothGpuVerify`) still say anything, and does it still SHOUT when it should?
--
--   Tools\lua\lua.exe Tools\tests\cloth_gpu_gate_smoke.lua <game.log> [--expect pass|fail] [--injected] [--skipped]
--
-- It reads one run's log and checks the report line `ok.ClothGpuVerify: ...` the gate prints for
-- `ok.ClothGpuVerifyStats`. **Not finding that line, or not being able to read it, is a FAIL** -- never a pass:
-- a measurement whose parse quietly fails is a measurement that always agrees with you
-- (Docs/MEASUREMENT_RULES.md).
--
-- The two reverse arms this exists for (Docs/H_SCENE_120FPS_PLAN.md):
--   coarse: `ok.ClothGpuSkip 16` leaves the lift's clear out  => --skipped, the line must say skip=16 and FAIL
--   fine:   `ok.ClothGpuVerifyInject 0.00001` puts a known    => --injected, the line must say inject!=0 and FAIL,
--           error on the finished move                           which is what shows the gate's reach is the
--                                                                1e-3 it claims and not just "a smashed one".
--
-- Why both: a gate nobody has seen fail is a gate whose reach nobody knows. PASS from this smoke means
-- "it answered, and it answered the way that run was set up to make it answer".

local ok = require "ok"

local args = {...}
local log_path, expect, injected, skipped = nil, nil, false, false
local i = 1
while i <= #args do
  local a = args[i]
  if a == "--expect" then i = i + 1; expect = args[i]
  elseif a == "--injected" then injected = true
  elseif a == "--skipped" then skipped = true
  elseif a:sub(1, 2) == "--" then io.stderr:write("unknown option " .. a .. "\n"); os.exit(2)
  else log_path = a end
  i = i + 1
end
if not log_path then
  io.stderr:write("usage: cloth_gpu_gate_smoke.lua <game.log> [--expect pass|fail] [--injected] [--skipped]\n")
  os.exit(2)
end

local fails = 0
local function step(name, good, detail)
  print((good and "ok   " or "FAIL ") .. name .. (detail and ("  " .. detail) or ""))
  if not good then fails = fails + 1 end
end

local f, err = io.open(log_path, "rb")
if not f then step("read the log", false, tostring(err)); os.exit(1) end
local text = f:read("a"); f:close()

-- The last report line in the run: each `ok.ClothGpuVerifyStats` prints one and resets.
local line
for l in text:gmatch("[^\r\n]+") do if l:find("ok%.ClothGpuVerify: garments=") then line = l end end
step("found the gate's report line", line ~= nil,
     line == nil and ("no `ok.ClothGpuVerify: garments=` in " .. log_path .. " -- was ok.ClothGpuVerify 1 set, and ok.ClothGpuVerifyStats run?") or nil)
if not line then os.exit(1) end

-- Every field this smoke judges on must parse. A missing one is a FAIL, not a default.
local function field(key, pattern)
  local v = line:match(key .. "=(" .. pattern .. ")")
  if v == nil then step("read " .. key, false, "not in the report line (the format changed?)") end
  return v
end
local function number(key) local v = field(key, "[%-%d%.e%+]+"); return v and tonumber(v) end
local function count(key) local v = field(key, "%d+"); return v and tonumber(v) end

local verdict = field("verdict", "%a[%a%-]*")
local garments = count("garments")
local skip = count("skip")
-- `inject=MIXED(lo..hi)` means the injection changed inside the window, so part of its frames carry one known error and
-- part another. That is not a number and must not be read as one (nor as 0): the window is unreadable, full stop.
local mixed = line:match("inject=MIXED%(([^%)]+)%)")
local inject = nil
if mixed then
  step("the window's injection is one value", false, "inject=MIXED(" .. mixed .. ") -- the cvar changed inside this window; take a fresh window")
else
  inject = number("inject")
end
local over_hard = line:match("drawn samples=%d+ max_m=[%-%d%.e%+]+ over_soft=%d+ over_hard=(%d+)")
if over_hard == nil then step("read drawn over_hard", false, "the drawn band's shape changed") else over_hard = tonumber(over_hard) end
if mixed or verdict == nil or garments == nil or skip == nil or inject == nil or over_hard == nil then
  print("FAIL the report line could not be read in full -- refusing to call that a pass")
  os.exit(1)
end

step("the gate saw garments", garments > 0, "garments=" .. garments)
step("a verdict was printed", verdict ~= "NO-DATA" and verdict ~= "NO-BASELINE", "verdict=" .. verdict)

-- The two reverse arms: the run was set up to make it fail, so a PASS here means the gate is deaf.
if skipped then
  step("the skip mask is in the reading", skip ~= 0, "skip=" .. skip)
  step("the gate caught the missing step", verdict == "FAIL", "verdict=" .. verdict)
end
if injected then
  step("the injection is in the reading", inject ~= 0, "inject=" .. string.format("%.3e", inject))
  step("the gate caught the injected error", verdict == "FAIL" and over_hard > 0,
       "verdict=" .. verdict .. " drawn_over_hard=" .. over_hard)
end
-- And a clean run must not quietly carry one of them.
if not skipped and not injected then
  step("nothing was left out", skip == 0, "skip=" .. skip)
  step("nothing was injected", inject == 0, "inject=" .. string.format("%.3e", inject))
end

if expect then
  local want = expect:upper()
  step("verdict is the one this run was set up for", verdict == want, "verdict=" .. verdict .. " expected=" .. want)
end

if fails > 0 then print(("\n%d check(s) FAILED: %s"):format(fails, line)); os.exit(1) end
print("\nall checks passed: " .. line)
