-- street_stage.remove_stage: a stage's junctions are removed, never followed, and the stage is deleted only while every
-- junction's target is unchanged. Builds fake stages under Saved/Tests with a junction into a temporary folder.
--   Tools\lua\lua.exe Tools\tests\test_street_stage_remove.lua
-- Case 1: the stage goes, the junction's target stays with the same files.
-- Case 2 (the guard has to fire): the target changes between removing the junction and the check (opts.after_unlink)
--   => remove_stage stops, says why, and the stage folder is left.
-- Case 3 (control: what the guard protects against): a plain delete that follows the junction (rmdir /s /q on the
--   folder above it) empties the target; this shows the fixture's junction is a real one into the target.
package.path = "Tools/?.lua;" .. package.path
local ok = require "ok"
local path, proc = ok.path, ok.proc
local stage_lib = require "street_stage"

local root = path.join(ok.root, "Saved/Tests/street_stage_remove_" .. os.time())
local fails = 0
local function check(cond, what) print((cond and "PASS " or "FAIL ") .. what); if not cond then fails = fails + 1 end end
local function junction(link, target)
  local r = proc.run({ "cmd", "/c", "mklink", "/J", (link:gsub("/", "\\")), (target:gsub("/", "\\")) }, { quiet = true })
  assert(r.ok, "mklink /J failed: " .. link)
end
local function fixture(name)
  local target = path.join(root, name .. "_target")
  path.mkdir(path.join(target, "sub"))
  path.write_text(path.join(target, "a.txt"), "a")
  path.write_text(path.join(target, "sub/b.txt"), "bb")
  local stage = path.join(root, name .. ".stage")
  path.mkdir(path.join(stage, "Windows/Engine"))
  path.write_text(path.join(stage, "stage.json"), "{}")
  junction(path.join(stage, "Windows/Engine/Binaries"), target)
  return stage, target
end

-- Case 1
local stage, target = fixture("one")
local before = stage_lib.fingerprint(target)
local done, why = stage_lib.remove_stage(stage)
check(done == true, "case 1: remove_stage succeeds (" .. tostring(why) .. ")")
check(not path.exists(stage), "case 1: the stage folder is gone")
check(path.is_file(path.join(target, "a.txt")) and path.is_file(path.join(target, "sub/b.txt")), "case 1: the junction's target still has its files")
check(stage_lib.fingerprint(target) == before, "case 1: the target's fingerprint is unchanged (" .. before .. ")")

-- Case 2: the guard fires
stage, target = fixture("two")
done, why = stage_lib.remove_stage(stage, { after_unlink = function() path.write_text(path.join(target, "added.txt"), "x") end })
check(done == nil, "case 2: remove_stage stops when a target changed")
check(type(why) == "string" and why:find("changed", 1, true) ~= nil, "case 2: it says why: " .. tostring(why))
check(path.is_dir(stage), "case 2: the stage folder is left")

-- Case 3: control, a delete that follows the junction empties the target
stage, target = fixture("three")
proc.run({ "cmd", "/c", "rmdir", "/s", "/q", (path.join(stage, "Windows/Engine/Binaries/sub"):gsub("/", "\\")) }, { quiet = true })
check(not path.exists(path.join(target, "sub/b.txt")), "case 3 (control): deleting through the junction removes the target's files")
proc.run({ "cmd", "/c", "rmdir", (path.join(stage, "Windows/Engine/Binaries"):gsub("/", "\\")) }, { quiet = true })

-- Clean up the fixtures (no junctions are left under root now).
check(#stage_lib.links_under(root) == 0, "cleanup: no junction left under the test folder")
if #stage_lib.links_under(root) == 0 then path.rmtree(root) end
print(fails == 0 and "ALL PASS" or (fails .. " FAILED"))
os.exit(fails == 0 and 0 or 1)
