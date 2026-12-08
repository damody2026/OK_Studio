-- Tools\lua\lua.exe Tools\tests\test_package_smoke_body.lua   (from the project root)
-- One property of the package smoke tests' shared helper: the arguments it sends are always a JSON OBJECT.
-- `json.encode({})` is `[]`, and ok-game-mcp has refused anything but an object since 1d4411988 (2026-12-02),
-- so every `call(tool, {})` -- a tool that takes no arguments -- fails on any package newer than that. It was
-- recorded in AGENTS.md on 2026-12-08 and left unfixed, and the same day it took out three steps at once.
-- A comment would not have stopped the fourth, so the shape has a test instead.
package.path = package.path .. ";" .. (os.getenv("OK_ROOT") or ".") .. "/Tools/tests/?.lua"
local ok = require "ok"
local smoke = require "package_smoke"
local T = ok.test.suite("package_smoke_body")

T:case("no arguments is an object, not an array", function(t)
  t:eq(smoke.body({}), "{}")
  t:eq(smoke.body(nil), "{}")
end)

T:case("arguments are passed through as given", function(t)
  t:contains(smoke.body({ pid = 7 }), '"pid"')
  t:contains(smoke.body({ pid = 7 }), "7")
  local two = smoke.body({ action = "state" })
  t:contains(two, '"action"')
  t:contains(two, '"state"')
end)

T:run()
