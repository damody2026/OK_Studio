-- KK (Koikatsu 1) CharaStudio shots of several cards in one instance (KKCardShot.cs): installs
-- OpenKoikatsu.KKCardShot.dll into the KK install's BepInEx/plugins for the run only (moved back afterwards as
-- OpenKoikatsu.KKCardShot.<tag>.last-run.dll), starts CharaStudio once and waits until every card is written.
--   Tools\lua\lua.exe Tools\GamePoseProbe\run_kk_card_shot.lua --game <KK install> --tag <tag> --cards <card.png>... [--minutes N]
-- Cards are full paths. Per card i in Saved/Tests/<tag>/: Card<i>.parts.tsv, .shots.tsv, .shot-<view>[.graded].png,
-- or Card<i>.error.txt. Build first: Tools\GamePoseProbe\build_kk.lua --game <KK install>
local ok = require "ok"
local path, fs = ok.path, ok.fs

local function win(p) return (tostring(p):gsub("/", "\\")) end

local function running(exe)
  for _, p in ipairs(ok.kit.call({ "proc-list", path.name(exe) }) or {}) do
    if type(p.path) == "string" and p.path:gsub("/", "\\"):lower() == exe:gsub("/", "\\"):lower() then return true end
  end
  return false
end

-- Byte-for-byte snapshot of a folder (relative path -> bytes), and the list of what differs between two of them.
local function snapshot(root)
  local t = {}
  local function walk(dir, rel)
    for _, name in ipairs(path.list(dir)) do
      local full, r = path.join(dir, name), rel == "" and name or (rel .. "/" .. name)
      if path.is_dir(full) then walk(full, r) else t[r] = path.read_bytes and path.read_bytes(full) or path.read_text(full) end
    end
  end
  if path.is_dir(root) then walk(root, "") end
  return t
end

local function differ(before, after)
  local nb, changed = 0, {}
  for r, data in pairs(before) do nb = nb + 1; if after[r] == nil then changed[#changed + 1] = "removed " .. r elseif after[r] ~= data then changed[#changed + 1] = "changed " .. r end end
  for r in pairs(after) do if before[r] == nil then changed[#changed + 1] = "added " .. r end end
  table.sort(changed)
  return nb, changed
end

-- Copies a snapshot (relative path -> bytes) into <backup> file by file and compares the copy back to the snapshot;
-- errors when the copy is not byte-identical (or holds anything extra), so a run never starts without a real backup.
local function backup_config(snap, backup)
  if path.exists(backup) then error("backup folder already exists: " .. backup, 0) end
  for rel, data in pairs(snap) do
    local dst = path.join(backup, rel)
    path.mkdir(path.parent(dst))
    local fh = assert(io.open(dst, "wb")); fh:write(data); fh:close()
  end
  local n, bad = differ(snap, snapshot(backup))
  print(("config backup: %d files -> %s, %d differ"):format(n, backup, #bad))
  for i = 1, math.min(#bad, 10) do print("  " .. bad[i]) end
  if n == 0 or #bad > 0 then error("config backup is not byte-identical (or empty); not starting the game", 0) end
end

-- --selftest-backup <dir> <backup>: the backup on a folder that is not the game's (give a copy). Backs it up (must
-- report 0 differ), then flips one byte of one file in the backup: the same compare must now name exactly that file.
local function selftest_backup(dir, backup)
  local snap = snapshot(dir)
  backup_config(snap, backup)
  local victim
  for r in pairs(snap) do if #snap[r] > 0 and (not victim or r < victim) then victim = r end end
  local full = path.join(backup, victim)
  local data = snap[victim]
  local at = (#data + 1) // 2
  local fh = assert(io.open(full, "wb")); fh:write(data:sub(1, at - 1) .. string.char(data:byte(at) ~ 1) .. data:sub(at + 1)); fh:close()
  local _, changed = differ(snap, snapshot(backup))
  print(("selftest poisoned backup: %d differ"):format(#changed))
  for _, c in ipairs(changed) do print("  " .. c) end
  if #changed == 1 and changed[1] == "changed " .. victim then print("selftest PASS") else print("selftest FAIL"); os.exit(1) end
end

-- --selftest-watch <dir>: the reverse test of the BepInEx compare, on a folder that is not the game's (give a copy).
-- Flips one byte of one file and adds one file; the compare must name exactly those two. Then puts both back and
-- the compare must say 0.
local function selftest_watch(dir)
  local before = snapshot(dir)
  local victim
  for r in pairs(before) do if #before[r] > 0 and (not victim or r < victim) then victim = r end end
  if not victim then error("selftest: no non-empty file under " .. dir, 0) end
  local full, extra = path.join(dir, victim), path.join(dir, "ok_selftest_added.tmp")
  local data = before[victim]
  local at = (#data + 1) // 2
  local flipped = data:sub(1, at - 1) .. string.char(data:byte(at) ~ 1) .. data:sub(at + 1)
  local fh = assert(io.open(full, "wb")); fh:write(flipped); fh:close()
  fh = assert(io.open(extra, "wb")); fh:write("x"); fh:close()
  local nb, changed = differ(before, snapshot(dir))
  print(("selftest poisoned: %d files before, %d differ"):format(nb, #changed))
  for _, c in ipairs(changed) do print("  " .. c) end
  local want = { "added ok_selftest_added.tmp", "changed " .. victim }
  table.sort(want)
  local hit = #changed == 2 and changed[1] == want[1] and changed[2] == want[2]
  fh = assert(io.open(full, "wb")); fh:write(data); fh:close()
  os.remove(extra)
  local nb2, changed2 = differ(before, snapshot(dir))
  print(("selftest restored: %d files before, %d differ"):format(nb2, #changed2))
  if hit and #changed2 == 0 then print("selftest PASS") else print("selftest FAIL"); os.exit(1) end
end

local function main()
  if arg[1] == "--selftest-watch" then return selftest_watch(assert(arg[2], "--selftest-watch <dir>")) end
  if arg[1] == "--selftest-backup" then return selftest_backup(assert(arg[2], "--selftest-backup <dir> <backup>"), assert(arg[3], "--selftest-backup <dir> <backup>")) end
  local p = ok.args.parser("KK card shots in one CharaStudio instance")
  p:opt("--game", { required = true })
  p:opt("--cards", { nargs = "+", default = {} })
  p:opt("--card-dir", { help = "every *.png in this folder, sorted by name (instead of --cards)" })
  p:opt("--tag", { required = true })
  p:opt("--minutes", { type = "int", default = 20 })
  p:flag("--tex-info", { help = "also write Card<i>.texinfo.tsv: colorSpace, the body's texture objects (type, id, RenderTexture sRGB, format) and whether _NormalMap and _NormalMapForMatCap are one object" })
  p:flag("--face-create", { help = "also write Card<i>.facecreate.tsv: the face compose's _Color/_Color2 (GetColor and GetVector), the card's skin colours, and _ColorMask / texMain dumped (live, or reloaded through the same list keys when the build released them)" })
  p:flag("--bones", { help = "also write Card<i>.bones.tsv: world / local position and scale of the arm chain and a few landmarks" })
  p:opt("--mesh-dump", { help = "comma-separated renderer names: write Card<i>.mesh-<name>.tsv, every vertex of that renderer's sharedMesh (position, normal, tangent; ERROR_LOG 264-60); for a skinned renderer also blendshapes-<name>.tsv (live weights) and bakedmesh-<name>.tsv (BakeMesh, same rows; 264-228)" })
  p:flag("--ladder", { help = "eight unlit patches (linear 0..7/8) along the top 10% of every shot, to read the output path level by level (ERROR_LOG 264-54)" })
  p:flag("--render-matrix", { help = "also write Card<i>.rmatrix.tsv: renderer / transform / rootBone localToWorldMatrix of every KKUTS renderer, and how far each 3x3 is from symmetric (asym)" })
  p:flag("--maker-limbs", { help = "CharaStudio with the maker's limb corrections on (enableCorrectArmSize/HandSize = true): a synthetic reference for the card reader's clip=\"\" (Maker) state" })
  p:opt("--eye-target", { help = "ChaControl.ChangeLookEyesTarget(n, a target 50 m straight ahead at eye height, defaults) before the blink switch-off (264-241)" })
  p:opt("--eye-only", { help = "apply --eye-ptn / --eye-target only to the card whose output ends with this (e.g. Card02), so one run can shoot the same card twice (264-241)" })
  p:opt("--eye-ptn", { help = "ChaControl.ChangeLookEyesPtn(n) before the blink switch-off (264-240); blink.tsv says whether it was called" })
  p:flag("--gaze-level", { help = "point the eye-look target straight ahead of n_eyebase at eye height (a new GameObject put into EyeLookController/EyeLookCalc Transform fields; the camera is not moved), 264-240" })
  p:opt("--comp-dump", { help = "comma-separated substrings of component type names (e.g. FaceBlendShape,EyeLook): Card<i>.comp.tsv, every simple-typed field and every zero-argument float Get* method of each matching component, read with blink.tsv's after_wait_1s (264-239)" })
  p:opt("--blink-delay", { help = "seconds to let the blink run before the probe switches it off (264-231: is the live eye weight the blink ramp frozen at the switch-off?); Card<i>.blink.tsv has cf_O_face's eye weights at the switch-off and 1 s later" })
  p:flag("--no-expression", { help = "turn Studio's ExpressionBone off after the load (the maker never adds one)" })
  p:flag("--sh", { help = "also write Card<i>.sh.tsv: RenderSettings.ambientProbe and the SH interpolated at o_body_a (raw coefficients, and unity_SHA*/SHB*/SHC packed from them)" })
p:flag("--coord-swap", { help = "after the load, change the outfit once (ChangeCoordinateTypeAndReload to 1) and write Card<i>.coordswap.tsv: the saved outfit index, sex, exType, the card's shapeValueBody[0], cf_n_height's local scale before and after" })
p:flag("--eyebone", { help = "also turn on EyeBoneProbe.cs (OK_KK_EYEBONE=1): eye bone local transforms at frames 1..300 after the first character appears, lines prefixed okeyebone in BepInEx/LogOutput.log; it samples the FIRST character only, so give one card per run" })
p:flag("--lut-dump", { help = "also write Card<i>.lut.png: the display grade's LUT texture (AmplifyColorEffect.LutTexture) raw, with its name, size, format and the effect's settings in shots.tsv" })
p:flag("--shadow-ab", { help = "also shoot head and torso with the character light's shadows off (Card<i>.shot-<view>.noshadow.png) and list the renderers' layers in shots.tsv" })
  p:flag("--maker", { help = "Koikatu.exe instead of CharaStudio: the title's male maker, then each (male) card loaded with the maker's own load; writes <list>.maker.log, <first>.maker_default.sh.tsv / .uncensor.tsv and per card .parts.tsv, .sh.tsv, .uncensor.tsv (no shots)" })
  p:flag("--tex-info-face", { help = "with --tex-info: the same lines for the face renderer (rendFace) in Card<i>.texinfo_face.tsv, its dumps as Card<i>.face.tex*.png" })
  p:opt("--tex-renderers", { help = "with --tex-info: comma-separated renderer GameObject names (e.g. cf_O_mayuge,cf_O_eyeline): the same lines per renderer in Card<i>.texinfo_<name>.tsv, dumps as Card<i>.<name>.tex*.png" })
  p:opt("--dump-props", { help = "with --tex-info: comma-separated texture properties dumped as PNG after the fixed ones, each with a dumpstats line (per-channel min/max/mean), e.g. _NormalMapDetail" })
  p:opt("--tex-props", { help = "with --tex-info: comma-separated texture properties for the tex lines instead of the fixed seven (e.g. a recipe's whole slot table)" })
  p:opt("--uniforms", { help = "with --tex-info: comma-separated uniform names; one line each with the material value (or the shader global, marked src=global), plus the material's keywords, the quality shadow setting and every light's shadows" })
  p:opt("--scale", { help = "1..4: every shot at that many times the pixels, same framing (KKCardShot OK_KK_SCALE, 264-118)" })
  p:opt("--also-scale", { help = "1..4: in --hide-ab, each no-shadow arm also shot at that many times the 1x pixels in the same run (KKCardShot OK_KK_ALSO_SCALE, 264-124)" })
  p:opt("--hide-ab", { help = "comma-separated renderer names, '|' between arms: shot-<view>.hide0.png (nothing hidden, same pass) and .hide.png/.hide2.png... per arm, view from --ab-view (264-228), plus each renderer's shader, pass count, OUTLINE enabled and keywords (264-98)" })
  p:opt("--global-ab", { help = "label:global=value[;..]: the torso view again with that shader global set (float, or x,y,z,w for a vector), shot-torso.<label>.png (264-96)" })
  p:opt("--ab-view", { help = "with --global-ab / --mat-ab / --hide-ab: the view the arms re-shoot (full, head, torso, back; default torso), shot-<view>.<label>.png" })
  p:opt("--mat-ab", { help = "label:renderer:index:property=value[;..]: the torso view again with that material's own property set (Color for x,y,z,w, float otherwise) on renderer.materials[index], shot-torso.<label>.png; read back, then restored" })
  p:opt("--mat-floats", { help = "comma-separated float properties (c:<name> for a colour, 264-234): Card<i>.matfloats.tsv lists them for every material of the character (absent = the shader has no such property)" })
  p:opt("--yaw", { help = "comma-separated degrees: full-y<deg> and torso-y<deg> views with the camera turned about the vertical (the Studio light stays put)" })
  p:flag("--kks", { help = "with --maker: a KKS install's KoikatsuSunshine.exe and OpenKoikatsu.KKSCardShot.dll (build_kk.lua --kks)" })
  local a = p:parse(arg)
  if a.kks and not a.maker then p:fail("--kks only with --maker") end
  if a.card_dir then
    local found = {}
    for _, name in ipairs(path.list(a.card_dir)) do
      if name:lower():match("%.png$") then found[#found + 1] = path.join(a.card_dir, name) end
    end
    table.sort(found)
    a.cards = found
  end
  if #a.cards == 0 then p:fail("no cards: give --cards or --card-dir") end
  if not a.tag:match("^[A-Za-z0-9_%-]+$") then p:fail("--tag: expected ^[A-Za-z0-9_-]+$") end
  local here = win(ok.script_dir)
  local game = win(path.abs(a.game))
  local exe = game .. (a.kks and "\\KoikatsuSunshine.exe" or a.maker and "\\Koikatu.exe" or "\\CharaStudio.exe")
  local dllname = a.kks and "OpenKoikatsu.KKSCardShot" or "OpenKoikatsu.KKCardShot"
  local dll = here .. "\\" .. dllname .. ".dll"
  if not path.is_file(dll) then error("build first: Tools\\GamePoseProbe\\build_kk.lua --game " .. a.game, 0) end
  local installed = game .. "\\BepInEx\\plugins\\" .. dllname .. ".dll"
  if path.exists(installed) then error("Probe already installed; account for its owner: " .. installed, 0) end
  if running(exe) then error("Existing KK CharaStudio must keep its own plugins", 0) end
  local output = win(ok.root) .. "\\Saved\\Tests\\" .. a.tag
  if path.exists(output) then error("Use a new tag to keep prior shots: " .. output, 0) end
  path.mkdir(output)
  local lines = {}
  for i, card in ipairs(a.cards) do
    if not path.is_file(card) then error("Missing card: " .. card, 0) end
    lines[#lines + 1] = win(path.abs(card)) .. "\t" .. output .. "\\Card" .. string.format("%02d", i)
  end
  local list = output .. "\\cards.tsv"
  path.write_text(list, table.concat(lines, "\n") .. "\n")
  -- Only this run's switch reaches the plugin.
  local res = ok.proc.run({ "cmd.exe", "/D", "/C", "set", "OK_" }, { capture = true })
  for line in (res.stdout or ""):gmatch("[^\n]+") do
    local name = line:match("^([^=]+)=")
    if name and name:sub(1, 3):upper() == "OK_" then fs.setenv(name, nil) end
  end
  fs.setenv("OK_KK_SHOT_LIST", list)
  -- --tex-info: Card<i>.texinfo.tsv, the body material's textures as the sampler sees them (KKCardShot.cs WriteTexInfo).
  if a.tex_info then fs.setenv("OK_KK_TEX_INFO", "1") end
  if a.tex_info_face then
    if not a.tex_info then p:fail("--tex-info-face only with --tex-info") end
    fs.setenv("OK_KK_TEXINFO_FACE", "1")
  end
  if a.dump_props then
    if not a.tex_info then p:fail("--dump-props only with --tex-info") end
    fs.setenv("OK_KK_DUMP_EXTRA", a.dump_props)
  end
  for _, o in ipairs({ { a.tex_props, "--tex-props", "OK_KK_TEX_PROPS" }, { a.uniforms, "--uniforms", "OK_KK_UNIFORMS" }, { a.tex_renderers, "--tex-renderers", "OK_KK_TEX_RENDERERS" } }) do
    if o[1] then
      if not a.tex_info then p:fail(o[2] .. " only with --tex-info") end
      fs.setenv(o[3], o[1])
    end
  end
  -- --bones: Card<i>.bones.tsv, the arm chain and landmarks' world positions (KKCardShot.cs WriteBones).
  if a.bones then fs.setenv("OK_KK_BONES", "1") end
  if a.render_matrix then fs.setenv("OK_KK_RENDER_MATRIX", "1") end
  if a.ladder then fs.setenv("OK_KK_LADDER", "1") end
  -- --yaw 35[,..]: full-y<deg> / torso-y<deg> views, the camera turned about the vertical (KKCardShot OK_KK_YAW).
  if a.yaw then fs.setenv("OK_KK_YAW", a.yaw) end
  if a.mesh_dump then fs.setenv("OK_KK_MESH_DUMP", a.mesh_dump) end
  -- --face-create: Card<i>.facecreate.tsv and .facecreate_ColorMask/texMain.png, the face compose's inputs.
  if a.face_create then fs.setenv("OK_KK_FACE_CREATE", "1") end
  -- --maker-limbs / --no-expression: each card writes Card<i>.flags.tsv with the flags it was actually read under.
  if a.maker_limbs then fs.setenv("OK_KK_MAKER_LIMBS", "1") end
  if a.no_expression then fs.setenv("OK_KK_NO_EXPRESSION", "1") end
if a.blink_delay then fs.setenv("OK_KK_BLINK_DELAY", a.blink_delay) end
if a.comp_dump then fs.setenv("OK_KK_COMP_DUMP", a.comp_dump) end
if a.gaze_level then fs.setenv("OK_KK_GAZE_LEVEL", "1") end
if a.eye_ptn then fs.setenv("OK_KK_EYE_PTN", a.eye_ptn) end
if a.eye_target then fs.setenv("OK_KK_EYE_TARGET", a.eye_target) end
if a.eye_only then fs.setenv("OK_KK_EYE_ONLY", a.eye_only) end
  if a.shadow_ab then fs.setenv("OK_KK_SHADOW_AB", "1") end
if a.lut_dump then fs.setenv("OK_KK_LUT_DUMP", "1") end
if a.eyebone then fs.setenv("OK_KK_EYEBONE", "1") end
if a.coord_swap then fs.setenv("OK_KK_COORD_SWAP", "1") end
if a.sh then fs.setenv("OK_KK_SH", "1") end
  if a.maker then fs.setenv("OK_KK_MAKER", "1") end
  if a.mat_floats then fs.setenv("OK_KK_MAT_FLOATS", a.mat_floats) end
  -- --global-ab lw0:_linewidthG=0;lw3:_linewidthG=0.9: shot-torso.<label>.png with one shader global set (KKCardShot OK_KK_GLOBAL_AB).
  if a.global_ab then fs.setenv("OK_KK_GLOBAL_AB", a.global_ab) end
  if a.mat_ab then fs.setenv("OK_KK_MAT_AB", a.mat_ab) end
if a.ab_view then fs.setenv("OK_KK_MAT_AB_VIEW", a.ab_view) end
  -- --hide-ab o_body_a: shot-torso.hide.png with those renderers off, plus renderer_pass lines (KKCardShot OK_KK_HIDE_AB).
  if a.hide_ab then fs.setenv("OK_KK_HIDE_AB", a.hide_ab) end
  if a.scale then fs.setenv("OK_KK_SCALE", a.scale) end
  if a.also_scale then fs.setenv("OK_KK_ALSO_SCALE", a.also_scale) end
  -- Starting KK rewrites BepInEx/config (every cfg, every start) and may touch plugins: both are read by other lines'
  -- measurements of this install (2026-12-04, cfgs rewritten at 09:23 with no copy to compare). Snapshot both before,
  -- compare byte for byte after, and write the result into the run's folder.
  local watched = { config = game .. "\\BepInEx\\config", plugins = game .. "\\BepInEx\\plugins" }
  local before = {}
  for k, dir in pairs(watched) do before[k] = snapshot(dir) end
  -- The snapshot above only lets the run say what changed; it cannot put anything back (2026-12-04: the first
  -- Koikatu.exe run added 4 and rewrote 11 cfgs and the old contents were gone). So config is also copied file by file
  -- into the run's folder before the game starts, and the copy is compared back to the snapshot: a backup that is not
  -- byte-identical stops the run before anything is launched. Restore by copying bepinex_config_backup over config.
  backup_config(before.config, output .. "\\bepinex_config_backup")
  local function compare_watched()
    local report = {}
    for k, dir in pairs(watched) do
      local nb, changed = differ(before[k], snapshot(dir))
      report[#report + 1] = ("%s: %d files before, %d differ"):format(k, nb, #changed)
      for _, c in ipairs(changed) do report[#report + 1] = "  " .. c end
    end
    path.write_text(output .. "\\bepinex_compare.txt", table.concat(report, "\n") .. "\n")
    for i = 1, math.min(#report, 30) do print(report[i]) end
    if #report > 30 then print(("... %d more lines in %s"):format(#report - 30, output .. "\\bepinex_compare.txt")) end
  end
  local owned
  path.copy(dll, installed)
  -- Which probe build made this run's pixels: a reading about the probe in one run can only carry over to another run
  -- with the same build (R51-1, 2026-12-09: no run before this kept its DLL's hash).
  do
    local fh = assert(io.open(dll, "rb")); local bytes = fh:read("a"); fh:close()
    local h = 2166136261
    for i = 1, #bytes do h = ((h ~ bytes:byte(i)) * 16777619) & 0xffffffff end
    path.write_text(output .. "\\probe_dll.txt", ("fnv1a32=%08x bytes=%d path=%s\n"):format(h, #bytes, dll))
    print(("probe dll fnv1a32=%08x bytes=%d"):format(h, #bytes))
  end
  local okv, err = xpcall(function()
    owned = ok.proc.popen('"' .. exe .. '"', { shell = false, cwd = game, hide = true, stdout = "NUL", stderr = "NUL" })
    print(("CharaStudio PID=%d cards=%d"):format(owned:pid(), #lines))
    local deadline = ok.time.time() + a.minutes * 60
    while not path.exists(list .. ".done") do
      if owned:poll() then error("CharaStudio exited before the shots finished", 0) end
      if ok.time.time() > deadline then error("KK card shot timeout", 0) end
      ok.time.sleep(2)
    end
    local code = owned:wait(30)
    if not code then owned:kill(); owned:wait(); print("Owned CharaStudio delayed quit stopped") end
    owned = nil
    -- The game's log is overwritten by the next start; Sideloader's per-card "Missing mod detected" lines are the
    -- original's own list of what it could not resolve.
    local log = game .. "\\output_log.txt"
    if path.exists(log) then path.copy(log, output .. "\\output_log.txt") end
    for i = 1, #lines do
      local prefix = output .. "\\Card" .. string.format("%02d", i)
      local status = path.exists(prefix .. ".error.txt") and ("error " .. path.read_text(prefix .. ".error.txt"):sub(1, 200))
        or path.exists(prefix .. ".shot-full.png") and "shot"
        or a.maker and path.exists(prefix .. ".uncensor.tsv") and "maker-read" or "noshot"
      print(("Card%02d %s %s"):format(i, path.name(a.cards[i]), status))
    end
  end, debug.traceback)
  if owned and not owned:poll() then owned:kill(); owned:wait() end
  if path.exists(installed) then
    local last = here .. "\\" .. dllname .. "." .. a.tag .. ".last-run.dll"
    if path.exists(last) then last = here .. "\\" .. dllname .. "." .. a.tag .. ".last-run." .. os.date("%Y%m%d%H%M%S") .. ".dll" end
    path.rename(installed, last)
  end
  compare_watched()
  if not okv then error(err, 0) end
end

ok.main(main)
