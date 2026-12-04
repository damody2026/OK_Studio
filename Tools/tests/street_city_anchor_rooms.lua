-- 攻略 R2 #48: the game's anchors (city_places.json) carry the room each stands in, the same room the rules' row at the
-- same place and position (city_anchors.json) has. Fails on any anchor whose room differs from its row's (one with a room
-- and the other without counts too), and on the girls' dorm having no anchor with a room at all.
--   Tools\lua\lua.exe Tools\tests\street_city_anchor_rooms.lua [--places <city_places.json>] [--anchors <city_anchors.json>]
-- Exit 0: they agree; 1: they do not; 2: a file could not be read.
package.path = 'Tools/lua/?.lua;Tools/lua/?/init.lua;' .. package.path
local okj = require('ok.json')
local DIR = 'Content/IndependentResources/StreetSocialData/'
local places_path, anchors_path = DIR .. 'city_places.json', DIR .. 'city_anchors.json'
for i = 1, #arg do
  if arg[i] == '--places' then places_path = arg[i + 1] elseif arg[i] == '--anchors' then anchors_path = arg[i + 1] end
end
local function slurp(p) local f = io.open(p, 'rb'); if not f then io.stderr:write('cannot read ' .. p .. '\n'); os.exit(2) end local s = f:read('a'); f:close(); return s end
local ok1, P = pcall(okj.decode, slurp(places_path)); local ok2, A = pcall(okj.decode, slurp(anchors_path))
if not ok1 or not ok2 or type(P) ~= 'table' or type(A) ~= 'table' or not A.anchors then io.stderr:write('cannot parse the place tables\n'); os.exit(2) end
-- Matched by place and position, not by name: the two tables number their seats apart, so the same name is often
-- another seat (315 of 6855 when this was written; #46/#49).
local function key(place, p) return ('%s|%.0f|%.0f|%.0f'):format(place, p[1], p[2], p[3]) end
local rows = {}
for _, r in ipairs(A.anchors) do if r.pos then rows[key(r.place, r.pos)] = r end end
local places = P.places or P
local checked, with_room, bad, unmatched, dorm_rows, dorm_room = 0, 0, {}, 0, 0, 0
for _, p in ipairs(places) do
  for _, an in ipairs(p.anchors or {}) do
    local r = an.pos and rows[key(p.id, an.pos)]
    if not r then unmatched = unmatched + 1
    else
      checked = checked + 1
      if an.room then with_room = with_room + 1 end
      if p.id == 'girls_dorm' then dorm_rows = dorm_rows + 1; if an.room then dorm_room = dorm_room + 1 end end
      if (an.room or '') ~= (r.room or '') then bad[#bad + 1] = ('%s.%s: game %s, rules %s'):format(p.id, an.name, an.room or '-', r.room or '-') end
    end
  end
end
print(('anchors checked %d (a rules row at the same place and position), %d of them with a room; %d game anchors have no such row (not compared)'):format(checked, with_room, unmatched))
print(('girls_dorm: %d anchors, %d with a room'):format(dorm_rows, dorm_room))
for i = 1, math.min(#bad, 10) do print('  differs: ' .. bad[i]) end
if #bad > 0 then print(('FAIL: %d of %d anchors have another room than their rules row'):format(#bad, checked)); os.exit(1) end
if dorm_room == 0 then print('FAIL: no girls_dorm anchor has a room'); os.exit(1) end
print('OK'); os.exit(0)
