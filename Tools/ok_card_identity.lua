-- ok_card_identity: a card's identity chunk (okId, oklib.rs IDENTITY_CHUNK).
--   local identity = require "ok_card_identity"
--   identity.of(path.read_bytes(card))  --> "6efd50c6..." or nil
-- The heroine's id is this chunk when she has one (else the sha256 of her bytes without okVo/okMx/okMr, which
-- OKCardIdentity.h and prepare_street_social_selection.lua compute the same way). A card made again must keep it:
-- her name, her saves and her voice all hang off it. Chunks are walked rather than searched, because the four
-- bytes "okId" also turn up inside a card pack.
local M = {}

function M.of(data)
  local at = 9
  while at + 11 <= #data do
    local len = string.unpack(">I4", data, at)
    local kind = data:sub(at + 4, at + 7)
    if kind == "okId" then return data:sub(at + 8, at + 7 + len) end
    if kind == "IEND" then return nil end
    at = at + 12 + len
  end
  return nil
end

return M
