-- 攻略 R2 #33: which room places own the anchors inside their own box (shared by Tools/build_street_city_places.lua and
-- Tools/street_city_new_anchors.lua). Before, only the game places' boxes counted, so the chairs and toilet of a nap
-- room on the cafeteria's 5F were the cafeteria's seats and toilet, and a heroine "eating at the cafeteria" sat there.
-- The rule (not a list of names): a room place takes the anchors in its box only if someone sleeps there (its uses has
-- 'sleep') and its box is the room's own, not the fallback "furniture bounds + 1.5 m" box (room.note). Rooms inside the
-- two dorms do not take theirs yet (#37: the schedule reads only a place's own anchors, so the dorm would lose half its
-- seats to rooms she never looks in). A point inside two or more such rooms (neighbouring hotel suites share a wall)
-- goes to none of them: the caller leaves it to its old owner and counts it.
--   local R = dofile('Tools/street_city_room_owners.lua')(places, game_places)
--   R.boxes: { g = room place, lo, hi, v = area + 1e-3 (a game place wins a tie), room = true }
--   R.owner(p, boxes): the owner of p among boxes (sorted smallest first), nil if none holds it; R.blank counts the points
--   left out of the rooms because two or more hold them, R.took the points a room took
return function(places, game_places)
  local gid, dorms = {}, {}
  for _, g in ipairs(game_places) do gid[g.id] = true
    if g.id == 'girls_dorm' or g.id == 'boys_dorm' then for _, q in ipairs(g.rooms or {}) do if q.min then dorms[#dorms + 1] = q end end end end
  local function sleeps(p) for _, u in ipairs(p.uses or {}) do if u == 'sleep' then return true end end end
  local function in_dorm(r)
    local c = r.center or (r.min and { (r.min[1] + r.max[1]) / 2, (r.min[2] + r.max[2]) / 2, (r.min[3] + r.max[3]) / 2 })
    if not c then return false end
    for _, q in ipairs(dorms) do if c[1] >= q.min[1] and c[1] <= q.max[1] and c[2] >= q.min[2] and c[2] <= q.max[2] then return true end end
  end
  local R = { boxes = {}, blank = 0, took = 0 }
  for _, p in ipairs(places) do local r = p.room
    if not gid[p.id] and type(r) == 'table' and r.note == nil and sleeps(p) and not in_dorm(r) then
      local lo, hi = r.min, r.max
      if not lo and r.center then local c, s = r.center, r.size; lo, hi = { c[1] - s[1] / 2, c[2] - s[2] / 2, c[3] - s[3] / 2 }, { c[1] + s[1] / 2, c[2] + s[2] / 2, c[3] + s[3] / 2 } end
      if lo then R.boxes[#R.boxes + 1] = { g = p, lo = lo, hi = hi, v = (hi[1] - lo[1]) * (hi[2] - lo[2]) + 1e-3, room = true } end
    end
  end
  local function inside(p, b) return p[1] >= b.lo[1] and p[1] <= b.hi[1] and p[2] >= b.lo[2] and p[2] <= b.hi[2] and p[3] >= b.lo[3] - 30 and p[3] <= b.hi[3] + 30 end
  -- the owner among boxes (sorted smallest first), with the overlap rule; nil when no box holds p
  function R.owner(p, boxes)
    local n = 0; for _, b in ipairs(boxes) do if b.room and inside(p, b) then n = n + 1 end end
    if n >= 2 then R.blank = R.blank + 1 end
    for _, b in ipairs(boxes) do if (not b.room or n < 2) and inside(p, b) then if b.room then R.took = R.took + 1 end return b.g end end
  end
  return R
end
