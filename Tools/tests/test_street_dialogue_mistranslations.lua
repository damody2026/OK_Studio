-- Tools\lua\lua.exe Tools\tests\test_street_dialogue_mistranslations.lua   (from the project root)
--
-- 守门测：街区原作台词里已知的误译，三种语言实际显示的字幕都不能再是那个误译。
-- 「实际显示」照游戏的查法（OKStreetSocialLocale.inl LoadUiTexts）：Localization/<lang>/dialogue.json 里有这个 key 就用它，
-- 没有就退回执行期资料自带的中文（text_zh）。key = SHA-1(jp .. U+001F .. 执行期 text_zh) 的前 16 码（i18n_merge_dialogue.lua）。
--
-- 这些表与执行期资料都是原作衍生资料、不进版控（Tools/original_data_manifest.json）。读不到就是 FAIL，不是跳过：
-- 这支测在没有资料的 checkout 上不能「通过」。
--
-- 反面测试：OK_DIALOGUE_LOC=<改之前的 Localization 资料夹> 指向旧表，必须 FAIL。
-- 相关：Docs/STREET_ERRORS.md 2026-12-04「出柜」（攻略 R2 #21）。
local ok = require "ok"
local T = ok.test.suite("street_dialogue_mistranslations")
local json, path = ok.json, ok.path

local DATA = ok.root .. "/Content/IndependentResources/StreetSocialData/RuntimeV5"
local LOC = os.getenv("OK_DIALOGUE_LOC") or (ok.root .. "/Content/IndependentResources/StreetSocialData/Localization")

-- 已知误译：原文含 jp 的那几句，字幕里不能出现 forbid 里的任何一个（Lua pattern，比对时英文转小写）。
local KNOWN = {
  -- カミングアウト在胸部话题里是「你这算哪门子的坦白」，不是「出柜」（话题 42，TopicTalkRare_07）。
  { jp = "カミングアウト", forbid = { "出柜", "出櫃", "coming%-out", "coming out" } },
}
local LANGS = { "zh-TW", "zh-CN", "en" }

local function key_of(jp, zh) return ok.hash.sha1(jp .. "\31" .. zh):sub(1, 16) end

-- 话题台词（jp、执行期 text_zh），全部走一遍：比 i18n_merge_dialogue.lua 的 lines() 宽，漏不掉。
local function topic_lines()
  local out = {}
  local function walk(t)
    if type(t) ~= "table" then return end
    if type(t.text_jp) == "string" then out[#out + 1] = { t.text_jp, t.text_zh or "" } end
    for _, v in pairs(t) do walk(v) end
  end
  walk(json.decode(path.read_text(DATA .. "/topics.json")))
  return out
end

T:case("已知误译在三种语言的字幕里都没有了", function(t)
  t:truthy(path.is_file(DATA .. "/topics.json"), "读不到 " .. DATA .. "/topics.json（原作衍生资料，用 original_data.lua restore 还原）")
  local tables = {}
  for _, lang in ipairs(LANGS) do
    local file = LOC .. "/" .. lang .. "/dialogue.json"
    t:truthy(path.is_file(file), "读不到 " .. file)
    tables[lang] = json.decode(path.read_text(file))
  end
  local lines = topic_lines()
  for _, known in ipairs(KNOWN) do
    local hits = 0
    for _, line in ipairs(lines) do
      local jp, zh = line[1], line[2]
      if jp:find(known.jp, 1, true) then
        hits = hits + 1
        local key = key_of(jp, zh)
        for _, lang in ipairs(LANGS) do
          local shown = tables[lang][key] or zh
          local low = shown:lower()
          for _, bad in ipairs(known.forbid) do
            t:is_nil(low:find(bad), ("%s %s 还是误译「%s」：%s（原文 %s）"):format(lang, key, bad, shown, jp))
          end
        end
      end
    end
    -- 一句都没对上就是资料变了或这支测读错地方，不能当成通过。
    t:truthy(hits > 0, "原文含「" .. known.jp .. "」的台词一句都没找到：测不到东西")
  end
end)

T:run()
