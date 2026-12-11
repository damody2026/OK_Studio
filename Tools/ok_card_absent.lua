-- ok_card_absent: the parts an OK card was converted without (its okAb chunk, oklib.rs ABSENT_CHUNK), grouped by the
-- zipmod the converting machine did not find.
--   local absent = require "ok_card_absent"
--   local r = absent.of(path.read_bytes(card))   -- nil, or { parts = N, zipmods = { [name] = count }, names = {...} }
-- Such a card opens (its strict open accepts exactly those gaps), but those parts never show on any machine: the
-- character can be bald or half dressed. On 2026-11-27 fourteen scene cards were bald that way and the zipmods were
-- on this machine all along (D:/KoikatuSunshinezz/mods; the 11-18 conversion and its follow-up search looked in four
-- folders only), so `ok_cards.lua verify` fails these cards and names the zipmods to look for (Docs/ERROR_LOG.md).
local M = {}

-- The okAb chunk's text, or nil. Chunks are walked up to IEND (an original card's data follows IEND).
function M.chunk(data)
  local at = 9
  while at + 11 <= #data do
    local len = string.unpack(">I4", data, at)
    local kind = data:sub(at + 4, at + 7)
    if kind == "okAb" then return data:sub(at + 8, at + 7 + len) end
    if kind == "IEND" then return nil end
    at = at + 12 + len
  end
end

-- One gap a line, "GAMEFS zip-entry <zipmod path>|<entry>"; a line naming no zipmod counts under "?".
function M.of(data)
  local text = M.chunk(data)
  if not text then return nil end
  local r = { parts = 0, zipmods = {}, names = {} }
  for line in text:gmatch("[^\r\n]+") do
    r.parts = r.parts + 1
    local zip = line:match("zip%-entry (.-)|")
    local name = zip and zip:match("([^/\\]+)$") or "?"
    if not r.zipmods[name] then r.names[#r.names + 1] = name; r.zipmods[name] = 0 end
    r.zipmods[name] = r.zipmods[name] + 1
  end
  if r.parts == 0 then return nil end
  table.sort(r.names)
  return r
end

-- "N part(s) from M zipmod(s): a.zipmod (2); b.zipmod (1)"
function M.describe(r)
  local list = {}
  for _, n in ipairs(r.names) do list[#list + 1] = ("%s (%d)"):format(n, r.zipmods[n]) end
  return ("%d part(s) from %d zipmod(s): %s"):format(r.parts, #r.names, table.concat(list, "; "))
end

-- Whether `made` (a card just produced) is MORE absent than `had` (the card it would replace): nil when it is not,
-- else a sentence naming what it would bake in. Why this exists (2026-12-11): a card made again on a machine that
-- lacks a zipmod the card used keeps the same okId and still strict-opens -- its gaps are simply recorded as okAb --
-- so replacing the old card with it bakes the loss into the heroine, silently. `verify` catches such a card later
-- (ABSENT, since 2026-11-27), but by then the old card is gone.
--
-- The measure is SET INCLUSION, not a count (2026-12-11, tightened the same day it was written): a card that lost
-- A and gained B has the same number of gaps and is NOT as good -- it is missing something else now. So every zipmod
-- the new card is missing must already be missing from the old one, and not for more parts.
--
-- Passing means "no worse", NOT "this card is fine": a card that was missing three parts and still is passes here,
-- and `verify` will still fail it as ABSENT. This answers "may this replace that", nothing else.
--
-- Paths that should ask this before replacing a card (point them out here, do not try to remember them):
--   * `ok_cards.lua remake` -- replaces a card in place once the new one strict-opens (the gap this was written for);
--   * re-converting scene cards (Docs/ERROR_LOG.md 2026-11-27 did it by hand: same okId, no okAb, or keep the old);
--   * `ok_cards.lua reseal`, and anything else that writes over a card the user already has;
--   * `--oklib card`/`cards` when its output is meant to REPLACE a card rather than sit beside it.
-- `verify` is not one of them: it judges a single card (ABSENT), with no "before" to compare against.
function M.worse(made, had)
  local new, old = M.of(made), M.of(had)
  if not new then return nil end
  local was = old and old.zipmods or {}
  local added = {}
  for _, name in ipairs(new.names) do
    local before = was[name] or 0
    if new.zipmods[name] > before then
      added[#added + 1] = ("%s (%d -> %d)"):format(name, before, new.zipmods[name])
    end
  end
  if #added == 0 then return nil end
  return ("the card made here is missing what the one it would replace was not: %s (before: %s)")
    :format(table.concat(added, "; "), old and M.describe(old) or "nothing missing")
end

return M
