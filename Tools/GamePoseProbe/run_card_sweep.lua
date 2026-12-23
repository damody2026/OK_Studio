-- Several original cards in ONE CharaStudio instance (GamePoseProbe OK_PROBE_CARD_LIST, CardSweep.cs): installs
-- OpenKoikatsu.GamePoseProbe.dll into the game's BepInEx/plugins for the run only (moved back afterwards as
-- OpenKoikatsu.GamePoseProbe.<tag>.last-run.dll), starts Studio once, and waits until every card is written.
--   Tools\lua\lua.exe Tools\GamePoseProbe\run_card_sweep.lua --tag CardSweep1201 --card-names a.png b.png [--tpose-names b.png] [--dump-tex <material regex>] [--shot] [--coord <n>]
-- Per card i in Saved/Tests/<tag>/: Card<i>.json (+ .lights.tsv .shader-globals.tsv .material-props.tsv .colliders.tsv
-- .world.tsv; with --tpose-names also .tpose-world.tsv .tpose-colliders.tsv). Build first: Tools\GamePoseProbe\build.lua
local ok = require "ok"
local path, fs = ok.path, ok.fs
local resolve_kk_card_path = require("resolve_card_path").resolve_kk_card_path

local function win(p) return (tostring(p):gsub("/", "\\")) end

local function running(exe)
  for _, p in ipairs(ok.kit.call({ "proc-list", path.name(exe) }) or {}) do
    if type(p.path) == "string" and p.path:gsub("/", "\\"):lower() == exe:gsub("/", "\\"):lower() then return true end
  end
  return false
end

local function main()
  local p = ok.args.parser("Several original cards in one CharaStudio instance")
  p:opt("--card-names", { nargs = "+", required = true })
  p:opt("--tpose-names", { nargs = "*", default = {} })
  p:opt("--tag", { required = true })
  p:opt("--minutes", { type = "int", default = 15 })
  p:flag("--shot", { help = "front views .shot-full.png/.shot-torso.png (OK_PROBE_SHOT)" })
  p:flag("--face", { help = "with the front views, the head from three sides with and without the card's face detail: .shot-face*.png, .face-views.tsv (OK_PROBE_FACE)" })
  p:flag("--shin", { help = "with the front views, the shins level and from 55 degrees above: .shot-shin-front/-oblique.png (OK_PROBE_SHIN)" })
  p:opt("--bake", { help = "renderer names (;-separated): their BakeMesh as world points, .baked-<name>.tsv (OK_PROBE_BAKE)" })
  p:flag("--back", { help = "with the front views, the torso from behind and both sides: .shot-torso-back/-left/-right.png (OK_PROBE_BACK)" })
  p:flag("--legs", { help = "perspective 1600x1000, whole figure, level and 55 degrees above: .shot-legs-*.graded.png (OK_PROBE_LEGS)" })
  p:flag("--feet", { help = "perspective 1600x1000, the feet, level and 40/55/65 degrees above: .shot-feet-<pitch>.graded.png (OK_PROBE_FEET)" })
  p:opt("--set-float", { help = "'<renderer regex>|<property>|<value>;...': set a material float before writing (OK_PROBE_SET_FLOAT)" })
  p:flag("--barefoot", { help = "both shoe slots off (clothes state 3) before anything is written (OK_PROBE_BAREFOOT)" })
  p:opt("--legs-span", { help = "visible height at the figure / figure height for --legs (default 0.92)" })
  p:opt("--legs-pitches", { help = "comma-separated pitches for --legs (default 0,55; OK_PROBE_LEGS_PITCHES)" })
  p:flag("--legs-ortho", { help = "--legs with an orthographic camera (OK_PROBE_LEGS_ORTHO): only the pitch matters" })
  p:opt("--legs-target", { help = "aim --legs at this fraction of the figure's height above its soles (OK_PROBE_LEGS_TARGET_Y)" })
  p:opt("--dump-tex", { help = "regex on material names whose textures are written as PNG (OK_PROBE_DUMP_TEX)" })
  p:opt("--coord", { type = "int", help = "outfit index instead of 0 (OK_PROBE_COORD)" })
  p:flag("--tpose-shot", { help = "with --tpose-names and a shot flag: shoot the same views again on the held T-pose, <prefix>.tpose.shot-*.png (OK_PROBE_TPOSE_SHOT)" })
  p:flag("--no-window", { help = "run the game with Unity's -batchmode: no window, so the front stays with whoever has it" })
  local a = p:parse(arg)
  if not a.tag:match("^[A-Za-z0-9_%-]+$") then p:fail("--tag: expected ^[A-Za-z0-9_-]+$") end
  local here = win(ok.script_dir)
  local game = ok.game_root()
  local exe = win(path.abs(game .. "/CharaStudio.exe"))
  local installed = win(game .. "/BepInEx/plugins/OpenKoikatsu.GamePoseProbe.dll")
  if path.exists(installed) then error("Probe already installed; account for its owner", 0) end
  if running(exe) then error("Existing Studio process must retain its original plugins", 0) end
  local output = win(ok.root) .. "\\Saved\\Tests\\" .. a.tag
  if path.exists(output) then error("Use a new tag to retain prior fixtures: " .. output, 0) end
  path.mkdir(output)
  local tpose = {}
  for _, n in ipairs(a.tpose_names) do tpose[n] = true end
  local lines = {}
  for i, name in ipairs(a.card_names) do
    local card = resolve_kk_card_path(game, name)
    lines[#lines + 1] = card .. "\t" .. output .. "\\Card" .. (i - 1) .. ".json" .. (tpose[name] and "\ttpose" or "")
  end
  local list = output .. "\\cards.tsv"
  path.write_text(list, table.concat(lines, "\n") .. "\n")
  -- Only this run's switches reach the probe.
  local res = ok.proc.run({ "cmd.exe", "/D", "/C", "set", "OK_" }, { capture = true })
  for line in (res.stdout or ""):gmatch("[^\n]+") do
    local name = line:match("^([^=]+)=")
    if name and name:sub(1, 3):upper() == "OK_" then fs.setenv(name, nil) end
  end
  fs.setenv("OK_PROBE_CARD_LIST", list)
  if a.shot then fs.setenv("OK_PROBE_SHOT", "1") end
  if a.face then fs.setenv("OK_PROBE_SHOT", "1"); fs.setenv("OK_PROBE_FACE", "1") end
  if a.shin then fs.setenv("OK_PROBE_SHOT", "1"); fs.setenv("OK_PROBE_SHIN", "1") end
  if a.back then fs.setenv("OK_PROBE_SHOT", "1"); fs.setenv("OK_PROBE_BACK", "1") end
  if a.bake then fs.setenv("OK_PROBE_SHOT", "1"); fs.setenv("OK_PROBE_BAKE", a.bake) end
  if a.legs then fs.setenv("OK_PROBE_SHOT", "1"); fs.setenv("OK_PROBE_LEGS", "1") end
  if a.feet then fs.setenv("OK_PROBE_SHOT", "1"); fs.setenv("OK_PROBE_FEET", "1") end
  if a.barefoot then fs.setenv("OK_PROBE_BAREFOOT", "1") end
  if a.set_float then fs.setenv("OK_PROBE_SET_FLOAT", a.set_float) end
  if a.legs_span then fs.setenv("OK_PROBE_LEGS_SPAN", a.legs_span) end
  if a.legs_pitches then fs.setenv("OK_PROBE_LEGS_PITCHES", a.legs_pitches) end
  if a.legs_target then fs.setenv("OK_PROBE_LEGS_TARGET_Y", a.legs_target) end
  if a.legs_ortho then fs.setenv("OK_PROBE_LEGS_ORTHO", "1") end
  if a.dump_tex then fs.setenv("OK_PROBE_DUMP_TEX", a.dump_tex) end
  if a.coord then fs.setenv("OK_PROBE_COORD", tostring(a.coord)) end
  if a.tpose_shot then fs.setenv("OK_PROBE_TPOSE_SHOT", "1") end
  local owned
  path.copy(here .. "\\OpenKoikatsu.GamePoseProbe.dll", installed)
  local okv, err = xpcall(function()
    owned = ok.proc.popen('"' .. exe .. '"' .. (a.no_window and " -batchmode" or ""), { shell = false, cwd = game, hide = true, stdout = "NUL", stderr = "NUL" })
    print(("CharaStudio PID=%d cards=%d"):format(owned:pid(), #lines))
    local deadline = ok.time.time() + a.minutes * 60
    while not path.exists(list .. ".done") do
      if owned:poll() then error("Studio exited before the sweep finished", 0) end
      if ok.time.time() > deadline then error("Card sweep timeout", 0) end
      ok.time.sleep(2)
    end
    local code = owned:wait(30)
    if not code then owned:kill(); owned:wait(); print("Owned Studio delayed quit stopped") end
    owned = nil
    for i = 0, #lines - 1 do
      local done = ok.read_json(output .. "\\Card" .. i .. ".json")
      print(("Card%d %s error=%s"):format(i, a.card_names[i + 1], tostring(done.error)))
    end
  end, debug.traceback)
  if owned and not owned:poll() then owned:kill(); owned:wait() end
  if path.exists(installed) then
    local last = here .. "\\OpenKoikatsu.GamePoseProbe." .. a.tag .. ".last-run.dll"
    if path.exists(last) then last = here .. "\\OpenKoikatsu.GamePoseProbe." .. a.tag .. ".last-run." .. os.date("%Y%m%d%H%M%S") .. ".dll" end
    path.rename(installed, last)
  end
  if not okv then error(err, 0) end
end

ok.main(main)
