-- ok-update apply moves the cards an older reader saved inside its stage (<stage>/Windows/OpenKoikatsu/Saved/EditedCards)
-- into <package root>/MyCards, only when the new version ships MyCards/README.txt (it is the version that reads MyCards),
-- never over a card already there (Tools/ok-update/src/main.rs move_saved_cards, Docs/PACKAGE_UPDATE.md).
--
-- Builds two tiny packages in a scratch folder, makes the update between them and applies it:
--   with the README   a.png moves, b.png (already in MyCards, same bytes) goes, c.png (same name, other bytes) arrives
--                     as "c (2).png" beside the player's own c.png, EditedCards is gone, a rerun changes nothing;
--   without it        the cards stay in the new stage's EditedCards and MyCards is not made.
--
--   Tools\lua\lua.exe Tools\tests\test_ok_update_mycards.lua [--exe <ok-update.exe>]
local ok = require("ok")
local path, proc, json = ok.path, ok.proc, ok.json

local function main(argv)
  local root = ok.root
  local exe = path.join(root, "Tools/ok-update/target/release/ok-update.exe")
  for i = 1, #argv do if argv[i] == "--exe" then exe = argv[i + 1] end end
  if not path.is_file(exe) then error("no " .. exe .. " (cargo build --release in Tools/ok-update)", 0) end
  local scratch = path.join(root, "Saved/Tests/ok-update-mycards")
  if path.exists(scratch) then path.rmtree(scratch) end
  path.mkdir(scratch, true)
  local failures = 0
  local function check(cond, what) print((cond and "  ok    " or "  FAIL  ") .. what); if not cond then failures = failures + 1 end end
  local function put(p, text) path.mkdir(path.parent(p), true); path.write_text(p, text) end
  local function read(p) return path.is_file(p) and path.read_text(p) or nil end
  local function run(args)
    local r = proc.run(args, { capture = true, merge = true })
    return r.code, r.stdout or ""
  end

  -- one package folder: PACKAGE.json listing its files, OKStudio.cmd, a stage with an exe
  local function package(dir, name, stage, extra)
    local files = { "OKStudio.cmd", "Saved/StreetSocial/Build/" .. stage .. "/Windows/OpenKoikatsu/Binaries/Win64/OpenKoikatsu.exe" }
    put(path.join(dir, files[1]), "@echo off\r\n")
    put(path.join(dir, files[2]), name .. " exe")
    for rel, text in pairs(extra or {}) do put(path.join(dir, rel), text); files[#files + 1] = rel end
    put(path.join(dir, "PACKAGE.json"), json.encode({ package = name, stage = stage, files = files }))
  end

  local function scenario(label, with_readme)
    print(label)
    local d = path.join(scratch, label)
    local old, new, upd, inst = path.join(d, "old"), path.join(d, "new"), path.join(d, "upd"), path.join(d, "inst")
    package(old, "Old", "old.stage")
    package(new, "New", "new.stage", with_readme and { ["MyCards/README.txt"] = "cards live here" } or nil)
    -- the installed old version, with what a player of the old reader has: three saved cards in the stage, and a
    -- MyCards of their own holding b.png (same bytes as the saved one) and c.png (other bytes than the saved one)
    package(inst, "Old", "old.stage")
    local saved = path.join(inst, "Saved/StreetSocial/Build/old.stage/Windows/OpenKoikatsu/Saved/EditedCards")
    put(path.join(saved, "a.png"), "card A")
    put(path.join(saved, "b.png"), "card B")
    put(path.join(saved, "c.png"), "card C saved")
    put(path.join(inst, "MyCards/b.png"), "card B")
    put(path.join(inst, "MyCards/c.png"), "card C the player's own")
    local om, nm = path.join(d, "old.json"), path.join(d, "new.json")
    for _, e in ipairs({ { old, om }, { new, nm } }) do
      local code, out = run({ exe, "manifest", e[1], "--out", e[2] })
      if code ~= 0 then error("manifest failed:\n" .. out, 0) end
    end
    local code, out = run({ exe, "make", "--old", om, "--new", nm, "--new-root", new, "--out", upd })
    if code ~= 0 then error("make failed:\n" .. out, 0) end
    -- what extracting the update zip into the installation does
    for _, rel in ipairs({ "_update", "UPDATE.cmd", "README-UPDATE.txt" }) do
      local src = path.join(upd, rel)
      if path.is_dir(src) then path.copytree(src, path.join(inst, rel)) elseif path.is_file(src) then path.copy(src, path.join(inst, rel)) end
    end
    local apply = { exe, "apply", "--root", inst, "--update", path.join(inst, "_update") }
    local acode, aout = run(apply)
    check(acode == 0, "apply exits 0 (got " .. tostring(acode) .. ")")
    if acode ~= 0 then print(aout) end
    local my = path.join(inst, "MyCards")
    local now = path.join(inst, "Saved/StreetSocial/Build/new.stage/Windows/OpenKoikatsu/Saved/EditedCards")
    check(read(path.join(my, "b.png")) == "card B", "MyCards/b.png kept as it was")
    check(read(path.join(my, "c.png")) == "card C the player's own", "the player's own MyCards/c.png untouched")
    if with_readme then
      check(read(path.join(my, "a.png")) == "card A", "a.png moved to MyCards")
      check(read(path.join(my, "c (2).png")) == "card C saved", "the saved c.png arrived as 'c (2).png'")
      check(not path.exists(path.join(my, "b (2).png")), "no second copy of b.png")
      check(not path.exists(now) and not path.exists(saved), "no EditedCards left in either stage")
      check(aout:find("MyCards", 1, true) ~= nil, "the result says the cards are in MyCards")
      local rcode = run(apply)
      local names = path.list(my); table.sort(names)
      check(rcode == 0 and table.concat(names, ",") == "README.txt,a.png,b.png,c (2).png,c.png", "a rerun exits 0 and changes nothing (" .. table.concat(names, ",") .. ")")
    else
      check(read(path.join(now, "a.png")) == "card A" and read(path.join(now, "c.png")) == "card C saved", "without the README the cards stay in the new stage's EditedCards")
      check(not path.exists(path.join(my, "a.png")), "and nothing moves into MyCards")
    end
  end

  scenario("with-readme", true)
  scenario("without-readme", false)
  if failures > 0 then print(("%d check(s) failed"):format(failures)); return 1 end
  print("all checks passed")
  return 0
end

ok.main(main, arg or {})
