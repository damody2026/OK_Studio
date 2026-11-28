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
| UI-2 | `legacy` 的「另存新檔」對原作卡回一段在講 APNG 的話 | 中：使用者不知道要按旁邊那顆 | 未修 |
| UI-3 | 引擎／自己的螢幕訊息畫在模型與左欄上 | 中：看起來像壞掉 | 未修 |
| UI-4 | 開素材格頁／顏色與設定頁會噴 `LogJson: Warning: Field label was not found` | 低：功能正常，log 髒 | 已修 |
| UI-5 | 多數控制項沒有給人看的名字（`label == key`） | 低：只有 MCP／自動化看得到 | 未修 |
| UI-6 | 不認得的 `reader_call` action 回「wrong_screen: 先載入 3D 角色」 | 低：查錯會走錯方向 | 未修 |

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

要嘛讓「另存新檔」對原作卡就去做「存成 KKS 卡」做的事，要嘛訊息直接講「原作卡請用『存成 KKS 卡』」。

## UI-3 引擎／自己的螢幕訊息畫在模型與左欄上

`legacy` 載入後，畫面上固定有一行灰字 `...ableAllScreenMessages' to suppress`（引擎的螢幕訊息）壓在左欄上，
自己的綠字（「已加載3D」、上面那句 APNG 的話）也畫在模型與左欄上，不是進狀態列。
右欄其實有狀態文字的位置，狀態就該寫在那裡；螢幕訊息留給真的除錯用。
（`Source/OpenKoikatsu/OKGalleryWidget.cpp:1148` 的 `ScreenMessage` 是自己那幾條的出口。）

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

## UI-6 不認得的 `reader_call` action 回「先載入 3D 角色」

`{"action":"bogus_action_xyz"}` 回 `wrong_screen: Open character edit mode and load a 3D character first`
（`Source/OpenKoikatsu/OKCharacterMCP.cpp:501` 那道共同關卡）。打錯字會被導去完全錯的方向。
應該在最後面加一道「不認得這個 action」。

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

## 沒走到的

- `classic` 的設定頁逐項（只看了 `swiss` 的七頁）。
- 相機操作（滑鼠 gesture）只在 MCP 的 `camera` 層面看過，沒有用滑鼠實際拖。
- 1 對 1 互動入口、配對角色。
- 素材格「套用」與屬性「套用」在原作卡上的結果（OK 卡上看過頁面與警告，沒有逐格套用比對）。
