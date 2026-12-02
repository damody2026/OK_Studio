-- Which bundles of the shared mods a base library has not converted: those the library must answer (the cards do not
-- carry them, Tools/base_library_shared_mods.txt) and this tree's library does not hold. A strict open of a card that
-- wears one fails with `absent-model <id>` (2026-12-01: F's base_v1 lacked the KK_UncensorSelector SoS bundle of its
-- game, C032 could not be made). Each tree's library is its own: run it in each tree against that tree's game.
--
--   Tools\lua\lua.exe Tools\oklib_missing_shared.lua <game root> [base library] [--out <list>]
--
-- Prints one source label per line (the `convert <lib> 8 @<list>` form). Adding them is an addition, not a refresh:
-- convert WITHOUT OKLIB_REFRESH, and prove it with two `dump_library` dumps (Docs/OK_BASE_LIBRARY_PLAN.md).
-- Only zipmods named by the shared list are looked at (not the original game's abdata, not other mods' abdata/list/).
local ok = require "ok"
local kit = require "ok.kit"
local path = ok.path

local root = path.parent(path.parent(path.abs(arg[0])))
local game, lib, out
local rest = {}
local i = 1
while i <= #arg do
  if arg[i] == "--out" then out = arg[i + 1]; i = i + 2 else rest[#rest + 1] = arg[i]; i = i + 1 end
end
game = assert(rest[1], "game root required")
lib = rest[2] or path.join(root, "Content/IndependentResources/base_v1")

-- The shared-ignore rule's answer lines (oklib.rs "shared-ignore"): the whole-tree "mods/" line does not count.
local lines = {}
for l in io.lines(path.join(root, "Tools/base_library_shared_mods.txt")) do
  l = l:gsub("^%s+", ""):gsub("%s+$", ""):gsub("\\", "/"):lower()
  if l ~= "" and l:sub(1, 1) ~= "#" and l ~= "mods/" then lines[#lines + 1] = l end
end
local function shared_zip(zip)
  for _, s in ipairs(lines) do
    if s:sub(-1) == "/" then if zip:sub(1, #s) == s then return true end
    elseif s:find("|", 1, true) then if s:sub(1, #zip + 1) == zip .. "|" then return true end
    elseif zip == s then return true end
  end
  return false
end
local function shared_label(label, zip)
  for _, s in ipairs(lines) do
    if s:find("|", 1, true) and not (s:sub(-1) == "/") then
      if label == s then return true end
      if s:sub(1, #zip + 1) == zip .. "|" then return false end
    end
  end
  return true
end

local converted = {}
for l in io.lines(path.join(lib, "converted.tsv")) do
  local label = l:match("^([^\t]+)")
  if label then converted[label:lower()] = true end
end

local missing, zips = {}, 0
for _, full in ipairs(path.glob(path.join(game, "mods"), "**/*.zipmod")) do
  local zip = ("mods/" .. path.rel(full, path.join(game, "mods"))):gsub("\\", "/"):lower()
  if shared_zip(zip) then
    zips = zips + 1
    local r = kit.zip_read(full)
    for _, name in ipairs(r.names or {}) do
      local n = name:lower()
      if n:match("%.unity3d$") then
        local label = zip .. "|" .. n
        if shared_label(label, zip) and not converted[label] then missing[#missing + 1] = label end
      end
    end
  end
end
table.sort(missing)
io.stderr:write(("shared zipmods %d, bundles the library lacks %d\n"):format(zips, #missing))
local text = table.concat(missing, "\n") .. (#missing > 0 and "\n" or "")
if out then local f = assert(io.open(out, "wb")); f:write(text); f:close() else io.write(text) end
