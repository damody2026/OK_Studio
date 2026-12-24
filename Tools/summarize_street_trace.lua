-- One frame of the render thread taken apart, out of an Insights trace of the street (street_vr_frame_cost.lua --trace).
--
--   Tools\lua\lua.exe Tools\summarize_street_trace.lua <trace.utrace> [--thread RenderThread] [--top 40] [--under "<timer>"] [--callers "<timer>"]
--
-- Exports the thread's events (not the timer statistics: those mix GPU queues in, UE 5.8) and prints for every timer how often it
-- runs a frame, its time a frame with and without what it calls. --under: only what happens inside that timer.
-- --callers: where that timer's own time is spent, by the four timers around it.
-- Unreal Insights is heavy: not while somebody measures (`unreal_slot.lua status --quiet` first; this asks it itself).
local ok = require "ok"
local proc, path = ok.proc, ok.path
local trace = path.abs(assert(arg[1], "a .utrace"))
local thread, top, under = ok.args.value(arg, "--thread", "RenderThread"), tonumber(ok.args.value(arg, "--top", "40")), ok.args.value(arg, "--under", nil)
local callers, where = ok.args.value(arg, "--callers", nil), {}
local state = proc.run({ path.join(ok.root, "Tools/lua/lua.exe"), path.join(ok.root, "Tools/unreal_slot.lua"), "status", "--quiet" }, { capture = true }).stdout or ""
if state:find("exclusive", 1, true) or state:find("need 60", 1, true) then io.write("somebody measures: later\n"); os.exit(3) end
local csv = trace:gsub("%.utrace$", "") .. "-" .. thread .. ".csv"
if not path.is_file(csv) then
  -- The command keeps its own quotes: one string, as Start-Process would send it.
  local line = ('"%s" -OpenTraceFile="%s" -AutoQuit -NoUI -ExecOnAnalysisCompleteCmd="TimingInsights.ExportTimingEvents %s -threads=%s* -columns=ThreadName,TimerName,StartTime,EndTime,Depth"')
    :format(path.join(ok.engine_root(), "Engine/Binaries/Win64/UnrealInsights.exe"), trace, csv, thread)
  proc.run(line, { shell = false, hide = true, quiet = true })
  if not path.is_file(csv) then error("Insights exported nothing: " .. csv, 0) end
end
local function cells(line) local o = {}; for c in (line .. ","):gmatch('"?([^",]*)"?,') do o[#o + 1] = c end return o end
local at, stack, rows, frames, stacks = nil, {}, {}, 0, {} -- a stack for each thread: --thread "Foreground" is a dozen of them
local function done(e)
  local took = e.stop - e.start; local r = rows[e.name] or { n = 0, all = 0, own = 0 }; rows[e.name] = r
  -- A timer inside itself is counted once in `all`.
  local again = false; for _, o in ipairs(stack) do if o.name == e.name then again = true end end
  r.n = r.n + 1; r.own = r.own + took - e.kids; if not again then r.all = r.all + took end
  if e.name == callers then
    local around = {}; for i = math.max(1, #stack - 3), #stack do around[#around + 1] = stack[i].name end
    local k = table.concat(around, " > "); where[k] = where[k] or { n = 0, own = 0 }; where[k].n = where[k].n + 1; where[k].own = where[k].own + took - e.kids
  end
  if #stack > 0 then stack[#stack].kids = stack[#stack].kids + took end
end
for line in io.lines(csv) do
  local c = cells(line)
  if not at then at = {}; for i, n in ipairs(c) do at[n:gsub("[^%a]", "")] = i end
  else
    local e = { name = c[at.TimerName], start = tonumber(c[at.StartTime]), stop = tonumber(c[at.EndTime]), depth = tonumber(c[at.Depth]), kids = 0 }
    if e.start and e.stop and e.depth and e.stop < math.huge then
      local own_stack = stacks[c[at.ThreadName] ] or {}; stacks[c[at.ThreadName] ] = own_stack; stack = own_stack
      while #stack > 0 and stack[#stack].depth >= e.depth do done(table.remove(stack)) end
      local inside = not under; for _, o in ipairs(stack) do if o.name == under then inside = true end end
      if e.name == "FCoreDelegates::OnBeginFrameRT" then frames = frames + 1 end
      if inside or e.name == under then stack[#stack + 1] = e end
    end
  end
end
for _, one in pairs(stacks) do stack = one; while #stack > 0 do done(table.remove(stack)) end end
frames = tonumber(ok.args.value(arg, "--frames", nil) or "") or math.max(frames, 1)
local list = {}; for n, r in pairs(rows) do list[#list + 1] = { n, r } end
table.sort(list, function(a, b) return a[2].own > b[2].own end)
io.write(("%d frames\n%-64s %7s %8s %8s\n"):format(frames, "timer", "a frame", "all ms", "own ms"))
for i = 1, math.min(top, #list) do local r = list[i][2]; io.write(("%-64s %7.1f %8.3f %8.3f\n"):format(list[i][1]:sub(1, 64), r.n / frames, r.all / frames * 1000, r.own / frames * 1000)) end
if callers then
  local w = {}; for k, v in pairs(where) do w[#w + 1] = { k, v } end; table.sort(w, function(a, b) return a[2].own > b[2].own end)
  io.write("\n", callers, " by its callers\n"); for i = 1, math.min(25, #w) do io.write(("%7.1f %8.3f  %s\n"):format(w[i][2].n / frames, w[i][2].own / frames * 1000, w[i][1])) end
end
