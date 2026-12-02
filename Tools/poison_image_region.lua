-- Write a copy of a picture with one small square shifted, to prove a picture-comparison gate can see a small
-- local change. A gate that only reads the whole image's mean cannot: a pupil can vanish while the mean barely
-- moves (2026-12-01, Docs/ERROR_LOG.md). Use it as the negative test for any such gate, never skip it.
--
--   Tools\lua\lua.exe Tools\poison_image_region.lua IN OUT X Y SIZE DELTA

local image = require("ok.image")
local src, dst = arg[1], arg[2]
local x0, y0 = tonumber(arg[3]), tonumber(arg[4])
local size, delta = tonumber(arg[5]) or 24, tonumber(arg[6]) or 90
local img = image.load(src, "RGB")
local out = image.new(img.width, img.height, "RGB", { 0, 0, 0 })
for y = 0, img.height - 1 do
  for x = 0, img.width - 1 do
    local r, g, b = img:get(x, y)
    if x >= x0 and x < x0 + size and y >= y0 and y < y0 + size then
      r = math.max(0, math.min(255, r + delta))
      g = math.max(0, math.min(255, g - delta))
      b = math.max(0, math.min(255, b + delta))
    end
    out:set(x, y, r, g, b)
  end
end
out:save(dst)
print(("poisoned %dx%d at (%d,%d) size %d delta %d -> %s"):format(img.width, img.height, x0, y0, size, delta, dst))
