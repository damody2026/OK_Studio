-- 讀卡器的文字還有多少沒進文字表。
--
-- 兩個數字：
--   * 寫死在程式裡的中文字串：讀卡器這一側的 .cpp／.inl 裡的 TEXT("…中文…") 字面量。這些永遠不會跟著
--     「設定 › 介面 › 語言」換，因為它們根本沒有 id（走查 UI-7，Docs/READER_WALKTHROUGH_FINDINGS_20261128.md）。
--   * 文字表裡的 reader.* id：Localization/<lang>/ui_text.toml 裡 [reader.*] 區段底下的鍵。
--
-- 每搬一批就跑一次，把兩個數字寫進那一批的 commit：第一個要往下掉，第二個要往上長。
--   Tools\lua\lua.exe Tools\count_reader_text.lua
--   Tools\lua\lua.exe Tools\count_reader_text.lua --list   （順便列出還沒搬的檔案，由多到少）

local lfs = require("lfs")

-- 從這個腳本往上找 OpenKoikatsu.uproject，當作專案根目錄；相對路徑就先接上現在的工作目錄
-- （`lua Tools/count_reader_text.lua` 與絕對路徑都要能跑）。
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

-- 讀卡器這一側：Source/OpenKoikatsu 扣掉街區、人群、Studio、互動場景、油漆那幾組（它們各自有自己的文字）。
local SKIP = { "StreetSocial", "Crowd", "Studio", "Interaction", "Paint", "OKHScene", "Tests/" }

local function skipped(path)
  for _, s in ipairs(SKIP) do if path:find(s, 1, true) then return true end end
  return false
end

local function has_cjk(text)
  -- UTF-8 的 CJK 統一漢字：E4..E9 開頭的三位元組序列就夠用了（全形標點不算字）。
  for a, b, c in text:gmatch("(\227?[\228-\233])([\128-\191])([\128-\191])") do
    if a and b and c then return true end
  end
  return false
end

local function count_file(path)
  local f = io.open(path, "rb")
  if not f then return 0 end
  local text = f:read("a")
  f:close()
  local n = 0
  for literal in text:gmatch('TEXT%("([^"]*)"%)') do
    if has_cjk(literal) then n = n + 1 end
  end
  return n
end

local function walk(dir, out)
  for entry in lfs.dir(dir) do
    if entry ~= "." and entry ~= ".." then
      local path = dir .. "/" .. entry
      local mode = lfs.attributes(path, "mode")
      if mode == "directory" then
        walk(path, out)
      elseif entry:match("%.cpp$") or entry:match("%.inl$") then
        if not skipped(path) then
          local n = count_file(path)
          if n > 0 then out[#out + 1] = { path = path, count = n } end
        end
      end
    end
  end
end

local files = {}
walk(root .. "/Source/OpenKoikatsu", files)
table.sort(files, function(a, b) return a.count > b.count end)

local hardcoded = 0
for _, f in ipairs(files) do hardcoded = hardcoded + f.count end

local function count_ids(lang)
  local path = root .. "/Content/IndependentResources/StreetSocialData/Localization/" .. lang .. "/ui_text.toml"
  local f = io.open(path, "rb")
  if not f then return nil end
  local text = f:read("a")
  f:close()
  local n, inside = 0, false
  for line in text:gmatch("[^\r\n]+") do
    local section = line:match("^%[([^%]]+)%]")
    if section then
      inside = section:match("^reader%.") ~= nil
    elseif inside and line:match("^%s*[%w_]+%s*=") then
      n = n + 1
    end
  end
  return n
end

print(("寫死在程式裡的中文字串：%d 條（%d 個檔案）"):format(hardcoded, #files))
for _, lang in ipairs({ "zh-TW", "zh-CN", "en" }) do
  local n = count_ids(lang)
  print(("文字表 %-5s 的 reader.* id：%s"):format(lang, n and tostring(n) or "（沒有這個表）"))
end

if arg[1] == "--list" then
  print("")
  print("還沒搬的檔案（由多到少）：")
  for _, f in ipairs(files) do
    print(("%5d  %s"):format(f.count, (f.path:gsub("^" .. root:gsub("%-", "%%-") .. "/", ""))))
  end
end
