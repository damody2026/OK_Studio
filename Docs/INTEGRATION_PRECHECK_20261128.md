# 三樹整合預檢（2026-11-28，e-cardload）

**只是預檢，沒有做任何整合。** 沒有 merge、沒有 cherry-pick、沒有動別人的樹（三棵都只讀）。
整合的時機由使用者決定，順序照慣例：先提交全部已完成的工作，全部合併後才編譯。

這份東西的用處是：整合的人不必自己從三棵樹的 175 個 commit 裡重建上下文，直接看哪些檔案會撞、
撞的是不是同一件事、建議怎麼解。

## 共同起點

三棵樹最新的共同 commit 是 **`60aa6208a`（2026-11-26 10:51）**，也就是上一次整合本身。從那裡起：

| 樹 | 路徑 | 分支 | commit 數 | 改到的檔案 |
|---|---|---|---:|---:|
| C | `C:\portable\OpenKoikatsu` | master | 77 | 35 |
| E | `E:\OpenKoikatsu` | master | 55 | 158 |
| F | `F:\OpenKoikatsu` | master | 43 | 28 |

**兩棵以上都改到的檔案共 20 個。** 其餘的各自獨佔，整合時不會撞。

## 三件不能弄錯的

這三件如果照「留一邊」解，會重演 11-26 那次的事故（整合把兩邊的分支都留下，造成 `plugins.rs` 死碼、
Accessory States 三個欄位消失一整週）。

### 1. `Tools/ok-extract/src/appearance/properties/plugins.rs` —— **C 的那份是壞的，要被覆蓋**

- E 與 F 現在**逐位元組相同**（`2dc0c480`）：F 的 `7ffca7ede` 與 E 的 `6726a7821` 修的是**同一處**，
  E 的 `fae2f83e5` 已經把兩邊對齊。
- C 還是舊的那份（`47737f68`），**也就是還帶著那個重複 match 分支的死碼**。
- **怎麼解**：取 E／F 的版本。合併工具若把 C 當成一邊來「保留」，長紅測試會再回來。
  合併後跑 `cargo test --release --lib` 確認那條外掛屬性的整數欄位測試是綠的。

### 2. `Tools/ok-extract/src/oklib.rs` —— **C 與 F 改的是同一個函式的相鄰兩行，兩邊都要留**

同一個 `get` 裡：

- **C**（`ead2d7019`、`7012f4349`）把 `get_own` 那一支展開：錄製 OK 卡時，基礎庫給的答案若嚴格開卡不准用，
  要寫進卡裡（否則轉卡報「沒有缺」而開卡報「N 個沒答案」）。
- **F**（`efab4de8c` 等 7 個 commit，共 +284／−10）把 `pack()` 那一支加上 `note_pack_use(...)`，
  那是 `pack-trim` 用來知道「開卡實際從卡自己的包讀了什麼」的紀錄點。
- `note_pack_use` **只有 F 有**（新函式），所以合併時定義與呼叫要一起進來。
- **怎麼解**：人工合併，兩個分支各自保留。留一邊會靜悄悄拿掉 C 的嚴格開卡紀錄，或讓 F 的 `pack-trim`
  裁到不該裁的東西。E 在這個檔只有 `478e58a8e` 的 unused import 清理（+2／−2），與兩邊都不衝突。

### 3. `Tools/unreal_slot.lua` —— **以 C 為準，不是衝突但別被覆蓋回去**

- C 改了三次（`d7c906c93` 同樹編輯器開著就不放行、`78ee8a52c` 死 claim 自動釋放、`d43eda380` 檔頭寫明
  「整機只跑 C 這支，合併時以 C 為準」），現在 778 行。
- E 與 F 的副本都還是基準那份（`8145587d`，595 行，兩邊逐位元組相同），**沒有人改過**，所以不會產生衝突。
- **怎麼解**：讓 C 的覆蓋過去就好。要注意的是別讓「E／F 的副本比較舊」被當成反向改動。

## 20 個重疊檔案逐個

「行段」欄是兩邊改動的行範圍（±3 行上下文）有沒有真的相交 —— 相交才會是合併工具要你決定的衝突。

| 檔案 | 誰改了什麼 | 行段 | 建議 |
|---|---|---|---|
| `Tools/ok-extract/src/appearance/properties/plugins.rs` | E／F 已逐位元組相同（同一處修），C 還是壞的 | 相交 4 處 | **取 E／F**，見上 |
| `Tools/ok-extract/src/oklib.rs` | C 嚴格開卡紀錄＋bundle 快取鍵；F `pack-trim`／`note_pack_use`；E 只清 import | C／F 相交 2 處 | **人工合併，兩邊都留**，見上 |
| `Tools/ok-extract/src/clothes_texture.rs` | C 把取 bundle 的鏈改走 `parse_bundle_zip_cached`／`override_bundle_source`；E 新增 `clothes_gpu_bake_rows`（GPU 列序不再繞 PNG） | 相交 2 處（相鄰，不同事） | 兩邊都留；E 的是**新函式**，C 的是**改寫既有鏈**，機械合併即可，但不要把 C 的改寫當成舊碼丟掉 |
| `Tools/ok-extract/src/unity.rs` | C +79／−6（bundle 快取取樣鍵分不出同一 bundle 的兩份副本）；E −1（unused import） | 不相交 | 直接合；C 的改動要連同它的測試一起看（見下方「順帶提醒」） |
| `Tools/ok-extract/src/mods.rs` | C 新增 `debug_bundle_source`（`OK_DEBUG_BUNDLE_SOURCE`）；E 的 watch 投遞屏障（測試內）＋import | 不相交 | 直接合 |
| `Tools/ok-extract/src/extract.rs` | E +39／−30（四個 commit：清 import、ListsStage 少回七個欄位、normal map 提早一階段、衣服 create 列序）；F +7／−1（render style） | 不相交 | 直接合 |
| `Tools/ok-extract/src/gamefs.rs` | E −1／+1（import）；F +50（配種子女禿頭：繼承的 pack 把同一 zipmod 記在別的資料夾下） | 不相交 | 直接合 |
| `Tools/ok-extract/src/list.rs` | C +30（錄 OK 卡時寫進嚴格開卡不准用的答案）；E −1（import） | 不相交 | 直接合 |
| `Tools/ok-extract/src/accessories.rs` | C +9／−3（`OK_DEBUG_BUNDLE_SOURCE`）；E +1／−3（import／mut） | 不相交 | 直接合 |
| `Source/OpenKoikatsu/OKGalleryWidget.cpp` | E +107／−15（進度條那條線的六個 commit）；F +4（render style 選單） | 相交 1 處：**兩邊都在檔頭加 `#include`**（E `Misc/ScopeExit.h`、F `OKHGShading.h`） | 兩個 include 都留 |
| `Source/OpenKoikatsu/OKReaderScreen.cpp` | E +249／−18（瑞士 UI、忙碌顯示、進度條收尾）；F −3（刪掉合併留下的重複 include） | 不相交 | 直接合；F 刪的那三行是 11-26 合併的殘留，**不要讓 E 的那一邊把它加回來** |
| `Source/OpenKoikatsu/OKCharacterController.h` | E +15（多套 UI、背景掃描的狀態）；F +6／−1（`-OKRenderStyle=`、光影選單） | 不相交 | 直接合 |
| `Source/OpenKoikatsu/OKStreetSocialScene.cpp` | C +65／−15（街區第 16 輪九個 commit：沉默計時、通知收掉、被 held 放開）；E +3／−1（進 1 對 1 的載入提示） | 不相交 | 直接合 |
| `Plugins/OKStudio/.../OKStudioGame.cpp` | E +16（存場景的載入提示）；F +95／−93（讀取報告列出缺的 zipmod、命令列開場景也開報告） | 不相交 | 直接合；F 的改動量大但與 E 的那一處不同地方 |
| `Plugins/OKStudio/.../SOKStudioWindows.cpp` | E +7（載入提示）；F +55／−7（讀取報告、「複製缺的 zipmod」） | 相交 1 處：**兩邊都在檔頭加 `#include`**（E `Misc/ScopeExit.h`、F `OKCardAbsentParts.h`） | 兩個 include 都留 |
| `Content/.../Localization/{en,zh-CN,zh-TW}/ui_text.toml`（三個檔） | C +1（沒有 AI 金鑰時告白後的內建句子）；E +19（1 對 1 台詞、UI 轉圈等） | 不相交 | **兩邊都留**；id 不同，不是同一句 |
| `AGENTS.md` | C +9／−2（五個 commit：may-build／claim 用法、八條執行緒、索引 schema 綁程式版本等）；E +1（多套 UI） | 不相交 | 兩邊都留 |
| `Docs/ERROR_LOG.md` | C +89（5 條）、E +212（11 條）、F +213（20 條），三棵都往檔尾附 | **三方都相交**（都在檔尾） | **三邊的條目全部保留**，按日期排好；這是慣例，不是衝突 |

## 順帶提醒（不在重疊清單裡，但整合時會咬人）

- **C 的 `unity.rs` 動到 bundle 快取的取樣鍵**（`7012f4349`）。E 這邊有一條**已知的測試隔離臭蟲**在同一個檔：
  `unity::tests::bundle_path_cache_validates_file_and_parser_lifetime` 在並行全跑裡會被別的測試清掉
  `BUNDLE_CACHE_GENERATION` 而偶發紅（查完沒修，見 `Docs/CARD_OPEN_PERF_20261117.md` §二十之十之二）。
  合併後那條紅**不是 C 的改動造成的**，別浪費時間往回查。
- **`note_pack_use` 只有 F 有**：任何一棵樹若只拿了 F 的 `oklib.rs` 呼叫端而沒拿定義，連結就會失敗。
  `Tools/ok-extract`／`Plugins/`／`Source/` 是三組共用的，照 AGENTS.md 的規矩，提交前要實際建過
  會連結它的 Unreal 目標（遊戲與編輯器），不只 `cargo check`。
- **三棵樹的 `plugins.rs` 現在有兩種版本**，所以「合併後跑一次全部 Rust 測試」是這次的必要步驟，
  不是可選的 —— 11-26 那次就是沒跑才讓死碼活了一個禮拜。

## 這份預檢沒有做的

- 沒有實際試過合併（沒有 `git merge --no-commit`、沒有建暫時分支），所以「行段不相交」是**算出來的**
  （`git diff -U0` 的行範圍 ±3 行上下文），不是 git 自己跑過的結果。真正合併時 git 可能在我標成
  「不相交」的檔案上仍要求決定（rename、換行、檔尾）。
- 沒有編譯、沒有跑測試、沒有佔 slot。
- 只看了「兩棵以上都改到同一個檔案」。**一棵樹單獨改了共用程式碼而讓別棵樹編不過**這種情形，
  要靠合併後實際建置才看得出來；這份清單不能代替那一步。
