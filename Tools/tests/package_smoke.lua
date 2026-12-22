-- Shared by the package smoke tests (package_reader_smoke.lua, package_studio_smoke.lua,
-- package_street_smoke.lua): the bits all three need and should answer the same way.
--
-- The shape they share, and the reason for it:
--   * A package is its own root. Its game registers its control channels under `<package>/Saved/OKControl`,
--     so everything is driven with `OK_ROOT=<package>` and the ok-game-mcp CLI. Nothing is added to the game
--     for testing (Docs/STREET_SOCIAL_GAME_MCP.md).
--   * "This package cannot do that" and "this package is broken" are different answers. A program-only
--     package has no resources, an older build has no UI sets, a Studio package has no street: those steps
--     say they were skipped and why. Only a real fault is a FAIL.
--   * Every failure prints the one command that repeats it, so the next person starts where this stopped.
local ok = require "ok"
local path, proc, json = ok.path, ok.proc, ok.json

local M = { failures = {} }

function M.win(p) return (path.norm(p):gsub("/", "\\")) end

-- The package folder (argument 1) plus the named options. Fails early when the folder is not a package.
function M.start(argv, usage, defaults)
  local pkg = argv[1]
  if not pkg or pkg:sub(1, 2) == "--" then error("usage: " .. usage .. " <package folder> [options]", 0) end
  pkg = path.abs(pkg):gsub("/+$", "")
  if not path.is_dir(pkg) then error("no such folder: " .. M.win(pkg), 0) end
  local args = {}
  for k, v in pairs(defaults or {}) do
    if type(v) == "boolean" then args[k] = ok.args.has(argv, "--" .. (k:gsub("_", "-")))
    else args[k] = ok.args.value(argv, "--" .. (k:gsub("_", "-")), v) end
  end
  return pkg, args
end

-- The package's own ok-game-mcp when it ships one, so a package can be tested where there is no checkout.
function M.mcp(pkg)
  local own = path.join(pkg, "Tools/ok-game-mcp/target/release/ok-game-mcp.exe")
  if path.is_file(own) then return M.win(own) end
  local here = path.join(ok.root, "Tools/ok-game-mcp/target/release/ok-game-mcp.exe")
  if path.is_file(here) then return M.win(here) end
  error("no ok-game-mcp.exe in the package or this checkout; cargo build --release -j 8", 0)
end

-- The arguments as ok-game-mcp wants them. Its own function, with a test, because the obvious spelling is
-- wrong in a way nothing notices: `json.encode({})` is `[]`, and the CLI has refused anything but an object
-- since 1d4411988 (2026-12-02) -- so `call(tool, {})` fails against any package newer than that, while it
-- stayed green for months against older ones that did not check. That was written into AGENTS.md on
-- 2026-12-08 and NOT fixed, and on the same day it took out three steps at once (截圖, 換語言 and a new one
-- that takes no arguments) -- one cause, three red lines, each looking like its own package fault. So it is
-- made impossible here rather than remembered: Tools/tests/test_package_smoke_body.lua is its reverse arm.
function M.body(payload)
  if payload == nil or next(payload) == nil then return "{}" end
  return json.encode(payload)
end

-- call(tool, payload) -> output, the command that repeats it.
function M.caller(pkg, mcp)
  return function(tool, payload)
    local body = M.body(payload)
    local r = proc.run({ mcp, "call", tool, body }, { capture = true, env = { OK_ROOT = pkg } })
    local out = (r.stdout or "") .. (r.ok and "" or (r.stderr or ""))
    return out, ("set OK_ROOT=%s && %s call %s %s"):format(M.win(pkg), mcp, tool, body)
  end
end

-- One step. `run` returns ok, detail, repro. A skip is `true` with a detail that says so.
function M.step(name, run)
  local good, detail, repro = run()
  io.write(("%-36s %s%s\n"):format(name, good and "ok" or "FAIL", detail and detail ~= "" and ("  " .. detail) or ""))
  io.flush()
  if not good then M.failures[#M.failures + 1] = { name = name, detail = detail, repro = repro } end
  return good
end

-- The .log files under `dirs` (recursively) written at or after `since` (os.time()), newest first.
function M.logs_since(dirs, since)
  local found = {}
  for _, dir in ipairs(dirs) do
    for _, f in ipairs(path.is_dir(dir) and path.rglob(dir, "*.log") or {}) do
      local at = path.mtime and path.mtime(f) or 0
      if at >= since then found[#found + 1] = { file = f, at = at } end
    end
  end
  table.sort(found, function(a, b) return a.at > b.at end)
  local out = {}
  for _, f in ipairs(found) do out[#out + 1] = f.file end
  return out
end

-- No part a package drew was left out. A cooked build that cannot load a part's shared parent (a recipe whose
-- parent was never baked into the root it draws with) drops the part and says only
--   "Part <n> (<name>) left out: ..." / "Outline of part <n> (<name>) left out: ..."
-- (KKPreviewRuntimeMaterials.inl). The editor falls back to the part's own graph instead and looks fine, so this
-- is exactly the fault that is always green in the checkout (2026-12-08, the XukmiEyeWhite parent: AGENTS.md
-- 「打完包要走一輪」).
--
-- Its own denominator: a part build finishing prints "High model cooked shared materials root=... parts=N
-- own_graph=M". No such line means nothing was built, and then "no left out" says nothing -- `required` turns
-- that into a FAIL (the walk opened a card, so there must be one); otherwise it is said to be skipped.
-- Returns ok, detail (the smoke.step shape).
--
-- `expected_root` (a negative test that swapped the root): every build must have drawn with that root, or the
-- switch never reached the reader and a clean result would say nothing about it.
--
-- `shown` (a number): how many parts the character ON THE SCREEN has (package_reader_smoke asks the reader). The floor
-- is asked of that. The log alone cannot say it: a few seconds after an open the reader builds her next undress states
-- hidden ("OK clothing warm begin"), and those print the same line -- alice's warm state makes 77 parts, and a walk
-- that read the log after it called a character with all her 82 short (2026-12-22). Without `shown` the last build in
-- the log is used, as before.
--
-- `min_parts` (> 0): the build it settled on must have at least that many parts. "0 left out" only says that every part
-- that WAS built found its parent; a build that made three parts (a card missing most of its pieces, e.g. with the
-- resource gate off) passes it just the same (2026-12-08).
-- Counts the "High model cooked shared materials" lines in `files` right now.
local function count_builds(files)
  local n, last = 0, nil
  for _, file in ipairs(files) do
    local f = io.open(file, "rb"); local text = f and f:read("a") or ""; if f then f:close() end
    for p in text:gmatch("High model cooked shared materials root=%S+ style=%S+ parts=(%d+)") do n, last = n + 1, tonumber(p) end
  end
  return n, last
end

-- **A card open builds its parts more than once**, and the early passes are short: the parts are still arriving.
-- Reading the log the moment the walk's step returns therefore catches whichever pass happened to be newest, which
-- is usually an unfinished one. 2026-12-17: a package was called a regression over "the smallest of 4 builds made
-- only 77 parts, floor 82" -- and the package it was compared against, the one that passed, logged 83, 82, 82, 77
-- for the same card. Both settle at 82; the 77 is a pass caught mid-flight, and "the smallest" and "the newest"
-- each call it a failure. So wait until no new build line has appeared for `quiet_s` (give up after `timeout_s` and
-- say so), and judge what is there then.
-- `list_files` is called again on each look, because the walk may still be writing new logs.
-- Returns files, settled (false when it gave up waiting), detail.
function M.wait_for_builds_to_settle(list_files, quiet_s, timeout_s)
  local time = require "ok.time"
  quiet_s, timeout_s = quiet_s or 5, timeout_s or 90
  local began, files = os.clock(), list_files()
  local seen = count_builds(files)
  local quiet_since = os.clock()
  while os.clock() - began < timeout_s do
    time.sleep(1)
    files = list_files()
    local now = count_builds(files)
    if now ~= seen then seen, quiet_since = now, os.clock()
    elseif os.clock() - quiet_since >= quiet_s then
      return files, true, ("%d build(s), no new one for %.0fs"):format(seen, quiet_s)
    end
  end
  return files, false, ("still rebuilding after %.0fs (%d build(s) so far)"):format(timeout_s, seen)
end

function M.no_part_left_out(files, required, expected_root, min_parts, shown)
  local builds, parts, own, left, roots, smallest = 0, 0, 0, {}, {}, nil
  local sizes, settled_parts = {}, nil
  for _, file in ipairs(files) do
    local f = io.open(file, "rb"); local text = f and f:read("a") or ""; if f then f:close() end
    for root, p, o in text:gmatch("High model cooked shared materials root=(%S+) style=%S+ parts=(%d+) own_graph=(%d+)") do
      builds, parts, own = builds + 1, parts + tonumber(p), own + tonumber(o)
      smallest = math.min(smallest or math.huge, tonumber(p))
      sizes[#sizes + 1] = tonumber(p)
      settled_parts = tonumber(p) -- the last pass logged: the one the card settled on, once the rebuilds have stopped
      roots[root] = true
    end
    for line in text:gmatch("[^\r\n]+") do
      if line:find("Part %d+ %b() left out") or line:find("Outline of part %d+ %b() left out") then
        left[#left + 1] = line:match("(Outline of part %d+ %b() left out:.*)$") or line:match("(Part %d+ %b() left out:.*)$") or line
      end
    end
  end
  local names = {}
  for r in pairs(roots) do names[#names + 1] = r:match("([^/]+)$") or r end
  table.sort(names)
  if expected_root and builds > 0 then
    for r in pairs(roots) do
      if r ~= expected_root then
        return false, ("drew with %s, not the asked-for %s: the root switch did not reach the reader, so this run tests nothing"):format(r, expected_root)
      end
    end
  end
  if #left > 0 then
    return false, ("%d part(s) left out across %d build(s) (root %s): %s"):format(#left, builds,
      table.concat(names, ","), table.concat(left, " | "):sub(1, 300))
  end
  if builds == 0 then
    if required then
      return false, ("no 'High model cooked shared materials' line in %d log(s): the parts were never built, so no 'left out' means nothing"):format(#files)
    end
    return true, ("skipped: this walk built no part (%d log(s) read), the guard was not exercised"):format(#files)
  end
  -- The floor is asked of the pass the card settled on, not of every pass: see wait_for_builds_to_settle for why
  -- the earlier, shorter passes are not failures. Every size is printed either way, so a human reading a green
  -- result still sees them.
  if shown then
    -- The number must be one of the builds this walk logged, or it is not about the character these logs are of.
    local logged = false
    for _, n in ipairs(sizes) do if n == shown then logged = true end end
    if not logged then
      return false, ("the character on the screen has %d part(s), which no build in the log made (all passes: %s): cannot judge"):format(shown, table.concat(sizes, ","))
    end
    settled_parts = shown
  end
  if min_parts and min_parts > 0 and (settled_parts or 0) < min_parts then
    return false, ("0 left out, but the " .. (shown and "character on the screen has" or "build this card settled on made") .. " only %d part(s), under the floor %d (all passes: %s): a card missing its pieces passes 'none left out' just the same"):format(settled_parts or 0, min_parts, table.concat(sizes, ","))
  end
  return true, ("0 left out across %d build(s), %d parts (settled on %d, all passes %s, floor %s), own_graph %d, root %s"):format(builds, parts,
    settled_parts or 0, table.concat(sizes, ","), (min_parts and min_parts > 0) and tostring(min_parts) or "none", own, table.concat(names, ","))
end

function M.finish()
  io.write("\n")
  if #M.failures == 0 then
    io.write("all steps passed\n")
    os.exit(0)
  end
  io.write(("%d step(s) failed:\n"):format(#M.failures))
  for _, f in ipairs(M.failures) do
    io.write(("  %s: %s\n"):format(f.name, f.detail or ""))
    if f.repro and f.repro ~= "" then io.write("    repeat it: " .. f.repro .. "\n") end
  end
  os.exit(1)
end

return M
