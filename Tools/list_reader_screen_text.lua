-- 讀卡器還沒進文字表的中文，按「會不會上畫面」分類。
--
-- 走查 UI-7 收尾用的：Tools\count_reader_text.lua 只給一個總數，這支說明那個總數裡哪些還要搬、
-- 哪些照規矩本來就不搬。判斷看的是「這個字面量待在哪一個呼叫裡」，不是它讀起來像什麼。
--
--   screen  進到畫面上的控制項、狀態列、進度條：SetText／FText::FromString／AddOption／SetToolTipText／
--           FixedText／SetHintText／ScreenNote／Show*Status／OKBusy／OKReaderT。這些要搬。
--   log     只進 log 或只給開發者看：UE_LOG／UE_CLOG／FAutoConsoleCommand／TAutoConsoleVariable／
--           AddError／AddInfo／TestEqual／TestTrue／checkf／ensureMsgf。這些不搬。
--   api     外部介面的值：MCP 的控制項名稱與工具說明（OKCharacterMCP*）、mod 事件名，以及行末標了
--           OK_IDENTITY 的那些（例如設定頁欄位的 MCP 鍵）。agent 會對字串比對，
--           跟著介面語言變就會壞掉，所以不搬（Docs/READER_I18N.md）。
--   data    來源資料的譯名字典：OKMotionLabelZh.cpp（日文動作名的中文讀法，1000 多列）與
--           OKBoneControls.h（Tools/generate_bone_controls.lua 產生的 ABMX 滑桿名）。不是 UI 的句子，
--           是資料的一種語言版本，由 OKMotionLabelDisplay 依語言決定要不要套。不搬。
--   def     頁面定義檔的檢查訊息與內建後備頁面樹（OKReaderScreen.cpp 的 BuildBaseCategories）：
--           前者只在我們自己的 pages.json 壞掉時印出來，後者只在那時才建得出來，所以永遠是繁體。
--           這本身就代表定義檔出了問題，不是給使用者看的畫面。不搬（Docs/READER_I18N.md 已知缺口）。
--   own     每個語言自己的寫法：語言選單的「繁體中文」「简体中文」「English」，行末標 OK_ENDONYM。
--           它們本來就不該跟著介面語言換，所以不入表。
--   fb      文字表讀不到時的備援字：靜態清單在語言還不知道的時候就建好（OKReaderUi.cpp 的 Sets()），
--           畫出來的那一份走 reader.settings.uiset_*。不搬。
--   ?       上面都不符：還沒判過的，大多是表格裡的一列或多行運算式，要人看一眼。
--
--   Tools\lua\lua.exe Tools\list_reader_screen_text.lua            每一類幾條
--   Tools\lua\lua.exe Tools\list_reader_screen_text.lua --screen   列出還要搬的那些（檔案:行 內容）
--   Tools\lua\lua.exe Tools\list_reader_screen_text.lua --unknown  列出還沒判過的
--   Tools\lua\lua.exe Tools\list_reader_screen_text.lua --def      列出定義檔檢查與後備頁面樹那一批

local lfs = require("lfs")

local root = (function()
  local here = arg[0]:gsub("\\", "/")
  if not here:match("^%a:/") and not here:match("^/") then
    here = lfs.currentdir():gsub("\\", "/") .. "/" .. here
  end
  local dir = here:gsub("/[^/]*$", "")
  for _ = 1, 8 do
    if lfs.attributes(dir .. "/OpenKoikatsu.uproject", "mode") == "file" then return dir end
    local up = dir:gsub("/[^/]*$", "")
    if up == dir then break end
    dir = up
  end
  error("找不到 OpenKoikatsu.uproject：從 " .. here .. " 往上找不到專案根目錄")
end)()

-- 街區、人群、Studio、互動場景、油漆各有自己的文字，不在讀卡器這一側。
-- 街區、人群、Studio、互動場景、油漆、街區女角的數值各有自己的文字，不在讀卡器這一側。
local SKIP = { "StreetSocial", "Crowd", "Studio", "Interaction", "Paint", "OKHScene", "OKStreetHeroine", "Tests/" }
local DATA_FILES = { "OKMotionLabelZh", "OKBoneControls" }
local API_FILES = { "OKCharacterMCP" }

local SCREEN = {
  "SetText", "SetToolTipText", "FText::FromString", "AddOption", "FixedText", "SetHintText",
  "ScreenNote", "ShowAnimationStatus", "ShowPairStatus", "ShowStatus", "ShowSaveStatus",
  "ShowSpeechStatus", "ShowNotice", "OKBusy", "OKReaderT", "OKReaderMsg",
}
local LOGONLY = {
  "UE_LOG", "UE_CLOG", "FAutoConsoleCommand", "TAutoConsoleVariable", "IConsoleManager",
  "AddError", "AddInfo", "TestEqual", "TestNotEqual", "TestTrue", "TestFalse", "checkf", "ensureMsgf",
}

-- 一整個函式都是「照規矩不搬」的：認出函式開頭那一行，直到下一個頂格的定義為止都算。
local REGIONS = {
  ["UOKReaderScreen::BuildBaseCategories"] = "def",
  ["UOKReaderScreen::ShowPagesErrors"] = "def",
  ["UOKReaderScreen::BuildModItem"] = "def",
  ["UOKReaderScreen::BuildModItems"] = "def",
  ["OKReaderPageItems::Build"] = "def",
  ["UOKReaderScreen::AuditControls"] = "log",
  ["UOKReaderScreen::SwitchTo"] = "log",	-- OutNote：ok.ReaderUI 這個主控台指令的回覆
  ["UOKReaderScreen::ControlPath"] = "api",
  ["UOKReaderScreen::CurrentTab"] = "api",
  ["const TArray<FSet>& Sets()"] = "fb",
  -- 規則（文字表的來源）打不開時的那段紅字：表格就是壞掉的那一個，只能寫在 C++ 裡，三種語言各一份（ERROR_LOG 2026-11-30）。
  ["FString OKReaderRulesProblem()"] = "def",
}

local function any(list, text)
  for _, k in ipairs(list) do if text:find(k, 1, true) then return true end end
  return false
end

local function has_cjk(text)
  for a, b, c in text:gmatch("(\227?[\228-\233])([\128-\191])([\128-\191])") do
    if a and b and c then return true end
  end
  return false
end

local counts = { screen = 0, log = 0, api = 0, data = 0, def = 0, fb = 0, own = 0, ["?"] = 0 }
local listed = {}

local function look(path, rel)
  local f = io.open(path, "rb"); if not f then return end
  local text = f:read("a"); f:close()
  local forced = any(DATA_FILES, rel) and "data" or (any(API_FILES, rel) and "api" or nil)
  local line = 0
  local region = nil
  local open_log = false
  for raw in (text .. "\n"):gmatch("([^\n]*)\n") do
    line = line + 1
    -- 一句 FAutoConsoleCommand 會跨好幾行，說明字在自己那一行：到分號為止都算同一句。
    if any(LOGONLY, raw) and not raw:find(";", 1, true) then open_log = true
    elseif open_log and raw:find(";", 1, true) then open_log = false end
    -- 頂格（不是縮排）又帶著 ( 的那一行是一個新定義的開頭：換到它，或離開上一個區段。
    -- 一個頂格的定義開始就離開上一個區段；認得的名字（不管縮不縮排）就進入它的區段。
    if raw:match("^[%w_]") and raw:find("(", 1, true) then region = nil end
    for name, tag in pairs(REGIONS) do if raw:find(name, 1, true) and raw:find("(", 1, true) then region = tag end end
    for literal in raw:gmatch('TEXT%("([^"]*)"%)') do
      if has_cjk(literal) then
        local tag = forced or region
        if not tag then
          if any(LOGONLY, raw) or open_log then tag = "log" end
          if raw:find("OK_IDENTITY", 1, true) then tag = "api" end
          if raw:find("OK_ENDONYM", 1, true) then tag = "own" end
          if any(SCREEN, raw) and not raw:find("OK_IDENTITY", 1, true)
            and not raw:find("OK_ENDONYM", 1, true) then tag = "screen" end
          tag = tag or "?"
        end
        counts[tag] = counts[tag] + 1
        listed[#listed + 1] = { tag = tag, where = rel .. ":" .. line, what = literal }
      end
    end
  end
end

local function walk(dir, rel)
  for entry in lfs.dir(dir) do
    if entry ~= "." and entry ~= ".." then
      local path, r = dir .. "/" .. entry, rel .. "/" .. entry
      local mode = lfs.attributes(path, "mode")
      if mode == "directory" then walk(path, r)
      elseif entry:match("%.cpp$") or entry:match("%.inl$") or entry:match("%.h$") then
        local skip = false
        for _, s in ipairs(SKIP) do if r:find(s, 1, true) then skip = true end end
        if not skip then look(path, r) end
      end
    end
  end
end

walk(root .. "/Source/OpenKoikatsu", "Source/OpenKoikatsu")

-- Tools/tests/test_reader_text.lua 把這支當模組 dofile 進去，用同一份分類當守門員：
-- screen 大於 0 就讓測試失敗，不必在兩個地方各寫一套規則。
if OK_READER_TEXT_AS_MODULE then return { listed = listed, counts = counts } end

local want = (arg[1] == "--screen" and "screen") or (arg[1] == "--unknown" and "?")
  or (arg[1] == "--def" and "def") or nil
if want then
  for _, row in ipairs(listed) do
    if row.tag == want then print(row.where .. "\t" .. row.what) end
  end
else
  print(("還要搬（screen）：%d 條"):format(counts.screen))
  print(("還沒判（?）：%d 條"):format(counts["?"]))
  print(("照規矩不搬：log %d、api %d、來源資料字典 data %d、定義檔檢查與後備頁面樹 def %d、備援字 fb %d、各語言自稱 own %d")
    :format(counts.log, counts.api, counts.data, counts.def, counts.fb, counts.own))
end
