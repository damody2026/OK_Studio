-- The launcher's list of one game (Tools/street_sandbox_game.lua, what a player's sandbox copies) against the game's own
-- (Source/OpenKoikatsu/OKStreetSocialSaves.inl, OKStreetSaveFiles / OKStreetSaveDirs). Red when they differ, saying
-- which name is on which side only; red too when the .inl cannot be read or a list cannot be found in it (a test that
-- cannot see its subject must not pass).
--   Tools\lua\lua.exe Tools\tests\test_sandbox_game_list.lua [--inl <path>]
package.path = "Tools/?.lua;" .. package.path
local ok = require "ok"
local path = ok.path
local game = require "street_sandbox_game"

local inl = path.join(ok.root, "Source/OpenKoikatsu/OKStreetSocialSaves.inl")
for i = 1, #arg do if arg[i] == "--inl" then inl = arg[i + 1] end end

local fails = 0
local function check(cond, what) print((cond and "PASS " or "FAIL ") .. what); if not cond then fails = fails + 1 end end

-- The names in `static const TCHAR* <name>[]={ TEXT("a"), ... };` (the array may run over lines and carry comments after
-- its closing "};", which are left out).
local function array(text, name)
  local body = text:match("static%s+const%s+TCHAR%*%s+" .. name .. "%[%]%s*=%s*(%b{})")
  if not body then return nil end
  local out = {}
  for item in body:gmatch('TEXT%("([^"]*)"%)') do out[#out + 1] = item end
  return out
end

local function compare(label, theirs, ours)
  local in_game, in_launcher = {}, {}
  for _, n in ipairs(theirs) do in_game[n] = true end
  for _, n in ipairs(ours) do in_launcher[n] = true end
  local diff = {}
  for _, n in ipairs(theirs) do if not in_launcher[n] then diff[#diff + 1] = ("%s is in the game's list (OKStreetSocialSaves.inl) but not the launcher's (street_sandbox_game.lua)"):format(n) end end
  for _, n in ipairs(ours) do if not in_game[n] then diff[#diff + 1] = ("%s is in the launcher's list (street_sandbox_game.lua) but not the game's (OKStreetSocialSaves.inl)"):format(n) end end
  check(#diff == 0, ("%s: %d in the game's list, %d in the launcher's%s"):format(label, #theirs, #ours, #diff == 0 and ", the same" or ": " .. table.concat(diff, "; ")))
end

-- The game's rule for what a copied game leaves out (OKStreetSaveKeeps): `return !(<test>&&<test>)&&!<test>;` with each
-- test Name.StartsWith / EndsWith / Contains(TEXT("...")). Each !(...) term is one entry of street_sandbox_game.LEFT_OUT.
-- Returns the entries as sorted strings, or nil and why when the body is not in that shape.
local KIND = { StartsWith = "starts", EndsWith = "ends", Contains = "contains" }
local function split_top(s, sep)
  local out, depth, start, i = {}, 0, 1, 1
  while i <= #s do
    local c = s:sub(i, i)
    if c == "(" then depth = depth + 1 elseif c == ")" then depth = depth - 1
    elseif depth == 0 and s:sub(i, i + #sep - 1) == sep then out[#out + 1] = s:sub(start, i - 1); start = i + #sep; i = i + #sep - 1 end
    i = i + 1
  end
  out[#out + 1] = s:sub(start)
  return out
end
local function entry_text(e) -- {starts=..., ends=...} -> "contains=.. ends=.. starts=.."
  local parts = {}
  for _, k in ipairs({ "contains", "ends", "starts" }) do if e[k] then parts[#parts + 1] = k .. "=" .. e[k] end end
  return table.concat(parts, " ")
end
local function keeps_rule(text)
  local body = text:match("static%s+bool%s+OKStreetSaveKeeps%s*%b()%s*(%b{})")
  if not body then return nil, "OKStreetSaveKeeps not found" end
  local expr = body:match("return%s+(.-)%s*;%s*}$")
  if not expr then return nil, "no return expression in OKStreetSaveKeeps" end
  expr = expr:gsub("%s+", "")
  local entries = {}
  for _, term in ipairs(split_top(expr, "&&")) do
    local inner = term:match("^!(.+)$")
    if not inner then return nil, "a term that is not negated: " .. term end
    inner = inner:match("^%((.*)%)$") or inner
    local e = {}
    for _, test in ipairs(split_top(inner, "&&")) do
      local method, lit = test:match('^Name%.(%a+)%(TEXT%("([^"]*)"%)%)$')
      if not method or not KIND[method] then return nil, "a test this check does not know: " .. test end
      if e[KIND[method]] then return nil, "two " .. method .. " tests in one term: " .. term end
      e[KIND[method]] = lit
    end
    entries[#entries + 1] = entry_text(e)
  end
  table.sort(entries)
  return entries
end

local okread, text = pcall(path.read_text, inl)
check(okread and type(text) == "string" and #text > 0, "read the game's list from " .. inl .. (okread and "" or (": " .. tostring(text))))
if okread then
  local files, dirs = array(text, "OKStreetSaveFiles"), array(text, "OKStreetSaveDirs")
  check(files ~= nil and #files > 0, "found OKStreetSaveFiles in the .inl" .. (files and (" (" .. #files .. " names)") or ": not found, the format changed or the file is not the one"))
  check(dirs ~= nil and #dirs > 0, "found OKStreetSaveDirs in the .inl" .. (dirs and (" (" .. #dirs .. " names)") or ": not found, the format changed or the file is not the one"))
  if files and #files > 0 then compare("files", files, game.FILES) end
  if dirs and #dirs > 0 then compare("folders", dirs, game.DIRS) end
  local rule, why = keeps_rule(text)
  check(rule ~= nil and #rule > 0, "read the game's left-out rule (OKStreetSaveKeeps)" .. (rule and (" (" .. #rule .. " conditions)") or (": " .. tostring(why))))
  if rule and #rule > 0 then
    local ours = {}
    for _, e in ipairs(game.LEFT_OUT) do ours[#ours + 1] = entry_text(e) end
    table.sort(ours)
    compare("left-out conditions", rule, ours)
  end
end
print(fails == 0 and "ALL PASS" or (fails .. " FAILED"))
os.exit(fails == 0 and 0 or 1)
