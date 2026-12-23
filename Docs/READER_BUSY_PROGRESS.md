# 三個畫面的進度條：讀卡器、OK Studio、街區與 1 對 1（2026-11-24 起）

規則（使用者 2026-11-24）：**`CardReaderDevelopment.cmd` 裡任何超過 0.5 秒的 UI 動作都要顯示載入進度條。**
2026-11-27 起同一條規則也用在 **OK Studio（`SceneEditor.cmd`）** 與 **街區／1 對 1**：超過 0.5 秒的動作要讓人看到它在做什麼，報不出比例就不要編一個出來。三個畫面各有自己的那套，不共用一個元件：

| 畫面 | 用哪一套 | 在哪 |
|---|---|---|
| 讀卡器 | `OKBusy`（本文件下半部） | [`Source/OpenKoikatsu/OKBusyProgress.h`](../Source/OpenKoikatsu/OKBusyProgress.h) |
| OK Studio | 載入框（Slate，`SOKStudioLoadOverlay`）＋狀態列 `PaintStatus` | [`Plugins/OKStudio/.../SOKStudioLoadOverlay.h`](../Plugins/OKStudio/Source/OKStudio/Private/SOKStudioLoadOverlay.h) |
| 街區／1 對 1 | 讀檔的 movie loading screen、H 面板的提示字（`OutfitLoadingText` 等）、街區的 `ContactsNotice` | [`OKStreetSocialSaves.inl`](../Source/OpenKoikatsu/OKStreetSocialSaves.inl)、[`OKHScene.cpp`](../Source/OpenKoikatsu/OKHScene.cpp) |

讀卡器的 `OKBusy` 畫在讀卡器自己的 UMG 畫面上，Studio 與街區沒有那個畫面，所以**不是把 `OKBusy` 搬過去**，而是各自掛在上表那套上。

條子在 3D 視圖上方（通知列原本的位置，有條子時通知往下讓位），一行字加一條進度。實拍：

| 畫面 | 內容 |
|---|---|
| `Saved/ClothesBugCheck/busy_wear_percent.png` | `24%　套用服裝卡 · 封裝：把卡片缺的共用資源複製進去（3 秒）`，條子填到 24% |
| `Saved/ClothesBugCheck/busy_load3d_marquee.png` | `載入3D · 建立顯示（2 秒）`，報不出比例，條子是來回掃的那一小段 |

## 怎麼運作

| 檔案 | 做什麼 |
|---|---|
| [`Source/OpenKoikatsu/OKBusyProgress.h/.cpp`](../Source/OpenKoikatsu/OKBusyProgress.h) | 全行程一份、有鎖的工作清單。`OKBusy::Begin(標題)` 開一筆、回傳 id，`Progress(id, 0..1, 步驟名)` 更新，`End(id)` 收掉；`FScope` 是 RAII 版本。任何執行緒都能呼叫。 |
| `UOKReaderScreen::TickBusy`（[OKReaderScreen.cpp](../Source/OpenKoikatsu/OKReaderScreen.cpp)） | 每幀看最新那一筆：跑**超過 0.5 秒**才顯示（`OKBusy::ShowAfterSeconds`）。 |
| `UOKCharacterController::TickBusyProgress`（[OKGalleryClothing.cpp](../Source/OpenKoikatsu/OKGalleryClothing.cpp)） | 10 Hz 把 ok-extract 自己的進度（`FOkSession::JobProgress`，Rust `progress.rs`）餵進有標 `bFollowsExtract` 的那一筆。 |
| `DUI/Reader/ReaderScreen.dui` 的 `Busy` / `BusyText` / `BusyBar` | 版面。改完要跑 `Tools\lua\lua.exe Tools\build_reader_ui.lua` 重編 `Content/UI/Reader/WBP_ReaderScreen`。 |

**0.5 秒才出現**，所以一瞬間就做完的動作不會閃一下條子——這條規則本身就是「超過半秒的才要講」。

**沒有假百分比**：報得出比例的才填條子，報不出的走 marquee（一小段來回掃），字上只有真實的經過秒數。`UDreamProgressBar::SetIsMarquee`。

## 怎麼驗一次搬執行緒（標準做法，不要量總時間）

**量「那段時間視窗前進了幾幀」，不是「那件事花多久」。** 把工作搬到工作執行緒上，那件事本身**不會變快**
（有時還稍微變慢），所以只看總時間會得到「差不多，白做了」的錯結論。改變的是**UI 還會不會重繪** ——
也就是使用者實際感覺到的那件事（凍住，還是條子在動）。

量法：UE 的 log 每一行都帶幀號（`[2026.11.27-19.46.18:894][401]` 裡的 `401`，是幀數 mod 1000）。

1. 在動作的起討各找一行 log（没有就臨時加），把幀號解繞（`(b-a) % 1000`）除以經過秒數 → 整段的平均 fps。
2. **重點是找視窗內最慢的那一段**：把視窗內每兩行相鄰 log 的「秒數差、幀數差」都算一遍，挑出間隔 ≥ 0.3 s 裡 fps 最低的那一筆。
   那一筆就是凍住的那一段；它的長度會跟被搬的那件工作的時間對得上。
3. 搬完再跑一次同一個動作，比**同一個數字**（最慢那一段的 fps）。

2026-11-28 搬「另存新檔寫卡」那一次的實例：

| | 存檔視窗內最慢的一段 | 幀數 | 等效 |
|---|---|---|---|
| 搬之前 | 0.717 s | **1** | **1.4 fps** |
| 搬之後 | 8.048 s | 480 | **59.6 fps** |

兩邊的「整段平均 fps」分別是 84 與 72 —— **看平均會以為搬完更差**，因為擷圖那 8 秒本來就滿跑，
把一個 0.7 秒的停頓平掉了。所以要看的是**最慢那一段**，不是平均，也不是總時間。

### 長動作不一定長在看起來像長動作的地方

那一次真正凍住畫面的並不是 `OnSaveApng` 本體，而是它**擷圖完成回呼**裡的兩行 —— 而那個回呼在遊戲執行緒上
（它接著就 `SetIsEnabled(true)`）。找候選時要一併讀：**完成回呼、`ON_SCOPE_EXIT`、`SetIsEnabled` 前後那幾行**，
以及「已經有條子的動作」的尾巴 —— 條子已經收掉、下一條還沒開始的那個空檔，是最雾不好看的一種：
畫面凍住而且什麼都沒顯示。

## 哪些動作在條子上

| 動作 | 進度來源 |
|---|---|
| 載入3D（開卡、換服裝狀態、換套裝） | 步驟名（讀卡片／建立顯示）＋ marquee |
| 套用服裝卡（點縮圖、套用服裝卡、只換衣服） | **真實百分比**，封裝與嚴格檢查的子行程自己回報 |
| 匯出服裝卡 / 轉換服裝卡 | marquee（**這兩個本來卡在遊戲執行緒上，這次搬到背景執行緒**，不然畫面整個停住也畫不出條子）；轉換那筆的步驟名是「讀遊戲的服裝卡，寫出 .okclothes」 |
| 整理服裝卡清單（進「衣服卡」頁、重新整理、開啟資料夾、匯入／轉換完成後重讀） | **真實百分比**：資料夾裡每張 PNG 都要開起來看是不是服裝卡（`OKIsCoordinateCardFile`），先數檔案再逐張讀，所以 `%d/%d` 是真的。**2026-11-27 搬到背景執行緒**（`UOKReaderScreen::BeginClothesListScan`），原本在遊戲執行緒上整個畫面停住 |
| 另存：轉成 OK 卡 / 保存服裝資源 / 產生低模 | marquee |
| 拍人物視圖 / 編碼人物視圖（四視圖 APNG、服裝卡封面、配種參考圖） | marquee |
| 配種 / 匯出完整卡 / 寫回孩子的卡面 | marquee |
| 生成頭髮（HairDeck） | marquee |
| 載入配對角色 / 準備配對動畫 / 準備配對動作片段 | marquee |
| 載入動作 / 整理動畫清單 | marquee |
| 套用外觀 / 寫入人物卡 | marquee |

**不在條子上的**，因為不是使用者按出來的動作：開場 prewarm、卡片縮圖與 metadata 的背景解碼、鄰居卡預載、衣物狀態的投機預熱、語音 ogg 預解碼。這些跑在背景、使用者沒有在等，跳出條子只會吵。

## 2026-11-27 的盤點：每個動作實際幾秒

把讀卡器裡使用者按得到的長動作逐一量過（E 樹、`CardReaderDevelopment`、`log LogTemp Verbose` 後看 log 的計時行），再決定要不要條子。**量到在 0.5 秒內的就不加**——加了也不會顯示，只是讓人以為它會。

| 動作 | 實測 | 在哪量的 | 處置 |
|---|---|---|---|
| 卡片牆掃描 `ScanAndShow`（APNG／OK 卡目錄） | **7.58 s**（101 張 `Content/CharacterCards/CrowdAPNG`，冷讀）、**56.21 s**（遞迴 9,587 個檔、9,507 張卡） | `Card wall scan (game thread)` → 現在 `Card wall scan (worker)` | **本來整段在遊戲執行緒、畫面全停**；2026-11-27 搬到工作執行緒（`FinishScan` 收尾），條子 `整理人物卡清單` 走真實 `%d/%d`。實拍 `Saved/ClothesBusyCheck/busy_card_wall_scan_20261127.png`：掃 9,587 個檔的那 56 秒裡畫面 600+ FPS、照常可以操作 |
| 卡片牆掃描（KKS 遊戲目錄） | 0.02 s（186 張） | 同上 | 只列檔名不開檔，門檻內；掃完的 `SelectIndex(0)` 另外計時（`Card wall first card selected`） |
| 整理服裝卡清單 | 0.02 s（300 張暖）／0.22 s（728 張）／**0.79 s**（300 服裝卡＋186 張大人物卡冷讀） | `OK clothes list` | 2026-11-27 搬到工作執行緒，真實 `%d/%d` |
| 套用服裝卡（OK 卡重新封裝） | **7.0–8.0 s** | `OK clothes wear timing` | 已有真實 %，交棒給載入3D |
| 套用服裝卡（原作 KKS 卡，不封裝） | 0.19 s | 同上 | 門檻內，條子不會出現（之後的載入3D 才是等待） |
| 另存新檔（APNG 四視圖） | 拍視圖＋**編碼人物視圖 3.9 s**＋**產生低模 5.2 s** | 畫面上的 `busy=` | 全程已有 marquee |
| 轉換服裝卡（遊戲服裝卡 → .okclothes） | 0.07–0.11 s | `ok-extract --oklib clothes-import` 量兩張 | 門檻內；條子留著當保險，另加步驟名 |
| 存成 KKS 卡 | 0.07 s | `KKS card save (game thread)` | 門檻內，不加 |
| 一般語音載入 | 0.00 s／0 句 | `General speech catalog load` | 這台沒有語音庫，**沒有在有語音庫的機器上量過**，先留計時行 |
| 進入1對1互動場景／進入工作室 | 沒量 | — | 換地圖，讀卡器的 UI 本身會消失，不是條子能蓋的範圍 |

## 2026-11-27 的盤點：OK Studio

Studio 本來就有載入框（`SOKStudioLoadOverlay`）：開場景的每一步（讀卡、轉角色卡、整理物件）與之後建物件都在上面，建物件那段是真實 `已建 N / 共 M`。這次把按得到的其他動作逐一量過（E 樹、`SceneEditor.cmd`、`-LogCmds="LogTemp Verbose"`）：

| 動作 | 實測 | log 行 | 處置 |
|---|---|---|---|
| 儲存場景（OK 場景卡，含角色卡與三視圖） | **0.28 s**（1 個角色）／**0.61 s**（2 個角色）；角色愈多愈久，一張場景卡可以上百 MB | `Studio scene save` | **過門檻，這次補上**：載入框加「儲存場景」標題與步驟（拍場景的圖／寫入場景卡／寫入場景檔）。原本只有狀態列一行「儲存中…」 |
| 開場景（OK 場景卡，2 個角色） | 0.30 s＋建物件 | `OK studio: opened` | 本來就有載入框 |
| 加角色、加道具 | 建物件那段（單角色的那一幀實測 2.3 s） | — | 本來就有載入框（`HasPendingBuilds`） |
| 場景清單掃描（`ScanScenes`，每張 PNG 都開起來看是不是場景卡） | 0.08 s（69 個）／**0.18 s（370 個）** → 約 0.5 ms 一個檔 | `Studio scene list` | 門檻內，**不加**；資料夾要上千個場景檔才會超過半秒 |
| 道具／動畫目錄載入（6 個 JSON，約 8 MB） | **0.20 s**（一個行程只做一次） | `Studio catalogue load` | 門檻內，**不加** |
| 人物卡清單（`AvailableCards`，只列檔名不開檔） | 0.00 s（129 張） | `Studio card list` | 門檻內，**不加** |
| 截圖 3840×2160 | **0.20 s** | `Studio capture to png` | 門檻內，**不加** |

載入框還改了一點：**報不出比例的步驟不再留一條條子**。Slate 的 `SProgressBar` 在這個樣式下畫 marquee 等於整條填滿（量的時候試過，看起來像做完了），而留一條空的又像沒在動；現在沒有比例就把條子整條收起來，由標題旁邊的轉圈說明它還在做。有比例（轉角色卡、整理物件、建物件）才有條子。

實拍（`OK_STUDIO_STAGE_SHOT=<資料夾>` 讓每個步驟自己拍一張，因為這段遊戲執行緒是停住的，一般截圖拍不到）：`Saved/ClothesBusyCheck/busy_studio_save_views_20261127.png`（儲存場景 · 拍場景的圖…）與 `busy_studio_save_card_20261127.png`（…寫入場景卡（連角色卡一起）…）。

## 2026-11-27 的盤點：街區與 1 對 1

量法：街區用 `Tools/lua/lua.exe Tools/run_street_social_development.lua -Editor -Control`（`-Editor` 跑編輯器建置的地圖，不必 cook），1 對 1 從控制通道 `/private {"girl":1}` 開；讀卡器那條走 `進入1對1互動場景`。

| 動作 | 實測 | 原本看得到什麼 | 處置 |
|---|---|---|---|
| 街區進 1 對 1（她的高模：讀卡、session、材質、貼圖，全在背景執行緒） | **12.9 s**（三月七／貞德這類卡） | **畫面中央什麼都沒有**：`ContactsNotice` 設了「正在載入高模一對一互動」，但同一段程式把街區的 overlay 收起來，H 面板又要等場景就緒才建，所以那行字沒有地方顯示 | **過門檻，這次補上**：`S.PrivateLoading`（轉圈＋同一句話）掛在視埠上，就緒／失敗／中途離開都收掉（`Street private: her high model ready after %.1f s`）。報不出比例（每一步長短差太多），所以只有轉圈，沒有編出來的百分比 |
| 讀卡器進 1 對 1（複製已載入的模型） | 進場約 6 s、夥伴再 4 s、就緒共約 **9–10 s** | 讀卡器的條子（載入配對角色／準備配對動畫）＋進場後畫面上就有她與面板 | 本來就有，不動 |
| 1 對 1 換服裝 | — | H 面板的提示字（`OutfitLoadingText`，使用者 2026-11-07 補的，衣服穿上前一直留在畫面上） | 本來就有，不動 |
| 街區存檔（一格） | **0.08 s**（flush 61 ms＋copy 19 ms） | — | 門檻內，**不加** |
| 街區讀檔（換地圖重開） | 沒量（要整個重開） | movie loading screen（`OKStreetSocialSaves.inl`，2026 年因為「看起來像當掉」才加的） | 本來就有 |
| 街區進場（角色載入中 N/11） | 每張卡幾秒，11 張要一兩分鐘 | 畫面上的 `角色載入中 4/11；載好的會先出現，可以先走動` | 本來就有真實 `N/M`，不動 |

實拍：`Saved/ClothesBusyCheck/busy_street_one_on_one_20261127.png`（中央「正在載入高模一對一互動；返回後繼續原街區。」）。

## 取消與失敗都收得乾淨（2026-11-27 查過一遍）

每一條新加的條子都有人收，沒有一條會一直轉下去：

| 條子 | 怎麼收 | 查法 |
|---|---|---|
| 整理服裝卡清單、整理人物卡清單（讀卡器） | `OKBusy::FScope` 用 `MakeShared` 綁在兩個 lambda 上，最後一個 lambda 死掉就 `End`：視窗沒了（`!IsValid(Self)`）、結果過期（generation 不符）都一樣會收 | 看程式：兩條路的提前 return 都在 lambda 內，scope 跟著消滅 |
| 卡片牆「正在整理人物卡清單…」那行字 | `bCardScanInFlight` 改成在每次 `ScanAndShow` 開頭先設 false：**換到不用背景掃描的來源（遊戲目錄）時，舊的掃描不會把那行字永遠留在畫面上**（2026-11-27 補的，原本的寫法會留） | 程式；那行字只在牆是空的時候出現 |
| 套用服裝卡／匯出服裝卡／轉換服裝卡 | `OKBusy::FScope` 的 `ON_SCOPE_EXIT`；失敗時條子收掉、畫面上寫原因 | 2026-11-26 實跑過：一次缺 mod 的套用失敗後 `busy=-`，缺的 mod 列在畫面上 |
| OK Studio 的載入框（開場景、儲存場景） | `BeginStage` 後緊跟 `ON_SCOPE_EXIT{EndStage();}`，中間每個 `return false`（沒在跑、拍圖失敗、寫檔失敗）都走得到 | 程式；`Depth` 回到 0 框就收起來 |
| 街區進 1 對 1 的載入字 | 就緒、失敗、`IsFinished()`、模式不見了都在 `TickPrivate` 收掉，`FinishPrivate`（離開鍵、Esc、控制通道）再收一次 | **2026-11-27 實跑過**：`/private {"girl":2}` 之後馬上 `/private {"off":true}`，畫面回到街區、面板寫「已退出高模一對一互動」，中央的載入字不見了，沒有留下轉圈 |

## 2026-11-27 的第二輪盤點：讀卡器其餘按得到的動作（e-testpaths）

第一輪量的是已經知道會久的那些；這一輪把剩下八個 handler 連它們**轉出去的那一層**一起讀過，判定「真的缺條子」還是
「重活在別處、那邊已經有」。**八個裡七個本來就有或本來就不該有，缺的只有一個**：

| 動作（handler） | 重活在哪 | 判定 |
|---|---|---|
| 詳細編輯 › 套用（`OnApplyProperties`） | `RunAppearanceRequest` → `FOkSession::AppearanceRequest`，在執行緒池上 | **真的缺，這次補上**：原本畫面上只有一行「正在產生外觀與可保存資源…」，沒有條子。條子掛在 `RunAppearanceRequest` 裡，所以它的每個呼叫者（詳細編輯的套用、外觀搜尋、預覽）都有；ok-extract 這個 action 不報步驟，所以走 marquee ＋ 步驟名，不編百分比 |
| 載入一般語音（`OnLoadSpeech`） | 自己在遊戲執行緒上讀索引 | **先只記下來**：已經有計時行（`General speech catalog load (game thread)`），這台機器沒有語音庫、量到 0.00 s／0 句。遊戲執行緒上跑完的工作畫不出會動的條子，要先搬執行緒——照交代不為了加條子去動執行緒 |
| 載入遊戲來源（`OnLoadGameSource`） | `BeginAnimationPreparation` | 本來就有：「準備配對動畫」／「載入動作」／「整理動畫清單」 |
| 載入男角（`OnLoadPartner`） | `LoadPartnerFromPath` | 本來就有：「載入配對角色」 |
| 選遊戲場景（`OnGameSceneSelected`） | 同上那條動畫準備路徑 | 本來就有，自己只動選單 |
| 開啟卡片資料夾（`OnOpenCardFolder`） | `UseCardDirectory` → `ScanAndShow` | 本來就有：「整理人物卡清單」（真實 `%d/%d`，第一輪搬到工作執行緒的那條） |
| 詳細編輯開關（`OnEditShapes`） | 只翻一個版面旗標 | 一瞬間，不加 |
| 進入工作室（`OnEnterOkStudio`） | `UOKStudioGame::Start`，之後讀卡器的 UI 整個讓位 | 不是條子能蓋的範圍（和「進入1對1互動場景」同一類）；Studio 自己的載入框接手 |

補上那條的收尾：`FScope` 用 `MakeShared` 綁進背景與回遊戲執行緒的兩個 lambda，所以成功、失敗、視窗已經不在了都會收掉；
快的那種（`catalog`）在條子等的那半秒內就做完，不會閃一下。

**2026-12-23：只讀的請求不再上條。** 開卡後畫面上會掛「套用外觀·產生外觀與可保存資源」十幾到三十秒。那不是在套用什麼，是捏人介面（kk／kks）在讀姿勢、視線、社團、性格的下拉清單（`maker_preview_catalog`），而且**每次啟動、每換一套介面、每換一種性別都重讀**。
- `RunAppearanceRequest` 裡 `catalog`（款式目錄）、`properties`（屬性頁的數值）、`maker_preview_catalog`、`eye_overlays`（瞳孔頁的疊加圖清單）四種只讀的請求一律不上條：人已經畫好，沒有東西在等它們，而且它們填的面板自己會寫「讀取中」與秒數。真正會改卡的動作照舊。
- 清單讀過一次就留在 `Saved/AppearanceEditor/cache/maker-preview-*.json`（這是安裝共用的資料，不是每張卡的），來源檔的大小或時間變了才重讀：13～30 秒變成幾毫秒。
- 超過 0.5 秒的請求在 log 寫 `OK appearance request: action=… N s bar=0|1`，之後再看到不明的條先查這一行。

## 2026-11-28 的第三輪：真的把一個長動作搬開了（e-cardload）

第二輪留下的那一條待辦是「**在遊戲執行緒上跑完的長動作畫不出會動的條子，要先搬執行緒，不是加一行
`Begin`**」。這一輪挑了一個做完：**另存新檔（`OnSaveApng`）寫卡那一段**。

### 候選怎麼挑的（先量，再挑）

把讀卡器所有「重 I/O 的處理函式」掃了一遍（按「重活次數×是不是已經走 async×有沒有條子」分類），然後實測：

| 候選 | 量到 | 判定 |
|---|---|---|
| 另存新檔（`OnSaveApng`）寫卡 | **0.874 s**（C000，38.5 MB 的 OK 卡） | **搬了**。它在擷圖完成回呼裡，而那個回呼在遊戲執行緒上（它接著就 `SetIsEnabled(true)`）。更糟的是：擷圖自己的兩條條子已經收掉、`保存服裝資源` 那條還沒開始，所以那 0.87 秒畫面上**連條子都沒有** |
| 存成 KKS 卡（`OnSaveKks`） | **0.05 s**（同一張 37 MB 卡） | 不搬。我上一輪在註解裡寫的「tens of megabytes」**是錯的**：`PlainCardPng` 先把 APNG 影格與 `ok*` 區塊剝掉，寫出去的是 9.4 MB 的純卡，成本不跟來源卡大小走。註解已更正 |
| 另存新卡（身材／名稱）（`OnSave`） | 沒量 | 不動。它寫的是整張卡（沒剝），**但現在的 DUI 畫面接不到它** —— 只有 legacy UMG gallery（`-LegacyReader`）與回歸測試綁它。使用者感覺不到的東西不是這一輪的目標 |
| 切換介面（`OKReaderScreen`） | 註解寫 >0.5 s，**但 2026-11-28 第六輪量到的是 0.15 秒以下**（見那一節） | **搬不走**：那是 UMG 建頁面，必須在遊戲執行緒上。不過既然量到在門檻內，就沒有要搬的理由 |
| 拍人物視圖 | — | 留著：擷圖要 render thread 往返；編碼那半本來就在工作執行緒上 |

### 搬之前查了什麼（thread-local 與遊戲執行緒約束）

- **留在遊戲執行緒**：`SetIsEnabled`、`RestoreAnimationAfterCapture`、`FinishPortableSave`、`InspectorText`、`ScreenNote`
  —— 都吃 UObject／UMG。
- **搬得動**：`FKKAnimatedPng::BuildOkCardPreview`（合 APNG）與 `UKKCardWriter::SaveWithEdits`（寫檔）。
  依據不是猜的：KKCard 模組只連 Core／CoreUObject／Engine／ImageWrapper，`KKCardWriter.cpp` 裡
  `FOkSession`／`ok_*`／`gamefs`／`thread_local`／`GEngine`／`GetWorld` **一個都沒有**；而
  `IKKDeferredCardPreview` 的契約原文就要求實作「must support copies of a card and concurrent save workers」。
  所以 `ok.root`／`PackScope` 那類 thread-local 的坑在這條路上不存在 —— 這點特意查過，因為那正是同一晨在別處踩到的坑。
- 改完之後 `bApngCaptureInFlight` 與 `SetIsEnabled(false)` **仍然撐到寫完為止**，與原本一致；只是現在那段時間
  條子上有「寫入 APNG 卡」。

### 量到的前後差別

同一張卡（C000，38.5 MB）。UE 的 log 每行都帶幀號，所以「遊戲執行緒當時有沒有在跑」是量得出來的：

| | 存檔視窗內最慢的一段 | 幀數 | 等效 |
|---|---|---|---|
| 搬之前 | 0.717 s | **1** | **1.4 fps** —— 畫面不重繪，所以條子不可能會動 |
| 搬之後 | 8.048 s | 480 | **59.6 fps** —— 整個視窗沒有一段卡住 |

寫卡本身：`APNG card write (worker): saved=1 seconds=0.874`，從工作執行緒印出來的（這行是這次新加的，
以後要量不用再經過信箱往返）。

### 沒拿到的證據（要寫清楚）

`busy=寫入 APNG 卡` 那一行 **我沒抓到**。`busy=` 要靠 `ok.ReaderScreen tab` 取樣，而每次取樣光是起一個
行程就 ~1 秒，和 0.874 秒的視窗同一個量級；兩輪（16 次與 40 次取樣，後者還用了兩條錯開的輪詢）都只抓到前面的
`拍人物視圖`／`編碼人物視圖`。條子覆蓋到寫卡那一段是靠 `WriteBusy` 這個 `MakeShared<FScope>` 綁進背景與回
遊戲執行緒兩個 lambda 保證的（成功、失敗、視窗沒了都收得掉），**不是靠實拍**。要實拍得找一張寫卡要好幾秒
的卡（C049 是 156.6 MB，按比例推算約 3.5 秒），但它得先載入 3D，那超過一段 20 分鐘的 slot。

## 2026-11-28 的全面掃查：用「前進幾幀」找凍格，結論是搬不動了（e-cardload）

上面那個量法不只能驗收，也能當**搜尋工具**：不要猜哪個 handler 慢，把讀卡器開起來跑一輪真實操作
（載入 3D → 身子→衣服→配件→角色資訊→設定／介面→Mods→人物卡總欄），再把 log 裡**所有**「間隔 ≥ 0.25 s
而 fps < 25」的空檔排出來。這輪 1903 行帶幀號的 log，遊戲迴圈開始之後只找到**三筆**，而其中只有一筆是真的凍住：

| fps | 長度 | 幀數 | 在哪裡 | 判定 |
|---|---|---|---|---|
| **1.8** | 0.562 s | **1** | `ApplyLighting` 的 log 與下一幀 `OK progressive material replace` 之間，即 **載入 3D 裡的一個幀** | 真的凍住，**但搬不走**（見下） |
| 4.6 | 6.7 s | 31 | 兩次 `OKControl /widget` 之間 | **不算**：那是持續低幀率，不是某一呼叫卡住 |
| 7.0 | 15.5 s | 108 | 同上 | **不算**，同上 |

### 那一筆 0.562 s 為何搬不走

它落在 `FinishPreparedPreview` → `AKKPreviewActor::LoadSession` 裡，那一段在做的是**建 Unreal 的顯示資源**
（mesh、texture、material、元件）—— UObject 與 render resource 的建置本身就必須在遊戲執行緒上，和 `切換介面`
（UMG 建頁面）是同一類。所以這裡**沒有「再搬一個」可做**；要再快只有分幀，而專案已經在做這件事：

- 材質已經是漸進的（`OK progressive material replace count=4 pending=62`，一幀換幾個）。
- `NativeTick` 裡三個 prewarm 都是為了把成本搬出「第一張卡的載入」：動畫目錄（~0.6 s）、
  材質 stand-in 父體（~0.4 s）、OK 卡的共用 clip 清單（~0.27 s）—— 都已經改成空閑時先跑。

剩下的 0.562 s 要再小，得把 `LoadSession` 的顯示建置也切成跳幀分段（像材質那樣），那是設計改動，
**不是搬一個動作到工作執行緒**。

### 用這個量法要防的一個坑：視窗沒在前景時 UE 會降幀

上表那兩筆「持續 4.6／7.0 fps」極可能是 **視窗沒有 focus 時的 editor 降幀**，不是任何一個呼叫卡住。
分辨的方法：**看是「一個幾百毫秒的空檔裡只前進 0～1 幀」，還是「持續幾秒、幀數按比例穩定增加」**；
前者是阻塞，後者是整體就是慢。量前後對比時兩次要讓視窗處於同一種狀態，否則數字不能比。
（2026-11-28 搬寫卡那一次沒被污染：搬完最慢那一段是 59.6 fps，表示那個視窗當時是滿速在跑的。）

## 載入 3D 的顯示建置要不要再切細？量完是不要（2026-11-28，e-cardload）

上一節留下的那筆 0.562 s，下一步看起來是「把 `LoadSession` 切成跳幀分段，每幀建一部分」。
評估的結論是：**它已經是分段的，而且切更細量過是淨負的**。這條線在這裡收尾。

### 一、分幀已經在那裡，而且調過

`AKKPreviewActor` 有 `BeginSessionLoad`／`ContinueSessionLoad`（`LoadSessionBatch`，一次一個部件），
`UOKCharacterController::TickPreviewPreparation` 每幀花 `OK_PART_BUDGET_MS` 毫秒或 `OK_PART_STEPS` 個部件就讓給 Slate。
預設 **200 ms／64 個** 不是隨便定的，是 2026-11-26 在**打包版**上量過三輪的結果
（`Docs/CARD_OPEN_PERF_20261117.md` §十六之五）：

| 預算 | 幀數 | 遊戲執行緒 | 使用者等的總時間 |
|---|---:|---:|---:|
| 25 ms／8 個（舊預設，切得最細） | 14 | 878 ms | **2569 ms** |
| 100 ms／32 個 | 3 | 674 ms | 2466 ms |
| **200 ms／64 個（現在）** | **1** | **515 ms** | **2268 ms** |

所以「切細一點讓條子會動」的代價是使用者**多等 300 ms**、遊戲執行緒**多花 363 ms**，
而那段時間畫面上除了條子也沒別的可看。這是量過的取捨，不是猜的。

### 二、那 0.562 s 是**編輯器的**數字，使用者走的路不是這樣

上一節那筆 0.562 s／1 幀是在**編輯器**量的。編輯器的遊戲執行緒在這段由每部件的
`NewObject<UMaterial>` shader 編譯與漸進式材質主導，而那些是 `#if !WITH_EDITOR` 抽掉的（ERROR_LOG 2026-11-25），
**所以編輯器的幀數對這件事沒有意義**。打包版（stage `StudioCardPerf1125a`，C001，84 個部件）同一段是：

| 這一段在做什麼 | 時間 | 幀 |
|---|---:|---:|
| `FlushAsyncLoading(301)`（301 個排隊套件） | **128 ms** | 1 |
| 第一個部件之前（cooked 共用材質準備） | 79 ms | 0 |
| **84 個部件全部建完** | **204 ms** | 4 幀（14／80／61／50 ms） |
| `FinishPreparedPreview` 裡的 `studio` 步 | 98 ms | 0 |

部件建置按類別：配件 58 個共 110.6 ms、頭部 15 個 43.1 ms、身體 2 個 18.5 ms、衣服共 9 個 31.6 ms。
**最貴的單一部件是 16 ms**（臉）。也就是說這一段本身已經分得很細，而且已經分成四幀；
**剩下最大的一塊反而不是部件建置**，是 `FlushAsyncLoading` 的 128 ms，而那是 UE 的套件載入，不是我們能切的段。

### 三、「半建好的狀態會不會被看到」—— 已經擋住了，而且正是為了這件事

分段期間那個 Actor 做了三件事：spawn 完立刻 `SetActorHiddenInGame(true)` 與 `SetActorTickEnabled(false)`，
存在 `PreparingPreview` 而**不是** `PreviewActor`（`PreviewActor` 只在 `FinishPreparedPreview` 裡指派）。
所以相機、MCP、使用者點擊走的那條路看到的始終是舊角色或沒有角色，不會是半成品。閘已經在用：

- `OKCharacterMCP.cpp` 的 `Busy()`、拖放卡片、`TickAutoSequence`、三個 prewarm、鄰居預載全部檢 `PreparingPreview`。
- `PreparingPreviewGeneration != LoadGeneration` 時直接 `Destroy()`（換卡、關頁都清掉）。
- `OKGalleryClothing` 的 `Retirable` 把 `PreparingPreview` 排除，不會被當成廢角色回收。

這也是為何「再切細」不是正確性問題，而是純粹的成本問題：要擋的那些早就擋住了。

### 四、結論與剩下真正可做的一件小事

不要再切。打包版這一段已經是四到五幀、每幀 50～130 ms，條子在這個視窗裡**有四次重繪的機會**；
要再分會讓使用者總共等更久。剩下唯一值得做的一件是：部件建置現在已經數得出「第 N 個／共 84 個」
（`OK progressive part 28-29/84`），所以那四幀的 `建立顯示` 可以從 marquee 改成**真比例**，而不是編的。
這是一行 `OKBusy::Progress` 的事，與分幀無關。

## `建立顯示` 改成真比例，這條線就做完了（2026-11-28，e-cardload）

上一節說剩下值得做的那一件，做了：載入 3D 的顯示建置本來是 marquee，現在是**真的比例**。

- `AKKPreviewActor::SessionLoadPartsDone()`／`SessionLoadPartCount()`（新的兩個讀出）把「已建幾個部件／共幾個」
  公開出來，數字是 session 自己的 `PartCount()`，不是估的。
- `TickPreviewPreparation` 每幀建完一批就 `OKBusy::Progress(LoadBusyId, done/total, TEXT("建立顯示"))`。
- 五個 setup stage 不計在分母裡：它們全部在第一批裡跑完，加起來不到一毫秒。

條子走得**不平均**，而這是真的：第一批要付 setup、cooked 共用材質與 UE 的 `FlushAsyncLoading`
（打包版 128 ms），所以第一步停在兩三個部件的位置約 0.2 秒，後面就快。寧可不均勻也不要編一個
好看的數字 —— 條子的意義是讓人知道還要多久，編的比例比 marquee 更差。

### 實機看到的

- 標本：`busy=載入3D 3.1s 0.92 建立顯示`。是**真的小數**，不是 `-`（marquee）也不是 1.00。
- 條子有沒有機會走：把預算調到一幀一個部件（`OK_PART_BUDGET_MS=1 OK_PART_STEPS=1`）量，
  十五次載入每次都是**一個部件一幀**（最長那次 83 個部件／83 幀／0.556 s），所以比例在那個視窗裡
  寫了 83 次，畫面也重繪 83 次。出貨的預設（200 ms／64）是打包版四批，比例跳 **0.01 → 0.39 → 0.77 → 1.00**。
- **沒拿到的寫清楚**：我只捕到**一個**中間值。`busy=` 要靠 `ok.ReaderScreen tab` 取樣，每次光起一個行程就約 1 秒，
  而這個視窗即使調到一幀一個部件也只有 0.5 秒；十六條平行輪詢也只是每次捕到隨機一點。
  「從 0 走到 84」是由上面那個 83 次重繪與 `OK progressive part N-M/84` 的逐批讀出支持的，不是逐幀實拍的。

### 這條線已經做完，後人不必再查

讀卡器的「有沒有不會動的條子」這件事，從 11-27 到 11-28 跑完了五輪：

| 輪 | 做了什麼 | 結果 |
|---|---|---|
| 一、二 | 把讀卡器所有按得到的動作盤一遍、量每一個幾秒 | 超過 0.5 秒的都上了條子 |
| 三 | 另存新檔寫卡搬離遊戲執行緒 | 存檔視窗最慢那一段 **1.4 fps → 59.6 fps** |
| 四 | 用「前進幾幀」全面掃查還有哪裡凍格 | 只剩一筆（載入 3D），其他「慢」是視窗沒 focus 的降幀 |
| 五 | 評估那一筆能不能再切 | **不該動**：已經分四幀，切更細讓使用者多等 300 ms |
| 五之二 | `建立顯示` 改真比例 | 本節 |

所以：**不要再找「下一個要搬執行緒的長動作」，讀卡器這邊沒有了**。新加的長動作繼續照「超過 0.5 秒就上 `OKBusy`」
與上面那個量法做就好。

**最重要的一條教訓：編輯器的幀數對「載入會不會凍格」這件事沒有意義。** 編輯器的遊戲執行緒在部件建置
這段由每部件的 `NewObject<UMaterial>` shader 編譯與漸進式材質主導，而那些是 `#if !WITH_EDITOR` 抽掉的。
我第四輪在編輯器量到 0.562 s／1 幀，差一點就照這個數字去改架構；重量打包版是 204 ms／4 幀，
而最大的一塊是 UE 的 `FlushAsyncLoading`，根本不在我們的程式裡。**要講使用者感覺得到的事，就要在打包版上量**
（`Tools\run_card_reader_development.lua -Stage <名稱|newest>`）。

## 2026-11-28 的第六輪：三套 UI 各查一遍（e-reader-ui2）

前五輪都是在**一套**畫面上做的。讀卡器現在有三套 UI（`Docs/READER_UI_SETS.md`），而條子是畫在
`UOKReaderScreen` 上的，所以「有沒有條子」這件事每一套要分開問。

| 套 | 條子 | 怎麼查的 |
|---|---|---|
| `classic`（預設） | **有** | `DUI/Reader/ReaderScreen.dui` 有 `Busy`／`BusyText`／`BusyBar`；實拍 `Saved/Reports/busy-classic-20261128.png`（`拍人物視圖（3 秒）`，DreamGUI 預設的藍色 marquee 在走） |
| `swiss` | **有** | `DUI/ReaderSwiss/ReaderScreen.dui` 同樣三個節點，條子另外上了瑞士的色（軌道 20% 墨、填色全墨）；實拍 `Saved/Reports/busy-swiss-20261128.png`（`編碼人物視圖（3 秒）`） |
| `legacy`（舊 UMG） | **沒有，一條都沒有** | `OKBusy::Current` 只有 `UOKReaderScreen::TickBusy` 在讀，而 legacy 根本沒有那個畫面（`Sets()` 裡它連 `Content` 都沒有）。實機按 `載入3D`（log 確認 `OK load3d result ok=1`）畫面上什麼都沒出現 |

legacy 不是完全沒有回饋：`UOKCharacterController::ScreenNote` 的定時字還在（例如開卡時的
「正在打開 C000.png」），但那是**一行定時 8 秒的字，不是進度**——工作兩秒或三十秒它都長得一樣。
**這一輪沒有替 legacy 補條子**：它在 `Sets()` 裡的定位是「最早的 UMG 畫面，留著做對照」，
替它加一層新的覆蓋層就不再是對照了。要不要補是使用者的決定，條件與做法記在這裡。

### 差點改錯的一件事：marquee 每個週期會整段滑出軌道

查 swiss 的時候，一張截圖裡條子是空的（軌道在、填色不在），看起來就是「瑞士那套把 marquee 改壞了」。
**不是。** `UDreamProgressBar` 的 marquee「一個週期把填色從近邊外面帶到遠邊外面」，所以每 1.5 秒裡有一段時間
它整段在軌道之外，單張截圖抓不到。連拍八張，暗色樣本是 2／2／32／15／15／15／7／4 —— 32 就是
`MarqueeFraction = 0.25` 的滿幅。**一張截圖不能用來判 marquee 有沒有在走，要連拍。**
（中間為了分辨，臨時把填色改成紅色重編過一版，確認填色一直在畫；已改回出貨的墨色。）

### 這一輪量到的數字

用新的 `Tools\lua\lua.exe Tools\tests\log_stalls.lua <game.log>`（把上面那個「前進幾幀」的量法做成工具）。

| 動作 | 最慢的一段 | 判定 |
|---|---|---|
| 換 UI set（載入角色之後，classic↔swiss 來回三次） | **0.15 秒以上的停頓一個都沒有** | 門檻內。`UOKReaderScreen::SwitchTo` 的 `OKBusy::FScope` 因此從來不會顯示，這樣是對的。**文件之前寫「切換介面 >0.5 s」，這一輪量到的不是** |
| 切頁（臉型／全身／全部屬性／角色／物理／人物卡，六頁走一遍） | swiss 0.19 s／1 幀；classic **0.363 s／0 幀**（接著是 `FlushAsyncLoading(460)`） | 都在門檻內，**不加**。classic 那筆離 0.5 秒不遠，之後頁面再長要重量 |
| 載入 3D | 0.386 s／1 幀，在 `OK progressive material replace` | 和第四輪在編輯器量到的 0.562 s 同一處，結論一樣：編輯器特有、不動（見上面那一節） |
| 另存新檔（拍視圖→編碼→低模） | — | 三條接力沒有斷：`拍人物視圖 0.1s → 2.5s`、`編碼人物視圖 1.0s → 3.1s`、`產生低模 0.6s`、`busy=-`。classic 與 swiss 都這樣 |

順帶一提，量的時候有兩筆「持續 15 fps、十幾秒」的視窗：帧數是按比例穩定增加的（195 幀／12.8 秒），
那是視窗沒有 focus 的降帧，不是任何一個呼叫卡住。工具的 `frames` 欄就是為了分辨這個。

## 剩下的限制

**在遊戲執行緒上跑完的工作畫不出動態條子**：UI 這段時間根本不重繪。`FinishLoad3D` 的顯示建立（實測約 0.3 s，開卡那一段才是大頭）與掃完卡片牆後的 `SelectIndex(0)` 仍在遊戲執行緒上。要讓它們也有會動的條子，得先把工作搬開，不是加一行 `Begin`。**2026-11-28 照這條做過一次**（另存新檔的寫卡那段，見上面第三輪）：量到搬之前那 0.717 秒內只前進 1 幀（1.4 fps），搬之後整個視窗最慢的一段也有 59.6 fps。剩下這兩個還沒搬；`切換介面` 則是搬不走的那一類（UMG 建頁面），不過第六輪量到它在 0.15 秒以下，門檻內。

**`legacy` 這一套完全沒有條子**：條子畫在 `UOKReaderScreen` 上，而 legacy 沒有那個畫面（第六輪）。

**載入3D 沒有真百分比**：ok-extract 的 `progress.rs` 目前只有封卡那條路在填（`wear_into`）。開卡那條路要填就得在 `extract.rs` 的階段上加 `progress::step`，而讀卡器會同時有背景預熱在開別的卡，共用那一個全行程插槽會互相蓋掉——要做得先讓插槽分執行緒。先給步驟名與 marquee。

## 驗證

`ok.ReaderScreen tab`（或 MCP 的 `ui_exec`）現在多印一欄 `busy=`，列出**所有**正在跑的動作（條子只顯示最新的那一個，而且要過半秒）：

沒有動作在跑時是 `busy=-`。2026-11-24 在 F 的讀卡器裡點一次服裝卡縮圖，每秒查一次拿到的：

```
busy=套用服裝卡 2.3s 0.16 封裝：把卡片缺的共用資源複製進去
busy=套用服裝卡 4.7s 0.62 封裝：把卡片缺的共用資源複製進去
busy=套用服裝卡 6.9s 0.62 嚴格檢查：確認這張卡自己開得起來
busy=套用服裝卡 9.3s 0.97 寫入卡片
busy=載入3D 1.5s - 讀卡片、組出她的模型      ← 交棒，條子沒有斷
busy=-
```

`載入3D` 那一筆的比例是 `-`（報不出），所以它走 marquee；交棒是靠「套用服裝卡」那一筆在 `OnLoad3D()` **之後**才收掉（`ON_SCOPE_EXIT`），不然中間會閃一下沒有條子。
