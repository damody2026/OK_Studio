# 讀卡器照使用者的方式走一遍（2026-11-28）

把讀卡器當成使用者在用，三套介面（`classic`、`swiss`、`legacy`）各走一遍，把看得到的控制一個一個按過去：
服裝、表情、視線、嘴型、左右手、動畫、身材／臉部滑桿、素材格、屬性、另存、語音、相機、設定。
判準是**行為**不是像素：按下去有沒有事發生、發生的事跟它寫的一不一樣、重開還在不在、log 有沒有錯。

卡片：OK 卡 `Content/CharacterCards/Demo/C003.png`、`C050.png`；原作卡（帶 mod）
`D:/KoikatuSunshinezz/UserData/chara/female/Alice_keiyuu.png`（遊戲目錄在「設定 › 遊戲目錄」設好，186 張）。

下面照「使用者照正常流程會不會踩到」排序。

| 編號 | 一句話 | 嚴重度 | 狀態 |
|---|---|---|---|
| UI-1 | 遊戲目錄設好了，「載入語音」還是說找不到 `comm_lines.json` | 高：有語音檔也用不到 | 已修 |
| UI-2 | 「另存新檔」對原作卡回一段在講 APNG 的話，不存檔 | 中：使用者不知道要按旁邊那顆 | 已修 |
| UI-3 | 自己的訊息畫在模型與左欄上（`legacy`） | 中：看起來像壞掉 | 已修 |
| UI-4 | 開素材格頁／顏色與設定頁會噴 `LogJson: Warning: Field label was not found` | 低：功能正常，log 髒 | 已修 |
| UI-5 | 38 個控制項沒有給人看的名字（`label == key`） | 低：只有 MCP／自動化看得到 | 已修 |
| UI-6 | 不認得的 `reader_call` action 回「wrong_screen: 先載入 3D 角色」 | 低：查錯會走錯方向 | 未修（理由見下） |
| UI-7 | 介面語言切了，畫面幾乎沒有東西跟著變 | 中：選了英文還是一片繁體 | 未修（工程量大） |
| UI-8 | 從 1 對 1 回到讀卡後，油漆的提示列留在讀卡畫面上 | 低：畫面殘留 | 已修 |

## UI-1 遊戲目錄設好了，「載入語音」還是說找不到 `comm_lines.json`

**怎麼踩到**：設好遊戲目錄 → 開任何一張女角卡 → 載入 3D → 「動作與表情」的一般語音區就寫著
「找不到或無法讀取一般對話語音索引 comm_lines.json」，按「載入語音」也一樣。

**真正的原因**：`UOKCharacterController::DefaultVoiceRoot()` 依序看這些資料夾（環境變數 `OK_VOICE_ROOT`、
基礎庫的 `h/voice`、`<遊戲目錄>/voice_extract`、`Saved/voice_extract`），但**只用 `h_breath_index.json`
判斷哪一個是語音根**。基礎庫的 `h/voice` 只有 H 喘息（`audio/` 與 `h_breath_index.json`），一般對話索引
`comm_lines.json` 在 `<遊戲目錄>/voice_extract/`，於是永遠選到前者，一般語音就一直是「找不到」。
檔案在，只是沒去那裡找。

**證據**（legacy、`Alice_keiyuu.png`）：把語音根欄位改成 `D:/KoikatuSunshinezz/voice_extract` 再按「載入語音」
→「c09 單純 · 29 句一般對話」，按「說話」→ 字幕出現、狀態「說話中」、結束後「語音播放完畢」。
那個資料夾兩個索引都有（`comm_lines.json` 與 `h_breath_index.json`），所以改選它不會讓 H 喘息沒得用。

`Docs/ERROR_LOG.md` 記過同一件事（讀卡器字幕 mod），當時的解法是叫人設 `OK_VOICE_ROOT`——那是繞過，
預設仍然是壞的。

**修法**：挑語音根時兩個索引都看，兩個都有的優先，其次只有一般對話的，再來只有喘息的；
`OK_VOICE_ROOT` 只要像個語音 dump 就一律優先（它是使用者講明的）。

**修完的實測**：讀卡器正常啟動（沒有任何環境變數、沒有動欄位），log 寫
`Voice root: D:/KoikatuSunshinezz/voice_extract`；`classic` 開 `Demo/C050.png`、展開「動作與表情」、
按「載入語音」→「c23 宅女 · 29 句一般對話」，欄位裡就是那個資料夾。

## UI-2 `legacy` 的「另存新檔」對原作卡回一段在講 APNG 的話

原作卡載入 3D 後按「另存新檔」，畫面回：
「請先轉換為內嵌資源的新卡，再匯出 APNG；這張卡仍使用外部 okpreview。」
按鈕叫「另存新檔」，訊息講的是 APNG 與 okpreview，使用者不會知道**他要的那顆在旁邊**：
「存成 KKS 卡」按下去就成功了（`Saved/EditedCards/Alice_keiyuu_kks.png`，51,772,717 bytes，
比原卡多 3 bytes，PNG chunk 正常、資料接在 `IEND` 後面，也就是正規的 KKS 卡）。

**修法（產品決定：讓它做對的事）**：「另存」就是要存這張卡，把內部區分丟給使用者是不對的。
不能做成 APNG 的卡（原作卡，或仍用外部 okpreview 的卡）改成直接走「存成 KKS 卡」那條，結果訊息前面
加一行說明為什麼走這條，後面照舊講存成什麼、存到哪。真正該擋的情況（沒載入 3D、畫面上的卡與載入的
不是同一張、服裝對不上）仍然擋，訊息改成「請先載入這張卡片的 3D，再另存」。
`OnSaveKks` 拆成 `SaveKksCard(Lead)`，按鈕走 `Lead` 為空的那條，它的行為一個字都沒變。

**修完的實測**：`legacy`、`Alice_keiyuu.png`、按「另存新檔」→
「這張卡仍使用外部 okpreview，APNG 需要卡內資源，所以存成了遊戲讀得懂的 KKS 卡。
已存成 KKS 卡：E:/OpenKoikatsu/Saved/EditedCards/Alice_keiyuu_kks_2.png」，檔案 51,772,717 bytes。
`classic` 按「存成 KKS 卡」仍然只有原本那一句，沒有多出前言。

## UI-3 自己的訊息畫在模型與左欄上（`legacy`）

`legacy` 載入後，自己的綠字（「已加載3D」、上面那句 APNG 的話）畫在模型與左欄上，不是進狀態列；
畫面上還固定有一行灰字 `...ableAllScreenMessages' to suppress`（引擎在有螢幕訊息時附的提示）壓在左欄上。

出口是 `ScreenNote`（`Source/OpenKoikatsu/OKGalleryWidget.cpp`）：有 DreamGUI 畫面時走畫面自己的 notice
（`classic`、`swiss` 本來就沒這個問題），沒有時就退回引擎的 `AddOnScreenDebugMessage`。

**修法**：`legacy` 的右欄頂端加一行自己的 notice（`LegacyNotice`），模型版面的訊息寫在那裡，卡片列表
版面寫在它本來就有的 `InspectorText`；兩個都沒有才退回螢幕訊息。這是把文字放進既有位置，`classic`
與 `swiss` 完全沒碰到（它們走的是另一條）。那一行是狀態列，留到下一則訊息蓋掉為止，不是會消失的提示。

引擎那行灰字：自己的訊息不再送去螢幕之後，它也跟著不見了（實測；它本來就是引擎在有螢幕訊息時附的提示）。

**修完的實測**：`legacy` 開原作卡，按「另存新檔」——結果寫在右欄頂端（兩行：為什麼走這條、存到哪），
模型與左欄上沒有任何文字，引擎那行灰字也不在了。`classic` 按「存成 KKS 卡」，
`ok.ReaderScreen state` 的 `notice=已存成 KKS 卡：…`，照舊走畫面自己的 notice，沒有變。
卡片列表版面那條（`InspectorText`）是本來就有的路徑，這一輪沒有單獨再拍一次。

## UI-4 開素材格頁／顏色與設定頁會噴 `LogJson: Warning: Field label was not found`

伴隨 `Json Value of type 'Null' used as a 'String'`。沒有 `label` 的項目本來就正常（卡內的 mod 部件
在格子上顯示成「類型 5802562 · 模組」），是 `GetStringField` 會喊。來源三處：
`OKGalleryAppearance.cpp` 九處（素材格頁，每開一次 4 行）、`OKGalleryProperties.cpp` 四處
（顏色與設定頁，每開一次 3 行）、`OKCharacterMCP.cpp:361`（`controls` 列表）。
功能本來就是好的，髒的是 log——log 髒了，真正的警告就看不出來。改成 `TryGetStringField`。

## UI-5 多數控制項沒有給人看的名字

`reader_call {"action":"controls"}` 共 1412 項，第一頁 62 個 `control.*` 裡有 37 個 `label == key`
（`control.AppearanceSearch`、`control.OutfitCombo`、`control.GazeSliders.*`、`control.HandCombos.*`、
`control.MouthOpenSlider`、`control.NicknameBox`、`control.CardSourceCombo`…），另外 38 個是
`widget.OKValueField_*` 這種自動名字；`legacy` 的語音根目錄欄位 key 是 `OKGalleryWidget/EditableTextBox_8`、
label 空的。對照之下 96 個 `shape.*` 都有中文名（`shape.body.0` →「身高」）。
不影響人用滑鼠操作，但 MCP／腳本只能看 key 猜。

**修法**：`OKCharacterMCPRegistry.cpp` 加一張 `NamedControls()` 表，把這 38 個（整張卡載入後 `controls`
列出來、`label == key` 的全部 `control.*`）一個一個寫上中文名；widget 自己有文字的仍然用它自己的。
`widget.OKValueField_*` 那批沒有進表：它們是滑桿旁邊的數值框，跟著滑桿走，沒有自己的意思。
AGENTS.md 的規矩是新增的控制要讓 MCP 讀得到也改得到——新加的控制若畫面上沒有文字，就該補進這張表。

**修完的實測**：同一張卡、同一個狀態下再抓一次 `controls`（700 列），`label == key` 從 665 降到 627
（正好少 38），`control.*` 裡**一個都不剩**；例如 `control.SpeechRootInput` → 「語音根目錄」、
`control.GazeSliders.0` → 「左眼視線」、`control.HandCombos.2` → 「右手動作甲」。

## UI-6 不認得的 `reader_call` action 回「先載入 3D 角色」

`{"action":"bogus_action_xyz"}` 回 `wrong_screen: Open character edit mode and load a 3D character first`
（`Source/OpenKoikatsu/OKCharacterMCP.cpp:501` 那道共同關卡）。打錯字會被導去完全錯的方向。
應該在最後面加一道「不認得這個 action」。

**先不動（2026-11-28 的判斷，協調者同意）**：那道關卡在所有 action 分支之前，要在它前面認出「不認得的
action」，就得把所有 action 的名字另外抄一份清單；抄漏一個，那個本來好好的 action 會被擋成「不認得」
——為了一條錯誤訊息冒這個險不值得。真要修，做法是讓末尾那句 `Finish(S,nullptr,TEXT("Unknown action"))`
的判斷由各分支自己登記，而不是手抄第二份清單。

## UI-7 介面語言切了，畫面幾乎沒有東西跟著變

設定 › 介面 › 語言有「繁體中文／简体中文／English」。切成「简体中文」之後，**只有它自己那一列的標題**
從「語言」變成「语言」，畫面上其他每一個字（設定／介面、遊戲目錄、臉、頭髮、身子、另存新檔、載入3D…）
都還是繁體。選 English 也一樣。

量到的數字：讀卡器這一側的程式碼裡寫死的中文字串有 **2297 條**（`Source/OpenKoikatsu` 扣掉街區／人群／
Studio／互動／油漆那幾組的 `TEXT("…")` 中文字面量），而文字表（`Localization/<lang>/ui_text.toml`）裡
`reader.*` 只有 **5 組 id**（`reader.settings`、`reader.plugin_group`、`reader.unsupported`、
`reader.properties`、`reader.mods`）。也就是說「切語言」目前只對那 5 組生效，對其餘的寫死字串無能為力。

**沒修**：這不是一條可以一個 commit 修掉的 bug，是整個讀卡器的文字還沒進表（專案的規矩是
`Localization/<lang>/*.toml` 加語意 id、程式用 `OKT`／`OKMsg`）。真要做是一輪獨立的工作。
在那之前，至少該讓這個選項不要看起來像壞掉——例如在那一頁講明「目前只有部分文字支援切換」。

## UI-8 從 1 對 1 回到讀卡後，油漆的提示列留在讀卡畫面上

**重現**：讀卡器開一張女角卡 → 載入 3D → 按「進入1對1互動場景」→ 進去之後按「離開（回到讀卡）」。
回到讀卡畫面後，左上角多了一條「▶ 油漆設定：A + 左鍵噴射 / R 清除」，切分頁也不會消失。
進 1 對 1 之前沒有這條。

1 對 1 的場景用 `SetPaintPreviewActive(true)` 打開油漆（這個函式的 `bShowControls` 預設是 `true`，
所以連控制面板一起顯示），讀卡器自己的 `SetModelLayout` 傳的是 `false`（只要功能、不要面板）。

**真正的地方是回來時的「還原」**：`AOKInteractionMode::Leave` 記的是進來之前油漆「開著沒有」這一個 bool
（`PreviousPaint`），還原時寫 `O->SetPaintPreviewActive(PreviousPaint)` —— 沒有第二個參數，就吃到預設的
`bShowControls=true`，於是把讀卡器本來藏著的面板打開了。修法是還原成讀卡器要的那個樣子：
`SetPaintPreviewActive(PreviousPaint,false)`。

（繞路一次：先在 `OnExitInteraction` 加了一行 `SetControlsVisible(false)`，建置、實機跑完之後面板照樣在
——因為 `Leave` 的還原在它之後執行，又把面板打開。那一行已經撤掉，修在真正的地方。）

## 走過而且是好的

- **三套介面都能開卡、換服裝**：`outfit:1`、畫面變了 59,672 px。
- **嘴型、視線**：`control.MouthOpenSlider` 573 px、`control.GazeSliders.0` 660 px。
- **手型、懷孕預設、動畫來源、動作**：`control.HandCombos.0 = 手勢 2`、`control.PregnancyPreset = 標準`、
  `control.GameSourceCombo = studio/anime/00.unity3d`、`tpose`／`walk`／`blink` 都有反應。
- **身材滑桿**：`shape.body.0` 寫 0.8 讀回 0.8，`status=applied`。
- **`swiss` 七頁設定**：`pagefit` 全 ok。
- **原作卡（帶 mod）在 `legacy`**：開得起來、材質正常，啟動之後的 log 沒有應用層的 Error／Warning
  （只有已知的 `LogUIActionRouter` CommonUI 那條與引擎／編輯器自己的雜訊）。
- **`存成 KKS 卡`**：見 UI-2。

## 第二輪走的四項（2026-11-28 下午）

- **`classic` 的設定七頁逐項**：遊戲目錄、介面更新率、介面風格、光影、角色風格、物理、介面，七頁都開得起來，
  `pagefit`／`rightfit` 全 ok（角色風格那頁要捲，`need=411`，捲得到底）。遊戲目錄頁顯示
  `D:/KoikatuSunshinezz` 與「✓ 找到 mods/，7351 個 zipmod」。**介面更新率是按了真的會動**：按「30 次」
  之後 `Saved/Config/WindowsEditor/GameUserSettings.ini` 立刻寫下 `UIUpdateRate=30`，按回「每幀」變回 `0`。
  光影那頁的控制（光影預設、陰影風格、主光水平角／仰角／亮度、環境光、衣服陰影深淺）都在。語言那一欄見 UI-7。
- **素材格套用在原作卡上（有 `v1`）**：`Alice_keiyuu.png`（原作卡＋mod）在 `classic` 載入 3D，
  外觀目錄建得起來（頭髮頁 257 項）；把「側髮」從「なし」套成「ふとロング」，
  狀態列寫「目前是『ふとロング』（剛套用…；套用前是『なし』）」，`status=applied`，畫面上的頭髮真的變了。
  所以**有 `v1` 時，原作卡的素材格套用是通的**。（`reader_call catalog` 不給 `target` 時回的是頭型那一類，
  要指定 `{"action":"catalog","target":"hair2"}` 才是該欄位的 22 項——這是用法，不是 bug。）
- **1 對 1 入口**：按「進入1對1互動場景」→ 場景起得來、她在裡面、H 面板與姿勢清單都在、對白出得來；
  按「離開（回到讀卡）」回得到讀卡畫面，卡片與狀態都還在。**起得來、有人、回得來，三樣都成立**。
  唯一的殘留是 UI-8。（註：讀卡器裡的 1 對 1 跑在自己的控制器上，`pair_call` 連不到它的 47971 埠——
  那個通道是街區那邊的；讀卡器這邊照 `reader_call` 的提示用 `ui_*`。）
- **滑鼠拖相機**：滾輪可以，`distance` 407→557；**左鍵拖曳沒辦法用 MCP 驗**——
  `AOpenKoikatsuPlayerController::GetCameraMouseButtons()` 讀的是
  `FSlateApplication::GetPressedMouseButtons()`（實體按鍵狀態），MCP 合成出來的 Slate 事件不會進那個集合，
  所以拖曳的 gesture 根本不會開始（`yaw` 一直是 0）。這是**測不到**，不是**壞了**：要確定它好不好，
  得有人真的用滑鼠拖一次。

## 還沒走到的

- 配對角色（1 對 1 裡的男角載入與雙人播放）。
- 屬性「套用」在原作卡上的逐項比對（頁面與警告看過，沒有逐格套用）。
- 沒有 `v1` 的那條路只在文件上對過（`Docs/READER_LOOSE_FILES_IN_PACKAGE.md`）：套件裡沒有 `v1`，
  程式不會指向不存在的資料夾，要編輯外觀時會講明白。這一輪沒有在套件裡實際跑一次原作卡的素材格。
