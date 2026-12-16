> 控制通道現在所有模式常開，不帶 `-Control` 也連得上；`-Control` 只再加上 AI 驅動的行為（滑鼠不鎖、跳過開始選單）。見 [控制通道](GAME_CONTROL_CHANNELS.md)。

# 街區遊戲 MCP（ok-game-mcp）

讓 AI 像玩家一樣操作 StreetSocial：走路、按鍵、按畫面上的按鈕、跟女主說話、等時間過去、截圖，另外能下引擎主控台指令與錄 Unreal Insights trace（效能分析）。

## 架構

```
AI（Claude Code）
  │  MCP（stdio）
  ▼
Tools/ok-game-mcp（Rust）
  │  HTTP，只連 127.0.0.1:<控制埠>
  ▼
遊戲內開發控制通道（只有帶 -StreetSocialControl 啟動才開，Source/OpenKoikatsu/OKStreetSocialControl.inl）
  │  指令在遊戲主執行緒執行，走玩家同一套程式
  ▼
街區場景
```

- 註冊在專案根目錄 `.mcp.json`（`ok-game`，`cargo run --release` 啟動，第一次會自動編譯）。新開的 Claude Code session 會載入它。
- 控制埠：`OK_CONTROL_PORT`，否則 `local-instance.json` 的 `port_base + 10`，預設 47870。沙盒遊戲（`-Sandbox`）用自己的埠，設 `OK_CONTROL_PORT` 指過去。
- 存檔：`-Control` 一律不碰主存檔。沒給 `-Sandbox` 時走沙盒 `Control`（這個 checkout 自己的連接埠，不用另設 `OK_CONTROL_PORT`）；要測主存檔本身才加 `-MainSave`。
- 水槍：H 場景裡 `/hscene {"spray": true}` 從鏡頭朝鏡頭看的地方噴，`false` 停，`game.log` 的 `H control spray` 記命中數與附著量。
- 沒有 MCP 的環境（例如已經開著、沒重新載入設定的 session）可以用同一套工具的命令列：
  `Tools/ok-game-mcp/target/release/ok-game-mcp.exe call <工具> '<JSON 參數>'`，`--check` 看找到的專案、埠號與遊戲是否在線。
- 以前的 `Tools/street_play.lua`（curl 呼叫同一組端點）已移除，功能都在這裡。

## 驅動「套件裡」的遊戲／讀卡器（2026-11-28）

打包出去的套件是**自己一個 root**：它的遊戲把控制通道註冊在 `<套件>/Saved/OKControl/<pid>.json`，
連接埠也是它自己挑的。這個 session 載入的 MCP 的 root 是 checkout，所以它**看不到套件裡那一個**
（`game_instances` 回空的，`ui_exec` 回「no game answers」）。這不是缺功能，是 root 不同；
現成的機制就是 `OK_ROOT`，不要另外發明一套。

```powershell
$env:OK_ROOT = "E:\OKPackage\Studio-20261124-release-e"
E:\OpenKoikatsu\Tools\ok-game-mcp\target\release\ok-game-mcp.exe call reader_launch '{"root":"E:/OKPackage/Studio-20261124-release-e","lane":"pkg"}'
E:\OpenKoikatsu\Tools\ok-game-mcp\target\release\ok-game-mcp.exe call ui_exec '{"command":"ok.ReaderScreen pages"}'
```

- **`OK_ROOT` 要每一次呼叫都給**，不是只給 `reader_launch`：之後的 `ui_*`、`reader_call`、
  `reader_stop`、`game_instances` 全都靠它找註冊檔。
- `reader_launch` 的 `root` 參數決定**跑哪一個套件的執行檔**，`OK_ROOT` 決定**去哪裡找它的通道**。
  兩個都給，而且給同一個路徑。
- 2026-11-28 量到可用的：`reader_launch`、`ui_exec`、`ui_screenshot`、`reader_call`（開卡）、`reader_stop`。
- 套件的讀卡器**不需要任何旗標**就開著通道（和所有模式一樣），不用 `-Control`。
- **套件裡頁數會比 checkout 多**：套件裝了 mod，mod 會往讀卡器加分頁。同一份
  `pages.swiss.json` 在 checkout 答 9 分類 32 頁，在裝了 19 個 mod 的套件答 10 分類 41 頁。
  不是讀錯檔案，比對頁數時要記得這件事。
- 兩個 root 的遊戲可以同時跑：連接埠各自挑，`reader_stop` 只停自己 root 底下的那個 pid。

### 一行跑完一輪（三支 smoke 測）

```powershell
E:\OpenKoikatsu\Tools\lua\lua.exe E:\OpenKoikatsu\Tools\tests\package_reader_smoke.lua <套件資料夾>
E:\OpenKoikatsu\Tools\lua\lua.exe E:\OpenKoikatsu\Tools\tests\package_studio_smoke.lua <套件資料夾>
E:\OpenKoikatsu\Tools\lua\lua.exe E:\OpenKoikatsu\Tools\tests\package_street_smoke.lua <套件資料夾>
```

套件路徑是參數，任何套件都能跑。三支共用 `Tools/tests/package_smoke.lua`，規矩一樣：
每一步印 `ok`／`FAIL`，失敗那一步連**重跑它的那一行命令**一起印出來，全過才 exit 0。

| 這一支 | 走的一輪 |
|---|---|
| 讀卡器 | 起來 → 讀到的是頁面定義還是 builtin → 開一張 OK 卡 → 換一件衣服 → 每套 UI 各切一次、每切一次重開確認存得住 → 截圖 → 停 |
| OK Studio | 散檔在不在 → 起來 → 目錄有東西（item 群組＋效果清單）→ 加一個物件 → 存一次 → 讀回來（比對 `scene_file`）→ 截圖 → 停 |
| 街區 | 散檔在不在 → 起來 → 看得到女角 → 走過去 → 交談一次 → 存讀自己的槽（`--slot`，預設 98）→ 截圖 → 停 |

- 會自動略過這個套件做不到的事，並且說出來：program-only 套件沒有資源（開不了卡），
  舊 build 沒有多套 UI（`ok.ReaderUI` 不是它的指令），Studio 套件沒有街區（沒有 `StreetSocial.cmd`，
  `--studio` 刻意不收）。這幾種是「這個套件沒有這個能力」，不算失敗。
- **街區那支：驗到哪裡為止（2026-11-28）**。驗過的是前半段——「這個套件有沒有街區」（Studio 套件沒有
  `StreetSocial.cmd`，略過並說明）、三個散檔在不在（兩個方向都試過：缺 `topics.json` 會 FAIL，補回去就過），
  以及「有 `StreetSocial.cmd` 卻沒有任何 `.stage` 帶 `StreetSocial.umap`」會立刻 FAIL 並列出看過的 stage。
  當時沒驗過起來之後那幾步：E 的 checkout 裡沒有街區套件可跑。
- **街區那支：起來之後那半段第一次真跑（2026-12-15，`c25a3d45e`）**。套件是 E 樹整合驗收打的本機私有包
  `E:\OKIntegPkg\Integ1215E`（stage `Integ1215E`，`--private --cards`，只在這台機器）。
  - 第一次跑三步全錯，錯的都是測試自己：`game_state` 回文字它找 JSON 的 `"name"`；`game_goto` 收 `girl`
    它給 `target`；`game_talk` 的 `text` 必填它沒給。**而「stops」是假綠**：`game_stop` 答
    「Error: no game started by this session runs」，它只找帶引號的 `"error"`，遊戲還活著就報了 ok。
  - 修完正向兩趟全過；四個反面臂各改壞一處都真的 FAIL：女角（`game_state` 只列 0 個）、走路（`girl=99`）、
    交談（`text=""`）、停止（不送 `game_stop`、遊戲留著 ⇒ 「still running 40 s」，並照樣把它停掉）。
    直接清空女角清單測不到那一步：啟動器先拒起（「Street needs one to ten female」）。
  - **這次過了不等於這條路以後都穩**。走路追人會 flake：她照自己的行程走，有一趟追了 180 秒她已在
    271.5 m 外的另一棟樓，下一次才追到——現在是兩次、每次 240 秒；還是會再踩到，踩到時先看她當時在哪。
  - **還沒驗的**：交談只走過「沒有 AI 金鑰」那條路（回的是話題選單），AI 回話沒試；存讀檔只看兩次呼叫
    沒報錯，沒比對讀回來的狀態；截圖只看回了一個路徑，沒看內容；這兩步沒有反面臂。
- **已知限制：從 CLI 停不掉套件裡起的遊戲，除非點名埠**（2026-12-15，協調者裁決先不改 Rust）。
  CLI 每次呼叫都是新行程，`game_launch`／`game_select` 的選擇留不到下一次呼叫（每個回答都帶
  「no game was picked」）；`game_stop` 的 `may_stop` 只認「已選」或「這個行程起的」，**不看
  `OK_GAME_PID`**（`Tools/ok-game-mcp/src/control.rs:35`）。測試側的走法：每次呼叫帶 `OK_GAME_PID=<它起的 pid>`；
  停的時候從 `game_instances` 查這個 pid 的 `port_street`，帶 `OK_CONTROL_PORT` 呼叫 `game_stop`
  （`game.rs` 的 `stop()` 認這條路，仍只停這個 root 底下的遊戲），**再按 pid 確認行程不在了**，
  不信 `game_stop` 的回話。不改 Rust 的理由：`ok-game-mcp` 三組共用，而「按環境變數給的 pid 就停」會鬆掉
  「只停自己啟動的 PID」那道防線。真有第二個呼叫方需要時再回來改。
- **每一支都要有反面測試**，否則不知道它測不測得出來。做法：把它依賴的某個散檔搬走，重跑，確認那一步
  真的 FAIL，再放回去。量過的例子：讀卡器要把 stage 與套件根目錄**兩份**頁面定義都搬走才會退回 builtin
  （只搬一份，啟動器用 `-ReaderPages=` 指到另一份，照樣是好的）；Studio 搬走 `effects.json` 之後
  **照樣起得來、item 目錄照樣是滿的**，只有效果清單空了——最該抓的就是這種。
- 用套件自己的 `ok-game-mcp.exe`（沒有才退回 checkout 的），所以沒有 checkout 的機器也跑得動。
- `--set <名稱>` 只測指定的那幾套，`--no-restart` 不做重開那一步（快很多，但就測不到「存得住」），
  `--card <png>` 指定要開哪一張，`--keep` 不把 UI 選擇換回預設。
- 它只會改一個人按那些按鈕也會改的東西（UI 選擇，跑完換回去），自己起的讀卡器一定會停掉。

為什麼要這樣測：有幾類問題**只有打包版看得到**（頁面定義有沒有進包、介面選擇重開存不存得住），
在 checkout 裡永遠是綠的。見 [READER_UI_SETS.md](READER_UI_SETS.md)、
[READER_LOOSE_FILES_IN_PACKAGE.md](READER_LOOSE_FILES_IN_PACKAGE.md)。

## 工具

| 工具 | 做什麼 |
|---|---|
| `game_launch` | 以 `-Control -Window 1280x720` 啟動遊戲，等控制通道上線；`options` 可加啟動器選項（`-Trace`、`-Exec`、`-Sandbox` 等）。啟動後預設忽略房間麥克風（`/mic {ignore: true}`），免得環境聲被當成他說的話；要用麥克風時給 `mic: true`。Saved 被清掉後第一次啟動會先重建 stage（最多約一小時）。 |
| `game_stop` | 只關掉佔用本 checkout 控制埠的遊戲（其他 session 的沙盒不受影響）。 |
| `game_state` | 遊戲時間、玩家、對話、購物車與桌上、女主（近的在前）；`full` 回傳完整 JSON。 |
| `game_talk` | 對正在說話的女主說一句，讓時鐘走到她回完、說完再暫停，回傳她的台詞與好感提示。 |
| `game_say` | 只送出不等回覆。 |
| `game_key` | 按鍵（E 交談、F、Escape、Tab 切換對象、N 跳到隔天、One..Four、W/A/S/D 按住秒數）。按鍵只在時鐘走、游標關閉時生效，預設會自動處理並在之後暫停。 |
| `game_buttons` / `game_click` | 列出畫面按鈕／照文字按下（會自動開關游標、捲動後重按）。 |
| `game_goto` | 先結束對話，再自動導航到女主（編號 1–10）或地點 id，時鐘走到抵達或有人搭話為止。走不到（例如她在女生宿舍樓上寢室）時立刻停下，回報 `unreachable, stopped walking: <遊戲原句>`，原因取自 `/state` 的 `activity.nav_stop`（8d54d666c；`nav_stop`／`nav_stops` 要 2026-12-02 之後打包的 stage 才有，舊 stage 改用「連續兩次原地停下」判定，一樣會停）。 |
| `game_wait` | 讓時鐘走：幾秒、到某個遊戲時間（`until: "15:00"`）、或到同行結束（`outing: true`）。 |
| `game_ovulate` | 讀女角的懷孕狀態（`girl` 1～10）。`on: true` 強制排卵：不管週期，下一次裡面射精（沒戴套）必定受孕，受孕後自動解除；`on: false` 回到她的週期。走控制通道 `/pregnancy {girl, ovulate?}`。 |
| `game_warp` | 立刻把他放到某座標（公分，測試用）。不檢查該點，放在牆另一側就在牆另一側。 |
| `game_clock` / `game_look` / `game_phone` | 時鐘暫停／繼續、轉鏡頭、在開著的手機對話裡打字送出。 |
| `game_screenshot` | 截圖（含 UI），直接回傳圖片；`scale` 2–4 是不含 UI 的高解析截圖。 |
| `game_inspect` | 把女主（`girl` 1–10）帶進高空的檢視房間（只有灰地板），鏡頭繞著她：`yaw` 0 是正面、90／180 是側面／背面，`pitch` 俯仰、`distance` 遠近（60–900 cm），回傳截圖；`off: true` 讓她回到原本的行程。她在房間裡時行程暫停。啟動時直接進：`game_launch {options: ["-Inspect", "N"]}`，或 `StreetSocial.cmd -Inspect N`（←→ 轉圈、↑↓ 俯仰、滾輪遠近、PageUp／PageDown 換人、Home 重置、End 離開）。 |
| `game_log` | 目前遊戲日誌的最後幾行，可只取含某段文字的行。 |
| `game_exec` | 引擎主控台指令，回傳輸出：`stat unit`、`stat dumphitches`、`t.HitchFrameTimeThreshold 60` 等（控制通道 `/exec`）。 |
| `game_trace_start` / `game_trace_stop` | 錄 Unreal Insights trace 到 `Saved/Profiling/<名稱>.utrace`（`Trace.File`／`Trace.Stop`），預設頻道 `default,cpu,gpu,frame,bookmark,loadtime`。 |
| `game_call` | 其他端點直接呼叫：`/saves`、`/rules`、`/mind`、`/song`、`/money`、`/cursor`、`/summon`、`/locale`、`/menu`、`/camera`、`/mic`、`/navigate {stop}`、`/bluff`、`/encounter {a, b, overheard}`（立刻讓兩位女角相遇，overheard 為 true 時他偷聽到一段 DeepSeek 對話；量測相遇的幀成本用）。 |

## 常用流程

- 跟女主說話：`game_goto {girl: N}` → `game_key {key: "E"}`（`game_state` 確認 target 是她，不是就 `Tab` 再按）→ `game_talk`。結束：`game_key {key: "Escape"}`。
- 存讀檔：`game_call {path: "/saves", body: {op: "save", slot: "79"}}`、`op: "load"`、`op: "new"`。
- 規則熱重載：`cargo build --release`（Tools/ok-rules）後 `game_call {path: "/rules", body: {action: "reload"}}`。
- 效能分析：`game_trace_start {name: "load-hitch"}` → 重現（例如讀檔讓女主背景載入）→ `game_trace_stop`，用 Unreal Insights 開 `.utrace`；或 `game_exec "t.HitchFrameTimeThreshold 50"` + `game_exec "stat dumphitches"` 讓每個卡頓幀的耗時寫進 `game_log`。啟動時就錄：`game_launch {options: ["-Trace", "default,cpu,gpu,frame"]}`。

## 新增工具的 schema：action 的参数属于 action，要在 schema 里讲明（2026-12-02）

`reader_call`、`mod_call`、`studio_vnge` 这一类工具是「一个 action 字串 ＋ 那个 action 自己的一包参数」。
schema 列不出那包参数（`select` 要 `index`、`get` 要 `keys`、`ops` 要 `ops`、`shape_ramp` 要 `ramps` 与 `lead`……，
而且每加一个 action 就变），**所以 schema 必须用 `additionalProperties` 说「我还收别的栏位」**。不说的话，
MCP client 有权把 schema 没点名的栏位丢掉 —— 而真的有 client 这样做：`reader_call` 的 `open`／`control_set`
参数到不了游戏，游戏回 `Unknown action`，看起来像游戏不认这个动作，其实是动作到了、参数没到（E 组 2026-12-02）。
`reader_launch` 的 `env` 一直写着 `additionalProperties`，一直是好的；这次是把同一句话套到整包参数上。

写法在 [`Tools/ok-game-mcp/src/guard.rs`](../Tools/ok-game-mcp/src/guard.rs)：

- `guard::passthrough(t(...))` 把那支工具的 `inputSchema.additionalProperties` 设成 `true`；
  自由格式的物件栏位（`game_call.body`、`studio_patch.fields`、`studio_scene.post`）直接在 json 里写上。
- 守门测 `schema_tests::every_bag_of_fields_is_declared_open`（`src/main.rs`）走一遍真正的工具清单：
  凡是 `action`／`op` **没有 `enum`**（schema 连动作有哪些都说不出，自然说不出它们的参数），
  或有一个没列 `properties` 的物件栏位，就必须宣告 `additionalProperties`，否则点名失败。
  `action` 有 `enum` 又把每个动作的栏位都列齐的（`studio_keys`、`ui_mouse`、`studio_timeline_interp`）不算，
  **但哪天给它加一个带新栏位的动作，就得同时宣告**。
- 端到端那支 `tests/protocol.rs::an_actions_own_fields_reach_the_game`：走真正的 MCP stdio，
  `reader_call {action: open, path, index}` 要走到「没有读卡器」，不能被参数检查挡在门口。

## 换 ok-game-mcp 的版本：别人正在用也换得到（2026-12-02）

`.mcp.json` 启动 MCP server 的是 [`Tools/run_ok_game_mcp.lua`](../Tools/run_ok_game_mcp.lua)，
不是 `cargo run`。差别只有一句话：**它执行副本，不执行 cargo 要写的那个档**。

```
cargo build --release  →  Tools/ok-game-mcp/target/release/ok-game-mcp.exe   （只有 cargo 会写它）
                          ↓ 复制
                          Saved/OKControl/mcp/ok-game-mcp-<槽号>.exe          （执行的是这一份）
```

原本写 `cargo run --release`，于是每个 session 的 server 执行的就是 `target/release` 里那个档本人。
同一棵树开着两个 session，那个档被两个 process 占住，谁想重建都是 `存取被拒 (os error 5)`：
E 组、c-conquest、F 组自己都撞过，而且撞上的时候别人刚提交的修正谁也拿不到。现在那个档没有人在执行，
**别人的 server 正在跑的时候一样建得动**，不必停任何人的程序（使用者的硬规矩：只停自己启动的 PID）。

- 槽号是「第一个能成功覆盖的号码」（1..16）：正被执行的副本覆盖不了，跳过换下一个，
  所以并行几个 server 就只有几份副本，不会越积越多，也不必猜哪一份还有人在用。副本在 server 结束时删掉。
- 协定走 stdout，所以启动器一个字都不写 stdout：它自己的话与 cargo 的进度都走 stderr。
- 建不起来但已经有一支建好的：照旧版开起来，并在 stderr 讲明「它可能是旧版」 —— 坏掉的树不该连 server 都没有。
- 守门测 [`Tools/tests/test_ok_game_mcp_launcher.lua`](../Tools/tests/test_ok_game_mcp_launcher.lua)：
  执行那个档本人它就锁住（反面）、执行副本原档照样写得动（正面）、占住的槽会被跳过，
  以及 `.mcp.json` 走的是启动器而不是 `cargo run`。

**要让自己这个 session 换到新版，重开自己的 MCP server**（下次启动会自己 `cargo build` 再复制）。
**不要照 exe 名字或路径去停程序**：同一支 exe 同时被好几个 session 用。

还留着旧 server（`cargo run` 起来的那种）的树，在它们重启之前 `target/release` 还是锁着的；
那段时间要建或跑测试就换一个 target 目录，一个档都不抢：

```powershell
$env:CARGO_TARGET_DIR = "F:\OpenKoikatsu\Saved\Reports\mcp\target"; cargo test --release -j 8 --manifest-path Tools/ok-game-mcp/Cargo.toml
```

顺带一件事实：整机**没有**一支共用的 `ok-game-mcp.exe`。启动命令是相对各 session 自己的工作目录的，
每棵树跑自己那棵树的（2026-12-02 实测五个 server：C 1、E 2、F 2）。所以某棵树缺某个工具选项，
是那棵树的源码没有那段（要等整合），不是「exe 旧」。
