-- A full package's manifest, and the update package from an older full package to it (Docs/PACKAGE_UPDATE.md).
--
--   Tools\lua\lua.exe Tools\package_update.lua --new <full package folder> --tag <Full-YYYYMMDDx>
--     [--old <older package's manifest .json>] [--zip] [--zip-threads 8]
--
-- 1. builds Tools/ok-update (cargo, -j 8)
-- 2. the new package's manifest (path, size, SHA-256 of what its PACKAGE.json lists): kept here in
--    Saved/StudioRelease/manifests/<tag>.json and put into the package as MANIFEST.json (and into <new>.zip if that exists)
-- 3. with --old: Update-<old>-to-<tag>/ next to the package -- the changed and new files, what to delete, both manifests,
--    UPDATE.cmd and README-UPDATE.txt; with --zip also its zip (read back once with 7z t).
-- The old manifest is made from the old package's zip, never from a folder someone uses (that one changes):
--   Tools\ok-update\target\release\ok-update.exe manifest <freshly extracted old zip> --list all --package <old name> --out <file>
local ok = require "ok"
local json, path, proc = ok.json, ok.path, ok.proc

local function win(p) return (path.norm(p):gsub("/", "\\")) end
local function say(...) io.write("[", os.date("%H:%M:%S"), "] ", ...); io.write("\n"); io.flush() end
local function fail(msg) error(msg, 0) end

local function main()
  local p = ok.args.parser("package_update.lua")
  p:opt("--new", { required = true })
  p:opt("--tag", { required = true })
  p:opt("--old")
  p:flag("--zip")
  p:opt("--zip-threads", { default = "8" })
  local a = p:parse(arg)
  local root = ok.root
  local new = path.abs(a.new)
  if not path.is_file(path.join(new, "PACKAGE.json")) then fail("--new has no PACKAGE.json: " .. win(new)) end
  if not a.tag:match("^[%w_%-]+$") then fail("--tag must match ^[A-Za-z0-9_-]+$") end
  local seven = "C:/Program Files/7-Zip/7z.exe"
  if a.zip and not path.is_file(seven) then fail("--zip needs 7-Zip at " .. win(seven)) end

  say("1/3 build ok-update")
  local env = { RAYON_NUM_THREADS = "8", CARGO_BUILD_JOBS = "8" }
  local b = proc.run({ "cargo", "build", "--release", "-j", "8", "--manifest-path", win(path.join(root, "Tools/ok-update/Cargo.toml")) },
    { capture = true, merge = true, env = env })
  if not b.ok then fail("cargo build ok-update failed:\n" .. (b.stdout or "")) end
  local tool = path.join(root, "Tools/ok-update/target/release/ok-update.exe")

  say("2/3 manifest of " .. win(new))
  local mdir = path.join(root, "Saved/StudioRelease/manifests")
  path.mkdir(mdir, true)
  local mfile = path.join(mdir, a.tag .. ".json")
  local r = proc.run({ win(tool), "manifest", win(new), "--list", "package", "--package", a.tag, "--out", win(mfile) }, { capture = true, merge = true })
  if not r.ok then fail("manifest failed:\n" .. (r.stdout or "")) end
  io.write(r.stdout)
  path.write_bytes(path.join(new, "MANIFEST.json"), path.read_bytes(mfile))
  local full_zip = new .. ".zip"
  if path.is_file(full_zip) then
    say("adding MANIFEST.json to " .. win(full_zip))
    local z = proc.run({ seven, "a", "-tzip", "-mx=1", "-mmt=" .. a.zip_threads, win(full_zip), "MANIFEST.json" }, { cwd = new, capture = true, merge = true })
    if not z.ok then fail("7z a MANIFEST.json failed:\n" .. (z.stdout or "")) end
    local t = proc.run({ seven, "t", "-mmt=" .. a.zip_threads, win(full_zip) }, { capture = true, merge = true })
    if not t.ok then fail("7z t " .. win(full_zip) .. " failed:\n" .. (t.stdout or "")) end
  end

  if not a.old then say("no --old: no update package"); return end
  local old = json.decode(path.read_text(path.abs(a.old)))
  local name = ("Update-%s-to-%s"):format(old.package, a.tag)
  local out = path.join(path.parent(new), name)
  if path.exists(out) then fail("already there (remove it first): " .. win(out)) end
  say("3/3 " .. name)
  local m = proc.run({ win(tool), "make", "--old", win(path.abs(a.old)), "--new", win(mfile), "--new-root", win(new), "--out", win(out) },
    { capture = true, merge = true })
  if not m.ok then fail("make failed:\n" .. (m.stdout or "")) end
  io.write(m.stdout)
  if a.zip then
    local zip = out .. ".zip"
    if path.exists(zip) then fail("already there: " .. win(zip)) end
    local z = proc.run({ seven, "a", "-tzip", "-mx=1", "-mmt=" .. a.zip_threads, "-scsUTF-8", win(zip), "*" }, { cwd = out, capture = true, merge = true })
    if not z.ok then fail("7z a failed:\n" .. (z.stdout or "")) end
    local t = proc.run({ seven, "t", "-mmt=" .. a.zip_threads, win(zip) }, { capture = true, merge = true })
    if not t.ok then fail("7z t " .. win(zip) .. " failed:\n" .. (t.stdout or "")) end
    say("Update zip: " .. win(zip) .. " (" .. tostring(path.size(zip)) .. " bytes)")
  end
end

ok.main(main)
