-- **Opens card after card in ONE reader and keeps going when it dies.**
--
-- Why it exists: on 2026-12-17 the packaged reader took the whole program down on one original card
-- (`遐蝶C1 By_Makise`), and nothing we had would have found it -- the Rust-side sweeps open cards in the CLI, which
-- never runs the UE texture and material path that crashed, and the smoke tests open a handful of pinned cards.
-- A crash is also the one failure a per-card script cannot report: the process that would write the result is the
-- process that died. So this walks the list in one reader, writes each card's line **before** opening the next one,
-- and when the reader is gone it says so against the card that was open, relaunches, and carries on.
--
--   Tools\lua\lua.exe Tools\tests\card_open_sweep.lua --dir <卡片資料夾> [--random 500] [--out <tsv>]
--                                                     [--lane sweep] [--resume] [--minutes 20] [--seed 1]
--
-- Reads `--dir` recursively for *.png. `--random N` takes N of them (with `--seed`, the same N again).
-- `--resume` skips every card the output already has a line for, so a run stopped by the 20-minute slot rule
-- (or by anything else) continues where it left off.
--
-- One line per card, tab separated: card, outcome (ok / open-failed / CRASHED / no-answer), parts, components,
-- zero_extent, seconds, and whatever the reader said. **A card that crashed the reader is the point of the run**;
-- the last line of the output names it.
--
-- Slot discipline (Docs/MEASUREMENT_RULES.md, the user's 20-minute rule): it claims a slot, and every `--minutes`
-- it releases and re-claims, so anyone queued gets the machine. The reader keeps running across that, since
-- stopping it would lose the one thing a long walk is for -- state that only builds up after many opens.

local ok = require('ok')
local json, path, proc, time = ok.json, ok.path, ok.proc, require('ok.time')
local lfs = require('lfs')

local args = { dir = nil, random = nil, out = nil, lane = 'sweep', resume = false, minutes = 20, seed = 1 }
do
  local i = 1
  while arg[i] do
    local k = arg[i]:match('^%-%-(.+)$')
    if k == 'resume' then args.resume = true
    elseif k then i = i + 1; args[k] = arg[i]
    else error(('unexpected argument %q'):format(arg[i])) end
    i = i + 1
  end
  args.random = args.random and tonumber(args.random) or nil
  args.minutes = tonumber(args.minutes) or 20
  args.shots_every = tonumber(args.shots_every) or 1
  args.seed = tonumber(args.seed) or 1
  assert(args.dir, 'say which folder to read with --dir')
end

-- `--root <folder>` 走打好的套件（预设是这棵 checkout）。交付前要验的是套件里的读卡器，不是开发树的。
local root = (args.root or ok.root):gsub('\\', '/')
local shots_every = args.shots_every
if args.shots then args.shots = args.shots:gsub('\\', '/'); path.mkdir(args.shots) end
-- 画面滤镜必须是原作預設：smoke 会把它换成グリーンアクセント来验那个功能，设定写进 stage 的
-- `GameUserSettings.ini`；没还原就跑，件数照样对、画面却不是使用者会看到的那个（2026-12-17 的 12 张就是这样）。
do
  local builds = path.join(root, 'Saved/StreetSocial/Build')
  local bad = {}
  for _, name in ipairs(path.is_dir(builds) and path.list(builds) or {}) do
    if name:sub(-6) == '.stage' then
      local f = io.open(path.join(builds, name, 'Windows/OpenKoikatsu/Saved/Config/Windows/GameUserSettings.ini'), 'rb')
      if f then
        local filter = (f:read('a') or ''):match('Filter%s*=%s*([^\r\n]*)'); f:close()
        if filter and filter ~= '' and filter ~= 'default' then bad[#bad + 1] = ('%s has Filter=%s'):format(name, filter) end
      end
    end
  end
  assert(#bad == 0, 'not on 原作預設: ' .. table.concat(bad, ', ')
    .. ' -- run Tools/tests/package_reset_state.lua first')
end
local mcp = root .. '/Tools/ok-game-mcp/target/release/ok-game-mcp.exe'
local slot_tool = 'C:/portable/OpenKoikatsu/Tools/lua/lua.exe'
local slot_script = 'C:/portable/OpenKoikatsu/Tools/unreal_slot.lua'
local out_path = args.out or (root .. '/Saved/Tests/card-open-sweep.tsv')

-- `lfs.dir`, never `io.popen("dir")`: a popen listing comes back blank from some shells and then a whole folder is
-- silently skipped, which reads as "every card passed" (the rule in CLAUDE.md memory, learned the hard way).
local function cards_under(dir)
  local found = {}
  local function walk(d)
    local it, dir_obj = lfs.dir(d)
    for name in it, dir_obj do
      if name ~= '.' and name ~= '..' then
        local full = d .. '/' .. name
        local mode = lfs.attributes(full, 'mode')
        if mode == 'directory' then walk(full)
        elseif mode == 'file' and name:lower():match('%.png$') then found[#found + 1] = full end
      end
    end
  end
  walk((dir:gsub('\\', '/'):gsub('/$', '')))
  table.sort(found)
  return found
end

local function call(tool, payload, port)
  local env = { OK_ROOT = root }
  if port then env.OK_CONTROL_PORT = tostring(port) end
  -- `json.encode({})` writes `[]`, which the tool refuses ("the arguments must be a JSON object, got []").
  local body = next(payload) == nil and '{}' or json.encode(payload)
  local r = proc.run({ mcp, 'call', tool, body }, { capture = true, merge = true, timeout = 1800, env = env })
  return r.code, r.stdout or ''
end

-- **Only ever the instance I started, in THIS checkout.** `game_instances` returns no `exe`; identity is the
-- `mailbox` path plus the pid the launch reported. Skipping this on 2026-12-17 sent a dozen requests into another
-- line's running game -- and ok-game-mcp falls back to a default port when it finds no instance under OK_ROOT, so
-- "something answered" never means "mine answered".
local function mine(want_pid)
  local _, text = call('game_instances', {})
  for obj in text:gmatch('%b{}') do
    local mailbox = (obj:match('"mailbox"%s*:%s*"([^"]+)"') or ''):gsub('\\', '/'):lower()
    local pid = obj:match('"pid"%s*:%s*(%d+)')
    local port = obj:match('"port_ui"%s*:%s*"?(%d+)') or obj:match('"port"%s*:%s*"?(%d+)')
    if port and pid and mailbox:find(root:lower(), 1, true) and (not want_pid or pid == tostring(want_pid)) then
      return tonumber(port), tonumber(pid)
    end
  end
  return nil, nil, text:sub(1, 200):gsub('%s+', ' ')
end

-- Whether the reader is still there. **`tasklist /FI "PID eq N"` does not work from here**: the quotes the filter
-- needs do not survive the argument list, the filter matches nothing, and every card then reads as CRASHED -- which
-- is how this was caught (reverse test, 2026-12-17: a live pid came back false). Listing in CSV needs no quotes,
-- and the pid is its own field, so `"N"` cannot match another column.
-- **Before anything is measured, the process says which binary it is.** Not the arguments we passed, not the
-- command line: 2026-12-17 measured the wrong program twice in one day -- once by sending a dozen requests into
-- another line's running game, once by swapping an exe into a stage and never noticing the launcher still ran the
-- old one (the command line carried the `-Stage` it had ignored). A reading taken from the wrong binary is worse
-- than no reading, so a run whose exe is not under the root being tested is aborted, not counted.
local function executable_of(pid)
  local ps = ([[(Get-CimInstance Win32_Process -Filter "ProcessId = %d").ExecutablePath]]):format(pid)
  local r = proc.run({ 'powershell', '-NoProfile', '-NonInteractive', '-Command', ps },
    { capture = true, merge = true, timeout = 180 })
  return ((r.stdout or ''):gsub('%s+$', ''):gsub('\\', '/'))
end

local function assert_under_root(pid, expected_root)
  local exe = executable_of(pid)
  if exe == '' then error(('cannot read the executable of pid %d: not measuring a process I cannot identify'):format(pid)) end
  if not exe:lower():find(expected_root:lower(), 1, true) then
    error(('pid %d runs %s, which is not under %s: that is a different program, so this run is not counted')
      :format(pid, exe, expected_root))
  end
  return exe
end

local function alive(pid)
  if not pid then return false end
  local r = proc.run({ 'cmd', '/c', 'tasklist /NH /FO CSV' }, { capture = true, merge = true, timeout = 120 })
  local text = r.stdout or ''
  if text == '' then error('tasklist said nothing: cannot tell whether the reader is alive, so not calling it either way') end
  return text:find('"' .. tostring(pid) .. '"', 1, true) ~= nil
end

local launched_pid, port
-- `OK_LOG_PNG_SIZE=1` makes the reader print every texture's incoming size beside the top mip it built
-- (`KKRuntimeMaterial.cpp`'s `bLogPngSize`). **That is how the crash class gets identified at all**: a mip chain
-- only takes the general area box where a side stops halving evenly, so the textures that reach it are the ones
-- whose dimensions are not powers of two -- and those dimensions live inside Unity bundles, where nothing outside
-- the extractor can read them cheaply. A sweep that opens cards anyway can record them for free, so the next run
-- can be aimed instead of random.
local function launch()
  local c, t = call('reader_launch', { root = root, lane = args.lane, timeout_s = 1800,
    env = { OK_LOG_PNG_SIZE = '1' } })
  launched_pid = tonumber(t:match('"pid"%s*:%s*(%d+)') or '')
  if c ~= 0 then
    -- A lane already in use names the pid that holds it, and that pid is mine from an earlier run of this script.
    launched_pid = tonumber(t:match('pid%s*%[?(%d+)') or '') or launched_pid
  end
  for _ = 1, 90 do
    port = select(1, mine(launched_pid))
    if port then return true end
    time.sleep(2)
  end
  return false, t:sub(1, 200):gsub('%s+', ' ')
end

local function slot(verb, note)
  local cmd = { slot_tool, slot_script, verb, 'e-cardload' }
  if note then cmd[#cmd + 1] = note end
  local r = proc.run(cmd, { capture = true, merge = true, timeout = 1800 })
  return r.code, ((r.stdout or ''):gsub('%s+$', ''))
end

-- ------------------------------------------------------------------ the walk

local all = cards_under(args.dir)
assert(#all > 0, ('no *.png under %s -- refusing to report a clean sweep over nothing'):format(args.dir))
if args.random then
  math.randomseed(args.seed)
  for i = #all, 2, -1 do local j = math.random(i); all[i], all[j] = all[j], all[i] end
  local take = {}
  for i = 1, math.min(args.random, #all) do take[i] = all[i] end
  all = take
end

local done = {}
if args.resume then
  local f = io.open(out_path, 'rb')
  if f then
    for line in f:read('a'):gmatch('[^\r\n]+') do
      local card = line:match('^([^\t]+)\t')
      if card and card ~= 'card' then done[card] = true end
    end
    f:close()
  end
end

path.mkdir((out_path:match('^(.*)/[^/]+$')))
local out = assert(io.open(out_path, args.resume and 'ab' or 'wb'))
if not args.resume then out:write('card\toutcome\tparts\tcomponents\tzero_extent\tseconds\tsaid\n'); out:flush() end

local code, said = slot('claim', 'card open sweep')
io.write(('  slot claim -> %d  %s\n'):format(code, said))
if code ~= 0 then out:close(); io.write('  did not get a slot; nothing opened\n'); os.exit(2) end

local function release() slot('release') end
local held_since = os.clock()
local crashes, opened, skipped = {}, 0, 0

local okrun, err = pcall(function()
  assert(launch())
  io.write(('  reader pid %s on port %s\n'):format(tostring(launched_pid), tostring(port)))
  io.write(('  it runs %s\n'):format(assert_under_root(launched_pid, root)))
  for index, card in ipairs(all) do
    if done[card] then skipped = skipped + 1 goto continue end

    -- Yield the machine every `--minutes`, then take it back (the reader stays up across the gap).
    if (os.clock() - held_since) / 60 >= args.minutes then
      release()
      io.write(('  yielded the slot after %.0f min at card %d\n'):format((os.clock() - held_since) / 60, index))
      local c2, s2 = slot('claim', 'card open sweep (continuing)')
      io.write(('  slot re-claim -> %d  %s\n'):format(c2, s2))
      if c2 ~= 0 then error(('lost the slot at card %d of %d: %s'):format(index, #all, s2)) end
      held_since = os.clock()
    end

    local began = os.clock()
    local oc, ot = call('reader_call', { action = 'open', path = card, timeout_s = 900 }, port)
    local outcome, parts, comps, zero = 'ok', '', '', ''
    if not alive(launched_pid) then
      outcome = 'CRASHED'
      crashes[#crashes + 1] = card
    elseif oc ~= 0 then
      outcome = 'open-failed'
    else
      local _, st = call('reader_call', { action = 'state' }, port)
      -- **栏位名是从 state 本身看来的，不是猜的**（2026-12-17 猜 `"parts"`，整轮拿回 `parts=?` 而每一行
      -- 看起来都成功）：件数在 `accessory_parents.drawn_parts_num`；`components` 与 `zero_extent` 这两个
      -- 栏位 state 里**根本没有** —— `too_small=` 是 OK 卡走查（oklib.rs 的 OKPARTS）的栏位，读卡器不印。
      -- 留空字串而不是补 0：没量到就是没量到。
      parts = st:match('"drawn_parts_num"%s*:%s*(%d+)') or ''
      comps = ''
      zero = ''
      if parts == '' then outcome = 'no-answer' end
      -- `--shots <dir>`：每张卡存一张头部照。**件数这一类数字看不出「换成了错的东西」** —— 2026-12-17
      -- 拾光同一套在两包之间从蝴蝶结发箍变成橘色帽子，件数只从 44 变 49，画面才看得出来。两轮跑同一批
      -- 卡（同 seed）就能逐张比。`--shots-every N` 可以每 N 张存一张。
      if args.shots and (opened % shots_every == 0) then
        local pc = select(1, call('ui_press', { label = '正面' }, port))
        local vc = select(1, call('ui_press', { label = '臉部' }, port))
        if pc == 0 and vc == 0 then
          local sc, stext = call('ui_screenshot', {}, port)
          local shot = sc == 0 and (stext:match('([%a]:[^"\r\n]-%.png)') or stext:match('(%S+%.png)')) or nil
          if shot then
            local src = io.open(shot, 'rb')
            if src then
              local data = src:read('a'); src:close()
              local safe = card:match('[^/]+$'):gsub('%.png$', ''):gsub('[^%w%-%_%.]', '_'):sub(1, 60)
              local dst = io.open(('%s/%04d_%s.png'):format(args.shots, index, safe), 'wb')
              if dst then dst:write(data); dst:close() end
            end
          end
        end
      end
    end
    opened = opened + 1
    -- Written before the next open: if that one kills the reader, this line is already on disk.
    out:write(('%s\t%s\t%s\t%s\t%s\t%.1f\t%s\n'):format(card, outcome, parts, comps, zero,
      os.clock() - began, ot:sub(1, 160):gsub('%s+', ' ')))
    out:flush()
    io.write(('  %d/%d %s -> %s %s\n'):format(index, #all, card:match('[^/]+$'), outcome, parts))

    if outcome == 'CRASHED' then
      io.write(('  *** the reader died on %s; relaunching and carrying on\n'):format(card))
      if not launch() then error(('could not relaunch after %s'):format(card)) end
      assert_under_root(launched_pid, root)   -- the replacement has to be the same program too
    end
    ::continue::
  end
end)

release()
if launched_pid and alive(launched_pid) then call('reader_stop', { lane = args.lane }) end
out:close()

io.write(('\n  opened %d card(s), skipped %d already done, %d crash(es)\n'):format(opened, skipped, #crashes))
for _, c in ipairs(crashes) do io.write(('  CRASHED: %s\n'):format(c)) end
io.write(('  %s\n'):format(out_path:gsub('/', '\\')))
if not okrun then io.write(('  stopped early: %s\n'):format(tostring(err))); os.exit(1) end
os.exit(#crashes > 0 and 1 or 0)
