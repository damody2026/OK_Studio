-- Does the part-count gate judge the pass the card SETTLED on, and still fail a card that really is short?
--
-- 2026-12-17: the gate read "the smallest of N builds", and a package was reported as a regression because one of
-- its four passes made 77 parts against a floor of 82 -- while the package it was compared against logged
-- 83, 82, 82, 77 for the same card and passed. The early passes are short because the parts are still arriving.
-- Whatever replaces "the smallest" must still fail a card that ends up short, or the gate is just gone.
--
--   Tools\lua\lua.exe Tools\tests\test_part_floor_settles.lua

local ok = require "ok"
local path = ok.path
local smoke = dofile(path.join(ok.root, "Tools/tests/package_smoke.lua"))

local dir = path.join(ok.root, "Saved/Tests/part-floor-settles")
path.mkdir(dir)

local function log_with(passes)
  local file = path.join(dir, "fake.log")
  local f = assert(io.open(file, "wb"))
  for _, parts in ipairs(passes) do
    f:write(("[0000.00][  0]LogTemp: High model cooked shared materials root=/Game/R style=s parts=%d own_graph=0\n"):format(parts))
  end
  f:close()
  return { file }
end

local failures = 0
local function case(what, passes, floor, want_pass, shown)
  local got, said = smoke.no_part_left_out(log_with(passes), true, nil, floor, shown)
  if got ~= want_pass then
    failures = failures + 1
    io.write(("FAIL  %s: wanted %s, got %s -- %s\n"):format(what, tostring(want_pass), tostring(got), said))
  else
    io.write(("ok    %s (%s)\n"):format(what, said:sub(1, 110)))
  end
end

-- The real sequence out of the 1217c package, which the old gate called a regression.
case("a short pass before the settled one is not a failure", { 83, 82, 82 }, 82, true)
-- The reverse: the card really does end up short.
case("a card that settles under the floor still fails", { 83, 82, 77 }, 82, false)
-- And the floor still bites when every pass is short (the resource gate off, 2026-12-08).
case("every pass short still fails", { 3, 3 }, 82, false)
-- Her next undress states are built hidden and log the same line (2026-12-22, alice): the one on the screen counts.
case("a background undress state after the shown one is not a failure", { 83, 82, 77 }, 82, true, 82)
-- The reverse: SHE is short, whatever fuller builds the log has around her.
case("the character on the screen being short still fails", { 83, 77, 82 }, 82, false, 77)
-- A number no build made is not about this walk's character.
case("a shown count no build made is not judged as a pass", { 83, 82 }, 82, false, 90)
-- No floor asked for: the gate only reports.
case("no floor still passes", { 3 }, nil, true)

os.remove(path.join(dir, "fake.log"))
if failures > 0 then io.write(("\n%d case(s) failed\n"):format(failures)); os.exit(1) end
io.write("\nall cases passed\n")
