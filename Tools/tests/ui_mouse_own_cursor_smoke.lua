-- The MCP's mouse stays inside the game: the operator's cursor is never moved and the window never comes to the front.
--
--   Tools\lua\lua.exe Tools\tests\ui_mouse_own_cursor_smoke.lua [--card <png>] [--lane uimouse] [--first] [--no-window] [--reverse]
--
-- The reader is started with a window (behind the others), then clicked, scrolled and dragged by ui_mouse. Meanwhile the desktop
-- is only read: where the cursor is and whose window is in front, ten times a second. Wrong: the operator's cursor at a place
-- that was clicked, the reader in front, or a page that did not answer. --first: one click and no more. --reverse: the cursor
-- is moved as it was before (OK_UI_MOUSE_REVERSE); what moves is a stand-in, nobody's mouse. Right only when the checks FAIL.
local ok = require "ok"
local proc, path, json = require "ok.proc", require "ok.path", ok.json
local fs = require "okfs"
local card = path.abs(ok.args.value(arg, "--card", "Content/CharacterCards/CrowdAPNG/C012.png"))
local lane = ok.args.value(arg, "--lane", "uimouse")
local has = {}; for _, a in ipairs(arg) do has[a] = true end
local reverse = has["--reverse"]
local MCP = path.abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")
local pid
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, next(payload) and json.encode(payload) or "{}" }, { capture = true, env = pid and { OK_GAME_PID = pid } or nil })
  return (r.stdout or "") .. (r.stderr or "")
end
local function exec(command) return (call("ui_exec", { command = command }):gsub("\\r", ""):gsub("\\n", "\n")) end
local failed, checks = 0, 0
local function check(good, what, detail)
  checks = checks + 1; if not good then failed = failed + 1 end
  io.write(("%s  %s%s\n"):format(good and "ok  " or "FAIL", what, detail and ("  (" .. detail .. ")") or "")); io.flush()
end

-- The desktop, read only, until the file `stop` is there.
local dir = path.abs("Saved/Tests/UiMouse"); path.makedirs(dir)
local seen, stop = dir .. "/desktop-" .. lane .. ".txt", dir .. "/stop-" .. lane
os.remove(seen); os.remove(stop)
local watch = ([[
Add-Type 'using System;using System.Runtime.InteropServices;public class D{[StructLayout(LayoutKind.Sequential)]public struct P{public int X,Y;}[DllImport("user32.dll")]public static extern bool GetCursorPos(out P p);[DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();[DllImport("user32.dll")]public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetClassName(IntPtr h,System.Text.StringBuilder s,int n);[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();}'
[void][D]::SetProcessDPIAware();$p=New-Object 'D+P';$f=[uint32]0
$w=New-Object IO.StreamWriter('%s');$w.AutoFlush=$true
for($i=0;$i -lt 3000 -and -not (Test-Path '%s');$i++){[void][D]::GetCursorPos([ref]$p);$h=[D]::GetForegroundWindow();[void][D]::GetWindowThreadProcessId($h,[ref]$f);$c=New-Object Text.StringBuilder 80;[void][D]::GetClassName($h,$c,80);$w.WriteLine("$($p.X) $($p.Y) $f $(Get-Date -Format HH:mm:ss.fff) $c");Start-Sleep -Milliseconds 100}
$w.Close()]]):format(seen, stop)
local script = dir .. "/watch-" .. lane .. ".txt"
do local f = assert(io.open(script, "wb")); f:write(watch); f:close() end
proc.spawn({ "powershell", "-NoProfile", "-NonInteractive", "-Command", "Invoke-Expression ([IO.File]::ReadAllText('" .. script .. "'))" }, { hide = true })

local started = call("reader_launch", { lane = lane, no_build = true, card = card, card_directory = path.parent(card), width = 1600, height = 900,
  window = not has["--no-window"], env = reverse and { OK_UI_MOUSE_REVERSE = "1" } or nil })
pid = started:match('"pid"%s*:%s*(%d+)')
if not pid then local f = io.open(stop, "wb"); f:close(); io.write("the reader did not start:\n" .. started .. "\n"); os.exit(1) end
local function where(text) local x, y = exec("ok.ReaderScreen where " .. text):match("at (%-?%d+) (%-?%d+) of"); return tonumber(x), tonumber(y) end
local function state() return exec("ok.ReaderScreen pagefit"):match("category=(%S*)") end
local function pair(text, name) local x, y = text:match('"' .. name .. '"%s*:%s*%[%s*(%-?[%d.]+)%s*,%s*(%-?[%d.]+)'); return tonumber(x), tonumber(y) end
local function near(ax, ay, bx, by) return math.abs(ax - bx) <= 2 and math.abs(ay - by) <= 2 end
local aimed = {}
-- One use of the mouse; the operator's cursor must not be where it pointed.
local function mouse(what, payload)
  call("ui_mouse", payload); fs.sleep(0.5)
  local now = call("ui_focus", {})
  local gx, gy = pair(now, "game_cursor"); local ox, oy = pair(now, "operator_cursor")
  check(gx, what .. ": it pointed somewhere", gx and ("%g, %g"):format(gx, gy) or now:sub(1, 900))
  if gx then aimed[#aimed + 1] = { gx, gy } end
  check(not (gx and ox and near(gx, gy, ox, oy)), what .. ": the operator's cursor is not there", ox and ("%g, %g"):format(ox, oy) or "theirs again")
end
for _ = 1, 120 do if where("衣服") then break end; fs.sleep(1) end
fs.sleep(3)
local before = state()
local x, y = where("衣服")
if not x then x, y = where("服裝") end
check(x, "a tab to click", before)
if x then mouse("a click", { x = x, y = y }); fs.sleep(1); check(state() ~= before, "the page answered the click", tostring(before) .. " -> " .. tostring(state())) end
if x and not has["--first"] then
  local function shot() return call("ui_screenshot", {}):match("%[image (%d+) bytes%]") end
  local a = shot(); mouse("the wheel over her", { x = 800, y = 450, action = "wheel", notches = 4 }); fs.sleep(0.5)
  local b = shot(); check(a ~= b, "the view answered the wheel", tostring(a) .. " -> " .. tostring(b))
  mouse("a drag over her", { x = 800, y = 450, action = "drag", to_x = 1000, to_y = 470 }); fs.sleep(0.8)
  local c = shot(); check(b ~= c, "the view answered the drag", tostring(b) .. " -> " .. tostring(c))
  local now = call("ui_focus", {}); check(now:find('"mouse_buttons_down"%s*:%s*%[%s*%]'), "no button is left down")
end
call("reader_stop", { pid = tonumber(pid) })
do local f = io.open(stop, "wb"); f:close() end
fs.sleep(0.5)
local samples, front, there, last, when = 0, 0, 0, nil, nil
for line in io.lines(seen) do
  local cx, cy, f = line:match("^(%-?%d+) (%-?%d+) (%d+)"); if cx then
    cx, cy = tonumber(cx), tonumber(cy); samples = samples + 1
    if f == pid then front = front + 1; when = when or line end
    for _, p in ipairs(aimed) do if near(cx, cy, p[1], p[2]) and not (last and near(cx, cy, last[1], last[2])) then there = there + 1 end end
    last = { cx, cy }
  end
end
check(samples > 20, "the desktop was watched", samples .. " samples")
check(front == 0, "the reader was never in front", front .. " samples" .. (when and ", first: " .. when or ""))
check(there == 0, "the desktop's cursor never jumped to a place it pointed at", there .. " times")
os.remove(stop); os.remove(seen); os.remove(script)
io.write(("%d checks, %d failed\n"):format(checks, failed))
if reverse then io.write(failed > 0 and "reverse: red, as it should be\n" or "reverse: NOTHING FAILED\n"); os.exit(failed > 0 and 0 or 1) end
os.exit(failed == 0 and 0 or 1)
