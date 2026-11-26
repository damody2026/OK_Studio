-- Keep one archive per GUID in the game's mods tree (Docs/MOD_CATALOG_SUPPORT_20261126.md).
--
-- Why this exists: KKManager updates a mods tree by deleting what its source does not have, so the whole-pack
-- download here went into a staging install and was merged in add-only (Tools/mod_stage_merge.lua). That is safe
-- for the user's own collection, but it means a mod the user already had under another path (a repacked author
-- folder, say) now also sits under `Sideloader Modpack/<author>/` with the SAME GUID. Sideloader resolves a GUID to
-- one archive and warns about the rest, and the base library's mods_index.db has the same ambiguity, so a card can
-- silently get the other copy's bundles. A GUID must resolve to exactly one archive.
--
-- This only ever moves files named in --added (the merge's own report), so it cannot touch anything the user had
-- before. Moved files go to --quarantine with their relative path kept, so a move is reversible by hand.
--
--   Tools\lua\lua.exe Tools\mod_dupe_guard.lua --lib Content/IndependentResources/base_v1 \
--       --game D:/KoikatuSunshinezz --added D:/ModpackStage/KKS/merge_added.tsv \
--       --quarantine D:/ModpackStage/KKS_dupes [--apply]
--
-- Without --apply it only reports. Rebuild the index afterwards:
--   ok-extract <game> --oklib mods-index <lib>
local ok = require "ok"
local path, kit, args = ok.path, ok.kit, ok.args

-- "[Ktan] Ktan_Kozue_2_dress v1.0.zipmod" -> {1, 0}. Nothing clever: enough to say newer / older / same when both
-- names carry a version, and nil when they do not, in which case the pack copy is never called newer.
local function version(name)
  local v = name:match("[vV](%d+%.%d+%.%d+)") or name:match("[vV](%d+%.%d+)") or name:match("[vV](%d+)%.zipmod$")
  if not v then return nil end
  local parts = {}
  for n in v:gmatch("%d+") do parts[#parts + 1] = tonumber(n) end
  return parts
end

local function newer(a, b) -- is a strictly newer than b?
  if not a or not b then return false end
  for i = 1, math.max(#a, #b) do
    local x, y = a[i] or 0, b[i] or 0
    if x ~= y then return x > y end
  end
  return false
end

local function main()
  local p = args.parser("keep one archive per GUID in the game's mods tree")
  p:opt("--lib", { default = ok.root .. "/Content/IndependentResources/base_v1" })
  p:opt("--game", { required = true })
  p:opt("--added", { required = true, help = "merge_added.tsv: the only files this may move" })
  p:opt("--quarantine", { required = true })
  p:flag("--apply")
  local a = p:parse()

  local added = {}
  local first = true
  for line in io.lines(a.added) do
    if first then first = false else
      local rel = (line:match("^([^\t]*)") or ""):gsub("\\", "/")
      if rel ~= "" then added[rel] = true end
    end
  end

  local rows = kit.sql_rows(a.lib .. "/mods_index.db",
    "select g.guid, a.path from guid g join archive a on a.id = g.archive", nil, { readonly = true })
  local by = {}
  for _, r in ipairs(rows) do
    local g = r[1] or ""
    if g ~= "" then by[g] = by[g] or {}; table.insert(by[g], ((r[2] or ""):gsub("\\", "/"))) end
  end

  local move, keep_newer, untouched = {}, {}, 0
  for guid, paths in pairs(by) do
    if #paths > 1 then
      local mine, theirs = {}, {}
      for _, pth in ipairs(paths) do
        if added[pth] then mine[#mine + 1] = pth else theirs[#theirs + 1] = pth end
      end
      if #mine == 0 or #theirs == 0 then
        untouched = untouched + 1 -- not of my making (or every copy is mine): leave it, say so
      else
        for _, pth in ipairs(mine) do
          local best
          for _, t in ipairs(theirs) do
            if not best or newer(version(path.name(t)), version(path.name(best))) then best = t end
          end
          if newer(version(path.name(pth)), version(path.name(best))) then
            keep_newer[#keep_newer + 1] = { guid, pth, best }
          end
          move[#move + 1] = { guid, pth, best }
        end
      end
    end
  end
  table.sort(move, function(x, y) return x[2] < y[2] end)
  table.sort(keep_newer, function(x, y) return x[2] < y[2] end)

  path.mkdir(a.quarantine)
  local lines = { "guid\tmoved\tkept" }
  for _, r in ipairs(move) do lines[#lines + 1] = table.concat(r, "\t") end
  path.write_text(a.quarantine .. "/quarantined.tsv", table.concat(lines, "\n") .. "\n")
  local nlines = { "guid\tpack_copy\tlocal_copy" }
  for _, r in ipairs(keep_newer) do nlines[#nlines + 1] = table.concat(r, "\t") end
  path.write_text(a.quarantine .. "/pack_newer.tsv", table.concat(nlines, "\n") .. "\n")

  local moved = 0
  if a.apply then
    for _, r in ipairs(move) do
      local src, dst = a.game .. "/mods/" .. r[2], a.quarantine .. "/" .. r[2]
      if path.is_file(src) then
        path.mkdir(path.parent(dst))
        path.rename(src, dst)
        moved = moved + 1
      end
    end
  end

  print(("%s %d file(s) for %d colliding GUID(s); %d collision(s) not of this merge's making"):format(
    a.apply and ("moved " .. moved .. " of") or "would move", #move, #move, untouched))
  print(("  %d of them are a NEWER version than the copy that stays (listed in pack_newer.tsv)"):format(#keep_newer))
  print("  " .. a.quarantine .. "/quarantined.tsv, pack_newer.tsv")
  if not a.apply then print("  (report only; pass --apply to move)") end
end

main()
