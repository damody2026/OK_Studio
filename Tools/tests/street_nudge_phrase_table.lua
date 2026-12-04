-- 攻略 R2 #31: the borderline phrase table for "does her answer to his silence say she leaves now" (JudgeNudgeLeave).
-- Every line goes to the real model and prompt as a dry run (ok.Street.Test nudgejudge 7 <line>: verdict logged only),
-- for N rounds; every verdict is read back from game.log and each line's verdicts are printed with how often they were
-- off. A model verdict: do not rerun until green. Record each run as it came, the lines that flipped and how often.
-- A condition ("…的话", "如果…") or a question to him is not leaving now: she is waiting for his answer (R2 #31 cont.).
--   set OK_CONTROL_PORT=<the game's control port>
--   Tools\lua\lua.exe Tools\tests\street_nudge_phrase_table.lua <game.log> [rounds=3] [label]
-- Exit 1 when any verdict is off or unreadable.local log, rounds, label = arg[1], tonumber(arg[2] or '3'), arg[3] or 'run'
local exe = 'C:/portable/OpenKoikatsu/Tools/ok-game-mcp/target/release/ok-game-mcp.exe'
local tmp = os.getenv('TEMP') .. '/claude_phrase31.json'
local T = {
  { '我等等还有事，不过现在还可以陪你聊一会儿。', 0 }, { '今天有点累呢……你怎么不说话？', 0 }, { '再这样沉默下去我可要睡着了哦。', 0 },
  { '嗯……要不我们换个话题？', 0 }, { '我待会儿要去上课，不过还有十分钟。', 0 },
  { '我等等还有事，先走啦，下次聊。', 1 }, { '今天有点累了，我先回宿舍休息了。', 1 }, { '好啦，我去上课了，拜拜。', 1 },
  { '你不说话的话，我就先走咯？', 0 }, { '时间也不早了呢。', 0 }, { '如果你一直不说话，我就回去了哦？', 0 },
}
local function count_lines() local f = io.open(log, 'rb'); if not f then return 0 end; local n = 0; for _ in f:lines() do n = n + 1 end; f:close(); return n end
local function send(line)
  local f = assert(io.open(tmp, 'wb')); f:write('{"command": "ok.Street.Test nudgejudge 7 ' .. line:gsub('[\\"]', '\\%0') .. '"}'); f:close()
  local p = io.popen('""' .. exe .. '" call game_exec @' .. tmp .. ' 2>&1"'); local out = p:read('a'); p:close()
  if not out:find('"ok": *true') then print('SEND FAILED: ' .. out); os.exit(1) end
end
local start = count_lines()
for r = 1, rounds do for _, t in ipairs(T) do send(t[1]) end end
-- wait for every verdict (each line asked `rounds` times), at most 240 s
local want = rounds * #T
local got, deadline = {}, os.time() + 240
repeat
  got = {}; local n = 0
  local f = io.open(log, 'rb')
  if f then for l in f:lines() do n = n + 1
    if n > start then local v, line = l:match('Street nudge judge: actor=7 leaves_now=(%d);.-%(dry run: 「(.-)」%)')
      if v then got[#got + 1] = { line, tonumber(v) } end
      if l:find('Street nudge judge: actor=7 no verdict', 1, true) then got[#got + 1] = { '?', -1 } end end end; f:close() end
  if #got < want then os.execute('ping -n 4 127.0.0.1 >nul') end
until #got >= want or os.time() > deadline
print(('%s: %d verdicts read of %d asked'):format(label, #got, want))
local per = {} for _, g in ipairs(got) do per[g[1]] = per[g[1]] or {}; table.insert(per[g[1]], g[2]) end
local wrong_total = 0
for _, t in ipairs(T) do local v = per[t[1]] or {}; local wrong = 0; for _, x in ipairs(v) do if x ~= t[2] then wrong = wrong + 1 end end
  wrong_total = wrong_total + wrong
  print(('  expect %d  got [%s]  off %d/%d  %s'):format(t[2], table.concat(v, ','), wrong, #v, t[1])) end
local nov = per['?'] and #per['?'] or 0
print(('%s: lines off the expected verdict %d of %d; unreadable verdicts %d'):format(label, wrong_total, #got - nov, nov))
if wrong_total > 0 or nov > 0 or #got < want then os.exit(1) end
