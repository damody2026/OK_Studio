# 直接啟動讀卡模式

雙擊專案根目錄的 `CardReaderDevelopment.cmd`，即可啟動可操作的讀卡遊戲視窗，不必先開 Unreal Editor 或進入 CrowdRoom。預設1600×1000；選卡後按「加载3D」進入人物預覽。人物載入後可用A＋左鍵噴水槍、R清除。

使用 `Tools/ok_engine.ps1`／`ok.engine_root()` 選出的引擎（`C:\portable\OpenKoikatsu` 為 `D:/PhysX/UE5.8`，見 [DUAL_LINE_DEVELOPMENT.md](DUAL_LINE_DEVELOPMENT.md)）的 `UnrealEditor.exe -game`，明確指定Template_Default及OpenKoikatsuGameMode。這是開發版啟動器，仍需要目前引擎與已編譯專案模組；不是獨立封裝的exe。編輯器模組與引擎不符時會先自動重編（`-NoBuild` 跳過），不修改Crowd啟動器或永久設定。

預設使用目前專案設定的KKS根目錄與卡片資料夾。啟動子程序前清除本輪自動載3D／指定卡的環境控制，開啟正常卡片清單；環境只作用於此啟動流程。

## 可選參數

```bat
CardReaderDevelopment.cmd -CardDirectory "C:\My Cards"
CardReaderDevelopment.cmd -StreetHeroines
CardReaderDevelopment.cmd -StreetHeroines -- -CharacterMCP "-CharacterMCPCard=C:/path/card.png"
CardReaderDevelopment.cmd -WindowWidth 1920 -WindowHeight 1080
CardReaderDevelopment.cmd -EngineRoot "E:\PhysX\UE5.8"
CardReaderDevelopment.cmd -DryRun
```

`-CardDirectory`指定 APNG／獨立內嵌資源卡片資料夾，僅作啟動時初始來源；之後可在介面改成 KKS 遊戲目錄。沒有內嵌或同名 okpreview 資源的原生 KKS 卡，請用 KKS 遊戲目錄模式。`-DryRun`僅檢查入口檔案與列出參數，不開遊戲。`--` 之後的參數原樣轉給 UnrealEditor（例如 `-CharacterMCP`、`-CharacterMCPCard=`、`-CharacterMCPDir=`，以人物編輯器 MCP 自動載卡與截圖）。日誌與啟動紀錄（PID／DLL／參數）位於 `Saved/Logs/CardReader`；缺少引擎、DLL或卡片目錄時會顯示錯誤，cmd保留視窗以便閱讀。

最後覆核：讀卡遊戲視窗持續 Responding=True，日誌確認載入0939與OpenKoikatsuGameMode，未出現Fatal error或Unhandled Exception。啟動器與文件相符；本輪沒有新增修正。

## APNG／KKS 來源切換

重啟 `CardReaderDevelopment.cmd`，在讀卡清單頂部選「APNG 內嵌資源卡片」或「KKS 遊戲目錄卡片」。APNG 目錄可直接填 `C:/portable/OpenKoikatsu/Saved/APNGCards`，按「載入此 APNG 目錄」；選卡再按「加载3D」。回到讀卡清單即可切换來源，APNG 目錄會被記住。

第三個來源「街頭女主角卡片」直接開 `Content/CharacterCards/StreetHeroines`（街頭模式女主角的 okLb 圖庫卡），不覆寫記住的 APNG 目錄；切回「APNG 內嵌資源卡片」會回到記住的目錄（沒有就用 `CrowdAPNG`）。`-StreetHeroines` 讓讀卡器一開就在這個來源（與 `-CardDirectory` 互斥）；背景預熱也會把這個資料夾加進 `--also`，中途切過去開卡同樣走快取。

同一張未修改的 APNG／portable 卡、同一服裝重開時重用模型；更新卡檔或外部原型包、換服裝會重新載入。第一次仍需建立 Unreal 資源，不能一概宣稱所有 APNG 都比 KKS 快。A＋左鍵噴射、R 清除；水槍性能與實測限制見 `Docs/PAINT_PERFORMANCE284.md`。

## 新版 OK 卡的 APNG 預覽

存成 OK 卡（原卡沒有舊式 okPv 資源）或「另存 APNG 新卡」時，卡片預覽圖是 APNG（768×1024，無限循環）：

1. 原卡圖 3 秒：原卡片影像等比縮放置中，四周補與視圖相同的灰底（0.18 線性灰，sRGB 118）。卡片已是舊的 OK 卡 APNG 時，取它的第一幀。
2. T-pose 正面、側面、背面各 1 秒：擷取前角色切到 T-pose，等骨架更新後才量外框（T-pose 手臂較寬），拍完恢復原本的動作／Studio 動畫／走路。

2026-10-17 以 `ok.ExportApngCard` 實測 C030：acTL 4 幀、無限循環，fcTL 延遲 3/1、1/1、1/1、1/1 秒，768×1024 RGBA；第一幀為原卡圖置中，三視圖為 T-pose。一般存檔需要先載入這張卡、這套服裝的 3D 才會拍；沒載入 3D 時保留原卡圖。第一幀仍是一般 PNG，只讀靜態圖的程式（包括原遊戲）看到的是原卡圖。APNG 區塊在 Rust 依基礎函式庫重做 OK 卡時原樣保留。批次匯出用 `ok.ExportApngCard`（`OK_APNG_SOURCE_CARD`、`OK_APNG_OUTPUT`）。程式：`FKKAnimatedPng::BuildOkCardPreview`／`FitCardImage`、`OKCardPreviewCapture::BeginTPoseViews`；自動化測試 `OpenKoikatsu.APNG.OkCardProfile`。

大小與速度（同日第二輪）：
- 各幀以 zlib 等級 9 壓縮（`GetCompressed(-9)`），三視圖的 sRGB 轉換與壓縮移到工作執行緒平行做，遊戲執行緒只負責拍攝。C030 四幀 548/792/759/792 KB → 494/621/584/623 KB，合計 2.89 → 2.32 MB（−20%）。
- 原卡圖以 Catmull-Rom 雙三次放大（含 alpha 合成），比雙線性銳利。
- 讀卡器選卡時只同步解第一幀，其餘幀在工作執行緒解碼，回到遊戲執行緒時以世代號確認仍是同一張卡才建貼圖（`AnimatedPreviewGeneration`）；測試用 `DecodeRemainingPreviewFramesNow` 同步補完。
- 未採用：改存 RGB（再省約 7%，需自寫編碼器）、只存差異區域的 delta 幀（讀取端要合成）。

## 載入速度（OK 卡）

**前提：開卡不用磁碟快取，而且不會再開。** 每次開卡都是冷讀取，效能目標就是冷讀取時間本身。
`oklib::session_cache_location()` 只在設了 `OK_LIBRARY_CACHE` 時才回傳目錄；2026-10-28 的 `70d8a21c7`
關掉了預設值，理由是**多程序正確性**（轉卡時多個工作程序平行跑，磁碟上的衍生貼圖與同名暫存檔會互相覆寫；
而嚴格開卡要能證明卡片自己帶的資料夠用，不能被舊快取蒙混過關），不是效能。使用者 2026-11-17 的決定是
永遠不要開這個快取、改去優化冷讀取。衍生貼圖與程式庫掃描的磁碟快取同樣只在設了 `OK_LIBRARY_CACHE` 時才有。

目標：OK 卡載入 3 秒內、原作 KKS 卡 5 秒內，換服裝同樣。做法是把原生端每次開卡的固定成本壓低：

- **冷開卡的實測分佈**（2026-11-17，`Saved/Reports/card-open-perf-20261117/`）：全新程序、無任何快取，
  OK 卡原生約 1.0–1.4 秒，原作 KKS 卡第一張約 6–8 秒、之後每張新卡約 2–4 秒。
  UE 側（`OK_LOAD_PROFILE=1` 的 `OKCARD_PROFILE`）第一張卡約 520 毫秒，幾乎全是一次性的材質 parent 載入
  （`cooked_role`）；**第二張之後只剩約 50–60 毫秒**。所以開卡時間基本上全在原生端，不在 game thread。
- **背景預熱（已停用，2026-10-19）**：`Tools/run_card_reader_development.lua` 不再開 `ok-card-warm` 行程，也不設 `OK_WARM_PRIORITY`；讀卡器開卡時自己建。`ok-card-warm` 仍可手動執行（用法見其檔頭），但它填的是磁碟開卡快取，而那個快取預設沒有（見本節開頭的前提），所以只有自己設了 `OK_LIBRARY_CACHE` 才有意義。以下兩條同理，只在手動設定 `OK_WARM_PRIORITY` 並自行啟動預熱行程時才有作用。
- **優先請求**：讀卡器在清單選卡、按載入時，把卡片路徑追加到 `OK_WARM_PRIORITY`。預熱行程每建完一筆就重讀，先以一般優先權建最新請求卡片的所有服裝。
- **不重複建置**：讀卡器開一筆未快取的卡時也會認領；若預熱行程正在建同一筆，就等它完成（最多 30 秒）再讀快取。本行程自己的認領不會等待。
- **行程內預熱**：讀卡器開啟時背景呼叫 `ok_prewarm`（`FOkSession::Prewarm`），先建好清單、mods 目錄、GUID 索引、StripAll、UncensorSelector／MaterialEditor manifest、H 配對表等記憶化，第一張卡不必再付這些成本。
- **mods 樹掃描只做一次**：每個 zipmod 的 manifest、GUID、覆寫清單依「封存檔世代」記憶（函式庫內的檔案以邏輯鍵，其它以路徑＋大小＋修改時間，`gamefs::zip_memo`）；卡包只在它於 `mods/` 底下提供內容時才改變這些記憶的鍵（`mounted_pack_mods_identity`）。
- **純影像轉換快取**：法線轉換、遮罩、疊圖、翻轉等以來源內容雜湊記住結果（`png_transform_cache`，1 GiB），換服裝與共用原版貼圖的卡直接重用。

量測：`OK_PROFILE=1` 印出各階段時間與 `SPOT`（熱點累計時間／次數）；`ok-card-open-bench --sequence LIB CARD[@OUTFIT] ...` 在同一行程依序開卡（不讀寫快取），可量換卡／換裝的真實成本。遊戲內以 `OK_LOAD_PROFILE=1` 加 `OK_AUTO_SEQUENCE="~8,C066,@1,C068"`（`~N` 閒置 N 秒、`@N` 換服裝、其他為卡名）自動操作，日誌有 `OKGUI_SEQ done ms=` 與 `OKGUI_LOAD total_ms=`。

- **背景變體不擋前景**：讀卡器在載入後預建的穿脫狀態變體（半脫等），在行程內以背景、可被前景開卡搶先的方式建（使用者下一張卡優先）。有 `OK_WARM_PRIORITY` 時則改以 `卡片<TAB>服裝<TAB>S0,..,S8` 寫進優先清單交給預熱行程，再等快取出現（`ok_session_cache_ready`）。
- **UE 端**：貼圖快取存未壓縮 mip（上限 RAM/8，1–8 GB），遊戲執行緒建貼圖不再 LZ4 解壓；貼圖解碼最多 16 條執行緒；逐幀建構每幀 25 ms；共用配對表與動作目錄在啟動時預熱。`OK_LOAD_PROFILE=1` 另印 `OK progressive part ... ms=` 與 `OKCARD_PROFILE progressive ...`（貼圖／材質／骨架網格）。

未快取時的原生開卡（2026-10-17 第二輪）：
- **mods 視圖切換便宜化**：卡包會改變 zip 清單（每張新卡一個視圖）。清單目錄改為合併每個 zip 已記住的條目（只複製勝出者，0.5→0.13 秒）；MaterialEditor 區段、StripAll、無修正來源以 zip 為單位記住（函式庫記錄的 zip 內容不變，以路徑記）。
- **函式庫回退條目惰性讀取**：函式庫記錄的 zip 條目若內容需從真實 zip 讀，`by_index` 不再立刻解壓，等真正讀取才解（只看檔名的掃描原本會把整個 zip 解一遍）。
- **原作卡**：安裝目錄的 GUID 索引一次建好（`tree_guid_index`），真實 mods 樹的走訪結果在目錄監看未報變更前重用（`watched_tree_zips`）；`card_zipmods` 1.2→0.03 秒。讀卡器在兩種來源模式都預熱基礎函式庫（原作卡也是從函式庫開），並預建安裝目錄的 GUID 索引。
- **頭部基礎貼圖、無修正 bundle 與網格、眼部翻轉**在行程內記住。
- **原生開卡時讀卡器限 15 fps**（`OKThrottleForNativeOpen`），進入 UE 建構時恢復：不限幀時渲染搶走開卡需要的 CPU（同條件 8–12 秒→5–7 秒）。
- 手動執行 `ok-card-warm --also <目錄>` 可一併預建 KKS 安裝目錄的 `UserData/chara/female`、`male`，原作卡與 OK 卡走同一個開卡路徑（`open_card_like_reader`）。

第三輪（物件平行抽取）：
- **物件預取**：清單階段一結束，就依卡片資料預測頭髮、配件、衣物、上衣附屬部件要抽的 (zip, entry, 搖動)，在背景執行緒以相同的穿脫狀態與開關先跑 `meshes_for_entry_shake`；主執行緒同時做基礎 bundle、身體、臉、無修正，物件迴圈到時直接取結果（還沒好就等）。鍵與原本的記憶鍵完全相同，預測錯只是白做；萃取結束前一定等背景工作做完（`PrefetchGuard`），不會晚於卡包卸載。`OK_NO_ENTRY_PREFETCH=1` 可關閉對照。
- **像素運算**：身體上色改為按列平行、顏色轉換移出迴圈；BC1/BC3/BC7 大貼圖按區塊列分段平行解碼。結果逐位元相同（`ok-card-open-bench --compare LIB CARD...` 比對新開結果與快取條目）。
- **背景開卡讓路**：讀卡器內的穿脫變體預建標為背景（`ok_set_thread_background`），前景開卡進行中時它在階段邊界放棄並釋放卡包掛載。
- **卡片體型在工作執行緒套用**：原生 session 的體型值與 UE 讀到的卡片值不同時，原本在遊戲執行緒 `ApplyShapes`（0.3–0.6 秒），改在工作執行緒開卡後就 `ApplyShape`。

第四輪：
- 預取也涵蓋原版頭髮欄位、沒有 KKEx resolve 的配件欄位；命中時直接交出結果、不再複製一份到執行緒記憶（網格含貼圖位元組，一份數十 MB）。
- 函式庫記錄的 zip 內容不變：zip 清單簽章（掛著同一卡包時）、各 zip 的清單條目與 GUID 都以路徑記住，新視圖只處理新增的 zip；toon ramp 以 zip 為單位記住。
- 量測工具（同機在跑完整編譯）：未快取原生 2.96–3.8 秒（C087 2.96、C093 3.00、C030 3.24）。

遊戲內冷快取實測（第三輪，負載 63%）：C058 4.6 秒、C093 4.6、C087 5.1、C044 5.5、C020 6.1、重卡 C071 7.4、行程第一張 8.0；量測工具中原生最小值 2.9–3.9 秒（C071 5.1）。

實測（2026-10-17，RTX 5090／32 執行緒，同機另有遊戲在跑）：已快取的 OK 卡換卡 2.1–3.7 秒、換裝 1.8–2.0 秒；55 個部件的重卡首次 6–7.6 秒、再次 3.2 秒。未快取的卡仍是單執行緒原生轉換：熱機行程約 2–6 秒、行程第一次約 10–12 秒，原作卡 8–11 秒。

## 載入速度實驗開關（2026-10-17 第五輪，預設全部關閉）

> 2026-10-18 結論：目標改為「新版 OK 卡第一次被載入、沒有任何快取」的速度。以這個目標看，本節的方法都不算有效：嵌入成品（方法 1、8）與 memo（方法 3–5）本質上是把快取放進卡片；原始貼圖、預算、鄰卡預建對第一張沒有作用；材質共用在一輪實測中第一張少約 0.9 s，但在雜訊範圍內。第六輪（下一節）的預熱與重複工作移除，對第一張約 −0.4 s。後續工作改看下方「沒有快取的第一次載入」。

九個方法都做成環境變數開關，預設行為不變。旗標全關時，原生開卡結果與修改前的建置逐位元相同（`ok-card-open-bench --compare`，含帶卡包的 C031）；memo 重播的結果也逐位元相同。

| 開關 | 方法 | 做法 |
|---|---|---|
| `OK_RAW_TEXTURES=1` | 2 去 PNG 中介 | 管線內的貼圖改用 `OKRAW\0\2\0`＋寬高＋LZ4 RGBA（`teximg.rs`）；所有讀取端（Rust、`ok_raw_texture.h`、KKTextureRuntime／KKRuntimeMaterial）兩種都收。寫成檔案的輸出仍是 PNG。開卡快取鍵含此旗標。 |
| `OK_CARD_BAKED=1` | 1、8 卡內嵌開卡成品 | `ok-card-bake LIB OUT [--outfits first\|all] [--codec lz4\|zstd:N] CARD...` 把開卡快取條目寫進卡片的 `okBk` chunk（`cardbake.rs`）。條目以內容切塊（`chunk_spans`）共用，同卡各服裝的身體、臉、頭髮只存一份。快取鍵計算時去掉 `okBk`／`okMm`，烘焙前後的卡共用同一個鍵。 |
| `OK_CARD_MEMO=tex,res,mesh` | 3、4、5 卡內嵌中間結果 | `ok-card-bake --memo KINDS [--no-open]` 把開卡時用到的記憶結果寫進 `okMm`（`memosnap.rs`）。tex＝貼圖轉換與 texel 解碼，res＝mods 目錄視圖與 GUID 索引，mesh＝物件網格。開卡時重播，只做剩下的組裝。 |
| `OK_MATERIAL_DEDUPE=1` | 6 材質共用 | 編輯器下每個部件都會新建 UMaterial 並 PostEditChange。改為以「圖形簽章」（運算式屬性，本身物件以序號、執行期貼圖以來源內容雜湊＋取樣設定代表）查已完成的相同材質，命中就直接用（`KKMaterialDedupe.cpp`，最多 768 個）。 |
| `OK_PART_BUDGET_MS`、`OK_PART_STEPS` | 7 部件建構節奏 | 原為每幀 25 ms、最多 8 個部件。量測顯示骨架網格建構每張卡只有 11–17 ms，移到背景沒有意義；真正的成本是分散在多幀，所以改為可調整每幀預算。 |
| `OK_PRELOAD_NEIGHBOR=1` | 9 鄰卡預建 | 讀卡器閒置時，把清單中顯示中卡片的下一張以載入時的條件開卡，再隱藏建好角色（`OKGalleryNeighbor.cpp`）。載入該卡時直接換上，只跑 FinishPreparedPreview。它排在穿脫變體預建之前。 |

原生量測（`ok-card-open-bench`，各 4 次取最小，同機另有遊戲與模擬器，CPU 約 74%）：

| 變體 | C044 | C058 | C087 | 卡片增加 |
|---|---|---|---|---|
| 原本（PNG） | 3.85 s | 3.27 s | 3.08 s | — |
| 原始貼圖 | 2.96 | 2.87 | 2.77 | — |
| memo tex | 2.34 | 1.98 | 2.09 | +24–36 MB |
| memo res | 3.64 | 3.22 | 3.10 | +3 MB |
| memo mesh | 3.04 | 2.80 | 2.62 | +13–23 MB |
| memo 全部 | 2.03 | 1.63 | 1.68 | +34–46 MB |
| 烘焙（第一套，LZ4） | 0.10 | 0.17 | 0.11 | +21–29 MB |
| 烘焙（第一套，zstd 3） | 0.10 | 0.16 | 0.12 | +17–25 MB |
| 烘焙（全部服裝） | 0.14 | 0.22 | 0.14 | +26–87 MB（4 套 26 MB，7 套 50–69 MB） |

載入時間與卡片大小總表：
- 秒數：「原生開卡」是量測工具 C044／C058／C087 的平均；讀卡器四欄是遊戲內 C030–C033 的實測。
- 大小：同一組四張測試卡的平均，原本 15.5 MB。
- 「—」表示沒做遊戲內實測（量測工具已顯示不如同類變體）。

| 變體 | 原生開卡 | 讀卡器第一張 | 依序下一張 | 換裝 | 再開 | 卡片大小 | 倍數 |
|---|---|---|---|---|---|---|---|
| 原本 | 3.40 | 6.73 | 6.89 | 3.62 | 3.41 | 15.5 MB | ×1.00 |
| 原始貼圖 | 2.87 | 7.44 | 6.77 | 4.48 | 2.68 | 15.5 MB | ×1.00 |
| 材質共用 | 3.40 | 5.82 | 6.81 | 3.24 | 1.60 | 15.5 MB | ×1.00 |
| 部件預算 250 ms | 3.40 | 6.90 | 7.22 | 3.19 | 2.76 | 15.5 MB | ×1.00 |
| 鄰卡預建 | 3.40 | 7.96 | 1.25 | 4.44 | 4.37 | 15.5 MB | ×1.00 |
| memo tex | 2.14 | — | — | — | — | 47.9 MB | ×3.10 |
| memo res | 3.32 | — | — | — | — | 18.5 MB | ×1.20 |
| memo mesh | 2.82 | — | — | — | — | 30.0 MB | ×1.94 |
| memo 全部 | 1.78 | 6.25 | 5.93 | 3.84 | 3.22 | 60.4 MB | ×3.91 |
| 烘焙第一套（LZ4） | 0.13 | 3.61 | 2.93 | 4.02 | 3.00 | 45.6 MB | ×2.95 |
| 烘焙第一套（zstd 3） | 0.13 | — | — | — | — | 41.8 MB | ×2.70 |
| 烘焙第一套（原始貼圖） | 0.14 | — | — | — | — | 52.7 MB | ×3.41 |
| 烘焙全部服裝 | 0.17 | 3.91 | 3.19 | 2.01 | 2.85 | 66.7 MB | ×4.32 |
| 烘焙全部＋材質共用＋預算 | 0.17 | 2.58 | 2.65 | 1.63 | 1.63 | 66.7 MB | ×4.32 |
| 不增大卡片：原始貼圖＋材質共用＋預算＋鄰卡 | 2.87 | 7.10 | 1.06 | 3.49 | 2.01 | 15.5 MB | ×1.00 |
| 全部（烘焙全部＋原始貼圖＋材質共用＋預算＋鄰卡） | 0.15 | 3.16 | 0.73 | 1.36 | 1.95 | 78.2 MB | ×5.06 |

卡片大小與原本新版 OK 卡比較（括號為倍數）：

| 變體 | C030 | C044 | C058 | C087 | 平均倍數 |
|---|---|---|---|---|---|
| 原本 OK 卡 | 7.1 MB | 6.5 MB | 32.9 MB | 8.8 MB | ×1.0 |
| 烘焙第一套（LZ4） | 31.8（×4.5） | 35.2（×5.4） | 62.0（×1.9） | 34.9（×4.0） | ×4.0 |
| 烘焙第一套（zstd 3） | 28.4（×4.0） | 31.1（×4.8） | 59.3（×1.8） | 32.5（×3.7） | ×3.6 |
| 烘焙第一套（原始貼圖） | 37.8（×5.4） | 41.8（×6.5） | 66.3（×2.0） | 33.9（×3.9） | ×4.4 |
| 烘焙全部服裝 | 33.0（×4.7） | 75.6（×11.7） | 93.4（×2.8） | 59.8（×6.8） | ×6.5 |
| 烘焙全部服裝（原始貼圖） | 39.0（×5.5） | 93.0（×14.3） | 106.0（×3.2） | 60.2（×6.8） | ×7.5 |
| memo tex | 32.5（×4.6） | 35.1（×5.4） | 69.3（×2.1） | 32.9（×3.7） | ×4.0 |
| memo res | 10.1（×1.4） | 9.5（×1.5） | 36.0（×1.1） | 11.9（×1.3） | ×1.3 |
| memo mesh | 23.6（×3.3） | 21.7（×3.3） | 56.1（×1.7） | 21.9（×2.5） | ×2.7 |
| memo 全部 | 46.2（×6.6） | 47.3（×7.3） | 79.2（×2.4） | 43.2（×4.9） | ×5.3 |

遊戲內測試卡（C030 7.1、C031 21.6、C032 26.1、C033 7.0 MB）：烘焙第一套 31.8／51.2／69.4／29.8 MB（×2.4–4.5），烘焙全部服裝 33.0／84.4／87.2／62.1 MB（×3.3–8.8），再加原始貼圖 39.0／96.0／101.7／76.2 MB（×3.9–10.8），memo 全部 46.2／45.5／108.3／41.6 MB（×2.1–6.6）。增加的量大致固定（一套服裝約 20–40 MB），所以本來就帶卡包的大卡（C058、C031、C032）倍數較小。

遊戲內（讀卡器 `-game`，空快取、不開預熱行程，序列 `C030,~8,C031,~8,C032,~8,C033,~8,@1,~8,C030`，每變體 2 次平均，同樣負載，單位秒）：

| 變體 | 第一張 C030 | 下一張 C031–C033 平均 | 換裝 @1 | 再開 C030 |
|---|---|---|---|---|
| 原本 | 6.73 | 6.89 | 3.62 | 3.41 |
| 原始貼圖 | 7.44 | 6.77 | 4.48 | 2.68 |
| 材質共用 | 5.82 | 6.81 | 3.24 | 1.60 |
| 部件預算 250 ms | 6.90 | 7.22 | 3.19 | 2.76 |
| 鄰卡預建 | 7.96 | 1.25 | 4.44 | 4.37 |
| memo 全部 | 6.25 | 5.93 | 3.84 | 3.22 |
| 烘焙第一套 | 3.61 | 2.93 | 4.02 | 3.00 |
| 烘焙全部服裝 | 3.91 | 3.19 | 2.01 | 2.85 |
| 烘焙全部＋材質共用＋預算 | 2.58 | 2.65 | 1.63 | 1.63 |
| 不增大卡片：原始貼圖＋材質共用＋預算＋鄰卡 | 7.10 | 1.06 | 3.49 | 2.01 |
| 全部（烘焙全部＋原始貼圖＋材質共用＋預算＋鄰卡） | 3.16 | 0.73 | 1.36 | 1.95 |

結論：
- **烘焙是首次載入最有效的一項**：原生 3–4 s → 0.1–0.2 s，讀卡器 6.7–6.9 s → 2.6–3.6 s。代價是卡片每張多約 20–90 MB，存全部服裝也只比第一套多一些，而且換裝同樣變快。memo 系列在大小與速度上都不如烘焙；其中只有 res 很小（+3 MB），但只省約 0.15 s。
- 原始貼圖原生省 0.2–0.9 s，但遊戲內被貼圖準備與傳輸抵銷，效益不明顯，而且快取每筆多約 16%。
- 材質共用以來源內容比對，同卡內就有約六成命中，再開同一張卡約九成；再開快 1.0–1.8 s，換裝也快。簽章每張卡約 0.05–0.19 s。
- 預算加大對換裝與再開有幫助（約 0.4–0.6 s），首次載入沒有差別，因為那時瓶頸是原生開卡。
- 鄰卡預建：依序瀏覽時下一張 0.2–0.7 s。重卡（C032）8 秒閒置不夠建完，但開卡快取已在背景補好，仍降到 2–4 s。代價是多佔一個角色的記憶體，而且穿脫變體延後，所以換裝和回到前一張沒有加速。
- 烘焙後一張卡剩下約 2.6 s，大約是：工作執行緒 0.85 s（其中貼圖準備 0.5–1.0 s）、UE 部件 1.4 s（材質 0.25–0.63 s）、收尾 0.45 s（臉手 0.1–0.2 s、動畫目錄 0.04–0.25 s）。
- 31 次遊戲內實測中有一次當機（`Saved/Crashes/UECC-Windows-B5EABC28…`，TaskPrivate.cpp:80「Deadlock detected」，Foreground Worker #0，呼叫堆疊經過 Renderer／RenderCore）。發生在第一張卡載入完 1 秒後，當時正在跑漸進式材質替換（pending 129→112），穿脫變體預建也剛開始。這輪新增的程式當時都沒有作用：材質共用與原始貼圖是關的，鄰卡預建在那一版不支援卡片資料夾模式，log 裡沒有任何一行 `OK neighbor`。
  - 用 WinDbg 附的 cdb 解 minidump，堆疊全部在引擎裡：`FRDGBuilder::FAsyncDeleter` 的 task 釋放 RDG 配置 → `FSceneExtensionsUpdaters::End` → `Nanite::FEditorSceneExtension::FUpdater::End()` 等待非同步建置繪製清單的 task → task 系統判定 deadlock。
  - 這個 scene extension 只存在於編輯器建置，讀卡器是 `UnrealEditor -game` 所以會遇到。
  - 處理：`Config/DefaultEngine.ini` 的 `[ConsoleVariables]` 設 `r.Nanite.Editor.DrawLists.AsyncUpdates=0`，改在 render thread 上直接建，沒有 task 可等；角色是骨架網格，不受影響。
  - 解法：`cdb -z UEMinidump.dmp -y "srv*<cache>*https://msdl.microsoft.com/download/symbols;D:\PhysX\UE5.8\Engine\Binaries\Win64" -c ".symopt+0x40;.ecxr;kn 50"`，再用 `dps <物件位址>`＋`ln <vtable>` 認出物件類別。

實測工具：`ok-card-bake`、`ok-card-open-bench`（含 `--compare`）。遊戲內用 `OK_LOAD_PROFILE=1`，`OKCARD_PROFILE progressive` 列多了 `dedupe_hits/misses/ms`，鄰卡另有 `OK neighbor preload worker/ready/hit` 記錄。

### 第一張卡（2026-10-17 第六輪，預設啟用，輸出不變）

讀卡器剛啟動後載入的第一張 OK 卡，逐段拆解後處理每個行程「第一次才有」的成本，以及重複做的工作：
- **替代材質預熱**：漸進式材質用的三個替代材質（`M_Preview*`），原本要等它們的 shader map 才能進入收尾，第一張卡空等 13 幀、0.38 s。讀卡器閒置時先載入並送出編譯（`AKKPreviewActor::PrewarmPreviewMaterialParents`）。
- **共用動畫清單預熱**：OK 卡的動作選單要列出匯入的共用片段，第一次列出會在遊戲執行緒同步載入這些資源，約 0.27 s。改在閒置時先載入（`FOkSession::ImportedSharedClipNames`），量測為 0.27 s → 0.4 ms。
- **貼圖準備**：不再先在單一執行緒逐張做 SHA1 並複製。改為就地讀取 session 的位元組，以「長度相同再逐位元組比對」合併同內容的貼圖（80 張，避免重複解碼）；大張優先、每張一個工作項目平行解碼；解碼後的像素直接成為 mip 頂層，不再複製（`OKPrecacheRuntimePngView`、`ExtendEncodedMipChain`）。解碼部分約 0.25 s。
- **縮圖解碼略過資料 chunk**：選卡時的縮圖解碼略過 `okLc`（卡包）、`okBk`、`okMm`，不再讓 libpng 讀過、檢查數十 MB 的資料。
- **手勢不重算**：載入收尾會把左右手設回「跟隨動作」，原本因此整個姿勢重算一次（約 0.15 s）。關閉一個本來就沒開的手勢覆寫不會改變任何骨骼，現在直接略過（`AKKPreviewActor::SetHandShape`）。
- **mod 與體型一次套用**：載入時先套卡片的 mod，骨骼 mod 一變就用 session 原本的體型值重建一次體型；接著再用卡片的體型值重建一次，各約 0.12 s。卡片的體型值確實和 session 不同（身體 5–7 個滑桿，最多差 1.4），所以第二次一定要做，第一次則是多餘的。新增 `ok_editor_apply_mods_shape`（`editor_mods::apply_with_shape`，UE 端 `FOkSession::ApplyEditorModsAndShape`）：孕肚設定不會改變任何頂點時，只設骨骼 mod，體型用卡片值建一次；有孕肚要套時照原順序。ignored 測試 `mods_then_shape_once_equals_two_steps` 用 C030、C031、C033、C044 各兩組滑桿驗證，結果和原本兩步逐位元組相同。
- `OK_LOAD_PROFILE=1` 的 `OKGUI_PROFILE` 收尾步驟拆得更細（`face_*`、`animation_*`），工作執行緒另印 `OKGUI_WORKER physics/mods/shape` 與 `OK texture precache`。

實測（嵌入全部服裝＋材質共用＋預算的卡 C030，同機 CPU 54–93%，有其他 session 的遊戲與 cook 在跑）：
- 第一張：2.79 s → 2.47／2.76／2.67 s，`OKGUI_LOAD` 2.34–2.61 s。
- 各段：替代材質空等 0.38 s → 0；`animation_clip_sources` 0.27 s → 0.4 ms；`face_hand` 0.15 s → 0.4 ms；貼圖輸入 247 → 80 張，解碼約 0.25 s；mod＋體型 0.25 s → 0.17–0.19 s。
- 總時間省得比各段加總少，是因為同時段負載較高，部件建構和材質變慢了（材質 0.41 s → 0.58 s）。
- 原本的卡（無實驗開關）同時段 7.75–8.07 s，高負載下無法和先前的 6.7 s 直接比較。

剩下的主要成本：材質建立 0.4–0.6 s（含 finalize 0.15–0.23 s）、部件貼圖建立 0.25–0.34 s、工作執行緒 0.5 s（貼圖解碼 0.25–0.28 s、mod＋體型 0.17–0.19 s）、建立替代材質並送出編譯 0.25 s、每張卡重建共用骨架 0.08–0.14 s。

### 新版 OK 卡未快取首載（2026-10-18 第七輪，`OK_FIRSTLOAD`；A2、A3、B1、C3、C1 預設開啟）

只看「讀卡器新開、開卡快取是空的、第一次載入一張新版 OK 卡」。開關 `OK_FIRSTLOAD=A2,A3,B1,C2,C3`、`all` 或 `none`（UE 端 `AKKPreviewActor::FirstLoadOption`、Rust 端 `first_load_option`，各讀一次）。沒設時等於 `A2,A3,B1,C3`（Rust 端預設 A2、A3，UE 端預設 B1、C3）；設了就整個取代預設。C1 是 `OK_MATERIAL_DEDUPE`，預設開，設 `0` 關閉。A3 的「卡包新增的檔案贏得項目」這條路徑，手邊的卡都跑不到（`added_zips=0`），改用 `list::tests::layered_view_equals_full_merge` 驗證：隨機產生 200 組檔案與清單，分層目錄在 get、get_slot、項目數上都和整份合併相同。

| 代號 | 做法 | 位置 |
|---|---|---|
| A1 | 身體／臉／道具三段平行 | 沒做：道具需要身體鏈的輸出（body_texs、head_full_skel），臉和身體共用 `seen_meshes`、`authored_fbs` 的可變狀態 |
| A2 | 一張卡開啟時的 `push_meshes` 呼叫先記下（`PushBatch`），等所有道具、頭髮、服裝都走完，再一起平行跑每個網格的骨架與貼圖轉換，最後照呼叫順序輸出 | lib.rs `PushCtx`、`PushBatch`；細節見下方「A2 第二版」 |
| A3 | 掛上卡包後不重新合併整份 mods 目錄，沿用預熱時的目錄，只另存卡包新增檔案贏得的項目（分層目錄） | list.rs `layered_catalog`、`ChaListCatalog::base` |
| B1 | 貼圖解碼和 mod／物理在工作執行緒上同時跑 | OKGalleryWidget.cpp StartLoad3D |
| C1 | 材質共用（既有開關） | KKMaterialDedupe.cpp |
| C2 | 貼圖用 `CreateTransient` 帶入 mip0，只補其餘層 | KKTextureRuntime.cpp `CreatePackedTexture` |
| C3 | 先顯示替代材質，最終材質的編譯每幀送出約 3 ms | KKPreviewLoading.cpp |
| C4 | 打包版讀卡器走預先 cook 的共用材質（不需要執行期編譯） | KKPreviewRuntimeMaterials.inl，見下 |
| C5 | 打包版材質準備（解碼＋mip）各貼圖平行 | KKRuntimeMaterial.cpp `OKCaptureRuntimeMaterials` |
| C6 | 有共用母材質實例的部件不再從 PNG 建貼圖、不做 UE 端預解碼（2026-10-31 起編輯器讀卡器也適用，預設開） | KKPreviewActor.cpp `BuildSessionPartRange`、`PrecacheTextureJobs` |

原生輸出驗證：`ok-card-open-bench --compare`（新增 `OK_BENCH_PREWARM=1` 先跑讀卡器的預熱；`OK_BENCH_DUMP=<dir>` 寫出兩份位元組）在 A2＋A3 下，C030–C033 與基準逐位元組相同。

遊戲內實測（`UnrealEditor -game`，每次新行程＋空快取，順序 C030 → C032，變體交錯，各 3 輪，base／C1／best 6 輪；同機有其他 session 的建置與遊戲，CPU 負載變動很大）。「載入」= `OKGUI_LOAD`（看得到角色），「最終」= 從開始載入到最後一個最終材質換上；「UE 端」= 減去工作執行緒原生開卡時間，比較不受負載影響。都是中位數（括號內為最小值），單位秒：

| 變體 | C030 載入 | C030 最終 | 原生開卡 | UE 端載入 | UE 端最終 | 貼圖建立 | 送出編譯 | C032 載入 | C032 最終 |
|---|---|---|---|---|---|---|---|---|---|
| base | 6.52 (5.74) | 9.57 (8.71) | 3.82 | 2.70 | 5.75 | 0.35 | 0.69 | 9.27 (7.95) | 11.29 (9.39) |
| A2 | 7.62 (6.96) | 10.80 (9.95) | 4.60 | 3.02 | 6.09 | 0.41 | 0.70 | 11.24 (10.19) | 12.70 (11.69) |
| A3 | 6.15 (4.54) | 9.15 (7.50) | 3.79 | 2.16 | 5.16 | 0.21 | 0.64 | 7.44 (7.33) | 8.81 (8.74) |
| B1 | 5.71 (5.55) | 8.91 (8.43) | 3.49 | 2.35 | 5.43 | 0.31 | 0.63 | 8.36 (7.94) | 9.77 (9.27) |
| C1 | 5.33 (4.98) | 6.76 (6.28) | 3.56 | 1.79 | 3.16 | 0.25 | 0.24 | 8.85 (8.44) | 10.15 (9.63) |
| C2 | 6.48 (4.77) | 9.61 (8.24) | 3.97 | 2.46 | 5.64 | **0.48** | 0.53 | 9.37 (6.98) | 10.73 (8.26) |
| C3 | 6.29 (5.41) | 10.06 (9.41) | 4.74 | 1.73 | 5.73 | 0.23 | 0 | 10.51 (7.92) | 12.57 (9.77) |
| all（A2,A3,B1,C2,C3＋C1） | 7.26 (4.13) | 9.12 (5.84) | 4.71 | 2.54 | 4.41 | **1.11** | 0 | 11.05 (7.26) | 12.95 (8.78) |
| **best（A3,B1,C3＋C1）** | **4.58 (4.34)** | **6.28 (6.14)** | 3.31 | **1.23** | **2.94** | 0.19 | 0 | 8.89 (8.14) | 10.68 (9.83) |

結論：
- 有效：**C1** 讓最終材質提早最多（UE 端最終 5.75 → 3.16 s）；**C3** 把送出編譯的 0.6–0.7 s 從首次顯示移開（UE 端載入 2.70 → 1.73 s），但最終時間不變；**B1** 讓貼圖解碼和 mod 重疊（約 −0.3 s）；**A3** 讓分層目錄只花 8 ms，原生端約 −0.1～0.2 s。
- 無效：**A2** 沒有可量到的效益：每次呼叫的網格少、貼圖轉換本來就不是瓶頸。**C2** 反而讓貼圖建立變慢（C032 0.67 → 1.38 s），這也是 `all` 輸給 `best` 的原因。
- 讀卡器第一張（C030）：best 讓載入 6.52 → 4.58 s（−30%）、最終 9.57 → 6.28 s（−34%）。第二張新卡（C032）的原生開卡占大頭（6–7 s），省得較少（載入 9.27 → 8.89 s、最終 11.29 → 10.68 s）。

改成預設後（未設任何開關），同樣的量測跑兩次：C030 載入 4.11／3.76 s、最終 5.84／5.32 s；C032 載入 6.99 s、最終 8.54 s（另一次原生開卡被負載拖到 13.5 s，不列入）。

#### A2 第二版：跨呼叫批次與 sRGB 查表（2026-10-18）

第一版只在單次 `push_meshes` 呼叫內平行，量不到效益。原因是一次呼叫平均只有 1.8 個網格，C032 的 25 次呼叫都是這樣。

改法：
- **跨呼叫批次**：每次呼叫先在原處做過濾與去重（`seen_meshes`），把輸入存成 `PushCtx`。等整張卡的道具、頭髮、服裝、副服裝都走完，`PushBatch::flush` 一起平行跑全部網格的骨架與貼圖轉換，再照呼叫順序輸出。
- **骨架快照**：服裝那一輪會改到身體骨架（衣物動態加骨），所以批次裡的呼叫保存當時的身體與頭部骨架副本。
- **其他執行緒狀態**：`ACC_PLACE` 改成 `rig_mesh` 的明確參數；衣物狀態和 profile 覆寫在工作執行緒上重新套用。
- **sRGB 查表**：法線圖轉換和「線性轉 sRGB」原本每個通道都呼叫一次 powf。輸入只有 8 位元，改成 256 格的表，結果逐位元組相同。C032 的 RoadKillOut 法線圖從 960 ms 降到 365 ms。

驗證：`ok-card-open-bench --compare` 比對 24 張卡，預設與 A2 都和基準逐位元組相同：
- C030–C033
- StreetHeroines 6 張
- CrowdAPNG 6 張
- 另外從 KKS 轉的 8 張新 OK 卡

`OK_A2_TRACE=1` 會印出每個網格的耗時。

遊戲內首載（未快取，交錯 3 輪，中位數）：

| | C030 載入 | C030 最終材質 | C032 載入 |
|---|---|---|---|
| 原預設（A3,B1,C3＋C1） | 3.36 s | 5.58 s | 4.96 s |
| 原預設＋A2 | 3.11 s | 4.77 s | 4.61 s |

所以 A2 也改為預設。查表本身在原生端讓 C032 從約 3.9 s 降到約 3.4 s，兩種設定都有這個效果。

A3 的「卡包新增檔案」路徑：從 KKS 卡轉出的 8 張新 OK 卡，卡包最大 5 MB，掛上後一樣是 `added_zips=0`。OK 卡帶的 mod 內容是以錄好的資源形式提供，不會變成新的 zip，所以實際開卡不會走到那條路徑；那條路徑只靠上面的隨機測試驗證。

#### 切換動畫（2026-10-18）

`OK_AUTO_SEQUENCE` 新增兩種步驟：`#N`／`#文字` 選動作選單第 N 項，或第一個包含該文字的項目；`#?` 列出所有選項。

2026-10-23 再加兩種：`!指令` 執行主控台指令（cvar、`startfpschart`／`stopfpschart`、`HighResShot 1`；經 PlayerController，所以截圖指令有效），`^B:DX:DY` 以滑鼠按鍵 B 拖動相機（1 旋轉、2 高度／距離、4 平移；360 約轉半圈），`^0:N` 滾輪 N 格。例：`OK_AUTO_SEQUENCE="alice,#站立 02,~6,!startfpschart,~9,!stopfpschart,^1:360:0,!HighResShot 1"`，先執行 `t.FPSChart.OpenFolderOnDump 0` 免得每次開檔案總管。

C030 的動作選單有 744 項。量了 Demo（基本、蹦跳、站立、坐姿、躺姿、特殊、H、男性）和 Studio 片段：
- 每次切換從選擇到套用完成約 15–40 ms。
- 第一次用某個控制器也一樣快：準備 4–8 ms、套用 6–11 ms。
- 只有一次「蹦跳」用了 0.46 s；在新行程裡重測同一個首次切換只花 4 ms，那次是機器負載造成的。

新版 OK 卡的切換動畫不需要再優化。

#### C4：打包版讀卡器走 cooked 共用材質（2026-10-18 第八輪）

打包版讀卡器要帶兩個參數：
- `RuntimeMaterialRoot=/Game/IndependentResources/RuntimeMaterials/StreetDisplay24`（當時是 StreetDisplay23）
- `-pakdir=<專案>/Saved/StreetSocial/Build/StreetDisplay24HG.patch`（當時是 StreetDisplay23HG.patch）：街頭用的 patch，`rebuild_street_social_patch.lua` 產生。

不需要新的材質根目錄，也不需要另外 cook：街頭的母材質根目錄（當時 StreetDisplay23，現在 StreetDisplay24）本來就有全部 Koikano 母材質（60 個），patch 裡也有。先前回報「缺 `M_KoikanoSkin`」，其實是沒帶 `-pakdir`，patch 根本沒掛上。

掛上 patch 之後，原本還缺 shader：cooked 母材質的 shader 在 patch 自己的 library `RuntimeMaterialBake` 裡，引擎不會自動開，只有街頭場景會依 manifest 開。現在 `OKPrepareCookedRole` 第一次使用時會開這個 library，依序取：
1. `RuntimeMaterialLibrary=`；
2. manifest 的 `material_library`；
3. 預設 `RuntimeMaterialBake`。

**打包版貼圖準備慢的原因**（`texture_prepare` 2.1–2.8 s，編輯器版 0.4–0.5 s）：打包版的 `CollectTextures`（`#if !WITH_EDITOR`）會先在工作執行緒跑 `FOkSession::PrepareRuntimeMaterials` → `OKCaptureRuntimeMaterials`。它逐張貼圖、循序做這三件事：
- SHA1；
- PNG 解碼；
- 用 double 精度 box filter 建完整 mip 鏈，每個像素都做 sRGB→linear。

這段 C030 要 1.9–2.2 s、C032 要 3.4–3.6 s，編輯器版沒有。新增 **C5**（`OK_FIRSTLOAD=C5`）：先讀完所有部件，各張不同的貼圖再以 `ParallelFor` 平行準備，貼圖順序和預算檢查不變。打包版另外輸出 `OK runtime material capture ms=` 這行 log。

實測條件：
- 執行檔：`Saved/StreetSocial/Build/CardReaderC4_01.cardstage`。自己的 host `Saved/Interaction/CardReaderHostD`，D: 引擎。副檔名不是 `.stage`，所以 StreetSocial.cmd 不會選到。
- 每次都是新行程＋空快取，序列 `~12,C030,~12,C032,~12`，變體交錯各 3 輪。
- base = `OK_FIRSTLOAD=none`；best = `A3,B1,C3`＋`OK_MATERIAL_DEDUPE=1`。

cooked 路徑沒有執行期編譯，「載入」就是「最終」。都是中位數（括號內為最小值），單位秒：

| 變體（打包版） | C030 載入＝最終 | 原生開卡 | 工作執行緒貼圖準備 | 其中材質準備 | UE 端載入 | C032 載入＝最終 | C032 材質準備 |
|---|---|---|---|---|---|---|---|
| base | 7.10 (6.55) | 3.76 | 2.35 | 1.98 | 3.34 | 12.09 (11.96) | 3.57 |
| best | 7.01 (6.64) | 3.62 | 2.33 | 2.05 | 3.40 | 11.17 (10.75) | 3.36 |
| **best＋C5** | **5.02 (4.87)** | 3.42 | **0.58** | **0.34** | **1.60** | **10.27 (8.06)** | **0.57** |

和編輯器 best 比較：

| | 編輯器 best | 打包 best＋C5 | 變化 |
|---|---|---|---|
| C030 載入 | 4.58 | 5.02 | +0.44 s |
| C030 最終 | 6.28 | 5.02 | **−1.26 s（−20%）** |
| C032 最終 | 10.68 | 10.27 | −0.41 s |

C030 的畫面（髮色、服裝、描邊）正確。另外，Template 地圖的天空、格子材質缺 shader，這是原本就有的狀況，和角色無關。

C5 只影響打包版（編輯器讀卡器不跑 `OKCaptureRuntimeMaterials`），街頭場景的群眾材質準備也走同一個函式，但預設不開。

#### C7：編輯器／-game 也走共用母材質（2026-10-19）

使用者反映冷讀卡一直在編 shader。原因是編輯器路徑（讀卡器 `CardReaderDevelopment.cmd`、圖庫、OK Studio、角色編輯都經過 `AKKPreviewActor`）每個部件都 `NewObject<UMaterial>`。卡片的顏色、`_ST`、線寬、陰影色和所有 Unity uniform 都被寫死成 graph 常數，或寫成 Custom HLSL 裡的 `asfloat(0x…)` 字面值，所以每張新卡都會編一批自己的 shader。`OK_MATERIAL_DEDUPE` 只對同一張卡有效。

現在改成在每種版本都用共用母材質的實例（`OKSharedParents()`）：
- **預設**：編輯器與 `-game` 預設開啟，`OK_SHARED_PARENTS=0` 可退回舊路徑；打包版一律開啟。
- **母材質根目錄**：編輯器預設 `/Game/IndependentResources/RuntimeMaterials/StreetDisplay24`，HG 風格用 StreetHG03（2026-10-19 前是 StreetDisplay23／StreetHG02）。也可以用 `RuntimeMaterialRoot=` 或 manifest 指定。
- **著色器**：編輯器載入的是未 cook 的母材質，同一台機器只編一次，之後放在 DDC；不開 cooked shader library。
- **沒有母材質的部件**：沒有對應家族（recipe None）或建立實例失敗時，編輯器改用這個部件自己的 graph，記在 log 的 `own_graph=N`；打包版一樣拒絕整張卡。
- **跳過的舊材質**：有共用材質的部件不再建 native skin 材質，也不再建 overtex 網格段（共用程式自己會畫 `_overtex`）。

踩過的坑：外框殼的三角形繞向。編輯器自己的外框 graph 要反向繞向（`AddOutlineSection` 的 `C,B`，以及 `KKSkeletalBuilder` 的 `ReverseOutline`）；共用 `_Outline` 母材質和打包版一樣，要原始繞向，因為程式自己 cull 正面。第一版沒改這裡，外框殼的外側面整個蓋住身體，角色變成黑色剪影（半透明的眼睛和褲子正常）。現在：
- `AddOutlineSection` 依部件有沒有共用材質決定繞向（`bSourceWinding`）。
- `OKBuildSkeletalMesh` 多一個 `bSourceWinding` 參數，也算進網格快取的 key。

驗證：
- **建立數量**（惠惠，editor -game）：`OKCARD_PROFILE materials=0 material_ms=0.0 own_graph=0`，每種服裝都一樣。
- **對照組**：`OK_SHARED_PARENTS=0` 同一張卡 `materials=56/48 material_ms=118–128`。
- **截圖**：新舊路徑同角度截圖幾乎一樣，也和打包版讀卡器（CardReaderC4_03）一致。

第二個坑（讀卡器 session 回報，jeanne.png 的頭髮在 C7 變成黑紫色，舊路徑是金髮）：
- **原因**：這頂頭髮是 Forge item（`Shader Forge/main_item`），共用母材質沒有給這個家族 `_Outline`，`MakeOutlineMaterial` 回傳 null。但 `AddOutlineSection` 已經先建好外框網格段，沒有材質就畫成引擎預設材質，整個蓋在頭髮上。打包版也會這樣。
- **修正**：先取外框材質；共用路徑的部件如果沒有外框，就不建外框殼。程序網格（`AddOutlineSection`）和骨架網格（`SkelOutline`、臉的外框殼）都一樣。
- **查的過程中一併修正**（`KKRuntimeMaterial.cpp` 的擷取）：
  - `_RampG` 改用角色的 ramp（`V.ramp_png`），不再被材質自己殘留的 ramp 蓋掉，和舊路徑、原作一致。
  - Item 類程式（kind 2／8／9／11）的 `_MainTex` 先取它自己的 shader 貼圖。
  - 灰階 PNG 明確展開成三個色版。
  - 預備貼圖快取鍵升級為 `mips-v4`。
- **診斷工具**：`OK_SHARED_DUMP=<部件名片段>` 會把共用路徑和舊路徑交給該部件的參數、貼圖（平均色、原始尺寸）都寫進 log，也會記每個外框殼用的繞向。
- **驗證**：jeanne.png 共用路徑頭髮像素 (248,235,193)，和舊路徑一樣；大腿的深色帶也一起消失。惠惠沒有變化。

第三個坑（同一頂頭髮，修好顏色後少了黑色輪廓線和髮絲線，變成一整片平塗）：
- **原因**：上一個修正的歸因錯了。`M_ForgeItem_Outline` 其實存在；外框材質沒建出來，是因為擷取時 `Part.Outline` 只看 `_OUTLINE_ON` keyword（另外只對 kind 1／10 例外打開）。舊路徑（`bOutlinable`）只有 kind 2／3／9 看 keyword，其他家族一律畫外框。這頂 Forge main_item 頭髮沒有存 keyword，所以共用路徑判定它沒有外框，舊路徑則畫了。
- **修正**：擷取時 kind 2／3／9 以外都設 `Outline=true`，和舊路徑一致。街頭（`OKCrowdRuntimeScene`）用同一個欄位，快取鍵也含這個欄位，會自動重建。上一個修正保留下來作為保險：真的沒有外框母材質時不建外框殼。
- **另一個坑**：`Saved/Interaction/CardReaderHostD` 的 Plugins／Source 是複製的，不是 junction。改了原始碼要先跑 `Tools/prepare_interaction_runtime_host.lua --host-path <host>` 再編譯；讀卡器還開著時 DLL 會被鎖住，連結會失敗。
- **驗證**：jeanne.png 共用路徑頭髮恢復輪廓線和髮絲線，顏色不變；`OK_SHARED_DUMP` 可以看到每個外框殼用的材質（`OK outline material`）和外框綁定（`OK shared outline dump`）。

#### 外框粗細改用原作頂點程式（2026-10-19）

共用 `_Outline` 母材質的像素程式本來就是從原作 DXBC 轉的，但外框殼往外推多少（線的粗細）是手寫公式：`(d·0.001+0.3)×__OK_OutlineWidth×0.5`（Koikano 是 `(d·0.001+0.6)×…×0.3`），頭髮再加一個「至少 4 像素」的下限。現在推出量改成直接跑原作外框 pass 的頂點程式：
- **產生**：`Tools/generate_runtime_outlines.lua` 也把每個家族外框 pass 的頂點程式轉成 HLSL（`G<家族>OutlineVertexProgram`），連同它自己的 CB 配置、uniform、貼圖表輸出到 `OutlinePrograms.inl`。頂點程式如果用到 `_WorldSpaceCameraPos`、`unity_ObjectToWorld`／`unity_WorldToObject`／`unity_MatrixVP` 以外的引擎值，產生器會直接報錯。
- **執行**：`PrepareRuntimeSharedMaterial` 的外框 WPO 以 Unity 世界座標餵入頂點程式（位置、法線、UV0、鏡頭位置；物件與 VP 矩陣用單位矩陣），輸出位置減掉輸入位置就是推出量。所以 `saturate`、`_linewidthG`、`_LineWidthS`、DetailMask／AlphaMask 的遮罩、`_alpha_a`／`_alpha_b` 等都和遊戲一樣。
- **參數**：頂點程式讀的材質值（例如 `_linewidthG`、`_LineWidthS`）由 `OKRuntimeOutlineLayout` 補進外框 layout，和像素程式的參數一樣綁定。
- **可選的舊算法**：`ok.OutlineApprox 1`（或環境變數 `OK_OUTLINE_APPROX=1`，綁定材質實例時讀取）改回手寫公式和頭髮下限。預設 0，也就是原作。
- **母材質**：新的根目錄是 `StreetDisplay24`／`StreetHG03`，編輯器讀卡器預設用它們。街頭打包版也已換成這兩個根目錄（`Launch/materials.json`，patch `StreetDisplay24HG.patch`）；臉部母材質（22 個 `_Fg`、`M_OKTearLit`）用 `prepare_face_materials.lua` 在新根目錄產生。街頭驗證（`Outline24.stage`，Koikatsu 與 HG 兩種風格）：每位女主的 `Runtime source outlines` 數量和 StreetDisplay23 完全相同，`Runtime foreground eye/brow parents: 22`、淚滴用 `M_OKTearLit`，沒有部件因缺母材質被拒；同角色截圖的線條粗細與舊版相近，略細。
- **舊母材質相容**：StreetDisplay23 以前的外框母材質沒有頂點程式的輸入，也沒有 `__OK_OutlineApprox`。`OKCreateRuntimeSharedMaterial` 只對這些參數放寬「母材質缺參數就失敗」的檢查，其他參數仍然嚴格檢查。
- **診斷**：`OK_OUTLINE_DUMP=1` 會對每個外框實例輸出 `OK outline instance <部件> recipe=… parent=… __OK_OutlineApprox=… _linewidthG=… _LineWidthS=…`。
- **驗證**（jeanne.png，CharacterMCP T-pose，頭部區域深色線條像素，正面／側面）：原作頂點程式 899／780，`OK_OUTLINE_APPROX=1` 為 899／779（main_item 的手寫公式本來就和原作相同），舊路徑 `OK_SHARED_PARENTS=0` 為 828／717；三者頭頂皮膚像素都是 0。惠惠兩種模式只差 11 像素；log 確認近似模式下每個外框實例都綁上了 `__OK_OutlineApprox=1`。
- **遠景**（惠惠，Forge 頭髮，1920×1080 透視 30°，3／8／15 m）：深色線條像素原作 7470／3500／1058，近似（含頭髮至少 4 像素的下限）7474／3572／1111。15 m 時原作的頭髮外框仍有 1–2 像素寬，沒有斷線，所以預設不需要像素下限。

#### 配件動態骨骼套用 DynamicBoneEditor（2026-10-19）

卡片的 `com.deathweasel.bepinex.dynamicboneeditor`（`AccessoryDynamicBoneData`）會依服裝、配件 slot、DynamicBone 的 m_Root 名稱改 FreezeAxis、Weight、Damping、Elasticity、Stiffness、Inertia、Radius。現在開卡時會套到配件的動態骨骼（`apply_dynamic_bone_editor`）。Weight 依 UpdateParticles2 的 `Lerp(1, stiffness, weight)` 寫進剛性及其分布曲線，因為 `DBone` 的結構不能改（OK 函式庫紀錄是 bincode）。jeanne 的辮子（Damping 0.33、Elasticity 0.047）在讀卡器裡下垂了，原卡沉降後和遊戲 dump 的界限差 3 mm 以內。診斷：`OK_DBONE_DIAG=1`，以及 `crowd_native_tests::card_part_settle`。

#### C6：打包版去掉重複的貼圖工作

best＋C5 下，cooked 路徑還有兩段工作和 cooked 材質已準備好的貼圖重複：
- 部件建構時又從 PNG 建一次部件貼圖（`OKCARD_PROFILE progressive texture_ms` 0.2–0.9 s）；
- 工作執行緒的 UE 端 PNG 預解碼（0.24–0.57 s）。

打包版的 `ApplyPartMaterial` 只套 cooked 材質，傳進來的貼圖都不會用到；`MakeOvertexMaterial` 等材質圖建構也只在編輯器存在。所以 **C6**（`OK_FIRSTLOAD=C6`，只在打包版且該部件有 cooked 材質時生效）做兩件事：
- 部件建構不再建貼圖。`Part.Texture` 直接取 cooked 材質綁定的 `_MainTex`；`Part.Overtex`／`Overtex2` 只在 PNG 路徑也會設的部件上，取 cooked 材質的 `_overtex1`／`_overtex2`。
- `PrecacheTextureJobs` 不解碼，log 會寫 `skipped=cooked`。

踩過的坑：第一版把每個部件的 `Part.Overtex` 都設成 cooked 的 `_overtex1`。但眼睛的 `_overtex1` 其實是眼睛層，而 `Part.Overtex` 非空時會加一個 overtex 網格段；打包版沒有它的材質，結果用預設材質蓋住眼睛，眼睛變黑。改成只在 PNG 路徑也會設的地方才設之後就正常了。

驗證：C030、C032 的 C5／C6 截圖逐像素比對，差異和兩次 C5 之間同級，最大 7–16/255，沒有超過 24 的像素。

實測（`CardReaderC4_03.cardstage`，其餘條件同上，bestC5／bestC56 交錯各 3 輪；中位數，括號內為最小值，單位秒）：

| 變體（打包版） | C030 載入＝最終 | 工作執行緒貼圖準備 | UE 端載入 | C032 載入＝最終 | C032 UE 端 |
|---|---|---|---|---|---|
| best＋C5 | 5.08 (5.01) | 0.61 | 1.55 | 9.38 (7.88) | 3.05 |
| **best＋C5＋C6** | **4.74 (4.57)** | **0.47** | **1.14** | **7.53 (7.06)** | **1.39** |

和編輯器 best 比較：

| | 編輯器 best | 打包 best＋C5＋C6 | 變化 |
|---|---|---|---|
| C030 載入 | 4.58 | 4.74 | +0.16 s |
| C030 最終 | 6.28 | 4.74 | **−1.54 s（−25%）** |
| C032 載入 | 8.89 | 7.53 | −1.36 s |
| C032 最終 | 10.68 | 7.53 | **−3.15 s（−29%）** |

打包版剩下的大頭是原生開卡（C030 3.5 s、C032 5.8–6.2 s），UE 端只剩 1.1–1.4 s。

**2026-10-31：C6 擴及編輯器讀卡器並改為預設**（`OK_FIRSTLOAD` 沒設時等於 UE 端 B1、C3、C6）。編輯器的讀卡器（`CardReaderDevelopment.cmd`，`-game`）同樣走共用母材質（`OKSharedParents()`），有母材質實例的部件 `ApplyPartMaterial` 一開始就套實例返回，外框也取共用的 `_Outline` 實例；只有沒有母材質的部件（`own_graph`）才自己建材質圖，它們照舊從 PNG 建貼圖。所以條件改成「`OKSharedParents()` 且部件有母材質實例」，兩種建置一樣；`CollectTextures` 在 C6 下也不再收集、複製這些 PNG。

- 量測：`ok.ProfileGalleryReload`（小绯雪，同一個執行檔，舊＝`OK_FIRSTLOAD=A2,A3,B1,C3`），UE 端（總時間扣掉開卡與工作執行緒貼圖準備）2038／1439 → 1404／1089 ms，部件建立 565／367 → 148／141 ms，工作執行緒 texture_prepare 616／613 → 478／497 ms。
- 畫面：`OK_GUI_RELOAD_SHOT` 截圖（`FScreenshotRequest`），角色區域（x 240–1040）最大差 1/255；差異只在 FPS 文字。注意截圖時 C3 的替代材質可能還沒全部換成最終材質，臉會是一片紅，新舊版都會出現，要拿同一狀態的兩張比。
- 細分計時：`OKCARD_PROFILE cooked_role texture_ms parent_load_ms instance_ms`。母材質同步載入（`parent_load_ms`）約 120–520 ms；試過工作執行緒知道 recipe 後就 `LoadPackageAsync`，中位數約少 80 ms 但範圍重疊，而且非同步載入中的母材質不能直接拿來建實例（`FindObject` 拿到還沒 PostLoad 的物件，臉變紅），沒有提交。
- 量測工具：`OK_GUI_RELOAD_SHOT=<png>`（第一次載入完成後的畫面）、`OK_GUI_RELOAD_DELAY=<秒>`（晚幾秒才開卡，模擬使用者在啟動預熱跑完後才選卡）。

## 部件材質參數覆寫（2026-10-18，給 OK Studio 道具花紋、汁的貼花、SkinEffects）

`AKKPreviewActor::SetMaterialOverrides(TArray<FOKMaterialOverride>, TArray<FString>* OutUnapplied)` 是通用版，以後取代 `ItemColorOverrides` 這種個別做法（`ItemColorOverrides` 暫時保留給 OK Studio 現有程式）。

- 每筆 `FOKMaterialOverride`：部件比對 `Role`、`SourceProperty`（卡片欄位，Rust `ok_part_material_metadata` 新增 `source_property`）、`Slot`（session 部件索引）、`Material`（來源材質名）；空字串／`INDEX_NONE` 表示不限。`Parameter` 是 Unity shader 屬性名。`Kind`：`Scalar`、`Vector`（照原值寫，UV 轉換、`_ST`）、`Color`（Unity Color，跟卡片一樣是 sRGB，RGB 轉線性、alpha 不動）、`Texture`（PNG 用 `OKCreateRuntimeTextureFromPng`；花紋遮罩是線性貼圖，`SRGB=false`）。
- 設定時整份清單取代舊的：先把舊清單寫過的參數還原成原值，再立即寫到每個符合部件自己的 MID。材質共用（`KKMaterialDedupe`，預設開啟）的 UMaterial 不會被改；部件槽位如果還不是 MID，就替該槽建一個。
- 重套時機：載入完成（`LoadSessionBatch` 結尾）、單欄飾品換裝（`ApplyAccessoryGeometryCandidate`）、漸進式材質（C3）全部換成最終材質時。替代材質還在顯示的槽位，覆寫直接寫在它待換上的最終材質（同 `SetClothingHidden` 的做法），所以換上時就帶著覆寫。
- 回傳寫入次數；`OutUnapplied` 列出沒有任何部件材質有該參數的覆寫（log：`OK material overrides=... unapplied=...`）。

### 各路徑支援的參數

| 路徑 | 支援 |
|---|---|
| 打包版 cooked 共用材質（`KKPreviewRuntimeMaterials.inl`、`KKRuntimeSharedMaterial.cpp`） | 每個 uniform 和貼圖本來就是同名 MID 參數，全部支援；float4 也會同步 `<名>__A`。Studio 道具（`main_item_studio` → `M_ForgeStudio`）的花紋分支本來就在 cooked 母材質裡，**不需要重新 cook**。代價：cooked 道具不論有沒有花紋都跑花紋分支（原本就如此）。 |
| 編輯器 Forge item／MainItemPlus／Forge opaque／Forge alpha／原生皮膚（`KKForgeItem.cpp` 等、`KKNativeSkin.cpp`） | 這些圖把 uniform 烤成常數。載入時已知的覆寫名稱（`MaterialOverrideNames`）才會把該 uniform／貼圖改成同名參數（`KKMaterialExposure.h`），所以要在 `LoadSession` 前設好，或看到 `OutUnapplied` 後重載 actor。沒有覆寫的部件圖完全不變。原作 `Shader Forge/main_item`、MainItemPlus 本來就沒有花紋，不加。 |
| 編輯器 `main_item_studio`（kind 4，Studio 道具一般圖的 item_draw 混色） | `_Color`.. `_Color4` 被覆寫時改成參數。任何花紋屬性被覆寫時加上 3 個花紋槽（照原作 PS SHA256 8e640300… 的運算），三槽參數全部可即時改；沒花紋的道具不多任何 shader 成本（「有花紋」是圖的一部分，材質 key 自然分開）。 |

花紋參數（原作 `main_item_studio` 屬性名，k=1..3）：`_PatternMaskk`（貼圖，預設 white）、`_PatternMaskk_ST`（Vector，預設 (1,1,0,0)）、`_Patternuvk`（Vector：xy 平移、zw 縮放，預設 (0,0,1,1)）、`_patternrotatork`（Scalar，×π 弧度，繞中心）、`_patternclampk`（Scalar 0/1）、`_Colork_2`（Color，花紋色，預設 (100,100,100)/255）；底色 `_Color`、`_Color2`、`_Color3`。每槽顏色 = lerp(`_Colork_2`, `_Colork`, saturate(max(1−mask.a, mask.r) + 1−`_Colork_2`.a))，再照 `_ColorMask` 的 RGB 混合。

自測：`ok.AuditMaterialOverrides`（`KKMaterialOverrideAudit.cpp`；`OK_MATOVR_OUTPUT` 結果 json，截圖放旁邊）。`OK_MATOVR_CARD=<卡>`：卡上有 `main_item_studio` item_draw 部件就測花紋，沒有就把最大的非頭部 Forge item／MainItemPlus 部件的 `_MainTex` 換成棋盤格（用 `Slot` 指定部件）；不設卡時找基礎庫 Studio 目錄裡第一個 kind 4 的帶花紋道具。流程：載入前設覆寫 → 漸進式材質全部換成最終材質後檢查參數 → 即時換值（不重建）→ 清空檢查還原，各截一張圖。

2026-10-18 實測（編輯器 `-game`，`Saved/APNGCards/KK_346095_apng_edited.png`，部件 43 `o_acs_head_mendako_00`）：替代材質 85 個全部換成最終材質後覆寫仍在（2 個槽位，前向＋描邊），即時換貼圖寫入 2、未套用 0，清空後還原；截圖 `Saved/Tests/MaterialOverrides/card_pattern|live|cleared.png` 分別是黑白棋盤、粉青棋盤、原本的白色。

2026-10-18 第二輪（OK Studio 重錄基礎庫 Studio 道具、帶出依賴包材質後）：預設模式選到「スフィア(通常）」（`main_item_studio_alpha`，kind 4、item_draw 3）。修了一個編譯錯誤：純量參數是 float1，DXC 不接受 `float4(float1)`，讀純量改成 `(%s).x`。結果 valid：替代材質換完後花紋和 `_Color1_2` 都在，即時改 `_Patternuv1`／`_patternrotator1`（0.25 = 45°）寫入 4、未套用 0，清空還原。截圖 `Saved/Tests/MaterialOverrides/audit_pattern|live|cleared.png`：棋盤花紋縮放 4 → 旋轉 45°、縮放 2 → 無花紋。**已解決**：當時顏色很淡（紅 `_Color1_2`、黃 `_Color` 只看到淡粉），原因不是混色也不是 alpha，而是小串流貼圖解碼錯誤：球的 `_ColorMask`（DXT1 8×8，資料在 .resS）讀完串流後又被 `repair_inline_texture_payload` 用物件檔頭裡的假長度換掉，遮罩變成 R≈0.2–0.45 的雜訊。OK Studio 修了 `unity.rs` `read_texture_payload`（串流讀到且長度等於宣告大小時不修補，測試 `sphere_mask_is_red`），`SESSION_CACHE_REVISION` 升到 4，重錄受影響的 37 個 bundle、Studio 道具與地圖。之後 `OKStudio.PatternTest` 通過，球是鮮紅條紋配白底。

（以下是第一輪的紀錄）**沒驗證到的部分**：`main_item_studio` 花紋分支（編輯器圖）建置通過，但還沒有實際畫面驗證。原因是基礎庫（OK model）的 Studio 道具開成 session 後部件**完全沒有材質資訊**（`ok_part_material_metadata` 的 `material` 是 null，shader_kind 0、沒有 item_draw；目錄前 80 個帶花紋的道具都一樣），編輯器只畫主貼圖，顏色（包括現有的 `ItemColorOverrides`）和花紋都沒有地方接。要讓 OK Studio 道具在編輯器顯示顏色和花紋，得先讓 `okmodel_view::prefab_session_fk` 帶出原本的材質（shader 名、`_Color`、`_ColorMask`）；這是基礎庫的後續工作。測試卡上的 kind 4 部件是 `main_item_studio_alpha`（不走 item_draw 圖），也用不上。

## 離線 APNG 共用動畫

讀取 APNG 後可以按「走路」，或在動作來源選 `studio/anime/00.unity3d` 再選 `f_aruki_00_00_01`。使用專案已匯入的共用原始曲線與卡片保留的骨架，不需要遊戲目錄。其它共用片段按相同 Source|Clip 身分列出；尚未匯入的 Animator 控制器狀態會明確提示缺資源，不會換成其它姿勢。性能续修與實測見 [PAINT_PERFORMANCE285.md](PAINT_PERFORMANCE285.md)。

## 切動作／服裝不再跳回 T-pose，載入後回到 120fps（2026-10-24）

**T-pose**：`OK_UE_ANIM` 是整個程序共用的環境變數，背景預熱別套服裝建 GPU 骨架時會設成 1，正在顯示的角色下一幀就被當成「由 Unreal 動畫驅動」而停止取樣原作動作。現在每個 Session 自己記住（`ok_session_set_external_animation`、`FOkSession::SetExternalAnimation`），`KKPreviewActor` 設環境變數的地方同時設自己 Session 的旗標；沒設過的 Session 才照舊讀環境變數。

**穩定幀率**：讀卡器顯示中的角色把下一幀的原作動作＋物理求解放到 worker（`FOkSession::LaunchAsyncAnimFrame`，畫面晚一幀），遊戲執行緒不再等它（同一台忙碌的機器上 12 ms → 8.3–9 ms）。`FOkSession::Handle` 換成 `FOkSessionHandle`：任何取用（傳給原生函式、判斷是否為空）都先等背景求解完成，求解所在執行緒除外，所以 UI 隨時呼叫 Session 都安全。`ok.Animation.AsyncNativePose 0` 恢復同步求解；只有讀卡器的主角色開啟（互動場景、配對播放不用）。

**載入卡頓**（每項都以 Unreal Insights 找到，`-OKNativeTrace` 會帶出 Rust 內部的區段）：
- 背景開卡時的 15 fps 上限移除，改成開卡與服裝預熱的 worker 用低優先權。
- 執行期貼圖的快取識別碼（所有 mip 的 SHA-1）原本每次查快取都在遊戲執行緒重算（大貼圖一張 20–40 ms），改在建 mip 時算好存在 `FKKRuntimePreparedTexture::PixelIdentity`。
- 共用母材質的材質實例與貼圖改成每批最多 4 ms、分幀建立（`OKPrepareCookedRole` 回傳 1／0／-1）。
- Session 關閉（Rust 釋放，10–35 ms）與材質資料釋放改到背景；模組卸載時等它們做完。
- 換掉或淘汰的角色先隱藏，元件每幀反註冊約 2 ms 再銷毀（`OKRetireActor`）。
- `EditorModsJson()` 依 KKEx 內容雜湊快取；共用動作片段資產載入後保留；`r.SkyLight.RealTimeReflectionCapture` 只在值不同時才設（每次設都會重建所有元件的 render state）。
- 最近用過的貼圖（讀卡器 768 MB、共用材質 512 MB 上限）保留強參照，切回看過的服裝不必重建。

量測（同一張 Alice、1920×1080，機器上同時有別的 session 的街頭遊戲吃約 8 核）：切服裝期間最長單幀 105–330 ms → 約 40 ms；穩定時 GT 12 ms → 8–9 ms。測試序列：`OK_AUTO_SEQUENCE="!t.HitchFrameTimeThreshold 9,!stat dumphitches,alice,~20,#站立 02,~20,@1,~20,#站立 05,~20,@0,~20"`（開卡後要先等 `~15` 讓衣服預熱換上的 Actor 就位再選動作，否則動作會套到被換掉的 Actor）。

## 光影風格（右側「動作與表情」最上方）

只影響目前顯示的角色，設定存在 GameUserSettings 的 `[OpenKoikatsu.ReaderLighting]`，下次開讀卡器沿用（`OKGalleryLightingControls.cpp`）。

**目前狀態（2026-11-28）**：

| 項目 | 有哪些 | 驗到什麼程度 |
|---|---|---|
| 渲染風格 | 原作（Koikatsu，預設）、HG | 兩種都跑過全卡（101 張 CrowdAPNG，每張全部服裝）：都是 101 張全過、真失敗 0（見下方兩節） |
| 光影預設 | 原作預設、柔和卡通、強對比卡通、側光、逆光、無陰影（平光） | 六種都跑過全卡（2026-11-28，101 張，原作風格）：每張都生效、沒有拍壞，見下方「光影控制的全卡回歸」 |
| 陰影風格（ramp）、主光角度／亮度、衣服陰影深淺 | 見下方清單 | 每一項都在全卡上單獨改過一次（同上一節）：ramp、水平角、仰角、亮度 0.5／2 每張都生效；衣服陰影只對有 KKUTS 衣服的卡有作用（101 張裡 31 張），其餘 70 張沒作用是對的 |

使用者怎麼切：讀卡器右側「動作與表情」最上方的光影區，先選「渲染風格」（原作／HG，切換會重開目前這張卡），再選「光影預設」或細調下面的滑桿；選的值下次開讀卡器沿用。只想讓這一次的讀卡器用某種風格、不改存檔設定時，用命令列 `-OKRenderStyle=hg` 或 `-OKRenderStyle=koikatsu`。

- **渲染風格**（2026-11-27）：原作（Koikatsu）或 HG，就是街區與 render studio 用的同一個 `ok.RenderStyle`（`Plugins/OKHGShading`）。HG 有自己烘好的材質 parent（`StreetHG06`），材質是建角色時選 parent，所以切換會重開目前這張卡（log：`OK reader render style=hg: reloading the shown card`，接著 `High model cooked shared materials root=…StreetHG06 style=hg`）。換裝快取的資源簽名帶著 `|style=`，另一種風格建的角色不會被沿用。命令列 `-OKRenderStyle=hg|koikatsu`（2026-11-27）只給這一個讀卡器用，不寫回 GameUserSettings（log `OK reader render style=hg from the command line (not saved)`）：全跑要用 HG 時 `reader_jump_check.lua --extra "-OKRenderStyle=hg"`，同一個 checkout 別人之後開的讀卡器仍是原本的風格。
- **光影預設**：原作預設、柔和卡通、強對比卡通、側光、逆光、無陰影（平光）；改了下面任一項就變「自訂」。不改渲染風格。
- **陰影風格**：角色卡原本的陰影，或原作「圖形設定」的陰影 ramp（`ok-ramps` 匯出到 `Content/KKPreview/Ramps`，中文名取自街區的 zh-TW `ui.toml`），即時換掉所有材質的 `_RampG`；選的 key 同時寫進共用的 `ok.RenderRamp`。
- **主光水平角／仰角**：跟著鏡頭的主光（`AKKPreviewActor::KeyLightYaw/KeyLightPitch`），0°／40° 是原作捏人畫面的位置。
- **主光亮度**：材質的 `_LightColor0` 倍率（`ApplyLightingScales`，記住每個材質實例原本的值，1 就還原）。
- **衣服陰影深淺（卡片 UTS shader）**：KKUTS 的 `_1st/_2nd_ShadeColor` 往 `_BaseColor` 內插。
- **環境光滑桿已移除**（2026-11-27）：讀卡器綁 `_ambientshadowG` 時 alpha 在皮膚是 0、其他家族是 1（`KKRuntimeSharedMaterial.cpp`，捏人畫面沒有投影時），原作程式用這個 alpha 混它的 rgb（a≤0.5 時 2·a·rgb，否則 1-(1-a)(1-rgb)），兩種情況 rgb 都乘不進畫面；1c 實測環境光 0～4 兩張卡都不變（`Saved/Reports/reader-shots-2026-11-19/1c/RESULTS.md`）。舊設定檔的 `Ambient` 鍵不再讀。

AI 操作：`reader_call controls` 列出 `control.LightingStyleCombo`、`control.LightingPresetCombo`、`control.LightingRampCombo`、`control.LightingYawSlider`、`control.LightingPitchSlider`、`control.LightingIntensitySlider`、`control.LightingShadeSlider`，用 `control_set` 改；`ui_widgets`／`ui_set` 的鍵是 `OKGalleryWidget/LightingStyleCombo` 等，要先切到「設定 › 光影」頁才列得出來。

> **2026-11-14 的「預設、ramp、角度、環境光都即時生效」與 11-19 的兩次降級**（原文保留在 git 歷史 `3dbf881de` 之前的版本）：環境光那部分不成立，原因見上；11-19 寫的「門檻 S>1.99」與「材質圖沒接參數」兩個解釋也都錯，11-27 的材質綁定審計（`OK_MATERIAL_BINDING_AUDIT=1`）才看到是 alpha 0／1。

### 渲染風格提交後的全卡回歸（2026-11-27，`c2a008327`）

`Tools/reader_jump_check.lua` 跑全部 101 張 CrowdAPNG（C000–C099、nun_angel），每張全部服裝 ＋ 光影檢查，原作風格；結果與截圖在 `Saved/Reports/yvonne-20261127/`（`fullrun.txt`、`fullrun2.txt`、`fullrun3.txt`）。

| 類別 | 張數 | 說明 |
|---|---:|---|
| 通過 | 101 | 其中 C013、C095 是重跑後通過 |
| 真的失敗 | 0 | |
| 量表誤報 | 1（C016） | Ahri 的白色狐尾占滿畫面，舊量表白像素 50% 就判「沒有角色」；量表已改成 90% 或平均亮度過 25／235（`69f33f2ee`），全部 3942＋666 張圖重判 0 張 |
| 環境中止 | 2（C013、C095） | 讀卡器 GPU PageFault，DreamGUI 舊族（Shader Hash `E6753E1EA9F1F20775D8BC0AD963B1EF`），兩次當下都有另一個 Unreal 在跑；機器上只剩一個 Unreal 時重跑都通過。見 `Docs/ERROR_LOG.md` 2026-11-27 |

### HG 風格的全卡回歸（2026-11-27～28）

同一個量表、同樣 101 張，加 `--extra "-OKRenderStyle=hg"`（只給這個讀卡器用 HG，不寫回設定），`--lighting` 改量 `style=hg`（環境光滑桿已移除）；分四段跑（`hg_fullrun.txt`～`hg_fullrun4.txt`，C000／C001–C004／C005–C014／C015–nun_angel），截圖在 `Saved/Reports/yvonne-20261127/hg_images/`（4830 張）。中間兩次停下都是量表在等 slot，不是卡壞了：`--polite` 等一個超過上限、沒在跑 Unreal 的舊 claim，`--fair` 等一個排了隊卻不來拿空 slot 的人；兩處都已修（`7330caa46`、`444b2cfe6`），每段從上一張通過的下一張接著跑，沒有從頭來。

| 類別 | 張數 | 說明 |
|---|---:|---|
| 通過 | 101 | 每張全部服裝、光影檢查都過，沒有重試 |
| 真的失敗 | 0 | |
| 量表誤報 | 0 | 4830 張截圖用新、舊兩種量表各重判一次（`hg_rejudge.lua` → `hg_rejudge.txt`），都是 0 張 |
| 環境中止 | 0 | 沒有 GPUCRASH，也沒有其他中止 |

量表為什麼會誤判、HG 下為什麼沒有：

- 量表只看整張圖：檔案小於 150 KB（只剩灰底）、或九成像素全黑／全白、或平均亮度低於 25／高於 235，就當「角色沒畫出來」。舊版是黑或白占五成就判壞。
- 舊版誤報的實例是原作風格的 C016（Ahri）：白色狐尾占滿畫面，白像素 53～62%，人其實畫得好好的（平均亮度 201～208，輪廓與身體都在）。只要角色本身大面積是白或黑（白毛、白衣、黑長袍），舊量表就會把正常的圖當成空白。
- HG 的陰影較深，同樣的白色部件亮度被壓下來：C016 在 HG 下白像素只有 3～7%。HG 全部截圖中最白的是 C016 服裝 5（48%，平均 198），最黑的是 C065 服裝 5（21%），最小的檔案是 C099 的光影圖（368 KB），連舊版的五成門檻都碰不到。所以 HG 這一輪「0 失敗」不是量表放寬才得到的。
- 量表抓得到的只有「沒畫出來」這一類；部件錯位、材質顏色不對、破圖這種角色還在畫面上的問題，量表看不出來，要看截圖。這一輪沒有逐張目視。

### 光影控制的全卡回歸（2026-11-28）

`reader_jump_check.lua --lighting --no-style` 跑同樣 101 張 CrowdAPNG（原作風格、服裝 1）。每張先拍「原作預設」當基準，然後一次只改一樣、拍完就回到原作預設：五個預設；陰影風格換 kk_3（帶邊界線的陰影，預設都沒用到）；主光水平角 90°；仰角 -20°；亮度 0.5 與 2；衣服陰影 0。另外在側光（水平角 90°）下，把卡片原本的 ramp 換成 kk_6（無陰影）再比一次。結果在 `Saved/Reports/yvonne-20261128/`：`light_fullrun.txt` 是每項的數值，截圖在 `light_images/`（5013 張）。

| 類別 | 張數 | 說明 |
|---|---:|---|
| 通過 | 101 | 沒有拍壞（全黑、全白、沒有角色），也沒有斷言或載入失敗 |
| 真的失敗（控制沒生效、方向反了） | 0 | 1313 次量測，判讀為可疑的有 5 項，人眼看過都查清楚了，見下 |
| 環境中止 | 1 次（C009），重跑通過 | 啟動 C009 時機器上已有 2 個 Unreal（別組換段時前後兩個行程重疊）。已改成等 30 秒再試，不再中止全跑（`reader_jump_check.lua`） |

判準全部是像素，由 `Saved/Reports/yvonne-20261128/light_judge.lua` 對 `light_fullrun.txt` 判：

- **拍壞**：沿用上兩節的量表（檔案 < 150 KB、九成全黑／全白、平均亮度過 25／235），每一張圖都判。
- **沒生效（NOEFFECT）**：和原作預設的正面圖用 `image_diff` 比，取 24 px 區塊裡差最多的那塊（`tile`），小於 3 就是畫面上哪裡都沒變。不看整張平均：背景占大半，C000 的「無陰影」讓手臂的陰影整塊亮了 17，整張平均卻只有 0.29。
- **方向**（正面圖的整張平均亮度）：亮度 0.5 要比基準暗 0.5 以上，亮度 2 要亮 0.5 以上；「無陰影」與側光下換 kk_6 不能比對照暗超過 0.15。同一個設定連拍兩次整張平均最多差 0.10，這是噪聲底。

各項的最差區塊差（101 張中最小值／中位數）：柔和卡通 5.9／27.5，強對比卡通 10.0／39.1，側光 14.2／43.2，逆光 16.2／47.1，無陰影 1.8／16.9，kk_3 4.5／23.0，水平角 90° 11.8／43.3，仰角 -20° 4.5／19.5，亮度 0.5 44.6／51.5，亮度 2 10.3／51.8，側光下換 kk_6 7.1／38.1，衣服陰影 0 0.0／0.5。

可疑的 5 項與查到的原因（都不是控制壞了）：

- **衣服陰影 0 在 70 張沒作用**：這個滑桿只改 KKUTS（UTS2）的 `_1st/_2nd_ShadeColor`，這 70 張沒有 KKUTS 衣服（log 的 `scaled=0`，沒有材質被寫）。有 KKUTS 的 31 張作用都很明顯，例如 C039 最差區塊差 128：原作預設下灰上衣、暗紅裙子，拉到 0 變成白上衣、粉紅裙子。
- **C001、C028「無陰影」正面沒變**（最差區塊 1.8 與 2.5）：正面光下這兩張卡本來就沒有落在陰影裡的地方（C001 卡片自己的陰影色是 0.9，接近不暗），沒有東西可以提亮。側光下換 kk_6 都有變（C001 7.1、C028 12.0），ramp 確實接上了。這就是另外加側光那一項的原因：只看正面，量不出 ramp 有沒有接上。
- **C031、C076 側光下換 kk_6 整張反而暗了一點**（-0.1、-0.4）：kk_6 整條都是 54.2，就是 kk_1 受光端的亮度。C031 的頸部陰影提亮 192.8 → 197.8，整張的 -0.1 落在噪聲裡。C076 這張卡自己的 ramp 在受光端有一段更亮的高光，「無陰影」把頸部陰影和和服上那道高光一起壓平，整張暗了 0.4。原作換這條 ramp 也一樣。
- **C097「無陰影」正面暗了 0.2**：基準那張拍到眨眼（眼睛半閉），後面每張都睜著，深色瞳孔讓整張暗了一點。最差區塊 70.6 在眼睛上，水平角 90° 那張也一樣。兩張都睜眼的側光對照裡，kk_6 動了 16.7。

這個判準還有幾個限制：
- 眨眼會讓最差區塊至少有幾十的差，所以基準剛好拍到眨眼的那張卡，「沒生效」是抓不到的。101 張裡只看到 C097 這一張。
- 方向檢查只看整張平均。
- 「動了、方向對」不代表顏色對、陰影位置跟原作一樣，那要另外和原作截圖比。
- KKUTS 的衣服在原作預設、正面受光時整件都是陰影色（C039 上衣是灰的）：原因查到了，在卡片的法線圖，不是這幾個光影控制，見下一節。

### KKUTS 衣服正面受光也整件是陰影色（2026-11-28 查到原因，11-29 改了兩條預設）

**現象**：C039 的上衣在原作預設下是灰色（陰影色 0.52），胸前那塊亮度 92.3。改主光方向幾乎不會變：側光 89.3，逆光 86.2，光從下方（仰角 -20°）反而亮到 110。照理正面受光的布 N·L 約 0.77，應該是受光色。

**原因**：這些衣服的 MaterialEditor 法線圖覆寫是不透明的圖，alpha 全是 255，轉換之後 x 被讀成 +1。
- KKUTS 程式是原作 DXBC 逐條翻的，法線圖照 DXT5nm 讀：x 取 alpha，y 取 G。
- MaterialEditor 的 `normal_convert` 輸出 `(1, g, b, a)`，`push.rs` 照這樣仿，原作 Maker 的傾印對過，見 `ERROR_LOG.md` 的 E-012。
- 覆寫圖不透明時 alpha=255，x 就變成 +1，法線整片倒向切線方向。正面光算出來的半 Lambert 落在這件衣服的 `_1st_ShadeColor_Step=0.75` 以下，整件就成了陰影色。
- C039 的上衣覆寫圖是一張灰階圖（R=G=B=116、A=255，卡內嵌 PNG），轉換後是 `(255,116,116,255)`。對照組：身體皮膚的法線圖 alpha≈127（x≈0），是正常的。

**證據**（`OK_MATERIAL_BINDING_AUDIT=1` 開讀卡器）：
- log 的 `OK material binding` 行，KKUTS 部件多印 step／feather、系統陰影參數、光方向與綁了哪些貼圖。
- `OK material texture` 行印每張貼圖的 sRGB 旗標，貼圖原樣寫到 `Saved/MaterialAudit/`。
- C039 上衣：`_1st_ShadeColor_Step=0.75`、Feather 0、`_ShadowExtend=0.75`、`_RampGx` 沒綁（白，系統陰影項是 1）。
- **對照實驗**：`OK_NORMAL_X_FROM_RED=1`（診斷開關，`clothes_texture.rs`）讓不透明來源的 x 改取 R，其他不變。開關前後，上衣那塊亮度：正面 92.3 → 117.1，側光 89.3 → 92.7，逆光 86.2 → 86.3（逆光本來就該是陰影）。褶邊與裙子的白色部分也都變亮。
- **同樣情形的卡**：C037、C039、C040 的 KKUTS 部件法線圖 alpha 都是 255；C041 的是 128，正常。全卡回歸裡「衣服陰影 0」動很大的那幾張（C037、C039、C040）都在這一類。

**決定（2026-11-29，刻意比原作亮，不要當 bug 改回去）**：預設改成按來源判斷。整張 alpha 都是 255 的覆寫圖，表示 alpha 裡沒有 x（不是 DXT5nm），這時 x 取 R；alpha 真的帶 x 的圖照舊（`clothes_texture.rs` `convert_runtime_normal_map_rows`，session 快取版本 45）。
- 原作做的是同一個轉換，原作裡這些衣服很可能也一樣暗。
- 使用者在 C050 那次說過：KKS 裡 KKUTS 畫得暗，是 KKS 那邊的問題，我們的顏色是對的，不要修成暗色（`CHARACTER_EDITOR_ERRORS.md`）。協調者在使用者不在時照這條拍板。
- 「x 取 R」也不是自己發明的：它就是 Unity 讀非 DXT5nm 法線圖的 `UnpackNormalmapRGorAG`。
- x 和 y 放在同一個空間：來源按 sRGB 處理時 G 會線性化，x 也一樣線性化。
- 要和原作傾印逐點比對時，設 `OK_NORMAL_X_FROM_RED=0` 回到原作的轉換。

**驗證**（`Saved/Reports/yvonne-20261128/normal_ab.lua` → `normal_ab.txt`，每種模式開一個讀卡器、`OK_NOCACHE=1`；每張卡拍原作預設正面、水平角 90° 側光、180° 逆光。`normal_ab_diff.lua` 比 `image_diff` 與畫面中段區域 [0.30,0.25,0.70,0.60] 的平均亮度）：
- **噪聲底**：同一模式重拍一次，區域平均完全相同（差 ≤0.1）。區塊差偶爾有幾十，是眨眼與物理擺動。所以判準看區域平均。
- **KKUTS 的卡**（原作轉換 → 新預設的區域平均）：
  - C039：正面 73.5 → 77.9，側光 61.7 → 64.1，逆光 56.1 → 55.9。
  - C040：正面 86.5 → 91.0，側光 76.7 → 78.2，逆光 69.5 → 69.3。
  - C037：正面 136.4 → 137.0，側光 133.0 → 135.0，逆光 144.9 → 145.6。
  - 逆光幾乎不變，這是對的：背光本來就該在陰影裡。
- **C041 不是不變的對照組**：它的兩件 KKUTS 衣服法線圖本來就正常（alpha 128），但短褲與尾巴另有不透明的 ME 法線圖。新預設下尾巴的鱗片、短褲的布紋才看得出來，正面 118.6 → 122.3。
- **沒有 KKUTS 衣服的 10 張對照**（C000–C009）：30 張圖（正面／側光／逆光），區域平均新舊完全相同。正面先前有 4 張是開卡後還沒穩定就拍了，構圖不同，等 `busy=false` 之後重拍。

#### 法線圖不再做 sRGB 解碼（2026-11-29，這一條是**修錯**，不是刻意偏離）

這一節有兩條改動，性質不同，不要混在一起：

| 改動 | 性質 | 回到舊行為 |
|---|---|---|
| 不透明的 ME 法線圖 x 取 R（上面） | **刻意比原作亮**：原作做的是同一個轉換。理由是使用者在 C050 的決定 | `OK_NORMAL_X_FROM_RED=0` |
| 法線圖不做 sRGB 解碼（這裡） | **修正錯誤**：法線圖存的是向量，本來就該線性取樣 | `OK_NORMAL_RAW=0` |

**錯在哪**：
- ME 覆寫的法線圖以前按 sRGB 處理：轉換時 G／B 先做 sRGB→線性，再以 sRGB 取樣它重新編碼的那份（`OK material texture … _NormalMap srgb=1`），著色器讀到的是線性化後的值。
- 中性值 128 這樣算出來是 55，y≈−0.57，整片法線往同一個方向倒。KKUTS 衣服正面受光也落在陰影裡，這是另一半的原因。
- 原作是線性色彩空間（`m_ActiveColorSpace=1`），ME 把 PNG 當一般 sRGB 貼圖載入，所以原作大概也有這個錯。
- 現在轉換時不做線性化，著色器讀到的就是存進去的值（`clothes_texture.rs` `normal_raw`，session 快取版本 46）。皮膚自己的法線圖本來就是 linear 取樣，不受影響。
- `cargo test` 原本有兩個測試斷言舊的線性化，改成斷言新行為。另外新增一個測試，鎖住「不透明來源 x 取 R」。

**哪些卡會變、變多少**：

- 只有帶 ME 法線覆寫的卡會變。CrowdAPNG 101 張裡有 **67 張**帶 ME 法線覆寫（任一套服裝，`Saved/Reports/yvonne-20261129/me_normals.txt`，用 `me_normals.lua` 掃；C093 第一次漏掃，補掃後確認沒有）。
- 另外 **34 張**沒有 ME 法線覆寫，不會變：C002、C006–C009、C011–C014、C022–C024、C031–C033、C066–C071、C075、C079、C083–C085、C089–C094、C096、nun_angel。
- 實測方法：服裝 1，原作預設的正面、側光（水平角 90°）、逆光（180°），比畫面中段區域 [0.30,0.25,0.70,0.60] 的平均亮度。同模式重拍的噪聲底 ≤0.1。舊行為用 `OK_NORMAL_RAW=0`。

| 卡（類別） | 正面 | 側光 | 逆光 |
|---|---|---|---|
| C039（KKUTS） | 77.9 → 107.8 | 64.1 → 66.7 | 55.9 → 55.4 |
| C040（KKUTS） | 91.0 → 121.0 | 78.2 → 81.0 | 69.3 → 68.8 |
| C037（KKUTS） | 137.0 → 152.6 | 135.0 → 136.4 | 145.6 → 149.2 |
| C041（KKUTS） | 122.3 → 140.0 | 118.6 → 117.7 | 110.2 → 110.7 |
| C001（非 KKUTS，有 ME 法線） | 180.0 → 181.9 | 179.6 → 181.0 | 179.4 → 179.4 |
| C034（非 KKUTS，有 ME 法線） | 103.7 → 105.3 | 98.1 → 99.0 | 96.5 → 97.1 |
| C003、C010、C016、C072（非 KKUTS，有 ME 法線） | 不變 | 不變 | 不變 |
| C002、C006–C009、C011–C013（沒有 ME 法線） | 不變 | 不變 | 不變 |

- C003、C010、C016、C072 這四張不變，是因為它們的 ME 法線覆寫不在服裝 1，或落在畫面上看不出的部件。
- 變化最大的是 KKUTS 衣服的正面：C039、C040 的上衣從灰變白、暗紅裙子變粉紅，只剩褶子裡有陰影。
- 一般衣服只會在有法線起伏的地方亮一點、細節多一點。逆光幾乎都不變。

#### 和原作 Maker 對照：兩條都開最接近原作（2026-11-29）

判準是和原作比，不是亮度升降。一次只開一條，四種組合同角度各拍一張，和原作 Maker 的實拍並排：

- 讀卡器：`normal_ab.lua`，原作預設、正面，`visold`（兩條都關：`OK_NORMAL_RAW=0 OK_NORMAL_X_FROM_RED=0`）、`visxr`（只 x 取 R：`OK_NORMAL_RAW=0`）、`visraw`（只不做 sRGB 解碼：`OK_NORMAL_X_FROM_RED=0`）、`visnew`（兩條都開，預設）。
- 原作：臨時 BepInEx 外掛自動進 Maker、載卡、切服裝，關掉 UI 與相機控制後從角色正面截螢幕（含後處理），用完即移除。原始碼與截圖只留本機：`Saved/Reports/yvonne-20261129/maker/`（`MakerShot.cs`、`screen/`）；並排圖 `Saved/Reports/yvonne-20261129/four_<卡>.png`。截圖拍到原作角色，不進版控。

| 卡 | 原作 Maker | 兩條都關 | 只 x 取 R | 只不做 sRGB 解碼 | 兩條都開（預設） |
|---|---|---|---|---|---|
| C041 抹胸／短褲 | 淺灰到白 | 中灰 | 灰、帶光澤 | 中灰 | 淺灰到白，**最像** |
| C039、C040 裙子 | 粉橘紅，褶子裡較深 | 暗紅 | 暗紅 | 紅、略亮 | 粉橘紅，**最像** |
| C043 連衣裙 | 白到淺灰 | 中灰 | 銀灰、皺褶光澤過強 | 中灰 | 白到淺灰，**最像** |

- 單開任一條都只差一點，兩條一起開才到原作的亮度：兩個錯（x=+1、y 被線性化）各自都會把法線推離表面，修一條還剩另一條。
- 所以兩條都維持預設開。
- 使用者 10-17 在 Maker 拍的 C041（`mesh_dump` 裡的 SnowShot）抹胸是深灰，和今天的實拍不同；以今天同一個外掛連拍、和讀卡器同角度的這批為準。那張比較暗，原因沒查（可能是當時的光照或濾鏡設定）。
- **這批原作截圖的限制**：
  - 只有第一張載入的 C041 頭髮正確。
  - 之後換卡時頭髮沒跟著重載，都還是 C041 的粉紅髮。所以只比衣服，頭髮不算。
  - C041 是第一張，整張可信，結論以它為主。
- **另外看到的，後來查清（2026-11-29）**：
  - C045「少了原作的黑色馬甲與掛飾」**不是問題**：這張是批次連拍的第二張以後，和頭髮一樣留著上一張卡的東西。C045 單獨開一次原作重拍（`Saved/Reports/yvonne-20261129/maker/c045/`），服裝 0 就是白旗袍，沒有馬甲和掛飾，和讀卡器一致。所以**批次連拍裡第一張以外的卡，衣服也不能信**，只能用單獨開一次拍的。
  - C045 白旗袍腹部的暗斑：單獨重拍的原作旗袍是半透明白，腹部沒有暗斑，讀卡器兩條都開時有。
    - 原作的旗袍（`clothes_a`）是 `Shader Forge/main_alpha`，看得到底下的身體。
    - 讀卡器畫得幾乎不透明，腹部有大塊深灰。
    - **11-30 查清：不是 main_alpha 的錯，是原作載不進 KKUTS**。卡片用 ME 把旗袍換成 `KKUTS`，我們照卡畫 KKUTS，原作換 shader 失敗、留著 main_alpha。刻意不跟進，見下一節。
    - **腹部暗斑結案（11-30，照決定 A）**：實機看得到（`Saved/Reports/yvonne-20261130/c045_reader_torso.png`），是 KKUTS 照卡片法線畫出的陰影（腹肌、胸型的形狀）。原作那件從來不是 KKUTS（半透明 main_alpha，透出底下的身體），沒有 KKUTS 的參考可對，所以這個差異就是「我們畫 KKUTS、原作畫 Forge」本身，不另外修。

#### 原作這台載不進 KKUTS，我們刻意不跟進（2026-11-30）

**現象**：卡片用 MaterialEditor 換成 KKUTS 系列的材質，原作畫的還是原本的 Shader Forge（C045 旗袍仍是 `main_alpha`、C039 的 `cloth_a`／`skirt` 仍是 `main_alpha`、`socks` 仍是 `main_opaque`）。讀卡器照卡畫 KKUTS（共用材質 recipe 63）。

**原作為什麼換不進去**（`D:\KoikatuSunshinezz` 這台；反編譯的 Sideloader 與 MaterialEditor 逐行確認）：
- 原作 `BepInEx\LogOutput.log`：`Could not load shader:KKUTS` 48 次、`KKUTSalpha` 4 次、`KKUTShair` 4 次。
- mods 裡兩份 mod 宣告同名的 ME shader（`KKUTS`、`KKUTSitem`、`KKUTSalpha`、`KKUTShair`、`KKUTSeye`、`KKUTSeyew` 與 `_Tess` 版），bundle 路徑也相同（`chara/kkuts.unity3d` 等）：
  - `Sideloader Modpack - Exclusive KKS\nHaruka\[nHaruka] KKSUTS v2.2.zipmod`（GUID `KKSUTS`，Unity 2019.4.9f1）
  - `Sideloader Modpack - KK_MaterialEditor\[Pizdatyi] KKUTS 2.5.1B.zipmod`（GUID `KKUTS`，Unity 5.6.2f1）
- Sideloader 依 GUID 排序載入，同路徑的 bundle 依序排進清單；`BundleManager.TryGetObjectFromName` 取第一個含該資產的 bundle，所以兩次載入拿到的都是 KKSUTS 那份的同一個 Shader 物件。
- `MaterialEditorPlugin.LoadXML` 讀到第二個同名宣告時，先 `Object.Destroy` 第一次載入的 shader，再載入一次，拿回的是剛銷毀的同一個物件 → null → 「Could not load shader」，換 shader 失敗。
- 只有 KKSUTS 宣告的 `KKUTSclothes`、`KKUTSalpha2`（含 `_Tess`）不受影響；101 張裡沒有卡用到。KKUSS 只有 5.6 版、只宣告一次，原作能不能載入沒實測。

**決定（2026-11-30，協調者依使用者 C050 的決定拍板）**：照卡畫 KKUTS，**不模擬**這個載入失敗，也不留開關。使用者在 C050 說過 KKS 裡 KKUTS 畫得暗是 KKS 的問題、我們的顏色是對的（`CHARACTER_EDITOR_ERRORS.md`「瀏海陰影層畫成黑塊」一節末尾），那個「暗」就是這裡的換 shader 失敗。**和原作對照 KKUTS 部件時，原作畫的是 Forge，不是 KKUTS，對不上是預期的。**

**受影響的卡**（CrowdAPNG 101 張裡 33 張帶 KKUTS／KKUSS 的 ME 條目，`Saved/Reports/yvonne-20261130/crowd_me_shaders.txt`，用同目錄的 `me_shaders.lua` 掃）：
- KKUTS（28 張）：C037–C060、C063–C065、C092；其中 KKUTSalpha／KKUTShair 是 C037–C060、C063–C065（27 張）。
- 已知因此和原作看起來不同的部件：C045 旗袍（KKUTS，原作 main_alpha 半透明）、C041 腿環（KKUTSalpha，原作棕色）、C057 外套（KKUTS，原作深灰黑）。
- KKUTSitem：C002、C032、C035、C098。
- KKUSS：C035、C056、C058、C094；KKUSSitem：C032。
  - C041 頭髮亮粉**不是問題**：原作 Maker 單獨開 C041 實拍（`maker/c041all/`、`maker/mat/`）也是亮粉，和讀卡器相近；10-17 的 SnowShot 比較暗是那張的問題，撤掉待查。
### 大腿破圖的對照開關

`OK_SKIP_COPY_BODY_MATERIAL=1`（診斷用）讓開卡跳過 `KK_CopyChaBodyMat` 的移植，log 記 `copy body material skipped … targets=N`，套用時記 `copy body material -> <部件>`。同一個執行檔開、關各拍一次就是大腿修正的陽性對照：C041 服裝二關掉時兩條大腿是白色緊身褲狀的面夾著膚色方塊，開著時是連續膚色（`Saved/Reports/yvonne-20261127/`）。

**和原作對照，結案（2026-11-29）**：
- 原作的做法：用上面那個臨時 Maker 外掛，C041 單獨開一次原作，七套服裝各拍正面腿部。讀卡器的「服裝 2」對應原作的第 2 套（coordinate 1），大腿上的腿環在同一側，尾巴也相同。
- 讀卡器的做法：用目前的版本、原作預設光，拍同一套服裝的正面。
- 結果：兩邊的大腿都是連續膚色，深淺接得上，沒有白色緊身褲面或膚色方塊。
- 證據只留本機：
  - 並排圖 `Saved/Reports/yvonne-20261129/thigh_compare.png`
  - 原作七套 `Saved/Reports/yvonne-20261129/maker/c041all/`
  - 拍到原作角色，不進版控。
- **同一套服裝另外對不上、跟大腿無關的地方**（2026-11-29 分成兩類查）：
  - **部件沒載入：外套**。已修，見下方「StripAll 之後跨類別取錯衣服」。
  - **顏色／材質取錯：比基尼（原作粉紅，讀卡器白）、腿環（原作棕色皮革，讀卡器黑）**。同一個原因，見下方「xukmi/MainOpaquePlus 沒有實作」，還沒修。
  - 尾巴：原作深灰帶粉尖，讀卡器偏黑、同樣粉尖，只是明暗差，不算另一個問題。
  - 鞋：**不是問題**。重轉後的卡腿部特寫是粉色涼鞋，和原作一致（2026-11-29）。舊卡腳邊的海豹就是外套那格錯拿的頭飾 `ぷよアザラシ`。

#### StripAll 之後跨類別取錯衣服（2026-11-29，已修）

- **症狀**：C041 服裝 2 少了外套，多出一隻海豹頭飾。
- **原因**：
  - 卡片的上衣是 `kks.co_top_70`（類別 105，id 343）。
  - 遊戲的 `[KKS]KK_Backport_Compatibilty.zipmod` 對這個 GUID 做 StripAll：拿掉 GUID、保留數字 id，id 照原欄位類別解析。
  - 我們的 `ChaListCatalog::get_slot`（`list.rs`）在本類別找不到時，會退到「任何類別、同 id、類別最小的」。結果拿到類別 122 的 343（海豹頭飾），而 mod 清單裡類別 105 的 343（`肩落としジャケット`）沒被用到。
- **修正**：`accessories.rs` `select_card_clothes` 對沒有封存檔的衣服欄位，只收本類別的答案；跨類別的就改問 mod 目錄（`mod_catalog.get(cat, slot)`），再退原版。問題仍走 `get_slot`，所以舊 OK 卡 `okLt` 裡記的 `cat-slot` 答案照樣能用。測試 `clothes_selection_tests::clothing_slot_without_archive_stays_in_its_category`。
- **受影響的卡**：審計全部 101 張的每套服裝（`Saved/Reports/yvonne-20261129/parts/audit.lua`、`audit.txt`）：C037、C038、C041、C042、C048、C049、C051、C052、C053、C055、C057、C063、C064、C065，共 14 張。都是同一類：上衣 `kks.co_top_70`／`kks.co_top_73` 被 StripAll。
- **舊 OK 卡要重轉**：卡的 `okLt` 只記了錯的那個答案，新程式問到 mod 目錄時找不到，卡片打不開（`okLt cat 105 343`）。這 14 張要從原始卡重轉。

#### xukmi/MainOpaquePlus 沒有實作（2026-11-29，讀卡器已接上，見下一節）

- **症狀**：C041 服裝 2 的比基尼、腿環顏色不對。
- **原作的材質**：Maker 裡傾印每個 renderer 的材質（`maker/mat/*_materials.tsv`）。
  - 比基尼 `BT40_48`、`BBV1&2`、腿環 `O_chocker` 都被卡片的 Material Editor 換成 `xukmi/MainOpaquePlus`。
  - 主貼圖是白的，顏色來自反射：`_ReflectCol≈(0.93,0.61,0.66)`、`_Reflective=0.75`、`_ReflectiveBlend=1`。
- **我們的做法**：`me_shader_registration_in_tree` 只放行 `xukmi/MainItemPlus`，其他 `xukmi/` 一律當成沒註冊，材質留在 Forge `main_opaque`（kind 2）。Forge 沒有反射項，所以白貼圖就畫成白的。
- **影響面**：原始卡找得到的 60 張裡，30 張用了 `MainOpaquePlus`（`parts/xukmi_count.lua`）。多數沒有設反射色，看不出差別。
- **要修得照 `MainItemPlus` 的做法**：從安裝的 Vanilla Plus 轉一份 `MainOpaquePlus` 的 DXBC 程式（`Tools/shader_program_codegen.lua`），接 C++ 材質、session 的 shader kind 與屬性綁定。

#### 讀卡器用原作 MainOpaquePlus 程式畫（2026-11-29）

- **範圍**：只有「卡片的 Material Editor 把材質換成 `xukmi/MainOpaquePlus`，而且給了自己的 `_ReflectCol`」的材質。
  - 沒設反射色的卡維持原樣。MainOpaquePlus 本身預設 `_ReflectiveBlend=0.05`，全換會讓 30 張卡都變。
  - 只有讀卡器（編輯器建置）。打包的街區、工作室仍用 Forge `main_opaque` 的共用母材質，沒有變。
- **程式**：`Tools/generate_mainopaqueplus.lua` 從 `[xukmi][KKS] Vanilla Plus v1.7.2.zipmod` 的 shader bundle 轉出 Forward（blob 6）與 Outline（blob 1）。
  - 產物：`Plugins/KKUnityBundle/.../Shaders/MainOpaquePlus{Program.inl,Bindings.inl,Bindings.json}`；DXBC 與反組譯留在本機 `Saved/ShaderDxbcVanillaPlus/MainOpaquePlus/`。
  - 同一支腳本換成 `xukmi/MainItemPlus` 轉出來的程式本體，和版控裡的 `MainItemPlusProgram.inl` 一字不差（只有檔頭與符號名不同），所以轉法與 MainItemPlus 一致。
- **接線**：
  - Rust `accessories::mark_main_opaque_plus`（`push_meshes` 呼叫）：條件成立時，在 Forge 替身材質上加值 `__OK_MainOpaquePlus=1`。shader kind 仍是 2，其他地方都不受影響。`SESSION_CACHE_REVISION` 47。
  - UE `KKMainOpaquePlus.cpp`：照 `KKMainItemPlus.cpp` 畫。自己的命名空間與函式名，避免 unity build 合併時撞名；外框推遠量共用 `ok.OutlinePushBack`。
  - `KKPreviewRuntimeMaterials.inl`：編輯器裡有這個值的部件不用共用母材質，改走部件自己的材質圖。
  - `KKPreviewActor.cpp`：收它自己的 uniform／貼圖，然後用 `OKMakeMainOpaquePlusMaterial` 畫。
- **驗證**（讀卡器，原作預設光，正面；原作 Maker 每張卡單獨開一次實拍）：
  - C041 服裝 2 的比基尼：白 → 粉，和原作一致。
  - C057 服裝 1 的項圈：白 → 灰，接近原作的灰銀色。
  - C047 服裝 1 的項圈：白 → 米白，和原作差不多。
  - 沒有被標記的 10 張（C000、C001、C003、C010、C015、C020、C021、C030、C034、C046）和改動前的同條件截圖比，差異都 ≤1。C001、C021、C034、C046 都有 MainOpaquePlus 但沒設反射色。C046 只有眼睛不同，是兩次截圖眨眼的時間點不同。
  - 證據只留本機：`Saved/Reports/yvonne-20261129/maker/plus/`、`maker/mat/`，以及 `Saved/Reports/yvonne-20261128/normal_ab.txt` 的 `visnew`／`zerochk` 兩列。
- **還沒對上**：
  - C041 腿環：原作是棕色，讀卡器是暗色。**11-30 查清，部件認錯了**：腿環不是 `O_chocker`，是 `o_thihisocks`（襪子槽，材質 `m_thsocks01`），卡片用 ME 換成 `KKUTSalpha`。原作載不進 KKUTS，畫的是 Forge `main_alpha`；讀卡器照卡畫 KKUTSalpha。屬於「原作這台載不進 KKUTS，我們刻意不跟進」那一節，不修。
    - 怎麼認出來的：除錯時把 MainOpaquePlus 的 `_ReflectCol`、`_LightColor0`、`_EmissionColor` 強制成極端值，腿環都不變；強制 `_Cutoff=2` 時消失的是比基尼下身，腿環還在。`O_chocker` 的 `_AnotherRamp` 在 `_UseKKMetal=0` 時乘 0，本來就不影響顏色。
    - 原作 `O_chocker` 的完整屬性（Maker 單次實拍、`Shader.GetPropertyCount` 列舉）：`Saved/Reports/yvonne-20261130/maker_c041props/`；原作 Maker 的環境反射是 `UnityBlackCube`（場景沒有 ReflectionProbe），和讀卡器的黑色 cubemap 相同。
  - C057 的外套原作是深灰黑，讀卡器是白色：**同一類**。外套（`coat`，服裝 0 衣服槽 4）被 ME 換成 `KKUTS`，原作畫回 Forge；照決定不跟進。
  - C098 用中文檔名，經環境變數傳給原作時亂碼，沒拍到。
## 量材質：`ok.Mat`（2026-11-30）

**材質的問題一律先用它量，不要從程式推。** 讀卡器現在走的是烘好的共用母材質，不是
`KKPreviewActor.cpp` 裡手搭的程序生成材質；照建材質的程式推畫面，11-27（環境光）與 11-30（男角頭髮）
各錯過一次，都寫在 [`Docs/ERROR_LOG.md`](ERROR_LOG.md)。

在跑著的遊戲裡（任何模式，`ui_exec` 或主控台）：

| 指令 | 做什麼 |
|---|---|
| `ok.Mat list [filter]` | 畫面上每個 mesh component 的材質槽與 parent（`filter` 比對 component 名字，不分大小寫） |
| `ok.Mat show <filter> [param]` | 那些材質的全部參數：parent、向量、純量、貼圖（名字、尺寸、sRGB）；`param` 再篩參數名 |
| `ok.Mat set <filter> <param> <v...>` | 當場改：1 個值設純量，3 或 4 個設向量（只有 dynamic instance 改得動，改不動會講） |

component 叫 `Part_N`／`Skel_N`／`Mouth_N`，不是部件名；`list` 一次印出來，再從 parent 與 MID 名字
（`MID_M_ForgeHair_10` 這種）認出要看哪一個。`set` 是**當場試**用的：改了立刻看畫面，不要每猜一次就
重建一次（`expose-tuning-via-mcp`）。它改的是這一次執行的材質實例，重開就沒了。

判定一律看截圖，不是看 log；要陽性對照就把一個參數改成鮮明的值（`ok.Mat set Part_25 _Color 1 0 0 1`），
確認它真的到得了畫面，再回頭看原本那個值。

## 拖入角色卡

從檔案總管把角色卡 PNG（原作 KKS 卡或 OK 卡，任何資料夾）拖進 `CardReaderDevelopment.cmd` 開的讀卡器視窗任何位置（卡片牆、3D 預覽、左右面板都可以），左鍵、右鍵拖都行，放開就和按「載入 3D」一樣載入；不在目前清單的卡會加進清單。一次拖多個檔案時只載第一張 PNG。正在載入／套用、還有未套用的修改、在 1 對 1 或工作室畫面時不載入，畫面上方會顯示原因。

- 實作（`OKGalleryCardDrop.cpp`）：UMG 不把外部拖放交給 UUserWidget，3D 區底下也沒有元件接，所以用 Slate 輸入前處理器：系統拖放在 Slate 裡是滑鼠移動與放開，拖著角色卡時回報「可複製」，放開時取消 Slate 的拖放、下一幀載卡。
- 測試：`ui_exec ok.ReaderDrop <卡片路徑>` 走同一段載卡。2026-11-15 以真正的 OLE 拖放（模擬右鍵與左鍵拖）實測：原作卡拖到卡片牆、OK 卡 C041 拖到 3D 區都載入成功。

## 眼睛、眼線、眉毛與頭髮半透明混合（2026-11-22）

使用者：「眼睛、眼框、眉毛應該要跟前髮混色，畫出半透明的效果」，隨後更正：「不是前髮半透明，是頭髮跟眼睛相關的元件半透明混合畫」。原作是卡片的前景設定（`ChaForegroundComponent`）把眼睛／眉毛的 render queue 移到前髮之前；讀卡器原本沒有這個，頭髮（尤其 HairDeck 的單一 `Tripo_` 網格）會把眼睛整個蓋住。

- **材質**：眼睛、眼線、眉毛（`cf_O_mayuge`、`cf_O_eyeline(_low)`、`cf_Ohitomi_*`、`cf_O_gag_eye_*`）改用 `<母材質>_Fg`（`_Fg_Flat`），即街區百人房間的前景母材質（`Tools/GpuPoseAudit/Source/GpuPoseAudit/PrepareForegroundMaterial.cpp`）。新增兩個參數：
  - `__OK_ForegroundThrough`：被頭髮蓋住處顯示多少（街區預設 1＝整個畫在前髮上，讀卡器 0.5＝與頭髮各半混色）。
  - `__OK_ForegroundNear`：只有在眼睛前方這個距離（cm）以內的頭髮才讓它透出來（街區預設 1e6 不限；讀卡器 12）。
  - 舊的 `_Fg` 沒有 `__OK_ForegroundThrough` 時 `prepare_face_materials.lua` 會重做；`_Flat` 變體在來源比它新時重做（這次兩個根目錄各重做 38 個 `_Fg` 與 38 個 `_Fg_Flat`）。
- **頭髮**：她所有的頭髮部件寫入 custom depth／stencil（每個角色自己的 id，1 對 1 的對方頭髮不會讓她的眼睛透出）：頭髮槽（role `hair_*`）、HairDeck／Tripo 頭髮（走自己的材質圖，所以依部件編號而不是材質判斷）、戴在飾品槽的 mod 頭髮（shader 含 hair，或名稱含 hair／kami；刻晴就是這種）。外框殼不寫。`AKKPreviewActor::UpdateForegroundHair` 在 Tick 裡元件數或參數變了才重掃，並把 `r.CustomDepth` 設為 3。`OK_FOREGROUND_DUMP=1` 會列出每個網格的部件編號與是否算頭髮。
- **主控台變數**（即時）：`ok.ForegroundThrough`（預設 0.5，0 回到被頭髮蓋住）、`ok.ForegroundNear`（預設 12 cm）。
- 從背後看時眼睛的法線背對鏡頭，不會透出；被臉、鼻子擋住的眼睛（側臉的另一隻眼）因為擋住的不是頭髮，也不會透出。
- 驗證（2026-11-22，F 讀卡器）：HairDeck 孩子 `keqing×raiden_shogun_101`（1 個頭髮網格）、刻晴（飾品頭髮 4 個網格）、`jeanne×march_7th_301`；正面、側 40°、側 75°，`ok.ForegroundThrough` 0 與 0.5 對照，前髮／側髮下的眼睛與眉毛都以半透明透出。截圖在 `F:\OpenKoikatsu\Saved\OKBreed\fgtest6\`。
