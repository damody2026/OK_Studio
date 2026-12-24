-- Rebuilds a runnable StreetSocial stage from Content + Source only, so everything under Saved/ stays disposable.
--
--   1. Interaction host (Saved/Interaction/FreeTalk01Host) and its Development game executable
--   2. Cook of the StreetSocial map, the always-cook directories and the engine's renderer packages (main project)
--   3. UAT staging with -pak into --base-dir (default Saved/StreetSocial/Base): Windows/Engine and OpenKoikatsu/Content/Paks.
--      Running stages link to their base, so a different engine build goes to a new --base-dir (old stages keep working).
--   4. A stage under Saved/StreetSocial/Build/<Tag>.stage (stage_interaction_runtime.lua links Paks/Engine from Base)
--   5. Its own runtime patch in <Tag>.stage/Patch (Tools/rebuild_street_social_patch.lua --output; --skip-patch leaves it
--      out): the launchers mount it instead of Launch/runtime.json's shared patch (Tools/street_stage.lua own_patch), so a
--      global shader added since the shared patch was made (DreamGUI's, the crowd rig's) is not taken away again.
--      The cook and the patch both use the main project's editor build: build OpenKoikatsuEditor first.
--
-- The StreetSocial/material/audio patch (Launch/runtime.json patch, e.g. Saved/StreetSocial/Build/StreetDisplay25HG.patch)
-- is mounted on top; the base pak carries the map and the older StreetDisplay23 materials only, so the current material
-- roots (Launch/materials.json) come from the patch, which the launcher rebuilds when it is missing.
--
--   Tools\lua\lua.exe Tools\rebuild_street_social_runtime.lua --tag HeroineMind13
--     [--engine DIR] [--skip-exe] [--skip-cook] [--skip-base] [--skip-patch] [--base-dir Saved/StreetSocial/Base] [--studio] [--stereo]
--     --stereo: shaders that draw both eyes of a headset in one go (vr.InstancedStereo). They are other shaders: with a base and a
--     tag of their own, and the game has to be started with -OKVR or -OKVR=fake.
-- --studio: the OK Studio-only build (Tools/package_street_social.lua --studio): the cook gets /Engine/Maps/Entry (the
-- studio runs there with OKStudioGameMode, Tools/run_scene_editor.lua) and the always-cook directories, no street or city
-- map; the tag must start with Studio, so StreetSocial.cmd never picks it (Tools/street_stage.lua).
-- A street stage runs OK Studio and the 1-on-1 too (its cook has /Engine/Maps/Entry and Template_Default, OKStudio has no
-- content of its own): one full run gives the stage the final integration tests every mode on; --studio is only the
-- smaller Studio-only package, with its own --base-dir (base staging replaces the paks in the base it is given).
-- Logs go to Saved/StreetSocial/Rebuild-<tag>/; the last stdout line is the staged executable.
local ok = require "ok"
local path, proc = ok.path, ok.proc

local function win(p) return (path.norm(p):gsub("/", "\\")) end
local function step(name) io.write("[", os.date("%H:%M:%S"), "] ", name, "\n"); io.flush() end

-- True when some line of an ini file matches the (case-insensitive) Lua pattern.
local function has_line(file, pattern)
  for _, line in ipairs(path.read_lines(file)) do
    if line:lower():match(pattern) then return true end
  end
  return false
end

-- Mistakes that each cost a whole stage build before, caught in seconds: `if(x)UE_LOG(...);else ...` does not compile
-- (UE_LOG expands to a braced block, the `;` leaves the else without its if: C2181). Returns "file:line: text" rows.
local function lint_sources(root)
  local bad = {}
  path.walk(path.join(root, "Source"), function(dir, _, files)
    for _, n in ipairs(files) do
      if n:match("%.cpp$") or n:match("%.inl$") or n:match("%.h$") then
        local file = path.join(dir, n)
        local previous = ""
        for i, line in ipairs(path.read_lines(file)) do
          for call in line:gmatch("UE_LOG%s*%b()%s*;%s*else") do bad[#bad + 1] = ("%s:%d: %s"):format(file, i, call) end
          -- The same across a line break (`...UE_LOG(...);` then `else` at the next line's start; 2026-11-12).
          if line:match("^%s*else") and previous:match("UE_LOG%s*%b()%s*;%s*$") then bad[#bad + 1] = ("%s:%d: %s"):format(file, i, line) end
          previous = line
        end
      end
    end
  end)
  return bad
end

local function main()
  local p = ok.args.parser("Rebuild a runnable StreetSocial stage from Content + Source")
  p:opt("--tag", { required = true })
  p:opt("--engine", { default = ok.engine_root() })
  p:flag("--skip-exe")
  p:flag("--skip-cook")
  p:flag("--skip-base")
  p:opt("--base-dir", { default = "Saved/StreetSocial/Base" })
  p:flag("--studio")
  p:flag("--skip-patch")
  p:flag("--stereo")
  local a = p:parse(arg)
  if not a.tag:match("^[%w_%-]+$") then error("--tag must match ^[A-Za-z0-9_-]+$", 0) end
  if a.studio ~= (a.tag:lower():match("^studio") ~= nil) then error("--studio and a tag starting with Studio go together", 0) end
  local engine = path.norm(a.engine)
  local root = ok.root
  local host_path = "Saved/Interaction/FreeTalk01Host"
  local host_dir = path.join(root, host_path)
  local logs = path.join(root, "Saved/StreetSocial/Rebuild-" .. a.tag)
  path.mkdir(logs)

  if not a.skip_exe then
    local bad = lint_sources(root)
    if #bad > 0 then error("UE_LOG before an else needs braces (C2181):\n" .. table.concat(bad, "\n"), 0) end
    step("host + game executable")
    local prep = proc.lua(path.join(root, "Tools/prepare_interaction_runtime_host.lua"), { "--host-path", host_path },
      { stdout_file = path.join(logs, "prepare.log"), merge = true })
    if not prep.ok then error("host preparation failed: " .. win(path.join(logs, "prepare.log")), 0) end
    local build = proc.run({ win(path.join(engine, "Engine/Build/BatchFiles/Build.bat")), "OpenKoikatsu", "Win64", "Development",
      "-Project=" .. win(path.join(host_dir, "OpenKoikatsu.uproject")), "-WaitMutex", "-MaxParallelActions=8" },
      { stdout_file = path.join(logs, "build.log"), merge = true })
    if not build.ok then error("game build failed: " .. win(path.join(logs, "build.log")), 0) end
  end
  if not a.skip_cook then
    step("cook (main project -> host Saved/Cooked)")
    local cooked = path.join(host_dir, "Saved/Cooked/[Platform]")
    -- The university city goes in once its content is in the project (-City at launch plays it).
    local maps = "/Game/Scenes/StreetSocial/StreetSocial"
    if path.exists(path.join(root, "Content/UniversityCity/Maps/UniversityCity.umap")) then maps = maps .. "+/Game/UniversityCity/Maps/UniversityCity" end
    if path.exists(path.join(root, "Content/UniversityCity/Maps/UniversityCityWP.umap")) then maps = maps .. "+/Game/UniversityCity/Maps/UniversityCityWP" end
    -- The studio runs on Entry (run_scene_editor.lua), the card reader on Template_Default (run_card_reader_development.lua).
    if a.studio then maps = "/Engine/Maps/Entry+/Engine/Maps/Templates/Template_Default" end
    local cook_args = { '"' .. win(root) .. '/OpenKoikatsu.uproject"', "-run=Cook", "-TargetPlatform=Windows",
      "-MAP=" .. maps, "-SkipZenStore", "-CustomConfig=CrowdCookSM6",
      "-DisablePlugins=BpGeneratorUltimate", "-unattended", "-nosound", "-NoSplash", "-corelimit=8", "-MaxParallelActions=8",
      a.stereo and '-ini:Engine:[/Script/Engine.RendererSettings]:vr.InstancedStereo=True' or "",
      "-PACKAGE=/Engine/EngineMaterials/FastBlueNoise_scalar_128x128x64+/Engine/EngineMaterials/FastBlueNoise_vec2_128x128x64+/Engine/EngineMaterials/FastBlueNoise_scalar_128x128x8+/Engine/EngineMaterials/Hair/Hair_DualScattering+/Engine/EngineMaterials/Hair/Hair_DirectionalAlbedo+/Engine/EngineMaterials/Hair/Hair_Coverage",
      '-OutputDir="' .. win(cooked) .. '"', '-abslog="' .. win(path.join(logs, "cook.log")) .. '"' }
    -- Like Start-Process: the arguments are joined verbatim (they carry their own quotes), hidden window, output discarded.
    local line = '"' .. win(path.join(engine, "Engine/Binaries/Win64/UnrealEditor-Cmd.exe")) .. '"' .. " " .. table.concat(cook_args, " ")
    local cook = proc.run(line, { shell = false, hide = true, quiet = true })
    if not cook.ok then error("cook failed: " .. win(path.join(logs, "cook.log")), 0) end
    local street_map = path.join(host_dir, "Saved/Cooked/Windows/OpenKoikatsu/Content/Scenes/StreetSocial/StreetSocial.umap")
    if a.studio then
      -- A cook without -iterate starts from an empty output folder; a street map left here would go into the studio's pak.
      for _, m in ipairs({ "Entry", "Templates/Template_Default" }) do
        if not path.exists(path.join(host_dir, "Saved/Cooked/Windows/Engine/Content/Maps/" .. m .. ".umap")) then error("cook did not produce /Engine/Maps/" .. m, 0) end
      end
      if path.exists(street_map) or path.is_dir(path.join(host_dir, "Saved/Cooked/Windows/OpenKoikatsu/Content/UniversityCity/Maps")) then
        error("the studio cook still has the street or city map in " .. win(path.join(host_dir, "Saved/Cooked")), 0)
      end
    elseif not path.exists(street_map) then
      error("cook did not produce the StreetSocial map", 0)
    end
  end
  if not a.skip_base then
    step("stage with pak -> " .. a.base_dir)
    local base = path.abs(path.join(root, a.base_dir))
    local inside = root .. "/Saved/StreetSocial/"
    if base:sub(1, #inside) ~= inside then error("BaseDir must be inside Saved/StreetSocial", 0) end
    -- The host carries several editor targets; UAT needs to be told which one (staging only reads its receipt).
    local host_ini = path.join(host_dir, "Config/DefaultEngine.ini")
    if not has_line(host_ini, "^defaulteditortarget=") then
      path.append_text(host_ini, "\r\n[/Script/BuildSettings.BuildSettings]\r\nDefaultEditorTarget=OpenKoikatsuEditor\r\n", { newline = "" })
    end
    -- Plain .pak (no IoStore/Zen): the StreetSocial patch is a legacy pak, and IoStore builds never mount legacy paks.
    local host_game = path.join(host_dir, "Config/DefaultGame.ini")
    if not has_line(host_game, "^buseiostore=false") then
      path.append_text(host_game, "\r\n[/Script/UnrealEd.ProjectPackagingSettings]\r\nbUseIoStore=False\r\nbUseZenStore=False\r\nbUsePakFile=True\r\nIncludeDebugFiles=False\r\n",
        { newline = "" })
    end
    local old_paks = path.join(base, "Windows/OpenKoikatsu/Content/Paks")
    if path.is_dir(old_paks) then
      for _, f in ipairs(path.iterdir(old_paks)) do if path.is_file(f) then path.remove(f) end end
    end
    local uat = proc.run({ win(path.join(engine, "Engine/Build/BatchFiles/RunUAT.bat")), "BuildCookRun",
      "-project=" .. win(path.join(host_dir, "OpenKoikatsu.uproject")), "-nop4", "-nocompile", "-nocompileeditor", "-skipbuild",
      "-skipcook", "-stage", "-pak", "-platform=Win64", "-clientconfig=Development", "-stagingdirectory=" .. win(base), "-MaxParallelActions=8" },
      { stdout_file = path.join(logs, "stage-base.log"), merge = true })
    if not uat.ok then error("base staging failed: " .. win(path.join(logs, "stage-base.log")), 0) end
    if #path.glob(path.join(base, "Windows/OpenKoikatsu/Content/Paks"), "*.pak") == 0 then error("base staging produced no pak", 0) end
  end
  step("stage " .. a.tag)
  local staged = proc.lua(path.join(root, "Tools/stage_interaction_runtime.lua"), { "--host-path", host_path,
    "--destination", "Saved/StreetSocial/Build/" .. a.tag .. ".stage", "--base-dir", a.base_dir },
    { stdout_file = path.join(logs, "stage.log"), merge = true })
  if not staged.ok then error("stage failed: " .. win(path.join(logs, "stage.log")), 0) end
  if not a.skip_patch then
    -- The stage's own runtime patch, made by the same editor build as its base (Tools/street_stage.lua own_patch: the
    -- launchers mount it instead of Launch/runtime.json's shared patch, whose global shader map would override the base's).
    step("runtime patch -> " .. a.tag .. ".stage/Patch")
    local patch = proc.lua(path.join(root, "Tools/rebuild_street_social_patch.lua"), { "--engine", engine,
      "--output", path.join(root, "Saved/StreetSocial/Build/" .. a.tag .. ".stage/Patch"), a.stereo and "--stereo" or nil },
      { stdout_file = path.join(logs, "patch.log"), merge = true })
    if not patch.ok then error("runtime patch failed: " .. win(path.join(logs, "patch.log")), 0) end
  end
  step("done")
  io.write(win(path.join(root, "Saved/StreetSocial/Build/" .. a.tag .. ".stage/Windows/OpenKoikatsu/Binaries/Win64/OpenKoikatsu.exe")), "\n")
end

ok.main(main)
