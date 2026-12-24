-- Is a colour put on the Material Editor page still hers at the next open?
--
--   Tools\lua\lua.exe Tools\tests\reader_material_colours.lua [--card <png>] [--lane colours]
--
-- Starts its own reader (stopped at the end), without a window and without the mouse: `ok.MaterialEdit` sends what the page sends.
-- Each colour of her body's and her face's material is changed; her looks are then opened from the card it was written to, and
-- "moved:" says what that open had to put right. Nothing, when the card kept the colour. (Until 2026-12-24 it was written under a
-- name no open reads, and every colour went back: "moved: _LiquidTiling=0.9,0.3,0.4,1->0,0,3.5,3.5".)
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C050.png"))
local lane = ok.args.value(arg, "--lane", "colours")
local MCP = path.abs(ok.args.value(arg, "--mcp", "Tools/ok-game-mcp/target/release/ok-game-mcp.exe")):gsub("/", "\\")
local COLOURS = { "Color", "ShadowColor", "SpecularColor", "LineColor", "LiquidTiling", "overcolor1", "overcolor2", "overcolor3", "Color2", "Color3",
  "RimColor", "EmissionColor", "CustomAmbient", "OutlineColor", "NailColor", "nipcolor", "SpecularColorNail" }
local pid
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, json.encode(payload) }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local started = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900,
  extra = { "-RenderOffScreen", "-FORCELOGFLUSH" } })
local log = started:match('"log"%s*:%s*"([^"]+)"'); pid = started:match('"pid"%s*:%s*(%d+)')
if not log then io.write("the reader did not start:\n" .. started .. "\n"); os.exit(1) end
log = require("ok.reader").own(log:gsub("\\\\", "/"), call); io.write("log " .. log .. "\n")
local function read(from) local f = assert(io.open(log, "rb")); f:seek("set", from or 0); local s = f:read("a"); f:close(); return s end
local function wait(from, patterns, seconds)
  local till = os.time() + seconds
  repeat local s = read(from); for _, p in ipairs(patterns) do if s:find(p) then fs.sleep(.2); return read(from) end end; fs.sleep(.2) until os.time() > till
  return read(from)
end
local failed, asked, unseen = 0, 0, 0
local function check(good, what, detail) if not good then failed = failed + 1 end; io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and "  (" .. detail .. ")" or "")); io.flush() end
local fine, why = pcall(function()
  if not wait(0, { "OK load3d result" }, 180):find("OK load3d result") then error("she was not loaded") end
  for _ = 1, 60 do local at = #read(); call("ui_exec", { command = "ok.MaterialEdit list" }); if wait(at, { "OK material edit: [^\r\n]+" }, 5):find("%d+ rows") then break end; fs.sleep(1) end
  for i, name in ipairs(COLOURS) do for _, material in ipairs { "cf_m_body", "cf_m_face_00" } do
    local at, s
    for _ = 1, 20 do  -- the list of her rows is read again when the working card is made: "being read" is no answer
      at = #read()
      call("ui_exec", { command = ("ok.MaterialEdit color|%s|%s|0|%.2f,0.3,0.4,0.9"):format(material, name, .5 + i / 50) })
      s = wait(at, { "OK looks shown: ", "OK load3d card=", "OK material edit: no such row", "OK material edit: being read" }, 40)
      if not s:find("OK material edit: being read", 1, true) then break end
      fs.sleep(1)
    end
    if not s:find("no such row", 1, true) then
      local moved = s:match("OK looks taken: [^\r\n]*moved:([^\r\n]*)")
      -- Not on her at once and nothing moved later: her program does not draw it. Nothing is known of what the card kept.
      if moved and not moved:find("%S") and not s:find("OK live body shown", 1, true) then unseen = unseen + 1; io.write("--    " .. material .. " " .. name .. ": not drawn, tells nothing\n"); goto next end
      asked = asked + 1
      check(moved and not moved:find("%S") and not s:find("OK load3d card=", 1, true), material .. " " .. name .. " is hers at the next open",
        not moved and "no answer" or moved:find("%S") and "put right:" .. moved:sub(1, 160) or "at once too")
    end
    ::next::
  end end
end)
if not fine then check(false, tostring(why)) end
check(asked >= 6, "colours asked about", asked)
call("reader_stop", { lane = lane })
io.write(("%d colours, %d failed; %d not drawn\n"):format(asked, failed, unseen)); os.exit(failed == 0 and 0 or 1)
