-- Writes (or refreshes) an installation's resource record Content/IndependentResources/RESOURCES.json -- the one file
-- ok-extract's compatibility gate (Tools/ok-extract/src/resources.rs) must find beside a shipped installation's base
-- library, and without which every open of a shipped installation is refused (`no_resources_json`).
--
--   Tools\lua\lua.exe Tools\resources_stamp.lua <installation folder> [--check]
--
-- A full package written by Tools/package_street_social.lua gets this file as it is packed. This script is for the
-- installation that has none: the packages made before the gate existed (E:\OKPackage\Studio-20261124-release-e,
-- 2026-11-24, whose PACKAGE.json has no `kind` either -- so its own tree reads as a development tree and only warns,
-- while a program-only package laid over it says `kind: program` and the same library is then refused, 2026-11-28,
-- Docs/ERROR_LOG.md).
--
-- The numbers come from the program (`ok-extract --oklib resources-stamp <lib>`): no script parses a library format
-- itself (Docs/RESOURCE_PROGRAM_COMPAT_GATE_PLAN.md). `groups` and `record_only` of an existing file are kept -- only
-- the packer, which copied the groups, can write those. --check only reports, writing nothing.
local ok = require "ok"
local json, path, proc = ok.json, ok.path, ok.proc

local RESOURCES_FILE = "Content/IndependentResources/RESOURCES.json"
local LIB = "Content/IndependentResources/base_v1"

local function say(s) io.write(s, "\n"); io.flush() end
local function win(p) return (path.norm(p):gsub("/", "\\")) end

-- The ok-extract that judges this installation: its own first (the one a player runs), else this tree's.
local function ok_extract(install)
  local rel = "Tools/ok-extract/target/release/ok-extract.exe"
  for _, exe in ipairs({ path.join(install, rel), path.join(ok.root, rel) }) do
    if path.is_file(exe) then return exe end
  end
  error("no ok-extract.exe: build it (cargo build --release -j 8 --manifest-path Tools/ok-extract/Cargo.toml)", 0)
end

local function run_json(exe, args)
  local full = { win(exe) }
  for _, v in ipairs(args) do full[#full + 1] = v end
  local r = proc.run(full, { capture = true })
  local okj, v = pcall(json.decode, r.stdout or "")
  if not okj or type(v) ~= "table" then
    error(("%s: no JSON back (exit %s)\n%s"):format(table.concat(args, " "), tostring(r.code),
      (r.stdout or "") .. (r.stderr or "")), 0)
  end
  return v
end

-- Writes the record for one installation. Returns the path written and the version in it.
local function write_stamp(install, exe)
  local lib = path.join(install, LIB)
  local stamp = run_json(exe, { "X:/NoGame", "--oklib", "resources-stamp", win(lib) })
  local file = path.join(install, RESOURCES_FILE)
  local kept = {}
  if path.is_file(file) then
    local okj, old = pcall(json.decode, path.read_text(file))
    if okj and type(old) == "table" then kept = old end
  end
  local fields = { { "format", stamp.format or "ok-resources" }, { "schema", stamp.schema or 1 },
    { "version", stamp.version }, { "version_from", "ok-extract --oklib resources-stamp" },
    { "made", os.date("!%Y-%m-%dT%H:%M:%SZ") }, { "package", path.name(install) },
    { "commit", ((stamp.commit ~= "" and stamp.commit) or kept.commit or "") } }
  if stamp.parts then fields[#fields + 1] = { "parts", stamp.parts } end
  -- Only the packer knows what the package carries; keep what it wrote, and say so when it is not there.
  for _, k in ipairs({ "groups", "record_only" }) do
    if kept[k] then fields[#fields + 1] = { k, kept[k] } end
  end
  if not kept.groups then
    fields[#fields + 1] = { "note", "Written by Tools/resources_stamp.lua into an installation that had no record; "
      .. "what the package carries (groups) is not known here, only the packer writes it." }
  end
  path.write_text(file, json.encode(json.object(fields), { indent = 1 }) .. "\n", { newline = "\n" })
  return file, stamp.version
end

local function main()
  local install, check_only
  for _, v in ipairs(arg) do
    if v == "--check" then check_only = true
    elseif v:sub(1, 2) == "--" then error("unknown option: " .. v, 0)
    else install = path.abs(v) end
  end
  if not install then error("usage: Tools\\lua\\lua.exe Tools\\resources_stamp.lua <installation folder> [--check]", 0) end
  local lib = path.join(install, LIB)
  if not path.is_dir(lib) then error("not an installation (no " .. LIB .. "): " .. win(install), 0) end
  local exe = ok_extract(install)
  say("ok-extract: " .. win(exe))

  if not check_only then
    local file, version = write_stamp(install, exe)
    say(("Wrote %s (version %s)"):format(win(file), tostring(version)))
  elseif not path.is_file(path.join(install, RESOURCES_FILE)) then
    say("No " .. RESOURCES_FILE .. " in " .. win(install))
  end

  -- The program's own gate on this library, the same one an open goes through.
  local v = run_json(exe, { "X:/NoGame", "--oklib", "resources-check", win(lib) })
  -- JSON null decodes to a sentinel, not nil: only a string is a stamp the gate found.
  local stamp = v.resources and type(v.resources.stamp) == "string" and v.resources.stamp or nil
  say(("resources-check: ok=%s install=%s stamp=%s"):format(tostring(v.ok),
    tostring(v.install and v.install.kind), tostring(stamp or "none")))
  for _, p in ipairs(v.problems or {}) do say(("  [%s] %s %s"):format(p.level, p.id, p.what)) end
  if not stamp then error("the gate still finds no " .. RESOURCES_FILE .. " beside " .. win(lib), 0) end
  if v.ok ~= true then os.exit(2) end
  say("OKRESOURCESTAMP ok")
end

local okr, err = pcall(main)
if not okr then io.stderr:write("resources_stamp: " .. tostring(err) .. "\n"); os.exit(1) end
