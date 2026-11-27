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

### 待查清單第二批：第一批剩下的 13 條，與整份清單的分流（2026-11-27）

**先講方法**：`rustc` 的 dead_code 本身就是精確的引用分析，它說「從來沒被用過」就是真的沒被用過——所以要查的不是
「有沒有被用」，而是**哪一種**：預期如此／刻意死的／疑似被切斷的消費者。另外，lib crate 裡從 crate root 到得了的
`pub` 項目不會被報 dead，所以**凡是被報出來的，都不可能是「別的 crate 在用」**。

**13 條的結論：全部是「預期如此」——唯一的消費者在測試裡，沒有一條是被切斷的消費者。**

| 項目 | 消費者 |
|---|---|
| `appearance.rs resolver`、`clear_material_conflicts` | 只有 `appearance.rs` 自己的 `#[cfg(test)]` 區塊（:730／:919、:739／:908／:919） |
| `appearance/live_head.rs dirty_categories` | 只有 `live_head.rs` 的測試（:392／:404） |
| `card.rs parse_material_editor_textures`、`unwrap_bin_map` | 只有 `card.rs` 的測試（:2678／:2726、:3298） |
| `card.rs parse_material_editor_textures_borrowed` | 唯一的非測試引用在 `card.rs:829`，也就是**在 `parse_material_editor_textures` 裡面**，而那個本身只有測試在用——整條鏈是測試專用 |
| `mods.rs strip_all_manifest` | 只有 `mods.rs` 的測試（5 處 `super::strip_all_manifest`） |
| `mods.rs uncensor_draw_material` | 只有 `skin_source.rs:325` 的測試 |
| `mods.rs uncensor_draw_bundle` | 唯一的非測試引用在 `mods.rs:1188`，在 `uncensor_draw_material` 裡面，而那個只有測試在用——同樣整條鏈 |
| `mods.rs zipmod_one_unity3d` | `tests.rs` 四處＋`session.rs:6153` 的測試；另一個引用在已死的 `zipmod_unity3d_bytes` 裡面 |
| `appearance/properties/plugins.rs` 的 `guid` 欄位 | 欄位，不是函式；同樣只有測試路徑在讀 |

**一個偵測上的坑**：判斷「是不是測試」只找 inline 的 `#[cfg(test)]` 區塊會漏掉**整個檔案都是測試**的那種
（`tests.rs`、`session_renderer_tests.rs` 由 `lib.rs` 的 `#[cfg(test)] mod` 引入，檔案開頭直接就是 `#[test] fn`，
裡面沒有 inline 的 cfg 區塊）。第一次跑時那些引用被誤標成 prod。要自己寫這種偵測，記得把整份測試檔也算進去。

### 剩下那一百多條的分流（2026-11-27）

`ok-extract` 目前 **143 條** never-used 的函式／方法。把「引用來自另一個也已死的函式」也算成不算引用（做一次遞移），分成三堆：

| 堆 | 數量 | 怎麼處理 |
|---|---:|---|
| 只有測試在用（含透過已死的外殼） | **46** | 「預期如此」，benign。清單可以把這堆整批劃掉 |
| 完全沒有任何引用 | **58** | **最值得查的一堆**——第一批判定的那四條就是從這裡來的。下一個人從這裡開始 |
| 還有看起來活著的引用 | **39** | **這 39 條我沒判定，而且不能用文字比對判定**：名字是 `apply`、`blend`、`bake`、`color`、`count`、`decode`、`angles` 這類，`名字(` 這個比對會打到**任何型別上同名的方法呼叫**，所以那些「引用」多半是撞名。要判定得用 `rust-analyzer` 的 references（`~/.cargo/bin/rust-analyzer` 有裝）或逐個讀 |

另外注意：這份清單裡有一條來自 `Tools/vendor/unity-asset-binary/object.rs`（`object_bytes`）——那是 vendor 進來的依賴，
不是我們自己的程式碼，同一次 `cargo check` 一起報出來的，不要算進 `ok-extract` 的帳。

### 待查清單第三批：57 條「完全沒有引用」的，以及 pickaxe 的盲區（2026-11-27）

**先講最重要的限度**：這個 repo 的根 commit `a4f2c5fd1`（2026-10-20）**沒有 parent**——歷史被壓成一包過（之後 3448 個
commit）。所以 `git log -S '<名字>'` 對「生命全在根 commit 裡面」的符號**查不到任何東西**：那個拿掉呼叫者的 commit
已經不存在了。**「pickaxe 找不到」既不等於「刻意死的」也不等於「被切斷」，而是證據被壓掉了。**
57 條（已扣掉 vendor 的 `object_bytes`）裡：

| | 數量 | 意思 |
|---|---:|---|
| pickaxe 盲區（只出現在根 commit） | **27** | git 考古答不了，只能讀碼。`dbone.rs` 的 `hang_*` 六件一家（`hang_serialized`／`hang_bones`／`hang_from_files`／`hang_from_bytes`／`hang_clothes_on_body`／`hang_from_path`）整家都在這堆 |
| 有根 commit 之後的 commit 碰過 | **30** | 可以追，下面是這批查到的 |

**優先範圍已經查完了**：`appearance/`、`oklib.rs`、`extract.rs` **一條都沒有**（這三處在「完全沒有引用」這一軸上是乾淨的），
`mods.rs` 那五條就是第一批判定過的那五條。所以整合碰過的檔案與開卡主路徑沒有第二個 `plugins.rs`。

**查到的（這批沒有一條是被切斷的消費者）**

| 群 | commit | 結論 |
|---|---|---|
| `unity/tints.rs` 的 `tint_hair_png`、`multiply_line_tex`、`blend_mask_tint`、`stamp_overtex` | `23e1501b9`（2026-10-29 重構 5c） | **pickaxe 打到的是「搬家」不是「拿掉呼叫者」**：那個 commit 把配色程式碼從 `unity.rs` 搬到 `unity/tints.rs`，diffstat 幾乎對稱（468−／469＋） |
| `unity/prefabs.rs` 的 `meshes_from_loaded_bundle`、`skeleton_for_mesh_pathid`、`meshes_from_bundle_bytes`、`collect_prefab_mesh_map` | `4627cccce`（2026-10-29 重構 5d） | 同上，767−／768＋ 的搬家 |
| `h_playback.rs` 的 `apply_contacts_prepared_with_policy` | `eb1c806db`（2026-11-06） | **這條真的是「commit 拿掉了唯一的呼叫者」**（`ffi.rs` 裡那行被刪掉），但同一個 hunk 就把它換成了 `apply_contacts_roles(female, male, third…)`——多吃一個第三人的新入口。**是乾淨的取代，功能搬走了不是掉了**。證據強度比 `mods.rs` 那五條好：刪除與取代在同一個 hunk 裡看得到 |

**`-S` 的三個假線索（都在這一批踩到）**：它回答的是「哪些 commit 讓這個字串的出現次數變了」，所以會打到
①檔案拆分搬家（上面兩群）、②同一個 commit 裡別的檔案提到這個名字（`eb1c806db` 在 `h_playback.rs` 裡根本沒動到那個名字，
真正的那行在 `ffi.rs`）、③**完全無關的編輯**——`bin/ok-preview-pack.rs` 的 `main` 列出 `478e58a8e`，那是我自己清 import
的那個 commit，只因為碰到同一個檔案。**所以 pickaxe 的每個命中都要把 diff 讀完才能信，不能只看 commit 清單下結論。**

**下一個人從哪裡接**：剩下 27 條盲區要讀碼（`hang_*` 那一家六件先一起看，整家一起死通常是整個子系統退役）；
另外 26 條可追的還沒逐條看完（只看了上面三群）。
