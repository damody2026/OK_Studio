-- Tools\lua\lua.exe Tools\tests\test_xukmi_eyew_recipe.lua --zipmod "<KK>\mods\...\[xukmi][KK] Vanilla Plus v1.3.1.zipmod"
--
-- Guard 1 of the xukmi/EyeWPlus recipe (Docs/ERROR_LOG.md 2026-12-08): the committed program is the installed 1.3.1
-- FORWARD blob 2, line for line.
--   * regenerating from the zipmod must give the committed XukmiEyeWhite{Bindings,Program}.inl byte for byte;
--   * the program has exactly one statement per disassembled instruction (the translator never drops or merges one);
--   * the header pins the DXBC sha256 the generator asserts.
-- Needs the original Vanilla Plus zipmod (not in git); without --zipmod it FAILS, it does not skip.
-- Guards 2 (_CustomAmbient sent 0.40198) and 3 (Blend One Zero, not AlphaComposite) are the UE automation tests
-- OpenKoikatsu.Runtime.XukmiEyeWhite.*.
local ok = require "ok"
local T = ok.test.suite("xukmi_eyew_recipe")
local path, proc = ok.path, ok.proc

local function zipmod()
  for i = 1, #arg do if arg[i] == "--zipmod" and arg[i + 1] then return arg[i + 1] end end
end
local SHADERS = ok.root .. "/Plugins/KKRuntimePose/Source/KKRuntimePose/Private/SharedShaders"
local ASM = ok.root .. "/Saved/ShaderDxbcVanillaPlus/KK131/EyeWPlus/forward_ps.asm.txt"
local SHA = "5804b301e6717193eb7335f24acd4074219cb41b85c980f746e21171c75e27e5"

T:case("regenerated recipe equals the committed one", function(t)
  local z = zipmod()
  t:truthy(z and path.is_file(z), "pass --zipmod <[xukmi][KK] Vanilla Plus v1.3.1.zipmod> (got " .. tostring(z) .. ")")
  local r = proc.run({ ok.root .. "/Tools/lua/lua.exe", ok.root .. "/Tools/generate_runtime_xukmi_eyew.lua", "--zipmod", z, "--check" },
    { capture = true, merge = true, cwd = ok.root })
  t:eq(r.code, 0, "generate_runtime_xukmi_eyew.lua --check:\n" .. tostring(r.stdout))
  t:truthy((r.stdout or ""):find("check ok", 1, true), "no 'check ok' line:\n" .. tostring(r.stdout))
end)

T:case("one program statement per disassembled instruction", function(t)
  t:truthy(path.is_file(ASM), "missing " .. ASM .. " (run the first case, it writes it)")
  local instructions = 0
  for line in path.read_text(ASM):gmatch("[^\r\n]+") do
    local op = line:match("^%s*([%a_][%w_]*)")
    if op and not line:find("^%s*//") and not op:find("^dcl_") and op ~= "ps_4_0" and op ~= "ret" then instructions = instructions + 1 end
  end
  local program = path.read_text(SHADERS .. "/XukmiEyeWhiteProgram.inl")
  local body = program:match('R"OKSHADER%((.-)%)OKSHADER"')
  t:truthy(body, "program body not found")
  local statements = 0
  for line in body:gmatch("[^\r\n]+") do
    if not line:find("^precise ") and not line:find("^return ") and line:find("%S") then statements = statements + 1 end
  end
  t:greater(instructions, 0, "parsed no instruction from " .. ASM)
  t:eq(statements, instructions, "statements vs instructions")
  t:truthy(program:find("SHA256 " .. SHA, 1, true), "program header does not pin " .. SHA)
end)

T:run()
