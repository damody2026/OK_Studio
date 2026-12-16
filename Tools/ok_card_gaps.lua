-- ok_card_gaps: the CATALOGUE-layer items an OK card's outfits name and nothing provides, parsed from
-- `ok-extract <game> --oklib outfit-gaps <library> <card>`.
--   local gaps = require "ok_card_gaps"
--   local r = gaps.of(stdout, stderr)   -- nil, or { outfits = N, count = n, items = {...}, guids = {...} }
--   local why = gaps.worse(new, had)    -- nil, or a sentence naming what the new card lost
--
-- Why this exists beside `ok_card_absent` (2026-12-16). `okAb` is only ONE of the layers a part can go missing in:
-- it records the parts whose zipmod the converting machine could not open at all. An item whose zipmod is absent in
-- a different way -- the catalogue row for it is simply not there -- never reaches `okAb`, so a card that lost five
-- outfits' worth of clothes can carry NO `okAb` chunk whatsoever. That is what happened to `luo_tianyi_2024.png`:
-- remade on a machine without `jq_lty_ai`, it strict-opened, `absent.worse` said "not worse" (it had nothing to
-- compare: neither card has an `okAb` chunk) and `verify` said `0 failed`, while outfits 0-4 had quietly lost
-- bottom, shorts, gloves, pantyhose, shoes_inner and two accessories. Two gates, both green, both asking `okAb`.
--
-- So: a gate about "did this card lose parts" must name the layer its evidence comes from, and `okAb` alone is not
-- that layer. Every message here says "catalogue layer (outfit-gaps)" out loud for that reason.
local M = {}

-- `OKGAPS minor|severe <card> <outfit> <count> <tokens>` from stdout, and from stderr the guid of each item:
-- `ok-extract: card <path> outfit N item missing pass=catalogue part=bottom cat=106 id=3106 guid=jq_lty_ai`.
-- Returns nil when the card printed no `OKGAPS outfits` line at all -- that is an ABSENT MEASUREMENT, not a clean
-- card, and the caller must not read it as one (an ok-extract too old to print it, or a phase that ended early).
function M.of(stdout, stderr)
  stdout, stderr = stdout or "", stderr or ""
  local outfits = tonumber(stdout:match("OKGAPS outfits\t[^\t\r\n]*\t(%d+)"))
  if not outfits then return nil end
  local r = { outfits = outfits, count = 0, items = {}, keys = {}, guids = {}, severe = 0 }
  for kind, rest in stdout:gmatch("OKGAPS (%a+)\t([^\r\n]*)") do
    if kind == "minor" or kind == "severe" then
      -- <card>\t<outfit>\t<count>\t<tokens>
      local outfit, tokens = rest:match("^[^\t]*\t(%d+)\t%d+\t(.*)$")
      if outfit then
        if kind == "severe" then r.severe = r.severe + 1 end
        for token in tokens:gmatch("%S+") do
          local key = ("outfit %s %s"):format(outfit, token)
          if not r.items[key] then r.items[key] = true; r.keys[#r.keys + 1] = key; r.count = r.count + 1 end
        end
      end
    end
  end
  for outfit, part, id, guid in stderr:gmatch("outfit (%d+) item missing pass=catalogue part=(%S+) cat=%S+ id=(%S+) guid=(%S+)") do
    r.guids[("outfit %s %s:%s"):format(outfit, part, id)] = guid
  end
  table.sort(r.keys)
  return r
end

-- "7 outfit(s) scanned, 13 item(s) missing: outfit 0 bottom:3106 (jq_lty_ai); ..."
function M.describe(r)
  local list = {}
  for _, k in ipairs(r.keys) do
    local g = r.guids[k]
    list[#list + 1] = k .. (g and (" (" .. g .. ")") or "")
  end
  return ("%d outfit(s) scanned, %d item(s) missing at the catalogue layer%s"):format(
    r.outfits, r.count, #list > 0 and (": " .. table.concat(list, "; ")) or "")
end

-- Whether `new` (of a card just produced) is MORE missing than `had` (the card it would replace): nil when it is
-- not, else a sentence. Set inclusion per item, like `absent.worse`: a card that lost A and gained B has the same
-- count and is NOT as good. Both arguments come from `M.of`; nil means the measurement is missing, and a missing
-- measurement is never a pass -- say which side is unmeasured and let the caller refuse.
function M.worse(new, had)
  if not new then return "the card made here reported no `OKGAPS outfits` line, so its catalogue-layer gaps were"
    .. " never measured -- that is an absent measurement, not a clean card" end
  if not had then return nil end           -- nothing to compare against; the caller's own check says so
  local lost = {}
  for _, k in ipairs(new.keys) do
    if not had.items[k] then
      local g = new.guids[k]
      lost[#lost + 1] = k .. (g and (" (" .. g .. ")") or "")
    end
  end
  -- Fewer outfits scanned is its own loss: an outfit that was not looked at cannot be called clean, and comparing
  -- 7 outfits against 3 compares two different measurements (2026-12-16).
  if new.outfits < had.outfits then
    return ("the card made here was scanned over %d outfit(s), the one it would replace over %d: the missing %d"
      .. " outfit(s) were not measured, so they cannot be called clean (catalogue layer, outfit-gaps)")
      :format(new.outfits, had.outfits, had.outfits - new.outfits)
  end
  if #lost == 0 then return nil end
  return ("the card made here is missing items the one it would replace had, at the catalogue layer (outfit-gaps,"
    .. " not `okAb` -- neither card need carry an okAb chunk for this): %s (before: %s)")
    :format(table.concat(lost, "; "), M.describe(had))
end

return M
