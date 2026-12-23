# 讀卡器的即時編輯：身體

使用者 2026-12-22：「調整妝容位置跟身體參數要反復讀條是不對的，應該要 2 幀內即時反應」。共用入口與臉部見 [READER_LIVE_EDIT.md](READER_LIVE_EDIT.md)，這份只講 `body.*`。

## 身體頁每一項怎麼走

三種介面（經典、KK、KKS）用同一個入口，差別只在哪一頁列出哪幾項。

| 項目 | 以前 | 現在 | 改到什麼 |
|---|---|---|---|
| 身形滑桿（`shapeValueBody`）、骨骼調整、胸部柔軟度與重量 | 即時 | 即時（沒動） | 骨架、物理 |
| 皮膚主色、副色 `skinMainColor`／`skinSubColor` | 重開卡 | 即時；臉那一半由臉部的即時編輯畫，兩邊同一次改動一起動 | 身體貼圖＋臉部貼圖 |
| 指甲顏色 `nailColor` | 重開卡 | 即時 | 身體貼圖 |
| 身體彩繪的顏色、透明度、位置、旋轉、大小 `paintColor`／`paintLayout` | 重開卡 | 即時（一個例外，見下） | 身體貼圖 |
| 細節強度、皮膚光澤、指甲光澤 | 重開卡 | 即時 | 材質數值 |
| 乳暈大小、光澤、顏色；體毛顏色 | 暫存，按「套用」後重開卡 | 改了就即時 | 材質數值 |
| 附加線 `drawAddLine` | 重開卡 | 即時 | 材質數值 |
| 骨架種類 `typeBone` | 重開卡 | 即時 | 骨架重算 |
| 曬痕顏色 `sunburnColor` | 暫存，按「套用」後重開卡 | 只寫進卡片，不重開 | 沒有：我們的身體合成還沒畫曬痕，重新開卡也看不到 |
| 選種類：細節、乳頭、體毛、彩繪 1／2 的圖案 | 重開卡 | 即時；第一次讀某個 mod 的貼圖在背景讀（多半 1～120 ms），讀完 2 幀內 | 身體貼圖或那一張材質貼圖 |
| 選彩繪的位置預設 | 重開卡 | 即時；四條滑桿跟著移到預設的位置。再點一次同一個預設不動，和寫卡片的結果一樣 | 身體貼圖 |
| 選曬痕種類 | 重開卡 | 只寫進卡片，不重開 | 沒有：曬痕還沒畫 |
| 選單的「無」「隨機」「重置類型」 | 重開卡 | 即時（和點格子同一個入口） | 同上 |
| 胸部柔軟度、重量的數字格 | 暫存，按「套用」後重開卡 | 即時，和上面兩條滑桿同步 | 物理 |
| 「使用眉色」「使用髮色」 | 重開卡 | 即時 | 體毛顏色 |
| 「將體毛顏色套用到頭髮及眉毛」（KK、KKS）；眉毛頁的「將眉色套用到頭髮及體毛」 | 重開卡 | 即時 | 頭髮的材質數值；烤進貼圖的那幾件重畫那一張（見「頭髮顏色」） |
| Skin Overlays 頁：臉與身體的上層、下層，匯入與清除 | 重開卡 | 寫卡後重畫那一張，不重開 | 臉部或身體貼圖 |

身體頁沒有「身體替換」（UncensorSelector）的控制，所以沒有會換身體網格的項目。

### 還要重開卡的，與原因

- **mod 改過身體貼圖（`material.post_texture`）的卡**：貼圖類走重開卡，因為要讓那個 mod 再處理一次。
- **帶 `okPv` 快照的舊式獨立卡**：開出來的貼圖已經是成品，沒有合成的輸入。
- **卡片在另一個遊戲目錄、點的又是模組款式**：同臉部，重開後她未必有那個模組。

身體貼圖被 Material Editor 換掉的卡：選種類會照原本的規則把那張拿掉，底下那張即時畫出來；只動滑桿時值照樣寫進卡片，畫面不變，重新開卡也一樣。

## 換種類與覆蓋圖

- `UOKCharacterController::TryLivePick`（和臉部共用）→ `AKKPreviewActor::PickLiveBody` → `appearance/live_body_kind.rs`（讀這一款）→ `LiveBody::pick`（換上）。存檔是同一個請求的 `picks`；位置預設另外把四個數字寫成明確的值，因為再選回卡片原本的預設時，寫卡那段不會寫數字。
- 彩繪在開卡時透明度是 0：開卡不讀看不見的彩繪。第一次拉起來時先讀圖（`WakeLivePaint`），不重開。
- 覆蓋圖：`TryLiveOverlays`。新卡寫好後，身體與臉各自比對覆蓋圖的長度和檢查碼，變了的重畫。臉的下層要從沒有覆蓋的底圖重疊，所以開卡時多留一份（`face_create_source::Bare`）。眼睛類（5～10、20、30）不在這裡。
## 頭髮顏色

`AKKPreviewActor::SetLiveHair`（`KKPreviewLiveHair.cpp`）收任何 `hair.parts.<0～3>.<底色|根部|髮梢|輪廓|光澤>.<通道>`，誰都可以叫；現在只有體毛與眉毛頁的按鈕在用，頭髮頁還沒接。

- 髮色有兩種去處：寫進材質（`_Color`～`_Color3`、`_LineColor`、`_GlossColor`），或開卡時烤進貼圖。**上色的那段程式自己記下來**（`live_hair.rs` 的 `mark`、`baked`），開卡最後收到部件上（`SessionPart::dye`）；不從結果反推，因為兩個顏色剛好一樣時分不出來。
- 烤進貼圖的，用留下的原圖與遮罩、同一支函式重畫，在背景畫，畫好就換。
- Material Editor 蓋過的顏色不跟著動，和重新開卡一樣。全部髮件都被蓋過的卡（C000、C090、`KK_384915`），按了畫面不變，也不重開。
- 說不出顏色來源的髮件、染過或用 HairDeck 的頭髮、顏色寫死在材質圖裡的髮件：整組照舊重開卡，log 寫 `OK live hair: opened again (原因)`。最後一種目前只有輪廓與光澤色會遇到，上面兩個按鈕不改這兩色。

## 怎麼做到和重新開卡一樣

身體貼圖是開卡時我們自己合成的：底圖 → 皮膚覆蓋層（KSOX）→ 膚色／副色／彩繪／指甲 → 上層覆蓋層。

- `Tools/ok-extract/src/live_body.rs`：讀卡器開卡時（`OKKeepLiveBodies`）把合成的輸入留在 session（還是壓縮的，不多花開卡時間）。改值時用**開卡同一段程式**（`unity::body_create_rows`、`composite_overlay_rgba`）換掉顏色與位置再畫一次。
- 哪些部件、哪些數值會跟著動，是拿**開卡交出來的結果**和卡片的值比出來的：Material Editor 蓋掉的不跟著滑桿動。
- `KKPreviewLiveBody.cpp`：在工作執行緒畫，下一幀把像素寫進這個角色自己的貼圖（原本那張是共用快取，不能改）。下一幀還沒畫完就等它，所以拖膚色時畫面會慢到「畫一張的速度」，不會落在手後面。
- 存檔由共用入口在放開 0.3 秒後於背景寫進工作卡。
- OK 卡的工作卡第一次編輯後就不帶 OK 區塊；以前第二次編輯會把全部服裝重新打包成 `okPv` 快照（約 5 秒，之後也不能即時）。現在照原樣寫（約 20 毫秒），所以選髮型之類的重開卡之後，滑桿仍然即時（`appearance.rs` 的 `stripped`）。

合成那段程式順手改快了，結果逐位元組不變（`live_body` 與 `body_paint` 的測試拿舊寫法比）：2048×2048 的身體從 30～150 ms 降到 15～35 ms，開卡也用得到。

## 量測與測試

- `cargo test --release --lib a_live_edit_is_the_card_opened_again -- --ignored`（`OK_LIVE_CARDS`＝卡片清單檔、`OK_TEST_GAME_ROOT`）：所有鍵都動過，再把卡片照存檔的方式改好、重新開，逐像素比貼圖、比材質數值、骨架與頂點。`OK_LIVE_PAINT=1` 先給卡片兩個彩繪；`OK_LIVE_REVERSE=1` 是反面，必須失敗。
- 開卡時間對照：`OK_LIVE_BODY=1`／`0` 強制留或不留合成輸入。
- `Tools\lua\lua.exe Tools\tests\reader_live_body_smoke.lua --card <png>`：在讀卡器裡三種介面各拖一輪，量幀號、有沒有讀條、存檔與重新開卡後的材質和貼圖。`--reverse`（`ok.LiveBody.Hold 1`）收下改動但不畫，兩幀的檢查必須失敗。

- `cargo test --release --lib a_kind_picked_live_is_the_card_opened_again -- --ignored`：每種款式選幾個，和寫好再開的卡比貼圖、取樣、數值；`OK_LIVE_REVERSE=1` 是反面。`a_skin_overlay_changed_live_is_the_card_opened_again` 比四種覆蓋圖的放上與清除。
- `Tools\lua\lua.exe Tools\tests\reader_body_sweep.lua --card <png> --png <圖>`：用 `ok.ReaderSweep` 把身體每一頁的**真實控制**逐項操作一次，列出哪些重開卡、哪些只是暫存或被拒絕，最後重開卡比貼圖與數值；`--out` 輸出表格。每個選單只點前 3 格，其餘計數。`--reverse`（`ok.LiveBody.Off 1`）必須抓到重開。

- `cargo test --release --lib hair_coloured_live_is_the_card_opened_with_it -- --ignored`：每一頂頭髮的五個顏色都改，和寫好再開的卡比材質、貼圖與畫出來的值；`OK_LIVE_REVERSE=1` 是反面。
- `Tools\lua\lua.exe Tools\tests\reader_live_hair_smoke.lua --cards <png,…> [--sets kk,kks,classic]`：按體毛、眉毛頁的兩個按鈕，再單改幾個髮色，和重新開卡比；`--reverse` 必須失敗。
- `Tools\lua\lua.exe Tools\tests\reader_live_clothes_smoke.lua --card <png>`：換服裝套、換一件衣服之後再改皮膚，和重新開卡比；`--reverse` 必須失敗。
- `Tools\lua\lua.exe Tools\tests\reader_body_mouse.lua [--sets …] [--pages …]`：真實滑鼠，每頁滑桿、顏色、格子、按鈕各一；位置來自 `ok.ReaderScreen places` 與 `colourwindow`。
- `Tools\lua\lua.exe Tools\tests\reader_live_early_smoke.lua --card <png>`：角色剛開出來、材質還是替身時就改值，材質到齊後和重新開卡比（`ok.HoldStandIns`、`ok.LiveBody early`）；`--reverse` 必須失敗。
- 照抄身體材質的衣服（`ChaCopyBodyMaterial`，過膝襪口的皮膚）跟著身體一起換：`SessionPart::draws_body`。對照用 `KK_384915`、`Faelynn`。

### 2026-12-23 的總表（C033，真實控制逐項操作）

| 頁 | classic | KK | KKS |
|---|---|---|---|
| 全身 | 35 即時 | 40 即時 | 41 即時 |
| 胸部 | 71 即時 | 72 即時 | 72 即時 |
| 軀幹 | 24 即時 | 61 即時 | 61 即時 |
| 腰臀 | 24 即時 | 46 即時 | 46 即時 |
| 手臂 | 21 即時 | 21 即時 | 21 即時 |
| 腿部 | 27 即時 | 27 即時 | 27 即時 |
| 骨骼 | 663 即時 | 609 即時 | 609 即時 |
| 懷孕 | 57 即時 | 57 即時 | 57 即時 |
| 皮膚 | 69 即時 | — | — |
| 指甲 | 19 即時 | 5 即時 | 6 即時 |
| 身體彩繪 | 119 即時 | 53 即時 | 53 即時 |
| Chest 2 | — | 91 即時 | 91 即時 |
| Nipples | — | 31 即時 | 31 即時 |
| Upper Body 2 | — | 28 即時 | 28 即時 |
| Lower Body 2 | — | 40 即時 | 40 即時 |
| Arms 2 | — | 64 即時 | 64 即時 |
| Forearms | — | 19 即時 | 19 即時 |
| Hands | — | 274 即時 | 274 即時 |
| Thighs | — | 55 即時 | 55 即時 |
| Feet & Calves | — | 91 即時 | 91 即時 |
| 體毛 | — | 19 即時、**3 重載** | 17 即時、**3 重載** |
| Genitals | — | 25 即時 | 25 即時 |
| 曬痕 | — | 27 即時 | 27 即時 |
| Skin Overlays | — | 15 即時 | 15 即時 |
| 身體全部形狀 | — | 132 即時 | 132 即時 |

KK 與 KKS 的 3 項都在體毛頁（同一天稍後已改成即時，見下一節）：「將體毛顏色套用到頭髮及眉毛」要重開，之後同一頁的「使用眉色」「使用髮色」因為屬性列沒重讀也跟著重開（單獨按都是即時）。三套最後重新開卡，貼圖差 0、材質數值差 0。沒算進去：匯出檔案的按鈕、搜尋欄、Material Editor 視窗；選單每種點 3 格，其餘同一種控制只計數。
### 2026-12-22 的結果

| 量什麼 | 結果 |
|---|---|
| 改值到畫面 | 貼圖類最多 2 幀、數值與骨架類 1 幀（三種介面；1024 與 2048 的身體、兩層彩繪、限 60 幀與不限幀都量過），拖曳中沒有讀條 |
| 拖曳時一幀多長 | 數值類不變；貼圖類限 60 幀時約 19～26 ms，不限幀時約 35～45 ms（等那一張畫完） |
| 和重新開卡比（8 張卡，全部項目一起改） | 貼圖差 0、材質數值差 0、骨架差 0、身體／頭／衣服頂點差 0；掛在骨頭上的飾品最多 0.18 mm，會晃的頭髮最多 0.15 mm |
| 154＋101 張部件清單 | 差異 0 |
| 開卡時間（5 張，各 4 輪，留著合成輸入） | 12.24 → 11.83 秒 |

已知、不是這次造成的：改身高時，掛在 `cf_J_FaceUp_ty` 上的髮飾 `cf_acs_f_03_00` 和重新開卡差 3.4 cm（身高滑桿原本就是即時的）。