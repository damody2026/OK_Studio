-- A frame of the card reader in VR takes no longer than 8.33 ms (120 Hz) at a headset's size: 2000x2200 to an eye, no
-- headset (-OKVR=fake), frames uncapped, the middle one of the last 300.
--
--   Tools\lua\lua.exe Tools\tests\vr_frame_guard.lua [--lane livepick] [--card <png>] [--target 8.33]
--
-- It counts only with the whole machine claimed (unreal_slot.lua claim ... --need-gb 60 --lane <lane>): another Unreal or a
-- build running gives "not counted" (exit 2), not a pass. Reverse, inside the run: capped at 100 frames a second the same
-- check must fail.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local lane = ok.args.value(arg, "--lane", "livepick")
local target = tonumber(ok.args.value(arg, "--target", "8.33"))
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C012.png"))
local pid
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, payload and next(payload) and json.encode(payload) or "{}" }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command)
  local text = call("ui_exec", { command = command }); local from = text:find("{", 1, true)
  local good, v = pcall(json.decode, from and text:sub(from) or ""); return good and v and v.output or text
end
local function vr() local t = exec("ok.VR state"); local good, v = pcall(json.decode, t:sub(t:find("{", 1, true) or 1)); return good and v or {} end
local function others()
  local r = proc.run({ "tasklist", "/fo", "csv", "/nh" }, { capture = true }); local n = {}
  for name, id in (r.stdout or ""):gmatch('"([^"]+)","(%d+)"') do
    if id ~= pid and (name:find("^UnrealEditor") or name:find("^OpenKoikatsu") or name:find("^ShaderCompileWorker") or name == "cl.exe" or name == "link.exe" or name == "rustc.exe") then n[#n + 1] = name end
  end
  return n
end
local function finish(code, words) io.write(words .. "\n"); if pid then exec("ok.VR.Canvas 1"); call("reader_stop", { lane = lane }) end; os.exit(code) end

local busy = others(); if #busy > 0 then finish(2, "not counted: also running " .. table.concat(busy, " ")) end
local text = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 4000, height = 2200, extra = { "-OKVR=fake" } })
pid = text:match('"pid"%s*:%s*(%d+)'); if not pid then finish(1, "the reader did not start:\n" .. text) end
for _ = 1, 240 do if exec("ok.ReaderScreen where 衣服"):find("at %-?%d+ %-?%d+ of") then break end; fs.sleep(1) end
for _ = 1, 100 do if (vr().shaders_left or 1) == 0 then break end; fs.sleep(5) end
exec("ok.VR.Canvas 1"); exec("ok.VR.Light 0"); exec("r.VSync 0"); exec("t.MaxFPS 0"); fs.sleep(12)
local f = vr().frame or {}
busy = others(); if #busy > 0 then finish(2, "not counted: also running " .. table.concat(busy, " ")) end
if f.eye_width ~= 2000 or f.eye_height ~= 2200 or f.screen_percentage ~= 100 then finish(1, ("FAIL  not the size meant: %s x %s to an eye at %s %%"):format(f.eye_width, f.eye_height, f.screen_percentage)) end
local said = ("median %.2f ms, 95th %.2f ms, GPU %.2f ms, to be within %.2f"):format(f.median_ms or -1, f.p95_ms or -1, f.gpu_ms or -1, target)
exec("t.MaxFPS 100"); fs.sleep(8); local r = vr().frame or {}; exec("t.MaxFPS 0")
if not r.median_ms or r.median_ms <= target then finish(1, "FAIL  the reverse passed: capped at 100 a second it says " .. tostring(r.median_ms) .. " ms") end
io.write(("ok    the reverse fails: capped at 100 a second, %.2f ms\n"):format(r.median_ms))
if not f.median_ms or f.median_ms > target then finish(1, "FAIL  " .. said) end
finish(0, "ok    " .. said)
