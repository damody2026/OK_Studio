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
