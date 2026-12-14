-- Shoots one card with ok.ShotPreview (3d / face / face_side into --out) and **always puts the reader's game
-- directory back**, which is the point of this script.
--
--   Tools\lua\lua.exe Tools\shoot_card_face.lua --card <card.png> --out <dir> [--game-root <path>]
--                                               [--env NAME=VALUE ...] [--timeout <seconds>]
--
-- Why it exists: shooting a KK card needs the reader's game directory pointed at a KK install, and that directory is
-- a **product setting** (`Saved/Config/WindowsEditor/GameUserSettings.ini`, `[OKGameRoot] Root=`) -- a measurement may
-- not leave one changed (Docs/MEASUREMENT_RULES.md). Written as a step at the end of a run, the restore is only as
-- reliable as the run: the two sessions handed this work on 2026-12-14 both said the same thing -- the likely end of
-- their turn was "interrupted half way", and then the next person to open the reader silently gets someone else's
-- game directory. So the restore here does not depend on reaching the end:
--   * the old value is written to a sidecar (`Saved/Tests/.gameroot_restore.json`) BEFORE the ini is changed;
--   * the run is wrapped in pcall, and the restore runs whether it returned or failed;
--   * and every start first checks for a sidecar left by an interrupted run and puts THAT back before doing anything.
-- So a killed run is repaired by the next run (or by running this with --restore-only and nothing else).
--
-- `--env` is passed to the reader; OK_SHOT_CARD / OK_SHOT_OUTPUT_DIR are set from --card / --out.
local ok = require "ok"
local json, path, proc, time = ok.json, ok.path, ok.proc, ok.time

local root = path.abs(path.join(path.parent(path.abs(arg[0])), ".."))
local ini = path.join(root, "Saved/Config/WindowsEditor/GameUserSettings.ini")
local sidecar = path.join(root, "Saved/Tests/.gameroot_restore.json")
local function say(s) io.write(s, "\n"); io.flush() end

local p = ok.args.parser("Shoot one card's three views, always putting the reader's game directory back")
p:opt("--card", { help = "the card to open" })
p:opt("--out", { help = "where the shots go (OK_SHOT_OUTPUT_DIR)" })
p:opt("--game-root", { help = "the game directory to point the reader at for this run" })
p:opt("--env", { multiple = true, help = "NAME=VALUE for the reader, repeatable" })
p:opt("--timeout", { type = "int", default = 900 })
p:flag("--restore-only", { help = "only put back a game directory an interrupted run left behind" })
local a = p:parse(arg)

-- The ini is read and written as bytes: it is the reader's own file and nothing here may reformat it.
local function read_root()
  if not path.exists(ini) then return nil end
  return (path.read_text(ini):match("%[OKGameRoot%][^%[]-Root=([^\r\n]*)"))
end
local function write_root(value)
  local text = path.read_text(ini)
  local out = text:gsub("(%[OKGameRoot%][^%[]-Root=)([^\r\n]*)", "%1" .. value:gsub("%%", "%%%%"), 1)
  path.write_text(ini, out)
end

-- A sidecar from an interrupted run: put it back before anything else, and say so (silence here would hide exactly
-- the state this script exists to prevent).
if path.exists(sidecar) then
  local left = json.decode(path.read_text(sidecar))
  if left and left.root and path.exists(ini) then
    write_root(left.root)
    say(("game directory put back after an interrupted run: Root=%s"):format(left.root))
  end
  path.remove(sidecar)
end
if a.restore_only then return end
if not a.card or not a.out then error("usage: --card <card.png> --out <dir> [--game-root <path>]", 0) end

local original = read_root()
local want = a.game_root
if want and original and want ~= original then
  path.mkdir(path.parent(sidecar), true)
  path.write_text(sidecar, json.encode({ root = original, set = want, at = time.now_local() }))
  write_root(want)
  say(("game directory -> %s (was %s; it goes back whatever happens)"):format(want, original))
end

local env = { OK_SHOT_CARD = path.abs(a.card), OK_SHOT_OUTPUT_DIR = path.abs(a.out) }
if want then env.OK_GAME_ROOT = want end
for _, pair in ipairs(a.env or {}) do
  local k, v = pair:match("^([^=]+)=(.*)$")
  if not k then error("--env wants NAME=VALUE, got " .. pair, 0) end
  env[k] = v
end
path.mkdir(path.abs(a.out), true)

local shot = { ok = false, err = nil }
local done = pcall(function()
  local run = proc.run({ path.join(root, "Tools/lua/lua.exe"), path.join(root, "Tools/run_card_reader_development.lua"),
    "--", "-ExecCmds=ok.ShotPreview" }, { cwd = root, env = env, capture = true, merge = true })
  io.write(run.stdout or "")
  local pid = tonumber((run.stdout or ""):match("PID=(%d+)"))
  if not pid then shot.err = "the launcher printed no PID"; return end
  say("waiting for the reader to shoot and quit (pid " .. pid .. ")")
  local deadline = os.time() + (a.timeout or 900)
  while os.time() < deadline do
    local alive = proc.run({ "tasklist", "/FI", "PID eq " .. pid, "/NH" }, { capture = true, merge = true })
    if not (alive.stdout or ""):match(tostring(pid)) then shot.ok = true; break end
    time.sleep(5)
  end
  if not shot.ok then shot.err = "the reader did not quit within the timeout; it is still running (pid " .. pid .. ")" end
end)

-- The restore, whether the run returned, failed or the reader hung.
if path.exists(sidecar) then
  local left = json.decode(path.read_text(sidecar))
  if left and left.root then write_root(left.root); say(("game directory back to %s"):format(left.root)) end
  path.remove(sidecar)
end
if not done or not shot.ok then error("shot failed: " .. tostring(shot.err or "see the output above"), 0) end
say("shots in " .. path.abs(a.out))
