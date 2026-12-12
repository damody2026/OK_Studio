-- 每一個塞進 `FKKRuntimeMaterialPart::Values` 的鍵，都要有人讀：
--   Tools\lua\lua.exe Tools\tests\test_part_values_readers.lua   （在專案根目錄跑）
--
-- 為什麼有這一支（2026-12-13）：`_OKItemAlpha` 被塞進 `Part.Values`（OK Studio 的道具透明度），
-- 而它**不是任何 shader 的 uniform**，也沒有人把它翻成一個 uniform —— 唯一讀它的地方是
-- `KKRuntimeSharedMaterial.cpp:296`，而那裡只用它**選 recipe**。
-- ⇒ 所以在共用 parent 這條路上，那個淡出值**完全沒有到畫面**（而編輯器裡 `#if WITH_EDITOR`
--   把淡出中的道具踢回它自己的 graph，所以**編輯器裡是對的、打包版才壞**）。
--
-- 那一類錯的形狀是：**那個值存在、那條算式存在，缺的是它們之間那一條線，而那條線沒有名字**
-- ⇒ 搜不到它 ⇒ 所以要一支會數的守門。細節見 Docs/MEASUREMENT_RULES.md
-- 「推一個後果之前，先確認那個值真的進到了算式裡」。
--
-- 這支測什麼：掃出所有 `Values.Add(TEXT("..."))` 的鍵，再看每個鍵在樹裡**除了那幾行之外**
-- 還有沒有出現過。沒有的就是死鍵。已知的兩個釘在 KNOWN 裡，所以這支擋的是**新**的死鍵。
--
-- 反面測試：下面 `case "負臂"` 用一個臨時目錄，裡面種一個只寫不讀的鍵，確認這把尺真的會指出它。

local ok = require "ok"
local lfs = require "lfs"

local T = ok.test.suite("part values readers")

-- 已知的兩個，連同它們為什麼在這裡。**修掉一個就把它從這裡刪掉**（刪了之後這支會自己確認）。
local KNOWN = {
  ["_EyeRotations"] =
    "KKRuntimeMaterial.cpp:262 寫它，而全樹沒有任何一處讀它。共用路徑刻意把 `_rotation` 歸零、改用備好的 UV"
    .. "（KKRuntimeSharedMaterial.cpp:392-399），所以它是那次改動留下的死重，不是畫面缺陷。",
  ["_OKItemAlpha"] =
    "只有 KKRuntimeSharedMaterial.cpp:296 讀它，而那裡只用它**選 recipe**；它不是任何 uniform，"
    .. "所以 OK Studio 的道具淡出在共用 parent 這條路上不生效（打包版才壞）。",
}

local EXTS = { [".cpp"] = true, [".h"] = true, [".inl"] = true }
local SKIP_DIR = { ["Intermediate"] = true, ["Binaries"] = true, [".git"] = true }

local function walk(root, out)
  for name in lfs.dir(root) do
    if name ~= "." and name ~= ".." then
      local path = root .. "/" .. name
      local attr = lfs.attributes(path)
      if attr and attr.mode == "directory" then
        if not SKIP_DIR[name] then walk(path, out) end
      elseif attr and attr.mode == "file" then
        if EXTS[name:match("(%.[%w]+)$") or ""] then out[#out + 1] = path end
      end
    end
  end
  return out
end

-- 掃一棵樹：回 { writes = {key -> {file:line…}}, mentions = {key -> 非寫入的出現次數} }
local function scan(roots)
  local files = {}
  for _, r in ipairs(roots) do if lfs.attributes(r, "mode") == "directory" then walk(r, files) end end
  local writes, lines_by_key = {}, {}
  for _, path in ipairs(files) do
    local f = io.open(path, "rb"); if f then
      local n = 0
      for line in f:lines() do
        n = n + 1
        for key in line:gmatch('Values%.Add%(TEXT%("([^"]+)"%)') do
          writes[key] = writes[key] or {}
          writes[key][#writes[key] + 1] = path .. ":" .. n
          lines_by_key[key] = lines_by_key[key] or {}
          lines_by_key[key][path .. ":" .. n] = true
        end
      end
      f:close()
    end
  end
  -- 再走一遍，數每個鍵「不在它自己那幾行」的出現次數
  local mentions = {}
  for key in pairs(writes) do mentions[key] = 0 end
  for _, path in ipairs(files) do
    local f = io.open(path, "rb"); if f then
      local n = 0
      for line in f:lines() do
        n = n + 1
        local here = path .. ":" .. n
        for key in pairs(writes) do
          if not (lines_by_key[key] and lines_by_key[key][here]) and line:find('"' .. key .. '"', 1, true) then
            mentions[key] = mentions[key] + 1
          end
        end
      end
      f:close()
    end
  end
  return { writes = writes, mentions = mentions, files = #files }
end

local ROOTS = { "Plugins", "Source" }

-- `OK_PART_VALUES_NO_KNOWN=1`：**忽略 KNOWN**，讓這支在今天的樹上就 FAIL ——
-- 那是它自己的「有牙」自證（照 Docs/MEASUREMENT_RULES.md：沒做過反面測試的檢查，
-- 不知道它測不測得出來）。2026-12-13 跑它的結果：**FAIL，點名
-- `_EyeRotations（寫在 …/KKRuntimeMaterial.cpp:262）`**。
-- 而它**不會**點名 `_OKItemAlpha` —— 那個鍵有人提到（`KKRuntimeSharedMaterial.cpp:296`），
-- 所以這把尺看它是「有人讀」；它在 KNOWN 裡是為了記下**那個讀法只選 recipe、值沒到畫面**，
-- 而那一點**這支測不出來**（要靠讀碼）。兩種「沒到畫面」要分開看。
local IGNORE_KNOWN = (os.getenv("OK_PART_VALUES_NO_KNOWN") or "") ~= ""

-- 判決：哪些鍵是「寫了而全樹沒人讀」，而且不在 KNOWN 裡。兩個 case 用的是同一支。
local function dead_keys(r)
  local dead = {}
  for key, count in pairs(r.mentions) do
    if count == 0 and (IGNORE_KNOWN or not KNOWN[key]) then
      dead[#dead + 1] = key .. "（寫在 " .. table.concat(r.writes[key], "、") .. "）"
    end
  end
  table.sort(dead)
  return dead
end

T:case("每一個 Values 鍵都有人讀（已知的兩個釘在 KNOWN）", function(t)
  local r = scan(ROOTS)
  -- 活性證明：這把尺真的在量東西（掃到檔案、掃到鍵），否則它的沉默會和通過一樣。
  t:greater(r.files, 300, "只掃到 " .. r.files .. " 個檔，這把尺沒有在量東西")
  local n = 0; for _ in pairs(r.writes) do n = n + 1 end
  t:greater(n, 10, "只掃到 " .. n .. " 個 Values 鍵，掃法可能壞了")
  -- 對照：一個一定有人讀的鍵，必須被看成「有人讀」。
  t:truthy(r.writes["_ShadowColor"], "沒掃到 _ShadowColor 的寫入，掃法壞了")
  t:greater(r.mentions["_ShadowColor"] or 0, 0, "_ShadowColor 被當成沒人讀，掃法壞了")

  t:eq(dead_keys(r), {}, "有新的死鍵：塞進 Part.Values 而全樹沒人讀它 —— 那個值到不了畫面")

  -- 釘住已知的兩個：修掉一個（讓它有人讀）之後，請把它從 KNOWN 刪掉。
  for key, why in pairs(KNOWN) do
    t:truthy(r.writes[key], "KNOWN 裡的 " .. key .. " 已經沒有人寫它了 ⇒ 請從 KNOWN 刪掉")
    if key == "_EyeRotations" then
      t:eq(r.mentions[key], 0, "_EyeRotations 現在有人讀了 ⇒ 請從 KNOWN 刪掉。（" .. why .. "）")
    end
  end
end)

T:case("負臂：種一個只寫不讀的鍵，這把尺要指出它", function(t)
  local dir = os.getenv("TEMP") or os.getenv("TMPDIR") or "."
  local root = dir .. "/ok_part_values_negative"
  os.execute('cmd /c rmdir /s /q "' .. root:gsub("/", "\\") .. '" 2>nul')
  lfs.mkdir(root)
  local f = assert(io.open(root .. "/Planted.cpp", "wb"))
  -- 一個有人讀的（對照）與一個沒人讀的（要被抓到）。
  f:write('void A(){ Part.Values.Add(TEXT("_OKFakeReadKey"),1); }\n')
  f:write('void B(){ const auto* X=P.Values.Find(TEXT("_OKFakeReadKey")); }\n')
  f:write('void C(){ Part.Values.Add(TEXT("_OKFakeDeadKey"),1); }\n')
  f:close()

  local r = scan({ root })
  t:eq(r.mentions["_OKFakeDeadKey"], 0, "負臂：種下的死鍵應該被看成沒人讀")
  t:greater(r.mentions["_OKFakeReadKey"] or 0, 0, "負臂：種下的活鍵應該被看成有人讀")
  -- 而真正要驗的是**判決**，不只是掃描：上面那個 case 用的同一支 `dead_keys`，
  -- 在這個種了死鍵的樹上必須回一個**非空**的清單（也就是那一句 `t:eq(…, {})` 真的會 FAIL）。
  local dead = dead_keys(r)
  t:eq(#dead, 1, "負臂：判決應該指出剛好一個死鍵，得到 " .. table.concat(dead, "、"))
  t:truthy(dead[1]:find("_OKFakeDeadKey", 1, true), "負臂：指出的不是種下的那一個：" .. dead[1])
  t:falsy(dead[1]:find("_OKFakeReadKey", 1, true), "負臂：把有人讀的那一個也算成死鍵了")
  os.execute('cmd /c rmdir /s /q "' .. root:gsub("/", "\\") .. '" 2>nul')
end)

T:run()
