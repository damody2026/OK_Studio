# 街區 1 對 1：照原作 H 場景改造計畫（2026-10-30，E 線 e-galgame）

使用者要求（2026-10-30）：
- 1 對 1 互動照原作新增五種經驗，互動結果寫進女主記憶。
- 原作 H 場景的互動功能全部做進去：當場換衣服、換地點、換姿勢、切速度，每個姿勢有不同的狀態、表情、對話。
- 對話用 TTS；沒有台詞的 H 短語音（喘息、短反應）用原作 H 語音。
- 左側是測試用 UI（Gallery 的 `UOKCharacterController` 面板），要改成像原作那樣專門的 1 對 1 互動 UI。
- 參考 `D:\KoikatuSunshinezz\kks_decomp\Assembly-CSharp`（`HSceneProc.cs`、`HFlag.cs`、`HSprite.cs`、`HVoiceCtrl.cs`、`HandCtrl.cs`、`SaveData\Heroine.cs`）。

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

每個增量都要：原作 `D:\KoikatuSunshinezz\kks_decomp` 的對應程式先讀過 → 規則邏輯寫在 `Tools/ok-rules`（UE C++ 只做呈現）→ 文字走 id＋ICU → 在遊戲裡用 `/private`＋`/hscene` 實跑 → 截圖或 log 存證 → 清單那一列從 ⬜／🟡 改成 ✅ 並寫明證據 → 提交（本機）。

## 6. 五種經驗規則與原作的對照（2026-11-27，實作順序第 1 步）

反編譯在 **`D:\KoikatuSunshinezz\kks_decomp`**（AGENTS.md 與舊文件寫的 `D:\KoikatuSunshine\…` 已經不存在，上面第 8 行與第 108 行一併改了）。規則全部在 `Tools/ok-rules/src/hexp.rs`（無狀態 DLL），UE C++ 只讀它回傳的欄位來顯示與擋按鈕。

### 兩個入口

| 入口 | 做什麼 | 誰呼叫 |
|---|---|---|
| `h_experience` | 查她目前的等級與門檻：`level`／`level_name`、`virgin`／`anal_virgin`、`raw_ok`、`anal_chance`、`service_rounds`、`climax_limit`、`resentful`、`touch_ok`、`kiss_ok`、`had_enough` | H 面板開場與每次重建清單（`UOKHScenePanel::HExperience`） |
| `h_session_end` | 依本次統計更新 `ext.hexp.<女主>`，回傳等級前後、記憶事件（初次／破處／部位熟練／等級變化）、淫亂度與好感 | `OKStreetSocialContacts.inl` 的 `FinishPrivate()`——**街區所有進 1 對 1 的路徑（邀約、聯絡人、電話、路上搭話、街頭自慰）都走這裡出來**，所以只接這一條就全接到了；同場的其他女角各自用自己的 counts 再呼叫一次（同檔 790 行） |

讀卡器開的 1 對 1（`AOKInteractionMode::EnterReader`／`EnterCards`）沒有街區存檔，沒有 `ext` 可寫，所以不呼叫 `h_session_end`——這是刻意的，不是漏接。

### 數值對照

| 項目 | 原作 | 這裡 | 為什麼 |
|---|---|---|---|
| 經驗等級 | `Heroine.HExperienceKind` 初めて／不慣れ／慣れ／淫乱 | `HExp::level()` 同樣四級，由做過幾次＋五個部位的熟練度＋淫亂度算 | 原作等級是劇情推進給的，街區沒有劇情線，改成由實際發生過的事推出來 |
| 生插入許可 | `HFlag.NamaInsertCheck`（HFlag.cs:1298）：`notCondom` 旗標；或 慣れ ＋（安全日 or `countNamaInsert>=5`）；或 慣れ ＋ 關係≥戀人 ＋ 同條件；或 淫乱 | `raw_ok`：淫亂；或 慣れ ＋（生過 5 次 or 戀人）；或 不慣れ以上且她本來就隨便；或 戀人 ＋ 不慣れ以上 ＋ 崇拜他 | **刻意不同**：安全日那一項拿掉了（街區的排卵與懷孕是自己一套，`pregnancy`，拿安全日當放行條件會和「他想要就戴」那條規則打架），改成由她的性格（easy／worship）補上。已實玩驗過，不改 |
| 肛門機率 | `min(100, hAreaExps[3] + countAnalH)`（HSceneProc.cs:1238） | `anal_chance = (judged(ANAL)/100 + 0.25*easy).clamp(0,1)`，其中 `judged(ANAL)` 就是「後面的開發度＋她被插過幾次的階梯」 | 分子照原作；只多一項她的性格。**2026-11-27 修**：之前只看開發度不看次數，和原作不合 |
| 體位解鎖 | `isExperience != 2 && isExperience > experience` 不顯示；自由 H 另看 `stateRestriction > HExperience`（HSceneProc.cs:2059-2064） | `FAibuPose::IsExperience`／`StateRestriction` 都讀進來，`BuildList` 兩個條件都判 | **呈現不同**：原作是整列藏起來，這裡是灰掉並在名字後面加「（她還不習慣）」，讓玩家知道有這個東西、要養。`Click`／`SelectPose` 兩處都擋，控制通道也繞不過去 |
| 她拒絕 | 原作靠 `denial` 旗標 | `resentful`（恨意 ≥50）：不做肛門、侍奉只剩 1 輪、高潮上限 1 | 街區有恨意這個量，原作沒有；旗標那套沒有對應資料 |
| 處女 | `Heroine.isVirgin` | `virgin` 只在 `counts.crotch.inserted` 時變 false | **硬規矩**：口／肛／摸都不破處；診所重建處女膜（`hymen_restored`）只讓那一次重現初夜的痛與血，`virgin` 不會變回 true。兩條都有單元測試鎖住（`only_his_being_in_her_vagina_takes_her_virginity`、`a_rebuilt_hymen_does_not_give_her_virginity_back`） |

記憶事件的文字全部走 id（`hexp.first_time`、`hexp.lost_virginity`、`hexp.restored_hymen_broken`、`hexp.first_anal`、`hexp.area_used_to`、`hexp.level_up`、`hexp.session_summary`…），由 `tr::t`／`tr::m` 取，沒有硬寫字串。

### 統計欄位：哪些是真的，哪些還是暫代

`h_session_end` 吃的 `counts` 就是 H 面板自己記的（`UOKHScenePanel::Result()`，`OKHScene.cpp:4639`），不是從別處猜的：部位觸碰秒數、接吻、各部位高潮、插入與最深、他射幾次／射在哪（裡面／保險套／外面／嘴裡／吞下）、生插入與是否被逼、保險套用掉幾個、流水與乳汁的次數與總量、精液落在她身上哪五處、姿勢名單、多人同場的 `group`／`with`，全部都有實際的累加點。**2026-11-27 逐欄對過**：`counts` 寫出去的每一欄都有人寫、也都有人讀（`hexp.rs` 讀規則要的，`OKStreetSocialContacts.inl` 讀 `siru`／`her_drips`／`her_milk` 貼到她身上、讀 `*_times` 顯示在結果面板），沒有暫代欄位、沒有寫了沒人用的欄位。所以第 2 步（場景統計寫進 `h_counts`）在第 1 步之前就已經做完了，剩下的是實跑核對數字對不對（見下）。

### 驗收（2026-11-27 實跑）

- `cargo test --release --lib hexp`：29 passed；全套 308 passed / 1 failed，失敗的是 `anchors::tests::a_query_over_the_whole_table_is_fast`（機器忙時的計時測試，把本次改動 stash 掉一樣失敗，與這次無關）。
- 街區 `-Editor -Control` 實跑：**Lan（初次，level 0）** 的自慰分頁七個體位全部是「角落自慰（她還不習慣）」且點不動（`/hscene {"button":511}` 送進去，pose 仍是站立愛撫）；貞德、貞德·Alter（淫亂）同一列是解鎖的。
- 同一場摸胸約 20 秒後結束離開，`game.log`：`Street private: experience 0 -> 1 (不習慣)`、`result shown (初次 -> 不習慣, 12 places)`；結果面板寫「經驗：初次 → 不習慣」「胸部 0% → 17%（+17）」「★ 第一次和他有了親密接觸」，好感 24 → 32。截圖 `E:\OpenKoikatsu\Saved\StreetSocial\Play-20261127T134652\control_shots\shot.0001.png`，log `E:\OpenKoikatsu\Saved\StreetSocial\Play-20261127T134652\game.log`。

### 第 2 步（場景統計寫進 `h_counts`）的核對結果（2026-11-27）

計劃第 1–4 節寫的 `h_counts` 其實就是現在的 `counts`，而且早就做完了。這次做的是逐欄核對，靜態與實跑各一遍：

- **靜態**：`counts` 寫出去的每一欄都有累加點，也都有人讀。`hexp.rs` 讀的每一欄（`areas`、`climax_areas`、`kiss`、`crotch`／`anal` 的 `inserted`／`climaxes`、`dev_set`、`raw`、`raw_pressed`、`his_inside*`、`his_mouth`、`swallowed`、`her_orgasms`、`service*`、`street_onani`、`group`／`with`、`poses`）在 `Result()` 裡都有產出，沒有缺。反過來 `siru`、`her_drips`／`her_milk`（街上她身上的痕跡）、`her_drip_times`／`her_milk_times`、`his_finishes`／`his_outside`／`swallowed`（結果面板與記憶摘要）也都有人讀。**沒有暫代欄位**。
- **實跑**（貞德，淫亂，`-Editor -Control`）：一場 10 分鐘，插入→動→他射→再來，離開後結果面板與 `counts` 完全對上：`his_finishes` 4 ／`his_outside` 4 ／`siru [0,2,0,0,0]`（他射在外面兩次留在她身前）／`crotch {inserted:true, climaxes:5, deepest:90}`／`her_orgasms` 7 ／流水 7 次 乳汁 7 次 ／私處 89% → 100% ／累計 做愛 2 次（陰道 2）她高潮 9 次。截圖 `E:\OpenKoikatsu\Saved\StreetSocial\Play-20261127T140429\control_shots\shot.0002.png`。
- **唯一沒在這次實跑到的**：他射在「裡面」（`his_inside`／`his_inside_raw`／`his_inside_vagina_raw`）。不是沒做，是走不到：`BuildActions` 只在律動狀態且他 ≥70 時才給「射在裡面／外面」，而控制通道照同一條規則擋（`H scene: action 2004 not offered now`），他的計量到 100 會自己射在外面，用 `2018 鎖住他` 凍住計量也剛好卡在她高潮的狀態。那一行計數（`++(K=="outside"?HisOutside:HisInside)`）和已驗過的「外面」是同一行。
- **順手記下來的既有行為，不是 bug**：結果面板「他射精 N 次：裡面 M」的 M 是 `his_inside_raw`（沒戴套的那幾次），戴套的算在「保險套」那欄；控制通道按一個當下沒給的按鈕會被擋下並寫 log，不會偷跑。

## 7. 專用 1 對 1 UI（實作順序第 3 步，前半，2026-11-27）

**先核對再動手**：這一段要的東西，除了左側那塊，之前就已經在面板裡了。逐項：

| 要求 | 現況 | 證據 |
|---|---|---|
| 右側：女／男量表 | 早就有（`HerGauge`／`HisGauge`，粉／藍） | 實跑：她 59 → 100（高潮後歸 0），同時他 15 → 41；閒置時兩邊會自己衰減（68 → 60 → 59） |
| 速度條 | 早就有，連原作 70% 以上那塊紅罩（`HAibu SetSpriteDislikesis70`）都在 | `/hscene {"speed":1}` 與 `2001 加快`／`2002 放慢`／`2003 強弱`／`2014 停下` |
| 動作泡泡（插入／肛門／內外／喝／吐／再來） | 早就有，而且**只在場景現在允許時才給**（`BuildActions`），控制通道按一個沒給的會被擋下並寫 log | 實跑：`2009 插入` → state Insert、`2001` → WLoop、`2011 拔出` → Pull、`2012 保險套` → 「保險套用完了」（數量來自規則，不是 UI 自己算） |
| 動作選單：愛撫／奉仕（手、口、胸）／插入 | 十個分頁都在（愛撫・自慰・偷窺・女女・3P・奉仕‧手・奉仕‧口・奉仕‧胸・插入・服裝） | 截圖 |
| 依經驗門檻篩選 | 第 1 步做好的，**UI 不自己算門檻**：等級來自 `h_experience`，每個姿勢的門檻來自原作自己的 `is_experience`／`state_restriction` | 對比實跑：**雷電將軍（初次，level 0）** 自慰 7 個全是「（她還不習慣）」且點不動；**貞德（淫亂，level 3）** 同一列全部解鎖。愛撫 #509 書櫃愛撫同理 |
| New 標記 | 早就有（她沒做過的姿勢） | 截圖裡每列後面的 New |
| 需換地點標記 | 以道具標記呈現：（椅）（桌）（牆），來自原作的 `categories`（`HPropKind`）；場景會把那個道具擺出來，所以不是「不能選」而是「會換個地方做」 | 截圖 |
| 取代左側那個測試面板 | **這次做的**：設定／隱藏面板／離開三個鍵搬進右側面板自己的表頭，左欄只剩收合的設定盒（關著時整欄不佔空間）；面板收起來時畫面右上留一個「顯示面板」鍵把它叫回來 | 截圖：面板頂端是「H設定｜隱藏面板」，左側沒有東西了 |

原作資料本身的門檻就只有這些（`h_poses.json`：愛撫 1 個 `is_experience=1/restriction=2`、自慰 7 個 `is_experience=2/restriction=1`，奉仕 47 與插入 52 全部是 0）——所以插入分頁對 level 0 的女主不鎖，不是漏篩，是原作那張表就沒有門檻。

MCP：`/hscene` 的回覆多了 `panel`（`hidden`、`settings_open`、`leave_shown`、`room`，以及這三個鍵的 kind），表頭的鍵和其他動作一樣用 `{"kind":N}` 按。**這一欄是編完才加的，還沒在遊戲裡看過**（這次的實跑用的是加它之前的建置），下一段開場先確認。

截圖：`E:\OpenKoikatsu\Saved\StreetSocial\Play-20261127T144126\control_shots\shot.0001.png`。

### 第 3 步後半（2026-11-27）：服裝、男方服裝、燈光、移動軸、換地點、結束

同樣先核對：**六項裡五項本來就有**，缺的只有移動軸。逐項與實跑證據（貞德，`-Editor -Control`）：

| 要求 | 現況 | 實跑證據 |
|---|---|---|
| 服裝選單：部位輪替 | 早就有：9 個部位各自 穿著→脫一半→脫一半2→脫掉 輪替，**只改顯示**（重載會把場景打斷，所以部位輪替刻意不重載）；她身上沒有的部位不列 | 按 `3000 上衣` 兩次：「他幫她穿回上衣」→「他把她的上衣脫了一半」 |
| 全穿／半脫／全脫 | 早就有（`3100`／`3101`／`3102`），半脫那顆走的是衣服規則（`ClothesTransition`），不是 UI 自己decide | `3102` →「他把她的衣服全脫了」 |
| 換裝 | 早就有：她卡片的 7 套＋遊戲的服裝卡；**這條才是會整個重載的那條** | 熱的 **0.64 秒**、冷的 **2.32 秒**（新加的 log `H scene: the outfit took %.2fs`） |
| 男方服裝 | 早就有：`2016 他：顯示／半透明／隱藏`、`2019 他的下身` | 分頁裡的標籤會跟著切 |
| 燈光 | 早就有：光影風格（ramp 清單）／主光方向／光色三排 | `game_exec ok.HScene.LightTint 3` 之後 `panel.light.tint` 讀回 "3" |
| 換地點 | 同房間位置＝**新的移動軸**（下一列）；房間裡的佈置＝`3200 地點：地板`／`3201 地點：床`；回街上選房間＝事後的「離開房間」回街區再挑 | `3201` →「換到床上」，`panel.room` 變 1 |
| 結束 | 早就有：`2137 結束，事後溫存`（原作的事後），之後街區的「離開房間」或讀卡器的「離開」 | `2137` → 提示變「事後：可以和她聊天；按『離開房間』回街上」 |

**這次補的兩件事**

1. **移動軸**（`MoveBase=3600`，對應原作的「移動」）：面板速度條下面一排「位置　前 後 左 右 左轉 右轉 歸位」，一步 20 公分、一轉 15 度，**在她自己的朝向上**（所以不管姿勢把兩人擺成哪個方向，按「前」都是她的前面）。兩人一起動、繞著她轉；道具本來就是依她的骨頭擺的，所以跟著走；`PairOrigin` 一併更新，換姿勢不會跳回去。歸位用的是**第一次移動前存下來的兩人 transform**，不是把位移反算回去，所以不會累積誤差。實跑：前×3＋左轉一次 → `panel.moved` 讀到 `[60, 0, -15]`，log 逐步印出 `V(X=20.00)`→`V(X=60.00)`；按歸位 → 提示「兩人回到原來的位置」、`moved` 回到 `[0,0,0]`，log「back where the pose put them」。
2. **換裝的轉圈**：換裝冷的要 2.32 秒，原本只有一行「正在載入…」的字。現在提示字旁邊多一個轉圈（`UCircularThrobber`），和那行字同進同出。報不出比例所以是轉圈不是百分比（和讀卡器那套規矩一致，見 `Docs/READER_BUSY_PROGRESS.md`）。

MCP：`/hscene` 的 `panel` 這次補了 `moved`（X、Y、轉了幾度）、`move_kind`（3600）與 `light`（ramp／from／tint／camera，用 `game_exec` 設 `ok.HScene.*` 改）。**上一段沒驗到的 `panel` 這次驗了**：`{"hidden":false,"hide_kind":2304,"leave_kind":2305,"leave_shown":false,"light":{...},"move_kind":3600,"moved":[0,0,0],"room":0,"settings_kind":2300,"settings_open":false}`；按 `{"kind":2304}` 之後 `hidden` 變 true，畫面右上出現「顯示面板」，再按一次回來。

截圖：`E:\OpenKoikatsu\Saved\StreetSocial\Play-20261127T151240\control_shots\shot.0001.png`（位置那排）、`shot.0002.png`（兩人挪開並轉過）、`shot.0003.png`（面板收起只剩「顯示面板」）。

## 8. 狀態機依模式自動推進（實作順序第 4 步，2026-11-27）

**先核對**：自動推進本來就有——場景從頭到尾沒有要玩家選狀態，`Chain`／`Queue`／`Want` 自己走（按「開始動」→ WLoop、她的計量滿 → Orgasm_Start→Loop→A→Idle、他滿 → 射精收尾）。讀卡器那個狀態下拉（`PairStateCombo`）是**播放用的機構**，面板透過它把想要的狀態送進配對播放，不是要玩家手選；它照指示留著，`/hscene` 也還能強制跳狀態。

**這次做的是把「決定」搬到規則裡**（`Tools/ok-rules/src/hstate.rs`，無狀態）：

| 規則回答什麼 | 進去的事實 | 原作出處 |
|---|---|---|
| `h_state_limits`：場景每幀要比的那些數 | 她的經驗等級 | 70（他可以射）、100（計量滿）、70% 速度（太用力）、鎖住時停在 95／69、她的上升倍率四級、嘴裡等 8 秒與吞下機率四級 |
| `h_state`：現在該播什麼 | 模式、現在的狀態、兩個計量、速度、強弱、保險套、肛門、兩個鎖、她的等級、摸的部位與那個部位的熟練度、嘴裡與否、等了幾秒、這一下按了什麼 | `HSceneProc`／`HAibu`／`HHoushi`／`HSonyu` |

回傳的是「播什麼」：`chain`（一串狀態，例如她的高潮 `Orgasm_Start→Orgasm_Loop→Orgasm_A→Idle`）、`want`（下一個狀態）、`finish`（`orgW`／`sameS`／`inside`／`outside`…）、`note`（文字 id）、`speed`／`strong`、`drink_chance`，外加 `limits`。UE 只負責播與計數。

**怎麼不每幀呼叫**：門檻（`limits`）在她的等級或規則 DLL 換掉時讀一次存起來，場景每幀比的是這份數；**跨過門檻或他按了那四個鍵時才問一次** `h_state`。沒有規則 DLL 時（讀卡器開的 1 對 1）落回場景裡原本那幾個數，行為不變。

**和原作對照**：

- 男 ≥70 才進 OLoop／才給射精：照原作。
- 太用力的拒絕：速度 ≥70%、那個部位熟練度 0、不是嘴唇（area 0），且她的卡沒說她不拒絕（原作的 `denial.aibu`）——四個條件都照原作，測試一條一條鎖住。
- **和原作不同**：生插入在陰道裡時他不跟著她一起高潮（`finish_on_her` 要 `condom || anal`）。原作沒有這條；這裡他的計量和她一樣快，不擋的話每次都會變成內射，玩家等於沒選過（使用者 2026-11-04 的決定）。肛門裡沒有這個問題，所以照舊一起。
- 她的上升倍率四級 `0.55 / 0.8 / 1.0 / 1.35` 是這邊實玩調出來的，不是原作的曲線；搬進規則時原樣帶過去，沒有順手改。

**驗收**：`cargo test --lib hstate` 8 passed（三種模式的正常推進與邊界：計量滿、速度歸零、未經驗被拒、保險套切換、肛門許可、鎖住計量、嘴裡等待），全套 **317 passed / 0 failed**。

**遊戲裡實跑（貞德，淫亂，`-Editor -Control`，2026-11-27）**：規則真的被問到了——`H scene: state limits from the rules for level 3 (his 70, climax 100, her rate 1.35)`，整場沒有一行 `the rules said nothing`。三種模式各走一輪，狀態序列用 `/hscene` 連續取樣記下來：

| 模式 | 狀態序列 | 看的是什麼 |
|---|---|---|
| 愛撫 | `M_Idle → Orgasm_Start → Orgasm_Loop → Orgasm_A → Idle` | 她的計量滿了自己走完整串，**Start 沒有被跳過**，最後回到 Idle 不卡住 |
| 奉仕（單手口交） | `Idle → WLoop → OLoop → IN_Loop → Oral_Idle → Drink_A` | 他到 70 自己進 OLoop、到頂自己射在嘴裡、`Oral_Idle` 等了 8 秒之後**她自己決定**吞下（淫亂 0.85） |
| 插入（正常位） | `Idle → Insert → WLoop → OLoop → WF_IN_Loop → WS_IN_A` | 插入動作不被跳過、律動自己推進到兩人一起高潮的收尾 |

截圖 `E:\OpenKoikatsu\Saved\StreetSocial\Play-20261127T153921\control_shots\shot.0001.png`。手選狀態下拉照指示留著（`PairStateCombo`，`/hscene` 可強制跳狀態），自動化驗收還要用它。

## 9. 表情與視線（2026-11-27，實作順序第 5 步）

### 先核對：表情早就在，視線整塊缺

第 5 節的表格把這一步寫成「完成（原作表情表、眼淚、紅暈、啊黑顏、眼睛盯鏡頭）」。照程式核對過，**表情那半確實在**：

| 項目 | 在哪裡 | 怎麼來的 |
|---|---|---|
| 眼、眉、眼開合 | `UOKHScenePanel::UpdateFace` | 每句喘息／台詞帶的那張臉（原作 `FaceListCtrl.SetFace` 的 `eye`／`eyebrow`／`openMaxEye`），沒有臉時才走場景自己那串（狀態、計量、經驗） |
| 眨眼、眼睛高光、眼淚 | 同上 ＋ `TickEyeDull` | `eyesblink`／`highlight`／`tearsLv`，眼淚走自己的 `FOKTears`（使用者 2026-11-09：不要眼淚，`ok.HScene.Tears` 預設 0） |
| 紅暈 | `UpdateBlush` | 她的計量＋那張臉的 `cheek`，幾秒上去、二十秒下來，來過一次就不再全退 |
| 啊黑顏 | `UpdateFace`／`TickAhegao` | 四次高潮之後（`KKS_Ahegao` 的設定值），翻白眼、吐舌、比 ya |

**視線那半沒有做**：原作的視線是資料驅動的——每個姿勢有自己的 `EyeNeckFemaleData`（`paramFemale.fileMotionNeck`），表裡每個動畫狀態存四個 pattern id（`idEyeNecks[(int)heroine.HExperience]`，**經驗不同看的地方不同**），id 再經 `eyeneckbase` 查出眼睛與脖子的 look pattern（`ChangeLookEyesPtn`／`ChangeLookNeckPtn`）與看向的對象（`SetEyesTarget`／`SetNeckTarget`：鏡頭、他的臉、他的下身、自己的下身、繞著臉每 45 度的八個方向）。這兩份資料**整個倉庫裡一個字都沒有**（`grep eyeneck` 全無），所以這一步的工作是把它轉出來、把選擇寫成規則、在遊戲裡套上。

### 轉出來：`h_look.json`

`ok-extract` 新增 `h_look_table`（`Tools/ok-extract/src/h_playback.rs`），和既有的 `h_pose_table` 走同一條路（`abdata/h/list` 的 114 物件），`ok-hposes` 多收一個輸出參數：

```powershell
.\Tools\ok-extract\target\release\ok-hposes.exe D:/KoikatuSunshinezz Content\IndependentResources\StreetSocialData\h_poses.json Content\IndependentResources\StreetSocialData\h_look.json
```

本機轉出來的量：**362 個 pattern、143 份女方狀態表、108 份男方**（1.79 MB）。`h_poses.json` 同時多了 `motion_neck`／`motion_neck_male`（哪個姿勢讀哪份表）。兩個檔都是原作衍生資料，不進版控：`.gitignore` 與 `Tools/original_data_manifest.json` 的 `h-poses` 群組都加了 `h_look.json`，`original_data.lua restore --game` 會一起產生。

資料本身就看得出經驗真的有差，例如 `neck_kha_f_00`（立愛撫）的 `Idle`：`ids = [13,13,1,1]`——沒經驗的看 id 13（鏡頭），慣れ以上看 id 1（他的臉）。

### 規則：`h_look`（`Tools/ok-rules/src/hlook.rs`）

無狀態，照既有做法：請求帶姿勢那份表、pattern 表、她在哪個狀態、經驗等級、模式與兩個玩家設定，回傳要看哪裡：

```json
{"rule":"h_look","state":"Idle","level":3,"mode":2,"voice_face":-1,
 "config_eyes":false,"config_neck":false,"table":[...],"patterns":[...]}
→ {"id":1,"eye_pattern":5,"eye":{"at":"his_face"},"neck_pattern":3,"neck":{"at":"camera"},
   "neck_turns":true,"range_face":[-25,25,-40,40],"why":"the state's id for her experience"}
```

和原作對照（`D:\KoikatuSunshinezz\kks_decomp`）：

| 原作 | 這裡 |
|---|---|
| `idEyeNecks[HExperience]`（`HMotionEyeNeckFemale.cs:118`） | `level` 取 0–3，超出就取最後一欄 |
| `idEyeNeckNoVoice != -1 && faceVoice != -1` 先用前者（同檔 112 行） | 一樣；`why` 會說是哪一條 |
| 沒有 `no_voice` 時語音的臉 id **自己就是 pattern id** | 一樣保留（我們的臉來自語音表而不是原作的 `lstFaceNormal` id，所以 UE 目前固定傳 `-1`，寫在呼叫處） |
| `behaviour` 0–11 → 眼睛 4／5／7 與脖子 0／3／5／6 的十二種組合（`HMotionEyeNeck.cs:227`） | 照抄，`behaviour` 表外的值照原作落回 (4,3) |
| 目標 0 鏡頭、1 他的臉、2 他的下身、3 自己的下身、4–11 八方向、12／13 另一位女生 | 照抄；**愛撫模式下 1／2 落回鏡頭**（原作 `flags.mode != EMode.aibu`），回傳裡會寫 `instead_of` 說它原本要看哪 |
| `SetEyeNeckPtn` 把 `rateNeck` 一起傳給眼睛（同檔 223 行），`rateEye` 從來沒被讀 | **照原作保留**：看起來是原作的手誤，但視線是照這個調出來的，所以不改，並在規則註解與這裡寫明 |
| 1000／1001／1002 是玩家設定（眼睛盯鏡頭、脖子朝鏡頭） | 一樣；姿勢標了 `isConfigEyeDisregard`／`NeckDisregard` 的那幾個狀態不被設定拉走 |
| 表裡沒有這個狀態時原作什麼都不做 | 回 `{"known":false}`，UE 保持她原本的眼神，不亂猜 |

單元測試八條：經驗決定看哪裡（0／1 對 2／3 兩組）、愛撫落回鏡頭、語音臉的兩條分支、八方向的角度與 rate、玩家設定蓋掉與被 `disregard` 擋住、沒有該狀態時什麼都不回、pattern 表缺 id 時報 `missing_pattern` 不瞎猜、缺 state 直接錯。

### 遊戲裡套上：`TickLook`

`Source/OpenKoikatsu/OKHScene.cpp` 的 `TickLook`（`ok.HScene.Gaze`，預設 1）只做兩件事：狀態／姿勢／經驗／設定一變就問一次規則（**不是每幀問**），然後把回傳的對象換成世界座標——鏡頭用 `StudioCam`，他的臉 `j_head`，他的下身 `J_dan100_00`（沒有就 `j_hips`），自己的下身 `J_Kokan`，八方向照原作在她臉前 2 公尺、依 rate 抬高 1 公尺、繞她的正面每 45 度轉。眼睛走既有的 `SetEyeLookTarget(世界點, pattern)`，脖子走新加的 `AKKPreviewActor::SetHeadLookTarget`（原本只有 `FollowHeadLookCamera`）。

她的啊黑顏、深插入的翻白眼與含著他的時候本來就自己管眼睛（`TickAhegao`／`TickDeepFace`／`OralSuck`），這三個在跑的時候 `TickLook` 整個讓開，不去搶。`ok.HScene.HeadCamera` 開著時脖子也讓給它。

**和原作不同、寫明在這裡的**：每個狀態的 `rangeNeck`／`rangeFace`（脖子與臉能轉多少度）轉出來了也回傳了，但目前沒有套用——我們的 head look 用自己的上限（`head_look.rs`）。要照姿勢限角得把範圍一路傳進 Rust 的 head look，留作後續。

MCP 讀得到也改得到：`/hscene` 的 `gaze` 欄（`on`、`key`、`id`、`eye_pattern`、`eye`、`neck`、`neck_turns`），開關與測試用 `game_exec ok.HScene.Gaze 0|1`。

### 驗收（2026-11-27 實跑，`Play-20261127T162310`）

規則單元測試：`cargo test --release --lib hlook` 八條全過；`ok-rules` 全套 325 過 0 失敗 1 ignored。兩種 feature 的 `cargo check` 乾淨，UE 兩個目標（`OpenKoikatsuEditor`、`OpenKoikatsu`，Development Win64）都 `Result: Succeeded`。

遊戲裡（`-Editor -Control`，`/private` 開 1 對 1，站立愛撫，她是 level 3「淫亂」）：

| 做了什麼 | `/hscene` 的 `gaze` |
|---|---|
| 剛進場（Idle） | `id 1`、`eye_pattern 5`、眼睛與脖子都 `camera` |
| 按「摸胸部」後進 `M_Idle` | `id 229`、`eye 5`、眼睛與脖子都 `direction`（八方向） |
| 愛撫結束回 `Idle` | 回到 `id 1`、`camera` |
| 「眼睛追鏡頭」關掉 | key 的設定位從 `…\|3\|10` 變成 `…\|3\|00`，答案照表走（Idle 本來就是 camera） |
| `ok.HScene.Gaze 0` | `{"on":false,"key":""}`，她的眼神交還給原本管它的（啊黑顏／深插入／含著） |
| `ok.HScene.Gaze 1` | 立刻回到 `id 1` |

game.log 的對應行（`H scene: her gaze in <狀態> (<表>, level N): pattern …`）實際出現了 `Idle`、`M_Touch`、`M_Idle`、`Front_Dislikes` 四個狀態，表都是這個姿勢該讀的 `neck_kha_f_00`。截圖：`E:\OpenKoikatsu\Saved\StreetSocial\Play-20261127T162310\control_shots\shot.0001.png`。

**依經驗不同**是拿遊戲裡那顆 `ok_rules.dll`（`/rules action=eval`）掃同一張表的十四個狀態驗的，`config_eyes`／`config_neck` 都關（不讓玩家設定蓋掉）：

| 狀態 | 經驗 0 | 經驗 3 |
|---|---|---|
| `Idle` | `id 13`，眼 7／鏡頭，脖子 3／鏡頭 | `id 1`，眼 5／鏡頭 |
| `M_Touch`／`M_Idle`／`A_Touch`／`A_Idle` | `id 234`，眼 7／**鏡頭** | `id 229`，眼 5／**八方向** |
| `S_Touch`／`S_Idle` | `id 13`，眼 7／鏡頭 | `id 11`，眼 5／八方向 |
| `K_Touch`／`K_Loop`、`Orgasm_Start`／`Orgasm_Loop` | `id 0`，眼 4／鏡頭 | 同上（原作這幾欄四個經驗同值） |
| `Front_Dislikes`／`Back_Dislikes` | `id 17`，眼 5／鏡頭 | 同上 |
| `Orgasm_A` | `id 1`，眼 5／鏡頭 | 同上 |

沒經驗的她被摸的時候眼睛是 pattern 7（低垂）盯著鏡頭，有經驗的是 pattern 5 看向八方向——這就是原作 `idEyeNecks[HExperience]` 的差別，照抄出來的。玩家設定打開時 `Idle` 經驗 0 被拉成眼 5／脖子 5 都朝鏡頭（`eyes_forced`／`neck_forced` 為真）；表裡沒有的狀態回 `{"known":false,"why":"the pose's gaze table has no row for this state"}`，不瞎猜。

## 10. 語音（2026-11-27，實作順序第 6 步）

### 先核對：表選得對，但有一半的條件被當成「場景剛開始」

第 5 節把這一步寫成「完成（喘息依狀態／量表／經驗欄位；台詞走 TTS）」。照程式核對，**選表的骨架確實是照原作搬的**：
`KKSpeech::CollectHBreath`／`CollectHVoice`（[`KKHvoice.cpp`](../Plugins/KKUnityBundle/Source/KKUnityBundle/Private/KKHvoice.cpp)）照原作
`HVoiceCtrl.BreathProc` 的次序走：先依模式與動畫狀態找 `BreathPtn`，再用 `IsBreathAnimationList`（`lstAnimID`，空或含 -1 就全過）
篩姿勢，再用 `IsBreathPtnConditions` 篩條件，最後用 `GetStateSelect` 選她的欄位（`淫乱` 一律最後一欄；秘部／肛門那兩條沒經驗前用第 0 欄）。

**真正的缺口在條件**。`IsBreathPtnConditions` 有 20 個條件、`IsPtnConditionsSonyu` 有 18 個，而我們的實作把其中一半寫死成
「Gallery 沒有這些東西時的場景起始值」——那是給讀卡器畫廊用的，1 對 1 場景其實早就知道這些事了：

| 原作條件 | 原本寫死成 | 場景其實知道 |
|---|---|---|
| 喘息 2／3：`hand.IsAction()`（他的手在她身上） | 2 永遠不過、3 永遠過 | `TouchArea`（愛撫的部位，奉仕與插入時也能摸） |
| 喘息 8／9：`hand.IsKissAction()`（親） | 8 永遠不過、9 永遠過 | 嘴唇那一區且不是只碰到（`TouchArea==0 && !bLipsTouch`） |
| 台詞 2／11：他的手 | 2 不過、11 過 | 同上 |
| 台詞 5／6：親 | 5 不過、6 過 | 同上 |
| 台詞 9／10：危險日／安全日 | 一律當安全日 | 她的週期（`pregnancy.ovulate`，`game_ovulate` 可調） |
| 台詞 3／12：道具沒插在肛門 **且** `hAreaExps[3]` 未滿／已滿 100 | 兩條都不過 | 道具關著時前半恆真，所以只剩肛門開發度這一半（`Dev("anal")`） |
| 台詞 13：有在摸且她沒有弱點 | 不過 | 他在摸（我們不記弱點，等同原作 `weakPoint == -1`） |

結果是：**要求「他正在摸」「正在親」「被溫柔對待」「危險日」「肛門已經習慣」的那些喘息與叫聲，一句都播不出來**——
檔案在、表也選對了，就是條件永遠不成立。這一步把這八對條件接上場景真正的狀態。

### 改了什麼

- `FKKHBreathContext`（[`KKSpeech.h`](../Plugins/KKUnityBundle/Source/KKUnityBundle/Public/KKSpeech.h)）多四個欄位：
  `bHand`、`bKiss`、`bDanger`、`AnalDev`，`AllowsNow` 與 `SonyuAllows` 照上表用它們。
- `UOKHScenePanel::TickScene` 每幀填這四個；其中任何一個變了就像量表過 50、速度過門檻那樣**立刻換上對得上的那組**
  （不然要等這一句播完才換，條件變了卻還在喘上一組的）。
- `/hscene` 多一個 `voice_conditions`（`gauge`、`fast`、`moving`、`bank`、`hand`、`kiss`、`danger_day`、
  `anal_dev`、`anal`、`condom`、`virgin_first`、`anal_virgin_first`、`had_vaginal`、`had_anal`），MCP 讀得到；
  要改就按面板的鈕（摸胸部、摸嘴唇）、`{"dev":{"anal":100}}`、街區的 `game_ovulate`。
- 台詞事件補上**換姿勢**（第 3 節第 6 步列的五個事件裡唯一沒有的）：新姿勢真的開始播時 `React` 一句
  `ui.hscene.event_pose`（id＋ICU，三個語言都加了），愛撫換姿勢也一樣；場景開場的第一個姿勢與「用嘴幫他戴套」
  那段繞路不說（後者自己有一句）。開始＝`event_together` 之前的進場、插入、高潮、結束（`event_afterglow`）本來就在。

**和原作不同、寫明在這裡的**：條件 4 與 13 讀她的「弱點」（`Heroine.weakPoint`），這個專案不記弱點，所以照原作
`weakPoint == -1` 的行為走（4 永遠不過，13 只要他在摸就過）。條件 3／12 的「道具沒插在肛門」那半在道具關著時恆真
（`ok.HScene.Props` 預設 0），所以只剩開發度那半。第二位女角（女女／3P）的喘息用她自己的 context，這四個欄位留預設。

**核對時改掉的一條判斷**：原本把條件 10／11 的 `flags.voice.gentles` 當成面板的「強弱」接上去，查了 decomp 之後改回來——
`gentles` 不是強弱：`HVoiceCtrl` 只在語音的 link 鏈（`link.etc == 1`、`link.condition == 2` 的後續語音播完）把它設成 true，
結束狀態（`IN_A`、`M_OUT_Start` 等）再清掉，`HFlag.cs:239` 開場就是 false。這個專案沒有 link 鏈的資料（索引裡沒有 link 欄），
所以照原作「還沒有任何 link 播過」的樣子走：條件 10 恆過、11 恆不過，和原本寫死的一樣，這一對沒有改。

### 驗收（2026-11-27 實跑，`Play-20261127T190956`）

單元測試：新增 `OpenKoikatsu.Speech.HBreathConditions`（`KKHvoice.spec.cpp`，fixture 索引裡每個條件各一列，
用檔名看是哪一列答的）——手沒碰／沒親 → `nohand,nokiss`；手碰＋親 → `hand,kiss`；只碰不親 → `hand,nokiss`；
台詞表安全日＋肛門未滿 100 → `v_anal_learning,v_nohand,v_nokiss,v_safe`；手碰＋親＋危險日＋肛門滿 100 →
`v_anal_used,v_danger,v_hand,v_kiss`；99.9 還算未滿（原作的界線在 100 不在附近）。
`UnrealEditor-Cmd -NullRHI` 跑出 `Test Completed. Result={Success}`。

兩個 UE 目標（`OpenKoikatsuEditor`、`OpenKoikatsu`，Development Win64，`-MaxParallelActions=8`）都 `Result: Succeeded`。

遊戲裡（`-Editor -Control`，站立愛撫，她 `bank 3`「淫亂」，安全日）照 `/hscene` 的 `voice_conditions` 看：

| 做了什麼 | `hand` | `kiss` | `anal_dev` | 狀態 |
|---|---|---|---|---|
| 剛進場 | false | false | 10 | `Idle` |
| 按「摸胸部」 | **true** | false | 10 | `M_Idle` |
| 再按「親」 | true | **true** | 10 | `K_Loop` |
| 「放開」後 | false | false | 10 | `Idle` |
| `{"dev":{"anal":100}}` | false | false | **100** | `Idle` |

`gauge` 跟著她的快感走（17 → 27 → 0），`danger_day` 在安全日是 false，`had_vaginal` true。
條件一變就換上對得上的那組：game.log 有 `H scene: caress breath Idle cues=2 playing` → `M_Idle cues=2 playing`
→ 回 `Idle cues=2 playing`（`M_Touch` 那個狀態原作本來就沒有喘息表，log 照實說「動作 M_Touch 沒有喘息表」）。

換姿勢的台詞事件：把愛撫姿勢換成「仰躺愛撫」後，她的 mind trace
（`Saved/StreetSocial/Sandbox/Control/mind/trace.jsonl`）裡出現
**「【玩家說】（剛剛發生的事：兩人換成「仰躺愛撫」。…）」**，接著 game.log 連續幾句
`H scene: her line spoken on her (<hash>.ogg)`——她真的為換姿勢說了話。截圖
`E:\OpenKoikatsu\Saved\StreetSocial\Play-20261127T190956\control_shots\shot.0002.png`。

## 11. 短喘（2026-11-27，第 6 步的另一半）

第 3 節第 6 步寫的是「喘息依狀態／量表／速度／經驗欄位；**短喘 shortbreath（觸摸部位）**」。喘息那半在第 10 節做完了，
**短喘整塊沒有做**：`grep -i shortbreath` 在 `Plugins/`、`Source/`、`Tools/ok-extract/src/` 全無。原作裡短喘是他碰到她哪裡
時那一聲極短的反應（`HVoiceCtrl.ShortBreathProc`），和持續的喘息是兩套資料、兩套條件。

### 原作怎麼選（decomp 行號）

| 原作 | 這裡 |
|---|---|
| `flags.voice.playShorts[0]` 由碰到的部位決定：`HAibu.cs:653` 的 `{-1,0,1,2,3,4,5}`（照 `AibuColliderKind-1`，**嘴唇沒有短喘**） | `KKSpeech::HShortPatternForArea`：面板的部位序（0 嘴唇、1 胸、2 下面、3 肛門、4 臀、5 乳頭）轉成原作的 pattern |
| 身體其他地方的 HitReaction 用 pattern 6（`HandCtrl.cs:1411`） | 面板的 6..10（頭、手、腿、小腿、腳）與嘴唇以外的部位都走 6 |
| 插進去時 pattern 7／8（`HSonyu.cs:708` `isAnalPlay ? 8 : 7`） | 插入與後庭插入各自 `ShortGaspPattern(7/8)` |
| `shortbreath_00`（pattern → 條件、voices、state）與 `personality_shortbreath_cNN_00`（四個經驗欄位的檔名與表情） | `ok-hbreath` 轉出 `shorts`／`shortClips`（9 組 pattern、3,600 個 clip 列） |
| 短喘的表情是 `SetFace(face, kind 2, action 0)` | 另外轉出 `HFaceList_cNN_02_00` 成 `shortFaces`（9,720 列） |
| `IsShortPtnConditions` 的 0–10 | `ShortAllows`：0／1／2 是奉仕姿勢的 `sysTaii` 與迴圈狀態，3／4 弱點，5／6 這個姿勢的 `numVoiceKindID`，7／8 嘴含著他（`houshiLoopActionW/S == 7` 或 voice kind 2 的口迴圈），9／10 上一句是不是台詞 |
| `GetStateSelect` 的 0–10 決定讀哪個經驗欄位 | `BankFor` 補完：原本只認 0／8／9（其餘一律第 0 欄），現在 1–6 各看對應部位的開發度（胸、下面、肛門、臀、乳頭），**這同時修好了喘息與叫聲的欄位**——這些表裡 `state` 是 2～6 的列以前永遠只讀第 0 欄 |

姿勢表也補了短喘條件要的三個欄位：`voice_kind`、`houshi_loop_w`、`houshi_loop_s`（`h_poses.json`，`sys_taii` 本來就有）。

### 遊戲裡套上

`UOKHScenePanel::ShortGasp(部位)`／`ShortGaspPattern(組)`：挑中那一組裡隨機一句，用 `BeginHBreath` 蓋在她的喘息上播一次，
再把這個狀態該有的喘息 `QueueHBreathCues` 排在它後面——播完就自己回到喘息（原作是下一幀 `BreathProc` 重挑）。
她正在說話（TTS）時不搶，照原作「短喘不會打斷語音」。開關 `ok.HScene.ShortBreath`（預設 1），
`/hscene` 的 `gasp`／`gasp_file` 讀得到最後那一聲。

**和原作不同、寫明在這裡的**：條件 3／4 讀 `isShortsPlayTouchWeak`（碰到弱點），這個專案不記弱點，所以一律當不是弱點
（原作每個觸碰點也都把它設成 false，只有弱點判定成立才為真）；條件 0／1／2 的 3P 分枝沒有（街區只有一位男主）。

### 驗收（2026-11-27 實跑，`Play-20261127T193917`）

單元測試 `OpenKoikatsu.Speech.HShortBreath`：部位→pattern 的八條對應，加上 fixture 索引上的條件與欄位——
愛撫時只有「不在奉仕姿勢」那列、奉仕 `sysTaii` 1／2 各自只在迴圈狀態裡成立、迴圈外又回到前者、弱點那列、
`numVoiceKindID` 1 換另一列、口迴圈多一列、剛說過台詞那列、胸沒開發讀第 0 欄而開發後讀她自己的欄位、
`淫乱` 一律最後一欄、HitReaction 的第 6 組、沒有 pattern 的部位什麼都不回、短喘帶的表情。
與 `HBreathConditions` 一起在 `UnrealEditor-Cmd -NullRHI` 下 `Result={Success}`。
UE 兩個目標（Editor 與遊戲，Development Win64）都 `Result: Succeeded`。

遊戲裡（站立愛撫、`ok.HScene.TtsLines 0` 讓她不在說話，c17 的 `淫乱` 欄位）：

| 按下 | `/hscene` 的 `gasp` | 檔案 |
|---|---|---|
| 摸胸部 | 0 | `h_ko_17_03_005_01` |
| 玩弄乳頭 | 1 | `h_ko_17_03_005_06` |
| 摸下面 | 2 | `h_ko_17_03_005_00` |
| 摸臀 | 4 | `h_ko_17_03_005_05` |
| 摸頭（身體其他處） | 6 | `h_ko_17_03_005_00` |

game.log 每一聲都有 `H scene: her short gasp <組> in Idle: <檔> (20 to pick from, 2 breaths after it)`
——20 句裡挑一句，後面接回這個狀態的 2 句喘息。截圖
`E:\OpenKoikatsu\Saved\StreetSocial\Play-20261127T193917\control_shots\shot.0004.png`。

**要注意的一件事**：索引（`h_breath_index.json`）是基礎庫裡那份（`base_v1/h/voice/`，`ok-extract --oklib h-voices` 產生，
`Voice root:` 那行 log 會說是哪個）。舊索引沒有 `shorts`，短喘就會每次都說「短喘表沒有第 N 組（舊索引：用 ok-hbreath
重新匯出）」——這次實跑一開始就是這樣，換上新轉的索引才有聲音。音檔本來就都在庫裡，不必重轉。

## 12. 台詞由 TTS 產生：她什麼時候自己開口（2026-11-27，第 6 步的台詞那半）

喘息與短喘用原作錄好的 H 語音（第 10、11 節），**台詞不用原作的錄音**，改由 AI 依當下狀態寫一句、TTS 唸出來
（`AOKInteractionMode::HSceneSpeak`，街區本來就有的那條路）。所以要移植的不是檔名表，是**時機與條件**：原作在哪個
時候播 0xx／1xx／2xx／3xx 的台詞，我們就在那個時候要一句。

規則寫在 [`Tools/ok-rules/src/hsay.rs`](../Tools/ok-rules/src/hsay.rs)（`h_voice_moment`），`UOKHScenePanel::TickChatter`
只管計時與把「這是哪個時機」當事件交出去，自己不判斷。原作對照（`D:\KoikatuSunshinezz\kks_decomp`）：

| 原作的條件 | 在哪 | 這裡的時機 |
|---|---|---|
| `!hand.IsAction() && nowVoices[0].state == breath && flags.voice.Is<Mode>IdleTime()` | `HSonyu.cs:145/291`、`HHoushi`、`HAibu` 同形 | `idle`：他手離開、她只在喘、計時器到 |
| `HFlag.TimeWait` 的 `timeIdleMin/Max` | `HFlag.cs` | 等待窗 15–25 秒，每次說完重抽 |
| `gaugeFemale >= 70f` 且 `!isFemale70PercentageVoicePlay` | `HSonyu.cs:1006` | `close`／`close_fast`（看他是否快），一次爬升只說一次 |
| `SetSonyuWaitTime(false)` 的 `time70Min/Max` | `HFlag.cs` | 過 70 之後等待窗縮成 3 秒——快到的時候她話變多 |
| 量表掉回 70 以下清掉那個旗標 | `H3PDarkSonyu.cs:72` | 掉回 70 以下 `said_close` 歸零，再爬上去會再說一次 |
| `flags.click == ClickKind.speedup` | `HSonyu.cs:687` | `speedup`：他按快一點，不等計時器，立刻一句 |
| 331／335／336 在結束後的待機計時上播，且沒有 after 語音在播時 | `HSonyu.cs:716/810/886` | `after_inside`／`after_outside`／`after_mouth`，說過一次就回到 `idle` |

**不該說的時候不說**，三種都在規則裡擋掉（`say:false` 並附理由）：

- `busy`——她自己的叫聲或上一句台詞還在播（`Outbox` 不空、等回覆中，或 `IsSpeaking() && !bHBreath`）。
- `cannot_answer`——嘴裡含著他、或他在她裡面速度 x2 以上（專案 2026-11-07 的決定，`UOKHScenePanel::CannotAnswer`）。
- `hand`——他的手正摸著她：原作也要求手離開才說待機台詞，摸的那一下本來就有短喘回應。

新的控制 MCP 讀得到也改得到：`/hscene` 的 `chat` 有 `quiet`、`idle_target`、`said_close`、`finish_moment`、
`cannot_answer`；`ok.HScene.ChatEvery` 預設從原本寫死的 5 秒改成 **0 = 用規則給的窗**（>0 為固定秒數，-1 = 她只回答不自己開口）。
文字走 id ＋ ICU：`ui.hscene.event_voice_{idle,close,close_fast,speedup,after_inside,after_outside,after_mouth}`，三語都有。

驗收：

- `hsay` 八條單元測試（不吃網路、不吃遊戲資料）鎖住時機與條件挑選；`ok-rules` 全套 333 passed / 0 failed。
- 兩套 feature 的 `cargo check` 乾淨，UE 兩個目標（Editor 與遊戲，Development Win64）`Result: Succeeded`。
- 活著的 `ok_rules.dll` 用 `/rules action=eval` 九種情形逐一對過（計時器沒到不說、到了說 `idle`、他的手在說不出口、
  量表 71 說 `close`、快的時候 `close_fast`、按快一點 `speedup`、結束後 `after_inside`、`busy` 與 `cannot_answer` 都閉嘴）。
- 遊戲實跑（`Saved/StreetSocial/Play-20261127T200136`）：game.log 每隔 15–25 秒一次
  `H scene: she speaks of her own (idle, ui.hscene.event_voice_idle)`，接著是 TTS 唸出來的
  `H scene: her line spoken on her (<hash>.ogg)`，然後才回到 `caress breath ... playing`——
  台詞與喘息沒有互相蓋掉；`/hscene` 的 `idle_target` 每次說完重抽（15.5→17.0→18.5→20.7），她在說話時 `quiet` 歸零、規則一律拒絕。
  截圖 `E:\OpenKoikatsu\Saved\StreetSocial\Play-20261127T200136\control_shots\shot.0002.png`。

**和原作不一樣的地方**：原作每個時機是固定的錄音編號，這裡只傳出「是哪個時機」，句子由 AI 寫、TTS 唸，所以同一個時機
每次講的不一樣；TTS 走街區既有的那條路，沒有把哪一家服務寫進規則或面板裡（要換只改街區那一層）。另外原作的 0xx／1xx
還有一批「他問她答」的台詞，那部分走的是她回答玩家的既有路徑（`React`／`TakeLine`），不在這條待機計時上。

## 給 H 場景移植的注意事項：**同一張男卡，讀卡器用卡上的值，而 H 場景用 0.6**

**2026-12-12（E 線 e-painpoints，從 §AR145 的讀碼搬過來的；兩邊都不是 bug）。**

原作把男卡的身長強制成 `exType == 0 ? 0.6 : 1`，**而那一行寫在 `ChaControl.Initialize` 裡、寫在 `chaFile` 上**
（KKS `ChaControl.cs:254`：`base.chaFile.custom.body.shapeValueBody[0] = ((base.exType == 0) ? 0.6f : 1f);`
KK 同一行在 `ChaControl.cs:239`，三元寫法相反而結果相同）⇒ **所以結果取決於卡的資料是在它之前還是之後被載入**：

| 路徑 | 呼叫形式 | 誰最後寫 | 結果 |
|---|---|---|---|
| **H 場景**（移植的目標） | `CreateMale(0, parent, 0, chaFileControl2)`（KKS `HSceneProc.cs:1570`） | **`Initialize` 在後** | **強制 0.6 生效** |
| 雙人拍照 | `CreateMale(0, parent, 0, chaFileControl)`（KKS `TwoShot.cs:421`、`TwoShotTest.cs:56`） | `Initialize` 在後 | 同上，**0.6** |
| **CharaStudio**（我們的讀卡器對照的那條） | `CreateMale(0, Scene.commonSpace, -1)` 然後 `chaFile.LoadCharaFile(...)`（KKS `Studio/AddObjectMale.cs:14-15`） | **卡在後** | **卡上的值**（例如 1.1499999） |

⇒ **所以做 1 對 1／H 場景時，男角的身長要用 0.6，而讀卡器裡同一張卡是卡上的值 —— 兩者都對，不是矛盾。**
⇒ **而我們的 `shape::apply_body_shape_keys_masked` 不強制**（那是讀卡器的行為，2026-12-12 量過原作的 Studio 確認：
全身 775 px 對我們 778 px、頭／身比 0.1574 對 0.1581）⇒ **H 場景要那個 0.6 的話，要在 H 場景那一側給，
不要改那個共用漏斗**（改了讀卡器會跟著錯，而那正是 `160457d90` 被回退的原因）。
⇒ **而女角不受影響**（`_sex == 0` 才有這一行）。

### 判準

**若日後有人拿本篇遊戲的截圖對照讀卡器、覺得我們「太高」** —— 那不是 bug，**是這張表的第三列對第一列**；
**而 H 場景自己的畫面要對的是第一列。**

