-- Every control of the body pages, operated one after another in each UI set: which of them open the character again?
--
--   Tools\lua\lua.exe Tools\tests\reader_body_sweep.lua --card <png> [--sets classic,kk,kks] [--sub <page>] [--png <picture>]
--                                                       [--lane bodysweep] [--out <table.md>] [--reverse] [--keep]
--
-- Starts its own reader (stopped at the end, by its lane) and runs `ok.ReaderSweep 身子` (OKReaderSweep.cpp), which presses
-- the page's real controls: sliders, number boxes, switches, choices, the pickers' tiles, 無／隨機／重設, the copy buttons, the
-- overlay page (its imports with --png). Right when no control reloads her, and when the card opened again at the end draws
-- the same body, pixel for pixel and value for value.
-- --reverse: ok.LiveBody.Off 1 and ok.Looks 0, the way it was before; the run is right only when some control does reload her.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"

local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C033.png"))
local sets = ok.args.value(arg, "--sets", "classic,kk,kks")
local lane = ok.args.value(arg, "--lane", "bodysweep")
local sub, png, out = ok.args.value(arg, "--sub"), ok.args.value(arg, "--png"), ok.args.value(arg, "--out")
local reverse, keep = false, false
for _, a in ipairs(arg) do if a == "--reverse" then reverse = true elseif a == "--keep" then keep = true end end

local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, json.encode(payload) }, { capture = true })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command) return call("ui_exec", { command = command }) end

local started = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900 })
local log = started:match('"log"%s*:%s*"([^"]+)"')
if not log then io.write("the reader did not start:\n" .. started .. "\n"); os.exit(1) end
log = log:gsub("\\\\", "/")
if not path.is_file(log) then log = path.abs(log) end
log = require("ok.reader").own(log, call)
io.write("log " .. log .. "\n")
local function read() local f = assert(io.open(log, "rb"), log); local s = f:read("a"); f:close(); return s end
local function wait_for(from, pattern, seconds)
  for _ = 1, seconds * 5 do
    local s = read():sub(from + 1)
    if s:find(pattern) then return s, true end
    fs.sleep(0.2)
  end
  return read():sub(from + 1), false
end

local failed, rows, order = 0, {}, {}
local function check(good, what, detail)
  if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and ("  (" .. detail .. ")") or "")); io.flush()
end

local function run()
  local loaded = ""
  for _ = 1, 240 do
    loaded = call("reader_call", { action = "load", path = card })
    if loaded:find('"card"', 1, true) or not (loaded:find("busy", 1, true) or loaded:find("stale", 1, true)) then break end
    fs.sleep(0.5)
  end
  check(loaded:find('"card"', 1, true) ~= nil, "the card opens", loaded:sub(1, 160))
  exec("t.MaxFPS 60")
  if reverse then exec("ok.LiveBody.Off 1") exec("ok.Looks 0") end
  for set in sets:gmatch("[^,]+") do
    exec("ok.ReaderUI use " .. set); fs.sleep(2)
    check(exec("ok.ReaderUI state"):find("ui=" .. set, 1, true) ~= nil, set .. ": the interface is up")
    local at = #read()
    exec(("ok.ReaderSweep 身子 %s%s"):format(png and path.abs(png) or "-", sub and (" " .. sub) or ""))
    local text, done = wait_for(at, "OK sweep: done [^\n]*\n", 1100)
    check(done, set .. ": every page was gone through", text:match("OK sweep: (done [^\r\n]*)"))
    local reloads, n = 0, 0
    for page, kind, result, busy, ms, control in text:gmatch("OK sweep: ui=%S+ sub=(.-) kind=(%S*) result=(%S+) busy_ms=(%d+) ms=(%d+) control=([^\r\n]*)") do
      local key = page .. "\t" .. kind .. "\t" .. control:gsub("^身子›[^›]*›", "")
      if not rows[key] then rows[key] = {}; order[#order + 1] = key end
      rows[key][set] = { result = result, busy = tonumber(busy), ms = tonumber(ms) }
      n = n + 1
      if result == "reload" or result == "staged" then reloads = reloads + 1; io.write(("      %s %s %s ms: %s\n"):format(result, set, ms, control)) end
      if result == "refused" or result == "told" then io.write(("      refused %s: %s\n"):format(set, control)) end
    end
    check(n > 0 and reloads == 0, set .. ": no control of the body pages opens her again", ("%d of %d do"):format(reloads, n))
  end
  if not reverse then
    fs.sleep(4); exec("ok.LiveBody keep")
    local at = #read(); exec("ok.LiveBody reopen")
    local _, opened = wait_for(at, "OK live body reopen: done", 120)
    check(opened, "the working card opens again"); fs.sleep(2)
    at = #read(); exec("ok.LiveBody diff")
    local text = wait_for(at, "OK live body diff: [^\n]*\n", 20)
    check(text:find("max_error=0 pixels=0 of [1-9]") ~= nil and text:find(" values=0 of [1-9]%d* value_error=%S+ lacking=0") ~= nil,
      "the card opened again draws the same body", text:match("OK live body diff: ([^\r\n]*)"))
    for line in text:gmatch("OK live body value: [^\r\n]*") do io.write("      " .. line .. "\n") end
  end
end
local good, err = pcall(run)
if not keep then call("reader_stop", { lane = lane }) end
if not good then io.write("stopped: " .. tostring(err) .. "\n"); os.exit(1) end

if out then
  local names, text = {}, {}
  for set in sets:gmatch("[^,]+") do names[#names + 1] = set end
  text[1] = "| 頁 | 種類 | 控制 | " .. table.concat(names, " | ") .. " |"
  text[2] = "|" .. ("---|"):rep(3 + #names)
  for _, key in ipairs(order) do
    local page, kind, control = key:match("^(.-)\t(.-)\t(.*)$")
    local cells = {}
    for i, set in ipairs(names) do
      local r = rows[key][set]
      cells[i] = not r and "—" or r.result == "reload" and ("重載 %.1f s"):format(r.ms / 1000) or r.result == "staged" and "要按套用" or r.result == "live" and "即時" or (r.result == "refused" or r.result == "told") and "不收" or "略過"
    end
    text[#text + 1] = ("| %s | %s | %s | %s |"):format(page, kind, (control:gsub("|", "/")), table.concat(cells, " | "))
  end
  local f = assert(io.open(out, "wb")); f:write(table.concat(text, "\n"), "\n"); f:close()
  io.write("table " .. out .. "\n")
end
if reverse then io.write("reverse: " .. failed .. " checks failed\n"); os.exit(failed > 0 and 0 or 1) end
io.write(failed == 0 and "ok\n" or (failed .. " failed\n")); os.exit(failed == 0 and 0 or 1)
