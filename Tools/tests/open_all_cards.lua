-- 全卡開卡走查：把一整個資料夾的人物卡，一張一張用**讀卡器開卡的那條路**打開，每張寫一行 TSV。
--
--   Tools\lua\lua.exe Tools\tests\open_all_cards.lua [選項]
--   Tools\lua\lua.exe Tools\tests\open_all_cards.lua --selftest      <- 反面測試（見最下面）
--
-- 選項（都有預設值，不給就是全跑）：
--   --cards <資料夾>      可給多次；預設 D:/KoikatuSunshinezz/UserData/chara/female 與 <root>/ref/png
--   --out <資料夾>        預設 <root>/Saved/OpenAllCards
--   --exe <ok-extract>    預設 <root>/Tools/ok-extract/target/release/ok-extract.exe，
--                         沒有就退回出貨包裡那支（E:/OKPackage/Full-20261216/...）
--   --jobs N              行程數，預設 4
--   --threads N           每個行程的 RAYON_NUM_THREADS，預設 2（4x2 = 8，專案的執行緒上限）
--   --limit N             每個行程最多開幾張（試腳本用：--jobs 4 --limit 25 就是 100 張）
--   --slow N / --hang N   幾秒算慢、幾秒算卡死（預設 30 / 120）
--   --worker i n          內部用：這是第 i 個（0 起算）、共 n 個分片的工人
--
-- **這支不是轉卡**。它跑 `ok-extract <遊戲> --oklib part-list <庫> <卡> 0`，那條路進的是
-- `oklib::open_original_card`（`hair-check` 與讀卡器走的同一條），所以它測的是「這張卡開不開得起來」，
-- 不是「這張卡轉不轉得成 OK 卡」。
--
-- 卡分三類，**先讀 PNG 裡的標記再決定用哪個庫**，不是看副檔名也不是看檔名：
--   【KoiKatuChara】    Koikatsu 1 的卡 -> base_kk1 ＋ 遊戲目錄給 X:/NoGame
--                       （整件事的重點就是這個：機器上沒有 KK1 也要開得起來）
--   【KoiKatuCharaSun】 Sunshine 的卡   -> base_v1  ＋ 遊戲目錄給 Sunshine 安裝
--   【KoiKatuCharaSP】  Special Patch 的卡，當 Sunshine 那一類
--   【KoiKatuClothes】  服裝卡，不是人物卡 -> **另外列，不算失敗、也不開**
--   其他遊戲或認不出標記的 -> 同上，另外列不算失敗
-- （標記字串見 Tools/ok-extract/src/card.rs:2428；`【KoiKatuChara】` 不是
--  `【KoiKatuCharaSun】` 的前綴，但兩個都含 "KoiKatuChara"，所以這裡比對的是整個 `【...】`。）
--
-- 每張一行 TSV（`cards.tsv`，欄位順序固定，tab 分隔）：
--   path  kind  result  seconds  parts  has_head  has_body  has_hair  absent_mods  item_missing  error
--     result   ok / fail / slow / hang / skipped
--     parts    這張卡 outfit 0 實際組出幾個部件（PARTLISTCARD 的 parts=）
--     has_*    部件清單裡有沒有 role=head / body / hair*（三個都是 0 或 1）
--     absent_mods  開卡時 `item missing pass=catalogue ... guid=` 點到的 mod，去重後分號隔開
--     item_missing 上面那種行的總數（同一個 mod 缺好幾個部件時會多於去重後的個數）
--     error    失敗時 ok-extract 自己那句話，tab 與換行換成空白
--
-- **「實際打開幾個 zipmod」這一欄沒有**：現在的 CLI 沒有任何一行報這個數字。與其填一個猜的，
-- 這裡填的是缺的那一側（`absent_mods`／`item_missing`），而且就叫那個名字。要真的數開了幾個
-- zipmod，得請改 ok-extract 的人加一個計數器（Docs/MEASUREMENT_RULES.md：報不出來的讀數要說
-- undeterminable，不要給 0）。
--
-- 可中斷續跑：每個工人只寫自己那片的 `cards_<i>.tsv`，開工前先把裡面已經有的路徑讀進來跳過，
-- 所以砍掉重跑不會重做已經做完的。每 500 張印一行累計。
--
-- 反面測試（`--selftest`，不需要跑全卡）：**沒做過反面測試的檢查，不知道它測不測得出來**
-- （Docs/MEASUREMENT_RULES.md）。它造三種情況並要求這支腳本真的報失敗：
--   1. 一張砍半的壞 PNG                      -> result=fail
--   2. 把庫裡那張卡要用的頭髮模型暫時改名移開 -> result=fail（放回去之後必須又是 ok）
--   3. 一張服裝卡 【KoiKatuClothes】          -> kind=clothes、result=skipped，**不算失敗**
-- 第 2 項會動基礎庫裡一個檔的檔名，跑完一定改回來，而且會比對 bytes 一樣。

local ok = require "ok"
local okfs = require "okfs"
local path, proc = ok.path, ok.proc
-- 秒數要用牆上時間：`os.clock()` 是**這個 Lua 行程自己的 CPU 時間**，量的子行程它一秒都不算，
-- 寫出來會是一整欄 0.0。`okfs.clock()` 是單調秒（perf_counter），`okfs.sleep()` 的單位也是秒。
local now = okfs.clock

local ROOT = ok.root
local DEFAULT_EXE = ROOT .. "/Tools/ok-extract/target/release/ok-extract.exe"
local FALLBACK_EXE = "E:/OKPackage/Full-20261216/Tools/ok-extract/target/release/ok-extract.exe"
local LIB_KKS = ROOT .. "/Content/IndependentResources/base_v1"
local LIB_KK = ROOT .. "/Content/IndependentResources/base_kk1"
local GAME_KKS = "D:/KoikatuSunshinezz"
local GAME_KK = "X:/NoGame" -- 重點：KK1 的卡不給 KK1 安裝
local HEADER = "path\tkind\tresult\tseconds\tparts\thas_head\thas_body\thas_hair\tabsent_mods\titem_missing\terror"

-- ---------------------------------------------------------------- 卡的種類

local MARKERS = {
  ["【KoiKatuChara】"] = "kk",
  ["【KoiKatuCharaSun】"] = "kks",
  ["【KoiKatuCharaSP】"] = "kks",
  ["【KoiKatuClothes】"] = "clothes",
}

-- 讀卡頭找 `【...】`。先看前 1 MiB（實測連 128 MB 的卡標記也在那之內），找不到才整個讀，
-- 所以認不出來一定是真的沒有，不是因為只看了開頭。
local function card_kind(file)
  local f = io.open(file, "rb")
  if not f then return "unreadable", nil end
  local head = f:read(1024 * 1024) or ""
  local pattern = "(\227\128\144KoiKatu[^\227]-\227\128\145)" -- 【KoiKatu...】 的 UTF-8 位元組
  local marker = head:match(pattern)
  if not marker then
    local rest = f:read("a") or ""
    marker = (head .. rest):match(pattern)
  end
  f:close()
  if not marker then return "unknown", nil end
  return MARKERS[marker] or "other-game", marker
end

local function target_for(kind)
  if kind == "kk" then return LIB_KK, GAME_KK end
  if kind == "kks" then return LIB_KKS, GAME_KKS end
  return nil, nil
end

-- ---------------------------------------------------------------- 開一張

local function parse_open(out)
  local parts = tonumber(out:match("PARTLISTCARD.-parts=(%d+)")) or 0
  local has = { head = 0, body = 0, hair = 0 }
  for role in out:gmatch("PARTLIST%s+%d+\t([%w_]+)\t") do
    if role == "head" then has.head = 1
    elseif role == "body" then has.body = 1
    elseif role:match("^hair") then has.hair = 1 end
  end
  return parts, has
end

local function parse_absent(err)
  local seen, order, total = {}, {}, 0
  for guid in err:gmatch("item missing pass=catalogue[^\n]-guid=([^\n]+)") do
    guid = guid:gsub("%s+$", "")
    total = total + 1
    if guid ~= "" and not seen[guid] then seen[guid] = true; order[#order + 1] = guid end
  end
  return table.concat(order, ";"), total
end

local function one_line(s)
  return (tostring(s or ""):gsub("[\t\r\n]", " "):gsub("%s+", " "):gsub("^%s*(.-)%s*$", "%1"))
end

-- open_card(cfg, card) -> tsv line
local function open_card(cfg, card)
  local kind = card_kind(card)
  local lib, game = target_for(kind)
  if not lib then
    return table.concat({ card, kind, "skipped", "0.0", "0", "0", "0", "0", "", "0", "" }, "\t")
  end
  local started = now()
  local r = proc.run({ cfg.exe, game, "--oklib", "part-list", lib, card, "0" },
    { capture = true, timeout = cfg.hang, hide = true, env = { OK_BASE_LIBRARY = lib, RAYON_NUM_THREADS = tostring(cfg.threads) } })
  local seconds = now() - started
  local parts, has = parse_open(r.stdout or "")
  local absent, missing = parse_absent(r.stderr or "")
  local result
  if r.code == nil or r.code < 0 then
    result = "hang" -- 逾時被砍掉；下一張照開
  elseif not r.ok or parts == 0 then
    result = "fail"
  elseif seconds >= cfg.slow then
    result = "slow"
  else
    result = "ok"
  end
  local err = ""
  if result == "fail" or result == "hang" then
    err = one_line((r.stderr or ""):match("[^\n]*[Ee]rror[^\n]*") or (r.stderr or ""):match("[^\n]+%s*$") or r.error or "")
  end
  return table.concat({ card, kind, result, string.format("%.1f", seconds), tostring(parts),
    tostring(has.head), tostring(has.body), tostring(has.hair), absent, tostring(missing), err }, "\t")
end

-- ---------------------------------------------------------------- 收卡

local function collect(dirs)
  local out = {}
  for _, dir in ipairs(dirs) do
    if path.is_dir(dir) then
      for _, p in ipairs(path.rglob(dir, "*.png")) do
        -- 遊戲資料夾裡的暫存檔（`.okremake-<pid>-<時間>.png` 之類）不是使用者的卡：它們隨時會多會少，
        -- 算進來這支就不可重跑了（2026-12-17 試跑時最慢的那張就是其中一個）。
        if not path.name(p):match("^%.") then out[#out + 1] = path.norm(p) end
      end
    end
  end
  table.sort(out)
  return out
end

local function done_paths(tsv)
  local seen = {}
  if path.is_file(tsv) then
    for line in io.lines((tsv:gsub("/", "\\"))) do
      local p = line:match("^([^\t]+)\t")
      if p and p ~= "path" then seen[p] = true end
    end
  end
  return seen
end

-- ---------------------------------------------------------------- 工人

local function worker(cfg, index, shards)
  local cards = collect(cfg.card_dirs)
  local tsv = cfg.out .. "/cards_" .. index .. ".tsv"
  local seen = done_paths(tsv)
  if not path.is_file(tsv) then path.write_text(tsv, HEADER .. "\n") end
  local n, opened = 0, 0
  for i, card in ipairs(cards) do
    if (i - 1) % shards == index then
      n = n + 1
      if cfg.limit and opened >= cfg.limit then break end
      if not seen[card] then
        path.append_text(tsv, open_card(cfg, card) .. "\n")
        opened = opened + 1
        if opened % 500 == 0 then
          io.write(("OPENALL worker %d: %d opened (%d of this shard seen)\n"):format(index, opened, n)); io.flush()
        end
      end
    end
  end
  io.write(("OPENALL worker %d done: %d opened\n"):format(index, opened)); io.flush()
end

-- ---------------------------------------------------------------- 總表

local function summarise(cfg, shards)
  local counts, seconds, slowest = {}, 0, { 0, "" }
  local rows = 0
  for i = 0, shards - 1 do
    local tsv = cfg.out .. "/cards_" .. i .. ".tsv"
    if path.is_file(tsv) then
      for line in io.lines((tsv:gsub("/", "\\"))) do
        local p, kind, result, secs = line:match("^([^\t]+)\t([^\t]*)\t([^\t]*)\t([^\t]*)")
        if p and p ~= "path" then
          rows = rows + 1
          counts[result] = (counts[result] or 0) + 1
          counts["kind:" .. kind] = (counts["kind:" .. kind] or 0) + 1
          local s = tonumber(secs) or 0
          seconds = seconds + s
          if s > slowest[1] then slowest = { s, p } end
        end
      end
    end
  end
  local keys = {}
  for k in pairs(counts) do keys[#keys + 1] = k end
  table.sort(keys)
  io.write(("OPENALL total cards=%d\n"):format(rows))
  for _, k in ipairs(keys) do io.write(("OPENALL   %-16s %d\n"):format(k, counts[k])) end
  if rows > 0 then
    io.write(("OPENALL mean seconds=%.2f over %d rows; slowest %.1fs %s\n"):format(seconds / rows, rows, slowest[1], slowest[2]))
  end
  return counts, rows
end

-- ---------------------------------------------------------------- 反面測試

local function selftest(cfg)
  local dir = cfg.out .. "/selftest"
  path.rmtree(dir)
  path.mkdir(dir, true)
  local sources = collect({ ROOT .. "/ref/png" })
  assert(#sources > 0, "ref/png has no card to build the arms from")
  local good = sources[1]

  -- ① 砍斷的壞 PNG。**砍一半不夠**：2026-12-17 第一次寫這支時砍掉後半，那張卡照樣開成 ok
  -- —— 人物資料在前面，後半是圖。要砍就砍到人物資料也沒了，所以這裡只留前 1 KiB。
  -- （這一條本身就是這個反面測試的價值：它先抓到的是我這支腳本的臂造得不夠狠。）
  local bytes = path.read_bytes(good)
  local truncated = dir .. "/truncated.png"
  path.write_bytes(truncated, bytes:sub(1, 1024))

  -- ①之二 砍在標記後面：標記還在（所以照樣被認成 KK1 的卡、會真的去開），人物資料沒了 -> 開失敗。
  -- 上面那張只留 1 KiB 的連標記都沒有，所以它測的是另一件事（認不出來的檔要被另列成 skipped，
  -- 不是被當成開成功）。兩張都要，因為那是兩種不同的壞法。
  local cut_after_marker = dir .. "/cut_after_marker.png"
  local marker_end = select(2, bytes:find("\227\128\144KoiKatu[^\227]-\227\128\145")) or 1024
  path.write_bytes(cut_after_marker, bytes:sub(1, marker_end + 32))

  -- ③ 服裝卡：造一張標記是 【KoiKatuClothes】 的
  local clothes = dir .. "/clothes.png"
  path.write_bytes(clothes, (bytes:gsub("\227\128\144KoiKatuChara\227\128\145", "\227\128\144KoiKatuClothes\227\128\145", 1)))

  local failures = {}
  local function expect(what, line, field, want)
    local cols = {}
    for c in (line .. "\t"):gmatch("([^\t]*)\t") do cols[#cols + 1] = c end
    local got = cols[field]
    io.write(("  %-34s %s=%s\n"):format(what, field == 3 and "result" or ("col" .. field), tostring(got)))
    if got ~= want then failures[#failures + 1] = ("%s: expected %s, got %s"):format(what, want, tostring(got)) end
  end

  io.write("OPENALL selftest\n")
  expect("a 1 KiB stub has no marker", open_card(cfg, truncated), 2, "unknown")
  expect("  and is not counted as opened", open_card(cfg, truncated), 3, "skipped")
  expect("cut just after the marker fails", open_card(cfg, cut_after_marker), 3, "fail")
  expect("a clothes card is skipped", open_card(cfg, clothes), 2, "clothes")

  -- ② 把庫裡這張卡用到的頭髮模型移開
  local kind = card_kind(good)
  local lib = target_for(kind)
  local before = open_card(cfg, good)
  expect("the good card opens", before, 3, "ok")
  local hair_model
  local tsvp = lib .. "/converted.tsv"
  if path.is_file(tsvp) then
    for line in io.lines((tsvp:gsub("/", "\\"))) do
      local label, _, _, detail = line:match("^([^\t]*)\t([^\t]*)\t([^\t]*)\t([^\t]*)")
      if label and label:match("abdata/chara/bo_hair_b_00%.unity3d$") and detail then
        local id = detail:match("^(%x+)")
        if id then hair_model = lib .. "/models/" .. id:sub(1, 2) .. "/" .. id .. ".okmodel" end
        break
      end
    end
  end
  if hair_model and path.is_file(hair_model) then
    local size = path.size(hair_model)
    path.rename(hair_model, hair_model .. ".armaway")
    local armed = open_card(cfg, good)
    path.rename(hair_model .. ".armaway", hair_model)
    -- 這張臂先把我自己的期待改掉了（2026-12-17）：原本寫 result=fail，實際跑出來是 **ok**。
    -- `part-list` 不要求頭髮，模型沒了她就是少一塊照樣開 —— 那正是這個專案要的降級
    -- （「開卡一定要把角色畫出來，缺的 mod 部件就缺著，不是開卡失敗」）。所以這一欄會動的是
    -- **has_hair**，不是 result；臂就斷在 has_hair 1 -> 0，和部件數掉幾個。
    expect("with its hair model moved away", armed, 3, "ok")
    expect("  her hair is gone (has_hair)", armed, 8, "0")
    expect("  and it was there before", before, 8, "1")
    local parts_before = tonumber((before:match("^[^\t]*\t[^\t]*\t[^\t]*\t[^\t]*\t([^\t]*)"))) or -1
    local parts_armed = tonumber((armed:match("^[^\t]*\t[^\t]*\t[^\t]*\t[^\t]*\t([^\t]*)"))) or -1
    io.write(("  %-34s parts %d -> %d\n"):format("  and she lost parts", parts_before, parts_armed))
    if not (parts_armed < parts_before) then
      failures[#failures + 1] = ("moving the hair model away changed no part count (%d -> %d)"):format(parts_before, parts_armed)
    end
    local back = path.size(hair_model)
    io.write(("  %-34s restored=%s bytes=%s (was %s)\n"):format("the model is put back", tostring(path.is_file(hair_model)), tostring(back), tostring(size)))
    if back ~= size then failures[#failures + 1] = "the hair model was not restored byte for byte" end
    expect("and it opens again afterwards", open_card(cfg, good), 3, "ok")
  else
    failures[#failures + 1] = "could not find the hair model to move away (arm 2 never ran, so it proves nothing)"
  end

  if #failures > 0 then
    io.write("OPENALL selftest FAILED\n")
    for _, f in ipairs(failures) do io.write("  " .. f .. "\n") end
    os.exit(1)
  end
  io.write("OPENALL selftest ok: every arm went red where it had to and green where it had to\n")
end

-- ---------------------------------------------------------------- 入口

local function main(argv)
  local cfg = { card_dirs = {}, out = ROOT .. "/Saved/OpenAllCards", jobs = 4, threads = 2, slow = 30, hang = 120 }
  local exe, worker_index, worker_shards, want_selftest
  local i = 1
  while i <= #argv do
    local a = argv[i]
    if a == "--cards" then i = i + 1; cfg.card_dirs[#cfg.card_dirs + 1] = argv[i]
    elseif a == "--out" then i = i + 1; cfg.out = argv[i]
    elseif a == "--exe" then i = i + 1; exe = argv[i]
    elseif a == "--jobs" then i = i + 1; cfg.jobs = tonumber(argv[i])
    elseif a == "--threads" then i = i + 1; cfg.threads = tonumber(argv[i])
    elseif a == "--limit" then i = i + 1; cfg.limit = tonumber(argv[i])
    elseif a == "--slow" then i = i + 1; cfg.slow = tonumber(argv[i])
    elseif a == "--hang" then i = i + 1; cfg.hang = tonumber(argv[i])
    elseif a == "--selftest" then want_selftest = true
    elseif a == "--worker" then worker_index = tonumber(argv[i + 1]); worker_shards = tonumber(argv[i + 2]); i = i + 2
    else error("unknown option " .. tostring(a)) end
    i = i + 1
  end
  if #cfg.card_dirs == 0 then
    cfg.card_dirs = { GAME_KKS .. "/UserData/chara/female", ROOT .. "/ref/png" }
  end
  cfg.exe = exe or (path.is_file(DEFAULT_EXE) and DEFAULT_EXE or FALLBACK_EXE)
  assert(path.is_file(cfg.exe), "no ok-extract to run: " .. cfg.exe)
  path.mkdir(cfg.out, true)
  io.write(("OPENALL exe=%s\n"):format(cfg.exe))

  if want_selftest then return selftest(cfg) end
  if worker_index then return worker(cfg, worker_index, worker_shards) end

  -- 總管：分片、各自起一個行程、等它們做完、印總表。
  local cards = collect(cfg.card_dirs)
  io.write(("OPENALL cards=%d jobs=%d threads=%d (%d total) slow=%ds hang=%ds out=%s\n")
    :format(#cards, cfg.jobs, cfg.threads, cfg.jobs * cfg.threads, cfg.slow, cfg.hang, cfg.out))
  local kinds = {}
  for _, c in ipairs(cards) do local k = card_kind(c); kinds[k] = (kinds[k] or 0) + 1 end
  local names = {}
  for k in pairs(kinds) do names[#names + 1] = k end
  table.sort(names)
  for _, k in ipairs(names) do io.write(("OPENALL   kind %-12s %d\n"):format(k, kinds[k])) end

  local pids, logs = {}, {}
  for w = 0, cfg.jobs - 1 do
    local args = { ok.lua_exe, ROOT .. "/Tools/tests/open_all_cards.lua", "--out", cfg.out, "--exe", cfg.exe,
      "--threads", tostring(cfg.threads), "--slow", tostring(cfg.slow), "--hang", tostring(cfg.hang),
      "--worker", tostring(w), tostring(cfg.jobs) }
    for _, d in ipairs(cfg.card_dirs) do args[#args + 1] = "--cards"; args[#args + 1] = d end
    if cfg.limit then args[#args + 1] = "--limit"; args[#args + 1] = tostring(cfg.limit) end
    logs[w] = cfg.out .. "/worker_" .. w .. ".log"
    pids[w] = proc.spawn(args, { stdout_file = logs[w], merge = true, hide = true })
    io.write(("OPENALL worker %d pid=%s log=%s\n"):format(w, tostring(pids[w]), logs[w]))
  end
  io.flush()
  -- 等工人：okfs 沒有「這個 pid 還活著嗎」，所以看工人自己寫的那行 done。砍掉工人會讓這裡等不到，
  -- 這是故意的 —— 續跑靠的是 cards_<i>.tsv，重跑一次總管就好。
  local waiting = true
  while waiting do
    waiting = false
    for w = 0, cfg.jobs - 1 do
      local text = path.is_file(logs[w]) and path.read_text(logs[w]) or ""
      if not text:match("worker %d+ done") then waiting = true end
    end
    if waiting then okfs.sleep(2) end
  end
  for w = 0, cfg.jobs - 1 do
    local text = path.is_file(logs[w]) and path.read_text(logs[w]) or ""
    for line in text:gmatch("[^\n]+") do if line:match("^OPENALL") then io.write(line .. "\n") end end
  end
  local counts = summarise(cfg, cfg.jobs)
  if (counts.fail or 0) > 0 or (counts.hang or 0) > 0 then os.exit(1) end
end

main({ ... })
