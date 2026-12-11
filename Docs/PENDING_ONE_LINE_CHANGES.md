# 待搭車的一行改動

**這份清單存在的理由**：有些改動只值一行，而它們在共用程式裡
（`Tools/ok-extract`、`Tools/ok-rules`、`Plugins/`、`Source/`）
⇒ 按專案規矩，動到那裡的提交要 `cargo check` ×2 ＋ 建兩個 Unreal 目標
⇒ **為一行診斷單獨付那兩次建置不值，而「記在帳上等下次」在實務上會蒸發。**

**所以規矩是一句**：

> **下一個提交動到那個檔的人，先看這份清單 —— 那些改動的建置成本已經被你付掉了。**

**而「把它寫成註解釘在現場」這次行不通**：加註解一樣動到那個檔、一樣要付那兩次建置
⇒ **所以這裡只能是文檔**（2026-12-12，協調者）。

| 檔案／位置 | 要改什麼 | 為什麼現在不改 | 記於 |
|---|---|---|---|
| `Tools/ok-extract/src/outfit_gaps.rs`（`report_vanilla_stand_in`） | 那一行不說**是誰問的** ⇒ 帶上**呼叫點與 outfit** ⇒ c12 的三筆 stand-in 都問 cat 105（其中一筆來自一個**胸罩** mod），而現在看不出它們各自是哪一條路問的 | 一行診斷，**與 §AR112 那一行同一個檔族 ⇒ 一起落最省** | §AR113③ |
| `Tools/ok-game-mcp`（`image_diff`／`image_stats` 的說明文字） | 兩支的說明要**講明它們比的是 luma** ⇒ 顏色的改變它們幾乎看不見（實測：モノクロ 對 セピア 給 `changed_px: 0`、`mean 0.51`，而三通道差 58.7） | 只是說明文字，單獨落要付那個 crate 的建置；而**一個只寫在帳上的限制會被漏掉** | `Docs/MEASUREMENT_RULES.md`「比的是亮度」那條、§AR108③ |
| `Tools/ok-game-mcp`（新工具 `image_diff_rgb`） | 一支**三通道**的差異讀數（平均 RGB 與兩圖的通道差），讓顏色相關的守門不必各自手寫 | 那是一刀，不是一行；等有第二個用例再做（目前只有濾鏡那一臂） | §AR108③ |
| ~~`Tools/ok-extract/src/clothes_texture.rs:1501`（`mask_report`）~~ **已落地** | ~~那個 `let Some(entry) = … else { continue };` 什麼都不印 ⇒ **改成印一列 `none <卡> outfit <n> <key>: no garment selected`** ⇒ 讀報告的人才分得出「那一套沒穿上衣」與「那一套沒被檢查」 | 一行診斷，單獨落要付 `cargo check` ×2 ＋ 兩個 UE 目標~~ | **A 線搭車落地**（`clothes_texture.rs` 那一刀，見 git log）；原記於 `Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md` §AR107②、§AR109、§AR111，**那份文檔由痛點線自己註明提交號**（不是我的檔） |

**那一筆的價值具體化**（2026-12-12，協調者）：**12 張 KK 卡裡有九張是裸上身**（`c01`–`c06`、`c09`–`c11`，兩側的 top id 都是 0）⇒ **它們的 `--mask-report` 一個罩都沒印**，**而我為此排了兩個候選、差點再開一次卡** ⇒ **那一行診斷落地之後，這九張的沉默會自己說出原因**（`no garment selected`）⇒ **它省掉的是下一個人重走一次這條路。**

**第一筆已落**（2026-12-12，A 線）：`clothes_texture.rs` 的 `mask_report` 那一行 ——
**搭在 `593527a89` 上，零額外建置**（那一刀本來就要動那個檔、本來就要跑那兩個 UE 目標）
⇒ 實測 `none klara.png outfit 3 OverBodyMask: no garment selected` ⇒ **那九張裸上身的卡的沉默現在自己說出原因。**
⇒ **這個機制有效：搭車的條件就是「下一個動到那個檔的人」，而那天之內就來了。**
**加一筆的格式**：一行一筆，四欄都要填；**落地之後把那一列刪掉**，並在原來記它的那份文檔上註明哪一個提交落的。

**已撤下的一筆**（2026-12-12）：`card.rs:656` 那一行（印 ME `renderer off` 的鍵）**不必落了** —— **那支讀數早就在樹上**：`ok-extract <遊戲> --oklib me-tex <卡>`（`oklib.rs:4720`）已經印 `OKMEREND object= coord= slot= renderer= state=`，而 `card.rs` 的 `#[ignore]` 測試`diag_kk384283_material_editor` 配 `OK_TEST_GAME_ROOT` 也讀得了任何一張卡。⇒ **而這是這份清單的第三個觸發條件：有時候根本不必付 —— 先問那支讀數是不是已經在。**
