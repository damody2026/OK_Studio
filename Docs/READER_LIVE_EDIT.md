# 讀卡器的即時編輯

使用者 2026-12-22：「調整妝容位置跟身體參數要反覆讀條是不對的，應該要 2 幀內即時反應」。

以前捏人頁的滑桿與顏色每改一次就改寫卡片、重新開卡、跑一次讀條。現在拖動時直接改畫面上的人物，放開後在背景寫進工作卡。

## 流程

1. 滑桿（`BuildMakerRate`）與顏色（`BuildMakerRgb`、顏色窗）的每次變化都呼叫 `UOKCharacterController::TryLiveEdits(…, bFinal)`（`Source/OpenKoikatsu/OKGalleryLiveEdit.cpp`）。
2. `face.*` 給 `OKGalleryLiveFace.cpp`，`body.*` 給 `OKGalleryLiveBody.cpp`。回傳 false 就走原來的 `properties_apply`（改寫、重開、讀條）。
3. 放開後 0.3 秒，在背景把最後的值寫進新的工作卡：不換角色、不讀條。另存、換服裝、換卡、別的改卡動作開始前先等它寫完（`DeferForLiveEdits`）。

處理函式只管畫面，不管存檔。

## 臉部怎麼做到和重新開卡一樣

臉的主貼圖是開卡時用遊戲自己的 create shader（KKS `Koikano/create_skinface`、KK `Shader Forge/create_head`）合成的。妝容滑桿改的只是那支 shader 的幾個常數。

- `Tools/ok-extract/src/live_face.rs`：開卡時（只有讀卡器要求，`OKKeepLiveFaces`）把 shader、貼圖、取樣設定與常數留在 session。改值時用**同一組函式**換常數再畫一次（`face_create_source::card_constants`、`clothes_gpu.cpp` 的 `draw_set`）。沒有第二份臉部描述，所以不會越改越不一樣。
- `Plugins/KKUnityBundle/…/KKPreviewLiveFace.cpp`：在工作執行緒畫圖、用同一個函式做 mip，把像素寫進這個角色自己的貼圖，並換進所有畫這張臉的材質。原本那張貼圖是共用快取，不能改。
- 唇彩、眼影顏色與臉部細節、臉頰光澤、嘴唇光澤是材質數值，當幀直接寫進材質。Material Editor 蓋掉的值不跟著滑桿動，和重新開卡一致。
- 套裝自帶妝容（enableMakeup）時，基礎妝容寫進卡片，但在這套衣服上看不到，和重新開卡一致。

- 眉毛、眼線與眼線陰影：開卡時把烤色之前的貼圖也留下，用同一個算式重新上色；顏色在貼圖、在材質 `_Color`、還是兩邊都有，照開卡當時走的路記下。眼線陰影跟的是膚色。Material Editor 蓋掉的不動。

時序：一幀之內只收值，幀末（`OnEndFrame`）畫一次最新的，下一幀的 Tick 取用，沒畫完就等（最多 12 ms）。所以高幀率下拖動時幀會變長（約到一次合成的時間）。

即時可改的鍵：`face.baseMakeup.paintLayout／paintColor／cheekColor／lipColor／eyeshadowColor`、`face.moleLayout／moleColor`、`face.lipLineColor`、`face.detailPower／cheekGlossPower／lipGlossPower`、`face.eyebrowColor／eyelineColor`。瞳孔、眼白、高光還是寫卡重開。`live_face.rs` 也認得 `body.skinMainColor／skinSubColor`（只管臉那一半，`AKKPreviewActor::SetLiveFace`）。

## 換妝容款式與位置預設（2026-12-23）

點選單裡的另一款也當場換上，不重新開卡、不讀條，存檔和滑桿走同一條背景寫入。

- 範圍：腮紅、口紅線、臉繪 1／2、痣（合成圖的一層）；唇、眼影（材質的 `_overtex1`／`_overtex3`）；眉、上眼線與陰影、下眼線（自己的貼圖）；臉繪 1／2 與痣的位置預設（等於同時動四個滑桿）。
- `UOKCharacterController::TryLivePick` → `AKKPreviewActor::PickLiveFace` → `appearance/live_kind.rs`（讀這一款）→ `LiveFace::pick`（換上）。讀貼圖用的是開卡時同一組函式；換層只重傳那一張貼圖，再用同一個 `draw` 畫。
- 第一次點某一款要讀它的貼圖，在背景讀，畫面不停、沒有讀條；讀過的留在程序裡（共用資源，不是某張卡的快取，上限 192 MB）。連點只算最後一下。
- KK 卡用 KK1 基礎庫的列表與貼圖讀，和它開卡時一樣：兩個遊戲同名的貼圖像素不同（下眼線差過 7 個像素）。
- 存檔：`properties_apply` 的 `picks`（`{target, item}`）先寫，`edits` 後寫。選了位置預設，那一層先前沒存的四個數字作廢，之後再拖的才算。
- 走原來重開的情況：Material Editor 蓋著這個部位的貼圖（原作選款式會把那張清掉，底下是什麼只有開卡知道）；那一列沒有貼圖可讀；材質沒有那個貼圖參數。卡片放在另一個遊戲的目錄、點的又是模組款式（重開後她未必有那個模組）。瞳孔、眼白、高光、鼻子與頭型不在範圍內。Material Editor 蓋著的部位，第一次點重開一次、蓋的貼圖被清掉，之後就是即時的。
- 繪圖超過 5 秒沒回來：寫警報、存檔、重開卡（`ok.LiveFace.Hold 2` 演練）。

## 量測與測試

- 整套守門：`Tools\lua\lua.exe Tools\tests\reader_live_edit_smoke.lua`（自己開讀卡器、量完關掉；先領 slot）。`--reverse` 是反面，`--fps 0` 不限幀。
- 畫面訊號：`OK live face shown: edit=… asked_frame=… shown_frame=… frames=…`。`shown_frame` 是像素上傳之後真正開始繪製的那個畫面的幀號，由 view extension 在繪製執行緒記下。
- 和重新開卡比對：`cargo test --release --lib a_live_edit_is_the_card_opened_again -- --ignored`（`OK_LIVE_CARDS`＝卡片清單檔、`OK_TEST_GAME_ROOT`）。反面：`OK_LIVE_REVERSE=1` 時每張卡都必須比出差異。
- 換款式：`Tools\lua\lua.exe Tools\tests\reader_live_pick_smoke.lua`（第一次點的時間、讀過的 2 幀內、重開後每張貼圖的尺寸／取樣／三層 mip 像素相同；`--reverse` 是反面）。資料層：`cargo test --release --lib a_live_pick_is_the_card_opened_again -- --ignored`（同樣兩個環境變數，`OK_LIVE_EACH` 每類取幾款、`OK_LIVE_TARGETS` 只跑哪些）。
- 反面開關：`ok.LiveFace.Hold 1` 收下改動但不畫，「兩幀內看得到」的檢查必須失敗。
