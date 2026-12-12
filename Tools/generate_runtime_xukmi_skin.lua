-- **SHELVED 2026-12-12, and nothing includes the two .inl it writes.** The cut was opened because our
-- upper eyeline looked lighter than the original's and the dark core was missing; a hide-arm measurement
-- (B line a82dc570d) then showed that core is not drawn by the eyeline at all (38,31,39 with the eyeline
-- hidden), and that on the pixels the eyeline does draw the two sides already agree: darkest per column
-- 118 (ours) against 120, mean 169.5 against 164.8, sd 56.5 against 60.3. So the recipe would be a
-- no-regression swap, not a fix, and the coordinator shelved it.
-- **2026-12-12, the stop is under review**: the shelve above rests on "the two sides differ by 2-5 on the
-- pixels the eyeline draws". That comparison was made on the INTERSECTION; the area dimension was explained
-- away as a 2 px faint lower fringe (B line: original n=2,214 against our n=2,418, we draw ~204 px / 9% more).
-- And xukmi/SkinPlus DOES carry an area-scale mechanism we cannot honour: XukmiSkinProgram.inl:20-27 clips on
-- a two-channel _AlphaMask gated by _alpha_a/_alpha_b (and its o0.w is the constant 1, so coverage is the clip
-- alone), while toon_eyew_lod0 clips on _MainTex.a only and has no _AlphaMask at all.
-- **Still unmeasured**: whether c08's cf_m_eyeline_00_up supplies that mask, and what those two uniforms are.
-- One diagnostic line answers it; the coordinator is re-ruling the stop on that.
-- **Trigger to resume**: a card that BOTH asks for xukmi/SkinPlus (`want=` carries it) AND whose
-- eyelineColor is not near black -- only then does the stand-in's multiply produce a measurable error,
-- and that card is the acceptance card. Details and the six landing points:
-- Docs/XUKMI_MAINALPHAPLUS_PLAN_20261212.md.
-- **First step on resuming**: the FORWARD vertex is type 15 / blob 2 (type 17 is the fragment); a probe
-- that filters for type 17 finds nothing on the vertex side. The varyings line is already derived in that
-- document.
-- **RETRACTED 2026-12-12, and as loudly as it was made**: this note used to say the bitangent "is the one
-- thing that can be wrong without failing to compile -- write cross(normalize(t),wn), NOT normalize(b)".
-- That was over-cautious. KKRuntimeSharedMaterial.cpp:841 (XukmiItem / ForgeMDK), in use, writes
-- v5=float4(normalize(b),0) for a vertex program that computes the same cross(tangent, normal). So follow
-- :841. The two readings that remain open: either UE's b IS that vector (handedness carried in v4.w), or
-- :841 has the same latent sign and nobody has measured it -- "it is in use and nobody reported it" is
-- WEAK evidence. **What would separate them**: on a card with a pronounced normal map, compare the lit
-- direction on both sides; a flipped bitangent mirrors the shading along the tangent.
-- And the stop is cleaner than it first read: toon_eyew_lod0, which draws our upper eyeline today, is
-- itself a transcription of an original shader (its Bindings.inl first line says so), and its _Color
-- multiply is faithful to it. So the mismatch is an INTERFACE one -- the card asks for xukmi/SkinPlus,
-- which has no _Color at all -- not a stand-in misreading a uniform's meaning.
-- Generate the xukmi/SkinPlus recipe from the KK Vanilla Plus 1.3.1 zipmod's DXBC; never card data.
-- The reference KK installation loads exactly this version (same bundle the eye-white recipe pins), so the recipe
-- follows 1.3.1, not the KKS 1.7.2 build.
--   lua.exe Tools/generate_runtime_xukmi_skin.lua --zipmod "<KK>/mods/.../[xukmi][KK] Vanilla Plus v1.3.1.zipmod" [--check]
-- Writes Plugins/KKRuntimePose/Source/KKRuntimePose/Private/SharedShaders/XukmiSkin{Bindings,Program}.inl and the DXBC
-- with its disassembly under Saved/ShaderDxbcVanillaPlus/KK131/SkinPlus/. --check writes nothing and fails when the
-- committed files differ from what the installed program generates.
--
-- **This shader's FORWARD state is not the eye white's.** Probed 2026-12-12: 1 subshader, 3 passes --
--   pass 1 OUTLINE       One Zero,              ZWrite On, Cull Front, type-17 fragment blob 1
--   pass 2 FORWARD       One OneMinusSrcAlpha,  ZWrite On, Cull Off,  keyword-free blob 6
--                        (variants: 7 SHADOWS_SCREEN, 8 VERTEXLIGHT_ON, 9 both)
--   pass 3 SHADOWCASTER  One Zero,              ZWrite On, Cull Off,  blob 12 SHADOWS_DEPTH / 13 SHADOWS_CUBE
-- so the recipe's BlendMode / Translucent / TwoSided must follow **this** pass, not XukmiEyeWhite's One/Zero,
-- ZWrite-Off, Cull-Back pass. The asserts below are the pins that keep that true.
--
-- And a fact worth keeping next to the generator: **xukmi/SkinPlus has no `_Color` property at all**
-- (60 properties; `_overcolor1/2/3`, `_ShadowColor`, `_SpecularColor`, `_EmissionColor`, `_OutlineColor`,
-- `_KKPRimColor`, and no `_Color`). A material drawn by it that still records `_Color` records a value the
-- program never reads -- which is why comparing the two sides' `_Color` on `cf_m_eyeline_00_up` measured nothing.
local ok = require "ok"
local cg = require "shader_program_codegen"
local json, path = ok.json, ok.path

local SHADER, RECIPE = "xukmi/SkinPlus", "XukmiSkin"
local MEMBER = "abdata/chara/xukmi/shaders/vanillaplus.unity3d"
local BUNDLE_SHA = "42158af2587bc2d75d5ecc500f76f96a59e2c66f0cd48dd23738bb9882976586" -- Vanilla Plus v1.3.1
local FORWARD_SHA = "034a95dbe6072c48a9f7d10ef4672b51d568da616ee48062c8662933feb256f4" -- pass 2 FORWARD blob 6, no keyword
local PASS, BLOB, STRIDE = 2, 6, 8 -- KK Unity 5.6 ShaderProgram entries are 8 bytes
local DEST = ok.root .. "/Plugins/KKRuntimePose/Source/KKRuntimePose/Private/SharedShaders"
local SAVED = ok.root .. "/Saved/ShaderDxbcVanillaPlus/KK131/SkinPlus"

local function arg_value(name)
  for i = 1, #arg do if arg[i] == name and arg[i + 1] then return arg[i + 1] end end
end
local function has_flag(name)
  for i = 1, #arg do if arg[i] == name then return true end end
end

-- Returns { bindings = text, program = text, record = table } from the zipmod; asserts every pin.
local function generate(zipmod)
  local tmp = path.temp("_xukmi_skin")
  local bundle = tmp .. "/vanillaplus.unity3d"
  local result
  local run_ok, err = pcall(function()
    ok.kit.call({ "zip-member", zipmod, MEMBER, bundle })
    local bundle_sha = ok.hash.sha256_file(bundle)
    if bundle_sha ~= BUNDLE_SHA then error(SHADER .. ": vanillaplus.unity3d sha256 " .. bundle_sha .. " is not Vanilla Plus 1.3.1; review before regenerating", 0) end
    local tree = cg.shader_tree(bundle, SHADER)
    local parsed = tree.m_ParsedForm
    if parsed.m_Name ~= SHADER then error("wrong source shader " .. tostring(parsed.m_Name), 0) end
    local raw = cg.platform_raw(tree, 4)
    local pass_ = parsed.m_SubShaders[1].m_Passes[PASS]
    local state = pass_.m_State
    -- The state facts this recipe depends on, and they differ from the eye white's: premultiplied-alpha
    -- blending (One OneMinusSrcAlpha) in a depth-writing, **two-sided** pass.
    assert(state.rtBlend0.srcBlend.val == 1 and state.rtBlend0.destBlend.val == 10, SHADER .. ": expected Blend One OneMinusSrcAlpha")
    assert(state.zWrite.val == 1, SHADER .. ": expected ZWrite On")
    assert(state.culling.val == 0, SHADER .. ": expected Cull Off")
    local names = cg.names(pass_.m_NameIndices)
    -- Select by GPU program type, never by position: the 5.6 fragment list also carries type-12 entries.
    local program
    for _, p in ipairs(pass_.progFragment.m_SubPrograms) do
      if p.m_GpuProgramType == 17 and p.m_BlobIndex == BLOB then program = p break end
    end
    assert(program, SHADER .. ": no type-17 fragment subprogram with blob " .. BLOB)
    assert(#cg.keyword_names(names, program.m_KeywordIndices) == 0, SHADER .. ": blob " .. BLOB .. " is not the keyword-free variant")
    local blob = cg.dxbc_in(cg.sub_program_at(raw, BLOB, STRIDE).m_ProgramCode, "index")
    local sha = cg.sha256(blob)
    if sha ~= FORWARD_SHA then error(SHADER .. ": forward DXBC sha256 " .. sha .. " changed; review before regenerating", 0) end
    path.mkdir(SAVED)
    local file = SAVED .. "/forward_ps.dxbc"
    path.write_bytes(file, blob)
    local asm = cg.dumpbin(file)
    path.write_text(path.with_suffix(file, ".asm.txt"), asm)
    local sizes = cg.cb_sizes(asm)
    assert(#sizes == #program.m_ConstantBuffers, SHADER .. ": constant buffer count differs from the declaration")
    local lines = {
      "// Generated by Tools/generate_runtime_xukmi_skin.lua; Installed " .. SHADER .. " (Vanilla Plus 1.3.1): pass " .. (PASS - 1) .. ", blob " .. BLOB .. ", []",
      "static const int32 G" .. RECIPE .. "CBSize[]={" .. table.concat(sizes, ",") .. "};",
      "static const FOKAdditionalUniform G" .. RECIPE .. "Uniforms[]={",
    }
    for cb, c in ipairs(program.m_ConstantBuffers) do
      for _, u in ipairs(cg.concat(c.m_VectorParams, c.m_MatrixParams)) do
        assert(u.m_Index // 16 < sizes[cb], SHADER .. ": uniform outside its constant buffer")
        lines[#lines + 1] = cg.uniform_line(names, cb - 1, u)
      end
    end
    lines[#lines + 1] = "};"
    lines[#lines + 1] = "static const FOKAdditionalTexture G" .. RECIPE .. "Textures[]={"
    for _, t in ipairs(program.m_TextureParams) do
      assert(cg.uses_sampler(asm, t.m_Index, t.m_SamplerIndex), SHADER .. ": sampler mismatch t" .. t.m_Index)
      lines[#lines + 1] = cg.texture_line(names[t.m_NameIndex], t.m_Index, t.m_SamplerIndex, t.m_Dim)
    end
    lines[#lines + 1] = "};"
    lines[#lines + 1] = "static const FOKAdditionalProperty G" .. RECIPE .. "Properties[]={"
    for _, p in ipairs(parsed.m_PropInfo.m_Props) do lines[#lines + 1] = cg.property_line(p) end
    lines[#lines + 1] = "};"
    local code = { "// Exact installed pixel DXBC SHA256 " .. sha, "static const TCHAR* G" .. RECIPE .. "Program=" }
    cg.text_chunks("\n" .. cg.translate(cg.precise_lines(blob, asm)) .. "\n", code)
    code[#code + 1] = ";"
    result = {
      bindings = table.concat(lines, "\n") .. "\n",
      program = table.concat(code, "\n") .. "\n",
      record = json.object({ { "shader", SHADER }, { "zipmod_bundle_sha256", bundle_sha }, { "pass", PASS - 1 }, { "blob", BLOB },
        { "dxbc_sha256", sha }, { "keywords", json.array({}) }, { "blend", "One OneMinusSrcAlpha" }, { "zwrite", true }, { "cull_back", false },
        { "asm", file:gsub("%.dxbc$", ".asm.txt") }, { "per_card_input", false } }),
    }
  end)
  path.rmtree(tmp)
  if not run_ok then error(err, 0) end
  return result
end

local function main()
  local zipmod = arg_value("--zipmod")
  if not zipmod then error("pass --zipmod <[xukmi][KK] Vanilla Plus v1.3.1.zipmod>", 0) end
  local r = generate(path.abs(zipmod))
  local files = { [DEST .. "/" .. RECIPE .. "Bindings.inl"] = r.bindings, [DEST .. "/" .. RECIPE .. "Program.inl"] = r.program }
  if has_flag("--check") then
    local stale = {}
    for file, text in pairs(files) do
      local have = path.is_file(file) and path.read_text(file) or nil
      if have ~= text then stale[#stale + 1] = file end
    end
    if #stale > 0 then table.sort(stale); error("generated recipe differs from the installed program: " .. table.concat(stale, ", "), 0) end
    print("check ok: " .. RECIPE .. " matches " .. SHADER .. " blob " .. BLOB)
    return
  end
  for file, text in pairs(files) do path.write_text(file, text) end
  path.write_text(SAVED .. "/source.json", json.encode(r.record, { indent = 2 }))
  print(json.encode(r.record, { indent = 2 }))
end

ok.main(main)
