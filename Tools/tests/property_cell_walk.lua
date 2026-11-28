-- 詳細屬性逐格套用：一格一格 set + apply，每一格套用前後把全部參數 dump 下來對照，確認
--   (1) 那一格真的變了  (2) 狀態行講的跟實際一致  (3) 別的格子沒有被連帶改掉。
--
--   Tools\lua\lua.exe Tools\tests\property_cell_walk.lua <cells.txt>
--
-- cells.txt 每行一格：`<key><TAB><JSON 值>`，key 用 reader_call 的 `parameters` 查
-- （`requires_apply: true` 的才需要 apply）。讀卡器要已經開著、而且已經「載入3D」進了人物編輯模式。
--
-- 比對用容差，不是逐位元：值存回來是 float32，`0.72` 讀回來會是 `0.7200000286102295`，
-- 逐位元比會把這種誤差當成「別的格子動了」。連動是存在的而且有些是故意的（頭髮主顏色會帶著
-- 四個髮片的五個顏色欄一起走），所以連動不判成失敗，印成 `ALSO` 連名字一起列出來，由人看。
-- 走過一輪的紀錄見 Docs/CHARACTER_EDITOR_MCP_COVERAGE.md。
local ok = require "ok"
local SCRATCH = ok.path.join(ok.root, "Saved", "Tests", "PropertyCellWalk")
local MCP = ok.path.join(ok.root, "Tools", "ok-game-mcp", "target", "release", "ok-game-mcp.exe")
os.execute(('cmd /c mkdir "%s" 2>nul'):format((SCRATCH:gsub("/", "\\"))))

local function run(tool, payload, out)
  local cmd = ('"%s" call %s "%s" > "%s" 2>&1'):format(MCP, tool, payload:gsub('"', '\\"'), out)
  os.execute('cmd /c "' .. cmd .. '"')
  local f = io.open(out, "rb"); local s = f and f:read("a") or ""; if f then f:close() end
  return s
end

-- the reply can have trailing chatter after the JSON object; cut at the last closing brace of the first object
local json = ok.json
local function parse(s)
  s = s:gsub("^%s+", "")
  local depth, instr, esc = 0, false, false
  for i = 1, #s do
    local c = s:sub(i, i)
    if instr then
      if esc then esc = false elseif c == "\\" then esc = true elseif c == '"' then instr = false end
    elseif c == '"' then instr = true
    elseif c == "{" then depth = depth + 1
    elseif c == "}" then depth = depth - 1; if depth == 0 then return json.decode(s:sub(1, i)) end
    end
  end
  return nil
end

local function dump_all(tag)
  local by = {}
  for off = 0, 6400, 400 do
    local s = run("reader_call", ('{"action":"parameters","limit":400,"offset":%d}'):format(off),
      SCRATCH .. "\\dump_" .. tag .. "_" .. off .. ".json")
    local d = parse(s)
    if not d then error("could not read the parameter page at offset " .. off .. ": " .. s:sub(1, 200)) end
    for _, p in ipairs(d.parameters or {}) do by[p.key] = p end
  end
  return by
end

local function same(a, b)
  if type(a) == "number" and type(b) == "number" then return math.abs(a - b) < 1e-6 end
  return a == b
end

local keys_file = arg[1] or error("give a keys file")
local todo = {}
for line in io.lines(keys_file) do
  local k, v = line:match("^(%S+)\t(.*)$")
  if k then todo[#todo + 1] = { key = k, value = v } end
end

io.write(("%d cell(s)\n\n"):format(#todo))
local before = dump_all("0")
local bad = 0
for i, item in ipairs(todo) do
  local was = before[item.key]
  if not was then
    io.write(("%-44s SKIP  not a parameter here\n"):format(item.key)); goto continue
  end
  do
    local raw_set = run("reader_call",
      ('{"action":"set","edits":[{"key":"%s","value":%s}]}'):format(item.key, item.value),
      SCRATCH .. "/set.json")
    local set = parse(raw_set)
    if not set or (set.pending_properties or 0) < 1 then
      -- Print what actually came back. An answer that is not JSON is still an answer: the card reader says
      -- "Request expired; re-query state before retrying" and the tool says "the card reader did not answer in
      -- N s". Printing either of those as "no answer" sent me looking for a missing reply that was never
      -- missing (2026-11-29, the physics-backend cells).
      io.write(("%-44s FAIL  set did not stage it: %s\n"):format(item.key,
        set and tostring(set.property_status):sub(1, 70) or (raw_set:gsub("%s+", " "):sub(1, 150))))
      bad = bad + 1; goto continue
    end
    local raw_apply = run("reader_call", '{"action":"apply"}', SCRATCH .. "/apply.json")
    local applied = parse(raw_apply)
    if not applied then
      io.write(("%-44s FAIL  apply: %s\n"):format(item.key, raw_apply:gsub("%s+", " "):sub(1, 150)))
      bad = bad + 1; goto continue
    end
    local status = tostring(applied.property_status or "")
    if (applied.pending_properties or 0) ~= 0 then
      io.write(("%-44s FAIL  still staged after apply: %s\n"):format(item.key, status:sub(1, 70)))
      bad = bad + 1; goto continue
    end
    local after = dump_all("1")
    local now = after[item.key]
    local changed, moved = {}, nil
    for k, p in pairs(after) do
      local b = before[k]
      if b and not same(b.value, p.value) then
        changed[#changed + 1] = k
        if k == item.key then moved = true end
      end
    end
    table.sort(changed)
    local others = {}
    for _, k in ipairs(changed) do if k ~= item.key then others[#others + 1] = k end end
    local verdict, note
    if not moved then
      verdict, note = "FAIL", ("it did not move (still %s)"):format(tostring(now and now.value))
    elseif #others > 0 then
      verdict = "ALSO"
      note = ("%d other cell(s) moved: %s"):format(#others, table.concat(others, ", "):sub(1, 150))
    else
      verdict = "ok"
      note = ("%s -> %s"):format(tostring(was.value), tostring(now.value))
    end
    if verdict == "FAIL" then bad = bad + 1 end
    io.write(("%-44s %-5s %s | %s\n"):format(item.key, verdict, note, status:sub(1, 46)))
    before = after
  end
  ::continue::
end
io.write(("\n%d cell(s), %d failed\n"):format(#todo, bad))
