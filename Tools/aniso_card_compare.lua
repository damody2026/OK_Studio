-- Compare the two legs of Tools/aniso_card_sweep.lua card by card.
--
--   Tools\lua\lua.exe Tools\aniso_card_compare.lua --a DIR_OFF --b DIR_ON [--mcp EXE] [--crops DIR]
--
-- Per card: the whole picture's mean |diff|, the worst 24x24 tile's mean |diff| and where it is, and how many pixels
-- moved by more than 80. The whole-image mean alone is not a gate -- a pupil or an iris can vanish while the mean
-- barely moves -- so the worst tile and its corner are what decides which cards get opened at original size
-- (2026-12-01, Docs/ERROR_LOG.md: two pictures looking the same is not a pass).
-- With --crops, the side-by-side picture of the worst tile is written per card, so the look is at real pixels.

local lfs = require("lfs")
local args = {}
do local i = 1; while arg[i] do args[arg[i]:sub(3)] = arg[i + 1]; i = i + 2 end end
if not args.a or not args.b then io.stderr:write("--a and --b are required\n"); os.exit(1) end
local mcp = args.mcp or "Tools/ok-game-mcp/target/release/ok-game-mcp.exe"
if args.crops then lfs.mkdir(args.crops) end
local root = (io.popen("cd"):read("l") or "."):gsub("\\", "/")
local function abs(p) return p:match("^%a:") and p or (root .. "/" .. p) end

local cards = {}
for f in lfs.dir(args.a) do local n = f:match("^(.+)%.png$"); if n then cards[#cards + 1] = n end end
table.sort(cards)

local function q(s) return '"' .. s:gsub('"', '\\"') .. '"' end
local rows, missing = {}, {}
for _, card in ipairs(cards) do
  local a, b = abs(args.a) .. "/" .. card .. ".png", abs(args.b) .. "/" .. card .. ".png"
  local f = io.open(b, "rb")
  if not f then missing[#missing + 1] = card
  else
    f:close()
    local json = ('{"a":"%s","b":"%s"%s}'):format(a, b,
      args.crops and (',"crop":"' .. abs(args.crops) .. "/" .. card .. '.png"') or "")
    -- cmd.exe drops the outer quotes when BOTH the program and an argument are quoted ("'Tools' is not recognized"),
    -- so the program path goes in unquoted; it has no spaces.
    local p = io.popen(("%s call image_diff %s 2>&1"):format(mcp:gsub("/", "\\"), q(json)))
    local t = p:read("a"); p:close()
    local function num(k) return tonumber(t:match('"' .. k .. '"%s*:%s*([%d%.%-]+)') or "") end
    -- Never fall back to zero on an unreadable answer: a comparison that silently reports "no difference" because
    -- the call failed is indistinguishable from a clean pass, and that is how a whole 101-card run was wasted once
    -- already (2026-12-02, Docs/ERROR_LOG.md). An answer without `tile` in it is printed raw and counted as a failure.
    if num("tile") == nil then
      rows[#rows + 1] = { card = card, note = "UNREADABLE " .. t:gsub("%s+", " "):sub(1, 120) }
    else
      rows[#rows + 1] = {
        card = card, mean = num("mean") or 0, worst = num("tile"),
        x = num("x") or -1, y = num("y") or -1, changed = num("changed_px") or 0,
      }
    end
  end
end

table.sort(rows, function(l, r) return (l.worst or 0) > (r.worst or 0) end)
print(("%-6s %8s %10s %10s %s"):format("card", "mean", "worstTile", "changed>80", "worst tile at"))
for _, r in ipairs(rows) do
  if r.note then print(("%-6s %s"):format(r.card, r.note))
  else print(("%-6s %8.3f %10.2f %10d  (%d,%d)"):format(r.card, r.mean, r.worst, r.changed, r.x, r.y)) end
end
if #missing > 0 then print("missing in b: " .. table.concat(missing, ",")) end
print(("cards=%d compared=%d"):format(#cards, #rows))
