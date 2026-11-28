# 三樹整合預檢（2026-11-28，e-cardload；14:46 重新盤點）

**只是預檢，沒有做任何整合。** 沒有 merge、沒有 cherry-pick、沒有建暫時分支、沒有動別人的樹
（三棵都只用 `git -C <路徑> log/diff` 讀）。整合的時機由使用者決定，順序照慣例：先提交全部已完成的
工作，全部合併後才編譯。

這份東西的用處是：整合的人不必自己從三棵樹的 268 個 commit 裡重建上下文，直接看哪些檔案會撞、
撞的是不是同一件事、建議怎麼解。**今天早上那一版已經過時**（當時 E 55 個 commit、F 43 個、重疊 20 檔），
這一版是 14:46 的狀態。

## 共同起點與現況

三棵樹最新的共同 commit 仍是 **`60aa6208a`（2026-11-26 10:51）**，也就是上一次整合本身。從那裡起：

| 樹 | 路徑 | 分支 | HEAD | commit 數 | 改到的檔案 |
|---|---|---|---|---:|---:|
| C | `C:\portable\OpenKoikatsu` | master | `bb9530777` | 118 | 65 |
| E | `E:\OpenKoikatsu` | master | `fbcf69871` | 95 | 180 |
| F | `F:\OpenKoikatsu` | master | `f4cbd6122` | 55 | 40 |

各自這一天在共用檔案上做的事，一句話：

- **C**：街區（ok-rules 的話題成功率／喜好／告白提示與版本戳、街區場景第 16–17 輪）、
  `unreal_slot.lua`、`ok-game-mcp` 的 goto、以及開卡的 bundle 來源除錯（`OK_DEBUG_BUNDLE_SOURCE`、
  `OK_DEBUG_MEMO`）與「錄 OK 卡時把嚴格開卡不准用的答案寫進卡裡」。
- **E**：讀卡器的多套 UI（`swiss`／`legacy`）、進度條、打包版的頁面定義與介面選擇、三支打包 smoke 測、
  `catalog_watch::settle`、開卡路徑的幾處（normal map 階段、衣服 GPU 列序）。
- **F**：`oklib` 的 `tree_identity`／`shared_memo_key`／`find_parent`／`refresh_dependent_child`／
  `absent_at_zero`、配種與頭髮、打包閘（`resources_stamp`、`--check-only`）、Studio 的讀取報告、
  以及 `settle` 的 20 ms 靜默窗。

**兩棵以上都改到的檔案共 29 個**（早上是 20 個）。其餘各自獨佔，整合時不會撞。

## 四件不能弄錯的

照「留一邊」解會出事的，今天多了一件（`settle`）。

### 1. `Tools/ok-extract/src/appearance/catalog_watch.rs` —— **E 與 F 各寫了一份 `settle`，取一份，別兩份都留**

兩棵樹的這個檔**只差 `settle` 的函式本體**（其餘逐行相同：`Tree` 的 doc comment、`changed()` 的註解、
`watch_delivery_is_late_but_never_lost` 都一樣）。兩份做的是同一件事，寫法不同：

- **F**（`897ab31f6`）：先 `while !watch.changed()` 等第一次投遞，再 `while quiet.elapsed()<20ms` 等安靜。
- **E**（撿 F 的修法時自己寫的）：一個迴圈，`quiet_since` 在每次 `changed()` 時重設，`None` 時代表還沒投遞過。

兩者都是「等到一次投遞 → 再等樹安靜 20 ms → 5 秒上限」，失敗訊息也都分得出
`a completed change was never delivered` 與 `changes never stopped arriving`。

- **怎麼解**：**取其中一份就好**（我建議取 F 的，它是原始那份，E 是照它重寫的）。
  危險在於文字合併會把兩份疊在一起 —— 那會是兩個 `settle` 定義（編不過），
  或更糟：疊成一個把 20 ms 那段漏掉的版本，而那正是 §20 那條間歇紅的解藥。
- 合併後跑 `cargo test --release --lib sqlcache::inventory` 幾百輪確認不再間歇紅。

### 2. `Tools/ok-extract/src/oklib.rs` —— **C 與 F 改的是同一個 `Store::get`，兩邊都要留**

這條和早上那版一樣，但位置更精確了。同一個函式裡：

- **C**（`6506a0278`）把 `if let Some(raw) = self.get_own(...) { return Some((raw,false)); }` 展開：
  錄製中的卡遇到「模型只有第三方 mod 有」或「這個 query 不該由基礎庫回答」時，要 `pack.put_raw(...)`
  寫進卡裡，否則轉卡報沒有缺、開卡報「N 個沒答案」。
- **F** 在它上下兩行各加一個 `note_pack_use(id, query, args)`（嚴格分支的 `get_own`、以及最後那行
  `self.pack().and_then(...)`），那是 `pack-trim` 用來知道「開卡實際從卡自己的包讀了什麼」的紀錄點。
- 兩邊動到的行**相鄰但不是同一行**，語意也不衝突：合併後的 `get` 要同時有 C 的 recording 區塊和
  F 的兩個 `note_pack_use`。
- `note_pack_use` 與 F 的其他新函式（`tree_identity`、`shared_memo_key`、`find_parent`、
  `refresh_dependent_child`、`absent_at_zero`）**只有 F 有**，定義與呼叫要一起進來，否則連結失敗。
- E 在這個檔只有兩行（import 與一處 `open_outfits_reporting` 的簽名），與兩邊都不衝突。

### 3. `Tools/ok-extract/src/appearance/properties/plugins.rs` —— **C 的那份是壞的，要被覆蓋**

沒有變：E 與 F 逐位元組相同（`2dc0c480`），C 還停在基準那份（`47737f68`），也就是還帶著重複 match
分支的死碼。**取 E／F**。合併後跑 `cargo test --release --lib` 確認那條外掛屬性的整數欄位測試是綠的。

### 4. `Tools/unreal_slot.lua` —— **以 C 為準**

C 又改過（整機仲裁、記憶體不足時排隊）。E 與 F 的副本仍是基準那份，沒人動過，所以不會產生衝突；
讓 C 的覆蓋過去就好，別把「E／F 的比較舊」當成反向改動。

## 29 個重疊檔案逐個

「行段」欄：兩邊改動的行範圍（±3 行上下文）有沒有真的相交。相交才會是合併工具要你決定的衝突。
每一列的 diff 都實際看過。

| 檔案 | 誰改了什麼 | 行段 | 建議 |
|---|---|---|---|
| `…/appearance/catalog_watch.rs` | E +68／−6、F +69／−6，**只差 `settle` 的本體** | E/F 相交 3 處 | **取一份**（建議 F 的），見上 |
| `…/appearance/properties/plugins.rs` | E／F 逐位元組相同；C 還是壞的 | E/F 相交 4 處（同一處修） | **取 E／F**，見上 |
| `Tools/ok-extract/src/oklib.rs` | C +55／−1（錄卡補答案、`OK_DEBUG_MEMO`）；F +357／−14（`note_pack_use`、identity、配種）；E +2／−2 | C/F 相交 2 處 | **人工合併，兩邊都留**，見上 |
| `Tools/ok-extract/src/mods.rs` | E／F 的最終檔**只差 3 行 import**（F 是超集：`RefCell`／`File`／`ZipArchive`）；C 另外在 ~877 行加 `debug_bundle_source` | E/F 相交 14 處 | **E/F 取 F 的整個檔**，再把 C 那一段函式加回去（位置相隔六百行，機械合併） |
| `Tools/ok-extract/src/sqlcache/inventory.rs` | F 是超集：同一個測試的 setup 包了兩次 `settle`，E 還是單行 | E/F 相交 4 處 | **取 F 的** |
| `Tools/ok-extract/src/sqlcache.rs` | E／F 逐位元組相同（`1a638fcd`） | 相交 10 處 | 取任一邊，不是衝突 |
| `Tools/ok-extract/src/mods_migration_cache.rs` | E／F 逐位元組相同（`af363411`） | 相交 2 處 | 取任一邊 |
| `Tools/ok-extract/src/clothes_texture.rs` | C 重寫 `named_texture_gpu`（改走 `parse_bundle_zip_cached`／`override_bundle_source`）；E 在它下面新增 `clothes_gpu_bake_rows` 一族與 normal map 的改動 | C/E 相交 2 處（**相鄰，不是同一段**） | 兩邊都留；別把 C 的重寫當舊碼丟掉 |
| `Tools/ok-extract/src/appearance.rs` | E +9／−1（v1 不在時不送路徑）；F +45（配種相關） | 不相交 | 直接合 |
| `Tools/ok-extract/src/extract.rs` | E +39／−30；F +11／−2 | 不相交 | 直接合 |
| `Tools/ok-extract/src/ffi.rs` | E −1（import）；F +5／−1 | 不相交 | 直接合 |
| `Tools/ok-extract/src/gamefs.rs` | E +1／−1；F +50（配種子女禿頭） | 不相交 | 直接合 |
| `Tools/ok-extract/src/unity.rs` | C +79／−6（bundle 快取取樣鍵）；E −1 | 不相交 | 直接合（見下方提醒） |
| `Tools/ok-extract/src/list.rs` | C +30；E −1 | 不相交 | 直接合 |
| `Tools/ok-extract/src/accessories.rs` | C +9／−3；E +1／−3 | 不相交 | 直接合 |
| `Tools/ok-rules/src/lib.rs` | C +11／−3（話題成功率、喜好、版本戳）；E +6 | 不相交 | 直接合 |
| `Source/OpenKoikatsu/OKGalleryWidget.cpp` | E +107／−15；F +9／−1 | 相交 1 處：**兩邊都在檔頭加 `#include`** | 兩個 include 都留 |
| `Source/OpenKoikatsu/OKReaderScreen.cpp` | E +555／−48（多套 UI 全部）；F −3（刪 11-26 合併留下的重複 include） | 不相交 | 直接合；**別讓 E 那一邊把 F 刪掉的三行加回來** |
| `Source/OpenKoikatsu/OKCharacterController.h` | E +15；F +6／−1 | 不相交 | 直接合 |
| `Source/OpenKoikatsu/OKStreetSocialScene.cpp` | C +149／−23（街區 16–17 輪）；E +3／−1 | 不相交 | 直接合 |
| `Plugins/OKStudio/…/OKStudioGame.cpp` | E +16（存場景的載入提示）；F +95／−93（讀取報告） | 相交 1 處（E 的 `AvailableCards` 與 F 的匿名 namespace 相鄰） | 兩邊都留 |
| `Plugins/OKStudio/…/SOKStudioWindows.cpp` | E +7；F +55／−7 | 相交 1 處：**兩邊都在檔頭加 `#include`** | 兩個 include 都留 |
| `Tools/package_studio_release.lua` | E +44／−1（三套 UI 自檢、散檔自檢、印 smoke 測命令）；F +77／−6（`--check-only`、配種缺口、resources stamp） | 相交 1 處：E 在 `selfcheck.txt "ok"` 後插入，F 改它**下一行**的 `if a.zip_only…` | 兩邊都留，順序：E 的區塊，然後 F 改過的 `if` |
| `Tools/package_street_social.lua` | E +6（說明）；F +21／−1 | 不相交 | 直接合 |
| `Content/…/Localization/{en,zh-CN,zh-TW}/ui_text.toml`（三個檔） | C +21／−5；E +19 | 不相交 | **兩邊都留**；id 不同，不是同一句 |
| `AGENTS.md` | C 在第 15／24／81 行三處（may-build、八條執行緒等）；E 在第 22 行插 7 行（打完包走一輪、反面測試） | 相交 2 處（**同一個清單的兩處插入**） | 兩邊都留，順序無所謂 |
| `Docs/ERROR_LOG.md` | C +89、E +212、F +267，三棵都往檔尾附 | 三方都相交（都在檔尾） | **三邊條目全部保留**，按日期排好；慣例，不是衝突 |

`README.md` 只有 E 改（三套 UI、打包之後怎麼驗），不在重疊清單裡。

## 兩邊各自往後附就好的

- `Docs/ERROR_LOG.md`：三棵都只在檔尾加條目，合起來按日期排。
- `Content/…/ui_text.toml` 三個語系：兩邊加的是不同 id 的句子。
- `AGENTS.md`：兩邊加的是同一份清單的不同條目。
- `README.md`：只有一邊動。

## 順帶提醒（不在重疊清單裡，但整合時會咬人）

- **C 的 `unity.rs` 動到 bundle 快取的取樣鍵**。E 這邊有一條**已知的測試隔離臭蟲**在同一個檔：
  `unity::tests::bundle_path_cache_validates_file_and_parser_lifetime` 在並行全跑裡會被別的測試清掉
  `BUNDLE_CACHE_GENERATION` 而偶發紅（查完沒修，見 `Docs/CARD_OPEN_PERF_20261117.md` §二十之十之二）。
  合併後那條紅**不是 C 的改動造成的**。
- **F 的新函式只有 F 有**（`note_pack_use`、`tree_identity`、`shared_memo_key`、`find_parent`、
  `refresh_dependent_child`、`absent_at_zero`）：只拿呼叫端不拿定義，連結就會失敗。
  `Tools/ok-extract`／`Plugins/`／`Source/` 是三組共用的，照 AGENTS.md 的規矩，提交前要實際建過會連結它的
  Unreal 目標（遊戲與編輯器），不只 `cargo check`。
- **`settle` 與 `plugins.rs` 都是「兩種版本並存」**，所以「合併後跑一次全部 Rust 測試」是必要步驟，
  不是可選的 —— 11-26 那次就是沒跑才讓死碼活了一個禮拜。
- **打完包還要走一輪**（AGENTS.md 這一天新加的規矩）：`Tools/tests/package_reader_smoke.lua`、
  `package_studio_smoke.lua`、`package_street_smoke.lua`，套件資料夾當參數。整合後的第一個套件尤其該跑。

## E 這棵樹在 HEAD 上的完整驗證（`53b1078ce`，2026-11-28 15:10）

今天 E 累了 95 個 commit、180 個檔案，每一筆各自驗過，但**沒有人在最後的 HEAD 上一次跑完全部**。
「不能讓別組編譯失敗」是在這個層級成立或不成立的，所以在這個 commit 上從頭跑了一輪。全過。

| 項目 | 結果 |
|---|---|
| `cargo check --release` | Finished |
| `cargo check --release --no-default-features`（`build-release.cmd` 給 Unreal 的那個版本） | Finished |
| `cargo test --release --lib`（**不 filter**） | **559 passed / 0 failed**（541 ignored，需要遊戲或 fixture 的那些），103.84 s |
| `Build.bat OpenKoikatsu Win64 Development` | **Result: Succeeded**，4 個 action：`Compile Module.KKUnityBundle.2.cpp`、`Compile Module.OpenKoikatsu.6.cpp`、**`Link OpenKoikatsu.exe`** |
| `Build.bat OpenKoikatsuEditor Win64 Development` | **Result: Succeeded**，10 個 action，含 **`Link UnrealEditor-OpenKoikatsu.dll`** |
| `Tools/tests/test_reader_pages.lua` | 17 passed / 0 failed |
| `pagefit`／`rightfit`：`classic` | 人物卡總欄 `page=13638 view=894 … ok`；`rightfit blocks=4 … ok` |
| `pagefit`／`rightfit`：`swiss` | 人物卡總欄 `page=14750 view=880 … ok`；`rightfit blocks=4 … ok` |
| `pagefit`／`rightfit`：`legacy` | `no reader screen` —— 它沒有 DreamGUI 樹（`Sets()` 裡連 `Content` 都沒有），這一項對它不成立，不是失敗 |
| 版面會變的四頁，一張卡：`classic` | 4 checks / 0 bad |
| 版面會變的四頁，一張卡：`swiss` | 4 checks / 0 bad |
| `package_reader_smoke.lua`（`E:\OKPackage\UiSetsCheck`） | all steps passed（三套各切一次、各重開一次都存得住） |
| `package_studio_smoke.lua`（`E:\OKPackage\Studio-20261124-release-e`） | all steps passed |
| `package_street_smoke.lua`（Studio 套件） | all steps passed（如預期停在「這個套件沒有街區」） |

兩件要說清楚的：

- **兩個 UE 目標都是真的編譯連結，不是「全部最新」。** 第一次跑編輯器目標時 UBT 回報 `0 action(s)`
  ——那不算，所以 `touch` 了 `OKReaderUi.cpp` 與 `KKRustExtract.cpp`（只動 mtime，內容沒變，git 看不到），
  讓專案模組與外掛模組各自重編並重新連結，上表的 action 數與 `Link …` 就是那一次的。
- **第一次跑四頁掃描時兩個素材格頁讀到 `EMPTY`**，那是**冷的外觀目錄**：讀卡器正在「整理外觀選項」
  （state 顯示 `busy=整理外觀選項 59.7s`），頁面當時真的還是空的。等它跑完（約 2 分鐘）再跑，兩套都是
  4 checks / 0 bad。掃描腳本的每頁重試只有 5×0.4 秒，擋不住分鐘級的目錄建置 —— 要掃的人先開一張卡
  把目錄暖起來，或看著 `busy=`。

沒有在這一輪跑的：`Docs/READER_UI_SETS.md` 裡那兩條要空機才量得出來的效能驗收（T11 切頁 Game 增量、
T14 模糊 pass）。F 正在跑 101 張光影回歸、C 在測街區，機器不安靜，量到的只會是別人的 GPU。

## 這份預檢沒有做的

- 沒有實際試過合併（沒有 `git merge --no-commit`、沒有建暫時分支），所以「行段不相交」是**算出來的**
  （`git diff -U0` 的行範圍 ±3 行上下文），不是 git 自己跑過的結果。真正合併時 git 可能在標成
  「不相交」的檔案上仍要求決定（rename、換行、檔尾）。
- 沒有編譯、沒有跑測試、沒有佔 slot、沒有動任何一棵樹。
- 只看了「兩棵以上都改到同一個檔案」。**一棵樹單獨改了共用程式碼而讓別棵樹編不過**這種情形，
  要靠合併後實際建置才看得出來；這份清單不能代替那一步。
