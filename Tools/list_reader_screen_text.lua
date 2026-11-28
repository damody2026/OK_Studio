-- 讀卡器還沒進文字表的中文，按「會不會上畫面」分類。
--
-- 走查 UI-7 收尾用的：Tools\count_reader_text.lua 只給一個總數，這支說明那個總數裡哪些還要搬、
-- 哪些照規矩本來就不搬。判斷看的是「這個字面量待在哪一個呼叫裡」，不是它讀起來像什麼。
--
--   screen  進到畫面上的控制項、狀態列、進度條：SetText／FText::FromString／AddOption／SetToolTipText／
--           FixedText／SetHintText／ScreenNote／Show*Status／OKBusy／OKReaderT。這些要搬。
--   log     只進 log 或只給開發者看：UE_LOG／UE_CLOG／FAutoConsoleCommand／TAutoConsoleVariable／
--           AddError／AddInfo／TestEqual／TestTrue／checkf／ensureMsgf。這些不搬。
--   api     外部介面的值：MCP 的控制項名稱與工具說明（OKCharacterMCP*）、mod 事件名。agent 會對字串比對，
--           跟著介面語言變就會壞掉，所以不搬（Docs/READER_I18N.md）。
--   data    來源資料的譯名字典：OKMotionLabelZh.cpp（日文動作名的中文讀法，1000 多列）與
--           OKBoneControls.h（Tools/generate_bone_controls.lua 產生的 ABMX 滑桿名）。不是 UI 的句子，
--           是資料的一種語言版本，由 OKMotionLabelDisplay 依語言決定要不要套。不搬。
--   ?       上面都不符：還沒判過的，大多是表格裡的一列或多行運算式，要人看一眼。
--
--   Tools\lua\lua.exe Tools\list_reader_screen_text.lua            每一類幾條
--   Tools\lua\lua.exe Tools\list_reader_screen_text.lua --screen   列出還要搬的那些（檔案:行 內容）
--   Tools\lua\lua.exe Tools\list_reader_screen_text.lua --unknown  列出還沒判過的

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
local SKIP = { "StreetSocial", "Crowd", "Studio", "Interaction", "Paint", "OKHScene", "Tests/" }
local DATA_FILES = { "OKMotionLabelZh", "OKBoneControls" }
local API_FILES = { "OKCharacterMCP" }

local SCREEN = {
  "SetText", "SetToolTipText", "FText::FromString", "AddOption", "FixedText", "SetHintText",
  "ScreenNote", "ShowAnimationStatus", "ShowPairStatus", "ShowStatus", "ShowSaveStatus",
  "ShowSpeechStatus", "ShowNotice", "OKBusy", "OKReaderT", "OKReaderMsg",
}
local LOGONLY = {
  "UE_LOG", "UE_CLOG", "FAutoConsoleCommand", "TAutoConsoleVariable", "IConsoleManager",
  "AddError", "AddInfo", "TestEqual", "TestTrue", "checkf", "ensureMsgf",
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

local counts = { screen = 0, log = 0, api = 0, data = 0, ["?"] = 0 }
local listed = {}

local function look(path, rel)
  local f = io.open(path, "rb"); if not f then return end
  local text = f:read("a"); f:close()
  local forced = any(DATA_FILES, rel) and "data" or (any(API_FILES, rel) and "api" or nil)
  local line = 0
  for raw in (text .. "\n"):gmatch("([^\n]*)\n") do
    line = line + 1
    for literal in raw:gmatch('TEXT%("([^"]*)"%)') do
      if has_cjk(literal) then
        local tag = forced
        if not tag then
          if any(LOGONLY, raw) then tag = "log" end
          if any(SCREEN, raw) then tag = "screen" end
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

local want = (arg[1] == "--screen" and "screen") or (arg[1] == "--unknown" and "?") or nil
if want then
  for _, row in ipairs(listed) do
    if row.tag == want then print(row.where .. "\t" .. row.what) end
  end
else
  print(("還要搬（screen）：%d 條"):format(counts.screen))
  print(("還沒判（?）：%d 條"):format(counts["?"]))
  print(("照規矩不搬：log %d、api %d、來源資料字典 data %d")
    :format(counts.log, counts.api, counts.data))
end
