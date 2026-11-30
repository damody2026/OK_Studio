# Rust 那一側給人看的字，怎麼入文字表（2026-11-29，計畫）

讀卡器的 UI-7 把**程式裡**會畫出來的中文清到 0（[READER_I18N.md](READER_I18N.md)）。但畫面上還有一大批字
不是程式寫的，是 **`Tools/ok-extract` 回傳的資料**：詳細屬性每一格的名字、素材格的分類與項目名、
動作目錄的名字，以及開卡失敗時那幾句話。這些目前全是寫死的繁體，換語言不會跟著換。

這份是盤點與做法。**C 類（訊息）已經做完並實機驗過**（2026-11-30，見最後一節）；A、B 兩類還沒開工。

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
- **A（標籤）第二**：**不要在 Rust 翻**。`parameters`／`catalog` 回的每一列已經有 `key`（身分），
  再加一個 `label_id`，`label` 保留當 fallback；讀卡器畫的時候用 `label_id` 走 `OKReaderT`。
  這樣符合「值不是那個字」，也讓換語言走既有的 `Refresh*Labels()` 機制。
  **這會動到 MCP 的回傳形狀**，`Docs/CHARACTER_EDITOR_MCP_USAGE.md` 要同步改，
  而且外部 AI 可能在用 `label`，所以 `label` 不能拿掉。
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

## 守門

`Tools/tests/test_reader_text.lua` 現在只掃 `Source/OpenKoikatsu`。要擴到這一側：

- 掃 `Tools/ok-extract/src`，把 996 條逐條判類（跟 C++ 那邊一樣的 `screen`／`log`／`api`／`data`／`def` 標記），
  已搬的要消失，沒判過的（`?`）大於 0 就 FAIL。
- 三份 `ui_text.toml` 的 `reader.extract.*` id 數要一致（現有的 `no_id_is_written_twice` 一併涵蓋）。
- 反面測試照舊：故意加一條寫死的中文，確認會 FAIL，再移掉。

## 順序與規模

C 類一批做得完；A 類看起來是兩到三批（要改 Rust 的回傳、讀卡器的畫法、MCP 文件，還要實機看三種語言）；
B 類要先定案。**這不是一次做得完的事**，照 UI-7 的做法一批一批走，每批結束都實機看過三種語言再進下一批。
