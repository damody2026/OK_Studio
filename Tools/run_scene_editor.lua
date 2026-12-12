-- OK Studio scene editor on its own (SceneEditor.cmd): UnrealEditor -game on an empty map with AOKStudioGameMode,
-- so only the studio's panel and viewer show (no card reader / gallery UI).
--
--   Tools\lua\lua.exe Tools\run_scene_editor.lua [SCENE | -Scene SCENE] [-WindowWidth N] [-WindowHeight N]
--     [-Engine ROOT] [-NoBuild] [-Packaged] [-DryRun] [-- UNREAL_ARGS...]
--
-- -Packaged: run the newest stage's **game** executable even when this checkout has an editor. Without it the
-- choice is unchanged (the stage only runs when there is no project or no editor). It is for the one thing the
-- editor cannot show: a game target has `WITH_EDITOR` false, so every `#if WITH_EDITOR` branch is gone and the
-- code the players run is the code that runs here. That class of bug ("green in the editor, broken in the
-- package") had nowhere to be reproduced before this flag: a package carries no game, so its Studio item
-- catalogue is always empty (`street_stage.lua:176` always adds -NoGameRoot when PACKAGE.json is there), while
-- this checkout always picked the editor. See Docs/MEASUREMENT_RULES.md
-- 「一個臂要先問它的 venue 存在不存在」 and Docs/ALPHACOMPOSITE_RECIPE_AUDIT_20261213.md (2026-12-13).
-- SCENE: an .okscene, an OK scene card (PNG) or a KStudio scene PNG to open (none: a new scene). Option names are
-- case-insensitive and may also be written --window-width, ... ; -Name:value works too.
-- STORY: a galgame story (.okstory.json, Docs/GALGAME_DIALOGUE_PLAN.md) played on the studio; the editor closes with it.
-- -StorySelfTest clicks through it with a screenshot per line (Saved/Story/SelfTest/<time>/report.json) and exits.
--
-- Like the card reader, the editor build must match the shared engine (Tools/ok_editor_modules.lua): when another
-- checkout rebuilt the engine, OpenKoikatsuEditor is rebuilt here first unless -NoBuild is given.
local ok = require "ok"
local json, path, proc = ok.json, ok.path, ok.proc
local editor = require "ok_editor_modules"
local street_stage = require "street_stage"

local SWITCHES = { nobuild = true, dryrun = true, storyselftest = true, packaged = true }
local VALUES = { scene = true, story = true, windowwidth = true, windowheight = true, engine = true }

local function parse(argv)
  local o, i = {}, 1
  o.passthrough = {}
  while i <= #argv do
    local raw = argv[i]
    if raw == "--" then table.move(argv, i + 1, #argv, 1, o.passthrough); break end
    local name, inline = raw:match("^%-%-?([%w%-]+):(.*)$")
    if not name then name = raw:match("^%-%-?([%w%-]+)$") end
    if not name then
      -- A bare argument is the scene (drag a file onto SceneEditor.cmd).
      if o.scene then error("unexpected argument: " .. raw, 0) end
      o.scene = raw
    else
      local key = name:gsub("%-", ""):lower()
      if SWITCHES[key] then o[key] = true
      elseif VALUES[key] then
        local v = inline
        if v == nil then i = i + 1; v = argv[i] end
        if v == nil then error("missing value for " .. raw, 0) end
        o[key] = v
      else error("unknown option: " .. raw, 0) end
    end
    i = i + 1
  end
  return o
end

local function size(o, key, default, lo, hi)
  local v = o[key] and tonumber(o[key]) or default
  if not v or v ~= math.floor(v) or v < lo or v > hi then error(("%s must be an integer %d..%d"):format(key, lo, hi), 0) end
  return v
end

-- Newest usable stage game, street or Studio-only (Tools/street_stage.lua; the same rules as StreetSocial.cmd).
local function newest_stage(root)
  local exe, _, name, how = street_stage.newest(root, nil, "any")
  if exe then io.write(("Stage: %s (newest; %s)\n"):format(name, how)) end
  return exe
end

local function main()
  local o = parse(arg)
  local root = ok.root
  local engine = o.engine and path.abs(o.engine) or ok.find_engine_root()
  local width = size(o, "windowwidth", 1600, 640, 7680)
  local height = size(o, "windowheight", 900, 480, 4320)
  local scene = o.scene
  if scene then
    scene = path.abs(scene)
    if not path.is_file(scene) then error("Scene file does not exist: " .. scene, 0) end
  end
  local story = o.story and path.abs(o.story)
  if story and not path.is_file(story) then error("Story file does not exist: " .. story, 0) end

  -- A package (Tools/package_street_social.lua) has no project or engine: the studio runs in the packaged game
  -- (the newest Saved/StreetSocial/Build/*.stage, OKStudio is in it and /Engine/Maps/Entry is cooked).
  local project = path.join(root, "OpenKoikatsu.uproject")
  -- No engine on this machine (a package on a player's computer): there is no editor, the stage runs.
  local editor_exe = engine and path.join(engine, "Engine/Binaries/Win64/UnrealEditor.exe") or ""
  -- -Packaged asks for the stage's game executable even when the editor is right here: that is the only way to see
  -- what a `#if WITH_EDITOR` branch hides from us (the editor can never show it). Nothing else changes: without the
  -- flag this is the same condition as before.
  local stage_exe = (o.packaged or not path.is_file(project) or not path.is_file(editor_exe)) and newest_stage(root) or nil
  if o.packaged and not stage_exe then
    error("-Packaged needs a staged game in Saved/StreetSocial/Build/*.stage (none usable was found); "
      .. "build one with Tools/rebuild_street_social_runtime.lua", 0)
  end
  if not stage_exe then editor.ensure(root, engine, { build = not o.nobuild and not o.dryrun }) end

  -- The story director (Tools/ok-story): built here when cargo is there (a no-op when up to date); the editor loads a copy
  -- so cargo can rebuild while it runs, and OKStory.Reload swaps the new build in.
  local env = {}
  if story then
    local crate = path.join(root, "Tools/ok-story")
    local source = path.join(crate, "target/release/ok_story.dll")
    local copy = path.join(root, "Saved/Story/Build/ok_story.dll")
    if not o.nobuild and not o.dryrun and proc.which("cargo") then
      local r = proc.run({ "cargo", "build", "--release", "--quiet" }, { cwd = crate, capture = true })
      if not r.ok then io.write("Story director build failed; using the previous build if there is one\n") end
    end
    if not path.is_file(source) then error("ok_story.dll not built (cargo build --release in Tools/ok-story): " .. source, 0) end
    if not o.dryrun then
      path.mkdir(path.parent(copy), true)
      local copied, err = pcall(path.copy, source, copy)
      if not copied then io.write("Story director DLL in use, keeping the previous copy: ", tostring(err), "\n") end
    end
    env.OK_STORY_DLL = (copy:gsub("/", "\\"))
    -- Lines spoken by ok-tts go to this checkout's server when it runs one (local-instance.json voice), else the
    -- default 127.0.0.1:47860.
    local okp, ports = pcall(function() return require("ok_instance").ports() end)
    if okp and ports and ports.voice and ports.tts then env.OK_TTS_ENDPOINT = "http://127.0.0.1:" .. ports.tts end
  end

  local exe = stage_exe or editor_exe
  for _, f in ipairs(stage_exe and { exe } or { project, exe }) do
    if not path.is_file(f) then error("Missing launch dependency: " .. f, 0) end
  end

  local log_root = path.join(root, "Saved/Logs/SceneEditor")
  local tag = os.date("%Y%m%d-%H%M%S") .. ("-%08x"):format(math.random(0, 0x7fffffff))
  local log = path.join(log_root, tag .. ".log")
  -- Explicit map and game mode: the project's default game mode is the card reader's.
  local map = "/Engine/Maps/Entry?game=/Script/OKStudio.OKStudioGameMode"
  local args = stage_exe and { exe, map, "-D3D12", "-SM6" } or { exe, project, map, "-game" }
  for _, a in ipairs({ "-windowed", "-ResX=" .. width, "-ResY=" .. height, "-NoSplash", "-nop4", "-abslog=" .. (stage_exe and street_stage.ue_path(stage_exe, log) or log) }) do
    args[#args + 1] = a
  end
  if stage_exe then
    -- Like StreetSocial.cmd: the stage's Content links to this folder's resources, the runtime patch is mounted, and
    -- the cooked game reads the shared resources by absolute path.
    local extra, extra_env = street_stage.packaged_launch(root, stage_exe)
    for _, x in ipairs(extra) do args[#args + 1] = x end
    for k, v in pairs(extra_env) do env[k] = v end
  end
  if scene then args[#args + 1] = "-OKScene=" .. scene end
  if story then args[#args + 1] = "-OKStory=" .. story end
  if story and o.storyselftest then args[#args + 1] = "-OKStorySelfTest" end
  for _, a in ipairs(o.passthrough) do args[#args + 1] = a end
  local receipt = json.object({ { "project", project }, { "executable", exe }, { "arguments", json.array({ table.unpack(args, 2) }) },
    { "scene", scene or "" }, { "story", story or "" }, { "log", log } })
  if o.dryrun then io.write(json.encode(receipt, { indent = 2, ensure_ascii = false }), "\n"); return end

  path.mkdir(log_root, true)
  local okv, pid = pcall(proc.spawn, args, { cwd = root, env = env })
  if not okv then error(pid, 0) end
  receipt.pid = pid
  require("ok_instance").record_launch(pid, root)
  path.write_text(path.join(log_root, tag .. ".json"), json.encode(receipt, { indent = 2, ensure_ascii = false }))
  io.write("Scene editor started. PID=", tostring(pid), "\nLog: ", log, "\n")
end

ok.main(main)
