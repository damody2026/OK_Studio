-- 配種影片：每一對「母 2 秒、父 2 秒、子 5 秒（正面 2 秒、側面 1.5 秒、背面 1.5 秒）」接成一支無聲 mp4。
--
--   Tools\lua\lua.exe Tools\breed_video.lua --shots <三視圖資料夾> --out <影片.mp4> [--fps 30]
--     [--pair 母,父,子]...
--
-- `--shots` 的資料夾裡一張圖叫 `<前綴>-front.png`／`-side.png`／`-back.png`；`--pair` 給三個前綴（母、父、子），
-- 可重複，順序就是影片的順序。父母只放正面（影片裡他們各只有 2 秒），子女三面都放。
-- 沒有 `--pair` 時照資料夾裡 `parent-*`／`child*-` 的名字自己配：子女前綴 `childN-<母>_x_<父>`，母父各取
-- `parent-<名>`。ffmpeg 在 Tools/ffmpeg。
package.path = 'Tools/lua/?.lua;' .. package.path
local ok = require 'ok'
local path, proc = ok.path, ok.proc

local o, i = { fps = 30 }, 1
local argv = { ... }
while i <= #argv do
  local k = (argv[i] or ''):gsub('^%-%-?', ''):lower()
  local v = argv[i + 1]
  if k == 'shots' then o.shots = v; i = i + 2
  elseif k == 'out' then o.out = v; i = i + 2
  elseif k == 'fps' then o.fps = tonumber(v) or 30; i = i + 2
  elseif k == 'pair' then o.pair = o.pair or {}; o.pair[#o.pair + 1] = v; i = i + 2
  else error('unknown option: ' .. tostring(argv[i])) end
end
o.shots = o.shots or path.join(ok.root, 'Saved/BreedShots1126')
o.out = o.out or path.join(o.shots, 'breed.mp4')
local ffmpeg = path.join(ok.root, 'Tools/ffmpeg/ffmpeg.exe')

-- The shots a prefix names, by view.
local function shot(prefix, view)
  local p = path.join(o.shots, string.format('%s-%s.png', prefix, view))
  if not path.exists(p) then error('missing shot: ' .. p) end
  return p
end

-- Pairs as given, else read off the folder: every `childN-<mother>_x_<father>` with both parents shot.
local pairs_list = {}
if o.pair then
  for _, spec in ipairs(o.pair) do
    local m, f, c = spec:match('^(.-),(.-),(.*)$')
    if not m then error('--pair wants mother,father,child prefixes: ' .. spec) end
    pairs_list[#pairs_list + 1] = { m, f, c }
  end
else
  local names = {}
  for _, p in ipairs(path.glob(o.shots, 'child*-front.png')) do names[#names + 1] = path.name(p) end
  table.sort(names)
  for _, n in ipairs(names) do
    local child = n:gsub('%-front%.png$', '')
    local m, f = child:match('^child%d+%-(.+)_x_(.+)$')
    if m then pairs_list[#pairs_list + 1] = { 'parent-' .. m, 'parent-' .. f, child } end
  end
end
if #pairs_list == 0 then error('no pairs in ' .. o.shots) end

-- One image, one stretch of the film: ffmpeg wants the still looped at the output rate.
local args = { ffmpeg, '-v', 'error', '-y' }
local plan = {}
for _, p in ipairs(pairs_list) do
  plan[#plan + 1] = { shot(p[1], 'front'), 2.0 }
  plan[#plan + 1] = { shot(p[2], 'front'), 2.0 }
  plan[#plan + 1] = { shot(p[3], 'front'), 2.0 }
  plan[#plan + 1] = { shot(p[3], 'side'), 1.5 }
  plan[#plan + 1] = { shot(p[3], 'back'), 1.5 }
end
for _, s in ipairs(plan) do
  args[#args + 1] = '-loop'; args[#args + 1] = '1'
  args[#args + 1] = '-t'; args[#args + 1] = tostring(s[2])
  args[#args + 1] = '-i'; args[#args + 1] = s[1]
end
local filter = {}
for n = 1, #plan do
  filter[#filter + 1] = string.format('[%d:v]scale=1920:1080:force_original_aspect_ratio=decrease,' ..
    'pad=1920:1080:(ow-iw)/2:(oh-ih)/2,setsar=1,fps=%d[v%d];', n - 1, o.fps, n)
end
for n = 1, #plan do filter[#filter + 1] = string.format('[v%d]', n) end
filter[#filter + 1] = string.format('concat=n=%d:v=1:a=0[out]', #plan)
args[#args + 1] = '-filter_complex'; args[#args + 1] = table.concat(filter)
-- (this ffmpeg build has no libx264; libopenh264 is the CPU encoder it does have, and it takes a bitrate, not a crf)
for _, a in ipairs({ '-map', '[out]', '-an', '-c:v', 'libopenh264', '-b:v', '8M',
  '-pix_fmt', 'yuv420p', o.out }) do args[#args + 1] = a end

local r = proc.run(args, { capture = true })
if not r.ok then
  io.write((r.stderr or '') .. (r.stdout or ''), '\n')
  error('ffmpeg failed')
end
print(string.format('BREEDVIDEO pairs=%d seconds=%.1f out=%s', #pairs_list, #pairs_list * 9.0, o.out))
