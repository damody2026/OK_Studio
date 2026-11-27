# 街區 1 對 1：照原作 H 場景改造計畫（2026-10-30，E 線 e-galgame）

使用者要求（2026-10-30）：
- 1 對 1 互動照原作新增五種經驗，互動結果寫進女主記憶。
- 原作 H 場景的互動功能全部做進去：當場換衣服、換地點、換姿勢、切速度，每個姿勢有不同的狀態、表情、對話。
- 對話用 TTS；沒有台詞的 H 短語音（喘息、短反應）用原作 H 語音。
- 左側是測試用 UI（Gallery 的 `UOKCharacterController` 面板），要改成像原作那樣專門的 1 對 1 互動 UI。
- 參考 `D:\KoikatuSunshine\kks_decomp\Assembly-CSharp`（`HSceneProc.cs`、`HFlag.cs`、`HSprite.cs`、`HVoiceCtrl.cs`、`HandCtrl.cs`、`SaveData\Heroine.cs`）。

## 1. 原作要點（decomp 行號）

### 經驗
- `Heroine.HExperience`（`Heroine.cs:277`）：hCount==0 → 初めて；`hAreaExps[1..5]` 任一 <100（[2] 加 countKokanH、[3] 加 countAnalH）→ 不慣れ；lewdness==100 → 淫乱；其他 → 慣れ。
- 五個部位經驗 `hAreaExps[1..5]`：胸、秘部、アナル、尻、乳首（[0] 是接吻）。愛撫部位對應 `HAibu.GetAreaExperience`：mouth→0、胸（手）→1、秘部→2、肛門→3、臀→4、胸（非手道具）→5。
- 場景中累計 `HFlag.count.selectAreas[6]`；結束 `EndProc`（`HSceneProc.cs:3220-3378`）：AddHCount、破處／後庭初次、isKiss、countNamaInsert、countHoushi、`hAreaExps[0] += selectAreas[0]`。
- `CalcParameter`（`:3440-3595`）＋結果畫面（`HSceneResult.cs:526-559`）：`hAreaExps[1..5] += selectAreas[1..5]*0.1`；奉仕經驗每次射精 15/10/5/1；秘部／肛門 `countKokanH`/`countAnalH`：有插入 5，每次高潮再 15/10/5/1；好感與淫亂度依結束類型隨機加。
- 經驗影響：姿勢門檻（`isExperience` 需慣れ、`stateRestriction`）、生插入許可（`NamaInsertCheck`）、肛門許可機率 = hAreaExps[3]+countAnalH、語音欄位（四級各一欄，未經驗部位強制第 0 欄）、眼神／視線、結束劇情、拒絕（速度 ≥70% 且部位經驗 0 且 denial.aibu 為 false）。

### 模式與狀態
- 愛撫 aibu：Idle、M_/A_/S_Touch→Idle、K_Touch→K_Loop、Dislikes、Orgasm_Start→Loop→A。
- 奉仕 houshi：Idle、WLoop↔SLoop、OLoop（男 ≥70）、IN_Start→IN_Loop→Oral_Idle→Drink/Vomit、M_OUT_Start→OUT_A。子分類：手、口、胸。
- 插入 sonyu（肛門加 `A_`）：Idle→Insert→InsertIdle→WLoop↔SLoop→OLoop→M_IN/M_OUT/WF_/SF_/WS_/SS_ 開始→IN_A/OUT_A/Pull→Drop。保險套切換。
- 兩條量表（女／男 0–100，可鎖），速度（點擊／滾輪加速、自然衰減），自動（おまかせ）。

### UI（`HSprite`）
- 右側：女／男量表、速度條、動作泡泡（插入／肛門／內外／喝／吐／再來）。
- 動作選單：愛撫／奉仕（手、口、胸）／插入，各姿勢 New 標記、需換地點標記。
- 主選單：女方服裝（各部位狀態輪替、全穿／半脫／全脫、飾品、換裝）、男方服裝、燈光、移動軸、換地點、結束。

### 語音
- 喘息 breath（依狀態、量表、速度、是否觸摸）、短喘 shortbreath（觸摸部位）、台詞 voice（動作碼 0xx/1xx/2xx/3xx）。
- 本專案：台詞改由 TTS 產生（AI 依狀態寫一句），喘息與短喘用原作 H 語音（`KKSpeech::CollectHBreath`）。

## 2. 現有可用部分（E 線）
- `AKKPairedPlayback`：雙人共用時鐘、`SetSpeed` 0–4、狀態切換（重新 Start，無混合）。
- `h_playback.rs` `Pair`：id、category（`AnimationInfo_00..07`）、name、layers、sources；目前只露出 `_01`/`_02`。
- `KKSpeech::CollectHBreath` / `AKKPreviewActor::BeginHBreath`：原作喘息＋嘴型；條件固定為初次欄位。
- 衣服：9 部位 × 0–3 狀態（`ClothesStates`），全脫即時，其他會整個重載。
- 觸碰：`FOKBodyInteraction` 只有 7 個粗區域。
- 結果：`result.json` 的 `actions`、`FinishPrivate` 寫記憶、`intimacy_after` 固定加值。

## 3. 實作順序
1. **五種經驗規則**（`Tools/ok-rules/src/hexp.rs`）：`h_session_end` 依本次統計更新 `ext.hexp.<女主>`，回傳經驗等級前後、記憶事件（初次、破處、部位熟練、等級變化）、淫亂度與好感；`h_experience` 查目前等級與門檻（生插入、肛門機率、拒絕）。所有進入 1 對 1 的路徑結束時都呼叫。
2. **場景統計**：`UOKCharacterController` 記錄模式、姿勢、狀態轉換、速度、觸碰部位秒數、高潮／射精、插入（秘部／肛門／生）、接吻，寫進 `result.json` 的 `h_counts`。
3. **專用 1 對 1 UI**（取代左側測試面板）：右側量表與速度、動作選單（愛撫／奉仕三類／插入，依經驗門檻篩選）、狀態按鈕（插入、肛門、內／外、喝／吐、再來、拔出）、服裝選單（部位輪替、全穿／半脫／全脫、換裝）、換地點（同房間的位置／回街上選房間）、結束。
4. **狀態機**：依模式自動推進（量表、速度、點擊），取代手選狀態下拉。
5. **表情與視線**：依狀態、量表、經驗套表情（眼、眉、嘴、紅暈）與看向。
6. **語音**：喘息依狀態／量表／速度／經驗欄位；台詞事件（開始、換姿勢、插入、高潮、結束）以 TTS 說出由 AI 依狀態寫的一句。
7. **記憶**：結束時把姿勢、初次、等級變化寫進她的記憶（MindObserve），讓之後的對話知道。
8. **測試**：不同女主、不同關係階段（朋友／戀人）、不同經驗等級逐一進入 1 對 1，各模式各姿勢跑一遍，判斷合理性並以通用解修正，記在 `Docs/STREET_ERRORS.md`。

## 4. 進度
- 2026-10-30：計畫建立。
- 2026-10-30：第 1 步完成：`Tools/ok-rules/src/hexp.rs`（`h_experience`、`h_session_end`，ext.hexp.<女主>，四級經驗、初次與部位熟練寫進記憶）；acts.toml 加 `h_first`/`h_area`/`h_level`。
- 2026-10-30：原作姿勢表 `Content/IndependentResources/StreetSocialData/h_poses.json`（`ok-hposes D:/KoikatuSunshine <輸出>`，140 個姿勢的模式、奉仕種類、肛門、經驗門檻、服裝）。
- 2026-10-30：第 2、3、4 步第一版：`Source/OpenKoikatsu/OKHScene.h/.cpp`（`UOKHScenePanel`）。街區進 1 對 1 時（`AOKInteractionMode::BeginHScene`）用它取代左側測試面板（`ok.HScene.TestPanel 1` 可叫回）。奉仕手／口／胸、插入分頁列出姿勢（需要「習慣了」的姿勢鎖住），奉仕與插入的原作狀態流程、兩條量表、速度、強弱、射在裡面／外面／嘴裡、吞下／吐出、保險套（她不准生插入時要你戴）、後庭（每場問一次，機率照經驗）、服裝部位切換；結束時 `h` 結果交給 `FinishPrivate` 呼叫 `h_session_end`。尚未：愛撫（部位觸碰經驗）、表情、TTS 台詞、換地點。
- 2026-10-30：她的反應：場景中的事件（插入、初次、拒絕、換姿勢、脫衣、高潮等）以系統提示交給她回一句（`UOKHScenePanel::React`，只留最新一則；喘得說不出話時不送）；愛撫時播原作喘息（`CaressBreath`，mode 0）。原作語音根目錄自動找 `voice_extract`（`UOKCharacterController::DefaultVoiceRoot`）。
- 2026-10-30：同意依個性與狀態值（`hexp.rs experience`）：貞操低、淫亂度高的女主較早允許生插入與肛門，被他吸引、沒有怨恨的女主在成為戀人前也肯接吻；回傳 `chastity` 給面板。
- 2026-10-30：脫衣：修好脫衣後的當機（`Restore` 懸空參考，見 `Docs/STREET_ERRORS.md`）；面板的服裝改成逐件脫／穿（`AKKPreviewActor::SetClothingPartsHidden`，只改可見度與身體遮罩，不重載角色；重載會結束場景）。拿掉「全部半脫」。

## 5. 接手現況（2026-11-27，e-busybar 盤點）

**先說怎麼讀這份文件**：上面第 1～4 節停在 2026-10-30，**已經嚴重落後**。這條線後來的實際進度在
[`Docs/ONEONE_PERFECTION_CHECKLIST.md`](ONEONE_PERFECTION_CHECKLIST.md)（實玩清單，168 ✅／19 🟡／8 ❌／2 ⬜，最後一輪 2026-11-16）
與 [`Docs/H_SCENE_ADDITIONS_PLAN.md`](H_SCENE_ADDITIONS_PLAN.md)（補充功能，最後一輪 2026-11-06）。
本節是照程式、`git log` 與今天實跑核對過的現況，不是照文件日期猜的。

### 使用者那四個目標現在都已經有東西在跑

| 目標 | 現況 |
|---|---|
| 自有 1 對 1 UI（取代左側測試面板） | `UOKHScenePanel`（[`Source/OpenKoikatsu/OKHScene.cpp`](../Source/OpenKoikatsu/OKHScene.cpp)，4,764 行）。今天實跑看到的分頁：**愛撫／自慰／偷窺／女女／3P／奉仕·手／奉仕·口／奉仕·胸／插入／服裝**，右側兩條量表、速度、強弱、姿勢清單（沒玩過的標 New） |
| 五種經驗寫進記憶 | `Tools/ok-rules/src/hexp.rs`（916 行）：`h_experience`／`h_session_end` 兩條規則，`ext.hexp.<女主>` 存五個部位的開發度、四級經驗、處女、懷孕、服務次數、同性與三人次數；結束時寫記憶事件（初次、破處、部位熟練、等級變化）。女女／3P 時**每位女角各跑一次** `h_session_end`，各有自己的帳 |
| TTS 台詞 | `AOKInteractionMode::HSceneSpeak`：場景事件交給她回一句，用街區同一套 TTS 說出，畫面下方雙方字幕（她粉紅、他淡藍） |
| 原作 H 語音（喘息、短反應） | `UOKHScenePanel::PlayHVoice`＋`KKSpeech::CollectHBreath`；表情照原作 `FaceListCtrl.SetFace`（眨眼、眼淚、眼睛高光）接上每句喘息 |

### 第 3 節那八步的現況

| 步 | 現況 |
|---|---|
| 1 五種經驗規則 | 完成（`hexp.rs`；2026-11-03 使用者決定開發度只算每次高潮 +10） |
| 2 場景統計 | 完成（`FHLedger`→`result.json` 的 `h`／`counts`；結果畫面列次數、流水、乳汁、懷孕週數） |
| 3 專用 UI | 完成並超出原計畫：另加自慰、偷窺、女女、3P（`h_poses.json` 共 **140 個姿勢**：愛撫 11、奉仕 47、插入 52、自慰 7、偷窺 2、女女 3、3P 18） |
| 4 狀態機 | 完成（照原作 `HSonyu`／`HHoushi`／`HAibu` 的狀態流程，含保險套、後庭同意、吞／吐、再來一次、抽送迴圈的 motion 漂移） |
| 5 表情與視線 | 完成（原作表情表、眼淚、紅暈、啊黑顏、眼睛盯鏡頭） |
| 6 語音 | 完成（喘息依狀態／量表／經驗欄位；台詞走 TTS） |
| 7 記憶 | 完成（`h_session_end` 的記憶事件，事後對話讀得到；懷孕到得知整條走過） |
| 8 測試 | 進行中：清單 A～D 全 ✅，第二～十三輪實玩紀錄在清單裡；問題記在 `Docs/STREET_ERRORS.md` |

### 還開著的事（挑下一步從這裡挑）

1. **視覺類 ❌（都在「陰莖／肚皮隆起」這個子題）**：躺姿後入陰莖插進地板、桌球桌口交陰莖被拉成細線、肚皮包覆的幾條（深度上限只算不套用、細格子隆起、投影高度線）。
   使用者說過**不要為了繞過問題去改陰莖角度或對位**，這幾條多半要等使用者決定做法。
2. **🟡 未在遊戲內複驗**：肚皮骨（`ok.HScene.Wrap 3`）的各批姿勢截圖、口交嘴型那幾條。
3. **使用者當時決定先不做**：自動模式（おまかせ）、燈光、道具（`ok.HScene.Props` 預設 0，所以椅子／馬桶類姿勢現在人坐在空中）、原作雙男主 3P（街區只有一位男主）。
4. **mod 那邊要的**：`UOKHScenePanel::Note()` 目前只傳翻譯好的顯示文字，沒有語義 id，約 50 個呼叫點；`Docs/OK_MOD_S13a_PAIR_PREREQ.md` 已經標成工作項 13 的前置。
5. **觀察未改**：懷孕得知後她不會主動傳訊息；摸頭時事件文字沿用「親著、舔著」那句。
6. **效能**：`Docs/H_SCENE_120FPS_PLAN.md`、`Docs/ONE_ON_ONE_FRAME_DEPENDENCIES.md`——**使用者指示效能調優留到最後，現在不要碰**。

### 今天實跑核對到的（第一手）

- 街區 `-Editor` 跑得起來（不必 cook）；`/private {"girl":N}` 開 1 對 1，**從按下到場景就緒 12.9 秒**，H 面板與十個分頁都在。
- 1 對 1 載入時原本畫面中央沒有提示，已補（見 `Docs/READER_BUSY_PROGRESS.md`）。
- `pair_call`／`/hscene`／`ui_*` 可操作面板；`game_call /private {"off":true}` 可中途離開。

### 下一步怎麼算完成

每個增量都要：原作 `D:\KoikatuSunshine\kks_decomp` 的對應程式先讀過 → 規則邏輯寫在 `Tools/ok-rules`（UE C++ 只做呈現）→ 文字走 id＋ICU → 在遊戲裡用 `/private`＋`/hscene` 實跑 → 截圖或 log 存證 → 清單那一列從 ⬜／🟡 改成 ✅ 並寫明證據 → 提交（本機）。
