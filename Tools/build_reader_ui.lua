-- Compiles a card reader UI set's DreamGUI screens (DUI/<set>/*.dui, listed in DUI/<set>/widgets.json) into their
-- widget Blueprints under Content/UI/<set> with DreamGUI's DreamUICompileWidgets commandlet. Run it after editing a
-- .dui outside the editor; the editor itself recompiles a loaded .dui when its file is saved.
--
--   Tools\lua\lua.exe Tools\build_reader_ui.lua [--set Reader|ReaderSwiss|ReaderIndustrial|ReaderKK|ReaderKKS|Custom|all] [--engine DIR] [--only WBP_A,WBP_B]
--
-- --set is the folder under DUI/, which is the UI set's Content name (OKReaderUi.h): Reader is the default set,
-- ReaderSwiss is the Swiss set and ReaderIndustrial is the industrial set. See Docs/READER_UI_SETS.md.
--
-- Needs the editor target built (Build.bat OpenKoikatsuEditor). Fails on any compile error; the log is
-- Saved/DreamGUI/compile-widgets.log.
local ok = require "ok"
local path, proc = ok.path, ok.proc

local function win(p) return (path.norm(p):gsub("/", "\\")) end

local p = ok.args.parser("Compile a card reader UI set's .dui screens")
p:opt("--engine", { default = ok.engine_root() })
p:opt("--only", { default = "" })
p:opt("--set", { default = "Reader" })
local a = p:parse(arg)

-- Which sets to compile: one folder under DUI/, or every folder there that has a widgets.json.
local sets = {}
if a.set == "all" then
  for _, name in ipairs({ "Reader", "ReaderSwiss", "ReaderIndustrial", "ReaderKK", "ReaderKKS", "Custom" }) do
    if path.is_file(path.join(ok.root, "DUI/" .. name .. "/widgets.json")) then sets[#sets + 1] = name end
  end
  if #sets == 0 then error("No DUI/<set>/widgets.json found", 0) end
else
  sets[1] = a.set
end

local editor = path.join(path.norm(a.engine), "Engine/Binaries/Win64/UnrealEditor-Cmd.exe")
if not path.is_file(editor) then error("No editor at " .. win(editor), 0) end
path.mkdir(path.join(ok.root, "Saved/DreamGUI"))

for _, set in ipairs(sets) do
  local manifest = path.join(ok.root, "DUI/" .. set .. "/widgets.json")
  if not path.is_file(manifest) then error("No widget list at " .. win(manifest), 0) end
  local log = path.join(ok.root, "Saved/DreamGUI/compile-widgets-" .. set .. ".log")
  local args = { win(editor), win(path.join(ok.root, "OpenKoikatsu.uproject")), "-run=DreamUICompileWidgets",
    "-Manifest=" .. win(manifest), "-unattended", "-nosplash", "-nosound", "-NullRHI", "-abslog=" .. win(log) }
  if a.only ~= "" then args[#args + 1] = "-Only=" .. a.only end
  local r = proc.run(args, { stdout_file = path.join(ok.root, "Saved/DreamGUI/compile-widgets-" .. set .. ".stdout.txt"), merge = true })
  local text = path.exists(log) and path.read_text(log) or ""
  local errors = 0
  for line in text:gmatch("[^\r\n]+") do
    if line:find("DUI%d%d%d%d") or line:find("Error:") then print(line) end
    if line:find("Error:") then errors = errors + 1 end
  end
  if not r.ok or errors > 0 then error(("Widget compile failed (exit %s, %d errors): %s"):format(tostring(r.code), errors, win(log)), 0) end
  print("compiled: " .. win(manifest))
end
