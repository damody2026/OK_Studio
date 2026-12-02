-- How much of a fine pattern survives in one rectangle of a picture.
--
--   Tools\lua\lua.exe Tools\pattern_contrast.lua IMG x0,y0,x1,y1 [more rects...]
--
-- Prints, per rectangle: mean luma, RMS contrast (the standard deviation of luma) and the mean absolute
-- horizontal+vertical gradient. The gradient is the one that answers "are the lines still there": a pattern that
-- has been averaged away keeps its mean and loses its gradient.
--
-- Why two rectangles and not one: the comparison that means anything is the SAME pattern at two screen densities
-- in the SAME picture -- a patch facing the camera (where the texture is sampled near 1:1 and no filter can hurt
-- it) against a patch at a grazing angle. The frontal patch is the ground truth for what the pattern should look
-- like; how far the grazing patch falls below it is what is lost, and that is comparable between two renders
-- without needing them to be framed the same (2026-12-02).
--
-- A file that cannot be read is an error, never a zero.

local image = require("ok.image")
local path = arg[1]
if not path or not arg[2] then
  io.stderr:write("usage: pattern_contrast.lua IMG x0,y0,x1,y1 [more rects...]\n"); os.exit(1)
end
local img = image.load(path, "RGB")

local function luma(x, y)
  local r, g, b = img:get(x, y)
  return 0.299 * r + 0.587 * g + 0.114 * b
end

for i = 2, #arg do
  local r = {}
  for n in arg[i]:gmatch("[^,]+") do r[#r + 1] = tonumber(n) end
  if #r ~= 4 then error("rect " .. arg[i] .. " needs x0,y0,x1,y1") end
  local x0 = math.max(1, r[1])
  local y0 = math.max(1, r[2])
  local x1 = math.min(img.width - 2, r[3])
  local y1 = math.min(img.height - 2, r[4])
  local sum, sum2, grad, n = 0, 0, 0, 0
  for y = y0, y1 do
    for x = x0, x1 do
      local l = luma(x, y)
      sum = sum + l
      sum2 = sum2 + l * l
      grad = grad + math.abs(luma(x + 1, y) - l) + math.abs(luma(x, y + 1) - l)
      n = n + 1
    end
  end
  local mean = sum / n
  local rms = math.sqrt(math.max(0, sum2 / n - mean * mean))
  print(("%s rect %s: mean %.2f rms %.2f grad %.3f px %d"):format(path, arg[i], mean, rms, grad / n, n))
end
