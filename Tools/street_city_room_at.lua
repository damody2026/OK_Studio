-- The room an anchor stands in (攻略 R2 #48), one rule for both place tables: city_anchors.json (the rules' rows,
-- Tools/build_street_city_places.lua) and city_places.json (the game's anchors, Tools/export_street_city_game_places.lua),
-- each anchor taken at its final position. Boxes: { id, min, max } in UE cm (places.json room_boxes).
--   local room_at = dofile('Tools/street_city_room_at.lua')(boxes); room_at(pos) -> id or nil
-- Height: within 30 cm of the box's z range. The boxes do not agree on where the floor is (the imore motel's anchors
-- stand at its boxes' max, motel_101's 10 cm over it), so the 30 cm stays on both ends, and a box whose range holds the
-- anchor's z itself comes before one that holds it only with the 30 cm: the 3F motel baths (z 2166, motel_313 from
-- 2166) were otherwise in the 2F hotel room h1-0207 (to 2150), which is the smaller box.
-- 1. The boxes that hold it: those holding its z itself first, then the smallest by floor area, and of equal ones the
--    nearest centre. The motel suites' boxes are 3600 cm square at 1520 cm spacing, so a bath lies in three of them;
--    the first one that held it was the old rule and named the neighbour (motel_313's bath in motel_312, #33).
-- 2. None: within 100 cm of a box, the nearest. Props on a wall stand outside their room's box (the box is the floor
--    inside the walls): dorm vanities and kitchen stoves 68 cm out, sushi conveyors 80 cm; rule 1 alone took the room
--    from 149 rows that had one.
local MARGIN = 100
return function(boxes)
  local function area(a) return (a.max[1] - a.min[1]) * (a.max[2] - a.min[2]) end
  local function zin(a, p) return p[3] >= a.min[3] - 30 and p[3] <= a.max[3] + 30 end
  local function centre(a, p)
    local dx, dy = (a.min[1] + a.max[1]) / 2 - p[1], (a.min[2] + a.max[2]) / 2 - p[2]; return dx * dx + dy * dy end
  return function(p)
    local best, bestIn, bestArea, bestC
    for _, a in ipairs(boxes) do
      if zin(a, p) and p[1] >= a.min[1] and p[1] <= a.max[1] and p[2] >= a.min[2] and p[2] <= a.max[2] then
        local zi = p[3] >= a.min[3] and p[3] <= a.max[3]
        local s, c = area(a), centre(a, p)
        local better = not best or (zi and not bestIn)
          or (zi == bestIn and (s < bestArea * 0.99 or (s <= bestArea * 1.01 and c < bestC)))
        if better then best, bestIn, bestArea, bestC = a, zi, s, c end
      end
    end
    if best then return best.id end
    local near, nearD
    for _, a in ipairs(boxes) do
      if zin(a, p) then
        local dx = math.max(a.min[1] - p[1], 0, p[1] - a.max[1]); local dy = math.max(a.min[2] - p[2], 0, p[2] - a.max[2])
        local d = math.sqrt(dx * dx + dy * dy)
        if d <= MARGIN and (not near or d < nearD or (d == nearD and area(a) < area(near))) then near, nearD = a, d end
      end
    end
    return near and near.id or nil
  end
end
