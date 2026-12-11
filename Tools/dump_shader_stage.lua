-- Dump one stage of an installed Unity shader and say what it writes to each output register.
--
-- Written because a whole evening's reasoning rested on "`v1.z` is the vertex colour" and `v1` turned out
-- to be a UV: a pixel program's inputs are whatever the *vertex* program put there, and we had no way to
-- read that side. The pixel half already had a path (`Tools/generate_runtime_forge_hair.lua` pulls the
-- installed DXBC out of a shader bundle); this is the same bundle, walked generally, so the next
-- "what does the original write to TEXCOORD<n>?" costs one run instead of a hand-written script.
--
--   Tools\lua\lua.exe Tools\dump_shader_stage.lua --shader "Shader Forge/main_hair" [--stage vertex]
--       [--keywords DIRECTIONAL] [--bundle <path>] [--out <dir>] [--list]
--
-- Prints the stage's output signature (semantic -> register), then every instruction that writes an output
-- register, grouped by register. `--list` prints every sub-program in the bundle entry instead, with its
-- stage and keywords, which is what to run when the keyword set is not known.
--
-- **The stage is read from the DXBC itself**, not from Unity's `m_ProgramType` and not from the order of
-- the sub-program table: vertex and pixel programs are interleaved in one flat table (that is why the
-- hand-written generators carry literal indices like `sub_program_at(raw, 8, 8)`), and a naive DXBC scan
-- index is not the Unity blob index either. The SHEX/SHDR chunk's version token carries the program type
-- in its high half: 0 pixel, 1 vertex, 2 geometry, 3 hull, 4 domain, 5 compute.
local ok = require "ok"
local cg = require "shader_program_codegen"
local path = ok.path

local STAGE_NAME = { [0] = "fragment", [1] = "vertex", [2] = "geometry", [3] = "hull", [4] = "domain", [5] = "compute" }

-- Program type out of a DXBC container, or nil when no shader chunk is present.
local function dxbc_stage(blob)
  local n = string.unpack("<I4", blob, 29)
  for i = 0, n - 1 do
    local off = string.unpack("<I4", blob, 33 + i * 4)
    local tag = blob:sub(off + 1, off + 4)
    if tag == "SHEX" or tag == "SHDR" then
      local token = string.unpack("<I4", blob, off + 9)
      return STAGE_NAME[(token >> 16) & 0xffff]
    end
  end
  return nil
end

local function subprograms(raw, stride)
  local count = string.unpack("<i4", raw, 1)
  assert(count > 0 and count < 100000, "sub-program table header looks wrong: " .. tostring(count))
  local out = {}
  for i = 0, count - 1 do
    local okread, sp = pcall(cg.sub_program_at, raw, i, stride)
    if okread and sp and sp.m_ProgramCode and #sp.m_ProgramCode > 0 then
      local okblob, blob = pcall(cg.dxbc_in, sp.m_ProgramCode)
      if okblob and blob then
        out[#out + 1] = { index = i, keywords = sp.m_Keywords or {}, blob = blob, stage = dxbc_stage(blob) }
      end
    end
  end
  return out
end

local function main()
  local p = ok.args.parser("Dump a shader stage's installed DXBC and what it writes to its outputs.")
  p:opt("--shader", { required = true })
  p:opt("--stage", { default = "vertex" })
  p:opt("--keywords", { default = "" })
  p:opt("--bundle", { default = "" })
  p:opt("--zipmod", { default = "" })
  p:opt("--member", { default = "abdata/chara/xukmi/shaders/vanillaplus.unity3d" })
  p:opt("--platform", { default = "4" })
  p:opt("--stride", { default = "8" })
  -- Several sub-programs can share a keyword set (a shader with more than one pass has an unkeyworded
  -- fragment in each), so `--keywords` cannot always name one: `--index` takes the number `--list` printed.
  p:opt("--index", { default = "" })
  p:opt("--out", { default = "" })
  p:flag("--list")
  local a = p:parse(arg)

  -- Third-party shader families (`xukmi/*`, `KKUTS*`) live inside a zipmod, not in the MaterialEditor bundle:
  -- `--zipmod <file>` pulls `--member` out of it rather than making the caller unzip by hand.
  local bundle
  if a.zipmod ~= "" then
    assert(path.is_file(a.zipmod), "no such zipmod: " .. a.zipmod)
    bundle = path.temp("_stagezip") .. "/" .. path.name(a.member)
    path.mkdir(path.parent(bundle), true)
    ok.kit.call({ "zip-member", a.zipmod, a.member, bundle })
    assert(path.is_file(bundle), ("%s has no member %s"):format(a.zipmod, a.member))
  else
    bundle = a.bundle ~= "" and a.bundle
      or (ok.game_root(true) .. "/kks_decomp/plugins/KKS_Plugins/KKS_MaterialEditor/KK_Plugins.Resources.EC_Shaders.unity3d")
  end
  assert(path.is_file(bundle), "no such bundle: " .. bundle)

  local tree = cg.shader_tree(bundle, a.shader)
  local raw = cg.platform_raw(tree, math.tointeger(tonumber(a.platform)))
  local all = subprograms(raw, math.tointeger(tonumber(a.stride)))
  assert(#all > 0, "no sub-programs decoded; try --stride 12")

  if a.list then
    print(("shader=%s sub-programs=%d"):format(a.shader, #all))
    for _, sp in ipairs(all) do
      print(("  [%3d] stage=%-8s keywords=[%s] sha256=%s"):format(sp.index, tostring(sp.stage),
        table.concat(sp.keywords, " "), cg.sha256(sp.blob)))
    end
    return
  end

  -- "pixel" is what the D3D side calls it and what people type; the signature block and Unity call it fragment.
  if a.stage == "pixel" then a.stage = "fragment" end

  local wanted = {}
  for w in a.keywords:gmatch("[^,%s]+") do wanted[#wanted + 1] = w end
  local best
  if a.index ~= "" then
    local want = math.tointeger(tonumber(a.index))
    for _, sp in ipairs(all) do if sp.index == want then best = sp break end end
    assert(best, ("no sub-program %s; run with --list"):format(a.index))
    assert(best.stage == a.stage, ("sub-program %d is %s, not %s"):format(best.index, tostring(best.stage), a.stage))
  end
  for _, sp in ipairs(all) do
    if not best and sp.stage == a.stage then
      if #wanted > 0 then
        if cg.list_eq(sp.keywords, wanted) then best = sp break end
      elseif not best or #sp.keywords < #best.keywords then
        best = sp
      end
    end
  end
  assert(best, ("no %s sub-program matched; run with --list to see what is there"):format(a.stage))

  local dir = a.out ~= "" and a.out or path.temp("_stage")
  path.mkdir(dir, true)
  local stem = ("%s/%s_%s_%d"):format(dir, a.shader:gsub("[ /]", "_"), a.stage, best.index)
  path.write_bytes(stem .. ".dxbc", best.blob)
  local asm = cg.dumpbin(stem .. ".dxbc")
  if type(asm) ~= "string" then asm = tostring(asm) end
  path.write_text(stem .. ".asm.txt", asm)

  print(("shader=%s stage=%s subprogram=%d keywords=[%s]")
    :format(a.shader, a.stage, best.index, table.concat(best.keywords, " ")))
  print(("bundle=%s"):format(bundle))
  print(("dxbc=%s.dxbc asm=%s.asm.txt sha256=%s"):format(stem, stem, cg.sha256(best.blob)))

  local function section(title)
    local out, inside = {}, false
    for _, line in ipairs(cg.splitlines(asm)) do
      local l = line:gsub("^//%s?", "")
      if l:find("^" .. title) then inside = true
      elseif inside and l:find("^%s*$") and #out > 0 then break
      elseif inside then out[#out + 1] = l end
    end
    return out
  end
  for _, title in ipairs({ "Input signature", "Output signature" }) do
    print("\n-- " .. title .. " --")
    for _, l in ipairs(section(title)) do print("  " .. l) end
  end

  print("\n-- writes to each output register --")
  local by_reg, order = {}, {}
  for _, line in ipairs(cg.splitlines(asm)) do
    local l = line:gsub("^%s+", ""):gsub("%s+$", "")
    if l ~= "" and not l:find("^//") then
      local reg = l:match("^%w[%w_]*%s+(o%d+)")
      if reg then
        if not by_reg[reg] then by_reg[reg] = {}; order[#order + 1] = reg end
        by_reg[reg][#by_reg[reg] + 1] = l
      end
    end
  end
  table.sort(order, function(x, y) return (tonumber(x:sub(2)) or 0) < (tonumber(y:sub(2)) or 0) end)
  for _, reg in ipairs(order) do
    print(("  %s:"):format(reg))
    for _, l in ipairs(by_reg[reg]) do print("    " .. l) end
  end
  if #order == 0 then print("  (none -- the stage writes no o<n> register, which is itself the answer)") end
end

main()
