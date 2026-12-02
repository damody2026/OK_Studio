# Mod GUID 目錄的盤點與支援（2026-11-26）

使用者從「洋葱協議（輕量啟動器版）1.5.0」匯出一份 mod GUID 目錄，要求：把對應的 mod 下載下來，再讓本專案支援這些 mod。
這份文件記過程、數字與邊界。目錄本體與所有報表都在 `Saved/ModCatalog/`（本機產物，不進版控）。

## 0. 一張表看完這一輪（2026-11-27 收口）

| 項目 | 數 |
|---|---:|
| 目錄的 KK zipmod 列 | 10,476 |
| 本機已有（索引 ＋ `_BrokenMods` 等旁支） | 6,325 |
| 下載補到的 | **+3 條目錄缺項**（35.78 GB 下載、56 個新檔） |
| 查出來其實已裝（legacy GUID，Sideloader 會 migrate） | **90** |
| 名稱像、實際是別的包（同作者／同系列） | 283 |
| 索引讀錯 GUID 造成的假缺口 | **0** |
| 真的拿不到、不再嘗試 | **4,061**（散包 2,565／整包已不帶 1,048／GUID 寫壞 439／垃圾列 9） |
| 本機有、目錄沒列 | 1,008 |

| 實測 | 結果 |
|---|---|
| 轉 OK 卡 | 195 張真卡，**195 成功、0 失敗**，沒有缺 zipmod |
| 嚴格 `ok_cards.lua verify` | **193 張、0 失敗**（修正前 3 張開不了）；空槽 208 個、severe 44 個 |
| 既有 OK 卡回溯 | `CrowdAPNG` 每 5 張取 1 共 20 張，**0 失敗** |
| 卡片內容變動 | 摘要變的 1／195、總大小 +0.013% |
| 冷開基準 | HEAD 6.14 s 對修正後 6.24 s，`work from scratch` 474 不變（差 1.6%，低於噪音） |

| 改到的共用碼 | 為什麼 | 鎖它的測試 |
|---|---|---|
| `unity.rs`（`parsed_if_cached`、`SOURCES`） | 取樣快取鍵分不出同一個 bundle 的兩份副本，查詢記到錯的模型上 | `unity::bundle_cache_identity_tests`（純單元 ＋ 真 zipmod 的 `#[ignore]`） |
| `clothes_texture.rs`（`named_texture_gpu`） | 改成按 `(archive, entry)` 解析，走來源鍵的快取 | 同上（它是同一條缺陷的另一半） |
| `oklib.rs`（`Store::lookup`） | 基礎庫回答、但嚴格開卡不准用的答案，要寫進正在錄製的卡 | `oklib::card_pack_completeness_tests` |
| `modsindex.rs`（`guid_archive`、`migrated_archive`） | `MigrateAll` 的 legacy GUID 要落到接手的 archive，`StripAll` 的不落 | `modsindex::migration_resolution_tests` |
| `mod_catalog.lua`（`namehits`、`notfound`） | 把「名稱像」與「legacy id」兩個猜測變成逐列的結論 | 無（報表工具，結論寫在 `not_found.tsv` 的 `reason` 欄） |

同時段 F 組修的是 `tree_answers.rs`（`lookup_covered` 精確鍵命中就回傳，改成一律做聯集）與 `gamefs.rs` 的
`overlay_zip`；兩邊不重疊，`gamefs`／`list.rs` 的解析規則我沒有動。日後追同類缺陷時，這三層要分開看：
**解析規則（`list.rs`／`tree_answers.rs`）、來源選擇（`mods.rs`／`modsindex.rs`）、bundle 身分（`unity.rs`）。**
## 1. 盤點（已完成）

工具：[`Tools/mod_catalog.lua`](../Tools/mod_catalog.lua)

```powershell
C:\portable\OpenKoikatsu\Tools\lua\lua.exe C:\portable\OpenKoikatsu\Tools\mod_catalog.lua report
```

`report` 不下載、不改任何東西，只對帳三個來源：

1. 遊戲樹的實體 zipmod —— 讀基礎庫的 `mods_index.db`（開卡時真正查的那個索引），不重走整棵 mods 樹。
2. 這台機器上的其他 zipmod 樹 —— `_BrokenMods`、`_mod_backups`、`ForKK`，逐包讀 `manifest.xml` 的 `<guid>`。
3. [`Tools/base_library_shared_mods.txt`](../Tools/base_library_shared_mods.txt) —— 決定哪些 mod 轉進基礎庫。

產出 `Saved/ModCatalog/report.json`、`present.tsv`、`missing.tsv`、`not_in_catalog.tsv`。

### 數字

| 項目 | 數 |
|---|---:|
| 目錄的 KK zipmod 列 | 10,476 |
| 其中本機 `mods_index.db` 已有 | 6,266 |
| 其中在 `_BrokenMods`／`_mod_backups`／`ForKK` 找到 | 56 |
| 目錄內重複 GUID 的列 | 2 |
| **本機沒有** | **4,154** |
| └ 垃圾／佔位列（無 GUID、名稱 `Unknown`、純數字 id 當名稱） | 12 |
| └ GUID 命名空間在本機由 Sideloader Modpack 提供（公開來源可整包拿） | 1,134 |
| └ GUID 寫壞但名稱是真的（`2500` = NekoLingerie 這種） | 440 |
| └ 單一作者散包／來源不明 | 2,568 |
| 缺的列裡，名稱出現在本機某個檔名中（很可能其實已裝，只是 GUID 讀法不同） | 163 |
| 本機有、目錄沒列的 GUID | 1,008 |

本機環境：遊戲根目錄 `D:\KoikatuSunshinezz`（README／`Config/DefaultGame.ini` 寫的 `C:\portable\KoikatuSunshine`、
`D:\KoikatuSunshine` 都不存在），`mods/` 下 7,296 個 zipmod、110.2 GiB，索引記 7,273 個不同 GUID、23,752 條 bundle 覆寫，
`built_at_unix=1795520285`（2026-11-24）。D 碟剩 527 GB。

分組：`Sideloader Modpack` 3,897、`KKSImportedMods` 2,053、`Sideloader Modpack - Studio` 1,174，其餘為各 Sideloader
分支包與 BetterPenetration 等。

缺的列裡最大的命名空間（前幾名）：無命名空間 2,150、`com` 163、`mrdelegado` 144、`illusionmods` 97、`mozeeiab` 89、
`kks` 83、`coolcoffee` 61、`kx` 47、`a-fan` 46、`augh` 35；非垃圾的缺列共涉及 303 個命名空間。

### 盤點的邊界

- 目錄與本機是兩份不同快照：本機另有 1,008 個目錄沒列的 GUID，所以這份目錄不是「本機應該有的清單」，而是使用者另一套
  收藏的清單。「缺」只表示「這個 install 沒有」。
- 本專案自己的 19 條 `org.openkoikatsu.*` 不是要下載的東西；19 條都在本機（`Mods/` 與 `Tools/ok-mod/examples/`），已確認。
- `base_library_shared_mods.txt` 自 2026-11-24 起第一行就是 `mods/`（整棵樹都算共用資源），所以 27 條路徑全部能對上索引，
  「共用」對這次盤點不是一個篩選條件。
- 垃圾列的判定只看「這一列能不能指認一個 mod」：GUID 寫壞但名稱有意義的歸 `odd-guid`，不算垃圾。

## 2. 下載（分批進行中）

### 來源與工具

官方分發只有一條：遊戲目錄裡的 `[UTILITY] KKManager`（v1.1.0）的 `StandaloneUpdater.exe`。它自己向
`Resources.UpdateSourcesUrl` 取回來源清單（本機已有快取檔 `UpdateSources`，5 個來源），**憑證與連線都由它自己處理，
這邊不碰也不看**。沒有找到不帶憑證的公開 HTTP 鏡像；散包（Patreon／Booth 等各作者自分發）沒有可自動抓的來源。

整套 Sideloader Modpack 對一個空的安裝是 **35.62 GB**，分成 8 個 update task：

| task | 日期 | 大小 |
|---|---|---:|
| Sideloader Modpack | 2026-07-28 | 26.67 GB |
| Sideloader Modpack - Animations for main game and studio | 2024-03-17 | 2.38 GB |
| Sideloader Modpack - Exclusive KK and KKS | 2026-07-28 | 178.82 MB |
| Sideloader Modpack - KKS Exclusive | 2024-05-09 | 1004.49 MB |
| Sideloader Modpack - Maps for Koikatsu Sunshine | 2026-07-28 | 5.33 GB |
| Sideloader Modpack - Shaders for KK_MaterialEditor | 2026-06-05 | 22.79 MB |
| Sideloader Modpack - Uncensors for KK_UncensorSelector | 2025-08-13 | 145.04 MB |
| Sideloader Modpack - Uncensors for KKS_UncensorSelector | 2024-12-20 | 89.78 MB |

### 為什麼不讓它直接更新遊戲目錄

KKManager 的更新流程會**刪除來源沒有的本機檔案**：`UpdateSourceBase::ProcessDirectory` 收到
`updateInfo.RemoveExtraClientFiles`（由**來源的 manifest** 決定，不是使用者選項），為所有沒對上的本機檔產生
`DeleteFileUpdateItem`，`UpdateItem::Update` 直接 `SafeDelete`；選單畫面也明說「紅色是會被移除的 mod」。
本機有 1,008 個目錄沒列的 GUID（使用者另一套收藏），一個都不能掉，所以：

**更新程式一律指向一個空的暫存安裝 `D:\ModpackStage\KKS`**（只有 `KoikatsuSunshine.exe`、`mods/`、`abdata/`、
`UserData/`、`BepInEx/`），那裡沒有東西可刪；下載完再用 [`Tools/mod_stage_merge.lua`](../Tools/mod_stage_merge.lua)
**只加不刪**地併進 `D:\KoikatuSunshinezz\mods`：本機沒有的路徑才加（同磁碟用 hard link），同路徑同 SHA-256 的跳過，
同路徑但內容不同的**留著不覆蓋**並列進 `merge_conflicts.tsv`。

P2P 傳輸與 UPnP 連接埠轉發（更新程式預設兩個都勾）**都關掉**：不往外上傳、不開連接埠，只從中央伺服器下載。

### 邊界

- hard link 併入表示暫存樹與遊戲樹指向同一份資料：刪掉暫存檔不影響遊戲樹，但**就地覆寫**同一個檔會同時改到兩邊。
- 35.62 GB 是「空安裝」的量，不是本機缺的量；實際新增多少以每批 `merge_added.tsv` 為準。

### 批次紀錄

| 批 | task | 下載 | 暫存 zipmod | 併進遊戲樹 | 已相同 | 衝突 | 遊戲樹檔案數 |
|---|---|---:|---:|---:|---:|---:|---|
| 1（試跑） | Exclusive KK and KKS | 179.45 MiB | 45 | 2 | 43 | 0 | 7327 → 7329 |
| 2 | Animations／KKS Exclusive／Maps／Shaders／Uncensors KK／Uncensors KKS | 8.94 GB | 176 | 22（0.50 GiB） | 154 | 0 | 7329 → 7351 |
| 3 | Sideloader Modpack（本體） | 26.67 GB | 4,244 | **426（4.95 GiB）** | 3,994 | 0 | 7351 → **7777** |
| | **合計** | 35.78 GB | 4,465 | **450（5.45 GiB）** | 4,191 | **0** | 7,327 → 7,777（110.2 → 115.9 GiB） |

三批加起來只有 **450 個檔是本機沒有的**（4,191 個 SHA-256 完全相同，0 個衝突、0 個被覆蓋或刪除）。
第 2 批新增的 22 個裡 11 個是 `KK_MaterialEditor` 的 shader 包；第 3 批新增的 426 個集中在少數作者目錄
（`Ktan` 44、`JohnDoe` 42、`anse` 33、`LeiseHG` 11、`Cetol` 11…）。

### 只加不刪會製造 GUID 碰撞，要收回來

重建索引後才看出來：新增的 426 個檔裡 **394 個的 GUID 本機早就有**，只是放在另一個路徑（使用者自己重打包的
`KKSImportedMods/…/<作者>/mod/`），官方整包又以 `Sideloader Modpack/<作者>/` 放了一份。KKManager 正常更新會把舊的
那份刪掉，所以官方樹不會有這種重複；這次為了不碰使用者的收藏改成只加不刪，就把重複留下了。

**一個 GUID 只能對到一個壓縮檔**：Sideloader 解析 GUID 時只取其中一個、其餘只留警告，基礎庫的 `mods_index.db`
同樣會出現兩筆，開卡時可能拿到另一份的 bundle。合併前整棵樹幾乎沒有重複（7,273 筆 ≈ 7,274 個不同 GUID），
394 個碰撞全是這次合併造成的，所以用 [`Tools/mod_dupe_guard.lua`](../Tools/mod_dupe_guard.lua) 收回：

```powershell
C:\portable\OpenKoikatsu\Tools\lua\lua.exe C:\portable\OpenKoikatsu\Tools\mod_dupe_guard.lua --game D:/KoikatuSunshinezz --added D:/ModpackStage/KKS/merge_added.tsv --quarantine D:/ModpackStage/KKS_dupes --apply
```

它**只動 `merge_added.tsv` 裡列的檔**（也就是只動這次自己加進去的），所以碰不到使用者原有的任何一個 zipmod；
移走的檔保留相對路徑放到 `D:\ModpackStage\KKS_dupes\`，要還原直接搬回去。394 個裡只有 **3 個**的版本號比留下的那份新
（`pack_newer.tsv`：Creamstar Gloves v1.1 vs v1.0、Evaan Naruto v1.62 vs v1.2、WW_WeaponAccs v2.5.2 vs v2.4）；
要換成新版就得搬走使用者原有的那一份，那是刪使用者檔案的範圍，所以**沒有自動做**，只列出來。

收回後索引剩 43 個重複 GUID，全部是官方整包自己的結構（同一個 GUID 的 KK 版與 KKS 版各一個檔、`AleX v1.0 (3)/(4)`
這種），不是這次造成的，留著。

### 下載的淨結果

| 項目 | 下載前 | 下載後 |
|---|---:|---:|
| 遊戲樹 zipmod 檔案數 | 7,327 | **7,383**（+56） |
| 遊戲樹容量 | 110.2 GiB | **111.4 GiB** |
| 索引的 GUID／bundle 覆寫 | 7,273／23,752 | **7,351／23,951** |
| 目錄對得上的列 | 6,322 | **6,325** |
| 目錄缺的列 | 4,154 | **4,151** |

**35.78 GB 下載換到 56 個檔、3 條目錄缺項。** 本機這套 Sideloader Modpack 本來就幾乎等於官方 2026-07-28 的版本，
目錄裡那 4,151 條缺項**不在官方整包裡**，整包補不到它們；下載前無法知道這件事（只能看到整包 35.62 GB），
所以這 35.78 GB 不算白跑，但結論很明確：**剩下的只能逐個散包找，沒有可自動化的來源**。

試跑的結論：45 個檔裡 43 個本機已有且 SHA-256 相同，真正新增只有 2 個。**整包大小不等於缺的量**，本機這套
Sideloader Modpack 已經很接近官方 2026-07-28 的版本；後面兩批預期新增比例也不會高，但只有下完才知道。

操作上要知道的（每次跑都會遇到）：更新程式會先跳「New version is available」（選否，不自更新）、再跳
「P2P Update Transfer Settings」（兩個勾都要取消再 Apply，設定不會記住），最後才是 task 選單。這些視窗只能用
送到該 HWND 的訊息操作（`WM_KEYDOWN` 空白鍵最可靠），**不可以用螢幕座標點**：這台機器前台常是別組的 Unreal，
照座標點會點到別人的視窗（見 `Docs/ERROR_LOG.md` 2026-11-27 那條）。

### 找不到的那 4,151 條，為什麼找不到

```powershell
C:\portable\OpenKoikatsu\Tools\lua\lua.exe C:\portable\OpenKoikatsu\Tools\mod_catalog.lua notfound
```

逐列寫進 `Saved/ModCatalog/not_found.tsv`（本機產物），原因只有四種：

| 類 | 數 | 原因 |
|---|---:|---|
| `standalone` | 2,566 | 單一作者自分發（Patreon／Booth／各家 uploader），沒有可自動抓的來源 |
| `modpack-namespace` | 1,133 | 命名空間屬於官方整包，但 2026-07-28 的整包已經沒有這個 GUID（上游改名或移除）；整包是唯一可自動化的來源 |
| `odd-guid` | 440 | GUID 寫壞（`2500` 這種），只剩名稱可查，要人工按名稱搜尋 |
| `junk` | 12 | 這一列指認不了任何 mod（沒 GUID、名稱 `Unknown`、純數字 id 當名稱） |

涉及 302 個命名空間，最大的是 `com` 162、`mrdelegado` 144、`illusionmods` 97、`mozeeiab` 89、`kks` 83。
這些**不再嘗試自動下載**：沒有來源可查，硬湊只會裝到來路不明的檔。那 162 條「名稱出現在本機某個檔名中」的列
是第 3 步 `mods.rs` 的題目（可能其實已裝、只是 GUID 讀法不同），不是下載的題目。

## 3. 支援：拿真卡實測（已完成一輪）

卡片族群（`Saved/ModCatalog/test_cards.txt`）：遊戲 `UserData/chara/female` 的 142 張，加上 `D:\KKS人物卡`
整棵樹裡**真的是人物卡**的 53 張，共 195 張。那棵樹底下 291 個 PNG 只有 53 個是卡，其餘是 overlay／maintex
貼圖（轉卡會報 `shown outfit: eof i32`），用「檔案裡有沒有 `KoiKatuChara` 標記」篩出來。

```powershell
C:\portable\OpenKoikatsu\Tools\lua\lua.exe C:\portable\OpenKoikatsu\Tools\ok_cards.lua convert C:\portable\OpenKoikatsu\Saved\ModCatalog\test_cards.txt C:\portable\OpenKoikatsu\Saved\ModCatalog\okcards_test --zipmods D:/KoikatuSunshinezz/mods --workers 4
C:\portable\OpenKoikatsu\Tools\lua\lua.exe C:\portable\OpenKoikatsu\Tools\mod_catalog.lua demand --dir C:\portable\OpenKoikatsu\Saved\ModCatalog\convert_test.log
C:\portable\OpenKoikatsu\Tools\lua\lua.exe C:\portable\OpenKoikatsu\Tools\ok_cards.lua verify C:\portable\OpenKoikatsu\Saved\ModCatalog\okcards_test --jobs 4 --report C:\portable\OpenKoikatsu\Saved\ModCatalog\verify_test.json
```

### 轉卡：195 張全過，沒有缺 zipmod

`195 made, 0 failed in 619.4s`（12.28 s 一張，4 個 worker）。**`absent=` 全空**：整包補完＋索引重建後，
這 195 張卡要的 zipmod 一個都不缺。24 張卡有 62 個空槽，逐個追完都不是程式問題：

- 11 個 GUID 索引裡沒有（`klnp`、`pandaman_snekers`、`[RoastDuck]Kipfel_headmod`、`[AgentSKADI]*`、`[纸鸢]露西`…）
  —— mod 沒裝，而且連使用者那份目錄都沒列，官方整包也沒有。
- `id=99999999 guid=` 是原版「無」的空槽，不是缺口。
- `moderchan.HairExtensionPack`（索引有這個 archive）追到底：卡片要 `cat=122 id=1894`，本機裝的 v1.1.1 只有
  1880–1892、Vol2 是 1897 起，**1894 屬於中間某個版本**。原作遊戲開同一張卡也會缺這個部件。

所以這一輪**沒有「因為這些 mod 而失敗」的類別可以修**，也沒有出現「shader 不支援」。

### 嚴格 verify：193 張裡 3 張開不了，是既有的錄製面缺口（不是這次 mod 造成的）

`verify: 193 cards, 3 failed, 208 outfits lack items (44 severe)`。空槽那 208 筆與上面同源（mod 沒裝）。

> **2026-11-30 更正**：上面那句「與上面同源」原本是推論。實際逐張查過的只有 **44 條 severe 裡的 2 條**：
> `鳴潮 泱泱` 的原作卡自己寫著 `99999999`（Sideloader 存檔時解析不到的佔位 id），`KK_103523` 的
> `hair cat=101 id=500` 在卡的 UAR 表裡根本沒有條目（那張卡只有 3 條 ClothesBot）。**這 2 條確定不是我們的 bug；
> 另外 42 條沒有逐條查過**，不能當成都已經解釋。
3 張失敗的是真 bug，而且**三張都踩同一件事**：

| 卡 | 開不了的服裝 | 問的問題 | 那個 bundle 由幾個 archive 提供 |
|---|---|---|---|
| `KK_298455.png` | outfit 5 | `texture_gpu_named <model> ztoki_socks_00_00_t`、`okLt override abdata/chara/ztoki/ztoki_04_socks_00.unity3d` | 2 |
| `Hayase_yuuka_keiyuu_V1_02 For KKS.png` | outfit 5 | `okLt override abdata/chara/kurisu_jacket.unity3d` | 3 |
| `KK_103512.png` | outfit 6 | 同 ztoki socks | 2 |

重現（單一 worker、11 秒，每次都一樣）：

```powershell
C:\portable\OpenKoikatsu\Tools\ok-extract\target\release\ok-extract.exe X:/NoGame --oklib strict-check C:\portable\OpenKoikatsu\Content\IndependentResources\base_v1 "C:\portable\OpenKoikatsu\Saved\ModCatalog\okcards_test\KK_298455.png"
```

診斷：轉卡成功（`parts=74`、`absent=` 空），但嚴格開卡時那套服裝問的 `override`／`texture_gpu_named` 在卡內
沒有答案，錯誤訊息自己標了 `UNMEMOIZED ParsedBundle::with_serialized ... <- motion_catalogue::build`——**錄製
那一趟走到了 memo 以外的原始 Unity 載入器，所以沒有錄下來**；兩張卡的同一張貼圖算出不同的 model id
（`13ae0f…a98af635…` 與 `13ae0f…f381ebb5…`），和「那個 bundle 有 2–3 個 archive 都宣告覆寫」對得上：
錄製與嚴格開卡選到不同的 archive，memo key 就對不上。`--oklib seal` 補不了（連 `X:/NoGame` 與真遊戲目錄都試過），
它自己的開卡又缺 5 筆 `okLt cat`（401 眼影／410、411 眼睛高光／420、423 身體），所以**修法不是補卡，是補錄製面**。

**這不是這次下載造成的**：三個 bundle 的覆寫 archive 全部是本機原有的（不在 `merge_added.tsv`，也不在
`KKS_dupes/quarantined.tsv`）；重複覆寫在合併前就存在。這是既有的錄製面缺口，影響 193 張裡 3 張（1.6%）。

**沒有動 `ok-extract`**：錄製面的改動會改變每張卡的轉換結果，而開卡路徑是 C／E／F 三組共用的程式碼
（改了要 `cargo check` ＋ 建兩個 Unreal 目標）。這一輪沒有任何證據顯示它和這批 mod 有關，所以留成待辦交給
負責開卡／sealing 的人，不在這裡動刀。開卡路徑沒改，因此也沒有跑冷開基準（`card_open_baseline.lua`）；
`unreal_slot` 上 e-cardload 的獨佔量測還在排，現在跑只會互相污染。

### 讀卡器實機測試：還沒做

要佔 Unreal slot，排在 e-cardload 的獨佔量測後面。要測的是上面那 3 張卡與幾張用到新增 56 個 zipmod 的卡。

## 4. 那 3 張卡：查到哪裡、改了什麼、為什麼先停手（2026-11-27）

協調者要求把這 3 張卡修掉（「讓兩邊用同一個確定性規則選 archive」）。查下去證據比原本的猜測具體，但**兩次嘗試都沒修好，
已全部回退**，`Tools/ok-extract` 現在是乾淨的 HEAD。下面是接手的人需要的全部線索。

### 機制（確定的部分）

`abdata/chara/ztoki/ztoki_04_socks_00.unity3d` 由兩個 archive 提供，**長度相同、內容不同**：

| 模型 id | 來源 archive |
|---|---|
| `13ae0f0000000000f381ebb54f4b4331` | `KKSImportedMods/付费作者系列含mod2/游戏Cetol/mods/[ztokki]Long Socks.zipmod` |
| `13ae0f0000000000a98af6354f4b4331` | `Sideloader Modpack/RSkoi/[RSkoi]Moved Long Socks.zipmod` |

模型 id 是 bundle bytes 的「長度＋CRC-32」（`oklib::id_of`），所以兩份副本是兩個不同的模型，兩個都在基礎庫裡
（`ok-extract X:/NoGame --oklib model <base_v1> <id>` 各自印出自己的 archive）。

轉出來的卡（`--oklib pack-keys`）**同時錄了兩個模型**：`f381ebb5…` 9 筆（網格、renderer_map、blend shape…），
`a98af635…` 22 筆，而 `texture_gpu_named ztoki_socks_00_00_t／_mc` 只錄在 **`a98af635…`（RSkoi）**。
嚴格開卡時問的是 **`f381ebb5…`（ztokki）** 的同一張貼圖 → 沒有答案 → 開卡失敗。
也就是**同一次錄製裡，網格和貼圖走了不同的 archive**。錯誤訊息裡的
`<- 10: ok_extract::motion_catalogue::build` 是 backtrace 取框取歪了，與動作目錄無關，不要跟著它找。

相關的兩個取用點：

- 網格：`entries.rs::meshes_for_entry(game_root, zip, entry)` → `accessories.rs::accessory_bundle_source_uncached`，
  順序是「entry 的 archive → override 索引 → 遊戲 abdata」。
- 貼圖：`clothes_texture.rs::named_texture_gpu` / `clothes_texture.rs:17` 的 sampling，順序是
  「`entry.extra["__zip"]` → `override_bundle_with_source`（索引）→ 遊戲 abdata」。

兩邊「entry 的 archive」不是同一個東西（傳進來的 `zip` vs `entry.extra["__zip"]`），任一邊第一順位落空就會掉到
索引或 abdata，於是取到另一份副本。重播（`X:/NoGame`）沒有樹可問，索引那一層必然落空，只剩基礎庫依邏輯路徑給的那份。

### 試過、沒用、已回退

1. **把「網格實際讀的那個 archive」錄成該 bundle 的 `override` 答案**（`mods::record_bundle_source`，由
   `accessory_bundle_source_uncached` 第一分支呼叫）。卡裡的 override 答案從 19 筆變成 55 筆，**確實有錄到**
   `abdata/chara/ztoki/ztoki_04_socks_00.unity3d`，但重播仍然問 `f381ebb5…`：貼圖那條路沒有經過這個答案。
2. **再加一層 per-open 綁定**（同一次開卡裡，某個 bundle 第一次讀自哪個 archive，之後所有讀取都用它；
   `override_bundle_source` 先查這張表）。仍然失敗，而且這個做法本身有問題：entry 的預取是多執行緒的，
   「誰先讀到」不是確定的，拿它當確定性規則會變成另一種不確定。

兩次都用那 3 張卡實測（轉卡→`ok_cards.lua verify`），都還是 3 張失敗，所以**沒有留下任何未驗證的共用碼改動**。

### 接手的人下一步該做什麼

加一行 instrumentation（建議 `OK_DEBUG_BUNDLE_SOURCE=1` 之類的環境變數開關），在這三處各印一次
`(entry.category_no, entry.id, main_ab, 走到第幾個分支, archive, 模型 id)`：
`accessories.rs::accessory_bundle_source_uncached`、`clothes_texture.rs::named_texture_gpu`、
`clothes_texture.rs` 的 sampling。錄製一次、嚴格開卡一次，兩份輸出 diff，就能直接看到哪一條路在哪一步岔開。
修法再照岔開的那一步決定（最可能是讓貼圖和網格用同一個來源，而不是各自 fallback），並在 `Tools/ok-extract`
加單元測試把規則鎖住：兩個 archive 提供同一個 bundle 時，一次開卡只能看到一個模型 id。

重現（11 秒，每次一樣）：

```powershell
C:\portable\OpenKoikatsu\Tools\lua\lua.exe C:\portable\OpenKoikatsu\Tools\ok_cards.lua convert C:\portable\OpenKoikatsu\Saved\ModCatalog\three_cards.txt C:\portable\OpenKoikatsu\Saved\ModCatalog\okcards_fix --zipmods D:/KoikatuSunshinezz/mods --workers 2
C:\portable\OpenKoikatsu\Tools\lua\lua.exe C:\portable\OpenKoikatsu\Tools\ok_cards.lua verify C:\portable\OpenKoikatsu\Saved\ModCatalog\okcards_fix --jobs 2
```

三張卡：`KK_298455.png`（outfit 5）、`KK_103512.png`（outfit 6）、`Hayase_yuuka_keiyuu_V1_02 For KKS.png`（outfit 5），
都在 `D:\KoikatuSunshinezz\UserData\chara\female\`。

### 追加：instrumentation 做好了，而且已經指出真正的岔路（2026-11-27）

`OK_DEBUG_BUNDLE_SOURCE=1` 會在三個取 bundle 的分支各印一行
`BUNDLESRC <site> cat=<類> id=<項> ab=<bundle> model=<模型 id> zip=<archive>`
（`mods::debug_bundle_source`，預設關閉；`mesh/entry-zip`、`mesh/override`、`mesh/abdata`、`texture/__zip`、
`texture/override`、`texture/abdata`）。錄製與嚴格開卡各跑一次、diff 兩份輸出：

```powershell
$env:OK_DEBUG_BUNDLE_SOURCE=1; $env:OK_NOCACHE=1; C:\portable\OpenKoikatsu\Tools\ok-extract\target\release\ok-extract.exe D:/KoikatuSunshinezz/mods --oklib cards C:\portable\OpenKoikatsu\Content\IndependentResources\base_v1 C:\portable\OpenKoikatsu\Saved\ModCatalog\one_card.txt C:\portable\OpenKoikatsu\Saved\ModCatalog\okcards_dbg
```

```powershell
$env:OK_DEBUG_BUNDLE_SOURCE=1; C:\portable\OpenKoikatsu\Tools\ok-extract\target\release\ok-extract.exe X:/NoGame --oklib strict-check C:\portable\OpenKoikatsu\Content\IndependentResources\base_v1 "C:\portable\OpenKoikatsu\Saved\ModCatalog\okcards_dbg\KK_298455.png"
```

結果（`KK_298455`）：**同一個項目 id 2810（「長めのニーソ」）同時登記在兩個分類，而且來自不同 archive**——

| | 錄製 | 嚴格開卡 |
|---|---|---|
| `cat=110`（kind=5） | `[RSkoi]Moved Long Socks.zipmod` → `a98af635…` | 同上，有出現 |
| `cat=111`（kind=6，卡片的 socks 槽） | `[ztokki]Long Socks.zipmod` → `f381ebb5…` | **完全沒出現** |

也就是說：**岔路不在「選哪個 archive」，而在重播時 cat=111 這一項根本沒被解析出來**（錄製時兩類都讀了，
嚴格開卡只剩 cat=110），於是 socks 槽要的 `f381ebb5…` 貼圖沒人答。前面「讓兩邊用同一個規則選 archive」
的兩種改法沒用，正是因為兩邊本來就用同一條分支（`mesh/entry-zip`／`texture/__zip`），差別在**目錄本身**：
卡片的 `cat` 答案裡沒有 (110,2810) 也沒有 (111,2810)，目錄是用一整塊 `cat-view` 重播的。

下一步因此很明確：看 `list.rs::load_mods_catalog_view` 重播 `cat-view` 時，同一個 id 在兩個分類、由兩個 archive
提供的情況是怎麼收斂的（很可能一個 id 只留下一筆，於是 cat=111 被 cat=110 蓋掉）。規則要能同時容納兩類，
單元測試就鎖這件事：兩個 archive 各自在不同分類登記同一個 id，重播後兩個分類都還在、各自指向自己的 archive。

再往下一層看到的（供接手的人直接用）：`list.rs::load_mods_catalog_view` 重播時，目錄是**只用卡片錄下來的
`cat`／`cat-slot` 答案**重建的（`cat-view` 只是一個「這張卡有目錄答案」的標記，本身沒有內容）。而這張卡的
`pack-keys` 裡**既沒有 (110,2810) 也沒有 (111,2810)**——它實際穿的那兩個項目，目錄答案根本沒錄進去。
所以重播時 cat=111 解析不出來，自然不會走到任何取 bundle 的分支。

要查的是「為什麼這兩項沒被錄」。兩個明顯的候選：

1. `TreeCatalog::log`（`list.rs:126`）在 `__zip` 無法轉成相對路徑時**直接 `return`，把整筆答案丟掉**，而且沒有
   任何訊息。錄製時這些 archive 的路徑長成 `…/base_v1\mods\KKSImportedMods/…`（基礎庫的 gamefs 視圖），
   和 `tree_answers::relative` 的前綴是不是一致要確認。
2. 這兩項可能根本不是經由 `ChaListCatalog::get`／`get_slot` 取得的（只有這兩條會 `log`），而是從
   `entries()`／`by_id` 整批取的，那條路沒有錄。

修好之後的單元測試建議鎖兩件事：同一個 id 在兩個分類、由兩個 archive 提供時，(a) 兩個分類的答案都要錄進卡，
(b) 重播時各自指回自己的 archive（模型 id 不同）。

### 根因鏈（到目前為止查實的）與第三次嘗試

1. 兩個 zipmod 送出**同一個 `abdata/list/characustom/ztoki_04L_socks_00_co_socks_00.csv` 路徑、內容不同**的清單檔：
   `[ztokki]Long Socks.zipmod` 宣告 **cat 111**（襪子），`[RSkoi]Moved Long Socks.zipmod` 宣告 **cat 110**，
   兩邊都有項目 id 2810「長めのニーソ」。已用 `ok-luakit zip-read --suffix .csv` 逐檔確認。
2. 錄製時走真實的樹，兩個 archive 各讀各的，所以兩類都在（instrumentation 兩行都印得出來）。
3. 重播時目錄是從基礎庫的視圖重建的，而那個視圖**依邏輯路徑**回答 `abdata/list/...csv`，兩份同路徑的清單只剩一份
   （留下的是 cat 110），於是 cat 111 整類消失。
4. 卡片 outfit 5 的 socks 槽要的正是 cat 111 那一項；它消失後，那塊的貼圖被問到 `f381ebb5…` 這個模型上，
   而卡內的貼圖是錄在另一份副本 `a98af635…`，於是「4 個問題沒有答案」。

第三次嘗試：`list.rs::load_mods_catalog_tree` 的卡內目錄快照 memo key 原本是
`format!("catalog\n{key:?}")`，而 `key` 裡有**這台機器的絕對 mods 路徑**與該樹的簽章，所以重播（根是
`X:/NoGame`）永遠不會命中，只能照第 3 點重建。把它改成固定的 `"catalog"`（一張卡只有一份目錄）後重測三張卡：
**仍然三張失敗**，已回退。推測快照在錄製時根本沒寫進卡（`put(RES, …)` 的條件還沒查），或重播另有一條更早的路。

所以目前落在第 3 點與第 4 點之間：**要嘛讓基礎庫視圖的清單檔也按 archive 分開（像 bundle 那樣用
`mods/<archive>|entry` 當鍵），要嘛讓卡片自己把用到的目錄項目錄進去並在重播時真的被用到**。三次嘗試都用那三張卡
實測、都沒過、都已回退，共用碼現在只多了那個預設關閉的 `OK_DEBUG_BUNDLE_SOURCE`。

### 修了一個真的缺口：基礎庫回答的答案要進卡（2026-11-27）

協調者指定的「視圖按 archive 分清單檔」查下去**不是缺口**：`view_catalog` → `tagged_zip_catalog` →
`catalog_from_zipmod` 本來就是逐個 archive 讀自己的 CSV，兩個分類（110／111）也是不同的鍵，不會互相蓋掉。
真正的缺口在另一層：

`oklib::Store::lookup` 命中基礎庫的記錄就直接回傳。對**共用**模型沒問題（嚴格開卡可以用基礎庫），但
`shared-ignore` 排除的模型（第三方 mod 的那 3,889 個，列在 `models/.gitignore`）**嚴格開卡不准向基礎庫要**
（`okstrict::library_model`）。於是錄製時由基礎庫回答的那些查詢，卡裡沒有、重播又不准用，就變成
「N 個問題沒有答案」，而轉卡當下一個 gap 都不報。

修法（`Tools/ok-extract/src/oklib.rs`，`lookup`）：基礎庫回答時，若
`!library_model(id) || !library_answer(query)`，把這筆答案也寫進正在錄製的卡包。單元測試
`oklib::card_pack_completeness_tests::a_library_answer_is_copied_into_the_card_being_recorded` 鎖住它
（把修正關掉會紅，已驗過）。

量出來的影響（協調者第 4 步要的數字，195 張卡重轉前後對比）：

| 項目 | 結果 |
|---|---|
| 轉卡 | 195 張、0 失敗（11.76 s 一張，與修正前的 12.28 s 同一量級） |
| 內容摘要變了的卡 | **195 張裡 1 張**（`星街彗星.png`） |
| 卡片總大小 | 5,774,977,549 → 5,774,649,656 bytes（**−0.006%**） |
| 嚴格 verify | 193 張裡 3 張失敗、208 個空槽（44 severe）——**和修正前完全一樣，沒有退步** |
| 既有 OK 卡（`Content/CharacterCards/CrowdAPNG`，每 5 張取 1 共 20 張） | **0 失敗**；這個改動只動錄製，不動重播，舊卡本來就不受影響 |

**但那 3 張卡還是沒修好。** 這個修正讓缺的問題從 4～5 個降到 2～4 個，單獨轉 `KK_103512` 時一度全過，
換個 worker 數又失敗——**會不會補上取決於那次轉換裡是不是「基礎庫回答了」這條路**，有些查詢根本沒走到 memo
（行程內的快取先答了，什麼都沒錄）。所以還差一步：**錄製時凡是會進入卡的模型，其答案不能靠行程內快取跳過記錄**。

另外再試並回退的：把「網格實際讀的 archive」錄成 `override` 答案（第一次與這次各試一遍）。它讓重播改去找那個
archive，而卡包裡不一定有該 archive 的 entry，`KK_298455` 的未答問題反而從 4 個變成 8 個。兩次都回退。

### 那 3 張卡修好了：根因是 bundle 快取的取樣鍵分不出同一個 bundle 的兩份副本（2026-11-27）

前面三次嘗試都走錯層。真正的根因在 `unity.rs` 的 parsed-bundle 快取：

`content_key` 是**取樣**雜湊（長度＋頭尾各 128 bytes＋n/4、n/2、3n/4 各 32 bytes）。兩個 archive 各自帶著同一個
`abdata/...unity3d`、只在別處有幾個 byte 不同時，**兩份副本的取樣鍵一模一樣**，於是
`parse_bundle_ref`／`parsed_if_cached` 會把先前解析好的**另一個 archive 的那一份**交回去。它的模型 id 是另一個
（id＝長度＋全檔 CRC），所以這次開卡的查詢全部被記在**錯的模型**上，卡片自己的嚴格開卡再去問就沒有人寫過答案。
這解釋了為什麼現象「換 worker 數就變」——誰先把哪一份塞進快取是時序決定的。

用真 zipmod 寫的測試鎖住這件事（`unity::bundle_cache_identity_tests`）：

- `the_sampled_cache_key_cannot_tell_two_copies_of_a_bundle_apart`：純單元，造兩份只差一個 byte 的同長副本，
  斷言取樣鍵相同、全檔 id 不同。
- `two_archives_of_one_bundle_are_two_models`（`#[ignore]`，要真檔）：拿本機兩個 archive 的同一個 bundle，
  斷言長度相同、`content_key` 相同、`content_id` 不同。已實跑通過。

三處修正：

1. `unity::parsed_if_cached`：命中後比對身分（`hit.lib != source_bundle_id(bytes)` 就當 miss）。身分是全檔 CRC，
   而這條路每次查詢都會走，所以身分**按活著的來源記一次**（`SOURCES` 多一個欄位，見下）。沒有基礎庫時維持原本
   的 token 檢查。
2. `clothes_texture::named_texture_gpu`：原本先挑 bytes 再解析，改成**按 (archive, entry) 解析**，
   entry 自己的 zip → override archive → `abdata`，三條路各自用 `parse_bundle_zip_cached`／`parse_bundle_path_cached`
   （這兩個快取用的是來源鍵，不是取樣鍵）。
3. `unity::SOURCES`：活著的來源多存一個「這份 bytes 的模型 id」。id 是全檔 CRC，每次查詢都算的話冷開會慢 19%；
   每個來源算一次就量不出來（見下表）。死掉的項目在新來源註冊前就被清掉，所以同一個位址＋長度回來時找不到舊 id；
   另外存了「當時基礎庫是否啟用」，因為那會決定 id 是什麼。

結果：

| 項目 | 結果 |
|---|---|
| 那 3 張卡（`KK_103512`、`KK_298455`、`星街彗星`） | 重轉後 **`ok_cards.lua verify` 全過** |
| 195 張卡重轉 | 195 張、0 失敗 |
| 嚴格 verify | **193 張、0 失敗**（修正前 3 張失敗）；空槽 208／severe 44，與修正前一樣 |
| 內容摘要變了的卡 | 195 張裡 **1 張**；卡片總大小 **+0.013%**（不是大面積改變） |
| 既有 OK 卡回溯（`CrowdAPNG` 每 5 張取 1，共 20 張，最終版 binary） | **0 失敗** |
| `cargo test --release --lib` | 559 passed、1 failed——唯一的紅是 `appearance::properties::plugins::tests::known_integer_and_string_fields_are_offered_with_their_type`，**HEAD 本來就紅**，不是這次造成的 |

冷開基準（`Tools/card_open_baseline.lua`，`E:/OKPackage/TestCards-20261118` 六張卡，5 輪）：

| 版本 | 總計中位數 | work from scratch |
|---|---|---|
| HEAD（同一時段量的對照） | 6.14 s | 474 |
| 本次修正 | 6.24 s | 474 |
| 身分檢查每次查詢都算 CRC 的中間版本 | 6.41 s | 474 |

`work from scratch` 完全沒變，總時間差 1.6%（低於可讀的 3%），所以這個修正的成本量不出來。
和 `latest.json` 裡 11-18 那次（commit b86423134、5.39 s）比會看到 +16%，那是這段期間其他改動與機器狀態的差，
不是這次的：同一時段的 HEAD 對照就是 6.14 s。
## 5. 兩個收尾問題的答案（2026-11-27）

### 5.1 「名稱已在本機檔名出現」的那些列：不是 GUID 讀法的問題

§1 用檔名比對估出 163 條，標註為「很可能其實已裝，只是 GUID 讀法不同」。那是猜測，現在逐列查了：
`mod_catalog.lua namehits` 把名稱與檔名都壓成只有英數的字串（要求至少 6 個字元，短名稱會命中一切），
找出名稱出現在某個本機 zipmod 檔名裡的缺列，再讀那個 archive 的 `manifest.xml` 判定。放寬到壓縮比對後共
**285 條**命中，結論：

| 判定 | 數 | 意思 |
|---|---:|---|
| `index-misread` | **0** | 沒有一條是索引把 GUID 讀錯造成的假缺口 |
| `legacy-id` | 2 | archive 把它宣告成 `guidOld`，其實已裝（歸到 §5.2 的 90 條裡） |
| `name-only` | 283 | archive 宣告的是別的 GUID、也沒有對應的 migration：同作者／同系列的另一個包，這個 mod 真的沒有 |

所以 `mods.rs` 的 GUID 讀法**不需要改**。旁證：`verify-index` 逐個 archive 對帳，7,351 個 GUID 裡只有 2 個
archive 與 manifest 不一致，而那兩個是 manifest 讀不出 `<guid>`、索引卻有答案（`[hg]AndreaDoria`、
`[hg]Hindenburg`），它們是**已有**的 mod，不是缺列。例子（`Saved/ModCatalog/name_hits.tsv` 有全部 285 條）：
`[asbdaz]星绘` 的名稱出現在 `[asbdaz]michele.zipmod` 裡，但那個包宣告 `[asbdaz]michele`，是同作者的另一張卡附的包。

這些結論已經寫回 `not_found.tsv` 的 `reason` 欄（逐列說明），所以剩下的 4,061 條每一條都講得出為什麼拿不到。

### 5.2 那 90 條 legacy GUID：原本只分類、不解析，現在會解析了

`mods_index.db` 的 `migration` 表有 219 條（`MigrateAll` 128、`StripAll` 91），是本機 archive 宣告的
`<migrationInfo><info guidOld=... migrationType=...>`。原本 `modsindex::classify` 只拿它**分類**
（把這種 id 從 `OKMODS unanswered` 的真缺口裡剔掉），**沒有一條解析路徑**：卡片寫著 migrate 前的舊 GUID 時，
`guid_archive` 回 `None`，那些部件就靜靜地不見了。Sideloader 自己的 MigrateData 不是這樣：

- `MigrateAll`：舊 id 交給宣告這條 migration 的 archive，部件由它提供；
- `StripAll`：舊 id 按設計刪掉，而且**同一個 id 上 StripAll 勝過 MigrateAll**（`mods.rs` 既有註解就寫著）。

修法（`Tools/ok-extract/src/modsindex.rs`）：`guid_archive` 在「沒有任何 archive 宣告這個 GUID」時
走 `migrated_archive`——有 `StripAll` 就維持不解析，否則取 archive 順序第一個宣告 `MigrateAll` 且在本視圖內的
archive。測試 `modsindex::migration_resolution_tests::migrate_all_places_a_legacy_id_while_strip_all_stays_unplaced`
把這個規則鎖住（含大小寫、StripAll 優先、視圖外的 archive 不作答）。

這條有實際作用面：索引裡有 **112 個 `MigrateAll` 的舊 id 沒有任何 archive 宣告**（`kks.trial.clothes`、
`co_bra_00`、`nashi.jacket.ver1` 這些），而 195 張測試卡的轉換 log 裡這些 id 出現 619 行
（`kks.trial.clothes` 966 次、`co_bra_00` 828 次，去重後 619 行 `OKMODS migrated guid`）。
#### 影響面：193 張卡裡 160 張內容變了（量過，沒有據此重建卡庫）

195 張卡用修正後的 binary 重轉一遍，和修正前的同一批對比：

| 項目 | 結果 |
|---|---|
| 轉卡 | 195 成功、0 失敗 |
| 嚴格 verify | 193 張、**0 失敗**；空槽 208／severe 44，**與修正前一樣** |
| 轉換 log 的 `OKMODS migrated guid` | **619 行 → 21 行**（剩下的是 `StripAll`，照設計不解析） |
| `OKMODS unanswered` | 80 行 → 80 行，**沒有新的缺口** |
| 內容摘要變了的卡 | **193 張裡 160 張**；總大小 10,170,186,773 → 10,216,864,189 bytes（**+0.459%**） |

變大的原因是那些部件現在由接手的 archive 提供並錄進卡裡（以前解析不到，落回原版路徑）。空槽數與未答問題數都沒變，
所以不是「多錄了垃圾」也不是「掉了東西」，是**同一批槽改由 Sideloader 指定的那個 archive 供應**。
這是這一輪唯一一個大面積改變轉換結果的修正，已先報協調者；**沒有**據此重建既有卡庫（`CrowdAPNG` 等舊卡原封不動，
它們是重播，不走索引）。要重建的話得先目視抽查幾張（`co_bra_00`、`kks.trial.clothes` 這類 backport id 的卡）。
#### 目視抽查：7 張卡、修正前後各拍正／側／背，沒有一張換錯部件（2026-11-27）

挑兩類卡各拍一輪：**內容變最多的 4 張**（card1～card4，每張多 6.3～6.5 MB）與**答案裡真的用到 backport id 的 3 張**
（card5～card7，`co_bra_00`／`kks.trial.clothes`）。用讀卡器 MCP 開同一張卡的修正前（`okcards_fix195`）與修正後
（`okcards_migrate`）版本，各拍正／側／背三張，再用 `image_diff` 逐張比。

| 卡 | 來源 | 正面差異 |
|---|---|---|
| card1 `Koikatu_F_20260516194735116_Gilberta_shibal.png` | 變動最大 | 只有眼睛那一格（118 px） |
| card2 `Koikatu_F_20260521235111776_Denia_shibal.png` | 變動最大 | **0 px** |
| card3 `Koikatu_F_20260521235111779_Denia (Transformed)_shibal.png` | 變動最大 | **0 px** |
| card4 `Koikatu_F_20260507225545233_Klukai_shibal.png` | 變動最大 | **0 px** |
| card5 `Fatestay night 伊莉雅斯菲尔·冯·爱因兹贝伦.png` | 用 backport id | **0 px** |
| card6 `Alice_keiyuu.png` | 用 backport id | **0 px** |
| card7 `KK_007604.png` | 用 backport id | 只有眼睛那一格（689 px） |

兩張有差的都是**眨眼時機**，不是部件：card7 的修正前那張剛好拍在閉眼的瞬間；card1 把**修正前**那張連拍兩次
（`card1_before_front_r1/r2.png`），兩張自己就不一樣（虹膜高光的有無，畫面尺寸也因為角色外框而不同），
所以這個差異同一版本內就重現得出來。衣服、胸罩、鞋、配件、頭髮在七張卡的三個視角上都一模一樣。

截圖在 `C:\portable\OpenKoikatsu\Saved\ModCatalog\spotcheck\`（`cardN_before|after_front|side|back.png`、
`cardN_front_diff.png` 是 `image_diff` 的並排圖，`cards.txt` 是編號對卡名）。**結論：換供應來源之後顯示是對的，
修正保留。** 仍然沒有據此重建任何卡庫。
