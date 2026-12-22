-- The reader's picker pictures and kind frames, asked of a running reader (KK, KKS and classic):
--
--   Tools\lua\lua.exe Tools\tests\reader_pictures_smoke.lua [kk|kks|classic ...]   (a reader of this checkout with a card in 3D)
--
-- Every tile either shows its picture or says there is none: a blank one is a failure, and so is a page with hardly any
-- picture (2026-12-22: mods keep their thumbnails under thumb/, which was passed over, and a tile without one said
-- nothing). The makeup page keeps a frame at each kind. Reverse: rename ReaderKK's WBP_OKPickTile, or read
-- `zipmod_bundle_named` again in appearance.rs `thumb_png` with the thumbnail cache emptied.
local ok = require "ok"
local proc, path, json = ok.proc, ok.path, ok.json
local exe = path.join(ok.root, "Tools/ok-game-mcp/target/release/ok-game-mcp.exe")
local failed = 0

local function exec(command)
  local r = proc.run({ exe, "call", "ui_exec", '{"command":"' .. command .. '"}' }, { cwd = ok.root, capture = true })
  local text = (r.stdout or "") .. (r.stderr or "")
  return (text:match('"output"%s*:%s*"(.-)"%s*\n') or text):gsub("\\r", ""):gsub("\\n", "\n")
end
local function check(good, what)
  if not good then failed = failed + 1 end
  io.write(good and "ok    " or "FAIL  ", what, "\n")
end
-- The page once nothing on it is being read any more.
local function page(category, sub)
  exec("ok.ReaderScreen category " .. category)
  exec("ok.ReaderScreen sub " .. sub)
  local text
  for _ = 1, 20 do
    ok.time.sleep(0.5)
    text = exec("ok.ReaderScreen pictures")
    if text:find("reading=0", 1, true) and not text:find("frame [^\n]*note=[^\n]*…") then break end
  end
  return text
end

local maker = { { "衣服", "上衣" }, { "衣服", "鞋子" }, { "頭髮", "前髮" }, { "配件", "飾品" } }
local sets = {
  { "kk", maker, true }, { "kks", maker, true },
  { "classic", { { "衣服", "外觀選擇" }, { "頭髮", "前髮" }, { "配件", "飾品" }, { "臉", "眉毛" } } },
}
local asked = {}
for _, name in ipairs(arg) do asked[name] = true end
for _, set in ipairs(sets) do
  if #arg > 0 and not asked[set[1]] then goto continue end
  exec("ok.ReaderUI use " .. set[1]); ok.time.sleep(2)
  for _, p in ipairs(set[2]) do
    local text = page(p[1], p[2])
    local pictures, none, reading, blank = text:match("picture=(%d+) none=(%d+) reading=(%d+) blank=(%d+)")
    local shown = tonumber(pictures or 0)
    check(shown > 0 and blank == "0" and reading == "0" and shown >= 4 * tonumber(none),
      ("%s %s: %s with a picture, %s none, %s reading, %s blank"):format(set[1], p[2], pictures, none, reading, blank))
  end
  if set[3] then
    local text = page("臉", "化妆")
    for _, target in ipairs({ "eyeshadow", "cheek", "lip", "facepaint0", "facepaint1" }) do
      check(text:find("frame maker.preview." .. target .. " ", 1, true) ~= nil, ("%s makeup frame %s"):format(set[1], target))
    end
  end
  ::continue::
end
io.write(failed == 0 and "all passed\n" or (failed .. " failed\n"))
os.exit(failed == 0 and 0 or 1)
