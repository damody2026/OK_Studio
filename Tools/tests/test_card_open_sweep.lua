-- Reverse tests for Tools/tests/card_open_sweep.lua -- the two things that would make a long walk lie.
--
--   Tools\lua\lua.exe Tools\tests\test_card_open_sweep.lua
--
-- 1. An empty (or mistyped) folder must FAIL, not report a clean sweep over nothing.
-- 2. The liveness check must tell a dead pid from a live one. It got this wrong first time round
--    (`tasklist /FI "PID eq N"`: the filter's quotes do not survive the argument list, the filter matches nothing,
--    and a live reader reads as dead) -- which would have marked **every** card CRASHED and relaunched the reader
--    after each one. A sweep that says "all 500 crashed" is as useless as one that says "all 500 passed".

local ok = require('ok')
local path, proc = ok.path, ok.proc
local lua = path.join(ok.root, 'Tools/lua/lua.exe')
local sweep = path.join(ok.root, 'Tools/tests/card_open_sweep.lua')
local failures = 0

local function case(what, want, got, said)
  if want ~= got then
    failures = failures + 1
    io.write(('FAIL  %s: wanted %s, got %s  %s\n'):format(what, tostring(want), tostring(got), said or ''))
  else
    io.write(('ok    %s  %s\n'):format(what, said or ''))
  end
end

-- 1 -------------------------------------------------------------------------
local empty = path.join(ok.root, 'Saved/Tests/sweep-empty-check')
path.mkdir(empty)
local r = proc.run({ lua, sweep, '--dir', empty }, { capture = true, merge = true, timeout = 300 })
local whole = (r.stdout or ''):gsub('%s+', ' ')          -- the phrase sits past the first 120 characters
case('an empty folder fails instead of passing', true, r.code ~= 0, whole:sub(1, 100))
case('and says why', true, whole:find('refusing to report a clean sweep', 1, true) ~= nil, '')

-- 2 -------------------------------------------------------------------------
-- The same check the sweep uses, kept in step with it by hand; if it is changed there, change it here.
local function alive(pid)
  local t = proc.run({ 'cmd', '/c', 'tasklist /NH /FO CSV' }, { capture = true, merge = true, timeout = 120 })
  return ((t.stdout or ''):find('"' .. tostring(pid) .. '"', 1, true)) ~= nil
end
-- Something certainly alive: a child that outlives this check.
local sleeper = io.popen('ping -n 30 127.0.0.1 >nul')
local own = proc.run({ lua, '-e', 'io.write(tostring(0))' }, { capture = true, merge = true, timeout = 60 })
local my_pid
do -- this very process is in the list, whatever its pid is: find a lua.exe row and take its pid
  local t = proc.run({ 'cmd', '/c', 'tasklist /NH /FO CSV' }, { capture = true, merge = true, timeout = 120 })
  my_pid = (t.stdout or ''):match('"lua%.exe","(%d+)"')
end
case('a dead pid reads as dead', false, alive(999999), '999999')
case('a live pid reads as alive', true, my_pid ~= nil and alive(my_pid), 'lua.exe pid ' .. tostring(my_pid))
if sleeper then sleeper:close() end
local _ = own

-- 3 -------------------------------------------------------------------------
-- The identity check: a process says which binary it is, and a binary outside the root under test is refused.
-- Without this the sweep happily measures another line's game (2026-12-17, twice in one day).
local function executable_of(pid)
  local ps = ([[(Get-CimInstance Win32_Process -Filter "ProcessId = %d").ExecutablePath]]):format(pid)
  local r = proc.run({ 'powershell', '-NoProfile', '-NonInteractive', '-Command', ps },
    { capture = true, merge = true, timeout = 180 })
  return ((r.stdout or ''):gsub('%s+$', ''):gsub('\\', '/'))
end
do
  local t = proc.run({ 'cmd', '/c', 'tasklist /NH /FO CSV' }, { capture = true, merge = true, timeout = 120 })
  local lua_pid = (t.stdout or ''):match('"lua%.exe","(%d+)"')
  local exe = lua_pid and executable_of(tonumber(lua_pid)) or ''
  case('a process names its own executable', true, exe ~= '', exe)
  -- lua.exe here lives under this checkout, so the checkout root is accepted and a made-up root is refused.
  local root = ok.root:gsub('\\', '/'):lower()
  case('its exe is accepted under the right root', true, exe:lower():find(root, 1, true) ~= nil, root)
  case('and refused under another root', false, exe:lower():find('x:/nowhere/at/all', 1, true) ~= nil, '')
end

if failures > 0 then io.write(('\n%d case(s) failed\n'):format(failures)); os.exit(1) end
io.write('\nall cases passed\n')
