-- Builds Tools/GamePoseProbe/OpenKoikatsu.KKCardShot.dll (BepInEx 5 plugin, KKCardShot.cs only) against a KK
-- (Koikatsu 1, Unity 5.6) install's CharaStudio_Data/Managed and BepInEx core. Probe.cs is KKS-only (Unity 2019 APIs).
--   Tools\lua\lua.exe Tools\GamePoseProbe\build_kk.lua --game <KK install>
local ok = require "ok"
local path = ok.path

local function win(p) return (tostring(p):gsub("/", "\\")) end

local function main()
  local p = ok.args.parser("Build the KK card shot plugin")
  p:opt("--game", { required = true, help = "KK install (folder with CharaStudio.exe and BepInEx)" })
  local a = p:parse(arg)
  local game = a.game
  if not path.is_file(game .. "/CharaStudio.exe") then p:fail("--game: no CharaStudio.exe in " .. game) end
  local managed = game .. "/CharaStudio_Data/Managed"
  local here = ok.script_dir
  -- KK's Mono runs the .NET 3.5 profile: compiled against .NET 4's mscorlib the plugin loads, then CharaStudio dies in
  -- mono.dll (access violation 0xc0000005, ~10 s after start, 2026-12-03). /nostdlib and the game's own corlib.
  local args = { "C:/Windows/Microsoft.NET/Framework64/v4.0.30319/csc.exe", "/nologo", "/target:library", "/nostdlib+", "/noconfig",
    "/out:" .. win(path.join(here, "OpenKoikatsu.KKCardShot.dll")) }
  for _, name in ipairs({ "mscorlib.dll", "System.dll", "System.Core.dll", "UnityEngine.dll", "Assembly-CSharp.dll", "Assembly-CSharp-firstpass.dll" }) do
    args[#args + 1] = "/reference:" .. win(path.join(managed, name))
  end
  args[#args + 1] = "/reference:" .. win(game .. "/BepInEx/core/BepInEx.dll")
  args[#args + 1] = win(path.join(here, "KKCardShot.cs"))
  local res = ok.proc.run(args)
  if res.error then error("cannot run csc.exe: " .. tostring(res.error), 0) end
  if res.code ~= 0 then os.exit(res.code) end
  print("built " .. path.join(here, "OpenKoikatsu.KKCardShot.dll"))
end

ok.main(main)
