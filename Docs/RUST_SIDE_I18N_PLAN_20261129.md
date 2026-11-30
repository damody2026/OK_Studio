# Rust 那一側給人看的字，怎麼入文字表（2026-11-29，計畫）

讀卡器的 UI-7 把**程式裡**會畫出來的中文清到 0（[READER_I18N.md](READER_I18N.md)）。但畫面上還有一大批字
不是程式寫的，是 **`Tools/ok-extract` 回傳的資料**：詳細屬性每一格的名字、素材格的分類與項目名、
動作目錄的名字，以及開卡失敗時那幾句話。這些目前全是寫死的繁體，換語言不會跟著換。

這份是盤點與做法。**C 類（訊息）、A 類（標籤）與 B 類（動作名）都做完並實機驗過**（2026-11-30／12-01，見後面幾節）。

## 盤點（2026-11-29）

`Tools/ok-extract/src` 底下帶中文的字串字面量 **996 條，35 個檔**。按用途分成三類，三類的做法不一樣：

| 類 | 哪裡 | 大概幾條 | 它是什麼 |
|---|---|---:|---|
| **A 畫面上的標籤** | `properties.rs` 176、`appearance.rs` 136 | 約 310 | 詳細屬性 4,384 格的名字、素材格的 target／item 名。讀卡器直接畫出來 |
| **B 資料的名字** | `motion_catalogue.rs` 290 | 約 290 | 動作目錄的分類與動作名。**畫出來，但同時是來源資料的身分** |
| **C 訊息** | `lib.rs`／`extract.rs` 的 `no_abdata()`、`appearance.rs` 的「獨立卡共用資源包」、`oklib.rs` 的「[擋下] mod 索引是舊格式」等 | 數十 | 開卡／套用失敗時畫面上的紅字 |

其餘（`mmdd.rs` 的 .ini 樣板、`textures.rs` 的 log 等）不是給人看的，不入表。

## 語言怎麼進到 Rust

**由呼叫端帶進去，Rust 不猜。** `ok-extract` 是靜態連結進 Unreal 的函式庫，沒有自己的設定來源，
現在也沒有任何語言概念。做法：

- C ABI 加 `ok_set_language(const char* lang)`，Rust 端存進 `RwLock<&'static str>`（預設 `zh-TW`）。
- 讀卡器在啟動時與 `OKReaderPageItems::ApplyLanguage` 裡各呼叫一次。CLI（`ok-extract.exe`）
  用 `--lang` 參數，不設就是 `zh-TW`。
- **不要**讀環境變數、不要看系統地區、不要從路徑猜。

`ok-rules` 已經有完整的 `tr`＋ICU（`Tools/ok-rules/src/tr.rs`、`locale.rs`、`icu.rs`），但
`ok-extract` 不依賴 `ok-rules`，而且 `ok-extract` 是 C／E／F 三組共用、連進 Unreal 的那一份，
**不應該為了幾百句話把整個 rules 拉進來**。做一個小的：`ok-extract/src/tr.rs`，
`include_str!` 三份 `ui_text.toml`，只取 `[reader.extract]` 等自己的區段，支援 `{name}` 具名參數，
不做 plural／select（C 類訊息用不到；真的需要時再接 ICU）。

## 三類各自怎麼做

- **C（訊息）先做**：條數少、是現在最刺眼的（套件裡開原作卡那句就是這一類），而且不動任何資料契約。
  id 放 `reader.extract.*`。做完畫面上三種語言各看一次。
- **A（標籤）第二，已做**：**不要在 Rust 翻**。`parameters`／`catalog` 回的每一列已經有 `key`（身分），
  再加一個 `label_id`，`label` 保留當 fallback；讀卡器畫的時候用 `label_id` 走 `OKReaderT`。
  這樣符合「值不是那個字」，也讓換語言走既有的 `Refresh*Labels()` 機制。
  **這會動到 MCP 的回傳形狀**，`Docs/READER_UI_APPEARANCE_API.md` 已同步改，
  而且外部 AI 可能在用 `label`，所以 `label` 沒有拿掉。
- **B（動作名）最後，已決定（2026-11-30）**：**不加 id，加一欄讀音**。見下面「B 類的做法」。

## C 類做完了（2026-11-30）

- **語言的路**：`ok_set_language(const char*)`（`Tools/ok-extract/include/ok_extract.h`）→ `tr::set_language`。
  Unreal 那邊是 `FOkSession::SetLanguage`，由 `OKReaderText.cpp` 的 `TellNative` 在讀卡器起來時與
  **每一次換語言時**各叫一次。Rust 不讀環境變數、不看系統地區、不從路徑猜。
- **表**：`[reader.extract]`，三份 `ui_text.toml` 各 5 個 id。`tr.rs` 用 `include_str!` 把三份表編進函式庫，
  只收 `reader.extract.*`；參數只支援 `{name}`，沒有 plural／select（這幾句用不到，真的需要再接 ICU）。
  多了 `toml = "0.8"` 這個相依（`ok-rules` 已經在用，Cargo.lock 沒有新東西）。
- **搬了哪幾句**：`no_abdata`（沒設遊戲目錄／設了但底下沒有 abdata，共用一段「去哪裡設」）、
  `appearance.rs` 的兩句「這張不是 OK 卡…獨立卡共用資源包」。
- **實機驗過**：出貨套件（沒有 `v1`、沒有遊戲）裡開原作卡，`ok.ReaderLang use` 換三種語言各開一次，
  畫面上的紅字分別是繁體、簡體、英文。`Tools/tests/package_reader_smoke.lua` 的那一步也改成
  **拿套件自己的表比對**，不再比一個中文詞——否則它只在讀卡器剛好是中文時才會過。

### 下一批之前要知道的兩件事

- **換語言之後要重建 `ok-rules`**：讀卡器畫面上的字是 `ok_rules.dll` 提供的，而那份 DLL 用
  `include_str!` 把表編進去。只改 `.toml` 不重建，畫面不會變。（2026-11-30 在這上面繞了一圈。）
- **zh-TW 表裡混進簡體**：這次抓到 5 筆（`reader.load.loaded`、`missing_mods_head`、
  `loaded_missing_mods`、`load_failed`、`loading_wait`、`no_game_folder`），都是從 zh-CN 貼過來忘了改。
  `Tools/tests/test_reader_text.lua` 加了 `the_zh_tw_table_is_not_simplified` 擋這件事（只看 `reader.*`；
  街區那邊的 prompt 會故意引用簡體字）。反面測試做過：放一筆回去確實 FAIL。

## A 類做完了（2026-11-30）

兩種形狀，因為這兩批標籤本來就不是一樣的東西：

- **素材格的 target（`appearance.rs`，136 條）**：每一列多 `label_id` 與 `label_args`。名字是組出來的
  （「配件欄 3：髮飾」、「上衣花紋 2」、「左瞳孔種類」），所以 **`label_args` 裡的值自己是 id 時先解一層**
  （`category: "reader.appearance.acs_hair"`）。這樣 200 個配件格在每個語言的表裡只佔一列，
  `[reader.appearance]` 共 60 個新 id。
- **詳細屬性（`properties.rs`，176 條）**：名字是**路徑接出來的**（`臉部／瞳孔顏色／紅`），所以回的是
  `label_ids`：一段一個 id，讀卡器用 「／」 接起來。不是 id 的那一段就是它自己的字（陣列的編號）。
  一段自己要參數時（`第 2 組`）那一段寫成 `{"id":…,"args":{…}}`。`[reader.prop]` 共 135 個 id，
  4,384 格全部由這 135 個字組成。

讀卡器那邊只多一支 `OKReaderLabelOf`（`OKReaderText.h`）：`label_ids` → `label_id` → `label`，三種都吃。
`TargetLabel`、`PropertyLabel` 現在都只是呼叫它。順手修掉的：屬性頁的 `choice` 選項（袖子種類、H 時分組、
眼睛描畫前面）本來只有 `label_id` 沒有 `label`，`PropertyLabel` 只看 `label`，所以那幾個下拉**本來是空白的**。

**三處靠標籤字串剖析的邏輯拆掉了**，它們只在「每個人的讀卡器都是繁體」時成立：

- `RefreshAccessorySlots` 用 `：` 切出「配件欄 1」→ 改成由欄號組出來（`accessory_slot`／`accessory_slot_extra`）。
- `OnAccessorySlotChoice` 把分類當成 `：` 後面那串字搬到下一欄 → 改成用 `category` 的編號。
- 目錄載完選「眉毛種類」是寫死的中文比對 → 改成比 `key == "eyebrow"`。
- `OKCharacterMCP.cpp` 的欄位列也一樣（而且 `label` 現在回**畫面上的字**，`key` 才是身分）。

換語言時 `RefreshAppearanceLabels` 會把 target 與欄位兩個下拉重建，**選中的那個用 `key` 保住**
（它原本的名字是剛離開的那個語言的字，比字會丟掉選擇）。屬性頁本來就在 `RefreshGalleryLabels` 裡重建。

守門在 Rust 這一側：`appearance::label_id_tests` 與 `appearance::properties::label_id_tests`
（每個 id 三份表都要有；`reader.prop.*` 連反向也查——沒人畫的列也算錯）。反面測試做過：
把 en 表的 `moleColor` 拿掉，`en has no reader.prop.moleColor` FAIL，放回去就綠。

### 屬性頁的另外兩個來源（也做了）

這兩個不在上面 996 條的 A 類計數裡，但畫在同一頁上，所以一起做完：

- `properties/physics.rs`（17 個 id）：**這一批一起做了**。`物理／頭髮（後髮）`、`飾品 3`、解算器名與
  `預設（…）`，選項那一列也有自己的 `label_id`／`label_ids`（產品名 PhysX 5.11、KawaiiPhysics 三個語言一樣，
  但照樣走表，因為 `原作 DynamicBone＋碰撞` 與 `（開發版限定）` 不是）。
- `properties/plugins.rs`（5 個 id）：**也做完了**（2026-11-30 第二批）。`飾品欄 3／綁定骨架`、`停止擺動`、`顏色層 2／紅`、
  MaterialEditor 的 `材質`／`網格`／`屬性`。`visit_with` 與 `xml_rows` 都多帶一條 id 鏈；
  MaterialEditor 的 `材質 {name}`／`網格 {name}`／`屬性 {name}` 裡的名字是這張卡自己的資料，所以當參數帶進去。

## B 類的做法（2026-11-30 決定）與第一批

查完之後，B 跟 A 不是同一種東西，所以做法也不一樣：

- **動作的名字是來源資料**（Unity animator state，`"<family> / <layer>.<state>"`），它是身分，永遠不變。
  會變的是**它旁邊那個中文讀法**——而那個讀法本來就不是程式寫死的，是
  `motion_catalogue.rs` 這支**開發期產生器**從一份約 220 字的詞彙表組出來，寫進
  `Content/IndependentResources/MotionCatalogue/MotionCatalogue.json`（12,966 列）。
- 所以 **29,956 列不需要 id**。產生器一列輸出兩個讀法就夠了：`z`（繁體，欄名沿用）與 `s`（簡體）。
  要翻的只有那 220 個詞，不是一萬多列。檔案格式升到 `version: 2`；version 1 的舊檔照樣載得進去，
  讀卡器退回 `z`，並在 log 說一次。
- **英文維持顯示原名**。這不是這次決定的，是 `OKMotionLabelDisplay` 本來就寫著的：
  「動作的名字是來源資料的，這張表是它的中文讀法，所以只在中文介面下套用」。
  替三萬個日文 animator state 想英文名不是翻譯，是發明；原名才是對得上外部資料的那個。
- **錯在哪裡**：`OKMotionLabelDisplay` 判斷的是 `語言.StartsWith("zh")`，所以**簡體使用者一直看到繁體讀法**。
  這就是 B 類真正要修的東西。

### 第一批做了什麼（產生器這一半）

`TOKENS`（175）與 `FAMILIES`（46）變成三欄（鍵、繁、簡），`size`／`side`／`aibu_part`／`kh_category`／
`khp_item` 與 `render` 裡的 `變化A`／`後庭`／`級` 也都帶 `Reading`。`build()` 把每一列跑兩次，輸出 `z` 與 `s`。
`FOKMotionCatalogue::Label` 依讀卡器語言挑，zh-CN 沒有 `s` 時退回 `z`。

**不是照字轉的**：`桌球` 在簡體是撞球，桌球要寫 `乒乓球`；`班導` 是 `班主任`；`螢光棒` 是 `荧光棒`。
守門 `the_simplified_column_is_not_traditional` 擋「把繁體欄複製過去」這件事：那 85 個字是**從這張表自己
算出來的**（繁體欄有、簡體欄沒有的字）。反面測試做過：把 `循環` 複製進簡體欄，`loop [環] 循環` FAIL。

JSON 重新產生過（要先用 `Tools\run_interaction_pair.lua --dump-motion-catalogue` 產出
`Saved/MotionCatalogue.tsv`，再 `ok-extract . --motion-catalogue <tsv> <json>`），
`original_data.lua manifest-add body-motion-data <json>` 更新 manifest。順帶一提，重產之後是 12,966 列，
舊檔（10-16）是 12,963：中間動作資源有變動，這不是語言造成的差異。

### 第二批（做完了，2026-12-01）：`OKMotionLabelZh.cpp` 的 583 句

目錄裡**配對動作**那一層的名字（`正常位(女)` 這種）不是產生器組的，是 dump 當下由
`OKMotionLabelZh.cpp` 的 `GPhrases` 寫進 TSV 的，所以那一層在簡體下還是繁體。

做法：`FPhrase` 加第三欄 `Cn`，583 句全部補上簡體讀法 → dump 的配對列改成寫**兩欄**（第 3 欄繁、第 4 欄簡）
→ `motion_catalogue.rs` 的 `pair_zh` 存 `(繁, 簡)`、依 `Reading` 挑（舊 TSV 只有第 3 欄時兩邊都用它）
→ 重新 dump、重新產生 JSON、`manifest-add` 更新 manifest。

**不是照字轉的**（和第一批同一條規矩）：`桌球`→`乒乓球`、`桌球桌`→`乒乓球台`、`烏克麗麗`→`尤克里里`、
`自動販賣機`→`自动售货机`。順帶修掉一個兩邊都錯的詞：`ネット`（球網那個道具，`ネット後背位` 之類）
原本譯成「網路」，兩欄都改成 `球網`／`球网`。

**dump 不能讀它自己要產生的那份目錄**（這次踩到）：`OKMotionLabelDisplay` 會先查 `MotionCatalogue.json`，
所以 dump 出來的兩欄有一部分是「上一版目錄怎麼說」，兩個讀法於是來自不同地方（同一列繁體讀到
`機寢位`、簡體讀到`桌上躺位`）。拆出 `OKMotionLabelFromPhrases`（只查這張表、不查目錄），dump 改用它。

**守門**：`OpenKoikatsu.Motion.SimplifiedColumn`（C++ 自動化測試）擋「把繁體欄複製過去」。那 158 個
繁體專用字是**從這張表算出來的、然後寫死在測試裡**——不能在測試裡現算：複製過去的那一列會把自己的字
從集合裡抵銷掉，守門測就剛好測不到它要測的東西（試過，當場綠的）。反面測試做過：把一列的簡體欄換成
繁體，測試 FAIL 並指名「Simplified reading of "腕引っ張り椅子バックアナル" keeps the Traditional 後」。

**實機驗過**（1 對 1 場景，`Saved/CardReader/language.txt` 設語言後啟動，因為這些下拉是開場建一次、
換語言不會重建）：簡體下 118 個配對動作選項**沒有一個帶繁體專用字**（`侍奉 · 亀头玩弄`、`侍奉 · 单手交`、
`插入 · 桌上躺位`），繁體下是 `侍奉 · 玩弄龜頭`、`插入 · 機寢位`。

**這兩條 2026-12-01 修掉了**（見 [ERROR_LOG](ERROR_LOG.md) 2026-12-01 那條）：
配對動作的標籤改成從 `NativePairs` 的列現寫（`OKPairCatalogueLabel`／`RebuildPairCatalogueLabels`），
讀音只取**名字那一段**、不再套在組好的整句上，所以兩種讀法不會再是不同的詞；
`RefreshAnimationLabels` 換語言時把整張清單重寫，選中那一列按序號挑回來。

那一輪另外量到一件會影響這份計畫的事：**`ok-rules` 的 `tr::m` 會把參數名含 `name` 的每一個 ICU 參數
丟進 `zhconv`**，照當下語言轉簡／繁（`Tools/ok-rules/src/tr.rs` 的 `script_name`）。所以凡是經過
`OKReaderMsg` 的 `{…name…}`，字體本來就會對。B 類那 583 句簡體讀法仍然有用，因為目錄的名字還有
**不經過 ICU** 的路：`MotionCatalogue.json` 直接被讀、`OKMotionLabelDisplay` 的結果直接
`FText::FromString`（1 對 1 的動作下拉就是這條）。寫守門測時要記得這層會「救」掉錯誤的斷言。

## 守門

`Tools/tests/test_reader_text.lua` 現在只掃 `Source/OpenKoikatsu`；A、C 兩類的 id 由上面那兩支 Rust
測試擋著。還要做的是把整個 `Tools/ok-extract/src` 逐條判類：

- 掃 `Tools/ok-extract/src`，把 996 條逐條判類（跟 C++ 那邊一樣的 `screen`／`log`／`api`／`data`／`def` 標記），
  已搬的要消失，沒判過的（`?`）大於 0 就 FAIL。
- 三份 `ui_text.toml` 的 `reader.extract.*` id 數要一致（現有的 `no_id_is_written_twice` 一併涵蓋）。
- 反面測試照舊：故意加一條寫死的中文，確認會 FAIL，再移掉。

## 順序與規模

C 類一批做得完；A 類兩批做完（2026-11-30）；B 類要先定案。**這不是一次做得完的事**，照 UI-7 的做法一批一批走，每批結束都實機看過三種語言再進下一批。
