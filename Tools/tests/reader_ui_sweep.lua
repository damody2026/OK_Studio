-- Does a reader UI set hold up on real cards?
--
--   Tools\lua\lua.exe Tools\tests\reader_ui_sweep.lua --set swiss [--from 0] [--to 100]
--                                                     [--cards <folder>] [--out <report.txt>]
--
-- Opens every card of a folder in a reader that is already running (reader_launch it first, with that folder as
-- its card directory), walks the pages whose layout depends on the card -- the long property page, the two
-- picture pickers, the card wall -- and judges each one with "ok.ReaderScreen pagefit", which reports both the
-- open page against the left scroll box and the right column against its own (MISMATCH when either cannot be
-- scrolled to its end). Eyes are not the judge here: a page that is one row too tall looks fine in a screenshot.
--
-- It changes nothing and saves nothing in the game; the report is a text file under Saved/Reports/.
local ok = require "ok"
local proc = require "ok.proc"

local args = {
  set = ok.args.value(arg, "--set", "swiss"),
  cards = ok.args.value(arg, "--cards", "Content/CharacterCards/CrowdAPNG"),
  from = tonumber(ok.args.value(arg, "--from", "0")),
  to = tonumber(ok.args.value(arg, "--to", "-1")),
  out = ok.args.value(arg, "--out", ""),
}

-- CreateProcessW wants a real Windows path for the executable itself.
local MCP = require("ok.path").abs("Tools/ok-game-mcp/target/release/ok-game-mcp.exe"):gsub("/", "\\")

-- One call to the game. Returns the text it printed (stdout), or "" when the call itself failed.
local function call(tool, payload)
  local r = proc.run({ MCP, "call", tool, ok.json.encode(payload) }, { capture = true })
  return r.stdout or ""
end

local function exec(command) return call("ui_exec", { command = command }) end

-- The pages whose layout the card decides: how many accessories it wears, how many outfits, how long the names
-- are. Pages of plain sliders are the same height whatever the card, so they are not swept. Kept in category
-- order: each call costs about two seconds, so the two 配件 pages share one category call.
local PAGES = {
  { "配件", "全部屬性" },   -- the long page, where the group headings are
  { "配件", "飾品" },       -- a picture picker (素材格)
  { "衣服", "外觀選擇" },   -- the other picture picker
  { "人物卡總欄", "人物卡" }, -- the card wall
}

local function card_files(folder)
  local out = {}
  for name in require("lfs").dir(folder) do
    if name:lower():match("%.png$") then out[#out + 1] = name end
  end
  table.sort(out)
  return out
end

local files = card_files(args.cards)
local last = args.to >= 0 and math.min(args.to, #files - 1) or (#files - 1)
io.write(("%d cards in %s; sweeping %d..%d on set %s\n"):format(#files, args.cards, args.from, last, args.set))

exec("ok.ReaderUI use " .. args.set)

local lines, bad, checked = {}, 0, 0
local started = os.clock()
for i = args.from, last do
  local file = files[i + 1]
  -- The mailbox takes an absolute path only.
  local path = require("ok.path").abs(args.cards) .. "/" .. file
  -- The reader refuses a load while the one before is still being prepared: wait it out rather than call
  -- that card a failure.
  local loaded = ""
  -- Generously: the first visit to a picker page builds the appearance catalogue, which takes minutes.
  for _ = 1, 1200 do
    loaded = call("reader_call", { action = "load", path = path })
    if loaded:find('"card"', 1, true) or not loaded:find("busy", 1, true) then break end
    require("okfs").sleep(0.5)
  end
  if not loaded:find('"card"', 1, true) then
    bad = bad + 1
    lines[#lines + 1] = ("%s  LOAD FAILED"):format(file)
  else
    local category
    for _, page in ipairs(PAGES) do
      if page[1] ~= category then category = page[1]; exec("ok.ReaderScreen category " .. category) end
      exec("ok.ReaderScreen sub " .. page[2])
      -- A page is filled, then measured, and its scroll box re-takes the extent only once the height stops
      -- moving (every sixth frame): asked a moment too early it says MISMATCH and a second later says ok.
      -- So a MISMATCH is only believed after it has held for a second (measured 2026-11-28 on C003).
      local fit = exec("ok.ReaderScreen pagefit")
      for _ = 1, 4 do
        if not fit:find("MISMATCH", 1, true) then break end
        require("okfs").sleep(0.4)
        fit = exec("ok.ReaderScreen pagefit")
      end
      checked = checked + 1
      for line in fit:gmatch("[^\r\n]+") do
        if line:find("MISMATCH", 1, true) or line:find("no page", 1, true) then
          bad = bad + 1
          lines[#lines + 1] = ("%s  %s / %s  %s"):format(file, page[1], page[2], line:gsub("^%s+", ""))
        end
      end
    end
  end
  if (i - args.from) % 10 == 9 then
    io.write(("  %d cards, %d checks, %d bad, %.0f s\n"):format(i - args.from + 1, checked, bad, os.clock() - started))
    io.flush()
  end
end

local report = args.out ~= "" and args.out
  or ("Saved/Reports/reader-ui-sweep-%s-%s.txt"):format(args.set, os.date("%Y%m%d-%H%M%S"))
require("lfs").mkdir("Saved/Reports")
local f = assert(io.open(report, "wb"))
f:write(("set=%s cards=%d..%d checks=%d bad=%d\n\n"):format(args.set, args.from, last, checked, bad))
f:write(table.concat(lines, "\n"))
f:write("\n")
f:close()
io.write(("%d checks, %d bad; %s\n"):format(checked, bad, report))
os.exit(bad == 0 and 0 or 1)
