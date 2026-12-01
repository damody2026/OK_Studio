-- Measure the sock's ribbing on a screenshot: how wide it is on screen, how many rib lines
-- survive and how much contrast they keep.
--
-- The sock is white / low chroma; the bodysuit over the leg is pink. A luminance threshold alone
-- lets the bodysuit in (2026-12-02: a 65 degree shot read "width 32.8, contrast 41", which is the
-- leg, not the sock), so the sock is cut out by chroma first and only then measured.
--
--   Tools\lua\lua.exe Tools\socks_rib_measure.lua <shot.png> [--x0 N] [--x1 N] [--y0 N] [--y1 N]
--                                                 [--no-chroma]   (the negative test: let the bodysuit back in)
--
-- Prints one line per image: rows used, mean sock width, mean rib count, mean contrast.
local ok=require("ok")
local image=require("ok.image")

local function parse(argv)
  local a={x0=0,x1=math.huge,y0=0,y1=math.huge,chroma=true,files={}}
  local i=1
  while i<=#argv do
    local v=argv[i]
    if v=="--no-chroma" then a.chroma=false
    elseif v=="--x0" or v=="--x1" or v=="--y0" or v=="--y1" then
      a[v:sub(3)]=tonumber(argv[i+1]); i=i+1
    else a.files[#a.files+1]=v end
    i=i+1
  end
  return a
end

-- One scan line: the first run of sock pixels wide enough to measure.
local function sock_run(img,y,x0,x1,chroma)
  local run_start,run_end
  for x=x0,x1 do
    local r,g,b=img:get(x,y)
    local hi=math.max(r,g,b)
    local lo=math.min(r,g,b)
    local lum=(r+g+b)/3
    -- White sock: bright and nearly colourless. The bodysuit is as bright but strongly pink,
    -- so hi-lo (chroma) is what separates them.
    local is_sock = lum>170 and (not chroma or hi-lo<26)
    if is_sock then
      if not run_start then run_start=x end
      run_end=x
    elseif run_start and x-run_end>3 then
      break
    end
  end
  if not run_start or run_end-run_start+1<12 then return nil end
  return run_start,run_end
end

-- Rib lines: luminance dips below the local mean, counted as transitions so one dip is one line.
local function ribs(img,y,x0,x1)
  local v={}
  for x=x0,x1 do local r,g,b=img:get(x,y); v[#v+1]=(r+g+b)/3 end
  local n=#v
  local lo,hi=math.huge,-math.huge
  for _,x in ipairs(v) do lo=math.min(lo,x); hi=math.max(hi,x) end
  local count,prev,depth=0,false,0
  for i=1,n do
    local a,b=math.max(1,i-2),math.min(n,i+2)
    local s=0
    for j=a,b do s=s+v[j] end
    local mean=s/(b-a+1)
    local dip=v[i]<mean-1.0
    if dip then depth=depth+(mean-v[i]) end
    if dip and not prev then count=count+1 end
    prev=dip
  end
  -- How much the ribs actually modulate the sock. hi-lo is one bright or dark pixel away from
  -- being wrong (a boot edge inside the run), so the spread of the whole run is reported too.
  local sum,sq=0,0
  for _,x in ipairs(v) do sum=sum+x end
  local mean=sum/n
  for _,x in ipairs(v) do sq=sq+(x-mean)^2 end
  return count,hi-lo,depth,math.sqrt(sq/n)
end

local args=parse({...})
if #args.files==0 then
  io.write("usage: socks_rib_measure.lua <shot.png> [--x0 N --x1 N --y0 N --y1 N] [--no-chroma]\n")
  os.exit(2)
end

for _,path in ipairs(args.files) do
  local img=assert(image.load(path,"RGB"))
  local x0=math.max(0,args.x0)
  local x1=math.min(img.width-1,args.x1)
  local y0=math.max(0,args.y0)
  local y1=math.min(img.height-1,args.y1)
  local rows,wsum,rsum,csum,dsum,ssum=0,0,0,0,0,0
  for y=y0,y1 do
    local a,b=sock_run(img,y,x0,x1,args.chroma)
    if a then
      local n,contrast,depth,sd=ribs(img,y,a,b)
      rows=rows+1; wsum=wsum+(b-a+1); rsum=rsum+n; csum=csum+contrast; dsum=dsum+depth; ssum=ssum+sd
    end
  end
  if rows==0 then
    io.write(string.format("%s: no sock rows found in the window\n",path))
  else
    io.write(string.format("%s%s rows=%d width=%.1f ribs=%.1f contrast=%.1f dip=%.1f sd=%.2f\n",
      path,args.chroma and "" or " [--no-chroma]",rows,wsum/rows,rsum/rows,csum/rows,dsum/rows,ssum/rows))
  end
end
