# Mod GUID 目錄的盤點與支援（2026-11-26）

使用者從「洋葱協議（輕量啟動器版）1.5.0」匯出一份 mod GUID 目錄，要求：把對應的 mod 下載下來，再讓本專案支援這些 mod。
這份文件記過程、數字與邊界。目錄本體與所有報表都在 `Saved/ModCatalog/`（本機產物，不進版控）。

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
