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

-- ja：KK／KKS 介面的「原文」（原作捏人畫面的日文），讀卡器的 reader.* 一條不少，所以和另外三個一起檢。
local LANGS = { "zh-TW", "zh-CN", "en", "ja" }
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
  for _, file in ipairs({ "Config/ReaderEditor/pages.json", "Config/ReaderEditor/pages.swiss.json", "Config/ReaderEditor/pages.maker.json", "Config/ReaderEditor/pages.swisseditor.json" }) do
    local text = read(file) or ""
    for id in text:gmatch('"name_id"%s*:%s*"([^"]+)"') do note(id, file) end
    for id in text:gmatch('"label_id"%s*:%s*"([^"]+)"') do note(id, file) end
  end
  return asked
end

-- `*OKReaderT(...)` 取的是暫時 FString 的內容指標，只在同一個完整運算式裡有效。當成呼叫的引數沒問題；
-- 放進大括號初始化串列、或指派給 TCHAR* 變數，那個指標就活得比字串久，畫出來的是那塊記憶體當下的
-- 任何東西（2026-11-28 的物理後端下拉：見 Docs/ERROR_LOG.md）。編譯不會警告，上面那幾項也查不到。
--
-- 判法：往前走到最近一個沒配對的開括號。是 "(" 就是引數，放行；是 "{" 就是初始化串列，擋下。
-- 走到 ";" 還沒遇到開括號的，是一般敘述，看它有沒有宣告／指派 TCHAR*。
local NEWLINE = string.char(10)
local function blank_literals(text)
  -- 先把字串與字元常數塗白，免得字面量裡的括號影響上面的配對。
  local out, i, n = {}, 1, #text
  while i <= n do
    local c = text:sub(i, i)
    if c == '"' or c == "'" then
      local quote, j = c, i + 1
      while j <= n do
        local d = text:sub(j, j)
        if d == "\\" then j = j + 2
        elseif d == quote then break
        elseif d == NEWLINE then break
        else j = j + 1 end
      end
      out[#out + 1] = (" "):rep(math.min(j, n) - i + 1)
      i = math.min(j, n) + 1
    else
      out[#out + 1] = c
      i = i + 1
    end
  end
  return table.concat(out)
end

local function dangling_uses(text, where)
  local bare = blank_literals(text)
  local found = {}
  local at = 1
  while true do
    local start = bare:find("%*%s*OKReader[TM]%w*%s*%(", at)
    if not start then break end
    at = start + 1
    local parens, braces, i, verdict = 0, 0, start - 1, nil
    while i >= 1 and not verdict do
      local c = bare:sub(i, i)
      if c == ")" then parens = parens + 1
      elseif c == "}" then braces = braces + 1
      elseif c == "(" then
        if parens > 0 then parens = parens - 1 else verdict = "arg" end
      elseif c == "{" then
        if braces > 0 then braces = braces - 1 else verdict = "brace" end
      elseif c == ";" and parens == 0 and braces == 0 then verdict = "statement"
      end
      i = i - 1
    end
    local line = select(2, text:sub(1, start):gsub(NEWLINE, "")) + 1
    if verdict == "brace" then
      found[#found + 1] = ("%s:%d 把 *OKReader… 放進初始化串列（指標會懸垂，那一欄改存 id）"):format(where, line)
    elseif verdict ~= "arg" then
      local stmt = text:sub(math.max(1, start - 200), start)
      stmt = stmt:match("[;{}]([^;{}]*)$") or stmt
      if stmt:find("TCHAR%s*%*") then
        found[#found + 1] = ("%s:%d 把 *OKReader… 指派給 TCHAR*（指標會懸垂，改存 FString 或 id）"):format(where, line)
      end
    end
  end
  return found
end

local TABLES = {}
for _, lang in ipairs(LANGS) do TABLES[lang] = table_ids(lang) end
local ASKED = asked_ids()

-- 同一個區段裡寫兩次同一個鍵：TOML 讀不下去，整張表開不起來，畫面上每一條字都變成 id
-- （2026-11-28 就是這樣，reader.mods.accessory_slot 重覆）。
T:case("no_id_is_written_twice", function(t)
  local twice = {}
  for _, lang in ipairs(LANGS) do
    local text = assert(read(TABLE_DIR:format(lang)))
    local seen, section = {}, nil
    for line in text:gmatch("[^\r\n]+") do
      local name = line:match("^%[([^%]]+)%]")
      if name then section = name
      elseif section then
        local key = line:match("^%s*([%w_]+)%s*=")
        if key then
          local full = section .. "." .. key
          if seen[full] then twice[#twice + 1] = lang .. " " .. full else seen[full] = true end
        end
      end
    end
  end
  table.sort(twice)
  t:eq(twice, {})
end)

-- 值裡一個沒跳脫的雙引號，TOML 在那裡就斷行，整張表開不起來，畫面上每一條字變回 id
-- （2026-12-18：英文表的 reader.acc.source_note 寫了 `""Mirror" is a copy …`，讀卡器的 notice
-- 直接印出 parse error 的行號，而這支測試當時是綠的——它自己的讀法比 TOML 寬）。
-- 這裡照 TOML 的 basic string 規矩檢一次：引號要嘛跳脫，要嘛就是字串的結尾。
local function unescaped_quote(value)
  local i = 1
  while i <= #value do
    local c = value:sub(i, i)
    if c == "\\" then i = i + 2
    elseif c == '"' then return true
    else i = i + 1 end
  end
  return false
end

T:case("no_value_has_an_unescaped_quote", function(t)
  local bad = {}
  for _, lang in ipairs(LANGS) do
    local text = assert(read(TABLE_DIR:format(lang)))
    local n = 0
    for line in text:gmatch("[^\r\n]+") do
      n = n + 1
      local key, value = line:match('^%s*([%w_]+)%s*=%s*"(.*)"%s*$')
      if key and unescaped_quote(value) then bad[#bad + 1] = ("%s:%d %s"):format(lang, n, key) end
    end
  end
  table.sort(bad)
  t:eq(bad, {})
  -- 反面測試：這支檢查真的抓得到那種行（沒做過反面測試的檢查，不知道它測不測得出來）。
  t:truthy(unescaped_quote([["Mirror" is a copy]]))
  t:truthy(not unescaped_quote([[\"Mirror\" is a copy]]))
end)

T:case("the_zh_tw_table_is_not_simplified", function(t)
  -- A row pasted from the zh-CN table reads as Simplified on a Traditional screen and nobody notices until a
  -- player does (2026-11-30: reader.load.loaded was 「已加载3D」, no_game_folder was 「找不到游戏目录」).
  -- Only reader.* is checked: the street's own rows include prompts that quote a Simplified character on purpose.
  local SIMPLIFIED = "载设这开们为会时门应长东车实现发点击线样图话语说过还进间关组织级纪约练给红绿纸经统编缩总题问选书备换辑败际处务军决况减创动劳区医华协单卖卫压历县参变听员响园国场坚岁岛币师带帮广庆张归当录态怀恋惊戏战扩扫担拟择挥损据摆数断旧显术机杀杂权条来极构标树桥档检楼欢欧残毁毕气汉汤沟测济涨渐满滚灭灯灵炉烟烦热爱状独猫献产疯盘监码础确礼积称稳穷竞笔筑简类粮罗联脑脚脸节药获营见观规觉计认议记讲许论访证评识试询详误请贝负货质费资输软转边运连选额项驱验鸡"
  local bad = {}
  for id, text in pairs(TABLES["zh-TW"]) do
    if id:match("^reader%.") then
      for ch in text:gmatch(utf8 and utf8.charpattern or "[%z\1-\127\194-\244][\128-\191]*") do
        if SIMPLIFIED:find(ch, 1, true) then bad[#bad + 1] = id .. " [" .. ch .. "] " .. text; break end
      end
    end
  end
  table.sort(bad)
  t:eq(bad, {})
end)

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

-- 介面風格的名字與說明是拼出來的 id（reader.settings.uiset_<set>、…_about），上面那一項看不到：2026-12-21 加了
-- swisseditor，四張表都沒有它的字，畫面靠程式裡的後備字，英文與簡中也是繁中。所以照 OKReaderUi.cpp 登記的
-- UI set 一套一套問。
local function ui_set_words_missing(source, tables)
  local missing, sets = {}, 0
  for name in source:gmatch('Each%.Name%s*=%s*TEXT%("([%w_]+)"%)') do
    sets = sets + 1
    for _, suffix in ipairs({ "", "_about" }) do
      for _, lang in ipairs(LANGS) do
        local id = "reader.settings.uiset_" .. name .. suffix
        if (tables[lang][id] or "") == "" then missing[#missing + 1] = lang .. " 沒有 " .. id end
      end
    end
  end
  table.sort(missing)
  return missing, sets
end

T:case("every_ui_set_has_its_name_and_line_in_every_table", function(t)
  local source = assert(read("Source/OpenKoikatsu/OKReaderUi.cpp"))
  local missing, sets = ui_set_words_missing(source, TABLES)
  t:eq(missing, {})
  -- 真的讀到登記的那幾套（寫法改了就找不到，沉默會和通過一樣）。
  t:truthy(sets >= 7, "只找到 " .. sets .. " 套 UI set")
  -- 反面測試：表裡沒有的那一套要抓得到。
  local caught = ui_set_words_missing('Each.Name = TEXT("nosuchset");', TABLES)
  t:eq(#caught, 2 * #LANGS)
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

T:case("no_reader_string_pointer_outlives_its_string", function(t)
  local bad = {}
  local function walk(dir)
    for entry in lfs.dir(dir) do
      if entry ~= "." and entry ~= ".." then
        local path = dir .. "/" .. entry
        local mode = lfs.attributes(path, "mode")
        if mode == "directory" then walk(path)
        elseif entry:match("%.cpp$") or entry:match("%.inl$") or entry:match("%.h$") then
          for _, hit in ipairs(dangling_uses(read(path) or "", path)) do bad[#bad + 1] = hit end
        end
      end
    end
  end
  walk("Source/OpenKoikatsu")
  table.sort(bad)
  t:eq(bad, {})
end)

T:case("the_dangling_pointer_check_catches_both_shapes", function(t)
  -- 反面測試：上面那一項只有在抓得到的時候才有意義。
  local caught = dangling_uses([[
    struct FRow{const TCHAR* Label;int32 N;};
    const FRow Rows[]={{*OKReaderT(TEXT("reader.phys.physx")),0}};
    const TCHAR* Name = *OKReaderT(TEXT("reader.phys.verlet"));
  ]], "fake.cpp")
  t:eq(#caught, 2)
  -- 當成引數的照樣放行，不然誰都不敢用。
  local fine = dangling_uses([[
    Row(*OKReaderT(TEXT("reader.display.font_size")),TEXT("EditorFontSize"),6,24,Value);
    Button(TEXT("LoadPartner"),*OKReaderT(TEXT("reader.pair.load_partner")));
    if(!OKPickFile(*OKReaderT(TEXT("reader.clothes.filter_ok")),*OKReaderT(TEXT("reader.clothes.pick_to_apply")),Out))return;
  ]], "fake.cpp")
  t:eq(fine, {})
end)

-- 會畫出來的字已經全部入表（UI-7 第十二批）。這一項是守門員：以後有人再寫死一條畫面上的中文，
-- 這裡就 FAIL。分類用的是 Tools/list_reader_screen_text.lua 那一份規則（screen／log／api／data／
-- def／fb／own），不在這裡另寫一套；判斷不了的會落進「?」，那也要 FAIL——每一條都要有人判過。
local function buckets()
  OK_READER_TEXT_AS_MODULE = true
  local scan = dofile("Tools/list_reader_screen_text.lua")
  OK_READER_TEXT_AS_MODULE = nil
  return scan
end

-- 下拉選單的選項是文字表的字時，換語言要有人把整張清單重寫一次：UComboBoxString 不能就地改一列的字，
-- 所以只有「整張清單再寫一次、選中的那一列按序號（身分）挑回來」這一招。開機建一次、沒有人重寫的下拉，
-- 玩家換了語言畫面上就有一塊留在舊語言（2026-11-30 的渲染風格下拉、2026-12-01 的嘴型清單都是這樣）。
--
-- 判法：某個成員在 AddOption(…OKReaderT／OKReaderMsg…) 裡拿到表裡的字，那它要嘛本身就在
-- Refresh*／Fill*／Relabel* 這一族函式裡被寫，要嘛被 Relist(…)／Relabel…(…)／OKRelabelFirstOption(…)
-- 這種「幫手」點名。兩者都沒有就是漏的。
-- 看不到的那一類：清單裡存的是「已經翻好的字串」（PairCatalogueLabels 以前就是），這裡查不出來，
-- 由 C++ 的 OpenKoikatsu.Pair.CatalogueLabelLanguage 用行為擋。
local COMBO_LOCALS = { Combo = true, C = true, A = true, B = true, Choice = true,
                       Style = true, From = true, Tint = true, Input = true, Slider = true }

local function combo_relist(texts)
  local built, relisted = {}, {}
  for path, text in pairs(texts) do
    local fn = "?"
    for line in text:gmatch("[^" .. NEWLINE .. "]+") do
      local name = line:match("^[%w_]+[%w_:<>&*%s]*::([%w_]+)%s*%(")
      if name then fn = name end
      local refresh = fn:match("^Refresh") or fn:match("^Fill") or fn:match("^Relabel")
      for who in line:gmatch("Relist%s*%(%s*([%w_]+)") do relisted[who] = true end
      for who in line:gmatch("Relabel[%w_]*%s*%(%s*([%w_]+)") do relisted[who] = true end
      for who in line:gmatch("([%w_]+)%s*%[?[%w_]*%]?%s*%->%s*ClearOptions") do
        if fn:match("^Fill") or fn:match("^Refresh") or fn:match("^Relabel") then relisted[who] = true end
      end
      -- `Combos[Side]->AddOption(…)` 也要認得出是 Combos 那一排，不是 "Side"。
      for who, args in line:gmatch("([%w_]+)%s*%[?[%w_]*%]?%s*%->%s*AddOption%s*(%b())") do
        -- 讀卡器問 OKReaderT／OKReaderMsg，1 對 1 與 H 場景問 ui.* 那張表的 OKT／OKMsg：都是表裡的字。
        local worded = args:find("OKReaderT", 1, true) or args:find("OKReaderMsg", 1, true)
          or args:find("OKT(", 1, true) or args:find("OKMsg(", 1, true)
        if worded and not COMBO_LOCALS[who] then
          if refresh then relisted[who] = true
          else built[who] = built[who] or (path .. " 的 " .. fn) end
        end
      end
    end
  end
  local missing = {}
  for who, where in pairs(built) do
    if not relisted[who] then
      missing[#missing + 1] = ("%s 的選項是表裡的字，建在 %s，換語言沒有人重寫"):format(who, where)
    end
  end
  table.sort(missing)
  return missing
end

-- 這一項的範圍比上面那幾項大：`OKHScene.cpp` 與 `OKInteractionScene.cpp` 走 `ui.*` 那張表、不在 id 檢查
-- 的範圍內，但它們的下拉一樣會留在舊語言（2026-12-01），所以這裡要看。
local DROPDOWN_EXTRA = { "Source/OpenKoikatsu/OKHScene.cpp", "Source/OpenKoikatsu/OKInteractionScene.cpp" }

local function reader_sources()
  local texts = {}
  local function walk(dir)
    for entry in lfs.dir(dir) do
      if entry ~= "." and entry ~= ".." then
        local path = dir .. "/" .. entry
        local mode = lfs.attributes(path, "mode")
        if mode == "directory" then walk(path)
        elseif entry:match("%.cpp$") or entry:match("%.inl$") then
          local skip = false
          for _, sk in ipairs(SKIP) do if path:find(sk, 1, true) then skip = true end end
          if not skip then texts[path] = read(path) or "" end
        end
      end
    end
  end
  walk("Source/OpenKoikatsu")
  for _, path in ipairs(DROPDOWN_EXTRA) do texts[path] = read(path) or "" end
  return texts
end

T:case("every_word_dropdown_is_written_again_on_a_language_change", function(t)
  t:eq(combo_relist(reader_sources()), {})
end)

T:case("the_dropdown_check_catches_one_that_is_never_rewritten", function(t)
  -- 反面測試：抓不到的守門測等於沒有。
  local caught = combo_relist({ ["fake.cpp"] = [[
void UOKCharacterController::BuildThings()
{
	ForgottenCombo->AddOption(OKReaderT(TEXT("reader.light.style_hg")));
	MindedCombo->AddOption(OKReaderT(TEXT("reader.light.style_hg")));
}
void UOKCharacterController::RefreshThingLabels()
{
	MindedCombo->ClearOptions();MindedCombo->AddOption(OKReaderT(TEXT("reader.light.style_hg")));
}
]] })
  t:eq(#caught, 1)
  t:contains(caught[1], "ForgottenCombo")
end)

T:case("no_new_hardcoded_screen_text", function(t)
  local scan = buckets()
  local left = {}
  for _, row in ipairs(scan.listed) do
    if row.tag == "screen" or row.tag == "?" then
      left[#left + 1] = row.tag .. " " .. row.where .. "	" .. row.what
    end
  end
  table.sort(left)
  t:eq(left, {})
end)

-- 還剩多少條寫死的中文（和 Tools/count_reader_text.lua 同一個數法）：只報數，不讓測試失敗——
-- 剩下的都是判過不搬的那幾類（動作名字典、後備頁面樹與主控台報告、MCP 的鍵）。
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

T:case("a_generated_table_does_not_smuggle_screen_text_past_the_term_table", function(t)
  -- **一个被生成的档会绕过所有只看手写来源的门。** 2026-12-11：七根碰撞体滑桿的中文标签
  -- 被我硬写进 `Tools/generate_bone_controls.lua`，而这支测试当时 11 tests OK ——
  -- 它扫的是 `Source/OpenKoikatsu` 的 `.cpp`／`.inl`，看不到产生器；
  -- 而 UE 那道 `OpenKoikatsu.Gallery.ChineseSettings` 检查的是「label 有没有中文」，
  -- 我那个字**已经是中文**，所以也照样绿。画面上出来的是「腰部碰撞範圍 2 縮放 位移 X」
  -- （绕过词条表 ⇒ 别的语言拿不到；而 `advanced` 的 `split(label, " Scale")` 又切不掉中文）。
  --
  -- 所以这里量的是**产生器自己**：`OKBoneControls.h` 的标签是 emit 时由 `M.translate_label`
  -- 翻出来的 ⇒ **产生器里的程式必须是 ASCII**，画面上的字一律由词条表给。
  -- 注解不算（它到不了标签），所以先去掉 Lua 注解再看。
  local GENERATORS = { "Tools/generate_bone_controls.lua" }
  local function strip_lua_comments(src)
    src = src:gsub("%-%-%[%[.-%]%]", "")            -- --[[ 块注解 ]]
    return (src:gsub("%-%-[^\n]*", ""))            -- -- 行注解
  end
  local bad = {}
  for _, rel in ipairs(GENERATORS) do
    local src = assert(ok.path.read_text(rel), rel .. " 读不到 —— 这支检查的沉默会和通过一样")
    -- 活性证明：档案真的读进来了，而且里面真的有字串可量。
    t:truthy(#src > 2000, rel .. " 只有 " .. #src .. " 个字元，这把尺没有在量东西")
    local code = strip_lua_comments(src)
    t:truthy(code:find('TEXT(', 1, true) or code:find('"', 1, true), rel .. " 去掉注解后没有字串了")
    for line in code:gmatch("[^\n]+") do
      if line:find("[\194-\244][\128-\191]") then
        bad[#bad + 1] = rel .. ": " .. line:gsub("^%s+", "")
      end
    end
  end
  table.sort(bad)
  t:eq(bad, {})
end)

T:run()
