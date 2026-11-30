-- Diffs two library record dumps (oklib.rs dump_library): the key is the line without its last field (the value's
-- sha256). Prints added / changed / removed counts and every changed or removed key, and the added keys.
--   lua records_diff.lua <before> <after>
local function load(f)
  local t, n = {}, 0
  for line in io.lines(f) do
    local key, hash = line:match("^(.*)\t([^\t]*)$")
    if key then t[key] = hash; n = n + 1 end
  end
  return t, n
end
local before, nb = load(arg[1])
local after, na = load(arg[2])
local added, changed, removed = {}, {}, {}
for k, h in pairs(after) do
  if before[k] == nil then added[#added + 1] = k elseif before[k] ~= h then changed[#changed + 1] = k end
end
for k in pairs(before) do if after[k] == nil then removed[#removed + 1] = k end end
print(("before %d  after %d  added %d  changed %d  removed %d"):format(nb, na, #added, #changed, #removed))
table.sort(changed); table.sort(removed); table.sort(added)
for _, k in ipairs(changed) do print("CHANGED", k) end
for _, k in ipairs(removed) do print("REMOVED", k) end
for _, k in ipairs(added) do print("ADDED", (k:gsub("\t", " "):sub(1, 160))) end
