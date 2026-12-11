-- 扫：以文字为量的门，看不看得到自己。
--
-- 判准（2026-12-11 更正过一次）：**那段被找的文字，在不在门自己的文字里** ——
-- 而**不是**「生产码里有没有它」。两边都有时，破坏生产码那一侧，门照样绿。
-- ⇒ 可判定的版本：**一道门若把自己这个档整个读进来（没有切掉测试区段）再 `contains`，
--   它的断言行自己就落在被量的文字里 ⇒ 自我满足。**
--
-- 用法：
--   Tools\lua\lua.exe Tools\tests\scan_self_matching_gates.lua [<根目录>]
-- 正控（照规矩：一支回报「我们没有这个问题」的扫描，要在一个**曾经有**那个问题的 commit 上
-- 跑一次，确认它点得出来）：
--   git archive 8af0fc0d7 Tools/ok-extract/src | tar -x -C <空资料夹>
--   Tools\lua\lua.exe Tools\tests\scan_self_matching_gates.lua <空资料夹>/Tools/ok-extract/src
--   -- 它必须点出 appearance/acc_parent.rs 里那道整档自读的门。
--
-- 输出：`SELFMATCH <档>:<行> <变数>` 一行一个；没有就 `SELFMATCH none`。
-- 结束码：找到 ⇒ 1，没找到 ⇒ 0。

local lfs = require("lfs")

local root = arg[1] or "Tools/ok-extract/src"

local function files(dir, out)
  out = out or {}
  for name in lfs.dir(dir) do
    if name ~= "." and name ~= ".." then
      local p = dir .. "/" .. name
      local mode = lfs.attributes(p, "mode")
      if mode == "directory" then files(p, out)
      elseif mode == "file" and name:sub(-3) == ".rs" then out[#out + 1] = p end
    end
  end
  return out
end

local function read(p)
  local f = io.open(p, "rb"); if not f then return nil end
  local s = f:read("a"); f:close(); return s
end

local found, scanned = {}, 0
for _, p in ipairs(files(root)) do
  local src = read(p)
  if src then
    local own = p:match("([^/\\]+)%.rs$") .. ".rs"
    -- 这个档有没有读自己
    local self_read = src:find('include_str!%(%s*"' .. own:gsub("%.", "%%.") .. '"%s*%)')
    if self_read then
      scanned = scanned + 1
      -- 每一个 `let <v> = include_str!("<自己>");` 都是一个「整档」变数，
      -- 除非下一行把它切掉（`&<v>[..<v>.find("#[cfg(test)]")`）。
      for v in src:gmatch('let%s+([%w_]+)%s*=%s*include_str!%(%s*"' .. own:gsub("%.", "%%.") .. '"%s*%)%s*;') do
        local sliced = src:find("%[%.%." .. v .. "%.find%(\"#%[cfg%(test%)%]\"%)")
        if not sliced then
          -- 这个整档变数有没有被拿去 contains／matches
          local pat = v .. "%.%s*contains%("
          local at = src:find(pat)
          if not at then at = src:find(v .. "%.%s*matches%(") end
          if at then
            local line = 1
            for _ in src:sub(1, at):gmatch("\n") do line = line + 1 end
            found[#found + 1] = string.format("%s:%d %s", p:gsub("\\", "/"), line, v)
          end
        end
      end
    end
  end
end

print(string.format("SELFMATCH scanned-self-reading-files=%d", scanned))
if #found == 0 then
  print("SELFMATCH none")
  os.exit(0)
end
for _, f in ipairs(found) do print("SELFMATCH " .. f) end
os.exit(1)
