-- Tools\lua\lua.exe Tools\tests\test_ok_game_mcp_launcher.lua   (from the project root)
--
-- 守门测：`.mcp.json` 启动 MCP server 的那条路，必须让「别人正在用 server 的时候」还能重建换版。
-- 机制只有一句话：**执行副本，不执行 cargo 要写的那个档**。这里把那句话测出来，用 `lua.exe` 当替身，
-- 不动真的 ok-game-mcp.exe，也不碰任何 session 正在跑的程序（只停自己启动的 pid）。
--
-- 两面都测：
--   * 直接执行那个档（旧写法 `cargo run` 的效果）→ 那个档被锁住，写不了，这就是 `os error 5`。
--   * 执行它的副本（现在的写法）→ 原档没被锁，cargo 重建得动。
-- 相关：Tools/run_ok_game_mcp.lua、Docs/ERROR_LOG.md 2026-12-02。
local ok = require "ok"
local T = ok.test.suite("ok_game_mcp_launcher")
local path, proc = ok.path, ok.proc

local STAND_IN = ok.root .. "/Tools/lua/lua.exe"
local DIR, pids

-- 开一支活着的 process（替身只是坐在那里睡），记下 pid，测完自己停掉。
local function start(exe)
  local pid = proc.spawn({ exe, "-e", "require('okfs').sleep(30)" },
    { cwd = ok.root, stdout_file = "NUL", stderr_file = "NUL", hide = true })
  pids[#pids + 1] = pid
  ok.fs.sleep(0.8) -- 让它真的把档开起来
  return pid
end

-- cargo 要做的事就是覆盖那个档：能不能用写入权限打开它，就是能不能重建。
local function writable(p)
  local h = io.open((p:gsub("/", "\\")), "r+b")
  if not h then return false end
  h:close()
  return true
end

T:setup(function()
  DIR = (os.getenv("TEMP") or "."):gsub("\\", "/") .. "/ok_mcp_launcher_" .. os.time() .. "_" .. math.random(1000, 9999)
  pids = {}
  path.mkdir(DIR, true)
  -- lua.exe 要旁边那几支 dll 才起得来；替身只是「一支活着的 exe」，内容是什么无关。
  for _, f in ipairs(path.glob(ok.root .. "/Tools/lua", "*.dll")) do path.copy(f, DIR) end
end)

T:teardown(function()
  for _, pid in ipairs(pids) do proc.run({ "taskkill", "/PID", tostring(pid), "/F" }, { quiet = true }) end
  ok.fs.sleep(0.6)
  pcall(path.rmtree, DIR)
end)

-- 反面测试：旧写法为什么会卡住。直接执行那个档，它就被锁住，cargo 覆盖不了。
T:case("执行那个档本人，它就重建不了", function(t)
  local exe = DIR .. "/stand-in.exe"
  path.copy(STAND_IN, exe)
  t:truthy(writable(exe), "没人执行的时候当然写得了")
  start(exe)
  t:falsy(writable(exe), "正在被执行的 exe 居然还能用写入权限打开：这个检查测不到锁，换一种测法")
end)

-- 正面：执行副本，原档没被锁。这就是 run_ok_game_mcp.lua 在做的事。
T:case("执行副本，原档照样重建得动", function(t)
  local src, copy = DIR .. "/keep.exe", DIR .. "/keep-1.exe"
  path.copy(STAND_IN, src)
  path.copy(src, copy)
  start(copy)
  t:falsy(writable(copy), "副本自己应该被锁住（它才是在跑的那一份）")
  t:truthy(writable(src), "执行副本却锁住了原档：那就等于没解决，cargo 还是重建不了")
end)

-- 槽号的意思：被占住的号码覆盖不了，跳过换下一个，所以并行几个 server 就只有几份副本。
T:case("被占住的副本槽会被跳过", function(t)
  local src, taken = DIR .. "/slots.exe", DIR .. "/slots-1.exe"
  path.copy(STAND_IN, src)
  path.copy(src, taken)
  start(taken)
  t:falsy(pcall(path.copy, src, taken), "占住的槽应该复制不过去")
  t:truthy(pcall(path.copy, src, DIR .. "/slots-2.exe"), "下一个槽应该拿得到")
end)

-- 这条机制写在 .mcp.json 里才算数：它不能再直接跑那个 exe，也不能用 `cargo run`。
T:case(".mcp.json 走的是启动器", function(t)
  local conf = ok.read_json(ok.root .. "/.mcp.json")
  local server = conf.mcpServers and conf.mcpServers["ok-game"]
  t:truthy(server ~= nil, ".mcp.json 里没有 ok-game")
  local line = (server.command or "") .. " " .. table.concat(server.args or {}, " ")
  t:truthy(line:find("run_ok_game_mcp.lua", 1, true) ~= nil,
    "ok-game 应该由 Tools/run_ok_game_mcp.lua 启动，现在是：" .. line)
  t:is_nil(line:find("cargo run", 1, true),
    "`cargo run` 会执行 target/release 里那个档本人，别人就重建不了：" .. line)
  t:truthy(path.is_file(ok.root .. "/Tools/run_ok_game_mcp.lua"), "启动器不在")
end)

T:run()
