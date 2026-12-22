-- Does the card reader in a PACKAGE still work? One shortest round trip, driven the way a person would drive it.
--
--   Tools\lua\lua.exe Tools\tests\package_reader_smoke.lua <package folder> [--card <png>] [--lane smoke]
--     (--card default TestCards-20261118/crowd_C001.png under the package's Content/CharacterCards; see PINNED_CARD)
--                                                          [--set <name>]... [--no-restart] [--keep]
--                                                          [--original-card <png>]
--
-- A few kinds of fault are invisible in the checkout and only appear once the thing is packaged: a page
-- definition that never got staged, a setting that cannot be saved because the engine wipes the file it was in,
-- data the reader reads with ordinary file IO that nobody put in the package. All three were found by hand in
-- one day (Docs/READER_UI_SETS.md, Docs/READER_LOOSE_FILES_IN_PACKAGE.md). This is that walk, as a command.
--
-- The text tables are the same kind of thing: a duplicate key makes the whole TOML unreadable and every word on
-- the screen becomes its id, and an id the tables lack only shows up once something asks for it. The checkout's
-- Tools/tests/test_reader_text.lua cannot run here (it reads Source/OpenKoikatsu, which a package has none of),
-- so the part that a package CAN answer is asked here: the tables it ships, and the reader's own log.
--
-- It changes nothing in the package except what a person clicking those buttons would change (the saved UI-set
-- choice, which it puts back), and it stops every reader it started.
--
-- How it drives: `OK_ROOT=<package>` plus the ok-game-mcp CLI. A package registers its control channels under
-- ITS OWN root, so this is the whole mechanism -- no new protocol, nothing added to the game
-- (Docs/STREET_SOCIAL_GAME_MCP.md "驅動套件裡的遊戲／讀卡器").
--
-- Every step prints `ok`/`FAIL`; a failure prints the command to run by hand, so the next person starts where
-- this stopped instead of from the beginning. Exit code 0 only when nothing failed.
local ok = require "ok"
local path, json = ok.path, ok.json
local smoke = require "package_smoke"
local win, step = smoke.win, smoke.step

local pkg, args = smoke.start(arg, "package_reader_smoke.lua",
  { card = "", original_card = "", lane = "smoke", no_restart = false, keep = false, material_root = "", min_parts = "" })
-- The card the walk measures is pinned, not "whatever .png sorts first" (that one changed with every --cards a
-- package was made with, and each new one came with no calibration). Default PINNED_CARD, under the package's
-- Content/CharacterCards; --card <png> (relative to that folder, or a full path) for another one. A package without
-- the pinned card FAILs "opens an OK card": the card we check with is not in it, which is a real problem, not one to
-- step round.
local PINNED_CARD = "TestCards-20261118/crowd_C001.png"
-- "draws every part": every part build must make at least the card's floor, read from PART_FLOORS by its file name
-- ("0 left out" alone also passes a build of three). The table is the only way to set it for an integration run: a new
-- card gets one measured run and its number written here, where the diff shows it. A card not in it FAILs that step.
-- crowd_C001: 83 parts on its first open, 82 after the walk turns its top to the next state (o_top_ponc_b replaces
-- o_top_ponc_a + o_inner_a; the same on all 5 logs of 2026-12-08). Both are determined, not noise, so the floor is the
-- smaller one exactly: 82 (it once was 80, for a "varies by 1 across runs" that was this state change). 83 FAILs.
-- --min-parts N overrides the table for local debugging only: the step says so, and an integration run that passes
-- with it has NOT passed -- a number picked on the spot to make the step go green is the guard switched off.
-- alice: a package whose cards folder is StreetHeroines has no crowd_C001, and the walk's card is whichever the reader
-- selects -- the folder's first by name, because reader_launch's card does NOT reach the default screen (OK_AUTO_CARD /
-- OK_AUTO_3D are read only by the legacy UMG gallery, OKGalleryWidget.cpp:1181, the only two places in the tree). The
-- pinned card's folder in the packages it was calibrated on held that one card, so "first by name" was it. alice is
-- that card for a StreetHeroines package. Measured once on Full-20261216 (2026-12-16): 83 parts on the first open,
-- 82 after the walk turns a top to its next state -- the same state change as crowd_C001 -- so the floor is 82.
local PART_FLOORS = { ["crowd_c001.png"] = 82, ["alice.png"] = 82 }
local min_parts = nil
if args.min_parts ~= "" then
  min_parts = tonumber(args.min_parts)
  if not min_parts or min_parts < 0 then error("--min-parts takes a whole number >= 0, got " .. tostring(args.min_parts), 0) end
end
-- --material-root </Game/...>: draw with that shared-material root instead of the package's own. Only for the
-- negative test of "draws every part": a root that lacks a parent the card needs must make that step FAIL.
-- The packaged launcher passes -RuntimeMaterialRoot= from the package's Launch/materials.json BEFORE anything
-- given after "--", and the engine takes the first one -- so an extra argument does nothing (2026-12-08: the
-- first negative run drew with StreetDisplay27 and passed). The file itself is swapped for the first launch
-- and put back as soon as the reader has started, and the step checks the root the reader really drew with.
local materials_json = path.join(pkg, "Content/IndependentResources/StreetSocialData/Launch/materials.json")
local materials_saved = nil
local function swap_material_root()
  if args.material_root == "" then return end
  local f = assert(io.open(materials_json, "rb"), "no " .. win(materials_json))
  materials_saved = f:read("a"); f:close()
  local swapped, n = materials_saved:gsub('("root"%s*:%s*")[^"]*(")', "%1" .. args.material_root .. "%2", 1)
  if n ~= 1 then error("could not find \"root\" in " .. win(materials_json), 0) end
  local w = assert(io.open(materials_json, "wb")); w:write(swapped); w:close()
end
local function restore_material_root()
  if not materials_saved then return end
  local w = assert(io.open(materials_json, "wb")); w:write(materials_saved); w:close()
  materials_saved = nil
end
local walk_started = os.time()
-- --set may be given more than once; without any, every set the reader lists.
local want_sets = {}
for i, v in ipairs(arg) do if v == "--set" and arg[i + 1] then want_sets[#want_sets + 1] = arg[i + 1] end end

if not path.is_file(path.join(pkg, "Tools/run_card_reader_development.lua")) then
  error(win(pkg) .. " is not a card reader package (no Tools/run_card_reader_development.lua)", 0)
end
local mcp = smoke.mcp(pkg)
local raw_call = smoke.caller(pkg, mcp)

-- A program-only package carries no resources: cards cannot open there at all, by design (they come from the
-- installation it is laid over). Those steps are then skipped and said to be skipped, rather than failed.
local has_library = path.is_file(path.join(pkg, "Content/IndependentResources/base_v1/oklib.json"))

-- **This walk changes the reader's settings on purpose** -- it switches the UI set, the language and the screen
-- filter to prove each one survives a restart -- and those land in the stage's own ini files. 2026-12-17 it left
-- `Filter=studio:16` (グリーンアクセント) behind: every photo taken from that package afterwards came out grey, and
-- a package handed over in that state opens grey for the person who gets it. So the whole file is saved here and
-- written back at the end, byte for byte (and deleted again if it did not exist). Saving the file rather than each
-- setting covers whatever the walk touches, including settings added later that nobody remembers to restore.
local SETTINGS = {}
do
  local builds = path.join(pkg, "Saved/StreetSocial/Build")
  for _, name in ipairs(path.is_dir(builds) and path.list(builds) or {}) do
    if name:sub(-6) == ".stage" then
      local cfg = path.join(builds, name, "Windows/OpenKoikatsu/Saved/Config/Windows")
      for _, ini in ipairs({ "GameUserSettings.ini", "OKReaderUi.ini" }) do
        local full = path.join(cfg, ini)
        local f = io.open(full, "rb")
        SETTINGS[#SETTINGS + 1] = { path = full, before = f and f:read("a") or nil }
        if f then f:close() end
      end
    end
  end
end
local function restore_settings()
  for _, s in ipairs(SETTINGS) do
    if s.before then
      local f = io.open(s.path, "wb"); if f then f:write(s.before); f:close() end
    else
      os.remove(s.path)
    end
  end
end
local function settings_left_as_found()
  local wrong = {}
  for _, s in ipairs(SETTINGS) do
    local f = io.open(s.path, "rb"); local now = f and f:read("a") or nil; if f then f:close() end
    if now ~= s.before then
      wrong[#wrong + 1] = ("%s (%s)"):format(path.name(s.path),
        s.before == nil and "did not exist before this walk" or (now == nil and "deleted" or "changed"))
    end
  end
  return wrong
end

local pid = nil

-- The card the walk uses, chosen before the reader starts: reader_launch opens it and loads it in 3D, and every
-- reader_call that edits anything needs that (without it they all answer "Open character edit mode and load a 3D
-- character first" -- 2026-11-29, the first time this ran against a package that HAS a library).
local card = args.card ~= "" and args.card or PINNED_CARD
if not card:match("^%a:[/\\]") and not card:match("^[/\\]") then card = path.join(pkg, "Content/CharacterCards", card) end
card = path.abs(card)
local card_present = path.is_file(card)

-- The module's caller already builds the repeat-command; these keep the old two-value shape.
local function call(tool, payload)
  local out, repro = raw_call(tool, payload)
  return out, repro
end

local function exec(command) return call("ui_exec", { command = command }) end

-- The reader answers `ok ...` or `failed ...` on the first line of `output`.
local function console(command)
  local out, repro = exec(command)
  local text = out:match('"output"%s*:%s*"(.-)"') or out
  return text:gsub("\\r\\n", " "):gsub("\\n", " "), repro, out
end

-- The caption of one id, read out of the table the package ships for the language the reader is in. Pressing a
-- button by name is the only way into character edit mode (every reader_call that edits a card needs to be there
-- already, so none of them can be what opens it -- worth closing on the MCP side one day).
local function caption(id, lang)
  local section, key = id:match("^(.*)%.([^.]+)$")
  local file = path.join(pkg, "Content/IndependentResources/StreetSocialData/Localization", lang, "ui_text.toml")
  local f = io.open(file, "rb"); if not f then return nil end
  local text = f:read("a"); f:close()
  local here = nil
  for line in text:gmatch("[^\r\n]+") do
    local name = line:match("^%[([^%]]+)%]")
    if name then here = name
    elseif here == section then
      local k, v = line:match('^%s*([%w_]+)%s*=%s*"(.*)"%s*$')
      if k == key then return v end
    end
  end
  return nil
end

-- Wait until the reader is in character edit mode with a character loaded: cold opens take a while, and
-- reader_launch comes back as soon as the channels answer, long before any of that.
local function wait_for_edit_mode(seconds)
  for _ = 1, math.max(1, math.floor((seconds or 300) / 2)) do
    local out = call("reader_call", { action = "controls" })
    if not out:find("wrong_screen", 1, true) then return true end
    os.execute("ping -n 3 127.0.0.1 >nul")
  end
  return false
end

-- The last thing the reader put on the screen, taken from its own log (it writes every notice there).
local function last_notice()
  local dir = path.join(pkg, "Saved/Logs/CardReader")
  local newest, when = nil, 0
  for _, n in ipairs(path.is_dir(dir) and path.list(dir) or {}) do
    local full = path.join(dir, n)
    local at = path.mtime and path.mtime(full) or 0
    if n:match("%.log$") and at >= when then newest, when = full, at end
  end
  if not newest then return "" end
  local f = io.open(newest, "rb"); local text = f and f:read("a") or ""; if f then f:close() end
  local last = ""
  for line in text:gmatch("ok%.ReaderScreen notice: ([^\r\n]*)") do if line ~= "" then last = line end end
  return last
end

local function launch(extra, card_override)
  local payload = { root = pkg, lane = args.lane, timeout_s = 420 }
  if extra then payload.extra = extra end
  -- reader_launch with a card opens it AND loads it in 3D, which is what the original-card step wants: the
  -- refusal it is after happens at that open.
  local open_this = card_override or (card_present and card or nil)
  if open_this then payload.card = open_this; payload.card_directory = path.parent(open_this) end
  local out, repro = call("reader_launch", payload)
  return tonumber(out:match('"pid"%s*:%s*(%d+)')), out, repro
end

local function stop()
  if pid then call("reader_stop", { pid = pid }) end
  pid = nil
end

io.write(("package %s\n  reader driven with OK_ROOT + %s\n  resources: %s\n\n"):format(win(pkg), mcp,
  has_library and "base library present" or "none (program-only: card steps are skipped)"))

-- 1. It starts, and registers its channels under its own root.
step("starts and answers", function()
  swap_material_root()
  local good, found, out, repro = pcall(launch)
  restore_material_root()
  if not good then error(found, 0) end
  pid = found
  if not pid then return false, (out:gsub("%s+", " "):sub(1, 200)), repro end
  return true, "pid " .. pid
end)

if pid then
  -- 2. Each UI set reads the page definition it is supposed to read. A set whose pages did not make it into the
  --    package does not fail: it falls back to the built-in layout, which is exactly what this looks for.
  local sets = {}
  -- A package built before the UI sets existed answers "not a known command". That is a capability this build
  -- does not have, not a fault in the package, so it is said and skipped -- the same as a program-only package
  -- having no cards to open.
  local has_sets = true
  step("lists its UI sets", function()
    local text, repro = console("ok.ReaderUI list")
    if text:find("not a known command", 1, true) then
      has_sets = false
      return true, "skipped: this build has no UI sets (ok.ReaderUI is not a command in it)"
    end
    for name in text:gmatch("[-*]%s+([%w_]+)%s+%(") do sets[#sets + 1] = name end
    if #sets == 0 then return false, "ok.ReaderUI list named none: " .. text:sub(1, 160), repro end
    return true, table.concat(sets, ", ")
  end)
  if not has_sets then sets = {} end
  if #want_sets > 0 then sets = want_sets end

  step("reads a page definition, not builtin", function()
    local text, repro = console("ok.ReaderScreen pages")
    if text:find("builtin", 1, true) then
      return false, "fell back to the built-in layout -- the page file is not in the package: " .. text:sub(1, 160), repro
    end
    local file, pages = text:match("file%s+(%S+),"), text:match("(%d+)%s+pages")
    if not file then return false, text:sub(1, 160), repro end
    -- Inside a package the page count is HIGHER than in the checkout: installed mods add their own pages.
    return true, ("%s, %s pages"):format(path.name(file), pages or "?")
  end)

  local opened = false
  if has_library then
    step("opens an OK card", function()
      if not card_present then
        return false, "the pinned card " .. win(card) .. " is not in this package: the walk checks with that card (--card <png> names another, which needs its own PART_FLOORS entry)", ""
      end
      local out, repro = call("reader_call", { action = "state" })
      local has = out:match('"card"%s*:%s*"(.-)"') or ""
      if has == "" then return false, out:gsub("%s+", " "):sub(1, 200), repro end
      if path.name(has:gsub("\\\\", "/")) ~= path.name(card) then
        return false, ("the reader has %s, not %s"):format(has, path.name(card)), repro
      end
      -- Selected is not open: press 載入3D and wait for it, the way a person does.
      local lang = (console("ok.ReaderLang state"):match("lang=(%S+)")) or "zh-TW"
      local label = caption("reader.panel.load_3d", lang)
      if not label then return false, "no reader.panel.load_3d in the " .. lang .. " table", "" end
      local pressed, prepro = call("ui_press", { label = label })
      if not pressed:find('"ok"', 1, true) then return false, "could not press " .. label .. ": " .. pressed:sub(1, 160), prepro end
      if not wait_for_edit_mode(300) then
        -- The resources gate may have stopped it on purpose: this installation's base library is older than the
        -- program laid over it (Docs/PROGRAM_ONLY_UPDATE_PLAN.md section 2). That is the gate doing its job, not
        -- something this walk can fix, so it is said and skipped rather than reported as a reader fault.
        local blocked = last_notice()
        if blocked:find("擋下", 1, true) then
          return true, "skipped: the gate stopped it -- " .. blocked:gsub("%s+", " "):sub(1, 110)
        end
        return false, "pressed " .. label .. " but it never reached edit mode", prepro
      end
      opened = true
      return true, path.name(card)
    end)
    step("changes one piece of clothing", function()
      if not opened then return true, "skipped: no card is open" end
      local out, repro = call("reader_call", { action = "action", command = "clothing", clothing_kind = 0 })
      if out:find('"error"', 1, true) or out:find("^Error", 1, false) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
      local states = out:match('"clothing_states"%s*:%s*%[(.-)%]')
      return true, states and ("states " .. (states:gsub("%s+", ""))) or ""
    end)
    -- A part whose shared parent is not in the root the package draws with is dropped in a cooked build, with one
    -- log line and nothing on the screen; the checkout's editor draws it with its own graph instead. So only a
    -- package can show it, and only its log says it (package_smoke.no_part_left_out).
    step("draws every part (none left out)", function()
      if not opened then return true, "skipped: no card is open" end
      -- Wait for the rebuilds to stop before reading: the parts are built more than once and the early passes are
      -- short, so a log read the instant this step begins shows whichever pass is in flight (2026-12-17 called a
      -- package a regression over one of those, and the package it was compared against had the same pass in it).
      local logs, settled, settle_said = smoke.wait_for_builds_to_settle(function()
        return smoke.logs_since({ path.join(pkg, "Saved/Logs") }, walk_started)
      end, 5, 90)
      if not settled then
        return false, "cannot judge the part count: " .. settle_said .. " -- the card never settled, so whatever the log says now is a pass caught in flight"
      end
      local floor = min_parts or PART_FLOORS[(card:match("[^/\\]+$") or ""):lower()]
      if not floor then
        return false, "no part floor for " .. win(card) .. ": measure one run of this card and write its number into PART_FLOORS (Tools/tests/package_reader_smoke.lua)"
      end
      -- The floor is asked of the character on the screen, by asking the reader: the newest build in the log can be her
      -- next undress state, built hidden in the background (alice: 77, while she stands there with 82).
      -- parts_len is the session's part count, which is what the log line prints (drawn_parts_num is one less on alice).
      local out, repro = call("reader_call", { action = "state" })
      local shown = tonumber(out:match('"parts_len"%s*:%s*(%d+)'))
      if not shown then return false, "the reader did not say how many parts the character on the screen has: " .. out:gsub("%s+", " "):sub(1, 160), repro end
      local passed, said = smoke.no_part_left_out(logs, true, args.material_root ~= "" and args.material_root or nil, floor, shown)
      said = said .. " (" .. settle_said .. ")"
      if min_parts then said = said .. " -- floor from --min-parts: local debugging only, not an integration pass" end
      return passed, said
    end)

  end

  -- 3. Every set can be switched to, and the choice survives a restart. This is the one that was broken: the
  --    choice used to be written into GameUserSettings.ini, which the engine empties on every packaged start.
  for _, name in ipairs(sets) do
    local switched = step("switches to " .. name, function()
      local text, repro = console("ok.ReaderUI use " .. name)
      if not text:find("ok", 1, true) then return false, text:sub(1, 160), repro end
      local state = console("ok.ReaderUI state")
      local now = state:match("ui=(%S+)")
      if now ~= name then return false, ("asked for %s, got %s"):format(name, tostring(now)), repro end
      return true, ""
    end)
    if switched and not args.no_restart then
      step("  " .. name .. " survives a restart", function()
        stop()
        local found, out, repro = launch()
        pid = found
        if not pid then return false, (out:gsub("%s+", " "):sub(1, 200)), repro end
        local state, srepro = console("ok.ReaderUI state")
        local now, saved = state:match("ui=(%S+)"), state:match("saved=(%S+)")
        if now ~= name then
          return false, ("came back as %s (saved=%s) -- the choice was not kept"):format(tostring(now), tostring(saved)), srepro
        end
        return true, "saved=" .. tostring(saved)
      end)
    end
  end

  -- Back to the default set before anything else: the last one tried is legacy (the old UMG gallery), which has
  -- no DreamGUI screen at all, so the steps below would be asking a screen that is not there.
  if has_sets and sets[1] then console("ok.ReaderUI use " .. sets[1]) end

  -- 4. The text tables the package ships. A duplicate key inside one section makes the TOML unreadable, and then
  --    every word on the screen is its id (2026-11-28, reader.mods.accessory_slot). The checkout's own gate
  --    (Tools/tests/test_reader_text.lua) cannot run here: it reads Source/OpenKoikatsu.
  local langs = { "zh-TW", "zh-CN", "en" }
  step("ships one text table per language, each readable", function()
    local counts, trouble = {}, {}
    for _, lang in ipairs(langs) do
      local file = path.join(pkg, "Content/IndependentResources/StreetSocialData/Localization", lang, "ui_text.toml")
      local f = io.open(file, "rb")
      if not f then trouble[#trouble + 1] = lang .. ": no ui_text.toml"
      else
        local text = f:read("a"); f:close()
        local ids, section, twice = {}, nil, 0
        for line in text:gmatch("[^\r\n]+") do
          local name = line:match("^%[([^%]]+)%]")
          if name then section = name
          elseif section then
            local key = line:match("^%s*([%w_]+)%s*=")
            if key then
              local full = section .. "." .. key
              if ids[full] then twice = twice + 1; trouble[#trouble + 1] = lang .. ": " .. full .. " twice"
              else ids[full] = true end
            end
          end
        end
        local n = 0
        for id in pairs(ids) do if id:match("^reader%.") then n = n + 1 end end
        counts[lang] = n
      end
    end
    if #trouble > 0 then return false, table.concat(trouble, "; "), "" end
    for _, lang in ipairs(langs) do
      if counts[lang] ~= counts["zh-TW"] then
        return false, ("%s has %d reader.* ids, zh-TW has %d"):format(lang, counts[lang], counts["zh-TW"]), ""
      end
    end
    return true, ("%d reader.* ids in each of %s"):format(counts["zh-TW"], table.concat(langs, ", "))
  end)

  -- 5. Every language, switched in the package itself. A build without ok.ReaderLang says so and is skipped
  --    (the settings page's dropdown cannot be reached by name: the buttons on the way are translated too).
  local back_to = nil
  step("switches through every language", function()
    local state, repro = console("ok.ReaderLang state")
    if state:find("not a known command", 1, true) then
      return true, "skipped: this build has no ok.ReaderLang"
    end
    back_to = state:match("lang=(%S+)")
    local went = {}
    for _, lang in ipairs(langs) do
      local text, r2 = console("ok.ReaderLang use " .. lang)
      if not text:find("ok lang=" .. lang, 1, true) then return false, lang .. ": " .. text:sub(1, 160), r2 end
      -- "ok" is not enough: with the table gone the reader switches just the same and draws every word as its id
      -- (2026-11-29, found by moving en/ui_text.toml away -- this step said ok through it). So one caption from
      -- that language has to be on the screen afterwards.
      local want = caption("reader.panel.load_3d", lang)
      if not want then return false, lang .. ": switched, but the package has no table for it", r2 end
      local widgets = call("ui_widgets", {})
      if not widgets:find(want, 1, true) then
        return false, ("%s: switched, but %q is not on the screen -- the words did not follow"):format(lang, want), r2
      end
      went[#went + 1] = lang
    end
    if back_to then console("ok.ReaderLang use " .. back_to) end
    return true, table.concat(went, " -> ") .. (back_to and (" -> " .. back_to) or ""), repro
  end)

  -- 6. The reader says so in its own log when a word it asked for is not in the table. After the walk above
  --    (which has touched every page it opens, in every language it can), there must be none.
  step("asked for no id the tables lack", function()
    local dir = path.join(pkg, "Saved/Logs/CardReader")
    if not path.is_dir(dir) then return true, "skipped: no reader log folder in the package" end
    local newest, when = nil, 0
    for _, n in ipairs(path.list(dir)) do
      local full = path.join(dir, n)
      local at = path.mtime and path.mtime(full) or 0
      if n:match("%.log$") and at >= when then newest, when = full, at end
    end
    if not newest then return true, "skipped: no reader log yet" end
    local f = io.open(newest, "rb"); local text = f and f:read("a") or ""; if f then f:close() end
    local missing = {}
    for id in text:gmatch("table has no id ([%w%.%-]+)") do missing[#missing + 1] = id end
    if #missing > 0 then
      local seen, uniq = {}, {}
      for _, id in ipairs(missing) do if not seen[id] then seen[id] = true; uniq[#uniq + 1] = id end end
      return false, ("%d in %s: %s"):format(#missing, path.name(newest), table.concat(uniq, ", "):sub(1, 200)), ""
    end
    return true, path.name(newest)
  end)

  -- 6b. The reader's GPU page-fault fix is on (D3D12.OK.SwapBlocksBeforePoolRelease, an engine patch, turned on by
  --     Config/DefaultEngine.ini, which in a package sits inside the pak). The engine says the value in effect once,
  --     at its first descriptor-table build; absent means an engine without the patch, =0 means the ini line did not
  --     reach it. Either way the package ships the 2026-12 crash (Docs/ERROR_LOG.md, 讀卡器殘留 GPU PageFault).
  step("runs with the GPU page-fault fix on", function()
    local dir = path.join(pkg, "Saved/Logs/CardReader")
    local newest, when = nil, 0
    for _, n in ipairs(path.is_dir(dir) and path.list(dir) or {}) do
      local full = path.join(dir, n)
      local at = path.mtime and path.mtime(full) or 0
      if n:match("%.log$") and at >= when then newest, when = full, at end
    end
    if not newest then return false, "no reader log under " .. win(dir), "" end
    local f = io.open(newest, "rb"); local text = f and f:read("a") or ""; if f then f:close() end
    local v = text:match("SwapBlocksBeforePoolRelease=(%d) %(in effect")
    if v == "1" then return true, path.name(newest) end
    if v then return false, "SwapBlocksBeforePoolRelease=" .. v .. " in " .. path.name(newest) .. ": the DefaultEngine.ini line did not reach the engine", "" end
    return false, "no 'SwapBlocksBeforePoolRelease=... (in effect' line in " .. path.name(newest) .. ": an engine without the patch", ""
  end)

  -- 7. An ORIGINAL card (no okLc) in a package. A package has no game and no Content/IndependentResources/v1
  --    (the 4.8 GB split pack), and is not meant to: OK cards open from their own okLc plus base_v1, original
  --    cards do not open at all. So the refusal lands at the OPEN, long before any material or property apply,
  --    and the only thing that matters is that the reader SAYS why -- not a silent nothing, not a half-opened
  --    character reported as fine, and not a developer fragment with an empty path after it. It said exactly
  --    that until 2026-11-29: "game_root missing abdata: ", with nothing after the colon.
  --    A package ships no original card, so one has to be named; without it the step says it was skipped.
  step("says why an original card cannot be opened here", function()
    if path.is_dir(path.join(pkg, "Content/IndependentResources/v1")) then
      return true, "skipped: this package carries v1, so there is nothing to refuse"
    end
    if args.original_card == "" then
      return true, "skipped: no --original-card <png> (a package ships none)"
    end
    local original = path.abs(args.original_card)
    if not path.is_file(original) then return false, "no such file: " .. win(original), "" end

    -- Its own reader, opened on that card: reader_launch with a card loads it in 3D by itself.
    stop()
    local found, out, repro = launch(nil, original)
    pid = found
    if not pid then return false, (out:gsub("%s+", " "):sub(1, 200)), repro end

    -- What the person sees is the notice the screen puts up, which the reader also writes to its own log.
    local dir = path.join(pkg, "Saved/Logs/CardReader")
    local newest, when = nil, 0
    for _, n in ipairs(path.is_dir(dir) and path.list(dir) or {}) do
      local full = path.join(dir, n)
      local at = path.mtime and path.mtime(full) or 0
      if n:match("%.log$") and at >= when then newest, when = full, at end
    end
    if not newest then return false, "no reader log under " .. win(dir), repro end
    local lang = (console("ok.ReaderLang state"):match("lang=(%S+)")) or "zh-TW"
    local label = caption("reader.panel.load_3d", lang)
    if not label then return false, "no reader.panel.load_3d in the " .. lang .. " table", "" end
    call("ui_press", { label = label })
    local result, notice = nil, nil
    for _ = 1, 60 do
      local f = io.open(newest, "rb"); local text = f and f:read("a") or ""; if f then f:close() end
      result = text:match("OK load3d result ok=(%d[^\r\n]*)")
      for line in text:gmatch("ok%.ReaderScreen notice: ([^\r\n]*)") do notice = line end
      if result then break end
      os.execute("ping -n 2 127.0.0.1 >nul")
    end
    if not result then return false, "the reader never finished opening it (no load3d result in " .. path.name(newest) .. ")", repro end
    if result:match("^1") then
      return false, "it opened -- a package with no v1 and no game should not be able to open an original card", repro
    end
    notice = notice or ""
    -- Three ways of saying nothing, each one a real failure seen before: the fragment, an empty path after the
    -- colon, and a notice that does not name what is missing at all.
    if notice:find("game_root missing abdata", 1, true) then
      return false, "still the developer fragment: " .. notice:sub(1, 160), repro
    end
    if notice:match("abdata[：:]%s*$") then
      return false, "names a folder that is not there (nothing after the colon): " .. notice:sub(1, 160), repro
    end
    -- What it should say is in the package's own table, in whatever language the reader is in: the native side
    -- formats it from reader.extract.* (Tools/ok-extract/src/tr.rs). Compare against that rather than against a
    -- Chinese word, or this step passes only while the reader happens to be in Chinese.
    local lang = (console("ok.ReaderLang state"):match("lang=(%S+)")) or "zh-TW"
    local expected = caption("reader.extract.no_abdata_unset", lang)
    if expected then
      -- The first line of it, without the {where} the second half is filled with.
      local head = expected:match("^(.-)\\n") or expected
      if not notice:find(head:sub(1, 24), 1, true) then
        return false, ("%s: the screen does not say what the %s table says (%q): %s"):format(lang, lang, head:sub(1, 40), notice:sub(1, 160)), repro
      end
      return true, lang .. ": " .. notice:gsub("%s+", " "):sub(1, 110)
    end
    if not (notice:find("原作", 1, true) and notice:find("abdata", 1, true)) then
      return false, "did not say why: " .. (notice == "" and "(nothing on screen)" or notice:sub(1, 160)), repro
    end
    return true, notice:gsub("%s+", " "):sub(1, 120)
  end)

  -- 6. The 原作 screen filters (光影 › 畫面濾鏡). The reader resolves them through the base library, with
  --    ordinary file IO and not out of the pak: ok_studio_texture_png -> studio_items::texture_png -> gamefs
  --    REPLAY, so the bytes come from base_v1/sources.okidx (Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md I.17).
  --    Nothing fails loudly when that data is not staged: the rows simply are not there and the list looks like
  --    a reader that never had the feature. The count is the gate, and it calibrates itself -- the rows must be
  --    the three built-in ones plus exactly as many as the package's own studio_items.json declares, so nobody
  --    has to keep a number here in step with the library.
  --    What this does NOT cover: whether the chosen LUT reaches the picture. That half wants two shots and a
  --    diff; it is owed, and it is named in the plan document rather than half-done here.
  step("ships the 原作 screen filters", function()
    local lang = (console("ok.ReaderLang state"):match("lang=(%S+)")) or "zh-TW"
    -- Does this package even have the feature? A build older than 2026-12-08 has no group word in its table,
    -- and then "three rows" means "an older reader", not "the data is missing". Saying which is the point.
    if not caption("reader.light.filter_studio_group", lang) then
      return true, "skipped: this build predates the 原作 filter rows (no reader.light.filter_studio_group)"
    end
    local items = path.join(pkg, "Content/IndependentResources/base_v1/studio_items.json")
    local f = io.open(items, "rb")
    if not f then return false, "no base_v1/studio_items.json in this package", "" end
    local text = f:read("a"); f:close()
    local list = text:match('"filters"%s*:%s*%[(.-)%]')
    local declared = list and select(2, list:gsub('"no"%s*:', "")) or 0
    if declared == 0 then return false, "studio_items.json declares no filters", "" end
    -- The panel is on 設定／介面 › 光影, and both words are translated, so they come from the table.
    for _, id in ipairs({ "reader.page.settings", "reader.page.lighting" }) do
      local label = caption(id, lang)
      if not label then return false, "no " .. id .. " in the " .. lang .. " table", "" end
      local out, repro = call("ui_press", { label = label })
      if not out:find('"ok"', 1, true) then return false, "could not press " .. label .. ": " .. out:sub(1, 120), repro end
    end
    -- Decode rather than pattern-match: the lighting page has several combos, and "the choices nearest the
    -- key" is a rule that breaks the first time the page is reordered. (The CLI prints a line after the JSON,
    -- so the object ends at the last brace.)
    local widgets, repro = call("ui_widgets", {})
    local body = widgets:sub(1, (widgets:find("}[^}]*$")))
    local okj, decoded = pcall(json.decode, body)
    if not okj or type(decoded) ~= "table" then return false, "could not read ui_widgets: " .. widgets:sub(1, 160), repro end
    local combo
    for _, c in ipairs(decoded.controls or {}) do if c.key == "OKGalleryWidget/LightingFilterCombo" then combo = c end end
    if not combo then return false, "no LightingFilterCombo on the lighting page", repro end
    local rows = #(combo.choices or {})
    -- One expression for the expected number, used by both the test and its message: writing it twice is how
    -- a reverse arm ends up printing "has 20, should have 20" (which is what the first version of arm 1 did).
    local want = 3 + declared
    if rows ~= want then
      return false, ("the filter list has %d rows; studio_items.json declares %d filters, so it should have %d")
        :format(rows, declared, want), repro
    end
    -- And one of them can actually be chosen: read the control back, and no dropped-key line. The last row,
    -- because the three built-in ones are first and a package with the data has at least one after them.
    local last = combo.choices[rows]
    local set, srepro = call("ui_set", { key = "OKGalleryWidget/LightingFilterCombo", value = last })
    local now = set:match('"value"%s*:%s*"(.-)"')
    if now ~= last then return false, ("asked for %s, the control reads %s"):format(last, tostring(now)), srepro end
    local state = call("reader_call", { action = "state" })
    local status = state:match('"filter_status"%s*:%s*"(.-)"') or ""
    if status ~= "" then return false, "it dropped the key: " .. status, "" end
    return true, ("%d rows (3 + %d); picked %s"):format(rows, declared, last)
  end)

  step("takes a screenshot", function()
    local out, repro = call("ui_screenshot", {})
    local shot = out:match("(%S+%.png)")
    if not shot then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    return true, shot
  end)

  step("stops", function()
    local out, repro = call("reader_stop", { pid = pid })
    pid = nil
    if not out:find('"stopped"', 1, true) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    return true, ""
  end)
end

stop()

-- The reader writes its settings as it goes and again on the way out, so this runs after it has stopped.
-- Reverse-tested 2026-12-17: with this line removed the step below goes FAIL and names both ini files.
restore_settings()
step("leaves the reader's settings as it found them", function()
  if #SETTINGS == 0 then return true, "skipped: no stage settings to keep (nothing was there to change)" end
  local wrong = settings_left_as_found()
  if #wrong > 0 then
    return false, "this walk changed settings the package keeps and they are still changed: "
      .. table.concat(wrong, ", ") .. " -- a package handed over like this opens in whatever state the test left"
  end
  return true, ("%d settings file(s) back to what they were"):format(#SETTINGS)
end)

smoke.finish()
