-- Mod GUID catalogue vs. what this machine has (Docs/MOD_CATALOG_SUPPORT_20261126.md).
--
-- The user's launcher ("洋葱协议") exports a list of zipmod GUIDs and names. This script reconciles such a list
-- with the three places the project learns about mods from:
--   * the game tree's zipmods, as recorded in the base library's mods_index.db (GUID -> archive path)
--   * extra zipmod trees on this machine (_BrokenMods, _mod_backups, ForKK, Mods/ beside a checkout)
--   * Tools/base_library_shared_mods.txt, the list that decides what is converted into the base library
--
--   Tools\lua\lua.exe Tools\mod_catalog.lua report [--catalog <txt>] [--lib <base_v1>] [--game <root>]
--                                                  [--extra <dir>,...] [--out <dir>]
--   Tools\lua\lua.exe Tools\mod_catalog.lua scan --dir <dir> [--out <tsv>]   (GUIDs of a zipmod tree, from manifest.xml)
--   Tools\lua\lua.exe Tools\mod_catalog.lua notfound [--out <dir>]           (why each still-missing row cannot be fetched)
--   Tools\lua\lua.exe Tools\mod_catalog.lua demand --dir <convert log>       (what the cards really ask for and lack)
--
-- report writes three files into --out (default Saved/ModCatalog): report.json (the numbers), present.tsv and
-- missing.tsv (one catalogue row each, with where it was found / how it was classified). Nothing is downloaded or
-- changed; this is the inventory step only.
local ok = require "ok"
local path, json, kit, args = ok.path, ok.json, ok.kit, ok.args

local ROOT = ok.root
local DEFAULT_CATALOG = ROOT .. "/Saved/ModCatalog/mod_guid_catalog.txt"
local DEFAULT_LIB = ROOT .. "/Content/IndependentResources/base_v1"
local DEFAULT_OUT = ROOT .. "/Saved/ModCatalog"

local function norm(guid) return (guid or ""):lower():gsub("^%s+", ""):gsub("%s+$", "") end

-- ---------------------------------------------------------------- the catalogue file
-- Lines are "GUID\tname"; "#" lines are comments and name the sections. Returns the two sections, in file order.
local function read_catalog(file)
  local installed, zipmods, section = {}, {}, nil
  local lineno = 0
  for line in io.lines(file) do
    lineno = lineno + 1
    line = line:gsub("^\239\187\191", ""):gsub("\r$", "")
    if line:match("^#") then
      if line:find("已装 Mod", 1, true) then section = "installed"
      elseif line:find("zipmod", 1, true) then section = "zipmod" end
    elseif line:match("%S") then
      local guid, name = line:match("^([^\t]*)\t(.*)$")
      if not guid then guid, name = line, "" end
      local row = { guid = guid, name = name, line = lineno }
      if section == "installed" then installed[#installed + 1] = row else zipmods[#zipmods + 1] = row end
    end
  end
  return installed, zipmods
end

-- ---------------------------------------------------------------- zipmod trees
-- GUID -> {paths...} from a mods_index.db (what the game tree offers, without walking it again).
local function index_guids(lib)
  local db = lib .. "/mods_index.db"
  if not path.is_file(db) then return nil, nil, ("no mods_index.db in " .. lib) end
  local meta = {}
  for _, r in ipairs(kit.sql_rows(db, "select key, value from meta", nil, { readonly = true })) do meta[r[1]] = r[2] end
  local map = {}
  for _, r in ipairs(kit.sql_rows(db,
    "select guid, (select path from archive where id = archive) from guid", nil, { readonly = true })) do
    local g = norm(r[1])
    if g ~= "" then
      map[g] = map[g] or {}
      map[g][#map[g] + 1] = r[2]
    end
  end
  return map, meta
end

-- GUID -> {paths...} by reading manifest.xml out of every zipmod under dir (slow; only the extra trees).
local function scan_tree(dir)
  local map, files = {}, {}
  if not path.is_dir(dir) then return map, files end
  for _, f in ipairs(path.glob(dir, "**/*.zipmod")) do
    files[#files + 1] = f
    local okv, z = pcall(kit.zip_read, f, "manifest.xml")
    local guid
    if okv and z and z.texts then
      for _, t in ipairs(z.texts) do
        guid = guid or (t.text or t[2] or ""):match("<guid>%s*(.-)%s*</guid>")
      end
    end
    guid = norm(guid)
    if guid ~= "" then
      map[guid] = map[guid] or {}
      map[guid][#map[guid] + 1] = f
    end
  end
  return map, files
end

-- Read the <guid> of many zipmods in one ok-luakit call (zip-read-many takes a list of paths).
local function guids_of(files)
  local list = table.concat(files, "\n")
  local out = kit.call({ "zip-read-many", "-", "--suffix", "manifest.xml" }, { input = list })
  local map = {}
  for _, z in ipairs(out or {}) do
    local guid
    for _, t in ipairs(z.texts or {}) do guid = guid or (t.text or ""):match("<guid>%s*(.-)%s*</guid>") end
    map[z.zip] = norm(guid)
  end
  return map
end

-- ---------------------------------------------------------------- classification of the rows we do not have
-- junk: the row names no mod at all, so there is nothing to look for. A sloppy GUID ("2500" for NekoLingerie) is not
-- junk -- the mod is real, only its namespace is useless for finding it; those come back as "odd-guid".
local function is_junk(row)
  local g, n = row.guid, row.name
  if g == "" or g == "-" then return "junk:no-guid" end
  if n == "" or n == "Unknown" or n == "-" then return "junk:unknown-name" end
  if g == n and (g:match("^%d+$") or g:match("^%d[%d_]*%a?$")) then return "junk:numeric-id" end
  -- A GUID is a dotted namespace; a numeric id or a file-ish string is the exporter's fallback for a package
  -- whose manifest has no usable guid. The name still identifies it.
  if g:match("^%d+$") or (not g:find("%.") and g:find("%s")) then return "odd-guid" end
  return nil
end

local function prefix(guid)
  local p = guid:match("^([^%.]+)%.")
  return p and p:lower() or nil
end

local function main()
  local p = args.parser("reconcile a launcher's mod GUID catalogue with this machine")
  p:arg("command", { help = "report | scan | verify-index | demand | notfound | aliases | namehits" })
  p:opt("--catalog", { default = DEFAULT_CATALOG })
  p:opt("--lib", { default = DEFAULT_LIB })
  p:opt("--game", { default = "" })
  p:opt("--extra", { default = "" , help = "comma separated extra zipmod trees to scan" })
  p:opt("--dir", { default = "" })
  p:opt("--out", { default = "" })
  p:opt("--limit", { default = "" })
  local a = p:parse()

  -- demand <conversion log>: which zipmods the cards actually ask for and this machine does not have. The log is the
  -- output of `ok_cards.lua convert` (OKCARDS lines): `absent=` names the zipmod FILES a card needed and could not
  -- find, `missing=` the slots that made nothing. Counting them ranks the gap by what the cards really use, instead
  -- of by what a catalogue happens to list.
  if a.command == "demand" then
    assert(a.dir ~= "", "demand needs --dir <conversion log>")
    local want, slots, cards, failed, with_gap = {}, {}, 0, {}, 0
    for line in io.lines(a.dir) do
      if line:match("^OKCARDS ok\t") then
        cards = cards + 1
        local absent = line:match("\tabsent=([^\t]*)") or ""
        local missing = line:match("\tmissing=([^\t]*)") or ""
        local any = false
        for item in absent:gmatch("[^|]+") do
          item = item:gsub("^%s+", ""):gsub("%s+$", "")
          if item ~= "" then want[item] = (want[item] or 0) + 1; any = true end
        end
        for item in missing:gmatch("[^|]+") do
          item = item:gsub("^%s+", ""):gsub("%s+$", "")
          if item ~= "" then slots[item] = (slots[item] or 0) + 1; any = true end
        end
        if any then with_gap = with_gap + 1 end
      elseif line:match("^OKCARDS error\t") then
        failed[#failed + 1] = line:match("^OKCARDS error\t([^\t]*)\t([^\t]*)") and
          (line:match("^OKCARDS error\t([^\t]*)") .. "\t" .. (line:match("^OKCARDS error\t[^\t]*\t([^\t]*)") or ""))
      end
    end
    local function ranked(t)
      local l = {}
      for k, v in pairs(t) do l[#l + 1] = { k, v } end
      table.sort(l, function(x, y) if x[2] ~= y[2] then return x[2] > y[2] end return x[1] < y[1] end)
      return l
    end
    local zip, slot = ranked(want), ranked(slots)
    local outdir = a.out ~= "" and a.out or DEFAULT_OUT
    path.mkdir(outdir)
    local lines = { "cards\tzipmod" }
    for _, r in ipairs(zip) do lines[#lines + 1] = r[2] .. "\t" .. r[1] end
    path.write_text(outdir .. "/demand_zipmods.tsv", table.concat(lines, "\n") .. "\n")
    local slines = { "cards\tslot" }
    for _, r in ipairs(slot) do slines[#slines + 1] = r[2] .. "\t" .. r[1] end
    path.write_text(outdir .. "/demand_slots.tsv", table.concat(slines, "\n") .. "\n")
    path.write_text(outdir .. "/demand_failures.tsv", table.concat(failed, "\n") .. "\n")
    print(("%d card(s) converted, %d failed, %d had a gap"):format(cards, #failed, with_gap))
    print(("%d distinct zipmod(s) wanted and absent, %d distinct empty slot(s)"):format(#zip, #slot))
    for i = 1, math.min(15, #zip) do print(("  %4d  %s"):format(zip[i][2], zip[i][1])) end
    print("  " .. outdir .. "/demand_zipmods.tsv, demand_slots.tsv, demand_failures.tsv")
    return
  end

  -- notfound: the leftovers after the whole-pack download. Reads missing.tsv from the latest report and says, per
  -- row, why nothing more can be fetched automatically. There is exactly one automatable source (the Sideloader
  -- Modpack, now at its 2026-07-28 state), so anything still missing is either not in that pack any more, or was
  -- never in it.
  if a.command == "notfound" then
    local outdir = a.out ~= "" and a.out or DEFAULT_OUT
    local src = outdir .. "/missing.tsv"
    assert(path.exists(src), "no " .. src .. " -- run `report` first")
    local REASON = {
      ["modpack-namespace"] = "namespace comes from Sideloader Modpack, but the 2026-07-28 pack no longer carries this GUID (renamed or dropped upstream); the pack is the only automatable source",
      ["odd-guid"] = "GUID is broken, only the name identifies it; no queryable source, needs a by-name search by hand",
      ["standalone"] = "single-author package, self-distributed (Patreon / Booth / uploader); no automatable source",
    }
    -- What the two follow-up passes found about these rows, so the leftovers carry it instead of a guess:
    -- `aliases` (the GUID is a legacy id of an installed mod -> not missing at all) and `namehits` (the name turns up
    -- in a local zipmod's filename; its verdict says whether that means anything).
    local alias_of, name_hit = {}, {}
    local function tsv(file, fn)
      if not path.exists(file) then return end
      local head = true
      for line in io.lines(file) do
        if head then head = false else
          local cols = {}
          for cell in (line .. "	"):gmatch("([^	]*)	") do cols[#cols + 1] = cell end
          if (cols[1] or "") ~= "" then fn(cols) end
        end
      end
    end
    tsv(outdir .. "/aliases.tsv", function(c) alias_of[norm(c[1])] = { c[5] or "", c[6] or "" } end)
    tsv(outdir .. "/name_hits.tsv", function(c) name_hit[norm(c[1])] = { c[4] or "", c[5] or "", c[6] or "" } end)
    local rows, by_class, by_ns = {}, {}, {}
    local first = true
    for line in io.lines(src) do
      if first then first = false
      else
        local guid, name, class, ns, note = line:match("^([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)\t?(.*)$")
        if guid then
          local reason = REASON[class] or (class:match("^junk") and "the row does not identify any mod (no GUID / name 'Unknown' / numeric id as name)")
            or "unclassified"
          local alias = alias_of[norm(guid)]
          local hit = name_hit[norm(guid)]
          if alias then
            class = "installed-legacy-id"
            reason = "NOT missing: an installed zipmod declares this GUID as a guidOld, so Sideloader migrates it to " ..
              (alias[1] ~= "" and alias[1] or "its current GUID") .. " (" .. (alias[2] or "") .. ")"
          elseif hit and hit[1] == "index-misread" then
            class = "index-misread"
            reason = "NOT missing: " .. (hit[3] or "") .. " declares exactly this GUID; the index did not answer it"
          elseif hit and hit[1] == "name-only" then
            reason = reason .. "; the name also appears in " .. (hit[3] or "") .. ", but that archive declares " ..
              (hit[2] ~= "" and hit[2] or "no readable GUID") ..
              " and no migration for this one: a pack of the same author or series, not this mod"
          end
          by_class[class] = (by_class[class] or 0) + 1
          if class ~= "junk" and not class:match("^junk") then by_ns[ns] = (by_ns[ns] or 0) + 1 end
          rows[#rows + 1] = table.concat({ guid, name, class, ns, note or "", reason }, "\t")
        end
      end
    end
    path.write_text(outdir .. "/not_found.tsv",
      "guid\tname\tclass\tnamespace\tnote\treason\n" .. table.concat(rows, "\n") .. "\n")
    local cl = {}
    for k, v in pairs(by_class) do cl[#cl + 1] = { k, v } end
    table.sort(cl, function(x, y) return x[2] > y[2] end)
    print(("%d row(s) still not obtainable:"):format(#rows))
    for _, r in ipairs(cl) do print(("  %-20s %5d"):format(r[1], r[2])) end
    local ns = {}
    for k, v in pairs(by_ns) do if k ~= "" then ns[#ns + 1] = { k, v } end end
    table.sort(ns, function(x, y) if x[2] ~= y[2] then return x[2] > y[2] end return x[1] < y[1] end)
    print(("%d namespace(s); biggest:"):format(#ns))
    for i = 1, math.min(10, #ns) do print(("  %-24s %4d"):format(ns[i][1], ns[i][2])) end
    print("  " .. outdir .. "/not_found.tsv")
    return
  end

  -- aliases: the catalogue rows this machine seems to lack, but whose GUID some installed zipmod declares as a legacy
  -- id (`<migrationInfo><info guidOld=...>`). Sideloader migrates such an id to the archive's current GUID, so the mod
  -- IS installed and the row is a false gap -- it just carries the pre-migration id. This is the question behind the
  -- "name matches a local file" rows; mods_index.db only keeps current GUIDs, so the migrations are read here.
  if a.command == "aliases" then
    local outdir = a.out ~= "" and a.out or DEFAULT_OUT
    local src = outdir .. "/missing.tsv"
    assert(path.exists(src), "no " .. src .. " -- run `report` first")
    local want, meta = {}, {}
    local first = true
    for line in io.lines(src) do
      if first then first = false else
        local guid, name, class = line:match("^([^\t]*)\t([^\t]*)\t([^\t]*)")
        if guid and norm(guid) ~= "" then want[norm(guid)] = true; meta[norm(guid)] = { name, class } end
      end
    end

    local game = a.game ~= "" and a.game or ok.game_root(true)
    assert(game ~= "", "aliases needs --game <root>")
    local files = path.glob(game .. "/mods", "**/*.zipmod")
    local hits, scanned = {}, 0
    for i = 1, #files, 400 do
      local chunk = {}
      for j = i, math.min(i + 399, #files) do chunk[#chunk + 1] = files[j] end
      local out = kit.call({ "zip-read-many", "-", "--suffix", "manifest.xml" },
        { input = table.concat(chunk, "\n") })
      for _, z in ipairs(out or {}) do
        scanned = scanned + 1
        for _, t in ipairs(z.texts or {}) do
          local xml = t.text or ""
          local cur = norm(xml:match("<guid>%s*(.-)%s*</guid>"))
          for old, kind in xml:gmatch('guidOld="([^"]*)"[^>]*migrationType="([^"]*)"') do
            if want[norm(old)] then hits[#hits + 1] = { norm(old), cur, kind, z.zip } end
          end
          for kind, old in xml:gmatch('migrationType="([^"]*)"[^>]*guidOld="([^"]*)"') do
            if want[norm(old)] then hits[#hits + 1] = { norm(old), cur, kind, z.zip } end
          end
        end
      end
    end

    local seen, rows = {}, {}
    for _, h in ipairs(hits) do
      local key = h[1] .. "\t" .. h[4]
      if not seen[key] then
        seen[key] = true
        rows[#rows + 1] = table.concat({ h[1], (meta[h[1]] or {})[1] or "", (meta[h[1]] or {})[2] or "",
          h[3], h[2], h[4] }, "\t")
      end
    end
    table.sort(rows)
    path.write_text(outdir .. "/aliases.tsv",
      "catalog_guid\tname\tclass\tmigration\tcurrent_guid\tarchive\n" .. table.concat(rows, "\n") .. "\n")
    local distinct = {}
    for _, h in ipairs(hits) do distinct[h[1]] = true end
    local n = 0; for _ in pairs(distinct) do n = n + 1 end
    print(("%d zipmod(s) read; %d missing row(s) are a legacy id of an installed mod (%d archive pairing(s))")
      :format(scanned, n, #rows))
    print("  " .. outdir .. "/aliases.tsv")
    return
  end

  -- namehits: the missing rows whose NAME turns up in a local zipmod's filename. The report counts them as "very
  -- likely installed, only the GUID is read differently", which is a guess; this answers it per row by reading the
  -- matched archive's manifest. A row is then one of:
  --   index-misread  the archive's manifest declares exactly this GUID, so the index should have answered it (a bug
  --                  in how the index reads the GUID, which is what `verify-index` checks archive by archive);
  --   legacy-id      the archive declares it as a guidOld, so Sideloader migrates it: the row is a false gap;
  --   name-only      the archive declares another GUID and no migration for this one: the names are merely alike,
  --                  the mod really is absent (a pack of the same author/series, a renamed upload).
  if a.command == "namehits" then
    local outdir = a.out ~= "" and a.out or DEFAULT_OUT
    local src = outdir .. "/missing.tsv"
    assert(path.exists(src), "no " .. src .. " -- run `report` first")
    local idx, meta, err = index_guids(a.lib)
    assert(idx, err)
    local game = a.game ~= "" and a.game or (meta.mods_dir or ""):gsub("/mods$", "")
    assert(game ~= "", "namehits needs --game <root>")
    -- Comparable text: letters and digits only. A short name matches everything, so ask for some substance.
    local function squash(text) return (text or ""):lower():gsub("[^%w]", "") end
    local function filename(p2) local s2 = p2:match("[^/]+$") or p2; return (s2:gsub(".*\\", "")) end
    local files = path.glob(game .. "/mods", "**/*.zipmod")
    local squashed = {}
    for _, f in ipairs(files) do squashed[#squashed + 1] = { squash(filename(f)), f } end
    local rows, first = {}, true
    for line in io.lines(src) do
      if first then first = false else
        local guid, name, class = line:match("^([^	]*)	([^	]*)	([^	]*)")
        local key = squash(name)
        if guid and #key >= 6 then
          local hit
          for _, sf in ipairs(squashed) do if sf[1]:find(key, 1, true) then hit = sf[2]; break end end
          if hit then rows[#rows + 1] = { norm(guid), name, class, hit } end
        end
      end
    end
    -- One manifest read per matched archive, in batches.
    local wanted, order = {}, {}
    for _, r in ipairs(rows) do if not wanted[r[4]] then wanted[r[4]] = true; order[#order + 1] = r[4] end end
    local manifest = {}
    for i = 1, #order, 200 do
      local chunk = {}
      for j = i, math.min(i + 199, #order) do chunk[#chunk + 1] = order[j] end
      local out = kit.call({ "zip-read-many", "-", "--suffix", "manifest.xml" },
        { input = table.concat(chunk, "\n") })
      for _, z in ipairs(out or {}) do
        local cur, olds = "", {}
        for _, t in ipairs(z.texts or {}) do
          local xml = t.text or ""
          if cur == "" then cur = norm(xml:match("<guid>%s*(.-)%s*</guid>")) end
          for old in xml:gmatch('guidOld="([^"]*)"') do olds[norm(old)] = true end
        end
        manifest[z.zip] = { cur = cur, olds = olds }
      end
    end
    local kinds, out_rows = {}, {}
    for _, r in ipairs(rows) do
      local m = manifest[r[4]] or { cur = "", olds = {} }
      local kind = (m.cur ~= "" and m.cur == r[1]) and "index-misread"
        or (m.olds[r[1]] and "legacy-id") or "name-only"
      kinds[kind] = (kinds[kind] or 0) + 1
      out_rows[#out_rows + 1] = table.concat({ r[1], r[2], r[3], kind, m.cur, r[4] }, "	")
    end
    table.sort(out_rows)
    path.write_text(outdir .. "/name_hits.tsv",
      "catalog_guid	name	class	verdict	archive_guid	archive\n" .. table.concat(out_rows, "\n") .. "\n")
    print(("%d missing row(s) whose name appears in a local zipmod filename:"):format(#rows))
    for _, k in ipairs({ "index-misread", "legacy-id", "name-only" }) do
      print(("  %-14s %4d"):format(k, kinds[k] or 0))
    end
    print("  " .. outdir .. "/name_hits.tsv")
    return
  end

  if a.command == "scan" then
    assert(a.dir ~= "", "scan needs --dir")
    local map, files = scan_tree(a.dir)
    local lines, n = {}, 0
    for guid, paths in pairs(map) do for _, f in ipairs(paths) do lines[#lines + 1] = guid .. "\t" .. f; n = n + 1 end end
    table.sort(lines)
    local out = a.out ~= "" and a.out or nil
    if out then path.write_text(out, table.concat(lines, "\n") .. "\n") else print(table.concat(lines, "\n")) end
    io.stderr:write(("scan %s: %d zipmod(s), %d with a GUID\n"):format(a.dir, #files, n))
    return
  end
  -- verify-index: does the index's GUID agree with what the archive's manifest.xml declares? A row the catalogue
  -- calls missing could really be installed under a GUID one of the two sides reads differently.
  if a.command == "verify-index" then
    local idx, meta, err = index_guids(a.lib)
    assert(idx, err)
    local root = (a.game ~= "" and a.game or (meta.mods_dir or "")):gsub("/mods$", "")
    local mods = root .. "/mods"
    local by_archive = {}
    for g, paths in pairs(idx) do for _, f in ipairs(paths) do by_archive[f] = g end end
    local archives = {}
    for f in pairs(by_archive) do archives[#archives + 1] = f end
    table.sort(archives)
    local limit = tonumber(a.limit) or #archives
    local bad, checked, blank = {}, 0, 0
    for i = 1, math.min(limit, #archives), 200 do
      local batch = {}
      for k = i, math.min(i + 199, limit, #archives) do batch[#batch + 1] = mods .. "/" .. archives[k] end
      local got = guids_of(batch)
      for _, full in ipairs(batch) do
        checked = checked + 1
        local rel = full:sub(#mods + 2)
        local want, have = by_archive[rel], got[full]
        if have == nil then have = "" end
        if have == "" then blank = blank + 1 end
        if have ~= want then bad[#bad + 1] = { rel, want, have } end
      end
      io.stderr:write(("verify-index %d/%d\r"):format(checked, math.min(limit, #archives)))
    end
    io.stderr:write("\n")
    print(("checked %d archive(s): %d disagree with the manifest, %d have no readable <guid>"):format(checked, #bad, blank))
    for i = 1, math.min(20, #bad) do print(("  %s\n    index=%q manifest=%q"):format(bad[i][1], bad[i][2], bad[i][3])) end
    local outdir = a.out ~= "" and a.out or DEFAULT_OUT
    path.mkdir(outdir)
    local lines = { "archive\tindex_guid\tmanifest_guid" }
    for _, r in ipairs(bad) do lines[#lines + 1] = table.concat(r, "\t") end
    path.write_text(outdir .. "/index_disagreements.tsv", table.concat(lines, "\n") .. "\n")
    return
  end
  assert(a.command == "report", "command must be report or scan")

  local outdir = a.out ~= "" and a.out or DEFAULT_OUT
  path.mkdir(outdir)
  local installed, zipmods = read_catalog(a.catalog)

  -- 1. the project's own mods (mod.toml ids): just confirm they are still on disk.
  local own = {}
  for _, dir in ipairs({ ROOT .. "/Mods", ROOT .. "/Content/Mods", ROOT .. "/Tools/ok-mod/examples" }) do
    for _, f in ipairs(path.glob(dir, "**/mod.toml")) do
      local text = path.read_text(f) or ""
      local id = text:match('id%s*=%s*"(.-)"')
      if id then own[id:lower()] = f end
    end
  end
  local own_missing = {}
  for _, row in ipairs(installed) do
    if not own[row.guid:lower()] then own_missing[#own_missing + 1] = row.guid end
  end

  -- 2. the game tree, through the index the open actually uses.
  local idx, meta, err = index_guids(a.lib)
  assert(idx, err)

  -- 3. the other zipmod trees on this machine.
  local extra_dirs = {}
  local game = a.game ~= "" and a.game or (meta.mods_dir or ""):gsub("/mods$", "")
  if game ~= "" then
    for _, sub in ipairs({ "_BrokenMods", "_mod_backups", "ForKK" }) do
      if path.is_dir(game .. "/" .. sub) then extra_dirs[#extra_dirs + 1] = game .. "/" .. sub end
    end
  end
  for d in (a.extra or ""):gmatch("[^,]+") do if d:match("%S") then extra_dirs[#extra_dirs + 1] = d end end
  local extra, extra_files = {}, 0
  for _, d in ipairs(extra_dirs) do
    local map, files = scan_tree(d)
    extra_files = extra_files + #files
    for g, paths in pairs(map) do
      extra[g] = extra[g] or {}
      for _, f in ipairs(paths) do extra[g][#extra[g] + 1] = f end
    end
  end

  -- 4. the shared-mod list (paths, not GUIDs): which of them the index still knows.
  local shared_paths, shared_guids = {}, {}
  for line in io.lines(ROOT .. "/Tools/base_library_shared_mods.txt") do
    line = line:gsub("\r$", ""):gsub("^%s+", ""):gsub("%s+$", "")
    if line ~= "" and not line:match("^#") then shared_paths[#shared_paths + 1] = line end
  end
  -- The list is relative to the game root and lowercase; the index stores paths relative to mods/. An entry is a whole
  -- folder (trailing "/"), one bundle inside an archive ("zipmod|abdata/...") or one archive. Since 2026-11-24 the list
  -- starts with "mods/", i.e. the whole tree is shared, and then every GUID the index knows is shared.
  local shared_unknown, whole_tree = {}, false
  local function shared_match(rel, archive)
    local full = "mods/" .. archive:lower():gsub("\\", "/")
    rel = rel:lower():gsub("\\", "/"):gsub("|.*$", "")
    if rel:sub(-1) == "/" then return full:sub(1, #rel) == rel end
    return full == rel
  end
  for _, rel in ipairs(shared_paths) do
    if rel:lower():gsub("\\", "/") == "mods/" then whole_tree = true end
    local hit = false
    for g, paths in pairs(idx) do
      for _, f in ipairs(paths) do
        if shared_match(rel, f) then shared_guids[g] = rel; hit = true end
      end
    end
    if not hit then shared_unknown[#shared_unknown + 1] = rel end
  end

  -- which GUID namespaces come from a Sideloader Modpack archive here: the hint that a missing row
  -- of the same namespace can be had from the public modpack distribution.
  local modpack_prefix = {}
  for g, paths in pairs(idx) do
    local pre = prefix(g)
    if pre then
      for _, f in ipairs(paths) do
        if f:lower():find("sideloader modpack", 1, true) then modpack_prefix[pre] = true end
      end
    end
  end

  -- Names of the archives this machine has, as one haystack: a missing row whose name shows up in a local file name
  -- is most likely installed already under a GUID the exporter or the index read differently -- not a download.
  local hay = {}
  for _, paths in pairs(idx) do for _, f in ipairs(paths) do hay[#hay + 1] = f:lower() end end
  for _, paths in pairs(extra) do for _, f in ipairs(paths) do hay[#hay + 1] = f:lower() end end
  hay = "\n" .. table.concat(hay, "\n") .. "\n"
  local function name_here(name)
    name = (name or ""):lower():gsub("^%s+", ""):gsub("%s+$", "")
    if #name < 6 then return false end
    return hay:find(name, 1, true) ~= nil
  end

  -- ---------------------------------------------------------------- reconcile
  local seen, dupes = {}, 0
  local present, missing = {}, {}
  local counts = { catalog = #zipmods, in_index = 0, in_extra = 0, missing = 0, duplicate = 0,
    junk = 0, modpack_namespace = 0, odd_guid = 0, standalone = 0, shared = 0, name_found_locally = 0 }
  for _, row in ipairs(zipmods) do
    local g = norm(row.guid)
    if g ~= "" and seen[g] then
      dupes = dupes + 1
      counts.duplicate = counts.duplicate + 1
    end
    if g ~= "" then seen[g] = true end
    local where, paths
    if idx[g] then where, paths = "index", idx[g]
    elseif extra[g] then where, paths = "extra", extra[g] end
    if where then
      counts[where == "index" and "in_index" or "in_extra"] = counts[where == "index" and "in_index" or "in_extra"] + 1
      if shared_guids[g] then counts.shared = counts.shared + 1 end
      present[#present + 1] = { row.guid, row.name, where, shared_guids[g] and "shared" or "", table.concat(paths, " | ") }
    else
      local flag = is_junk(row)
      local class
      if flag and flag:match("^junk") then class = flag; counts.junk = counts.junk + 1
      elseif modpack_prefix[prefix(g) or ""] then class = "modpack-namespace"; counts.modpack_namespace = counts.modpack_namespace + 1
      elseif flag == "odd-guid" then class = "odd-guid"; counts.odd_guid = counts.odd_guid + 1
      else class = "standalone"; counts.standalone = counts.standalone + 1 end
      counts.missing = counts.missing + 1
      local byname = (not class:match("^junk")) and name_here(row.name)
      if byname then counts.name_found_locally = counts.name_found_locally + 1 end
      missing[#missing + 1] = { row.guid, row.name, class, prefix(g) or "", byname and "name-matches-local-file" or "" }
    end
  end

  -- The other direction: zipmods this machine has that the catalogue does not list.
  local extra_here = {}
  for g, paths in pairs(idx) do
    if not seen[g] then extra_here[#extra_here + 1] = { g, table.concat(paths, " | ") } end
  end
  table.sort(extra_here, function(x, y) return x[1] < y[1] end)

  local function write_tsv(file, header, rows)
    local out = { table.concat(header, "\t") }
    for _, r in ipairs(rows) do out[#out + 1] = table.concat(r, "\t") end
    path.write_text(file, table.concat(out, "\n") .. "\n")
  end
  write_tsv(outdir .. "/present.tsv", { "guid", "name", "found_in", "shared", "paths" }, present)
  write_tsv(outdir .. "/missing.tsv", { "guid", "name", "class", "namespace", "note" }, missing)
  write_tsv(outdir .. "/not_in_catalog.tsv", { "guid", "paths" }, extra_here)

  -- top missing namespaces, so the download step knows what is worth chasing.
  local by_ns = {}
  for _, r in ipairs(missing) do
    if not r[3]:match("^junk") then
      local ns = r[4] ~= "" and r[4] or "(no namespace)"
      by_ns[ns] = (by_ns[ns] or 0) + 1
    end
  end
  local ns_rows = {}
  for ns, n in pairs(by_ns) do ns_rows[#ns_rows + 1] = { ns = ns, count = n, modpack = modpack_prefix[ns] or false } end
  table.sort(ns_rows, function(x, y) if x.count ~= y.count then return x.count > y.count end return x.ns < y.ns end)
  local top = {}
  for i = 1, math.min(40, #ns_rows) do top[i] = ns_rows[i] end

  local report = {
    generated_at = os.date("!%Y-%m-%dT%H:%M:%SZ"),
    catalog = a.catalog,
    library = a.lib,
    index_meta = meta,
    extra_dirs = extra_dirs,
    extra_zipmods_scanned = extra_files,
    own_mods = { catalog = #installed, found = #installed - #own_missing, missing = own_missing },
    shared_list = { paths = #shared_paths, resolved = #shared_paths - #shared_unknown, unresolved = shared_unknown,
      whole_mods_tree_shared = whole_tree },
    counts = counts,
    namespaces_missing_top = top,
    namespaces_missing_total = #ns_rows,
    here_not_in_catalog = #extra_here,
  }
  path.write_text(outdir .. "/report.json", json.encode(report, { indent = 2, ensure_ascii = false }))

  print(("catalogue rows          %d"):format(counts.catalog))
  print(("  present (mods_index)  %d"):format(counts.in_index))
  print(("  present (other trees) %d"):format(counts.in_extra))
  print(("  duplicate GUID rows   %d"):format(counts.duplicate))
  print(("  missing               %d"):format(counts.missing))
  print(("    junk/placeholder    %d"):format(counts.junk))
  print(("    modpack namespace   %d"):format(counts.modpack_namespace))
  print(("    odd GUID (real mod) %d"):format(counts.odd_guid))
  print(("    standalone          %d"):format(counts.standalone))
  print(("shared-mod list         %d path(s), %d resolved"):format(#shared_paths, #shared_paths - #shared_unknown))
  print(("own mods (mod.toml)     %d of %d found"):format(#installed - #own_missing, #installed))
  print(("    name matches a local file  %d (of the %d non-junk rows)"):format(counts.name_found_locally, counts.missing - counts.junk))
  print(("this machine has but the catalogue does not list: %d GUID(s)"):format(#extra_here))
  print(("report                  %s"):format(outdir .. "/report.json"))
end

main()
