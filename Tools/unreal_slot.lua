-- Machine-wide Unreal slots shared by every agent and checkout (C:, E:, F:): at most two Unreal processes at once.
-- ONLY C:\portable\OpenKoikatsu\Tools\unreal_slot.lua arbitrates; the E/F copies forward to it (see ARBITER). When the
-- trees are merged, C's version of this file wins: never resolve a conflict here with an E/F side. After a merge run
-- Tools\lua\lua.exe Tools\tests\test_unreal_slot.lua: the dead-claim cases (2026-11-28) must still pass.
-- slotN\owner.txt names who holds a slot (first word = agent), queue\<agent>.txt says who is waiting.
--
--   Tools\lua\lua.exe Tools\unreal_slot.lua claim <agent> "<what for>" [--wait] [--need-gb N] [--lane <name>]
--                                                                      take a free slot, else stay queued (exit 2)
--   Tools\lua\lua.exe Tools\unreal_slot.lua release <agent>                       give back the agent's slots and queue entry
--   Tools\lua\lua.exe Tools\unreal_slot.lua yield <agent>                         exit 3 when someone of higher priority waits
--   Tools\lua\lua.exe Tools\unreal_slot.lua status [--quiet | --full]
--        --quiet reads the slot and queue files only (no process scan, no PowerShell); without a flag the scan is
--        skipped while an exclusive measurement ([need >= 60]) holds a slot; --full always scans. Glance with --quiet.
--   Tools\lua\lua.exe Tools\unreal_slot.lua may-build [--game-only] [--tree <checkout>]   exit 0 go, exit 3 wait
--        scans the machine: ask it once, right before a build starts. A session that is waiting does not poll it.
--        Also waits while an Unreal editor of the caller's checkout (the working folder's, or --tree) runs: it locks
--        that checkout's module DLLs and the editor target fails LNK1104. --game-only: only the game target is built.
--   A claim nobody uses is given back while someone waits: held 5 min and no Unreal of its own seen for 5 min in a
--   row (see reap_dead_claims_locked; only the claim is released, no process is stopped). Launch right after claiming.
--   Tests: Tools\lua\lua.exe Tools\tests\test_unreal_slot.lua
--
-- claim only succeeds when no agent of higher priority is queued, a slot is free, fewer than two Unreal processes of
-- slot holders run (those started since the earliest current claim; an older one, e.g. the user's own game, does not
-- count here), fewer than three run in all, and enough commit is free (default 37 GB, --need-gb N, plus 8 GB left
-- over); --need-gb 60 or more also needs every other slot free and keeps the others closed while held. Checks and the
-- write run under a machine-wide lock (ROOT\claim.lock) so two claims never both pass. It re-reads owner.txt after writing (another agent may have written the same slot) and leaves the queue in the
-- same step, so a stale queue file never makes a lower-priority agent wait for someone who already runs.
-- A queue entry stops counting once its claim --wait process has ended (pid + start time in the entry) or it was not
-- refreshed for 15 minutes (claim --wait refreshes it every poll; a one-shot claim on every call). Ranks match the
-- longest listed name that is the agent or a "-" prefix of it (f-yvonne-q1 ranks as f-yvonne).
local ok = require "ok"
local path, proc = ok.path, ok.proc

local ROOT = os.getenv("OK_UNREAL_SLOTS") or "C:/portable/OpenKoikatsu/Saved/UnrealSlots"
-- Slot arbitration runs only from the C checkout's copy: E:/F: carry their own copies of this script, and an older copy
-- does not take the claim lock or know the lending rules (2026-11-18: E/F claims stayed blocked by rules they lacked).
local ARBITER = "C:/portable/OpenKoikatsu/Tools/unreal_slot.lua"
local ARBITER_LUA = "C:/portable/OpenKoikatsu/Tools/lua/lua.exe"
local SELF = path.abs(arg[0] or "")
-- The lane (-OKLane / ok-game-mcp's `lane`) the holder launches its Unreal under, recorded as " [lane=<name>]" on the
-- owner line by `claim --lane`. ok-game-mcp's launch guard compares the caller's lane with it, so the agent that holds
-- the slot can start its own game while everyone else is refused: without it the guard could only infer exclusivity
-- from "one agent holds two slots" and so refused the measurer itself (2026-11-19).
local LANE
-- A copy that is not the arbiter FORWARDS and never answers. It used to print a warning and then answer anyway, which
-- is worse than refusing: the caller got an answer, so nobody read the warning, and an out-of-date copy's answer looks
-- exactly like the arbiter's (2026-11-19: `may-build` was asked through the F copy for days). Exit code and output are
-- the arbiter's own, so `claim`'s exit 2 (queued) and `yield`'s exit 3 keep working through the forward; exit 4 means
-- the arbiter could not be reached, which is NOT "go".
if not os.getenv("OK_UNREAL_SLOTS") and SELF:lower() ~= ARBITER:lower() then
  if not path.is_file(ARBITER) or not path.is_file(ARBITER_LUA) then
    io.stderr:write("error: slots are arbitrated by " .. ARBITER .. ", which this machine does not have"
      .. " (this copy: " .. SELF .. "). Not answering from an out-of-date copy.\n")
    os.exit(4)
  end
  local argv = { ARBITER_LUA, ARBITER }
  for i = 1, #arg do argv[#argv + 1] = arg[i] end
  -- No capture: the arbiter's stdout/stderr go straight to this caller's, so the answer is byte for byte its own.
  local forwarded = proc.run(argv)
  if not forwarded.code or forwarded.code < 0 then
    io.stderr:write("error: cannot run " .. ARBITER .. ": " .. tostring(forwarded.error) .. "\n")
    os.exit(4)
  end
  os.exit(forwarded.code)
end
local SLOTS = 2
-- claim also waits until this much commit is free; pass --need-gb 105 before opening the editor on UniversityCityWP.
-- Measured, not guessed (2026-12-02; the old 35 had no recorded source): the street game's own private-commit peak over
-- 67 runs of 2026-11-30..12-01 (OKMem lines in Saved/StreetSocial/Play-*/game.log) was 29.1 GB at most (p95 27.0,
-- mean 22.8), and its ok-tts adds 4.5 GB (measured 12-02). 33.6 GB x 1.1 = 37. A card reader is smaller (UnrealEditor
-- -game reader peak 13.1 GB + ok-tts 4.5, measured 12-02) and may pass --need-gb 20; OK Studio's 8806-object scene is
-- 9-11 GB (Docs/OK_STUDIO_SCENE_LOAD_PERF_20261117.md).
local DEFAULT_NEED_GB = 37
-- A claim needing this much or more (the WP editor) takes the whole machine: it waits until no other slot is held, and
-- while it holds its slot nobody else gets one (2026-11-10: a game claimed beside the 56 GB editor, free commit fell to 7 GB).
local EXCLUSIVE_GB = 60
-- Unreal processes on the whole machine: the two slots plus one game the user runs themselves (the user's rule).
local MAX_UNREAL = SLOTS + 1
-- A new slot also leaves this much commit free beyond its --need-gb; exclusive claims (>= EXCLUSIVE_GB) run alone and
-- check --need-gb only. 25 until 2026-12-02: with one Unreal running this machine has 48-50 GB free, so 35 + 25 let no
-- second claim through while MAX_UNREAL allows two (the arbiter ran single-handed). The floor, measured: free commit fell
-- to 0.5 GB on 12-01 21:12 (two Unreal + ok-tts, Play-20261201T211209) and the page file grew (limit 133.6 -> 160 GB)
-- with no crash; the failures on record came at the limit itself (10-26: a 716 MB allocation failed with the page file
-- capped; 11-08: two 97 GB WP editors left 2 GB). The need above already carries a 10% margin over the peak, so the
-- reserve only has to keep the machine off that floor: 8 GB.
local RESERVE_GB = 8
-- f-sceneload ranks first since 2026-11-18: the user named 開場景卡片優化 the top-priority line, and at rank 9 it sat behind four agents.
-- Lower runs first; agents not listed rank after these.
local PRIORITY = { ["f-sceneload"] = -20, ["e-cardload"] = -25, ["f-yvonne"] = -11, ["c-lowspec"] = -9, ["e-120fps"] = -5, ["e-120fps-quiet"] = -5, ["f-cover"] = -3, ["c-street-city"] = -1, ["c-conquest"] = 0, FStyle = 1, ["e-galgame"] = 2, ["e-fork"] = 2, ["e-fork-2"] = -24, F = 3, ["e-okcard"] = 4 }

-- Agent names carry suffixes (f-yvonne-q1, e-fork-2): the longest listed name that equals the agent or is a "-"
-- prefix of it gives the rank, so f-yvonne-q1 ranks as f-yvonne (2026-11-16: exact lookup left it at 9, behind e-120fps).
local function rank(agent)
  local best, len = nil, -1
  for name, r in pairs(PRIORITY) do
    if (agent == name or agent:sub(1, #name + 1) == name .. "-") and #name > len then best, len = r, #name end
  end
  return best or 9
end
-- A queue entry counts only while its waiter lives: claim --wait writes its process (pid + start time) and refreshes the
-- timestamp on every poll; an entry whose process is gone, or not refreshed for this long, no longer blocks anyone
-- (2026-11-16: a dead e-120fps entry kept both slots empty for half an hour with five agents waiting).
local QUEUE_STALE_MIN = 15
-- A test run holds a slot for at most this long: past it, whoever is queued gets the machine (2026-11-15, the user's rule).
local MAX_HOLD_MIN = 20
local function owner_file(i) return path.join(ROOT, "slot" .. i, "owner.txt") end
local function queue_file(agent) return path.join(ROOT, "queue", agent .. ".txt") end
local function now() return os.date("%Y-%m-%d %H:%M:%S") end

local function owner(i)
  local f = owner_file(i)
  if not path.is_file(f) then return nil end
  local text = path.read_text(f) or ""
  return text:match("^%s*(%S+)"), text
end

-- Unreal processes on the machine (editor, commandlet, packaged game, city build); the launcher stub at a stage root
-- (…\Windows\OpenKoikatsu.exe) only starts the real one and is not counted.
-- Returns the start times ("yyyyMMddHHmmss") of those processes.
local function unreal_starts()
  local out = proc.output({ "powershell", "-NoProfile", "-Command",
    "Get-CimInstance Win32_Process | ?{$_.Name -match '^(UnrealEditor(-Cmd)?|OpenKoikatsu|StreetSocialCity(-Cmd)?)\\.exe$'} | " ..
    "%{ $_.CreationDate.ToString('yyyyMMddHHmmss') + ' ' + $_.ExecutablePath }" }) or ""
  local list = {}
  for start, exe in out:gmatch("(%d+) ([^\r\n]+)") do
    if not exe:lower():match("\\windows\\[^\\]+%.exe$") then list[#list + 1] = start end
  end
  return list
end

-- The same Unreal processes as unreal_starts with what may-build needs: { pid, start, exe, project } where project is
-- the folder of the .uproject on the command line (nil when none is given) and editor is true for UnrealEditor(-Cmd),
-- the ones that load this tree's own module DLLs (a packaged game runs from its stage and locks none of them).
local function unreal_procs()
  local out = proc.output({ "powershell", "-NoProfile", "-Command",
    "Get-CimInstance Win32_Process | ?{$_.Name -match '^(UnrealEditor(-Cmd)?|OpenKoikatsu|StreetSocialCity(-Cmd)?)\\.exe$'} | " ..
    "%{ '' + $_.ProcessId + '|' + $_.CreationDate.ToString('yyyyMMddHHmmss') + '|' + $_.ExecutablePath + '|' + $_.CommandLine }" }, { check = false }) or ""
  local list = {}
  for pid, start, exe, cmd in out:gmatch("(%d+)|(%d+)|([^|\r\n]*)|([^\r\n]*)") do
    if not exe:lower():match("\\windows\\[^\\]+%.exe$") then
      local uproject = cmd:match('"([^"]-%.uproject)"') or cmd:match("(%a:[^%s\"]-%.uproject)")
      list[#list + 1] = { pid = tonumber(pid), start = start, exe = exe, editor = exe:lower():match("\\unrealeditor[^\\]*%.exe$") ~= nil,
        project = uproject and uproject:gsub("[\\/][^\\/]*$", "") or nil }
    end
  end
  return list
end

-- Unreal (and Unreal Insights) processes whose CPU time moves over two seconds: "pid exe (+N ms CPU)". Whether a
-- process is alive is judged by its CPU time, not by HasExited, tasklist or memory (2026-11-18: an UnrealEditor-Cmd whose
-- slot was released kept one core busy through an exclusive measurement; an Insights analysis did the same to the next).
local function busy_unreal()
  local out = proc.output({ "powershell", "-NoProfile", "-Command",
    "$f = { Get-CimInstance Win32_Process | ?{$_.Name -match '^(UnrealEditor(-Cmd)?|OpenKoikatsu|StreetSocialCity(-Cmd)?|UnrealInsights)\\.exe$'} }; " ..
    "$a = @{}; & $f | %{ $a[$_.ProcessId] = $_.KernelModeTime + $_.UserModeTime }; Start-Sleep -Seconds 2; " ..
    "& $f | %{ $d = ($_.KernelModeTime + $_.UserModeTime) - $a[$_.ProcessId]; " ..
    "if ($a.ContainsKey($_.ProcessId) -and $d -gt 0 -and -not ($_.ExecutablePath -match '\\\\Windows\\\\[^\\\\]+\\.exe$')) { '' + $_.ProcessId + ' ' + [int]($d / 10000) + ' ' + $_.ExecutablePath } }" },
    { check = false }) or ""
  local list = {}
  for pid, ms, exe in out:gmatch("(%d+) (%d+) ([^\r\n]+)") do list[#list + 1] = pid .. " " .. exe .. " (+" .. ms .. " ms CPU in 2 s)" end
  return list
end

-- Free commit (RAM + page file) in GB. An editor with the university city WP map commits about 97 GB and the game
-- about 27 GB, so two of them can exhaust the machine even under the process cap (2026-11-08 05:17).
local function free_commit_gb()
  local out = proc.output({ "powershell", "-NoProfile", "-Command",
    "[int]((Get-CimInstance Win32_OperatingSystem).FreeVirtualMemory/1MB)" }) or ""
  return tonumber(out:match("%d+")) or 0
end

-- Minutes since a "YYYY-MM-DD HH:MM:SS" stamp found in text (the last one on its first line), or nil.
local function age_min(text)
  local line = (text or ""):match("^[^\n]*") or ""
  -- owner lines may end in " [need N]" / " [until=T]" after the stamp
  repeat local n; line, n = line:gsub("%s*%b[]%s*$", "") until n == 0
  local y, mo, d, h, mi, se = line:match("(%d%d%d%d)-(%d%d)-(%d%d) (%d%d):(%d%d):(%d%d)%s*$")
  if not y then return nil end
  local t = os.time({ year = tonumber(y), month = tonumber(mo), day = tonumber(d),
                      hour = tonumber(h), min = tonumber(mi), sec = tonumber(se) })
  return math.floor(os.difftime(os.time(), t) / 60)
end

-- Processes on the machine as { [pid] = start "yyyyMMddHHmmss" } (one query per check).
local function processes()
  local out = proc.output({ "powershell", "-NoProfile", "-Command",
    "Get-CimInstance Win32_Process | %{ '' + $_.ProcessId + ' ' + $_.CreationDate.ToString('yyyyMMddHHmmss') }" }, { check = false }) or ""
  local list = {}
  for pid, start in out:gmatch("(%d+) (%d+)") do list[tonumber(pid)] = start end
  return list
end

-- This Lua process (the parent of the PowerShell it starts): "pid start".
local function self_process()
  local out = proc.output({ "powershell", "-NoProfile", "-Command",
    "$me = Get-CimInstance Win32_Process -Filter \"ProcessId=$PID\"; " ..
    "$p = Get-CimInstance Win32_Process -Filter \"ProcessId=$($me.ParentProcessId)\"; " ..
    "'' + $p.ProcessId + ' ' + $p.CreationDate.ToString('yyyyMMddHHmmss')" }, { check = false }) or ""
  return out:match("(%d+ %d+)")
end

-- Why a queue entry no longer counts, or nil while it does: its waiter's process is gone (an entry from claim --wait
-- names it), or the entry was not refreshed for QUEUE_STALE_MIN minutes (no timestamp at all counts as stale).
local function queue_dead(text, procs)
  local pid, start = (text or ""):match("\npid (%d+) (%d+)")
  if pid then
    procs = procs or processes()
    if procs[tonumber(pid)] ~= start then return "process " .. pid .. " ended" end
  end
  local age = age_min(text)
  if not age then return "no timestamp" end
  if age >= QUEUE_STALE_MIN then return "not refreshed for " .. age .. " min" end
end

-- Agents queued and still waiting, in file order. Entries of ended processes are removed (nobody will come back for
-- them); entries that only aged out are skipped but kept, so status can show them.
-- noscan (status without a process scan): only the age decides, the waiters' processes are not looked up and nothing
-- is removed.
local function queued(all, noscan)
  local list = {}
  local dir = path.join(ROOT, "queue")
  if not path.is_dir(dir) then return list end
  local procs
  for _, n in ipairs(path.list(dir)) do
    local agent = n:match("^(.-)%.txt$")
    if agent then
      local okr, text = pcall(path.read_text, queue_file(agent))
      text = okr and text or ""
      if not noscan and not procs and text:match("\npid %d+") then procs = processes() end
      local dead
      if noscan then
        local age = age_min(text)
        dead = not age and "no timestamp" or (age >= QUEUE_STALE_MIN and ("not refreshed for " .. age .. " min")) or nil
      else dead = queue_dead(text, procs) end
      -- Removed only when the waiter's process is really gone (its pid with that start time no longer exists), never
      -- for age alone. status and may-build both call this outside with_lock (enqueue takes no lock either), so the
      -- file is read again just before: an entry the same agent rewrote meanwhile (a new claim --wait) is kept. Two
      -- callers removing the same dead entry is harmless (pcall).
      -- An entry nobody refreshed for twice the stale time is a zombie (its waiter hung or forgot it: 2026-12-01
      -- fg-eye-occsweep sat 31 min on the board). A waiter still alive rewrites it on its next poll, so removing it is safe.
      local zombie = not noscan and (age_min(text) or math.huge) >= 2 * QUEUE_STALE_MIN
      if dead and (dead:match("^process") or zombie) then
        local again_ok, again = pcall(path.read_text, queue_file(agent))
        if again_ok and again == text then pcall(path.remove, queue_file(agent)) end
      end
      if all then list[#list + 1] = dead and (agent .. " (stale: " .. dead .. ")") or agent
      elseif not dead then list[#list + 1] = agent end
    end
  end
  return list
end

-- Minutes the slot has been held, from the timestamp claim wrote at the end of owner.txt.
local function held_min(i)
  local _, text = owner(i)
  if not text then return nil end
  return age_min(text)
end

-- The longest any of this agent's slots has been held.
local function held_min_agent(agent)
  local held
  for i = 1, SLOTS do
    if owner(i) == agent then
      local m = held_min(i)
      if m and (not held or m > held) then held = m end
    end
  end
  return held
end

-- Unreal processes split into { held = started since the earliest current slot claim (a slot holder's instance),
-- other = started before every current claim (the user's own game, or one left over from a released slot) }.
-- Slot holders launch after they claim, so a process older than every claim cannot be theirs (2026-11-16: the
-- user's game counted against the two slots and kept slot2 empty all evening with 70 GB free).
local function unreal_counts(starts)
  local first
  for i = 1, SLOTS do
    local who, text = owner(i)
    if who then
      local y, mo, d, h, mi, se = (text:match("^[^\n]*") or ""):match(".*(%d%d%d%d)-(%d%d)-(%d%d) (%d%d):(%d%d):(%d%d)")
      -- a held slot without a readable claim time: treat every process as possibly its own
      local stamp = y and (y .. mo .. d .. h .. mi .. se) or "0"
      if not first or stamp < first then first = stamp end
    end
  end
  local held, other = 0, 0
  for _, start in ipairs(starts or unreal_starts()) do
    if first and start >= first then held = held + 1 else other = other + 1 end
  end
  return held, other
end

-- A claim nobody uses is given back (2026-11-28: c-conquest's 19:36 claim --wait was granted in the background and held
-- 237 min with no Unreal of its own while the whole queue waited, until the coordinator released it by hand). Same
-- rule as unreal_counts: a slot's own process is an Unreal started at or after its claim time. A slot is released only
-- when (1) it has been held DEAD_CLAIM_MIN, (2) every check for DEAD_CLAIM_MIN in a row saw no process of its own (the
-- first sighting is kept in slotN/absent.txt, any sighting of one clears it: a holder relaunching between trips is
-- not dead), and (3) someone is waiting (a dead claim blocks nobody otherwise, and waiters poll every 20 s, so the
-- checks are dense). It only writes owner.txt empty: no process is ever stopped.
-- 5 min from measured claim-to-process times (2026-11-28): an editor 4 s, the street launcher 38 s (52 s when it
-- rebuilds ok-mind), the card reader with an up-to-date build 24 s, with an incremental editor build about 96 s more.
local DEAD_CLAIM_MIN = 5
local function absent_file(i) return path.join(ROOT, "slot" .. i, "absent.txt") end
local function claim_stamp(line)
  local y, mo, d, h, mi, se = (line or ""):match(".*(%d%d%d%d)-(%d%d)-(%d%d) (%d%d):(%d%d):(%d%d)")
  return y and (y .. mo .. d .. h .. mi .. se) or nil
end
-- Call with the claim lock held. starts: unreal_starts(). waiting: someone is queued. Returns what was released, as lines.
-- Which slot each Unreal belongs to: in start order, each goes to the latest claim made before it that has none yet
-- (holders launch soon after claiming). Plain "started after the claim" let the later holder's game cover an earlier
-- dead claim. A spare process (an editor and its commandlet) counts for an older claim: it errs on keeping a claim.
-- procs: { {start = "yyyyMMddHHmmss", …}, … }; sets .slot on the ones paired and returns { [slot] = true }.
local function pair_processes(procs)
  local claims = {}
  for i = 1, SLOTS do
    local who, text = owner(i)
    local stamp = who and claim_stamp(text:match("^[^\n]*") or "")
    if stamp then claims[#claims + 1] = { slot = i, stamp = stamp } end
  end
  table.sort(claims, function(a, b) return a.stamp < b.stamp end)
  local sorted = {}
  for _, p in ipairs(procs) do sorted[#sorted + 1] = p end
  table.sort(sorted, function(a, b) return a.start < b.start end)
  local has = {}
  for _, p in ipairs(sorted) do
    for k = #claims, 1, -1 do
      if claims[k].stamp <= p.start and not has[claims[k].slot] then has[claims[k].slot] = true; p.slot = claims[k].slot; break end
    end
  end
  return has
end

local function reap_dead_claims_locked(starts, waiting)
  local released = {}
  local procs = {}
  for _, s in ipairs(starts) do procs[#procs + 1] = { start = s } end
  local has = pair_processes(procs)
  for i = 1, SLOTS do
    local who, text = owner(i)
    local line = who and (text:match("^[^\n]*") or "")
    local stamp = line and claim_stamp(line)
    if stamp then -- a holder without a readable claim time is never released
      local alive = has[i] == true
      local f = absent_file(i)
      if alive then
        if path.is_file(f) then pcall(path.remove, f) end
      else
        local okr, prev = pcall(path.read_text, f)
        local key, since = (okr and prev or ""):match("^(.-)\n(%d+)")
        if key ~= line then since = os.time(); path.write_text(f, line .. "\n" .. since .. "\n") end
        local absent = math.floor(os.difftime(os.time(), tonumber(since)) / 60)
        local held = held_min(i) or 0
        if waiting and held >= DEAD_CLAIM_MIN and absent >= DEAD_CLAIM_MIN then
          local _, again = owner(i)
          if again == text then
            path.write_text(owner_file(i), "")
            pcall(path.remove, f)
            released[#released + 1] = "released dead claim: slot" .. i .. " " .. who .. " held " .. held .. " min, no Unreal of its own for "
              .. absent .. " min while others waited (only the claim was released; no process was stopped)"
          end
        end
      end
    end
  end
  return released
end

-- GB a queued agent asked for ("need N" line of its queue entry; entries without one are ordinary claims).
local function queued_need(agent)
  local okr, text = pcall(path.read_text, queue_file(agent))
  return okr and tonumber((text or ""):match("\nneed (%d+)")) or 0
end

-- Waiting too long lifts an agent above everyone who has not: its rank drops by STARVE_BOOST, more than the whole
-- spread of PRIORITY, so higher-ranked agents taking turns can no longer keep it out (2026-11-18: c-lowspec waited
-- 40 min twice while f-sceneload, e-cardload and f-yvonne alternated). Agents lifted at the same time keep their
-- order between themselves.
local STARVE_MIN = 20
local STARVE_BOOST = 40
local function queued_since(agent)
  local okr, text = pcall(path.read_text, queue_file(agent))
  return okr and tonumber((text or ""):match("\nsince (%d+)")) or nil
end
local function erank(agent)
  local since = queued_since(agent)
  if since and os.time() - since >= STARVE_MIN * 60 then return rank(agent) - STARVE_BOOST end
  return rank(agent)
end
-- The higher-priority agents still waiting, as { {agent, need_gb}... }.
local function waiting_above_all(agent)
  local list = {}
  for _, other in ipairs(queued()) do
    if other ~= agent and erank(other) < erank(agent) then list[#list + 1] = { other, queued_need(other) } end
  end
  return list
end

local function waiting_above(agent)
  local first = waiting_above_all(agent)[1]
  return first and first[1]
end

-- os.time() of the last "YYYY-MM-DD HH:MM:SS" stamp on a line, or nil.
local function stamp_time(line)
  local y, mo, d, h, mi, se = (line or ""):match(".*(%d%d%d%d)-(%d%d)-(%d%d) (%d%d):(%d%d):(%d%d)")
  if not y then return nil end
  return os.time({ year = tonumber(y), month = tonumber(mo), day = tonumber(d), hour = tonumber(h), min = tonumber(mi), sec = tonumber(se) })
end

-- When the slots other agents hold must be back: claim time + MAX_HOLD_MIN, or the [until=] of a lent slot; the latest
-- of them (an exclusive waiter starts only when all are back), or nil when nobody else holds a slot.
local function holders_back(agent)
  local latest
  for i = 1, SLOTS do
    local who, text = owner(i)
    if who and who ~= agent then
      local line = text:match("^[^\n]*") or ""
      local t = tonumber(line:match("%[until=(%d+)%]")) or ((stamp_time(line) or os.time()) + MAX_HOLD_MIN * 60)
      if not latest or t > latest then latest = t end
    end
  end
  return latest
end

-- A lent slot shorter than this is not worth starting Unreal for.
local MIN_LEND_MIN = 5

-- Writes (or refreshes) the agent's queue entry. With `me` ("pid start", claim --wait) the entry lives as long as
-- that process; without it (a one-shot claim that the agent repeats) it lives QUEUE_STALE_MIN minutes per call.
-- An exclusive claim records its need ("need N"): while it waits, a free slot can still be lent (see try_claim_locked).
-- `why`: what the last attempt answered ("why <reason>" line), so status can say why the head of the queue still waits
-- (2026-12-01: two free slots and a queue for 10 min, because free commit was under 35 + 25 GB; nothing said so).
local function enqueue(agent, note, me, need_gb, why)
  path.mkdir(path.join(ROOT, "queue"), true)
  -- "since <epoch>" survives every refresh: the first line's stamp is rewritten on each poll, so only this can say
  -- how long an agent has really been queued. starved() uses it to lift an agent that others keep preempting
  -- (2026-11-18: c-lowspec waited 40 min twice while higher-ranked agents took turns).
  local okr, old = pcall(path.read_text, queue_file(agent))
  local since = okr and (old or ""):match("\nsince (%d+)") or nil
  path.write_text(queue_file(agent), agent .. " " .. note .. " " .. now() .. "\n" .. (me and ("pid " .. me .. "\n") or "")
    .. ((need_gb or 0) >= EXCLUSIVE_GB and ("need " .. need_gb .. "\n") or "")
    .. ("since " .. (since or os.time()) .. "\n")
    .. (why and ("why " .. why:gsub("\n", " ") .. "\n") or ""))
end

-- The reason a queued agent's last attempt gave, or nil.
local function queued_why(agent)
  local okr, text = pcall(path.read_text, queue_file(agent))
  return okr and (text or ""):match("\nwhy ([^\n]+)") or nil
end

-- Test hook, honoured only with OK_UNREAL_SLOTS set (a scratch slot folder): OK_UNREAL_SLOTS_FAKE="free=<GB> pause=<s>"
-- skips the machine probes (no Unreal processes, that much commit free) and sleeps before writing owner.txt, so a test
-- can line two claims up inside the check-then-write window.
local FAKE = os.getenv("OK_UNREAL_SLOTS") and os.getenv("OK_UNREAL_SLOTS_FAKE") or nil
if FAKE then
  local free, pause = tonumber(FAKE:match("free=(%d+)")) or 200, tonumber(FAKE:match("pause=([%d.]+)")) or 0
  local busy = FAKE:match("busy=(%d+)")
  -- starts=<yyyyMMddHHmmss>;<…>: the Unreal processes the probe would find (their start times)
  local fake_starts = {}
  for s in (FAKE:match("starts=([%d;]+)") or ""):gmatch("%d+") do fake_starts[#fake_starts + 1] = s end
  -- editors=<yyyyMMddHHmmss>@<project folder, or - for none>,…: Unreal editors among them (the others are games)
  local fake_procs = {}
  for _, s in ipairs(fake_starts) do fake_procs[#fake_procs + 1] = { pid = 100 + #fake_procs, start = s, exe = "X:\\Fake\\OpenKoikatsu.exe", editor = false } end
  for s, project in (FAKE:match("editors=(%S+)") or ""):gmatch("(%d+)@([^,]+)") do
    fake_procs[#fake_procs + 1] = { pid = 100 + #fake_procs, start = s, exe = "X:\\Fake\\UnrealEditor.exe", editor = true, project = project ~= "-" and project or nil }
    fake_starts[#fake_starts + 1] = s
  end
  unreal_starts = function() return fake_starts end
  unreal_procs = function() return fake_procs end
  free_commit_gb = function() return free end
  busy_unreal = function() return busy and { busy .. " X:/Fake/UnrealEditor-Cmd.exe (+500 ms CPU in 2 s)" } or {} end
  FAKE = { pause = pause }
end

-- Every claim checks and writes under one machine-wide lock (a folder: mkdir either creates it or fails), so two claims
-- cannot both pass the checks and then both write (2026-11-18 05:52: c-lowspec's [need 60] claim took slot1 and
-- f-yvonne-low took slot2 one second later). A lock older than LOCK_STALE_S is from a claim that died and is broken.
local LOCK_STALE_S = 120
local function with_lock(fn)
  local lfs = require "lfs"
  local dir = path.join(ROOT, "claim.lock")
  path.mkdir(ROOT, true)
  local deadline = os.time() + LOCK_STALE_S + 30
  while not lfs.mkdir(dir) do
    local m = lfs.attributes(dir, "modification")
    if m and os.difftime(os.time(), m) > LOCK_STALE_S then lfs.rmdir(dir)
    elseif os.time() > deadline then return nil, "claim lock " .. dir .. " stays taken"
    else ok.time.sleep(0.2) end
  end
  local res = table.pack(pcall(fn))
  lfs.rmdir(dir)
  if not res[1] then error(res[2], 0) end
  return table.unpack(res, 2, res.n)
end

-- Another holder conflicts with this claim: one of the two takes the whole machine.
local function exclusive_conflict(agent, need_gb, skip)
  for i = 1, SLOTS do
    local who, text = owner(i)
    if i ~= skip and who and who ~= agent then
      local held = tonumber((text or ""):match("%[need (%d+)%]")) or 0
      if held >= EXCLUSIVE_GB then return who .. " holds the whole machine (" .. held .. " GB)" end
      if need_gb >= EXCLUSIVE_GB then return who .. " holds slot" .. i .. "; " .. need_gb .. " GB needs every slot free" end
    end
  end
end

-- One attempt: the slot index taken (or already held), or nil and why not.
local function try_claim_locked(agent, note, need_gb)
  for i = 1, SLOTS do if owner(i) == agent then return i end end
  -- this claimer is waiting, so dead claims are given back first (stderr: stdout is the answer scripts read)
  local starts = unreal_starts()
  for _, l in ipairs(reap_dead_claims_locked(starts, true)) do io.stderr:write(l, "\n") end
  -- A higher-priority waiter blocks this claim. An exclusive waiter only blocks it when lending would delay it: it
  -- starts once every held slot is back, so a free slot is lent until the latest of those returns ([until=], enforced
  -- by yield); with no slot held it gets the machine next (2026-11-18: a queued [need 60] kept slot2 empty for 14 min).
  local lend_until
  for _, w in ipairs(waiting_above_all(agent)) do
    if w[2] < EXCLUSIVE_GB or need_gb >= EXCLUSIVE_GB then return nil, w[1] .. " has higher priority and is waiting" end
    local back = holders_back(agent)
    if not back then return nil, w[1] .. " (exclusive) has higher priority and gets the free machine next" end
    if back - os.time() < MIN_LEND_MIN * 60 then
      return nil, w[1] .. " (exclusive) is waiting; the held slots are back in " .. math.max(0, math.floor((back - os.time()) / 60)) .. " min, too short to lend"
    end
    lend_until = back
  end
  local conflict = exclusive_conflict(agent, need_gb)
  if conflict then return nil, conflict end
  local held, other = unreal_counts(starts)
  if held >= SLOTS then return nil, held .. " Unreal processes of slot holders already run" end
  if held + other >= MAX_UNREAL then
    return nil, (held + other) .. " Unreal processes run (" .. other .. " not a slot holder's); the machine allows " .. MAX_UNREAL
  end
  local free = free_commit_gb()
  if free < need_gb then return nil, "only " .. free .. " GB commit free, need " .. need_gb end
  if need_gb < EXCLUSIVE_GB and free - need_gb < RESERVE_GB then
    return nil, "only " .. free .. " GB commit free, need " .. need_gb .. " + " .. RESERVE_GB .. " left over"
  end
  -- An exclusive claim is for measuring on a quiet machine: nobody else's Unreal or Insights may still be running,
  -- even one whose slot was released (no slot holders can exist here, so every busy one is a leftover or the user's).
  if need_gb >= EXCLUSIVE_GB then
    local busy = busy_unreal()
    if #busy > 0 then return nil, "the machine is not quiet; still running: " .. table.concat(busy, "; ") end
  end
  if FAKE and FAKE.pause > 0 then ok.time.sleep(FAKE.pause) end
  for i = 1, SLOTS do
    if not owner(i) then
      path.mkdir(path.parent(owner_file(i)), true)
      path.write_text(owner_file(i), agent .. " " .. note .. " " .. now() .. (need_gb >= EXCLUSIVE_GB and (" [need " .. need_gb .. "]") or "")
        .. (lend_until and (" [until=" .. lend_until .. "]") or "") .. (LANE and (" [lane=" .. LANE .. "]") or "") .. "\n")
      if owner(i) == agent then
        -- A claim made by an older copy of this script (another checkout) does not take the lock: if one landed
        -- meanwhile and the two conflict, give the slot back and try again later.
        local late = exclusive_conflict(agent, need_gb, i)
        if not late then return i end
        path.write_text(owner_file(i), "")
        return nil, late
      end
    end
  end
  return nil, "no free slot"
end

local function try_claim(agent, note, need_gb)
  return with_lock(function() return try_claim_locked(agent, note, need_gb) end)
end

-- One attempt: the slot taken (exit 0, "slotN") or why not (exit 2, "queued: …"). `me` ("pid start") is the waiter
-- whose queue entry this is (claim --wait), nil for a one-shot claim; `last_why` is kept in the entry until replaced.
local function claim_once(agent, note, me, need_gb, last_why)
  enqueue(agent, note, me, need_gb, last_why)
  local i, why = try_claim(agent, note, need_gb)
  if i then
    -- the queue entry may already be gone (another session cleaned the queue); the slot is ours either way
    pcall(path.remove, queue_file(agent))
    local _, text = owner(i)
    local lent = tonumber((text or ""):match("%[until=(%d+)%]"))
    io.write("slot", i, lent and (" (lent: an exclusive claim waits; give it back by " .. os.date("%H:%M", lent) .. ", yield says when)") or "", "\n")
    return 0
  end
  why = why or "no reason given"
  enqueue(agent, note, me, need_gb, why)
  io.write("queued: ", why, "\n")
  return 2
end

-- claim --wait runs each attempt in a fresh process of this script (claim-once), so every poll reads the thresholds,
-- MAX_UNREAL, MAX_HOLD_MIN, the ranks and the code as they are now. A waiter used to keep what it read at start for its
-- whole life (2026-12-02: after the commit threshold changed, every waiter had to be restarted, and one still on the old
-- value blocked everyone queued behind it). need_arg: --need-gb as given (nil: the default each round reads).
local function claim_wait(agent, note, need_arg)
  local me = self_process()
  local lua = arg[-1] or ARBITER_LUA
  local last_why
  while true do
    local argv = { lua, SELF, "claim-once", agent, note, "--me", me or "-", "--last-why", last_why or "-" }
    if need_arg then argv[#argv + 1] = "--need-gb"; argv[#argv + 1] = tostring(need_arg) end
    if LANE then argv[#argv + 1] = "--lane"; argv[#argv + 1] = LANE end
    local r = proc.run(argv, { capture = true })
    local out = r.stdout or ""
    if r.code == 0 and out:match("^slot%d") then io.write(out); return 0 end
    local why = out:match("queued: ([^\n]+)") or ((r.stderr or ""):gsub("%s+$", ""):match("[^\n]+$")) or ("claim-once exit " .. tostring(r.code))
    -- Say why it waits, each time the reason changes (stderr: stdout is the "slotN" answer scripts read).
    if why ~= last_why then io.stderr:write("waiting: ", why, "\n"); io.stderr:flush() end
    last_why = why
    local pause = tonumber(os.getenv("OK_UNREAL_SLOTS") and os.getenv("OK_UNREAL_SLOTS_POLL_S") or "") or 20
    proc.run({ "cmd", "/c", "ping", "-n", tostring(pause + 1), "127.0.0.1" }, { capture = true })
  end
end

local function claim(agent, note, wait, need_gb, need_arg)
  if wait then return claim_wait(agent, note, need_arg) end
  return claim_once(agent, note, nil, need_gb, nil)
end

local function release(agent)
  local n = 0
  for i = 1, SLOTS do
    if owner(i) == agent then path.write_text(owner_file(i), ""); n = n + 1 end
  end
  if path.is_file(queue_file(agent)) then path.remove(queue_file(agent)) end
  io.write("released ", n, " slot(s)\n")
  return 0
end

-- Builds take no slot, so they used to run straight through someone else's exclusive measurement (2026-11-18 20:25:
-- three trees compiling while c-lowspec was walking a quiet route). Call this before starting ANY build or cook:
-- exit 0 = go ahead, exit 3 = an exclusive measurement holds the machine, wait and ask again.
-- The checkout a path is in: the folder holding OpenKoikatsu.uproject, lower case with forward slashes, or nil.
local function tree_of(dir)
  local d = (dir or ""):gsub("\\", "/"):gsub("/+$", "")
  while d ~= "" do
    if path.is_file(d .. "/OpenKoikatsu.uproject") then return d:lower() end
    local up = d:match("^(.*)/[^/]*$")
    if not up or up == d then break end
    d = up
  end
end
local function norm(dir) return dir and (dir:gsub("\\", "/"):gsub("/+$", ""):lower()) or nil end

-- An editor of the caller's checkout locks that checkout's module DLLs, so its editor target cannot link (2026-11-28:
-- F got "go", built the game target, and the editor target failed LNK1104 on UnrealEditor-OKHGShading.dll held by
-- another session's card reader editor, pid 5920). Only an editor of the same checkout blocks (each has its own
-- Binaries); a packaged game blocks nothing. When the caller's checkout or an editor's project cannot be told, it is
-- only said on stderr and "go" stands: holding back a build that would link is worse than one link error.
-- Returns the stdout "wait: …" line, or nil.
local function editor_lock(tree)
  local procs = unreal_procs()
  pair_processes(procs)
  for _, p in ipairs(procs) do
    if p.editor then
      local who = p.slot and (owner(p.slot) .. " (slot" .. p.slot .. ")") or "not a slot holder's"
      if not tree then
        io.stderr:write("note: an Unreal editor runs (pid ", p.pid, ", ", p.exe, ", ", who, ") and this checkout cannot be told from the",
          " working folder; if it is this checkout's, the editor target will fail to link (give --tree <checkout>)\n")
      elseif not p.project then
        io.stderr:write("note: an Unreal editor runs (pid ", p.pid, ", ", p.exe, ", ", who, ") without a project on its command",
          " line; if it is this checkout's, the editor target will fail to link\n")
      elseif norm(p.project) == tree then
        return "wait: an Unreal editor of this checkout runs (pid " .. p.pid .. ", " .. p.exe .. ", " .. who .. ") and locks its"
          .. " module DLLs: the editor target would fail to link (LNK1104); build only the game target now"
          .. " (may-build --game-only) or wait until it closes"
      end
    end
  end
end

local function may_build(game_only, tree)
  -- A dead claim (see reap_dead_claims_locked) may be what holds the machine: checked only when someone waits and a slot
  -- has been held long enough to be one, so an ordinary may-build still starts no process scan for it.
  local waiting = #queued() > 0
  local long_held = false
  for i = 1, SLOTS do if (owner(i) and (held_min(i) or 0) >= DEAD_CLAIM_MIN) then long_held = true end end
  if waiting and long_held then
    local starts = unreal_starts()
    local released = with_lock(function() return reap_dead_claims_locked(starts, true) end) or {}
    for _, l in ipairs(released) do io.stderr:write(l, "\n") end
  end
  for i = 1, SLOTS do
    local who, text = owner(i)
    local need = who and tonumber((text or ""):match("%[need (%d+)%]"))
    if need and need >= EXCLUSIVE_GB then
      io.write("wait: ", who, " holds slot", i, " exclusively (need ", need, " GB); a build would spoil its measurement\n")
      return 3
    end
  end
  -- An exclusive claim still waiting counts too: a build started now is still running when it gets the machine
  -- (2026-11-19: f-sceneload got "go" at 15:08 while e-cardload's [need 60] was queued; e-cardload took slot1 at
  -- 15:11:31 with the build still going). Stale entries (queued() skips them) hold no one back.
  for _, agent in ipairs(queued()) do
    local need = queued_need(agent)
    if need >= EXCLUSIVE_GB then
      local since = queued_since(agent)
      io.write("wait: ", agent, " is queued for the machine exclusively (need ", need, " GB",
        since and (", since " .. os.date("%H:%M:%S", since)) or "", "); a build would spoil its measurement\n")
      return 3
    end
  end
  if not game_only then
    local locked = editor_lock(tree)
    if locked then io.write(locked, "\n"); return 3 end
  end
  io.write("go\n")
  return 0
end

-- scan: nil = the default (scan unless an exclusive measurement holds a slot), true = --full, false = --quiet.
-- Without the scan status only reads files and starts no process: each scan runs PowerShell over the whole process
-- table, and agents glancing at the board every few minutes did that inside a 0.4 s measurement (2026-11-19, e-cardload).
local function status(scan)
  local exclusive
  for i = 1, SLOTS do
    local who, text = owner(i)
    local need = who and tonumber((text or ""):match("%[need (%d+)%]"))
    if need and need >= EXCLUSIVE_GB then exclusive = who end
  end
  if scan == nil then scan = not exclusive end
  -- With a scan, dead claims are given back first, so the board shows what is really held.
  local starts
  if scan then
    starts = unreal_starts()
    local waiting = #queued() > 0
    local released = with_lock(function() return reap_dead_claims_locked(starts, waiting) end) or {}
    for _, l in ipairs(released) do print(l) end
  end
  for i = 1, SLOTS do
    local who, text = owner(i)
    -- three states: no owner file yet, an empty one (released), a holder; claim treats the first two alike
    local free = path.is_file(owner_file(i)) and "(free)" or "(free; no owner file yet)"
    local held = who and held_min(i)
    local tail = ""
    if held then
      tail = held >= MAX_HOLD_MIN and (" [held " .. held .. " min, over the " .. MAX_HOLD_MIN .. " min cap]")
                                   or (" [held " .. held .. " min]")
    end
    -- Say outright that a [need 60] holder is measuring: who was measuring could not be read off status (2026-11-19).
    local need = who and tonumber((text or ""):match("%[need (%d+)%]"))
    if need and need >= EXCLUSIVE_GB then tail = tail .. " [exclusive measurement: builds wait]" end
    print(("slot" .. i .. ": " .. (who and (text:gsub("%s+$", "") .. tail) or free)))
  end
  -- and likewise for an exclusive claim still waiting (may-build answers wait for it too)
  local waiting = queued(true, not scan)
  for k, entry in ipairs(waiting) do
    local need = not entry:find(" (", 1, true) and queued_need(entry) or 0
    if need >= EXCLUSIVE_GB then
      local since = queued_since(entry)
      waiting[k] = entry .. " (exclusive measurement, need " .. need .. " GB" .. (since and (", since " .. os.date("%H:%M:%S", since)) or "") .. "; builds wait)"
    end
    -- why a live waiter is still waiting: its last attempt's answer
    local why = not entry:find(" (", 1, true) and queued_why(entry)
    if why then waiting[k] = waiting[k] .. " [waiting: " .. why .. "]" end
  end
  io.write("queue: ", table.concat(waiting, ", "), "\n")
  if not scan then
    io.write(exclusive and ("process scan skipped: " .. exclusive .. " is measuring exclusively (status --full scans anyway)\n")
      or "process scan skipped (--quiet); queue entries judged by age only\n")
    return 0
  end
  local held, other = unreal_counts(starts)
  io.write("unreal processes: ", held + other, " (slot holders ", held, ", others ", other, ")\n")
  local busy = busy_unreal()
  io.write("using CPU (Unreal / Insights): ", #busy > 0 and table.concat(busy, "; ") or "none", "\n")
  local free = free_commit_gb()
  io.write("free commit: ", free, " GB", free < DEFAULT_NEED_GB + RESERVE_GB
    and (" (an ordinary claim needs " .. DEFAULT_NEED_GB .. " + " .. RESERVE_GB .. " GB: no claim is granted now)") or "", "\n")
  return 0
end

local function main()
  local cmd, agent = arg[1], arg[2]
  local rest, wait, need_gb, need_arg = {}, false, DEFAULT_NEED_GB, nil
  local me, last_why
  local i = 3
  while i <= #arg do
    if arg[i] == "--wait" then wait = true
    elseif arg[i] == "--need-gb" then i = i + 1; need_gb = tonumber(arg[i]) or error("--need-gb <GB>", 0); need_arg = need_gb
    -- claim-once only (what claim --wait passes each round): the waiter's "pid start" and its last reason, "-" for none
    elseif arg[i] == "--me" and cmd == "claim-once" then i = i + 1; me = arg[i] ~= "-" and arg[i] or nil
    elseif arg[i] == "--last-why" and cmd == "claim-once" then i = i + 1; last_why = arg[i] ~= "-" and arg[i] or nil
    elseif arg[i] == "--lane" then i = i + 1
      LANE = (arg[i] or ""):match("^[%w%-_]+$") or error("--lane <name>: letters, digits, - or _", 0)
    else rest[#rest + 1] = arg[i] end
    i = i + 1
  end
  local note = table.concat(rest, " ")
  -- An agent name starting with "-" is a flag written where the name belongs (`claim --agent f-sceneload --what …`
  -- queued a phantom "--agent" that nobody would ever claim for, 2026-11-19). The name is positional: say it first.
  if agent and cmd ~= "status" and cmd ~= "may-build" and agent:sub(1, 1) == "-" then
    error("the agent name comes first and takes no flag: claim <agent> \"<what for>\" [--wait] [--need-gb N] [--lane <name>]", 0)
  end
  if agent and not agent:match("^[%w%-_]+$") then error("agent name: letters, digits, - or _", 0) end
  if cmd == "claim" and agent then os.exit(claim(agent, note, wait, need_gb, need_arg))
  elseif cmd == "claim-once" and agent then os.exit(claim_once(agent, note, me, need_gb, last_why))
  elseif cmd == "release" and agent then os.exit(release(agent))
  elseif cmd == "yield" and agent then
    -- A lent slot goes back at its [until=] even if the exclusive waiter is not yet first in line.
    for i = 1, SLOTS do
      local who, text = owner(i)
      local lent = who == agent and tonumber((text or ""):match("%[until=(%d+)%]"))
      if lent and os.time() >= lent then print("release (slot" .. i .. " was lent until " .. os.date("%H:%M", lent) .. ")"); os.exit(3) end
    end
    -- Exclusive waiters lend free slots (try_claim_locked); a holder yields to them only once its lent time is up.
    local other
    for _, w in ipairs(waiting_above_all(agent)) do
      local mine
      for i = 1, SLOTS do if owner(i) == agent then local _, t = owner(i); mine = mine or (t or ""):match("%[until=%d+%]") end end
      if w[2] < EXCLUSIVE_GB or not mine then other = w[1]; break end
    end
    if other then io.write("yield to ", other, "\n"); os.exit(3) end
    -- No slot is held for more than 20 minutes (2026-11-15, the user's rule): past the cap, give it back,
    -- to whoever is queued if anyone is, otherwise just release and re-claim if more time is needed.
    local held = held_min_agent(agent)
    if held and held >= MAX_HOLD_MIN then
      local first = queued()[1]
      if first and first ~= agent then
        print("yield to " .. first .. " (held " .. held .. " min, cap " .. MAX_HOLD_MIN .. ")")
      else
        print("release (held " .. held .. " min, cap " .. MAX_HOLD_MIN .. ", nobody waiting)")
      end
      os.exit(3)
    end
    io.write("keep\n"); os.exit(0)
  elseif cmd == "may-build" then
    -- --game-only: only the game target is built (an editor does not lock it); --tree <checkout>: whose editor counts
    -- (default: the checkout of the working folder, which a forwarding E/F copy passes on)
    local game_only, tree = false, nil
    for k = 2, #arg do
      if arg[k] == "--game-only" then game_only = true elseif arg[k] == "--tree" then tree = arg[k + 1] end
    end
    os.exit(may_build(game_only, tree and (tree_of(tree) or norm(tree)) or tree_of(require("lfs").currentdir())))
  elseif cmd == "status" or not cmd then
    local scan
    for k = 2, #arg do if arg[k] == "--quiet" then scan = false elseif arg[k] == "--full" then scan = true end end
    os.exit(status(scan))
  else error("usage: unreal_slot.lua claim|release|yield <agent> [note] [--wait] | status | may-build", 0) end
end

ok.main(main)
