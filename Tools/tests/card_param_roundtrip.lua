-- 存卡安全闸：比较两张人物卡**原始位元组里的每一个字段**，列出哪些路径变了。
--
-- 为什么要有这支：编辑角色资讯／配件／套装之后存卡，「值还在」只是一半；另一半是
-- **其他资料有没有被动到**（外挂区段、ABMX、材质、别套衣服）。拿我们自己开卡的结果去比，
-- 是自己证明自己（AGENTS.md「量测、守门与反面测试的规矩」）；所以这支只读卡片的位元组，
-- 不开卡、不碰基础库、不读 mods 树。
--
-- 卡片版面抄自 `Tools/read_card_slots.lua`（它抄自 `Tools/ok-extract/src/card.rs` 的
-- `parse_card_bytes_mode_cached`），msgpack 解码走 `ok.kit`（ok-luakit.exe），不自己写解码器。
--
-- 用法：
--   lua.exe Tools/tests/card_param_roundtrip.lua <之前.png> <之后.png>
--       印出所有不同的路径（一行一个）。
--   lua.exe Tools/tests/card_param_roundtrip.lua <之前.png> <之后.png> --expect <路径> [--expect …]
--       只有列出来的路径可以不同：多一个、少一个都算失败（结束码 1）。
--       路径是 `区块/键/键/…`，阵列用 1 起的索引，例如 `Parameter/nickname`。
--   lua.exe Tools/tests/card_param_roundtrip.lua --selftest
local ok = require "ok"
local path, kit = ok.path, ok.kit

---------------------------------------------------------------- 卡片版面
-- **不能只找第一个 IEND**：APNG 预览的卡有好几个 IEND，而且压缩资料里也可能刚好出现这四个位元组
-- （2026-12-18：C001.png 的第一个 IEND 之后读到的 marker 是一段乱码）。所以把每一个候选都试一遍，
-- 由后面的 marker 判断哪个才是人物资料的起点。
local function iend_candidates(b)
  local out, at = {}, 1
  while true do
    local s = b:find("IEND", at, true)
    if not s then return out end
    out[#out + 1] = s + 8 -- 1-based：'I' 在 s，4 字 IEND + 4 字 CRC 之后是资料
    at = s + 1
  end
end

-- .NET BinaryWriter 的字串：7 bit 一段的长度，再接 UTF-8
local function dotnet_string(b, i)
  local len, shift = 0, 0
  while true do
    local c = string.byte(b, i)
    if not c then error("truncated .NET string") end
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

-- 解一个区块：开头可能多 4 个位元组（card.rs `read_card_extended`），而且
-- **解得出来不等于解对了** —— 一定要是 map／array 才算（read_card_slots.lua 2026-12-17 的教训）。
local function decode_block(raw)
  for _, skip in ipairs({ 0, 4 }) do
    if #raw > skip then
      local okv, v = pcall(kit.msgpack_decode, raw:sub(skip + 1))
      if okv and type(v) == "table" then return v end
    end
  end
  return nil
end

local function read_card_at(b, start)
  local i = start
  local _product; _product, i = i32(b, i)
  local marker; marker, i = dotnet_string(b, i)
  if not marker:find("KoiKatu", 1, true) then
    return nil, ("不是人物卡（marker %q）"):format(marker:sub(1, 40))
  end
  local _version; _version, i = dotnet_string(b, i)
  local face_len; face_len, i = i32(b, i)
  if face_len < 0 then return nil, "脸部资料长度不合理" end
  i = i + face_len
  local header_len; header_len, i = i32(b, i)
  local header = decode_block(b:sub(i, i + header_len - 1))
  if not header or not header.lstInfo then return nil, "区块表解不出来" end
  i = i + header_len
  local _total; _total, i = i64(b, i)
  local base = i
  local blocks, order = {}, {}
  for k = 1, #header.lstInfo do
    local e = header.lstInfo[k]
    if e and e.name then
      order[#order + 1] = e.name
      local s = base + (e.pos or 0)
      local raw = b:sub(s, s + (e.size or 0) - 1)
      blocks[e.name] = decode_block(raw) or { ["$undecoded_bytes"] = #raw }
    end
  end
  return { blocks = blocks, order = order }
end

local function read_card(file)
  local b = path.read_bytes(file)
  if not b then return nil, "读不到档案：" .. tostring(file) end
  local candidates = iend_candidates(b)
  if #candidates == 0 then return nil, "没有 IEND：不是 PNG" end
  local last
  for _, start in ipairs(candidates) do
    local okv, card, err = pcall(read_card_at, b, start)
    if okv and card then return card end
    last = okv and err or tostring(card)
  end
  return nil, last or "读不出人物资料"
end

---------------------------------------------------------------- 逐项比较
-- 两个已解好的值之间所有不同的路径。数字按 1e-9 的相对误差比（msgpack 的 float 来回一趟
-- 不保证逐位元相同），其余照型别与内容比。
local function diff(a, b, prefix, out)
  out = out or {}
  prefix = prefix or ""
  local function add(what) out[#out + 1] = (prefix == "" and "/" or prefix) .. "  " .. what end
  if type(a) ~= type(b) then
    add(("型别 %s → %s"):format(type(a), type(b)))
    return out
  end
  if type(a) == "number" then
    local scale = math.max(math.abs(a), math.abs(b), 1)
    if math.abs(a - b) > 1e-9 * scale then add(("%s → %s"):format(tostring(a), tostring(b))) end
    return out
  end
  if type(a) ~= "table" then
    -- 长字串只印开头：MoreAccessories 的那一段 XML 有好几千字，整条印出来会把真正的差异淹掉。
    local function short(v)
      v = tostring(v)
      if #v > 90 then return v:sub(1, 90) .. ("…（共 %d 字）"):format(#v) end
      return v
    end
    if a ~= b then add(("%s → %s"):format(short(a), short(b))) end
    return out
  end
  -- 二進位值（kit 解成 {"$bytes": hex}）只報長度与「不一样」：把一个 40 KB 的 hex 印出来，
  -- 看的人得自己数位元组，等于没报（2026-12-18 第一次跑就淹掉整个输出）。
  if type(a["$bytes"]) == "string" or type(b["$bytes"]) == "string" then
    local x, y = a["$bytes"] or "", b["$bytes"] or ""
    if x ~= y then add(("%d → %d 位元組（內容不同）"):format(#x // 2, #y // 2)) end
    return out
  end
  local keys, seen = {}, {}
  for k in pairs(a) do keys[#keys + 1] = k; seen[k] = true end
  for k in pairs(b) do if not seen[k] then keys[#keys + 1] = k end end
  table.sort(keys, function(x, y) return tostring(x) < tostring(y) end)
  for _, k in ipairs(keys) do
    local av, bv = a[k], b[k]
    local child = prefix .. "/" .. tostring(k)
    if av == nil then out[#out + 1] = child .. "  （新增）"
    elseif bv == nil then out[#out + 1] = child .. "  （不见了）"
    else diff(av, bv, child, out) end
  end
  return out
end

-- 只拿路径（不含「值 → 值」那一段），给 --expect 比对用。
local function path_of(line) return (line:gsub("%s%s.*$", "")) end

---------------------------------------------------------------- selftest（含反面测试）
local function selftest()
  local T = ok.test.suite("card_param_roundtrip")
  T:case("同一棵树没有差异", function(t)
    local a = { x = { 1, 2, 3 }, s = "hi", n = 0.5 }
    local b = { x = { 1, 2, 3 }, s = "hi", n = 0.5 }
    t:eq(#diff(a, b), 0)
  end)
  T:case("改一个值只报那一条，而且路径对", function(t)
    local a = { Parameter = { nickname = "旧", personality = 7 } }
    local b = { Parameter = { nickname = "新", personality = 7 } }
    local d = diff(a, b)
    t:eq(#d, 1)
    t:eq(path_of(d[1]), "/Parameter/nickname")
  end)
  T:case("新增与消失都报得出来", function(t)
    t:eq(path_of(diff({ a = 1 }, { a = 1, b = 2 })[1]), "/b")
    t:eq(path_of(diff({ a = 1, b = 2 }, { a = 1 })[1]), "/b")
  end)
  T:case("浮点数来回一趟的误差不报，真的改了就报", function(t)
    t:eq(#diff({ v = 0.5 }, { v = 0.5 + 1e-12 }), 0)
    t:eq(#diff({ v = 0.5 }, { v = 0.51 }), 1)
  end)
  -- 反面测试：把一个「应该相同」的阵列动一格，闸要 FAIL。没做过反面测试的检查，
  -- 不知道它测不测得出来（AGENTS.md）。
  T:case("反面测试：阵列里动一格会被抓到", function(t)
    local a = { Coordinate = { { accessory = { parts = { { id = 3 }, { id = 4 } } } } } }
    local b = { Coordinate = { { accessory = { parts = { { id = 3 }, { id = 9 } } } } } }
    local d = diff(a, b)
    t:eq(#d, 1)
    t:eq(path_of(d[1]), "/Coordinate/1/accessory/parts/2/id")
  end)
  return T:run()
end

---------------------------------------------------------------- 主程序
local function main(argv)
  if argv[1] == "--selftest" then return selftest() and 0 or 1 end
  local files, expect = {}, {}
  local i = 1
  while i <= #argv do
    if argv[i] == "--expect" then expect[#expect + 1] = argv[i + 1]; i = i + 2
    else files[#files + 1] = argv[i]; i = i + 1 end
  end
  if #files ~= 2 then
    io.stderr:write("用法：card_param_roundtrip.lua <之前.png> <之后.png> [--expect <路径>…]｜--selftest\n")
    return 2
  end
  local before, err1 = read_card(files[1])
  if not before then io.stderr:write(("读不了 %s：%s\n"):format(files[1], err1)); return 2 end
  local after, err2 = read_card(files[2])
  if not after then io.stderr:write(("读不了 %s：%s\n"):format(files[2], err2)); return 2 end

  local lines = {}
  local names, seen = {}, {}
  for _, n in ipairs(before.order) do names[#names + 1] = n; seen[n] = true end
  for _, n in ipairs(after.order) do if not seen[n] then names[#names + 1] = n end end
  for _, name in ipairs(names) do
    local a, b = before.blocks[name], after.blocks[name]
    if a == nil then lines[#lines + 1] = "/" .. name .. "  （新增的区块）"
    elseif b == nil then lines[#lines + 1] = "/" .. name .. "  （区块不见了）"
    else for _, l in ipairs(diff(a, b, "/" .. name)) do lines[#lines + 1] = l end end
  end

  for _, l in ipairs(lines) do print(l) end
  print(("%d 处不同（区块：%s）"):format(#lines, table.concat(names, "、")))
  if #expect == 0 then return 0 end

  local got = {}
  for _, l in ipairs(lines) do got[path_of(l)] = true end
  local bad = 0
  for _, e in ipairs(expect) do
    if not got[e] then io.stderr:write("说好会变却没变：" .. e .. "\n"); bad = bad + 1 end
  end
  local allowed = {}
  for _, e in ipairs(expect) do allowed[e] = true end
  for p in pairs(got) do
    if not allowed[p] then io.stderr:write("没说会变却变了：" .. p .. "\n"); bad = bad + 1 end
  end
  if bad > 0 then io.stderr:write(("%d 条对不上\n"):format(bad)); return 1 end
  print("只有说好的那几条变了")
  return 0
end

os.exit(main({ ... }))
