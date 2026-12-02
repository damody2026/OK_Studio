-- OK cards in bulk: convert original KKS cards, check them, time them, install them. See Docs/OK_BASE_LIBRARY_PLAN.md
-- (「OK 卡只靠自己開卡」與「批次轉換」).
--
--   Tools\lua\lua.exe Tools\ok_cards.lua convert <card list> <out dir> [--zipmods DIR] [--workers N]
--     ok-extract --oklib cards: worker processes each set up the library once, then convert their share (one pass per
--     card, okstrict.rs). Zipmods come from DIR only (default D:/KoikatuSunshine/mods), never from a game.
--   Tools\lua\lua.exe Tools\ok_cards.lua verify <card dir|list> [--jobs N] [--report FILE] [--sample N]
--     Every card in a new process with an empty temporary folder and no disk cache: every outfit must open strictly
--     (okLc/okLt and shared resources only). A gap is a conversion bug. Do not run conversions meanwhile. Also lists the
--     outfits that name items nothing provides (outfit_gaps.rs: severe or minor); those do not fail it.
--     A card converted without parts (its okAb chunk: zipmods the converting machine did not find) fails as ABSENT and
--     names those zipmods, although it opens: the parts never show (bald, half dressed). Search the whole machine for
--     the file names before taking them as missing (2026-11-27); --allow-absent 1 lets such cards pass.
--   Tools\lua\lua.exe Tools\ok_cards.lua selftest
--     Checks the okAb reading verify relies on, on cards made in memory.
--     --sample N takes every Nth card: the quick check to run after touching anything the open asks of the mods tree.
--   Tools\lua\lua.exe Tools\ok_cards.lua reseal <card dir|list> [--jobs N] [--report FILE] [--dry-run 1]
--     Strict-opens every card and re-seals in place the ones that do not open (library data copied in; okId, voice
--     and preview kept), then opens them again. It copies in the base library data the card is missing; it does NOT
--     record okLt again. Sealing runs with X:/NoGame and carries the index and records only, so an unanswered okLt
--     question (`the OK card has N unanswered question(s) its open needs`) survives it untouched -- that one is what
--     `remake` below is for, and reaching for reseal first wastes a pass (Docs/ERROR_LOG.md 2026-12-01).
--     --dry-run only lists them.
--   Tools\lua\lua.exe Tools\ok_cards.lua remake <card dir|list> [--game DIR] [--jobs N] [--report FILE] [--dry-run 1]
--     The repair sealing cannot do: a card made again from its own card data and the game's mods, keeping its okId.
--     For an answer the card never recorded that the base library cannot give either (a catalog row only a machine
--     with that zipmod knows). Needs the game. Only cards failing a strict open are touched, and one is written over
--     only when the new card strict-opens and kept its identity.
--   Tools\lua\lua.exe Tools\ok_cards.lua cold <card dir|list> [--report FILE]
--     Outfit 0 opened once per card in a new process (empty temporary folder, no cache), one card at a time: the cold
--     read. Take both machine-wide slots first (C:\portable\OpenKoikatsu\Saved\UnrealSlots\slot1 and slot2, owner.txt
--     saying 量測 and when it ends) and give them back right after; keep a measurement under 30 minutes.
--   Tools\lua\lua.exe Tools\ok_cards.lua install <card list> <OK card dir> <crowd dir>
--     The listed cards' OK cards become <crowd dir>/C000.png.. in list order (old C###.png past them removed);
--     sources.tsv and selection.json are rewritten. Only after verify passed for all of them.
--   Tools\lua\lua.exe Tools\ok_cards.lua install-named <OK card dir> <dest dir>
--     Each OK card replaces the card of the same name in <dest dir> (StreetHeroines, Demo).
--   Both installs keep the voice (okVo) of the card they replace when the new card has none.
--
-- --exe picks ok-extract.exe (default the release build); the bench (ok-card-open-bench.exe) is taken beside it.
-- --lib picks the base library (default this tree's Content/IndependentResources/base_v1).
local ok = require "ok"
local fs = require "okfs"
local path, proc = ok.path, ok.proc
local voice = require "ok_card_voice"
local absent = require "ok_card_absent"
local identity = require "ok_card_identity"

local root = path.parent(path.parent(path.abs(arg[0])))
local lib = path.join(root, "Content/IndependentResources/base_v1")
local cmd = arg[1]
local opts, pos = { exe = path.join(root, "Tools/ok-extract/target/release/ok-extract.exe"), zipmods = (ok.game_root(true) ~= "" and ok.game_root(true) .. "/mods" or "") }, {}
local i = 2
while i <= #arg do
  local a = arg[i]
  if a:sub(1, 2) == "--" then opts[a:sub(3)] = arg[i + 1]; i = i + 2 else pos[#pos + 1] = a; i = i + 1 end
end
-- --lib <base library>: another copy than this tree's base_v1 (a refresh tried on a scratch copy first).
if opts.lib then lib = path.abs(opts.lib) end
local bench = path.join(path.parent(opts.exe), "ok-card-open-bench.exe")

local function cards_of(input)
  if path.is_dir(input) then return path.glob(input, "*.png") end
  local out = {}
  for line in io.lines(input) do if line:match("%S") then out[#out + 1] = line end end
  return out
end

-- A new process for `args` with its own empty temporary folder and no disk cache; returns a handle to poll.
local function start(args, out)
  local tmp = path.temp("")
  path.remove(tmp, true)
  path.mkdir(tmp, true)
  local saved = {}
  for k, v in pairs({ TMP = tmp, TEMP = tmp, OK_LIBRARY_CACHE = false, OK_NOCACHE = "1" }) do saved[k] = fs.getenv(k) or false; fs.setenv(k, v or nil) end
  local p = proc.popen(args, { stdout = out, stderr = "NUL", hide = true })
  for k, v in pairs(saved) do fs.setenv(k, v or nil) end
  return { p = p, tmp = tmp, out = out }
end
local function finish(job)
  job.p:wait()
  local text = path.is_file(job.out) and path.read_text(job.out) or ""
  path.remove(job.out, true)
  path.rmtree(job.tmp)
  return text
end

-- Runs `make(card)` for every card, `jobs` at a time; `done(card, text)` gets each one's output.
local function each(cards, jobs, make, done)
  local running, next_card = {}, 1
  while next_card <= #cards or #running > 0 do
    while #running < jobs and next_card <= #cards do
      local card = cards[next_card]; next_card = next_card + 1
      running[#running + 1] = { card = card, job = start(make(card), path.temp(".out")) }
    end
    local finished = false
    for k = #running, 1, -1 do
      if running[k].job.p:poll() ~= nil then
        local r = table.remove(running, k)
        done(r.card, finish(r.job)); finished = true
      end
    end
    if not finished then fs.sleep(0.2) end
  end
end

local function report(file, header, rows)
  if not file then return end
  path.write_text(file, header .. "\n" .. table.concat(rows, "\n") .. "\n")
end

if cmd == "convert" and pos[2] then
  local function run(list, workers)
    local res = proc.run({ opts.exe, opts.zipmods, "--oklib", "cards", lib, list, pos[2] },
      { stdout_only = true, env = { OK_CARDS_WORKERS = workers or false, OK_LIBRARY_CACHE = false, OK_NOCACHE = "1" } })
    io.write(res.stdout or ""); io.stdout:flush()
    local failed, seen = {}, {}
    for card in (res.stdout or ""):gmatch("OKCARDS error\t([^\t\n]+)\t") do
      if not seen[card] then seen[card] = true; failed[#failed + 1] = card end
    end
    return res.ok, failed
  end
  local ok_run, failed = run(pos[1], opts.workers)
  -- A card that failed in the batch gets one more try alone in a new process (C032 failed once in a 12-worker batch
  -- with reads of unrelated zipmods counted as its own, and converted fine alone; see ERROR_LOG). Still failing: failed.
  if #failed > 0 then
    local retry = path.temp(".txt")
    path.write_text(retry, table.concat(failed, "\n") .. "\n")
    print(("convert: retrying %d failed card(s) alone"):format(#failed))
    ok_run, failed = run(retry, "1")
    path.remove(retry, true)
  end
  os.exit(ok_run and #failed == 0 and 0 or 1)
elseif cmd == "verify" and pos[1] then
  local cards, rows, failed = cards_of(pos[1]), {}, 0
  local jobs = tonumber(opts.jobs) or 8
  -- --sample N: every Nth card (the first one always), so the check after touching the open path costs a minute
  -- instead of the whole local library. Deterministic, never random: the same cards every run, so a pass means the
  -- same thing twice. A release still runs it without --sample (2026-11-19: a changed question key broke every OK
  -- card that names a mod and nobody noticed, because nothing cheap enough had been run, see Docs/ERROR_LOG.md).
  local sample = tonumber(opts.sample)
  if sample and sample > 1 then
    local picked = {}
    for i = 1, #cards, sample do picked[#picked + 1] = cards[i] end
    print(("verify: --sample %d, %d of %d cards"):format(sample, #picked, #cards))
    cards = picked
  end
  each(cards, jobs, function(card) return { opts.exe, "X:/NoGame", "--oklib", "strict-check", lib, card } end, function(card, text)
    local line = text:match("OKSTRICT [^\n]*") or ("OKSTRICT error\t" .. card .. "\tno result")
    local passed = line:find("^OKSTRICT ok") ~= nil
    -- A card converted without parts (okAb) opens strictly, since its strict open accepts exactly those gaps, but
    -- the parts never show (2026-11-27: fourteen bald scene cards passed verify). It fails here and names the zipmods:
    -- search the whole machine for those file names before calling them missing, then convert again.
    -- --allow-absent 1 lets them pass (a card knowingly made without a zipmod nobody has).
    local gone = passed and absent.of(path.read_bytes(card) or "") or nil
    if gone and opts["allow-absent"] ~= "1" then
      failed = failed + 1
      rows[#rows + 1] = "ABSENT\t" .. path.name(card) .. "\t" .. absent.describe(gone)
    else
      if not passed then failed = failed + 1 end
      rows[#rows + 1] = (passed and "ok\t" or "FAIL\t") .. path.name(card) .. "\t" .. (passed and (gone and absent.describe(gone) or "") or line:gsub("\t", " "):sub(1, 4000))
    end
    print(rows[#rows]:sub(1, 300)); io.stdout:flush()
  end)
  table.sort(rows)
  -- What an outfit names and nothing provides: it opens all the same, so it is reported and fails nothing.
  local lacking, severe = 0, 0
  each(cards, jobs, function(card) return { opts.exe, "X:/NoGame", "--oklib", "outfit-gaps", lib, card } end, function(card, text)
    for kind, line in text:gmatch("OKGAPS (%a+)\t([^\r\n]*)") do
      if kind ~= "ok" then
        lacking = lacking + 1
        if kind == "severe" then severe = severe + 1 end
        rows[#rows + 1] = kind .. "\t" .. path.name(card) .. "\t" .. line:gsub("^[^\t]*\t", "")
        print(rows[#rows]:sub(1, 300)); io.stdout:flush()
      end
    end
  end)
  table.sort(rows)
  report(opts.report, "result\tcard\tgaps", rows)
  print(("verify: %d cards, %d failed, %d outfits lack items (%d severe)"):format(#cards, failed, lacking, severe))
  os.exit(failed == 0 and 0 or 1)
elseif cmd == "reseal" and pos[1] then
  -- The repair for a card older than the code: the questions an open asks are not fixed for all time (a new
  -- MaterialEditor shader family, a part a later version reads), and a card only answers (okLt) what the binary that
  -- made it asked. A question it never recorded is a gap and the card does not open -- demo_C050, made 2026-10-29,
  -- lost `me-shader xukmi/eyewplustess` and failed in the 2026-11-18 package acceptance.
  -- Sealing records the answers again and copies in whatever the library lacks; it needs no game, no zipmods and no
  -- original card, and keeps the rest of the PNG (okId, the voice okVo, the preview). Only cards that fail a strict
  -- open are written: a card that opens is left exactly as it is.
  local cards = cards_of(pos[1])
  local jobs = tonumber(opts.jobs) or 4
  local function strict(card) return { opts.exe, "X:/NoGame", "--oklib", "strict-check", lib, card } end
  local broken, rows = {}, {}
  each(cards, jobs, strict, function(card, text)
    if not (text:match("OKSTRICT ok") ) then
      broken[#broken + 1] = card
      rows[#rows + 1] = "stale\t" .. path.name(card) .. "\t" .. ((text:match("OKSTRICT [^\n]*") or "no result"):gsub("\t", " "):sub(1, 2000))
      print(rows[#rows]:sub(1, 300)); io.stdout:flush()
    end
  end)
  print(("reseal: %d of %d card(s) do not open"):format(#broken, #cards))
  if opts["dry-run"] then report(opts.report, "result\tcard\tdetail", rows); os.exit(0) end
  local sealed, still = 0, 0
  -- One card per process (sealing opens every outfit twice); sequential, because each seal takes the whole machine.
  each(broken, 1, function(card) return { opts.exe, "X:/NoGame", "--oklib", "seal", lib, card } end, function(card, text)
    local line = text:match("OKSEAL [^\n]*") or "no result"
    rows[#rows + 1] = "seal\t" .. path.name(card) .. "\t" .. line:gsub("\t", " "):sub(1, 2000)
    print(rows[#rows]:sub(1, 300)); io.stdout:flush()
  end)
  each(broken, jobs, strict, function(card, text)
    local passed = text:match("OKSTRICT ok") ~= nil
    if passed then sealed = sealed + 1 else still = still + 1 end
    rows[#rows + 1] = (passed and "fixed\t" or "FAIL\t") .. path.name(card) .. "\t" .. ((text:match("OKSTRICT [^\n]*") or "no result"):gsub("\t", " "):sub(1, 2000))
    print(rows[#rows]:sub(1, 300)); io.stdout:flush()
  end)
  table.sort(rows)
  report(opts.report, "result\tcard\tdetail", rows)
  print(("reseal: %d card(s) sealed and opening, %d still failing"):format(sealed, still))
  os.exit(still == 0 and 0 or 1)
elseif cmd == "remake" and pos[1] then
  -- The repair sealing cannot do. Sealing runs with `X:/NoGame` and copies in library data; it records no answers.
  -- So an answer the card never recorded and the library cannot give either stays a gap for ever -- `okLt cat 105 343`
  -- on twelve of the hundred crowd cards (2026-12-01): a catalog row only a machine with that zipmod installed knows.
  -- Here the card is made again from its own card data and the game's mods (`oklib::remake_ok_card`), which carries
  -- over the `okId` it already had (`keep_identity`). That id is the heroine: her name, her saves and her voice all
  -- hang off it, so a new identity is a different girl and the card is then left alone.
  -- Only cards that fail a strict open are made again, and one is written over only when the new card strict-opens
  -- as well: a working old card is never replaced by a failing new one.
  local cards = cards_of(pos[1])
  local jobs = tonumber(opts.jobs) or 4
  local game = opts.game or ok.game_root(true)
  assert(game ~= "" and path.is_dir(game), "the game is what answers what the card never recorded: --game <game root>")
  local work = opts.work or path.join(root, "Saved/Reports/okcard-remake")
  path.mkdir(work, true)
  local function strict(card) return { opts.exe, "X:/NoGame", "--oklib", "strict-check", lib, card } end
  local broken, rows = {}, {}
  each(cards, jobs, strict, function(card, text)
    if not text:match("OKSTRICT ok") then
      broken[#broken + 1] = card
      rows[#rows + 1] = "stale\t" .. path.name(card) .. "\t" .. ((text:match("OKSTRICT [^\n]*") or "no result"):gsub("\t", " "):sub(1, 2000))
      print(rows[#rows]:sub(1, 300)); io.stdout:flush()
    end
  end)
  print(("remake: %d of %d card(s) do not open"):format(#broken, #cards))
  if opts["dry-run"] then report(opts.report, "result\tcard\tdetail", rows); os.exit(0) end
  local fixed = 0
  -- One card per process, sequential: a conversion takes the whole machine.
  each(broken, 1, function(card) return { opts.exe, game, "--oklib", "card", lib, card, path.join(work, path.name(card)) } end,
    function(card, text)
      local made = path.join(work, path.name(card))
      rows[#rows + 1] = "made\t" .. path.name(card) .. "\t" ..
        ((text:match("OKCARD [^\n]*parts=[^\n]*") or text:match("OKCARD error[^\n]*") or "no result"):gsub("\t", " "):sub(1, 2000))
      print(rows[#rows]:sub(1, 300)); io.stdout:flush()
      if not path.is_file(made) then return end
      local before = identity.of(path.read_bytes(card) or "")
      local after = identity.of(path.read_bytes(made) or "")
      if before and before ~= after then
        rows[#rows + 1] = ("FAIL\t%s\tokId changed %s -> %s, not written"):format(path.name(card), before, tostring(after))
        print(rows[#rows]); io.stdout:flush()
        return
      end
      local check = proc.run({ opts.exe, "X:/NoGame", "--oklib", "strict-check", lib, made }, { stdout_only = true })
      local res = ((check.stdout or ""):match("OKSTRICT [^\n]*") or "no result"):gsub("\t", " ")
      if not res:match("^OKSTRICT ok") then
        rows[#rows + 1] = "FAIL\t" .. path.name(card) .. "\tthe card made again does not open either, kept the old one: " .. res:sub(1, 1500)
        print(rows[#rows]:sub(1, 300)); io.stdout:flush()
        return
      end
      path.write_bytes(card, voice.keep(path.read_bytes(made), card), { atomic = true })
      fixed = fixed + 1
      rows[#rows + 1] = "fixed\t" .. path.name(card) .. "\tokId " .. (before or "(none)")
      print(rows[#rows]:sub(1, 300)); io.stdout:flush()
    end)
  table.sort(rows)
  report(opts.report, "result\tcard\tdetail", rows)
  print(("remake: %d of %d card(s) made again and opening"):format(fixed, #broken))
  os.exit(fixed == #broken and 0 or 1)
elseif cmd == "cold" and pos[1] then
  local cards, rows, times = cards_of(pos[1]), {}, {}
  each(cards, 1, function(card) return { bench, "--sequence", lib, card .. "@0" } end, function(card, text)
    local s = tonumber(text:match('"seconds":%s*([%d.]+)'))
    rows[#rows + 1] = ("%s\t%s"):format(s and ("%.2f"):format(s) or "error", path.name(card))
    if s then times[#times + 1] = s end
    print(rows[#rows]); io.stdout:flush()
  end)
  table.sort(times)
  local sum = 0; for _, t in ipairs(times) do sum = sum + t end
  local mean = #times > 0 and sum / #times or 0
  print(("cold: %d cards, mean %.2fs, median %.2fs, max %.2fs, over 3s %d"):format(#times, mean, times[math.max(1, #times // 2 + 1)] or 0,
    times[#times] or 0, (function() local n = 0; for _, t in ipairs(times) do if t > 3 then n = n + 1 end end; return n end)()))
  report(opts.report, "seconds\tcard", rows)
elseif cmd == "install" and pos[3] then
  local list, okdir, dest = pos[1], pos[2], pos[3]
  local rows, cards = { "card\tsource" }, {}
  for _, card in ipairs(cards_of(list)) do
    local made = path.join(okdir, path.name(card))
    assert(path.is_file(made), "missing " .. made)
    local name = ("C%03d.png"):format(#cards)
    path.write_bytes(path.join(dest, name), voice.keep(path.read_bytes(made), path.join(dest, name)), { atomic = true })
    cards[#cards + 1] = path.abs(path.join(dest, name)):gsub("/", "\\")
    rows[#rows + 1] = name .. "\t" .. card
  end
  local removed = 0
  for _, name in ipairs(path.list(dest)) do
    local n = tonumber(name:match("^C(%d%d%d)%.png$") or "")
    if n and n >= #cards then path.remove(path.join(dest, name)); removed = removed + 1 end
  end
  path.write_bytes(path.join(dest, "sources.tsv"), table.concat(rows, "\n") .. "\n")
  local selection = path.join(dest, "selection.json")
  if path.is_file(selection) then
    local s = ok.read_json(selection)
    s.cards = cards
    ok.write_json(selection, s, { indent = 2 })
  end
  print(("installed %d OK cards in %s, removed %d old"):format(#cards, dest, removed))
elseif cmd == "install-named" and pos[2] then
  local okdir, dest, n = pos[1], pos[2], 0
  for _, made in ipairs(path.glob(okdir, "*.png")) do
    local target = path.join(dest, path.name(made))
    path.write_bytes(target, voice.keep(path.read_bytes(made), target), { atomic = true })
    n = n + 1
  end
  print(("installed %d OK cards in %s"):format(n, dest))
elseif cmd == "selftest" then
  -- The okAb reading verify fails cards by, on PNGs made in memory (no card files, no ok-extract).
  local function chunk(kind, data) return string.pack(">I4", #data) .. kind .. data .. "\0\0\0\0" end
  local function card(chunks) return "\137PNG\r\n\26\n" .. chunk("IHDR", ("\0"):rep(13)) .. table.concat(chunks) .. chunk("IEND", "") .. "card data okAb after IEND" end
  local gaps = "GAMEFS zip-entry mods/kksimportedmods/makise/m/mod/[makise]zzz-ling.zipmod|abdata/chara/[makise]zzz-ling.unity3d\n" ..
    "GAMEFS zip-entry mods/kksimportedmods/makise/m/mod/[makise]zzz-ling.zipmod|abdata/chara/[makise]zzz-ling_short.unity3d\n" ..
    "GAMEFS zip-entry mods/sideloader modpack/xne/[xne]swimset01.zipmod|abdata/chara/xne/xne_co_bot_spats_s.unity3d\n" ..
    "GAMEFS some gap naming no zipmod"
  local failures = 0
  local function check(what, cond) if not cond then failures = failures + 1; print("FAIL " .. what) else print("ok   " .. what) end end
  local bald = absent.of(card({ chunk("okLb", "{}"), chunk("okLc", "pack mentioning okAb"), chunk("okAb", gaps), chunk("okId", ("a"):rep(64)) }))
  check("a card with okAb is absent", bald ~= nil)
  check("four parts", bald and bald.parts == 4)
  check("grouped by zipmod file name", bald and bald.zipmods["[makise]zzz-ling.zipmod"] == 2 and bald.zipmods["[xne]swimset01.zipmod"] == 1)
  check("a gap naming no zipmod counts under ?", bald and bald.zipmods["?"] == 1)
  check("described with counts", bald and absent.describe(bald):find("4 part(s) from 3 zipmod(s)", 1, true) ~= nil)
  check("a sealed card without okAb is not absent (okAb text inside its pack or after IEND does not count)",
    absent.of(card({ chunk("okLb", "{}"), chunk("okLc", "okAb inside the pack") })) == nil)
  check("an empty okAb is not absent", absent.of(card({ chunk("okAb", "") })) == nil)
  print(failures == 0 and "selftest: ok" or ("selftest: %d failed"):format(failures))
  os.exit(failures == 0 and 0 or 1)
else
  io.stderr:write("usage: ok_cards.lua convert|verify|selftest|reseal|remake|cold|install|install-named ... (see the top of this file)\n")
  os.exit(2)
end
