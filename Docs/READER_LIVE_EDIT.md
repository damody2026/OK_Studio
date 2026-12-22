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

## 量測與測試

- 整套守門：`Tools\lua\lua.exe Tools\tests\reader_live_edit_smoke.lua`（自己開讀卡器、量完關掉；先領 slot）。`--reverse` 是反面，`--fps 0` 不限幀。
- 畫面訊號：`OK live face shown: edit=… asked_frame=… shown_frame=… frames=…`。`shown_frame` 是像素上傳之後真正開始繪製的那個畫面的幀號，由 view extension 在繪製執行緒記下。
- 和重新開卡比對：`cargo test --release --lib a_live_edit_is_the_card_opened_again -- --ignored`（`OK_LIVE_CARDS`＝卡片清單檔、`OK_TEST_GAME_ROOT`）。反面：`OK_LIVE_REVERSE=1` 時每張卡都必須比出差異。
- 反面開關：`ok.LiveFace.Hold 1` 收下改動但不畫，「兩幀內看得到」的檢查必須失敗。
