# 配種：兩張角色卡生出孩子（2026-11-22）

讀卡器 › 人物卡 › 人物卡總欄 › **配種**。選兩張卡當母親與父親，按「配種」就生出一個孩子：一張新的角色卡，生出來直接打開顯示，並拍一張她自己的照片當卡片圖。同一對父母每按一次都是不同的孩子。

## 使用

1. 在配種頁下方的卡片牆點一張卡，按「設為母親」；再點另一張，按「設為父親」（「對調」交換兩人）。卡片牆上方的搜尋框可以用萬用字元找卡。
2. 按「配種」。OK 卡要重新封裝，約半分鐘；狀態列顯示進度。
3. 孩子存在 `UserData/okbreed/<母親檔名>×<父親檔名>_<種子>.png`，自動選中並載入 3D，顯示後拍正面照片換掉卡片圖，卡片牆跟著更新。
4. 孩子本身也是角色卡，可以再拿去當父母（第幾代記在卡裡）。

MCP（`reader_call`）：`{"action":"action","command":"breed_parent","role":"mother"|"father","path":"<可省略，省略用目前選的卡>"}`、`{"action":"action","command":"breed","seed":<可省略>}`，結果寫在 log（`MCP breed ok: <孩子的卡>`、`OK breed seed ...`）。畫面上的按鈕：`ok.ReaderScreen press 設為母親`／`設為父親`／`配種`。

命令列：`ok-extract.exe <遊戲或 X:/NoGame> --oklib breed <母親卡> <父親卡> <種子> <輸出卡>`（OK 卡要設 `OK_BASE_LIBRARY`），和讀卡器同一段程式（`breed::file::breed_into`）。

## 遺傳規則（`Tools/ok-extract/src/breed.rs`）

孩子以其中一位父母的卡為底（隨機），沿用那位的服裝（上衣、下衣、內衣另外混搭，見下表）、飾品、卡片資料與外掛資料；身體、臉、頭髮（卡片的 `Custom` 區塊：face、body、hair 三段）逐項混合：

| 基因 | 遺傳 |
|---|---|
| 臉 52 項、身體 44 項滑桿（`shapeValueFace`／`shapeValueBody`） | 每一項各自在兩人之間取一個點（10%～90%）；6% 機率突變，可以略超出兩人（最多超出 0.2，限制在 -1～2） |
| 其他數值（光澤、胸部柔軟度等） | 兩人之間 25%～75% |
| 顏色（四個浮點數：膚色、髮色、瞳色等） | 整個顏色一起混合；5% 機率小幅偏色。頭髮的顏色用 HSV 混（色相走較短的那一邊，一方接近灰色時用另一方的色相；飽和度、亮度直接內插）：RGB 取中間會變灰變暗，一代代混下去愈來愈黑（使用者 2026-11-22） |
| 模型編號（頭、眼睛、眉毛、鼻、嘴、膚質…） | 來自其中一人；頭與臉部膚質一起，左右眼一起 |
| 髮型 | 四個部位（後、前、側、附加）一起來自其中一人，髮色仍然混合 |
| 衣服（2026-11-22 起） | 每套服裝以當底那位的為主；**上衣**（含水手服／外套子部件）、**下衣**、**內衣**（胸罩＋內褲一起）各自抽一次，抽到另一位就在每一套都換成另一位那套的那件（顏色、花樣跟著件走）。另一位那套沒穿那件就不換（不會換成光著）。混完下身沒穿（使用者：「下體沒穿幫我補上裙子」）：那套有上衣沒下衣，就補上衣那位在那套穿的下衣，她沒穿就補另一位那套的（多半是裙子；Sideloader 對照與 Material Editor 列跟著件走，`okDn` 的 `bottom_added` 記哪幾套，`cover_bare_outfits`）。兩人那套都沒穿下衣才照原樣（雷電的兔女郎上衣前面是開的，原本「她自己就這樣穿」的例外讓孩子只穿內褲）。不用遊戲本身的裙子：兩人都沒穿過的衣服，封裝時的嚴格開卡要問兩人資料裡都沒有的問題（プリーツスカートA 的 `skel:bone_implants`），那套就退回當底那位的整套，裙子等於沒補。手套、褲襪、襪子、鞋子、飾品、妝仍是當底那位的。那件衣服的 Sideloader 對照（`outfitN.ChaFileClothes.ClothesTop…`）與 Material Editor 列（服裝、第幾套、第幾件）跟著件走 |
| 頭髮（2026-11-22 起，讀卡器配種） | HairDeck 從父母兩人的正臉照混合生成：父親佔 40%～60%（依種子），見下方「頭髮：父母混合生成」。生成失敗（找不到 `ok-hairdeck.exe`、權重、臉照）時照舊：跟著髮型，髮型來自的那位有 HairDeck 頭髮（`okHk`）就帶上，每片頭髮的顏色依孩子混出來的髮色平移 |
| 名字 | 姓來自當底的那位；名是一人名字的前半加另一人的後半（刻晴＋雷電 → 刻電） |
| 其他角色參數（個性、聲音高低…） | 數值混合，選項來自其中一人 |

- 用到 mod 部件時，孩子的臉／身體／頭髮 Sideloader 對照（一筆只在數值等於它的 `Slot` 時生效）只留「她的值來自那位、且值等於 `Slot`」的那筆；兩人值相同時用當底那位的。原本兩人的對照全帶上，一位父母沒在用的 mod 對照剛好等於另一位的原作編號時，孩子就戴上沒人戴過的 mod 部件（第二代的眼睛高光 cat 410 1919，封裝時開不了卡）。頭髮的 Material Editor 設定跟著頭髮那一方。
- ABMX 骨骼**數值混合**、膚色疊加（KSOX）**按層分組跟一方**（2026-11-28，見下方「ABMX 與膚色疊加」）。UncensorSelector、Pushup、HairAccessoryCustomizer 等其餘外掛資料仍是當底那位的。
- 混搭的那套服裝封裝時開不了（上衣、下衣來自不同父母，要一張兩人的卡都沒問過的身體遮罩：`texture_payload … bodymask`），那一套改回當底那位的整套再封（`okDn` 的 `clothes_not_mixed` 記哪幾套）；和缺目錄項目的基因同一個重試迴圈，最多 7 次。
- 衣服混搭的抽籤排在所有基因之後：同一對父母、同一個種子，臉、身體、頭髮和加入混搭前一樣。KoiClothesOverlay（KCOX）的衣服疊圖**跟著件走**（2026-11-28）：疊圖是畫在**槽**上不是畫在件上，所以哪個槽的件換成另一方的，那個槽的疊圖與遮罩就一起換成另一方的，對方那個槽沒畫就是沒有。每組基因管哪些槽寫在 `CLOTHES_GENES` 的最後一欄（上衣帶 `ct_clothesTop`、`ct_top_parts_A/B/C` 與 `BodyMask`／`BraMask`／`InnerMask` 三個遮罩，下衣帶 `ct_clothesBot`，內衣帶 `ct_bra`／`ct_shorts`），分組和服裝店那邊的 `overlays_off` 一致。
- 卡片多一個 `okDn` chunk（JSON）：父母的身分、名字、檔名、第幾代、種子、當底的是誰、每組基因來自誰。孩子有自己的 `okId`（由父母身分與種子算出），KKS 卡的 `About.dataID` 也換成她自己的。
- 同一對父母、同一個種子永遠生出同一個孩子。

### 頭髮：父母混合生成（2026-11-22）

使用者：「第一代都不是 HairDeck，兩邊的頭髮 40～60% 混合一下用 HairDeck 生成」。讀卡器配種（`OKGalleryBreed.cpp`）：

1. 父母的正臉照：`Saved/OKBreed/faces/<卡片路徑的 MD5>.png`，比卡片新就直接用（使用者：「已經拍過的角色復用就好，不要重複一直拍照」）；沒有或卡片改過才打開她拍一張（`OKCardPreviewCapture::BeginHairReference`：正面、以臉部網格為中心、寬 1.5 個臉部網格寬，768×1024）。孩子生出、拍完卡片圖後也拍她的臉，她當父母時就不用再拍。
2. 臉照裡不是頭髮的飾品不拍（兔耳、帽子、髮夾）：使用者「不應該把兔耳飾品當頭髮」，HairDeck 會把頭上的東西都當頭髮生成。用頭髮 shader（`main_hair`）、網格／renderer 名稱有 hair、kami，或類別 121 的飾品槽算頭髮，整槽留著（雷電的長髮同一網格還有一層 main_item）；其他飾品藏起來（`portable::hairdeck::non_hair_accessory_parts`，`ok_session_non_hair_accessories`）。不看掛點：雷電的兔耳掛在頭髮掛點、長髮掛在頭上。
3. 配出孩子後，`ok-hairdeck generate --image <母親臉> --mix <父親臉> --mix-weight <父親比例> --box 0,143,768,911 --mix-box 0,143,768,911 --seed <種子>`：兩張圖各過 DINOv3，頭髮模型與顏色模型的條件逐 token 線性混合後取樣一次（結果在 `Saved/OKBreed/hair/<孩子檔名>/`）。父親比例 = 0.4 + 0.2 ×（種子雜湊），同種子同結果。
4. 生成的頭髮存進孩子卡（`okHk`，`FOkSession::CardHairDeck`），選項記 `mix`（母親、父親檔名、`father_share`）。基準髮色存生成頭髮的平均色（不是卡片髮色），開卡時每片頭髮整體平移到卡片的髮色（HSV 混出來的），頭髮顏色跟著遺傳走。log：`OK breed seed … HairDeck hair mixed from both (father 48%)`。

所以第一代父母用原卡（沒有 HairDeck 頭髮），孩子起每一代都是 HairDeck 頭髮。

## OK 卡

父母任一方是 OK 卡，孩子就做成 OK 卡（不是的那位先從遊戲的 zipmod 做成 OK 卡）：兩人的卡內資源包（`okLc`）與開卡問答（`okLt`）合併，封裝後重做 digest，和服裝卡穿到 OK 卡上是同一套流程（[OK_CLOTHES_CARD.md](OK_CLOTHES_CARD.md)）。孩子的組合會問到父母都沒問過的問題（例如另一方的眼睛高光），封裝時從共用資源補錄答案，父母的答案優先（`oklib::seal_card_adding_answers`）。

### 子卡依賴父母（預設）

孩子的卡只放父母卡沒有的資源；開卡時才讀父母的卡，把她自己的、父母的（父母若也依賴，再往上一代）資源包與問答依序合併後開（`breed::with_parents`，`card::card_file_bytes` 讀卡時處理，所以讀卡器、街區、命令列都一樣）。

- 生出來時照常做出完整的卡，再減掉父母已有的部分（`oklib::pack_delta`、`tree_answers::delta`），只寫回差額。`okDn` 記父母的 `path`（絕對路徑）、`relative`（相對於孩子的資料夾）與 `depends`（依賴哪幾位：原本就是 OK 卡檔案的那位；從原作卡臨時做成 OK 卡的那位，她給的資源留在孩子卡裡）。
- 找父母：先照相對路徑，再照絕對路徑，再在孩子旁邊找同檔名的卡；這三個都落空就**按檔名找**（2026-11-28，見下面「父母搬走了也要開得起來」）。找不到才開不了卡，錯誤訊息寫出找過哪些地方與怎麼辦；父母卡換過內容（`okId` 不同）仍會用，log 會提醒。
- 合併結果在同一個程序裡留最近兩張，父母或孩子的檔案沒變就不重算（刻晴 × 雷電的孩子合併約 0.4 秒）。
- 大小：刻晴 × 雷電的孩子 90 MB → 24 MB（剩下的是卡片本身的資料，雷電的 Material Editor 貼圖跟著衣服那一方），惠惠 × 胡桃的孩子 35 MB → 3.9 MB。
- 父母卡要留著（搬家時連父母一起搬，資料夾相對位置不變就好）。

### 兩個髮型疊在一起（2026-11-28，F）

「飾品／頭髮跟著衣服那一方」這條待辦，先拍了才知道問題長什麼樣。**最不像的一對**：megumin（頭髮在遊戲的髮型槽裡，外加緞帶）× 雷電將軍（**整頭頭髮都是飾品**，髮型槽是空的）。四個種子正好把四種組合都抽到了：

| 種子 | 服裝（＝飾品）來自 | 髮型基因來自 | 看起來 |
|---|---|---|---|
| 11、33 | 母（megumin） | 母 | 正常 |
| 22 | 母（megumin） | 父（雷電） | 正常：雷電的髮型槽有東西，megumin 沒有會疊的飾品髮 |
| **44** | **父（雷電）** | **母（megumin）** | **壞**：頭上是 megumin 的橄欖色鮑伯頭，後面還垂一條雷電的紫色長辮 —— 兩個髮型、兩種顏色，像戴了假髮。背面一眼就看到 |

原因：髮型基因只帶**遊戲的髮型槽**，而「用飾品做的頭髮」在 Coordinate 裡，跟著基底那一位的服裝走。兩邊是不同人時，孩子兩個都戴上。

修法（`breed_whole` 的重試裡，和既有的「孩子光頭就換一邊」同一個機制）：**基底那位的頭髮如果整頭都是飾品，髮型基因就也從她來**。她的髮型槽本來就是空的，所以孩子頭上只剩那位的飾品髮 —— 正是那位的頭被做出來的樣子。

- 判斷「整頭都是飾品」用的是 `portable::hairdeck::non_hair_accessory_parts`（髮型 shader、mesh／renderer 名字裡有 hair／kami，或 髪 類飾品），**再加上「髮型槽是空的」**。量過：雷電、刻晴、胡桃、Alice 都沒有任何 `hair_*` 部件（整頭飾品）；megumin 有 `hair_b` ＋ 7 個 `hair_f`（緞帶只是飾品）。**只看「有沒有飾品髮」不夠** —— 幾乎每張卡都有緞帶，那樣會把髮型基因整個廢掉（第一版就是這樣：種子 22 也被改掉了）。
- 只問基底那位。另一位的飾品髮根本不會被繼承，所以不會疊。
- **既有卡的結果會變**：基底那位整頭飾品髮的配對（這裡四張常用卡就有三張）重新配會換髮型。和「有壓過無」一樣，這是刻意的。

驗收（`X:/NoGame`，沒有遊戲也沒有 zipmod；正／側／背三視圖都拍了，`Saved/BreedAccessory/`）：種子 44 修前 `mr_44_*.png`（鮑伯頭＋長辮）、修後 `new44_*.png`（只剩雷電那一頭，前面不變）；種子 11、22、33 修前修後的「服裝從誰、髮型從誰」一模一樣，沒有被波及。

### 打包版回歸：這兩天做的五件事，照玩家的流程在打包版 GUI 再跑一次（2026-11-28，F）

除了最早那次端到端，隱性攜帶、有壓過無、跨卡 memo、父母搬走找回、依賴卡另存都是在樹裡用 CLI 驗的。**樹裡過了不等於打包版過**（同一天的 `RESOURCES.json` 就是這樣漏掉的），所以重打一份程式包（`--program-only`，自檢含資源記錄那條與三個配種孩子），把資源用 junction 接上完整包，照玩家的流程跑一遍。

| 步驟 | 打包版 GUI 的結果 |
|---|---|
| 配種（卡片牆點卡 → 設為母親 → 設為父親 → 配種） | 畫面「母親：Jeanne　父親：re 胡桃」，進度條「配種（50 秒）」，孩子 `heroine_jeanne×heroine_hu_tao_998284888.png` 12.1 MB（**依賴卡**，完整會是 35 MB），生完自己載入 |
| 切七套服裝 | `outfit` 跟著 0..6，七套都有頭髮、沒有缺件（`Saved/BreedPkgRegress/child_o0..o6.png`） |
| 父母搬進 `parents/` 子資料夾後重開孩子（**新的行程**，沒有任何快取） | 照常開；log 兩行 `her parent ... was not where the card says; found at ...parents\heroine_hu_tao.png`，再 `opens with 2 ancestor card(s)` |
| 改暱稱後按「另存新卡（身材／名稱）」 | `OK card save made=1 ... pack=72306 depends=parents`，畫面上寫「已轉成 OK 卡，**並保持依賴父母**（她自己只放父母沒有的部分；要單獨帶走用「匯出完整卡」）」（`Saved/BreedPkgRegress/save_keeps_dependency.png`）。另存出來的卡：配父母 `OKSTRICT ok`、`opens with 2 ancestor card(s)`；父母搬到搆不著的地方 `OKSTRICT error` —— 她仍然是依賴卡 |
| 把另存出來的卡搬到找不到父母的地方開 | 開不了，畫面上就是那整段訊息（找過哪些地方、父母放回去、`OK_BREED_PARENT_DIRS`、要單獨帶走用匯出完整卡） |

**跑出來的兩個差異，都修掉了：**

1. **找回父母那兩行在打包版的 log 裡看不到。** 行為一樣（她照常開），但 `with_parents`／`find_parent` 用的是 `eprintln!`，而打包版的 log 只收得到走 `ffi_log` 的（`profile::line`）。改成 `profile::line` 後，打包版 log 就有那兩行了（上表第三列是修完重打一次包驗的）。
2. **預設畫面的「另存新檔」不是 OK 卡重做。** 它是 `OnSaveApng`（存成帶四視圖 APNG 的卡），不會走 `remake_ok_card`，所以依賴關係本來就原封不動。會走重做的是卡片列表那邊的「**另存新卡（身材／名稱）**」（`OnSave`），上表第四列就是按它。兩條都驗過，兩條都保持依賴。

跑的東西：程式包 `F:/OKPackage/Studio-20261128-program-f-regress2`（tag `BreedReg1128g`），跑起來的那份 `F:/OKPackage/Studio-20261128-regress2-run`（第一輪是 `...-regress`／`...-regress-run`）。**完整包沒有被改到**（資源都是 junction 進去的）。

### 另存不會把依賴卡悄悄變成完整卡（2026-11-28，F）

開孩子卡、調個暱稱或身形、另存 —— 使用者不會知道這一下做了什麼。以前這條路由「她剛好有沒有自己的 `okLt`」決定：

- 有自己的答案（`refresh_edited_ok_card`）→ 保持原樣，只重算 digest 與模型清單。
- **沒有**（答案全被父母蓋掉的孩子，很常見）→ 落到「從卡片資料重做」，那條會把開卡讀到的東西**全部封進她**：11 MB 的依賴卡變成三倍大、以後不再需要父母的卡；沒有遊戲的機器上則是整個另存失敗（2026-11-16 測試者的狀況）。

現在在 `remake_ok_card` 一開始就按卡本身決定：**是依賴卡就走依賴卡那條**（`oklib::refresh_dependent_child`）。

- 她照開卡的樣子開（`breed::merged_for_open`：自己的卡與父母、父母的父母合起來），只有 `okLb`（digest 與模型清單）重寫；自己的包、自己的答案、`okDn` 裡父母是誰，一個位元組都不動。所以另存出來還是那張小的依賴卡。
- **不會退回去做完整卡。** 完整卡是另一種卡（大約三倍），要就自己按「匯出完整卡」。父母找不到、或改到的東西誰都沒有時，另存**停下來講原因**：第一個原因（不是每套服裝各印一次）、她自己多大、整包會多大、父母放回去就能存、要單獨帶走就用匯出。
- 讀卡器的訊息會說「已轉成 OK 卡，並保持依賴父母」（ffi 的 summary 多一個 `depends=parents`），不是只寫「已轉成 OK 卡」就算 —— 另存改了什麼，畫面上要看得到。
- 一個做的時候踩到的坑：合起來的那份**還是**寫著 `okDn depends`，而嚴格開卡會把卡複製到基礎庫的 `work/` 再開，於是從那裡又去找一次父母、找不到。所以 `merged_for_open` 會把 `depends` 清掉 —— 那是**用來開的**位元組，不是寫回去的（寫回去的是她自己的卡）。守衛測試 `the_merged_card_a_save_opens_no_longer_depends_on_anyone`。

驗收（真卡，jeanne × hu_tao 的孩子，`X:/NoGame` 沒有遊戲也沒有 zipmod，`--oklib card` 就是讀卡器另存走的那一段）：

| | 結果 |
|---|---|
| 另存（父母在旁邊） | `保持依賴父母（她自己 11.1 MB，整包會是 36.5 MB）`，寫出 11,105,791 bytes = 原本一模一樣 |
| 另存出來的卡＋父母 | `OKSTRICT ok` |
| 另存出來的卡搬到找不到父母的地方 | **開不了**（`OKSTRICT error`）—— 正是要的：她仍然依賴父母，沒有被偷偷變成完整卡 |
| 在那裡再另存一次 | exit 1、不寫出任何卡，訊息講父母要放回去、完整卡要自己匯出 |

### 父母搬走了也要開得起來（2026-11-28，F）

依賴父母是**預設**，所以「父母卡在哪裡」是使用者照正常流程最容易踩壞的一件事：把孩子複製到別的資料夾看一下、把卡片整理進子資料夾、資料夾改個名字 —— 卡裡記的相對路徑與絕對路徑就全錯了，而父母卡其實還在那裡。以前這三個拼法落空就直接開不了卡。

現在三個拼法都落空時，**按檔名找**（`breed::find_parent`）：

- 找哪些地方，由近到遠：孩子自己的資料夾（往下 4 層）、它上面兩層資料夾（**只找那一層與它的直接子資料夾**，因為卡片資料夾上面可能是整個使用者目錄，不能深挖）、卡裡記的那兩個拼法各自的資料夾（往下 4 層）、環境變數 `OK_BREED_PARENT_DIRS`（`;` 分隔，往下 4 層）。
- **決定的是 `okId`**：同名而 `okId` 相同的那張就是父母；同名但 `okId` 不同的，只有在沒有任何一張對得上時才用，並印出和「父母卡被編輯過」一樣的提醒。所以不會悄悄認錯人。
- 每個根各分一份預算（最多 600 個資料夾，整次查詢上限 4000），順序由近到遠，所以一個很寬的資料夾不會把後面的根餓死；junction／symlink 不跟進去（接進卡片庫的 junction 會變成走一遍整個庫）。
- 直接路徑找得到時（日常情況）**完全不會進搜尋**。
- 還是找不到時，錯誤訊息講得出來：找過哪些地方、要把父母放回去或和她放在一起、`OK_BREED_PARENT_DIRS` 怎麼用、要單獨帶走就用「匯出完整卡」。

**沒做的**：父母卡改檔名後找不到（按檔名找就是這個代價；要做得更廣就得掃整個卡片庫讀每張卡的 `okId`，一張卡幾十 MB，不值得）。孩子卡不會把找到的新位置寫回去 —— 開卡不改卡。

驗收（都用 `X:/NoGame`，沒有遊戲也沒有 zipmod）：真的配一個依賴卡的孩子（jeanne × hu_tao，seed 777，卡 11.1 MB／完整 36.5 MB），然後

| 做了什麼 | 以前 | 現在 |
|---|---|---|
| 不動 | `OKSTRICT ok` | `OKSTRICT ok` |
| 父母搬進 `parents/` 子資料夾 | 開不了（`her parent ... is missing`） | `OKSTRICT ok`，log 說 `was not where the card says; found at ...parents\hu_tao.png` |
| 把孩子複製到隔壁資料夾 | 看記的絕對路徑還在不在 | `OKSTRICT ok` |
| 父母資料夾整個不在了 | 開不了 | 開不了（照設計），訊息給 `OK_BREED_PARENT_DIRS`；給了就 `OKSTRICT ok` |

### 匯出完整卡

要給別人或單獨帶走時才做完整卡：讀卡器配種頁選她按「匯出完整卡」，存到 `UserData/okbreed/export/<同檔名>.png`；命令列 `ok-extract.exe X:/NoGame --oklib breed-export <子卡> <輸出>`；MCP `{"action":"action","command":"breed_export","path":"<可省略>"}`。合併所有祖先的資源包與問答，`okDn` 的 `depends` 清掉（記 `exported_from`），再逐套服裝嚴格開一次並重做 digest（`remake_ok_card`），不需要父母卡就能開。

命令列配種時第五個參數給 `whole` 則直接生完整卡（舊行為）。

卡片圖：生出時先用當底那位的圖，顯示後拍正面照換掉（`ok_breed_file` op 1，只換 PNG 影像，`ok*` chunk 與卡片資料不動）。

## 驗證（2026-11-22，F）

- Rust 單元測試 `breed::tests`：同種子同結果、滑桿在兩人之間、顏色整體混合、名字混合。
- 命令列：刻晴 × 雷電（都是 OK 卡），種子 42，約 29 秒；孩子 Raiden Sho晴，衣服來自父親、頭髮來自母親，封裝 `added zips=52`，嚴格重開成功，資源包 66 MB。
- 讀卡器（照玩家操作：點卡、設為母親、點卡、設為父親、配種）：
  - 刻晴 × 惠惠 → re 刻min：衣服與頭髮都來自刻晴，臉部滑桿混合（例如臉上部前後 59，刻晴是 9）。刻晴的雙馬尾與貓耳是飾品做的，跟著衣服那一方，所以外觀接近刻晴。
  - 雷電 × 惠惠 → Raiden Shomin：雷電的兔女郎服裝加上惠惠的髮型，混合明顯。
  - 兩次都約 30～40 秒生出並顯示；拍照後卡片牆換成她自己的照片，從磁碟重開只用 OK 資料（不讀 zipmod）。
- 第二代：上面兩個孩子再配種（種子 7）→ Raiden 刻mmin，generation 2，約 43 秒，嚴格重開成功；卡片 105 MB（資源包 81 MB），資源包會一代代變大。

## 家族樹圖

`Tools\lua\lua.exe Tools\breed_family_tree.lua --out <圖.png> [--list <清單檔>] <卡或資料夾>...`：讀孩子卡的 `okDn`，從父母的路徑一路找到原卡，依世代排版（下一代排在父母中間），每對父母一種顏色的連線，每張卡標名字、檔案大小、依賴父母或完整卡；ffmpeg（`Tools/ffmpeg`）合成。檔名有「×」這類字時用 `--list`（UTF-8 清單檔，一行一張）：Windows 給 lua.exe 的參數是系統碼頁，中文檔名過不來；讀檔用 `okfs`（UTF-8 檔名）。

### 大家族 demo（2026-11-22，F）

讀卡器配了 13 次（照玩家操作：設為母親／父親、配種，生出來載入、拍照當卡片圖）：

| 代 | 父母 → 孩子 |
|---|---|
| 原卡 | 貞德、三月七、刻晴、雷電、惠惠、胡桃（OK 卡，18～75 MB） |
| 第 1 代 | 刻晴×雷電 兩個、惠惠×胡桃 兩個、貞德×三月七 兩個（4～40 MB） |
| 第 2 代 | 第 1 代互配四個：兩個是同一對父母的姊妹（4～16 MB） |
| 第 3 代 | 第 2 代互配兩個（4～8 MB） |
| 第 4 代 | 第 3 代的兩人 → 1 個，7.9 MB；匯出完整卡 145.6 MB |

每次 51～107 秒（封裝含逐套服裝嚴格開卡）。依賴卡在讀卡器裡開卡顯示「OK card from OK data only (card pack mounted…)」，不讀 zipmod。圖：`Saved/OKBreed/family_tree.png`（清單 `Saved/OKBreed/family_cards.txt`，用上面的指令重產）。

### HairDeck 頭髮＋衣服混搭的大家族（2026-11-22，F）

同樣的家族結構重配一次：刻晴、雷電、惠惠、貞德先換上 HairDeck 頭髮（四張參考圖 `output/characters-2026-09-30-anime/references/0[1-4]-*.png` 生成，`ok-hair-pack card` 存成 `UserData/okbreed/hairdeck_family/*_hd.png`，讀卡器 MCP `breed_picture` 拍新頭髮的照片），胡桃、三月七保留原本頭髮。13 個孩子在讀卡器配出（每次 40～106 秒），其中 12 個帶著 HairDeck 頭髮：只有髮型來自三月七的那個沒有。上衣、下衣、內衣各自來自不同父母。命令列試配（刻晴 × 雷電，種子 102）時有兩套服裝因身體遮罩缺資料改回不混搭，封裝成功。

- 圖：`Saved/OKBreed/family_tree_hairdeck.png`（清單 `Saved/OKBreed/family_cards_hairdeck.txt`，第一行 `#title`、第二行 `#subtitle`）。家族樹工具在卡片帶 `okHk` 的照片左上角標「HairDeck 頭髮」。
- 讀卡器拍照時兩次出現 GPU page fault（D3D12 裝置遺失），都在換卡後幾秒內拍照時。是讀卡器已知的 DreamGUI PageFault（同一顆著色器 `E6753E1E…`、`fragment_02 @ 0x45f90`，見 [CARD_READER_DREAMGUI.md](CARD_READER_DREAMGUI.md)）：F 的引擎 `F:\UE5.8` 原本少了根因補丁 `ClearRecycledOnlineDescriptors.patch`，已補上；補上後用 RDG 並行執行連開仍會在第 11 張當，另開 session 追查中。

### 大圖：每張卡正面、側面、斜側面（2026-11-22，F）

使用者要「最終合出來的圖要大、人臉清楚、正面／側面／站姿斜側面」。每張卡在讀卡器拍三張（視窗 3200×2000，`鏡頭›全身`、`鏡頭›正面`，動作選單第 3 項 `custom_pose Stand_00_00` 站姿；正面、鏡頭 yaw −90 的側面、yaw +35 的斜側面，MCP `screenshot target=preview`，每張 1579×1876），合成時每張卡三格並排。

`breed_family_tree.lua --views <檔>`：一行「卡片路徑<TAB>正面<TAB>側面<TAB>斜側面」，截圖裁掉左右空白與右下角名牌（`CROP` 1180×1730），`--panel-height`（預設 1000）是每格在圖上的高度，字、線、間距照比例放大。圖約 13000 像素寬。圖：`Saved/OKBreed/family_tree_views.png`（清單 `Saved/OKBreed/family_views.txt`，截圖在 `Saved/OKBreed/views/`）。

## 打包版（2026-11-25，F）

使用者：「打包出來的 `CardReaderDevelopment.cmd` 要能正確配種成功」。在 `E:\OKPackage\Studio-20261124-release-e` 實際開讀卡器配了一次，抓到兩條只在打包版（或只在新庫）才出事的毛病。

### 1. 子卡光頭：接上去的原生材質頭髮被壓成 `opaque`，cooked build 整片不畫

**現象**：包裡配 `heroine_keqing × heroine_megumin`（兩張 OK 卡）成功生出孩子，log 寫著 `HairDeck hair mixed from both (father 59%)`、`HairDeck hair kept in the card (139705 bytes)`，但她一顯示就是光頭。log：

```
Part 18 (Tripo_Golden_Hair_25356) left out: Unsupported shared material family:
  part Tripo_Golden_Hair_25356 (hair_back, shader Shader Forge/main_hair_front)
```

**原因**：`portable_hair.rs` 的「沿用捐贈部件的原生髮材質」那一段複製了捐贈部件（`shader_kind` 1，`Shader Forge/main_hair*`）之後，把 `blend` 壓成 `opaque`。而 cooked build 只畫找得到共用母材質的部件：`OKRuntimeSharedMaterialRecipe`（[`KKRuntimeSharedMaterial.cpp`](../Plugins/KKRuntimePose/Source/KKRuntimePose/Private/KKRuntimeSharedMaterial.cpp)）認 `shader_kind == 1` 的條件是 **blend `masked` 且 unlit**，`opaque` 對不上任何家族 → 沒有母材質 → `ApplyPartMaterial` 在 `!WITH_EDITOR` 直接 `SetRenderInMainPass(false)`，整片頭髮不畫。編輯器（開發樹的讀卡器）走的是另一條：沒有母材質就臨時建一張材質圖，所以同一張卡在開發樹看起來是對的。**「開發樹能跑、打包版光頭」就是這個差。**

**修正**：那一段不再動 `blend`（`*p = d.clone()` 本來就帶著捐贈部件的 `masked`／unlit）。HairDeck 的色彩圖集每個取樣到的像素 alpha 都是 255，masked 的裁切不改變任何像素。同一段結尾加了一道攔截：`shader_kind == 1` 而 blend 不是 `masked`／不是 unlit 就直接報錯，不讓它再悄悄變成光頭。

舊卡不用重做：頭髮是開卡時才接上去的，程式修好，既有的子卡再開就有頭髮。

### 2. 原作卡配 OK 卡封不了卡：庫有了 mods 索引之後，新做的 OK 卡沒錄 `guids` 答案

**現象**：`Jeanne V1.11.png`（原作卡）× `heroine_megumin.png`（OK 卡）→ 封卡失敗，每一套服裝都是

```
the OK card has 1 unanswered question(s) its open needs: okLt guids (7): Jeanne_Cetol,com.DeathWeasel...
```

**原因**：OK 卡的嚴格開卡不准問庫的 mods 索引（`tree_answers::unanswered` 排在索引前面），答案一定要在卡裡。而 `mods.rs` 的 `find_guids_inner` 只在「掃整棵 mods 樹」那條路上 `record` 答案；自 2026-11-24 基礎庫帶了 `mods_index.db`（`modsindex::serves`）之後，錄答案那一次開卡從索引拿到答案就 `return` 了，**什麼都沒寫進卡**。於是那之後做的每一張 OK 卡都沒有 `guids` 那一列（`--oklib pack-keys` 看得到：一列都沒有），拿它去封卡（配種把原作卡臨時轉成的 OK 卡就是這種）就失敗。

**修正**：索引那條路也 `record`（兩條路共用 `record_guids`）。另外 `tree_answers::unanswered` 的缺口訊息現在會寫出**七個 guid 裡哪幾個從來沒被問過**（`never asked: ...`）——原本七個全印出來，看不出少的是哪一個。

修正後 `Jeanne V1.11 × heroine_megumin` 種子 77 一次封卡成功（`added zips=10 model records=2`）。

### 3. 髮型來自「頭髮是飾品做的」那一位：孩子一根頭髮也沒有，HairDeck 也接不上去

**現象**：包裡 `Jeanne V1.11`（原作卡）× `heroine_hu_tao`（OK 卡）→ 封卡、生出、載入都成功，`HairDeck hair kept in the card (111418 bytes)`，顯示出來還是光頭。log：

```
OK card HairDeck hair not applied: base has no hair material donor
  (parts: body:o_body_a:5:Koikano/main_skin, head:cf_... )
```

**原因**：胡桃的頭髮是**飾品**做的（`hair-check` 列出 `Hair (accessory, kind 1)`、`hair_0 (accessory, kind 1)`）。飾品跟著衣服那一方（這裡是母親貞德），髮型基因跟著「頭髮」那一組；孩子拿了胡桃的髮型編號、卻沒有胡桃的飾品，貞德自己的髮型又被蓋掉，於是孩子一個頭髮部件都沒有。接 HairDeck 頭髮要有一個「捐贈部件」當模板，沒有就整段放棄 → 連生成好的頭髮也沒戴上。

**修正**：沒有任何頭髮可當模板時，拿她的**頭**當模板複製一份新部件（頭本身不動），用 item shader 畫（`shader_kind` 8，cooked build 認得）。先前那張光頭的子卡不用重配，重開就有頭髮（`OKHAIRCHECK ok ... Tripo_Golden_Hair_19022 (hair_back, kind 8, opaque, unlit)`）。

髮型基因本身仍然照舊（「用飾品做的頭髮跟著衣服那一方」還在「未做」裡）：這一條只保證她不會光頭。

### 打包自檢裡的配種檢查

`Tools/package_studio_release.lua` 的自檢多一段（完整包與 `--program-only` 都跑）：用**包自己的** `ok-extract.exe` 與包的基礎庫，拿包裡最小的兩張 OK 卡配一個孩子 → 把前一步 HairDeck 自檢生出的頭髮裝進她（`--oklib hair-put ... {"native":true}`）→ `--oklib hair-check` 開孩子與兩位父母，要求每人都有一片畫得出來的頭髮。上面兩條都會讓它失敗：第 2 條在配種那一步，第 1 條在 `hair-check`（接頭髮時就報錯）。

新的兩個命令（讀卡器與自檢共用同一段程式）：

```powershell
.\Tools\ok-extract\target\release\ok-extract.exe X:/NoGame --oklib hair-put <卡> <cards_seed*.json|-> <輸出卡> [OPTS]
.\Tools\ok-extract\target\release\ok-extract.exe X:/NoGame --oklib hair-check <卡>...
```

`hair-check` 印 `OKHAIRCHECK ok|fail <卡> <說明>`，fail 的回傳碼非 0。

2026-11-25 晚改成**配三對**（挑四張自己有頭髮的卡，(1,2)、(3,4)、(1,4)），因為孩子會不會光頭看的是這一對：
髮型基因只帶遊戲的頭髮槽，頭髮是飾品做的那一位髮型欄位是空的。HairDeck 頭髮只裝進第一個孩子（那一步測的是
頭髮的材質，和配對無關）。`card_vf` 只在頭尾封口另有單元測試
（`portable_hairdeck.rs` `a_strand_is_capped_at_its_ends_only`），魚鱗面回來的話它會先失敗。

### 打包版的驗收（2026-11-25，F）

程式包 `Tools\lua\lua.exe Tools\package_studio_release.lua --tag BreedFix1125g --program-only --resources-from E:\OKPackage\Studio-20261124-release-e --out E:\OKPackage\Studio-20261125-program-f-breed2`（自檢全過，含新的配種那段：`breeding kks_KK_402071.png x crowd_C011.png` → 孩子 `OKHAIRCHECK ok`），疊到 `Studio-20261124-release-e` 上，用包的 `CardReaderDevelopment.cmd` 照玩家的操作（設為母親／父親、配種）配了五次，每次都生出、載入、拍照成功，log 裡 `left out` / `Unsupported shared material family` / `no hair material donor` 都是 0，**五個孩子都有頭髮**（讀卡器截圖看過）：

| 父母 | 種子 | 孩子 | 結果 |
|---|---|---|---|
| heroine_keqing × heroine_megumin（OK × OK） | 42 | Komazoku 刻min | 修正前同一張是光頭，修正後有頭髮 |
| Jeanne V1.11（原作卡）× heroine_hu_tao（OK） | 77 | 胡nne | 修正前封不了卡／接著光頭，修正後都好 |
| heroine_jeanne × heroine_raiden_shogun（OK × OK） | 303 | Jeagun | 好 |
| heroine_klara × heroine_alice（OK × OK） | 909 | Alice | 好 |
| heroine_keqing × heroine_megumin（OK × OK） | 55 | re 刻min | 好 |

建置：`cargo check --release`（預設與 `--no-default-features`）、`cargo build --release`、打包的第 3 步 `OpenKoikatsuEditor Win64 Development` 與第 4 步遊戲 `OpenKoikatsu` Development 都過。`cargo test --release --lib` 的既有失敗見 [ERROR_LOG](ERROR_LOG.md) 2026-11-24 那條。

包的基礎庫 `mods_index.db` 原本是 schema 1（11-24 那版程式寫的），新程式要 schema 2，驗收前用 `ok-extract <遊戲> --oklib mods-index <base_v1>` 重建過（舊檔留在 `mods_index.db.schema1.bak`）。下一個完整包會自己帶新的。

## 頭髮：光頭、大小與鱗片（2026-11-25 晚，F）

使用者在打包版配出來的孩子身上看到的，是三件各自獨立的事。十八張街頭女主角卡兩兩配九對，修之前有一對光頭，修之後九對全過
（`Tools\lua\lua.exe Tools\breed_hair_sweep.lua -Pairs 9 -Game <遊戲>`）。

### 1. 髮型基因只帶遊戲的頭髮槽，孩子就光頭

`lan × luo_tianyi_2024`：孩子開出來一根頭髮也沒有，`skip dummy hair id=500 cat=101 nohairB`。lan 的頭髮是飾品做的，
所以她的「髮型」欄位是空的（nohairB）；飾品跟著**基礎那一方的服裝**走，不跟髮型基因走。孩子抽到 lan 的髮型（空），
飾品又來自另一位（她的頭髮在槽裡，不在飾品裡）——兩邊都沒有。

修法：封完卡**實際開孩子**，沒有任何頭髮部件就把髮型改從另一位拿，重配一次（`breed.rs` `bald_card`，只重試一次；
兩邊都讓她光頭時維持原來的抽籤）。原本只有「她自己的髮型顯示不出來」(`hairstyle_gaps`) 的檢查，對「髮型本來就是空的」
這種無效。

「有沒有頭髮」的判定抽成 `portable::hairdeck::visible_hair_parts`：頭髮部件，或**不在** `non_hair_accessory_parts`
裡的飾品。原本 `hair-check` 只認 shader kind 1／10，把 Jeanne 用 `main_item`（kind 8）畫的 mod 頭髮判成光頭——
打包自檢會因此誤判，也會挑錯自檢用的卡。

### 2. 頭髮比頭小一圈（HairDeck）

子卡的 HairDeck 頭髮像頂小帽子蓋在頭頂，額頭與後頸露出頭皮。量出來：顱骨半寬 0.0817 m，髮絲只伸到 0.071 m。
`fit()` 按這顆頭的顱寬縮放，但從父母臉畫出來的髮型本身可能就比這顆頭窄。

修法：`build()` 在 fit 之後加一道覆蓋保證——髮絲伸出的最遠距離不到顱半寬時，整個 fit 繞中心放大到剛好蓋住
（上限 1.25 倍；本來就夠寬的髮型不動）。那張子卡 0.071 → 0.083 m。report 多 `cover_grow`、`widest_strand`。

### 3. 頭髮表面一片片「魚鱗」

每根髮絲是 4 頂點一圈的扁管。`card_vf` 原本**每一圈都封口**：一片橫向的四邊形卡在髮絲裡，和扁管的正面幾乎共面，
描邊外殼把它推出表面 → 滿頭橫向黑鱗片。只留頭尾兩個封口後乾淨了，順便省掉五分之一的三角預算
（每根 `2 + 10(n-1)` → `8(n-1) + 4`）。

### 看一張卡的頭髮怎麼坐在頭上

```powershell
.\Tools\ok-extract\target\release\ok-extract.exe <遊戲> --oklib hair-check <卡>...
```

印 `OKHAIRCHECK ok|fail`，每片頭髮的 shader kind、blend、三角數，以及 `fit scale`、`cranium_half_x`、頭與頭髮各自的
包圍盒和 `width ratio`。「頭髮大小不對」不必靠截圖，看這行就知道。

### 驗收（2026-11-25 晚，F）

- 九對（十八張街頭女主角卡）：修前 1 對光頭，修後 9/9 過。
- 那張帶 HairDeck 頭髮的子卡在讀卡器裡實拍（F 樹 Editor `-game`）：後腦勺的橫向黑鱗沒有了，瀏海是乾淨的髮絲；
  頭髮包住整顆頭，不再是蓋在頭頂的小帽子。截圖在 `Saved/BreedHairCheck/`。
- `cargo check --release`（預設與 `--no-default-features`）、`cargo build --release`、`OpenKoikatsuEditor` 與遊戲
  `OpenKoikatsu`（Win64 Development）都過。`cargo test --release --lib` 555 passed / 1 failed，那一條是
  [ERROR_LOG](ERROR_LOG.md) 2026-11-24 記過的既有失敗。
- F 樹的基礎庫本來沒有 `mods_index.db`（開發庫，mod 直接讀遊戲），讀卡器會整張卡擋下來；這輪用
  `ok-extract D:/KoikatuSunshinezz --oklib mods-index <base_v1>` 建了（7296 guids）。新 checkout 要開 OK 卡也得先建。

### 驗收（2026-11-26 上午，F，打包版）

- 程式包 `BreedHair1126b`（`--program-only --resources-from Studio-20261124-release-e`，輸出
  `E:\OKPackage\Studio-20261126-breedhair-f2`）打完，第 8/8 步自檢的三對配種全過：child-1／2／3 的
  `OKHAIRCHECK ok` 都列得出頭髮（kind 1、8、10 三種 shader 家族都有）。
- 打包版讀卡器實跑一次配種：heroine_alice × crowd_C011（seed 20261126）。log 印
  `OK HairDeck reference: mode 1 yaw 0, face+hair 45.7 x 76.5 cm (face 24.0, hair yes)` —— 取景修正的預設值在
  包裡也生效，參考圖拍得到整個髮型。子卡 `hair-check` 過（Tripo 金髮 24668 tris），側面實拍頭髮長及胸前，
  沒有光頭頂、沒有鱗片。截圖在 `F:\OpenKoikatsu\Saved\BreedPkgShots\`。
- 只有程式包開不了任何卡：基礎庫 `base_v1`、`Content/KKPreview`（陰影 ramp）與卡片都在完整包那邊。
  疊到完整包上才是玩家實際的樣子；這輪測試是用 junction 把這三樣接進程式包，測完拆掉。

## 這條線現在到哪裡（2026-11-28 收尾，F）

驗到哪一層分三級：**單元測試**（守衛，跑在 `cargo test`）、**CLI 實卡**（真的卡、`X:/NoGame` 沒有遊戲沒有 zipmod）、**打包版 GUI**（照玩家流程按）。

| 做的事 | 單元測試 | CLI 實卡 | 打包版 GUI |
|---|---|---|---|
| ABMX 逐骨混合、膚色疊加按層分組 | 有（含 64 種子不外推） | 有（體型差最大的一對，七套服裝逐套看過） | 隨配種一起跑到 |
| 攜帶的等位基因（隔代遺傳） | 有（能分辨顯／隱） | 有（三代 alice × megumin × keqing） | 隨配種一起跑到 |
| 有壓過無（`id 0`／`なし` 當隱性） | 有 | 有（光頭／缺部件比例前後對照） | 隨配種一起跑到 |
| 同行程裡姐妹卡互相污染（memo 按卡自己的答案分） | 有（`shared_memo_key_tests`） | 有（32 張子卡 `outfits-check` 32/32） | 隨配種一起跑到 |
| 兩個髮型不疊在一起（基底整頭飾品髮時髮型基因跟她） | — | 有（最不像的一對、四個種子、三視圖對照） | 隨配種一起跑到 |
| 父母搬過位置也找得回 | 有（搬過、同名不同人、找不到的訊息、深度與預算） | 有（四種情況） | **有**（搬進子資料夾後新行程重開，log 寫出在哪找到） |
| 另存依賴卡保持依賴 | 有（`merged_for_open` 不再依賴任何人） | 有（四種情況） | **有**（兩條另存路徑都試過，畫面寫出「保持依賴父母」） |
| 打包版配種、開孩子、切七套 | — | — | **有**（兩輪） |
| 乾净 clone 对照（`kks-verify`／`okcard-check … live`） | 有（闸的两条：不编造游戏路径、还原没跑完会报） | 有（三个环境、七张卡，见「乾净 clone 对照」） | — |

**還沒驗到的**：第三代以上的孩子在打包版 GUI 裡配（CLI 驗過三代）；多人同時在同一個資料夾配種；孩子卡被改名之後自己找回自己（找父母是按父母的檔名，孩子自己改名不影響）。**剩下的待辦**見下面「未做」。

## 未做

- 資源包裁剪**已經做出來了**（`--oklib pack-trim`，見下面幾節），但**還沒接到 `breed-export` 上**，而且是刻意不接：自動裁會悄悄發生，代價要到別人的機器上才爆。44 張既有卡全裁過，裁得掉東西的只有匯出的完整卡（第 4 代 137.6 → 86.2 MB）。依賴卡本來就幾乎不帶東西。
- 孩子卡的父母卡**改了檔名**就找不到（搬資料夾、搬孩子現在都找得到，見「父母搬走了也要開得起來」）。父母卡真的被刪掉時只能從備份拿回來，或者當初就用「匯出完整卡」。讀卡器沒有「重新指定父母」的介面，只在錯誤訊息講該怎麼辦。
- 編輯依賴卡後另存**會保持依賴**（2026-11-28，見「另存不會把依賴卡悄悄變成完整卡」）。剩下的是：另存不會問「要不要順便做成完整卡」，要完整卡得自己按「匯出完整卡」。
- 卡片圖（`breed_picture`）是 T 字姿勢的正面照；三視角大圖用讀卡器的站姿另外拍。
- 用飾品做的頭髮仍然跟著衣服那一方（飾品在服裝裡），不跟「髮型」基因走。**最難看的那一種（兩個髮型疊在一起）2026-11-28 修掉了**，見「兩個髮型疊在一起」；剩下的是「她少了那位的招牌髮飾」這種看不出錯的情況，不打算為它搬飾品。
- 能力值與比賽。攜帶等位基因、隔代遺傳與「有壓過無」已經做了，見「隱性基因」；別的編號之間誰壓誰沒有資料依據，不做。
- **真正的乾净基线还没有**：digest 层级的乾净对照要在当下 HEAD 的 clone 全量跑 `original_data.lua restore --game`（1～3 小时、几十 GB），这台机器三组共用，所以没跑。卡片层的验收不等它，见「乾净 clone 对照」。顺带：`F:\OKCleanYvonne` 那份还原没跑完的库做出来的卡有三张开不回录的 digest，原因没追（环境本身不对，闸现在会报出来）。


## ABMX 與膚色疊加（2026-11-28）

兩種資料不同性質，混法也不同。**數值的線性平均是中間，兩張圖的平均不是**——這兩句話就是這一節的全部。

### 量到的現況（改之前）

| 資料 | alice | megumin | 孩子（種子 5001，當底是母） | 孩子（種子 9002，當底是父） |
|---|---|---|---|---|
| ABMX `boneData` | `bin(1823)` | `bin(147)` | `bin(1823)` | `bin(147)` |
| KSOX `BodyUnder`／`FaceUnder` | 362181／521951 | 2160359／247861 | 同 alice | 同 megumin |

兩者都**整份跟著當底那位**，和種子無關：`breed_forced` 的 `kkex` 是當底那位的整份 KKEx，只有 Sideloader 對照、頭髮與衣服的 Material Editor 列、KCOX 衣服疊圖會動，其餘外掛資料原封不動帶過去。

### ABMX：按骨頭數值混合

ABMX（`KKABMPlugin.ABMData` 的 `boneData`，ext 99 包 [原長][LZ4] 的骨頭清單）是每根骨頭的 scale／length／position／rotation，和身形滑桿同一種連續數值，所以**混**而不是跟一方：

- 取兩人骨頭名稱的聯集，逐根在 0.25～0.75 之間抽一個權重做線性內插。
- **只有一方動過的骨頭，和預設值（scale 1、length 1、不位移、不旋轉）混**，所以那一方的偏移以一部分的幅度傳給孩子，不是全有或全無。另一方沒有 ABMX 時也一樣。
- **一根骨頭一個權重**，不是每個分量各抽一次：x 放大 1.3、z 放大 1.3 的骨頭不能混成 x 1.25、z 1.05。
- 每套服裝各有修改的骨頭（清單長度大於 1）逐套對齊；長度 1 表示套用到所有服裝，和長一方對齊時整份重複。混完回到預設值的骨頭直接丟掉。
- 寫回去的 blob 用和 `okclothes::exchange_abmx`、`editor_mods::encode` 同一套格式；測試用正式的 `abmx::decode` 讀回來，確定寫出來的是遊戲與讀卡器讀得懂的那種。

量出來：alice × megumin 的孩子 `boneData` 是 2033、2047、2056 bytes（看種子），兩位父母是 1823 與 147——不是任何一方的。

### 膚色疊加（KSOX）：按層分組跟一方

KSOX 的每一層是一張 PNG（刺青、妝、身體彩繪）。**兩張圖逐像素平均，出來是兩邊的特徵都變淡、誰都不像**，所以像衣服一樣按組抽一方（`SKIN_GENES`）：

| 基因 | `TexType` | 說明 |
|---|---|---|
| `skin` | 1、2、3、4 | `BodyOver`／`FaceOver`／`BodyUnder`／`FaceUnder`：臉和身體是**同一張皮** |
| `skin.eyes` | 7、8、9、10 | 兩眼的 under／over，兩眼一組 |
| `skin.brows` | 20、30 | `EyebrowUnder`、`EyelineUnder` |

抽到的那位那一組沒畫，孩子那一組就是空的；兩人都沒畫的組不抽籤。抽到的結果記在 `okDn` 的 `picks`（`"skin":"father"`）。

**臉和身體為什麼不能分開**：第一版給臉一個基因、身體一個基因，alice × megumin 種子 9111（當底 alice、臉跟母、身體跟父）生出來的是 alice 的白臉配 megumin 的奶油色身體，**脖子一條接縫**（`F:\OpenKoikatsu\Saved\BreedSkin\shots\nude_child9111.png`）。疊圖帶著膚色本身，兩半不能來自不同的人。合成一組之後重拍：種子 9111（`skin` 跟父）整個人是 megumin 的膚色、種子 9112（`skin` 跟母）整個人是 alice 的膚色，都沒有接縫（`nude_d9111.png`、`nude_d9112.png`，父母的對照在 `nude_alice.png`、`nude_megumin.png`，三視角在同一個資料夾）。

版本 0／1 的舊版面（PNG 直接掛在 `TexType` 名稱下，沒有 `Lookup` 表）不處理，整份留著當底那位的——寫出一個我們讀不回來的版面會把她的疊圖弄丟。


### 不 clamp，因為混合不會外推（2026-11-28 的決定，別再加）

**這是量過之後決定的，不是漏做：以後要求「沿用原作 ABMX 的 clamp」的人，先看完這一節。** 守住界線的是 `editor_mods::valid` 加下面那個極端對的守衛測試，不是滑桿範圍。

讀卡器那邊確實有一套現成的 ABMX 範圍：`OKBoneControls` 每根骨頭的 `Min`／`Max`，在 MCP 裡以 `limit_min`／`limit_max` 出現，`Validate` 拒收超出的值。**這次沒有套用它，而且不該套用**：

- 混合是兩個端點之間的線性內插，權重 0.25～0.75，**沒有身形滑桿那種變異項**（`Mixer::blend(shape: true)` 才有，那條自己有 clamp）。兩個端點都是某張真卡已經有的值，所以孩子的值永遠落在 `[min(父, 母), max(父, 母)]` 之內，連「人類比例之外」的機會都沒有。測試用 0.2 與 3.0 這種極端一對跑 64 個種子驗過，並且用專案自己的界線 `editor_mods::valid` 再收一次。
- 真要套 `OKBoneControls` 的範圍，反而會**改掉父母卡本來就有的值**（KKABMX 可以超出滑桿範圍存檔）。孩子不該比父母更「被修正」。

### 體型差最大的一對：每一套服裝都看過

挑 `jeanne_alter`（ABMX 1951 bytes，高個成人體型）× `megumin`（147 bytes，嬌小體型），兩個方向各一個孩子，七套服裝全部拍過正／側／背（`F:\OpenKoikatsu\Saved\BreedSkin\outfits\`，`c9205_o*`＝當底 jeanne_alter、`c9201_o*`＝當底 megumin，父母對照 `pja_o*`、`parent_megumin_0.png`）：

- `outfits-check` 七套全開、全部有可見部件（29,24,29,31,29,40,29 ／ 38,36,35,43,44,44,43）。
- **沒有這次改動造成的穿模或破洞。** 看到兩處怪的，都查過是舊的：
  - 服裝 2 身側浮著一個紅黑色配件 —— 父親卡 `jeanne_alter` 自己那一套就是這樣（`pja_o1_0.png`），不是混出來的。
  - 服裝 5／6 上半身是一塊沒有形狀的奶油色 —— 那是 megumin 那幾套的上衣被穿到 jeanne 的身上（`top` 基因抽到父親），**把 ABMX／KSOX 兩行註解掉重建一次（`ab_9205.png`）拍出來一模一樣**，所以是既有的服裝混搭行為，不是骨骼混合造成的。
- 同一個 A/B 比對也看得出骨骼真的有混：`ab9205_o1_0.png`（不混）與 `c9205_o1_0.png`（混）並排，胸與腰臀略向 megumin 那側收，比例仍然正常。

### 抽籤位置

這兩個抽籤排在衣服之後、所有其他基因之後：同一對父母、同一個種子，臉、身體、頭髮、衣服和加這兩項之前一樣。

## 隱性基因（攜帶的等位基因，2026-11-28）

### 先講清楚：這裡做的是「攜帶」，不是「顯性／隱性表」

想做的是**隔代遺傳** —— 祖父母的某個特徵跳過一代，在孫女身上又出現。真正的顯性／隱性要有一張「哪個等位基因壓得過哪個」的表，但這些基因是**模型編號**（`headId`、`pupil.id`、`hair.parts.N.id`…），資料裡沒有任何東西說「頭 12 壓得過頭 7」，自己發明一張表就是硬掰。所以做的是攜帶：

- 每個基因每個人身上有**兩份**：卡上看得見的那份，和她父母給她、但她沒有表現出來的那份（她「帶著」）。
- 她生小孩時，兩份裡隨機傳一份下去。小孩拿到父母各一份，表現其中一份（照原本的 `pick`），**另一份她自己帶著**。
- 於是祖父母的基因可以跳過一代再出現，這就是要的效果。
- 唯一一條真正的顯／隱規則候選是「有壓過無」（有痣壓過沒痣、有飾品壓過沒有，`id 0`／`なし` 當隱性）。**沒有做**，因為它會改掉現有卡的配種結果（現在是五五抽），和「沒有隱性資料的卡配出來要和現在一樣」衝突。要做要先確認是否接受既有結果改變。

### 存在哪裡

存在孩子的 **`okDn`**（配種紀錄 chunk）裡，不碰卡本身的資料：

| 欄位 | 內容 |
|---|---|
| `alleles` | 她帶著沒表現的那一份，`"face.pupil.0.id": 42` 這種「欄位 → 值」。只存整數、字串、布林 —— 要能單獨放進一張卡的值。 |
| `carried_from_grandparent` | 她**表現出來**的基因裡，哪幾個是父母帶著卻沒表現的（隔代來的），一個欄位路徑一筆。 |

只有臉、身體、頭髮（`face`／`body`／`hair`）會攜帶。個性、生日、血型這些參數不帶 —— 個性隔代遺傳是雜訊不是特徵，名字後面本來就會被覆寫。

### 攜帶本身不改既有結果，而且驗過

**一般卡（不是配種出來的）沒有 `okDn`，就沒有帶著的等位基因，這條路整個不抽籤、不消耗亂數。** 加「攜帶」這一步的當下，同一對父母、同一個種子生出來還是和以前同一個孩子：`alice × megumin` 種子 9101 的 digest 仍是 `5600d4e9987643b587c9facfc5772d1e`。測試裡也直接斷言「兩邊都沒帶東西時 `contributed` 是空的」（一次都沒抽）。

（下一節的「有壓過無」是另一個決定，**那一條確實會改掉既有卡的配種結果**，同一個種子的 digest 已經換成 `5d0f1890434843690730f4f0d68ddeda`。）


### 有壓過無（2026-11-28 的決定，digest 換了，別再改回去）

**這是明知會改掉既有卡的配種結果、仍然決定要做的。** 要改回去的人先看完這一節。

規則：某個基因的兩個等位基因裡，一個是「**沒有東西**」（這個槽沒頭髮、沒有痣、沒塗口紅），另一個是真的部件，**部件表現出來，「沒有」被帶著當隱性**。只對「有／無」這一種對立生效，不推論別的編號誰壓誰 —— 資料裡沒有任何東西說頭 12 壓得過頭 7。

- 為什麼接受既有結果改變：這是唯一有資料依據的顯／隱規則（「沒有」是卡自己講出來的 —— 下面那張表裡的 id 0、`なし`、空字串），而且方向正好對著一路在修的那一類毛病 —— 「孩子光頭」「孩子少了部件」就是因為「沒有」和「有」平權、一半機率傳下去。改完孩子更像父母，不是更隨機。「預設不變」那條針對的是**沒有新資料時不要憑空改行為**，不是禁止修正有依據的規則。
- **不是每個 id 0 都是「沒有」**：`face.headId` 的 0 是一顆真的頭，`face.foregroundEyes` 的 0 是一個關掉的設定。所以哪些欄位的 0 算「沒有」是一張列出來的表（`absent_at_zero`）：`hair.parts.N.id`（最重要的一個，它就是 `p_dummy`，也就是孩子光頭的來源）、`face.moleId`、`face.lipLineId`、`face.baseMakeup.cheekId`／`lipId`／`eyeshadowId`。字串的 `なし` 與空字串則不分欄位都算。
- **「沒有」只是隱性，不是被丟掉**：它照樣被帶進 `okDn` 的 `alleles`，而且「隱性」的意思是**兩邊都給它才會表現** —— 兩個各自有頭髮、但都帶著「沒有」的父母，小孩偶爾就真的那個槽沒頭髮。只有一邊帶著是不會出現的，這兩種情形都寫成測試。
- `forced`（開不了卡的重試）仍然壓過這條：重試能把孩子救回來的路沒有被擋住。

#### 量到的數字（alice × megumin × keqing，同一組種子改前改後各跑一次）

「每套服裝的可見部件數」用 `outfits-check` 七套的平均，「光頭」用 `hair-check`。

| | 第一代（alice × megumin，16 個種子） | 第二代（第一代的孩子 × keqing，8 個種子） |
|---|---|---|
| 每套服裝可見部件（平均） | 44.07 → **48.45（＋9.9%）** | 42.83 → **46.28（＋8.1%）** |
| 部件變多／變少／不變的孩子 | **10 ／ 0 ／ 6**（變多的每一個都剛好 ＋7.00 件） | 5 ／ 2 ／ 0 |
| `hair-check` 失敗 | 0／16 → 0／16 | 1／8 → 1／8（同一個種子 9502，改前改後都是同一個封裝問題「1 unanswered」，不是光頭，和這條規則無關） |
| `outfits-check` 開不了的卡 | 0／16 → 0／16 | 1／8 → 1／8（同上，9502） |

第一代**沒有任何一個孩子部件變少**，這是這條規則該有的樣子。第一代的光頭比例本來就是 0／16 —— 這一對父母雙方都有完整頭髮，髮型基因本來就整組跟一方，所以光頭比例沒有下降的空間；真正動的是那些一半機率被傳成「沒有」的小部件（每套剛好 ＋7 件）。

第二代有兩個孩子部件變少，要看清楚這個比較的性質：**第二代的母親自己就換人了**（第一代同種子的孩子在改完之後已經是另一個人），所以這不是單一變因的對照，而是「整條三代流程改前對改後」。單一變因的對照是第一代那一欄。

### 開不了卡的退路

隔代冒出來的部件如果是 mod 做的，它的 Sideloader 對照**兩位父母身上都沒有**（`sideloader_select` 只留父母自己的），孩子就可能開不了卡。既有的重試迴圈（`file::breed_whole`，開不了就把出問題的基因 `forced` 到另一方）是退路：**被 `forced` 的欄位只用父母看得見的值，絕不用帶著的那份**，所以重試一定能把冒出來的等位基因趕走。這條寫成測試。

### 驗到哪裡

- 三代實例：`alice × megumin` 種子 9101 生出 g1，g1 × `keqing` 種子 9301／9302／9303 生出三個孫女，`carried_from_grandparent` 各列出 7～8 個欄位（9301 連 `face.headId` 與兩眼 `pupil.id` 都是隔代來的）。四張卡 `outfits-check` 七套全開、全有可見部件。
- 照片在 `F:\OpenKoikatsu\Saved\BreedSkin\rec\`（`g2.png` 與父母 `g1_mother.png`、`keqing_father.png`，祖父母 `gran_alice.png`、`gran_megumin.png`）。**眼睛看得出孫女是她父母的孩子**；隔代的那幾項要對照祖父母才分辨得出來，所以哪幾個是隔代來的以 `okDn` 的 `carried_from_grandparent` 為準。


## 打包版端到端：照玩家的流程配一次種（2026-11-28，F）

前面幾輪都是在樹裡用 CLI 驗的。這一輪是**打包、啟動打包版讀卡器、在裡面配一次種、開出孩子、七套服裝全切過**。

### 怎麼做的

1. 程式包：`Tools\lua\lua.exe Tools\package_studio_release.lua --tag BreedE2E1128f --program-only --resources-from E:/OKPackage/Studio-20261124-release-e --out F:/OKPackage/Studio-20261128-program-f-breed-e2e`。八步全過，自檢的配種那段配了三個孩子，每個 `OKHAIRCHECK ok` ＋ `OKBREEDGAPS ok`。
2. 跑起來的那份：把程式包整個複製成 `F:/OKPackage/Studio-20261128-e2e-run`，缺的資源（`Content/CharacterCards`、`KKPreview`、`Koikatsu`、`Scenes`、`IndependentResources/base_v1`／`BodyInteractions`／`MotionCatalogue`、`HairDeckData`）用 junction 接到完整包，`UserData` 複製一份可寫的。**沒有改到完整包任何東西。**
3. 照玩家的流程操作讀卡器（`reader_launch` 帶 `root` 跑包裡 staged 的 `OpenKoikatsu.exe`，之後 `OK_ROOT=<包>` 讓 MCP 對上包自己的信箱）：人物卡總欄 › 配種 → 點 `heroine_keqing` 按「設為母親」→ 點 `heroine_megumin` 按「設為父親」→ 按「配種」。

### 結果

- 畫面上「母親：re 刻晴　父親：Komazoku Megumin」，按下配種後包自己生出孩子：`…StudioBreedE2E1128f.stage\Windows\OpenKoikatsu\UserData\okbreed\heroine_keqing×heroine_megumin_673736743.png`（18,400,957 bytes），**而且讀卡器自己把她載入了**。
- 七套服裝全切過（下拉選單「服裝 1..7」，每次 `state` 的 `outfit` 都跟著變 0..6），每一套都拍了圖：`F:\OpenKoikatsu\Saved\BreedPkgE2E\child_o0.png` … `child_o6.png`。**每一套都有頭髮、沒有缺件、沒有穿模**；她是刻晴的髮型與服裝、臉與身材混過。
- 包裡 **`.pdb` 0 個**（程式包與跑起來的那份都掃過）。
- 孩子卡在**沒有遊戲、沒有 zipmod** 的環境開得起來：`ok-extract X:/NoGame --oklib outfits-check <孩子卡>` 配樹裡的基礎庫，七套全開（可見部件 38,37,35,46,46,36,41），`failed=0`。

### 一個順帶發現（不是這輪改壞的）

用**包自己的** `ok-extract` 開那張孩子卡會被擋下：`[擋下] 這份安裝（program 包）少了資源版本記錄 RESOURCES.json`。原因是 `Studio-20261124-release-e` 這個完整包裡**本來就沒有 `Content/IndependentResources/RESOURCES.json`**（`resources.rs`：出貨包缺它是 Block，開發樹只是 Warn）。讀卡器的 GUI 流程不受影響（上面整套都成功），受影響的是出貨安裝裡跑 `--oklib` CLI。下一個完整包會帶這個檔；要用舊的完整包跑 CLI，得先補上它。

## 乾净 clone 对照：`kks-verify` 与 `okcard-check … live`（2026-11-28，F）

AGENTS.md 那条规则：**改动基础库或 `gamefs`／`oklib` 之后，要在乾净 clone 跑 `kks-verify` 与 `okcard-check … live`，并和完整本机基础库的结果对照**。这条线改过 `oklib`（`remake_ok_card`／`refresh_dependent_child`）与 `resources`，所以跑了。

**怎么跑的**：同一个 exe、同一份七张原作卡清单、同一个游戏 `D:\KoikatuSunshinezz`，三个环境各跑 `kks-verify` → `cards` → `okcard-check … live`，cwd 各在自己的 checkout：

| 环境 | 基础库 | 模型数 |
|---|---|---|
| 完整本机库（对照组） | `F:\OpenKoikatsu\Content\IndependentResources\base_v1` | 673 |
| `C:\portable\OKGameOnly` | 11-04 只靠游戏还原的快照 | 618 |
| `F:\OKCleanYvonne` | 11-19 HEAD 的 clone，**还原跑到一半** | 614 |

七张卡都在 `D:\KoikatuSunshinezz\UserData\chara\female\`：`KK_007604.png`、`KK_019440.png`、`KK_091207.png`、`Alice_keiyuu.png`、`Jeanne V1.11.png`、`[Card] March_7th_keiyuu.png`、`kke re刻晴 abmx修复.png`。

### 结果

| 环境 | 做卡 | `recorded == closed` | `gaps` | `game_reads` | 与 live 相同 |
|---|---|---|---|---|---|
| 完整本机库 | 7/7 | **7/7** | 0 | 0 | 0/7 |
| OKGameOnly | 7/7 | **7/7** | 0 | 0 | 2/7 |
| OKCleanYvonne（没跑完的还原） | 7/7 | **4/7** | 0 | 0 | 3/7 |

真正的验收条件——**OK 卡重开出来就是它录的那个（`recorded == closed`）、开卡不读游戏（`game_reads=0`）、没有缺口（`gaps=0`）**——在两个**完整**的库上七张全过。`kks-verify` 三个环境都是 7/7 `DIFFERENT`，也就是「库模式 == 游戏模式」在今天任何环境里都不成立，这条差异 [Docs/CHARACTER_EDITOR_PARITY_CLOTHES.md](CHARACTER_EDITOR_PARITY_CLOTHES.md) 早就写过（每个部件的 `_OKShaderState`／`_OKShaderCull`／`_OKShaderOutline`／`_OKShaderQueue`／`_OKShaderZWrite` 与 `_GlassRamp`：CLI 的库模式不套 `shader_states.json`），不是这条线造成的。

### 查清楚的三件事

1. **乾净环境第一个撞到的是闸，不是卡**：两个乾净 clone 的 `kks-verify` 一开始全是 `LIBRARY_ERROR`——「資源包沒有 mod 索引」。闸挡得对，讯息也讲明了要什么（`--oklib mods-index`）。但**那行指令以前会写出这台机器没有的 `D:/KoikatuSunshine`**：开卡路径上的闸不知道游戏在哪（`oklib::activate` 传 `None`），就回退到一个写死的路径，贴上去只会换到第二个错误（`game_root missing abdata`）。已修成 `OK_GAME`／`OK_GAME_ROOT`，两个都没有就写 `<遊戲目錄>`；测试 `the_rebuild_line_never_invents_a_game_directory`。
2. **两边 digest 不同不是这条线改坏的**：抽样 60 个两个库都有的模型 id，**56 个档案内容不一样**（转换程式与来源安装都不同）；完整库另外多 56 个第三方 mod 的模型（`--oklib needs` 量过：Alice 那张在乾净库要现场读 14 个 zipmod，完整库一个都不用读）。所以环境之间的差异是「库里有没有、转得一不一样」，和卡片层的验收无关——那一层两边一致。
3. **还原跑到一半的库会悄悄做出开不回原样的卡**（我们真的漏了）：Yvonne 那份少了 `shader_states.json`、`anims/`、`paired/`、`h/`、`studio_items.json`，闸照样放它过，做出来的七张卡有**三张 `recorded != closed`**（而且 `gaps=0`、`game_reads=0`，所以不是缺件，看不出来）。加了闸的 `restore_incomplete`：本机转出来的库（有 `converted.tsv`）少了还原会产生的那几项就报出来，列出少哪几项，指到 `Saved/OriginalData/restore.log` 与 `--only <步骤>` 重跑。**是注意级，不是挡下**——只带程式的出货包本来就不含动画与 Studio 那几块，闸分不出来。测试 `a_half_finished_restore_is_noticed`；实测对 Yvonne 报出来、对两个完整的库不报。

**量过排除的两个猜法（别再走一遍）**：
- 缺 `shader_states.json` 不会让 `recorded != closed`——在 OKGameOnly 把它移走再做卡，digest 一模一样（也就顺便证实 CLI 库模式真的不套它）。
- 没有来源记录的模型不是 digest 差异的原因——完整库有 48 个这种模型（`shared-ignore` 说 `without_source=39`，都不在排除清单里），把它们全列进 `models/.gitignore` 再做 Alice，digest 不变。

Yvonne 那三张为什么开不回去，**没有继续追**：那份库本身就是没跑完的还原，不是能当对照的环境；要追就先把还原跑完。

顺手做的：完整库的 `models/.gitignore` 是 11-04 产生的，按 AGENTS 用 `--oklib shared-ignore` 重产生了一次。排除的 21 个 id 和旧档完全一样，所以只是把 3988 行的旧清单换成当下的 29 行，开卡行为不变。

### 真正的乾净基线还没有

`C:\portable\OKGameOnly`（11-04 的程式转的）与 `F:\OKCleanYvonne`（还原没跑完）都不能当 digest 的基线——[Docs/CHARACTER_EDITOR_PARITY_CLOTHES.md](CHARACTER_EDITOR_PARITY_CLOTHES.md) 也这么写过。要有一份就得在当下 HEAD 的 clone 跑

```
.\Tools\lua\lua.exe Tools\original_data.lua restore --game D:/KoikatuSunshinezz
```

1～3 小时、8 个执行绪、几十 GB，而这台机器 C／E 两组同时在用，所以这次没跑。卡片层的验收（上面那张表）不等这份基线也成立。

## 兩個查過是**假警報**的，別再追

### `skip dummy hair id=990 cat=101 Twilek Head` 不是部件掉了

11-27 記下「另一方 mod 做的髮型在子女身上被當 dummy 跳過，這條本身是錯的」。11-28 量下去，**那條記錯了**：sideloader
的解析找得到（`enimaroah.TwilekHead` / `Twilek Head` / `ChaFileHair.HairBack` / slot 990 / cat 101），它指到的清單
條目是 **mod 自己寫的 `p_dummy` 列**，不是查不到後退回原版：

```text
ID ,Kind,Possess,Name,MainManifest,MainAB           ,MainData,SetHair,ThumbAB          ,ThumbTex
990,0   ,1      ,None,abdata      ,chara/etc.unity3d,p_dummy ,0      ,chara/etc.unity3d,thumb_none
```

（`enimaroah_Twilek_Head_v1.0.zipmod` 的 `abdata/list/characustom/Twi'lek_Head-33_bo_hair_b_33.csv`。）Twi'lek 頭
是換頭的 mod，髮型槽本來就是佔位，她看得見的頭髮是飾品。原作 `ChangeHairNoAsync` 也只看 `MainData == "p_dummy"`
就跳過，所以開卡端跳過它**和原作一致**。母卡 `lan.png` 自己開也印同一行、`OKHAIRCHECK ok`（頭髮是 29845／30518
tris 的飾品），子女跟著一樣。守衛：`entries.rs` 的 `dummy_part_tests`（釘住「決定的是 MainData，不是解析的顯示名」，
免得有人又把它當 bug 去放寬比對）。

### 配種卡報 `okAb` 不等於這台機器少檔

`okAb` 是**產出當時的快照**，不是現在的事實。11-28 的例子：`UserData/okbreed/lan×luo_tianyi_2024_7001.png`／`_7002.png`
報缺 6 個部件、3–4 個 zipmod（含全盤都找不到的 `[jq][b2.3]lan_head_v1.0.zipmod`），看起來像資料遺失；實際上那兩張是
`c17bbe570`（`gamefs` 同名別名回退）與 `939e93350`（`lookup_covered` 聯集）**之前**配出來的。同一對父母、同樣的種子
重配一次，`ok_cards.lua verify UserData/okbreed` 就從「2 failed」變「0 failed」，兩張都沒有 `okAb`；父母自己一直是
乾淨的，資料從頭到尾都在卡裡。**判定缺檔之前，先用同樣的輸入重配（或 `ok_cards.lua reseal`）一次**，再去全盤找檔名。

## 資源包隨代數變大：量到的數字（2026-11-28）

一條血脈連配四代（alice × megumin → ×keqing → ×hu_tao → ×march_7th，種子 5001–5004），每代的依賴卡與 `breed-export` 出來的完整卡：

| 代 | 依賴卡 bytes | 完整卡 bytes | 包 bytes | 包裡的 record 數 | entry | zip | file | answer |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 52,081,489 | 93,521,926 | 41,435,574 | 776 | 212 | 41 | 41 | 54 |
| 2 | 52,081,989 | 104,971,443 | 52,883,798 | 983 | 273 | 53 | 52 | 68 |
| 3 | 58,747,681 | 124,868,850 | 66,115,142 | 1,188 | 298 | 62 | 61 | 74 |
| 4 | 47,665,829 | 137,632,897 | 89,960,503 | 1,514 | 335 | 70 | 69 | 79 |

- **成長是加法的，不是倍增**：完整卡每代加 11–20 MB，包每代加 11–24 MB，record 數每代加約 200–330。倍增的話第 4 代會是 93 × 8 ≈ 750 MB。等於「每多一位外來祖先，就多她那些 mod 的資源」，同內容仍然只存一份。
- **依賴卡不隨代數變大**（47–59 MB，和代數無關），文件原本的說法成立。
- 多出來的是哪一類（`pack-keys` 的 record 依 query 分，g1 → g4）：`texture_payload` 188 → 341、`skel:bone_implants` 113 → 237、`skeleton` 86 → 190、`texture_sampling_named` 75 → 144、`texture_gpu_named` 65 → 120、`meshes_for_maindata` 51 → 101。貼圖與骨架各佔大頭，比例沒變，就是整組跟著變多。
- **機制**：`breed-export` 先 `with_parents` 把祖先的包聯集起來，再交給 `remake_ok_card`；而 `refresh_edited_ok_card` 的規則是「包已經蓋得住每一套服裝就原樣留著，只重算 digest 與模型」。所以聯集從來沒有被重錄成「這張卡真正要讀的那些」。

### 有沒有浪費：量到的是「有」

新增 `OK_PACK_USED=<檔>`（`oklib.rs` 的 `note_pack_use`）：開卡時每次從**卡自己的包**答出來的 record 都記一行，格式和 `pack-keys` 的 `record` 行第 2–4 欄一樣，兩邊 `sort -u` 就能比。開服裝 0（`--oklib hair-check`）讀到的 distinct record：

| 代 | 服裝 0 讀到 | 包裡共有 | 讀到的比例 |
|---:|---:|---:|---:|
| 1 | 294 | 776 | 37% |
| 2 | 368 | 983 | 37% |
| 3 | 359 | 1,188 | 30% |
| 4 | 270 | 1,514 | 17% |

讀到的那一組，query 組成四代幾乎一樣（g1：`texture_payload` 57、`skel:bone_implants` 39、`skeleton` 35…；g4：56／53／41…）。**一個孩子不管第幾代都只有同樣那幾套服裝，需要的資源量不隨代數變多，可是她的包隨代數變多** —— 所以多出來的那些不是「開卡需要的」。

上表只開了服裝 0。為了把全部服裝算進來，新增子命令 `--oklib outfits-check <卡>...`：把每一套存著的服裝依序開一次，要求每套都開得起來**而且有可見部件**（開得出來卻什麼都沒畫，玩家看到的是隱形角色）。`strict-check` 只問卡的答案蓋不蓋得住各套服裝、`hair-check` 只開服裝 0，兩者都不讀模型，所以在它們底下 `OK_PACK_USED` 一行都不會有。這支工具本身留著用：以後要驗任何一張 OK 卡是不是真的每套服裝都開得起來都靠它。

全部 7 套服裝合起來讀到的 distinct record：

| 代 | 全服裝讀到 | 包裡共有 | 讀到的比例 | 沒讀到 |
|---:|---:|---:|---:|---:|
| 1 | 340 | 776 | 43% | 436 |
| 2 | 414 | 983 | 42% | 569 |
| 3 | 472 | 1,188 | 39% | 716 |
| 4 | 486 | 1,514 | 32% | 1,028 |

讀到的從 340 長到 486（＋43%），包從 776 長到 1514（＋95%）：**需要的量確實跟著祖先略增（混搭會用到更多來源），但遠跟不上包的成長**，沒讀到的從 436 變 1028。

### 裁法與底線（還沒動手）

方向：`breed-export` 不要留 `with_parents` 的聯集，改成**在匯出時真的開一次**（每套服裝）並把開的過程錄成一份新的包（`begin_card_pack` 那條路，原作卡封成 OK 卡時就是這樣錄的），而不是拿觀察到的 used 集合去過濾聯集。差別很重要：錄下來的是「這次開卡問到的每一筆」，少掉的那些不是被判斷成不需要，而是從來沒被問；過濾聯集則要先假設「我量到的就是全部」。

底線，一條都不能破：

1. `ok_cards.lua verify` 0 failed、`strict-check` 無輸出、**不能出現 `okAb`**。
2. **裁完的卡要在沒有遊戲、沒有 zipmod 的環境開得出來**（`ok-extract X:/NoGame --oklib …`）。那是 OK 卡的核心契約，比檔案大小重要得多；寧可少裁 10 MB，也不要讓卡從自給自足退回依賴環境。
3. `--oklib outfits-check` 每套服裝都 ok 且有可見部件。

已知的風險，動手前要處理：**「開卡讀到的」不等於「這張卡用得到的全部」**。讀卡器除了 `session::open` 還會做別的事（HairDeck 套頭髮、外觀編輯、Studio），那些路徑可能問到普通開卡不問的 record；跨機器也可能不同（卡自己的包正是「基礎庫這一份不是這個查詢的正確答案」時的退路，`okstrict::library_model`／`library_answer`）。所以錄的時候要跑一個**超集**（至少 `outfits-check` 的每套服裝加上 `hair-check` 的 HairDeck 套用），不能只錄一次服裝 0 的開卡。

還要用**既有的卡**驗一輪，不只新配的：舊卡是用舊規則封的，裁法若依賴匯出時重錄，舊卡要嘛不受影響（匯出時才重錄），要嘛得說明重新匯出後會怎樣。

### `outfits-check` 跑既有的卡（2026-11-28 的基準）

`UserData/okbreed/` 的 44 張配種卡（含依賴卡與匯出的完整卡）：`OKOUTFITSALL cards=44 failed=0`，每一張的每一套服裝都開得起來且有可見部件（log `Saved/Logs/outfits-check-okbreed.log`）。這是動手裁之前的乾淨基準：裁完要用同一條命令跑同一批卡，仍然 0 failed。

### 動手前撞到的設計岔路（2026-11-28，還沒選）

要「照實際讀到的重錄」就得在匯出時一邊**從舊的包讀**、一邊**錄一份新的包**，而現在的程式做不到這件事，不是補個呼叫就好：

- `Store::pack` 只有一個槽，`begin_card_pack` 把它換成 `Mode::Record` 的 store，而 `memo_bytes_visit` 開頭就是 `if store.mode != Mode::Replay || store.recording_pack().is_some() { return None; }` —— **錄的時候讀取路徑整條關掉**，呼叫端改去讀真正的來源（基礎庫＋遊戲／zipmod）再把讀到的錄下來。原作卡封成 OK 卡時這樣是對的，因為來源就在機器上。
- 匯出一張完整卡時，除了基礎庫，唯一的來源就是**這張卡自己的包**（那個聯集）。OK 卡的開卡是用 thread-local 的 `PackScope` 掛舊包的，`Store::pack()` 在 Replay 下也優先用它 —— 但上面那行在錄的時候先 `return None`，`PackScope` 根本輪不到。
- 所以兩條路：
  1. **重錄**（想要的）：讓錄的時候仍能從掛著的 `PackScope` 讀、並把讀到的錄進新包。改動落在 `memo_bytes_visit`／`Store::pack` 這條封卡與開卡共用的路上，是 OK 卡契約的正中心，錯了就是「卡不能獨立開」。
  2. **過濾聯集**：用一組開卡（`outfits-check` 每套服裝＋`hair-check` 的 HairDeck）觀察到的 used 集合去篩聯集。今天就做得出來，但它要假設「量到的就是全部」，而上面已經寫明那不成立（HairDeck／外觀編輯／Studio 會問別的 record；跨機器時卡自己的包正是基礎庫答不對時的退路）。

這個岔路該由管封卡契約的人選，不要順手挑一條做。量測與基準都已經就位（上面兩節），選定之後就能動手。

### 第二步的設計已經被數字定下來（2026-11-28）

`pack-keys` 的 `record`／`file`／`entry` 行加了 `bytes=`，索引裡指到模型的還加 `model=<id>`，所以「要裁的是哪一塊」可以直接讀出來（未壓縮的 payload，包本身壓完是 41／90 MB）：

| | record payload | 索引的 `Data` payload | 索引指到模型（`Model`） | 索引裡只記存在（`Present`） |
|---|---:|---:|---:|---:|
| 第 1 代 | 318 MB | 1 MB | 74 | 40 |
| 第 4 代 | 912 MB | 2 MB | 118 | 68 |

- **payload 幾乎全在 record 裡**，索引的實際內容只有 1–2 MB（清單 CSV、設定那類小檔）。所以裁的對象就是 record，索引不值得動。
- 索引**必須整份繼承**，而且不只因為小：`begin_card_pack` 會把 gamefs 的 overlay 換成一個記錄用的空 overlay，而開卡時 `overlay()` 優先用掛著的 `PackScope` 的（唯讀）—— 重錄時新的 overlay 收不到東西，所以新包的索引只能沿用舊的。
- 索引裡的 `Entry::Model(id, len)` 指到 record：**留著索引就不能把它指到的 record 裁掉**，否則走那條路的開卡會找不到東西，卡就開不起來。所以保留集合是「重錄到的 ∪ 索引指到的模型」，後者只有 74–118 個。

機制上現成的零件：`refresh_edited_ok_card` 已經在用 `open_outfits(lib, &bytes, "refresh")` 把每一套服裝都開一次，`store.touched()` 也記著這輪開卡碰過的模型；重錄只要在那組開卡之前把 `store.pack` 換成 `Store::recording_in_memory()`（不要走 `begin_card_pack`，它會連 overlay 一起換掉），開完把錄到的 record 取出來，配上舊索引寫回 `okLc`。

預期：第 4 代的 record 從 1514 降到 486（全服裝讀到的）加上索引指到的那些，包應該從 90 MB 掉到三分之一上下。做法先做成獨立的子命令（不要一上來就改 `breed-export`），這樣可以在不動既有卡的情況下量裁減幅度並跑完五條底線。

### 裁減做出來了，但先前「只用到 32%」那個數字是我量錯的範圍（2026-11-28）

`--oklib pack-trim <庫> <卡> <out>`：照開卡實際從**卡自己的包**讀到的那些保留，其餘丟掉；索引整份繼承。第 4 代的完整卡：**record 1514 → 527，卡 137.6 MB → 86.2 MB（−37%）**。

兩個必須講清楚的更正：

1. **先前 32%／43% 的 used 是用比較輕的開卡量的。** 那幾個數字來自 `outfits-check`（每套服裝各開一次，`open_original_card`）。封卡與 `strict-check` 走的是 `open_outfits`，它會把每套服裝的**每個穿著狀態變體**都組出來，讀到的是 **527** 筆而不是 486 —— 差別不大，但「要保留多少」該用後者，因為那是卡必須支援的範圍。
2. **「索引指到的模型整個留下」會讓裁減完全消失。** 索引裡 118 個 `Entry::Model` 的 id 之間擁有約一千筆 record，全留就是 1514 → 1495，等於沒裁。所以預設是「開卡讀到的」，想要保守可以用 `OK_TRIM_KEEP_NAMED_MODELS=1`（量過：沒有裁減效果）。這條之前寫成「保留集合＝重錄到的 ∪ 索引指到的模型」，按 id 保留太寬，更正如上。

另外：第一步（錄的時候讓掛著的舊包回答）**這個做法其實用不到** —— 一開始我想用「錄」來取得需要的集合，實測 recorder 會把開卡從共用庫**算出來**的東西也錄進去（1514 → 1481，等於沒裁），所以改成「照常開卡、量它從包裡讀了什麼」。第一步的改動本身是對的而且產出不變，留著不礙事，但它不是這個裁法的前提。

**裁完的卡過了底線**（全部用 `X:/NoGame`，沒有遊戲也沒有 zipmod）：
- `outfits-check`：7 套全開，**可見部件數與未裁的卡一模一樣**（67,52,50,56,55,49,50）。
- `strict-check`：無輸出、exit 0。
- `ok_cards.lua verify`：`2 cards, 0 failed, 0 outfits lack items (0 severe)`（裁的與未裁的放一起比），沒有 `okAb`。

還沒做：接到 `breed-export` 上，以及拿 44 張既有卡全部裁一遍再跑一次五條底線。

### 裁減後的卡對基礎庫有隱含依賴（一定要知道）

`pack-trim` 丟掉的是「這台機器、這個基礎庫版本下，開卡沒有從卡自己的包讀到」的那些 —— 也就是當時由**共用基礎庫**答掉的那些。別人的基礎庫版本不同（或共用資源重新產生過）時，開卡可能會問到這次沒留下來的 record，而卡看起來仍然自給自足，**直到真的在那台機器上開不起來**。

所以：

- 裁完的卡帶一個 `okTm` chunk（JSON）記下**裁減當時的基礎庫標識**（`library_identity`，內容為本、換 clone 或 checkout 不變）與 `records_before`／`records_after`。第 4 代那張：`{"library":"2587da2272bc0e7c5e5206054b064c1e","records_after":527,"records_before":1514}`。
- 開卡失敗時講得出來：`strict-check` 與 `outfits-check` 的失敗行會多一句（`trim_note`）：「這張卡的包是針對基礎庫 X 裁減的（留了 527／1514 筆），這裡是 Y」。基礎庫相同時不印 —— 那時裁減不是原因，講了只會誤導。
- `strip_ok_chunks` 把 `okTm` 和其他 OK chunk 一起去掉：從卡片資料重新封出來的卡不再是裁減過的卡，標記不該留著。

**所以 `pack-trim` 是明確的、使用者自己決定的操作，沒有接上 `breed-export`**：自動裁會悄悄發生，而代價要到別人的機器上才爆。要不要接、什麼時候接，等這工具用過一段時間再說。

### 44 張既有卡全裁一遍：只有匯出的完整卡裁得掉東西（2026-11-28）

把 `UserData/okbreed/` 的 44 張全部裁一遍（裁到 `Saved/BreedTrim44/`，不動原卡）：

- **31 張有包的全部成功，13 張沒有包（依賴卡）直接跳過，0 失敗。**
- 那 31 張合起來 700,689,821 → 671,134,993 bytes，只省 **4%**，而且省下來的幾乎全在**兩張**身上：`20_heroine_raiden_shogun×19_heroine_megumin_435080001.png` 92.1 → 76.9 MB（−15.2 MB）、`16_heroine_keqing×19_heroine_megumin_600500001.png` 45.5 → 31.1 MB（−14.3 MB）—— 那兩張正是**匯出的完整卡**。
- 其餘 29 張一筆都裁不掉（例如 `megumin×hu_tao_202.png` 整個包只有 2 筆 record —— 依賴卡本來就幾乎不帶東西）。

所以**這個工具的對象是匯出的完整卡**，不是隨便哪張卡。裁不掉的卡現在原封不動還回去（不寫 `okTm`、位元組完全相同）：把沒裁過的卡標成裁過的，既白花那幾十個位元組，又會在它哪天開不起來時給出誤導的訊息。

底線（裁完的 31 張，全部 `X:/NoGame`）：`OKOUTFITSALL cards=31 failed=0`、`ok_cards.lua verify` 回 `31 cards, 0 failed, 26 outfits lack items (2 severe)` —— 那 2 個 severe 就是基準裡那兩張洛天依卡（父卡自己缺的，見上面），不是裁出來的。
