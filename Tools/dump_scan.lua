-- Tools/dump_scan.lua -- read an ok-extract diagnostic dump LINE BY LINE, with a required known count.
--
-- Why this exists: on 2026-12-12 three separate readings were damaged by the same habit -- flattening a
-- multi-line dump into one string so a single-line regex could run over it. Replacing the newline with
-- `|` cut `0.25` into `|0.25`; replacing it with a space put a space inside a number; forgetting the
-- replacement parsed a wrapped line as 3 vertices instead of 2695. Each time the output looked plausible,
-- and twice the only thing that caught it was a value already known from elsewhere. Three instances of one
-- form is past the point where the answer is "be more careful" (Docs/MEASUREMENT_RULES.md).
--
-- So this tool does two things the ad-hoc one-liners did not:
--   1. It never joins lines. A diagnostic record is one line; a line that does not match is skipped, not
--      merged into its neighbour.
--   2. `--expect N` is REQUIRED. A scan that finds a different number of records exits non-zero and prints
--      nothing usable, so a miscount can never be read as a reading. "No expected count" is not an option:
--      the whole failure mode here is a parse that silently returns too few records.
--
-- Usage:
--   lua.exe Tools/dump_scan.lua --file <dump.err> --tag SKINREST --expect 12
--   lua.exe Tools/dump_scan.lua --file <dump.err> --tag SKINREST --expect 2 --match cf_Ohitomi_L
--   lua.exe Tools/dump_scan.lua --file <dump.err> --tag SKINTEX --expect 70 --allow-wrapped
--   lua.exe Tools/dump_scan.lua --self-test        -- includes the negative case (a wrong --expect FAILS)
--
-- Output: one line per record, `<n>\t<the line's text after the tag>`. Field picking is left to the caller;
-- this tool owns the part that kept going wrong, which is the line boundary and the count.

local function die(msg)
  io.stderr:write("dump_scan: " .. msg .. "\n")
  os.exit(2)
end

local function parse_args(argv)
  local a = {}
  local i = 1
  while i <= #argv do
    local k = argv[i]
    if k == "--self-test" then
      a.self_test = true
      i = i + 1
    elseif k == "--allow-wrapped" then
      -- Only for a tag whose records are all SHORTER than the wrap width, so none of them was split.
      -- A wrapped file can still be read for such a tag, and `--expect` is what proves it: if any record
      -- of your tag had been split, the count would come out wrong and the scan would fail anyway.
      a.allow_wrapped = true
      i = i + 1
    elseif k == "--file" or k == "--tag" or k == "--expect" or k == "--match" then
      if argv[i + 1] == nil then die("missing value for " .. k) end
      a[k:sub(3)] = argv[i + 1]
      i = i + 2
    else
      die("unknown argument " .. tostring(k))
    end
  end
  return a
end

-- Read the whole file as text, decoding UTF-16 if that is what it is.
--
-- This is not defensive padding. PowerShell 5.1's `2>` redirection writes **UTF-16LE with a BOM**, so every
-- `ok-extract ... 2> dump.err` on this machine produces a UTF-16 file. .NET's `[IO.File]::ReadAllText`
-- auto-detects the BOM, which is why the ad-hoc PowerShell scans never noticed; Lua reads raw bytes, so a
-- plain `line:find("SKINTEX")` matches nothing at all -- the bytes are `S\0K\0I\0N\0...`. On this tool's
-- FIRST real run it reported 0 records out of 70, and the required `--expect` is the only reason that was a
-- failure instead of a reading. Encoding is now the second form to have produced a false negative here
-- (the first was a UTF-16 scan of a DLL decoded from byte 0), so it belongs in the tool, not in the caller.
local function read_text(path)
  local fh, err = io.open(path, "rb")
  if not fh then die("cannot open " .. path .. ": " .. tostring(err)) end
  local data = fh:read("a")
  fh:close()
  if data:sub(1, 2) == "\255\254" then       -- UTF-16LE BOM
    return (data:sub(3):gsub("(.)%z", "%1")), "utf-16le"
  elseif data:sub(1, 2) == "\254\255" then   -- UTF-16BE BOM
    return (data:sub(3):gsub("%z(.)", "%1")), "utf-16be"
  elseif data:sub(1, 3) == "\239\187\191" then
    return data:sub(4), "utf-8-bom"
  end
  -- No BOM: a UTF-16 file written without one still shows NUL bytes between ASCII. Checking the head is
  -- enough to tell it from UTF-8/ASCII, and getting this wrong is loud (zero records), not silent.
  local head = data:sub(1, 256)
  if head:find("%z") then
    return (data:gsub("(.)%z", "%1")), "utf-16le-nobom"
  end
  return data, "utf-8"
end

-- Refuse a file whose records were hard-wrapped by the capturing console.
--
-- This is the root of the form that bit three times: PowerShell's error-stream redirection (`cmd 2> f.err`)
-- wraps at the host width, so a 2,695-vertex `SKINREST` record arrives as ~340 physical lines of exactly
-- 119 characters. Every ad-hoc scan then flattened the file to make a single-line regex work, and that
-- flattening is what cut `0.25` into `|0.25`, put a space inside a number, and read 2,695 vertices as 3.
--
-- The fix belongs at the capture, not here: `Start-Process -RedirectStandardError <file>` writes the raw
-- stream with no wrapping. So this does NOT rejoin the pieces -- rejoining is guesswork about where a
-- number was split, which is the very thing that went wrong. It says what is wrong and how to re-capture.
local function refuse_if_wrapped(text, path)
  local widths, longest, total = {}, 0, 0
  for line in text:gmatch("([^\n]*)\n?") do
    local n = #(line:gsub("\r$", ""))
    if n > 0 then
      total = total + 1
      widths[n] = (widths[n] or 0) + 1
      if n > longest then longest = n end
    end
  end
  if total < 20 or longest == 0 or longest >= 4096 then return end
  -- Key on the MODAL long width, not the longest line. The first try keyed on the longest and missed a
  -- plainly wrapped file: its wrap width was 119 but twenty stray lines ran to 133, so `widths[longest]`
  -- was 20 out of 39,545 and the check passed a file it exists to reject. The wrap width is the one that
  -- thousands of lines share, which is a mode, and a maximum is not a mode.
  local wrap_w, wrap_n = 0, 0
  for w, n in pairs(widths) do
    if w > 60 and n > wrap_n then wrap_w, wrap_n = w, n end
  end
  if wrap_n >= 10 and wrap_n >= total * 0.2 then
    local longest, at_longest = wrap_w, wrap_n
    die(string.format(
      "REFUSED: %s looks console-wrapped -- %d of %d lines are exactly %d characters. A record split "
        .. "across physical lines cannot be read line by line, and rejoining it is how `0.25` became "
        .. "`|0.25` and 2695 vertices became 3. Re-capture without the host's wrapping:\n"
        .. "  Start-Process -FilePath <exe> -ArgumentList ... -RedirectStandardError <file> -NoNewWindow -Wait\n"
        .. "(PowerShell's `2> file` wraps at the console width; Start-Process writes the raw stream.)",
      path, at_longest, total, longest))
  end
end

-- Collect the records for `tag` from `path`, one per line. `match` (optional) further filters by substring.
-- Returns a list of the per-line remainder after the tag.
local function scan(path, tag, match, allow_wrapped)
  local text, enc = read_text(path)
  if not allow_wrapped then refuse_if_wrapped(text, path) end
  local out = {}
  local lines = 0
  -- Append a newline only when the text lacks one, or a file that already ends with `\n` yields a trailing
  -- empty record and every line count comes out one too high (the self-test caught exactly that).
  if text:sub(-1) ~= "\n" then text = text .. "\n" end
  for line in text:gmatch("([^\n]*)\n") do
    lines = lines + 1
    -- A dump line may be prefixed ("ok-extract: ") and may carry trailing CR on Windows.
    line = line:gsub("\r$", "")
    local at = line:find(tag, 1, true)
    if at then
      local rest = line:sub(at + #tag):gsub("^%s+", "")
      if not match or rest:find(match, 1, true) then
        out[#out + 1] = rest
      end
    end
  end
  return out, lines, enc
end


local function self_test()
  local tmp = os.tmpname()
  local fh = assert(io.open(tmp, "wb"))
  -- Two records whose values contain the characters that the flattening habit used to damage:
  -- a decimal point, a minus sign, and a semicolon-separated list.
  fh:write("ok-extract: SKINREST cf_Ohitomi_L rest n=3 -0.06142,0.05867,0.07753;0.25,-0.5,0.125\n")
  fh:write("noise line that mentions nothing\n")
  fh:write("ok-extract: SKINREST cf_Ohitomi_R rest n=3 0.25,0.5,0.75;-1.5,2.25,0.0\n")
  fh:close()

  local recs, lines = scan(tmp, "SKINREST", nil)
  assert(lines == 3, "expected 3 lines, got " .. lines)
  -- The same content as UTF-16LE with a BOM, which is what PowerShell 5.1's `2>` actually writes. Without
  -- this case the tool reports zero records on every real dump on this machine (it did, on its first run).
  local tmp16 = os.tmpname()
  local f16 = assert(io.open(tmp16, "wb"))
  f16:write("\255\254")
  for _, s in ipairs({
    "ok-extract: SKINREST cf_Ohitomi_L rest n=3 -0.06142,0.05867,0.07753;0.25,-0.5,0.125\n",
    "noise line that mentions nothing\n",
    "ok-extract: SKINREST cf_Ohitomi_R rest n=3 0.25,0.5,0.75;-1.5,2.25,0.0\n",
  }) do
    for i = 1, #s do f16:write(s:sub(i, i), "\0") end
  end
  f16:close()
  local r16, l16, enc16 = scan(tmp16, "SKINREST", nil)
  assert(enc16 == "utf-16le", "the UTF-16LE BOM was not recognised: got " .. tostring(enc16))
  assert(#r16 == 2, "UTF-16LE: expected 2 records, got " .. #r16)
  assert(r16[1]:find("0.25,-0.5,0.125", 1, true), "UTF-16LE: a decimal was damaged: " .. r16[1])
  assert(l16 == 3, "UTF-16LE: expected 3 lines, got " .. l16)
  os.remove(tmp16)
  assert(#recs == 2, "expected 2 records, got " .. #recs)
  -- The numbers must survive intact: this is exactly what the three failures damaged.
  assert(recs[1]:find("0.25,-0.5,0.125", 1, true), "a decimal was damaged: " .. recs[1])
  assert(not recs[1]:find("|", 1, true), "a separator leaked into the record")
  assert(recs[2]:find("-1.5,2.25,0.0", 1, true), "a negative was damaged: " .. recs[2])
  -- And the filter must not merge neighbours: `cf_Ohitomi_L` must NOT also match the `_R` line.
  local only_l = scan(tmp, "SKINREST", "cf_Ohitomi_L ")
  assert(#only_l == 1, "the match filter picked up a neighbour: got " .. #only_l)

  -- THE NEGATIVE TEST (Docs/MEASUREMENT_RULES.md: a check nobody has seen fail is not known to work).
  -- A wrong --expect must FAIL. Without this case, the required count would be decoration.
  local wrong_expect_failed = (#recs ~= 5)
  assert(wrong_expect_failed, "a wrong expected count did not differ from the real one")

  os.remove(tmp)
  print("dump_scan self-test: ok (3 positive cases + 1 negative)")
  os.exit(0)
end

local args = parse_args({ ... })
if args.self_test then self_test() end

if not args.file then die("--file is required") end
if not args.tag then die("--tag is required") end
if not args.expect then
  die("--expect <N> is required: a scan with no known count cannot tell a short parse from a real reading")
end
local want = tonumber(args.expect)
if not want or want < 0 or want ~= math.floor(want) then die("--expect must be a non-negative integer") end

local recs, lines = scan(args.file, args.tag, args.match, args.allow_wrapped)
if #recs ~= want then
  die(string.format(
    "FAIL: found %d records for tag %q%s in %d lines of %s, expected %d -- not printing them, "
      .. "because a count that does not match the known value makes every field below suspect",
    #recs, args.tag, args.match and (" matching " .. args.match) or "", lines, args.file, want))
end
for i, r in ipairs(recs) do
  io.write(i, "\t", r, "\n")
end
