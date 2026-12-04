-- 攻略 R2 #31: her answer to "he is silent, speak up" is the one reply read for a goodbye. Which reply that is must be
-- told by the kind of the turn that went out, never by comparing its text (a value is not an identity: two nudges with
-- the same seconds, a held one sent later, a line of his that reads the same).
--   Tools\lua\lua.exe Tools\tests\test_street_nudge_identity.lua [source dir]
-- The source dir defaults to Source/OpenKoikatsu; pass another (an older checkout's files) to see the guard fail there.
local dir = arg[1] or 'Source/OpenKoikatsu'
local function read(name)
  local f = io.open(dir .. '/' .. name, 'rb'); if not f then print('FAIL cannot read ' .. dir .. '/' .. name); os.exit(1) end
  local s = f:read('a'); f:close(); return s
end
local scene, live = read('OKStreetSocialScene.cpp'), read('OKStreetSocialLiveTalk.inl')
local fails = 0
local function check(ok, what) print((ok and 'ok   ' or 'FAIL ') .. what); if not ok then fails = fails + 1 end end

-- where FinishFreeTalk decides the reply answers a silence nudge
local def = scene:match('const bool SilenceAnswer=([^;]*);')
check(def ~= nil, 'FinishFreeTalk defines SilenceAnswer' .. (def and (' (= ' .. def .. ')') or ''))
check(def and not def:find('==', 1, true) and not def:find('Text', 1, true), 'SilenceAnswer is not a text comparison')
check(not (scene .. live):find('SilenceNudgeText', 1, true), 'no SilenceNudgeText (the nudge kept as its words) left')
-- the kind is set where the nudge is made and carried with the request
local send = live:match('void AOKStreetSocialScene::FreeTalkSendNudge%b()%b{}')
check(send and send:find('SilenceNudgeDraft=', 1, true) ~= nil, 'FreeTalkSendNudge marks its draft as a nudge')
check(scene:find('FreeTalkInFlightNudge=Nudge', 1, true) ~= nil, 'SendFreeTalk records the kind of the request it sends')
check(scene:find('DeferredNotes.Add({Text,Nudge})', 1, true) ~= nil, 'a held note keeps its kind')

if fails > 0 then print(('FAIL %d check(s)'):format(fails)); os.exit(1) end
print('PASS nudge identity')
