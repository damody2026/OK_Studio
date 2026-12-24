-- What drawing the street twice costs, without a headset: game / render / GPU time of one eye (as today) against the engine's
-- stand-in stereo (`-emulatestereo`: both eyes side by side, each drawn on its own), full settings and low memory, at the city's
-- heavy spots. Nothing of VR is loaded: no OpenXR, no runtime.
--
--   Tools\lua\lua.exe Tools\street_vr_frame_cost.lua --tag <name> [--stage <stage>] [--only flat,apart:1600x1600,apart:2000x2200] [--low | --full] [--editor]
--                                                    [--places cafe,conveni] [--eye 2000x2200] [--seconds 4] [--repeat 2 | --round 2] [--no-slot]
--                                                    [--trace cafe:90,campus_ee:180] [--ab "r.Some.Switch 0 1"]
--
--   flat    one view, 1920x1080
--   small   two views in the same 1920x1080 (960x1080 each): what the second view alone adds, mostly to the render thread
--   eyes    two views of --eye each: the pixels of a headset as well (the GPU)
--   apart   the street's own VR (-OKVR=fake), each eye drawn on its own, --eye each: against `eyes` it is what the VR code costs
--           A size after a colon is that way's own: apart:1600x1600
--   vr      the same, both eyes in one go, as in a headset. Its shaders are a set of their own that no package has: only with
--           --editor (the project through the editor's program). Those rows compare with each other, not with a package's.
-- One launch each. At every place four ways round, --seconds of samples each after the city there has streamed in. The machine is
-- asked for alone (--need-gb 60) and given back after at most 18 minutes, the rest queues again.
-- What it does not tell: the headset's own share (its compositor), and a
-- weaker PC -- a low-memory run on this machine has the low settings, not the low CPU and GPU.
-- InitViews (what is visible and what each view needs, on the render thread) has a column of its own: the engine's CSV profiler,
-- two seconds after the samples, so that writing it is not in them. The render thread also stands still, waiting for the GPU's
-- answers about what is hidden; that wait is in the engine's own render time and has a column here: take it off before calling the
-- render thread the bottleneck. The graphics memory is the game's own, from the same file.
-- --trace <place>:<yaw>,...: only these, two seconds of an Unreal Insights trace of each; nothing is timed (a trace costs time of
-- its own). Taken apart afterwards by Tools\summarize_street_trace.lua, never while somebody measures.
-- --ab "<variable> <before> <after>[;<another>...]": nothing but these switches, each turned back and forth five times in the same launch,
-- in the same view: two launches of the same are 5% apart in the middle and up to 16% in one view (2026-12-24), a saving of a
-- few tenths is not seen across them. Then four seconds of every single frame of each: the middle, the slowest hundredth and the
-- slowest one (what is kept between frames and made anew now and then shows there, not in the middle). Left at <before>. --tag names no file then, the lines are the result.
-- --round N: that round alone (added to the tag's earlier ones), to let others have the machine in between. The machine has to
-- be free of compilers too before anything is measured.
-- --repeat: the whole round again, in the other order; the table says how far two rounds of the same are apart.
-- Output: Saved/StreetSocial/VRCost/<tag>.json and .md (median and the slowest tenth of each).
local ok = require "ok"
local json, path, proc = ok.json, ok.path, ok.proc
local AGENT, PORT = "c-lowspec", 48260
local tag = assert(ok.args.value(arg, "--tag", nil), "--tag <name>")
local eye_w, eye_h = ok.args.value(arg, "--eye", "2000x2200"):match("^(%d+)x(%d+)$")
local seconds, stage = tonumber(ok.args.value(arg, "--seconds", "4")), ok.args.value(arg, "--stage", "")
local rounds = tonumber(ok.args.value(arg, "--repeat", "2"))
local only_round = tonumber(ok.args.value(arg, "--round", nil) or "")
local flags = {}; for _, a in ipairs(arg) do flags[a] = true end
local function list(s) local o = {}; for w in s:gmatch("[^,]+") do o[#o + 1] = w end return o end
local modes, places = list(ok.args.value(arg, "--only", "flat,apart:1600x1600,apart:2000x2200")), list(ok.args.value(arg, "--places", "department,campus_ee"))
local out_dir = path.join(ok.root, "Saved/StreetSocial/VRCost"); path.mkdir(out_dir, true)
local lua, slot = path.join(ok.root, "Tools/lua/lua.exe"), path.join(ok.root, "Tools/unreal_slot.lua")
local mcp_exe = path.join(ok.root, "Tools/ok-game-mcp/target/release/ok-game-mcp.exe")
require("okfs").setenv("OK_CONTROL_PORT", tostring(PORT + 10))
local function say(s) io.write(s, "\n"); io.flush() end
local function sleep(s) require("okfs").sleep(s) end
local function mcp(tool, args)
  local r = proc.run({ mcp_exe, "call", tool, (args and next(args)) and json.encode(args) or "{}" }, { hide = true, capture = true })
  return (r.stdout or ""):gsub("%s+$", ""), r.ok
end
-- Grown-up characters only (the coordinator, 2026-12-24): never the shipped roster, nobody has been through it.
local heroines = path.abs("Saved/StreetSocial/vr-test-heroines.json")
do
  local cards = {}; for _, n in ipairs { "C087", "C091", "C035", "C004", "C077" } do cards[#cards + 1] = path.abs("Content/CharacterCards/CrowdAPNG/" .. n .. ".png") end
  path.mkdir(path.parent(heroines), true); path.write_text(heroines, json.encode({ cards = cards }))
end
local held_at
local release
local function claim()
  if flags["--no-slot"] or held_at then return end
  if not proc.run({ lua, slot, "claim", AGENT, "street stereo cost " .. tag, "--wait", "--need-gb", "60" }).ok then error("no slot", 0) end
  held_at = os.time()
  -- Builds wait for an exclusive claim, but one that had begun runs on.
  local quiet = 0
  for _ = 1, 60 do
    local n = proc.run({ "powershell", "-NoProfile", "-Command", "@(Get-Process cl,link,lld-link,rustc,cargo,UbaCli,ShaderCompileWorker -ErrorAction SilentlyContinue).Count" }, { hide = true, capture = true }).stdout or ""
    quiet = n:match("^%s*0%s*$") and quiet + 1 or 0; if quiet >= 2 then return end
    sleep(5)
  end
  release(); error("somebody still builds after five minutes: nothing was measured", 0)
end
function release() if held_at then proc.run({ lua, slot, "release", AGENT }); held_at = nil end end

local pid, exe_of, log_now, wide, high
local function stop() if pid then proc.run({ "taskkill", "/PID", tostring(pid), "/T", "/F" }, { hide = true, capture = true }); pid = nil; sleep(3) end end
-- (-EnablePlugins: an older package's project file does not name OKVR yet; its new program has it.)
local function launch(way, low)
  local mode, w, h = way:match("^(%a+):(%d+)x(%d+)$"); mode, w, h = mode or way, w or eye_w, h or eye_h
  local game = ({ flat = "", vr = "-OKVR=fake", apart = "-EnablePlugins=OKVR -OKVR=fake -OKVREyesApart" })[mode] or "-emulatestereo"
  -- The canvas is the window, two eyes wide. (The engine's r.StereoEmulationWidth/Height change only the shape of the view, not
  -- what is drawn: the first trial read 960x1080 an eye for 1600x1600, 2026-12-24.) Off the screen, so it may be larger than it.
  if mode == "flat" and way == "flat" or mode == "small" then wide, high = 1920, 1080 else wide, high = (mode == "flat" and 1 or 2) * w, tonumber(h) end
  game = ("%s -RenderOffScreen -ForceRes"):format(game):gsub("^ ", "")
  local cmd = { lua, path.join(ok.root, "Tools/run_street_social_development.lua"), "-Sandbox", "VRCost", "-SelectionFile", heroines, "-PortBase", tostring(PORT), "-NoCloud", "-Control", "-Window", ("%dx%d"):format(wide, high), low and "-LowMemory" or "-NoLowMemory" }
  if game ~= "" then cmd[#cmd + 1] = "-GameArgs"; cmd[#cmd + 1] = game end
  if flags["--editor"] then cmd[#cmd + 1] = "-Editor" elseif stage ~= "" then cmd[#cmd + 1] = "-Stage"; cmd[#cmd + 1] = stage end
  local r = proc.run(cmd, { capture = true }); local text = r.stdout or ""
  pid = tonumber(text:match("game pid (%d+)")); if not pid then error("the launcher did not start a game:\n" .. text .. (r.stderr or ""), 0) end
  local log; for line in text:gmatch("[^\r\n]+") do if path.is_file(path.join(line, "selection.json")) then log = path.join(line, "game.log") end end
  say("game " .. pid .. ", log " .. tostring(log))
  local till = os.time() + 420
  repeat sleep(2); local t = log and path.is_file(log) and path.read_text(log) or ""
    exe_of = exe_of or (r.stdout or ""):match("(%a:[/\\][^\r\n]*OpenKoikatsu%.exe)") or mcp_exe
    if t:find("Load map complete", 1, true) and select(2, mcp("game_state")) then sleep(25); log_now = log; mcp("game_exec", { command = "csv.CompressionMode 0" }); return log end
  until os.time() > till
  error("the street was not up in seven minutes", 0)
end
-- The street's own VR looks where the head does: `game_look` has no say.
local function vr(command)
  local text = mcp("ui_exec", { command = "ok.VR " .. command })
  local inner = text:match('"output"%s*:%s*"(.-)"%s*\n') or text; inner = inner:gsub("\\r", ""):gsub("\\n", "\n"):gsub("\\t", "\t"):gsub('\\"', '"')
  local from = inner:find("{", 1, true); local fine, t = pcall(json.decode, from and inner:sub(from) or ""); return fine and type(t) == "table" and t or {}
end
local function look(mode, yaw)
  if mode ~= "vr" and mode ~= "apart" then mcp("game_look", { yaw = yaw, pitch = -5 }); return end
  local now = vr("head 0 0 165 -5 0 0").head; if not now then error("ok.VR does not answer", 0) end
  local got = vr(("head 0 0 165 -5 %.1f 0"):format(yaw - now.turned[2])).head
  if not got or math.abs((got.turned[2] - yaw + 540) % 360 - 180) > 2 then error("the head does not look to " .. yaw, 0) end
end
local function spread(v) table.sort(v); return { median = v[math.ceil(#v / 2)], slow = v[math.ceil(#v * .9)], n = #v } end
local function init_views()
  local text = log_now and path.read_text(log_now) or ""; local from = #text + 1
  mcp("game_exec", { command = "csvprofile start" }); sleep(2); mcp("game_exec", { command = "csvprofile stop" })
  local file; for _ = 1, 30 do sleep(.5); file = path.read_text(log_now):sub(from):match("Writing CSV to file : ([^\r\n]+%.csv)"); if file then break end end
  if not file then error("the CSV profiler wrote nothing", 0) end
  if not file:match("^%a:") then file = path.join(path.parent(exe_of), file) end
  local last = -1; for _ = 1, 40 do local n = path.is_file(file) and #path.read_text(file) or 0; if n > 0 and n == last then break end; last = n; sleep(.5) end
  local work, waits, init, wait, memory, spent = {}, {}, {}, {}, {}, {}; local head, mem
  for line in path.read_text(file):gmatch("[^\r\n]+") do
    local cells = {}; for c in (line .. ","):gmatch("([^,]*),") do cells[#cells + 1] = c end
    if not head then head = cells
      for i, c in ipairs(cells) do
        if c:match("^Exclusive/RenderThread/InitViews") or c:match("^Exclusive/RenderThread/FetchVisibility") then work[#work + 1] = i
        elseif c:match("^Exclusive/RenderThread/EventWait") then waits[#waits + 1] = i
        elseif c == "GPUMem/LocalUsedMB" then mem = i end
      end
      if #work == 0 then error("no InitViews in " .. file, 0) end
    elseif #cells >= #head - 1 and tonumber(cells[work[1] ]) then
      local a, b = 0, 0; for _, i in ipairs(work) do a = a + (tonumber(cells[i]) or 0) end; for _, i in ipairs(waits) do b = b + (tonumber(cells[i]) or 0) end
      for i, c in ipairs(head) do local n = c:match("^Exclusive/RenderThread/(.+)"); if n then spent[n] = spent[n] or {}; table.insert(spent[n], tonumber(cells[i]) or 0) end end
      init[#init + 1] = a; wait[#wait + 1] = b; if mem then memory[#memory + 1] = tonumber(cells[mem]) end
    end
  end
  os.remove(file); if #init < 10 then error("only " .. #init .. " frames in the CSV", 0) end
  if #memory == 0 then error("no GPUMem/LocalUsedMB in the CSV", 0) end
  local most = {}; for n, v in pairs(spent) do table.sort(v); most[#most + 1] = { n, v[math.ceil(#v / 2)] } end
  table.sort(most, function(x, y) return x[2] > y[2] end)
  local top = {}; for i = 1, math.min(6, #most) do top[i] = ("%s %.2f"):format(most[i][1], most[i][2]) end
  return init, wait, memory, table.concat(top, ", ")
end
-- Every frame of four seconds, ms: the middle, the slowest hundredth, the slowest.
local function every_frame()
  local from = #path.read_text(log_now) + 1
  mcp("game_exec", { command = "csvprofile start" }); sleep(4); mcp("game_exec", { command = "csvprofile stop" })
  local file; for _ = 1, 30 do sleep(.5); file = path.read_text(log_now):sub(from):match("Writing CSV to file : ([^\r\n]+%.csv)"); if file then break end end
  if not file then error("the CSV profiler wrote nothing", 0) end
  if not file:match("^%a:") then file = path.join(path.parent(exe_of), file) end
  local last = -1; for _ = 1, 40 do local n = path.is_file(file) and #path.read_text(file) or 0; if n > 0 and n == last then break end; last = n; sleep(.5) end
  local col, v = nil, {}
  for line in path.read_text(file):gmatch("[^\r\n]+") do
    local cells = {}; for c in (line .. ","):gmatch("([^,]*),") do cells[#cells + 1] = c end
    if not col then for i, c in ipairs(cells) do if c == "FrameTime" then col = i end end; if not col then error("no FrameTime in " .. file, 0) end
    elseif tonumber(cells[col]) then v[#v + 1] = tonumber(cells[col]) end
  end
  os.remove(file); if #v < 100 then error("only " .. #v .. " frames in the CSV", 0) end
  -- The first frames carry the start of the recording itself.
  for _ = 1, 10 do table.remove(v, 1) end; table.sort(v)
  return { v[math.ceil(#v / 2)], v[math.ceil(#v * .99)], v[#v] }
end
local results = {}
if only_round then local old = path.join(out_dir, tag .. ".json"); if path.is_file(old) then results = json.decode(path.read_text(old)).rows end end
local function write()
  path.write_text(path.join(out_dir, tag .. ".json"), json.encode({ tag = tag, eye = eye_w .. "x" .. eye_h, rows = results }))
  -- The low rows are the low settings on this machine, and the table says so: it is what gets quoted.
  local cpu, gpu = os.getenv("PROCESSOR_IDENTIFIER") or "?", (proc.run({ "nvidia-smi", "--query-gpu=name", "--format=csv,noheader" }, { hide = true, capture = true }).stdout or "?"):gsub("%s+$", "")
  local md = { ("量測機器：%s，%s。「低配設定」只是低配的設定跑在這台機器上，不是低配機器的成績。"):format(gpu, cpu), "", "| 設定 | 畫法 | 地點 | 方向 | 幀 ms（中位／最慢一成） | game | render | 其中 InitViews | render 其中等待 | GPU | 顯存 MB |", "|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|" }
  for _, r in ipairs(results) do
    local function c(k) return ("%.1f／%.1f"):format(r[k].median, r[k].slow) end
    md[#md + 1] = ("| %s | %s | %s | %d | %s | %s | %s | %s | %s | %s | %.0f |"):format(r.low and "低配設定（同一台機器）" or "一般設定", r.mode, r.place, r.yaw, c("frame_ms"), c("game_ms"), c("render_ms"), c("init_ms"), c("wait_ms"), c("gpu_ms"), r.vram_mb.median)
  end
  -- Each way of drawing over all its places and directions, and the same against one view of the same settings.
  local groups, order = {}, {}
  for _, r in ipairs(results) do local k = (r.low and "低配設定" or "一般設定") .. "｜" .. r.mode .. "｜第 " .. r.round .. " 輪"
    if not groups[k] then groups[k] = { rows = {} }; order[#order + 1] = k end; table.insert(groups[k].rows, r) end
  md[#md + 1] = ""; md[#md + 1] = "| 設定｜畫法｜輪 | 幀 | game | render | InitViews | render 其中等待 | GPU | 顯存 MB | 超過 8.33 ms（120 Hz）的視角 |"; md[#md + 1] = "|---|---:|---:|---:|---:|---:|---:|---:|---:|"
  for _, k in ipairs(order) do
    local function mid(f) local v = {}; for _, r in ipairs(groups[k].rows) do v[#v + 1] = r[f].median end; table.sort(v); return ("%.1f"):format(v[math.ceil(#v / 2)]) end
    local over = 0; for _, r in ipairs(groups[k].rows) do if r.frame_ms.median > 8.33 then over = over + 1 end end
    md[#md + 1] = ("| %s | %s | %s | %s | %s | %s | %s | %s | %d／%d |"):format(k, mid("frame_ms"), mid("game_ms"), mid("render_ms"), mid("init_ms"), mid("wait_ms"), mid("gpu_ms"), mid("vram_mb"), over, #groups[k].rows)
  end
  md[#md + 1] = ""; md[#md + 1] = "render thread 最花時間的六項（CSV 的 Exclusive，中位數 ms）："; md[#md + 1] = ""
  for _, r in ipairs(results) do if r.yaw == 0 and r.round == 1 then md[#md + 1] = ("- %s %s %s：%s"):format(r.low and "低配設定" or "一般設定", r.mode, r.place, r.render_top) end end
  path.write_text(path.join(out_dir, tag .. ".md"), table.concat(md, "\n") .. "\n")
end
local done, why = pcall(function()
  for _, low in ipairs(flags["--low"] and { true } or flags["--full"] and { false } or { false, true }) do
    for round = only_round or 1, only_round or rounds do for at = 1, #modes do local way = modes[round % 2 == 1 and at or #modes + 1 - at]; local mode = way:match("^%a+")
      assert(({ flat = 1, small = 1, eyes = 1, apart = 1, vr = 1 })[mode], "--only flat,small,eyes,apart,vr")
      if mode == "vr" and not flags["--editor"] then error("vr: no package has the shaders for both eyes in one go; add --editor", 0) end
      if held_at and os.time() - held_at > 11 * 60 then release(); sleep(20) end
      claim(); launch(way, low)
      mcp("game_exec", { command = "t.MaxFPS 0" }); mcp("game_exec", { command = "r.VSync 0" })
      if mode == "vr" or mode == "apart" then
        local s; for _ = 1, 100 do s = vr("state"); if s.active and (s.shaders_left or 0) == 0 then break end; sleep(5) end
        if not s.active or (s.shaders_left or 0) ~= 0 or s.instanced_stereo ~= (mode == "vr") then error("both eyes are not drawn as asked: " .. json.encode(s), 0) end
      end
      local shot
      local traced = ok.args.value(arg, "--trace", nil)
      if traced then
        for _, spot in ipairs(list(traced)) do
          local place, yaw = spot:match("^(.-):(%d+)$"); mcp("game_warp", { place = place }); sleep(12); look(mode, tonumber(yaw)); sleep(3)
          local name = ("vr-%s-%s-%s-%s-%s"):format(tag, low and "low" or "full", way:gsub(":", "_"), place, yaw)
          mcp("game_trace_start", { name = name, channels = "cpu,gpu,frame,bookmark" }); sleep(2); say("trace " .. (mcp("game_trace_stop"):match("%a:[^\r\n\"]+%.utrace") or name))
        end
      end
      local ab = ok.args.value(arg, "--ab", nil)
      if ab then
        for _, place in ipairs(places) do
          mcp("game_warp", { place = place }); sleep(10)
          for yaw = 0, 270, 90 do
            look(mode, yaw); sleep(2)
            for one in ab:gmatch("[^;]+") do
              local name, before, after = one:match("^%s*(%S+)%s+(%S+)%s+(%S+)%s*$"); assert(name, "--ab: <variable> <before> <after>")
              local side = { [before] = {}, [after] = {} }
              for turn = 1, 10 do
                local v = (turn % 4 < 2) and before or after -- before after after before: what drifts falls on both
                mcp("game_exec", { command = name .. " " .. v }); sleep(.7)
                for _ = 1, 6 do
                  local fine, t = pcall(json.decode, (mcp("game_call", { path = "/fps", body = { now = true } })))
                  if fine and type(t) == "table" and tonumber(t.frame_ms) then for _, k in ipairs { "frame_ms", "render_ms", "gpu_ms" } do side[v][k] = side[v][k] or {}; table.insert(side[v][k], tonumber(t[k])) end end
                  sleep(.05)
                end
              end
              local all = {}; for _, v in ipairs { after, before } do mcp("game_exec", { command = name .. " " .. v }); sleep(1); all[v] = every_frame() end
              local a, b = side[before], side[after]
              say(("ab %-34s %-14s %-10s %3d  frame %.2f -> %.2f  render %.2f -> %.2f  gpu %.2f -> %.2f | every frame: middle %.2f -> %.2f, slowest 1%% %.2f -> %.2f, slowest %.1f -> %.1f"):format(one, way, place, yaw, spread(a.frame_ms).median, spread(b.frame_ms).median, spread(a.render_ms).median, spread(b.render_ms).median, spread(a.gpu_ms).median, spread(b.gpu_ms).median, all[before][1], all[after][1], all[before][2], all[after][2], all[before][3], all[after][3]))
            end
          end
        end
      end
      for _, place in ipairs((ab or traced) and {} or places) do
        local said, went = mcp("game_warp", { place = place }); if not went then error("warp " .. place .. ": " .. said, 0) end
        sleep(10)
        for yaw = 0, 270, 90 do
          look(mode, yaw); sleep(2)
          local v = { frame_ms = {}, game_ms = {}, render_ms = {}, gpu_ms = {} }; local till = os.time() + seconds
          while os.time() < till do
            local got = mcp("game_call", { path = "/fps", body = { now = true } }); local fine, t = pcall(json.decode, got)
            if fine and type(t) == "table" and tonumber(t.frame_ms) then for k, o in pairs(v) do o[#o + 1] = tonumber(t[k]) end end
            sleep(.2)
          end
          if #v.frame_ms < 5 then error(("%s %d: only %d samples"):format(place, yaw, #v.frame_ms), 0) end
          local top; v.init_ms, v.wait_ms, v.vram_mb, top = init_views(); local row = { low = low, mode = way, round = round, place = place, yaw = yaw }; for k, o in pairs(v) do row[k] = spread(o) end; row.render_top = top
          results[#results + 1] = row
          say(("%s %-5s %-10s %3d  frame %.1f  game %.1f  render %.1f (InitViews %.1f)  gpu %.1f ms (%d)"):format(low and "low " or "full", way, place, yaw, row.frame_ms.median, row.game_ms.median, row.render_ms.median, row.init_ms.median, row.gpu_ms.median, row.frame_ms.n))
        end
        -- The picture says whether two eyes were drawn at all: a stand-in that stayed off would read as "costs nothing".
        if not shot then shot = mcp("game_screenshot")
          local f = io.open(shot:match("(%a:[^\r\n\"]-%.png)") or "", "rb"); local head = f and f:read(24) or ""; if f then f:close() end
          local x, y = 0, 0; if #head == 24 then x, y = string.unpack(">I4I4", head, 17) end
          if x ~= wide or y ~= high then error(("drawn at %dx%d, not at %dx%d"):format(x, y, wide, high), 0) end; say("picture " .. mode .. ": " .. shot) end
      end
      stop(); write()
    end end
  end
end)
stop(); release(); write()
if not done then say("stopped: " .. tostring(why)); os.exit(1) end
say(path.join(out_dir, tag .. ".md"))
