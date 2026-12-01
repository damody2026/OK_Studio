-- Tools\lua\lua.exe Tools\tests\test_unreal_slot.lua   (from the project root)
-- The machine-wide slot arbiter (Tools/unreal_slot.lua) against a scratch slot folder: OK_UNREAL_SLOTS points it there
-- and OK_UNREAL_SLOTS_FAKE replaces the machine probes (free commit, the Unreal processes found: starts=<stamp>;…).
-- Nothing here touches the real slots or any process.
local ok = require "ok"
local T = ok.test.suite("unreal_slot")

local LUA = ok.path.abs("Tools/lua/lua.exe"):gsub("/", "\\")
local SLOT = ok.path.abs("Tools/unreal_slot.lua"):gsub("/", "\\")
local ROOT = (os.getenv("TEMP") or ".") .. "\\unreal_slot_test_" .. os.time() .. "_" .. math.random(1000, 9999)

local function sh(c) local p = io.popen(c); local o = p:read("a"):gsub("\r\n", "\n"); local _, _, code = p:close(); return o, code end
local function put(f, t) local h = assert(io.open(ROOT .. "\\" .. f, "w")); h:write(t); h:close() end
local function get(f) local h = io.open(ROOT .. "\\" .. f, "rb"); if not h then return nil end local s = h:read("a"):gsub("\r\n", "\n"); h:close(); return s end
local function exists(f) return get(f) ~= nil end
-- Runs the arbiter: stdout and stderr together unless split; nopath empties PATH so no PowerShell can start.
local function run(cmd, o)
  o = o or {}
  local env = 'set "OK_UNREAL_SLOTS=' .. ROOT .. '" && set "OK_UNREAL_SLOTS_FAKE=free=' .. (o.free or 200) .. ' starts=' .. (o.starts or "") .. ' ' .. (o.fake or "") .. '" && '
    .. (o.nopath and 'set "PATH=" && ' or "")
  local out, code = sh(env .. '"' .. LUA .. '" "' .. SLOT .. '" ' .. cmd .. (o.split and (' 2>"' .. ROOT .. '\\err.txt"') or " 2>&1"))
  return out, code, o.split and (get("err.txt") or "") or nil
end
local function stamp(t) return os.date("%Y-%m-%d %H:%M:%S", t) end
local function pstamp(t) return os.date("%Y%m%d%H%M%S", t) end
local NOW = os.time()

T:setup(function()
  sh('rmdir /s /q "' .. ROOT .. '" 2>nul')
  for _, d in ipairs({ "queue", "slot1", "slot2" }) do sh('mkdir "' .. ROOT .. '\\' .. d .. '"') end
end)
T:teardown(function() sh('rmdir /s /q "' .. ROOT .. '" 2>nul') end)

local function waiter(agent, need, age_min)
  put("queue\\" .. agent .. ".txt", agent .. " wait " .. stamp(NOW - (age_min or 0) * 60) .. "\n" .. (need and ("need " .. need .. "\n") or "")
    .. "since " .. (NOW - 180) .. "\n")
end
local DEAD_PID = "\npid 999999 20260101000000\n"

-- may-build -------------------------------------------------------------------------------------------------------

T:case("may_build_go_on_an_empty_board", function(t)
  local out, code = run("may-build"); t:eq(code, 0); t:contains(out, "go")
end)
T:case("may_build_waits_for_an_exclusive_holder", function(t)
  put("slot1\\owner.txt", "e-m measure " .. stamp(NOW) .. " [need 60]\n")
  local out, code = run("may-build"); t:eq(code, 3); t:contains(out, "e-m holds slot1 exclusively")
end)
T:case("may_build_waits_for_a_queued_exclusive_claim", function(t)
  waiter("e-m", 60)
  local out, code = run("may-build"); t:eq(code, 3); t:contains(out, "e-m is queued for the machine exclusively")
end)
T:case("may_build_goes_past_an_ordinary_or_stale_waiter", function(t)
  waiter("f-a"); waiter("e-old", 60, 20)
  local out, code = run("may-build"); t:eq(code, 0); t:contains(out, "go")
end)

-- status ----------------------------------------------------------------------------------------------------------

T:case("status_quiet_starts_no_process", function(t)
  -- with PATH empty a process lookup reads every pid as gone and removes the entry: it staying proves none ran
  put("queue\\e-gone.txt", "e-gone m " .. stamp(NOW) .. DEAD_PID .. "since " .. NOW .. "\n")
  local out, code = run("status --quiet", { nopath = true })
  t:eq(code, 0); t:contains(out, "process scan skipped (--quiet)"); t:truthy(exists("queue\\e-gone.txt"))
end)
T:case("status_full_does_scan", function(t) -- the negative control of the case above
  put("queue\\e-gone.txt", "e-gone m " .. stamp(NOW) .. DEAD_PID .. "since " .. NOW .. "\n")
  local out, code = run("status --full", { nopath = true })
  t:eq(code, 0); t:contains(out, "unreal processes:"); t:falsy(exists("queue\\e-gone.txt"))
end)
T:case("status_skips_the_scan_while_someone_measures_exclusively", function(t)
  put("slot1\\owner.txt", "e-m measure " .. stamp(NOW) .. " [need 60]\n")
  local out = run("status", { nopath = true })
  t:contains(out, "process scan skipped: e-m is measuring exclusively"); t:contains(out, "[exclusive measurement: builds wait]")
end)
T:case("status_tells_missing_empty_and_held_owner_files_apart", function(t)
  sh('rmdir /s /q "' .. ROOT .. '\\slot1"'); put("slot2\\owner.txt", "")
  local out = run("status --quiet")
  t:contains(out, "slot1: (free; no owner file yet)"); t:contains(out, "slot2: (free)\n")
end)

-- dead claims -----------------------------------------------------------------------------------------------------

local CLAIMED = NOW - 10 * 60
local LINE = "c-x test " .. stamp(CLAIMED)
local OWN = pstamp(CLAIMED + 30)     -- an Unreal started 30 s after the claim: its own
local OLDER = pstamp(CLAIMED - 60)   -- one started before the claim: not its own
local function absent_since(min_ago, line) put("slot1\\absent.txt", (line or LINE) .. "\n" .. (NOW - min_ago * 60) .. "\n") end

T:case("held_with_its_own_unreal_is_kept_and_the_sighting_cleared", function(t)
  put("slot1\\owner.txt", LINE .. "\n"); waiter("f-w"); absent_since(9)
  local out, code = run("status", { starts = OWN })
  t:eq(code, 0); t:eq(get("slot1\\owner.txt"), LINE .. "\n"); t:falsy(exists("slot1\\absent.txt"))
  t:not_contains(out, "released dead claim"); t:contains(out, "slot1: c-x test")
end)
T:case("a_dead_claim_seen_the_first_time_is_only_recorded", function(t)
  put("slot1\\owner.txt", LINE .. "\n"); waiter("f-w")
  run("status", { starts = OLDER })
  t:eq(get("slot1\\owner.txt"), LINE .. "\n"); t:truthy(exists("slot1\\absent.txt"))
end)
T:case("a_dead_claim_absent_long_enough_is_released_while_someone_waits", function(t)
  put("slot1\\owner.txt", LINE .. "\n"); waiter("f-w"); absent_since(6)
  local out, code = run("status", { starts = OLDER })
  t:eq(code, 0); t:eq(get("slot1\\owner.txt"), "")
  t:contains(out, "released dead claim: slot1 c-x held 10 min"); t:contains(out, "no process was stopped")
  -- the board itself keeps its lines
  t:contains(out, "slot1: (free)\n"); t:contains(out, "slot2: "); t:contains(out, "queue: f-w"); t:contains(out, "unreal processes: ")
end)
T:case("a_dead_claim_is_kept_when_nobody_waits", function(t)
  put("slot1\\owner.txt", LINE .. "\n"); absent_since(30)
  run("status", { starts = OLDER }); t:eq(get("slot1\\owner.txt"), LINE .. "\n")
end)
T:case("a_fresh_claim_is_kept", function(t)
  local fresh = "c-y test " .. stamp(NOW - 120)
  put("slot1\\owner.txt", fresh .. "\n"); waiter("f-w"); absent_since(6, fresh)
  run("status"); t:eq(get("slot1\\owner.txt"), fresh .. "\n")
end)
T:case("a_sighting_of_an_earlier_claim_does_not_count", function(t)
  put("slot1\\owner.txt", LINE .. "\n"); waiter("f-w"); put("slot1\\absent.txt", "old claim 2026-01-01 00:00:00\n1\n")
  run("status", { starts = OLDER })
  t:eq(get("slot1\\owner.txt"), LINE .. "\n"); t:contains(get("slot1\\absent.txt") or "", LINE)
end)
T:case("the_later_holders_game_does_not_cover_an_earlier_dead_claim", function(t)
  -- 2026-11-28: slot1 claimed and never used, slot2 claimed later and playing; the waiter's claim gets slot1
  local later = "c-z busy " .. stamp(CLAIMED + 60)
  put("slot1\\owner.txt", LINE .. "\n"); put("slot2\\owner.txt", later .. "\n"); absent_since(6)
  local out, code, err = run("claim f-w test", { starts = pstamp(CLAIMED + 90), split = true })
  t:eq(code, 0); t:eq(out, "slot1\n") -- stdout stays the answer scripts read
  t:contains(err, "released dead claim: slot1 c-x")
  t:truthy((get("slot1\\owner.txt") or ""):find("^f%-w ")); t:eq(get("slot2\\owner.txt"), later .. "\n")
end)
T:case("two_holders_with_a_game_each_are_both_kept", function(t)
  local later = "c-z busy " .. stamp(CLAIMED + 60)
  put("slot1\\owner.txt", LINE .. "\n"); put("slot2\\owner.txt", later .. "\n"); waiter("f-w"); absent_since(6)
  local out = run("status", { starts = pstamp(CLAIMED + 90) .. ";" .. pstamp(CLAIMED + 300) })
  t:eq(get("slot1\\owner.txt"), LINE .. "\n"); t:eq(get("slot2\\owner.txt"), later .. "\n"); t:not_contains(out, "released dead claim")
end)
T:case("may_build_releases_a_dead_exclusive_holder_and_goes", function(t)
  put("slot1\\owner.txt", LINE .. " [need 60]\n"); waiter("f-w"); absent_since(6, LINE .. " [need 60]")
  local out, code = run("may-build", { starts = OLDER })
  t:eq(code, 0); t:contains(out, "released dead claim"); t:contains(out, "go\n"); t:eq(get("slot1\\owner.txt"), "")
end)

-- why a claim waits (2026-12-01) -----------------------------------------------------------------------------------
-- Two free slots and the head of the queue waiting 10 min: free commit was under 35 + 25 GB, and neither claim --wait
-- nor status said so.

T:case("a_free_slot_goes_to_the_queue_head_at_once", function(t)
  local w0 = os.time()
  local out, code = run('claim c-a "x" --wait', { split = true })
  t:eq(code, 0); t:eq(out, "slot1\n"); t:truthy(os.time() - w0 <= 10, "granted on the first attempt, not after a poll")
  t:falsy(exists("queue\\c-a.txt"))
end)
T:case("a_claim_held_back_by_commit_says_why", function(t)
  local out, code = run('claim c-a "x"', { free = 40 })
  t:eq(code, 2); t:contains(out, "queued: only 40 GB commit free, need 37 + 8 left over")
  t:contains(get("queue\\c-a.txt") or "", "\nwhy only 40 GB commit free")
  local board = run("status --full", { free = 40 })
  t:contains(board, "c-a [waiting: only 40 GB commit free"); t:contains(board, "no claim is granted now")
end)
T:case("a_waiter_behind_a_higher_rank_says_who", function(t)
  waiter("f-yvonne")
  local out, code = run('claim c-conquest "x"')
  t:eq(code, 2); t:contains(out, "f-yvonne has higher priority")
  t:contains(run("status --full"), "c-conquest [waiting: f-yvonne has higher priority")
end)
T:case("a_zombie_entry_expires", function(t)
  waiter("fg-old", nil, 31); waiter("fg-recent", nil, 20)
  local board = run("status --full")
  t:falsy(board:find("fg-old", 1, true), "gone from the board"); t:falsy(exists("queue\\fg-old.txt"), "31 min without a refresh: removed")
  t:truthy(exists("queue\\fg-recent.txt"), "20 min: shown stale, kept")
end)

-- the commit gate, measured (2026-12-02): one Unreal running leaves this machine 48-50 GB free, and MAX_UNREAL allows a
-- second, so a second claim at that level must be granted (35 + 25 = 60 never let it through)
T:case("with_one_unreal_running_a_second_claim_is_granted", function(t)
  put("slot1\\owner.txt", LINE .. "\n")
  local out, code = run('claim c-b "x"', { starts = OWN, free = 48 })
  t:eq(code, 0); t:eq(out, "slot2\n")
end)
T:case("with_both_slots_held_a_third_claim_waits", function(t)
  put("slot1\\owner.txt", LINE .. "\n"); put("slot2\\owner.txt", "f-y two " .. stamp(CLAIMED) .. "\n")
  local out, code = run('claim c-b "x"', { starts = OWN .. ";" .. OWN, free = 100 })
  t:eq(code, 2); t:contains(out, "queued: ")
end)
T:case("too_little_commit_still_says_so", function(t)
  put("slot1\\owner.txt", LINE .. "\n")
  local out, code = run('claim c-b "x"', { starts = OWN, free = 44 })
  t:eq(code, 2); t:contains(out, "only 44 GB commit free, need 37 + 8 left over")
end)

-- A waiter reads the settings every round (2026-12-02: one started before the threshold changed kept the old value and
-- blocked everyone behind it until it was restarted). The script is copied so the test can change a setting while a
-- claim --wait runs from it.
T:case("a_running_waiter_uses_a_changed_threshold_on_its_next_round", function(t)
  local copy = ROOT .. "\\slot_copy.lua"
  local src = assert(io.open(SLOT, "rb")); local text = src:read("a"); src:close()
  local function write(s) local h = assert(io.open(copy, "wb")); h:write(s); h:close() end
  write(text)
  local env = 'set "OK_UNREAL_SLOTS=' .. ROOT .. '" && set "OK_UNREAL_SLOTS_FAKE=free=40 starts=" && set "OK_UNREAL_SLOTS_POLL_S=1" && '
  -- os.execute, not popen: a popen would wait for the background waiter to close the pipe
  os.execute('start "" /b cmd /c "' .. env .. '"' .. LUA .. '" "' .. copy .. '" claim c-w "x" --wait >"' .. ROOT .. '\\w.out" 2>"' .. ROOT .. '\\w.err""')
  local function wait_for(f, s, secs)
    local d = os.time() + secs
    repeat local v = get(f) or ""; if v:find(s, 1, true) then return v end; sh("ping -n 2 127.0.0.1 >nul") until os.time() > d
    return get(f) or ""
  end
  t:contains(wait_for("w.err", "need 37 + 8", 30), "waiting: only 40 GB commit free, need 37 + 8")
  t:falsy((get("w.out") or ""):find("slot", 1, true), "40 < 45: not granted yet")
  write((text:gsub("local RESERVE_GB = 8", "local RESERVE_GB = 2", 1)))
  local got = wait_for("w.out", "slot1", 30)
  -- whatever happened, end the waiter: its next round answers "slot9" and it leaves
  if not got:find("slot1", 1, true) then write('io.write("slot9\\n") os.exit(0)\n'); wait_for("w.out", "slot9", 10) end
  t:contains(got, "slot1", "granted once the reserve changed under the running waiter")
end)

-- editor locks (may-build) -----------------------------------------------------------------------------------------
-- Run from the project root, so the caller's checkout is this one.
local HERE = ok.path.abs("."):gsub("\\", "/")
local function editor(min_ago, project) return pstamp(NOW - min_ago * 60) .. "@" .. project end

T:case("may_build_waits_for_an_editor_of_this_checkout", function(t)
  local out, code = run("may-build", { fake = "editors=" .. editor(3, HERE) })
  t:eq(code, 3); t:contains(out, "wait: an Unreal editor of this checkout runs"); t:contains(out, "LNK1104")
  t:contains(out, "may-build --game-only")
end)
T:case("may_build_game_only_goes_past_that_editor", function(t)
  local out, code = run("may-build --game-only", { fake = "editors=" .. editor(3, HERE) })
  t:eq(code, 0); t:eq(out, "go\n")
end)
T:case("an_editor_of_another_checkout_does_not_block", function(t)
  local out, code = run("may-build", { fake = "editors=" .. editor(3, "E:/OpenKoikatsu") })
  t:eq(code, 0); t:eq(out, "go\n")
end)
T:case("a_packaged_game_does_not_block", function(t)
  local out, code = run("may-build", { starts = pstamp(NOW - 120) })
  t:eq(code, 0); t:eq(out, "go\n")
end)
T:case("an_editor_without_a_project_only_warns", function(t)
  local out, code, err = run("may-build", { fake = "editors=" .. editor(3, "-"), split = true })
  t:eq(code, 0); t:eq(out, "go\n"); t:contains(err, "without a project on its command line")
end)
T:case("the_editor_is_named_with_its_slot_holder", function(t)
  put("slot1\\owner.txt", "f-r reader " .. stamp(NOW - 5 * 60) .. "\n")
  local out, code = run("may-build", { fake = "editors=" .. editor(4, HERE) })
  t:eq(code, 3); t:contains(out, "f-r (slot1)")
end)
T:case("may_build_tree_option_picks_the_checkout", function(t)
  local out, code = run("may-build --tree E:/OpenKoikatsu", { fake = "editors=" .. editor(3, "E:/OpenKoikatsu") })
  t:eq(code, 3); t:contains(out, "an Unreal editor of this checkout runs")
end)

T:run()
