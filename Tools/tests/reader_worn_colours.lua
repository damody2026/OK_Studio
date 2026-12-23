-- Is a colour put on her clothes, hair and accessories (the Material Editor page) hers, and still hers when the card is opened again?
--
--   Tools\lua\lua.exe Tools\tests\reader_worn_colours.lua [--card <png>] [--lane worn] [--each 2]
--
-- Starts its own readers (stopped at the end), without a window and without the mouse. Of clothes, accessories and hair, up to `--each`
-- colours each that her programs draw are changed, each to a value nothing else of hers has. Then `ok.MaterialEdit look` says what every
-- drawn material has: the new value has to stand on a material it did not stand on before. The card is then opened by a second reader,
-- which knows nothing of the first, and has to say the same.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C009.png"))
local lane, each = ok.args.value(arg, "--lane", "worn"), tonumber(ok.args.value(arg, "--each", "2"))
local MCP = path.abs(ok.args.value(arg, "--mcp", "Tools/ok-game-mcp/target/release/ok-game-mcp.exe")):gsub("/", "\\")
local KINDS = { { 1, "clothes" }, { 3, "hair" }, { 2, "accessory" } }
local pid, log
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, json.encode(payload) }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function read(from) local f = assert(io.open(log, "rb")); f:seek("set", from or 0); local s = f:read("a"); f:close(); return s end
local function wait(from, pattern, seconds)
  local till = os.time() + seconds
  repeat local s = read(from); if s:find(pattern) then fs.sleep(.2); return read(from) end; fs.sleep(.2) until os.time() > till
  return read(from), true
end
local function start(of)
  pid = nil
  local started = call("reader_launch", { lane = lane, no_build = true, card = of, card_directory = path.parent(of), width = 1600, height = 900,
    -- With her own shadows: without them every shade colour is drawn white, whatever the card says.
    extra = { "-RenderOffScreen", "-FORCELOGFLUSH", "-ini:Game:[OpenKoikatsu.CharacterDisplay]:EnableShadows=True" } })
  local at = started:match('"log"%s*:%s*"([^"]+)"'); pid = started:match('"pid"%s*:%s*(%d+)')
  if not at then error("the reader did not start:\n" .. started) end
  log = require("ok.reader").own(at:gsub("\\\\", "/"), call); io.write("log " .. log .. "\n")
  if select(2, wait(0, "OK load3d result", 180)) then error("she was not loaded") end
end
-- Asked again while the list of her materials is still being read ("being read" is no answer).
local function exec(command, answer, seconds)
  for _ = 1, 40 do
    local at = #read(); call("ui_exec", { command = "ok.MaterialEdit " .. command })
    local s
    for _ = 1, (seconds or 20) * 5 do s = read(at); if s:find(answer) or s:find("OK material edit: being read", 1, true) then break end; fs.sleep(.2) end
    if s:find(answer) then fs.sleep(.2); return read(at) end
    if not s:find("being read", 1, true) then error("no answer to ok.MaterialEdit " .. command) end
    fs.sleep(.5)
  end
  error("her materials were not read: " .. command)
end
local function linear(v) return v <= .04045 and v / 12.92 or ((v + .055) / 1.055) ^ 2.4 end
-- The parts one of whose materials has this colour, kept as it is or linear.
local function who(property, c)
  local s, found, n = exec("look|" .. property, "OK material look: %d+ of "), {}, 0
  for part, role, name, r, g, b in s:gmatch("OK material look: part=(%d+) role=(%S*) name=(.-) has=([%d.-]+),([%d.-]+),([%d.-]+) card=") do
    local has = { tonumber(r), tonumber(g), tonumber(b) }
    local function near(f) for i = 1, 3 do if math.abs(has[i] - f(c[i])) > .002 then return false end end return true end
    if near(function(v) return v end) or near(linear) then found[role .. " " .. name] = true; n = n + 1 end
  end
  return found, n
end
local function list(t) local o = {}; for k in pairs(t) do o[#o + 1] = k end; table.sort(o); return table.concat(o, ", ") end
local failed, asked = 0, {}
local function check(good, what, detail) if not good then failed = failed + 1 end; io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and "  (" .. detail .. ")" or "")); io.flush() end
local fine, why = pcall(function()
  start(card)
  local rows
  rows = exec("worn", "OK material edit: %d+ rows", 60)
  local n = 0
  for _, kind in ipairs(KINDS) do
    local done, seen, tried = 0, {}, 0
    -- What is drawn as a colour of its own first; the garment colours proper are painted into the picture.
    for _, first in ipairs { "^specularcolor", "^shadowcolor$", "^glosscolor", "^linecolor", "^color", "" } do for object, slot, material, property in rows:gmatch("OK material worn: (%d+)|(%d+)|([^|\r\n]*)|([^|\r\n]*)") do
      if tonumber(object) == kind[1] and done < each and tried < 8 and not seen[property:lower()] and property:lower():find(first) then
        n = n + 1; local c = { .31 + n * .023, .62 - n * .017, .45 }
        local _, had = who(property, c)
        if had == 0 then
          tried = tried + 1
          local at = #read()
          exec(("color|%s|%s|0|%.3f,%.3f,%.3f,1|%s|%s"):format(material, property, c[1], c[2], c[3], object, slot), "OK material edit: [sn][^\r\n]*")
          if read(at):find("no such row", 1, true) then error("ok.MaterialEdit does not know its own row: " .. material .. " " .. property) end
          wait(at, "OK load3d result", 60); fs.sleep(.5)
          local now, count = who(property, c)
          if count > 0 then
            done = done + 1; seen[property:lower()] = true
            asked[#asked + 1] = { kind = kind[2], what = ("%s %s %s"):format(kind[2], material, property), property = property, c = c, now = list(now) }
            check(true, asked[#asked].what .. " is on her", list(now))
          else seen[property:lower()] = true; io.write("--    " .. kind[2] .. " " .. material .. " " .. property .. ": not drawn, tells nothing\n") end
        end
      end
    end end
    check(done >= each, kind[2] .. ": colours seen on her", done)
  end
  local saved
  for of in read():gmatch("OK load3d card=([^\r\n]-%.png)") do saved = of end
  assert(saved and path.abs(saved):lower() ~= card:lower(), "no edited card in the log")
  call("reader_stop", { lane = lane }); io.write("opened again: " .. saved .. "\n")
  start(path.abs(saved))
  for _, a in ipairs(asked) do local now = list((who(a.property, a.c))); check(now == a.now, a.what .. " is hers when the card is opened again", now == a.now and "same materials" or "then " .. a.now .. "; now " .. now) end
end)
if not fine then check(false, tostring(why)) end
call("reader_stop", { lane = lane })
io.write(("%d colours, %d failed\n"):format(#asked, failed)); os.exit(failed == 0 and #asked > 0 and 0 or 1)
