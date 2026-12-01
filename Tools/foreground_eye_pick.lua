-- Reads a Tools/foreground_eye_sweep.lua result file and says which ok.ForegroundNear is safe.
--
--   Tools\lua\lua.exe Tools\foreground_eye_pick.lua Saved/fg_sweep.txt [--keep 0.8] [--drop 0.5]
--
-- Per card, against that card's own 12 cm reading (the old default):
--   kept    = front_tile(near) / front_tile(12)   the intended effect that survives; >= --keep (default .8) is "kept"
--   cut     = 1 - side_tile(near) / side_tile(12) the painting on her nose / cheek that went away; >= --drop
--             (default .5) is "cut"
-- A card with almost nothing at 12 cm (front_tile < 5) has no effect to lose and is counted as kept, not as a
-- collapse; it is listed under `nofeature` so nobody reads it as evidence either way.
-- Prints, per candidate Near: how many cards keep the effect, how many lose the bleed, and names the cards that
-- collapse (those are the ones to look at by eye before taking the value).

local path = arg[1] or error("usage: foreground_eye_pick.lua <sweep file> [--keep N] [--drop N]")
local keep_at, drop_at = 0.8, 0.5
for i = 2, #arg, 2 do
  if arg[i] == "--keep" then keep_at = tonumber(arg[i + 1]) end
  if arg[i] == "--drop" then drop_at = tonumber(arg[i + 1]) end
end

local card = {} -- card -> near -> {front=, side=}
local order, nears, seen_near = {}, {}, {}
for line in io.lines(path) do
  local c, n, ft, _, st = line:match("^(%S+) FG near=(%S+) front_tile=([%d.]+) front_mean=([%d.]+) side_tile=([%d.]+)")
  if c then
    if not card[c] then card[c] = {}; order[#order + 1] = c end
    card[c][n] = { front = tonumber(ft), side = tonumber(st) }
    if not seen_near[n] then seen_near[n] = true; nears[#nears + 1] = n end
  end
end

local base = "12"
print(("cards with a reading: %d   candidate Near: %s   keep>=%.2f  cut>=%.2f"):format(#order, table.concat(nears, ","), keep_at, drop_at))

-- A smaller Near can only ever let LESS through, so a reading that goes up as Near goes down is noise, not data.
-- With the clock running that was 32 of 101 cards (2026-12-01); the sweep now freezes her with `slomo 0`.
do
  local bad_f, bad_s, n = 0, 0, 0
  for _, c in ipairs(order) do
    local v, prev, up_f, up_s = card[c], nil, false, false
    for _, nn in ipairs(nears) do
      if v[nn] then
        if prev then
          if v[nn].front > prev.front * 1.05 then up_f = true end
          if v[nn].side > prev.side * 1.05 then up_s = true end
        end
        prev = v[nn]
      end
    end
    n = n + 1
    if up_f then bad_f = bad_f + 1 end
    if up_s then bad_s = bad_s + 1 end
  end
  print(("noise check: %d/%d cards read more through a smaller Near on the front view, %d/%d on the side"):format(bad_f, n, bad_s, n))
end
for _, n in ipairs(nears) do
  if n ~= base then
    local kept, cut, both, collapsed, nofeature, nobleed = 0, 0, 0, {}, 0, 0
    for _, c in ipairs(order) do
      local b, v = card[c][base], card[c][n]
      if b and v then
        local thin = b.front < 5
        local k = thin or (b.front > 0 and v.front / b.front >= keep_at)
        local d = b.side < 5 or (b.side > 0 and 1 - v.side / b.side >= drop_at)
        if thin then nofeature = nofeature + 1 end
        if b.side < 5 then nobleed = nobleed + 1 end
        if k then kept = kept + 1 else collapsed[#collapsed + 1] = ("%s(%.0f->%.0f)"):format(c, b.front, v.front) end
        if d then cut = cut + 1 end
        if k and d then both = both + 1 end
      end
    end
    print(("near=%-5s kept=%d/%d  cut=%d/%d  both=%d/%d  (nofeature=%d nobleed=%d)"):format(
      n, kept, #order, cut, #order, both, #order, nofeature, nobleed))
    if #collapsed > 0 then
      table.sort(collapsed)
      print("   collapsed: " .. table.concat(collapsed, " "))
    end
  end
end
