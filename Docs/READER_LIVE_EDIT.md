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
- 重設：當幀回到「卡片沒有這條記錄時」的值，也就是頁面上次列出它時的值，欄位的 `saved` 為 false 才算（`NoteMaterialBase`；記錄的值可以剛好等於原值，不能用相等來判斷）。記錄是卡片自帶的，用下一條那份底稿；不能拿記錄裡的 `ValueOriginal` 頂替，那是製作者當時的值（`C050` 的 `SpecularPower` 記著 0.458，這裡開卡是 0.094）。
- **沒有記錄的她**（`KKPreviewPlainLooks.cpp`）：打開材質頁後，背景把卡片裡她自己的 Material Editor 記錄全部拿掉，讀一次外觀（約 1.4 秒），記下她每個材質的數值與貼圖，不換上去。之後重設一列、清除一張貼圖，就是把那一個值換回來，當幀到位。log：`OK plain looks: ready` 或 `none (原因)`。
  - 透明遮罩（`_AlphaMask`、`_alpha_a`、`_alpha_b`、`_Alpha`）的記錄留著不拿掉：拿掉後臉的混合方式會變（`C050`），整份就比不了。這幾列的重設等外觀讀好才變。
  - 多留的貼圖有上限：低記憶體 48 MB，平常 256 MB；超過的不留，那幾張等外觀。
  - 換膚色、換款式、換著色程式、複製材質層之後，底稿作廢，閒下來再做一次。還沒做好就按，走原來的背景路。
- 正在寫的、寫好但外觀還沒換上的改動記在 `MaterialWriting`，較早的外觀換上時再蓋回去，畫面不會跳回舊值。
- 排隊的改動一次寫進一張卡（`material_ui_apply` 的 `changes`），其中一項寫不進去不影響其他項。寫卡失敗時，畫面退回卡片的樣子。
- 名字有 `Shadow` 的參數，換外觀不帶過去（由場景掌管），`moved:` 看不到它們，要靠完整重開比對。身體的 `_AlphaMask`、`_alpha_a`、`_alpha_b` 也不帶（由衣服與穿脫掌管）；臉、眉、睫毛的照帶。`_MainTex_ST` 只有虹膜另外處理：卡片的值當底，視線再從它算一次。
  - 2026-12-24 以前這幾項一律不帶：臉的 `_AlphaMask` 指派後、主貼圖的偏移／縮放套用後，都要重開才看得到。比對（`ReadLiveFace`）當時也略過 `_MainTex_ST`，所以沒有發現；現在會比。
- 渲染設定（`SetLiveRenderer`）：顯示、只投影、重算法線、畫面外更新都是元件或形變層的事，當幀改。接收陰影對皮膚沒有作用。開卡時就帶著重算法線的部件，網格是照它做的，關掉要等外觀。
  - 臉與身體的「關掉顯示」「只投影」以前完整開卡也沒讀（衣服、頭髮、配件有），2026-12-23 補上。原作（`KKS_MaterialEditor` 3.4.3）直接寫 `renderer.enabled`，只碰 `BodyParts` 名單。280 個卡片檔裡 20 個受影響，都是卡片自己關的（鼻線、眼線、眼白、牙齒、舌頭；自訂頭有自己的），沒有「只投影」。掃描：`parts_the_cards_put_away`。
- 關鍵字：沒有東西照它畫的，只存卡，不重讀外觀（`OKKeywordsUnseen`；log `in the card only`）。查過編譯變體：原作 `Koikano/main_skin`、`Shader Forge/main_skin`、`toon_eyew_lod0`，xukmi `SkinPlus`、`SkinPlusTess`、`EyePlus`、`EyeWPlus`、`MainAlphaPlus`，KKUSSalpha 都沒有對應的變體。`Koikano/main_eye`、`Koikano/main_eyew` 不在查過的兩個資源包裡，沒查到。
  - KKUTS 有兩種變體沒移植：`EMISSIVE_ANIMATION`（會動的自發光）與 `OUTLINE_POS`（沿位置描邊）。找不到用它的卡：280 張完整開過第 0 套，24 張有 KKUTS 材質，沒有一張開著；遊戲 `chara`、`coordinate` 約一萬個檔只看卡片記錄，也沒有。所以不移植；掃描：`cards_drawn_with_the_other_kkuts_variants`（`OK_OPEN=1` 連模組材質自帶的一起看）。
- 指派 `MainTex`（材質頁與「材質貼圖」頁）：解碼完就先換上，外觀照舊在背景讀，以它為準（`SetLivePicture`，log `OK live picture:`）。解碼在工作緒，做法與開卡同一支（`OKPrepareRuntimeTexture`，邊長最多 1024），所以和背景讀好的逐像素相同。實測（`C050`，身體）：64 px 1 幀、1024 px 2 幀（解碼 10 ms）、2048 px 4 幀（解碼 30 ms）；再大的圖更久，因為解碼本身就超過兩幀。虹膜的圖要另外合成，仍等外觀。
  - 只等外觀的話是 0.9～1.4 秒，其中 0.8～0.9 秒是把卡片重開一次外觀，解碼 0.02 秒，換上 0.01～0.03 秒。
- 指派其他貼圖（法線、遮罩、疊加圖等）、渲染佇列、著色程式、混合方式、複製材質層：背景讀好再換上，約 0.9 秒，畫面不停。這些圖開卡時要翻轉、換格式或合成，直接放上去會和重開不同。
- 身體的 `liquidmask`：卡片存得進去，開卡不讀，畫面沒有變化。它只決定 H 場景液體顯示的範圍，平常看不到，所以不補。掃過 280 個卡片檔：5 個寫了它，只有兩個角色（身體 3 個檔、臉 2 個檔）。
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
- 第一次點某一款要讀它的貼圖，在背景讀，畫面不停、沒有讀條；讀過的留在程序裡（共用資源，不是某張卡的快取，上限 192 MB，低記憶體 48 MB）。連點只算最後一下。
- KK 卡用 KK1 基礎庫的列表與貼圖讀，和它開卡時一樣：兩個遊戲同名的貼圖像素不同（下眼線差過 7 個像素）。
- 存檔：`properties_apply` 的 `picks`（`{target, item}`）先寫，`edits` 後寫。選了位置預設，那一層先前沒存的四個數字作廢，之後再拖的才算。
- 範圍（續，2026-12-23 下午）：鼻子、眼白、瞳孔與漸層（左右眼分開或一起）、上下高光；皮膚與眼睛的疊加圖（KSOX 1～4、7～10，5／6 是「兩眼」的捷徑）；左右眼複製；雙齒。
- 眼睛的圖由零件重組（`IrisPicture`：原圖、漸層、底下與上面的疊加圖），換哪一樣就只換那一樣；高光是材質的 `_overtex1`／`_overtex2`，直接換貼圖。
- **Material Editor 蓋著的部位**：選款式時原作會把蓋著的貼圖清掉，露出底下的東西。底下是什麼由 `LiveFace::read_bare` 在背景另開一次外觀得知（同一張工作卡，去掉臉上會被清掉的那幾張貼圖，約 0.4～1.2 秒）。進到有臉部款式的頁面就先讀；沒讀完就點，那一下等它，畫面不停。`uncover` 只露出這一類會清掉的那幾樣（`clears`，與 `clear_material_conflicts_value` 同一張表）。
- 拿掉那些貼圖後整個不存在的部件（眼線來自卡片那個目錄沒有的模組，陰影只因為 Material Editor 有貼圖才在）：只有會動到它的款式走「換外觀」，其餘照樣即時。2026-12-23 前是整張臉都讀失敗。
- Material Editor 平移或縮放過的貼圖（`LiveFace::placed`，不論有沒有換貼圖，例如 C003 的鼻線）：選款式時那一列會被清掉，第一次走「換外觀」，之後即時。
- 左右眼複製：畫面上直接抄，存檔用原本的 `eye_copy` 動作，前面還沒存的顏色與款式先寫、再抄；還沒寫完又點眼睛的款式，等寫完再換，次序不會反。
- 接不住的改走「換外觀」（約 0.6 秒，不重新載入模型、不讀條）：①那一列沒有貼圖可讀、材質沒有那個貼圖參數。②卡片從另一個遊戲目錄開、那個目錄沒有這個模組（見下）。
- **臉部細節**（`face_detail`，類別 400；2026-12-23 起開卡與即時都有）：原作 `ChaControl.ChangeSettingFaceDetail` 把清單的 `LineMask`、`NormallMapDetail` 放到臉的 `_LineMask`、`_NormalMapDetail`，沒有就清掉。`extract.rs` 照做，`What::Detail` 即時換同樣兩格；Material Editor 自己的 `_LineMask` 優先。實測原作（CharaStudio，6 張卡、有／無各拍一次）：紅色是畫上去的線（`KK_382912` 眼下的短線，738 像素）；藍色（下巴的陰影）在正面光、光轉 70 度都幾乎看不出（最多 94 像素）。所以選多數款式看不出變化是正常的。
- 舊 OK 卡沒錄到這個答案：`okstrict::late` 範圍裡的問題不算缺口，卡照常打開、沒有細節；有遊戲時讀遊戲的，新轉的卡會錄進去。以後開卡新增「只是加東西」的問題都用它。
- **鼻線換到另一種透明度**：`Shader Forge/main_alpha` 依貼圖分「全不透明」「有不透明的地方」「都半透明」。只有第一種用另一個父材質（`M_ForgeAlphaMasked*`），後兩種差在深度層，而頭部的 `_Flat` 父材質沒有深度層。所以後兩種之間換款式不必動材質；之前一律拒絕，是白拒絕的。`LiveFace::pick` 用開卡同一支 `native_alpha_verdict` 算新圖屬於哪種，變了就回報 bit 16，`AKKPreviewActor::LiveAlphaFits` 看現在的材質還對不對。清單裡 85 款鼻線沒有一款是全不透明的；真有模組做出來，走換外觀。
- **弄暗、改色、加標記的眼睛**：`FEyesOfTheCard` 先把眼睛材質放回卡片的樣子，照常畫，再用 `SetEyeDull` 從新的眼睛做一次，都在同一幀。新瞳孔的像素由 `OKGiveIrisPixels` 直接交過去，不從 GPU 讀回（讀回要停兩次 render thread）。
- **另一個遊戲目錄**：清單是設定的那個目錄的，卡片可以從別的目錄開。`live_kind.rs` 的 `where_opened` 在卡片那個目錄找同一個模組（GUID、類別、id 都相同），讀**那裡的檔案**，因為重新開卡讀的就是它。那個目錄沒有這個模組、或沒有它的索引時不硬做：重新開卡會顯示什麼只有開卡知道（通常是沒有這個部件），走換外觀。
- **很大的眉眼貼圖**（2026-12-24）：自己的貼圖邊長超過 1024、顏色又染在貼圖裡時（C003 的眼線陰影是 4096×4096），拖動中先換上縮小的那份（`Pixels::small`），停手 0.15 秒後在背景畫原尺寸再換回。`LiveFaceBusy` 要等原尺寸換好才算完，所以重開比對仍是逐像素。被 KSOX 疊加圖取代的線不走這條。
- **一頁先讀好**：列出一頁款式（最多 32 個）後，`WarmPageOfKinds` 在背景一個一個讀，第一次點也在 2 幀內。換頁、換類別就停；有人點了就先讓點的那一個。讀過的總量上限 `ok_live_kind_budget`：平常 192 MB，低記憶體 48 MB（那時也不先解碼）；一頁最多用掉六成。log：`OK live kinds ready: target=… N of M`。
- 眉毛、上眼線的疊加圖（KSOX 20、30）：開卡與即時都畫（2026-12-23 起，之前存得進卡、開卡不畫）。原作的做法是**取代**清單的貼圖：在透明畫布上畫疊加圖，畫布大小照原貼圖（沒有就 512）再依 `Texture size limit` 放大，之後才上色；30 只換上眼線本體，不含陰影，下眼線沒有這一種。Material Editor 蓋著時看不到，和原作的先後一樣。程式是 `clothes_texture.rs` 的 `ksox_line_kind`／`ksox_line_picture`，即時那邊是 `LiveFace` 的 `Cover`。清單那一款沒有貼圖時，放上或拿掉走換外觀。
- **工作卡帶著 OK 卡的設定**：OK 卡剝成工作卡時（`oklib::working_card`），把它包裡錄的設定（陰影、UncensorSelector、KSOX）寫進 `okSt`；沒錄的不寫，開卡時就用 OK 卡會用的預設，不讀遊戲目錄。KKS_Colliders 也同樣不看遊戲目錄。之後新增「讀遊戲目錄設定」的地方，一律問 `gamefs::settings_installation()`，不要問 `fallback_installation()`。從沒當過 OK 卡的原作卡不受影響。
- `ApplyAppearanceItem` 的順序：先 `TryLivePick`，它回 false（或讀完才發現換不上）就往下走 `ShowEditedLooks`。前一款還在換外觀時，後面點的也併進換外觀，不搶著畫。整張卡重新載入是最後一步，只在換外觀也做不到時。身體的種類（`PickLiveBody`，[READER_LIVE_EDIT_BODY.md](READER_LIVE_EDIT_BODY.md)）與疊加圖（`TryLiveOverlays`）同一個順序。
- 換外觀換到身體時，身體的即時資料一起換成新的（`live_body::go_on_from`），之後拖滑桿從新的樣子接著畫。
- 接身體的種類：`TryLivePick` 的 `Live` 集合加上目標鍵；`appearance/live_kind.rs` 加讀法；`LiveFace::pick`／`WearLiveKind` 加「換上」。做不到的回 false，不用另寫退路。
- 頁面不重建：種類那一列的名稱與小圖自己更新（`MakeKindRow`）。換一款就重建整頁要 200～500 ms，兩幀內就看不到了。頁面的 `Signature` 裡也不可以放「選了哪一款」，那等於每點一次就重建（眼睛頁曾經如此，2026-12-23）。
- 繪圖的平行迴圈只能放在 `live_face.rs` 的 `step` 裡，裡面不可以拿鎖；整次繪圖放進 rayon 池會死結。
- 繪圖超過 5 秒沒回來：寫警報、存檔、重開卡（`ok.LiveFace.Hold 2` 演練）。

## 量測與測試

- 換外觀：`Tools\lua\lua.exe Tools\tests\reader_looks_smoke.lua`（種類、預設、頭型、雙齒、前景、複製左右眼；最後完整重開，臉與身體的每張貼圖、每個材質數值都要一樣）。`--reverse` 用 `ok.Looks 0`，「沒有載入」必須失敗。
- 臉部頁面的每個控件：`Tools\lua\lua.exe Tools\tests\reader_face_controls.lua --sets classic,kk,kks`。用真的滑鼠逐個點、逐個拖，從 log 判斷有沒有載入，寫成一張表；滑桿拖了數值沒動算失敗（滑鼠沒碰到）。`--reverse` 用 `ok.Looks 0`，必須抓到載入。控件的位置與滑桿數值來自 `ok.ReaderScreen places [篩選]`。
- 換外觀、換頭、眉色染頭髮的 Rust 比對：`cargo test --release --lib looks:: -- --include-ignored`（`OK_LIVE_CARDS`、`OK_TEST_GAME_ROOT`、`OK_BASE_LIBRARY`；`OK_LOOKS_PACK=1` 從卡內資源包開）。反面：`OK_LOOKS_REVERSE=1`。染頭髮的比對要用頭髮沒被 Material Editor 蓋色的卡，否則什麼都不會變。

- 材質頁：`reader_face_controls.lua --sets kk --material body,face --game <遊戲目錄>`；換混合方式：`reader_looks_smoke.lua --only blend --game <遊戲目錄>`；Rust 比對 `material_settings_are_the_card_opened_with_them`（`OK_NO_BODY_COVER=1` 才測得到身體的混合方式）。遊戲目錄要有 BepInEx，否則認不出原版著色器的屬性，頁面會列出所有模組屬性的總和。
- 指派貼圖：`Tools\lua\lua.exe Tools\tests\reader_assigned_pictures.lua`（不開檔案視窗：有沒有載入、幾幀換上、先換上的和背景讀好的是否逐像素相同、完整重開差 0）。`--page --ui classic|swiss` 用滑鼠走「材質貼圖」頁上臉與身體的每一張：指派、偏移／縮放、清除。反面 `--reverse`。
  - `-FORCELOGFLUSH` 時 log 每行約 14 ms，開一次外觀的幾百行會讓 log 落後約四秒：時間戳不能拿來算耗時，要看行內的 `total=`；腳本也不能因為遊戲說閒著就當作沒有那一行。
- OK 卡與安裝目錄的身體不同時（`klara.png`），全套要加 `--from-work`：先改一項、完整重開一次再開始，否則比到的是兩邊來源的差別。
- 連續改數值：`reader_looks_smoke.lua --only values --ui kk|kks [--low]`（臉與身體能改的數值一口氣全改：兩幀內看到、換外觀不必更正、完整重開差 0）。反面加 `--reverse`（`ok.LiveBody.Hold 1`）。`reader_face_controls.lua --material` 的表也寫明每一項幾幀、有沒有被更正；身體頁很長，用 `--half 1`、`--half 2` 分兩次。
- 複製、取消、再複製身體的材質層：`reader_looks_smoke.lua --only copy`；Rust 同上，`OK_LOOKS_ONLY=cf_m_body`，`OK_LOOKS_PACK=1` 從 OK 卡自己的資源包開始。
- 低記憶體：兩支腳本都可加 `--low`（`-OKLowMemory`）。
- 視窗最小化時介面不 Tick，換外觀不會換上；`ok.ReaderScreen places` 的 `looks=1 (… last tick N s ago)` 看得出來。

- 整套守門：`Tools\lua\lua.exe Tools\tests\reader_live_edit_smoke.lua`（自己開讀卡器、量完關掉；先領 slot）。`--reverse` 是反面，`--fps 0` 不限幀。
- 畫面訊號：`OK live face shown: edit=… asked_frame=… shown_frame=… frames=…`。`shown_frame` 是像素上傳之後真正開始繪製的那個畫面的幀號，由 view extension 在繪製執行緒記下。
- 和重新開卡比對：`cargo test --release --lib a_live_edit_is_the_card_opened_again -- --ignored`（`OK_LIVE_CARDS`＝卡片清單檔、`OK_TEST_GAME_ROOT`）。反面：`OK_LIVE_REVERSE=1` 時每張卡都必須比出差異。
- 換款式：`Tools\lua\lua.exe Tools\tests\reader_live_pick_smoke.lua`（第一次點的時間、讀過的 2 幀內、疊加圖、左右眼複製、雙齒、重開後每張貼圖的尺寸／取樣／三層 mip 像素相同，頭與身體的每張圖與每個數值也相同；`--only` 只跑哪些，`--overlay` 疊加圖用哪一張；`--eyes "<縮放> <藏高光> <色相> <飽和> <亮度> [<標記>]"` 用弄暗、改色、加標記的眼睛跑同一套；`--reverse` 是反面）。另一個遊戲目錄：`a_mod_kind_of_another_game_folder_is_the_card_opened_there`。資料層：`cargo test --release --lib a_live_pick_is_the_card_opened_again -- --ignored`（同樣兩個環境變數，`OK_LIVE_EACH` 每類取幾款、`OK_LIVE_TARGETS` 只跑哪些）；疊加圖與左右眼複製是 `eye_layers_and_copies_are_the_card_opened_again`（多一個 `OK_LIVE_PNG`）。兩支的反面都是 `OK_LIVE_REVERSE=1`。
- 真實滑鼠：`Tools\lua\lua.exe Tools\tests\reader_kind_clicks.lua [--sets kk,kks,classic]`（逐頁、逐類用滑鼠點款式，含「なし」、隨機、重置類型；沒有重新載入、沒有讀條、那一頁先讀好、第一次點也在 2 幀內）。座標來自 `ok.ReaderScreen where <文字>`。`--head` 另外換頭型，`--reverse` 是反面（`ok.Looks 0`，換頭必須載入）。
- 剛開好卡就點：`Tools\lua\lua.exe Tools\tests\reader_live_pick_early_smoke.lua`（把最終材質按在佇列裡，點款式、拖材質數值，放行後和重開的卡比；`--reverse` 是反面）。身體的同類守門是 `reader_live_early_smoke.lua`。
- 反面開關：`ok.LiveFace.Hold 1` 收下改動但不畫，「兩幀內看得到」的檢查必須失敗。

### 材質頁逐控件結果（2026-12-24，遊戲內滑鼠、不開窗，`C050.png`）

| 介面 | 頁 | 控件 | 重新載入 |
|---|---|---:|---:|
| kk | 臉後半 | 275 | 0 |
| kk | 身體 | 525 | 0 |
| kks | 臉 | 462 | 0 |
| classic | 材質貼圖（14 張 × 3） | 42 | 0 |
| swiss | 材質貼圖（14 張 × 3） | 42 | 0 |

classic 與 swiss 沒有 Material Editor 頁，只有「材質貼圖」頁；`reader_face_controls.lua --material` 在它們身上掃到 0 個控件，那不是通過。kk 身體的兩個「指派」會開檔案視窗，由 `reader_assigned_pictures.lua` 代測。

### 逐控件結果（2026-12-23，真實滑鼠，`C050.png`）

| 介面 | 頁 | 即時 | 換外觀 | 不改她的控件 | 未測（檔案視窗） | 重新載入 |
|---|---:|---:|---:|---:|---:|---:|
| kks | 18 | 456 | 202 | 410 | 3 | 0 |
| classic | 12 | 137 | 57 | 319 | 0 | 0 |
| kk | 18 | 460 | 117 | 327 | 2 | 0 |

三組合併之後（同一天，`C050.png`；材質頁的那些列這次才掃到，所以總數不能和上表直接比）：

| 介面 | 控件 | 重新載入 | 走換外觀的款式（合併前 → 後） | 其餘走換外觀的 |
|---|---:|---:|---:|---|
| kk | 1042 | 0 | 112 → 16 | 材質編輯 143、疊加圖 16、雙齒 1、左右眼複製 1 |
| kks | 992 | 0 | 194 → 10 | 材質編輯 90、疊加圖 14、左右眼複製 2、雙齒 1 |

（這張表是當天下午鼻子、眼睛與眼睛疊加圖改成即時之前的。之後款式、疊加圖、左右眼複製與雙齒都走即時，剩下的見上面「接不住的」；材質編輯每一項仍要重開外觀才知道畫法。）

換外觀從點下到畫面更新：中位 0.63 秒、九成在 0.85 秒內、最久 2.0 秒；格子當下就標記。眉色染頭髮約 1.6 秒。換頭裝上的那一幀約 0.13 秒，會看到一下停頓。同樣的格子每種控件只點三格，不是每個項目都點。
