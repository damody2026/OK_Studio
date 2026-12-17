# 改顏色為什麼還要重開整張卡（2026-12-18，下一版第一項）

走查量到：顏色頁改一個主色按「套用」要等 **33 秒**（卡 B），而原作是拖一下就變。這一份記的是**為什麼今天
只做掉一半**，以及下一版要動哪兩個地方 —— 免得下一個人再找一次。

## 今天做掉的一半：不再為了預覽做一張完整可攜卡

套用（換款式與屬性兩條都是）走 `appearance.rs` 的 `export_edited`。原作卡沒有可攜快照，於是
`shared_edited_outfit` 回 `None`、退回 `portable::shared` —— 那支 `for outfit in 0..count` **每一套服裝各開一次
整張卡**（走查的 log 裡七次 `OKCARD mods named=39`）。改法：原作卡的預覽送 `raw_card`，只把改好的卡寫出來，
照原作卡那條路開一次就好（`abf509db3`）。量到的結果（log 自己的時間戳，按鍵那一行 → `OK load3d result ok=1`）：

| 卡 | 動作 | 按下去到畫面好 | 其中 native apply |
|---|---|---:|---:|
| A（KK_007604） | 後髮 | 0.82 s | 3 ms |
| A | 上衣 | 約 2.0 s | 22 ms |
| B（罪木蜜柑2，227 mod） | 上衣／後髮／配件 | 6.08／6.88／6.44 s | 48／37／51 ms |

**寫卡＋打補丁＋寫檔加起來不到 100 毫秒**，剩下的全是「開一次這張卡」。所以顏色套用現在也應該掉到同一個
數量級（未實測，見下方「還沒驗的事」）。

## 還沒做的一半：不重開卡，只重烘那一件的貼圖

現場換貼圖的機制**已經存在**，缺的是讓原作卡與衣服走得進去：

- C++ 端 `AKKPreviewActor::ApplyHeadTextureSession`（`KKPreviewActor.cpp`）夠通用：比對候選 session 與現場
  session 的貼圖，只換有變的那幾個 renderer 的 `KKAppearanceMain`，不重建幾何也不重建 shader
  （它自己印 `geometry_rebuilt=0 shader_rebuilt=0`）。
- Rust 端是 `appearance/live_head.rs` 的 context：手上有卡的 raw、**每一套服裝的 portable snapshot**、預先備好的
  材質與 vanilla／mods／guids 索引。`prepare(target,key)` 把卡打補丁、只重烘那一類貼圖、算出 delta，
  `commit` 把 delta 套到現場 session。

**兩個擋路點：**

1. **context 是從 portable snapshot 建的**，所以原作卡開不起來 —— log 裡那句
   `Appearance context unavailable, retaining full preparation: live appearance requires a portable snapshot`
   對每一張原作卡都會出現。要讓原作卡能走，得改成從現場 session 自己的狀態建 snapshot（或讓 context 接受
   「沒有 portable payload」的來源）。
2. **`prepare` 只允許 406..=414**（頭部那幾類貼圖）：
   `if !matches!(t.category,406..=414){return Err("target requires geometry or composed skin preparation")}`，
   而重烘那一步 `OkSession::patch_preview_head_texture_cached` 本身也是頭部專用的。衣服主色、花紋縮放、光澤
   要走同一條路，得在 `OkSession` 加一條「重烘這一件衣服的貼圖」。

兩件都在共用 Rust（`live_head.rs`、`OkSession`），改完要有的證據：**改完存 OK 卡與 KKS 卡重開 0 項不同**、
**沒被指名的部件一個都沒變**、以及拖動時的節流（停手約 150 ms 才烘）不會讓最後一下丟掉。

## 還沒驗的事（寫在這裡，免得被當成已完成）

- 顏色套用本身的秒數**還沒實機量過**（機器 commit 吃緊，slot 排不到）。「33 秒已解決」目前是推論：它與換款式
  走同一條 `export_edited`，而 `raw_card` 已經同時接到屬性套用那條（`OKGalleryProperties.cpp::OnApplyProperties`）。
- 連點很多款式時只做最後一個（取消舊的）**沒有做**：目前是 `bAppearanceBusy` 擋住新的點擊。
- 「改完存檔重開 0 項不同」在 `raw_card` 之後**沒有重跑**（走查原本的對照是在舊路徑上做的）。
