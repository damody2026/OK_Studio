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
local proc = ok.proc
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

-- 2026-12-15：下面這幾步在「起來之後」那半段從來沒有對著一個真的街區套件跑過（STREET_SOCIAL_GAME_MCP.md
-- 「沒驗過的是起來之後那幾步」），第一次跑就三步全錯，錯的全是這支測試自己：game_state 回的是文字而它找
-- JSON 的 "name"，game_goto 收 girl（1..10）而它給 target，game_talk 的 text 是必填而它沒給。參數照
-- `ok-game-mcp call <工具> --describe` 的實際簽章寫，不照記憶。
local function alive(pid)
  if not pid then return false end
  local r = proc.run({ "tasklist", "/FI", "PID eq " .. pid, "/NH" }, { capture = true })
  return ((r.stdout or "") .. (r.stderr or "")):find("%f[%d]" .. pid .. "%f[%D]") ~= nil
end
local function failed(out) return out:find('"error"', 1, true) or out:find("^Error") or out:find("\nError") end

local game_pid
local started = street_stage_name and step("starts and answers", function()
  local out, repro = call("game_launch", { timeout_s = 600 })
  game_pid = out:match('"pid"%s*:%s*(%d+)')
  if not game_pid then return false, out:gsub("%s+", " "):sub(1, 200), repro end
  return true, "pid " .. game_pid
end)

-- Every CLI call is its own process, so what game_launch / game_select picked is gone by the next call ("no game
-- was picked" on each answer), and game_stop refuses a game this process did not start. The CLI's own way to
-- name the game for one call is OK_GAME_PID (Tools/ok-game-mcp/src/control.rs): from here on every call carries
-- the pid this run started, so each one acts on that game and game_stop may stop it.
if game_pid then
  call = function(tool, payload, port)
    local body = smoke.body(payload)
    local env = { OK_ROOT = pkg, OK_GAME_PID = game_pid, OK_CONTROL_PORT = port }
    local r = proc.run({ mcp, "call", tool, body }, { capture = true, env = env })
    local out = (r.stdout or "") .. (r.ok and "" or (r.stderr or ""))
    return out, ("set OK_ROOT=%s && set OK_GAME_PID=%s%s && %s call %s %s"):format(smoke.win(pkg), game_pid,
      port and (" && set OK_CONTROL_PORT=" .. port) or "", mcp, tool, body)
  end
end

if started then
  -- The heroines appear while they load (「角色載入中 n/11」), so ask a few times before calling it missing.
  -- game_state lists them as text: `  #4 胡桃 stranger favor=0 dist=… place=…` (a name may hold a space).
  local girl, girl_name
  step("tells him about the heroines", function()
    local out, repro
    for _ = 1, 24 do
      out, repro = call("game_state", { girls = 5 })
      local slot, name = out:match("\n%s*#(%d+)%s+(.-)%s+%a+%s+favor=")
      if slot then girl, girl_name = tonumber(slot), name; break end
      proc.run({ "ping", "-n", "6", "127.0.0.1" }, { capture = true })
    end
    if not girl then return false, "game_state listed no heroine in 2 minutes: " .. out:gsub("%s+", " "):sub(1, 300), repro end
    return true, ("nearest #%d %s"):format(girl, girl_name)
  end)

  step("walks to her", function()
    if not girl then return false, "no heroine to walk to (the step above failed)", "" end
    -- game_goto answers 'goto: arrived' only when the final state shows her within 2 m; anything else is a miss.
    -- She keeps her own schedule while he walks: one run ended a 180 s chase with her 271.5 m off in another
    -- building, and the next goto reached her. Two tries; a heroine that is not there fails both.
    local out, repro
    for try = 1, 2 do
      out, repro = call("game_goto", { girl = girl, timeout_s = 240 })
      if not failed(out) and out:find("goto: arrived", 1, true) then
        return true, (out:match("goto: arrived[^\n]*") or "") .. (try > 1 and " (second try)" or "")
      end
    end
    return false, out:gsub("%s+", " "):sub(1, 200), repro
  end)

  step("talks to her once", function()
    if not girl then return false, "no heroine to talk to", "" end
    -- E opens the talk only while she is within reach and he faces her; she may have stepped off since the walk
    -- ended. Ask game_state whether it opened, and walk up again if not.
    local opened
    for _ = 1, 3 do
      call("game_key", { key = "E" })
      if call("game_state", { girls = 1 }):find("talk open=true", 1, true) then opened = true; break end
      call("game_goto", { girl = girl, timeout_s = 60 })
    end
    if not opened then return false, "E did not open a talk with #" .. girl .. " in 3 tries", "" end
    local out, repro = call("game_talk", { text = "你好，今天過得怎麼樣？", timeout_s = 120 })
    if failed(out) then return false, out:gsub("%s+", " "):sub(1, 200), repro end
    -- A line of hers, or the talk state (with no AI the topic menu): either way she answered.
    if not out:find("%S") then return false, "she said nothing: " .. out:sub(1, 160), repro end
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

  -- 「stops」以前看的是 game_stop 的回話裡有沒有 "error"——而一個套件裡起的遊戲不算這個 CLI 行程
  -- launched_here，game_stop 答的是「Error: no game started by this session runs」（沒有引號包的
  -- "error"），遊戲還活著它就報了 ok（2026-12-15，Integ1215E 套件）。而 OK_GAME_PID 不夠：game_stop 的
  -- may_stop 只認 game_select（CLI 每次呼叫都是新行程，選了就沒了）或「這個行程起的」，不看 OK_GAME_PID；
  -- 它認的另一條路是 OK_CONTROL_PORT（點名那個埠，仍只停這個 root 底下的遊戲，ok-game-mcp/src/game.rs
  -- stop()）。所以先從 game_instances 找這個 pid 的 port_street，帶著它呼叫 game_stop，然後**按 pid 查
  -- 行程還在不在**；還在 ⇒ FAIL，並且照樣把它停掉（是這支測試起的，不能留給下一個人）。
  if not args.keep then
    step("stops", function()
      local listing = call("game_instances", {})
      local port = listing:match('"pid"%s*:%s*' .. game_pid .. '%s*,%s*"port_street"%s*:%s*"(%d+)"')
      local out, repro = call("game_stop", {}, port)
      for _ = 1, 40 do
        if not alive(game_pid) then return true, "pid " .. game_pid .. " is gone" end
        proc.run({ "ping", "-n", "2", "127.0.0.1" }, { capture = true })
      end
      proc.run({ "taskkill", "/PID", game_pid, "/F" }, { capture = true })
      for _ = 1, 20 do
        if not alive(game_pid) then break end
        proc.run({ "ping", "-n", "2", "127.0.0.1" }, { capture = true })
      end
      return false, ("pid %s still running 40 s after game_stop (%s); %s"):format(game_pid,
        out:gsub("%s+", " "):sub(1, 120), alive(game_pid) and "taskkill could not end it either" or "killed it so nothing is left behind"), repro
    end)
  end
end

smoke.finish()
