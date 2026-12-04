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

local function main()
  local p = ok.args.parser("KK card shots in one CharaStudio instance")
  p:opt("--game", { required = true })
  p:opt("--cards", { nargs = "+", default = {} })
  p:opt("--card-dir", { help = "every *.png in this folder, sorted by name (instead of --cards)" })
  p:opt("--tag", { required = true })
  p:opt("--minutes", { type = "int", default = 20 })
  p:flag("--tex-info", { help = "also write Card<i>.texinfo.tsv: colorSpace, the body's texture objects (type, id, RenderTexture sRGB, format) and whether _NormalMap and _NormalMapForMatCap are one object" })
  local a = p:parse(arg)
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
  local exe = game .. "\\CharaStudio.exe"
  local dll = here .. "\\OpenKoikatsu.KKCardShot.dll"
  if not path.is_file(dll) then error("build first: Tools\\GamePoseProbe\\build_kk.lua --game " .. a.game, 0) end
  local installed = game .. "\\BepInEx\\plugins\\OpenKoikatsu.KKCardShot.dll"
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
  local owned
  path.copy(dll, installed)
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
        or path.exists(prefix .. ".shot-full.png") and "shot" or "noshot"
      print(("Card%02d %s %s"):format(i, path.name(a.cards[i]), status))
    end
  end, debug.traceback)
  if owned and not owned:poll() then owned:kill(); owned:wait() end
  if path.exists(installed) then
    local last = here .. "\\OpenKoikatsu.KKCardShot." .. a.tag .. ".last-run.dll"
    if path.exists(last) then last = here .. "\\OpenKoikatsu.KKCardShot." .. a.tag .. ".last-run." .. os.date("%Y%m%d%H%M%S") .. ".dll" end
    path.rename(installed, last)
  end
  if not okv then error(err, 0) end
end

ok.main(main)
