-- 同一个行程里把每张卡开两次，两次的读数必须一模一样。
--
-- 读卡器是一个行程一直换卡，所以「一张卡自己开得对」不代表使用者看到的是对的：2026-12-17 同一张卡在
-- 同一个行程里第一次 42 件、第二次 25 件，头发退回预设，身体也退回预设 —— 单张测试全绿，走查一张一个
-- 行程也全绿，只有「同一个行程开两次」看得见。这支脚本就是那个检查。
--
-- 用法：
--   Tools\lua\lua.exe Tools\tests\open_twice_same.lua <遊戲根目錄> <基礎庫> <卡…|資料夾>
--
-- 反面测试：**还没做成功，这支检查目前是未经证明的**（2026-12-17）。当天确实量到 42 件变 25 件
-- （纪录在 Saved/Tests/pkg-open-all-20261216/body2.log 与当时的终端输出），但事後用四种方式都重现不了：
--   ① 把 modsindex.rs 的 effective_tree 从 guid_archive 拿掉；
--   ② 让 uncensor_manifests 把 None 也记进快取、serves() 改回在重导向之前问；
--   ③ 把 modsindex.rs 整个退回提交里的版本；
--   ④ ②③ 再加上「开卡结束後才问 uncensor_guid_known」（当时 OKPARTS 那行就是这样写的）。
-- 四次都是 PASS。所以：不知道当时是哪一项造成的，也不知道这支脚本测不测得出同一件事。遇到它 FAIL
-- 要当真，但它 PASS **不构成**「同一行程换卡没问题」的证据。谁重现得出来，请把方法补在这里。

local ok = require('ok')
local lfs = require('lfs')

local game, lib = arg[1], arg[2]
if not game or not lib or not arg[3] then
  io.stderr:write('usage: open_twice_same.lua <game> <library> <card...|dir>\n')
  os.exit(2)
end

local cards = {}
for i = 3, #arg do
  local p = arg[i]
  local mode = lfs.attributes(p, 'mode')
  if mode == 'directory' then
    for name in lfs.dir(p) do
      if name:lower():match('%.png$') then cards[#cards + 1] = p .. '\\' .. name end
    end
  elseif mode == 'file' then
    cards[#cards + 1] = p
  else
    io.stderr:write('no such card: ' .. p .. '\n')
    os.exit(2)
  end
end
table.sort(cards)
if #cards == 0 then io.stderr:write('no cards given\n'); os.exit(2) end

-- Every card twice, in one process, in the order a walk would take them.
local args = {}
for _, c in ipairs(cards) do args[#args + 1] = c end
for _, c in ipairs(cards) do args[#args + 1] = c end

local exe = ok.root .. '/Tools/ok-extract/target/release/ok-extract.exe'
local cmd = { '"' .. exe .. '"', '"' .. game .. '"', '--oklib', 'hair-check' }
for _, a in ipairs(args) do cmd[#cmd + 1] = '"' .. a .. '"' end

local out = ok.root .. '/Saved/Tests/open_twice_same.log'
os.remove(out)
local line = table.concat(cmd, ' ') .. ' > "' .. out .. '" 2>&1'
os.execute('set OK_BASE_LIBRARY=' .. lib .. ' && set RAYON_NUM_THREADS=8 && ' .. line)

-- One reading per open, in order: parts/head/body/hair, and whether her own uncensor body went on.
local readings = {}
for text in io.lines(out) do
  local card, head, body, hair, parts = text:match('^OKPARTS\t(.-)\thead=(%d+)\tbody=(%d+)\thair=(%d+)\tparts=(%d+)')
  if card then
    local absent = text:match('\tabsent=(.-)\t') or ''
    local default_body = text:match('body_default=(%d)') or '?'
    readings[#readings + 1] = {
      card = card,
      reading = string.format('head=%s body=%s hair=%s parts=%s absent=%s body_default=%s',
        head, body, hair, parts, absent, default_body),
    }
  end
end

if #readings ~= #args then
  io.stderr:write(string.format('FAIL: %d opens asked for, %d OKPARTS lines read (see %s)\n', #args, #readings, out))
  os.exit(1)
end

local bad = 0
for i = 1, #cards do
  local first, second = readings[i], readings[i + #cards]
  if first.card ~= second.card then
    io.stderr:write(string.format('FAIL: the lines are not in the order asked for (%s vs %s)\n', first.card, second.card))
    os.exit(1)
  end
  if first.reading ~= second.reading then
    bad = bad + 1
    io.stderr:write(string.format('FAIL %s\n  first : %s\n  second: %s\n', first.card, first.reading, second.reading))
  end
end

if bad > 0 then
  io.stderr:write(string.format('%d of %d card(s) were read differently the second time in the same process.\n', bad, #cards))
  os.exit(1)
end
print(string.format('ok: %d card(s), each opened twice in one process, read the same both times', #cards))
