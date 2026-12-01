-- Reads a Tools/foreground_eye_sweep.lua result file and says which ok.ForegroundNear is safe.
--
--   Tools\lua\lua.exe Tools\foreground_eye_pick.lua Saved/fg_sweep3.txt [--keep 0.8] [--drop 0.5] [--floor 20]
--
-- The sweep splits the pixels this feature paints into `in` (inside the eye / eyebrow circles: it working) and `out`
-- (outside them: the bleed on her nose, cheek or a thigh in front of her face). Earlier rounds compared TOTALS, which
-- cannot answer the question -- seeing her eye through her own hair is what the feature is for, so a smaller total
-- scored correct behaviour as a fault (see Docs/FOREGROUND_EYES_NEAR.md). Per card, against its own 12 cm reading:
--   kept = front_in(near) / front_in(12)                         the intended effect that survives; >= --keep is kept
--   cut  = 1 - bleed(near) / bleed(12),  bleed = front_out + side_out    the bleed that went away; >= --drop is cut
-- A card painting almost nothing inside at 12 cm (< --floor pixels) has no effect to lose and counts as kept; one with
-- almost no bleed counts as cut. Both are listed so neither reads as evidence.
-- Also checked: a smaller Near can only ever let LESS through, so any reading that RISES as Near falls is noise and
-- the run is not to be trusted (the first two rounds failed exactly here: 32 and 34 of 101 cards).

local path = arg[1] or error("usage: foreground_eye_pick.lua <sweep file> [--keep N] [--drop N] [--floor N]")
local keep_at, drop_at, floor_px = 0.8, 0.5, 20
for i = 2, #arg, 2 do
  if arg[i] == "--keep" then keep_at = tonumber(arg[i + 1]) end
  if arg[i] == "--drop" then drop_at = tonumber(arg[i + 1]) end
  if arg[i] == "--floor" then floor_px = tonumber(arg[i + 1]) end
end

local card = {} -- card -> near -> {fin=, fout=, sin=, sout=}
local order, nears, seen_near = {}, {}, {}
for line in io.lines(path) do
  local c, n, fi, fo, si, so = line:match("^(%S+) FG near=(%S+) front_in=(%d+) front_out=(%d+) side_in=(%d+) side_out=(%d+)")
  if c then
    if not card[c] then card[c] = {}; order[#order + 1] = c end
    card[c][n] = { fin = tonumber(fi), fout = tonumber(fo), sin = tonumber(si), sout = tonumber(so) }
    if not seen_near[n] then seen_near[n] = true; nears[#nears + 1] = n end
  end
end
local base = nears[1] or "12"
local function bleed(v) return v.fout + v.sout end

print(("cards with a reading: %d   candidate Near: %s   base=%s  keep>=%.2f  cut>=%.2f  floor=%d px")
  :format(#order, table.concat(nears, ","), base, keep_at, drop_at, floor_px))

do
  local bad, names = 0, {}
  for _, c in ipairs(order) do
    local prev, up = nil, false
    for _, n in ipairs(nears) do
      local v = card[c][n]
      if v then
        if prev and (v.fin > prev.fin * 1.05 + 2 or bleed(v) > bleed(prev) * 1.05 + 2) then up = true end
        prev = v
      end
    end
    if up then bad = bad + 1; names[#names + 1] = c end
  end
  print(("noise check: %d/%d cards read MORE through a smaller Near (must be 0 for the numbers to mean anything)")
    :format(bad, #order))
  if bad > 0 then table.sort(names); print("   " .. table.concat(names, " ")) end
end

for _, n in ipairs(nears) do
  if n ~= base then
    local kept, cut, both, collapsed, left, nofeature, nobleed = 0, 0, 0, {}, {}, 0, 0
    for _, c in ipairs(order) do
      local b, v = card[c][base], card[c][n]
      if b and v then
        local thin, clean = b.fin < floor_px, bleed(b) < floor_px
        local k = thin or v.fin >= b.fin * keep_at
        local d = clean or 1 - bleed(v) / bleed(b) >= drop_at
        if thin then nofeature = nofeature + 1 end
        if clean then nobleed = nobleed + 1 end
        if k then kept = kept + 1 else collapsed[#collapsed + 1] = ("%s(%d->%d)"):format(c, b.fin, v.fin) end
        if d then cut = cut + 1 else left[#left + 1] = ("%s(%d->%d)"):format(c, bleed(b), bleed(v)) end
        if k and d then both = both + 1 end
      end
    end
    print(("near=%-5s kept=%d/%d  bleed_cut=%d/%d  both=%d/%d  (nofeature=%d nobleed=%d)")
      :format(n, kept, #order, cut, #order, both, #order, nofeature, nobleed))
    if #collapsed > 0 then table.sort(collapsed); print("   effect collapsed: " .. table.concat(collapsed, " ")) end
    if #left > 0 then table.sort(left); print("   bleed still there: " .. table.concat(left, " ")) end
  end
end
