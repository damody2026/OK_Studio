# Rust 那一側給人看的字，怎麼入文字表（2026-11-29，計畫）

讀卡器的 UI-7 把**程式裡**會畫出來的中文清到 0（[READER_I18N.md](READER_I18N.md)）。但畫面上還有一大批字
不是程式寫的，是 **`Tools/ok-extract` 回傳的資料**：詳細屬性每一格的名字、素材格的分類與項目名、
動作目錄的名字，以及開卡失敗時那幾句話。這些目前全是寫死的繁體，換語言不會跟著換。

這份是盤點與做法。**C 類（訊息）與 A 類（標籤）已經做完並實機驗過**（2026-11-30，見後面兩節）；B 類還沒開工。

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
- **B（動作名）最後，而且要先決定**：它同時是身分（同名 clip 要靠來源區分）。
  傾向跟 A 一樣加 `label_id`，但 29,956 列 metadata 要一次給 id 不現實；
  可能只給分類與常用動作，其餘維持原名當 fallback。**這一類先不要動，等討論**。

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

### 這一批沒做的（屬性頁還剩的字）

屬性頁上還有兩個來源沒進表，它們不在上面 996 條的 A 類計數裡：

- `properties/physics.rs`（17 個 id）：**這一批一起做了**。`物理／頭髮（後髮）`、`飾品 3`、解算器名與
  `預設（…）`，選項那一列也有自己的 `label_id`／`label_ids`（產品名 PhysX 5.11、KawaiiPhysics 三個語言一樣，
  但照樣走表，因為 `原作 DynamicBone＋碰撞` 與 `（開發版限定）` 不是）。
- `properties/plugins.rs`（約 10 條）：**還沒做**。`飾品欄 3／綁定骨架`、`停止擺動`、`顏色層 2／紅`、
  MaterialEditor 的 `材質`／`網格`／`屬性`。它的 `visit_with` 自己接一條 `labels` 鏈，`xml_rows` 回的也是
  接好的字，所以要照 `properties.rs` 的做法把 `label_ids` 穿過去。屬性頁上還會看到這幾個繁體字，下一批。

## 守門

`Tools/tests/test_reader_text.lua` 現在只掃 `Source/OpenKoikatsu`；A、C 兩類的 id 由上面那兩支 Rust
測試擋著。還要做的是把整個 `Tools/ok-extract/src` 逐條判類：

- 掃 `Tools/ok-extract/src`，把 996 條逐條判類（跟 C++ 那邊一樣的 `screen`／`log`／`api`／`data`／`def` 標記），
  已搬的要消失，沒判過的（`?`）大於 0 就 FAIL。
- 三份 `ui_text.toml` 的 `reader.extract.*` id 數要一致（現有的 `no_id_is_written_twice` 一併涵蓋）。
- 反面測試照舊：故意加一條寫死的中文，確認會 FAIL，再移掉。

## 順序與規模

C 類一批做得完；A 類看起來是兩到三批（要改 Rust 的回傳、讀卡器的畫法、MCP 文件，還要實機看三種語言）；
B 類要先定案。**這不是一次做得完的事**，照 UI-7 的做法一批一批走，每批結束都實機看過三種語言再進下一批。
