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
-- (ABSENT, since 2026-11-27), but by then the old card is gone. Equal counts are allowed: a card that was already
-- absent for the same zipmods is no worse off.
function M.worse(made, had)
  local new, old = M.of(made), M.of(had)
  local was = old and old.parts or 0
  if not new or new.parts <= was then return nil end
  return ("the card made here is missing more than the one it would replace (%d part(s) before, now %s)")
    :format(was, M.describe(new))
end

return M
