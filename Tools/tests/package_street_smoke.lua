-- Does the street in a PACKAGE still work? One shortest round trip, driven the way a player would.
--
--   Tools\lua\lua.exe Tools\tests\package_street_smoke.lua <package folder> [--slot 98] [--keep]
--
-- Same walk and the same rules as package_reader_smoke.lua / package_studio_smoke.lua: starts → walks to a
-- heroine → says one thing to her → saves and loads → picture → stops. Each step prints ok/FAIL, and a
-- failure prints the command that repeats it. Driven with `OK_ROOT=<package>` and the ok-game-mcp CLI, so
-- nothing is added to the game.
--
-- **A Studio package has no street** (package_street_social.lua --studio leaves StreetSocial.cmd and the
-- street's own data out on purpose, and its self-check fails if they are there). That is this package not
-- having the thing, not the thing being broken: the walk is skipped and says so.
--
-- It saves into its own slot (--slot, 98 by default) so the player's saves are untouched.
local ok = require "ok"
local path = ok.path
local smoke = require "package_smoke"

local pkg, args = smoke.start(arg, "package_street_smoke.lua", { slot = "98", keep = false })
local mcp = smoke.mcp(pkg)
local call = smoke.caller(pkg, mcp)
local step = smoke.step

-- The street reads these with ordinary file IO. Without them it still starts; it just has no dialogue, no
-- rules, no names (Docs/READER_LOOSE_FILES_IN_PACKAGE.md is the reader's list; this is the street's).
local loose = {
  { "Content/IndependentResources/StreetSocialData/Launch/runtime.json", "the launch manifest" },
  { "Content/IndependentResources/StreetSocialData/RuntimeV2/topics.json", "the conversation topics" },
  { "Content/IndependentResources/StreetSocialData/rules", "the rules data" },
}

-- **「這不是一個套件」與「這個套件沒有街區」是兩件事，而舊的寫法把前者讀成後者。**（2026-12-15）
--
-- 判準只有一條「有沒有 `StreetSocial.cmd`」⇒ 沒有就判成「Studio 套件，by design 沒有街區」⇒
-- 跳過全部步驟、`all steps passed`。整合那一趟拿 `Saved/StreetSocial/Build/Integ1215.stage`
-- 餵它，就拿到了這個綠燈：**零個步驟真的跑過**，而 stage 本來就不帶啟動器（啟動器在 checkout 根，
-- 由它去挑 `staged_at` 最新的 stage）⇒ 一個 stage 永遠會被判成 Studio 套件。
--
-- 而規矩寫得很直白：**量測的解析失敗絕不可以產出一個 pass**（Docs/MEASUREMENT_RULES.md）。
-- 一個在錯誤輸入上發綠燈的守門，比一個不能吃那種輸入的守門危險得多——後者會叫，前者讓人安心。
--
-- 所以「是 Studio 套件」現在要有**正面證據**：`package_street_social.lua` 兩種產物
-- （`--studio` 與完整版，`:288`／`:291`）**都**帶 `OKStudio.cmd` 與 `CardReaderDevelopment.cmd`，
-- 差別只在完整版多一個 `StreetSocial.cmd`。兩個都沒有 ⇒ 這個資料夾根本不是套件 ⇒ **FAIL**。
-- 寫法照 `package_reader_smoke.lua:80` 既有的那一句。
if not path.is_file(path.join(pkg, "OKStudio.cmd"))
  and not path.is_file(path.join(pkg, "CardReaderDevelopment.cmd")) then
  error(smoke.win(pkg) .. " is not a package folder (no OKStudio.cmd and no CardReaderDevelopment.cmd). "
    .. "A .stage is not a package: its launcher stays in the checkout, so a stage would always be read "
    .. "as a Studio package and pass without running a step.", 0)
end

local has_street = path.is_file(path.join(pkg, "StreetSocial.cmd"))
io.write(("package %s\n  street driven with OK_ROOT + %s\n  %s\n\n"):format(smoke.win(pkg), mcp,
  has_street and "StreetSocial.cmd is here" or "no StreetSocial.cmd: a Studio package has no street, so the walk is skipped"))

if not has_street then
  step("has a street at all", function()
    return true, "skipped: this package is a Studio package (no StreetSocial.cmd, by design)"
  end)
  smoke.finish()
end

for _, f in ipairs(loose) do
  step("has " .. f[2], function()
    if path.exists(path.join(pkg, f[1])) then return true, f[1] end
    return false, "not in the package: " .. f[1], ""
  end)
end

-- A street package always ships a stage whose pak has the street map in it. Without one the launcher would start,
-- find no street and sit there until the timeout -- ten minutes to learn one fact. Read the staging manifest
-- instead and say it at once. (A checkout is the common case: its stages are often Studio-only, cooked with
-- Entry + Template_Default and nothing else.)
local street_stage_name
step("has a build with the street in it", function()
  local build = path.join(pkg, "Saved/StreetSocial/Build")
  local looked = {}
  for _, name in ipairs(path.is_dir(build) and path.list(build) or {}) do
    local mf = path.join(build, name, "Windows/Manifest_UFSFiles_Win64.txt")
    if path.is_file(mf) then
      looked[#looked + 1] = name
      if path.read_text(mf):find("StreetSocial.umap", 1, true) then street_stage_name = name; break end
    end
  end
  if street_stage_name then return true, street_stage_name end
  return false, ("no .stage under Saved/StreetSocial/Build carries StreetSocial.umap (looked at %s) -- this build was cooked without the street"):format(
    #looked > 0 and table.concat(looked, ", ") or "none"), ""
end)

local started = street_stage_name and step("starts and answers", function()
  local out, repro = call("game_launch", { timeout_s = 600 })
  if not out:find('"pid"', 1, true) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
  return true, "pid " .. (out:match('"pid"%s*:%s*(%d+)') or "?")
end)

if started then
  local girl
  step("tells him about the heroines", function()
    local out, repro = call("game_state", { girls = 5 })
    girl = out:match('"name"%s*:%s*"(.-)"')
    if not girl then return false, "game_state named no heroine: " .. out:gsub("%s+", " "):sub(1, 200), repro end
    return true, "nearest " .. girl
  end)

  step("walks to her", function()
    local out, repro = call("game_goto", { target = "girl" })
    if out:find('"error"', 1, true) or out:find("^Error", 1, false) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    return true, ""
  end)

  step("talks to her once", function()
    call("game_key", { key = "E" })
    local out, repro = call("game_talk", {})
    if out:find('"error"', 1, true) or out:find("^Error", 1, false) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    -- A line of hers, or the talk state: either way she answered.
    if not out:find("%a") then return false, "she said nothing: " .. out:sub(1, 160), repro end
    return true, (out:gsub("%s+", " "):sub(1, 60))
  end)

  step("saves and loads its own slot", function()
    local out, repro = call("game_call", { path = "/saves", body = { op = "save", slot = args.slot } })
    if out:find('"error"', 1, true) or out:find("^Error", 1, false) then return false, "save: " .. out:gsub("%s+", " "):sub(1, 160), repro end
    local back, brepro = call("game_call", { path = "/saves", body = { op = "load", slot = args.slot } })
    if back:find('"error"', 1, true) or back:find("^Error", 1, false) then return false, "load: " .. back:gsub("%s+", " "):sub(1, 160), brepro end
    return true, "slot " .. args.slot
  end)

  step("takes a screenshot", function()
    local out, repro = call("game_screenshot", {})
    local shot = out:match('([%a]:[^"]-%.png)') or out:match('(%S+%.png)')
    if not shot then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    return true, shot
  end)

  if not args.keep then
    step("stops", function()
      local out, repro = call("game_stop", {})
      if out:find('"error"', 1, true) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
      return true, ""
    end)
  end
end

smoke.finish()
