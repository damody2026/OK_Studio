-- The card reader a test has just started.
--   log = require("ok.reader").own(log, call)
-- `ok-game-mcp` starts the reader of the tree it lies in: with another tree's program (or from another tree's folder) the test
-- runs on that tree's build and says nothing of it (2026-12-23, Docs/ERROR_LOG.md). So the log has to be under this tree, and
-- the project on its command line has to be this tree's; else that reader is stopped and the test fails.
--   log:  its path as reader_launch gave it     call: function(tool, params), the test's own way to ok-game-mcp
local ok = require "ok"
local path, fs = require "ok.path", require "okfs"
local reader = {}

local function plain(p) return (p:gsub("\\", "/"):gsub("/+", "/"):lower()) end

-- nil when `log` (its first lines: `head`) is of a reader of the tree `root`, else what is wrong.
function reader.foreign(log, head, root)
  root = plain(root):gsub("/$", "") .. "/"
  if plain(log):sub(1, #root) ~= root then return "its log is " .. log end
  local project = head:match("([^\"%s]+%.uproject)")
  if project and plain(project):sub(1, #root) ~= root then return "it runs " .. project end
end

function reader.own(log, call)
  local head = ""
  for _ = 1, 50 do
    local f = io.open(log, "rb")
    if f then head = f:read(262144) or ""; f:close() end
    if head:find(".uproject", 1, true) then break end
    fs.sleep(.1)
  end
  local wrong = reader.foreign(log, head, ok.root)
  if not wrong then return log end
  local lane = head:match("%-OKLane=([%w_%-]+)")
  if lane then call("reader_stop", { lane = lane }) end
  io.write("FAIL  the reader is not this tree's (" .. ok.root .. "): " .. wrong .. (lane and "; stopped" or "; it runs on, lane unknown") .. "\n")
  os.exit(1)
end

-- What the reader's text table says for an id ("reader.hair.use_hair_color"), in every language it has: a test names a button
-- by its id, so it finds it whatever language that reader is in.
local LANGUAGES = { "zh-TW", "zh-CN", "en", "ja" }
function reader.texts(id)
  local section, key = id:match("^(.*)%.([^.]+)$")
  local out = {}
  for _, lang in ipairs(LANGUAGES) do
    local f = assert(io.open(ok.root .. "/Content/IndependentResources/StreetSocialData/Localization/" .. lang .. "/ui_text.toml", "r"))
    local here
    for line in f:lines() do
      here = line:match("^%[([%w_%.]+)%]") or here
      local text = here == section and line:match("^" .. key .. '%s*=%s*"(.-)"%s*$')
      if text then out[#out + 1] = text end
    end
    f:close()
  end
  assert(#out == #LANGUAGES, id .. " is not in every language's table")
  return out
end

-- A script that works the reader with ui_mouse moves the computer's own cursor (OKSlateInput.cpp, SetCursorPos) and takes it
-- from whoever sits there. The user, 2026-12-24: do not move my mouse. So such a script stops here, before it starts a reader,
-- unless the user himself asked for this run: --take-my-mouse. An agent never adds that on its own.
function reader.takes_the_mouse(args)
  for _, a in ipairs(args) do if a == "--take-my-mouse" then return end end
  io.stderr:write("NOT RUN: this script moves the computer's own mouse. Only when the user asks for it: --take-my-mouse\n")
  os.exit(2)
end

return reader
