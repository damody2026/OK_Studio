-- Where did the game thread stop drawing? Reads a UE log and lists the windows in which time passed but
-- almost no frames did.
--
--   Tools\lua\lua.exe Tools\tests\log_stalls.lua <game.log> [--min-seconds 0.25] [--max-fps 25] [--top 20]
--                                                [--from <text>] [--to <text>]
--
-- Every UE log line carries a timestamp and a frame counter: `[2026.11.28-02.08.13:869][596]`, where 596 is the
-- frame number mod 1000. Between two neighbouring lines, the seconds that passed and the frames that passed are
-- both known, so the frames per second of that window are too -- and a window of half a second in which the
-- counter moved by one is the UI frozen, whatever the average frame rate of the run says.
--
-- This is the measurement Docs/READER_BUSY_PROGRESS.md asks for: a progress bar can only move if the frame
-- counter moves, so "does this action freeze the screen" is answered here and not by a stopwatch.
--
-- Two things it cannot tell you, both of which have fooled someone already:
--   * A run whose window is not in the foreground draws slowly throughout. That looks like a long stall but the
--     frame counter keeps climbing steadily -- a real stall is "a few hundred milliseconds, 0 or 1 frames".
--     The `frames` column is there to tell them apart; compare runs that were in the same state.
--   * The editor is not the game. Part building there is dominated by shader compilation that `#if !WITH_EDITOR`
--     removes, so a stall measured in the editor can be absent from a packaged build (and the other way round).
local ok = require "ok"

local args = {
  min_seconds = tonumber(ok.args.value(arg, "--min-seconds", "0.25")),
  max_fps = tonumber(ok.args.value(arg, "--max-fps", "25")),
  top = tonumber(ok.args.value(arg, "--top", "20")),
  from = ok.args.value(arg, "--from", ""),
  to = ok.args.value(arg, "--to", ""),
}
local path = arg[1]
if not path or path:sub(1, 2) == "--" then
  io.stderr:write("usage: log_stalls.lua <game.log> [--min-seconds N] [--max-fps N] [--top N] [--from <text>] [--to <text>]\n")
  os.exit(2)
end

-- `[2026.11.28-02.08.13:869][596]` -> seconds since midnight, frame counter.
local function stamp(line)
  local h, m, s, ms, frame = line:match("^%[%d+%.%d+%.%d+%-(%d+)%.(%d+)%.(%d+):(%d+)%]%[%s*(%d+)%]")
  if not h then return nil end
  return h * 3600 + m * 60 + s + ms / 1000, tonumber(frame)
end

local rows, started = {}, args.from == ""
local prev_time, prev_frame, prev_line
for line in assert(io.lines(path)) do
  if not started and line:find(args.from, 1, true) then started = true end
  local time, frame = stamp(line)
  if started and time then
    if prev_time then
      local seconds = time - prev_time
      if seconds >= 0 then -- a log that crosses midnight is not worth the code
        -- The counter is mod 1000, so a window that really took 1000+ frames is indistinguishable from a short
        -- one; at these window lengths that would need 1000 frames in under a second, which is not a stall.
        local frames = (frame - prev_frame) % 1000
        local fps = seconds > 0 and frames / seconds or math.huge
        if seconds >= args.min_seconds and fps <= args.max_fps then
          rows[#rows + 1] = { fps = fps, seconds = seconds, frames = frames, before = prev_line, after = line }
        end
      end
    end
    prev_time, prev_frame, prev_line = time, frame, line
  end
  if started and args.to ~= "" and line:find(args.to, 1, true) then break end
end

table.sort(rows, function(a, b) return a.fps < b.fps end)
io.write(("%d window(s) of at least %.2f s at %.0f fps or less\n\n"):format(#rows, args.min_seconds, args.max_fps))
local function trim(line) return (line:gsub("^%[[^%]]+%]%[[^%]]+%]", ""):gsub("^%s+", ""):sub(1, 110)) end
for i = 1, math.min(#rows, args.top) do
  local r = rows[i]
  io.write(("%5.1f fps  %6.3f s  %3d frame(s)\n    after: %s\n    then:  %s\n"):format(
    r.fps, r.seconds, r.frames, trim(r.before), trim(r.after)))
end
os.exit(0)
