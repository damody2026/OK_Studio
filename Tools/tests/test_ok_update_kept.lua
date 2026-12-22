-- ok-update apply over an installation the player changed (Tools/ok-update/src/main.rs, step 8's check of every file):
--   a settings file both versions ship with the same content, edited by the player -> kept, listed, exit 0;
--   a file gone, a damaged program file, an emptied or garbled settings file       -> named, exit 1.
-- 2026-12-22: Config/UncensorSelector.cfg was kept correctly, and then the update said "does not match, get the full
-- package" and exited 1.
--
--   Tools\lua\lua.exe Tools\tests\test_ok_update_kept.lua [--exe <ok-update.exe>]
local ok = require("ok")
local path, proc, json = ok.path, ok.proc, ok.json

local STAGE_EXE = "Saved/StreetSocial/Build/Studio.stage/Windows/OpenKoikatsu/Binaries/Win64/OpenKoikatsu.exe"
local CFG, DATA, BIN = "Config/UncensorSelector.cfg", "Config/Same.json", "Tools/same.dll"
local PNG = "\137PNG\r\n\26\n" .. "pixels" .. "\0\0\0\0IEND\174\66\96\130"

local function main(argv)
  local root = ok.root
  local exe = path.join(root, "Tools/ok-update/target/release/ok-update.exe")
  for i = 1, #argv do if argv[i] == "--exe" then exe = argv[i + 1] end end
  if not path.is_file(exe) then error("no " .. exe .. " (cargo build --release in Tools/ok-update)", 0) end
  local scratch = path.join(root, "Saved/Tests/ok-update-kept")
  if path.exists(scratch) then path.rmtree(scratch) end
  path.mkdir(scratch, true)
  local failures = 0
  local function check(cond, what) print((cond and "  ok    " or "  FAIL  ") .. what); if not cond then failures = failures + 1 end end
  local function put(p, bytes) path.mkdir(path.parent(p), true); path.write_bytes(p, bytes) end
  local function run(args) local r = proc.run(args, { capture = true, merge = true }); return r.code, r.stdout or "" end

  local function package(dir, name)
    local files = { "OKStudio.cmd", STAGE_EXE, CFG, DATA, BIN, "Content/card.png" }
    put(path.join(dir, files[1]), "@echo off\r\n")
    put(path.join(dir, STAGE_EXE), name .. " exe")
    put(path.join(dir, CFG), "[General]\nBody = default\n")
    put(path.join(dir, DATA), '{"a": 1}')
    put(path.join(dir, BIN), "MZ\0\0same in both")
    put(path.join(dir, "Content/card.png"), PNG)
    put(path.join(dir, "PACKAGE.json"), json.encode({ package = name, stage = "Studio.stage", files = files }))
  end
  local old, new, upd = path.join(scratch, "old"), path.join(scratch, "new"), path.join(scratch, "upd")
  package(old, "Old"); package(new, "New")
  local om, nm = path.join(scratch, "old.json"), path.join(scratch, "new.json")
  for _, args in ipairs({ { exe, "manifest", old, "--out", om }, { exe, "manifest", new, "--out", nm },
    { exe, "make", "--old", om, "--new", nm, "--new-root", new, "--out", upd } }) do
    local code, out = run(args)
    if code ~= 0 then error(args[2] .. " failed:\n" .. out, 0) end
  end

  -- change(inst): what happened to the installed old version before the update; kept / named: paths the result must list
  local function scenario(label, change, want, kept, named)
    print(label)
    local inst = path.join(scratch, "inst-" .. label)
    package(inst, "Old"); change(inst)
    local before = path.is_file(path.join(inst, CFG)) and path.read_bytes(path.join(inst, CFG)) or nil
    path.copytree(path.join(upd, "_update"), path.join(inst, "_update"))
    for round = 1, 2 do -- running it again must say the same
      if round == 2 and want ~= 0 then break end
      local code, out = run({ exe, "apply", "--root", inst, "--update", path.join(inst, "_update") })
      check(code == want, ("run %d exits %d (got %s)"):format(round, want, tostring(code)))
      local at = out:find("保留了你改過的", 1, true)
      local broken = out:find("不見了或損壞", 1, true)
      check((at ~= nil) == (#kept > 0), "says it kept the player's files only when there are some")
      check((broken ~= nil) == (#named > 0), "says files are missing or damaged only when there are some")
      for _, p in ipairs(kept) do check(at and out:sub(at, broken or -1):find(p, 1, true) ~= nil, "kept list has " .. p) end
      for _, p in ipairs(named) do check(broken and out:sub(broken):find(p, 1, true) ~= nil, "broken list has " .. p) end
      check((out:find("完整包", 1, true) ~= nil) == (#named > 0), "sends the player to the full package only for the broken ones")
    end
    local after = path.is_file(path.join(inst, CFG)) and path.read_bytes(path.join(inst, CFG)) or nil
    check(after == before, "the settings file is as the player left it")
    check(path.read_bytes(path.join(inst, STAGE_EXE)) == "New exe", "the new version's exe is in")
  end

  local EDIT = "[General]\nBody = mine\n"
  scenario("untouched", function() end, 0, {}, {})
  scenario("edited", function(i)
    put(path.join(i, CFG), EDIT); put(path.join(i, DATA), '{"a": 2}')
    put(path.join(i, "Content/card.png"), (PNG:gsub("pixels", "my own pixels")))
  end, 0, { CFG, DATA, "Content/card.png" }, {})
  scenario("missing", function(i) path.remove(path.join(i, CFG)) end, 1, {}, { CFG })
  scenario("damaged-dll", function(i) put(path.join(i, BIN), "MZ\0\0other") end, 1, {}, { BIN })
  scenario("emptied-cfg", function(i) put(path.join(i, CFG), "") end, 1, {}, { CFG })
  scenario("zeroed-cfg", function(i) put(path.join(i, CFG), ("\0"):rep(24)) end, 1, {}, { CFG })
  scenario("cut-json", function(i) put(path.join(i, DATA), '{"a": ') end, 1, {}, { DATA })
  scenario("cut-png", function(i) put(path.join(i, "Content/card.png"), PNG:sub(1, 12)) end, 1, {}, { "Content/card.png" })
  scenario("edited-and-damaged", function(i) put(path.join(i, CFG), EDIT); put(path.join(i, BIN), "MZ\0\0other") end, 1, { CFG }, { BIN })
  if failures > 0 then print(("%d check(s) failed"):format(failures)); return 1 end
  print("all checks passed")
  return 0
end

ok.main(main, arg or {})
