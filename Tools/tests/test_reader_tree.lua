-- ok.reader: a reader of another tree is told from this one's (no Unreal started).
--   Tools\lua\lua.exe Tools\tests\test_reader_tree.lua
local reader = require "ok.reader"
local HERE = '-game "E:/OpenKoikatsu/OpenKoikatsu.uproject" -OKLane=x'
local cases = {
  { "E:/OpenKoikatsu/Saved/Logs/CardReader/1.log", HERE, true },
  { "e:\\openkoikatsu\\Saved\\Logs\\1.log", HERE, true },
  { "C:/portable/OpenKoikatsu/Saved/Logs/CardReader/1.log", HERE, false },
  { "E:/OpenKoikatsu2/Saved/Logs/1.log", HERE, false },
  { "E:/OpenKoikatsu/Saved/Logs/1.log", "C:/portable/OpenKoikatsu/OpenKoikatsu.uproject -game", false },
}
for i, c in ipairs(cases) do
  local wrong = reader.foreign(c[1], c[2], "E:/OpenKoikatsu")
  assert((wrong == nil) == c[3], ("case %d: %s"):format(i, tostring(wrong)))
end
print(#cases .. " cases, OK")