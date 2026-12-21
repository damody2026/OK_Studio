-- ui_set on a choice control with an option it does not have must be refused, and the refusal must name the options it
-- has (OKGameControl SetValue, OKReaderScreen UOKDreamControl::SetValue, OKChoiceList). 2026-12-18: a sweep asked the
-- outfit combo of a four-outfit card for 服裝 7 for 90 s; the refusal only said "not one of the choices", the script
-- did not read it, and the silence was reported as a locked combo (Docs/ERROR_LOG.md 2026-12-21).
--
--   Tools\lua\lua.exe Tools\tests\test_ui_set_choice_refusal.lua <pid of a running card reader with a card open>
--
-- Only the reader with that pid in this checkout is addressed (its own port from Saved/OKControl/<pid>.json).
-- Reverse test: against a build without OKChoiceList (stage StudioFull-20261218-eb4887ce) case 2 fails -- the refusal
-- names no option.
local ok = require('ok')
local json, path, proc = ok.json, ok.path, ok.proc
local T = ok.test.suite('ui_set choice refusal')
local root = ok.root
local pid = assert(tonumber(arg[1]), 'usage: test_ui_set_choice_refusal.lua <reader pid>')
local inst = json.decode(assert(path.read_text(path.join(root, 'Saved/OKControl/' .. pid .. '.json')), 'no instance file for pid ' .. pid))
local port = assert(tonumber(inst.port_ui), 'no port_ui')
local mcp = path.join(root, 'Tools/ok-game-mcp/target/release/ok-game-mcp.exe')
local KEY = 'OKGalleryWidget/OutfitCombo'

local function call(tool, payload)
  local body = next(payload) == nil and '{}' or json.encode(payload)
  local r = proc.run({ mcp, 'call', tool, body }, { capture = true, merge = true, timeout = 120, env = { OK_ROOT = root, OK_CONTROL_PORT = tostring(port) } })
  return r.code, (r.stdout or ''):gsub('%(answered by pid[^)]*%)%s*$', '')
end
local function combo()
  local _, text = call('ui_widgets', {})
  local ok_, w = pcall(json.decode, text)
  if not ok_ then return nil end
  for _, c in ipairs(w.controls or {}) do if c.key == KEY then return c end end
end

local c = combo()
T:case('the outfit combo is on screen with its options', function(t)
  t:truthy(c, 'no ' .. KEY .. ' on screen (open a card first)')
  t:greater(#c.choices, 0)
end)
T:case('an option the combo does not have is refused, naming the options it has', function(t)
  local missing = '服裝 ' .. (#c.choices + 50)
  local code, text = call('ui_set', { key = KEY, value = missing })
  t:ne(code, 0, 'ui_set accepted ' .. missing .. ': ' .. text)
  t:contains(text, 'not one of the choices', 'the refusal')
  t:contains(text, c.choices[1], 'the refusal names the options')
  t:contains(text, c.choices[#c.choices], 'the refusal names the last option too')
  local after = combo()
  t:eq(after and after.value, c.value, 'the selection did not move')
end)
T:case('an option it has is accepted', function(t)
  local code, text = call('ui_set', { key = KEY, value = c.value })
  t:eq(code, 0, text)
end)
-- The pid is arg[1], which ok.test would otherwise take as a case-name filter.
T:run({ filter = '' })
