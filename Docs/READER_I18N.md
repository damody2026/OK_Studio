# 讀卡器的多語言：規矩與做法

2026-11-28。走查 UI-7（選簡體或英文時讀卡器幾乎沒變）收尾時寫下來的，給之後在讀卡器加字串的人看。
介面本身有好幾套版面（`classic`／`swiss`／`legacy`），見 [讀卡器的多套 UI](READER_UI_SETS.md)；這份講的是**字**，不是版面。

## 一句話

**畫面上的字一律從文字表來，程式裡只留 id；值（身分）永遠不是那個字。**

## 文字表在哪

```
Content/IndependentResources/StreetSocialData/Localization/<zh-TW|zh-CN|en>/ui_text.toml
```

讀卡器的區段都以 `reader.` 開頭。程式這一側兩支函式（[`Source/OpenKoikatsu/OKReaderText.h`](../Source/OpenKoikatsu/OKReaderText.h)）：

```cpp
OKReaderT(TEXT("reader.load.loaded"))                 // 沒有參數的
auto Args=MakeShared<FJsonObject>();
Args->SetNumberField(TEXT("count"),Absent.Num());
OKReaderMsg(TEXT("reader.load.loaded_missing_mods"),Args)   // 有參數的，走 ICU MessageFormat
```

查不到的 id 會原樣回傳那個 id，並在 log 記一次 `table has no id`。**驗收時 log 不該有這行。**

**文字表是開機時讀一次的。** 讀卡器在跑的時候改 `ui_text.toml`，畫面上照樣是舊句子；要**重開讀卡器**才看得到新的。「改了但看不到」和「改了沒生效」長得一模一樣，所以驗收新字串一律先重開（2026-12-04：在同一個行程裡改了 legacy 那一句，截圖仍是舊句，差點把舊句當成新句驗過；重開後才看到新句）。

## id 怎麼命名

`reader.<區段>.<鍵>`，兩層，小寫底線。區段照畫面的區域或流程分，不照檔案分：

| 區段 | 放什麼 |
|---|---|
| `reader.settings`、`reader.page`、`reader.chrome` | 設定七頁、頁面名稱、分頁列與返回鍵等外框 |
| `reader.cards`、`reader.load`、`reader.save`、`reader.breed` | 卡片牆、開卡、另存、配種 |
| `reader.anim`、`reader.pair` | 動畫區、配對流程 |
| `reader.appearance`、`reader.props`、`reader.clothes`、`reader.hair` | 外觀選擇、詳細編輯、服裝卡、HairDeck |
| `reader.bone`、`reader.style`、`reader.preg`、`reader.light`、`reader.phys`、`reader.display` | 骨骼／角色風格／腹部形變／光影／物理／顯示的滑桿與下拉 |
| `reader.speech`、`reader.voice`、`reader.capture`、`reader.drop`、`reader.mods`、`reader.studio`、`reader.ctl` | 語音、四視圖、拖放、mod、工作室、共用小字（`reader.ctl.reset`） |

**有 ASCII 鍵的表格，id 就用那個鍵**：`reader.style.<Key>`、`reader.preg.<Key>`、`reader.bone.<Category>`。
這種表格把 id 直接寫進那一列（欄位叫 `LabelId`），畫的時候才 `OKReaderT(Def.LabelId)`：

```cpp
struct FStyleControl { const TCHAR* Key; const TCHAR* LabelId; float Min; float Max; float T::* Field; };
{ TEXT("heads"), TEXT("reader.style.heads"), 7.f, 15.f, &T::Heads },
```

## 什麼算「身分」，不進文字表

身分是**拿來比對、存檔、組路徑或給外部程式讀的值**。它跟著語言變，東西就會壞掉。身分一律維持原樣（目前是繁體或原文），只有畫出來的字換：

- **頁面的 `Name`**：`ok.ReaderScreen <category>|<sub>` 的路徑、MCP 控制項的鍵（`Dream/設定／介面›遊戲目錄›遊戲目錄`）、`pages.json` 的 `bone_category` 都用它。顯示走 `name_id`／`label_id`。
- **來源資料的名字**：動作來源名、clip 名、state 名、角色卡檔名。它們是資料，不是句子。
- **下拉的那一列**：選到哪一列用「行號」或「key」判斷，不要比字。見下節。
- **MCP 的控制項名稱與工具說明**（`OKCharacterMCP*.cpp`）：agent 會對字串比對，語言一變就對不上。
- **存檔裡的值**：存檔存的一律是 key，不是畫面上的字。光影預設原本把顯示名寫進 `GameUserSettings` 的
  `OpenKoikatsu.ReaderLighting`，換語言後就讀不回自己的設定；現在存 `default`／`soft`／`custom` 這種 key，
  `LightingPresetKey()` 認得舊的中文名並就地升級。新的設定一開始就存 key。
- **`.dui` 裡的預設字**：`.dui` 留一個看得懂的預設，開機與換語言時由 `RefreshChromeLabels()` 覆寫。

### 資料那一側送 id，不送字（ok-extract → 讀卡器 → MCP）

畫面上的字不只來自程式，也來自 **`ok-extract` 回的資料**：素材格每一種 target 的名字、詳細屬性 4,384 格
的名字、外掛列與物理列。那些名字以前是 Rust 裡寫死的繁體，換語言不會跟著換
（[RUST_SIDE_I18N_PLAN_20261129.md](RUST_SIDE_I18N_PLAN_20261129.md)）。規矩和程式那一側一樣：

- **Rust 不翻**。每一列帶 `label_id`（名字是一句）或 `label_ids`（名字是路徑接出來的，一段一個 id，
  讀卡器用「／」接起來），`label` 留著當文字表沒有該 id 時的 fallback。
- **名字裡的變數走 `label_args`**（`配件欄 {n}：{category}`）。參數的值**自己是 id 時先解一層**
  （`category: "reader.appearance.acs_hair"`），所以兩百個配件格在每個語言的表裡只佔一列。
  一段自己要參數時，那一段寫成 `{"id":…,"args":{…}}`。
- **讀卡器只有一支 `OKReaderLabelOf`**（`OKReaderText.h`）：`label_ids` → `label_id` → `label` 都吃。
  畫面上要名字的地方（`TargetLabel`、`PropertyLabel`）都走它。
- **MCP 回的是身分**：`key` 才是拿來比對、寫回、當鍵用的東西，`label_id`／`label_ids` 原樣附在列裡
  讓呼叫端自己查表；`label` 這一欄回的是**當前語言的字**，給人看與 `query` 比對用，**不要當鍵**。
  （[READER_UI_APPEARANCE_API.md](READER_UI_APPEARANCE_API.md) 第 1 節有實際的列長什麼樣。）
- **不要用名字反推身分**。拆掉過三處：用「：」切出「配件欄 1」、把分類當成「：」後面那串字、
  目錄載完選「眉毛種類」是寫死的中文比對。都改成用 `key` 或 `category` 的編號。
- **守門在 Rust 這一側**：`appearance::label_id_tests` 與 `appearance::properties::label_id_tests`
  ——每個 id 三份表都要有，`reader.prop.*` 連反向也查（沒人畫的列也算錯）。

### 一句話問好幾千次：`OKReaderT` 有快取

詳細屬性一頁 2,190 列，每列的名字是三到四段 id，而且篩選與分頁會對**全部**列算一次名字——一次重建
就是上萬次進 `ok_rules.dll`，開卡會卡好幾分鐘（2026-11-30，[ERROR_LOG.md](ERROR_LOG.md)）。
`OKReaderT` 現在把每個 id 的結果記住，換語言時整個清掉。加新的 id 不用管這件事，但**把一句話換成一串
id 的時候，想一下呼叫它的那個迴圈跑幾次**。

### 不要留 `OKReaderT` 回傳字串的指標

`OKReaderT` 回傳的是 `FString`。`*OKReaderT(...)` 只在同一個完整運算式裡有效，當場傳給 `SetText`／`AddOption` 沒問題；寫進活過這一行的表格或成員就是**懸垂指標**（2026-11-28：物理後端下拉
畫出來的是那個位址當下的任何東西，像 `Public/KKCardTypes.h`）。表格那一欄存 id，要用的時候才取字。

### 下拉：值與顯示字要拆開

這是 UI-7 第五、六批抓到最多問題的地方。拆法有兩種，照情況挑：

1. **看行號**。哨兵（`選擇遊戲動作`、`選擇男角`、`選擇階段`…）都在第 0 列，選取一律 `GetSelectedIndex()>0` 或 `FindOptionIndex(...)-1`，不要比字。
   （改之前 `OnPairSelected` 比的是「選擇姿勢」四個字，可是另一個檔加的哨兵是「選擇動作」，那個比對從來沒中過。）
2. **另外存一排 key**，和下拉的列一一對應：`ECardSource`（卡片來源）、`PairCategoryKeys`（配對分組）、`BoneCategoryKeys`（骨骼分類）、`LightingRampKeys`（陰影）。
   比對、存檔、`pages.json` 都用 key；`BoneCategoryLabel(Key)` 只負責把 key 變成當下語言的字。

## ICU：複數不要用參數代換敷衍

`OKReaderMsg` 走 ICU MessageFormat。**英文的數量句一律用 `plural`**，不要只是把數字塞進去：

```toml
# en
cards_count = "{count, plural, one {# character card} other {# character cards}}. A click only selects one …"
root_ok     = "✓ mods/ found, {count, plural, one {# zipmod} other {# zipmods}}."
```

中文沒有單複數，照原句寫就好；`{count}` 仍然要在。`test_reader_text.lua` 會擋下「英文有 `{count}`／`{shown}`／`{seconds}` 卻沒有 plural」。

## 檢查：`Tools/tests/test_reader_text.lua`

```powershell
.\Tools\lua\lua.exe Tools\tests\test_reader_text.lua
```

六項：

1. 三個語言的 id 集合一模一樣（少一個、只有一個語言有，都算錯）。
2. 程式與 `pages.json`／`pages.swiss.json` 問到的每個 id，三個語言都查得到。
   收集方式：`OKReaderT(…)`／`OKReaderMsg(…)` 括號裡的 `TEXT("reader.…")`，**加上**整份原始碼裡所有
   `TEXT("reader.<區段>.<鍵>")`（表格那種把 id 當欄位的寫法），兩個點、結尾不是點；
   只有一個點的是 MCP 事件名，結尾是點的是 `Printf` 拼 id 的前綴，都不算。
3. 同一個 id 在三個語言吃一樣的參數（plural／select 的選擇子可以多出來）。
4. 英文的數量句有 plural。
5. 沒有人把 `*OKReaderT(...)`／`*OKReaderMsg(...)` 的指標放進活得比它久的地方（上一節）。判法是往前
   走到最近一個沒配對的開括號：`(` 是引數，放行；`{` 是初始化串列，擋下；走到 `;` 的再看那句有沒有
   宣告 `TCHAR*`。
6. 第 5 項自己的反面測試：拿兩種壞寫法與三種好寫法餵它，確認擋的擋、放的放。**第 5 項只有在抓得到的
   時候才有意義**，所以這一項跟著它一起留著。

順帶印兩個數字：文字表裡的 `reader.*` id、還寫死在程式裡的中文。

## 還沒搬的怎麼找：`Tools/list_reader_screen_text.lua`

```powershell
.\Tools\lua\lua.exe Tools\list_reader_screen_text.lua            # 每一類幾條
.\Tools\lua\lua.exe Tools\list_reader_screen_text.lua --screen   # 還要搬的
.\Tools\lua\lua.exe Tools\list_reader_screen_text.lua --unknown  # 還沒判過的
```

**判別看的是這個字面量待在哪一個呼叫裡，不是它讀起來像什麼**：

| 類別 | 判準 | 要不要搬 |
|---|---|---|
| `screen` | `SetText`／`FText::FromString`／`AddOption`／`SetToolTipText`／`FixedText`／`SetHintText`／`ScreenNote`／`ShowNotice`／`Show*Status`／`OKBusy`／`OKReaderT` | 要 |
| `log` | `UE_LOG`／`UE_CLOG`／`FAutoConsoleCommand`／`TAutoConsoleVariable`／`AddError`／`AddInfo`／`TestEqual`／`checkf` | 不要 |
| `api` | `OKCharacterMCP*`：MCP 控制項名稱與工具說明 | 不要（身分） |
| `data` | `OKMotionLabelZh.cpp`（日文動作名的中文讀法）、`OKBoneControls.h`（`Tools/generate_bone_controls.lua` 產生的 ABMX 滑桿名） | 不要（見下） |
| `?` | 上面都不符，多半是表格的一列或多行運算式 | 人看一眼再決定 |

一個例外要講清楚：**頁面定義檔（`pages.json`）壞掉時印的那些話**（「：沒有 name」「不認得的欄位 …」）
是寫給改這個檔的人看的診斷，雖然壞掉時畫面上也會出現前幾條，**仍然留繁體不入表**。
`pages.json` 是我們自己出的，玩家不會看到它壞掉。

## 來源資料的譯名字典

`OKMotionLabelZh.cpp` 有一千多列日文動作名的中文讀法。那不是 UI 的句子，是**資料的一種語言版本**，
所以不入 `ui_text.toml`；`OKMotionLabelDisplay()` 只在讀卡器語言是 `zh*` 時套用，英文直接顯示原名。
已知缺口：簡體下目前套的是繁體那份字典（沒有簡體版）。
`OKBoneControls.h`（ABMX 的 1190 個滑桿名）同理，而且它是產生出來的，手改會被蓋掉。

## KK／KKS 介面的「中文／原文」（2026-12-21）

KK 與 KKS 兩套介面（`FStyle::bMakerLayout`）可以切成**原文**：原作捏人畫面的日文。其他介面永遠照「語言」那一項。

- **原文是第四張表 `ja`**：`Localization/ja/ui_text.toml`，**只有 `reader.*`**，一條不少（讀卡器問的每個 id 都有，`test_reader_text.lua` 四張表一起檢）。表外的 id（街區、`ui.*`）照 `Texts::table()` 退回 zh-TW。ok-rules 的 `TABLE_LANGS` 有 `ja`，玩家語言 `LANGS` 沒有：街區不會選到它。ja 沒有內建副本，資料夾不在就是空表（打包自檢 `package_studio_release.lua` 會查這個檔）。
- **字的來源**：原作有同一個項目的，用原作的字（`ChaFileDefine.cs` 的捏人參數名、KKS `level3` 的 CustomScene 文字，整理在本機 `Saved/KKMakerLayout/kks_customscene_text.tsv`，原作資料，不進版控）；原作沒有的讀卡器功能是翻譯。原作本來就是英文的維持英文：滑桿旁的 `Reset`、KKABMX 等外掛加的分頁（Head、Upper Eyelashes、Eyes 2…，zh-TW 也是英文）。
- **實際語言 = 原文開著 且 現在是 KK／KKS ？ `ja` : 選的語言**（`OKReaderText.cpp` 的 `ApplyWordsLanguage()`）。`OKReaderLanguage()` 回的是實際語言，`OKReaderChosenLanguage()` 是「語言」下拉選的那個（存檔、下拉的勾、`ok lang=` 都用它）。
- **切換的地方**：KK／KKS 的 `設定 › 介面`（`pages.maker.json`）的「KK／KKS 介面文字」，鍵 `reader.maker_words`，值 `chinese`／`original`；存在 `Saved/CardReader/maker_words.txt`，命令列 `-ReaderWords=original|chinese` 蓋過它。換介面（`ok.ReaderUI use`）時 `OKReaderSetMakerSetShown()` 先改語言再建新畫面。
- **主控台**：`ok.ReaderLang words original|chinese`；`ok.ReaderLang state` 印 `ok lang=<選的> words=<…> showing=<實際>`。
- 兩種切換（語言、原文）走同一支 `OKReaderPageItems::WordsChanged()` 重寫下表那些字。
## 換語言時要重寫哪些字

`設定 › 介面 › 語言` 一變，**開機時只建一次的 UMG／DreamGUI 控制項不會自己重畫**，要一支一支寫回去。
處理器在 [`OKReaderPageItems.cpp`](../Source/OpenKoikatsu/OKReaderPageItems.cpp) 的 `reader.lang`：

```cpp
if(OKReaderSetLanguage(*Value))
{
    OKReaderPageItems::Relabel();G->RebuildPropertyControls();
    G->RefreshCardSourceLabels();G->RefreshAppearanceLabels();G->RefreshVoiceLabels();G->RefreshAnimationLabels();
    AsyncTask(ENamedThreads::GameThread,[](){if(UOKReaderScreen* S=UOKReaderScreen::Shown())S->LanguageChanged();});
}
```

| 要重寫的 | 誰負責 |
|---|---|
| 設定頁的項目 | `OKReaderPageItems::Relabel()` |
| 左欄的分類鈕、目前這一頁 | `UOKReaderScreen::LanguageChanged()`（就地改名，再 `ShowCategory`） |
| 分頁列、返回鍵（`.dui` 的字） | `UOKReaderScreen::RefreshChromeLabels()` |
| 鏡頭列、右欄的「人物編輯」抽屜 | 同上（`OwnLabel()` 記下 id，`RefreshChromeLabels()` 一起重寫） |
| 外掛標題 `PluginTitle` | **還沒做**：從程式寫進去，CjkOverline 標題會留著量過的寬度、只畫得出一個字，要先讓 dui 那邊重量 |
| 卡片來源下拉 | `RefreshCardSourceLabels()` |
| 外觀目錄與素材格 | `RefreshAppearanceLabels()` |
| 語音下拉 | `RefreshVoiceLabels()` |
| 動畫區各下拉的第 0 列、配對分組、服裝 | `RefreshAnimationLabels()` |
| 舊 UMG 右欄的每一個字與提示 | `RefreshGalleryLabels()`（`OKSay()`／`OKTip()` 建的時候就記下 id） |
| 光影預設、陰影風格第 0 列、各列標題 | `RefreshLightingLabels()` |
| 顯示字級／編輯欄寬那兩列 | `RefreshDisplayLabels()` |
| 物理後端下拉 | `FillPhysicsBackendCombo()`（整份重建） |
| 骨骼分類下拉 | `RefreshBoneCategoryLabels()` |
| 眼型／眉型下拉（「眉型 0」…） | `RefreshFaceControls()`（2026-12-21 補上：以前換語言後一直留著舊字） |

`UComboBoxString` 不能就地改某一列的字：整列重建後把 index 還原（`OKRelabelFirstOption`）。
**換語言時 `AsyncTask` 延一幀**，否則在語言下拉自己的回呼裡重建它，會把自己拆掉。

**狀態列與一次性的提示不重寫**：它們是「那一刻發生的事」，下一次動作就換掉了。

## 以後加新字串的規矩

1. 畫面上看得到的字 → 三個語言的 `ui_text.toml` 都加一筆，程式裡只寫 id。
2. 這個字會被拿去比對、存檔或組路徑嗎？會的話先拆值與顯示字（行號或 key），再入表。
3. 英文有數量 → 用 `plural`。
4. 開機時只建一次的控制項 → 把它掛進上表某一支 `Refresh*Labels()`。
5. 送出前跑 `Tools\lua\lua.exe Tools\tests\test_reader_text.lua`，並在繁體下確認一字不差、log 沒有 `table has no id`。
   畫面上確認之前先**重開讀卡器**（文字表開機時讀一次，見「文字表在哪」）。

## 目前進度（2026-11-28，UI-7 收尾）

**會畫出來的字已經全部入表。** `Tools\lua\lua.exe Tools\list_reader_screen_text.lua` 的 `screen` 與 `?`
兩格都是 0，而且這件事現在有守門員：`Tools/tests/test_reader_text.lua` 的
`no_new_hardcoded_screen_text` 用同一份分類，只要再出現一條畫面上的寫死中文，或一條沒人判過的，
測試就 FAIL。（反面測試做過兩次：加一行 `SetText(TEXT("…"))` 抓得到，加一行誰都不碰的
`const FString X=TEXT("…")` 也抓得到，兩次都移掉了。）

| | |
|---|---|
| 文字表 `reader.*` id（三語一致） | 1200 |
| 還寫死在程式裡的中文 | 1354 條，**全部都判過不搬**，分成下面六類 |

| 類別 | 幾條 | 為什麼不搬，影響是什麼 |
|---|---:|---|
| `data` 來源資料的譯名字典 | 2261 個字面量（`OKMotionLabelZh.cpp`、`OKBoneControls.h`） | 它們不是 UI 的句子，是原作日文動作名與 ABMX 骨骼名的中文讀法，一列對一個來源識別碼；`OKBoneControls.h` 還是 `Tools/generate_bone_controls.lua` 產生的，手改會被蓋掉。**影響**：簡體與英文下這些名字是繁體。要做就是另外出一份簡體／英文字典，不是搬進 `ui_text.toml`。 |
| `def` 定義檔檢查與內建後備頁面樹 | 169（`OKReaderScreen.cpp` 的 `BuildBaseCategories`、`ShowPagesErrors`、`BuildModItem(s)`、`OKReaderPageItems::Build`） | 檢查訊息只在我們自己的 `pages.json`／mod 的頁面定義壞掉時才印；後備頁面樹只在 `pages.json` 讀不出來時才建得起來。**影響**：真的走到它，左欄與子頁會是繁體——而那本身就代表定義檔出了問題，不是給使用者看的畫面。 |
| `api` 外部介面的鍵 | 80（`OKCharacterMCP*`、行末標 `OK_IDENTITY` 的那些） | agent 與 `ok.*` 指令對這些字串做字面比對：設定頁欄位的 MCP 鍵、頁面自己的 `Name`、控制項路徑前綴、光影預設在舊 ini 裡的值、`ok-video` 輸出的 `[錯誤]`／`[步驟]`。跟著介面語言換就會壞掉。**影響**：無——它們本來就不畫在畫面上（畫出來的那一份另有 `name_id`／`LabelId`）。 |
| `log` 只進 log 或主控台 | 29（`UE_LOG`、`FAutoConsoleCommand`、`ok.ReaderScreen` 的 audit、`ok.ReaderUI` 的 `OutNote`） | 開發者讀的，不在畫面上。**影響**：無。 |
| `fb` 備援字 | 6（`OKReaderUi.cpp` 的 `Sets()`） | 這份靜態清單在語言還不知道的時候就建好了；畫出來的那一份走 `reader.settings.uiset_*`，讀不到才落回它。**影響**：只有文字表整個壞掉時才看得到。 |
| `own` 各語言自己的寫法 | 2（語言選單的「繁體中文」「简体中文」，行末標 `OK_ENDONYM`） | 語言的名字用它自己的語言寫，本來就不該跟著介面語言換。**影響**：無，這是對的。 |

**滑桿列也跟著換了。** 一列滑桿建一次就不再建，所以它把自己每個字的 id 記在
`UOKShapeSlider` 上（`RowLabelId`、`ResetLabelId`，還有那個 `UTextBlock` 本身），
`UOKCharacterController::RefreshSliderLabels()` 換語言時逐列重寫。它**只改字**：滑桿的數值、
列的顯示與否、選到哪一列都不動，因為沒有任何一列被重建（2026-11-28 實機量過：把 `頭部 縮放` 調到
125、懷孕選「多胞胎」，繁→英→简→繁走一圈，每一格數字與選取都一樣）。兩側選擇（兩側／左／右）
是三列字，照 `UComboBoxString` 的規矩整份重建並選回原本那一列。
`RowLabelId` 空的那種列是**名字來自來源資料**的（`OKBoneControls.h` 的 ABMX 名），不動：那是字典，
不是我們的句子。

還沒做完的（都不是「寫死的中文」，是別的缺口）：

| | |
|---|---|
| 其他 | `PluginTitle`（要 dui 那邊重新量）、陰影 ramp 的名字（街區 `ui.toml` 的繁體資料表，與動作名字典同一類）。 |

**開機首帧的缺字不是 bug。** 2026-11-28 量過：讀卡器第一帧偶爾會把「進入1對1互動場景」畫成「入1 1 動」那樣，第二帧就正常，是 DreamGUI 的字形快取在暖機。三種語言都看過，**繁體、简体、English 都只有首帧**（英文的字形集小，連首帧都沒缺過），所以不改。要是哪天英文下持續缺字，那就不是暖機了。

走查紀錄在 `Docs/READER_WALKTHROUGH_FINDINGS_20261128.md`。
