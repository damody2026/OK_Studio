-- 打包的 preflight 会不会因为「工作树有未提交的改动」而停下来，而且点出是哪个档？
--
-- 2026-12-17：有人在打包进行中改了 `mods.rs` 并重建 `ok-extract.exe`，那支就进了包（它自己的 mtime 露了馅）。
-- 抓到它靠的是协调者碰巧在看树 —— 没人看就混进去了。这支测试确认那道守门真的会响，而不是写了没作用。
--
--   Tools\lua\lua.exe Tools\tests\test_package_dirty_gate.lua
--
-- 作法：在 `Tools/ok-extract` 底下放一个未追踪的探针档，跑 preflight（用一个会被拒绝的 `--out`，所以它
-- 一定停在 preflight、不会真的去建东西），看讯息里有没有点名那个档；移走探针再跑一次，那一项必须消失。

local ok = require 'ok'
local path, proc = ok.path, ok.proc
local lua = path.join(ok.root, 'Tools/lua/lua.exe')
local script = path.join(ok.root, 'Tools/package_studio_release.lua')
local probe = path.join(ok.root, 'Tools/ok-extract/_dirty_gate_probe.tmp')
local failures = 0

local function case(what, want, got, said)
  if want ~= got then
    failures = failures + 1
    io.write(('FAIL  %s: wanted %s, got %s  %s\n'):format(what, tostring(want), tostring(got), said or ''))
  else
    io.write(('ok    %s\n'):format(what))
  end
end

-- `--out` 指进仓库里会被 preflight 拒绝，所以两次都停在 preflight；差别只在有没有「乾净工作树」那一项。
local function preflight()
  local r = proc.run({ lua, script, '--tag', 'DirtyGateProbe', '--cards',
    path.join(ok.root, 'Content/CharacterCards/StreetHeroines'),
    '--out', path.join(ok.root, 'Saved/Tests/dirty-gate-out') },
    { capture = true, merge = true, timeout = 900 })
  return (r.stdout or ''):gsub('%s+', ' ')
end

path.write_text(probe, 'a probe for the dirty-tree gate; the test deletes it again\n')
local with = preflight()
os.remove(probe)
local without = preflight()

case('a dirty tree stops packaging', true, with:find('a clean working tree', 1, true) ~= nil, with:sub(1, 200))
case('and the message names the file', true, with:find('_dirty_gate_probe.tmp', 1, true) ~= nil, '')
-- **Not "the clean run raises nothing"**: this is a shared working tree and another session almost always has
-- something uncommitted in these paths (2026-12-17: `oklib.rs`, `okstrict.rs`, `session.rs` were mid-edit while this
-- test was written, and the gate named them -- correctly). What must be true is that the gate stops naming the file
-- that went away, so the test asks that instead of assuming a clean machine.
case('and stops naming it once it is gone', false, without:find('_dirty_gate_probe.tmp', 1, true) ~= nil, without:sub(1, 200))
case('the probe is gone again', false, path.is_file(probe), '')

if failures > 0 then io.write(('\n%d case(s) failed\n'):format(failures)); os.exit(1) end
io.write('\nall cases passed\n')
