-- 攻略 R2 #40: regenerate the city place tables in a sandbox (Tools/tests/street_city_places_sandbox.lua: nothing in the
-- checkout or in output/ is written) and compare them with the committed ones. Every difference must be one listed in
-- Tools/tests/street_city_places_drift_known.lua, and every listed one must still be there; anything else fails.
--   Tools\lua\lua.exe Tools\tests\street_city_places_drift.lua [--keep DIR]
-- Exit 0: the differences are exactly the listed ones. 1: a difference not listed, or a listed one gone (the list is
-- stale: take it out). 2: the tools did not run or an output could not be read (never a pass).
-- Needs the local inputs under output/street-social-city-production/ (not versioned).
local json = require('json')
local lfs = require('lfs')
local keep
for i = 1, #arg do if arg[i] == '--keep' then keep = arg[i + 1] end end
local LUA = 'Tools\\lua\\lua.exe'
local ANCH = 'Content/IndependentResources/StreetSocialData/city_anchors.json'
local PLACES = 'Content/IndependentResources/StreetSocialData/city_places.json'
local MD = 'Docs/STREET_CITY_UPSTAIRS_NO_STAIRS.md'
local function fail2(msg) print('DRIFT CHECK BROKEN: ' .. msg); os.exit(2) end
if not lfs.attributes('output/street-social-city-production/places-v1', 'mode') then fail2('no output/street-social-city-production/places-v1 here (local inputs)') end

local dir = keep or ((os.getenv('TEMP') or '.'):gsub('\\', '/') .. ('/ok_places_drift_%d'):format(os.time()))
lfs.mkdir(dir)
for n in lfs.dir(dir) do if n ~= '.' and n ~= '..' then fail2('sandbox folder not empty: ' .. dir) end end
local function run(tool, extra)
  local cmd = ('%s -e "OK_PLACES_SANDBOX=[[%s]]; dofile([[Tools/tests/street_city_places_sandbox.lua]])" %s%s > "%s/%s.log" 2>&1')
    :format(LUA, dir, tool, extra or '', dir, tool:match('([^\\/]+)%.lua$'))
  local ok, how, code = os.execute(cmd)
  if not ok then fail2(('%s ended %s %s; log in %s'):format(tool, tostring(how), tostring(code), dir)) end
end
run('Tools\\build_street_city_places.lua')
run('Tools\\export_street_city_game_places.lua')
local function sandboxed(p) return dir .. '/' .. p:lower():gsub('[/:]', '_') end
local function slurp(p) local f = io.open(p, 'rb'); if not f then fail2('cannot read ' .. p) end local s = f:read('a'); f:close(); return s end
local function git(p) local h = assert(io.popen('git show HEAD:' .. p .. ' 2>nul', 'r')); local s = h:read('a'); h:close(); if #s == 0 then fail2('git show HEAD:' .. p .. ' gave nothing') end return s end
local function decode(s, what) local ok, v = pcall(json.decode, s); if not ok or type(v) ~= 'table' then fail2('cannot parse ' .. what) end return v end

local function ser(v) if type(v) ~= 'table' then return tostring(tonumber(v) or v) end
  local k = {} for kk in pairs(v) do k[#k + 1] = tostring(kk) end table.sort(k)
  local o = {} for _, kk in ipairs(k) do local val = v[kk]; if val == nil then val = v[tonumber(kk)] end o[#o + 1] = kk .. '=' .. ser(val) end
  return '{' .. table.concat(o, ',') .. '}' end
local KNOWN = dofile('Tools/tests/street_city_places_drift_known.lua')
local bad = 0
local function report(what, got, want)
  local extra, gone = {}, {}
  for k in pairs(got) do if not want[k] then extra[#extra + 1] = k end end
  for k in pairs(want) do if not got[k] then gone[#gone + 1] = k end end
  table.sort(extra); table.sort(gone)
  local n = 0 for _ in pairs(got) do n = n + 1 end
  print(('%s: %d differ, %d of them listed; not listed %d, listed but gone %d'):format(what, n, n - #extra, #extra, #gone))
  for _, k in ipairs(extra) do print('  NOT LISTED ' .. k) end
  for _, k in ipairs(gone) do print('  LISTED, NOT THERE ' .. k) end
  bad = bad + #extra + #gone
end

-- city_anchors.json: rows by id
local H = decode(git(ANCH), 'committed ' .. ANCH).anchors
local R = decode(slurp(sandboxed(ANCH)), 'regenerated ' .. ANCH).anchors
if not H or not R or #H == 0 or #R == 0 then fail2('city_anchors.json has no anchors') end
local ih, ir = {}, {}
for _, r in ipairs(H) do ih[r.id] = r end
for _, r in ipairs(R) do ir[r.id] = r end
local diff = {}
for id, r in pairs(ih) do if not ir[id] or ser(r) ~= ser(ir[id]) then diff[id] = true end end
for id in pairs(ir) do if not ih[id] then diff[id] = true end end
local want = {} for _, group in ipairs(KNOWN.anchors) do for _, id in ipairs(group.ids) do want[id] = group.commit end end
print(('city_anchors.json rows: committed %d, regenerated %d'):format(#H, #R))
report('city_anchors.json ids', diff, want)
-- a rename-only group: the same rows (all but id and name) on both sides, only numbered differently
for _, group in ipairs(KNOWN.anchors) do if group.rename_only then
  local bag, n = {}, 0
  local function key(r) local c = {} for k, v in pairs(r) do if k ~= 'id' and k ~= 'name' then c[k] = v end end return ser(c) end
  for _, id in ipairs(group.ids) do
    if ih[id] then local k = key(ih[id]); bag[k] = (bag[k] or 0) + 1 end
    if ir[id] then local k = key(ir[id]); bag[k] = (bag[k] or 0) - 1 end end
  for _, v in pairs(bag) do if v ~= 0 then n = n + math.abs(v) end end
  print(('  %s rename only: %d rows not matched by content'):format(group.commit, n))
  bad = bad + n
end end
-- city_places.json: each place's anchors, compared as a list (order counts: the schedule walks them in order)
local PH = decode(git(PLACES), 'committed ' .. PLACES).places
local PR = decode(slurp(sandboxed(PLACES)), 'regenerated ' .. PLACES).places
if not PH or not PR then fail2('city_places.json has no places') end
local ph, pr = {}, {}
for _, p in ipairs(PH) do ph[p.id] = p end
for _, p in ipairs(PR) do pr[p.id] = p end
local pdiff = {}
for id, p in pairs(ph) do if not pr[id] or ser(p) ~= ser(pr[id]) then pdiff[id] = true end end
for id in pairs(pr) do if not ph[id] then pdiff[id] = true end end
-- a place whose anchors are the same set in another order is reported as that, and listed apart (order_only)
local function sorted(p) local c = {} for k, v in pairs(p) do c[k] = v end
  if c.anchors then local l = {} for _, a in ipairs(c.anchors) do l[#l + 1] = ser(a) end table.sort(l); c.anchors = l end
  return ser(c) end
local porder = {}
for id in pairs(pdiff) do if ph[id] and pr[id] and sorted(ph[id]) == sorted(pr[id]) then porder[id] = true; pdiff[id] = nil end end
local pwant, owant = {}, {}
for _, group in ipairs(KNOWN.places) do for _, id in ipairs(group.ids) do if group.order_only then owant[id] = group.commit else pwant[id] = group.commit end end end
print(('city_places.json places: committed %d, regenerated %d'):format(#PH, #PR))
report('city_places.json places (anchors differ)', pdiff, pwant)
report('city_places.json places (same anchors, other order)', porder, owant)

-- the work list the exporter writes
local mh, mr = git(MD):gsub('\r\n', '\n'), slurp(sandboxed(MD)):gsub('\r\n', '\n')
local mdiff = {} if mh ~= mr then mdiff[MD] = true end
report('upstairs list', mdiff, KNOWN.docs or {})

if not keep then
  for n in lfs.dir(dir) do if n ~= '.' and n ~= '..' then os.remove(dir .. '/' .. n) end end
  lfs.rmdir(dir)
else print('sandbox kept: ' .. dir) end
if bad > 0 then print(('FAIL: %d differences off the list (Tools/tests/street_city_places_drift_known.lua)'):format(bad)); os.exit(1) end
print('OK: the regenerated tables differ from the committed ones only by the listed differences')
