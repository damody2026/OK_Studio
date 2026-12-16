-- 在**人物卡自己的位元組**裡找 mod 的 GUID，分大小寫。不開卡，純讀檔。
--
-- 為什麼要這支（協調者 2026-12-17）：有兩個 mod 的 GUID 只差大小寫（`Elysia_hair`／`Elysia_Hair`），
-- 原作分大小寫而我們拿錯了。**這種卡在 `absent_mods` 裡看不到** —— GUID 在我們眼裡是「找到了」，
-- 所以不會列成缺件；同編號剛好存在時更糟，會畫成別的東西而一聲不吭。要找出受影響的卡，只能
-- 直接在卡的位元組裡找那些 GUID 的拼法，一張一張看它寫的是哪一種。
--
--   Tools\lua\lua.exe Tools\scan_card_guids.lua --guids <檔案或 a,b,c> [--cards <資料夾>]... [--out <tsv>]
--   Tools\lua\lua.exe Tools\scan_card_guids.lua --selftest
--
-- `--guids` 的檔案一行一個 GUID（`#` 開頭是註解）。輸出一行一張**命中的**卡：
--   path  kind  spellings      （`spellings` 是逗號分隔，就是這張卡裡出現的那幾種拼法）
-- 沒命中的不寫，所以輸出的列數就是「受影響的卡數」。
--
-- 大小寫是這支的全部重點，所以比對一律用 `string.find(..., true)`（純文字、分大小寫），
-- **不要**改成 `:lower()` 之後再比 —— 那會把這支要找的差別抹掉。
local ok = require "ok"
local path = ok.path

local MARKERS = {
  ["\227\128\144KoiKatuChara\227\128\145"] = "kk",
  ["\227\128\144KoiKatuCharaSun\227\128\145"] = "kks",
  ["\227\128\144KoiKatuCharaSP\227\128\145"] = "kks",
  ["\227\128\144KoiKatuClothes\227\128\145"] = "clothes",
}
local function kind_of(bytes)
  for marker, kind in pairs(MARKERS) do if bytes:find(marker, 1, true) then return kind end end
  return "unknown"
end

local function collect(dirs)
  local out, seen = {}, {}
  for _, dir in ipairs(dirs) do
    if path.is_dir(dir) then
      for _, p in ipairs(path.rglob(dir, "*.png")) do
        local norm = path.norm(p)
        -- 遊戲資料夾裡的暫存檔（`.okremake-…`）不是使用者的卡。
        if not path.name(p):match("^%.") and not seen[norm] then seen[norm] = true; out[#out + 1] = norm end
      end
    end
  end
  table.sort(out)
  return out
end

local function read_guids(spec)
  local list = {}
  if path.is_file(spec) then
    for line in io.lines((path.norm(spec):gsub("/", "\\"))) do
      local g = line:gsub("\r$", ""):gsub("^%s+", ""):gsub("%s+$", "")
      if g ~= "" and not g:match("^#") then list[#list + 1] = g end
    end
  else
    for g in (spec .. ","):gmatch("([^,]+),") do
      g = g:gsub("^%s+", ""):gsub("%s+$", "")
      if g ~= "" then list[#list + 1] = g end
    end
  end
  return list
end

local function scan(cards, guids, out_path)
  local out = { "path\tkind\tspellings" }
  local hits, scanned, bytes_read = 0, 0, 0
  for _, card in ipairs(cards) do
    local bytes = path.read_bytes(card)
    if bytes then
      scanned = scanned + 1
      bytes_read = bytes_read + #bytes
      local found = {}
      for _, g in ipairs(guids) do
        if bytes:find(g, 1, true) then found[#found + 1] = g end -- 分大小寫，這就是重點
      end
      if #found > 0 then
        hits = hits + 1
        out[#out + 1] = table.concat({ card, kind_of(bytes), table.concat(found, ",") }, "\t")
      end
    end
    if scanned % 500 == 0 then
      io.write(("SCANGUID %d/%d cards, %d hits, %.1f GiB read\n")
        :format(scanned, #cards, hits, bytes_read / 1073741824)); io.flush()
    end
  end
  path.write_text(out_path, table.concat(out, "\n") .. "\n")
  io.write(("SCANGUID done: %d cards scanned, %d carry one of the %d GUIDs (%.1f GiB read) -> %s\n")
    :format(scanned, hits, #guids, bytes_read / 1073741824, out_path))
  return hits, scanned
end

-- 反面測試：一張**已知**帶著某個 GUID 的卡要找得到，而一個編出來的 GUID 要找不到，
-- 大小寫改一個字母也要找不到。沒有這三條，這支「沒命中」的時候分不出是真的沒有還是壞了。
local function selftest()
  local known_card = "D:/KoikatuSunshinezz/UserData/chara/female/作者/Makinovs/Koikatu_F_Elysia.png"
  if not path.is_file(known_card) then
    io.write("SCANGUID selftest: the known card is not on this machine, so this proves nothing\n")
    os.exit(1)
  end
  local bytes = path.read_bytes(known_card)
  local cases = {
    { "Elysia_hair", true, "the GUID the card really names" },
    { "Elysia_HAIR", false, "the same letters, different case -> must NOT match" },
    { "Elysia_hair_no_such_mod_xyz", false, "a made-up GUID -> must NOT match" },
  }
  local bad = 0
  io.write("SCANGUID selftest\n")
  for _, c in ipairs(cases) do
    local got = bytes:find(c[1], 1, true) ~= nil
    io.write(("  %-50s found=%s\n"):format(c[3], tostring(got)))
    if got ~= c[2] then bad = bad + 1; io.write(("    FAILED: expected %s\n"):format(tostring(c[2]))) end
  end
  if bad > 0 then io.write("SCANGUID selftest FAILED\n"); os.exit(1) end
  io.write("SCANGUID selftest ok: it finds the spelling that is there and only that one\n")
end

local function main(argv)
  local dirs, guids_spec, out_path = {}, nil, ok.root .. "/Saved/card_guid_scan.tsv"
  local i = 1
  while i <= #argv do
    local a = argv[i]
    if a == "--cards" then i = i + 1; dirs[#dirs + 1] = argv[i]
    elseif a == "--guids" then i = i + 1; guids_spec = argv[i]
    elseif a == "--out" then i = i + 1; out_path = argv[i]
    elseif a == "--selftest" then return selftest()
    else error("unknown argument: " .. tostring(a)) end
    i = i + 1
  end
  if #dirs == 0 then
    dirs = { "D:/KoikatuSunshinezz/UserData/chara/female", ok.root .. "/ref/png" }
  end
  assert(guids_spec, "--guids <file or a,b,c> is required")
  local guids = read_guids(guids_spec)
  assert(#guids > 0, "the GUID list is empty")
  local cards = collect(dirs)
  io.write(("SCANGUID %d cards, %d GUIDs (case-sensitive)\n"):format(#cards, #guids)); io.flush()
  scan(cards, guids, out_path)
end

main({ ... })
