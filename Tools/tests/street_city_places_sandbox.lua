-- Run Tools/build_street_city_places.lua or Tools/export_street_city_game_places.lua with every file it writes sent to a
-- sandbox folder instead, and every later read of such a file served from there (the exporter reads what the build
-- wrote: places.json, city_anchors.json). Nothing in the checkout or in output/ changes. Loaded ahead of the tool:
--   lua.exe -e "OK_PLACES_SANDBOX='<dir>'; dofile('Tools/tests/street_city_places_sandbox.lua')" Tools\<tool>.lua
-- Used by Tools/tests/street_city_places_drift.lua (攻略 R2 #40).
local dir = assert(OK_PLACES_SANDBOX, 'OK_PLACES_SANDBOX not set')
local lfs = require('lfs')
local ROOT = (lfs.currentdir():gsub('\\', '/'):lower()) .. '/'
local function name(path)
  local p = tostring(path):gsub('\\', '/'):lower()
  if p:sub(1, #ROOT) == ROOT then p = p:sub(#ROOT + 1) end
  while p:sub(1, 2) == './' do p = p:sub(3) end
  return dir .. '/' .. p:gsub('[/:]', '_')
end
local real_open = io.open
OK_PLACES_SANDBOX_WRITES = {}
io.open = function(path, how)
  how = how or 'r'
  local mine = name(path)
  if how:find('[wa+]') then
    if not OK_PLACES_SANDBOX_WRITES[mine] then OK_PLACES_SANDBOX_WRITES[mine] = true
      local log = assert(real_open(dir .. '/writes.txt', 'ab')); log:write(tostring(path), '\n'); log:close() end
    return real_open(mine, how)
  end
  local f = real_open(mine, how)
  if f then return f end
  return real_open(path, how)
end
os.remove = function(path) error('sandbox: the tool removes ' .. tostring(path)) end
os.rename = function(a) error('sandbox: the tool renames ' .. tostring(a)) end
