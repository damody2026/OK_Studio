-- Breed several pairs of cards and check the children's hair (Docs/OK_BREEDING.md).
--
--   Tools\lua\lua.exe Tools\breed_hair_sweep.lua [-Cards DIR] [-Pairs N] [-Out DIR] [-Library base_v1]
--     [-Exe ok-extract.exe] [-Game GAME_ROOT] [-Pair mother.png,father.png]...
--
-- Every child is bred, then opened with `--oklib hair-check`, which both refuses a child a cooked game would draw
-- bald and prints how the hair sits on her head (fit scale, the hair's extent against the head's), and with
-- `--oklib outfit-gaps`, which refuses a child who lacks anything her parents did not lack (OKBREEDGAPS). The sweep
-- fails when any child fails, so it can stand in a packaging self-check or a regression run.
--
-- `-Pair` names a case to cover whatever the folder holds (repeatable; those pairs are bred before the ones paired
-- in folder order), e.g. a mother whose hair is a mod accessory.
local ok = require "ok"
local path, proc = ok.path, ok.proc

local function parse(argv)
  local o, i = { pairs = 6 }, 1
  while i <= #argv do
    local k = (argv[i] or ""):gsub("^%-%-?", ""):lower()
    local v = argv[i + 1]
    if k == "cards" then o.cards = v; i = i + 2
    elseif k == "pairs" then o.pairs = tonumber(v) or 6; i = i + 2
    elseif k == "out" then o.out = v; i = i + 2
    elseif k == "library" then o.library = v; i = i + 2
    elseif k == "exe" then o.exe = v; i = i + 2
    elseif k == "game" then o.game = v; i = i + 2
    elseif k == "pair" then o.pair = o.pair or {}; o.pair[#o.pair + 1] = v; i = i + 2
    else error("unknown option: " .. tostring(argv[i])) end
  end
  return o
end

local o = parse({ ... })
o.cards = o.cards or path.join(ok.root, "Content/CharacterCards/StreetHeroines")
o.out = o.out or path.join(ok.root, "Saved/BreedHairSweep")
o.exe = o.exe or path.join(ok.root, "Tools/ok-extract/target/release/ok-extract.exe")
o.library = o.library or path.join(ok.root, "Content/IndependentResources/base_v1")
o.game = o.game or "X:/NoGame"

local cards = {}
for _, p in ipairs(path.glob(o.cards, "*.png")) do cards[#cards + 1] = p end
table.sort(cards)
if #cards < 2 then error("need at least two cards in " .. o.cards) end
path.mkdir(o.out, true)

local env = { OK_BASE_LIBRARY = o.library, RAYON_NUM_THREADS = "8", OK_NOCACHE = "1" }

-- What a card's outfits name and nothing provides, as a set of "part:id" (`--oklib outfit-gaps`), and whether any
-- outfit's gap is severe. A child may only lack what one of her parents lacks: a gap of her own means her card does
-- not hold what she wears, however she looks in one screenshot. (Her mother's mod accessories -- her hair among them
-- -- read nothing once, because the parent's pack recorded that archive under another folder than the child's own
-- answers name, and only a gap comparison like this one saw it. 2026-11-27)
local gaps_memo = {}
local function gaps_of(card)
  if gaps_memo[card] then return gaps_memo[card] end
  local r = proc.run({ o.exe, o.game, "--oklib", "outfit-gaps", o.library, card }, { env = env, capture = true })
  local text = (r.stdout or "") .. (r.stderr or "")
  local set, severe = {}, false
  for kind, rest in text:gmatch("OKGAPS (%a[%a%-]*)\t([^\r\n]*)") do
    if kind == "severe" then severe = true end
    if kind == "severe" or kind == "minor" then
      local parts = rest:match("^[^\t]*\t%d+\t%d+\t(.*)$")
      for token in (parts or ""):gmatch("%S+") do set[token] = true end
    end
  end
  gaps_memo[card] = { set = set, severe = severe }
  return gaps_memo[card]
end

local failed, lines = 0, {}
local chosen = {}
for _, spec in ipairs(o.pair or {}) do
  local m, f = spec:match("^(.-),(.*)$")
  if not m then error("-Pair wants mother,father: " .. spec) end
  local full = function(p) return (p:find("[/\\]") and p) or path.join(o.cards, p) end
  chosen[#chosen + 1] = { full(m), full(f) }
end
for n = 1, o.pairs do
  local mother = cards[((n - 1) * 2) % #cards + 1]
  local father = cards[((n - 1) * 2 + 1) % #cards + 1]
  chosen[#chosen + 1] = { mother, father }
end
for n, pair in ipairs(chosen) do
  local mother, father = pair[1], pair[2]
  local seed = tostring(1000 + n)
  local child = path.join(o.out, string.format("%s_x_%s_%s.png", path.stem(mother), path.stem(father), seed))
  local r = proc.run({ o.exe, o.game, "--oklib", "breed", mother, father, seed, child }, { env = env, capture = true })
  if not r.ok then
    failed = failed + 1
    lines[#lines + 1] = string.format("BREED fail\t%s x %s\t%s", path.name(mother), path.name(father),
      ((r.stderr or "") .. (r.stdout or "")):gsub("%s+$", ""):sub(-400))
  else
    local c = proc.run({ o.exe, o.game, "--oklib", "hair-check", child }, { env = env, capture = true })
    local line = ((c.stdout or "") .. (c.stderr or "")):match("OKHAIRCHECK[^\n\r]*") or "OKHAIRCHECK fail\t(no output)"
    if line:match("^OKHAIRCHECK fail") then failed = failed + 1 end
    lines[#lines + 1] = line
    -- She must open from her own data and the shared resources alone, lacking nothing her parents did not lack.
    local kid = gaps_of(child)
    local hers = {}
    for token in pairs(kid.set) do
      if not gaps_of(mother).set[token] and not gaps_of(father).set[token] then hers[#hers + 1] = token end
    end
    table.sort(hers)
    -- Only a gap of her own counts: a parent whose own card lacks something passes that on, and that is the
    -- parent's card, not breeding.
    if #hers > 0 then
      failed = failed + 1
      lines[#lines + 1] = string.format("OKBREEDGAPS fail\t%s\thers alone%s: %s", child,
        kid.severe and " (an outfit lacks it severely)" or "", table.concat(hers, " "))
    else
      lines[#lines + 1] = string.format("OKBREEDGAPS ok\t%s\t%s", child,
        next(kid.set) and "lacks only what a parent lacks" or "lacks nothing")
    end
  end
end

for _, l in ipairs(lines) do print(l) end
print(string.format("BREEDHAIRSWEEP pairs=%d failed=%d out=%s", #chosen, failed, o.out))
if failed > 0 then os.exit(1) end
