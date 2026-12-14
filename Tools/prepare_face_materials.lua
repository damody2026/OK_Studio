-- Generates the face parents the StreetSocial scene loads beside the shared runtime parents, into every material root
-- named by Content/IndependentResources/StreetSocialData/Launch/materials.json (root, hg_root), so
-- Tools/rebuild_street_social_patch.lua cooks them with the other runtime parents:
--   M_OKTearLit (PrepareTearMaterial.cpp)      the lit tears (cf_O_namida_S/M/L)
--   M_OKPuddleMirror (PreparePuddleMaterial.cpp) the 1-on-1's puddles: wet floor glow + screen space reflections
--   <Parent>_Fg (PrepareForegroundMaterial.cpp) eyes / eyebrows drawn through the front hair (the card's foreground
--                                               setting, as Koikatsu's stencil does)
--   <Parent>_Flat (PrepareFlatFaceMaterial.cpp) the head parts with the face pressed flat along the view
--                                               (ok.FaceFlatten), as Wuthering Waves draws its toon faces
--   M_ForgeAlphaTranslucent_Depth (PrepareAlphaDepthMaterial.cpp) main_alpha's depth pass: the opaque texels of a
--                                               part that also has see-through ones, masked, writing depth (ZWrite On)
--
--   Tools\lua\lua.exe Tools\prepare_face_materials.lua
--
-- Uses the material bake host (Saved/Crowd/RuntimeMaterialBakeHost, laid out as Tools/prepare_runtime_shared_material.lua
-- does) and this checkout's engine (ok.engine_root()). Existing assets are kept.
local ok = require "ok"
local json, path, proc = ok.json, ok.path, ok.proc

local root = path.abs(path.join(path.dirname(path.abs(arg[0])), ".."))
local function say(s) io.write(s, "\n"); io.flush() end

local engine = ok.engine_root()
-- Every render style's root (root, hg_root): the scene loads its face parents from the root it draws with.
local materials = json.decode(path.read_text(path.join(root, "Content/IndependentResources/StreetSocialData/Launch/materials.json")))
local roots, todo = {}, {}
for _, r in ipairs({ materials.root, materials.hg_root }) do
  if r then
    table.insert(roots, r)
    for _, each in ipairs({ { name = "M_OKTearLit", flag = "-PrepareTearMaterial", what = "Tear" }, { name = "M_OKPuddleMirror", flag = "-PreparePuddleMaterial", what = "Puddle" } }) do
      local material = r .. "/" .. each.name
      local asset = path.join(root, "Content", material:sub(7) .. ".uasset")
      if path.exists(asset) then say("exists " .. asset) else table.insert(todo, { material = material, asset = asset, flag = each.flag, what = each.what }) end
    end
  end
end

-- The bake host: this checkout's tool and plugin sources (Content and Tools are junctions to the checkout).
local host = path.join(root, "Saved/Crowd/RuntimeMaterialBakeHost")
path.mkdir(host, true)
for _, part in ipairs({ "Source", "Config" }) do path.copytree(path.join(root, "Tools/GpuPoseAudit", part), path.join(host, part)) end
-- The tool's plugins and, through their .uplugin, every project plugin they need (KKRuntimePose -> OKPhysXSecondary
-- -> KawaiiPhysics); engine plugins are the engine's.
local plugins, seen = {}, {}
local function want(name)
  if seen[name] or not path.exists(path.join(root, "Plugins", name, name .. ".uplugin")) then return end
  seen[name] = true; table.insert(plugins, name)
  local desc = json.decode(path.read_text(path.join(root, "Plugins", name, name .. ".uplugin")))
  for _, dep in ipairs(desc.Plugins or {}) do want(dep.Name) end
end
for _, name in ipairs({ "KKCrowdGpuPacking", "KKImportedAssets", "KKRuntimePose", "OKHGShading" }) do want(name) end
for _, plugin in ipairs(plugins) do
  local dst = path.join(host, "Plugins", plugin)
  path.mkdir(dst, true)
  path.copy(path.join(root, "Plugins", plugin, plugin .. ".uplugin"), path.join(dst, plugin .. ".uplugin"))
  for _, part in ipairs({ "Source", "Shaders", "Resources" }) do
    local src = path.join(root, "Plugins", plugin, part)
    if path.exists(src) then path.copytree(src, path.join(dst, part)) end
  end
end
for _, part in ipairs({ "Tools", "Content" }) do
  local link = path.join(host, part)
  if not path.exists(link) then proc.run(('mklink /J "%s" "%s"'):format(link:gsub("/", "\\"), path.join(root, part):gsub("/", "\\")), { check = true, quiet = true }) end
end
local project = path.join(host, "RuntimeMaterialBake.uproject")
if not path.exists(project) then
  local p = json.decode(path.read_text(path.join(root, "Tools/GpuPoseAudit/GpuPoseAudit.uproject")))
  p.Plugins = p.Plugins or {}
  table.insert(p.Plugins, { Name = "KKRuntimePose", Enabled = true })
  table.insert(p.Plugins, { Name = "OKHGShading", Enabled = true })
  path.write_text(project, json.encode(p, { indent = 2 }))
end

local stamp = os.date("%Y%m%d%H%M%S")
local log = path.join(root, "Saved/Crowd/FaceMaterials-" .. stamp)
say("build GpuPoseAuditEditor (" .. engine .. ")")
-- -NoEngineChanges -UsePrecompiled: the engine is used as prebuilt, never rewritten (this host's plugin set differs
-- from the game's; without them UBT relinked the shared engine binaries, NetCore among them, for every other build).
local built = proc.run({ path.join(engine, "Engine/Build/BatchFiles/Build.bat"), "GpuPoseAuditEditor", "Win64", "Development",
  "-Project=" .. project, "-NoEngineChanges", "-UsePrecompiled", "-NoHotReloadFromIDE", "-WaitMutex", "-MaxParallelActions=8" }, { stdout_file = log .. ".build.log", merge = true })
if not built.ok then error("Face material tool build failed: " .. log .. ".build.log", 0) end

local function commandlet(args, out, what)
  local cmd = { path.join(engine, "Engine/Binaries/Win64/UnrealEditor-Cmd.exe"), project, "-run=GpuPoseAudit",
    "-AllowCommandletRendering", "-unattended", "-nosound", "-NoSplash", "-AssetRoot=" .. path.join(root, "Content"), "-Output=" .. out .. ".json" }
  for _, a in ipairs(args) do table.insert(cmd, a) end
  local run = proc.run(cmd, { stdout_file = out .. ".log", merge = true, timeout = 900 })
  if not run.ok or not path.exists(out .. ".json") then error(what .. " failed: " .. out .. ".log", 0) end
end
for k, each in ipairs(todo) do
  say("generate " .. each.material)
  commandlet({ each.flag, "-MaterialPath=" .. each.material }, log .. "-" .. each.what:lower() .. k, each.what .. " material generation")
  say("ok " .. each.asset)
end
-- The foreground variants of every translucent shared parent; the commandlet keeps the ones already there.
for k, r in ipairs(roots) do
  say("foreground parents " .. r)
  local out = log .. "-fg" .. k
  commandlet({ "-PrepareForegroundMaterials", "-MaterialRoot=" .. r }, out, "Foreground material generation")
  local report = json.decode(path.read_text(out .. ".json"))
  say(("made %d, kept %d"):format(#(report.made or {}), #(report.skipped or {})))
end
-- The flattened-face variants of every parent above, the _Fg ones included (the body keeps the plain ones).
for k, r in ipairs(roots) do
  say("flat face parents " .. r)
  local out = log .. "-flat" .. k
  commandlet({ "-PrepareFlatFaceMaterials", "-MaterialRoot=" .. r }, out, "Flat face material generation")
  local report = json.decode(path.read_text(out .. ".json"))
  say(("made %d, kept %d"):format(#(report.made or {}), #(report.skipped or {})))
end
-- main_alpha's depth pass beside each root's parents (kept when already there). OK Studio draws with its own root
-- (OKSceneActor.cpp SharedMaterialRootOverride): without the parent there its scenes silently got no depth pass.
local depth_roots = { table.unpack(roots) }
table.insert(depth_roots, "/Game/IndependentResources/RuntimeMaterials/StudioDisplay31")
for k, r in ipairs(depth_roots) do
  say("alpha depth parent " .. r)
  local out = log .. "-alphadepth" .. k
  commandlet({ "-PrepareForgeAlphaDepthMaterial", "-MaterialRoot=" .. r }, out, "Alpha depth material generation")
  local report = json.decode(path.read_text(out .. ".json"))
  say(report.made and ("made " .. report.material) or ("kept " .. report.material))
end
-- The eye white's depth pass, one per eye-white family a root has (kept when already there). The original's sclera is
-- ZWrite On and its iris, recessed about 0.8 mm at the rim, fails the depth test outside the white's opening, which is
-- what hides the opaque black ring the iris texture carries outside its disc (c07's black crescent). Ours are both
-- translucent, so nothing writes depth: KKPreviewRuntimeMaterials.inl gives the white this pass instead
-- (ok.EyeWhiteDepth). A root without the family's parent simply has no pass for it.
for k, r in ipairs(depth_roots) do
  -- Every variant of each family that the root has: the reader draws the eyes on _Fg (front hair) and the head on _Flat
  -- (ok.FaceFlatten, asked live), the street on the plain parent -- and a pass must be the graph its part is drawn with.
  local eye_whites = {}
  for _, family in ipairs({ "M_ForgeEyeWhite", "M_ForgeEyeWhiteLod", "M_KoikanoEyeWhite", "M_KKUTSEyeWhite", "M_XukmiEyeWhite" }) do
    -- Not the _Fg ones: their graph reads scene depth (the eyes-through-hair test), and an opaque-pass material cannot
    -- ("Only transparent or postprocess materials can read from scene depth", 2026-12-14). A part drawn on _Fg takes the
    -- same family's plain / _Flat pass instead -- _Fg changes only what is emitted, never where the vertices are.
    for _, suffix in ipairs({ "", "_Flat" }) do table.insert(eye_whites, family .. suffix) end
  end
  for _, name in ipairs(eye_whites) do
    if path.exists(path.join(root, "Content", (r .. "/" .. name):sub(7) .. ".uasset")) then
      say("eye white depth parent " .. r .. "/" .. name)
      local out = log .. "-eyewhitedepth" .. k .. "-" .. name
      commandlet({ "-PrepareForgeAlphaDepthMaterial", "-MaterialRoot=" .. r, "-SourceName=" .. name }, out, "Eye white depth material generation")
      local report = json.decode(path.read_text(out .. ".json"))
      say(report.made and ("made " .. report.material) or ("kept " .. report.material))
    end
  end
end
-- The 1-on-1 scene draws clothes on the bias root's <Parent>_Bias (AKKPreviewActor::SetClothViewBias); a main_alpha part
-- swapped to it needs its own depth pass, a copy of M_ForgeAlphaTranslucent_Bias: same view offset, so the same depth.
if materials.bias_root then
  say("alpha depth parent " .. materials.bias_root .. " (bias)")
  local out = log .. "-alphadepth-bias"
  commandlet({ "-PrepareForgeAlphaDepthMaterial", "-MaterialRoot=" .. materials.bias_root, "-SourceName=M_ForgeAlphaTranslucent_Bias" }, out, "Bias alpha depth material generation")
  local report = json.decode(path.read_text(out .. ".json"))
  say(report.made and ("made " .. report.material) or ("kept " .. report.material))
end
say("next: Tools\\lua\\lua.exe Tools\\rebuild_street_social_patch.lua")
