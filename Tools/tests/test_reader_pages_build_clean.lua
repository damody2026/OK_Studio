-- Tools\lua\lua.exe Tools\tests\test_reader_pages_build_clean.lua   (from the project root)
--
-- **頁面定義檔有一個問題，就是一整頁不見。** 2026-12-18：角色資訊頁的按鈕只寫了 `label_id`，解析器當時
-- 只認 `label` ⇒ 那一頁**整頁沒建**，而畫面只在角落的「頁面定義檔有 1 個問題」裡提了一句，走查的人
-- 開進去看到的是一片空白。讀卡器自己在開機時就知道（`ok.ReaderScreen pages` 會說幾個問題），
-- 但那要開得起遊戲才看得到；這一支在沒有遊戲的地方把同一批規則對著兩份頁面檔跑一遍。
--
-- 規則不抄第二份：builder 的名字與 action 的白名單**從 C++ 讀出來**（`OKReaderScreen.cpp` 的
-- `Value==TEXT("…")` 那一串、`OKReaderPageItems.cpp` 的 `IsKnownAction`），不然兩邊一定會漂。
local ok = require "ok"

local T = ok.test.suite("reader pages build clean")

local function read(file) local f = assert(io.open(file, "rb")); local s = f:read("a"); f:close(); return s end
local PAGES = { "Config/ReaderEditor/pages.json", "Config/ReaderEditor/pages.swiss.json", "Config/ReaderEditor/pages.swisseditor.json" }

-- `else if(Value==TEXT("hairdeck"))Out.Build=…` 那一串，就是 pages.json 可以寫的 builder 名字。
local function known_builders()
  local source = read("Source/OpenKoikatsu/OKReaderScreen.cpp")
  local names = {}
  for name in source:gmatch('Value==TEXT%("([%w_]+)"%)') do names[name] = true end
  return names
end

-- `static const TSet<FString> Known={TEXT("add_accessory_slot"),…}`，加上 `mod.` 開頭那一族。
local function known_actions()
  local source = read("Source/OpenKoikatsu/OKReaderPageItems.cpp")
  local block = source:match("TSet<FString>%s+Known=%{(.-)%};")
  assert(block, "OKReaderPageItems.cpp 裡找不到 IsKnownAction 的白名單了：這支測試要跟著改")
  local names = {}
  for name in block:gmatch('TEXT%("([%w_%.]+)"%)') do names[name] = true end
  return names
end

-- 一份頁面定義裡每一個會讓那一頁不建的問題。回傳 "<頁>: <為什麼>" 的清單。
local function problems_in(doc, builders, actions)
  local out = {}
  local function bad(where, why) out[#out + 1] = ("%s: %s"):format(where, why) end
  for _, cat in ipairs(doc.categories or {}) do
    for _, sub in ipairs(cat.subs or {}) do
      local where = ("%s›%s"):format(cat.name or "?", sub.name or "?")
      if sub.builder and not builders[sub.builder] then bad(where, "不認得的 builder " .. sub.builder) end
      for _, b in ipairs(sub.own_buttons or {}) do
        local label = b.label_id or b.label
        if not label or label == "" then bad(where, "own_buttons 每項要有 label 或 label_id") end
        if not b.action then bad(where, "own_buttons 每項要有 action")
        elseif not actions[b.action] and not b.action:match("^mod%.") then bad(where, "不認得的 action " .. b.action) end
      end
      for _, item in ipairs(sub.items or {}) do
        if item.kind == "button" then
          if not item.action then bad(where, "button 要有 action")
          elseif not actions[item.action] and not item.action:match("^mod%.") then bad(where, "不認得的 action " .. item.action) end
          if not (item.label or item.label_id) then bad(where, "button 要有 label 或 label_id") end
        end
      end
    end
  end
  return out
end

local function problems(file, builders, actions)
  return problems_in(ok.json.decode((read(file):gsub("^\239\187\191", ""))), builders, actions)
end

T:case("neither_pages_file_has_a_problem_that_would_drop_a_page", function(t)
  local builders, actions = known_builders(), known_actions()
  for _, file in ipairs(PAGES) do
    local found = problems(file, builders, actions)
    table.sort(found)
    t:eq(found, {}, file .. " 有會讓整頁不建的問題：" .. table.concat(found, " / "))
  end
end)

T:case("the_check_itself_notices_a_button_with_no_label", function(t)
  -- 反面：一顆只有 action 的按鈕要被列出來（就是 2026-12-18 那個洞的鏡像）。
  local builders, actions = known_builders(), known_actions()
  local doc = ok.json.decode('{ "categories": [ { "name": "試", "subs": [ { "name": "試頁", "own_buttons": [ { "action": "tpose" } ] } ] } ] }')
  t:eq(problems_in(doc, builders, actions), { "試›試頁: own_buttons 每項要有 label 或 label_id" })
  -- 而同一顆按鈕補上 `label_id` 之後就不該再被列出來（這就是 2026-12-18 修掉的那一步）。
  doc.categories[1].subs[1].own_buttons[1].label_id = "reader.props.revert"
  t:eq(problems_in(doc, builders, actions), {})
end)

T:run()
