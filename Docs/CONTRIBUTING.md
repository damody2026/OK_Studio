# 貢獻

- 遊戲邏輯與 plugin 用 C++（UE 5.8）。
- 離線工具用 Rust（`Tools/ok-extract`）。不要加 Python。
- 不准提交 `abdata/`、`mods/`、`UserData/`、`Saved/Converted/`。
- 測試卡由 C++ `EnsureMinimalKksCard` 寫到 `Saved/TestCards/`。

跑測試：

```
E:\PhysX\UE5.8\Engine\Binaries\Win64\UnrealEditor-Cmd.exe E:\OpenKoikatsu\OpenKoikatsu.uproject -unattended -NullRHI -nosound -ExecCmds="Automation RunTests OpenKoikatsu" -TestExit="Automation Test Queue Empty"
```

## 整合完的死碼閘（2026-11-27 起）

三樹整合最容易留下的一種壞法：**同一個 `match` 把兩邊的分支都保留下來**。Rust 走第一個對上的分支，所以後面那支
整個成為死碼——編得過、測試看起來只少一條，功能卻默默不見了。2026-11-26 那次整合就出了兩次（`7ffca7ede`、
`6726a7821`，後者讓 Accessory States 的三個整數欄位從此開不出來）。整合完跑這一輪當閘：

```powershell
cd Tools\ok-extract; $env:RUSTFLAGS="-D unreachable_patterns"; cargo check --release -j 8 --all-targets
cd ..\ok-rules;      $env:RUSTFLAGS="-D unreachable_patterns"; cargo check --release -j 8 --all-targets
```

兩件事缺一不可：

1. **lint 名字是複數 `unreachable_patterns`**。寫成單數 `unreachable_pattern` 的話 rustc 只回
   `warning[E0602]: unknown lint` 然後照常編完——閘靜悄悄放行，你會拿到一個什麼都沒驗的「0 errors」。
2. **同時斷言 `E0602` 出現 0 次**。只看 exit code 或 error 數不夠：lint 名字拼錯正好就是 0 error。

`-D unreachable_patterns` 2026-11-27 在 `ok-extract` 與 `ok-rules` 都跑過，兩邊都是乾淨的 0。

**會跳過的測試要兩輪都跑過才算驗過**，`KKTestPaths.h` 那套 2026-11-27 的實測就是範本：

| | 怎麼跑 | 該看到什麼 |
|---|---|---|
| mode A | 照這台機器原本的設定 | 要卡片／語音的那幾條**真的跑起來**（`RealCardCustom`、`Speech.Core` 是 `Result={Success}` 且**沒有** skip 那行） |
| mode B | `OK_GAME_ROOT=X:/NoGameHere OK_VOICE_ROOT=X:/NoVoicesHere` | 那兩條印出跳過的原因並通過，其餘照常跑，`Result={Fail`／`Error` 數為 **0** |

只跑 mode B 一定會過——跳過的路徑本來就不碰那些資源，所以那一輪什麼都沒驗到。

**不要用 `cargo fix` 清 `unused_variables`。** 它會把沒用到的綁定加上底線前綴，而「整合把某個值的使用者斷掉」留下的
痕跡**正好就是這個 warning**——自動加底線等於把證據一起擦掉。`unused_variables` 一律先讀再改；
`unused_imports` 與多餘的 `mut` 才是機械的。

### 清機械 warning 的兩個習慣（2026-11-27 學到的）

**一、動手前先取兩套 feature 的交集。** 一個在預設 feature 下沒用到的 import，可能在 `--no-default-features`
下是活的——**那套才是 `build-release.cmd` 給 Unreal 的版本**，刪了就讓別組連結不起來（AGENTS.md 說這是重大 bug）。
兩邊各跑一次、只動兩邊都報的那些：

```powershell
cargo check --release -j 8 --all-targets                       # 預設
cargo check --release -j 8 --all-targets --no-default-features  # 給 Unreal 的那套
```

`ok-extract` 的 warning 數兩套一直差 2 條（184 / 186），所以**量升降一定要標是哪一套**，拿兩套的數字比會得出假的升降。

**二、`mut` 按 rustc 報的 `(line, column)` 精準切，不要照眼睛數，切之前先斷言那個位置真的是 `"mut "`。**
一行上有好幾個 `mut` 時眼睛會數錯：`extract.rs:2718` 是
`let (mut body_meshes, mut body_skel, mut body_texs) = load_base_bundle(..)`，rustc 報的 col 42 是
**`body_texs`**，不是看起來最像的 `body_skel`——照眼睛改就會把 `mut` 從一個真的會被改的綁定上拿掉。
斷言不符就中止，不要讓它默默改錯一個位置。

### 現有 warning 基準（2026-11-27，`cargo check --release --all-targets`）

數字一定要標是**哪個 target 那一行**的：`cargo` 每個 target 各報一次，`(lib)` 與 `(lib test)` 不一樣，
拿兩個不同 target 的數字比會得出假的升降。

| crate / target | 清掉七個綁定前 | 之後 |
|---|---:|---:|
| `ok-extract` (lib) | 224 | **217** |
| `ok-extract` (lib test) | 153（130 duplicates） | **146**（123 duplicates） |
| `ok-rules` (lib) | 1 | 1 |

`ok-extract` (lib) 那 224 條的組成：132 unused function、27 unused import、15 多餘 `mut`、11 unused variable、
11 unused method、9 unused field，其餘零散。清掉 `ListsStage` 七個沒人讀的回傳欄位（`f642f8573`）之後
unused variable 從 11 掉到 4，就是那七個。

**閘沒有真的跑起來時連數字都會變**：lint 名字寫成單數的那一輪，`(lib)` 報 225（多 1 duplicate）、
`(lib test)` 報 154——多出來的那一條正是 `E0602: unknown lint` 自己。所以不要把「數字看起來差不多」當成閘跑過了。

`ok-extract` 這 200 多條就是上面那個 bug 藏了一個禮拜的原因：`unreachable_patterns` 本來就會報，但一條新的埋在一百多條
既有 warning 裡沒人看得見。清這些有價值，但**132 個 unused function 與 9 個 unused field 不要直接刪**：裡面可能有
「本來該被呼叫、整合時被遮掉」的東西，刪掉就把證據也刪了。待查清單：

- `ok-extract` 的 132 個 unused function 與 9 個 unused field，尤其 `appearance/properties/plugins.rs` 的鄰居。
- [`extract.rs`](../Tools/ok-extract/src/extract.rs) 96–98：`ListsStage` 解構出來的 `selected_top_type`、
  `state_types`、`linked_not_bot`、`linked_not_shorts`、`requested_states`、`reference_flags`、`resolved_states`
  七個綁定沒人用。**查過了，這條不是整合殘留**：`2f70a89d3`（重構 2b，把清單階段拆成 `lists_stage`）當初就把階段
  算出來的東西全部回傳，而呼叫端只需要其中一部分，所以這七個從出生就沒人用。那些值真正的使用者在階段裡面
  （3159 `set_session_clothes_states(resolved_states)` 把狀態設進 session，再把 scope 交回來——呼叫端留著
  `clothes_scope: _clothes_scope` 就是為了讓那個 guard 活著）。所以清法是**把這七個從 `ListsStage` 拿掉**
  （或在呼叫端加底線），**沒有功能影響**；和 `plugins.rs` 那條「三個欄位真的不見了」不是同一回事。

### 已知 flake

- `ok-extract` 的 `cargo test --release --lib` 2026-11-27 出現過一次 `557 passed; 1 failed`，同樣的命令重跑是
  `558 passed; 0 failed`。**失敗的那條測試名沒抓下來就重跑了，所以不知道是哪一條**，只能說沒重現。
  這個 session 早先另外看過 `sqlcache::inventory` 的載入 flake，可能是同一條也可能不是——沒有證據就不要當成同一條。
  懷疑的方向：測試共用來源根目錄下的 `.ok_cache.sqlite`，多條測試同時寫同一份快取。
- **做法**：下次再紅，**先把整份輸出存檔再 grep 測試名**（`cargo test ... > out.log 2>&1` 然後讀 `out.log`），
  不要直接重跑——一重跑它就消失，下一個人又得從頭查。suite 的尾巴只印總數，「1 failed」埋在中間和那
  兩百多條 warning 一樣看不見。

### 11-26 整合的非 lint 重複形狀：掃過，無發現（2026-11-27）

`unreachable_patterns` 抓得到「同一個 `match` 兩邊都保留」，但抓不到別的重複形狀（重複的 `if let` 鏈、重複的早退、
同一個 key 插兩次）——那些編得過也不會有 warning。`65551a150`／`60aa6208a` 兩次整合碰到的 **15 個 Rust 檔**
（`appearance.rs`、`appearance/{ops,overlays,properties,textures}.rs`、`appearance/properties/plugins.rs`、`card.rs`、
`ok-game-mcp/{control,guard}.rs`、`breed.rs`、`mods.rs`、`oklib.rs`、`portable_hair.rs`、`portable_hairdeck.rs`、
`tree_answers.rs`）逐一掃過：**除了已修的 `plugins.rs`（`6726a7821`），沒有第二處。**

做法與結果：找「同一個函式裡，同一行非瑣碎語句出現兩次」——那是「兩邊都保留」的特徵。共 18 處候選，逐處讀過，
**全部是兄弟分支共用同一段語句文字**，都可達、都該留：

| 候選 | 為什麼不是 bug |
|---|---|
| `plugins.rs replace()` :155／:160 | 一支是 `@name`（字串 map key）、一支是 `#n`（整數 map key），`return replace(..)` 只是碰巧同一行 |
| `oklib.rs pack_parallel()` :1328／:1333 | 一支用 `WITH_FALLBACK` pool（fallback 開著時）、一支用 `OUTSIDE` pool |
| `mods.rs find_guids_uncached()` :710／:714 | 同一個 `match` 的 `Some`（舊項過期／版本較低，先 remove）與 `None`（沒有快取）兩臂 |
| 同上 :722／:739 | 先走快取，`merge_zip_guids` 從磁碟補完快取後再解一次（中間有 `out.clear()`） |
| `portable_hair.rs install()` :197／:227 | `_HairGloss` 兩個來源：`other_gloss`／`m.gloss_mask`，與從 portable 資源包解出來的 |
| `appearance.rs request()` 5 處 | 一個 action dispatcher，各臂共用同一段「輸出已存在就報錯」的 guard 與 `return export_edited(..)` |
| 其餘（`card.rs apply_hair`、`mods.rs uncensor_sources_in_tree`、`oklib.rs take_card_pack`／`cli`、`appearance.rs patch_extended_data`） | 同樣是不同條件／不同子命令的兄弟分支 |

**這個負結果的限度**：偵測是比對「整行文字」，所以抓不到「語意重複但寫法不同」的兩支（例如整合時一邊改了變數名）。
真要再掃一次，從別的角度下手（例如同一函式裡對同一個 key 的兩次寫入、同一條件的兩次早退），不要重跑同一套文字比對。

### 待查清單第一批：和 11-26 整合有交集的 never-used（2026-11-27）

範圍是那 15 個整合檔案加上 `appearance/` 底下全部，共 **18 條** never-used（`cargo check --release --all-targets`，
預設 feature；每一條都同時在 `--no-default-features` 下也是 never-used，所以沒有「只有給 Unreal 那套在用」的情況）。
**一條都沒刪**，只給結論。

**判定出來的（5 條）**

| 項目 | 結論 |
|---|---|
| `mods.rs guid_rank_for`、`guid_from_zipmod`＋`guid_from_zipmod_uncached`、`uncensor_config_flag`、`zipmod_unity3d_bytes` | **刻意死的，不是整合切斷的消費者，沒有東西要復原。** 全crate 零個呼叫者（`guid_from_zipmod_uncached` 唯一的「使用」在 `mods.rs:1002`，也就是 `guid_from_zipmod` 自己裡面；`zipmod_one_unity3d` 在 `mods.rs:1997` 的使用同理在 `zipmod_unity3d_bytes` 裡面——兩對都是「快取外殼＋工作函式」整對一起死）。它們屬於「讀整棵 mods 樹／建 GUID 索引／快取」那一代，而 `8d837ea3b` 依使用者的硬規定（**永遠不準快取、永遠不能讀整棵 mods 樹**）把那條路退掉，GUID→archive 與覆寫資料改由基礎庫自己帶。**注意**：我沒有證明那個 commit 刪了它們的呼叫者（在它的 `mods.rs` diff 裡找不到這些名字的移除行），證據是那個 commit 自述的用途＋那條長期規則。所以：將來要刪它們是安全的，**但前提是那條規則還成立**。 |
| `mods.rs uncensor_body_bytes` | 唯一呼叫者是 `tests.rs:1560`，非測試建置自然報 unused——屬於第二批那類「預期如此」。 |

**還沒判定的（13 條）**：`appearance.rs resolver`／`clear_material_conflicts`、`appearance/live_head.rs dirty_categories`、
`appearance/properties/plugins.rs` 的 `guid` 欄位、`card.rs parse_material_editor_textures`／`..._borrowed`／
`unwrap_bin_map`、`mods.rs strip_all_manifest`／`uncensor_draw_bundle`／`uncensor_draw_material`／`zipmod_one_unity3d`。
**為什麼沒判定**：我用的是「按名字 grep 全 crate 找呼叫點」，而這些名字和同名的欄位／區域變數撞在一起——`resolver` grep
出 14 處、`guid` 417 處，但 rustc 說從來沒被用過，所以那些數字不是呼叫點。要判定它們得逐個讀（或用 rust-analyzer
的 references），不能靠名字比對。**別把這 13 條當成已經查過。**
