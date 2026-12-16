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
--   --classify-bald      不開新卡，把已經跑出來的 `has_hair=0` 那些用 OK_PROFILE=1 各重開一次，
--                         分成 a 頭髮是飾品／b 缺頭髮 mod／c 待看，寫 `bald_classes.tsv`
--   --recheck-slow        不開新卡，把已經跑出來的 `slow` 那些用 --recheck-threads 條執行緒各重開
--                         一次，寫 `recheck_slow.tsv`（單線程的秒數會偏高，重開還超過才算真的慢）
--   --jobs N              行程數，預設 8
--   --busy-jobs N         偵測到機器上在建置（cargo／rustc／cl／link／UBT／cook）時只讓前 N 個
--                         行程繼續領卡，其餘停在原地等，預設 4。**不砍行程**，整機總數仍 <= 8。
--   --recheck-threads N   --recheck-slow 重開時用幾條執行緒，預設 8
--   --threads N           每個行程的 RAYON_NUM_THREADS，預設 1（4x1 = 4；UE 同時在編譯時整機不能超過 8）
--   --limit N             每個行程最多開幾張（試腳本用：--jobs 4 --limit 25 就是 100 張）
--   --slow N / --hang N   幾秒算慢、幾秒算卡死（預設 30 / 120）
--   --worker i n          內部用：這是第 i 個（0 起算）、共 n 個分片的工人
--
-- **這支不是轉卡**，測的是「這張卡開不開得起來」。每一列是**一次** `--oklib hair-check <卡>`，
-- 那條路進的是 `oklib::open_original_card`，讀卡器開原作卡的同一條；秒數、`OKOPEN archives`
-- 與失敗原文都取自它。
--
-- **為什麼不跑 `part-list`**（2026-12-17 這支先這樣寫過，兩個理由各踩了一次）：
--   1. 它直接呼叫 `session::open`，不經過 `oklib::with_zipmods`，所以永遠不會印總閘的
--      `OKOPEN archives` 那行 —— 換上有計數器的 exe 之後每一張都判 fail，才發現。
--   2. 更要命的是它把**庫自己**當遊戲根目錄傳進去，使用者的 mods 一個都沒掛上：Sunshine 的卡
--      幾乎每張都量成 has_hair=0，而同一張的 hair-check 是 ok、有頭髮。那幾欄量的是「沒有 mods
--      時剩什麼」，不是讀卡器畫什麼。
-- 所以頭／身體／部件數這三欄**現在沒有**，等 `hair-check` 同一次開卡裡多印 `OKPARTS` 再加。
-- 一欄空白比一欄錯的數字好，但兩者都要說出來是哪一種。
--
-- 卡先讀 PNG 裡的標記分類（不是看副檔名也不是看檔名），再決定用哪個庫、跑哪幾個遊戲目錄：
--   【KoiKatuChara】    Koikatsu 1 的卡 -> base_kk1，**兩個遊戲目錄各跑一次、各一列**：
--                       D:/KoikatuSunshinezz（使用者這台機器上真的有的那個安裝，讀卡器就指在那裡）
--                       與 X:/NoGame（連安裝都沒有的那一種）。兩者答案真的不同：實測在 Sunshine
--                       根目錄底下，把 base_kk1 的 bo_hair_b_00 搬走她照樣有頭髮（頭髮改從那棵樹
--                       的 mod 來了），在 X:/NoGame 底下就變光頭。
--   【KoiKatuCharaSun】 Sunshine 的卡   -> base_v1 ＋ D:/KoikatuSunshinezz
--   【KoiKatuCharaSP】  Special Patch 的卡，當 Sunshine 那一類
--   【KoiKatuClothes】  服裝卡，不是人物卡 -> **另外列，不算失敗、也不開**
--   其他遊戲或認不出標記的 -> 同上，另外列不算失敗
-- （標記字串見 Tools/ok-extract/src/card.rs:2428；`【KoiKatuChara】` 不是
--  `【KoiKatuCharaSun】` 的前綴，但兩個都含 "KoiKatuChara"，所以這裡比對的是整個 `【...】`。）
--
-- 每一列一行 TSV（欄位順序固定，tab 分隔）：
--   path  kind  game  result  seconds  open_seconds  parts  has_head  has_body  has_hair  hair_parts
--   absent_mods  item_missing  archives_read  archives_outside  hair_asked  refused  body_default  error
--     game     這一列用的遊戲根目錄（同一張 KK1 的卡會有兩列，就靠這一欄分）
--     result   ok / fail / slow / hang / skipped
--     seconds / open_seconds  這支量到的牆上時間 ／ 開卡自己report的 `OKPARTS seconds=`
--     parts / has_head / has_body  來自 `OKPARTS`。**`OKHAIRCHECK` 不是 ok 時這三欄留白**：
--              那時 OKPARTS 一律寫 0（開卡失敗的規格），而「光頭」在 hair-check 眼裡也算 fail，
--              拿它去判 head=0 會把每一張光頭的卡報成「沒有頭」。量不到就留白，不要寫一個 0 出去。
--     has_hair 這次開卡有沒有畫得出來的頭髮（`OKHAIRCHECK ok`）
--     hair_parts 幾個頭髮部件（`OKPARTS hair=`，退而求其次時數 hair-check 列出來的那串）
--     body_default  開卡用的是預設身體（UncensorSelector 的部件沒掛上），來自 `OKPARTS`
--     absent_mods  開卡時 `item missing pass=catalogue ... guid=` 點到的 mod，去重後分號隔開
--     item_missing 上面那種行的總數（同一個 mod 缺好幾個部件時會多於去重後的個數）
--     archives_read     這次開卡真的開了幾個**不同的** archive（`OKOPEN archives read=`）
--     archives_outside  這次開卡期間**被總閘擋下來**的不同 archive 數（`outside=`）。
--                       **不是 0 就算失敗**，而**這行根本沒印**也算失敗（那支 exe 還沒有計數器）——
--                       空白與 0 是兩件事，不要把空白讀成「量過、是 0」。
--                       注意它不是「讀到但無關」：被擋下來的檔案**並沒有被讀到**。
--     hair_asked        這張卡有沒有要過頭髮卻沒拿到（開卡的 `item missing ... part=hair`）
--     refused  這一列印了幾行 `not read, this card's open does not name it`。
--              **原文連同卡名與遊戲目錄另外存在 `refused.txt`**，要原樣交給寫總閘的人判
--              「閘太緊」還是「真的還有路徑在走樹」—— 不要為了跑完把閘放鬆。
--     error    失敗時 ok-extract 自己那句話，tab 與換行換成空白
--
-- 判定不是只看 `result`：
--   * `has_hair` 是 0 -> **不是失敗，但要列出來**。這支自己的反面測試證過：把庫裡的頭髮模型移開，
--     開卡照樣 ok，變的只有 has_hair。所以光看 result 會放過光頭。總表分成 `no_hair_asked`
--     （卡要過頭髮沒拿到，缺 mod，待查）與 `no_hair_silent`（開卡沒抱怨缺頭髮，和「本來就光頭」
--     一致）。**後者不等於證明她本來就光頭**：這支不印卡自己寫的頭髮編號，所以只能說
--     「開卡沒有抱怨」，不能說「卡上寫的就是沒有」。
--   * `OKHAIRCHECK fail` 有兩種意思，分開讀：說她「bald」的那兩句是**開起來了只是沒頭髮**，
--     其他任何一句才是開不起來。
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
-- 使用者這台機器上**只有 Sunshine 的安裝**，讀卡器的「遊戲目錄」就指在那裡，所以那是 KK1 的卡在
-- 這台機器上實際會走的路（庫給 base_kk1，zipmod 給這棵樹的）。`X:/NoGame` 是「連安裝都沒有」的
-- 那一種，read 會是 0、缺件一大串 —— 它是另一個問題，不是使用者的電腦，所以 KK1 的卡**兩種都跑、
-- 各一列**（2026-12-17 協調者的判定）。
local GAME_KKS = "D:/KoikatuSunshinezz"
local GAME_NONE = "X:/NoGame"
-- **欄位一律照名字取，不照位置。** ok-extract 的 `OKPARTS` 2026-12-17 一天內改過兩次欄位順序
-- （先是加了 `head_all`／`body_all`／`acc_hair`，順序也跟著換），而這支裡「第 13 欄」散在六個地方，
-- 加一欄就要同步改六處、漏一處就靜靜錯一整批。所以欄名是唯一的來源：`COLUMNS` 定義順序，
-- `IDX` 給名字查位置，`cols()`／`row_of()`／`field()` 全部走它。
local COLUMNS = {
  "path", "kind", "game", "result", "seconds", "open_seconds",
  "parts", "has_head", "has_body", "head_all", "body_all", "has_hair", "hair_parts", "acc_hair",
  "absent_mods", "item_missing", "archives_read", "archives_outside",
  "hair_asked", "refused", "body_default", "hidden_by", "head_mod_guid", "head_meshes", "error",
}
local HEADER = table.concat(COLUMNS, "\t")
local IDX = {}
for i, name in ipairs(COLUMNS) do IDX[name] = i end

-- 一行 TSV -> 具名欄位（名字就是 `COLUMNS` 的名字，加一欄不必改這裡）。
local function cols(line)
  local c = {}
  for v in (line .. "\t"):gmatch("([^\t]*)\t") do c[#c + 1] = v end
  local r = { raw = line }
  for i, name in ipairs(COLUMNS) do r[name] = c[i] or "" end
  r.seconds = tonumber(r.seconds) or 0
  return r
end

-- 一列重新組回 TSV（照 `COLUMNS` 的順序），給各張清單用。
local function row_of(r)
  if r.raw then return r.raw end
  local out = {}
  for i, name in ipairs(COLUMNS) do out[i] = tostring(r[name] or "") end
  return table.concat(out, "\t")
end
-- ---------------------------------------------------------------- 卡的種類

local MARKERS = {
  ["【KoiKatuChara】"] = "kk",
  ["【KoiKatuCharaSun】"] = "kks",
  ["【KoiKatuCharaSP】"] = "kks",
  ["【KoiKatuClothes】"] = "clothes",
}

-- 讀卡頭找 `【...】`。先看前 1 MiB（實測連 128 MB 的卡標記也在那之內），找不到才整個讀，
-- 所以認不出來一定是真的沒有，不是因為只看了開頭。
--
-- **場景卡也帶 `【KoiKatuChara】`**，因為它把每個角色整張嵌在裡面（2026-12-17 走查第一個告警就是
-- 一張放在 `UserData/chara/female/.../场景卡/` 的 Studio 場景卡，開卡 `parse card …: eof i32`）。
-- 那張 10.6 MB 的檔裡有**兩個** `KoiKatuChara` 加一個 `KStudio`，而一張正常的人物卡只有一個。
-- 所以看到 `【KStudio】`（或超過一個角色標記）就當場景卡，不要當人物卡去開 —— 那不是開卡失敗，
-- 是這支拿錯了檔。
-- `deep=false`（清點用）只讀前 1 MiB，**不做場景卡那一問**；`deep=true` 才做，而且只在工人真的要開
-- 那一張之前做。**第一版兩件事都做錯了，而且錯得很貴**（2026-12-17 協調者量到走查停了 12 分鐘）：
--   ① 標記在前 1 MiB 找到之後**還是去讀剩下的**，等於每一張卡都整檔讀 —— 一趟 82 GB。
--   ② 它在續跑鍵**之前**被呼叫，所以每次續跑都把全部 9,591 張重讀一遍，每個工人各一遍。
-- 現在：清點走淺的；工人先看續跑鍵，跳過已做過的（一個位元組都不讀），要開的那張才走深的。
local function card_kind(file, deep)
  local f = io.open(file, "rb")
  if not f then return "unreadable", nil end
  local head = f:read(1024 * 1024) or ""
  local pattern = "(\227\128\144KoiKatu[^\227]-\227\128\145)" -- 【KoiKatu...】 的 UTF-8 位元組
  local marker = head:match(pattern)
  local all = head
  if not marker then
    all = head .. (f:read("a") or "")
    marker = all:match(pattern)
  end
  if marker and deep then
    -- 場景卡的 `【KStudio】` 寫在結尾，角色是一張一張嵌在中間，所以要看整個檔。
    -- 這是一次整讀，但只發生在「這張卡接下來真的要開」的時候 —— 開卡本身也要讀它，
    -- 而開一張要 3～5 秒、讀 10 MB 約 0.05 秒，所以這一讀是開卡成本的百分之一二，不是另一趟 82 GB。
    if all == head then all = head .. (f:read("a") or "") end
    local charas = select(2, all:gsub("\227\128\144KoiKatuChara", ""))
    if all:find("\227\128\144KStudio\227\128\145", 1, true) or charas > 1 then
      f:close()
      return "scene", marker
    end
  end
  f:close()
  if not marker then return "unknown", nil end
  return MARKERS[marker] or "other-game", marker
end

local function lib_for(kind)
  if kind == "kk" then return LIB_KK end
  if kind == "kks" then return LIB_KKS end
  return nil
end

-- 一張卡要開幾次、用哪個遊戲目錄。KK1 的卡兩種都跑（見上面 GAME_KKS/GAME_NONE 的說明）。
local function games_for(kind)
  if kind == "kk" then return { GAME_KKS, GAME_NONE } end
  if kind == "kks" then return { GAME_KKS } end
  return {}
end

-- ---------------------------------------------------------------- 開一張

local function parse_absent(err)
  local seen, order, total = {}, {}, 0
  for guid in err:gmatch("item missing pass=catalogue[^\n]-guid=([^\n]+)") do
    guid = guid:gsub("%s+$", "")
    total = total + 1
    if guid ~= "" and not seen[guid] then seen[guid] = true; order[#order + 1] = guid end
  end
  return table.concat(order, ";"), total
end

-- 開卡結束時 ok-extract 印的 `OKOPEN archives read=<開了幾個不同的> outside=<不相干的>`
-- （`oklib.rs` 走 `profile::line`，**stderr 與 ffi_log 兩邊都寫**，所以 CLI 這邊讀得到）。
-- `nil` 代表**這行根本沒印** —— 那是 exe 太舊，不是 0；兩者判然不同，所以這裡不給預設值。
local function parse_archives(err)
  local read, outside = err:match("OKOPEN archives read=(%d+) outside=(%d+)")
  if not read then return nil, nil end
  return tonumber(read), tonumber(outside)
end

-- `hair-check` 同一次開卡印的那一行（2026-12-17 e-cardload 加的）：
--   OKPARTS<TAB><卡><TAB>head=<TAB>body=<TAB>head_all=<TAB>body_all=<TAB>hair=<TAB>acc_hair=<TAB>parts=
--     <TAB>seconds=<TAB>absent=<TAB>body_default=
-- **`head=`／`body=` 是「有沒有一個可見的」，`head_all=`／`body_all=` 是「有幾個，不管可不可見」。**
-- 這兩件事差很多：`head=0 head_all=3` 是**有頭、被卡片藏起來了**（`KK_InvisibleBody`、Material Editor
-- 的 `Enabled=0`），正常；`head=0 head_all=0` 才是這次開卡真的沒產生頭。第一版只有 `head=`，我把它當
-- 「沒有頭」判了 Lloyd 一次失敗，而那張是作者故意只露衣服與飾品的人偶（2026-12-17）。
-- `absent` 是**使用者該看到的那份完整清單**；這支自己撈 stderr 的 `item missing` 行數兩個都留著，
-- 對不上時才知道是哪一邊在說話。`nil` 代表**這行沒印**（exe 太舊），和「印了、是 0」是兩件事。
-- 欄名一律連著前面的分隔字元一起比對：`hair=` 不能去比到 `acc_hair=`，`body=` 不能比到 `body_default=`。
local function parse_okparts(text)
  local line = text:match("OKPARTS\t[^\n]*")
  if not line then return nil end
  local function num(key) return tonumber(line:match("[\t ]" .. key .. "=(%-?%d+)")) end
  -- 「有沒有載入」那一欄**會改名**：e-cardload 先給的是 `head_all`／`body_all`，協調者要的名字是
  -- `head_loaded`／`body_loaded`，下一支 exe 就會換（2026-12-17 他自己先講的）。只認一個名字的話，
  -- 換 exe 的那一刻這兩欄會**靜靜變成空的** —— 而判失敗那條規則正是看它們。所以兩個名字都認，
  -- 而且**一個都沒有就大聲失敗**（`schema` 標記，由 open_card 判成 fail），不要安靜地少一欄。
  local head_all = num("head_all") or num("head_loaded")
  local body_all = num("body_all") or num("body_loaded")
  return {
    schema = (head_all ~= nil or body_all ~= nil) and "ok" or "no head_all/head_loaded",
    head = num("head"), body = num("body"), head_all = head_all, body_all = body_all,
    hair = num("hair"), acc_hair = num("acc_hair"), parts = num("parts"),
    seconds = tonumber(line:match("[\t ]seconds=([%d%.]+)")),
    absent = (line:match("[\t ]absent=([^\t\n]*)") or ""):gsub("%s+$", ""),
    body_default = num("body_default"),
    -- `hidden_by=<來源>:<數量>`（例如 Lloyd 是 `invisible_body:19`）。來源有 `invisible_body`、
    -- `studio_eye_set`、`acc_state_sync`、`okchara_base_renderer`、`hairdeck_replaced`
    -- （e-cardload 2026-12-17）。**這取代我那個在卡的位元組裡找 `KK_InvisibleBody` 的過渡做法** ——
    -- 那個只認得出五種來源裡的一種。那支 exe 還沒有這欄時才退回去用它。
    hidden_by = line:match("[\t ]hidden_by=([^\t\n]*)"),
  }
end

-- 卡片自己把身體與頭關掉：`KK_InvisibleBody` 的 `Visible` = msgpack false（`0xc2`）。程式早就支援
-- （`card.rs:731 invisible_body`，套用在 `extract.rs:3458`：關掉身體與頭骨底下的 renderer，只畫衣服
-- 與飾品），所以那種卡的 `head=0 body=0` **就是原作的結果**。這裡直接在卡的位元組裡找，不重開卡
-- （協調者 2026-12-17；等 ok-extract 自己印 `hidden_by=` 就改讀那個）。
local function hidden_by_card(card)
  local bytes = path.read_bytes(card)
  if not bytes then return "" end
  local at = bytes:find("KK_InvisibleBody", 1, true)
  if not at then return "" end
  -- 那個欄位後面不遠處的 `Visible` + 0xc2（false）。只在這一小段裡找，免得撞到別的 plugin 的欄位。
  local window = bytes:sub(at, at + 512)
  local v = window:find("Visible", 1, true)
  if v and window:sub(v + 7, v + 7) == "\194" then return "KK_InvisibleBody" end
  return ""
end

local function one_line(s)
  return (tostring(s or ""):gsub("[\t\r\n]", " "):gsub("%s+", " "):gsub("^%s*(.-)%s*$", "%1"))
end

-- 頭／身體那三段判決（協調者 2026-12-17 收緊的版本）。回傳失敗的理由，或 nil = 沒問題。
--   * `head_all==0` 或 `body_all==0`  -> 這次開卡**沒產生**頭或身體
--   * 產生了卻一個可見的都沒有（`head_all>0` 而 `head==0`），而且沒人認帳（`hidden_by` 是空的）
--   * `hidden_by` 有值 -> 作者自己關掉的，正常（`KK_InvisibleBody`、Material Editor 的 `Enabled=0`）
-- **我原本寫成「三個都是 0 才算失敗」，那放過了「有身體、沒有頭」**（協調者指出來的）。
-- 抽成純函式是為了測得起來：`open_card` 裡測不到這三段，只能真的去找那樣的卡。
local function judge_parts(kp, hidden)
  if not kp then return nil end
  for _, part in ipairs({ { "head", kp.head, kp.head_all }, { "body", kp.body, kp.body_all } }) do
    local name, visible, loaded = part[1], part[2], part[3]
    if (loaded or 0) == 0 then
      return ("no %s at all (OKPARTS %s_all=0; nothing was assembled for it)"):format(name, name)
    end
    if (visible or 0) == 0 and (hidden == nil or hidden == "") then
      return ("%s loaded (%s_all=%d) but not one of them is visible, and nothing in the card says it hid them")
        :format(name, name, loaded)
    end
  end
  return nil
end

-- 總閘擋掉一個 archive 時多印的那一行（帶 `asked for by:` 與堆疊前四層）。看到就要原樣交回去，
-- 由寫總閘的人判「閘太緊」還是「真的還有路徑在走樹」—— **不要為了跑完把閘放鬆**。
local function parse_refused(err)
  local all, out, hits = {}, {}, 0
  for l in (err .. "\n"):gmatch("([^\n]*)\n") do all[#all + 1] = l end
  for i, line in ipairs(all) do
    if line:find("not read, this card's open does not name it", 1, true) then
      hits = hits + 1
      -- 這一行，加後面最多五行（`asked for by:` 與堆疊前四層）。
      for j = i, math.min(i + 5, #all) do
        if j > i and all[j]:find("not read, this card's open does not name it", 1, true) then break end
        out[#out + 1] = all[j]
      end
    end
  end
  return out, hits
end

-- `OKHAIRCHECK fail` 有兩種意思，混在一起看會把「光頭」讀成「開不起來」：
--   * `no visible hair part (she is bald)` / `carries HairDeck hair ... but no part of it is visible`
--     -> **開起來了**，只是沒有頭髮可畫。
--   * 其他任何一句 -> 這張卡**開不起來**。
local BALD = { "no visible hair part", "but no part of it is visible" }

-- open_card(cfg, card, game) -> tsv line
local function open_card(cfg, card, game, kind)
  kind = kind or card_kind(card, true)
  local lib = lib_for(kind)
  if not lib then
    return row_of({ path = card, kind = kind, result = "skipped", seconds = "0.0", has_hair = "0", item_missing = "0", hair_asked = "0", refused = "0" })
  end
  -- **`OK_DIAG=1` 整批開著**：分類（頭髮是不是做在頭 mod 的模型裡）要的 `OKHEADMESH` 只有它會印，
  -- 開著就能直接從走查的欄位算，不必事後把光頭那幾百張再開一遍（協調者 2026-12-17 要的）。
  -- 量過代價：四張卡 plain 10.20s / diag 10.79s = **+5.8%**，比第二趟便宜太多。
  local env = { OK_BASE_LIBRARY = lib, RAYON_NUM_THREADS = tostring(cfg.threads), OK_DIAG = "1" }
  -- **只開一次，而且是 `hair-check`。** 原本還多跑一次 `part-list` 去拿頭／身體的 role，那是錯的：
  -- part-list 是 `session::open(&lib, ...)`，遊戲根目錄給的是**庫自己**，使用者的 mods 一個都沒掛上
  -- —— Sunshine 的卡幾乎每張都量成 has_hair=0，而同一張的 hair-check 是 ok、有頭髮。那幾欄量的是
  -- 「沒有 mods 時剩什麼」，不是讀卡器畫什麼（2026-12-17 協調者看 TSV 看出來的）。頭／身體／部件數
  -- 改成讀**同一次開卡**印的 `OKPARTS` 那行（同日 e-cardload 加的），不再多開一次。
  local started = now()
  local r = proc.run({ cfg.exe, game, "--oklib", "hair-check", card },
    { capture = true, timeout = cfg.hang, hide = true, env = env })
  local seconds = now() - started
  local err_text = r.stderr or ""
  local absent, missing = parse_absent(err_text)
  local archives, outside = parse_archives(err_text)
  local hair_asked = err_text:match("item missing[^\n]-part=hair") and 1 or 0
  local refused, refused_count = parse_refused(err_text)
  local verdict, said = (r.stdout or ""):match("OKHAIRCHECK (%a+)\t[^\t]*\t([^\n]*)")
  if not verdict then verdict = (r.stdout or ""):match("OKHAIRCHECK (%a+)") end
  said = said or ""
  local bald = false
  for _, needle in ipairs(BALD) do if said:find(needle, 1, true) then bald = true end end
  local opened = verdict == "ok" or bald
  local has_hair = (verdict == "ok") and 1 or 0
  local hair_parts = ""
  if verdict == "ok" then hair_parts = tostring(select(2, said:gsub(";", ";")) + 1) end
  -- OKPARTS 在哪個流由 ok-extract 決定，兩個都看一遍（一張卡一個行程，所以併起來不會混到別張）。
  local kp = parse_okparts((r.stdout or "") .. "\n" .. err_text)
  -- 這支 exe 的 OKPARTS 在 hair 判決失敗時也印真數（只有開卡本身失敗才全 0），所以數字照收；
  -- `head_all`／`body_all` 才是「有沒有產生」，`head`／`body` 是「有沒有一個可見的」。
  if kp then
    if kp.hair then hair_parts = tostring(kp.hair) end
    if kp.absent and kp.absent ~= "" then absent = kp.absent end -- 使用者該看到的那份為準
  end
  -- 誰把頭／身體藏起來：**以 ok-extract 自己印的 `hidden_by=` 為準**（五種來源都認得）。
  -- 那支 exe 沒印這欄時才退回我那個位元組搜尋，而它只認得出 `KK_InvisibleBody` 一種 ——
  -- 所以兩者不是等價的，退回去的時候要知道自己看得比較少。
  local hidden = kp and kp.hidden_by or nil
  if hidden == nil then
    hidden = (kp and (kp.head == 0 or kp.body == 0)) and hidden_by_card(card) or ""
  end
  local result, why
  if r.code == nil or r.code < 0 then
    result, why = "hang", "timeout" -- 逾時被砍掉；下一張照開
  elseif not opened then
    result, why = "fail", "open failed"
  elseif kp == nil then
    -- 同樣的理由：這行沒印就是這支 exe 還沒有 OKPARTS，那幾欄會整批空白，而空白太容易被讀成 0。
    result, why = "fail", "no OKPARTS line (this ok-extract predates the part counts)"
  elseif kp.schema ~= "ok" then
    -- 欄位改名了而這支還沒跟上。空白的那兩欄會讓下面那條規則形同虛設，所以寧可整批紅。
    result, why = "fail", ("OKPARTS: %s (the field was renamed; teach parse_okparts the new name)"):format(kp.schema)
  elseif judge_parts(kp, hidden) then
    result, why = "fail", judge_parts(kp, hidden)
  elseif archives == nil then
    -- 這行沒印 = 這支 exe 還沒有總閘的計數器。整批的 archives 欄位就都是空的，
    -- 而「一欄空白」很容易被讀成「量過、是 0」。所以它算失敗，不是註記。
    result, why = "fail", "no OKOPEN archives line (this ok-extract predates the counter)"
  elseif outside > 0 then
    result, why = "fail", ("OKOPEN archives outside=%d (should be 0)"):format(outside)
  elseif seconds >= cfg.slow then
    result, why = "slow", ""
  else
    result, why = "ok", ""
  end
  local err = ""
  if result == "fail" or result == "hang" then
    err = one_line((why ~= "" and why .. "; " or "") .. (said ~= "" and said or (r.error or "")))
  elseif bald then
    -- 開起來了但沒有可畫的頭髮：**那句話也要留下來**。它帶著 `visible accessories: ...`，而那是
    -- 分辨「真的光頭」與「頭髮被當成飾品所以沒算到」的唯一線索（2026-12-17：全量跑到 2,255 列時
    -- 有 263 列是這一類、`absent` 還是空的，而當時這一欄是空的，只好事後再開一次才問得到）。
    err = one_line(said)
  end
  -- 頭來自第三方 mod 時才印的那一行（`oklib.rs:2866 head_mesh_line`，只在 `OK_DIAG` 下）：
  --   OKHEADMESH<TAB><卡><TAB>guid=<mod><TAB>slot=<槽><TAB>meshes=<逗號分隔，只收可見且 role=head 的>
  local all_text = (r.stdout or "") .. "\n" .. err_text
  local head_guid = all_text:match("OKHEADMESH\t[^\t]*\tguid=([^\t\n]*)") or ""
  local head_meshes = all_text:match("OKHEADMESH\t[^\t]*\tguid=[^\t\n]*\tslot=[^\t\n]*\tmeshes=([^\t\n]*)") or ""
  if #refused > 0 then
    -- 原樣存檔（含卡名與遊戲目錄），TSV 只記幾行，報告時把檔案整段交回去。
    path.append_text(cfg.out .. "/refused.txt",
      ("== %s  game=%s\n%s\n"):format(card, game, table.concat(refused, "\n")))
  end
  local function n(v) return v and tostring(v) or "" end
  return row_of({
    path = card, kind = kind, game = game, result = result, seconds = string.format("%.1f", seconds),
    open_seconds = kp and string.format("%.1f", kp.seconds or 0) or "",
    parts = n(kp and kp.parts), has_head = n(kp and kp.head), has_body = n(kp and kp.body),
    head_all = n(kp and kp.head_all), body_all = n(kp and kp.body_all),
    has_hair = tostring(has_hair), hair_parts = hair_parts, acc_hair = n(kp and kp.acc_hair),
    absent_mods = absent, item_missing = tostring(missing),
    archives_read = n(archives), archives_outside = n(outside),
    hair_asked = tostring(hair_asked), refused = tostring(refused_count),
    body_default = n(kp and kp.body_default), hidden_by = hidden,
    head_mod_guid = head_guid, head_meshes = head_meshes, error = err,
  })
end

-- ---------------------------------------------------------------- 收卡

-- 順序是**慢的與會壞的先出來**，不是字母序：先 ref/png（KK1 那幾張，整件事的重點），
-- 再檔案最大的 BIG_FIRST 張（大卡最慢、最容易踩到東西），其餘照路徑排。
-- 總管與每個工人都呼叫這支，所以順序必須只由檔案集合決定 —— 分片是 `(i-1) % shards`，
-- 兩邊算出來的 i 要是同一個。
local BIG_FIRST = 200

local function collect(dirs)
  local first, rest, seen = {}, {}, {}
  for _, dir in ipairs(dirs) do
    if path.is_dir(dir) then
      local is_ref = path.norm(dir):match("/ref/png$") ~= nil
      for _, p in ipairs(path.rglob(dir, "*.png")) do
        -- 遊戲資料夾裡的暫存檔（`.okremake-<pid>-<時間>.png` 之類）不是使用者的卡：它們隨時會多會少，
        -- 算進來這支就不可重跑了（2026-12-17 試跑時最慢的那張就是其中一個）。
        local norm = path.norm(p)
        if not path.name(p):match("^%.") and not seen[norm] then
          seen[norm] = true
          local bucket = is_ref and first or rest
          bucket[#bucket + 1] = norm
        end
      end
    end
  end
  table.sort(first)
  table.sort(rest)
  local size = {}
  for _, p in ipairs(rest) do size[p] = path.size(p) or 0 end
  local by_size = {}
  for i, p in ipairs(rest) do by_size[i] = p end
  -- 同大小時照路徑排，所以這個順序是定的，不靠 sort 的穩定性。
  table.sort(by_size, function(a, b) if size[a] ~= size[b] then return size[a] > size[b] end return a < b end)
  local out, taken = {}, {}
  for _, p in ipairs(first) do out[#out + 1] = p end
  for i = 1, math.min(BIG_FIRST, #by_size) do out[#out + 1] = by_size[i]; taken[by_size[i]] = true end
  for _, p in ipairs(rest) do if not taken[p] then out[#out + 1] = p end end
  return out
end

-- 續跑的鍵是**路徑＋遊戲目錄**，不是路徑：KK1 的卡同一張要跑兩個目錄、各一列，只看路徑會漏掉第二列。
-- 而且每個工人讀的是**所有**分片的檔，不只自己那一份：`--jobs` 一改，分片 `(i-1) % shards` 就換人，
-- 只看自己那份會把別人做過的再做一次，兩列都留在總表裡（2026-12-17 從 4 個行程改成 8 個時會踩到）。
-- 回傳兩張表：`seen`（路徑＋遊戲目錄 -> 做過了）與 `kinds`（路徑 -> 那時判出來的 kind）。
-- **`kinds` 是為了讓已做過的卡一個位元組都不用讀**：要知道「這張做完了沒有」得先知道它要跑幾列，
-- 而那取決於 kind —— kind 本來就寫在表裡，不必再去讀檔判一次（協調者 2026-12-17：「已做過的列
-- 先跳過、完全不讀檔」）。
local function done_paths(cfg)
  local seen, kinds = {}, {}
  for _, f in ipairs(path.glob(cfg.out, "cards_*.tsv")) do
    for line in io.lines((path.norm(f):gsub("/", "\\"))) do
      local p, k, g = line:match("^([^\t]+)\t([^\t]*)\t([^\t]*)")
      if p and p ~= "path" then
        seen[p .. "\t" .. (g or "")] = true
        if k and k ~= "" then kinds[p] = k end
      end
    end
  end
  return seen, kinds
end

-- 機器上有沒有人在建置。**不砍行程**，只讓後半的工人在領下一張卡之前先等 —— 建置時整機
-- 等於 4 個行程，沒人建置就回到 8（協調者 2026-12-17：沒有人在編譯時開到 8 個行程 x 1 線程）。
-- 每 BUILD_POLL 秒才真的問一次，否則每張卡都去列一次整機程式。
local BUILD_NAMES = { "cargo.exe", "rustc.exe", "cl.exe", "link.exe", "lld-link.exe",
  "UnrealBuildTool.exe", "UnrealEditor-Cmd.exe", "AutomationTool.exe", "MSBuild.exe" }
local BUILD_POLL = 20
local build_cache = { at = -1e9, busy = false }

local function build_running()
  if now() - build_cache.at < BUILD_POLL then return build_cache.busy end
  local r = proc.run({ "tasklist.exe", "/NH", "/FO", "CSV" }, { capture = true, hide = true, timeout = 30 })
  local text = (r.stdout or ""):lower()
  local busy = false
  for _, name in ipairs(BUILD_NAMES) do if text:find('"' .. name:lower() .. '"', 1, true) then busy = true; break end end
  build_cache = { at = now(), busy = busy }
  return busy
end

-- ---------------------------------------------------------------- 工人

-- 一行 TSV 的某一欄，**照欄名**（`COLUMNS` 的名字）。
local function field(row, name)
  local want = IDX[name] or error("no such column: " .. tostring(name))
  local i = 1
  for v in (row .. "\t"):gmatch("([^\t]*)\t") do
    if i == want then return v end
    i = i + 1
  end
  return nil
end

local function worker(cfg, index, shards)
  local cards = collect(cfg.card_dirs)
  local tsv = cfg.out .. "/cards_" .. index .. ".tsv"
  local seen, kinds = done_paths(cfg)
  if not path.is_file(tsv) then path.write_text(tsv, HEADER .. "\n") end
  local n, opened, waited = 0, 0, 0
  -- 分片按**卡**切（總管與工人算出來的 i 要一致），一張卡展開成 1～2 列（KK1 的卡兩個遊戲目錄）。
  for i, card in ipairs(cards) do
    if (i - 1) % shards == index then
      n = n + 1
      if cfg.limit and opened >= cfg.limit then break end
      -- **先用淺判定（前 1 MiB）算出這張要跑哪幾列，再看續跑鍵；做完的就在這裡跳掉。**
      -- 原本是先做深判定（整檔讀）再看續跑鍵，於是每次續跑都把全部 9,591 張重讀一遍、每個工人
      -- 各一遍（協調者 2026-12-17 量到走查因此停了 12 分鐘）。深判定留到真的要開那一張之前。
      -- 表裡已經有這張卡的列：用那時記下的 kind 算出它該有幾列，全在就跳過 —— **不讀檔**。
      local known = kinds[card]
      if known then
        local gs = games_for(known)
        if #gs == 0 then gs = { "" } end
        local all_there = true
        for _, g in ipairs(gs) do if not seen[card .. "\t" .. g] then all_there = false end end
        if all_there then goto next_card end
      end
      local shallow = known or card_kind(card, false)
      local games = games_for(shallow)
      if #games == 0 then games = { "" } end -- 服裝卡與認不出來的：一列 skipped
      local todo = {}
      for _, g in ipairs(games) do if not seen[card .. "\t" .. g] then todo[#todo + 1] = g end end
      if #todo == 0 then goto next_card end
      -- 建置中就讓後半的工人停在這裡（不砍行程，只是不領下一張卡）。
      while index >= cfg.busy_jobs and build_running() do
        if waited == 0 then io.write(("OPENALL worker %d: a build is running, holding\n"):format(index)); io.flush() end
        waited = waited + 1
        okfs.sleep(BUILD_POLL)
      end
      if waited > 0 then
        io.write(("OPENALL worker %d: back to work after %d s held\n"):format(index, waited * BUILD_POLL)); io.flush()
        waited = 0
      end
      -- 到這裡才做深判定（整檔讀，為了揪出場景卡）—— 這張接下來本來就要被開卡讀一次。
      local kind = card_kind(card, true)
      if kind ~= shallow then
        -- 只會是「淺判定說是人物卡、深判定看出它是場景卡」。那就不開，照 skipped 記一列。
        todo = { "" }
      end
      for _, game in ipairs(todo) do
        do
          local row = open_card(cfg, card, game, kind)
          path.append_text(tsv, row .. "\n")
          -- 失敗與被擋下來的 archive **第一列就要看得到**，不等滿 1,000 列（協調者 2026-12-17）。
          local result = field(row, "result")
          local refused = tonumber(field(row, "refused")) or 0
          -- **欄數不對的列要自己喊出來。** 2026-12-17 全量跑到 496 列時出現 1 列只有 22 欄
          -- （少了 `hidden_by`），而拿同一型的卡重跑是 23 欄 —— 查不出成因。與其再挖一次，
          -- 不如讓它下次帶著資料出現：欄數和 `COLUMNS` 對不上就當告警，不要混進統計裡。
          local width = 0
          for _ in (row .. "\t"):gmatch("([^\t]*)\t") do width = width + 1 end
          if width ~= #COLUMNS then
            path.append_text(cfg.out .. "/width.tsv", ("%d\t%s\n"):format(width, row))
            io.write(("OPENALL ALERT row has %d fields, not %d: %s\n"):format(width, #COLUMNS, row)); io.flush()
          end
          if result == "fail" or result == "hang" or refused > 0 then
            path.append_text(cfg.out .. "/alerts.tsv", row .. "\n")
            io.write("OPENALL ALERT " .. row .. "\n"); io.flush()
          end
          opened = opened + 1
          if opened % 500 == 0 then
            io.write(("OPENALL worker %d: %d rows (%d cards of this shard seen)\n"):format(index, opened, n)); io.flush()
          end
        end
      end
      ::next_card::
    end
  end
  io.write(("OPENALL worker %d done: %d opened\n"):format(index, opened)); io.flush()
end

-- ---------------------------------------------------------------- 慢卡重開
--
-- 單線程跑出來的「超過 30 秒」會偏高，所以超過的先收著，最後**單獨**用 8 條執行緒各重開一次；
-- 重開還是超過才算真的慢（協調者 2026-12-17）。結果寫 `recheck_slow.tsv`，不動原本那幾份。
-- which = "slow"：單線程偏高的那些，用 recheck_threads 條執行緒各重開一次。
-- which = "bald"：`has_hair=0` 的那些重開一次，為的是把 hair-check 那句話（`visible accessories: ...`）
--   補進 `error` 欄 —— 這一輪開跑時那一欄對 bald 的列是空的。
local function recheck_slow(cfg, shards, which)
  which = which or "slow"
  local rows = {}
  for _, f in ipairs(path.glob(cfg.out, "cards_*.tsv")) do
    for line in io.lines((path.norm(f):gsub("/", "\\"))) do
      local c = {}
      for v in (line .. "\t"):gmatch("([^\t]*)\t") do c[#c + 1] = v end
      local take = (which == "slow" and c[IDX.result] == "slow")
        or (which == "bald" and c[IDX.has_hair] == "0" and (c[IDX.kind] == "kk" or c[IDX.kind] == "kks"))
      if c[1] and c[1] ~= "path" and take then rows[#rows + 1] = { card = c[1], game = c[IDX.game] } end
    end
  end
  io.write(("OPENALL recheck %s=%d with %d threads\n"):format(which, #rows, cfg.recheck_threads)); io.flush()
  local out = { HEADER }
  local still = 0
  local eight = { exe = cfg.exe, threads = cfg.recheck_threads, slow = cfg.slow, hang = cfg.hang, out = cfg.out }
  for i, r in ipairs(rows) do
    local row = open_card(eight, r.card, r.game)
    out[#out + 1] = row
    local result = field(row, "result")
    if result == "slow" or result == "hang" then still = still + 1 end
    if i % 25 == 0 then io.write(("OPENALL recheck %d/%d still slow=%d\n"):format(i, #rows, still)); io.flush() end
  end
  path.write_text(cfg.out .. "/recheck_" .. which .. ".tsv", table.concat(out, "\n") .. "\n")
  io.write(("OPENALL recheck %s done: %d of %d still slow on %d threads (see recheck_%s.tsv)\n")
    :format(which, still, #rows, cfg.recheck_threads, which))
end

-- ---------------------------------------------------------------- 總表


local function summarise(cfg, shards)
  local counts, seconds, slowest, rows = {}, 0, { 0, "" }, 0
  -- 這些清單每一張都列出來（協調者要前 10 張路徑，全部寫進檔案）：
  local lists = { fail = {}, slow = {}, hang = {}, outside = {}, refused = {}, no_head = {}, no_body = {},
    no_hair_asked = {}, no_hair_silent = {} }
  -- **讀全部 `cards_*.tsv`，不是 `cards_0..jobs-1`。** 原本照 `shards` 數，於是用 `--jobs 1` 收尾時
  -- 只讀了 cards_0 那一個檔 —— 9,603 列只報 1,272 列，而且**看起來完全正常**（2026-12-17）。
  for _, tsv in ipairs(path.glob(cfg.out, "cards_*.tsv")) do
    do
      for line in io.lines((path.norm(tsv):gsub("/", "\\"))) do
        local r = cols(line)
        if r.path and r.path ~= "path" then
          rows = rows + 1
          counts[r.result] = (counts[r.result] or 0) + 1
          counts["kind:" .. (r.kind or "?")] = (counts["kind:" .. (r.kind or "?")] or 0) + 1
          seconds = seconds + r.seconds
          if r.seconds > slowest[1] then slowest = { r.seconds, r.path } end
          if lists[r.result] then lists[r.result][#lists[r.result] + 1] = r end
          if r.kind == "kk" or r.kind == "kks" then
            -- **欄名**：`r.head`／`r.body`／`r.hair`／`r.outside` 在改成照欄名取之後就不存在了，
            -- 於是這四張清單一直是 `nil == "0"` = false，**靜靜地全部 0** —— 而我們明明知道約一成的卡
            -- `has_hair=0`。這就是「空白與 0 是兩件事」的同一個坑，只是這次坑的是我自己（2026-12-17）。
            if r.archives_outside ~= "" and (tonumber(r.archives_outside) or 0) > 0 then lists.outside[#lists.outside + 1] = r end
            if (tonumber(r.refused) or 0) > 0 then lists.refused[#lists.refused + 1] = r end
            if r.has_head == "0" then lists.no_head[#lists.no_head + 1] = r end
            if r.has_body == "0" then lists.no_body[#lists.no_body + 1] = r end
            if r.has_hair == "0" then
              -- 頭髮 0 分兩種：卡**要過**頭髮卻沒拿到（缺 mod，待查），和卡根本沒要（和「本來就光頭」
              -- 一致）。**後者不等於證明她本來就光頭**：這支不印卡自己寫的頭髮編號，
              -- 所以這裡只能說「開卡沒有抱怨缺頭髮」，不能說「卡上寫的就是沒有頭髮」。
              local bucket = r.hair_asked == "1" and lists.no_hair_asked or lists.no_hair_silent
              bucket[#bucket + 1] = r
            end
          end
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
  local order = { "fail", "hang", "slow", "outside", "refused", "no_head", "no_body", "no_hair_asked", "no_hair_silent" }
  for _, name in ipairs(order) do
    local l = lists[name]
    io.write(("OPENALL list %-15s %d\n"):format(name, #l))
    for i = 1, math.min(10, #l) do
      io.write(("OPENALL     %s\tgame=%s\t%ss\t%s\n"):format(l[i].path, l[i].game, l[i].seconds,
        l[i].err ~= "" and l[i].err or "-"))
    end
    if #l > 0 then
      local out = { HEADER }
      for _, r in ipairs(l) do out[#out + 1] = row_of(r) end
      path.write_text(cfg.out .. "/list_" .. name .. ".tsv", table.concat(out, "\n") .. "\n")
    end
  end
  -- 失敗按錯誤原文分組，每組附兩張**最小**的樣本卡（交給改程式的人用）。
  local groups = {}
  for _, which in ipairs({ "fail", "hang" }) do
    for _, r in ipairs(lists[which]) do
      -- 路徑、數字與 GUID 拿掉，剩下的才是「同一種壞法」。
      -- 欄名是 `error`（改成照欄名取的時候 `err` 就不存在了，而這一段只有在真的有失敗時才跑
      -- —— 所以它在整批跑完、要分組印失敗的那一刻才炸，前面每一次 selftest 都是綠的。2026-12-17）
      local key = (r.error or ""):gsub("%a:[/\\][%S]+", "<path>"):gsub("%d+", "N")
      groups[key] = groups[key] or {}
      groups[key][#groups[key] + 1] = r
    end
  end
  local gkeys = {}
  for k in pairs(groups) do gkeys[#gkeys + 1] = k end
  table.sort(gkeys, function(a, b) return #groups[a] > #groups[b] end)
  local report = {}
  for _, k in ipairs(gkeys) do
    local g = groups[k]
    table.sort(g, function(a, b) return (path.size(a.path) or 0) < (path.size(b.path) or 0) end)
    io.write(("OPENALL group %d\t%s\n"):format(#g, k))
    report[#report + 1] = ("## %d 張\t%s"):format(#g, k)
    for i = 1, math.min(2, #g) do
      io.write(("OPENALL     sample %s (%s bytes)\n"):format(g[i].path, tostring(path.size(g[i].path))))
      report[#report + 1] = ("  sample %s (%s bytes)"):format(g[i].path, tostring(path.size(g[i].path)))
    end
  end
  if #report > 0 then path.write_text(cfg.out .. "/failure_groups.txt", table.concat(report, "\n") .. "\n") end
  return counts, rows, lists
end

-- ---------------------------------------------------------------- 重判（不重開卡）
--
-- 判決的規則改了，但已經跑過的列不必重開 —— 那幾欄都還在（協調者 2026-12-17：「已跑的列用現有欄位
-- 重判，不用重開」）。寫 `cards_<i>.tsv.rejudged`，並把改判的列列出來；原檔不動，要換再自己換。
-- **欄位不夠的那一輪不能重判**：舊的 4,183 列沒有 `head_all`／`body_all`／`hidden_by`，拿它充數就是
-- 讓四千張卡繞過這條規則。那種情況直接喊出來，不要安靜地當通過。
local function rejudge(cfg)
  local files = path.glob(cfg.out, "cards_*.tsv")
  local changed, total, blind = {}, 0, 0
  for _, f in ipairs(files) do
    -- **先核對表頭。** 欄名對不上就不要重判：`cols()` 會照現在的 `COLUMNS` 把位置對上名字，
    -- 而舊那一輪第 10 欄放的是 `has_hair`（0／1）—— 拿它當 `head_all` 去判，每一列都會「有頭」，
    -- 而那正好是**靜靜通過**，比報錯還糟。
    local first = io.open((path.norm(f):gsub("/", "\\")), "rb")
    -- `rb` 讀到的行尾還留著 `\r`（寫出去時 `\n` 在 Windows 變成 `\r\n`），不剪掉就每個檔都對不上。
    local header = ((first and first:read("l") or ""):gsub("\r$", ""))
    if first then first:close() end
    if header ~= HEADER then
      io.write(("OPENALL rejudge REFUSED %s: its header is not this version's\n"):format(f))
      io.write(("  file  : %s\n  wanted: %s\n"):format(header:sub(1, 160), HEADER:sub(1, 160)))
      io.write("  re-open those cards instead; re-judging them against the wrong columns would pass them silently.\n")
      goto next_file
    end
    do
    local out = {}
    for line in io.lines((path.norm(f):gsub("/", "\\"))) do
      if line:match("^path\t") then out[#out + 1] = line
      else
        local r = cols(line)
        total = total + 1
        if r.result == "skipped" then
          -- 服裝卡與認不出來的檔本來就沒開過卡，沒有那幾欄是正常的，不算「不能重判」。
          out[#out + 1] = line
        elseif r.head_all == "" and r.body_all == "" then
          blind = blind + 1
          out[#out + 1] = line
        else
          local kp = { head = tonumber(r.has_head), body = tonumber(r.has_body),
            head_all = tonumber(r.head_all), body_all = tonumber(r.body_all),
            parts = tonumber(r.parts) }
          local why = r.result ~= "skipped" and judge_parts(kp, r.hidden_by) or nil
          local want = why and "fail" or r.result
          -- 只動「本來 ok／slow 現在該 fail」與「本來因這條 fail 現在該放過」，不碰 hang／skipped。
          if r.result == "ok" or r.result == "slow" or r.result == "fail" then
            if why and r.result ~= "fail" then
              r.result, r.error, r.raw = "fail", one_line(why .. "; " .. (r.error or "")), nil
              changed[#changed + 1] = row_of(r)
            elseif not why and r.result == "fail" and (r.error or ""):find("OKPARTS", 1, true) then
              r.result, r.raw = "ok", nil
              changed[#changed + 1] = row_of(r)
            end
          end
          out[#out + 1] = row_of(r)
        end
      end
    end
    path.write_text(f .. ".rejudged", table.concat(out, "\n") .. "\n")
    end
    ::next_file::
  end
  if blind > 0 then
    io.write(("OPENALL rejudge: %d of %d rows have no head_all/body_all -- **this run cannot be re-judged**,\n")
      :format(blind, total))
    io.write("  those cards would bypass the head/body rule entirely. Re-open them instead of counting them as passed.\n")
  end
  path.write_text(cfg.out .. "/rejudged_changes.tsv", HEADER .. "\n" .. table.concat(changed, "\n") .. "\n")
  io.write(("OPENALL rejudge done: %d rows, %d verdicts changed (see cards_*.tsv.rejudged, rejudged_changes.tsv)\n")
    :format(total, #changed))
  for i = 1, math.min(#changed, 20) do io.write("OPENALL REJUDGED " .. changed[i] .. "\n") end
end

-- ---------------------------------------------------------------- 光頭分三類
--
-- `has_hair=0` 不是一個問題，是三個（協調者 2026-12-17 看了 24 張預覽圖、實開 3 張之後的分法）：
--   a 頭髮是飾品：頭髮**真的載入了**，只是作者把它做成飾品又用非頭髮的 shader，而 `hair-check`
--     只認 shader 種類，所以判成光頭。**這是檢查的問題，不是開卡的問題。** 證據是
--     `OK_PROFILE=1` 的 `PROFILE meshes_for_entry <bundle> <prefab> n=<幾個>` 行裡有名字含 hair
--     而且 n > 0 的（實測 `chara/Bronia_mod.unity3d Bronia_hair n=3`，同一張卡 hair-check 說她光頭）。
--   b 缺頭髮 mod：卡要過頭髮沒拿到。列出那些 GUID，並**回頭問索引有沒有** ——
--     索引裡有、開卡卻說缺，那是 bug。
--   c 其他：要人看一眼的。
--
-- **`hair=0` 加 `acc_hair=0` 不等於光頭**（e-cardload 2026-12-17 量出來的）：`Ltsuki_Maki` 的頭髮
-- 飾品是 shader kind 4 的 `ch0006_co0008_head`，HairDeck 的規則與名字規則**都不認**，可是讀卡器
-- 確實把她的頭髮畫出來了 —— 那張的 `hair-check fail` 是假警報。所以這四類裡的 c **不是「她光頭」**，
-- 是「這支答不出來，要人看一眼」；而 a 類用 `acc_hair>0` 當判準會漏掉這一種，漏掉的會落進 c。
-- 別把 c 的張數當成「畫不出頭髮的卡有幾張」報出去。
--
-- 索引那一問這裡做的是**在 `mods_index.db` 裡找這個 GUID 的位元組**，不是 SQL 查詢（Lua 這邊沒有
-- sqlite）。SQLite 的字串是不壓縮的，所以「找得到」很可靠，「找不到」也很可靠；只是它無法分辨
-- 同名字串出現在別的欄位，所以這一欄叫 `index_bytes_have`，不叫「索引有這個 mod」。
-- **不再重開任何一張卡。** 走查本身帶著 `OK_DIAG=1` 跑，所以 `acc_hair`、`head_mod_guid`、
-- `head_meshes`、`absent_mods`、`hair_asked` 全在欄位裡，分類就是讀表（協調者 2026-12-17：
-- 「分類等他放寬 `acc_hair` 後直接從全量結果的欄位算，不要再另外重開一遍」）。
-- 以前那一版每張卡再開一次，339 張要 25 分鐘，而且用的是另一支 exe 的讀數 —— 兩邊會對不上。
local function classify_bald(cfg)
  local rows = {}
  for _, f in ipairs(path.glob(cfg.out, "cards_*.tsv")) do
    local first = io.open((path.norm(f):gsub("/", "\\")), "rb")
    local header = ((first and first:read("l") or ""):gsub("\r$", ""))
    if first then first:close() end
    if header ~= HEADER then
      io.write(("OPENALL classify REFUSED %s: its header is not this version's (re-run the sweep)\n"):format(f))
    else
      for line in io.lines((path.norm(f):gsub("/", "\\"))) do
        local r = cols(line)
        if r.path ~= "" and r.path ~= "path" and r.has_hair == "0" and (r.kind == "kk" or r.kind == "kks") then
          rows[#rows + 1] = { card = r.path, kind = r.kind, game = r.game, asked = r.hair_asked,
            absent = r.absent_mods or "", acc_hair = r.acc_hair or "",
            head_guid = r.head_mod_guid or "", head_meshes = r.head_meshes or "",
            acc = r.error or "" }
        end
      end
    end
  end
  io.write(("OPENALL classify bald rows=%d (from the columns, no card is re-opened)\n"):format(#rows)); io.flush()
  local index_text = {}
  local function index_has(kind, guid)
    if guid == "" then return "" end
    local lib = kind == "kk" and LIB_KK or LIB_KKS
    if index_text[lib] == nil then
      local db = lib .. "/mods_index.db"
      index_text[lib] = path.is_file(db) and path.read_bytes(db) or false
    end
    if not index_text[lib] then return "no-index" end
    return index_text[lib]:find(guid, 1, true) and "yes" or "no"
  end
  -- 臉上本來就有的那幾種網格。頭來自 mod 的卡，**頭的網格裡出現這幾種以外的東西**，
  -- 就是「頭髮做在頭模型裡」的證據（協調者 2026-12-17 給的判法，koyo summer 那一型）。
  local FACE_MESHES = { "face", "eye", "mayu", "brow", "tang", "tongue", "tooth", "teeth", "sita", "ha_", "eyelash", "namida",
  -- **2026-12-17：漏了這兩個，而漏掉的代價是一個 798 的假數字。** `cf_Ohitomi_*` 是瞳孔（hitomi ＝瞳）、
  -- `cf_O_noseline` 是鼻線，兩個都是原版臉件。沒列進來，於是「頭網格裡有臉以外的東西」對幾乎每一張
  -- 用頭 mod 的卡都成立，d 類報了 798 —— 協調者要我抽 10 張驗規則，10 張的「非臉網格」全是這兩種，
  -- **一張真的頭髮網格都沒有**。
  "hitomi", "nose", "kage", "sirome", "shirome", "canine", "ha2", "matsuge" }
  local function non_face(meshes)
    local out = {}
    for name in (meshes .. ","):gmatch("([^,]+),") do
      name = name:gsub("^%s+", ""):gsub("%s+$", "")
      local face = false
      for _, f in ipairs(FACE_MESHES) do if name:lower():find(f, 1, true) then face = true end end
      if name ~= "" and not face then out[#out + 1] = name end
    end
    return out
  end
  local out = { "class\tpath\tkind\tgame\tvisible_accessories\tabsent_mods\tindex_bytes_have" ..
    "\tacc_hair\thead_guid\thead_meshes\thead_non_face" }
  local counts = { a = 0, b = 0, c = 0, d = 0 }
  for _, r in ipairs(rows) do
    local hair_guids = {}
    for guid in ((r.absent or "") .. ";"):gmatch("([^;]+);") do
      guid = guid:gsub("^%s+", ""):gsub("%s+$", "")
      if guid:lower():find("hair") or guid:lower():find("head") then hair_guids[#hair_guids + 1] = guid end
    end
    local extra = non_face(r.head_meshes or "")
    -- **`acc_hair` 才是「頭髮是飾品」的正解**（ok-extract 自己數的，含 `source_renderer_names`）；
    -- 我先前用 prefab 名字含 hair 去猜，漏掉所有命名不含 hair 的（上一輪 c 類裡有 23 張就是那樣）。
    local class, have = "c", ""
    -- **`b` 要排在 `d` 前面。** `hair_asked=1`（卡要過頭髮、沒拿到）是量到的事實，而「頭髮做在頭 mod
    -- 裡」是推論 —— 原本 `d` 排前面，於是那 28 張裡同時有頭 mod 的 20 張全被 d 吃掉，b 只剩 8，
    -- 看起來像「只有 8 張缺頭髮 mod」（2026-12-17 協調者問「其餘 20 張是什麼」才翻出來）。
    if (tonumber(r.acc_hair) or 0) > 0 then
      class = "a"
    elseif r.asked == "1" or #hair_guids > 0 then
      class = "b"
    elseif (r.head_guid or "") ~= "" and #extra > 0 then
      class = "d" -- 頭髮做在頭 mod 的模型裡：頭的網格裡有臉／眼／眉／舌／牙以外的東西
      local parts = {}
      for _, g in ipairs(hair_guids) do parts[#parts + 1] = ("%s=%s"):format(g, index_has(r.kind, g)) end
      have = table.concat(parts, ";")
    end
    counts[class] = counts[class] + 1
    out[#out + 1] = table.concat({ class, r.card, r.kind, r.game,
      r.acc, r.absent, have,
      r.acc_hair or "", r.head_guid or "", r.head_meshes or "", table.concat(extra, ",") }, "\t")
  end
  path.write_text(cfg.out .. "/bald_classes.tsv", table.concat(out, "\n") .. "\n")
  io.write(("OPENALL classify done: a(hair is an accessory)=%d b(missing hair mod)=%d d(hair is in the head mod)=%d c(nobody can say -- a human must look, NOT 'bald')=%d -> bald_classes.tsv\n")
    :format(counts.a, counts.b, counts.d, counts.c))
  for _, line in ipairs(out) do
    if line:match("^c\t") then io.write("OPENALL CLASS-C " .. line .. "\n") end
  end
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
  -- `name` 是欄名（`COLUMNS` 的名字），不是第幾欄：欄位順序一改就該照樣能跑。
  local function expect(what, line, name, want)
    local r = cols(line)
    local got = r[name]
    io.write(("  %-34s %s=%s\n"):format(what, name, tostring(got)))
    if got ~= want then
      -- 把 ok-extract 自己那句話也帶上，否則「expected ok, got fail」看不出是哪一道閘擋的
      -- （最常見的一種：exe 太舊、沒印 `OKOPEN archives`，那時每一張真的開卡都會是 fail）。
      failures[#failures + 1] = ("%s: expected %s, got %s%s"):format(what, want, tostring(got),
        (r.error ~= "" and (" -- " .. r.error) or ""))
    end
  end

  io.write("OPENALL selftest\n")
  local G = GAME_KKS -- 臂都跑使用者這台機器上真的有的那個遊戲目錄
  expect("a 1 KiB stub has no marker", open_card(cfg, truncated, ""), "kind", "unknown")
  expect("  and is not counted as opened", open_card(cfg, truncated, ""), "result", "skipped")
  expect("cut just after the marker fails", open_card(cfg, cut_after_marker, G), "result", "fail")
  expect("a clothes card is skipped", open_card(cfg, clothes, ""), "kind", "clothes")

  -- ①之四 場景卡：人物卡的位元組後面接一個 `【KStudio】`。真的場景卡把每個角色整張嵌在裡面，
  -- 所以它同時帶著角色標記 —— 這一臂要證明「有 KStudio 就不當人物卡去開」，不然它會算成開卡失敗。
  local scene = dir .. "/scene.png"
  path.write_bytes(scene, bytes .. "\227\128\144KStudio\227\128\145")
  expect("a scene card is not a character card", open_card(cfg, scene, ""), "kind", "scene")
  expect("  and is not opened at all", open_card(cfg, scene, ""), "result", "skipped")

  -- ② 把庫裡這張卡用到的頭髮模型移開。**這條臂一定要跑 `X:/NoGame`**：在使用者那個 Sunshine
  -- 根目錄底下跑，把 base_kk1 的 `bo_hair_b_00` 搬走她照樣有頭髮（2026-12-17 實測 has_hair 還是 1）
  -- —— 頭髮改從那棵樹的 mod 來了，庫不是唯一來源，這條臂就什麼都證明不了。`X:/NoGame` 底下庫是
  -- 唯一來源，而那也是全量裡 KK1 的卡真的會跑的一種配置。
  local kind = card_kind(good)
  local lib = lib_for(kind)
  local before = open_card(cfg, good, GAME_NONE)
  expect("the good card opens (no install)", before, "result", "ok")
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
    local armed = open_card(cfg, good, GAME_NONE)
    path.rename(hair_model .. ".armaway", hair_model)
    -- 這張臂先把我自己的期待改掉了（2026-12-17）：原本寫 result=fail，實際跑出來是 **ok**。
    -- 開卡不要求頭髮，模型沒了她就是少一塊照樣開 —— 那正是這個專案要的降級
    -- （「開卡一定要把角色畫出來，缺的 mod 部件就缺著，不是開卡失敗」）。所以會動的是
    -- **has_hair**，不是 result。
    expect("with its hair model moved away", armed, "result", "ok")
    expect("  her hair is gone (has_hair)", armed, "has_hair", "0")
    expect("  and it was there before", before, "has_hair", "1")
    local back = path.size(hair_model)
    io.write(("  %-34s restored=%s bytes=%s (was %s)\n"):format("the model is put back", tostring(path.is_file(hair_model)), tostring(back), tostring(size)))
    if back ~= size then failures[#failures + 1] = "the hair model was not restored byte for byte" end
    expect("and it opens again afterwards", open_card(cfg, good, GAME_NONE), "result", "ok")
  else
    failures[#failures + 1] = "could not find the hair model to move away (arm 2 never ran, so it proves nothing)"
  end

  -- ③之前 頭／身體那三段判決：`judge_parts` 是純函式，直接餵六種情況。
  -- 其中「有身體、沒有頭」那一種，就是舊規則（三個都 0 才算失敗）放過去的那一種。
  do
    local cases = {
      { "a normal card passes",          { head = 1, body = 1, head_all = 16, body_all = 1, parts = 40 }, "",      false },
      { "no head at all fails",          { head = 0, body = 1, head_all = 0,  body_all = 1, parts = 40 }, "",      true },
      { "  even with a body and parts",  { head = 0, body = 1, head_all = 0,  body_all = 1, parts = 99 }, "",      true },
      { "no body at all fails",          { head = 1, body = 0, head_all = 16, body_all = 0, parts = 40 }, "",      true },
      { "loaded but invisible fails",    { head = 0, body = 0, head_all = 16, body_all = 1, parts = 40 }, "",      true },
      { "  unless the card hid them",    { head = 0, body = 0, head_all = 16, body_all = 1, parts = 40 }, "KK_InvisibleBody", false },
    }
    for _, c in ipairs(cases) do
      local why = judge_parts(c[2], c[3])
      io.write(("  %-34s %s\n"):format("  " .. c[1], why and ("fail: " .. why:sub(1, 60)) or "ok"))
      if (why ~= nil) ~= c[4] then
        failures[#failures + 1] = ("judge_parts %q: expected %s, got %s"):format(c[1],
          c[4] and "fail" or "ok", why and ("fail (" .. why .. ")") or "ok")
      end
    end
  end

  -- ③ 欄位改名：`parse_okparts` 是純函式，直接餵三種 `OKPARTS` 行。第三種（兩個名字都沒有）
  -- **一定要紅** —— 不然換 exe 的那一刻，判失敗靠的那兩欄會靜靜變成空的，而這支會說一切正常。
  do
    local base = "OKPARTS\tx.png\thead=1\tbody=1\t%s\thair=4\tacc_hair=4\tparts=42\tseconds=1.00\tabsent=\tbody_default=0"
    local cases = {
      { "head_all=17\tbody_all=1", 17, "ok", "the name it ships with today" },
      { "head_loaded=17\tbody_loaded=1", 17, "ok", "the name it is being renamed to" },
      { "parts_loaded=17", nil, nil, "neither name -> must go red" },
    }
    for _, c in ipairs(cases) do
      local kp = parse_okparts(base:format(c[1]))
      local got_all, got_schema = kp and kp.head_all, kp and kp.schema
      local red = (got_all == c[2]) and ((c[3] == nil and got_schema ~= "ok") or (c[3] ~= nil and got_schema == "ok"))
      io.write(("  %-34s head_all=%s schema=%s\n"):format("  " .. c[4], tostring(got_all), tostring(got_schema)))
      if not red then
        failures[#failures + 1] = ("OKPARTS field name case %q: head_all=%s schema=%s"):format(c[4], tostring(got_all), tostring(got_schema))
      end
    end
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
  local cfg = { card_dirs = {}, out = ROOT .. "/Saved/OpenAllCards", jobs = 8, threads = 1,
    busy_jobs = 4, recheck_threads = 8, slow = 30, hang = 120 }
  local exe, worker_index, worker_shards, want_selftest, want_recheck, want_classify, want_rejudge
  local i = 1
  while i <= #argv do
    local a = argv[i]
    if a == "--cards" then i = i + 1; cfg.card_dirs[#cfg.card_dirs + 1] = argv[i]
    elseif a == "--out" then i = i + 1; cfg.out = argv[i]
    elseif a == "--exe" then i = i + 1; exe = argv[i]
    elseif a == "--jobs" then i = i + 1; cfg.jobs = tonumber(argv[i])
    elseif a == "--busy-jobs" then i = i + 1; cfg.busy_jobs = tonumber(argv[i])
    elseif a == "--threads" then i = i + 1; cfg.threads = tonumber(argv[i])
    elseif a == "--recheck-threads" then i = i + 1; cfg.recheck_threads = tonumber(argv[i])
    elseif a == "--limit" then i = i + 1; cfg.limit = tonumber(argv[i])
    elseif a == "--slow" then i = i + 1; cfg.slow = tonumber(argv[i])
    elseif a == "--hang" then i = i + 1; cfg.hang = tonumber(argv[i])
    elseif a == "--selftest" then want_selftest = true
    elseif a == "--recheck-slow" then want_recheck = "slow"
    elseif a == "--recheck-bald" then want_recheck = "bald"
    elseif a == "--classify-bald" then want_classify = true
    elseif a == "--rejudge" then want_rejudge = true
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
  if want_rejudge then return rejudge(cfg) end
  if want_classify then return classify_bald(cfg) end
  if want_recheck then return recheck_slow(cfg, cfg.jobs, want_recheck) end
  if worker_index then return worker(cfg, worker_index, worker_shards) end

  -- 總管：分片、各自起一個行程、等它們做完、印總表。
  local cards = collect(cfg.card_dirs)
  io.write(("OPENALL cards=%d jobs=%d (%d while a build runs) threads=%d slow=%ds hang=%ds out=%s\n")
    :format(#cards, cfg.jobs, cfg.busy_jobs, cfg.threads, cfg.slow, cfg.hang, cfg.out))
  io.write(("OPENALL a build is running now: %s\n"):format(tostring(build_running())))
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
      "--busy-jobs", tostring(cfg.busy_jobs), "--worker", tostring(w), tostring(cfg.jobs) }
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
