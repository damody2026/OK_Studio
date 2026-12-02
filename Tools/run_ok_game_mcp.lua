-- 启动 ok-game-mcp（`.mcp.json` 跑的就是这一支），但**不直接执行 target/release 里那个档**。
--
-- 为什么要多这一层：`.mcp.json` 原本写 `cargo run --release`，于是每个 session 的 MCP server 都执行
-- `Tools/ok-game-mcp/target/release/ok-game-mcp.exe` 本人。同一棵树开着两个 session，那个档就被两个
-- 执行中的 process 占住，谁想重建都是 `存取被拒 (os error 5)`：E 组、c-conquest、F 组自己都撞过，
-- 而且撞上的时候别人刚提交的修正（例如 `game_goto` 走不到就立刻回报）谁也拿不到。
--
-- 做法：建好之后把 exe **复制**到 `Saved/OKControl/mcp/ok-game-mcp-<槽号>.exe`，执行那一份副本。
-- 于是 `target/release/ok-game-mcp.exe` 只有 cargo 会写、没有人在执行它，**别人的 server 正在跑的时候
-- 一样建得动、换得到版本**，不必停任何人的程序（使用者的硬规矩：只停自己启动的 PID）。
--
-- 槽号是「第一个能成功覆盖的号码」：正在被执行的副本覆盖不了（同一个 os error 5），跳过它换下一个，
-- 所以并行几个 server 就只会有几份副本，不会越积越多，也不必去猜哪一份还有人在用。
--
-- 协定在 stdout 上，所以**这支脚本一个字都不准写到 stdout**：自己的话、cargo 的话都走 stderr。
-- 相关：Docs/STREET_SOCIAL_GAME_MCP.md、Docs/ERROR_LOG.md 2026-12-02。
local ok = require("ok")
local path, proc = ok.path, ok.proc

local MANIFEST = "Tools/ok-game-mcp/Cargo.toml"
local BUILT = ok.root .. "/Tools/ok-game-mcp/target/release/ok-game-mcp.exe"
local COPIES = ok.root .. "/Saved/OKControl/mcp"
local SLOTS = 16

local function say(fmt, ...)
  io.stderr:write("[run_ok_game_mcp] ", select("#", ...) > 0 and fmt:format(...) or fmt, "\n")
end

-- cargo 的进度走 stderr，stdout 丢掉：协定在 stdout 上，一个字都不能混进去。
local function build()
  local r = proc.run({ "cargo", "build", "--release", "-j", "8", "--quiet", "--manifest-path", MANIFEST },
    { cwd = ok.root, stdout_file = "NUL", env = { CARGO_BUILD_JOBS = "8" } })
  if r.ok then return true end
  -- 建不起来但已经有一支建好的：照旧版开起来，把话讲明。没有的话就真的没救了。
  if path.is_file(BUILT) then
    say("cargo build 失败（%d），拿现有的 %s 开（它可能是旧版）", r.code, BUILT)
    return true
  end
  say("cargo build 失败（%d），而且 %s 不存在", r.code, BUILT)
  return false
end

-- 取一个能用的副本路径：从 1 号试到 SLOTS 号，第一个能成功复制过去的就是我们的。
-- 覆盖不了的那些正被别的 server 执行着，跳过，不碰它们。
local function take_slot()
  path.mkdir(COPIES, true)
  for i = 1, SLOTS do
    local dst = ("%s/ok-game-mcp-%d.exe"):format(COPIES, i)
    if pcall(path.copy, BUILT, dst) then return dst end
  end
  return nil
end

return ok.main(function()
  if not build() then return 1 end
  local exe = take_slot()
  if not exe then
    say("%d 个副本槽全被占住了，直接执行 %s（那会让别人重建不了）", SLOTS, BUILT)
    exe = BUILT
  end
  -- stdio 不接管：MCP 的协定就靠这条管子，client 的 stdin/stdout 直接传给副本。
  local r = proc.run({ exe, table.unpack(arg or {}) }, { cwd = ok.root })
  if exe ~= BUILT then pcall(path.remove, exe, true) end
  return r.code
end)
