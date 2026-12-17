-- `package_reset_state.lua` 清包前要先把当机证据搬走。**反面测试是这支的重点**：种一支假的命中 log 与一个
-- 假的 .nv-gpudmp，确认它们被搬走而不是被删；再种一支普通 log，确认它照样被清掉 —— 一个「什麼都留」的
-- 实作也会通过前半，所以後半不可少。
--
--   Tools\lua\lua.exe Tools\tests\test_package_reset_evidence.lua

local ok = require 'ok'
local path, proc = ok.path, ok.proc
local root = ok.root
local tmp = path.join(root, 'Saved/Tests/_reset_evidence_probe')
local pass, fail = 0, 0
local function step(name, fn)
  local good, msg = fn()
  if good then pass = pass + 1; print(('  ok    %s  %s'):format(name, msg or ''))
  else fail = fail + 1; print(('  FAIL  %s  %s'):format(name, msg or '')) end
end
local function write(p, body)
  path.mkdir(p:match('^(.*)/[^/]+$'))
  local f = assert(io.open(p, 'wb')); f:write(body); f:close()
end

-- 做一个最小的假套件：有 PACKAGE.json、一个 stage、三种档案
local function build_probe()
  os.execute(('rmdir /s /q "%s" 2>nul'):format(tmp:gsub('/', '\\')))
  write(path.join(tmp, 'PACKAGE.json'), '{"probe":true}')
  local saved = path.join(tmp, 'Saved/StreetSocial/Build/Probe.stage/Windows/OpenKoikatsu/Saved')
  write(path.join(saved, 'Logs/crashed.log'),
    'some lines\n[2026.12.17-08.03.17:905][626]LogD3D12RHI: Error: GPU crash detected:\nmore\n')
  write(path.join(saved, 'Logs/ordinary.log'), 'nothing interesting here\n')
  write(path.join(saved, 'Crashes/D3D12.0.probe.nv-gpudmp'), 'binary-ish')
  write(path.join(saved, 'Config/Windows/GameUserSettings.ini'), '[X]\nFilter=studio:16\n')
  return saved
end

local saved = build_probe()
local r = proc.run({ path.join(root, 'Tools/lua/lua.exe'), path.join(root, 'Tools/tests/package_reset_state.lua'), tmp },
  { capture = true, merge = true, timeout = 600 })
local out = r.stdout or ''
local ev = path.join(tmp, 'Saved/CrashEvidence')

step('命中的 log 被搬走而不是被删', function()
  if not path.is_file(path.join(ev, 'crashed.log')) then return false, 'Saved/CrashEvidence 里没有 crashed.log：唯一一份当机纪录被清掉了' end
  return true, 'crashed.log 在 Saved/CrashEvidence'
end)
step('gpu dump 被搬走', function()
  if not path.is_file(path.join(ev, 'D3D12.0.probe.nv-gpudmp')) then return false, 'dump 没搬走' end
  return true, 'dump 在 Saved/CrashEvidence'
end)
-- 反面：普通 log 与设定还是要清掉，否则「全部保留」也会通过上面两条
step('普通 log 照样被清掉', function()
  if path.is_file(path.join(saved, 'Logs/ordinary.log')) then return false, '没清：这支变成「什麼都留」，那它就没有在清包' end
  return true, 'ordinary.log 已清'
end)
step('设定照样被清掉', function()
  if path.is_file(path.join(saved, 'Config/Windows/GameUserSettings.ini')) then return false, '设定还在：滤镜会留给使用者' end
  return true, '设定已清'
end)
-- **这条原本只检查那句话在不在，留了 0 份也会通过** —— 反面测试把它照出来了（把搬证据关掉，前两条
-- FAIL，这条照样 ok）。一个「只看有没有印」的检查，等於没检查，所以要求数字大於 0。
step('有讲出留了几份，而且不是 0', function()
  local n = tonumber(out:match('(%d+) crash file%(s%) kept'))
  if not n then return false, '输出没说留了几份：使用者不会知道 Saved/CrashEvidence 有东西' end
  if n == 0 then return false, '说留了 0 份，但这次种了 2 份该留的：没搬' end
  return true, (out:match('(%d+ crash file%(s%) kept[^\r\n]*)') or '')
end)

os.execute(('rmdir /s /q "%s" 2>nul'):format(tmp:gsub('/', '\\')))
print(('  %d passed, %d failed'):format(pass, fail))
os.exit(fail == 0 and 0 or 1)
