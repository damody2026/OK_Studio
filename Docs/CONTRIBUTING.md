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

**不要用 `cargo fix` 清 `unused_variables`。** 它會把沒用到的綁定加上底線前綴，而「整合把某個值的使用者斷掉」留下的
痕跡**正好就是這個 warning**——自動加底線等於把證據一起擦掉。`unused_variables` 一律先讀再改；
`unused_imports` 與多餘的 `mut` 才是機械的。

### 現有 warning 基準（2026-11-27，`cargo check --release --all-targets`）

| crate | warning 數 |
|---|---:|
| `ok-extract` | **154**（132 unused function、27 unused import、15 多餘 `mut`、11 unused variable、11 unused method、9 unused field，其餘零散） |
| `ok-rules` | **2** |

`ok-extract` 這 154 條就是上面那個 bug 藏了一個禮拜的原因：`unreachable_patterns` 本來就會報，但一條新的埋在一百多條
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
