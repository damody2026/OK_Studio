-- 把一个打好的套件恢复成「没有人跑过」的样子：测试留下的设定、log、截图、MCP 状态全部清掉。
--
--   Tools\lua\lua.exe Tools\tests\package_reset_state.lua <套件资料夹> [--dry-run]
--
-- **为什麼需要这支**：smoke 会故意改设定（换滤镜、换介面风格、换语言）来验那些功能，而那些设定**存在 stage 的
-- `GameUserSettings.ini` 里**。2026-12-17 smoke 选了 `Filter=studio:16`（グリーンアクセント）没还原，之後拍的
-- 12 张照片整批是灰的；交到使用者手上的话，他一打开也是灰的。smoke 之後、拍照之前跑一次，交付前再跑一次。
--
-- **不碰 junction**：`.stage` 底下 `Windows\OpenKoikatsu\Content` 有三个 junction 指向套件自己的 Content，
-- 递回删除会把那些目标一起删掉。这支只动 `Saved`，而且逐项删档、不递回删资料夹本身。

local ok = require 'ok'
local path = ok.path
local pkg = (assert(arg[1], 'usage: package_reset_state.lua <package dir> [--dry-run]')):gsub('\\', '/')
local dry = false
for i = 2, #arg do if arg[i] == '--dry-run' then dry = true end end
assert(path.is_dir(pkg), 'not a folder: ' .. pkg)
assert(path.is_file(path.join(pkg, 'PACKAGE.json')), 'no PACKAGE.json: ' .. pkg .. ' does not look like a package')

local removed, kept = 0, 0

-- **清乾净与毁证是同一个动作。** 2026-12-17：套件在扫卡途中 GPU 当机（fragment shader 的 MMU fault），
-- 而那次当机**一个 crash dump 都没写出来** —— 唯一的证据就是那支 log。清包会把它一起清掉，而当时的崩溃
-- 判准正好是「数 dump」，所以就算证据还在也不会有人去看。所以：**先把当机证据搬走，再清其余；搬不成功
-- 就停下不清**（宁可留着脏的套件，也不要把唯一一份证据删掉）。
local CRASH_MARKS = { 'GPU crash detected', 'Fatal error', 'DEVICE_HUNG', 'DEVICE_REMOVED', 'MMU Fault' }
local function looks_like_crash(file)
  local f = io.open(file, 'rb'); if not f then return false end
  while true do
    local chunk = f:read(1024 * 1024); if not chunk then break end
    for _, mark in ipairs(CRASH_MARKS) do
      if chunk:find(mark, 1, true) then f:close(); return mark end
    end
  end
  f:close(); return false
end
local saved_evidence = 0
local function keep_evidence(dir, into)
  if not path.is_dir(dir) then return end
  for _, name in ipairs(path.list(dir)) do
    local full = path.join(dir, name)
    if path.is_dir(full) then keep_evidence(full, into)
    else
      local why = name:lower():match('%.nv%-gpudmp$') and 'gpu dump'
        or (name:lower():match('%.log$') and looks_like_crash(full))
      if why then
        path.mkdir(into)
        local src = io.open(full, 'rb'); local data = src and src:read('a'); if src then src:close() end
        local dst = data and io.open(path.join(into, name), 'wb')
        if not dst then
          error(('could not move the crash evidence %s to %s -- refusing to wipe, because this file is the only record of that crash (no dump is written for a GPU hang)')
            :format(full, into))
        end
        dst:write(data); dst:close()
        saved_evidence = saved_evidence + 1
        print(('  kept crash evidence (%s)  %s'):format(why, name))
      end
    end
  end
end

local function wipe(dir, what)
  if not path.is_dir(dir) then return end
  for _, name in ipairs(path.list(dir)) do
    local full = path.join(dir, name)
    if path.is_dir(full) then wipe(full, what)
    else
      if dry then print(('  would remove  %s'):format(full)) else
        if os.remove(full) then removed = removed + 1 else kept = kept + 1; print(('  COULD NOT REMOVE  %s'):format(full)) end
      end
    end
  end
end

-- 0. 先搬证据。**这一步失败就整支停下**（上面 keep_evidence 会 error），不会走到任何一次删除。
local evidence_dir = path.join(pkg, 'Saved/CrashEvidence')
if not dry then
  keep_evidence(path.join(pkg, 'Saved/Logs'), evidence_dir)
  for _, stage in ipairs(path.is_dir(path.join(pkg, 'Saved/StreetSocial/Build'))
      and path.list(path.join(pkg, 'Saved/StreetSocial/Build')) or {}) do
    keep_evidence(path.join(pkg, 'Saved/StreetSocial/Build', stage, 'Windows/OpenKoikatsu/Saved/Logs'), evidence_dir)
    keep_evidence(path.join(pkg, 'Saved/StreetSocial/Build', stage, 'Windows/OpenKoikatsu/Saved/Crashes'), evidence_dir)
  end
end

-- 1. 测试跑出来的 log、截图与 MCP 状态（套件根目录的 Saved）
for _, rel in ipairs({ 'Saved/Logs', 'Saved/OKControl', 'Saved/CharacterMCP', 'Saved/Studio', 'Saved/VideoMotions' }) do
  wipe(path.join(pkg, rel), rel)
end

-- 2. 每个 stage 自己的 Saved：设定、log、崩溃转储
local builds = path.join(pkg, 'Saved/StreetSocial/Build')
local stages = path.is_dir(builds) and path.list(builds) or {}
local settings_seen = 0
for _, name in ipairs(stages) do
  if name:sub(-6) == '.stage' then
    local saved = path.join(builds, name, 'Windows/OpenKoikatsu/Saved')
    for _, rel in ipairs({ 'Config', 'Logs', 'Crashes' }) do wipe(path.join(saved, rel), rel) end
    -- 说出来：滤镜就存在这里，而它是上一轮灰掉的原因
    local ini = path.join(saved, 'Config/Windows/GameUserSettings.ini')
    if path.is_file(ini) then settings_seen = settings_seen + 1 end
  end
end

print(('  %s: removed %d file(s), %d could not be removed, %d settings file(s) still present, %d crash file(s) kept in Saved/CrashEvidence')
  :format(dry and 'dry run' or 'reset', removed, kept, settings_seen, saved_evidence))
if kept > 0 then os.exit(1) end
if settings_seen > 0 and not dry then
  print('  the settings file is still there after the wipe: something re-created it (a game still running?)')
  os.exit(1)
end
