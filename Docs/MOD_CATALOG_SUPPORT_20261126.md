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
