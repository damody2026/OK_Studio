-- 一支腳本裡跑兩次，不可以靜靜共用一個 log 檔：Tools\lua\lua.exe Tools\tests\test_run_log_names.lua（在專案根目錄跑）
--
-- 出過的事（2026-12-08，臂 E 那一輪）：一支腳本建置三次、三次寫同一個 log，於是 automation 真正跑在上面的那次
-- 建置的 `action(s)` 那一行被後面兩次蓋掉。**沒有任何一步失敗、也沒有任何一句話** —— 兩次都 exit 0 ——
-- 而驗證行要求的那一句（「automation 的綠與建置的綠取自同一趟」）事後按構造答不出來。
-- 2026-12-16 用 ok.proc.run 再量一次：第二趟之後 `BUILD-1 54 action(s) Link OpenKoikatsu.exe` 整行不在檔裡了，
-- 而第二趟的 stderr 是 nil。規矩在 Docs/MEASUREMENT_RULES.md 「一個會被覆寫的 log 檔…」。
--
-- 這支釘的是修法的兩半：ok.path.fresh（給每一趟自己的名字）與 ok.proc.run 的 no_clobber（撞上就停，不要覆寫）。
-- 反面臂，每一條都跑過、都讀了它的訊息（2026-12-16）：
--   * 讓 fresh() 原樣回傳參數 → `第二個名字不是第一個`，兩次都拿到 build.log。
--   * 拿掉 proc.run 裡那段 no_clobber 檢查 → `既有的 log 不會被靜靜覆寫`：那一趟回 0，檔裡只剩第二行
--     —— 那正是這支測試存在的理由。
--   * 讓 no_clobber 連 append=true 也擋 → `append 仍然放行`。

local ok = require "ok"
local path, proc = ok.path, ok.proc
local T = ok.test.suite("run log names")

local dir = path.join(os.getenv("TEMP") or ".", "ok-log-names-" .. tostring(os.time()))
path.mkdir(dir, true)

T:case("fresh gives every run its own name", function(t)
  local log = path.join(dir, "build.log")
  local first = path.fresh(log)
  t:eq(first, log, "沒被用過的名字原樣回來")
  path.write_text(first, "BUILD-1 54 action(s)\n")
  local second = path.fresh(log)
  t:ne(second, first, "第二個名字不是第一個")
  t:truthy(second:find("build%-2%.log$") ~= nil, "它編號在 stem 上、副檔名留著：" .. second)
  path.write_text(second, "BUILD-2 3 action(s)\n")
  t:contains(path.read_text(first), "BUILD-1", "第一趟那一行還讀得到")
end)

T:case("no_clobber stops before the overwrite, and says which file", function(t)
  local log = path.join(dir, "guarded.log")
  path.write_text(log, "BUILD-1 54 action(s) Link OpenKoikatsu.exe\n")
  local err = t:raises(function()
    proc.run({ "cmd.exe", "/c", "echo", "BUILD-2" }, { stdout_file = log, merge = true, no_clobber = true })
  end, "guarded%.log", "既有的 log 不會被靜靜覆寫，而且訊息要指名是哪個檔")
  t:contains(tostring(type(err) == "table" and err.msg or err), "refusing to overwrite")
  t:contains(path.read_text(log), "BUILD-1", "而第一趟那一行活著")
end)

T:case("appending is still allowed", function(t)
  local log = path.join(dir, "appended.log")
  path.write_text(log, "BUILD-1\n")
  local r = proc.run({ "cmd.exe", "/c", "echo", "BUILD-2" },
    { stdout_file = log, merge = true, no_clobber = true, append = true })
  t:eq(r.code, 0, "append 仍然放行")
  local body = path.read_text(log)
  t:contains(body, "BUILD-1")
  t:contains(body, "BUILD-2")
end)

T:run()
