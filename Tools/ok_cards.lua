-- OK cards in bulk: convert original KKS cards, check them, time them, install them. See Docs/OK_BASE_LIBRARY_PLAN.md
-- (「OK 卡只靠自己開卡」與「批次轉換」).
--
--   Tools\lua\lua.exe Tools\ok_cards.lua convert <card list> <out dir> [--zipmods DIR] [--workers N]
--     ok-extract --oklib cards: worker processes each set up the library once, then convert their share (one pass per
--     card, okstrict.rs). Zipmods come from DIR only (default D:/KoikatuSunshine/mods), never from a game.
--   Tools\lua\lua.exe Tools\ok_cards.lua verify <card dir|list> [--jobs N] [--report FILE] [--sample N]
--     [--allow-absent 1] [--allow-gaps 1]
--     Exit codes: 0 nothing missing at either layer; 1 a card does not open, or an instrument is absent;
--     2 every card opens but an outfit names items nothing provides (catalogue layer -- NOT the same layer as
--     `okAb`, and since 2026-12-16 no longer an exit 0; --allow-gaps 1 takes the 0 back).
--     [--stderr-log FILE] [--stderr-lines N] [--stderr-grep TEXT | --stderr-regex PATTERN]
--     [--stderr-prefix TEXT[,TEXT...]]
--     Keeps the `ok-extract:` lines the children print, per card and per phase, in --stderr-log (default
--     Saved/Logs/ok_cards_verify_stderr.log, or FILE.stderr.log beside --report). --stderr-grep (plain substring;
--     --stderr-regex for a Lua pattern) picks the lines being looked for -- plain is the default because `-` is a
--     lazy quantifier in Lua patterns, and `--stderr-grep "ok-extract: "` as a pattern matched 0 of 14935 lines
--     while looking exactly like absence. --stderr-lines caps how many are listed PER CARD (default 20) and the
--     rest are counted in that card's own section. The summary distinguishes three states that used to look
--     alike: nothing captured at all (what this runner did until 2026-12-07, stderr to NUL), captured but none
--     matched (a zero WITH its denominator), and matched. One card prints thousands of lines, so without a
--     pattern the quota leaves out the very line somebody came for -- say what you are looking for.
--     WHICH lines are captured at all is a white-list of prefixes, `ok-extract:` plus any --stderr-prefix,
--     and the summary prints how many non-empty stderr lines carried none of them: a needle spelled
--     otherwise cannot be found here however the grep is written, and until 2026-12-08 the summary's own
--     denominator ("N of N captured ok-extract lines") could not say so -- `OKTEXSET-WRITE` counted 0 over
--     101 cards and was read as "that write never happens".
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
-- The catalogue layer `okAb` does not cover: what an outfit names and nothing provides (see ok_card_gaps.lua).
local gaps = require "ok_card_gaps"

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
  -- **A single card is not a list.** Handed `.../C050.png`, the loop below read the PNG's own bytes as card paths
  -- and the run then reported three FAILs with mojibake names and real-looking `OKSTRICT error` text -- a wrong
  -- usage that produces a plausible failure report rather than an error (2026-12-18). One card goes in a list file.
  if input:lower():match("%.png$") then
    error(("%s is one card, and this takes a folder or a list file. For a single card, write its path into a " ..
      "file and pass that: Tools\\lua\\lua.exe Tools\\ok_cards.lua verify <list.txt>"):format(input), 0)
  end
  local out = {}
  for line in io.lines(input) do if line:match("%S") then out[#out + 1] = line end end
  return out
end

-- A new process for `args` with its own empty temporary folder and no disk cache; returns a handle to poll.
-- `err` is a file for the child's stderr. Before 2026-12-07 this was always "NUL", and that discarded every
-- `ok-extract:` diagnostic: a search of this runner's output for one of those lines then returned 0 whether the
-- card printed nothing or the runner threw it away, and the 0 read as the card's silence (three times in one day
-- -- `OKMODS unanswered`, the empty-ME-shader-list row, the hair-shader predicate).
local function start(args, out, err)
  local tmp = path.temp("")
  path.remove(tmp, true)
  path.mkdir(tmp, true)
  local saved = {}
  for k, v in pairs({ TMP = tmp, TEMP = tmp, OK_LIBRARY_CACHE = false, OK_NOCACHE = "1" }) do saved[k] = fs.getenv(k) or false; fs.setenv(k, v or nil) end
  local p = proc.popen(args, { stdout = out, stderr = err or "NUL", hide = true })
  for k, v in pairs(saved) do fs.setenv(k, v or nil) end
  return { p = p, tmp = tmp, out = out, err = err }
end
local function finish(job)
  job.p:wait()
  local text = path.is_file(job.out) and path.read_text(job.out) or ""
  local errtext = job.err and path.is_file(job.err) and path.read_text(job.err) or ""
  path.remove(job.out, true)
  if job.err then path.remove(job.err, true) end
  path.rmtree(job.tmp)
  return text, errtext
end

-- Runs `make(card)` for every card, `jobs` at a time; `done(card, text, errtext)` gets each one's output.
-- `errtext` is the empty string unless `keep_stderr` is true (a caller that does not ask still pays nothing).
local function each(cards, jobs, make, done, keep_stderr)
  local running, next_card = {}, 1
  while next_card <= #cards or #running > 0 do
    while #running < jobs and next_card <= #cards do
      local card = cards[next_card]; next_card = next_card + 1
      running[#running + 1] = { card = card, job = start(make(card), path.temp(".out"), keep_stderr and path.temp(".err") or nil) }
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
  path.mkdir(path.parent(file), true)
  path.write_text(file, header .. "\n" .. table.concat(rows, "\n") .. "\n")
end

-- **An output path that cannot be written has to fail BEFORE the cards run.** `--report` was written in
-- `verify`'s last lines, so a parent directory that did not exist threw there -- after all 101 cards had
-- opened -- and took the pass with it, the stderr log (written two lines later) included: twenty minutes
-- of measurement for a missing `mkdir`, and the failure arrives where it cannot be acted on (2026-12-07).
-- Checked here, before any command dispatches, and `report` creates the directory as well so the default
-- paths under `Saved/Logs` work in a fresh checkout.
local function ensure_writable(file, what)
  if not file then return end
  local made, err = pcall(path.mkdir, path.parent(file), true)
  if not made then
    io.stderr:write(("ok_cards: %s %s -- its directory cannot be made: %s\n"):format(what, file, tostring(err)))
    os.exit(2)
  end
  local handle = io.open(file, "ab")
  if not handle then
    io.stderr:write(("ok_cards: %s %s cannot be opened for writing (checked before the run, not after it)\n")
      :format(what, file))
    os.exit(2)
  end
  handle:close()
end
ensure_writable(opts.report, "--report")
ensure_writable(opts["stderr-log"], "--stderr-log")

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
  -- Every `ok-extract:` line the children print, attributed to the card and the phase it came from, so a search
  -- for one of them has a card to point at and a zero has a denominator. The quota is PER CARD: a process-wide cap
  -- makes every card after the first look exactly like "nothing more to report" (the OKMODS rule in AGENTS.md),
  -- and where it bites, the count of what was left out is printed in that card's own section.
  -- A card prints thousands of these lines, so a bare 20-per-card quota would leave the one line somebody is
  -- looking for among the unshown ones -- and "not in the file" would again be unreadable. --stderr-grep narrows
  -- to the lines being looked for FIRST and the quota applies to those, so a zero comes with its denominator:
  -- "0 of 27748 captured lines matched" is a reading; "not found" on its own never was.
  local diag = { sections = {}, lines = 0, matched = 0, parts = 0, scanned = 0, suppressed = 0, outside = 0 }
  local per_card = tonumber(opts["stderr-lines"]) or 20
  -- --stderr-grep is a PLAIN substring, --stderr-regex a Lua pattern. The split is not taste: the first version
  -- of this took a pattern, and `--stderr-grep "ok-extract: "` then matched 0 of 14935 lines, because `-` is a
  -- lazy quantifier in Lua patterns -- so that needle could never hit, and its zero looked exactly like absence.
  -- The one kind of line anybody greps for here is spelled with a hyphen.
  local grep, grep_is_pattern = opts["stderr-regex"], true
  if not grep then grep, grep_is_pattern = opts["stderr-grep"], false end
  -- **Which lines are captured at all is a white-list, and a white-list's misses look like absence.**
  -- Everything here used to be keyed on `ok-extract:`, and `--stderr-grep` applies only to what got
  -- through that -- so a needle spelled any other way could not be found however the grep was written,
  -- and the summary said "N of N captured ok-extract line(s)", a denominator that is already filtered
  -- and therefore can never disclose the hole. 2026-12-08: `OKTEXSET-WRITE …` (every
  -- `runtime_textures` write, printed through `profile::line`, which prefixes nothing) was counted as
  -- **0 over 101 cards** and read as "the record is never written" -- about a line that had just been
  -- added and does fire. Two changes, and the second is the one that matters:
  --   * `--stderr-prefix` widens the white-list (comma-separated; repeat to add).
  --   * the lines carrying none of the prefixes are **counted and printed**, so a zero can be told
  --     apart from a zero the capture made.
  local prefixes = { "ok-extract:" }
  for token in tostring(opts["stderr-prefix"] or ""):gmatch("[^,]+") do
    token = token:gsub("^%s+", ""):gsub("%s+$", "")
    if token ~= "" then prefixes[#prefixes + 1] = token end
  end
  local function captured_line(line)
    for _, p in ipairs(prefixes) do if line:find(p, 1, true) then return true end end
    return false
  end
  local results = {}
  local function keep(card, phase, errtext)
    local kept, total, hits, outside = {}, 0, 0, 0
    for line in (errtext or ""):gmatch("[^\r\n]+") do
      if captured_line(line) then
        total = total + 1
        if not grep or line:find(grep, 1, not grep_is_pattern) then
          hits = hits + 1
          if #kept < per_card then kept[#kept + 1] = line end
        end
      elseif line:find("%S") then
        outside = outside + 1
      end
    end
    diag.lines = diag.lines + total
    diag.matched = diag.matched + hits
    diag.outside = (diag.outside or 0) + outside
    if total > 0 then diag.scanned = diag.scanned + 1 end
    if hits == 0 then return end
    diag.parts = diag.parts + 1
    diag.suppressed = diag.suppressed + (hits - #kept)
    local body = table.concat(kept, "\n")
    if hits > #kept then
      body = body .. ("\n-- only %d of %d matching lines listed; the other %d are counted, not shown (raise --stderr-lines)")
        :format(#kept, hits, hits - #kept)
    end
    diag.sections[#diag.sections + 1] = ("== %s [%s] %d matching of %d captured line(s)  %s\n%s")
      :format(path.name(card), phase, hits, total, results[path.name(card)] or "(no verify result yet)", body)
  end
  each(cards, jobs, function(card) return { opts.exe, "X:/NoGame", "--oklib", "strict-check", lib, card } end, function(card, text, errtext)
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
      -- `parts=` rides on the OKSTRICT ok line since 2026-12-11: "it opened" is not "nothing is missing" (a card
      -- whose pack was stripped opened ok with five parts gone). Shown on every row so a drop is visible here;
      -- the gate for it belongs to whoever claims to preserve parts (reseal, wear, edit-and-remake): parts must
      -- not DECREASE across such an operation (equality is the wrong test -- wearing an outfit adds parts).
      local parts = line:match("parts=(%S+)")
      rows[#rows + 1] = (passed and "ok\t" or "FAIL\t") .. path.name(card) .. "\t"
        .. (passed and ((parts and ("parts=" .. parts .. " ") or "") .. (gone and absent.describe(gone) or ""))
            or line:gsub("\t", " "):sub(1, 4000))
    end
    results[path.name(card)] = rows[#rows]:gsub("\t", " "):sub(1, 200)
    keep(card, "strict-check", errtext)
    print(rows[#rows]:sub(1, 300)); io.stdout:flush()
  end, true)
  table.sort(rows)
  -- What an outfit names and nothing provides: it opens all the same, so it is reported and fails nothing.
  -- `scanned` is the denominator of `lacking`: outfit-gaps prints one `OKGAPS outfits` line a card with how many
  -- outfits it looked at, so "73 outfits lack items" cannot be read without the number it is 73 of. Until
  -- 2026-12-08 that number was nowhere -- not truncated, not zero, absent, because a card whose every outfit is
  -- fine prints one `ok` line and no count. Measured on the hundred crowd cards: 73 of **707**, i.e. 10.3%.
  local lacking, severe, scanned = 0, 0, 0
  local gap_guids = {}
  each(cards, jobs, function(card) return { opts.exe, "X:/NoGame", "--oklib", "outfit-gaps", lib, card } end, function(card, text, errtext)
    keep(card, "outfit-gaps", errtext)
    -- The zipmod each missing item would have come from, so this reads like ABSENT does: a name to search the
    -- machine for. The OKGAPS rows carry `part:id` only; the guid is in the child's own diagnostics (2026-12-16).
    for guid in (errtext or ""):gmatch("item missing pass=catalogue part=%S+ cat=%S+ id=%S+ guid=(%S+)") do
      if not gap_guids[guid] then gap_guids[guid] = true; gap_guids[#gap_guids + 1] = guid end
    end
    for kind, line in text:gmatch("OKGAPS (%a+)\t([^\r\n]*)") do
      if kind == "outfits" then
        scanned = scanned + (tonumber(line:match("\t(%d+)%s*$")) or 0)
      elseif kind ~= "ok" then
        lacking = lacking + 1
        if kind == "severe" then severe = severe + 1 end
        rows[#rows + 1] = kind .. "\t" .. path.name(card) .. "\t" .. line:gsub("^[^\t]*\t", "")
        print(rows[#rows]:sub(1, 300)); io.stdout:flush()
      end
    end
  end, true)
  table.sort(rows)
  report(opts.report, "result\tcard\tgaps", rows)
  -- Where the children's diagnostics went, said out loud. Zero lines is its own sentence: this runner discarded
  -- them until 2026-12-07, so "no line matched" and "nothing was captured" have to stop looking alike.
  local diag_file = opts["stderr-log"] or (opts.report and (opts.report .. ".stderr.log"))
    or path.join(root, "Saved/Logs/ok_cards_verify_stderr.log")
  path.mkdir(path.parent(diag_file), true)
  local note
  if diag.lines == 0 then
    -- Not "nothing matched": nothing was captured. The two have to read differently, because for a year this
    -- runner produced the second one by construction and it was read as the first.
    note = ("verify: captured no ok-extract output at all -- 0 lines from %d cards x 2 phases. A search of this"
      .. " file for a line it does not contain proves nothing about the cards."):format(#cards)
  elseif diag.matched == 0 then
    note = ("verify: 0 of %d captured ok-extract line(s) matched %q, across %d card-phase section(s) -- that zero"
      .. " has a denominator: the lines were captured and none of them matched."):format(diag.lines, grep, diag.scanned)
    -- A Lua pattern that was meant literally is the one way to get this zero without it meaning anything.
    if grep_is_pattern and grep:find("[%^%$%(%)%%%.%[%]%*%+%-%?]") then
      note = note .. (" NOTE: --stderr-regex is a Lua pattern and %q contains pattern operators (a bare `-` is a"
        .. " lazy quantifier, so a literal hyphen matches nothing) -- use --stderr-grep for a plain substring."):format(grep)
    end
  else
    note = ("verify: %d of %d captured line(s) matched%s, in %d card-phase section(s)%s"):format(
      diag.matched, diag.lines, grep and (" %q"):format(grep) or " (no --stderr-grep, so all of them)", diag.parts,
      diag.suppressed > 0 and (", %d over the %d-per-card quota not shown"):format(diag.suppressed, per_card) or "")
  end
  -- The capture's own range, printed whether or not anything matched: a needle not spelled with one of
  -- these prefixes cannot be found in this file, and this is the only number that says so.
  note = note .. ("\nverify: captured prefixes %s; %d further non-empty stderr line(s) carried none of them"
    .. " and are NOT in this file -- a zero for a line spelled otherwise is this filter, not the cards.")
    :format(table.concat(prefixes, ", "), diag.outside)
  table.sort(diag.sections)
  path.write_text(diag_file, note .. "\n\n" .. table.concat(diag.sections, "\n\n") .. "\n")
  print(note .. " -> " .. diag_file)
  io.stdout:flush()
  -- A count with no denominator is the shape this runner has been printing since it was written. Two guards, because
  -- a missing denominator and a denominator of nothing look alike: no `OKGAPS outfits` line at all is an absent
  -- instrument (an older ok-extract, or a renamed line), not "no outfits"; and `lacking > scanned` cannot happen,
  -- so it means the two numbers are not counting the same thing.
  local denom = ("%d of %d outfits lack items"):format(lacking, scanned)
  if scanned == 0 then
    -- Two causes give this same silence, and until 2026-12-11 this line named only the first: an ok-extract too old
    -- to print the line, OR a card that made the `outfit-gaps` phase bail before printing it (a card that is not an
    -- OK card does exactly that -- measured: a stripped card prints `ok` in both phases while this guard counts a
    -- failure, with a current binary). Naming one cause sends the reader to rebuild a binary that is already current.
    denom = ("%d outfits lack items, OF AN UNMEASURED TOTAL -- no `OKGAPS outfits` line came back from %d card(s),"
      .. " so the %d has no denominator. Two causes look alike here: this ok-extract is too old to print the line"
      .. " (rebuild it), or the `outfit-gaps` phase ended early for these cards (a non-OK card does) -- read that"
      .. " phase's section in the stderr log below before assuming either"):format(lacking, #cards, lacking)
    failed = failed + 1
  elseif lacking > scanned then
    denom = denom .. (" -- IMPOSSIBLE: more lacking outfits than outfits scanned, so these two do not count the"
      .. " same thing"):format()
    failed = failed + 1
  end
  print(("verify: %d cards, %d failed, %s (%d severe)"):format(#cards, failed, denom, severe))
  -- Until 2026-12-16 those lacking outfits were printed and then exited 0: a card that had quietly lost five
  -- outfits' worth of clothes read `2 cards, 0 failed` and exit 0, because the only thing allowed to fail here was
  -- `okAb` -- and that card carries no `okAb` chunk (luo_tianyi_2024.png, Docs/ERROR_LOG.md). A green has to mean
  -- "nothing is missing at either layer", so catalogue-layer gaps now leave their own exit code. Not 1: these are
  -- not the same finding as a card that does not open, and many a card has carried such a gap for weeks (73 of 707
  -- crowd-card outfits). Exit 2 = "it opens, and something it names is not there". --allow-gaps 1 to take the 0.
  if failed == 0 and lacking > 0 and opts["allow-gaps"] ~= "1" then
    table.sort(gap_guids)
    print(("verify: NOT a clean green -- %d outfit(s) name items nothing provides (catalogue layer, outfit-gaps;"
      .. " this is a different layer from `okAb`, and a card with gaps here need carry no okAb chunk at all)."
      .. " The zipmod(s) those items would have come from: %s -- search the whole machine for those names before"
      .. " calling them missing. Exit 2, not 0. Pass --allow-gaps 1 if these gaps are known and accepted."):format(
      lacking, #gap_guids > 0 and table.concat(gap_guids, ", ") or "(no guid in the children's diagnostics)"))
    os.exit(2)
  end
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
      -- Strict-opening is not enough to replace her: a card made on a machine that lacks a zipmod it used opens
      -- just fine, because its gaps are recorded as okAb -- and those parts then never show on any machine
      -- (2026-11-27: fourteen bald scene cards). So the new card must not be more absent than the old one.
      local made_bytes = path.read_bytes(made) or ""
      local worse = absent.worse(made_bytes, path.read_bytes(card) or "")
      if worse then
        rows[#rows + 1] = "FAIL\t" .. path.name(card) .. "\t" .. worse .. ", kept the old one"
        print(rows[#rows]:sub(1, 300)); io.stdout:flush()
        return
      end
      -- `okAb` is not the only layer a part goes missing in, and this gate used to ask no other (2026-12-16).
      -- luo_tianyi_2024.png, remade on a machine without `jq_lty_ai`: strict-opened, NEITHER card carries an `okAb`
      -- chunk -- so `absent.worse` had nothing to compare and returned "not worse" -- and outfits 0-4 had lost six
      -- items apiece. A card may not replace another while missing catalogue-layer items the other had, so the same
      -- `outfit-gaps` measurement runs on both. The old card is still on disk here, which is the only moment both
      -- can be measured; after the write there is no "before" left.
      local function gaps_of(c)
        local r = proc.run({ opts.exe, "X:/NoGame", "--oklib", "outfit-gaps", lib, c }, { stdout_only = true, merge = true })
        return gaps.of(r.stdout, r.stdout)
      end
      local lost = gaps.worse(gaps_of(made), gaps_of(card))
      if lost then
        rows[#rows + 1] = "FAIL\t" .. path.name(card) .. "\t" .. lost .. ", kept the old one (the card made here is at "
          .. made .. " if you want to look at it)"
        print(rows[#rows]:sub(1, 300)); io.stdout:flush()
        return
      end
      path.write_bytes(card, voice.keep(made_bytes, card), { atomic = true })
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
