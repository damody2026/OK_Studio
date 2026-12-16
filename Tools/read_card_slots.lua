-- 只讀人物卡自己的資料，印出每一套服裝的飾品格與頭髮槽 —— **不開卡、不碰基礎庫、不讀 mods 樹**。
--
-- 為什麼要有這支：走查說「開卡沒有可畫的頭髮」的 910 張裡，有 427 張連一個可見飾品都沒有。
-- 「開卡沒看到」和「卡裡沒寫」是兩件事，而要分開只能從**卡片原始位元組**讀（協調者 2026-12-17）。
-- 拿我們開卡的結果去證明我們開卡沒漏，是自己證明自己。
--
-- 卡片版面（抄自 `Tools/ok-extract/src/card.rs:2628` 的 `parse_card_bytes_mode_cached`，不是猜的）：
--   IEND 之後： i32 product ／ .NET 字串 marker ／ .NET 字串 version ／ i32 faceLen（跳過那麼多位元組）
--   ／ i32 headerLen＋header 的 msgpack（`lstInfo`: 每塊的 name/pos/size）／ i64 total ／ 各塊的資料。
-- `Custom` 塊有 `hair.parts[]`（頭髮四槽），`Coordinate` 塊是每一套服裝的陣列，裡面
-- `accessory.parts[]` 是原版 20 格；MoreAccessories 的擴充格與 Sideloader 的 GUID 對照表在 `KKEx` 塊
-- （也是普通 msgpack，可能前面多 4 個位元組，見 `card.rs:2385 read_card_extended`）。
--
-- 用法：
--   lua.exe Tools/read_card_slots.lua <卡片>...            -- 人看的
--   lua.exe Tools/read_card_slots.lua --tsv <輸出> @<清單>  -- 一行一格，給統計用
--   lua.exe Tools/read_card_slots.lua --selftest
local ok = require "ok"
local path = ok.path

---------------------------------------------------------------- msgpack
local mp = {}

local function u8(s, i) return string.byte(s, i) end
local function be(s, i, n)
  local v = 0
  for k = 0, n - 1 do v = v * 256 + string.byte(s, i + k) end
  return v
end

-- 回傳 value, 下一個位元組的位置。認不出來的格式一律 error，不要默默回 nil
-- （默默回 nil 會讓「卡裡沒有飾品」和「這支讀不懂這張卡」長得一模一樣）。
function mp.read(s, i)
  local c = u8(s, i)
  if not c then error("msgpack: ran off the end at " .. i) end
  if c <= 0x7f then return c, i + 1 end
  if c >= 0xe0 then return c - 0x100, i + 1 end
  if c >= 0x80 and c <= 0x8f then return mp.map(s, i + 1, c - 0x80) end
  if c >= 0x90 and c <= 0x9f then return mp.array(s, i + 1, c - 0x90) end
  if c >= 0xa0 and c <= 0xbf then
    local n = c - 0xa0
    return s:sub(i + 1, i + n), i + 1 + n
  end
  if c == 0xc0 then return nil, i + 1 end
  if c == 0xc2 then return false, i + 1 end
  if c == 0xc3 then return true, i + 1 end
  if c == 0xc4 or c == 0xc5 or c == 0xc6 then
    local w = ({ [0xc4] = 1, [0xc5] = 2, [0xc6] = 4 })[c]
    local n = be(s, i + 1, w)
    return { bin = s:sub(i + 1 + w, i + w + n) }, i + 1 + w + n
  end
  if c == 0xc7 or c == 0xc8 or c == 0xc9 then
    local w = ({ [0xc7] = 1, [0xc8] = 2, [0xc9] = 4 })[c]
    local n = be(s, i + 1, w)
    return { ext = u8(s, i + 1 + w), data = s:sub(i + 2 + w, i + 1 + w + n) }, i + 2 + w + n
  end
  -- msgpack 的數字一律**大端**（自我測試的 float64 那一臂抓到我原本寫成小端，2026-12-17）
  if c == 0xca then return (string.unpack(">f", s, i + 1)), i + 5 end
  if c == 0xcb then return (string.unpack(">d", s, i + 1)), i + 9 end
  if c == 0xcc then return u8(s, i + 1), i + 2 end
  if c == 0xcd then return be(s, i + 1, 2), i + 3 end
  if c == 0xce then return be(s, i + 1, 4), i + 5 end
  if c == 0xcf then return (string.unpack(">I8", s, i + 1)), i + 9 end
  if c == 0xd0 then return (string.unpack(">i1", s, i + 1)), i + 2 end
  if c == 0xd1 then return (string.unpack(">i2", s, i + 1)), i + 3 end
  if c == 0xd2 then return (string.unpack(">i4", s, i + 1)), i + 5 end
  if c == 0xd3 then return (string.unpack(">i8", s, i + 1)), i + 9 end
  if c >= 0xd4 and c <= 0xd8 then
    local n = 2 ^ (c - 0xd4)
    return { ext = u8(s, i + 1), data = s:sub(i + 2, i + 1 + n) }, i + 2 + n
  end
  if c == 0xd9 or c == 0xda or c == 0xdb then
    local w = ({ [0xd9] = 1, [0xda] = 2, [0xdb] = 4 })[c]
    local n = be(s, i + 1, w)
    return s:sub(i + 1 + w, i + w + n), i + 1 + w + n
  end
  if c == 0xdc then return mp.array(s, i + 3, be(s, i + 1, 2)) end
  if c == 0xdd then return mp.array(s, i + 5, be(s, i + 1, 4)) end
  if c == 0xde then return mp.map(s, i + 3, be(s, i + 1, 2)) end
  if c == 0xdf then return mp.map(s, i + 5, be(s, i + 1, 4)) end
  error(("msgpack: byte 0x%02X at %d is not a format this reads"):format(c, i))
end

function mp.array(s, i, n)
  local o = { n = n }
  for k = 1, n do o[k], i = mp.read(s, i) end
  return o, i
end

function mp.map(s, i, n)
  local o = {}
  for _ = 1, n do
    local k, v
    k, i = mp.read(s, i)
    v, i = mp.read(s, i)
    if type(k) == "string" then o[k] = v end
  end
  return o, i
end

---------------------------------------------------------------- 卡片版面
local function find_iend_end(b)
  local at = 1
  while true do
    local s = b:find("IEND", at, true)
    if not s then return nil end
    -- IEND 之後還有 4 個位元組的 CRC
    return s + 4 + 4 - 1 + 1 -- 1-based：IEND 的 'I' 在 s，資料從 s+8 開始
  end
end

-- .NET 的 BinaryWriter 字串：7 bit 一段的長度，再接 UTF-8
local function dotnet_string(b, i)
  local len, shift = 0, 0
  while true do
    local c = u8(b, i)
    i = i + 1
    len = len | ((c & 0x7f) << shift)
    if (c & 0x80) == 0 then break end
    shift = shift + 7
    if shift > 35 then error("bad .NET string length") end
  end
  return b:sub(i, i + len - 1), i + len
end

local function i32(b, i) return (string.unpack("<i4", b, i)), i + 4 end
local function i64(b, i) return (string.unpack("<i8", b, i)), i + 8 end

-- 回傳 { marker=, version=, blocks = { [name] = <已解好的 msgpack> } }
local function read_card(file)
  local b = path.read_bytes(file)
  if not b then return nil, "cannot read the file" end
  local iend = find_iend_end(b)
  if not iend then return nil, "no IEND: not a PNG" end
  local i = iend
  local _product; _product, i = i32(b, i)
  local marker; marker, i = dotnet_string(b, i)
  if not marker:find("KoiKatu", 1, true) then
    return nil, ("not a character card (marker %q)"):format(marker:sub(1, 40))
  end
  local version; version, i = dotnet_string(b, i)
  local face_len; face_len, i = i32(b, i)
  if face_len < 0 then return nil, "bad face length" end
  i = i + face_len
  local header_len; header_len, i = i32(b, i)
  local header = mp.read(b, i)
  i = i + header_len
  local _total; _total, i = i64(b, i)
  local base = i
  local blocks, order, raws = {}, {}, {}
  for k = 1, (header.lstInfo and header.lstInfo.n or 0) do
    local e = header.lstInfo[k]
    local name = e and e.name
    if name then
      order[#order + 1] = { name = name, pos = e.pos, size = e.size }
      local s = base + (e.pos or 0)
      -- **一定要是 map 或 array 才算讀到**（`card.rs:1522 read_msgpack` 就是這樣判的）。
      -- 原本只在 pcall 報錯時才退到 +4，而 `Custom` 塊開頭的 `0x11` 當成 fixint 17 解得好好的 ——
      -- 於是 `Custom` 變成一個數字，後面 `custom.hair` 就炸了。**解得出來不等於解對了**（2026-12-17）。
      raws[name] = b:sub(s, s + (e.size or 0) - 1)
      local val = nil
      for _, at in ipairs({ s, s + 4 }) do
        local okv, v = pcall(mp.read, b, at)
        if okv and type(v) == "table" and not v.bin and not v.ext then val = v; break end
      end
      if val then blocks[name] = val end
    end
  end
  return { marker = marker, version = version, blocks = blocks, raws = raws, order = order, bytes = #b }
end

---------------------------------------------------------------- 讀出要的東西
-- 原版的空格是 `type == 120`（ChaFileAccessory.PartsInfo.Init 的空值）。
local EMPTY = 120

-- **一塊裡常常是好幾段 `[i32 長度][msgpack]` 接起來的，不是一個 msgpack。**
-- `Custom` 是 face／body／hair 三段（`card.rs:2310 read_len_prefixed_maps`），
-- 每一套服裝的 bin 是 `[i32 clothesLen][clothes][i32 accLen][accessory][bool makeup][i32 mkLen][makeup]`
-- （`card.rs:1615 parse_coordinate_bytes`）。**兩個都是從那邊讀來的，不是猜的** —— 猜的那一版把
-- 整塊當一個 msgpack 讀，於是 `Custom` 解出臉的欄位、每一套解出一個裸數字 9，而「卡裡沒有飾品」
-- 和「我少解了一層」長得一模一樣（2026-12-17）。
local function len_prefixed(raw)
  local out, i = {}, 1
  while i + 4 <= #raw do
    local len = string.unpack("<i4", raw, i)
    i = i + 4
    if len < 0 or i + len - 1 > #raw then break end
    local okv, v = pcall(mp.read, raw, i)
    if okv and type(v) == "table" then out[#out + 1] = v else out[#out + 1] = false end
    i = i + len
  end
  return out
end

-- 一套服裝的 bin -> clothes, accessory
local function coordinate_of(bin)
  local i = 1
  local clothes_len = string.unpack("<i4", bin, i); i = i + 4
  local clothes = select(2, pcall(mp.read, bin, i)); i = i + math.max(clothes_len, 0)
  local acc_len = string.unpack("<i4", bin, i); i = i + 4
  local accessory = select(2, pcall(mp.read, bin, i)); i = i + math.max(acc_len, 0)
  return clothes, accessory
end

local function accessory_parts(coord)
  local acc = coord and coord.accessory
  local parts = acc and acc.parts
  local o = {}
  for k = 1, (parts and parts.n or 0) do
    local p = parts[k]
    if type(p) == "table" then
      o[#o + 1] = { slot = k - 1, type = p.type, id = p.id, parent = p.parentKey, extra = false }
    end
  end
  return o
end

-- `Custom` 塊的第三段才是頭髮（face／body／hair）。整塊當一個 msgpack 讀會讀到「臉」，
-- 那時 `custom.hair` 是 nil，四個槽會報成 0 —— 不是卡上沒頭髮，是我讀錯了段（2026-12-17）。
local function hair_slots(custom_raw)
  local segs = custom_raw and len_prefixed(custom_raw) or {}
  local hair = segs[3]
  local parts = hair and hair.parts
  local o = {}
  for k = 1, (parts and parts.n or 0) do
    local p = parts[k]
    if type(p) == "table" then o[#o + 1] = { slot = k - 1, id = p.id } end
  end
  return o
end

-- Sideloader 的 GUID 對照表。**形狀是量出來的，不是猜的**（2026-12-17 一層一層印出來）：
--   KKEx["com.bepis.sideloader.universalautoresolver"] = [ 版本號, { info = [ <bin>, ... ] } ]
-- 每個 `info` 元素是一個 msgpack bin，解開才是一筆 ResolveInfo：
--   Property="ChaFileHair.parts0.id" / "ChaFileFace.headId" / "ChaFileClothes.parts0.id" …
--   Slot=<卡裡存的 id>  LocalSlot=<本機解析後的 id>  ModID=<zipmod 的 GUID>  CategoryNo=<cat>
--   Author / Name / Website（作者資訊，不影響判斷）
-- 我第一版的走訪只找 `GUID` 這個鍵、而且把自己放的長度標記 `n` 當成資料走，**一筆都沒讀到**，
-- 於是每張卡都報「0 條 GUID」—— 又一個看起來很乾淨的零。
local function uar_table(ex)
  local out = {}
  if type(ex) ~= "table" then return out end
  for key, plugin in pairs(ex) do
    if type(key) == "string" and key:lower():find("universalautoresolver", 1, true) then
      local payload = type(plugin) == "table" and plugin[2]
      local info = type(payload) == "table" and payload.info
      for k = 1, (type(info) == "table" and info.n or 0) do
        local e = info[k]
        if type(e) == "table" and e.bin then
          local okv, d = pcall(mp.read, e.bin, 1)
          if okv then e = d end
        end
        if type(e) == "table" and (e.ModID or e.GUID) then
          out[#out + 1] = {
            property = e.Property or "",
            guid = e.ModID or e.GUID,
            slot = e.Slot,
            local_slot = e.LocalSlot,
            category = e.CategoryNo,
            name = e.Name,
          }
        end
      end
    end
  end
  return out
end

-- 這張卡的頭髮四槽各自要的是不是 mod 的頭髮。**屬性名是 `ChaFileHair.HairBack` 這種，不是
-- `ChaFileHair.parts0.id`**（2026-12-17 把整張對照表印出來才看到；猜的那個名字一條都對不上，
-- 於是每張卡都說「原版 id，沒有 mod 對照」）。
local HAIR_PROP = { HairBack = 0, HairFront = 1, HairSide = 2, HairOption = 3, HairExtension = 3 }
local function hair_mods(uar)
  local o = {}
  for _, e in ipairs(uar) do
    local which = e.property and e.property:match("^ChaFileHair%.(%a+)$")
    local slot = which and HAIR_PROP[which]
    if slot then o[slot] = e end
  end
  return o
end

-- MoreAccessories 的擴充格：`KKEx["moreAccessories"][2].additionalAccessories` 是一段 **XML 字串**
-- （`card.rs:3066-3076`）。格號是 `20 + 這一套裡的順序`，`type="120"` 是空格
-- （`card.rs:1273 append_more_accessories`，連「擴充格接在原版 20 格後面」那句也是那裡寫的）。
-- **沒把這些算進來之前，一張卡不能說「第 0 套一格飾品都沒有」，只能說「原版 20 格為空」**
-- （協調者 2026-12-17）。
local function more_accessories_xml(ex)
  if type(ex) ~= "table" then return nil end
  for key, plugin in pairs(ex) do
    if type(key) == "string" and key:lower():find("moreaccessories", 1, true) then
      local payload = type(plugin) == "table" and plugin[2]
      local xml = type(payload) == "table" and payload.additionalAccessories
      if type(xml) == "table" and xml.bin then xml = xml.bin end
      if type(xml) == "string" then return xml end
    end
  end
  return nil
end

-- `OKSLOTS_XML=1`：把那段 XML 的形狀印出來。**加這個是因為工具給的擴充格數是手數的兩倍**
-- （2026-12-17：一張卡手數 `accessorySet type="0"` 是 23 格，工具給 46 格），而光看結果看不出
-- 是 XML 本身有兩份、還是 `in_set` 黏住了。
local function xml_shape(xml)
  if type(xml) ~= "string" then return "（沒有 XML）" end
  return ("len=%d  <accessorySet=%d  </accessorySet>=%d  自閉合=%d  <accessory=%d"):format(#xml,
    select(2, xml:gsub("<accessorySet", "")),
    select(2, xml:gsub("</accessorySet>", "")),
    select(2, xml:gsub("<accessorySet[^>]-/>", "")),
    select(2, xml:gsub("<accessory%s", "")))
end

local function extra_parts(xml, outfit)
  local out = {}
  if type(xml) ~= "string" then return out end
  local in_set, order = false, 0
  for chunk in xml:gmatch("<([^>]*)>") do
    local name = chunk:match("^%s*([^%s/]+)") or ""
    if chunk:match("^%s*/") then
      if chunk:match("^%s*/accessorySet") then in_set = false end
    elseif name == "accessorySet" then
      local ty = tonumber(chunk:match('type%s*=%s*"(%-?%d+)"') or "")
      in_set = (ty == outfit)
      if in_set then order = 0 end
    elseif in_set and name == "accessory" then
      local ty = tonumber(chunk:match('type%s*=%s*"(%-?%d+)"') or "") or 120
      local id = tonumber(chunk:match('id%s*=%s*"(%-?%d+)"') or "") or 0
      out[#out + 1] = { slot = 20 + order, type = ty, id = id, extra = true }
      order = order + 1
    end
  end
  return out
end

-- 舊名，只為了「這張卡有沒有這個外掛」那一行
local function more_accessories(ex)
  if type(ex) ~= "table" then return nil end
  for key, plugin in pairs(ex) do
    if type(key) == "string" and key:lower():find("moreaccessories", 1, true) then
      return plugin
    end
  end
  return nil
end

local function count_nonempty(list)
  local n = 0
  for _, p in ipairs(list) do if (p.type or EMPTY) ~= EMPTY then n = n + 1 end end
  return n
end

---------------------------------------------------------------- 報告
local function report(file)
  local card, err = read_card(file)
  if not card then return nil, err end
  local custom = card.blocks.Custom
  local coords = card.blocks.Coordinate
  local ex = card.blocks.KKEx
  local uar = uar_table(ex)
  local macc = more_accessories(ex)
  local macc_xml = more_accessories_xml(ex)
  -- property -> guid，好讓每一格問得到自己的 GUID
  local by_prop = {}
  for _, e in ipairs(uar) do if e.property and e.property ~= "" then by_prop[e.property] = e end end

  local outfits = {}
  -- 每一套服裝是一個 msgpack bin，裡面是 `[i32 clothesLen][clothes][i32 accLen][accessory]…`
  local list = {}
  if type(coords) == "table" and coords.n then
    for k = 1, coords.n do
      local e = coords[k]
      if type(e) == "table" and e.bin then
        local okv, clothes, accessory = pcall(coordinate_of, e.bin)
        if okv then list[#list + 1] = { clothes = clothes, accessory = accessory }
        else list[#list + 1] = {} end
      end
    end
  end
  for idx, coord in ipairs(list) do
    local parts = accessory_parts(coord)
    -- 擴充格接在原版 20 格後面（card.rs:1273）。**但有些卡的 `accessory.parts` 陣列自己就超過 20 格**
    -- —— 新版 MoreAccessories 會把擴充格直接存進 Coordinate 塊，XML 裡又有同一份。無條件疊上去
    -- 就把同一批格算兩次：一張卡手數 `accessorySet type="0"` 是 23 格，工具給 46 格（2026-12-17）。
    -- 所以只補陣列裡還沒有的那些格號。
    local have = #parts
    for _, e in ipairs(extra_parts(macc_xml, idx - 1)) do
      if e.slot >= have then parts[#parts + 1] = e end
    end
    outfits[#outfits + 1] = { index = idx - 1, parts = parts, filled = count_nonempty(parts),
      vanilla_filled = count_nonempty(accessory_parts(coord)) }
  end
  return {
    file = file, marker = card.marker, bytes = card.bytes,
    blocks = card.order, outfits = outfits, hair = hair_slots(card.raws and card.raws.Custom),
    uar = uar, more_accessories_present = macc ~= nil, macc_xml = macc_xml, by_prop = by_prop, hair_mods = hair_mods(uar),
  }
end

---------------------------------------------------------------- 自我測試
local function selftest()
  local fails = 0
  local function check(name, got, want)
    local good = got == want
    if not good then fails = fails + 1 end
    print(("  %-44s %s (got %s, want %s)"):format(name, good and "ok" or "FAIL",
      tostring(got), tostring(want)))
  end
  print("OKSLOTS selftest")
  -- msgpack 的每一種格式
  check("positive fixint", (mp.read("\x07", 1)), 7)
  check("negative fixint", (mp.read("\xff", 1)), -1)
  check("uint8", (mp.read("\xcc\x80", 1)), 128)
  check("uint16", (mp.read("\xcd\x01\x00", 1)), 256)
  check("int32", (mp.read("\xd2\xff\xff\xff\xfb", 1)), -5)
  check("fixstr", (mp.read("\xa3abc", 1)), "abc")
  check("str8", (mp.read("\xd9\x03abc", 1)), "abc")
  check("nil is nil", (mp.read("\xc0", 1)), nil)
  check("true", (mp.read("\xc3", 1)), true)
  local arr = mp.read("\x93\x01\x02\x03", 1)
  check("fixarray length", arr.n, 3)
  check("fixarray[2]", arr[2], 2)
  local map = mp.read("\x82\xa2id\x05\xa4type\x78", 1)
  check("fixmap id", map.id, 5)
  check("fixmap type", map.type, 120)
  check("float64", (mp.read("\xcb\x3f\xf0\x00\x00\x00\x00\x00\x00", 1)), 1.0)
  -- **反面**：認不出來的格式要炸，不可以默默回 nil
  local threw = not (pcall(mp.read, "\xc1", 1))
  check("an unknown format must throw", threw, true)
  -- .NET 字串：短的與長的（長度超過 127 要兩個位元組）
  local s, nexti = dotnet_string("\x03abc", 1)
  check(".NET short string", s, "abc")
  check(".NET short string end", nexti, 5)
  local long = string.rep("x", 200)
  check(".NET long string", (dotnet_string("\xc8\x01" .. long, 1)), long)
  -- 空格的判斷
  check("type 120 is an empty slot",
    count_nonempty({ { type = 120 }, { type = 120 } }), 0)
  check("a filled slot counts",
    count_nonempty({ { type = 120 }, { type = 5 } }), 1)
  print(fails == 0 and "OKSLOTS selftest ok" or ("OKSLOTS selftest FAILED: " .. fails))
  return fails == 0
end

---------------------------------------------------------------- main
local args = { ... }
if args[1] == "--selftest" then os.exit(selftest() and 0 or 1) end

local tsv_out, cards = nil, {}
local i = 1
while args[i] do
  local a = args[i]
  if a == "--tsv" then tsv_out = args[i + 1]; i = i + 2
  elseif a:sub(1, 1) == "@" then
    for line in io.lines((path.norm(a:sub(2)):gsub("/", "\\"))) do
      line = line:gsub("%s+$", "")
      if line ~= "" then cards[#cards + 1] = line end
    end
    i = i + 1
  else cards[#cards + 1] = a; i = i + 1 end
end
if #cards == 0 then
  print("usage: read_card_slots.lua [--tsv <out>] <card>... | @<list>")
  os.exit(2)
end

local rows = { -- **欄名要和真的寫進去的東西對得上。** 原本第 10 欄叫 `more_acc`，而 `row` 寫進去的是 GUID ——
-- 於是讀表的人問 `guid` 永遠是 nil，「這些格背後有幾個 GUID」報 0，然後每一格都被當成原版
-- （2026-12-17，和走查收尾那兩個靜靜的零同一類）。
  "path\tmarker\toutfits\toutfit\tfilled\tslot\ttype\tid\tparent\tguid\thair_slots\thair_ids\terror" }
local bad = 0
for _, card in ipairs(cards) do
  local r, err = report(card)
  if not r then
    bad = bad + 1
    rows[#rows + 1] = ("%s\t\t\t\t\t\t\t\t\t\t\t\t%s"):format(card, err)
    if not tsv_out then print(("%s\n  cannot read: %s"):format(card, err)) end
  else
    local hair_ids = {}
    for _, h in ipairs(r.hair) do hair_ids[#hair_ids + 1] = tostring(h.id) end
    if not tsv_out then
      print(("%s\n  marker=%s  outfits=%d  MoreAccessories block=%s  sideloader GUID entries=%d")
        :format(card, r.marker, #r.outfits, tostring(r.more_accessories_present), #r.uar))
      if os.getenv("OKSLOTS_XML") then print("    XML: " .. xml_shape(r.macc_xml)) end
      local HAIRSLOT = { [0] = "後髮", [1] = "前髮", [2] = "側髮", [3] = "追加" }
      for _, h in ipairs(r.hair) do
        local m = r.hair_mods[h.slot]
        print(("    hair %d (%s): id=%s%s"):format(h.slot, HAIRSLOT[h.slot] or "?", tostring(h.id),
          m and ("  <- mod " .. tostring(m.guid) .. " cat=" .. tostring(m.category)) or "  (原版 id，卡裡沒有 mod 對照)"))
      end
      for _, o in ipairs(r.outfits) do
        local filled = {}
        for _, p in ipairs(o.parts) do
          if (p.type or EMPTY) ~= EMPTY then
            local g = r.by_prop[("outfit%d.accessory%d.ChaFileAccessory.PartsInfo.id"):format(o.index, p.slot)]
            filled[#filled + 1] = ("[%d] cat=%s id=%s%s"):format(p.slot, tostring(p.type), tostring(p.id),
              g and (" guid=" .. tostring(g.guid)) or "")
          end
        end
        print(("    outfit %d: %d of %d slots filled%s"):format(o.index, o.filled, #o.parts,
          #filled > 0 and ("  " .. table.concat(filled, ", ")) or ""))
      end
      if #r.uar > 0 and os.getenv("OKSLOTS_PROPS") then
        print("    -- sideloader 對照表的每一條 --")
        for _, e in ipairs(r.uar) do
          print(("      %-46s slot=%-10s local=%-10s cat=%-5s %s"):format(
            tostring(e.property), tostring(e.slot), tostring(e.local_slot),
            tostring(e.category), tostring(e.guid)))
        end
      end
    end
    for _, o in ipairs(r.outfits) do
      for _, p in ipairs(o.parts) do
        if (p.type or EMPTY) ~= EMPTY then
          local g = r.by_prop[("outfit%d.accessory%d.ChaFileAccessory.PartsInfo.id"):format(o.index, p.slot)]
          rows[#rows + 1] = ("%s\t%s\t%d\t%d\t%d\t%d\t%s\t%s\t%s\t%s\t%d\t%s\t")
            :format(card, r.marker, #r.outfits, o.index, o.filled, p.slot,
              tostring(p.type), tostring(p.id), tostring(p.parent),
              g and tostring(g.guid) or "", #r.hair, table.concat(hair_ids, ","))
        end
      end
      if o.filled == 0 then
        rows[#rows + 1] = ("%s\t%s\t%d\t%d\t0\t\t\t\t\t\t%d\t%s\t")
          :format(card, r.marker, #r.outfits, o.index, #r.hair, table.concat(hair_ids, ","))
      end
    end
  end
end
if tsv_out then
  path.write_text(tsv_out, table.concat(rows, "\n") .. "\n")
  print(("OKSLOTS %d cards, %d unreadable -> %s"):format(#cards, bad, tsv_out))
end
