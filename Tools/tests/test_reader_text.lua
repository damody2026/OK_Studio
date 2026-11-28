-- 讀卡器的文字表對不對得起來：Tools\lua\lua.exe Tools\tests\test_reader_text.lua （在專案根目錄跑）
--
-- 每搬一批文字（走查 UI-7，Docs/READER_WALKTHROUGH_FINDINGS_20261128.md）就跑一次。它看三件事：
--   * 三個語言表（zh-TW／zh-CN／en）的 reader.* id 是同一組：少一個，那個語言就會在畫面上露出 id。
--   * 程式與頁面定義檔問的每一個 reader.* id，三個表裡都有。
--   * 同一個 id 在三個語言裡的 ICU 參數（{name}、{count}…）是同一組：少一個參數，那句話就少一塊。
-- 最後印出還剩多少條寫死的中文（Tools/count_reader_text.lua 數的那個數），只是報數，不會讓測試失敗。
--
-- 動態拼出來的 id（例如 reader.settings.uiset_<set>）這裡看不到，它們在程式裡本來就有「表裡沒有就用
-- 原本的字」的後備；真的缺了，執行時 OKReaderT 會在 log 裡說 "table has no id"。

local ok = require "ok"
local lfs = require "lfs"

local T = ok.test.suite("reader text")

local LANGS = { "zh-TW", "zh-CN", "en" }
local TABLE_DIR = "Content/IndependentResources/StreetSocialData/Localization/%s/ui_text.toml"
local SKIP = { "StreetSocial", "Crowd", "Studio", "Interaction", "Paint", "OKHScene", "Tests/" }

local function read(file)
  local f = io.open(file, "rb"); if not f then return nil end
  local s = f:read("a"); f:close(); return s
end

-- 一個語言表裡的 reader.* id → 它的字串。
local function table_ids(lang)
  local text = assert(read(TABLE_DIR:format(lang)), "沒有 " .. lang .. " 的 ui_text.toml")
  local ids, section = {}, nil
  for line in text:gmatch("[^\r\n]+") do
    local name = line:match("^%[([^%]]+)%]")
    if name then
      section = name:match("^reader%.") and name or nil
    elseif section then
      local key, value = line:match("^%s*([%w_]+)%s*=%s*\"(.*)\"%s*$")
      if key then ids[section .. "." .. key] = value end
    end
  end
  return ids
end

-- 一句話裡的 ICU 參數名：只看最外層的 {…}（%b{} 配對），所以 plural 分支裡的字（one {is} other {are}）
-- 不會被當成另一個參數。
local function args_of(text)
  local names, i = {}, 1
  text = text or ""
  while true do
    local at = text:find("{", i, true)
    if not at then break end
    local block = text:match("^%b{}", at)
    if not block then break end
    local name = block:sub(2, -2):match("^%s*([%w_]+)")
    if name then names[name] = true end
    i = at + #block
  end
  return names
end

local function sorted(set)
  local out = {}
  for k in pairs(set) do out[#out + 1] = k end
  table.sort(out)
  return out
end

-- pages.json 的控制項鍵長得像 id，但不是文字（它們是 reader.<control> 的鍵）。
local NOT_TEXT_IDS = { ["reader.lang"] = true, ["reader.font"] = true, ["reader.ui_set"] = true }

-- 程式與頁面定義檔問到的 id。
local function asked_ids()
  local asked = {}
  local function note(id, where)
    if id:find("%%") then return end	-- 拼出來的 id（uiset_%s）不在這裡判
    asked[id] = asked[id] or where
  end
  local function walk(dir)
    for entry in lfs.dir(dir) do
      if entry ~= "." and entry ~= ".." then
        local path = dir .. "/" .. entry
        local mode = lfs.attributes(path, "mode")
        if mode == "directory" then walk(path)
        elseif entry:match("%.cpp$") or entry:match("%.inl$") or entry:match("%.h$") then
          local skip = false
          for _, s in ipairs(SKIP) do if path:find(s, 1, true) then skip = true end end
          if not skip then
            -- 只看 OKReaderT(…) / OKReaderMsg(…) 括號裡的（%b() 配對），所以 reader.lang 這種「控制項的鍵」
            -- 不會被當成文字 id；一對括號裡有幾個 TEXT("reader.…") 就收幾個（三元運算子那種寫法也收得到）。
            local text = read(path) or ""
            for call in text:gmatch("OKReader[TM][%w]*(%b())") do
              for id in call:gmatch('TEXT%("(reader%.[%w_%.]+)"%)') do note(id, path) end
            end
            -- 表格那種寫法：一列資料直接把 id 當欄位（reader.style.<key>、reader.bone.<key>…），
            -- 畫的時候才 OKReaderT(Def.LabelId)。括號裡看不到，所以整份檔案再撈一次 TEXT("reader.…")，
            -- 扣掉 NOT_TEXT_IDS 裡那些「控制項的鍵」（pages.json 的 key，不是文字）。
            for id in text:gmatch('TEXT%("(reader%.[%w_%.]+)"%)') do
              -- 文字 id 一律是 reader.<區段>.<鍵>：兩個點、結尾不是點。只有一個點的是 MCP 事件名
              -- （reader.outfit_change…），結尾是點的是 Printf 拼 id 用的前綴（reader.mod_apply.）。
              if id:match("^reader%.[%w_]+%.[%w_%.]+$") and not NOT_TEXT_IDS[id] then note(id, path) end
            end
          end
        end
      end
    end
  end
  walk("Source/OpenKoikatsu")
  for _, file in ipairs({ "Config/ReaderEditor/pages.json", "Config/ReaderEditor/pages.swiss.json" }) do
    local text = read(file) or ""
    for id in text:gmatch('"name_id"%s*:%s*"([^"]+)"') do note(id, file) end
    for id in text:gmatch('"label_id"%s*:%s*"([^"]+)"') do note(id, file) end
  end
  return asked
end

local TABLES = {}
for _, lang in ipairs(LANGS) do TABLES[lang] = table_ids(lang) end
local ASKED = asked_ids()

T:case("the_three_tables_hold_the_same_ids", function(t)
  local missing = {}
  for _, lang in ipairs(LANGS) do
    for _, other in ipairs(LANGS) do
      for id in pairs(TABLES[other]) do
        if not TABLES[lang][id] then missing[#missing + 1] = ("%s 少了 %s（%s 有）"):format(lang, id, other) end
      end
    end
  end
  table.sort(missing)
  t:eq(missing, {})
end)

T:case("every_id_the_reader_asks_for_is_in_all_three", function(t)
  local missing = {}
  for id, where in pairs(ASKED) do
    for _, lang in ipairs(LANGS) do
      if not TABLES[lang][id] then missing[#missing + 1] = ("%s 沒有 %s（%s 問的）"):format(lang, id, where) end
    end
  end
  table.sort(missing)
  t:eq(missing, {})
end)

T:case("the_same_id_takes_the_same_arguments_in_every_language", function(t)
  -- 一個語言可以自己多用一個參數當 plural／select 的判斷（英文的 {count, plural, ...} 是這樣來的，
  -- 中文那句不需要數量）；多出來的參數只有不是判斷用的時候才算錯（打錯字的那種）。
  local function selector(text, name)
    return text:find("{%s*" .. name .. "%s*,%s*plural") ~= nil or text:find("{%s*" .. name .. "%s*,%s*select") ~= nil
  end
  local wrong = {}
  for id, text in pairs(TABLES["zh-TW"]) do
    local want = args_of(text)
    for _, lang in ipairs(LANGS) do
      local other = TABLES[lang][id]
      if other then
        local has = args_of(other)
        for name in pairs(want) do
          if not has[name] then wrong[#wrong + 1] = ("%s 的 %s 少了 {%s}"):format(lang, id, name) end
        end
        for name in pairs(has) do
          if not want[name] and not selector(other, name) then wrong[#wrong + 1] = ("%s 的 %s 多了 {%s}"):format(lang, id, name) end
        end
      end
    end
  end
  table.sort(wrong)
  t:eq(wrong, {})
end)

T:case("a_count_in_english_says_one_and_many_apart", function(t)
  -- 英文的數量句要用 {n, plural, one {...} other {...}}，不然 1 也會印成 "1 cards"。
  local flat = {}
  for id, text in pairs(TABLES["en"]) do
    for name in pairs(args_of(text)) do
      if (name == "count" or name == "shown" or name == "seconds")
        and not text:find(name .. "%s*,%s*plural") then
        flat[#flat + 1] = ("%s 的 {%s} 沒有 plural"):format(id, name)
      end
    end
  end
  table.sort(flat)
  t:eq(flat, {})
end)

-- 還剩多少條寫死的中文（和 Tools/count_reader_text.lua 同一個數法）：只報數，不讓測試失敗——
-- 這個數要一批一批往下掉，到 0 之前它不是錯，是進度。
local function hardcoded()
  local total, files = 0, 0
  local function walk(dir)
    for entry in lfs.dir(dir) do
      if entry ~= "." and entry ~= ".." then
        local path = dir .. "/" .. entry
        local mode = lfs.attributes(path, "mode")
        if mode == "directory" then walk(path)
        elseif entry:match("%.cpp$") or entry:match("%.inl$") then
          local skip = false
          for _, s in ipairs(SKIP) do if path:find(s, 1, true) then skip = true end end
          if not skip then
            local n = 0
            for literal in (read(path) or ""):gmatch('TEXT%("([^"]*)"%)') do
              if literal:find("[\228-\233][\128-\191][\128-\191]") then n = n + 1 end
            end
            total = total + n
            if n > 0 then files = files + 1 end
          end
        end
      end
    end
  end
  walk("Source/OpenKoikatsu")
  return total, files
end

print(("文字表 reader.* id：%d（三個語言一致時）"):format(#sorted(TABLES["zh-TW"])))
print(("程式與頁面定義檔問到的 id：%d"):format(#sorted(ASKED)))
print(("還寫死在程式裡的中文：%d 條（%d 個檔案）"):format(hardcoded()))

T:run()
