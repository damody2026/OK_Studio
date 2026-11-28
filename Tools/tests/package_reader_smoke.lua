-- Does the card reader in a PACKAGE still work? One shortest round trip, driven the way a person would drive it.
--
--   Tools\lua\lua.exe Tools\tests\package_reader_smoke.lua <package folder> [--card <png>] [--lane smoke]
--                                                          [--set <name>]... [--no-restart] [--keep]
--
-- A few kinds of fault are invisible in the checkout and only appear once the thing is packaged: a page
-- definition that never got staged, a setting that cannot be saved because the engine wipes the file it was in,
-- data the reader reads with ordinary file IO that nobody put in the package. All three were found by hand in
-- one day (Docs/READER_UI_SETS.md, Docs/READER_LOOSE_FILES_IN_PACKAGE.md). This is that walk, as a command.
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
local path, proc, json = ok.path, ok.proc, ok.json

local function win(p) return (path.norm(p):gsub("/", "\\")) end

local pkg = arg[1]
if not pkg or pkg:sub(1, 2) == "--" then error("usage: package_reader_smoke.lua <package folder> [--card <png>] [--lane smoke]", 0) end
pkg = path.abs(pkg):gsub("/+$", "")
local args = {
  card = ok.args.value(arg, "--card", ""),
  lane = ok.args.value(arg, "--lane", "smoke"),
  no_restart = ok.args.has(arg, "--no-restart"),
  keep = ok.args.has(arg, "--keep"),
}
-- --set may be given more than once; without any, every set the reader lists.
local want_sets = {}
for i, v in ipairs(arg) do if v == "--set" and arg[i + 1] then want_sets[#want_sets + 1] = arg[i + 1] end end

if not path.is_file(path.join(pkg, "Tools/run_card_reader_development.lua")) then
  error(win(pkg) .. " is not a card reader package (no Tools/run_card_reader_development.lua)", 0)
end
-- The package's own MCP binary when it ships one, so a package can be tested on a machine with no checkout.
local mcp = path.join(pkg, "Tools/ok-game-mcp/target/release/ok-game-mcp.exe")
if not path.is_file(mcp) then mcp = path.join(ok.root, "Tools/ok-game-mcp/target/release/ok-game-mcp.exe") end
if not path.is_file(mcp) then error("no ok-game-mcp.exe in the package or this checkout; cargo build --release -j 8", 0) end
mcp = win(mcp)

-- A program-only package carries no resources: cards cannot open there at all, by design (they come from the
-- installation it is laid over). Those steps are then skipped and said to be skipped, rather than failed.
local has_library = path.is_file(path.join(pkg, "Content/IndependentResources/base_v1/oklib.json"))

local failures, pid = {}, nil

local function call(tool, payload)
  local body = json.encode(payload)
  local r = proc.run({ mcp, "call", tool, body }, { capture = true, env = { OK_ROOT = pkg } })
  return (r.stdout or "") .. (r.ok and "" or (r.stderr or "")), body
end

-- One step. `run` returns ok, detail; a false ok records the failure together with the command to repeat it.
local function step(name, run)
  local good, detail, repro = run()
  io.write(("%-34s %s%s\n"):format(name, good and "ok" or "FAIL", detail and detail ~= "" and ("  " .. detail) or ""))
  io.flush()
  if not good then failures[#failures + 1] = { name = name, detail = detail, repro = repro } end
  return good
end

local function exec(command)
  local out, body = call("ui_exec", { command = command })
  return out, ("set OK_ROOT=%s && %s call ui_exec %s"):format(win(pkg), mcp, body)
end

-- The reader answers `ok ...` or `failed ...` on the first line of `output`.
local function console(command)
  local out, repro = exec(command)
  local text = out:match('"output"%s*:%s*"(.-)"') or out
  return text:gsub("\\r\\n", " "):gsub("\\n", " "), repro, out
end

local function launch(extra)
  local payload = { root = pkg, lane = args.lane, timeout_s = 420 }
  if extra then payload.extra = extra end
  if args.card ~= "" then payload.card_directory = path.parent(path.abs(args.card)) end
  local out, body = call("reader_launch", payload)
  local found = tonumber(out:match('"pid"%s*:%s*(%d+)'))
  return found, out, ("set OK_ROOT=%s && %s call reader_launch %s"):format(win(pkg), mcp, body)
end

local function stop()
  if pid then call("reader_stop", { pid = pid }) end
  pid = nil
end

io.write(("package %s\n  reader driven with OK_ROOT + %s\n  resources: %s\n\n"):format(win(pkg), mcp,
  has_library and "base library present" or "none (program-only: card steps are skipped)"))

-- 1. It starts, and registers its channels under its own root.
step("starts and answers", function()
  local found, out, repro = launch()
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

  if has_library then
    local card = args.card
    if card == "" then
      -- Any card the package ships.
      for _, dir in ipairs(path.is_dir(path.join(pkg, "Content/CharacterCards")) and path.list(path.join(pkg, "Content/CharacterCards")) or {}) do
        local full = path.join(pkg, "Content/CharacterCards", dir)
        if path.is_dir(full) then
          for _, n in ipairs(path.list(full)) do
            if n:lower():match("%.png$") then card = path.join(full, n); break end
          end
        end
        if card ~= "" then break end
      end
    end
    step("opens an OK card", function()
      if card == "" then return false, "no .png under " .. win(path.join(pkg, "Content/CharacterCards")), "" end
      local out, body = call("reader_call", { action = "load", path = path.abs(card) })
      local repro = ("set OK_ROOT=%s && %s call reader_call %s"):format(win(pkg), mcp, body)
      if not out:find('"card"', 1, true) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
      return true, path.name(card)
    end)
    step("changes one piece of clothing", function()
      local out, body = call("reader_call", { action = "action", command = "clothing", clothing_kind = 0 })
      local repro = ("set OK_ROOT=%s && %s call reader_call %s"):format(win(pkg), mcp, body)
      if out:find('"error"', 1, true) or out:find("^Error", 1, false) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
      local states = out:match('"clothing_states"%s*:%s*%[(.-)%]')
      return true, states and ("states " .. (states:gsub("%s+", ""))) or ""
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

  step("takes a screenshot", function()
    local out, body = call("ui_screenshot", {})
    local shot = out:match("(%S+%.png)")
    if not shot then return false, out:gsub("%s+", " "):sub(1, 200), ("set OK_ROOT=%s && %s call ui_screenshot %s"):format(win(pkg), mcp, body) end
    return true, shot
  end)

  -- Leave the package as it was found: the first set is the default one.
  if has_sets and sets[1] and not args.keep then console("ok.ReaderUI use " .. sets[1]) end
  step("stops", function()
    local out, body = call("reader_stop", { pid = pid })
    local repro = ("set OK_ROOT=%s && %s call reader_stop %s"):format(win(pkg), mcp, body)
    pid = nil
    if not out:find('"stopped"', 1, true) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    return true, ""
  end)
end

stop()
io.write("\n")
if #failures == 0 then
  io.write("all steps passed\n")
  os.exit(0)
end
io.write(("%d step(s) failed:\n"):format(#failures))
for _, f in ipairs(failures) do
  io.write(("  %s: %s\n"):format(f.name, f.detail or ""))
  if f.repro and f.repro ~= "" then io.write("    repeat it: " .. f.repro .. "\n") end
end
os.exit(1)
