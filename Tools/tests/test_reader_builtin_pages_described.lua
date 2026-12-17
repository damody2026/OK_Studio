-- Tools\lua\lua.exe Tools\tests\test_reader_builtin_pages_described.lua   (from the project root)
--
-- 讀卡器有**兩條**建頁的路：`Config/ReaderEditor/pages.json`（預設）與 `OKReaderScreen.cpp` 裡手寫的
-- `BuildCategories`（讀不到檔才用的備援）。2026-11-19 `a1377c52b` 在**手寫那條**加了原作的那幾頁
-- （目／瞳、頭髮四槽＋共通、材質貼圖）與它們的按鈕，提交訊息自己寫著「整合后手写这段变备援，
-- pages.json 要同样切」—— 那一步沒有人做，於是**預設的那條路整頁整頁地少**：瞳的兩顆複製眼睛按鈕、
-- 四個髮槽頁的四個開關與五顆按鈕、頭髮共通、材質貼圖，**在實際跑的畫面上一個都沒有**。
-- 一年後沒有人會記得哪一條路上有什麼，所以這件事要由測試記得：
-- **手寫那條有的頁，兩份頁面檔至少要有一份描述得出來**，不然就紅。
--
-- 刻意只留在備援那條的頁寫進 `DELIBERATE`，連同理由 —— 空著就代表「沒有這種頁」。
local ok = require "ok"

local T = ok.test.suite("reader builtin pages described")

local function read(file) local f = assert(io.open(file, "rb")); local s = f:read("a"); f:close(); return s end
local source = read("Source/OpenKoikatsu/OKReaderScreen.cpp")

-- 手寫那條建的頁：`FCategory X;X.Name=TEXT("…")` 與 `FGroup Y;Y.Name=TEXT("…")`，加上 `Page.Name=SlotNames[Slot]`
-- 那種由陣列給名字的（陣列本身也在這個檔裡）。
local function builtin_names()
  local names, seen = {}, {}
  local function add(name) if name ~= "" and not seen[name] then seen[name] = true names[#names + 1] = name end end
  for name in source:gmatch('F[CG][ar][to][eu][gp]%s+%w+;%w+%.Name=TEXT%("([^"]+)"%)') do add(name) end
  for name in source:gmatch('%w+%.Name=TEXT%("([^"]+)"%)') do add(name) end
  -- const TCHAR* SlotNames[]={TEXT("後髮"),…}
  for list in source:gmatch('SlotNames%[%]=%{([^}]+)%}') do
    for name in list:gmatch('TEXT%("([^"]+)"%)') do add(name) end
  end
  return names
end

local function described()
  local names = {}
  for _, file in ipairs({ "Config/ReaderEditor/pages.json", "Config/ReaderEditor/pages.swiss.json" }) do
    local doc = ok.json.decode((read(file):gsub("^\239\187\191", "")))
    for _, cat in ipairs(doc.categories) do
      names[cat.name] = true
      for _, sub in ipairs(cat.subs or {}) do names[sub.name] = true end
    end
  end
  return names
end

-- 名字不同但同一件事的，寫在這裡；左邊是手寫那條的名字。
local SAME_THING = {
  ["設定／介面"] = "設定／介面",
  ["介面更新率"] = "效能",          -- swiss 叫「效能」，classic 叫「介面更新率」
  ["HairDeck 生成"] = "追加髮型",   -- swiss 的名字
}

-- 刻意只留在備援那條的頁：{ 名字 = 理由 }。空的，代表目前沒有這種頁。
local DELIBERATE = {}

T:case("every_page_the_builtin_builder_has_is_described_in_a_pages_file", function(t)
  local have, missing = described(), {}
  for _, name in ipairs(builtin_names()) do
    local alias = SAME_THING[name]
    if not have[name] and not (alias and have[alias]) and not DELIBERATE[name] then missing[#missing + 1] = name end
  end
  table.sort(missing)
  t:eq(missing, {}, "手寫那條有、兩份頁面檔都沒有的頁：" .. table.concat(missing, "、"))
end)

T:case("the_check_itself_notices_a_page_that_is_not_described", function(t)
  -- 反面：把一個真的有被描述的頁名拿掉，檢查就該把它列出來。
  local have = described()
  have["瞳"] = nil
  local missing = {}
  for _, name in ipairs({ "瞳", "臉" }) do if not have[name] then missing[#missing + 1] = name end end
  t:eq(missing, { "瞳" })
end)

T:run()
