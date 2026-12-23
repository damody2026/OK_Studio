# 讀卡器的即時編輯

使用者 2026-12-22：「調整妝容位置跟身體參數要反覆讀條是不對的，應該要 2 幀內即時反應」。
使用者 2026-12-23：「應該臉跟身體的所有設定都不應該重新載入模型才對」。

兩條路：滑桿與顏色**即時改值**（兩幀內），種類、位置預設、開關**換外觀**（約一秒，不讀條、不重載模型，見下面「換外觀」）。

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

即時可改的鍵：`face.baseMakeup.paintLayout／paintColor／cheekColor／lipColor／eyeshadowColor`、`face.moleLayout／moleColor`、`face.lipLineColor`、`face.detailPower／cheekGlossPower／lipGlossPower`、`face.eyebrowColor／eyelineColor`，以及瞳孔（`face.pupil.*`、`face.pupilX／Y／Width／Height`）、眼白（`face.whiteBaseColor／whiteSubColor`）、高光（`face.hl*`）的顏色、位置與大小。瞳孔與眼白用開卡時的同一個算式重烤，高光是材質數值；視線不中斷。`live_face.rs` 也認得 `body.skinMainColor／skinSubColor`（只管臉那一半，`AKKPreviewActor::SetLiveFace`）。

## 換外觀（種類、位置預設、開關、材質頁裡臉與身體的項目）

`ok.Looks 0` 關掉這條路，一律走載入（守門的反面用）。

以前選一個眼影種類就要重新開卡：模型拆掉重建、讀條、頁面上的滑桿列全部退回「讀取目前角色的可編輯設定…」。

1. 卡片在背景寫好後呼叫 `UOKCharacterController::ShowEditedLooks`（`Source/OpenKoikatsu/OKGalleryLooks.cpp`）。走這條的動作由 `IsLooksEdit` 與 `ApplyAppearanceItem` 的 `section` 判斷：只動臉或身體的才算。
2. 背景執行緒用 `ok_session_open_looks`（`Tools/ok-extract/src/looks.rs`）開那張卡。它和開卡是**同一段程式**，只是不做頭髮、衣服、飾品。
3. `ok_session_look_changes` 和畫面上的 session 逐部件比。每個欄位都歸在「外觀」或「網格」，`every_field_is_a_look_or_a_shape` 守著：`SessionPart` 加了欄位沒歸類就失敗。
4. 有變的部件交給換衣用的分段搭建（`BeginWardrobeStage`，每幀幾毫秒）做出材質，把不同的貼圖與數值抄進她現在的材質（`AKKPreviewActor::TakeStagedLooks`），搭好的東西丟掉。模型、骨架、動作、視線、相機都不動。
5. 屬性列留在畫面上，背景重讀，值有變才重建頁面。

規矩：

- 身體的 `_AlphaMask` 是衣服決定的，換外觀時留用畫面上的那張。
- 抄之前先確認每個材質都有對應的位置，缺一個就整個不換、改走載入，log 寫 `OK looks: she is loaded instead (原因)`。
- 格子點選之後，縮圖沿用已有的（`AppearanceThumbPaths`），標題用新項目的名字（`PickedAppearance`），不重讀目錄。
- 等待期間滑桿照樣能拖，換上新外觀後重放（`LooksReplay`）。
- 雙齒（`cf_O_canine`）在讀卡器裡一律先建好、藏起來，開關只切顯示。
- shader 還在編譯時，表面先用替身材質，真正的材質在 `PendingPreviewMaterials` 等著；換外觀要改的是那一個，不是替身（2026-12-23：漏了這點，改了卡、畫面沒變、log 還寫成功）。
- 搭好的部件一個也沒接上就算失敗、走載入，不能算「沒有要換的」。
- 用一般網格畫的部件（頭髮、沒有眼睛畫法的虹膜）身上沒有編號標籤，從 `Parts` 查是哪一個。
- OK 卡第一次改身體時，卡內的身體網格可能和安裝目錄的不同（`klara.png`，8387 與 8302 頂點）：留用畫面上的網格，只換材質。骨頭清單也不同（715 與 710 根），搭建前先照她現在的骨頭改寫（`looks::on_rig`），否則每個部件都搭不起來。
- 臉部、身體頁上會染頭髮的按鈕（眉色或體毛色套用到頭髮）：連頭髮與飾品一起開、一起比（`Asked::WithHair`）。

### 換頭型

頭型是另一個網格，但不必重新載入。`LookChanges` 說不行時問 `HeadFits`，可以就只換頭部：

1. `HeadKeep`（背景）把新開的那份只留頭部。
2. `BeginHead`／`ContinueLooks` 用同一套分段搭建做出新的頭。
3. `TakeStagedHead` 一次換上：舊頭的部件留在原編號、清空（role `retired`），新頭接在最後，所以頭髮、衣服、飾品的編號都不變；頭的骨頭、表情與形狀鍵換成新的（`looks::head_take`）。頭髮與掛在骨頭上的東西跟著新頭的骨頭走。

換完要讓「透過頭髮看見眉眼」重新接上（`ForegroundSeenComponents`、`ForegroundSeenOcclusionOn`）。

套體型用滑桿那條 `ApplyShapeLive`：衣服與頭髮的物理掛在身體骨頭上，換頭不必重新靜置。原本每次都重新靜置，那一幀 126–150 毫秒；現在 34–46 毫秒。

### 複製身體的材質層

複製一層就是她的身體再畫一次，名字相同、材質名不同。走換頭型同一套（`HeadFits`→`HeadKeep`→`TakeStagedHead`），`looks::body_layers` 以材質名認出多了哪一層、少了哪一層：

- 新的那層用她畫面上那個身體的網格，不用安裝目錄的：兩者可能不同（`klara.png`），兩層皮膚會互相穿出來。
- 衣服裁身體的遮罩每一層都要有（`body_cover::apply`），否則一層裁了、另一層還露著。
- 其他外觀也有差時（OK 卡自己的資源包與安裝目錄差一個數值），接好之後再換一次外觀（`Layers::more`）。
- `live_body::go_on_from` 以「第 n 個對第 n 個」認同名的身體。

### 材質頁（Material Editor）

- 臉與身體的數值、顏色：當幀直接寫到她身上的材質，卡片在背景存（`ShowMaterialEdit` → `AKKPreviewActor::SetLiveMaterial` → `live_material.rs` 找部件）。拖滑桿、拖調色盤途中也跟著變，放開才存。存好後照舊讀一次外觀，以它為準；`OK looks taken: … moved:` 列出它還更正了什麼，正常是空的。
- 一個參數存的是原值還是線性顏色，由現在的值和卡片的值對出來；兩者都對不上（開卡時另外算過）就不猜，等外觀讀好才變，log 有 `OK live material: … waits for an open`。著色程式不用的參數本來就不會變。`_liquidftop`、`_liquidfbot`、`_liquidbtop`、`_liquidbbot`、`_liquidface` 是當下的狀態，卡片的值從不顯示。
- 重設：當幀回到「卡片沒有這條記錄時」的值，也就是頁面上次列出它時的值，欄位的 `saved` 為 false 才算（`NoteMaterialBase`；記錄的值可以剛好等於原值，不能用相等來判斷）。記錄是卡片自帶的就不知道，等外觀讀好才變；不能拿記錄裡的 `ValueOriginal` 頂替，那是製作者當時的值（`C050` 的 `SpecularPower` 記著 0.458，這裡開卡是 0.094）。
- 正在寫的、寫好但外觀還沒換上的改動記在 `MaterialWriting`，較早的外觀換上時再蓋回去，畫面不會跳回舊值。
- 排隊的改動一次寫進一張卡（`material_ui_apply` 的 `changes`），其中一項寫不進去不影響其他項。寫卡失敗時，畫面退回卡片的樣子。
- `_alpha_a`、`_alpha_b`、`_MainTex_ST`、名字有 `Shadow` 的參數，換外觀不帶過去（由穿脫狀態與場景掌管），`moved:` 看不到它們，要靠完整重開比對。
- 貼圖、關鍵字、渲染佇列、渲染器狀態、著色程式、混合方式、複製材質層：背景讀好再換上。
- 換著色程式、換混合方式也不載入：身體直接換材質，臉走換頭型。上衣裁過身體時（`body_cut`），不論什麼程式都畫成遮罩，和完整開卡相同。
- 新程式不畫描邊時把她那層收起來，要畫時再顯示。透明排序在元件上，跟著材質一起帶過去。
- 前一項還沒寫完就改下一項：排隊，同一項只留最新的值（`ApplyMaterialEdit`）。以前直接丟掉，只閃一行「Busy」。
- 重讀材質頁後，只有數值不同就不重建頁面；滑鼠還按著也不重建。整頁重建約 0.7 秒。
- 模組的著色器清單要在開卡的視圖之外讀（`installed_shader_sections`），否則改過一次之後每個模組都被拒絕。

仍要載入的：

| 設定 | 原因 |
|---|---|
| 身體的改動即時換不上、退到換外觀，而身上的衣服照抄身體材質（`ChaCopyBodyMaterial`） | 衣服也要跟著變；即時那條路會連衣服一起換，不受影響 |
| 眉色、體毛色染頭髮，而即時換色做不到（`AKKPreviewActor::SetLiveHair` 回 false：頭髮的材質沒有那個參數，或貼圖後來又改過），又遇上 OK 卡製作時缺了頭髮的 mod | 先試即時換色，再試換外觀，兩邊的頭髮不是同一個才載入。`klara.png` 的頭髮由 Material Editor 蓋色，按鈕只改卡、不載入 |

## 換妝容款式與位置預設（2026-12-23）

點選單裡的另一款也當場換上，不重新開卡、不讀條，存檔和滑桿走同一條背景寫入。

- 範圍：腮紅、口紅線、臉繪 1／2、痣（合成圖的一層）；唇、眼影（材質的 `_overtex1`／`_overtex3`）；眉、上眼線與陰影、下眼線（自己的貼圖）；臉繪 1／2 與痣的位置預設（等於同時動四個滑桿）。
- `UOKCharacterController::TryLivePick` → `AKKPreviewActor::PickLiveFace` → `appearance/live_kind.rs`（讀這一款）→ `LiveFace::pick`（換上）。讀貼圖用的是開卡時同一組函式；換層只重傳那一張貼圖，再用同一個 `draw` 畫。
- 第一次點某一款要讀它的貼圖，在背景讀，畫面不停、沒有讀條；讀過的留在程序裡（共用資源，不是某張卡的快取，上限 192 MB）。連點只算最後一下。
- KK 卡用 KK1 基礎庫的列表與貼圖讀，和它開卡時一樣：兩個遊戲同名的貼圖像素不同（下眼線差過 7 個像素）。
- 存檔：`properties_apply` 的 `picks`（`{target, item}`）先寫，`edits` 後寫。選了位置預設，那一層先前沒存的四個數字作廢，之後再拖的才算。
- 接不住的改走「換外觀」（約 1 秒，不重新載入模型、不讀條），不再重開卡。這些情況：Material Editor 蓋著這個部位的貼圖（原作選款式會把那張清掉，底下是什麼只有開卡知道）；那一列沒有貼圖可讀；材質沒有那個貼圖參數。卡片放在另一個遊戲的目錄、點的又是模組款式（重開後她未必有那個模組）。瞳孔、眼白、高光、鼻子與頭型不在範圍內。Material Editor 蓋著的部位，第一次點走一次換外觀、蓋的貼圖被清掉，之後就是即時的。
- `ApplyAppearanceItem` 的順序：先 `TryLivePick`，它回 false（或讀完才發現換不上）就往下走 `ShowEditedLooks`。前一款還在換外觀時，後面點的也併進換外觀，不搶著畫。整張卡重新載入是最後一步，只在換外觀也做不到時。身體的種類（`PickLiveBody`，[READER_LIVE_EDIT_BODY.md](READER_LIVE_EDIT_BODY.md)）與疊加圖（`TryLiveOverlays`）同一個順序。
- 換外觀換到身體時，身體的即時資料一起換成新的（`live_body::go_on_from`），之後拖滑桿從新的樣子接著畫。
- 接身體的種類：`TryLivePick` 的 `Live` 集合加上目標鍵；`appearance/live_kind.rs` 加讀法；`LiveFace::pick`／`WearLiveKind` 加「換上」。做不到的回 false，不用另寫退路。
- 頁面不重建：種類那一列的名稱與小圖自己更新（`MakeKindRow`）。換一款就重建整頁要 200～500 ms，兩幀內就看不到了。
- 繪圖的平行迴圈只能放在 `live_face.rs` 的 `step` 裡，裡面不可以拿鎖；整次繪圖放進 rayon 池會死結。
- 繪圖超過 5 秒沒回來：寫警報、存檔、重開卡（`ok.LiveFace.Hold 2` 演練）。

## 量測與測試

- 換外觀：`Tools\lua\lua.exe Tools\tests\reader_looks_smoke.lua`（種類、預設、頭型、雙齒、前景、複製左右眼；最後完整重開，臉與身體的每張貼圖、每個材質數值都要一樣）。`--reverse` 用 `ok.Looks 0`，「沒有載入」必須失敗。
- 臉部頁面的每個控件：`Tools\lua\lua.exe Tools\tests\reader_face_controls.lua --sets classic,kk,kks`。用真的滑鼠逐個點、逐個拖，從 log 判斷有沒有載入，寫成一張表；滑桿拖了數值沒動算失敗（滑鼠沒碰到）。`--reverse` 用 `ok.Looks 0`，必須抓到載入。控件的位置與滑桿數值來自 `ok.ReaderScreen places [篩選]`。
- 換外觀、換頭、眉色染頭髮的 Rust 比對：`cargo test --release --lib looks:: -- --include-ignored`（`OK_LIVE_CARDS`、`OK_TEST_GAME_ROOT`、`OK_BASE_LIBRARY`；`OK_LOOKS_PACK=1` 從卡內資源包開）。反面：`OK_LOOKS_REVERSE=1`。染頭髮的比對要用頭髮沒被 Material Editor 蓋色的卡，否則什麼都不會變。

- 材質頁：`reader_face_controls.lua --sets kk --material body,face --game <遊戲目錄>`；換混合方式：`reader_looks_smoke.lua --only blend --game <遊戲目錄>`；Rust 比對 `material_settings_are_the_card_opened_with_them`（`OK_NO_BODY_COVER=1` 才測得到身體的混合方式）。遊戲目錄要有 BepInEx，否則認不出原版著色器的屬性，頁面會列出所有模組屬性的總和。
- OK 卡與安裝目錄的身體不同時（`klara.png`），全套要加 `--from-work`：先改一項、完整重開一次再開始，否則比到的是兩邊來源的差別。
- 連續改數值：`reader_looks_smoke.lua --only values --ui kk|kks [--low]`（臉與身體能改的數值一口氣全改：兩幀內看到、換外觀不必更正、完整重開差 0）。反面加 `--reverse`（`ok.LiveBody.Hold 1`）。`reader_face_controls.lua --material` 的表也寫明每一項幾幀、有沒有被更正；身體頁很長，用 `--half 1`、`--half 2` 分兩次。
- 複製、取消、再複製身體的材質層：`reader_looks_smoke.lua --only copy`；Rust 同上，`OK_LOOKS_ONLY=cf_m_body`，`OK_LOOKS_PACK=1` 從 OK 卡自己的資源包開始。
- 低記憶體：兩支腳本都可加 `--low`（`-OKLowMemory`）。
- 視窗最小化時介面不 Tick，換外觀不會換上；`ok.ReaderScreen places` 的 `looks=1 (… last tick N s ago)` 看得出來。

- 整套守門：`Tools\lua\lua.exe Tools\tests\reader_live_edit_smoke.lua`（自己開讀卡器、量完關掉；先領 slot）。`--reverse` 是反面，`--fps 0` 不限幀。
- 畫面訊號：`OK live face shown: edit=… asked_frame=… shown_frame=… frames=…`。`shown_frame` 是像素上傳之後真正開始繪製的那個畫面的幀號，由 view extension 在繪製執行緒記下。
- 和重新開卡比對：`cargo test --release --lib a_live_edit_is_the_card_opened_again -- --ignored`（`OK_LIVE_CARDS`＝卡片清單檔、`OK_TEST_GAME_ROOT`）。反面：`OK_LIVE_REVERSE=1` 時每張卡都必須比出差異。
- 換款式：`Tools\lua\lua.exe Tools\tests\reader_live_pick_smoke.lua`（第一次點的時間、讀過的 2 幀內、重開後每張貼圖的尺寸／取樣／三層 mip 像素相同；`--reverse` 是反面）。資料層：`cargo test --release --lib a_live_pick_is_the_card_opened_again -- --ignored`（同樣兩個環境變數，`OK_LIVE_EACH` 每類取幾款、`OK_LIVE_TARGETS` 只跑哪些）。
- 真實滑鼠：`Tools\lua\lua.exe Tools\tests\reader_kind_clicks.lua [--sets kk,kks,classic]`（逐頁、逐類用滑鼠點款式，含「なし」、隨機、重置類型；沒有重新載入、沒有讀條）。座標來自 `ok.ReaderScreen where <文字>`。`--head` 另外換頭型，`--reverse` 是反面（`ok.Looks 0`，換頭必須載入）。
- 剛開好卡就點：`Tools\lua\lua.exe Tools\tests\reader_live_pick_early_smoke.lua`（把最終材質按在佇列裡，點款式、拖材質數值，放行後和重開的卡比；`--reverse` 是反面）。身體的同類守門是 `reader_live_early_smoke.lua`。
- 反面開關：`ok.LiveFace.Hold 1` 收下改動但不畫，「兩幀內看得到」的檢查必須失敗。

### 逐控件結果（2026-12-23，真實滑鼠，`C050.png`）

| 介面 | 頁 | 即時 | 換外觀 | 不改她的控件 | 未測（檔案視窗） | 重新載入 |
|---|---:|---:|---:|---:|---:|---:|
| kks | 18 | 456 | 202 | 410 | 3 | 0 |
| classic | 12 | 137 | 57 | 319 | 0 | 0 |
| kk | 18 | 460 | 117 | 327 | 2 | 0 |

換外觀從點下到畫面更新：中位 0.63 秒、九成在 0.85 秒內、最久 2.0 秒；格子當下就標記。眉色染頭髮約 1.6 秒。換頭裝上的那一幀約 0.13 秒，會看到一下停頓。同樣的格子每種控件只點三格，不是每個項目都點。
