-- The reader's screen filter (畫面濾鏡): 自訂 PNG… picked and its file dialog cancelled changes nothing.
--   Tools\lua\lua.exe Tools\tests\reader_filter_cancel_smoke.lua [--card <png>] [--lane filtercancel]
-- From the game's own grade, from 無 and from one of the game's filters, before and after a change of language: the row, the
-- filter on her picture and the settings file are those from before. A picture of the wrong size still goes to 原作預設.
-- The dialog is never shown: ok.LightingFilterPick answers in its place. On 2026-12-23 a cancel went to 無: her blacks turned
-- grey with the next frame, and the next change of any light wrote that into the settings.
-- Reverse: SetSelectedIndex(0) back where the dialog is cancelled in OKGalleryLightingControls.cpp must fail.
local ok = require "ok"
local proc, path, json, args = require "ok.proc", require "ok.path", ok.json, ok.args
local fs = require "okfs"
local card, lane = path.abs(args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C050.png")), args.value(arg, "--lane", "filtercancel")
local MCP, pid = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\"), nil
local INI = path.abs("Saved/Config/WindowsEditor/GameUserSettings.ini")
local KEY = "OKGalleryWidget/LightingFilterCombo"
local function bytes(file) local f = io.open(file, "rb"); if not f then return nil end local t = f:read("a"); f:close(); return t end
local settings = bytes(INI)
local function call(tool, params)
  local r = proc.run({ MCP, "call", tool, next(params) and json.encode(params) or "{}" }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command) return call("ui_exec", { command = command }) end
local failed, checks = 0, 0
local function check(good, what, more)
  checks = checks + 1
  if not good then failed = failed + 1 end
  print((good and "ok    " or "FAIL  ") .. what .. (more and "  (" .. more .. ")" or ""))
  return good
end
local started = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900, extra = { "-FORCELOGFLUSH" } })
local log = started:match('"log"%s*:%s*"([^"]+)"')
pid = started:match('"pid"%s*:%s*(%d+)')
if not log then print(started) os.exit(1) end
log = path.abs((log:gsub("\\\\", "/")))
print("log " .. log)
local function combo()
  local text = call("ui_widgets", {})
  local good, all = pcall(json.decode, text:sub(1, (text:find("}[^}]*$"))))
  for _, c in ipairs(good and type(all) == "table" and all.controls or {}) do if c.key == KEY then return c end end
  local names = {}; for name in text:gmatch('"label"%s*:%s*"([^"]*)"') do names[#names + 1] = name end
  error("no filter row; the buttons are: " .. table.concat(names, ", "):sub(1, 1500))
end
local function row()
  local c = combo()
  for i, choice in ipairs(c.choices) do if choice == c.value then return i end end
  return 0
end
-- The filter last written to the post processes, and the settings' own lines.
local function applied() local last for v in (bytes(log) or ""):gmatch("OK display filter set lut=([^\r\n]-) wrote=") do last = v end return last or "?" end
local function kept() local t = bytes(INI) or ""; return (t:match("[\r\n]Filter=([^\r\n]*)") or "?") .. " " .. (t:match("[\r\n]FilterIntensity=([^\r\n]*)") or "?") end
-- The log reaches the file seconds late at times: what is on her is read once the line of a change made now is there.
local yaw = 0
local function applied_line(from)
  for _ = 1, 150 do if (bytes(log) or ""):find("OK reader lighting style", from + 1, true) then return true end fs.sleep(.1) end
  error("no light was put on her for 15 s")
end
local function pick(i) call("ui_set", { key = KEY, value = combo().choices[i] }); fs.sleep(1) end
local function choose(i) local from = #bytes(log); pick(i); applied_line(from) end
local function move_a_light()
  yaw = yaw + 3
  local from = #bytes(log)
  call("ui_set", { key = "OKGalleryWidget/LightingYaw", value = yaw }); applied_line(from); fs.sleep(.3)
end
local done, problem = pcall(function()
  for _ = 1, 2400 do if (bytes(log) or ""):find("OK load3d result ok=1", 1, true) then break end fs.sleep(.1) end
  if not check((bytes(log) or ""):find("OK load3d result ok=1", 1, true), "she is on screen") then return end
  exec("ok.ReaderUI use classic"); fs.sleep(3)
  exec("ok.ReaderLang use zh-TW"); fs.sleep(1)
  for _, page in ipairs { "設定／介面", "光影" } do local said = call("ui_press", { label = page }); if not said:find("\"ok\"", 1, true) then print("      " .. page .. ": " .. said:sub(1, 200)) end fs.sleep(1) end
  local rows = combo().choices
  check(#rows > 3, "the filters are listed", #rows .. " rows")
  local bad = path.abs("Saved/Reports/filter-cancel-wrong-size.png")
  local function round(from, name)
    choose(from); move_a_light()
    local before = { row = row(), applied = applied(), kept = kept() }
    check(before.row == from, name .. ": chosen", before.applied .. " | " .. before.kept)
    exec("ok.LightingFilterPick cancel")
    pick(3)
    check(row() == before.row, name .. ": cancelled, the row is the one before", ("%d, was %d"):format(row(), before.row))
    check(kept() == before.kept, name .. ": and the settings", kept())
    -- What wrote the loss into the settings: any other light moved afterwards.
    move_a_light()
    check(applied() == before.applied, name .. ": the filter on her is the one before", applied())
    check(kept() == before.kept, name .. ": and the settings after a light is moved", kept())
    return before
  end
  local seen = {}
  for _, lang in ipairs { "zh-TW", "en" } do
    exec("ok.ReaderLang use " .. lang); fs.sleep(1)
    for from, name in pairs { [2] = "the game's own", [1] = "none", [5] = "a filter of the game" } do
      seen[from] = round(from, lang .. ", " .. name).applied
    end
  end
  check(seen[1] ~= seen[2] and seen[2] ~= seen[5] and seen[1] ~= seen[5], "the three are three filters")
  -- The language changed between the row chosen and the dialog cancelled.
  choose(5); move_a_light(); local was, on = kept(), applied()
  exec("ok.ReaderLang use zh-TW"); fs.sleep(1); pick(3); move_a_light()
  check(row() == 5 and applied() == on and kept() == was, "the language changed in between: still the row before", row() .. " " .. applied() .. " | " .. kept())
  -- A picture of the wrong size: 原作預設, as before.
  local f = assert(io.open(bad, "wb"))
  f:write(assert(bytes(card))); f:close()
  exec("ok.LightingFilterPick " .. bad); pick(3)
  check(row() == 2 and kept():match("^default "), "a picture of the wrong size: the game's own", row() .. " | " .. kept())
  exec("ok.LightingFilterPick cancel"); pick(3)
  check(row() == 2 and kept():match("^default "), "and a cancel after it stays there", row() .. " | " .. kept())
  os.remove(bad)
end)
if not done then check(false, "the walk", tostring(problem)) end
call("reader_stop", { pid = tonumber(pid) })
fs.sleep(3)
if settings then local f = io.open(INI, "wb"); if f then f:write(settings); f:close() end end
print(("%d checks, %d failed"):format(checks, failed))
os.exit(failed == 0 and 0 or 1)
