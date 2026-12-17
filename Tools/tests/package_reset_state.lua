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

print(('  %s: removed %d file(s), %d could not be removed, %d settings file(s) still present')
  :format(dry and 'dry run' or 'reset', removed, kept, settings_seen))
if kept > 0 then os.exit(1) end
if settings_seen > 0 and not dry then
  print('  the settings file is still there after the wipe: something re-created it (a game still running?)')
  os.exit(1)
end
