-- Tools\lua\lua.exe Tools\tests\test_reader_property_pages.lua   (from the project root)
--
-- 卡片屬性（`category=properties`）落在哪一頁，是每一頁的 `pickers.properties` 決定的，而那是
-- **子字串比對**（`OKGalleryProperties.cpp:246`：`Key.Contains(token, 忽略大小寫) || Label.Contains(token)`）。
-- 子字串很容易寫得太寬：2026-12-18 之前「身子›皮膚」的 token 是 `body.`，於是乳暈、乳頭光澤、指甲、
-- 膚色、附加線條、胸部柔軟度／重量 **全部擠在那一頁**（48 列）；而「頭型與膚質」的 `detail`／`skin`／`paint`
-- 把**身體**的那幾項也抓到臉頁上。兩邊都「找得到」，但沒有一項在原作放它的那一格。
--
-- 所以這支守門比的不是「找不找得到」，是**落點**：每一個指名的屬性要落在**它那一頁，而且只有那一頁**。
-- **兩套 UI 各有自己的頁面檔**（`pages.json` 是 classic、`pages.swiss.json` 是 swiss，分類與頁名不同），
-- 所以兩份都要查：只改一份，另一套 UI 的玩家看到的還是舊的糊成一團的頁。
-- 鍵與標籤來自 `Docs/CHARACTER_EDITOR_PARITY_BODY_FACE.md` 第三節那張對照表，不是哪一張卡的內容。
local ok = require "ok"

local T = ok.test.suite("reader property pages")

local function read(file) local f = assert(io.open(file, "rb")); local s = f:read("a"); f:close(); return s end
local function load_pages(file) return ok.json.decode((read(file):gsub("^\239\187\191", ""))) end
local CLASSIC = "Config/ReaderEditor/pages.json"
local SWISS = "Config/ReaderEditor/pages.swiss.json"

-- 讀卡器自己的規則，逐字照抄 OKGalleryProperties.cpp:246。
local function matches(key, label, token)
  return key:lower():find(token:lower(), 1, true) ~= nil or (label or ""):find(token, 1, true) ~= nil
end

local function pages_for(doc, key, label)
  local hits = {}
  for _, cat in ipairs(doc.categories) do
    for _, sub in ipairs(cat.subs or {}) do
      local tokens = sub.pickers and sub.pickers.properties
      if tokens then
        for _, token in ipairs(tokens) do
          if matches(key, label, token) then hits[#hits + 1] = cat.name .. "›" .. sub.name break end
        end
      end
    end
  end
  table.sort(hits)
  return hits
end

-- 鍵、標籤，然後是它在兩套 UI 各自該落的那一頁。原作把每一項放在哪一格見
-- `CHARACTER_EDITOR_PARITY_BODY_FACE.md` §三的「原作分類」那一欄；swiss 的頁比較少，所以有幾格合併。
local PLACES = {
  -- 顔全体
  { "face.detailPower", "臉部／細節強度", "臉›臉型", "臉›臉型" },
  -- 頬／ほくろ
  { "face.cheekGlossPower", "臉部／臉頰光澤強度", "臉›臉頰", "臉›臉型" },
  { "face.moleLayout.0", "臉部／痣配置／1", "臉›臉頰", "臉›臉型" },
  -- 口
  { "face.lipGlossPower", "臉部／嘴唇光澤強度", "臉›嘴巴", "臉›鼻子・嘴巴・耳朵" },
  { "face.doubleTooth", "臉部／虎牙", "臉›嘴巴", "臉›鼻子・嘴巴・耳朵" },
  -- 眉
  { "face.eyebrowColor.0", "臉部／眉毛顏色／紅", "臉›眉毛", "臉›眉毛" },
  -- 目／目②
  -- 原作把眼睛切成兩頁：目（`CvsEye01`：眼形、眼線、眼影、描畫前面）與瞳（`CvsEye02`：瞳孔、漸層、
  -- 眼白、高光）。classic 照切，swiss 版面只有一頁「眼睛」，兩者都是刻意的。
  { "face.pupilWidth", "臉部／瞳孔寬度", "臉›瞳", "臉›眼睛" },
  { "face.whiteBaseColor.0", "臉部／眼白主要顏色／紅", "臉›瞳", "臉›眼睛" },
  { "face.foregroundEyes", "臉部／眼睛描畫前面", "臉›眼睛", "臉›眼睛" },
  -- メイク（臉的彩繪兩層，與服裝那層化妝）
  { "face.baseMakeup.paintLayout.0.0", "臉部／基礎化妝／彩繪配置／1／1", "臉›頭型與膚質", "臉›膚質與頭型" },
  { "makeup.paintColor.0.0", "化妝／彩繪顏色／1／紅", "臉›頭型與膚質", "臉›膚質與頭型" },
  -- 体全体
  { "body.detailPower", "身體／細節強度", "身子›全身", "身子›身體" },
  { "body.skinMainColor.0", "身體／皮膚主要顏色／紅", "身子›全身", "身子›身體" },
  { "body.skinSubColor.0", "身體／皮膚次要顏色／紅", "身子›全身", "身子›身體" },
  { "body.drawAddLine", "身體／附加線條", "身子›全身", "身子›身體" },
  -- 胸
  { "body.bustSoftness", "身體／胸部柔軟度", "身子›胸部", "身子›胸部" },
  { "body.bustWeight", "身體／胸部重量", "身子›胸部", "身子›胸部" },
  { "body.areolaSize", "身體／乳暈大小", "身子›胸部", "身子›胸部" },
  { "body.nipGlossPower", "身體／乳頭光澤強度", "身子›胸部", "身子›胸部" },
  -- 爪
  { "body.nailGlossPower", "身體／指甲光澤強度", "身子›指甲", "身子›指甲" },
  { "body.nailColor.0", "身體／指甲顏色／紅", "身子›指甲", "身子›指甲" },
  -- 日焼け／下毛
  { "body.sunburnColor.0", "身體／曬痕顏色／紅", "身子›皮膚", "身子›皮膚" },
  { "body.underhairColor.0", "身體／陰毛顏色／紅", "身子›皮膚", "身子›皮膚" },
  -- ボディペイント
  { "body.paintLayout.0.0", "身體／彩繪配置／1／1", "身子›身體彩繪", "身子›身體彩繪" },
}

for index, file in ipairs({ CLASSIC, SWISS }) do
  local doc = load_pages(file)
  local column = index + 2
  T:case(("every_named_property_lands_on_its_own_page_%s"):format(index == 1 and "classic" or "swiss"), function(t)
    for _, row in ipairs(PLACES) do
      t:eq(pages_for(doc, row[1], row[2]), { row[column] }, file .. " " .. row[1])
    end
  end)

  T:case(("physics_rows_reach_the_physics_page_%s"):format(index == 1 and "classic" or "swiss"), function(t)
    -- `physics.body` 以前**一頁都抓不到**（`physics.hair.*` 被「頭髮」的 `hair` 抓走、`physics.clothes`
    -- 被「衣服」的 `clothes` 抓走、飾品那幾條被「配件」抓走，只有身體那條沒人要）。
    for _, key in ipairs({ "physics.body", "physics.hair.back", "physics.clothes", "physics.outfit0.accessory0" }) do
      local hits, found = pages_for(doc, key, "物理／…"), false
      for _, page in ipairs(hits) do if page:find("›物理", 1, true) then found = true end end
      t:truthy(found, file .. " " .. key .. " 落在：" .. (#hits == 0 and "（沒有任何一頁）" or table.concat(hits, "、")))
    end
  end)
end

T:case("the_check_itself_catches_a_scope_that_is_too_wide", function(t)
  -- 這一格是上面幾格的反面測試：把「身子›皮膚」的 token 改回 2026-12-18 之前的 `body.`，
  -- 乳暈就會同時落在「皮膚」與「胸部」⇒ 偵測得出來。沒有這一格，上面幾格只要 `pages_for`
  -- 壞成永遠回傳一頁就會一直是綠的。
  local wide, changed = load_pages(CLASSIC), false
  for _, cat in ipairs(wide.categories) do
    for _, sub in ipairs(cat.subs or {}) do
      if cat.name == "身子" and sub.name == "皮膚" then sub.pickers.properties = { "body." } changed = true end
    end
  end
  t:truthy(changed, "找不到「身子›皮膚」這一頁")
  t:eq(pages_for(wide, "body.areolaSize", "身體／乳暈大小"), { "身子›皮膚", "身子›胸部" })
end)

T:run()
