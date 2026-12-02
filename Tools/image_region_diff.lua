-- Luma diff of two pictures inside ONE rectangle, in block x block tiles.
--
--   Tools\lua\lua.exe Tools\image_region_diff.lua A B [--rect x0,y0,x1,y1] [--mask x0,y0,x1,y1]... [--block 24]
--
-- `image_diff` has no region, and over a whole reader window the answer is decided by things that are not the
-- picture: the loading toast (present in one run, gone in the other) and the FPS read-out in the corner
-- (214 FPS vs 408 FPS) both beat anything the character does (2026-12-02). So any gate on the character compares
-- the 3D view only, with those two outside the rectangle.
-- Prints the rectangle's mean |diff|, the worst tile's mean and its top-left corner, and the pixels past 80.
-- Nothing here may fall back to a number when a file cannot be read: it errors out instead (a comparison that
-- quietly says "no difference" looks exactly like a clean pass, Docs/ERROR_LOG.md).

local image = require("ok.image")
local a, b = arg[1], arg[2]
if not a or not b then io.stderr:write("usage: image_region_diff.lua A B [--rect x0,y0,x1,y1] [--block N]\n"); os.exit(1) end
local rect, block, masks = { 530, 130, 1190, 940 }, 24, {}
do
  local i = 3
  while arg[i] do
    if arg[i] == "--rect" then
      rect = {}
      for n in arg[i + 1]:gmatch("[^,]+") do rect[#rect + 1] = tonumber(n) end
      if #rect ~= 4 then error("--rect needs x0,y0,x1,y1") end
    elseif arg[i] == "--mask" then
      -- A rectangle inside --rect to leave out. The reader draws its height ruler over the 3D view at x 570..620,
      -- and the ruler's ticks do not land on the same pixel in two runs of the SAME configuration (worst tile 9.0
      -- between two "off" runs of C072), so a gate that includes it reports a difference that is not the character.
      local m = {}
      for n in arg[i + 1]:gmatch("[^,]+") do m[#m + 1] = tonumber(n) end
      if #m ~= 4 then error("--mask needs x0,y0,x1,y1") end
      masks[#masks + 1] = m
    elseif arg[i] == "--block" then block = tonumber(arg[i + 1])
    else error("unexpected argument " .. arg[i]) end
    i = i + 2
  end
end

local ia, ib = image.load(a, "RGB"), image.load(b, "RGB")
if ia.width ~= ib.width or ia.height ~= ib.height then
  error(("sizes differ: %dx%d vs %dx%d"):format(ia.width, ia.height, ib.width, ib.height))
end
local x0 = math.max(0, rect[1])
local y0 = math.max(0, rect[2])
local x1 = math.min(ia.width, rect[3])
local y1 = math.min(ia.height, rect[4])

local function luma(img, x, y)
  local r, g, bl = img:get(x, y)
  return 0.299 * r + 0.587 * g + 0.114 * bl
end

local function masked(x, y)
  for _, m in ipairs(masks) do
    if x >= m[1] and x < m[3] and y >= m[2] and y < m[4] then return true end
  end
  return false
end

local total, count, changed = 0, 0, 0
local worst, wx, wy = -1, -1, -1
for ty = y0, y1 - 1, block do
  for tx = x0, x1 - 1, block do
    local sum, n = 0, 0
    for y = ty, math.min(ty + block, y1) - 1 do
      for x = tx, math.min(tx + block, x1) - 1 do
        if not masked(x, y) then
          local d = math.abs(luma(ia, x, y) - luma(ib, x, y))
          sum = sum + d
          n = n + 1
          if d > 80 then changed = changed + 1 end
        end
      end
    end
    if n > 0 then
      total = total + sum
      count = count + n
      local m = sum / n
      if m > worst then worst = m; wx = tx; wy = ty end
    end
  end
end
print(("mean %.3f worstTile %.2f at (%d,%d) changed>80 %d"):format(total / math.max(1, count), worst, wx, wy, changed))
