-- Merge a staged zipmod tree into the game's mods tree, adding only (Docs/MOD_CATALOG_SUPPORT_20261126.md).
--
-- KKManager's updater deletes local files that its source does not have (the manifest decides, nothing on our side),
-- so it is never pointed at the real game tree here. It downloads into an empty staging install instead, and this
-- script copies the result in:
--
--   * a path the game tree does not have      -> copied in (hard link when the volumes match, else a real copy)
--   * the same path, same size and SHA-256    -> skipped, already there
--   * the same path, different bytes          -> LEFT ALONE and listed in conflicts.tsv; nothing is overwritten
--
-- Nothing is ever deleted or renamed in the game tree. The report is written next to the staging tree.
--
--   Tools\lua\lua.exe Tools\mod_stage_merge.lua --stage D:/ModpackStage/KKS --game D:/KoikatuSunshinezz [--apply]
--
-- Without --apply it only says what it would do (the default, so a wrong path costs nothing).
local ok = require "ok"
local path, json, kit, args = ok.path, ok.json, ok.kit, ok.args

local function sha256(file) return kit.call({ "hash", "sha256", file }).sha256 end

local function main()
  local p = args.parser("merge a staged zipmod tree into the game's mods tree, adding only")
  p:opt("--stage", { required = true })
  p:opt("--game", { required = true })
  p:opt("--out", { default = "" })
  p:flag("--apply")
  local a = p:parse()

  local src = a.stage .. "/mods"
  local dst = a.game .. "/mods"
  assert(path.is_dir(src), "no mods/ under " .. a.stage)
  assert(path.is_dir(dst), "no mods/ under " .. a.game)
  local same_volume = src:sub(1, 1):lower() == dst:sub(1, 1):lower()

  local added, skipped, conflicts, bytes = {}, 0, {}, 0
  for _, f in ipairs(path.glob(src, "**/*")) do
    if path.is_file(f) then
      local rel = f:sub(#src + 2)
      local target = dst .. "/" .. rel
      if not path.exists(target) then
        added[#added + 1] = { rel, path.size(f) }
        bytes = bytes + (path.size(f) or 0)
        if a.apply then
          path.mkdir(path.parent(target))
          local linked = false
          if same_volume then
            local okv, res = pcall(kit.call, { "hardlink", f, target })
            linked = okv and res and res.linked == true
          end
          if not (linked and path.exists(target)) then path.copy(f, target) end
        end
      elseif path.size(target) == path.size(f) and sha256(target) == sha256(f) then
        skipped = skipped + 1
      else
        conflicts[#conflicts + 1] = { rel, path.size(target), path.size(f) }
      end
    end
  end

  local outdir = a.out ~= "" and a.out or a.stage
  path.mkdir(outdir)
  local lines = { "path\tbytes" }
  for _, r in ipairs(added) do lines[#lines + 1] = r[1] .. "\t" .. tostring(r[2]) end
  path.write_text(outdir .. "/merge_added.tsv", table.concat(lines, "\n") .. "\n")
  local clines = { "path\tgame_bytes\tstage_bytes" }
  for _, r in ipairs(conflicts) do clines[#clines + 1] = table.concat(r, "\t") end
  path.write_text(outdir .. "/merge_conflicts.tsv", table.concat(clines, "\n") .. "\n")

  print(("%s: %d new file(s) (%.2f GiB), %d already identical, %d differ and were left alone"):format(
    a.apply and "merged" or "would merge", #added, bytes / 1073741824, skipped, #conflicts))
  print("  " .. outdir .. "/merge_added.tsv, merge_conflicts.tsv")
  if not a.apply then print("  (dry run; pass --apply to copy)") end
end

main()
