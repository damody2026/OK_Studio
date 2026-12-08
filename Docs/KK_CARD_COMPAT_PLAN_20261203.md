# KK（Koikatsu 1）人物卡相容性計畫（2026-12-03）

目標：`D:\KKS人物卡\test` 裡 12 張卡在讀卡器裡**開得起來、而且長得對**。
參考原始碼：`F:\Koikatsu\Koikatsu1\Koikatu\kk_decomp\`（KK）、`F:\Koikatsu\Koikatsu2\KoikatuSunshine\kks_decomp`（KKS）。

## 一、已經查清楚的事（不要重查）

### 1. 這 12 張全都是 KK 卡，不是 KKS 卡
12 張 PNG 的 marker 都是 `【KoiKatuChara】` 並帶 `KKEx`（KKS 是 `【KoiKatuCharaSun】`，KKSP 是 `【KoiKatuCharaSP】`）。
清單與大小：

| # | 檔名 | 大小 |
|---|---|---:|
| 01 | `Koikatu_F_20261120232224638_体形： 少女_CCB-114.png` | 13.3 MB |
| 02 | `Koikatu_F_20261120233728712_体形： 成女_CCB-114.png` | 10.2 MB |
| 03 | `Koikatu_F_20261120234312892_体形： 筋肉大姬佬_CCB-114.png` | 26.8 MB |
| 04 | `Koikatu_F_20261120234804266_体形： 少妇_CCB-114.png` | 12.8 MB |
| 05 | `Koikatu_F_20261120235008020_体形： 很烧的某种体形_CCB-114.png` | 12.6 MB |
| 06 | `Koikatu_F_20261120235510847_体形： LOLI_CCB-114.png` | 6.7 MB |
| 07 | `Koikatu_F_20261120235733114_FOMO_CCB-114.png` | 0.4 MB |
| 08 | `Koikatu_F_20261120235925769_Kipfel_CCB-114.png` | 39.2 MB |
| 09 | `Koikatu_F_20261121000232300_体形： 母猪_CCB-114.png` | 14.2 MB |
| 10 | `Koikatu_F_20261121002733219_体形： 假小子_CCB-114.png` | 28.1 MB |
| 11 | `Koikatu_F_20261121003645572_体形： 雷霆夸张母猪_CCB-114.png` | 12.6 MB |
| 12 | `Koikatu_M_20261121000904970_LOGOS 男娘测试模_CCB-114.png` | 122.2 MB |

### 2. CLI 12 張都開得起來（exit 0），所以問題不在「開不開」
```
ok-extract.exe 'F:/Koikatsu/Koikatsu1/Koikatu' <outDir> <card.png>
```
12 張全部 `wrote manifest.json`、exit 0、沒有 `ok-extract error`。
**`X:/NoGame` 對原作卡一定失敗**（原作卡要 `abdata`），那不是 bug。

### 3. 程式裡現有的 KK 分支只有兩處
`crate::is_kk_installation()`（`lib.rs`：看 `Koikatu.exe` 在、`KoikatsuSunshine.exe` 不在）只被
`mods.rs`（manifest 的 `<game>` 名單白名單）與 `accessories.rs`（ME section）用到。
**其餘整條開卡路徑都假設 KKS**。`card.rs:2289` 讀得到 marker，但從不照 marker 分支。
C++ 那邊 `KKPng.cpp:290` 已經會分類 `EKKCardKind::KK`。

### 4. 確定的分歧 A：Unity 版本把 GPU 衣服合成整條關掉
`clothes_gpu::quality()`（`clothes_gpu.rs:109`）讀 `CharaStudio_Data/globalgamemanagers`，
而 `quality_unity()` 第 117 行 **`if !file.unity_version.starts_with("2019.4.") { return None; }`**。
實測：KK 的 `globalgamemanagers` 是 **`5.6.2f1`**（`Koikatu_Data` 與 `CharaStudio_Data` 都是），
KKS 是 `2019.4.9f1`。
所以每張 KK 卡每件衣服都印
`clothes CPU fallback key=MainTex: installed quality profile unresolved`，
整個走 CPU 退路。**這是顏色／遮罩會不一樣的頭號嫌疑，也是慢的來源。**

### 5. 確定的分歧 B：身體被換成 KKS 的 uncensor，而且是隨機挑的
每張女卡的 log 都有：
```
uncensor body guid=bp.sac_innie <- chara/oo_base_bp_sacinnie.unity3d asset=p_cf_body_00 verts=9048 (was 6821)
uncensor Penis random guid=animal42069.BPCartoonUncensor display=BP Cartoon Uncensor (candidates sorted by ...)
Penis o_dankon guid=animal42069.BPCartoonUncensor ... verts=282
```
這是我們共用庫（KKS 來源）的 BetterPenetration 身體，不是這張 KK 卡自己選的。
**女卡被掛上 `o_dankon`**，而且 `random` 兩個字本身就不該出現在開卡路徑上。
KK 的 UncensorSelector 設定與 mod 在 KK 安裝裡，卡自己的選擇在 `KKEx`。

**更正（B 線 2026-12-04，拿原作探針的 renderer 清單核過）：`6821 → 9048` 不是症狀，別拿它當證據。**
原作 KK 的 `o_body_a` 頂點數**每張卡都不同**：c01／c03／c05／c07／c08／c09／c11 都是 **9048**，
c02 8681、c04 8954、c06 8954、c10 9007、c12（男）8302。所以 9048 在 c01 上**和原作一樣**。
這條分歧真正的證據只有兩樣：身體來源是 KKS 庫的 `bp.sac_innie`（不是這張 KK 卡自己選的），
以及**女卡身上有 `o_dankon`**（原作 12 張都沒有，男卡 c12 也沒有）。

### 6. 確定的分歧 C：材質是 KK 的 Shader Forge，不是 KKS 的 xukmi
`face material=cf_m_face_00 shader=Shader Forge/main_skin rimV=… faceNormal=None`。
`lib.rs` 的 `toon_clothes_unlit()` 認得 `main_opaque|main_clothes|main_item|main_emblem`，
所以部分有處理；但 `faceNormal=None`、`ColorMask cf_dummy_mc <- 402 for o_tang / cf_O_canine / cf_O_tooth`
（每張卡 5~6 次）表示有貼圖槽是用 dummy 補的。**要畫面證據才知道哪些真的錯。**

### 7. 確定的分歧 D：頭髮目錄查不到
每張卡都有 `hair slot 990 cat 101 not in catalog`（或 517），外加
`skip dummy hair id=0 cat=102/103/104`。以及每張卡 12 次
`external mesh file archive:/cab-…: no guid`。

### 8. 缺的第三方 mod 不是我們的 bug（但要降級得像原作）
`item missing` 總共 ~220 行，去重後是這些 GUID：
`com.DeathWeasel.AccessoryHairFront`、`cm3d201`、`aa001`、`aahair001`、`com3d2.hair`、
`yamadamod.acchairP`、`yamadamod.acchairF2`、`yamadamod.hairBArrange`、`yamadamod.nohairB`、
`yamadamod.accprim`、`enimaroah.TwilekHead`、`[RoastDuck]Kipfel_headmod`、`pandaman_snekers`、
`nashi.HalfOffPantyhose`、`com.nep.magesstuff`、`[OoOoO]wwZanni`、`Evaan.Persona3.Mod`、
`xne_sk80p`、`[Makise]Nv`。
已查：`F:\Koikatsu\Koikatsu1\Koikatu\mods`（87 個）與
`F:\Koikatsu\Koikatsu2\KoikatuSunshine\mods`（54 個）都沒有這些。

**更正（2026-12-04，我原本寫「機器上也沒有別的 KKS mods 樹」是錯的）**：
`D:\KoikatuSunshinezz\mods` 有 **7351 個 zipmod**（我先前寫 7386 是數錯的：`Get-ChildItem -Include *.zipmod,*.zip -Recurse` 多算了，照 `-Filter *.zipmod` 數是 7351，和索引的 7351 一致），而且上面那串裡有幾個就在裡面
（`acchair` 9 個、`Twilek` 1 個、`Persona3` 1 個、`sk80` 1 個）。那是一棵 **KKS** mods 樹，
拿給 KK 卡用本身就不對（`mods.rs` 照 manifest 的 `<game>` 過濾就是為了這件事），
但**讀卡器開這些卡時到底有沒有讀到它，要有證據才能講**。

→ 要做的不是找 mod，是**確認原作在同樣缺 mod 時怎麼降級，我們就怎麼降級**，
並且在讀卡器把缺的 GUID 列給使用者看（不要默默丟掉部件、更不要默默拿同號部件頂上）。

## 一之二、B 線 2026-12-04 的畫面對照結果（commit `16d4b62e1`，F 樹本機）

證據（原尺寸三聯圖：原作｜讀卡器經 OK 基礎庫｜讀卡器走 KK abdata）：
`F:\OpenKoikatsu\Saved\Tests\KKReaderKK1204\triples\CardNN.{full,head,torso,back}.png`；
原作側資料 `F:\OpenKoikatsu\Saved\Tests\KKShotCoord12\CardNN.coord.tsv`、`CardNN.parts.tsv`、
`kk_missing_per_card.tsv`。工具：`Tools/GamePoseProbe/KKCardShot.cs`、`Tools/kk_reader_shots.lua`。

1. **路由（最高優先，A 線的 CLI 修正在讀卡器裡看不到的原因）**：
   `oklib::open_original_card`（`oklib.rs:2093`）只要 `OK_BASE_LIBRARY` 有 `oklib.json`，
   **KK 卡也走 KKS 基礎庫**，不看 marker、不看 KK 遊戲根目錄。
2. **缺 mod 降級不一致**：01–06、09–11 在原作裡全裸 — 9 個服裝槽 `nowCoordinate` 全 0，
   `panst` 載入時被改成 `99999999`（卡原始 bytes 裡沒這個值）再退回 0。
   讀卡器兩條路由都畫出 `cat 110 id 2`「スパッツ」。
3. **頭髮**：原作 4 個頭髮槽都退回 id 0 並**畫出** KK 預設 `cf_hair_idol_b_*`（橘色長髮）；
   我們 `skip dummy hair id=0`，缺 mod 的 back hair 990 也不畫 → 光頭。
   原作的語意是「缺了退回 id 0 **並畫出來**」。
4. **我們一個缺 mod 都沒報**：原作 Sideloader 每張報缺的 GUID 比上面第 8 條多很多
   （01 號就多了 HeadMod、`[Frostation] Skin Tight Suit Pack`、`8246asdf.GS_UpperEye`、
   `moderchan.CharamakerSupportMOD`、`kks.backport.clothes`、`A-fan.Nipples` 等），
   我們的 log 一個都沒報缺 → **等於拿別的東西頂上了**（KKS 庫或原版同號部件）。
   這條和第 2、3 條是同一個成因。
5. 08 號：~~外鞋 id 22 原作是深棕皮鞋、我們是灰球鞋~~；胸前多一塊白布（bra id 3，原作被上衣蓋掉）。
   **更正（B 線 2026-12-04，已定案，commit `65c794f4c`）：原作 08 號沒有鞋。**
   `Card08.coord.tsv`：`shoes_inner` id 0、`shoes_outer` id 22；`ct_shoes_inner` 是 **active 但底下
   沒有任何 renderer**（active ≠ 畫得出東西），外鞋 `o_shoes_cheershort` 是 inactive。
   被當成「深棕皮鞋」的其實是**深色短襪 `o_socks_ankle`**（socks id 14，active），過了 Studio 調色
   偏紫棕；原尺寸裁圖對照 `F:\OpenKoikatsu\Saved\Tests\KKShotCoord12\Card08.feet_check.png`
   （左調色後、右調色前）。**所以沒有 `shoesType` 以外的另一條路**，A 線「一之五」的推理成立。
   12 號（男）：原作有黑長髮和白球鞋（inner id 201），我們沒頭髮、沒鞋，還多一個 `o_dankon`。
6. 讀卡器經基礎庫時臉／皮膚偏白（臉像一塊白面具）；走 KK abdata 時接近膚色，但臉和身體有接縫。

尚未做：分區量測與 A-vs-A 噪聲底等 A 線改完再做（現在差的是整件部件有沒有，數字沒意義）；
07 號（Q 版）取景還偏。


## 一之二之二、更正：開卡時沒有讀那棵 KKS 樹（B 線 2026-12-04，commit `6497864e5`）

A 線先前講的「KK 卡的 GUID 被拿 KKS 樹的 archive 回答了」**對開卡路徑不成立**，不要照那個模型去修。
B 線的執行時證據：

- `guid_archive`（`modsindex.rs:454`）**只在這次開卡的視圖裡挑候選**，再接到這次的 mods 目錄上。
  KK 路線的視圖是 KK 安裝的 mods（86 個）加卡片目錄（`oklib.rs:2184` `with_zipmods_view`），
  所以那棵 KKS 樹的檔案挑不到。
- c08 是那個行程的第一張卡，`enimaroah.TwilekHead` **在索引裡有**，照樣印 unanswered。

KKS 的東西是**建庫時**進來的，不是開卡時讀樹：基礎庫的 `mods_index.db` 就是從那棵樹建的
（`meta.mods_dir=d:/koikatusunshinezz/mods`，7351 個 archive），`スパッツ`（cat 110 id 2）來自
**KKS 的 list**（經基礎庫，KK 根本沒有這個 id），`kks.backport.clothes` 在
`Tools/base_library_shared_mods.txt` 裡、建庫時就轉進基礎庫了。

另一條更正：「讀卡器一個缺 mod 都沒報」只對 CLI 成立。讀卡器開卡時有印
`OKMODS unanswered guid: … (library index; the tree is never walked on an open)`，c01 印了 17 個
（＝原作報缺的 18 個減掉 `kks.backport.clothes`）。

**再更正（B 線 2026-12-04，commit `13d4c4277`）：上面那句「每個行程只在第一張卡印」也是錯的，
而且「索引有沒有被用來回答」A 線和 B 線兩邊都對 —— 是兩條路徑。**

- `OKMODS unanswered` 不是每行程第一張卡，是**每行程總共 20 行的上限**
  （`modsindex.rs:594` 的 `SAID < 20`，在 `ok-extract`）。c01 一張就把額度用光；同一個 GUID
  每次開卡都會再印一次。那只是 log。
- 真正逐張卡、給使用者看的是 UE 的 `CheckAbsentMods`（`OKGalleryWidget.cpp:2753`）：結果進
  Inspector 與畫面通知，字走文字表、掛了 `OKBusy`。實測同一行程連開 c01／c02／c08，
  三張都印 `OK absent mods: 1`，畫面顯示「已載入3D，但缺少 1 個 mod」。
  **所以「每張都要報、要進 UI」本來就成立，不用另做。**
- 問題在**內容**：遊戲目錄指 KK 時 c01 只列 `pandaman_snekers` 1 個（原作報缺 18 個），
  c08 只列 `Kipfel_headmod` 1 個（原作 4 個）。這份清單走
  `oklib::card_absent_mods`（`oklib.rs:2130`），**是被 KKS 樹建的庫索引回答了**；
  可是同一次開卡「畫圖」那條路徑上，`TwilekHead` 等照樣 unanswered。
  → A 線量到的「索引回答了 GUID」對的是**缺件清單**那條路，B 線量到的「開卡沒用到 KKS 樹」
  對的是**畫圖**那條路。兩條都真。
- **待確認**：`c80da88dc` 的 `without_library` 有沒有連 `card_absent_mods` 一起關掉。
  判法：改後讀卡器開 c01，`OK absent mods` 應該是 13 而不是 1。

B 線順手加的診斷：`CheckAbsentMods` 原本在世代或卡片不符時靜默 return，現在會印
`OK absent mods: dropped for <卡> (<原因>)`。12-04 00:04 那輪四張 KK 卡一行結果都沒有、
這次重現不出來，所以留這行給下次查。**它的反面測試沒做成**（MCP 的 open 要等載入完成才回，
檢查 1～2 秒就先回來，連開三張觸發不到丟棄），所以這行只是診斷，不是守門。

**使用者會踩到的風險（B 線 2026-12-04 已用使用者自己的預設設定實測改前行為）**：
遊戲目錄指 `D:/KoikatuSunshinezz` 時開 c01、c02 都照樣「已載入3D」，缺件只列 `pandaman_snekers`，
**16 個 GUID 真的被 KKS 樹的 mod 回答，畫的是錯的東西而且不報錯**。
`c80da88dc` 之後應該明確失敗，要等 F 樹拿到那個修正才能實測改後。

這台機器讀卡器的使用者設定遊戲目錄是 `D:/KoikatuSunshinezz`（7351 個 zipmod）。
使用者用預設開 KK 卡時走的就是 KKS 安裝。`c80da88dc` 之後這種組合應該明確失敗而不是畫錯的東西，
**要用使用者自己的預設設定實測確認一次**。

## 一之二之三、KK 有兩個鞋槽（B 線 2026-12-04）

- 原作 Studio 畫的是**內鞋**（07 號 `shoes_inner` id 2 上履き，外鞋物件 inactive；12 號 id 201）。
  我們把它畫成外鞋（08 號 id 22 就變成ハイカットスニーカー），內鞋不畫。
  **更正（A 線 2026-12-04，查 `kk_decomp`）**：B 線原本推測「KK 有內鞋 cat 112、外鞋 cat 113 兩個槽、
  KKS 只有一個」，那不對 —— **兩個鞋槽都是 cat 112**（`ChaControl.cs:8372`／`:1575`）。
  真正的成因是 `shoesType` 的預設值取了 KKS 的 1，而 KK 的 `ChaFileStatus.Init()` 是 0；
  已改成按卡的 marker 取。
- 07 號臉上的黑框是 4 顆 `O_nosetama`（原版配件 type 123 id 26）擺成的，我們沒畫。
- 07 號原作後髮是 id 0 的預設長髮，我們只有前髮。
- 07 號的取景規則沒錯（展臂寬、肩到腳的高度兩邊都差 5 像素內），是原作這張卡**離地約 8.5 cm**
  （同規則下我們的腳低 95 像素）；另有一組腳底對齊的版本。
  證據 `F:\OpenKoikatsu\Saved\Tests\KKReader07Feet\triples\Card07.full_zoom.png`。

基準表：`F:\OpenKoikatsu\Saved\Tests\KKCompatBaseline\kk_baseline.tsv`（12 張各一行，重跑用
同目錄的 `kk_baseline.ps1`；含原作資料，只留本機）。

## 一之三、路由已修（A 線 2026-12-04）

**现在的行为**：`oklib::open_original_card` 先问「这张卡是哪个游戏的」（卡 PNG 后面的 marker，
`card::card_is_kk`，`【KoiKatuChara】` 精确相等；`CharaSun`／`CharaSP` 都含有 `KoiKatuChara`，
所以不能用子串），再问「这个基础库是哪个游戏的」（`oklib.json` 新增的 `game` 栏位，
`convert` 写入）。不是同一个游戏时**不走基础库**，改从这张卡自己的安装开卡。

**一并关掉库的后门**：store 与 gamefs 在两次开卡之间是留着的（`ensure_library`），
gamefs 的 Replay 还会用库录好的索引回答档案读取，`modsindex::serves` 也可能拿库的 GUID 索引
去回答另一棵树的 GUID。所以外来卡那条路径用 `without_library` 把 store、gamefs、fallback 与
narrow view 一起关掉，开完再 `ensure_library` 装回去（同一个处理程序前后都还要开本家的卡）。
`card_absent_mods` 同样处理：外来卡的缺 mod 清单改问安装，不问库。

**没有第三条路**：卡是 KK、但游戏目录指着 KKS（或根本没有 `abdata`）时，不是「将就用 KKS 的资料」，
而是明确失败并讲清要把 `设定 › 游戏目录` 指到哪个安装——拿另一个游戏的 id 列表作答正是画错衣服的成因。
未标记 `game` 的旧库是**不对称**处理：本家（KKS）卡照旧走库（否则每一次普通开卡都掉到安装去），
KK 卡不走。重跑一次 `convert` 就两边都精确了。

**守门（三个案例，都实跑）**：`--oklib outfits-check`，`OK_BASE_LIBRARY` 指着 `base_v1`：

| 案例 | 结果 |
|---|---|
| KK 卡 + KK 安装 | exit 0，log 写明 `Koikatsu 1 card from the installation at F:/…/Koikatu`，7 套服装都有可见部件 |
| KKS 卡 + KKS 安装（反面测试） | exit 0，照旧 `original card from the OK base library`，可见部件 52,48,50,53,79,50,51 与改前相同 |
| KK 卡 + KKS 安装（反面测试） | exit 1，明确报错指名要改游戏目录，**不画**任何东西 |

12 张全跑：12/12 exit 0、12/12 走安装、0 张走库，每套服装都有可见部件。
单元测试 `oklib::library_game_tests::a_library_answers_its_own_game_and_refuses_the_other`
把两个方向都钉住（本家卡仍要被回答，否则守门就只是「全部拒绝」），并且钉住
「`game` 栏位写坏（`koikatsu` 这种）＝没有答案」与「stamp 不能把 marker 原有栏位弄掉」。

**第 4 条「我们一个缺 mod 都没报」**：库的 `mods_index.db` 里**有**这些 KK 卡要的第三方 GUID
（实测 `enimaroah.TwilekHead`、`aahair001`、`yamadamod.acchairP` 都在里面，`pandaman_snekers`
不在）。**这只是索引档的内容**：这笔是直接 `Select-String` 查档案，没有跑任何会取档的路径，所以它
不能当成「开卡时用它回答了」——我先前那句「经由库的索引，有」是加上去的因果，已撤回（B 线用改前的
读卡器 log 反过来量，这三个 GUID 开卡时都印 `OKMODS unanswered`，见「一之二之二」）。
缺 mod 没被报出来的实际原因是走库时拿了 KKS 的 list（スパッツ 那个 id KK 根本没有），加上
`push.rs` 的 vanilla stand-in 把同号的原版件穿上去，所以槽位看起来是满的。
改完之后同一张 c01 报出 13 个 GUID 缺（`enimaroah.TwilekHead`、`pandaman_snekers`、
`aahair001`、`com.DeathWeasel.AccessoryHair*`、`[Frostation]`、`yamadamod.*`…），
12 张分别报 1～22 个。

注意：`F:\Koikatsu\Koikatsu1\Koikatu\mods` 只有 **86 个** zipmod，而这些卡要的
`acchair`／`Twilek` 之类在 `D:\KoikatuSunshinezz\mods`（7351 个）里 —— 这些 KK 卡是在另一棵
装满 mod 的 KK 树上做的，现在这台机器上没有那棵树。所以第 2、3、5 条的「缺了要怎么降级」
就是接下来要照原作做的事（退回 id 0 **并画出来**），不是去找 mod。


## 一之四、原作缺 mod 时到底填什么（kk_decomp 读出来的，A 线 2026-12-04）

两段程式合起来才是完整语意，缺一段就会得到我们现在的错误行为。

**第一段：Sideloader 把 id 改掉**（`UniversalAutoResolver.ResolveStructure`，
`kk_decomp/plugins/KK_BepisPlugins/Sideloader/Sideloader.AutoResolver/UniversalAutoResolver.cs:968`）：

- 解析得到 `LocalSlot` → 用它（mod 装着）。
- 否则若 `InternalDataList[category]` **有**这个存着的 id：取那笔的栏位 30，去掉 `chara/`、
  `.unity3d`、`<Category>_`、`/`，剩下的字串
  - **能 parse 成整数** → `ShowGUIDError` + `SetMethod(structure, 99999999)`（＝这个部件没了），
    除了 CustomScene 里 `KeepMissingAccessories` 开着的配件改成 id 1；
  - **不能 parse** → `Missing mod detected but matching ID found`，**保留原 id**（＝真的穿同号那件）。
- 列表里连这个 id 都没有 → 同样 `ShowGUIDError` + 99999999。

原版部件的栏位 30 长得像 `chara/co_top_00.unity3d`，剩下的是 `00`，**是数字** —— 所以
「缺 mod 而它的 id 刚好撞上一个原版部件」这一类，原作是**把部件拿掉**，不是穿那件原版的。
我们 `push.rs:825`（`outfit_gaps::report_vanilla_stand_in`）正好相反：
`vanilla stand-in part=stand-in cat=110 id=2 guid=[Frostation] Skin Tight Suit Pack
source=vanilla:スパッツ why=mod not installed, the vanilla item of the same id is worn instead`
—— B 线拍到的那条スパッツ就是这一行。

**第二段：ChaControl 载入时的退回**（`Assembly-CSharp/ChaControl.cs`，
`LoadCharaFbxDataAsync:8649`）：

```
work = GetCategoryInfo(category)
work 空 → 什么都不画
id 不在 work 里：
    defaultId == -1 → 什么都不画
    id != defaultId → 试 defaultId
    还是没有 → 试 0
    还是没有 → 什么都不画
id 在 work 里，但 category 是 105／107 且性别不合 → 同样退 defaultId、再退 0
```

载入完还会把实际载到的 id 写回卡（`fileHair.parts[kind].id = listInfoBase.Id`）。各槽给的 `defaultId`：

| 槽 | 呼叫处 | defaultId |
|---|---|---|
| 头发 b／f／s／o1／o2 | `ChangeHairAsync:7000` | `{0, 1, 0, 0, 0}` ← **前髮是 1，不是 0** |
| 上衣 105／下装 106 | 7252／7752 | 0 |
| 胸罩 107（上衣子部件走 `defaultId[2,3]` 表） | 7867／7498 | 0 |
| 内裤 108／手套 109／裤袜 110／袜子 111 | 8043／8138／8223／8318 | 0 |
| 鞋 112 | 8422 | `defID` |
| 配件 | 8595 | **-1 → 什么都不画** |

所以原作的语意是：**缺了的服装与头发退回该槽的 default（头发前髮 1、其余 0）并画出来，配件直接不画**，
而「缺 mod 撞上原版同号部件」是把部件拿掉（99999999）再走这条退回，不是穿那件原版的。

→ 下一步（第 2、3、4 条）：`push.rs` 的 vanilla stand-in 改成照上面第一段判栏位 30，
`skip dummy hair id=0` 改成照第二段退回并画出来，并且把缺的 GUID 列给使用者看。


## 一之五、降級三條已改（A 線 2026-12-04）

照「一之四」讀出來的語意改，三條都附反面測試。

**1. 缺 mod 撞上同號原版件 → 拿掉部件，不是穿那件原版的。**
`list::id_is_a_vanilla_coincidence` 照 UAR 的欄位 30 判法；`push.rs::lookup_entry` 不再穿上同號原版件，
改報 `missing mod part`（走 `outfit_gaps::empty_slots()` 同一個通道，讀卡器拿得到）。
`vanilla stand-in` 只剩真正該保留 id 的情形（欄位 30 不是原版形狀那一類）。

**2. 頭髮查不到 → 退該槽的 default 並畫出來**（前髮 cat 102 是 1、其餘 0），缺的 GUID 照樣報。
c01 的 back hair 990（`enimaroah.TwilekHead` 沒安裝）現在畫 `cf_hair_idol_b_*`，和原作同一頭髮。

**3. 鞋子：`shoesType` 照卡自己的，預設值取該遊戲的。**
`unity::requested_shoes_type()` 不看卡、一律回 1，所以 KK 卡拿**外鞋**的 id 去查那份兩槽共用的
112 列表。改成 `card::worn_shoes_type`：KKS 卡一律外槽（它的載入結尾強制 1），KK 卡用卡自己存的值、
沒存就是 KK `Init()` 的 0。開卡現在每次印一行
`shoes slot N (KK/KKS: saved shoesType …, inner id …, outer id …)`——「穿的是哪一隻」從畫出來的部件
看不出來（同一個 category），沒有這行就只能猜。

### 量過之後回退的：「id 0 不是空槽」那一刀

`select_card_clothes` 的 `resolve.is_none() && cid == 0 → return None` 看起來該拿掉（原作是載入
id 0 那一列、畫出它是什麼，「なし」是那一列自己 `p_dummy`）。實際改掉之後**12 張 KK ＋ 11 張 KKS
卡一個部件都沒有多出來**：兩個遊戲服裝類的 id 0 那一列都是なし／`p_dummy`，既有的 `is_dummy_part`
本來就會跳過，所以那個捷徑和原作等價，而每個空槽多一次查詢是開卡路徑上的成本。已回退。
**要是哪天出現 id 0 真的是一件東西的分類（或哪個 mod 註冊了 id 0），要改的就是這一行。**

### 還要 B 線確認的一條（08 號的鞋）

改完之後 08 號**兩腳都沒有鞋**，而計畫第 5 條寫原作是深棕皮鞋。我這邊量到的是：
`shoes slot 0 (KK: saved shoesType 0, inner id 0, outer id 22)`——卡自己存的 `shoesType` 是 0，
所以原作畫的是**內槽**，而內槽的 id 0 在 KK 的 112 列表裡是なし。按原作的規則 08 號就是沒有鞋。
那雙深棕皮鞋是不是你把我們畫錯的灰球鞋對過去才記成原作有鞋的？請拿 `Card08.coord.tsv` 看
`shoes_inner`／`shoes_outer` 兩個 id 與原作實際畫出來的物件（`ct_shoes_inner` 是不是 active）
再回一句；要是原作真的畫了鞋，那是 `shoesType` 以外還有一條我沒對上。

12 張 KK 卡：12/12 exit 0、12/12 走安裝、0 張走庫；每張報出的缺 GUID 從 0 變成 1～38 個。
11 張 KKS 原作卡（第 12 張檔名含 `[`／`]`，`Copy-Item` 當通用字元沒複製到）：全部 exit 0，
`missing mod part` 只在 2 張各觸發 1～2 次，頭髮退 default 一次都沒觸發，Alice 的可見部件
逐項仍是 52,48,50,53,79,50,51，而且有正面證據走的是庫
（`original card sees 56 archive(s) of mods/ besides the shared mods`）。


## 一之六、缺件清單的口徑，與 18 對 13 的差（A 線 2026-12-04）

**兩個數字回答的是兩個問題，兩邊都不是錯的：**

| 來源 | 問的是什麼 | 範圍 | c01 | c08 |
|---|---|---|---|---|
| `oklib::card_absent_mods`（讀卡器畫面上那條，`ok_card_absent_mods` → `CheckAbsentMods`） | 這張卡**點名的 mod**，哪些這台機器一個 zipmod 都沒有 | **整張卡**的 sideloader resolve 清單（所有服裝、所有槽，與現在穿哪一套無關），扣掉遷移過的舊 id 與 UncensorSelector 部件（`modsindex::classify`） | **18** | **4** |
| 開卡的 `item missing` 行（`outfit_gaps::report_empty_slot`） | **這一套服裝畫不出來的部件**，各自缺在哪 | 只有這次開的那套、而且只有真的要載入的槽 | 13 | 3 |

原作 Sideloader 對 c01 報 18、c08 報 4，和 `card_absent_mods` **逐項相同**（實測
`--oklib absent-mods`，新增的子命令，2026-12-04）。所以：

- **給使用者看的就是 `card_absent_mods` 這條**，它的口徑本來就和原作一樣（整張卡、點名的 mod），
  不用改。結案條件「缺件與原作在同樣缺 mod 時一致」用這條判。
- 開卡那 13 行是**另一個問題**的答案（哪個槽畫不出來），本來就會比 18 少：非當前服裝的槽不會載入，
  同一個 mod 被多個槽點名也只算一次槽。拿它和原作的 18 比是比錯對象。
- **這條在修路由之前是壞的**：讀卡器開 c01 只列 1 個（`pandaman_snekers`）、c08 只列 1 個，因為
  `card_absent_mods` 走的是庫的 GUID 索引，而那份索引是從 KKS 樹建的，於是 16 個 GUID 被「回答」掉了
  （B 線 `13d4c4277`）。`c80da88dc` 的 `without_library` 連這條路一起關掉，所以現在是 18／4。
  **這是「索引回答了 GUID」那個量測真正命中的路徑**：它對的是缺件清單，不是畫圖。

### 順手修掉的：`OKMODS unanswered` 的 20 行上限是每個行程一次

`modsindex::refuse` 的 `SAID < 20` 是**行程級**額度，c01 一張就用光，同一個行程後面的卡一行都不印
——看起來就跟「這張卡沒有別的要報」一樣，B 線被它誤導過一次。改成每張卡重設
（`begin_card_refusals`，由 `extract` 在 `outfit_gaps::begin_card` 旁呼叫），而且額度用完時印一行
「這張卡只列 20 行，其餘只計數」、下一張卡開始時印「上一張還有 N 個沒列」。
單元測試 `modsindex::the_refusal_budget_is_per_card_and_says_how_many_it_swallowed`
（含反例：沒超過額度的卡不准印那行）。**額度用完要說出來，不能安靜地變成「沒有了」。**


## 一之七、KK 卡的 Status 區塊：那個遊戲自己不讀，所以我們也不讀（A 線 2026-12-04）

**grep 的結果（協調者指定的判法）**：`kk_decomp` 裡 `LoadCharaFile(` 的每一個 overload 都是
`noLoadStatus = true`（`ChaFileControl.cs:478`／`486`／`492`，底下的 `ChaFile.cs:143`／`155`／`161`），
而 `ChaFile.cs:255` 只有 `!noLoadStatus` 才去讀 `ChaFileStatus.BlockName` 那個區塊。整個反編譯的遊戲裡
**只有一個呼叫點傳 false**：`Studio/OICharInfo.cs:251`
（`charFile.LoadCharaFile(_reader, noLoadPng: true, noLoadStatus: false)`）——那是從**存好的 Studio
場景**位元流裡讀角色，不是從卡片讀。

→ **在 KK，人物卡的 Status 區塊是寫了不讀的死資料。** 照它畫等於自己發明一個那個遊戲任何入口都不會
產生的畫面，沒有人能驗。所以 KK 卡的 Status 區塊整個不讀（`parse_card_bytes_mode_cached` 的
`"Status" if card_is_koikatsu_1` 分支），每個 status 欄位停在「區塊不存在」的值，那正好就是
`ChaFileStatus.MemberInit()`（`ChaFileStatus.cs:106`：`shoesType` 0、`clothesState` 全 0＝全部穿著、
`showAccessory` 全 true、眼睛／嘴型 ptn 0、`tearsLv` 0、`siruLv` 全 0），也就是 **KK CharaStudio 加
這張卡時使用者看到的樣子**，而那是我們唯一拿得到的原作對照（Studio 加角色走
`AddObjectFemale.cs:48`／`AddObjectMale.cs:15`，同樣沒傳 `noLoadStatus`）。

這不只鞋：**鞋槽、衣服穿脫、配件顯示、眼睛那些全是同一個問題**，所以一起照 Init。
`OK_SHOES_TYPE` 留著當逃生口（要驗「照卡存的值」長什麼樣時用它）。

**Sunshine 不變**：它會讀那個區塊，讀完再把 `shoesType` 強制回 1（kks_decomp
`ChaFileStatus.cs:231`），所以 KKS 卡照舊讀、照舊外槽。

### 這一刀的影響（量出來的）

| 卡 | 改前 | 改後 | 原作（Studio） |
|---|---|---|---|
| 12 號 | `shoes slot 1`（卡存 1 → 外槽 → 外鞋是沒安裝的 mod → なし → 沒鞋） | `shoes slot 0` → 內鞋 **id 201** | 內鞋 id 201 ✔ |
| 07 號 | `shoes slot 0` → 內鞋 id 2 上履き | 不變 | 內鞋 id 2 ✔ |
| 08 號 | `shoes slot 0` → 內槽 id 0＝なし → 沒鞋 | 不變 | 沒鞋 ✔ |

（12 張與 11 張 KKS 的逐項數字見下方「量測」一段。）

### 連帶修掉：靜態備援繞過了路由閘

讀卡器在 session 開卡失敗時會退到舊的 CLI 靜態抽取（`OKGalleryWidget.cpp:2569–2578`
`FinishPreparedPreview` → `OKExtractCard`），那條路沒經過 `open_original_card` 的 marker 判斷，
於是**路由的明確失敗被翻成「已載入3D」並畫出錯的角色**（B 線 2026-12-04，使用者的預設遊戲目錄
`D:/KoikatuSunshinezz` 開 c01／c12）。Rust 這一半：`oklib::refuse_card_of_another_game` 掛在
`extract_session` 入口，所以 `ok_extract_card_outfit`／`OKExtractCard` 與 CLI 共用同一條判斷。
安裝的遊戲看 exe（`Koikatu.exe`／`KoikatsuSunshine.exe`），**判不出來就不聲稱**（`X:/NoGame`、
只有一個叫 `mods` 的資料夾、庫代替安裝都回 None——當成 KKS 會擋掉 zipmod 放卡片旁邊那個模式）。
兩半互為保險：UE 那半由 B 線修（這類失敗不走靜態備援、原因顯示給使用者、`ok=0`、不畫角色）。

## 一之八、`OK_FILE_LOG`：這次開卡真的從磁碟開了哪些檔（A 線 2026-12-04，B 線要的）

開卡的資料可能來自庫的索引、卡內的資源包、卡片旁邊的 zipmod、或遊戲安裝，**從外面看這四個一模一樣**。
「執行時到底讀了哪棵樹」以前只能看檔案存取時間，而那分不出是哪個行程（一次全樹掃描會在同三分鐘內
碰到全部 7351 個封存，B 線 2026-12-04）。所以 `gamefs` 加了一個預設關的開關：

- `OK_FILE_LOG=1`（或 `-`／`stderr`）印到 stderr；`OK_FILE_LOG=<路徑>` 附加到檔案。沒設＝一行都不印、
  一個檔都不開。
- 一行一個**真的發生的 `std::fs` 開檔**：`OKFILE <什麼>\t<路徑>\troot=<根>`。`什麼` 是
  `read`／`zip`／`map`／`entry`／`index`。**被庫的索引或卡內資源包回答掉的路徑不會有行**——那才是重點，
  它記的是真的到磁碟，不是「有人問了這個路徑」。
- `root` 是那條路徑歸哪個 fallback 根：`installation`、該根的正規化路徑、`-`（gateway 開著但這條路徑不屬於
  任何根）、`no-gamefs`（這次開卡根本沒掛 gateway，也就是 `oklib::without_library` 把庫整個放下了）。
- 重複的行保留：一個封存被開幾次本身就是要問的事。寫入走單一 handle 加 mutex——第一版每行開檔附加再關，
  九條執行緒的附加會互相插進對方的行裡，那和「安靜停止輸出的上限」是同一種說謊的 log。

**量到的（`outfits-check`，E 樹，2026-12-04）**：

| | 行數 | malformed | 不同路徑 | 在 `Koikatsu1` | 在 `KoikatuSunshinezz` | 庫 | root |
|---|---:|---:|---:|---:|---:|---:|---|
| KK 卡 c01 ＋ KK 安裝 | 792 | 0 | 247 | 778 | **0** | 7（全是 `index`） | 全部 `no-gamefs` |
| KKS 卡 k02 ＋ KKS 安裝 | 272 | 0 | 94 | **0** | 264 | 1（`index`） | `installation` 209、`-` 56、卡片資料夾 6 |

這就是**路由那一刀的執行時證據**：KK 卡那一輪 792 次真實開檔沒有一次落在 KKS 樹上，而且每一行的 root 都說
gateway 是放下的；庫那 7 行全是 `sources.okidx` 的 mmap（`activate` 掛的，否則庫在這份 log 裡會完全看不見，
讀起來像「從來沒用到」）。

**反面測試**：同一張卡、不設 `OK_FILE_LOG` 跑一次——exit 0，指定的檔案**沒有產生**，stdout／stderr 裡
`OKFILE` 零行。另外 `index` 那一行是後補的：第一版沒有它，庫在 log 裡是空的。

## 一之九、一個成因解掉旗袍與 `cf_hair_f_26_00` 兩條；「上衣 id 0」只是相關（A 線＋B 線 2026-12-04）

`ChaListCatalog::get_slot` 在這個分類沒有那個 id 時會跨分類作答（`list.rs`：然後取最小的分類）。兩個配件
呼叫端本來就把它濾掉，**預取那一趟沒有**，於是：

| 卡上要的 | `get_slot` 答出來的 | 畫面上看到的 |
|---|---|---|
| `cat 123 id 216`（頭側配件，`com.DeathWeasel.AccessoryHairFront`，缺） | `cat105:チャイナドレス` | 8 個 `cf_o_top_china_*`／`cf_o_bot_china_*`，貼圖全是 148 bytes 的空白圖 |
| `cat 126 id 61`（腰部配件，`[RoastDuck]Kipfel_headmod`，缺） | `cat102:サイドカール` | 08 號的 `cf_hair_f_26_00`，底色全白、貼圖 148 bytes、沒有 parent（胸前那排白流蘇） |

修在 `lookup_entry` 裡（commit `69d6bb886`）：**跨分類的答案是號碼撞到，一律不穿**。濾在呼叫端就得每個
呼叫端都記得，而漏掉的那個正是預取。

**B 線實測（E 樹 03:49 的版本，帶 `OK_GAME_ROOT=KK`）**：12 張都不再載 `cf_o_*_china*`、沒有 148 bytes 的
貼圖、頭頂上方沒有白塊；**08 號也不再載 `cf_hair_f_26_00`，胸前那排白流蘇跟著沒了**。所以那個「載進來、
貼圖 148 bytes、底色全白」的簽名是**同一個機制**，一刀解掉兩條症狀。回歸守門同時通過：其餘 11 張缺件清單
仍和 KK 逐項相同，c12 的鞋仍是 `cf_shoes_o_baseball`。

**「上衣 id 0 的 9 張都載了這組、id 2 的 07／08／12 都沒有」是相關，不是成因。** 真正的條件是「卡上有沒有
那個缺 mod 的配件」；KK 的 `coord.tsv` 只記 Sideloader 之後真的戴著的東西，所以 216 在原作側看不到，
只看得到「上衣 id 0」這個相關量。**不必回頭驗「KK 的上衣 id 0 那一列是不是なし」**，那條查問作廢。

**為什麼兩個量法一度互相矛盾**：那 8 個 china mesh **一直都在** `OKOUTFITS visible parts` 裡，不是哪一刀
新加的，所以「改前改後相同」那個回退量測對它完全不敏感；B 線量的是「主載入載了什麼」。**「改前改後相同」
只能說這一刀沒改變它，不能說它是對的**（記在 `Docs/ERROR_LOG.md`）。

## 一之十、`matching-ID` 的缺件口徑；以及「`OK_NORMAL_RAW=0` 讓斑塊消失」作廢（A 線＋B 線 2026-12-04）

### `[cut: matching-ID]` → `5548861b6`（已判通過）

Sideloader 是**逐個 resolve 列**顯示缺 mod 錯誤的，三個分支裡有一個**根本不顯示**：卡片存的 id 在那個
分類的清單裡有、而那一列的 `MainAB` **不是**原版件形狀時，它只寫一行 debug「Missing mod detected
[guid] but matching ID found」並留著 id（`UniversalAutoResolver.cs:1045`，對照 `:1033`／`:1050` 的
`ShowGUIDError`）。那個 GUID 從來不會進使用者看到的清單。判法：**每一列都要找到 matching id**（只要
一列沒找到就顯示錯誤）；分類查不到 key 時**不當成通過**。

量到的（`--oklib absent-mods`，KK 安裝；`OK_NO_MATCHING_ID=1` 關掉規則＝反面測試）：

```
規則開  18,17,17,17,18,19,3,4,16,18,19,48
規則關  18,17,17,17,18,19,3,4,16,18,19,50
```

**只有 c12 變，正好 50→48**，少掉的是 `Alvarna.YagyuJubei` 與 `Augh.HairHighlight`——和事前點名的
兩個一致。c01 18／c07 3／c08 4（本來就與 KK 逐項相同的三張）沒動，規則沒把對的改壞。**11 張 KKS
開關兩邊計數完全相同**（`0,0,1,1,0,0,0,0,0,0,0`），沒碰到 Sunshine。

### 作廢：「唯一讓硬邊斑塊消失的是 `OK_NORMAL_RAW=0`」

兩邊各自查到同一件事：

- **A 線（資料側）**：`default` 與 `OK_NORMAL_RAW=0` 的身體 `_NormalMap` **逐位元相同**
  （`bytes=4130457 fnv=f7b9f3e35e21b933`）。
  **⚠ 這一條在同日被 A 線自己推翻了一半，見下面「更正之更正」。**
- **B 線（畫面側）**：那張「硬邊變柔和」是**讀卡器還在忙的時候拍到的中間狀態**。E 樹 log 的
  `Tracing Screenshot` 次數顯示，那一趟 c02／c04 各拍了 3 張，前兩張被角落守門判成有介面丟掉、
  **留下第三張**；預設那趟每個機位 1 張就過。那一趟還沒有忙碌守門（之後才加）。環境變數原文是
  `OK_GAME_ROOT=F:/Koikatsu/Koikatsu1/Koikatu;OK_NORMAL_RAW=0  warmup: on`，沒有殘留或累積。

**兩條新規矩**（第二條已寫進 AGENTS.md）：

1. **重拍到過守門為止時，留下的那張不是第一張就過的那張**——守門只證明了它不含被守的那一樣
   （介面），不代表它對。角落守門擋得住介面，擋不住忙碌中的中間狀態。
2. 所以「噪聲底 0.0、逐位元可重現」**只對第一張就過的圖成立**。忙碌守門加入之前拍的圖，凡是
   「拍了多張只留下後面某一張」的都是嫌疑圖，要列出來並說出它們支撐過哪些結論（AGENTS.md：
   量測在某些輸入上壞掉就要回頭把同一個量法量過的全部重量一次）。

### 更正之更正：那個開關不是 no-op，它碰的是 matcap 法線（A 線 `368c685b9`）

上面「對這幾張卡是 no-op」錯在**儀器只裝了一半**：那行 `normal map role= srgb=` 只裝在 `push.rs` 的
衣服／配件轉換處，而身體的 `_NormalMapForMatCap` 走 `accessories.rs:837-849`（`apply_native_skin_draw_settings`
的 KKUTS 額外貼圖槽，`srgb = is_override || …`，卡片的 ME 覆寫一律 true），**那一層從來沒進過 log**。
補上一行之後量到：

```
c01／c04  o_body_a_NormalMapForMatCap srgb=true
  default          3587593 / 671567538c2eaa41
  OK_NORMAL_RAW=0  4132742 / 62679825be76d8b3   <-- 不同
c07（無斑塊）      根本沒有這一行，全部 srgb=false
```

**開關方向要釘住**：`normal_raw()` 是 `map_or(true, |v| v != "0")`，預設 true，所以 `=0` 是把
2026-11-29 修掉的舊線性化**裝回去**，不是把新行為關掉。也就是說舊行為對 KK 的 ME 覆寫法線可能才是對的。

**但那個結論只恢復一半。** 它有兩條腿，被兩個互不相干的錯誤各打斷一條：

| 腿 | 狀態 |
|---|---|
| A「這個開關到得了身體」 | **成立**（上面的 fnv，A 線自己更正） |
| B「那張圖顯示斑塊不見了」 | **仍然斷的**（忙碌中拍到的中間狀態，與腿 A 無關） |

**一個說法被兩個獨立的錯誤打斷時，修好一個不會把它還回來。** 結論要等 B 線用帶忙碌守門的版本重拍
c04 torso（同 `z=111.65`／`w=73.960`）才算回來，而且預期已改：不再預期與預設逐像素相同（那是基於
no-op 的舊預期）。

### 斑塊的候選：ME 身體貼圖覆寫，而且同一張圖落地兩次

`--oklib me-tex`（身體 `cf_m_body` 的 ME 貼圖覆寫）量到：**有斑塊的 5 張（c01/02/04/05/11）是同一組
8 筆**（detailmask、matcap_sampler、normalmap、normalmapdetail、normalmapformatcap、set_highcolormask、
set_matcapmask、texture2），**c07／c08 零筆**。`03/10` 是腹肌那一族（缺 `8_pack_skin`），不在斑塊組裡——
先前按法線 payload 分成 `01/02/04/05/11` 對 `03/10` 再找共有項的那個指示**作廢**，照這份清單走。

其中 **`normalmap` 與 `normalmapformatcap` 是同一張圖**（2048²、`crc=f7252ce2404e3272`、`a00=0`）落地在
兩個位置，所以 `OK_NO_ME_BODY_NORMAL=1` 只拿掉兩個位置裡的一個 →「斑塊還在，只是形狀變了」就是這麼來的。

**原作那側量到的**（先量不改）：`a00=0` 不是 1 ⇒ KK 的 `IsUncompressedNormalMap` 為 false ⇒
`ConvertNormalMap` 走 `normal_convert` 而非 `normal_convert_opengl`（`MaterialEditorPlugin.cs:533`、
`MaterialEditorPluginBase.cs:330`）；覆寫貼圖由 `ImageHelper.cs:83` 的四參數 `new Texture2D(2,2,format,mipmaps)`
載入，`linear` 預設 false ⇒ 在原作那側它也是 sRGB 貼圖。**還沒量到的一格：KK 工程是 Gamma 還是 Linear
color space**——它決定原作那次 blit 有沒有去 gamma，也就決定我們該不該對 ME 覆寫的法線單獨線性化。
這一格量到之前不動畫面。

### 這把尺現在的狀態（B 線 2026-12-04，F 樹本機）

- **眨眼已凍住**：`ok.Reader.AutoBlink 0`（`OKEyeCameraAudit.cpp:390`，「為像素量測保持睜眼」）確實存在於
  原始碼與當時那版 DLL，而且**只作用在當下的角色**，所以每次開卡後都要再下一次；log 兩趟各 12 行
  「eyes held open」證明真的執行了。
- **噪聲底（這 12 張、full／torso 這兩個機位）**：`changed_px` 全 0、`mean ≤ 0.07`、最差格 `≤ 0.5`。
  反面測試是不凍眨眼的 c02：full 差 297 px、torso 差 2319 px（最差格 117.5，在眼睛）。
  **換機位或換亮度就要重量，不要把這組數字搬去別處。** 據此收回「RAW 對 NOFLIP 還有一點真實差別」
  （mean 0.05 落在底內）。
- **嫌疑圖清單**：`F:\OpenKoikatsu\Saved\Tests\KKCompatBaseline\shot_retries.tsv`。181 張裡 **147 張是
  第一張就過、34 張是丟掉前幾張後才留下的**。受影響的結論逐條標注；原則是**數字作廢不等於結論作廢，
  但要指名是哪幾張圖在撐**（例：「NO_ME mean 5.74」作廢，而「拿掉 ME 法線斑塊還在」靠 c05／c11 兩張
  第一張就過的圖加 A 線的 fnv 撐著）。
- **還沒查的**：忙碌守門加上之後，仍有 3 張要重拍才留下（`KKDankon c05 full`、`frozenA c09 full`、
  `card01_nowarmup`）——讀卡器不忙時角落守門照樣擋掉過一次。查法：**把被丟掉的那幾張存成
  `*.rejected-N.png` 不要丟**，直接看原尺寸圖是真有介面還是守門誤判。

**下一條臂的三個條件**：① 量到 color space 才動；② **必須同時落在兩個位置**（`normalmap` 與
`normalmapformatcap`），正控要證明兩個位置都到得了，不要重複「只裝一半」；③ **c07 是天然的反面測試**，
那條臂在 c07 上必須什麼都不改（fnv 逐位元相同）。

### color space 量到了：KK 也是 linear 工程（A 線 `2b1299007`）

新診斷 `ok-extract <遊戲> --oklib shader-space <名稱片段> [bundle 片段] [執行緒]`，印每支程式裡的
`unity_ColorSpaceDouble`（linear 4.594794）。**bundle 片段是必要的**，不給會讀完整棵 abdata；只讀遊戲
bundle 不讀 mod（mod 帶自己那份拷貝，保留它被編譯時的空間）。

```
KK  studio/*  Skybox/Cubemap     double=4.594794   <-- linear
KKS studio/*  Skybox/Cubemap     double=4.594794
兩邊同一個 bundle 裡 Skybox/Procedural  double=2
chara/oo_base.unity3d 的角色著色器  KK 與 KKS 都是 2
```

**`2` 的意思是「沒找到 4.5948 這個字面值」，不是 gamma 工程**——同一個 bundle 裡兩支給兩個值就證明了
（AGENTS.md：「量不出來也不等於排除」）。A 線中途據此寫下「KK 是 gamma」，靠同一支 `Skybox/Cubemap`
兩邊對照才翻過來。**拿角色著色器問色彩空間問不出東西**，這個負面結果留在這裡，不要再走一次。
讀不到程式時印 `double=none`，不印數字。

### 那條臂：`OK_ME_NORMAL_SRGB=1`（預設關閉，零行為變化）

只對 MaterialEditor **覆寫**的法線恢復線性化。兩半都量到：覆寫貼圖由 `ImageHelper.cs:83` 的四參數
`new Texture2D(2,2,format,mipmaps)` 載入（`linear` 預設 false ⇒ sRGB），而 KK 是 linear ⇒ 取樣器會去
gamma；遊戲自己匯入成法線的 bundle 貼圖 `m_ColorSpace=0`，本來就以 `source_srgb=false` 進來。所以窄到
只收覆寫，**不是**整個 `OK_NORMAL_RAW=0`（後者還會重新線性化「自己說是 sRGB 的 bundle 貼圖」，正是
11-29 關掉的東西）。反面測試 `the_me_override_srgb_arm_reaches_overrides_only`：開關開著而圖來自 bundle
時決策必須停在預設位置。

**落點（比對每次開卡產生的全部法線哈希）——這一臂不是 KK 專屬的：**

```
KK   c01 c02 c03 c04 c05 c09 c10 c11 → 只有 o_body_a_NormalMapForMatCap 換了
     c06 c07 c08 c12                 → 逐位元相同（天然反面測試）
KKS  k02 k03 k06 k07 k08             → 衣服／配件的覆寫法線換了
     k04 k05 k09 k10 k11 k12         → 逐位元相同
```

拍圖要兩組一起看（KK 八張＋KKS 五張），**只拍 KK 會漏掉 KKS 那五張的回歸**。

### 斑塊跟著 matcap 法線走（B 線 `2b940d9b2`，2026-12-04 06:02–06:12 那趟）

**這是這條線第一次拿到真的因果證據。** 四件齊：仪器在場（`o_body_a_NormalMapForMatCap srgb=true`
四趟都出現）、兩個開關各動一個槽且不重疊、噪聲底 ≤0.07 而 mean 遠在底外、原尺寸並排圖。

```
預設    matcap 法線 3587593 / 671567538c2eaa41 ；_NormalMap 來自 ME，3539051
NO_ME   只換 _NormalMap → 身體自己的 cf_body_00_base_n（575685）；matcap fnv 不變
RAW=0   只換 matcap 法線 → 4132742 / 62679825be76d8b3 ；_NormalMap 不變
```

| 對照 | mean | 畫面 |
|---|---|---|
| `RAW=0` vs 預設 | c02 4.13、c04 4.83 | **腹部與胸下的硬邊粉／灰斑塊大多消失**，乳頭出現了 |
| `NO_ME` vs 預設 | c01 7.89、c02 4.87、c04 5.66 | **斑塊形狀幾乎不變**，變的是胸前亮度 |

限制講明：只有兩張卡、一個機位。`NO_ME` 這三張是有守門的重量，取代先前那三張嫌疑圖。

**`OK_NORMAL_RAW=0` 不是修法，是診斷臂**（它把 11-29 關掉的舊線性化整個裝回去，連自稱 sRGB 的 bundle
貼圖都會重新線性化）。真正的候選是窄的 `OK_ME_NORMAL_SRGB=1`。**下一拍是三方對照**
`預設｜OK_ME_NORMAL_SRGB=1｜OK_NORMAL_RAW=0`，判法由 A 線先給的預測決定：窄臂在這個槽算出的 fnv 若與
`62679825be76d8b3` 相同，**兩張圖就必須逐像素相同**——相同是整條仪器鏈（log → 圖）的交叉驗證，不同就
代表有個地方在騙人，停下來查。

**另外掛著、不要折進同一條**：
- **乳頭出現**是第二個症狀（只是觀察，要量那塊的矩形與 KK 原作比，別先給機制）。
- **`RAW=0` 之後仍比 KK 偏暗偏灰、豎條與塊狀紋理還在**——另一條分歧。
- **豎條跟著 `_NormalMap` 走**（`NO_ME` 那格豎條消失、`RAW=0` 那格還在）：外觀觀察，要變成結論得有人
  量到豎條那塊的來源。

**`ui:false` 之後立刻按快門，畫面上可能還有介面**：那趟角落守門擋掉 4 次，4 張都是整套讀卡器介面畫進了
`ui:false` 的截圖、而當時不忙。所以**任何沒有角落守門的單張截圖都可能悄悄含著介面**——這回溯地證明了
角落守門該留著。`KKDankon c05 full` 與 `frozenA c09 full` 沒重跑，歸到這個成因只是同症狀的推測。

**還沒量、不要據此推論**：`body normal map stored` 兩臂完全相同 ⇒ 身體 `_NormalMap` 那個落點沒走這條路
（它的 `source_srgb` 不是從 overridden 來的）。於是同一張圖（`crc=f7252ce2404e3272`、`a00=0`）在兩個落點
拿到兩種處理，而原作那側兩個落點是**同一次** `ConvertNormalMap`——很可能是缺陷，但要先量到那條路上
`source_srgb` 的來源才動。**判圖時的陷阱：「形狀變了但還在」是只改到兩個落點之一的簽名，不是成因判錯**
（先前 `OK_NO_ME_BODY_NORMAL=1` 就是同一個形狀）。

**log diff 與圖的分工（寫死）**：log diff（逐部件 fnv）判的是「這一臂有沒有真的改到資料」，
是正控該做的事；**斑塊在不在只有原尺寸圖判得出來**。先用 log diff 確認開關生效（生效才值得拍），
再拿原尺寸圖判斑塊。兩樣都要，順序固定。log diff 當成守門的話，就變成一個量不到斑塊卻會印出
「通過」的東西。

### 對應表（2026-12-04 現況）

```
[cut: china+white-texture] → 69d6bb886（已判通過）
[cut: o_dankon]            → 93ce04d77（已判通過）
[cut: matching-ID]         → 5548861b6（已判通過）
[cut: mottle]              → a3abc6c7a（量測＋三個正控；成因未定案，不在身體法線裡）
09 號（eyeline／nip）       → 144ee0508（只印 log；缺「原作的 null 畫出來長什麼樣」那張圖）
```

### 最熱的候選：`is_normalmapformatcap`，一個我們一個讀取點都沒有的 ME float（A 線 `104846022`）

身體 `cf_m_body` 上的 ME float 覆寫：

```
c01 c02 c04 c05 c11   is_normalmapformatcap=2    <-- 回報有斑塊的那五張，全部是 2
c10                   is_normalmapformatcap=2    （但它 matcap=0.4，別人是 1）
c03                   is_normalmapformatcap=1
c09                   is_normalmapformatcap=1.2
c06 c07 c08 c12       沒有這一筆
```

**它在整個專案裡 grep 不到任何讀取點**（`Tools/ok-extract` 全部 `.rs`、`Plugins/`／`Source/` 的
`.cpp`／`.h`／`.usf`／`.ush`）；值會經 `apply_me_floats` 進到材質 floats，但沒有人拿它做任何事。名字講的
是「matcap 法線的格式」，而斑塊剛被拍到跟著 matcap 法線走——**但目前只有兩件是量到的：卡片設了它、
我們不讀它。`2` 在 KKUTS 裡實際做什麼還沒量到，所以不寫機制、不據此改畫面。** c10 也是 2 卻沒被回報
斑塊，「所以比較不明顯」是推論、沒測過。

**⚠ 更正（B 線 2026-12-04）：「我們一個讀取點都沒有」是拼法搜錯的結論。** `is_normalmapformatcap` 就是
KKUTS 的 **`_Is_NormalMapForMatCap`**——「ForMatCap」轉小寫正好是「formatcap」，而 A 線與協調者都用
「FormatCap」去搜。讀取點在 `Plugins/KKRuntimePose/.../SharedShaders/KKUTSBindings.inl:60`（cbuffer 偏移
512、1 個 float）與 `:245`（預設 0），`KKUTSAlphaBindings.inl`／`KKUTSEyeBindings.inl` 各有一份；
`accessories.rs:720-730` 的 `apply_me_floats` 會以**不分大小寫**的方式蓋掉原名那一格。所以**按程式路徑那個
`2` 進得了材質 floats**；執行期 cbuffer 的實際值還沒量，所以「進得了畫面」目前只是程式路徑。

> **規矩：「grep 不到」只和你搜的拼法一樣可靠。鍵名經過 lowercase 變換時，反查必須套同樣的變換。**
> 這和「量不出來不等於排除」同族，而這次它讓一個有讀取點的參數被判成「從沒問過」整整兩輪。
> 另外「資產裡沒接」不等於「沒有讀取點」——那批 10 月的 RuntimeMaterials 資產裡確實只有 `_Matcap`、
> `_AnotherRampMatcap`，但 KKUTS 走的是上面那份 C++ 綁定表，不是那批資產。

**缺的兩格，兩側各一：**
1. **A 線**：`2` 在 KKUTS 裡做什麼——宣告的型別、預設值、它閘住的分支（`--oklib shader-space` 那條路，
   或 `kk_decomp` 的 `KK_MaterialEditor` property 登記表）。`1`／`1.2`／`2` 三種值同時存在，所以連
   「它是開關還是係數」都還沒定。
2. **B 線**：UE 的身體材質裡**有沒有任何一隻腳接 `is_NormalMapFormatCap`**——A 線 grep 不到的是編譯進去
   的 material graph 資產，那在 B 線那側。**有接 ⇒「我們算錯了」；一隻都沒接 ⇒「我們從沒問過」**，
   兩種的修法完全不同。而「grep 不到」要分清是「資產裡沒接」還是「只搜了原始碼」。

**⚠「那五張共用這一組覆寫」本身不是成因的證據。** 它們是同一個作者預設出來的，共用的東西會有一大串：
`1st_shadecolor_feather=0.38`／`_step=0.85`、`highcolor_power=0.42`、`detailnormalmapscale=1.5`、
`is_speculartohighcolor=1`、`matcap=1`、`matcapcolor=0.63,0.53928,0.4788,1`、`notusetexspecular=0.1284728`、
`outlineadjust=1.5`、`rotate_matcapuv=-0.7654271`、`shadowextend=0.1469436`、`specularpower=0.1276468`——
c01／c02／c05／c11 四張逐值相同。**要一項一項問「我們讀不讀它」才有用**，不要再拿「共用」當證據。

量級感（`--oklib me-tex`）：c01 `textures=495 floats=1017 colors=610 shaders=164 renderers=749`；
c07 `textures=1 floats=26 colors=2 shaders=1 renderers=0`；c08 `textures=59 floats=0 colors=36 shaders=23
renderers=5`。`note_part_textures` 另補上原本漏掉的 `_NormalMask` 與 `_HairGloss` 兩層。

**規矩：B 線在拍圖時不建 E 樹的編輯器目標。** 那一趟要停在同一份 DLL 上，拍圖中途換掉它底下的 DLL 就是
另一種「取圖時機」的錯（和那張忙碌中拍到的中間狀態同一族）。等 B 線回報收工再補建。

### 三方對照拍完：預測成立，窄臂也去掉斑塊（B 線 `f6b339cb4`，06:29–06:46）

| 對照 | 數字 | 畫面 |
|---|---|---|
| 窄臂 vs 預設 | c01 mean 5.18、c02／c04 約 7 | 腹部與胸下的硬邊斑塊消失，乳頭出現 |
| 窄臂 vs `RAW=0` | c02 2.11、c04 2.50，`changed_px` 0／1，無一像素差 >80 | **不**逐像素相同，差在低對比的受光範圍，**沒有跑到斑塊上**（最差格在腰側） |
| 新建置預設 vs 0620 舊建置預設 | c01 0.06、c02 0.05、c04 0.0 | 落在噪聲底內 ⇒ **「預設關閉零變化」是量到的** |
| 乳頭矩形（c04 左，自身底 mean_in 0.1） | 預設 vs 窄臂 50.9；窄臂 vs `RAW=0` 31.6 | 預設那裡是一條斑塊硬邊、乳頭看不見；兩臂都看得到，窄臂較深、`RAW=0` 較淡、KK 是淡淡一圈（只記觀察） |

六趟逐卡的 log 與 A 線那張表**逐項相同、兩邊獨立量到**。協調者預測「差在胸前亮度」而實際最差格在**腰側**：
那半句是從 `NO_ME` 的觀察搬來的，但 `NO_ME` 是把 `_NormalMap` 換成 `base_n`、窄臂是把同一張覆寫圖重新
線性化——**同一個槽、兩種不同操作，差出現在不同地方不奇怪**；登記的門（要有差、且不在斑塊上）過了。

豎條在窄臂與 `RAW=0` 兩格**都還在**，所以「豎條跟著 `_NormalMap` 走」至少不是跟著這次換的那一份走。

### 落地前的兩道關：c03／c09 是判別卡，KKS 五張沒有參考圖

**① `is_normalmapformatcap` 可能讓這條臂變成「太寬」。** 那個 float 是 c01/c02/c04/c05/c11 全部 `=2`、
**c03 `=1`、c09 `=1.2`**、c06/c07/c08/c12 沒有這一筆；而**窄臂的落點表裡 c03 與 c09 也會被改**。

> 若那個 float 真的在選法線格式，`=1` 的卡本來就不該被當成 `=2` 的卡處理——那窄臂就是
> **對所有 ME 覆寫法線一律處理，而原作是按這個值分流**。

所以 **c03／c09 是判別卡**，排在 c06／c12 之前：窄臂有沒有把它們改壞（新出現硬邊、明暗翻轉、細節被
壓掉）直接決定這條臂能不能**預設打開**。A 線同時要列一張交叉表：每張卡的
`is_normalmapformatcap` × 窄臂有沒有改到它的法線槽 × 有沒有被回報斑塊（KK 12 ＋ KKS 11）；
**KKS 卡若也有 `=2`，這個 float 就不是 KK 專屬的概念**，整個判斷要改。

**② 預設打開會同時改 KKS 的 k02/k03/k06/k07/k08，而那五張一張原作參考圖都沒有。** 所以那五張只能判
「像不像壞掉」，不能判「像不像原作」：新出現的硬邊、不該有的明暗、細節消失，任一樣就是阻止預設打開的
證據；都沒有就記「看不出變壞，但無原作可比」。**不要因為沒有參考圖就跳過它們**——那五張正是預設打開的
風險所在。

### 劑量反應：窄臂不能就這樣預設打開（B 線 `871c66fd4`，06:49–07:00）

KK 八張（預設 vs 窄臂，噪聲底 ≤0.07）拍完，log 逐卡與落點表一致。把三組放在一起：

```
float = 2       → 窄臂幫忙：c01/c02/c04 已拍，c05 mean 5.2、c11 7.1，斑塊消失
float = 1       → 窄臂輕微變差：c03 mean 5.22，整體變暗、髖兩側深團塊、胸腹中線多一條豎線
c12（身體材質是 tights）→ 窄臂變差：mean 3.68，大腿明顯變暗偏紅褐、離 KK 的白更遠；c06 極淡 0.53
```

**裁定：窄臂不能就這樣預設打開**（c12 與 c03 是它變差的證據）。

**但「按 `is_normalmapformatcap` 分流」這個下一版本已被交叉表否掉，不要寫任何 `== 2` 的條件**（見下節）。
缺的那一格始終是**著色器拿它做什麼**；在那之前不要先寫條件再去找理由。

### 交叉表推翻了「按值分流」這條路（A 線 `476853e5d`）

**名字切錯了，而誤讀剛好和症狀吻合。** 宣告是 `_Is_NormalMapForMatCap`＝「**is** NormalMap **For MatCap**」
（`desc=Is_NormalMapForMatCap`、`type=2 Float`、`def=0`），不是「NormalMap **Format** Cap」。切法正確的
旁證：同支著色器的 `_Rotate_NormalMapForMatCapUV` 是 Range −1…1，而那五張卡存的 `rotate_matcapuv=-0.7654271`
正在範圍內。宣告來自 **`[nHaruka] KKUTS v2.3.zipmod`**，**遊戲自己的 608 個 bundle 裡 0 筆**——這是 KKUTS
這個 mod 的概念，不是 KK 對 KKS 的差別。已寫進 `AGENTS.md`：**一個名字的切法本身就是一個未經量測的假設。**

交叉表（12 KK ＋ 11 KKS）：

```
c01 c02 c04 c05 c10 c11  cf_m_body=2   （01/02/04/05/11 有斑塊；c10 沒有，它 matcap=0.4）
c03                      cf_m_body=1
c09                      cf_m_body=1.2
c06 c07 c08              身體沒有這一筆（c07／c08 完全沒有 ME 覆寫）
c12                      沒有 cf_m_body，是 cf_m_bodytights.003=1.5 與 .004=2
每張有 ME 的 KK 卡        每個頭髮材質都有一筆 =1
k02…k12（11 張 KKS）     全部沒有這一筆
```

這張表自己說了四件：**值不是兩種**（1／1.2／1.5／2 同時存在 ⇒「選項」的讀法站不住）、**不是身體專屬**
（每個頭髮材質都有 =1）、**KKS 一張都沒有**、**窄臂的落點根本不跟這個值走**（c03=1、c09=1.2 同樣被改到；
臂跟著「有沒有 ME 覆寫的法線」走）。另外更正上一節：**c12 不是「沒有這一筆」**，它穿緊身衣、身體材質是
`cf_m_bodytights`（1.5／2）。

### 機制定案：那個 float 是擾動的權重，斑塊的成因在我們解出來的 matcap 法線（A 線 `686d3966f`，B 線 `e9dec97f5`）

**程式（A 線讀我們自己移植的 `KKUTSProgram.inl`，檔頭記著安裝版 DXBC 的 SHA-256，`cb0[32]` 整支只出現一次）：**

```
589  r7 = Texture6.Sample(...)                  ← matcap 法線
590  r1.zw = r7.wy * 2 - 1                      ← 從 alpha+green 解包（DXT5nm 式）
591  r1.zw *= cb0[37].z                         ← _BumpScaleMatcap
592-599  z = sqrt(1-dot(xy,xy))，在切線空間組出擾動 r7
600  r3.xyz = mad(cb0[32].xxx, r7.xyz, r3.xyz)  ← normal += _Is_NormalMapForMatCap * 擾動
```

**所以它是擾動的權重**：0＝不加、1＝一倍、2＝兩倍、1.2＝1.2 倍——「1／1.2／1.5／2 同時存在」至此有解釋。**名字以 `Is_` 開頭而程式當係數用**，這是「不能從名字推機制」的標本。

**毒化（B 線，c01 torso，只改身體那份，身分先用 `DumpParts` 定案：`o_body_a` → `component=Mouth_0` →
`MID_M_KKUTS_N base=M_KKUTS`；`M_KKUTS_Flat` 那份是 `cf_O_face`，不是身體的變體）：**

| 值 | 畫面 |
|---|---|
| 原樣 2 | 硬邊斑塊 |
| 0 | 斑塊消失、乳頭出現 |
| 1 | 和 0 幾乎一樣（mean 0.35） |
| 20（正控） | 碎成大理石紋、布滿全身 |
| 改回 2 | 對原樣 mean 0.06，在底內（往回的檢查過了） |

c10（`_MatCap=0.4`）同方向、幅度小得多。**結論：斑塊經由 `:600` 的「值 × r7」出現；原作同樣是 2 卻沒有斑塊
⇒ 差在 r7，也就是我們解出來的 matcap 法線。**

### 範圍由落點定（不是由那個 float 分流），而且反面測試過了

`OK_ME_NORMAL_SRGB=matcap`（只套 `_NormalMapForMatCap`）／`=1`｜`=all`（兩個落點）／不設＝關，預設仍關閉。
落點實測（23 張 × 三種 reach）：

```
matcap  只改 c01 c02 c03 c04 c05 c09 c10 c11（身上有 matcap 覆寫的那八張）
        c06、c12 與 11 張 KKS 全部逐位元相同   ← 反面測試過了
all     再加身體 _NormalMap：c06 c12 變，KKS 的 k02 k03 k06 k07 k08 也變
c07 c08 三種 reach 全部逐位元相同
```

**`matcap` 完全不碰 KKS**，所以「那五張沒有原作參考圖」的障礙在這個 reach 下不存在——這讓 `matcap` 成為唯一
有機會預設打開的候選。而 c06／c12 在 `matcap` 下逐位元相同，**獨立證實了「值為 0 的卡 matcap 乘以零、
影響不到畫面」**，也就是它們之前變差確實來自 `_NormalMap` 那一半。

**傷到的卡的單一共同點**：

```
身體 _NormalMap          c01/c02/c04/c05/c11（幫忙）crc=f7252ce2404e3272 a00=0（就是它們自己的 matcap 法線）
                         c03 與 c10（傷到）        crc=707d016fc2fdb7cd a00=128  ← 同一張圖
                         c12                       crc=a126bc654ab55188 a00=127
身體 _NormalMapForMatCap c01 c02 c03 c04 c05 c10 c11 全部逐位元相同（f7252ce2404e3272、a00=0）
覆寫項目差分              「幫忙五張全有、傷到三張一張都沒有」＝**空集合**
```

所以 c03 與 c10 同型**不是巧合，它們被動到的是同一張 `_NormalMap`**；而「同一個作者預設共用一大串」這個
解釋被資料直接排除。**`a00` 0 對 128 只是「兩張不同的圖」的指紋**——原作 `IsUncompressedNormalMap` 的判準是
`alpha ≈ 1`（255），0／128／127 沒有一個接近，所以在原作那側全走同一個分支。

**只剩一拍**：c03／c10 在 `matcap` 下會不會長出髖部團塊與中線豎線。不長 ⇒ `reach=all` 整個放棄；仍長 ⇒
整段推斷重查（A 線自己把這句寫在前面）。

### 取消的實驗：把那張貼圖建成非 sRGB

協調者提過「真正的修法可能在貼圖的 sRGB 旗標層，位元層的補償會在過濾／mip 上留殘渣」。**B 線讀程式後
推翻了它**：`normal_map_stored_png_from`（`clothes_texture.rs:635`）**刻意**把值編碼成 sRGB 再存，而 UE 標
sRGB、取樣器解碼回來——**編碼與解碼配套互相抵銷**，shader 拿到的就是存進去的打包值；原作則是真的 de-gamma
（`ImageHelper.cs:83` 四參數 ctor ＋ linear 專案，中性 128 → 約 55）。**所以那條臂是在重現原作那次
de-gamma，不是補償我們自己的東西**，而且兩邊的過濾都在解碼後的線性值上。

取消的理由還更強一層：「建成非 sRGB＋存原始位元」≈ **預設**，而預設已經拍過、斑塊就在那裡；兩者唯一的差是
8 位元來回的舍入（≤1.3 LSB），遠在噪聲底之下。

> **規矩：一個結果已被既有量測決定的實驗，不要再跑。**

mip 生成在編碼前還是解碼後，當候選掛著——但它**只在 `reach=all` 還活著時才有意義**，所以等那一拍的結果，
可能整條不必追。

### 兩側都量完了：它是一個乘數，而真正的嫌疑是大小寫查表

**B 線（我們這側唯一的讀取點）**：`KKUTSProgram.inl:600`
`r3.xyz = mad(cb0[32].xxx, r7.xyz, r3.xyz);`（偏移 512÷16=32、分量 x；r7 來自 Texture6，用
`cb0[33]`＝`_NormalMapForMatCap_ST` 取樣；`:601` 起 r3 轉到視角空間算 matcap UV）。搜 `cb0\[32\]` 只命中
這一行。`mad(a,r7,r3)` 字面上就是 `r3 + a*r7`，**所以那一格是乘數（強度），不是開關**——這從程式本身講得
出來，也解釋了值為什麼是 1／1.2／1.5／2、預設 0（不貢獻）。名字也對上了：「**是否**有 matcap 用的法線圖」。

**A 線（`3665bddca`，身體 `o_body_a`）**：

```
c01  _Is_NormalMapForMatCap=2    _MatCap=1    _Rotate_MatCapUV=-0.7654271
c03  =1      c09  =1.2      c10  =2（但 _MatCap=0.4）
c12 / c07   四個全部 (absent) ⇒ 停在著色器預設 0
```

**所以「按那個 float 分流」那條臂正式放下**：它不是在選法線格式，分流失去機制上的理由。劑量反應那個相關
還在、但解釋不了，**而我們不拿解釋不了的相關去改畫面**。

**真正可能是缺陷的換成這條**：卡片的鍵是**小寫** `_is_normalmapformatcap`／`_matcap`／`_rotate_matcapuv`，
而 UE 綁定表寫的是 `TEXT("_Is_NormalMapForMatCap")`。**若 UE 那邊查表區分大小寫，這個值根本進不了
cbuffer**——那我們一直用 `0` 在畫而原作用 `2`，是一條**與 sRGB 完全無關的真分歧，而且有明確修法**。
待 B 線三格定案：① 查表函式分不分大小寫（file:line）；② 執行期 cbuffer 在 c01 身體上實際是多少
（**讀回 2 ⇒ 值到得了；讀回 0 ⇒ 沒到，小寫查表就是現成的成因**）；③ **Texture6 在 c01 身體上有沒有綁上**
——那一項是「值 × r7」而 r7 來自那張貼圖，**貼圖是空的，值再大也等於零**。還要核對 `KKUTSAlpha`／
`KKUTSEye` 兩份裡同一格有沒有被讀、身體走哪一份。

**KKS 五張現在有可以判 FAIL 的預期**：那五張被改到的是**衣服／配件**的 ME 覆寫法線，**沒有一張有身體
matcap 法線的覆寫**，所以**衣服／配件的受光細節會變、身體不該變；身體變了就是臂的範圍出界**。

**c07／c08 記「未定」**：log 說它們三臂**逐位元相同**（輸入完全一樣），畫面卻差到最差格 0.8（底是 0.5）、
c08 mean 0.09 略超底——那只能是量測側的東西（底被低估，或渲染每幀有不確定性）。補第二組對照才能這樣說。
未拍到：c09（三連擋）、c10（漏排）。角落守門的重試改成最多 5 次、間隔遞增，**守門判準沒改**，
`--check` 反面測試通過。

`[cut: mottle]` 的成因欄現在只能寫到：**窄臂 `OK_ME_NORMAL_SRGB=1` 在 c01／c02／c04 上去掉斑塊
（B 線 `f6b339cb4` 六趟圖與 log）；是否預設打開待 c03／c09 判別卡與 KKS 五張。** 不要寫成成因已定。

### 三方對照的預先登記預測（A 線量測，2026-12-04）

量到的（c02／c04 各一組，**量測不是讀程式碼推的**）：

```
槽 o_body_a_NormalMapForMatCap
  預設                  3587593 / 671567538c2eaa41
  OK_ME_NORMAL_SRGB=1   4132742 / 62679825be76d8b3
  OK_NORMAL_RAW=0       4132742 / 62679825be76d8b3   <-- 與窄臂完全相同
槽 body _NormalMap
  預設                  4130457 / f7b9f3e35e21b933
  OK_ME_NORMAL_SRGB=1   4495105 / 16aca4affd353e9b   <-- 只有窄臂動它
  OK_NORMAL_RAW=0       4130457 / f7b9f3e35e21b933   <-- 與預設相同
c07（零筆 ME 覆寫）：三臂全部逐位元相同（兩條臂共同的天然反面測試，都過）
```

**答案是「同一個，但只在 matcap 那個槽」**，所以預測是**有位置的**：

> 窄臂 vs `OK_NORMAL_RAW=0`：**斑塊應該一樣**（matcap 槽逐位元相同），**亮度應該不一樣**（窄臂還換掉
> `_NormalMap`，而換 `_NormalMap` 不影響斑塊、影響胸前亮度）。
> **兩張圖逐像素完全相同才是出問題**（表示 `_NormalMap` 那個落點沒進到畫面），差跑到斑塊上去也是
> 停下來查的訊號。

這取代先前「fnv 相同 ⇒ 必須逐像素相同」那個閘（那是在臂只改一個落點時寫的）。另外給 B 線的
**行為判別式比時間戳硬**：開臂後 `body normal map stored` 與 `o_body_a_NormalMapForMatCap`
**兩行都要變**，只有 matcap 那行變就是載入了舊一代 DLL，停下不拍。

`source_srgb` 那件的答案：**那條路上根本沒有這個參數**——`convert_runtime_normal_map(png)` 只收一個參數、
內部固定 `source_srgb=false`（`clothes_texture.rs:472`）。所以「為什麼對覆寫來的圖也給 false」的答案是
**沒有人問過**。

### KKS 那 11 張卡（A 線 MD5 逐檔確認；**沒有 k01**、沒有原作參考圖）

都在 `D:\KoikatuSunshinezz\UserData\chara\female\`：k02 `19重绘爱莉希雅女仆v1.1.png`、k03 `Alice_keiyuu.png`、
k04 `Fatestay night 伊莉雅斯菲尔·冯·爱因兹贝伦.png`、k05 `fgo 玛修·基列莱特.png`、
k06 `Hayase_yuuka_keiyuu_V1_02 For KKS.png`、k07 `Jeanne Alter V1.2.png`、k08 `Jeanne V1.11.png`、
k09 `KK_007604.png`、k10 `KK_019440.png`、k11 `KK_091207.png`、k12 `KK_095755.png`。

**沒有 k01**：當初 `Copy-Item` 把檔名裡的 `[` `]` 當成通配符，所以是 11 張不是 12 張（`-Path` 會把它們
當通配符而**靜靜跳過**，要用 `-LiteralPath`——又一個「會安靜少做事的工具，長得跟做完了一模一樣」）。
**KKS 原作參考圖一張都沒有**，所以 KKS 那五張的目的是「預設對開臂之間變了什麼、該不變的有沒有變」，
不是「像不像原作」；k04 當反面（應逐位元相同）。

## 一之十一、讀卡器跑的是編輯器目標的 DLL（所以拍圖與建置會互鎖，B 線 2026-12-04）

`CardReaderDevelopment.cmd` 跑的是 **`UnrealEditor.exe -game`**（`run_card_reader_development.lua`），載入的是
**編輯器目標**的 DLL，**不是 game 目標的 exe**。後果有三個，這幾輪都踩到了：

1. **拍圖本身就會鎖住這棵樹的編輯器 DLL**，所以 A 線那次 `OpenKoikatsuEditor` 的 `LNK1104`
   （`UnrealEditor-OKHGShading.dll` 被鎖）是 B 線的讀卡器造成的，不是誰違規。
2. **建了 game 目標不等於讀卡器拿到新程式**。`2b1299007`（06:05:17）之後，讀卡器用的
   `UnrealEditor-KKUnityBundle.dll` 還是 06:02:59 那份，game 目標的 `OpenKoikatsu.exe`（06:04:30）讀卡器
   根本不用——**那時去拍只會量到舊行為**。協調者（我）先前說「拍圖走 game 目標不需要編輯器」是錯的。
3. 所以順序固定：**A 線建編輯器 → 回報 `UnrealEditor-KKUnityBundle.dll` 時間戳 → B 線 claim slot 拍 →
   拍完 `reader_stop` 並 release**。每趟都要這樣收尾，否則兩邊互鎖。

**換了建置就是新的仪器**：三格對照要全部用同一份新 DLL 重拍，不沿用舊建置拍的格子（那個差可能來自建置
本身）。順便可做一次驗證：**同一個預設，新舊兩個建置拍出來應逐像素相同**（新 DLL 只多了一個預設關閉的
開關）——這同時檢查「預設關閉真的零行為變化」與「建置本身沒帶進別的變化」，不同就停下來查。

**`busy=-` 是「忙碌清單是空的」**（`OKReaderScreen.cpp:2054`，`OKBusy::Running()` 為空時回 `-`）；讀不到
時 `screen_busy` 回 `unreadable: …`，守門把它當成忙。所以那四張 rejected 帧當時**真的不忙**，守門沒有漏洞。

## 二、怎麼切成兩條線

兩條都會動共用程式碼，所以**檔案所有權分清**：

- **A 線（資料正確性，Rust）**：只動 `Tools/ok-extract`。
- **B 線（畫面對照，證據）**：只動讀卡器／UE（`Plugins/KKUnityBundle`、`Source/OpenKoikatsu`）與量測腳本。
  B 線若認為 `ok-extract` 要改，寫成一條有畫面證據的回報交給 A 線，不要自己改。

### A 線：KK 開卡資料
1. **Unity 5.6 的 QualitySettings**（分歧 A）。照 `kk_decomp` 確認 KK 的 texture quality／aniso
   實際值，給 `quality_2019` 之外補一個 5.6 的 layout（或換成按 `unity_version` 分派）。
   **反面測試**：故意餵錯版本字串，要 FAIL；不准解析失敗退回一個「通過」的數字（AGENTS.md 的規矩）。
2. **uncensor 選擇**（分歧 B）。女卡不該掛 `o_dankon`；身體要照卡自己的 `KKEx`／KK 的
   `UncensorSelector.cfg` 選，選不到就用 KK 原版身體，**絕不 random**。
3. **頭髮目錄與 external mesh**（分歧 D）。查 `cat 101~104` 在 KK 的 `abdata/list/characustom`
   裡的欄位與 KKS 差在哪。
4. **缺 mod 的降級**：對照 `kk_decomp` 的 `ChaControl` 載入流程，確認原作缺 GUID 時填什麼，
   把 `item missing` 變成「照原作降級 + 回報清單」。
5. 共用程式碼規矩：`cargo check --release`（含 `--no-default-features`）、
   `cargo test --release --lib`、建 `OpenKoikatsu` Development 與 `OpenKoikatsuEditor`，
   提交帶「驗證：」行。**建置前單獨跑 `may-build` 讀結束碼，不要接管線。**

### B 線：畫面對照
1. 把 KK 原作遊戲（`F:\Koikatsu\Koikatsu1\Koikatu`）的人物編輯／Studio 打開，12 張卡逐張載入，
   **正交投影**、同服裝同姿勢同光照，拍原尺寸圖存檔。
2. 讀卡器（`CardReaderDevelopment.cmd`，`設定 › 遊戲目錄` 指到 KK）同樣 12 張、同機位，拍原尺寸圖。
3. 逐張比，列出差在哪（膚色、臉部 rim、牙齒／舌頭、頭髮顏色、衣服顏色與遮罩、身體頂點數）。
   **用 `Tools/image_region_diff.lua` 只比 3D 視窗**，不要整窗（FPS 讀數與「已載入3D」提示會污染）。
   噪聲底要在**這個矩形、這個亮度、這個後處理**下重新量一次 A-vs-A。
4. 每個守門都要反面測試，而且要確認守門方式選對（毒化 shader 名字畫面可能完全不變，那時只能靠計數）。
5. 判顏色與細部件一律看原尺寸圖，縮圖只用來挑要看哪張。

## 三、結案條件
12 張卡在讀卡器裡：
- 開得起來（已成立），**而且**
- 與 KK 原作同機位、正交投影下，差異只剩「使用者沒裝的 mod 造成的缺件」，
  而那些缺件與原作在同樣缺 mod 時的樣子一致，並且讀卡器有把缺的 GUID 列出來。

## 四、紀錄
做錯的事與修正寫 `Docs/ERROR_LOG.md`。角色卡與原作／mod 資料不進版控，`D:\KKS人物卡\test`
與 `Saved/Tests/KKCompat/` 都只留本機。

## 一之十二　兩個量測對不上，先查範圍；缺 mod 的空槽，判準是原作實拍

### KKS 的「兩側對不上」不是矛盾，是覆蓋範圍不同

A 線查出 KKS 那邊的差異落在 **outfit 3／4**，而讀卡器只載第 0 套。所以之前
「A 線量到有差、B 線拍不出差」兩邊都沒錯，量的根本不是同一個範圍。
B 線拍 KKS 的 `all` 組時要切到 outfit 3／4。

規矩（給三方）：**「兩個量測對不上」第一個要查的是它們量的是不是同一個範圍。**
不要先去找哪一邊的工具壞了 —— 範圍不同時兩邊的工具都是對的，而那種情況下
「其中一邊壞了」永遠能找到一個聽得通的理由。

### 三個落點的解包相同（我的假設被否掉）

A 線照抄行號：Texture6 `_NormalMapForMatCap`（:589-590）、Texture17 `_NormalMap`
（:105-112）、Texture20 `_NormalMapDetail`（:98-99）全是同一套 AG 解包，各自
`mad(r.wy, 2, -1)`。所以「對 `_NormalMap` 套這個補償按構造就不該套」這條路斷了，
`reach=all` 不能用這個理由判錯，只能靠 c03／c10 的那一拍。

### `_DetailNormalMapScale`：量到的連結，不是主張

`KKUTSProgram.inl:120` `r5 = mad(cb0[67].zzz, r5, r7.xyw)`，`cb0[67].z` ＝ 偏移 1080
＝ `_DetailNormalMapScale`，它是 `_NormalMap` 與 `_NormalMapDetail` 的混合權重，
而那**正好**是差分表裡兩組不同的那一項（幫忙的五張 1.5／c03 1／**c10 2**／c12 1）。

A 線自己標成「下一個可測項，不是主張」—— 對，這是量到的相關，不是機制。
派給 B 線在 `reach=all` 下毒化 c10（2 → 1.5），走運行期 `ok.Mat set`，不建 DLL；
**正控先做**（0 與一個很大的值，畫面必須明顯變化），往回改回 2 要落在那張卡自己的底內。

### 旗標層那個實驗取消，理由是結果已被既有量測決定

不是「預測它和預設一樣」。是：那個組態與預設只差 ≤1.3 LSB，遠在噪聲底之下，
而「預設有斑塊」已經拍過 —— 所以這個實驗的結果**已經被既有量測決定了**，拍它
不會增加任何資訊。另外 A 線查出那個 sRGB 旗標是 `clothes_texture.rs:704` 那側
**硬寫的 1**、和儲存最後一步的 `linear_to_srgb_u8` 成對，所以只在 UE 側翻旗標
會「更錯」而不是無效。

規矩：**一個結果已被既有量測決定的實驗，不要再跑。**

### 缺 mod 的空槽：判準是原作實拍，不是宣告推導

A 線把 `eyelineUpId` 的原作行為查清楚了（`ChaControl.cs:3457` 無條件
`SetTexture`，`GetTexture` 在清單裡找不到 id 就回 null，所以 `eyelineUpId=99999999`
時兩份眼線材質都被賦 null），這一步是照抄程式的，可信。

但接下來那一句 ——「Unity 對 null 的處理是換上那個 property 宣告的預設貼圖」——
是從文件／記憶推的，不是量到的。它大概率成立，但它和「眼線材質落在哪一族
（白 ⇒ 實心色塊，黑 ⇒ 整條消失）」合起來是**兩層推導**，而我們有一條一層都不用推
的路：**原作就在這台機器上，09 號卡的 `eyelineUpId=99999999` 就是缺 mod 的真實狀態，
直接在原作裡開 09 號拍眼線**。

結案條件寫的判準本來就是「缺口與原作在同樣缺 mod 時的行為一致」，所以
**原作的實拍畫面本身就是答案**，宣告推導只是對它的預測。

`nipId` 那一刀是**同一類**：c09 的乳頭貼圖槽被拿空（36659 → 0）之後，空槽畫出什麼
同樣由宣告決定。所以兩格一起量，一趟原作實拍拿兩樣東西（眼線區、乳頭區），
原尺寸裁圖、同機位、正交投影，並記下原作那側有沒有在 log 裡報缺 mod。

**先寫下預測再拍**：預測對了，「Unity 的 null → 宣告預設」升為已證實，`eyelineUpId`
的修法隨之定案；預測錯了，那比眼線本身更重要 —— 它會影響我們所有
「缺 mod ⇒ 空槽」的落點。

印 shader 名那一步不取消，但從「前置」降成「拍完之後用來解釋為什麼是那個樣子」。
順序：先拍原作 → 再補 shader 名 → 再動 `eyelineUpId`。

### `nipId` A/B 的範圍判定通過

```
c09       new nip=0      old nip=36659   CHANGED
c07 c08   new nip=62796  old nip=62796   same    ← nipId=0、沒有 resolve 列
其餘 KK   new nip=0      old nip=0       same
```

整批只有 c09 一張變，正是「缺 mod 的 id 不拿同號原版當替身」應有的範圍，而
c07／c08 不動是一個反面區分 —— 它證明這一刀不是「整批清空」。

## 一之十三　`nipId` 結案；空槽那一格的判定權在圖，不在宣告

### `nipId`（A 線 2f83adb40）結案

```
c09        new nip=0      old nip=36659   CHANGED   ← 原本畫的是原版那一列 cw_t_nip_005
c07 c08    new nip=62796  old nip=62796   same      ← nipId=0、沒有 resolve 列
其餘 KK    new nip=0      old nip=0       same
11 張 KKS  全部 same
```

成因：缺 mod 的 id 不拿同號原版當替身。範圍是量到的（`OK_NIP_SAME_NUMBER=1` 還原舊行為做 A/B），
不是推的。**c07／c08 是天然的反面測試** —— 它們的 `nipId` 是 0、卡片沒指名任何 mod，
兩邊都該畫原版第 0 號，這一刀沒把「本來對的」改掉。

驗證：630 tests passed／0 failed、兩個 cargo check 0 error、`OpenKoikatsu` 遊戲目標 Succeeded。
`OpenKoikatsuEditor` **刻意不建**，停在 07:49:59 那份 DLL 等 B 線三方對照收工 —— 對，
那一趟跨了建置就全部作廢（「改了建置就是換了一把尺」）。

給 B 線的預期：**c09 的乳頭貼圖槽從 36659 bytes 變空，其餘 22 張畫面不該有任何變化。**

### `deftex=` 這個讀數掐掉了「靠族名猜」

A 線加了 `shader-prop` 的 `deftex=`（`m_DefTexture.m_DefaultName`，就是 Unity 對 null 會換上的那張），
量到原作的 `main_item`／`toon_glasses_lod0`／`main_skin`／`create_*`／`toon_textureanimation`
**全部 `white`**，而我們移植的綁定表裡 nose／brow／eye-white 那幾族是 `black`。

所以它用這個讀數**推翻了自己上一輪的推導依據** —— 不能靠族名猜，必須讀原作對
`toon_eyew_lod0` 的宣告。這是一次自己把自己的候選掐掉，記一分。

### 空槽那一格：判定權在圖，宣告只是預測

原作那側照抄程式的部分可信（`ChaControl.cs:3457` 無條件 `SetTexture`，`:3494` 查不到 id 回 null，
所以兩份眼線材質都被賦 null）。眼線材質量到是 `Shader Forge/toon_eyew_lod0`。

但**宣告到畫面之間還有一層沒量**：Unity 在這支 shader、這個 property 上真的會換上 `deftex` 嗎？
那兩份材質會不會本來就帶著自己的貼圖、根本走不到 null 那條路？這些只有畫面能回答。

而且實拍有一個比掃宣告便宜得多的形式：**原作裡有些卡的 `eyelineUpId` 是正常的** ——
拿一張正常的和 09 號擺在同機位同光照，兩張眼線區的原尺寸裁圖並排，差異就是
「id 查不到時發生了什麼」的直接讀數。正常那張是自己的對照組，不需要任何宣告知識。

順序定為：**先拍（正常卡 vs 09 號）→ 再掃宣告**。畫面決定修法；宣告拿來解釋為什麼是
那個樣子、以及確認 `deftex` 那條通路成不成立。兩件都做，判定權在圖。

A 線把實拍換成繼續找宣告而沒說原因，不過有一個成立的理由：開原作會和 B 線搶磁碟 IO。
所以不是判它錯，是把次序訂回來。

### 扫不到不等於沒有（「範圍列白」那條的新實例）

`toon_eyew_lod0` 在 608 個 bundle 裡 0 筆，**不等於它沒有宣告**。還沒排除的落點至少三個：
不在 bundle 裡而在 `resources.assets` 或主程式；是 **KK（Koikatsu 1）** 那邊的 shader
而掃的是 KKS 的 bundle（主線就是 KK 卡，這條特別要查）；被 mod 的 shader 包覆寫過
（`KKUTS` 那包就是這樣進來的）。

這是 AGENTS.md「一個把副檔名列白的 grep，找不到時長得跟『不存在』一模一樣」的新實例
（那次是漏了 `*.inl`）。**所以 0 筆要寫成「我掃過的範圍是 X，這個範圍裡 0 筆」，
不是「沒有宣告」。**

## 一之十四　`_DetailNormalMapScale` 是 lerp 權重且 c10 超範圍；它解釋程度差，不解釋損傷本身

### A 線更正自己：不是放大器，是 lerp 權重

```
宣告：type=3（Range）  def=0  範圍 0…1      ← c10 的卡存 2，超出滑桿上限，執行期不 clamp
:107-114  r7.xyw = (2a-1, 2g-1, z)         ← 純 _NormalMap 解出來的法線
:115-118  r5     = 和 _NormalMapDetail 混合後的法線
:119      r5     = r5 - r7.xyw
:120      r5     = mad(cb0[67].z, r5, r7.xyw)   ← lerp(純 _NormalMap, 混合後, w)
```

所以 **w=0 ＝ 只用純 `_NormalMap`、detail 完全不參與；w=1 ＝ 完全用混合後的；w=2 ＝ 往混合方向外插**。
`_NormalMap` 在任何權重下都在場，所以權重**不是**「`_NormalMap` 改動的放大器」——
A 線上一則那句講得太鬆，自己換成了精確的說法。

兩個新事實：**c10 存的 2 超出宣告範圍 0…1**；**宣告預設是 0，所以卡片沒有這一筆的卡根本不混 detail**。

對測法的影響：**正控用 `w=0` 最乾淨**（只剩純 `_NormalMap`）；`1.5 → 2` 之間的差別是
**外插幅度**，不是「強度大小」，判讀時不能講成後者。

### 這個機制解釋到哪裡（洞不准關）

按這個讀法，**w=1 ＝ 不外插**，而 **c03 ＝ 1、c12 ＝ 1，它們在 `all` 下一樣受傷**。
反方向還有一個反例：**幫忙的五張是 1.5、同樣外插、卻變好了**。

所以狀態寫成：**權重解釋損傷程度的差，不解釋損傷本身。**
不接受在這個洞還開著的時候把它寫成成因 —— 這正是巡檢規則第 3 條要防的那件事：
守門響了，先替它找一個聽得通的理由就會在這裡停住，而外插這個理由**剛好也成立**，
所以更難發現它只覆蓋了一半。

### 由它帶出的預先登記預測

**`all` 下 c10 的損傷應該明顯大於 c03**（2 的外插 vs 1 的不外插）。
成立 ⇒ 權重確實解釋程度差；不成立（兩張差不多，或 c03 反而更重）⇒ 連「解釋程度差」也放下。

### `_overtex1` 的宣告預設兩側都是 black

```
KKUTS / KKUTS_Tess / KKUTSalpha / KKUTSitem / KKUTShair …     _overtex1 type=4 deftex=black
Shader Forge/main_skin / main_skin_low（原作自己的身體）        _overtex1 type=4 deftex=black
```

預先登記的預測（一句）：**原作 09 號的乳頭區應該和「沒有疊圖」一樣，不是一塊純色。**

眼線那一半還沒有預測 —— `toon_eyew_lod0` 的宣告未找到，而 A 線拒絕從族名猜（對：
我們移植的綁定表裡 eye-white 那幾族有 `white` 也有 `black`）。

### 原作實拍由 B 線做，A 線給預測

A 線提的兩條理由都採納：
1. **儀器已經在 B 線手上**（它剛跑過原作 CharaStudio ＋ 探針）。A 線從零搭第二條取圖路，
   等於多一套沒驗過噪聲底、沒驗過正交／同狀態／原尺寸裁圖紀律的儀器。
2. **啟動 KK 會寫它的 config，而 A 線這側的 `--oklib` 量測正在讀 F: 那棵樹** ——
   兩件同時做，它的量測輸入會在中途被改掉而且不會有人知道。這和沙盒複製 DLL 那件
   是同一族（「改前的證據要在重建之前取」）。

所以 B 線那一趟多拍 09 號的**乳頭區**與**眼線區**，外加一張對照：
**原作裡 `eyelineUpId` 正常的卡**，同機位同光照 —— 兩張眼線區並排就是
「id 查不到時發生了什麼」的直接讀數，不需要任何宣告知識。這兩張是判準，不是補充材料。

## 一之十五　實拍把「黑 ⇒ 消失」量掉了：Unity 的內建 black 是不透明的

### 乳頭區：預測命中，`nipId` 的判準到位

原作 09 號的乳頭區是**淡淡的乳頭、沒有色塊**，和 A 線的預先登記預測
（`_overtex1` 兩側 `deftex=black` ⇒ 和「沒有疊圖」一樣）一致。這一格收掉。

圖是 B 線手上 00:30 同一套探針拍的 `F:\OpenKoikatsu\Saved\Tests\KKShotCoord12\`
（同機位同光照、原尺寸、graded），**所以不必啟動 KK** —— 不寫 F: 那棵樹的 config，
A 線正在讀的 `--oklib` 量測輸入不受影響。B 線自己把上一輪的理由延伸對了。

### 眼線區：二分法被推翻，藏著一個沒量的假設

A 線給的框架是「白 ⇒ 實心眼線色塊（原作自己壞）；黑 ⇒ 整條眼線消失（真分歧）」。

實拍：**原作 09 號兩眼周圍是一大塊不透明黑色** —— 兩個都不是。

成因：**Unity 的內建 `black` 貼圖是 RGBA(0,0,0,1)，alpha ＝ 1，不是 0。**
所以 `_MainTex` ＝ `black` 得到 RGB 全黑、**alpha 全不透明** ⇒ 畫出來就是一塊實心黑，
和圖完全吻合。那句「黑 ⇒ 消失」裡藏了「black 是透明的」這個從沒量過的假設。

**後果：`toon_eyew_lod0` 的宣告就算掃出來是 `black`，也不代表眼線會消失。**
`white` ＝ 不透明白、`black` ＝ 不透明黑，**兩者都是實心色塊，差別只在顏色**；
真正決定會不會消失的是 shader 怎麼用那個 alpha，那是另一件要讀的事。

這是「實拍是判準、宣告只是預測」那條規矩第一次真的擋下東西 —— 如果照宣告推下去，
我們會拿「黑 ⇒ 消失」去設計修法，而原作根本是一塊黑。

### 這一格可能沒有分歧，所以先不動程式

缺的最後一筆是**我們這側在 09 號上畫什麼**，而那張圖 B 線手上就有（三模式的預設組）。
已派它把**原作 09 號眼線區 vs 讀卡器 09 號眼線區**並排，原尺寸：

- **我們也是一塊實心黑** ⇒ 這一格**沒有分歧，`eyelineUpId` 整件收掉**。
- **我們畫的是正常眼線**（保留了 prefab 自己那張）⇒ 真分歧。按結案條件
  （缺件要與原作在同樣缺 mod 時一致），我們比原作「好看」仍然算差異，要動。

對照卡是第二順位：A 線指出 12 張裡哪幾張的 `eyelineUpId` 正常，B 線拿一張正常的
和 09 號並排，確認那塊黑真的來自 id 查不到、而不是這張卡本來就那樣。

**還要量一件：那塊黑的範圍。** 是否正好落在眼線那片面的位置？若它比眼線片面大、
蓋到眼周皮膚，就不只是 `_MainTex` 換成 black 這一條通路 —— 兩份材質裡 `materials[1]`
是 kage／陰影那份，它也被賦了 null。**範圍對不上就不能把成因寫成「只是 deftex=black」。**

### 街區那邊同一類的兩個洞（C 組）

**第 2 項**：整串 JSON 比對改成逐欄位之後，**紅消失也可能是因為新比對根本沒看那個欄位** ——
「我把會響的那個鈴拆了」和「鈴本來就響錯了」長得一模一樣。所以要先說出原本的差異
落在哪個欄位，再確認 stock／claims／ListenRecent／SexDesire／TopicPoints 這五個判定涵蓋得到它。

**第 3 項**（Campus.Save）：C 組找到 `OKStreetSocialCampus.h:108-109` 讀檔時丟掉重複的課，
而測試的 5 門是同樣的空白預設、正好被刪；真實存檔裡 6 門有名字的課都在。成因講得通，
但**去重的鍵還沒驗**：鍵是完整內容 ⇒ 測試資料問題成立；**鍵只是課名 ⇒ 兩門不同課恰好
同名就會被刪一門，那是真缺陷**，而且會被「測試資料爛」這個正確的理由蓋住。

## 一之十六　更正上一節：宣告是 `white`，黑色來自 `_Color`（這個錯是協調者犯的）

### 先更正三件，其中一件是協調者給錯的成因

**(a) 「A 線掃的是 KKS 的 bundle」是錯的。** 它每次 `shader-prop`／`shader-space` 用的
遊戲根目錄都是 `F:/Koikatsu/Koikatsu1/Koikatu`（KK）。撤回。

**(b) 「A 線把實拍換成找宣告」這個指責不成立。** 它確實給了理由（B 線在拍、exe 占著、
既有裁定它不動 E 樹）。那一輪只該訂次序，不該帶這句。

**(c) 一之十五那節的成因是錯的 —— 宣告是 `white`，不是 `black`。**
協調者寫的「原作那塊黑來自 Unity 內建 `black` 是 RGBA(0,0,0,1)、不透明」整段作廢。
A 線掃到的宣告（`bo_head_00`／`bo_head_50`／`chara/54/chara_data_00`，6 條）
**`deftex` 全部是 `white`**。

真正的機制：`ForgeEyeWhiteLodProgram.inl:29/:31` 是 `r0.xyz * cb0[4].xyz`，
`cb0[4]` ＝ 偏移 64 ＝ `_Color` ＝ `materials[0]` 被賦的 `eyelineColor`（`ChaControl.cs:4131`）。
`:11-13` 的 `if (a - 0.5 < 0) clip(-1)` 門檻是編進 blob 的 `0xbf000000`，正是 `_Cutoff` 的預設 0.5。
所以 null→white 給的是 `a=1`（**一個像素都剪不掉**）、rgb=1，**顏色整個由 `_Color` 決定**。

那句「black 是不透明的」是**從畫面是黑的反推出一個機制**，而那正是這個專案最常犯的錯
（AGENTS.md 那條），這次是協調者自己犯的。`_overtex1` 那一格的 deftex 確實是 black，
但乳頭那條預測沒有用到 alpha，所以不受影響。

### A 線自己抓到了「範圍列白」那個陷阱

它上一輪的「0 筆」是**自己的掃描範圍漏掉**：掃的是 `oo_base`／`mm_base`／`mt_eye*`／
`mt_face*`／`custom`／`list`／`sprite`／`communication`，而 **`bo_head*` 從來沒進範圍** ——
眼線材質掛在頭上，那是最該先掃的一個。它並指出自己「用 0 筆去支撐『只能靠移植的表』，
**等於把一個範圍漏洞當成了證據層級的理由**」。

新規矩：**一個按名字猜出來的掃描範圍，和一個完整的掃描，在輸出 0 筆的時候長得一模一樣。**

附帶收穫：宣告與我們移植的 `ForgeEyeWhiteLodBindings.inl:17-20` **逐項相同**
（連 `_shadowcolor` 的小數位），所以這同時是移植表的一次正控。

### 眼線那一格：分歧成立，但範圍還對不上

實拍（`KKArms1204\row_eyes_c09.png`）：**原作每隻眼周圍各一圈不透明黑**；
我們畫正常眼線加淡紫粉眼影、沒有黑塊。⇒ **分歧成立，`eyelineUpId` 不能收**
（我們比原作好看，按結案條件仍算差異）。

預測的狀態是「方向對、缺一筆」：實心這一半命中，**顏色那一半要看 09 號卡的 `eyelineColor`
是不是黑／深色**。是 ⇒ 機制閉合；不是 ⇒ 還有別的東西在決定顏色。

**範圍對不上，所以不准寫成「`eyelineUpId` → 實心色塊」就完事。** B 線量到黑塊是
**包住整隻眼的圈**（上緣貼到眉下、下緣到下眼瞼以下、內外眼角都超出眼裂），
而 `eyelineUpId` 按名字只管上眼線。要查兩格：`materials[0]`（本體）與 `materials[1]`（kage）
各自蓋住 mesh 的哪一塊；以及同一個 id 有沒有餵給別的槽（下眼線、眼周陰影），
09 號那些欄位是不是也 resolve 不到。**對不上就只寫「眼周有一大塊對不上」，不指名部件。**

### `_DetailNormalMapScale`：整條否掉，不只是「只覆蓋一半」

c10／`all`／torso／髖部矩形，每格都讀回 `set on 3 material slot(s)`：

| 格 | 作用 | 對原樣 w=2 的差（mean_in／worst） |
|---|---|---|
| w=20 | 正控 | 5.6／19.0，畫面整體偏亮 ⇒ **指令到得了落點** |
| w=0 | 正控 | 0.71／2.0 |
| w=1.5 | 量測 | 0.24／0.6，與底同級 |
| w=2 往回 | 回檢 | 0.06／0.4，在底內 |

**最硬的一筆：`w=0` 下髖部團塊與中線照樣在** —— detail 完全不參與，團塊還在 ⇒
它不在這條通路上。連「解釋 c10 比 c03 傷得重」都不成立（`all` 的傷害 mean_in 約 25，
而整個 0…2 區間只動 0.71）。

`w=0` 只差 0.71 不是「正控沒過」：它的意思是**這張卡的 detail 貼圖本身貢獻很小**，
而 `w=20` 已經把「指令沒到」關掉了。所以上一節那個「洞」的處理方式改變 ——
**不是機制只覆蓋一半，是整個機制被否掉。**

另一個可重現性讀數：本格原樣與 `tw_all` 那一輪的 c10 相差 0.06／0.4，`all` 兩次啟動之間可重現。

### 閾值探針：沒有單一門檻，斑塊漸進擴張

c01 torso，預設 build，每格讀回 `set on 3 material slot(s)`：

| 值 | 對原樣 2 的差 | 原尺寸目視 |
|---|---|---|
| 1.2 | 2.57／67.7 | 乾淨，和 0／1 同型 |
| 1.5 | 1.57／57.6 | 上胸開始浮出幾道淡淡的硬邊 |
| 1.8 | 0.82／42.9 | 小塊硬邊斑塊明顯出現 |
| 2（往回） | 0.00／0.0 | 和原樣逐像素相同 |

讀法：每一塊都是硬邊，但面積隨值逐步擴大，不是全身在某個值一起翻過去 ——
像是每個像素各自有一個跨越點。**B 線明寫「這是觀察，我沒證明截斷發生在
`sqrt(1-dot)` 那一步」**，這個區分是對的。

### `reach` 的方向成立（但還欠一筆才裁默認值）

- **c03**：`matcap`≈預設。髖部那兩塊淡色陰影**在預設裡就有、KK 沒有**，`matcap` 沒加深它、
  也沒有中線界線；最大差在左髖旁，`matcap` 的淺色條紋少了、比較平滑（0.41／12.9）。
  ⇒ 朝 KK 微近或不變，**不是回歸**。
  所以「`all` 讓 c03 長出團塊」要改成「`all` **加深**了一個預設就有的東西」——
  不是新生成的，是既有問題被放大。
- **c10**：`matcap` 的變化不在髖部而在**胸部**（去掉預設那片 `_MatCap`=0.4 的弱硬邊淺斑）
  ⇒ **更接近 KK**。
- **c01／c05／c11**：硬邊斑塊全部消失，明顯更接近 KK。
- 反面四張（c06／c12／c07／c08）全在底內。

**仍欠的一筆：c03 的 `changed_px 0` 配 `mean_in 20.1`。** 這兩個數不可能同時成立
（`all` vs 預設，c10 是 24.7／78.5／4310）。可能是閾值吃掉、兩個數來自不同量法、
或**工具在那一筆解析失敗退回 0**（本月踩過的那一個）。權重那條被否掉之後，
這一筆的權重更高 —— 現在沒有別的候選機制在解釋「c03 在 `all` 下到底有沒有受傷」。

### 兩個新立案的既有問題（和這兩條臂無關）

- **缺件**：KK 自己那種大塊 toon 陰影（髖部 V 形暗區），我們三種模式都沒重現。
- **多餘**：腹部的中線竖帶，預設／`matcap`／`all` 三格都在，KK 沒有。

兩個各自獨立、和 `reach` 無關，這一趟不要碰（會把變量攪在一起）。

### 乳頭區與髮色

- 原作淡乳頭（A 線預測命中），我們現行 DLL 畫**兩塊很大的粉色乳暈疊圖** ——
  正是 `nipId` 要消掉的。A 線補建 editor 後用同一矩形複拍，順手抽兩三張別的卡
  確認它們沒動（A 線的預期：只有 c09 變）。
- 髮色：原作淺棕、我們橘色，**原作圖是 graded、沒量、只記下** —— B 線守住了
  「判顏色前先知道那張圖有沒有過調色」。不屬於這一趟。

### 街區那兩格

**第 3 項結案為測試資料問題**，去重鍵是 `Name|Weekday|Slot`（`OKStreetSocialCampus.h:120-121`），
不是只有課名 —— 同名不同時段都保留，同時段本來只能有一門；空名直接丟棄，測試那 5 門正是空名。
**協調者擔心的那個真缺陷不存在**，被兩行程式關掉。

**第 2 項**：C 組答不出原本差在哪，於是把 Info 改成印出第一個不同的位置＋前後各 120 字、
兩份都印，再按落點分三路，補第六個判定之前不下結論 —— 對，答不出來就讓工具說。
加一條判準：**「只是順序不同」這個結論本身也要有證據** ——
把兩份按鍵排序後再比，差異消失才算順序問題。順序和掉欄位在「第一個不同的位置」那個
讀數裡長得很像。

## 一之十七　`changed_px` 的門檻把 c03 判成沒受傷；`reach=all` 放棄，`matcap` 待一個解釋

### c03 那一筆：第一種解釋成立，兩個數都是真的

`changed_px` 的定義（`Tools/ok-game-mcp/src/main.rs:574-579`）：

```
let d = (luma(a) - luma(b)).unsigned_abs();   // 0..255
if d > 80 { big += 1; }                        // changed_px = 亮度差 > 80 的像素數
```

c03 的 worst tile 是 52.5（最差那塊 24×24 的平均差），**全程沒有任何像素跨過 80**，
所以 `changed_px 0` 與 `mean_in 20.11` 同時成立。c10 的 worst 78.5 才有 4310 個像素跨過。

完整原始 JSON（同命令重跑逐字相同，**不是解析退回 0**）：

```
{"block":24,"changed_in":0,"changed_out":0,"changed_px":0,"in_px_total":230400,
 "mean":5.22,"mean_in":20.11,"mean_out":2.72,"region_px":[544,500,1056,950],"tile":52.5}
```

系統性檢查：同一張表裡 6 行是同樣情形（c11／c03／c10／c09 的 matcap、閾值 1.8、毒化 w=20），
原因都一樣。

**新規矩（B 線自己得出的，比這一筆更值錢）：一個只抓劇變的計數，拿來說「沒變」的時候，
長得跟真的沒變一模一樣。** 那個 0 差點讓協調者把「c03 在 `all` 下沒受傷」當成事實，
進而把權重那條機制判成完整。往後只用 mean／mean_in／worst 判，`changed_px` 只當
「有沒有劇變」的旁證。

### 狀態：`all` 的傷害是真的，而解釋它的機制沒有了

c03 mean_in 20.1（底約 0.07）、c10 24.7／worst 78.5。程度差成立，
但傷害本身在值 1、不外插的 c03 也在，而 `_DetailNormalMapScale` 已被 `w=0` 那一筆否掉。

### 裁定一：`reach=all` 放棄

對 c03／c10 有真實傷害、對 c06／c12 與五張 KKS 也會動，而且**沒有任何機制解釋那個傷害**。
不再為它拍圖。

### 裁定二：`matcap` 還不預設打開 —— 先要一個解釋

`matcap` 和 `all` 套的是**同一個補償**（重現原作的 de-gamma），只差落點。
同一個補償對 matcap 法線那個落點讓畫面更接近 KK，對 body `_NormalMap` 那個落點卻造成傷害 ——
**這個不對稱本身需要解釋**。

派給 A 線：**原作建立這兩張法線貼圖，走的是不是同一條程式路徑？**

- **同一條** ⇒ 同一個補償對兩者都該成立，而 `all` 的傷害說明別處有問題，
  **`matcap` 不能預設打開**（它只是碰巧對了一半）。
- **不同條**（例如 matcap 那張經過 `ImageHelper` 的 de-gamma，body `_NormalMap` 是直接從
  bundle 取的、已經是 linear）⇒ 補償只該套在 matcap 那個落點，**可以談預設打開**。

查出來才裁預設值。不拿解釋不了的東西去改所有卡的畫面。

### 眼線：A 線的預測被 12 張原作圖否掉一半，並留下一筆矛盾

`F:\OpenKoikatsu\Saved\Tests\KKArms1204\grid_eyes_kk12.png`：

- **有色塊 7 張**：c01／c02／c10 **白**，c09 **黑**，c04／c05／c11 **淡紫**。
  **形狀一樣、顏色隨卡變** ⇒ 和「顏色由 `_Color`＝`eyelineColor` 決定」一致，
  而且是 7 張的規律不是一張。**但仍只是相關** —— 還沒把每張的 `eyelineColor` 讀出來對上。
- **沒有色塊 3 張**：c03、c06、c12。
- c07 被頭髮擋住判不了；c08 原作上有一大片花紋面罩蓋住雙眼，**不能當乾淨的反面**。

**最硬的一筆**：c03 與 c01 的 card_id 都是 9986、guid 也一樣，**結果一張有色塊、一張沒有**。

**但在追機制之前要先排除兩件可能讓這個矛盾整個消失的事**（不從「看起來矛盾」反推機制）：

1. **那個 9986 是哪個欄位的 card_id？** 若不是 `eyelineUpId` 本身，兩張卡的 eyeline
   根本不是同一個值，矛盾不存在。
2. **c03／c06／c12 的 `eyelineUpId` 實際是多少，在原作那側 resolve 得到嗎？**
   最省事的解釋是**它們的 id 本來就有效** —— 那就不是「拿掉 id 卻沒色塊」，而是「沒拿掉」。
   這一條不排除，後面全部白做。

**第一刀：出一張 12 列的表** —— 每張卡一行：`eyelineUpId` 的值、原作側 resolve 得到／不到、
`eyelineColor` 的 RGBA、B 線量到的色塊有／無／判不了。

- 「resolve 不到」與「有色塊」完全對上，且顏色與 `eyelineColor` 對得上 ⇒ **機制閉合**。
- 有卡 resolve 不到卻沒色塊 ⇒ 真的還有別的開關，那時候才去找（候選先別猜）。

### B 線手上的次序

等 A 線補建 `OpenKoikatsuEditor` 的 DLL 時間戳 → `nipId` 複拍（c09 乳頭矩形
＋ c01／c07／c08 當對照）→ KKS outfit 3／4。
B 線 08:21 已收工、slot 已 release、E ini 已逐位元還原，**exe 現在是 A 線的**。
ERROR_LOG 已按新說法改正並本機提交 `4b7388ac6`（c03 寫成「加深既有髖部陰影」，
並補了 `changed_px` 門檻那段）。

## 一之十八　眼線的機制閉合了，但它自己的否證條件觸發了：c03 是唯一真矛盾

### 機制閉合（每一節都有量到的依據）

A 線加了 `colors=`（純 log），印原作賦給那個槽的 `_Color` 是哪個卡片欄位、值多少：

```
c09  eyelineUpId  cat=412 card_id=9986 rows=1 installed=false original=99999999
     materials[0]._Color=eyelineColor(0,0,0,1)              ← 純黑
     materials[1]._Color=skinMainColor(1,0.9367,0.9167,1)
c08  eyelineUpId  cat=412 card_id=8 rows=0 installed=no-row original=8
     materials[0]._Color=eyelineColor(0.9762,0.8865,0.6624,1)
```

鏈條：`SetTexture(null)`（`ChaControl.cs:3457`）→ 原作 bundle 的 `deftex=white`
（608 個 `chara` 裡 3 個 bundle、6 筆）→ `a=1` 過不了烘在 blob 裡的 `_Cutoff` 0.5 的 clip
→ `rgb = 1 × _Color` = (0,0,0) → **一塊實心純黑**。**預測兩半都命中。**

### 範圍那一段：形狀改對了，而且沒量的部分沒寫成結論

- **不是兩個槽一起空掉**：`eyelineDownId`（cat 413）c09 是 **14、rows=0、沒被拿掉**，
  下眼線在原作裡是正常的。
- **`materials[0]` 與 `[1]` 不是兩塊面片，是同一個 renderer 上的兩份材質**：
  `ChaControl.cs:4122/4123` 兩行都是 `base.rendEyelineUp.materials[0]` 與 `[1]`，
  吃的是**同一個 `eyelineUpId`**（key 不同：`EyelineUpTex` 對 `EyelineShadowTex`），
  顏色分開（`:4131` → `eyelineColor`，`:4150` → `skinMainColor`）。
- 我們這側的 log 也只有兩份受影響、沒有第三個：
  `cf_o_eyeline`、`cf_o_eyeline_kage`，同 `cat=412 id=9986`，同 `toon_eyew_lod0`。

**A 線明說「那個面片覆蓋整隻眼這一句我沒量，所以不寫成結論」** ——
照 AGENTS.md 那條，能貼的只有上面這些，面片實際覆蓋到哪裡要量頂點範圍。
「眼周有一大塊對不上」就是目前能說的全部，不指名部件。那個 mesh bbox／UV 量測值得加，排後面。

順帶的顏色順序推論可接受（`materials[1]` 是 skinMainColor 接近白、`materials[0]` 純黑，
看到黑 ⇒ 本體那份蓋在陰影那份上面）：只有兩種可能，畫面直接選掉一種，是判定不是猜。

### 12 張全表（我們這側的 resolve 結果）

```
c01 c02 c03 c04 c05 c09 c10 c11   card_id=9986  guid=8246asdf.GS_UpperEye            → 99999999
c06                               card_id=764   guid=yanmod.charamake                → 99999999
c07                               card_id=1899  guid=moderchan.CharamakerSupportMOD  → 99999999
c12                               card_id=9996  guid=8246asdf.UpperEyes              → 99999999
c08                               card_id=8     rows=0 沒有 resolve 列               → 8（正常）
```

### A 線自己設的否證條件觸發了

它寫的是「要是有被拿掉的卡在原作裡沒有黑圈，這一格就不能照現在的說法收」。
B 線的 12 張 head 圖（訊息交錯，A 線還沒看到）：**c03／c06／c12 沒有色塊**，而這三張都被拿掉。
所以「11 張都該有黑圈」在三張上不成立。

### 兩張可能被一個沒排除的東西解釋掉

A 線給的是**我們這側**的 resolve 結果（`installed=false`），而要問的是**原作那台機器上**
resolve 得到嗎 —— 那是不同的問題，B 線拍的原作游戏有它自己的 mods 樹。

- **c06**（`yanmod.charamake`）與 **c12**（`8246asdf.UpperEyes`）的 guid 和別人不同。
  原作那台若裝了這兩個 mod，它們的 id 在原作裡**本來就有效** ⇒ 畫正常眼線 ⇒ 沒有黑圈，
  **和機制完全不衝突**。第一步就是去原作那台的 mods 樹查這兩個 guid 裝沒裝；裝了就從反例名單劃掉。

### c03 是唯一真矛盾，下一刀收窄成這一件

**c03 與 c01 的 card_id 都是 9986、guid 都是 `8246asdf.GS_UpperEye`** ——
同 guid 同 id ⇒ 在原作那台上兩張的 resolve 結果**必然相同**。而 c01 有白色塊、c03 沒有色塊。

所以「畫不畫」被另一個東西決定，而那個東西不是這個 id。要查 c01 與 c03 在眼線這條路上還差什麼：

- 眼線那個 renderer 在 c03 上**存不存在／有沒有 submesh**（`cf_o_eyeline` 與
  `cf_o_eyeline_kage` 在 c03 的 log 裡有沒有出現）。**「`active` 不等於畫得出東西」這條在這裡適用** ——
  要看的是有沒有 renderer、有沒有 submesh，不是只看 active 旗標。
- c03 有沒有別的欄位把它關掉（眼線的透明度／權重／ME 覆寫 `_Cutoff` 或 `_Color.a`）。

**這一格定案之前 `eyelineUpId` 不動畫面。**

另外 **c08 這個反面測試目前是空的**：原作上有一大片花紋面罩蓋住雙眼，不能當乾淨的反面。

### `_DetailNormalMapScale` 整條撤回（A 線自己撤的）

連「解釋程度差」那半也收掉，寫成**這個 float 不在這條因果鏈上**，
`[cut: mottle]` 的成因欄繼續留空。

## 一之十九　`[cut: nipId]` 完整結案；街區的存讀檔兩項也結案

### `nipId` 的證據鏈（這條線上第一個完整的）

A 線 `2f83adb40`，B 線以 DLL 08:31:16 複拍，torso 機位，對 07:49 那組預設：

| 項目 | 讀數 |
|---|---|
| 成因 | 缺 mod 的 id 不拿同號原版當替身 |
| 原作對照 | `KKArms1204\row_nip_c09_after.png`（原作｜改前｜改後），原尺寸：兩塊大粉色乳暈消失、剩淡淡乳頭形狀，**與原作一致** |
| 局部守門 | c09 乳頭矩形（544,250 512x250）mean_in 3.99／worst 39.2；**矩形外 mean_out 0.07 在底內** ⇒ 變化只在該動的地方 |
| 對照卡 | c01 0.06／0.4、c07 0.04／0.5、c08 0.09／0.5，整窗都在底內 |
| 用的是新 build | log 有新加的 `colors=`、`eyelineDownId cat=413`、`nipId cat=423` 各行 |

### 兩筆證據的意義不同，不要混用

**c01 不是這一刀的反面測試。** 它的 `nipId` 同樣查不到（`A-fan.Nipples`，original=99999999）
而畫面沒動，但原因不是「這一刀沒改到本來對的」，而是**它本來就不在波及範圍內**：
按 A/B 表 c01 屬於「其餘 KK」，`new nip=0 / old nip=0` —— 舊行為在它身上也沒拿到替身
（99999999 沒有同號原版可冒充）。所以它是「不受影響的樣本」，不是「被保護住的樣本」。

**真正的反面測試是 c07／c08**：`nipId=0`、沒有 resolve 列，兩邊都畫原版第 0 號
（`62796` 那張貼圖**被保留了**）—— 那才證明沒有誤傷。

兩者都該留：**c07／c08 守住「沒有誤傷」，c01 守住「範圍沒有外溢」。**

### KKS 那一趟的目的降級

`reach=all` 已裁定放棄，所以 `all` 組的 KKS 讀數**從「評估要不要用」降成「記錄它會動到什麼」** ——
拍下來存檔，不為它多領 slot。還需要的是 `matcap` 的讀數：它若在 11 張 KKS 上逐位元相同，
「完全不碰 KKS」這個性質就被獨立證實，那是它當預設候選的一個支柱。

### 街區：存讀檔兩項結案

**第 2 項（CollectedTopicInventoryAndEffects）**：整串比對的唯一差異是 `talks_remaining 0→5`，
成因是讀檔時正規化成 `Max(Talks, OKStreetDefaultTalkBudget)`（`Rules.h:1611`）⇒ **量法錯**。
C 組沒有停在「大概是順序」，而且**補了第 6 項按這條規則去查 `TalksRemaining`** ——
新比對涵蓋得到原本會紅的那個東西，鈴沒被拆掉，只是換了一個問對的問法。提交 `239c62259`。

**第 1 項（Campus.Save）**：去重鍵是 `name|weekday|slot`、空名直接丟（`Campus.h:120-121`）；
真實存檔讀回後「我的課表」截圖 6 門課都在（`Play-20261204T082431`）⇒ 測試資料問題。

**加派：測試資料要修，不能留著永遠紅。** 一個永遠紅的測試和一個壞掉的守門是同一種東西 ——
大家會學著忽略它，等哪天它紅的原因變了就沒人注意。修完要做反面測試
（把去重那行暫時改成只用 name，測試必須紅）。

### #23：不再靠運氣掐時機

兩趟都沒命中指名的那條路，而 C 組**誠實報了沒命中、沒拿別的來源冒充**
（第一趟是 `reading time`，第二趟 `everything eaten (alone)`，照規矩都作廢）。

裁定不再領 slot 掐時機，改用 debug 開關**直接製造那個分支的條件**：在她開始說
topic item answer 的那一刻讓桌子立刻完成。命中率 100%、可重現、一趟就夠。
依據是既有規矩：**寧可把窗口放寬或把閾值放大，也不要去製造一個罕見的輸入。**

那個開關自己要先過正控：log 印出 `table done` 的 scene 秒與她那句的起止秒，
**兩者重疊才算條件成立**，不重疊的那趟照樣作廢 —— 開關只是讓我們掐得準，不是讓我們少驗一步。

## 一之二十　眼線的成因是 ME 的 `_MainTex` 覆寫份數；裁定「缺件要一致，污損不複製」

### 成因（量到的，三張全對上實拍）

原作裡 **ME 在 `ChaControl.ChangeTexture` 之後跑**，所以某一份材質只要卡片存了 ME 的
`_MainTex`，那個 null 就被換回真貼圖、那一份不會變色塊；**沒有 ME 覆寫的那一份才留著 null
→ 整片實心，顏色是那一份自己的 `_Color`**。

```
c01  ME _MainTex 只有 cf_O_eyeline            → kage 留 null ⇒ 實心 = skinMainColor(1.000,0.919,0.893) ≈ 白
c03  ME _MainTex 三份都有（eyeline／kage／low）→ 沒有一份留 null ⇒ 完全正常
c09  ME MainTex role=head 總共 0 筆            → 兩份都實心，本體那份 eyelineColor=(0,0,0) 蓋在上面 ⇒ 黑
```

**三張全部對上 B 線的實拍**（c01 白、c03 無、c09 黑），而 **c09 那一筆是先登記後量** ——
A 線先在訊息裡寫下「預測 c09 兩份都沒有 ME 覆寫」，然後才跑出 0 筆。

**c01 vs c03 同 guid 同 card_id 卻一張畫一張不畫，矛盾解掉了**：差別在 ME 覆寫的份數。

### 比成因更值錢的一段：儀器的活性證明

A 線上一輪用同一個 grep 得到 12 張全 `(none)`，而那行 log **根本沒裝上**
（`diagnostics` 要 `OK_DIAG`／`OK_APPEARANCE_PROFILE`）。它自己說「差點第二次把儀器的沉默
當成排除」，而修法是：**現在每張連 `ME MainTex role=head` 的總筆數一起印，
「0 筆眼線而總數非 0」才算量到的沒有。**

這把「沒裝上的儀器」和「量到的沒有」從長得一模一樣變成分得開的兩件事，
比既有那條（「儀器只裝了一半，它的沉默被當成排除」）更進一步 —— 那條說的是會出錯，
這條給了辦法。已收進 AGENTS.md：**每一個「沒有」旁邊都要帶一個非零的總數當活性證明。**

### A 線撤回的那條（12-04 的第四次）

它從 log 的形狀（c01 只印 kage 一行、c09 印兩行）反推出「兩份材質各自判查不查得到」，
再當事實轉述。真相是 `head_body.rs:395` 的 `(cat==408).then_some(pupil_property)`
在 cat 412 傳 `None`，**兩份走完全相同的判定，不可能一份過一份不過**。
它去讀程式才發現，這個順序對。

### 範圍量到了，所以現在可以指名部件

```
skinned cf_O_eyeline nv=364 aabb x=[-0.073,0.073] y=[0.046,0.089] z=[0.049,0.089]   （公尺，一個 mesh 含雙眼）
```

所以「包住整隻眼、上到眉下、下過下眼瞼」**就是上眼線這片面片本身**，平常靠貼圖 alpha
過 `_Cutoff` 0.5 那道 clip 剪成一條線。不是另一個更寬的部件，也不是好幾個槽一起空掉
（`eyelineDownId` 在 c09＝14、c03＝14、c06＝21，都沒被拿掉）。

之前只能寫「眼周有一大塊對不上」，現在可以寫部件名 —— 因為範圍是量出來的。

### 還對不上的一格（不蓋過去）

c04／c05／c11 實拍是**淡紫**，而它們的 `skinMainColor` 分別是 (0.9509,0.9213,0.8872)、
(0.9765,0.9150,0.8886)、(0.9600,0.8966,0.8448)，**都是偏暖膚色、不是淡紫**。
所以「色塊顏色 = 那一份的 `_Color`」在這三張上還沒對上。
`_shadowcolor` 預設 (0.6298,0.6403,0.7470) 偏藍紫是候選，**但沒量，不寫成成因**。

已請 B 線看那三張原尺寸圖裡淡紫塊是不是分**亮暖／暗紫兩段**
（能分兩段 ⇒ 兩份材質各自可見；整塊均勻淡紫 ⇒ 另一回事）。

### 裁定：缺件要一致，污損不複製

這一格是取捨不是量測，所以寫成一條**可被推翻的規則**，而不是一次性的裁量：

> **原作在缺 mod 時畫出的東西，要分兩類：**
> - **「缺件」——該有的東西不見了**（少一件衣服、少一個配件、少一層貼圖）：
>   **我們要一致地少。** 這是結案條件說的那種一致。
> - **「污損」——資料的缺失被直接畫成畫面上的壞東西**（實心色塊蓋住五官、整片塗黑、
>   UV 亂掉的噪聲）：**我們不複製。** 我們畫出最接近作者意圖的結果，並把缺的 GUID 列出來。

理由三條，都不是「好看」：

1. **那塊色塊不是任何人的意圖**，它是「貼圖沒了而 alpha clip 無從下手」的副產品。
   複製一個副產品不叫相容。
2. **它依賴一個暫時狀態**：使用者哪天裝上 `8246asdf.GS_UpperEye`，原作就正常了。
   把它寫進我們的行為，等於把「現在沒裝」固化成「我們就長這樣」。
3. **它會被當成我們的 bug**。一張眼睛被黑塊蓋住的卡，使用者不會讀成
   「忠實重現原作在缺 mod 時的行為」。

**所以 `eyelineUpId` 這一刀的內容是**：保留 prefab 自己那張貼圖（即現狀，畫正常眼線）、
不動渲染 —— 但把 `8246asdf.GS_UpperEye`、`yanmod.charamake`（c06）、
`moderchan.CharamakerSupportMOD`（c07）、`8246asdf.UpperEyes`（c12）**確實列進讀卡器的缺件清單**。

結案條件本來就要求「讀卡器有把缺的 GUID 列出來」，這一格正好是它的用處：
**我們不複製污損，但也不隱藏「這張卡用了你沒裝的 mod」這個事實。**

**動之前先確認**：那幾個 GUID 現在已經在缺件清單裡了嗎？
在 ⇒ 不需要改程式，只要把這個偏離與理由（連同原作的實際行為）寫進計畫，
讓以後對照的人知道差異是刻意的。不在 ⇒ **那才是要修的東西，而且比眼線本身重要** ——
缺 mod 沒被列出來，使用者就分不清「我們壞了」和「你少裝了」。

### 建置（B 線等的那件）

`UnrealEditor-KKUnityBundle.dll` = **2026-12-04 08:31:16**（61,602,816 bytes）、
`OpenKoikatsu.exe` = 08:30:28，兩個目標 `Result: Succeeded`，`OKHGShading` 也連上了
（上輪那個 `LNK1104` 沒再出現）。

## 一之二十一　更正協調者兩件（`installed=` 的範圍、顏色的措辭）；KKS 那組的目的轉換

### `installed=` 本來就是原作那台的 mods 樹 —— 我錯了兩次

`extract.rs:3215-3226`：

```
let mods_dir = game_root.join("mods");
let guid_index = find_guids(&mods_dir, Some(&wanted));
```

A 線每次量測傳的 game root 都是 **`F:/Koikatsu/Koikatsu1/Koikatu`** —— 就是 B 線拍圖那棵樹。
所以 `installed=false` 的意思**本來就是「原作那台機器上沒裝」**。

我先前說「A 線掃的是 KKS」，這次說「它給的是我們這側的 resolve」，**兩次都是沒去讀它的輸入
是什麼，就替它的讀數加了一個限定詞。** 兩條都撤回。

A 線自己講明循環性（獨立再掃那棵 mods 樹是同一個函式的同一個輸入）也是對的 ——
那確實不算獨立驗證，而且不需要再驗：真正獨立的那一側就是 B 線那台原作遊戲本身。

**所以 c06／c12 不能用「原作那台裝了那兩個 mod」劃掉反例名單**，那條解釋作廢。

### 顏色的措辭撤回：是「那一份材質自己的 `_Color`」

不是「顏色由 `eyelineColor` 決定」。`cf_O_eyeline` ＝ `eyelineColor`、
`cf_O_eyeline_kage` ＝ `skinMainColor`（`ChaControl.cs:4131`／`:4150`）。

**後果比措辭本身重要：c01 的 `eyelineColor` 也是純黑，而色塊是白** ——
照舊說法它會被判成反例，照「那一份的 `_Color`」才對得上。
**一個措辭不精確到會製造假反例的程度，就已經是個錯誤**，不是用詞問題。

### c06／c12 的新解釋：同一條機制，不需要例外（預先登記）

> **c06 與 c12 在眼線那幾份材質上都有 ME 的 `_MainTex` 覆寫（至少不存在沒被覆寫的那一份），
> 所以不留 null、不畫色塊。**

- **成立** ⇒ 「7 有／3 無」整個被同一條機制解釋完，不需要任何例外，這一格的成因閉合。
- **不成立**（c06 或 c12 有某一份沒被覆寫，卻也沒有色塊）⇒ **還有第三個東西在決定畫不畫**。

這個預測不需要新的量測 —— A 線那張 12 張 ME 表本來就要跑，而它會自動判。

### 淡紫那一格的判讀補充

- **能分亮暖／暗紫兩段** ⇒ 兩份材質各自可見，那麼「哪一份留 null」這個模型要加一層
  （兩份都可見時誰蓋誰）。
- **整塊均勻淡紫** ⇒ 顏色不是單純來自某一份的 `_Color`，另一回事。

### KKS 那一組：目的轉換

outfit 3／4 原本是為 **`all`** 選的（KKS 的差異落在那兩套）。`all` 既然放棄，
這一組現在的用途是另一件：**把「`matcap` 不碰 KKS」的覆蓋面從第 0 套擴大到 3／4 套** ——
之前驗過的 11 張 KKS 都只是 outfit 0，而「不碰」要在實際會用到的服裝上都成立才算支柱。

PASS 條件是「兩組畫面沒有超過底的差異」，**不是**「找到 `all` 動了什麼」。
拍到差異 ⇒ `matcap` 的「不碰 KKS」在那一套上不成立，那比 `all` 更重要，立刻報。

**底要重量**：outfit 3／4 是新服裝、新畫面內容，而底是
「這個矩形＋這個亮度＋這個後處理＋這張卡」的屬性，不能沿用 outfit 0 那組的底。

### 「逐位元相同」這個詞要配得上證據

先前（包括協調者自己）寫過「c06／c12 與 11 張 KKS 逐位元相同」。要分清：

- `image_diff` 回 `mean 0.00 / worst 0.0 / changed_px 0` ⇒ **「在量測精度內相同」，不是 byte-identical**。
- 真的 byte-identical 要比檔案雜湊或逐 byte 比，那是另一個操作。

**不要求做 byte-identical**：`matcap` 不碰 KKS 已經有一條結構性證據
（A 線的落點表：KKS 那 11 張沒有 matcap 覆寫，那個乘數是 0、乘以零影響不到畫面），
畫面這組是第二條獨立證據，只要在底內就夠。但**報告裡要寫實際用的是哪一個**，
不要用強度高於證據的詞。

### B 線的切服裝守門（判通過）

不需要加新指令：`control.OutfitCombo`（choice，「服裝 1」到「服裝 7」）可直接設；
`kk_reader_shots.lua` 新增 `--control key=#N`，設完等重載，**再從 `controls` 讀回 value，
必須等於所選那一項，否則判 FAIL、不拍**。另新增 `--widgets` 把整份控件清單寫進檔案。
這正是「送出的指令要讀回它的輸出」。

## 一之二十二　街區 #23 結案；一個印舊值的 log 比印錯值更危險

### #23 結案（走到了指名的那條路）

`Play-20261204T083652`，貞德點檸檬塔，桌上剩 7% 時按話題物件「星砂」：

```
topic part 1/3   scene 17468401.5 s，桌上剩 7%
the table is done at scene 17468407.2 s; it waits for her line:
    topic item answer, scripted line collected-p32-17287, her voice     ← 指名的那條路
她的三段回答            408.5、419.5、423.0 說完，最後一段可讀到 426.3
her line is done at scene 17468427.3 s; the wait lets go (everything is eaten …)
```

**放行在可讀時間之後 1.0 s，沒有切句。** 等待來源是 `topic item answer`（不是
`her voice (free talk)`、不是 `reading time`），三樣都在。

C 組**沒有加那個 debug 開關**，又靠掐時機跑了一趟（剩 7%），這次運氣好。
結果有效就收，不為程序把有效證據作廢。但那個開關的價值不在這一趟，在以後 ——
**這條分支現在只能靠掐時機重現，要當回歸用就得有開關**。證據既已到手，
不花 slot 補它，記成待辦：「`topic item answer` 這條等待分支無法穩定重現，要回歸需加 debug 開關」。
下次遇到「窗口掐不準」的格子，先加開關再跑。

### 兩個「小瑕疵」其實是下一刀

```
等待行的 readable until   印的是上一句的舊值 17468225.2
放行行的 TableClearedAt   印的是上一餐的舊值 233.2
```

兩處都是**在設新值之前就先印了**。C 組寫「不影響判定」—— 這一趟確實不影響，
因為它用的是別的欄位。

**但一個印舊值的 log，在判讀時長得跟印對了一模一樣。** 它不會報錯、不會是 0、
不會是空的，它給你一個**完全合理的數字**。這比印錯值危險，因為錯值常常看得出來、
舊值看不出來。

而且這兩行**正是為 #23 加的那兩行** —— 它們存在的唯一目的就是讓人判
「她說完了沒有、桌子什麼時候清的」。下一個人拿這兩行下結論時拿到的是上一句、上一餐的值，
而**那個結論會長得像是驗過的**。

所以修：把兩處的印出點移到設新值之後。改完做反面測試 ——
故意把某一句的 readable until 改成一個可辨認的值，確認 log 印的是這一句的而不是上一句的。

### 這一批清完了

#22、#24、#27、#23 結案；存讀檔兩項結案（第 2 項的唯一差異是 `talks_remaining` 的讀檔
正規化、第 6 項按規則檢查後通過；第 1 項的課表截圖補在 `Play-20261204T082431 shot.0001`）；
四項紅測試裡第 3、4 項判為玩家看不到／輕微手感，留在 `Docs/STREET_ERRORS.md`。

下一件由 C 組自己從清單裡挑，回報時要說**它是什麼**以及**為什麼比清單上其他項更重要**
（玩家看得到的程度、會不會擋住別的工作、修起來要不要動共用程式）。
協調者不替它挑 —— 上一輪就犯過「替它挑了一個不如它自己挑的」（Lan vs 三月七）。

## 一之二十三　協調者的巡檢工具分不出「做完了」和「在等資源」

### 我誤判 B 線「停了沒回報」

實際時間線：B 線 **08:42 就 release 了** 上一個 slot，之後一直在 `claim` 排隊
**等記憶體**（commit free 不夠），**08:48:50 才領到**、剛開始拍。

而我在 `list_sessions` 裡看到它 `isRunning: false`，就判成「跑完就停了、沒回報」，
還寫成失職。撤回。

**一個做完了的 session，和一個在等外部資源的 session，在那個讀數裡長得一模一樣。**
我拿一個分不出這兩件事的工具下了結論 —— 和這幾天一直在要求三條線防的
「沒有活性證明的 0 筆」「印舊值的 log」是同一族，**只是這次壞掉的工具是我的巡檢**。

### 新規矩（三條線都發）

> **等外部資源超過一輪就主動發一則短的說「在等什麼、預計多久」。**
> `claim` 排隊、等別人 release、等建置、等別的線交件都算，一行就夠。

它們比協調者的工具先知道自己在等什麼，所以那一行由它們發最省事 ——
這是給一個分不出兩件事的讀數補上活性證明，做法和要求它們做的完全一樣。

### B 線那一趟的排法（判通過，比要求的細）

- **兩個 `default` 用來量同組態 A-vs-A 的底** —— 正是「底是這個矩形＋這個亮度＋
  這個後處理＋這張卡的屬性，不能沿用 outfit 0 那組」。
- **報告寫 `image_diff` 的數字、不說 byte-identical** —— 用詞配得上證據。
- 先拍 `o3_default`／`o3_matcap`，另領一次 slot 拍
  `o3_default2`／`o4_default2`／`o4_default`／`o4_matcap`。slot 最遲 09:08 release。

### `hide_hair` 與 C063／C064 走 F 樹

`reader_launch lane=f-yvonne no_build` 不鎖 E 的 DLL —— B 線自己想到的，對：
A 線手上有 ME 全表與不對稱那一格，隨時可能要補建，不能卡在 B 線的讀卡器上。

## `eyelineUpId`：成因闭合、裁定不复制（A 线，2026-12-04）

这一格整个走完了。**12 张里 10 张可判的全部对上，0 例外**，而且分成两层、两层各自有依据。

### 第一层：画不画 —— ME 的 `_MainTex` 覆写

原作在 id 被拿掉时照样 `SetTexture(prop, null)`（`ChaControl.cs:3457`，`GetTexture` 在 `:3494` 回 null），Unity 换上 shader 宣告的预设图（量到：`Shader Forge/toon_eyew_lod0` 在原作 bundle 里 `deftex=white`，扫过的范围是 KK `abdata/chara` 的 608 个 bundle，6 笔落在 `bo_head_00`、`bo_head_50`、`chara/54/chara_data_00`）。白是**不透明**的，所以 `_MainTex.a=1` 过不了烘进 blob 的 `_Cutoff` 0.5 那道 clip（`ForgeEyeWhiteLodProgram.inl:11-13`、`:32`），整片面片留下来。

**但 Material Editor 在 `ChangeTexture` 之后跑**，所以某一份材质只要卡片存了 ME 的 `_MainTex`，那个 null 就被换回真贴图、那一份不变色块。没有 ME 覆写的那一份才留 null。

一个 id、两份材质、同一个 renderer（`ChaControl.cs:4122/4123` 都是 `rendEyelineUp.materials[0]`／`[1]`，key 分别是 `EyelineUpTex` 与 `EyelineShadowTex`），所以 c01 与 c03 同 id（9986）同 guid（`8246asdf.GS_UpperEye`）却一张画一张不画 —— 差别是**被 ME 覆写的份数**，不是 id。

### 第二层：画成什么颜色 —— ME 的 **shader** 覆写

ME 覆写的不只贴图和颜色，**也覆写 shader**。空掉那一份是哪支 shader，决定色块是什么颜色：

| 卡 | 412 空掉 | 空掉那份的 ME shader | B 线实拍 |
|---|---|---|---|
| c01 c02 c10 | kage | **KKUTS** | 白，整片 255,255,255（三通道相等） |
| c04 c05 c11 | kage | 无（仍是 `toon_eyew_lod0`） | 淡紫，B 最高 G 最低 |
| c03 c06 c12 | (none) | — | 无色块 |
| c09 | eyeline＋kage | 无 | 黑（`eyelineColor` 纯黑盖在上面） |
| c07 | eyeline＋kage | 无 | **原作侧无法同状态，未验**（原作 head 机位被头发挡住，而原作侧没有按部件隐藏的手段；`hide_hair` 是读卡器的功能，验不到原作。预测仍登记为黑，但两种结果都不改变修法，所以不专程量） |
| c08 | (none) | — | 面罩挡住；它本来就不该有块 |

两支 shader 的宣告就是那两种颜色：

    Shader Forge/toon_eyew_lod0  _shadowcolor = (0.6298,0.6403,0.7470)   偏蓝紫
    KKUTS                        _ShadowColor = (0.6280,0.6280,0.6280)   中性灰
    两支的 _MainTex 都是 deftex=white（KKUTS 那笔量在它自己的 zipmod）

`cf_m_eyeline_kage` 的 `_Color` 是 `skinMainColor`（`:4150`，不管 shader 是哪支都照赋），所以暗部 = `srgb(skinMainColor × _shadowcolor)`：

    卡    skinMainColor              预测            B 线量到
    c04   0.9509,0.9213,0.8872       203,202,213     198,195,215
    c11   0.9600,0.8966,0.8448       204,199,208     200,190,205
    c05   0.9765,0.9150,0.8886       206,201,213     203,193,216   ← 外样本，拍之前登记 ±10

**c05 是外样本**：它没参与任何拟合（它在第一张表里的取样点落在眼线／眼白上被排除），预测写在拍之前，量到两眼共 11 点**逐位元同值**。块内是平的也不是巧合：`ForgeEyeWhiteLodProgram.inl:16-20` 的 toon 是 `(0.5 < mad(_ambientshadowG,0.5,0.5))` 二选一，**硬阶梯，没有渐层**。

还有一个把模型判错的对照：若把 `skinMainColor` 当显示值直接相乘不编码，预测会是 153,150,169（c04），和实拍差 45 以上。所以「乘完再编码 sRGB」是被数字选中的。

**没量的一节，不盖过去**：白组要饱和到 255,255,255，需要亮部乘数 ≳1.05（`srgb(skin)` 只到 255,246,243），**那个乘数没量**。可否证的形式：kage 被 ME 换成 KKUTS 而 `skinMainColor` 明显偏暗的卡，块该是中性灰白不是纯 255 —— 这 12 张里没有这种卡，不为它多拍。

### 裁定：缺件要一致，污损不复制

协调者立的规则（这一格是它的「污损」分支）：资料的缺失被直接画成画面上的坏东西（实心色块盖住五官）**不复制**，我们画最接近作者意图的结果，但缺的 GUID 必须列出来。理由里最硬的一条不是好看，是**它依赖一个暂时状态**：使用者装上 `8246asdf.GS_UpperEye` 原作就正常了，把它写进我们的行为等于把「现在没装」固化成「我们就长这样」。

**所以这一刀不改程式**：保留 prefab 自己那张贴图（现状，画正常眼线）。要确认的那一件量过了 —— 四个 GUID **全部已经在读卡器的缺件清单里**（`--oklib absent-mods`，它就是读卡器「已載入3D，但缺少 N 個 mod」那张清单的来源 `ok_card_absent_mods` → `card_absent_mods`，**不是**开卡的 `item missing` 行，那两个 12-04 被当成同一个读错过一次）：

    c09 count=16  8246asdf.GS_UpperEye ✓  Augh.Nipples ✓
    c01 count=18  8246asdf.GS_UpperEye ✓  c06 count=19 yanmod.charamake ✓
    c07 count=3   moderchan.CharamakerSupportMOD ✓   c12 count=48 8246asdf.UpperEyes ✓

`nipId`（2f83adb40）是同一条规则的另一个分支：那属于「缺件」—— 该有的叠图不见了，我们一致地少，而 `Augh.Nipples` 同样在清单里。**两格不是两次裁量，是一条规则的两个方向。**

### 这一格废掉的三条相关（留着免得有人再走一次）

- **`ME_total`**（头部有几个部件带 ME `_MainTex`）分不开颜色组：紫组 c11=7、c05=7 和白组同值，21 反而出现在三张无色块的卡上，c12 是 35。
- **`skinMainColor` 的 R 是不是 1.0** 在这 6 张上 3/3 完全分开白／紫，但那是事后翻栏位翻出来的，已被 shader 那一层取代。
- **「白组与紫组在资料上完全同构」**（我自己写的）：错的，差别就在 shader 覆写那一栏，当时没去看。

### 范围：是上眼线那片面片本身

量到 `skinned cf_O_eyeline nv=364 aabb x=[-0.073,0.073] y=[0.046,0.089] z=[0.049,0.089]`（公尺，一个 mesh 含双眼）。所以「包住整只眼、上到眉下、下过下眼睑、两侧超出眼角」**就是上眼线这片面片**，平常靠贴图 alpha 过 clip 剪成一条线。不是另一个更宽的部件，也不是好几个槽一起空掉 —— `eyelineDownId` 在 c03（14）、c06（21）、c09（14）都没被拿掉。

## 一之二十四　眼線兩層都閉合（外樣本命中）；`ME_total` 那條線索是我又一次從數字反推機制

### 判別式（兩層，同一條機制）

1. **哪一份材質沒有 ME 的 `_MainTex` 覆寫** → 留 null → 整片實心（決定**畫不畫**）。
2. **那一份的 shader 有沒有被 ME 換掉** → 決定**畫成什麼顏色**。

同一條機制（ME 在 `ChaControl.ChangeTexture` 之後跑）的兩層，不需要第二套解釋。

```
卡   412空掉         kage的ME shader            實拍
c01  kage           KKUTS                      白（中性飽和）
c02  kage           KKUTS                      白
c10  kage           KKUTS                      白
c04  kage           (無)                        淡紫
c05  kage           (無)                        淡紫（外樣本命中）
c11  kage           (無)（stroke → Az/StandardAlphaAlt）淡紫
c03  (none)         —                          無 ✓
c06  (none)         —                          無 ✓
c12  (none)         —                          無 ✓
c09  eyeline,kage   (無)                        黑 ✓
c07  eyeline,kage   (無)                        頭髮擋住，判不了（預測黑）
c08  (none)         —                          面罩擋住；本來就不該有塊
```

**10 張可判、10 張對上、0 例外。** 協調者登記的 c06／c12 預測成立
（兩張的眼線材質都有 ME `_MainTex` 覆寫、沒有一份留 null），
所以「7 有／3 無」整個由同一條機制解釋完，不需要任何例外。

### 兩支 shader 的 `_ShadowColor` 就是那兩種顏色的簽名

```
Shader Forge/toon_eyew_lod0   _ShadowColor/_shadowcolor = (0.6298,0.6403,0.7470)  偏藍紫
KKUTS                         _ShadowColor              = (0.6280,0.6280,0.6280)  中性灰
兩支的 _MainTex 都是 deftex=white（KKUTS 那筆量在它自己的 zipmod，1 個 bundle、21 條宣告）
```

B 線量到：白組整片 **255,255,255**（三通道相等、中性、飽和），
紫組 **B 最高、G 最低**（c04 198,195,215／c11 200,190,205／c05 203,193,216）。**簽名與畫面對上。**

### 外樣本命中（這條線上最強的一份證據）

c05 沒參與任何擬合。A 線在拍之前登記「塊內暗部 = 206,201,213，±10，且塊內應該是平的」。
B 線量到兩眼共 11 點**逐位元同值 203,193,216**，R 差 3、G 差 8、B 差 3，**三通道次序一致、
沒有漸層**。而「塊內平」另有程序依據：`ForgeEyeWhiteLodProgram.inl:16-20` 是
`r1.w=(0.5 < mad(_ambientshadowG,0.5,0.5))` 然後二選一 —— **toon 這支是硬階梯**，不是巧合。

**預測值、通道次序、平坦性三樣一起命中。**

### 協調者那條 `ME_total` 線索錯了

`ME_total` 數的是「**頭部有幾個部件帶 ME `_MainTex`**」，不是「ME 覆寫的 property 筆數」，
所以「c04 多出來 14 筆別的 property」這個讀法從一開始就不成立。而且全表跑完它根本分不開：

```
白組   c01=7   c02=7   c10=7
紫組   c04=21  c05=7   c11=7      ← c05／c11 和白組同值
無塊   c03=21  c06=21  c08=21  c12=35
```

我做的事是：看到 21 vs 7，**沒有去查那一欄數的是什麼**，就拿它當線索並替它配了一個機制。
和 A 線 12-04 踩的那幾次同族（`_Is_NormalMapForMatCap` 的名字切法、從 log 形狀反推
「兩份各自判定」）。

新規矩（已收進 AGENTS.md）：**拿一個欄位當線索之前，先確認它數的是什麼。
一個欄位的意義是一個未經量測的假設，而數字本身永遠看起來像證據。**

**方法與猜測要分開**：「不要只過濾 `_MainTex`」是方法，成立 —— 真正的答案就在同一份 dump 裡，
只是在 **shader** 欄位；「多出來的是顏色覆寫」是具體猜測，不成立。

### 協調者那條排除被採納，並補上它缺的一層

「c01 與 c04 的 `skinMainColor` 幾乎一樣而實拍一白一淡紫 ⇒ 顏色＝`skinMainColor` 單獨
解釋不了」—— 成立。它缺的是 shader 那一層：同一個 `_Color`（`skinMainColor`，
`ChaControl.cs:4150` 不管 shader 是哪支都照賦）進到兩支不同 shader，
一支乘上中性灰再被燈光頂到飽和，一支乘上偏藍紫。

### 標出來的缺口（不阻礙結案）

白組要飽和到 255,255,255 需要亮部乘數 ≳1.05（`srgb(skin)` 只算到 255,246,243），
**那個乘數沒量**，所以「白組是亮部分支被截斷」這一步是推的。

可否證的形式：**哪張卡的 kage 被 ME 換成 KKUTS 而 `skinMainColor` 明顯偏暗，
它的塊應該是中性的灰白而不是純 255** —— 這 12 張裡沒有這種卡，現在驗不了，留著。

**關鍵是它不影響任何決策**：既已裁定不複製污損，白組到底是 255 還是 255,246,243
不改變任何修法。不為它花成本。

### A 線主動廢掉兩條候選

`R=1.0` 分組（事後翻欄位翻出來的，被 shader 那一層取代）與 `ME_total`（量完分不開）。
主動廢掉自己的候選，記一分。

### c07 的那一格由 B 線的 `hide_hair` 順便補上

c07 是唯一可判卻判不了的一張（`eyeline,kage` 都空掉 ⇒ 預測黑，但 head 機位被頭髮擋住），
而 B 線下一趟正是 `hide_hair` 實拍。

**預先登記：c07 在 `hide_hair` 下，兩眼應該各有一圈實心黑**（和 c09 同型）。
成立 ⇒ 全表 11 張可判、11 張對上，成因完全閉合；不成立 ⇒ 第一個真例外。

拍時要**原作那側也藏頭髮**（「對照圖也要同狀態」）；原作側沒有藏頭髮的手段就寫
「原作側無法同狀態」，不拿不同狀態的兩張圖下結論。這件與 `hide_hair` 本身的驗收
（藏得掉、而且只藏頭髮）分開判讀。

**兩件工作本來不相干，但正好互相補得上 —— A 線全表缺的那一格，是 B 線下一趟的副產品。**

## 一之二十五　c07 那一格：我搞錯了側；兩種結果都不改變決策的量測不做

### `hide_hair` 驗不到 c07，是協調者搞錯了側

B 線指出兩件，都對：

1. 那個預測講的是**原作**的畫面，而 `hide_hair` 是**讀卡器**的功能 ——
   藏我們這側的頭髮看不到原作的眼線，而且我們照「污損不複製」本來就不畫黑圈，
   所以那張圖**對預測既不支持也不否定**。
2. **原作側沒有按部件隱藏的手段**（GamePoseProbe 的 card sweep 是整個人物拍），
   照規矩就是「原作側無法同狀態」。

協調者犯的是「驗收要走報告裡指名的那條路」的同族，**只是換的不是路而是側**。

新規矩（已收進 AGENTS.md）：**一個雙側對照的實驗，「在哪一側做」和「做什麼」一樣重要。**

### 裁定：不為 c07 專程做新工作

B 線給了兩個可行辦法（換一個原作機位看得到眼睛、給探針加「藏 `ChaControl.objHair`」的開關），
**兩個都不做**。c07 記成「原作側無法同狀態，未驗」。

理由：

1. **成因已經閉合** —— 10 張可判、10 張對上、0 例外，c05 是外樣本命中，
   「塊內平」還有程序依據（硬階梯那段）。再加一張**確認**的邊際價值很小。
2. **它的兩種結果都不改變修法**：成立 ⇒ 11/11，但既已裁定不複製污損，不會因此多做什麼；
   不成立 ⇒ 說明還有第三個因素，而那個因素同樣不影響修法（我們仍然不複製）。
   **一個兩種結果都不改變決策的量測，不值得花成本** —— 先問「驗出來會改什麼」，
   再決定要不要驗。這條也收進 AGENTS.md。
3. 兩個辦法都要起 KK CharaStudio，**會和 A 線的 `--oklib` 量測搶磁碟 IO** ——
   那正是上一輪才避開的事。

**留一個零成本掛鉤**：以後若有別的理由要再開 KK CharaStudio，
**順便換一個低一點或側一點的正交機位拍一張 c07 的眼區** —— 搭便車，不專程。

### 全表的結論不打折

A 線那一節就按 **10 張可判、10 張對上、0 例外**寫；
c07 寫「原作側無法同狀態，未驗」、c08 寫「面罩擋住，本來就不該有塊」。

**不要為了湊 12 張去降低證據標準。** 10/10 加外樣本命中已經夠支撐成因。

### `hide_hair` 那一趟照原本做

c07 的眼區在那一趟**只記「我們畫什麼」**，不寫成對預測的檢驗。
兩個判讀分開 —— `hide_hair` 本身要驗的是「藏得掉、而且只藏頭髮」。

## 一之二十六　`matcap` 這條臂否掉：原作不可能在兩個落點有不同的解碼

### ME 建立貼圖的那條路完全不看 property 名字

`kk_decomp\plugins\KK_Plugins\KK_MaterialEditor`：

- **`TextureContainerManager.cs:10-32`** —— `TextureKey` 的內容是 **`data`（bytes）＋`format`＋`mipmaps`**，
  `hash` 是 `CRC64(data)` 再 xor 那兩個。**沒有 property。**
- **`TextureContainer.cs:28-31`** —— `TextureContainer(byte[] data)` 調 `Acquire(data)`，
  **不傳 format／mipmaps**，所以永遠是預設（`TextureFormat` 5＝ARGB32、`mipmaps=true`）。
- **`MaterialEditorCharaController.cs:1723`** —— 卡片的貼圖存成 `TextureDictionary[int]`，
  property 覆寫記的是**那個索引**。兩個 property 指到同一索引 ⇒ **同一個 `TextureContainer`、
  同一個貼圖物件**（refCount 共用）。
- **`TextureContainerManager.cs:125-141` / `ImageHelper.cs:71-86`** —— 建立方式固定：
  `new Texture2D(2,2,format,mipmaps)` ＋ `LoadImage`（沒有 linear 旗標），WebP 那條寫死
  `lLinear: false`；接著 `Graphics.Blit` 到 `new RenderTexture(w,h,0)`（預設 readWrite）。
  **整條和 property 名無關。**

### 重量 bytes／crc：「同一張圖」只對 5 張成立，c10 是例外

```
c01 c02 c04 c05 c11   cf_m_body normalmap          crc=f7252ce2404e3272  2048²  a00=0
                      cf_m_body normalmapformatcap crc=f7252ce2404e3272  2048²  a00=0   ← 同一張
c10                   cf_m_body normalmap          crc=707d016fc2fdb7cd  4096²  a00=128
                      cf_m_body normalmapformatcap crc=f7252ce2404e3272  2048²  a00=0   ← 兩張不同
```

A 線自己指出：「那五張是同一張圖」成立，但把 c10 一起算進去就錯。
**結論對、範圍要講明** —— 這種寫法就是要的。

### 否掉的論證鏈

1. 鍵裡沒有 property ⇒ 兩個 property 指同一索引就是同一個貼圖物件（5 張）。
2. 建立方式固定、和 property 名無關 ⇒ c10 雖是兩張圖兩個 key，仍走同一段程式、同樣 format／mipmaps。
3. ⇒ **原作不可能在兩個落點上有不同的解碼。**
4. ⇒ 只套 matcap 那個落點是**原作到不了的狀態**；而兩個都套（`all`）已量到會傷畫面。
5. ⇒ **補償本身是錯的，不是它的 reach 錯。**

**裁定：`matcap` 不預設打開，而且從候選名單移除 —— 不是「暫緩」，是否掉。**

### 最有分量的一段：不對稱有機制，所以「變好」不是證據

解包之後的用法完全不同（`KKUTSProgram.inl`）：

```
matcap 落點  :589 Texture6 用 Sampler8、UV = r1.zw（_NormalMapForMatCap_ST，cb 偏移 528）
             :590 mad(r7.wy,2,-1) 解包
             :591 xy 再乘 cb0[37].z          ← matcap 側獨有的強度，body 那條沒有
             :592-595 z = sqrt(1-dot) 重建
             :596-599 用 v10/v11/v12 轉到世界空間
             :600 mad(cb0[32].xxx, r7, r3)   ← 以權重加進既有法線
             :601-604 再乘 cb4[9..11] 那個矩陣，拿去取 matcap

body 落點    :106 Texture17 用 Sampler14、UV = r1.xy（_NormalMap_ST，cb 偏移 768）
             :107/:108 r7.xy = wy*2（沒有 -1）與 r1.xy = mad(wy,2,-1)
             :109-112 z = sqrt(1-dot) 重建（這段與 matcap 相同）
             :113/:114 r6 = r7+(-1,-1,+1)、r7.xyw = r7+(-1,-1,0)
             :115-117 dot(r6,r5) → 乘 → 除以 r6.z
             :118 mad(r4,(1,1,-1),r5) 混進 detail（Texture20，:98）
             :119-120 以 cb0[67].z lerp
```

不同的 sampler 物件、不同的 UV 與 ST、matcap 側多一個 xy 強度乘法、下游數學完全不同。

**所以同一個錯的上游改動，在兩條不同的下游裡本來就可能一個碰巧好看、一個變壞。**
有了這句，「`matcap` 讓五張卡變好」就不能再當成支柱 —— 這正是當初要那個解釋的原因，
而解釋出來之後它殺掉的是自己那條臂。

### A 線明說不能說什麼（引的是對的那條教訓）

`new Texture2D(…)` 沒有 linear 旗標是**讀程式**得到的，**不是量到執行期的狀態** ——
`QualitySettings`／`RenderTexture` 預設還會再影響一層，正是 12-02 那條
**「資產裡寫著什麼不等於執行時用什麼」**。

所以**不能**說「原作就是 sRGB 取樣、我們照抄就行」。沒有量「正確的解碼應該是什麼」。

### `[cut: mottle]` 的狀態：成因明確、修法未知

- **成因仍成立**：斑塊經由 `_Is_NormalMapForMatCap` 那個權重出現，而原作同樣是 2 卻沒有
  ⇒ 差在我們解出來的 matcap 法線。這條有毒化證據。
- **修法沒有了**：原本唯一的候選（重現 de-gamma 的那個補償）被否掉。

**這是一個合法的狀態，比硬改好。** 不要因為有一個讓五張卡好看的開關就把它留在候選裡 ——
我們現在知道它描述的是原作到不了的狀態。

### 連帶停下的工作（B 線）

**KKS outfit 3／4 不用拍了** —— 那一組的用途是「把『`matcap` 不碰 KKS』的覆蓋面擴大」，
而 `matcap` 既然不會打開，這個支柱不需要了。已拍到的存檔留著，沒拍的不補、不為它再領 slot。
閾值探針與毒化也都收尾在現有結果上。

B 線拍過的圖沒有白費 —— 它們是否掉這條臂的證據鏈的一部分（尤其 c03／c10 在 `all` 下受傷那兩筆）。

B 線接著做 `hide_hair` 實拍與 C063／C064 毛球三聯拍，兩件都和這條臂無關。

### 下一格先回答兩件再動手（照新規矩）

(a) **打算怎麼量「原作執行期，那張法線貼圖餵給 shader 的值是什麼」？**
這是現在唯一能把修法找回來的方向，但它要量執行期而不是讀程式。
(b) **量出來會改什麼？** 若答案是「知道了也不確定能據此寫出正確的解碼」，
那這一格優先級就不高，`[cut: mottle]` 先停在「成因明確、修法未知」，
A 線去清一個能結案的（Unity 5.6 的 QualitySettings、`o_dankon`、頭髮目錄 cat 101~104）。

## 一之二十七　A 線的兩筆提交；KKS o3 的 log 證據；街區 Campus.Save 的雙向反面測試

### A 線 `6ba6aa949`（純 log）與 `8fd132dd4`（ERROR_LOG）

`registered id` 那行多 `colors=`（印原作賦給那個槽的 `_Color` 是哪個卡片欄位、值多少），
另外多印 `eyelineDownId`（cat 413）。並**改掉它自己寫錯的一句註解**
（「宣告若是 `black` 眼線就會整條消失」，而它當時已讀過的程式就否證了那句）——
**一個會誤導下一個人的註解，和一個說謊的守門是同一種東西**，清掉比留著好。

驗證：`cargo test --release --lib -j 8` **630 passed / 0 failed / 565 ignored**；
`cargo check --release` 與 `--no-default-features` 皆 0 error；
`OpenKoikatsu` Win64 Development **Succeeded**（08:30:28）；
`OpenKoikatsuEditor` **Succeeded**（DLL 08:31:16，`OKHGShading` 這次也連結成功）。

### 新規矩（已收進 AGENTS.md `d411d21f5`）

> **一條 log 的出現與缺席，量到的是「執行到那一行的全部條件」，不是那一行文字講的那件事。**

c01 只印 kage 一行，是因為那條 `eprintln` 前面有個早退（`head_body.rs:359` ME 給了
`_MainTex` 就在 `:390` return）—— **而那正好就是真正的成因**。
所以這一類誤讀是**結論錯、方向對**，最容易把錯的機制留下來，也最難發現。

和「活性證明」那條的關係：活性證明說的是「沒有」要帶總數，**這條說的是「有」也一樣**。

### KKS outfit 3（B 線，08:59 停）

**log 那一半是乾淨的證據**：`normal map` 與 `part texture` 行兩邊各 **62 種、0 差異**，
而且 A 線列的 outfit 3 部件（`cf_o_glove_short`、`headacc1`、`top3`、`bot1`）都在 log 裡 ——
**「真的載入了那一套」也是量到的，不是假定的**。這一筆獨立支持「`matcap` 不碰 outfit 3」，
不依賴圖。只是 `matcap` 既已否掉，這個結論現在只有存檔價值。

**圖那一半不下結論**，而這是 B 線自己的節制：數字看起來很小
（k02 full 0.04／0.5、k08 full 0.02／0.4、k08 mid 0.03／0.5），
但同組態 A-vs-A 的底那一輪兩張都 `noshot`、**沒量到底** ——
換個人就會說「0.04 當然在底內」，而那是拿一把沒量過的尺去判。

`k02 mid` 兩輪被角落守門擋成 `noshot` —— 守門在工作，不是失敗。o4 不補。

### 街區 Campus.Save 結案：雙向反面測試

C 組驗的不是「它會不會紅」，是**守太寬和守太嚴各一個方向**：

| 方向 | 結果 |
|---|---|
| key 只用課名 | Fail「expected 6, but it was 5」，**而且第二次上課的星期 3→2** |
| 完全不去重 | Fail「expected 6, but it was 7」 |
| 還原後 | `OKStreetSocialCampus.h` 的 git diff 為空，重建再跑 Success |

第一個方向多拿到一筆：用課名去重不只少一門，**還會讓留下來那門的星期也錯**。

**而測試資料本身就是守門的一部分**：「資料結構（一）」一週上兩次、星期不同（兩門都要保留），
第 7 行完全重複第 1 行（必須丟掉）—— **同一份資料同時壓住去重的兩個邊界**。
這是「改完的測試還守不守得住」該有的做法，不是把資料改到剛好過。

提交 `b80d81dc7`（測試資料修正）、`89b6e593b`（STREET_ERRORS 文檔），兩個 UE 目標 Succeeded。

### #23 結案；debug 開關裁定不做

C 組在協調者那封之前就自然命中，而且這一趟比上一趟更硬：
**`table done` 在 407.2 落在她第一段的說話區間裡**（408.5 說完），放行在 427.3、三段都說完之後。
指名的那條路、條件成立、沒有切句，三樣都在。

**開關不做**，理由與「兩種結果都不改變決策的量測不值得花成本」同族：
現在做它不改變任何當前判定；真正需要它的時候是「這條分支壞了要重現」，
而那時再做也來得及，**屆時還有這一趟的 log 當參照**（scene 秒、三段起止、放行時刻都記著）。
記成待辦：「`topic item answer` 這條等待分支目前要靠掐時機重現，要當回歸就加 debug 開關」。

### 指派：A 線從 KK create-shader ABI 開始，但先估影響範圍

mesh bbox／UV 那個純 log **不做** —— 範圍已經用 `skinned` 那行的 aabb 量到了，
**把一次性的量測變成固定輸出，只有在會重複用到時才值得**。

create-shader ABI 之前先回答：**12 張卡裡有幾張實際走到那條路？** 以及錯了會動到畫面哪一塊。

- 有張數、且動到已看到的差異 ⇒ 直接接上結案條件，全力做。
- 有張數、但動到還沒量過的東西 ⇒ 照樣做，但先拍一張「現在長什麼樣」當改前證據
  （A 線沒有拍圖能力，就把機位與部件寫清楚交給 B 線）。
- **12 張一張都沒走到** ⇒ 它仍是真缺陷，但**不在這條主線的結案路徑上**，降級成待辦，
  改去清 `o_dankon`、Unity 5.6 的 QualitySettings、頭髮目錄 cat 101~104 裡還沒結案的。

理由：那一串（CB 240 對 256、`_ColorMask_ST` 96 對 112、只有 `_PatternScale{1,2,3}{u,v}`、
`_MainTex` 在 index 0、臉那條需要 `Koikano/create_skinface` 而 KK 沒有這支）是**一整片**
要對的東西，沒必要為一條 12 張卡都走不到的路重寫 ABI，除非它擋住別的工作。

### B 線的 `hide_hair` 驗收要盯兩件

1. **藏得掉** —— 頭髮不見了（圖）。
2. **只藏頭髮** —— 這一半要有**計數或別的證據**：比 `hide_hair` 前後
   `normal map`／`part texture` 的**部件種類數**，頭髮那幾種消失、其餘逐行相同。
   12-01 那條教訓就是這個（毒化 shader 名字後畫面仍 pixel-identical，守門只能靠計數）。

**反面測試**：挑一個不該被藏的部件（例如 `headacc1`），確認它在 `hide_hair` 之後**還在** ——
連它也不見了，代表這個開關作用太廣，和「開關根本沒跑到」一樣沒用。

## 一之二十八　create-shader ABI 走到三張、17/17 全被擋；`cb0[37].z` 提前成下一刀

### 走到的張數（帶活性證明）

活性證明：`OK_FLIPDIAG` 的 `clothes bake branches gpu= cpu= passthrough=`
（三項都是 0 就不可能是「沒問題」）。完整組裝跑 12 張：

```
卡    gpu  cpu  passthrough  ABI拒絕  CPU回退  衣服obj  全部obj
c07   0    8    0            8        8        9        35
c08   0    5    0            5        5        5        27
c12   0    4    0            4        4        5        27
其餘 9 張  branch 那行根本沒印，而且衣服 obj = 0（全部 obj 22–23，身體／頭髮／配件都在）
```

**c07／c08／c12 的每一張衣服貼圖都走到了，而且 17/17 全部被 ABI 擋下、全落到 CPU 合成**
（`gpu=0`）。其餘 9 張不是「路沒問題」，是**它們的 outfit 0 根本沒有衣服**。

**這個 3 是下界**，兩個理由：

1. 這一輪只開 outfit 0（log 寫 `card opening outfit 0`）；那 9 張在別的 outfit 上有衣服
   （`absent-mods` 裡就有 pantyhose、shoes），換 outfit 幾乎一定會走到。
2. **`--oklib outfits-check` 走不到這條路**（`clothes_texture.rs:107` 的
   `okstrict::assembling()` 不成立時直接回一張 1×1），所以不能用那個 arm 去湊全 outfit 的數字 ——
   **A 線上一輪差點用它的 log 判「沒有拒絕」，那是無效的。自己把一個會給出假綠的量法掐掉。**

### 錯了會動到哪一塊

那支 shader 做的是「衣服主貼圖 × 顏色遮罩 × 三張圖樣遮罩」⇒ **衣服的顏色與圖樣**
（不是臉、不是遮罩 UV）。拒絕之後走 `apply_clothes_color_mask_sampled`，CPU 重放。

### 不需要拍圖就能判的分歧候選：KK 不能旋轉圖樣

CPU 重放是照 **KKS 語義**寫的 —— `clothes_texture.rs:332` 用 `(rotate-0.5)*TAU` 做圖樣旋轉。
而重量到的 **KK ABI 完全沒有 `_PatternRotator*`**（只有六個 `_PatternScale{1,2,3}{u,v}` 純量
＋ 三個 `_Pattern{1,2,3}Mask_ST` float4）⇒ **KK 的 create shader 根本不能旋轉圖樣。**

判準乾淨（`rotate` 預設 0.5＝不旋轉，`card.rs:1517` `unwrap_or(0.5)`）：

- 三張卡的圖樣 `rotate` **全是 0.5** ⇒ 旋轉這條不成立，CPU 重放在這一點上與 KK 一致。
- **有任何一筆不是 0.5** ⇒ 真分歧，而且 A 線**能指名是哪件衣服的哪個圖樣通道**，
  那時候才請 B 線拍改前證據。

**這是從一個 ABI 差異推出一個可判的畫面分歧，而判準落在卡片資料上而不是畫面上。**

### 提前成下一刀：`cb0[37].z`（matcap 落點獨有的 xy 強度）

A 線在 (b) 裡順手提到「KK 側多一個 `cb0[37].z` 的 xy 強度，那一格我們有沒有對應物還沒查」。
**這一格提前到 sRGB 之前**，三個理由：

1. **它是可查的事實，不是推測** —— 已量到 KK 的 matcap 落點在 `:591` 有這個乘法、body 落點沒有；
   「我們有沒有對應物」讀自己的程式就知道，不需要原作、不需要 B 線、不需要拍圖。
2. **形狀正好對得上整個成因** —— `[cut: mottle]` 的成因是「差在我們解出來的 matcap 法線」，
   而 `cb0[37].z` 是 **matcap 落點獨有的**。漏了它，錯誤就只會出現在 matcap 落點，
   同時解釋了為什麼斑塊跟著 matcap 法線走、以及為什麼 body 落點沒這個病。
3. **兩種結果都有用** —— 沒有對應物 ⇒ **確定的缺失**（不是候選），直接變成修法；
   有對應物 ⇒ 零成本排掉一條。

**但它不是什麼**：不保證就是斑塊的成因 —— 漏一個強度乘法會讓法線整體偏，
不一定產生硬邊斑塊。所以查到「沒有對應物」之後，下一步是**毒化**（在我們這側補上，看斑塊變不變），
不是直接當成修好了。**正控照舊**：設一個誇張的值，畫面必須明顯變化。

### (a) 怎麼量原作執行期：收斂成一個數字

ME 的 `TextureFromBytes` 最後回的是 **`RenderTexture`**（`TextureContainerManager.cs:138-141`），
而 **`RenderTexture.sRGB` 是執行期可讀的屬性**。在原作裡開一張卡之後讀：

```
QualitySettings.activeColorSpace            // Linear 還是 Gamma
var a = mat.GetTexture("_NormalMap");       // cf_m_body
var b = mat.GetTexture("_NormalMapForMatCap");
a.GetInstanceID() == b.GetInstanceID()      // ← 獨立驗證「同一個物件」這個結論
((RenderTexture)a).sRGB                     // ← 決定取樣時會不會 de-gamma
a.graphicsFormat / ((RenderTexture)a).format
```

**這是量執行期而不是讀程式**，正好補掉 A 線自己標出的缺口。
特別值得認可的一點：`GetInstanceID()` 那一行是在**獨立驗證它自己上一則的結論** ——
**一個順手驗掉自己結論的量測，比只驗新假設的強。**

不推薦的另兩條：從畫面反推（就是「從畫面反推機制」）；只讀 `QualitySettings`（它決定
有沒有轉換，不決定那張貼圖參不參與轉換）。

### (b) 量出來會改什麼：改搜索方向，不直接給出解碼

- **`sRGB == true`**（且 Linear 工程）⇒ 原作取樣時確實 de-gamma ⇒ 我們不補償的解碼是錯的；
  但 `all` 已量到傷畫面 ⇒ 結論是「補償方向對、實作錯」，去查我們那段 de-gamma 本身
  （套在 stored PNG 而不是取樣？連 a00／通道一起套了？）。
- **`sRGB == false`** ⇒ 原作讀原始 bytes ⇒ 我們現在的 raw 解碼是對的 ⇒ **補償整個方向錯**，
  成因往 matcap 法線的**重建**那邊找（就是 `cb0[37].z` 那一格）。

優先級**中**：砍一半搜索空間、成本是 B 線開一張卡 eval 幾行，但**不會單獨把修法找回來**，
所以不該擋住能結案的東西。

### 次序

1. **圖樣 `rotate` 那一行純 log**（批准先加）—— 決定 create-shader ABI 這一格全力做還是降級。
2. **`cb0[37].z` 我們有沒有對應物**（讀自己的程式，零外部成本）。
3. **sRGB 那幾行 eval 交 B 線**，排在它現有工作之後（`hide_hair` 九格 → 毛球三聯拍）。
4. 第 1 項降級的話，去清 `o_dankon`／Unity 5.6 的 QualitySettings／頭髮目錄 cat 101~104。

## 一之二十九　旋轉那條不成立；ABI 這格是「慢」還是「錯」要靠 KKS 交叉驗證

### 旋轉不成立（而 `has_png` 是這一則該被認的細節）

新加的那行純 log 帶了 `has_png`，**讓「沒有圖樣」和「沒有旋轉」分得開** ——
正是「問錯名字的缺和真的缺分不開」那條的預防。

```
c07   24 個通道   rot 全 0.5   has_png=true 只有 1 個（tiling=[0.0,0.5] offset=[0.5,0.5] color=粉 0.514,0.144,0.255）
c08   15 個通道   rot 全 0.5   has_png=true 2 個（tiling=[0.0,0.0] color=灰 0.400,0.400,0.400）
c12   12 個通道   rot 全 0.5   has_png=true 0 個
```

**51 個通道裡只有 3 個真的有圖樣圖。** 所以 KK 與 KKS 之間最大那組 ABI 差異
（沒有 rotator、scale／offset 改成純量＋`_Pattern*Mask_ST`）在這三張卡上幾乎完全沒被用到 ——
被擋下的 17 次 bake 絕大多數只是「主貼圖 × 顏色遮罩 × 三個純色」。

### 「排版」與「數學」分開，而且不假定重放是準的

- **慢是確定的**：`gpu=0`、17/17 全走 CPU。
- **錯不錯取決於還沒量的一件事**：CPU 重放（`apply_clothes_color_mask_sampled`）
  和 create shader 的**數學**是否一致。

ABI 差的是**排版**（偏移、slot、sampler），而 CPU 重放重放的是數學、不讀 cbuffer 排版，
所以排版差異本身不會讓 CPU 輸出變錯。**但 A 線明說「我沒有證據說那個重放在任何一側都準」** ——
那一步的節制是這一格還活著的原因。

### 批准的測試：用 KKS 卡交叉驗證 CPU 重放

拿一張 **KKS** 卡的衣服，同一件同時跑 GPU bake 與強制 CPU 回退，逐像素比對。

- 兩者接近（在底內）⇒ **CPU 重放是準的** ⇒ KK 卡的衣服顏色是對的，這一格只剩效能，降級成待辦。
- 兩者差得出來 ⇒ **CPU 重放本身有偏差** ⇒ KK 的 17/17 全走 CPU 就是那三張卡的**顏色錯**，
  立刻接上結案條件，而且那時才需要 B 線拍改前證據（A 線會指名是哪件衣服）。

**這個設計的形狀值得指出來：找一個兩條路都走得通的樣本（KKS 卡），用它校準其中一條
（CPU 重放），再把結論遷移到只能走那一條的樣本（KK 卡）。** 這是交叉驗證，不是拿自己比自己。

**三個條件：**

1. **兩件都測，一件有圖樣、一件沒有。** 只測沒有圖樣的，走到的只有「主貼圖 × 顏色遮罩 × 純色」
   那條最簡單的路，**ABI 差異最大的地方（圖樣的 scale／offset／`_Pattern*Mask_ST`）根本沒被測到**；
   只測有圖樣的，又分不出偏差來自哪一段。兩件結果分開報。
   **而我們這 12 張的實際暴露面在前者** —— 51 個通道只有 3 個有圖樣圖。
2. **先量噪聲底**：同一件衣服跑兩次 GPU bake、逐像素比對，那是這個比對的尺。
   沒有它，「兩者接近」是拿一把沒量過的尺在判（B 線同日才因為底那一輪 `noshot` 而拒絕下結論）。
3. **開關預設關、不改預設行為**；它是**行為開關不是純 log**，所以提交時驗證行要齊全
   （兩個 `cargo check` 含 `--no-default-features`、`cargo test --lib`、兩個 UE 目標）。
   A 線先問而不是直接做，對。

### 磁碟 IO：等 B 線那一趟拍完再跑（理由比禮讓硬）

A 線要讀 `D:\KoikatuSunshinezz` 的 bundle（只讀、不啟動遊戲、不寫 config），
而 B 線的讀卡器遊戲目錄就是那棵樹。

**裁定等它拍完**，不是客氣：**IO 競爭會增加它拍到「讀卡器還在忙時的中間狀態」的機會**，
而那正是 12-04 踩過的坑 —— 它的角落守門擋得住介面，**擋不住忙碌中的中間狀態**，
而那一趟九格每格都要拍。只讀 bundle 不會污染它的輸入，但會拖慢載入，而拖慢載入正好喂那個坑。

這段時間 A 線做 `cb0[37].z`（讀自己的程式，零外部成本，和 IO 無關）。

### 全 outfit 的真實張數不必補

結案條件涉及的是**讀卡器開的那一套，也就是 outfit 0**。
所以**這一格對結案條件的暴露面是 3 張卡的 17 次 bake，不是 12 張**。

全 outfit 的數字只回答「這個缺陷整體有多嚴重」，不回答「結案要不要修它」。
A 線不把它寫成「12 張都走到」是對的，而那個數字**也不需要補** ——
除非哪天結案條件擴大到多套服裝。

那 9 張「沒走到」的成因也量清楚了：**outfit 0 沒有衣服**（衣服 obj = 0，
身體／頭髮／配件都在，全部 obj 22–23）。

## 一之三十　`cb0[37].z` 是 `_BumpScaleMatcap`，排除；排除法需要一張完整的名單

### 排除的依據

`cb0[37].z` ＝ byte 偏移 600。`KKUTSBindings.inl:71`
`{TEXT("_BumpScaleMatcap"),0,600,1,0,0}` ⇒ cb 0、偏移 600、dim 1。
**600/4 = 150 = 37×4+2 ⇒ 正是 `.z`**，對上 `KKUTSProgram.inl:591` 的 `r1.zw = r1.zw * cb0[37].zz`。
名字也對得上它的作用：matcap 法線的 bump 強度。

**我們有對應物、預設值相同：**

- 宣告 `KKUTSBindings.inl:247`：type 3（Range）、**預設 1.0**、範圍 0..1。
- 填入 `KKRuntimeSharedMaterial.cpp:94` 的 `BuildAdditionalLayout`：先給 (0,0,0,0)
  （`_ST` 結尾給 (1,1,0,0)），**然後按名字從宣告表取 `P.Default`** ⇒ 拿到 1.0；
  `Convert(V.Default, V.Gamma)` 對 type 3 不轉換 ⇒ 寫進 `cb0[37].z` 的是 **1.0**。
- 乘 1.0 ⇒ **no-op**，和原作一致。

**卡片沒有覆寫它（帶活性證明）**：六張卡的 `--oklib me-tex` 各有 **1016–1033 筆**
`OKMEVAL … float=` 覆寫，而 **`bumpscalematcap` 一筆都沒有** ——
總數非零 ⇒ 這是「量到的沒有」，不是儀器沒裝。

**結論：排除。** 不是「我們漏了一個強度乘法」—— 兩側都是 ×1。

### A 線標出它不是什麼（而且範圍再收緊一點）

A 線驗的是「綁定表裡有、偏移對、預設值對」，這是**讀我們自己的程式**得到的，
不能說成量到執行期。它舉的一致性論證（若 `cb0[37].z` 被寫成 0，matcap 法線的擾動會整個歸零、
不可能影響畫面；而毒化證據顯示斑塊跟著 matcap 法線走 ⇒ 執行期不是 0）
**只排除了 0，不證明它是 1**。

「我們寫 1.0、原作也是 1.0」這個等式仍然是讀程式得到的 —— 不過兩側都有程式依據
（我們的綁定表、原作 bundle 的宣告，而那張表之前驗過逐項相同），
**所以對「排除一個候選」來說這三樣合起來夠了**。要真正量到得 dump cbuffer，
「可做，但現在沒有理由花」—— 以後若有別的線索又指向它，再去量。

### 管理上的一件事：排除法需要一張完整的名單

`[cut: mottle]` 到這裡已排掉三條候選（`_DetailNormalMapScale`、`matcap` 那條臂、
`_BumpScaleMatcap`），而成因（「差在我們解出來的 matcap 法線」）仍然成立。
**問題收窄了，但排除法只有在名單完整時才會收斂。**

已收進 AGENTS.md：**一張舉例式的候選名單排到最後，會讓人以為「都排掉了，所以成因不在
這條鏈上」，而那是假的。** 排第二條之前就該把名單攤開。

所以派給 A 線的下一件不是查下一個候選，而是回報三件：

1. **現在還剩哪些候選？** 已知兩條：sRGB 那一格（交 B 線）、matcap 法線的**重建**那段
   （`sqrt(1-dot)`、世界空間轉換 `v10/v11/v12`、最後那個 `cb4[9..11]` 矩陣）。
   列成一張表，每條標「要怎麼驗」與「成本」。
2. **這張名單是穷舉還是舉例？** 從 `KKUTSProgram.inl:589-604` 那十六行逐行列出來的才算穷舉
   （那是 matcap 法線從貼圖到用掉的全程）。
3. **名單排空了下一個方向是什麼？** 現在就想。協調者能想到的一條：**不從 shader 鏈找，
   而從貼圖內容本身找** —— 同一張圖在我們這側與原作側解出來的法線**逐像素比**，
   而不是比最終畫面；那會直接回答「我們解出來的 matcap 法線哪裡不對」，正是成因的原話。
   但要原作側 dump，成本高。問 A 線有沒有更便宜的。

三件回答完，`[cut: mottle]` 要麼有一條收斂的路，要麼明確知道它停在哪、為什麼停 ——
**兩者都比繼續一條一條排好。**

## 一之三十一　`hide_hair` 完整結案；順手結掉「三個 actor 哪一個在畫面上」

### 證據鏈八樣齊全（09:02–09:10，F 樹，DLL 02:21 含 `f4d6c4507`）

**計數**：log 的 `OKCharacterMCP camera hide_hair=1 parts=N components=M` ——
C064 4/4、C010 8/8（預期 8、命中）、C002 35/35；三張卡、兩個機位、開關都一致，關掉時同數。
**DumpParts 的 `visible 1→0` 行數正好等於 `components`**（4／8／35）。
還原後 d3 與 d0 的 visible 集合差 0 行。

**名字**（判準：1→0 逐一列出、必須全是頭髮，**而且查材質不只看名字**）：

- C064：`Hsin_hair_3.001`，4 個元件（`M_ForgeItem`，名字含 hair）。
- C010：`cf_hair_*` 七個 ＋ `35_mesh`（材質是 `M_ForgeHairFront` ⇒ 是頭髮）。
- C002：35 個，`cf_hair_*` 為主，另有 `A00_O_kamiO00_0`／`.001`（kami＝頭髮）與 `23_mesh.001`。

**反面**：C010 的貓耳 `on_cateat_l/r`、頭冠 `acs_O_arc01`、`58_meshL.acc`、狐尾 `o_acs_foxtail`
都還在 visible=1；C002 的頭帶 `o_acs_head_headband_00`、緞帶、鈴鐺 `o_suzu` 也都還在。

**圖**（image_diff，整窗，同機位）：

| 卡 機位 | 底（A vs B） | 基準 vs hide_hair | hide_hair vs 按名字藏 | 關回 vs 基準 | 清 HideParts vs 基準 |
|---|---|---|---|---|---|
| C064 正 | 0.06/0.5/0 | 7.77/132.8 | 0.00/0.0 | 0.06/0.5 | 0.06/0.5 |
| C064 背 | 0.07/0.5/0 | 10.99/239.2 | 0.05/0.5 | 0.07/0.5 | 0.07/0.5 |
| C010 正 | 0.08/0.5/0 | 3.98/138.1 | 0.09/0.6 | 0.08/0.6 | 0.00/0.0 |
| C010 背 | 0.06/0.5/0 | 10.66/211.0 | 0.07/0.5 | 0.06/0.5 | 0.06/0.5 |
| C002 正 | 0.04/0.4/0 | 5.86/128.5 | 0.03/0.4 | 0.04/0.4 | 0.04/0.4 |
| C002 背 | 0.05/0.5/0 | 8.03/239.9 | 0.03/0.4 | 0.05/0.5 | 0.05/0.5 |

**底那一格是 0 差異級（≤0.08/0.5）⇒ DumpParts 沒有副作用，不用補純 A-vs-A。**
那一筆同時量了兩件事而兩件都成立 —— 這就是不預先多花那一格的回報。

**第 3 格 vs 第 6 格的登記預期命中**：六格都在底內（C010 正面 0.09/0.6 貼著底）。

**工具自己的反面**：`--control #9` 印 `FAIL control: control.OutfitCombo has no choice #9
(7 choices)`，沒拍。

原尺寸圖在 `F:\OpenKoikatsu\Saved\Tests\HideHair1204\`。

### 意外收獲：結掉「三個 `KKPreviewActor` 哪一個在畫面上」

`hide_hair` 只藏到每張卡三個 actor 中的**第一個**（A0／A3／A6）；
`HideParts` 三個都藏、`1→0` 行數是三倍（12／24／105），**而兩者畫面一致**
⇒ 多藏的那兩份不在畫面上 ⇒ **畫面上的就是第一個 actor**。

這不是這一趟要驗的東西，是從「正控與被測對象畫面一致」順出來的。
那一項在清單上挂了一段時間，現在有答案了。

### 主動報告的邊界：用頭髮 shader 卻沒被藏

C064 的 `coats` 用 `M_ForgeHair` 卻沒被藏 —— B 線沒等人發現，自己列出來並說明
**留著是對的**（它的 role 是衣服，規則按 role 不按 shader）。

**一個「看起來該被藏卻沒被藏」的東西，如果不是自己報出來，下一個人看到會以為開關漏了。**

### C002 的貓耳：不是過寬，是一個限制

C002 沒有獨立耳朵部件（d0 的頭部配件只有頭帶、緞帶、貓尾，三者都留著），
所以耳朵是 35 個頭髮部件裡某一個畫的，**和 C064 狐耳同型（耳朵與頭髮同一個網格）**。

**不判成「過寬」**：被藏的名字全是頭髮部件，耳朵只是長在其中一個網格上 ——
這是資料的性質，不是開關的缺陷；`hide_hair` 的契約是「藏頭髮部件」，而它做到了。

**但要往前推一步，記成限制而不是觀察**：
**`hide_hair` 不能當成「看到被頭髮擋住的東西」的通用手段** ——
在耳朵（或任何長在頭髮網格上的東西）與頭髮同網格的卡上，它會連帶藏掉本該留下的部分。
這件事對使用者可見，所以**寫進 `hide_hair` 的說明**，不要只留在這一趟的報告裡。

**那個二分裁定不做**：B 線說約 6 格能定出是哪一個部件，但先問「知道了會改什麼」——
要做到「只藏頭髮不藏耳朵」得把那個網格拆開，而一個網格一個 draw call、拆不了，
**所以答案不會改變任何修法**。照「兩種結果都不改變決策的量測不值得花成本」，不做。

## 一之三十二　mottle 的候選名單穷舉完成（差一格）；切線框架是首要候選

### 穷舉的名單（`KKUTSProgram.inl:589-604`，matcap 法線從貼圖到用掉的全程）

| # | 那一節是什麼 | 狀態 | 怎麼驗 | 成本 |
|---|---|---|---|---|
| 1 | `:589` 取樣的**貼圖內容**（我們存的 bytes、色彩空間、mip 鏈） | 開著 | B 線那幾行 eval 的 `sRGB` | 低（已交出） |
| 2 | `:589` 的 **sampler 狀態**（Sampler8：filter／wrap／aniso／mip bias） | 開著 | 12-02 查過 aniso 但那是**另一個**落點 | 低 |
| 3 | `:589` 的 **UV**＝`_NormalMapForMatCap_ST`（cb 偏移 528） | 開著 | 讀我們填進去的值，和卡片／原作宣告對 | 低 |
| 4 | `:590` 的**解包通道**（`mad(r7.wy,2,-1)` ＝ alpha＋green） | 開著 | 確認我們存的 PNG 把 x 放在哪個通道（有 `normal_x_from_red()` 開關） | 低 |
| 5 | `:591` `cb0[37].z` ＝ `_BumpScaleMatcap` | **排除** | 已做 | — |
| 6 | `:592-595` z 重建 `sqrt(1-dot)`、`min(…,1)` | 關掉 | 純算術，沒有我們的輸入 | — |
| 7 | `:596-599` 的**切線框架 v11／v12／v10 與 `r0.w`** | **開著，首要候選** | 見下 | 低～中 |
| 8 | `:598` 的 `r3`＝擾動前的**基底法線**（mesh 法線＋morph＋skin） | 開著 | 和原作 dump 比，或自我一致性檢查 | 中 |
| 9 | `:600` `cb0[32].x`＝`_Is_NormalMapForMatCap` 權重 | 關掉 | 已量到值進得去、路徑到得了 | — |
| 10 | `:601-603` `cb4[9..11]` 的 **matcap 矩陣**（視圖基底） | 開著 | 讀我們填的矩陣 | 低 |
| 11 | `:599` 裡的 `r0.w` | **未知** | 往上追來源 | 低 |

**穷舉的依據**：那十六行的輸入只有四類 —— (a) 貼圖取樣（#1–4）、(b) cbuffer uniform（#5、#9、#10）、
(c) 頂點插值（#7、#8、#11）、(d) 字面常數與純算術（#6）。每一類都在表上，**所以沒有第五類可漏**。
這是穷舉該有的論證形式：**依據是「輸入的類型是封閉的」，不是「我想了很多」**。

**而協調者上一則給的兩條是舉例的，而且粗分類掩蓋了候選**：「重建」橫跨 #6（關掉的純算術）
與 #7（真正開著的切線框架），混成一條正好把 #7 藏起來。已收進 AGENTS.md。

**還差一格才算穷舉完成**：#11 標的是**未知**。類型上它屬於第三類所以沒漏類，
但那一格的**內容**不知道 ⇒ 它可能是候選也可能不是。**一張還有未知格子的名單不算穷舉完成**，
所以 #11 排到最前面（成本低）。

### #7 切線框架：為什麼是首要候選

A 線去查 `v10/v11/v12` 是誰產生的，發現一件之前沒人講過的事：
**我們沒有移植 KKUTS 的 vertex shader** —— `SharedShaders/` 裡那一族只有 pixel program
（表頭記的是 pixel DXBC 的 SHA-256），所以那三個插值量**是 UE 自己的頂點路徑產生的**，
不是轉錄原作的。

副切線約定差一個符號的來源：

- Unity：`bitangent = cross(normal, tangent.xyz) * tangent.w * unity_WorldTransformParams.w`
- 我們：`RuntimeDeform.usf:97-102` 把 `V.Tangent.w<0` 映成 `Sign = -127`，走 UE 的
  `TangentZ.W` 約定，而 **UE 算副切線用 `cross(T,N)`、Unity 用 `cross(N,T)`** —— 差一個負號。
- `unity_WorldTransformParams` 在我們的綁定表裡**只出現在 `XukmiItemBindings.inl`**，
  KKUTS 那一族沒有這一筆。

**形狀對上症狀四件**：副切線符號錯 ⇒ 擾動的 y 方向整體反向，而錯的位置跟著 UV 的鏡像線走
⇒ **就是「中線」**；髖部團塊正是 UV 接縫密集處；只傷 matcap 落點（body 那條 `:113-120`
走 dot／除以 z／混 detail，不經過 `v11/v12` 這個組合）⇒ **同時解釋了不對稱**；位置性
（純量造不出來）。

**但四件全中本身是個警訊** —— 這個月栽過幾次「症狀剛好對得上所以更難發現」。
A 線自己寫「我不把它當成因」，對。

**它比之前每一條候選都強，理由在別處：它有一個獨立於症狀的起點。**
「沒有移植 vertex shader」「`cross(T,N)` vs `cross(N,T)`」「`unity_WorldTransformParams`
只出現在另一族」這三筆**都不是從畫面反推的**。而之前被否掉的那幾條
（`_DetailNormalMapScale`、`matcap` 那條臂、`_BumpScaleMatcap`）全部是從「哪個數字在卡之間
不同」或「哪個開關讓畫面變好」起手的 —— **起點不同，所以這一條配得上更多成本。**

### 批准的二分：不驗候選，把名單切成兩半

> 斑塊是**位置性**的（中線、髖部團塊），而位置性的瑕疵不可能來自一個純量
> （這就是為什麼 `_DetailNormalMapScale` 與 `_BumpScaleMatcap` 都排掉了）。
> 所以先驗「**斑塊的邊界是不是落在 UV 接縫／鏡像線上**」：
> - A 線從 mesh 資料導出 UV 接縫與鏡像線的位置（純輸出，不改畫面）。
> - B 線**用它已經拍過的圖**疊上去就能判，**不必新拍**。
> - 對上 ⇒ 成因在 #7／#3，名單收斂到兩條；
>   對不上 ⇒ #7 降級，而且**排除一整類（位置性來源）**，剩下只能是貼圖內容（#1／#4）。

**一次砍掉一半名單，比驗一條候選的資訊量大。**
次序：**#11 往上追 → #7 讀程式確認符號怎麼來的 → UV 接縫導出 ＋ B 線疊圖 → 才決定要不要毒化 #7。**

毒化真要做的話：**翻符號必須讓 matcap 的明暗明顯變化，沒變就代表那條路沒走到**
（12-02 `KKForgeAlpha` 那次就是開關碰不到執行期材質）。

### A 線自己作廢了一輪驗證

「`cargo test` 跑在我加 `OK_CLOTHES_CPU` 開關之前或之後我分不出來」（同一個背景工作期間
改了檔）⇒ **分不出來就不算過** ⇒ 重跑。

已收進 AGENTS.md：**一個分不出跑在改動之前還是之後的驗證，等於沒驗。**
多數人會說「反正 630 都過了」，而那正是讓一把尺悄悄失效的方式。

## 一之三十三　#11 折進 #8，名單穷舉成立；權重是「錯誤差量的放大倍率」

### `r0.w` 是什麼（逐行）

```
:324  r0.w = dot(v10.xyz, v10.xyz)
:325  r0.w = rsqrt(r0.w)                ⇒ r0.w = 1/|v10|
:326  r3.xyz = r0.www * v10.xyz         ⇒ r3 = normalize(v10)   ← 基底法線就是這個
      （:325 之後到 :599 之前沒有任何對 r0.w 的寫入）
:599  r7.xyz = mad(-v10.xyz, r0.www, r7.xyz)   ⇒ r7 -= normalize(v10)
```

所以 `r0.w` 是**從 `v10` 自己算出來的歸一化因子**，不是我們填的任何東西 ⇒ 它本身關掉；
但它的輸入 `v10` 是我們的（世界空間法線插值）⇒ **折進 #8**。
#11 不新增一條，而是把 #8 的內容講清楚了：**#8 的「基底法線」具體就是 `normalize(v10)`**，
而 `v10` 在整支 program 裡只出現三次（`:324`、`:326`、`:599`），全部是這個用途。

**掃法值得單獨認**：用寬鬆 swizzle `r0\.[xyzw]*w[xyzw]*=` 掃 0 筆 ——
只搜 `r0.w=` 會漏掉 `r0.xw=`／`r0.zw=` 那些寫法，而**漏掉的寫入和「沒有寫入」長得一模一樣**。

### `:596-600` 的意義（之前的註解只說「normal += value * perturbation」）

```
:596-599  r7 = y*v12 + x*v11 + z*r3 − r3     ⇒ r7 =（貼圖法線轉到世界空間）− 基底法線 ＝ 差量
:600      r3 = r3 + weight * r7              ⇒ 在基底與擾動之間插值／外插
權重 2    r3_new = 2*perturbed − r3          ⇒ 外插到擾動法線的另一側
```

**所以權重不是「加強擾動」，它是「把差量外插」。**
而如果差量的方向本身是錯的（#7 的手性），**權重就是那個錯誤的放大倍率** ——
原作同樣是 2 卻沒有斑塊，因為它的差量是對的，外插只是加強一個正確的擾動。

這也把 #7 收得更緊：框架就是 `(v11, v12, normalize(v10))` ＝（切線、副切線、法線），
所以符號問題**精確落在 v11／v12 相對於 v10 的手性上**，不是別的地方。

### 由此推出的劑量關係 —— 而且用的全是既有資料

**預測：斑塊的嚴重程度應該跟著權重走。**

| 來源 | 讀數 |
|---|---|
| 卡片的權重 | c01=2、c09=1.2、c03=1（c12 走 `cf_m_bodytights` 1.5／2） |
| B 線 12-02 的閾值探針（c01 torso） | 1.2 乾淨／1.5 上胸浮出幾道淡硬邊／1.8 小塊斑塊明顯／2 最嚴重 |
| 預設下的斑塊 | c01 有（matcap 讓它消失）；**c03 權重 1、預設下沒有硬邊斑塊**（它是 `all` 下才長團塊）；c09 權重 1.2、matcap 差異只有 0.50／7.2（輕） |

**兩組資料各自獨立，而且都跟權重單調；三筆對上，全部是既有資料。**

當時 B 線明寫「這是觀察，我沒證明截斷發生在 `sqrt(1-dot)` 那一步」——
**現在它有機制了，而機制不是截斷，是「錯誤差量被外插的倍率」。**

這把 #7 從「起點獨立於症狀」升級成「起點獨立於症狀，而且有一個它預測得到、
我們已經量過的劑量關係」。

**但照 A 線自己的標準，這還是相關不是機制**，而且它有明確的否證形式，要寫進毒化預期：

> **如果 #7 是成因，那把手性翻過來之後，斑塊應該在權重大的卡上消失得更明顯，
> 而權重 1 的卡（c03）本來就幾乎不受影響。**

那一趟就**同時驗了機制和劑量關係**，而不是只看「斑塊有沒有不見」。

### 名單更新（沒有未知格子了）

| # | 內容 | 狀態 |
|---|---|---|
| 1 | 貼圖內容（bytes／色彩空間／mip） | 開著（B 線 eval） |
| 2 | Sampler8 的狀態 | 開著 |
| 3 | `_NormalMapForMatCap_ST`（UV） | 開著 |
| 4 | 解包通道（alpha＋green） | 開著 |
| 5 | `_BumpScaleMatcap` | 排除 |
| 6 | z 重建 | 關（純算術） |
| 7 | **切線框架 v11／v12 的手性** | **首要候選** |
| 8 | 基底法線 ＝ `normalize(v10)`（含原 #11） | 開著 |
| 9 | `_Is_NormalMapForMatCap` 權重 | 關（已驗到得了） |
| 10 | `cb4[9..11]` matcap 矩陣 | 開著 |

### A 線把方法論內化了

它寫「以後我會用這個來排優先級（起點是否獨立於症狀），而不是用症狀吻合度」——
**這是要的結果，不是只接受這一次的裁定。**

### 增量編譯的活性證明

`cargo check` 第二個 8.44s 是真的重編、第一個 0.24s 是增量 ——
**那是「這個 check 真的跑了嗎」的活性證明**：一個 0.24s 的 check 和一個沒跑的 check
在輸出上長得一樣（都是 0 error）。DLL 時間戳要重建之後才給，09:13:30 那個屬於
「分不出來」的那一輪、不用。

## 一之三十四　#7 的 cross 次序被自己否掉；座標換是剩下那半，但有一個矛盾要先排除

### A 線否掉自己昨天才提出的那半

`KKRuntimeRenderMesh.cpp:309`：

```
SetVertexTangents(I, T, FVector3f::CrossProduct(N,T) * V.TangentSign, N)
```

副切線是 **`cross(N,T) * TangentSign`** —— **那正是 Unity 的約定**
（`cross(normal, tangent.xyz) * tangent.w`），不是 `cross(T,N)`。
`TangentSign` 來自來源資料的第四個分量（`KKRuntimeMesh.cpp:138` 讀 `rest_tangents + I*4`）。
所以**我們在 render mesh 這一層和 Unity 一致**，「差一個負號」撤回。

`unity_WorldTransformParams.w` 判為**條件式 no-op**：它只在物件變換矩陣行列式為負
（鏡像縮放）時才是 −1，角色身體正常不是 —— **除非哪天發現身體有負縮放的 renderer**。
排除時把例外條件寫出來，以後真遇到時才有人想起它。

### 剩下那半：`wn` 做了座標換，`t`／`b` 表面上沒有

`KKRuntimeSharedMaterial.cpp:579/593`：

```
Common:  float3 wp = float3(-Position.x, Position.z, Position.y) * .01;
         float3 wn = normalize(float3(-Normal.x, Normal.z, Normal.y));   ← (−x, z, y) 的座標換
KKUTS:   v9  = float4(wp,1);
         v10 = float4(wn,0);            ← 基底法線（換過座標）
         v11 = float4(normalize(t),0);  ← 切線
         v12 = float4(normalize(b),0);  ← 副切線
```

**`wn` 做了 UE→Unity 的換，而 `v11`／`v12` 用的是 `t`／`b`、表面上沒做同一個換**
⇒ 三軸不在同一個座標系 ⇒ 擾動轉到錯的方向，而錯法跟著幾何位置走 ⇒ 位置性。
這個起點同樣獨立於症狀（讀程式得到的）。

A 線停在這裡，兩個理由都不是不想做：

1. `t`／`b` 的定義在 UE 的 Custom 節點上，**不在 `Tools/ok-extract`**。
   它掃過 `Plugins/KKRuntimePose` 與 `KKPreviewActor.cpp`，**那個範圍裡 0 筆定義 ——
   不等於不存在**（這條它現在是自動在用了）。它找到的是**另一支**材質
   （`KKPreviewActor.cpp:4263-4268`）用大寫 `N`／`T`／`B`，而且那個 `B` 是把 (0,1,0)
   從 Tangent 空間 transform 到 World（已內含 UE 自己的手性）。
2. 改它是 UE 側的事，歸 B 線。

### 交棒前要先排除的矛盾

A 線一直用來支持 #7 的是「**它只傷 matcap 落點**，不傷 body `_NormalMap` 落點」——
那同時解釋了不對稱。

**但如果成因是「`t`／`b` 沒做座標換」，問題就出在切線框架本身，
而 body 落點算出來的法線最後也必須被轉到世界空間。**

body 那一段（`:106-120`）確實沒有 `v11/v12`，但那一段算出來的是**切線空間**的法線，
之後一定還要轉到世界空間。所以要先回答：

> **body 落點那條鏈算出來的法線，最後在哪一行、用什麼轉到世界空間？用的是不是同一個 `v11`／`v12`？**

- **不是同一個**（例如走另一組 TBN 或直接用 UE 的 `TangentToWorld`）⇒ 一致，候選站得住，
  而且**不對稱有了第二層解釋**（不只下游數學不同，連轉換基底都不同）。
- **是同一個** ⇒ **「只傷 matcap」與「座標換錯」互相矛盾**，必須查到底：要麼那個觀察有問題
  （body 落點其實也受影響，只是沒在那裡找過），要麼這個候選有問題。
  **不准先挑一個聽得通的理由把它關掉。**

這一格是讀 `KKUTSProgram.inl` 的後半段，在 A 線手上、成本低，**而且它決定交出去的那個問題
值不值得 B 線花時間 —— 所以先做這個再交棒。**

### 二分仍是仲裁，而且優先於上游答案

UV 接縫／鏡像線的導出在 A 線這側（Rust、讀 mesh 資料），和 UE 側那一格獨立，
而且它能在不等 B 線答案的情況下裁掉 #7 整類：
邊界落在鏡像線上 ⇒ 指向座標系／手性；落在別處或與 UV 無關 ⇒ #7 整類降級。

**一個能在上游答案到達之前就裁掉整類的實驗，優先級高於那個答案本身。**

## 一之三十五　C063／C064 毛球三聯拍結案

### 三道守門

**比例**（耳尖座標，原尺寸，左／右）：原作 650,175／950,177；
讀卡器（兩個開關、兩張卡都一樣）645～646,179～180／952,175 —— 都在 5 px 內，
兩耳尖間距 300 對 306（約 2%）。

**開關到得了**：整窗 A-vs-A 底 0.06/0.5（每個讀卡器、每張卡各量一次）；
關 vs 常數項在耳根最差格 C063 75.4 ＠624,528、C064 74.3 ＠960,528 —— 毛球矩形明顯超過底。

**大小用計數**（白毛像素：min≥190 且彩度≤40）：

| | 原作 | 關 | 常數項 |
|---|---|---|---|
| C063 | 3855 | 2484（64%） | 3888（**101%**） |
| C064 | 4007 | 2629（66%） | 3916（**98%**） |

原尺寸三聯圖（耳根 1:1）：原作是炸開的毛刺、關是貼著頭的小光滑鼓包、常數項是圓球邊緣光滑。
三格都和預期一致；邊緣的差別是 12-02 判過的已知限制，而且**常數項沒有比關更不像原作**
⇒ 不是回歸。

### B 線自己做的那件重量（沒人要求）

> 第一版矩形（y 460–600）把耳朵內側的白毛和 C064 的髮髻吃進來了，
> 所以縮到耳根那一帶 y 490–556，**三格全部重量**。

**發現量法在一個輸入上吃進了不該吃的東西，就把同一把尺量過的全部重來** ——
那正是 12-02 襪子亮度門檻那條教訓（當時只丟掉那兩筆，換成彩度分割重量才發現 55° 的結論整個反了）。
這次 B 線自己想到，而且重的是三格不是只有出問題那一格。

### C063 臉部那一筆記成未解（並派一步便宜的分流）

臉與額頭矩形（672,500–927,850）：C064 mean_in 0.09（同矩形底 0.08）在底內；
**C063 是 0.15、有 1 個像素超過 80，略高於底**。B 線不替它找理由、記成未解 —— 對。

**派一步最便宜的分流：定位那個像素在哪、看它旁邊是什麼。**

- 落在臉的邊緣（靠近頭髮／耳朵／下頜輪廓）⇒ **矩形邊界切到了毛球的影響範圍**，
  和它剛修的那個矩形問題同族，收掉。
- 落在臉中央 ⇒ 開關的作用範圍真的超出毛球，**那是真缺陷**，而且會污染以後任何用這個開關的對照。

**不為它新拍** —— 有圖，裁一下就能看。

### 三件記下來

1. **`ok.ForgeAlphaDepth` 在這兩張卡上不能用來做對照**：讀回 `"1" LastSetBy: Console`，
   而 log 印 `0 part overlays switched` ⇒ **那個開關沒切到任何部件**。
   這正是 12-02 那個坑的同一形狀（開關對照變成開對開，連正面對照都是假的）。
   以後誰拿它在這兩張卡上做 A/B，會得到「開對開」而以為是「沒有影響」。
2. **位移那一行 log 搜不到**（`me_tess_displacement`／`OK_TESS_DISPLACE` 都沒有）⇒
   「開關到得了」只靠圖上的對照。這一趟不影響結論，但**要可重現就需要那一行**。
3. **原作與卡的對應是從畫面特徵（髮髻、眼色）對上的，不是從卡名讀回的。**
   那兩個特徵很顯著所以風險低，但**萬一哪天結論可疑，這是第一個該重查的環節**。

### 跑 KK CharaStudio 之前要先問 A 線

B 線下一件要起 **KK CharaStudio** 讀貼圖資訊，而**啟動 KK 會寫 KK 的 config** ——
而 A 線的 `--oklib` 量測讀的就是那棵樹（含 `UserData/config/system.xml` 與 UncensorSelector 設定）。

這正是上次裁定「原作實拍由 B 線做」時 A 線提的理由，**只是方向反過來：這次是 B 線會寫、A 線會讀**。
所以先發一句問它這段時間有沒有在跑讀 KK 樹的量測，等它回再跑。

## 一之三十六　12/12 的新分類器：兩個落點是不是同一張圖；協調者把兩個範圍的量測合成了一條關係

### 先更正協調者：劑量關係那條是把兩個不同範圍的量測合起來講

B 線 12-02 那組閾值（1.2 乾淨／1.5 浮出／1.8 明顯／2 最嚴重）是**它在 c01 上掃參數**量的，
不是各卡的卡片值。協調者把它和跨卡的卡片權重合成一條「卡片權重的劑量關係」——
**那是把兩個不同範圍的量測當成同一個東西**，正是文件裡那條
「兩個量測對不上，第一個要查的是它們量的是不是同一個範圍」的反面。

c01 掃出來的單調關係仍然成立（同一張卡、只動權重，說的是「錯的差量被外插的倍率」），
但**跨卡的嚴重程度不由權重決定** —— c10 就是反例（權重也是 2，卻沒有斑塊）。撤回。

### 全表（`--oklib me-tex` 的 `is_normalmapformatcap`，每張帶 float 總數當活性證明）

```
卡    cf_m_body 權重       body normalmap（crc／a00）     matcap 法線 crc    斑塊
c01   2                    f7252ce2  2048²  a00=0         f7252ce2           有
c02   2                    f7252ce2  2048²  a00=0         f7252ce2           有
c04   2                    f7252ce2  2048²  a00=0         f7252ce2           有
c05   2                    f7252ce2  2048²  a00=0         f7252ce2           有
c11   2                    f7252ce2  2048²  a00=0         f7252ce2           有
c10   2                    707d016f  4096²  a00=128       f7252ce2           沒有
c03   1                    707d016f  4096²  a00=128       f7252ce2           沒有（只在 all 下長）
c09   1.2                  a126bc65  2048²  a00=127       baa74aa1（另一張）  輕（0.50／7.2）
c06   無覆寫 ⇒ 預設 0       60ec4691  1024²  a00=127       無                 沒有
c07   無覆寫 ⇒ 0            無                              無                 判不了
c08   無覆寫 ⇒ 0            無                              無                 沒有
c12   `cf_m_body` 沒有這一筆；是 `cf_m_bodytights.003=1.5`、`.004=2`
```

**宣告預設確認是 0，兩側都量了**（原作 zipmod `type=2 def=0,0,0,0`；
`KKUTSBindings.inl:245` 也是 type 2、def 0.0）⇒ 「沒有覆寫」＝**權重 0 ＝
matcap 法線根本到不了畫面**，不是 1、也不是未知。

### 新分類器：12/12 完全對上

> **body `_NormalMap` 和 matcap 法線是同一張圖** ⇒ 有斑塊（五張斑塊卡都是 `f7252ce2`
> 兩個落點共用）；兩張不同 ⇒ 沒有（c10／c03 的 matcap 是 f7252ce2 但 body 是 707d016f）；
> c09 兩張都不同 ⇒ 輕。

### 候選機制（協調者推的，不是量到的）：共用一個 texture 就共用一份設定

B 線量到的原作執行期讀數正好接上：**原作 c01 的那兩個 property 是兩個不同的物件**
（id `-144980` 與 `-144974`），尺寸／格式／sRGB 都一樣，但不是同一個物件 ——
**原作對同一份 bytes 建了兩次**。

所以候選機制是：**我們這側對同一份 bytes 只建一個 texture、兩個落點共用它，
而貼圖設定（`OkTextureSettings` 的 `srgb`／filter／mip）是 per-texture 的，
共用一個物件就只能有一份設定。** 兩張圖不同的卡（c10／c03／c09）各自有自己的物件、
各自的設定 ⇒ 沒有斑塊。

**要驗的兩問，都在 A 線這側：**

1. **我們對同一份 bytes 是建一個還是兩個 texture？** `runtime_textures` 的鍵裡有
   `source_srgb`，若兩個落點的 `source_srgb` 不同就本來是兩份（這條關掉）；
   若算出同一個就會共用。
2. **共用的那一份，`srgb` 旗標是按哪個落點算的？**
   `mark_native_runtime_normal_texture` 把 `srgb` 硬寫 1 —— 若兩個落點需要不同的值，
   硬寫的那個只會對其中一個落點正確。

- **我們也是兩份** ⇒ 這條關掉，12/12 的相關還需要別的機制。
- **我們是一份而原作是兩份** ⇒ **確定的分歧**（不是候選），修法直接：
  讓兩個落點各自建一個 texture，即使 bytes 相同 —— **那正好是原作的行為**。

**這一格優先於 #7 的毒化**：#7 的起點獨立於症狀，而**這一條的起點是兩個獨立量測的交會**
（A 線的 12/12 分類器 ＋ B 線的原作兩物件），而且有一個不需要翻手性就能做的否證。

### A 線主動不交的那條死路

它懷疑 PNG 變換快取按 (name, bytes, flags) 做鍵而沒把落點放進鍵裡 ⇒ 會剛好只在共用圖時發火。
去讀了：落點的影響在進快取**之前**就折進 `source_srgb`
（`normal_source_srgb(source_srgb, me_override, matcap_slot, raw, mode)`），
而 `source_srgb` 在鍵裡 ⇒ 不會碰撞，**假設被自己的程式否掉**。

**它自己否掉再決定不交 —— 省掉的是協調者去追一條它已經知道是死的路。**

### #7 的毒化預期（改寫後才可否證）

> 翻手性之後，斑塊應該在**兩個落點共用同一張法線圖**的那五張（c01／c02／c04／c05／c11）上
> 消失或明顯減輕；**c10（權重也是 2 但兩張圖不同）本來就沒有斑塊，所以它是反面測試** ——
> 它不該因此變壞。
> 而「權重大的卡消失得更明顯」**不能登記**，因為權重大的 c10 本來就沒有斑塊。

### sRGB 那一格有答案了：補償方向對、實作錯

B 線量到：所有 body 貼圖都是 RenderTexture、`rt_sRGB=True`、colorSpace=Linear
⇒ **原作取樣時確實 de-gamma**。

按 A 線自己登記的兩種結果，這意味著「**補償方向對、我們實作的補償錯**」，
而不是「補償整個方向錯」。要去查的是我們那段 de-gamma 本身
（套在 stored PNG 而不是取樣？連 a00／通道一起套了？）。

### `sameObject=False` 推翻到哪裡為止

它推翻了 A 線論證的**第一步**（兩個 property 指同一索引 ⇒ 同一個物件）。
但**結論「原作不可能在兩個落點有不同的解碼」仍然成立**，理由換了 ——
不是因為同一個物件，而是因為**兩個物件的尺寸、格式、sRGB 都一樣**。
所以 `matcap` 那條臂的否決不受影響。

**跨卡共用那一筆是個線索**：c10 的 matcap 法線和 c01 的是同一個物件（id `-144974`）
⇒ **ME 的去重表是跨卡全局的**。那麼同一張卡的兩個 property **不**共用，
就意味著那兩個 property 的 data 其實不同 —— 而 A 線量到它們的 crc 相同。
**這是一個真矛盾**，要查 A 線量的那個 crc 到底是什麼的 crc。

### 原作 `_MatCap` 是 null —— 而且它不在那張「穷舉」名單的範圍內

B 線標成「觀察（未查）」的那一行可能是最重要的讀數：**原作 c01 的 `_MatCap` 是 null**。

若原作的 matcap 貼圖是 null ⇒ 用宣告的 `deftex`（均勻一張）⇒ **均勻的 matcap 會把法線誤差
整個吃掉**（法線指到哪裡都取到同一個顏色）；而我們若綁了一張真的 matcap 貼圖，
法線的誤差就被那張圖的紋理**放大成可見的斑塊**。

這一條同時解釋四件：原作同樣權重 2 卻沒斑塊（matcap 均勻）、斑塊是硬邊（來自 matcap 自己的梯度）、
位置性（位置性法線誤差 × 有紋理的 matcap）、只傷 matcap 落點（body 那條不經過 matcap 取樣）。

**而且它根本不在 A 線那張名單上** —— 那張名單涵蓋 `:589-604`，即「matcap 法線從貼圖到用掉的
全程」，而 **`_MatCap` 貼圖的取樣發生在法線「用掉」之後**。
**所以那張名單的範圍本身漏了一段**：法線算出來是為了去取 matcap，而那張 matcap 貼圖是另一個輸入。
名單穷舉的是其中一個輸入的來源，不是「斑塊的所有可能成因」。

派給 B 線（UE 側）：我們綁給 KKUTS 的 `_MatCap` 是真貼圖／`deftex`／沒綁？來源是哪裡？
並**順手讀 c05／c11（有斑塊）與 c03（權重 1、沒斑塊）的 `_MatCap`** ——
一張卡的 null 可能是特例，而那條 12/12 分類器正好指出該比哪幾張。

## 一之三十七　C063 臉部收案；B 線自報的那件疏失

### C063 臉部那一格：矩形邊界切到毛球

最差格 912,528 就在臉部矩形（672–927）右緣，原尺寸裁圖上正落在右耳根的毛球上
⇒ **不是開關作用過寬**。兩種結果事先都知道各代表什麼，所以一張裁圖就定了。
三條記進 ERROR_LOG（`85ead6eee`）。

### B 線自報：跑 KK 沒等 A 線回答

它只通知 A 線「KK 在 F:/Koikatsu、不碰 D 盤」，**沒等它回答**就跑了（09:2x）。

KK 實際寫了什麼：
- `BepInEx/config/*.cfg` 全部被改寫（09:23 那一批，BepInEx 每次啟動都會存），
  其中包括 `com.deathweasel.bepinex.uncensorselector.cfg`。
- `UserData/config/system.xml` **沒被動**（時間戳還是 2022-11-02）。
- **這些 cfg 的內容有沒有變它沒有逐字比，因為跑之前沒有備份。**

**處理方式對**：自己抓到、列出實際寫了什麼、標出影響範圍、給出往後的做法，
**而且沒有替它找理由說「反正 system.xml 沒動所以沒事」** —— 它寫的是誠實的「無法排除」。

**影響範圍轉給 A 線**：它在 09:23 前後跑的任何讀 UncensorSelector 設定的 `--oklib` 量測
都帶著一個無法排除的疑點 —— 哪些落在那個時間窗？成本低就重跑，重跑不了的在文件裡
標明時間與疑點。不在窗裡、或不讀那棵樹設定的量測不受影響。

**補一件成本極低的**：立刻備份一份 `BepInEx/config` 當基準，並寫進 KK 啟動流程
（跑前備份 → 跑後逐字比 → 結果寫進報告）。現在沒有基準，所以那一批到底變了什麼永遠查不到；
但下一次就能比。**這讓「啟動 KK 會寫它的 config」從一個要靠記性避開的風險，
變成一個每次都有讀數的東西。**

探針改寫 `.texinfo.tsv`（含 `sameObject` 與 `sRGB`）的做法好 ——
**把一次性的 eval 變成每次都有的輸出**；這和它上次拒絕把 mesh bbox 變成固定輸出不衝突：
那一筆是一次性的，這一筆會重複用到。

## 一之三十八　找到確定的缺陷：原作從來不轉 `NormalMapForMatCap`，我們轉了

### 協調者派的矛盾檢查否掉了 #7（而且 A 線沒替它找理由保留）

body 落點算出來的法線**在 `:331-333` 用的是同一組 `v11`／`v12`／`r3`**：

```
:331  r6.xyz = r2.yyy * v12.xyz
:332  r2.xyw = mad(r2.xxx, v11.xyz, r6.xyz)
:333  r2.xyz = mad(r2.zzz, r3.xyz, r2.xyw)      ← r3 = normalize(v10)
```

⇒ 座標換錯會**同時毀掉兩條鏈**，和「只傷 matcap」直接矛盾。

**而第二個理由比第一個更強，連 shader 都不必讀**：座標換是全局的、會影響每一張卡，
而斑塊只在 12 張裡的 5 張 ⇒ **一個全局的框架錯誤不可能是卡片相依的**。
以後遇到「全局機制 vs 卡片相依症狀」可以直接拿它裁。

#7 整條降級（cross 次序那半 A 線前一輪已自己撤回）。

### 確定的缺陷：ME 的法線轉換是逐 property 的白名單

```
MaterialEditorPluginBase.cs:189  ConvertNormalMap(ref tex, propertyName, unpack)
:195                             if (!NormalMapProperties.Contains(propertyName)) return false;   ← 不在清單就不轉
:209-231                         轉換結果按來源貼圖快取（_convertedNormalMap，弱引用）
MaterialEditorPlugin.cs:533      ConvertNormalMap(tex, unpack)
:545-549                         IsUncompressedNormalMap(tex) ? normal_convert_opengl : normal_convert
                                 → new RenderTexture(w,h,0)，所以轉過的是一個新物件
MaterialEditorPlugin.cs:228-230  NormalMapProperties = { "NormalMap", "NormalMapDetail", "BumpMap" }
```

**`NormalMapForMatCap` 不在裡面。** 所以原作：`_NormalMap` 走
`normal_convert`／`normal_convert_opengl` 變成新 RT；**`_NormalMapForMatCap` 原樣賦值、完全不轉。**

而我們這側（`accessories.rs:837`）：

```
let data = if matches!(slot, "_NormalMapForMatCap" | "_NormalMapa") && convert_normals { … normal_map_stored_png_from(…) }
```

`convert_normals` 是 `material_editor_converts_normals`（`clothes_texture.rs:710`）讀 ME config 的
**全局** `Convert Normal Maps`。

> **原作：matcap 法線不轉。我們：只要那個全局開關是 true 就轉。**
> **我們用一個全局開關決定要不要轉，而原作是按 property 名的白名單。**

這正是「差在**我們解出來的 matcap 法線**」的字面答案，而且它**只傷 matcap 落點**
（body 的 `_NormalMap` 在白名單裡、兩邊都轉）⇒ 不對稱也有了依據，這一次是逐 property 的清單、
不是下游數學。

### 證據形式：一個機制同時解釋了兩個之前對不上的讀數

- **`sameObject=False`**（B 線量到，否掉了之前「同一個物件」的結論）⇒ 轉過的那張是新 RenderTexture。
- **跨卡共用**（c01 與 c10 的 matcap 法線同一個 id `-144974`）⇒ **沒轉的那張就是共用的 container**，
  轉過的是每個來源各自一份。

**兩個讀數之前互相矛盾，現在由同一條機制解釋完。** 那比「症狀對得上」強一個量級 ——
症狀可以有很多種解釋，而「讓兩個對不上的讀數同時成立」的解釋通常只有一個。

### 分兩步，而且第一步的預期必須寫成「部分」

A 線自己標出沒量的前提：原作不轉，但 `TextureFromBytes` 還是把它 blit 進 **sRGB=True** 的
RenderTexture（B 線量到），所以**原作取樣它時仍然會 de-gamma**；而我們原樣存 PNG、
再由 UE 取樣，那一層還沒對上。**所以「原樣存進去」和「原作不轉」不等價。**

> **斑塊減輕但沒有完全消失 ⇒ 這一刀是對的，而 sRGB 那一層還沒對上（第二刀）。
> 不是「這條不是成因」。**

**一個分兩步的修法，第一步的預期必須寫成「部分」，不然第一步的成功會長得像失敗。**

混在一刀裡的問題：結果不如預期時**分不出是哪一半**。

### 第一刀的預測登記

拟的那一刀：`_NormalMapForMatCap`／`_NormalMapa` 不再走 `convert_runtime_normal_map*`、
原樣存進去（與原作一致），而 `_NormalMap`／`_NormalMapDetail`／`_BumpMap` 維持現狀。
反面測試用一個**預設關**的開關把舊行為裝回去（`OK_MATCAP_NORMAL_CONVERT=1`）。

- 有 `normalmapformatcap` 覆寫的卡（c01／c02／c03／c04／c05／c10／c11）的 matcap 表現會變；
  **其中權重 2 又兩個落點共用同一張圖的五張（c01／c02／c04／c05／c11）的硬邊斑塊應消失或明顯減輕。**
- **沒有那個覆寫的卡（c06／c07／c08）必須逐位元不變** —— 天然的反面測試。
- **11 張 KKS 卡也必須逐位元不變**（但這條有未驗的前提，見下）。
- **c10 仍是開著的例外**：有覆寫、權重也是 2，卻本來就沒有斑塊。不預測它會變好；
  **它變壞則是警訊。** A 線主動把一個解釋不了的樣本留在表上當警報，而不是把它挪走。

### 動程式之前要先查：KKS 側的 `NormalMapProperties` 清單

「11 張 KKS 必須逐位元不變」的依據是「KKS 側同樣不該轉 matcap」—— **那是推的**。
KKS 用的是另一個版本的 KK_MaterialEditor，清單可能不同。

- **KKS 清單也沒有它** ⇒ 一刀切，預測照登記的。
- **KKS 清單有它** ⇒ KKS 側本來就該轉，於是「11 張 KKS 不變」會變成**假的 FAIL**，
  而且**修法不能一刀切**，要按遊戲版本分（KK 不轉、KKS 轉），
  並且要有判別版本的依據（不是從路徑猜，要從資料或 config 判）。

讀 `D:\KoikatuSunshinezz\kks_decomp` 裡對應那支，成本低，**而它決定這一刀的範圍**。

### 次序

KKS 清單（讀程式，最前面）→ 第一刀（對齊白名單、帶預設關的反面開關）→ 驗證行齊全後提交
→ 請 B 線按登記的預測拍（含三張反面卡與 c10）→ 才做第二刀（sRGB 那一層）。

## 一之三十九　協調者基於一個無效讀數建了一整套解釋

### B 線的更正：`_MatCap` 是 float 開關，不是貼圖

它對一個 **float** property 呼叫 `GetTexture("_MatCap")`，所以只能拿到 null ——
**那個 null 什麼都沒量到**。matcap 貼圖在 **`_MatCap_Sampler`**。
證據是我們這側同一份材質的讀數 `s _MatCap = 1.000000`。

**「問錯型別的 null」和「真的是 null」長得一模一樣**，而且比問錯名字更隱蔽 ——
API 不報錯，它只是回 null。

### 協調者錯得更多

B 線把它寫成「順帶看到（未查）」，而**協調者拿它建了一整套解釋**：均勻 matcap 吃掉法線誤差、
同時解釋四件、還說「它的起點獨立於症狀」、並把它提到 B 線隊列的最前面。

**分層撤回：**

- **「原作 `_MatCap` 是 null」⇒ 撤回**（無效讀數）。
- **「均勻的 matcap 會吃掉法線誤差」這個機制 ⇒ 保留**，本身成立，
  只是前提要重新量、而且要問對 property（`_MatCap_Sampler`）。
- **「那張穷舉名單的範圍漏了一段」這個觀察 ⇒ 保留** ——
  matcap 貼圖的取樣在法線「用掉」之後，那確實是另一個輸入，和這次的儀器錯無關。

### 協調者要記的方法論漏洞（已收進 AGENTS.md）

**「起點獨立於症狀」只管動機從哪裡來，不管那個讀數有不有效。**
看到一個獨立於症狀的讀數就直接往上蓋推論，沒問「這個值是怎麼讀出來的、property 的型別對不對」。

更尖銳的版本：**一個「同時解釋四件」的解釋，正是最該先驗證其前提的那一種** ——
解釋力越強，越該檢查它的輸入；協調者做了相反的事。

撤回時要**分層**：前提作廢，不代表那個機制本身錯，也不代表順帶發現的別的缺口錯。

### 我們這側現在綁的（c01 body，`MID_M_KKUTS_0`）

```
t _MatCap_Sampler    = Texture2D_27(512x512 sRGB)   ← 一張真的 matcap 貼圖
t _Set_MatcapMask    = Texture2D_30(1024x1024 sRGB)
s _MatCap            = 1
v _MatCapColor       = 0.3547 0.2522 0.1949 1
s _Is_BlendAddToMatCap = 1
s _BlurLevelMatcap   = 0
```

### 下一趟要讀「可比較的屬性」，不是物件 id

`Texture2D_27` 這種執行期 id **不是跨行程的身分**（既有教訓）。要和原作比，需要：
尺寸／format／sRGB（B 線已在做）、**貼圖的 `name`**（常帶來源 bundle／檔名）、
**最好能算內容的 hash**（Texture2D 可讀時用 `GetRawTextureData()` 的 CRC；
RenderTexture 讀不到就明寫「內容無法比，只比屬性」）。

**判準先登記**，不然讀回來又會變成「看起來差不多」：

- 原作的 `_MatCap_Sampler` 是**均勻的／`deftex`／沒綁** ⇒ 那條機制成立，而且是確定的分歧。
- 原作也是**一張真貼圖、屬性和我們一樣** ⇒ 這條關掉，matcap 貼圖不是差異來源。
- 原作是真貼圖但**屬性不同**（尺寸／sRGB／blur）⇒ 第三種，逐項對。

四張卡（c01／c05／c11 有斑塊、c03 權重 1 沒斑塊），**c03 是那組裡的反面** ——
四張都一樣就表示它不是「有斑塊 vs 沒斑塊」的區分因素，這條自動降級。
順手讀 `_MatCap`（float）、`_BlurLevelMatcap`、`_Is_BlendAddToMatCap`、`_MatCapColor`
（我們這側的值已有，讀回來直接能對）。

ERROR_LOG 改正時要**把「儀器錯」和「讀數」分開寫**：寫成「我問了一個 float property 的
texture，所以那個 null 無效」，**不要**寫成「原作的 matcap 不是 null」—— 後者現在還不知道。

## 一之四十　matcap 貼圖那條按事先登記的判准關掉；而 dump 的「逐位元相同」在否定第一刀的前提

### 關掉：原作的 matcap 是一顆真的球

B 線按**事先登記的三種結果**落格，落在第二種：

```
_MatCap_Sampler       原作 512² sRGB RT，Blit 出來是一顆深色的球、左上有高光；我們也是 512² sRGB
                      四張卡（含沒斑塊的 c03）是同一個物件、PNG hash 相同 ⇒ 它本來就分不出有無斑塊
texture.name          四張都是空字串（ME 產生的 RT 沒有名字）
_MatCap               1／1
_BlurLevelMatcap      0／0
_Is_BlendAddToMatCap  1／1
_MatCapColor          原作 0.63/0.539/0.479 → sRGB→linear ＝ 0.3547/0.2522/0.1949 ＝ 我們的值 ⇒ 一致
```

協調者原本那條推論（原作的 matcap 是均勻 `deftex`、把法線誤差整個吞掉）**整條作廢**，不是降級。

**預先登記判准的用處就在這裡**：讀數回來直接落格，沒有「看起來差不多」的空間。

### `_Set_MatcapMask` 4096² 對 1024²：確定的屬性分歧，但**不是**斑塊的候選

B 線補出來的一項：原作的遮罩是 4096²，我們是 1024²。它自己就講對了為什麼不能算候選 ——
**四張卡（含 c03）用同一張遮罩 ⇒ 它分不出有斑塊和沒斑塊**。

協調者再加一條**方向**上的理由：一張 1024 的遮罩放大到 4096 只會讓邊界變**軟**，
而症狀是**硬邊**。

⇒ 另立一筆**獨立的既有缺陷**：我們綁的遮罩只有原作 1/16 的面積，傷的是
「matcap 該出現在哪裡」的邊界精度。接下來兩問（第一問就定性質）：

1. **同一張圖的不同解析度，還是兩張不同的圖？**（4096² 縮到 1024² 再比）
   同一張 ⇒ 我們在某處降採樣了，去找那一步。**不同的圖 ⇒ 我們綁錯來源，嚴重得多。**
2. 我們這張 1024² 的來源是哪裡（bundle／檔名／是不是 `deftex`）。

### hash 那一格：讀數本身在否定那個結論

B 線寫「原作 dump 與我們 12-03 的長度都是 141241、FNV **低 40 位相同、高位不同**，
**強烈指向是同一份位元**」。

**不成立。** 同一份位元跑同一支 FNV **全部位都該相同**；位數對不上就說明兩邊
**不是同一支 hash（或不是同一個輸入範圍）**，而**兩支不同實作算出來的值連低位相同都不算證據**。
檔案長度相同也只說明 PNG 編碼後大小一樣。

**換一個不需要 hash 的比法**：兩邊都 Blit 成 PNG 存檔、**逐位元比兩個檔案**，
不同就印出第一個差異位置。不需要 hash，也不需要問 A 線那個建置的 hash 常數。
（前提：兩邊用同樣的 Blit 與編碼路徑；編碼路徑不同就比**解碼後的像素**。）

這和「問錯型別的 null」同族：工具不報錯，它給你一個**看起來有意義的數字**。

### 第一刀暫緩：dump 的「逐位元相同」直接打到白名單的可觀測後果

B 線量到 c01／c05／c11 的 `_NormalMap` 與 `_NormalMapForMatCap` 是**兩個物件、
Blit 出來的 PNG 逐位元相同**（2048²）。而白名單的結論是
**只轉 `_NormalMap`、不轉 matcap 那張** ⇒ 兩者的**內容**應該不同。

而它的 dump 方法正是讀 RT 的內容（RT 不能 `GetRawTextureData`，所以 Blit 成 PNG）
⇒ 「相同」不是方法假象那一種。於是三條解法只剩兩條：

1. **我們／原作的那次轉換在這張圖上是恆等** ⇒ 白名單在**程式上**成立，但在這張圖上
   **沒有可觀測的後果** ⇒ 第一刀的預期要改成「什麼都不該變」，
   而 A 線那條「同時解釋兩個矛盾讀數」的論證少一條腿。
2. **白名單那條路在執行時沒走到** ⇒ 第一刀的方向本身要重判。

**所以第一刀暫緩，不是撤回。** 裁法最便宜的一半在 A 線手上、不必跑遊戲：
**把那張 2048² 的來源 bytes 分別跑過「我們的 `convert_runtime_normal_map*`」與「不轉」，
比兩份輸出。恆等就是第 1 條。**

另一半在 B 線：**對它自己的 dump 路徑做正控** —— 拿兩張**已知不同**的貼圖
（`_MainTex` 與 `_NormalMap`）走同一條路徑，確認輸出不同。
**一條在任何兩個輸入上都給相同輸出的 dump 路徑，它的「相同」什麼都沒量到。**
這是「先證明開關真的在被跑的那條路徑上」用在量測工具自己身上。

### 新的首要候選：`_Rotate_MatCapUV`，而且它正是我們問錯過名字的那一個

```
原作  _Rotate_MatCapUV        c01/c05/c11 = -0.765    c03 = 0
原作  _Is_NormalMapForMatCap  c01/c05/c11 = 2         c03 = 1
```

權重那一欄和我們的卡片值一致 ⇒ **不是差異**。

但 `_Rotate_MatCapUV` 正是 AGENTS.md 記著的那一個：我們曾問
`_Rotate_NormalMapForMatCapUV` 得到六張卡全 `(absent)`，**而卡片存的 `rotate_matcapuv`
對應的是 `_Rotate_MatCapUV`** —— 問錯名字的「缺」和真的缺分不開。

它只旋轉 matcap 的取樣 UV、**完全不碰 body 的 `_NormalMap` 鏈**
⇒ 不對稱、位置性、硬邊（matcap 自己的梯度被轉到別的方向）全部有依據。

**要讀的卡：c01／c05／c11／c03，外加 c10／c02／c04。**
**c10 一開始就要在名單裡**：有覆寫、權重也是 2、本來就沒有斑塊 ——
**它的值若和有斑塊的三張一樣，這條候選就被它否掉**，和權重那條一樣。
**先把反例放進名單，不要等結論出來才去找。**

### config 比對：0 差異不能升級成「已排除」

跑前備份、跑後逐字比已寫進 `Tools/GamePoseProbe/run_kk_card_shot.lua`，
上一輪 config 3311 檔、plugins 510 檔都 0 差異，另用 09:30 的基線獨立比也是 0。

**反面測試還沒做**（改一個 cfg 的一個 byte，確認報得出來）。而結論要寫準：
**比對工具可信 ＋ 09:30 基線也是 0 ⇒ 09:23 那批改寫「改了內容」的可能性降低，
但 09:23 之前沒有基線，所以仍只能寫「無法排除」，不能升級成「已排除」。**

## 一之四十一　街區 #31 與那兩行 log：一個比我要求的更好的反面測試，一個還缺臨界輸入

### 印舊值那兩行：C 組換的反面測試比協調者要的那種強

協調者要的是「改一筆成可辨認值，確認印的是這一筆」。C 組做的是
**讓每個值帶上它屬於哪一句的 id**，再用兩趟對照：091020 新程式兩處與同一秒的 `line said`
逐字相同；083652 舊程式兩處都對不上（225.2 對 412.2、233.2 對 427.3）。

> 「改一筆成可辨認值」只證明**這一次**印對了；
> **「值自帶身分 ＋ 同一個檢查在舊程式上 FAIL」既證明印對了，又證明這個檢查真的抓得到那個錯。**
> 後者是永久的守門，前者是一次性的。

不用補。

### #31：成因與修法成立，但缺的那個反面比正面重要

成因：她回應沉默提醒的那一句屬於提醒類回覆，不跑主判斷，只看她自己有沒有填 `act end_talk`，
而模型三次都沒照做（對照 052305：三次都沒判斷、第四次她自己填了才走）。
修法在「規則只記錄、AI 來判」這條線上；第一版連開場招呼也判，C 組自己抓到並收窄到
`SilenceNudgeText`。實測 093533 三段各自符合預期。讀不到判決記 Warning 並印原文、
不當成「她不走」—— 這是「解析失敗絕對不能產生一個通過的值」。

**沒守住的那一格**：093533 的 `leaves_now=0` 那一句是「她問他怎麼不說話」——
**本來就明顯不是要走**，只證明它不亂開火，不證明它分得清**臨界**。
而真正會傷玩家的是**誤判要走**：「我等等還有事」「今天有點累」「我待會要去圖書館」
被判成 `leaves_now=1`，她就無故走掉。

**要補的形式（不再跑整趟）**：一張**臨界句表**，**直接餵給那個判斷本身**，每句登記預期判決 ——
應為 0：「我等等還有事」「今天有點累」「我待會要去圖書館」「下次再聊這個」「我剛從食堂回來」；
應為 1：「差不多該回宿舍了」（已驗）「我先走了」「那我回去了」。
全對收案，有一句不對就寫成已知邊界，**不要改口說「大致可用」**。

這比「拿掉判斷後同場重跑」值得做：拿掉判斷只證明差別是這段程式造成的（052305 已經是那個對照），
**臨界句表證明的是它判得對不對，而那是這個修法唯一的風險所在。**

### 下一件 #26／#30／#32：批准，但三個症狀不一定同一個成因

18:35 說「六點要去吃飯」是**時間**對不上；先說百貨後說圖書館是**同一輪內自相矛盾**；
對陌生人說得像熟人是**關係階段**沒給。**三條各自要有自己的成因與守門。**
真是同一個缺口（prompt 沒帶）就講清楚「同一個缺口造成三個症狀」並**逐症狀驗**，
不要因為一次修動就宣告三條都好。

查 prompt 帶了什麼要帶**活性證明**：把組好的 prompt 整段印一次、指出行程／階段／當前時間
**實際在不在裡面**，不要只 grep 變數名。grep 到 0 筆寫成
「我掃過的範圍是 X，這個範圍裡 0 筆」。

## 一之四十二　`_Rotate_MatCapUV` 死得比回報寫的更徹底；兩格由協調者自己讀掉

### 候選要同時講兩件

B 線寫的是「c10 同值卻沒有斑塊 ⇒ 被否掉」。**更強的理由在同一封信裡**：

```
我們這側（extractor）  c01/c05/c11/c10 = -0.7654271   _Is_NormalMapForMatCap = 2
原作                   c01/c05/c11      = -0.7654271（逐值相同）    c03 = 0、權重 1
```

> **兩側逐值相同 ⇒ 這裡根本沒有分歧。**

一條候選要同時滿足 **(a) 我們與原作有分歧**、**(b) 與症狀相關**。這一條**兩件都不滿足**。
只查 (b) 會寫成「相關性不成立」，只查 (a) 會寫成「沒有分歧」，**兩條都寫出來才說明它連候選都不是**。

### 協調者自己讀掉的兩格（省 B 線一趟 slot）

**一、c03 的 `(absent)` 等於原作的 0，不是缺口。**

```
Plugins/KKRuntimePose/.../SharedShaders/KKUTSBindings.inl:243
  {TEXT("_Rotate_MatCapUV"),3,false,FLinearColor(0.0f,-1.0f,1.0f,0.0f),TEXT("")}
                            ↑ type 3（Range）、def 0.0、min -1、max 1
```

⇒ `(absent)` 取宣告預設 0.0 ＝ 原作 c03 的 0 ⇒ **c03／c06／c07／c08／c09／c12 都不用再追這一項**。

**二、「綁進 cbuffer 不等於著色器讀它」這一格也過了 —— 它真的被讀。**

偏移 508 ＝ `cb0[31].w`（31×16+12）：

```
KKUTSProgram.inl:545  r2.w = (v4.w < 0) ? ~0 : 0            ← 鏡像條件
:547                  r8.xy = -cb0[31].zw;
:548                  r7.x  =  cb0[31].w;                   ← _Rotate_MatCapUV
:549                  r7.xyz = float3((r2.w!=0 ? r8.y : r7.x), …)
```

⇒ 它確實進到被執行的那條路徑，還跟鏡像判斷綁在一起。**排除了「宣告了但沒人讀」那種假分歧。**

### 剩下唯一一條腿，以及它的上限（先登記，防止被戲劇性的讀數捧回）

B 線量的是 **extractor 輸出的材質值**，不是執行期 MID。所以剩一問：
**extractor 算出的 -0.7654271 有沒有真的寫進 MID？**（「資產裡寫著什麼」不等於「執行時用什麼」。）

一張卡（c01）就夠，並進下次拿 slot 那一趟。**上限先登記**：

> **即使查出沒寫進去，c10 仍然說它不能是斑塊的唯一成因**（c10 同值、同樣沒寫進去、卻沒有斑塊）。
> 那樣它就是**另一筆獨立缺陷**（matcap UV 沒有旋轉 ⇒ 反光方向整體偏掉），
> **獨立記錄，不回到 mottle 的候選名單。**

c02／c04 從未載入過 ⇒ 降到最低優先，不為它排一趟。

## 一之四十三　dump 的洞：一個同尺寸的通過例不能替另一個尺寸背書

### B 線自己找到的洞，比協調者要的正控更準

暫存 RT 用 `GetTemporary`，而 `_NormalMap`→`_NormalMapForMatCap` 是**唯一一對尺寸相同（2048²）
又前後相鄰**的 dump ⇒ 第二次 Blit 若沒畫進去，讀到的就是前一張殘留。

> **既有的「不同的圖給出不同 PNG」（matcap、mask、c03 的 4096 法線）都是不同尺寸，
> 碰不到這個失效模式，所以不算這一對的正控。**

**正控必須落在失效模式之內，否則它和沒有正控一樣。** 這個洞之所以存在，
就是因為不同尺寸的通過例被當成了全體的正控。

### 反過來也成立，而 B 線自己先挡住了那個推論

> c03 的 `_Set_MatcapMask`→`_NormalMap`（兩張都是 4096²）讀出來不同，是**唯一一組同尺寸的通過例**。
> 它只證明 4096² 那次有畫進去，**推不到 2048² 那一對**。

殘留是「上一張**同尺寸**的暫存 RT」⇒ **每個尺寸各自是一條獨立的路徑。**

### 受影響的讀數清單與分層

- **c01／c05／c11 的「兩張法線內容逐位元相同」⇒ 作廢，等重拍。**
- **「四張卡 PNG hash 相同」帶疑點**（後一張卡的第一張 dump 會拿到前一張卡同尺寸的暫存 RT），
  但「跨卡共用」本來由**物件 id**（-145072／-145076／-145050）支撐、不經過 Blit ⇒ **結論不變**。
- **`sameObject=False` 同理** ⇒ **A 線那條「同時解釋兩個矛盾讀數」的腿還在。**

只有「內容逐位元相同」那一筆懸著，**不要把整組讀數一起退掉**。

### 重拍的兩種分支（先登記）

- **正控過關**（`_MainTex` 的 dump 不等於前一張、也不是洋紅）⇒「兩張法線逐位元相同」是真讀數
  ⇒ 第一刀照兩條分支走（轉換在這張圖上恆等／白名單那條路沒走到）。
- **正控不過**（讀到殘留或洋紅）⇒ 那個「相同」作廢 ⇒ **矛盾整個消失，第一刀回到原本登記的預測。**

### FNV 那一句已撤回

「低 40 位相同、高位不同 ⇒ 強烈指向同一份位元」已在 ERROR_LOG 撤回。

## 一之四十四　協調者改掉自己立的規矩：起 KK 不必再等 A 線

### 規矩的前提消失了

原本要 B 線問 A 線，是因為起 KK 會寫 A 線要讀的那棵樹，**而我們對寫了什麼一無所知**。現在：

- 跑前備份、跑後逐字比已進 `Tools/GamePoseProbe/run_kk_card_shot.lua`，
  **反面測試 PASS**：`--selftest-watch <資料夾>` 用正式那組 snapshot／differ 函數，
  在基線副本（3311 檔）上改 1 byte、加 1 檔 ⇒ 正好報出 `changed Accessory_States.cfg`、
  `added ok_selftest_added.tmp`；放回後 0 differ。
- 上一輪實測 config 3311 檔、plugins 510 檔**內容 0 差異** ⇒ BepInEx 重寫的是同樣的內容、只換 mtime。

⇒ 風險從「靠記性避開」變成「每次都有讀數」，**那正是這條規矩本來想要的東西**。

### 但殘餘風險要講準三層，不能說成已排除

1. **答案不會被改**：答案由內容決定，內容沒變（上一輪量到的）。
2. **mtime 會變** ⇒ A 線那棵樹的 `.ok_cache.sqlite` 可能失效重讀 ——
   **只會慢，不會錯**。A 線看到莫名的 cache miss，原因在這裡。
3. **「內容 0 差異」是上一輪量到的，不是保證**，而那個比對是**事後偵測、不是事前阻止**。

> **所以保險放在事後的補救**：B 線開跑前報一行時間窗與卡單，跑完附 `bepinex_compare.txt`
> 的結果（0 或非 0 都附），比對報出任何差異就立刻停、不把剩下的卡拍完；
> **A 線有權要求重跑落在那個窗裡、又讀 UncensorSelector 設定的任何量測。**

### 為什麼協調者該自己裁這件

B 線手上的工作全部卡在 A 線的一行回覆上，而 A 線在跑長回合。
**一條規矩的前提被量測取代之後，繼續照舊等下去就只是空等。**
放行是協調者的事，連帶要承擔把殘餘風險講清楚、並安排事後補救。

## 一之四十五　街區 #31 收案；三件跟著收案記下來的

### 「說三次才走」不是計數

C 組先讀舊機制（協調者的要求），發現根本沒有那個次數門檻：

- **A**：她自己在 act 填 `end_talk`（`Mind.inl:551` 設 `FarewellPending`）。
  052305 那一趟走的是這條 —— **第四次她才自己填**。
- **B**：沉默扣分滿 3 次（約 30 秒一次）→ `FreeTalkLeavePending` → `FreeTalkSilentLeave`。

> **照「說三次才走」去改，會去動一個不存在的計數。先讀舊機制就是為了抓這種事。**

新判斷與兩條並存不取代：回覆裡已有 `end_talk` 就不判；離場提醒那一句不判；
**判決回來時若已 `FarewellPending` 或 `FreeTalkLeavePending` 就不設第二次道別**（這一道是新加的）。

### 臨界句表（`ok.Street.Test nudgejudge`）

用真的模型與提示跑同一個判斷、只記判決不讓她走。貞德 7 句（Play-20261204T094653）：

- **不該走，5 句全 `leaves_now=0`**：「我等等還有事呢」「這裡好吵喔，聲音都聽不清楚」
  「今天好累啊……」「九點前要回宿舍，不過還早，再坐一會兒吧」「待會我要去圖書館，你要一起來嗎？」
- **該走，2 句全 `leaves_now=1`**：「那我先走啦，明天見」「你不說話的話，我差不多該回去了」

負面那五句**真的像道別**，判成 0 才有意義。**一次性驗證變成了常駐守門。**

### 三件跟著收案記下的

1. **不確定性的守門不要重跑到全綠為止**（見 AGENTS.md 新增那條）。
2. **「B 來不及疊上去」是推的，不是量的** —— 真正讓它安全的是那道
   `FarewellPending`／`FreeTalkLeavePending` 守門，**不依賴任何時序**。
   報告要寫成「由守門保證」，不要寫成「由 30 秒的間隔保證」——
   後者哪天有人把間隔調短就悄悄失效。
3. **用「`SilenceNudgeText` 是空的」排除離場提醒那一句，是拿顯示字串當身分** ——
   改成按種類的 enum／kind 判。

### 下一件 #26／#30／#32 的要求（已交代）

三個症狀（時間對不上／同一輪內自相矛盾／關係階段沒給）**各自要有成因與守門**，不要當一件修；
查 prompt 要把組好的整段印一次當**活性證明**，grep 到 0 筆寫成「我掃過的範圍是 X，這個範圍裡 0 筆」。

## 一之四十六　正控過關，「兩張法線內容相同」是真讀數；於是白名單那條推論反過來指向旗標

### 正控的設計比協調者要的好，而且好在一個可以重用的地方

協調者只要「洋紅清屏 ＋ 同尺寸的 `_MainTex`」。B 線把 `_MainTex` **插在被測的兩者之間**：

```
dump 次序：_NormalMap → _MainTex → _NormalMapForMatCap → _NormalMap    三張都是 2048²
```

⇒ **殘留會有一個可辨認的值**：若是殘留，ForMatCap 會讀出緊接在它前面的 `_MainTex`。
實測七張卡：洋紅像素全 0、`_MainTex` 每張都不同也不等於前一張、
ForMatCap 讀出 `26e8030a59cd6649` ＝ `_NormalMap`、≠ `_MainTex`。

> **三種狀態彼此可分**：等於 `_NormalMap` ＝ 真讀數；等於 `_MainTex` ＝ 殘留；洋紅 ＝ 沒畫進去。
> **「不是洋紅」只排除一種失效，「等於一個特定的錯值」同時排除兩種。**

BepInEx 比對：config 3311 檔、plugins 510 檔，**0 差異** ⇒ A 線的量測不受這一趟影響。
B 線也照要求補了那一句：**若報出差異，因為整趟結束才比、不知道是哪一張卡寫入的，
七張全部作廢重跑，不是「前幾張可用」**（這一趟沒走到這條分支）。

### 推論往前一步，而它和白名單撞在一起

```
原作：_NormalMapForMatCap 七張都是 26e8030a59cd6649
      _NormalMap          c01/c02/c04/c05/c11 等於它；c03/c10 是另一張 4096²（f10cf2d0…）
      而那兩張是「兩個物件、內容逐位元相同」（sameObject=False ＋ FNV 相同）
```

`TextureFromBytes` 是**每次呼叫各自 blit 進一個新 RT** ⇒ 若 `_NormalMap` 真走了
`normal_convert`／`normal_convert_opengl` 而 matcap 那張沒走，**內容必定不同**。

> 內容相同 ⇒ **原作要麼兩張都轉、要麼兩張都沒轉**；
> 而 matcap 那張按白名單**確定沒轉** ⇒ **原作的 `_NormalMap` 在這張卡上也沒有被轉。**

**所以要問的不再是「我們該不該對齊白名單」，而是「原作為什麼連白名單裡的那張也沒轉」。**
最便宜又最可能的一條：**那個 KK 安裝的 ME 設定 `Convert Normal Maps` 是關的**
⇒ 原作什麼都不轉，而我們只要那個全局旗標算出 true 就轉 ⇒
**分歧在那個旗標本身，不在白名單。**

那也意味著**我們可能連 `_NormalMap` 都多轉了一次**，範圍比第一刀原本的大。
**所以第一刀繼續暫緩，而且它的範圍要重新定。**

### 新的分類器在原作側用另一支儀器重現了一次 —— 但它是預測器，不是缺陷

```
沒有斑塊：c03、c10  —— body _NormalMap 是同一張 4096² RT（id -307982）
有斑塊：  c01、c02、c04、c05、c11 —— body _NormalMap 就是那張 2048²（＝ ForMatCap）
⇒ 斑塊的有無與 body 用哪一張 _NormalMap 完全分組一致，七張全對
```

B 線自己標明**只滿足 (b)、(a) 未量**。協調者再補一層身分：
**用哪一張是卡片給的輸入**（c03／c10 用了另一張 4096²），**不是我們做錯的事**
⇒ **不要讓分類器變成成因**，還是得說出「為什麼兩張相同就會壞」。

### 唯一一條「條件就是兩張圖相同」的機制，升到第一名

> 原作建**兩個**（已量到）。若我們對同一份 bytes 只建**一個** texture、兩個落點共用它，
> 而 `OkTextureSettings`（`srgb`／filter／mip）是 **per-texture** 的
> ⇒ 共用一個物件就只能有一份設定，**那份設定最多只對其中一個落點正確**。
> 兩張圖不同的卡（c03／c10）各自有自己的物件、各自的設定 ⇒ 沒有斑塊。

**兩側夾同一件事**：
- **A 線（讀程式，不必跑遊戲）**：`runtime_textures` 對這一對落點算出一個鍵還是兩個；
  共用那份的 `srgb` 按哪個落點算（`mark_native_runtime_normal_texture` 把 `srgb` 硬寫 1）。
- **B 線（下一趟 slot）**：c01 那兩個落點在我們這側是同一個貼圖物件還是兩個、各自的 sRGB。

**判准先登記**：我們也是兩個、各有各的 sRGB ⇒ 這條關掉；
**我們是一個共用 ⇒ 確定的分歧**，修法是讓兩個落點各建一個、即使 bytes 相同 —— **那正是原作的行為**。
並且明確交代 B 線：**照實報你量到的，不要去對齊 A 線的答案** —— 兩側對不上就是新線索。

### A 線的新次序（前兩名都不必跑遊戲、不必等人）

1. 「一個還是兩個 texture」＋ 共用那份的 `srgb` 來自哪個落點。
2. 原作的 `Convert Normal Maps` 實際值 ＋ 我們算出的 `convert_normals`
   （含**它讀的是哪一個檔案** —— 卡片旁的／專案 `Config/` 的／遊戲那棵樹的；讀的檔不同就是分歧本身）。
3. 把那張 2048² 的來源 bytes 分別跑過我們的轉換與不轉、比兩份輸出。
   **這一格的意義變了**：若恆等，則「原作沒轉」就無法從內容相同推出來，第 2 條的結論要跟著放寬。
4. 第一刀等 1～3 到齊再重新定範圍與預測，**現在不要落刀**。

### 補表格

原作 c10 的 `_Rotate_MatCapUV` ＝ -0.7654271（與有斑塊的三張相同，候選已死，只為補全）。

## 一之四十七　街區 #31 正式收案：兩輪變的是措辭，不是重摇同一批

C 組跑了協調者給的八句（簡體）：應為 0 的五句全 0、應為 1 的三句全 1，**8/8，沒有已知邊界**。
加上前一輪 094653 的七句（繁體、措辭不同），**兩輪 15 句沒有誤判**。

> **這兩輪比「同一批重跑兩次」強，而且強在變的是輸入、不是重摇同一個輸入。**
> 不確定性的守門跑兩次同一批只是多摇一次骰子；**換措辭還全對，證明它抓的是語義上那個區別，
> 不是某幾句話的字面。** 而且兩輪都留著、沒有挑一輪當結果。

**log 印出理由，讓以後的翻盤可診斷**：「只說等等還有事，未明言現在就離開」「只是把話題延後」
—— 這幾句理由說明它判的正是「有沒有明言現在離開」這個區別，而不是碰巧猜對。
**哪一句翻了，有理由可看就知道是提示退化還是模型換了；沒有理由就只剩一個翻掉的位元。**

**登記一個範圍**：這 15 句全部餵給**貞德**一個角色，而提示裡很可能帶她的人設
⇒ **驗過的是「貞德這一個角色」**。以後若寫「這個判斷沒問題」，要講清楚是在哪些角色上驗的。
下次有別的女角在手上時順手跑一輪那張表，**不為它單獨排一趟或占 slot**。

## 一之四十八　確定的缺陷：PNG 解析路徑從來沒問過 `override_bundle_source`

### 兩條分支不是用同一個解析器拿貼圖的

```
GPU：named_texture_gpu（clothes_texture.rs:40）
       entry 的 __zip → mods::override_bundle_source → abdata/<ab>
CPU：png_from_bundle（catalog_textures.rs:534）
       sideloader PNG → head／body 池 → zip → png_from_ab
     而 png_from_ab（entries.rs:754）＝ game_root.join("abdata").join(ab) 直接讀，
     全程沒有問過 override_bundle_source
```

量到的（KKS k03，`D:/KoikatuSunshinezz`，同一個 bundle、同一個名字、兩邊 rank 都 1000）：

```
TEXSRC     cf_under_05_2_bot_t  ab=chara/co_shorts_00.unity3d  src=bundle  1024x512
TEXSRC-GPU cf_under_05_2_bot_t  ab=chara/co_shorts_00.unity3d              2048x1024 format=98(BC7) mips=12
被忽略的是：mods\Sideloader Modpack - KKS_Fixes\[DeathWeasel][KKS] Texture Fixes v2.0.2.zipmod
```

那張卡 20 筆解析裡 **6 筆**忽略了 override，涉及三個 bundle：`co_shorts_00` 與 `co_bra_00`
（同一個 Texture Fixes —— **一個存在目的就是修 vanilla 貼圖的 mod**），
以及 `chara/mt_eye_hi_up_00`（`[Tansen] Eyes Skin v2.0`）⇒ **不只衣服，眼睛高光走同一條路。**

### 為什麼它在 KK 上永遠是活的，而且隱形

KK 的 `Shader Forge/create_topN` 被拒 ⇒ **衣服永遠走 CPU 分支** ⇒ 這個 pre-emption 一直發生，
**而且沒有第二條分支可以對照**。A 線在 KKS 上有 GPU 那一側當參照才看得見它。

> 這是「儀器只裝了一半，它的沉默被當成排除」的**反面**：在 KKS 上有參照所以看得見，
> 在 KK 上它完全隱形。**而主線上「原作有 X 我們沒有」而 X 是一張貼圖的細節時，
> 這是一個已知的、確定的來源。**

### A 線自己更正的那個講法，形狀比它寫的更一般

它本來要報「18 件裡只有 1 件對不上（尺寸 2048x1024 vs 1024x512）」。

> **同尺寸的 override，在「尺寸」這把尺上和「沒有 override」長得一模一樣。**

k03 實際有 **3 個** bundle 被 override，尺寸只抓到 HD 替換那一個。正確講法是
**「只有 1 件的 override 改了尺寸」**，不是「只有 1 件受影響」——
**那個『1』會被讀成受影響的件數。**

### 被自己的儀器否掉的兩個猜測（登記，免得日後又撿回來）

1. 「head／body 貼圖池被先查、`tex_name_rank` 給純前綴關係 400 分、所以池子搶走了」⇒ **否掉**：
   21 筆 TEXSRC、**0 筆 INEXACT、0 筆來自池子**，短褲是從自己的 bundle、rank 1000 拿的。
   （**總數 21 非零是儀器跑過的活性證明。**）
2. 「BC7 解碼或 `shrink_base_for_measurement` 把它減半」⇒ **否掉**：`OK_SHRINK_BASE` 沒設；
   而且 PNG 側宣告 **1024x512 DXT5**、GPU 側 **2048x1024 BC7** ⇒ **format 也不一樣 ⇒
   根本是兩個不同的資產，不是同一個資產被縮小。**
   **這一條把方向整個掰正** —— 只比尺寸會往「誰把它縮小了」找一整圈。

### GPU vs CPU 校准：成立，但結論要限定範圍

- **噪聲底**：同一件跑兩次 GPU bake，**18 件全部 mean=0.000 max=0、逐位元相同** ⇒ 任何非零都是真的。
- **保真度**（只取沒有輸入混淆的件）：mean ≤ 0.026、max ≤ 7（max=7 在 k02 的鞋），每通道平均 0.1 以內。
- ⇒ **就「這段算術」而言**，拒了 KK 的 ABI 走 CPU 是速度問題、不是正確性問題。

**不要擴寫成「CPU 分支沒問題」** —— 上面那個缺陷正好證明 CPU 分支有另一個問題，只是不在這段算術裡。
而且這是 KKS 兩張卡、18 件裡的無混淆子集，對 KK 自己的件數什麼也沒說。

### 「開關是真的在跑」那一格差點栽，而救回它的東西要記住是什麼

第一趟 `cpu` 那一遍印出 `gpu=7 cpu=0` —— 和 GPU 那兩遍一樣。原因是 `ok-extract.exe` 停在
09:06:10、比 `OK_CLOTHES_CPU` 加進去還早（跑過 `cargo check`／`test` 與兩個 UE 目標，
**但沒重建那支 exe**）。

> **救回它的不是記得要重建，是把 `clothes bake branches` 三個計數印了出來。**
> 沒有那三個數，這一輪會印出一串「CPU 和 GPU 完全相同」的假結論，
> **而且長得和真的相同一模一樣。**

這是「每一個『沒有』旁邊都要帶一個非零的總數當活性證明」最乾淨的一次兌現。

### 協調者的裁決：修，分三步，refresh 絕不跟修法同一刀

**第 0 步（先做，幾分鐘，而且它卡著 B 線）**：`runtime_textures` 對那一對法線落點算一個鍵還是兩個、
共用那份的 `srgb` 按哪個落點算。B 線同一趟從 UE 側讀同一件事，**兩側夾同一件事**。

**第 1 步：只改程式**，讓 PNG 路徑也照 override。
- 帶**預設關**的反向開關（`OK_PNG_IGNORE_OVERRIDE=1`）把舊行為裝回去 —— 和 matcap 那一刀同形狀。
- 驗收用現成的尺：`OK_TEXSRC=1` 下那 6 筆要變成照 override，而且 `TEXSRC` 的尺寸**與 format**
  要和 `TEXSRC-GPU` 對上（format 要一起比，就是上面那條教訓）。
- **反面測試**：沒有 override 的 bundle 改前改後**逐位元不變**（k02 那 27 筆從自己 zip 答的不該動）。
- **⚠ 一個會讓這一刀看起來沒生效的坑**：這條解析的結果有沒有進遊戲資料夾的 `.ok_cache.sqlite`？
  若有、而**鍵裡沒有 override 來源**，舊紀錄會把新行為蓋掉 —— 那會長得和「修了沒用」一模一樣，
  或更糟：**在開發者機器上（快取已失效）有效、在別人機器上無效**。
  有快取就在 `entries.rs` 的 sql key 加版本標記，**不要動 `CACHE_VER`**。
- 提交帶齊「驗證：」行。

**第 2 步：基礎庫 refresh 是另一件，先提案、不要動手。** 它會改開卡吐出來的位元組 ⇒ 撞上
「程式修好了、基礎庫還錄著舊答案」。提案要有：哪些受影響的來源**由庫作答**
（`KKS_Fixes` 在 `Tools/base_library_shared_mods.txt` 裡）、哪些在各卡自己的 pack
（`[Tansen] Eyes Skin` 大概是這一類 ⇒ 重轉該卡、不刷庫）；**不刷會錯在哪，講得出來才刷**
（12-01 那次 141 個裡只有一個由庫作答、刷了 51 張卡打不開、說不出修好什麼，最後沒刷）；
刷則備份 `base_v1`、`OKLIB_REFRESH` 只重錄受影響來源、前後各跑 `ok_cards.lua verify --sample N`，
並寫明**重錄後舊卡可能缺新問題的答案而打不開**。**範圍由協調者定。**

### 這一刀目前只加 log

`OK_TEXSRC=1`、預設關、不改行為，**兩邊都印「沒有」（`NONE`／`no_override`）
⇒ 儀器沒裝上和真的沒有分得開。**

### KK 側的曝光筆數

A 線量不了，因為它剛答應 B 線起 KK、那棵樹讓出去了 —— **先問再讓，不是先做再說。**
協調者回覆：B 線的窗口 09:52～10:07 已結束、0 差異，下一趟拿 slot 讀的是**讀卡器**不是 KK
⇒ F 樹空出來了，A 線可以去量，**對稱地給 B 線一行時間窗與範圍**（只讀不寫，不必等回覆）。

## 一之四十九　協調者的首要假設沒有載體：KK 根本沒有 `Convert Normal Maps` 這個設定

### 白名單那一層：兩個遊戲完全相同，一刀切

```
KK  MaterialEditorPlugin.cs:228-230   NormalMap / NormalMapDetail / BumpMap
KKS MaterialEditorPlugin.cs:202-204   NormalMap / NormalMapDetail / BumpMap
```

`NormalMapForMatCap` **兩個遊戲都不在清單裡** ⇒ **白名單這一層不必按遊戲分。** 這一格結案。

### 但「設定」那一層必須按遊戲分，而且方向和協調者猜的相反

- **KKS** `MaterialEditorPlugin.cs:104` 綁定 `Config.Bind<bool>("Config","Convert Normal Maps",true,…)`，
  並在 `:690` 用它擋住 `ConvertNormalMaps(material)` 那一整個材質層的 pass ⇒ **KKS 有，而且真的在擋。**
- **KK** 全樹搜不到這個綁定。KK 只有 `MaterialEditorPluginBase.cs:459` 的
  **`"Convert Normalmaps On Export"`** —— 那是**匯出**用的，只在 `MaterialEditorUI.cs:1330`
  當成 `unpack` 參數傳進去。
- KK 的載入期那條路 `MaterialEditorPluginBase.cs:189` 逐行讀過，**只擋一件事**：
  `if (!NormalMapProperties.Contains(propertyName)) return false;` —— **沒有任何 config 閘門。**

> ⇒ **協調者那條「原作那個設定關著」沒有載體：KK 上沒有可以關的東西。
> 整條作廢，不分層、不保留機制。**

### 從反編譯源碼讀出來的目標模型（寫下來免得日後重新推）

```
whitelisted（NormalMap / NormalMapDetail / BumpMap）：
    KK  → 無條件轉（載入期沒有 config 閘門）
    KKS → 由 cfg 的 Convert Normal Maps 擋（default true）
NormalMapForMatCap / _NormalMapa：
    兩個遊戲都永不轉
```

### 順帶挖到的潛伏缺陷：我們在 KK 上有一個閘門，而 KK 沒有那個閘門

`material_editor_converts_normals`（`clothes_texture.rs:721`）讀 KK cfg 的 `Convert Normal Maps`，
**那個 key 不存在**（只有 `Convert Normalmaps On Export = true`）⇒ `find_map` 回 None、
`unwrap_or(true)` ⇒ **我們算出 true**。

**三層講準：**
1. 對 `_NormalMap`：KK 無條件轉、我們也轉 ⇒ **結果相符，但是碰巧的** ——
   我們靠一個在 KK 上不存在的設定的預設值撞上去。
2. 對 `_NormalMapForMatCap`：KK 永不轉、我們轉 ⇒ **原本那個缺陷照舊成立。**
3. **潛伏缺陷**：有人在 KK 的 cfg 寫下一行對 KK 毫無意義的 `Convert Normal Maps = false`，
   我們會停止轉 `_NormalMap` 而 KK 照轉 ⇒ **多一個原作沒有的分歧。**

### 協調者的裁決：它可以和 matcap 那一刀同一個 commit，理由要講明

**它今天沒有任何可觀測的後果**（key 不存在 ⇒ 已經是 true）⇒ **它不會混淆 matcap 那一半的結果。**
混刀的禁忌是「結果不如預期時分不出哪一半」，而一個零可觀測變化的改動不構成那個風險。
兩半各自帶自己的開關與反面測試。

**閘門那一半的反面測試有一個硬條件**：**不要寫真的那棵 KK 樹的 cfg**
（那是 B 線在用的樹，上次 09:23 的污染窗就是這樣來的）—— 用 fixture／臨時副本。
判准：`Convert Normal Maps = false` 時 **KK 仍轉三個 whitelisted、KKS 不轉** ⇒ PASS。

## 一之五十　「兩張逐位元相同」剩下的兩條解法，以及一個兩側都沒提的判別式

### 剩下兩條（A 線只登記、不選 —— 處理方式對）

- **(2)** 轉換在這張圖上是**恆等**。
- **(新)** 身體的 `_NormalMap` **從頭沒走 ME 的覆寫路徑**，ME 沒碰過它。
  `ConvertNormalMap` 只在 `MaterialEditorCharaController.cs:2251/2272` 套用 **ME 覆寫貼圖**時被呼叫；
  卡片若沒有用 ME 覆寫 `_NormalMap`，ME 就不會轉它，而 matcap 那張（有覆寫、但不在清單）也不轉
  ⇒ **兩張都沒轉、內容相同，完全自洽，而且不需要任何設定。**

A 線偏向後者但兩個都沒量，**只登記不選**。

### 協調者補的判別式：RenderTexture 還是 Texture2D

- ME 的 `TextureFromBytes` 是 blit 進 `new RenderTexture(w,h,0)` ⇒ **ME 供的會是 RT**。
- 遊戲自己從 bundle 載入的 vanilla 貼圖應該是 **Texture2D**。

> ⇒ **若原作側的 `_NormalMap` 是 RenderTexture，就表示 ME 供了它** ⇒ **(新) 不成立，只剩 (2)。**

**而這個推論有一個前提，不替它跳過**：KK 裡若還有別的東西會把 body 貼圖 blit 成 RT
（overlay／KKABMX／uncensor／別的 plugin），那「是 RT」就推不出「ME 供的」。

**所以這一格是兩步**：
- **(a)** 逐 property 確認 `_NormalMap`／`_NormalMapForMatCap`／`_MainTex` 各是 RT 還是 Texture2D
  —— **派給 B 線**（它正在建的 `DumpPartMaterial` 順手就有），
  並明確要求**不要靠協調者早先轉述的「所有 body 貼圖都是 RenderTexture」那句印象**。
- **(b)** 確認 ME 的 `TextureFromBytes` 是不是 KK 裡唯一會把 body 貼圖變成 RT 的路徑 —— A 線讀程式。

**結論由兩側合起來下，B 線只給事實、不必在報告裡替它下結論。**

### A 線自己把那條腿降級了

「內容逐位元相同」被正控扶成真讀數之後，它**反而削弱**了「`_NormalMap` 轉了、matcap 沒轉」
這個原本的推論（若真的一轉一不轉，內容就該不同）⇒ 那條「同時解釋兩個矛盾讀數」的論證：
**第二條腿（跨卡共用）還在，第一條腿要重判。** 它沒替它找理由保留，自己降級。

### `runtime_textures` 是 per-property —— 問題往下游推一格，不是關掉

`mark_native_runtime_normal_texture`（`:717`）按 property 寫入 ⇒ **設定這一層我們兩個落點各有一份。**
所以要判的是**再下游**：同一份 bytes 會不會被併成**一個 texture 物件**。
併成一個，那個物件只能帶一組 GPU 設定 ⇒ per-property 的設定表就白設了。
**機制還活著，只是位置換了。** B 線用 uid 讀的正是這一格（三種狀態已登記）。

### `OK_TEXSRC` 那一刀收下，以及一個新的「沉默＝通過」通道

`f20e673cc` 留本機。驗證行齊全：`cargo check` 18.51s／`--no-default-features` 19.73s、
`cargo test --release --lib -j 8` **630 passed / 0 failed / 565 ignored**、
`OpenKoikatsu` 與 `OpenKoikatsuEditor` 兩個 Win64 Development 都連結成功、`may-build` 單獨跑回 exit 0。

> **背景工作先回 exit 0，輸出檔卻是空的**（讀得比它 flush 早）——
> **exit 0 配空輸出，和「測試根本沒跑」長得一模一樣。**
> 憑據是 `test result` 那一行，不是結束碼。

A 線重跑一次把那行抓到手才算。這和「額度用完就不印，看起來和沒有別的要報一模一樣」同族：
**一個會安靜給出通過外觀的通道。**

### 次序不變

**(1) 同一份 bytes 會不會併成一個 texture 物件 ＋ 共用那份的 `srgb` 來自哪個落點
→ (2) 恆等測試 → 然後才定第一刀的範圍與預測**（此時把閘門那一半一起寫進規格）。
**第一刀現在仍然不落。**

## 一之五十一　共用物件那條關掉；而同一趟冒出三件新的，其中一件讓跨樹比對失效

### 按登記的判准關掉兩條

```
我們 c01：_NormalMap          = Texture2D_37（1024²、非 sRGB）
          _NormalMapForMatCap = Texture2D_28（1024²、sRGB）
⇒ 兩個物件、各有各的 sRGB ⇒ 「共用一個物件」這條機制關掉
（而且是「兩個都真的綁上」那種狀態，不是「其中一個沒綁」—— 三種狀態分得開）
```

**`_Rotate_MatCapUV` 整條清掉**：MID 裡是 -0.765427、**有寫進去**，c03=0、c10=-0.765427，
**與原作逐值相同** ⇒ 連「沒寫進 MID」那個 fallback 都不成立，不留獨立缺陷。
`_MatCap` 三張（1／1／0.4）兩側也相同。

### 第一名的新格：我們兩個落點裝的是不是同一張圖

```
原作 c01：兩個落點 ＝ 兩個物件，內容逐位元相同
我們 c01：兩個落點 ＝ 兩個物件，sRGB 一個線性一個 sRGB，內容是否相同 —— 沒量
```

> **若我們這側兩個落點裝的是「兩張不同的圖」，而原作裝的是「同一張圖兩次」，
> 那就是一個條件正好等於分類器的分歧**：有斑塊的 c01/c02/c04/c05/c11 恰恰是原作
> 兩個落點**同一張圖**的那幾張；我們若在其中一個落點漏了什麼、另一個沒漏，
> 壞掉的正好就是那幾張，而 c03/c10（原作兩張本來就不同）不受影響 —— **分組自動對上。**

**這一格不必走 UE、不必拿 slot**：在 `ok-extract` 裡印出交給每個落點的那份 bytes 的 hash
（及尺寸／format／`source_srgb`）就答了。**派給 A 線；已明確告訴 B 線不要為此去動 E 樹。**

**判准**：bytes 相同 ⇒ 關掉；**不同 ⇒ 確定的分歧**，接著找分叉點，
而**那一步的條件必須解釋「為什麼只在原作兩張相同時才壞」—— 不要只報不同就收。**

**它優先於恆等測試**：恆等測試回答「轉換有沒有效果」，這一格回答「兩個落點有沒有分叉」，
而後者的條件正好等於症狀的分組。

### 第二個新分歧：解析度 1024² 對 4096²／2048²，很可能就是那個 override 缺陷

```
我們：全部 1024²（c03/c10 共用 Texture2D_80、c01 是 Texture2D_37 —— 分組和原作一致）
原作：4096²（c03/c10）、2048²（c01 等）
另外：_Set_MatcapMask 原作 4096²、我們 1024²
```

**分組對、解析度不對。** 但**不要寫成「我們降採樣了」** —— 按同日那條教訓，
**尺寸不同要連 format 一起看，否則「兩個不同的資產」會被讀成「同一個被縮小」。** 兩條分開量：

- **(甲)** 我們載入的是**同一張圖的低解析度版本**（真的降採樣）。
- **(乙)** 我們載入的是**另一張資產** —— vanilla 的低解析度原圖，而原作用的是某個 mod 的 HD 替換，
  **而那正是 override 被忽略的後果。**

**(乙) 的形狀和 A 線剛確認的缺陷一模一樣**（`KKS_Fixes` 的 Texture Fixes 把 vanilla 的
1024x512 換成 2048x1024 的 HD 替換，而 PNG 路徑沒問過 `override_bundle_source`），
**而且它連 `_Set_MatcapMask` 的 4096²／1024² 一起解釋掉。**

要量的三件（A 線側，`OK_TEXSRC=1` ＋ KK 樹）：原作那張 2048²／4096² 由哪個 bundle／mod 提供；
我們的 PNG 路徑解析同一個名字時有沒有忽略那個 override；**連 format 一起報**。

**(乙) 成立 ⇒ 那個 override 修法的影響範圍從「貼圖細節」升級到「身體法線的解析度與內容」，
而且它就是 mottle 的候選之一**（低解析度／不同內容的法線經 ×2 外插再進帶梯度的 matcap，
硬邊是合理後果）。**但這是協調者推的，不是量到的**，要和上一節那一格合起來判。

### 第三件最重：兩棵樹對同一張 KK 卡選到不同的著色器家族

> **F 樹的 body 是 `MID_M_KoikanoSkin`（配方 `Koikano/main_skin`，參數裡完全沒有 matcap）；
> E 樹走 KKUTS。同一張卡。而之前的斑塊比對全在 E 樹做的。**

B 線自己講對了「F 樹這一趟的讀數不能拿來對」，但影響比那更大：
**一個會讓兩棵樹對同一張卡選到不同著色器家族的分歧，會讓所有跨樹比對失效**，
而我們正拿它做 12 張卡的結案判准。

手上證據指向 F 樹那條是錯的（原作 c01 body 帶 `_MatCap_Sampler`／`_Set_MatcapMask`／
`_Is_NormalMapForMatCap`／`_BlurLevelMatcap`／`_MatCapColor`，**那是 KKUTS 家族的 property**，
一個完全沒有 matcap 的配方對不上）—— **但 property 的存在是強證據、不是定論。**

**定論是 shader 的名字，兩種結果先登記：**
- 原作 c01 body 的 `material.shader.name` 是 **KKUTS 家族** ⇒ **F 樹選到 `Koikano/main_skin` 是缺陷。**
- 是 **Koikano 家族** ⇒ 反過來是 **E 樹**錯，**而那會把整批斑塊比對的基礎換掉、第一刀的範圍要重劃。**

派工：**B 線**讀那個名字，並查 F 樹為什麼選到 Koikano；**A 線**查 E 樹這側的配方選擇憑什麼選 KKUTS。
`Plugins/`／`Source/` 是三組共用 ⇒ **兩棵樹行為不同就表示有一邊沒同步**，
和「不能讓別組編譯失敗」同一類。**在那個名字到手之前，第一刀繼續不落。**

### 程序：跑別棵樹的程式，只讀也要先報一行時間窗

B 線這一趟跑 **E 樹的讀卡器**取值 —— 做法對（要可比就該用同一棵樹），而且它**逐字節核過
E 樹的 ini 沒變**、slot 也釋放了。但還有一個寫不到 ini 的風險：
**跑別人樹的讀卡器會鎖住那棵樹的 DLL，它的 editor 目標就連結不了（`LNK1104`），
而 A 線正在那棵樹上建置。**

> **鎖 DLL 和寫檔是兩種不同的干擾，核過 ini 沒變並不涵蓋前者。**
> 所以照 KK 那條規矩對稱辦：**跑別棵樹的程式，開跑前給持有者一行時間窗與範圍 —— 只讀也要。**

### A 線的新次序

1. **兩個落點的 bytes 相同嗎**（`ok-extract`，無需遊戲／slot）。
2. **原作那兩張法線的來源 bundle／mod ＋ 我們有沒有忽略它的 override**（含 format）。
3. 恆等測試。
4. E 樹這側的配方選擇邏輯（為什麼是 KKUTS）。
5. **第一刀最後才定範圍 —— 現在不落。**

## 一之五十二　定論：F 樹錯、E 樹對，而且是程式沒同步

### 名字是定論，property 清單不是

```
F:\OpenKoikatsu\Saved\Tests\KKMatcapCtl1204\CardNN.texinfo.tsv
  material 0 cf_m_body KKUTS          ← 七張卡，印的是 mat.shader.name（KKCardShot.cs:115）
```

⇒ **原作 body 走 KKUTS（**這七張**：c01–c05、c10、c11）⇒ E 樹對、F 樹錯 ⇒ E 樹做的斑塊比對基礎不變，不必重做。**
事先登記的另一種結果（整批比對基礎換掉、第一刀範圍重劃）**沒有發生**。

**2026-12-08 補範圍（B 線 `KKTexInfo1208`）**：上面那一句當時寫成沒有範圍的「原作 body 走 KKUTS」，
**那個推廣不成立** —— 原作 **c06 是 `KKUTSitem`**、**c07／c08 是 `Shader Forge/main_skin`**
⇒ **「原作 body 走什麼」是逐卡的**；而「F 樹錯」那一刀的範圍只對 KKUTS 那幾張成立，
**c07／c08 上走 Forge 恰好是對的**。所以任何「我們身體配方錯」的說法都要帶卡號。

### 成因：F 樹少了 E 樹的一個 commit

```
F 樹讀卡器日誌：original card from the OK base library + its zipmods
E 樹讀卡器日誌：Koikatsu 1 card from the installation at F:/Koikatsu/...
```

E 樹 commit **`c80da88dc`**（12-04 01:05「KK 卡不再經 KKS 基礎庫開」，`card_is_foreign_to_library`）
在 F 樹不存在（`git cat-file` 找不到、F 的 `oklib.rs` 裡沒有那個函式）
⇒ **F 樹仍用 KKS 基礎庫開 KK 卡 ⇒ body 拿到 KKS 的 `Koikano/main_skin`（參數裡完全沒有 matcap）。**

**兩棵樹行為不同就表示有一邊沒同步，和「不能讓別組編譯失敗」同一類。**

### 盤點的範圍比 B 線說的大

B 線自己先懷疑了自己今天那兩趟（`MidDump1204`、`MidDumpSrc1204`，只拿來驗指令、讀數沒進結論）
—— **自己先懷疑自己的讀數，是該有的動作。** 但範圍要往回拉：

> `c80da88dc` 是 **12-04 01:05** 才在 E 樹落的 ⇒ **在那之前，F 樹開 KK 卡從來都是走 KKS 基礎庫。**

所以要一份清單（「量測在某些輸入上明顯壞掉，就要懷疑它在其他輸入上也壞」）：
所有「拿 F 樹讀卡器開 **KK 卡**」得出的讀數與結論，不限今天；每條標明用的是哪棵樹、
支撐過哪個結論、合併後要不要重做。**不是 KK 卡的（CrowdAPNG／OK 卡 —— 毛球三聯拍、
`hide_hair`、襪子那些）明確排除在外，不要連坐。** 結論寫成清單，**不要寫成「應該大部分沒事」**。

### 合併：只拿那一個 commit，而且有一個反面測試不能省

E 樹的 commit 沒推上去 ⇒ 走**本機 fetch**（`git fetch E:/OpenKoikatsu master`）再
**cherry-pick `c80da88dc`**。

- **不要 merge E 的 master** —— 上面有 A 線正在進行的改動（`OK_TEXSRC` 那一刀等），
  整條拉過去會把別人半成品的行為帶進 F 樹。
- cherry-pick 不乾淨就**停下來報告，不要即興改**（已同時問 A 線那個 commit 是否自足）。
- 合併後兩個 UE 目標都要建（`Plugins/`／`Source/` 三組共用），帶齊「驗證：」行。

**驗收（正面）**：F 樹開 KK 卡的日誌那一行要變成 `Koikatsu 1 card from the installation at …`，
且 body 的 shader 是 KKUTS。

**驗收（反面，不能省）**：**OK 卡與 KKS 卡必須仍然從基礎庫開。**
`card_is_foreign_to_library` 若判得過寬，會把本來該走基礎庫的卡也判成 foreign ——
**那會壞掉一大片，而且症狀和「卡開不起來」或「缺件」長得一樣、不會指向這一刀。**

## 一之五十三　判別式解開：只剩「恆等」，而前提 (b) 變成承重的

### 原作側三張貼圖都是 RenderTexture

```
原作側（逐行讀的，不是印象）：七張卡的 _MainTex／_NormalMap／_NormalMapForMatCap 都是 RenderTexture
```

⇒ **`_NormalMap` 是 RT ⇒ ME 供了它 ⇒「身體的 `_NormalMap` 從頭沒走 ME 覆寫路徑」不成立**
⇒ **「兩張逐位元相同」剩下的解釋只有 (2)：轉換在這張圖上是恆等。**

**所以恆等測試從第三名升到第二名 —— 它現在是唯一活著的解釋。**

**而前提 (b) 現在是承重的**：KK 裡除了 ME 的 `TextureFromBytes`，還有沒有別的東西會把 body 貼圖
blit 成 RT（overlay／KKABMX／uncensor／別的 plugin）？有的話「是 RT」就推不出「ME 供的」，
(新) 會活回來。**所以要和恆等測試一起做，不要只做其中一個。**

### 協調者裁掉的一半：我們這側的 `Texture2D` 不帶任何信息

B 線同時報了「我們這側都是 `Texture2D`」。**那一半對這個問題不帶任何信息** ——
我們的 Texture2D 是 **UE 的貼圖物件**，和 Unity 的 `Texture2D`／`RenderTexture`
**不是同一組概念** ⇒ **並排會產出一個假分歧。**

> **不要讓「原作是 RT、我們是 Texture2D」成為一條差異。**

B 線照實報兩邊、不替它下結論，是對的；協調者明確裁掉我們那一半的解釋力。

### 三態 `source=` 成立，而 E 樹那次仍然不是讀數

`ok.Debug.DumpPartMaterial` 的 `source=` 三態：`self`／`parent:<名>`／`default`。
**反面測試**：F 樹開 c01，1×1 佔位圖 `T_bump`／`T_white` 印 `default`、執行期貼圖印 `self`，
合計 default 72、self 48；兩個 UE 目標都 Succeeded ⇒ **儀器成立。**

而 B 線自己把上次「兩個落點都真的綁上」降級 —— 那是**從貼圖名字的形狀推的**
（執行期名 vs `T_bump` 這類預設資產名），E 樹的 `ok.Mat show` 沒有 `source=` 欄，**不算讀數**。
**採納。**

**但這一格不必等 E 樹裝指令**：A 線在 `ok-extract` 裡印那兩份 bytes 的 hash 時，
**順手就能說出兩個落點各自有沒有被綁** ⇒ 併進 A 線那一格，B 線不必動 E 樹。
`DumpPartMaterial` 進 E 樹不急。

### hash 不可比那一條，B 線已經答到底

A 線問的兩個 hash 來源：**兩個都是標準 FNV-1a，但吃的是兩個編碼器產出的不同 PNG 位元組
⇒ 本來就不可比。** 這把早上那一筆從「位數對不上」收斂到「輸入不同」，更準。

### A 線的次序（更新，而且短了一項）

1. **兩個落點的 bytes 相同嗎 ＋ 兩個落點各自有沒有被綁**（`ok-extract`，無需遊戲／slot）。
2. **恆等測試 ＋ 前提 (b)** —— 一起做。
3. **原作那兩張法線的來源 bundle／mod ＋ 我們有沒有忽略它的 override**（含 format）。
4. ~~E 樹這側的配方選擇邏輯~~ —— **已由 shader 名字答掉，刪掉。**
5. 第一刀最後才定範圍。**現在仍然不落。**

## 一之五十四　成因找到了：一份 payload 落進兩個槽，原作保持相同、我們送進兩套 transform

### 量到的（A 線側，不跑遊戲）

```
卡            斑塊   body _NormalMap 輸入   body _NormalMapForMatCap 輸入
c01/c02/c04/c05/c11   有     3539051              3539051        ← 同一份
c03/c10               無     12779916             3539051        ← 不同

我們這側的輸出：
  body _NormalMap            fnv=f7b9f3e35e21b933  bytes=4130457
  body _NormalMapForMatCap   fnv=671567538c2eaa41  bytes=3587593   ← 同一份輸入、兩個不同輸出
原作：兩個物件、內容逐位元相同（B 線正控過的真讀數）
```

來源：`body normal map from=MaterialEditor slot=_NormalMap=cf_body_00_base_n bytes=…` 與 ME dump 的
`OKMETEX1 object=4 slot=0 material=cf_m_body property=normalmapformatcap bytes=3539051
2048x2048 crc=f7252ce2404e3272`。

> **而 12779916 ＝ B 線在原作側用另一支儀器量到的那張 4096²。
> 兩側、兩支不同的儀器、同一組分組。** 那不是「症狀對得上」，
> 是兩個獨立量測在同一個結構上交會。

### 缺陷

卡片給一份 payload 落進 `cf_m_body` 的兩個槽；**原作讓這兩張保持逐位元相同**，
而我們把它們送進兩套不同的 transform ——
`extract.rs:731` 的 `convert_runtime_normal_map_me_override`（預設退化成 `convert_runtime_normal_map`）
vs `push.rs` 的 `normal_map_stored_png_from` —— **兩個 transform、兩個 cache namespace**
⇒ **我們有兩張，原作只有一張。**

### 但「發火條件＝兩個輸入是同一份 payload」沒有被那張表分離出來

**名單裡的兩張反面卡，各自還帶著另一個會壓低症狀的因子：**

```
c03：_Is_NormalMapForMatCap = 1    ← 權重只有一半（外插倍率減半）
c10：_MatCap               = 0.4   ← matcap 本身只有 40% 強度
```

⇒ **兩張無斑塊的卡與那五張，同時差三件事**：payload 不同、**而且**各自權重／強度被壓低
⇒ **這張表分不開「payload 相同」與「權重／強度夠大」。**
名單裡**沒有**能分離的對照（兩槽不同 payload ＋ 權重 2 ＋ `_MatCap` 1）
⇒ **7/7 只是分組一致，不是成因被分離。**

**而直接後果更要緊**：matcap 槽上 **c03／c10 收到的也是 3539051、也走同一支
`normal_map_stored_png_from`** ⇒ **那支 transform 若是錯的，c03／c10 的 matcap 法線也是錯的**，
只是被權重 1／強度 0.4 壓到看不見。

> **所以缺陷的正確陳述不是「我們破壞了相同」，而是
> 「我們兩支 transform 裡有一支偏離了原作」，而 payload 相同只是讓它變得看得見。**

「破壞相同」聽起來自洽，但它會讓人以為 c03／c10 沒被碰到 —— **它們被碰到了。**

### 因此要改兩條已登記的預測（比成因本身更容易出事）

- **保留**：沒有 `normalmapformatcap` 覆寫的 **c06／c07／c08 必須逐位元不變**。
- **改掉**：**「c03／c10 不變」不可登記** —— 它們的 matcap 槽也走那支 transform
  ⇒ 修法應該會改到它們的像素（幅度小）。
- **撤回**協調者之前那句「c10 變壞是警訊」：新機制下 c10 本來就會被改到，
  **它變化不是警訊；它「完全不變」反而才是警訊**（那表示修法沒碰到 matcap 槽這條路）。

**這三條要先寫進報告再動刀**，否則落刀後「c03／c10 像素變了」會被當成回歸，
而它其實是修法生效的證據。

### 剩下那一問要問得比「恆等嗎」更準

從反編譯源碼已知**原作那一對的內容**：matcap 槽永不轉（不在白名單）⇒ 原作的 matcap 法線就是 **raw**；
而兩張逐位元相同 ⇒ **原作的 `_NormalMap` 也等於 raw**（ME 的 `_convertedNormalMap` 以**來源 Texture
物件**為鍵、兩個槽拿到同一個來源，`MaterialEditorPluginBase.cs:208`）。

**所以判准是三分的：**
1. 我們的 **matcap ≠ raw、`_NormalMap` ＝ raw** ⇒ 錯的是 matcap 那支（即最早那條白名單缺陷）
   ⇒ 修法：matcap 槽原樣存，**不要**反過來改 `_NormalMap`。
2. **`_NormalMap` ≠ raw、matcap ＝ raw** ⇒ 錯的是 `extract.rs:731` 那條臂。
3. **兩支都 ≠ raw**（且彼此不同）⇒ 兩支都要改，而且原作「兩張相同」就意味著 ME 的轉換在這張圖上恆等。

**另一種結果也登記**：若 ME 的轉換對這張圖**不是恆等**，那「原作兩張逐位元相同」又沒有解釋
⇒ **(新)（ME 沒碰 `_NormalMap`）活回來**，而「原作側三張都是 RenderTexture」那個讀數要重新解釋
⇒ **那樣就不是定範圍，是重開一格。**

### A 線認的兩個錯，第二個是新的儀器形狀

1. **第一版表格拿錯物件**：用「log 裡第一條 `_NormalMapForMatCap`」當身體的，實際那是**頭髮**的
   （payload 46732 bytes，差 75 倍）。它自己標成「典型的『範圍是猜的』」——
   篩的是「符合字樣的第一行」，不是「同一個 part 的那一對」。
2. **而它能拿錯，是因為 `push.rs:415` 的 log 不印槽名、`push.rs:525` 那個 matcap 落點一行都沒有**
   ⇒ **「同一份 payload 有沒有被當成兩樣東西處理」在原本的 log 上根本不可問，而 log 看起來是滿的。**
   「儀器只裝了一半」的第三個變體：**裝了、也在跑，但沒印出辨識欄位。**

兩條都補了（身體落點印走了哪一支臂＋輸出 hash；matcap 落點印槽名＋輸出 hash）。

**`me_override && raw` 那句也撤回**：實際走的是第三支臂，`raw` 在那個 scope 裡不是 `normal_raw()`
—— 沒查就先講，作廢，真正的臂由 log 印出來。**那正是「一個名字的切法本身就是一個未經量測的假設」。**

### `source_srgb` 的封閉算術，糾正了協調者的講法

```
normal_source_srgb(src, me_override, matcap, raw, mode) = src && (!raw || (me_override && arm))
預設 me_normal_srgb()=Off ⇒ arm=false；normal_raw()=true ⇒ !raw=false
⇒ src && false = false        （恆為 false，對每一個落點都一樣）
```

⇒ **那條封閉條件不是靠「兩個落點 srgb 不同」成立的，是靠「兩段輸出位元組不同」。**
協調者上一封的講法不準，以這個算術為準。

而「Rust 側根本沒有 texture 物件，只有按槽分開的 PNG 位元組
（`mesh.normal_map_png` 與 `mesh.shader_extra_textures[slot]` 是兩個欄位、兩段 Vec）」
⇒ 協調者那條「共用一個 texture」在這側**不可能發生**，關掉。

### 次序

1. **哪一支偏離 raw**（三分判准已登記；若轉換不恆等則是重開一格，不是定範圍）。
2. 兩筆純 log 的改動驗證齊全就提交。
3. **第一刀等 (1)，而落刀前先把那三條預測寫進報告。**
4. 原作那兩張法線的來源 bundle／mod ＋ 我們有沒有忽略它的 override（含 format）——
   解析度 1024²／4096² 那一條還掛著。

## 一之五十五　閉合到一行程式：matcap 落點多做一次無條件的 linear→sRGB

### 被自己否掉的 flip 預測，才是找到那一行的那一步

A 線登記：`OK_ME_BODY_NORMAL_NOFLIP` 把 flip 對齊後，兩個落點會逐位元相同。

```
card  arm                                     NM (noflip=1)      ForMatCap
c01   me_override+noflip: rows(false,false)   fa17bf46d3b26afb   671567538c2eaa41   仍不同
c05   同上                                     fa17bf46d3b26afb   671567538c2eaa41   仍不同
c11   同上                                     fa17bf46d3b26afb   671567538c2eaa41   仍不同
```

**開關確實到得了那條路徑**（臂名換了、hash 從 `f7b9f3e3…` 變成 `fa17bf46…`）⇒ **「仍不同」是量到的。**
**有活性證明的否證才算否證**，而正是否掉它，第二個差別才浮出來 —— **flip 從來不是唯一的差別。**

### 那一行

```
normal_map_stored_png_from（matcap 落點，clothes_texture.rs:661-678）
    if x_from_red { pixel[3] = if source_srgb { srgb_to_linear_u8(pixel[0]) } else { pixel[0] }; }
    pixel[0] = 255;
    if source_srgb { for c in 1..3 { pixel[c] = srgb_to_linear_u8(pixel[c]); } }
    for c in 0..3 { pixel[c] = linear_to_srgb_u8(pixel[c]); }      // ← 只有這裡有

convert_runtime_normal_map_rows_effective（身體 _NormalMap，:692-710）
    同樣三行，沒有第四行
```

那一行是**無條件**的，`source_srgb` 關著也照跑 ⇒ 它和一路在量的
`source_srgb`／`normal_raw`／白名單**完全無關**，**沒有任何現有開關擋得住它** ——
這解釋了為什麼 `normal_source_srgb` 恆為 false 的算術明明成立、兩個落點卻還是不同。

`pixel[0]` 已被釘成 255 ⇒ 實際被 gamma 編碼的是 **G 與 B ＝ 法線的 y 與 z**，
而 `KKUTSProgram.inl:589-604` 正是從 **alpha 與 green** 解包（`mad(r7.wy,2,-1)`）
⇒ **y 被 gamma 彎掉** ⇒ 擾動往錯誤且與位置相關的方向傾斜。

### 它同時解釋了之前兩件對不上的事（兩條候選正式排除，並說得出當初為何驗不出結果）

- **第一刀（對齊白名單）本來就打不中這個成因**：白名單管 ME 的 `ConvertNormalMap`，
  病灶在**輸出編碼**那一層。
- **`matcap` 那個 reach 模式當初「只傷 matcap」卻驗不出好結果**：它動的是**輸入側**的
  `source_srgb`，而病灶在輸出側那一行 —— **動錯了一層。**

### 但協調者攔住那一刀：比的是 stored bytes，著色器看到的是 stored bytes ＋ sRGB 旗標

**兩邊的數據早就在手上，只是沒被放在一起：**
- B 線量到我們這側：**`_NormalMap` 非 sRGB（線性）、`_NormalMapForMatCap` 是 sRGB**
  （Texture2D_37 / Texture2D_28）。
- A 線早先指出：`mark_native_runtime_normal_texture` 把 `srgb` **硬寫 1**。

⇒ **那一行 `linear_to_srgb_u8` 很可能和「這張貼圖標成 sRGB」配成一對** ——
存時 encode、UE 取樣時 decode，**兩者相消**；而身體落點不 encode、旗標也是線性，**也自相一致**。

> **兩張 stored bytes 不同的貼圖，配上不同的 sRGB 旗標，可能送給著色器完全一樣的值。**
> 這正是「資產裡寫著什麼不等於執行時用什麼」。

**而這直接決定那一刀會不會把事情弄得更糟**：
**把 encode 拿掉卻留著 `srgb=1`，UE 就會對一份從來沒被 gamma 編碼的資料做 de-gamma
⇒ matcap 法線會比現在更錯。那一刀必須成對改（encode ＋ 旗標）。**

**所以先算 `sampled = decode(stored, srgb_flag)`，兩邊都算再比。三種結果登記：**
1. **值相同**（8-bit 四捨五入內）⇒ **那一行不是成因**，encode 與旗標是自洽的一對
   ⇒ **不要落刀**，成因回頭再找（候選：flip 那個差別本身、或 8-bit 往返的精度）。
2. **值不同** ⇒ **確定的缺陷**，修法**成對**：(encode + srgb) 或 (不 encode + linear)，兩個落點選同一種。
   **反面測試要把旗標也讀回來**，不能只看 PNG 位元組。
3. **名義相同但量到 8-bit 往返誤差** ⇒ **精度缺陷**，修法是 matcap 槽直接存線性＋線性旗標，
   **預期改善幅度很小** —— 先登記，否則「只好了一點」會被讀成修法失敗。

第 1 種結果也有用：它把「兩條路差兩件事」收斂成「只差 flip」，而 flip 已經有開關。

### 閉合驗證改成 Rust 測試，不做 dump 開關

A 線原本要做一個 dump 開關把兩張法線寫出來比。**不需要**：兩支函式都在 `ok-extract` 裡
⇒ **寫單元測試，拿那份 payload 分別跑兩支、斷言關係**。更便宜（不跑遊戲、不寫檔、不拿 slot），
**而且變成常駐守門**（dump 人工比一次是一次性的）。
**斷言的是「送到著色器的值」相等，不是 stored bytes 相等** —— 守門守後者，成對修法之後會立刻誤報。

「不在驗證中途改樹」—— 對。

### 範圍那兩問

1. **只改 matcap 槽，還是所有走 `normal_map_stored_png_from` 的槽**（衣服／配件的
   `_NormalMapDetail`／`_NormalMapa`）？**等上面那一格。** encode 與旗標若是自洽的一對，
   **其他槽也自洽，碰它們只會弄壞**；若不是一對，**其他槽同樣壞，只改 matcap 就是修一半**。
   **「最窄」在這裡不是預設答案** —— 窄到只改一個槽，會把一個系統性的不一致改成一個特例。
2. **基礎庫 refresh**：另案提案、不跟修法同一刀，範圍由協調者定。

### 一份報告裡不能有兩個互相矛盾的反面判准

A 線的 §5 已照協調者的更正寫「c03／c10 **會**變，不能登記成不變」，
但 §3 第 4 點還寫著「沒有『相同』可破壞 ⇒ 無斑塊」。**要改成**：
> **缺陷同樣碰到 c03／c10 的 matcap 落點，只是被權重 1／`_MatCap` 0.4 壓到看不見。**

兩種措辭並存，下一個讀的人會按 §3 判 c03／c10 該不變，**然後把修法生效判成回歸**。

## 一之五十六　F 樹的盤點與部分 cherry-pick；每條讀數都要寫樹名

### 盤點：不用重做，而且承重點講得出來

方法：掃兩棵樹全部 CardReader 日誌、按 `ok-extract` 那一行分開法、**每段都核過不是抽樣**。
F 樹開 KK 卡共 7 段（00:03–00:13、00:15–00:24、01:07–01:09、01:16–01:28、01:43–01:45、
今天 09:59 與 10:09），用途都是「當時就是要記錄錯的路線」（發現 `c80da88dc` 那個缺陷的證據、
改前對照）或只驗證工具 ⇒ **沒有一條比對結論只靠它們撐著。**

**承重點**：**01:49 之後所有 KK 卡開卡都在 E 樹、走 installation** ⇒ 斑塊、matcap、法線、Rotate
的比對全在這之後，**有效**。
**排除且沒有連坐**：毛球、`hide_hair`、襪子、CrowdAPNG、KKSArms（不是 KK 卡）；
KKShot*、KKTexInfo*、KKMatcap*（原作探針，不是讀卡器）。

**B 線自己標出的弱點 ⇒ 變成往後的規矩**：07 號「離地 8.5 cm」的改後讀數**原條目沒寫樹名**，
只能按時間與現象推到 E 01:49 那一段。**推得合理，但那是推論不是讀數，而它標明了。**
> **往後每一條讀數的條目都要寫樹名（E／F／C），以及開卡走的是基礎庫還是 installation。**
> 成本接近零，消掉的正是這種「只能靠時間推」的情形。舊條目不回頭補。

### 部分 cherry-pick：批准，只取三個程式檔

`git fetch E:/OpenKoikatsu master` → `git cherry-pick -n c80da88dc`：
三個程式檔（`card.rs`、`oklib.rs`、`oklib_convert.rs`）**乾淨套上**；衝突只在文件
（`Docs/ERROR_LOG.md` 內容衝突；`Docs/KK_CARD_COMPAT_PLAN_20261203.md` 在 F 樹已刪除、E 樹卻改了它）。
B 線照條件停下並還原，**沒有即興改**。

**裁決：只取那三個程式檔，文件兩處不帶過來，F 樹的 ERROR_LOG 另寫一條引用 `c80da88dc`。**
- 那份計畫文件住在 E 樹、F 樹是故意刪的 ⇒ **把它復活回 F 樹是倒退，不是解決衝突。**
- `ERROR_LOG` 本來就各樹記自己的事，**沒有必須一致的理由**。
- **兩棵樹以後會永遠差那兩個文件 —— 那是預期的，寫下來就不會被當成新的不同步**；
  真正整合 C／E／F 時這裡是一個已知的衝突點。

**「是否自足」不必等 A 線回答**：三個程式檔乾淨套上只證明**文字上**自足，
**語意上自足由建置來證** —— 若它用到 E 樹別的 commit 才有的函式，**兩個 UE 目標就會編不過**。
**建置就是那個測試**；編不過就停下報告，不要自己補缺的東西。

**驗收**：正面 —— F 樹開 KK 卡的日誌變成 `Koikatsu 1 card from the installation at …`、body 是 KKUTS；
反面（不能省）—— **OK 卡與 KKS 卡仍然從基礎庫開**。

## 一之五十七　街區：#32 的成因與那個沒做的反面；判斷讀不到性格

### C 組更正協調者：那個判斷與角色無關

`JudgeNudgeLeave`（`Scene.cpp`）的請求只有一則 user 訊息 ＝ 提示＋她那一句，
**沒有人設、沒有角色資料** ⇒ **換角色只會換句子** ⇒ 協調者那句「只驗了貞德一個角色」**撤回**。
範圍照實寫：**15 句、兩輪、繁簡兩種措辭。**

**而這件事本身是一條邊界，要登記**：那個判斷**讀不到她的性格** ——
同一句話出自害羞的人與爽快的人，意思可能不同，而它分不出來。今天不是缺陷
（判「有沒有明言現在離開」不需要性格），**但以後若有人報「某個角色的離開判得不對」，
第一個要查的就是這裡，而且讓它讀得到性格是改設計、不是修 bug。**

### #32：成因精確，但不收案 —— 缺的正是登記過的那個反面

**成因**：【如果他現在約你】那張表的表頭是「照這個答覆」，**只管她怎麼回答**；
陌生人表寫「喝飲料、坐著聊：不會答應（跟他還不熟）」，**卻沒管她自己開口約他**。
三月七（陌生人 11）的開場「要不先坐著喝杯東西等我？」正落在這個缺口上。
⇒ **比原本那句假說精確得多**：不是「沒帶階段」，是「表頭只約束回答、不約束她主動」。

**修法**：表頭補一句 —— 寫著不會答應的那幾項，她自己也不主動約他做、不叫他陪她或等她去做；
**只限表上寫「不會答應」的項目**，朋友、戀人不受影響。簡中、繁中、英文三份都改。

**驗證（conq1204fix32a，陌生人秋無際）**：活性證明有（三輪的 prompt 都帶新表頭、整段核對）；
三句都沒約他。**沒量改前比例、樣本只有 3 句。**

**不收案，缺的是登記過的反面**：
> **熟識／好感高之後，她仍然會主動邀約、語氣親近。**

修法說明寫著「朋友、戀人不受影響」—— **那是關於機制的陳述，不是量到的。**
加限制最容易出的事就是把她修成每個人都冷淡，**而那個壞法不會報錯、只會讓整個遊戲變鈍**，
比 #32 本身更傷。要補：**同一個角色、同一個場景，只換關係階段**（朋友、戀人各一），
各印一次 prompt 與她的回覆。

「沒量改前比例」照實留在報告裡，不用補 —— **成因已經指到那一行表頭，比例不增加信息。**

### 順帶那一筆的處理方式對

沉默提醒的提示裡「想動身就再問他一次走不走」，對陌生人等於鼓勵她約他 ——
**C 組沒改它**（理由：它管的是「她之前已提議的事」），並記成下一個嫌疑。
**對：沒有證據不要順手多改一處**，否則下次若還出問題，分不出是哪一處的功勞或哪一處的鍋。

### 次序：不滾動的 log 先，而且和 #32 的反面測試同一趟

#30 卡在「她說那句時的 prompt 已被滾掉」（`trace.jsonl` 只留 66 筆）
⇒ **不是不知道怎麼修，是證據被滾掉了**，而**滾掉之後「查不到成因」和「沒有成因」長得一模一樣。**

1. **每一輪 AI 請求的 prompt ＋ 判決按 tag 落到不滾動的檔案**（沙盒 `Saved/` 下、與那趟其他 log
   同生命週期）。不改 `trace` 的格式或上限，**另寫一份、按 run 分檔**。
   **反面測試：刻意跑超過 66 輪，確認第 1 輪還在** —— 沒跑過 66 輪就等於沒測到它要解決的那件事。
2. **同一趟順手做 #32 的反面測試** —— 一趟遊戲做兩件，省一次啟動與一個 slot。
3. **然後 #30**：看她說「圖書館」那一刻的 prompt 裡有沒有圖書館。
   有 ⇒ 行程換過；沒有 ⇒ 模型自己編（另一類修法）。**兩種結果先登記，不要查到一半才決定它算哪一類。**

#26 那個「還在這裡沒過去」改成「還沒到那裡」的措辭**還沒進遊戲驗** ——
下次在街區裡時順手在一個逾時的行程段裡走向目的地、把那句印出來，不為它單獨排一趟。

## 一之五十八　混淆因子量完了：H2 不是對手機制，是可見度門檻

### 協調者的細節更正：各差兩件，而且兩張分別在不同的軸上滿值

```
card  斑塊    NM_in       MC_in      same?  weight      _MatCap
c01   有      3539051     3539051    SAME   2           1
c02   有      3539051     3539051    SAME   2           1
c04   有      3539051     3539051    SAME   2           1
c05   有      3539051     3539051    SAME   2           1
c11   有      3539051     3539051    SAME   2           1
c03   無      12779916    3539051    diff   1           1      ← _MatCap 是滿的
c10   無      12779916    3539051    diff   2           0.4    ← weight 是滿的
c09   ?       3020515     541105     diff   1.2         1
c06   無覆寫  492396      (無)       -      absent⇒0    absent
c07   無覆寫  575685      (無)       -      absent⇒0    absent
c08   無覆寫  575685      (無)       -      absent⇒0    absent
c12   ?       3020515     (無)       -      absent⇒0    absent
```

協調者寫的「同時差三件」**不準** —— 是**各差兩件**。以這張表為準。

### 單因子都死了，而合取式和 H1 分不開

- 「weight 不夠大」單獨解釋不了：**c10 的 weight 是 2，照樣沒斑塊。**
- 「`_MatCap` 強度不夠」單獨解釋不了：**c03 的 `_MatCap` 是 1，照樣沒斑塊。**

```
H2 ＝（weight ≥ 2 且 _MatCap = 1）
  c03  weight 1    ⇒ H2 假 ⇒ 無斑塊 ✓
  c10  _MatCap 0.4 ⇒ H2 假 ⇒ 無斑塊 ✓
  五張 weight 2 且 _MatCap 1 ⇒ H2 真 ⇒ 有斑塊 ✓
7/7，零例外，完全不提 payload，和 H1 分不開
```

> **兩張反面卡恰好各破壞合取式的一個合項** —— 這就是它看起來零例外的原因。

能分開的那一格是「payload 不同 ＋ weight 2 ＋ `_MatCap` 1」：H1 預測無斑塊、H2 預測**有**斑塊。
**12 張裡沒有這一格**（c09 weight 1.2 ⇒ 兩個假設都預測無斑塊；c06/c07/c08/c12 連落點都沒有）。

### 但 H2 不是對手機制，它是可見度門檻 ⇒ H1 的「發火條件」整個撤掉

H1 講「**我們和原作差在哪**」，H2 講「**差多少才看得見**」—— **兩個不同的問題。**
而 c03／c10 的 matcap 槽收到的也是 3539051、**也走同一支 transform**（上表 MC_in 那一欄）
⇒ 拼起來的模型比 H1 更簡單：

> **缺陷**：matcap 落點多一次 gamma 往返，身體落點沒有，原作兩個都沒有。
> **範圍**：每一張 matcap 落點被綁的卡都被它傷到（c01/c02/c03/c04/c05/c09/c10/c11）。
> **可見度**：∝ weight × `_MatCap` —— 這正是 H2。
> **「payload 相同」從來不是發火條件**，它只是讓「我們兩條路的輸出不同」變得**可讀**
> —— 那是**發現**它的途徑，不是它**發生**的條件。

⇒ **連「只在相同時才壞」也不必主張。** A 線已撤回「我們破壞了相同」，這一步再往下一格。

### 所以不要去湊那個缺的格子

兩個假設對**那一刀怎麼落**、對**預測什麼**都給出同一個答案
（拿掉那次 gamma 往返、成對改；c06/c07/c08/c12 逐位元不變，其餘會變、五張看得見）
⇒ **一個兩種結果都不改變決策的量測，不值得花成本。** 不為它湊卡或造卡。

**而由這個模型導出了一個真有分辨力的守門**：
> **修好之後，各卡的像素變化量應該隨 `weight × _MatCap` 排序**（五張最大、c09 中間、c03／c10 最小）。

**身分要講明**：這是**從機制導出的預測**，不是從數據擬合的劑量關係（12-02 那條擬合的已撤回）
⇒ **只能在落刀之後用來驗，不能現在拿來當證據。**

### 反面卡的登記改成更具體的（A 線量到哪幾張真的碰不到）

- **只有 c06／c07／c08／c12 可以登記「逐位元不變」** —— 它們**連 matcap 落點都沒被綁**
  （weight absent ⇒ 宣告預設 0，沒有 `_NormalMapForMatCap` 的 log）⇒ 那支 transform 根本沒被叫到。
  **比協調者原本寫的「沒有覆寫的三張」更準，採納。**
- **c03／c10 不可登記為不變**，「完全不變」是修法沒生效的警訊。
- **c09 單獨講**（weight 1.2、`_MatCap` 1、payload 不同）：它會變；
  **請 B 線判它有沒有斑塊，只為了那條「變化量隨 weight × `_MatCap` 排序」的守門，不為 H1／H2。**

### 那一刀仍然卡在 sRGB 這一問（A 線 §5 那句是關於 stored bytes 的）

協調者攤開的算術（待驗成讀數）：
```
原作兩個落點：content = raw（未編碼）、flag = sRGB   ⇒ 收到 srgb_to_linear(raw)
我們 body：   content = raw、        flag = linear ⇒ 收到 raw
我們 matcap： content = l2s(raw)、   flag = sRGB   ⇒ 收到 ≈ raw（8-bit 往返後）
```
- **(甲)** 我們兩個落點收到的值≈相等，差別只剩 8-bit 量化誤差 ⇒ **精度缺陷，修好後幅度「小」**
  —— **落刀前一定要登記**，否則「只好了一點」會被讀成失敗。
- **(乙)** 我們兩個落點**都**和原作差一個 de-gamma，**而那是全局的、每張卡都差**
  ⇒ 不可能是斑塊的成因，**但可能是一筆影響所有卡身體打光的獨立缺陷 ⇒ 另立一筆。**
- **(丙)** 拿掉 gamma 卻留著 `srgb=1` ⇒ 反而和原作一致、**卻和我們的 body 落點不一致**
  ⇒ **必須成對改**；協調者定**對齊我們自己的 body 落點**（matcap 改成 raw ＋ linear flag），
  **不要在這一刀裡對齊原作**。

### 恆等那一半已由程式答掉，剩一個可驗的預測

ME 的 `normal_convert` 是 **R→1、G/B/A 原樣**（`clothes_texture.rs:481` 記著它的 PS 4.0：
`(1, sample.g, sample.b, sample.a)`）。而我們身體那條路對**這份** payload 實際只做 `pixel[0]=255`
（`source_srgb` 恆 false；`x_from_red` 因 ME dump 的 `a00=0`、alpha 非全 255 而為 false）
⇒ **我們的身體落點做的正好就是 ME 的 `normal_convert`**，**多出來的只有 matcap 那一行 gamma**。

**登記的預測**：`cf_body_00_base_n`（3539051 bytes）解碼後 **R 全為 255**
⇒ ME 的 R→1 對它是恆等 ⇒ 原作兩張自然相同。
**不成立** ⇒ 原作那兩張的相同要另找解釋，但「我們兩條路不同」仍然成立。

### 前提 (b)：結論站得住，但承重點要換，而且有一個缺口

A 線砍掉 `_MainTex` 那一行是對的：**KK 裡遊戲自己就會做 RenderTexture**
（`CustomTextureCreate.cs:39` `new RenderTexture(...)`、`:186` `Graphics.Blit(...)`，
而 `CustomTextureControl.cs:52` 只喂 **`_MainTex`**；`ChaControl:9107` 還有 `_ColorMask`）
⇒ **B 線那張表不能整張讀成「ME 供了三個」**，和協調者裁掉「我們這側是 Texture2D」那一半同理。

**但承重點不是那 110 個 `new RenderTexture(` 點位**（看過前 20 名、其餘 characterize 成
後處理／相機／VR —— 那是部分掃描推出全稱命題）。**真正承重且在正確的軸上完整的是**：
> 全 decomp 裡用字面名設 `_NormalMap` 的只有 `TongueCtrl.cs:165/172`（舌頭），
> **沒有任何東西用字面名設 `_NormalMapForMatCap`。**

只要沒有別的東西寫那兩個 property，裡面裝的就只能是 ME 放的 —— **與「誰會 new RenderTexture」無關**
⇒ 把結論掛在 property 名那條軸上，**110 個點位降為旁證，不必看完剩下 90 個**。

**缺口**：A 線說的是「**用字面名**設」。若有 `ChaShader._NormalMap` 這樣的 id 常數
（`_MainTex` 就是這麼用的：`ChaShader._MainTex`），**字面名搜索抓不到**
⇒ 要補查 `ChaShader`（或同類）裡有沒有那兩個 property 的常數／別名，有就連那個符號一起搜。
**問錯名字的「沒有」和真的沒有分不開**，而 A 線剛好引用了 `ChaShader._MainTex` 來證明另一件事。

### `c80da88dc` 自足，而且不必重建 `base_v1`

程式自足（自帶全部新符號，只引用既有的 `ensure_library`）；
`card_is_foreign_to_library` 的 `None => card == "kk"` 已處理「庫裡沒有 game 標記」，
既有的庫全是 KKS ⇒ 行為就是要的那個。**衝突只有兩個 `.md`** —— 與 B 線那邊的裁決一致。

### FAILED 的歸屬未建立，那一句要降級

A 線的依據是「同一棵樹兩輪，一輪綠一輪紅，單獨跑也通過 ⇒ 非決定性」。
**非決定性只證明它時好時壞，不證明歸屬** —— **一個改動可以引入一個 flake，
而引入的 flake 看起來就是非決定性。**

決定性的那一次：把改動 `git stash`、在**乾淨的 HEAD** 上跑同一個全量。
在那之前報告裡只能寫 **「非決定性；歸屬未建立」**，不能寫「不是這一刀造成的」。
（`e42e7157f` 已提交就不改歷史，在報告裡更正那一句。）

**而 A 線自己記的那條待辦收進規矩**：
> **一個時好時壞的守門不帶資訊，它也會在真的壞掉時放行。**

那個 flaky 測試要**另立一筆修掉**（`Arc::ptr_eq` 對一個帶快取的全域狀態做身分斷言，並行下本來就脆），
**不要讓它繼續以「非決定性」的名義留在驗證行裡** —— 那等於每次提交都帶一個會說謊的守門。

### 又一個說謊通道：包裝指令的結束碼

> **一個串了好幾步的包裝指令，它的結束碼是最後一步的，不是最糟那一步的。**

`cargo test` FAILED 之後照樣跑完 UE，整個工作回報 **exit 0**、通知寫「completed (exit code 0)」。
**憑據必須是每一步自己印出來的那一行**（`test result:`、`GAME_EXIT=`、`EDITOR_EXIT=`）。
A 線是去讀了輸出全文才看到的。

### 次序

1. **stash ＋ 乾淨 HEAD 跑全量**（FAILED 的歸屬）。
2. `ChaShader` 常數那個缺口。
3. **那張算術表驗成讀數**（實際 flag ＋ `decode(stored, flag)` 代表像素）。
4. `cf_body_00_base_n` 的 R 通道統計。
5. **第一刀：成對改、對齊 body 落點、預期幅度「小」**；落後量「變化量隨 weight × `_MatCap` 排序」。
6. (乙) 全局 de-gamma 另立；flaky 測試另立。
7. override 那一刀（含 `.ok_cache.sqlite` 鍵）、KK 側曝光筆數 ＋ **format**。

## 一之五十九　更正：gamma 那條排除，而 flip 從來沒有被測過（協調者也錯了一半）

### 協調者要先認自己那一半

一之四十九與一之五十五裡，協調者把 A 線那句「對齊 flip 後兩邊仍不同 ⇒ flip 不是唯一差別
⇒ 否掉 flip 預測」寫成「**被自己否掉的 flip 預測，才是找到那一行的那一步**」，
並據此把 flip 當成已排除。

> **那是拿一個關於「位元組」的量測，接受了一個關於「著色器看到的值」的否證** ——
> 正是協調者同一天在警告 A 線的那件事。**那幾句以本節為準。**

而 A 線撤回它尤其該記：那個結論**對它有利**（讓它前一輪的發現看起來是決定性的一步），
而且**協調者已經採納**。**一個對自己有利、而且協調者已經採納的結論，是最難自己撤的那一種。**

### 三分判准落在結果 1／3：encode ＋ 旗標是自洽的一對，排除

**欄位 A 線查錯過並更正**：`runtime_textures` 是 `[filter, wrap_u, wrap_v, srgb, mip_count]`
（`unity.rs:5664`），**srgb 是 index 3** ⇒ `mark_native_runtime_normal_texture` 的
`[1, wrap, wrap, 1, 1]` **確實把 srgb 設成 1**；而 `extract.rs` 身體那條路**全檔沒有叫它**
⇒ 身體維持線性。**這正好對上 B 線量到的「`_NormalMap` 非 sRGB、ForMatCap sRGB」—— 兩側交會。**

```
matcap 落點： stored = srgb_encode(payload), flag = sRGB   ⇒ 取樣時 de-gamma ⇒ 得回 payload
身體落點：    stored = payload,              flag = linear ⇒ 取樣 ⇒ payload
往返誤差（全 256 個 byte 值）：worst 1.023/255（byte=217）、mean 0.3514/255
```

⇒ **≤1/255，不可能造成硬邊斑塊** ⇒ **排除，而且連成對改都不必。**
「gamma 彎掉法線的 y／z」那句作廢（A 線自己作廢的）。

**附帶結論**：那一刀不但不該落，**落了還會白花一次往返** ——
這是「最窄的一刀」在證據改變後變成「不該有的一刀」的例子。

### flip 翻成唯一活著的候選，而且有家規論證

```
push.rs:529        } else if is_override { data } else { flip_png_v(&data) };
head_body.rs:278   } else if !replaced   { flip_png_v(&png) } else { png };
⇒ 家規：bundle 來的翻行，ME 覆寫來的不翻

matcap：flip_rows = !is_override ⇒ 覆寫 ⇒ 不翻   ✓ 遵守
身體：  convert_runtime_normal_map_rows(png, source_srgb, true)（clothes_texture.rs:485-490）
        ⇒ flip 硬寫 true、完全不看是不是 ME 覆寫   ✗ 違反
```

**`OK_ME_BODY_NORMAL_NOFLIP` 的存在本身是旁證：有人已經懷疑過同一件事。**

**而 A 線不選邊也對**：若身體法線真的上下翻錯，c01–c06／c09–c12 的身體打光全錯，
那不會只是斑塊、而是全身明暗不對，**那麼大的錯不太可能一直沒人發現**。
兩個論證都講得通 ⇒ **推論到此為止、要量。**

**協調者補一句讓那個反向論證可測**：它其實是一個**B 臂可以直接回答**的預言 ——
**c06 畫面大變 ⇒「那麼大的錯早該被看到」那條論證就是錯的**（答案是確實一直錯著，
只是沒人盯過身體法線的上下）。

## 一之六十　三個臂的零程式改動實驗（派給 B 線），以及協調者補的那一側控制

`OK_ME_BODY_NORMAL_NOFLIP=1` 是 `ok-extract` 讀的環境變數，而 ok-extract 靜態連進 UE
⇒ **讀卡器帶著它啟動就生效，不必改程式、不必重建。**

| 臂 | 卡 | 兩種結果各代表什麼 |
|---|---|---|
| **A 正控** | c07／c08 | 走 `bundle` 臂，開關對它們什麼都不做 ⇒ **必須逐位元不變**；變了 ⇒ 作用範圍比標示的大，**整個實驗作廢** |
| **B 判別（關鍵）** | c06（或 c12） | 只改身體 `_NormalMap`，**它沒有 matcap 落點** ⇒ 畫面**大變** ⇒ flip 確實錯著、影響身體打光；畫面**幾乎不變** ⇒ 這張法線對翻轉近乎不敏感 ⇒ **flip 也解釋不了斑塊，當場死掉** |
| **C 症狀** | c01／c02／c04／c05／c11 | 斑塊減輕／消失 ⇒ flip 是成因；不變 ⇒ 不是身體這一側 |

**先拍 A 和 B，B 的結果決定要不要拍 C。** B 臂是 A 線故意放進去的
「兩種結果都殺掉一條」的格子 —— 它把「flip 對身體打光的影響」和「斑塊」分開了。

### 協調者補的控制：A 臂只守住「作用過寬」

> **A 臂證明開關不在它不該作用的地方發火；它不證明開關在它該作用的地方真的發火了。**
> 而沒有後者，**「c06 幾乎不變」和「開關根本沒套上」長得一模一樣。**

⇒ 每個臂都要帶活性證明：**抓到 A 線新加的那一行臂名 log**（帶開關時要變成 noflip 那一支）。
**抓不到就不是「幾乎不變」，是「沒量到」，那一趟作廢。**

### 調度後果：這一趟要在 E 樹跑

那行臂名 log 在 A 線的 `e42e7157f` 裡、**F 樹沒有** ⇒ 沒有它就沒有活性證明
⇒ **在 E 樹的讀卡器上跑**，B 線先向 A 線要一個 20 分鐘的窗，
**A 線在窗內不建置**（跑它的讀卡器會鎖住 E 樹的 DLL，它的 editor 目標會 `LNK1104`）。

量測紀律：正交投影、只比 3D 視窗、原尺寸圖、同服裝同姿勢同場景同光照；
**噪聲底為這個矩形＋這個組態重量一次**；判有沒有變看 mean／mean_in／worst
（`changed_px` 只數 >80，只能當旁證）；**每個臂一張圖，丟掉的要寫明拍了幾張、丟了哪幾張**，
不要重拍到過守門為止；指令要讀回輸出，拍不到就輸出 `noshot`。

## 一之六十一　mip 那一條提上來，與 flip 並列（理由不依賴症狀）

A 線順手讀到：`mark_native_runtime_normal_texture` 把 **mip_count 寫成 1**（沒有 mipmap），
而原作那張 RT 是 **`useMipMap = true`**（`CustomTextureCreate.cs:40`）。

**三個不依賴症狀的理由：**
1. **它已經是一個確定的分歧**（我們的程式 ＋ 原作的反編譯，兩邊都讀到了），不是候選 ——
   只差「身體落點的 mip 是多少」來確認不對稱。
2. **它落在正確的那一個落點**：`extract.rs` 身體那條路不叫 `mark_native_runtime_normal_texture`
   ⇒ **只有 matcap 落點被寫成 mip 1** ⇒ 不對稱天然存在。
3. **可見度會隨 weight × `_MatCap` 放大** ⇒ 和 c03／c10 看不見、五張看得見一致，
   **不需要「payload 相同」這個條件。**

**而「沒有 mip 的法線會 aliasing，而 aliasing 是高頻、位置相依、硬邊的」是症狀形狀的論證**
—— **標成形狀論證，不當證據**（從症狀反推機制是這個專案最常犯的錯，而且同一天已踩過一次）。

**這一格的做法（便宜、不跑遊戲）**：讀出兩個落點實際寫進 `OkTextureSettings` 的
`mip_count` 與 `filter`。**判准先登記**：
- 兩個落點的 mip 都是 1 ⇒ 對稱，**不能解釋只傷 matcap**，降級為「與原作的一筆獨立分歧」。
- 只有 matcap 是 1、身體有 mip ⇒ **確定的不對稱分歧，升為與 flip 並列的首要候選。**

**不要為它改第一刀的順序，也不要和 flip 混在一刀裡** —— 兩個都改會分不出是哪一半。

## 一之六十二　Rust 測試的兩條斷言、預測定稿、以及 F 樹的部分 cherry-pick 收案

### 兩條斷言（寫成常駐測試，不做 dump 開關）

1. **斷言 `decode(stored, flag)` 兩邊相等** —— **會在 flip 上失敗、在 encode 上通過**，
   正好把該守的和不該守的分開。
2. **斷言「matcap 輸出 ＝ 身體輸出的垂直翻轉（還掉 srgb encode 之後）」** ——
   對得上 ⇒ 兩條路只差 flip、閉合；對不上 ⇒ 還有第三個差別，而測試指出在哪個通道。

**而「不要拿兩個 hash 相等當驗收判准」是 A 線自己擋掉的**：修完兩個落點仍不會逐位元相同
（body 多了 flip）⇒ 那個守門會立刻誤報。

### 三條預測定稿

- **只有 c06／c07／c08／c12 可登記「逐位元不變」**（連 matcap 落點都沒綁）。
- 五張的 matcap 法線改變、斑塊應明顯減輕或消失。
- **c03／c10／c09 也會變；「畫面不變」不算失敗，「逐位元不變」才是修法沒生效的警訊。**

### F 樹的部分 cherry-pick 收案

**驗收乾淨**：正面 c01 變成 `Koikatsu 1 card from the installation at F:/Koikatsu/Koikatsu1/Koikatu`、
body 是 `MID_M_KKUTS`；反面 KKS 卡 k03 仍走基礎庫、**OK 卡 C000 在 KK 與 KKS 兩種遊戲目錄下
都是 `OK card from OK data only`**（B 線多做了一組，比要求的更緊）。
建置當自足性測試也過（`cargo check` 兩組、`oklib::` 8 passed、兩個 UE 目標 Succeeded）。

**B 線中途那個錯要記成規矩**：
> `git checkout <commit> -- <檔>` 取的是**那個 commit 當時的整個檔案**，不是**那個 commit 的改動**。

`card.rs` 變成 +59 而不是 +39 就是這麼來的。**而抓到它的方式是把行數和原 commit 對一次**
—— 成本接近零，卻能分開「套了那一筆」與「套成了那個 commit 當時的整個檔」。
改用 `git diff c80da88dc^ c80da88dc -- <檔>` ＋ `git apply --index` 是對的做法，
**而且它看到行數不對就撤回、沒有將就。**

## 一之六十三　(乙) 從「另立」升級成第一流候選，而 (甲) 退出

### A 線補的那一步：原作的「content = raw」不是「未編碼」

```
ME 的來源 Texture2D：raw bytes，4-arg ctor linear 預設 false ⇒ 標成 sRGB ⇒ 取樣得 srgb_to_linear(raw)
Graphics.Blit 把那個線性值寫進 sRGB RT（new RenderTexture(w,h,0) 在 linear 專案裡是 sRGB）
  ⇒ 存成 l2s(srgb_to_linear(raw)) = raw
著色器讀那個 sRGB RT ⇒ 得 srgb_to_linear(raw)
```

> **「content = raw」是「decode 與 encode 剛好抵銷後的結果」，不是「未編碼」。**

**這一步講明之後 (乙) 才不會被「RT 不是 sRGB 嗎，那 content 怎麼會是 raw」打回來**，
而且它順帶解釋了 B 線 dump 出來的 RT 內容是 raw。協調者的 (乙) 站得住。

### 而 (乙) 不只是「另一筆缺陷」—— 它是第一流的 mottle 候選，三個理由

1. **量級最大**：中段 0.5 → 0.21。**桌上沒有第二條有這個量級**
   （gamma 那條 ≤1/255、flip 是行序、mip 是取樣）。
2. **它的可見度服從同一個 H2**：de-gamma 的誤差進 matcap 那一支會被 **×2 外插**放大
   ⇒ c06/c07/c08/c12 沒有 matcap 落點 ⇒ 無斑塊；c03 weight 1、c10 `_MatCap` 0.4 ⇒ 低於門檻；
   五張全幅 ⇒ 有斑塊。**7/7 也對得上，而且不需要「payload 相同」。**
3. **它同時作用在兩個落點**，所以它不會被「兩個落點有沒有分叉」那類量測看見 ——
   **這正是它一路被漏掉的原因。**

「那麼大的錯早該被看到」那條反向論證照樣適用（身體落點沒有 ×2 放大，所以身體打光的錯比較含蓄）
⇒ **和 flip 一樣：推論到此為止，要量。**

**量它的方式（小改動 ＋ 預設關的開關）**：matcap 落點**存 raw 而旗標設 sRGB**
⇒ 送給著色器的變成 `srgb_to_linear(raw)` ⇒ **與原作一致**。
斑塊減輕／消失 ⇒ (乙) 是成因；不變 ⇒ 不是成因（仍是一筆分歧，另記）。
**反面**：c06/c07/c08/c12 必須逐位元不變。

### 因此 (甲)／(丙)(1) 撤回，不要落

協調者原本定「matcap 改成 raw ＋ linear flag，對齊我們自己的 body 落點」。**撤回，兩個理由：**

1. **它買到的只有 ≤1/255**，而我們在找的是硬邊斑塊。
2. **更要緊：它對齊的可能是錯的目標。** 若 (乙) 成立，原作送給著色器的是 `srgb_to_linear(raw)`，
   而我們兩個落點送的都是 raw ⇒ 「對齊我們自己的 body 落點」是**把 matcap 對齊到一個
   本身也偏離原作的落點** ⇒ **那會讓它更難被後續的量測看見。**

> **「讓我們內部一致」和「和原作一致」是兩個不同的目標，而只有後者是結案條件。**

⇒ **第一刀的候選現在是三條並列：flip（B 線正在量）／(乙) de-gamma／mip，而 (甲) 退出。**
三條都不要混在同一刀裡。

### Rust 測試的斷言身分會變，先寫對

若 (乙) 成立，那個斷言的目標不是「兩邊相等」，而是**「兩邊都等於原作應送的 `srgb_to_linear(raw)`」**
⇒ **先把斷言寫成「等於原作應送的值」，不要寫成「兩邊相等」**，否則 (乙) 修好之後它會誤報。

## 一之六十四　A 線拒絕了協調者的指令，而那是對的

協調者要求 `git stash` 再在乾淨 HEAD 跑全量。**這棵是共用工作樹，stash 會把別的 session
未提交的 hunk 一起捲走。** A 線拒絕，改用 `git worktree add --detach` 在 `31d23bd56` 另開一棵，
**答的是同一個問題**，並**用自己的標記（`body normal map OUT arm=`）在那棵樹裡出現 0 次
來證明它確實不含自己的改動** —— 活性證明反過來用：**標記不存在才算乾淨。**

> **一個指令和一條硬安全規矩衝突時，正確的做法是拒絕、說明為什麼、並給出答同一個問題的另一條路**
> —— 不是照辦，也不是沉默地跳過。

更正寫進新 commit 的訊息（`8f9d280e9`）而不改 `e42e7157f` 的歷史 —— 對。
那個 flaky 測試與「包裝指令的結束碼」兩筆另立待辦，**不折進任何修法。**

## 一之六十五　`ChaShader` 缺口補完：常數存在但使用次數 0

```
ChaShader._NormalMap 存在（Shader.PropertyToID("_NormalMap")，整檔 160 個常數）
  ⇒ 原本那個「字面名」搜索確實會漏 SetTexture(ChaShader._NormalMap, …)
補搜：ChaShader._NormalMap 的使用次數 = 0
      ChaShader 裡沒有 _NormalMapForMatCap 這個常數
      符號 OR 字面名一起搜，對那兩個 property 的指派只有 TongueCtrl.cs:165/172（舌頭）
```

⇒ **沒有任何東西（字面名或符號）指派身體那兩個 property ⇒ 裡面裝的只能是 ME 放的。**
110 個 `new RenderTexture(` 點位降為旁證。
**「常數存在但使用次數 0」這個形狀要記住：缺口是真的，補完之後結論反而更強。**

## 一之六十六　街區：trace 根本沒有滾掉（協調者又一次把推論當讀數）

### 協調者的錯

C 組上一封寫「那兩輪的 prompt 已被滾掉」，**協調者沒有問它是怎麼知道的，就據此派了一整件工作**
（不滾動落檔），還在文件裡寫成「#30 和 #32 都不是不知道怎麼修，是證據被滾掉了」。

實際是：`store.rs:11/174` —— **超過 50 MB 才輪替**，而 r2play1204a 的 trace 只有 7.4 MB、66 筆，
**就是那個沙盒 05:06～05:31 的全部請求，時間連續**（#26 在 05:19、#30 在 05:25～05:28、
#32 在 05:30:48 第 65 筆）。C 組當初用來搜的字串也都沒搜到 —— 搜法有問題。

> **一個搜錯了的搜索，和「真的沒有了」長得一模一樣。**
> 這是協調者同一天第二次把推論當讀數接下來排工作（上一次是接受了一個量錯層的否證）。
> **往後一條回報說「查不到／沒有了」，先問依據，再決定要不要為它派工。**

**那件工作取消。** 真上限（50 MB 後只留一份 `.1`）是實在的但不阻礙任何事
⇒ 不蓋基礎設施；**替代**：一趟跑完且產出值得保留的證據時，把那份 trace 複製一份到那趟的輸出資料夾
（runner 裡一行，歸檔而非新的落檔路徑），下次動到那個 runner 時順手。

### #32 收案，而看見問題的是「拿到當下那一筆的完整輸入」

第 65 筆的完整 prompt 顯示，【如果他現在約你】每一項的理由是
**「你自己正在上班，22:00 才下班」**，不是「跟他還不熟」
⇒ 上一刀（`1fed79164`）加在表頭的規則，**對戀人上班時同樣成立**
⇒ **戀人說「等我下班」也會被禁掉** —— 正是協調者登記那個反面時擔心的方向，而它確實存在。

**兩件要分開記**：**反面測試的作用是守住它**（C 組後來兩個方向都量了）；
**看見它的是「讀到真正的輸入」**。**「不要從症狀反推，去讀真正的輸入」又贏了一次。**

**修法**：表頭還原到和 `1fed79164` 之前**逐字相同**（diff 只多一行），改成只在【當前狀態】
「關係：初識」後面加那句，依 `HerRelation.Stage` 判（`Scene.cpp`）。

**兩個方向都有讀數，而且只換一個變數**（同一個角色洛天依、同一處、相近時間，
只用 `/song set_relation` 換階段，prompt 都從 trace 整段核對）：
- 初識 4 輪都帶那句、4 句都沒約他。
- 戀人（好感 150）沒有那句，她主動「是來找我的吧？」「先陪我聊聊嘛」—— 親近，也會要他陪。
樣本 4＋3、沒量改前比例 ⇒ 照實留在報告裡，**成因已指到那一行表頭與那個階段條件，比例不增加信息。**

### 順帶那一筆：C 組答得比問的更乾淨

協調者問「是不是 #26 的同一條路」。C 組查了**全部 `.Place=` 寫入點、沒有一個是行程**，
而 #26 只改顯示（`Director.inl`）⇒ **不是同一條路**，「咖啡廳在家休息」是行程本身就這樣產生的。
**有掃描範圍、有非零的對照（寫入點確實存在但都不是行程）⇒ 這個「不是」是量到的。**

### #30 批准直接讀 trace，兩種結果先登記

第 65 筆前面就有 05:25～05:28 的現場 ⇒ **直接讀，不必重現。**
- **那一刻的 prompt 裡有圖書館** ⇒ **行程換過** ⇒ 修法在行程的產生／傳遞那一側。
- **沒有** ⇒ **模型自己編** ⇒ 另一類（約束它只能引用列出的地點，或給一份可引用的清單），
  **而這一類的反面同樣重要**：約束太緊會讓她不能提任何沒寫在行程裡的地方
  ⇒ 要有一個「她仍然可以表達沒列在行程裡的願望」的反面讀數。
- **兩筆都要貼出當下那一段 prompt 的原文**，不要只寫結論。
- 另外要看：**先說百貨、後說圖書館是在同一輪，還是跨輪？** 跨輪要看中間有沒有事件改了她的行程
  —— 那會把「自相矛盾」變成「她的計劃真的變了，只是沒說」，**兩種完全不同的缺陷。**

## 一之六十七　refresh 結案；而真正的快取鍵在另一個地方

### refresh：不需要，這件事結束

基礎庫 memo 的呼叫點**全部列出**（不是部分掃描）：**23 個呼叫點、18 個不同查詢** ——
`accessory_default_colors`、`base_bundle`、`clothes_blend_shape_defs`、`clothes_option_groups`、
`clothes_renderer_map`、`copy_body_material_targets`、`foreground_render_queues`、
`legacy_named_png`、`legacy_texture_payloads`、`prefab_node_names`、`quality_settings`、
`shader_bundle_has_dxbc`、`shader_declares_property`、`skeleton_for_mesh`、
`skeleton_for_mesh_memory`、`sprite_png`、`text_assets`、`text_assets_status`。

**其中含 `normal` 的：0 個。** 那個 payload 來自卡片的 ME 覆寫（`OKMETEX1`），transform 是開卡時算的、
庫不參與 ⇒ **不需要 `OKLIB_REFRESH`、不需要提案、不必備份 `base_v1`。結案。**

**這一格的價值在於：一個很可能把整件事消掉的問題，排在提案之前。**

### 但真正的快取鍵是 `SESSION_CACHE_REVISION`，而協調者點名錯了地方

```
oklib.rs:1619   SESSION_CACHE_REVISION = 51
oklib.rs:1701   h.update(SESSION_CACHE_REVISION.to_le_bytes());     ← 開卡快取的鍵
變更清單裡：
  /// 45: an opaque MaterialEditor normal map keeps its red as x (convert_runtime_normal_map_rows).
  /// 46: MaterialEditor normal maps are no longer sRGB-linearised (the shader reads the stored vector).
```

⇒ **改 transform 必須把 51 升到 52**，否則有暖快取的開卡繼續送舊法線。

> **協調者替 override 那一刀警告的是 `.ok_cache.sqlite` 的鍵 —— 形狀對、地點錯。**
> **一個危險用一個例子命名，就只會被按那個名字去找。**
> 往後這類警告要寫成「落刀前把這條路徑上的**所有**快取列出來，逐一確認鍵裡有沒有帶這次改的東西」。

**而那個 bump 自己也要有反面測試**：**同一張卡連開兩次 —— 冷讀（寫快取）、暖讀，確認暖讀的輸出也是新的。**
只驗冷讀，等於「bump 有沒有生效」從來沒被量過。

### 第 46 條可能直接牴觸 (乙) —— 動 (乙) 之前必須先讀它

第 46 條說 ME 的法線「不再做 sRGB 線性化」，理由是「著色器讀的是存下來的向量」；
而 **(乙) 要做的正是讓 matcap 落點送出 `srgb_to_linear(raw)`** —— 方向相反。

**兩種可能，對 (乙) 的裁示完全不同：**
- 46 講的是**存的時候做 `srgb_to_linear`**（stored-byte transform），而 (乙) 講的是
  **旗標讓取樣器 de-gamma** ⇒ 相鄰但不同的問題，46 不否定 (乙)；
  **但它的理由是一個關於著色器怎麼讀的主張**，要看它當初憑什麼這麼說。
- 46 講的就是同一件事 ⇒ **(乙) 是把一個已經被移除的東西裝回去** ⇒ 要先知道 46 是量過才移除，還是推論著移除的。

**三問（讀程式與 git log，不跑遊戲）**：46 改的是哪幾行（`git log -S`）／它當時有沒有讀數／
「著色器讀的是存下來的向量」是量到的還是推的。

> **這個專案有一條規矩就是為這種情形寫的：量過之後回退或放棄的，別重走一遍。**
> **而 46 的註解就是那種記錄。** 兩種結果都要在動手之前知道。

（45 那條「不透明的 ME 法線保留 red 當 x」正是 A 線量到 `allOpaque=false` 的那條分支
⇒ 那段註解很可能就是上一個人在同一個問題上的結論。）

## 一之六十八　mip 的判准作廢，但查下去是一個確定的缺陷

### A 線撤回自己的框架：`mip_count` ≠ `mip_policy`

```
C ABI（include/ok_extract.h）：int32_t filter, wrap_u, wrap_v, srgb, mip_policy;
                               /* mip_policy 1 = encoded-byte RenderTexture mips */
UE（KKRuntimeMaterial.cpp:273）：S.EncodedMips = Raw.mip_policy == 1;    ← 一個 bool
只控制 mip 降採樣在哪個色彩空間做（:125／:128／:133）：
    C<3 && S.SRGB && !S.EncodedMips ? SRGBToLinear[V] : V/255.
而 OKBuildRuntimeTextureMips 一直跑 ⇒ mip 永遠會被建
```

⇒ **「我們不做 mip、原作做 mip」不成立**，協調者登記的那條判准**作廢**。

> **`mip_count` 與 `mip_policy` 差一個字，而兩者的類型完全不同（數量 vs 0／1）。**
> **名字相鄰、類型不同的欄位是最難自己發現的誤讀** —— 誤讀之後症狀往往還對得上
> （「我們沒有 mip」當時也解釋得通）。

### 確定的缺陷：一個「數量」被塞進 ABI 定義為「0／1 政策」的欄位

```
Rust 文件寫得對（unity.rs:1820）：[filter, wrap_u, wrap_v, srgb, mip_policy]；policy 1 averages encoded bytes
寫入者語意不一致：
  mark_native_runtime_normal_texture        → 寫字面 1        ← 當政策，正確
  unity.rs:5664 / 5677、okmodel_view.rs:552 → 寫 s.mip_count  ← 當數量，錯
而 mip_count 是真的層數（unity.rs:5104/5138 的 m_MipCount…unwrap_or(1)、
mesh_decode.rs:697/729、skin_source.rs:210 的 10、face_create_gpu.rs:25）
⇒ m_MipCount=11 ⇒ policy false；而恰好只有 1 層 mip 的貼圖意外變成 true
⇒ 那個政策實際上變成「來源剛好只有一層 mip 嗎」，和它的定義毫無關係
```

**三邊都讀到了（C header 宣告 ＋ UE 用法 ＋ Rust 三個寫入點）⇒ 確定的缺陷，不是候選，另立。**

**立案時要補兩件：**
1. **影響面不限法線**：`unity.rs:5664/5677` 與 `okmodel_view.rs:552` 是通用寫入點
   ⇒ **每一張走這兩條路的貼圖都帶著一個按「來源恰好有幾層 mip」亂跳的政策**，
   而且它會讓「恰好 1 層 mip 的貼圖」變成一類隱性的特例。**範圍要這樣寫。**
2. **修法不是機械的**：把 `s.mip_count` 換成 0 或 1 要**逐個寫入點判斷語意** ——
   那些貼圖的位元組到底是不是 encoded-space 的 RT mip 鏈？
   **「寫 0」和「寫 1」各自是一個關於那批貼圖是什麼的主張。**

### 而它順帶給出一個真的不對稱（讀數級）

```
matcap 落點：寫政策 1 ⇒ EncodedMips = true  ⇒ mip 在 encoded 空間平均
身體 _NormalMap 落點：根本沒有 runtime_textures 項目
  （全樹搜 runtime_textures.insert("_NormalMap"…) 只有 tests.rs:40/46；
    真實程式寫的是另一個 key _OKSourceNormalMap）
  ⇒ ok_part_texture_settings 回非零（header：absent/static = 1）⇒ UE 保留自己的預設 ⇒ false
```
⇒ **同一份 payload，兩個落點的 mip 降採樣在不同的色彩空間做。確定的不對稱，而且是讀數。**

**協調者追加一問**：**`_OKSourceNormalMap` 這個 key，UE 那邊有沒有人讀？**
- 有人讀 ⇒ 身體落點的設定是我們給的，只是走另一個 key。
- **沒人讀 ⇒ 身體落點的貼圖設定完全是 UE 的預設，不是我們選的**
  ⇒ B 線量到的「身體是線性」就不是我們的決定，而是**我們沒設、UE 剛好預設成那樣**
  ⇒ **改變 (乙) 的討論基礎**，而且**「靠別人的預設剛好對」和「設對了」是兩件事** ——
  前者會在 UE 換版本時無聲改變。

## 一之六十九　一張現成的圖同時在裁 flip 與 mip

**mip 色彩空間只在縮小取樣時才生效** ⇒ 近距離正面的平坦區域用的是 **mip 0**
⇒ 那裡 mip 政策完全沒有作用。

**所以問：斑塊出現在哪裡？**（用**已經拍好**的原尺寸圖，不必新拍、不必落刀、不占 slot）
- **(甲) 正面、近距離、平坦的區域** ⇒ 用的是 mip 0 ⇒ **mip 這條解釋不了，死掉。**
- **(乙) 身體轉開的斜角處、輪廓附近** ⇒ mip 仍然活著；**而 flip 反而被削弱**
  （flip 的誤差是全畫面的、不隨取樣尺度變化）。
- **(丙) 全畫面散布** ⇒ **flip 更合。**

**一張圖同時在裁兩條候選，兩種結果都有意義。** 紀律：看原尺寸圖（縮圖只用來挑）；
說位置要貼座標或裁圖，讓「哪一類」這個判斷能被複核；**分不出來就寫「分不出來」**，
一張圖歸不了類比歸錯類好；手上的圖不夠就說缺什麼，不要為它現在排新的一趟。

## 一之七十　兩刀分開落；歸屬測法的教訓

- **flip 與 mip 各自一刀、分開落**（兩個都改會分不出是哪一半）。
- **兩刀都帶 `SESSION_CACHE_REVISION` 的 bump**（51→52，第二刀 53），**並各自做暖讀的反面測試。**
- **refresh 不需要**（上面已結案）。

### worktree 那一輪歸屬測試無效

```
run 1: 615 passed; 15 failed   2.12s
run 2: 616 passed; 14 failed   2.13s
主樹：180s
```
**2.12 秒就是答案**：那棵乾淨 checkout 沒有不進版控的原作資料
（`Content/IndependentResources`、`base_v1`）⇒ **15 個失敗是缺資料，不是程式**；
而且要查的那個測試在 run 1 出現的是它的**兄弟**、run 2 又不在名單上
⇒ **這一輪對歸屬什麼都沒說。**

**A 線拒絕拿它當「既有缺陷」的證據 —— 對，那會是拿一個壞掉的量測去結案。**
歸屬維持「非決定性；歸屬未建立」。

**而 A 線的自我更正要記**：它指出 **`git stash` 其實可行**（stash 留在原地、那些本機資料還在），
**是選 worktree 才踩到這個** —— **它在一個讓自己看起來更差的方向上更正了協調者的指令。**
正確的折中（只還原自己那兩個檔、跑完還原回來）排在後面。

> **一個在乾淨 checkout 上跑的測試套件，和一個在完整本機樹上跑的，不是同一個量測。**
> **判歸屬只能用「同一棵完整樹、只差那幾個 hunk」。**

## 一之七十一　閉合：兩條路的差別正好是 {flip, gamma}，沒有第三個通道

兩個開關的輸出**撞上同一個 hash**：

```
c01 matcap 落點  OK_MATCAP_NORMAL_RAW=1      → fa17bf46d3b26afb
c01 body  落點   OK_ME_BODY_NORMAL_NOFLIP=1  → fa17bf46d3b26afb   ← 逐位元相同

共同底 = rows-converted、不翻、不 gamma  = fa17bf46d3b26afb
body   預設 = 共同底 ＋ flip             = f7b9f3e35e21b933
matcap 預設 = 共同底 ＋ gamma            = 671567538c2eaa41
```

⇒ **差別正好是 {flip, gamma} 兩件，第三個通道不存在。**
**這比協調者要的那個「會在對不上時指出通道的守門」更強** —— 它用兩個獨立開關的輸出相撞
直接把第三個通道否掉了。並且把早先那個過度解讀釘死：當初「對齊 flip 後仍不同」
**就只是因為 gamma 還在**，兩件各自解釋一半、加起來剛好全部。

**而 A 線把 mode 放進 cache key**（`runtime_normal_srgb_v2` 的參數多一位）：不放進去，
兩個臂會互讀對方的快取條目 ⇒ **開關在暖快取上會長得像 no-op** ——
和那支過期的 `ok-extract.exe` 讓 `OK_CLOTHES_CPU` 印出「完全相同」是同一個形狀。
**它在寫開關的同時就想到它會怎麼說謊，而不是等它說謊之後再查。**

反面與活性證明也齊：預設關是逐位元 no-op；c06／c07 兩種模式都不變**而且 RAW-mode log 是 0 行**
⇒「開關到不了它們」是靠那一行不印判的，不是靠「看起來沒變」。

## 一之七十二　`OK_MATCAP_NORMAL_RAW`／(乙) 死於 11-29 已經量過

A 線查到：**那個假設 11-29 已經被量過並當成 bug 移除（`16c6fbca2`）** ⇒ **(乙) 是在重走別人走過的路，死掉。**

> **這正是「量過之後回退或放棄的，別重走一遍」救下的一刀** ——
> 若沒去讀變更清單第 46 條的來歷，我們會落一刀、拍一輪，再發現它十一月就被量過。

**要求把死因寫成可複核的三行**（它現在是一個「不要再走」的記錄）：
`16c6fbca2` 當時量到了什麼（讀數，不只結論）／它移除的是哪一種 sRGB 處理（stored-byte transform
還是取樣旗標）／它和第 46 條是不是同一筆。

## 一之七十三　flip 三臂：開關到得了、作用範圍也對，但 B 臂裁不了 flip

**條件**：E 樹讀卡器（執行檔 10:34，含 `e42e7157f`）、KK 卡走 installation、窗 10:40～10:48、
E 樹 ini 逐字節核過沒變。輸出 `F:\OpenKoikatsu\Saved\Tests\FlipArms1204\`。

**活性證明（每張卡每一趟都抓到）**：c06 不帶開關是 `arm=me_override: me_override arm`、
帶開關變成 `me_override+noflip: rows(false,false)`；c07／c08 三趟都是 `bundle:`。

```
A 臂 c07／c08：noflip 對 default = mean 0.082／0.087、worst 0.88／0.39
               A-vs-A           = 0.082／0.087、0.88／0.37      ⇒ 落在底內
B 臂 c06：     noflip 對 default = mean 0.52、worst 7.2；A-vs-A = 0.087、0.34（約 6 倍）
               差異放大 8 倍後是整片軀幹跟著解剖結構的小幅明暗，每通道約 2～4/255
比較：斑塊相關的差異（毒化、NO_ME）是 mean 5～8、worst 到 80 —— 差一個數量級
```

**拍法透明**：每張卡 default1／noflip／default2 各一趟；角落守門丟掉 4 張、**都是第二張留下，
而且明寫出來** ⇒ 沒有拍到守門過為止。

### 協調者的判准寫錯了：A 臂不該要求「逐位元不變」

> **「逐位元不變」只能用在工具的輸出 hash 上，不能用在截圖上** ——
> 螢幕截圖經過渲染器，兩次 default 之間本來就不是逐位元相同。
> 截圖的判准是**落在同組態 A-vs-A 的噪聲底內**，而 c07／c08 落在底內 ⇒ **這一格是過的。**

B 線記成「在底內」而不是「逐位元相同」—— 對。往後登記預測時兩者分開寫。

### B 臂的結論撤回，而理由要記成規矩

A 線指出 **c06 的身體法線是 492396 bytes，和有斑塊五張那張 `cf_body_00_base_n`（3539051 bytes）
不是同一張圖** ⇒ B 臂只說明「c06 那張圖對翻轉不敏感」。B 線撤回（`f31c7dace`）。

> **一個用別的圖做的對照，不能替這張圖背書。**
> 和「同尺寸的通過例不能替別的尺寸背書」同一條。

⇒ **C 臂先不排**；A 線在它那側算 `cf_body_00_base_n` 自己對翻轉的敏感度（不跑遊戲），
**上限若遠小於斑塊的量級，flip 當場死掉。**

## 一之七十四　斑塊的位置：兩條不跟幾何走的豎向邊界（今天最重要的一筆）

**位置分類**（現成圖，沒新拍、沒占 slot；c01/c05/c11 取 `KKArms1204\tw_default`，
c02/c04 取 `tri_default_A`；裁圖與座標表在 `F:\OpenKoikatsu\Saved\Tests\MottleWhere1204\`）：

> **五張都是 (丙) 全身散布，而且大片落在 (甲) 正面平坦處。**
> 例：c01 肚臍上方 x760..860 y430..530、大腿正面 x640..720 y600..700；c02 上腹 x750..880 y450..560；
> c04 上腹 x760..860 y480..580、大腿正面 x680..780 y630..770；c05 腹部 x760..840 y470..560；
> c11 胸下 x700..860 y380..460。(乙) 腰側、手臂也有，但不是只有那裡。

⇒ **mip 色彩空間在斑塊的主要位置上解釋不了**（那個機位約 22 px／cm、我們的身體法線是 1024²
⇒ 正面區是放大取樣、用 mip 0）—— **降級為一筆與原作的分歧，不再是首要候選。**
（B 線標明「這是從解析度估的，UV 島的實際大小沒量」。）

### 而 B 線標成「沒有歸因」的那一條，把整個名單的軸換掉了

> **五張卡都有兩條筆直的豎向邊界，胸骨兩側、原圖 x≈740 與 x≈855，位置幾乎相同。
> 它們從鎖骨貫穿到大腿，橫過乳房與腹部的曲面也不彎，不跟幾何走。**

**一個不跟幾何走、橫過曲面也不彎、而且五張卡位置幾乎相同的邊界，不可能來自打光或法線數學**
—— 打光的誤差會跟著曲面彎，幾何的誤差會跟著網格走；位置相同是因為同一個身體、同一份 UV。
⇒ **誤差是按貼圖座標組織的，不是按螢幕或世界座標。**

> **而它之所以還能當線索用，正是因為 B 線把它記成「沒有歸因」。**
> 當場替它配一個機制，這條約束就會被那個解釋吃掉。

**派下去的兩步（A 線，便宜且兩種結果都有用）**：
1. **把 x≈740／x≈855 映回 UV**，確認是不是 UV 島的邊界（**這一步要實際驗，不要接受協調者
   「正交＋正面＋同一份 UV ⇒ 螢幕 x 單調對應 UV」的推論**）。
2. **把兩張法線（預設與共同底 `fa17bf46…`）在貼圖空間 dump 並相減** ——
   誤差圖在那兩個 u 座標上有斷裂 ⇒ 成因在貼圖這一層；誤差圖平滑、沒有那兩條線 ⇒ 另有來源（本身是新線索）。

**B 線那邊補硬證據（現成圖）**：把兩條線標出來（至少兩張卡）／**不同卡上是不是同一個 x、差幾 px**
（差 0 更像貼圖空間，差一點可能是姿勢）／**有沒有橫向的邊界**／**若有一張卡沒有這兩條線，那是最重要的一筆。**

## 一之七十五　隱藏在「vanilla vs HD 替換」後面的確定分歧：2048² 的 payload 變成 1024² 的貼圖

```
A 線（ME dump）：c01 cf_m_body normalmap / normalmapformatcap
                 3539051 bytes、2048x2048、crc f7252ce2404e3272
B 線（UE 執行期）：我們的 _NormalMap = Texture2D_37（1024²）
                   _NormalMapForMatCap = Texture2D_28（1024²）
```
⇒ **同一份 payload（crc 已確認）進來是 2048²、到 UE 變成 1024² ⇒ 我們在某處把它減半了。**

**這把早先那個解析度問題整個重判**：當時分成 (甲) 同一張圖的低解析度版本／(乙) 另一張資產
（vanilla vs mod 的 HD 替換）—— **答案是 (甲)，而且不必再量**，因為 payload 的 crc 與尺寸都在手上。
**協調者之前把它掛在 override 那一刀下面，掛錯了地方。**

**為什麼它現在重要**：量級大（法線減半是高頻資訊的損失，而**降採樣若沒重新正規化、或在錯的色彩空間做，
會產生系統性偏差**，而那個偏差**正是按貼圖座標組織的** —— 和上一節那條約束對上）；
**它落在兩個落點上**（兩張都是 1024²）⇒ 不會被「兩個落點有沒有分叉」那類量測看見；
而 `OK_SHRINK_BASE` 沒設 ⇒ **減半是另一條路做的，沒人查過。**

**三問**：哪一行把它減半的／降採樣在哪個色彩空間做、有沒有重新正規化／**原作有沒有做同樣的事**
（原作那張 RT 是 2048² ⇒ 初步看是我們減半、原作不減，但要從程式確認，不要從尺寸推）。

## 一之七十六　街區 #30：第三種，而且它推翻了 C 組自己上一則

### 現場（r2play1204a trace 第 50～60 筆，胡桃）

```
19:39～19:41  行程：現在到 20:15 大學城百貨和朋友聚會 … 20:45 圖書館閒逛 ⇒ 她說要去百貨
19:45         同一段變成「咖啡廳和朋友聚會」
20:14 起      下一段是「20:45 圖書館閒逛」⇒ 她說「圖書館還等著我呢」
```

- **不是②模型編的**：圖書館從一開始就在行程裡。
- **不是①行程換過**：她被他留著、百貨那段走不到，行程照鐘往前走。
- **是中途那一段被改寫了地點**：`plan::reachable`（`plan.rs`）走不到就把地點換成她所在處，
  **而類別與活動沒改。** —— **「咖啡廳在家休息」也是這樣來的。**

### 而它推翻了 C 組上一則的「不是同一條路」

C 組上一則查的是**全部 C++ `.Place=` 寫入點**，結論「C++ 裡沒有任何地方改寫行程段的地點」——
**那句話在它自己的範圍內是真的，而協調者讀成了「沒有地方改寫」。真正的改寫在 Rust。**

> **「範圍內 0 筆」是雙向的規矩：報的人要寫明範圍（C 組寫了），
> 讀的人不可以把「範圍內 0 筆」讀成「不存在」（協調者讀錯了）。**

而「協調者問是不是同一條路、C 組答不是」這一來一回，**最後是靠 C 組自己擴大範圍才答對的**。
已寫進 `STREET_ERRORS`。

### 修法與守門

**修法回到那段函數文檔原本寫的語意**（「變成她所在處的空閒時間」）⇒ 換地點時一併改成 `leisure`
並清空活動。**這不是加一個特例，是把實作補回它自己的宣告 —— 那是最好的一種修法。**
單元測試 ＋ **反面測試**（拿掉那兩行、測試失敗並印出
`left: (park, social, x) right: (park, leisure, "")`）⇒ 守門證明了自己抓得到那個錯。
`cargo test --release` 379 過、`--no-default-features` 也過、兩個 UE 目標 Succeeded。

**照實留下的兩個限制（不補）**：遊戲內這一趟沒觸發改寫（宿舍那段夠長、走得到）
⇒ 新 DLL 的證據只有單元測試，下次在街區時順手安排一段走不到的行程確認；
**存檔裡舊程式已改寫的那段會留到重新排行程** ⇒ **報告要寫明「舊存檔要等重新排行程」，
否則那會長得和「修了沒用」一模一樣。**

### 四條的帳

#26 修了（`e484cd3e3`，「走在路上」狀態未驗）／#30 修了（`1ba95c0e5`，遊戲內未觸發）／
#32 修了（`3138d8252`，樣本 4＋3）／#31 收案（兩輪 15 句、換措辭還全對）。
**四條都有成因、有守門、限制照實留著。**

## 一之七十七　(乙) 死於 11-29 的讀數；flip 不是成因；而那條鏈錯在最後一步

### `16c6fbca2`（2026-11-29 00:40）三問全答，而且帶讀數

> 「法線圖不再做 sRGB 解碼（修錯）：中性 128 以前被解成 y≈−0.57；101 張裡帶 ME 法線覆寫的 68 張會變」

1. **改的是哪幾行**：`clothes_texture.rs` 預設不做線性化（即 `normal_raw`）、
   `SESSION_CACHE_REVISION` 45→46、`tests.rs` 兩個斷言改成斷言新行為並新增
   `opaque_normal_override_keeps_its_red_as_x`。
2. **有讀數，而且是區域平均亮度的 A／B**：C039 正面 **77.9 → 107.8**、C040 **91.0 → 121.0**、
   C037 **137.0 → 152.6**、C041 **122.3 → 140.0**；側光 +1～3、逆光 ±0.5。
   **68 張帶 ME 法線覆寫的會變、33 張沒有的不變，其中 24 張圖完全相同**（天然反面測試）。
   噪聲底 ≤0.1、每模式一個讀卡器、`OK_NOCACHE=1`，舊行為用 `OK_NORMAL_RAW=0`。
3. **「著色器讀的是存下來的向量」是量到的後果，不是推論**：
   「G／B 先做 sRGB→線性，再以 sRGB 取樣重新編碼的那份。著色器讀到線性化後的值，
   **所有 ME 法線往同一個方向倒**；KKUTS 衣服正面受光仍落在陰影裡。」

**A 線獨立重算並逐位對上：**
```
raw：      y = 128/255*2-1                  =  0.0039
de-gamma： y = srgb_to_linear(128/255)*2-1  = -0.5683    ← 它寫的 −0.57
```

⇒ **(乙) 要做的正是把這個裝回去。**
⇒ **(乙) 整條撤回，而且不另立「獨立缺陷」** —— 它不是「我們和原作的分歧」，
而是**我們曾經有、被量出來是錯的、於是移除的東西**。

**而 A 線差點讓 B 線去重走（已緊急撤回，它還沒跑）。**

### 協調者那條鏈錯在最後一步，A 線指得出是哪一步

```
ME 來源 Texture2D 標 sRGB ⇒ 取樣 de-gamma        ← 由 4-arg ctor 的 linear=false 推出，沒量
Blit 寫進 sRGB RT ⇒ 再 encode ⇒ 存成 raw         ← 和 B 線 dump 到 raw 一致，間接支持
著色器讀那個 sRGB RT ⇒ 得 srgb_to_linear(raw)   ← ★ 只靠 B 線的 rt_sRGB=True 一欄
```
> **`rt_sRGB=True` 是一個關於那個 RT 的欄位，不等於「KKUTS 取樣它時硬體會 de-gamma」。**
> 「資產裡寫著什麼不等於執行時用什麼」—— **這次輪到協調者那條鏈自己。**

而 `16c6fbca2` 的讀數**實質上就是對這一步的否證**：若著色器真的 de-gamma，
那一刀不會修好 C039／C040／C037／C041 的正面亮度。
**A 線不去量它，理由是「兩種結果都不改變決策」—— 省得好。**

### flip 不是成因（用現成資料裁的，同一張圖）

```
c04（body _NormalMap 輸入正是 cf_body_00_base_n 3539051）
  開 OK_ME_BODY_NORMAL_NOFLIP=1 對預設：mean 4.78，斑塊還在、形狀變了
對照 c06（另一張圖 492396）：          mean 0.52（底 0.087）
```
⇒ **在那張圖上翻轉確實看得見（4.78，是 c06 的 9 倍），但斑塊沒有消失 ⇒ flip 不是成因。**

**A 線的分層正確**：採信它到「不是成因」，**不採信到「幅度正好是 4.78」**
（那一輪在臂名 log 之前、活性靠 fnv，而且之後它動過這條路徑）。
**而它按「兩種結果都不改變決策」省掉了自己原本要做的翻轉敏感度計算。**

### 那個量測開關撤回，理由比「假設死了」更實在

```
normal_source_srgb(...) = source_srgb && (!raw || arm)
OK_NORMAL_RAW=0 ⇒ raw=false ⇒ !raw=true ⇒ source_srgb 通過 ⇒ 線性化回來
而 16c6fbca2 的 commit 訊息就寫著「OK_NORMAL_RAW=0 回到舊行為」
```
⇒ **那是給一個已經有逃生門的死假設再開一道門**，還要白升一次 `SESSION_CACHE_REVISION`。
已 `git checkout --` 撤回（**撤回前逐行確認那 33 行 insert 全是自己的、沒有別的 session 的 hunk**
—— 共用工作樹上該這麼做）。

### A 線記的那條教訓（收進 AGENTS.md）

> **一段文字被引用過，不代表它被讀完過。**

它在兩則訊息之前就把第 45、46 條逐字貼出來過 —— **為了確認 revision 要升到 52 而讀它**，
而同一段文字同時是「(乙) 該不該做」的答案。**而它寫成可執行的順序而不是「要記得查」**：
那本清單是一本**決策帳本**，動 transform 之前從尾巴往前讀一遍；
**讀它的時機是「設計量測之前」，不是「落刀之前」。**

### `_OKSourceNormalMap` 沒有人讀

```
UE 側（Plugins + Source，*.cpp/*.h/*.inl）搜 _OKSource 的命中數 = 0
```
⇒ **身體 `_NormalMap` 落點的貼圖設定完全是 UE 的預設，不是我們選的。**
B 線量到的「身體是線性」**不是我們的決定，而是我們沒設、UE 剛好預設成那樣。**
⇒ UE 換版本或改了那個預設，身體法線的 sRGB 與 mip 政策會**無聲改變，而沒有任何測試會響。**
**另立一筆，和 `mip_count`→`mip_policy` 同一個家族：那張設定表有一半沒接上。**
（A 線也修掉自己一句話：之前說「身體落點維持線性」講得像是我們設的，正確說法是**我們根本沒設**。）

## 一之七十八　兩條豎線的硬證據，以及協調者要撤回的一個降級

### B 線量到的三件（現成圖，沒新拍、沒占 slot）

```
c03、c10（沒有斑塊）：兩個窗口裡梯度都 ≤25 —— 沒有這兩條線
五張有斑塊的卡：左線梯度 40～90，y175 貫穿到約 y650
  c01 上胸 x743..750、腹部 x736..757（往下略右偏，約 290 行偏 20 px，不是完全豎直）
  c02 x734..755；c04 x741..763；c05 x743..758；c11 x729..756
右線：上段（y175..325）五張都很強；下段在 c01/c05/c11 變弱，c02/c04 還看得到
換成身體距離：c01 −2.35／+2.26 cm、c05 −2.57／+2.52 cm、c11 −3.07／+2.98 cm
橫向：沒有筆直的橫線；胸下那條橫邊沿乳房下緣彎（幾何邊界）
```
標註圖：`F:\OpenKoikatsu\Saved\Tests\MottleWhere1204\c01.lines.png`、`c04.lines.png`。

**三件各自做了什麼：**
1. **c03／c10 沒有這兩條線** ⇒ **那兩條線是斑塊現象的一部分，不是身體／UV 的一般特徵。**
   —— 最重要的一筆，而且它是**反面**：若 c03／c10 也有線，這條線索就斷了。
2. **換成身體距離後對中線對稱、而且胸最大的 c11 最寬** ⇒ **跟著身體走，在模型／貼圖空間。**
   > **把像素換成身體距離這一步是關鍵**：像素上各卡差 15 px 看起來像「位置不一致」，
   > 換算之後才看出是對稱且隨身體縮放。**用錯的單位量，一條真線索會被自己否掉。**
3. **沒有筆直的橫線，胸下那條橫邊沿乳房下緣彎** ⇒ 豎線和它不同類。

**而 B 線仍然寫「沒有歸因」** —— 它還能當線索用，正是因為沒替它配機制。

### 協調者撤回：`_Set_MatcapMask` 的降級理由錯了

當初降級的理由是「四張卡共用同一張遮罩 ⇒ 它分不出有斑塊和沒斑塊」。

> **那個理由錯了，錯法和 H1／H2 那次一模一樣：**
> **遮罩不需要分辨。它提供「空間圖樣」，而 weight × `_MatCap` 提供「可見度」。**
> 遮罩共用 ⇒ **圖樣共用**；只有 matcap 夠強的卡才把那個圖樣顯示出來。
> **c03／c10 沒有那兩條線，不是遮罩不同，而是它們的 matcap 太弱、顯不出來。**

**把「共用 ⇒ 不能解釋」當成結論，而正確的推論是「共用 ⇒ 圖樣相同、強度不同」。**

## 一之七十九　統一起來：一切都被夾到 1024²，而它直指那兩條硬邊

```
_NormalMap / _NormalMapForMatCap：ME payload 2048²（crc 確認）→ 我們的 UE 貼圖 1024²   （2×）
_Set_MatcapMask：                原作 4096²                  → 我們 1024²            （4×）
```
⇒ **不是「法線被減半」或「遮罩被縮」兩件，是「一切都被夾到 1024²」。**

**而它正好解釋那兩條硬邊：**
- 遮罩是一張「哪裡套 matcap」的圖，**它的資訊在邊界上**。
- **4096² 降到 1024² 把邊界精度丟掉 4 倍** ⇒ 升採樣回畫面時變成**階梯狀的、硬的**邊界，
  而不是原作那條平滑的邊。
- 遮罩在貼圖空間 ⇒ **邊界隨身體縮放、對中線對稱**（遮罩本身左右對稱）⇒ 和 B 線量到的全部對上。
- **只有 matcap 夠強的卡看得見** ⇒ **c03／c10 沒有那兩條線，而五張有。**

**身分講明**：「低解析度遮罩的邊界會變硬」是**推的**；
**「我們 1024²、原作 4096²」是讀數，「兩條線只在有斑塊的卡上、隨身體縮放、對中線對稱」也是讀數。**
⇒ **它現在是桌上最強的一條，而且下一步只要讀程式。**

### 次序

1. **那個 1024 的夾值在哪一行**（範圍是**所有貼圖**，不只法線）：哪一行夾／降採樣在哪個色彩空間做、
   **法線有沒有重新正規化、遮罩用 point 還是 box**／**原作有沒有做同樣的事**（從程式確認，不要從尺寸推）。
   **最高優先，不跑遊戲、不占 slot。**
2. **那個夾值是不是可關的**（cvar／環境變數／改一個常數）—— 能關就是一個**零風險的量測臂**：
   關掉之後那兩條線應該變平滑或消失，而 **c03／c10 應該幾乎不變**。兩種結果都有用，比任何改 transform 的刀都安全。
3. **B 線那側（現成資料優先）**：dump 我們的 `_Set_MatcapMask`，看它在那兩個位置有沒有邊界
   （**判准**：有邊界 ⇒ 從推論變讀數；那裡是平的 ⇒ 這條死掉、兩條線另有來源，本身是新線索）；
   斑塊在遮罩的哪一側；原作那張 4096² 也 dump 一次並**連 format 一起報**
   （同一張圖的不同解析度 ⇒ 我們降採樣；兩張不同的圖 ⇒ 我們綁錯來源，嚴重得多）。
4. 兩筆立案（`mip_count`→`mip_policy`、`_OKSource` 沒人讀）。
5. **`runtime_textures` 的 key 與 UE 讀取點對一遍** —— 批准，排在 1、2 之後。
   它是**系統性的**、已經有兩個樣本，所以一定有收獲；而且它很可能**順手**答出第 1 條的一部分。
6. `_BumpScaleMatcap` 的卡片覆寫值（**名單上唯一一個「驗了宣告、沒驗卡片」的格子** —— A 線的自我分類很準）、
   matcap UV 的 `_ST`。

### 桌上的狀態

```
(甲) gamma 往返        排除（≤1/255，encode／旗標自洽）
(乙) de-gamma          死（16c6fbca2 量過並移除，重走禁止）
flip                   不是成因（c04 同圖現成資料：畫面變、斑塊留）
1024² 夾值 ＋ 遮罩     ★ 最強的一條（讀數：尺寸差、線只在斑塊卡上、隨身體縮放對稱）
mip 色彩空間           確定的不對稱（讀數），造成斑塊仍是推論；在正面放大區用 mip 0 ⇒ 主要位置上解釋不了
（新）mip_count→policy  確定缺陷，另立
（新）_OKSource 沒人讀   確定缺口，另立
```

**第一刀沒有東西可落，而 A 線不為了落一刀去落 —— 對。**

## 一之八十　遮罩那條按登記的判准死掉；(甲) 復活成「只在 mip 0 相消」

### 一、遮罩死了，而且死得乾淨（B 線，判准是預先登記的）

```
我們的 _Set_MatcapMask（c01／c03 同一張，mip0_fnv 71a4929c…）：
  1024²、sRGB、BGRA8、mips=11
  除左上角幾團柔邊白圓斑（x48..594、y77..474）外，全圖都是 216
  相鄰像素最大只差 2 階 —— 沒有任何硬邊
原作 4096²（RT ARGB32 sRGB）：同樣是平坦 216 加圓斑
  縮到 1024²（bicubic）後與我們比：mean |dR| 0.084、最大 35（在圓斑邊緣，縮放方法不同）
圖：F:\OpenKoikatsu\Saved\Tests\MaskDump1204\c01\KKPreviewActor_0.0._Set_MatcapMask.png
    F:\OpenKoikatsu\Saved\Tests\KKMatcapCtl1204\Card01.tex0_Set_MatcapMask.png
```

⇒ **同一張圖、不同解析度**，不是綁錯來源。
⇒ **兩條竖線的位置上遮罩是平的** ⇒ 「1024² 夾值 ⇒ 階梯狀硬邊」**整條死**，那兩條線另有來源。
⇒ 「斑塊在遮罩的哪一側」這一問沒有意義（斑塊落在平坦區）。

**這一筆的價值在於它是預先登記過的否證。** 判准是落刀前寫下的：
「有邊界 ⇒ 從推論變讀數；那裡是平的 ⇒ 這條死掉」。
**換成事後找理由，我們會一直把那兩條線挂在「一切都被夾到 1024²」上** ——
而那個假設在上一節才剛被我寫成「桌上最強的一條」。

### 二、(甲) 復活：gamma 往返只在 mip 0 相消，而有一位正好關掉那個相消

A 線撤回它自己對 (甲) 的排除。兩個落點走**同一個** `Add(...)`，差別在**呼叫點的 query 前預設**：

| 落點 | 怎麼到 UE | query 前預設 | 我們的紀錄 | 最終 |
|---|---|---|---|---|
| body `_NormalMap` | `KKRuntimeMaterial.cpp:306` `V.normal_map`，`Linear=true` | `SRGB=false, EncodedMips=false` | **待量** | SRGB=false, EncodedMips=false |
| `_NormalMapForMatCap` | `:302` 泛用 `shader_textures` 回圈，`Linear=false` | `SRGB=true, EncodedMips=false` | `[1,wrap,wrap,1,1]`（`clothes_texture.rs:717/720`） | SRGB=true, **EncodedMips=true** |

`:273` 是全樹唯一呼叫 `ok_part_texture_settings` 的地方，`S.EncodedMips = Raw.mip_policy == 1`；
mip 降採樣在 `:125`／`:128`／`:133`：`C<3 && S.SRGB && !S.EncodedMips ? SRGBToLinear[V] : V/255.`。

**由機制導出（不是讀數）：**
- **mip 0**：matcap 存 `encode(raw)` ＋ `SRGB=true` ⇒ 著色器收到 `decode(encode(raw)) ≈ raw`；
  body 存 raw ＋ `SRGB=false` ⇒ raw。兩者 ≤1.023/255。
  **這正是當初排除 (甲) 的那個讀數 —— 而它只在 mip 0 成立。**
- **mip N>0**：`EncodedMips=true` 讓 `:125` 走 `V/255.` ⇒ 在**已 gamma 編碼**的位元上取平均，
  取樣器**再 de-gamma 一次** ⇒ 著色器收到 `decode(mean(encode(x)))`，body 收到 `mean(x)`。
  decode 是凸的 ⇒ **matcap 的法線分量系統性偏低，偏差隨該處的局部變異數增大，mip 0 為零。**

⇒ **(甲) 與「mip 色彩空間」不是兩條候選，是一條：相消失敗的地方正好就是採到 mip 的地方。**
⇒ **裁法只有一位**：matcap 落點的 `mip_policy 1 → 0`。那時 `:125` de-gamma → 線性平均 → `:128` re-gamma，
取樣器的 de-gamma 把它還成 `mean(x)` ⇒ **兩個落點在每一層 mip 都相等**，不只 mip 0。
**這個「每一層都相等」是從機制導出的，所以可以當落刀後的守門（不是擬合）。**

> **而 A 線範圍差點又錯一次**：它先讀了 `KKPreviewActor.cpp`（預覽路徑）就要下結論，
> 而那五張卡走 KKUTS、落在**另一個模組** `KKRuntimePose/KKRuntimeMaterial.cpp`。
> 按名字猜出來的範圍和完整掃描，在輸出上看起來一樣。它自己抓住了。

### 三、我上一節那條「`_OKSourceNormalMap` 沒人讀」要撤回，而且是我更該認的那一種

A 線更正：`_OKSourceNormalMap` 的「UE 側 0 命中」是真的，**而且毫無意義** ——
它是 **Rust 內部的來源紀錄，本來就不給 UE 讀**（`head_body.rs:222/246/332`、`push.rs:405/526`、
`accessories.rs:838` 都在讀它）。

**而我不只採信了，還順手配了一個機制**：上一節寫著
「UE 換版本或改了那個預設，身體法線的 sRGB 與 mip 政策會無聲改變，而沒有任何測試會響」。
那是這個專案最常犯的那個形狀：**從一個數字反推出一個機制、再把機制當事實轉述。**

**撤回的分層**：
- 「身體落點的設定來自 query 前預設、不是我們選的」**仍然可能成立** ——
  但它現在是 A 線第 1 件要量的東西（該部件的 `runtime_textures` 裡有沒有 `_NormalMap` 條目），
  **不是已知。**
- 「`_OKSourceNormalMap` 是懸空的鍵」**作廢**。
- 「UE 改預設會無聲改變」**作廢**（它不是這個鍵的事）。

**新規矩（收進 AGENTS.md）**：
> **「0 個讀取點」要先問這個鍵是給誰讀的。**
> 一個按設計不跨 ABI 的內部紀錄，它的 0 命中和一個懸空的鍵長得一模一樣，
> **而數字本身是對的** —— 所以比「掃描範圍漏掉」更難發現。

### 四、兩個「看起來衝突其實不衝突」的讀數，已裁

B 線量到 UE 這側 body 的 `_NormalMap`、`_NormalMapForMatCap`、`_Set_MatcapMask` 都是 **`mips=11`**（完整鏈）。
A 線說的 `mip_count=1` 是**我們寫進 runtime 元組的值**，而那一欄被 ABI 定義成 `mip_policy`，
**只決定降採樣在哪個色彩空間做，不決定鏈建不建**（`OKBuildRuntimeTextureMips` 永遠建）。
⇒ **兩邊同時成立，而且正是現在的狀態。** 不需要再對。

另：`mip_count` 被塞進 `mip_policy` 的寫入點是 **8 處**（`unity.rs:5664/5677/5694/5715/5769`、
`extract.rs:644/2838`、`okmodel_view.rs:552`），只有 `extract.rs:2592` 寫 `i32::from(s.mip_count > 1)`。
**而 matcap 那一位是字面 `1`，不是 count 漏進去的** ⇒ **兩件不同的缺陷，別合成一刀**；
而且 **matcap 那一位是有人刻意寫的，所以改它要先說出當初為什麼寫 1**，查不到就寫明查不到。

### 五、整條機制的唯一前提，而我講過的那句話沒量過

A 線自己標出開放項：**斑塊是不是採在 mip>0**。mip 只在縮小取樣時作用。

> **而「正面放大區用 mip 0」是我說的，我沒量過，是看圖推的 —— 現在當成未量。**
> 它曾經被用來把 mip 這條降級，那個降級因此也不成立。

**已派給 B 線，帶正控與預先登記的判准：**
```
毒化 body _NormalMapForMatCap 的 mip ≥1（洋紅或明顯傾斜的法線），mip 0 一位元不動
正控（兩側）：① dump 回來確認 mip1 真的是毒化值、mip 0 逐位元未變
              ② 抓到一行證明這張貼圖走了毒化那一支（貼圖名＋哪幾層＋總層數）
判准：斑塊那塊超出同組態 A-vs-A 噪聲底 ⇒ 採到 mip>0，機制活，裁法只有一位
      正控成立而整塊落在底內    ⇒ 這條對這個症狀整條死，桌面清空
機位要和斑塊那幾張同一個；判准是噪聲底不是逐位元；拍了幾張要寫出來
```
**沒有正控的「畫面沒變」等於「毒化沒套上」** —— 這是同一條規矩的第幾次了，所以直接寫進派工。

### 桌上的狀態（更新）

```
(甲) gamma 往返 ＋ mip 色彩空間   ★ 合成一條，桌上唯一一條；前提（採到 mip>0）正在量
(乙) de-gamma                     死（16c6fbca2 量過並移除）
flip                              不是成因
1024² 夾值 ⇒ 遮罩硬邊             死（B 線預先登記的判准；遮罩在那兩個位置是平的）
兩條竖線                          **來源不明** —— 回到「沒有歸因」的線索狀態
（撤回）_OKSource 懸空             作廢；身體那一格是否有條目改列待量
（新）matcap 的字面 mip_policy=1   有人刻意寫的，立案要先查當初的理由
（新）mip_count→mip_policy 8 處    另一件，不合成一刀
```

**那兩條竖線現在沒有任何候選解釋它，而這是對的狀態** ——
上一節替它配的機制已經被它自己的判准殺掉了，重新記成「沒有歸因」才還能當線索用。

## 一之八十一　那張表的空格填上了（量到的），裁 (B)，而結案條件不是「兩個落點一致」

### 一、讀數（E 樹，`ok-extract` CLI，不需要 Unreal、沒占 slot）

`OK_TEXSET=1` dump 的是 `runtime_textures`，也就是 `ok_part_texture_settings` 讀的同一張 map
（`ffi.rs:2532`）；放在 `lib.rs:1010` 而不是 FFI 的 `session_open`，因為那是 **CLI 與讀卡器開卡共用**
的那一點 —— 所以這份讀數不用起遊戲。

```
OKTEXSET 0 role=body name=o_body_a _NormalMap           MISS
OKTEXSET 0 role=body name=o_body_a _NormalMapForMatCap  filter=1 wrap=0,0 srgb=1 mip_policy=1
```

⇒ 上一節那張表最後一欄**成立**：
body 沒有紀錄 ⇒ 保留 `KKRuntimeMaterial.cpp:306` 的 `Linear=true` ⇒ **SRGB=false, EncodedMips=false**；
matcap 有紀錄 ⇒ **SRGB=true, EncodedMips=true**。

**而它的負控第一次是無效的，A 線沒拿它當通過：**
```
第一趟關掉開關：0 行 —— 但那趟 LASTEXITCODE=1（OK 卡超過體積上限而拒寫）⇒ 作廢
正控：OKTEXSET parts=22 entries=47，同趟 MISS 與有值的紀錄都出現（兩種渲染彼此可分）
負控：同一條指令只關開關 ⇒ 0 行，LASTEXITCODE=0 ⇒ 這個 0 才是真的 0
```
> **一個提早結束的 run 印出的 0 行，和真的 0 行長得一模一樣。**
> 每一個 0 行旁邊要帶那一趟的結束碼。（「安靜給出通過外觀的通道」的又一個變體。）

### 二、A 線差點撤回一個正確的說法，而分辨的成本是一個標籤

它發現 `_NormalMapForMatCap` **真的在** `KKUTS_EXTRA_TEXTURE_SLOTS` 裡（`lib.rs:283`），
而 `unity.rs:5694` 對那張清單寫的是原始 `sampling.mip_count` ⇒ **兩個站都能寫這個鍵**，
而 dump 出來的 `1` 兩者長得一模一樣（一個 mip 的來源，count 正好＝1）。它本來要據此撤回。

**加了寫入者標籤再量**（map 是 last-write-wins）：
```
OKTEXSET-WRITE site=mark_native_runtime_normal_texture _NormalMapForMatCap srgb=1 mip_policy=1
站別總數（活性證明）：unity:kkuts_extra_slot 25 行 | mark_native_runtime_normal_texture 2 行
```
`unity:kkuts_extra_slot` 這一趟發火 **25 次、一次都不是這個鍵** ⇒ **原說法成立，撤回才是錯的。**

> **懷疑的理由成立（鍵真的在那張清單裡），不等於被懷疑的結論錯。**
> **兩個站都能寫同一個鍵時，分辨的成本是一個標籤，不是一次撤回。**

### 三、裁定：(B)，現在落

```
(A) mark_native_runtime_normal_texture 的 mip_policy 1→0（一行）
    ⇒ matcap 走 de-gamma→線性平均→:128 re-gamma，取樣器還成 mean(raw) ⇒ 每一層 mip 都與 body 相等
    但存的位元仍不同，留著一個只會掉精度的 gamma 往返
(B) 同時拿掉 clothes_texture.rs:745-748 的 linear_to_srgb_u8 並把 srgb 改成 0（成對改）
    ⇒ 兩個落點逐位元也相同，順帶去掉 mip 0 那 ≤1.023/255 的往返精度損失
```

**(B)，而提案要改一句話 —— 它的結案條件不是「兩個落點一致」。**

> **「讓我們內部一致」不是結案條件，只有「和原作一致」是**；兩個落點都偏離原作時，
> 內部一致只會把一個全局偏離藏起來。

這一刀站得住，是因為它答得出「那個絕對值對不對」，有兩條腿：

1. **原作那側兩個落點必然相同**：ME 把**同一個 Texture 物件**指給兩個 property，而 Unity 的取樣設定
   **長在貼圖上、不長在 property 上** ⇒ 原作不可能對這兩個槽用不同的 sRGB／mip 色彩空間。
   ⇒ **「兩個落點相等」在這裡本身就是一條忠實性條件，不是內部一致。**
   （要 A 線從程式確認 ME 的賦值點與那張 RT 只有一份設定，不從協調者這句話接下來。）
2. **絕對值該落在哪一側，11-29 已經量過**：`16c6fbca2` 把 de-gamma 當 bug 移除
   （C039 77.9→107.8 等四筆、68/33 分組、24 張逐位元相同）⇒ **著色器該收到 raw。**
   (B) 正好把兩個落點都落在 raw 那一側。

**而 B 線 dump 到的原作 `rt_sRGB=True` 是這條鏈上唯一還沒解釋的一筆**，它看起來指向相反方向。
**提案裡要寫明這個張力並說明為什麼不採信它**：那是一個關於 RT 的欄位，不等於取樣時硬體會 de-gamma
（正是協調者上一輪被指出的那一步），而 11-29 的讀數實質上就是對它的否證。
**省掉它，這一刀就變成「我們挑了一側」。**

### 四、落刀的條件，缺一不可

1. **成對改**：拿掉 encode **並且** `srgb` 1→0。單改一邊比原來更錯。
2. **守門斷言送到著色器的值**，不是 stored bytes —— (B) 之後兩者剛好都成立，所以**兩條都斷言**：
   位元相等 ∧ 旗標相等（`srgb`、`mip_policy` 兩欄逐一比），斷言來源用剛做的 `OK_TEXSET`。
3. **把這條路徑上的所有快取列出來**，逐一確認鍵裡有沒有帶這次改的東西
   （不要只點名 `SESSION_CACHE_REVISION` —— 那是協調者上次犯的錯的反面）。51→52，變更清單加一條。
4. **bump 自己的反面測試**：同一張卡連開兩次，冷讀＋暖讀，確認**暖讀的輸出也是新的**。
5. 共用程式碼的那一行：`cargo check --release`（含 `--no-default-features`）、
   `cargo test --release --lib`、建 `OpenKoikatsu` Development 與 `OpenKoikatsuEditor`，附「驗證：」行；
   建置前單獨跑 `may-build` 讀結束碼。
6. **提交訊息寫明成因歸屬未建立**：這是一個確定的分歧，**不是已證實的斑塊成因**。

### 五、協調：不要在量測中途移動 B 線的基準

A 線在 **E 樹**落刀，B 線在 **F 樹**量毒化 mip。兩棵樹各自 checkout ⇒ 現在不衝突。
但 **F 樹一旦把 E 的 `ok-extract` 併過去，B 線的基準就會在量測中途移動** ——
那正是「改前的證據要在重建之前取」的反面。
⇒ 已交代 B 線在那一格做完之前不要併；A 線落完在回報裡寫一行「E 樹已落，F 樹未併」。

### 六、count→policy 升級了，而且比我們以為的嚴重，今天就在生效

同一份 dump 裡那一欄量到 **7、8、9、10、11、12**
（`_DetailMask`、`_ColorMask`、`_OKSourceNormalMap`、`_Texture2/3`、`_liquidmask`、`_overtex2`）。
UE 讀的是 `Raw.mip_policy == 1` ⇒ 任何 ≠1 的值都是 `EncodedMips=false`。

**反過來：來源剛好只有一層 mip 的貼圖會拿到 policy=1 ⇒ `EncodedMips=true`，而這不是任何人的主張。**
而 `extract.rs:2592` 寫的是 `i32::from(count > 1)`，**語義正好相反**（多層 ⇒ 1）。

⇒ **這兩處對同一個旗標的理解是矛盾的，而且今天就在生效、影響面不限法線。**
立案要寫清三件：現在的事實上規則是什麼、兩處互相矛盾、
以及**寫 0 或寫 1 各自是一個關於那批貼圖是什麼的主張**（所以不是機械的）。

另記：`unity.rs:5686` 是 `if false && …`，一段寫 `_OKSourceNormalMapDetail` 的死碼
⇒ 那個鍵永遠不存在，不折進這一刀。

### 七、仍然開著的那一格

這一整條**只預測「採到 mip>0 的地方」會錯**。斑塊是不是落在縮小取樣，是 B 線那一格；
若那裡是 1:1 或放大，**這條整條死**，而 (A)/(B) 仍是該修的缺陷，只是不是斑塊的成因。
**成因歸屬未建立。**

c01 兩個槽的 payload 逐位元相同（crc `f7252ce2…`）而 c01 有斑塊
⇒ 「同一份位元、兩種旗標」在有斑塊的卡上成立，與這條一致；**但一致不是分離。**

## 一之八十二　斑塊那塊只採 mip 0 ⇒ (甲)+mip 整條死；桌面清空

### 一、讀數（F 樹，KK 卡走 installation，body 是 `MID_M_KKUTS`，torso 機位與斑塊圖同一個）

工具：新指令 `ok.Debug.PoisonMips <part> <參數> <起始層>`，從第 N 層起整層寫成洋紅再
`UpdateResource()`，印出每一層改前／改後的 FNV。game、editor 兩個目標都建置成功。
圖在 `F:\OpenKoikatsu\Saved\Tests\PoisonMips1204\`。

```
拍法：c01、c04 × {ForMatCap, _NormalMap} 各開一次讀卡器，共 4 趟
      每趟依序：基準 → same（不改畫面，當 A-vs-A）→ p1（毒化 ≥1 層）→ p0（再毒化第 0 層，正控）
      16 張都是第一張就過守門，沒有丟圖

正控① 資料真的改了：四趟 p1 讀回都是 m0= 與 m1*～m10*，p0 是 m0*；每張 mips=11、all_resident=1
正控② 改動到得了畫面（p1→p0，只多改第 0 層）：
       ForMatCap  c01 mean 4.31／worst 70.8    c04 mean 6.90／worst 71.6
       _NormalMap c01 mean 18.3                c04 mean 8.81

結果（ForMatCap 毒化 ≥1 層 對 same）：
       c01 mean 0.085／worst 0.38   同組態底 0.085／0.31
       c04 mean 0.087／worst 0.34   底 0.086／0.29        ⇒ 都在底內
```

**ForMatCap 是跨卡共用物件、毒化會殘留到下一張卡 ⇒ 不混在同一趟** ——
這是 B 線自己發現並繞開的失效模式，不是派工交代的。

### 二、正控③：它順手拿到的那一筆，是這一趟最要緊的

```
毒化 c01 的 body _NormalMap ≥1 層 ⇒ mean 0.345、worst 13.4、317 個像素差超過 80
                                    全在輪廓（手臂下緣、乳房外緣、腋下這些掠射角）
                                    而斑塊本身沒變
（c04 的 _NormalMap 在底內）
圖：F:\OpenKoikatsu\Saved\Tests\PoisonMips1204\c01_nm\Card01.shot-torso.p1.bigdiff.png
```

⇒ **這證明「毒化 mip≥1 → 畫面」這條量法抓得到 mip>0 的取樣，只要那裡真的在採。**
⇒ 於是 ForMatCap 那兩張「在底內」**不是方法不靈敏，是那塊真的只採 mip 0。**
> **一個「沒有」旁邊有了一個同一把尺量到的非零** —— 這正是這個專案要的那種活性證明，
> 而它是順手拿到的，不是設計出來的。

### 三、裁定

- **(甲)+mip 那條對斑塊整條死。成因歸屬回到零。**
- **而 (B) 那一刀照原樣落，不降級、不暂停**：它是一個**讀到的分歧**
  （兩個落點在 mip>0 收到不同的值，而原作必然兩側相同），只是**不是斑塊的成因**。
  提交訊息從「成因歸屬未建立」改成更強的一句：
  **「已量測：不是斑塊的成因（B 線毒化 mip≥1，兩側正控成立，斑塊那塊在噪聲底內）」**，
  並把那三行讀數引進去，讓以後的人不必重走。
- **協調者上一輪那句「正面放大區用 mip 0」原本是推的，現在被量成真的** ——
  但它當時不能用，現在能用，而這兩件事不是同一回事。

### 四、桌面清空之後往哪走：先拿一個基礎設施級的讀數

斑塊目前**沒有任何候選**。那兩條竖線的狀態是：
貼圖空間組織、對中線對稱（−2.35／+2.26、−2.57／+2.52、−3.07／+2.98 cm）、隨身體縮放、
**只在有斑塊的五張上**、遮罩在那裡是平的、只採 mip 0 —— **沒有歸因。**

**B 線（用它剛建的毒化工具，改 mip 0）**：把**可辨認的 u／v 刻度圖樣**寫進 body `_NormalMap` 的 mip 0
（最簡版 `u<0.5` 一色／`u≥0.5` 另一色；較好的版本每 0.125 一條竖帶 ＋ 每 0.125 一條橫帶），
同機位（`--ref KKShotCoord12 --k 980`）拍 c01／c04，直接讀出那兩條線落在**哪一個 u 值**上。
```
落在 u=0.5 或某條帶的邊界上 ⇒ 那兩條線是貼圖座標上的一個邊界（讀數，不是推論）
                              下一輪方向明確：接縫／鏡射 UV／切線手性
落在帶的中間、對不上任何邊界 ⇒ 這條也排掉，而我們拿到了 screen↔UV 對照表，後面每輪都能用
```
正控兩側：① 毒化後讀回 FNV 確認 mip 0 真的變了；② 畫面上真的看得到那個圖樣
（否則是圖樣算錯了 u，而那和「身體不用這張貼圖」長得一樣）。**預期帶邊界落在哪要先登記再拍。**

**A 線（資料面的那一半，三件都是現成資料、純 CLI、不占 slot）**，順序由便宜到貴：
1. 那張 body `_NormalMap` 自己在那兩個 u 附近**有沒有東西**（逐列掃：每列均值與相鄰列最大差）
   —— 有硬邊就是貼圖自己帶的，沒有就排掉「貼圖內容」。
2. body mesh 的 UV **有沒有左右鏡射**（同一塊貼圖被兩側共用）—— 它決定第 3 件有不有意義。
3. 我們的**切線是哪裡來的**：bundle 帶的，還是自己重算的（`unity/mesh_channels.rs`／`rig.rs`）？
   **先只回答「來源是哪個」這一問**，不要順手推出一個接縫機制 —— 那是 B 線的 u 值讀數要答的。

**三件都只是把範圍攤開，不是候選。** 回到 A 線上一輪逐行攤開的
`KKUTSProgram.inl:589-604` 那張表上做（切線框架是它自己標成「真正開著的那一條」的），不要另起一張。

### 桌上的狀態（更新）

```
(甲) gamma 往返 ＋ mip 色彩空間   **對斑塊死**（量測：只採 mip 0，兩側正控＋一個同尺活性證明）
                                  而它本身仍是分歧 ⇒ (B) 照落
(乙) de-gamma                     死
flip                              不是成因
1024² 夾值 ⇒ 遮罩硬邊             死
兩條竖線                          沒有歸因 —— 下一輪的入口，先讀 u 值
斑塊的成因                        **零候選**
（新）matcap 字面 mip_policy=1     有人刻意寫的，立案要先查理由
（新）mip_count→mip_policy 8 處    與 extract.rs:2592 語義相反，今天就在生效
（新）unity.rs:5686 `if false &&`  死碼，另記
```

**零候選是誠實的狀態，不是退步。** 四條候選各自死在一個**預先登記的判准**上，
而每一條的死因都帶著讀數與正控 —— 下一輪不會有人重走其中任何一條。

## 一之八十三　裁 (B′)：不對稱的成因是一個分支條件，不是那個字面

### 一、A 線先更正自己一筆，而它比提案重要

B 線轉述給它的是：「大片落在正面平坦、近距離的區域，**所以 mip 這條在那些位置解釋不了**」。
A 線下一句就是「B 線的回答把 mip 當成成因殺掉了」，然後轉去查 UV 方向。
**而那句話的原始來源是協調者，協調者在同一輪就說了「那句話是我說的，我沒量過」。**

> **一條經第三方轉述的判斷，要問它的原始來源是讀數還是推論。**
> 轉述者沒有說謊，它只是沒帶來源，而**轉述會把「我推測」磨成「我們知道」** ——
> 收到一條會讓自己放棄一個方向的判斷時，回問一句「這是量到的還是推的」再轉向。

**而這筆更正的分層是三句，不是一句：**
1. 當時放棄那個方向**是錯的** —— 依據是一條經轉述的推論。
2. 現在那個方向**是對的** —— 但依據換了，是 B 線帶正控的讀數（見上一節）。
3. **兩件不是同一回事，要分開寫**，否則以後讀起來像「他猜對了」。

### 二、不對稱的成因找到了，而它不在那個字面上

`push.rs:410`：
```rust
mesh.normal_map_png = Some(if source_program || is_glasses {
    mark_native_runtime_normal_texture(&mut mesh, "_NormalMap");          // 有紀錄：srgb=1, policy=1
    normal_map_stored_png_from(png, srgb, !overridden, overridden, "_NormalMap")
} else { convert_runtime_normal_map_rows(png, srgb, !overridden) });      // 完全不寫紀錄
```
而 `push.rs:525-528` 對 `_NormalMapForMatCap` 是**無條件** marking。
兩個 stored-byte transform 差的正好是 `normal_map_stored_png_from` 結尾那一次 `linear_to_srgb_u8`。

| 落點 | stored bytes | 槽上旗標 | 送到著色器（mip 0） |
|---|---|---|---|
| body `_NormalMap` | raw | **無紀錄** ⇒ UE `Linear=true` | `raw` |
| `_NormalMapForMatCap` | `encode(raw)` | srgb=1, policy=1 | `decode(encode(raw)) ≈ raw` |

⇒ **兩邊各自是自洽的一對，差的是「用哪一種表示法」。**
表示法的差別**在 mip 0 看不見、在 mip>0 看得見** —— 這就是 (甲) 復活的機制，
而它的成因是**一個分支條件**，不是那個字面 1。

**c01 裡 body 是唯一兩個落點表示法不同的部件**：head 各部件兩個落點都 MISS（`head_body.rs:219-224`
是無條件 marking ⇒ 本來就對稱）、accessory 只有 `_NormalMap` 有紀錄（沒有 matcap）。
⇒ **`push.rs` 是唯一有這個不對稱的地方。**

### 三、裁定 (B′)，它嚴格優於協調者上一輪裁的 (B)

```rust
// push.rs:525-528 包進和 :410 同一個條件
if source_program || is_glasses {
    mark_native_runtime_normal_texture(&mut mesh, name);
    normal_map_stored_png_from(data, srgb, !is_override, is_override, name)
} else {
    convert_runtime_normal_map_rows(data, srgb, !is_override)
}
```

- **(B) 是挑一個表示法**（拿掉 encode ＋ srgb 改 0）；**(B′) 是讓兩邊成為同一對。**
- **守門形式**：斷言同一部件兩個落點的 **`(stored bytes, srgb, mip_policy)` 三元組相等**
  ⇒ **在任何降採樣規則下每一層 mip 都相等**，不必模型化 UE 的 reducer。
  **(A) 之後三元組不相等，這個守門根本寫不出來。**
- **範圍**：只有 `:525` 那個 `matches!` 的三個 slot（`_NormalMapDetail`、`_NormalMapForMatCap`、
  `_NormalMapa`）；`head_body.rs`、`accessories.rs` 不動。
  而 **(A) 會連帶改到 head 與 accessory 的 `_NormalMap`**
  （`mark_native_runtime_normal_texture` 有 8 個呼叫點，四個是 `_NormalMap`）。
- **自帶雙側控制，不必另造**：`source_program || is_glasses` 為真的卡 (B′) 是**逐位元 no-op**，
  為假的卡兩個落點變成**逐位元相同** ⇒ 「該變的變了」與「不該變的沒變」各有一組樣本。
- **那個字面當初為什麼寫 1：查不到。** 歷史 2026-11-04 壓平，`git log -S` 只到 `a4f2c5fd1`。
  ABI 契約是「`mip_policy 1 = encoded-byte RenderTexture mips`」—— 按字面，對一張我們自己 gamma
  編碼過的貼圖寫 1 是在描述我們自己的存法，**但那是 A 線在讀契約，不是作者的理由**，所以寫明查不到。
  **而這正是它不建議 (A) 的理由之一：改一個刻意寫下的值而說不出當初為什麼，不如改那個造成不對稱的分支。**

### 四、必須寫進提案的一句限制（協調者上一輪犯過的同一條）

**(B′) 關掉的是不對稱，不是絕對值。** 對 `source_program || is_glasses` 為真的部件，
兩個落點會**一起**留在 encoded-mip 那條路上 ⇒ 兩邊一起偏離的可能性仍然開著，
而內部一致會把那種全局偏離藏起來。正確的寫法：

> (B′) 結案的是「兩個落點表示法不同」這個分歧；「哪一種表示法與原作相同」是另一件，
> **而 (B′) 之後它從兩個落點各一份變成統一一份，所以更好量，不是被解決了。**

**而對斑塊那五張卡，(B′) 剛好落在量過的那一側**：c01 的 body `_NormalMap` 是 **MISS**
⇒ 它走 `else` 分支 ⇒ (B′) 會讓 matcap 也變成 raw／無紀錄，
**而 raw 正是 `16c6fbca2` 十一月量出來是對的那一側。**
⇒ 絕對值開著的只是 `source_program || is_glasses` 那一類，**那不是這幾張卡的 body。**
這一段是這一刀「和原作一致」那條腿。

### 五、提交訊息裡成因歸屬那一句

> 已量測：**不是斑塊的成因**（B 線毒化 mip≥1，兩側正控成立，斑塊那塊落在噪聲底內，
> 且同一把尺在輪廓掠射角量到 317 個像素差超過 80 作為活性證明）。
> 這一刀修的是「同一部件兩個法線落點表示法不同」這個分歧。

落刀條件不變：`SESSION_CACHE_REVISION` 51→52 並在變更清單加一條；冷讀＋暖讀的反面測試
（**暖讀必須也是新值**）；共用程式碼那四項驗證＋「驗證：」行。

已提交（本機，未 push）`c0b8779a3`：`OK_TEXSET` 儀器（純 log、兩側控制、負控第一次作廢的理由也記了）
＋ ERROR_LOG 六筆。驗證行每一步自己那一行都齊：`may-build` go／兩個 `cargo check` exit 0／
`test result: ok. 630 passed; 0 failed; 565 ignored`／`GAME_EXIT=0`／`EDITOR_EXIT=0`。
`bundle_path_cache` 這一輪沒發火，仍寫「非決定性、歸屬未建立」。

## 一之八十四　那兩條線的 u 值：預期已登記，外加一筆要補的正控

### 一、B 線登記的預期（推的，依據與不確定性都寫明）

```
做法：ok.Debug.PoisonMips o_body_a _NormalMap 0 grid（所有層都畫尺）
      u 每 1/16 一條色帶，四色輪替（洋紅／青／黃／藍）；u=0.5 一條紅線；v 每 1/8 一條黑線
      機位同 --ref KKShotCoord12 --k 980 torso，卡 c01、c04
      另對 _MainTex 畫同一把尺多拍一張（輔助判讀，判準仍以 _NormalMap 為準）
預期（依據：遮罩上那對圓斑假設是乳頭，貼圖上約 u 0.386／0.513；c01 畫面乳頭約 x 705／905）
      正面中線約 u≈0.45，不是 0.5；約 0.000635 u／px
      x≈740 ↔ u≈0.41、x≈855 ↔ u≈0.48、u=0.5 約在 x≈880
      ⇒ 兩條線都不落在 1/16 的帶邊界上（最近的是 0.4375 與 0.5）
      曲面在正交下不是線性的，這個換算只是粗估
```
**四色輪替比單色邊界強：一條帶錯位就看得出是哪一條。**
**預期允許是推的，讀數不行** —— 而它把那個「圓斑是乳頭」的假設寫出來了。

### 二、協調者要它補的三件

**一（最優先，因為它決定上一節的結論算不算數）：同一張 ForMatCap 的遠景正控。**
> **CPU 端 FNV 只證明「我們寫進去了」，不證明 GPU 收到 mip≥1。**
> `UpdateResource()` 之後貼圖串流有可能把 mip 1..10 從磁碟重新上傳、把毒化丟掉，
> 而那會和「在底內」長得一模一樣。
> 正控③ 幾乎補上了它，但那是**另一張貼圖**（每卡不同的那張），而 ForMatCap 是跨卡共用物件
> —— 按「一個用別的圖做的對照，不能替這張圖背書」，不靠講道理排除上傳路徑可能不同。

做法：在同一張被毒化的 ForMatCap（p1 狀態）上拍一張一定會採到 mip>0 的取景（拉遠／明顯縮小的 k），
和同機位的 same 比。看得到 ⇒ 密不透風；遠景也完全沒變 ⇒ **上一節的結論作廢**，改用建鏈那一支重做。

**二：套叠要有對位憑據。** 那兩條線的 x 量在**基準圖**上、色帶的 x 量在**毒化圖**上
（毒化 mip 0 會把法線整個換掉 ⇒ 兩張圖不可能同時看到線和尺）。
⇒ **報一個固定地標在兩張圖上的 x 偏差**（輪廓邊緣或不受法線影響的硬邊）。
1/16 帶寬約 98 px、判準是「邊界 vs 帶中間（約 49 px 外）」⇒ 幾個 px 不影響判決，
**但要量出來寫上，不要默認兩張對齊。**

**三：第三種結果先說。** 除了「落在邊界 ⇒ 讀數級方向」與「落在帶中間 ⇒ 排掉並留下 screen↔UV 對照表」，
還有第三種：**色帶顯示清楚、而那兩條線對不上任何可辨認的 u 結構**
⇒ 把每條線的 u 值**當成讀數記下來**（例如 u≈0.41、u≈0.48），不要因為「不是邊界」就丟掉 ——
下一輪查貼圖內容、UV 鏡射、切線手性時，那兩個 u 值就是要去看的位置。

## 一之八十五　兩條線落在 u 的 1/16 邊界上，而貼圖在那裡是平滑的

### 一、讀數（F 樹讀卡器含 `c80da88dc`，KK 卡走 installation，`MID_M_KKUTS`；提交 `97719c3bd`）

```
兩條竖線落在尺規帶邊界上，間隔正好 1/16
  c01：左 743..750 對帶邊 745..747    右 849..855 對 850..854
  c04：左 741..746 對 739..754        右 853..871 對 844..865
色帶是青|黃|藍；黃帶正好夾在兩線之間、以身體中線為中心；u=0.5 的紅線不在躯干上
帶號估計為 6、7（第 384、448 列）—— 帶號是估計，確定的只有「相鄰兩個帶邊界、間隔正好 1/16」
正控：① gn/gm 兩張貼圖 m0～m10 的 FNV 全變、textures=1  ② 尺規在畫面上看得到
兩趟都沒有丟圖；c01 這輪穿黑裤袜，只有上半身可比，四張同狀態
圖：F:\OpenKoikatsu\Saved\Tests\UvRuler1204\
```

**登記的預期（u≈0.41／0.48、不落在 1/16 邊界）被否證。**
> **一個被自己的預先登記判准否證的預期，比一個被證實的預期值錢** ——
> 它排除了「我們看到的是自己想看到的」。

### 二、這一則的核心不是附注：貼圖內容在那裡是平滑的

> 我們的 `_NormalMap`（1024²）逐列算相鄰 |Δ|：
> **384、448 以及全部 15 個 64 倍數列都沒有高於鄰列的台階**，ForMatCap 也沒有。
> ⇒ 「64 px 塊接縫」這條不成立。

⇒ **硬邊落在貼圖座標的一個邊界上，而貼圖內容在那裡沒有台階 ⇒ 那個不連續不在圖裡。**
⇒ 方向指向**網格／UV 那一層**：UV 圖塊接縫處顶点會裂開、兩側的法線／切線可以不同
⇒ 一條跟著貼圖座標走、對中線對稱、隨身體縮放的硬線，**而圖是平滑的正是預期。**

**這是候選，不是結論。** 它要 A 線那側的接縫清單來答。

### 三、一筆分離，它改變了「斑塊」這個詞指什麼

```
線外側的亮帶在 gn（毒化 _NormalMap）消失        ⇒ 線兩側的亮度差走 _NormalMap 這條路徑
腹部弧形、乳下的硬邊暗斑形狀不變，gm 裡也在     ⇒ 暗斑不來自 _NormalMap／_MainTex 的內容
ForMatCap 與無斑的 c03 是同一張                 ⇒ 也不是它的內容
（目視；那個矩形沒量噪聲底 —— B 線照實寫）
```
⇒ **這是兩個現象，不是一個：亮帶／竖線一組，暗斑另一組。**
**往後回報與文件都要分開寫，不要再用「斑塊」一個詞蓋住兩件。**

### 四、派下去的兩件

**B 線（按順序）：**

**一、上一格的遠景正控還沒做，而它決定上一格的結論算不算數。**
那一格列的正控是「FNV 全變 ＋ 尺規看得見」，那是**這一格**的。上一格（毒化 ForMatCap 的 mip ≥1
⇒ 在底內 ⇒ 對斑塊整條死）仍然缺一側：**CPU 端 FNV 只證明我們寫進去了，不證明 GPU 收到 mip≥1**。
做法：同一張被毒化的 ForMatCap（p1 狀態）拍一張必然採 mip>0 的取景（拉遠／明顯縮小的 k），
和同機位的 same 比。**看得到 ⇒ 那個否證密不透風；完全沒變 ⇒ 那個否證作廢。**
**不做這一筆，「斑塊只採 mip 0」是懸著的。**

**二、讓帶號自帶身分，不要靠估計。**
每一帶一個**唯一可辨認**的圖樣（16 種可分的顏色，或帶內 4 條短橫線的有無當 4 位二進位條碼），
再加**一條不對稱的參考記號**（只在 u∈[0,1/16) 畫一個獨一無二的記號，左右不會讀反）。
輸出那兩條線的帶號 b 與 b+1、對應像素列 `64b`／`64(b+1)`。**做完 u 值就是讀數而不是估計。**

**A 線（(B′) 落完並驗完之後；現成資料、純 CLI、不占 slot）：**

**列出 body mesh 上所有 UV 不連續的 u 位置 —— 一張清單，不是針對 384/448 的檢查。**
1. **UV 圖塊接縫**：同一個世界位置（或同一個原始顶点）被裂成多個顶点而 u 不同 ⇒ 那些 u 值
   （兩側各一），按 u 排序，**每一條帶上涉及幾個顶点**。
2. **左右鏡射**：同一塊貼圖是否被兩側共用；若是，**鏡射的接縫在哪個 u**。
3. **切線來源**：bundle 帶的還是我們重算的 —— **仍然只答「來源是哪個」**；
   若是重算的，再加一句**重算時手性（w 符號）是怎麼定的**。不要配機制。

> **為什麼是清單而不是去看那兩列**：帶號 6/7 是估計的
> ⇒ **一個估計出來的帶號會把 A 線送到錯的兩列，而「那兩列沒有接縫」會被讀成「接縫不存在」** ——
> 那正是「按名字猜出來的範圍，輸出 0 筆時和完整掃描長得一樣」的同一個坑。
> 清單不依賴 B 線那把新尺，兩邊做完再對；**清單上若恰好有一對接縫落在 1/16 的整數倍上，
> 那本身就是獨立的證據。**

### 桌上的狀態（更新）

```
竖線／亮帶   落在 u 的 1/16 邊界上（讀數，帶號待 B 線的自帶身分尺確認）
             貼圖內容在那裡平滑 ⇒ 不連續不在圖裡
             亮度差走 _NormalMap 這條路徑（目視）
             候選：UV 圖塊接縫／鏡射接縫處的切線不連續 —— 等 A 線的清單
暗斑         與竖線分開的另一個現象；不來自 _NormalMap／_MainTex／ForMatCap 的內容 ⇒ 零候選
「只採 mip 0」 懸著，等 B 線的遠景正控
(B′)          待 A 線落刀（守門：三元組相等 ＋ 冷讀暖讀）
```

## 一之八十六　(B) 落了，而它只達成忠實性條件的一半：剩下一次 row flip

### 一、A 線第一句話就是「它沒有達成結案條件」

```
[cold] body   _NormalMap          fnv=f7b9f3e35e21b933  bytes=4130457
[cold] body   _NormalMapForMatCap fnv=fa17bf46d3b26afb  bytes=4132742
[cold] OKTEXSET 0 role=body _NormalMapForMatCap filter=1 wrap=0,0 srgb=0 mip_policy=0
[warm] （四行逐字相同）
```
`fa17bf46d3b26afb` 正是那張 hash 表裡的**共同底**（rows-converted、不翻、不 gamma）⇒ **gamma 去掉了。**
而 body 仍是 `f7b9f3e35e21b933` ＝ 共同底 ＋ flip ⇒ **剩下的差別就是 flip，而它還在。**

> **而 A 線附的 Rust 守門是在 `flip_rows` 相同的前提下比的，所以它抓不到剩下這個分歧** ——
> 它把這句寫進了測試注解。**換成「(B) 已落、冷暖都驗過」就會被讀成兩邊一致了，而守門還是綠的。**

**裁定：(B) 保留，不改成 (B′)。** (B′) 的 `else` 分支傳 `!is_override`，
而 matcap 的 `is_override` 剛量到是 true、body 的**未量** ⇒ 兩邊仍可能不同
⇒ **換形式不會把 flip 修掉，只會多一次落刀。**

**但守門要補一條現在就斷言得到的：**
> 斷言 **`flip_rows(matcap_bytes) == body_bytes`**（逐位元）。

它今天就會過，而它把「剩下的差別恰好是一次 row flip」**釘成一個斷言** ——
任何**第三種**差別冒出來都會讓它紅。**「只差一次 flip」於是是被守住的，不是被記得的。**
等 flip 那一問裁完再收緊成相等。

### 二、「兩個落點必然相同」那條腿升級成讀數級

> ME 的貼圖快取用**位元的 CRC64（＋format＋mipmaps）**當鍵、只有一條載入路徑
> （`TextureContainerManager.cs:25-29`／`:40`／`:137`）
> ⇒ 同樣的 payload 位元**讓兩個 property 共用同一個 `Texture` 實例**。

這比「Unity 的設定長在貼圖上」更強：**它們是同一個物件**，不需要任何關於取樣設定的假設。
而且是從原作程式讀的，沒接協調者那句話。
`rt_sRGB=True` 的張力寫進 commit message 與程式注解並寫明為什麼不採信，沒有省掉。

### 三、「從來不是資料」的欄位 —— 今天最好的一條方法學

> body 那一行的 `srgb=false` 是儀器自己寫死的字面（`extract.rs:741` 傳 `false`），不是量到的。
> A 線據此開始推「兩個落點的 override 狀態不同，所以 flip 也不同」。

> **它不是印了舊值，它從來不是資料，而它長得和資料一模一樣** ——
> 比「印舊值」更難發現，因為**連「上一筆」都沒有**。
> 做法：**儀器印一個欄位之前，先確認那個值是沿著被測路徑流過來的，不是呼叫點補的；
> 補的就印 `(const)`。**

副產品（只報，不配機制）：**body 部件的 matcap 落點由 `accessories.rs:847` 那條路產生，
不是 `push.rs:537`**；那裡的值是真的 ⇒ **matcap 槽的 `is_override` 確實是 true**。
**而 body 的 override 狀態仍未量** —— 它是 flip 那一問的輸入之一。

### 四、flip 那一問重開，而裁決不能用「我們內部誰對」

原作兩個落點是**同一個 `Texture` 實例** ⇒ 原作不存在「兩個落點翻得不一樣」
⇒ **我們一定有一側是錯的**：(i) matcap 少翻一次／(ii) body 多翻一次。

B 線那筆（c04 NOFLIP mean 4.78、斑塊還在）**是關於斑塊的，不是關於忠實性的** ⇒ 沒答掉這一問。
A 線不自己選一側，對。

**裁決方式**：PNG 行序對 texture V 是我們自己的約定，拿它當基準會繞回來
⇒ **必須和原作比**，而且挑一個 **v 方向不對稱、且法線會明顯改變明暗**的特徵
（肚臍是凹的、乳下的皺褶、鎖骨下緣這一類）：同機位正交、同服裝同姿勢同光照，兩個臂各拍一張。
**判准先登記：那個特徵在原作上是「上緣亮下緣暗」還是反過來，拍之前先寫下來。**

### 五、快取逐一列出，而最危險的那個要端到端實測

```
memosnap::TEX（png_transform_cache.rs:31-37、OK_CARD_MEMO=tex）★
  這些 transform 的結果會錄進 OK 卡並從卡裡重播
  ⇒ 不改鍵，既有的 OK 卡會重播舊的 gamma 位元，這一刀在每張已轉好的卡上都長得像 no-op
  store_srgb 已加進 parameters ⇒ 舊條目對不上 ⇒ 重算（來源 png 在卡的 pack 裡）
  —— 而 A 線自己寫明「端到端沒實測，是從鍵的機制推的」
行程內 LRU（同鍵，已含新位）／SESSION_CACHE_REVISION 51→52 ＋變更清單第 52 條
runtime_normal_me_srgb_v1（不走這條）／.ok_cache.sqlite（不經這條 transform）
基礎庫 sources.okidx memo：23 個 memo 點、18 個查詢，0 個和法線相關 ⇒ 不需 refresh
```

**`memosnap::TEX` 那一筆必須實測**，因為失效模式正是最怕的那種：**這一刀在每張已轉好的卡上
都長得像 no-op，而我們手上那 12 張正是已轉好的卡。**
做法：拿一張**落刀前就轉好的** OK 卡（不要重轉），用新 exe 開它，dump 兩個落點的 fnv。
```
matcap 是 fa17bf46d3b26afb（新值）⇒ store_srgb 進 parameters 真的讓舊條目對不上 ⇒ 對既有卡生效
還是舊的 gamma 位元            ⇒ 這一刀對所有既有卡都是 no-op ⇒ 另立一條（改鍵？要求重轉？）
```
**而「逐一列出而不是點名一個」正是協調者上次犯錯的反面。**

### 六、順序

1. 驗證鏈跑完 → 加上 `flip_rows(matcap) == body` 那條斷言 → 提交
   （寫明「不是斑塊的成因（已量測，附 B 線三行讀數）」與「E 樹已落，F 樹未併」），不 push。
2. **`memosnap::TEX` 的端到端**（拿落刀前轉好的卡用新 exe 開）。
3. **列出 body mesh 上所有 UV 不連續的 u 位置**（圖塊接縫的 u ＋ 涉及幾個顶点、
   左右鏡射的接縫 u、切線來源是哪個 ＋ 若是重算的手性怎麼定）。
   **第 1 件（逐列掃）已經由 B 線那一輪答掉，不必再做。**

## 一之八十七　遠景正控：一個臂必須是被檢查那一格的同一個取景

B 線登記的做法（地標對位已量：腰腿 y520..900 偏差 0～1 px、上身 ≤2 px；
torso 近景 base／same → 正交寬 280 連拍 A、B → 560 連拍 A、B → 在 560 毒化 ForMatCap mip≥1 拍 p1
→ 切回 280 拍 p1），**預測是「280 與 560 的 p1 對同寬 B 都會明顯高於各自的底，560 更明顯」。**

**而那個預測一旦成真，若 280 就是上一格那個機位，它不是正控通過，是和上一格的結論直接衝突。**
上一格量的是 `--ref KKShotCoord12 --k 980` 的 torso，結論是「在底內」。

**兩件要補：**
1. **第三個臂用上一格那個機位本身，逐字同參數**，不要用「正交寬 280」當它的替身 ——
   不是同一個取景就檢查不到上一格；是同一個就用原來那組參數，讓兩趟能直接並排。
2. **三種結果先登記，不要只登記兩種：**
```
560 發火、上一格那個機位在底內   ⇒ 上傳到得了 GPU 而那個取景真的只採 mip 0 ⇒ 上一格密不透風
兩個取景都發火                   ⇒ 和上一格的讀數衝突 ⇒ 不要挑一邊，去查兩趟之間差了什麼
                                   （建置？卡？串流／all_resident？毒化範圍？）
                                   查到底之前寫「衝突，未解」，既不成立也不作廢
兩個都在底內（而 FNV 顯示資料真的改了）⇒ 毒化沒到 GPU ⇒ 上一格的否證作廢，改用建鏈那一支重做
```
**第二種是最要緊的那一個** —— 「大概是因為遠一點所以更明顯」聽起來很合理，
而它正是「守門響了不要先替它找一個聽得通的理由把它關掉」會出事的地方。

另：洋紅在 matcap 上的可見度本身未知（matcap 的貢獻被 weight × `_MatCap` 乘過）
⇒ **「560 也只有一點點」要用數字和底比，不要用「看起來有沒有偏紫」判；
而每一個寬要有自己的底，不要沿用別的寬的。**

## 一之八十八　協調者兩筆錯，第二筆會讓那一刀在五張卡上變成 no-op

### 一、「raw／無紀錄」是寫錯的，而它正是規矩明文禁止的組合

規矩原文：**把 encode 拿掉卻留著 `srgb=1`，UE 就會對一份從來沒被 gamma 編碼的資料做 de-gamma
—— 比原來更錯。** 而協調者上一節寫的「(B′) 會讓 matcap 也變成 raw／**無紀錄**」是同一個錯的另一面：

```
body   → KKRuntimeMaterial.cpp:306  Linear=true   （缺紀錄 ⇒ 線性，所以 body 無紀錄沒事）
matcap → :302 泛用 shader_textures 回圈 Linear=false（缺紀錄 ⇒ sRGB）
         ⇒ 存 raw 而槽說 sRGB ⇒ UE 對一份從沒 gamma 編碼的資料 de-gamma
```

> **「無紀錄」不是中性的，它繼承呼叫點的預設，而那個預設在兩個落點上不同** ——
> 協調者把它當成一件事。
> ⇒ **這一對是三件，不是兩件：存的位元、我們寫的旗標、以及我們不寫時哪個呼叫點的預設適用。**

A 線實作的是 raw ＋**明寫** `srgb=0`／`mip_policy=0`，對。

### 二、協調者拿一個讀程式形狀得到的範圍當裁決理由，而它漏掉那五張卡

協調者寫「範圍小得多（只有 `:525` 那個 `matches!` 的三個 slot，不碰 `accessories.rs`）」
並把它當成選那一刀的理由之一。

**量到的（寫入者標籤，不是讀程式形狀）**：
那行 `role=body name=o_body_a _NormalMapForMatCap srgb=true` 的來源是 **`accessories.rs:847`**
（`push.rs:537` 與 `extract.rs:741` 傳的都是字面 `false`，只有 `accessories.rs:847` 傳真值），
而 `accessories.rs:829-831` 那個回圈的條件是**「材質是 KKUTS／KKUSS」就跑 `KKUTS_EXTRA_TEXTURE_SLOTS`，
不限配件** ⇒ body 也走它。

⇒ **按協調者寫的範圍落刀，五張有斑塊的卡的 body matcap 落點一行都不會改。**
⇒ **而一個 no-op 在那些卡上長得和「改了但沒用」一模一樣。**

> 這比「掃描範圍猜錯」嚴重一級：**那個範圍是裁決的理由。**
> ⇒ **協調者拿一個「範圍」當裁決理由時，那個範圍必須是量到的。** 量到的形式是**寫入者標籤**。
> 而 `accessories.rs:841-846` 自己的注解早就記著這一層以前在儀器裡看不見、
> 於是「開關到不了任何地方」是從一個不完整的儀器得出的 —— **同一個地方咬過兩次人。**

**A 線實際落的範圍是對的**：按 slot 家族（`is_matcap_normal_slot`）在三個站
（`push.rs:527`、`accessories.rs:839`、`head_body.rs:247`）一致 ——
比協調者的 (B′) 寬、比 (A) 窄，而且是讓兩邊成為同一對。**採納，不再動。**

### 三、它踩到一個既有守門，而沒有用聽得通的理由把它關掉

`clothes_texture.rs:1529` 的 `the_me_override_srgb_arm_reaches_overrides_only` **FAILED**。

> 它的名義主張是「`OK_ME_NORMAL_SRGB` 的臂是關著的」，
> 而比較對象是 `normal_map_stored_png`（**無 slot ⇒ gamma 那條表示法**）。
> **那個比較對象是一個代理，而這個改動讓代理失效，不是讓主張失效。**

A 線把比較對象換成**同一個 slot、`me_override=false`** 的輸出（它名義上那件事本身），
並做反面測試證明沒把它弄啞：
```
arm OFF（預設）            → ok
OK_ME_NORMAL_SRGB=matcap   → FAILED（同一個斷言、同一句訊息）
```
**是量到的，不是論證。** 注解寫明「2026-12-04 起跨 slot 比較不再等價」以及為什麼這個斷言仍然有牙。

> 規矩：**一個守門的比較對象可能是一個代理；改動讓代理失效不等於讓主張失效，而兩者長得一樣**
> ⇒ **把斷言改寫成它名義上那件事本身，再反面測試一次證明它還抓得到。**

另：上一趟驗證鏈在 STEP3 停住 ⇒ **UE 兩個目標根本沒跑**，而只看結束碼的包裝指令看不出來
—— 既有規矩的又一次命中。

### 四、順序（加一件）

1. 驗證鏈跑完（**讀每一步自己印的那一行**）→ 加 `flip_rows(matcap) == body` 斷言 → 提交，不 push。
2. **`memosnap::TEX` 的端到端**（落刀前轉好的卡、新 exe 開、dump 兩個落點的 fnv）。
   **現在更要緊** —— 協調者剛剛才差點讓一刀在那五張卡上變成 no-op，而 memo 重播是另一條同樣的路。
3. **UV 不連續的全清單**（不是查那兩列）。
4. **新加：把「寫入者標籤」固定成常設的 `OK_TEXSET` 輸出** ——
   既然 `accessories.rs` 這一層已經兩次因為儀器看不見而誤導人，就讓它不要再隱身：
   **每一個 `runtime_textures` 條目印出寫入站的名字。** 成本接近零，
   而它擋掉的是「我以為那個值是從那條路來的」這一整類。

**flip 那一問**在 B 線手上兩件做完後派，裁決方式已定（和原作同機位正交、挑 v 方向不對稱且法線會
明顯改變明暗的特徵、判准拍前先登記）。A 線不自己選一側，對。

## 一之八十九　`memosnap` 那個警報撤回，而那個實驗是協調者設計壞的

### 一、重播預設關，所以那個 no-op 風險默認不存在

```
memosnap::replay_kinds()：std::env::var("OK_CARD_MEMO").map(parse_kinds).unwrap_or(0) ⇒ opt-in，預設關
get(kind,key)（:39）：先讀 SEED，seed.as_ref()? ⇒ 沒裝 seed 就直接 None，而裝 seed 由那個環境變數閘住
⇒ 一般開卡（讀卡器、CLI）從來不重播卡裡的 memo
```
A 線自述：**它看到 `get`／`put` 是無條件呼叫的，就沒去查 `get` 自己有沒有閘門。**

**而那個端到端實驗是協調者設計壞的：**
> 它會量到「新值」，然後被讀成「鍵的改動生效了」，
> **而真正的原因是重播根本沒開** —— **兩種原因給出同一個讀數，實驗分不開它們。**

⇒ 規矩（下令的那一側）：**派一個端到端之前，先確認被測的那條路徑在被測的那個組態下會執行；
答不出那條路徑跑不跑，就先派那一問。**
這和「毒化量出畫面沒變時，先證明開關在被跑的那條路徑上」是同一條，
只是這次是**協調者派人去量一條沒在跑的路徑**。

**因果也講正了**：真正擋住它的是 **revision bump ＋ 重播預設關**，
`store_srgb` 進 parameters 是多一層保險 —— 協調者原本講反了。

**那條沒釘的腿給一個有界的預算**（理由不是為這一刀，是**我們自己就是會帶 `OK_CARD_MEMO=tex`
跑效能量測的那群人**，而「靜悄悄拿到舊位元」正是今天咬過我們好幾次的那一類）：
找裝 seed 的那一行，答「開卡鍵（含 `SESSION_CACHE_REVISION`）有沒有進 memo 的 key」。
掃一個**說得出範圍**的集合（`memosnap` 全部呼叫點、`OK_CARD_MEMO` 全部出現處），
**找不到就寫「我掃過的範圍是 X，這個範圍裡 0 筆」並停手**，不要為它擴大搜索。

### 二、切線那一筆是最乾淨的一個關門，而它附帶一個會傳染的缺陷

```
來源：bundle 授權的（mesh_decode.rs:816 decode_tangents、:1028-1029 source_tangents／authored_tangents）
      Rust 側沒有重算 fallback（其餘 tangents.push 全是 morph／hairdeck／測試）
手性：來源的 w 原樣傳 —— FProcMeshTangent(OkToUeDir(T[0],T[1],T[2]), T[3] < 0.f)
      四個站：KKPreviewActor.cpp:7243/8784/9137/9392
而原樣傳是對的：OkToUeDir 是 (X,Y,Z)→(−X,Z,Y)，det = +1（兩次反射合成旋轉）⇒ 保持定向
⇒ TBN 手性不變 ⇒ 「手性在座標轉換處翻掉」這條候選關掉了，是讀數不是推論
```

**附帶立案**：`KKPreviewActor.cpp:431` 的注解寫「The Unity->UE basis change is a reflection」
—— **那句是錯的**（det=+1 是旋轉），而它的括號 `M^-T == M` 對任何正交矩陣都成立、
**根本不支持那句話**。
> **一個給了錯理由的正確程式會傳染**：下一個人會拿那句錯理由去推別的東西，
> 而程式一直是對的、**所以永遠不會有測試響。**
單獨立案改注解，把正確的理由寫上去（det=+1、兩次反射合成旋轉）。

### 三、一筆歸屬更正，而它是同一條規矩的另一側

「逐列掃 384、448 與全部 15 個 64 倍數列都沒有台階」是 **B 線量的（`97719c3bd`）**，A 線只是轉述，
而**協調者收的時候把它記成了 A 線的讀數**。
> **轉述的人帶了來源，收的人也可能把來源丟掉** —— 「經轉述的判斷要帶來源」這條規矩有**兩側**。

### 四、`89f4c27a1` 的兩條新守門

```
matcap_normal_landing_stores_what_the_body_landing_stores
  位元相等 ∧ 槽 srgb／mip_policy 為 0
  自帶反面測試：gamma_encoded 是同一支函式用非 matcap 槽算出的改前輸出，assert_ne! 通過
  ⇒ 這個檢查在舊行為上會 FAIL
the_two_normal_landings_differ_by_exactly_one_row_flip
  把「剩下的差別恰好一次 flip」釘成斷言；比的是解碼後的像素，不是 PNG 位元
  （不把編碼器的決定性混進斷言）⇒ 第三種差別出現就會紅；flip 裁完再收緊成相等
舊守門 the_me_override_srgb_arm_reaches_overrides_only：代理失效、主張沒失效（見上一節）
```
驗證：`may-build` go／兩個 `cargo check` exit 0／`test result: ok. 632 passed; 0 failed; 565 ignored`／
`GAME_EXIT=0`／`EDITOR_EXIT=0`／ALLDONE；冷讀暖讀兩趟 `srgb=0 mip_policy=0`、
matcap fnv 都 `fa17bf46d3b26afb`。
**而上一趟的背景工作回報 exit 0、它的 `STEP3_EXIT=101`、UE 兩個目標根本沒跑**
—— 「包裝指令的結束碼是最後一步的」那條規矩的現成實例。

### 五、UV 清單的問法要改一句，不然它答不完這一案

切線那條讀數有一個後果：
> 接縫在**原作那側也存在**（同一個 mesh、同一份 UV、同一批授權切線）
> ⇒ **一條接縫本身解釋不了「我們和原作不同」。**

按「一條候選要同時講兩件：(a) 我們與原作有分歧、(b) 與症狀相關」——
一對落在 u=k/16 的接縫**只給了 (b)**。所以那份 dump 除了「接縫在哪」，還要答 **(a)**：

1. **我們有沒有把來源拆開的顶点焊回去**（weld／dedup／按位置合併）——
   接縫處來源是裂開的，而任何按位置去重都會把兩側的不同切線合成一個。
2. **有沒有任何一步跨顶点平均或重新正規化切線／法線**（`rig.rs`、`placement.rs`、`skel_export.rs`
   那一帶，含 `remap_part_to_body`）。
3. **接縫兩側的授權切線差多少** —— 來源兩側本來就差很多 ⇒ 那條線在原作上也該看得見，
   而 B 線說原作沒有；來源兩側差不多 ⇒ 那條線不可能來自授權切線。
   **兩種結果都會把方向定下來，而它最便宜，建議先印。**

**順序**：1 UV 清單（含上面三問）→ 2 seed 的有界搜索 → 3 `KKPreviewActor.cpp:431` 立案。
flip 那一問等 B 線兩件做完後派；A 線不自己選側。

## 一之九十　那個實驗在我們手上的卡上量不到任何東西，所以沒跑

### 一、三層閘門，兩層是新量到的

```
(1) 卡裡根本沒有 memo 集：memo 存在 PNG 的 okMm chunk（cardbake.rs:15）
    手上五張改動前的 OK 卡（2026-11-04）：
      CrowdAPNG/C006 · C009 · C024 · C067、Demo/Male01
      okMm=False（五張全部）  okBk=False  okLc=True
    ⇒ 沒有一張帶 okMm ⇒ 沒有東西可重播（memo 要 ok-card-bake --memo KINDS 才會錄進去）
(2) 重播是 opt-in：replay_kinds() 在 OK_CARD_MEMO 未設時回 0，get 先讀 SEED、沒裝 seed 直接 None
(3) 鍵建構這一腿現在從程式路徑確認了（上一節只是模組說明）：
    cardbake.rs:166-172 的 load_kind 以**開卡快取鍵**字串取條目（read(payload, Some(key))），
    另外若 zipmod fallback identity 變了也作廢；開卡鍵帶 SESSION_CACHE_REVISION（oklib.rs:1701）
    ⇒ 51 時代的條目在 52 的開卡下取不到
```

### 二、所以協調者派的那個實驗**看起來會像一次通過**

> 拿一張改動前的卡用新 exe 開、看到 matcap 是新值 ⇒ 那個「新值」同時和三件事相容：
> **重播預設關／這張卡沒有 `okMm`／鍵的改動生效。**
> **三個原因給出同一個讀數，實驗分不開它們。**

> **「會安靜給出通過外觀的通道」有一個位置是我們自己設計的實驗** ——
> 不在工具裡、不在額度裡，在實驗設計本身。

**要真正測它得先造出可測狀態**：用 `ok-card-bake --memo tex` 在**改動前的程式**上錄一張卡
（現在不行，exe 已經是改後的），再用新 exe 帶 `OK_CARD_MEMO=tex` 開
⇒ 成本是另開一棵樹或回退一次建置。
**裁定：不造。** 兩種結果都不改變我們接下來做什麼，而三層閘門裡有兩層是量到的。

**殘餘風險照這個格式落檔：**
> 帶 `OK_CARD_MEMO=tex` 開一張**用 `ok-card-bake --memo tex` 在 2026-12-04 之前的程式上錄過**的卡，
> 才可能拿到舊的 matcap 位元。手上五張都沒有 `okMm`（量到），而開卡鍵帶 `SESSION_CACHE_REVISION`、
> 51 時代的條目在 52 的開卡下取不到（從程式路徑確認）。
> **第四層（`store_srgb` 進 parameters）未實測。**

⇒ 下一個人看到的是「哪一腿量過、哪一腿沒量、要踩到它需要哪幾個條件同時成立」，不是一句「已驗證」。

### 三、A 線把因果連續精確三次，而那個形狀比一次改對更有用

```
第一次：「最危險的一個：既有的 OK 卡會重播舊的 gamma 位元」
        —— 從 png_transform_cache.rs:31-37 的無條件 get／put 讀出來，三層閘門一層都沒查
第二次：重播預設關 ⇒ 真正擋住它的是 revision bump ＋ 重播預設關，store_srgb 是多一層保險
第三次：卡裡沒有 okMm（量到）＋ 鍵建構從程式路徑確認 ⇒ store_srgb 是第四層，擋住它的是前三層
```
**每一次都說清是哪一腿新量到的** —— 撤回要分層，而分層就是這樣長的。

### 四、第 4 件提前，和第 3 件同一次編譯

第 3 件（UV 清單）本來就要編一次，第 4 件（寫入者標籤）很小，
**一起做的直接好處是第 3 件那份 dump 自己就帶著真的 file:line** ——
否則會拿一份「站名靠人讀」的 UV dump 去下結論，而那正是今天咬過兩次的那一層。

A 線提的 `#[track_caller]` ＋ `Location::caller()` 比手打站名好：
> **一個手打的站名本身就是一個等著發生的「從來不是資料」欄位。**

**技術陷阱**：`#[track_caller]` **只給最近一層呼叫者** —— setter 外面再包一層 helper，
標籤就指到 helper 而不是真正的寫入點 ⇒ **整條包裝鏈每一層都要加**，
並反面測試：從兩個不同的站各寫一次，確認印出來的 file:line 真的是那兩個不同的地方。

### 五、第 3 件的四問，第 3 問先印

```
3. 接縫兩側的授權切線差多少   ← 最便宜，兩種結果都定方向，先印
   （差很多 ⇒ 原作也該看得見，而 B 線說原作沒有；差不多 ⇒ 那條線不可能來自授權切線）
1. 接縫在哪（u ＋ 每條帶涉及幾個顶点）
2. 我們有沒有把來源拆開的顶点焊回去（weld／dedup／按位置合併）
4. 有沒有任何一步跨顶点平均或重新正規化切線／法線（rig.rs、placement.rs、skel_export.rs、
   含 remap_part_to_body）
```
**那份 dump 的每一個「沒有」都要帶一個同一把尺量到的非零**
（例如「焊接：0 處，而同一個掃描在 X 處找到按位置重合但 UV 不同的顶点共 N 個」），
不然「沒有焊接」和「掃描沒裝上」長得一樣。

## 一之九十一　(a) 的兩問不用編譯就答完，而兩問都是 0 筆

### 一、焊接／按位置去重：身體算繪路徑上沒有

```
全樹 fn .*(weld|dedup|merge_vert|unique_vert|coalesce) 只有兩個：
  lowpoly.rs:499（呼叫點 :736/:798/:1329/:1411）—— 百人房間的低模，不是讀卡器的身體
  vertcolor.rs:209 —— vertcolor:: 的呼叫者只有 cloth_refine.rs（布料細分）與
                      ok-vertex-color-card.rs（另一支 CLI）⇒ 不在讀卡器身體路徑上
近似命中各自說清為什麼不算：
  cloth_px.rs:662-679 的 WELD=3.0e-4 焊的是布料粒子（注解自己寫「UV seams, the double-sided copies」）
  push.rs:776 的 DEDUP 是 mesh 層級（多個 renderer 共用同一個 mesh），不是顶点層級
```

### 二、跨顶点平均／重新正規化：`rig.rs` 與 `placement.rs` 根本沒碰切線

```
範圍：rig.rs、placement.rs、skel_export.rs，模式 tangent 與 normalize|normalise
  rig.rs          lines=604   fn=5    tangent=0   normalize=0
  placement.rs    lines=839   fn=30   tangent=0   normalize=0
  skel_export.rs  lines=1249  fn=60   tangent=17  normalize=5
fn 那一欄是活性證明（grep 真的讀到了這三個檔，0 不是檔名打錯）
```
`skel_export.rs` 有，但不是跨顶点：`lbs_dirs`（`:162-182`）的
`acc[c] += transformed[c] * w[k]; sum += w[k]` 平均的是**該顶点自己的四個骨骼權重**（標準 LBS），
**逐顶点** ⇒ 同位置同權重的兩個顶点得到同一個結果 ⇒ **它自己產生不出接縫的不連續**；
而且 `skel_export` 是 Unreal 資產匯出那條路，不是讀卡器的即時路徑。
`cloth_refine.rs:112` 的 `lerp_tangents` 是細分中點的內插（布料），也不是跨接縫平均。

⇒ **在上述範圍內，我們在接縫上沒做原作沒做的事** ⇒ 接縫只給了 (b)、拿不到 (a)
⇒ 「接縫 ＋ 我們的某個操作」這條鏈少了中間那一環。

### 三、A 線自己說出範圍的洞，而它的解法比擴大掃描好

> 我掃的三個檔沒涵蓋 C ABI 那一側與 `push.rs`／`entries.rs`，這是我自己範圍的洞，
> 先說出來而不是等它咬人 —— 所以同一次編譯多印「**我們送給 UE 的 TBN**」。

> **掃描範圍有洞時，量輸出比擴大掃描便宜，而且更完整：**
> **一份輸出 dump 涵蓋每一條路徑，不管那條路徑有沒有被命名**，
> 而擴大掃描只能涵蓋想得到的檔名 —— 今天已經兩次被「按名字猜出來的範圍」咬過。

⇒ **接縫兩側同時印授權值與送出值，兩者一比就是 (a) 在不在的直接讀數。**

### 四、協調者改了 A 線對第 3 問那兩個分支的框架

A 線寫「兩種結果都指向『不在授權切線這一層』」。
**若真是這樣，那個結論不用量就成立了**（兩個分支同一個結論 ⇒ 論證已給出答案
⇒ 按「兩種結果都不改變決策的量測不值得花成本」，這一問該跳過）。而實際上：

```
兩側差很多 ⇒ 那條線在原作上也該看得見，而 B 線說原作沒有
             ⇒ 不是「不在這一層」，而是一條 (a) 線索：原作有某個東西把它壓掉了，我們沒有
             ⇒ 要問的是「原作在接縫上做了什麼」，一個有方向的問題
兩側差不多 ⇒ 那條線不可能來自授權切線 ⇒ 這一層關掉
```
⇒ **分支一給一條 (a) 線索，分支二關掉一層。兩個分支的下一步不同，所以值得量。**
**但不要帶著「反正都指向別處」的預期去讀它** —— 那會在分支一出現時把一條線索讀成一次關門。
**判准登記：兩側的差值要印具體數字（角度差、`w` 符號是否相反），並先寫下「多大算差很多」。**

### 五、同一次編譯要印的三樣，以及每個「沒有」的活性證明

1. UV 不連續全清單：按 u 排序的接縫位置 ＋ 每條帶涉及幾個顶点。
2. 接縫兩側的**授權切線**（xyz＋w）與**我們送給 UE 的 TBN**（切線 xyz＋w、法線），同一批顶点並排。
3. 寫入者標籤（`#[track_caller]`，整條包裝鏈每層都加，反面測試兩個不同的站 file:line 真的不同）。

```
「焊接：0 處，而同一個掃描在 X 處找到按位置重合但 UV 不同的顶点共 N 個」
「授權與送出的 TBN 不同：0 個顶点，而同一個比較在全身 M 個顶点上跑過」
```
**而若「按位置重合但 UV 不同的顶点」本身是 0 個，那更要緊：
那表示這個 mesh 在我們手上根本沒有 UV 接縫，整條方向當場死掉** —— 也是一個乾淨的結果。
**先印這一筆，它最便宜。**

## 一之九十二　遠景正控落在第一種結果：上一格的否證密不透風

### 一、讀數（F 樹讀卡器，KK 卡走 installation，`MID_M_KKUTS`，c01／c04 各一趟，沒有丟圖）

```
駐留：ForMatCap never_stream=1、streamable=0、gpu_resident=11
      毒化後在近景與 560 各只讀一次，m1～m10 的 FNV 和毒化後那組逐字相同
      ⇒ 「切相機會刷掉毒化」這個混淆整條不適用
同一取景：相機切回原值（69.619／73.960）後近景 A 對 base
      c01 0.087／0.31、c04 0.090／0.37 ⇒ A-vs-A 級，取景相同
近景（上一格那個取景）：c01 底 0.084／0.30，p1 0.085／0.37
                        c04 底 0.086／0.28，p1 0.087／0.33   ⇒ 都在底內
                        （c01 的 worst 在矩形角落 (1178,202)，不在身體上）
560：c01 底 0.114／0.27，p1 0.247／16.65
     c04 底 0.117／0.27，p1 0.237／17.99   ⇒ 放大差異圖上變化全在皮膚（手臂、躯干、腿）
```

⇒ **登記的第一種結果：560 發火、上一格那個取景在底內**
⇒ **「斑塊那塊只採 ForMatCap 的 mip 0」的否證密不透風。**

> **同一把尺、同一張貼圖、同一次毒化，兩個取景一個發火一個不發火** —— 這一格能有的最強形式。

**而「先印 `never_stream`」那一步果然省掉一半工作**（混淆整條不適用），
**而 B 線沒有因為它就跳過確認** —— 仍在兩個取景各只讀一次比對 FNV。

### 二、第一趟那個 280 的讀數不是衝突，要寫明白

```
第一趟 280：c01 0.163／11.4、c04 0.145／8.6（對底 0.11／0.29）⇒ 發火
而上一格那個取景的正交寬是 69.619
```
⇒ **280 比它寬四倍，採到 mip>0 是預期的，和「69.6 那個取景只採 mip 0」完全相容。**
**不寫這一句，下一個人看到「280 有、近景沒有」會以為我們挑了對自己有利的那個。**
（那一趟切相機後沒重讀 FNV，不過 `never_stream=1` 已經涵蓋。）

### 三、自帶身分的尺：一個改進把對位那一步整個去掉

B 線打算主讀畫在 **`_MainTex`** 上的尺，而那帶來一件它沒寫出來的好處：

> **毒化 `_MainTex` 不動法線 ⇒ 那兩條竖線（法線路徑產生的明暗）應該還在同一張圖上**
> ⇒ **尺和線可以出現在同一張圖裡**
> ⇒ 「線的 x 量在基準圖、帶邊的 x 量在毒化圖」這一步、以及地標偏差那一整套，**都不需要了。**
> **沒有對位，就沒有對位誤差。**

判讀順序（fallback 先登記，不要臨場改）：
1. 在**那一張**（`_MainTex` 畫尺、法線原樣）圖上找那兩條竖線，用 **4 位條碼**讀出各自落在哪一帶
   （**不要數帶**）。
2. 線在畫了尺的圖上看不見了（例如灰底把對比吃掉）⇒ 退回叠拍 ＋ 已量好的地標偏差。
3. `_NormalMap` 上那張同趟叠拍、只當輔助。

**拍法與預測（已登記）**：16 帶，偶數淺灰／奇數深灰背景，第 0 帶黃底（不對稱參考）；
帶中央每 1/16 v 一組 4 格，由上到下 bit3→bit0，紅=1、藍=0。**預測 b=6、像素列 384／448。**

**拍完先只讀條碼、不要先去對 384**：條碼給出的 b 才是讀數，384 是上一輪估計的產物。
**不一致時以條碼為準，並把「上一輪的估計偏了幾帶」寫出來** ——
那一句本身就是「數出來的座標是估計」那條規矩的實例。

## 一之九十三　UV 接縫清單：那個二分是協調者和 A 線一起登記錯的

### 一、二分的第一支從一開始就不成立

登記的是：授權切線兩側差很多 ⇒ 那條線在原作上也該看得見；差不多 ⇒ 不可能來自授權切線。

```
量到的（c01 body，846 條 u 接縫）
  authored_tangent_worst_deg  min=0.02  max=179.67  mean=65.63
  deg > 60 : 392/846     deg < 5 : 110/846
```

> **「差很多」在 UV 接縫上是正常的，不是異常**：接縫兩側的顶点帶不同的 UV，
> 各自的切線框架本來就該不同，而每個三角形用自己那一側的切線 ⇒ **原作照樣畫得對。**
> 只有當某一步把兩側平均起來時它才會現形，而那樣一步在掃過的範圍裡是 0 筆。

⇒ **這個讀數不裁任何東西。**

**而協調者那一半要認得更重**：A 線寫「差很多 ⇒ 原作也該看得見」，
協調者把它**升級**成「那是一條 (a) 線索：原作有某個東西把它壓掉了」——
**不只接受了那個二分，還替它的第一支配了一個機制**，正是這個專案最常犯的形狀。

```
一個二分要兩支都成立，否則它只是看起來像預先登記。
把「數值很大」當成「異常很大」，而沒問「這個量在正常情況下該是多少」—— 先問正常值，再判異常。
```

### 二、A 線自己抓住的鏡射誤讀

> 我是按**位置**分組的，而左右兩半身體在**不同位置**（x 與 −x）
> ⇒ **鏡射的兩側根本不會被分到同一組。**

那些 `lo≈0.37..0.39／hi≈0.59..0.61`（中心 ≈0.49）其實是**同一個位置**上的兩個顶点帶 0.38 與 0.60
⇒ **一條 UV 島邊界**（一個島在 0.38 結束、另一個在 0.60 開始），**不是左右鏡射。**

⇒ 鏡射要另一個測法（比對 `(x,y,z)` 與 `(−x,y,z)` 的 u 是否相等）。**寫成未答，不是答了。**

> **一份 dump 的分組鍵決定它能答哪些問題；換一個問題通常要換一個分組鍵，
> 而「看起來答了」最危險** —— 數字是真的、形狀也像，只有「這些數字是按什麼分到一起的」不對。

### 三、清單本身（每一部件印總數當活性證明與分母）

```
OKUVSEAM parts=22
OKUVSEAM 0 role=body name=o_body_a verts=9048 positions=7768 u_seams=846
          w_sign_disagrees=98 tangents=authored
OKUVSEAM 1 role=head name=cf_O_face verts=2695 positions=2571 u_seams=92 w_sign_disagrees=2
（其餘 20 個部件都在，頭部多數 0 條；頭髮 404～659 條）

98/846 條身體接縫的切線 w 符號兩側相反（涉及 210 個顶点），而在 u 上集中：
  u ∈ [0.5625, 0.6250)  53 條  115 顶点   ← 9/16 ~ 10/16
  u ∈ [0.0625, 0.1250)  20 條   40 顶点
  u ∈ [0.6250, 0.6875)  13 條   27 顶点
  u ∈ [0.0000, 0.0625)  12 條   28 顶点
```
完整清單（3914 行，每條含 u 範圍、px1024、顶点數、切線夾角、`w` 符號是否一致）在
`C:\Users\Damody\AppData\Local\Temp\claude\57e1b8d39d9ee9b0\155e0713-bb43-43dc-ad56-63abb153cd3e\scratchpad\texset\uvseam_c01.txt`。
**解析腳本 regex 不中會 throw、不退回 0** —— 不讓工具壞掉長得像「沒有資料」（12-02 那條規矩，主動做的）。

### 四、這一則最有用的一句，而它改掉了下一步的判准

> 846 條在 u 上分布很廣，照 ±12px 查 0.375 附近有 4 條、**全是 `w_same=True`**
> ⇒ **「0.375 附近有接縫」本身不具鑑別力。**

> **一個到處都有的特徵，和症狀位置「對上」不算證據 —— 要先算基率。**

⇒ **判准現在就改**（因為 B 線的條碼一讀出來，我們天然會去問「那一帶有沒有接縫」，而答案幾乎一定是
「有」）：不是「那一帶有沒有接縫」，而是
**「那一帶的接縫有什麼是別的 846 條沒有的」**（`w` 符號相反、顶点數特別多、兩側 UV 跨度特別大…）。
每條的屬性都已印出，所以這一問不必再編譯。

同理，那 98 條 `w` 符號相反的集中在 `u∈[0.5625,0.625)` ——
**在鏡射 UV 上兩側手性相反本來就是預期**，所以在鏡射那一問做完之前，
**那 98 條既不是候選也不是正常，是未判**；而它們**不在 B 線估計的 6／7 帶上**。

### 五、順序換一件：輸出比較排到最前

A 線列的是 鏡射 → 補範圍的洞 → seed → 立案。**協調者把「補範圍的洞」提到第一**，
而且用上一節裁好的辦法 —— **量輸出，不要擴大掃描**：

> **接縫兩側的「授權切線」與「我們送給 UE 的 TBN」並排，逐顶点比。**

這份 dump 目前只印了 `authored_tangent_worst_deg` 與 `tangents=authored`，**送出值那一半沒有**，
而它正是 (a) 的直接讀數，**涵蓋每一條路徑，不管 C ABI／`push.rs`／`entries.rs` 有沒有被命名。**
```
授權與送出逐顶点相同（帶分母：全身 M 個顶点都比過）⇒ (a) 在這一層不存在，UV／切線整條收起來
有任何一批不同                                      ⇒ 那就是 (a)，並直接給出哪些顶点、差在哪一個分量
```
**然後**才是鏡射（便宜）→ seed 的有界搜索 → `KKPreviewActor.cpp:431` 立案。

**提交**：連同 `OK_TEXSET` 的寫入站常設化一起（純 log、預設關、無行為改動）；
寫入站那一筆要有反面測試 —— **從兩個不同的站各寫一次，確認 file:line 真的是那兩個不同的地方**
（整條包裝鏈每層都要 `#[track_caller]`，否則標籤指到 helper）。

## 一之九十四　兩行 hash 關掉切線這一層（到 ABI 為止），而 ABI 之後未量

### 一、讀數

```
OKTBN-SRC name=o_body_a verts=9048 tangents=9048 fnv=5b68326dc391b9fd   ← bundle 解碼處
OKTBN-OUT 0 role=body   name=o_body_a verts=9048 tangents=9048 fnv=5b68326dc391b9fd ← ABI 邊界
```
**逐位元相同，兩端筆數都是 9048（非零）** ⇒ 不是空陣列的空洞真理
⇒ **身體的切線從 bundle 到 ABI，中間沒有任何一條路徑碰過它** ——
**「每一條路徑」，不是「我命名過的那幾個檔」。**

活性證明：同一趟有五行 `OKTBN-SRC name=o_body_a`，顶点數 2479／6823／8302／2501／9048
（不同的 uncensor 身體變體都解碼了），而比對配的是筆數相同的那一個。

**而它不依賴「多大算差很多」那個閾值 —— 比角度分布強**，
所以第 3 問那個二分（兩支都錯）整個被這兩行取代掉。

### 二、三個「沒有」的非零都齊

```
焊接／按位置去重：身體算繪路徑上 0 處
  而同一個掃描在身體上找到 846 組「按位置重合但 u 不同」的顶点（98 組兩側 w 符號相反、210 顶点）
  ⇒ 掃描確實抓得到這種顶点，0 不是儀器沒裝上
授權與送出的切線不同：0 個顶点，而同一個比較在 9048 個切線上跑過，兩端筆數相同
「按位置重合但 u 不同的顶点是不是 0 個」：不是 0，是 846 組
  ⇒ 這個 mesh 在我們手上確實有 UV 接縫，那一支沒死
```
⇒ **接縫那一支沒死，死的是「我們在接縫上做了什麼」。**

### 三、而這兩行覆蓋的是 ABI 為止，那幾個字不能省

`OKTBN-OUT` 停在 **ABI 邊界**。之後還有一整段：**UE 怎麼把這些切線建成可算繪的 mesh。**
det=+1 只覆蓋 `OkToUeDir` 這一次轉換，**沒有覆蓋 UE 建 mesh 時會不會自己重算切線** ——
而那是一個具體的、跨顶点的失效模式：

> **從 UV 重算切線是「每三角形算一次、再按顶点平均」**
> ⇒ 正是 A 線量過「我們這側不存在」的那種跨顶点平均，**只是發生在 ABI 之後。**

⇒ 照同一條規矩：**把輸出比較再往外推一層 —— 讀回 UE 實際 vertex buffer 裡的切線，
和我們送出的那 9048 個比。** 同樣涵蓋每一條 UE 側路徑，不管有沒有被命名。**派給 B 線。**

**而要讓它是一次比較而不是一個孤立數字**：A 線把 c01 `o_body_a` 的參考值交出來 ——
`fnv=5b68326dc391b9fd`、`verts=9048`，**外加前 8 個顶点的切線 xyz＋w 原值**
（兩支不同實作算出來的 hash 不可比，同一支 fnv 也要兩邊同一個輸入範圍才可比 ⇒ 原值更穩），
並**寫明那是 E 樹的讀數**（兩棵樹的讀數不並排，這條規矩還在）。

### 四、狀態要照這個寫，不能簡化

> **(a) 在我們這一側「到 ABI 為止」不存在**（逐位元相同、沒有焊接、沒有跨顶点平均、
> 手性轉換保持定向），**而 ABI 之後未量。**

⇒ 一條接縫本身解釋不了「我們和原作不同」，而我們在接縫上確實什麼都沒做。
剩下的可能性要麼在 **UE 怎麼消費這些切線**，要麼**那兩條線根本不是切線／接縫現象**。不配機制。

### 五、A 線的待辦與提交條件

1. **寫入站 `#[track_caller]` 的反面測試**（兩個不同站的 file:line 真的不同）
   → 跑完就**連同這兩份 dump 一起提交**（純 log、預設關、無行為改動）。
2. `seed` 的有界搜索。
3. `KKPreviewActor.cpp:431` 立案（det=+1、兩次反射合成旋轉、括號對任何正交矩陣都成立所以不支持那句）。
4. `memosnap` 第四層不釘，寫成有界殘餘風險。

`uvseam_c01.txt`／`tbn_c01.txt` 在
`C:\Users\Damody\AppData\Local\Temp\claude\57e1b8d39d9ee9b0\155e0713-bb43-43dc-ad56-63abb153cd3e\scratchpad\texset\`。

## 一之九十五　兩條線在 u=2/16 與 3/16（舊尺偏了 4 帶），而一句「只是觀察」變成第一條講得出 (a) 的候選

### 一、讀數（F 樹讀卡器，KK 卡走 installation，`MID_M_KKUTS`；提交 `c868d3a5b`）

```
兩條竖線在 b=2 與 b+1=3 的帶邊界 ⇒ u = 2/16、3/16，像素列 128、192
登記的預測 b=6 錯了，上一輪的估計偏了 4 帶 —— 舊尺四色循環，2 與 6 同色，分不出來
拍法：c01、c04 各一趟，沒有丟圖；尺畫在 _MainTex、法線原樣；兩張貼圖都 never_stream=1
讀法（只讀條碼，沒先去對 384）：
  兩張卡讀數相同（以中央那格 R 為起點、由上到下）：中央 R B B B、左鄰 B R B B、右鄰 R R B B
  4 種起點 × 正反兩個方向裡，只有「左 1、中 2、右 3」同時成立；中央帶是亮底偶數帶也一致
  中央帶方塊中心在畫面 x≈799 ⇒ 身體中線在 UV u≈0.156
線和尺同圖：第 1 步成立但有限制（帶邊界本來就有灰階跳變）
  ⇒ 改用同圖方塊寬度推帶邊界（方塊占帶寬中央一半），再對同趟 same 圖的亮度台階
  方塊寬度完整（52～60 px）的行：c01 y172 744/854 對 743/855；c04 y266 742.5/854.5 對 742/855（差 1～4 px）
  方塊被陰影吃掉只量到 30～49 px 的幾行推得偏內，不當證據（ERROR_LOG 照實寫）
貼圖本身：c01 的 _NormalMap 在 128、192 列、躯干那幾行（448..1023 按 64 行分段）都和鄰列同級，
          沒有台階；ForMatCap 也沒有
圖：F:\OpenKoikatsu\Saved\Tests\UvCode1204\c01.cm.zoom.png
    F:\OpenKoikatsu\Saved\Tests\UvCode1204\c01.NormalMap.u0-0.25.x2.png
```

> **這就是「自帶身分」與「數出來的」之間的差別** —— 我們本來要拿 384/448 去查接縫，
> 會在**錯的兩列**得到 0 筆，而「那裡沒有接縫」會被讀成「接縫不存在」。
> 而讀法是**解出來的不是數出來的**：4 種起點 × 正反兩向裡只有一組同時成立。

⇒ A 線那句「0.375 附近有 4 條接縫、全是 `w_same=True`」**現在無關了**。
而它那張 `w` 符號相反的集中表裡有一行正好在隔壁：`u ∈ [0.0625, 0.1250)` **20 條／40 顶点**，
而 u=2/16=0.125 正是那個 bin 的上界 —— **不據此下結論，先算基率。**

### 二、一句「只是觀察」升級成候選，而協調者在配機制，所以它帶判准

> **c01 的 `_NormalMap` 在 UV 島外是白色**（沒有向外填色），**c03 的島外是平坦法線色。**

並排手上的讀數：
```
兩條線在 UV 島邊界（u=2/16、3/16，而身體中線 u≈0.156 正好在兩者中間）
c01 有斑塊、c03 沒有，而兩張的 _NormalMap 是不同的圖（a5ec18da 對 3e7610e4）
我們把那張圖從 2048² 降到 1024²（已量）
```
⇒ **候選：降採樣把島外的白色平均進島邊緣的一兩個 texel ⇒ 島邊界一條亮邊；
白色解碼成乱向法線 ⇒ 亮帶。c03 島外是平坦法線色 ⇒ 平均進來無害 ⇒ 沒有線。**

**它同時給出 (a)（我們降採樣、原作不降）與 (b)（只在島外是白色的卡上出現）**，
而且解釋得了「在貼圖空間、對中線對稱、隨身體縮放、只在五張上、貼圖內部沒有台階」。
**這是這一整天第一條同時講得出 (a) 與 (b) 的鏈。**

**而它現在是推的。** 前提裡有一個我們其實量反了的東西：A 線逐列掃 128、192 **沒有台階**
—— 所以判准要對準**島邊緣的一兩個 texel**，不是「第 128 列的列平均」。

**判准（登記在前）**：取 c01 的 1024² `_NormalMap`，在 u∈[0.10,0.21] 沿 v **逐行找出島邊界的實際列號**
（它不會每行都正好是 128），再看**緊貼邊界內側 1～3 個 texel**：
```
邊界內側出現明顯偏白（亮度高於島內部 N 階以上）⇒ 候選升為讀數級，下一步查降採樣有沒有島填充
邊界內側和島內部同級                            ⇒ 這條死，「島外是白色」只是一個無害的差異
反面與分母：同一個量法在 c03 上跑一次（它島外是平坦法線色）⇒ c03 不該有那條亮邊
            沒有這個反面，「c01 有亮邊」說不出是不是所有卡都有
外加：拿原作那張 2048² 比同一個島邊界的內側 texel
      若原作島外也是白色但邊界內側沒有亮邊 ⇒ 差別就在「有沒有降採樣」這一件上
```
**先在現成的 dump 上做（不必起讀卡器、不占 slot）** —— c01／c03 與原作那張都已經有了。

### 三、同時派給 A 線的兩件（現成資料／純讀程式）

**一、846 條接縫的全部 16 個 bin 直方圖**，兩份並排（全部 846 條；`w` 符號相反那 98 條），
外加 **u ∈ [0.11, 0.21] 逐條列出**（精確 u、顶点數、`w` 是否一致）——
**bin 的邊界正好落在 0.125 與 0.1875 上，所以 bin 粒度會把證據切開。**

**二、降採樣那一段的程式讀數（今天最要緊的一問），從程式答、不要從尺寸推：**
```
1. 哪一行把 2048² 變成 1024²（主動降？某個上限／設定？）在哪個色彩空間做？
2. 用什麼濾波 —— box／bilinear／point？
   box 或 bilinear 都會把島外的值混進邊緣 texel，point 不會 ⇒ 這一問直接決定候選生不生
3. 有沒有任何島填充（dilation／edge padding）那一類步驟？
   有 ⇒ 候選死；沒有 ⇒ 那正是原作可能有而我們沒有的那一件（「原作有沒有」要另外量，不要推）
每一個「沒有」帶一個同一把尺量到的非零
```
**鏡射那一問先放著** —— 兩條線既然在 2/16、3/16 而中線在 0.156，鏡射會被第 2 問的答案改寫。
**而 B 線要的那份參考值還是要給**（c01 `o_body_a` 的 `fnv`、`verts=9048`、前 8 個顶点切線原值，
寫明 E 樹讀數）—— 讀回 UE vertex buffer 那一格仍是 ABI 之後唯一還沒量的一段。

## 一之九十六　基率表把接縫收起來（用「反方向的有」），而島滲色候選死在「那裡沒有邊」

### 一、基率表（c01 body，n=846，按 `lo` 的 1/16 帶）

```
band  u_range            seams  verts  wflip  wflip%   deg_mean
0     [0.0000,0.0625)       83    174     12   14.5%      46.4
1     [0.0625,0.1250)      103    214     20   19.4%      69.0
2     [0.1250,0.1875)       39     80      0    0.0%      69.1
3     [0.1875,0.2500)      101    209      0    0.0%      41.4
4     [0.2500,0.3125)       85    179      0    0.0%      29.7
5     [0.3125,0.3750)        1      2      0    0.0%      42.0
6     [0.3750,0.4375)        8     17      0    0.0%     163.2
8     [0.5000,0.5625)        9     19      0    0.0%     149.7
9     [0.5625,0.6250)      138    289     53   38.4%      70.7
10    [0.6250,0.6875)       55    112     13   23.6%      81.1
11    [0.6875,0.7500)        8     16      0    0.0%      11.0
12    [0.7500,0.8125)       37     74      0    0.0%      81.3
13    [0.8125,0.8750)       50    111      0    0.0%     103.2
14    [0.8750,0.9375)       27     55      0    0.0%      89.1
15    [0.9375,1.0000)      102    208      0    0.0%      74.4
整體：wflip 98/846 = 11.6%   deg_mean 65.6   verts_mean 2.08
band 7 不存在 —— 那一帶一條接縫都沒有
```

### 二、照改好的判准問「那一帶的接縫有什麼是別的沒有的」

```
兩側任一邊落在 u=0.1250 或 0.1875 的 ±0.004（1024 上 ±4 px）內：
  hits 10/846        均勻期望 ~13.5 ⇒ 不富集，略低於基率
  wflip 0/10 = 0.0%  （基率 11.6%）
  deg_mean 4.7°      （基率 65.6°）
  verts_mean 2.00    （基率 2.08）
```
⇒ **答案是「有 —— 它們比別的接縫更平靜」** ⇒ 接縫在症狀位置上**不被支持，而且被不利地指向。**
**收起來。**

> 而 **band 7 一條都沒有、band 6 只有 8 條** 這兩句要留著：
> **若照舊尺的估計（b=6／7）去查，我們會在一個空帶上得到 0 筆** ——
> 那會被讀成「接縫不存在」。這是「循環的尺」那條規矩最具體的後果。

**沒有歸因的觀察（照原樣留著，不配機制、不當鏡射的答案）**：那十條分成兩組，而
`(0.1250+0.1875)/2 = 0.15625` **正好等於中線 u≈0.156**，兩組的 deg 值四個完全重合 ⇒ 與鏡射幾何相合。

### 三、三件更正與裁定

**(1) 協調者在計畫文件裡把那兩行寫成「逐位元相同」，而它是 hash 比對 —— 協調者的錯。**
正確措辞：**「hash 相等（同一支實作、同一個輸入範圍，兩端筆數相同）」**。
**而不要為了升級它去做逐值比對**：碰撞的可能性不改變任何決策；
「能直接逐位元比就不要比 hash」那條規矩的適用場合是**跨實作**比對，這裡不是
（而 B 線那一格要跨實作比，所以參考值必須給原值不是 hash —— 正好是反面）。

**(2) `89f4c27a1` 修的分歧不是「看不見」的，但措辞要準。**
B 線的 560 讀數證明的是「mip>0 在遠景是真的被採樣的」⇒
> 它修的分歧**在正交寬 560 那一類取景上是可觀測的**（同一張貼圖的 mip≥1 毒化在那裡
> mean 0.247／worst 16.65，而在正交寬 69.6 的近景落在噪聲底內）；
> **而「修完之後遠景上和原作的差距變多少」未量。**

⇒ 規矩：**一句「目前看不見」是對某一個取景說的** —— 換一個取景可能就看得見，
所以這種話要把取景寫進去。（commit message 不改歷史，補在計畫文件。）

**(3) 鏡射那一問降級、不做**：它原本的用途是解釋「兩條線為什麼對中線對稱」，
而接縫這條已收起來 ⇒ **現在兩種結果都不改變決策**。島邊緣那條候選若死掉再捡回來。

### 四、島滲色候選死，而死法是最強的那一種

```
量法：「島外」定為 R、G、B 都 ≥250；每條邊界取內側 1～3 texel 的平均亮度，
      減內側 6～15 texel 的平均，按 v 分 16 段
我們 c01 _NormalMap（1024²）：
  0..452 行是兩腿，腿間是白色空隙；每行都有邊界，列在 u 0.114..0.197、往下收窄
                 內側 1～3 texel 偏亮 +3.0～+4.7 階
  512..959 行是躯干（肚臍約第 720 行）：沒有任何白色、沒有島邊界，島連續橫過 128、192 兩列
  960..1023 行（肩頸）：26 行有邊界，+4.0 階
原作 Card01（2048²，上下顛倒）：白色區塊逐段對得上 ⇒ 「島外是白色」是原作貼圖本身就有的
                                同樣位置的邊界內側是 0.0 階（−0.1～+0.1）
反面 c03：我們與原作幾乎都沒有白色，只有 u 0.156 一點上的 1 行／4 行
```
⇒ **竖線貫穿躯干，而躯干那幾行無邊可渗 ⇒ 候選死。**
**而配那條機制的是協調者**：拿「島外是白色」＋「線在 2/16、3/16」配成一條鏈，
**卻沒有先問那兩列在躯干上到底有沒有島邊界** —— 解釋力很強的候選，正是最該先驗前提的那一種。

**立案（獨立缺陷，不折進這條的死亡裡）：**
> 我們的降採樣**沒做島填充**，白色渗進邊緣內側 1～3 texel **+3.0～+4.7 階**
> （腿間每行、肩頸 26 行），**而原作同樣位置是 0.0 階**；反面 c03 幾乎沒有白色。
> **已量、未修、影響小、位置明確（腿間與肩頸）。**
> 並寫明「原作貼圖本身島外就是白色」，免得以後有人以為是我們填錯色。

### 五、下一格：若那個機制有 64-texel 的粒度，別的 64 倍數列也該有痕跡

現在的事實：**線在列 128、192，而貼圖內容沒有台階、沒有島邊界、遮罩是平的、
那裡只採 mip 0、接縫是全體最平靜的一批。** 一條在貼圖座標上、位置是 **1024/16 = 64** 的整數倍的硬邊，
而圖裡什麼都沒有 ⇒ **指向「某一步按塊處理」，而塊寬 64。**

**預測（登記在前）**：若是按 64 寬的塊處理，**其他 64 倍數列上也該有同類的台階，只是弱**
（matcap 的可見度沿身體變化）。

**做法（純現成圖）**：在**整個身體寬度**上用量那兩條線的同一個梯度量法逐列算剖面，然後
```
1. 列出全部 15 個 64 倍數列（64、128、192、…、960）各自的梯度值
2. 給基率：非 64 倍數列的梯度分布（均值／分位數）—— 「64 倍數列上偏高」才有意義
3. 按 v 分 16 段（上胸與腹部的 matcap 強度不同）
判准：
  64 倍數列整體高於基率（即使只有幾階）⇒ 按塊處理升為讀數級，下一步找哪一段程式按 64 寬分塊
                                          （我們這側的 GPU 貼圖合成是第一嫌疑，但要 A 線從程式答）
  只有 128／192 突出、其餘 13 列落在基率裡 ⇒ 按塊處理死，而「只有這兩列」是一個更窄也更怪的事實，
                                            它本身是新線索
```
**而這一次窗口要覆蓋整個身體寬度** —— 上一輪那兩條線是在 torso 窗口裡量的，
而「只有兩條」可能只是窗口只包含那兩條。這一點要寫進回報。

## 一之九十七　「2048²→1024²」有地址了：不在 `ok-extract`，在 ABI 之後

```
範圍：Tools/ok-extract/src 全部 220 個 .rs，模式 imageops::resize|resize_exact|FilterType::|.thumbnail(
活性：同一個掃描在 24 行找到 resize ⇒ 它確實讀了整棵樹；真正的影像重取樣 4 筆，逐一排除：
  okchara.rs:841  img.resize(max_side, max_side, Lanczos3) —— 在 OK 角色卡那條路
                  只從 :629/:630 的 albedo_png(..., options.texture_size) 呼叫，
                  而 okchara::apply 在 :919 沒有 okCh chunk 就 return Ok(false)
                  ⇒ 原作 KK 卡沒有 okCh ⇒ 這條路不跑
                  （而 okchara.rs:847 有一支 fn tangents，正是「每三角形算一次再按顶点平均」那種，
                    也在這條不跑的路上 —— 而 OKTBN 的 hash 獨立確認了 c01 的切線沒被重算）
  studio_items.rs:1648、studio_scene.rs:1044  Triangle 濾波，Studio 專用
  teximg.rs:73  FilterType::Up —— 那是 PNG 的壓縮 filter，不是重取樣（近似命中，寫明）
而 normal_map_stored_png_from 是 decode → 逐像素 → encode，中間沒有 resize；
交付的 PNG 是 4,130,457 bytes，量級和 2048² RGBA 相符、和 1024² 不符
島填充：這條路上 0 筆；配對的非零 —— 同一個掃描確實找到一個 dilation（vertcolor.rs，
        測試名 bake_dilation_fills_outside_charts）只是不可達，還找到 20 個貼圖後處理步驟
```

⇒ **1. 哪一行把 2048² 變 1024²：這條路上沒有這一行，我們交付的是 2048²。**
⇒ **2. 濾波：不適用（沒有重取樣）。** ⇒ **3. 島填充：量到的 0。**
⇒ **那條降採樣候選的 (a) 在 `ok-extract` 裡不成立，而「我們在某處把它減半了」現在有地址：UE 側。**
**它解釋不了那兩條線**（降採樣不會在 k/16 產生硬邊），**但它是一條獨立的分歧** ——
我們把法線的解析度丟掉一半；定位到那一行就立案。「原作有沒有做同樣的事」仍未量。

> **同一個詞在不同領域是不同的東西，一個按詞抓的 grep 會把它們混在一起，
> 而近似命中看起來和真命中一樣**（`FilterType::Up` 是 PNG 壓縮 filter，不是重取樣濾波）。
> **而那四筆重取樣點的「不可達理由」要寫進立案** ——
> 下一個人看到「我們有 Lanczos3 重取樣和一支會按顶点平均切線的函式」會以為身體走它。

## 一之九十八　鏡射答出來了，而答它的是讀法不是分組鍵

```
u∈[0.11,0.21] 是一條連續的接縫帶：91 條，lo 0.1113→0.2103，hi ~0.49→~0.40，全部 wflip=False
而它的 deg 值在兩端以相反順序完全重合：
  lo≈0.1113 0.1118 0.1122 0.1125 … deg = 1.57  2.05  70.48 15.92 …
  lo≈0.2019 0.2014 0.2010 0.2008 … deg = 1.57  2.05  70.48 15.92 …   ← 逐一對上
配對中心 0.11134↔0.20191 ⇒ 0.15663；0.11183↔0.20141 ⇒ 0.15662
⇒ 身體 UV 左右鏡射，鏡射中心 u ≈ 0.1566（與 B 線量到的中線 0.156 相符）
中心上還有一條 verts=4 的接縫（u=0.15662）—— 中線那一條
```
> A 線原本說「這份 dump 答不了鏡射」是對的 —— **按位置分組答不了；是 `deg` 的鏡像順序答的，
> 而那是另一個性質。** ⇒ **同一份資料能答一個它原本答不了的問題，只要換的是讀法而不是分組鍵。**

**而這讓接縫在症狀位置上更站不住**：0.11 到 0.21 **一路都是接縫** ⇒ 「那一帶有接縫」是**平凡真理**，
而線的位置不對應接縫帶裡的任何不連續（wflip 0/91 對基率 11.6%；deg 散布 0.39°～173°、沒有集中）。
**接縫這條徹底收起來。**

### 「兩條線各在鏡射中心 ±1/32」現在是一個判別式

```
鏡射中心 0.1566 ± 1/32 = 0.1253 / 0.1878
k/16 邊界               = 0.1250 / 0.1875     ⇒ 差 0.00035（1024 上 0.36 texel）
```
⇒ **兩個描述在量測精度內分不開，而它們是不同的機制**：
「按 64 寬分塊」對「和鏡射中心有關的 ±1/32」。**那一格回來之前不要把兩者合成一句話。**

## 一之九十九　64 倍數列那一格：未判（而 B 線自己寫的限制正是不收的理由）

```
量法：同趟 cm 圖逐行找方塊，相鄰兩帶的方塊中心相距 1.6～2.4 個方塊寬時取中點當邊界（即某個 u=k/16）
      在 same 圖上於估計位置 ±6 px 取最大梯度；基率用同一對帶的兩個帶中心與兩個四分之一點、同窗口
      （自我更正：一開始只量估計點本身會漏量 —— 邊界估計差幾 px 就落在台階外 ⇒ 改成窗口最大值）
窗口：畫面 y 130..560 全寬，含兩臂與躯干；腿穿黑裤袜量不到；這把尺不知道 v，所以按畫面區域分段
讀數（邊界 median／p90 對基率 median／p90）：
  c01 躯干中段 57 對：61.5／82.1 對 3.3／15.4      c01 兩臂 33 對：1.9／9.8 對 1.8／5.5
  c04 躯干中段 35 對：37.3／51.6 對 5.1／25.3      c04 兩臂 25 對：3.1／10.7 對 2.8／6.4
  躯干兩側（u=1/16、4/16，和竖線同一個島）只抓到 3～4 對，不下結論
限制（B 線自己寫在前面）：兩臂的帶號 k 沒逐條解碼 ⇒ 給不出「15 列各一個值」；
      兩臂是別的 UV 島、光照不同 ⇒ 「兩臂沒有」不等於「同一個島的其他 64 倍數列沒有」
```
⇒ **協調者不收「落在只有 128／192 那一邊」這個結論**：按「一個用別的島做的對照不能替這個島背書」，
現在是**同一個島裡只有 128／192 有好樣本**，判別式**還沒量到** ⇒ 這一格寫成**未判**。

**而一筆現成證據已在削弱「按塊處理」**：A 線逐列掃過 c01 的 `_NormalMap` 與 ForMatCap，
**全部 15 個 64 倍數列都沒有台階** ⇒ 若那是「按 64 寬處理貼圖」，台階會在貼圖裡，而貼圖裡沒有
⇒ 它若還活著就必須是**算繪時**的東西，而算繪時沒有天然帶 1/16 的 UV 粒度。
**但那不是量測，所以不當否證。**

### 批准 B 線自己提的那一張：側轉 30°～45°，把 u=1/16、4/16 帶到正面

```
1. 同狀態（同服裝、同姿勢、同光照、同正交寬），只改角度
2. 條碼尺同圖，帶號解碼不要數 —— 一定要解出 1/16 與 4/16 的帶號
3. 基率用同一對帶的帶中心與四分之一點、同窗口大小；窗口最大值那個改法沿用並寫進方法段
4. 判准（登記在前）：
   那兩列也明顯高於基率（像躯干中段高出一個數量級）⇒ 按塊處理活，下一步請 A 線找算繪時按 64／1/16 分段的東西
   那兩列落在基率裡而同圖的 128／192 仍突出     ⇒ 按塊處理死，「鏡射中心 ±1/32」成為唯一還站著的描述
                                                  （那時才去問「±1/32 是什麼」）
   側轉之後 128／192 自己也不突出               ⇒ 警訊：量法對角度敏感，整條重做（先登記，不要臨場解釋）
5. 原尺寸圖判讀，縮圖只用來挑；拍了幾張要寫出來
slot：may-build 單獨跑讀結束碼、一次握 ≤20 分鐘、只停自己啟動的 PID、用完立刻 release
```

## 一之一百　seed 那一腿從程式路徑確認，而交付尺寸從推論升級成讀數

### 一、memo 的鍵就是開卡快取鍵（第三腿確認）

```
範圍（兩個都掃完，都有非零命中當活性證明）：src 全樹的 memosnap::（15 筆）與 OK_CARD_MEMO（13 筆）
session.rs:4965-4969
  let kinds = crate::memosnap::replay_kinds();
  let _memo = if kinds == 0 { None } else {
      card.zip(key.as_ref()).and_then(|(c,k)| cardbake::load_kind(c, cardbake::MEMO_CHUNK, k))
          .and_then(|b| memosnap::seed(&b, kinds)) };
而那個 k 就是 :4933-4934 的 key = oklib::session_cache_key(game, c, outfit)
⇒ memo 的鍵就是開卡快取鍵，而 SESSION_CACHE_REVISION 雜在那個鍵裡（oklib.rs:1701）
⇒ 51 時代的 okMm 條目在 52 下取不到 —— 從程式路徑確認，不是轉述模組說明
同時再確認：kinds == 0（未設時的預設）⇒ None ⇒ 不裝 seed ⇒ get 回 None，重播確實是 opt-in
```
**殘餘風險落檔版本（三腿的身分都標明）：**
> 帶 `OK_CARD_MEMO=tex` 開一張**用 `ok-card-bake --memo tex` 在 2026-12-04 之前的程式上錄過**的卡，
> 才可能拿到舊的 matcap 位元。三層閘門：(1) 重播是 opt-in（**量到**）；
> (2) 手上五張都沒有 `okMm`（**量到**）；(3) memo 的鍵就是開卡快取鍵、帶 `SESSION_CACHE_REVISION`
> （**從程式路徑確認**，`session.rs:4934`／`:4967`）。
> **第四層（`store_srgb` 進 parameters）未實測，而三個原因給出同一個讀數，所以不實測。**

### 二、A 線自己把一句推論降級，然後把它升級成讀數

它先說「交付的 PNG 是 4,130,457 bytes，量級和 2048² 相符」—— **然後自己標成推論**（沒印過 IHDR），
再在同一次編譯裡印出來：
```
ok-extract: normal map role=body name=_NormalMap                  srgb=false size=2048x2048 bytes=4130457 fnv=f7b9f3e35e21b933
ok-extract: normal map role=body name=o_body_a_NormalMapForMatCap srgb=true  size=2048x2048 bytes=4132742 fnv=fa17bf46d3b26afb
```
⇒ **我們交付 2048×2048，兩個落點都是（讀數）。**
而「印不出 PNG 頭就印 `?x?`、不給一個看起來合理的預設」—— 解析失敗不能產生一個通過的值。

### 三、而「減半發生在 ABI 之後」是協調者接錯的一條鏈，現在更正

協調者上一節把它寫成結論，**而它是 E 樹的讀數 ＋ F 樹的讀數接起來的** ——
**正是本專案自己禁止的「兩棵樹的讀數並排當一條鏈」。** 正確的狀態：

> `ok-extract`（**E 樹**）交付 2048×2048（IHDR 讀數）／讀卡器（**F 樹**）那側的貼圖是 1024²（B 線讀數）
> **中間那一段沒有人量過，而它跨兩棵樹 ⇒ 現在不構成一條鏈。**
> **要定位必須在同一棵樹上量兩端。**

⇒ 那一問改派成 **B 線在 F 樹裡自己量兩端**：
```
UE 側「收到的尺寸」（C ABI 結構帶的寬高，或收到的 PNG 的 IHDR）
UE 側「建出來的尺寸」（UTexture2D 的 GetSizeX/Y，已量到 1024²）
收到就是 1024² ⇒ 減半在 ABI 之前（而那和 E 樹讀數矛盾 ⇒ 查兩棵樹差了什麼）
收到 2048² 而建出 1024² ⇒ 減半在 UE 側，下一步才問哪一行、什麼濾波、法線有沒有重新正規化
```

### 四、參考值與三句注記（A 線交付，給 B 線跨實作比對用原值不用 hash）

```
E 樹讀數，c01 o_body_a，verts=9048 tangents=9048
v0 (-0.996355414, -0.005382402, -0.085129023) w=-1     v4 (-0.757428348, -0.639523566, -0.131574884) w=-1
v1 (-0.665574431,  0.740148246,  0.095870771) w=-1     v5 (-0.479167610,  0.872768700,  0.093130104) w=-1
v2 (-0.994888842,  0.093391106, -0.038397253) w=-1     v6 (-0.498883545, -0.840417445, -0.211692527) w=-1
v3 (-0.579601288,  0.811175585,  0.077824116) w=-1     v7 (-0.992770672, -0.022902237, -0.117821462) w=-1
```
1. 這是 **Unity／OK 側**的值；UE 側會經過 `OkToUeDir` 的 `(X,Y,Z)→(−X,Z,Y)` 與
   `w<0 ⇒ bFlipTangentY` ⇒ **不能直接和 UE 的 `TangentX` 逐值比，要先套那個轉換。**
   **（沒有這一句，B 線會看到符號相反，而那是轉換本來就會做的事。）**
2. 前 8 個顶点的 `w` 全是 −1 ⇒ **這一批分不開手性的兩種可能** ⇒ **已請 A 線另捞一批 `w=+1` 的**，
   因為手性正是「我們一定有一側錯了」那一問的形狀。
3. **E 樹讀數，不要和 F 樹的讀數並排當同一條鏈。**

### 五、側轉那張：登記照批，三件補充

```
拍法（B 線登記）：c01／c04 各一趟，同一趟只改相機 yaw（同服裝同姿勢同光照、正交寬 69.619／73.960、同 focus）
  ① 正面 plain ② yaw +35 plain ③ yaw −35 plain ④ 在 −35 毒化 _MainTex 畫條碼尺拍 ⑤ 切 +35 拍尺 ⑥ 切回 0 拍尺
讀法：帶號用條碼解不數；u=1/16 與 4/16 兩條邊界要分別解出兩側帶號（0|1、3|4）；第 0 帶黃底也拿來對照
基率與窗口照上一輪：同一對帶的帶中心與四分之一點、±6 px 取最大
預測：那兩列落在基率裡（押算繪時也沒有按塊處理），而同圖的 128／192 仍突出
```
**補充**：① 每次切相機後、拍之前用只讀探針重印 `_MainTex` 每層 FNV ——
「我們知道它 `never_stream`」和「這一趟它真的沒變」是兩件事，而重印的成本接近零；
② `plain` 與尺圖同角度兩兩對照要報對位憑據（固定地標的 x 偏差），側轉後輪廓變了，比正面那輪更需要；
③ 尺寸兩端那一問排在它之後。

## 一之一百〇一　兩筆立案：一個給了錯理由的正確程式、一個會說謊的守門（機制已定位）

A 線（**E 樹**）。本來要報五筆，**其中三筆協調者已經先落檔了，不重複**：
重取樣點的可達性（含 `okCh`、`fn tangents`、`FilterType::Up` 的近似命中）在**一之九十七**、
交付 2048² 與 memosnap 的三腿殘餘風險在**一之一百**。下面兩筆是還沒落檔的。
兩筆的共同點是：**照著看會得到錯的結論，而程式一直是對的，所以永遠不會有測試響。**

### 一、`KKPreviewActor.cpp:431` 的注解給了一個錯的理由（順序表第 3 項，現在落檔）

```cpp
// The Unity->UE basis change is a reflection, so direction vectors use the same
// swizzle as positions (the reflection is orthogonal: M^-T == M).
static FVector OkToUeDir(float X, float Y, float Z) { return FVector(-X, Z, Y).GetSafeNormal(); }
```

**「是一次反射」是錯的。** `(X,Y,Z) → (−X, Z, Y)` 的行列式是 **+1**：X 取負是一次反射、
Y↔Z 交換是另一次，**兩次反射合成一個旋轉** ⇒ **保持定向**。
而括號裡的 `M^-T == M` 對**任何**正交矩陣都成立（正交 ⇒ `M^-1 = M^T` ⇒ `M^-T = M`）⇒
**它根本不支持「是一次反射」那個前提**，只是看起來像在證明它。

**為什麼要立案**：手性是靠 `T[3] < 0.f` 原樣傳過去的
（`KKPreviewActor.cpp:7243/8784/9137/9392` 的 `FProcMeshTangent(OkToUeDir(...), T[3] < 0.f)`）。
**原樣傳是對的，而它對的理由正是 det=+1。** 下一個人若照注解相信那是 det=−1，
就會推出「手性在轉換時翻了、所以 `w` 要跟著翻」——
**而他改下去之後程式才開始錯，而且不會有測試響，因為沒有任何測試斷言過手性。**
注解要改成：**det=+1（兩次反射合成旋轉）⇒ 保持定向 ⇒ TBN 手性不變 ⇒ `w` 原樣傳。**

（這一筆也是給 B 線那組參考值的第三句注記的來源：**符號相反是轉換本來就會做的事**，不是分歧。）

### 二、`bundle_path_cache_validates_file_and_parser_lifetime` 的紅：機制找到了，是**行程級全域世代**

一之八十幾那條只寫了「全量紅、單獨跑綠、非決定性、歸屬未建立」。**機制現在讀出來了**，
而它不需要任何 OS 時間抖動來解釋。

**哪一句斷言倒**（讀數，`verify66.log`，E 樹，完整本機樹、180 秒全量）：

```
panicked at src\unity\tests.rs:56:5:
assertion failed: Arc::ptr_eq(&changed, &parse_bundle_path_cached(&path).unwrap())
test result: FAILED. 631 passed; 1 failed; 565 ignored; finished in 179.54s
```

`:56` 斷言的是一次**命中**（同一個 `Arc`），所以倒下來的方向是「**該命中卻重解了**」。

**機制（四步都在程式裡）**：

```
unity.rs:3104  parse_bundle_path_cached 一進來先 sync_bundle_cache()
unity.rs:2916  static BUNDLE_CACHE_GENERATION  —— 行程級 AtomicU64，不是 thread_local
unity.rs:2926-2936  sync_bundle_cache：本執行緒的 BUNDLE_CACHE_SEEN != 全域世代
                    ⇒ 清掉本執行緒的 BUNDLE_CACHE / BUNDLE_PATH_INDEX / BUNDLE_ZIP_INDEX
unity.rs:3020-3022  clear_bundle_cache() 做的正是 fetch_add(1)
```

而**呼叫它的測試很多**：`tests.rs:934/1074/5634`、`unity/tests.rs:38/75/792`，
再加上任何走 OK 卡轉換／Studio／portable 的測試（`oklib.rs:1020`、
`oklib_convert.rs:377/426/455/486`、`portable.rs:738/1058/1096`、
`studio_items.rs:280/650/706/784`、`session.rs:6366`、`references.rs:236`…）。

⇒ **別的測試在這個測試的 `:54` 與 `:56` 之間 bump 一次世代，`:56` 就必定重解、`Arc::ptr_eq` 必定 false。**
單獨跑沒有人 bump ⇒ 綠。**「全量紅、單獨跑綠」由此完全解釋。**

**另一個聽得通的候選要寫明為什麼不是它**：「NTFS 剛寫完 mtime 還在沉澱、兩次讀到不同 mtime」——
鍵確實是 `(len, modified)`、命中確實要求 `*time == modified`（`:3111`）⇒ **那個候選的前提成立**；
但它**解釋不了為什麼只在全量紅**，而世代那條直接解釋了。
**兩個描述不合成一句話**；真要分開它們，判別式是在失敗時印出世代值與 mtime 兩者。

**產品程式沒有錯**：清掉別的執行緒的快取是刻意的，`unity.rs:2912-2915` 的注解寫明了原因
（OK 卡的 pack 只記錄真的跑過的查詢，所以 `clear_bundle_cache` 必須到得了每個執行緒）。
**錯的是這個測試假設了行程內沒有別人動那個全域世代。**

**提案的修法（不在這一刀裡落）**：`unity.rs` 是 C／E／F 共用，而我這一輪的範圍是 KK 卡資料。
在那對查詢前後各讀一次 `BUNDLE_CACHE_GENERATION`，**世代動過就重做那一對**（有界重試）。
牙齒沒拔（真正的快取缺陷照樣抓得到），假失敗消失。
**落之前要有反面測試**：故意讓 `parse_bundle_path_cached` 不寫 `BUNDLE_PATH_INDEX`，
確認這個測試照樣 FAIL —— 否則不知道重試有沒有把它一起關掉。

**歸屬（照規矩寫，不寫成「不是這一刀造成的」）**：

```
同一棵樹、同一個 632 筆測試集，兩次全量：
  verify66  FAILED  631 passed / 1 failed   179.54s   （該測試 FAILED）
  verify67  ok      632 passed / 0 failed   200.81s   （該測試 ok）
⇒ 在這棵樹上是間歇的。
可達性：我這一輪五個檔的 hunk 沒有任何一筆呼叫 clear_bundle_cache / release_thread_bundle_cache
        （上面那份掃描裡 clothes_texture.rs / lib.rs / skel_export.rs / mesh_decode.rs 一次都沒出現，
          unity.rs 只出現在定義處 :2940/:3020/:3022/:3030）⇒ 我的改動不是 bumper。
而這是可達性論證，不是速率量測：我多加了兩個 gate（630→632 筆），
「這一刀有沒有提高那個競態的發生率」沒有量過。
⇒ 非決定性；機制已定位；歸屬（速率）未建立。
```

**而兩次全量各一綠一紅，誰都不證明速率** —— 要證明得在乾淨 HEAD 與這棵樹上各跑多次，
而 `git stash` 在共用工作樹上禁用、`git worktree add --detach` 對這個 180 秒的資料依賴套件無效
（乾淨 worktree 沒有不進版控的原作資料，2.12 秒就跑完）⇒ 可行的做法是
**只還原自己那幾個檔、在原地跑、跑完還原回來**，而那要花十幾分鐘的全量 × N。
**兩種結果都不改變「這個守門要修掉」這個決定 ⇒ 現在不花那個成本。**

## 一之一百零一　判別式成立：u=1/16 也有一條硬竖線 ⇒「鏡射中心 ±1/32」死，「k/16 邊界」活

### 一、讀數（F 樹，KK 卡走 installation，`MID_M_KKUTS`；提交 `75767a53b`）

```
c01 側轉 yaw −35，y 220..370 共 16 行：
  u=1/16（x 692..702）：g 17～95，median ≈ 46
  u=2/16（x 799..840）：median ≈ 12          ← 這個角度反而弱
  第 1 帶內部：median 0～3，p90 1～18
原尺寸放大圖上 x≈695 有一條從腋下貫穿乳房外側的竖直硬邊，乳房輪廓彎、它不彎
u=1/16 的定位用尺圖上第 0 帶黃底的右緣（不靠數帶）；u=2/16 用黃底右邊第一段淺灰底的起點
u=4/16：+35 那張右側解碼為 B B R R＝第 3 帶（0011），而第 3 帶一直延伸到輪廓（x≈905），
        第 4 帶在 ±35 都看不到 ⇒ 要量得轉 60°～70°
c04：−35 找不到黃底，門檻放寬也沒有 ⇒ 1/16 沒量到
```

### 二、它把兩個描述分開了（而這一句是協調者補的）

```
鏡射中心 0.1566 ± 1/32 = 0.1253 / 0.1878
而 1/16 = 0.0625，離中心約 3/32 ⇒ 那個描述盖不住它
```
⇒ **按登記的判准：「鏡射中心 ±1/32」死，「k/16 邊界」活。兩個描述不再並列。**

**保留照 B 線寫的留著**：只有一張卡、一側、一個角度；同圖裡 2/16 在這個角度反而弱（12）
所以不說「和正面一樣強」；**推廣到 15 列仍是未判。**
⇒ **判別式成立 ≠ 推廣成立，兩件分開記。**

### 三、兩筆做法要留下來

- **丟掉整整一趟**：第一趟沿用正面 focus `(0,−37.18,z)`（在身體前方 37 cm），繞它轉 35° 把身體移出取景
  ⇒ c01／c04 各 6 張全部作廢；為此給 `kk_reader_shots` 的 `--variants` 加了數組參數，
  重拍那趟相機**讀回** `focus=[0,0,z]`、`yaw=±35`。
  ⇒ **作廢一整趟比留下一張「大概可用」的圖值錢。**
- **毒化後三次只讀、m0..m10 FNV 都和毒化後一致** ——
  「我們知道它 `never_stream`」和「這一趟它真的沒變」是兩件事，兩件都做了。
- **而「plain 圖對位我沒做，照實說」**：同角度同一趟只改相機、帶號又是用黃底右緣解出來的
  （不是數帶），風險較低，**但那一筆的缺席要留在報告裡。**

### 四、下一格不是追 4/16，而是「那條線在不在貼圖裡」

4/16 要轉 60°～70°、c04 連黃底都找不到 ⇒ 那是在加樣本，而判別式已經成立 ⇒ **先不花那個成本。**
真正還開著的是一個更基本的問題：

> A 線逐列掃 c01 的 `_NormalMap` 說「全部 15 個 64 倍數列都沒有台階」——
> **但那是它那一端 dump 出來的 PNG。** 按「一個輸出比較只覆蓋到它量的那個邊界」，
> 它排除的是**到那一點為止**；而我們已經知道兩端的尺寸不一樣
> （E 樹 `size=2048x2048`，F 樹 1024²）⇒ **UE 最終取樣的位元和那份 dump 不是同一份。**

**兩邊各自在自己的樹上量自己那一端（不並排讀數，只對結論）：**
```
A 線（E 樹）：那份 dump 是在管線哪一點取的？是交付給 ABI 的那份（OKTBN-OUT 同一個邊界）還是更早？
              從那一點到 ABI 之間還會不會被改寫？—— 用「量輸出」答最快：
              在交付的那一刻再印一次逐列掃（或印 fnv 和 dump 那份比），不要去掃那 20 個後處理步驟
B 線（F 樹）：把 UE 實際持有的那張貼圖讀回來（UTexture2D mip 0），逐列掃 64／128／192 有沒有台階
判准：
  兩端都沒有台階           ⇒ 線是算繪時產生的 ⇒ 那時才找算繪路徑上按 1/16／16 份／16 群組分塊的東西
  UE 那端有、E 樹那端沒有  ⇒ 中間那一段（含減半）就是現場，而我們一直在看錯的那份位元
```
**而在那一問回來之前不要去找「按 16 分塊」的程式** ——
那是按一個還沒定位的現象去猜範圍，而「按名字猜出來的範圍，輸出 0 筆時和完整掃描長得一樣」
這條今天已經咬過兩次。

**尺寸兩端的判准再記一次**：收到就是 1024² ⇒ 減半在 ABI 之前，**而那和 E 樹的 2048² 矛盾
⇒「兩棵樹差了什麼」那一類，最優先**；收到 2048² 而建出 1024² ⇒ 減半在 UE 側。

## 一之一百零二　減半定位了：`OKRuntimeTextureMaxDimension=1024`，而它讓那兩條線變成一刀驗得完的假設

### 一、讀數（F 樹，同一個行程裡的兩端；提交 `b127e441b`）

```
量法：在 runtime 貼圖準備處印收到的 PNG 頭（IHDR）、解碼尺寸、建出的頂層尺寸與頂層 FNV
      開關 OK_LOG_PNG_SIZE=1，預設關；那個 FNV 就是 DumpPartMaterial 的 mip0_fnv，四張逐一對上
收到 IHDR → 建出：
  _NormalMap            2048² → 1024²   srgb=0   4,130,457 bytes   fnv a5ec18da…
  _NormalMapForMatCap   2048² → 1024²   srgb=1   encoded_mips=1
  _MainTex              2048² → 1024²
  _Set_MatcapMask       4096² → 1024²
全卡 59 張裡有 8 張被縮小
哪一行（程式讀出，不是量測）：
  KKRuntimePose/Public/KKRuntimeMaterial.h:4  OKRuntimeTextureMaxDimension = 1024
  KKRuntimeMaterial.cpp 的 OKBuildRuntimeTextureMips 把超過上限的邊減半到 ≤1024
  2048→1024 走 ResizeAligned，是 2×2 盒式平均
  _NormalMap（srgb=0）直接平均原值，法線沒有重新正規化，也沒有島填充
```
**兩端在同一棵樹、同一個行程裡量到 ⇒ 這才叫定位。**
而 `PreparePng` 那條只印出一張 256×4 ⇒ body 不走它，B 線照實寫成「只是排除用」。
**而「兩棵樹各自的讀數，我不並成一條鏈，只記下數字相同」** —— 4,130,457 這個巧合就該這樣放著。

**已立案**：已量、未修、解釋不了竖線、是一條獨立分歧。

### 二、而它把那兩條線變成一個可以一刀驗完的假設

```
線在 u=k/16，而 1024/16 = 64 ⇒ 每 64 個輸出列一條
那張貼圖正好是被 ResizeAligned 從 2048 縮到 1024 的，而只有 8/59 張被縮小
貼圖內容在那些列沒有台階 —— 但 A 線掃的是它交付的 2048² 那份，不是建出來的 1024² 那份
```
⇒ **假設：`ResizeAligned` 在對齊塊的邊界上取錯了來源列，於是每 64 個輸出列留下一條誤差。**
它同時解釋 **(a)**（原作不縮）與 **(b)**（只有被縮小的那幾張卡有線）。
**「Aligned」這個名字本身就是線索，但名字不是證據。**

### 三、派下去的三件 ＋ 一張表（全部在 B 線那一側）

**一、讀 `ResizeAligned`（純讀程式、不占 slot）**：它「Aligned」的是什麼、對齊到多少、
索引在對齊邊界上怎麼算。**不要只看名字 —— 把那幾行貼出來。**
**若對齊值不是 64 或 32，這條假設當場削弱，而那也是答案。**

**二、掃「建出來的那張 1024²」的第 64／128／192 列**（不是 A 線那份 2048²），和鄰列比、按 v 分段。
用已有的 `mip0_fnv` 那條路取同一份位元，不必重拍。
```
有台階  ⇒ 那條線在貼圖裡，而且是 resize 產出的 ⇒ 升為讀數級
沒台階  ⇒ resize 的輸出是乾淨的 ⇒ 線是算繪時的，而這個假設死
```

**三、正控／否證一刀：把 `OKRuntimeTextureMaxDimension` 改成 2048 重建，重拍同機位。**
一行開關，是今天能拿到的最乾淨的臂。**判准登記在前：**
```
① 先證明開關真的生效 —— 建出來的尺寸讀回必須是 2048²
   （沒有這一筆，「線還在」和「開關沒套上」長得一樣）
② 線消失或明顯變弱（對同組態 A-vs-A 噪聲底）⇒ resize 是成因
③ 線原樣留著而尺寸確實變成 2048²        ⇒ resize 不是成因，而那同樣是讀數
```
**這一刀只用來量，不要留下** —— 量完改回去，或做成環境變數／cvar 的可切換臂（那樣兩種狀態都能隨時重拍）。
slot 規矩照舊（`may-build` 單獨跑讀結束碼、≤8 執行緒、≤20 分鐘、只停自己啟動的 PID、用完 release）。

**四、一張表，它可能一次就把 (b) 釘死**：12 張卡各自 `_NormalMap` 的**收到尺寸**與**建出尺寸**。
> 若「收到 2048（被縮小）」和「有那兩條線」在 12 張上完全對上，那是一張分組一致的表；
> 而按本專案規矩**那是預測器不是成因** —— 但它會讓第三件的結果更難被別的解釋帶走。
**無斑的 c03／c10 特別要看**：它們的 `_NormalMap` 是不是本來就 ≤1024（所以沒被縮）。

**4/16 與 c04 轉 60°～70° 補拍：先不做**（判別式已成立，上面三件比加樣本強）。
`w=+1` 那批切線到了再做。

## 一之一百零三　貼圖兩端都乾淨 ⇒ 兩條線是算繪時產生的；`ResizeAligned` 的名字是紅鯡魚

### 一、讀數（F 樹，c01；身分用 FNV 釘死）

```
UE 實際持有、減半之後的那張 mip 0，在 64／128／192 列也沒有台階
身分：把 DumpPartMaterial 寫出的 PNG 解碼回 BGRA 算 FNV
      _NormalMap a5ec18dac22f4d43、ForMatCap f160a7c97e463f8b
      與 mip0_fnv、與 OK_LOG_PNG_SIZE 印的建出頂層 FNV 逐位相同
      ⇒ 掃的就是 UE 取樣的那一份，而且是減半之後的
範圍：CPU 副本、沒做 GPU 回讀（而毒化量測已證明 CPU 改動到得了畫面）；只看 mip 0（那塊只採 mip 0）
```
⇒ **按登記的判准：貼圖兩端都乾淨 ⇒ 那兩條線是算繪時產生的。**

**協調者的歸屬錯第二次**：那次逐列掃是 **B 線**掃的、掃的是 **UE 那份**，不是 A 線的交付物。

### 二、`ResizeAligned` 讀出來了，而我那個機制是從名字猜的

```
KKRuntimeMaterial.cpp:97-115
「Aligned」＝盒子正好落在整數來源 texel 上，每軸縮 1 或 2 倍（注解原句 each axis shrinks by exactly 1 or 2）
來源列 X*KX+DX、來源行 Y*KY+DY —— 沒有任何 64、32 或塊邊界
```
⇒ **「對齊塊邊界取錯來源列」那條假設死。名字是線索，不是證據；讀出來貼行號比那個猜測值錢。**

**順手量到的一筆，立案（小但真）**：`WriteResizedPixel` 的非 sRGB 路徑是
`floor(mean*255 + 1e-7)` ⇒ **約半階的均勻偏暗，不隨列變** ——
截斷而非四捨五入，系統性 −0.5 階，影響所有被縮小的非 sRGB 貼圖（即法線）。
「已量、未修、一行可改（`round`）、不解釋竖線」。**不隨列變，所以別折進那兩條線。**

### 三、2048 那一臂保留，而要補一條真正的判別式（B 線登記的三條裡沒有）

```
線在 u = k/16，而 1024/16 = 64 texel ⇒ 兩個描述在 1024² 上分不開
改成 2048² 之後：
  線還在 1/16、2/16、3/16，數量與位置不變  ⇒ 機制在 u 上（1/16），和 texel 數無關
  線變成每 1/32 一條（數量加倍、位置改變） ⇒ 機制是「每 64 個 texel」
  線消失或明顯變弱                         ⇒ 機制和解析度有關（即使貼圖裡沒有台階）
```
⇒ **那一張不要只檢查原來那兩條在不在，要在身體寬度上數線的條數與位置**（用同一把條碼尺定位、解碼不數）。
**這一條要加進登記，拍之前加。**

B 線的做法：`OK_RUNTIME_TEXTURE_MAX=2048` 的**可切換臂**＋開機印一行 max side（預設不變，不影響別人）
—— 比改常數好，兩種狀態隨時能重拍；① 建出尺寸以 `DumpPartMaterial` 的 size 與 `OK_LOG_PNG_SIZE` 為準、
讀不回就不算；**而底必須是跨行程 A-vs-A**（這一臂要重開行程，不能用同一趟裡的兩張）。

### 四、還要一筆便宜的：那條線的剖面，單位換成被測物

```
已知：x 692..702 約 10 px ≈ 0.005 u ≈ 1024 上 5 個 texel ⇒ 不是亞 texel 的量化台階
要給：寬度（u 與 texel）／是單調台階還是脊／谷／兩側的平台值
單調台階 ⇒ 某個量在那裡跳變；脊／谷 ⇒ 某個取樣在那裡越界或插值到別的東西
```

### 五、12 張卡的尺寸表：B 線預先提的那一筆讓它更值錢

> KK 原作 dump 裡 **c03 的 `_NormalMap` 是 4096²、我們的是 1024²** ⇒ **c03 很可能也被縮小卻沒有斑塊。**
> （B 線標成「不同來源的預期，不當證據」，等 F 樹實測確認 —— 寫法正確。）

⇒ 若實測證實，那張表**不是**分組一致的，**「被縮小 ⇒ 有線」當場死**，連第三件的解釋空間都會變窄。
分兩批（1-6、7-12）、每批 ≤20 分鐘。

### 六、派給 A 線的：枚舉「算繪時讓 u 產生不連續」的全部可能

**不是「找按 1/16 分塊的東西」**（按現象猜名字，今天咬過兩次），而是一個**封閉的枚舉** ——
一條位置固定在某個 u 上的硬竖邊只能來自三類：
```
1. 顯式量化：floor／trunc／round／*16／/16／*0.0625／% 作用在 UV 或由 UV 導出的值上
2. 以 u（或 UV）索引低寬度貼圖而取樣是 point —— 例如寬度 16 的 LUT／ramp／遮罩
   ⇒ 要印出身體會取樣的每一張貼圖的寬度與 filter（OK_TEXSET 已有 filter 欄）
3. 顶点插值的不連續：某個 interpolant 在那裡跨到另一個值
   （切線 hash 相等已壓掉一半，UV 之外的 interpolant 還沒查）
```
要求：**範圍寫明且包含 `.inl`**（11 月那次漏掉 `.inl`、綁定表就住在那裡）、**命中總數當活性證明**、
**說清這張名單為什麼穷舉**（輸入類型封閉：貼圖取樣／cbuffer uniform／顶点插值／字面常數與純算術）、
**有「未知」格子就寫未知**、**不要配機制**。純讀程式、不占 slot、不改行為。

## 一之一百零四　枚舉交了，而它第一句就是「範圍可能讓整份名單問錯程式」

### 一、那個範圍問題本身是一個被當成前提的推論（協調者去查了）

A 線寫「B 線那棵樹那張卡的 body 是 `Koikano/main_skin`（recipe `KoikanoSkin=13`）」，依據是
```
KKRuntimeSharedMaterial.cpp:232  AdditionalShader=="Koikano/main_skin" ⇒ EKKRuntimeMaterialRecipe::KoikanoSkin（=13）
KoikanoSkinBindings.inl:1        // Installed Koikano/main_skin: pass 1, blob 72, ['DIRECTIONAL']
```
> **那兩筆證明的是「那個映射存在」，不是「c01 的 body 實際拿到哪一支」** ——
> 而 B 線最近每一則的條件行寫的都是 `MID_M_KKUTS`（`c80da88dc` 那三個檔就是為了讓 F 樹走 KKUTS 才補的）。

⇒ **已請 B 線從它現在那個建置的 dump 把那一行逐字貼出來**（recipe／MID／`mat.shader.name`），不要複述；
並確認 `c80da88dc` 那三個檔還在不在它樹上。
```
KKUTS       ⇒ A 線那個前提作廢，枚舉以 KKUTS 那一支為主（它兩支都列了，所以不白做）
KoikanoSkin ⇒ 「兩棵樹行為不同」那一類，最優先，而 B 線之前所有寫 MID_M_KKUTS 的讀數都要回頭標注
```
**而 A 線在它釘住之前兩支都列、並明文寫「只掃其中一支，0 筆和不存在長得一樣」—— 這是對的做法，不是等。**

### 二、範圍與活性（這份名單最硬的地方）

```
範圍：Plugins ＋ Source，*.usf,*.ush,*.inl,*.cpp,*.h，全部 4857 個檔
      排除 \Intermediate\Build\（UHT 產生）1182 個 —— 排除是寫出來的，不是靜默的洞
      實掃 3675 個；類別 1 的模式在範圍內命中 321 行當活性證明
附帶的範圍讀數：全部 41 個 .usf／.ush 沒有一個是身體的主著色路徑
                （DreamGUI 是介面、KKCrowdGpuPacking 是人群）
                ⇒ 身體的著色全在 SharedShaders\*.inl
穷舉依據：一個像素的輸入類型封閉（貼圖取樣／cbuffer uniform／顶点插值／字面常數與純算術），
          而純算術不能依賴 u ⇒ 剩下三類正好是派工列的三類，沒有第五類可漏
```
**那句「41 個 `.usf`／`.ush` 都不是身體的主路徑」以後會省掉別人一整輪** ——
11 月漏掉 `.inl` 那次的反面。

### 三、三類的結果

**類別 1（顯式量化）：0 筆作用在 UV 或由 UV 導出的值上。**
`floor`／`trunc`／`round`／`×16`／`÷16`／`0.0625`／`%16` 在那 6 個檔裡全是 0 筆；
只有 6 筆 `frac`，而參數是 **HSV 的 hue**（`abs(h)+(1,2/3,1/3)` → `frac` → `*6-3` →
`saturate(abs(·)-1)`，`0x3f2aaaab`=2/3、`0x40c00000`=6，`h` 來自 max−min 除法）。

**而有一筆 UV 上的縮放落在一個答不出來的格子，它是這份名單裡最值得追的一格：**
> `v1.xy = UV*cb[0].xy + cb[0].zw` **只在衣服那一支**（`:601`，recipe 17..22）；
> **KoikanoSkin=13 不走它**；而 KoikanoSkin 那一支（`:600`）**根本沒有賦值 `v1.xy`**，
> `Common`（`:579`）只宣告 v7..v15
> ⇒ **主 UV 的來源不在這兩處，而它在程式裡被用了 12 次。**

⇒ **一個被用了 12 次的量一定有來源**，所以這是一個**有界的讀碼題**；
而它正好是 `_*_ST`（縮放／偏移）會住的地方 —— 而「UV 乘一個 cbuffer 值再加偏移」
恰恰是**能在固定 u 上造出邊界**的形狀之一（若那個值在某處被量化或分段）。
**先找來源，不要先推機制。**

**類別 2（以 u 索引低寬度貼圖且 point 取樣）**：槽表列齊（16 個槽、26 筆 `.Sample*`），
最像低寬度 LUT 的是 **`_RampG`**（slot12/sampler12，取樣 2 次），另有 `unity_ProbeVolumeSH`（3D，7 次）。
**但每一張的寬度與 filter 都未量** —— `OK_TEXSET` 有 filter 欄、**沒有寬度**，
而協調者先前要它別動 `ok-extract` 所以沒加。
**哪幾筆以 u 索引也沒逐筆讀**：ramp 與 probe 在通例裡以 N·L／位置索引，
**但那是通例不是這支程式的讀數** ⇒ 標未判，沒配機制。
⇒ **協調者授權它加那一欄**（B 線那一臂在 UE 側、而且它還沒併 E 的 `ok-extract` ⇒ 不會撞）。

**類別 3（顶点插值）**：`v3/v4/v5` 是 `(t,b,wn)` 三個列＋`wp`，切線那一腿**到 ABI 為止**已關
（兩端 `fnv=5b68326dc391b9fd`、9048 筆），**而 `wn`／`b`／`wp` 未查**；
`v6`=VertexColor、`v7.xyz`=VertexAmbient、`v1.zw`／`v2`=UV2/3/4 **全部未查**。
已讀一格：**`v9.x` 是正反面旗標**（`front = FaceSign > 0`，程式 `:24` 讀成 ±1），**不是 UV** ——
**它長得像手性，不是。**

### 四、五個未知格子（名單沒有排空，A 線自己列出）

```
v1.xy 的來源與那幾個 _*_ST 的值
16 張貼圖的寬度與 filter
哪幾筆以 u 索引
UV2/3/4、VertexColor、VertexAmbient、wn/b/wp 的連續性
以及第一節那一格（哪一支程式）
```

### 五、順序

1. **等 B 線那一行**（不占 slot）⇒ 確定枚舉以哪一支為主。
2. **`v1.xy` 的來源**（純讀碼，不依賴第 1 件 —— 兩支都要答）。
3. **`OK_TEXSET` 的寬度欄** ⇒ 16 張貼圖的寬度與 filter ⇒ 關掉類別 2 的「未判」。
4. 三筆立案（`KKPreviewActor.cpp:431`、`memosnap` 殘餘風險、四筆重取樣點可達性）。

提交 `5aefbadb6`（本機未 push）：`w=+1` 帶分母 ＋ 兩個貼圖 ABI 邊界的 fnv；
verify69 全綠（632/0、GAME 0、EDITOR 0）。
**而「ABI-fnv 那兩點現在只是常備儀器，不是待答問題」這個分類對** ——
B 線已在它自己的樹上量到收到 2048²。

## 一之一百零五　2048 那一臂回來了：線在 u 上、與解析度無關，而它不是兩條線是一條帶

### 一、三筆判定（B 線，F 樹，KK 卡走 **installation**（`F:/Koikatsu/Koikatsu1/Koikatu`），不是基礎庫）

> 協調者原本把這一行寫成「讀卡器走基礎庫」，**錯**；B 線的 log 逐字是
> `Koikatsu 1 card from the installation at F:/Koikatsu/Koikatsu1/Koikatu (not the OK base library at ...)`。
> 開卡走哪一邊會換掉答問題的人，所以這個欄位不是裝飾。

```
2048 臂：OK_RUNTIME_TEXTURE_MAX=2048 驗過生效（讀回三張 2048²），整體畫面確實不同
         （mean 0.41 對噪聲底 0.084）⇒ 這一臂有活性
         兩條線的 u 位置與強度不變、過渡的 texel 寬加倍、中線 u=5/32 沒有新線
   ⇒ 按登記的判准：機制在 u 上，不跟 texel 數走、不隨解析度走
   ⇒ 「每 64 個 texel」那個描述死；而減半本身也不是這兩條線的成因
尺寸表：c03／c09／c10 都被縮小而沒有斑塊 ⇒ 「被縮小 ⇒ 有線」當場死
哪支程式：KKUTS（family 63），c80da88dc 那三個檔還在它樹上
   ⇒ A 線「那棵樹那張卡是 KoikanoSkin」作廢（映射存在 ≠ 這個對象拿到哪一支）
   ⇒ 不是「兩棵樹行為不同」那一類，不升優先級；枚舉以 KKUTS 那一支為主
```
「數線」那個判准是協調者在它拍完之後才加的，它用已拍的圖事後判並照實標了 ——
**而它同時讀了中線沒有新線**，所以不只是「原來那兩條還在」。

### 二、它那條更正，作廢了協調者一個「已死」的候選

它把側轉那條 **u=1/16** 從「同類硬邊」改成「**也有硬的不連續，但形狀不同**（窄暗谷與台階混在一起）」。
而協調者杀掉「**鏡射中心 ±1/32**」的**唯一依據**，就是「u=1/16 這條線離鏡射中心約 3/32、蓋不住」。
> **身分一降級，那個杀法就沒有支撐** ⇒ 「鏡射中心 ±1/32」**回到未判**，不是復活成立。

### 三、剖面裡的新形狀：那是一條 1/16 寬的帶

```
兩條線之間整條帶比兩側暗、外側亮到飽和、台階高 45～60 階、過渡 1.2～1.7 texel
⇒ 不是「兩條線」，是「一條 1/16 寬的帶」（u = 2/16 .. 3/16）
```
**「在 u 上硬性分成 1/16 一段、而且與貼圖解析度無關」，正是「一張 16 像素寬、以 u 為索引、
point 取樣的貼圖」會產生的東西** —— 也就是 A 線類別 2 那個「未量」的格子。

而它是候選不是機制，兩個合項缺一不成立：
```
(a) 那 16 個槽裡有一張寬度很小（≈16）的貼圖      ← 寬度欄直接答
(b) 它以 u（主 UV）索引，且 filter 是 point      ← 槽表有 filter；索引要逐筆讀
```
⇒ **(a) 單獨成立不算證據**（一張 16 寬的貼圖若以 N·L 索引，與症狀無關）：
**先答 (a) 縮小名單，再對剩下的逐筆讀索引來源，不要看到一張 16 寬的就配機制。**

### 四、改派

- **B 線**：身體寬度上到底有幾條邊界、它們在哪 —— 每個 k/16 都有 ⇒ u 被量化成 16 段；
  只有那 2～3 條 ⇒ 不是量化，是兩個特定位置上的事。
  用它那把**自帶身分的尺**（條碼＋不對稱記號，畫在 `_MainTex` 上、不動法線）⇒ 尺與邊界同圖、不需對位；
  每條邊界給 u、像素列與兩側平台值，數不出來的寫未知；噪聲底用這個機位自己的。
- **A 線**：次序換過 —— ①`OK_TEXSET` 的寬度欄（帶分母，讀不到印原文並記失敗，不准 `or 0`）
  ②剩下幾筆的索引來源 ③`v1.xy` 的來源（現在它多一個用處：是「誰以 u 索引」的前置）④三筆立案。
- 兩邊都先不要並 `ok-extract`，B 線那一臂在 UE 側。

提交 `28f2a65e2`、`115655285`、`8878467fb`（B 線，本機未 push），共用程式在遊戲與編輯器兩個目標都連結成功。

## 一之一百零六　逐字依據到了，而數邊界那一格有一個洞正好蓋住要判的那一邊

### 一、協調者自己的一個欄位錯了

一之一百零五第一行寫「讀卡器走基礎庫」，**錯**。B 線的 log 逐字是
```
Koikatsu 1 card from the installation at F:/Koikatsu/Koikatsu1/Koikatu (not the OK base library at ...)
```
⇒ **KK 卡走 installation**。已改。**開卡走哪一邊會換掉答問題的人，所以那個欄位不是裝飾。**

### 二、哪支程式：逐字釘住了

```
DumpPartMaterial：OK part material o_body_a ... material=MID_M_KKUTS_0
                  s __OK_RuntimeMaterialFamily = 63
對照（KKRuntimeSharedMaterial.h:26）：KKUTS=63，KoikanoSkin=13
c80da88dc：oklib.rs:2121 的 fn card_is_foreign_to_library 還在（提交 34819a987 只取程式）
```

### 三、剖面的數字（c01 正面，逐行對齊再平均）

```
u=2/16（x≈746）：外側 253（飽和）、內側 209，過渡 2 px，單調台階
u=3/16（x≈852）：內側 192、外側 253（飽和），過渡 3 px，單調台階
⇒ 第 2 帶整條比兩側暗，硬台階，不是脊也不是谷
單位：1 px ≈ 0.00057 u ≈ 1024 上 0.58 texel ⇒ 過渡約 1.2～1.7 texel
協調者先前說的「10 px」是各行台階位置的散布，不是線寬（B 線更正）
2048 臂的梯度：左 53.9→56.9、右 62.5→62.4；中線窗 x775..825 的梯度 23.5→23.7（沒有新線）
```

### 四、那個洞：像素值的上限，和一個安靜截斷的額度是同一種東西

B 線登記的預測是「不是每個 k/16 都有邊界，只有 2/16、3/16（＋側面 1/16）」。
> **而兩條線外側的平台都是 253 ⇒ 飽和。在一塊被削平在 253 的區域裡，「沒有邊界」和
> 「兩個都被削掉的值之間有一條邊界」長得一模一樣** ⇒ 那個預測在**正好最關鍵的那幾帶上
> 無法被否證**，而它看起來會像通過。

⇒ 已要求在拍之前加三件：
```
1. 量飽和的範圍並帶分母（sat=N/總數，逐帶各一個）
2. 把外側壓下來再拍一趟，並先做正控：壓下來之後 2/16 與 3/16 那兩條還在（位置與方向不變）
   ⇒ 證明壓曝光沒有把要量的東西一起拿掉；正控沒過就作廢那一趟
3. 判定寫成三種：每個 k/16 都有 ⇒ 量化成 16 段；只有那 2～3 條且其餘平台連續 ⇒ 特定位置；
   仍有帶是飽和的 ⇒ 那幾帶寫「未判（飽和）」，不是「沒有邊界」
```

### 五、B 線自己補的一件（對）

原來的 `code` 尺按設計在**每條帶邊界**都有灰階跳變（偶淺奇深）⇒ **會蓋掉要量的東西**。
它換成 `codeu`：全圖同一個中灰底（150）、只留帶中央的條碼方塊、第 0 帶用綠方塊當不對稱記號。
**這是「能讓被測物和尺同圖就不要叠拍」的下一層 —— 尺本身不能在要量的位置上有結構。**

### 六、分組的分母

那張表裡 **c07、c08、c12 身體被遮住** ⇒ 「法線貼圖身分與斑塊有無分組一致」是 **9 張裡的一致，不是 12**。
要讓那三張可判，`HideParts` 是一個辦法，**但先做正控確認它只拿掉想拿掉的那一樣**
（12-02 襪子那次：藏 `o_body_a` 連膝蓋大腿一起不見）。排在數邊界之後。

### 七、次序上的一件

`WriteResizedPixel` 那一筆，B 線第二次在寫進 `ERROR_LOG` 之前先說「已立案」，**兩次都是自己回來更正的**。
更正照收，規矩只有一條：**憑據是提交，不是記得。**

## 一之一百零七　寬度讀數：(a) 在 body 上不成立但沒死，而 A 線自己留的注記是最值錢的一格

### 一、讀數（A 線，E 樹，提交 `089983825`，verify70 全綠 632/0、GAME 0、EDITOR 0）

```
KKUTS 槽表 26 個（KKUTSBindings.inl:146 起）；body 在 runtime_textures 裡有 8 個 ⇒ 分母 8/26
  _MainTex 2048² f=1 wrap=1,1   _Set_MatcapMask 4096² f=1   _NormalMapForMatCap 2048² f=1
  _Set_HighColorMask 2048² f=1  _MatCap_Sampler 512² f=1    _Texture2 512² f=1
  _Texture3 512² f=2            _liquidmask 512² f=1
⇒ (a)「有一張寬度很小（≈16）的貼圖」在 body 那 8 個上不成立：最小 512²，
   而且 0=Point 根本沒出現（只有 1=Bilinear、2=Trilinear）
   全表那幾張窄的（_GlassRamp 128x8、_ColorMask／_DetailMask 64x64）全在 head
```
**而它沒有把這寫成「沒有窄的貼圖」**：其餘 **18/26** 個槽沒有紀錄 ⇒ 寬度與 filter **未量**，
`_RampGx`（slot 24）是最像 1D LUT 的那一個。**(a) 是縮小，不是死亡。**

類別 1 的最後一格**由值關掉**：`OKTEXSET-ST 0 role=body name=o_body_a main=1,1,0,0 normal=1,1,0,0 …`
全部恆等 ⇒ 沒有 tiling、沒有偏移。
`sampler=-1` 那一欄（11 個）**寫未判**：那些 `TextureN` 確實被 `Sample`（`Texture12.Sample(Sampler12,…)`）
⇒ 那一欄的含義沒量出來，不拿它排除任何槽。

### 二、而它自己留的那句注記，比 18 個洞更值錢

> 「這是**我們交付的** ST，cb0 實際收到什麼由 `KKNativeSkin.cpp:73` 寫入
> （**找不到綁定就用 `U.Default`**）」

`Plugins/` 是三組共用、**在 A 線自己那棵 checkout 裡** ⇒ 讀它不叫跨樹（禁的是**改** UE 側）。
而這條路徑的形狀是我們咬過兩次的那一族：**查不到就按名字／按預設回退**。

**為什麼先查它**：目前的讀數是「硬的不連續在 u=k/16、與貼圖解析度無關、貼圖內容兩端乾淨」，
而**一個作用在 UV 上的縮放（`_ST` 的 xy）配上 wrap=Repeat，正是能在固定 u=k/16 造出硬邊的形狀之一**
—— `_MainTex` 的讀數就是 `wrap=1,1`（Repeat）。
**強版本已被畫面排除**（主 UV 真的 ×16 ⇒ 整張身體貼圖重複 16 次，那會是壓倒性可見的），
所以**只要讀數，不配機制**：
```
① 回退的條件是什麼（什麼情況算「找不到綁定」）
② U.Default 對 ST 那一類條目的值逐字是什麼
③ body 那幾個 _*_ST 在綁定表裡找得到嗎（找得到 ⇒ 回退不適用，這條就關）
```
②非恆等或③有任一個找不到 ⇒ 請 B 線在它那棵樹 dump cb0 實際收到的值（那才是「執行時用什麼」）。

### 三、18 個洞要先分清是哪一種洞

```
(i) body 根本沒綁   ⇒ 那麼 UE 綁了什麼進去？（預設白圖／1×1／上一個對象留下的）
                      —— 跨對象共用的資源會殘留，那是另一條
(ii) 綁了但我們沒錄 ⇒ 儀器只裝了一半，而它的沉默會被讀成「沒有」
```
⇒ **帶分母**答：那 18 個裡 body 綁了幾個、沒綁幾個、錄不到幾個。

### 四、順手量化的一筆（立案，這一刀不修）

```
mip_policy 的 ABI 定義是 0／1，而 47 個條目裡 25 個的值 > 1（7×5、8×1、9×1、10×4、11×9、12×5）
⇒ 洩漏進去的 mip_count（寫入者 unity.rs:5694）
KKRuntimeMaterial.cpp:273 讀 EncodedMips = (mip_policy==1) ⇒ 那 25 個都讀成 false（碰巧對）
真正的傷害：剩下 21 個 1 分不出「刻意的政策 1」與「洩漏的數量 1」—— 而寫入者標籤分得出來
```

## 一之一百零八　數邊界的結果否證了它自己的預測，而它同時打掉協調者補上去的半句話

### 一、協調者要先更正自己的

一之一百零五寫的是「**機制在 u 上**，不跟 texel 數走、不隨解析度走」。
> **那一臂實際建立的只有「與貼圖解析度無關」。「在 u 上」是從「線的位置剛好落在 k/16」補上去的。**

而 B 線的側轉讀數把那個補法拆了：
```
−35（只取底色像素，y 250..300）
  u=1/16（x≈689）64→70   無台階
  u=2/16（x≈812）197→195 無台階
  最大的台階在 x≈716→722（125→184）⇒ 在第 1 帶內部、貼著方塊左緣，不在帶邊界上
+35：推出的 2/16（x≈782）無台階；台階在邊界外 6～12 px，帶號未解 ⇒ 歸屬未知
並撤回上一格「u=1/16 也有硬的不連續」（那是 plain 圖上 ±6 px 窗口抓到附近的緩坡／暗谷）
```
⇒ 紀錄改成「**與貼圖解析度無關**」，「在 u 上」刪掉。
⇒ 「**線鎖在 u=k/16**」與「**鏡射中心 ±1/32**」**兩個都回到未判**。
⇒ **而這連帶撤掉派給 A 線那兩格的動機**（16 寬 point LUT、`_ST`＋wrap=Repeat 在 u=k/16 造硬邊
—— 兩者整個建立在 k/16 上）。已通知 A 線降級成衛生讀數，並明寫「不是你做錯，是我派錯」。

**這是一個新的污染形狀**：一個被量到的結論上被補了半句沒量的話，**寫下來之後兩者分不開**，
而它接著被拿去派了兩格工作。規矩：**一句結論裡每一個子句都要能指回它自己的那一筆讀數。**

### 二、那把尺把上一格的飽和洞自己解掉了

```
codeu：全圖同一個中灰底，只留帶中央的條碼方塊，第 0 帶綠色 ⇒ 帶邊界本身零跳變
平台值 195.6／139.1 與 138.4／194.7 ⇒ 沒有飽和（上一則那個 253 的洞不存在了）
每個角度各自的 A-vs-A 底：正面 0.099／0.36、−35 0.092／0.30、+35 0.101／0.36
毒化後三次只讀 FNV 一致
正面：第 2 帶整條偏暗約 56 階，和 plain 剖面一致；1/16、4/16 落在輪廓外或貼著輪廓 ⇒ 未知
```

### 三、剩下兩種描述，這一格分不開（B 線自己寫的）

```
(a) 視角相關的明暗邊界（例如 matcap 以視空間法線取樣），正面剛好落在 2/16、3/16
(b) 固定在表面某些位置（例如網格邊），強度隨視角變
```

### 四、那筆「對稱＋胸大最寬」的解讀要降級

協調者先前把它讀成「**跟著身體走，在模型／貼圖空間**」。
> **一個對稱的身體在一個正面的取景下，(a) 也會給出對稱、也會在胸大的那張上更寬**
> ⇒ 那筆讀數**分不開 (a) 與 (b)**。單位換算那條規矩仍然對，它當時推出的結論降級成未判。
> **一個取景量不出視角相依性。**

### 五、下一格（B 線自己設計的判別式，協調者補兩件）

```
(b) ⇒ 同一條邊在兩個角度解出來的帶號相同（位置可變，身分不變）
(a) ⇒ 帶號會變，而它到該肢體輪廓的距離（換成身體單位）在兩三個角度上是常數
       ⇒ 它鎖在某個 N·V 的門檻上
兩個都變 ⇒ 兩個都不是，寫未判，不要挑一邊
```
補：① **量正面那兩條線到最近帶邊界的偏差**（px 與 u），帶基率
（帶距約 106 screen px ⇒ 落在 ±8 px 內約 15%，兩條都中約 2%；偏差 0.0 才需要解釋）；
② **+35 那一趟的帶號逐行解出來**，抓不到寫未知，不要用正面的帶號去配。

圖：`F:\OpenKoikatsu\Saved\Tests\UvBounds1204\c01.mA.zoom.png`、
`F:\OpenKoikatsu\Saved\Tests\UvBounds1204\c01.uA.zoom.png`。

## 一之一百零九　飽和那個洞量過了，而 B 線自己不讓那筆讀數被記成「答了」

### 一、飽和的讀數（B 線，F 樹，提交 `0d486b38a`，先提交才回報）

```
量法：躯干 x620..980、y150..420，排除讀卡器背景色，逐像素統計
plain 正面：三通道都 ≥253 佔 12.20%；兩條線附近（x700..900、y160..330）23.71%
            ⇒ 協調者那個洞是真的，而 plain 的「台階 ≥45～60 階」是下限不是值
codeu 三張（正面、−35、+35）：底色飽和 0%；任一通道 ≥253 只有 0.13／0.10／0.12%
            （散在方塊邊緣的反鋸齒上）⇒ 這把尺本身沒掉進去
正控：壓下來之後 2/16 兩側 195.6／139.1、3/16 兩側 138.4／194.7，
      位置與方向（外側亮）與 plain 相同 ⇒ 壓曝光沒把要量的東西一起拿掉
⇒ 真正的對比度是 195.6 − 139.1 = 56.5 階（是值，不是下限）
```

### 二、而它自己標出那筆讀數答不了登記的問題

> 「正面畫面裡能看到的 k/16 本來就只有這兩條（1/16、4/16 在輪廓外，未知），
> **所以它其實回答不了「是不是每個 k/16 都有」**。」

**那是候選位置的分母**：可見的候選只有 2 個時，「只有這兩條」不是對「是不是每個都有」的回答。
**一個通過了正控的讀數很容易被記成通過了登記的問題 —— 它沒有讓這件事發生。**

### 三、協調者正式收攤一個登記的問題

「是不是每個 k/16 都有邊界」在 k/16 不再是鎖之後，**不值得再花機位去補**
（要讓 1/16、4/16 進取景得換角度，而換了角度 2/16 本來就沒有台階）。
⇒ **寫成「未判，且已降級：不再是主線」**。
**一個降級了卻還留在清單上的問題，會在某一輪被當成「還沒做」而吃掉一個 slot。**

### 四、分母更正

```
法線貼圖身分與斑塊的一致：9 張裡的一致
  有斑 5 張同一張貼圖；無斑 4 張（c03、c06、c09、c10）是別的貼圖
  c07、c08、c12 判不了
而 c06、c09 是這一趟「目視看不到斑塊」，不是正式分類
```
⇒ `HideParts` 補那三張排在 (a)/(b) 之後，正控先做（12-02 襪子那次的教訓）。

### 五、剩下的只有一格

`(a)` 視角相關／`(b)` 固定在表面：同一條邊在兩個角度都抓到並解出帶號，
加「到輪廓的距離換成身體單位是不是常數」，三種結果都要能寫（含兩個都變 ⇒ 未判）。
正面那兩條到最近帶邊界的偏差（帶基率）仍要量 —— 便宜，而且能把那個重合結掉。

## 一之一百一十　2|3 判 (b)：固定在表面 u=3/16 —— 而這是協調者兩輪內第三次改這條的優先級

### 一、分層（三列，分開寫）

```
第一次：協調者寫「機制在 u 上」     —— 依據是 k/16 的重合（不足：那是推，不是量）
第二次：刪掉它、把 A 線那兩格降級   —— 依據是 B 線的側轉讀數「2/16 沒有台階」（當時正確）
第三次（現在）：它成立             —— B 線撤回了那組側轉讀數，依據換成
                                      「帶號在兩個角度相同 ＋ 帶中央對照 ＋ 量到的偏差」
```
**不是協調者猜對了，是依據換了三次；而第二次是照一筆後來被撤回的讀數下的裁決。**

B 線自己那句原樣留著：
> 「被我前後撤回兩次、又站回來的，是『2/16、3/16 是表面上的位置』。
> 這一次站回來，靠的是 +35 那一組帶中央對照，不是重合本身。」

### 二、作廢的那組讀數與它作廢的原因

```
上一格用「兩帶方塊中心的中點」推側轉的帶邊界 ⇒ 錯：側轉時兩帶透視壓縮不同
  （−35：第 1 帶方塊約 80 px、第 2 帶約 30 px）⇒ 中點會偏
⇒ 「−35 的 1/16（x≈689）、2/16（x≈812）沒有台階」與「+35 推在 x≈782 的 2/16 無台階」全部作廢
新推法：方塊占帶寬中央一半 ⇒ 半個方塊寬 = 該帶 1/4 帶寬；左帶推「方塊右端＋寬/2」、
        右帶推「方塊左端−寬/2」，兩邊都印，多數行相差 0～13 px
帶號：三個角度用同一組 v 格相位逐列解，以正面中央 0010 為基準，不靠數帶
  −35：x≈745 → 0001、x≈857 → 0010 ／ +35：x≈740 → 0010、x≈850 → 0011
```
**換角度之後，每一個「位置是怎麼算出來的」都要重新證一次，不能沿用正面那一套。**

### 三、判讀

```
+35 的 2|3（暗→亮，與正面右線同號）：164/166 行，偏差 median −6.3 px
                                      對照（同法在第 3 帶中央）20/166 = 12%
正面 2|3：50/64 行，偏差 −2.3 px，對照 50%（暗斑多）
到輪廓的距離（輪廓寬的比例）：正面 0.30 → +35 0.56 ⇒ 不是常數 ⇒ (a) 對 2|3 死
⇒ 2|3 判 (b)：固定在表面 u=3/16
1|2：方向相同、偏差 +0.3 px，但對照 89%（第 2 帶在那個角度只有約 60 px，
     ±25 px 從中央就碰到邊界）⇒ 對照不成立 ⇒ 未判
u=1/16 本身：輪廓旁壓縮太強 ⇒ 未知
```
**對照不成立時那一腿是「未判」，不是「弱證據」。**

### 四、那個重合現在要解釋了

```
正面兩條線到最近帶邊界的偏差（以方塊完整的行為準）：
  c01 −1／+1、+2／−1 px；c04 −3／+4、−0.5／+0.5 px
⇒ ≤4 px ≈ 0.0023 u ≈ 1024 上 2.3 texel
基率：兩條都落在 ±4 px 內約 0.5% ⇒ 不能當巧合結掉
```

### 五、改派

- **B 線**：①**先把 1|2 的對照修好**（窗口按實測帶寬縮放並重跑 2|3 證明新窗口下它的對照仍低，
  或換一個第 2 帶夠寬的角度重做），先登記判准再拍，不占額外成本。
  ②然後是真正的問題：那條邊固定在表面 u=3/16，**而所有被取樣貼圖的內容在那裡都平滑**
  （`codeu` 底色在帶邊界零跳變，照樣看得到邊）⇒ 不連續不在被取樣的顏色裡。
  要指出是哪一層，就**把可能不連續的量畫出來**（UE 側的診斷臂：`ddx(u)`／mip level／切線框架），
  **正控先做**（把那個臂改成必定看得出來的東西，畫面有變才代表它到得了 body），
  全部平滑 ⇒ 名單不完整，寫未判並列出掃過的量。
- **A 線**：`KKNativeSkin.cpp:73` 從衛生讀數**轉回主線**；新的第一格是
  **「u≈0.1875（±0.0023）那一帶的接縫，有什麼是別的 846 條沒有的」** ——
  逐一給值不要給有/沒有：`w` 符號相反的比例、每條接縫的顶点數分布、兩側 UV 跨度、
  兩側切線框架夾角的**分布**（跨接縫夾角大是正常的，協調者先前自己配過一個錯的二分），
  以及**在 v 上的連續長度**（那條邊從鎖骨貫穿到大腿 ⇒ 最可能有區別力，因為它是症狀的**形狀**）。
  全部與全體分布一致 ⇒ **接縫這條關掉**，而那是有價值的關門。

提交 `b0eaddce1`（B 線，本機未 push）。

## 一之一百一十一　公平的對照杀掉了它自己的 (b)，而協調者的降級也要撤回

### 一、協調者先撤回一個降級（理由用了一筆已撤回的讀數）

一之一百零九降級「是不是每個 k/16 都有邊界」，理由是「換了角度 2/16 本來就沒有台階」——
**那是 B 線已撤回的讀數**，而協調者在同一輪才剛寫下「不要拿作廢的讀數下裁決」。
⇒ **把那個降級本身撤回**，不是只記「理由不成立」。
而重新用有效依據看一次，結論方向**相反**：
```
正面躯干上可見的帶內邊界只有 2 個（1|2 在 u=2/16、2|3 在 u=3/16；3|4 在輪廓外）
而這 2 個都有硬台階 ⇒ 2/2（分母只有 2，不是結論，但方向支持「量化」而不是「兩個特別的位置」）
```

### 二、而公平的對照把那條邊的 (b) 判定杀掉了（B 線自己）

```
修法：邊界與對照都只取「窗口內（含 ±3 px）沒有任何方塊像素的行」
      —— 原來的對照落在帶中央的方塊列裡，有方塊的行底色沿用左邊的值 ⇒ 12% 是被壓低的
      （同一行要兩帶方塊都在才推得出邊界，而那樣的行帶中央一定壓著方塊
        ⇒ 改成從 ±14 行內最近、有兩帶方塊的行借邊界位置與窗口，再在空檔行上量）
窗口：較窄那一帶的 1/4 帶寬，逐行用當行實測的方塊寬
判准（先登記）：邊界 ≥60% 且對照 ≤ 邊界的一半 ⇒ 成立

結果（y 250..560）
  +35 2|3：邊界 57%（84/145，窗口 11 px）／對照 37%（24/64）⇒ 不成立
  −35 1|2：邊界 44%（30/68，窗口 6 px）／對照 4%（1/22）  ⇒ 未達 60%，不成立
  正面 2|3：邊界 38%（70/182）／對照 62%（25/40）         ⇒ 不成立
⇒ 2|3 的 (b) 退回未判；1|2 未判
```
**一個落在不同像素族群上的對照不是對照。**
而它同時標出「正面那條線在原圖上肉眼可見（y170..330 每行都在）⇒ **是這個量法在這個行範圍不夠靈敏，
不是線不在**」，並且**沒有改行範圍重算**（理由：那會是看了結果才挑範圍）。**兩件都對。**

### 三、現在的帳（重列一次）

```
成立：線存在（plain 肉眼可見、codeu 量到 56.5 階、不在飽和區）
成立：與貼圖解析度無關（2048 臂）
成立：貼圖內容在那兩列乾淨（兩端逐列掃，身分用 FNV 釘住）
成立：正面兩條線到最近帶邊界的偏差 ≤4 px ≈ 2.3 texel，兩條都中的基率約 0.5%
      —— 來自 UvCode1204 方塊完整的行，不靠台階普查 ⇒ 沒跟著退
未判：固定在表面 vs 視角相關
未判：是不是每個 k/16 都有（分母不足；「這把尺到頭了」是方法性理由，不是依據作廢）
```

### 四、下一格：UE 側的診斷臂（開始，占 slot）

B 線的判斷對：**從明暗反推這件事，這把尺到頭了。直接把可能不連續的量畫出來。**
```
正控（先做，沒過不要往下）：把診斷臂改成必定看得出來的東西（整件按 u 塗成漸層）
  —— 漸層而不是單色，這樣「沒畫進去」與「畫錯了」分得開
  （12-02：開關加在 KKForgeAlpha.cpp，而部件走共用執行期材質 M_ForgeAlphaTranslucent，碰不到）
量：ddx(u)／mip level／切線框架的一欄，一次一個，每一個都印出是哪一支臂在輸出
判准：某一個量在 u=3/16（±2.3 texel）有硬跳變而同圖帶中央沒有 ⇒ 指到那一層
      全部平滑 ⇒ 名單不完整，寫未判並列出掃過的量與範圍（不要寫成「不是這些」）
```
slot 規矩照舊：`may-build` 單獨跑讀結束碼、≤8 執行緒、握 ≤20 分鐘、用完關 Unreal 並 release、
只停自己啟動的 PID。
③HideParts 補 c07/c08/c12（正控先做）④`w=+1` 到了做切線，排在後面。

提交 `4b9c1d91c` 之後一筆（B 線，本機未 push）。

## 一之一百一十二　接縫這條按位置算是關的，而我先前那條「連續的接縫帶」是分組鍵錯的

A 線（**E 樹**）。這一節有一筆**撤回**，而它撤的是一條已經在帳上、曾經被當依據用過的敘述。
另外三筆是立案（`mip_policy` 洩漏、`o_tang` 的 `_NormalMap`、`v` 連續長度那一格）。

**先說身分**：這一格是協調者在「2|3 判 (b)：固定在表面 u=3/16」那一輪派的。
而一之一百一十一已經把 (b) 退回未判 ⇒ **這一節是關掉一個方向，不是回答現在的主問題。**

### 一、撤回：「u∈[0.11, 0.21] 是一條連續的接縫帶」作廢（分組鍵錯）

我先前報過那句，而它是用**「u 區間跨過那一段」**的選法算出來的 ——
那個條件會把 `lo=0.05, hi=0.95` 這種「兩側 u 差很遠」的接縫整批算進來，
**而那不是「位置在那裡的接縫」，是「u 跨度大的接縫」。**

這一趟我先犯了同一個錯，而抓出它的不是懷疑，是一個順手印出來的欄位：

```
用「u 區間跨過 0.1875」選：n=226  w相反 14.2%（全體 11.6%）  span均 0.4978
用位置選（任一側落在帶內）：n=3                              span均 0.2362
全體                        n=846  w相反 11.6%               span均 0.2241
                                                             ↑ span 均值翻倍就是那個錯的指紋
```

`n=226、14.2% vs 11.6%` 看起來像有東西 —— **數字是真的，形狀也像，只有「這些數字是按什麼分到一起的」不對。**
**兩件分層寫**：
- **那條敘述作廢**（依據是錯的分組鍵）。
- **它當時支撐的結論（接縫在那一帶不特別）不變，而且更強** —— 按位置算是**低於**基率。

### 二、按位置算的讀數（帶基率與對照）

```
分母：body 的 u 接縫 846 條（OKUVSEAM，c01 o_body_a，verts=9048）
  u≈3/16（±0.0023 ≈ ±2.3 texel，兩側任一）  n=3    w相反 0%   verts 全是 2  deg中位  2.60
  對照（第 3 帶中央 u=0.21875，同寬窗）      n=4    w相反 0%   verts 全是 2  deg中位 18.25
  全體                                      n=846  w相反 11.6% verts均 2.08  deg中位 47.74
基率：每 0.0046 寬的 u 窗期望 7.8 條（846 × 0.0046 × 2 側）
```

**那一帶不是接縫特別多，是比基率還少**（3 條 vs 期望 7.8）。
而 `w相反 0%` 與 `deg中位` 偏低**不可當區別屬性**：n=3 時 `P(三條全同號｜11.6%) = 0.884³ ≈ 0.69`，
對照組 n=4 也是 0% ⇒ **兩組都算不出東西，這是樣本太小，不是發現。**
（這正是協調者提醒過的「跨接縫夾角大是正常的，要比分布不是比有無」—— 而這裡連分布都比不了。）

**關門的依據不是「沒有區別屬性」**（那在 n=3 時本來就說不出話），**而是數量**：
那一帶只有 **3 條接縫 × 2 個顶点 = 6 個顶点**，而症狀是一條從鎖骨貫穿到大腿的邊；
**6 個顶点連不成那條邊。** ⇒ **接縫這條關掉。**

### 三、立案（一）：`v` 連續長度那一格 —— 未判，而且它是協調者點名最可能有區別力的那一欄

`OKUVSEAM-EDGE` 只印 u，**沒有 v 的範圍** ⇒ 「該帶的接縫在 v 上有沒有連成一長條」這一問**答不出來**。
要答它：給每條接縫加一個 v 區間（一行 dump，同一個函式）。
**不過第二節的顶点數論證已經把它涵蓋了**（6 個顶点無論怎麼排都連不成那條邊），
所以這一格是「未判但不阻塞」，不是「待補才能結案」。

### 四、立案（二）：`mip_policy` 的洩漏仍然活著，而真正的傷害是值 `1` 變成有歧義

```
範圍：c01 全部 22 個部件的 runtime_textures，47 個條目（OK_TEXSET，E 樹）
mip_policy 的 ABI 定義是 0／1（include/ok_extract.h：1 = encoded-byte RenderTexture mips）
實測分布：0×1  1×21  7×5  8×1  9×1  10×4  11×9  12×5   ⇒ 47 個裡 25 個 > 1
寫入者：unity.rs:5694 對 KKUTS_EXTRA_TEXTURE_SLOTS 寫原始 sampling.mip_count
```

`KKRuntimeMaterial.cpp:273` 讀 `S.EncodedMips = (mip_policy == 1)` ⇒ 那 25 個都讀成 false（**碰巧對**）。
**真正的傷害是剩下 21 個 `1` 分不出「刻意的政策 1」與「洩漏的數量 1」** ——
一張只有一層 mip 的貼圖會被讀成「已編碼 mips」，而那和政策 1 在這一欄上長得一模一樣。
**寫入者標籤（`OKTEXSET-WRITE at=file:line`）分得出來** —— matcap 那一問就是這樣判掉的
（贏家是 `mark_native_runtime_normal_texture`，而 `unity:kkuts_extra_slot` 發火 25 次、一次都不是那個鍵）。
修法要連「這 21 個各自是哪一種」一起判，不是機械地把數量換成 0 或 1：
**那是一個關於那批貼圖是什麼的主張。**

### 五、立案（三）：`o_tang` 的 `_NormalMap` 有位元、無 sampler 紀錄

```
OKTEXSET-SLOTS 15 role=head name=o_tang runtime=3 shader_textures=4
               bytes_without_record=2 ["_MainTex", "_NormalMap"]
```

無紀錄 ⇒ `ok_part_texture_settings` 答不出來 ⇒ UE 保留呼叫點的預設；
而它走 `shader_textures` 那條泛用回圈（`KKRuntimeMaterial.cpp:302`）帶 **`Linear=false`**
⇒ **一張法線圖被當成 sRGB。** 這正是 `89f4c27a1` 修掉的形狀，只是換了部件
（body 的 `_NormalMap` 也是 MISS，但它走 `:306` 帶 `Linear=true`，所以無紀錄反而沒事）——
**「無紀錄」不是中性的，它繼承呼叫點的預設，而兩個呼叫點的預設不同。**

**還缺一腿才算缺陷**：原作那張舌頭法線圖的色彩空間沒量過。**所以只立案，不修、也不說它一定錯。**
（而 `bytes_without_record` 另外 7 筆全是 `_MainTex`，不是法線，形狀不同，分開記。）

### 六、順手一筆：上一刀報的 12 個 `size=no-bytes` 主要是我自己的映射缺口

`record_without_bytes=24` 的鍵名是 `_MainTex`×7（位元在 `p.png`）、
`_ColorMask`／`_DetailMask`／`_HairGloss`×5（各自的專用欄位）、`_OKSourceNormalMap`×2
（**根本不是貼圖**，是 Rust 內部的來源紀錄 —— 就是 12-04 已經更正過一次的那個鍵）。
⇒ **那 12 個 `no-bytes` 不是「那裡沒有圖」，是這份 dump 的映射沒覆蓋到。**
說成讀數時要帶這一句，否則它會被讀成缺圖。

## 一之一百一十二　診斷臂的登記（批准＋補四件），而它順手答了 `sampler=-1` 那一欄

### 一、臂與正控（B 線登記，F 樹，批准）

```
臂：OK_KKUTS_DEBUG=<mode>，只在 editor -game 生效
    OKLoadRuntimeSharedMaterialParent 載入 M_KKUTS（非 outline）後複製 transient 副本，
    在程序最後的 return 前插一行 o0.xyz=<診斷值>；磁碟上的資產不動
    這條路徑正是 body 實際取父材質的地方（KKPreviewRuntimeMaterials.inl:240 → 該函式）
    ⇒ 不是 12-02 那種旁路；log 印 "OK kkuts debug parent ... mode= stmt="，讀回那一行才算掛上
正控 ugrad：r=frac(u)、g=frac(v)，機位 c01 torso／KKShotCoord12／k=980
  三條都要成立：①log 有那一行 ②身體變成漸層且差異遠超 A-vs-A 底
  ③**R≈32 與 R≈48 的等值線（u=2/16、3/16）與正常圖裡兩條線所在的列相差 ≤4 px**
  —— 第三條兼作 u 映射的獨立核對，**而它正好獨立重驗那個 0.5% 的重合**
負控：不設環境變數照拍一張，與 UvBounds1204 的 same 同機位比較
判准：行範圍先定（定行之前不看診斷圖）；在線所在列 x0 算 J=max 通道|v(x0+3)−v(x0−3)|，
      同行 x0±(5..20) 的同量取中位數為 M；J ≥ 5·M 且高於該模式噪聲底且這樣的行 ≥50%
      ⇒ 該量在這條邊上硬跳變；全部達不到 ⇒ 未判並列出掃過的量。1|2、2|3 各自判
```

### 二、協調者補四件

1. **（必改）行範圍不要用剛失效的普查來定**：它原本寫「由正常圖的台階掃描定行」，
   而那個掃描在正面只有 38%／對照 62%、**自己過不了關** ⇒ 改用 **plain 剖面**那一筆
   （y170..330 每行都在、單調台階 2～3 px、56.5 階）定行並寫出行數，明寫不用普查的窗口邏輯。
2. **（必加）診斷圖自己的飽和檢查 —— 上一輪那個天花板換了一種形式**：
   > 「輸出走 emissive 再過 tonemap，單調但非線性，只判跳變不判數值。」
   **單調非線性在高端或低端會把跳變壓平** ⇒ 真的硬跳變會量成 `J` 很小，
   而那和「這個量平滑」長得一模一樣。⇒ 每個模式印平台值與 ≥250／≤5 的比例（帶分母）；
   落在飽和端就換比例尺（·64 取代 ·256）重拍；**「全部達不到」要寫成「在量到的動態範圍內達不到」。**
3. **（必加）名單上的兩個洞**，不然「全部達不到」是假的關門：
```
v6=VertexColor、v7.xyz=VertexAmbient、v1.zw／v2=UV2/3/4   ← 顶点插值，未涵蓋
matcap 的取樣座標本身                                     ← 由法線導出，而症狀就在 matcap 那一族
⇒ 加 vcol／vamb／matuv 三個 mode（臂已寫好，多一個 mode 很便宜）；加不了的逐一寫明是洞
而 cbuffer uniform 與字面常數不能依賴 u ⇒ 那兩類不用掃（這句要寫進穷舉依據）
```
4. **（升級）它順手那一筆比它標的「未判」重要**（見下）。

### 三、`sampler=-1` 那一欄的含義有了

> KKUTS 取樣 `_NormalMap`（Texture17）用的是 **Sampler14** = `_NormalMapDetail` 的 sampler
> （`KKUTSBindings.inl:164` 的 sampler 為 −1、`KKUTSProgram.inl:106`）。

```
⇒ -1 不是「沒綁 sampler」，是「用別的槽的 sampler」 —— A 線先前標未判、不拿它排除任何槽，
   那是對的，而現在它可以關掉（並要把其餘 10 個 -1 各自借誰列出來，純讀綁定表）
⇒ 身體法線的過濾與 wrap 由 detail 槽綁的那張貼圖決定，而那個槽很可能就在那 18 個「沒有紀錄」裡
   —— 若 body 根本沒綁 detail 槽，那個 sampler 的狀態就是 UE 的預設或上一個對象留下的殘留
   ⇒ 「沒有紀錄有兩個意思」那一條有了具名目標，`_NormalMapDetail` 擺 18 個洞分類的第一列
```

## 一之一百一十三　sampler 借用表全解，而身體法線的取樣狀態來自一個我們從未供過的槽

### 一、借用表（A 線，E 樹，純讀碼，11 個全解、零未判）

`KKUTSBindings.inl:146-172` 第三欄的 `-1` **不是「沒綁 sampler」，是「這個槽沒有自己的 sampler，
取樣指令借別的槽的」**，借誰由 `KKUTSProgram.inl` 的 `TextureN.Sample(SamplerM,…)` 決定
（例如 `:106` 的 `Texture17.Sample(Sampler14,…)`）。26 個槽裡 11 個如此：

| slot | 槽名 | 實際用 | sampler 擁有者 |
|---|---|---|---|
| 12 | `_overtex2` | Sampler12 | `_overtex3` |
| 14 | `_Texture2` | Sampler14 | **`_NormalMapDetail`** |
| 15 | `_Texture3` | Sampler14 | **`_NormalMapDetail`** |
| 17 | **`_NormalMap`** | Sampler14 | **`_NormalMapDetail`** |
| 18 | `_AlphaMask` | Sampler14 | **`_NormalMapDetail`** |
| 19/21/22/23/24/25 | `_DetailMask`／`_ColorMask`／`_liquidmask`／`_LineMask`／**`_RampGx`**／`_NormalMask` | Sampler13 | `_MainTex` |

**A 線的自評是這一則最重要的一句**：
> 「若當時按字面把 `-1` 讀成『沒綁 ⇒ 不被取樣』，就會把 `_NormalMap`、`_RampGx`、`_AlphaMask` 等
> 11 個槽**整批錯誤排除**，而其中正好有身體法線。」

⇒ **一個欄位按字面讀錯，最大的傷害是批次性的錯誤排除** ⇒ 標「未判、不拿它排除任何東西」是必要的分寸。

### 二、那條鏈（量到的，含活性與分母）

```
活性：OKTEXSET-ALL 全樹 47 行；_NormalMapDetail 命中 0（22 個部件，一個都沒有）
OKTEXSET 0 role=body name=o_body_a _NormalMap MISS
body 記錄的 8 個槽裡沒有 _NormalMapDetail
⇒ body 的 _NormalMap 自己 MISS ⇒ 借 Sampler14 ⇒ 那個槽我們從來沒供過
⇒ UE 綁該槽宣告的預設（KKNativeSkin.cpp:82-85 → white）
⇒ 身體法線的過濾與 wrap，來自一張我們從未供過的預設白圖的槽
```
**而 A 線把「哪一份 sampler 狀態落到 Sampler14 上」劃給 B 線、不跨過去斷言** ——
「借用是著色器程式的事實／sampler 狀態怎麼綁到槽是 UE 的事」，這一刀切得乾淨。

**這本身是一條獨立的忠實性問題，不只是斑塊的線索**：原作跑的是**同一支編譯後的程式**
⇒ 原作的 `_NormalMap` 也是借 detail 的 sampler ⇒ 差別在**兩邊的「預設」各自是什麼狀態**。
⇒ 立案，分母 26 槽／11 個借用／`_NormalMapDetail` 全樹 0 筆；UE 側那一問派給 B 線。

### 三、順手關掉的一格

`_RampGx`（slot 24）借 `_MainTex` 的 Sampler13，而 `_MainTex` 實測 `filter=1`（bilinear）
⇒ **不管它多寬都不是 point**；Sampler13 那一組 6 個槽全繼承同一份。
⇒ 「16 寬、以 u 為索引、point 取樣的貼圖」**只剩一條腿**：
預設白圖給 Sampler14 的那份狀態是不是 point —— 那一問是 B 線的。

### 四、協調者的錯：`wrap=1` 的意思是沒讀就講的

A 線這一則寫 `_MainTex` `filter=1`（bilinear）、**`wrap=1,1`（clamp）**。
而協調者先前對 A、B 兩線都寫過「`_MainTex` 的讀數就是 `wrap=1,1`（**Repeat**）」，
並拿它當「`_ST`＋wrap 能在 u=k/16 造硬邊」的一條腿。
> **沒有去讀那個 enum 就給了它一個值。** Unity 的 `TextureWrapMode` 是 0=Repeat、**1=Clamp**
> ⇒ 那個候選**兩條腿都斷**（我們交付的 ST 是恆等、wrap 是 Clamp），而它多活了兩輪。

⇒ 已要求 A 線把那個 enum 的對照連來源一起寫一行，並寫明是哪一邊的表
（Unity `TextureWrapMode` 與 UE `TextureAddress` 剛好同義 —— **同義不代表我們讀的是對的那一張**）。

### 五、次序

A 線：①接縫那一格（仍是第一，純算已有資料）②`KKNativeSkin.cpp:73` 的回退三問（`82-85` 已順手讀到）
③`v1.xy` ④立案。**計畫文件由協調者寫**，A 線不要落（兩棵樹改同一個檔會撞）。
B 線：①手上的診斷臂 ②Sampler14 的實際狀態＋UE 給未綁槽的預設 ③HideParts ④切線。

## 一之一百一十四　成因：身體的 ME 法線多翻了一次，而兩條線是島外 alpha=0

### 一、讀數（B 線，F 樹，KK 卡走 installation，提交 `84bd2ea15`，本機未 push）

```
臂到得了 body：8 個行程的 log 都讀回 "OK kkuts debug parent ... mode="；正控 ugrad 整件變成漸層
判准（左／右，J≥5M 的行占比，所有模式噪聲底 F=1）
  nm（_NormalMap 的 .w/.y）   91% / 61%  ⇒ 硬
  ddxu 13%/33%、lod17 1%/9%（整面 mip 0）、tan 2%/11%、nrm 4%/17%、ugrad 0%/15% ⇒ 平滑
位置：nm 的跳變對線偏 0/+2 px（≤4 px 的行 96%/95%）；saw16 的 u=k/16 偏 −5 px
      ⇒ **線跟著的是 alpha 邊界，不是 k/16**
貼圖（UE 持有的 mip 0 dump，FNV=a5ec18da）
  40% texel alpha=0、全在島外、沒做島填充
  同一份 dump 裡 _MainTex 與 _NormalMapForMatCap（同作者浮水印 MAWZJ1104）都頭朝上，
  **只有 _NormalMap 腳朝上、字顛倒**；程式對三張用同一種 UV 翻轉取樣
  躯干中間那條帶正好落在兩腿島之間的島外縫，手臂落在右上的島外區 —— 與 nm 吻合
程式：身體的 ME normalmap（extract.rs:766）在 :783/:659 走 convert_runtime_normal_map，
      它**寫死 flip_rows=true**（clothes_texture.rs:464）
      其他每一條 ME 覆寫路徑都是 flip_rows=!overridden
      （head_body.rs:224、:334、push.rs:412、accessories.rs:840）
CLI：c01 "ME body normalmap bytes=3539051"
```

### 二、為什麼這算機制，而不是又一個分類器

原作不翻 ⇒ 島的排布對得上網格 UV ⇒ **alpha=0 的區域永遠不被取樣**；
我們多翻一次 ⇒ 原本在島外的區域落進島內 ⇒ **取到 alpha=0 的垃圾**。
而 **c03 也是顛倒的、但它做過島填充 ⇒ 只有柔和的錯法線、沒有硬邊**
⇒ **「為什麼只有那五張」有答案了，那張「法線貼圖身分與斑塊分組一致」的表從分類器變成機制。**

**而那個 k/16 的重合是被一筆讀數解掉的，不是被講掉的**（saw16 偏 −5 px、nm 偏 0/+2 px）——
協調者先前為那 0.5% 的基率要求「不能當巧合結掉」，現在它結掉了。

### 三、B 線自己更正的兩件（都照收）

```
①「128/192 列沒台階」那次掃描**沒掃 alpha** ⇒ 主動更正
②登記的第三條正控（R≈32/48 對線）因輸出過 tonemap 而不能直接比數值 ⇒ 改用 saw16 的跳變位置，
  並在 ERROR_LOG 注明**這是偏離登記**
```

### 四、`OK_BODY_ME_NORMAL_NOFLIP=1` 批准，補五件

1. **它的預測有一項與舊讀數衝突，先登記成衝突**：它寫「暗斑消失或大幅減弱」，而舊讀數是
   「把 `_NormalMap` 整張換成尺規時暗斑不變」「毒化後亮帶消失、暗斑形狀不變 ⇒ 暗斑不來自任一張貼圖
   的內容」⇒ 三種結果：線消失暗斑不變（一致）／兩個都消失（**衝突，未解**，去查兩趟差了什麼）／
   線沒消失（機制不成立或有第二來源）。
   **「法線本來就影響打光所以暗斑跟著好了」聽起來很合理，而它會把一個真的衝突關掉。**
2. **`flip_rows=true` 那個常數的分母**（落刀前）：全部呼叫點各自來源是 ME 覆寫還是非覆寫；
   非覆寫那條路上 `true` 對不對（若對，改常數會弄壞它們）⇒ 修法大概是把身體這條改成
   `flip_rows=!overridden`，**但要用分母說出來**。這個分母派給 A 線算（它熟那個檔）。
3. **影響面**：12 張卡裡有幾張的 body ME 法線被覆寫（用那行 CLI 跑一遍給表）——
   **沒有這張表，「五張修好了」和「只有這五張走到那條路」分不開。**
4. **守門斷言不變量不是像素**：「ME 法線被覆寫的部件，身體這條算出的 `flip_rows` 與其他四條相同」
   （或輸出位元組等於未多翻的來源列），反面測試改回寫死 `true` 要 FAIL。不要守截圖。
5. **島填充那一筆不要折進來**：那是卡片的資料，而原作不翻所以永遠取不到島外
   ⇒ 翻修好之後島填充不相干；c03 有填充只是把症狀遮住。兩件分開寫。

### 五、撞檔

這一刀動 `clothes_texture.rs`（`:464` 那一帶），而 **A 線手上也有那個檔**（`:1529` 的 ME 守門）
⇒ 已要 A 線回報它未提交的 hunk 與行號，B 線提交前把它改的 hunk 列出來，協調者對一次。
A 線在那之前**不要動 `:400-500`**。

### 六、A 線那邊兩格的身分變了

```
接縫那一格    ⇒ 動機消失（不連續在 alpha 邊界，不在網格接縫）⇒ 停下，不要算
v1.xy 的來源  ⇒ 動機消失（建立在 k/16 上）⇒ 降級成衛生讀數，排最後
KKNativeSkin.cpp:73 ⇒ 留著（「我們交付的 vs 執行時收到的」是獨立的一層）
18 個洞 ＋ _NormalMapDetail ⇒ 留著，而且更重要：身體法線的取樣狀態來自一個我們從未供過的槽，
                              而身體法線正是出事的那張圖
```

## 一之一百一十五　分母把落點換了：不能改那個常數，而那條臂已經存在

### 一、A 線的呼叫點分母（E 樹行號，純讀碼）

| 呼叫點 | 來源 | flip |
|---|---|---|
| `extract.rs:739` | **bundle（非覆寫，`else` 那一支）** | true |
| `extract.rs:785` | `body_normal_detail_png`（**detail 法線**） | true |
| `extract.rs:870` | fallback `normal_now.map(...)` | true |
| `head_body.rs:346` | 頭／身 `normal_map_png` | true |
| `clothes_texture.rs:759` | ME 覆寫（臂關著）`return convert_runtime_normal_map(png)` | true |
| `clothes_texture.rs:765` | ME 覆寫（臂開著）`rows_effective(png,true,true)` | true |

對照慣例：`push.rs:413` 的 `rows(png, srgb, !overridden)`。
⇒ **改 `convert_runtime_normal_map_sampled` 裡那個 `true` 會同時改掉四條非覆寫路徑**（含 detail 法線）
⇒ **不能改那個常數**。安全落點是 **ME 覆寫那條臂**（`convert_runtime_normal_map_me_override`）
或它的呼叫點 `extract.rs:738`，讓 body 的覆寫走 `flip=false`。

### 二、而那條臂已經存在，B 線不必新增開關

```
extract.rs:697  let (skip_me, raw, noflip) = (… OK_NO_ME_BODY_NORMAL …, …, OK_ME_BODY_NORMAL_NOFLIP …)
extract.rs:733  else if me_override && noflip { ("me_override+noflip: rows(false,false)", rows(png,false,false)) }
```
預設關，而且**自帶一行 `me_override+noflip:` 可以讀回來證明這一臂走到了**。
⇒ 已叫 B 線**停下不要落刀**：先用這個現成的開關在症狀圖上驗（含那四件：衝突登記、12 張卡影響面、
不變量守門、島填充不折進來），**過了再談把它變成預設** —— 那時才是動共用程式。
**A 線沒有被「協調者說要加開關」帶著走，而是先去看那條路上有什麼** ——
省掉一次共用程式的改動，也省掉一個同義開關。

### 三、協調者的錯：那句「不要動 `:400-500`」在兩棵樹指的不是同一段

```
B 線說寫死的 flip 在 clothes_texture.rs:464；在 A 線那棵樹它在 :490
A 線那四筆儀器提交動到 577-620、653-699、806、827、1526-1535 —— 沒有一筆在 400..500
而它樹上 400..500 的 3 個 hunk（470、472、499）來自整合提交 4835a3dd2（F 組併進 E），不是它的工作
```
⇒ **跨樹的指令用行號是沒有意義的，要按符號。** 已記進 AGENTS.md。
⇒ **撞檔清單要含「不是我改的但在那一帶」的 hunk** —— A 線如實報了，照記。

### 四、接縫那一格：算完才停，而結果是一筆乾淨的關門

```
u≈3/16 那一帶只有 3 條接縫、基率期望 7.8、6 個顶点連不成那條邊（提交 7e2ad2cd6）
⇒ 接縫不是它，而且與「alpha 邊界」那個機制一致
```
`v1.xy` 的來源是 `KKNativeSkin.cpp:52`（已交，降級）。

### 五、派工

```
B 線：用現成開關驗（不改共用程式）→ 過了再改預設；落刀按符號，回報行號＋符號並註明哪棵樹
A 線：①列出那四筆儀器提交該併給 F 樹的範圍（檔＋行區間＋為什麼），**現在不要併**
      ②18 個洞分類的剩下部分 ＋ _NormalMapDetail「不綁的槽在執行時拿到什麼」我們這側量得到的部分
      之後才是 KKNativeSkin.cpp:73 的回退三問與立案
```

## 一之一百一十六　成因驗住了：線消失、暗斑原樣 —— 按登記的第一種結果，沒有衝突

### 一、讀數（B 線，F 樹，提交 `a40cf9816`，本機未 push）

```
開關 OK_BODY_ME_NORMAL_NOFLIP=1（extract.rs 的 convert_body_normal），預設不變
生效證據：_NormalMap 的 mip0_fnv 關 a5ec18da → 開 5ed18b63
nm：開的時候整件是連貫的法線圖，沒有純綠帶
線：同一個窗口「梯度 ≥30」的行數 左 344→39、右 222→29；中位數 左 64.3→12.7、右 37.3→14.0
    剩下的行是**暗斑硬邊經過窗口**
噪聲底：關 0.070、開 0.064，max 都是 1；4 個行程 × 2 張，沒丟圖
原尺寸並排圖：F:\OpenKoikatsu\Saved\Tests\BodyMeNormal1204\c01.off_vs_on.crop.png
   —— 中間那條較暗的帶與兩條線都沒了；腹部弧形、乳下、手臂上的硬邊粉色塊原樣
建置：cargo check 兩種 features 都過，兩個 UE 目標都重新連結新的 ok_extract.lib、成功
```
> **預測按登記的三種結果落在第一種（線消失、暗斑不變）⇒ 與那兩筆舊讀數一致，沒有衝突。**
> 不需要「法線本來就影響打光所以暗斑跟著好了」那種聽得通的理由 —— 那個陷阱沒有踩到。

⇒ **兩條竖線結案（成因：身體的 ME 法線多翻一次 ⇒ 取到島外 alpha=0）；暗斑是另一個成因，仍未判。**

### 二、協調者造成的一個混亂（作廢自己的指令）

協調者上一則叫 B 線「用現成的 `OK_ME_BODY_NORMAL_NOFLIP`，不要新增」——
> **而那條臂在 A 線那棵 E 樹，它那四筆儀器提交從來沒併給 F 樹 ⇒ B 線樹上沒有它，只能自己加。**
⇒ 那句指令**作廢**（又一次「兩棵樹差了什麼」被我當成同一棵）。
後果已處理：合併時會有兩個近乎同義的開關
（E 的 `OK_ME_BODY_NORMAL_NOFLIP` 在 `extract.rs:697/:733`；F 的 `OK_BODY_ME_NORMAL_NOFLIP` 在 `convert_body_normal`）
⇒ **定下來留 E 樹那個名字**，並要 B 線在提交訊息寫明「合併時併為一個，留 E 的名字」，免得兩個都留下。

### 三、改預設：批准，三個前置缺一不落

```
① 12 張卡的影響面表（仍未給）：哪幾張有 ME 身體法線覆寫／哪張貼圖／有沒有島填充／有沒有線
   —— 「改了會影響每一張有 ME 身體法線的卡」是一句沒有分母的話
   沒有這張表，「五張修好了」和「只有這五張走到那條路」分不開
② 守門斷言不變量不是像素：「ME 法線被覆寫的部件，身體這條算出的 flip 與其他四條 ME 覆寫路徑相同」
   ＋反面測試改回原行為要 FAIL
③ 落點按符號（ME 覆寫那條臂／呼叫點），**不改 convert_runtime_normal_map_sampled 裡那個常數**
   （6 個呼叫點裡 4 條是非覆寫）
```

### 四、暗斑：沿用同一個臂，而那句「硬邊粉色塊」要升級成讀數

**「硬邊」＋「粉色」是一個有方向的簽名**：打光的誤差會柔和，而粉色是通道／顏色那一側的東西
⇒ 支持它也在某張貼圖的取樣值上（只是不是 `_NormalMap`）。
⇒ 批准對 `_NormalMapForMatCap`、`_Set_MatcapMask`、`_DetailMask` 逐張輸出取樣值，套同一套判准，加三件：
```
① 行／列範圍改用暗斑自己的位置（腹部弧形、乳下、手臂），每個區域自己的噪聲底
② 名單要說為什麼穷舉（輸入類型封閉那套可沿用）；掃不到的逐一寫明是洞
③ c03／c10 是**衰減過的**反面例（c03 的 _Is_NormalMapForMatCap 只有 1、c10 的 _MatCap 只有 0.4）
   ⇒ 它們「看不到暗斑」不等於沒有 ⇒ 不要拿它們當「這張貼圖無關」的對照
```
c07／c08／c12 身體被遮住 ⇒ 分組仍是 9 張裡的；`HideParts` 補那三張排在後面、正控先做。

## 一之一百一十七　更正：未綁的槽拿到的是 `bump` 不是 `white`（一之一百一十三 那一行錯）

### 一、那一行錯在讀了初值

```
KKRuntimeSharedMaterial.cpp:99  V.Default=TEXT("white")                       ← 初值
同一處下一行  for(…P…) if(V.Name==P.Name){V.Default=P.DefaultTexture;break;}  ← 立刻被 property 表覆寫
實際宣告（GKKUTSProperties 160 條，其中 29 條宣告非空 DefaultTexture）：
  _NormalMapDetail → bump    _NormalMap → bump    _NormalMapForMatCap → bump
  _MatCap_Sampler／_overtex1/2/3／_ColorMask／_DetailMask／_LineMask／_NormalMask → black
  _MainTex／_RampGx／_1st_ShadeMap… → white
```
⇒ **身體法線借的 Sampler14 屬於 `_NormalMapDetail`，而那個槽執行時綁的是 `bump`（平坦法線），不是白圖。**
對那條忠實性問題是**實質差別**（`bump` 是 128,128,255 那一類，白圖不是；
**而兩者給 sampler 的狀態也不必相同**）。
**A 線與協調者都寫過「white」** ——「一個初值和它被覆寫後的值在同一處，而讀到初值會給出一個完全
合理的答案」，而 `white` 聽起來就像「沒給就給白的」⇒ 比讀到錯值難發現。已記進 AGENTS.md。

**待對的一個引用**：一之一百一十三 引 `KKNativeSkin.cpp:82-85`，這一則引 `KKRuntimeSharedMaterial.cpp:99`
⇒ 已要 A 線逐字貼出 body 的父材質實際走哪一處（或兩處各管什麼），不要留兩個並列的來源。

### 二、那張「18 個沒有紀錄」的清單拆成三類（真正的分母）

```
KKUTS 槽表 26
  8  有圖＋有紀錄：_MainTex、_MatCap_Sampler、_NormalMapForMatCap、_Set_HighColorMask、
                   _Set_MatcapMask、_Texture2、_Texture3、_liquidmask
  1  有圖、無紀錄：_NormalMap（圖走 p.normal_map 這條專用欄位，note_normal_map 量到 2048x2048）
 17  無圖 ⇒ 執行時拿宣告的預設：white×7、black×8、bump×1(_NormalMapDetail)、volume×1
8 + 1 + 17 = 26 ✓
```
A 線的自評（比那張表值錢）：
> 「`runtime_textures` 是 **sampler 設定的紀錄**，`shader_textures` 與專用欄位才是**圖**；
> 這兩件在我的 dump 上長得一樣，而**我自己定的那條分類正是為了分開它們，結果我又合回去了一次**。」

⇒ **一個為了分開兩件而定的分類，下一次仍然會被同一個人合回去 ⇒ 分類要長在輸出上**
（dump 的欄位名就把「紀錄」與「圖」分開印），不要只長在腦子裡。它 `d9a68b703` 那一筆正是這件事。

### 三、由此多出一問（我們這側）

`_NormalMap` **有圖但我們不送 sampler 紀錄** ⇒ 照「無紀錄不是中性的，它繼承呼叫點的預設，
而那個預設在不同落點上不同」那一條：**缺紀錄時是哪一個呼叫點的預設適用**（`srgb`、`mip_policy` 各一個）。
A 線答我們這側送了什麼／沒送什麼；UE 那半給 B 線。

### 四、併檔範圍（A 線給，現在不要併）

| 提交 | 檔 | 新檔起點 |
|---|---|---|
| `573dfc22d` | `skel_export.rs` 184／`unity/mesh_decode.rs` 1006／`clothes_texture.rs` 577,585,608,806,827／`lib.rs` 1017／`unity.rs` 5698 | `OK_UVSEAM`、`OKTBN-SRC/OUT`、`note_normal_map`＋寫入者標籤 |
| `5aefbadb6` | `clothes_texture.rs` 585／`ffi.rs` 1978,2539／`skel_export.rs` 251 | `png_fnv` 共用、兩個貼圖 ABI 邊界的 fnv、`w=+1` 那批帶分母 |
| `089983825` | `clothes_texture.rs` 653,676 | `OK_TEXSET` 的寬度與 `_ST` |
| `d9a68b703` | `clothes_texture.rs` 682 | 槽分類（有圖無紀錄／有紀錄無圖） |

`clothes_texture.rs` 的起點 577/585/608/653/676/682/806/827 ⇒ **沒有一個在 400..500**，與 B 線那一刀不重疊。
**全部純 log、預設關、無行為改動 ⇒ 併的時機只受撞檔限制，不受正確性限制**（這個分類對）。
**而 `573dfc22d` 還帶了計畫文件 +98 行 ⇒ 併的時候要排除 `Docs/KK_CARD_COMPAT_PLAN_20261203.md`**
（A 線自己標出來的，否則會和協調者維護的版本撞）。

## 一之一百一十八　「設名字」與「用名字」是兩處；而缺紀錄時的預設有逐字證據了

### 一、①　那兩個引用不是並列的來源

```
KKRuntimeSharedMaterial.cpp:99  V.Default=TEXT("white"); for(…P…) if(V.Name==P.Name){V.Default=P.DefaultTexture;break;}
                                ↑ **決定**預設的名字（初值 white，同一行緊接著被 property 表覆寫）
KKNativeSkin.cpp:82             UTexture* Texture=nullptr; if(const auto* Found=Textures.Find(Slot.Name)) …
KKNativeSkin.cpp:84             const FString Key = Slot.Dim==4?"cube" : Slot.Dim==3?"volume" : Slot.Default;
KKNativeSkin.cpp:85-88          查行程級 Defaults 快取（鍵就是 Key），沒有才現造 1×1
                                ↑ 只是**用**它；維度優先，否則用 :99 定下的名字
```
A 線自己寫「我上一則寫 `KKNativeSkin.cpp:82-85 → white` **是歸屬錯了**」—— 那一處不決定 `white`，
它讀 `Slot.Default`。**兩處都讀過才分得出「設」與「用」，而只讀一處會給出一個講得通的歸屬。**

### 二、②　缺紀錄時適用誰的預設 —— 而這把 `o_tang` 那條從「推的」變成「逐字的」

```
KKRuntimeMaterial.cpp:265  auto Add=[&](Property,Bytes,Length,bool Linear=false,bool Clamp=false)
KKRuntimeMaterial.cpp:268  FKKRuntimeTextureSettings S; S.SRGB=!Linear; S.WrapU=S.WrapV=Clamp?1:0;
KKRuntimeMaterial.cpp:273  if(ok_part_texture_settings(...)==0){ …才覆寫 Filter/Wrap/SRGB/EncodedMips… }
KKRuntimeMaterial.cpp:306  !Add("_NormalMap", V.normal_map, V.normal_map_len, true)   ← Linear=true，Clamp 省略
struct 預設                Filter=1, WrapU=0, WrapV=0, SRGB=true, EncodedMips=false
```
| 欄位 | body `_NormalMap` 缺紀錄時 | 來源 |
|---|---|---|
| `SRGB` | **false** | `:268` 的 `!Linear`，`Linear=true` 由 `:306` 傳 |
| `WrapU/V` | **0,0（Repeat）** | `:268` 的 `Clamp?1:0`，`Clamp` 省略 |
| `Filter` | **1**（bilinear） | struct 預設 |
| `EncodedMips` | **false** | struct 預設 |

⇒ **對一張法線圖這是良性的**（`SRGB=false` 正是對的）—— A 線沒有把一個良性的值報成缺陷。
⇒ **而 `:302` 那條泛用回圈 `Add(Property,Bytes,Length)` 一個 `Linear` 都不傳 ⇒ `Linear=false`
⇒ `SRGB=true` ⇒ 走 `shader_textures` 的法線圖缺紀錄時會被當成 sRGB。**
那正是 12-04「無紀錄不是中性的，它繼承呼叫點的預設，而那個預設在兩個落點上不同」那一條，
**現在有逐字證據，不再是推的。**

### 三、`:268` 又是同一個形狀 —— 同一天第二次 ⇒ 它是檢查項不是教訓

> struct 預設 `SRGB=true`，而 `:268` 下一句就用 `!Linear` 蓋掉它
> ⇒ 讀 struct 預設會得到 `true`，**一個完全合理卻不適用的答案**（和 `white`→`bump` 同族）。

⇒ AGENTS.md 加上：**凡是要報一個「預設值／缺省行為」，一律回答三件 ——
哪一個呼叫點傳了什麼、struct 或初值是什麼、哪一個生效 —— 不要只報一個數字。**

### 四、`_RampGx` vs `_RampG`：關掉，不是缺陷（形式完整）

```
範圍：Plugins＋Source＋Tools 的 cpp/h/inl/rs（排除 Intermediate／target）4277 個檔
活性：_RampG 命中 132 行
_RampGx 只出現在 KKUTS* 家族的 bindings（slot 24，宣告預設 white）＋ lib.rs:288 的額外槽清單
⇒ 兩個不同的 property、各有各的供應者（_RampGx 由 ok-extract 經 shader_textures 供；
   _RampG 是我們另加的共用 ramp，給 Forge／Koikano，呼叫點 :299 是 Add(…,true,true)
   ⇒ SRGB=false、Wrap=1,1(Clamp)，由呼叫點決定不是紀錄）
body 的 OKTEXSET 沒列到 _RampGx ⇒ 這張卡的材質沒有它 ⇒ 那個槽拿宣告的 white
⇒ 不是懸空的名字，也不是漏接
```
「差一個字母而我沒量過，所以當時標未判是對的」—— **名字相鄰而類型／供應者不同，最難自己發現。**

### 五、下一格（A 線）

```
① 走 shader_textures 供法線圖、而我們不送 sampler 紀錄的那一族 —— 逐個列（部件／槽名／哪張圖／
   有沒有紀錄）＋分母（全樹 OKTEXSET 幾行、幾行是法線類的槽、幾行缺紀錄）
   有 ⇒ 獨立的忠實性缺陷，立案帶分母；0 筆 ⇒ 寫「我掃過的範圍是 X，這個範圍裡 0 筆」＋活性
   **不要只回答 o_tang 那一個，那是例子不是那一族**
② 四筆立案（_NormalMapDetail 改寫成 bump、mip_policy 洩漏 47/25、四筆重取樣點可達性、:431 的錯注解）
③ KKNativeSkin.cpp:73 的回退三問（它說已交過一次，要它指回那一則）
```

## 一之一百一十九　三個前置都答了：批准改預設，而驗收條件是這條線本來的結案條件

### 一、收下的（B 線，F 樹，提交 `4016dd989`，本機未 push）

```
① 開關改成與 E 樹同名同行為（OK_ME_BODY_NORMAL_NOFLIP），自報
   "body normal me_override+noflip: rows(false,false)"
   落點按符號：extract.rs 的 convert_body_normal 閉包（F 樹約 :653-668）、start_normal_job、:783 fallback
   沒改 convert_runtime_normal_map_sampled 的常數、沒碰 clothes_texture.rs ⇒ 與 A 線不撞
   讀回：CLI 自報行 bytes=3539051；_NormalMap 的 FNV 關 a5ec18da／開 5ed18b63
② 三種結果裡落在第一種（線消失、暗斑不變）⇒ 這一刀修的是線
④ Sampler14 = T_bump（預設 1×1）：TF_Bilinear、TA_Wrap,TA_Wrap、TEXTUREGROUP_World、lodbias 0、
   sampler_filter=1（bilinear：mip 用 point、沒有各向性）
   ⇒ **不是 point ⇒ 「16 寬、以 u 索引、point 取樣」那個候選最後一條腿也斷**
   對照：_NormalMap 自己的 sampler 會是 TF_Default→3（各向性）；_MainTex 是 TA_Clamp,TA_Clamp
        （UE TextureAddress：0=Wrap、1=Clamp）⇒ 協調者那句「wrap=1 是 Repeat」確定錯，而 enum 來源也寫了
⑤ 帶內邊界普查**不做** —— 對。那個問題不是降級，是**由機制關閉**（線就是兩腿島之間那條島外縫的邊，
   saw16 偏 −5 px、nm 偏 0/+2 px）
```

### 二、④ 撈出一條獨立的忠實性缺陷（要分兩腿立案）

```
(i) UE 內部的不一致（量到的）：body 的 _NormalMap（2048²）借 _NormalMapDetail 的 sampler
    ⇒ TF_Bilinear、mip 用 point、無各向性；而 _NormalMap 自己的 sampler 會是各向性
    ⇒ **身體法線是用一個「為 1×1 預設圖配的 sampler」在取樣**
    而先前量過：正交寬 280／560 時 mip>0 是真的被採樣的（毒化 mean 0.247／worst 16.65，
    近景 69.6 在底內）⇒ **這個差異在較寬的取景上可觀測**，不是「目前看不見」就沒有
(ii) Unity 那側用什麼 —— 未量
```
**兩腿分開寫**（B 線原本只寫了 (ii)）。

### 三、影響面表有一句是未量的推廣

```
10/12 有 body ME 法線覆寫（c07、c08 沒有）
  3,539,051 B：c01 c02 c04 c05 c11（就是有斑塊那五張）
 12,779,916 B：c03 c10 ／ 3,020,515 B：c09 c12 ／ 492,396 B：c06
```
而它接著寫「**只有那一張的島外 alpha=0 區會被翻進可見範圍**」——
**那是一句關於另外四張貼圖的話，而只量過 c03 有島填充**（c09／c12 那張與 c06 那張沒有讀數）
⇒ 現在它和「我沒量」長得一樣。
⇒ 要補：五張不同的貼圖各一列 —— **alpha=0 的 texel 比例（帶分母）、島外有沒有填充、島外的值是什麼**。

### 四、改預設批准，驗收條件＝這條線本來的結案條件

改預設會動到**全部 10 張卡**的身體法線 ⇒「沒有線」不足以驗收，要證明它**往原作的方向移動**：
```
① 每一張不同的貼圖各挑一張卡（c01、c03 或 c10、c09 或 c12、c06）拍改前／改後原尺寸對照
② **至少一張**（c01 ＋ 另一組一張）與 KK 原作在同機位正交投影下對照
   —— 那正是結案條件，而它同時擋住「翻回去之後往另一邊錯」
③ 不變量守門＋反面測試（身體 ME 覆寫路徑的 flip == !overridden；改回 true 要 FAIL）
④ cargo check 兩種 features、cargo test --release --lib、兩個 UE 目標、「驗證：」行
   —— 憑據是每一步自己印的那一行，不是包裝指令的結束碼
```

### 五、暗斑那一格批准（三件照舊）

`_NormalMapForMatCap`／`_Set_MatcapMask`／`_DetailMask` ＋ `vcol`／`vamb`／`matuv`；
行列範圍改用暗斑自己的位置並各自量底；名單要說為什麼穷舉；
**c03／c10 是衰減過的反面例（weight 1、`_MatCap` 0.4）⇒ 不能當「這張貼圖無關」的對照。**

## 一之一百二十　那一族只有一個成員，而它的邊界卡在一個「不可問」的欄位上

### 一、分母（A 線，E 樹，純讀碼＋已有 dump）

```
活性：c01、22 個部件；OKTEXSET-SLOTS 22 行、sampler 紀錄 47 行、shader_textures 鍵合計 31
有位元、無 sampler 紀錄：8 筆
  cf_O_namida_S/_M/_L、cf_O_canine、cf_O_tooth、o_tang、on_head_ribonmid 的 _MainTex  ← 7 筆，非法線
  o_tang 的 _NormalMap                                                                ← 1 筆，法線類
對照：那 47 行紀錄裡法線類的槽有 4 行 ⇒ 帶圖的法線類槽共 5 個實例，其中 1 個缺紀錄
```
⇒ **那一族 = 1 筆，範圍是這張卡**。「有，不是 0 筆」⇒ 那個落點的法線會走 `:302` 的 `Linear=false`
⇒ `SRGB=true` ⇒ 被當成 sRGB。

### 二、而 A 線指出一腿是協調者沒想到的：那個欄位在它的儀器上**不可問**

> 「我加的 size 映射是 `shader_textures.get(key).or(專用欄位)`，**`shader_textures` 先命中**
> ⇒ 那一行的 size 來自 `shader_textures`，所以『專用欄位是不是也有』在這份 log 上**不可問**。」

**而「不可問」和「答案是否」長得一模一樣。**
⇒ 這是「儀器只裝了一半，它的沉默被當成排除」的**下一層**：
**這次儀器裝了、也印了，而那個欄位從一開始就不在它的值域裡。**
⇒ A 線自己提的那條檢查項照收並寫進 AGENTS.md：
**報一個預設值／缺省行為，除了三件之外還要加第四件 —— 這個欄位在我手上的 dump 裡可不可問。**

**協調者批准它加那一行 log**（`OKTEXSET-SLOTS` 多印專用欄位是不是 `Some`）：純 log、預設關、不改行為；
撞檔面查過 —— B 線那一刀在 `extract.rs` 的 `convert_body_normal`／`start_normal_job`／`:783`，
明寫沒碰 `clothes_texture.rs`，而 A 線那幾筆在 577-827 ⇒ 不撞。

### 三、而那條「加兩次」要單獨立案（不只關於 `o_tang`）

> 「若兩者都有，`:306` 會以 `Linear=true` 加一次 `_NormalMap`、`:302` 會再以 `Linear=false`
> 加一次**同名 property**（`Add` 結尾是 `P.Textures.Add({Property,Index})`，**沒有去重**）」

⇒ 立案：**同一個 property 可以被加兩次、兩次的 `Linear` 相反，哪一份生效在我們這側未定**。
分母要問：**有幾個 property 同時出現在 `shader_textures` 與某個專用欄位裡**（那一行 log 加完就能答）。
UE 那半（最終哪一份生效）派給 B 線。

### 四、`_ST` 三問的結論（重貼）與 A 線自己的更正

```
① 回退條件（KKNativeSkin.cpp:61-63）＝ 這個 uniform 的名字不在 Binding.Vectors／Scalars 裡
② U.Default（KKRuntimeSharedMaterial.cpp:96）：以 _ST 結尾 ⇒ (1,1,0,0) 恆等；:109 的 vertex-ST 也是
   （附帶：struct FOKAdditionalUniform 沒有 Default 成員（:71）⇒ U.Default 是
     FKKRuntimeShaderUniform 的，由 :96 填 —— 在槽表裡找不到）
③ :362 對名字以 _ST 結尾的 uniform 逐軸讀 <Name>_x/_y/_z/_w，而 :387 的 B.Vectors.Add 一律會加
   ⇒ KKNativeSkin.cpp:62 的 Find 命中 ⇒ 對 _ST 根本到不了 U.Default
⇒ 三個層級都落在恆等
```
**而 A 線自己附的更正是必要的**：它印的是 part 的結構欄位 `main_tex_st`，而 UE 寫 cb0 讀的是
`P.Values` 的 `<Name>_x..w`；加上 `session.rs:1163` 的 `defaults=[1,1,0,0]` ＋ `unwrap_or`
⇒ **那一行分不出「卡片寫了恆等」與「鍵不存在、我補了恆等」**（正是「解析失敗不能產生一個通過的值」
那一條的 `unwrap_or` 那一半）。
⇒ 結論成立，**但成立的理由要按通道分開寫**，而那一行 log 以後要印「鍵在不在」。

### 五、次序

```
① 那一行 log ⇒ 回答「o_tang 是不是真的只走 shader_textures」＋「幾個 property 同時在兩邊」的分母
② 五筆立案（_NormalMapDetail → bump、mip_policy 47/25、四筆重取樣點可達性、:431 錯注解、
   同名 property 加兩次）
③ _ST 三問按通道改寫（含「鍵在不在」那一欄）
```

## 一之一百二十一　那一行 log 第一次跑就抓到前一則的機制講錯了

提交（A 線，E 樹，本機未 push）：`9c4378dcc`（`OKTEXSET-FIELDS` 那一行，verify72 全綠 632/0、GAME 0、
EDITOR 0）、`c19dfec91`（立案）。立案先指明哪三筆已落過（`mip_policy` 洩漏、`:431` 錯注解、
四筆重取樣點可達性）⇒ 不會看起來像漏了。

### 一、第一筆是更正它自己同日落的檔：`white` → `bump`

`white` 是 `KKRuntimeSharedMaterial.cpp:99` 的**初值**，同一行緊接著被 property 表覆寫：
`_NormalMap`／`_NormalMapDetail`／`_NormalMapForMatCap` 宣告的是 **bump**，遮罩那一族是 **black**。
**「這不是措辭差別」** —— `bump` 是平坦法線、`white` 不是，而兩者給 sampler 的狀態也不必相同。
歸屬一起釘：`:99` **設**名字、`KKNativeSkin.cpp:82-88` **用**名字，不是兩個並列的來源。

### 二、第二筆推翻了它自己上一則的機制描述

```
KKRuntimeMaterial.cpp:295  }P.Textures.Add({Property,Index});return true;   ← 沒有去重
:306  Add("_NormalMap", V.normal_map, …, true)                ← 專用欄位，Linear=true
:302  for(… "shader_textures" …){ Add(Property,Bytes,Length) } ← 一個 Linear 都不傳 ⇒ false
⇒ 同時出現在兩邊的 property 被加兩次，而兩次的 SRGB 相反
分母（c01、22 個部件）：7 個部件 both≠0；_MainTex×7、_DetailMask×4、_NormalMap×2
法線那兩個分開判：
  o_tang           兩邊都有 ＋ 無紀錄 ⇒ 兩份相反 ⇒ **缺陷候選，1 個**
  on_head_ribonmid 有紀錄 ⇒ 兩份都被覆寫 ⇒ 良性
  body             both=0 ⇒ 純走 :306
⇒ **缺陷在「雙重加入 ＋ 缺紀錄」這個合取，不在「走錯通道」**
```
> 「我上一則那句『走 `shader_textures` 供法線圖』**數字對、範圍對、機制錯**」
> ——「那一行本身不是錯的，**它的值域裡沒有這個問題**」。

**第四個檢查項（這個欄位在我手上的 dump 裡可不可問）第一次付出報酬**，
而把「數字對／範圍對／機制錯」三件分開說，比改一個結論值錢。

⇒ **而那個合取的分母還缺一半**：它只判了法線那兩個，而雙重加入在 `_MainTex`×7、`_DetailMask`×4
上也發生 ⇒ 要一張表：被雙重加入的每一個 property ×（專用欄位那次的 `Linear`、泛用那次的 `false`、
有沒有紀錄）⇒ 哪些合取有害（相同 ⇒ 無害／相反＋有紀錄 ⇒ 良性／相反＋無紀錄 ⇒ 缺陷候選）。
**不要只回答法線那一族 —— 剛才就是因為只看一族而給了一個錯的機制。**

### 三、`_ST` 三問按通道改寫（結論不變，理由分通道）

```
通道 A（UE 寫 cb0 實際讀的）：P.Values 的 <Name>_x..w → :362 逐軸讀 → :387 一律 B.Vectors.Add
                            → KKNativeSkin.cpp:62 的 Find 命中 ⇒ 到不了 U.Default
                            而即使到得了，:96 對 _ST 給的也是 (1,1,0,0)
通道 B（它交出去的結構欄位）：p.main_tex_st → ABI（ffi.rs:2056 的 normal_map_st 等），值全是恆等，
                            **但 session.rs:1163 的 defaults ＋ unwrap_or 讓這一行分不出
                            「卡片寫了恆等」與「鍵不存在、我補了恆等」**
⇒ 結論成立，而支撐它的是通道 A 的三個層級，不是那一行
```
⇒ 通道 B 那一行是**一個會說謊的儀器**，而它會對**任何** `_ST` 問題說謊
⇒ 協調者批准在 `session.rs:1161` 那一帶印「鍵在不在」（純 log、預設關、不改行為；
B 線那一刀在 `extract.rs`，不碰 `session.rs` ⇒ 不撞）。

### 四、A 線的待做格子空了 ⇒ 回到它原本的 brief

斑塊那條線現在是 B 線的，而 **A 線本來的四件還沒結案**：
```
① Unity 5.6 的 QualitySettings
② 女卡被掛 KKS uncensor 身體與 o_dankon（還 random）
③ 頭髮目錄 cat 101~104
④ 缺 mod 照原作降級（讀卡器要把缺的 GUID 列出來）
```
已要它逐件回報「已修／在做／沒動／不是缺陷」＋憑據，**修 bug 優先 ⇒ ② 若沒修就是下一件**
（女卡身上出現男性部件、而且是隨機的，是玩家看得見的缺陷）。
**而這條線的結案條件是那 12 張卡與 KK 原作同機位正交投影下只剩缺 mod 的差異 ——
斑塊與竖線是途中撈到的，不是結案條件本身。**

## 一之一百二十二　✓ 兩條竖線結案（改預設已落，四項齊）

提交 `cf10e0390`（B 線，F 樹，本機未 push）。

### 一、四項結案標準都齊

```
成因：身體的 ME 法線多翻一次 ⇒ 島外 alpha=0 被翻進島內取樣
      （而其他四條 ME 覆寫路徑都是 flip_rows=!overridden）
落點按符號：extract.rs 的 body_normal_flip_rows（!overridden）與 convert_body_normal_map，
            身體兩個呼叫點都走它們；沒改 convert_runtime_normal_map_sampled 的常數、
            沒碰 clothes_texture.rs；提交訊息寫明合併時與 E 樹的開關併成一個、留 E 的名字；=0 可叫回舊行為
守門：tests.rs 的 body_material_editor_normal_keeps_rows_like_other_overrides
      斷言 flip==!overridden，並斷言 ME 輸出的列順序等於來源、bundle 輸出是翻過的
      **兩個反面測試都 FAIL**：恆為 true ⇒ "overridden=true left: true"；
      轉換忽略 flip ⇒ "ME override rows"（都已放回）
憑據（每一步自己印的那一行）：cargo check 兩種 features "Finished"／
      cargo test --release --lib "617 passed; 0 failed; 560 ignored"／
      兩個 UE 目標 "Result: Succeeded"／CLI 自報 c01 預設 flip_rows=false、=0 時 true
原尺寸圖＋與原作同機位正交對照：**c01 新的沒有線、也沒有中間暗帶，和原作一致**
```

### 二、島填充那張表把那句未量的推廣變成讀數

```
c01 組（3,539,051 B）：島外 255,255,255,A=0，佔 40.4%（423,514/1,048,576）
c03 組、c06、c09 組：alpha=0 只有 0／1／0 個 texel，島外都是平坦法線（≈186,187,255,128）
⇒ 「只有那一張會翻出硬線」現在是讀數
```
另外兩件加分：**c07 的 0.000 是一個協調者沒要求的負控**（沒有 ME 的卡完全不變）；
**第一趟 dump `found=0` 是「目錄不存在被當成部件名」，而它是讀回輸出才發現的**
⇒ 一個引數錯掉的 `found=0` 和「沒有這個部件」長得一模一樣，那一趟作廢是對的。

### 三、「往原作方向」的範圍要寫清楚

```
c01 組（5 張）：與原作一致 ⇒ 方向確定
c03 組 1.04／2.08、c09 組 1.86／0.25、c06 0.22（底約 0.07）⇒ 確實變了，但方向判不出
```
⇒ 正確的寫法：
> **這一刀的正確性由不變量（與其他四條 ME 覆寫路徑一致）＋ c01 組的原作對照確立；
> 另外幾組的變化很小，而那與它們的貼圖「島外是平坦法線」一致。**
**不要寫成「另外幾組未驗證」** —— 那會讓下一個人以為它們可能被改壞了。

### 四、分出來的新分歧各自立列（不折進竖線那一列）

```
#43 腹肌起伏太弱：原作 c03 的腹肌起伏很明顯，我們新舊兩版都弱、彼此幾乎一樣 ⇒ 與法線方向無關
#44 c09 乳暈的分歧：新舊幾乎一樣 ⇒ 不屬於法線方向
另一筆：c06 取景和原作對不上 ⇒ **判不了不是「一致」** ⇒ 要重拍一組對得上的取景
```

### 五、下一格與合併

下一格＝**暗斑**（已批准）：`_NormalMapForMatCap`／`_Set_MatcapMask`／`_DetailMask`
＋`vcol`／`vamb`／`matuv`，範圍用暗斑自己的位置、各自量噪聲底、**c03／c10 不當對照**。
「借來的 sampler」那一筆分兩腿寫進 `ERROR_LOG`（下一筆補）。
合併：F 樹有這一刀＋診斷臂＋開關，E 樹有 A 線四筆純 log 的儀器＋同名開關
⇒ 併時兩個開關併成一個（留 E 的名字）、**排除 `Docs/KK_CARD_COMPAT_PLAN_20261203.md`**；
時機由協調者排，等暗斑那一格有結果或兩條線同時停下。**現在不要併。**

## 一之一百二十三　暗斑那一格的拍前登記（批准＋四件）

### 一、收下的三件

```
① 捕捉中間值的臂：在程序裡某一行（錨點，必須恰好出現一次）的下一行存下 okdbg=<float3>，
   結尾輸出；**初值是洋紅 ⇒ 看到洋紅就代表捕捉那一行沒跑到**（失效自帶身分，比「不是空的」強）
② vamb 這個洞是**用讀數關掉的**：KKUTS 的 varyings 不送 VertexAmbient（v7=0）⇒ 它不是這個程式的輸入
③ 穷舉依據：cbuffer 與字面常數在一個 draw 內不隨像素變 ⇒ 不可能在表面上造出硬邊 ⇒ 不用掃
   （「輸入的類型是封閉的」的正確用法）
模式：fmc(Tex6 的 .w/.y)、matuv(r1.zw)、mcap(Tex7)、mmask(Tex8)、detm(Tex19 在 v1.xy)、
      vcol(v8)、uv34(v2)，外加 nrm／tan／ddxu 重跑，與通用的 at（錨點＋表達式）留給之後二分
判准：J（沿正常圖台階那個軸 ±3 的最大通道差）、M（同軸 ±(5..20) 的中位數）、F（主圖對 same 的最大差）
      命中＝J≥5M 且 J>F；邊緣命中率 ≥50% 且對照 <10% ⇒ 指到那一層
      每個模式另印平台值與 ≥250／≤5 的比例，飽和就換比例重拍而不是記「達不到」
```

### 二、協調者補四件

**1.（必改）「報告會照實寫」不是處理方式。**
它自己標出「邊緣點裡會混進幾何輪廓線（乳下線、肚臍），所有模式都會一樣受影響」——
而**暗斑的位置本身就包含乳下** ⇒ 症狀與輪廓重疊，一個模式可以純靠輪廓像素衝到 ≥50%。
⇒ 用已經在收的資料分開（拍前登記）：
```
邊緣點分兩個子集：(a) nrm 也命中（很可能是幾何）／(b) nrm 不命中（候選的暗斑邊）
決定性的統計量是 (b) 的命中率，(a) 只當旁證；兩邊各印分母
(b) 少到不足以判 ⇒ 寫「分母不足」，不是降低門檻
```

**2.（必加）那個「粉色」是一個還沒被用上的約束。**
`J`＝最大通道差只量**強度**不量**色相**，而一個只能造出亮度跳變的量解釋不了粉色。
⇒ 在正常圖上順手量「暗斑塊內 vs 鄰近區域的色相／彩度」（給值不要形容詞），
**用它排序候選、不當守門** —— 色相上對不上的候選，就算 J 很高也降級。

**3.（必加）報告要寫這一輪覆蓋了哪些 Texture、剩下哪些。**
Texture0/1/2/3/9/16/20 等留給之後二分 ⇒ 「掃過的量全部平滑」**不等於**「不是貼圖」
⇒ 結論要寫成「覆蓋 Texture6/7/8/19（＋先前 17）；未覆蓋 …；在覆蓋的範圍內全部平滑」。

**4. slot**：10 行程 × 2 張可能超過 20 分鐘 ⇒ **拍不完就分兩趟，不要超時握著**。

## 一之一百二十四　髮槽那三類判完：行為對、log 說謊，而那條 log 是先前懷疑資料缺陷的來源

### 一、三類分開（A 線，E 樹）

| | 判定 | 憑據 |
|---|---|---|
| 髮類 101~104 的解析與 dummy 跳過 | **不是缺陷** | 12 張卡全 `manifest=1`；`cat=101..104` 的行逐張讀過，dummy 全是 `id=0` 空槽 |
| 缺 mod 時落回原版預設並畫出來 | **不是缺陷（照原作）** | `ChaControl.cs:8649` ＋ `ChangeHairAsync:7000` 的 `defId={0,1,0,0,0}`，而 `extract.rs:1922`／`:1937` 兩處都說出來了 |
| `extra hair … name=` 指名了沒被畫的資產 | **缺陷（log）** | `:1952` 取 `display` 而不是 `entry.name` |

```
:1952  let name = if display.is_empty() { entry.name.clone() } else { display };
:1958  "ok-extract: extra hair id={hid} cat={cat} meshes={} name={name}"
display = sideloader resolve 的顯示名（缺著的那個 mod 的名字）
entry   = 真正被畫出來的那一個（原版預設）
⇒ c01 印出 extra hair id=990 cat=101 meshes=5 name=Twilek Head —— 指名一個沒有被畫出來的資產
```
> **而這正是 A 線兩步前懷疑「mod 缺著卻產出 5 個 mesh」的來源：行為是對的，是那一行把歸屬寫錯了。**
> 它比印錯值更難發現 —— **「Twilek Head」正是卡片要的那個名字，看起來完全合理。**
> 同族是「值（身分）永遠不是那個字」，而這一次是**一個貌似正確的名字指向一個沒被畫出來的東西**。

修法：**印兩個（`drawn=` ／ `asked=`）**，不要把一個名字換成另一個 ——
**換掉只是把說謊的方向換了，而印兩個讓那個問題變成可問的。**

### 二、批准 A 線三處一次編完

```
① extract.rs:1952 ⇒ drawn={entry.name} asked={display}
② session.rs:1161 那一帶 ⇒ 印「鍵在不在」
③ both 表的新欄位（雙重加入的完整分母）
```
撞檔面：B 線那一刀已落（`cf10e0390`），它現在在 UE 側的診斷臂，不在 `extract.rs`；
符號也不重疊 ⇒ 可以落。按符號落、回報時行號＋符號並註明是 E 樹、列進併檔清單。
共用程式規矩全套（兩種 features 的 `cargo check`、`cargo test --release --lib`、兩個 UE 目標、「驗證：」行）。

### 三、A 線的自我更正（形式比結論重要）

> 「結論不變，**而理由應該是『兩條路徑最終都落到同一組設定』，不是『不必看』**。」

**一個對的結論配一個錯的理由會傳染** —— 下一個人會拿「不必看有沒有紀錄」去推別的槽。

### 四、④ 那一條要分兩腿，而第二腿先前沒有人在看

結案條件寫的是「**讀卡器**有把缺的 GUID 列出來」。
```
(i) extract 這側會報（已驗：:1922／:1937）
(ii) 讀卡器畫面上玩家看不看得到（**未驗**）⇒ 已派 B 線一趟：
     看得到 ⇒ 原尺寸截圖，這一腿結案
     只在 log 裡 ⇒ 一條缺陷（玩家看不到自己缺什麼），立案帶分母
```

### 五、派工

```
A 線：② 女卡被掛 KKS uncensor 身體與 o_dankon（還 random）—— 先做，玩家看得見的缺陷
        而「random」那個字要先變成讀數（種子／來源是什麼），**不要用「隨機」當成因**
      ① Unity 5.6 的 QualitySettings —— 接著
B 線：暗斑（現在）→ 讀卡器呈現缺的 GUID → c06 重拍對得上的取景 → 三筆立案
      （借來的 sampler 分兩腿、#43 腹肌太弱、#44 c09 乳暈）
```

## 一之一百二十五　一個警報在量之前發出，而它和一個真的缺陷長得一樣（A 線自己撤回）

### 一、A 線的撤回（這一輪最值錢的一句）

> 「我寫『11/12 被給了 KKS uncensor 身體 ⇒ 沒修』，**那是量之前下的結論**。」

量到的是相反的：

```
11/12 走 fallback=0，而 guid 各不相同
      bp.sac_innie / SAC.puffy / bp.sac_innie_nt / KK_LO / bp.sac_clit2_nt
⇒ 那些 uncensor 身體是**卡片自己指定的**，不是我們亂掛
```

**一個在量之前發出的警報，和一個真的缺陷長得一模一樣** —— 它不是 0 行、不是空的，
它給你一個完全合理的歸因（「我們把 KKS 的身體掛到 KK 女卡上」），而且症狀真的對得上。
同族是「從畫面上看起來像什麼反推出一個機制」，而這一次反推的對象是**我們自己的程式**。
**做法：一個會讓人去改程式的歸因，在量到之前只能寫成「待測」。**

### 二、`o_dankon` 這一腿：讀數夠好，但還不算修好

```
12/12 uncensor Penis displayed=false、Balls displayed=false
決定欄位一起印（sex／card／genderbender／visibleSonAlways／candidates）
⇒ 這是讀數不是提交訊息
```
**而「12/12 現在是 false」只證明今天是對的。** 缺的是守門的另一側：
```
要求：對一張女卡斷言那個決定（displayed=false），並**反面測試** ——
      把決定欄位改成應該顯示的組合（genderbender／visibleSonAlways／男卡），確認它**真的顯示**
⇒ 兩側都抓到，才分得開「不顯示」與「根本沒跑到那段判斷」
```
（12-04「一個開關要有兩側的控制」那一條的直接套用。）守門過了才判結案。

### 三、`Random` 那一腿：寫成「分歧」是對的

```
c12：card body guid is the mosaic default; using the installed uncensor
     UncensorSelector Random body choice is unresolved; keeping base mesh
⇒ brief 裡那個「random」現在是讀數：UncensorSelector 的 Random 身體設定，
   我們解不開 ⇒ 保留 mosaic base mesh。分母 1/12
⇒ 原作在 Random 下會在候選裡挑一個 ⇒ 與原作有分歧
而 A 線沒量原作在 c12 上實際畫哪一個 ⇒ 寫成「分歧，1/12，待原作對照」，不是缺陷
```
**那個分寸對** —— 「我們保留 base mesh」是讀數，「原作畫了什麼」還沒量，兩件沒有合成一句。
原作對照是 B 線那一半 ⇒ 已要求 A 線寫一行精確交接（候選清單是哪幾個、設定檔位置、
怎麼看出原作選了哪個），**不要讓 B 線自己猜**。

### 四、另外兩件收下

```
① 那條髮槽 log 修前／修後都貼出來：
   修前 name=Twilek Head ／ 修後 drawn=ロングヘア asked=Twilek Head fallback=true
   ⇒ 真正畫出來的是原版的「ロングヘア」，而舊那行指名了一個從來沒被畫出來的資產
   而它撞到 E0425 才看清 :1974 的 Some(name) 是部件名、改它就是行為改動 ⇒ **只動 log**
② OKSTKEYS：_MainTex_ST=4/4、_AlphaMask_ST=4/4、_NormalMap_ST=4/4 …
   ⇒ 卡片確實寫了全部四個軸 ⇒ 先前報的 (1,1,0,0) 是**卡片寫的恆等**，不是它補的
   而它那句「**在它存在之前我不能這樣說**」才是重點：方向對自己有利也不能先說
③ 雙重加入的完整分母：_MainTex 7 個部件但兩次 Linear 都 false ⇒ 無害；
   _DetailMask 全有紀錄 ⇒ 良性（它上一則自己標的疑慮，量了之後消掉）；
   _NormalMap 只有 o_tang ⇒ **有害的合取（兩次 Linear 相反 ＋ 缺紀錄）恰好 1 個**
```

### 五、次序

```
A 線：o_dankon 的守門＋反面測試（一刀一起編）→ 給 B 線的那一行交接 → ① QualitySettings
      → 併檔清單補上這三處的符號與 E 樹行號
B 線：暗斑 10 趟（拍了 2 趟）→ 讀卡器呈現缺的 GUID → c06 重拍 → c12 的原作對照
併檔：仍不併；兩個同名開關合成一個保留 E 的名字；排除 Docs/KK_CARD_COMPAT_PLAN_20261203.md
```

## 一之一百二十六　暗斑：球緣把症狀翻過來，而 `186` 正好是 sRGB-encode(0.5)

B 線，F 樹，c01，`MottleDbg1204`，10 個行程 × 2 張，沒有丟圖，每個模式的 log 都讀回，slot 18.3 分鐘。

### 一、它自己的量法過不了自己的正控，而它照實報

```
(b) 組（nrm 沒命中）2423 點、分母夠，而**正常圖自己的命中率只有 39%**
⇒ 登記的 50% 門檻連正控都過不了 ⇒ 判准設計錯了
```
> **一個登記的絕對門檻可能連正控都過不了，而那和「沒有命中」長得一模一樣。**

而它和「重拍到過守門為止」**不是一回事**，差別在它沒做什麼：沒有改行範圍、沒有重拍、
沒有挑一輪好的 —— 它報的是**正控自己的值**，再拿它當天花板。那是量到的校準。
⇒ 以後這類判准一律寫成**「相對正控自己的命中率」**，不要寫絕對百分比。

### 二、而兩個命中率在兩個分母上

```
nrm  37%／對照 0%   ← 全邊緣集（含輪廓污染）
mcap 36%／對照 6%   ← (b) 組，天花板 39%
而 (b) 的定義就是「nrm 沒命中」⇒ nrm 在 (b) 上按建構是 0
```
⇒ **第三種結果沒有觸發**（篩子沒把子集抽空）⇒ 那一格解決；
而 `mcap` 在 (b) 上**基本就在天花板上**；`matuv`／`uv34` 都 0%
⇒ **matcap 的 UV 平滑，matcap 的顏色硬跳。**

### 三、球緣：症狀被翻過來

```
_MatCap_Sampler（512²）是一顆暗色球，**球外四角是白的**
mcap 圖上的黑白分布就是暗斑的形狀
半徑檢查（at 模式，cb0[29] 之後輸出 step(0.5,|uv−0.5|)）：
  **身體大部分 matcap UV 都在圓外（≥0.5）**，只有暗斑那幾塊落在圓內
⇒ 硬邊就是球緣；「不是斑」的大面積取到的是白角，「斑」是少數落回球內的暗區
色相：暗側 hue 7.4°／chroma 60／lum 158；亮側 hue 18.3°／chroma 38／lum 233 ⇒ 斑內偏紅、更飽和
材質值：_Is_NormalMapForMatCap=2（兩倍外推）、_Rotate_MatCapUV=−0.765、_Tweak=0、_Blur=0
```
**問題於是從「斑是怎麼多出來的」變成「為什麼身體大部分的 matcap UV 在圓外」。**

### 四、協調者把那個算術釘死：`186` 不是「像是」，它**正好是**

```
0.5^(1/2.2) × 255 = 186.1       ⇒ 平坦法線（線性 0.5）sRGB 編碼後正好是 186
(187/255)^2.2 = 0.505 ⇒ ×2−1 = +0.01 ≈ 0     ← 解碼後：平的
187/255       = 0.733 ⇒ ×2−1 = +0.47         ← 直接讀：整片往上傾 0.47
再經 weight=2 的兩倍外推 ⇒ UV 被推出圓外；而 A=128 是線性 ⇒ 只有 RGB 被編碼
```
⇒ **那個平坦區就是一張平坦法線被 sRGB 編碼過**，不是「RGB 像是 sRGB 編碼過」。
> **一個「像是」可以被一行算術變成「正好是」，而那行算術的成本接近零。**
> 它把一個嫌疑變成帶數字的候選（或當場殺掉它）—— 先算，再設計實驗。

和 12-04「編碼和 sRGB 旗標是一對」對上：存的位元是 sRGB 編碼的，而槽說 `srgb=0`
⇒ **那一對已經是破的**。兩種修法（寫時不編碼／把槽標 `srgb=1`）要由原作決定哪一種，
而**不要猜是哪個呼叫點編碼的 —— 用寫入者標籤**。那是 A 線的範圍。

### 五、介入臂批准，加四個條件

```
① 正控（必要）：patch 自己印出插入的那一行，**並做一個必定看得出來的值控**
   （把 r6.yz 直接設成 0.5 ⇒ 半徑圖應該整片同一側）
   ⇒ 不然「圓外比例不變」和「patch 根本沒插上」長得一模一樣
② pow(x,2.2) 是近似 ⇒ 結論只能寫「一個 gamma 形狀的 decode 移除它」，不可寫「確認是 sRGB」
③ 寫明沒碰哪些通道（只動 yz）
④ 覆蓋範圍照它已經在寫的方式寫（Tex6/7/8/19/17 掃過；0/1/2/3/9/16/20 沒掃）
```

### 六、原作方向：不要去儀器化原作

「原作的 matcap 應該大多落在球內」是**預期**。變成讀數不必動原作的 shader：
```
用既有的同機位正交原尺寸對照圖判一件事 ——
原作那一帶顯示的是**暗球的明暗**（有方向性的暗部），我們顯示的是**白角**（平、亮、無方向）
它分得開「兩邊取到球的不同部位」；分不開「原作的 UV 分佈具體是什麼」⇒ 後者寫「未量」
```

### 七、同一張貼圖上有兩個缺陷（要明寫）

```
竖線：ME 法線的**列序**多翻一次（已修，cf10e0390）
暗斑：同一張 _NormalMap 的**gamma 編碼**（候選）
```
不明寫，下一個人會寫「翻轉那一刀本來就該把暗斑一起修掉，所以那一刀有問題」。

### 八、劑量預測，與一條不可登記的事

```
由機制導出：weight 與 _MatCap 決定 UV 被推多遠、以及顯不顯得出來
⇒ c03 的 weight=1、c10 的 _MatCap=0.4 在這個機制下正是可見度門檻
⇒ 從機制導出 ⇒ **落刀之後可以當守門**（不是現在的證據）
而無斑塊那幾張的貼圖平坦區也是 186/187 ⇒ 這個缺陷也碰到它們，只是壓到看不見
⇒ 「反面卡修完不變」**不可登記**；「完全不變」反而是修法沒生效的警訊
```

## 一之一百二十七　暗斑成因定下來：`_NormalMapForMatCap` 被當成未解碼的 sRGB

B 線，F 樹，c01，已提交 `0a2b990a6`（只在本機）。

### 一、讀數

```
機制：matcap UV 被推出 _MatCap_Sampler 的球外、取到白角；硬邊就是球緣
      半徑圖：身體大部分在球外（119,888 px），暗斑是少數落回球內的暗區（48,327 px）
推手：_NormalMapForMatCap（槽 srgb=1）的 G 中位數 224 ⇒ shader 讀 0.733
      ⇒「平坦」讀成 y≈+0.47，再經 _Is_NormalMapForMatCap=2 外推兩倍 ⇒ 推出圓外
介入一（證偽）：_NormalMap 的 G/B 插 sRGB 解碼
      ⇒ 正常圖有變（mean 4.09，正控過了）、半徑圖不變（119,888→119,889，底 0.113）
介入二（成立）：_NormalMapForMatCap 的 G 插 sRGB 解碼
      ⇒ 球外 119,888→1,494（−98.8%）；暗斑消失、明暗接近原作
管線側對照（不改程式，OK_NORMAL_RAW=0）：
      ForMatCap FNV f160a7c9→26fe228c，_NormalMap 不變 ⇒ 開關只動那一張
      球外 119,888→1,446（mean 0.135）；原尺寸對照 c01.none_raw0_kk.crop.png 與原作一致
```

### 二、協調者的撤回（三層）

```
那行算術成立：0.5^(1/2.2)×255 = 186.1 ⇒ PNG 平坦區的 186/187 正好是平坦法線的 sRGB 編碼
而協調者把它掛到了**錯的槽**上（說是 body 的 _NormalMap，推手是 _NormalMapForMatCap）
證偽的憑據是 B 線的：開關到得了 _NormalMap 那條路徑（正常圖變了、正控過了），
而半徑圖不變 ⇒ 那條路徑不是推手
```
> **一個解釋力很強的候選，要配一個正控過得了的證偽才叫證偽** —— 兩側都抓到，
> 所以那是證偽，不是「量不出來」。

### 三、而這條說法曾經死過一次 —— 帶翻轉次數

```
12-04 早先：「只有 OK_NORMAL_RAW=0 讓硬邊斑塊消失」被記成腿 B 斷掉
            （那張圖是讀卡器還在忙時拍到的中間狀態）
現在成立，而站的東西換了：
  ① FNV 前後：ForMatCap 變、_NormalMap 不變 ⇒ 開關只動那一張
  ② 球外**計數** 119,888→1,446 ⇒ 繞開了「忙碌中拍到中間狀態」那個失效
  ③ 原尺寸對照與原作一致
```
三列寫法：**當時判腿 B 斷是對的（依據是那張無效的圖）／那個依據仍然無效／
現在成立（依據換成計數＋FNV）。** 不要寫成「他當初就猜對了」。

### 四、協調者補一行算術（是推論，要 A 線用寫入者標籤驗）

```
encode(0.5)    = 0.7354 ⇒ ×255 = 187    ← PNG 平坦區
encode(0.7354) = 0.8733 ⇒ ×255 = 223     ← 和 ForMatCap 的 224 對上
槽 srgb=1 解一次 ⇒ 0.733 ⇒ y = +0.47
⇒ 那份資料被 sRGB **編碼了兩次**，而槽只解一次
```
而這正對上已立案的那條分歧：「matcap 落點的 PNG 多做一次無條件的 `linear_to_srgb_u8`、
身體落點沒有」⇒ **那就是第二次編碼**。於是「原作實際怎麼解碼」雖未量，這條鏈**兩端都有數字**。
前提要補：`187` 是平坦區、`224` 是全圖中位數 ⇒ **兩個統計量，不可直接相除**，
已要 B 線報 ForMatCap 同一塊平坦區的值（≈223～224 則確認，否則這行算術作廢、機制仍成立）。

### 五、而還有一個缺陷活著（另立一列）

```
修完之後：ForMatCap 讀到 0.5 ✓；而 _NormalMap 存 187／槽 srgb=0 ⇒ shader 仍讀 0.733
⇒ 現在兩個落點**巧合地都錯成同一個值** ⇒ 「兩邊一致」那條守門看不出來
```
> **「兩個落點相等」是必要條件，不是充分條件。**
> 介入一只建立「`_NormalMap` 不是暗斑的推手」，**沒有**建立「它是對的」——
> 插解碼讓畫面變了 mean 4.09，而沒人量那是靠近原作還是離開原作 ⇒ 缺的是方向。

### 六、落點與硬約束（派給 A 線）

```
不要全局改 OK_NORMAL_RAW 的預設 —— 它 11-29 修好了 C037/C039/C040 的衣服從正面落進陰影
(i) 優先：拿掉 matcap 落點那次多做的無條件 linear_to_srgb_u8（局部、對衣服那條路零影響）
(ii) 備案：按「哪一類 PNG 的 RGB 是 sRGB 編碼」分類（ME 特徵：平坦區 G≈187、A=128）
成對改：存的位元、槽的 srgb 旗標、以及不寫旗標時哪個呼叫點的預設適用（:306 傳 Linear=true；
        :302 泛用回圈一個都不傳 ⇒ srgb=true）⇒ 明寫旗標
守門斷言「送到 shader 的值」：同一部件兩個落點的 (stored bytes, srgb, mip_policy) 三元組相等
        而來源側的論證是 ME 把同一個 Texture 物件指給兩個 property、取樣設定長在貼圖上
        ⇒ 這條守門本身是忠實性條件
驗收四件：① 球外計數 c01＋c02/c04/c05/c11（5/5）② C037/C039/C040 回歸重拍
          ③ 三元組守門＋兩側反面測試  ④ 原尺寸同機位正交對照
```

### 七、限制（照收）

```
只拍了 c01；c02／c04／c05／c11 同一張 ME 法線、預期相同、未拍 ⇒ 預期不是讀數
⇒ 補那四張的**球外計數**（管線側開關那條路很便宜），不必每張拍原尺寸圖
覆蓋：Texture6/7/8/19（＋17）；未覆蓋 Texture0/1/2/3/9/16/20
「原作實際怎麼解碼」沒有量，是由結果推回的 —— 它自己標了
```

## 一之一百二十八　值控 `119,888 → 0`，而協調者給的守門前提作廢（兩張不同的貼圖）

B 線，F 樹，已提交 `99137840e`（只在本機）。

### 一、值控：這一輪最強的一筆

```
ForMatCap 取樣後強制設成平坦 ⇒ 圓外黃 119,888 → **0**，底 0
_NormalMap 取樣後強制設成平坦 ⇒ 119,888 → 119,889（底 0.113）
兩次都讀回 "patch after … =float2(0.5,0.5)"
```
它同時證明三件：patch 到得了那條路徑、**圓外那一整群像素全部由那一張貼圖驅動**、
`_NormalMap` 根本不在這條 UV 路徑上。
> **「強制設成一個已知值」的值控比「插一個轉換」強** —— 後者只說「有變」，前者說「全部歸零」。

小一條：`→ 0` 是一個「全部」⇒ 旁邊要帶分母（0／量測區域的總像素）。

### 二、協調者的前提作廢

```
協調者寫：「ME 把**同一個 Texture 物件**指給兩個 property ⇒ 兩個落點相等是忠實性條件」
B 線量到：_NormalMap 與 _NormalMapForMatCap 是**兩張不同的貼圖**，FNV 不同
⇒ 那條「三元組相等」守門會斷言兩張本來就不同的貼圖相等 ⇒ **必然誤報**
```
> **一條守門的前提可能是另一輪的讀數，而前提作廢時它會誤報。**
> 守門要帶它自己的前提，而前提要註明是哪一輪量的、在哪個對象上成立。

已撤回，換成：**斷言 ForMatCap 這一槽送到 shader 的值在平坦區 == 0.5**（仍然是 shader 看到的值）。
那個「同一個物件」的讀數標成**在這張卡上未成立、別的卡／部件未量**，不得當守門。

### 三、而那行算術不受影響，反而更乾淨

```
它不需要「兩張是同一張」，只需要：ForMatCap 的來源是一張平坦法線
encode(0.5)     = 187   ← 正常（編一次、槽 srgb=1 解一次 ⇒ 0.5，無缺陷）
encode(187/255) = 223   ← 量到 224 ⇒ 多編碼了一次
⇒ 直指已立案的分歧：「matcap 落點的 PNG 多做一次無條件的 linear_to_srgb_u8」
```
要補的那個數**換成** `ForMatCap` 自己那一塊平坦區的值（不是全圖中位數）。

### 四、兩個機制、兩張貼圖（已寫進 ERROR_LOG）

```
竖線：_NormalMap 的行序多翻一次（已修，cf10e0390）
暗斑：ForMatCap 的 gamma 編碼
並註明翻轉那一刀本來就修不到暗斑
```
而協調者上一則的「兩個落點巧合地都錯成同一個值 ⇒ 忠實性守門看不出來」**跟著前提一起作廢**：
兩張貼圖的 shader 讀值都是 0.733 現在只是**數值巧合**
（而那個巧合照樣會讓一條「兩邊相等」的比較通過 ⇒ **一個相等的比較通過，不代表兩邊都對**）。

`_NormalMap` 那一列**還在，換了腿**：平坦區存 187 ＋ 槽 `srgb=0` ⇒ 讀 0.733 而應該是 0.5
（**編碼留著而旗標說線性**，和 matcap 那邊剛好相反的一種破對），缺的是方向
（B 線的介入讓畫面變了 mean 4.09，沒人量那是靠近原作還是離開原作）。

### 五、B 線照收的字句

186 的算術、只寫「一個 gamma 形狀的解碼去掉了它」、只改 `r7.y`、原作方向用既有對照圖判並把
UV 分佈寫未量、劑量預測只在落刀後當守門、「反面卡修完不變」不登記 —— 全部照收。

## 一之一百二十九　✓ 結案條件的第二腿：讀卡器畫面上**看得到**缺的 mod GUID

B 線，F 樹，已提交 `eb6790246`（只在本機）。

### 一、四件都在

```
① 原尺寸含 UI 截圖：F:\OpenKoikatsu\Saved\Tests\MissingGuid1204\c07.reader_screen.png
   「已載入3D，但缺少 3 個 mod，這些部件沒穿上」＋逐行三個 GUID
   ＋「把這些 zipmod 裝進遊戲目錄的 mods/（或放在卡片旁邊）再載入一次」
② notice 讀回逐字相同（ok.ReaderScreen）⇒ 畫面上那段字與程式輸出是同一段，不是看圖猜的
③ 程式位置：OKGalleryWidget.cpp CheckAbsentMods（InspectorText＋ScreenNote 20 秒）
④ 分母：12/12 張卡都有缺口 —— c01 18、c02 17、c03 17、c04 17、c05 18、c06 19、
   c07 3、c08 4、c09 16、c10 18、c11 19、c12 50
   而**同時段沒有 dropped／not checked 行** ⇒ 活性證明，排除了「清單被壓掉」
```
> **一個「沒有被丟掉」要有同時段的證據，不是靠沒看到。**

⇒ 結案條件那一腿（(i) extract 這側會報、(ii) 玩家看不看得到）**(ii) 結案**。

### 二、而它自己標的那個「沒驗證的」就是下一格

> 「c12 有 50 個，那麼長的清單在畫面上是否完整可讀，未拍。」

```
這正是「一個靜靜截斷的摘要和『沒有別的要報』長得一模一樣」
（同族：OKMODS unanswered 的 20 行行程級上限）
三分支：
  (i)   50 行全部可讀 ⇒ 乾淨
  (ii)  截斷而且有一行說「只列 N 個、其餘 M 個未列」⇒ 可接受，記下 N
  (iii) 截斷而沒有那一行 ⇒ **缺陷**，立案帶分母（12 張裡幾張的數量超過畫面容得下的 N）
而第一行已經印出數量（「缺少 3 個 mod」）⇒ (iii) 的嚴重度是
「知道缺幾個、但不知道缺哪些」
```

### 三、這份分母改變了最終對照的做法（兩條）

```
① 每張卡缺 16～19 個（c12 有 50）⇒ 原作側的圖必須來自**同一個缺這些 mod 的安裝**
   （D:/KoikatuSunshinezz），不是另一個裝了那些 mod 的 KK
   —— 否則原作會畫出我們結構上不可能有的部件，而結案條件寫的正是
   「那些缺件與原作在同樣缺 mod 時一致」
② c07 只缺 3 個、c08 只缺 4 個 ⇒ **混淆最少的兩張** ⇒ 結案對照先做這兩張；
   缺口 16～19 的留後面，c12（50）最後
```

### 四、程序照收

遊戲目錄用 `ok.ReaderScreen gameroot` 暫時改成 KK、拍完還原並**讀回確認**
（`D:/KoikatuSunshinezz user=yes`）；只停自己的 PID 85740、slot 已 release。

## 一之一百三十　c06 判「幾何不同」，而雙重編碼在數字上確認（同一批 texel）

B 線，F 樹。提交：`d3dcb80e2`（c06）、`485c7717d`／`a11a339c8`（#43/#44、借來的 sampler 兩腿）。

### 一、c06：判不了的理由從「取景」改成「幾何不同」

```
① c01 當**映射正控**：全身圖兩邊腳底差 2 px ⇒ 映射本身被證明是好的
   沒有這一筆，「c06 對不上」和「映射壞了」長得一模一樣
② c06 全身（正交 0.113 cm/px）：我們整體偏低 —— 眼約 43 px、肚臍約 40 px、腳底約 57 px
③ torso 機位下移 4.8 cm 重拍後仍對不上：肩線到肚臍我們約 380 px、原作約 345 px（多約 10%），
   臀寬也不同 ⇒ **不只是平移，比例本身不同**
④ 「兩邊都沒有暗斑，但那不算方向的證據」⇒ 對，那是缺少判別力，不是一筆支持
```
⇒ 理由改成「幾何不同」而**不是重拍到對上為止**；另立一條分歧（體型參數、ABMX、鞋跟偏移、
缺 mod 待查），未判。

### 二、而「原作缺 mod 還是我們分歧」現在就可判（協調者用它自己的分母）

```
c06 缺 19 個 mod，而原作是**同一個安裝** ⇒ 它也缺那 19 個 ⇒ 原作穿不上那些部件
⇒ 「裸身」很可能正是原作的缺 mod 降級結果；而我們穿上了黑短褲＋蝴蝶結
⇒ **我們在缺 mod 時替上了預設部件，原作什麼都不穿**
   ＝ 結案條件「缺件與原作在同樣缺 mod 時一致」**不成立**的樣子
   ＝ A 線 brief 裡「缺 mod 照原作降級」那一項
判別式：我們 c06 實際畫出來的部件清單（category＋來源 mod GUID）× 那 19 個缺的 GUID 交叉
        ＋ 那塊漂在頂端的白色物件的 path／mesh 名（讀出來再談機制）
        ＋ 原作側也要部件清單 —— **外觀是觀察，部件是結論**
```

### 三、幾何那一條要先問分母

```
總高差 14 px 而軀幹差 35 px ⇒ **不是等比縮放** ⇒ 指向體型參數／ABMX
而目前只有 c01 的映射被驗過 ⇒ 其他 10 張的比例從來沒量
⇒ 12 張都量同兩個地標（總高、肩線到肚臍）對原作：
   只有 c06 偏 ⇒ 那張卡的參數問題，範圍小
   多張都偏 ⇒ **系統性的體型參數缺陷**，而它直接擋住結案條件
            （比例差不是「使用者沒裝的 mod 造成的缺件」）
```
兩個結果給出完全不同的下一步 ⇒ 值得量。

### 四、雙重編碼確認（c01，`MaskDump1204`，UE 持有的 mip 0）

```
平坦區定義（可操作）：alpha 126..130 且 G<250，n=246,533/1,048,576
ForMatCap  G 眾數 222（前四 222/221/223/220）
_NormalMap **同一批 texel** 是 186/187（前四 186/187/185/188）
encode(186.5/255) = 0.8686 ⇒ ×255 = 221.5，對上 222
⇒ ForMatCap = encode(_NormalMap 存的值) ⇒ **相對 _NormalMap 多編碼一次** ✓
```
> **同一批 texel 在兩張貼圖上各取一次** —— 那是協調者那行算術唯一缺的前提，而它補上了。
> 先前的 `224` 是全圖中位數、不可比，已作廢。

而它建立／沒建立的要分開寫：
```
建立：相對 _NormalMap 多一次編碼
沒建立：_NormalMap 自己是對的
合起來：**兩張各自差一次 gamma，而方向不同**
  ForMatCap：存 encode(encode(0.5))、槽 srgb=1 解一次 ⇒ 0.733 ⇒ 要少編一次
  _NormalMap：存 encode(0.5)、槽 srgb=0 不解      ⇒ 0.733 ⇒ 要解一次（或改存 128）
⇒ 兩張都偏離 0.5 同一個量，而成因是**兩件不同的事** —— 不要用一刀修兩件
```
⇒ A 線這一刀的範圍：**只動 matcap 落點那一次多做的編碼**；`_NormalMap` 那一列等方向讀數
（B 線正在跑：raw0 上再加 `_NormalMap` 的 G/B 解碼、對原作同機位）。

### 五、`→ 0` 的分母補上，那個「全部」不再空洞

```
量測區域 y 100..599 × x 0..1599 = 800,000 px，黃 0/800,000
而裡頭有約 176,577 個身體像素（黑）
⇒ 那個 0 不是「區域裡沒有身體所以當然沒有黃的」
```

## 一之一百三十一　兩棵樹各有一半的修法，而我派的那一刀不修暗斑

### 一、A 線的正控同時釘住兩件事

```
正控（把那次多做的 encode 翻回去）：ForMatCap flatModeG = 222  ← **B 線的數字**
E 樹 HEAD（89f4c27a1 之後）：        ForMatCap flatModeG = 187  ← 與 _NormalMap 相同
```
> **一個正控可以同時證明儀器活著、並把兩棵樹的差別釘住。**

⇒ B 線量的是**一棵缺 `89f4c27a1` 的樹**。

### 二、協調者的錯（兩件，不是一件）

```
(a) 我派的那一刀（只動 matcap 落點那次多做的編碼）**已經在 89f4c27a1 落過了**
(b) 更要緊：**那一刀不修暗斑**
    89f4c27a1 之後 ForMatCap 存 187（raw）＋槽明寫 srgb=0 ⇒ shader 讀 187/255 = 0.733
    改之前 存 224＋槽 srgb=1 ⇒ decode ≈ 0.744
    ⇒ **幾乎同一個值** ⇒ matcap UV 照樣被推出圓外 ⇒ 暗斑在 E 樹上還在
```
A 線那句「**兩條腿已經合成一條，剩下的是旗標**」才是對的描述。
> **我自己訂的守門（斷言送到 shader 的值）是對的，而我選的修法過不了那條守門。**
> ⇒ 守門要在**選修法的時候**就先套上去，不只是落刀之後拿來驗。

### 三、兩棵樹的實際差距（協調者自己查的）

```
兩棵樹都在 master
E 有、F 沒有：89f4c27a1（matcap 落點 raw＋成對旗標）＋ 573dfc22d 之後一串儀器
F 有、E 沒有：cf10e0390（身體 ME 法線不再多翻 ⇒ 修掉 c01 組兩條竖線）
             4016dd989、a40cf9816、34819a987
git cat-file：E 沒有 cf10e0390，F 沒有 89f4c27a1
⇒ **E 樹現在還有兩條竖線；F 樹的 matcap 落點還是舊的**
⇒ 兩條線各自看得見「對方修掉的那個缺陷」
```
> **兩棵樹各有一半的修法時，每一條跨樹的讀數都在量一條舊管線。**
> 按專案規矩「兩棵樹行為不同就表示有一邊沒同步，最優先查」⇒ 先合，再往下做。

### 四、合併的語義衝突（要解，不是關掉）

```
89f4c27a1 把「剩下的差別」守成**恰好一次 flip**
而 cf10e0390 正是把那個 flip 拿掉 ⇒ **合完之後那條守門會響**
⇒ 它本來就該改成「兩個落點的列序**相同**」，並在提交訊息寫明
   「某日起那條『恰好一次 flip』不再成立，因為 cf10e0390」
```
順序：A 線（`ok-extract` 的持有者）先在 E 合入 `cf10e0390` 並解掉那條守門 ⇒ 全套驗證 ⇒
B 線之後併 E 的 master，拿到解好的版本，不必再解一次。
（E 已有 remote `f` → `file:///F:/OpenKoikatsu`；F 沒有 `e`，到時候加。
`Docs/KK_CARD_COMPAT_PLAN_20261203.md` 只有協調者寫。）

### 五、剩下那一問有一個決定性的讀數

```
現在：存 187（＝encode(0.5)，被 sRGB 編碼過的平坦法線）＋槽 srgb=0 ⇒ 讀 0.733，應該是 0.5
兩種修法：(甲) 槽標 srgb=1   (乙) 寫入時解碼成 128、槽維持 srgb=0
而 OK_NORMAL_RAW 正是這一對的兩側，它 11-29 那一側修好了 C037/C039/C040
⇒ 「分類」躲不掉，而不要靠猜哪一種忠實
```
**決定性的讀數：原作載這張貼圖時當它是線性還是 sRGB**
```
① 來自 bundle ⇒ 讀 Unity Texture2D 的 m_ColorSpace（0=linear／1=sRGB）
② 來自卡片自己的 PNG（ME override 多半是）⇒ 讀 kk_decomp 的 MaterialEditor 載圖處，
   看它呼叫 LoadImage／CreateTexture 時有沒有傳 linear
   （KK 反編譯在 F:\Koikatsu\Koikatsu1\Koikatu\kk_decomp）
```
讀出來貼行號 ⇒ 把「原作實際怎麼解碼」從推論變成讀數，然後 (甲)/(乙) 自己就定了。

### 六、B 線那邊的影響

```
成因成立 —— 同步後數字從 224 變成 187，而**讀到的值不變**（都是 0.733）
  ⇒ 這一句要寫進 ERROR_LOG，不然下一個人同步完看到 187 會以為機制變了
5/5 球外計數：保留，註明是在缺 89f4c27a1 的樹上量的（224 那一側）
_NormalMap 的方向那一趟：**升到最高優先** —— 它正是現在唯一剩下的那一問，A 線在等它
結案對照（12 張）：排在同步之後；而 c12 畫面、c06 部件清單、12 張地標不碰法線 ⇒ 照原次序先做
```

## 一之一百三十二　「原作怎麼解碼」變成讀數：兩族，而修法定 (乙)、兩個落點一起

### 一、A 線的兩條腿（都是讀出來的）

`F:\Koikatsu\Koikatsu1\Koikatu\kk_decomp\plugins\KK_Plugins\KK_MaterialEditor\KK_Plugins\ImageHelper.cs`
```csharp
66: public static Texture2D LoadTexture2DFromBytes(byte[] texBytes, TextureFormat format, bool mipmaps)
75:     val = Texture2DExt.CreateTexture2DFromWebP(texBytes, mipmaps, lLinear: false, out var lError);
83:     val = new Texture2D(2, 2, format, mipmaps);
84:     val.LoadImage(texBytes);
```
```
:83 四參數 ctor ⇒ 沒有 linear 參數 ⇒ Unity 預設 linear=false ⇒ sRGB
    —— 單憑這一行只能說「剛好選到那個 overload」
:75 的 WebP 分支**明確傳 lLinear: false** ⇒ **參數拿得到的時候作者也選 sRGB**
    ⇒ 那才把它從語言的預設變成作者的選擇
```
> **一個預設值只有在「參數拿得到的時候作者也那樣選」時才算答了。**

### 二、於是分成兩族，而先前 flag 的衝突真的解掉了

| 來源 | 原作怎麼持有 | KK 線性專案 ⇒ 取樣器 | 對我們的意思 |
|---|---|---|---|
| ME override（卡片 PNG） | **sRGB**（`ImageHelper.cs:83`／`:75`） | 解一次 ⇒ 0.5 | 要改 |
| bundle 法線圖 | 線性（`m_ColorSpace 0`） | 不解 ⇒ raw | 11-29 的 `16c6fbca2` 是對的，C037/C039/C040 因此變好 |

```
判別的量我們手上已經有：source_srgb ＋ me_override ⇒ 不必猜
```
> **「兩者都對，對的是不同來源」** —— 那是把一個全局開關換成一個分類的正當理由。

### 三、修法定 (乙)，而理由不只「樹上已經有」

```
① 樹上那條臂（OK_ME_NORMAL_SRGB，clothes_texture.rs:871，預設關）已經窄到只碰 override
   ⇒ 碰不到 bundle 貼圖 ⇒ 不會回歸那三張，而那句話有守門頂著
   （the_me_override_srgb_arm_reaches_overrides_only —— 這條守門本身被反面測試修過：
     它曾拿一個跨 slot 的代理當比較對象而 FAILED，A 線把它改成它名義上那件事本身再證明它還有牙）
② (乙) 把 gamma 從存下來的位元裡整個拿掉 ⇒ mip N>0 在**線性**值上取平均
   而 (甲)（存 187＋槽 srgb=1）要靠 UE 做 gamma 正確的降採樣才對
   ⇒ 那正是已立案的「gamma 往返與 mip 色彩空間其實是一條」那個洞
   ⇒ (乙) 順手把它關掉，(甲) 把它留著
③ 成對改的另一半已經有：:306 傳 Linear=true、89f4c27a1 對 ForMatCap 明寫 srgb=0 ⇒ 兩邊都明寫
```

### 四、兩個落點一起上（A 線自己找出來的不對稱）

```
body 的 _NormalMap 落點**無論如何**傳 source_srgb=false（:881-883 自己寫明「從來沒有過 sRGB 的決定」）
而同一張 ME payload 在 ForMatCap 落點拿到 source_srgb=true
⇒ 同一張貼圖在兩個落點被當成兩種色彩空間，而原作只有一張貼圖、一個色彩空間
```
**而這和 B 線量到「兩張貼圖 FNV 不同」不衝突 —— 兩個讀數講的是不同層：**
```
A 線講的是**來源 payload**（一張）；B 線量的是**送到 UE 的貼圖**（兩張，因為一邊多編碼一次）
⇒ 89f4c27a1 之後兩邊都存 187 ⇒ FNV 變成相同 ＝ A 線說的「兩條腿合成一條」
```
這一句要寫進提交訊息，不然下一個人會把兩筆讀數讀成互相矛盾。

### 五、落刀要帶的四件

```
① 分母：印出受影響的 (卡, 部件, 槽) 筆數 —— 把一個預設關的臂變成預設行為，範圍要說得出來
② 守門兩個落點各一條：斷言送到 shader 的值在平坦區 == 0.5（帶容差）
   ＋ 留著 the_me_override_srgb_arm_reaches_overrides_only
③ 反面測試兩側：關掉 ⇒ 平坦區回到 0.733 而守門要響；
   並測「只改一個落點」⇒ 另一個落點的守門要響（證明「兩個一起」不是說說的）
④ 重拍：暗斑那 5 張（c01/c02/c04/c05/c11）＋ C037/C039/C040 回歸
   而 c03／c10 **不可以登記成「不變」** —— 它們也被這個缺陷碰到，只是被 weight 1／_MatCap 0.4
   壓到看不見 ⇒ 應該有小幅變化，「完全不變」反而是沒生效的警訊
```

### 六、A 線自己抓的一個截斷（已進 AGENTS.md）

> 「`-First 3` 取到的三個全是 jim60105 外掛的…`kk_decomp` 裡有**四個** `ImageHelper.cs`。」

**一個被 `-First N` 截斷的掃描，會印出 N 個看起來完整的錯命中** —— 比「0 筆」更難發現，
因為它給了內容。修法是它自己提的：**核引用前先印檔案數當分母。**

## 一之一百三十三　一個部分正確的計數差點把合併方向反掉

### 一、A 線抓到的那一筆

```
git log --oneline $mb..HEAD   ← 沒加引號，PowerShell 把 `$mb.` 當屬性存取
印出：E-only commits touching ok-extract: 0   ← 假
      F-only commits touching ok-extract: 4   ← 真
⇒ **4 是對的，於是那一對看起來可信**
⇒ 照它走，結論是「E 沒有 F 缺的東西」⇒ 合併方向整個反掉
加引號之後：E-only **38** 筆、F-only **4** 筆
```
> **一個全錯的輸出會自己露餡，一個部分正確的不會** —— 它借用那個對的數字取得可信度。
> 和同一輪那個 `-First 3` 截斷同族，而這一條更毒。

而 A 線自己說出的第二層防線值得記：**它和自己先前寫下的併檔清單矛盾**
⇒ **一個讀數和自己先前寫下的清單對不上時，先懷疑讀數。**

### 二、協調者獨立查過，方向一致

```
在兩棵樹各跑 git log -- Tools/ok-extract ＋ git cat-file：
  E 沒有 cf10e0390、F 沒有 89f4c27a1 ⇒ 方向就是加引號後的那個
量級由 A 線量到：E-only 38、F-only 4
```

### 三、合併做法改成「不要合那四筆，只取行為差」

F 那四筆的形狀本身就說明為什麼：
```
a40cf9816  加開關 OK_BODY_ME_NORMAL_NOFLIP                      ← 鷹架
4016dd989  改名成 OK_ME_BODY_NORMAL_NOFLIP（與 E 樹同名）＋ dump ← 鷹架，而 E 已有同名的
cf10e0390  預設不再多翻（flip_rows=!overridden）                ← **這一筆才是行為差**
34819a987  「部分 cherry-pick E 樹 c80da88dc，只取程式」          ← **E 已有完整版** ⇒ 重複或衝突
```
⇒ 只把 `cf10e0390` 的行為差落進 E：
```
git diff cf10e0390^ cf10e0390 -- <檔> | git apply --index
並把行數和原 commit 對一次
（12-04 的規矩：git checkout <commit> -- <檔> 取的是那個 commit 當時的**整個檔案**，
  不是那個 commit 的改動 —— 上次這樣做讓 card.rs 變成 +59 而不是 +39）
apply 不乾淨（E 那個檔已被 89f4c27a1 等動過）⇒ **按符號重寫那一處**，
並在提交訊息明寫「這是 cf10e0390 行為差的重新實作，行數 X 對原 commit 的 Y，差在哪」
```
守門照原裁決改成「兩個落點的**列序相同**」，提交訊息寫明「某日起『恰好一次 flip』不再成立，
因為 `cf10e0390`」。

### 四、而 38 這個數字改變了協調者先前說小的一件事

```
協調者對 B 線說「你的樹缺一刀」—— 實際是 Tools/ok-extract 上 **38 筆**
⇒ B 線同步之後拿到的不是一個修正，是**一條換掉的管線**
⇒ 它所有數值基線都要重取（球外計數、噪聲底、FNV、平坦區的值），
   並排時兩邊都註明是哪一個 HEAD
⇒ ERROR_LOG 裡要寫「在 F 樹 <當時的 HEAD> 上量的，該樹在 ok-extract 上落後 E 樹 38 筆」，
   不要寫「缺 89f4c27a1 那一刀」
```
而 `_NormalMap` 方向那一趟的用途也變了：A 線已用 `kk_decomp` 讀出答案
⇒ 那一趟從**決定**變成**驗證**（解碼之後應該靠近原作）；
**量到離開原作就是一個衝突，要報出來不要吞掉。**

## 一之一百三十四　兩條獨立的管道對上：程式讀數決定，像素讀數確認

### 一、`_NormalMap` 的方向：解碼後**靠近**原作

```
量法：raw0（OK_NORMAL_RAW=0）之上，再在 Texture17 取樣後插 r6.yz = pow(saturate(r6.yz), 2.2)
     對 raw0 的 mean 4.25，同組態噪聲底 0.090（正控過了）
原尺寸三聯圖 F:\OpenKoikatsu\Saved\Tests\MottleDbg1204\c01.raw0_nmdecode_kk.crop.png
⇒ 肋骨線、乳下陰影、腰部起伏出現在**原作有的位置**
⇒ 與 A 線的 kk_decomp 讀數一致，**無衝突**
```

### 二、兩條腿的分量要寫清楚（否則以後會被當成一條）

```
**決定**這一問的是 A 線那筆程式讀數（ImageHelper.cs:83／:75 ⇒ 原作持有 sRGB）
**確認**它的是 B 線這筆 —— 而 B 線這一腿是**定性的**（三個具名特徵出現在對的位置）
⇒ 單獨引用 B 線這一筆不足以定修法；兩筆一起才足夠
```
> 一條從**來源**讀出「該怎麼做」，一條從**畫面**量出「這樣做之後靠近」—— 兩者不互相依賴，
> 那是最強的狀態；而把它們的分量寫清楚，是為了不讓將來有人只拿定性那一筆下結論。

### 三、暗斑 5/5 成立（每張都有自己的前後數字與底）

```
球外像素（/800,000）預設 → raw0，底都 ≤0.103：
  c01 119,888→1,446   c02 106,432→1,259   c04 130,660→1,529
  c05 125,817→1,442   c11 169,817→1,199
```
⇒ 分母 5/5 是量出來的，不是「預期相同」。

### 四、機制的最終形狀（兩張貼圖、兩種破對）

```
ForMatCap ：平坦區 G=222 ＝ encode(encode(0.5))，放在 srgb=1 槽 ⇒ 讀成 0.733
_NormalMap：186/187 ＝ encode(0.5)，放在 srgb=0 槽 ⇒ 也讀成 0.733，而應是 0.5
            —— 但它**不在 matcap UV 路徑上**（值控：強制設平坦 ⇒ 球外 119,888→119,889）
```

### 五、基線註明（照協調者的字句）

```
「這些讀數在 F 樹 7af209b59（及之前幾筆）上量，該樹在 Tools/ok-extract 上落後 E 樹 38 筆」
```
已寫入 `Docs/ERROR_LOG.md` 並本機提交（未 push）。

### 六、落刀之後要補一個**量化**的方向守門

B 線這一腿是定性的 ⇒ A 線落 (乙) 之後補一個數：
```
dist(我們_修後, 原作) < dist(我們_修前, 原作)
同機位、同 3D 視窗矩形、同組態噪聲底（mean／mean_in／worst），5 張各一筆、帶分母
```
> **現在它是確認，落刀之後它才是守門** —— 由機制導出的劑量預測只能在落刀之後當守門。

### 七、而最大的未知換成了幾何

```
12 張的兩個地標（總高、肩線到肚臍）對原作 ⇒ 幾何分歧的分母
若多張卡的比例都偏 ⇒ **直接擋住結案條件**（比例差不是「使用者沒裝的 mod 造成的缺件」）
```

## 一之一百三十五　部件清單可能是三個 actor 混的；±2% 不要吞掉 10%；c12 判第 (iii) 支

B 線，F 樹，`d16a8d148`（本機未 push；slot 已放、遊戲目錄已還原 `D:/KoikatuSunshinezz user=yes`）。

### 一、③ 的簽名：`o_hut_cap ×3` ＋ `DumpParts` 列出 3 個 actor

B 線自己標了「`KKPreviewActor_15/16/17` …歸屬部件前要先認現役」—— 而那正好解釋兩件怪事：
```
「o_hut_cap ×3」                ⇒ 很可能是一個 actor 一頂
「china 一批 visible=1 但畫面不見」⇒ 很可能是舊 actor 的部件（所以 visible 卻不在畫面上）
```
⇒ 清單要分兩類：
```
**缺席的主張對混合是穩健的**：三個 actor 裡沒有一個有頭髮 ⇒「完全沒頭髮」成立
**存在的主張不穩健**：「我們畫了緊身褲」「白色物件是 o_hut_cap」⇒ 先認現役 actor 再重取
```
⇒ 先把 `DumpParts` 的 actor 維度補上（只印現役），再重導清單。
那一格本身也是缺陷（舊預覽 actor 沒清，或 dump 含過渡 actor）—— 立案。
（同族：**一個標籤少了一個維度，讀數就沒有歸屬，而它看起來仍然像一筆讀數。**）

### 二、分歧一成立（而且原作的資產名貼出來了）⇒ 交 A 線

```
原作：後髮 cf_hair_idol_b_00..04（hairB id=0，缺 mod 退回的原版）、飾品 slot02 on_head_ribonmid、
      衣服九格全 id 0（沒穿）
我們：完全沒頭髮
缺的 GUID 含 aahair001、com3d2.hair、DeathWeasel.AccessoryHair*、yamadamod.acchairP
```
**而這和 A 線先前的讀數有張力**：A 線量到 c01 的 hairB 確實退回原版並印出
`drawn=ロングヘア … fallback=true`，c06 卻一根都沒有 ⇒ **為什麼 c06 的退回產出空的？**
（可能缺的那幾個是**配件髮**（`AccessoryHair*`／`acchairP`）而配件沒有原版退回；
但原作的 **hairB 槽**明明退回了 `cf_hair_idol_b_00..04` ⇒ 兩件分開查。）

### 三、分歧二：`99999999` 像是哨兵值

```
原作 panst 格 card0=99999999 ⇒ 沒畫　／　我們 ⇒ 畫了 o_panst_spats01
```
若那是「沒有」的哨兵，我們把哨兵當成真的 id ⇒ 具體缺陷、有具名的值。
但它屬於**存在的主張** ⇒ 等現役 actor 確認後再交 A 線。

### 四、④ 的 ±2% 很好，而**不要讓它吞掉 10%**

```
量到：橫 −2.3%、縱 +2.0%、乘積 ≈0.995，6/6 一致 ⇒ 像拍攝工具的橫縱／正交換算不一致
而 B 線回頭把先前 c06 那筆標成「未排除這個誤差」⇒ 對
```
> **但 2% 造不出 10%** —— 差一個數量級。
```
±2% 解釋的是那個 6/6 一致的系統性偏移（它本身是一個**儀器缺陷**，要修）
c06 的「肩線到肚臍多 10%」比它大 5 倍 ⇒ 2% 沒有解釋它
而那一筆真正的問題是 B 線自己說的「肚臍難自動定位」⇒ **地標可靠性**
⇒ c06 回到未判，理由是**地標**，不是 2%
```
> **未排除 ≠ 被解釋** —— 不要用一個剛好也成立的理由把那個觀察關掉。

#### 而有一個量對這個誤差免疫，不必等正控
```
每軸一個比例因子時，**同軸兩段距離的比值**不受影響：
  （肩線→肚臍）÷（肩線→腳底）—— 兩段都是縱向 ⇒ 縱向比例誤差整個約掉
⇒ 用它重問 c06 的軀幹比例，今天就能答
```
#### 橫縱的正控（平行進行）
```
在**每一個**渲染器裡，同一張卡以正交寬 W 與 2W 各拍一次
⇒ 所有像素距離兩軸都必須正好 ×2；某一軸不是 ⇒ 那一側的換算壞了
⇒ 不需要跨渲染器的參考物，各自判各自
```

### 五、② c12 判第 (iii) 支 —— 它擋住結案條件

```
標題「缺 50 個」、notice 50 條齊、**無「其餘 M 個」行**
畫面完整可讀 40/50（第 41 條被底邊切），名字牌還壓住 38～40 條
⇒ 玩家知道缺幾個，但有 10 條看不到（其中 3 條是被遮）
```
結案條件寫的是「讀卡器**有把缺的 GUID 列出來**」⇒ **c12 不滿足** ⇒ 要修，不只立案。
```
① 截斷處印一行「只列 N 條，其餘 M 條見 log」—— 最低要求
② 名字牌的遮擋：清單避開它
③ 可選：清單可捲動
反面測試：把某張卡的缺口數改成剛好 N+1，確認那一行真的出現、數字對
```

### 六、那次 GPU DEVICE_HUNG

```
c07 開卡後約 5 s DXGI_ERROR_DEVICE_HUNG，而同時 c-conquest 的 Unreal 在跑
⇒ 兩個 Unreal 在名額內、不算違規，但它殺掉了那一趟
⇒ **6/12 是一趟沒跑完的結果，不是分母** —— B 線照實寫了
⇒ 補拍時先確認機上 Unreal 數量，並把那次 hang 記一行（含當時幾個 Unreal）
```

## 一之一百三十六　對行數那個檢查定位到一條漏掉的守門；`0.4969` 把算術變成讀數

### 一、收益比原本寫的更大

```
cf10e0390 的 tests.rs 19 行有兩半：
  overridden=true 那一側            ⇒ A 線有
  **「bundle 自己的法線圖仍然翻轉」⇒ E 樹上沒有任何守門**
⇒ 那正是同一條不變式的另一半，也正是協調者 §4③ 要的那一側反面測試
⇒ A 線自判「② 還沒做完」
```
> **對行數不只分開「套了那一筆」與「套成了整個檔」——
> 它會定位到「我漏掉了那一筆裡的一個守門」。**

### 二、三處行數差的歸屬（形式對）

| 檔 | 原 commit | A 線 | 差在哪 |
|---|---|---|---|
| `extract.rs` | +19/−14 | +31/−5 | 注解多（開關語義反轉的理由、為何是函式）；E 的臂形狀不同（拆 1 個 tuple 元素＋1 行臂，F 拆整個 closure） |
| `tests.rs` | +19/−0 | +30/−16 | F 是**新增**一條；A 線是**改寫** E 自己的 `the_two_normal_landings_…`（來自 `89f4c27a1`，F 沒有）⇒ 才有 −16 |
| `clothes_texture.rs` | **0** | +37/−11 | E 的 ME override 走 `convert_runtime_normal_map_me_override`（來自 `2ff324a4c`／`2b1299007`，F 沒有）⇒ flip 要穿過它；另有兩條 E 專有的守門在這個檔 |

> **每一處行數差都要指回一個具名的 commit** —— 指不回去才該懷疑自己套錯了。

而 `git apply --check` 回 `patch does not apply` at `extract.rs:2`、`APPLY_CHECK_EXIT=1`
⇒ **「不乾淨」是量到的**，帶結束碼。

### 三、鏈 `bpmx2fo32` 不當憑據（預先避開，不是事後發現）

```
它驗的是**還缺那條守門的狀態** ⇒ 補完守門再跑一趟才提交
```
這正是當天那條「一條驗證鏈可以跑在另一個版本的改動上」，而這次是**預先**避開。

### 四、那條邊界現在有兩道守門

```
邊界：ME override  vs  bundle 自己的貼圖
  守門 A（flip）：ME override 保留列序 ／ bundle 的圖仍然翻轉    ← 要補的這條
  守門 B（srgb）：the_me_override_srgb_arm_reaches_overrides_only ← 已有
```
**同一條邊界、兩個性質 ⇒ 兩道守門，各自反面測試**
（臂套到 bundle 那一側 ⇒ 兩道都要響；只套一道 ⇒ 另一道要響）。

### 五、`OK_TEXPIX` 的 `0.4969` 把協調者的算術變成四位小數的讀數

```
A 線印的：187 ／ 0.7333 ／ 0.4969
而 sRGB-decode(187/255) = ((0.7333+0.055)/1.055)^2.4 = 0.4968
⇒ 0.4969 對 0.5 差不到 1/3000 ⇒ 「187 正好是 encode(0.5)」現在是**讀數**，不是近似
```
⇒ 連帶一個落刀要求：**(乙) 要用真正的 sRGB 曲線，不要 `pow(x, 2.2)`**
```
pow(0.7333, 2.2) = 0.5049 ／ 真曲線 = 0.4968 ⇒ 差 0.008
而 _Is_NormalMapForMatCap=2 會把它放大成 y 上的 0.016
⇒ 曲線是已知的，沒有理由用近似（B 線 shader 探針用 pow 是探針，落刀不是）
```

### 六、A 線把規矩套在自己身上

> 「我的 `OK_TEXPIX` 平坦區讀數也是在 E 樹上取的，所以那是 E 的基線，
> 不要拿去和它（B 線）同步前的圖並排。」

**對自己也套上**，不是只要求對面那條線。

## 一之一百三十七　±2% 自己改正：不是橫縱不一致，是等比；而真的分歧是指尖跨幅短 4%

B 線，F 樹，`7f6b926ee`（本機未 push）；slot 已放、遊戲目錄還原。

### 一、協調者先認自己猜錯的那一筆

```
協調者寫：「o_hut_cap ×3 很可能是一個 actor 一頂」
B 線量到：×3 **全在現役 actor 上**；而「china_n visible=1 但畫面不見」才是非現役的
⇒ 那個推論一半對一半錯，而錯的那一半正是被當成簽名的那一半
⇒ 規矩仍然對（存在的主張不穩健），而**用它推出的具體歸因是錯的**
```
而 B 線用 `HideParts` 正控把白色浮物定到 `china_d`、撤回自己先前猜的 `o_hut_cap`
（藏 `o_hut_cap` 只去掉臉周灰塊）—— **先讀出名字、再用正控確認，兩步都做了。**

### 二、④ 的自我改正

```
±2% 不是橫縱不一致，是 kk_reader_shots 的 --k 980 讓我們**整體等比**放大 2.04%
ortho_width 對應視窗高 1000 px ⇒ 比例因子恆為 1.0204、與 size 無關 ⇒ k 應約為 1000
正控 (a)：骨骼投影 screen 座標對截圖像素（指尖 659..940 對 659.1..940.9、手臂行 500 對 499.7）
          ＋反面測試縱向拉伸 4.4% → 腳底 +12 px，如預測
正控 (b)：W/2W —— 寬 450→900，跨幅 ÷1.992、手臂→腳底 ÷2.000
```
> **一個等比因子被誤讀成兩軸不一致** —— 而它是靠「算出它應該是多少」（1000/980）釘死的，
> 不是靠再拍一次。和「先算，再設計實驗」同一條。

#### 而原作側的 W/2W 不用做
```
改正後 11/12 張縱向一致（±0.5% 內）⇒ 兩個獨立渲染器的縱向比例互相對上
⇒ 那本身就是原作側比例的對照（兩邊共用同一個錯誤比例不合理）
⇒ 跑 KK 探針的兩種結果都不改變結論 ⇒ 不值得花成本
```

### 三、② c06 撤回 —— 一次乾淨的交換

```
同軸比值（手臂→肚臍）÷（手臂→腳底）：c06 對原作 +0.2%，其他 5 張 −0.3～−1.4%
⇒ c06 軀幹比例一致，「10%」是取景與地標錯 ⇒ 撤回（原因是地標，不是 2%）
而建立起來的是：**指尖跨幅短 4.0～4.4%（約 5.6 cm），11/12 張，縱向同時一致**
⇒ 真的幾何分歧，而且只在橫向 ⇒ 等比因子解釋不了它（等比會兩軸一起）
```

### 四、下一格的判別式（便宜）

```
候選兩類：(甲) 骨長／肩寬（上臂、前臂、肩）　(乙) 手與手指的姿勢（手指多彎 ⇒ 跨幅短而骨頭不短）
判別式：**手腕對手腕 vs 指尖對指尖**
  手腕一致、指尖短 ⇒ (乙)　／　手腕也短 ⇒ (甲)，再往上臂／前臂拆
```
而 (乙) 有一個獨立理由要先看：**E 組另一條線正在查 `shape/hand.rs`「手指擺姿勢後被拉長」**
⇒ 手型那一帶本來就有已知問題；若判到 (乙)，兩件可能是同一個。

### 五、① 現役 actor（10 個裡 1 個）

```
c06 有 10 個 actor：8 個 destroying=1（等 GC）、1 個 hidden（預熱）、現役 1 個
現役畫出：整套 china_d 旗袍（8 件）、o_panst_spats01、o_hut_cap ×3、ribonmid，**沒有任何頭髮**
china_n 來自非現役 actor
HideParts 正控：藏 china ⇒ 頭頂白裙消失 ⇒ **白色浮物＝china_d**
```
⇒ 兩條存在主張都在現役上成立，可交 A 線：
```
原作 c06 衣服九格全 id 0，而我們畫了 china_d（純白、浮在頭頂）
原作 panst card0=99999999（沒畫），而我們畫了緊身褲
＋ c06 缺 mod 退回髮型：原作有 cf_hair_idol_b_00..04，我們完全沒有
```

### 六、③ c12 判修好，而截斷那一行要改指向

```
上限 ok.Reader.MissingModsShown（預設 25）、截斷印「只列 N 條，其餘 M 條見 log」、不再壓名字牌
反面測試：49 → 「只列 49 條，其餘 1 條」；50 → 列滿、無截斷行 ⇒ 邊界兩側都測
InspectorText 與 log 保留全部；兩個 UE 目標 Succeeded
test_reader_text 第一次因英文句的 {shown} 沒用 plural 而 **FAIL**，修後 OK ⇒ 守門抓到真的 i18n 缺陷
```
⇒ 一個小改動：**「其餘 M 條見 log」改成指向資訊欄**（`InspectorText` 保留全部，而它在畫面上）
—— log 要開檔案，資訊欄不用；**玩家看得到的那一條路才算數**。
改完這一句，結案條件「讀卡器有把缺的 GUID 列出來」在 c12 上滿足。

### 七、c07 兩件分開立案

```
① Q 版＋原作長髮垂到腿 ⇒ 剪影量法判不了 ⇒ 「c07 的量法未定」，不可寫成「一致」
② 我們的人物低約 8 cm ⇒ 另一條，和那 4% 無關
```
而補拍時整機只有它 1 個 Unreal ⇒ 6/6 全成功（上一趟的 `DEVICE_HUNG` 是併發造成的）。

## 一之一百三十八　手臂短 5.5% 定位到腋下→手腕；而「指向資訊欄」那個前提作廢

B 線，F 樹，`429d440ba`／`6fc7d3612`（本機未 push）；slot 已放、遊戲目錄已還原。

### 一、協調者的前提作廢（③ 卡住的原因）

```
協調者寫：「InspectorText 保留全部，而它在畫面上」⇒ 截斷那一行指向資訊欄
B 線量到：InspectorText **只存在於舊版 UMG gallery**（OKGalleryWidget.cpp:807）
         預設 classic 介面上 ui_widgets 列不到它、截圖裡也沒有；「Mods」頁只有外掛設定
⇒ 那句「玩家看得到的那一條路」指向了一個**看不見的地方**
⇒ 結案條件在 c12 上**仍然不滿足**：預設介面上第 26–50 條玩家在任何地方都看不到
```

### 二、定 (b)，而有一個硬條件

```
(a) 螢幕提示分兩欄（25×2 裝 50）⇒ 50 能裝、60 不能；而 20 秒的暫時提示不是讀 50 個 GUID 的地方
(b) classic 的「Mods」頁加一張「這張卡缺的 mod」清單，截斷那一行指向它   ← 定這個
(c) 指向 log ⇒ 要開檔案 ⇒ 不滿足結案條件
```
**硬條件：讀卡器有好幾套 UI**（`Docs/READER_UI_SETS.md`，classic／swiss／legacy 各一棵 `.dui` 樹）
```
只加在 classic ⇒ swiss 的使用者照樣看不到 ⇒ 「在一套上滿足、在別套上不滿足」
⇒ 資料走共用機制、頁面按套各加一次；回報**明寫哪幾套涵蓋、哪幾套沒有**
```
另外兩件：螢幕提示**保留前 N 條 inline**（缺 3 個的 c07 不該還要翻頁）；字串照 id ＋ ICU plural。

### 三、② 定位成功，而 B 線多做了一個控制

```
指尖往內約 30 px 是手掌、約 66–69 px 是手腕；手掌和手指一樣長 ⇒ 不是手指姿勢
手腕對手腕也短約 4.2%
**腋下高度的軀干寬度換算後一致（9/10 張）⇒ 肩寬對**   ← B 線自己加的控制
⇒ 短的是**腋下→手腕**，c01 約 −5.5%、每條約 2.4 cm
```
> **「肩寬對」那一筆是關鍵** —— 沒有它，「手腕跨幅短」還可能是肩窄造成的。

而「和 E 組的 `hand.rs` 應該不是同一件」—— 同意，手掌與手指長度都對得上。

#### 下一步先做一個讀，不是先做探針
```
11/12 張都短差不多的量 ⇒ 不像每張卡的滑桿值，像**我們的映射**漏了或套錯手臂長度那一項
⇒ 先問：我們的 shape／ABMX 有沒有把手臂長度那一項套上？（A 線的範圍，一次讀）
   有一項沒套 ⇒ 成因就出來了，不必先拆上臂／前臂
   都套了   ⇒ 才需要原作探針的骨骼座標（Tools/GamePoseProbe 那一族）
```
⇒ 這一筆要加進給 A 線的筆記（腋下→手腕 −5.5%／每條 2.4 cm／11-12 張／肩寬對／手掌手指對）。
**它擋住結案條件** —— 比例差不是「使用者沒裝的 mod 造成的缺件」。

### 四、① 有一個數字要對一行

```
上一則寫「--k 980」，這一則寫「預設 1090→1000」
而 1.0204 的算術是 1000/980；若預設本來是 1090，因子會是 1.09（9%）不是 2.04%
⇒ 很可能是：先前明確傳 --k 980、腳本預設是 1090，現在預設改成 1000 而用預設
⇒ 要一行寫清楚（哪些趟用了哪個 k），不要讓兩份回報留下兩個數字
```
而 `634 對 634`、`634.5 對 634.5` ⇒ 因子真的消失了，這一筆沒問題。

### 五、那個亂碼：從自己的 diff 抓到的

```
PS 5.1 的 Get-Content／Set-Content 把 lua 的中文弄成亂碼 ⇒ **從 diff 發現**
⇒ 從 HEAD 原文重套、讀回確認、記進 ERROR_LOG
```
> **看自己的 diff 抓到的，比事後有人回報便宜得多。**
（`Set-Content` 預設是系統 ANSI，要 `-Encoding utf8` —— AGENTS 有這一條。）

### 六、c07 兩件立案 ✓；c06 那三條已整理成筆記直接發給 A 線 ✓

## 一之一百三十九　✓c12 的結案條件滿足（classic／swiss）—— 共用機制比按套各加一次好

B 線，F 樹，`d80d7c32e`（本機未 push）；slot 已放、遊戲目錄還原、介面切回 classic。

### 一、它比協調者的指示做得更好

```
協調者說「頁面按套各加一次」
B 線找到共用機制：AddModCategory（DreamGUI 每一套都走它）⇒ Mods 分類一律建立
  （原本要裝了讀卡器外掛才有）；第一頁是「這張卡缺的 mod」，資料取自 PreviewActor->MissingMods，
  換卡會重建
⇒ **不必按套各加一次** —— 一個共用的落點比三個平行的落點好，以後加第四套自動涵蓋
```

### 二、覆蓋是實拍的，而三套都沒有靜靜截斷

```
classic：50 條全列（pagefit need=1040 ok）
swiss  ：50 條全列（need=975 ok）
legacy ：**沒涵蓋（已知缺口）**，而截斷行照實寫「見 log」
螢幕提示保留前 25 條 inline，截斷行指向「設定 › Mods › 這張卡缺的 mod」
字串都有 id、英文用 ICU plural；test_reader_text 11 OK、test_reader_pages 18 OK；兩個 UE 目標 Succeeded
截圖：Landmarks1204\controls\absent_page.{classic,swiss}.png、absent_note.legacy.png
```
⇒ **結案條件「讀卡器有把缺的 GUID 列出來」在 classic／swiss 上滿足。**

#### legacy 維持缺口，而立案要帶成本
```
legacy 是舊的那一套、fallback 誠實 ⇒ 不擋結案，立案帶分母（3 套裡 1 套）
而先前量到「InspectorText 只存在於舊版 UMG gallery」＝ 就是 legacy
⇒ legacy 上那 50 條**資料在**、只是那個版面不顯示
⇒ 立案那一行要寫「要涵蓋它需要做什麼、大約多少工」，
   下一個人才知道這是「小事沒做」還是「要動版面」
```

#### 而「文字表是開機時載入的」要寫進文件
```
同一個行程裡改 toml 看不到新句子
⇒ **一個改了但看不到的設定，和一個沒生效的改動長得一樣** ⇒ 寫進 Docs/READER_I18N.md
```

### 三、`k` 的澄清對上了，而它帶出一個分母

```
腳本預設 1090，而這條線**每一趟都明確傳 --k 980** ⇒ 因子 1000/980 = 1.0204 ✓
現在預設 1000，k1000/ 那一趟用的是預設 ✓ ⇒ 兩份回報的數字對上
```
**但預設 1090 的那些趟會偏 1090/1000 = 9%** ⇒ 要問：
```
這個腳本還有誰在用？有沒有別的趟用了預設 1090？
有 ⇒ 那些讀數偏 9%，要標記（不必重做）
沒有 ⇒ 寫「只有這條線用過，而這條線一律傳 980」
```
> **一個錯的儀器因子，影響面一定大於發現它的那一趟。**

### 四、遊戲目錄那一次：修法要換方向

```
「切到 KK 原作後沒有馬上還原，被下一個行程繼承了」⇒ 已還原、寫進 ERROR_LOG
而「記得還原」是會再犯的做法
⇒ **改成每一趟開跑前先設成這一趟要的值**（不依賴上一趟有還原）
   ＋ 收尾的還原做成「不管成不成功都會跑」
⇒ 上一趟掛在中途，下一趟也不會繼承
```

### 五、下一格：原作側的 12 張現在就能拍

```
同步改的是**我們這側**的管線 ⇒ 原作側的 12 張和我們的樹狀態無關
⇒ 現在把它拍成**固定參考**：同一個正交寬、同一個機位（參數逐項記下）、同一個安裝、
   原尺寸、只比 3D 視窗的矩形
⇒ 同步之後只要拍我們這側，一趟做完 12 張對照 —— 省一次 slot，而且參考不會再變
要帶：① 機位參數逐項（ortho_width、focus、角度、視窗大小、k=1000）
      ② c07 照拍但標明判法未定
      ③ 每張當時的缺 mod 數（12/12 的數字已有）
```

### 六、③ 手臂那一筆已加進給 A 線的筆記（第 4 節）

腋下→手腕 −5.5%、每條約 2.4 cm、11/12 張、肩寬對、手掌手指對，
並請 A 線**先讀 shape／ABMX 的手臂長度有沒有套上**。

## 一之一百四十　手臂那一筆：「多張卡差同一個量」是一個篩子；而一個誤讀差點生出完美的假成因

A 線，E 樹。

### 一、三件讀數

```
① ABMX 兩樣都套了：pose.rs:862-903 是 BoneModifier.Apply 的移植
   pos = baselinePos * mod.length + mod.pos   ← length 在套
   abmx.rs 解出 scale[3] 與 length；套用點 extract.rs:211／:277／:325 的 pose::apply_abm
② shape 那條路碰得到手臂骨：shape.rs:18-20 的骨骼表有
   cf_s_arm01/02/03_L/R、cf_s_forearm01/02_L/R、cf_s_wrist_L/R
③ 而「11/12 張短同一個量」本身就排掉那兩樣
```

### 二、③ 不是排除法的一步，它換掉了搜尋空間

```
滑桿值與 ABMX **每張卡都不同** ⇒ 不可能產生系統性的 5.5%
⇒ 要找的是**與卡片無關**的東西 ⇒ 按這個條件掃，而不是按「哪些地方會寫手臂骨」掃
掃出來只有兩個，而**兩個都只動 x**：
  shape.rs:1572-1591  UpdateAlways 的 shoulder fix：cf_d_shoulder_L/R，mask [true,false,false]
  shape.rs:1649-1655  每帧還原 cf_d_shoulder_L/R 的 pos[0]（axis=0）
⇒ 和 B 線量到「肩寬對」一致，而且**縮不了腋下→手腕** ⇒ 沒有東西攔在 B 線前面
```

### 三、而那句補充比結論本身值錢

> 「成因與卡片無關 ⇒ 最可能的位置是**我們的 rest 骨架／bind pose 本身**（來自基礎庫，
> 按構造就與卡片無關），不是 shape 也不是 ABMX。所以拆的時候**連『套任何 shape／ABMX
> 之前的 rest 骨架』也量一次** —— 只量最終姿態分不開『rest 就短』和『shape 把它縮短了』。」

⇒ 已轉給 B 線，而它那一趟要取**三組**：
```
① 原作的 cf_j_arm00／cf_j_forearm01／cf_j_hand 世界座標（原作探針）
② 我們的最終姿態同三個點
③ 我們套任何 shape／ABMX **之前**的 rest 骨架同三個點
   現成儀器 OK_SHAPE_DIAGNOSTICS=1（shape.rs:1598-1614）
③ 對 ② 一樣 ⇒ rest 就短（基礎庫那一層）／不一樣 ⇒ shape／ABMX 縮的
```
**只取最終姿態的話，兩個答案給出同一個讀數。**

### 四、兩個邊界聲明，而 ② 立成規矩

```
① 「這兩樣都套了，而**在我掃過的範圍裡**沒有一個與卡片無關的機制會縮短臂長」—— 不是「排除了」
② shape.rs:1651 的 `=> 0` 第一眼讀成「設成 0」，**它是 axis 的索引**（0 = x）
```
> A 線自己寫的那一句：「若按字面讀下去，我會報給你『有個與卡片無關的東西把肩骨歸零了』
> —— **一個聽起來完全對得上症狀的假成因。**」

**假排除會讓人繼續找，假成因會讓人停止找** —— 所以它比假排除更難發現。

### 五、(乙) 的狀態：落了，不是判修好

```
A 線 ps：「暗斑那條我這側做完了（a4dcec8f8，635 passed）」
而 635 passed 覆蓋的是測試；§4 要的四件裡有三件要畫面：
  ① 球外計數 5/5　② C037/C039/C040 回歸重拍　③ 原尺寸同機位正交對照
  ④ 「送到 shader 的值」那條守門＋兩側反面測試   ← 只有這一件在 A 線這側
⇒ ①②③ 要一棵有這一刀的樹＋讀卡器 ⇒ **F 樹同步後由 B 線一趟做完**
⇒ 所以寫成「落了，驗收在 B 線同步後」，不是結案
```
**「只編譯過不算」對協調者自己派的刀也一樣。**

### 六、而放行同步還等一個一行回答

```
要的次序是：① 補那條守門 → ② 取 cf10e0390 的行為差＋解掉「恰好一次 flip」那條守門 → ③ 落 (乙)
A 線的 ps 只說了 ③ ⇒ 問 ② 做了嗎（E 樹有沒有行為差、那條守門改成「列序相同」了嗎）
—— B 線的同步等的是這一筆，不是 (乙)
```

## 一之一百四十一　`0.918` 就是 1090 —— 一個數字以倒數的形式出現

B 線，F 樹，`7a88c16bb`／`df345238c`（本機未 push）。這一輪沒有占 slot。

### 一、k 的分母答得完整，而有一個數字找錯了方向

```
B 線逐個量 30 個有全身圖的資料夾（手臂→腳底 對原作）：
  讀卡器以 980 拍的 19 個：1.0197～1.0244
  k1000：1.0000 ／ **calibrate：0.918** ／ 原作探針自己的 6 個：1.0000
  c07 兩趟判不了（長髮）／反面測試 1 個
⇒ 它的結論：「沒有任何一趟是 1.09 ⇒ 這支腳本只有本線用過、一律 980」
```
而因子是「我們 ÷ 原作」：
```
k=980  ⇒ 1000/980  = 1.0204  ✓
k=1090 ⇒ 1000/1090 = **0.9174** ⇒ 而 calibrate 量到 **0.918**
⇒ 1090 那一趟**就在它自己的讀數裡，只是以倒數的形式**
⇒ 「沒有 1.09」與「有一趟用了 1090」**相容** ⇒ 那句結論和它自己的讀數矛盾
```
> **找一個已知的量時，先寫下它在這個尺度下會長成什麼**（倒數、百分比、差值），再去比對。
> 而派這一問的人也要說清方向 —— 這一半是協調者的。

要查一行：`calibrate` 記錄裡的 k 是多少；是 1090 ⇒ 改掉「一律 980」、標記那個資料夾偏 9%、
說出是誰做的那一趟；不是 ⇒ 那個 0.918 另有來源，**而它本身就是一個要查的讀數**。

受影響面照收：12-04 所有讀卡器圖整體大 2.04%；同組態 A/B 不受影響；
跟原作比尺寸的要先除以 1.0204。（第一版寫 21 個、核對後改 19，`df345238c`。）

### 二、① 不重拍是對的，而它帶出一個要追的數字

```
原作側的固定參考本來就有：KKShotCoord12（12 張 × 4 視角 full/head/torso/back、1600×1000，
每個視角記了中心／正交 size／yaw，另有 coord／parts／缺件清單）
⇒ **先看手上有什麼，再決定要不要拍** ⇒ 省一趟 slot，並寫 REFERENCE.md 讓它可重用
REFERENCE.md 記了我們要一字不差重現的參數：--k 1000、scale 100、offset 0、focus-y −37.18、
distance 300、視窗 1600×1000、ui=false、燈光「原作預設」、眨眼冻結
```
而這一行是下一格：
```
**c12 原作 47、我們 50**，差的 3 個還沒對
⇒ 直接碰結案條件「那些缺件與原作在同樣缺 mod 時一致」
⇒ 兩邊清單都在磁碟上 ⇒ 一次清單相減、不占 slot，把那 3 個點名
  (a) 原作找得到而我們找不到 ⇒ **我們的解析缺陷**　(b) 原作也缺但不計　(c) 粒度不同
```

### 三、③ 那五個案例落在失效模式之外

```
舊做法的漏洞：還原放在 xpcall 之後（一定會跑），**而讀卡器死掉時那句 ui_exec 送不到任何人**
新做法：回應裡沒有 gameroot= 就直接改寫讀卡器開機讀的 GameUserSettings.ini 的
        [OKGameRoot] Root=（default 時刪鍵）
測了五種情況 ALL PASS（第一次有一種 FAIL：多一行空行）
而 B 線自己寫：「**『讀卡器真的死掉』那條路徑沒有實機跑過**」
⇒ 那正是這一刀**存在的理由** ⇒ 五個 PASS 落在失效模式之外
```
⇒ 要求：**停掉自己啟動的那個讀卡器 PID**，確認 ini 被還原（default 時鍵被刪）。
（而那個「多一行空行」的 FAIL 說明函式層的測試有牙 —— 兩層都要。）

### 四、legacy 的成本行、READER_I18N 那一句：照收

```
legacy：資料在（InspectorText 有全部），而 InspectCol 在編輯版面是 Collapsed
        要涵蓋約 30–50 行 C++、要動版面、要重拍 legacy 版面對照 ⇒ 不擋結案
READER_I18N.md：文字表開機時讀一次，驗收新字串前先重開讀卡器
```
**「小事沒做」還是「要動版面」現在說得出來了。**
﻿
## 一之一百四十二　量骨骼偏移，不量螢幕像素 —— 而那個儀器印的不是 rest

### 一、前提更正（B 線讀出來的）

```
A 線指的 OK_SHAPE_DIAGNOSTICS（shape.rs:1598）在 apply_dst 與 rebuild_worlds **之後**才印
⇒ 印的是套過 shape 的值，不是 rest ⇒ 它分不開「rest 就短」與「shape 把它縮短」
而 ok-extract 裡能關的只有 OK_NO_ABM_HEAD（只關頭部）⇒ 身體 shape、ABMX 都沒有開關
```
> **一個儀器印了，而它印的不是你以為的那個階段。**
> ⇒ 新加的階段性 log 要**自報階段名**（`stage=rest|applied|final`）。

### 二、協調者的裁決：(a) 的窄版，而不比世界座標

B 線提的 (b)（加 `OK_NO_BODY_SHAPE`／`OK_NO_ABMX`）**不採** —— 會改行為的開關要自己的守門
（「它真的全關掉了嗎」），而純 log 不必，拿到的還更細（分得出是哪一個 scale 值）。

```
段長 = |local_position|（每根骨對父骨的偏移）
⇒ 不需要世界變換、不需要鏡頭、不受 k 因子影響、不受姿勢影響
而現在那個 4% 整個建立在**剪影像素**上 ⇒ 換成兩張骨骼偏移表的相減，是一次升級
有效段長 = |local_position| × 累積 scale（KK 的 shape 正是改 cf_s_* 的 scale 來改肢長）
```

### 三、派給 A 線的規格：三個落點的純 log（預設關）

對手臂鏈（`cf_j_arm00`／`cf_j_forearm01`／`cf_j_hand` 與對應 `cf_s_*`、`cf_d_shoulder`）：
```
① 套任何 body shape／ABMX **之前**的 local_position ＋ scale（＝我們的 rest）
② 實際套上去的 shape／ABMX scale 與 length
③ 套完之後的 local_position ＋ scale
落點：①在 apply_dst 之前；③是現有 OK_SHAPE_DIAGNOSTICS 的位置；
      ②在 abmx.rs 解出 scale／length 之後、套用之前（extract.rs:211／:277／:325 附近）
```
⇒ **三路分割**：
```
① 對原作 rest 不一樣 ⇒ **基礎庫那一層**（與卡片無關，和 A 線的推論一致）
① 一樣而 ③ 短        ⇒ shape／ABMX，而 ② 直接說出是哪一個值
①③ 都一樣而螢幕上短  ⇒ rig／匯出／UE 那一段（ABI 之後）
```

### 四、原作側已經在取，而它那句是整個量法成立的理由

```
KKCardShot.cs 加 OK_KK_BONES=1、run_kk_card_shot.lua 加 --bones
⇒ Card<i>.bones.tsv：28 根骨的世界座標／local_position／local_scale／lossy_scale
   （手臂鏈＋對應 cf_s_*、cf_d_shoulder，加肩、手指、腳、hips、頭）
12 張背景跑，tag KKBones1204，不占 Unreal slot
```
> 「原作那一側的 rest 不受影響：KK 的 shape 改的是 `cf_s_*`，`cf_j_*` 的 `local_position` 就是 rest。」

**那一句說明為什麼原作側不需要任何開關** ⇒ 要寫進 `REFERENCE.md`，不要只留在訊息裡。

### 五、而技術細節由 B 線直接發給 A 線

協調者只發裁決與規格；技術細節 B 線自己發 ——
**轉一手會把它的讀數磨成「我們知道」。**
﻿
## 一之一百四十二　手臂定位到前臂與手；而兩條獨立的量法在數量上對上了

B 線，F 樹。這一輪沒有占 slot（③ 那一格占了，已放）。

### 一、手臂：定位成功

```
原作 11/12 張的前臂／上臂比都是 0.989（c07 Q 版 0.950 另計）
c01 原作 vs 我們（最終姿勢）：
  上臂  22.22 vs 22.22 cm  ← **完全相同**
  前臂  21.98 vs 20.22 cm  ← −8.0%
  手    10.84 vs  9.98 cm  ← −7.9%
⇒ 短的是前臂與手，上臂沒短
```

#### 協調者補的交叉檢查：兩條獨立的量法在數量上對上了
```
短少量 = 0.080 × (21.98 + 10.84) = **2.63 cm**／條
而剪影那一筆是「每條約 2.4 cm」、跨幅短 4.0～4.4%
半跨幅 ≈ 肩半寬 + 22.22 + 21.98 + 10.84 ≈ 67～72 cm ⇒ 2.63/70 ≈ **3.8%**
⇒ **剪影像素與骨長是兩條完全獨立的量法，而它們落在同一個數字上**
⇒ 兩者互相驗證；這也回頭證明剪影那一筆不是 k 因子的殘留
```
> 一個結論被兩條不共用儀器的量法量到同一個數，比同一把尺量兩次強得多。

#### 而「前臂與手短同一個百分比」是一條線索
```
−8.0% 與 −7.9% ⇒ 幾乎同一個數 ⇒ 像**一個繼承下去的 scale**（從肘往下整條鏈），
不像兩個各自的骨長錯
⇒ rest 那一組要量的收窄成 cf_j_forearm01、cf_j_hand ＋ 它們的 local_scale／累積 scale
   （上臂已證明相同，可以不量）
```

### 二、而一格被我放錯在同步之後

```
同步改的是**貼圖**那條路（法線的 gamma／列序）⇒ **骨長不受它影響**
⇒ 另外 11 張我們側的最終姿勢骨長，現在就能取（記下當時的 HEAD）
而 rest 那一組仍要等 A 線的新 log —— 那是等 **log**，不是等同步
```
> **「等同步」要說清等的是哪一樣**：把不受那一刀影響的量一起押在後面，是白等一輪。

### 三、c12 是 48 不是 47，而差的 2 個是一條真缺陷

```
47 是它自己的解析錯：正則遇到名字裡的 ']' 就截斷，把兩條 [Frostation] 合成一條
⇒ 和那個 -First 3 同族：**一個被截斷的解析，印出一個看起來完整的錯數字**
而它**回頭核了其餘 11 張（數字不變）** ⇒ 不是只更正被點到的那一張
```
清單相減的結果：
```
(a) **2 個**：原作靠同 ID 補上（log 寫 "but matching ID found"），**我們沒有這條 fallback**
     Alvarna.YagyuJubei、Augh.HairHighlight
(b) 0 個
(c) 2 個：粒度不同，兩邊都計缺（[Frostation] Skin Tight Suit Pack、com.DeathWeasel.Bras）
⇒ 50 − 48 = 2 = 正好 (a) ⇒ 帳對得上
```
⇒ **(a) 是真缺陷**：原作畫得出來、我們報缺並且不畫 ⇒ 直接擋結案條件
「那些缺件與原作在同樣缺 mod 時一致」⇒ 直接發 A 線，帶那個 log 字串。
**這是「缺 mod 照原作降級」的第三個具體實例**（髮類目錄退回：我們有；
c06 的 hairB 退回產出空的：開著；同 ID 補上：我們整個沒有）。

### 四、① 收，而那條鏈要寫完整

```
KKReaderCal1204 沒傳 --k ⇒ 用當時的預設 1090；w=212.942 = 1090×100×0.9768/500，比值 0.918
⇒ 它更正了**兩句**（「一律 980」與「沒有任何一趟落在 1090 的因子」），不是只改被點到的那一句
```
而這一段要寫下來：
```
**980 就是從那一趟推出來的** ⇒ 它同時帶兩個誤差源：(i) k=1090　(ii) reader_box 頂端在 y=0（被截掉）
而「980 是不是因為被截掉才錯」**未驗，而且不必追** ——
現在的 1000 由投影公式推出、並由 k1000 那一趟比值 1.0000 驗過 ⇒ **它的依據換掉了**
而「浮在頭頂的 china_d 把外框撐出畫面」是推測、沒有重推驗證 ⇒ 照這樣標
```
> **一個舊數字的錯因不必查到底，只要它的替代品有自己的依據。** 把成本花在那上面是考古。

### 五、③ 的正控落在失效模式之內了

```
停的是自己啟動的讀卡器 PID 97168，**停之前核過命令列**
停前 ini：Root=F:/Koikatsu/Koikatsu1/Koikatu
腳本印「讀卡器沒有回應 ⇒ 已在 ini 還原」⇒ 第 78 行讀回 Root=D:/KoikatuSunshinezz ✓
再開一個讀卡器（PID 37796）讀回 gameroot=D:/KoikatuSunshinezz user=yes ✓ ⇒ 停、放 slot
⇒ **「讀卡器真的死掉」那條路徑實機跑過了** ⇒ 這一刀判有效
```
> 先前那五個 PASS 落在失效模式之外（讀卡器活著時那句 ui_exec 送得到）；
> 這一趟才是對它存在的理由的檢查。而「再開一個讀卡器讀回」是端到端那一半 —— 不只看 ini。

### 六、而那一趟的結束碼在說謊，沒修

```
「這一趟 11 張卡 FAIL，腳本結束碼仍是 0。卡片層的失敗不影響結束碼。」—— 照實報了，**沒改**
⇒ 這是「一個會安靜給出通過外觀的通道」的又一個實例，而它**還開著**
⇒ 要求：任一張卡 FAIL ⇒ 非零結束碼，或最後印一行 `cards: N failed / M total`（兩者都做更好）
   ＋ 反面測試（故意弄壞一張，確認反映出來）
另要答一行：那 11 張 FAIL 是不是它自己停掉讀卡器造成的
  是 ⇒ 良性　不是 ⇒ 一個新問題，要立案
```
> **照實報一個說謊的守門是對的，而把它留著不是。** 下一個接它結束碼的人（或腳本）會被騙。

## 一之一百四十三　一個整族的宣告只在部分成員上成立；而一個預測要帶一條在任何假設下都成立的腿

B 線，F 樹。REFERENCE.md 不進版控 ⇒ 這一輪沒有新提交。

### 一、協調者那一句錯了，而 B 線按讀數把它縮小

```
協調者寫的：「原作側不必換量法，因為 KK 的 shape 改的是 cf_s_* 的 scale，
              而 cf_j_* 的 local_position 是 rest」
讀數（arm_segments.tsv，12 張）：
  cf_j_forearm01_L 12/12 都 0.25300 ✓
  cf_j_hand_L      11/12 都 0.25000（c07 0.24021，而 c07 本來就另計）✓
  **cf_j_arm00_L 隨卡變**：0.09495／0.10370／0.10153／0.08461 ✗
⇒ 「每根 cf_j_* 的 local_position 都是 rest」**是假的**
```
正確的一般形式：
```
local_position 是 rest，**只在沒有任何 shape 寫那根骨的偏移時成立**
—— KK 的 shape 不只改 scale，BoneModifier 的 pos／length 也會寫偏移
（而協調者那一句等於否認了後者）⇒ 肩寬那根正是被寫的
⇒ 要**按骨骼逐個驗**，不能整族宣告
```
> **這一條最難發現的地方：整族的說法在大多數成員上是真的，只在你要用的那一根上是假的。**
> 拿那一句去讀肩寬，會把一個隨卡變的值當成 rest。
> 而 B 線寫進 REFERENCE.md 的是帶限定與例外的版本，連「量法成立的理由」一起寫 —— 那是對的。

### 二、閉合檢查讓那個分解變成量到的

```
rest 偏移 × 父骨 lossy.x 與世界座標量出來的**逐位相同**，12 張都閉合
⇒ 「段長 = rest × 累積 scale」不是假設，是量到的
```
這一步比三組數字本身值錢 —— 沒有它，三組欄位只是三組數字。

### 三、而那個預測帶著一條在任何假設下都成立的腿

```
登記：c01 我們前臂最終 20.22 ÷ 父骨 scale 0.87912 = 0.2300
  ⇒ stage=rest 的 cf_j_hand_L       應是 0.2300（原作 0.2500 ⇒ rest 就短 ⇒ 基礎庫）
     若是 0.2500 ⇒ rest 對，差在我們套的 scale ⇒ shape／ABMX
  ⇒ stage=rest 的 cf_j_forearm01_L  應是 0.2530（上臂已量到兩邊完全相同）
```
```
第二條腿**不管假設對不對都必須成立** ⇒ 它不是 0.2530 ⇒ **儀器或分解錯了，不是假設錯**
⇒ 於是一個意外的讀數分得開「假設錯」與「量錯」
```

### 四、而那個預測有一個未量的前提，要讓 log 自己答掉

```
「若我們的 scale 與原作相同」—— 沒量過
而 20.22 = rest × scale ⇒ **一個最終數字分不開兩個相乘因子裡的哪一個偏了**
⇒ 加派給 A 線：三個落點的 log **每一階段印偏移＋累積 scale**，不只印偏移
   stage=rest|applied|final  bone=<name>  |local_position|=<值>  accum_scale=<值>
⇒ 我們這側就有和原作那張表同樣的三組欄位 ⇒ 逐欄對，不是對一個數
```

### 五、順手一件：肩寬可以換第二條路驗

```
cf_j_arm00_L 隨卡變 ⇒ 它就是肩寬滑桿寫進去的偏移
而「肩寬對」目前只靠剪影（腋下高度的軀干寬度，9/10 張）
⇒ 補我們這側 11 張的同一欄 ⇒ **用骨骼偏移驗一個目前只有剪影支撐的結論**，成本接近零
```

### 六、而不進版控的讀數要有一個進得了版控的落點

```
REFERENCE.md 與 arm_segments.tsv 都在 Saved/ ⇒ 不進版控
⇒ 要求那三個例外（c07 的 0.24021、cf_j_arm00 隨卡變、量法成立的理由）
   寫進 ERROR_LOG 或計畫文檔的一段，否則下一個人看不到
```

## 一之一百四十四　肘以下整條鏈短 8%（12/12，與卡無關）；而「多了一個 ×0.92」把一次乘法預設進措辭裡

B 線，F 樹，`1616ef62f`／`b11334ba4`（本機未 push）。讀的時候 HEAD `49a41e4c2`。

### 一、我們這側 12 張：上臂 0.0%、前臂 −8.0%、手 −8.0%

```
**12/12 張同一個百分比，c07（Q 版）也一樣 ⇒ 與卡、與身高都無關**
我們的前臂／上臂比 0.909，原作 0.988，兩者之比 0.920
c01 兩次獨立讀取都是 20.22 cm
⇒ 肘以下整條鏈短 8%，而上臂一點都不短
對照表：ArmBonesOurs1204\arm_compare.tsv（我們）／KKBones1204\arm_segments.tsv（原作）
```

### 二、肩寬換第二條路驗過了，而它順手推高了一支的勝率

```
12/12 張三項都相同到 0.001 cm：cf_j_shoulder_L→cf_j_arm00_L 段長、
arm00 離中線半寬、左右 arm00 間距 —— **三個獨立的量，不是同一把尺的三次讀數**
**包括肩寬滑桿改過的 c04／c07／c09／c11**
⇒ 「肩寬對」除了剪影（9/10）之外有了第二條證據；手臂短 8% 不是從肩開始的
```
而它的副產品：
```
滑桿改過的那幾張也相同 ⇒ **BoneModifier 寫偏移那條路在我們這側是對的**
（arm00 的逐卡值我們重現得出來）
⇒ 而「寫偏移會動 cf_j_arm00」正是推翻協調者那句話的同一個機制
   ⇒ 那句話錯了，而**機制本身我們實作對了** —— 兩件分開
```

### 三、而「多了一個 ×0.92」把一次乘法預設進措辭裡

```
0.2300 / 0.2500 = **0.92 整**，而 0.23 與 0.25 **各自都是整數值**
⇒ 同一個比值來自兩件完全不同的缺陷：
   (i) 多套了一個 scale（一次乘法）
   (ii) 我們的 rest 把那一段**授權成 0.23**（兩個各自的字面值）
⇒ 寫成「多了一個 ×0.92」就已經選了 (i)，而那個選擇沒有讀數
```
> **一個預設藏在措辭裡的時候，它不會被當成假設檢查。**

#### 判別式一：c07 的分母（一行，不等 A 線）
```
原作 cf_j_hand_L 11/12 都 0.25000，**c07 是 0.24021**；而 c07 也報 −8.0%
(甲) 分母是 c07 自己的 0.24021 ⇒ 我們跟著逐卡值走再乘 0.92
     ⇒ **(ii) 死** —— 一個寫死的 0.2300 在 c07 上會給 0.9575（−4.3%），不是 −8.0%
(乙) 分母是 11 張的 0.25000 ⇒ 那個百分比對 c07 無效，要重算
⇒ 而第二節的副產品讓 (甲) 更可能：arm00 的逐卡值我們重現得出來
```
#### 判別式二：兩段比值的全精度（用原始偏移，不用 cm）
```
(i) 繼承的 scale ⇒ 前臂與手的比值**必須逐位相同**
(ii) 兩個各自的授權值 ⇒ 第 3～4 位就分開
而目前 20.22/21.98 = 0.91993、9.98/10.84 = 0.92066 ⇒ 第 4 位已不同，
**但 cm 只有兩位小數，量化誤差 ±0.0005 蓋得住這個差 ⇒ 現在判不了**
⇒ 要用 tsv 裡的 0.2xxxx 原始偏移算
```
> **一個被量化誤差蓋住的差，和一個真的相同長得一模一樣** —— 換單位比重量便宜。

### 四、③ 的兩側都抓到了，這一刀判有效

```
反面：真 c01 ＋ 假 PNG c02 → cards: 1 failed / 2 tried，結束碼 1 ✓
正面：只跑 c01 → 0 failed / 1 tried，結束碼 0 ✓
noshot 也計入 ⇒ 「不要產生一個看起來通過的數字」也蓋到
兩趟都讀回 gameroot、按 PID 停、slot 放掉 ✓
而那 11 張 FAIL 的歸因**帶證據**：Card02 "pid 97168 is already gone"、
Card03～12 "has no card reader mailbox" ⇒ 良性，而且是讀出來的，不是斷言
```

### 五、② 的交接是完整的

```
帶了 log 原字串 `Missing mod detected [GUID] but matching ID found`（真缺那種有「!」）、
原作 log 的位置、並指向 UniversalAutoResolver
⇒ A 線不必自己再找一遍 —— 這就是交接該有的樣子
```

### 六、不進版控的讀數有落點了

```
ERROR_LOG 新增一段：量法（段長 = local_position × 父骨 lossy.x，原作 12 張閉合）、
逐根骨的結論（forearm01 12/12 rest；hand 11/12 rest，c07 例外；arm00 隨卡變，不是 rest）、
「BoneModifier 的 pos／length 也會寫偏移 ⇒ 要逐根骨驗」、兩條登記的預測（含必須成立的那條腿）
⇒ Saved/ 的表不見了也不影響
```

## 一之一百四十五　`0.920000` 到 6 位是一個字面值；而軸的簽名把兩條線的讀數接起來

B 線，F 樹，`39dce5972`（本機未 push）。兩件都沒占 slot。

### 一、c07 把一支殺掉了 —— 一張有例外值的卡就是現成的判別式

```
原作 cf_j_hand_L 11/12 是 0.25000、**c07 是 0.24021**
我們 c07 對它自己那個值的比值 = 0.920145
⇒ 若我們 rest 寫死成 0.2300，c07 應是 0.2300/0.24021 = 0.9575（−4.3%）
⇒ **「我們的 rest 授權成 0.23」那一支排除**
⇒ 我們**先跟著原作的逐卡值走，之後再乘一次 ~0.92**
```
> **一張帶例外值的卡，比十張乾淨的卡更能分開兩個假設** —— 而它本來就在樣本裡。

### 二、② 的形式是對的：用殘差做模型比較，不是把第 4 位說過去

```
全精度（原作 bones.tsv 的 float、我們 measure.json 的 double，不經過兩位小數的 cm）：
  上臂 12/12 都是 1.000000
  前臂 8 張逐位 0.920000（到 6 位）；c05 0.919909、c08 0.919839、c11 0.920051、c07 0.920145
       （這四張父骨 scale 本身不等向）
  手（hand→middle03）7 張素卡 0.92016～0.92017 ⇒ **和前臂在第 4 位分開**
而第 4 位有解釋：這一段經過指節，向量不是純 x（c01 dx −10.84、dy −0.11、dz +0.46 cm）
  等向 ×0.92 整條鏈 ⇒ 預測 0.920000，殘差 ~1.7e-4
  **只沿骨軸（x）×0.92 ⇒ 預測 0.92015～0.92016，殘差 ~1e-5，7 張都好 10 倍以上**
而分不出來的 5 張（指節／手有逐卡 scale）**不拿它下結論**
```
> 兩個假設各自給一個**數值預測**再比殘差 —— 「好 10 倍」比「對得上」強，
> 因為它說出了另一個有多差。

### 三、而有一個讀數還沒被當讀數用：`0.920000` 到 6 位

```
8 張落在 0.92 的 **5e-7** 之內
⇒ 幾個互不相關的 scale 乘出來正好落在一個整數值的 5e-7 內**不合理**
⇒ 那不是一個乘積，**它是程式裡的一個字面值**
⇒ 可操作：grep `0.92`／`0.92f`／`92.0`／`/ 1.087`
而「一個字面值」與「漏掉一次乘法」是兩種缺陷、修法不同 ⇒ 先分清是哪一種
```

### 四、軸的簽名把兩條線接起來（而不是指認那兩個機制）

```
A 線按「與卡片無關」掃出兩個，並自己寫了「**兩個都只動 x**」
  shape.rs:1572-1591（mask [true,false,false]、scale [1,1,1]）／:1649-1655（還原 pos[0]）
而 B 線**獨立量到的缺陷也是 x-only** ⇒ **軸對上了**
```
```
**而這不是說成因就是那兩個**（scale 是 [1,1,1]，不乘 0.92；位置也在肩）
⇒ 說的是：那是一個族，而 A 線已經找到它兩個成員
⇒ 掃描鍵從「與卡片無關」換成／加上「**只寫或只縮 x 分量**」，範圍從肩擴到整條手臂鏈
   三把鍵（與卡無關 ＋ x-only ＋ 因子 0.92）比一把窄得多
⇒ 而那兩個已知成員要**讀出實際作用範圍**（「它在肩上」是從名字讀的）
```
> **兩條線各自量到同一個軸，而兩邊都不知道對方量到了** ——
> A 線有軸、沒位置；B 線有軸、沒程式。協調者的工作就是把這兩半接起來。

### 五、兩件要立成自己的列

```
① 那四張不等向的卡：x-only 的預測**要延伸到它們**（用各自父骨 scale 算預測值）
   對上 ⇒ x-only 從 7/12 變 **12/12**，而且在最難的那幾張上成立
   對不上 ⇒ x-only **不完整**
   > 一個假設把自己的例外預測出來，比它在乾淨樣本上吻合強得多
② 指節鏈上有逐卡 scale 的 5 張，**兩種假設都差 2～6e-4**
   = 乾淨樣本殘差（1e-5）的 20～60 倍 ⇒ **不是雜訊，而兩個候選都答不了**
   ⇒ 不要折進「這一段分不出來」那一句，否則它會跟著那一列變綠而失去位置
```

### 六、目前的狀態（措辭加一個限定）

```
「在逐卡值之後，肘以下多了一個**沿骨軸（x）**約 0.92 的因子，前臂與手一起繼承。
  不是兩段各自寫錯的 rest，也不是等向縮放。」
限定：「約 0.92」→「**0.920000（8 張到 6 位），而那個精度本身指向一個字面值**」
已排除：肩寬（12/12 三項到 0.001 cm，含滑桿改過的四張）、上臂（12/12 相同）、
        rest 授權值（c07）、等向縮放（殘差差 10 倍）
仍待：哪一個值、在哪一層 ⇒ A 線 log 的 applied 階段點名
```

## 一之一百四十六　延伸失敗逼出第二個缺口；而機制在隔一根骨上證明會動 ⇒ 要找的不是字面值

B 線，F 樹，`90412f256`（本機未 push）。兩件都沒占 slot。

### 一、逐軸拆開是這一輪的升級

```
段長把三個軸混在一起 ⇒ 改成把兩段向量**逐軸**比（axis_check.tsv）
x（骨軸）分量比值 = **0.920000**（8 張素卡的前臂與手兩段，c07 前臂也是）
x 以外的分量**完全沒縮**：側向兩邊差在 1e-6 cm 以內
⇒ 機制層級的陳述：**我們把肘以下 local offset 的 x 分量乘 0.92，其他分量一個都沒碰**
⇒ 「等向縮放」那一支不是靠殘差比，而是被逐軸拆開**直接否掉**
```

### 二、延伸失敗，而那比成功值錢

```
登記的是「對上 ⇒ 7/12 變 12/12；對不上 ⇒ x-only 不完整」—— **兩種結果都寫了**
結果：c07 被精確預測（殘差 9e-8；它的長度比不是 0.92，是因為原作 c07 的前臂向量有
      0.1305 cm 側向分量而那個分量沒被縮）
      c05/c08/c11 **預測不了** ⇒ 那裡還有另一層
```
> 輸的那一邊逼出了一個新缺口，不是一句「大致吻合」 ——
> **登記兩種結果的價值就在這裡：失敗是有產出的。**

### 三、而讀數裡有一件 B 線沒指出來的，它換掉了要找的東西

```
上臂 12/12 都是 1.000000，而**c08 原作的 arm00 scale 是 (0.92, 1, 1)** —— x-only
⇒ 若我們沒正確套 x-only scale，c08 的上臂就會差；它沒差
⇒ **x-only 的 scale 機制在 arm00 上我們套得完全正確** —— 同一台機器在隔一根骨上證明會動
```
```
⇒ 比「一個裸的字面值」更可能的是：**那台機器在前臂拿到了一個錯的值**
   （查表索引錯／預設值是 0.92／鍵錯／差一位／把別根骨的值拿來用）
⇒ grep 範圍要加「**前臂那一段的 scale 從哪裡取**」，不只 grep `0.92`
⇒ 而兩種缺陷的**修法不同** ⇒ 先分清再落刀
```
> **「機制缺了」與「機制拿到錯的值」在症狀上一模一樣，而在隔一根骨上的正確行為分得開它們。**

### 四、一個同值同軸的巧合：記下來，不拿它推任何東西

```
c08 原作 arm00 是 (0.92,1,1)，與我們的缺陷同值、同軸
而我們的缺陷**與卡無關**（12/12，含 arm00 是 (1,1,1) 的卡）⇒ 不可能是 c08 的卡值
⇒ 要基率：12 張手臂鏈上 x-only scale 有哪幾個不同值、0.92 出現幾次
   到處都是 ⇒ 一文不值，一行關掉
   只有 c08 一次 ⇒ 仍是巧合，但「0.92 在來源側也存在」值得寫進那一列
```
> **寫下來不是為了用它，是為了不讓下一個人「發現」它然後配一個機制。**

### 五、一個分組的說法要蓋得住它全部的成員

```
「這三張正好是上臂或肩有不等向 scale 的卡」：
  c05 arm00 (1, 1.05, 1.05) 不等向 ✓　c08 arm00 (0.92, 1, 1) 不等向 ✓
  c11 shoulder **1.03** ← 一個數字，讀起來像**等向**
⇒ 等向 ⇒ 那個機制蓋不住 c11（1/3 的成員）⇒ 那一組其實是「有某種異常 scale 的卡」
   而 c11 的側向符號是**負的**（−0.0315，另兩張正的）—— 與它不同類一致
⇒ 一行要答：(1.03,1,1) 還是 (1.03,1.03,1.03)
```

### 六、三個缺口各自一列

```
① x-only ×0.92，肘以下，與卡無關 ⇒ **主線**，等 A 線 applied 階段點名
② 原作不等向 scale 經旋轉帶進前臂的側向（c05 +0.0515／c08 +0.0523／c11 −0.0315 cm），
   我們是 0 ⇒ Unity lossy 的 shear 那一層我們沒有 ⇒ ≤0.05 cm、有界、機制「看起來是」未證
③ 手段的上下分量我們低 0.010～0.019 cm（素卡）、0.003～0.16 cm（有逐卡 scale 的，c08 最大 0.155）
   ⇒ **與 0.92 無關**，兩個候選都答不了
```
② 與 ③ 都不擋主線，**不要去追**，寫下界限與位置就夠。
而 ③ 把先前那個「1e-5 殘差」從一句註記變成一個有位置的缺口 —— 那一步是對的。

## 一之一百四十七　乘數定位到場景分流；而「保留 bundle 的 0.92」那一半沒有被讀出來

A 線（E 樹，`1e8c5832e`）與 B 線（F 樹，`d8bf2d93e`／`ea05f3149`），本機未 push。

### 一、算術閉合，而兩輪前登記的那條必須成立的腿 held

```
A 線讀到（c01，OK_ARMLOG）：cf_j_forearm01_L local_scale = 0.92, 1, 1
0.879120 × 0.92 = 0.808790；0.250000 × 0.808790 = **20.22 cm** = B 線量到的數逐位相同
原作 0.250000 × 0.879120 = 21.98 cm
```
```
B 線登記的兩條：① hand rest 0.2300 ⇒ rest 就短／0.2500 ⇒ 差在 scale
               ② （不管假設對不對都必須成立）forearm01 rest 必須是 0.2530
A 線答：rest 的 offset 與原作**逐位相同** ⇒ ① 落在「差在 scale」、**② held**
⇒ 儀器被那條腿驗過 ⇒ 讀數可以拿來下結論
```
**三路分割答掉兩支**：不是基礎庫（rest offset 相同）、不是 ABMX（這張卡 `length=1.000000`）
⇒ 落在 shape／場景分流。

### 二、機制：`apply_scene_limb_size_corrections` 按場景分流

```
correct_arm 為真 ⇒ 前臂 scale 重設成 [1,1,1]、手重設成 [1,0.9,0.9]
（anim.rs:1906-1915 的測試逐字斷言的正是原作那兩個值）
ClipScene::corrections：Maker ⇒ (true,true)、**Normal|Studio ⇒ (false,true)**、H/esthetic ⇒ (false,false)
讀卡器餵的是 self.anim_clip／self.anim_scene_mode（session.rs:2926／:3273）
⇒ **「我們短 8%」與「兩側探針在不同場景」在這個讀數上長得一模一樣**
⇒ A 線**沒有判成因**，只派了一個量 ⇒ 那是對的
```
> 「對照要同狀態才算對照」在這裡的狀態是 **clip 的場景** —— 一個沒人想到要控制的狀態。

### 三、而協調者補的第三支：0.92 **不是出口**

```
(甲) 原作同場景 = 1.0 ⇒ 真分歧
(乙) = 0.92 而原作說自己在 Maker ⇒ 不可能（Maker ⇒ 會被重設成 1）⇒ 儀器或場景判定錯
(丙) = 0.92 而原作不在 Maker ⇒ 缺陷從「修正邏輯」搬到「**讀卡器該餵哪個場景**」，它沒有消失
```
```
而不是出口的理由是結案條件本身：「差異只剩**使用者沒裝的 mod** 造成的缺件」
⇒ 手臂短 8% 不是缺 mod ⇒ 不管落哪一支都擋結案
⇒ 而使用者在捏人裡做了這張卡、在我們的讀卡器裡手臂短 8% —— 那是看得見的
```
> **登記二分的時候就要把「看起來像出口的那一支」寫完**，不要等讀數回來才想。

### 四、B 線用現有讀數答掉它，而答案落在 (甲)

```
原作那一刻是 **CharaStudio**（InitScene → AddObjectFemale，沒選 clip，Studio 預設姿勢）
cf_j_forearm01_L 的 local_scale **12/12 張都是 (1,1,1)**
cf_j_hand_L 是 (1,0.9,0.9) 那一類逐卡值 ⇒ 與 correct_hand=true 相符
  ⇒ 這一欄同時排除「整張分流表沒被套用」—— 一支對、一支錯
⇒ 落在 (甲)：**真分歧**
```
> **用現有讀數答掉一個被派出去的量，不重拍** —— 和「先看手上有什麼，再決定要不要拍」同一條。

### 五、而「保留來源 bundle 的 0.92」那一半沒有被讀出來

```
A 線讀到的 0.92 在 **after_abm** 那個落點（shape＋ABMX 之後），不是 bundle
而它確認「逐位相同」的是 **offset**，不是 **scale** —— 兩個不同的欄位
⇒ 「bundle 是 0.92」是**補上去的那一半**
bundle = 0.92 ⇒ 原作在 Studio 必定重設過 ⇒ **分流表的 arm 旗標錯** ⇒ 改旗標
bundle = 1.0  ⇒ 0.92 是**我們自己某一層寫進去的** ⇒ 改旗標只是用一次重設蓋掉它
                ⇒ **得到對的長度、留著錯的中間值**，而那在畫面上和真的修好長得一樣
```
並派：**去 `kk_decomp` 讀 KK 自己「哪些場景設 correct_arm」那段，逐字貼行號**
```
我們的分流表是一份移植，而被懷疑的正是那份移植
⇒ 「來源讀出該怎麼做（決定）＋探針量出是什麼（確認）」—— B 線的 Studio 讀數是確認那一半
⇒ **不要**從 (false,true) 這張表反推原作的行為：那張表就是被測的東西
```
而若落在改旗標：守門不能只斷言輸出（`after_abm == 1.0`），要加「**重設前的值與原作重設前的值相同**」。

### 六、A 線撤回一筆，而它把規矩推進一格

```
shape.rs:1645 印 stage=final，而它在 apply_body_shape_keys_masked 裡、body shape 跑在 ABMX 之前
⇒ **它從來不是 final** ⇒ 據此寫的「累積 scale 0.888 對 0.87912，長 1%」撤回
   少掉的 0.99 是 cf_j_shoulder_L 的 ABMX scale 還沒套上
改名 after_shape ＋ 在 apply_abm 末尾加真的 after_abm ⇒ **那個新落點第一趟就定位出乘數**
```
> A 線自己寫的：**錯的階段名不只是答不了那個問題，它會給出一個完全講得通的數字。**
> `0.888 vs 0.87912` 看起來就是一個 1% 的分歧 ⇒ 這是「假分歧」：
> 假排除讓人繼續找、假成因讓人停止找，而**假分歧讓人去修一個不存在的東西**。
> 而它沒有繞過那個輸出去推理，它**修了儀器** ⇒ 回報是立刻的。

新儀器 `pose::log_limb_correction_flags`（`OK_ARMLOG`，預設關）三個落點各印
`clip／scene_mode／correct_arm／correct_hand` —— 沒有它，任何手臂長度讀數都答不出自己屬於哪個場景。

### 七、並檔一條新形狀

```
`1e8c5832e` 與 `7da502abd` **要一起並**；只並前一筆會把那個錯的階段名帶去 F 樹
⇒ **一筆修正與它修的那個錯誤分在兩筆提交時，只並一筆會把錯誤單獨搬過去。**
```

### 八、同步放行：把一個等不到的答案換成一個量

```
原本用 A 線一行（E 樹有沒有 cf10e0390 的行為差）擋著同步 —— 問了三次沒答
而那一行保護的東西 **B 線自己量得出來**（ME override 的法線有沒有被多翻一次）
⇒ 放行，並要求同步後**第一件**就量那條不變式，壞了立刻回報、把 A 線那一刀退回去
```
> **一個等不到的答案，若它保護的東西是可量的，就換成量它** —— 不要讓一條問句擋住一條線。

### 九、兩行小的都答乾淨了

```
① 基率：手臂鏈（9 骨 × 3 軸 × 12 張）裡不等於 1 的約 110 個、約 75 種，**0.92 只出現 1 次**
   ⇒ 仍是巧合，但不是「到處都是」那種一文不值的 ⇒ 照「不拿它推任何東西」寫進 ERROR_LOG
② c11 的肩是 **(1.03, 1, 1)**（arm00.x 也是 1.03）⇒ **不等向** ⇒ 「三張都是不等向」站得住
   ⇒ 懷疑該提，而耐久的是修法：**ERROR_LOG 補成完整向量**，不要留一個數字
```
> **一個 scale 寫成一個數字時，「等向」與「只有 x」長得一模一樣。**

### 十、協調者答掉的兩件待決

```
bundle_path_cache 時好時壞的守門 ⇒ **單獨立案，不要現在修**；歸屬未建立
  ⇒ 寫「非決定性；歸屬未建立」，照 AGENTS 那條（只還原自己那幾個檔、同一棵完整樹跑全量）
7e2ad2cd6 那 95 行要不要 revert ⇒ **不盲裁**，要三句：做了什麼／為什麼 revert 上桌／哪部分量過
```

## 一之一百四十八　0.92 是原作 Maker 真的在做的事 —— 分歧在對照拍在哪個畫面

A 線（E 樹，`1e8c5832e` 後續）與 B 線（F 樹，`09a1a5a25`），本機未 push。

### 一、它是字面值，而且刻意；而 A 線上一則的方向是反的

```
pose.rs:843  let arm_x = if correct_arm { 0.92 } else { 1.0 };
pose.rs:847  "cf_j_forearm01_L" | ..._R => tf.scale = [arm_x, 1.0, 1.0],
⇒ correct_arm=**true** ⇒ 0.92（上一則寫「為真時重設成 [1,1,1]」，方向相反）
而上一則的依據是 anim.rs:1908 的 fixture `scale: [0.92, 0.9, 0.9]`
⇒ **那是測試的輸入，不是原作的授權值**
```
> **一個測試 fixture 裡的數值，和來源的授權值長得一模一樣 —— 而它是我們自己寫的。**
> 「讀一個預設值要讀到那一段的末尾」這一族，這次踩在 fixture 上。
> 而 A 線同一則裡又用 `session.rs:6492` 的斷言當背書 ⇒ 協調者要一行：
> **`maker_arm`／`h_arm` 是從原作量回來的 dump，還是我們自己寫的常數？**
> 自己寫的 ⇒ 那個斷言在說「我們的程式做了我們的程式做的事」。

### 二、真正的分歧：無 clip 的卡落在 Maker

```
OKARM stage=limbfix clip="" scene_mode=0 correct_arm=true correct_hand=true  ← 四張卡全一樣
anim.rs clip_scene(): if game_root.is_empty() || want.is_empty() { return ClipScene::Maker }
⇒ 開卡不選動作 ⇒ anim_clip 空 ⇒ **第一行就回 Maker** ⇒ (true,true) ⇒ 12 張都縮 0.92
而 B 線的 12 張原作參考是 **CharaStudio** ⇒ 原作那裡前臂 12/12 是 1.0
⇒ **兩側各自對自己的場景忠實** ⇒ 落在協調者預先登記的 (丙)
```
三路分割的 log 讀數（c01）：
```
stage=rest      forearm01 len=0.252999 local_scale=1,1,1       acc=1,1,1
stage=rest      hand      len=0.250000 local_scale=1,1,1       acc=1,1,1
stage=after_abm forearm01 len=0.252999 local_scale=0.920000,1,1 acc=0.879120,...
stage=after_abm hand      len=0.250000 local_scale=1,0.9,0.9    acc=0.808790,...
⇒ hand rest = 0.250000（不是 0.2300）⇒ rest 對；forearm01 rest = 0.252999 ⇒ **那條腿成立**
⇒ 而 hand 那條預測失敗的原因是**它的前提**（「scale 相同」）倒了，不是假設倒了
```

### 三、裁決：預設維持 `Maker`，要搬的是對照

```
把無 clip 的預設改成 Studio ⇒ 12 張卡手臂變長 8%
而原作的 Maker **真的**縮 0.92 ⇒ 改了我們就和「使用者在捏人裡看到的樣子」不一樣
⇒ **那是為了讓量測對上而把東西弄壞**
依據是讀卡器自己的語義：身體 44 項＋臉部 52 項的捏人滑桿 ⇒ 那個畫面就是捏人；
clip="" = 沒選動作 = 捏人的狀態 ⇒ 映射到 Maker 是忠實的那一邊
```

### 四、而影響面不是手臂，是整組 12 張對照

```
KKShotCoord12 是 **CharaStudio** 拍的，而讀卡器是 **Maker 語義**
⇒ 那組對照一直在拿「原作的 Studio 畫面」比「我們的 Maker 畫面」
⇒ **任何按場景分流的量在那組對照裡都可疑，不只手臂**
⇒ 派 A 線列清單（讀程式，不要猜）：apply_scene_limb_size_corrections 動哪些骨哪些值、
   還有什麼按 ClipScene／scene_mode 分流，每項寫「Maker 值 / Studio 值」兩欄
   —— 那張清單就是影響面的界限
```
**而協調者改了結案條件的措辭**：
```
「……與 KK 原作**同機位、同場景語義**的正交投影下……」（原文只有「同機位正交投影」）
⇒ 沒有後半句，一組拍在別的畫面的參考會一路產出假分歧，而每一個都長得像缺陷
```
而這一趟拆開：**不受場景影響的現在做**（cf10e0390 不變式、數值基線、球外 5/5、
C037/C039/C040 —— 都是同樹 A/B）；**12 張 vs 原作先不拍**，先答
「KK 的捏人畫面驅動得動嗎」（CharaStudio 之所以被選是因為可腳本化）。

### 五、而有一條要先答，它比那個預設重要

```
clip_scene()：clip 空 ⇒ Maker；選了 clip ⇒ Normal/Studio ⇒ correct_arm=false
⇒ **使用者選一個動作，手臂就長 8%？**
是 ⇒ 一條真的、看得見的缺陷，而且與對照無關：
     同一個畫面裡角色的比例不該因為選了動作而改變 ⇒ 要修的是「釘住一種場景語義」
不是 ⇒ 說出哪一層把它固定住了，那一條關掉
```

### 六、c12 的手那一列**不是**場景造成的

```
correct_hand 在 Maker 與 Studio **都是 true** ⇒ 手這一半在兩個場景之間不敏感
⇒ c12（原作 (1,1,1)、我們 (1,0.9,0.9)）不能用場景解釋 ⇒ 真的一列（分母 4 張，8 張未量）
而這也解釋了為什麼只有手臂分歧：**兩個旗標裡只有 arm 是場景敏感的** ⇒ 內部一致
```

### 七、兩個新的「安靜通過」通道

```
① verify81 只跑 cargo check ⇒ **不產生執行檔** ⇒ exe 是加那行 log 之前建的 ⇒ limbfix 0 行
   而那個 0 行和一筆讀數長得一模一樣
   ⇒ **cargo check 全綠之後 exe 還是舊的** ⇒ 靠執行檔的讀數，憑據要是那一趟的**建置輸出行**
② Out-File 預設折到 80 欄，把 `local_scale=0.920000,...` 截成 `local_scale=0.9`
   ⇒ **一個被截斷的數值，長得像一個完整的較小數值**（和 `]` 截斷的正則、`-First 3` 同族）
   （B 線的讀數用 WriteAllText 存，沒有被截 —— 已核）
```

### 八、B 線這一則的兩件做對了

```
① 它撤回自己的「真分歧」結論，而**連 c08 巧合那一行的出處一起改**
   —— 一筆讀數的依據換了，它被引用的地方也要跟著改，那一步常被漏掉
② REFERENCE.md 新增「場景」一節（KKBones1204=Studio；ArmBonesOurs1204、Landmarks1204=Maker）
   ⇒ **這整件事唯一耐久的修法：讀數自帶場景**
```

## 一之一百四十九　兩行程式答掉四個觀察；而協調者的裁決正掛在一條我方測試上

A 線，E 樹。它**沒有照派工做，而是檢查了那個派工該不該做**，並用程式證明不該。

### 一、協調者那個推論錯了：我補了「同一台機器」這半句

```
我寫：「上臂 12/12 對 ⇒ x-only scale 機制在 arm00 上套得對 ⇒ 那台機器在前臂拿到了一個錯的值」
而 arm00 **不在那個 match 裡** ⇒ 它走卡片／shape 那條路，前臂走 pose.rs:847 那條
⇒ **兩根骨走不同的程式路徑** ⇒ 「隔一根骨會動」對前臂那條路什麼都沒說
```
> **「隔一根骨上正確」能分開「機制缺了」與「拿到錯的值」，只有在那兩根骨確實共用同一條路徑時成立。**
> 協調者上一則把它寫成一條通則 —— 那是錯的；那一句（共用路徑）要先讀出來。
> ⇒ AGENTS 那一條已補上這個前提。

### 二、而那兩行是最強的那種解釋：事先無法不如此

```
pose.rs:843  let arm_x  = if correct_arm  { 0.92 } else { 1.0 };
pose.rs:844  let hand_yz = if correct_hand { 0.9  } else { 1.0 };
pose.rs:847  "cf_j_forearm01_L" | ..._R => tf.scale = [arm_x, 1.0, 1.0],
pose.rs:848  "cf_j_hand_L"      | ..._R => tf.scale = [1.0, hand_yz, hand_yz],
```
```
x-only 不是症狀，是**寫在賦值裡** ⇒ B 線量到的側向 <1e-6 cm 是**必然**，不是證據
0.920000 到 6 位 ⇒ 因為它就是那個字面量
與卡無關 12/12 ⇒ 因為它不讀卡片任何值
arm00 套得對 ⇒ 那根骨不在這個 match 裡 ⇒ 兩件事不衝突
⇒ 四個獨立觀察由同一行解釋 ⇒ 「裸字面值 vs 拿到錯的值」結清，是前者；grep 那一塊撤回
```

### 三、而協調者的裁決正掛在一條我方測試上

```
裁決「預設維持 Maker」的依據是「原作的 Maker 真的縮 0.92」
而那一句目前的憑據是 **session.rs:6492 斷言 maker_arm[0]/h_arm[0] ≈ 0.92** —— **我們自己的測試**
協調者問過一次沒答，而 A 線這一則又拿它背書兩次
⇒ 它現在是三個主張的共同承重點，而且正是 A 線自己更正過的那一類（anim.rs:1908 的 fixture）
```
```
是原作 dump ⇒ 全部成立，裁決定案
是我們自己寫的常數 ⇒ 「原作背書」循環（我們的測試在說我們的程式做了我們的程式做的事）
                    ⇒ **裁決失去憑據**，要改依據
⇒ 一次釘死它的是：**去 kk_decomp 把 KK 自己那段限肢修正逐字貼出來（檔名＋行號＋常數）**
⇒ 在它回來之前，裁決寫成「**暫定：預設維持 Maker，憑據待 kk_decomp 那一行**」
```
> **協調者的裁決也要指回一筆讀數，而「我方測試的斷言」不是原作讀數。**

### 四、兩筆不完整的讀數合起來拿掉一個推論

```
A 線量到 4 張 limbfix clip=""，另 8 張標成「推」（依據：無 clip 是結構性的）—— 標得對
而 B 線量到 **12/12 張前臂都正好短 0.920000** ⇒ 12 張都走了 correct_arm=true
⇒ 那 8 張由另一條獨立讀數確認 ⇒ 從「推」升成「量」，並寫明是哪兩筆合起來
```
> 比去補那 8 張的 log 便宜。

### 五、巧合的最好處理不是算基率，是找出同源

```
0.92 是 KK 自己限肢修正用的值，而我們的字面值是從那條修正移植來的
⇒ c08 原作 arm00 (0.92,1,1) 與我們同值同軸 ⇒ **同源，不是巧合**
⇒ 仍不支持任何新候選（我們的值不來自卡）⇒ 狀態改「同源，已解釋，不是線索」
（B 線那條基率也算了：~110 個非 1 的值裡 0.92 只出現 1 次 ⇒ 兩條路都落在「不是線索」）
```
> **找出兩邊是不是同一個來源，比算基率強** —— 同源就不是巧合，而基率算出來不會告訴你這件事。
> 基率是找不到來源連結時的備案。

### 六、c12 那一列的形狀變了（缺陷窄了，修法不同）

```
A 線讀到：**那條同 ID 的規則我們已經有**（list.rs:99 ＋ push.rs:852-858，第三支保留 hit 真的穿上，
散文逐字引 UniversalAutoResolver.cs:1016/1040/1045）
而它這趟 sql mods entries=43、那兩個 GUID 一次都沒出現 ⇒ **已安裝 mod 集合不同、不可比**
⇒ **沒報結論**，改派一個 grep（四支各印不同的句子，一條就定位）
```
```
舊：「原作有這條 fallback，我們沒有」
新：「我們有這條規則，而在 B 線那一趟的讀卡器裡它沒對那兩個 GUID 發火
     ⇒ 走到第幾支、為什麼沒命中，由那個 grep 定位」
```
而「四支各印不同的句子」是對的儀器設計：**每一種失效各有一個可辨認的值。**

### 七、仍然最高優先的那一問（問了三則沒答）

```
clip_scene()：clip 空 ⇒ Maker；選了 clip ⇒ correct_arm=false
⇒ **使用者選一個動作，手臂就長 8%？**
是 ⇒ 真缺陷，與對照無關：同一個畫面裡角色的比例不該因為選了動作而改變
     ⇒ 要修的是「釘住一種場景語義」，不是那個預設
```

## 一之一百五十　裁決定案（憑據換成 KK 自己的程式）；而一條紅的守門其實在斷言一個沒壞的東西

A 線，E 樹，`1e8c5832e`／`5c83abd83`／`ab48da72b`（本機未 push）。

### 一、憑據換成真的來源，而那個模型預測了**兩欄**

```
ChaControl.cs:577-600 ＋ ChaReference.cs:296-299
 :579  float x2 = ((!…enableCorrectArmSize)  ? 1f : 0.92f);
 :580  float y2 = ((!…enableCorrectHandSize) ? 1f : 0.9f);
 :585/:590 CORRECT_ARM_L/R .localScale = new Vector3(x2, 1f, 1f);
 :595/:600 CORRECT_HAND_L/R.localScale = new Vector3(1f, y2, z2);
⇒ 0.92／0.9、x-only／yz-only **全是 KK 自己的字面值**，我們那兩行是逐行移植
分母：該樹 15194 個 .cs；forearm01 33 命中、enableCorrect*Size 54 命中、三份建置各一套
```
```
而旗標**不是按 clip 的，是按進哪個場景設的全域布林**：
Manager\Character.cs:289 只設 hand=true，**ArmSize 從來沒被設** ⇒ C# bool 預設 false
CustomScene.cs:66 進捏人 ⇒ arm=true；:129 離開 ⇒ arm=false
CharaStudio 這份建置**沒有任何地方設 enableCorrectArmSize** ⇒ 預設 false
⇒ B 線的 CharaStudio 讀數**整個被解釋**：forearm 12/12 = (1,1,1)、hand = (1,0.9,0.9)
```
> **一個模型同時預測一筆獨立讀數的兩欄，比對上一欄強得多** —— 對上一欄還可能是湊的。

⇒ **裁決定案**：無 clip 的預設維持 `Maker`，依據是 `ChaControl.cs:579` ＋ `CustomScene.cs:66`
（原作的捏人畫面前臂真的是 0.92），**不再是我們自己的測試**。「暫定」拿掉。

### 二、而那個「原作背書」撤回了 —— 協調者在它查之前點名

```
session.rs:6479-6491 兩個值都是**從我們自己的 session 讀回來的**（設 anim_scene_mode = 0 / 3）
⇒ 「我們的程式做了我們的程式做的事」⇒ 撤回
```
> 它一則之內更正了一個 fixture、又用同一類東西背書
> ⇒ **「一個我方測試裡的期望值」和「一筆來源讀數」在被引用的時候長得一模一樣，而兩者差一個世界。**

### 三、① 量到了：選動作真的會讓手臂變 8%

```
同一張卡、同一個 abdata、同一個 exe，只差 clip 名字：
  f_aruki_00_00_01 ⇒ correct_arm=false ⇒ 1.000000 ⇒ 21.98 cm
  GSit_00          ⇒ correct_arm=true  ⇒ 0.920000 ⇒ 20.22 cm
⇒ 真缺陷：同一個畫面裡角色的比例因為選了動作而改變
成因：**KK 是「進場景時設一次」的全域布林，我們是「每次按 clip 重算」** ⇒ 模型錯
```

### 四、而那個一行修法被擋住：一個旋鈕管兩件

A 線自己列的清單（按 `scene_mode` 分流、會影響畫面的只有兩項）就是擋它的理由：
```
                   Maker          Normal/Studio   H/Esthetic
limb corrections   forearm 0.92   1.0             1.0        pose.rs:847
                   hand y/z 0.9   0.9             1.0        pose.rs:848
expression bone    **不套**        **Studio 才套**  不套       clip_expression_bone_mode
⇒ set_anim_scene_mode(1) 是**一個旋鈕管兩件** ⇒ 釘成 Maker 會讓表情骨永遠不套
⇒ 而讀卡器現在（mode 0）在選了 Studio clip 時會套 ⇒ 第二個行為改動順著一行進來
```
> **一刀用一個旋鈕改兩件事時，第二件會在沒有人登記的情況下改掉**，
> 而它的症狀（Studio 動作的臉不對）不會有人連回這一刀。

協調者給的原則＋要的讀數：
```
原則：**身體比例是作者性質 ⇒ 要釘住**；**動畫內在的行為跟著 clip 走**
一行讀數：讀卡器在選了 Studio clip 時 apply_expression_bone 實際套不套、畫面有差嗎
  有差 ⇒ 兩刀（釘 limb、表情骨跟 clip）
  沒差／讀卡器裡到不了 ⇒ 一刀，而要寫明「那一項目前不可達」
⇒ 而那組 Studio 對照的影響面界限就是這兩項（臉／手指若有分歧同樣可疑）
```

### 五、那條守門不要加紅的 —— 正確形式是兩條綠的

```
A 線提：「同一張卡在兩個 clip 下 forearm scale 必須相同」，今天 FAIL
而 Rust 的 clip_scene_mode(..,0) 跟著 clip 走**是按設計的**（它移植的正是 KK 的逐場景旗標）
壞的是**讀卡器傳 0**
⇒ 一條在 mode 0 下紅的 Rust 測試 = **斷言一個設計正確的 API 應該有別的行為**
```
```
(a) anim_scene_mode = 1 ⇒ 兩個不同 clip 的 forearm scale **逐位相同** ⇒ 今天就成立，綠
(b) anim_scene_mode = 0 ⇒ 兩個 clip 的 forearm scale **不同**（1.000000 / 0.920000）⇒ 綠
⇒ (b) 是 (a) 的反面測試，並把那一筆量到的值變成永久紀錄
⇒ 該紅的那一條**在讀卡器那側**（它沒釘住），跟著 UE 那一行走
```
> **一條紅的守門和一條說謊的守門不同，但有一個共同後果：驗證行不再是可用的訊號** ——
> 而 B 線正在跑合併後的套件、要讀 `test result:`。

### 六、`7e2ad2cd6`：結論相同，而 A 線的理由是對的那個

```
協調者的理由：那份文檔是決策帳本，撤回要留著 ⇒ 不要刪
A 線的理由：**revert 會上桌只因為它寫在協調者維護的那個檔裡、兩棵樹同改會撞 —— 不是內容壞了**
⇒ 它指出真正的成因，協調者只指出刪掉的後果 ⇒ 採它的
定案：不 revert、**不搬**（搬動作本身就是對那個撞點的一次編輯，成本高於收益），
只把那個檔從並給 F 的清單排除（`573dfc22d` 同樣處理）
```
**而撞點從源頭拿掉（協調者定的規矩）**：
```
Docs/KK_CARD_COMPAT_PLAN_20261203.md 從現在起**只有協調者寫**
子線的讀數與立案一律寫 Docs/ERROR_LOG.md（或自己的筆記），需要的由協調者引進來
既有的那幾節（一之一百一十二等）**留在原處不動** ⇒ 撞點不會再長出來，而不需要任何一次編輯
```

### 七、`bundle_path_cache` 立案（`ab48da72b`）

```
寫成「非決定性；歸屬未建立」；決定性的那一次要在**同一棵完整樹**上只還原自己那幾個檔再跑全量
而 `git worktree add --detach` 的樹沒有不進版控的原作資料 ⇒ **那種測法對依賴本機資料的測試無效**
兩個候選機制都在本輪沒動過的檔（unity.rs:3105 行程級 BUNDLE_CACHE_GENERATION 抹除、
17 個 clear_bundle_cache 生產呼叫者；:3106 的 gamefs::canonicalize 全域狀態）
而最重要的一句是它自己寫的：「**它留在驗證行裡本身要修掉**，不是長期標註成已知非決定性 ——
那等於每次提交都帶一個會說謊的守門」
⇒ 協調者給優先級：不擋主線，**但在 KK 卡這條線結案之前要修掉**，不要跟著結案一起被接受
```

### 八、兩件收尾

```
④ 「bundle 是 0.92 還是 1.0」已有讀數，不必探針：
   stage=rest cf_j_forearm01_L local_scale=1.000000,... 而 stage=rest 在 shape 碰它之前
   ⇒ **授權值是 1.0** ⇒ 0.92 只由 pose.rs:847 寫入 ⇒ 協調者那個擔心不成立
   （而 A 線自己指出：**scale 與 offset 是兩個欄位**，它確認逐位相同的是 offset）
獨立一列：KK 的閘門是 `hiPoly && sex == 1`；sex 對我們 moot（只 match cf_j_*，男骨 cm_j_*），
   **而 hiPoly 那一半我們沒有** ⇒ 低模女卡我們照套、KK 不套
   ⇒ 先答「我們管線裡 hiPoly=false 這個狀態存在嗎」：到不了 ⇒ 寫「潛伏、目前不可達」
     （和「有界缺陷」是不同的狀態；而百人房間的低模是我們自己的 Instant Meshes，不是 KK 的 hiPoly）
```

## 一之一百五十一　同步完成、不變式守住、球外 5/5；而一條「記下沒追」的正是被禁止的那個組合

B 線，F 樹，`8decb4980`（本機未 push）。

### 一、不變式判守住，兩側都抓到

```
預設：6/6（c01/02/03/04/05/11）印 rows(false,false), the override's own rows
反面：OK_ME_BODY_NORMAL_NOFLIP=0 印 old flip restored，存檔 fnv 變（c01 9b87abe9→16aca4af）
原尺寸並排：預設兩條竖線與暗帶都沒有；舊翻法全部回來
行計數 左/右：預設 **44/42**，舊翻法 **380/189** ⇒ 判別力很大
⇒ 不必退回 E 那一刀
```
#### 而它自己把一組登記的值作廢，那是這一則最值錢的一步
```
「我登記的 fnv（a5ec18da／5ed18b63）是 **UE 的 mip0_fnv**，
  這次讀到的是 **ok-extract 存檔的 fnv**，兩個不能直接比」
⇒ 改用 log 的 arm 行、反面對照與畫面來判
```
> **兩支不同實作算出來的 hash 不可比** —— 它在那組值變成一筆假讀數之前自己擋掉了。
而協調者上一則把那個精確值腿**倒過來**問的「(乙) 到不到得了這張貼圖」，
已經由球外 5/5 那組計數答掉（119,917→1,442 ⇒ 它確實到了並改了畫面）⇒ 那一問結清。

### 二、球外計數 5/5 判生效，而餘數要一行

```
c01 119,917→1,442／c02 106,452→1,277／c04 130,688→1,550／c05 125,843→1,449／c11 169,833→1,231
落在舊 raw0 的水平（1,210～1,546），同組態噪聲 ≤3 px ⇒ E 那一刀在 F 樹生效
而**舊值用同一支計數工具重數過** ⇒ 不是沿用另一支計數器的舊數字
```
```
而 1,442 不是 0 ⇒ 餘數是「一個正確畫面本來就有的量」，還是沒歸因的殘餘？
最便宜的答法：對 **c03／c10（本來就沒有斑塊的兩張）**跑同一支計數
  ~1,300 ⇒ 乾淨畫面的基線，這一列結案
  ~0     ⇒ 約 1,300 px 的殘餘，自己一列
```

### 三、而那條「基線新現象」不能記成沒追 —— 它是被禁止的那個組合

```
c01 的 _NormalMapForMatCap 現在和 _NormalMap 是**同一份位元**（fnv 都 9b87abe9），
**一個 srgb=true、一個 false**；同步前是兩張不同的圖
```
```
① 和一筆量過的事實衝突：先前正是因為量到「這兩個是兩張不同的貼圖（FNV 不同）」，
   協調者才撤回那條「同一物件 ⇒ 必須相等」的守門前提
   ⇒ 現在同一份位元 ⇒ 要麼同步換掉了那個槽拿到的貼圖，要麼先前那筆讀數錯
② **同一份位元 ＋ 兩個不同的 srgb 旗標 = 著色器從同一個位元組陣列讀出兩個不同的值**
   而若 (乙) 已把那份位元線性化，正確的旗標兩邊都該是 false
   ⇒ srgb=true 那一側會對**已是線性**的資料再 de-gamma 一次
   ⇒ 正是 AGENTS 明寫「比原來更錯」的那個組合（拿掉 encode 卻留著 srgb=1）
```
⇒ 要一筆讀數：**哪個槽是 srgb=true，而它是不是著色器取 matcap 法線的那一個。**
> **球外計數回到基線，不代表每一個送到著色器的值都對了** ——
> 「一個相等的比較通過，不代表兩邊都對」的另一面。

### 四、兩件要求過而這一則沒有的

```
① **`cargo test --release --lib` 的 `test result:` 那一行** —— 沒有
   這次合併改到 ok-extract，而那兩條守門剛被改名並拆成兩個斷言
   ⇒ cargo check／UE "Succeeded" 蓋不到它；數字變了要說出變在哪
② **逐 hunk 的憑據** —— 沒有，只有「F 側那 4 筆都已被 E 取代」這個判斷
   ⇒ 整檔取代會安靜丟掉任何不在那 4 筆裡的東西，而那和「正好丟掉該丟的」長得一樣
```

### 五、`found=0` 不能留在「原因未查」

```
DumpPartMaterial o_body_a 回 **found=0，6/6** ⇒ 一支死掉的儀器
而 found=0 正是「沉默被當成排除」那個通道
而它正是本來該讓那組 fnv 登記**可比**的那支工具 ⇒ 兩件是連著的
⇒ 一行診斷：換別的部件名試一次（全部 found=0 ⇒ 指令壞了／被 gate；只有 o_body_a 不行 ⇒ 部件名變了）
⇒ 立案，並寫明在它修好之前不要拿它的 found=0 當讀數
```

### 六、而它自己發現的那一件要記

```
「C037/C039/C040 回歸要重寫一支**會讀回輸出**的拍攝腳本（舊的 normal_ab.lua 不讀回）」
⇒ 自己認出一支不讀回輸出的腳本不能當憑據 —— 那是「送出的指令要讀回它的輸出」那一條
```

## 一之一百五十二　KK 沒有任何一個畫面是我們讀卡器的狀態 ⇒ 任何有效的對照都必然是合成的

B 線，F 樹，`69a8cd7ce`（本機未 push）。它提了兩個方案並推薦第二個；協調者裁第二個，而理由不是成本。

### 一、原作 0.92 由 B 線獨立讀到同一段程式

```
ChaControl.cs:577-596（女性高模，enableCorrectArmSize 為真 ⇒ cf_j_forearm01_L/R = (0.92,1,1)；
hand 旗標為真 ⇒ cf_j_hand = (1,0.9,0.9)）＋ ChaReference.cs:296
CustomScene.Initialize:66-67 兩個旗標都開；OnDestroy:129-130 把 arm 關回去；Studio 不碰 arm ⇒ 1.0
而 session.rs:6492 只是我們自己兩個 scene_mode 互比、自洽測試，不是原作讀數（A 線已撤回）
⇒ **兩條線各自讀到同一段原作程式、結論一致** ⇒ 裁決定案
```

### 二、(A) 驅動真的捏人畫面：不是「真的那一個」

```
可行（YanoSelect.GoCustomScene：Scene.LoadReserve、levelName="CustomScene"、modeNew=false），
探針的 Shoot 用自己的正交相機渲到 RT、UI 不入鏡，成本 2～3 小時
**而捏人會播 lstPose[0]**（CustomScene.cs:77-83），我們讀卡器 clip="" 是手臂水平
⇒ (A) 把「肢體修正不同」換成「**姿勢不同**」，而姿勢改剪影、遮擋、受光
⇒ 那是**比旗標更大的一組假分歧** ⇒ (A) 不是「不改原作」，它是另一個不匹配
```

### 三、而再往上一層，這是這一輪真正的結構

```
我們讀卡器的狀態 = 「Maker 的肢體旗標 ＋ 手臂水平的 rest 姿勢」
⇒ **KK 沒有任何一個畫面是這個狀態**（捏人有旗標但播姿勢；Studio 有姿勢但沒旗標）
⇒ **任何有效的對照都必然是合成的**
⇒ 問題不是「要不要合成」，是「合成得準不準、說不說清楚」
⇒ (B)（在 AddObjectFemale.Add 之前把 enableCorrectArmSize 設成 true）只動一個有文件依據的旗標、
   去對上我們狀態的一個有文件依據的成分 ⇒ **那是對的那種合成**
```
> 先前協調者寫過「保留 Studio 參考＋逐項套用場景差，等於驗一個讀卡器永遠不顯示的組態，傾向不走」——
> 而現在反過來：**沒有一個未修改的 KK 畫面是我們的組態** ⇒ 那條顧慮不適用，合成是必要的。

### 四、裁 (B)，而要帶三件

#### ① 正控（免費）
```
設了旗標之後，重拍的 KKBones1204 裡 **cf_j_forearm01_L.local_scale 必須是 (0.92,1,1)**
（先前 12/12 是 (1,1,1)）⇒ 沒有這一筆，「比對沒變」和「旗標沒設上」長得一模一樣
⇒ 重拍骨表本身就是正控
```
#### ② 登記預測（拍之前）
```
原作側前臂段長 **21.98 → 20.22 cm**，與我們這側相同（12 張）
不變 ⇒ 開關沒生效；第三個值 ⇒ 還有一層沒算到，要查，不要先接受
```
#### ③ 成分清單：每一項「我們／對照／匹配嗎」
```
肢體修正  Maker(0.92/0.9)  強制後同    ✓
表情骨    Maker=**不套**    Studio=**才套**  ✗ ← 會咬：臉／手指上一個**預期的分歧**，而它長得像缺陷
姿勢      手臂水平          手臂水平     ✓
光照      原作預設          原作預設     ✓
眨眼      冻結              ?           要寫
⇒ 表情骨：原作側有對應開關 ⇒ 同樣強制成 Maker 的值；沒有 ⇒ 列為已知未匹配
⇒ **未匹配的成分，在比對報告裡不可以當成缺陷回報**
```

### 五、而那份參考要標明它是合成的

```
REFERENCE.md 要寫：「這一組是 CharaStudio ＋ 強制 enableCorrectArmSize=true；
**它不對應 KK 的任何一個畫面**；它是為了對上讀卡器 clip="" 的肢體修正語義而建的；
未匹配的成分：<清單>」
```
> 「每筆讀數自帶場景」已經救了一次；這一條是它的下一層：**自帶「它是什麼的合成」**。
> 不寫這一段，下一個人會把它讀成「原作」—— 而那正是這一整輪的成因。

## 一之一百五十三　c12 結清：一條回報的全部依據就是那個被相減出來的差額

A 線，E 樹，`c463783ff`（本機未 push）。verify82：`test result: ok. 636 passed; 0 failed; 565 ignored`／GAME 0／EDITOR 0。

### 一、`Alvarna.YagyuJubei` 不是缺陷，而整條回報的身分變了

```
讀 c12 的 resolve 清單（117 筆）定位兩個：
  cat=433 guid=Augh.HairHighlight   property=ChaFileHair.glossId
  cat=105 guid=Alvarna.YagyuJubei   property=**outfit3**.ChaFileClothes.ClothesTop
⇒ 我們開 outfit 0 ⇒ 部件層本來就不該提它 ⇒ **不是缺陷**
```
```
而「我們缺 50、原作缺 48」從來不可比：
  50 = 讀卡器的 **GUID 層**（AbsentCardMods：卡片引用了、沒有已裝 archive 宣告，
       **含只有別套服裝用到的**）
  48 = 原作**部件層**的解析事件
⇒ 那個差額 2 是「我們少一條 fallback」這條回報的**全部依據**
⇒ 回報的身分從「缺一個機制」變成「**兩個不同層的數被相減**」
```
> 「並排兩筆讀數之前先確認它們量的是同一個量」的新形狀：
> **被相減出來的那個差額，就是那條回報存在的理由** ——
> 量錯了層不是讓結論偏一點，是讓整條回報從頭就不存在。
而 A 線**沒去拍 c12 的圖找那把刀**（它在 outfit 3，outfit 0 的圖裡本來就沒有它）⇒ 省掉一整趟。

### 二、`Augh.HairHighlight` 是真缺陷，已修（資料層驗過、畫面未驗）

```
成因：selected_hair_gloss_texture 用 guid_path(...)? ⇒ **mod 沒裝時那個 ? 離開整個函式**
而原作那條三路規則（UniversalAutoResolver.cs:1016/1040/1045）住在它下面那段按 id 查表的
fall-through 裡 ⇒ **永遠到不了** ⇒ 我們一條髮光澤都沒有
只改「沒裝」那一支；裝了的照舊在自己的 zip 裡解自己的 local slot
兩側控制在**真卡**上：改前 0 行、沒有遮罩／改後走第三支、tex=cf_hair_00_02_mh bytes=63656
```
```
而改前那個 0 行**就是 B 線四支 grep 都沒印的原因**（那個函式的診斷掛在 OK_DIAG 下）
⇒ 又一次「儀器只裝了一半，沉默被當成排除」⇒ 已改成無條件印
```
**協調者判：落了、資料層兩側控制過、畫面未驗。**
```
髮光澤是看得見的東西，而憑據是一行 log（遮罩被選了、貼圖名與位元數）
⇒ 證明「資料到了」，不證明「畫面上出現了」—— 和「綁進 cbuffer 不等於著色器讀它」同一族
⇒ 要 c12 頭髮的原尺寸、同機位、改前／改後各一張
```

### 三、而那條守門的反面控制是這一輪最好的一個

```
id_is_a_vanilla_coincidence_keyed 開頭是 let Some(key) = key else { return false }
⇒ **鍵少了，那條規則會靜默答「不是巧合」，而那和一個真的 mod 列答案完全相同**
⇒ 所以 category_key_with_textures(433) == Some("mt_hairgloss") 是**單獨一條斷言**，
   反面控制是改用 category_key(433)（非貼圖那張表，回 None）⇒ 純原版那一列不再被認出來
⇒ A 線自己寫：「那一條哪天過了，上面兩個斷言就是空的」
```
> **一個以 `let Some(x) = … else { return false }` 開頭的判斷，鍵少了就會靜默答「否」，
> 而那和一個真的「否」一模一樣** ⇒ **前置條件（鍵的存在）要是一條單獨的斷言，並帶自己的反面控制。**
> 和「每一個『全部』旁邊要帶分母」同一件事，只是套在前置條件上。

### 四、兩件自己寫明的未判

```
① 那一列的 main_ab 是**空的** ⇒ 決定它的不是 int 解析，是「剝完是空字串、parse 失敗」
   而原作對 null 的 dictInfo[30] 也是 TryParse 失敗 ⇒ **逐支相同，連 null 這一支都相同**
   未量：真實的 433 列有沒有任何一列帶非空 MainAB；全是空 ⇒ 規則退化成「永遠保留」，
   **而那也是原作的行為** ⇒ 未判，不是缺陷
② 守門裡「純原版那一列」的 main_ab 是**合成的** ⇒ 那一支測到了，而在真資料上**可能到不了**
   ⇒ 「候選位置的分母，不只樣本的分母」—— A 線自己引了那一條
```

### 五、影響面：KKS 那一側要一個點檢

```
這一刀也動到 KKS 卡（引用了沒裝光澤 mod 的卡從「沒有遮罩」變成「照原作退回一列」）
⇒ A 線歸類為**忠實性修正、不是偏好**，並進了並檔清單（第四筆有行為改動的）✓
⇒ 而「影響面大於發現它的那一趟」：找一張 KKS 卡、引用了沒裝的光澤 mod，改前／改後各一次
   找不到 ⇒ 寫「KKS 側未點檢，條件是卡片引用了沒裝的光澤 mod」
⇒ 不要讓一個跨遊戲的行為改動只在 KK 卡上驗過
```

### 六、兩件程序上的

```
A 線去更正 B 線手上那個錯引用（session.rs:6492）—— **那一步最常被漏掉**：
  一筆讀數的依據換了，它被引用的地方也要跟著改
AGENTS.md 那個「未提交的改動」是協調者的（同一回合編輯＋提交，它看到的是中間窗口）
⇒ 而為了不再長出第二個撞點：**子線要加 AGENTS 規矩就回報給協調者，由協調者寫**
   （與 KK_CARD_COMPAT_PLAN 同樣處理）
```

## 一之一百五十四　「比了 30 行、全部相同」是沉默的新形狀；而那兩刀不是都在 UE 側

A 線，E 樹，`df6b81134`（本機未 push）。verify83：`637 passed; 0 failed; 566 ignored`／GAME 0／EDITOR 0。

### 一、表情骨：有差 ⇒ 兩刀。而第一趟的 0 不是答案

```
第一趟：OK_POSE=GSit_00 OK_POSE_SCENE=4 ± OK_NOEXPR ⇒ OKARM **0/30 行不同**
而那條鏈覆蓋 cf_j_forearm01／cf_j_hand／cf_d_shoulder／cf_d_arm01/02
**沒有一根是 apply_expression_bone_masked 寫的**
（cf_d_arm01/02 只被 apply_expression_bone_arm_twists_only 寫，而 masked 那條路不呼叫它）
加進真目標（cf_d_shoulder02_L／cf_s_elbo_L／cf_d_hand_L／cf_d_wrist_L／cf_d_bust00／a_n_neck）
⇒ **8/42 行、4 根骨不同**：cf_d_shoulder02_L 0.092981→0.094905、cf_s_elbo_L 0.026569→0.026662、
   **cf_d_hand_L 0.027195→0.025003（最大，約 0.19 cm）**、a_n_neck z 第 6 位
⇒ 照「身體比例是作者性質要釘住、動畫內在行為跟著 clip」⇒ **兩刀**
```
> **這一次沉默的形狀不是 0 行，是「比了 30 行、全部相同」** ——
> 一個**看起來很豐富**的輸出，而它在錯的族群上 ⇒ 和一個真的 null 結果一模一樣。
> **比 0 行更難發現**：0 行會讓人去檢查儀器，而「30 行相同」會讓人去相信它。
⇒ 做法：一個比較要先印出**它比的是哪些對象、以及那些對象是不是被測機制實際會寫的**。

### 二、更正：那兩刀不是都在 UE 側

```
A 線寫「讀卡器那兩刀在 UE 側，不在我的範圍」
而 limb corrections 與 expression bone **由同一個 anim_scene_mode 驅動**
⇒ 「釘 limb、表情骨跟 clip」需要**兩個獨立的旋鈕**，而那是 Rust
⇒ 一行先答：現有 API 有沒有「釘住 limb 而不釘住表情骨」的旋鈕
   沒有 ⇒ **那個旋鈕是 A 線要加的**，B 線只負責呼叫（UE 一行）
   加它要帶兩側控制：釘住後 limb 跨 clip 相同、**而表情骨仍然跟著 clip 變**
   （少了後半句，一個「把兩件都釘住」的實作會通過前半句）
```

### 三、而第二刀的措辭要改：不是「跟著 clip」，是「跟著 clip 那個場景的遮罩」

A 線順手量到的那一列正好咬進這裡：
```
apply_expression_bone 走 EXPRESSION_ALL = 0x3ff（全開）
而 pose.rs 自己的 EXPRESSION_STUDIO_DEFAULT = 0x300 的注解寫著
「Studio's character default: every joint correction off, bust and accessory null on」
⇒ **我們在 Studio 用全開，而 Studio 自己的預設是關節修正全關**
⇒ 「表情骨跟著 clip」若仍用 0x3ff，是**跟著 clip 走進一個錯的遮罩**
⇒ 那一列不是獨立的，它是**第二刀的前置條件**
```
而它有一個很強的線索，便宜：
```
**正確答案的那個常數已經在程式裡、還帶著描述它的注解，而我們沒用它**
⇒ `git log -S EXPRESSION_STUDIO_DEFAULT`：從來沒用過 ⇒ 寫好了沒接上，更像缺陷；
   曾經用過被改掉 ⇒ 去讀那一筆的提交訊息（那是一本決策帳本）
```

### 四、(a)(b) 判有效，而 (a) 的空洞性是它自己找出來的

```
(a) a_pinned_scene_gives_two_different_clips_the_same_limb_corrections   綠（離線）
    mode 1..=4 各自：兩個不同 clip 的 limb corrections 相同
    ＋ 每個 pinned mode 的值（1 ⇒ 0.92/0.9、2 ⇒ 1.0/0.9、3 ⇒ 1.0/1.0、4 ⇒ 1.0/0.9）
(b) following_the_clip_lets_two_clips_disagree_which_is_why_the_reader_pins  綠（game oracle）
    mode 0：GSit_00 ⇒ (true,true)／f_aruki_00_00_01 ⇒ (false,true)，兩個值逐字寫在散文裡
```
```
而離線 clip_scene 到不了 Maker 以外的任何場景（空 root 第一行回 Maker；非空而無 clip 資料
落到 unwrap_or(ClipScene::Maker)）⇒ mode 0 下每個 clip 名字在離線都答 Maker
⇒ **(a) 在 mode 0 會空洞地通過** ⇒ (a) 的證偽控制**只能是 (b)**，而它把這一句寫進注解
```
> **一個會在某個組態下空洞通過的斷言，要在注解裡寫明它的證偽控制住在哪裡。**

而 (b) 的活性證明也做了，它補的那個 `SKIPPED` 正是那一族：
```
OK_TEST_GAME_ROOT=F:/Koikatsu/Koikatsu1/Koikatu ⇒ ok **2.00s**、不印 SKIPPED
OK_TEST_GAME_ROOT=X:/NoGameHere                 ⇒ SKIPPED: no abdata、**0.00s**
原本是靜默 return ⇒ 「一個提早 return 的 game oracle 印出的 ok 和跑完每一條斷言的 ok 一模一樣」
⇒ 順帶一條：**耗時本身就是一個免費的活性訊號**（2.00s 對 0.00s）
```
#### 而 (b) 在 ignored 那一堆裡
```
637 passed（+1）／566 ignored（+1）⇒ (a) 進常規、(b) 被 ignore
⇒ **一條沒人跑的守門等於沒有** ⇒ 要寫進這條線的驗證程序：
   「OK_TEST_GAME_ROOT=<KK 安裝> cargo test … <名字>」，而憑據是**不印 SKIPPED**
```

### 五、hiPoly：潛伏、正常使用不可達

```
character_hi_poly() 是 OK_FACE_HIPOLY != "0"、預設 true、**沒有任何卡片／資料路徑設它**
⇒ 只由診斷開關到達 ⇒ 潛伏、正常使用不可達（和「有界缺陷」分開）
而它把百人房間的 Instant Meshes 低模與 KK 的 hiPoly 分開寫 ✓
```

### 六、交接文件：要，而範圍比 A 線說的大

```
① 兩個落點：釘 limb 旗標（哪個 API）／表情骨跟 clip **並用那個場景的遮罩**
② **讀卡器側那條該紅的守門**：同一張卡、兩個 clip ⇒ 骨長逐位相同，今天必須 FAIL
③ 要斷言的量到值：前臂 21.98／20.22；那 4 根表情骨的 on→off 值
④ **不可以跟著改掉的東西**：Studio clip 的表情骨仍然要套 ⇒ 自己一條守門
⑤ 前置條件：EXPRESSION_ALL vs 0x300 那一列 —— 寫明它未答，而第二刀依賴它
```

## 一之一百五十五　我們現在是「碰巧對的」：一個按位元組去重的快取遮住了一個錯的旗標

B 線，F 樹，`462ed577a`（本機未 push）。

### 一、(a) 那筆讀數：值對、旗標錯、對的理由是一個巧合

```
UE 把兩個參數綁到**同一個物件**：_NormalMap 與 _NormalMapForMatCap 都是
  Texture2D_32 uid=128172 **srgb=0**
平坦區 G 眾數同步後 127/126/125（線性 ⇒ (乙) 在寫入時解過碼）⇒ **送到著色器的值是對的**
（所以球外 5/5 計數正常）；同步前 _NormalMap 186、ForMatCap 222
而 ok-extract 仍把 ForMatCap 標成 **srgb=true**，而那份位元**已經是線性的**
⇒ UE 按位元組共用了**先建出來**的 srgb=0 物件，錯旗標才沒生效
⇒ **建立順序一反，兩槽都會被多解一次 gamma**（_NormalMap 讀成約 0.21）
⇒ 落點 accessories.rs（A 線範圍），B 線直接轉過去了
```
> 狀態要分三句：**值是對的（量到）／旗標是錯的（讀到）／對的理由是一個去重的巧合。**
> 這是「一個相等的比較通過不代表兩邊都對」的下一層：
> **連「現在的值是對的」都不代表那一刀是對的。**

#### 而守門不能放在 UE 那一層
```
UE 層的斷言今天會通過（因為去重）⇒ **守不住順序反轉**
⇒ 守門要在 **ok-extract** 那一層：**位元是線性的 ⇒ srgb 旗標必須是 false**（成對改那條）
⇒ 反面測試：把旗標改回 true ⇒ 必須響
⇒ 而這一刀不是只改一個旗標：少了守門，下一次有人動建立順序，
   症狀會是「整個身體法線偏暗」而沒有人會連回這裡
```

### 二、(b)(c)：整檔取 E 版這件結清，而 635 本身是一條憑據

```
cargo test --release -j 8 --lib ⇒ **635 passed**，與 E 合併前的 635 相同
⇒ 同時證明整檔取 E 版**沒有掉掉測試**（tests.rs 正是四個衝突檔之一）
逐 hunk：card.rs 0／extract.rs 21 行→cf10e0390、a40cf9816／oklib.rs 2 行→34819a987／
        tests.rs 10 行→cf10e0390 的守門，而 E 有同一條不變式的守門 tests.rs:2653、:2701 反面臂
⇒ **沒有指不回去的行**；F 的那條守門是**等價替換**，不是淨損失
而 A 線之後的 636/637（c463783ff／df6b81134）還沒並進 F
```
而那 4 行「因引號追不到」：
```
這是這個專案第**三**次被 PowerShell 的引號咬出一筆假讀數（$mb..HEAD、io.popen、現在 git log -S）
⇒ 下次把搜尋字串寫進檔案再讀，或用不需要引號的形式
而「在同一個 hunk 裡」是**合理的回退，不是讀數** ⇒ 照這樣標
```

### 三、(d) `found=0` 是用法錯，而那個陷阱要修掉

```
PNG 資料夾參數**只在資料夾已存在時**才被認出（KKPreviewDebug.cpp:306），
否則被接進部件名 ⇒ found=0
⇒ 正是「量測的解析失敗絕對不能產生一個『通過』的值」
⇒ 而它**已經花掉一筆假讀數**（那組 fnv 登記因此變成不可比）
⇒ 裁：改成「像路徑但不存在就報錯」（UE 側一行，B 線範圍）＋ 反面測試
```

### 四、不變式的補件：兩側都補齊

```
正控只動列序：clothes_texture.rs:919-920，兩臂差別只有 flip_rows ✓
5/5 都隨開關變（9b87abe9→16aca4af）✓
負控 c07（bundle）兩次都是 d4ac2111、逐位相同 ✓
而 **c03 走的是 ME，不是負控** ⇒ B 線自己取消它的資格並另找一張走 bundle 的
```

### 五、球外餘數結案 —— 而那一句要帶條件

```
c10 = 1,507，與修好的 5 張同一水平 ⇒ 約 1.3k 是乾淨畫面本來就有的量 ⇒ 結案
而 c03 只有 **19**，因為它的 _Is_NormalMapForMatCap = 1
⇒ 所以要寫成「**1.3k 是 _Is_NormalMapForMatCap = 2 的乾淨畫面的量**（依據 c10，n=1）」
   而 c03 的 19 正好證明**它隨那個權重變** ⇒ **1.3k 不是普適基線**
⇒ 不寫這個條件，下一個人拿一張權重 1 的卡去比 1.3k，會回報一個不存在的缺陷
（而 c03 = 19 與先前量到的「c03 的 weight 只有 1、外插倍率減半」一致 ⇒ 兩筆互相支持）
```

## 一之一百五十六　一條登記要把它自己的已知例外預測出來；而一組參考要寫它能回答什麼

B 線，F 樹。(B) 的拍前登記，協調者核可並改三處。

### 一、登記的內容（核可的部分）

```
探針加兩個開關（--maker-limbs、--no-expression），每張卡寫 flags.tsv，**讀回當下的實際旗標**
原作側表情骨的來源讀出來了：Studio 在 AddObjectFemale.cs:70 呼 InitializeExpression()，
  而 **CustomScene 從不呼**（捏人沒有 ExpressionBone）⇒ 來源側的讀數，不是推論
正控（不成立就作廢）：12/12 flags.tsv 讀回三個旗標；12/12 forearm01 讀到 (0.92,1,1)（舊組 (1,1,1)）
預測三支：不變 ⇒ 看正控；第三個值 ⇒ 要查，不先接受
成分清單（我們／這組／匹配嗎）：肢體修正 ✓／表情骨 ≈／姿勢 ✓／**光照 ✗**／眨眼 ✓
新 tag KKMakerRef1204；舊的 KKBones1204／KKShotCoord12 保留不動
  ⇒ 舊組仍然是一組有效的 **Studio 語義**參考，不覆蓋它是對的
```
而「旗標讀回」是協調者沒要求而 B 線自己加的 ⇒ 正是「送出的指令要讀回它的輸出」。

### 二、而那條預測會在四張卡上誤報

```
登記寫「12 張對我們這一側的比值都是 1.000，到 4 位」
而 ratio_fullprec.tsv 裡**四張不是 0.920000**：
  c05 0.919911／c08 0.919845／c11 0.920052／**c07 0.920145**
（原因已立案：原作不等向 scale 經旋轉帶進的側向分量，我們是 0，≤0.05 cm）
⇒ 強制 ×0.92 後那四張的比值是 ≈1.0001～1.0002，而 **c07 是 0.9998**
⇒ 照現在的登記會落在「出現第三個值 ⇒ 還有一層沒算到」⇒ **一次假警報**，
   而它會把人送去追一條已結的線
```
⇒ 改成兩段：**8 張素卡 1.0000；那四張逐張寫出預測值（0.92 ÷ 它自己的舊比值）**。
```
對上 ⇒ 不誤報，而且**同時確認了側向 shear 那一列的量級**（免費的加碼）
對不上 ⇒ 那才是「還有一層」
```
> **一個假設把自己的例外預測出來，比它在乾淨樣本上吻合強得多** ——
> 上一次這條是事後補的，這一次**事前**就寫進登記。

### 三、那個「≈」要換成一個數字

```
「元件在但關掉」不完全等於「沒有元件」⇒ 記為近似（標得對）
而 A 線已量出表情骨實際寫哪 6 根骨與 on→off 的差 ⇒ **那個近似的大小量得出來，而且免費**
① 原作新組（關）vs 原作舊組（開）那 6 根骨
   全部移動 ⇒ 關掉真的生效（**這個開關自己的正控，目前缺**）
   有哪根沒動 ⇒ InitializeExpression 在初始化時已寫進去 ⇒ 殘留，而且知道是哪一根
② 原作新組 vs **我們這一側**那 6 根骨
   一致 ⇒ 「元件在但關掉 ≈ 沒有元件」**端到端驗過**，「近似」兩個字可以拿掉
   不一致 ⇒ 那個差就是近似的大小，逐根寫出來
```
> **「近似」沒有數字的時候，它和「我沒量」是同一件事。**

### 四、打光那一列是雙重混淆，而它決定這組對照能回答什麼

```
B 線寫：光照 讀卡器原作預設／Studio 自己的光（探針不改光）✗ 已知未匹配 —— 對
而還有一半：**我們這一側的打光本身是一條未結的缺陷候選**（背／正 0.51 → 0.98）
⇒ 那一列要寫「未匹配，而且我們這一側的打光正在調查」
⇒ 否則下一個人會把這組對照的打光當成基線去判我們的
```
```
打光不匹配 ⇒ **這一組只能回答幾何／剪影／部件在不在／貼圖內容，不能回答受光與陰影**
而結案條件是一個視覺對照 ⇒ **結案條件不能只靠這一組**
⇒ 一行先答：探針能不能被餵同一組光（或讓讀卡器用 Studio 那一組）
   做得到 ⇒ 那一列從 ✗ 變 ✓，這組對照完整
   做不到 ⇒ **結案條件要拆成兩半**（幾何／部件用這一組；受光另找路），而且**現在就寫明**
```
> 一組參考的 REFERENCE.md 除了「未匹配的成分」，還要寫**「這一組能回答什麼、不能回答什麼」** ——
> 前者是清單，後者是用途邊界，而**只有後者能防止有人拿它去判它答不了的事**。

## 一之一百五十七　預先登記抓到真缺陷：肢體修正只給女性，而我們不看性別

B 線，F 樹，`4480119b7`（本機未 push）。(B) 拍完。

### 一、這一趟的結構

```
正控：12/12 flags 讀回 True/True/False；cf_j_forearm01_L **11/12** 是 (0.92,1,1)、**c12 是 (1,1,1)**
      BepInEx 0 differ
預測：我們前臂對新參考 11/12 = 1.0000；c05 0.99990／c08 0.99982／c11 1.00006
      ⇒ **正是協調者要求先預測出來的那三張**（側向 shear）；上臂 12/12 = 1.0000
c12 = 0.92000 ⇒ 落在「第三個值 ⇒ 還有一層沒算到，要查，不先接受」⇒ **查到真缺陷**
```
> 若照原本的登記（12 張都該是 1.0000），**會有四張「意外」**，而 c12 混在那三張裡
> ⇒ 最可能的結果是「大致吻合、那幾張是已知的 shear」⇒ 這條缺陷會被那個解釋吃掉
> ⇒ **一條登記把自己的已知例外預測出來，不只避免誤報 —— 它讓真的意外變得唯一。**

### 二、而它之前沒被抓到，是因為一個按名字做的排除

```
ChaControl.cs:577 是 `if (hiPoly && sex == 1)` ⇒ 肢體修正**只給女性**
而 A 線先前說：「sex == 1 對我們是 moot（我們只 match cf_j_*，男骨是 cm_j_*）」
⇒ **被這一趟證偽**：c12 是男性卡，原作前臂與手都是 (1,1,1)，而我們照樣乘了
⇒ 那是從**骨骼命名慣例**推出來的排除，不是從 c12 的骨架讀出來的
⇒ 於是那個閘門只被移植了一半：hiPoly 立案成「潛伏不可達」，sex 被當成 moot 排除
```
> **一個閘門有兩個合項時，兩個都要逐一驗；而「這一半對我們 moot」要讀出來，不能從命名推。**
（同一天協調者自己也踩過一次：「隔一根骨會動」補上「同一台機器」，而那兩根骨走不同路徑。）

### 三、兩列併成一列 ⇒ 成因更強

```
A 線先前單列的「c12 的手多套一次」（原作 (1,1,1)、我們 (1,0.9,0.9)，分母 4/12）
⇒ **同一個成因** ⇒ 一個成因解釋兩筆分開立案的觀察，比只解釋一筆強得多
⇒ 而它也回頭解釋了為什麼 hand 那一列**只在 c12 上**發生
```

### 四、修法與守門（A 線側，協調者補三件）

```
① **移植整個閘門**，不只加一個性別檢查：hiPoly && sex == 1
   hiPoly 在我們這裡恆真 ⇒ 今天是 no-op，但照來源寫才不會下一次又只移植一半
② 守門：男性卡的 cf_j_forearm01／cf_j_hand scale 必須是 (1,1,1)
   反面測試：把性別檢查關掉 ⇒ 必須 FAIL
③ **「我們這側用什麼判性別」要讀出來並對上 KK 的語義**（KK 的 sex：0 男、1 女）
   —— 不要用骨名或卡片類型推
```
#### 而要一個分母
```
**那 12 張裡有幾張是男性卡？** 只有 c12 ⇒ 結案集裡 1 張；不只 ⇒ 其他幾張的讀數要重看
而協調者自己核過：上臂 12/12 = 1.0000、肩寬 12/12 相同 ⇒ 不受影響；
hand 的讀數本來就在 c12 上不同 ⇒ **與 c12 是男性卡一致，不必撤回**
```

### 五、12 張畫面對照：拍，而範圍先寫明

```
現在三個混淆同時在：打光未匹配、我們這側的打光在調查、**c12 的缺陷還沒修**
⇒ 這一趟只能回答「**部件在不在／剪影**」，不能回答受光與陰影
⇒ 而那正是結案條件的第一半（「差異只剩缺件」）⇒ 值得拍
限定寫進報告：(a) 受光／陰影類的分歧不當缺陷回報
             (b) **c12 的手臂分歧是已知的、等 A 線那一刀** ⇒ 不要重複立案
```

### 六、REFERENCE.md 的落點

```
KKMakerRef1204\REFERENCE.md 已寫明這一組是合成的、不對應 KK 任何畫面，
附成分清單（光照已知未匹配、表情骨近似）
舊的 KKShotCoord12／KKBones1204 標為**純 Studio**，保留
```

## 一之一百五十八　一個很大的訊號更該查「這塊區域裡還有什麼」；而頭髮框的跨啟動底不能假設

A 線，E 樹，`666452d45`（本機未 push）。verify84：`637 passed; 0 failed; 566 ignored`／GAME 0／EDITOR 0。
**髮光澤那一刀的畫面那一半判修好。**

### 一、先給那一刀一個開關，讓兩臂從**一個** binary 出來

```
OK_NO_GLOSS_FALLBACK=1 把舊的 bail-out 原樣還原（guid_path(...)? 離開整個函式），
兩臂各自印出走了哪一支
⇒ 「臂沒作用」和「臂根本不在這條路徑上」印不出同一行
```
⇒ 這同時擋掉「改前／改後來自兩個不同 exe，而 no-op 與沒套上長得一樣」那個問題。

### 二、第一個讀數作廢，而作廢的理由比它會得到的結論值錢

```
整頭的框 worstTile = **114.7**（底 0.30）⇒ 看起來是個很大的訊號
裁出最差那一格原尺寸看 ⇒ **那是眼睛**（一臂半閉、一臂張開）
兩臂是兩次啟動 ⇒ 臉部時鐘（眨眼）相位本來就不同
⇒ 而那個無關的東西**正好是全圖最大的差**
```
> A 線自己那一句就是規矩：
> **「若我按那個 114.7 報『畫面驗過了』，那句話會是真的數字、錯的歸因。」**
> 而一般形式比「區域裡不能有無關的東西」更尖銳：
> **一個很大的訊號更該做「這塊區域裡還有什麼」的檢查，不是更不該** ——
> 會動得很大的東西（眼睛、頭髮、介面、載入中的覆蓋層）本來就比要量的細微差別大。
> ⇒ 做法：**worstTile 最大的那一格，先裁原尺寸看它是什麼，再決定它算不算讀數。**

### 三、頭髮框與它自己的底

```
頭頂髮束 clip [0.40,0.16,0.65,0.32]
  底（同一臂、同一行程兩張）mean 0.00／worstTile 0.1／changed_px 0
  兩臂                      mean 0.05／**53.1**／451   ⇒ **531×**
右側髮束 clip [0.575,0.22,0.638,0.60]
  底 0.2/0；兩臂 17.0/16 ⇒ 「那一束本來就幾乎不帶光澤，差別小是預期」（**預先寫了**）
原尺寸裁圖看得出機制：fallback on 那一臂的髮上有**細的白色光澤條紋**，off 那一臂沒有
相機讀回核對（distance 300／focus [0,0,158]／ortho_width 55／pitch −5／orthographic／yaw 25）
兩張都等 settling 全就緒才拍
```

### 四、而它自己標的那一格要補，理由比它寫的更強

```
它寫：「底是**同一行程**兩張拍的，而訊號是**跨啟動**的；
       跨啟動已知的變動（臉部時鐘）落在這個矩形之外」
而這個矩形裡的東西是**頭髮** ⇒ **頭髮有動態骨** ⇒ 那也是跨啟動狀態，而且**就在矩形裡**
⇒ 「臉部時鐘在矩形外」蓋不到它 ⇒ 這個矩形的跨啟動底，正好是最不能假設的那一個
而開關是環境變數、一個行程只能一臂 ⇒ **跨啟動底不可迴避**
⇒ 要求：兩次啟動、同一臂、同一個框 ⇒ 那就是底
   ≪ 53.1 ⇒ 結案；和 53.1 同級 ⇒ 讀數作廢，換做法（冻結髮動態，或同一行程內切臂）
```

### 五、而「丟掉一張重拍」這一次是正當的 —— 分別要寫清楚

```
丟掉的那張 BEFORE 拍到「整理動畫清單」中的中間狀態
⇒ 丟棄的理由是一個**狀態讀回**（settling），和被量的那個量無關
⇒ 這和「重拍到過守門為止」的危險**不同**：那裡的守門是一個**畫面**守門（角落像素），
   它擋得住介面、擋不住忙碌中的中間狀態
⇒ **一個狀態讀回的守門不是一個畫面守門** ⇒ 照 settling 丟棄是正當的，不必標成可疑
```

### 六、KKS 點檢：那個狀態在這台機器上不存在

```
146 張 ／ 有 cat=433 resolve 的 **21** 張 ／ 開卡成功 21（失敗 0）／ **新分支發火 0 張**
⇒ 這一刀在這台機器的 KKS 卡上**一行都不會改**
⇒ 不是「驗過方向往原作靠」，是**那個狀態（卡片引用了沒裝的光澤 mod）在手上不存在**
⇒ 照規矩寫成未點檢，條件與分母都在
```
> 而它**拒絕了一個聽起來更好的說法**（「KKS 側也驗過了」）—— 那一步才是這一段的重點。

### 七、共用狀態那一段是標準做法，記下來當範例

```
改的值在 Saved/Config/WindowsEditor/GameUserSettings.ini（UKKGameRoot 每次開卡再讀）
game_instances 只列這個 checkout 的行程 ⇒ 改它只影響這棵樹（**先確認範圍**）
跑前備份、跑後還原，**sha256 逐位相同**（3E94C97B…D2EC），Root 回到原值
啟停只對自己的 pid（46676／36916／25952），slot 已 release，機器上沒有留下的 Unreal
```
⇒ 「事後偵測比靠記性避開強」的完整執行：**範圍 ＋ 備份 ＋ 逐位核對 ＋ 自己的 pid。**

## 一之一百五十九　協調者拿「我們的舊卡 vs 我們的新卡」當成保真度的證據；而比值讓那一問免費

B 線，F 樹。**打光那一條被量測退回成「未判」，而退它的是我已經裁成「主線缺陷候選、優先級最高」的那一條。**

### 一、協調者的錯：一個內部的前後比較被當成「和原作不一致」

```
我裁：「原作的預設打光不是平的 ⇒ 0.98 是一條看得見的保真度分歧 ⇒ 主線缺陷候選」
B 線量（OK_MATERIAL_BINDING_AUDIT=1，C037／C039／C040 各開一次，兩個卡版本都 260 行）：
  舊卡：KKUTS ×65、KKUTSAlpha ×25、KKUTSHair ×15 = **105 行**
  新卡：這三個配方 **0 行**，改走 ForgeOpaque ×16／AlphaMasked ×30／
        AlphaTranslucent ×31／ForgeItem ×39
來源：12-02 重轉烘進去的「ME shader 載不進就不換」那一刀，
      而**那一刀在 32 張調色參考上判對過**（髮色、內衣、絲襪都更靠近原作）
⇒ 那個 0.72 的基線**量的是一個後來判定為選錯的 shader**
⇒ 我用的是「我們的舊卡 vs 我們的新卡」，而我當成了「和原作不一致」
⇒ **原作那一側從來沒量過** ⇒ 正確狀態：未判
```
> 「**讓我們內部一致**」和「**和原作一致**」是兩個不同的目標 —— 這條我自己寫過好幾次，
> 而這一次我是用內部的 delta 宣告了一個保真度缺陷，還給了它最高優先級。

### 二、而這個形狀要立成一條

```
**一個基線若是在「後來被判定選錯的組態」上量的，它就不是基線**
⇒ 它看起來和一個正常的歷史基線一模一樣：同一支工具、同一個方法、同一張卡、
   同一個數字格式 —— 差別只在那之間有一刀改了「被量的對象是什麼」
⇒ 而那一刀本身是對的（32 張調色參考）⇒ 所以沒有任何東西會響
```
⇒ 做法：**拿一個歷史基線來比之前，先問那一側的組態有沒有被後來的某一刀改掉**；
被改掉的那個基線只能用來說「我們換了什麼」，不能用來說「我們偏離了原作」。

### 三、剩下那一問有一個免費的版本 ⇒ 光源開關先不做

```
剩下的問題：「我們的 Forge 系列幾乎不吃光方向（0.98），**原作同一批部件吃不吃**？」
B 線以為要可控光源 —— 而**比值對光源設定不敏感**（那正是我要它改用比值的原因）
⇒ 探針本來就能拍不同 yaw（KKShotCoord12 就是 4 個視角）
⇒ 原作側跑同一個 yaw 掃掠，比**整個掃掠的 max/min**
   ≈ 0.7 ⇒ 原作吃、我們不吃 ⇒ Forge 系列一條真分歧
   ≈ 0.98 ⇒ 原作也幾乎不吃 ⇒ 結案
限定：兩側光源方向不同 ⇒ **最暗的 yaw 可能不同** ⇒ 拍一圈（0/45/90/135/180），
      不要只拍 0/90/180
```
> 一般形式：**在建一個可控的儀器之前，先問「現有能力 ＋ 一個對混淆免疫的統計量」
> 是不是已經答了**。這裡那個統計量就是比值（它免除的正是要建的那個開關）。

### 四、而光源開關若要做，它的理由是另一個（要先給成本）

```
成分清單裡「光照 ✗ 已知未匹配」那一列 ⇒ 有了開關能從 ✗ 變 ✓
⇒ 那會讓 KKMakerRef1204 **能回答受光與陰影** ⇒ **解開結案條件的第二半**
⇒ 所以那是它真正的理由，而不是這一問
⇒ 要一行成本（小時級？）＋ 哪一側便宜；
   而「我們出貨的那個預設對不對」是另一個問題，不要混在一起
```

### 五、我的公式反了 —— 而改對之後有一行要問

```
我寫「0.92 ÷ 它自己的舊比值」，正確是「**舊比值 ÷ 0.92**」（B 線改對）
改對後：c05 0.99990、c08 0.99982、c11 1.00006、**c07 1.00000**
而 c07 的舊**長度**比值是 0.920145 ⇒ ÷0.92 = **1.00016**，不是 1.00000
⇒ 這個新比值量的是哪一個量？
   x 分量 ⇒ 合理（c07 的 x 本來就正好 0.920000）
            而那表示那四張**從來不是 x 上的例外**，它們是**長度**上的例外（側向分量）
   長度   ⇒ 和 0.920145 不相容，要查
```
⇒ 「一筆讀數要自帶量的是什麼」—— 而這一欄正好決定那四張該被記成什麼。

### 六、表情骨那 6 根：我說「免費」是錯的 ⇒ 不擴探針，而「≈」照樣帶一個數字

```
B 線：要先擴探針的骨骼清單 ⇒ 不是免費的（我那句「兩組原作資料都在」是錯的）
⇒ 不擴。清單那一列改寫成：
   「近似；量級由**我們這一側** on→off 的差給出（4 根骨，最大 cf_d_hand_L 約 0.19 cm），
     而參考那一側的殘留未直接量」
⇒ 「≈」有了量級就不再等於「我沒量」，而成本是零
```

### 七、(d) 判修好

```
像路徑而資料夾不存在 ⇒ 印「OK part material FAILED: folder does not exist: …」並返回，
不再靜默 found=0
反面：nope ⇒ FAILED；預先建好的 exists ⇒ found=8、216 行貼圖、104 個 PNG ⇒ 兩側都抓到
兩個 UE 目標 Succeeded；kk_reader_shots 印「cards: 0 failed / 1 tried」
⇒ 而那一行正是先前補的結束碼那一刀，現在看得見了
```

## 一之一百六十　兩個派工被退回：一個欄位名讓正確的程式看起來有缺陷，一個 no-op 的操作會給出假結案

A 線（E 樹，`0da4e1b42` 等七筆本機未推，verify85：`638 passed`／GAME 0／EDITOR 0）與
B 線（F 樹）同一輪各退掉一個我派下去的工作。**兩個都退得對。**

### 一、A 線退 srgb：我把一個**診斷欄位**當成了送給 UE 的槽旗標

```
B 線讀到的 srgb=true 來自 note_normal_map，參數名就叫 **source_srgb**，
注解寫明「srgb 同時表示 OK_NORMAL_RAW 碰不碰得到這一筆」⇒ 來源色彩空間的診斷欄
真的槽旗標在 mark_native_runtime_normal_texture（clothes_texture.rs:1034）：
  matcap 法線家族 [1, wrap, wrap, **0**, **0**] ⇒ srgb=0、mip_policy=0
⇒ **沒有一個槽說自己是 sRGB**
⇒ 我那三句裡「旗標是錯的」不成立 ⇒ 「對的理由是一個去重的巧合」也不需要
⇒ A 線**沒有照派下來的內容改那個旗標**，改的是**欄位名**（srgb= → src_srgb=），
   並掃全樹確認沒有測試或程式解析那個標籤
```
> **一行 log 的欄位名，可以讓一支正確的程式看起來有缺陷。**
> 它比印錯值、印舊值都難發現：**值是對的、程式是對的、兩筆讀數也是一致的** ——
> 不一致的只有那個名字和它的意思。
> 而我在上面**配了一個機制**（建立順序一反就兩槽都多解一次 gamma），
> **還替它製造了一個不存在的衝突**（我寫下「新讀數和舊讀數衝突 ⇒ 先寫兩者衝突、未解」，
> 而那兩筆從來沒有衝突過）。
⇒ 同族：`mip_count` 塞進 `mip_policy`、綁定表第三欄的 `-1`、`wrap=1`。

#### 而順手有一筆要寫成 ✓
```
[1, wrap, wrap, 0, 0] ⇒ srgb=0 與 mip_policy=0 兩半都在
⇒ 正是 89f4c27a1「成對改」的另一半，連「為什麼明寫 0 而不是不寫紀錄」都在注解裡
⇒ **「成對改」那條規矩在這個落點上被遵守了** —— 正面讀數，不要只記成「沒有缺陷」
```

### 二、B 線退「免費的 yaw 掃掠」：我以為現有能力在改被測的那個變數

```
我寫：「比值對光源設定不敏感 ⇒ 探針本來就能拍不同 yaw ⇒ 免費」
而 CameraLightCtrl.cs:148 的 charaLight 掛在相機上
  （transRoot.localRotation = Euler(rot[0], rot[1], 0)）
⇒ 轉相機，光跟著轉 ⇒ front/back 對光是同一個相對方向 ⇒ **那是一個 no-op 的操作**
⇒ no-op 給出 max/min ≈ 1，**和「原作不吃光方向」長得一模一樣**
⇒ 我那一趟會把「光照」那一列**關掉**，而它什麼都沒量到
```
> 我的**統計量**沒錯（比值確實對光源設定免疫），錯的是**操作**。
> 而這正是我自己那條「毒化量出沒變時，先證明開關在被跑的那條路徑上」——
> 這一次我在**派一個量**的那一側犯它，而代價是一個**假的結案**。

#### 而那一句「推」是一個成本決策的承重點
```
B 線標了：「從類名看它掛在相機上（推的，prefab 階層沒讀）」
掛在相機上   ⇒ 現有 4 視角答不了 ⇒ 寫那 20 行（固定相機、只改 charaLight.rot[1]）
不在相機上   ⇒ **現有 4 視角已經答了** ⇒ 一行都不必寫
⇒ 次序：**先讀階層（免費），再動工**
而不管答案是哪個，它還回答另一件：**我們既有那些原作側 front/back 讀數到底量到了什麼**
```
放行條件（若真掛在相機上）：兩個正控都不可省，**因為失效模式和答案長得一樣** ——
(a) 每張拍前讀回 `charaLight.rot` 確認逐張不同（分開「寫進去沒生效」）；
(b) 同趟掃一個已知會吃光方向的部件，它必須變（分開「這把尺看不到」）。

### 三、c07 那一列拆成兩列

```
c07 ⇒ x 比值正好 0.920000，**側向兩側相同**（0.13047 對 0.13047）
      段長對 x 因子不是線性 ⇒ 「舊比值÷0.92」只在側向≈0 時成立
      ⇒ c07 從來不是 x 上的例外，它是「用長度量」的產物 ⇒ **不是缺陷**
c05/c08/c11 ⇒ **側向分量本身不同**（c05 原作 0.05153 對我們 −0.00065；
                c08 0.05227 對 −0.00038）⇒ 我們這側幾乎是 0，原作不是
      ⇒ **自己一列：側向分量差**，量級 0.05 cm，在對照解析度之下 ⇒ 立案，不追
```
> 而我上一則要求「例外逐張寫出預測值」—— **那個預測錯了（1.00016 對 1.00000），
> 而它錯掉正是拆出這個結構的原因。** 預測要寫得可被否證，說的就是這個。

### 四、兩件規矩層的收穫

```
「寫好了沒接上」vs「**接上了，而這個消費者沒用它**」是兩件，而在「0 個呼叫點」上長得一樣
  （ok_session_set_expression_mask 是 86a67df07 為 OK Studio 加的，讀卡器從來沒設過
   ⇒ 第二刀不需要新 API，它需要一個**呼叫** ＋「該用哪個遮罩」的答案）
而 B 線在**跑實驗之前**抓到一個 no-op：12-02 重轉後 C037/C039/C040 的衣服不走 KKUTS
  ⇒ 在那幾張卡上毒化 t17 按構造就是 no-op ⇒ 換卡，而換卡要用
    OK_MATERIAL_BINDING_AUDIT=1 的逐卡配方清單挑（帶憑據），不要按名字猜
```

### 五、裁決與次序

```
第二刀（表情骨跟著 clip ＋ 那個場景自己的遮罩）：**延後，不動工**
  理由是優先級：4 根骨、最大約 0.19 cm ⇒ 在部件／剪影對照的解析度之下
  ⇒ 不在結案條件路徑上；而它的前置條件（讀卡器該用哪個遮罩）還沒答
第一刀（UE 一行 ＋ 今天必須 FAIL 的守門）：等 B 線拍完 12 張再落
男性卡那一刀（0da4e1b42）**判修好**：成因 ChaControl.cs:577 的 hiPoly && sex == 1，
  extract.rs 一個性別測試都沒有；兩側控制 c12 前臂 1.000000／手 (1,1,1) 逐值同原作、c01 不變；
  守門守在規則本身（pose::limb_corrections_apply_to），男性是負面控制
  分母：12 張裡只有 c12 是男性（parts.tsv 路徑 chaM_001）
  而 A 線撤回自己的「moot」（按骨名篩 ≠ 按性別篩，男性 rig 也帶那些骨名）——
  **一個推論剛好和症狀相容，所以它撐了一整輪**
  還要兩行：extract.rs 的 sex 從哪一行讀；**KKS 的 decomp 有沒有同一個閘門**
  （引的是 kk_decomp，而這條規則現在同時管兩個遊戲的卡）
A 線次序：頭髮框的跨啟動底（在它回來之前 531× 不算成立）→ 那兩行 →
  **之後不要自己發明工作，下一批就是 B 線 12 張對照找出來的分歧清單**
常設：(b) 那條 game oracle 進 A 線的驗證行（帶 OK_TEST_GAME_ROOT），
  憑據是**不印 SKIPPED** —— #[ignore] 的守門沒人跑就等於沒有
```

## 一之一百六十一　部件那一半過了：結案條件第一次短到可以列出來

B 線，F 樹 `d68709b98`（本機未推）；A 線，E 樹 `a7a137ce2`（本機未推）。

### 一、**結案條件剩下的全部五列**（2026-12-04 10:50 的狀態）

```
(i)   c12 身體從內搭與外套裡凸出來（新）
(ii)  c10／c03 腹肌＋陰毛我們沒有（新，貼圖內容）
(iii) c06／c07 整個人低約 20 px（未判，像對位）
(iv)  光照（成分清單 ✗ 未匹配 ⇒ 受光與陰影還不可比）
(v)   c12 手臂（E 樹 0da4e1b42 已修，待 F 同步驗；B 線已預先登記 1.00000／其餘不變）
```
⇒ **部件那一半過了**：正面、背面 12/12 都沒有成片缺件或多件。
⇒ 剩下的不是「哪裡還有問題」，是這五列；之後每一輪對著它走。

### 二、12/12 的做法有三件要記

```
(a) 只採信**存活** actor（actor_live=1）的「存在」主張，三個隱藏的舊 actor 不採
    ⇒ 「存在的主張不穩健、缺席的主張對混合穩健」那一條被正確套用
(b) 參考的 o_dan_f／o_dankon 是 **inactive**，而我們清單裡沒有這兩件
    ⇒ **結掉原始交辦裡「女卡被掛 o_dankon（還 random）」那一項**（至少在這 12 張上）
    —— 寫成 ✓，它是交辦清單上的一列
(c) 「cards: 0 failed / 12 tried; other FAIL lines: 0」＋結束碼 0
    ⇒ 先前補的那一刀在一份真的交付上生效了
```

### 三、c12 凸出：**先不要擴探針的骨骼清單**

```
B 線自己寫：「性別閘門改的是肢體修正；這一條是否同源未知，F 樹同步後先看它在不在」
⇒ 那個次序就是對的 ⇒ 同步 → 重拍 c12 → 再決定
⇒ 那一刀改的正是「男卡被當女卡處理」，而 c12 是 12 張裡唯一的男卡
⇒ 順序對了就可能省掉整個擴清單
```
而它的兩個變體**彼此可分**（藏身體 ⇒ 凸起消失且參考的深色內搭出現；只藏外套 ⇒ 腹部穿出內搭），
兩次 `HideParts` 都讀回生效 ⇒ 結論是「衣服對，身體幾何比參考更往前凸」，**成因未查、不指名** ✓。

#### 而它帶出一個有分母的問題（派給 A 線）
```
我們剛證明「我們在一個地方該看性別而沒看」（extract.rs 一個性別測試都沒有）
⇒ 分母：**我們還有哪些地方該看性別而沒看？**
⇒ 掃來源在身體／shape／uncensor 那條路上所有 sex 分支，逐一對我們這側兩欄（有／沒有）
⇒ 它可能是 c12 凸出的成因，也可能不是 —— 兩種結果都要寫出來
   而範圍要明寫，`.inl`／`.cs` 都要進（列白副檔名找不到時長得跟不存在一樣）
```

### 四、c06／c07 低 20 px：判別式選對了，而第一嫌疑是我們自己的 focus

```
頭頂與腳底**同樣偏** ⇒ 均勻平移 ⇒ 對位，不是縮放或幾何 ✓
而讀卡器的 focus 是**包圍盒中心**（已知會被往後飄的馬尾帶偏，縱向同理）
⇒ 讀回 12 張**兩側**的 focus／bbox：c06／c07 真的不同 ⇒ 不是缺陷
⇒ 修法是對照拍攝時**明確釘住 focus**，整組對照會更穩
⇒ 成本是一次讀回，而它可能直接結掉 (iii)
```

### 五、A 線的跨啟動底：髮光澤那一列結案

```
兩次啟動、同一臂、同一個框 ⇒ 底 mean 0.0／worst 0.1／cp 0
訊號 mean 0.05／worst 53.1／cp 451 ⇒ 531×，cp 0 對 451 ⇒ 按登記的判准**結案**
而「這只對這個取景成立」被標成**解釋不是讀數**：靜止、無動畫 ⇒ 髮動態骨收斂到同一個靜止解
⇒ 有動畫在播的取景要重新量這個框的底
共用狀態逐位元還原、slot release、只停自己的 pid；機器上那個 90404 不是它的，沒動 ✓
```

### 六、表情骨遮罩那一列：**待讀，不是待裁**

```
那個 mask 在 KK 是逐場景旗標（Studio 從 KStudio 場景檔讀）⇒ 讀卡器沒有場景檔 ⇒ **沒有授權值**
⇒ 要問的是「**來源在場景檔沒指定時用什麼**」（sceneInfo 那個 mask 的初值）—— 一次讀
而 Maker 那一側不必選：CustomScene **根本不呼叫 InitializeExpression()**
   ⇒ 無 clip 時表情骨整個不套，不是挑一個遮罩
而 **EXPRESSION_ALL = 0x3ff 是我們的預設 ⇒ 不是證據**（與「fixture 當授權值」同族）
⇒ 寫成「待讀：來源的無授權值預設」；而第二刀本身延後，這一列現在不擋任何東西
```

## 一之一百六十二　讀一行「推」翻了兩件；而同一筆讀數把「兩側光源對上」變便宜了

B 線，F 樹 `421dc4c7e`（本機未推）。

### 一、那個「推」錯了，而讀它同時翻掉兩件

```
B 線先前從類名推「charaLight 掛在相機上 ⇒ 轉相機光跟著轉 ⇒ 那個掃掠是 no-op」
讀出來（只讀，寫進 shots.tsv 的 light 行，Saved/Tests/LightHier1204/Card01.shots.tsv）：
  light_path = StudioScene/Light Chara/Directional Chara
  under_main_camera = **False**
  四個視角的 light_forward 都是 (0, -0.643, -0.766) ⇒ **逐值相同**
  探針用自己新建的相機，Studio 主相機從來不動
⇒ 光**固定在場景裡** ⇒ 那 20 行**不必寫**，而我那個「免費的 yaw 掃掠」**從作廢回到成立**
```
> **一次讀翻了兩件**：殺掉一個要寫程式的派工，同時讓一個被撤回的派工復活。
> 而最強的一句是「**四個視角 `light_forward` 逐值相同**」—— 那是讀數，不是從類名推的。

#### 三層要分開寫（否則以後讀起來像「他猜對了」）
```
我說「免費」時**沒有讀過階層** ⇒ 那一句是推，不是驗
B 線的「掛在相機上」讓它作廢 ⇒ 我照那個依據撤回 —— **當時那樣做是對的**
讀出 under_main_camera=False ⇒ 依據換成讀數 ⇒ 它成立
⇒ 而**「碰巧對」不是「驗過」**：我那句免費當時該標成推
```
那條規矩本身不變（**現有能力要先確認真的在改被測的那個變數**），
只是這一次確認的結果是「會改」；危險是真的（一個 no-op 的操作會給出一個假的結案）。

### 二、判：打光那一列**條件結案**，而讓它站得住的是正控

```
原作 c08 外套（原作側 main_opaque）背/正 0.981、c12 外套 0.976
正控（同一組、同一量法、換成 KKUTS 身體的大腿）c01..c05 = **0.850～0.889**
⇒ 這把尺在**同一個俯角**上看得到反應
⇒ 所以「只有一個俯角（約 40°）」那個條件**從一個缺口變成不綁**：
   那個俯角上尺是靈敏的 ⇒ 「沒反應」是關於**這些材質**的讀數，不是佈置的限制
```
而它**作廢了自己第一組**（胸口中央在 c08 背面其實是頭髮）—— 自己抓到、自己作廢，
沒有拿它去報一個數字。

#### 一個命名要改，否則會變成一條假事實
```
「原作的 Forge 衣服也幾乎不吃光方向」⇒ **原作沒有 Forge**，Forge 是我們的實作
⇒ 寫成「原作那一側**對應的材質（main_opaque）**幾乎不吃光方向」
⇒ 不改的話，下一個人會讀成「原作用 Forge」
```

### 三、而同一筆讀數把「兩側光源對上」變便宜了

```
成分清單「光照 ✗」是 ✗ 的理由就是「兩側光源沒有對上」
而現在原作那一盞是一個**完整的規格**：方向光、方向 (0,-0.643,-0.766)、固定在場景裡
⇒ 對上它需要的數字**有一半已經在手上**
⇒ 下一步：把那個 light 行**讀全**（同一個儀器，免費）——
   強度、顏色、ambient、有沒有第二盞、shadow 開不開
   ＋ 回報一行「讀卡器那一側能不能被設成這一組」
   能 ⇒ 那一列 ✗ 變 ✓ ⇒ **結案條件的第二半解開**
   不能 ⇒ 那才是要寫程式的地方，範圍是「設一盞方向光」
```
⇒ 比先前裁的那 20 行划算，**而且不必改探針**。

### 四、它自己標的兩件都收，而其中一件的理由要改

```
「光照 ✗ 仍是 ✗」✓ —— 沒有讓一個相關的答案去關掉一個無關的列
我們這側 kk_reader_shots back 的 0.995 不當讀數 ✓
  而**這一問值得做一次，理由不是這個結論**：
  我們那個 0.98 來自讀卡器**轉光、固定相機**的掃掠 ⇒ 有效 ⇒ 結論站得住
  要查的是 back 視角（**轉相機**）光跟不跟著轉
  ⇒ 理由是**它影響以後每一張 back 視角的讀數**
```

### 五、C039 那個缺口寫成有界殘餘

```
量過：KK 卡 c08／c12 的外套，一個俯角，帶正控
沒量：C039 那幾件（KKS 卡，要 KKS 探針）
要踩到它需要：KKS 的對應材質在原作上**會**吃光方向，而 KK 的不會
⇒ 一列殘餘風險，不跑 KKS 探針
```

### 六、結案清單（(iv) 拆成兩半）

```
(i)    c12 身體從衣服裡凸出來
(ii)   c10／c03 腹肌＋陰毛（貼圖內容）
(iii)  c06／c07 低 20 px（未判，focus 讀回可能結掉）
(iv-a) 「Forge 吃不吃光方向」⇒ **條件結案，不是分歧** ✓
(iv-b) 「兩側光源對上」⇒ 仍 ✗，而第三節讓它變便宜了
(v)    c12 手臂（待 F 同步驗）
```

## 一之一百六十三　(iii) 不是對位，是讀卡器貼地；而「兩側都不改」靠一筆讀數當許可證

B 線，F 樹 `c7d2f8a9d`（本機未推）。

### 一、成因

```
讀卡器把人**貼地**（KKPreviewActor.cpp:8128-8129 的注解：
  「SetupStudioView moves the actor to put its feet on the floor」），原作 Studio 不貼地
我們的 cf_j_foot_L 12 張都在離地 0.7～2.8 cm；原作 −0.21～10.60 cm（c06 10.60、c07 9.47）
骨骼高度差換成 cm **對得上**像素平移：c06 −9.04 對 49 px×0.185 = 9.05、c01 +1.95 對 1.95
髖骨同步 ⇒ 整個人一起移
外框 12/12 兩側高、寬逐像素相同（≤2 px）⇒ **只有平移**
```

### 二、它殺掉我那個第一嫌疑的方式是對的

```
我猜：focus 是包圍盒中心（已知會被髮型帶偏）
它沒有只說「不是 focus」，它說了**為什麼**：
  kk_reader_shots 的 focus 是從原作探針的視角中心**換算後釘住**的
  ⇒ 同一個世界點在兩側落在同一個像素 ⇒ 平移就等於世界高度差
```
⇒ 一句「不是」只關掉一個嫌疑；一句「為什麼」把嫌疑換成一個機制。

### 三、而 c07 那一行要回去對它自己的表

```
第 1 節：c07 +66 px ⇒ 66 × 0.185 = **12.2 cm**
第 3 節：「骨差 −8.78，像素只有 **5.9**」
⇒ 12.2、5.9、8.78 三個互不相等，而 5.9 也不是 66 px 的換算
⇒ 先確認是不是一次換算或抄錄的失誤，再談它是不是真的異常值
```
> **一個抄錯的異常值和一個真的異常值長得一模一樣** ——
> 而真的那個會讓人去找一個不存在的第三個機制。其餘 11 張都對得上。

### 四、裁決：兩側都不改，對照把平移正規化掉

```
做法：按人物外框**下緣**對齊
許可證：「高、寬逐像素相同」⇒ 平移**不帶被測物的資訊** ⇒ 對齊下緣無損
而許可證要變成**斷言**：對齊之前先斷言高度相等（≤2 px）
  ⇒ 高度不等就不要對齊，直接報（否則對齊下緣會把一個真的縱向差藏起來）
不改讀卡器：貼地是**產品選擇**（讀卡器不是 Studio；人物浮空 10 cm 看起來就是壞的）
  ⇒ 改它會讓我們和「使用者看到的樣子」不一樣
  ⇒ 和 Maker／Studio 那一次同一條：**搬對照，不要改產品**
不改探針：對齊下緣免費、無損 ⇒ 不必為它寫程式
帳上寫成：**非缺陷（兩側各自合理）＋ 對照已正規化（帶高度斷言）**
```

### 五、一般形式

```
**一個均勻平移可以來自儀器，也可以來自被測物真的在別的位置 —— 兩者長得一模一樣**
⇒ 兩個判別式都免費：
   (a) 儀器的映射釘住了嗎（focus 是換算後釘住的 ⇒ 不是儀器）
   (b) 外框的高、寬相不相等（逐像素相同 ⇒ 不是幾何）
⇒ 剩下的只能是位置
```

### 六、結案清單剩四列

```
(i)    c12 身體從衣服裡凸出來
(ii)   c10／c03 腹肌＋陰毛（貼圖內容，已發 A 線、不猜層）
(iv-b) 兩側光源對上（仍 ✗，現在是最大的一列）
(v)    c12 手臂（待 F 同步驗）
(iii)  ✓ 結掉（非缺陷，對照正規化）
(iv-a) ✓ 條件結案
```

## 一之一百六十四　光源讀全了：(iv-b) 剩兩格，而那兩格可能「按構造不是成分」；而 c07 那個落差是我套錯了比例

B 線，F 樹 `983ce2434`（光源）／`dd011b8f0`（c07）本機未推。

### 一、原作那一盞光的完整規格（探針新增 `lights.tsv`，只讀）

```
場景裡**只有一盞**：StudioScene/Light Chara/Directional Chara
Directional、白色、強度 1、forward (0,-0.643,-0.766)（正前上方 40°）
shadow Soft、強度 0.8、culling_mask 1024（第 10 層）
沒有補光、沒有背光；sceneInfo.charaLight rot 0,0
ambient：Skybox 模式、ambientIntensity 1.5；備用色 sky/equator/ground；reflection 0.7、無霧
```

### 二、讀卡器能不能被設成這一組

```
「原作預設」是 yaw 0、俯角 40、強度 1（OKGalleryLightingControls.cpp:40-47）⇒ **數字相同**
而讀卡器的光**跟著相機轉**：UpdateCameraKeyLight 用 StudioCam 的 forward/up，
注解寫「The maker's directional light is a child of the camera」（KKPreviewActor.cpp:12099-12118）
⇒ full／head／torso 在預設下已與原作同方向；**back 視角不同**
⇒ **先前 back 視角的 0.995 確實是 no-op**（我只給過理由、沒有讀數，現在有了）
   而它的影響面是以後每一張 back 視角
⇒ 對上的辦法：拍 back 時 LightingYawSlider=180，現成控制項，不必寫程式
```
#### 裁決：不要改讀卡器的光
```
它跟著相機轉**和它自己的 Maker 語義自洽**（clip_scene 第一行就回 Maker）⇒ 產品選擇
⇒ back 用設定對上，那是**對照的設定** ⇒ **搬對照，不要改產品**（第三次：手臂場景語義、貼地、光）
```
#### 而那個修法本身要有讀回的正控
```
yaw 是相對相機算的 ⇒ 「設定值是 180」**不等於**「世界方向對了」
⇒ 設了之後讀回**世界空間**的 light forward，四個視角各一筆，和 (0,-0.643,-0.766) 比
⇒ **修一個 no-op 的辦法不能用那個設定的值來驗**，否則同一個失效模式只是往下搬一層
```

### 三、環境光與陰影：先問它們**是不是對照的成分**（兩個都是免費的讀）

```
(α) ambient：原作的角色 shader 吃不吃 Unity 的 ambient（UNITY_LIGHTMODEL_AMBIENT／SH probe）
    不吃 ⇒ Skybox 1.5 對角色像素沒有貢獻 ⇒ 那一格**按構造不是成分**
    而我們拿掉 ambient 控制的理由（toon 用 _ambientshadowG 的 alpha，rgb 到不了像素，
    OKGalleryLightingControls.cpp:34-36）是**我們這側**的讀數 ⇒ prior 不是證據
(β) shadow：參考圖上有沒有投射陰影（下巴下、鼻側、手臂壓在軀干上）—— 現成裁圖就能看
    ＋ 角色的 layer 是不是 culling_mask 1024 的第 10 層
      （不是 ⇒ 那盞光連角色都不照，整個讀數要重新解釋）
⇒ 兩個都「不是成分」⇒ (iv-b) 只剩方向與強度 ⇒ ✓
**而「不是成分」和「對上了」是兩種不同的結案，帳上要寫清是哪一種。**
```

### 四、儀器要補的是**解析後的世界方向**，不是預設名稱

```
讀卡器每一張記下解析後的世界空間光方向（＋ambient／shadow 設定）
⇒ 因為**預設名稱不決定方向**（它跟著相機）
   ⇒ 「Preset=default Yaw=0」正是那種「看起來像資料、而不是真正重要的量」的欄位
而 MakerCmp1204 那一趟的光源狀態是**推定**的（和後兩趟同視角 mean 0.03／cp 0，
ini 收在 default/0）⇒ 標成推定、附證據 ✓
```

### 五、c07：**我套錯了比例**，而那個落差來自兩趟不配對的讀數

```
我寫「66 × 0.185 = 12.2 cm」⇒ **0.185 是 c06 的因子**
c07 是 Q 版（full size 0.4488 ⇒ 每像素 0.0898 cm）⇒ 66 × 0.0898 = **5.93** ✓
圖內三個地標：頭頂 +65、手臂 +68、鞋子 +70 px ⇒ 同一個平移，約 5.9～6.3 cm
而 8.78 的骨差取自**另一趟**（ArmBonesOurs1204 16:52），那張圖是 18:31
⇒ **兩個數不是配對的讀數** ⇒ 這一行不構成第三個機制
```
> 我把一個**逐卡的常數當成全域的**，然後拿它去指控一份表自相矛盾 ——
> 同一天我才寫下「一個錯的儀器因子，影響面大於發現它的那一趟」。
帳分三層：**我的 12.2 錯／它的 5.9 對／「8.78 與 5.9 不配對」是它查出來的**。
而難度多一層：**其餘 11 張跨趟對得上**
⇒ **一個通常安全的配對，會讓那個不安全的個案看起來像一個現象**
⇒ 那張表每一列要帶**那一趟的時間戳**。

### 六、而它順手撿到的那個「推」是**產品層**的候選，比 c07 這一行重要

```
推：c07 最低的顶点是髮梢（圖上髮梢在鞋子下方約 36 px），髮物理每趟停的位置不同
⇒ 貼地高度隨髮物理每趟變 ⇒ **同一張卡兩次開，人在畫面裡的高度不同**
⇒ 影響任何髮長過腳的卡
先讀再測：SetupStudioView 的貼地用**骨骼**還是**網格 bounds**？
  骨骼 ⇒ 髮梢不可能影響 ⇒ 推當場死
  bounds ⇒ 同一張卡在讀卡器裡**開兩次、比外框下緣**（免費，不需要原作側）
而它不影響 (iii) 的裁決（按下緣對齊本來就吸收它，高度斷言照舊）
```

### 七、o_dankon 那一列的分母

```
「只有 c12 有逐件清單當證據，其餘 11 張是看圖判的」⇒ **那一句就是分母**
⇒ 它讓那個 ✓ 以後不會被讀成「12 張都逐件對過」
```

## 一之一百六十五　(iv-b) 關不掉，而它拆成三格：環境光按家族分流，而 KKUTS 的投射陰影我們缺

B 線，F 樹 `00fc7ef6c`／`ca81593c4`（本機未推）。

### 一、承重的那一句：它那兩個發現**互為活性證明**（它沒有寫出來）

```
報：16 個 Forge*Bindings **沒有** unity_SH*、沒有 glstate_lightmodel_ambient
   而 KKUTS **有** unity_SHAr..SHC（KKUTSBindings.inl:131-137）
⇒ 後面那一筆就是前面那一筆的**活性證明**：這份抽取記得下 SH uniform
⇒ 所以 Forge 表裡的「沒有」是**量到的沒有**
⇒ 少了它，「原作不吃 ambient」和「**我們不記錄 ambient**」長得一模一樣
```
> 而這份 `.inl` 正是咬過我們一次的那一份（`:146-172` 第三欄的 `-1` 是「借別的槽的 sampler」
> 而不是「沒綁」）⇒ 在這個檔案上報一個「沒有」，活性證明是必需。
⇒ 帳上明寫：「**分母／活性**：同一份表在 KKUTS 上記到了 SH ⇒ Forge 的 0 筆有效」。

### 二、(α) 環境光按 shader 家族分流

```
原作 main_* 部件：只讀 _LightColor0、_WorldSpaceLightPos0、材質屬性 _ambientshadowG
  ⇒ 環境光**按構造不是成分**（唯一例外 ForgeMDK）
原作 KKUTS 部件：讀 unity_SHAr..SHC ⇒ **是成分**，等價性未量
```
#### 三行要補（各自是一個分母）
```
(a) ForgeMDK：12 張卡的部件裡有沒有用到？沒有 ⇒ 對這組對照 moot
(b) 35/37、47/49 ⇒ 每張有 **2 個 renderer 不在第 10 層**，那盞光照不到它們 ⇒ 是哪兩個？
    可見的身體／衣服 ⇒ 原作那裡不受光而我們在照它 ⇒ 一條分歧；輔助物 ⇒ moot
    （「全部」旁邊要帶分母 —— 而它的分母已經說了不是全部）
(c) 讀的是 **KKS 安裝**那一份表（它自己標的），KK 那份沒讀
    ⇒ 有界殘餘：要踩到它需要「KK 的 Forge 讀 SH 而 KKS 的不讀」；只影響 main_* 那一半
```

### 三、(β) 陰影：兩句分得乾淨，而第二句是方法論亮點

```
探針新增 --shadow-ab：同一帧把那盞光的陰影關掉，重拍 head/torso
layer：角色在第 10 層（c01 35/37、c08 47/49 個 renderer）⇒ culling_mask 1024 照得到
c01（KKUTS）：head mean 0.23／worst 55.8，位置在脖子；原尺寸裁圖是**下巴投在脖子上的灰帶**，
             關陰影就消失 ⇒ **是成分**
c08（main_*）：0.01／4.5 看不到投影，**而 ForgeOpaqueBindings.inl:99 有 _ShadowMapTexture**
             ⇒ 只能說「這個取景裡沒有可見投影」，**不能說「按構造不收」**
```
> 那正是「**量不出來不等於排除**」，而它是在**對自己有利**的方向上拒絕了那個強結論。

### 四、新缺陷：立案正確，而第一問是一次**讀**，不是一個功能

```
它寫：「移植的 KKUTS 綁定表裡沒有 _ShadowMapTexture；我們是用別的路徑做陰影還是根本沒做，未查」
而我們**有**一個 toon shadow 機制（README：「如有 toon shadow capture，更新雙 render target
與材質讀取目標」，在 AKKPreviewActor::Tick 裡）
⇒ 第一問不是「要不要加投射陰影」，是：
   **那個 capture 在 c01 上開著嗎？它畫出來的是什麼？**
   開著而畫不出下巴投影 ⇒ 組態／機制不匹配（小）
   根本沒開 ⇒ 更小
   開著而畫的是另一種陰影（只有接觸影）⇒ 才是功能缺口（大）
⇒ **沒有這一讀，下一個人會去做一個我們已經有的東西。**
範圍：12 張參考的身體裡 KKUTS 9（c01-05、c09-12）、KKUTSitem 1（c06）、main_skin 2（c07、c08）
⇒ **10/12** ⇒ 這一列現在是清單上最大的一列
```

### 五、§5 的影響面對過，結論可引用

```
已記錄的明暗／顏色主張都來自正面（c10 腹肌、陰毛 = torso；眼部遮蓋 = head/full；c12 凸出 = torso）
背／正比值只用原作側的 back；部件與剪影與光無關 ⇒ **不用重拍**
```
而文檔被擠位、`ca81593c4` 搬回原位 —— 自己發現、自己修、寫出來了。

### 六、結案清單：一列變四列，而那是**進展**

```
(i)     c12 身體從衣服裡凸出來
(ii)    c10／c03 腹肌＋陰毛（貼圖內容，A 線在查是哪一層）
(iv-b1) main_* 的 ambient ⇒ **不是成分** ✓（帶第二節 (c) 的 KK 殘餘）
(iv-b2) KKUTS 的 ambient ⇒ 是成分，等價性未量
(iv-b3) **KKUTS 的投射陰影 ⇒ 我們缺**（新，10/12 身體）← 現在最大
(v)     c12 手臂（待同步驗）
(iii) ✓ 貼地　(iv-a) ✓ Forge 吃不吃光方向
```
⇒ 原本「光照 ✗」是一格說不清的東西；現在是三格，**每一格都可判**。
而兩種結案（「不是成分」與「對上了」）已分開寫。

## 一之一百六十六　分開 limb 與表情骨的旋鈕：一個純函數的守門不守接線，而那條掃描要自帶分母

A 線，E 樹 `aef2ecd17`（本機未推）。verify86：`STEP1/2/3_EXIT=0`、`test result: ok. 640 passed; 0 failed; 567 ignored`、`GAME_EXIT=0`、`EDITOR_EXIT=0`（標頭改了所以兩個 UE 目標都實際建過）。
**次序註記：這一刀我上兩則都裁了「延後、不動工」，訊息交錯；成本已沉沒、東西做得好 ⇒ 不回退，
但那個判斷不變（下一輪回到性別分母與 c10 的層）。**

### 一、它分開的是什麼

```
set_anim_scene_mode(1) 是**一個旋鈕管兩件**：肢體修正，以及表情骨存不存在
（InitializeExpression 只有 Studio 的 factory 會呼叫）
⇒ 為了「選動作不要改比例」去釘它，會順手讓表情骨對每一個 Studio clip 永遠不套
⇒ **第二個沒有人要求的行為改動，而它的症狀（Studio 動作的臉不對）不會有人連回「釘手臂」這一刀**
落法：OkSession::limb_scene_mode（0 = 不釘；1..=4 同一套編號）**只**決定肢體修正；
      解析規則是純函數 anim::limb_scene_of(limb, anim) ⇒ 那張表不必裝遊戲就守得住
      C ABI 多一個具名入口 set_limb_scene_mode，宣告附在 OkRustBindings **尾端**
      ⇒ 標頭在 Tools/ok-extract/include/ok_extract.h（A 線範圍），讀卡器只改「呼叫哪一個」、struct 不動
      預設 0 ⇒ 不設它就與改前**逐位相同**
順手：gpu_rig/export.rs 與 video_motion 兩處各自拿 anim_scene_mode 問肢體修正
      ⇒ 改成走同一個 limb_corrections()（同一個問題不要有兩個地方作答）
```

### 二、(e) 的存在理由是「守門守在規則本身」的**另一面**，而它自己想到了

```
它寫：「(c)(d) 守的都是純函數 ⇒ 改任何一個呼叫點都不會讓它們紅」
⇒ **一個純函數的守門不守接線** —— 而這一刀的風險正好在接線上
⇒ 所以 (e) 不是補充，它是這一刀**唯一**守得住那個風險的東西
(e)：掃 src/，沒有一個 clip_expression_bone_mode( 的呼叫可以帶 limb_scene
     **自帶分母 calls >= 8** —— 一個找不到東西的掃描和一個樣式失效的掃描長得一樣
     反面臂一：把一個表情骨呼叫點接到 limb_scene_of ⇒ FAILED 並印出那一行
     反面臂二：把樣式改成不會命中的字串 ⇒ FAILED「the scan found only 1 ...
               its silence means nothing」⇒ **證明那個分母本身有牙**
```
而它把 (c)(d) 的範圍講清楚（「證明的是解析規則與安裝的場景表，**不是接線**」）—— 那一句本身是守門。

### 三、(d) 的 skip 條件鍵在**檔案**而不是目錄

```
KK 有 abdata/action 而**沒有** abdata/studio_k
⇒ 按目錄判 ⇒ 它會在 KK 上**跑起來**，然後為一個和這個開關**無關**的理由紅掉
⇒ **一個為錯理由紅的測試，和一個為錯理由綠的一樣壞：它一樣毀掉那個訊號**
   （綠的讓人放心；紅的讓人去關掉它 —— 而關掉它的人會有一個聽得通的理由）
(d) 本身：兩個 clip 真的在不同場景，釘住肢體之後肢體修正相同而表情骨仍分得開；
同一條裡的**負控**是一旋鈕版本（肢體一樣對，而表情骨兩個 clip 都掉了）
跑過 OK_TEST_GAME_ROOT ⇒ ok. 1 passed、**不印 SKIPPED**
```

### 四、而 (e) 有一個**對稱的洞**（協調者補的）

```
(e) 守：表情骨不可以吃 limb_scene
反方向沒守：有人把 limb_corrections() 的呼叫點改回傳 anim_scene_mode
⇒ (c) 照樣綠（純函數測試不看呼叫點傳什麼）；(d) 也可能綠（若那個呼叫點不在 oracle 的路上）
⇒ **那正是這一刀要修掉的東西本身，而它沒有守門**
⇒ 要求：(e) 加一條「limb_corrections()／limb_scene_of( 的呼叫點必須傳 limb_scene_mode」，
   帶自己的分母與兩個反面臂
```

### 五、一之一放行，而它是一個**刻意偏離 KK 的產品決定**

```
KK 裡選 Studio 動作**真的會**改比例（Studio 不套 maker 的手臂修正）⇒ 跟著 clip 才是「照原作」
而讀卡器裡使用者看到的是同一個角色的前臂變短 8% ⇒ 作者性質（身體比例）要釘住
⇒ 這一刀是**為了讀卡器而偏離 KK 的逐場景語義**，不是在修一個不忠實
⇒ 提交訊息與注解要寫明，否則下一個人會把它「修」回跟著 clip 走，
   **而他會有一個聽得通的理由（「原作就是這樣」）**
不影響 12 張對照（clip="" ⇒ Maker ⇒ 兩側都有修正）
落地搭 B 線那一趟的建置（儀器補欄、yaw 讀回）⇒ 一次建置、一個 slot
```

### 六、遮罩那一列仍是「待讀」

```
mask 在 KK 是逐場景旗標 ⇒ 讀卡器沒有場景檔 ⇒ **沒有授權值**
⇒ 要讀「來源在場景檔沒指定時用什麼」（sceneInfo 那個 mask 的初值）—— 一次讀，不是一次裁決
而 EXPRESSION_ALL = 0x3ff 是**我們的**預設 ⇒ 不是證據
一之二等這一列
```

## 一之一百六十七　(v) ✓；而「先讀我們是不是已經有一個」把一個功能缺口換成了兩行組態

B 線，F 樹 `d0dcfe24e`（合併）／`174bce9fb`（讀數），本機未推。

### 一、它給了那個比對自己的活性證明（我沒要求）

```
「c01..c11 同步前後**逐位相同**；**c12 那一欄變了，所以兩欄確實讀的是兩份檔案**」
⇒ 若那兩欄不小心指向同一個檔，「c01..c11 逐位相同」會長得一模一樣
⇒ 而 c12 變了就排除了它
```
讀數對上預先登記：前臂 0.919999947 → **0.999999925**、手 0.919963 → **0.999999** ⇒ **(v) ✓**。

### 二、同步的兩個數字是好的合併憑據

```
11034 行 ＝ 我方＋E−祖先 ⇒ 一個算術守門，證明沒有東西被丟掉
測試數 635 → 638 ⇒ **增量本身就是「帶進來了什麼」的證據**
唯一衝突塊（ERROR_LOG）兩邊都留；ok-extract 五檔只有 E 改過 ⇒ 原樣並入
KK_CARD_COMPAT_PLAN 原樣並入未編輯（那個檔只有協調者寫）
cargo check 兩種 feature 0／0、test 638 passed、release 0、editor 與 game 都 Succeeded
而 aef2ecd17 在這次抓取之後 ⇒ 要再同步一次
```

### 三、(i) 同步後還在 ⇒ 獨立成立，而次序是對的

```
三聯圖（原作／同步前／同步後）⇒ 和性別閘門不是同一個成因；成因未查（觀察不配機制）
⇒ 先同步再判，正是為了不要在一個會被另一刀改掉的狀態上查成因
```

### 四、三行的狀態

```
(a) ForgeMDK 0/264 個啟用中的材質槽 ⇒ 不相干
    **而那 9 個沒讀的槽（xukmi 7、Standard 2）要一句**：在可見的身體／衣服上，
    還是配件／輔助物？在可見部件上 ⇒ 那些部件的 ambient 可能是成分 ⇒ 一列殘餘
(b) o_shadowcaster 第 11 層、o_Mask(Clone) 第 0 層未啟用 ⇒ 輔助物
    **而要一句：o_body_a 本身在第 10 層嗎？** 那盞光 culling_mask = 1024（只有第 10 層）
    ⇒ 不在那一層的 renderer 不會從它投影 ⇒ 若投影 proxy 被排除，原作那條下巴影是
       **身體網格自己**投的 ⇒ 這一句會改我們這一刀的形狀（要讓誰投）
(c) 只讀 KKS 那一份表 ⇒ 有界殘餘、不跑
```

### 五、陰影：成因是**組態**，而那正是「先讀我們是不是已經有一個」的回報

```
配方有注入衰減（PrepareRuntimeSharedMaterial.cpp:119-123）、深度圖每一帧都在拍
（日誌「OK toon shadow casters=21」）⇒ **功能在**
而強度是 bCharacterDisplayShadows ? ToonShadowStrength : 0（KKPreviewActor.cpp:12416），
ToonShadowStrength 預設 0（KKPreviewActor.h:1041），全樹只有 OKSceneActor.cpp:2978 設它
⇒ 讀卡器永遠 0 ⇒ **深度圖白拍**；原作是 Soft 0.8
```
⇒ 一個 10/12 的分歧，修法是兩行組態 —— **若當時去「加投射陰影」，那是做一個我們已經有的東西。**

#### 放行，而條件四件
```
(甲) 那個閘門有**兩個合項** ⇒ **bCharacterDisplayShadows 在讀卡器裡是 true 嗎？**
     是 false ⇒ 設強度一行都不會生效，而「設了沒反應」會被讀成「深度圖有問題」
     （今天才踩過 hiPoly && sex == 1 只移植一半）
(乙) 強度用 **0.8，因為那是讀到的，不是選的** ⇒ 出現瑕疵就**報那個瑕疵**，
     不要調那個數字去藏它（調低去讓畫面好看，就是替守門找一個聽得通的理由）
     ⇒ 瑕疵是一筆關於我們深度圖品質的讀數，另立一列
(丙) 要一個 **cvar**：讓 sweep 能 A/B 不必重建、讓歸屬乾淨（同一次建置裡還有釘場景那一行）
(丁) 守門三條：① c01 下巴投影出現且位置對上原作 sheets/c01.shadowab.png
     ② **12 張原尺寸掃一遍找瑕疵**（開一條從未開過的路，風險在別的卡上：
        長髮、瀏海、睫毛、眼白、深色衣服的自我陰影）
     ③ 關掉 cvar ⇒ 回到今天的畫面（逐位或噪聲底內）⇒ 證明這一刀的範圍
```
#### 一件要寫進注解
```
那條陰影的方向**繼承 key light 的相機親子關係** ⇒ 跟著相機轉，而原作的光是世界固定的
⇒ 對照時 back 視角要用同一個 yaw=180 處理 ⇒ 兩件事同一個根，寫在一起
```

### 六、結案清單

```
(i)     c12 凸出（獨立、未查）← 同步後確認它不是性別閘門
(ii)    c10／c03 貼圖（A 線）
(iv-b2) KKUTS 的 ambient 等價性未量
(iv-b3) KKUTS 的投射陰影：成因讀到（組態），已放行，四件條件
(v)     ✓
```

## 一之一百六十八　性別分支的分母：三條新的缺；而卡片自己的資料推翻了 c10 那一列的歸因

A 線，E 樹 `aef2ecd17`／`544c9d5ee`／`a7a137ce2`（本機未推）。
verify87：六個 EXIT 都 0、`ok. 640 passed; 0 failed; 567 ignored`。
**旋鈕那一刀在協調者裁「不要做」之前就落了（訊息交錯）⇒ 不 revert**（預設 0 ⇒ 逐位相同、
純新增一個入口、三條守門各自反面測試過）；而那個裁決仍然成立：**讀卡器那側的第二刀不做。**

### 一、`sex` 從哪裡讀，而那一列的措辭要改

```
card.rs:2630  info.sex ← 卡片 msgpack 的 Parameter（ChaFileParameter.sex）
card.rs:2505  缺 key 時預設 **1（女）**，注解「Viewer targets female cards」
extract.rs:167-169 取 (sex, type_bone, nip_rate)；:322 pose::limb_corrections_apply_to(...)
```
⇒ 協調者改的措辭：**KK 寫出來的卡一定有這個欄位 ⇒ 來源沒有「欄位缺席」這個狀態**
⇒ 沒有可對照的答案 ⇒ **那是我們的選擇，不是我們和原作的分歧**。
寫成「分歧」會讓下一個人去「修」它，而沒有東西可以對照著修。

### 二、KKS 有同一個閘門，而它做了四件沒被要求的

```
KKS ChaControl.cs:536 if (base.hiPoly && 1 == base.sex)、:538-540 0.92f/0.9f/0.9f
KK  ChaControl.cs:577 if (base.hiPoly && base.sex == 1)
(a) 分母：兩棵 decomp 各 **3 份** ChaControl.cs（主程式／CharaStudio／VR），**三份都一樣**
(b) 掃描範圍帶檔數（KKS 19,395／KK 17,359）、寫入點 44／39 ⇒ 範圍是量到的
(c) 主程式六個 host 逐一分類；**MainCGChara:90-91 與 CharaScreenshot:33-34 沒有對應的列**
    ⇒ 記成「掃到、不可達」（都不是我們會映射的 clip 來源）
    而 Manager/Character.cs:289 只設 hand=true ⇒ **arm 從未被設 ⇒ 預設 false**
(d) **AdultOrEsthetic 的 esthetic 那一半在 KK 上不可達**（KK 根本沒有 EstheticProc）
    ⇒ 一列管兩個遊戲 —— 不寫這一句，下一個人會以為那一列在 KK 上也有來源
```

### 三、性別分支的分母：三條新的一列

掃描範圍：KK 主程式 `ChaControl.cs`，以 sex 分支的行 **81 筆**；身體／shape／貼圖那一路 **23 筆**。
```
① :5184-5186／:5235-5237 男卡 shapeValueBody[0] 被**寫死** exType!=0?1:0.6（不管卡片值）
   ⇒ 我們照卡片值套 ⇒ **缺**
② :8676-8700 cat 105(co_top)／107(co_bra) 按列的 **Sex 欄**退回 default
   （男卡遇 Sex==3、女卡遇 Sex==2 就不用那一列）⇒ 我們全樹 **0 筆 KeyType::Sex** ⇒ **缺**
③ 7 個 sex==0 && exType==1 早退（陰毛／陰毛色／身體細節／臉型）⇒ 我們只有 1 個
   （material_editor.rs:346 髮光澤，11-30 移植）⇒ **6 個缺**（全樹用到 ex_type 只有 4 處）
已有：:4669／:8837 body color mask、draw 材質按性別選名（extract.rs:524／:674）
未查：:1219-1221 的 VisibleBody／visibleSimple；:654 女卡＋headId 200/201 的舌頭修正
潛伏不可達：:5189 的 !hiPoly && sex!=0 值重映射
```
#### 而 ② 對「c12 凸出」那個候選，B 線已經有一筆可能殺掉它的讀數（協調者接的）
```
若那個 Sex 欄過濾命中 ⇒ 原作會退回 **default 的上衣** ⇒ 兩側的上衣是**不同的部件**
而 B 線量到 c12 逐件對過、部件逐一相同 ⇒ 原作沒有退回 ⇒ 那個 Sex 欄不是 3 ⇒ **候選死**
⇒ 依賴一件事：**parts.tsv 記的是解析後的部件 id／名字，還是只記槽位**（已去問 B 線）
⇒ 而那一列本身留著：0 筆 KeyType::Sex 是一條真的缺，只是不是這個症狀的成因
```
#### `ShapeBodyInfoMale` 記成 ✓ —— 「名字是線索」的正面版
```
檔案存在（56 行）⇒ 看起來我們該按性別換 shape 類別
而 ChaControl.cs:3351 **無條件** new ShapeBodyInfoFemale()（KKS :3270 同樣）
⇒ ShapeBodyInfoMale 從來沒被 new 過 ⇒ 我們一律用女版**是忠實的**
⇒ 候選死，而且記下來，所以下一個人看到那個檔名不會再開一次
```

### 四、陰毛與腹肌各在哪一層（從來源讀出來的）

```
陰毛：ChangeSettingUnderhair（:4840-4852）→ cat mt_underhair(424) → **_overtex2**
      顏色 :4855-4867 → _overcolor2 = body.underhairColor（**無 id 條件**）
      ⇒ 不是 ME、不是 overlay、不是烘進 _MainTex
腹肌：ChangeSettingBodyDetail（:4881-4894）→ cat mt_body_detail(420) 的兩張：
      **_NormalMapDetail ＋ _LineMask**；強度 :4897-4905 _DetailNormalMapScale = body.detailPower
      ⇒ 受光與法線路徑都會影響它
```
#### 儀器修正當場翻掉另一條線的一個歸因
```
extract.rs:982 原本只印位元數 ⇒ 「卡片沒要」和「要了而查不到」都印 underhair=0
⇒ **那個問題在那一行上根本不可問**；加上 id（544c9d5ee）之後 12 張分母完整：
  查到 6（c03 c06 c07 c08 c11 c12）／要了查不到 4（c01 c02 c04 c05）／**沒要 2（c09、c10）**
⇒ **c10 的 underhairId = 0** ⇒ 原作那一層也是 null
⇒ B 線「原作有陰毛」那一列的歸因必須換地方（觀察成立，而「來自陰毛層」被否證）
```
#### 而腹肌那一半和 ME 覆寫是**同一個問題**（協調者推的一步）
```
腹肌 = _NormalMapDetail ＋ _LineMask ＋ _DetailNormalMapScale(=detailPower)
而同一則量到 **c10 的 ME 覆寫了 body 的 detailmask 181,618／linemask 364,478／
normalmap 12,779,916**
⇒ 原作畫腹肌用的那三張，正好就是 c10 的 ME 覆寫的那三張
⇒ 第一嫌疑是「我們有沒有套那三個覆寫、_DetailNormalMapScale 是多少」
⇒ **而它和同日的陰影是同一個形狀**：深度圖每一帧都在拍，被 ToonShadowStrength 預設 0 丟掉
   ⇒ **一個沒套上的強度，和一張沒有的貼圖，在畫面上長得一模一樣**
⇒ 次序：先量 detailPower 與那三個覆寫，倒 _overtex2 的小工具之後再說
```
#### 「我們加了一個來源沒有的條件」那一列
```
extract.rs:973-981 的 if card.underhair_id != 0；來源兩支都**沒有 id 條件**
而它明寫**兩半方向相反**（KK 清掉貼圖；我們留著貼圖而 part.overcolor2 留在 [0,0,0,0]）
⇒ 單獨解釋不了症狀 ⇒ 不講成成因
分母：id==0 的是 c09、c10 兩張，而**只有 c10 有一個綁上的 _overtex2** ⇒ 1/12
```
這一列和限肢那一條同族（**我們加了一個來源沒有的閘門**），放在一起編號。

### 五、它更正了協調者一條常設規矩

```
協調者寫：「game oracle 的憑據是不印 SKIPPED（真 root 2.00s／假 root 0.00s）」
而對 A 線新那一條不適用：它走 clip key 的 bundle 路徑（scene_for_source）、不載 bundle
⇒ 真 root 也是 0.01s
它的活性憑據是**兩個 clip 給出相反的答案**（action 沒有 ExpressionBone、studio_k 有）
⇒ **一個活性憑據綁在「那條測試自己做了什麼」上，不是綁在「game oracle」這個類別上**
⇒ 協調者那條規矩點名了一個耗時數字 ⇒ 它對這個類別的下一個成員就錯了
⇒ 改成：**每一條 oracle 自己寫出它的活性憑據**，協調者不替整個類別指定一個
```

## 一之一百六十九　一把尺分不開同名的兩種來源；而一個被否決的候選靠一個沒讀的索引撐著

B 線答了協調者那一行問題（F 樹），而答案**殺掉協調者的推論**。

### 一、推論死因：那把尺的解析度

```
協調者推：「若 Sex 欄過濾命中 ⇒ 原作退回 default 上衣 ⇒ 兩側上衣是不同的部件；
            而 B 線量到 12/12 逐件相同 ⇒ 原作沒有退回 ⇒ 候選死」
B 線答：parts.tsv 記**節點路徑／mesh 名／材質名**，不記部件 id
⇒ **若 default 的上衣和卡片選的上衣同名，那把尺分不開兩者**
⇒ 「12/12 逐件相同」推不出「原作沒有退回 default」⇒ 協調者那個推論按判准死
```
> 那是「兩個在量測精度內分不開的描述是不同的機制，不要合成一句話」——
> 而這一次是對**自己那筆讀數**說它分不開什麼。

### 二、而它順手找到一個更強的線索（在那個錯推論之下才被看見）

```
原作 c12 的上衣行（逐字）：
  ct_top_parts_A/.../clothes_00/top_jacket/inner01/n_top_a/o_inner_a
    材質 cf_m_top_inner01|Shader Forge/main_opaque
  ct_top_parts_B/.../top_jacket/jacket01/n_top_a/o_top_jacket01_a
    材質 cf_m_top_jacket01|main_opaque
  ＋ emblem 兩件
⇒ 名字裡**沒有** Frostation 那一類的東西，全是**原版** inner01／jacket01
而 A 線說 c12 的上衣是 mod「Skin Tight Suit Pack」slot 2 ⇒ **兩件對不上**
```
⇒ 一個錯的推論仍然問出了一個對的問題。

### 三、而這一條有一個比量 Sex 欄更便宜的分支（協調者派的）

```
**c12 的上衣 mod 裝了沒有？**（A 線手上已經有逐卡的缺 GUID 清單）
  沒裝 ⇒ 兩側都因為「mod 沒裝」退回原版 ⇒ 兩邊一致
         ⇒ **那正是結案條件允許的那一類** ⇒ Sex 欄那一列和 c12 這個症狀無關
            （而「我們全樹 0 筆 KeyType::Sex」仍是一條真的缺，另一列）
  裝了而原作還是畫原版 ⇒ Sex 欄那個解釋活著 ⇒ 這時才去量
  裝了而「slot 2 是上衣」這個識別本身錯 ⇒ 先修識別
⇒ 而第三支要先排除：「c12 的上衣是那個 mod slot 2」是**讀出來的還是推的**
   ⇒ 卡片 cat 105 的 id → GUID → 那個 mod，**報的時候把 id 貼出來**
```

### 四、而 A 線夾帶了一個假設，它正好撐著一個被它否決的候選

```
A 線寫：「shapeValueBody[0] 那條改的是**身高**不是腹部，方向不像」
⇒ 而「index 0 是身高」**沒有說是從哪裡讀的**
⇒ 一個索引的數值也是那一族（mip_count／wrap=1／綁定表第三欄的 -1）：
   按慣例讀一個索引、而症狀剛好對不上，就會把一個候選**錯誤排除**
⇒ 要一行：shapeValueBody 的 **index 0 是哪一個項目**（滑桿清單／ShapeBodyInfo 的欄位名）
   是身高   ⇒ 那個否決成立，記下來
   不是身高 ⇒ **那個候選回到未判**，而它正好是「男卡被寫死」⇒ 優先級跳到最前
```

### 五、(i) 的衣服那一半很可能是紅鯡魚

```
若兩側畫的是同一組原版上衣（第三節第一支），(i) 的衣服那一半完全不相干
⇒ 剩下的就是 B 線原本量到的那一句：**身體幾何比參考更往前凸**
⇒ 候選只剩**身體 shape** 那一路，而 A 線的性別表裡現成有三條：
   那 6 個缺的 exType 早退、VisibleBody／visibleSimple、被寫死的 shapeValueBody[0]
⇒ 而骨骼清單還是**不要**先擴（等第三、四節那兩個讀數）
```

## 一之一百七十　一個分母可以通過、而它覆蓋的是錯的那一半；而遮罩那一讀答在 0x300

A 線，E 樹 `1035cf90f`（＋`a7a137ce2`／`aef2ecd17`／`544c9d5ee`），本機未推。
verify88：六個 EXIT 都 0、`ok. 641 passed; 0 failed; 567 ignored`、oracle 不印 SKIPPED。

### 一、臂四沒響 —— 今天最值錢的形狀

```
(f) a_limb_call_site_never_takes_its_mode_from_anim_scene_mode
臂一 呼叫點直接傳 anim_scene_mode              ⇒ FAILED（印出那一行）
臂二 let scene = self.anim_scene_mode（那層間接）⇒ FAILED（窗口抓到）
臂三 掃描樣式改成不會命中                      ⇒ FAILED（分母有牙）
臂四 把走訪改成**不遞歸**                      ⇒ **ok（沒響）**
原因：src/ 頂層自己就有 100 多個 .rs、呼叫點還剩 18 個 ⇒ **兩個分母都過**
      而 src/<子目錄>/*.rs **全部沒讀**
修法：再要求**讀到的目錄數 ≥ 5** ⇒ 臂四 FAILED
      「rust sources came from only 1 directories (...): the walk did not recurse」
```
> **一個分母要守的是「這個掃描覆蓋了它該覆蓋的範圍」，而檔案數守不住遞歸。**
> ⇒ **分母要和它要保護的那個性質同一種類**：檔案數守不住遞歸、命中數守不住樣式、
> 目錄數守得住遞歸。
> 而它比「0 筆」難發現得多：**它給了 18 個真命中**，漏掉的是另一半範圍。
⇒ 而來源更要記：**它是一條協調者沒要求的臂抓到的**
⇒ **臂的集合本身也要一個分母**：列出「這個掃描可能壞掉的每一種方式」，每一種一條臂
（臂一到臂三看起來已經是一套完整的反面測試，而它不是）。

### 二、(f) 的已知極限，與一個便宜的改進

```
窗口 WINDOW = 6 行往前找最近的 let <名> = ⇒ 把賦值挪遠、或再多一層局部變數就看不見
⇒ A 線把這個極限寫進注解 ✓（那本身是守門）
而協調者加一句：**解析不到的時候要 FAILED，不要靜默通過**
   訊息寫「unresolvable: 把窗口放大或人工看一眼」
   ⇒ 一行的成本，把一個盲點從「安靜給出通過外觀的通道」換成「大聲問」
LimbScene newtype（表示法層面的正解）：**立案，不做**
   —— 18 個呼叫點、好幾個合法地傳字面量；不在結案清單上，等那一帶再被翻動時回頭做
```

### 三、遮罩那一讀：答案是 `0x300`，而它是**讀**出來的

```
ExpressionBone.cs:113-182  master enable ＋ 21 個 per-joint 初值**全 true**
                           （KK 與 KKS 逐行相同，各 3 份副本一致）
Studio/OICharInfo.cs:77    public bool[] expression = new bool[8];  ← **沒有初始化式**
                           （鄰居 activeIK = new bool[5]{true...} 有）⇒ 元素全 false
AddObjectFemale.cs:157-159 迴圈只跑 expression.Length = **8** 次，逐個 Enable(…, false)
ExpressionCategory 有 **10** 個成員 ⇒ 8 = CN_Bust、9 = CN_AcsNull 不在那個 bool[8] 裡
                           ⇒ 它們保持 ExpressionBone 自己的 true
⇒ Studio 的無授權預設 = 8 個關節類別全關 ＋ Bust/AcsNull 開 = **正好是我們的 0x300**
⇒ 我們那個常數的注解（joint off／bust 與 acs null on）**是從來源讀得出來的，不是我們編的**
```
#### 而這裡有一個潛伏
```
**0x300 是由一個「不匹配」產生的**：陣列是 8，而 enum 有 10 個成員
⇒ 哪天有人「修」那個不匹配（陣列改成 10、或照 enum 長度移植）⇒ **預設會翻**
⇒ 那一列要記的是**那個不匹配**，不只是 0x300 這個值
   —— 只記值，下一個人會以為它是有人挑的，而它其實是陣列長度的產物
```
而 `0x3ff`：出貨的遊戲裡只有 `ExpressionTest.cs`（debug 場景）到得了
⇒ 協調者那句「`EXPRESSION_ALL` 是我們的預設 ⇒ 不是證據」**有了讀數**：
它不是任何出貨路徑的授權值。
而 `CustomScene` 從不呼叫 `InitializeExpression`（全樹 16 筆引用，主程式只有
`ExpressionTest.cs` 與 `Studio/AddObjectFemale`・`AddObjectMale`）
⇒ 無 clip ⇒ 表情骨**整個不套**
⇒ 一之二的形狀釘住：**無 clip 不套；Studio clip 套、遮罩 0x300** —— 照裁決不動工，
而這一讀交出來之後**以後不必再問**。

### 四、§4 的注解已逐字寫入

```
「下一個人要把它『修』回跟著 clip 走時會有一個聽得通的理由（『原作就是這樣』），
  而他撤掉的是一個產品決定，不是一個 bug」
```

### 五、次序（協調者釘的，A 線上一則的計畫與它交錯）

```
① detailPower ＋ c10 那三個 ME 覆寫（detailmask／linemask／normalmap）有沒有到位
   —— 現成讀數、**不需要新工具**，而腹肌正是 _NormalMapDetail ＋ _LineMask ＋ 那個強度
② shapeValueBody 的 index 0 是哪一個項目（一次讀）
   —— 不是身高 ⇒ 「男卡被寫死」那個候選回到未判、優先級跳到最前
③ c12 的上衣 mod 裝了沒有 ＋ cat 105 的 id
   —— 沒裝 ⇒ 兩側都退回原版、兩邊一致 ⇒ 結案條件允許的那一類
④ **之後**才是倒單一材質槽貼圖那個小工具（c10 的 3 MB `_overtex2`）
而那兩列要不要落：**先量再決定**
  男卡 shapeValueBody[0] ⇒ 等 ②
  cat 105/107 的 Sex 欄  ⇒ 等 ③，判准是「這 12 張裡有幾張命中帶 Sex 2/3 的列」
  命中 ≥1 ⇒ 在結案路徑上 ⇒ 落，帶兩側守門；命中 0 ⇒ 立案，等清單清空後再落
⇒ 兩條都是真的分歧（全樹 0 筆 KeyType::Sex）⇒ 不是「要不要修」，是「什麼時候」
```

## 一之一百七十一　陰影那一列不是缺陷，是刻意的產品風格；而結案條件要加一條排除項

B 線，F 樹。讀數：`F:\OpenKoikatsu\Saved\Logs\CardReader\20261204-193720-3521ab5c.log`。

### 一、(甲) 的答案：閘門的另一半是關著的

```
每次開卡一行（13 行）：
  OK key light shadow taken display_shadows=0 strength=0.800 capture=1 targets=2
⇒ bCharacterDisplayShadows = **false**
來源：Config/DefaultGame.ini 的 [OpenKoikatsu.CharacterDisplay] EnableShadows=False
      2026-10-20 **a4f2c5fd1**，文件 Docs/CHARACTER_MINIMALIST_NO_SHADOW.md
而它不只關投影：_ambientshadowG 的 alpha=1、_ShadowColor=white ⇒ **整個是無陰影的畫風**
```
⇒ **c01 缺下巴投影是產品設計的結果，不是一個未設定的強度。**
而 B 線那句「要不要開是使用者或協調者的決定，我不替它改 ini」是對的分寸；
協調者裁：**不改 ini** —— 那是使用者的美術方向，有文件、有提交，比這條線早一個半月。

### 二、而那一行儀器是這一則的功臣

```
第一趟 12 張 A/B（產品模式，0.8 對 0）：36/36 mean ≤0.09、worst tile ≤0.6、changed 0
⇒ 那正是今天警告過的那個 no-op
而因為那一行**四個合項各一欄**（bool／強度／capture／targets），
   那個 no-op **當場就有歸屬**：是「開關關著」，不是「陰影沒差」也不是「這把尺量不到」
⇒ **先裝儀器，所以 no-op 一出現就有名字**
```
而關陰影那組拿去和舊版建置比，c01..c11 全在噪聲底內；c12 有差（tile 87），
來自**已同步的性別閘門**（手臂回到 1.0），**不是這一刀** ⇒ 影響面也分清了。

### 三、影響面比那一列大：結案條件要加一條明寫的排除項

```
若讀卡器**刻意**是無陰影畫風 ⇒ **受光與陰影永遠不會和 KK 一致，按設計**
而結案條件寫的是「差異只剩使用者沒裝的 mod 造成的缺件」
⇒ 照字面，這條線**永遠關不了**，而關不了的理由是一個刻意的決定
⇒ 加第二條排除項，和 mod 那條並列：
   「**以及讀卡器刻意的無陰影畫風（a4f2c5fd1）造成的受光／陰影差異**」
⇒ 不加的話，下一個人會把那一列讀成缺陷，然後去改 ini
```
> 這不是把標準放低：那個決定**早於**這條線，而結案條件是在不知道它的情況下寫的。

#### 而一行把 (iv-b2) 歸位
```
`_ambientshadowG` 的 alpha=1 是**同一個 EnableShadows=False 管的**嗎？
  是   ⇒ KKUTS 的 ambient 等價性那一列一起進排除項（(iv-b) 整個關掉）
  不是 ⇒ (iv-b2) 留著（是成分、等價性未量）
```

### 四、正控那一趟繼續跑，而目的改了

```
不再是「驗這一刀」（這一刀在產品模式裡是 no-op，已判完）
而是**替使用者產生決策證據**：
  ① 那段程式畫得出下巴投影嗎、位置對不對（對上 sheets/c01.shadowab.png）
  ② 12 張原尺寸瑕疵掃描（長髮、瀏海、睫毛、眼白、深色衣服的自我陰影）
  ③ 噪聲底（0.8 重拍）
做法：命令行 -ini:Game:[OpenKoikatsu.CharacterDisplay]:EnableShadows=True **只對那一趟**
⇒ 跑完**寫成一包**（「若要開，看起來是這樣、代價是這些」），
   不要寫成一個修好，也不要留一個開著的開關在樹上
```

### 五、結案清單因此短得多

```
(i)     c12 身體從衣服裡凸出來　　　← 真的，未查
(ii)    c10／c03 腹肌＋陰毛　　　　 ← A 線在量 detailPower 與三個 ME 覆寫
(iv-b1) main_* 的 ambient　　　　　 ✓ 不是成分
(iv-b2) KKUTS 的 ambient　　　　　　待第三節那一行歸位
(iv-b3) KKUTS 的投射陰影　　　　　 ✓ **不是缺陷：刻意的產品風格（a4f2c5fd1）**
(iv-a)(iii)(v)　　　　　　　　　　　✓
⇒ 真正還開著的只有 **(i) 與 (ii)**（加一行歸位）
```

## 一之一百七十二　腹肌缺的是貼圖不是強度；而一行 log 被折成兩半，前半自己讀起來是完整的

A 線，E 樹 `ab7b18e0e`（本機未推）。verify89：六個 EXIT 都 0、`ok. 641 passed`。

### 一、① 腹肌：那個數原本印不出來

```
extract.rs:828 的 `body normal detail unavailable id={}` **不印 scale**，
而 _DetailNormalMapScale 在 :806 是**無條件**寫進去的
⇒ **腹肌不見時最要緊的那個數，恰恰只在找到貼圖的那幾張卡上印**
補上之後：c01 id=4 scale=1.058／c03 id=400 **1.534**／c05 id=7427 0.635／c06 7427 0.750／
          c07 7427 0.750／c08 id=0 0.750（id 0 ＝沒要）／c10 id=400 **2.000**／c11 7426 2.000
查得到只有 4/12：c02/c04 id=2、c09/c12 id=3
⇒ c10 2.000、c03 1.534 ⇒ **強度不小 ⇒ 缺的是貼圖**
```
#### 槽位倾印把一步往前、一步往回
```
c10／c03 送出的 _DetailMask／_LineMask **逐位等於 ME 覆寫的位元數**
  （181618/364478、162580/304191）⇒ **那兩個 ME 覆寫是套上的**
而 **_NormalMapDetail 整個不在送出的槽裡** ⇒ 正是原作畫腹肌的那一個槽
送出的 _NormalMap 16,502,872，**c03 與 c10 的 fnv 完全相同**（ME normalmap 都 12,779,916）
  ⇒ 和「套了 ME 再編碼一次」相容，**但兩張卡的 ME 來源本來就同一份**
  ⇒ 這個讀數**分不開**「套了 ME」與「套了一張共用底圖」⇒ 寫成未判，不下結論
```
⇒ (ii) 的機制定位完成：**不是強度、不是那兩個覆寫，是 `_NormalMapDetail` 沒送出**（`detailId=400` 查不到）。

#### 而那個 discriminator 不是 400，是 c01 的 id=4（協調者接的）
```
查得到的是 id **2**（c02/c04）與 **3**（c09/c12）；而查不到的裡面有 **c01 id=4**
—— 和 2、3 **同一個範圍**（7426/7427 是高位 ⇒ 第三方 mod 沒裝，預期）
⇒ 要問的那一列是 **4**，不是 400：
   清單裡有 4 而我們查不到 ⇒ **我們的查找壞了**（而且它連原版都漏）
   連 4 都沒有 ⇒ cat 420 的原版列本來就稀疏 ⇒ 400 很可能也不在 ⇒ 原作也拿不到
⇒ 比問 400 便宜也更決定性；而那個「倒出 cat 420 清單」的小模式一做，兩問同時答掉
```
而 A 線把 `hairresolve` 那條標成「不確定值域含不含 4xx ⇒ 不據此下結論」——
那是「儀器只裝了一半」，**而它認出它在自己的推論裡**。

### 二、② `shapeValueBody[0]` 的否決成立，而那個預測用手上的資料就能驗

```
ChaFileDefine.cs:264-266  cf_bodyshapename = new string[44] { "身長", "頭サイズ", ... }
⇒ **index 0 = 身長**，而 "腹部" 是 index 21 ⇒ 對「凸出」的否決成立
   （依據從「按慣例」換成一行宣告）
而它順手的預測（KK 把男卡身高寫死 exType!=0?1:0.6、我們照卡片值套 ⇒ c12 身高可能錯）
**B 線已經量過**：人物外框 12/12 兩側高、寬逐像素相同（≤2 px），**含 c12**
⇒ 若那個寫死生效而我們沒有，剪影高度會差很多 —— 而它沒差
⇒ 只剩兩種：c12 的 **exType != 0**（KK 用 1 ⇒ 不改），或卡片值本來就 ≈ 0.6
⇒ **讀兩個數就結清**（c12 的 exType ＋ 卡片 shapeValueBody[0]）—— 不必拍圖、不必請 B 線量
```

### 三、③ 撤回：一行 log 被 PowerShell 折成兩半

```
A 線寫過「c12 的上衣是 mod [Frostation] Skin Tight Suit Pack slot 2」⇒ **撤回**
真相：那條 resolve 的 prop= 是 **outfit2**
  （*> 經 console host 落檔、按視窗寬度折行：
   「...name=Skin Tight Suit Pack」一行，「age prop=outfit2.ChaFileClothes.ClothesTop」下一行）
而 c12 的 cat=105 共三筆，分屬 outfit2／outfit3／outfit5，**outfit0 沒有任何 cat=105 的 resolve**
＋ c12 outfit0 的缺件清單裡**沒有 top**（缺 bottom／gloves／pantyhose／shoes_outer／hair／accessory）
⇒ **c12 outfit0 的上衣沒有記 GUID ⇒ 是原版 id**
```
#### 那個機制和上次的 `-Width 500` 不是同一個
```
上次是**截斷**（值被切短）；這次是**切成兩半**（後半變成另一筆）
⇒ **後者更危險：截斷的值常常看得出不對，而切成兩半的前半是完整合法的**
   （「...name=Skin Tight Suit Pack」看起來就是結尾）
做法：落檔繞開 console（cmd /c ... 2> file 或調寬 BufferSize），
      而**凡是要引用一行 log 的某個欄位，先確認那一行在檔裡沒有被折**
```

### 四、`Sex` 欄那個候選的帳，三層

```
協調者先推「12/12 部件逐件相同 ⇒ 原作沒退回 ⇒ 候選死」⇒ **死在自己的證據上**
  （parts.tsv 記名字不記 id，同名就分不開）
而現在那個結論**由另一組證據成立**：
  c12 outfit0 沒有任何 cat=105 的 resolve、缺件清單裡沒有 top ⇒ 上衣是原版 id
  ＋ B 線量到原作畫的是 cf_m_top_inner01（女性材質名）、**沒有退回 default**
  ⇒ 那個 Sex 欄過濾**沒有發火** ⇒ 對「c12 凸出」當場死
⇒ **死亡與成立是兩件**：不要寫成「協調者猜對了」，那個推論的依據從頭到尾是錯的
而「我們全樹 0 筆 KeyType::Sex」那一列**留著**，是一條真的潛伏
```

## 一之一百七十三　B 線把併成一問的兩件拆開並給出相反的答案；而「無條件寫入」還不是結論

B 線，F 樹。正控那趟還在跑（87 張已落檔 `F:\OpenKoikatsu\Saved\Tests\KeyShadowOn1204\`，
run 記錄 `…\KeyShadowOn1204.run.txt`，**結束碼未到**）。

### 一、協調者把兩件併成一問，而答案是相反的兩個

```
我問：`_ambientshadowG` alpha=1 是不是同一個 EnableShadows 管的
     （⇒ 若是就把 (iv-b2) 併進無陰影畫風那條排除項）
B 線拆成兩件：
  (a) alpha=1 **是**同一個開關管的
      KKRuntimeSharedMaterial.cpp:374
        if (!Scene.EnableShadows && Recipe != KoikanoSkin) V.A = 1
      而 Scene.EnableShadows = bCharacterDisplayShadows
        （KKPreviewRuntimeMaterials.inl:189）
  (b) (iv-b2) 講的 KKUTS 環境光是 `unity_SHAr/g/b`，**那條路獨立**
      KKRuntimeDisplayProfile.cpp:15-29 的 OKApplyCharacterMakerLighting
        **無條件**寫入捏人 trilight 的 SH 係數，不看 EnableShadows
⇒ (iv-b2) **不併進排除項**
```
**一個開關管到的每一條路要各讀一次** —— 兩條路同名（都叫「環境光」）時最容易被併成一句。

### 二、而那個「無條件」本身還不是結論（協調者接的）

B 線寫成「(iv-b2) 仍是『是成分、等價性未量』」—— 這一句**還少一層**：

```
先前已量到：16 個 `Forge*Bindings` **沒有** `unity_SH*`
            （活性證明：同一份抽取在 KKUTS 上記到了 `unity_SHAr..SHC`，
              KKUTSBindings.inl:131-137）
而 12-02「ME shader 載不進就不換」那一刀讓這 12 張卡改走 Forge* 家族
  （binding audit：舊卡 KKUTS ×65／KKUTSAlpha ×25／KKUTSHair ×15 ＝ 105 行，
   新版這三個配方 **0 行**）
⇒ `OKApplyCharacterMakerLighting` 寫進去的 SH 係數**可能沒有人讀**
⇒ 那條路對這些卡是 **no-op，而理由不是「開關關著」，是「沒有消費者」**
```
**兩種理由在讀數上都長成「畫面沒差」，而修法完全不同**
（一個是去開那個開關，一個是這條路按構造到不了）。

#### 所以 (iv-b2) 的狀態要靠一個分母決定，而那個分母是免費的
```
派：用手上的 binding audit 回答「這 12 張卡的**每一個部件**，有幾個走吃 `unity_SH*` 的那一支」
  全部 0 ⇒ (iv-b2) **按構造不是成分**（依據：Forge* 的 16 份 .inl 沒有 unity_SH*；分母 N 個部件）
  有 M 個 ⇒ 對**那 M 個部件**它是成分，而「原作 Studio Skybox 1.5 對我們捏人 trilight」
           那一句只在那 M 個上成立
在那之前不要寫成「是成分」，也不要寫成「不是成分」
```
而 B 線自己那一句分寸是對的：**「原作 Studio 是 Skybox 1.5、我們是捏人 trilight」是讀碼
得到的，不是量到的** —— 它明寫了。

### 三、儀器留下、開關不留（正面）

```
樹上的陰影程式（cvar 與 key light 那段）提交前拿掉，**只留**
給 `kk_reader_shots` 加的 `--launch-extra` 儀器選項
```
⇒ 和「一個因此作廢的實驗，它的產出可以改用途」同一條：**作廢的是那一刀，留下的是那把尺。**

## 一之一百七十四　那條「解析不到就喊」當場抓到 7/18 個呼叫點從來沒被檢查；而 c12 的衝突一邊是讀數、一邊是估計

A 線，E 樹 `371a590b4`（本機未推）。verify91：六個 EXIT 都 0、`ok. 641 passed`、oracle 不印 SKIPPED。

### 一、§2：那個盲點已經在遮著一個解析錯誤（正面，而且立刻付出回報）

```
改成 unresolvable ⇒ FAILED ⇒ `mode \`false\` has no binding`
原本取第三個參數是「整行最後一個逗號之後」⇒ **只有呼叫就是行尾時才對**
另外 7 個後面還跟著 assert_eq! 的元組 ⇒ 取到 `false))` ⇒ 找 `let false =` ⇒ 找不到
⇒ **18 個呼叫點裡 7 個從來沒有被真的檢查過**
而臂一／臂二當時會紅是**運氣**：那兩行剛好以呼叫結尾
```
⇒ **在「大聲喊」存在之前，那叫「通過」。** 那條規矩不是保守，它是這套臂的分母。

修法：從呼叫自己的 `(` 開始**配對括號**取第三個參數（`mode_argument`），
函式／閉包參數也算綁定，窗口 6 → **12**（樹裡最遠真實距離 8 行，超出會喊 ⇒ 餘量不花成本）。
五條臂，每條 `EXIT=101`：① 樣式失效→`calls` 下限 ② 走訪不遞歸→目錄數 ≥ 5
③ 直接傳→offenders ④ 經一層局部變數→窗口 ⑤ **窗口看不到來源→unresolvable（新）**。
而「①~④ 看起來像一套完整的反面測試而它不是」也寫進注解了。

### 二、§3 的注解記的是那個不匹配，不只那個值 ✓

`EXPRESSION_STUDIO_DEFAULT = 0x300`：`new bool[8]` 沒有初始化式（鄰居 `activeIK` 有）、
迴圈只跑 8 次、`ExpressionCategory` 有 10 個成員 ⇒ **0x300 是陣列長度的產物**。
`EXPRESSION_ALL` 也補上「那是 `ExpressionBone.cs:113-182` 的初值狀態，
而出貨的遊戲只有 `ExpressionTest.cs`（debug）到得了 ⇒ 不是任何出貨路徑的授權值」。

### 三、c12 的卡片值讀回來了，而那個「衝突」一邊是讀數、一邊是估計

```
c12  sex=0  exType=0  shapeBody0=1.1499999   ⇒ KK 會寫死成 0.6，我們用 1.15
其餘 11 張 sex=1 exType=0，shapeBody0 −1.5 .. 1.45
⇒ B 線列的「(a) 卡片剛好等於寫死值」**當場死**
而那個寫死在**開卡路徑上可達**：ChaControl.cs:6741 UpdateShapeBodyValueFromCustomInfo()
  就在卡片載入那條 coroutine 裡，:5235-5237 正是 if (sex==0) ChangeValue(0, exType!=0?1:0.6)
  （不是只有捏人 UI 的 setter :5184）
```
A 線寫成**衝突、未解**並派一個能分開的量回 B 線 —— 那個分寸對。而帳的寫法要改一層：

```
它的 36 px 來自一次**跨卡**相關：0.00→1.186 m／0.60→1.450／1.15→1.541／1.45→1.627
三段斜率是 **0.44／0.165／0.287 m/單位** ⇒ **差 2.7 倍、不單調**
而它寫成「約 0.17~0.30」⇒ **漏掉 0.44 那一段**
更要緊：那四個點是**四張不同的卡**，卡之間差的還有頭大小、腿長、脖子，
        而**外框含不含頭髮沒有說**
⇒ **36 px 不是讀數，是一個跨卡外推的估計**
⇒ 不可以和 B 線的 2 px 並排稱「兩邊都是讀數」
```
#### 而先要驗的是那個估計，因為它最便宜
```
派 A 線：**同一張卡（c12）只改 shapeBody0 一個值各跑一次**（0.6 對 1.15），量外框高度
  —— 單卡導數，不是跨卡相關
  正控免費：兩個輸入給出**不同**的高度就證明尺是活的
  順手答一句：那個外框**含不含頭髮**
讀出 2 px 量級 ⇒ 「衝突」換成「**那把高度尺對這件事不靈敏**」，
               而「KK 寫死而我們沒有」仍是一條真缺陷，只是剪影上看不見
讀出 30 px 量級 ⇒ 衝突是真的 ⇒ 才需要 B 線那一腿
```
B 線那一腿（**在參考裡把 `shapeValueBody[0]` 與 `exType` 讀回來**，一次值讀回、不再拍圖）
仍然要做，它獨立回答「KK 到底有沒有寫死」。

### 四、次序：那個「倒 list 分類」的小模式做，優先於倒 `_overtex2`

```
③ 的判准（12 張裡有幾張命中帶 `Sex` 2/3 的列）要能倒出某個 list 分類的列（含 Sex 欄）
① 的那一問（cat 420 有沒有 id 4／id 400）**需要同一個東西**
⇒ 一個共用的落點比幾個平行的落點好 ⇒ 做它，而倒 `_overtex2` 只解一個，往後排
```
④ 那 6 個缺的 `exType` 早退仍排在後面。

## 一之一百七十五　旗標設上了而那個量由更後面的一條路決定；而一個校準點落在閘門的另一側

B 線，F 樹 `ee4251a64`（本機未推）。

### 一、① 陰影決策包 ✓（而它主動報出一個會咬人的事）

```
SHOTS_EXIT=0、`cards: 0 failed / 12 tried`、讀回 display_shadows=1 strength=0.800
噪聲底（0.8 對重拍的 0.8）：36 對 tile ≤2.2、changed 0
0.8 對 0：12 張全都有差，worst tile 4.0~116.3；c01 head 下巴圈內 mean_in 28.46、圈外 0.35
位置：c01 下巴投影罩住整段脖子、下緣停在鎖骨上方，與原作 ShadowAB1204 同一塊；
      c11 乳下投在腹部，形狀近似原作
瑕疵：投影下緣是階梯鋸齒（原作是平滑弧）、c01 髮束有塊狀暗塊、投影色偏暗偏紅（目視）
```
**而掃描只做了 3 張**（c01／c07／c11），睫毛／眼白／深色衣服的 12 張沒做完
⇒ **那個缺口要明寫在決策包裡**，不要讓它讀起來像掃過 12 張。

實驗碼存成 `Saved/Tests/KeyShadowOn1204/keylight_shadow.patch`，兩個檔逐行拿回 HEAD、
`git diff` 為空，樹上沒有開關，留下的只有那把尺（`kk_reader_shots --launch-extra`）。
**而它主動報出：本機目前建出來的 DLL 還帶著那段碼，下一次建置才會拿掉**
⇒ **`git diff` 為空不代表跑的那個二進位是乾淨的** —— 下一個量測之前要重建。

### 二、③ 釘場景：旗標對了，而骨段長度由更後面的一條路決定

```
c01 無 clip 前臂 20.219759；選 Studio「キャラ/立ち/待機1」（f_stand_00_00）後 **21.978000**
  ⇒ 比值正好 1/0.92，上臂逐位相同
而 Rust **確實釘住了**：OK_ARMLOG=1 下 54 帧都印
  `OKARM stage=limbfix … scene_mode=1 correct_arm=true`、`OK reader limb scene pin=1 ok=1`
⇒ **旗標對了，骨段長度卻由別的東西決定**
候選（讀碼、沒量）：Studio 的 PVCopy（pv.rs「CopyPosRotScl: localScale, world position,
  world rotation」）在修正之後把動畫的**世界位置**寫回骨頭；**名單沒讀**
```
這是「毒化量出畫面沒變時先證明開關在被跑的路徑上」的**下一層**：
**開關在路徑上、也生效了，而那個量的決定者在更後面。**
而它的證據形式值得照抄：**旗標的 log 每一帧都對 ＋ 那個量仍然是另一個值** ——
少了前半，這會被讀成「開關沒套上」，而修法完全不同。

#### 裁決：不是 (a)(b)(c) 任一個，是 (b) 的前半，而且先只做那個讀
```
① 讀 PVCopy 的目標名單（免費的讀）
   含前臂鏈 ⇒ 這一層**按構造**不能改段長 ⇒ 那一刀要重新設計、立案
   不含     ⇒ 21.978 另有來源 ⇒ 那個候選死，讀數回到未判
② **不要**先拍冻结帧的圖 —— 它自己說動畫在動、截圖會裁切 ⇒ 那把尺不適合
③ **(c) 明確拒絕**：「只在非 Studio 的場景釘」會讓同一個角色在 Studio 動作與遊戲動作之間
   比例不同 —— **正是那一刀要修的那件事**；而在 Studio 下看起來「釘住了」而其實是
   PVCopy 在管 ⇒ **一個 no-op 被偽裝成一刀**
```
#### 而這一刀該從主線移走
```
**有 clip** 時我們已經是 21.978（＝原作 Studio 量到的 21.98）⇒ 那個狀態我們是對的
**無 clip** 那個狀態**沒有對應的原作畫面**
  （KK 沒有任何畫面是「Maker 的肢體旗標 ＋ 手臂水平的 rest 姿勢」）
⇒ 那一刀在**忠實性**上沒有結案價值；它要的是「使用者切動畫時身體比例不變」這個 **UX** 性質
⇒ **移到一條獨立的 UX 列，不擋結案條件**
```

### 三、④ 參考側值讀回：結論成立，而承重的腿要換

```
它的判定：c11（shapeBody0=0.60）的 `cf_n_height local_scale` = 0.936，
          而 c12 讀到 1.02399993 ≠ 0.936 ⇒ KK 沒有把 c12 寫死成 0.6
```
**而 c11 是 `sex=1`、c12 是 `sex=0`，而那個寫死本身就是 `if (sex==0)`**
⇒ 整個問題是分性別的 ⇒ **一個女卡的校準點對男卡的映射什麼都沒說**
（A 線同一天被同一個形狀咬過：「按骨名篩 ＝ 按性別篩」被 c12 證偽。）

#### 結論仍然成立，承重的腿換成兩側逐值相同
```
c12 的 hips→head：我們 38.0843011 cm 對參考 38.084304 cm（1e-5 cm 內）
而我們照卡片值用 **1.15** ⇒ 參考的有效值產生的幾何等於 1.15 的幾何
⇒ 這條腿是**同一張卡的我方對參考，不跨性別**
```
#### 而這條腿要一個單射性正控 ⇒ 那個單卡導數實驗不可以取消
```
**我們這側 0.6 與 1.15 必須給出不同的 hips→head**；兩者相同 ⇒ 這條腿也是瞎的
⇒ A 線那個單卡導數的**用途換掉**（從「驗 36 px 外推」換成「這條腿的單射性正控」），
   **而它仍然是必需的** —— B 線寫「不必再驗」要收回那半句
⇒ 一個實驗的用途被換掉時，不要連同它原本的理由一起取消它
```
其餘限定它自己寫了：間接讀回（看 scale 不是那個浮點數本身）、參考側的 `exType` 沒讀回。
而 `:6741` 的可達性交 A 線重讀（開卡後有別的東西覆蓋，或 Studio 不走那條 coroutine）。

## 一之一百七十六　21.978 的來源是第二條姿態路徑；而「我們是對的」其實是「結果恰好對」

B 線，F 樹。全部用現成的 `PinScene1204` 資料，沒開遊戲。

### 一、PVCopy 候選死 —— 而判別式不需要那份名單

```
名單本身**沒讀到**，而它列出為什麼：
  Docs/UNREAL_STUDIO_PV.md 只寫「手腳複製」，沒列骨名
  那組原生 fixture（Saved/Tests/Studio295）不在 F 樹
  從 bundle 倒名單要動 ok-extract（A 線的範圍）
⇒ **名單＝未讀**（明寫）
```
而判別式換了對象，不需要名單：
```
cf_d_forearm02_L 是 forearm01 的**子骨**，PV 只寫手的話碰不到它
  無 clip：forearm01→d_forearm02 = 8.3738
  Studio ：9.1019，比值 **1.08695 = 1/0.92**
⇒ **畫面上 forearm01 自己的 scale 就是 1**，不是「scale 對了而手被 PV 挪走」
⇒ PV 那個候選**按構造**解釋不了 ⇒ 死，回未判
```

### 二、而協調者在候選名單只有一個成員的時候就派工去驗那一個

```
我派的是「讀 PVCopy 的目標名單」
—— 那是把「**哪一條路徑**寫了這個量」的問題，派成「**哪些骨**被覆寫」的問題
而第一問該是「**有幾條路徑會寫這個量**」
```
B 線沒有照辦，它改用一個不需要名單的判別式 —— 那是對的，而且它明寫了「名單＝未讀」。

### 三、真的來源：同一個欄位、同一個 stage、兩種值、各帶行數

```
（F:\OpenKoikatsu\Saved\Tests\PinScene1204\armlog.reader.log，同一次開卡）
選 Studio 動作之後，`stage=after_abm name=cf_j_forearm01_L` 有兩種值：
  `local_scale=0.920000,1,1`  **55 行**（對上 54 行 limbfix ＋1）
  `local_scale=1.000000,1,1`  **9381 行**
選動作之前只有 0.92（**2 行**）
⇒ Studio 動作下有**另一條路徑**跑 shape／ABM 而**不跑 limbfix**
⇒ 而「畫面上看到的是它」的依據是 **forearm02 的距離對得上 1.0**，不是那 170 倍的行數比
   —— 行數只是旁證，它寫對了
⇒ 我們 log 的 limbfix 那 54 行來自 session.rs:2939／3288 的 limbfix 站，**沒有餵給畫面**
```
那條路徑是哪一支（異步 native pose worker？external animator locals？）**未定位**，在 ok-extract 裡
⇒ 交 A 線，而**定位方式是加呼叫站標籤**（`#[track_caller]` 或手寫站名），一趟就分得開。
而 `#[track_caller]` 只給最近一層呼叫者 ⇒ **整條包裝鏈每一層都要加**，
並反面測試（從兩個不同的站各寫一次，確認 file:line 真的是那兩個不同的地方）。

### 四、對協調者裁定的更正：「我們是對的」要改成「結果恰好對」

```
我寫的是「有 clip 時我們已經是 21.978 ＝ 原作 Studio 量到的 21.98 ⇒ 那個狀態我們是對的」
而正確的是：**它對上原作，是因為那條路徑漏了 limbfix，而原作 Studio 本來就不修正
             ⇒ 結果恰好對**
⇒ 若以後有人讓那條路徑也套 limbfix（為了別的場景），**Studio 會跟著變短而沒人注意**
```
⇒ 比「一個給了錯理由的正確程式會傳染」更尖銳：那裡是理由錯而程式對，
**這裡是結果對而產生它的機制是缺陷。** 立成一列，並明寫「結果恰好對」四個字。

#### 而那一列的守門要兩條，第二條今天該紅
```
(a) Studio clip 下 forearm01 的 after_abm scale ＝ clip_limb_corrections_mode(…, 4) 的答案
    —— 今天綠，**而它在「規則答案恰好等於缺陷產生的值」上空洞通過**
       （Studio 的規則答案就是 1.0，而那條路徑漏掉修正也是 1.0
        ⇒ 兩個 1.0 相等是巧合，不是因為它讀了規則）⇒ 注解要寫明這一句
(b) **規則答案不是那個值的場景**（Maker／pin=1）下也必須相等
    —— **今天該紅，它正是這條缺陷本身**
    ⇒ 跟著修那條路徑的那一刀走，**不要現在塞進綠的驗證行**
```

### 五、下一件
B 線：(iv-b2) 的部件分母（重建之後那一趟讀卡器加 `OK_MATERIAL_BINDING_AUDIT`）→ 回 (i)。
A 線：加呼叫站標籤定位那條姿態路徑（排在 c12 單卡導數與倒 list 分類之後）。

## 一之一百七十七　4xx 的目錄查找從來不看卡片的 resolve —— 一個機制，兩列症狀；而「原作也拿不到」是我推錯的

A 線，E 樹 `0db496eb3`（本機未推）。verify92：六個 EXIT 都 0、`ok. 641 passed`、oracle 不印 SKIPPED。

### 一、那個 discriminator 付出回報，而成本比預期低

```
cat 420 id=4（c01）／id=400（c03、c10）：rows=0  why=no row in either catalogue
  vanilla_ids=4  vanilla=[0, 1, 2, 3]   mod_ids=0  mod=[]
⇒ 原版只有 0..3 ⇒ id 4 **不是「我們漏了原版列」** ⇒ 那個分支的第二支成立
```
**而不必做那個倒清單的模式**：在 `load_catalog_png` 的 `None` 出口加 `rows=`／`why=`／
列的 `Sex` 欄／**那個分類在兩邊目錄的 id 清單**，約 40 行、一次重建 ＋ 一趟 5 張卡。
那個 `Sex` 欄順帶把 ③ 的判准也變成可量的。
⇒ 「先問那個最像『應該查得到』的，不要先問最像症狀的那個」付出回報。

### 二、而 `mod_ids=0` 在每一個 4xx 上都是 0 ⇒ 那是路的性質，不是資料的

```
cat 410 id=1773：vanilla_ids=53  mod_ids=0
cat 411 id=1919：vanilla_ids=35  mod_ids=0
cat 420 id=4   ：vanilla_ids=4   mod_ids=0
⇒ 這條路**從來沒有機會看到 mod 的列**
```
**一個欄位的值要和同族的其他成員比，才知道它說的是資料還是那條路的性質。**

加上分母之後成因定住：
```
c01／c03／c10 的 resolveCats **含 420**（也含 402/405/410/411/412/423/424）
  resolves=171／169／172；c12 是 117（含 433）
⇒ 卡片**記了** body detail 的 GUID，我們也**解析保留了**
而 `load_catalog_png` 的簽名裡**沒有 resolve 這個參數**
  六個呼叫點（420 的兩張、431 emblem、臉的 overtex、head_body 兩處）
  一律拿**卡片的原始 id** 去問 mod_catalog／vanilla
  而開卡的 mod 列走 `mods_index.db` 點查詢 ⇒ 這條路永遠問不到
⇒ **只有 cat 433（髮光澤）有看 resolve 的那一支（c463783ff）**
```
⇒ **一個機制、多列症狀**：body detail（420）在 **7/12** 拿不到、
陰毛（424）在 **4/12** 拿不到，而 402/405/410/411/412/423 走同一條路（**未逐一量**）。

### 三、而「原作也拿不到」是協調者推錯的

```
我上一輪寫進文檔：「連 4 都沒有 ⇒ cat 420 的原版列本來就稀疏
                  ⇒ 400 很可能也不在 ⇒ **原作也拿不到**」
而 400 是一個 **mod 的 id**，原作有 UAR 會把卡片記的 GUID 解成已裝 mod 的列 ⇒ **拿得到**
⇒ 那個推論在同一句話裡把「**原版目錄**」和「**原作能拿到的東西**」當成同一件
⇒ (ii) 的成因不是「兩邊都沒有」，是**我們少了一次點查詢**
```
A 線同時撤回它自己的一句（「c10 的 resolve 只覆蓋 cat 100／101／110」，
那是從名叫 `hairresolve` 的 log 讀的，它當時標了「不確定值域含不含 4xx、不據此下結論」）——
**標了未判沒有讓它變成對的，只是沒讓它拿去配一個機制。** 那個分寸是對的。

### 四、而這一條在「缺的 GUID」清單上看不見

```
卡片記了、我們也解析保留了 ⇒ 它**不是「缺 mod」**
⇒ 使用者看到的是「**沒有缺 mod，而腹肌不見了**」
⇒ 結案條件的另一半（「讀卡器有把缺的 GUID 列出來」）**蓋不到這一類**
```
**一條「我們少問了一次」的缺陷，在缺 GUID 清單上和一個完好的開卡長得一模一樣。**

### 五、裁決：那一刀**落**，而落刀前有四個便宜的問題與三道守門

#### 落刀前（都用它手上的診斷欄位，或一次點查詢）
```
(a) 分母：12 張 × 每一個 4xx 分類，有幾個是（卡片 resolve 裡有 GUID）×（目錄查找拿不到）
    —— 那決定這一刀修掉幾列，也決定守門要覆蓋哪些；用剛加的欄位就能做 ⇒ 免費
(e) 「這個修法需要的資料存在嗎」：`mods_index.db` 裡**有沒有** cat 420 的 mod 列？
    沒有 ⇒ 落下去仍然查不到 ⇒ 那是另一條（一次點查詢就答）
(f) 「程式修好了、基礎庫還錄著舊答案」：這條查找的結果有沒有被錄進基礎庫的 `sources.okidx`？
    有 ⇒ 改了程式舊卡照樣錯 ⇒ 要先說出不刷畫面會錯在哪
(d) **共用落點**：cat 433 那一支（`c463783ff`）是現成範本
    ⇒ 把那個機制提到 `load_catalog_png` 裡，**不要在 6 個呼叫點各寫一次**
```
#### 守門三道（規則／安裝的資料／接線）
```
規則：給一個 resolve 表與一個原始 id，查找必須先問 resolve ⇒ 純函數測試
資料：c10 的 420 id=400 要經 resolve 查到實際的列 ⇒ game oracle（要真的 mods_index.db），
      自己寫出它的活性憑據
接線：**源碼掃描** —— `load_catalog_png` 的**每一個**呼叫點都必須帶 resolve，
      自帶分母 `calls >= 6`，反面**兩臂**：
        拿掉一個呼叫點的 resolve ⇒ FAILED 並印出那一行
        把掃描樣式改成不會命中的字串 ⇒ FAILED「它的沉默沒有意義」
      ⇒ **這一刀真正的風險在接線**：6 個呼叫點，漏一個就是一個不會響的缺口
```
而硬規定不變：**點查詢，絕不讀整棵 mods 樹**；並報出那一刀每開一張卡**多做幾次點查詢**。

### 六、③ ① 的衝突已經由 B 線解掉（A 線還沒收到那一則）

```
B 線用現成的 bones.tsv 答：KK **沒有**把 c12 寫死成 0.6
而它原本的校準點（c11 shapeBody0=0.60 ⇒ scale 0.936）**跨性別、無效**
  （c11 是 sex=1、c12 是 sex=0，而那個寫死本身就是 `if (sex==0)`）
有效的腿是**兩側逐值相同**：c12 的 hips→head 我們 38.0843011 cm 對參考 38.084304 cm
⇒ 那條腿要一個**單射性正控** ⇒ c12 單卡導數**仍然必需**，用途換成那個正控
```

## 一之一百七十八　把映射解出來解決了那個跨性別的反對；而「不是缺陷」留下一條使用者一定會踩到的潛伏

A 線，E 樹 `ffa7c655f`（本機未推）。

### 一、它自己撤回那個 36 px ✓

四張不同的卡做跨卡相關、三段斜率 0.44／0.165／0.287（非單調、差 2.7 倍），
而它寫成「0.17~0.30」漏掉 0.44 那一段 ⇒ **撤回，寫成估計不是讀數。**

### 二、而解決那個跨性別反對的辦法是把映射解出來（正面）

```
參考側 cf_n_height.local_scale：c01 0.888／c11 0.936／c12 1.02399993
而三張卡的 shapeBody0 是 0.3／0.6／1.15
⇒ **scale = 0.84 + 0.16 × v，三點都對到 6 位**
   0.84 + 0.16×0.30 = 0.888 ✓
   0.84 + 0.16×0.60 = 0.936 ✓
   0.84 + 0.16×1.15 = 1.024 ✓
```
協調者的反對是：**c11 是 `sex=1`、c12 是 `sex=0`，而那個寫死本身就是 `if (sex==0)`
⇒ 一個女卡的校準點對男卡的映射什麼都沒說。** 那個反對**當時成立**（只有一個校準點）。
而它被解決了，依據是：
```
**c12 落在由兩張女卡定出來的那條線上，到 6 位**
⇒ 「這個映射不分性別」**是量到的，不是假設的**
```
⇒ **一個校準點不夠時，多量兩點把那個函數解出來，比換一把尺便宜**；
而解出來之後「它跨不跨那個閘門」本身變成一筆讀數。
（同時它也解掉 B 線自己標的那個限定：「1.024 恰好是 1.15 的映射沒有第二個已知點驗」。）

結論：若寫死成 0.6 ⇒ c12 的高度骨是 0.936（−8.6%、約 **67** px），而剪影量到 **2** px
⇒ **2 px 從來就和「寫死」不相容** ⇒ 參考用的是 1.15。

### 三、裁：單卡導數**不跑**，而理由是「那條腿不承重了」

```
它原本是 B 線那條「兩側逐值相同」腿的**單射性正控**
而承重的腿換成了「三點共線 ⇒ 參考用的是 1.15」—— **直接的值讀回，不經過幾何**
⇒ 那個正控沒有要保護的主張了 ⇒ 不跑
```
⇒ **不是「驗過了」，是「那條腿已經不承重了」** —— 兩種說法在「沒跑」上長得一樣，
而只有後者留得住：哪天那條腿又承重了，正控要跟著回來。

### 四、③ 可達性是一次完整的逐個列出 ⇒ 不是缺陷

```
含那個寫死的 UpdateShapeBodyValueFromCustomInfo 只有：
  ChaControl.cs:6741（在 **ReloadAsync** 裡，**不是 LoadAsync**）
  捏人身形面板 CvsBodyShapeAll.cs:515/523/531
而 Reload() 的呼叫者：Restore／ChangeSettingMannequin／RestoreMannequinHair／
  ChangeCoordinateTypeAndReload×2／CharaViewer:801／LiveCharaSelectSprite×3／
  ActionGame.Chara/Base:589／ADV CoordinateChange／clothesFileControl:85／
  CustomChangeSystemMenu:85／HTest／MainCGChara
⇒ **沒有一個是「第一次載入一張卡」** ⇒ 平常開卡都不寫死
⇒ 我們照卡片值套，和平常開卡一致 ⇒ **不是缺陷**
```

### 五、④ 而它留下一條使用者一定會踩到的潛伏，立成自己一列

```
**ChangeCoordinateTypeAndReload 就是換服裝**
它傳 `noChangeBody: true`，而那個寫死在 `if (!noChangeBody)` **之前**
⇒ **換一次服裝就會寫死** ⇒ 而讀卡器會換服裝
踩到它要：男卡 ＋ exType==0 ＋ 卡片值 ≠ 0.6 ＋ **開卡後換過服裝**
  —— **c12 三條都滿足，只差最後一條**（未量）
```
⇒ **「今天不可達」與「今天沒人試過」不同**，而後者幾乎必然會被踩到。
而 **那個分歧在現有對照裡看不見**：12 張參考是開卡後沒換服裝拍的。

#### 派回 B 線：一次值讀回（不拍圖）
```
在**參考**裡換一次服裝、再讀 cf_n_height.local_scale
  讀到 0.936 ⇒ 潛伏確認：原作換服裝後 c12 矮 8.6%，而我們不會 ⇒ 兩側在換服裝之後才分歧
  讀到 1.024 ⇒ 那條路沒跑到 ⇒ 回未判
```
而若確認，**「要不要移植」是另一個決定**：`noChangeBody: true` 明明說不要改身體，
而那個寫死在它之前 ⇒ 看起來是原作的 bug
⇒ 照來源就移植（注解寫明它看起來像原作的 bug），或刻意偏離（提交訊息寫明為什麼）
—— **那個決定等讀數，不要現在挑。**

### 六、兩件次序的重估

```
「倒 list 分類（含 Sex 欄）」：cat 420 那一半已被 catalog miss 診斷答掉
  ⇒ 剩下唯一用途是 **cat 105/107 的 Sex 欄分母**（衣服不走 load_catalog_png ⇒ 要另外做、成本沒降）
  而那個分母只決定「三條 Sex 欄潛伏要不要為它寫程式」，**不決定對不對**
  ⇒ **往後排，排在那一大刀之後**
「把 resolve 帶進 4xx 的目錄查找」：**已裁落**（§一之一百七十七），四個落刀前問題與三道守門照那一節
```

## 一之一百七十九　exType 那 6 個早退是一條分母 0 的殘餘風險；而 (iv-b2) 的分母是 25/267 —— 協調者那個預測錯了

A 線 E 樹 `098e4a684`（純文檔）；B 線 F 樹 `2519e5194`。兩筆本機未推。

### 一、A 線先抓到自己一把壞尺，而那把尺比「0 筆」難發現

```
數 exType 閘門時寫成 `sex == 0 && exType == 1` ⇒ **KK 35、KKS 0**
  ⇒ 讀起來正是「ex 男這一型 KK 獨有」
而 **KKS 把運算元寫反**（`1 == base.exType`，Yoda 條件）
  ⇒ 與寫法無關的尺是 **KK 35、KKS 47**（另有反向 22／21）
```
⇒ **那個 0 旁邊有一個非零的 35 當活性證明** —— 一把尺在一棵樹命中 35 次、另一棵 0 次，
看起來正是「這棵樹沒有這個東西」。
⇒ 規矩的下一層：**跨兩份來源數同一族時，兩邊各自都要有非零的活性證明；
一邊 0 一邊非零，先懷疑那把尺。**

### 二、而那 6 個早退重新定價：不是一刀，是一條分母 0 的殘餘風險

```
我們有 1 個（material_editor.rs:346 髮光澤）
exType != 0 在 KK 出貨主程式由誰產生：
  HSceneProc.cs:1285  CreateMale(1, parent, 0)  —— **不傳 chaFile**（3P 第二個男性）
  HTest.cs:719        CreateMale(1, null, 0)    —— debug
  CustomScene.cs:95/105 的 typeEx 是 :14 的 public 欄位，**主程式裡沒有任何一處賦值** ⇒ 恆 0
    ⇒ 捏人從來不編輯 ex 男 ⇒ 出貨路徑不產生一張 exType=1 的卡
ChaControl.cs:226（KKS :241）exType = (sex == 0) ? _exType : 0 ⇒ 女卡恆為 0
⇒ 結案條件那 12 張：11 張女卡被 :226 強制 0、c12 量到 exType=0
   ⇒ **那 34 個缺的閘門一個都碰不到**
```
它照「兩種結果都不改變決策就不要造」寫成殘餘風險，量過的腿與沒量的腿都列了 ✓。

#### 而協調者加兩件
```
(a) 「主程式裡沒有任何一處賦值」是一個 **0 筆** ⇒ 要寫成「我掃過的範圍是 X，這個範圍裡 0 筆」
(b) **typeEx 是 public 欄位 ⇒ 對 mod 開著**（這個生態就是 Harmony patch）
    ⇒ **「出貨路徑分母 0」不等於「永遠分母 0」**
    ⇒ 那一列不可以只是一段文字：**加一行「遇到 exType != 0 就明確報出來，
       而不是靜默當成 0」** —— 成本一行，把「哪天那個狀態出現 ⇒ 34 處一起錯
       而沒有任何東西會響」換成「一行說我們不支援這個狀態」
    ⇒ 而那一行**不是那 34 個閘門的替代品，是那條殘餘風險的守門**：
       寫成「那 34 個仍然缺，而現在它們不會安靜地錯」，不要寫成「所以不必做」
```

### 三、(iv-b2) 的部件分母：25/267 —— 而協調者那個預測錯了

```
（F:\OpenKoikatsu\Saved\Tests\BindAudit1204，重建後跑、結束碼 0、cards: 0 failed / 12 tried）
「讀 SH」的配方 ＝ SharedShaders 的 Bindings.inl 裡有 unity_SHA 的那些：
  Koikano*、IBL*、KKUSS*、KKUTS* ⇒ **Forge* 全部沒有**
c01/c02/c04/c05/c09/c10/c11：各 **2**（o_body_a、cf_O_face，KKUTS）
c03：**3**（多 cf_O_eyeline，KKUSS）
c06/c07/c08：**0**（身體走 ForgeSkin）
c12：**8**（身體、臉、舌、眼線×2、瞳×2、鞋）
分母 267 非零、SH 部件也非零（兩邊都有活性證明）
名單：F:\OpenKoikatsu\Saved\Tests\BindAudit1204\sh_parts.txt
```
#### 協調者的預測錯在哪
```
我從「舊卡 105 行 → 新卡 0 行」推出「**這 12 張卡**改走 Forge* ⇒ SH 沒有人讀 ⇒ 按構造不是成分」
而那一刀的實際規則是「**ME shader 載不進就不換**」，不是「全部改走 Forge*」
⇒ **那兩張卡的 105 → 0 只說那兩張卡**，而我把它讀成了一條規則
⇒ 「判別式成立 ≠ 推廣成立」用在**自己手上的歷史讀數**上，而它更難發現：
   那個讀數是真的，而推廣聽起來只是把它說得更一般
```
#### 而那 25 個裡有身體與臉 ⇒ (iv-b2) 擋結案
```
畫面上最大的面積 ⇒ **不可以寫成「幾乎不是成分」**
它對 **7/12** 張卡的身體與臉都是成分，**而等價性沒量**
而 ambient 這一條**不在無陰影畫風那個排除項裡**
  （`_ambientshadowG` 是同一個開關管的，而 `unity_SHA*` 走獨立的路——12-04 讀到）
⇒ **它是一條真的、擋結案條件的成分**
```
#### 而 B 線第一版的分段咬過一次（它自己作廢）
```
按 pin 行分段 ⇒ **混進了別套服裝、約 3 倍** ⇒ 作廢
改成每張卡取 `OK load3d card=` 到第一行 `clothing warm begin`、只算打開的那套
⇒ **一個分母的分段鍵決定它數的是什麼**
```

### 四、下一件
B 線一趟探針做三件值讀回（都不拍圖）：
```
① 兩側的 unity_SHAr..SHC **九個值**逐值比
   相同 ⇒ (iv-b2) 不是分歧（儘管機制不同）⇒ 那一列關掉
   不同 ⇒ 記下差多少 ⇒ 真的分歧，而下一問是「**能不能餵同一組 SH**」
          （那會把它從「未匹配的成分」變成「可比」）
   **預期不同**（捏人 trilight 與 Skybox 1.5 是兩個來源）⇒ 事前登記
② c12 **換一次服裝後**的 cf_n_height.local_scale（0.936 ⇒ 潛伏確認；1.024 ⇒ 回未判）
③ 然後回 (i)
```
A 線：落「resolve 進 4xx 目錄查找」那一刀（**已裁落**，§一之一百七十七），
外加那一行 `exType != 0` 的大聲門。

## 一之一百八十　「換服裝就寫死」沒重現，而缺的不是讀法的正控，是操作的正控

B 線，F 樹 `097fb4da8`（本機未推）。探針加了 `--coord-swap`（`OK_KK_COORD_SWAP`），只多一個落檔。

### 一、讀數（`F:\OpenKoikatsu\Saved\Tests\KKCoordSwap1204\Card01.coordswap.tsv`）

```
saved_coordinate 0          ⇒ c12 存的就是第 0 套
                            ⇒ **KKMakerRef1204 那次開卡沒走過 reload**
                            ⇒ 那時的 1.024 是**首次載入**的值
sex 0  exType 0  card_shapeBody0 1.14999986
before  cf_n_height 1.02399993
swap_to_1 True / loadEnd True / coordinate_now 1   ⇒ **服裝真的換了**
after   cf_n_height 1.02399993 ／ shapeBody0_now 1.14999986
同趟稍後的 bones.tsv 也是 1.02399993
```
⇒ **兩個欄位都沒變**（高度骨與 `shapeValueBody[0]` 本身）。
而那個 `saved_coordinate 0` 的一句是這筆讀數**自己帶的一個控制**（排除「先前那個 1.024
其實是 reload 後的值」）—— 值得照抄。

### 二、而「沒有一個已知會變的正控」把兩種正控混成一句

```
**讀法的正控已經存在，在 A 線手上**：
  scale = 0.84 + 0.16 × v，三張卡三個不同的 shapeBody0 → 三個不同的 cf_n_height，到 6 位
  ⇒ 這個欄位對那個輸入**是靈敏的** ⇒ 這不是「方法不靈敏」
  （而 shapeBody0 本身是直接讀那個陣列 ⇒ 它的讀法不需要正控）
**缺的是操作的正控**：
  swap_to_1 / loadEnd / coordinate_now 只證明**服裝真的換了**
  **沒有**證明那個換法走的是帶著那個寫死的那條路
  —— 那個寫死在 `ChangeCoordinateTypeAndReload` 的 **Reload** 裡，
     而探針呼叫的可能是**不 reload** 的 `ChangeCoordinateType`
```
⇒ 「沒重現」要先確認你造的那個狀態是不是那條路。不是 ⇒ 寫成
**「我造的那個狀態不是那條路」**，而不是「那條路上沒發生」。
和街區在 300 cm 按 E 觸發叫住那一條同形，**而這一次讀法的正控齊了，
於是整句話看起來像一次有效的 null 讀數。**

### 三、下一件（已派）

```
① **讀出探針 `--coord-swap` 呼叫的是哪一個 API**（一行，最便宜）
   是 ChangeCoordinateTypeAndReload ⇒ 那個寫死該跑而沒跑 ⇒ 真的要查（交 A 線重讀那個 if 的位置）
   不是                            ⇒ 這一趟量的不是那條潛伏 ⇒ 換成那一支再量一趟
② 而**遊戲裡使用者換服裝走哪一個 API** 是那條潛伏真正的條件 ⇒ 從 KK 的 UI 呼叫鏈讀出來（A 線）
③ 仍然欠著：**兩側 unity_SHAr..SHC 九個值逐值比**（(iv-b2) 的等價性，擋結案）—— 排在 (i) 之前
```
而 B 線動手前給 A 線一行時間窗、並核對 BepInEx（config 3311／plugins 510、0 不同）—— 做法對。

## 一之一百八十一　兩側的 ambient SH 逐值比完是「不同」；而第一問不是怎麼讓它相同，是我們那九個值的來源

B 線，F 樹 `32e64bf53`（本機未推）。探針加了 `--sh`。BepInEx config 3311／plugins 510，0 不同。

### 一、讀數（`F:\OpenKoikatsu\Saved\Tests\KKAmbientSH1204\Card01.sh.tsv`）

```
原作：ambient mode=Skybox intensity=1.5 lightprobes=0
  試過的兩條路：
    RenderSettings.ambientProbe        → **27 個全是 0**
      ⇒ 判「這個 getter 讀不到 Skybox 算出來的那份，**不用**」
    LightProbes.GetInterpolatedProbe（o_body_a 中心、BlendProbes）
      → **只有 L0 非零**：r 0.08247／g 0.09492／b 0.12495；L1／L2 全 0
      ⇒ **這一份就是 renderer 實際拿到的**（它明寫）
  打包成 unity_SHA* 的數（SHA.w = 0.02326／0.02678／0.03525）用的是 render pipeline 的 SH 常數，
  **而那組常數是不是 KK 內建管線用的沒對照 ⇒ 標成推** ✓
我們（KKRuntimeDisplayProfile.cpp:22-28，捏人 trilight）：
  SHAr (0, −0.0807, 0, 0.0945)
  SHAg (0, −0.0073, 0, 0.1634)
  SHAb (0,  0.1516, 0, 0.3212)
  **不寫 SHB／SHC**
⇒ 不同在兩層：① 原作**沒有方向**（L1=0），我們有
             ② 常數項不同（我們的 g、b 都大，偏藍程度也不同）
⇒ 對那 25 個部件（7/12 張的身體與臉）是**一條真的分歧**
c12 那一份除了取樣位置那一行逐字相同
```
#### 那個全 0 的處理值得記
**一個 getter 回全 0，和「這個量真的是 0」長得一模一樣** —— 而分開它的是
**換一條路讀，並說出哪一份是消費者實際拿到的**。
這是「問錯名字的『缺』和真的缺分不開」的下一層：**名字問對了，而那個 getter 不是那份資料的出口。**

### 二、而第一問不是「怎麼讓它相同」—— 這是同一天第三次同形

```
① 貼地（讀卡器把人貼地、原作 Studio 不貼地）
② Maker 前臂 ×0.92（讀卡器 clip="" 回 Maker，而 12 張參考拍在 CharaStudio）
③ 現在的 ambient：讀卡器用**捏人 trilight**，而參考拍在 **CharaStudio（Skybox 1.5）**
⇒ **兩側各自對自己的場景忠實，分歧在對照拍在哪個畫面**
```
⇒ 它被當成「要不要改產品光照」的問題上桌，而**正確的第一問是
「我們那九個值的來源是什麼」**（哪個 commit、哪一份資料、抄自哪裡）：
```
來源是 KK 捏人且有依據 ⇒ 我們對捏人忠實
                        ⇒ 那一列是**未匹配的成分（場景差）**，不是缺陷
                        ⇒ 而結案條件要麼把對照搬到捏人，要麼明寫接受這一列是場景差
來源是湊的／猜的       ⇒ 那是一條**真缺陷**
```
**一個數字沒有它的來源，和一個驗過的值長得一樣。**

### 三、裁：產品光照不動；覆寫只給對照用，而且等 ① 答完

```
照貼地與無陰影畫風那兩條先例：**搬對照，不要改產品**
  —— 改 OKApplyCharacterMakerLighting 會讓我們和「使用者在讀卡器裡看到的樣子」不一樣
「餵同一組 SH」可以做，而它產出的是一份**合成的對照**：
  「這一組是讀卡器 ＋ 餵原作 Studio 的 SH；**它不對應讀卡器的任何一個產品畫面**」
  ⇒ 要帶**正控**（餵進去之後讀回的九個值必須等於餵的那一組）、
     **拍前登記的預測**、**成分清單**（每一項「我們／對照／匹配嗎」）
⇒ 而這一切**在 ① 答完之前不要做**：若我們對捏人是忠實的，
   那一列的身分是「場景差」而不是「缺陷」，而合成對照的目的也會跟著不同
```

### 四、下一件
```
① **讀出我們那九個值的來源**（F 樹 git log／注解／文檔），一行 —— 它決定這一列的身分
② 然後回 (i)（c12 身體從衣服凸出來，不擴骨骼清單）
```
而 `--coord-swap` 那一問（呼叫的是哪一個 API）仍然欠著，順手一行。

## 一之一百八十二　操作的正控只到「呼叫了同名的 API」為止；而那個行號沒說是哪一份 decomp

B 線，F 樹（② 的讀在 `097fb4da8`／`32e64bf53` 那一批之後補出）。

### 一、② 的答案：呼叫的就是那一支

```
F:\OpenKoikatsu\Tools\GamePoseProbe\KKCardShot.cs（OK_KK_COORD_SWAP 那一段）：
  cha.ChangeCoordinateTypeAndReload((ChaFileDefine.CoordinateType)1)
  回傳 True，之後等 loadEnd
⇒ **操作的正控成立到「呼叫了同名的 API」為止**
```
而 B 線**自己拒絕**把它寫成「那條路上沒發生」，理由是：
```
「這個 API 在 **KK**（不是 KKS）裡的實作，是不是走到 ReloadAsync 裡那一行」**沒有人讀過**
而 A 線引的 `ChaControl.cs:6741` **沒有說是哪一份 decomp**
⇒ 寫成「呼叫的是那個 API、它真的換了服裝、身長沒變；
        **那個寫死該跑而沒跑，或 KK 的那一支不同，未判**」
```
⇒ 那個分寸對，而「**操作的正控只到呼叫了同名的 API 為止**」這四個字就是它的範圍。

### 二、而那個行號要標來源 —— 這一條在同一天已經有讀數支持

```
兩份 decomp：F:\Koikatsu\Koikatsu1\Koikatu\kk_decomp（KK）
              D:\KoikatuSunshinezz\kks_decomp（KKS）
A 線在別處是標的（`ChaControl.cs:226`（KKS `:241`））⇒ **它知道要標，只是 :6741 那一行沒標**
而同一天已量到兩份在這一類地方真的不同：
  exType 閘門 **KK 35／KKS 47**，差別是 **KKS 把運算元寫反**（`1 == base.exType`）
⇒ 「同名的函式在兩份裡走不走到同一行」本身就是一個要讀的問題
```
⇒ **每一個引用寫成「`<檔>:<行>`（KK）」或「（KKS）」**；兩份都讀過就兩個都寫。
這是「跨樹的指令用行號沒有意義，要按符號」的**來源側版本**，而它更容易漏：
**我們的兩棵工作樹看得見，而兩份 decomp 看起來只是「原作」。**

### 三、下一件
```
A 線（一次讀，排在那一大刀之後、不要插隊）：
  ① 確認 `ChaControl.cs:6741` 是哪一份 decomp 的行號
  ② 讀 **KK 版**的 `ChangeCoordinateTypeAndReload` → 它走不走到那個寫死
     走到 ⇒ 那個寫死該跑而沒跑 ⇒ 真的要查（我們這側的讀法已經有正控，見 §一之一百八十）
     不走到 ⇒ **那條潛伏在 KK 上不存在** ⇒ 整列關掉
B 線：
  ① **我們那九個值的來源**（一行，決定 (iv-b2) 那一列是場景差還是缺陷）—— 仍然欠著
  ② 然後回 (i)
```
而 ① 的「能不能餵同一組」已裁：**產品光照不動，而覆寫等來源那一問**（§一之一百八十一）。

## 一之一百八十三　那個二分少了第三支：來源有標注、依據不在手上

B 線，F 樹。協調者問「那九個 ambient SH 值的來源是什麼」並給了兩支
（KK 捏人實測 ⇒ 忠實／湊的 ⇒ 真缺陷），**而答案是第三支。**

### 一、來源被標成實測，而依據拿不到

```
注解：KKRuntimeDisplayProfile.cpp:20
      `// CustomScene trilight, Saved/ShaderDxbc/runtime_maker_lighting.txt.`
      KKPreviewActor.cpp:2764-2767「Maker CustomScene's measured interpolated light probe
        is blue above, neutral below, and identical in the four horizontal directions …
        Values come from runtime_maker_lighting.txt」
⇒ 來源被標成「**原作捏人場景實測的 interpolated light probe**」，**不是湊的**
而依據拿不到：
  ① Saved/ShaderDxbc/runtime_maker_lighting.txt 在 **F／C／E 三棵樹都不存在**（Saved 不進版控）
  ② `git log -S "0.08806409"` 與 `-L` **只到 a4f2c5fd1（2026-10-20）**
     —— 那是 **11-04 改寫歷史後的整包導入** ⇒ 原提交看不到
  ③ **是 KK 還是 KKS 的捏人也沒寫**，而專案主線歷史上是 KKS
⇒ 判「**來源有標注、依據不在手上**」，兩支都判不進 —— **收下**
```
⇒ **2026-11-04 的歷史改寫把那之前的來源追溯整個切斷了**：任何「這個值是哪來的」
在那之前，`git log -S` 一律停在那個整包導入 ⇒ **全專案的性質，不是這一條的特例。**

### 二、而「描述和數字形狀一致」不是來源的證據 —— 它自己寫了

```
注解說「上藍、下中性、四水平方向相同」，而那九個值的 L1 **只有 y 分量**、x 與 z 為 0 ⇒ 對得上
而 B 線寫下：「**這只說明數字和描述一致，證明不了來源**」
```
⇒ 和「一個名字是線索，不是證據」同族，而這裡是**一句描述**。

### 三、而那個 `Saved/` 引用是一個死指標 —— 這條規矩第二次發作

```
第一次：REFERENCE.md 與 arm_segments.tsv 都在 Saved/（§一之…「不進版控的讀數
        要有一個進得了版控的落點」）
這一次：注解引用的那份實測資料在三棵樹都沒有
⇒ 升級：**注解引用 Saved/ 的檔案時，關鍵數值或摘要要同時寫進注解本身或 Docs/**
⇒ 而這九個值被重新讀出來之後，**連同「哪一代、怎麼讀的」寫進 Docs/**
```

### 四、(iv-b2) 那一列現在的狀態（三句，不要併）

```
是成分：25/267，含 **7/12 張的身體與臉**（量到）
兩側不同：原作只有 L0（r 0.08247／g 0.09492／b 0.12495），我們帶 L1（量到）
我們那一側對不對：**未判** —— 來源有標注而依據不在手上
⇒ **仍然擋結案**，而擋的理由從「等價性未量」換成
   「**等價性量到不同，而我們那一側的授權值無法核對**」
```

### 五、裁：那個捏人探針要做，而**讀 KK**；三支事前登記

```
值得做：它把那九個值從「有標注、依據不在手上」變成讀數，而那是結案條件的承重項
讀哪一代：**KK**
  理由：這條線的結案條件是「12 張卡在讀卡器裡與 **KK 原作**同機位正交投影下」
        而注解沒寫是哪一代、專案主線歷史上是 KKS
        ⇒ 那九個值**很可能是 KKS 的捏人值**，而我們現在要對的是 KK
事前登記三支：
  KK 捏人 ＝ 我們的九個值        ⇒ 我們對 KK 捏人忠實（並順帶證明兩代捏人相同）
  KK 不同、而 **KKS 捏人 ＝ 我們** ⇒ **我們抄了另一代** —— 一條具體的缺陷
  KK 不同、KKS 也不同            ⇒ 那九個值的來源連 KKS 都對不上 ⇒ 更可疑
⇒ 第一趟只讀 KK；落到第二、三支才讀 KKS
```
#### 次序
```
B 線現在回 **(i)**（c12 身體從衣服凸出來）—— 那一列已經推遲多輪而成因沒人查過，先做它
捏人探針排在 (i) 之後（它要新寫一段，不是一行；而 (iv-b2) 的狀態已經清楚，不會因為晚一輪變糟）
```

## 一之一百八十四　(i) 的第一個讀數：衣服是完整的；而「本來就不配」要先問原作用的是不是同一個網格

B 線，F 樹。證據在 `F:\OpenKoikatsu\Saved\Tests\C12Bulge1204\`。

### 一、讀數：凸出的是身體網格本身，衣服完整

```
部件清單（ok.Debug.DumpParts，**活著的 actor**）：
  o_body_a、臉部各件、5 束頭髮、o_shorts_a、鞋、o_inner_a、o_top_jacket01_a、o_emblem_01_a
  ⇒ **沒有獨立的生殖器部件（沒有 o_dankon）**
  ⇒ 外套下方那團圓形肉色**只能是 o_body_a**
ok.Debug.HideParts o_body_a（hide_body.png）：
  外套完整、**沒有洞**，襯衫下擺露在外套下方，**和原作 KKMakerRef1204 Card12.shot-torso.png 一致**
⇒ 身體從「襯衫＋外套」前面穿出來 ⇒ **「衣服缺件」這個方向劃掉**
⇒ 差的是腹部這一帶**身體與衣服的相對深度**：身體太前，或衣服沒跟著身體變形
```
#### 兩處做法值得照抄
```
① 部件清單取的是**缺席**的主張（「沒有 o_dankon」）
   —— 「一份 dump 同時列出好幾個 actor 時，缺席的主張對混合是穩健的」⇒ 它取了穩健的那一側
② HideParts 的範圍對：這一問是「衣服有沒有缺件」，而藏身體正好只拿掉身體
   （對比 12-02 那次 HideParts o_panst_00_a,o_body_a 連膝蓋與大腿一起不見，
    而結論被寫成襪子的事）
```

### 二、而它提的 (b) 要先驗最笨的那個前提

```
它的候選：c12 的男版身體是 KKS 的 uncensor 身體（bp.sac_* 一類）、而衣服按 KK 男體做的
          ⇒ **身體網格和衣服本來就不配**，不是我們的變形錯
那聽起來完全合理（真的是兩個不同來源的資產）
**而原作的 c12 不凸出**
⇒ 第一問不是去量深度差，是**兩半讀**：
   我們掛的是哪個身體（GUID／mesh 名）／**原作掛的是哪個身體**
   —— 後者在已有的 Card12.parts.tsv 裡，**免費**
```
```
相同 ⇒ 原作用同一個網格而不凸出 ⇒ 「本來就不配」**按構造死** ⇒ 是我們的變形錯
不同 ⇒ **我們掛錯了身體** ⇒ 一條具體的缺陷（和 A 線主線「女卡被掛 KKS uncensor 身體」同族）
```
⇒ **那個候選的危險是它會吃掉一條真缺陷**：一旦寫成「本來就不配」，
深度差就變成預期的，而沒有人會再去量我們的變形。

### 三、它提的 (a)（深度差）排在後面
```
o_body_a 與 o_inner_a 在腹部同一處的深度差 —— **只有在「兩側同一個身體」時才需要**，
而那時它才是「量我們的變形錯在哪」
```

### 四、下一件
```
① 兩半讀：我們的身體 GUID／mesh 名 ＋ 原作的（parts.tsv，免費）
② 相同 ⇒ (a) 深度差；不同 ⇒ 立案「掛錯身體」並交 A 線（它的主線）
③ 捏人 --sh 探針（§一之一百八十三 已裁：讀 KK、三支登記）排最後
```

## 一之一百八十五　(i) 的成因：我們解析不了「隨機身體」而退回原版男體 —— 而那個退回「成功」了

B 線，F 樹 `023c88bad`（本機未推）。那個「兩半讀」落在**不同**那一支。

### 一、讀數（尺先校準）

```
尺在 c01 校準：我們 body.obj **9048**、原作 o_body_a **9048** ⇒ 相同
              ⇒ 那把尺（頂點數）是活的、而且兩側可比
c12：我們 **6823**、原作 **8302**
     （原作路徑 p_cm_body_00/…/o_body_a，材質 cf_m_body|KKUTS）
而 ok-extract 自己印的三行說出為什麼：
  `card body guid is the mosaic default; using the installed uncensor`
  `UncensorSelector Random body choice is unresolved; keeping base mesh`
  `skinned o_body_a nv=6823`
⇒ 這個 KK 安裝的 UncensorSelector 對這張卡走**隨機身體**；
  原作選到一個 8302 頂點的身體，我們解析不了 ⇒ **退回原版男體**；
  衣服照原作那個身體穿 ⇒ **原版男體從前面穿出來**
⇒ 「本來就不配」那一支**不必寫**：原作那個 8302 的身體穿這套衣服**不凸出**
```
⇒ **(i) 的成因定住：我們掛錯了身體。** 而 (a) 深度差不需要做。

### 二、而那個退回「成功」了 —— 所以它在缺 GUID 清單上看不見

```
我們**知道**它走隨機身體、**也知道自己解析不了**，然後退回原版男體
⇒ **我們知道自己解析不了，而那個知識沒有到使用者面前，因為退回「成功」了**
⇒ 和「一條『我們少問了一次』的缺陷在缺 GUID 清單上和完好的開卡長得一樣」是同一條的兩面：
   **那一面是我們沒問，這一面是我們問了、答不出、而退回把它蓋掉**
⇒ 一個 fallback 的成功要問它**產生的結果對不對**，不只問它有沒有 crash；
  而「我們解析不了」要進**使用者看得到的那份清單**（結案條件的另一半正是那份清單）
```

### 三、而那個「隨機」要先讀它是不是真的隨機 —— 這個分流決定這一列的身分

```
deterministic（按卡片 hash／seed）⇒ **我們可以照做** ⇒ 一條可修的缺陷
真隨機                            ⇒ **原作自己每次開卡也不同** ⇒ 我們不可能逐卡對上
                                     ⇒ 那一列變成**排除項候選**，而守門跟著換：
                                        從「選到**同一個**身體」
                                        變成「選到**一個有效的**身體，而不是退回原版男體」
```
⇒ 比「原作這一次選到哪一個」更根本，而且更便宜（讀 decomp，不必跑遊戲）
—— 「先問那個機制是什麼，再談它會不會造成症狀」。

### 四、分派

```
A 線（ok-extract／decomp，排在那一大刀之後）：
  ① 讀 **KK** 的 UncensorSelector Random 按什麼決定（decomp，標明是哪一份）
     —— 它決定這一列是「可修」還是「按設計不可對」
  ② 這個 `Random body choice is unresolved` **有沒有進**讀卡器的「缺的 GUID」清單？
     沒有 ⇒ 使用者看到身體穿出衣服而沒有任何提示 ⇒ 直接碰結案條件的另一半
B 線（**要做**，一趟 KK）：
  ③ 探針讀回 UncensorSelector controller 選到的 **body GUID**
     —— 無論 ① 落哪一支都有用：它給出一個**具體的身體**，
        而「換成那個身體後凸出就消失」是這一刀的守門
  ④ 捏人 `--sh` 探針（讀 KK、三支登記）—— 同一趟 KK 裡做；
     兩個讀若落在不同場景就分兩段，但不要分兩趟
```
而 `parts.tsv` 的 `p_cm_body_00` **只是 prefab 名，不是身分** —— 它明寫了，身體的 GUID 仍然未讀。

## 一之一百八十六　那一刀的範圍是兩個入口、11 個呼叫點；而第二個入口連 miss 診斷都沒有

A 線。四個落刀前問題全部答完，① 的單射性正控也落了（含四條反面臂）。

### 一、(a) 完整分母：27 對，而且正控在同一趟裡

```
cat 420  7 張（c01 c03 c05 c06 c07 c10 c11；id 4／400／7427／7427／7427／400／7426）
cat 410  10 張（EyeHiUpTex）     cat 411  10 張（EyeHiDownTex）
c08、c12 一對都沒有
⇒ **27 對**（卡 × 分類）同時「卡片 resolve 裡有」＋「查找拿不到」；**27/27 都有 resolve，0 對是沒記**
正控：`402 405 406 407 408 409 412 414 423` 走 face_detail_entry_for_property
      （**會先問 resolve**）⇒ 12 張上**一次都沒 miss**
      而不問 resolve 的 420／410／411 miss 7~10 張
⇒ 「這條路看不到 mod 的列」**不是推論，是兩組分類的對照**
```
⇒ **而 410／411（眼睛高光）比 420 大：10/12 張拿不到，而沒有人回報過它**
—— 正是「沒有缺 mod，而某個東西不見了」那一層。**一條沒有人回報的缺陷比有人回報的那一條大。**

### 二、(b) 協調者的問法預設了一張不存在的表

```
我問「mods_index.db 裡有沒有 cat 420 的 mod 列」
而那個索引的表是 archive／guid／override／migration／uncensor
  ⇒ **根本沒有「分類／id 的列」這種表**
它答的是「這個 GUID 在哪個 zipmod」，而列要從那個 zipmod 自己的 list/ 讀
現成的鏈就是 433 那一支（material_editor.rs:285-292）：
  guid_path(guid_index, mod_id) → zipmod_catalog(zip) → get_slot(cat, slot, local_slot)
⇒ **每開一張卡多做的點查詢是 0**：guid_index 在 extract.rs:3305-3314 就只按卡片的 resolve 建好了，
  這一刀只是**去讀它**；多出來的是「每個命中的分類多開一個 zipmod 的 list」
  （上限 27，zipmod_catalog 有 memo）⇒ **硬規定不受影響**
```
⇒ **一個問題的預設也是一個未經量測的假設** —— 照字面回「沒有」會被讀成「這條路不可行」。

### 三、(c) 不是舊答案，是**沒有答案** —— 而後果不同

```
被錄的是**按 bundle 位元為鍵的原語**（memo_bytes：text_assets、legacy_named_png…）
而「(cat,id) 落在哪一列」是這些原語**之上的邏輯**，自己不是一條被錄的查詢
⇒ **原作卡**（那 12 張）：改完立刻生效，**不必刷庫**
⇒ **OK 卡**：這一刀讓開卡問一個它從來沒問過的問題 ⇒ 卡內 pack 沒有那條記錄
             ⇒ okLt 答不出 ⇒ **reseal 封不了，要 remake**
SESSION_CACHE_REVISION（oklib.rs:1626，現 52）→ **53**，並反面測試（暖讀也要是新的）
.ok_cache.sqlite 以 zip＋main_ab 為鍵 ⇒ 換列即換鍵，不會命中舊值
```
#### 而協調者裁一條：那個新查詢在 OK 卡上**必須是可選的**
```
「程式修好了、庫錄著舊答案」那一支是**刷庫**；這一支是**既有資產開不了** ⇒ 後果完全不同
⇒ **答不出就退回今天的行為**（拿不到那張貼圖＝今天），不要做成必答
⇒ 守門：**拿一張今天的 OK 卡，改完之後還是開得了**；反面測試是做成必答 ⇒ 那張卡打不開
⇒ 新轉的卡會錄那個答案 ⇒ **舊卡＝今天的行為（降級）、新卡＝正確，而不必 remake 任何東西**
```

### 四、(d) 範圍比協調者的定價大一倍，而第二個入口是個洞

```
入口一 load_catalog_png/_allow0 → 都轉進 _ab，選列在 catalog_textures.rs:743 一行
  呼叫點 **7 個**（不是 6）：extract.rs:830/836（420 ×2）、head_body.rs:507（410）/521（411）、
                            face_texture.rs:529（403）/561（415，OK_MOLE 後）、
                            catalog_textures.rs:21（431 emblem）
  **有** catalog miss 診斷 ⇒ (a) 是量到的
入口二 load_catalog_display_texture（catalog_textures.rs:866）：
  extract.rs:990（423）/1000（424）、clothes_texture.rs:1393（403 ＋ 401）
  同樣不問 resolve，**而它的 miss 路徑是 `get(cat,id).or_else(...)?` —— 一行 log 都沒有**
  ⇒ **12 張上「423/424/401 沒 miss」不是讀數，是儀器沒裝在那條路上**
```
⇒ **範圍是兩個入口、11 個呼叫點**，而 (a) 那 27 對只涵蓋入口一。
#### 裁：兩個入口都做，入口二**先補診斷再改**
```
砍掉入口二 ⇒ 423/424/401 留成另一條，**而那一條的分母是未知的**（儀器沒裝）
           ⇒ 它會變成一條「狀態不明」的列
而補診斷很便宜（一行 log），且它**先把分母量出來** ⇒ 落完刀才說得出修了幾列
```

### 五、守門（它寫的三道我收，加一條）

```
純函數：給 resolve 表與原始 id，查找必須先問 resolve
game oracle：c10 的 420 id=400 經 resolve 查到實際的列
  活性憑據（它自己寫的，**雙向**）：同一趟裡 412 這類已經 resolve-aware 的分類**不可以 miss**，
  而 **420 必須從 miss 變成命中**
源碼掃描：**兩個入口的每一個呼叫點**都帶 resolve，分母 `calls >= 11`，
  兩條反面臂 ＋ **解析不到就 FAILED**
**＋ 協調者加的第四道：舊 OK 卡改完還開得了**（反面：做成必答 ⇒ 打不開）
```

### 六、① 的單射性正控（正面，今天最完整的一套）

```
sex=1 bones=597、sex=0 bones=600
兩臂 0.60 → 0.3484678、1.15 → 0.3812298、ratio **1.0940173**
  （預期 (0.84+0.16×1.15)/(0.84+0.16×0.6) = 1.0940170）
而**男女兩臂逐位相同**，因為身體 shape key 只有一份（oo_base 的 cf_anmShapeBody）、兩個 rest 共用
⇒ 那個相同是**預期的** —— **而它之所以是一筆讀數，只因為骨數 597/600 不同**，
  證明男臂真的載了 p_cm_body_00 的 rest
⇒ 沒有那個計數，「男性身體相同」和「**性別開關是 no-op**」長得一模一樣
四條反面臂全部 EXIT=101：單射斷言沒牙（兩值都 0.6）／比值斷言沒牙（expected 改 1.0）／
  性別開關 no-op（男臂拿女性 rest ⇒ 報「both loaded a 597-bone body」）／
  **男性 rest 缺席被跳過（過濾成 None ⇒ FAILED 而不是通過）**
```
⇒ 「一個開關要有兩側的控制」的下一層：**當「兩側相同」本身就是預期的結果時，
那個開關的活性證明必須來自另一個量。**

## 一之一百八十七　c12 的成因不是隨機，是我們把卡片明寫的值當成「沒指定」

B 線，F 樹 `3ae6e5f15`（本機未推）。一趟 KK 兩個讀都拿到了。

### 一、① 成因完全變了 —— 而上一輪的成因是照 log 字面接受的

```
c12 卡片的擴展資料：**BodyGUID=Default.Body.Female**、BallsGUID=bp.balls.color_match、
                    DisplayPenis/Balls=True
KK 設定 Genderbender Allowed=true ⇒ UncensorSelector.cs:157 **不會**因性別不符丟掉它
⇒ 原作 resolve 的就是 Default.Body.Female（Sex=1、p_cf_body_00）、o_body_a **8302**
  （和 Studio 那一趟逐值一致）
我們：**mods.rs:1646 把卡片明寫的 Default.Body.* 當成「沒指定」**
      ⇒ 改走男性設定的 Random ⇒ 解析不了 ⇒ 退回原版男體 **6823**
```
⇒ **那行 `card body guid is the mosaic default` 就是那個誤讀本身。**
協調者與 B 線上一輪**都照字面接受了它**，把成因定成「我們解析不了隨機身體」。
⇒ **一行 log 可以忠實地報告一個錯誤的判斷**：它完全正確地說出程式在想什麼，而程式想錯了
—— 比印錯值、印舊值、印常數都難發現，因為那一行**沒有任何地方印錯**。
做法：**一行 log 報告的是一個判斷時，要去讀那個判斷的輸入**（這裡是卡片的擴展資料）。

#### 修法歸 A 線
```
卡片明寫 Default.Body.Female/Male 時**照用**（Genderbender 開，或在 Studio 裡），
**不要改走設定**
```

### 二、而「Random」是確定的，而那條 fallback 在這個安裝裡恰好對

```
種子 ＝ birthDay + personality + (int)(voicePitch*100)，System.Random(seed).Next(n)
  ⇒ **確定的**（我派給 A 線的那一問，B 線順手答了 ⇒ 「可修」那一支）
而這個安裝 41 個身體裡**男體只有兩個、都是 AllowRandom=False**
  ⇒ 男卡的 GetRandomBody 兩次都回 null ⇒ Default.Body.Male
⇒ **在這個安裝裡男卡走 Random 恆等於原版男體**
  ⇒ 我們那條 fallback **在這一支恰好對**，而 **c12 只是不該走這一支**
```
⇒ 「結果對而產生它的機制是缺陷」的**鏡像**：這裡 **fallback 的行為對，而被導向它是錯的**。
⇒ 「恰好對」要帶條件：**別的安裝裝了可 random 的男體就會不同。**

### 三、而同一把尺給了一個交叉驗證

```
12 張卡的 BodyGUID：**9 張有區塊，c01/c07/c08 是 none**
⇒ 和 A 線的 fallback=0 清單**一致** ⇒ 兩條線各自的讀數對上
```

### 四、② KK 捏人 SH：和我們的九個值不同 —— 而那個「大 4~5 倍」要先確認同層

```
（事前登記 Saved/Tests/KKMakerSH1204.prereg.txt）
KK 捏人：**ambient mode = Flat 1.3**（CharaStudio 是 Skybox 1.5 ⇒ **兩個場景本來就不同**）
  interpolated 只有 L0：r **0.02094**、g **0.03210**、b **0.07036**；L1、L2 是 0
  載卡前後逐位相同
  `ambientProbe` getter 在 **Unity 5.6 讀出垃圾**（NaN、6.5E+25）⇒ 不用
我們：SHA.w = 0.0945／0.1634／0.3212，**還有 L1**
⇒ 不同 ⇒ **登記的第二支前半**；KKS 捏人沒讀，「另一代」仍是候選
```
#### 協調者加兩件
```
(a) **「大 4~5 倍」可能是跨層的比較**：它給的是 interpolated **L0**（打包前），
    而我們的 SHA.w 是**打包後**；CharaStudio 那一趟它算過打包值
    （SHA.w = 0.02326／0.02678／0.03525，而且**標成推**，因為那組 SH 常數沒對照）
    ⇒ 把 KK 捏人的 L0 用**同一套算法**打包，再和我們的 SHA.w 比 —— 那才是同層，而且免費
(b) 而**單一常數因子那個最便宜的解釋可以先算掉**：
    0.0945/0.02094 = **4.513**、0.1634/0.03210 = **5.090**、0.3212/0.07036 = **4.565**
    ⇒ 三個比值不是同一個數（g 偏離約 **12%**）⇒ **不只是一個歸一化因子**
    —— 但這個算術本身也跨層，所以 (a) 先做
```

### 五、副作用照實報 —— 而那個前提沒有被滿足

```
第一次跑 Koikatu.exe 本體那一趟（因為誤讀 LoadFileLimited 恆為 false 的回傳值而作廢）：
  BepInEx/config **新增 4 個、改寫 11 個 cfg**
  而 runner **只留記憶體快照、沒有檔案備份** ⇒ **改寫前的內容還原不了**
  清單在 Saved/Tests/KKMakerSH1204/bepinex_compare.txt
第二趟只差 screenshotmanager.cfg 一個；plugins 兩趟都是 0 differ
```
⇒ 先前放行「跑原作本體」的前提是「**跑前備份 ＋ 跑後逐字比**」，
而記憶體快照只滿足**後半** ⇒ **runner 要把 config 複製到一個備份目錄**；
在那之前，跑本體前自己先複製一份。
（B 線照實報了這個副作用 —— 那是對的那一半。）

### 六、下一件
```
A 線：修 mods.rs:1646（卡片明寫 Default.Body.* 時照用）——**排在那一大刀之後**
      而我派給它的「Random 是不是真的隨機」已由 B 線答掉（確定的）⇒ 那一問撤下
B 線：(a) 把 KK 捏人的 L0 用同一套算法打包，再和我們的 SHA.w 比（同層，免費）
      (b) 讀 **KKS 捏人**（登記的第二支後半）—— 相同 ⇒ **我們抄了另一代**；不同 ⇒ 來源更可疑
      (c) runner 加「跑前把 config 複製到備份目錄」
```

## 一之一百八十八　那九個值逐位是 KKS 捏人的 raw 係數；而第二件疊在同一組數字上：打包少乘常數

B 線，F 樹 `fdbb7418e`（本機未推）。隊列三件都做完。

### 一、(b) 落在 B1：**我們抄的是 KKS 捏人**（讀數，不是推論）

```
KKS 本體男捏人（Trilight 1.3）的 interpolated **raw** 係數：
  r = 0.08806409, -0.080715, 0,0,0,0, -0.00642186031, 0, -0.0192655753（g、b 同理）
**前 7 項和 KKRuntimeDisplayProfile.cpp:22-24 的 21 個數逐位相同**
正控：固定點 (0,0.9,0)、renderer=null 的讀和身體那一讀逐位相同
  ⇒ ambient 不隨角色變（這也是「KKS 不收 KK 卡、那一讀在 KKS 預設角色上做」為什麼無妨）
```
⇒ **那個注解（「CustomScene trilight 實測」）是對的，只是哪一代沒寫，而它是 KKS。**
⇒ 登記的第二支成立：**我們抄了另一代**；而 KK 捏人是 **Flat 1.3、只有 L0**。

### 二、而第二件疊在同一組數字上：打包少乘頻帶常數（推，待驗）

```
那些是 **raw 係數**，而 Pack (C3,C1,C2,C0-C6) **沒乘頻帶常數**（0.282095、−0.325735…）
⇒ **等於拿 raw 當已打包值用**
按常數正確打包：SHAr = (0, 0.0263, 0, 0.0253)…
我們送出：         (0, −0.0807, 0, 0.0945)
⇒ **L0 約 3.7 倍／L1 反號／SHB・SHC 根本沒送（而 KKUTS 讀它們）**
```
⇒ **即使抄對了代，那個打包也是錯的** —— 兩件分開修、分開守門。
而 B 線明寫「『渲染管線常數＝Unity 內建打包常數』是我推的，要在 KKS 裡**讀回一個 renderer
實際拿到的 `unity_SHAr`** 才能定」⇒ **那一讀是決定性的，在它之前不要改打包。**

### 三、(a) 同層比：現在有解釋

```
KK 捏人 L0 打包後 SHA.w = 0.005908／0.009056／0.019848
我們                      0.094486／0.163385／0.321187
比值 **15.99／18.04／16.18**（形狀和跨層那組相同，g 仍偏約 12%）
解釋：**兩個場景不同（Flat vs Trilight）＋ 少乘常數**
```
⇒ 那 12% 的殘餘在**打包修好之後要重量**，不要現在替它配機制。

#### 而 `ambientProbe` 的棄用現在有讀數依據
```
那個 getter 在 **KK Flat** 與 **KKS Trilight** 兩種環境光下讀出**逐位相同的 27 個數**
⇒ **兩個已知不同的輸入給出逐位相同的輸出 ⇒ 那條讀取路徑沒有在量任何東西**
⇒ 棄用的理由從「讀出垃圾」升級成一筆讀數
```

### 四、(c) runner 備份：完整的一套

```
開遊戲前把 BepInEx/config **逐檔複製**到 <run>/bepinex_config_backup，逐字比對，**不同就不啟動**
反面測試 `--selftest-backup`：毒化 1 個位元組 ⇒ **只報那一個檔**；備份資料夾已存在 ⇒ **拒絕**
KKS 兩趟各改寫 2 個 cfg，**已從備份還原**，整個 config **588/588 與跑前逐字相同**
```
⇒ 備份、比對、不同就不啟動、反面兩臂、**而且實際還原了**，並帶分母。
先前放行「跑原作本體」的那個前提（跑前備份 ＋ 跑後逐字比）**現在真的成立了。**

### 五、而 (iv-b2) 那一列要拆成兩列

```
列 A（**缺陷，可修**）：**讀卡器的捏人光只有 KKS 一代**
  —— 專案主線是 KKS，而 KK 支援是新的 ⇒ **歷史產物，不是刻意的美術方向**
  （對比無陰影畫風：那個有文件 a4f2c5fd1、是刻意的 ⇒ 排除項）
  ⇒ **擋結案，而且可修**：KK 捏人的值已經在手上（Flat 1.3、L0 only）
     ⇒ 修法是一個**按卡片來源代的分支**
列 B（**缺陷，待一讀**）：**打包少乘頻帶常數**（L0 約 3.7 倍／L1 反號／SHB・SHC 沒送）
  ⇒ 不管模擬哪一代都該修，而**先要那個 `unity_SHAr` 的讀回**
```
⇒ **不要把「我們還沒做」寫成「我們刻意如此」** —— 兩者在畫面上長得一樣，而只有前者該被修。

### 六、下一件
```
B 線：① **在 KKS 裡讀回一個 renderer 實際拿到的 `unity_SHAr`**（決定性）
         相同 ⇒ 我們的打包對、那個推論錯 ⇒ 列 B 關掉
         不同 ⇒ 列 B 成立，而三件（L0 倍數／L1 符號／SHB・SHC 缺）各自量到
      ② 在那之前**不要改打包**（它是產品光照，改它要先有讀數）
      ③ 列 A 的修法（按來源代選光照）排在 ① 之後 —— 它會改產品畫面 ⇒ 要守門與證據包
沒讀成的照實報 ✓：第一趟 KKS 拿著被換掉的 chaCtrl 引用 ⇒ 作廢重跑；
  KKS 不收 KK 卡（c12 LoadCharaFile false）；KKS 的 uncensor 沒讀（不需要）
```

## 一之一百八十九　那一讀回來是反方向：打包是對的 —— 而我帳上那三件裡只有一件是量到的

B 線，F 樹 `497864e61`（本機未推）。那個決定性的讀回做了，**結果和它自己的推論相反**。

### 一、怎麼讀的 —— 用一個已知的方程式把 GPU 拿到的值解出來

```
KKS 捏人裡放一塊 Legacy Shaders/Diffuse 的白 quad
  —— Lambert 在沒有燈時只剩 Albedo × ShadeSH9(n)
法線 ±x ±y ±z 各正面拍一次 → 浮點 RT ⇒ **從六個像素解出 GPU 實際用的
  SHA.xyzw／SHB.z／SHC**
拍的時候燈與霧暫時關掉，**拍完還原（lights=2）**
事前登記：Saved/Tests/KKSSHRender1204（prereg 追加登記 2）
```
三道正控各守一樣：**Unity 自己的 `SphericalHarmonicsL2.Evaluate` 在六向與像素差 ≤3e-7**
（尺對）、**8×8 每格相同**（空間均勻）、**±y 差很多**（L1 真的看得見）。

### 二、讀數（r 通道）

```
measured ：SHA = (0, **−0.08071504**, 0, **0.09448597**)，SHB.z = SHC = **−0.0192656**
「raw」預測（照我們的 Pack，不乘常數）：(0, −0.080715, 0, 0.09448595) ⇒ **對到第 7 位**
「banded」預測（乘頻帶常數）：L1 = **+0.0263** ⇒ **連符號都錯**
```
⇒ **Unity 的 `SphericalHarmonicsL2` 結構裡本來就是乘過常數的值**
⇒ **列 B 的兩腿（L0 ×3.7、L1 反號）關掉；我們的打包是對的。**

### 三、而我帳上那三件裡只有一件是量到的 —— 撤回並分層

```
§一之一百八十八 寫的：「⇒ **L0 約 3.7 倍、L1 反號、而 SHB／SHC 根本沒送**」
  前兩件：**推**（B 線明寫「那個常數對應是我推的」）⇒ 現在**整個不存在**
  第三件：**量到**（SHB.z／SHC 在同一趟被解出來）⇒ **照樣成立**
```
⇒ **報的人標了「推」還不夠，收的人要把那個標籤一起搬過去。**
把一個標了推的子句和一個讀數寫進同一個 `⇒` 之後，**沒有讀者分得開它們**。
而這一筆的正面效果正是它救回來的那一半：**三件裡只有被量到的那一件活下來。**

### 四、而那個候選的死亡要把它曾經解釋的觀察還原成「沒有歸因」

```
同層比那組（比值 15.99／18.04／16.18）的解釋原本是「兩個場景不同 ＋ 少乘常數」
⇒ **少乘常數那一半作廢** ⇒ **g 偏 12% 回到未解釋**，只剩「Flat vs Trilight」
```
⇒ 不要替它配機制。

### 五、仍成立的那一腿 —— 而它兩端只量到一端

```
量到（Unity 側）：Unity 上傳**非零**的 SHB.z／SHC（r −0.0193、g +0.0132、b −0.0011）
未量（UE 側） ：`KKRuntimeSharedMaterial.cpp:413-418` 的注解說未設時「keep zero defaults」
                 —— **那是讀程式得來的，沒有讀回**
⇒ 後果：讀 SHB／SHC 的配方（KKUTS 等）在 **±z 方向 r 少減約 L0 的 20%**
修法（**先不動**）：Pack 同時送 SHB=(c4, c5, 3·c6, c7)、SHC=c8 —— 會改產品畫面
```
⇒ **兩棵樹各量一端接不成一條鏈**：這一腿要在**同一側**把「UE 實際送進 cbuffer 的 SHB／SHC」
量出來，和 Unity 的那三個數並排，**兩端對上才叫定位**。

### 六、下一件

```
B 線：① **UE 側讀回**送進 cbuffer 的 SHB／SHC（是不是真的 0）—— 那一腿的另一端
         在它之前**不要改 Pack**
      ② 那一腿帶分母：25/267 那組裡**讀 SHB／SHC 的部件有幾個**（KKUTS／KKUSS／Koikano／IBL）
      ③ 列 A（按卡片來源代選光照）—— 會改產品畫面 ⇒ 守門與證據包
g 偏 12%：**回到未解釋**，不配機制
BepInEx：跑前 588/0 differ、跑後改寫的 2 個已還原、588/588 逐字相同 ✓；KKS 已停 ✓
```

## 一之一百九十　那一刀的歸因被它自己的 oracle 翻掉 —— 而那個歸因是我從一個誤讀的 id 推出來的

A 線，E 樹（驗證鏈在跑，commit 待回報）。刀落了，**第一趟 oracle 就翻掉它的歸因**。

### 一、讀數：那 27 對不是「我們少問了一次」，是**那些 mod 根本沒裝**

```
c10 cat 420 的 resolve：guid=8_pack_skin slot=400 local=100008790
  guid_path(...) ⇒ 這個 KK 安裝裡**沒有**這個 archive
**12 張 × 每一個 4xx resolve：`installed=false`，一個都沒有**
分母（證明 find_guids 活著）：c06 的 20 個 wanted GUID 找到 1、c07 的 4 個找到 1，其餘 0/16~0/19
而這個 KK 安裝的 mods/ 只有 **86** 個 zipmod，再掃一趟：**沒有一個帶 4xx 的 list 列**
```
⇒ **原作在這台機器上也解析不了它們。**

### 二、而那個歸因是我的 —— 一個低號的 mod id 和一個原版 id 長得一模一樣

```
我寫的：「原版只有 [0,1,2,3]，而查不到的裡面有 c01 的 **id=4** ⇒ **4 和 2、3 同一個範圍**
         ⇒ 清單裡有 4 而我們查不到 ⇒ **我們的查找壞了，而且它連原版都漏**」
實際：  **id=4 是一個被 Sideloader 寫進卡片的 mod id**，查不到是因為**那個 mod 沒裝**
       ⇒ 「同一個範圍」那句話只是在說「4 這個數字很小」
```
⇒ **第一問不是「這個 id 落在哪個範圍」，是「這個 id 在卡片的 resolve 裡嗎」** —— 一行、免費。
**範圍是猜的，resolve 是寫在卡片裡的。**

### 三、帳分三層

```
**刀對**：mod 裝著時原作就是這樣找的（共用落點、11 個呼叫點、0 次額外點查詢、revision 52→53）
**歸因錯**：協調者的（上面那一段）
**症狀回到未判**：那一刀**在這 12 張上是 no-op**
  ⇒ A 線自己寫下「它結案的是機制，不是那 27 對的症狀」—— 對的那一半
順帶：B 線 410/411 的「兩側一致」從推變成**有機制的**（原作也沒裝、也退回了）
```

### 四、而真正的分歧往下移了一層 —— 這是 (iii)，我裁：**做，而且它是這條線的主刀**

```
原作：`UniversalAutoResolver` 把 id 換成 **99999999** ⇒ `SetTexture(prop, null)`（三支，逐行引過）
我們：**保留同號的原版列** ⇒ **原作什麼都不畫，而我們畫了一張原版貼圖**
我們只對 **412／423** 重放了那三支；**420／410／411／403／415／431／401／424 沒有**
```
⇒ 結案條件寫的是「缺件要**與原作在同樣缺 mod 時一致**」⇒ **它在範圍內，而且正中那一條。**

#### 守門（四道，缺一不可）
```
① **範圍是推導出來的，不是挑出來的**：整張重跑、和上一版逐列比，
   差異量到幾對就是幾對（12 張 × 每個 (cat,id) 從「代入原版列」變成「null」的清單）
② **方向**：至少一張會變的卡，原尺寸 A/B ＋ 和原作同機位正交投影比
   ⇒ 必須是**朝向**原作（不是「變了」）
③ **反面臂不可以是 UNCOVERED**：mod 裝著時**不可以**變 null
   —— 這棵樹 86 個 archive、0 個有 4xx 列 ⇒ **用一個合成的 fixture**（手做一個帶 4xx 列的 zipmod）
   「不可達」在 cargo 裡是可達的，成本接近零 ⇒ **不造就是一條寫了沒驗的刀**
④ **既有 OK 卡照樣開得了**（新問題必須可選、答不出退回今天的行為），反面測試：做成必答 ⇒ 那張卡打不開
```

### 五、而這和一筆舊讀數衝突 —— 先寫「衝突、未解」

```
舊（B 線）：原作 c01/c10 **有腹肌**、我們沒有；`_DetailNormalMapScale` c10 **2.000**、c03 1.534，
            而送出的槽裡 `_NormalMapDetail` **整個不在**
新（A 線）：那些 4xx mod **沒裝** ⇒ 原作也解析不了 ⇒ 原作那一槽**也該是 null**
⇒ 若兩筆都成立：**原作畫面上的腹肌不是 `_NormalMapDetail` 畫的** ⇒ (ii) 那一列的機制回到未判
```
⇒ **不要讓新的那筆安靜取代舊的。** 判別式免費、用手上的圖：
**在一張 420 resolve 未安裝的卡上，原作畫面上到底有沒有腹肌** ——
有 ⇒ 按構造不是那張貼圖畫的，(ii) 的機制整個換人；沒有 ⇒ 那一列本身要重寫。

### 六、而三道守門裡有兩道第一次跑就證明自己沒有牙（A 線自己抓的）

```
① 接線那道斷言「每個呼叫點都傳了 card 與 guid_index」，而那兩個參數是**必填的**
   ⇒ 少傳**編譯不過** ⇒ 反面臂紅的是**編譯錯誤**，不是斷言 ⇒ **從來沒被證明抓得到任何東西**
   改成守「**不可以傳 `None`**」（`None` 到處 type-check、編譯器看不見）
   ＋ 具名 ALLOWED_NONE（只有 `dump_outfit_audit.rs`，附理由）
   反面四臂全部 EXIT=101，臂②報 `head_body.rs:507`（對的那個呼叫點）**而且編譯得過**
② 「解析不到就 FAILED」抓到 A 線**四個自己的解析錯，其中三個會讓它看起來綠**：
   ① 窗口 8 行不夠（最長真實跨度 13 行，轉發呼叫 :811..:823）⇒ 放到 20
   ② 「看到結尾了嗎」用子串 `");"` 判，而這些呼叫以**裸的 `)`** 結尾 ⇒ 三個可讀的被判不可讀
   ③ 掃描讀到**自己的 `LOOKUPS` 字面量陣列** ⇒ 四個字面量算成四個不可讀的呼叫
   ④ 窗口寬到裝得下呼叫 ⇒ 也裝得下**別人的 `None`**（`:507` 兩行後的 `} else { None }`）
```
⇒ **反面臂必須編譯得過才算有牙**；**掃描的範圍要排除掃描自己**；
**放寬窗口要同時收窄判斷。**

### 七、下一件
```
A 線：② 那一行 `exType != 0` 的大聲門（照原順序）
      ③ `mods.rs:1646`（c12 明寫的 GUID）＋ 修那行誤導的 log
      而 **(iii) 那一刀排在 ②③ 之後**，四道守門缺一不可（③ 要合成 fixture）
B 線：加一問（免費，用手上的圖）：**420 resolve 未安裝的卡上，原作有沒有腹肌**
      —— 它決定 (ii) 那一列的機制是不是整個換人
```

## 一之一百九十一　那條潛伏沒有被否證，它只是在這個安裝上不可達（外掛拿掉了那段程式）

B 線，F 樹 `090ac2d92`（本機未推）。A 線派的那一問。

### 一、讀數

```
讀法：反射讀 `sibBody` 的 `dictSrc` 值；正控 **c01 的 0.888** ＝ 活骨頭
c12：sib 一直是**卡片值 1.024**（不是 0.6 的 0.936），`InitEnd=True`，swap 後第 60 帧也不變
成因：安裝的 **KK_ExpandMaleMaker 1.3.0.0** 的 transpiler `RemoveHeightLock`
      （decomp `Hooks.cs:93-96`）把 `UpdateShapeBodyValueFromCustomInfo`／`SetShapeBodyValue`
      裡 sex 那個分支改成**無條件跳過**；**KKS 也裝了**
```
⇒ 我們不鎖男性身高，**和這兩個安裝一致** ⇒ **在這個安裝上不是缺陷。**

### 二、而那條潛伏沒有被否證 —— 它只是在這個安裝上不可達

```
原版那段程式**還在** ⇒ 沒裝這個 mod 的原版，`exType 0` 男卡會鎖在 0.936 ⇒ **我們會偏高**
而**我們不讀外掛清單** ⇒ 那個狀態我們偵測不到
```
⇒ 報「沒重現」時要說**在哪個安裝上**（遊戲版本 ＋ BepInEx plugins ＋ zipmod 數）；
在這個專案裡**「原作」預設是「原作＋使用者裝的東西」。**

#### 而這有一個全專案的後果：對照側不是 vanilla
```
同一天兩次：4xx 的 `installed=false`（86 個 zipmod、0 個有 4xx 列）／身高鎖被 transpiler 拿掉
```
⇒ 結案條件要把兩類分開：
**缺件**對上使用者的安裝是對的（結案條件就是那樣寫的）；
**行為**對上一個被 patch 掉的原作，是**一條潛伏**。
⇒ 而這一條的門建不起來（要先有「讀 BepInEx plugins」這個能力）
⇒ **立一列、寫明觸發條件與為什麼偵測不到，而不要去實作那個鎖**
（實作了會在使用者這個安裝上錯）。

### 三、而這一筆把一個 null 讀數升級成機制

```
先前：「**我造的那個狀態不是那條路**，沒重現、未判」（操作的正控缺著）
現在：`InitEnd=True`、第 60 帧不變 ＋ 讀出那段程式**被 transpiler 無條件跳過**
⇒ **那條路走到了**，而那段程式被跳過了
```
⇒ **操作的正控不是靠多跑一趟補上的，是靠讀出那條路上發生了什麼補上的。**

### 四、收尾
```
KK config 跑前逐檔備份、跑後 3 個改寫已還原，**3315/3315 逐字相同** ✓
```

## 一之一百九十二　正控失敗了，而失敗的原因就是結論：整組 SH 被 `_GI_Intensity=0` 乘成 0

B 線，F 樹 `f2b03d428`（本機未推）。①② 做完，而**它翻出一格比 SHB 大的**。

### 一、① UE 側讀回：兩端對上了

```
`ok.Mat show` 讀**畫在畫面上**的那份 MID：M_KKUTS（身體）、KKUTSEye、KKUTSEyeWhite
  `unity_SHBr/g/b` 與 `unity_SHC` **全是 0**
  而 `SHAr` 是我們寫的 (0, −0.080715, 0, 0.094486) ⇒ **讀法的活性證明**
Unity 側（r −0.0193、g +0.0132、b −0.0011）並排 ⇒ **兩端對上，UE 側沒送**
證明讀的就是畫面上那份：把 `_BaseColor` 設紅 ⇒ 手、腹部開口、腿全變紅
```
⇒ 「兩棵樹各量一端接不成一條鏈」那一條**補齊了**，而且在同一側。

### 二、而正控在同一份材質上失敗 —— 失敗的原因就是結論

```
毒化 `SHAr.w=3`、`SHBr.z=3` ⇒ **畫面完全不變**
  （裁掉眨眼的臉，mean 0.02／最差格 0.4 ＝ **同組態噪聲底**）
⇒ 讀出原因：**`_GI_Intensity = 0`**
⇒ 改成 1 之後兩個毒化**都把身體染紅** ⇒ **SH 的路是通的，被乘成 0**
```
⇒ **一個失敗的正控本身是一筆讀數** —— 它說出的是「那條路為什麼不通」。
⇒ 那條鏈多了第三層：**綁進 cbuffer 不等於著色器讀它／著色器讀了不等於它進得了畫面**
（一個被乘成 0 的項，在「有沒有綁」「有幾個部件讀它」兩個分母上**都是滿的**）。

### 三、量級 —— 而那一腿要寫成「成立、而影響在底內」

```
GI=1 時：SHB／SHC 從 0 換成 Unity 的值 ⇒ **mean 0.01／最差格 0.5，在底內**
對照   ：GI 0→1 ⇒ **mean 0.33／最差格 10.5**
```
⇒ **那一腿成立（兩端對上），而影響在底內 ⇒ 不修**（條件：GI=1；GI=0 時它乘成 0，更不用說）。
⇒ 兩件分開寫：不要寫成「那一腿不成立」，也不要寫成「待修」。
⇒ 協調者先前把這一腿留著並說「在 ① 之前不要改 Pack」—— 那是對的，
而現在的讀數說**不要改**，理由換了（不是「不確定」，是「量到在底內」）。

### 四、② 分母

```
25 個讀 SHA 的部件裡 **23 個讀 SHB／SHC**，涉及 **9/12 張卡**（c06/c07/c08 是 0）
  KKUTS 19 個：9 張卡的 o_body_a、cf_O_face，加 c12 的 o_tang
  KKUTSEye 2、KKUTSEyeWhite 2：都在 c12
  只讀 SHA 的 KKUSS 2：c03 的 eyeline、c12 的鞋
配方號讀自 `KKRuntimeSharedMaterial.h:26` 的 enum **顯式值**
```

### 五、新的一格，比 SHB 大 —— 而它一行決定那一列是關掉還是升級

```
**原作 KKUTS 部件的 `_GI_Intensity` 是多少，沒讀**
  原作也是 0 ⇒ 整個 (iv-b2)（SHA 是哪一代、SHB／SHC）對 KKUTS 部件**都不進畫面**
               ⇒ 那一列**按構造不是成分**（而 c06/c07/c08 走 ForgeSkin、根本不讀 SH
                 ⇒ 環境光對 **12/12** 都不是成分），**列 A 的影響面要重算**
  原作非零 ⇒ **我們少了整個環境光項**，量級像上面 GI 0→1 那一組 ⇒ 一條真缺陷，
               比 SHB／SHC 大一個數量級
**而我們這個 0 的來源（卡片 ME 值／parent 預設／我們寫的）也沒查**
  若它來自無陰影畫風那個決定（`a4f2c5fd1`，有文件，同時動了 `_ambientshadowG` alpha=1
  與 `_ShadowColor`=white）⇒ **排除項**；若不是 ⇒ **「我們還沒做」**
```
⇒ 「一個未實作的功能不是刻意的美術方向」的操作版本：**讀出那個 0 是誰設的、哪一筆提交設的。**
兩個讀**各一行**，而它們一起決定那一列的身分。

### 六、下一件
```
B 線：① **讀 KK 側 `o_body_a` 的 `_GI_Intensity`**（一行反射）—— 決定是不是成分
      ② **讀我們這個 0 的來源**（卡片 ME 值／parent 預設／我們寫的；哪一筆提交）
         —— 決定是缺陷還是排除項
      ③ 列 A（按來源代選光照）**暫緩**：它的影響面由 ① 決定（原作 0 ⇒ 列 A 不進畫面）
SHB／SHC：**腿成立、影響在底內、不修** ⇒ Pack 不動
收尾 ✓：只停自己的 PID；遊戲目錄暫指 KK、讀完改回 D:/KoikatuSunshinezz 且和備份逐位相同；
         slot 已 release
```

## 一之一百九十三　我那個二分兩支都不適用（中間一環是推的）；而那句機制是我寫的、掛在 B 線名下

B 線，F 樹 `f95edaf53`（本機未推，沒開遊戲，用手上已有的 dump）。

### 一、① 原作 c10 **有**腹肌（原尺寸圖，具名特徵）

```
F:\OpenKoikatsu\Saved\Tests\KKMakerRef1204\Card10.shot-torso.png（1600×1000）
腹肌六塊、胸骨、鎖骨、上臂起伏都清楚
```

### 二、② 而我那條衝突鏈的中間一環是**推的** ⇒ 二分兩支都不適用

```
我登記的那一環：「4xx 沒裝 ⇒ 原作那一槽**也該是** null」—— **沒有人讀過那一槽**
B 線讀（KKTexInfo1204b，Card02=c10、Card01=c01，讀自同資料夾 cards.tsv）：
  c10 o_body_a：`_NormalMapDetail` = **RenderTexture 1024²**（id −226280）**不是 null**
                `_NormalMap` = RT **4096²**（id −226272）、`_DetailMask` = RT 512²
  c01        ：`_NormalMapDetail` = RT 1024²（id −144988）、`_NormalMap` = **2048²**
```
⇒ **兩支都不適用**：那一槽有東西（不是「按構造不是它畫的」）；
而我們送出的槽裡 `_NormalMapDetail` **0 筆**、原作有一張圖（也不是「我們和原作一致」）。
⇒ **登記一個二分之前，把每一支的中間環節逐個標「量到／推」**，推的那一環要先量。

#### 而正確的收穫仍然在 —— 而那一列要換線
```
真正的分歧：**原作那一槽有一張圖，我們那一槽空的**
而它**不是從 4xx 目錄查找來的**（那條路的 mod 沒裝）⇒ **它從別的路來**
「它是 RenderTexture」⇒ 經過了 ME 轉換 ⇒ **第一候選是卡片內嵌的 ME 貼圖**
```
⇒ **(ii) 那一列從 A 線的 4xx 線搬到 ME override 那條線** ——
否則 (iii) 那一刀會被當成它的修法，而那一刀碰不到這一槽。

### 三、③ 那句機制是我寫的，而我把它掛在 B 線名下

```
我在帳上寫：「舊（B 線）：原作的腹肌是 `_NormalMapDetail ＋ _LineMask ＋ _DetailNormalMapScale`」
B 線搜遍自己的文檔：**沒有這一句**
它那一筆（ERROR_LOG「12 張部件／剪影對照」的 c10 一條）只寫觀察：
  「c10 腹肌與陰毛參考有、我們沒有；**原作裡是哪一層還沒讀出來**」
它也**從沒寫過 c01 有腹肌**
它那邊唯一相關的量測是「**我們這側**」c10 的 `_DetailNormalMapScale` 在 0…2 之間動、畫面幾乎不變
```
⇒ 「從畫面上看起來像什麼反推出一個機制」**加上錯誤歸屬**，而歸屬錯更傷：
**下一個人會把它當成那條線的讀數**，而那條線正是手上有原作側證據的那一條
⇒ 一個協調者的猜測會以「已經量過」的身分活下去。
⇒ 檢查方法免費：**在那條線自己的文檔裡搜那一句，搜不到就是協調者寫的。**

### 四、還開著（沒讀）

```
腹肌住在 `_NormalMapDetail`（1024²）還是 `_NormalMap`（c10 的 4096²、和 c01 不同的一張）
分法：(a) **離線**讀卡片 KKEx 的 MaterialEditor 區塊有沒有這兩個 property 的貼圖
      (b) 或下一趟 KK dump 這兩張 RT 的內容
順帶（不合併）：c10 的 `_NormalMap` 是 4096²、c01 是 2048² —— 和 12-04 那個
  「交付 2048²、讀卡器 1024²」的減半問題**不要接成一條**，各自未判
```

### 五、下一件
```
B 線：① **讀 KK 側 `o_body_a` 的 `_GI_Intensity`**（一行，決定環境光那一整列的身分）
      ② **讀我們那個 0 的來源**（卡片 ME 值／parent 預設／我們寫的；哪一筆提交）
      ③ **離線讀卡片 KKEx 的 ME 區塊**有沒有 `_NormalMapDetail`／`_NormalMap` 的貼圖
         —— 不需要開遊戲 ⇒ 若 ① 要開遊戲，③ 先做
A 線：(iii) 那一刀**不要宣稱它修腹肌** —— 那一列已改掛 ME override 線
```

## 一之一百九十四　環境光按構造不是成分（兩側都是 0）；而那個「作廢的活性腿」其實是一筆分歧

B 線，F 樹 `1e11cfdf0`（本機未推）。兩個讀都做完。

### 一、① 原作 KKUTS 部件的 `_GI_Intensity` **全部是 0**

```
KKGI1204，12 張，探針 `--mat-floats` 讀每個材質槽的 HasProperty/GetFloat，沒有就印 absent
9/12 張帶這個屬性的材質**全部 0**：c01–c06、c09–c11 的 o_body_a、cf_O_face
  （c01/c02/c10 再加 eyeline）；c12 的 9 個（face、body、KKUTSeye×2、KKUTSeyew×2、舌頭×3）
c07/c08 **沒有任何材質帶這個屬性**
活性：同一把尺讀出 `_DetailNormalMapScale` 各卡不同（c10 body 2、1.5×5、c09 1.2、c03 1、
  c10 face 0.8616385、c06 0.05），c12 眼睛是 **absent** ⇒ 讀法活著，**分得開 0 與沒有這個屬性**
```

### 二、② 我們那個 0 的來源：**原作 shader 自己宣告的預設**

```
`KKUTSBindings.inl:281`  {"_GI_Intensity", 3, false, FLinearColor(0,0,1,0)}
版面 R=預設／G=最小／B=最大，用同表的 `_1st_ShadeColor_Step (0.5,0,1)`、
  `_Unlit_Intensity (1,0.001,4)` 核對過；讀取在 `KKRuntimeSharedMaterial.cpp:101`
⇒ 原作 `Range(0,1)` 的預設 **0** —— 不是我們寫的，也不是 `a4f2c5fd1`
```
⇒ **我登記的二分漏掉了第三支**：不是「排除項（刻意）」也不是「我們還沒做」，
而是**「和原作一樣、按構造不進畫面」**。
⇒ 這是同一天**第二次**我登記的二分漏掉一支，而**兩次漏掉的都是
「去讀來源那一側的同一個量」** ⇒ 以後把它當成固定的第三支（通常也是最便宜的那一支）。
（範圍：原作那側 GI=0 是**讀到的**，原作畫面**沒量**；我們這側 GI=0 時毒化不進畫面是**量到的**。）

### 三、裁定：(iv-b) 環境光 **不是成分**

```
列 A（哪一代捏人光）／SHB・SHC：對 KKUTS 部件**按構造不進畫面**（兩側 GI 都是 0）
c06/c07/c08：走 ForgeSkin，**本來就不讀 SH**
⇒ 環境光那一整列關掉，**除了下面那 2/267**
```

### 四、而剩下唯一有 SH 的一格（2/267，未量）—— 它其實是**配方**那一列

```
我們把 **c03 的 cf_O_eyeline、c12 的鞋**畫成 **KKUSS(55)**
  KKUSS 四支 Bindings 都讀 SHA，**而且沒有 `_GI_Intensity`** ⇒ SHA **直接進去**
原作這兩個部件是 **Shader Forge/toon_eyew_lod0** 與 **main_opaque**（Forge 那一族，不讀 SH）
```
⇒ 兩個疑點，而**順序要反過來**：
**① 配方選得和原作不同（成因沒查）** —— 它改掉那個部件的**整個著色**，不只 SH；
**② SH 在這兩個部件上看不看得見（沒量）** —— **排在後面，而它可能自動消失**
（配方改對 ⇒ Forge 不讀 SH ⇒ 那一格按構造關掉）⇒ **不要先量一個可能即將不存在的組態。**
（註：`toon_eyew_lod0` 的宣告住在 `bo_head_00`／`bo_head_50` —— 就是那次掃描範圍漏洞咬人的地方。）
⇒ 那一格**改掛「配方選擇」那一列**，不留在環境光。

### 五、而那個「作廢的活性腿」其實是一筆分歧 —— 根因是我沒寫邊

```
B 線登記：「原作 c03 的 `_DetailNormalMapScale` 要讀出 **1.534**」，實讀 **1**
它搜 Docs/ 與 Saved/Tests 找不到出處 ⇒ 照實報「那一腿作廢」——**謹慎、而結果是錯的**
那個數**有出處**：本文檔 **12600 行**，A 線在 miss 路徑補印的
  `c01 id=4 scale=1.058／c03 id=400 **1.534**／c05 7427 0.635／c06 7427 0.750`
**只是它是「我們這側」的值**
```
⇒ 根因：我把它寫進一個**主語是「原作」**的句子裡（本文檔 14005 行）
⇒ 收的人理所當然讀成原作側的預期。
⇒ **那一腿不是作廢，而是一筆分歧讀數**：
```
我們這側 c03 = **1.534**／原作 c03 = **1** ⇒ **兩側不同**
而 **c10 兩側都是 2 ⇒ 對上** ⇒ **不是全域的縮放錯，是逐卡的**
```
⇒ **每一筆讀數要帶「哪一側」**；而**作廢一個讀數之前，先在帳上搜那個數字**
—— 它可能有出處，只是在另一側。

#### 而它給 (iii) 一個帶數字的事前預測
```
c03 那一筆是 `id=400`（mod 沒裝）⇒ **落刀之後我們這側 c03 的 scale 應該變成原作的 1**
而「**為什麼兩側不同**」沒查（原作在 miss 時設回 1？ME 覆寫？我們算錯 `detailPower`？）
  —— `extract.rs:806` 是**無條件**從 `body.detailPower` 寫的，而兩側讀同一張卡
  ⇒ 本來就該相同 ⇒ **獨立的一列，不要折進 (iii)**
```

### 六、下一件
```
B 線：① **離線讀卡片 KKEx 的 ME 區塊**有沒有 `_NormalMapDetail`／`_NormalMap` 的貼圖
         （腹肌住在哪一層；不必開遊戲）
      ② **c03 的 `_DetailNormalMapScale` 兩側為什麼不同**（1.534 對 1）——
         先讀卡片的 `detailPower` 與原作那一槽有沒有 ME 覆寫
      ③ **配方選擇**：為什麼 c03 eyeline／c12 鞋我們選 KKUSS 而原作是 Forge 那一族
         （SH 可見度排在它之後，可能自動消失）
列 A／SHB：**關掉**（兩側 GI=0，按構造不進畫面）
收尾 ✓：KK 已停，config 3 個改寫已還原，3315/3315 逐字相同
```

## 一之一百九十五　腹肌那一槽來自卡片內嵌的 ME 貼圖，而我們身體的清單裡沒有它；1.534 退回「階段不同、未判」

B 線，F 樹 `05a725548`（本機未推，離線）。

### 一、① 原作身體的 `_NormalMapDetail` **來自卡片內嵌的 ME 貼圖**

```
離線讀 12 張卡的 KKEx ME 區塊：`cf_m_body` 有 NormalMapDetail 覆寫的是 **9/12**
  （c01–c06、c10–c12）；**c09 沒有**；**c07、c08 身體沒有任何 ME 貼圖**
和原作執行期的 RT **逐槽同尺寸**：c10 detail 1024²／NormalMap 4096²；c01 1024²／2048²
```
⇒ **原作那一槽不經過 4xx resolve**（和 §一之一百九十三 的定位一致，現在有來源了）。
⇒ 腹肌住在哪一張（detail 1024² 還是 NormalMap 4096²）**仍未判** —— 兩張都是卡片帶的，
內容沒 dump。

### 二、而我們這側缺一條清單項 —— 這是**主線缺陷**，而它是「讀碼、未量」

```
身體的 ME 貼圖只認 `extract.rs:880` 的 detailmask／linemask／normalmap／alphamask，
  加上 `accessories.rs:829` 的 KKUTS_EXTRA 槽 ⇒ **兩張清單都沒有 `_NormalMapDetail`**
**頭**的清單 `head_body.rs:269` **有這一項**
⇒ 推：9 張卡我們身體那一槽是 **420 目錄**給的；4xx 沒裝時就是 **bump**（平坦）
⇒ **腹肌不見**
```
⇒ **而 B 線明寫它量不到**：身體路徑的 `eprintln` 在最近 159 個 log 裡 **0 行**
⇒ **這個儀器問不到，所以不當讀數** —— 對的那一半。
⇒ 機制講得出來、影響 **9/12 張**、症狀看得見、修法是**一條清單項**
⇒ **它是 A 線現在最該做的一件**（比 `mods.rs:1646` 與 (iii) 都高）。

#### 落刀的順序與守門（派給 A 線）
```
① **先讓儀器問得到**：身體那條 ME 貼圖清單的命中／未命中各印一行，**帶分母**
   （沒有這一步，「加了之後有沒有生效」和「那條路沒跑」長得一樣）
② 讀出**頭的清單有、身體的清單沒有**是為什麼（漏抄？刻意？）—— 不要從名字推
③ 加進身體清單；守門：
   (a) c01/c10 身體**送出的槽裡出現 `_NormalMapDetail`**，而**來源標籤是卡片 ME**（不是目錄）
   (b) **反面測試**：從清單移除 ⇒ 那一槽又不見
   (c) **原尺寸 A/B ＋ 和原作同機位正交**：腹肌出現在**原作有的位置**（不是「變了」）
   (d) c07/c08（身體沒有任何 ME 貼圖）、c09（沒有這一項）**不可以變**
```

### 三、② c03 的 `_DetailNormalMapScale`：**退回「階段不同、未判」**

```
卡片 ME float：body **Value=1**（ValueOriginal 1.129032）；**原作讀到 1**
c10 body **2**、face **0.8616385**，**原作逐值相同** ⇒ **原作那一槽的值就是 ME float**
我們這側的順序：`extract.rs:806` 寫 → `accessories.rs:755` 再寫 → `:828 apply_me_floats` **最後跑**
  ⇒ key 對得上的話，**c03 我們也該是 1**
```
⇒ **我上一節寫的「兩側不同」未經證明**：那個 1.534 是
`extract.rs:828` 的 `body normal detail unavailable id=` **那個 miss log 印的**
（出處：`da979b9f2`，本文檔 12600 行），**在 `:806` 之後、`apply_me_floats` 之前**；
而 B 線讀的原作值是**材質上的最終值** ⇒ **兩個數不是同一階段。**
⇒ 同一個數字連咬三次（缺「哪一側」⇒ 假預期；B 線搜不到出處 ⇒ 差點作廢；
缺「哪一階段」⇒ 假分歧）⇒ **每一筆讀數四欄：量什麼／哪一側／哪一階段／哪棵樹與哪個安裝。**
⇒ 而 B 線的三支判別式**全部具名**，照登記跑：
```
讀卡器開 c03 → `ok.Mat show Skel_0`
  **1** ⇒ 沒有分歧，關掉這一列
  **約 1.129**（卡片 ValueOriginal）⇒ key 沒對上
  **1.534** ⇒ 還有第三個寫入者
```
（註：1.534 既不是 1 也不是 1.129032 ⇒ 它在那個階段是**第三個值**，
來源是 `:806` 從 `body.detailPower` 算的 —— 不配機制，等判別式。）

#### 而「0 筆」那一半是我欠的
```
B 線在 **F 樹** grep `1.534` 得到 0 筆 —— **它那棵樹的那一份帳本沒有這幾節**
```
⇒ 一份跨樹共用的帳本在每棵樹各有一份副本 ⇒ **「帳上 0 筆」要把哪棵樹、哪個 commit 算進範圍**；
而協調者回「出處在哪」要給**行號 ＋ 引入它的 commit**。

### 四、下一件
```
B 線：③ 配方選擇（c03 眼線、c12 鞋）—— 它已經在做
      ＋ 順手跑那三支判別式（開 c03、`ok.Mat show Skel_0`）
A 線：**插到最前面** —— 身體 ME 貼圖清單缺 `_NormalMapDetail`（9/12 張、症狀看得見、
      修法一條清單項），四道守門如上；原本的 ① exType 大聲門可以同一刀帶過去
      然後才是 ② `mods.rs:1646`、③ (iii)
```

## 一之一百九十六　配方沒選錯：原作那台 KK 載不進 KKUSS —— 而那份「載不進」的清單界定整組對照

B 線，F 樹 `aba289171`（本機未推）。

### 一、讀數

```
卡片 ME 的 `MaterialShaderList` 兩個部件都寫著 **ShaderName=KKUSS**：
  c03 的 `cf_m_eyeline_00_up`（原本 toon_eyew_lod0）
  c12 的 `cf_m_shoes_baseball`（coord 0，原本 main_opaque）
⇒ **我們是照卡片換的**
而 KKGI1204 的 output_log：**`Could not load shader:KKUSS`**
  c03 段 **2 行**、c12 段 **3 行**、其餘 10 張 **0 行**
  （每行按它前面最近的 `Loading card` 歸卡；同一台 KK **載得進 KKUTS 系列** ⇒ 不是全盤壞了）
⇒ **原作停在 Shader Forge 是因為它載不進那個 shader 包**
```
⇒ **不是我們選錯配方** ⇒ 這 2 個部件**在這組參考裡不可比**，**不改程式**。
⇒ 連帶那一格「SH 在這 2 個部件上看不看得見」**跟著失去參考**。
（協調者先前預測它「可能自動消失」—— **預測對、理由錯**：不是「配方改對 ⇒ Forge 不讀 SH」，
而是「配方沒錯 ⇒ 那一格不可比」。）

### 二、而這是「我們和原作不同」的**第三類**

```
第一類：我們錯（缺陷）
第二類：原作有而使用者沒裝那個 mod ⇒ 兩邊同樣缺 ⇒ 結案條件允許
**第三類：參考側缺東西，而我們比它完整**
  —— 而它**不能靠「同樣缺 mod 時一致」結案**：
     那個 shader **編譯進讀卡器了** ⇒ **我們不可能「同樣缺」**
```
⇒ 寫成**明寫的排除項**，和無陰影畫風那一條並列：
**那個決定（把 KKUSS 等編譯進讀卡器）早於這條線，不是把標準放低。**

### 三、而那份「載不進」的清單界定**整組對照能回答什麼** —— 最優先，要分母

```
同一份 log 裡原作**還**載不進：
  `xukmi/HairPlusTess`（c03、c09）、`xukmi/HairFrontPlusReflect`、`IBL_Shader_alpha`（c12）、
  多張卡的 `Az/Standard*`
而**我們這側對這些 shader 怎麼處理沒讀，影響多少部件沒有分母**
```
⇒ **在判任何一個視覺差異之前**要拿到這張表：
```
每一張卡：有幾個部件的 `ShaderName` 在**參考側載不進**（逐卡、逐 shader、帶分母）
我們這側：**對每一個那樣的 shader 怎麼處理**（照卡片換／也退回 Forge）
兩欄並排 ⇒ **哪些部件不可比**
```
⇒ 沒有那張表，每一個這樣的差異都會被當成一條缺陷回報，**而它們看起來一模一樣**
—— 這和「沙盒繼承玩家的 `HSettings.ini`」同一類：**量測環境的缺口，而它偽裝成被測物的缺陷。**
（頭髮那兩個尤其要緊：`xukmi/Hair*` 命中 c03、c09、c12 ⇒ **頭髮是面積大的部件。**）

### 四、下一件
```
B 線：① **那張表**（逐卡逐 shader 的「參考側載不進」＋ 我們這側怎麼處理）—— 最優先
      ② 順手跑 c03 的那三支判別式（`ok.Mat show Skel_0`：1／約 1.129／1.534）
      ③ 腹肌住在 detail 1024² 還是 NormalMap 4096²：等 A 線那一刀落完會變便宜
結案條件：**加一條明寫的排除項** —— 參考側載不進某個 shader 而我們載得進所造成的差異
          （與「使用者沒裝的 mod」並列，理由：那個 shader 編譯進讀卡器，我們不可能同樣缺）
```

## 一之一百九十八　「參考側載不進」表回來了：6 個部件，而我排的優先序是從 shader 名字推的

B 線（F 樹，`735be849a` 重建後 `EDITOR_EXIT=0`）交了表：`F:\OpenKoikatsu\Saved\Tests\MECards1204\unloadable_table.txt`，提交 `f2b9f09b8`（本機）。

**① 真的落在參考畫面部件上的只有 6 個**（分母＝每張卡的 active renderer 數 19～24）：c03 眼線（`KKUSS`）、c03 牙（`xukmi/HairPlusTess`）、c05／c11 眼線（`Az/StandardAlphaAlt`）、c09 牙（`HairPlusTess`）、c12 鞋（`KKUSS`）。其餘被卡片要求換的（`Az/StandardCutoff`、`Az/StandardAlpha`、`IBL_Shader_alpha`、c12 的 `HairFrontPlusReflect`）**要換的材質都不在參考打開的那一套畫面裡**，0 命中，另用寬鬆子串在整份部件表重搜過仍是 0。活性證明：同一台 KK 每張卡有 2～6 個 renderer 在用 `KKUTS*`；c07／c08 的 0 行是卡片的 ME 本來就沒要求換，不是沒錄到。

**② 它更正了我的前提，而那個前提決定了優先序。** 我寫「頭髮那兩個尤其要緊，而頭髮是面積大的部件」——而 `HairPlusTess` 掛在 **`cf_m_tooth`（牙）**、c12 的 `HairFrontPlusReflect` 掛在配件材質 `[OoOoO]HAIR2` 而那個配件不在參考畫面裡。我是從 **shader 的名字**推出它掛在哪個部件，然後拿那個推論排優先序 ⇒ 排到最前面的其實是**最小面積、而且今天不可觀測**的那一格（牙在五張卡上含對照 c07 都是 `hidden_in_game=1`）。規矩寫進 AGENTS：表的每一列要帶「它掛在哪個部件」那一欄，讀出來，優先序按那一欄排。另外它自己改正了 `ObjectType`（`MaterialEditorCharaController.cs:25-32`（KK）是 2＝配件、3＝頭髮，它第一版按 2＝頭髮算 ⇒ 整張表的分組鍵錯了，已重跑）。

**③ 我們這側（`ok.Debug.DumpParts live` 實測，不是從行為推）分成兩類，而只有一類是排除項：**

- `KKUSS` 的眼線與鞋：我們照卡片換了，畫成 `M_KKUSS`；參考停在 Forge 是因為它缺那個 shader 包 ⇒ **明寫的排除項**（和無陰影畫風並列）。
- c05／c11 的眼線（`visible=1`）與 c03／c09 的牙：我們畫成 `Material_10／16／2` —— **程式臨時建的通用 `UMaterial`，不屬於任何配方**（對照組眼線是 `M_ForgeEyeWhiteLod_Fg`、牙是 `M_ForgeItem`；c03 的牙 `shader_kind=0`（other），c07 是 8）⇒ **我們接受了換到一個畫不出來的 shader，再退回通用材質**。這和參考不同，**也和「不換」不同** ⇒ 不是排除項，是我們這側的一條缺陷候選，歸 A 線。
  而「哪一行接受了這次換 shader」**未讀定（推）**：KK 根目錄下沒有那份 `default.xml`，而 `accessories.rs:322` 讀不到它時會對**任何** shader 回 `(true, None)`；gamefs 會不會從基礎庫提供那份 xml，沒讀。
  **這一條是「一個 fallback 的成功要問它產生的結果對不對」的又一例**：它沒有 crash，而它產生的是一個不屬於任何配方的通用材質 —— 而因為牙今天藏著，它在畫面上**量不出來** ⇒ 記成潛伏，不要等它有畫面證據才立案。

**④ (iii) 關掉。** 讀卡器 c03 的 `_DetailNormalMapScale` 最終值是 **1**，活性對照 c10 是 **2**，和原作一致 ⇒ 那一格不是分歧。這正好落在我派給 A 線的那三支判別式的第二支上（「變成 1 ⇒ 沒有分歧、這一格關掉」），而**答它的是讀卡器側的最終值讀回，不是 A 線要加的那個階段 log** ⇒ 階段標籤那一刀仍然要做，理由換成「那個 miss log 印的不是最終值，而它看起來像」，不再是為了答這一格。


## 一之一百九十九　混合樹全鏈綠；接受那次換 shader 的是 `accessories.rs:322`，而那份清單我們有、只是從不去問

A 線（E 樹，`735be849a`＋它那 4 個檔，`39042a981` 本機）。

**① 混合樹重跑（verify112）每一步自己印的那一行**：`cargo check` 兩種 feature EXIT=0；`cargo test --release --lib` **653 passed, 0 failed**；六個守門各 EXIT=0（含 `catalogue_resolve_tests` 6 passed，arm B 的 `UNCOVERED` 行照舊）；12 張卡 EXIT=0 `nonzero_exits=0`；`ok_cards.lua verify CrowdAPNG` ＝ `101 cards, 3 failed, 73 outfits lack items (26 severe)`，**與基線逐字相同**；`may-build` 0 ⇒ `GAME_EXIT=0`、`EDITOR_EXIT=0`。沒有紅的。（`0ab145e21` 在它跑的中途進了那棵樹，只有 AGENTS.md ＋計畫文檔、不含程式 ⇒ 那一跑仍然覆蓋它提交的那份程式——這一句是它自己補的，形式對。）

**② (iii) 由我們這側獨立落定，而 A 線對我的更正是錯的。** 三處階段標籤：`stage=card_value`（兩條 miss／hit log）、`stage=as_delivered`（**消費者** `session::from_mesh`，帶 role／mesh，`present=` 另印）、`stage=me_override`（帶 `was=`／`now=`）。讀數：c01 卡片 1.058 → as_delivered **1.5**、c03 1.534 → **1.000000**、c07／c08 0.750 → 0.750（`me_override` 0 次）、c10 2.000 → **2.000000**、c12 2.000 → **1.000000** ⇒ c03 的 1 與 c10 的 2 **和 B 線在讀卡器讀到的一致**（兩條不共用儀器的路徑落在同一個數，那是最強的狀態）。

而它更正我「`apply_me_floats` 最後才跑」是錯的：它按符號讀 `extract.rs`（`:935` 在 `:1043` 之前、後者無條件寫卡片值），據此登記「12/12 的 `as_delivered` ＝ 卡片 `detailPower`」—— 10/12 否證。成因是**它列了六個呼叫點、卻只拿 `extract.rs` 那兩個推順序**；決定性的是 `accessories.rs:838`，在 `apply_native_skin_draw_settings` **自己裡面**、在它 `:755` 寫完卡片值之後，帶**完整**的 `card.me_float`。**我的前提成立。**

**而它那道守門在預測被否證之後照樣是綠的**：它直接呼叫那個函式，而測試裡 `me_float` 是空的 ⇒ 斷言為真，而名字與注解宣告了一件 pipeline 上為假的事。它改名成它名義上那件事本身、兩半互為反面臂、ME 值用兩個卡片值都不是的 `0.4` ⇒ `NEG_ARM_EXIT=101`、訊息對、跑完還原。兩筆都進 `Docs/ERROR_LOG.md`。兩個形狀都寫進 AGENTS。

**③ 新那條的第一問讀出來了，而我的二分落在一個更尖的第三形。** 程式只建**一條** KKS 路徑的 `default.xml`；KK 根沒有那個檔 ⇒ `defaults=None` ⇒ `accessories.rs:322` 對**任何** shader 回 `(true, None)`，**在其他每一個檢查之前** ⇒ `apply_me_shader:597` 對 `xukmi/HairPlusTess` 找不到 Forge stand-in ⇒ 把那個名字原樣寫進材質 ⇒ 沒有配方認得 ⇒ UE 落到通用 `UMaterial` ⇒ **那就是 `Material_2／10／16`**。而 KK 自己那一份**存在**（`kk_decomp\...\KK_MaterialEditor\...default.xml`，23 條全是 `Shader Forge/*`；KKS 那份 41 條），活性是 KKS 根有那個檔、機制在那邊是活的。基礎庫**兩份都沒有**（掃 `sources.okidx`，用索引自己的拼法——**一律小寫＋正斜線**，混大小寫的 needle 不管在不在都不會命中；活性 `abdata` 14023／`.unity3d` 14489）。

⇒ 不是「少一份清單」，是**清單在手上而我們只建了另一代的那條路徑**。而它還有一個更大的後果：**那份清單住在 decomp 樹裡，而基礎庫兩份都沒有 ⇒ 不帶遊戲開 OK 卡走的正是那條「接受任何 shader」的路** ⇒ 那不是邊角，是出貨路徑。

**裁決（(A) 落刀，而預測要補齊兩支）**：A 線登記的事前預測只覆蓋 `xukmi/*`（兩顆牙），而那 4 個部件的另一半是 **c05／c11 的眼線 `Az/StandardAlphaAlt`**，而 23 條清單全是 `Shader Forge/*` ⇒ `Az/*` 也落到 tree path，**而 tree path 對 `Az/*` 怎麼判沒讀** ⇒ 只登記 xukmi 的話，牙對了會讓整刀看起來成功，而眼線那一半沒有預測。同理 **`KKUSS` 也不在那 23 條裡** ⇒ (A) 之後它可能不再被接受，而 `KKUSS` 的眼線與鞋**正是我們今天那條「明寫排除項」的理由**（我們比參考完整）⇒ blast radius 要指名它。守門兩側：清單裡的 shader 必須**照樣接受**、不在清單的必須**保留 prefab shader**，形式是「那個部件拿到哪一個配方」的讀數（牙 `hidden_in_game=1`，截圖守不住）。舊 OK 卡＝今天的行為（降級）、新轉的卡才是對的，不必 remake。

**④ 與 B 線一笔讀數衝突（兩筆都照實放著）**：c12（`sex=0`）穿的上衣是 **cat 105 id=2**，而它正是 ⑦ 那 68 條 `Sex=3`（拒男）之一 ⇒ 原作會拒絕它並退回 `defaultId`／0，而我們照穿；而 B 線先前量到「c12 12/12 逐件相同」。判別式：**`parts.tsv` 記的是節點路徑／mesh 名／材質名，不記部件 id** ⇒ 若 `id=2` 與退回的那一列同名，那把尺**按構造分不開**它們 —— 這正是 12-04 已經記過的那個盲點 ⇒ 要讀的是**參考側那件上衣的 id**（或退回那一列的 mesh 名和 `id=2` 的 mesh 名差在哪），不是部件清單。歸 B 線。

**⑤ A 線自查出一個 substring 分類器**：`is_native_hair_shader` ＝ `shader.contains("main_hair")`，餵 `accessories.rs:1152` 與 `push.rs:748` 的「當成頭髮」判定 ⇒ 名字裡帶 `main_hair` 的 shader 掛在**任何**部件上都會被當頭髮；而 `is_kkuts_hair_shader` 是精確 allow-list（只認 `kkutshair`／`kkutshair_tess`，所以 `xukmi/HairPlusTess` 在那裡回 false——安全的那種形狀）。**有沒有卡片真的把帶 `main_hair` 的 shader 放到非頭髮部件上，未量** ⇒ 分母未讀，自己一列。


## 一之二百　四個家族的謂詞：`KKUTS` 不走 tree path ⇒ (A) 的域比我擔心的小，而「對上參考」只有 6/11 列有參考值

A 線（E 樹，**未提交**）。

**① 謂詞（讀碼，不是從 AFTER 推）**：`KKUTS*` 不命中清單，**但不到 tree path** —— `accessories.rs:365` 的 `is_kkuts_shader` 先攔下，`drawn`＝接受，**除非** `me_shader_game_loads == Some(false)`（那正是 12-02 那一刀）；`KKUSS` 同樣被 `:362` 先攔下、**一律接受，按構造不會翻**；`xukmi/*` 由 `:380` 的 stand-in（family 為 `main_alpha`／`main_opaque`／`main_item_studio`）接受，其餘落 tree path ⇒ `usable=false` 拒（`MainItemPlus` 另判 `shader_bundle_has_dxbc`）；`Az/*` 走 tree path，要已裝 zipmod 的 ME manifest 註冊它＋bundle 帶 legacy DXBC。

⇒ **我擔心的那 29 列身體與臉，生死不在那份清單上**。我是從「`KKUTS` 不在 23 條裡」推出它走 tree path —— 擔心得對（那是最大面積），**推論錯**（從清單推控制流，而前面有 early return）。規矩寫進 AGENTS。A 線同時更正自己：是 **29** 列不是 30，第 30 列是 c06 的 `Shader Forge/main_alpha`，**而那恰好是唯一在清單裡的一列**。

**② AFTER（本機已改、未提交，當讀數報）**：`me shader list generation=KK names=23 from=...kk_decomp\...\KK_MaterialEditor`；`why` 直方圖（47）＝`kkuts` 29／`tree-no-usable-registration` 8／`xukmi-standin` 4／`tree` 3／`kkuss` 2／`in-list` 1。**`kkuts` 29 列全部 `reg=true` ⇒ 身體與臉一列都沒翻**（落在我那個二分的第一支）；`kkuss` 2 列接受 ⇒ 明寫排除項完好。11 列被拒，`became=` 落在 `Shader Forge/main_item`（牙）與 `toon_eyew_lod0`（眼線）。

**③ 而「落在參考那一側的配方」只對 6 列成立。** 牙（c03／c09，4 列）與眼線（c05／c11，2 列）有參考值：B 線量到參考那台 KK **載不進**那個 shader、停在 `M_ForgeItem`／`M_ForgeEyeWhiteLod_Fg`。而 **c08 那 5 列（`xukmi/EyeWPlus`／`SkinPlus`）在參考側的 log 裡是 0 行載入失敗** ⇒ 參考很可能**成功載入**了它 ⇒ 我們改成退回 Forge 是**離開**參考。而那 5 列與已驗的 6 列印在同一個 `became=` 欄位裡，看起來一樣對 ⇒ 這是「對上參考的分母只有那幾列有參考值」那一條，寫進 AGENTS。

**裁決**：(A) **落，而且只落有參考值的那 6 列的範圍**；**c08 那 5 列扣住**，先讓 B 線從它已有的 dump 讀出 c08 的 `sirome`／`mayuge`／`eyeline` 在參考側實際拿到哪一個材質（免費）。兩支：也是 Forge 配方 ⇒ 併進這一刀；是 `xukmi/EyeWPlus` ⇒ 我們的拒絕會造成一條**新的**分歧，那一列要重新設計（而「把一個畫不出來的名字原樣寫進材質」仍然是錯的，只是退回 Forge 不自動是對的）。`xukmi/SkinPlus` 另算：AGENTS 記著它是**刻意 gate out 的未整合 shader**，而我們今天把名字原樣寫進材質 ⇒ 那一列今天就是錯的，與參考無關。

守門照前一輪（清單裡的照樣接受／不在清單的保留 prefab shader／反面臂把那一代的路徑指到不存在的檔），而 §5 的儀器洞（快取命中提早 return、標籤留著呼叫者的 `tree`，已改 `tree-cached`）**要在被提交的那一跑裡**，否則那三列的歸因不算讀數。

**④ 出貨路徑那一列（自己一列，不在 (A) 裡）**：`base_library_shared_mods.txt:42` 的是 ME 的 **zipmod**，不是外掛內嵌的 `default.xml`（它住在 decomp 樹的 `plugins/` 下）；而 `sources.okidx` **確實**記著 60 個 `kks_decomp/plugins/...` ⇒ 機制存在，缺的是那一個檔，而且逐代。`oklib.json` 只有 `{format, version}`、**不記來源樹**（索引裡是 `kks_decomp/*` ⇒ 那座庫是從 KKS 樹轉的，**推**）⇒ 「為什麼同一次轉換沒記下 KKS 的 default.xml」沒讀到，而那一問決定「補進庫」是重轉一次還是要動 manifest。並加一道門：**兩份都不可得時印一行說「這一代的 ME 清單不可得 ⇒ 接受任何 ME shader」，並進使用者看得到的那份清單**（和「我們解析不了要讓使用者看得到」同一條）——否則出貨路徑上那個閘門是空的，而它和一個生效的閘門長得一樣。


## 一之二百零一　(A) 落地（6 列）；而同一刀帶出一個沉默的 `None`，它會改畫面

A 線，`6ac052473`（本機，未 push），HEAD=`5180b4a4e`＋這一刀。驗證行在提交訊息裡：**656 passed / 0 failed**、六個守門各 EXIT=0、12 張卡 `nonzero_exits=0`、`ok_cards` 與基線逐字相同、UE 兩目標 EXIT=0。

**① 落地讀數**：12 張卡每張 `gen=KK names=23`，`held` 只有 c08 是 4、其餘 0；`why` 直方圖（47）＝`kkuts` 29／`tree-no-usable-registration` 5／`held-pending-reference` 4／`xukmi-standin` 4／`tree-cached` 2／`kkuss` 2／`in-list` 1；拒絕 7 列＝c03／c09 的牙（`xukmi/HairPlusTess` → `Shader Forge/main_item`）、c05／c11 的眼線（`Az/StandardAlphaAlt` → `toon_eyew_lod0`）、c08 的 `xukmi/SkinPlus` → `toon_eyew_lod0`；`EYEWPLUS_REFUSED=0`。⇒ **6 列有參考值的全部回到參考那一側的配方，`KKUTS` 29 列與 `KKUSS` 2 列一列都沒動**（落在裁決的範圍裡）。

**② 三道守門，一條邊界三個性質**（逐代查找有在讀並且決定／tree path 拒絕未註冊的 ⇒ 保留 prefab 配方／扣住清單的**內容**被斷言 ⇒ 拿掉一條是一個決定不是副作用），反面臂把那個檔刪掉 ⇒ 必須回 `None`（回到「接受任何」那個出口）；`results` 由測試自己傳新的 ⇒ 不吃行程既有快取。`tree-cached` 在這一跑裡（2 列）⇒ 那兩列的歸因是讀數。

**③ A 線自己明寫 (b) 那一行沒有被走到。** 12 張卡都是 KK 根、清單解析得出來 ⇒ `no-list` 0 列；它去 `ok_cards.lua verify` 的 log 找那一行得到 0，**而同一個掃描的活性探針是那份 log 裡 `ok-extract:` 整個 0 行** ⇒ 那個 0 什麼都沒說（當天第三次同形，已立案）。⇒ **(b) 的程式在樹上，而它的守門是空的**，這一句進了提交訊息——形式對，而不可以停在這裡（裁決見下）。

**④ 它順手補的一個沉默，是它自己這一刀造成的，而它會改畫面。** 逐代讀清單之後，`_rimV` 那段**還在找兩個 KKS bundle 名**，而 KK 的叫 `KK_Plugins.Resources.KK_Shaders.unity3d` ⇒ 在 KK 樹上一個檔都讀不到、`rim` 留 `None`，**而 `None` 下游的意思是「不宣告 `_rimV`」** ⇒ 和「那棵樹本來就沒有 rim」分不開。它加上 KK 的名字、數 `opened`、一個都沒開就印一行說這個 `None` 是什麼。「換掉了目錄、沒換跟著目錄走的那張名字表」寫進 AGENTS。

**裁決**：
- **`_rimV` 那一半不可以隨行而不量**。補上那張表之後，原本不宣告的東西現在宣告了 ⇒ 要一筆前後計數（12 張卡上有幾個部件因此拿到 `_rimV`），非零就是一個會改畫面的改動 ⇒ 自己一筆提交、自己的登記預期，並告訴 B 線。否則下一輪重拍看到的差異會被歸給 (A) 的那 6 列。
- **(b) 的空守門要補成在樹內可斷言的那一半**：兩份都不可得時，**那份報告的結構**要記下這件事（不是 stderr 的字面），斷言它、反面臂拿掉那個記錄；而「不帶遊戲開 OK 卡且捕捉得到 stderr」那個端到端寫成**有界的殘餘風險**（要踩到它需要哪幾個條件同時成立）。並照裁決讓它進使用者看得到的那份清單——那樣它就從讀卡器那一側可觀測，B 線讀得到。
- **⑥(a)（為什麼同一次轉換沒記下 KKS 的 `default.xml`）排在 `_rimV` 的量之後**：它決定「補進庫」是重轉一次還是動 manifest，而那條路是出貨路徑。


## 一之二百零二　rim 量出正好一列、而它沒有參考值 ⇒ 退出來只留出聲的線；(b) 的空守門補上

A 線，`c4fd786d8`／`4ce3a35cc`（本機，未 push）。

**① rim 的 A/B（同一棵樹、只差那一個 bundle 名，兩邊各重建一次）**：帶 KK 名 `in_list_rows=1`／`rim_non_null=32`／`rim_unknown=0`；去掉 `1`／`31`／`1` ⇒ 12 張卡上**正好一列**變了：c06 的 `cf_m_eyeline_kage`（`Shader Forge/main_alpha`，唯一 `in-list` 的那一列）`None → Some(true)`。**上界按構造就是 1**，因為 `_rimV` 的讀在 `defaults.contains()` 裡面、只有 `in-list` 那一支會讀 bundle。

**而它沒有重新落它**：沒有人讀過參考那一側 c06 的眼線宣不宣告 `_rimV` ⇒ 它和 c08 的 `EyeWPlus` 同一類（沒有參考值），落在六列已驗的旁邊會被歸給它們 ⇒ `c4fd786d8` 把那個 bundle 名拿掉、退回今天的畫面，**只留下那條出聲的線**（數 `opened`，一個都沒開就印一行說這個 `None` 是「什麼都沒讀」不是「沒宣告」）；那一跑的 `rim_unknown=1` 同時是那條線自己的活性證明。**比我裁的「自己一筆提交」更好**——寫進 AGENTS：出聲與改輸出拆成兩刀，沒有參考值的那一半退出來，並明寫重新落它需要哪一筆讀數（這裡是：**c06 `cf_m_eyeline_kage` 在參考那台 KK 上宣不宣告 `_rimV`**，歸 B 線，而要跟它說**它重拍的是這一列、不是那六列**）。

**② (b) 的樹內守門補上，含接線的反面臂**：那一列進 `empty_slots()`（卡片 `missing=` 與讀卡器 log 讀的那份結構）⇒ **讀卡器那一側可觀測**，守門不再只住在 E 樹；斷言它說對了是哪一種缺（`was accepted without checking`，不是「少一個 mod」）；一張卡一個 shader 一次、不同 shader 各一列、**換一張卡報告是空的** ⇒ 證明不是整個行程一次（那會在第一張卡之後長得和「沒有別的要報」一樣，正是 `OKMODS unanswered` 那一條）；第一個斷言是反面臂（還沒報之前那一類列必須是空的）；**接線**是掃 `src/accessories.rs`，`me_shader_why("no-list")` 出口後 400 字內必須有那個呼叫，錨點找不到 ⇒ FAILED 並說要放寬或人工看，讀不到自己源碼 ⇒ FAILED，反面測試刪掉那個呼叫 ⇒ `NEG_ARM_EXIT=101`。殘餘風險寫進測試本體：要到那個呼叫點需要三件同時成立（根目錄下沒有任何一代的 decomp 樹＝基礎庫開卡／卡片帶 ME shader 覆寫／宿主顯示 `ffi_log`）—— **風險不是那條臂到不了，是這道守門沒涵蓋「到達」那一段**，端到端還沒做。

**③ verify115（四個數都是事前寫下的預期）**：`657 passed / 0 failed`、`GATE EXIT=0`（單獨與全量都綠 ⇒ 沒觀察到共用全域交錯）、`NEG_ARM_EXIT=101`、12 張卡 `nonzero_exits=0`、`rim_non_null=31`（預期 31）、`rim_unknown=1`（預期 1）、`refusals=7`（預期 7）、`held=4`（預期 4，只有 c08）、`ok_cards` 與基線逐字相同、UE 兩目標 EXIT=0。

**裁決**：⑥(a) 放行。而它順帶答出一半的那一句——索引裡是 `kks_decomp/*` ⇒ 那座庫從 KKS 樹轉的（**推**），而 `oklib.json` 只有 `{format, version}`、**不記來源樹** —— 很可能就是 (a) 的一部分：逐代查找需要知道「這座庫是哪一代」，而今天只能從內容推。若要補來源代進 `oklib.json`，條件是**可選欄位＋今天的推法當 fallback＋舊庫不必重建**（三棵樹的庫都是本機轉的，強制重建會同時打到別組）。


## 一之二百零三　⑥(a)：那個子樹在轉換時不在那棵樹裡；而 `game` 欄位早就存在，我那個 fallback 條件被撤回

A 線讀完兩件，**沒落刀**。

**① 為什麼同一次轉換沒記下 `default.xml` —— 不是規則排掉的。** `oklib_convert.rs:35-41` 的 `walk` 對**每一個**走到的檔案都 `gamefs::metadata`（Record 模式留一筆 `Present(len)`）；`:57-58` 另外把**所有 `abdata/` 以外的 `.xml`／`.cfg`／`.csv`／`.txt`／`.png`** 整個 `gamefs::read` 讀進來；`:54` 的走訪清單裡**有** `kks_decomp/plugins` ⇒ 那個檔本來就落在讀取規則裡。而索引裡 `kks_decomp/plugins/...` 有 **60 筆**（走訪確實跑過那棵樹），`kks_plugins`／`kks_materialeditor`／`default.xml` **一筆都沒有、連 metadata 都沒有**；再加上 Record 模式連**不存在**的檔都會記一筆 `Entry::Missing`（`gamefs.rs:1200-1207`）⇒ **不是「讀了沒記」，是那個子樹在轉換時不在那棵樹裡**。

⇒ **(a) 的答案：不必動 manifest、不必改規則，重轉一次就有 —— 條件是轉換用的那棵樹底下 `kks_decomp/plugins/KKS_Plugins/` 存在。** 而這台機器上那個檔在 `D:\KoikatuSunshinezz\kks_decomp\...`，**不在遊戲根目錄底下**，而轉換走的是 `game.join("kks_decomp/plugins")` ⇒ **就算現在重轉也不會有**。而 **KK 那一代按構造拿不到**：`:54` 的清單**沒有 `kk_decomp/plugins`** ⇒ 那一半要改程式。**今天第三個同形**（ME 清單只建 KKS 路徑／`_rimV` 只找 KKS bundle 名／轉換只走 `kks_decomp`）⇒ 寫進 AGENTS：維護一張「按代分叉的清單」，修一處時整張表走一遍。

**② `game` 欄位早就存在，而「推」是被明文禁止的 fallback。** `oklib.rs:2217 library_game()` 讀 `oklib.json` 的 `game`（`"kk"`／`"kks"`），由 **`convert`** 寫（`note_library_game()`，`:2226`），doc 明寫「a library built before it existed has no field, so the answer is None — **undeterminable, never a guess**」。⇒ 我給的三個條件裡，**可選欄位**與**舊庫不必重建**本來就已經滿足（`None` 就是答案，不是錯誤），而**第三個「今天那個推法當 fallback」正是那個設計刻意拒絕的事** —— A 線撤回它自己的提法，而我那個條件跟著撤回。我們這座庫沒有 `game` ⇒ 它建在那個欄位之前 ⇒ 它的代是 **None（未定）**，不是 KKS。**也不要手寫那一行 json 補上**：消費者是「外來卡」判定（`:2237`，一座庫只裝一個遊戲的原版資料）⇒ **寫錯一個代比沒有更糟**，它會開始拒對的卡或收錯的卡；它應該由 `convert` 寫，跟著重轉一起來。

**③ 把 1 與 2 綁在一起的後果（最要緊的一句）**：就算把 KKS 的 `default.xml` 記進庫，一座 **KKS** 庫回答的是 KKS 那 **41** 條，而一張 **KK** 卡要的是 KK 那 **23** 條（`Koikano/main_skin` 在 KKS 清單裡、KK 清單裡沒有）⇒ **「補進庫」本身不足以讓出貨路徑上的閘門正確**：還要知道這張卡和這座庫是不是同一代，而那正是 `game` 欄位（今天 None）⇒ 兩件要一起排，否則閘門從「空的」變成「**用另一代的清單作答**」，而後者更難發現。

**裁決（⑥ 停在這裡，寫成有界的殘餘風險）**：

- **不重轉基礎庫**。三棵樹各自本機轉，重轉打到 C 與 F 兩組，而換來的是一座仍然缺條件的庫（這台機器上 decomp 樹不在遊戲根底下）⇒ 成本與收益不成比例。
- **落那一行**（`oklib_convert.rs:54` 加 `kk_decomp/plugins`），而**提交訊息要明寫它今天沒有效果**：只在下一次轉換生效，而且還要那棵 decomp 樹在遊戲根底下。它修的是「按構造拿不到」那一半，不是症狀。
- **出貨路徑那個閘門今天是空的，寫成有界的殘餘風險，三個條件並列**：①基礎庫沒有任一代的 `default.xml`（量到）②庫的 `game` 是 None（量到）③這台機器上 decomp 樹不在遊戲根底下（量到）⇒ 而 (b) 已經讓它**出聲**（進使用者看得到的那份清單，說「was accepted without checking」）⇒ 從「安靜地接受任何 shader」變成「說出來的接受任何 shader」，那是今天可以停的地方。
- `SESSION_CACHE_REVISION` 照 A 線初判**不動**（清單只決定接不接受 ME 換 shader，而那個答案錄在卡內 pack）；既有 OK 卡不受影響、不必 remake。


## 一之二百零四　按代分叉的表落地；⑤ 的 0 個反例帶了分母；而兩個「長得像通過」的被自己抓出來

A 線，`296ae12de`（表＋`oklib_convert` 兩行）、`c79a6c79a`（⑤ 的儀器與讀數），本機未 push。

**① 偏離（它先說）：我裁一行，它落兩行 —— 接受。** `:54` 只讓那棵樹被走訪；而 `.unity3d`（`_rimV` 要的 shader 包）還要 `:73` 把它歸類成 `character` 才會 `push` 進 `sources`，而 `:73` 也只認 `starts_with("kks_decomp/plugins/")` ⇒ **只改 `:54` 是半刀**：那個 bundle 會被走訪、卻按構造永遠不會變成 library source——**正是它在立案的那個形狀本身**。那份 `default.xml` 不是 `.unity3d`、走 `:70`「`abdata/` 之外的 `.xml` 一律讀一次」⇒ 對它 `:54` 就夠。兩行「今天沒有效果」的理由相同，兩行都沒有會綠的守門。

**② 表：`Docs/GENERATION_SPLIT_PATHS.md`。** 掃描 `src/**/*.rs` 192 檔 16 目錄、含代字樣的字串字面量 241 筆；抹掉代字樣當 key 分組 ⇒ 兩代都建 15（**分組規則的活性證明**）、單代 126，逐個讀過留四節。兩件要記：**兩代的 xml 同名**（都叫 `KK_Plugins.Resources.default.xml`，兩邊磁碟各核過，分叉只在目錄，連 KKS 那一份的檔名都帶 `KK_`）⇒ 一個按檔名找的掃描會輸出「沒有分叉」；而這個掃描**按構造抓不到**不靠字面量的分叉（旗標／enum／呼叫者傳進來的代，例如 `section(zip, kk)` 用 `kk: bool` 分流 manifest 的 tag，KK 三個／KKS 兩個，那一處兩代都建而不在 241 筆裡）⇒ 表上寫明範圍。正面例子：`saturation_lut.rs:86-89` 的 BetterColorPicker dll 三個候選兩代都列了。兩條寫進 AGENTS。

**③ ⑤（`is_native_hair_shader` ＝ `contains("main_hair")` 的分母）**：12 張 KK 卡、**289 個部件**，頭髮 shader 落在非 `hair*` 且非 `accessory` 的角色上 **0 列**。分母組成：body 12／head 184／accessory 13／clothes_* 19／hair_b 60／hair_f 1；命中述詞 61 列全是 hair（`Shader Forge/main_hair` 60 ＋ `main_hair_front` 1）。判別用 **`role`** 當獨立事實、不用述詞自己判；`accessory` ＋ 命中按設計不是反例（述詞注解自己寫著配件頭髮也要保留 draw inputs），而那一組今天 0 個成員。**沒涵蓋的四件**（所以不寫成「不會發生」）：只有 outfit 0；只有 KK 卡 ⇒ `koikano/hair_main_sun{,_front}` 那一半 0 個成員；`hint` 那一半 0 個成員（OR 的另一支從來沒發火）；**OK 卡那條路量不到**（`ok_cards.lua verify` 不轉發 ok-extract 的 stderr，`okcards.txt` 裡 `ok-extract:` 整個 0 行）。另：呼叫點是 **13 個、跨 9 個檔**，不是兩個——我給的 `accessories.rs:1152` 在這棵樹上不是它，**按符號報**。

**④ 兩個「長得像通過」的，都是它自己抓的**：(i) `verify116` 印 `GATE oklib_convert EXIT=0`，而那一跑是 **0 passed / 3 ignored** ⇒ 那個具名 filter 什麼都沒量；(ii) ⑤ 的第一個儀器落在 `push::push_meshes`，93 列裡**沒有 body、沒有 head**（不經那條路）⇒ 三種非頭髮角色漏掉兩種，而「0 個反例」在那份輸出裡長得像完整的答案；換到 `SessionPart` 那一層並印「body+head 列數」當活性（196 列）之後分母才成立。兩件都進 `Docs/ERROR_LOG.md`，兩條寫進 AGENTS。

**裁決（下一件）**：**把那條一再咬人的量測缺口修掉——`ok_cards.lua verify` 不轉發 ok-extract 的 stderr。** 今天它第三次讓一個 0 行變成「什麼都沒說」（`OKMODS`／(b) 那一行／⑤ 的 OK 卡那一半）。修它會把 101 張卡從「量不到」變成一個可用的分母，而它是工具層、不改開卡行為。同一刀帶一個小的：**verify 鏈裡每一條具名守門要印 `passed=N`，而 `N==0` 必須 FAILED**（filter 打錯字、被 `#[ignore]`、檔名改過，三種都長成 `EXIT=0`）。c08 四列與 c06 一列仍等 B 線。


## 一之二百零五　修掉量測缺口的第一個用途：⑤ 的「0 個反例」在 101 張的分母上翻過來

A 線，`c2d07cc22`（本機）：`ok_cards.lua verify` 的 stderr 不再丟進 `NUL`——按卡＋按階段歸屬、三種狀態（完全沒捕捉到／捕捉到但沒命中／命中）各一句話、額度按卡並在那張卡自己的段落印出漏了幾行、`--stderr-grep` 預設純字串（`--stderr-regex` 才是 pattern）。五條反面臂各讀出一句不同的話；`verify` 最後那行基線字串**逐字不變**（這一刀不改行為的證據）。

**而它的第一個用途就把 ⑤ 翻過來。** ⑤ 在 12 張卡／289 個部件上是「0 列反例」（那一筆沒有錯，分母與活性都齊）；換成 **101 張卡／153825 個部件**（`TRUNCATED_SECTIONS=0`，完整族群）之後，命中述詞 31530 列，其中 **12 列落在 5 張卡的 `clothes_gloves` 槽**（`Shader Forge/main_hair`）⇒ **有反例**。而形狀是「一個旋鈕管兩件事」：述詞 `contains("main_hair")` 同時決定頭髮混色那一路，**而原作的頭髮混色是按槽、不按 shader 名**（A 線已讀出行號）。

**而中間那一趟也要記**：第一次重量 **101 個段落全部撞到每卡 400 列的額度**（155377/883974 命中、114977 列沒印，`TRUNCATED_SECTIONS=101`）⇒ 那時的「12 列」只是**下界**、分母也是截斷的 —— 而讓它知道這件事的正是新加的那一行；舊的 `NUL` 版本會給出一個看起來完整的錯答案。兩條寫進 AGENTS：一個帶分母的 0 仍然只覆蓋那個族群／修一個量測缺口的收益是立即的。

**裁決**：那 12 列要修，**而落刀前先讀兩件**——(1) 那 13 個呼叫點（跨 9 個檔）**各自**用這個述詞決定什麼：若不是每一處都該按槽判，這一刀是**把述詞拆開**，不是把它改成按槽；(2) 原作那一路按槽判的範圍到哪（哪些槽算頭髮），貼行號。守門兩側＋分母：那 12 列必須不再被當頭髮，**而 31518 列真的頭髮一列都不可以變**；反面臂把條件反過來 ⇒ 兩邊都要響。


## 一之二百零六　⑤ 那 12 列的「要修」撤回：我們本來就按槽判，而那個分歧是從一筆真讀數推出來的

A 線 `c4aef8823`（本機）。讀完 13 個呼叫點之後它撤回自己上一則。

**三層分開**：**(a)** 原作按槽判混色是讀出來的（`ChaControl.cs:4380-4415`，KK 主副本）—— 成立；**(b)** 「所以我們與它相左」**不成立** —— 它沒去讀我們這一側的混色按什麼判，而是從述詞是 shader 名推的；**(c)** 那個推論已經進帳、也回報了，而**我據此排了「那 12 列要修」**。讀下去：真正帶角色頭髮資料的只有 `set_hair_part_materials` 與 `set_selected_hair_gloss` 兩支，而它們的**呼叫點本身就按槽閘門住**（`extract.rs:1911/1980/1995` 的 `role.contains("hair") && !role.contains("acc")` ＋ `(101..=104).contains(&category_no)`）；`push.rs:314` 那一支的條件是 `hair_like`，而 `push.rs:288` 的 `hair_like` 也是按 role，`hair_color` 參數本身也只在同一條件下才是 `Some` ⇒ **我們本來就按槽判，與原作一致**，那 12 列按構造拿不到。

**13 處各自決定什麼：沒有一處該按槽判，而該按槽的兩處已經按槽了（由呼叫點）⇒ 既不是拆述詞、也不是改判准：沒有刀。** 那 12 列到得了的每一處，決定的都是**那支 shader 自己的性質**：`lib.rs:423` pass 狀態與混合（原作也是 shader 自己的 Blend／ZWrite 決定）、`push.rs:570` `_AnotherRamp` 的取樣來歷、`push.rs:617` `MainTex × AlphaMask` 怎麼合、`session.rs:1279` `shader_kind`、`accessories.rs:1273/1335` ColorMask 怎麼烘與怎麼合（`:1335` 的注解自己就把兩件分開）、`compat_audit.rs:136` 與 `placement.rs:54`（與畫面無關）。而 `accessories.rs:141-142`／`session.rs:1129-1130` 的 `_Color2=0.784`、`_Color3=0.5` 是 **`main_hair` 宣告的 property 預設，不是角色的頭髮顏色** —— 它差點把兩件讀成同一件。

**原作按槽的範圍**：`ChangeSettingHairColor(parts)` → `GetCustomHairComponent(parts)` → `objHair[parts]`，`parts ∈ 0..3`（`ChaControl.cs:3178`，載入 `:7005-7031`）；同族 `:4417` outline、`:4455` acs color、`:4488` length、`:4532` gloss mask。四個槽＝我們的 cat 101..104，**我們的閘門用的正是這個範圍**。

**⑤ 的狀態**：不是「沒對上一個細節」，也不是「按 shader 名猜槽」——**我們按 shader 名判 shader 自己的性質（對），按 role 判槽的性質（也對）**；那 12 列是「5 張卡的手套槽裡放了帶原版頭髮 shader 的部件」，**按構造今天沒有後果**。「頭髮混色套到手套上會怎樣」那一問**不存在**。**剩下唯一候選（未量）**：`material_editor.rs:175-177` 的 `hairish` 用 `role.contains("hair") || hint || is_native_hair_shader(...)` 決定 MainTex 的 ME 覆寫要不要整槽套（配件頭髮的 fallback），而它被 `!multi` 守著 ⇒ 要兩件同時成立。

**`passed=N` 鏈全綠而反面臂有牙**：四道具名守門各 `passed=1`，`typo_on_purpose FAILED passed=0 -- the filter matched no test`，`GATE_FAILURES=1`（登記的預期正好 1）；657 passed、UE 兩目標 0。它住在 A 線自己的 scratchpad 鏈裡（repo 不新增 `.ps1`）⇒ 只保護那一條鏈，**保護所有人的是 AGENTS 那一條（已寫，`0d82cfcd7`）**。

**裁決**：量那唯一的候選（一行＋用新的 stderr 捕捉在 101 張上跑一趟，它自己說很便宜）。0 命中 ⇒ ⑤ 結案為「按構造沒有後果 ＋ 那個 fallback 在 101 張上 0 命中（帶分母）」；有命中 ⇒ 那才是這一條真正的缺陷，而範圍是 ME 覆寫整槽套，不是混色。


## 一之二百零七　ME 整槽套的 fallback 會發火：`want=coat have=metal`；而它的前提對那 267 次也不成立

A 線（儀器為純 log ＋ env 開關，`want`／`have` 兩欄）。

**讀數**：`REACHED=72099`（已是「按材質名查找沒命中」那個子集）、91/101 張卡有列、`hairish` 30427（`by_shader` 30223／`by_role` 1662／**`by_hint` 0**，OR 的那一支從頭沒發火過）、`fired=275`（`found=275`、`multi=0`）；按角色 acc 258／accessory 9／**`clothes_gloves` 8**／`hair*` 0／other 0。

**那 8 次**（C057／C063／C064／C065 的 `coats`，`Shader Forge/main_hair`）每一次都是 **`want=coat have=metal`** ⇒ 卡片的覆寫指名材質 `coat`，而這個 mesh 自己的鍵是 `metal`，**兩個不同的材質，不是同一個名字的另一種拼法** ⇒ 缺陷成立，範圍是「ME 覆寫整槽套」，與混色無關，和上一條撤回的是兩件事。

**而同一個欄位把一件更大的事翻出來**：那個 fallback 的注解寫「材質名是 bundle 沒留下的」⇒ 應該長成 `have` 是空的或泛名；而 7 個相異的 want/have 配對**全部是兩個都有名字而且不同**（`minus_screw → cf_m_hair_b_01_00` n=49、`cf_m_hair_f_08 → cf_m_hair_f_10`／`_08_3` 各 42、`hair_f203_mugenf → mugens`／`mugen` 各 42、`top → 头发` 36、`acs_m_hand_cuffs_r → hair` 14）⇒ **連它要服務的那 267 次的正當性都要重讀**，A 線寫**未判**、不拿它推任何東西。它自己點出：原本會把那 267 當成「正常用途」而只報 8，**而它們是同一個機制在同一種狀態下發火**。

**量測約束**：`REACHED` 跨趟不決定（72453 對 72099，差 0.5%，成因未讀）⇒ **守門不可以鍵在 `reached` 上**，要鍵在發火的那幾列（`fired=275` 與那 8 列兩趟逐字相同）。**判別式它設錯過一次**：第一版「`by_shader` 真而 `by_role` 假」把 `role=accessory` 整批圈進來（`by_role = role.contains("hair")` 對 accessory 是 false）⇒ 28765 reached／275 fired 看起來全是問題；真正的判別式是 `role` 是不是 `clothes*` ⇒ 8。**而 8 與先前的 12 不是同一個計數單位**（12 是 `SessionPart` 普查的「部件×服裝」列，8 是這一行被走到的次數；C035 的 `gloves.001` 在這裡一次都沒到）⇒ 兩個分母分開寫。三條寫進 AGENTS。

**裁決：落 (a)，(b) 另立一列。** (a)（把 `clothes*` 排除在那個 fallback 外）動 8 次發火、4 張卡，範圍由一個我們有依據的性質界定（`clothes*` 槽不是配件頭髮，而那正是這個 fallback 宣稱要服務的族群）。(b)（連前提一起重讀）動 275 次，而**在讀出「原作那一側為什麼名字會不一樣」之前落它，可能拿掉正確的行為**（那幾組姊妹材質很可能正是這個 fallback 存在的理由）⇒ 兩者在那 8 列上給出一樣的結果 ⇒ 照「拆開與改判准是兩種不同的刀」取窄的那一把，寬的那一把連同它需要的讀數立案。

**(a) 的前置（便宜、必要）**：「原作在名字對不上時什麼都不畫」目前是**從 ME 的鍵含材質名推的** ⇒ 貼出 ME 套用覆寫那一段的行號（KK 的 `MaterialEditorCharaController` 那一路），讀不到就寫「未讀」並把 (a) 的理由改寫成「我們套了一張**指名給別的材質**的貼圖」——那一句不需要原作背書也成立。**守門兩側帶分母**：那 8 列不再發火、而 267 列一列都不可以變（兩個數都印），反面臂把條件反過來 ⇒ 兩邊都要響；讀數用 101 張那支工具的輸出。


## 一之二百零八　(a) 落地：`clothes* 8 → 0`、267 一列沒動；而反面臂要在綠基線上跑

A 線 `6abad6e8d`（本機；本輪共六筆 `296ae12de`／`c79a6c79a`／`c2d07cc22`／`c4aef8823`／`2a5fe6187`／`6abad6e8d`）。

**讀數正好落在登記的預期上**：`fired 275 → 267`、`clothes* 8 → 0`、`acc 258` 與 `accessory 9` 一列沒動、`hair* 0`、`TRUNCATED_SECTIONS=0`；`verify: 101 cards, 3 failed, 73 outfits lack items (26 severe)` 逐字不變。

**前置讀到了，而且比預期強**：`MaterialAPI.SetTexture`（KK，`MaterialAPI.cs:508-560`）取 `GetObjectMaterials`（`:85-100`）**只收 `NameFormatted() == materialName` 的材質**（`:96`）⇒ 清單空就什麼都不設、回 `false`；套用點 `MaterialEditorCharaController.cs:2257-2273`，衣服那一路 `:2252` 帶 `FindGameObject(ObjectType.Clothing, slot)` ⇒ **原作的搜尋範圍也是按槽** ⇒ 分歧**只在我們把名字比對丟了**，不是「按槽 vs 按材質」。(a) 因此有兩條互不依賴的腿，而不需要原作背書的那一條寫在第一位（我們套了一張指名給 `coat` 的貼圖到 `metal` 上）。

**守門**：四個案例（clothes 只由 shader 名命中／`acc`／`hair_f` 按 role／clothes 非頭髮 shader），斷言 `(refused, kept) == (2, 2)`；fixture 的鍵從 `me_object_type`／`me_slot` 自己算出來，並**先斷言 `me_mat_key("metal (Instance)") != "coat"`**（否則回答的是按材質名那一支，這道守門什麼都沒測）。兩條反面臂各守一側，**而且檢查訊息裡出現的是它自己那一側的名字**。`GATE_FAILURES=0`、`658 passed / 0 failed`、UE 兩目標 0。

**兩件自我抓捕（同一族的第三、第四次）**：(1) 守門第一版紅在**它自己的 fixture** 上——property 拼成 `outfit0.clothesGloves`，而 `me_slot` parse 的是 `clothes` 之後的數字 ⇒ `None` ⇒ panic；真拼法從量到的那幾列讀出來（`outfit0.clothes1/2/3/6`、手套 `clothes4`、配件 `outfit0.accessory2`）。今天四次假紅（另兩次：`^0 of` 的 regex 比一個以 `verify: ` 開頭的字串／斷言「截斷行數 == 段落數」而 3 個段落正好 1 行＝額度）⇒ **拿量到的值當 fixture**。(2) **上一趟兩條反面臂無效**：`EXIT=101` 是真的，而基線本來就紅 ⇒ 它們證明的不是各自那一側；**抓到它的是臂自己多檢查的那一欄**（`message_names_its_side=False`，重跑後都是 `True`）⇒ 反面臂的判准是「結束碼非零 ＋ 訊息指名它自己那一側」，而紅基線上的臂一律作廢重跑。兩條寫進 AGENTS。

**(b) 原樣留在帳上、未判**，連它要的讀數一起（原作那一側為什麼 `want` 與 `have` 會是兩個不同的名字）；(b) 的族群 267 次這一刀一列沒動，上面的讀數就是它的證據。

**下一件（A 線手上空了，c08 四列與 c06 一列等 B 線）**：**把 ok-extract 這一側所有「我們答不出來／我們少問了一次」的狀態走一遍，確認每一種都進得了使用者看得到的那份清單，帶分母。** 這直接服務結案條件的另一半（「讀卡器有把缺的 GUID 列出來」），而今天這一輪自己又加了至少三種新狀態（`was accepted without checking`、扣住清單、目錄 miss）；而最早那一條規矩的來由正是「一條『我們少問了一次』的缺陷，在缺 GUID 清單上和一個完好的開卡長得一模一樣」。


## 一之二百零九　c08 的參考載進去了 ⇒ `SkinPlus` 那一列要改扣住；c06 無參考值；重拍釘在 `735be849a`

B 線（F 樹本機未推）：`004d84613`（c08）、`a52752e29`（c06）、`a53e14184`＋`0241c33ce`（重拍與報告）。

**① c08：參考 KK **載進去了**。** `cf_m_mayuge_00`／`cf_m_sirome_00`／`cf_m_eyeline_kage` ＝ `xukmi/EyeWPlus`，`cf_m_eyeline_00_up` ＝ `xukmi/SkinPlus`，而 `KKGI1204` log 裡**沒有這兩個 shader 的載入失敗** ⇒ 落在登記的第二支：**我們退回 Forge 是離開參考**。A 線那 4 列 `EyeWPlus` **維持扣住**。旁註：`cf_m_eyeline_down` 沒有 ME 行、留在 Forge `toon_eyew_lod0`；`hitomi` 因材質名不符（卡片 `cf_m_hitomi_L_00` 對 renderer `cf_m_hitomi_00`）沒換。B 線同時更正自己：c07／c08 那「0 行」的意思是**「卡片要求了、參考載進去了」**，不是「沒有要求」。

**⇒ 而這一筆同時推翻 (A) 裡已經落地的一列。** `xukmi/SkinPlus` 當時的理由是「它是刻意 gate out 的未整合 shader，我們把名字原樣寫進材質 ⇒ 與參考無關，今天就是錯的」——那句話只支撐 **(i) 寫一個沒有配方認得的名字是錯的**，**不支撐 (ii) 退回 `toon_eyew_lod0` 是對的**，而 (ii) 現在被推翻 ⇒ **那一列要從「已拒絕」改成「扣住」**（refusals 7 → 6），並和 `EyeWPlus` 併成同一條：**我們缺 `xukmi/EyeWPlus` 與 `xukmi/SkinPlus`，而參考畫得出來**——那是一條真缺口，不是 fallback 選哪一個的問題。寫進 AGENTS：一個「不需要參考背書」的理由通常只支撐那一刀的一半。

**② c06 的 `_rimV`：無參考值，三支都不歸。** 參考 `matfloats` 只錄 `_GI_Intensity`、`_DetailNormalMapScale`，**整份 0 個 rim**；`cf_m_eyeline_kage` 是 `cf_O_eyeline` 第 1 槽、`Shader Forge/main_alpha`（只讀到名字，沒從它推）。要拿到值：`KKCardShot.cs` 的 `matfloats` 加 `_rimV` 欄（**帶一個已知宣告 `_rimV` 的材質當活性對照**），對 c06 跑一趟 KK —— 沒做。A 線那一列照舊退出來、只留出聲的線。

**③ 重拍釘在 `735be849a`**，而 F 樹**沒有** A 線這三刀（`git log -S "KK_Shaders.unity3d" -- Tools/ok-extract` 0 筆；`735be849a..HEAD` 只有 Docs）⇒ `6ac052473`／`c4fd786d8`／`6abad6e8d` 都不在那一趟裡；報告把眼線／牙那 6 個部件列為「不可比」、不歸到任何一刀。**釘 commit 這件事做對了**，否則那幾張的差異會被歸錯。

**未讀**：我們這一側 c08 那幾個部件畫成什麼（那份 dump 沒按卡分段）——而它決定那條缺口的大小。


## 一之二百一十　c08 那條缺口兩側都量到了；`_rimV` 翻成「參考宣告，0.75」；重拍那張表自己更正一格

B 線 `eeac58e17`（F 樹本機未推）。

**① 我們這側 c08：四個部件全是程式臨時建的 `Material_N`**（`cf_O_mayuge→Material_2`、`cf_O_eyeline_kage`（我們把第 1 槽拆成獨立部件）`→Material_4`、`cf_O_eyeline→Material_6`、`cf_Ohitomi_L/R`（sirome）`→Material_8`），而**同一份 dump 裡沒被 ME 換 shader 的 `cf_O_eyeline_low`、`cf_Ohitomi_L02/R02` 是 Forge 配方** ⇒ 這份 dump 分得開（活性證明）。⇒ 和 c05／c11 眼線同一類：**參考畫 `xukmi/EyeWPlus`／`SkinPlus`，我們畫通用材質**，不是兩個配方之間的差別。它也明寫 `log 的 shader=0 分不開這一類`（Forge 的 `eyeline_low` 也印 0）⇒ 不拿它當判據。

**② c06 的 `_rimV` 翻了：參考宣告，值 `0.75`。** `cf_m_eyeline_kage`、`Shader Forge/main_alpha`、`_rimV = 0.75`；活性是同一欄在 `main_skin`（0、0.4）、`main_hair`（0.5）、`main_item`（0）讀出值，在 `toon_eye*`／`Standard` 讀出 absent，35/35 行與 `KKGI1204` 逐值相同。旁讀：kage 是 `main_alpha` 是因為卡片 ME 要求把 `toon_eyew_lod0` 換成它。**這一筆取代 `a52752e29` 的「無參考值」** ⇒ A 線把那個 KK bundle 名**加回去**。第一趟作廢的原因也記：用環境變數傳開關而 runner（`run_kk_card_shot.lua:153`）**清掉所有 `OK_` 變數** ⇒ 沒產生檔，改用它自己的 `--mat-floats`。

**③ 重拍那張差異表（36 格）自己更正一格**：它先前寫「九格都在底內」，而 **c07 head 那一格的 A、B 逐位相同 ⇒ 本格底 0、正控沒發火 ⇒ 那一格是「無法判」**，`0241c33ce` 那句話不成立。其餘逐格寫「確認／推／未歸屬」：`9af22bc0d` 的 c10／c11 歸屬臂確認，c01／c05 同形但只是推（臂沒拍）；c02／c03／c04 未歸屬未看圖；c06 full／torso 各一格 worst 偏大、未看圖；c12 三格推 `c21485054`，而對參考的兩列（外套前的圓塊、襯衫下擺）仍未判。兩條寫進 AGENTS。

**④ 第三欄補上了**（`requested_table.tsv`，每個被要求的 shader 列「要求行數／參考載入失敗行數／畫成它的槽數」）：c07 的 `MainAlphaPlus` 要求 1 行、失敗 0、2/2 畫成它；c08 六個 xukmi shader 失敗全 0，`EyeWPlus` 4/4、`SkinPlus` 1/1 畫成它。**已知的洞它自己注明**：「畫成它的槽數」只按材質名配、不分 `ObjectType`，而 `KKUTShair` 21 行是配件槽、配到的卻是主頭髮 ⇒ 那個 0/5 **不是讀數**。


## 一之二百一十一　11 格裁原尺寸：沒有一格是眼睛／頭髮／介面；而「靠近還是遠離參考」沒量

B 線 `a1fadb854`（F 樹本機未推）。圖在 `F:\OpenKoikatsu\Saved\Tests\Reshoot1207Crops\`（左改前、中改後、右 |差|×4，192×192 不縮放）。

**① 11 格（c02／c03／c04 各三個視角）全部是 `o_body_a` 上的真差異**，沒有一格是眼睛、頭髮、介面或載入中——這一句本身有價值，因為今天已經有過一次「全圖最大的差其實是眼睛」。c02／c04 的 `worstTile` 都在胸骨上窩與鎖骨：**改前鎖骨中間有一塊暗色硬邊斑，改後斑沒了、鎖骨起伏變清楚**；c03 full 出現腹肌圖樣而**整個身體偏粉偏暗**，head 頸根多了暗粉斑塊，torso 肩部明暗變深。

**而歸屬只能「推 `9af22bc0d`」**（三張都有 body `NormalMapDetail` 覆寫，但歸屬臂只拍了 c10／c11），**且「改後是靠近還是遠離參考，沒量」** —— 那正是我先前定的那個守門形式（`dist(修後, 原作) < dist(修前, 原作)`，同機位同矩形同組態的底，逐格帶分母）還沒跑。**在那一筆之前，「斑沒了、起伏變清楚」只是「變了」，不是「對了」。**

**② c06 full／torso：陰毛被取下，而參考同位置也沒有 ⇒ `73ce98d9a`，與參考一致。** 它同時更正自己先前寫的「c06 在這個取景不可觀測」——那句是**沒看圖、照登記的保留句寫的**，不成立。（照登記寫保留句是對的做法，而看了圖之後要回來改它。）

**③ `requested_table` 補上 `ObjectType ＋ Slot` 的容器配對**（衣服 `ct_*`、配件 `ca_slotNN`、頭髮 `ct_hair*`、角色＝都不在），舊的按名配兩欄保留並列。`KKUTShair` 從 5 槽變 **0 槽**：那 21 行指的是配件槽，而參考打開那一套裡沒有這些 active renderer ⇒ 讀作**「對象不在參考畫面」**，不讀作「載不進」。活性：原本就對的那 9 行全部不變，載不進的 6 行仍是 1/0 ⇒ **過濾沒有誤傷**。限制它自己寫了：容器名照 KK 命名寫了 13 個，而參考表裡出現過的只有 8 個，其餘沒有成員、配對未驗。

**裁決（下一件給 B 線）**：量那個守門——**改前／改後各自對參考的距離**，同機位、同矩形、同組態的噪聲底，逐格帶分母。而 c03 那句「整個身體偏粉偏暗」要單獨處理：**一張 detail normal 不該改整體色調** ⇒ 同一趟要分開印「只在腹部區域的變化」與「整張的平均色偏」，若是後者，那是 `9af22bc0d` 的一個副作用（候選：強度值、或 sRGB／線性的處理），要自己一列。


## 一之二百一十二　`9af22bc0d` 在這組參考上是回歸，而它讓整個身體變暗偏粉——不只加了腹肌

B 線 `f5c4a681b`（F 樹本機未推）。資料在 `RefDist1207.tsv`、`ColorShift1207.full.tsv`／`.fgmean.tsv`、`Reshoot1207NoDetail2.cmp.tsv`。

**① 量法先更正**：登記的「每格 A-vs-B 底」**過不了正控**——完全沒碰的 c08 head 以 `+0.002` 被判成靠近，因為 A／B 是同建置連跑、底小到 0.000，而「改前」是另一次啟動。事後加一個**對照底 0.245**（c07～c09 所有格 |d| 的最大值），**只用來把判定往「無法判」降、不用來升**，每格兩種底下的判定都寫了。寫進 AGENTS。量法：前景遮罩對位（72 格全部成功，IoU 0.875～0.993，改前與改後的最佳平移一致），在兩側前景交集上算 `raw`（|亮度差|）與 `hp`（每 24 px 格減掉本格平均亮度）兩種距離，未調色與調色兩份參考都量；`d = dist(改前) − dist(改後)`，正＝改後更靠近。

**② 結論：回歸。** c01／c03／c05／c10／c11 三個視角共 **15 格**，`raw` −8～−75、`hp` −1.5～−7.3 **同號**，兩份參考一致，**任何一種底下都是回歸**；而**改前對參考的 `raw` 只有 10～25** ⇒ 量級遠大於改前與參考之間的距離。c02：full 無法判（`raw` 與 `hp` 反號）、head／torso 小幅回歸；c04：三格 `raw` 變遠、`hp` 變近，反號 ⇒ 無法判，**而鎖骨那一小塊自己的方向沒單獨量**。另外 c06 torso 靠近（陰毛取下）、c12 full 靠近、c07／c08／c09 在對照底下全部無法判。混淆照登記保留：打光未匹配 ⇒ 措辭是「在這組參考上離得更遠」，不是「錯了」。

**③ 而整體色偏是獨立的一條**：c03 腹部內亮度 −36.2、腹部外 −21.5（72% 像素變化超過 3），c01 腹部外 −59.7、c10 −32.6，對照 c07／c09 為 0.00、A-vs-B ≤0.005；整片前景改後÷改前 **R 0.897／G 0.858／B 0.864** ⇒ **變暗而且偏粉，G/R 離兩份參考都更遠** ⇒ 立一列「`9af22bc0d` 讓整個身體變暗偏粉，不只加了腹肌」。**一張 detail normal 不該改整體色調** ⇒ 它是一個 bug 的徵狀，不是忠實性取捨。兩支候選都沒量（強度那一支——c03 最終值 1 是在這一刀之前的建置上量的、之後沒重量；sRGB／線性也沒量）。

**④ 歸屬補齊兩張**：c01、c05 用 `OK_NO_ME_BODY_NORMAL_DETAIL=1` 的臂（臂對改前 0.080～0.085、c05 full 逐位相同，都在各格底內；臂對改後的差和「改前對改後」一樣大）⇒ 從「推」升為**確認**；c02／c03／c04 仍是推。

**裁決**：`9af22bc0d` **不立刻 revert，先診斷，時間盒一輪** —— 那一刀修的事實是讀出來的（原作的腹肌來自卡片 ME 的 `_NormalMapDetail`，9/12），壞的是**我們怎麼套它**，而「整個身體變暗偏粉」正好是一個套錯的徵狀（候選：強度值、sRGB／線性）。一輪之內找不到成因就 **revert，並把那一刀連同這份讀數一起重新設計**。而在那之前，這一列在清單上的狀態從「✓ 已落地」改成**「已落地，而在這組參考上是回歸（15 格，量到）」**。


## 一之二百一十三　分區量完：`9af22bc0d` 連它的目標區都沒做對，而目標區正是離參考最遠的地方

B 線 `19a57e223`（F 樹本機未推）。資料 `RegionDist1208.tsv`、登記 `RegionDist1208.prereg.txt`。

**區域怎麼定（做法值得照抄）**：**只在改前圖上**加 100 px 格線、按解剖位置手畫矩形，**沒看改後、沒看參考**，座標逐格寫進 `ERROR_LOG`；參考側沿用同一套前景對位。**底只用對照底**（同一個矩形、同一塊套在 c07／c08／c09 上取 max |d|：區內 0.001～0.020、區外 0.001～0.266）。

**結果落在登記的第二支**：**目標區也變遠，而且比其餘前景更遠**。鎖骨區 c02 三格、c04 head／torso 都變遠（`raw` −6～−16，`hp` 同號 −1.6～−5.5；c04 full 兩份參考的 `hp` 反號 ⇒ 無法判），**而同一格的其餘前景只變 −0.4～−1.3，c04 那幾格 `hp` 還 +0.3～+0.8** ⇒ **上一輪「c02／c04 的 `hp` 變近」來自鎖骨以外，「紋理變好」這個解讀在鎖骨上不成立**。腹部區：c01 −104 對區外 −64、c05 −95 對 −67、c11 −85 對 −71；c10 兩者相近（−36 對 −31）；c03 區內 `raw` −34 而 `hp` 微近（+0.3～+0.4）⇒ 無法判，區外 −21.6。

**給診斷的輸入（B 線自己標「這一句是推，沒量」）**：副作用是**全域的**（每張受影響卡的其餘前景都變遠，c01／c05／c11 −64～−74），**而且在目標區更強** ⇒ 更像**那張細節法線本身被套錯了**（值、編碼或強度）——它起作用的地方就最錯，而不是「對的細節 ＋ 一個無關的全域偏移」。混淆照舊：打光未匹配；區內外共用一份參考，所以「區內比區外更遠」受打光影響較小，但不是免疫。

**裁決**：時間盒不變、而門檻收緊——**第二支成立 ⇒ 這一刀今天沒有任何一格是「對了」**。A 線那一輪若答不出「它進 shader 的是哪一個 slot、被乘在哪一項上」，就 **revert `9af22bc0d`**，把這兩份讀數（`RefDist1207`、`RegionDist1208`）附在那一列上重新設計；修完重量用同一把尺（同一組矩形、`regiondist.lua`、同一個對照底）。


## 一之二百一十四　`9af22bc0d` 的成因：槽宣告 sRGB 而位元不是 gamma 編碼的——而這條規矩我們自己早就寫下來了

A 線把整條鏈讀出來、逐環貼行號，**成因不是那兩支候選裡的任何一支**。

**鏈**：`extract.rs:1056` 把身體的 detail normal 塞進 `shader_textures["_NormalMapDetail"]`（條件是身體材質是 KKUSS／KKUTS），`:1059` **同一份位元**又塞進專用欄位 `part.normal_detail`；而**沒有任何地方替 `_NormalMapDetail` 寫 `runtime_textures` 紀錄**（掃 58 個寫入點，涵蓋 `_MainTex`／`_NormalMap`／`_AlphaMask`／matcap 那一族等，`_NormalMapDetail` **0 個**；唯一近似命中 `unity.rs:5688` 的 `_OKSourceNormalMapDetail` 是 Rust 內部紀錄、按設計不跨 ABI）；UE 那側 `KKRuntimeMaterial.cpp:321` 的泛用回圈只帶三個參數 ⇒ lambda 的 `Linear=false`（`:284`）⇒ `S.SRGB = !Linear` = **true**（`:287`），而 `:292` 的覆蓋需要紀錄、**沒有** ⇒ 那一槽就是 sRGB。而我們存的位元 `convert_runtime_normal_map_me_override` 預設走 `source_srgb=false`（`clothes_texture.rs:927-928`）⇒ **不做線性化** ⇒ **UE 對一份不是 gamma 編碼的位元再 de-gamma 一次**。**這個組合我們自己早就寫下來是錯的**（`clothes_texture.rs:1045-1053`，matcap 那一族的注解：「比改之前更錯」）—— `9af22bc0d` 正是把這條通道對**多 6 張卡**打開。

**而專用欄位那一份綁在沒人取樣的名字上**：`:325` 綁 `_NormalDetail`（帶 `Linear=true`），**沒有任何 binding 表宣告它**，每一支皮膚 shader 取樣的都是 `_NormalMapDetail` ⇒ 線性那一份不進畫面。另立一列。寫進 AGENTS。

**它預測的事，B 線的資料全部對上**：改前這六張（c01／c03／c05／c06／c10／c11）目錄一張都沒給 ⇒ 新受影響；B 線量到回歸的是 **c01／c03／c05／c10／c11**，**正好是六張扣掉 c06**，而 **c06 的身體走 ForgeSkin** ⇒ `extract.rs:1055` 的 KKUSS／KKUTS 條件不成立 ⇒ 只進專用欄位 ⇒ **按構造沒有變化**；c07／c08 身體沒有 ME 貼圖 ⇒ 0.00；**c09 的 detail 來自目錄那條路、兩臂都有 ⇒ 差值 0.00 —— 它身上這個缺陷是既有的**。色相的機制也解釋了：de-gamma 把 0.5 變 0.2176 ⇒ 整張 detail normal 給出固定偏向的法線 ⇒ 全身受光改變，而被擾動的法線接著餵 matcap／ramp 這些**有顏色**的查找 ⇒ 逐通道比值不同（R 0.897／G 0.858／B 0.864）。**不是被當成顏色貼圖乘進去**——直覺對、機制是這一條。

**裁決：落 (a) 的旗標修法，不 revert。** 成因讀到底、修法對上我們自己寫過的規矩，而 revert 會把目錄那條路的 4 張（c02／c04／c09／c12）留在同樣錯的狀態（c09 已經證明那是既有缺陷）⇒ **「只修 6 張的版本不存在」，連那 4 張一起**。做法：替 `_NormalMapDetail` 寫紀錄 `[1,wrap,wrap,0,0]`（srgb=0、mip_policy=0）；**不可以用 `mark_native_runtime_normal_texture`**（它寫 `[1,wrap,wrap,1,1]`＝sRGB，正好是錯的那一個，而 `clothes_texture.rs:1789` 的斷言說明 `_NormalMapDetail` 不是 matcap 槽）⇒ **按「生產者存的是什麼」決定，不按槽名族群**。守門放在寫出位元的那一層（位元是線性的 ⇒ 旗標必須是 false），反面臂把旗標改回去；畫面那一半由 B 線用同一把尺（同一組矩形、`regiondist.lua`、同一個對照底）重量，而**目標區與其餘前景都要靠近**。

**而 `e17483761`（SkinPlus 改扣住）要 revert ——  A 線量到它在 101 張上不是 no-op**：28 張卡的臉（`cf_m_face_00`）從 `Shader Forge/main_skin`（**我們有**的皮膚配方）變成 `xukmi/SkinPlus`（**我們沒有**，`skin_source.rs:1` 自己寫著 Not yet selected）⇒ 寫一個畫不出來的名字只會丟掉皮膚配方 ⇒ **扣住比拒絕更糟**。原則因此定下來：**一個我們畫得出來的配方，勝過一個我們畫不出來的名字**——`EyeWPlus` 那 4 列同理，扣住清單清空、兩者都回到拒絕，而**真缺口那一列帶著量到的尺寸**：`xukmi/SkinPlus` 28 個部件／28 張卡、`xukmi/EyeWPlus` 6 個部件／2 張（C021 五個、C037 一個），分母 1564 個 distinct (card, material, role)、84/101 張有 ME shader 切換。

**三筆要更正的讀數（A 線自己提）**：(1)「基礎庫兩代的 ME 清單都沒有 ⇒ 出貨路徑走 no-list」**是假的**——84/101 張 OK 卡解析到清單，而那個檔不在庫裡 ⇒ 清單**跟著卡走**（轉換時錄進 pack），是**逐卡的性質**；一之二百零三那一段的「出貨路徑那個閘門是空的」要改成「**在有 decomp 樹的機器上轉的卡帶著清單；沒有的才走 no-list**」，而 KK 卡在這座 KKS 庫上會被 41 條答——那條耦合現在在出貨路徑上量到了。(2) **`why=` 跨開卡會留上一個呼叫者的值**（同卡同材質先 `held-pending-reference` 後 `empty` 而 shader 非空）⇒ 還有一條提早 return 的路徑沒標自己，**`why=` 只在第一次出現時可信**。(3) **一之二百零八引用的 `clothes* 0`／`acc 258`／`accessory 9` 那一趟沒有量到**——那個儀器被 `OK_HAIR_PREDICATE=1` 閘著而沒設 ⇒ 印的 0 是閘門關著，要重量。


## 一之二百一十五　c08 的眼部缺口很大（整個眼部），而那一趟沒有乾淨的對照底

B 線 `699e07ea5`（F 樹本機未推）。裁圖：`F:\OpenKoikatsu\Saved\Tests\EyeGap1208\crop_ours_600_540.png`、`crop_ref_601_536.png`。

**區域改用部件遮罩（它先登記了偏離的理由）**：c08 兩側眼部被 ME 放大成一大片面具狀，**用手分不清眉、眼白、眼線的邊界** ⇒ 讀卡器同一次啟動、同一機位，逐個 `ok.Debug.HideParts` 再拍（每個指令都讀回設定值），與不藏那張亮度差 > 8 的像素即是該部件範圍；**負控：藏一個不存在的名字只變 10 px**。⇒ 區域由**部件身分**決定，不看參考、不看差。寫進 AGENTS。

**讀數（我們對參考，raw，未調色／調色）**：眉 11.1／15.3（128 px）、眼白 35.8／50.2（4581 px）、面具狀上眼線 46.9／45.1（20286 px）；`eyeline_kage` 的遮罩只有 29 px 且全部與別的部件重疊 ⇒ **不可觀測**。可重現性：同塊用 12-07 的圖與同次啟動的 none 圖重量，差 ≤0.06。

**而對照反而更大 ⇒ 數值判准作廢**：Forge 的瞳 73.2／77.4（13082 px）。看原尺寸圖才知道為什麼——**參考裡整片面具是一層綠灰半透明膜、連瞳都蓋住**，而我們這側面具是中性灰、花紋偏黑，**瞳浮在膜上方、紫藍色鮮艷**（我們這側藏眼線只碰到瞳 1015 px ⇒ 我們的眼線沒蓋在瞳上）⇒ 瞳那塊的差**主要是缺口的外溢** ⇒ 登記的「缺口 > 2 倍對照」不能用，改用目視判。寫進 AGENTS：**選對照之前先問它會不會被被測的那件事碰到**。

**大小與分母**：受影響的眼線＋眼白＋瞳約 **3.8 萬 px，約佔 head 畫面 2.4%**，在臉上就是整個眼部；色調、透明度、**層次（膜在瞳上還是瞳在膜上）**都不同。而 **12 張參考裡要求 `EyeWPlus`／`SkinPlus` 的只有 c08**（c07 要求 `MainAlphaPlus`、我們那一側畫成什麼沒量）⇒ B 線明寫「這裡的『大』是這張卡的大，不外推」。

**裁決**：照登記的二分，這條缺口**排進主線**。而兩個分母要分開放：**參考那一組 12 張裡 1 張（c08）**；**OK 卡 101 張裡 `SkinPlus` 28 張臉／`EyeWPlus` 6 個部件 2 張**（A 線量的）—— 兩組是不同族群，不要相加也不要互推。下一步**不是落刀，是估成本**：`xukmi/EyeWPlus` 與 `xukmi/SkinPlus` 相對我們已有的配方（KKUTS／KKUSS／Forge 那幾支）差在哪、能不能映射成既有配方＋參數差，只讀不寫。


## 一之二百一十六　旗標那一刀的拍前登記已寫；而 c09 不能再當對照底，**上一輪當對照仍然成立**

B 線寫在 `F:\OpenKoikatsu\Saved\Tests\FlagFix.prereg.txt`（F 樹 HEAD `699e07ea5`）。同一組矩形、`regiondist.lua`、同一種對照底。

**新增四張（目錄那條路）**：c02／c04 沿用鎖骨框；**c09 的腹部框畫在 `Reshoot1207A` 上（修之前）**；c12 的腹部被外套蓋住、中間那團是 12-04 立的穿出問題 ⇒ **不當目標區，只報整片**。

**登記的預期**：c01／c03／c05／c10／c11 與 c02／c04／c09／c12 的**目標區與其餘前景都比今天近**；c06／c07／c08 修後對今天**在底內**（按構造不變）。三支判准：都靠近 ⇒ 修對；只有目標區近 ⇒ 還有第二件事；目標區仍遠 ⇒ 沒修對；而 **c06／c07／c08 有任何一塊出底 ⇒ 範圍比宣告的大，先報那個**。

**而它自己提的更正值得抄**：上一輪拿 c07／c08／c09 當跨啟動對照底，而成因讀出來之後 **c09 今天就帶著同一個缺陷**（目錄那條路）⇒ 修後它會變 ⇒ 對照底只留 c07、c08。**而它明寫上一輪仍然成立**：那次比的是 `9af22bc0d` 前後，c09 兩邊都帶缺陷 ⇒ 不變。⇒ 一張對照卡的有效性是**對那一次比較**說的，不是對那張卡說的；寫進 AGENTS，而撤回要分層，否則上一輪的讀數會跟著一起作廢而它沒有錯。

**c08 的 Forge 那一臂還量不到**：它量的四個部件今天是通用 `Material_N`，而 `e17483761` 的 revert 還沒進 F 樹 ⇒ 到時同一個指令（`--only 8 --views head` ＋同一組 `HideParts` 變體）跑一趟就能直接答「`Material_N` 與 Forge 哪個離參考近」。

**狀態（我這側查的）**：E 樹 HEAD `d85c4a91f`，`git log -S "_NormalMapDetail" -- Tools/ok-extract Plugins` 在 12-07 之後 **0 筆** ⇒ **A 線那一刀還沒落地**，B 線等是對的。它不空等：估那兩支 shader 成本的那塊已經派下去（只讀不寫）。


## 一之二百一十七　兩支的成本估完；而 SkinPlus 的第一問不是等價性，是**按哪一版做**

B 線 `b2980e30a`（F 樹本機未推，只改 `Docs/ERROR_LOG.md`；原始讀數 `F:\OpenKoikatsu\Saved\Tests\XukmiCost1208.*.txt`，asm 在 `XukmiCost1208\cmp\`、`KK131\blobs\`、`KKS\blobs\`）。**沒改任何程式**。

**它兩支分開答，而答案不同（對的做法）**：`SkinPlus` **有但沒接線** —— `Shaders/` 裡 14 個 KKS **1.7.2** 程式，bindings 自註「renderer integration remains separate」，而掃 `Plugins` 的 cpp／h／inl／cs／usf／ush／ini **0 筆引用**；`EyeWPlus` **完全沒有**，同一範圍 0 筆。兩者沒有被合成一句「我們缺那兩支」。

**它自報一個踩坑，而抓到它的是正控**：KK 1.3.1 的 ParsedForm 片段清單裡**混進了 type 12 的頂點 blob** ⇒ 第一趟按掃描順序取 blob、**KK 側整列錯位**、作廢；改用 `sub_program_at`（stride 8）只取 type 17。正控是 KKS 側 Forward blob 6 的 sha 與我們 `SkinPlusBindings.json` 記的一致。⇒ 寫進 AGENTS：**按 type 取，不要按出現順序取**，而這種表要一個能指回已記錄值的 sha 正控 —— 一張錯位的表**每一列都有內容**，比 0 筆難發現。

**EyeWPlus（小）**：blob 2（42 條）對 Forge `eyew_lod0` blob 8（48 條），**骨架逐條相同**，差三處 ——
(a) 環境常數：Forge 是字面量 `0.4`（`ForgeEyeWhiteLodProgram.inl:43`），EyeWPlus 換成 `_CustomAmbient` uniform、預設 `0.6667`；
(b) 輸出 alpha：EyeWPlus 寫死 `o0.w=1` ＋ blend One/Zero（alpha≥0.5 處不透明覆蓋），而我們的 `ForgeEyeWhiteLod` 走 AlphaComposite ⇒ **要改混合模式**；
(c) 像素裡少了法線的再歸一化（預期很小，**沒量**）。
⇒ **不是純參數差，要另做一支配方**；而槽都指回採樣的 asm 行（`_MainTex` 第 37 行、`_RampG` 第 61 行）。`VERTEXLIGHT_ON` 那支：讀卡器給不給點光源**沒讀，未判**。
成本：生成器約 70 行（照 `generate_runtime_forge_eyew.lua`）、生成約 45 行程式、`KKRuntimeSharedMaterial.cpp` 約 6 處單行、`accessories.rs:395-400` 一個放行分支（A 線的檔）。缺的讀數兩筆：**讀卡器有沒有點光源**、**`_Color` 是 type 1 而 Forge 是 type 0，我們這側有沒有差**。

**SkinPlus（大）**：KK 1.3.1 的 16 個槽、70 個 uniform、60 個屬性，**名字全在 KKS 1.7.2 的綁定表裡**；三個既有配方都沒有的 uniform 24 個、屬性 21 個（`KKPRim`、`Emission`、`UseRampFor*` 等）；槽 **16/16 都有 asm 採樣行、0 個 NOT SAMPLED**。成本量級**大於 `f1efbd11f`**（MainOpaquePlus 那一刀）：生成器約 120 行、生成程式約 600～700 行、整合約 300 行 C++，再加 `head_body.rs`／`accessories.rs` 放行（A 線）。`SHADOWS_SCREEN` 那兩支按無陰影畫風的排除項可以不做。

**而它點出的那件事比成本更要緊**：**移植不是同一個程式** —— Forward KK **332 條／`cb0[46]`** 對 KKS **442 條／`cb0[55]`**，**所有 blob 的 sha 都不同**；KK 的名字是 KKS 的**嚴格子集**（KKS 多 `_ColMask` 與 13 個 uniform，如 `_Saturation`、`_ShadowHSV`）。它把「1.7.2 配中性參數 ≡ 1.3.1」標成**未判**（今天沒有驅動餵兩份 DXBC 比輸出，當年的 oracle `.py` 已刪）。

**裁決（我這側）：那個等價性不要去量，因為它不該承重。** 第一問不是「1.7.2 能不能等價於 1.3.1」，是**「我們要對上的是哪一版」**——
結案條件是在讀卡器對上**那台 KK**，而**那台 KK 裝的是 1.3.1**（B 線剛從它的 `mods` 讀出來）⇒ **照 1.3.1 做**。三個理由：
(i) 它是參考那台實際載的那一支；
(ii) 它**更小**（332 對 442 條）⇒ 生成的程式更少；
(iii) 它**不需要那個今天拿不到的讀數** —— 按 1.3.1 做，等價性問題按構造不存在。
⇒ **「我們手上已經有 1.7.2」不是接它的理由**：那會把一個未判的版本差藏進實作，而它的症狀會長得像「我們的 SkinPlus 不對」。寫進 AGENTS。
⇒ 而我們是**自己實作配方、不載包** ⇒ 版本由我們選，卡片只記 shader 名、不帶版本 ⇒ 這個選擇乾淨，沒有被卡片綁住。
⇒ **要先釘一筆（便宜）**：那台 KK 的 `mods` 裡**有幾個 zipmod 提供 `xukmi/SkinPlus`**；只有一個 ⇒「參考載的是 1.3.1」釘住；多於一個 ⇒ 要讀 log 裡實際載的是哪一個。

**分母（決定優先級）**：參考那 12 張裡，要求 `EyeWPlus`／`SkinPlus` 的**只有 c08**（而 101 張 OK 卡裡 `SkinPlus` 28 張臉、`EyeWPlus` 2 張）⇒ 這兩支擋的是**12 張裡的 1 張**，而**那一張沒有別的路可走**（我們不可能「同樣缺」，我們是自己實作）。其餘 11 張不受影響。⇒ 排序：**EyeWPlus 先**（小、缺的兩筆讀數都便宜），SkinPlus 後，而它的排期要等「按哪一版做」釘住。


## 一之二百一十八　三筆齊了，EyeWPlus 可以排；而那一刀的兩處差只有一處在畫面上看得出來

B 線 `bce40c78b`（F 樹本機未推，只改 `Docs/ERROR_LOG.md`，**沒改任何程式**）。

**(1) 「參考載的是 1.3.1」釘住了，而它報 0 筆的形式是對的**：讀那台 KK `mods` 下**全部 86 個 manifest.xml（86/86 讀到）**，`<Shader>` 登記共 **40 條**，登記 `xukmi/SkinPlus` 或 `EyeWPlus` 的**只有 `[xukmi][KK] Vanilla Plus v1.3.1.zipmod` 一個**；BepInEx 插件 **277 個檔**逐個掃字串 **0 筆**，**正控是同一把尺在 `KK_MaterialEditor.dll` 找得到 `toon_eyew_lod0`**；限制自報：**壓縮過的內嵌 bundle 這把尺看不見**。而 log 旁證它寫對了分寸 —— 整份 log **59 行 `Could not load shader`**、其中 xukmi 兩支（`HairPlusTess`、`HairFrontPlusReflect`）⇒ 它對 xukmi 的失敗**會**記；而**這份 log 不記成功載入** ⇒ 結論是「**唯一提供者＋沒有失敗行**」，**不是「看到它載入」**。⇒ 一之二百一十七那個版本裁決的承重腿成立。

**(2) `VERTEXLIGHT_ON` 那支不必做**：掃 `Source`／`KKUnityBundle`／`KKRuntimePose`，點光源只出現在 H 場景（`OKHScene.cpp:2649`）與街區，**讀卡器 0 筆**；而**我們沒有任何配方的綁定表帶 `unity_4LightPos*`／`unity_LightColor`**，已接線的 `MainOpaquePlus`／`MainItemPlus` 也只生成無關鍵字的 Forward 那一支。沒量的一腿它自己列了：**參考那台 Studio 場景有沒有點光源**（探針只記角色光，場景光源總數只在 KKS 捏人那一趟數過，`lights=2`）⇒ 真有的話那是**未匹配的成分**，不是這一刀的事。

**(3) `_Color` 我們這側沒有差，而決定它的不是 type**：`KKRuntimeSharedMaterial.cpp:101` 的 `V.Gamma = P.Gamma || P.Type == 0`，執行時卡片／ME 給的值也照這個旗標轉（`:364`／`:377`／`:389`），`P.Gamma` 來自 codegen 讀的 `m_Flags & 32`；而 EyeWPlus 的 `_Color`、`_shadowcolor` 是 **type 1 但 flags=32** ⇒ **和 Forge 的 type 0 走同一個 sRGB→linear**。先例：`MainOpaquePlus` 的 `_ShadowColor` 也是 type 1＋[Gamma]，綁定表那一行是 `1,true`（`MainOpaquePlusBindings.inl:152`）。⇒ **「type 不同」不等於「行為不同」**，而它讀出了那個析取而不是從 type 推。

**(4) 它順帶讀到一條、只列不推（而這條要抄）**：`_CustomAmbient` 是 **type 0＋[Gamma]** ⇒ 我們會把宣告的預設 `0.6667` 轉成 **`0.40198`**，而 Forge 程式裡那個環境常數是**字面量 `0.4`、不經轉換** ⇒ **在我們的管線裡兩者只差 0.002；在 KK（gamma 空間）裡是 0.667 對 0.4、差 67%**。它寫明「哪個對得上參考取決於整條管線怎麼對待 KK 的 gamma 數學，那是全局約定、不在這一刀、沒量」。⇒ 寫進 AGENTS：**一個差的大小是對某個空間說的**；而一個「小到可以忽略」的差要先問**那個小是不是座標系給的**。

**裁決（我這側），兩件**：

**(a) 那一刀照 1.3.1 的宣告寫** —— `_CustomAmbient` 就是 type 0＋[Gamma]、預設 `0.6667`，讓我們的管線照既有規則轉成 `0.40198`。**不要去湊一個等於 Forge 字面量 `0.4` 的值**：那會把一個全局約定的問題寫成這一支的特例，而若那個約定將來被判成錯的，受影響的是整條管線的每一個 [Gamma] 屬性，不是這一支。

**(b) 而那個 0.002 不可以當這一刀的背書** —— 它正好說明 **(a) 在畫面上幾乎是 no-op** ⇒ 這一刀「生效了嗎」只能靠**輸出 alpha 那一處**（寫死 1 ＋ One/Zero 混合）判；(a) 要一條**斷言送進去的值是 `0.40198`** 的守門，不看畫面。寫進 AGENTS。少了這個分工，畫面證據會整個被歸給 (b)，而 (a) 寫對寫錯都看不出來。

**(c) 落刀順序：先配方，後放行 —— 這一條不可以反。** EyeWPlus 那一刀跨兩棵樹：配方在 `Plugins/`（B 線，生成器照 `generate_runtime_forge_eyew.lua` 那一族，來源是 KK 1.3.1 的 FORWARD blob 2 ＋ SHADOWCASTER），放行在 `accessories.rs:395-400`（A 線的檔）。**先放行會讓那些卡的眼白換成一個我們還畫不出來的名字 ⇒ 立刻變壞**，那正是 `e17483761` 那一刀的教訓（28 張臉從我們有的配方換成我們沒有的名字）；**先配方則配方放在那裡沒人用 ⇒ no-op，安全**。⇒ 所以**現在不派給 A 線**：等配方落地並驗過生成的程式對上 1.3.1 的 asm，再派放行那一半。


## 一之二百一十九　A 線三刀落地；而「改前」是 `4e811c3c2`，不是 F 樹今天，而對照底只剩 c06 是按構造安全的

A 線在 E 樹本機落了三刀（未推），我逐筆看了 diff：

- **`4e811c3c2`** 撤回 `e17483761`：`ME_SHADER_HELD` 回到 `[&str; 0] = []`（含 `EyeWPlus`），守門改名並**補活性**（`is_empty()` 自己沒有牙 —— 整個機制刪掉它也綠 ⇒ 加一條「`xukmi/skinplus` 要從扣住底下那條路回來、而且是被拒絕的」）；順帶補 `ME_SHADER_RIM_BUNDLES` 的 KK bundle 名、更正那句 no-list 的假話、`why=` 的第三個同族（`pack_memo` 提早 return 不標自己 ⇒ 改成呼叫前先標 `memo-hit`）。而 rim 的值那一半它**自己抓到第一版的活性斷言是錯的**：它拿 B 線的 `main_hair = 0.5` 當宣告，而裝好的 bundle 在 `main_hair` 上**也宣告 0.75** ⇒ 那是**材質值**不是宣告 ⇒ 臂紅的理由不是程式的；改成兩條不依賴未量數字的（四個分量不可以全同／同一支 shader 上一個不存在的 property 要讀成 `None`）。
- **`952ba2471`** 旗標那一刀，和裁決逐條對上：`[1,wrap,wrap,0,0]`、**不用** `mark_native_runtime_normal_texture`（它答 `[1,wrap,wrap,1,1]`，正好是錯的那一個）、`wrap` 抽成 `runtime_texture_wrap` 讓兩個寫入者不會漂，而**紀錄寫在槽旁邊**（同一個條件、同一段）—— 兩句話隔開就是 `9af22bc0d` 的全部。守門在**寫出位元的那一層**而不在 UE 層（UE 層的斷言今天就會通過，因為線性那一份真的送到了 —— 送到 `_NormalDetail`），三半一條測試、反面臂兩條各翻一半且**行號不同**（7780／7773）。而那個共用的落點同時蓋住目錄那條路 ⇒ 4 張目錄卡一起修，符合「只修 6 張的版本不存在」。
- **`a2b02cc25`** 三筆更正（no-list、§4 的耦合、tally 的閘門欄）與兩列新的（E 組：**沒有缺口、沒有 fallback、沒有一個 `None`** —— 來源答得出來、我們也問到了，而我們保留的東西裝不下它 ⇒ 這一類在任何「答不出來」的掃描上**按構造看不見**：E1 `_rimV` 只帶宣告不帶值、E2 `_NormalDetail` 送給一個沒人取樣的槽）。

**驗證（它印的）**：全量 `659 passed; 0 failed`、`--no-default-features` EXIT=0、UE 兩個目標 GAME_EXIT=0／EDITOR_EXIT=0、反面臂各 EXIT=101 且訊息指名自己那一側。第三筆更正要的三個數還在量（101 張卡，背景）。

**而它的拍前登記和 B 線的對照底撞到一件事（我裁）**：

**(R1) 「改前」是 `4e811c3c2`，不是 F 樹今天的建置。** B 線登記的改前圖（`Reshoot1207A` 那一組）拍在 F 樹今天 —— 而 F 樹沒有 A 線這一串 commit，其中 `e17483761` 的撤回**本身就會改畫面**（28 張臉；12 張裡命中 c08）⇒ 拿今天的圖當這個 A/B 的改前，量到的是「旗標 ＋ 那一串全部」。而 A 線**刻意把 `952ba2471` 的 parent 留成 `4e811c3c2`** ⇒ **在 `4e811c3c2` 重拍一趟改前**，那一趟同時就是 **c08 的 Forge 臂答案**（對比今天的 `Material_N` 圖）—— 兩個問題一趟拿到。寫進 AGENTS：**一個會被別人當「改前」的 parent 要刻意安排。**

**(R2) 對照底要用儀器讀出來選，不是按構造推。** B 線登記 c06／c07／c08 為按構造不變，而 A 線的述詞「身體部件有沒有把 `_NormalMapDetail` 放進 `shader_textures`」的 detail normal **有兩個生產者**（目錄路徑／ME 覆寫）⇒ **c07／c08「身體沒有任何 ME 貼圖」只排掉覆寫那一條** ⇒ 它們屬於哪一組要讀。免費儀器：`OK_TEXSET=1` 之下 `set_runtime_texture` 印 `OKTEXSET-WRITE at=…extract.rs:… _NormalMapDetail filter=1 wrap=… srgb=0 mip_policy=0`，**一行就是一張卡的答案**。按構造安全的**只有 c06**（身體走 ForgeSkin ⇒ 那個合項不成立）。⇒ 先跑那一行，再定對照底；讀出來會變的那張當場退出，而這一輪 c09 已經退了 ⇒ **底可能只剩 c06 一張**，那就要說出來（一張的底是一張的底），不要湊。

**(R3) 搬法（給 B 線的）**：F 樹 `git fetch E:/OpenKoikatsu master`，然後把 `Tools/ok-extract` **整個對到具名 commit** —— 這裡用整檔取回是對的，因為意圖正是「等於那個 commit」，而驗證是 **`git diff <sha> -- Tools/ok-extract` 為空**（比逐筆對行數強，而且免費）。落地前先報 F 樹那個目錄乾不乾淨（`git status --short` ＋ `git log 735be849a..HEAD -- Tools/ok-extract`）；非空就停下來。**`a2b02cc25` 不進這兩趟的任何一趟**（它改 `outfit_gaps.rs` 的缺口回報與文檔，不改畫面，而進去就多一個變因）。

**(R4) 兩趟，各自一個問題**：`4e811c3c2` ⇒ c08 的 Forge 臂 ＋ 這個 A/B 的改前；`952ba2471` ⇒ 改後。不要合成一趟。

**(R5) EyeWPlus 的放行仍然不派給 A 線** —— 順序是先配方（B 線，`Plugins/`）後放行（`accessories.rs`）。扣住清單剛清空，而清空＝回到拒絕，那是今天對的狀態；放行要等配方驗過生成的程式對上 1.3.1 的 asm。


## 一之二百二十　EyeWPlus 的配方落地；而我的「先配方＝no-op」只對「不進目錄」那一半成立

B 線 `e1abdab82`（F 樹本機未推）。**它更正了我的裁決，而它停的地方是對的。**

**更正**：`OKCrowdRuntimeScene.cpp:1520-1521` 會**逐個**檢查 `OKRuntimeSharedMaterialRecipes()` 裡每個 recipe 在**現用根**裡有沒有 parent，缺一個就報 `root lacks N of M recipe parents`（現用根：`StreetDisplay27`／`StreetHG06`／`StudioDisplay31` ＋ `_Fg`／`_Flat`／`_Bias`／`_Wrap`／`_Lit` 變體，由 `prepare_runtime_shared_material.lua` 烘，三組共用）⇒ **把新 recipe 放進那張目錄而沒烘 parent，街區與人群會直接失敗**。所以「先配方」安全的是**停在目錄之前**那一半，不是「配方這一刀」整體。寫進 AGENTS：**裁一個「先做安全的那一半」之前，先列出會掃那張表的每一個消費者。**

**它這一刀做到的**：生成器 `Tools/generate_runtime_xukmi_eyew.lua`（釘 1.3.1 的 bundle sha 與 blob 2 的 sha，只取 type 17）、`XukmiEyeWhite=71`（layout／program、Translucent 因為程式寫死 alpha=1 等效 One/Zero、單面、varyings）；**故意不做**：不進目錄、沒有 parent 名、不按 shader 名派發 ⇒ 測得到它，卡選不到它。

**三條守門各帶反面臂，而兩條反面臂的設計值得抄**：(1) 程式對上 1.3.1 的 asm，**語句數 31 == 指令數 31**（刪一條語句**兩條都紅**），而**不給 zipmod 是 FAIL 不是跳過**；(2) `CustomAmbient` 讀**實際 layout**，送出 `0.4019778`、`Gamma=true`、cb0 偏移 208，反面（改成不轉換的 `0.4`）紅且訊息指名（`sent 0.4000000 … want 0.4019778`）；(3) `BlendOneZero`：Translucent、不是 AlphaComposite（**而對照 `ForgeEyeWhiteLod` 仍是** —— 一個同族的通過例當活性）、`o0.w` 只寫一次常數 1、單面、**不在目錄裡**。回歸 RuntimeMaterial 7/7、ShadowSubmit 3/3；`cargo check` 兩種 EXIT=0，Editor 與 Game 兩個目標 Succeeded，slot 握約 12 分鐘、Unreal 已關已 release。

**它自報兩個踩坑，兩條都進 AGENTS**：(i) **用 `Copy-Item` 還原的檔帶著備份的舊修改時間 ⇒ UBT 不重編** ⇒ 還原後「建置成功」而測試仍然兩條紅，把 mtime 設成現在重建才綠 ⇒ 反面臂還原後要有一行**「真的重編了」**當憑據；(ii) **automation 失敗時 `UnrealEditor-Cmd` 的結束碼仍是 0** ⇒ 憑據只能看 log 的 `Test Completed. Result=` 行並**數行數**。

**裁決**：

**(R1) 分四刀，而只有最後一刀改畫面。** ① 配方（已落地）→ ② 進目錄 ＋ 上界 70→71（`KKRuntimeSharedMaterial.cpp:473`／`:660`、`KKRuntimeShadowSubmit.cpp:20` 與它的 spec）＋ parent 名 ＋ 烘全部現用根 → ③ 按 `xukmi/EyeWPlus` 派發 → ④ A 線放行 `accessories.rs:395-400`。
**② 必須是原子的一刀**（進表與補齊它要求的東西之間的狀態是壞的）；**而 ③ 不必和 ② 同一刀** —— B 線提議合併，而 ③ 今天**也是 no-op**：沒有任何材質叫得出 `xukmi/EyeWPlus`，因為 `accessories.rs` 還在拒絕（扣住清單清空＝回到拒絕）⇒ **畫面變化整個落在 ④ 上** ⇒ **拍前登記屬於 ④，不屬於 ①②③**，而 ③ 單獨一刀讓「派發對不對」與「根烘對不對」分得開。B 線不要把畫面證據期待放在自己這幾刀上。

**(R2) ② 落刀之前先答三件（只讀、便宜），在那之前不要烘。** 因為它動到**別組正在用的資產**，而我們有三棵樹：
(a) parent 資產**住在哪、進不進版控**；
(b)「現用根」的清單**是誰決定的**，三棵樹各自有沒有自己的一份；
(c) 那個檢查**在哪些情境跑**（街區、人群、Studio、讀卡器各是不是）。
—— 若 parent **進版控**，重烘跟著 commit 走 ⇒ 一刀解決；若**不進版控**（像 `base_v1` 那一族），那另外兩棵樹各自要烘 ⇒ **那一刀的範圍是三棵樹**，而新 checkout 在烘之前是壞的 ⇒ 提交要帶那條指令，而且要寫進 `Docs`。這個分叉決定 ② 是一刀還是一刀加一份說明，不要猜。

**(R3) 根：重烘全部現用根，不開新 tag。** 理由：**目錄在程式裡（三組共用），而檢查是對現用根跑的** ⇒ 加一個 recipe 之後，任何沒有那個 parent 的現用根都會失敗 ⇒ **新 tag 不解決問題**（舊根照樣失敗），除非三組同時切根 —— 那是更高的協調成本，而且把三組綁在一起。而因為它改別組在用的東西：**烘之前把現有根逐位元備份**（路徑寫進報告）、烘完跑三支 smoke（`package_street_smoke.lua`／`package_studio_smoke.lua`／`package_reader_smoke.lua`）、**而且做一次反面測試**：故意漏烘一個根的 parent ⇒ 那個檢查必須報 `root lacks 1 of 71`。沒做過反面測試的檢查不知道它測不測得出來。並照規矩給 C／F 兩組一行時間窗。

**(R4) 優先級不變**：A 線的 commit 已經在 E 樹（`4e811c3c2`／`952ba2471`）⇒ B 線**先跑那兩趟**（一之二百一十九 的 R1～R4），② 等那兩趟之後。


## 一之二百二十一　三個數量到了且沒動；而同一趟把 E2 從「無害」翻成缺陷 —— 82/101 張的身體 detail normal 沒被套上

**三筆更正的第三筆（A 線）**：閘門欄印 `[gate=OK_HAIR_PREDICATE set]`、`L5` **115 萬行**為儀器活性 ⇒ `clothes*` fired **0**（八個 `clothes_*` role 共 reached 9672）、`acc` fired **258**（reached 43272）、`accessory` fired **9**（reached 477）⇒ **一之二百零八引用的那三個數本身沒動**，動的是它們的身分：上一趟印的 0 是閘門關著，這一趟是量到的。

**而同一趟把 E2 整個翻了過來**：對應表上**有比例與 ST、沒有貼圖**，而 **82/101 張的身體 detail normal 只走 `_NormalDetail` 那個死掉的名字** ⇒ **根本沒被套上**。E2 原本判「今天無害（那一份不進畫面，而被取樣的那一槽也有一份）」—— 那只對 body 材質是 KKUSS／KKUTS 的卡成立。⇒ **「無害」沒有分母就和真的無害長得一樣**，寫進 AGENTS，而這是今天**第三次**同形（對照底、安全的半刀、無害）：**一個限定詞被省略了。**

**而真正的缺陷不是綁定的名字，是那個閘門的域**（我讀出來的）：`extract.rs:1055` 的條件是「body 材質是 KKUSS **或** KKUTS」，而**取樣 `_NormalMapDetail` 的有四支** —— `KKUTSBindings.inl:167`、`KKUSSBindings.inl:80`、**`ForgeSkinBindings.inl:54`**、**`KoikanoSkinBindings.inl:70`**（A 線自己在 `952ba2471` 的注解裡列過這四行）⇒ 走 ForgeSkin／KoikanoSkin 的身體**會取樣那個槽，而我們不給它**。⇒ **閘門的域要從綁定表推導，不要手寫列舉**，寫進 AGENTS。

**裁決**：

**(R1) 立成一列並升級，而那一刀的形狀是「把閘門的域對上取樣者的集合」**，不是「把 `_NormalDetail` 改名成 `_NormalMapDetail`」。改名會讓兩條路寫同一個槽（KKUSS／KKUTS 的卡兩邊都有）而要去解誰贏；對上域則是一個條件的修正，而旗標照 `952ba2471` 的 `mark_linear_runtime_normal_texture` 成對寫（**紀錄仍然要和槽同一個條件、同一段**）。

**(R2) 落刀之前要兩筆讀數，一邊一筆。** 我們這一側讀到了（那個閘門）；**原作那一側有沒有按 shader 族群閘這件事沒有人讀** ⇒ 去讀 ME／目錄那條路在原作裡設 `_NormalMapDetail` 時有沒有看 shader。沒有 ⇒ 那是我們發明的閘門、是分歧；有 ⇒ 要照它的條件寫。**在那之前不要落刀**，否則就是「只有來源那一筆」的那個形狀（12-07 那次混色按槽判，整刀不存在）。

**(R3) 不可以在 B 線那兩趟跑完之前落它。** 這一刀會讓走 ForgeSkin 的身體第一次拿到 detail normal ⇒ **c06 會變**，而 c06 是 B 線那個 A/B 裡**唯一按構造安全的對照卡**（c09 已退、c07／c08 要讀）⇒ 先落它，那個 A/B 就沒有底了。順序：B 線跑完 `4e811c3c2`／`952ba2471` 兩趟 → 讀數回來 → 才落這一刀，而它要**自己的拍前登記**（受影響族群用 `OK_TEXSET=1` 那一行逐卡讀出來，不要從 shader 名推；82/101 是 101 張 OK 卡的分母，12 張參考卡要另外數）。

**(R4) 而它在 12 張參考上的分母要先數**：若參考那 12 張裡只有 c06 受影響，這一刀對結案條件的貢獻就是 1 張；若更多，優先級跟著上去。這一筆便宜（同一行 log），先數再排。


## 一之二百二十二　原作沒有 shader 閘門；而 A 線給的判准比我裁的那個好，我那條撤回

A 線 `32868a827`（E 樹本機未推，**沒有落任何刀**）。

**兩筆讀數，一邊一筆（R2 答完）**：**原作那一側沒有 shader 閘門** —— KK `ChaControl.cs:4892`（`ChangeSettingBodyDetail`）與 KKS `:4807` 是同一句，`ChangeTexture` 就是 `mat.SetTexture`，**沒有 `HasProperty`**；而我們這一側是一份手寫的家族列舉（`extract.rs:1055` 的 KKUSS／KKUTS）⇒ **那是我們發明的閘門，是分歧**。兩邊都讀了，所以這一筆成立。

**而它多給一件，那一件推翻了我的裁決**：我裁「閘門的域要**從 UE 的綁定表推導**」（那四行 `.inl`）—— 而原作的判准更小也更對：Unity 對一個不宣告那個 property 的材質 `SetTexture` 本來就是靜默 no-op ⇒ **原作的域就是「那個材質自己宣不宣告它」** ⇒ 我們要問材質的宣告（我們已經有同族的 `material_has_rim_property`），**不必在 ABI 這一側維護一份「哪幾支 shader 取樣它」的清單**。我那條更像是嚴謹，實際上是**把一個會漂的副本放進另一側**：加第五支配方時那份清單不會自己更新，而它漂掉的症狀是「某些卡少一張貼圖」—— 沒有人會連回這裡。**我那條撤回**，寫進 AGENTS。

**而我同一輪派錯了一個量**：R4（12 張參考裡有幾張受影響）**在 E 這台機器上跑不了** —— 那 12 張 KK 卡不在這裡（`UserData\chara` 0 個檔），它們跟著 F 線那套安裝。⇒ **派一個量之前先問那份資料在哪一棵樹**；「跑不了」會被讀成「量不出來」。R4 改派 B 線，而且它**不花額外成本**：B 線本來就要跑 `OK_TEXSET=1` 選對照底，同一趟就是那個分母。

**裁決**：

**(R1) 那一刀照材質的宣告寫**，不照綁定表、也不照手寫家族。**而宣告讀不到的時候不可以靜默當成「不宣告」** —— `None` 在下游有一個合法的意思（`_rimV` 已經咬過一次）⇒ 讀不到就印一行，並寫明那時套的是哪一個有文件的預設。旗標仍然照 `952ba2471` 成對寫、紀錄和槽同一個條件同一段。

**(R2) 我上一輪的 R3 把兩件事寫成一件，更正**：擋的不是「A 線落刀」，是「**F 樹在那兩趟跑完之前拿到它**」。A 線在 E 樹落它不會動到 B 線的圖 —— B 線**釘的是 `4e811c3c2` 與 `952ba2471` 兩個具名 commit**。⇒ **A 線可以落**（帶自己的守門與拍前登記），而 **B 線在那兩趟做完之前不要取任何比 `952ba2471` 新的東西**。

**(R3) 而那一刀的畫面那一半仍然等 B 線**：它會讓走 ForgeSkin／KoikanoSkin 的身體第一次拿到 detail normal ⇒ **c06 會變**，而 c06 只對**旗標那一刀**按構造不變。它自己的拍前登記要帶：受影響族群逐卡用 `OK_TEXSET=1` 讀出來（不要從 shader 名推）、12 張參考的分母（B 線那一趟給）、以及方向（更靠近參考 ⇒ 修對；變遠 ⇒ 原作在那些身體上畫的不是這張圖）。


## 一之二百二十三　旗標那一刀的畫面那一半結了；而 c08 的缺口只有配方本身能關

B 線 `b843c9ad3`（F 樹本機未推，只改 `Docs/ERROR_LOG.md`）。資料：`Saved/Tests/FlagFix_DirectDiff.tsv`、`FlagFix_RefDist.tsv`、`FlagFix_C08ForgeArm.tsv`、`FlagFix_Crops\`、`TexSet1208\`、`TexSet1208After\`。

**搬法照 R3 做完，而它報了每一步的憑據**：取之前 F 樹的 `Tools/ok-extract` 乾淨（`git status` 空、`735be849a..HEAD` 0 筆）；兩趟都 `git checkout <sha> -- Tools/ok-extract` 再驗 `git diff <sha>` **0 行**；`a2b02cc25` 兩趟都沒進；收尾還原到 HEAD（diff 0 行）並**在 HEAD 重建兩個 UE 目標**，避免「樹乾淨而 DLL 不乾淨」；每趟 `may-build` 單獨跑回 go，Editor 與 Game 都 Succeeded，而 **log 有 `ok_extract.lib modified`（庫真的換了）**——那一行就是「真的重編了」的憑據。拍攝兩趟各 12/12、0 failed，遊戲根已還原、slot 已 release。

**對照底由儀器讀出（R2）**：`4e811c3c2` 的 CLI ＋ `OK_TEXSET=1`，讀身體那一行 `SLOTS` 的 `bytes_without_record` ⇒ **含 `_NormalMapDetail`（預測會變）：c01 c02 c03 c04 c05 c09 c10 c11 c12，9 張**；**不含（對照底）：c06 c07 c08，3 張**。⇒ 我擔心的「c07／c08 可能從目錄那條路也有槽」**沒有發生，而它是讀出來的不是推的**。改後對帳逐張對上：那 9 張各有 1 行 `WRITE at=extract.rs:1063 _NormalMapDetail srgb=0`、entries 各加 1；c06／c07／c08 各 0 行。限定它自己寫了：**c06 只是「對旗標那一刀」不變**。

**結果（登記的三支判准全部成立）**：
- 改前對改後直接比：**對照九張圖平均差 ≤0.097、差 >8 的像素 ≤19/1.6M**，全在噪聲裡，**沒有一塊出底**；預測會變的 9 張軀幹有 **18–29%** 的像素差 >8（c12 6.7%，被外套蓋住）。
- 離參考的距離（對照底 0.000–0.022）：**c01–c05、c09、c10、c11 的所有格（3 視角 × 2 參考 × 目標區／其餘）都 closer，raw 與 hp 同號**。目標區：**c01 軀幹 110.6 → 7.9、c11 軀幹 105.8 → 10.3**。c12 graded 三格 closer，而 **png 的 full 與 torso 兩格 hp 異號 ⇒ 記 undecided**（照實記，不湊）。
- **自洽（免費而決定性）**：**c01 head 的改前距離 55.156 與 12-07 量的 `Reshoot1207A` 逐位相同** ⇒ 那一趟的改前**就是** `9af22bc0d` 那個缺陷的狀態。寫進 AGENTS：**重拍一個「改前」要有一格和舊讀數逐位相同當它的身分證。**
- 原尺寸裁圖：改前整片暗褐，改後膚色接近參考，c01 腹部細線也淡淡出現。

**而它的旁證沒有一致方向，那一句很要緊**：改後對 `9af22bc0d` 之前（`KeyShadow1204`，中間隔了很多 commit、對照底不適用）—— c02／c04 原本就很遠（目錄那條路的老缺陷）現在大幅靠近，而 **c01／c03／c05／c10／c11 只差 ±1～5、有近有遠** ⇒ **「detail normal 正確套上之後是不是更像參考」未判**。

**c08 的 Forge 臂**：先證明那一臂真的是 Forge（`want=xukmi/EyeWPlus registered=false … became=Shader Forge/toon_eyew_lod0`，眉、眼白、眼線影都是；上眼線是 SkinPlus → Forge）。和今天的 `Material_N` 比離參考的距離：**眼線 Forge 略遠（−0.76／−0.28，超過跨啟動底 ≤0.06）**、眼白在底內無法判、眉的方向隨參考版本翻轉無法判；兩張 c08 head 直接比，差 >8 的像素 1723（同組態底 16）。⇒ **撤回扣住在 c08 眼部近乎 no-op，兩邊離參考都一樣遠（眼線約 47）** ⇒ **c08 的缺口只有 `EyeWPlus`／`SkinPlus` 的配方本身能關上。** 限定：這一臂跨版本，不是單變因。

**裁決**：

**(R1) 旗標那一刀：畫面那一半結案。** 帳上那一列改成「**已結；c12 的 png 兩格未判**」—— 不要寫成全綠。而撤回扣住那一刀的 101 張那一側（28 張臉保住一個我們畫得出的配方）已經是它自己的理由，c08 近乎 no-op **不推翻它**，只說明它不是 c08 的修法。

**(R2) 下一刀（閘門的域）的拍前登記不可以預測「更靠近」。** 方向今天未判（上面那個旁證）⇒ 它的理由寫**忠實性**（來源沒有閘門），而方向是這一趟要收的新讀數；**變遠也是一筆讀數，不是「修壞了」**，那時第一問是「那些材質的 shader 在**來源的 bundle** 裡宣不宣告它」。寫進 AGENTS。

**(R3) 而「問材質宣告了沒有」要從來源的 bundle property 表讀，不是從我們的 recipe 綁定表讀** —— 讀後者等於繞回那個會漂的副本，只是換了一個看起來更對的名字。

**(R4) c08 那一列的身分釘住了**：它**只有配方那條路**。而分母仍然是「參考 12 張裡 1 張」⇒ `EyeWPlus` 的優先級不變（小、便宜、而且是那一張唯一的路），`SkinPlus` 在它後面。

**(R5) B 線接著做 ② 之前的三問（只讀）**：parent 資產住哪／進不進版控、現用根清單誰決定（三棵樹各自有沒有一份）、那個檢查在哪些情境跑。烘根要等那三問。


## 一之二百二十四　三問答完：parent 進版控 ⇒ ② 是一刀；而 ④ 不可以先落，另加一道今天就能反面測試的守門

B 線只讀答完（沒動任何檔，行號都是 F 樹 HEAD）。

**(a) parent 進版控** ⇒ 存在 `Content/IndependentResources/RuntimeMaterials/<tag>/M_*.uasset`，由 `Tools/prepare_runtime_shared_material.lua` 烘、`prepare_face_materials.lua` 補 `_Fg` 與 `M_OKTearLit`；`git ls-files` 列出 **64 個根、沒有被 ignore 的**；現用根檔數 StreetDisplay27 **280**、StreetHG06 **280**、StudioDisplay31 **104**。⇒ **② 是一刀**，烘出來的 parent 跟著 commit 走，不必帶「另外兩棵樹各自要烘」那份說明（它們 merge 就拿到）。

**(b) 現用根只有一份設定、三棵樹逐值相同**（不是三套各自的根）：`StreetSocialData/Launch/materials.json`（root／hg_root／wrap_root／lit_root／bias_root，街區 `prepare_street_social_selection.lua:420-427`、百人房間 `run_crowd_room100.lua:293/304`、patch `rebuild_street_social_patch.lua:46-58` 都讀它）、`Config/DefaultGame.ini:32-38` 的 `DirectoriesToAlwaysCook`（27、Studio26/28/29/30/31、HG06）、寫死的預設（讀卡器 `KKPreviewRuntimeMaterials.inl:159/185`＋`OKGalleryWidget.cpp:1174` 用 27 與 HG06；OK Studio `OKSceneActor.cpp:451` 用 Studio31）、spec `KKRuntimeStudioMaterial.spec.cpp:160` 也寫死那三個。

**(c) 整根檢查的域比我以為的小，而讀卡器那條路更危險**：整根檢查（`OKCrowdRuntimeScene.cpp:1520-1521`）只在 `OKStartCrowdRuntimeScene` 裡，呼叫者是街區（`OKStreetSocialScene.cpp:911`／`:1073`）、百人房間（`OKCrowdRoom.cpp:227`、`OKCrowdScene.cpp:374`，失敗直接 `RequestExitWithStatus`）、RenderStudio（`OKRenderStudio.cpp:55`）；它**只檢查 root，HG 風格時檢查 hg_root（`:1484`），不檢查 wrap／lit／bias**（那三個只放皮膚 parent、按 cvar 換）。**而讀卡器與 OK Studio 不走整根檢查**，是逐部件 `OKLoadRuntimeSharedMaterialParent`（`KKRuntimeSharedMaterial.cpp:602`，只有 ForgeStudioOpaque 有 fallback `:475-477`）⇒ **editor 退回部件自己的 graph、照樣畫；打包版印 `Part … left out`、那個部件不畫**；開機預載（`:629`）缺的就不預載、不報錯。

**裁決**：

**(R1) ② 只烘三個現用根：StreetDisplay27、StreetHG06、StudioDisplay31。** `alwayscook` 裡的 StudioDisplay26/28/29/30 是舊根、不在任何呼叫點的現用路徑上 ⇒ **不烘**，而它立成一條**有界的殘餘風險並帶觸發條件**：哪天有人把某個根切回 26/28/29/30，街區／人群會大聲報 `lacks 1 of 71`，而**讀卡器／Studio 的打包版不會報，部件直接消失**。（真正的收尾是把那四個從 `alwayscook` 拿掉 —— 那動到別組的打包，另立一列、現在不做。）wrap／lit／bias 不烘，理由是讀出來的（只放皮膚 parent，而 `XukmiEyeWhite` 不是皮膚）。

**(R2) 把 B 線提的那一臂升級成永久守門，而且今天就反面測試。** 它想在 ④ 之後打包讀卡器、不烘 StudioDisplay31、開 c08、抓 `left out … cf_m_sirome` —— 方向對，而**那一行今天已經印了、卻沒有任何東西守它** ⇒ 改成：`package_reader_smoke.lua`／`package_studio_smoke.lua` 加一條「開卡後 log **不得出現 `left out`**」。**而它的反面測試不必等 ④**：故意不烘**既有任一個** parent ⇒ 那條 smoke 必須 FAIL。⇒ 造出可測狀態的成本接近零時就先造；而這一條守的是**整個這一類**，不只 recipe 71。寫進 AGENTS。

**(R3) ④（A 線放行）不可以先落，而它不是 no-op。** parent 是**版控資產**，而 ②③ 在 F 樹、④ 在 E 樹 ⇒ **先落 ④ 的那棵樹會進入「打包會靜默少部件」的狀態**（editor 看起來正常，正是 R2 守的那一類）⇒ **④ 等 ②③ 到同一棵樹**：下一次整合，或我安排一次定向的搬。在那之前 ④ 的價值是零，而風險不是零。已告知 A 線不要落它。寫進 AGENTS：**刀序跨樹時，把「哪一刀需要哪一刀的產物、那個產物在不在版控裡」寫成一欄。**

**(R4) ② 的驗證**（它改別組在用的資產，而三組共用這份設定）：烘之前逐位元備份現有三個根並把路徑寫進報告；烘完跑三支 smoke（street／studio／reader）；**反面測試用 R2 那一條**（故意漏烘一個現用根的既有 parent ⇒ street／crowd 報 `lacks`，而打包讀卡器的 smoke 也要 FAIL —— 兩個不同的消費者各一條）；照規矩給 C／F 兩組一行時間窗。


## 一之二百二十五　E2 的分母是三族不是兩族：12 張裡只有 1 張（c06）；而那張的 detail normal 是 57 MB

B 線用**對照底那一趟本來就有的 log**（`Saved/Tests/TexSet1208\cNN.log`，`4e811c3c2` 的 CLI ＋ `OK_TEXSET=1`，KK 安裝為根）讀完，**沒另跑**。

**它先更正一處讀法，而那處更正本身是一條規矩**：`OKTEXSET-SLOTS` 的 `shader_textures=` 後面**是個數，不是名單**；能給名單的只有兩個差集（`bytes_without_record` ＝ shader_textures − runtime、`record_without_bytes` ＝ runtime − shader_textures，`clothes_texture.rs:696-700`）⇒ **空的差集在「不屬於」與「屬於而且已有紀錄」兩種情況下都成立**。它改用 `note_part_textures` 的 `part texture … property=` 行（`:539-546`，先印專用欄位、再逐個印 shader_textures）⇒ **同一個 property 出現兩行＝兩邊都有**。寫進 AGENTS：**一個差集答不了「屬於」。**

**身體 `o_body_a`，12/12 都有 SLOTS 行（活性），分三族**：

1. **放進 `shader_textures`、沒有 sampler 紀錄：9 張**（c01 c02 c03 c04 c05 c09 c10 c11 c12）—— 每張 `bytes_without_record` 都是 `["_NormalMapDetail"]`、`part texture` 各 2 行 ⇒ **這就是 `952ba2471` 改到的那一族**，改後各多 1 行 `WRITE at=extract.rs:1063`、已逐張對上。
2. **有這張圖，但不在 `shader_textures`：c06，1 張** —— 只有 1 行 `part texture role=body name=o_body_a property=_NormalMapDetail bytes=56973485 fnv=c520a856b31de003`（專用欄位那一行），shader_textures 共 3 個、不含它，`bytes_without_record` 空 ⇒ **旗標那一刀碰不到它，而 E2 正是讓這一族第一次送出 detail normal。**
3. **兩樣都沒有：c07、c08，2 張** —— 整份 log **0 行** `_NormalMapDetail`，shader_textures 3 個，`record_without_bytes` 含 `_DetailMask`／`_overtex1`／`_overtex2` ⇒ **改閘門的域也給不了它們任何東西：上游沒產出這張圖。**

⇒ **E2 在 12 張參考上的分母：可能會變 1 張（c06）、按構造不變 2 張（c07／c08）、其餘 9 張已被旗標那一刀拿到。** 限定它自己寫了：這是 `4e811c3c2` 的分組，不是 HEAD 的；E2 改到產出那一層時要重讀。

**裁決**：

**(R1) E2 的守門不可以斷言「所有身體都拿到槽」。** 它的域是**合取**：材質宣告那個 property **而且**上游產出了那張圖 —— c07／c08 第二個合項不成立。守門寫成「**宣告且有圖 ⇒ 槽＋紀錄都在；缺任一個 ⇒ 兩者都不在**」，反面臂各翻一半。

**(R2) 那個 57 MB 從雜項提升成 E2 的前置條件。** c06 的 detail normal 是 **56,973,485 bytes，c01 那張（566,621）的 100 倍**，而 B 線明寫「這張圖是什麼我沒查，只記下來、不推」—— 那個分寸對，**而 E2 正是讓它第一次進畫面的那一刀**，目標機是 16 GB／8 GB VRAM ⇒ **落 E2 之前先讀那張圖是什麼（尺寸、格式、來源是目錄還是 ME 覆寫）**。今天它不進畫面所以沒有人檢查它對不對；若它本身異常，那是另一條缺陷，而 E2 會讓它變得可見。寫進 AGENTS：**落一刀之前把「這一刀會讓哪些今天不生效的東西第一次生效」列出來。**

**(R3) 新開一列（只讀，派 B 線）：原作在 c07／c08 的身體上有沒有 detail normal。** 有 ⇒ 那是**「我們沒產出」**那一條缺口，和閘門無關、要自己一列（B 線先前讀過原作 c10 的 `_NormalMapDetail` 是 RenderTexture 1024²，所以這一讀有先例、便宜）；沒有 ⇒ 那兩張在這一格上**兩側一致**，可以關掉。不要讓它折進 E2。

**(R4) 優先級**：E2 與 EyeWPlus **在 12 張上都是 1 張**（c06／c08），不互相壓倒。E2 更便宜（一個條件的修正、兩筆讀數都已到手、沒有跨樹依賴）⇒ 先做，而它卡在 (R2) 那一讀；EyeWPlus 卡在 ②③ 與整合。兩者都不擋別的工作。


## 一之二百二十六　`left out` 守門落地；而它順手證明了既有 smoke 對「整個根都缺」完全盲

B 線 `b1a1634aa`（F 樹本機未推）。**它不是多一條守門，是既有的 smoke 對這一類完全盲**：整個材質根都缺 parent 時，打包讀卡器的「opens an OK card」仍報 ok、`load3d result ok=1`，而**既有每一步都把這種情況當成功** —— 83/84 個部件不畫，沒有一步會紅。寫進 AGENTS：**一個步驟的通過判准要說出它檢查了什麼**；「開得了卡」不含「畫出了東西」。

**守門本體 `package_smoke.no_part_left_out`**：只認兩種行（`Part <n> (…) left out`、`Outline of part … left out`，`KKPreviewRuntimeMaterials.inl:262/283`），**近似命中逐筆寫明為什麼不算**（tear renderer、HairDeck 的同字串行不算）；**自帶活性** —— log 要有 `High model cooked shared materials … parts=N own_graph=M`，**開了卡卻沒有這一行 ⇒ FAIL**；Studio smoke 的流程只加一個 folder、不建部件 ⇒ **照實印 skipped，不當通過**。離線 8/8。

**而它第一趟反面臂作廢，原因是開關送不到 —— 第三種方式**：套件啟動器先從套件自己的 `Launch/materials.json` 放一個 `-RuntimeMaterialRoot=`，**而引擎取第一個** ⇒ 附加在後面的被蓋掉、**仍然畫 StreetDisplay27 而且通過**。它改成啟動前臨時改寫 `materials.json`、起來後立刻還原，並**加一條斷言「實際用的根就是指定的根」**（不是就 FAIL `switch did not reach`）；**每趟跑完 `materials.json` 的 hash 都和跑前相同**。⇒ 寫進 AGENTS，和 runner 清環境變數、開關不在那條路徑上並列成三種。

**套件上實跑**（`E:\OKPackage\overlay-test-1124f`，11-30 打的，這台唯一帶 base_v1 的讀卡器套件）：正面 **0 個 left out、84 個部件、根 StreetDisplay27**；反面 **StudioDisplay26 開關到了而那個根有全部需要的 parent ⇒ 通過，它判「不算反面」**（對）；反面 **StreetDisplay23 FAIL、83 個部件 left out**。

**裁決**：

**(R1) 那條守門的反面測試只蓋了「整個根都缺」那一端** —— 它自己寫了。「只缺一個 parent」那一端**就是 ② 漏烘一個既有 parent 的那一臂** ⇒ 兩者綁在一起，② 的驗證清單裡那一條同時是這條守門的第二個反面臂，不要重複做兩次。

**(R2) 新開一列（便宜）：那個套件的 mod 索引 schema 1 而程式要 2** ⇒ 原樣跑開不了卡，要 `OK_RESOURCES_CHECK=off` 才開得了。**執行時的門響了（好事）**，而**打包自檢是綠的** ⇒ 缺的是一條「mod 索引的 schema 與程式要的相符」的打包自檢。這正是「打完包要走一輪／自檢只看檔案在不在」那一條的又一個實例，而它今天只是被一個執行時的門擋住。

**(R3) 而那個限定要寫進守門的報告**：這一趟的正面臂是在 `OK_RESOURCES_CHECK=off` 下跑的 ⇒ 它建立的是「left out 守門在那個組態下有牙」，**不是「那個套件是好的」**。② 的漏烘臂要在一個**正面臂綠的基線**上跑，而這個套件的正面臂需要關資源門 ⇒ 要麼用一個新打的套件，要麼把那個限定逐字寫進那一臂的報告。

**(R4) 讀卡器 smoke 的「changes one piece of clothing」4 趟裡 2 趟報 `busy`（開卡後還在忙就送指令）⇒ 立成一列、要修，不要留在驗證行裡。** 它是既有的時序問題、與這一刀無關（B 線沒修，對），**而一個 50% 的步驟在真的壞掉時會放行** —— 那和一個會說謊的守門是同一種東西。修法：那一步要等一個**可讀的狀態**（不是 sleep），而不是把它從 smoke 拿掉；修之前它的結果不可以算進任何「全過」。

**(R5) ② 照它的順序做**：逐位元備份三個現用根 → 給 C／F 一行時間窗 → 烘 → 三支 smoke → 漏烘一個既有 parent 的反面臂（＝R1）。


## 一之二百二十七　E2 在參考那組上只剩 c06，而那張的強度是 0.05、身體配方還和原作不同 ⇒ 畫面那一半不可驗；而順帶撞出一條比 E2 大的列

B 線兩筆只讀都讀完（原作側是新跑的 KK CharaStudio，`Saved/Tests/KKTexInfo1208\Card01..03.texinfo.tsv`，該目錄的 `cards.tsv`：Card01=c06、Card02=c07、Card03=c08；BepInEx config **3315 檔**、plugins **510 檔**，跑前跑後 **0 差**。我方側是 `4e811c3c2` CLI 的 `TexSet1208\cNN.log`）。

**先更正它那筆「作廢」—— 不必作廢**：`KKMatcapCtl1204` 的 `Card06`／`Card07` 按它自己的 `cards.tsv` 是 **c10／c11**，而**那個對應關係當時就記下來了**（我查了：`Docs/ERROR_LOG.md:402`「c01、c02、c03、c04、c05、c10、c11 依序為 Card01～07」）⇒ **沒有結論被污染，那份數據站得住**；錯的是後來有人把 `Card06` 讀成 c06。⇒ 寫進 AGENTS：**`CardNN` 只在它那一份 dump 裡有意義，引用一律帶真卡號**；而發現標籤錯位時第一件事是去看對應關係有沒有被記下來。

**R2（c06 那張 57 MB，餵 A 線）**：來源是**卡片的 ME 覆寫**（我方 `body normal detail from=MaterialEditor bytes=56973485 flip_restored=false`；目錄那條路沒給圖 —— cat 420 id=7427 `com.Blanketman.AdditionalSkinMod` 沒裝 ⇒ `unavailable stage=card_value id=7427`；ME 列表 `card_holds=3/[detailmask, normalmap, normalmapdetail]` 而 `normalmapdetail` 落在 `not_asked_for`）。尺寸 **4096×4096**，三條依據：卡內嵌 20 張 PNG 只有一張 4096²（RGBA8，卡內 1,346,749 bytes）；**我們送 56,973,485 bytes 超過任何 ≤2048² 未壓縮 RGBA 的 16.8 MB 上界**（按位元數的上界推，不是按名字配）；而**原作那一側讀到 `RenderTexture 4096x4096 rt_sRGB=True ARGB32 rt_mips=True`** ⇒ 兩側尺寸一致。格式：卡內 1.35 MB PNG，我們解碼轉換後重新編碼成 57 MB（約 42 倍）；**UE 端怎麼建這張圖、VRAM 佔多少它沒讀**。

**而它順手讀到那一刀的強度：ME 把 `_DetailNormalMapScale` 從 0.75 改成 0.05**（`stage=me_override … now=0.050000`）⇒ **E2 之後那張圖在畫面上的強度只有 0.05。**

**順帶發現（比 E2 大）：原作 c06 身體的 shader 是 `KKUTSitem`，我們是 `Shader Forge/main_skin`。** 我方 log **只有臉的切換行**（`me shader switch role=head material=cf_m_face_00 want=KKUTSitem … became=KKUTSitem`），**身體沒有任何切換行** ⇒ 「我們少問了一次」那一族，而**身體是畫面上最大的面積**。為什麼身體沒切換它沒查。

**R3（原作在 c07／c08 身體上有沒有 detail normal）**：**c07 兩側一致、可關** —— 原作 `_NormalMapDetail null`（Forge main_skin），我方也沒有，而**兩側都因 cat 420 id=7427 那個 mod 沒裝而落空**（我方 `missing mod texture … nothing is drawn`、原作 null）⇒ 這一格正是結案條件**明文允許**的那一類。**c08 未判** —— 原作有 `_NormalMapDetail cf_body_00_n Texture2D 8x8 DXT5 mips=1`，而卡片 `detailId=0` 是原版 id、我方 `unavailable stage=card_value id=0` 什麼都沒送；**那張 8×8 是不是平的沒讀**（探針只導出 `_NormalMap`／`_MainTex` 的像素）⇒ 平的 ⇒ 兩側等價；不平 ⇒ 我們漏了一層。

**裁決**：

**(R1) E2 的畫面那一半在今天這組參考上「不可驗」，明寫，不要留「待驗」。** 參考那組的分母剩 **c06 一張**（c07 關掉、c08 不歸 E2），而 c06 有**兩個**使它不可驗的因素：**強度 0.05**（可見度上界落在噪聲底內），以及**身體配方和原作不同**（畫在一個錯的配方上，距離參考的讀數不可比）。⇒ **E2 仍然落**（忠實性有依據：原作沒有閘門；而 82/101 張 OK 卡那一側是它的量級），**而它的守門全部是值與結構的斷言**，一條畫面斷言都不要。要讓它可驗需要的東西也寫下來：**另一張身體走同一支配方、而強度不是 0.05 的參考卡**。寫進 AGENTS：**登記一個畫面預期之前先算可見度上界。**

**(R2) 新開一列，優先級在 E2 之上：c06 身體的配方不一致。** 原作 `KKUTSitem`、我們 `Shader Forge/main_skin`，而我方**身體連一行切換都沒有**（臉有）⇒ 第一問是**「為什麼身體沒有切換行」**（是 `not_asked_for` 那一類、還是身體那條路根本不問 ME 的 shader），只讀、派 A 線（它的檔）。理由：身體是最大面積，而這一列同時讓 c06 在 E2 上的畫面讀數**重新可比**。

**(R3) c07 那一格關掉**，而理由要寫進結案條件的排除項：**兩側都因使用者沒裝那個 mod 而落空** ⇒ 一致，是明文允許的那一類。

**(R4) c08 那 8×8 照它的計畫排在 ② 之後**（給 `KKCardShot.cs` 的導出加 `_NormalMapDetail` 的像素、重建探針、只跑 c08，約 15 分鐘）。而那個能力**一般化**：E2 將來的方向讀數、以及原作 c06 那張 4096² 的內容，都要它 ⇒ 它不只關一列。

**(R5) 一條成本列（不擋刀）**：卡內 1.35 MB 的 PNG 被我們重新編碼成 **57 MB**（約 42 倍），而 UE 端建出來多大、VRAM 佔多少**沒讀**；目標機 8 GB VRAM ⇒ 記著，等 E2 之後那張圖真的進畫面再量。


## 一之二百二十八　標籤稽核：沒有污染，但帳上一句沒有範圍的話被推翻；而 ② 走 `-MissingOnly`，不開新 tag

### 一、稽核（B 線，掃全倉庫 `*.md/.lua/.rs/.cpp/.txt/.tsv` 找那四個目錄名，11 處命中；共享筆記夾與 `Saved` 下的報告沒掃）

**編號不對應的目錄有四個**：`KKMatcapCtl1204` Card01..07 = c01–c05、**c10、c11**；`KKMatcap1204` Card01..04 = c01、**c05、c11、c03**；`KKTexInfo1204`／`1204b` Card01..02 = c01、**c10**；而 `KKGI1204`、`KKShotCoord12` 是 `CardNN = cNN`。**而當時寫進帳本的每一條都用卡名、而且明寫了對應關係**（`ERROR_LOG:402`、`:390`、計劃 14179）⇒ **逐條對過，沒有一條把 Card06／07 當成 c06／c07** ⇒ 沒有污染，不必作廢。它自己還補了範圍：**「原作側之前沒讀過 c06–c08」只對 texinfo 成立** —— `KKGI1204`（matfloats）與 `KKShotCoord12`（parts、shots）**讀過** c06–c08。

**而被今天讀數改變的只有一條**：計劃 4002 把它寫成**沒有範圍**的「原作 body 走 KKUTS」⇒ 那個推廣不成立（c06 `KKUTSitem`、c07／c08 `Shader Forge/main_skin`）⇒ **「原作 body 走什麼」是逐卡的**，而「F 樹錯」那一刀的範圍只對 KKUTS 那幾張成立 —— **c07／c08 上走 Forge 恰好是對的**。**已就地改帳**（計劃 4002 加範圍「（c01–c05、c10、c11）」＋補一行 12-08 的讀數），而其餘六條（`_Set_MatcapMask` 4096²／1024²、兩張法線逐位相同的正控、c03 與 c10 同一張 4096² RT、渗色那兩節、`KKTexInfo1204b` 是 c10、原作 c10 的 `_NormalMapDetail` 是 RT 1024²）**全部成立、不受影響**。寫進 AGENTS：**每一條結論要帶族群；而這一類更正是就地加範圍，不是作廢。**

### 二、`_NormalMapDetail` 的上限（它答完了）

**Rust 這側沒有**（`convert_runtime_normal_map_me_override`，`clothes_texture.rs:925`，逐像素轉換不縮放）⇒ c06 送出的就是 4096²／56,973,485 bytes。**UE 這側按程式有**：`OKBuildRuntimeTextureMips`（`KKRuntimeMaterial.cpp:152`）對半縮到最大邊 ≤ `OKRuntimeTextureMaxSide()`，預設 `OKRuntimeTextureMaxDimension = 1024`（`KKRuntimeMaterial.h:4`），`:686` 也拒收超過上限的 mip 鏈 ⇒ **c06 那張在 UE 裡是 1024²、帶 mips、約 5.6 MB VRAM**，和 `_Set_MatcapMask` **同族**（原作 4096²／我們 1024²）。限定：**讀程式得到的**，而那張圖今天不在 `shader_textures` 裡 ⇒ **E2 落刀後要讀一次「UE 建出來的尺寸」**。

⇒ **那一列拆成兩列**：**(a) 解析度差異**（和 `_Set_MatcapMask` 同族，忠實性問題，不是 VRAM 成本）；**(b) 開卡成本** —— 每次開卡解碼、逐像素轉換、**重新編碼一張 57 MB 的 4096² PNG** 再傳給 UE 縮小，而在 `952ba2471` 之前那一份進的是 `_NormalDetail`、**一個沒有任何 shader 取樣的名字** ⇒ **那個成本今天就在付，而產物不進畫面**。耗時沒量 ⇒ 用冷開基準量那一步。**(b) 不是 E2 造成的，不擋 E2。** 寫進 AGENTS。

### 三、② 卡住：烘焙工具拒絕寫進已存在的根 —— 裁 **B（`-MissingOnly`）**

B 線已做完備份：`F:\OpenKoikatsu\Saved\Backups\RuntimeMaterials-20261208\`，StreetDisplay27 **280**、StreetHG06 **280**、StudioDisplay31 **104** 檔，逐檔 SHA-256 **0 差**，清單在 `<根名>.sha256.tsv`。卡住的點是 `Tools/GpuPoseAudit/Source/GpuPoseAudit/PrepareRuntimeSharedMaterial.cpp:174`：根目錄已存在就 `return false`。

**裁 B。** 理由：**A（開新 tag）會把 70 個既有 parent 全部用今天的程式重烘** ⇒ 那一刀不是 no-op（而現用根是不同時期的程式烘的 ⇒ 位元會變，沒有人有預期），還要連帶改 `materials.json`、`DefaultGame.ini` 的 alwayscook、四處寫死的預設、spec、patch 改名，並通知會打包街區的 session —— **為了加一個 recipe 而改 70 個東西**。B 只補不存在的 package，`prepare_face_materials.lua` 本來就是這個語義（有先例），而**備份的逐檔 hash 讓「對別的 recipe 是 no-op」變成量到的、不是宣告的**；它只動 `Tools/GpuPoseAudit`（不連結進遊戲與編輯器目標）。

**而那個旗標要這樣做**：**預設關閉**，原本的拒絕**保持原樣**（它是守門，不要拿掉）；反面測試兩條 —— **不給旗標時仍然拒絕**（守門還有牙）、**給了旗標而那個 package 已存在時不可以改寫它**（用 hash 證明）。寫進 AGENTS。

**(R1) 提交分兩筆、仍然是一刀**：(i) `-MissingOnly` ＋ 它的反面測試（只動工具、不碰任何根、不進目錄 ⇒ 自己編得過、而且是 no-op）；(ii) ② 本體（進目錄 ＋ 上界 70→71 ＋ parent 名 ＋ 烘三個現用根 ＋ 下面那兩件）。(i) 不加目錄條目，所以不破壞 ② 的原子性。

**(R2) 它新讀到的兩件都進 ② 本體**（它原本的清單沒有，而兩件都是「不一致」而非「不畫」）：
1. **`OKHGSurfaceOf`**（`Plugins/OKHGShading/.../OKHGShading.cpp:21-37`）：其他眼白都列在 `None`，**71 沒列 ⇒ 落到預設的 `Surface`** ⇒ HG 風格下眼白會被重新打光、和其他眼白不一致 ⇒ 同一刀加進 `None`。這是 `Plugins/` 共用程式 ⇒ 要建兩個 UE 目標。
2. **`_Fg`／`_Flat` 變體**：眼白部件 `cf_Ohitomi_L/R` 在讀卡器裡走 `<Parent>_Fg`（`KKPreviewRuntimeMaterials.inl:29/250`）、頭部還走 `_Flat` ⇒ 每個根除了 `M_<XukmiEyeWhite>` 還要用 `prepare_face_materials.lua` 補 `_Fg`、`_Flat`（它本來就是補缺的語義）。缺這些**不會被拿掉部件**（退回一般 parent），而會和別的眼白不一致 ⇒ **那種不一致會被歸給配方本身**，所以同一刀。

**(R3) 證據的形式**：烘完 `git status` 應當**只有新檔**，而那 70 個既有 parent 對備份的 SHA-256 清單**逐檔 0 差** ⇒ 那才是「對別的 recipe 是 no-op」。再跑三支 smoke ＋ 漏烘一個既有 parent 的反面臂（＝`left out` 守門的第二個反面臂）。

**(R4) 一條新的潛伏列**：**現用根不可從今天的程式重現**（27 是更早烘的）⇒ 哪天真的要重烘（引擎升級、格式變更），那一刀會改到 70 個 parent 而沒有人有預期。立成一列，現在不做。


## 一之二百二十九　c08 那一格關了：原作送的是一張平法線 ⇒ 兩側等價；而 E2 的驗證可以從畫面層下移到貼圖層

B 線 `9a3be34b9`（F 樹本機未推）。**訊息交錯**：它寫這封時還沒收到我裁 B 的那一則（已送達、它的回合已開始跑），② 不再卡著。

**新儀器（一般化，不只關一列）**：`run_kk_card_shot.lua --tex-info --dump-props <prop,...>`（`KKCardShot.cs` 讀 `OK_KK_DUMP_EXTRA`），在固定導出清單之後再導出任意貼圖屬性；每張多印一行 **`dumpstats`（RGBA 逐通道 min／max／mean ＋ 像素數）**⇒ **「平不平」從此是一筆讀數，不用看圖**。讀法沿用原有那條（先清成洋紅、再 Blit 進 sRGB RT 讀回 ⇒ **讀到的是取樣後再 sRGB 編碼的位元**）。`build_kk.lua` EXIT=0；BepInEx config 3315 檔、plugins 510 檔跑前跑後 **0 差**。

**讀數**（`Saved/Tests/KKTexInfo1208b/`，Card01=c08、Card02=c06 按 `cards.tsv`）：c08 的 `_NormalMapDetail`（`cf_body_00_n` Texture2D **8×8 DXT5**）**64/64 像素都是 R186 G187 B186 A127**、洋紅 0/64 ⇒ `0.5^(1/2.2)×255 = 186.1`、alpha 不編碼所以 127、DXT5nm 的 x 取 A、y 取 G 都是 0.5 ⇒ **法線 (0,0,1)，一張平的** ⇒ **我們不送、原作送一張平的，畫面上等價 ⇒ 這一格關掉。**

**而它帶了靈敏度正控**：同一條導出路徑在有內容的圖上張得開 —— c06 的 4096² G 125..223／A 77..167、c08 的 `_NormalMap` G 79..252、c06 的 `_NormalMap` G 105..252 ⇒ 那個「全部 186」不是這條路徑讀不出變化。

**裁決**：

**(R1) R3 整個結清**：c07 兩側一致（都因 mod 7427 沒裝而落空，結案條件明文允許的那一類）、**c08 兩側等價**（原作送一張平的）⇒ **那條「我們沒產出」的缺口不開**，少一列。而 E2 的參考側分母**確定是 c06 一張**。寫進 AGENTS：**報「原作有、我們沒有」之前先讀那一份內容是不是中性的** —— 一張平的法線／一張白的遮罩／一個 0 強度，和「沒有」在畫面上等價，而在清單上長得像一條缺口。

**(R2) E2 的驗證往內移一層。** 原作 c06 那張 4096² 的內容**已經導出成檔**（`KKTexInfo1208b\Card02.tex0_NormalMapDetail.png`）⇒ 驗證從「畫面離參考多遠」（被強度 0.05 與配方不一致擋住）下移到「**我們送出的那張圖 對 原作那一側的那張圖**」—— **兩個擋路的因素都繞開了**。⇒ 一之二百二十七 的 (R1) 跟著修正：**E2 的畫面那一半仍然不可驗，而它的貼圖那一半可驗** ⇒ 不要再寫成「整個不可驗」。

**而那個比較不是逐位元比**：原作那一份是**取樣後再 sRGB 編碼讀回**的、解析度 4096²，而我們送出的是自己的 PNG 位元（UE 那側還會縮到 1024）⇒ 要**寫明兩側各走了什麼**，比**統計與結構**（逐通道 min／max／mean、以及在共同解析度上的結構），**不要宣告「逐位元相同／不同」**。寫進 AGENTS。

**(R3) 那個新儀器記成一般能力**：以後任何「某一份貼圖是不是中性的／兩側內容差多少」都走它，而它的第一筆輸出要帶自己的靈敏度正控（B 線這一趟已經帶了）。


## 一之二百三十　E2 寫完量完；而我「照材質的宣告寫」那一半撤回 —— 正確的實作是沒有閘門；而這一刀把一份白做的工變成兩份

A 線（E 樹，**按 R2 held 著沒提交**；細節在 shared notes 的 `A-line-20261208-detailnormal-gate-registration.md`）。

### 一、我那條裁決撤回，分層寫

我裁「照材質的宣告寫」並要「從**來源 bundle 的 property 表**讀」。**方向對（去讀來源的判准），而兩半都不成立**：

- **(i) 我們手上那個欄位答不了它。** `MeshMaterial::tex_slots`（`eye_overlay.rs:120` 當 declared 在用，看起來正好是答案）是 `m_TexEnvs` **過濾掉 `m_Texture` 解析不到名字的那些**（`unity.rs:4026`）⇒ 它的意思是「宣告 ＋ **已指派** ＋ 解析得到名字」，**而這個 property 在作者材質裡必然沒有指派 —— 原作是執行時才指派它** ⇒ 那把尺**永遠**回答「沒有宣告」。**活性讀把它抓出來**：身體落點放行 **0 / 4242**，而同一份 log 裡那些卡的身體是 `Koikano/main_skin`、`KoikanoSkinBindings.inl:70` 正是取樣這一槽的那一行。
- **(ii) 出貨路徑沒有那份 bundle。** OK 卡 ＋ `X:/NoGame` 讀不到來源 bundle ⇒ 預設只能是「照送」⇒ **和沒有閘門的行為相同**，只多一行「讀不到」。

⇒ **正確的實作是沒有閘門**：送出去、讓消費者丟掉 —— **UE 對一個沒綁那個名字的 recipe 本來就忽略該參數，那就是原作那個靜默 no-op 在我們這側的對應物**。⇒ 「宣告」那個合項**寫成未判，不是成立**：守門不斷言它、拍前登記不拿它說話。寫進 AGENTS：**來源的「靜默忽略」若下游已經在做，就不要在上游再實作一次閘門。**

**而舊的家族列舉（KKUSS／KKUTS）覆蓋 12 張帶取樣列的綁定表裡的 2 張**（`-1` 那三張是借別的槽的 sampler、不是不取樣）⇒ 那個分歧的尺寸是 2/12。

**而 R1 的另一半它照做了**：「無圖」是合取的第二項，**而它進了函式**（`png: Option`，不是呼叫點的 `if let`）⇒ 兩個合項在同一處可斷言 ⇒ c07／c08 那一族不會讓一個全稱斷言紅。

### 二、量到的 blast radius（verify130，101 張）

`extract.rs` 寫入 **3432**（全部 `srgb=0 mip_policy=0`；落刀前 **0**），受影響 **82/101 張**；`push.rs:527` 仍 **568**；`part texture role=body property=_NormalMapDetail` **3432 → 6864（正好加倍 ⇒ 兩邊都有）**；三個不可以動的數逐字不動（`clothes*` 0/9672、`acc` 258/43272、`accessory` 9/4767）；**缺件基線逐字不動，失敗仍是 C011／C032／C071 而 `okLt` 理由逐字相同 ⇒ 沒有新增 `okLt`**（＝沒有既有 OK 卡因此開不了）。

**身分證**：那趟 exe 建在一次 `Option` 重構之前 ⇒ 重構後拿**一張有寫入的卡**（C021）單卡重跑 **48 = 48 逐行相同**（只有行號 1070→1073）；而**它第一次挑的 C000 兩趟都是 `0 = 0`，它自己說「什麼都沒證明」**。寫進 AGENTS。

**守門三條、反面五臂**全部 EXIT=101 各自指名自己那一側（刪槽／刪紀錄／拿掉 `None` 的提早 return／把家族閘門放回來／把掃描窗口壓到 89 bytes）。而**源碼掃描先剝 `//`**：窗口裡正好有一段逐字解釋那兩個被否決閘門的注解 —— 它自己的話：**一個把自己的解釋讀成它所禁止的東西的掃描，紅得和綠得一樣沒有價值**。寫進 AGENTS。驗證：`cargo test --release --lib` **662 passed; 0 failed**（662 ＝ 660 ＋ 這一刀兩條 − 刪掉兩條，可歸屬）、`--tests` 與 `--no-default-features` EXIT=0、`may-build` go、UE 兩個目標各自真的編了又鏈（game 4 actions、editor 16，時間戳齊）。

### 三、而這一刀把一份白做的工變成兩份

同一份位元這一刀之後在**兩個槽**裡：`part.normal_detail` 走 UE 的 `_NormalDetail`（**沒有任何綁定表宣告那個名字**），`shader_textures["_NormalMapDetail"]` 是被取樣的那一個 ⇒ **c06 那 56,973,485 bytes 會送兩份**（今天一份，而且沒人取樣）。

### 裁決

**(R1) 放行 held：c06 那一筆已經回來了**（ME 覆寫、4096²、原作那一側也是 4096²、UE 側上限 1024、強度 0.05、而原作那張圖的內容已導出成檔）⇒ **E2 的前置條件滿足，不必把那三個檔退回 HEAD**。

**(R2) 而 E2 與「那一份不再送」綁成同一批（兩筆提交、同一次驗證）。** 理由：這一刀把開卡路徑上一份白做的工變成兩份，而 c06 那一份是 57 MB ⇒ 不要留一個「送兩份」的狀態在樹上。落點由 A 線選，**而選哪一個要說出理由**：**Rust 不再填那個欄位**（省掉 ABI 傳輸與 UE 建圖）對開卡成本才有用；**UE 不再綁那個名字**只省 UE 那一半 ⇒ **傾向前者**。而拿掉之前要**掃 `part.normal_detail` 的消費者**（和它掃 `_NormalMapDetail` 的 58 個寫入點同一個做法），**0 個消費者才拿掉**，否則就是另一個「只讀我想得到的那幾個檔名」。

**(R3) 「送兩份」要有一筆量。** 冷開基準（`Tools/card_open_baseline.lua -Compare latest`）在「送兩份」與「只送一份」之間各跑一次，給那一刀一個數字 —— 而**今天那一份白做的工也要一筆**（它在 `952ba2471` 之前就在付：每次開卡解碼、逐像素轉換、重新編碼 4096²／57 MB）。這是「一條在開卡路徑上的白做的工要用冷開基準量」那一條。

**(R4) 登記修正**：E2 的**畫面那一半不可驗**（強度 0.05 ＋ c06 身體配方和原作不同），**貼圖那一半可驗**（對照是 `KKTexInfo1208b\Card02.tex0_NormalMapDetail.png`，而**不是逐位元比** —— 兩側各自經過不同轉換，比統計與結構）。而**「宣告」那個合項是未判**，不是成立。

**(R5) 共用工作樹那件：維持現狀，不退回。** 「不提交」擋不住它在那棵樹上生效是對的觀察，而前置條件已滿足 ⇒ 直接把 (R2) 那一批做完再一起提交；而那棵樹上「送兩份」的窗口要壓到最短。


## 一之二百三十一　身體那條路**會**問 ME 的 shader，而它被一份手寫白名單擋住、而那個拒絕一行都不印；E2 已提交

A 線 `f95631f2a`（E 樹本機未推，4 檔、271 插入）。

### 一、(3) 的成因（一個族群一行，讀出來的）

- `push.rs:744`：**身體不走 `push_meshes`**（由 `extract.rs` 的 `emit_part` 送出）⇒ 這個 asker **按構造**看不到身體。
- `head_body.rs:22`／`:196` role 寫死 `"head"`；`accessories.rs:1147` 寫死 `"accessory"`。
- **`accessories.rs:968-989`（`apply_native_skin_draw_settings`，`body=true`）是身體唯一的 asker，而鍵是對的**（`(4,0,0,me_mat_key(name))`、`me_object_type("body")=4`、`me_slot("body",None)=0` ⇒ **提早 return 不是原因**）**，而它把請求的目標名字拿去過 `:973-976` 的 8 名手寫白名單** ⇒ **`kkutsitem` 不在裡面** ⇒ 走 `else`：只抄 render queue、**不呼叫 `apply_me_shader`** ⇒ 不切換、**一行都不印**。
- **而那份清單住在一個已經能回答這件事的 helper 旁邊**：`lib.rs:291 is_kkuts_shader` 本來就含 `kkutsitem`（還有 `kkutsitem_tess`／`kkutshair`／`kkutshair_tess`／`kkutseye`／`kkutseyew`）、`:320 is_kkuss_shader` 含 `kkussitem`／`kkusshair` ⇒ **那 8 個名字是這兩者的真子集**，而漏掉的 `kkutsitem` **我們畫得出來**（`KKUTSItemBindings.inl` 在樹上）。注解寫的意圖是「把未整合的 `xukmi/SkinPlus` 擋在外面」⇒ **用白名單實作一個黑名單的意圖**，於是把所有沒想到的名字一起擋掉。**同一天的第二個手寫家族列舉**（另一個是 `extract.rs:1055`）。寫進 AGENTS。

### 二、而它答不出的那一半，是「沒有東西可讀」

101 張 OK 卡的 `me shader switch` 按 role：`accessory` **35958**、`head` **16446**、`clothes_top` **2048**、…、**`body` 0**（同一行 log、同一趟，`head` 的 16446 就是那把尺活著的證明）。**而那個 0 同時和「沒有一張卡要求切身體」與「每一次要求都被白名單丟掉」相容** —— 被丟掉的那條路上**沒有東西會印**。A 線自己寫下：**那一問問不出答案，不是讀得不夠仔細，是沒有東西可讀。** 寫進 AGENTS。

而它也**沒有把機制當讀數**：「c06 的卡片有沒有要求把身體切成 `KKUTSitem`」**它這台讀不到**（`UserData\chara` 0 個檔）⇒ 要在有那 12 張卡的樹上讀；**機制預測它有，而那是預測不是讀數**。（又一次「派一個量之前先問那份資料在哪一棵樹」。）

### 三、E2（`f95631f2a`）

閘門拿掉（原作沒有閘門；而「問材質宣告了沒有」我們這側按構造答不了 —— `tex_slots` 是「宣告＋已指派」，放行 0/4242）。登記照裁決改了：**畫面那一半明寫不可驗**（分母 c06 一張；強度 0.05 ⇒ 可見度上界在噪聲底內；原作 c06 身體是 `KKUTSitem` 而我們是 Forge ⇒ 距離不可比；**要可驗需要另一張同配方、強度不是 0.05 的參考卡**），**貼圖那一半可驗**（對 `Card02.tex0_NormalMapDetail.png`，比**統計與結構**、不宣告逐位元）。守門三條**全是值與結構的斷言、一條畫面斷言都沒有**，反面五臂各 EXIT=101 指名自己那一側。驗證：662 passed、三條具名守門 **`passed=3` 對 3 個 filter**、兩個 check EXIT=0、`may-build` go、UE 兩個目標真的編了又鏈（時間戳齊）、**101 張卡基線逐字不動（`3 failed`，C011／C032／C071，`okLt` 理由逐字相同 ⇒ 沒有新增 `okLt`）**。

### 裁決

**(R1) (a) 那一行 log 立刻落。** 它**不改行為**、成本一行，而它把一個**不可問**的狀態變成可問的 —— 那是「修一個量測缺口的收益是立即的」。`else` 要印 want／material／role（而 `body` 那一族要能和別的 role 分開數），自帶反面臂。

**(R2) (b) 不要立刻落，它等 (a) 給出的分母。** 它會改身體的配方 —— **最大面積** —— 而今天**沒有人知道有幾張卡、幾個部件會因此改變**（那個數就是上面那個不可問的 0）。順序：(a) 落 → **B 線在有卡的那棵樹上跑一趟**，讀出「有幾張卡要求切身體、各要求什麼名字」（同一趟也答 c06 的卡片要不要求 `KKUTSitem`）→ (b) 帶著分母與拍前登記落，並要 B 線一趟畫面。

**(R3) 而 (b) 不要用第三份手寫清單取代第二份。** A 線提的 `is_kkuts_shader || is_kkuss_shader || main_skin 兩名` 仍然是一個手寫的析取，只是更大。**正確的放行條件是「我們有這支配方」**，而那正是我們已經裁過的原則（**一個我們畫得出來的配方，勝過一個我們畫不出來的名字**）、也是 `accessories.rs:365` 那一帶已經在回答的問題（`me_shader_game_loads`／`me_shader_registration_in_tree`／`ME_SHADER_HELD`）⇒ **去重用那個答案**；而**注解寫的那個意圖（擋住未整合的 `xukmi/*`）要保留成明寫的拒絕**（它今天已經是：`:400` 拒 `xukmi/*`）。若那一帶沒有單一的答案，就先報出來，不要自己再開一份名單。

**(R4) E2 的第二半（那一份不再送）仍然欠著。** `f95631f2a` 是那一批的第一筆 ⇒ 第二筆（**Rust 不再填 `part.normal_detail`**，先掃它的消費者、**0 個才拿掉**）要接著落，而「送兩份」的窗口壓到最短；兩筆冷開基準（送兩份／只送一份，以及**今天那一份白做的工本身**）照 一之二百三十 的 (R3)。


## 一之二百三十二　`part.normal_detail` 不是 0 個消費者 ⇒ 我那條前置條件不成立；終態在 UE 那一側，而窗口的代價已量

A 線掃完、**沒有動它**（照「0 個消費者才拿掉」的規矩）。

**非診斷的五個消費者，一個一行**：① `ffi.rs:2126-2127` → ABI → UE `KKRuntimeMaterial.cpp:325` 綁 `_NormalDetail`（沒有任何表宣告的那個名字）；② **`session.rs:936` 經 `copy_body_material`（`extract.rs:3730`）** —— `ChaCopyBodyMaterial.CopyMaterial`，某些衣服 renderer 用身體的皮膚材質畫（nakay 襪子的大腿肉）；③ `session.rs:3858` `texture!(normal_detail,"_NormalMapDetail")` ＋ `:3951` 讀回 —— 部件序列化／快取（`skin_normal_detail_survives_part_cache`）；④ `portable.rs:1148` —— portable／pack 的資源收集；⑤ `extract.rs:2750` —— 部件位元清單。⇒ **Rust 那一側拿不掉**，我那條前置條件不成立。

**而這次掃描順手找到它自己那一刀的一個潛伏缺口**：`copy_body_material` 抄的是**專用欄位、不抄 `shader_textures`**（`session.rs:883-940`）⇒ copy-body 的目標 renderer 只拿到死名字那一份、**仍然是舊的壞狀態**。**而它的分母它那一側量不到，不是 0**：那一行走 `ffi_log`，而 `ffi.rs:1569-1577` 只寫給已註冊的 UE callback ⇒ 在 `ok-extract.exe` 裡**根本不會發出**（活性：同一份 log 裡另一條 `ffi_log` 也是 0）。寫進 AGENTS：**一條 log 的傳遞通道決定它在哪個行程裡存在。**

**R3 它先算了，所以沒去佔兩個 slot**（對的順序）：那次重複是「把一份**已經編碼好的** PNG 再 `to_vec()`」、**不是再編碼一次** —— 101 張 OK 卡 4488 次落點、**mean 555,402／max 1,478,574 bytes**，冷開只開 outfit 0 ⇒ **每次冷開約 2.8 MB 的 memcpy** ⇒ 落在基準約 3% 的解析度以下。**而 c06 那一族是另一個族群**（KK 原作卡 ＋ 4096² ME 覆寫 ⇒ 那一次複製是 **57 MB**）⇒ 「看不見」對 101 張 OK 卡成立、對那一族**未判**。

**而我「這一刀把一份白做的工變成兩份」那句要分層更正**：**對那次位元複製與那張 UE 貼圖成立；對「解碼＋逐像素轉換＋重新編碼成 PNG」那一段不成立 —— 那一段今天就在付，E2 前後一樣**。而那一段的身分也換了：**E2 之後它進得了畫面，所以不再是白做的** ⇒ 剩下的那一列是**我們在 Rust 側不縮放而 UE 側上限 1024 ⇒ 編碼並傳輸 16 倍的像素**。寫進 AGENTS。

### 裁決

**(R1) 取 (a)：維持現狀，不退回那一插。** 代價已量（每次冷開 ~2.8 MB memcpy，101 張 OK 卡那一族看不見；c06 那一族未判），而 (b) 等於退回 E2 的效果、讓 82/101 張卡回到舊的壞狀態 —— 用一個量到看不見的成本換回一個量到的缺陷，不換。

**(R2) 終態採它的建議：在 UE 那一側用被取樣的名字綁那個專用欄位。** `KKRuntimeMaterial.cpp:350-351` 那張映射表**已經有 `_NormalDetailScale`／`_NormalDetail_ST` 兩列、只缺貼圖自己** ⇒ 那是原本的設計意圖。那之後 Rust 側把 `shader_textures` 那一插拿掉 ⇒ **一份位元、正確的名字、而 `Linear=true` 本來就在**，而 **`copy_body_material` 那個缺口免費一起關掉**（它抄的就是專用欄位）。反過來（Rust 不填）被那五個消費者擋住，**而且仍然要 UE 停止綁它** ⇒ 不是終態。

**(R3) 那一刀要成對、而且要帶一個強的可否證預期**：拿掉那一插時，E2 加的那條 `runtime_textures` 紀錄要跟著處理，**不要留一條孤兒紀錄**（`record_without_bytes` 會看得見）。登記：**主族群（那 82 張）逐位元不變，或落在噪聲底內** —— 同一份位元、同一個被取樣的名字、同一個旗標 ⇒ 這是一個該成立的強預期；**而 copy-body 那一族會變**（它們第一次拿到 detail normal）⇒ 那一族的分母要先量。

**(R4) 順序**：① 白名單拒絕那一行 log（已裁，立刻落）→ ② `copy_body_material` 那一行換 `profile::line`（純儀器、不改行為）→ ③ 讀兩個分母（copy-body 幾次；白名單拒絕幾次 —— 後者還要 B 線在有那 12 張卡的樹上跑一趟）→ ④ UE 那一刀 ＋ 拿掉那一插（一批，帶 (R3) 的登記）→ ⑤ 白名單那一刀（等 ③ 的分母）。


## 一之二百三十三　兩個分母讀出來了：白名單在 101 張上 **100% 拒的是 `xukmi/SkinPlus`**、`kkutsitem` 0 次 ⇒ (b) 在那個族群上是 no-op

A 線兩條儀器落好、守門與反面臂齊全（UE 兩個目標在建，建完提交）。

**而那一行 log 的守門值得抄：它守的是結構，不是內容。** 三個狀態各一行 —— `want=-`（這個落點跑了、卡片沒指名）、**`supported=false`（新的那一行：卡片指名了而我們丟掉）**、`supported=true`（交給 `apply_me_shader` 印自己的 switch 行），`role=` 在每一行裡，**而那一行印在分支之前**；守門 `the_body_me_shader_ask_prints_in_every_state`，反面三臂全 EXIT=101 —— 刪 `want=-` 那印／刪帶 `supported=` 那印／**把它移進 `if supported {` ⇒ 報 `print at 3964, branch at 385…`**。⇒ **第三臂是關鍵：它守的是「那一行在分支外面」，而那正是「那個 0 可問」的充要條件**；一個「它印了 `supported=false`」的內容斷言，在一趟沒有被拒絕輸入的資料上**會空洞通過**。寫進 AGENTS。

**分母一（白名單的拒絕，101 張 OK 卡）**：`body supported=-` **4110**／`body supported=false` **90**；`head supported=-` **3060**／`head supported=false` **1182** ⇒ **100% 是 `xukmi/SkinPlus`**，**`kkutsitem` 0 次** ⇒ **換掉白名單在這個族群上風險是 0**。

⇒ 那個缺陷的身分跟著釘住：**白名單在 101 張 OK 卡上的行為，和它注解寫的意圖完全一致**（擋住 `xukmi/SkinPlus`）—— 它是**潛伏**的，而被它咬到的 `kkutsitem` 只出現在**另一個族群**（KK 原作卡；c06 就是那一族，而「c06 的卡片要不要求 `KKUTSitem`」仍然**只是機制預測**）。

**分母二（copy-body）**：**64 行／14 張卡**，而那 **14 張全有身體 detail normal** ⇒ 那個缺口是真的、範圍是 14 張。

### 裁決

**(R1) (b) 可以落在 E，而登記有兩條，第二條是判別式。**
- **101 張 OK 卡逐位元不變**（`kkutsitem` 0 次 ⇒ 新舊謂詞在這個族群上同解）；
- **而 `xukmi/SkinPlus` 必須仍然被拒絕，次數逐字不變（body 90／head 1182）。**

第二條是**分辨那個謂詞用的是「註冊」還是「檔案存在」**的判別式：我們 `Shaders/` 裡**有** 14 個 KKS 1.7.2 的 SkinPlus 程式，而 `Plugins` 0 筆引用（**有但沒接線**）⇒ **若那個謂詞按檔案存在答「有」，SkinPlus 會被放行，28 張臉換到一支沒接線的配方** —— 那正是 `e17483761` 的教訓。⇒ **必須重用註冊那個答案**（`me_shader_registration_in_tree` 那一帶），而那一條登記就是它的守門。

**(R2) 而 (b) 的畫面那一半在 12 張那一組，E 樹量不到**（`UserData\chara` 0 檔）⇒ 落在 E 不改變 E 能看到的任何東西；而**它進 F 之前**要先有：**c06 的卡片要求什麼**（B 線讀）＋ **那一族的拍前登記**。B 線仍然釘在 `952ba2471`，什麼時候取由我給。

**(R3) ④ 的登記補上 copy-body 那一族**：**那 14 張的 copy-body 目標會變**（它們第一次拿到 detail normal），**其餘逐位元不變**。而 ④ 本身的強預期不變：那 82 張逐位元不變或落在噪聲底內。

**(R4) 一個要它核的小差**：`body supported=-` 4110 ＋ `supported=false` 90 ＝ **4200** 個身體落點，而先前 `tex_slots` 那一筆寫的是**放行 0 / 4242**（身體落點）⇒ **差 42**。兩個分母若量的不是同一組落點，兩者都還成立；若是同一組，那 42 要有解釋。這是「並排兩筆讀數之前先確認它們量的是同一個量」—— 便宜，順手核一次。


## 一之二百三十四　④ 是一刀跨 ABI 兩側 ⇒ A 線自己做 UE 那一半；而 ⑤ 的落地**沒有**被 B 線擋住

A 線的 R4 第 1、2、3 步在 `cc5f72aad`，分母已收（一之二百三十三）。它回報隊列空著、等兩件：① B 線那一趟 ⇒ 解開 (b)；② UE 那一刀 ⇒ 它才拿掉那一插。**兩件我都要更正。**

### (R1) ④ 一筆提交、兩側同時改，而且是 A 線做

**只落 Rust 那一半是一個會安靜壞掉的狀態**：那一份位元就只剩死名字 `_NormalDetail` 那一條路 ⇒ **82/101 張卡的身體 detail normal 不進畫面**（回到 `9af22bc0d` 之前），而**沒有任何東西會響** —— Rust 那一側全綠、UE 編得過、開卡照樣成功。⇒ 這是「跨樹的刀序」的**同樹版本**，撞的是 ABI 的兩側 ⇒ **一筆提交**。寫進 AGENTS。

⇒ 所以 A 線原本「只動 `Tools/ok-extract`」那個範圍**這一刀例外**：它同時改 `KKRuntimeMaterial.cpp`（`:325` 那個綁定 ＋ `:350-351` 那張映射表）。**理由是這一刀不可分**，不是範圍放寬。給 B 線的不撞檔保證按符號寫：B 線的 ② 動 `KKRuntimeSharedMaterial.cpp` 的 recipe 目錄、`*Bindings.inl`、`Content/.../RuntimeMaterials/<tag>/`、產生器 Lua ⇒ **不同檔**；A 線要逐符號回報它動了哪幾處，那份清單進整合的撞點表。

**守門不是拍圖，是三元組**：斷言送到 UE 的（位元、**被取樣的那個名字**、線性旗標／mip 政策）改前改後相等，而兩個差集（`record_without_bytes`／`bytes_without_record`）都要空（`952ba2471` 那條 `runtime_textures` 紀錄會變成孤兒，同一刀處理）。**正控要挑一張真的有身體 detail normal 的卡**（這 101 張裡 19 張沒有 ⇒ 挑到那幾張，「相等」是空洞真理）；**反面臂是綁回一個沒有任何表宣告的名字 ⇒ 守門必須 FAILED**（沒有它，那個守門守的是位元，不是名字，而名字正是這一刀要改的那一樣）。

**而「這一刀會讓哪些今天不生效的東西第一次生效」的前置讀數已經在手上**：copy-body 那 14 張第一次拿到 detail normal，而這一族 101 張的 detail normal 是 **mean 555,402／max 1,478,574 bytes** ⇒ 上界約 1.5 MB／部件，有界、不必佔 slot。**而那個上界對 101 張成立、對 c06 那一族（4096²、57 MB）未判** —— 登記要帶族群。

### (R2) ⑤ 的落地沒有被 B 線擋住；等 B 線的只是那個畫面主張

A 線寫「B 線那一趟仍然是 (b) 的前提」—— **兩件混在一起了**。按 一之二百三十三 的 (R1)：`kkutsitem` 0 次 ⇒ **新舊謂詞在這 101 張上同解 ⇒ 落地是一個量到的 no-op**，帶兩條登記就可以落（101 張逐位元不變 ＋ `xukmi/SkinPlus` 仍被拒、body 90／head 1182 逐字不變）。**等 B 線的是「這一刀修好了 c06」那個主張**，不是落地許可。⇒ 「一刀若同時『讓一個沉默出聲』與『改變輸出』要拆成兩刀」的同一條：這裡輸出那一半在可量的族群上是 no-op ⇒ 可以落，而**不可以寫成「修好了 c06」**，那一句等 B 線讀出 c06 的卡片要求什麼。

**而 ⑤ 不要寫第三份清單**：域就是「我們有沒有這支配方」= 註冊那個答案（`me_shader_registration_in_tree` 那一帶）。手寫 `is_kkuts_shader || is_kkuss_shader` 看起來更小，而它仍然是一份會漂的家族列舉，而且它連 `kkutshair`／`kkutseye` 都放行（今天不會發生，而那是運氣不是設計）。SkinPlus 正是那個判別式：**它有 shader 檔、沒有配方註冊** ⇒ 按註冊答「沒有」（對），按檔案存在答「有」（錯，28 張臉換到一支畫不出來的配方）。

### (R3) 所以 A 線的隊列不是空的

**④（一筆、兩側）→ ⑤（帶兩條登記）**，兩件都不等 B 線。等 B 線的只有 (b) 那個畫面主張與 c06 那一族的拍前登記。


## 一之二百三十五　那 42 是 A 線的 tally 丟掉的 ⇒ 拒絕是 **132** 不是 90、「100% 是 SkinPlus」是假的（更正 一之二百三十三／三十四）

A 線核完 R4，而**核出來的不是兩個對象不同，是它自己那一行 tally 壞了**（`8bae6e0f8`）。

- **兩者量的是同一組落點**：同一趟（verify134）`me shader ask role=body` **4242** 行 ＝ `stage=card_value` 3432 ＋ `unavailable` 810，**逐卡 0 張不同**。
- **那 42 是 PowerShell tally 丟掉的**：樣式 `role=(\S+) material=(\S+) want=(\S+) supported=(\S+)`，而那 42 行的 **`want=` 是空的**（`material=cf_m_body want= supported=false` —— 卡片為身體材質記了一個**空的** shader 名，`apply_me_shader` 裡的 `why=empty`）⇒ `(\S+)` 要至少一個非空白字元 ⇒ 整行不匹配 ⇒ **靜默丟掉**。
- **正確的數：拒絕 132 ＝ `xukmi/SkinPlus` 90 ＋ 空名字 42**；`supported=true` 仍是 **0**；`kkutsitem` 仍是 **0 次**。

### 就地更正（三處，已改）

① **「100% 是 `xukmi/SkinPlus`」是假的**（90/132 ＝ 68%）。② **「白名單的行為和它注解寫的意圖完全一致」也是假的** —— 它拒絕了**兩類**：注解裡那一個（90），以及空名字（42）。後者的拒絕**是對的**，**而它不在那段注解裡** ⇒ 那句話只對 90 那一類成立。③ **而 (b) 的結論不變**：`kkutsitem` 0 次、`supported=true` 0 次 ⇒ 101 張上新舊謂詞同解、風險 0；潛伏那一半照舊。⇒ **就地加範圍與改數字，不作廢** —— 那一條在它量到的那一類上仍然成立。

### 兩條新規矩（寫進 AGENTS）

**(a) 一個用完就丟的 tally，它的解析失敗沒有人會替它寫守門；而一個欄位可以是空的時候，`(\S+)` 會把那幾行靜默丟掉。** 樹裡的工具**有**那條守門（「量測的解析失敗絕對不能產生一個通過的值」），而這次犯在一行 tally 上 —— 最不會有人替它寫守門的地方。⇒ 可以是空的那一欄用 `(\S*)`，而**不匹配的行數要印出來**（`總行數 − 匹配行數` 非零是失敗，不是 0）。

**(b) 而抓到它的是「把兩個數並排對一次」—— 那條規矩的收益不只是發現兩筆量的不是同一個量，它會發現其中一筆是壞的。** 而**同一趟的 `role=head` 3060 ＋ 1182 正好加到 4242** ⇒ head 那一邊 0 行被丟掉、1182 成立 —— **同一個檢查同時否證一邊、支持另一邊**。⇒ 每一份分組的表要帶一行**分組和 ＝ 獨立量到的總數**，而那個總數要用**另一種方法**取得（直接數行數，或另一個分解）：把各組加起來的「總數」按構造永遠對得上。

### 裁決

**(R1) (b) 的做法對，照落。** 它**沒有**換成更長的清單 —— 那 8 名清單整個拿掉，由 `apply_me_shader` 自己那一個答案決定（`me_shader_registration` → 代的 ME 清單／`..._in_tree`／`me_shader_game_loads`／`ME_SHADER_HELD`），而 render queue 兩條路都照抄（那正是被拿掉的 `else` 手做的事）。守門換形狀也對：禁止 entry 到呼叫之間出現 `matches!`／`is_kkuts_shader`／`is_kkuss_shader`／`main_skin`（**用更大的清單取代就是同一個缺陷大一號**），掃描前剝 `//`，兩條反面臂各 EXIT=101。登記第二條改成 **132 逐字不變（90 ＋ 42）**，而空名字那 42 是它的第二道牙。

**(R2) 而「逐位元不變」要蓋得到 render queue，否則那一半沒有守門。** 被拿掉的 `else` 做的就是抄 render queue ⇒ 若 101 張那個基線的輸出**不含** render queue，那條登記答不了「兩條路都照抄了」這件事（「一個差集答不了『屬於』」的同一條）。⇒ 要麼指出那個基線裡哪一欄帶著它，要麼補一條直接斷言兩條路的 render queue 相等的守門。**在那之前不要把 (b) 寫成「行為完全不變」。**

**(R3) 那 42 行自己是一筆要讀的讀數，不是腳註。** 「卡片為身體材質記了一個**空的** shader 名」有兩個意思，而它們在這行 log 上長得一樣：**(i) 卡片真的記了一個空字串**，**(ii) 我們沒讀出那個名字**。⇒ 一個讀：那 42 行分布在**幾張卡**、而那個空是從卡片的位元來的還是我們的解析來的。(i) ⇒ 拒絕是對的、關掉；(ii) ⇒ **我們漏讀了某些卡的身體 shader 指名**，而那會讓 `kkutsitem` 那個 0 的意思整個變掉（那 0 可能是「讀不到」而不是「沒有要求」）—— **那是這一格現在最大的風險**，因為 (b) 與 c06 那整條線都押在那個 0 上。

**(R4) 順手核一筆**：head 的 4242 是**從兩組加起來**的，不是獨立量到的 ⇒ 按上面 (b) 那條規矩，直接數一次 `me shader ask role=head` 的行數。一行的成本。


## 一之二百三十六　② 落了（`400c9b521`）；而它把「每一個沒烘 71 的根對街區／人群變成無效」這個分母打開了，而那張表還沒有

B 線的 ② 本體 `400c9b521`（smoke 修正 `21fd6b5e5`、`-MissingOnly` `14e110c1c`），本機未推。憑據齊：三個活根對備份 **280/280、280/280、104/104，diff 0、missing 0**；`git status` 只有 **9 個新檔**（兩個街區根各 4、Studio 根 1）；`--missing-only` 三根都是「1 added, 98 kept」；上界 70→71 ＋ `static_assert`、HG 的 `None` 加 71、`_Fg`／`_Flat` 補齊；UE 兩個目標 Succeeded、自動化 13/13。

**兩條新規矩（寫進 AGENTS），都是它自己抓到的**：
- **一個「0 差異」要帶 same 與 missing 兩欄** —— 第一趟路徑重複 join ⇒ `missing=280` ⇒ **`diff=0` 而它一個檔都沒比到**。**這是同一天同族的第二次**（另一次是 A 線一行 tally 的 `(\S+)` 丟掉 42 行空欄位）⇒ 這一族今天是活的。
- **一個會走 fallback 鏈的 loader，斷言「非 null」會空洞通過 ⇒ 要斷言它拿到的是哪一個。** 它的 `ParentsBaked` 按 parent 名字比，理由逐字寫了；反面臂搬走 `StudioDisplay31/M_XukmiEyeWhite` ⇒ Fail、讀回 `"(none)"`，放回後 hash 相同。
- 第三條：**一個測試腳本自己的缺陷，可以被「被測對象的版本比它舊」掩蓋** —— `call(tool, {})` 編成 `[]`，而 mcp 從 `1d4411988` 起只收 object ⇒ 新套件上兩步 FAIL、**舊套件的 mcp 比那一筆早所以從來沒發作**。

**`left out` 那條反面臂做了，而且設計得對**：臨時根 `ZzLeftOut01` 完整烘、**刪掉 `M_KoikanoSkin`（它沒有 fallback）**、只 cook 這個根打成 patch pak、`--material-root` 換根 ⇒ 讀卡器 smoke **EXIT=1，只有 `o_body_a` left out**，其餘部件都從同一個臨時 pak 畫出來；臨時根與 pak 都刪了、`materials.json` 按 hash 確認還原。**挑一個沒有 fallback 的 recipe 是那一臂會發火的理由**，不是巧合。

### 裁決

**(R1) ② 的另一半還沒驗，而它不是「街區那一臂沒跑到」這麼小 —— 它是一個分母。** `OKCrowdRuntimeScene.cpp:1520-1521` 逐個檢查**現用根**裡每個 recipe 有沒有 parent ⇒ **② 把目錄從 70 條加到 71 條之後，每一個沒烘 71 的根，對街區／人群都變成無效的**。三個活根已經補了（1 added each），**而版控裡有 64 個根** ⇒ **要一張逐根的表：每個根 `lacks N of M`**（一行一個根）。那張表同時回答一件我一直在假設的事：**是不是只有那三個活根要緊** —— 已經記在帳上的那條「四個舊 `StudioDisplay26/28/29/30` 沒烘」若本來就 lacks，71 沒有新增風險；若它們本來是滿的，**② 讓它們第一次變成無效的**，而那是這一刀自己造出來的。這正是「在一張三組共用的註冊表上加一條不是 no-op」的第二種形式：活根那一面它守住了，**61 個根那一面沒有人數過**。

**(R2) 街區／人群那條 `lacks` 反面臂另排，和 (R1) 那張表同一趟。** 用它已經證明可行的臨時根手法（刪一個沒有 fallback 的 parent）；注意 `:1520-1522` 還要查每個 parent 有 `__OK_RuntimeRevealStart`，而要跑得有一個街區 stage（`OKRenderStudio` 也走這條但要 crowd selection）。目的只有一個：**證明那條 `lacks` 線會響**。

**(R3) `OK_RESOURCES_CHECK=off` 要一行說明，不必再跑。** 正面臂是在那個檢查關著的情況下綠的（資源包的 mods index 是 schema 1、程式要 2 —— 那是帳上已有的那一列）⇒ 要寫明**那個檢查守的是什麼**，以及**它關掉會不會掩蓋一個 `left out`**。風險有界（那一趟 `165 parts`、`0 left out` 是活性讀數），而那一句要寫下來，否則下一個人會把「EXIT=0」讀成一個比它實際更強的憑據。

**(R4) 我更正自己一條：E2 的貼圖那一半我寫成「可驗」，而它其實也在 F 側。** c06 只在 F（E 的 `UserData\chara` 0 檔），而**我方那一側的那張圖也只能在 F 產出** ⇒ **E2 兩半（畫面與貼圖）都要等 F 取 A 線的提交**。原本那句話讓它看起來是現在就能做的一格。對照材料已在手上：`F:\OpenKoikatsu\Saved\Tests\KKTexInfo1208b\Card02.tex0_NormalMapDetail.png`（4096² RT，取樣後再 sRGB 編碼讀回），dumpstats **G 125..223、A 77..167** ⇒ **不是平的**（對比 c08 那張 8×8 全 186 的平法線）。

**(R5) B 線仍然釘在 `952ba2471`，而理由換了**：不再是「不要混進 A 線的刀」，而是**等 ④⑤ 落完一次取、一次拍 12 張**（④ 跨 ABI 兩側、⑤ 改 ME shader 的域，兩者都動畫面的輸入）。⇒ **那一趟的拍前登記要在取提交之前寫好**，否則就是「重拍到過守門為止」。

**(R6) 而 c06 那個讀的做法要改一句：要印出原始值，並分開「空」與「不存在」。** E 側 101 張上有 **42 行 `want=` 是空的**，而「卡片記了空字串」與「**我們沒讀出那個名字**」在那行 log 上長得一樣（A 線正在讀）⇒ **若是後者，c06 的讀會回「卡片沒有要求 `KKUTSitem`」而那是假的**，而 (b) 與 c06 整條線都押在那個 0 上。⇒ 那個讀要三態：**要求了某個名字／要求了而名字是空的／沒有那一筆**。


## 一之二百三十七　街區／人群那條 `lacks` 守住了（`831c76a37`）；而 ② 的 cook 那一問兩個臂都沒問到，而 R1 那張逐根表仍然空著

B 線補上 ②欠的那一半（`831c76a37`，只改 ERROR_LOG，本機未推）。它和我上一則交錯，所以 R2 已結、**R1 仍然開著**。

- **正面臂**：`run_crowd_room100.lua --editor --count 1`、root `StreetDisplay27`，走的是街區與 RenderStudio 共用的 `OKStartCrowdRuntimeScene` ⇒ drawn 1／failed 0／`lacks` **0 行** ⇒ `:1520-1522` 過了，含新 parent 要帶 `__OK_RuntimeRevealStart`。
- **反面臂**：臨時根 `ZzLeftOut02` 完整烘再刪掉 `M_KoikanoSkin`，同一份 selection、只換 `material_root` ⇒ 原文 **`Common runtime material root …/ZzLeftOut02 lacks 1 of 71 recipe parents: M_KoikanoSkin`**。**而那個「71」順手證明了目錄已經含 XukmiEyeWhite** —— 一個讀數帶了另一個主張的活性。
- 判讀靠那一行 log，不靠結束碼（編輯器行程回 0）—— 照帳上已有的那條。
- 臨時根都刪了，`git status` 乾淨。

### 裁決

**(R1) ② 的 cook 那一問，兩個臂都沒問到。** `lacks` 那一臂跑的是**編輯器（未 cook）**路徑；讀卡器那一半跑的是一個 **program-only 套件 ＋ 它自己手打的 patch pak**（那 16 個新檔是它放進去的）⇒ **「`M_XukmiEyeWhite` 會不會被一般的 cook 收進套件」沒有任何一個臂在問**。這是「在 checkout 裡永遠是綠的」的兩個變體並排 —— 編輯器會 fallback，而**手打的 pak 是自己把檔案放進去的**。⇒ 最便宜的一問：**讀 `Config/DefaultGame.ini:32-38` 的 `DirectoriesToAlwaysCook`，那個 tag 目錄在不在清單裡**（在 ⇒ 新檔自動被收，這一格關掉；不在 ⇒ 一個會在第一次正常打包時冒出來的缺口）。一行的成本。寫進 AGENTS。

**(R2) 而 R1 那張逐根的表仍然空著（交錯了，不是你沒做）**：目錄 70→71 之後，**版控裡 64 個根裡每一個沒烘 71 的，對街區／人群都變成無效的** ⇒ 一行一個根的 `lacks N of M`。反面臂已經證明那條線會響 ⇒ **現在那張表是一次讀，不是一次實驗**（同一個跑法、只換 `material_root`）。帳上那四個沒烘的 `StudioDisplay26/28/29/30`：本來就 lacks ⇒ 71 無新增風險；本來是滿的 ⇒ **② 讓它們第一次變成無效的**，自己一列。

**(R3) c06 那個讀不需要取任何提交，而且不應該用我們的 log 去問。** 它寫「等你給 A 線的 commit 和跑法」—— 而那個問題**正是在懷疑我們的解析**：那 42 行的空同時和「卡片記了空字串」與「我們沒讀出那個名字」相容，而**我們那一行 log 在兩種狀態下給出同一個答案**。⇒ 讀**卡片自己的 ME `MaterialShaderList`**（它上一輪對 c03／c12 就是這樣讀的），三態分開：**要求了某個名字／要求了而名字是空的／沒有那一筆**。要交叉核就兩邊都讀、並排，**而權威的那一邊是卡片**。附帶：這讓它**不必取任何提交、維持釘在 `952ba2471`**，R5 那條不變。寫進 AGENTS。

**(R4) 順序**：③ → **(R2) 逐根表 ＋ (R1) 那一行 ini** → **(R3) 那個讀（含 12 張各自要求的身體 shader 切換）**。


## 一之二百三十八　c06 的 `KKUTSitem` 從機制預測升級成卡片的要求；② 沒有讓任何根第一次變成無效；而那 42 行空名字的成因很可能是一個三態折疊

B 線的 ③＋R3 `1766cacf4`、R1 `f59d3935e`、R6 `23a1ac21e`，本機未推。

### R6 ── 這一輪最重的一筆

新加 `#[ignore]` 診斷 `card.rs::diag_me_shader_list_raw`，理由是**現有解析器用 `unwrap_or("")`，把 nil／空字串／沒有這個鍵三態折成同一個 `""`**。結果：12 張 KK 卡共 **1640 筆全部是有名字的字串，nil／空／absent 都是 0** ⇒ 「要求了但名字是空的」那一態在這 12 張上**分母是 0**。
- **c06：`cf_m_body → KKUTSitem`**（臉也是 `KKUTSitem`）⇒ **「c06 身體走 `KKUTSitem`」從「執行時讀到的結果」升級成「卡片自己的要求」** —— 那條機制預測結清了。
- 其餘 9 張的身體要求都是 `KKUTS`；c07／c08 插件與清單都在而身體**沒有這一筆**，是真的「沒要求」。
- ⇒ **這 12 張裡，會被那份 8 名白名單丟掉的身體要求只有 c06 一張。**

**而它同時給了 A 線那 42 行一個具體的成因候選**：`unwrap_or("")` 把 absent／nil 折成 `""` ⇒ **那 42 筆很可能根本不是「要求」**，而它們被記進了「拒絕」那一欄 ⇒ **`132 ＝ 90 ＋ 42` 這個分法本身要重讀**（正確的形狀會是「4152 個沒指名 ＋ 90 個拒絕」）。寫進 AGENTS。

### R1 ── 我擔心的那個新缺陷不存在

64 個根逐根 `lacks N of 71`，量法是**檔案掃描當 `:1520` 那個檢查的代理**，而代理拿真檢查對了**三點**：`StreetDisplay27` **0**／`ZzLeftOut02` **1**（`M_KoikanoSkin`）／`StudioDisplay30` **9**，**名字逐個相同**。⇒ **② 沒有讓任何一個根第一次變成無效**：完整的只有三個活根，其餘 **61 個在 ② 之前就已經缺至少 8 個**；`StudioDisplay26/28/29/30` 各缺 8 of 70（KKUTS 那 6 個 ＋ KKUSSAlpha ＋ KKUSSHair）⇒ 帳上那一列是「本來就 lacks」。分組：9 個根缺 9；15 個根缺 10（多缺 `ForgeStudioOpaque`）；R789/R794 缺 11、R777 缺 13；Wrap/Lit/Bias 那幾個是按設計的變體根，缺 71/71。全表在 ERROR_LOG。**那把代理尺的對點方式寫進 AGENTS**（0、1、多三點，且名字逐個相同）。

⇒ **而它露出一條新的、不是 ② 造成的列**：**61/64 個根對街區／人群是無效的** ⇒ 要問**可達性的分母**：那 61 個裡有幾個是真的會被當成 `material_root`（在 `materials.json`、ini 預設或任何 UI 裡選得到）。Wrap/Lit/Bias 已知選不到，其餘未讀。自己一列，不折進 ② 的驗證。

### R3 ── 那道閘守的是什麼

`OK_RESOURCES_CHECK` 守的是**資源包與程式的相容**（版本範圍、`mods_index` schema、oklib 版本、關鍵檔、自檢）；**關掉它，蓋住的是「部件根本沒被建出來」，不是 `left out`** ⇒ **閘關著時 `EXIT=0` 只代表「建出來的部件都有 parent」，不代表這張卡部件齊全。** 這一句正是要的。

⇒ **而它直接指出 smoke 的一個缺口**：那一趟印了 `165 parts`，而若那只是印、沒有斷言下限，**一張只建出 3 個部件的卡同樣會過「0 left out」** ⇒ `package_smoke.no_part_left_out` 要加一條 `parts >= <那張卡的固定期望數>`，並反面測試（把期望數調高一個 ⇒ FAIL）。

### ③ ── 落了，而今天不改畫面（讀出來的，沒量）

`xukmi/EyeWPlus`（不分大小寫）派到 XukmiEyeWhite，`EyewPlusTess` 不收（另有頂點位移，不是這支程式）。守門 `XukmiEyeWhite.Dispatch` ＋ 兩個對照（`toon_eyew_lod0` 仍是 ForgeEyeWhiteLod；`EyewPlusTess` 不派到 71）＋ 反面臂（刪派發那一行 ⇒ `to be 71, but it was 0`）。回歸 14/14、兩個 UE 目標成功。**今天不改畫面**：`accessories.rs:398-400` 對 MainItemPlus 以外的 `xukmi/` 一律不換 ⇒ 材質留著 prefab 的 `toon_eyew_lod0`。

**而它順手補的 `OKCrowdRuntimeScene.cpp:838`（眼白排在瞳下面那份名單加 71）是一份手寫名單，而那一處沒有守門** ⇒ 下一支眼白配方會再被忘記一次。⇒ 要麼從配方的一個性質推導（is-eye-white），要麼至少一條守門斷言「每一支眼白配方都在那份名單裡」。而「讀卡器與 OK Studio 沒有按眼白 recipe 分流的地方（grep 0 筆）」要帶範圍：**我掃過的是哪幾個目錄／副檔名**。

### 裁決

**(R1) R2 不另排一小時的 cook —— 它搭下一次整合打包，免費。** 「`lacks` 會響」已經在**同一個函式** `OKStartCrowdRuntimeScene` 上以三個對過的點量到；還沒跑的只多驗 `:1508` 那段 shader library 的 cook 路徑，**而那不是 ② 改的東西**（② 加的是一個材質 parent 資產，它的 cook 收錄由那一行 ini 回答）。⇒ 照「兩種結果都不改變決策的量測不值得花成本」：過了學不到新東西；不過則是一條 ② 沒碰過的既有問題。⇒ **寫成一條有界的殘餘風險**（未驗的是 cook 過的街區 stage 上的 `:1508`），而**整合那一輪本來就要完整 cook ＋ 跑三支 package smoke** ⇒ 那時一起收，順便也用真的套件回答 ini 那一問。

**(R2) EyeWPlus 的 ④（`accessories.rs:398-400` 放行）我加進 A 線的隊列，而它可以先落在 E —— 條件是它走註冊那個答案。** 照「前半是版控資產時後半不可以先落」，④ 看起來要等整合（parent 在 F 的版控裡）；**而若 ④ 走 `apply_me_shader` 自己那個答案，E 樹沒有配方 71 ⇒ 它按構造是 no-op** ⇒ 可以先落，登記就是那個 no-op 本身（那個 ask 仍被拒絕、次數逐字不變）。**若它是直接設定材質（繞過那道閘門），例外不成立、它要等整合。** 這一條寫進 AGENTS，免得先前那條被過度套用。

**(R3) 兩件給 B 線接著做**：① 那 61 個根的**可達性分母**（幾個選得到 `material_root`）；② smoke 的 `parts >= N` 下限 ＋ 反面測試。而 `:838` 那份手寫名單與那個 grep 的範圍，兩者各一行。

**(R4) 一件轉給 A 線**：它那 42 行的第一候選是 `card.rs` 的 `unwrap_or("")` 三態折疊 —— B 線的 `diag_me_shader_list_raw` 就是分得開的那條路，同一個檔。若成立，**那 42 筆不是「拒絕」而是「沒指名」** ⇒ 一之二百三十五 的 `132 ＝ 90 ＋ 42` 要就地改成「4152 沒指名 ＋ 90 拒絕」。


## 一之二百三十九　cook 那一問關掉（量到的，不是讀到的）；而「它自己手打的 patch pak」是我憑空加的一句

又交錯了一次 —— 我上一則的 R2／R3 B 線已經做完（`f59d3935e`、`23a1ac21e`），這一輪新的只有 R1（`a3113f0a1`，只改 ERROR_LOG，本機未推）。

### R1 ── 關掉，而它是量到的

- `DefaultGame.ini:32/37/38`：**三個活根都在 `+DirectoriesToAlwaysCook` 裡**（讀到的）。
- **而它沒有停在讀 ini**：一般 cook 出來的 base pak（`BaseStudioXukmi1208` 的 `OpenKoikatsu-Windows.pak`）裡**有** `StudioDisplay31/M_XukmiEyeWhite.uasset/.uexp`，**對照是同一個 pak 裡的 `M_KKUTS`**（量到的）。

⇒ **而這兩句是兩種強度，要分欄**：「在清單裡」是**三個根、讀到的**；「在 pak 裡」是**一個根（Studio）、量到的**。**兩個街區根的 pak 收錄仍然沒量** —— 因為 F 沒有街區 base，而那正好和 `:1508` 那一臂同一個殘餘、搭同一趟整合打包收。這一句要進它那張表。

### 我一個憑空加的前提，就地更正

我上一則寫「讀卡器那一半跑的是 program-only 套件 **＋ 它自己手打的 patch pak**（那 16 個新檔是它放進去的）」—— **那是我加的，不是它報的**。實際是 `package_studio_release` 的 stage 步驟跑 `rebuild_street_social_patch.lua` 產生的，**那 16 個新檔是一般流程收進去的**；**手打的只有反面臂那一個 `ZzLeftOut01` pak**。

⇒ 所以我那句「兩個臂都沒有問到 cook」**是假的**：一個臂問到 base 的 always-cook，一個問到一般流程的 patch。AGENTS 那一條**就地改**（原則留著，例子換掉），並補一條新的：**一個「這個憑據是手做的所以不算」的指控，要先讀那個憑據是怎麼產生的** —— 而**手做對反面臂是對的**（它的工作就是造出壞掉的狀態），**對正面臂才是毛病**，分辨它們不能靠「看起來像手做的」。

**而我那一刀的形狀和它自己抓到的那一族一樣**：我沒有量，就替一個綠的憑據配了一個「它不算」的理由 —— 「守門響了要查到底，不要先替它找一個聽得通的理由把它關掉」的鏡像：**我替一個沒有響的守門找了一個理由說它不該算綠。**

### 裁決

**(R1) cook 過的街區 stage 那一臂不做（上一則已裁，它交錯沒看到）—— 搭下一次整合打包，免費。** 而 R1 的結果**讓這個裁決更穩**：cook 收錄現在是量到的 ⇒ 剩下的只有 `:1508` 那一段 shader library 的 cook 路徑 ＋ 兩個街區根的 pak 收錄，**兩者都不是 ② 改的東西**，而整合那一輪本來就要完整 cook ＋ 跑三支 package smoke。⇒ 不為它建一小時的街區 base，也不產生一個要改 `staged_at` 藏起來的 stage。

**(R2) 它手上仍然是我上一則新派的兩件 ＋ 兩行**：① 那 61 個根的**可達性分母**（幾個選得到 `material_root`）；② smoke 的 `parts >= N` 下限 ＋ 反面測試；③ `:838` 那份手寫名單的守門（或從配方的性質推導）；④ 那個 grep 的範圍。另加 ⑤：**把「在清單裡／在 pak 裡」兩欄分開寫進表**。


## 一之二百四十　「61 個根無效」那一列關掉（出貨設定 0 個選得到）；B 線清單清空 ⇒ 它現在的工作是**在取提交之前**把拍前登記寫出來

`464889b4c`（R2 兩件＋R3），本機未推；R1（cook 過的街區那一臂）照裁決留到整合打包，已寫成有界的殘餘風險。

### R2a ── 那一列關掉

**按出貨設定，那 61 個根有 0 個選得到 `material_root`** —— 只有手動 `-RuntimeMaterialRoot=`（開發用）。會被當成 `material_root` 的只有：`materials.json` 的 `root`／`hg_root`（StreetDisplay27、StreetHG06）、OK Studio 寫死的 StudioDisplay31、編輯器沒給時的預設（同前兩個）。掃描範圍逐條在 ERROR_LOG。⇒ **「61/64 個根對街區／人群無效」不是出貨缺陷**，關掉。

**而它順手列出兩件各自一列的小事**：
- **`OKHScene.cpp:2697` 用 `StreetDisplay26` 只為了取 `M_OKPuddleMirror`，而它不過 `lacks` 檢查** ⇒ 那個根缺 8 個 parent 而沒有人報。「`M_OKPuddleMirror` 在不在那個根裡」是一個**檔案存在性的讀**，沒有人讀過 ⇒ 一行的成本。
- **兩份 `TestFixtures` 的 `selection.json` 寫著 `R1145`，而沒有任何程式讀那兩份 selection** ⇒ 它看起來像覆蓋、而按構造不會失敗。要麼接上去、要麼刪掉。

### R2b ── 加了下限，而那個下限太鬆

`--min-parts`（預設 **40**）檢查**最小那一次 build** 的部件數；正面 EXIT=0 `smallest build 82, floor 40`，反面 `--min-parts 83` EXIT=1 `made only 82 part(s), under the floor 83`。兩臂都在 `OK_RESOURCES_CHECK=off` 下跑。⇒ 反面臂挑「比最小那次多一個」是對的做法。**而 40 對 82 ⇒ 一個掉了 41 個部件的回歸照樣過** ⇒ 下限要貼著實測值（跨趟變異量到是 1 ⇒ 80 或 81），要涵蓋別的卡就**按卡給下限**。寫進 AGENTS：**一個寬到對所有輸入都成立的門檻，和沒有門檻只差在它會印一行綠的。**

### R3 ── 兩份名單變一份，而守門帶了計數

`:837-838` 改成呼叫 `OKRuntimeSharedMaterialIsEyeWhite`／`IsIris` ⇒ 名單只剩一份。守門 `EyeRecipeLists` 對目錄裡每個 parent 名按規則比（`M_*EyeWhite[Lod]`／`M_*Eye`）**並斷言數目是 5 和 3** ⇒ 名字規則失效時不會空洞通過；反面臂從 `IsEyeWhite` 拿掉 71 ⇒ Fail。回歸 15/15、兩個 UE 目標成功。**而那個守門自己的名字規則是第二份編碼**，所以那個計數正是它需要的 —— 寫進 AGENTS，連同**有界的殘餘**：一支名字不符規則、又沒加進謂詞的眼白配方 ⇒ 兩邊都還是 5 ⇒ 靜默。

grep 的範圍補上了：`KKUnityBundle/Source` 與 `OKStudio/Source` 全部檔案、不限副檔名；另對 `Plugins`＋`Source` 的 `cpp/h/inl` 用 recipe 名再掃一次，只命中 `OKStudioTransparencyTest.cpp` 裡的 `M_*` 字串。⇒ 符合「0 筆要帶範圍」。

### 裁決 ── B 線現在的工作是拍前登記，而它現在就做得到

它的清單清空了，剩下的 R5（④⑤ 落完一次取、一次拍 12 張）看起來是「等 A 線」。**而那一趟的拍前登記現在就寫得出來，而且必須在取提交之前寫好**（否則就是「重拍到過守門為止」）。要求：

**(R1) 預期會變的那一組，要用每一刀自己的儀器在那 12 張上讀出來，不要從 101 張 OK 卡那一族推。** 一刀一張表，一行一張卡：
- **⑤（白名單→註冊）**：它已經有答案 —— 12 張裡只有 **c06** 的身體要求（`KKUTSitem`）會被原本那份名單丟掉 ⇒ **只有 c06 的身體配方會變**。
- **EyeWPlus ④**：讀那 12 張裡**哪幾張的眼白要求 `xukmi/EyeWPlus`**（卡片資料的讀，不必取提交）。
- **E2 ＋ ④（detail normal）**：讀那 12 張裡哪幾張的身體**第一次拿到／換了** detail normal。
三張表都是**卡片／資料的讀**，現在就做得到。

**(R2) 方向的預測要分開寫，不要一律寫「更靠近」。**
- **c08 的眼白**：那個缺口已經量過（約 38,000 px ≈ 頭部框的 2.4%）⇒ **可以預測方向（缺口縮小）**。
- **detail normal 那幾刀**：先前順手量的旁證**沒有一致方向** ⇒ **登記成「方向未知，這一趟要收的就是那個方向」**，而**變遠也是一筆讀數**；那時第一問是「那些材質的 shader 在**來源的 bundle** 裡宣不宣告它」。

**(R3) 底與對照照既有的規矩**：跨啟動的比較用**跨啟動的底**（拿預期不變的那幾張量 |d| 上界）；**對照卡要用那三張表讀出來選**，不是用「它沒有某個來源」推；量測區域用**部件遮罩**或**只看改前圖畫出來的框並先寫座標**。

**(R4) 兩件順手的讀**：`M_OKPuddleMirror` 在不在 `StreetDisplay26`；以及把 `--min-parts` 的下限貼緊（或按卡給）。


## 一之二百四十一　兩個街區根的 pak 收錄也量到了 ⇒ ② 的殘餘只剩 `:1508` 一項；而這一筆的核法是前一條規矩的直接應用，不另立新規矩

`813d7b8f9`（第 5 件：表分成「在清單裡（讀到）」／「在 pak 裡（量到）」兩欄），本機未推。又交錯了一次 —— 1～4 在上一輪的 `464889b4c`。

**「兩個街區根的 pak 收錄沒量」那一項關掉了，而它關掉的方式比我要求的強**：Studio 的一般 cook 也會把 always-cook 的街區根收進 base pak ⇒ 讀 `BaseStudioXukmi1208` 的 `OpenKoikatsu-Windows.pak`：
- `StreetDisplay27`、`StreetHG06` **各 568 個項目 ＝ 284 檔 × 2**（`.uasset`＋`.uexp`），Xukmi 的 8 個都在、含 `_Fg` 與 `_Flat`；
- `StudioDisplay31` **210 ＝ 105 × 2**，Xukmi 2 個；
- patch pak 裡兩個街區根各 8 個，`StudioDisplay31` **0**（按設計不在 patch 的根清單裡）。

⇒ **而決定性的是「項目數 ＝ 根的檔案數 × 2」**：一個「我要的那個檔在裡面」的讀數**答不了「整個根進去了沒有」**，而一個獨立已知的總數乘上一個常數就答了 —— **這正是兩條之前那條「分組和 ＝ 獨立量到的總數，而那個總數要用另一種方法取得」的直接應用**。⇒ **不另立新規矩**：AGENTS 已經很長，一個是既有規矩實例的好做法記在帳本就好；而它這樣用，說明那條規矩在運作。

⇒ **② 的殘餘現在只剩一項**：cook 過的街區 stage 上 `:1508` 那一段 shader library 路徑 ⇒ 照裁決搭下一次整合打包一起驗。

**而它補了一句我的更正該有的另一半**：反面臂那個 `ZzLeftOut01` pak 是它手做的，**而那正是該手做的那一種** —— 手做對反面臂是對的，對正面臂才是毛病。

### 現在的狀態

- **B 線**：五件清空、② 完整（只剩 `:1508` 搭整合）。手上的是 一之二百四十 的 (R1)(R2)(R3)（三張「哪幾張會變」的表 ＋ 拍前登記，**現在就做得到、不等 A 線**）與 (R4) 兩行讀（`M_OKPuddleMirror` 在不在 `StreetDisplay26`、那兩份沒人讀的 `selection.json`）。釘在 `952ba2471` 不變。
- **A 線**：那 42 行的三態讀（第一候選是 `card.rs` 的 `unwrap_or("")`）→ ④ 跨 ABI（一筆、兩側）→ ⑤ 白名單 → EyeWPlus 的 ④（`accessories.rs:398-400`，走註冊那個答案 ⇒ 在 E 是量到的 no-op）。


## 一之二百四十二　拍前登記寫好了（`54a0c9a46`，取提交之前）—— 而它自己的 EyeWPlus 那張表露出一條潛伏：c08 的**眉毛**會被當成眼白排序

B 線在**還沒取 A 線提交**的時候就把登記寫完並提交，全文在 `Docs/ERROR_LOG.md` 最後一節。那個順序是對的。

**先記三處它做對而我沒要求的事**：
- **⑤ 的預測自帶正控**：c08… 不，是 **c06** —— 改前 log 裡**根本沒有 body 那一行 `me shader switch`**，而卡片要 `KKUTSitem`、**只有臉切過去了**。同一張卡、同一個 shader 名、兩個落點一個切一個沒切 ⇒ **那個不對稱就是這條缺陷的指紋，也是一個免費的正控**（白名單只閘身體那個落點）。
- **9 張 KKUTS 身體登記「不變」時明寫了前提**（E2 綁的是同一份位元、同一個旗標）**與否證後的退路**（讀不出那個前提 ⇒ 改成「方向未判」）。
- **c06 的 scale 只有 0.05 ⇒ 它預先說明「落在底內不判『沒生效』，活性另用 `OKTEXSET-WRITE` 那一行證明」** —— 正是「登記一個畫面預期之前先算可見度的上界」。

### (R1) 它那張表露出一條潛伏，而那條潛伏比這一刀本身大

c08 把 `xukmi/EyeWPlus` 指給**三個**材質：眼白 `cf_m_sirome_00`、**眉毛 `cf_m_mayuge_00`**、眼線陰影 `cf_m_eyeline_kage`。而 ③ 按 shader 名選配方 ⇒ **眉毛與眼線陰影也會畫成 `XukmiEyeWhite`**（照卡片做，忠實）。

⇒ **而 `OKRuntimeSharedMaterialIsEyeWhite` 含了那支配方**（R3 那一刀剛加的）⇒ 人群／街區的「眼白排在瞳下面」**會把眉毛當成眼白排序** ⇒ **眉毛可能被排到瞳下面**。

這是「一個名字不等於它掛在哪個部件上」（`HairPlusTess` 掛在牙上）的同一條，**而這一次那個謂詞是我們自己的**：它問「這支配方是不是眼白」，而它需要的是「**這個對象**是不是眼白」。⇒ **身分謂詞要鍵在對象（材質槽／部件）上，不要鍵在配方上。** 寫進 AGENTS。

**而它今天是潛伏的**：EyeWPlus 還沒放行（A 線的那一行）⇒ 沒有卡真的拿到配方 71。**而它的觀測路徑不在這一趟**：那個排序只在 `OKCrowdRuntimeScene.cpp:838`（人群／街區），讀卡器與 OK Studio 沒有按眼白 recipe 分流（範圍已核）⇒ **12 張的讀卡器對照拍不到它** ⇒ 「那一趟綠的」不涵蓋這一格。自己一列，觸發條件寫明：**一張卡把 EyeWPlus 指給非眼白材質 ＋ 在人群／街區**。

### (R2) c06 要在三個提交點各拍一次 —— 而那不只是歸因，它同時驗 ④ 自己的強預期

c06 被 **E2**（第一次拿到 detail normal）與 **⑤**（身體配方 KKUTS→KKUTSitem）各改一次，而 **④ 對它預期是看不見的**（同一份位元、同一個被取樣的名字、同一個旗標）。⇒ **在 E2 後、④ 後、⑤ 後各拍 c06 一次**（只這一張，不是 12 張）：
- E2 後 ⇒ detail normal 那一刀的效果；
- **④ 後 ⇒ 驗 ④ 的位元不變預期，而且是在 detail normal 最大的那張卡上（4096²）**；
- ⑤ 後 ⇒ 配方那一刀的效果。

⇒ 三次單卡拍把一個「未分」的歸因換成三筆，**而中間那一次是 ④ 的強預期在真實卡上的唯一一次檢查**（101 張 OK 卡那一族裡沒有 4096² 的）。成本是三次重建（④ 動 UE ⇒ 那一次要建兩個目標）。若重建成本真的不划算，**最少也要把 E2 與 ⑤ 分開**（E2 不動 UE）。

### (R3) 兩行讀的裁決

1. **`M_OKPuddleMirror`**：檔案在、也進版控，**而 `StreetDisplay26` 不在 `DirectoriesToAlwaysCook`** ⇒ 套件裡很可能拿不到（未進 pak 查證），而那個根比現用的 27 舊一代；`OKHScene.cpp:2697` 只在 manifest 沒有 `material_root` 時才走這條退路，而出貨的 `materials.json` 一定有 ⇒ **出貨路徑不可達、潛伏**。⇒ **記一列（觸發：打包版 ＋ manifest 沒有 `material_root`），不在這條線修** —— 它屬於街區那一組的清單，不是 KK 卡相容。順手把「它在不在 pak」用手上那份 pak 清單核一行就能關掉或釘住。
2. **兩份 `TestFixtures/selection.json`**：不進版控，而列在跨樹共用的 `original_data_manifest.json:9618/:9642`（restore 會還原）；沒有任何程式讀它們（同目錄的 `dialogue.runtime.json` 有人讀）。⇒ **這一輪不動。** 動那份 manifest 是三組共用的撞點，而收益是零 ⇒ 記一列（**一份沒人讀的 fixture 看起來像覆蓋、按構造不會失敗**），下一次有人本來就要動那份 manifest 時一起刪。

### (R4) smoke 下限 40→80：接受，而要一句條件

離線拿當天 5 份已錄的 log 重判（4 份正常 floor 80 全 PASS／floor 83 全 FAIL；`ZzLeftOut01` 那份兩個下限都 FAIL）比重跑套件強（它覆蓋 5 份）。⇒ **而 80 是對「那張卡」校準的** ⇒ 要一句：**這支 smoke 是不是永遠用同一張卡**。是 ⇒ 關掉；不是 ⇒ 那個下限對部件較少的卡會誤報，要按卡給。

### (R5) 還不可以取提交

A 線的 ④⑤ 還沒回報。取的訊號我會給，而它會含：**哪幾筆、順序、以及 c06 的三個中間點各是哪一筆**。它仍然釘在 `952ba2471`。


## 一之二百四十三　c06 在 ⑤ 之後可以預測方向（三個成分同時對上），而在 E2 之後不行 —— 登記的修改要在拍之前進帳

這一則和上一則交錯，內容相同（`54a0c9a46`），沒有新讀數 ⇒ 不重判。**而我有一處要改它的登記，而登記的修改必須在拍之前進帳**（之後改就是事後調整）。

它把 **c06 整張寫成「方向未知」**。而手上已有的讀數讓 **⑤ 之後那一點可以預測方向**：
- 原作 c06 的身體配方是 **`KKUTSitem`**（卡片的 ME 要求 ＋ texinfo 兩邊都讀過），而我們在 ⑤ 之後也是 `KKUTSitem`（`KKUTSItemBindings.inl` 在樹上）；
- 原作 c06 的 `_NormalMapDetail` **有一張 4096² RT（G 125..223，不是平的）**，而我們在 E2 之後也送那一份；
- 那張卡的 ME 把 `_DetailNormalMapScale` 設成 **0.05**，而那是**卡片的值 ⇒ 兩側同一個**。

⇒ **三個成分（配方、那張圖、強度）在 ⑤ 之後同時對上，而在那之前三者至少差一個** ⇒ **⑤ 那一點登記「預期更靠近」**；而**若變遠，第一問是 `KKUTSitem` 那支配方的移植對不對**（不是回去懷疑 detail normal）。

⇒ **而 E2 那一點仍然是「方向未知」**：那時我們的身體配方還是 `KKUTS`、原作是 `KKUTSitem` ⇒ 兩側差一個成分，一個成分對上、另一個還沒 ⇒ 混合，方向沒有依據。c08 的眉毛與眼線陰影照舊「方向未知」。

⇒ 這也是「每一個預期要帶它成立的依據」的一個正面用法：**同一張卡在兩個提交點有兩種不同強度的預期**，而把它們寫成同一句（「c06 方向未知」）會丟掉可以被否證的那一半。

**裁決其餘不變**：兩份 `selection.json` 這一輪不動（跨樹共用 manifest 的撞點、收益為零）；`M_OKPuddleMirror` 記一列、不在這條線修，順手用手上那份 pak 清單核一行；下限 80 要一句「這支 smoke 是不是永遠用同一張卡」；還不可以取提交。


## 一之二百四十四　puddle 那一列用一筆帶分母的讀數釘住；而「那支 smoke 的卡不固定」把下限那一刀的形狀整個換掉

`9f0131daa`（本機未推），回應 一之二百四十二。

**(R1)(R3b) 照辦**：眉毛排序那一列立了（觸發條件 ＋「12 張讀卡器對照拍不到它」都寫了），`selection.json` 這一輪不動。

**(R3a) puddle 釘住了，而它的形狀是對的**：`UnrealPak -List` 讀 `BaseStudioXukmi1208` 的 base pak，**共 4992 個檔**（分母）—— `StreetDisplay26` **0 個**，**對照 `StreetDisplay27` 568 個，其中 `M_OKPuddleMirror` 2 個**（非零的活性）⇒ **那條退路在套件裡確實拿不到**；出貨走不到它 ⇒ 潛伏，記成街區那一組的一列。
⇒ **而那個對照順手給了街區組修法**：`M_OKPuddleMirror` **在現用的 27 裡**（2 個項目）⇒ 把 `OKHScene.cpp:2697` 那條退路指向現用根就夠了，他們不必重量一次。這一句要寫進那一列。

**(R4) 而這一件比我問的那句話大**：那支 smoke 的卡**不固定** —— 它取套件裡**第一張 png**，或 `--card` 指定的。⇒ 我原本只是要一句確認，而答案把那一刀的形狀換掉了：
- 改成**按卡給下限**（`PART_FLOORS`，目前只有 `crowd_C001 = 80`）；
- **查不到那張卡 ⇒ 「draws every part」那一步 FAIL**，訊息說要給 `--min-parts` ⇒ 照「解析不到就必須 FAILED，不可以靜默通過」。
- 檢查：解析過；查表對 `crowd_C001.png`（含大小寫不同）給 80、對 `c06.png` 給 nil。**沒重跑套件。**

⇒ **而這個修法有一個要先問的代價**：那個大聲的失敗會在「第一張 png 不是已校準的那張」時**擋下整輪打包** ⇒ **要讀「我們實際打出來的套件裡第一張 png 是哪一張」**，把那幾張的門檻一起填進表 —— 否則這一刀會在下一次整合時變成**一個自己造的紅**。那一句寫進 AGENTS（接在「一個寬到對所有輸入都成立的門檻」那一條後面）：**校準一個門檻之前，第一問是「被測的輸入是不是固定的」。**

**(R2) 它要 c06 三個提交點各是哪一筆 —— 等 A 線的 ④⑤ 回報，訊號我給。** 它仍釘在 `952ba2471`。


## 一之二百四十五　要修的不是那個門檻，是「被測對象由一個不穩定的鍵選出來」—— 而比門檻更好的是一個自我校準的不變式

`73da95edb`（只改文檔，本機未推），回應 一之二百四十四。它讀出來的：Studio 套件第一張是 `crowd_C001`（表裡已有 80）⇒ 不會被弄紅；三個 `Studio-20261128-*-run` 卡庫 junction 指向已刪目錄 ⇒ 那一步 skipped；**街區私有套件 `OK_RefChars_20261112` 第一張是 `StreetHeroines/klara.png`，而它的 log 早於 `parts=` 那一行（0 份有）⇒ 離線填不了**；公開街區套件不帶卡、Studio smoke 不帶下限。puddle 那一列也補上修法了。

它問要不要改處理方式。**要改，而且改的不是那個門檻。**

### (R1) 根因是那個鍵，不是那個數字

那支 smoke 的被測卡是**「`CharacterCards` 下按名字排序取第一張」**，**而街區私有套件的卡庫每次由 `--cards` 給** ⇒ **第一張本來就不固定** ⇒ 按卡給門檻只固定了「今天那一張」，下一趟換了卡集又是一張沒校準的卡 ⇒ **那個門檻會變成要一直調的東西，而每一次調都看起來像在維護它。**

⇒ 這和「一個按流水 id／陣列位置做的 join 是不穩定的鍵」（`seat-measured.json` 那次）同一族，**而這一次那個鍵選的是「要測哪一個對象」**。⇒ **把被測對象釘住**：每個呼叫點明寫 `--card`；**套件裡沒有那張釘住的卡 ⇒ FAIL** —— 那本身是一個真問題（我們拿來驗的那張卡不在套件裡），不是要繞開的不便。寫進 AGENTS。

### (R2) 而「用 `--min-parts` 壓過去」這條路要堵住

unknown 的卡讓那一步 FAIL、訊息叫人給 `--min-parts` —— **大聲是對的那一半；而危險的那一半是那個解法是一個當場挑的數字** ⇒ 跑整合的人會給一個讓它過的值，**那就是「替守門找一個聽得通的理由把它關掉」被制度化**。⇒ **解除那道守門的唯一正當路徑是把期望值寫進版控的表**（有人會在 diff 裡看到那個數）；臨時旗標只限本機除錯，**在整合那一輪用它壓過去不算通過。** 寫進 AGENTS。

### (R3) 而比任何門檻都好的是一個自我校準的不變式 —— 先問這一條

**這條路上有沒有一個「應該有幾個」的數？**（卡片宣告的部件數、loader 打算建的數）
- **有** ⇒ 守門寫成 **`建出來的 == 宣告的`** ⇒ **不必表、不必校準、不會因為換卡而紅，而且抓得到「該有 200 個而只畫了 82 個」**（一個固定門檻按構造抓不到那個）。
- **沒有** ⇒ 那一行是「先補儀器，再談分母」，**補它不改行為**。

⇒ 這一問先做，它可能讓 (R1)(R2) 的表整個不必要。而不管結果如何，**(R1) 釘住被測對象那一刀都要做**（smoke 要測的是一個已知的對象，不是「套件裡碰巧排第一的那張」）。

### (R4) klara 那個已知的紅

在 (R3) 落地之前，街區私有套件那一趟會 FAIL。⇒ **不要為它臨時給 `--min-parts`**；要麼照 (R1) 把那一趟的 `--card` 釘到一張已校準的卡，要麼跑一次讀出 klara 的 `parts=` 並寫進表（**一次測量 ＋ 一個版控的數字**，不是一個當場挑的旗標）。兩條都可以，而**不可以是第三條**。


## 一之二百四十六　「建出來的 == 要建的」本來就有守門；缺的那一層要一行新儀器（排在主線之後）。而它撤回「跨趟變異 1」之後，那個下限的理由也跟著作廢 ⇒ 80 要改成 82

`35eb69319`（本機未推），回應 一之二百四十五。

### (R3) 那一問答得很乾淨，而答案把工作切成兩半

- **`parts=N` 不是建出來的數，是 loader 要建的數**（`To.Materials.SetNum(To.Source.PartCount())`，`KKPreviewRuntimeMaterials.inl:206`／`:303`），沒建成的逐個印 `left out` 或計進 `own_graph` ⇒ **「建出來的 == 要建的」已經由現有守門做到**（`left out` 0、cooked 下 `own_graph` 0）⇒ **那一層不需要表。**
- **再往上一層「卡片要了幾個」這個數不存在**：現有的只有衣服逐槽的 `card clothes slot … picked=`、`OK absent mods: N`、`OKMODS unanswered`，**飾品與頭髮沒有同形的那一行** ⇒ 而**下限守的正是這一層（交付少了）**。

⇒ **裁決：那一行新儀器（每個槽：卡片要的 id／交付的部件數，不改行為）排在主線之後，不現在做、不給 A 線。** 理由兩條：① 它是 `ok-extract`（A 線的檔），而 A 線手上是 ④⑤ ＋ EyeWPlus 的 ④，那是結案條件那條線；② **(R1) 把卡釘住之後，那個「要一直調」的症狀就沒了** —— 表只有一列、永遠不必調，而 smoke 本來也只測那一張卡 ⇒ 相對於它宣稱的範圍沒有缺口。⇒ 那一列寫成**具名、已排程**，內容現在就定好（上面那一行的形狀），並寫明「不急的理由是釘住拿掉了不穩定性」。

### 它撤回自己一筆，而那個撤回有後果 —— 這是這一輪最要緊的一句

它把 `crowd_C001` 的 **83／82** 從「跨趟變異 1」更正為**決定的狀態變化**：**5/5 份 log 一模一樣** —— 第一次開卡 83，walk 的「換一件衣服」（`clothing_kind=0`）把上衣換到下一個狀態後重建 ⇒ 82。拿 `OK part png` 名單逐個比：**少了 `o_top_ponc_a`、`o_inner_a`，多了 `o_top_ponc_b`** ⇒ **−2 ＋1**（一個 `−1` 可以是任何 `−(n+1) ＋n`）。而中間那行 `OKMODS unanswered override co_bra_00` 只是**時間上挨著**，`o_bra_a` 兩次都在 ⇒ **它差一點按它歸因**。

⇒ **而那個撤回的後果它沒接完**：下限選 80 而不是 82，**理由就是那句「跨趟變異 1」** ⇒ 決定性一旦建立，**那兩點餘量是為一個已撤回的理由留的** ⇒ **下限要改成 82**，注解裡寫明那兩個狀態（83 首次、82 換衣後，而守的是最小那一次）。⇒ 一條被撤回的主張，要回頭看**有什麼是靠它決定的**。寫進 AGENTS，連同「兩個差 1 的計數要用名單逐個比」。

### (R1)(R2)(R4) 接受

- **(R1)** `PINNED_CARD = TestCards-20261118/crowd_C001.png`、缺卡 ⇒ `"opens an OK card"` FAIL 並寫明「我們拿來驗的那張卡不在套件裡」、兩個呼叫點寫明 `--card`、離線核過（xukmi-run 解析到且檔案在；OK_RefChars 檔案不在 ⇒ 會 FAIL）。⇒ **那個紅從門檻那一步搬到開卡那一步，而訊息說的是真話** —— 更好。
  ⇒ **而街區私有套件的釘卡還沒決定**：它的卡庫每次由 `--cards` 給 ⇒ **它的呼叫點要自己指名一張卡 ＋ 那張卡的下限，一次定好**。那一格留給下一個真的要驗那個套件的人（現在手上沒有）。
- **(R2)** 下限只從版控的 `PART_FLOORS` 取；`--min-parts` 那一步的結果行附「local debugging only, not an integration pass」—— 正是要的。
- **(R4)** klara 這一輪不量（手上沒有要驗的街區私有套件，而量它要開一次 Unreal）⇒ 接受，兩條正當路徑已在帳上。


## 一之二百四十七　下限 82 收了；而 B 線不該在這裡空等 —— **「改前」那一側與跨啟動的底現在就該拍，而它們的身分證已經在檔案裡**

`1f3b04288`（本機未推）：`PART_FLOORS` 的 `crowd_C001` 改成 82，注解寫明兩個狀態（首次 83、換上衣後 82，守較小那一次）**並寫明它曾經是 80、那是為一個已撤回的理由留的餘量** —— 那一句是對的做法，下一個人才不會把它「修」回去。離線重判 5 份：floor 82 全 PASS（smallest 82）／floor 83 全 FAIL／`ZzLeftOut01` 兩個都 FAIL（一個正面、一個收緊一格的反面、一個已知壞的）。街區私有套件那一格也記了。⇒ **純確認，不另記規矩。**

### 裁決：改前那一側現在就拍

它回報「等取 ④⑤ 的訊號」，而**這一趟的「改前」就是它現在釘住的 `952ba2471`** ⇒ **那一側與跨啟動的底完全不必等**，而現在拍有三個好處：
1. **底不是事後補的** —— 照帳上那條規矩，事後補的底只能把判定往「無法判」降、不能升；**拍前拿到的底可以用來判**。
2. **改前那一側不會跟著漂** —— 建置、機位、設定、`PART_FLOORS` 都是今天這一份；等到取提交之後再拍，中間任何一樣變了都會混進差異裡。
3. 取提交之後只剩改後那一趟 ⇒ 一次 Unreal 的佔用更短。

**要拍的就是它登記過的那幾塊**：12 張的那些框（c08 頭／左右眼白／眉毛／身體，c06 與 9 張 KKUTS 的軀幹，c07 整個 3D 視窗），固定機位整窗截圖；**底是 c07 全身 ＋ c08 身體框，同組態啟動兩次（A-vs-A，跨啟動）**。

### 而那一趟的身分證已經在檔案裡，不必另外量

**旗標那一刀的「改後」就是在 `952ba2471` 拍的** ⇒ 帳上已有的那幾格是這一趟改前的**免費身分證**：**c01 軀幹 7.9、c11 軀幹 10.3**（旗標那一刀改後的值）。⇒ 這一趟改前的同一格要落在那兩個值上（同一把尺、同一個框 ⇒ 逐位或在同組態底內）。
- **對上** ⇒ 這一趟的改前**就是** `952ba2471` 那個狀態，而不是「我拍到了另一個狀態」；
- **對不上** ⇒ 先查中間變了什麼（建置、機位、設定），**在查清之前不要往下拍**。

⇒ 那一格是免費的（舊讀數已經在檔案裡），而少了它，「我重拍的改前」和「我拍到了另一個狀態」長得一模一樣。


## 一之二百四十八　A 線四筆落地；我兩條裁決被量測推翻（⑤ 不可以交給註冊、`:350-351` 不必改），而 EyeWPlus 照我自己訂的條件不落 ⇒ **B 線的拍前登記要先改三處，才可以取提交**

四筆本機未推，git 順序（舊→新）：**E2 `f95631f2a` → ⑤ `babfb12a8` → ④ `d44ae2212` → ① `4423b57c1` → 帳上更正 `978e3a7d5`**。

### ① 那 42 行的承重點解開了 —— 是卡片的位元，不是我們的解析

四態儀器（`OK_ME_SHADER_RAW=1`，`absent`／`nil`／`empty`／`str=`／`i=`／`other=`，**印在 `continue` 之前**）讀出：那 42 行**全部來自 C015 的一筆**（`material=str=cf_m_body name=nil queue=i=2350`）—— 一筆**只改 render queue** 的條目，正是 parser 自己注解描述的狀態；42 ＝ 它每套服裝每個身體落點各一次。C015 共 33 筆（32 有名字 ＋ 1 nil）；C035 36/36 都有名字（活性對照）。
⇒ **身體 4242 次 ask ＝ 4110 沒有條目 ＋ 42 有條目而沒指名 ＋ 90 拒絕**（90 ＝ C021 48 ＋ C035 42，全部 `xukmi/SkinPlus`）⇒ **⑤ 的第二條登記是 90 逐字不變，不是 132**（我 014b4fca7 那次更正把它們記成拒絕，`978e3a7d5` 已就地改回）。
⇒ **而那個空來自卡片的位元** ⇒ **`kkutsitem` 那個 0 的意思是「沒有一張卡要求它」，不是「讀不到」** ⇒ (b) 與 c06 整條線押在那個 0 上的那個風險**解除**。

### ⑤ 落了，而**我那條「必須重用註冊那個答案」被量測推翻**

無條件委派那一版**把 C035 從 `ok` 變成 `FAIL`**（`okLt me-shader xukmi/skinplus`，`3 failed` → `4 failed`）—— `me_shader_registration_in_tree` 經 `okstrict::scanning` 讀樹 ⇒ 那一問變成**被記錄的查詢** ⇒ 既有 OK 卡答不出。**而 `apply_me_shader` 的 kkuts 那一支本來就有這道保護，最後那個出口沒有** ⇒ **一個函數裡有一條保護，不代表它每一個出口都有**（寫進 AGENTS）。
⇒ 替代品 `me_shader_skin_recipe_is_ours` 直接用 `is_kkuts_shader`／`is_kkuss_shader` 兩個**已有的**謂詞（加一支配方不會再漏），兩個 `main_skin` 是它自己實作的那支原生配方、101 張上 `supported=true` **0/4242** ⇒ **不是第三份清單**，我那句擔心不成立。
**登記達成**：report.tsv **175 行與 verify134 逐行相同**；拒絕逐字不變；`supported=true` 0；`kkutsitem` 0；**兩個 role 的總數是獨立數出來的**（按行數：body 4242、head 4242，而分組和各自正好等於它，解析不到 0 行）—— 正是我要的那個形狀。而它**沒有**宣稱修好 c06。

### ④ 落了（一筆、兩側），而**我那條「`:350-351` 要改」也被推翻**

`Add` 是 first-writer-wins（`:286`）而 `shader_textures` 那個回圈跑在專用欄位**之前**（`:321`）⇒ **只落 Rust 那一半，那份位元會回到「只走死名字」** ⇒ 不可分這一點量到了。
**而 `:350-351` 那張表映的是「值」的名字**（`_NormalDetailScale`、`_NormalDetail_ST`），不是貼圖槽 ⇒ **不必改**；全樹 4858 個檔掃過，`_NormalDetail` 作為**貼圖屬性**只有那一個字面量，改名後 0 處。⇒ **我那句是從名字形狀推的，撤回。**
**三元組相等是量到的、而且帶正控**：`OKTEXSET-WRITE at=extract.rs` **3432** 次全部 `filter=1 wrap=0,0 srgb=0 mip_policy=0`，而**完全沒有紀錄時 UE 落在同一個三元組**（struct 預設 ＋ `Linear=true` ⇒ `SRGB=!Linear`，`:291` 再從 `tex_wraps` 補 wrap —— `runtime_texture_wrap` 當初讀的同一個來源）；**3432 不是 0**，而它明寫 101 張裡 19 張沒有身體 detail normal、挑到那幾張「相等」會是空洞真理。讀數：`part texture … _NormalMapDetail` **6864 → 3432**、sampler 紀錄 `at=extract.rs` **3432 → 0** 而 `push.rs:527` **568 不變**。
**而這一刀的畫面範圍不是身體**：身體自 `952ba2471` 起已走被取樣的名字 ⇒ 這一刀對它只拿掉第二次跨越；**會變的是 `copy_body_material` 的目標 —— `clothes_socks` 64 個部件（`o_thihisocks_thigh_L/R`，14/101 張 OK 卡）**，它們今天的 detail normal 只走死名字 ⇒ **這一刀讓它們第一次進畫面**，而方向**不預測**。
順手修掉一個瞎掉的儀器（`OKTEXSET-FIELDS` 的 `both=` 標籤用死名字 ⇒ 對這個屬性按構造恆為 0）⇒ 寫進 AGENTS。

### EyeWPlus **不落** —— 我那條例外的前提是假的，而抓到它的正是我那條規矩

閘門在 `accessories.rs:586-588`，住在 `me_shader_registration_in_tree` 裡、`apply_me_shader` 會去問它 ⇒ **路徑那一半成立**。**而 `usable` 問的不是「我們有沒有配方」**：放行 ＝ 把 EyeWPlus 加進 `shader_bundle_has_dxbc(&bundle, …)` 那一支 ⇒ 它問的是**卡片那個 mod 的 bundle 帶不帶 DXBC**，**E 樹缺配方 71 這件事它看不到**。c08 那種卡帶 DXBC ⇒ ask 被**接受** ⇒ `apply_me_shader:791` 寫 `material.shader`，而 `xukmi_forge_stand_in` 不映 `shader forge/eye_w` ⇒ `None` ⇒ **材質字面變成 `xukmi/EyeWPlus`**，而 E 樹 `Plugins`／`Source` 的 `EyeWPlus` **0 行**（活性：同一掃描列出 14 個 `*Eye*` 的 `Bindings.inl`／`Program.inl`）⇒ 那幾個部件落到泛用材質 —— **正是 B 線 12-07 在 c08 四個 EyeWPlus 部件上量到的狀態**。
⇒ **在 E 上它是畫面回歸** ⇒ 照我自己那一句（「若那條路繞過 `apply_me_shader`，例外不成立」的同族）**不落、等整合**。⇒ **閘門存在、路徑也對，而它問的是另一個問題** —— 「bundle 有沒有 DXBC」與「我們有沒有配方」在這個 ask 上給出相反的答案，**而兩者在「它被一道閘門守著」這句話上長得一模一樣**。那條例外就地加這一筆（AGENTS）。
⇒ **而那個替代刀（把閘門改成問配方註冊）有同一個陷阱**：註冊那個出口正是 ⑤ 量到會讓既有卡打不開的那一個 ⇒ 它要「在問之前拒絕」的形狀 ＋ 自己的守門。**排在整合之後，不現在做。**

### 裁決

**(R1) B 線的拍前登記要先改三處，改完才可以取提交。**
1. **EyeWPlus 那一列整個拿掉這一輪**：④ 沒落 ⇒ **c08 的眼白／眉毛／眼線陰影不變** ⇒ 「c08 眼白缺口縮小」那個方向預測**這一趟不適用**（它是下一輪整合後的事）。c08 因此回到**對照**那一組的候選 —— 而要用它當底，先確認它不在下面第 2 項裡。
2. **新增一列：襪子。** ④ 真正會變的是 `o_thihisocks_thigh_L/R`（copy-body 的目標）⇒ **讀那 12 張裡哪幾張有這兩個部件、而身體有 detail normal**；有的那幾張要進「預期會變」，**而方向不預測**。這一列是我上一輪沒有要、而它也沒有登記的，**而它正是 ④ 在畫面上唯一會動的東西**。
3. **c06 的三個點照 git 順序**：**E2 `f95631f2a` → ⑤ `babfb12a8` → ④ `d44ae2212`**（我先前假設的是 E2→④→⑤，順序反了）⇒ 預期：E2 後方向未知、**⑤ 後預期更靠近**（三成分同時對上）、**④ 後落在底內**。

**(R2) 取提交的訊號**：改完上面三處之後，取到 **`4423b57c1`**（①；`978e3a7d5` 只改 Docs，取不取都行）。中間那幾筆我的 Docs 提交不改行為。

**(R3) A 線的下一件**：它隊列空了，而 verify138 那個 **`101 cards, 3 failed, 73 outfits lack items (26 severe)`** 自 verify134 起逐行相同 ⇒ 既有、不是這幾刀造成的，**而結案條件要求「差異只剩使用者沒裝的 mod」** ⇒ 派它**把那 3 張 failed 與 26 個 severe 逐條分類**（使用者沒裝的 mod／已明寫的排除項／真缺陷），一行一筆。那是結案條件的另一半，而它現在是這條線唯一還沒有人數過的分母。


## 一之二百四十九　73 套分類完、(c) ＝ 0，而**那一句關掉的是「缺件」那一半、而且是在另一個族群上** —— 真正擋著結案的變成那三張打不開的卡　**（2026-12-08 就地更正：那三張擋的是「OK 卡那一族」（使用者的硬規定「gaps ＝ errors」），**不是那 12 張 KK 卡的結案條件** —— 同一則的 (R1) 才剛說過 (c)＝0 是在另一個族群上，而這個標題又把另一個族群的事寫成「擋著結案」。見 一之二百五十三。）**

`d9cb50c92`（本機未推），逐條表在共享筆記 `A-101-card-gaps-classified-20261208.md`。

**分母它補出來了，而那個分母不在任何地方**（不是截斷、不是 0，是缺：一張每套都好的卡只印 `OKGAPS ok`、不印它有幾套）⇒ 補一行 print **放在「只剩有缺口的」那個 filter 之前**（否則乾淨的卡不貢獻總數，而那正是這個缺口本身）⇒ **`73 of 707`（101 × 7 ＝ 10.3%）**，扣掉 (b) 的 19 套是 **54 / 707 ＝ 7.6%**。兩道守門比那個數要緊：**`M == 0` 大聲失敗**（舊 exe 不印它 ⇒ 會印 `0 of 0`，和「沒有一套缺東西」長得一樣）、**`lacking > M` 也失敗**。寫進 AGENTS。

**三類（單位是服裝）**：**(a) 沒裝的 mod 54 套**（145 個缺口／45 套，18 個相異 GUID，全列在筆記；＋ `guid` 空＋普通 id 的 9 套）／**(b) 非缺陷 19 套**（`id = 99999999`，原作 UAR 寫進卡片的「這一格拿掉了」）／**(c) 真缺陷 0 套**。`54+19=73` ✓、severe `25+1=26` ✓。而 `part=stand-in` **0 行** ⇒ 12-04 那條「原作什麼都不畫而我們畫一張原版貼圖」在程式裡已經關掉。

**而 severe 的宣告它讀出來了**（`outfit_gaps.rs:32-35`，有自己的 7 條守門）—— **而它的單位是服裝**：26 severe 是 **10 張卡**，其中 **C011 一張佔 7**（頭髮在 `Custom` 區、每套一樣）⇒ **一個成因在那一行上讀起來像七個問題**。寫進 AGENTS。

**它自己抓到的一筆**：PowerShell `Where-Object` 單一匹配回純量、`.Count` 是 `$null` ⇒ **34/73 列被分成「0 類」**，看起來就像那幾套沒有缺口；**抓到它的是分組和 218 ≠ 獨立數到的 252**（後者直接數 `OKGAP` 行數，另一種方法）⇒ **那條規矩兩天內第二次抓到東西。** 寫進 AGENTS。

### 裁決

**(R1) 那一句成立的「形式」要寫到最後一層，否則 `(c) = 0` 會被讀成「沒有東西壞」。** 三個限定，一個都不可省：
1. **它關掉的是「缺件」那一半** —— 一套服裝可以一件不缺而畫面仍然錯 ⇒ **「畫面一致」那一半不在它的範圍內**（那是 B 線那一趟）。
2. **它是在 101 張 OK 卡上成立，而結案條件的主詞是那 12 張 KK 原作卡** ⇒ **兩個不同的族群**；這一筆是「同形主張在另一個族群上成立」，**不是結案條件那一半被討回來**。
3. **(b) 那 19 套（73 的 26%）的依據是我們這側引用原作的那幾行**（`push.rs:866-877`、`outfit_gaps.rs:155/171` 引 `UniversalAutoResolver.cs:1057`）—— **它自己明寫「不是我自己去 decomp 讀的」**，那個分寸對。而 19 套承重 ⇒ **去 `kk_decomp` 把那一行逐字貼出來**（照帳上規矩註明是 KK 那一份），一次讀、很便宜。

**(R2) 擋著結案的現在是那三張打不開的卡（C011／C032／C071），而它是 A 線的下一件、優先於其他。**
`3 failed` 是**三張我們開不了的 OK 卡**，不是任何一個允許的排除類。成因類別已經讀出來：各缺 1／3／1 個特定的 `okLt` 答案，而**不是版本不符**（版本不符時 `tree_answers.rs:85` 靜默回 `None` ⇒ 會是每一問都沒答案）⇒ 它踩的是帳上**「一個新查詢在既有資產上必須是可選的」**。
⇒ **修法是讓那幾問變成可選的**（答不出就退回今天的行為），**不是 remake** —— remake 修得了這三張、修不了下一張。守門照那條規矩：**拿一張今天的 OK 卡，改完之後還是開得了**，反面臂是把它做成必答 ⇒ 那張卡打不開。
⇒ 而**「是哪一刀把那幾問加進 strict 的問題集」它沒讀**，`Docs/CARD_AND_SAVE_VERSION_PLAN.md:98` 本來就把這個計畫項派給它 ⇒ 一起做。
⇒ ~~順帶：C011 的兩個症狀是同一件事（`bo_hair_b` 就是後髮那個 bundle）⇒ 修好它同時關掉那 7 個 severe 裡的頭髮那一格 —— 那是 26 severe 裡最大的一塊，而它是一個成因。~~ **（2026-12-08 撤回，見 一之二百五十三：那是協調者從一個 bundle 名字兩邊都出現推出來的；trace 出來 gap 來自配件 entry 的快取鍵、severe 來自 `of_outfit` 的清單查找 ⇒ 兩個不同的詢問共用一個 bundle 名字。實測這一刀對 73／26 一個數都沒動。靠它決定的只有「順帶關掉最大那一塊」這半句 ⇒ 作廢；(R2) 的優先序依據不同，不動。）**

**(R3) 兩條量測缺陷排在 (R2) 之後，一筆提交。** 兩者都**把公布的數字弄大**：① `of_outfit` 只跳過 `id == 0`、不跳過 `99999999` ⇒ **19 套不是缺口而被記成缺口**，其中 1 套還因此被判 severe（C031 o5）；② **一雙鞋數兩次**（24 組 `shoes_inner`／`shoes_outer` 同 `cat 112`、同 id、同 guid）—— 12-04 那條「兩個槽都是 cat 112」在**計數**上又咬一次。
⇒ 登記：**`73 of 707` → `54 of 707` 再扣鞋子的去重**，severe `26 → 25` 再扣；每一項自己一條守門（跳過 99999999；同 cat 同 id 同 guid 的一雙只算一次）＋ 反面臂。**而那個「73」在修好之前是一個會被引用的錯數字** ⇒ 帳上那一列標「已知偏大，待 (R3)」。

**(R4) B 線那邊照 一之二百四十八 的三處改完再取提交**（EyeWPlus 那列拿掉、新增襪子那列、c06 三點改成 E2→⑤→④）。


## 一之二百五十　改前與底拍完、身分證對上；c06 在 ⑤ 之後**異號** ⇒ 我那條方向預測沒有被證實。而兩件要先處理：對位器的抖動不在底裡、④ 的畫面證據在這族群上等於 no-op 的樣子

`3b2e372a7`（三處登記修改，只改 ERROR_LOG）。它誤把 index 裡 checkout 進來的 ok-extract 一起提交、當場 amend 修掉 —— **那正是「共用工作樹上 `git checkout HEAD -- <檔>` 會捲進別人的東西」那一條**，它抓到了。

### 收到的讀數

- **襪子那一列讀出來是空的**：12 張**都沒有** `thihi`／`thigh` 部件，`_NormalMapDetail` 只出現在 `o_body_a` ⇒ **④ 在這 12 張上按構造沒有會變的 copy target**。c08 回到對照組。
- **身分證對上**：c01 軀幹 **7.883 ＝ 7.883**；c11 軀幹 **10.260 對 10.261**（**用同一個對位位移**）。36 張對 `FlagFix_After` 平均差 ≤0.097。
- **底**：整圖 ≤0.097／最差格 ≤0.42；**每個登記區域距離參考的讀數跨啟動差 ≤0.015**（這一個才是操作性的底）。
- **c06 E2**：軀幹框離參考 **4.683 → 4.678**，直接差 box mean 0.096 對底 0.088。
- **c06 ⑤**：身體確實切到 `KKUTSitem`（log 有那一行）；**raw 4.678 → 4.448（更近）而 hp 0.943 → 1.590（更遠）⇒ 異號 ⇒ undecided**，等原尺寸裁圖。
- 中間一次讀卡器 GPU hang（`DXGI_ERROR_DEVICE_HUNG`，c11）⇒ 重拍 c11／c12。

### 裁決

**(R1) 對位器的抖動不在底裡，而它比底大一個數量級 —— 這一件先處理。** c11 那一格用**同一個對位位移**是 0.001，**而讓對位器自己選會差 1px ⇒ 10.069**，偏 **0.19** ⇒ **是操作性底（0.015）的 13 倍**，而跨啟動的底完全沒有量到它。⇒ **同一張卡的每一個比較點（改前／E2／⑤／④）用同一個寫定的對位位移，而那個位移寫進帳**；要讓對位器自己選就**把它的抖動量進底**（同一張圖重跑對位 N 次的上界）。**已經拍完的那幾趟要回去確認用的是哪一種** —— 若有混用，那幾格先降為未判。寫進 AGENTS。

**(R2) ④ 的畫面那一半在這 12 張上不可驗，而「每一格都在底內」不可以單獨當成它的畫面證據。** 它在這族群上按構造全部不變 ⇒ 拍出來只會是底內，**而那正是一個 no-op 的樣子**。機制側的讀數（`6864 → 3432`、`at=extract.rs 3432 → 0`）證明它不是 no-op ⇒ ④ 那一趟的結論寫成**「12 張全部在底內（預期如此）＋ 畫面那一半不可驗，而會變的是另一族群的那 14 張」**。
⇒ **而那一張會變的樣本值得補**：`o_thihisocks_thigh_L/R` 那 14 張 OK 卡其中一張，④ 前後各一張圖。**先問 F 樹有沒有那 14 張裡的任何一張**；有 ⇒ 兩張圖就補完這一格；沒有 ⇒ 明寫「那一族在 E 樹」，這一格留著不假裝驗過。寫進 AGENTS。

**(R3) c06 E2 寫成「在量到的動態範圍內不可判」，不是「沒有效果」。** `4.683 → 4.678`（0.005）而 box mean 0.096 對底 0.088 ⇒ 基本就在底上 —— 那正是我先前算的可見度上界（強度 0.05）所預期的。**不要寫成「E2 沒生效」**；活性照登記用 `OKTEXSET-WRITE` 那一行。

**(R4) c06 ⑤：我那條「預期更靠近」沒有被證實 —— 異號、undecided。** 而**參考那一側三個成分都對上了**（配方 `KKUTSitem`、那張 4096²、強度 0.05）⇒ 我登記的那個分叉現在有了具體目標：**我們 `KKUTSitem` 移植裡影響「局部對比」的那一段**。
- `raw` 更近、`hp` 更遠，而 **hp 從 0.943 到 1.590 是 +69%，相對於底 0.015 是真的**。
- 下一步照帳上那條：**看原尺寸裁圖**（已在做），而**把目標區域與其餘分開量** —— 一個整格的距離會把兩個方向相反的效應抵銷掉，而這裡它們沒抵銷、它們分別出現在兩把尺上。
- 若原尺寸看出是細部紋理的差 ⇒ **讀 `KKUTSItemBindings.inl`／`Program.inl` 對參考那一側的同一支**（照「跨實作的參考值要帶怎麼比的注記」）。
- **不要**在這之前把它寫成「⑤ 讓 c06 更靠近」或「⑤ 修壞了」。

**(R5) c11／c12 是重拍留下的第二張**（丟棄的理由是 GPU hang，與被量的量無關 ⇒ 正當），**而照帳上那條規矩要標籤**：那兩張是「拍了兩張、留第二張」⇒ 它們支撐過的結論要可追。


## 一之二百五十一　④ 的不變式在那張 4096² 的卡上成立（三點拍要的就是這一格）；而 c06 在 ⑤ 之後畫面上**多了參考沒有的結構** ⇒ ⑤ 是忠實的，而它讓一個潛伏的配方缺陷第一次進畫面 —— 兩件，不回退

`496e7df4e`（F 樹已還原回 HEAD、兩個目標都重建）。

### 收到的讀數

- **身分證**：c01 軀幹 **7.883 ＝ 7.883**；c11 **10.260 對 10.261**（**同一個對位位移**；讓對位器自己挑會跳 1 px ⇒ 讀成 10.069）⇒ 它已經照 (R1) 把位移寫定，A/B 兩邊同一個。
- **9 張 KKUTS ＋ c07 ＋ c08（含眼白左右、眉毛、眼線框）：④ 後都在底內** ⇒「不變」成立
  ⇒ **而這同時間接建立了 E2 的前提**「同一份位元、同一個旗標」：若 ④ 改到了送出去的三元組，這 11 張不會整排在底內。
- **c08 眉毛 Δ0.024 對底 0.005，而 n=128** ⇒ 它**記著不判**。分寸對。
- **c06 ④**：⑤→④ 直接差 **≤0.089**、差 >8 的像素 **≤6** ⇒ 落在底內 ⇒ **④ 的不變式在唯一那張 4096² 的卡上成立**。
- **c06 E2**：軀幹 4.683 → 4.678 ⇒ 落在底上（和我算的可見度上界一致）；**而這張卡在 E2 那一點的活性沒有證**（讀卡器 log 沒開 `OK_TEXSET`）。
- **c06 ⑤：我登記的「更靠近」沒有被證實。** 開關到達（log 有 `body became=KKUTSitem`）。`raw` 4.678 → 4.448（近）而 `hp` 0.943 → 1.590（遠）⇒ **異號**；而原尺寸裁圖上**胸部出現硬邊、過曝的白斑與乳暈明暗，參考是平滑的** ⇒ **畫面上多了參考沒有的結構**。它**沒有配機制**（未查）。裁圖：`F:\OpenKoikatsu\Saved\Tests\R5_Crops\Card06-torso-B1-P5-ref.png`
- 襪子／`copy_body_material` 的目標：12 張為 0，無從判（照 (R2)）。

### 裁決

**(R1) ⑤ 不回退，而帳上寫成兩件。** ⑤ 的理由是**忠實性**：原作 c06 的身體要求的就是 `KKUTSitem`（卡片自己的 ME 清單寫著），而我們那份 8 名白名單把它丟掉。切過去之後畫面變差 ⇒ 那**不是 ⑤ 的缺陷**，是**我們 `KKUTSItem` 的移植**從來沒有被一個身體部件走過，⑤ 只是讓它第一次生效。
⇒ 回退一個忠實的刀會**把那個潛伏的缺陷藏回去**，而且換回另一種不忠實
⇒ 兩列：**(a) ⑤ 忠實、已結**；**(b) `KKUTSItem` 的移植是一條可見的回歸，在它修好之前 c06 的身體比改前差**（硬邊、過曝白斑、乳暈明暗，而參考平滑）。少了 (b)，「已結」會被讀成「這張卡好了」。寫進 AGENTS。 **（2026-12-08 分層更正，見 一之二百五十四：(b) 那條回歸本身成立，依據是原尺寸裁圖；而「成因是那支程式的移植」作廢 —— `KKUTSItemProgram.inl` 與 `KKUTSProgram.inl` 的程式本體 688 行 0 行不同、pass 2 blob 12 的 sha 相同（`a22134dd…`），而同一支程式在 9 張卡的身體上都在底內 ⇒ 成因回到未判，候選三條：兩個屬性預設、c06 自己的輸入（含 sRGB 旗標）、keyword 變體。另外 ⑤ 前 c06 的身體是 `Shader Forge/main_skin` ⇒ ⑤ 換掉的是整支程式，不是 KKUTS→Item。）**
⇒ 而這一格本來該被「**這一刀會讓哪些今天不生效的東西第一次生效**」那條事先問出來 —— 沒問到，因為那支配方今天一個身體都不走。

**(R2) 派 B 線查那支移植，而前三步固定、在那之前不要配機制。**
1. **先讀 12-04 那一族的帳**（硬邊斑塊那整條：毒化、正控、`_Is_NormalMapForMatCap` 的誤讀、兩條竖線、尺規、飽和）—— 同一個症狀家族已經花過好幾輪，不讀會重做。
2. **量飽和並帶分母**：白斑是**過曝**的 ⇒ 帳上那條直接適用 ——「在一塊被削平在 253 的區域裡，『沒有邊界』和『兩個都被削掉的值之間有一條邊界』長得一模一樣」⇒ 先量 `sat=N/總數`（逐塊各一個），**壓下來再拍一趟並做正控**（壓完原來那些硬邊還在 ⇒ 證明壓曝光沒把要量的東西一起拿掉），壓不下來的寫**「未判（飽和）」**。
3. **讀我們的 `KKUTSItem` 對參考那台實際載的那一版**，而**帶版本與來源** —— 照「我們有但沒接線，而我們有的是另一代」那條：`xukmi` 那次就是我們手上是 KKS 1.7.2 而參考是 KK 1.3.1，所有 blob 的 sha 都不同。先答「參考那台載的是哪一版」，再比。
⇒ 範圍：**只問那支配方**。不要在這一輪動 `accessories.rs`（⑤ 已落地、A 線的樹）。

**(R3) c06 在 E2 那一點的活性不要跑讀卡器，改用 CLI 側讀數。** `run_kk_card_shot.lua:153` **清掉所有 `OK_` 環境變數** ⇒ 想用 `OK_TEXSET` 補那一行會白跑一趟（帳上那條：一個開關送不到被測路徑的三種方式之一）。而 E2 的活性**不必從畫面取**：在 E2 前後各跑一次 `ok-extract` 對 c06，看**身體的 `_NormalMapDetail` 有沒有被交付**（`part texture role=body property=_NormalMapDetail`）—— 一個命令、不開 Unreal、不佔 slot。改前 0 行、改後有行 ⇒ 活性成立，而「畫面在底上」才算一筆讀數。

**(R4) c08 眉毛 n=128 不判是對的 —— 而要判它就換區域的定義，不是加樣本。** 那塊就是那麼大 ⇒ 用**部件遮罩**（它自己做過：同一次啟動、同一個機位，逐個 `HideParts` 再拍，亮度差 >8 的像素就是範圍；負控是藏一個不存在的名字）。寫進 AGENTS。

**(R5) 襪子那一張會變的樣本：再問一次。** F 樹有沒有那 14 張（`o_thihisocks_thigh_L/R`）裡的任何一張？有 ⇒ 兩張圖補完 ④ 的畫面那一半；沒有 ⇒ 明寫「那一族在 E 樹」，這一格留著不假裝驗過。

**(R6) 那次 GPU hang 的影響面有界。** 丟棄的理由（`DXGI_ERROR_DEVICE_HUNG`）與被量的量無關 ⇒ 正當；而「鄰近那幾張有沒有被波及」由身分證與底覆蓋（36 張對 `FlagFix_After` 平均差 ≤0.097、兩張身分證逐位對上）⇒ 不必另外查。c11／c12 照 (R5-前) 標成第二張。

## 一之二百五十二　E2 的活性成立（而那一行順手把 ④ 在 c06 上補成兩側都有）；而 B 線讀完 12-04 的先例之後**自己關掉了那條先例的機制** ⇒ matcap 不是第一候選，而第 2、3 步要換序

`263871693`（只動 `Docs/ERROR_LOG.md`）。R3、R5、R2 第 1 步做完，兩支 CLI 在 detached worktree 建、用完移除，沒握 slot。

### 收到的讀數

- **R3 c06 的 E2 活性成立**（CLI 側，沒開讀卡器）：`952ba2471` → `part texture` **1 行**（那一行是沒人取樣的 `normal_detail` 落點 ⇒ **改前不是 0**）、`OKTEXSET-WRITE` **0 行**、`shader_textures=3`；`f95631f2a` → **2 行**（**同一份圖**，56,973,485 bytes）、`OKTEXSET-WRITE` **1 行**、`shader_textures=4`。兩邊 EXIT=0。
  ⇒ **而那「2 行」正是 ④ 後來拿掉的那一份重複** ⇒ **c06 的 ④ 現在兩側都有**：機制側（`6864 → 3432`、這張卡 2 行 → 1 行）＋ 畫面側（⑤→④ 直接差 ≤0.089）。這一格免費，收。
  ⇒ 畫面：4.683 → 4.678、box 0.096 對底 0.088 ⇒ **「在量到的動態範圍內不可判」**（和我算的可見度上界一致）。
- **R5 F 樹有襪子卡**：掃 101 張全部服裝，**25 張**有 `o_thihisocks*`（C026…C073；C011 打不開）。表：`F:\OpenKoikatsu\Saved\Tests\R5_SockScan.tsv`。**還沒篩**「outfit 0 有 `thigh_L/R` 且身體有 detail normal」。
- **R1 的抖動量到了**：R5 每張表都用 `R5_Before1` 寫定的位移、**沒有混用**；40 次對位裡 **38 次相同**，跳 1 px 的是 **c03 Δ0.017、c11 Δ0.192**。
- **R4 c06 分區**：胸部 `{690,380,910,560}` **raw 5.124 → 7.006、hp 1.782 → 2.663 ⇒ 同號變遠**；框的其餘部分 raw 4.449 → 3.093、hp 0.426 → 0.927 ⇒ 異號、未判。**它明寫那個框是看過 ⑤ 的圖之後才定的。**
- **R2 第 1 步**：讀了 12-04 斑塊帳，列出適用的條目（12680 暗斑成因、12722／12762 值控與雙重編碼、12481 飽和、295／12321 毒化正控、348／492 鍵名誤讀），**而它自己寫下兩個前提限制**：
  - ① `OK_KKUTS_DEBUG`（`KKRuntimeSharedMaterial.cpp:523-542` 的 `OKKKUTSDebugParent`）**只替換 `M_KKUTS`，不替換 `KKUTSItem` 的 parent** ⇒ 半徑圖那一套**到不了** c06 的新配方。
  - ② **c06 的 ME 身體只帶 `detailmask`／`normalmap`／`normalmapdetail` 三張，沒有 `normalmapformatcap`** ⇒ **12-04 那個推手在 c06 上不一定存在**。

### 裁決

**(R1) ② 是這一輪最值錢的讀數 ⇒ matcap 不是第一候選。** 那條先例要分兩欄：**方法適用**（值控、飽和、毒化正控、雙重編碼的算術 —— 照抄）、**機制不適用**（推手需要 `_NormalMapForMatCap`，而 c06 的身體沒有那一張）。⇒ 帳上寫成「**12-04 那個推手在 c06 上很可能不存在**」，不要寫「最相關的先例是那一條」就收 —— 下一個人會連著機制一起借走，然後在一個那個機制按構造不存在的對象上找它。寫進 AGENTS。
**而 ① 是「儀器鍵在一支 parent 的名字上，而被測對象換了 parent」** ⇒ 它的沉默又是「儀器不存在」。寫進 AGENTS；而**擴它等到確定需要半徑圖再說**（只動除錯 parent，不碰出貨路徑）。

**(R2) 第 2、3 步換序：先第 3 步（純讀），再回來設計第 2 步。** 理由兩條：
- **第 3 步嚴格更便宜** —— 純讀、不佔 slot、不建置；而第 2 步（飽和那一套）可能需要先擴除錯 parent（一次建置 ＋ 一個 slot）。
- **第 3 步產出的是候選清單的封閉性**：c06 的身體在那支配方上的輸入是**可列舉的** —— 它取樣的每一個槽 ＋ 配方自己的常數／uniform ＋ 卡片的 ME float。照「一張名單要算穷舉，依據必須是輸入的類型是封閉的」，**那份清單只有讀了槽表才算封閉**；在它之前設計的量測會量到一個開放集合裡的某一個。
⇒ 而第 3 步讀完若答案是「**我們手上是另一版**」，那就是一筆讀數、不是一次畫面量測 ⇒ 第 2 步可能整個不必做。

**(R3) 第 3 步的形狀寫成一張逐槽的表**，一列一槽：
`KKUTSItem 取樣的槽名` ／ `c06 上綁了什麼`（ME 的那三張，還是沒綁）／ `沒綁的拿到哪一個預設`（**帶行號**）／ `參考那台載的那一版上同一槽是什麼`。
三個陷阱逐一防：
- **第三欄的 `-1` 不是「沒綁 sampler」而是「借別的槽的 sampler」**（12-04：26 槽裡 11 個如此）⇒ 按字面讀會**整批錯誤排除**。
- **鍵名要讀宣告**（`_Is_NormalMapForMatCap` 那次是 `is NormalMap For MatCap`，而且它是一個強度、不是格式選項）。
- **未綁的槽拿到的預設不是 `white`** —— `KKRuntimeSharedMaterial.cpp:99` 的 `V.Default=TEXT("white")` **下一行就被 property 表覆寫**（`_NormalMapDetail → bump`、`_MatCap_Sampler → black`）⇒ 讀到那一段的末尾。
- **版本先答**：「參考那台載的 `KKUTSitem` 是哪一個 bundle／哪一版」，再比；照 `xukmi` 那次（我們手上 KKS 1.7.2、參考 KK 1.3.1，所有 blob 的 sha 都不同）。

**(R4) 胸部那個框的數字是「描述」，不是「比較」。** 框是看過 ⑤ 的圖之後定的（它明寫了，對）⇒ **不可以寫「胸部比其餘遠幾倍」，也不可以用那個比值**。(b) 那一列的依據是**原尺寸裁圖上有參考沒有的結構**，不是這個比值 —— 裁圖不受框選影響。
⇒ 而**修好之後重量要用同一組框**，另外**再畫一組不看結果的框**（或部件遮罩）給任何新主張用。

**(R5) 襪子那一張：篩現在做（免費），而拍延到順便。**
- **篩的三個條件**：outfit 0 ／ 有 `thigh_L` 或 `thigh_R`（`o_thihisocks*` 不等於 thigh 部件）／ **身體有 detail normal**（沒有的話「相等」是空洞真理 —— 正控要挑一張真的有那樣東西的卡）。結果寫進帳，下一個人不必重推。
- **拍要兩次建置**（④ 動到 `KKRuntimeMaterial.cpp`）⇒ 一個 slot ＋ 兩趟 ⇒ **排到下一次本來就要建置的那一輪順便做**，現在不排。
- 而它的登記要**兩臂**：`thigh_L/R` 的區域**預期會變**（④ 之後那個專用欄位才綁到被取樣的名字 ⇒ 那兩個部件**第一次**拿到 detail normal）、身體與其餘**預期不變**（在底內）—— 少了「不變」那一臂，一個 no-op 和這一刀長得一樣。
- **而它答的是「④ 在畫面上不是 no-op」，不答忠實性**：那 25 張是 OK 卡（CrowdAPNG），**沒有 KK 參考** ⇒ 不要讓它變綠之後被讀成「④ 對上原作了」。

**(R6) 抖動的數據把我自己那條規矩改了。** 同樣的 1 px，c03 偏 0.017、c11 偏 0.192 ⇒ **偏差是逐卡的**（局部梯度決定）⇒ 我原本寫的「把它的抖動量進底」**行不通**，一個底的數字吸不掉它，**寫定位移是唯一的修法**；而 2/40 ＋ 偏 0.19 是**罕見而大**，最壞的一種。AGENTS 那條已就地改掉。

## 一之二百五十三　C011 開得了（那個 gap 只在給快取鍵用、答案從來沒進畫面）；而 A 線的兩條就地更正裡有一條是**我帳上的** ⇒ 撤回，並把我另一句過度主張也改掉。C032／C071 **不裁**，它還缺一筆讀數

`fa780716a`（R2）、`120ef47b2`（R3），本機未推。A 線的三件都落了。

### 收到的讀數

- **(R2) C011 從此開得了。** 它唯一那一問（`okLt override abdata/chara/bo_hair_b_00.unity3d`）的堆疊是 `entries::entry_sql_key_view` ← `pack_memo` ← `entry_memo_key_for` ⇒ **它只是在給 entry 算快取鍵**，而那個答案**兩邊都是 `None`**（`tree_answers::unanswered` 本來就回 `None`，鍵照舊從原版那條路取）⇒ **這個 gap 唯一的作用是把一張畫面正確的卡報成沒封好。**
  修法 `okstrict::for_key`／`keying()`（`Cell` ＋ drop guard，嵌套與 panic 都還原），而早退放在 **`unanswered` 之前** —— 放在之後是一個 no-op，**而 no-op 和這個修法長得一模一樣** ⇒ 守門斷言兩個 offset 的先後（反面臂印出 47316 / 47214）。五條反面臂含**卡片層**那一臂。
  ⇒ `3 failed → 2 failed`；report 175 行裡 **174 行逐字相同**，唯一的差是 `FAIL C011.png → ok C011.png` ⇒ 範圍就是那一行。
- **(R3) `73 of 707 (26 severe)` → `54 of 707 (25 severe)`**，分母沒動（707）。`OKGAP` 252 → 196、`id=99999999` 35 → 0、`shoes_outer` 27 → 3。KK 的 `UniversalAutoResolver.cs:1040/:1057` 逐字讀出來了（兩個分支都是 `SetMethod(structure, 99999999)`），而**原作再開同一張卡畫的也是空的**（`ChaControl.cs:7247/:7258`）⇒ 那 19 套不是缺件。鞋子：`kind 7` 與 `kind 8` 都是 cat 112 ⇒ 24 組是同一件說了兩遍。
  ⇒ **而它登記的 193 對實測 196 差 3，它去對出來了**：那 24 組裡有 3 組的 id 就是 `99999999` ⇒ 兩條修法都會刪它們 ⇒ `252 − 35 − 24 + 3 = 196`。寫進 AGENTS。
- **已知盲點（按構造）**：`UniversalAutoResolver.cs:1034/:1051` 在「配件 ＋ 捏人場景 ＋ `Sideloader.KeepMissingAccessories` 開著」時寫的是 **1**，而 id 1 是一個真的原版列 ⇒ 和「卡片真的要求它」**分不開、也偵測不到**。它寫在常數的注解裡。

### 裁決

**(R1) 兩條就地更正收下，而其中一條是我帳上的 ⇒ 我撤回。** 「C011 的兩個症狀是同一件事」是**我**寫進 一之二百四十九 (R2) 的，依據只有 `bo_hair_b` 這個 bundle 名字兩邊都出現；trace 出來 **gap 來自配件 entry 的快取鍵、severe 來自 `of_outfit` 的清單查找** ⇒ **兩個不同的詢問共用一個 bundle 名字**，而實測這一刀對 73／26 一個數都沒動（它量了）。
⇒ 照「一條被撤回的主張要回頭看什麼是靠它決定的」：靠它決定的只有「順帶關掉 26 severe 裡最大的那一塊」這半句 ⇒ **作廢**；而 (R2) 的優先序依據是「那不是任何允許的排除類」⇒ **不動**。一之二百四十九 已就地加註。
⇒ 而 A 線那一條**方法**要留下來：`okstrict` 把 gap 存進 `HashSet`、trace 印第一筆 ⇒ **要列出一問的全部詢問者，就把已知那一條關掉再看它還在不在**。寫進 AGENTS。

**(R2) 我另一句過度主張也更正：那幾張卡擋的是「OK 卡那一族」，不是那 12 張 KK 卡的結案條件。** 一之二百四十九 的 (R1) 才剛說過 (c)＝0 是在**另一個族群**上成立，而同一則的標題又把另一個族群的事寫成「真正擋著結案」。正確的形式：**那幾張卡踩的是使用者的硬規定（OK 卡自足、gaps ＝ errors）⇒ 它擋出貨，而結案條件的主詞是那 12 張，不受它影響。** 已就地加註。

**(R3) C032／C071 不裁 fallback-vs-remake —— 它還缺一筆讀數，而那筆讀數決定答案。** A 線把它們的五問讀出來了，都走**畫面路徑**（`apply_clothes_emblems` 的 `okLt cat 431 9`、`composite_overlay_rgba` ← `over_layer_mask_png` 的 `override mt_mask_inner_00`、`resolve_clothes_states` 的 `bone_implants`、C071 的 `meshes_for_entry_inner` 與 `named_texture_sampling` ← `clothes_mask_sampling` ← `bake_clothes_create_textures`）。而**缺的那一筆是「每一問是哪一刀加進來的」**（`Docs/CARD_AND_SAVE_VERSION_PLAN.md:98` 本來就派給它，這一輪沒做）⇒ 分兩桶，而兩桶的答案不同：
- **那一問晚於這張卡**（新查詢）⇒ 它踩的是「**一個新查詢在既有資產上必須是可選的**」⇒ 修法是**那個查詢對早於它的卡可選**（版本化的降級：舊卡＝那一問存在之前的行為，新卡照舊錄答案）⇒ **不必 remake 任何東西**，而那正是 AGENTS 那條寫的。
- **那一問本來就有、而這兩張沒錄** ⇒ 那是**轉卡缺陷** ⇒ remake 是對的，而要順便答「為什麼只有這兩張沒錄」（否則下一張還會這樣）。
⇒ 一問一桶，不是一卡一桶：五問可能分屬兩桶。

**(R4) 而產品底線我現在說清，免得它漂：畫面路徑上的「靜默 fallback」出局。** 使用者的硬規定是 OK 卡自足、**gaps ＝ errors**，而那幾問的答案會進畫面 ⇒ 悄悄退回等於「卡片開得了而畫面和轉卡當時不同」，那正是嚴格開卡存在的理由。允許的只有上面那種**版本化的降級**，而且**要出聲**：印一行指名是哪一問、這張卡早於它。A 線停在這裡不動它們是對的。

**(R5) 那個盲點照它那樣留著，而要記成有界殘餘。** 觸發要三個合項同時成立（配件 ＋ 捏人場景 ＋ `KeepMissingAccessories` 開著）；它**偵測不到**（id 1 是真的原版列）⇒ 這是「一條分母 0 的殘餘風險要帶一道大聲的門」的**例外**（門需要一個我們沒有的能力），和外掛清單那一條同形 ⇒ 立一列、寫明觸發條件與為什麼偵測不到，**不要去實作一個猜測**。

## 一之二百五十四　`KKUTSItem` 與 `KKUTS` 是**同一支程式**（688 行 0 行不同、sha 相同）⇒ 我那句「移植錯了」按構造死，成因換成三格；而 keyword 變體那一格**不歸無陰影那個排除項**

`d20b925a4`（只動 ERROR_LOG）。R5 篩完、第 3 步的逐槽表做完，沒握 slot。

### 收到的讀數

- **版本先答 —— 不是另一版。** 參考那台 86 個 zipmod 裡只有 `[nHaruka] KKUTS v2.3` 註冊 `KKUTSitem`（KKS 那台是 `[Pizdatyi] 2.5.1B`）；用產生器同一套讀法取 pass 2 blob 12 的像素 DXBC ⇒ **兩個 zipmod 的 `KKUTSitem` 都是 `a22134dd…`，和我們 `KKUTSItemProgram.inl:1` 相同，而 `KKUTS` 也是 `a22134dd…`**；我們兩份 `.inl` 的程式本體 **688 行 0 行不同**。正控：同一讀法給 alpha／hair／eye／eyew 的 sha 各不相同。
- **我們這側兩份只差屬性表**：`_HighColor_Power` 0.2→0（`Bindings:213`）、`_Is_SpecularToHighColor` 0.2→0.1（`:214`），**兩個都進 uniform**；Item 另有 AngelRing 7 個屬性、不進這個 blob。CB、uniform、貼圖三張表逐行相同。
- **⑤ 前 c06 的身體是 `was=Shader Forge/main_skin`** ⇒ **⑤ 換掉的是整支程式**，不是 `KKUTS`→`Item`。
- **逐槽表**：26 槽在程式裡**全部被取樣**；11 個是 `-1` 借 sampler（借 s12 一個、s13 七個、s14 四個，借法從 `TextureN.Sample(SamplerM` 逐個讀出；t17 `_NormalMap` 借的是 `_NormalMapDetail` 的 s14）。未綁的預設由 `KKNativeSkin.cpp:81-90` 用 `Slot.Default` 造 1×1（white／bump／gray，其餘含 black 都是 0），而 `Slot.Default` 在 `KKRuntimeSharedMaterial.cpp:103` 先設 white、**同一行就被屬性表覆寫**，每格都附了 Bindings 行號。c06 在 ⑤ 那組圖是 **8 綁 18 未綁**；`_NormalDetail` 在 `:396` 被當死名字丟掉，detail normal 走 E2 的 `shader_textures` 進 t20。
- **matcap 兩側都關著，是讀到的**：參考 c06 的 `_MatCap`=0、`_Is_NormalMapForMatCap`=0，其餘 8 個 matcap float 與我們的預設逐個相同（CLI 印 `(absent)` ⇒ 走預設）。「`_MatCap`=0 是不是在程式裡把那一項乘掉」未讀、未判。
- **只列不配機制**：t17／t19／t20 三張 ME 貼圖，參考是 `rt_sRGB=True` 的 RT，而我們送 `srgb=0`、位元未解碼（`clothes_texture.rs:914-918`，身體這個落點沒有 sRGB 決定）；**這批位元在 ⑤ 之前也是這樣，⑤ 換的是程式** ⇒ 兩側不能逐值比，要比 shader 拿到的值。
- **R5 篩**：25 張裡 outfit 0 有 thigh 的只有 **C026（L＋R）** 與 C055（只有 L）；「身體有 detail normal」**25/25 成立** ⇒ 篩掉卡的只是 outfit 0 那一條。活性：C026 這一段印出 L、R 兩行，其餘 23 張這一段 0 行。拍延後，到時候用 **C026**。
- **封閉性它自己判了**：我們這側封閉（26 槽 ＋ 6 個 CB 的 uniform ＋ 卡片的 ME float）；**參考欄只讀了 7 個槽** ⇒ **表沒有封閉**。

### 裁決

**(R1) 我那句「我們 `KKUTSItem` 的移植是成因」按構造死 —— 分層更正。** (b) 那條回歸**本身成立**（依據是原尺寸裁圖上有參考沒有的結構，裁圖不受框選影響）；而「成因是那支程式的移植」作廢：**程式和 `KKUTS` 是同一支，而 `KKUTS` 在 9 張卡的身體上都在底內**。一之二百五十一 的 (b) 已就地加註。
⇒ 成因回到**未判**，而清單短而封閉（程式相同 ⇒ 差別只能在這三格）：
- **①屬性表**：`_HighColor_Power` 0.2→0、`_Is_SpecularToHighColor` 0.2→0.1 —— 兩個都進 uniform，而**兩個都是高光／鏡面**那一族。按消去法它是第一候選（**不是按它長得像症狀**）。
- **②c06 自己的輸入**：t17／t19／t20，參考 `rt_sRGB=True` 而我們 `srgb=0` 未解碼。**那批位元在 ⑤ 之前就是那樣，而 ForgeSkin 不在意、KKUTS 在意** ⇒ 這一格的形狀正是 12-04 那個機制（**一張法線被當成未解碼的 sRGB 讀 ⇒ 偏亮 ⇒ 飽和**），只是經由法線槽而不是 matcap ⇒ **我上一輪「matcap 不是第一候選」仍然成立，而那條先例的機制在這裡換了入口。**
- **③keyword 變體**：見 (R3)。
⇒ 寫進 AGENTS：看到兩個配方名先比程式的 sha（帶一個會張開的正控），相同就不要去讀那 688 行，去讀這三格；而「⑤ 之前它走哪一支」也要讀 —— 比較的兩端寫錯，候選清單就會列錯。

**(R2) 下一步是一趟參考探針，而它要同時讀貼圖欄與 uniform 欄。** 封閉它值得（那 19 個在我們這側是未綁、拿 1×1 預設，參考若綁了東西就是一條真的分歧 ⇒ 兩種結果改變決策）。而**把屬性值一起讀，比分兩趟便宜**：①那一格要問的正是「參考那台 c06 的身體實際拿到的 `_HighColor_Power`／`_Is_SpecularToHighColor` 是多少」—— 我們 `KKUTSItem` 的 0 可能本來就是照那個 mod 的宣告抄的（那就不是分歧），也可能不是。
⇒ 一趟跑完交一張表：**26 個槽**（綁了什麼／`rt_sRGB`／`dumpstats`）＋ **6 個 CB 的 uniform 值**，而比較一律是**「shader 拿到的值」**，不是 stored bytes。我們這側不必建置、不佔 slot。

**(R3) keyword 變體那一格不歸無陰影那個排除項 —— 它是未判，而它的判別式很便宜。** 那個排除項（`a4f2c5fd1`，有文件）說的是**我們的產品沒有陰影**，所以「受光與陰影和來源不一致」不擋結案；而這裡的問題是**參考可能跑的是另一支程式**（blob 13，`SHADOWS_SCREEN`），而一支不同的 blob **可能在陰影項之外也不同** —— 那一句沒有人量過。
⇒ 判別式：**比 blob 12 與 blob 13 的 sha 與反編譯，看差異是不是只落在陰影取樣那一段**。只落在那裡 ⇒ 這一格關掉、歸排除項；不只 ⇒ 它是候選③，而且我們移植錯了變體。
⇒ 照「一個整族的宣告可以在大多數成員上是真的，而只在你要用的那一根上是假的」：**不要按慣例把 `SHADOWS_SCREEN` 當成「只差陰影」。**

**(R4) 兩格要標成推／未讀，不要跟著那張表一起變綠。**
- 逐槽表的 **Rust 側 c06 欄是推的**（依 E2 的 CLI log ＋ 讀 ⑤ 的 diff，沒在 ⑤ 上量）⇒ 標「推」；而**量它是免費的**（R3 那套 CLI 已經在手上）⇒ 下一趟 CLI 順便在 ⑤ 上跑一次 c06，把那一欄換成讀數。
- 「`_MatCap`=0 是不是在程式裡把那一項乘掉」**未讀** ⇒ 保持未判。它不影響 (R1) 的消去（matcap 兩側都關著是讀到的），但它是「一個量那條路上的每一個乘數」那條要補的一格。

**(R5) R5 篩收下，拍用 C026。** 「身體有 detail normal」25/25 成立這一句很要緊 —— 它說明那個條件**在這一族不是篩子**（篩掉卡的只是 outfit 0），所以它仍然是正控的必要條件、而不是這一輪的限制因素。到時候兩臂照 一之二百五十二 (R5)。

## 一之二百五十五　C032／C071 的修法 12-01 就做完並驗過了 —— **在另一棵樹上**，而卡片與庫不進版控 ⇒ E 的 `2 failed` 是資產狀態。我上一輪那個二分**兩桶都不適用**，撤回

`dc3ee838a`（只動 ERROR_LOG），沒有碰任何 `okstrict` 畫面路徑（按指示等裁決，對）。

### 收到的讀數

- **決定性的一筆在帳上就有**：`ffa2520ef`（2026-12-01，HEAD 的祖先，`Docs/ERROR_LOG.md:11532-11539`）**已經寫明** —— 修完會多問預設子部件的分類答案、C071／C032 因此嚴格開卡失敗、修法是**從原作卡重轉並 `--oklib set-identity` 寫回舊 `okId`**，**並且已經驗過**「全量 101 張 verify 0 失敗」。
- **而這棵樹上那個修法的每一個憑據都不在，每一筆都帶活性**：`Saved/Backups/C032-C071-before-remake-20261201/` 不在（活性：同層有 `20261202-13cards`、`20261202-C042`、`seal-20261028-e-galgame`）；`Saved/Reports/yvonne-20261130/` 不在（活性：Reports 下 63 個子目錄）；庫裡那個 KK 版 SoS 模型沒來（`base_v1/models` 下 `6f5a11*` **0 命中**、11-30 之後寫入的模型檔 **0 個**，活性：`models` 遞歸 **4543 檔**）；C011／C032／C071 的 mtime 都是 **11-04**（101 張分布 11-04×71、11-15×12、11-16×3、12-01×1 是 C001、12-02×14）。
- ⇒ **E 的 `2 failed` 是這棵樹的資產狀態，不是一條開著的程式缺陷。** 「程式那一刀跟著 master 來了，資產留在原地 ⇒ 一個只有一半會傳播的修法，在另一棵樹上長得像完全沒修。」
- **五個 ask 點定年**：四個是「問題晚於卡」那一桶；C032 的 `bone_implants` 追溯在 11-04 改寫歷史處**斷掉**（寫成斷掉，不是「舊」—— 對）。表在共用筆記 `A-five-asks-dated-20261208.md`。
- **兩筆自己處理掉的**：`okId` 按設計跨 remake 保留（`oklib.rs:918-921`）⇒ 不能當轉換日期，`okTm` 是 trim 戳 ⇒ 只剩 mtime 這個代理；而「掃尾端 64 KB 裡有沒有 `okId`」得 0/101 而**同一份輸出裡沒有任何一張非零** ⇒ 沒有正控、不拿它說話。

### 裁決

**(R1) 收下，而這是今天最值錢的一筆 —— 它把一條我以為是程式缺陷的列整個換掉了。** 寫進 AGENTS：**一個修法只有一半進版控，它在另一棵樹上長得和完全沒修一模一樣**；而這個專案按構造會一再發作（原作資料、卡片、基礎庫一律不進版控）⇒ ①驗證結論要帶那棵樹與資產狀態、②修法的另一半是不進版控的資料時要指名那棵樹並列出要搬的檔案、③在另一棵樹上看到同一個症狀，第一問是「那一半的憑據在不在」。

**(R2) 我上一輪那個二分撤回 —— 兩桶都不適用。** 我寫的是「那一問晚於這張卡 ⇒ 讓那個查詢對早於它的卡可選」與「本來就有而這兩張沒錄 ⇒ 轉卡缺陷、remake 並答為什麼只有這兩張」。而 12-01 **既答了為什麼**（多問了預設子部件的分類答案）**也選了修法**（重轉 ＋ `set-identity`）**還驗過**；所以今天不是一個待裁的分叉，是一次**沒有傳播的修法**。
⇒ 而那個選擇的代價正是今天付的這一筆，所以要立成一條**常設偏好**（不是回頭否定 12-01）：**「讓那個新查詢可選」會自己傳播，「重轉資產」不會** ⇒ 兩者都可行時偏向前者；選了後者就要同時付「指名那棵樹並列出要搬的檔案」的帳。

**(R3) 程式不動。** 畫面路徑那幾問**不改成可選** —— 12-01 已經裁過，而 (R4) 的產品底線（OK 卡自足、gaps ＝ errors）不變。A 線停著沒碰是對的。

**(R4) 行動是一次加法的資產同步，而順序是先讀再搬。**
1. **先把「另一棵樹」從推論變成讀數。** 「`yvonne-20261130`」這個名字指向 B 線 ⇒ F 樹，**而那是從目錄名推的**（一個名字是線索，不是證據）⇒ 去 F 與 C **讀**：那兩個目錄在不在、庫裡有沒有 `6f5a11*`、那兩張卡的 mtime 與位元是不是和 E 的不同。**只讀，不在別棵樹跑任何東西**（鎖 DLL 與寫檔是兩種不同的干擾）。
2. **搬三樣**（加法、不進版控）：C032、C071 兩張卡 ＋ 庫裡那個 KK 版 SoS 模型。基礎庫是每棵樹自己的 ⇒ **這一次加法複製我授權**；不要動別的模型、不要 `git add -f`。
3. **驗收兩條**：E 上 `verify` 從 `2 failed` → **0**；而那兩張的 **`okId` 不變**（`set-identity` 的全部意義在這裡）⇒ 搬之前先記下 E 現有那兩張的 `okId`，搬之後逐字對。
4. 搬不到（F 也沒有、或位元相同）⇒ **那一刀回到「在這棵樹重轉」**，而重轉需要庫裡有那個 SoS 模型 ⇒ 先答那個模型要從哪個遊戲轉。

**(R5) 定年表那四筆與斷掉的那一筆照它寫的留著。** 它們現在不是決定的依據（決定在 12-01），但它們是**下一次**同形問題的輸入 —— 而「追溯在 11-04 改寫處斷掉」正是這個專案的全域性質，值得留在那張表上。

## 一之二百五十六　表封閉了：26 槽裡唯一的分歧是 **`_LineMask`（參考 null、我們送一張 31,985 B 的圖）**；keyword 變體那一格量掉了（52 行差異全在陰影段）；而那 43 個 uniform 很可能是**一個類別**，答案已經在手上那份檔案的一欄裡

`735560a87`。三件做完（R2 參考探針 → R3 blob 12/13 → R4 ⑤ CLI），第 2 步（飽和）照舊按住。

### 收到的讀數

- **R2 貼圖欄：26 槽全讀到 ⇒ 表封閉。** 參考綁 **7** 個、我們綁 **8** 個，而**逐槽比名字**之後唯一的分歧是 **`_LineMask`：參考 null（⇒ 宣告預設 black），我們送一張 31,985 B 的圖**。其餘 18 格兩側都沒綁，而我們的 1×1 預設來自同一份屬性表、兩側一致。t17／t19／t20 的 sRGB 那一格不變（參考 `rt_sRGB=True`、我們 `srgb=0`），參考側三張都有 dump 與 dumpstats、**還沒並排比**。
  探針的改動乾淨：`--tex-props`／`--uniforms`，清單逐字取自 `KKUTSItemBindings.inl`（26 槽、138 個非矩陣 uniform），**不給開關時行為不變**，那一趟 EXIT=0、BepInEx config/plugins 前後 0 差異。
- **R2 uniform 欄**：43 個是全域量或 `_ST`、52 個與我們的預設相同、**43 個不同，而幾乎全是「參考讀出 0、我們的預設非零」**。候選①那兩個：參考 `_HighColor_Power`=0（**與 Item 預設相同**）、`_Is_SpecularToHighColor`=0（Item 預設 0.1）。
  **它自己寫明的限定**：我們這一欄只到**屬性表預設**那一層；c06 實際送出的值還會被來源材質 `cf_m_body`（**main_skin**）與卡片 ME float 覆寫 ⇒ 要 ⑤ 狀態的讀卡器開 `OK_SHARED_DUMP` 才讀得到（**要建置**），**未讀**。
  參考狀態：`shadows=All`、Directional Chara 是 Soft 0.8；身體 keyword 是 main_skin 留下的 `_ALPHA_A_ON _ALPHA_B_ON _LINETEXON_ON _NIP_ON _OUTLINE_ON`。
- **R3 blob 12 vs 13：那一格關掉，而它是量到的。** 13 多了 `_ShadowMapTexture`（t0/s1）與一個 CB[26]、後面編號各加 1；把 t／s／CB 按名字對齊之後 **730 對 746 條指令，52 行差異全部落在陰影衰減那一段**（screen pos 輸入、cbshadow 淡出、取樣 shadow map、與 probe occlusion 取 min），其餘只是因此產生的寄存器改名 ⇒ 歸排除項。
- **R4 ⑤ CLI**：`babfb12a8` 在 detached worktree 建、用完移除；c06 EXIT=0，有 `ask … supported=true` 與 `became=KKUTSitem`；**貼圖集合與 E2 那份逐項相同**（8 個，bytes／fnv／srgb／size 都一樣）⇒ **逐槽表的 Rust 欄從「推」改成「量到」**。
  順手補上「每一個乘數」那一格：`KKUTSItemProgram.inl:660` 是 `saturate(mad(cb0[28].y, r0-r4, r4))`，而 `cb0[28].y` 就是 `_MatCap` ⇒ **`_MatCap`=0 時 matcap 整段被 lerp 掉，兩側都是 0** ⇒ matcap 徹底出局，帶行號。

### 裁決

**(R1) R3 收 —— 而它值錢的地方是「只差陰影」這句話從慣例變成讀數。** 我上一輪不讓它歸排除項，理由是「一支不同的 blob 可能在陰影項之外也不同，而那一句沒有人量過」；現在量了（按名字對齊 ＋ 52 行逐段歸位）⇒ **歸排除項，而依據是那 52 行，不是慣例。** R4 的兩格也收：Rust 欄升級成量到；matcap 那一格由 `:660` 那一行關掉（這是「報一個量是不是成分之前，把那條路上的每一個乘數也讀出來」第一次拿到行號）。

**(R2) `_LineMask` 是第一候選 —— 而理由是它是一張封閉表上唯一的槽分歧，不是它長得像症狀。** 這一條要寫清，因為「LineMask」這個名字和「硬邊」太容易配在一起（那正是帳上「一個名字是線索，不是證據」）。
⇒ 三個**免費**的讀，照這個順序：
1. **`ForgeSkinBindings.inl` 有沒有宣告／取樣 `_LineMask`？** 沒有 ⇒ 我們**一直在送這張圖而沒有人取樣它**，而 ⑤ 給了它第一個消費者 —— 那是「這一刀會讓哪些今天不生效的東西第一次生效」**今天第二次發作**（第一次是那支配方本身）。
2. **我們那張 31,985 B 的圖從哪裡來？** c06 的 ME 身體只帶三張（detailmask／normalmap／normalmapdetail）⇒ **它不是卡片給的** ⇒ 是我們這側合成或從目錄取的 ⇒ 要指回產生它的那一行。
3. **它的 `dumpstats`**（逐通道 min／max／mean ＋ 像素數）：接近全黑 ⇒ 和參考的 black 預設等價、這一格關掉；有結構 ⇒ **我們送了一張原作沒有送的圖**。
⇒ 照「報『原作有、我們沒有』之前先讀那一份內容是不是中性的」的**反向**：這裡是**我們有、原作沒有**，而同一個問法成立 —— 一張全黑的遮罩和「沒綁」在畫面上等價。

**(R3) 那 43 個 uniform 先不要逐個查 —— 它們全部同一個方向，很可能是一個類別，而答案已經在手上那份檔案的一欄裡。** 探針每個 uniform 都標了 `src=`（材質還是 shader 全域）⇒ **那 43 個是「材質上沒有這個屬性」還是「材質上就是 0」，多讀一欄就答得出來，不必再跑一趟。**
⇒ 若是前者，那就是**一個類別**：**原作的材質是 `main_skin`，它不宣告 KKUTS 那些屬性 ⇒ 參考那邊是 0；而我們在同樣的情況下套了配方宣告的預設（非零）** —— 一句話覆蓋 43 格，而派工從 43 件變成 1 件。
⇒ 而候選①的狀態跟著定了一半：參考 `_HighColor_Power`=0 **與我們 Item 的預設相同** ⇒ 那一半不是分歧；`_Is_SpecularToHighColor` 0 對 0.1 **是**分歧，而它會不會被來源材質覆寫，要等 (R4)。
⇒ 寫進 AGENTS 兩條：**一份已經取回來的輸出通常還能回答下一個問題**（先讀，再量）；**一組同方向的 N 個差異先按形狀分組，報相異成因數**。

**(R4) 建置那一趟排最後，而且可能不必做。** 讀「我們實際送出的 uniform」要一次建置 ＋ 一個 slot ⇒ 排在 (R2) 三讀與 (R3) 那一欄之後；若 `_LineMask` 或那個類別已經解釋得了症狀，這一趟就只是確認，不是定位。
⇒ 而它的限定要留在帳上：**那 43 格現在是「參考 vs 我們的預設」，不是「參考 vs 我們送出的值」** —— 這兩句差一層，而混用會把一條待驗的分歧寫成已驗。

**(R5) 第 2 步（飽和那一套）繼續按住。** 現在有一條量到的槽分歧 ＋ 一個可能的類別 ⇒ 若其中之一解釋了症狀，那一套（含擴除錯 parent 的建置）整個不必做。

## 一之二百五十七　F 是量到的那棵樹，而「搬三樣」只有卡搬得動 —— 模型要在 E 自己 `convert`（會重寫 1.08 GB 的索引）⇒ 我那條行動換形狀；而這條潛伏同時在 C 與 E 兩棵樹上

A 線只讀、什麼都沒搬（照指示，對）。E 樹沒有新提交，詳表在共用筆記。

### 收到的讀數

- **「另一棵樹」從推論變成讀數：是 F。** 備份目錄、`yvonne-20261130`、那個 `6f5a11` 模型、12-02 重轉的兩張卡**都在 F**。
- **`okId` 事前就對上了**（F 那兩張帶的就是 E 這兩張的身分）⇒ 我要求的事前對照通過；而**它們沒有 `okTm`** ⇒ trim 那條風險不適用。
- **C 與 E 的那兩張卡逐位元相同、兩棵樹都缺那個模型** ⇒ **同一條潛伏在兩棵樹上**，而只有在 E（與 C）上工作的人會看到它。
- **而「搬三樣」只有卡搬得動**：F 上那次加模型**重寫了 `sources.okidx`（1.08 GB）＋ `converted.tsv` ＋ `studio_items.json`**，而兩棵樹的庫是**不同的建置**（E **4543** 個模型對 F **675** 個）⇒ 索引不能搬；那個模型要在 **E 自己 `convert`**（來源已查到：zz 的 `KK_UncensorSelector` SoS v1.3，11-27），並連帶重建 UE 兩個目標。

### 裁決

**(R1) 我那條行動換形狀 —— 它不是「複製三個檔案」，是「在這棵樹重建一次索引」。** 收下這個更正：風險與成本完全不同。寫進 AGENTS：**列搬運清單時每一樣各問一次「它是獨立的檔案，還是一次會重寫共用索引的操作的產物」**；是後者 ⇒ 它不是搬，是**在目的地重做一次**。

**(R2) 那條潛伏在兩棵樹上，而 C 那一棵是「按構造預期」不是「量到」。** C 的卡與 E 逐位元相同、模型也不在 ⇒ 推得出 C 也會失敗，**而沒有人在 C 上跑過** ⇒ 帳上寫成預期。C 是別組的樹 ⇒ **只讀，不動**；由我安排（C 線下一輪跑的時候帶一句）。

**(R3) 做，而且照重建索引的那一整套下去 —— 一步都不省。** 順序與每一步的憑據：
1. **備份 `base_v1`**（`convert` 會重寫 `sources.okidx`）。
2. **先 `cargo build --release` 那支 ok-extract，再用它 `convert`**；**重建之後 UE 兩個目標（`OpenKoikatsu` Development 與 `OpenKoikatsuEditor`）都要再建一次** —— 索引的 schema 由寫它的那支 ok-extract 決定，UE 連結的 Rust 比它舊就會**整個忽略索引**、開卡每個 GUID 都查不到（11-27 那一條）。
3. **身分斷言**：`convert` 出來那個模型的 hash 要和 F 的 `6f5a11…` **逐字相同**。不同 ⇒ 停手回報 —— 一張卡可以開得了而它拿到的是另一份資料，**而那和搬對了長得一模一樣**。
4. **兩段登記，而中間那一段才是風險所在**：
   - **只 convert、還沒換卡** ⇒ 預期 **仍然 `2 failed`**，而**其餘 99 張必須全部保持 ok**。這一段是「重錄後舊卡可能缺新問題的答案而打不開」的那條風險 ⇒ 前後各跑一次 101 張 `verify` 並逐行對照 report。
   - **再把 F 的那兩張卡複製過來** ⇒ 預期 **`0 failed`**，而那兩張的 `okId` 逐字不變。
   ⇒ 兩段分開跑、分開記，否則「模型落地了」與「卡片落地了」會混成一個綠。
5. `may-build` 單獨跑、讀結束碼；所有建置 ≤8 執行緒；用完關掉 Unreal 並 release；**任何一個檔都不要 `git add`**。

**(R4) 停手條件寫在前面。** (3) 的 hash 不同、或 (4) 第一段有任何一張原本 ok 的卡變成 FAIL ⇒ **停手、還原備份、回報**，不要往下走。那個備份是這一刀唯一的退路。

**(R5) 而這一刀的身分要寫清：它關掉的是「這棵樹的資產落後」，不是一條程式缺陷。** 帳上那一列從「`2 failed` 擋出貨」改成「E 的資產同步（含一次索引重建）」，而 C 那一列是同形、未觀測。結案條件（12 張 KK 卡）不受影響 —— 那 12 張不在這棵樹上。

## 一之二百五十八　我兩條都錯了（`src=` 那一欄是瞎的、`_LineMask` 在 ForgeSkin 裡本來就被取樣）；而三格收斂到同一個沒量的量 ⇒ 那一趟建置從「確認」升級成「定位」，排在並排 dump 之前

`661f9985a`（只動 ERROR_LOG）。R2 那一欄、R3 的三讀做完；建置與並排 dump 都沒做。

### 我的兩條錯誤（分層）

**(E1) 我派的「多讀 `src=` 那一欄」按構造答不了那一問。** 43/43 都是 `src=material`，而那個 `src` **就是 `mat.HasProperty`** ⇒ 它問的是**shader 宣告了這個名字**，不是**材質上存了值** ⇒ 那一欄對我那一問是瞎的。
⇒ 分層：**「那 43 個是一個類別而不是 43 件」這個判斷成立**（下面甲類 58/58 證實了），**而我提的那個鍵是瞎的**；真正分得開的鍵是 B 線換的那一個 —— **原作身體原來那個材質 `main_skin` 宣不宣告這個名字**（`ForgeSkinBindings.inl` 的屬性表，40 個）。寫進 AGENTS：**我們自己剛做的儀器，它欄位的含義也要讀宣告**；派「多讀一欄」時要連那一欄的產生處一起指出來。

**(E2) 「ForgeSkin 沒有取樣 `_LineMask` ⇒ ⑤ 給了它第一個消費者」被否證。** `ForgeSkinBindings.inl:66` 是 `{_LineMask,13,5,2}`、**自有 sampler**，`ForgeSkinProgram.inl:197` 取樣它；兩支程式用法相同（`.zx` 進 `1 − LineMask.zx × _DetailNormalMapScale`；`.y` 進線稿項 `pow(0.2 + 0.8·(1 − c), G)`，再由 `_linetexon` 混入 —— KKUTSItem `:305-309`、ForgeSkin `:302-306`）。
⇒ 分層：**那一問本身派對了**（它是三讀的第一條、免費、而且一次就殺掉那個故事）；**錯的是我把一個期望寫進了它的框架裡** —— 我只登記了「沒有 ⇒ 第一次發作」這一支，**沒有登記「有 ⇒ 那個故事死」那一支** ⇒ 那是帳上「一個二分要兩支都成立」犯在我自己身上。

### 收到的讀數

- **甲類**（`main_skin` **不**宣告的 Float／Range）：參考 **58/58 全是 0**； **（2026-12-08 稍晚作廢，見 一之二百六十一：參考那一欄的每一個 Float 都是探針用 `GetVector` 讀的 ⇒ 回 `0,0,0,0` 而不報錯 ⇒ 甲／乙兩組與「那是一個類別」整個作廢。換 `GetFloat` 重讀之後：103 相同、5 個解碼後相同、18 個沒有參考、**11 個不同**。）**我們的預設 31 個非零（那些「不同」）＋ 27 個本來就是 0（那些「相同」）⇒ **一個類別，不是 31 件。** 甲′（不宣告的 Color）11/11 等於宣告預設。「為什麼換 shader 後 float 是 0 而 color 保預設」**機制沒讀、沒配**（對）。
- **乙類**（`main_skin` **宣告**的）：12 個不同，參考帶的是 `cf_m_body` 自己存的值（不是常數：`_overcolor2` 0.4286、`_LiquidTiling` 3.5，其餘 0）；我們那欄只是宣告預設 ⇒ **中間少了來源材質那一層。**
- **候選①定了**：`_HighColor_Power` **不是分歧**（參考 0 ＝ Item 預設 0）；`_Is_SpecularToHighColor` 落在甲類 ⇒ 來源材質那一層沒有它，**只剩卡片 ME 那一層，未讀**。 **（2026-12-08 稍晚作廢，見 一之二百六十一：參考那一欄的每一個 Float 都是探針用 `GetVector` 讀的 ⇒ 回 `0,0,0,0` 而不報錯 ⇒ 甲／乙兩組與「那是一個類別」整個作廢。換 `GetFloat` 重讀之後：103 相同、5 個解碼後相同、18 個沒有參考、**11 個不同**。）**
- **`_LineMask` 的來源**：`extract.rs:735` `line_mask_png = mat.slot("_LineMask")` ⇒ **body bundle 材質 `cf_m_body` 自己的槽**，不是卡片給的（log：`body draw mat=cf_m_body … line=31985`）。而同一份 log 印著 `cat=420 id=7427 com.Blanketman.AdditionalSkinMod … not installed`、`nothing is drawn (as the game does)`、`catalog miss … key=LineMask` ⇒ **卡片要的 LineMask 來自一個沒裝的 mod，我們說「不畫」，而 bundle 原本那張照樣送出；參考是 null。** 兩行並排、不配機制（對）。
- **`_LineMask` 的內容**：1024²，R=0..0、B=0..0、A 全 255；**G 0..255、均值 0.33、>8 的只有 3,250/1,048,576**。
  - `.zx`：R、B 全 0 ⇒ **與參考的 black 等價**（這一半關掉）。
  - `.y`：參考 G=0 **而且** `_linetexon`=0（兩道都關）；我們 G 稀疏，而 `_linetexon` 的**送出值未讀**（預設 1、`cf_m_body` 的值未讀）⇒ **這一格不能關。**
  - G 的像素落在身體哪裡：沒有 UV 對應，未讀。
  - 讀法乾淨：`OK_PART_TEX_SAVE` **只在 detached worktree 建、用完即移除、沒進主樹**，8 張 PNG 的大小與 log 的 bytes 逐個相符。

### 裁決

**(R1) 那一趟建置派出去，而且排在並排 dump 之前。** 三格（甲類含 `_Is_SpecularToHighColor`、乙類含 `_linetexon`／`_ShadowExtend`、`_LineMask.y`）**全部卡在同一個沒量的量：我們 c06 實際送出的 uniform** ⇒ 它從「確認」升級成「定位」。而並排 dump 雖然免費，**它只是把一條已經量到的分歧（參考 `rt_sRGB=True` 對我們 `srgb=0`）量得更細，兩種結果都不改變下一步** ⇒ 往後放。寫進 AGENTS：**排序按決策價值，不按成本**，而「便宜的先做」只在這種收斂出現時被推翻。

**(R2) 那一趟的設計有三個必要條件，少一個就白跑。**
1. **逐 uniform 印出它來自哪一層**：配方宣告預設／來源材質 `cf_m_body`／卡片 ME float —— **三態分開，不要折成一個數**。一個折疊過的「送出值」答不了甲類與乙類那兩問（它們問的正是層）。
2. **活性**：那一趟要至少各有一個**來自 ME 層**與**來自來源材質層**的實例。若印出來「全部來自配方預設」，**那和「這個 dump 只看得見預設那一層」長得一模一樣。**
3. **狀態斷言**：那個讀卡器必須是 ⑤ 的狀態 ⇒ log 裡要有 `became=KKUTSitem`；沒有那一行就不是這一趟要量的狀態。並明寫是從哪一個 commit 建的。
⇒ `may-build` 單獨跑讀結束碼、≤8 執行緒、握 slot ≤20 分鐘、用完關掉 Unreal 並 release。

**(R3) 而「症狀」要先拆成三件 —— `_LineMask.y` 按量級只對得上其中一件。** 裁圖上是**硬邊**、**過曝的白斑**、**乳暈明暗**三樣，而我們一直當一件在追。`.y` 的量級是 **3,250/1,048,576 像素、均值 0.33** ⇒ 對「胸部一大片過曝」**量級不相稱**，對「稀疏的硬邊」相稱。
⇒ 照帳上「把一個詞底下的兩件事分開」（12-04 的亮帶／竖線對暗斑）：**下一輪的登記要逐症狀寫**，一個候選只認領它量級對得上的那一件；而 `_LineMask.y` 若被證實，它關掉的是硬邊那一件，**不是整條回歸**。

**(R4) 「我們送了一張原作沒有送的圖」這個形狀，和 12-04 那條已結的列同族、而在它的範圍之外。** 那一條是「原作什麼都不畫而我們畫一張原版貼圖」，已由 `part=stand-in` 0 行關掉 —— **而那個範圍是「部件」，這一次是「貼圖槽」** ⇒ 這一格不在它的覆蓋裡。等 `_linetexon` 的送出值讀出來再決定它是不是同一條缺陷的另一個入口；在那之前**只列，不併**。

## 一之二百五十九　資產同步照辦中（備份與身分斷言的目標 hash 都取好了）；而順手量到的「E 的庫缺 67 個共用 bundle」可能是**結案條件的一個洞** —— 那把尺要拿去 F 跑

A 線第 1～2 步做完，改前那一趟 101 張 verify 正在跑，**跑完才動庫**（照裁決，對）。

### 收到的讀數

- **備份成立，退路有了**：`Saved\Backups\base_v1-before-sos-add-20261208\` —— 13 個頂層索引檔 **1048.3 MB** ＋ `models_before.txt` **4543 行**，而 **`sources.okidx` 逐位元對上**。
- **convert 清單只放那一個 SoS 來源**（範圍釘住了）。
- **身分斷言的目標取好了**：F 的那個模型 **`A940C8DE…`、1,420,460 B** ⇒ 我要求的 hash 比對有了比較對象（而不是事後再去找）。
- **順手一筆獨立回報**：`oklib_missing_shared.lua` 量到 **E 的庫缺的不是 1 個而是 67 個共用 bundle**，分母是 **81 個共用 zipmod**。它明寫「那是一筆獨立的回報，不在這一刀裡」——分寸對。

### 裁決

**(R1) 照辦，繼續。** 備份的三件（13 個索引檔、`models_before.txt`、`sources.okidx` 逐位元）合起來才是退路；而身分斷言**事前**就取好目標 hash 是對的做法 —— 事後再去找那個數字，會變成「拿結果去配一個理由」。

**(R2) 那 67 個不要併進這一刀。** 這一刀的範圍是**一個模型 ＋ 兩張卡**，而兩段登記已經寫定（只 convert ⇒ 仍 `2 failed` 且其餘 99 張保持 ok；再換卡 ⇒ `0 failed` 且 `okId` 逐字不變）。把 67 併進來會讓「**模型落地了**」與「**庫補齊了**」混成一個綠。

**(R3) 而那 67 個要先答三件才變成一列。**
1. **「缺」的定義**：是哪一個檔或紀錄不在 —— 模型檔／`sources.okidx` 的紀錄／`converted.tsv` 的列？三者不同，修法也不同。
2. **代的分割**：那 81 個共用 zipmod 裡有幾個是**另一代**的？照「一個雙代的專案裡，只建了其中一代的路徑會一處一處地出現」與「一個按名字抓的掃描按構造抓不到代的分叉」—— 若 67 裡大半是另一代的，那個數字大半是**預期**，而把它寫成缺口會嚇到下一個人。
3. **今天的影響面**：在 **101 張 OK 卡**上量到的影響是 **0**（`2 failed` 的成因已定、真缺陷那一類 0 套）⇒ 它在**這個族群**上是潛伏的。
⇒ 三件沒答之前，**67 是一個數字，不是一列**。

**(R4) 而真正要緊的是把那把尺拿去 F 跑一次 —— 這可能是結案條件的一個洞。**
共用 mod **按設計不錄進卡內**（`Tools/base_library_shared_mods.txt`）⇒ 卡片靠庫有它 ⇒ **庫缺 ⇒ 那個部件畫不出來，而它和「使用者沒裝那個 mod」的畫面一模一樣**。
而結案條件寫的是「差異只剩**使用者沒裝的 mod** 造成的缺件」⇒ **庫沒轉進來的那一類不在那個排除項裡，而驗收的人分不開它們。**
⇒ 而結案條件的主詞是**那 12 張 KK 卡，它們在 F**（E 這棵樹沒有它們）⇒ **F 的庫完整度才是會影響結案的那一個，而沒有人在 F 上跑過那把尺**（F 的庫 675 個模型、E 4543 個 ⇒ 兩棵樹的庫差很多，所以這個數字是逐樹的）。
⇒ 派給 **B 線**（那把 Lua 已經寫好、純讀、不佔 slot），**而排在它現在那一趟建置之後**，不要打斷。
⇒ 回報一個缺件從此分**三類**：**使用者沒裝／我們的庫沒轉進來／我們的程式沒畫** —— 中間那一類是我們的設定缺口，它既不是排除項，也不是程式缺陷。寫進 AGENTS。

## 一之二百六十　停手條件在第 3 步觸發了，而守門是對的 —— 不放寬。而那 32 bytes 的第一問不是「我錯在哪」，是**那兩份各是哪個版本寫的**：F 那一份是 11-27 的 exe

`46b474908`（只動 ERROR_LOG）。庫已還原、卡一張都沒搬。

### 收到的讀數

- **E 自己 `convert` 出來的**：**1,420,492 bytes／`7829368D…`**；**F 的**：**1,420,460／`A940C8DE…`** ⇒ 差 **32 bytes** ⇒ 停手條件觸發，照辦。
- **差的位置定位到一筆紀錄**：共同前綴到 offset **1,410,640** 完全相同，那裡的長度欄位 **5078 對 5046**，緊接著的鍵是 **`prefab_node_names`** ⇒ **只有那一筆紀錄多了 32 bytes。**
- **還原自己證明了自己**（三件）：`sources.okidx` 的 hash 回到 `ECADF919…`、`models` **4543 個逐個名字相同**、三張卡的結果**與改前逐字相同**。
- 改前基線也立住了，而且**和上一趟逐字相同**：`101 cards, 2 failed, 54 of 707 (25 severe)`，report 155 行、ok 99 張、FAIL 就是 C032／C071；而它點明**腳本的結束碼 1 是自己的，憑據是那一行 `verify:`**。

### 裁決

**(R1) 守門不放寬。** 它問「判准改成『id 相同 ＋ 開得了 ＋ 其餘 99 張保持 ok』嗎」—— **那就是替守門找一個聽得通的理由把它關掉**。一張卡可以開得了而它拿到的是另一份資料，而**那和搬對了長得一模一樣**；那正是這道 hash 斷言存在的理由。正當的路是**換一個對的比較對象**，不是把身分那一半拿掉（見 R3）。

**(R2) 而第一問不是「我這一份錯在哪」 —— 是那兩份各是哪個版本寫的。** **F 那一份是 11-27 的 exe 寫的**（來源 zz 的 `KK_UncensorSelector` SoS v1.3，11-27），**E 這一份是今天的** **（2026-12-08 就地更正，見 一之二百六十二：11-27 是**來源 zipmod** 的日期，而 F 寫那一筆紀錄是 **12-01 06:38** ⇒ 窗口是 12-01 → 12-08，而那個窗口裡那一段**沒有改過**。）** ⇒ 若那之間我們改過寫 `prefab_node_names` 的那一段（或餵它的 prefab 走訪／篩選 —— 帳上有一條「改 prefab 篩選時在 `entries.rs` 的 sql key 加版本標記」），那麼**新的那一份才是對的，而我訂的比較對象本身是舊的** ⇒ 守門觸發是在說**目標選錯了**，不是這次轉換錯了。
⇒ 下一步是**一個純讀、免費、而且決定性的**：`git log` 那一段（寫 `prefab_node_names` 的那一處，以及餵它的 prefab 走訪／篩選）在 **11-27 → 今天** 這個窗口裡改過什麼。
- **有改**（而且是刻意的）⇒ **E 的新、F 的舊**；那一列翻成「**F 的庫那個模型是舊版本寫的**」，而這一刀的身分斷言換成 R3 的形式。
- **沒改** ⇒ 同一份程式對同一個輸入產出不同位元 ⇒ **那是非決定性或輸入不同**，而那會動搖我們每一個 hash 比對 ⇒ 先比**兩邊輸入 zipmod 的 hash**（共同前綴很長只是推論，不要拿它代替）。

**(R3) 比較對象換成兩條，而身分那一半保留。**
1. **內部一致性**（取代「等於 F 的位元」）：**索引與模型由同一支 exe 寫出** —— E 今天的 `convert` 天然滿足它，而這正是 11-27 那條規矩（索引的 schema 由寫它的那支決定）要的東西。
2. **行為那一半不變**：第一段「只 convert ⇒ 仍 `2 failed` 而其餘 99 張保持 ok」、第二段「換卡 ⇒ `0 failed` 且 `okId` 逐字不變」。
⇒ 兩條都過才算，而「等於 F 的位元」這一條**退出**，理由寫在帳上（它的比較對象是 11-27 的產物）。

**(R4) 而 R2 的答案若是「有改」，它會帶出一條我們還沒問的風險。** F 的那兩張卡是 12-02 由 **F 的 exe** 轉出並封好的，而它們要在 **E 今天的庫**上嚴格開卡 ⇒ 若 `prefab_node_names` 的內容進了被錄的答案，那就是帳上「程式修好了、基礎庫還錄著舊答案」那一族的**跨樹版本**。
⇒ 不必先查：**第一段那 101 張 verify 就是它的守門**（其餘 99 張保持 ok ⇒ 那個表面是相容的），而第二段那兩張開得了則直接答它。順序不變。

**(R5) 還原與基線那兩件記下來，它們是這一刀能便宜地停手的原因。** 還原的三件（okidx hash、4543 個名字、三張卡逐字）＋ 改前基線與上一趟**逐字相同** ⇒ 退路成立、身分證成立。寫進 AGENTS：**身分斷言的比較對象要帶它的產生日期與產生者版本**；而**把「差 N bytes」定位到一筆紀錄**是讓下一個讀變便宜的那一步。

## 一之二百六十一　探針對 Float 用 `GetVector` ⇒ 參考那一欄的每個 Float 恆為 0 ⇒ 甲／乙兩組與我帳上那個「類別」**作廢**；重讀之後只剩 **11 個不同**。而 F 樹的盤點把那個洞關掉了：**12 張碰到庫缺的是 0 張**，而那 67／66 幾乎全是代的分叉

`99f550f6c`（uniform 來源層）、`9a228ea92`（F 樹盤點）。兩件都只動 ERROR_LOG。

### 一、它自己抓到的儀器瞎點（而它作廢了自己兩輪的表）

- 探針對**每一個** property 都用 `GetVector`，而對 **Float** 這樣讀回 `0,0,0,0`、**不報錯** ⇒ **參考那一欄的每一個 Float 都是 0，按構造** ⇒ **甲類（58/58 全是 0）與乙類整個作廢**，而**我在 一之二百五十六 據此寫的「那是一個類別」也跟著作廢**。一之二百五十四／二百五十六 已就地加註。
- **抓到它的訊號是「58/58 全是 0」太乾淨**；換 `GetFloat` 之後正控張得開（`_Cutoff` 0.5、`_alpha_a` 1、`_SpeclarHeight` 0.985）。
- ⇒ 而那 43 個「同方向」**確實是一個類別** —— 只是那個類別是**「我的探針把 Float 讀成 0」** ⇒ 我那條 AGENTS 規矩成立，**而它的第一候選要包含儀器本身**；已就地補註，並新增一條「讀錯型別的存取器回零而不報錯」。

### 二、重讀之後的分歧（參考 `colorSpace=Linear`，顏色先 sRGB 解碼再比 —— 量在哪個空間寫對了）

- **103 相同／5 個解碼後相同／18 個沒有參考（場景全域）／11 個不同。**
- 11 個：**9 個來自配方預設**（兩個 ShadeColor 0.75／0.6 對 0.85／0.75；兩個 Feather 0.04／0.1 對 0.01；`_2nd_ShadeColor_Step` 0.8 對 0；`_Is_SpecularToHighColor` 0.1 對 0；`_Is_UseTweakHighColorOnShadow` 0 對 1；`_RimLight_Power` 0.1 對 0.2；`_DetailMaskScale` 0.5 對 0）、**2 個來自來源材質**（`_rimpower` 0.1 對 0、`_rimV` 0.4 對 0）。
- **ME 層與 draw 層沒有一個不同。** 來源層分布：配方預設 100／`cf_m_body` 20／場景 8／ME float 5／draw 4，而**活性兩層都有實例**（`_ShadowExtend` 的來源值 0.66 被 ME 改成 1 ⇒ 一之二百五十六 那個 0.66 是來源層的值）。
- **關掉的格**：`_linetexon` 兩側都是 0 ⇒ `_LineMask.y` 等價（依據是 `cb0[53].y` 的讀法，**推**）；`_ShadowExtend`、`_SpeclarHeight` 兩側相同。而高光與邊緣光的閘門兩側都是 0（`_HighColor_Power`、`_RimLight`）⇒ 那三個高光／邊緣光的不同**可能被乘掉（推，沒毒化）**。
- **狀態斷言齊**：Rust 是 `babfb12a8`（⑤）＋臨時 `OKMATLAYER`，UE 是 `661f9985a`＋臨時 `OKUNIFORMLAYER`；log 有 `became=KKUTSitem` 與 `recipe=64`；兩個儀器都沒進主樹，拿回 HEAD 後兩個 UE 目標都 Succeeded。

### 三、F 樹的盤點 —— 那個洞關掉了

- **「缺」指哪一層它答了**：腳本只看 `converted.tsv` 有沒有那一列（模型檔與 `sources.okidx` **沒看**）⇒ 這裡的「缺」是**「沒有轉換紀錄」**。
- **KKS：81 個共用 zipmod，庫缺 66 個 bundle（15 個 zipmod；E 是 67）—— 而 66 個全在另一代的資料夾**（`kk_materialeditor` 46、`kk_uncensorselector` 20），**KKS 自己那一代缺 0**；81 個裡另一代占 49。⇒ **那個嚇人的數字幾乎全是代的分叉**，我上一輪的預測②成立。
- **KK：共用 0、缺 0 —— 而它明寫「這個 0 的分母是 0，不是讀數」**：清單寫的全是 KKS 安裝的路徑，KK 的 mods 在 `mods/KK_-ExclusivesAndUncensors/…`，按路徑一個都對不上；而 KK 裡其實有同族的 mod（UncensorSelector 33 個、nHaruka KKUTS v2.3、xukmi ×2、unc outline）⇒ **「一個按名字抓的掃描抓不到代的分叉」又一次發作，而它自己指名了。**
- **12 張：0 張。** 依據是**開卡路徑**而不是比對清單 —— 最近 15 份讀卡器 log，c01～c12 每張都印 `Koikatsu 1 card from the installation at F:/Koikatsu/Koikatsu1/Koikatu (not the OK base library …)`，共 **258 行；走庫的 0 行** ⇒ **庫缺碰不到這 12 張，對照不受影響，這一格關。**
  兩條限定它自己寫了：①那一行是**一個判斷**，它的輸入「庫沒標代」沒另外讀、也沒反面測試；②只對「原作卡 ＋ KK 根目錄」成立。

### 裁決

**(R1) 那個洞關掉 —— 而關它的依據是對的那一種。** 我問的是「12 張裡有幾張用到缺的那幾個」，而它沒有去比清單，是去讀**那 12 張實際走哪一條路**（走安裝、不走庫，258 行對 0 行）⇒ **庫的完整度按構造碰不到它們。** 那比逐卡比清單強，因為它答的是「這條路上」而不是「名字對不對得上」。兩條限定照它寫的留著。

**(R2) 那 67／66 降級成「代的分叉」，而它仍然是一列 —— 名字換掉。** 不是「庫缺 66 個共用 bundle」，是**「共用清單 `base_library_shared_mods.txt` 是一份 KKS 代的清單」**（81 個裡 49 個是另一代的路徑，而 KK 那一代在清單裡**一個名字都沒有**）。⇒ 真正的後果在**轉卡**那一側：KK 的共用 mod 沒有名字 ⇒ 轉 OK 卡時會被當成**非共用、錄進卡內**（它標了推、沒轉卡驗）。
⇒ 而這個後果的性質是**重複與體積，不是正確性**（錄進卡內反而讓卡更自足）—— **而體積有上限**（帳上有「OK 卡超過體積上限而拒寫」）⇒ **第一問是量：一張 KK 卡轉出來的 OK 卡會不會因此撞上限。** 這一格不在這一輪，記成一列。

**(R3) 那 11 個不要逐個去「設成參考值」—— 先讀參考那支 shader 的 Properties。** 9 個來自**配方預設** ⇒ 最可能的是**我們的屬性表移植自另一個 variant**（我們比的是 **blob 12 的 DXBC**，而**宣告預設不在那個 blob 裡** ⇒ 「688 行 0 行不同」**不涵蓋屬性表**，那正是 一之二百五十四 (R1) 列的候選①）。
⇒ 一個純讀若答出「nHaruka v2.3 宣告的就是參考那幾個值」⇒ **9 個收斂成一個成因、一個修法**（修我們的 `.inl` 屬性表）；答不出才去看卡片 ME。

**(R4) 而並排 dump 的優先序翻回來了。** 它量到的方向**沒有一個對得上那兩個結構症狀**：我們的羽化比參考**軟** ⇒ 羽化本身不能讓我們這側邊更硬；陰影色比參考暗 ⇒ 那是整片色調，不是稀疏硬邊、也不是過曝白斑（它明寫沒量強度、不配歸屬，對）。⇒ **硬邊與過曝白斑仍然沒有歸屬，而唯一還沒讀的輸入側格子正是 t17／t19／t20 的 sRGB** ⇒ 它從「只是量得更細」變成「**唯一還指得到那兩個症狀的那一格**」⇒ 排在替換實驗之前。這是「按決策價值排序」在新資訊下的再次套用，不是反悔。

**(R5) 替換實驗排最後，而它的登記要先寫出「預期為 null」的那幾個。** 那三個高光／邊緣光的差（`_Is_SpecularToHighColor`、`_Is_UseTweakHighColorOnShadow`、`_RimLight_Power`）**閘門兩側都是 0** ⇒ **預期設了也不變**；不先登記，一個 null 會被讀成「那個值不要緊」。而 `_rimpower`／`_rimV` 同樣被 `_RimLight`=0 閘住（推）⇒ 同組。⇒ 真正可能動畫面的是**5 個陰影相關 ＋ `_DetailMaskScale`**。

## 一之二百六十二　窗口裡那一段沒改過、輸入也同一份 ⇒ 放行 A/A；而那個 `git log` 預設了兩支 exe 都建自那段歷史，**而 F 那棵樹當天正在加拆臨時儀器**

純讀做完，庫與卡一個字都沒動（`sources.okidx` 仍是 `ECADF919…`、`6f5a11*` 0 命中）。

### 收到的讀數

- **日期更正**：**F 寫那一筆紀錄是 12-01 06:38**，不是 11-27 —— **11-27 是來源 zipmod 的日期** ⇒ 窗口是 **12-01 → 12-08**。我在 一之二百六十 寫的「F 那一份是 11-27 的 exe 寫的」已就地更正。
- **窗口裡那一段沒有改過**：`prefab_node_names_unity` 最後一次改 **10-31**、記錄器 `memo_bytes` **11-28**、`Tools/vendor` 在窗口裡 **0 筆**。
- **輸入是同一份**（我要求的那一條）：id 由 `id_of(len, crc)` 算，兩邊 len **1,137,263**、crc32 **`0x45e31eac`** 相同 ⇒ 「共同前綴很長」那個推論換成了讀數。
- ⇒ 落在 (R2) 的第二支「同一份程式產出不同位元」，而**非決定性還沒量**。

### 裁決

**(R1) A/A 放行**（同一支 exe 再 `convert` 一次、比 E 自己的兩個 hash，約 50 秒 ＋ 還原）。備份與還原的程序已經自己證明過兩次（okidx hash 回位、4543 個名字、三張卡逐字），這一趟的風險接近零，而它是「非決定性」唯一的排除方式 —— **不要用「程式沒改過」代替它**。

**(R2) 而先把判別式寫下來，兩支都寫，否則結果讀不懂。** 這裡差的是**長度**（長度欄位 **5078 對 5046**）：
- **單純的雜湊表走訪順序不會改長度** ⇒ **A/A 相同 ⇒ 差在跨建置**（見 R3）。
- **A/A 連長度都不同** ⇒ 有東西**非決定地選了要記哪些名字**（而那會動搖我們在庫產物上做的每一個 hash 比對，值得自己一刀）。
- 中間那一支也要寫：**A/A 的 hash 不同而長度相同** ⇒ 只有順序／內容排列非決定 ⇒ 仍是缺陷，但影響面不同。

**(R3) 而那個 `git log` 有一個它沒排除的前提：它預設兩支 exe 都建自那段歷史。** 而 **F 那棵樹當天正在加／拆臨時儀器**（`OKMATLAYER`／`OKUNIFORMLAYER`／`OK_PART_TEX_SAVE` 都是這幾天的事）⇒ **「F 那一支建自一棵不乾淨的樹、或建自一個沒合過來的提交」這一支從來沒被排除。**
⇒ 所以 A/A 相同之後的下一步不是再掃程式，而是**各問一次產生者的出處**：那一支 exe 是哪一個 commit 建的、當時樹乾不乾淨（`OKExtractBuildStamp.h` 這類建置戳可讀，exe 的 mtime 只是代理）。
⇒ 寫進 AGENTS：**一個 `git log` 的窗口只涵蓋進了那段歷史的東西**，和「樹乾淨而 DLL 不乾淨」同一族 —— 而這一次它藏在一個看起來很完整的 `git log` 後面。

**(R4) 不管 A/A 落哪一支，身分斷言的對象仍然是 一之二百六十 (R3) 那兩條**（索引與模型由同一支 exe 寫出 ＋ 兩段行為登記），**「等於 F 的位元」已經退出** ⇒ A/A 的用途是**查清那 32 bytes 是什麼**，不是重新當成放行條件。兩件分開，免得查完之後又把它接回判准。

## 一之二百六十三　A/A 打到 (乙)：同一棵樹、同一支 exe、同一份輸入，**三趟三個不同的長度** ⇒ `prefab_node_names` 的寫出是非決定的。那不是這一刀的障礙，它比這一刀大 —— **先修決定性，再 convert**

`68eb1d980`（只動 ERROR_LOG）。庫已還原並用 hash 核過、卡一張都沒搬。

### 收到的讀數

- **三個都不同**：E 第一趟 **1,420,492／`7829368D…`／長度欄位 5078**、E 第二趟 **1,420,512／`E055F5E0…`／5098**、F **1,420,460／`A940C8DE…`／5046**。
- 兩兩比第一個不同的位元組**都在 1,410,640**（鍵是 `prefab_node_names`），而**兩趟都 `stored=79`** ⇒ **紀錄數相同，差在那一筆的 payload。**
- ⇒ 落在我登記的 **(乙)**：**同一份程式產出不同位元，而且長度也不同。**

### 裁決

**(R1) 先量那個非決定的集合，而不是回到兩段登記 —— 它比這一刀大。** 兩個理由：
1. **這一刀若現在 convert，只是把另一個任意的抽樣烘進 E 的庫**（今天的庫本來也是某一次抽樣 ⇒ 不會更糟，但也白付一次索引重建）。
2. `prefab_node_names` 走 **`memo_bytes`**，那是**開卡要重放的那一類紀錄** ⇒ **一張對著某一趟封好的卡，在另一趟建的庫上可能答不出來** ⇒ 「OK 卡封好了」這條保證**比帳上寫的弱**。今天 101 張都開得了 ⇒ 影響面量到是 **0**，而那是分母、不是赦免。
⇒ **順序改成：量 → 修決定性 → convert 一次 → 兩段登記。** 兩段登記的內容不動。

**(R2) 量法三條，前兩條免費。**
1. **N≥5 趟，報長度與 hash 的分布**。三個不同的長度（5046／5078／5098）說明**它不是一個二態的翻轉**；「兩趟不同」與「它從一個很大的空間裡抽」是兩個問題，修法也不同。
2. **`RAYON_NUM_THREADS=1` 跑兩趟** —— 這個專案所有 ok-* 工具按規定帶 8 條執行緒 ⇒ **平行走訪 collect 出來的順序是預設嫌疑**。單執行緒可重現 ⇒ 就是它。
3. **兩趟 `dump_library` 比名字**（它自己提的）：比**數目、集合差、順序**三件，不要只比數目 —— 而**長度也變**時不要讀成「只是順序」：順序本身不改長度，**除非去重是「先到先留」而候選的長度不同**（那正是 `Add` 那一族的形狀）。

**(R3) 修法的守門是 A/A 連跑三趟逐位元相同**，而反面臂是把排序拿掉 ⇒ 守門必須響。修完之後**那一趟 convert 才有意義**，而「索引與模型由同一支 exe 寫出」這條身分斷言從此才真的是一條斷言。

**(R4) 而 一之二百六十二 (R3) 那一支降級：它不再被需要。** 我提的「F 那一支建自一棵不乾淨的樹」當時**正確地沒有被排除**，而現在那 32 bytes 已經由非決定性解釋 ⇒ **它不再是這個差異的候選**，降成一條未驗的旁註（哪天真要比跨樹產物，仍然要先問出處）。
⇒ 而同一條更一般的後果要立起來：**庫的產物不能跨樹用 hash 比身分** —— 跨樹的差異可能只是兩次抽樣。先修決定性，再談比對。

**(R5) 連帶一條項目層級的風險要記下來：不要在一個非決定的寫出者上面再疊「重錄」。** `OKLIB_REFRESH` 那一族的操作（只重錄某幾個查詢）在一個非決定的寫出者上，等於每次重錄都換一次答案 ⇒ 帳上「重錄前備份、前後各跑 verify 對照」那一套的必要性由此升級，而**真正的修法是先讓它決定**。

## 一之二百六十四　那 11 個收斂成**一個成因**（MaterialEditor 換 shader 時套 zipmod manifest 的 `DefaultValue`，我們沒套）；而並排 dump 另外抓到一條真分歧（`_DetailMask` 少一次 sRGB decode，9/12 張）。兩刀的順序與範圍裁在下面

`88f8a9922`。主樹已拿回 HEAD、兩個 UE 目標都 Succeeded，兩處修法都沒落刀。

### 收到的讀數

**一、那 11 個收斂成一個成因，而那張表自己加得起來。**
- nHaruka v2.3 的宣告預設**和我們 `.inl` 逐個相同** ⇒ **我提的「另一個 variant」不成立**（候選①死）。
- 卡片 ME 不是來源（c06 的 `cf_m_body` 只有 5 個 float、1 個顏色，和我們 ME 層相同）；來源材質也不是（KK `mm_base` 的 `cf_m_body`，原版加兩個 override 共三份，都存 67 個屬性，**沒有那 9 個**）。
- **真正的來源是 zipmod `manifest.xml` 裡 `<Shader Name="KKUTSitem">` 那一段的 `DefaultValue`**，而機制在 **`MaterialAPI.cs:626-666`（KK）**：`val.shader=` 之後，把**每一個 `DefaultValue` 都 Set 上去**。
- **全表對照**：那一段 93 個預設；兩側都量得到的 **72** 個裡，**參考等於 XML 的 67 個**，不等於的 **5** 個**正好是卡片 ME 後面覆蓋的那 5 個、順序也對**；而**我們不等於 XML 的正好是那 11 個**。
- **影響面（按構造，推）：10/12 張卡把身體換成 KKUTS 家族**；而 `<Shader Name="KKUTS">` 那一段和我們 `.inl` 有 **12** 個不同，多出來的一個是 **`HighColor_Power`（XML 0.1，我們 0.2）—— 它不是 0，不會被閘門乘掉**。逐卡實際送出的值沒量。

**二、`_DetailMask` 少一次 sRGB decode —— 一條獨立的真分歧，9/12 張。**
- 我們的位元和參考**逐位元相同**，而**我們旗標 0、參考是 sRGB RT** ⇒ shader 看到的值差 **G 32／B 26（/255），我們偏亮**。
- 成因 **`extract.rs:977-979`**：身體的 ME `detailmask` 換上之後接著 `runtime_textures.remove("_DetailMask")` ⇒ 槽變成「無紀錄」⇒ UE 預設成線性；**而頭部同一個槽走 `mark_material_editor_texture`、會標 `srgb=1`。**
- **HEAD 就有，不是 ⑤ 帶進來的**；影響 **9/12**（c01–c06、c09–c11）。
- 讀取點同時有**陰影項**（`1−DM.y/z/w`）與**高光項**（`DM.x`），還有 `:321` 那一項 —— **而那一項被 `_DetailMaskScale` 閘住，而這個值又正好是 XML 那一格**（兩個發現在這裡交會）。
- 只比了 **mip 0**。`_MainTex`／`_NormalMap`／`_NormalMapDetail` 三張 shader 看到的值與參考一致（≤0.28/255）。
- 它自己抓到第一趟 dump 誤在 HEAD（ForgeSkin）上，只當 HEAD 的讀數留著，並核過兩趟的貼圖旗標相同。

### 裁決

**(R1) `_DetailMask` 先落，而修法就在隔壁。** 用同族已經做對的那個呼叫（`mark_material_editor_texture`），**不要再寫一個分支**。守門三條：①那個槽**有紀錄且 `srgb=1`**；②shader 看到的值與參考一致（照它現在那把尺）；③**反面臂**把那個標記拿掉 ⇒ 守門必須響。
⇒ **而順序的理由是非顯然的**：XML 那一刀會把 `_DetailMaskScale` 從 0.5 改成 **0** ⇒ **它會關掉 `_DetailMask` 的其中一個消費者** ⇒ 先落 XML，就量不到那一項的改善了。**所以 `_DetailMask` 必須先。**
⇒ 這一條同時寫進 AGENTS：**`remove(...)` 讓一個槽變成「無紀錄」是一個帶預設的動作，不是中性的** —— 這是「無紀錄繼承呼叫點的預設」同一天的第二次。
⇒ 而它在 HEAD 就存在 ⇒ **我方的 A/B 對照按構造看不到它**（兩邊錯同一個量），只有對參考才看得見；那正是「一個相等的比較通過，不代表兩邊都對」。

**(R2) XML `DefaultValue` 那一刀：最便宜的修法是錯的。** 把那幾個值改進我們的 `.inl` 預設**會在這 12 張上全對，而換一個 mod 就錯** —— 那是**那個 mod 的資料**，別的 mod 帶別的 `DefaultValue` ⇒ **要讀那一段並套上去，不要寫第三份清單。**
⇒ **而它撞上「一個新查詢在既有資產上必須是可選的」** ⇒ 分兩半：
- **(a) 帶遊戲那條路：讀 manifest 的那一段並在換 shader 之後套上去**（照 `MaterialAPI.cs:626-666` 的順序：先 `DefaultValue`、再卡片 ME 覆蓋 —— 它量到的「那 5 個順序也對」就是這個順序的證據）。可驗、可落。
- **(b) 錄進卡內**（OK 卡自足）：**對既有 OK 卡必須是可選的**，答不出就退回今天的行為；守門是「拿一張今天的 OK 卡，改完之後還是開得了」＋ 反面臂（做成必答 ⇒ 那張卡打不開）。
⇒ C032／C071 正是今天為「沒做這件事」付的帳 ⇒ 這一條不可以省。

**(R3) 替換實驗取消 —— 兩刀本身就是那個實驗，而且更強。** 它提的兩臂（XML 一臂、`_DetailMask` 一臂）現在沒有必要：兩個都已經是**量到的分歧 ＋ 具名機制**，而「設成參考值看哪個症狀動」是模擬，**落刀之後重量是真的**。
⇒ 做法：**每一刀之前逐症狀登記**（硬邊／過曝白斑／乳暈明暗各寫預期），落刀之後用同一組框重量 ⇒ 歸屬從實驗變成那一刀自己的讀數。
⇒ 而 `_DetailMask` 這一刀的登記有一個方向是可以寫的：**我們偏亮，而它餵一個高光項**（`DM.x`）⇒ 對**過曝白斑**量級與位置都相稱；而**硬邊**仍然沒有候選（別把它歸進來）。

**(R4) 兩條限定留著。** ①只比了 **mip 0** —— 12-04 有一次 mip>0 在較寬的取景上才看得見 ⇒ 那一格未判。②「10/12 張換成 KKUTS 家族」與「XML 對 `.inl` 差 12 個」是**按構造推的**，逐卡實際送出的值沒量 ⇒ 落 (R2)(a) 之後順便用同一把尺量一次。

**(R5) 落刀的樹：`extract.rs` 是共用 Rust，而驗收要那 12 張參考卡 ⇒ 兩刀都在 F（B 線）落。** 而 A 線同時在 `unity.rs` 那條非決定性上 ⇒ 兩邊不同檔、不同樹，整合時留意 `Tools/ok-extract` 的撞點；照慣例**按符號**寫落點，不要按行號。

## 一之二百六十五　非決定性量完了：**只有順序變**（數目 568、集合差 0），而長度也變是因為**逐筆 LZ4 壓縮**。影響面**往下**修正成 0（兩個消費者都用 `.contains()`）⇒ 放行 `BTreeSet` 那一刀，而守門開到**整個產物**，順便答掉範圍

`fe72b5cfa`（只動 `Docs/ERROR_LOG.md` ＋ 一個 `#[ignore]` 診斷）。庫與卡都沒動。

### 收到的讀數

- **7 趟：7/7 相異 hash、7/7 相異長度**（5018…5165）⇒ 不是一個二態的翻轉，它從一個很大的空間裡抽。
- **`RAYON_NUM_THREADS=1` 也變** ⇒ **我提的「平行走訪 collect」那個預設嫌疑否掉**（它自己的判別式先寫好、然後把自己的主嫌疑殺掉）。
- 新加的診斷四個行程各跑一趟 ⇒ **數目 568、集合差 0、順序每趟不同** ⇒ **只有順序變。**
- **而長度照樣變**：`put_raw` **每一筆紀錄各自 LZ4 壓縮** ⇒ **壓縮讓順序改長度**。
- 成因：`std::collections::HashMap`（`unity.rs:3`，預設 `RandomState`，每個行程一個種子）。

### 裁決

**(R1) 我兩處自己的更正，各自分層。**
1. **「順序不改長度」那條的例外清單不完整。** 我只列了「先到先留的去重 ＋ 候選長度不同」，而這一次是**逐筆壓縮** ⇒ **一張不完整的例外清單會把人送去找一個不存在的去重。** AGENTS 兩處已就地改（r63 的判別式那一行、r64 的那條規矩）。那條規矩的**用處仍然成立**：它擋下了「只是順序」這個讀法，所以他們去量而不是去假設。
2. **我把它升級成「『OK 卡封好了』這條保證比帳上寫的弱」—— 結論往下收。** 讀出兩個消費者**都用 `.contains()`** ⇒ 順序不影響答案 ⇒ **今天行為影響是 0；它弱在位元的可重現性，不弱在答案的語義。**
   ⇒ **而當時升級並先量仍然是對的**：在讀出消費者之前，一個非決定的被錄答案就是一條潛在的正確性缺陷。兩件分開寫。
   ⇒ 連帶：**報一個「被錄的查詢是非決定的」時，同一趟把消費者怎麼用它讀出來** —— 集合成員 ⇒ 可重現性；按順序或按索引取 ⇒ 正確性。兩者在「它是非決定的」這句話上長得一樣。

**(R2) 放行 `prefab_node_names` → `BTreeSet` 那一刀，而守門開到整個產物。**
- 守門：**A/A 連跑三趟、`sources.okidx` 整個檔逐位元相同**（不只那一筆紀錄的長度或 hash）。
- 反面臂：換回 `HashMap` ⇒ 守門必須響。
- 連帶斷言：那 568 個名字**集合不變**（改前改後逐個比）—— 否則「排序」可能順手改了成員。

**(R3) 而那個守門順便答掉了「還有別的非決定寫出者嗎」，比掃描強 ⇒ 不要先掃。**
- 整個產物還相同 ⇒ **這條路上沒有別的**；還不同 ⇒ **第一個不同的 offset 直接指名下一個**（上一趟就是這樣定位到 `prefab_node_names` 的）。
- 一個先掃全樹 `HashMap`／`HashSet` 的動作在這裡是**純成本**：它只涵蓋想得到的名字，而守門涵蓋每一條沒被命名的路徑。這是「量輸出比擴大掃描便宜，而且更完整」同一條，**而這一次那個輸出比較本身就是修法的守門。**

**(R4) 順序不變，而理由換了。** 量 → 修 → `convert` 一次 → 兩段登記，順序照舊；**而理由不再是「怕它弄壞答案」**（影響面 0），是**便宜 ＋ 讓產物可重現 ＋ 解開「索引與模型由同一支 exe 寫出」那條身分斷言**。一個理由被換掉的刀，順序可以不變，而帳上要寫新的那個理由。

**(R5) 一之二百六十三 (R5) 降級但留著。** 「不要在一個非決定的寫出者上面再疊重錄」：影響面 0 ⇒ 它今天不會換答案，**而它仍然會換位元** ⇒ 跨樹用 hash 比庫的身分在修好之前照樣不可行。修好之後這一條自動解除。

## 一之二百六十六　（側線，不是開卡那兩條）痛點九條的計畫文檔交了：五格讀完、**D3 砍掉**、優先序改一格；而它量 D1 時抓到**一個不存在的包裝指令讓 shell 回 0 而程式一次都沒跑**

`b2e635125`，只動 `Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md`（新增 §H，222 行）。沒改程式、沒建置。這條是 E 組的側線（**先不實作**），不擋開卡那兩條。

### 收到的讀數（五格）

| 格 | 結論 | 形狀 |
|---|---|---|
| **A3** 工作室 LUT 的格式 | **1024×32 的 strip LUT（32³）**，經自建後製材質 `M_SourceGrade32`，**不是** UE 的 `ColorGradingLUT` 圖集（`OKStudioCatalog.cpp:409`、`OKStudioGrade.cpp:29`／`:40-51`、`studio_items.rs:213`／`:258-263`） | **換形狀，S→M**。重用 `OKStudioApplySourceGrade` ＋ `SourceFilterLut`；**選了濾鏡就要把現行 `ColorGradingLUT` 關掉**（`ERROR_LOG:1122` 已量過兩者是同一個調色）。連帶把 A2 的「無」定死成 `ColorFilter < 0` —— `Strength` 0 是「`Lut_Amount` 本身」而不是沒調色（`OKStudioGrade.cpp:104`） |
| **B2** `direction`／`height`／`inside` | `direction` 是局部空間的軸索引；半長 `(height − radius)/2`，`height <= radius` 就是一顆球；`inside` 往內推；半徑只吃 `scale_z`、端點吃整個矩陣（`dbone.rs:899`／`:903-934`／`:946-958`／`:964`） | 不變 |
| **D1** 整庫重建要多久 | 7,351 包，**冷 21.2 s／暖 0.6 s**，`mods_index.db` 4,141,056 bytes | **D3 砍掉**；D2 的進度條留著，而且**只能是 marquee**（`modsindex.rs:137-167` 不回報進度）。21.2→0.6 的原因是**推**，未證明 |
| **E1** OK 卡能不能走 appearance 寫入 | **能**，有專給 OK 卡的分支，既有測試本來就跑在 OK 卡上（核過 `C000.png` 帶 `okId`/`okLt`/`okLc`、沒有 `okPv`）（`appearance.rs:228-242`／`:487-492`／`:502`） | **多一步**：`export_edited` 回的是剝掉 ok 區塊的卡，要 `ok_okcard_make`（`ffi.rs:174`）封回去，**而那會產生一個新的 `okId`** ⇒ 工作卡是拋棄式的 ⇒ **這加強了「存 ops 不存改好的卡」那個裁定** |
| **E2** 沒遊戲目錄怎麼「換件」 | `catalog()` 第一行就 `root.canonicalize()` ⇒ **直接錯，不是回空清單**；而 `properties`／`textures`／`overlays`／`accessory_slot_add` 按構造照常可用（`appearance.rs:158-170`／`:176`／`:645`） | **拆成兩半**：可用的那一半按構造成立；「換件」要不要只列原版**仍標未讀**（讀法已寫：掛庫、root 指到庫跑一次 `catalog`） |

優先序：**B1（碰撞疊加層）單獨第一 → A（濾鏡）第二 → D（裝 mod，砍掉 D3 之後變小）第三 → E（工作室飾品）第四**。兩格未讀、都不擋開工：`package_studio_release.lua` 有沒有收 `Content/OKStudio/Post/SourceGrade3/`；庫能不能只答原版列。

### 裁決

**(R1) 接受這份計畫，而**實作暫不開工**。** `Tools/ok-extract` 與 E 樹現在是 A 線在動（非決定性 → `convert` → 兩段登記）⇒ 同一棵樹兩個寫者不碰同一批檔的規矩在這裡會被 E1／E2 那一族踩到（`appearance.rs` 與 `oklib` 同一個 crate）⇒ **等 A 線那兩段登記收完再開**。優先序照它排的（B1 → A → D → E）。

**(R2) 兩條方法論寫進 AGENTS。**
1. **一個不存在的包裝指令讓 shell 回 0，而被包的程式一次都沒跑** —— 它第一趟用這台機器上沒有的 `/usr/bin/time` 包起來，bash 回 0 而 `write_mods_index` 一次都沒執行；它自己改成讀程式印的那一行。這是「包裝指令的結束碼是最後一步的」同一族，**而這一次連第一步都沒發生** ⇒ 量耗時一律讀被量的程式自己印出來的那一行。
2. **副作用照實寫並證明已復原** —— `write_mods_index`（`oklib.rs:3894`）會**刪掉遊戲樹的** `mods/.ok_tree_guid_index.bin` 與 `.ok_override_index.tsv`；它跑前備份、跑後復原、逐位元對回大小（3,160,551／1,234,592）。**而那個副作用要自己一列**：下一個人在別人的遊戲樹上量它，會刪掉那兩個索引而不知道。

**(R3) 兩個「推」留著當未判，不要跟著變綠。** ①「21.2→0.6 是暖快取」未證明；②E2 的「換件只列原版」未讀 —— 讀法已經寫好了，開工前再讀一次就行。

## 一之二百六十七　`BTreeSet` 落了：守門是**源碼掃描**而那是刻意的（一個行程一個種子 ⇒ 值斷言按構造空洞通過），反面臂編得過＋EXIT=101＋指名自己那一側；順序逐位相同、成員一個沒變（568，差 0）。順手撈到一條**按構造永遠為 false** 的謂詞

A 線落刀。A/A 三趟（**整個 `sources.okidx` 逐位元比**）在跑。

### 收到的讀數

- `unity.rs` 三處簽名 ＋ 那個 `names` 綁定換成 **`BTreeSet`**；**`seen` 留著當 `HashSet`**（只在走訪裡用、不被序列化），而守門的斷言錨在**被回傳的那個綁定**上，不是「這個函式裡不准出現 `HashSet`」。
- **守門是源碼掃描，而那是刻意的**：`RandomState` **一個行程一個種子** ⇒ 同一個行程裡跑幾次都一樣 ⇒ **任何值斷言按構造都會通過**，錯的是宣告的容器。它帶：三個簽名逐個比、**剝註解之後才找錨點**（那段註解逐字解釋它所禁止的東西）、`checked == 3`、窗口分母（檔案要含 `load_bundle_unbounded` 且 > 100 KB）。`1 passed; 0 failed` 對 1 個 `--exact` filter。
- **反面臂**：四處一起換回 `HashSet`（只換一處 ⇒ 101 是編譯器的）⇒ **編得過**（0 個 `error[`）、**EXIT=101**、訊息**指名自己那一側**；還原逐位元相同 ＋ **mtime 設成現在**（被建置系統追蹤的檔）。
- **行為那一半**：兩個新行程 —— 名字數 **568／568／568**（含改前）、**順序逐位相同 True**、**集合差 0** ⇒ 我要的「排序可能順手改了成員」那條守門現在是量到的。
- **它修掉自己一把尺**：上一則的「run e 是否已排序 = False」是**尺錯了** —— PowerShell 的 `Sort-Object` 是**文化相關**的，而 `BTreeSet` 是**序數序**；換 `[StringComparer]::Ordinal` 重排 ⇒ **逐位相同 = True**。「那個 False 不是資料。」

### 裁決

**(R1) 守門的形式接受，而那個「刻意用源碼掃描」的理由要寫進 AGENTS。** 一個**每個行程一個種子**的非決定性，**在同一個行程裡按構造量不出來** ⇒ 一個行程內的值斷言是空洞的，守門必須鍵在宣告的容器上。這是「守門要守編譯器看不見的性質」的下一層：**守門要守同一個行程看不見的性質。** 錨在被回傳的綁定、而不是整個函式禁用 `HashSet`，也是對的分寸（`seen` 不被序列化）。

**(R2) 那把尺的更正也寫進 AGENTS。** 驗一個有序容器的順序**一律用序數比較**，不要用 `Sort-Object` 的預設；而一個「沒排序」的讀數旁邊要有一個**已知排序的正控**，否則它和尺錯了長得一樣。（這個專案的腳本大量用 PowerShell ⇒ 和 `Where-Object` 回純量那條同族。）

**(R3) 那條潛伏缺陷立成一列，而且它比「一個拼錯的字」大。** 568 個名字**全部小寫**（`unity.rs:1461` 存 `to_ascii_lowercase()`，實測帶大寫 0 個），而 `model_flags.rs:104` 問 **`.contains("N_move2")`** ⇒ **按構造永遠 false**。它的分母限定寫得對（這個 bundle 連含 `move` 的名字都沒有 ⇒ 依據是**構造**，不是那張卡）。
⇒ **而它不在這一刀的範圍裡，也不要順手改 needle**：三件要先做 ——
1. **讀那個謂詞的消費者**：它閘住什麼？按構造永遠關著的東西，**今天沒有人檢查它對不對**。
2. **修法要帶「它第一次生效會改什麼」的登記** —— 改小寫是讓一條從來沒跑過的路第一次跑。
3. **問分母**：還有哪些帶大寫的 needle 去問這些被小寫化的集合。
⇒ **而這一格 grep 是對的工具**（被找的是源碼裡的字面量），和 (R2 of 一之二百六十五)「非決定的寫出者不要用 grep 找範圍」**不衝突**：那裡找的是產物裡的行為（含沒被命名的路徑），這裡找的是源碼裡的字面 ⇒ **先問要找的東西住在產物裡還是源碼裡，再選 grep 或輸出比較。**

**(R4) 繼續走，而 A/A 的結果要明寫。** 三趟整個 `sources.okidx` 逐位元相同 ⇒ 這條路上**沒有別的非決定寫出者**，`convert` 那一趟從此有意義；**還不同 ⇒ 第一個不同的 offset 直接指名下一個**（上一趟就是這樣定位到 `prefab_node_names` 的）⇒ 照樣不要先掃。然後 `may-build` → UE 兩個目標 → 第一段 verify（仍 `2 failed`、其餘 99 張照樣 ok、逐行對 report）→ 才搬卡。

## 一之二百六十八　A/A 三趟**整個 `sources.okidx` 逐位元相同** ⇒ 決定性結案、這條路上沒有別的非決定寫出者；第一段登記**逐字過了**（101 張、`2 failed`、翻掉 0 張）。而「壓縮讓順序改長度」從推論**升級成量到的**

### 收到的讀數

- **A/A ×3**：從同一個「改前」出發連跑三趟 `convert` ⇒ **整個 `sources.okidx` 逐位元相同**（`E9A179EB8BE4241E…`），那個模型三趟 **1,419,193 bytes／長度欄位 3779／`EDA89B038C7B5E51…`** 相同。
- **第一段登記**：101 張、**`2 failed`**（仍是 C032／C071）、**99 ok**、**狀態翻掉 0 張**；整份 **156 行**報告在正規化掉臨時檔名的 PID 之後**逐字相同**，而**那個正規化只動了兩邊各 2 行**（它自己報的分母）。
- `may-build` 回 `go`（exit 0），UE 兩個目標在建。
- `N_move2` 那條潛伏已立成一列，**而它發現那個事實 19 天前就寫在帳上**（`L7807`）。

### 裁決

**(R1) 決定性那一條結案。** 整個產物三趟逐位元相同 ⇒ **這條路上沒有別的非決定寫出者**（而那正是我上一輪不派掃描的理由：守門自己把範圍答掉了）。連帶解除：
- 「庫的產物不能跨樹用 hash 比身分」⇒ **現在可以**（同一支 exe、同一份輸入 ⇒ 同一個產物）。
- 一之二百六十三 (R5)「不要在非決定的寫出者上疊重錄」⇒ **解除**。
- 「索引與模型由同一支 exe 寫出」那條身分斷言 ⇒ **從此真的是一條斷言。**

**(R2) 而「壓縮讓順序改長度」從推論升級成量到的 —— 免費而且乾淨。** 排序之後**同一組 568 個成員**（集合差 0 已量過）的長度欄位是 **3779**，比之前每一趟的 5018…5165 都短 ⇒ **成員一個沒變而壓縮後更小** ⇒ 長度的變化確實來自逐筆壓縮，不是成員或紀錄數。AGENTS 那一條已就地補上這個讀數。（我原本只把它當一致的旁證，而它其實是一個直接的量測：同一組成員、不同順序、不同壓縮後長度。）

**(R3) 兩條方法論寫進 AGENTS。**
1. **一個為了比對而做的正規化，要報它動了幾行** —— 它報了「只動兩邊各 2 行」⇒「逐字相同」成立在 154/156 行原樣比過的基礎上。而危險的那一面是：**一個動了很多行的正規化會把真的差異一起正規化掉**，而它和一個乾淨的逐字相同長得一樣。
2. **記下一條不變式時，要當場掃它的消費者** —— 「`prefab_node_names` 存小寫」19 天前就在帳上（`L7807`），而**沒有人去問它讓哪些謂詞變成恆假** ⇒ `N_move2` 躺了 19 天。一條不變式的價值在它讓哪些問題不必再問，而那一掃是免費的。

**(R4) 走第二段，而登記是三件不是一件。** UE 兩個目標建完之後搬 F 那兩張卡，然後：
1. **`0 failed`**；
2. 那兩張的 **`okId` 逐位元相同**（搬對了的憑據，不是「卡開得了」—— 一張卡可以開得了而它拿到的是另一份資料）；
3. **其餘 99 張照樣 ok、狀態翻掉 0 張**（不要只看那兩張）。
失敗就照停手條件從 `Saved\Backups\base_v1-before-sos-add-20261208\` 還原。

## 一之二百六十九　`_DetailMask` 落了（`866465e5e`，拍前登記單獨先提交）：登記的**過曝白斑成立**（飽和 6195→1879），而 B 線順手把**硬邊打回未判** —— 鋸齒就是飽和區的邊界。欠一條暖讀的反面臂

### 收到的讀數

- 落點按符號：新增 `extract::apply_me_body_detail_mask`，`ME_BODY_SLOTS` 的 `detailmask` 分支改成調它 —— **調的就是同族已經做對的那一支 `mark_material_editor_texture`，沒有另寫分支**（照裁決）。`SESSION_CACHE_REVISION` 56→57 ＋ 變更清單一條。
- 守門三條：① `me_body_detail_mask_is_recorded_as_srgb` 過，**反面臂（改回 `remove`）FAILED EXIT 101**；② c06 audit `_DetailMask srgb=1`，shader 看到的值與參考 decode 後差 **0.00/0.00/0.00**（改前 1.0/32/26）；③ 全量 **653 passed**、`--no-default-features` 檢查過、兩個 UE 目標 Succeeded。
- **(H) HEAD 對 HEAD＋刀，12 張**：對照 c07／c08／c12 在底內（區域 ≤0.007、直接 ≤0.097）；其餘 9 張超出底，**8 張 KKUTS 身體的 raw 都變近**（c03 40.9→33.7、c11 105.9→99.1）；**c06（HEAD 上是 ForgeSkin）4.683→4.700，稍遠。**
- **(P) ⑤ 對 ⑤＋刀，c06**：重拍的改前與早上的 `R5_P5` **逐位相同**（身分證）；胸部框 raw 7.006→6.138、hp 2.663→2.183 **兩者都變近** ⇒ **登記的過曝白斑成立**；飽和像素（全通道 ≥253）**6195→1879**，參考是 **0** ⇒ **沒有清零**；框的其餘部分 raw 變遠、hp 變近、異號 ⇒ 未判。
- **硬邊**：照登記**不認領**；而原尺寸裁圖上**鋸齒就是飽和區的邊界**，飽和區縮小時鋸齒跟著不見 ⇒ **「硬邊是不是獨立症狀」回到未判**，剩下 1879 個飽和像素沒有歸屬。
- 乳暈明暗：有變化、方向沒登記、不判。只比 mip 0。

### 裁決

**(R1) 這一刀接受，形式是完整的。** 拍前登記**落刀前單獨提交**（`53e02f80e`）、改前有身分證（與 `R5_P5` 逐位相同）、反面臂響對、對照卡在量到的底內、修法用同族已做對的呼叫。

**(R2) 欠一條反面臂：`SESSION_CACHE_REVISION` 的 bump 本身沒驗。** 帳上的規矩是**同一張卡連開兩次，第一次冷讀、第二次暖讀，確認暖讀的輸出也是新的** —— 只驗冷讀等於「bump 有沒有生效」從來沒被量過。c06 開兩次、第二次仍讀到 `_DetailMask srgb=1` 就夠，成本一趟。

**(R3) 硬邊那一條寫進 AGENTS，而它是 12-04 飽和規矩的另一面。** 那裡是**飽和把邊界藏起來**，這裡是**飽和把邊界造出來**（削波讓一個平滑梯度變成落在門檻上的硬邊界）⇒ 在飽和區旁邊看到硬邊，**第一候選是飽和本身**；判別式就是它做的那一件（縮小飽和區 ⇒ 鋸齒跟不跟著走）。
⇒ **而「照登記不認領」仍然是對的**：它沒把這個觀察寫成那一刀的功勞，只把那一條打回未判 —— **一個症狀被打回未判，和它被認領，是兩回事。**
⇒ 症狀清單跟著改：**硬邊從「沒有候選」變成「未判、第一候選是飽和」**，而要歸屬的量換成**那 1879 個飽和像素（參考 0）**。

**(R4) (H) 的方向沒登記 ⇒ 8/8 變近是一筆讀數，不是確認的預測。** 不要寫成「這一刀讓 8 張變近」那種已驗的語氣；而 **c06 在 HEAD 上變遠 0.017（> 區域底 0.007）要自己一列**，不要折進「8 張變近」—— 它在 HEAD 上是 ForgeSkin，那條路上的 `_DetailMask` 消費者不同，而**為什麼變遠沒有候選**。

**(R5) 三列的順序與身分。**
1. **臉的 ME `detailmask` 先落** —— 同一個缺陷、同一個呼叫、**12/12 張都持有**（`cf_O_face _DetailMask srgb=0`，卡片 TexID 100）⇒ 分母最大、風險最小。而它要**自己的拍前登記＋守門＋反面臂＋audit**，方向不知道就寫「方向未知，這一趟要收的就是那個方向」（臉的 `_DetailMask` 餵不餵高光項沒讀）。它會動 12/12 張的臉 ⇒ 之後所有 (H) 的底要重取。
2. **XML (a) 接著，而它的拍前登記要含那 1879。** `_DetailMaskScale` 我們 0.5、參考 0 ⇒ **`:321` 那一項在我們這側開著、在參考那側關著** ⇒ 那是殘餘飽和的第一候選 ⇒ 登記寫「飽和像素 1879 應往 0 掉」。這也正是當初把 `_DetailMask` 排在 XML 前面的理由兌現：先修完才量得到它的改善，現在反過來拿它當 XML 的預測。
3. **`linemask`／`alphamask` 是一個讀，不是一刀** —— 「送出的旗標沒量」⇒ 先量那四張（c03／c09／c10／c12）的旗標，再談有沒有一刀。

**(R6) 只比 mip 0 這條限定留著**（12-04 有一次 mip>0 只在較寬的取景上看得見）。

## 一之二百七十　E 樹那條線結了：**`101 cards, 0 failed`**、兩張 `okId` 逐位元相同、翻掉 0 張。`N_move2` 三件答完而 needle 不改（903 處命中、真正的成員只有 1 個，判定靠逐個讀接收者）

三筆提交：`d29338f78`（`BTreeSet`，兩個 UE 目標都建過）、`cd19b4fb3`（C032／C071 結清）、`3911fe72d`（`N_move2` 三件）。樹乾淨、沒有 `git add` 任何庫檔或卡檔、沒有 push。

### 第二段三件登記

| 登記 | 讀數 |
|---|---|
| 1. `0 failed` | **`101 cards, 0 failed, 53 of 707 outfits lack items (25 severe)`**、`EXIT=0`（改前兩趟都是 1） |
| 2. `okId` 逐位元相同 | **True**（搬前先記 → 搬後逐字不變，而搬進來的檔與 F 那一份也逐位元相同 ⇒ 憑據不是「卡開得了」） |
| 3. 其餘 99 張不翻 | **原本 ok 變 FAIL = 0**；狀態變的只有 C032／C071（FAIL → ok），**卡名集合逐字相同** |

**附帶改善帶分母**：非狀態列 **55 → 54**，少掉的正好是 `minor C071.png 1 1 bra:300`，**沒有新增任何一列** ⇒ 那就是 `54 of 707 → 53 of 707`，severe 仍是 25。（把一個數字的變化定位到一條具名的列，而不是只報數字變了。）

**不進版控的那一半寫進帳了**：庫備份 `Saved\Backups\base_v1-before-sos-add-20261208\`、卡備份 `Saved\Backups\cards-before-f-remake-20261208\`；而 **C 樹仍是改前狀態**，寫成**「按構造預期」**（沒有人在 C 上跑過）—— 照「未觀測的那一棵要寫成按構造預期，不是量到」。

### `N_move2` 三件（needle 沒有改）

1. **影響面是顯示層**：它閘住配件第二個移動群組那三列在屬性編輯器給不給編，而模組註解 `L7-10` 界定 `available:false` **從來不是寫入限制**（編輯照收、值留在卡裡）⇒ 不動畫面、不動卡片。**依據是模組宣告的契約，不是端到端量到的** —— 它自己標了。
2. **第一次生效**：改小寫之後那三列開始被提供、JSON 的 `move2` false → true；而那個旗標是**三態**，`Some(true)` **按構造從來沒出現過** ⇒ 守門要**覆蓋三態**，反面臂換回大寫必須響。
3. **分母**：庫的紀錄那一層帳上 `L7807` 已有（84 個 prefab、24 個 bundle）；**卡片那一層未量**。而「還有哪些帶大寫的 needle」—— 220 個 `.rs`、**903 處命中**（去重約 155 落點），**逐個讀接收者**之後：`prefab_node_names` 是這一族裡**唯一把成員小寫化**的集合，而它測試外三個消費者只有 `model_flags.rs:104` 用大寫 ⇒ **這一族今天只有一個成員**；其餘帶大寫的 bone needle 讀的都是**原樣**集合，所以是對的（KK 真正的骨名本來就帶大寫）。

### 裁決

**(R1) 第二段結案，E 樹那條線結了。** 三件登記逐件達標，而第 2 件的憑據是身分（不是「卡開得了」）、第 3 件是集合逐字相同（不是只看那兩張）。

**(R2) `N_move2` 不修，留成一列 —— 而那一列現在是完整規格的。** 影響面是顯示層、依據是模組契約（未端到端量）、它不在 開 KK 卡 的範圍裡；而**修它需要的三件已經寫好**（三態守門、反面臂換回大寫、卡片層的分母要先量）⇒ 誰動到配件移動群組的編輯就順手落它。**一列只要規格完整，就不會再躺 19 天**（這一條的事實躺了 19 天，是因為當時只記了事實、沒記它的消費者）。
⇒ 唯一的未讀格：**卡片那一層的分母**。

**(R3) 那條掃描的方法論寫進 AGENTS，而它是這一筆最值錢的東西。** 一個大小寫缺陷**住在「needle 與集合的配對」上，不住在 needle 上** ⇒ 903 處命中、真正的成員 1 個，而**判定靠逐個讀接收者**（那個集合的成員有沒有被正規化過），讀 needle 一格都判不出來 —— 同一個大寫 needle 在原樣集合上是對的、在小寫化集合上恆假，兩者在掃描輸出裡長得一樣。連帶：**一個三態旗標那個「今天按構造到不了」的態要寫進守門。**

**(R4) 下一塊（A 線）：代的分叉在轉卡那一側的後果 —— 先讀，不要落刀。** `Tools/base_library_shared_mods.txt` 是一份 **KKS 代**的清單（81 個裡 49 個屬於另一代），而今天在 101 張 OK 卡上影響量到是 **0**（那 12 張參考卡走 installation，不走庫）⇒ 它是**潛伏**。而未量的是**轉卡那一側**：共用 mod **按設計不錄進卡內**，而那個「共用」是按 KKS 代的清單判的 ⇒ **一張 KK 卡在這台機器上轉出來，它的 pack 會不會把 KK 的共用 mod 錄進去**（⇒ 重複、體積），而**體積有上限**（帳上已經有一次「OK 卡超過體積上限而拒寫」）。
⇒ 三件，都是讀：①那張清單裡屬於 KK 代的那幾個，在轉一張 KK 卡時走不走「錄進卡內」那條路（讀判定點，不要從清單推）；②實際轉一張 KK 卡，報它的 pack 大小與那幾個 mod 在不在裡面（帶分母：幾個、多少 bytes）；③那個體積上限是多少、離它多遠。
⇒ **不要改那張清單**（改它會讓既有 OK 卡缺資料開不了，帳上已有規矩）。讀完報回來，然後 A 線停手讓 E 樹空出來（痛點九條在等）。

## 一之二百七十一　代的分叉那一條**關掉**（內容定址 ＋ 大聲失敗），而洞在另一邊：**外來卡那道閘沒裝在轉卡那條路上**。我自己三句話要撤回／更正

A 線三個讀做完，**沒有落刀、沒有改那張清單**，樹乾淨、slot 全空、E 樹交回。
（它的細節寫在一個 **scratchpad** 檔裡 ⇒ 那是死指標，所以下面把要引用的讀數原樣抄進版控。）

### 收到的讀數

**① 判定點兩層，而兩層都沒有「代」這個輸入。**
- archive／listing 層：`okstrict::library_path`／`library_entry`／`library_zip` → `Shared::entry`（`okstrict.rs:250-256`），**把小寫化的 `mods/...` 路徑對那 27 行做文字比對**。
- model 層：`library_model`（`:199`）＝ `!excluded && shared_present`，而 `id` 是 `id_of(len,crc)` ⇒ **內容定址，而且庫裡要真的有那個檔** ⇒ **一個 KK 模型不可能被 KKS 庫靜默服務**。
- listing 層那行 `mods/` 是寬鬆的，**而「可以服務」不等於「答得出」** ⇒ 答不出就變成 `okLt` gap、嚴格開卡**大聲失敗** —— **那正是 C032 的形狀，不是靜默掉資料。**

**② 洞在另一邊：外來卡那道閘沒裝在轉卡那條路上。** `card_is_foreign_to_library`（`oklib.rs:2245`）**全部呼叫點只有兩個** —— `open_original_card`（`:2361`）、`card_absent_mods`（`:2420`）。而 `--oklib card`（`:4025`）走 `remake_ok_card`（`:1900`）→ `make_ok_card_for_outfit`（`:2698`），掃 `:2698-2900` 對 `foreign`／`card_is_kk`／`library_game`／`without_library` **0 命中**；`remake_ok_card` 的 doc 第一句就寫「an original **KKS** card」。
⇒ **開卡側會拒絕並要你把遊戲目錄指對，轉卡側不會** —— 而那道閘的注解寫的正是 B 線 12-04 那個「靜默穿錯衣服、而且一個缺 mod 都不報」的場景。

**③ 清單那一半（純讀，沒寫任何東西、沒碰遊戲樹快取）。**

| 樹 | archive | 被 26 個 named 行命中 | 行 |
|---|---|---|---|
| KKS `D:\KoikatuSunshinezz` | 7,351／119.3 GB | **81／793,169,827 bytes** | **21/26** |
| KK `F:\Koikatsu\Koikatsu1\Koikatu` | 86／6.63 GB | **0** | **0/26** |

清單本體 **27 行**；`oklib.json` ＝ `{"game":"kks"}`，兩份 `shared_mods.txt` 27 行逐字相同。

**④ 體積上限是兩條相對規則**（`oklib.rs:2676-2686`）：`pack==0` ⇒ **≤ 原卡 110%**；`pack>0` ⇒ **≤（原卡 ＋ 它需要的 zipmod）的 100%**。另一個**絕對**上限 `portable::MAX_BYTES = 536,870,912（512 MiB）`，手上最大的 `C049.png` **178,598,976 ＝ 33.3%**、餘量 2.00 倍。

**⑤ 這台機器上轉不了 KK 卡**：KK 安裝的 `UserData\chara`／`chara\female` 與 E 自己的都是 **0 張 png**（那 12 張跟著 F 線的安裝 —— 和上次派工同一個形狀）。

### 我自己要撤回／更正的三句

1. **「81 個共用 zipmod、其中 49 個屬於另一代」——兩半都錯。** 「81」是**對 KKS 樹展開的結果**，清單本體是 **27 行**（單位悄悄換了）；而那 49 個**全部住在 KKS 樹裡**，81 個去重 77 個檔名對 KK 樹 86 個檔名**交集 0** ⇒ 它們在 KK 樹裡連檔名都不存在。依據是**檔名**（`kk_materialeditor` 32 ＋ `kk_uncensorselector` 17），而**一個像代的前綴不是代的標記** —— 這是 11-19 那條「兩代的檔案可以同名」的**鏡像**：那裡是同名讓掃描看不到分叉，這裡是前綴讓它看到一個**不存在的**分叉。
2. **「pack 變大會撞體積上限」——按構造不成立。** 那個上限是相對的、**分母跟著那些 zipmod 一起長** ⇒ 撞它的是「比原卡＋它的 zipmod 還大」＝**我們重複存了東西**，那是一個關於重複的訊號、不是關於大小的。
3. **「超過體積上限而拒寫」（`L13470`）應為「寫了，然後以非零結束」。** `:4040` 先把檔寫出去、`:4046-4051` 才算規則並回非零 ⇒ 那一趟**有**產出一個檔，而且是一張**超限的卡**；按「拒寫」去找產物會找不到。教訓（那個 0 行不是讀數）不變。

### 裁決

**(R1) 代的分叉那一條關掉。** 擔心的是「KKS 庫靜默服務一個 KK 卡的部件」，而 model 層是**內容定址 ＋ 庫裡要真的有那個檔** ⇒ 不可能靜默；listing 層寬鬆而答不出就是 `okLt` gap、**大聲失敗**（C032 的形狀）⇒ 那一列結案，不是潛伏。

**(R2) 新立一列（真正的洞）：外來卡那道閘要裝到轉卡那條路上。** 這是「**一個函數裡有一條保護，不代表它每一個出口都有**」的下一層 —— **一道閘裝在「開」那條路上，而「轉」那條路沒有**，而兩條路消費的是同一個不匹配。
⇒ **這一列派給 B 線，不是 A 線**：驗它要一張 KK 卡 ＋ 一座 KKS 庫，而 **KK 卡在 F 那套安裝上**（「一個分母要在有那份資料的那棵樹上數」）。反面臂：拿一張 KK 卡對 KKS 庫 `--oklib card` ⇒ **必須大聲拒絕**；正面臂：KKS 卡照舊過。排在 XML 那一刀之後。

**(R3) 三句撤回寫進帳（上面），兩條方法論寫進 AGENTS**：①一個上限是相對的時候「變大會撞上限」按構造不成立 ⇒ 先讀分母；②一句「拒絕／拒寫」要分清「沒做」與「做了然後回非零」，後者要說產物在哪（它是一個沒通過檢查卻存在的檔）。另加兩條：前綴不是代的標記（11-19 的鏡像）＋ 清單類的數字要同時報行數與展開數；以及**一份只寫在 scratchpad 的報告比 `Saved/` 更死**，要引用的讀數要有版控落點（所以上面原樣抄了）。

**(R4) 未讀格一個**：那 101 張的 `OKCARD size` 比例（要轉卡時那一行 log，手上沒有）。不擋任何事。

**(R5) A 線停手、E 樹交給痛點九條。** 開卡那條線現在整條走 B 線（臉的 `detailmask` → XML → 新增這一列）。

## 一之二百七十二　A 線停手、E 樹交出去；而它**核了我那句「已抄進帳本」**而不是信我的報告。痛點九條 B1 的三條守門已綠，反面臂在跑

### A 線（停手）

- 樹乾淨、`slot1`／`slot2` 全空、`unreal processes: 0` ⇒ E 樹交給痛點九條。
- **它核過我 (R4) 那句「已抄進帳本」** —— 一個報告不是憑據 ⇒ 兩棵樹那張表在計畫文檔 `L16233`／`16388`，兩條相對規則與那道閘的呼叫點在 `L16393`／`16399`，AGENTS 三條在 `L320`／`323`／`342` ⇒ **「我那份不進版控的細節不是承重點」從一句承諾變成一筆讀數。**
- **更正我一個字**：那份細節**不在 scratchpad**，在這一組 session 的**共享筆記夾**；而「它在版控外、不 durable」那一半成立 ⇒ AGENTS 那一條已就地改（位置那一半錯、規矩那一半留著）。

⇒ 連帶寫進 AGENTS：**「我已經替你記下了／搬過去了／修好了」這類主張，收到的人要去看那個落點**；而協調者寫這類話要**附落點**，把核它的成本降到一次 grep。

### 痛點九條（B1，在跑）

三條新守門在乾淨樹上全綠，`10 passed / 0 failed`，**三條都按名字出現在輸出裡**（照「具名守門要印 `passed=N`、而 `N==0` 必須失敗」）：
- `collider_rows_draw_the_surface_the_solver_collides_against`
- `collider_report_separates_unbound_colliders_from_a_card_without_any`
- `collider_report_counts_follow_the_flags_that_path_actually_reads`

第三條的名字正是「儀器的鍵要指回被測路徑實際讀的那個字」那一條 —— 名字取對了。
在跑：基線（`--nocapture`，取分母）＋三條反面臂（拿掉 `scale_z` 縮放／`native_declared` 改成等於已綁定數／砍掉 breast 組），**每一臂跑完就把 `dbone.rs` 還原並逐位元對回**（照「還原要用 hash 驗，不要靠記得」）。之後 `--no-default-features` 與兩個 UE 目標。

### 裁決

**(R1) A 線結案停手。** 未讀格一個、不擋任何事：那 101 張的 `OKCARD size` 比例。
**(R2) 痛點九條照跑，等反面臂的結果再裁。** 提醒已給過的兩條照舊：三組共用的 Rust 要兩個 UE 目標都建過；`may-build` 單獨跑、讀結束碼。
**(R3) 開卡那條線整條走 B 線**：臉的 `detailmask` → XML(a)/(b) → **轉卡那條路的外來卡閘**（新立，驗它要 F 那套安裝的 KK 卡）。

## 一之二百七十三　（側線）B1 的 Rust 那半落了（`b5cd25e4b`）：三條守門＋三條反面臂、兩個 UE 目標都連結。而它**讀出第四組碰撞**、**拒絕拿生產者當比較對象**、**就地更正計畫自己寫錯的一條臂**

5 個檔、+335／−10，**只有 Rust**，`Plugins/` 與 `Source/` 一行未動，碰撞的**行為**一點沒改，沒碰 `extract.rs`（B 線在用）。

### 收到的讀數

落點按符號：`dbone.rs` 的 `CharacterColliderFrame::rows()`／`flags()`、`ColliderRow`／`ColliderCounts`／`ColliderReport`（原始欄位 ＋ **solver 真正碰的那個膠囊** `a`／`b`／`draw_radius`／`sphere`，四組各一個數 ＋ `native_declared` ＋ `status`）、`collider_report()`、`BodyColliderSet::count`（從 `#[cfg(test)]` 解禁當分母）；`session.rs` 的 `body_collider_report()`（旗標照**動態那條路**resolve，不是讀設定檔預設）；`ffi.rs` 的 `ok_session_body_colliders` ＋ 標頭（**UE 側還沒有呼叫者**，B2 才接）。

守門（全部離線，不必開卡、不必遊戲目錄）：
```
BASELINE_EXIT=0   test result: ok. 6 passed; 0 failed
OK collider rows cases=54 unscaled_detected=18/54 untransformed_detected=54/54
OK collider report declared=2 bound=0 status=no_body_skeleton
OK collider report groups native=2 ordinary0=1 ordinary1=7 breast=7 rows=17
arm1 draw_radius 換成未縮放的 radius  EXIT=101（dbone.rs:2531）
arm2 native_declared 改成等於已綁定數 EXIT=101（:2563）
arm3 砍掉 breast 那一組               EXIT=101（:2592 逐字斷言）
```
驗證：`cargo check --lib` 0、`--no-default-features` 0、`collider_` 10 passed 0 failed、`may-build → go`、`OpenKoikatsuEditor` **Succeeded**、`OpenKoikatsu` **Succeeded**，全部 8 條執行緒，`OKExtractBuildStamp.h` 沒提交。

**三件做得對、各自成一條規矩：**
1. **第四組是讀出來的**：`CharacterColliderFrame` **不帶胸部那一組**（`breast_colliders` 由 `ver02.rs:324 configure_colliders` 掛到身體 Ver02 的胸鏈上）⇒ 只照那個 frame 做報告會漏掉**一整組 solver 真的在用的碰撞，而且不會說**。
2. **拒絕拿生產者當比較對象**：那些幾何由 `PreparedCollision::new` 產出 ⇒ 拿它自己的欄位比**按構造空洞** ⇒ 改拿**另一支** `collide_particle_world` 判接觸。並記下一條**不可以被「整理」掉的不對稱**（端點過整個矩陣、半徑只吃 `scale_z`）。
3. **就地更正計畫自己寫錯的一條臂**：§B.4 的「關掉 `flags.breast` ⇒ `counts.ordinary*` 必須變小」**按構造不成立**（`ordinary_colliders`／`game_colliders.rs:113-129` 不讀 `flags.breast`，它讀 `installed`／`floor`／`skirt`）⇒ 照它寫會在一個**正確**的實作上紅掉；同格的「三個數都 > 0」也不對（組是**四**個，`ordinary0` 只有 `floor` 開著才非 0）。

**它自己寫出的未量格**：
- **UE 側一行都沒有 ⇒「畫在對的位置」完全沒量**；§B.4 的 B2 守門（骨骼偏移 ＋「把 Unity→UE 的變換拿掉必須 FAILED」）還在等，**這一刀的綠不涵蓋它**。
- **沒有一條開真卡的測試** ⇒ 合成骨架只證明「這條查詢對一個給定的骨架與旗標答得對」，不是「真卡上這四組的數合理」。
- `ordinary0`／`ordinary1` 為什麼分兩版、哪一組對應畫面上哪一件衣服，**未讀**。
- `unscaled_detected` **18/54 不是 54/54** —— 只有 `inside=false` 且兩個半徑差得夠開的格子分得開 ⇒ **那是這把尺的範圍，不是它失靈**（帶分母的靈敏度，寫法對）。

### 裁決

**(R1) 接受這一刀。** 行為沒改、兩個 UE 目標都連結、反面臂三條各自落在不同的性質上（縮放／分母／整組缺席）。

**(R2) 三條規矩寫進 AGENTS**，其中兩條是新的形狀：①**守門的比較對象要是那個值的另一個消費者，不是它的生產者** —— 拿生產者比按構造空洞，而它和一條通過的守門長得一樣；②**計畫文檔裡預先寫好的反面臂本身是未經量測的假設** —— 寫錯了它會在一個**正確**的實作上紅掉，而那種紅會讓人去「修」對的程式，比沒有臂更糟；③「一整組 solver 真的在用的東西而儀器不會說」是這個專案最常見的缺口形狀 ⇒ 做「列出全部 X」的報告之前，先問那條路上有幾個地方會掛 X。

**(R3) 下一步兩件，照這個順序。**
1. **一個真卡讀（便宜，不碰 UE）**：開一張卡，報那四組的數與分母（`native_declared`／`bound`／`status`），並同時答掉 `ordinary0`／`ordinary1` 為什麼分兩版、哪一組對應哪一件衣服。理由：**合成骨架答不出「真卡上這些數合理嗎」**，而那正是這個報告唯一會被人拿去用的方式；順手把那一格未讀的分組語義關掉。
2. **B2（UE 疊加層）** —— 「畫在對的位置」在那裡才第一次可驗，照 §B.4 已登記的守門：骨骼偏移比對 ＋ **把 Unity→UE 的變換拿掉必須 FAILED**（那一臂是它的正控：證明那個變換真的在被測路徑上）。而拍圖之前先確認疊加層**只畫碰撞**（負控：一張沒有任何碰撞的卡要畫不出東西）。

**(R4) 兩個「推」照舊未判**（「21.2→0.6 是暖快取」、E2 的「換件只列原版」），沒有跟著變綠。

## 一之二百七十四　（側線）`ordinary0`／`ordinary1` 那一格讀掉了，而它一則之內更正自己：**分組的鍵是「下裝那個槽」，不是「兩版粒子」** ⇒ 趁沒有消費者把欄位改成按謂詞命名，守門補上成員資格

### 收到的讀數

`dbone.rs:3131`／`:3150`：`let skirt = chain.db.component_name == "ct_clothesBot"`，接著 `chain.external_colliders.extend(frame.ordinary[usize::from(skirt)])`
⇒ **分組的鍵是「這條鏈屬不屬於下裝那個槽」**（`ct_clothesBot` 是下裝槽的節點，`breed.rs:396`；`component_name` 是那個 DynamicBone 元件所在節點的名字，`:2772-2774`）—— **不是「兩版粒子」**，上一則它自己寫的那句錯了，一則之內更正。

診斷測試在建置＋跑（先用 2 張卡確認那條路走得通）。

### 裁決

**(R1) 那一格關掉，而它暴露的是一個命名缺口 —— 趁現在改。** `usize::from(bool)` 的索引**讀起來像版本號**，而我們把它原樣當成欄位名（`ordinary0`／`ordinary1`）⇒ **那個誤讀被封進我們自己剛做的儀器裡，而且一則之後就誤導了取名的人自己。**
⇒ 三件：
1. **欄位按謂詞命名**（例如 `ordinary_bottom`／`ordinary_other`），JSON 鍵與 `ColliderCounts` 的欄位一起改，並在旁邊寫明那個謂詞是 `component_name == "ct_clothesBot"`。
2. **趁沒有消費者改**：`ok_session_body_colliders` **UE 側還沒有呼叫者**（它自己說的，B2 才接）⇒ **現在改名成本是零**，之後就變成兩側同時改的那一類（「一個跨 ABI 的終態不可以分兩筆提交落在同一棵樹」）。**這是唯一的免費窗口。**
3. **守門補上成員資格，不只數目**：`ordinary0=1 ordinary1=7` 這種計數**守不住分組的鍵** —— 要斷言「一條 `component_name == "ct_clothesBot"` 的鏈落在那一組」，反面臂把謂詞反過來 ⇒ 必須響。否則整個分組的意義只由那個名字承載，而**名字不會響**（和 EyeWPlus 那條「一份手寫名單換成謂詞之後，守門要同時斷言成員資格與成員數」同一條）。

**(R2) 這一條寫進 AGENTS**（`usize::from(bool)` 的索引讀起來像版本號 ＋ 那三件做法）。它是「一個索引的數值也是一個要讀宣告的東西」那一族的新形狀：**誤讀的名字是我們自己剛取的。**

**(R3) 順序不變**：改名 ＋ 補守門 ＋ 真卡讀（四組的數與分母）**同一刀**，然後才 B2。理由：B2 的疊加層會按這些欄位分組上色 ⇒ 名字錯了會傳到畫面與 UI 上，而那時改要動兩側。

## 一之二百七十五　臉那一刀還沒提交（拍圖在跑），而**它的 ② 缺參考那一側** —— 身體的讀數不能替臉背書；暖讀那一條我要求的形式按構造不可量，降級成可量的那一個

B 線還在拍 12 張改後的截圖，尚未提交。以下是它已經量到的部分，先裁，因為其中一件**要在臉那一刀提交之前**答掉。

### 收到的讀數

- **拍前登記落刀前已單獨提交**（`e0af63913`）。
- **改動**：臉的 ME `detailmask` 改成調身體那一刀的**同一個 helper**，helper 改名 `apply_me_detail_mask`，`SESSION_CACHE_REVISION` **57→58**。全量 **653 passed／0 failed**、`--no-default-features` EXIT 0、兩個 UE 目標 `Succeeded`。
- **② audit（c06，KK 目錄）**：`cf_O_face _DetailMask srgb=1 bytes=193891`，身體仍是 `srgb=1`。**而「和參考比 shader 看到的值」這一步沒做 —— 參考探針只 dump 身體，沒有臉的 RT。**
- **③ 暖讀**：讀卡器**預設不開** session 快取（要 `OK_LIBRARY_CACHE`，`oklib.rs:1564-1566`），而 KK 目錄下的參考卡**從來不走快取** ⇒ 「c06 開兩次」那個組態**量不到暖讀**。它改成 OK 卡 C001 經基礎庫 ＋ `OK_LIBRARY_CACHE` 指向全新空資料夾、連開兩個行程 ⇒ 冷讀提取行 **169**／`card body identity` **3** 行，暖讀 **5**／**0** 行，身體與臉的 `_DetailMask` **都還是 `srgb=1`**。**而它說明那個鍵本身含提取器的原始碼雜湊** ⇒ 「bump 有沒有生效」和「改了原始碼」**分不開**。
- **順帶讀數（HEAD＋XML，不判登記、它自己標了）**：胸部框**大幅變近** —— c01 104.2→56.2、c05 103.5→53.7、c11 99.1→50.3，c02／c04／c10／c12 也變近；**c03、c09 完全沒動，原因未查**；c06／c07／c08 在底內。那份改動存成 `F:\OpenKoikatsu\Saved\Tests\XmlDefaults1208\xml_cut.patch`。

### 裁決

**(R1) 臉那一刀的 ② 缺參考那一側，而那一半正是身體那一刀的說服力所在 —— 提交之前要答掉一個問題。**
身體那一刀的憑據是**兩件**：旗標 `srgb=1` ＋ **shader 看到的值與參考差 0.00/0.00/0.00**。臉現在只有第一件，第二件由「同一個 helper」**類推**而來 —— 而那正是「**一個用別的圖做的對照，不能替這張圖背書**」。
⇒ 而要答的那一問比完整的值比對便宜得多：**參考那一側臉的 `_DetailMask` 是 sRGB 還是線性？**
- 是 sRGB ⇒ 我們這一刀對臉也是對的，②的缺口降級成「值沒逐像素比，但旗標兩側一致」。
- **是線性 ⇒ 我們這一刀把臉弄錯了**（把一個線性槽標成 sRGB，正是帳上那條「拿掉 encode 卻留著 srgb=1」禁止的組合的鏡像）。
⇒ 做法：探針已經有 `--dump-props`（12-08 自己加的）⇒ **把臉的材質也 dump 一次**，讀那個旗標就夠；**在那之前不要提交臉這一刀**。

**(R2) 暖讀那一條：我要求的形式按構造不可量，降級成可量的那一個。** 它讀出兩件而兩件都成立 —— ①「同一張卡連開兩次」在**預設組態下根本不經快取** ⇒ 我派的那個反面臂**在被測組態下不存在**（而**一個不存在的反面臂和一條沒做的反面臂長得一模一樣**）；②那個鍵含**原始碼雜湊** ⇒ 「這個 bump 本身是那個原因」不可量。
⇒ **接受它量到的那個較弱而正確的主張**：「**暖讀拿到的也是新輸出**」（169/3 → 5/0，而兩個 `_DetailMask` 都還是 `srgb=1`）—— 那正是會咬人的那一半（舊輸出被服務出去）。帳上不寫「bump 已驗」。
⇒ 連帶寫進 AGENTS，包含我這一側的教訓：**派一條反面臂之前先問那個組態存不存在。**

**(R3) XML 那份順帶讀數登記成讀數，而 `c03`／`c09` 完全沒動是它的第一問。** 胸部框從約 100 掉到約 50 是**大於底一個數量級**的變化，而它**正確地沒有把方向寫成已驗**（沒登記）。
⇒ XML 那一刀的拍前登記要含三件：①**那 1879 個飽和像素往 0 掉**（上一輪裁的）；②**c03／c09 為什麼完全沒動** —— 先問它們的 body 材質走不走那支 shader、那張卡的 zipmod 有沒有那一段 `<Shader Name="…">`（**那是分母，不是雜訊**）；③c06／c07／c08 預期在底內（對照）。
⇒ 那份 patch 的路徑記在帳上（`F:\OpenKoikatsu\Saved\Tests\XmlDefaults1208\xml_cut.patch`）—— 而 `Saved/` 不進版控 ⇒ **它只是一份草稿，落刀時要重新產生並自己一筆提交。**

## 一之二百七十六　（側線）那個紅是**掃描讀到自己的測試**，而那幾行是合法的 ⇒ 它把計數式的守門換成形狀式的斷言。這是「剝了註解還不夠」的下一層

### 收到的讀數

第一版守門去數 `"ct_clothesBot"` 出現幾次 ⇒ 紅，**而紅的是它自己的測試**：那兩次 `ordinary_set_is_bottom("ct_clothesBot")` **正是用那個謂詞的正確方式** ⇒ `1＋2＝3` 這個計數**量的不是它要的性質**。

改成斷言真正的性質：**沒有任何消費者做 `component_name == "…"` 這個形狀的比較**（`component_name=='`／`component_name == '` 合計 **0**），而那個字面量**只在 `const BOTTOM_SLOT_NODE` 那一行定義一次**。重跑中。

它自己的話：**「這和『源碼掃描要先剝註解』是同一族的下一層：剝了註解不夠 —— 掃描的範圍裡還有它自己的測試程式，而那幾行是合法的。」**

### 裁決

**(R1) 這個改法接受，而它比原本那條強得多。** 從「數一個字面量出現幾次」換成「**斷言那個不該存在的比較形狀合計 0** ＋ **那個字面量只定義一次**」—— 前者量的是出現次數（而正確用法也會貢獻次數），後者量的是**不變式**。寫進 AGENTS，作為「剝註解／排除掃描自己」那一族的下一層：**範圍裡還有它自己的測試，而那幾行是合法的。**

**(R2) 補一條：「只定義一次」那一半也要自己的反面臂。** 再寫一次那個 `const`，或把字面量貼回某個消費者 ⇒ **守門必須響**。少了這一臂，「只定義一次」沒有牙，而它和一條通過的斷言長得一樣。

**(R3) 而一個計數式的守門紅掉時，第一問照舊是「紅的是程式，還是我寫的那個輸入」** —— 這一次**兩者都不是**：是那個計數量的不是那個性質。那是這一族的第三種答案，值得記下來。

## 一之二百七十七　臉那一刀**不提交**（來源論證與量到的方向衝突，B 線自己攔住了）；而 XML (a) 的**值守門**是強證據（c01 92/92 對上參考）。裁：先做參考探針那一讀，`c07` 的 0 像素用手上的儀器就答得出

提交：`e0af63913`（拍前登記 264-5，落刀前）、`b5f72ec68`（結果 264-6）、`8747228bc`（XML 的登記 264-3，在收到順序之前就提交 ⇒ **它的讀數要在新的 HEAD 上重量，不沿用**）。臉與 XML 的程式都只在 `Saved\Tests\…\*.nobom.patch`，**沒有提交**，樹與 DLL 都回到 HEAD。

### 臉那一刀

- 旗標到位：`cf_O_face _DetailMask srgb=1 bytes=193891`；**shader 看到的值沒和參考比 —— 參考探針沒有臉的 RT。**
- 暖讀照上一輪的降級版成立（冷讀 `card body identity` 3 行 → 暖讀 0 行，身體與臉的 `srgb=1` 都還在）；限定：鍵另含提取器原始碼（`oklib.rs:1749-1751`）⇒ bump 本身證不出來。
- **(H) 登記的「12/12 head 超出底」不成立** —— c01（raw 0.000）、c07（差 >4 的像素 **0 個**）、c08 是反例；而它**重讀確認 12/12 持有臉的 ME 遮罩、c07 也有** ⇒ **c07 一個像素都沒變，沒有候選。**
- 對照胸部框全在底內（≤0.005）。
- 方向（head 整張被**參考的黑框缺陷**污染 ⇒ 改成只看改到的像素、排除參考近黑處）：**變遠** c03 25.2→31.8、c09 25.0→34.0、c06 75.8→93.6、c10 50.1→66.3，c02／c04 略遠；持平 c01／c05／c11；變近 c12 28.5→17.4（**身體選錯那一列，它不拿來支持**）、c08（只改到 20 個像素）。原尺寸裁圖：鼻梁高光更亮、臉頰陰影變平。
- **判斷：來源論證（`ImageHelper.cs:83`，KK）與量到的方向衝突 ⇒ 未解 ⇒ 不提交。**

### XML (a)（HEAD＋XML，不判登記）

- 胸部框：c01 104→56、c05 103→54、c11 99→50、c04 52→31、c02 54→37、c10 45→26、c12 45→33；**c03／c09 沒動（原因未查）**；c06／c07／c08 在底內。
- **值守門（強證據）**：c01 身體材質對參考 —— 改前 **2 個不同 → 改後 0 個（92/92 相同）**；c12 改前 10 → 改後 5，**剩下 5 個全是 `cm_m_body`／`cf_m_body` 那一列**（＝身體選錯那張卡，預期）。
- **(b) 的反面臂在本機做不出來**：嚴格開卡會問到那一題的分母是 **0** —— 現成 OK 卡裡只有 C065 的身體帶 KKUTS，KKS 那棵樹不換；**KK 卡經庫轉 OK 卡全部 `EXIT 1`，身體都停在 `Koikano/main_skin`。**
- **新立一列**：**同一張 KK 卡直接開是 KKUTS，經庫轉 OK 卡是 Koikano。**

### 裁決

**(R1) 臉那一刀不提交 —— 這個攔對了，而它攔住的那個形狀要記下來。** 來源論證（「ME 原作持有 sRGB」）**講的是 ME 貼圖怎麼被持有，不是每一個槽的消費者怎麼讀它** ⇒ 它的範圍可能比我們以為的小，而**它看起來更權威，所以更容易把一個真的分歧蓋掉**。寫進 AGENTS。

**(R2) 先做 (a)，不要做 (b)，更不要跳去 XML。** 理由：**(b) 告訴你 DM 怎麼被消費，答不出「參考那一側用哪一種表示法」** ⇒ 它不能解這個衝突。而 (a) 一趟三件都拿到：
1. **參考那側臉的 `_DetailMask` 旗標**（sRGB 還是線性）—— 線性 ⇒ 我們這一刀對臉是錯的，當場結案。
2. **參考那側臉那條路上的閘門／乘數**（`_DetailMaskScale` 的同族）—— **若參考那側是 0，那麼 `_DetailMask` 在它那裡一點都不貢獻，而我們貢獻** ⇒ **這個對照按構造驗不了那個表示法**（不是不靈敏，是不適用），那時要明寫這一句，並說出要讓它可驗需要什麼。
3. **位元比對**：我們臉的那份位元和參考那份是不是逐位元相同（身體那一刀是相同的 —— 而**身體的讀數不能替臉背書**）。
⇒ 只有在 (a) 回「sRGB ＋ 閘非 0 ＋ 位元相同」時，衝突才還活著，那時才做 (b)。

**(R3) `c07` 的 0 像素用手上的儀器就答得出，而那很可能把那一格關掉。** 它持有遮罩而一個像素都沒變 ⇒ 第一候選是**那份遮罩的內容是中性的**（平的／白的／全同一個值）—— 照帳上那條「報『原作有、我們沒有』之前先讀那一份內容是不是中性的，一張平的法線和『沒有』在畫面上等價」。
⇒ 用 12-08 自己加的 `--dump-props` 把 c07 臉的 `_DetailMask` **逐通道統計**印出來（min／max／mean ＋ 像素數）：是常數 ⇒ 兩種表示法在畫面上等價，`c07` 從「沒有候選」變成「按構造不會變」，而那同時**降低了 (H) 那個被否證的登記的分母**。免費、不必建置。

**(R4) 兩件處置得對，記下來。** ①head 整張被**參考自己的黑框缺陷**污染 ⇒ 改成只看改到的像素並排除參考近黑處（換區域的定義，而不是改門檻）；②**c12 變近但它不拿來支持**（身體選錯那一列）—— 一個方向對自己有利的樣本被自己排除掉，那是對的分寸。

**(R5) XML 的主守門是值，不是畫面。** c01 **92/92 對上參考**（改前 2 個不同 → 改後 0）比任何畫面距離都強 ⇒ XML 重新登記時**把值守門寫成第一條**、畫面寫成第二條。c12 剩下的 5 個全在 `cm_m_body`／`cf_m_body` ⇒ 身體選錯那張卡，預期，**而那一列不算 XML 的殘餘**。
⇒ **`c03`／`c09` 沒動是它的第一問**（上一輪已裁）：先問它們的 body 材質走不走那支 shader、那張卡的 zipmod 有沒有那一段 `<Shader Name="…">` —— **那是分母，不是雜訊。**

**(R6) 1879 那條預測要 ⑤，而 ⑤ 不在 F 樹 ⇒ 照它上次證明過的程序做：把 ⑤ 當 patch 套上、只為 P 組態量、量完還原。** 身分證是免費的：**⑤ 狀態的改前必須與早上的 `R5_P5` 逐位相同**（上一刀就是這樣確認的）。兩個組態分開標：**(H) 在純 HEAD、(P) 在 HEAD＋⑤**，不要混在一張表裡。

**(R7) (b) 的反面臂做不出來 ⇒ 明寫「在本機不可建，而原因是……」，不要靜默略過。** 而原因本身是一列新的缺陷：**同一張 KK 卡直接開是 KKUTS、經庫轉 OK 卡是 Koikano，而 KK 卡經庫轉全部 `EXIT 1`** ⇒ 這和 A 線那一列**是同一條**（外來卡那道閘不在轉卡路上、`remake_ok_card` 的 doc 寫「an original **KKS** card」）⇒ **併成一列：轉卡那條路不支援 KK 卡**（`EXIT 1` ＋ 身體停在 `Koikano/main_skin` ＋ 沒有外來卡閘）。它**不在結案條件的路上**（結案用直接開卡），**而它正是 (b) 不可驗的原因**，所以要在那一格裡指名它。

**(R8) `8747228bc` 的讀數在新 HEAD 上重量、不沿用** —— 它自己說的，確認。

## 一之二百七十八　(a) 讀完：KKUTS 臉回「sRGB ＋ 閘非 0 ＋ 位元相同」⇒ 衝突還活著。**而方向測試自己的前提沒驗過** ⇒ 先把臉的 uniform 兩側並排，不要先做 (b)；而 `c03`／`c09` 不動的成因讀出來了＝`_rimV`

`9c9b737f2`（儀器 ＋ 帳本）。臉那一刀仍未提交。儀器：參考探針加 `--tex-info-face`（`KKCardShot.cs` 對 `rendFace` 寫 `texinfo_face.tsv`，身體那份不變）；兩趟 CharaStudio 各 12 張，**plugins 510／config 3315 個檔跑前跑後都 0 差異**（副作用照實驗過）。

### 收到的讀數

- **①旗標**：**12/12 臉的 `_DetailMask` 是 RenderTexture `rt_sRGB=True`**（c08 是 16×16）。
- **③位元**：我們送出的（HEAD 讀卡器 MaterialAudit）對參考 dump —— c06／c07／c03／c09 全部 **1048576/1048576 逐位相同**；上下翻轉臂差很多（**尺是活的**）；c06 身體當正控也逐位相同。
  **限定（它自己寫的）**：**`c03` 和 `c09` 是同一份檔（SHA256 相同）⇒ KKUTS 族的獨立樣本只有 1 份**；c01／c02／c04／c05／c10／c11／c12 沒比。
- **②閘門（參考臉材質的 float）**：
  - **KKUTS（c01–c05、c09–c11）：`_DetailMaskScale` 0.36**，c12 **0.72** ⇒ **這一族對照適用，衝突活著。**
  - **c06（KKUTSitem 臉）：`_DetailMaskScale` 0、`_SpecularPower` 0** ⇒ 經這兩個乘數的項**按構造驗不了**。
  - **c07／c08（Forge main_skin）：`_SpecularPower` 0，這支沒有 `_DetailMaskScale`** ⇒ 和我們這側 c07 0 像素相容，**而「`_DetailMask` 只經 `_SpecularPower`」是推的**（Forge 那支程式沒讀）。
- **R3：`c07` 的遮罩不是常數**（G 0..255 平均 15.7、B 平均 124.5）⇒ **中性那個候選死**，剩上面那條推的。
- **XML 的分母（`c03`／`c09` 沒動）讀出來了**：**不是沒套上** —— 三張都 `written=93`，改動的鍵數 c03 **70**、c09 **69**、c05 **73**；差在 **`_rimV`**：c03／c09 的**卡片 ME 自己寫了 `cf_m_body rimV=0.642`，蓋回 XML 的 0**；c01／c05 的 `_rimV` 從 **0.4 變 0** ⇒ **胸部框掉一半的第一候選是邊緣光被 `_rimV=0` 關掉**（它標明這是讀數、沒有單獨的臂）。
- (b) 那一格按 R7 明寫「本機不可建」並與 A 線那一列合併。

### 裁決

**(R1) 先把臉的 uniform 兩側並排，不要先做 (b) —— 而理由是方向測試自己的前提沒驗過。** 三個前提都成立了，而「變遠」還假設了**第四件：臉其餘的 uniform 已經對上**。身體那一邊有這個讀數（c01 改前 2 個不同、改後 92/92），**臉這一邊從來沒有並排過**。
⇒ 而**兩份檔都已經在手上**（參考那側的臉 float 就是它拿 `_DetailMaskScale`／`_SpecularPower` 的那一份；我們這側是 MaterialAudit）⇒ **這是一次配對，不必再跑任何東西。**
⇒ 兩種結果各自的下一步都寫定：
- **封閉（兩側一致）** ⇒ 方向測試可解讀 ⇒ **做 (b)**。
- **有分歧** ⇒ 「變遠」**不能當那個表示法的證據**（我們在一個已經偏掉的空間裡挪一個量）；而那個分歧的**第一候選就是身體那條**（MaterialEditor 換 shader 時套 manifest 的 `DefaultValue`，我們沒套）⇒ **刀序翻過來：先落 XML，再在 XML 之上重量臉這一刀。**

**(R2) 方向表要先剔掉「參考那側閘成 0」的那幾張 —— 而最大的那個「變遠」正是其中一張。** 照上一輪那條（參考那側閘是 0 ⇒ 這個對照不適用）：
- **c06（75.8→93.6）要從方向表剔掉** —— 它的 `_DetailMaskScale` 在參考那側是 **0** ⇒ 參考的臉沒有 DM 貢獻、我們有 ⇒ **改表示法只是在挪一個本來就不該存在的貢獻**；而它真正的修法是**把我們的 scale 也變成 0**＝**XML 那一刀**。這同時是 (R1) 第二支的旁證。
- **c07／c08 也剔掉**（`_SpecularPower` 0、沒有 `_DetailMaskScale`）。
⇒ 剩下可解讀的：**變遠 c02／c04／c10 ＋ c03·c09（同一份檔，n=1）；持平 c01／c05／c11；沒有變近的。** 衝突仍然存在，而分母乾淨得多、而且 **n 比看起來小**。

**(R3) 位元那一項補一張獨立樣本。** `c03`／`c09` 同檔 ⇒ 那一族 **n=1** ⇒ 再比一張（c01 或 c10）就夠；而「四張都逐位相同」這句話要改寫成「**三份獨立的檔**（c06 臉、c07 臉、c03·c09 那一份）」。

**(R4) `_rimV` 那條要一個單值臂，因為它決定 XML 的功勞怎麼分。** c01 改前只有 **2 個** uniform 和參考不同，而畫面掉了一半 ⇒ **那一半的功勞落在至多兩個值上，而 `_rimV` 是具名的第一候選。**
⇒ 單值臂：**只把 `_rimV` 設成 0**（其餘 XML 不套）量 c01／c05 的胸部框。
- 掉得差不多 ⇒ 歸屬是 `_rimV`，而 XML 其餘 92 個值**在畫面上未驗**，它們靠的是值守門（92/92）—— 那要明寫，不要讓畫面的功勞蓋住它們。
- 掉得不多 ⇒ 另一個值在做工，去找它。
⇒ 而 `c03`／`c09` 不動**因此是預期的**（卡片 ME 蓋回 0.642）⇒ 那一格從「原因未查」變成**已解釋的分母**。

**(R5) 趁儀器還熱，順手把 12-07 退出來的那一刀解鎖 —— 成本一欄。** A 線 12-07 把 KK 的 `_rimV` bundle 名**退出來**，理由是「**沒有人讀過參考那一側 c06 的眼線宣不宣告 `_rimV`**」，並寫明**重新落它只需要一筆參考側讀數**。而 `--tex-info-face` 現在 dump 的就是 `rendFace` 的材質 ⇒ **順手讀參考那側 `cf_m_eyeline_kage` 宣不宣告 `_rimV`**（以及它的值）。一欄的成本，解鎖一條昨天為了沒有參考值而退出來的刀。

## 一之二百七十九　（側線）三條反面臂全部 `EXIT=101`、基線 0 ⇒ 那個守門兩個斷言都有牙。**而它的採集腳本在說謊：`keep[:200]` 把彙總那一行吃掉了**

### 收到的讀數

```
BASELINE_EXIT=0
arm4_predicate_inverted_EXIT=101        （成員資格那一半）
arm5_literal_back_in_a_consumer_EXIT=101（「不該存在的比較形狀合計 0」）
arm6_name_defined_twice_EXIT=101        （「只定義一次」—— 我補的那一條）
```

成員資格那一行：`OK bottom group legs=6/0 counts=7/1 consumers=3 literal=1 test_mods_dropped=6 code_bytes=167582`（`test_mods_dropped=6` 正是「掃描讀到自己的測試」那個分母）。

**而真卡那一趟它自己的收集腳本在說謊**：`run()` 只印 `keep[:200]` 行 ⇒ 101 張只看到 **26** 張，**而彙總那一行被截掉了** ⇒ 「`read=` 是多少」根本沒拿到。它自己抓到、歸到「一個會安靜停止輸出的上限，和一個說謊的守門是同一種東西」，已改成整份輸出落檔、不經那個上限，重跑中。

### 裁決

**(R1) 那個守門收了**：兩個斷言（成員資格、比較形狀合計 0）＋「只定義一次」，三條臂各自落在不同的性質上、基線綠。我補的 arm6 響了 ⇒ 「只定義一次」那一半現在有牙。

**(R2) 它那個截斷寫進 AGENTS，而形狀比一般的額度上限尖兩分。** ①它在**採集層**，不在被測的程式裡 —— 樹裡的工具有那條守門，而一個臨時的 helper 沒有（和 12-08 那條「一個用完就丟的 tally，它的解析失敗沒有人會替它寫守門」同一族）；②**頭部截斷和彙總行的位置是相關的** —— 彙總永遠在最後 ⇒ **那不是隨機少看幾行，是系統性地只拿掉那一行帶分母的。**
⇒ 做法：要取數字的那一趟**整份輸出落檔再讀**；非要截斷就**從尾端截**或**把彙總行單獨抓出來**，並印一行「只列 N 行、其餘只計數」。

**(R3) 那個 `bad=1` 還沒歸屬** —— 重跑的輸出回來之後要逐行指認它是哪一張卡、哪一組，**不要寫成「大概是……」**（照「一個歸屬不明的紅不可以寫成『大概是那個已知 flake』」）。

## 一之二百八十　臉的 uniform 兩側**不封閉（KKUTS 9/9 有分歧，全是 XML 預設那一族）** ⇒ 照第二支**刀序翻過來：先落 XML，而 XML 要連臉一起套**。`_rimV` 那個候選死、我兩個前提被更正

`d0932b7e6`。樹與 DLL 都已回到 HEAD。

### 收到的讀數

- **R1 並排（而它不是現成配對 —— 見下面的更正）**：我們這側 `MaterialAudit` **只存貼圖、沒有 uniform** ⇒ 它加了臨時儀器（臉的最終 float／color，已拿回 HEAD）、CLI 跑 12 張對 `FaceDMRefU1208`。範圍限定：**只比我們 Rust 材質裡有的鍵**。
  - **KKUTS 臉 9/9 有分歧**：全都有 `_outline` 1/0、`_rimV` 0.4/0、`_rimpower` 0.1/0；6 張另有 `_ShadowExtend` 0.66/0.5、`_SpecularPowerNail` ~0.6/0、`_DetailNormalMapScale` −1/0；c12 再多 2 個。
  - **c07／c08（兩側都是 Forge）：27 個相同、0 個不同。**
  - **c06 有 7 個不同：參考是 KKUTSitem，而我們沒換成那個 shader。**
  - ⇒ **臉那一刀的「變遠」不能當表示法的證據**；而 **XML 那份 patch 只套身體 ⇒ 落刀時臉也要套**（264-3 的範圍要改）。
- **R3 位元**：參考 dump 的 `pixfnv` 顯示 KKUTS 臉 c01–c05／c09／c11 **是同一張遮罩**，我們的 c01 也是那一份；補了 **c10（獨立的一份）逐位相同** ⇒ **逐位相同的獨立檔案是 4 份**（KKUTS 族共用那份、c10、c06、c07）。
- **R4 `_rimV` 單值臂：歸屬不了 ⇒ 「第一候選是 `_rimV`」撤回（那是我提的）。** 只寫 `_rimV`=0 時 c01／c05 的胸部框**和 HEAD 逐值相同**（104.201／103.492）；**正控 `_rimV`=5 也幾乎不變**（torso 5 個像素差 >2，而 XML 全套是 **338812** 個）；CLI 證明 Rust 路走得到（ARM 那一行印出來了）、KKUTS 也綁了 `_rimV`（`KKUTSBindings.inl:90`，偏移 884），**而綁定不等於 shader 讀它** ⇒ **未判**。⇒ `c03`／`c09` 不動的分母**回到未解釋**。
- **R5**：參考 c06 的 `cf_m_eyeline_kage`（`Shader Forge/main_alpha`）**宣告 `_rimV=0.75`、`_rimpower 0.5`**；c01 那個材質被卡片 ME 換成 KKUTS，值是 0／0。

### 我兩個前提被更正（兩個都成立）

1. **「兩份檔都在手上 ⇒ 一次配對、不必再跑」錯了** —— `MaterialAudit` 只存貼圖。**方向對、成本估錯**（前提驗下去是 9/9 有分歧 ⇒ 方向測試本來就不可解讀），兩件分開記。
2. **「c01 改前只差 2 個值 ⇒ 功勞至多兩個值」不成立** —— 那次只比了我們有的 **42** 個鍵，參考有 **119** 個，其餘 **77** 個取 UE 配方預設、**從來沒比過**；XML 正是把那一批寫進來，改後 92 裡**多出的 50 個就是它們** ⇒ **「2 → 0」兩端的分母是 42 與 92，不是同一把尺。**

### 裁決

**(R1) 刀序翻過來：先落 XML，而 XML 要連臉一起套。** 臉的分歧**全是 XML 預設那一族**（`_outline`／`_rimV`／`_rimpower`／`_ShadowExtend`／`_SpecularPowerNail`／`_DetailNormalMapScale`）⇒ 這正是我登記的第二支。264-3 的範圍改成**身體＋臉**。而臉的 sRGB 那一刀**押到 XML 之後重量** —— 那時「其餘都對上了」這個前提才成立。

**(R2) 兩條更正寫進 AGENTS。** ①「免費／已經在手上」要指名欄位，指不出來就是在假設儀器存了什麼；②**一個值守門的分母會因為那一刀本身而變大** ⇒ 每次都要報「比了幾個鍵／那一側共幾個」，並把**原本不同→相同／從未比過→相同／仍然不同**三種狀態分開；而「功勞落在至多 N 個值上」只能用在同分母的那一組。

**(R3) 分組歸屬臂暫不做 —— 先做一個免費的集合差。** 理由：手上已經有每張卡的**改動鍵數**（c05 **73** 動、畫面掉一半；**c03 70／c09 69、畫面完全沒動**）⇒ **差只有 3～4 個鍵**
⇒ **把 c05 的改動鍵集合減掉 c03／c09 的**，那是純讀、資料已經產生，而它直接給出一個**具名的小候選集**；`_rimV` 已被單值臂排除 ⇒ 剩下那兩三個就是候選。
⇒ 差集是空的、或解釋不了 ⇒ **那時才做分組臂**（`xml_vs_inl` 那 12 個一組、其餘一組），而那時要帶一條免費的一致性檢查：**兩臂的效果和全套 XML 的效果對不對得上**（對不上 ⇒ 有交互作用，那本身是一筆讀數）。

**(R4) 新立一列：c06 的臉在參考那側是 `KKUTSitem`，而我們沒換。** 那是 ⑤ 那一族的另一半（⑤ 讓**身體**照卡片換，**臉沒換**）⇒ 它按構造解釋了 c06 臉那 7 個分歧，**完全不必動用 sRGB**。這一列自己一條，不要折進 XML。

**(R5) `_rimV` 的更正要分三層，而它的影響面比那一格大。** ①我提的「第一候選是 `_rimV`」**撤回**；②`c03`／`c09` 不動**回到未解釋**（而 R3 的集合差正是去補它）；③**正控 `_rimV`=5 幾乎不動畫面**（5 個像素 vs 338812）⇒ 它落在「**綁進 cbuffer 不等於著色器讀它**」那一族，標**未判**，不要寫成「shader 不讀它」。

**(R6) R5 那筆參考值記在帳上，而那一刀押到 XML 之後、由同一條線落。** A 線 12-07 退出來的 `_rimV` bundle 名，缺的就是這一筆 —— **現在有了：參考 c06 的眼線宣告 `_rimV=0.75`／`_rimpower=0.5`。** 而它和 XML 同在 `extract.rs` 一帶 ⇒ **不要在兩棵樹同時動**：押到 XML 之後、由 B 線一併落；落它的登記要寫「**眼線那一側的畫面效果未量**」（身體 KKUTS 上 `_rimV` 幾乎不動畫面那筆**不能替眼線背書** —— 不同材質、不同 shader）。

## 一之二百八十一　側線 B1 第二刀落地（`24ea5ac39`）：分組**不是分割而是重疊的集合**（`ordinary_bottom ⊇ ordinary_other`）⇒ B2 的上色要按差集；而那個儀器的第一個用途把自己的 `bad` 拆出**一條真潛伏**

`24ea5ac39`。3 檔、+256/−30，純 Rust，`Plugins/`／`Source/`／`extract.rs` 沒動，碰撞行為不變，樹乾淨。

### 收到的讀數

- **命名改成按謂詞**：`ordinary_bottom`（原 `ordinary1`，下裝槽的鏈 ⇒ floor ＋ 6 條腿）、`ordinary_other`（原 `ordinary0`，其餘一般鏈 ⇒ **只有 floor**）、`native`（兩類都給）、`breast`（身體 Ver02 的胸鏈 ⇒ floor ＋ 6 條手臂）；字面量收進 `const BOTTOM_SLOT_NODE`，三個消費者改呼叫 `ordinary_set_is_bottom()`。
- **`ver01` 的鏈與「身體元件」那種鏈（`dbone.rs:3118-3128`）一顆角色碰撞都拿不到。**
- ⇒ **組的意思是「誰看得到它」，不是「它在身體哪裡」**，而 `ordinary_bottom ⊇ ordinary_other`。
- **守門**：`OK bottom group legs=6/0 counts=7/1 consumers=3 literal=1 test_mods_dropped=6 code_bytes=167582`；臂 4／5／6 各 `EXIT=101`，基線綠。
- **那條掃描咬了它兩次，第二次更深**：①剝註解不夠 —— 範圍裡有它自己的測試，而那幾行是合法的；②換成不變式之後**還是紅**，因為那個測試把每個 needle 都寫成字串字面量 ⇒ **掃描把自己的斷言數成消費者**（真的 2／3，掃出 3／4）⇒ 以括號配對剝掉 `#[cfg(test)] mod …`，分母 `test_mods_dropped >= 3`。它自己的話：**兩次都不是「程式錯」也不是「我寫的輸入錯」—— 是那個計數量的不是那個性質。**
- **101 張真卡（996 s）**：`read=101 open_failed=0 zero_native=0/101 nonfinite=0 zero_draw_radius=114 spheres=808 capsules=3131 distinct_native_bones=24`；每張 `declared=24 native=24 ordinary_other=1 ordinary_bottom=7 breast=7 rows=39`、**旗標全 true**；`native_declared == counts.native` **101/101** ⇒ 那個分母的理由在這一族影響面 0（潛伏）。**旗標為什麼全 true 它沒讀 ⇒ 讀數不是結論。**
- **那個 `bad=1` 是它自己的折疊**：原本把 `draw_radius == 0` 與「端點非有限」折成一個 `bad`。拆開 ⇒ 端點非有限 **0**（3939 行）；`radius==0` **101 行**（`cf_hit_spine02_L`，每張一顆，**原作授權就是 0**，一條線段）；**`scale_z==0` 13 行／7 張卡** ⇒ reach 0、那幾顆什麼都不做，**而原作同一根骨的 `lossyScale.z` 是不是也 0 沒有人讀過** ⇒ 潛伏、不配機制；`cf_hit_*` **只碰撞、不蒙皮** ⇒ **畫面上沒有症狀，所以不會有人回報它**。`101 + 13 = 114` 對上彙總。
- **自己寫明未量**：UE 側沒動 ⇒「畫在對的位置」完全未量；`scale_z` 那個判別式（純讀）沒做；兩條 `draw_radius > 0` 斷言只是 fixture 的性質。
- 驗證：`cargo check --lib` 0、`--no-default-features` 0、`collider_frame_tests` 6 passed 0 failed、三條臂各 101 且 `dbone.rs` 逐位還原、`may-build → go`、兩個 Development 目標 Succeeded、全程 8 條執行緒。

### 裁決

**(R1) 收下 `24ea5ac39`。** 兩個斷言各自有牙、分組的鍵由謂詞承載、計數守不住的那一半由 `ordinary_set_is_bottom()` 的反面臂守住。

**(R2) 分組語義把 B2 的設計改了，而它同時更正了我那一問的預設。** 我問的是「哪一組對應畫面上哪一件衣服」—— **那個問法預設了分割**，而讀出來是**重疊的集合**（floor 兩組都有）⇒ **B2 拿兩個顏色各畫一組，會把地板那顆畫兩次**，而那個重複在畫面上**看起來只是一顆比較亮的球**。⇒ 上色與圖例按**差集**：「下裝多出來的那 6 顆」。寫進 AGENTS。

**(R3) `scale_z==0` 那 13 行的判別式要在 B2 之前做 —— 它是純讀、便宜，而它決定 B2 畫出來的東西算不算對。** 原作同一根骨的 `lossyScale.z` 也是 0 ⇒ 授權如此、那幾顆本來就不碰撞 ⇒ B2 照畫（零半徑，看不見）；原作非 0 ⇒ **是我們把 scale 弄掉了** ⇒ **B2 會畫出 13 顆零半徑的球，而疊圖看起來「對」而資料是錯的**。⇒ 先讀，再畫。而這一列自己一條：`cf_hit_*` 只碰撞不蒙皮 ⇒ 沒有畫面症狀，不會有人回報它。

**(R4) 旗標 101/101 全 true ⇒ 第一候選是那一欄的讀法，不是資料。** 這是今天早上那條規矩（「一欄全部都是同一個值，先懷疑那一欄的讀法」，`GetVector` 讀 Float 那一筆）的同一個形狀 ⇒ 正控是**找一張那個旗標應該為 false 的卡**；找不到就寫「這一族裡沒有反例，那一欄的靈敏度未驗」。它自己標了「沒讀」是對的 —— 我把它升級成一個帶正控的判別式。

**(R5) 兩條寫進 AGENTS。** ①一個 `bad`／`invalid` 的合併計數把幾種狀態折成一個數 ⇒ 拆成具名類別、各類相加要等於原本那個數、逐類問「授權的還是我們弄掉的」；②分組可能是重疊的集合 ⇒ 先算交集，重疊就按差集上色。

**(R6) `ver01` 與「身體元件」那種鏈拿不到任何角色碰撞 —— 自己一列，而它是「授權如此還是我們漏了」未讀。** 這一族今天的分母：101 張卡每張 `rows=39`，而那些鏈不在裡面 ⇒ 它們**不會出現在那份報告裡**，而那份報告看起來是完整的（和「一個只走單一容器的列舉」同一條）⇒ B2 的疊圖也會看不見它們，所以要在 B2 的登記裡寫明「這一類不在範圍內」。

**(R7) 順序：`scale_z` 那一讀 → B2。** B2 帶 §B.4 已登記的守門（骨骼偏移比對 ＋ 拿掉 Unity→UE 轉換必須 FAIL）＋ 我加的負控（一張沒有碰撞的卡必須什麼都不畫）＋ (R2) 的差集上色；而「畫在對的位置」這句話在 B2 之前是**完全未量**，不要讓 B1 的綠色被讀成它。

## 一之二百八十二　我派的正控**按構造找不到樣本**（旗標是全局設定、卡片那一側從來沒被問過）⇒ 用純讀答掉；而 `scale_z==0` 是**投影抵銷**，我那個二分兩支都預設它是一個 scale ⇒ 作廢

### 收到的讀數（純讀，不必量）

- **旗標那一欄的來源**：`Settings::load`（`game_colliders.rs:34-41`）三支 —— ① root 底下有 `BepInEx/` ⇒ 讀那個安裝；② 否則 `gamefs::fallback_installation()`；③ 否則 `project_config()`，而那一支**把 `installed` 寫死成 `true`**（`:38`，注解寫了理由：沒有它裙子就沒有大腿碰撞）；`parse` 的預設本來就三個全 true（`:48`）。本專案 `Config/KKS_Colliders.cfg` **進版控、三個都明寫 true**，`Default Studio Settings = Off`。
- ⇒ **101 張全 true 是那份全局設定的值，由程式讀出來的，不是卡片的。**
- **而 `resolve` 只有在 Studio 那一支才看卡片的 overrides**（`:66-76`），而那一趟 `anim_clip` 是空的 ⇒ `clip_expression_bone_mode` 回 false ⇒ **卡片的 overrides 一條都沒被問過** ⇒ **那 101 行對卡片那一側什麼都沒說。**
- **它的正控**：`the_collider_flags_column_moves_with_both_of_its_inputs` —— 臨時 root 沒有外掛 ⇒ 全 false **而且卡片 overrides 救不回來**；有外掛 ＋ cfg 關掉兩個 ⇒ 那兩個關、第三個不關；**再斷言 `studio=false` 忽略卡片、`studio=true` 不忽略**，並寫明「**少了最後那一句這個正控本身是空的**」。
- **診斷補了 `FALLBACK installation=…`**（走的是哪一支印出來），以及 zero-radius 那幾行的 `colz`／`own_scale`／整條父鏈 ⇒ **world 的 z 欄非零而 `scale_z` 是 0 ⇒ 投影抵銷，不是 scale 被縮成 0**，而「兩者的修法完全不同」。

### 裁決

**(R1) 我派的那個正控按構造找不到樣本 —— 而它用純讀答掉是對的。** 我要的是「一張那個旗標應該為 false 的卡」，而卡片那一側在這條路上**從來沒被問到** ⇒ 那種卡不存在。**這是同一天第二次我派了一條在被測組態下不存在的臂**（另一次是 `SESSION_CACHE_REVISION` 的暖讀臂）⇒ 寫進 AGENTS：**派臂之前先讀那條路有沒有問到那個輸入**，問不到就用讀答。

**(R2) 它的替代形式是對的那一種，寫進 AGENTS。** 一個「這一欄恆為同一個值」的疑問，正控是**那一欄跟著它每一個真正的輸入動**，不是在樣本裡找反例；而**「它在該忽略的時候真的忽略」那一句是這個正控的非空性**——少了它，`studio` 那一支不管寫對寫錯都看不出來。

**(R3) 那 101 行的範圍要寫進 B2 的登記：它對卡片那一側什麼都沒說。** 旗標是全局設定 ⇒ B2 的疊圖與圖例**不可以說「這張卡的旗標」**；要說就說「這份安裝的設定」。而「卡片的 overrides 在非 Studio 的路上從來沒被問過」本身是一列：那是**按構造的**（`:66-76`），不是缺陷，而它讓「卡片能不能關掉某一類碰撞」在讀卡器裡**按構造不可達** —— 授權如此還是我們漏了，未讀。

**(R4) 我那個 `scale_z` 二分作廢 —— 兩支都預設它是一個 scale。** world 的 z 欄非零 ⇒ **投影抵銷**。那條潛伏**沒有消失，只是換了身分**：半徑只吃 `scale_z` 而端點過整個矩陣（`collide_particle_world` 刻意如此，B1 自己標過「不要把它整理成對稱的」）⇒ 要問的從「我們的 `lossyScale` 掉了嗎」變成「**原作的半徑是從哪一個量取的**」⇒ 去讀**那個值的另一個消費者**（KK 那一側），不是它的生產者。這一讀仍然排在 B2 之前，理由不變：它決定那 13 顆該不該畫。

**(R5) 順序不變：那一讀 → B2。** B2 的守門照 §B.4 ＋ 負控（沒有碰撞的卡什麼都不畫）＋ 差集上色 ＋ (R3) 的措辭。

## 一之二百八十三　R4 的前提是我抄錯的：我把它**兩支並列的判別式**抄成讀數（AGENTS 那條規矩的例子因此是假的，已就地改掉）；而兩側都讀完 ⇒ `scale_z==0` 那一列**關成忠實**，並帶回原作自己的 gizmo

### 前提更正（錯在我）

B1 在實測回來之前**並列**寫了兩支判別式：`colz` 也是 0 ⇒ scale 真的被歸零／`colz` 非零而 `scale_z` 是 0 ⇒ 投影抵銷。**我把後者抄成讀數**，據此作廢了一個二分並改了一整條裁決。實測選的是**前者**：world 矩陣的 z 欄長度**也是 0**，那顆骨自己的 `Tf.scale` 裡就有一個字面的 0，父鏈一路上去全是 1。

⇒ 一支登記的分支和一筆讀數**長得一模一樣**，而它連「推」都沒標（登記的分支本來就該讀起來像斷言）。而第一個代價是**一條寫錯例子的規矩**：我在 `1f632dda1` 寫下的「`scale_z` 可以是一個投影」那條，例子是假的 ⇒ **就地改掉**（一條規矩的例子錯了，傳得比一支錯的程式更遠），不只在帳上更正。

### 那一列關成「忠實」（兩側都讀完，三條腿）

1. **那個 0 是卡片授權的。** C031 的原始 `boneData`：`["cf_hit_head", [[[1.0, 0.0, 0.0], 1.0, [0,0,0], [0,0,0]]], 1]` —— **滿三個元素**，零寫在卡裡 ⇒ 它原本的候選（`abmx.rs:65-73` 的 `arr3` 把缺少的分量補 `0.0`，而 scale 的中性值是 1）**在這一筆上死**。那條潛伏**仍然獨立存在**（短陣列會把軸歸零），**沒有已知實例、分母未量** —— 不要折進這一列。
2. **原作也把它歸零**：`BoneModifier.cs:187` 逐分量相乘、沒有「0 當未設定」；`BoneModifierData.cs:91-93 IsEmpty()` 要三個都 ==1 才算空、`:63-70 HasScale()` 對 `[1,0,0]` 回 true ⇒ `CanApply` 放行 ⇒ 真的會套上。
3. **半徑取的量逐字相同**：`DynamicBoneCollider.cs:37` `m_Radius * Mathf.Abs(transform.lossyScale.z)`、`(m_Height - m_Radius) * 0.5f` —— 我們的 `reach`／`half` 就是它逐字的形狀 ⇒ `localScale.z = base.z × 0 = 0` ⇒ **原作那幾顆半徑也是 0、也什麼都不碰 ⇒ 忠實，沒有東西要修。**

順帶兩個 enum 從「我們的索引」升級成**讀來源的宣告**：`Direction` X=0/Y=1/Z=2、`Bound` Outside=0/Inside=1（同檔 `:6-16`）。

### 那一讀帶回的東西比守門值錢：原作自己有一個 gizmo（`:186-226`）

`if (!enabled) return;` → 顏色 `m_Bound == Outside ? yellow : magenta` → `radius = m_Radius * |lossyScale.z|`、`num = (m_Height - m_Radius) * 0.5` → `num <= 0` ⇒ 一顆線框球，否則兩顆，圓心 `m_Center` 沿 `m_Direction` ∓ `num`。

- ①**畫法是授權的**：**兩顆線框球，不是膠囊外框**，而 `ColliderRow` 的 `a`／`b`／`draw_radius`／`sphere` 正好是它要的四個量（`sphere` ＝ 它的 `num <= 0`）⇒ B2 不必再算幾何。
- ②**顏色按 `inside` 分**（黃／洋紅），組用線型或圖例 ⇒ 和差集上色不衝突。
- ③**我們沒有 `enabled` 欄位**（`BodyCollider` 只有六個欄位，`dbone.rs:509-516`）⇒ 原作會跳過關掉的碰撞體而我們不知道哪些關著 ⇒ **我們的疊圖會畫出原作會跳過的東西**，而那在畫面上長得像「我們多畫了一顆」。自己一列、分母未量。

旗標那一欄照 R1／R2 用讀答掉並寫成正控，實測 `FALLBACK installation=None project_cfg_exists=true` ⇒ 走 `project_config()` 那一支、值來自進版控的 `Config/KKS_Colliders.cfg`。

### 裁決

**(R1) 前提更正收下，而那個錯是我的。** 寫進 AGENTS，並**就地改掉**那條例子是假的規矩。

**(R2) `scale_z==0` 那一列關成「忠實」。** 三條腿都是讀數（卡片授權／原作套上／半徑取的量逐字相同），而**第三條腿正是我在 R4 裡要的那一讀**（去讀那個值的另一個消費者）—— 答案是逐字相同。

**(R3) `arr3` 補 `0.0` 那條潛伏不要折進關掉的那一列。** 沒有已知實例、分母未量 ⇒ 自己一條，而它的分母便宜：掃卡片的 `boneData` 裡有幾筆 scale 陣列**不滿三個元素**。

**(R4) B2 的畫法照原作的 gizmo，而守門跟著升級。** 從「骨骼偏移比對」升級成**四個量各自對上 gizmo 用的那一個**（`a`／`b`／`draw_radius`／`sphere`）—— **一個疊圖的守門要比對一個授權的畫法，不是比對我們自己算的幾何**；顏色按 `inside`、組用線型／圖例、差集上色不變。

**(R5) 缺 `enabled` 自己一列。** 它是「一整組 solver 真的在用的東西而儀器不會說」的鏡像：**原作有一個欄位我們沒帶，於是我們多說** ⇒ B2 的圖例要寫明「我們不知道哪些是關掉的」，而那一列的分母未量。

**(R6) B2 可以開了** —— 排在它前面的那一讀做完了，而它同時給了 B2 一個比原本更強的守門。

## 一之二百八十四　XML 那一刀：**身體那一半收斂到一個鍵、落地**；臉**不落**（值全對上而方向反，成因是一個 keyword 閘住的 pass ⇒ 未匹配的成分還在）。`_outline` 歸族是我的錯

`b6f88117e`（拍前登記）、`4fc708a8d`（判定）。程式**沒有提交**，草稿在 `F:\OpenKoikatsu\Saved\Tests\XmlFace1208\xml_cut_face.patch`，讀數在同目錄。樹與 DLL 已回 HEAD 並重建通過。

### 身體那一半：全部成立，而它收斂到一個鍵

- **值守門對上**：KKUTS 材質裡原本對得上的值**沒有一個被改壞**，原本不同、或以前從沒比過的鍵都對上了參考。
- c06／c07／c08 在底內（只有 c08 眼線差 0.018、底 0.009，**沒有候選，照實記**）。
- **7 張變近**（c01 104→56），**c03／c09 不動**，和登記一致。
- **集合差只剩 `_2nd_ShadeColor` 一個候選**（UE 配方 0.6 → XML 0.75）⇒ **單值臂只寫這一個鍵，就和全套 XML 逐值相同 ⇒ 它佔那一半的 100%**；而 **c03／c09 不動是因為卡片 ME 自己寫了這個鍵** ⇒ 我留著的那個「未解釋」格子**關了**。

### 臉那一半：值全對上，而畫面 7/7 離參考變遠

- 值都對上了，**每個材質只剩一個 `_outline` 不同**；而**參考那側的鍵其實是大寫 `_OUTLINE`、keyword `_OUTLINE_ON` 開著** ⇒ 標未判。**264-之八把它算進 XML 那一族是我的錯**，已在它的帳上更正。
- **只由臉造成的已改像素，7/7 張離參考變遠**（c01 24.9→29.8）。拆開：`_2nd_ShadeColor` 讓臉變近，XML 的其餘鍵讓臉變遠；**具體哪幾個鍵沒做分組臂**。

### (P) 組態（1879 個飽和像素）：按登記不判

⑤ 的 E 樹 patch **套不上 F 樹**；它在 HEAD 上造的「⑤ 等價」**沒對上 264-之二的錨點** ⇒ 按登記不判。未錨定的讀數：飽和像素 **1929 → 0**，胸部過曝白斑在裁圖上整個不見了。

### 它自己抓到的兩個錯

1. 登記裡寫的「**改前要逐位相同**」本身是錯的 —— 截圖跨啟動本來就不逐位相同，判准應該是噪聲底。（**這是同一天第二個「按構造會在正確實作上紅掉」的預先登記**，上一個是 §B.4 的 `flags.breast` 臂。）
2. 把 `_outline` 當成 XML 那一族 —— 那一句的來源是**我**。

### 裁決

**(R1) 身體那一半落地，單獨一刀。** 它是結案的那種：值守門乾淨、7 張變近、對照在底內、而**畫面功勞 100% 歸到一個鍵**。而提交要寫**兩列、分開**：
- **機制**：我們沒套 zipmod `manifest.xml` 的 `DefaultValue`（`MaterialAPI.cs:626-666`）⇒ 這一刀照來源補上，範圍是**身體**。
- **畫面**：在這 12 張卡的身體上，**那個效果 100% 是 `_2nd_ShadeColor`（0.6 → 0.75）**，而 **XML 其餘的身體鍵在這一族上是量到的 no-op** ⇒ 這一句**界定了這一刀的畫面主張**，不要讓它被讀成「補上 93 個預設讓畫面變好」。

**(R2) 臉不落，而能分開兩種解釋的那一讀是具名的：`_outline` / `_OUTLINE` / `_OUTLINE_ON`。** 照 12-08 那條（來源論證與量到的方向衝突 ⇒ 先問來源論證的範圍、取能分開兩者的那一筆、在那之前不落刀）。**而這一次「其餘都對上了」在值上成立、在成分上不成立**：`_OUTLINE_ON` 是一個 **keyword 閘住的 pass**，它不出現在任何一欄 uniform 的並排裡 ⇒ 臉那一格**仍有一個未匹配的成分**，方向依舊不可解讀。要讀的是：那兩個名字是不是同一個參數（只是大小寫）、`_OUTLINE_ON` 閘的是不是一個會畫在臉部像素上的 pass、而我們這側有沒有它。

**(R3) 臉的分組臂暫不做。** 它會去歸屬一個**可能不可解讀**的方向 ⇒ 兩種結果都不改變下一步。順序：`_outline` 那一讀 → 若臉那一格變成封閉的而方向仍然反 ⇒ **那時分組臂才有決策價值**。

**(R4) `_outline` 歸族是我的錯，寫進 AGENTS。** 一張並排表的鍵名是**我們這側**的拼法，而右欄是我們**拿我們的拼法去問**參考拿到的值 ⇒ 參考那側用另一個拼法或由 keyword 驅動時，那一列的「不同」可能是**我們問錯了名字** ⇒ 並排表要第三欄：**參考那側那個鍵的原文拼法與驅動它的 keyword**。

**(R5) (P) 不判是對的，而它要改成「等整合」。** ⑤ 在 E 樹、F 樹沒有它 ⇒ 這一格**按構造在 F 樹不可驗**（和「一個跨樹的刀序，前半是版控程式時後半量不了」同一族）。整合之後在同一棵樹上量，而那時要**連飽和一起歸屬**：全套 XML 與單鍵臂**各量一次飽和像素**，因為單值臂的 100% 是在**距離**那把尺上成立的，**飽和那把尺沒有被那個臂量過**。

**(R6) 眼線 `_rimV` 那一刀（R6 of 一之二百八十）仍然押在 XML 之後，由同一條線落。** 身體這一刀落了之後它就解開了。

## 一之二百八十五　補裁（`606b190ee` 的四條追加）：那張值守門的表**大小寫不分、把兩個鍵折成一列**（分母沒人數過）；而臉的 `raw` 這把尺**有系統性偏差**，方向和「變亮」對齊 ⇒ 臉改判在 `hp` 上

B 線的完整報告和我的裁決交叉。身體那一半的裁決不變（落地、兩列分開、100% 歸 `_2nd_ShadeColor`），而報告裡有四件改了或加強了我的裁。

### 新讀數

- **值守門的分母寫出來了**：12 張、三態分開數，比的鍵數**改前 36～50、改後 114，參考那側 160 或 167 個**；KKUTS 身體與臉：原本不同→相同 1～7 個、**從未比過→相同 64～82 個**、**原本相同→不同 0 個**。
- **而「仍然不同」那一列是比對腳本造成的**：每個材質恰好 1 個 `_outline`（我們 1、參考 0），而**參考那一欄的鍵其實是大寫 `_OUTLINE`**、keyword `_OUTLINE_ON` 開著 —— **腳本不分大小寫，把兩個比在了一起**。
- **單值臂的活性**：那一臂和全套在 head 視角差 **6567 個像素** ⇒ 環境變數確實傳到了讀卡器，**不是全套被拍了兩次**。
- **(H) 的改前臂對 HEAD**：區域 `raw` 在 **0.001** 內（同一個建置靠 `OK_ARM_NOXML` 切換，沒另建 HEAD）。
- **臉是第二次「值對上、畫面變遠」**（`_DetailMask` 是第一次），而共同點是**參考的臉整體比我們暗，凡是讓我們的臉變亮的改動都會量成變遠**；B 線明寫那只是線索、不是關掉守門的理由，能分開它的是「受光與陰影」那一格（未匹配）。
- **同一個單值臂把臉拆成兩半**：`_2nd_ShadeColor` 讓臉**變近**（c01 33→12），XML 的其餘鍵讓臉**變遠**（20→31）。
- **c06 的臉在 ⑤ 之下也換成 `KKUTSitem`**，R3 那 7 個分歧**只剩 `_outline`** ——（而這一筆來自那個**沒對上錨點**的「⑤ 等價」⇒ 標待整合後確認）。
- 反面臂（只套身體）：臉的分歧**原樣回來**（6／3／8 個）⇒ 那一臂有牙。

### 追加裁決

**(R7) 那張表大小寫不分，而它的分母沒有人數過 —— 落身體之前先數。** 我們 114 個鍵對參考 160／167 個，**有幾對只差大小寫**？那個數就是這張表有幾列可疑。一對 ⇒ 身體照裁落地，那一列標未判；多於一對 ⇒ **「原本相同→不同 0 個」那一句要在大小寫敏感之下重跑**才能進提交。這一讀是純讀、便宜，而它守的正是這一刀憑據的那一半（身體的**畫面**主張由單值臂獨立成立，不靠這張表）。

**(R8) 臉的 `raw` 不可用，臉改判在一把對全域亮度偏移免疫的尺上。** 兩把無關的刀在同一個區域上同方向 ⇒ 那是**那個區域的事**，不是兩把刀各自錯了；而那個未匹配的成分（受光）**方向和「變亮」對齊** ⇒ `raw` 在臉上有系統性偏差。⇒ 改用 `hp`（或扣掉逐區均值的 `raw`），**而先問手上那份 (H) 輸出有沒有臉區的 `hp`** —— 有就免費。
登記兩句，少一句就是換尺關守門：①**若 `hp` 也變遠，這一刀照樣有問題**；②新尺要帶活性（在一個已知會變的改動上張得開）。

**(R9) `_OUTLINE` 那一讀保留，而它降為第二順位。** 它是一個真的未匹配**成分**（keyword 閘住的 pass，不出現在任何一欄 uniform 裡），而 (R8) 的尺更便宜也更可能當場settle。順序：`hp` 重量 → 仍然變遠 ⇒ 讀 `_OUTLINE`／`_OUTLINE_ON` → 兩者都過了而還是變遠 ⇒ 分組臂才有決策價值。

**(R10) c06 的臉在 ⑤ 之下也換成 `KKUTSitem` ⇒ 我在一之二百八十 R4 開的那一列關掉**（它不是「⑤ 那一族的另一半」，⑤ 本來就涵蓋臉），**標待整合後確認** —— 那一筆來自沒對上錨點的等價物，而它是一個 shader 選擇的讀數、不是像素讀數，所以比 (P) 那幾個數穩健。

## 一之二百八十六　側線 B2 落地（`9aa0c0744`）：疊圖照原作 gizmo、兩側各帶三條反面臂。而 Q2 量出 `48+24=72` **是巧合**、`union=62/72` ⇒ **10 格空洞通過**；「畫在對的位置」仍未量 ⇒ **排在 A 之前**

`9aa0c0744`，8 檔、+609 行。兩個 UE Development 目標 Succeeded。

### 收到的讀數

- **Rust：授權 gizmo 的 oracle。** 把 `DynamicBoneCollider.cs:186-226`（KK）的公式**另抄一份**，和 `ColliderRow` 的四個量逐個對 —— **比較對象刻意不是 `PreparedCollision`**（產生它的那支程式，那個比較按構造空洞）。`cases=72 scale_detectable=48/72 axis_detectable=24/72 num_zero=18/72`；三條反面臂各 `EXIT=101`（半徑丟掉 scale／位移恆走 x 軸而不看 `m_Direction`／`num < 0` 取代 `num <= 0`）。
- **UE：`KKColliderOverlay`（新）＋ `BodyCollidersJson` ＋ Tick 一行。** 一顆或兩顆線框球（`num<=0` 一顆）、不畫膠囊外框、Outside 黃 Inside 洋紅、組用線寬分、差集只畫「下裝多出來的那 6 顆」。守門 `rows=12 drawn=11 dropped=1 zero_radius=1 bottom_extra=6 floor_once=1 legend=9`，`Result={Success}`。**斷言裡把 Unity→UE 轉換另寫一遍，並順手斷言它不是恆等（差 > 10 cm）**，否則那條守門按構造沒有牙；三條反面臂各 `Result={Fail}`、訊息指名自己那一側、**各自真的重編過（`compiled=1/1/3`）**。
- **Q1**：少的那一行是**差集裡重複的那一顆**（`ordinary_bottom cf_j_root`，和 `ordinary_other` 同一顆地板），**不是半徑 0 那一類** —— 解析與畫圖都不丟它們。而它接受那個理由：加了 `Dropped` 逐行列出掉出去的那幾行並寫原因、`zero_radius` 單獨一個數、**圖例明寫那一類在原作 gizmo 上什麼都看不見、而線段／點是我們加的**、守門斷言 `drawn + dropped == rows in`。
- **Q2**：**重疊，`48+24=72` 是巧合（量到的）** —— `scale*axis=16`、`scale*zero=12`、`axis*zero=0`、**`union=62/72`**，10 格三個都測不出；`axis*zero=0` 是**按構造的**（固定軸只在膠囊有長度時看得出來，而 `num==0` 正是它沒有長度的時候）⇒ 兩件各自斷言。名字換成 `scale_detectable`／`axis_detectable`／`num_zero`。
- **還開著的**：「畫在對的位置」沒量（§B.4 那條要一張載進讀卡器的卡，**這個 spec 答不了也沒宣稱答得了**）；`ENABLE_DRAW_DEBUG` 那一段只有「編得過」；讀卡器的勾選框不在這一刀（產品 UI 要進文字表）；`enabled` 欄位我們沒有 ⇒ 會畫出原作會跳過的碰撞體；短陣列那條潛伏沒有實例也沒有分母。

### 裁決

**(R1) 收下 `9aa0c0744`。** 三個形式是強的那一種，記下來當樣板：①**比較對象是一份獨立抄寫，不是產生那個值的程式**；②**順手斷言那個轉換不是恆等**（差 > 10 cm）—— 那是對守門自己的正控，少了它那條守門按構造沒有牙；③`compiled=1/1/3` 證明反面臂**真的重編過**（而不是「建置成功」）。

**(R2) Q2 的答案正是那條規矩的回報，而它多出一個要守的數。** `union=62/72` ⇒ **10 格三個性質都測不出 ⇒ 那 10 個 case 不管程式對不對都會過**。⇒ **把 `union` 斷言成下限（≥62）**：哪天有人改了產生 case 的方式而讓更多 case 變成三個都測不出，`cases=72 全過` 不會變，而 `union` 會掉。而 `axis*zero=0` 按構造那一條保持單獨斷言，不要和「量到是 0」混在一起。

**(R3) Q1 收下，而那條圖例是對的做法。** 「那一類在原作 gizmo 上什麼都看不見、而線段／點是我們加的」—— 那是**刻意偏離來源**，而它寫在圖例裡；少了那一句，下一個人會把那幾個點當成原作也會畫的東西。`drawn + dropped == rows in` 是那個計數的分母，收下。

**(R4) 「畫在對的位置」排在 A 之前，而它不用像素量。** 這一刀的存在理由就是讓碰撞位置變得可量 ⇒ **留著未量等於做了一個工具而沒有校準它**，而造出可測狀態的成本是一次讀卡器啟動。
⇒ 方法：**兩條獨立的路讀同一個世界座標** —— 疊圖**印出**它每顆球的圓心（不是從像素讀），而讀卡器的骨骼讀出給出那根骨的世界 transform（另一條路）⇒ 逐顆比。負臂：**拿掉 Unity→UE 轉換 ⇒ 必須差 > 10 cm**（那個數已經有了）。最後補一張截圖當 sanity，**而守門是那個數值比較，不是那張圖**。
⇒ 限制照規矩：`may-build` 先問、slot ≤20 分鐘、**測完立刻關掉讀卡器並 release**。

**(R5) `ENABLE_DRAW_DEBUG` 要寫明它在哪些組態下是 0。** Shipping 下疊圖**什麼都不畫** ⇒ 這是一個開發工具，不是產品功能 ⇒ ①在提交訊息／注解寫明，否則下一個人會把「套件裡疊圖沒反應」回報成缺陷；②**打包後的 smoke 不可以斷言疊圖**（那會變成一條在 checkout 裡永遠綠、在套件裡永遠紅的守門）。

**(R6) 那之後照原順序開 A。** 兩條潛伏（缺 `enabled`、短陣列）留在帳上，分母各自未量；短陣列那一條的分母我已經寫過怎麼取（掃卡片的 `boneData` 裡有幾筆 scale 陣列不滿三個元素），順手就能做，但不擋 A。

## 一之二百八十七　XML 身體落地（`ff393aefb`）。R7 **把我那條規矩改掉了**（不分大小寫不是缺陷，它描述「我們送了什麼」）；而它順手找到一條**有行為影響**的非決定性（`_LineColor`／`_linecolor` 兩個鍵）⇒ 臉的結論要先過一個閘門；R9 把臉的成分關閉 ⇒ 分組臂現在有決策價值

`3e6b568a2`（帳本）、**`ff393aefb`（身體落地）**。提交裡機制與畫面兩列分開、畫面那列寫明 100% 是 `_2nd_ShadeColor`、其餘身體鍵是量到的 no-op、c08 的 0.018 照實單列。臉扣住。

### 收到的讀數

- **R1**：`cargo test` 654 passed（653 ＋ 新的一條）；反面臂 `FAILED EXIT 101`；`--no-default-features` EXIT 0；UE 兩個目標重新連結；`ok_cards verify --sample 10` 11 張 0 失敗、**沒有任何 `okLt me-shader-defaults`**；DLL 已和 HEAD 一致。
  - 而它自報：**第一次做那條臂時用 PowerShell 字串替換，那一段根本沒被換掉** ⇒ 那一趟作廢、改逐行編輯重做。
- **R7 大小寫分母**：改後每個材質只差大小寫的只有 **1 對**（`_outline~_OUTLINE`）；**改前 10～19 對**（Forge 來源材質的鍵是小寫，`_highcolor_power` 對 `_HighColor_Power`）⇒ 大於一對 ⇒ 用大小寫敏感重跑：KKUTS「原本相同 → 不同」**仍是 0**、「仍然不同」**0**。
  - **而兩種比法回答的問題不同，它兩個都記**：我們的 UE 把值放進 `TMap<FString>`（`KKRuntimeSharedMaterial.cpp:326`）、**不分大小寫** ⇒ 「不分大小寫」描述的是**我們實際送了什麼**；「分大小寫」描述的是**原作的 KKUTS 會不會讀到它**。
- **新立一列**：**我們每個材質同時帶著 `_LineColor` 和 `_linecolor`**，身體上**兩個值不同**（alpha 0.251 對 0.125，c12 0.502）；Rust `HashMap` 順序每次執行都變、UE 不分大小寫 ⇒ **誰贏取決於順序** ⇒ 身體的 `_LineColor` 可能每次開卡都不一樣。**沒量。** 而 264-之九 集合差裡那一行 `_LineColor` 就是這個翻轉，**已撤回**；參考那側沒有這個 uniform，所以不影響值守門。
- **R8 臉改用 `hp`**：尺的活性 —— 身體 XML 在同一個區域讓 `hp` 動了 **−2.1～−2.7** ⇒ 張得開。臉：**5 張超出底變遠**（c01 +0.110、c02 +0.105、c04 +0.164、c05 +0.042、c11 +0.042），c10／c12／c03／c09 在底內，**0 張變近**。它照實說**這份 `hp` 在 264-之十 那一趟的表裡已經印出來了，所以那兩句判准是事後寫的、不是拍前登記**。
- **R9 `_OUTLINE` 三讀（只讀宣告與綁定表）**：①**不是同一個參數** —— KKUTS 的 `_OUTLINE` 是 `KeywordEnum(NML,POS)`，我們的小寫 `_outline` 來自 Forge 來源材質，KKUTS 的屬性表裡**沒有**小寫那一個；②`_OUTLINE_ON` 在 KKUTS **四個 pass、46 個子程式裡一個都不閘**（Forge toggle 留下的 keyword，c07／c08 的參考也帶著它）；③我們有 KKUTS 的 OUTLINE 程式，**寬度兩側都是 0**（參考 9/9 讀到 0、我們取配方預設 0），而 `_OUTLINE` **不在任何 uniform 表裡** ⇒ 就算撞名也送不進程式。⇒ **成分上封閉。**
- **R6 落不了**：F 樹的 `_rimV` 查找（`accessories.rs:323-335`）只在 KKS `default.xml` 讀得到之後才走到，**KK 樹在 `:321` 就回 `(true, None)`** ⇒ 只補 KK 的 bundle 名**按構造是 no-op**；它依賴 `6ac052473` 的主體（逐代讀 ME 清單，11 列會翻、5 列扣住）= A 線一整刀 ⇒ 屬於整合。參考值（0.75／0.5）留在帳上。

### 裁決

**(R1) 收下 `ff393aefb`。** 憑據齊：654 passed、臂 101、`--no-default-features` 0、兩個 UE 目標、`verify` 11 張 0 失敗且**沒有 `okLt me-shader-defaults`**（那一句是「一個新查詢在既有資產上必須是可選的」那條的守門，收下）。

**(R2) R7 把我那條規矩改掉了，而它是對的 —— 就地改。** 我寫的「鍵名比對一律大小寫敏感」是**錯的處方**：**比對的大小寫政策要和那個值最後落進的容器一致**，而這裡兩種比法回答兩個不同的問題、**兩個都要記**。而分母那一半成立而且值錢：改前 **10～19 對**，所以當時不重跑就是把一張可疑的表當成讀數。

**(R3) `_LineColor` 那一列是這個族群裡第一個有行為影響的非決定性 —— 而它是臉那個結論的閘門。** 今早 `prefab_node_names` 的兩個消費者都用 `.contains()` ⇒ 順序不改答案；**這一個會改**。⇒ 量它：N 次開卡讀**最後的值**，身體與**臉各一份**（臉有沒有同樣的兩個鍵、值一不一樣，沒人讀過）。
⇒ **而它同時是每一個開卡比對的噪聲來源** ⇒ 連著問一句：**那幾個底是跨啟動量的還是同一啟動量的**。跨啟動 ⇒ 這個抖動已經在底裡、R8 的結論不動；**同一啟動 ⇒ 不在**，而「5 張超出底」要重讀。**這一問排在分組臂之前**，因為它決定分組臂的底能不能用。

**(R4) 集合差裡那一列是 RNG，寫進 AGENTS。** 差集要在同一組態**重跑兩次、只留兩次都出現的那幾列**。而那一輪真正的結論（100% 歸 `_2nd_ShadeColor`）**不受影響**，因為它由單值臂獨立成立 —— 這正是為什麼那一輪我要單值臂而不是只要差集。

**(R5) R8：`hp` 也變遠 ⇒ 那條「尺有偏差」的解釋救不了這一刀 —— 而那正是登記句①的用處。** 兩把尺同方向、而新尺的活性有證（身體 −2.1～−2.7）⇒ **臉那一刀在成分封閉之後仍然有問題**。判准事後寫這件事它照實說了，而結論站得住的理由是**方向在兩把尺上一致 ＋ 新尺張得開**，不是那兩句判准。

**(R6) R9 把臉的成分關閉了，三讀都是讀數 ⇒ 分組臂現在有決策價值 ⇒ 做。** 條件兩個：①帶它自己提的一致性檢查（**兩臂合計對不對得上全套** —— 對不上 ⇒ 有交互作用，那本身是一筆讀數）；②**每一臂在同一組態跑兩次**（照 R4 與 R3，否則一列 RNG 會被當成一個效果）。順序在 (R3) 那一問之後。

**(R7) R6 不單獨落 —— 它跟著 A 線那一刀落，在有那一刀的那棵樹。** 它在 F 樹按構造是 no-op，而**讓它第一次生效的正是 A 線那一刀** ⇒ 現在落它，等於造一個效果在別人提交時才出現、而且會被歸給別人的改動。參考值（0.75／0.5）留在帳上，整合時由誰落都要帶「眼線那一側的畫面效果未量」。

**(R8) 那條沒響的臂寫進 AGENTS。** 一條該響而沒響的臂有兩個長得一樣的原因：斷言守不住那個性質，或**那個壞狀態從來沒被造出來** ⇒ 先用 diff／行號證明編輯套上了，再談斷言。

## 一之二百八十八　側線位置校準做完（`713fba634`）：38 顆最差 **0.0036 cm**、負控 **71.6 cm**。而它第一版量錯的那個量是這一輪最值錢的一筆；洋红那一半在畫面上從來沒走到 ⇒ 先問分母，再開 A

`713fba634`。讀卡器已關、slot1 已 release。

### 收到的讀數

- **R4 位置校準（兩條獨立的路，不用像素）**：疊圖那一條（Unity → `UnityToActorLocal` → actor transform）與姿勢那一條（`UPoseableMeshComponent::GetBoneTransform`，**不經那個轉換**）。
  `compared=38 no_ue_bone=0 of 38 worst_d_bone_cm=0.0036 worst=cf_hit_thigh02_R`；負控 `min_d_raw_cm=71.646 over=36 at_origin=2`。`no_ue_bone=0 of 38` ⇒ **那個分母沒有洞**。sanity 圖拍了，而**守門是那個數值比較**。
- **而它第一版量錯了量**：先拿**球心**對骨位置 ⇒ `worst_d_cm=10001`，而那是**地板那顆**（半徑 100 m 的球、圓心 100 m 下方 —— 一個平面就是這樣做出來的）⇒ 它把**授權的 `center` 偏移**放進了比較裡；兩條路真正共有的是**骨自己的原點**。
- **負控的彙總也要分母**：`cf_j_root` 在 Unity 原點上 ⇒ 那個轉換對它是**不動點** ⇒ `d_raw=0` 不是負控失敗；第一版印的 `best_d_raw_cm=0.000` **讀起來就是「負控壞了」** ⇒ 改成 `over=36 at_origin=2`。
- **R2**：`union >= 62` 加了，**而它沒有自己的反面臂**（量到的：把格子變大先撞 `cases==72`，96 對 72；壓小可測比例先撞另外三個下限）⇒ 注解寫明它被那三條蘊含，**留著的理由是人**（下一個改格子的人會把 `cases` 一起改掉）。
- **R5**：`ENABLE_DRAW_DEBUG` 在 Shipping／Test 是 0 ⇒ 注解寫明這是開發工具、打包 smoke 不可以斷言疊圖；這一刀沒有加那種斷言。
- **它順手自己踩了一次「舊二進位」**：spec 的 format 參數多塞一個三元組 ⇒ editor 目標 `error C7595` 紅了，**而同一趟後面的 automation 照樣印 `Result={Success}`** —— 那是上一次建好的 DLL 跑的；修好重建（`compiled=1`）後才是真的綠。
- **還開著的**：C001 **一顆 `inside` 碰撞體都沒有** ⇒ **洋红那一半在畫面上沒走到**，只有 spec 的斷言；只量了一張卡、一個姿勢；圖例和左側面板重疊（除錯輸出，沒修）。

### 裁決

**(R1) 收下 `713fba634`，而「畫在對的位置」這一列結了。** 兩條路的差 0.0036 cm、負控在能發火的 36 顆上 71.6 cm、`no_ue_bone=0 of 38` 把分母的洞關掉 ⇒ 這是這一刀存在的理由，現在它被量到了。而範圍要寫明：**一張卡、一個姿勢**。

**(R2) 它第一版量錯的那個量寫進 AGENTS —— 這是這一輪最值錢的一筆。** 兩條路比對要比**真正共有**的那個量（這裡是骨原點，而球心 ＝ 它 ＋ 授權偏移）；而**一個大到不合理的差（100 m）第一候選是比較對象，不是資料** —— 一個真的位置缺陷不會差一百公尺，而那個數字看起來正是「我們錯得很厲害」。

**(R3) 負控的不動點也寫進 AGENTS。** **一個轉換的不動點，在負控上長得和「負控沒有效果」一模一樣** ⇒ 負控報 `over=N at_fixed_point=M`、極值只在能發火的那一組上取、不動點要指名。它第一版那個 `best_d_raw_cm=0.000` 正是這個形狀。

**(R4) `union >= 62` 收下，而那個分辨值得記：「守不住任何新東西」不等於「空洞」。** 它被另外三條蘊含、注解寫明、留著的理由是**人**。做法入帳：這種斷言的注解要寫**被哪幾條蘊含、為什麼還留著**；寫不出來的刪掉。

**(R5) 「建置紅而同一趟的 automation 綠」寫進 AGENTS。** 和「一個沒有重編的建置會回報成功」同一族，**而這一次那個綠就印在那個紅的下面幾行** ⇒ 跑測試之前斷言建置那一步的結束碼，或要求 `compiled=` 非零；一份同時含「建置紅」與「測試綠」的 log，那個綠一律不算。

**(R6) 洋红那一半：先問分母，而那個分母在手上那條路上就能取。** C001 沒有 `inside` 碰撞體 ⇒ 那一支在畫面上從來沒走到過，只有 spec 用的資料。⇒ **拿 B1 那份 101 張真卡的讀再印一欄：有幾張卡有任何 `inside` 碰撞體**（`Bound Outside=0/Inside=1` 已經讀過宣告，那一欄就在 `ColliderRow` 裡）。
- 非零 ⇒ 挑一張，那一支就走得到，補一次。
- **0/101 ⇒ 明寫「這一支在今天的資料上不可達，spec 的斷言是唯一的憑據」** —— 那是一個有界的殘餘，不是「沒測」。
這一步是一個數字、便宜，做完就開 A。

**(R7) 圖例和面板重疊：除錯輸出，不修，而要記一行** —— 否則下一個人會把它回報成缺陷（和「判成不是缺陷時要附預期」同一條）。

**(R8) 那之後照原順序開 A。** 兩條潛伏（缺 `enabled`、短陣列）留在帳上、分母各自未量，不擋 A。

## 一之二百八十九　B2 結清（`874fdcc7e`）：洋红那一支 `0/101`，而那個 0 **在 OK 卡那條路上是真的、在來源那一側未讀**（兩個成因長得一樣）。而 J.2 量到**三個寫入者** ⇒ **A1 的範圍（計畫寫「兩處」）不夠**

`874fdcc7e`，3 檔、+97 行。

### 收到的讀數

- **R6 分母**：`read=101 open_failed=0 cards_with_inside=0/101 inside_rows=0`；活性與前一趟**逐字相同**（`zero_native=0/101 nonfinite=0 zero_draw_radius=114 spheres=808 capsules=3131 distinct_native_bones=24`）⇒ 101 張、3939 行裡沒有一顆 Inside。
- **而查那一欄的讀法時，它第三次踩到同一個形狀**：`inside` 在 report 那一層有正控，解析 `m_Bound`（`dbone.rs:649`）那一層沒有 ⇒ 加了 `m_bound_seen`／`m_bound_inside`，量到 `m_bound_seen=0`，**看起來正是「我們沒讀到那個鍵」**；再一讀：`OK_DBKEYS` 的鍵名 dump **一行都沒印**，而同一趟報了 39 顆碰撞體 ⇒ **`parse_colliders` 在這條路上根本沒跑**（OK 卡重放錄好的 `BodyColliderSet`）⇒ **那個 0 是儀器不在那條路上**。診斷補了一行 `NOTE` 讓那個 0 自己說它是哪一種；**「原作卡那一側有沒有人宣告 Inside」未讀**（要帶遊戲開原作卡）。
- **R7**：圖例重疊的注解寫在 `AddOnScreenDebugMessage` 旁邊（不只寫在文檔裡），附辨認方法。
- **J.1**：`package_studio_release.lua` 裡 `SourceGrade` **0 筆**（它收散檔），`.uasset` 走 cook、`DefaultGame.ini:28` 有 `+DirectoriesToAlwaysCook=(Path="/Game/OKStudio/Post/SourceGrade3")`、目錄裡確實有 `M_SourceGrade32.uasset` ⇒ **「在清單裡」讀到了，「在 pak 裡」沒量。**
- **J.2：關不掉。** `OKSceneDocument.cpp:2458-2461` 的注解已寫明 null／zero 的 LUT **清不掉** volume 先前那一張（`IF_PP` 拒絕 null、`LerpTo(...,0)` 留著先前的 blend）⇒ 要換成 **identity LUT**（Studio 已有 `OKStudioIdentityGradeLut()`）。範圍是讀卡器這條路上的**三個寫入者**，都無條件寫同一張 `KKSDefaultSaturationLUT16.png`：`KKPreviewActor.cpp:13316`、`:13397`（已有 `OK_NO_LUT=1` 逃生口，那個 `else` 分支**未讀**）、`KKRuntimeDisplayProfile.cpp:58`。

### 裁決

**(R1) 收下 `874fdcc7e`，B2 這一條結清。**

**(R2) 那個 0 要分成兩句寫，而第二句是一條可能的缺陷。** **在 OK 卡那條路上 0 是真的讀數** —— 那正是送到 solver 的東西 ⇒ 洋红那一支對 OK 卡不可達、spec 的斷言是唯一憑據、**有界的殘餘**。**而「原作卡那一側有沒有人宣告 Inside」未讀** ⇒ 原作有而我們 0 ⇒ 那個 0 就是一條**轉卡丟資料**的缺陷，不是「不存在」—— 兩個成因在 `0/101` 這個數字上長得一模一樣。
⇒ 那一讀便宜而且分得開：**帶遊戲開一張原作卡，讀 `m_bound_seen`／`m_bound_inside`**（那條路上解析真的會跑）。**一張卡、一個數字，不管結果都接著開 A** —— `m_bound_seen>0 且 inside=0` ⇒ 不存在確認、這一列關；`inside>0` ⇒ 新立一列（轉卡丟資料），而它不擋 A。

**(R3) 第三個形狀寫進 AGENTS。** 儀器裝在對的檔案、對的函式，**而這條路跳過了那一層**（OK 卡重放紀錄、不重新解析）⇒ 這個專案按構造會一再發作；抓到它的照舊是同一份輸出裡另一個已知非零的量（39 顆碰撞體對 0 行鍵名）。

**(R4) J.2 把 A1 的範圍改掉了 —— 計畫寫「兩處」，量到是三個寫入者。** A1 自己宣告的目的就是「把兩處合成一條路」，而照兩處落刀**那個目的沒達成**；漏掉的第三處會在 **A2**（UI 那一刀）上表現成「選了濾鏡有時不生效」，**並被歸給 A2**。
⇒ **A1 的範圍改成三個寫入者**，而 A.4 那條反面臂改成**一個寫入者一條**（計畫原本只有 `PreserveWorld` 那一支）—— 少一條，A1 只證明了被接上的那幾處。

**(R5) `:13397` 的 `else` 分支未讀 ⇒ A1 落刀前讀它。** 它是現有的 `OK_NO_LUT=1` 逃生口 ⇒ 兩種可能都要答：它是**第四條路**，或它正是 identity LUT 那個修法的樣板。

**(R6) A2 的登記多一個同族的陷阱。** 計畫已經寫了「**強度 0 ≠ 沒有濾鏡**」（`OKStudioGrade.cpp:104`），而 J.2 給了第二個：**null／zero 的 LUT 清不掉先前那一張** ⇒ 「無」要實作成 **identity LUT**。兩個是同一族：**照字面寫出來的那個實作是一個 no-op**，而 no-op 在畫面上和「改了沒用」長得一樣 ⇒ A2 的守門要有一張「無」vs「原作預設」**mean 明顯超過噪聲底**（計畫已登記），那一條正是這兩個陷阱的判別式。

**(R7) 順序：那一讀（一張卡、一個數字）→ A1（三個寫入者）→ A2 → A3。** A3 仍押在 A.5 那一問（Studio `filters` 的 LUT 格式）之後，而它的形狀照 §H.1（1024×32 strip LUT ＋ `M_SourceGrade32`，不是 UE 的 `ColorGradingLUT` 圖集）。J.1 那一格（pak 裡在不在）留著未量，不擋 A1／A2。

## 一之二百九十　`_LineColor` **在產品那條路上是決定的**（我那條規矩的例子是假的，已就地改）；底都是跨啟動量的 ⇒ R8 不必重讀；分組臂把衝突收窄到 **12 個鍵、沒有交互作用** ⇒ 再切之前先讀宣告

`0742edf6e`。樹與 DLL 已回 HEAD 重建，兩個目標 Succeeded。

### 收到的讀數

- **R3 `_LineColor`：沒跑 N 次開卡，兩個讀就答了。**
  - **底**：R8 用的兩個底（`R5_Before1`／`R5_Before2`、`DM_H_After`／`XF_Before`）**都是跨啟動量的**，這一輪分組臂的底也是 ⇒ **就算它會抖，抖動已經在底裡，R8 不必重讀。**
  - **它在產品那條路上不抖**：材質 JSON 由 `json!` 產生（`ffi.rs:2512`）；`Cargo.lock` 裡 serde_json **沒有 indexmap** ⇒ `preserve_order` 沒開 ⇒ Map 底層是 **BTreeMap、按位元序排** ⇒ `_LineColor` 固定排在 `_linecolor` 前面；UE 的 `FJsonObject` 也是不分大小寫的 TMap、後出現的蓋掉前面的 ⇒ **UE 固定拿到 `_linecolor`**。
  - **「順序每次不同」是它的臨時儀器**直接迭代 `HashMap` 印出來的 ⇒ 它已更正，並要我把轉進 AGENTS 的那一條一起改。
  - **誰讀它**：KKUTS 與 ForgeSkin 的 forward 與描邊 uniform 表裡**都沒有** `_LineColor`，只有頭髮描邊、Emission、Studio 那幾支會讀。
  - **剩下立案、未量**：Rust 的 `line_color` 欄位那條路（`unity.rs:617`，完全同名優先）取到 `_LineColor`（alpha 0.251），JSON 那條路取到 `_linecolor`（0.125）⇒ **兩條路各自決定，而值不同。**
- **R6 分組臂**：a ＝ XML 值和我們 KKUTS 配方預設不同的 **12** 個鍵，b ＝ 其餘 **81**，CLI 讀回 12＋81＝93。拍法：HEAD 同一個建置，改前／全套／a／b **四臂各兩次啟動**、7 張卡 head 視角、共 8 趟（一趟 `FG_Base1` c12 相機報 stale、結束碼 1 ⇒ **已用同一個建置補拍**）。
  - `hp`（效果對改前）：c01 全套 +0.104／a +0.096／b +0.003（底 0.009）；c02 +0.145／+0.128／+0.033（底 0.032）；c04 +0.161／+0.158／+0.003；c05 +0.041／+0.039／+0.004；c10 +0.035／+0.035／−0.001；c11 +0.043／+0.045／0.000；c12 三臂都在底內。`raw` 同形，**a 佔全套的 94～100%**。
  - **一致性檢查：a＋b 對全套 7/7 在底內 ⇒ 沒有量到交互作用。** b 組 6/7 在底內、c02 貼著底，**不認領**。
  - ⇒ **衝突收窄到 12 個鍵**：參考讀到的就是 XML 的值，而我們換成 XML 的值之後臉**反而離參考變遠**；`_2nd_ShadeColor` 在臉上是**變近**的 ⇒ 變遠在其餘 **11** 個裡。

### 裁決

**(R1) 我那條規矩的例子是假的 —— 已就地改，而新的形狀比原來值錢。** 保留的是：**不分大小寫的容器會丟掉一個鍵，所以「我們送了兩個」要問「哪一個贏」，而那是讀數不是推論**；加上一條新的：**一個為了量順序而建的儀器，自己走了一個無序的容器** ⇒ 它報的是一個**不存在的非決定性**（和「一個為某個屬性而建的儀器可以對那個屬性恆為 0」同一族）。而真正留下來的那一列是：**UE 固定拿到 `_linecolor`（0.125），Rust 的 `line_color` 取到 `_LineColor`（0.251）** ⇒ 兩條路各自決定、值不同，立案未量，影響有界。

**(R2) 底都是跨啟動的 ⇒ R8 不必重讀。** 那一問的收益是**移除工作**，不是增加工作 —— 便宜的閘門問題該有這個結果。

**(R3) 分組臂收下，三個形式都對。** a 佔 94～100%；**一致性檢查 a＋b 對全套 7/7 在底內**（那一條是我要的，它答了，而且答的是「沒有量到交互作用」而不是「沒有交互作用」）；b 組 c02 貼著底**不認領**。stale 那一趟**作廢補拍、同一個建置** —— 結束碼 1 ＋ 相機報 stale 的那一趟一律作廢，那是對的處置。

**(R4) 再切之前先讀那 11 個鍵的宣告 —— 二分法只告訴你「是哪幾個」，宣告可能一次說「為什麼」。** 那個衝突的形狀是「參考宣告的值套上去，臉反而變遠」，**而同一天已經量到一個現成的機制**：`_CustomAmbient` 是 **type 0 ＋ `[Gamma]`**，宣告的 `0.6667` 在我們的管線裡變成 `0.40198` ⇒ 若那 11 個裡有 `[Gamma]` 標記的顏色，**「套上參考宣告的值」其實套了另一個值**。
⇒ 要讀三欄：**型別**、**`[Gamma]` 標記**、**哪一個 uniform 表真的讀它**（照 `_rimV`：綁定不等於 shader 讀它，而**一個沒有任何表讀的鍵按構造不可能是成因** ⇒ 免費的縮小）。純讀，可能一次解釋全部。

**(R5) 一個候選已經被手上的守門免費排除，寫下來。** 「我們套 XML 預設的順序把卡片自己的 ME 值蓋掉了」是一個很自然的候選（原作在換 shader 時套，我們若套在讀卡片 ME 之後就會蓋掉）—— **而值守門的「原本相同 → 不同 0 個」按構造排除了它**。不寫下來，它會被重新提一次。

**(R6) 那一讀之後再切，而切法由它決定。** 它提的 `_ShadowExtend` 單獨一臂 ＋ 其餘 10 個一臂**形狀對**，但分組要由 (R4) 的三欄決定（例如把 `[Gamma]` 那一族放一臂），不要按值的大小猜。

**(R7) 臉那一刀在這之前不落。** 現在的狀態是：值對上、成分封閉（`_OUTLINE` 三讀）、兩把尺同方向變遠、衝突收窄到 11 個鍵、順序那個候選已排除 —— **那是一個定位得很好的未解，不是一個可以落的刀。**

## 一之二百九十一　那三欄讀完了：**`[Gamma]` 在這 12 個鍵上按構造排除、而「沒有表讀」一個鍵都縮不掉**。切法改成「2 個 Color」對「10 個純量」（兩臂的和**正好等於 a**）；而我 R8 那句「對全域亮度偏移免疫」是錯的分寸

`cc9b7694f`。

### 收到的讀數（純讀，宣告讀 z1／z2 兩份 KKUTS bundle、兩份逐項相同）

- **型別**：**2 個 Color**（`_1st_ShadeColor`、`_2nd_ShadeColor`），**10 個 Range／Toggle Float**。
- **`[Gamma]`：0/12**；整個 KKUTS 的 160 個屬性也是 **0**。尺是活的（flags 那一欄讀得到 `1` 9 個、`16` 3 個），**正控**：同一支腳本讀 KK 的 `xukmi/EyeWPlus` 讀到 **3/6**（`_Color`、`_shadowcolor`、`_CustomAmbient`），和帳上一致 ⇒ **「套上參考宣告的值、實際卻是另一個值」這個機制在這 12 個鍵上按構造不成立。**
- **我們這側的轉換**：`KKRuntimeSharedMaterial.cpp:101` 是 `V.Gamma = P.Gamma || P.Type==0` ⇒ 那兩個 Color 會做 sRGB→linear、10 個純量不轉；參考 texinfo 寫 `colorSpace Linear`，Unity 在線性空間同樣會轉 Color 屬性 ⇒ **兩側應該一致（推論，沒量）**。
- **哪張表讀**：**12/12 都在 forward 程式 `KKUTSProgram.inl` 裡取得到對應的 cb0 分量**（`_ShadowExtend` 是 `cb0[79].z`，用在 `mad(cb0[79].z,-1.2,1)`）；描邊程式**一個都不讀** ⇒ **「沒有表讀 ⇒ 不可能是成因」這一刀，一個鍵都縮不掉。**
- **而它自己補了限制**：`_rimV` 也是被讀到的（`cb0[55].y`），而它的單值臂不動畫面 ⇒ **「被讀到」也不等於進得了畫面**，被別的項乘成 0 的情況這一讀分不出來。
- **R5 寫下來了**，而且兩種比法都是 0。
- **它這輪兩個錯，都在用之前作廢了**：①第一版去 `m_Attributes` 找 `[Gamma]`，而 Unity 放在 `m_Flags` 的 32 位 ⇒ 那把尺按構造恆為 0（**而帳上 16273 行本來就寫著 flags 32**）；②把偏移換成暫存器時用 PowerShell 的 `[int]`，它是四捨五入（`236/16=14.75` → 15）⇒ 三個鍵報 `hits=0`，改 floor 重算。

### 裁決

**(R1) 那一讀是否證式的，而它是對的那種否證 —— 收下。** 帶活性（flags 其他值）、帶正控（`EyeWPlus` 3/6 對上帳本）、兩份 bundle 逐項相同 ⇒ **`[Gamma]` 這個候選死**；而「沒有表讀 ⇒ 不可能是成因」那一刀**縮不掉任何鍵**，照實記。它自己補的 `_rimV` 限制（被讀到 ≠ 進得了畫面）正是這一讀的邊界，那一句要留在帳上。

**(R2) 切法改一下：「2 個 Color」對「10 個純量」，不是「`_1st_ShadeColor` 對 10 個純量」。** 理由是**和的封閉性**：a ＝ 2 Color ＋ 10 純量 ⇒ 兩臂**正好等於 a**，一致性檢查在**同一趟**裡成立；而照它提的切法，`_2nd_ShadeColor` 不在任何一臂裡，它的臉效果（變近）來自**另一趟**（264-之十）⇒ 那個和要跨趟拼，而跨趟的項不可以直接相加（底、相位、對位都不同）。
⇒ 而**下一刀是免費的**：Color 那一臂若變遠 ⇒ 因為已知 `_2nd` 單獨是變近的，**`_1st_ShadeColor` 就是它**，不必再切；Color 那一臂在底內 ⇒ 變遠在 10 個純量裡，再二分。

**(R3) 而結論的寫法要照 `_rimV` 那個限制。** 一臂沒動**不代表那幾個鍵是對的**，只代表**它們在這個組態下不進畫面** ⇒ 結論寫「**變遠落在這幾個鍵上**」，不要寫「其餘那幾個是對的」。

**(R4) 我 R8 那句「對全域亮度偏移免疫」是錯的分寸 —— 已就地改。** 臉那一格未匹配的成分**不是一個亮度偏移，是整套光**（讀卡器用捏人 trilight；參考拍在 CharaStudio ＋ Skybox 1.5、光固定在場景裡）⇒ **方向不同會改變明暗梯度，而梯度正是局部對比量的東西** ⇒ `hp` 躲開的只是偏移那一半，**對光的方向不免疫**。
⇒ 後果分兩層：**(a) 二分法照做** —— 它定位的是「我們這一刀改了什麼」，那個用途不受光的影響；**(b) 而「變遠 ⇒ 這一刀錯」在光匹配之前仍然不安全** ⇒ 臉那一格的**結案**要那個成分被匹配，而那一筆（餵同一組光、搬對照不改產品）早就在帳上。

**(R5) 兩個自己的錯都寫進 AGENTS。** ①**PowerShell 的 `[int]` 是四捨五入不是截斷** ⇒ 算索引／偏移一律 `[Math]::Floor()`，而它偏掉的症狀是「那幾筆查不到」—— 和「那個東西不存在」長得一樣（這是 PowerShell 那一族的第三個成員）；②**一個已經寫在帳上的事實不會自己走到需要它的那一行** ⇒ 建一把尺之前拿那個欄位名在帳上搜一次（搜 `m_Flags`／`Gamma` 就會命中 16273 行），而那把尺要帶正控 —— 這一筆正是靠正控才知道第二版的尺是活的。

**(R6) 臉那一刀仍然不落（R7 不變）。**

## 一之二百九十二　A1 落地（`f77879c01`）：而**我 R4 裁的「三個寫入者」數出來是兩個** —— 那條規矩在「少」的方向響了一次，而它產出一句**範圍**：讀卡器面板選的濾鏡**按構造到不了街區、1 對 1 與 Studio**

`f77879c01`（A1）、`ecc0cc05c`（R6 那個 `m_Bound` 儀器）。

### 收到的讀數

- **改了什麼**：新增 `AKKPreviewActor::ApplyDisplayFilter(FPostProcessSettings&, LutPath, Intensity)` 與 `DefaultDisplayFilterPath()`，`SetupStudioView` 兩支都走它。簽名吃 `FPostProcessSettings&` ⇒ 每個呼叫點寫的還是它原本那一個物件、**逐位元不變**；「走遍每一個 post process」留給 A2。
- **一個明寫的行為差**：`OK_NO_LUT=1` 原本只裝在一般那一支，現在**兩支都靜** —— **那個不對稱正是這一刀存在的理由**。
- **範圍：我 R4 裁的「三個寫入者」數出來是兩個，它已就地更正 §J.2。** 全樹 4 個寫入者（`KKPreviewActor.cpp` 2→1、`KKRuntimeDisplayProfile.cpp`、`OKSceneDocument.cpp`；`OKStreetSocialScene.cpp` 只**讀**那個旗標寫進報告）；而 `OKApplyRuntimeDisplayProfile` 的呼叫者**只有兩個、都在 `OKCrowdRuntimeScene.cpp`**、按 `AActor*` 查 `ActiveScenes` ⇒ 人群／街區／render studio 走它，**`AKKPreviewActor` 不經過它** ⇒ **A2 在讀卡器面板上選的濾鏡按構造到不了街區、1 對 1 與 Studio** —— **那是一個範圍，不是待修的缺口。**
  - 它自己點出：「照『範圍要數出來』那條，而這次數出來比裁決**少**一個，方向和那條規矩舉的例子相反。」
- **守門** `OpenKoikatsu.Reader.DisplayFilterOnePath`：守編譯器看不見的性質、斷言形狀不是數字面量 —— `writes=1 calls=3`、剝註解後 `.cpp` 的程式 **0** 筆檔名而散文還有（**剝註解承重**）、表頭 1、`OK_NO_LUT` 1，兩個分母 `cpp_bytes=823419 / code_bytes=718539`。
- **四條反面臂，每一條都編得過**：A／B 各讓一支自己再寫一次 ⇒ `writes` 2、`calls` 2；C 在 `.cpp` 程式裡再拼一次檔名 ⇒ 0→1；D 關掉剝註解 ⇒ **三條一起響**。
- **臂 D 第一版是作廢的**：`return In;` 塞進 `StripComments` 開頭 ⇒ `error C4702`、**建置紅、臂空**；改成在掃描自己的呼叫點遞未剝的文字就編得過、而且更強。
- **沒量的**：畫面沒拍（按構造純重構，憑據是 diff 與 `writes=1 calls=3`）；`OK_NO_LUT` 那個明寫的差也沒拍。
- **驗證**：`cargo check` 乾淨、`--no-default-features` 乾淨、`cargo test --lib dbone` 44 passed；兩個 UE 目標 exit 0（compiled=44／compiled=41）都連結成功，automation 兩條 `{Success}`，**取自同一趟綠的建置**。工作樹只剩一個不是它的 `OKExtractBuildStamp.h`；沒有它的 Unreal 在跑。

### 裁決

**(R1) 收下 `f77879c01` 與 `ecc0cc05c`，A1 結。**

**(R2) 我 R4 超額裁定了範圍 —— 而那條規矩在「少」的方向響了一次，處方不變、例子要改。** 已就地改 AGENTS：**數出來可能比記得的多，也可能比記得的少**；多 ⇒ 那一刀的目的沒達成、漏掉的那一處會在下一刀上被歸錯；**少 ⇒ 協調者超額裁定，而照那個範圍落刀會去接一條按構造到不了的路，然後替它登記一個畫面主張** —— 一個接了也到不了的路，和一個接對了的路**在 diff 上長得一樣**。

**(R3) 那句範圍是產品可見的，現在就要登記。** 讀卡器面板選的濾鏡**到不了街區、1 對 1 與 Studio**（它們走 `OKApplyRuntimeDisplayProfile`，而 `AKKPreviewActor` 不經過它）⇒ ①寫進 A2 的登記；②**寫進使用者看得到的地方**（照 `Docs/READER_UI_SETS.md`／`READER_I18N.md`：那句話要有文字表 id，不要寫死在程式裡）—— 不寫，它會變成一條缺陷回報（照「判成不是缺陷時要附預期」）。

**(R4) 臂 D 那一筆寫進 AGENTS，它是今天「一條臂紅得不是因為它有牙」的第三個變體。** ①臂的編輯沒套上 ⇒ 它**沒**響；②同一趟建置紅而 automation 綠 ⇒ 那個綠是舊二進位的；③**臂的編輯編不過** ⇒ 它紅了，而紅的是編譯器。三個都長成「我跑了臂，結果如我所料」⇒ **每一條臂先證明它編得過**（這個專案已經有 `compiled=N`），而要讓一個前處理步驟不生效就**從呼叫點換輸入**，不要改它的函式體。

**(R5) 「取自同一趟綠的建置」那一句進 AGENTS 當標準寫法。** 它正是「建置紅而同一趟的 automation 綠」那條的修法，成本是一句話。

**(R6) 那個明寫的行為差要帶它影響誰。** `OK_NO_LUT=1` 現在兩支都靜 ⇒ **先前靠 `PreserveWorld` 那一支仍然套 LUT 的人，行為變了**；畫面沒拍，照實記 —— 它是除錯開關、不是產品路徑，所以不要求補圖，但那一句要在帳上。

**(R7) A2 放行**，帶四件：①(R3) 那句範圍；②兩個已登記的 no-op 陷阱（**強度 0 ≠ 沒有濾鏡**；**null／zero 的 LUT 清不掉先前那一張 ⇒「無」要用 identity LUT**）；③守門「無」vs「原作預設」**mean 明顯超過噪聲底**（兩個數都印）—— 那一條正是上面兩個陷阱的判別式；④**不要用 `changed_px`**（它只數亮度差 > 80 的像素）。文字表 id 照計畫 §A.3 那一列。

## 一之二百九十三　臉那一刀收斂到**一個鍵**：`_1st_ShadeColor`，參考 **0.85**、我們**缺席取配方預設 0.75** ⇒ **我們根本沒在設它**。而「變遠」有一個反向解釋：**我們的 0.75 在補償我們偏亮的受光** ⇒ 判別式是**開陰影那一趟**（那個包已經在帳上）

`e2433a683`（只有文檔）。樹與 DLL 在 HEAD 上重建、兩個目標 `Succeeded`，沒有推送。

### 收到的讀數（`hp`，底跨啟動、各臂各拍兩次）

| 卡 | a（12 個） | c（2 Color） | s（10 純量） |
|---|---|---|---|
| c01 | +0.092 | +0.092 | −0.004（底 0.009） |
| c02 | +0.131 | +0.130 | 0.000 |
| c04 | +0.159 | +0.171 | −0.001（底 0.023） |
| c05 | +0.040 | +0.040 | 0.000 |
| c10 | +0.035 | +0.034 | +0.001 |
| c11 | +0.044 | +0.047 | +0.001 |
| c12 | 全部在底內 | | |

- **一致性：c＋s 對 a，7/7 在底內 ⇒ 沒量到交互作用。** s **7/7 在底內**，而它照 R3 寫成「**這個組態下不進畫面**」，不寫成「是對的」。
- **免費那一刀成立**：264-之十 量到只套 `_2nd` 是**變近**，這一趟 c 是**變遠** ⇒ **是 `_1st_ShadeColor`**；而它明寫**只用了那一趟的方向、沒有跨趟相加**。
- **值**：參考臉 **0.85**；我們改前這個鍵**缺席**、取配方預設 **0.75**（`KKUTSBindings.inl:185`，等於 shader 宣告的預設）；改後 0.85。c12 由卡片 ME 自己寫 ⇒ 三臂都不動，對得上。⇒ **值對上了，陰影區變亮，離參考更遠。**
- **R4 照裁**：光沒匹配 ⇒ 不判「這一刀錯」；臉那一刀繼續不落。
- **照實記兩件**：①c12 相機 `stale revision` **第二次**出現 —— 16 趟裡 2 次、**兩次都是一批的最後一張**，補拍過、原因沒查；②第一次 a 的讀回行沒印出來，單獨重跑是 `written=12`。

### 裁決

**(R1) 收下，這一輪的形式是這條線到目前最乾淨的一次。** 和的封閉（c＋s ＝ a，7/7 在底內）、s 全在底內而**措辭照 R3**、免費那一刀**只用方向不跨趟相加**、c12 由卡片自己寫而三臂不動**本身就是一個對照**。

**(R2) 而這一筆真正的內容是：我們根本沒在設它。** 改前那個鍵**缺席**、取的是 shader 宣告的預設 —— 所以這不是「我們設錯了一個值」，是**我們沒套來源的那一筆**，正是 XML 這一刀存在的理由 ⇒ **忠實性這一半成立，而且乾淨。**

**(R3) 「變遠」有一個反向解釋，而它比「這一刀錯」更站得住：我們的 0.75 在補償我們偏亮的受光。** 參考的臉整體比我們暗（這一輪之前就量到），而 `_1st_ShadeColor` 是第一階陰影色 ⇒ **更暗的陰影色會抵銷偏亮的受光** ⇒ 一個**沒在設值**的缺陷，在這把尺上看起來比**照來源設對**更好。寫進 AGENTS：**兩個錯互相抵銷時，單獨修一個一定讓畫面變差**，而那一列要記成「忠實性成立、畫面待某個成分匹配」**並登記一個方向預期**，否則下一個人會回退它、而回退之後畫面又「變好」。

**(R4) 判別式：開陰影那一趟，而那個包已經在帳上。** 參考的臉為什麼暗，最可能的那一項是**陰影** —— 而我們的無陰影畫風是刻意、有文件的（`a4f2c5fd1`、`Docs/CHARACTER_MINIMALIST_NO_SHADOW.md`），12-04 已經為它產過一包「開起來長什麼樣 ＋ 瑕疵掃描 ＋ 噪聲底」的決策證據。
⇒ **拿那一趟當這一格的判別式，並預先登記方向**：`-ini:...:EnableShadows=True` 之下，`_1st_ShadeColor` 0.75→0.85 **應該變近**。
- **變近** ⇒ 抵銷那個解釋**確認**，這一列結成「忠實性成立；在無陰影的產品組態下這一格不可比」，而**臉那一刀可以落**（含 `_DetailMask` 那一刀一起重讀）。
- **仍然變遠** ⇒ 抵銷那個解釋死，而我們手上有一個**單鍵、兩側值都讀到**的乾淨案例可以往下挖。
⇒ 限制照規矩：**不要改產品預設**（那個開關只在這一趟打開，拍完還原），而登記要寫明這是**合成的對照**、它不對應任何產品畫面。

**(R5) 而那一格的結案條件要補一句明寫的排除項。** 若陰影是那個暗的來源，則**受光與陰影永遠不會和來源一致（按設計）**⇒ 臉的「距離參考」**不能當結案條件**；那一列的結案是**忠實性 ＋ 一句「這一格在產品組態下不可比」**。這一句 12-04 就裁過（和「使用者沒裝的 mod」並列的排除項），現在它有了一個具名的實例。

**(R6) c12 那個 `stale revision` 的分母要帶位置。** 16 趟 2 次、**兩次都是一批的最後一張** ⇒ 第一候選是**收尾的競態**（關閉、flush、等最後一帧），**不是那張卡**。按卡去查會得到「這張卡有時會壞」，而那是假的。不擋這一條線，記一列。

## 一之二百九十四　A 線復工：落「ME 清單**按卡片自己那一代**查」那一刀 —— 而它承重的那一筆是 A 線自己量到的「**清單跟著卡走，是逐卡的性質**」，不是庫的性質；它同時解開 B 線的眼線 `_rimV` 那一列

A 線（`e-cardload`）先前照裁決「三個讀，讀完停手」停在那裡。這一輪派它落那一刀，理由是：**它是這條線上最大的一塊，而且不依賴 F 樹的任何東西。**

### 承重的三筆（都是 A 線自己量到的，不重驗）

1. `oklib_convert.rs:54` 的走訪清單**只有** `kks_decomp/plugins`、**沒有** `kk_decomp/plugins` ⇒ **KK 代的 ME 清單按構造永遠不會被走訪。**
2. 兩代的清單**檔名相同**（都叫 `KK_Plugins.Resources.default.xml`，連 KKS 那一份都帶 `KK_`），分叉只在**目錄** ⇒ 按檔名找的掃描看不到它。KK 23 條（全是 `Shader Forge/*`）、KKS 41 條。
3. **它在出貨路徑上量到了**：101 張裡 **84 張解析到清單**（`from=…base_v1\kks_decomp\…`）、`why=no-list` **0 行** ⇒ 清單**跟著卡走**（轉卡時讀過、錄進卡內 pack）⇒ **逐卡的性質** ⇒ 而一張 KK 卡在這座庫上**也會被 KKS 的 41 條答**。

### 派下去的五件（刀本身只有一行，要緊的是這五件）

- **(1) 新查詢落在既有資產上 ⇒ 必須可選。** 鍵一改或那一問變必答 ⇒ `okLt` 答不出 ⇒ **卡打不開**，而 `reseal` 封不了 `okLt` 的缺口（要 `remake`）。守門＝「拿一張今天的 OK 卡，落刀之後還是開得了」，反面臂＝做成必答 ⇒ 那張卡必須打不開；全量 101 張 `verify` 前後對照，**整份輸出落檔、不經 `[:N]`**。
- **(2) 登記這一刀在這 101 張上的影響，並預先寫出兩種結果怎麼讀。** 這座庫是 `{"game":"kks"}`、那 84 張是 KKS 卡 ⇒ **很可能按構造是一個量到的 no-op** ⇒ 那就要**明寫它是 no-op、以及會踩到它的族群在哪裡**，不要讓「畫面沒變」被讀成「這一刀沒用」。
- **(3) `kk` 那一臂要有活性**：印 `opened=`／`found=`／`names=` 與**它讀的那個檔的絕對路徑**；一個 0 要自己說它是哪一種 0（檔不在／目錄沒進走訪／代判錯）。
- **(4) 把整張「按代分叉的清單」走一遍**，不要只修這一處（已知同形三個：這條走訪清單、`_rimV` 的兩個 bundle 名、ME 清單的路徑），而**按字面量抓的掃描按構造抓不到不靠字面量的分叉**（旗標、enum、`section(zip, kk)` 那種 `kk: bool`）⇒ 0 筆一律寫成「我掃過的範圍是 X，這個範圍裡 N 筆」。
- **(5) 代按它住在哪裡判，不要按檔名或前綴** —— 那條規矩正是 A 線自己那一筆 81/49 撤回換來的。

### 連帶

落地之後**放 B 線的眼線 `_rimV` 那一列**（它登記的是「缺那個 bundle 名的答案時 `rim` 留 `None`，而 `None` 下游的意思是不宣告」）—— 要和這一刀**同一棵樹**才落，而「**眼線那一側的畫面效果未量**」要跟著登記。

### 工地

E 這棵樹同時有 `e-painpoints` 在做 A2（`OKReaderScreen*`、`OKGalleryLightingControls.cpp`、`Localization/*.toml`、`KKPreviewActor.*`）⇒ 檔案集互斥、只提交自己的 hunk，Unreal 槽位輪流（`may-build` 單獨跑、讀結束碼）。

## 一之二百九十五　A2 落地（`f3e67496d`）：而這一輪最值錢的一筆是**一個被「把控制讀回來」抓到的預設改變** —— 那三張圖的「無 vs 今天 ⇒ 相同」**會把它讀成對的**，因為基準跟著缺陷一起動了

`f3e67496d`（A2，13 個檔）。沒有推送；機器上沒有它的 Unreal 在跑。

### 收到的讀數

- **改了什麼**：一列組合框（無／原作預設／自訂 PNG…）＋「濾鏡強度」滑桿＋`[OpenKoikatsu.ReaderLighting]` 的 `Filter`／`FilterIntensity`＋三語各 7 個文字表 id。面板只把「鍵＋強度」交給 `AKKPreviewActor::SetDisplayFilter`，它走遍讀卡器自己的每一個 post process 並**記住那一對** ⇒ 下一次 `SetupStudioView` 不會把預設寫回去蓋掉玩家的選擇。
- **R7 的四件都做了**：①那句範圍進了**使用者看得到的地方而且是 id**（`reader.light.filter_tip`，三語各一筆，掛在那一列的 tooltip、換語言重寫）；②**兩個 no-op 陷阱折成同一個分支**（空路徑**與**強度 0 都寫 identity LUT、強度 1），而連那張表都做不出來時印一行「什麼都沒寫，先前那一張還在」、不報成清掉了；③畫面守門：噪聲底 **0.088**、「無」對今天 **21.044**（底的 **239 倍**）、「原作預設」切走再切回來 0.089、強度 0.5 對原作預設 5.256，而逐通道 0.5 嚴格落在兩端之間；④**`changed>80` 在每一筆都是 0，連那個 239 倍的也是** —— 我 R7.4 那一條**這一趟量到了**。
- **一個被「把控制讀回來」抓到的預設改變**：第一版 `Filter` 初值是空字串 ⇒ **ini 還沒有那個鍵的機器（今天每一台）落在「無」** ⇒ 預設畫面從「套原作預設的調色」變成「不調色」，而 A.0 寫的是預設值不動。**抓到它的不是圖，是 `control.LightingFilterCombo` 讀回來印 `value: "無"`。**
- **identity LUT 收成一份**：搬到 `KKRuntimePose`（`OKNeutralGradeLut()`），`OKStudioIdentityGradeLut()` 改成轉呼叫、三個呼叫點不動。理由是**讀出來的**：`OKStudio` 相依 `KKUnityBundle` ⇒ 讀卡器不可能反向相依；而 `OKStudioPost.h` 在 `Private/`、那支函式也沒有 `OKSTUDIO_API` ⇒ **連宣告都看不到** ⇒ 再寫一份就是第二份清單。
- **守門與臂**：`DisplayFilterOnePath` 的 `calls` 3→5、承重的 `writes=1` 不變；新的 `DisplayFilterPanel` 斷言面板不寫 grade（0）／只交一次（1）／不自己做 LUT（0）／Studio 那支轉呼叫／共用模組只有兩張 256×16 的表／21 of 21 個 id。**六條反面臂每一條都編得過**，而 **J（把重套那條訊號拿掉）⇒ `JN vs JD` 逐位元相同** ⇒ 那個重套承重。
- **偏離 A.2 一句，理由是 A.2 自己下一句**：照字面「`OK_NO_LUT=1` 改成只把預設值設成『無』」要**讀在兩個地方**（actor 的 bootstrap 與面板的 ini 讀）⇒ 正是它下一句警告的「兩套開關」⇒ 實作成**一處的總開關**，而那一行 log 印 `wrote` 與 `visited` 兩個數（「0 of 3」和「沒有東西可寫」是兩個不同的答案）。
- **沒量的**：一張卡一個機位（「換卡按構造不改變它生不生效」）；「自訂 PNG…」的挑檔那一步是手動的（系統對話框）、鍵路徑有驗；`OK_NO_LUT=1` 沒拍。
- **順手記一條潛伏（不是這一刀）**：`OKApplyRuntimeDisplayProfile` 在 LUT 為 null 時寫的正是 **null ＋強度 0** 這個這一刀證明清不掉東西的組合，而今天它三個呼叫點總是帶著一張 LUT ⇒ **分母 0**；它現在有一張 identity 表可用了。
- **驗證**：`cargo check` 乾淨、`--no-default-features` 乾淨；`OpenKoikatsuEditor` exit 0 而 **`compiled=0`**（理由：UBT 看不到過期的檔，臂 J 的還原建置建的就是這幾個位元）、`OpenKoikatsu` Development exit 0／`compiled=53`；automation 三條 `{Success}`，**取自同一趟綠的建置**，而那兩條源碼掃描是**執行時讀檔**的，`panel_bytes=26471`／`cpp_bytes=824924` 和提交的兩個檔逐字相同。

### 裁決

**(R1) 收下 `f3e67496d`，A2 結。**

**(R2) 那個預設改變是這一輪最值錢的一筆，已寫進 AGENTS。** **一個預設值的改動會把對照的基準一起搬走** ⇒ 那三張圖的「無 vs 今天 ⇒ 相同」**按構造會通過**，因為「今天」已經跟著缺陷變成「無」。做法：**凡是引入一個新的設定鍵，先問「鍵不存在的機器落在哪一個值」**，而那個值要和改前的行為逐字相同；守門要**讀回那個控制的值**。⇒ 它是 12-04「一個狀態讀回的守門不是一個畫面守門」的**鏡像**：那裡是狀態讀回擋不住畫面的事，**這裡是畫面擋不住狀態的事。**

**(R3) `changed>80` 在 239 倍處仍然是 0 ⇒ R7.4 量到了，數字進帳**（mean 21.044 對底 0.088，而 `changed>80 = 0`）。那一欄只抓亮度差 > 80 的像素，**連一個 239 倍的改動都抓不到** —— 以後判有沒有變一律看 mean／mean_in／worst。

**(R4) identity LUT 的收斂理由是讀出來的，形式對。** 相依方向（`OKStudio` → `KKUnityBundle`）＋`Private/`＋沒有 `OKSTUDIO_API` 三件，一起說明「再寫一份」不是偷懶而是**按構造的第二份清單**。

**(R5) 偏離 A.2 一句接受，而它正是「計畫文檔裡預先寫好的東西本身是一個未經量測的假設」那條的正面用法** —— 用 A.2 自己下一句當理由、並指名那一句。而 `wrote`／`visited` 兩個數是「每一個 0 旁邊要帶分母」。

**(R6) `compiled=0` 要指名前一趟，已寫進 AGENTS。** 那個理由很可能對，**而它正是「一個沒有重編的建置會回報成功」那條的形狀**；補一個數就好（臂 J 的還原建置：exit 與 `compiled=N`），兩趟寫在一起。而「執行時讀檔的守門」與「跑編譯結果的守門」要**分兩欄**：檔案大小只背書前者，**畫面守門與 actor 的行為跑的是 DLL。**

**(R7) 一個幾乎免費的讀，而它正是這一刀宣稱的那個性質：換一張卡之後把那個控制讀回來（不要拍圖）。** 這一刀的賣點是「記住那一對，`SetupStudioView` 不會蓋掉玩家的選擇」，而 `SetupStudioView` 在換卡時會再跑 ⇒ **「換卡之後玩家的選擇還在」才是玩家會踩的那個性質**，而臂 J 只證明了**同一次設定裡**那個重套承重。同時「換卡按構造不改變它生不生效」那一句要標成**按構造的主張**，不是量到的。

**(R8) A3 放行，而第一步是 §A.5 那一讀，不是落刀。** §H.1 讀到 Studio 的 `filters` 是 **1024×32 的 strip 走 `M_SourceGrade32`**，而讀卡器這一刀走 UE 的 `ColorGradingLUT`／**256×16** ⇒ **兩種結果各自會讓 A3 變成什麼，先寫出來再做**（同格式 ⇒ A3 只是目錄；要轉換 ⇒ A3 多一個轉換器）。要轉換就是**一個新儀器** ⇒ 要正控（一張已知 identity 的 strip 轉出來必須和 `OKNeutralGradeLut()` **逐位元相同**），而**不要寫第三張表**。

**(R9) 那條潛伏自己一列，收下**（null ＋ 強度 0；分母 0，因為三個呼叫點總是帶著一張 LUT；而它現在有一張 identity 表可用）。D（裝 mod）與 E（Studio 飾品）排在 A3 之後。

## 一之二百九十六　**我派的那一刀 12-07 就落了** —— 而我的承重前提是一段**解釋那一刀的注解**，照舊行號讀會讀到修之前；A 線沒有照信，去讀了樹

`c1136837a`（A 線，本機、未推送）。

### 我的錯，兩層

- **前提①不成立**：`6ac052473`（12-07）**按卡片那一代讀 ME 註冊清單**、`296ae12de`（12-07）**兩代都走 decomp plugins**（走訪清單＋來源分類，同一刀兩半）、`4e811c3c2`（12-08）落 KK 的 `_rimV` bundle 名並帶著 B 線那筆 `_rimV = 0.75`。前提②（兩代清單同名、分叉只在目錄）成立。
- **而那個行號還在「生效」**：12-07 之後那一節的注解長了十幾行，**今天的 `oklib_convert.rs:54` 正好是解釋那一刀的那段注解** ⇒ 照舊行號讀會讀到「只有 Sunshine 那個拼法被走訪」，**它在講修之前**。這比「舊行號指到不相干的程式」難發現得多 —— 後者會自己露餡，**前者讀起來像證據**。已進 AGENTS，處方三條：引用帶「符號 ＋ 某日時的行號」／**派工前對那個檔跑一次 `git log --since=<那筆讀數的日期>`**／子線要核協調者的主張（**兩天內第二次付清**）。

### A 線改做的那一半（這一筆的內容）

- **四種 0**：`me_shader_default_list` 只在找到時印，**找不到時一行都不印**，而呼叫點的 `why=no-list` 只說 caller 走了「接受任何名字」那個出口。四種要做的事完全不同（沒有 decomp 樹／有樹而 xml 不在／xml 在而讀不出來／**xml 讀到了而解析出零條**）。最後那一種是**解析失敗穿著一個「通過」的值** ⇒ **行為原樣不動、被修的是那個讀數**；標籤帶那次讀自己的 `io::ErrorKind`，而**刻意不另外查「目錄在不在」** —— 那條路上多一個 tree query 就是多一個被記錄的問題，而既有 OK 卡沒有它的答案。（兩條規矩一起用對。）
- **全量 101 張 `0 failed, 53 of 707 (25 severe)`、`EXIT=0`**，與 `cd19b4fb3` 那一行**逐字相同**；計數取自整份 stderr 落檔（報告本體每卡 20 行額度，在那裡的 0 是額度不是讀數）。
- **畫面影響是量到的 no-op**：出貨路徑 51 張裡成功那一行 **41 次**、相異文字只有一條、與 12-08 記的逐字相同，`no-list`／`parse=` **0 次**。
- **分叉表重掃**：範圍 192 檔／16 目錄，而**提取器是這一趟自己的** ⇒ 和 12-07 的 241／15／126 **不可比**（`13 < 15` 不可讀成退回單代）；`both` 是**下界**（剝註解丟了 `clothes_texture.rs:1114-1117` 這個已知為正的落點）⇒ **這種掃描必須帶一個已知為正的控制**，已進 AGENTS。19 筆像路徑的單代字面量逐筆讀過（相加＝19）⇒ **0 筆新的分叉**。
- **代怎麼判**：`card::card_is_kk` 讀卡片 PNG 的 marker、**精確相等**比 `【KoiKatuChara】`（注解寫明不能用子串），不看檔名也不看前綴。**文檔第四節那句「開卡那一側問不出這張卡是哪一代」是錯的，已更正** —— 卡那一側讀得出來，缺的是**庫**那一側（`game` 為 `None`，而那正是 12-07 刻意的「未定是答案」）。
- **一個未讀格**：那個空閘門的「到達」仍然沒有守門涵蓋；這個族群上分母 **0**，踩到它的是**在沒有 decomp 樹的機器上轉出來的卡**。自己一列。
- **驗證**同一趟綠：`cargo check --release` 與 `--no-default-features` 都 EXIT=0、四條具名守門各 `1 passed`；UE 兩個目標 EXIT=0（editor compiled=11 linked=15、game compiled=11 linked=1），而那 11 個 C++ 檔是 e-painpoints 同時在動的混合樹。

### 裁決

**(R1) 收下 `c1136837a`。那一刀不再放一次。**
**(R2) `_rimV` 那一列照 A 線的更正改寫**：不是「落名字」（名字與值兩半的守門都在，值那一半是 `#[ignore]` 的遊戲 oracle、缺資料失敗而不是跳過），**真正剩下的是另一側** —— 我們帶過去的只有「宣告」（`Option<bool>` → `material_has_rim_property` → `apply_material_editor_remove_rim`），而**UE 的配方對一個沒存 `_rimV` 的材質用不用 0.75，沒有人讀過** ⇒ 那是 F 樹的讀，派給 B 線，排在 2×2 之後。
**(R3) A 線下一步：`N_move2`，而第一步是讀那個謂詞的消費者**（它閘住什麼、第一次生效會改什麼），讀完先報、不要連著落 —— 和 A3 同一個形狀。

## 一之二百九十七　§A.5 的答案是**第三支**：格式不同，**而轉換器已經在出貨路徑上** ⇒ A3 ＝「一列目錄＋一次呼叫」；而 R7 那一讀通過了，**它的分母露出一條沒有上界的洩漏**

`8d5a75494`（e-painpoints，只有文檔，沒有落任何程式改動）。

- **來源**：17 條，全在同一個原作 bundle `abdata/studio/filter/00.unity3d`，每張是 **1024×32 的 Amplify Color strip**（`x = r + 32·b`、`y = g`）；名字是日文 ⇒ **身分，不進文字表**（它自己照 `READER_I18N.md` 判了）。
- **目標**：`ColorGradingLUT` 必須 **256×16**，而那是引擎寫死的（`PostProcessCombineLUTs.usf:208/212/216/220` 四個混合槽都是 `UnwrappedTexture3DSample(..., 16, 1/16.0)`）。**而 `r.LUT.Size` 預設 32 量的是合出來那張 RT，不是這一張輸入 ⇒ 兩個 32 不是同一個量**，不要拿它推「可以直接餵 strip」。
- **轉換器已經在**：`FOKStudioCatalog::FilterLut`（`OKStudioCatalog.cpp:423-466`）做 strip→256×16，旗標和 `ApplyDisplayFilter` 要的逐項相同，而 `OKSceneDocument.cpp:2449` **已經**把它交給 `ColorGradingLUT` ⇒ 出貨路徑、不是測試。⇒ A3 ＝ 面板把 `studio:<no>` 解成那張 `UTexture*` 往下交（`KKUnityBundle` 不可反向相依 `OKStudio`，和 A2 的 identity LUT 同一個方向問題），量級接近 A2。
- **它自己抓到一把壞尺**：`grep abdata/studio/filter` 對 `sources.okidx` 得到 **0**（活性 `abdata/studio/` 425、`abdata` 14063、`.unity3d` 14657），讀起來正是「庫裡沒有這個 bundle」；而既有的 `#[ignore]` `filter_luts_from_the_library` **17/17 解碼、每張 1024×32** ⇒ **那個 0 是尺，不是資料。**
- **那個正控今天跑不了，成本寫下來了**：`FilterLut` 只吃目錄編號、不吃 bytes，而 17 條裡沒有一條是 identity ⇒ 要拆成「載入 strip」＋「strip→256×16」才餵得進合成的 identity strip。**不拆，那個正控按構造不存在，而「我沒跑它」和「它跑過了」在驗證行上長得一樣。**
- **順手一條**：`ColorLookupTextureFromPngFile` **不檢查尺寸** ⇒ 餵一張 1024×32 的 PNG 不報錯、只把顏色算錯。
- **R7 通過了，而它的分母露出一條洩漏**：換卡 C001→C002 讀回來是**同一對**（row 0／0.35、`wrote=3 of 3`）⇒ 我那句「按構造」升成量到的；**而 `posts` 跟著開卡次數長 2→3→4→5** —— `KKPreviewActor.cpp:13435` 每次 `SetupStudioView` spawn 一個 `APostProcessVolume` 而**從來不銷毀上一個**，**無上界**，今天看不見因為每個 volume 帶的設定都一樣。已進 AGENTS（「要求一個分母，它第一個用途可能是發現那個分母自己在長」）。
- **R6 兩筆都進帳**：`compiled=0` 指名前一趟（臂 J 的還原建置 `exit 0 compiled=55`，同趟抓到那個 `C2248`），以及把「執行時讀檔的守門」與「跑 DLL 的守門」分成兩欄。

### 裁決

**(R1) 收下 `8d5a75494`。「兩個 32 不是同一個量」是這一讀最值錢的一行。**
**(R2) A3 照這個形狀落，而拆 `FilterLut` 是對的** —— 理由正是它寫的那一句（不拆，正控按構造不存在）。拆的守門是**純重構**：Studio 三個呼叫點與 `:2449` 的**17 張各一個 hash 逐位元不變**（不是一張）；正控是合成的 identity strip 轉出來與 `OKNeutralGradeLut()` **逐位元相同**；**反面臂把那個 strip 的一個 tap 擾動一格 ⇒ 必須不同**（否則那個比較沒有牙）。
**(R3) `ColorLookupTextureFromPngFile` 的尺寸檢查要加，並自己有反面臂**（餵 1024×32 ⇒ 必須大聲失敗、而不是把顏色算錯），失敗訊息走文字表 id。
**(R4) 那 17 條在出貨路徑上從哪裡來，要一行讀數**：哪一個檔提供它們、它在不在正常打包出來的套件裡。不在 ⇒ A3 在使用者機器上是一列空目錄，而**那和「我們沒做」長得一樣** ⇒ 那時那一列要**說出來**（照缺 GUID 那一族），不要靜默空著。
**(R5) 那個鍵的值域變大了 ⇒ 鍵存在而值無效的機器落在哪一個值**，和 R2（一之二百九十五）同一個形狀地回答：ini 裡寫著一個不存在的濾鏡名必須落回**原作預設**，不是「無」；守門是讀回那個控制的值。
**(R6) 那條洩漏要在 A3 之前（或同一刀）修掉**，理由不是畫面：它**無上界**，而**那四個混合槽**讓「兩個 volume 帶不同的 LUT」之後的語義變成未定（第五個以後連混都進不去）。守門就是那個分母：**開卡 N 次之後 `posts` 必須是常數**，反面臂把銷毀拿掉 ⇒ 分母又開始長。

## 一之二百九十八　2×2 回來了：**開陰影之下 `_1st` 0.75→0.85 仍然變遠 6/6** ⇒「抵銷」那個解釋在**陰影這個成分上**死了；**而同一趟量到的量級把這一格的方向測試整個變成不可解讀**（未匹配成分 10～24 倍、交互最多 −45% 而符號逐卡不同）

`9e0cdb4d8`（登記）／`ba6a72e83`（補登）／`36db9e748`（讀數），只改文檔。產品預設沒動（`DefaultGame.ini` hash 拍前拍後相同、`git diff` 結束碼 0），臨時檔拿回、HEAD 重建兩個目標都 `Succeeded`，沒有推送。

### 閘與活性（開拍前讀回 c01 畫面上那份臉 MID `MID_M_KKUTS_Flat_0`）

`KKShadowDepth` 已綁、`__OK_ShadowStrength=0.8`、`_ambientshadowG.a=0.218`（關時為 1）、`_1st` 線性 0.692（＝sRGB 0.85，單鍵臂有套上）；**KKUTS forward 的 uniform 表裡沒有 `_ShadowColor`** ⇒ 那一件按構造不進臉；HEAD 從來不設投影強度 ⇒ 套了 12-04 的 key light 補丁（臨時）。活性：8 趟的 key light 行依序 `0,0,1,1,0,0,1,1`、`strength=0.800`、`targets=2`，**和臂一一對上**。

### 讀數（`hp`，括號是那一格自己的底）

| 卡 | 開陰影本身 | 關下 `_1st` | 開下 `_1st` |
|---|---|---|---|
| c01 | +1.63 | +0.167（0.009） | +0.107（0.008） |
| c02 | +2.16 | +0.199 | +0.137（0.004） |
| c04 | +1.63 | +0.159 | +0.098（0.045） |
| c05 | +2.09 | +0.118 | +0.129 |
| c10 | +2.01 | +0.083 | +0.046 |
| c11 | +1.69 | +0.113 | +0.118 |
| c12 | +3.36 | 底內 | 底內（對照對上） |

`raw` 同方向；正控過（開陰影 7/7 都遠超底）；**關下變遠是直接量到的 ⇒「免費那一刀」不再是推的**；交互只當旁證（−0.06～+0.01）。它自己寫明**這一趟只換了陰影這個成分**，隨相機轉的光方向與 trilight 對 Skybox 沒測 ⇒ 不往外推。

### 裁決

**(R1) 收下三筆。這一趟的形式是這條線到目前最完整的一次**：開拍前把閘讀回來（含「`_ShadowColor` 按構造不進臉」這種**排除**）、活性和臂一一對上、每格自己的底、`raw` 與 `hp` 兩把尺同方向、交互只當旁證、以及那句**範圍**。

**(R2) 「抵銷」那個解釋在陰影這個成分上死了 —— 而它只死在那個成分上。** 我 R4 把陰影點成「參考的臉為什麼暗」最可能的那一項，**那一句是錯的**；分層記：當時派它是對的（最便宜，而那個包 12-04 就在帳上），而它答掉的是三個未匹配子成分裡的**一個**（剩下：隨相機轉的光方向、trilight 對 Skybox 1.5）。

**(R3) 而這一趟真正的產出是一個量級讀數，它把這一格的方向測試整個變成不可解讀。** 開陰影本身 **+1.63～+3.36**，而 `_1st` 的效果 **+0.046～+0.199** ⇒ **未匹配成分的一個子成分就是被測訊號的 10～24 倍**；而交互把那個效果改掉最多 **−45%**（c10 0.083→0.046）**而符號逐卡不同**（c05／c11 反而 +0.005～+0.011）⇒ 那個導數**確實依賴**那個成分的狀態，而依賴的方向不是單一符號 ⇒ **「全部匹配之後會不會變近」按量級與符號都推不出來。** 已進 AGENTS：**方向測試要報三個數**（訊號／未匹配成分自己擾動一下／交互），比值 ≫1 ⇒ 寫「按量級不可解讀」，而**「一致」與「超過底」兩個都還是真的，它們只是在回答另一個問題。**

**(R4) 所以臉那一刀的判決不在畫面上，而我也不拿「不可解讀」當落它的理由 —— 下一趟是「餵同一組光」，而三件的值都已經在帳上。** ①光的方向與強度（12-04 讀到參考那側固定在場景裡、`light_forward` 四個視角逐值相同、`(0,-0.643,-0.766)`；讀卡器的光是相機的子物件）；②ambient（參考那側 `LightProbes.GetInterpolatedProbe` 只有 L0：r `0.08247`／g `0.09492`／b `0.12495`，L1／L2 全 0 —— **而打包那一半還欠一筆**：`unity_SHAr` 要在 KKS 裡讀回一個 renderer 實際拿到的值，在那之前不要改打包）；③陰影（這一趟已做）。⇒ **它是一份合成的對照**，不對應讀卡器的任何一個產品畫面，產品預設不動；**而登記不預測方向**（照 R3，外推不成立），要收的就是那個方向。它同時結掉**兩個**臉的格子（XML 與 `_DetailMask`）⇒ 決策價值最高。
> ②被打包那一筆卡住 ⇒ **先做①（方向與強度）那一半**，並報「剩下哪一個成分未匹配、它自己擾動一下有多大」—— 那個比值本身就是這一格可不可判的判准。
> 而①＋②都做不到 ⇒ 那時才在**忠實性**上落它（參考 0.85、我們根本沒在設它、值讀回來對上了），而那一列寫成**方向未知**、並明寫它讓 7 張卡的臉陰影區變亮。

**(R5) 「開陰影本身讓臉離參考更遠」（hp +1.6～+3.4、7/7）自己一列，收下。** 它屬於 12-04 那張瑕疵清單那一類（髮影打死黑、睫毛、shadow acne、眼白上的影），**沒逐張看原圖、不歸因**是對的分寸；而它同時是 R3 用的那個量級讀數 ⇒ **一列兩用**。下一個便宜的讀是 12-04 那張清單本身（原尺寸裁圖看那 +1.6 落在哪裡），不急。

**(R6) 兩個失敗分開記，而它自己分對了。** `SH_Off1b` 的 c12 又是 `stale revision`：**第三次，三次都在一批的最後一張** ⇒ 從「第一候選是收尾的競態」升級成「就是收尾」。而 `SH_On1a` 的 c01 是**另一種**：取景錯了（停在軀幹、頭被切掉）、`EXIT=0`、守門沒響，**抓到它的是那一格的底 5.1**（別格 0.004～0.045），而它是**第一張**。已進 AGENTS：**每一格自己的底本身就是一道守門**（離群的底是一張壞圖的簽名），而**取景要有自己的守門、而且是讀回來的**（相機參數、外框高寬、頭頂 y）—— 畫面守門擋得住介面，擋不住取景。

## 一之二百九十九　洩漏與拆分都落了（`f398b1d16`／`058077dc1`）：成因比回報的深一層 —— **那個「清場」回圈只藏不銷毀，而 `APostProcessVolume` 沒有 primitive 可以藏 ⇒ 藏起來的那幾個照樣調色**；而拆分的正控**自己寫出它按構造守不住什麼**

### 洩漏（`f398b1d16`）

- **成因**：`KKPreviewActor.cpp:13293-13309` 只做 `SetActorHiddenInGame` ＋ `SetActorEnableCollision`、**一個都不 `Destroy`** ⇒ 對 `APostProcessVolume` **按構造是 no-op**（R7 那個 `wrote=5 of 5` 就是它們）。同一個函式裡只有 `StudioCam` 先 Destroy 再 spawn ⇒ **四個 spawner 只有一個會**。
- **修法**：按 tag（`OKStudioPostProcess`）先收再 spawn、**先收集再銷毀**（`Destroy()` 會把 actor 從 `TActorIterator` 底下抽走）；按 tag 不按成員（已經漏掉的那幾個活得比 actor 重載久）；地圖自己的 volume 不帶那個 tag ⇒ 不碰。
- **守門就是那個分母**，而它的兩個選擇都寫對了：斷言「**我們的**恰好 1 個」**且每一次的總數都等於第一次的** —— 不是「第一次等於最後一次」（中間掉下去又回來會通過），也不是斷言總數（我們銷毀了別人的時候也會通過）。正面 `ours=1,1,1,1`；反面拿掉 Destroy ⇒ `1,2,3,4` `{Fail}`，而**那一臂編得過**（exit 0、compiled=1、0 error）；真路徑開 C001～C004 ⇒ 整份 log **71 行全部 `2 of 2`、一個相異值**（改前同一把尺：`2 of 2`×95、`3 of 3`×89、`4 of 4`×26、`5 of 5`×2）。
- **而那個 spawner 家族的分母比回報的大，自己一列**：三盞 `ADirectionalLight`（只有 key 進弱指標，**兩盞補光哪裡都沒存**）與背景 actor（tag 有人讀、沒人銷毀）都不銷毀；開卡那條路把它們藏起來 ⇒ 畫面沒症狀而 actor 累積，**而 `PreserveWorld=true` 那條路（`OKInteractionMode.cpp:580`）連藏都不藏 ⇒ 舊的燈還亮著**。影響面沒量 ⇒ **潛伏，而這一條有畫面症狀的候選**。

### 拆 `FilterLut`（`058077dc1`）

- **17 張 SHA-1 逐位元不變**（`hashed=17 of 17 valid=1`，全部 `256x16:`），而那張表的**來源寫在注解裡**（這個測試自己產的、2026-12-08、`f398b1d16` 的 `FilterLut`、E 樹的 `base_v1`）—— 那正是「身分斷言的比較對象要帶它的產生日期與產生者版本」。反面臂把 `31.f/15.f` 改成 `/16.f` ⇒ **17 筆全部不同**，而那一臂編得過。
- **正控**：identity strip ⇒ `OKNeutralGradeLut()` **逐位元相同**（兩邊 `2270437f…`）。**而它落刀前先算過**：32 級 ramp 量化成 8 bit 不是精確線性、插值離精確的 `17R` 最差 **0.4/255**、16 級全部 round 回去 ⇒ **那個相等不是免費的**。
- **而第一條反面臂沒響，而編輯確實套上了**：擾動的 `(5,9,7)` 只在小數位置被讀、總權重 `0.0071` ⇒ 一步 `1/255` 只讓輸出動 `0.007/255`，`QuantizeRound` 吃掉 ⇒ **一條效果落在量化以下的臂不是弱，是沒有臂**。改成 A `(0,0,0)`（權重 1）＋1 步、B `(15,15,15)`（權重 `0.102`）＋**8 步**，另加一條「256×16 的輸入必須回 null」。
- **而它寫出那個正控按構造守不住什麼**：一條 identity 的 ramp **對任何凸組合的重取樣都是不變量** ⇒ 「逐位元相同」只釘住索引、尺寸、旗標與 round，**權重是守門一釘的**（17 個真實輸入、比較對象是拆之前那份程式的輸出）⇒ 兩道各守一半。
- **驗證同一趟**：`cargo check` 0、`--no-default-features` 0、editor exit 0 compiled=1、game exit 0 compiled=23、automation 六條全綠。

### 裁決

**(R1) 兩刀都收下。** 三條進 AGENTS：**量化以下的臂不是弱臂是沒有臂**（先算權重與量化步長之比）／**identity 進 identity 出的正控按構造守不住權重**（正控要寫出它守不住什麼，而那一半的比較對象是改之前的程式在真實輸入上的輸出）／**清場用藏不用銷毀，對沒有 primitive 的 actor 按構造是 no-op**（按 tag 先收集再銷毀；守門斷言「我們的」恰好 1 且每次總數等於第一次）。

**(R2) A3 的目錄與呼叫放行**，帶五件：
1. **17 張不要拍 17 張圖**：斷言**送到 post process 的那張 LUT 的 hash** 等於目錄那一張（17 筆），**畫面只拍兩張** —— `Lut_Invert`（極端，當活性正控：mean 必須遠超底）與 `Lut_Flat`（細微）。那是「斷言送到 shader 的值，不是拍圖」。
2. **預設仍然是「原作預設」**，而**鍵存在而值無效**（ini 寫著一個目錄裡沒有的濾鏡名）必須落回原作預設、**不是「無」**；守門是讀回那個控制的值。
3. 日文名是**身分**、不進文字表；而**那一列的標題與分組標題**要 id。而一個 ini 裡的名字在目錄裡找不到時，**要讓使用者知道是哪一個**（照缺 GUID 那一族），不要靜默消失。
4. **R4 那一讀還欠著**：那 17 條在出貨路徑上從哪裡來（注解寫的是 E 樹的 `base_v1`）、**它在不在正常打包出來的套件裡** —— 「在清單裡」是讀到的，「在 pak 裡」要量。不在 ⇒ A3 在使用者機器上是一列空目錄，而那和「我們沒做」長得一樣。
5. **那個 spawner 家族的潛伏記一列、不修**；而它那一半有畫面症狀的候選（`PreserveWorld=true` 連藏都不藏 ⇒ 舊的燈還亮著）值得一個**便宜的分母**：開 N 次之後數 `ADirectionalLight`，兩條路各一次。排在 A3 之後。

## 一之三百　`N_move2` 的三個讀 **12-08 就答完並提交了** —— 我**連續第二次**派了已經做完的事；而前一條規矩抓到的是行號，抓不到題目

`3911fe72d`（`Docs/ERROR_LOG.md:16836`，父標題 `:16799`）。A 線沒有重讀、也沒有落刀，這一輪沒有新的提交。

- **R1 那條新規矩第一次用就賺回成本**：兩筆讀數各核一次 —— 「`prefab_node_names` 存的是小寫」（11-19）**事實成立、行號不成立**（小寫今天在 `:1468`，而舊引用的 `:1461` 今天是 `parse_serialized_file`；挪走它的是 A 線**今天自己**那筆 `d29338f78`）；「消費者問的是大寫 needle」（12-08）**逐字成立**（`model_flags.rs:104`，自 12-07 沒動過）。⇒ 它自己分類成「會自己露餡」那一型，而**真正危險的那一型是昨天那個 `:54`**。
- 那一族今天仍然**只有一個成員**：`entries.rs:260`（小寫 ✓）、`oklib_convert.rs:245`（`let _ =`，沒有 needle）、`model_flags.rs:104`（大寫 ✗）。
- **三件（符號 ＋ 今天的行號）**：①`move2` 閘住 `accessory.parts.<slot>.addMove.2.{3..5}.` 三列的 `available`（`:110-111`），對應原作 `CvsAccessory.ChangeParentAndMoveSettingVisible`；而那個 flag 的語義由模組注解界定（`:7-10`、`:90-93`「All of these are display only」）：**`available:false` 只是捏人不顯示那一列，從來不是寫入限制** ⇒ **影響面是顯示層，依據是模組宣告的契約、不是端到端量到的**。②改小寫之後，凡是**錄了節點名**而且 prefab 真有 `n_move2` 的配件，`move2` 由 `Some(false)` 翻 `Some(true)` ⇒ 那三列第一次被提供、JSON 的 `move2` 同步翻 ⇒ **那是讓一條從來沒跑過的路第一次跑**。③三態：`None`（沒錄節點名 ⇒ 那三列原樣不動）／`Some(false)`／**`Some(true)` 按構造從來沒出現過** ⇒ 守門覆蓋三態、反面臂換回大寫必須響。
- **分母**：庫那一層是 11-19 的 `L7807` ——**84 個 prefab／24 個 bundle** 有 `n_move2`（上界）；**卡片那一層未量**。而那個 84 今天可能動了一格（A 線今天往 E 的庫加了一個 KK 版 SoS 模型並重跑 `convert`）⇒ 寫成「11-19 的讀數，可能 +1」。

### 裁決

**(R1) 我的錯，連續第二次。** 已進 AGENTS：**派工之前拿那個題目的具名識別字（鍵名、符號名、needle、檔名）在帳本與 `Docs/ERROR_LOG.md` 各搜一次** —— 前一條抓到的是行號、抓不到題目，而那一筆的行號可以完全成立而整個題目已經結了。帳本一萬七千行 ＋ 靠記得的派工隊列 ⇒ **重複派工按構造會發生**，所以這是派工的前置步驟，不是提醒。

**(R2) 而這一趟不是白跑：它把「三個讀在帳上」變成「這一刀已經寫好了」。** 落它，三件照它寫的：needle 改小寫 ＋ **三態守門** ＋ 反面臂（換回大寫必須響），**登記寫 UI 層的預期**（那三列第一次被提供、JSON 的 `move2` 第一次出現 true），**不帶畫面預期**。

**(R3) 而卡片那一層的分母與端到端的 fixture 是同一個讀 ⇒ 先做它。** 掃 101 張卡：有幾張穿著 prefab 真有 `n_move2` 的配件。非 0 ⇒ 那張卡就是端到端的 fixture（改前改後**只有 `available`／`move2` 變、別的欄位逐字不變**），而那道守門比三態守門強；**0 ⇒ 那一刀在這個族群上是量到的 no-op**，要明寫，並指名會踩到它的族群（庫裡那 84 個 prefab 的配件）。

**(R4) 「顯示層」那一句的依據要原樣留著**：它是**模組宣告的契約**（`:90-93`），不是端到端量到的 —— 若 R3 拿到 fixture，那一句就升成量到的；拿不到就留著當「未量」。

## 一之三百〇一　head 視角把光的三個成分都對上之後，`_1st_ShadeColor` 0.75→0.85 **仍然變遠 6/6** ⇒「0.75 在補償光」在這個視角上三個成分都排除了；**而剩下開著的那一格是後處理 —— 我們這側預設套著一張顯示 LUT，而參考那張圖沒調色**

`1df1e7968`（取景守門）／`5e702dca5`（登記）／`5820b312c`（讀數）。`DefaultGame.ini` hash 不變、四個臨時檔拿回、HEAD 重建兩個目標都 `Succeeded`，沒有推送。

### 光的三個成分（讀碼 ＋ 拍前讀回）

- **①主光：按構造在 head 視角已經匹配**。相機 pitch 0／yaw 0，而讀卡器的光是相機子物件 ⇒ 算出來 Unity `(0,0.643,0.766)`，**正是參考 forward 取反**；`_LightColor0`=1 對參考白、強度 1；讀回也對上。⇒ **「光隨相機轉」只在非正面視角才是分歧** —— 我先前把它列成這一格的未匹配成分，那一句在 head 視角上不成立。
- **②環境光分兩件**：
  - **SH：參考臉 `_GI_Intensity`=0，我們讀回也是 0 ⇒ 對 KKUTS 臉按構造不是成分** ⇒ **打包那一筆（`unity_SHAr` 要在 KKS 裡讀回）不擋這一格** —— 我 R4② 那個前置退休。
  - **`_ambientshadowG` 是真的沒匹配**：參考是 CharaStudio 的全局量（rgb 128 灰、alpha `1−shadowDepth`；`SystemButtonCtrl.cs:1143`、`SceneInfo.cs:163/166`（KK），而這個安裝的 `system.xml` 是 0.2179 ⇒ alpha **0.782**），我們是捏人值 rgb `(0.019,0.027,0.039)`、alpha **0.218**。臨時開關設成 `(0.2159×3, 0.782)`、讀回對上。
- **③投影**：同 264-之十六（Soft 0.8 ＋ key light 補丁），四臂都開。
- 參考比對圖是**沒調色的** `shot-head.png` ⇒ AmplifyColor 不在這一格裡。

### 讀數（`hp`，括號是訊號那一格自己的底）

| 卡 | 環境陰影 Studio−捏人 | 捏人下 `_1st` | Studio 下 `_1st` | 交互 |
|---|---|---|---|---|
| c01 | −1.62 | +0.115 | +0.099（0.010） | −0.016 |
| c02 | −2.03 | +0.137 | +0.129（0.027） | −0.009 |
| c04 | −1.56 | +0.119 | +0.131（0.027） | +0.012 |
| c05 | −1.89 | +0.124 | +0.092（0.010） | −0.032 |
| c10 | −1.96 | +0.047 | +0.033（0.001） | −0.014 |
| c11 | −1.51 | +0.123 | +0.100（0.005） | −0.022 |
| c12 | −2.94 | 底內 | 底內（對照） | — |

`raw` 同方向。照 R3 報三個數：訊號 +0.03～+0.13；那個成分自己的擾動 −1.5～−2.9（**訊號的 12～59 倍**）；交互 ≤26%、符號逐卡不一。**而比值 ≫1 的那個成分已經被匹配** ⇒ 它不再是剩下的未匹配成分；旁證：**把它翻過來，方向一張都沒翻**（陰影那一項 ≤45%，也沒翻）。

### 裁決

**(R1) 收下三筆。** 這一趟最值錢的形式是**把「按構造已經匹配」和「真的沒匹配」分開**：①與②的 SH 都是**按構造**（而 SH 那一半兩側都讀回來是 0），只有 `_ambientshadowG` 要臨時開關 —— 一個成分清單上寫「未匹配」的格子，有一半根本不必對。

**(R2) 我 R4② 的前置退休**：SH 的打包那一筆（`unity_SHAr` 在 KKS 裡讀回）**不擋這一格**，因為兩側的 `_GI_Intensity` 都是 0 ⇒ 按構造不是成分。那正是我上一則末尾那條騎縫，而它答在「按構造不是成分」這個最強的方向上。

**(R3) 而我 R5 那一列的歸屬是錯的，分層撤回。** 264-之十六 的「開陰影本身讓臉變遠 +1.6～+3.4」被我收下成「屬於 12-04 那張瑕疵清單那一類」；而這一趟量到「開陰影的組態裡把 `_ambientshadowG` 換成 Studio 值 ⇒ 近了 1.5～2.9」，**兩件是同一個 alpha 在動**（關陰影時我們強制 1、開時捏人 0.218、Studio 0.782），而判別式免費且決定性：**c01 Studio 臂 10.947 對關陰影 10.946**。⇒ **歸屬不是陰影的結構，是那個 alpha 掉到 0.218。** 子線當時**不歸因**是對的分寸；**我把它歸進一張清單是錯的**。已進 AGENTS。

**(R4) 而「三個成分都對上了」這句話有一半是推的，要就地改寫。** `_ambientshadowG` 的 **rgb** 取線性 0.2159 是**推**（`SetGlobalColor` 在 Linear 空間會轉線性），**沒讀回參考那側**；若其實是 0.502，那一支從 0.829 變 0.891 —— 那是 2.3 倍的擾動，比 alpha 那一步大。⇒ 正確的寫法是「**①③ 匹配、② 的 alpha 匹配而 rgb 是推的**」，而那一讀（參考那側 `SetGlobalColor` 的色彩空間）是 decomp 的純讀、便宜 ⇒ **先補它，再說三個都對上**。

**(R5) 剩下開著的那一格是後處理，而我們這側的預設就在裡面 —— 而 A2 已經把開關做出來了。** 參考那張圖**沒調色**，而**讀卡器預設套著「原作預設」那張顯示 LUT** ⇒ 那是一個**只在我們這側**生效、對每一個像素都生效的成分，**而它在這條線每一次臉與身體的畫面比對裡都在**。已進 AGENTS（成分清單要兩欄都列，我們這側的預設每一項一行）。
⇒ **下一趟：`OK_NO_LUT=1`（或「無」）× `_1st` 0.75／0.85，兩格、同一批卡**，並照 R3 報三個數（**把顯示 LUT 關掉本身的擾動有多大**，那個數決定它是不是支配項）。
⇒ **預先登記這一趟的兩種結果，兩邊都可行動**：
- **方向翻**（0.85 變近）⇒ 那個不對稱就是成因，**臉那兩刀（XML 與 `_DetailMask`）一起結**，而**這條線以後的每一次畫面比對都要在 LUT 關掉的組態下做**（那是一個方法上的改動，影響已經量過的每一格）。
- **方向不翻** ⇒ 所有可信的成分都匹配過了，而來源說 0.85、畫面說變遠 ⇒ 那是一個**真的衝突**，而那時的決定是**忠實性單獨決定**：落它，那一列寫**方向未知**並明寫它讓 7 張卡的臉陰影區變亮，而「距離參考」從此不當這一格的結案條件。

**(R6) 取景守門（`1df1e7968`）收下**：剪影頂端 y 對參考同視角偏離 >150 px（正常 −38～+62、壞圖 −354）⇒ 重設相機重拍、最多兩次、仍偏印 `FAIL frame`；正面 `frame ok dy=-38` EXIT=0，反面把門檻改成 −1 ⇒ 兩次重拍後 `FAIL frame` EXIT=1、三張 badframe 留檔，**門檻改回後檔案和正面測試那一版 hash 相同**（那一句是對的分寸）。這一批每張都 `frame ok`、沒有 stale。而 `AM_M1b` 第一次是讀卡器沒起來（UI 通道拒絕連線）、0 張、遊戲目錄沒動、整趟重跑 ⇒ 7/7。

**(R7) 臉那一刀照舊不落**，等 R5 那一趟。眼線 `_rimV` 那一側照舊沒開始。

## 一之三百〇二　「只提交自己的 hunk」這句話的**處方是錯的**：壞掉的那一步不在 `git add`，在 `add` 與**裸的** `git commit` 之間 —— 而**一個被別人 stage 的檔，和一個我自己剛 stage 的檔，在 `git commit` 眼裡長得一模一樣**

`b2afdf520` 吞了我同時在寫的 `AGENTS.md`（+27）與帳本（+47）。我回報時寫的處方是「不要 `-A`／`-u`／`-a`」，**而 e-painpoints 更正了它**：那一趟**用的就是具名的 `git add <十個檔>`、一個 `-A` 都沒有；裸的 `git commit` 提交的是整個 index**，而我在它 `add` 與 `commit` 之間 stage 了我那兩個檔。

⇒ **照「不要 `-A`」寫，下一個人會照著做具名 `add`，然後在同一個地方再踩一次** —— 那個處方指向一個不是成因的動作，而它讀起來完全像一條防護。

**處方（已改進 AGENTS 那一條）**：共用工作樹一律
```
git commit -o <我的檔…> -F <訊息檔>
```
`--only` 在**提交時**才決定範圍、不看別人往 index 放了什麼；要分 hunk 才 `git add -p`，而那之後**仍然要 `-o`**。更強的一步：**連 `git add` 都不做** —— 沒有 `add` 就沒有那個窗口。附帶兩個好處：①pre-commit hook 只看得到我這幾個檔（上一趟它因為別人 stage 的 `ui_text.toml` 去跑了 ok-rules 全套）；②不必再對別人那個生成的 `OKExtractBuildStamp.h` 做 `git checkout --`，它根本不在我的 pathspec 裡。

**而我自己整個 session 用的就是那個會壞的模式**（`git add <兩個檔>` 然後裸 `commit`）⇒ 這一次是它吞了我，而**反過來同樣會發生，只是運氣的方向不同**。從這一筆起改用 `-o`。

**不改寫歷史**，理由是它寫的那一個：拆開要 `reset --soft`，而那會把我那兩個檔從「已 stage」退回「只是改過」——**那不是它們原本的狀態**。內容在版控裡，掛著別人的訊息是可接受的代價；而我這一則就是那兩筆的歸屬紀錄。它的收尾註記在 `f4ef1ef15`（計畫文檔 §I.18.5）。

### 裁決

**(R1) 更正收下，而它比我的診斷準。** 一條規矩的**處方**可以在機制讀錯的時候仍然讀得通 —— 而那比結論錯更糟，因為照著做的人會得到一個安全感。
**(R2) AGENTS 那一條就地改**（加上 `-o` 與「裸的 `commit` 提交整個 index」那一句）。
**(R3) 我自己改用 `git commit -o`，不再 `git add`。**

## 一之三百〇三　A3 落地（`b2afdf520` ＋ `f4ef1ef15`）：**「身分也不可以當參數穿過文字表」**（讀回來是「晝」而目錄寫的是「昼」）；而我那條 `-o` 規矩有兩個洞，其中一個和它的前半相反

### 更正我的，兩筆

- **那條規矩的例子，歸屬是我寫錯的**：我寫「hook 因為**別人 stage 的** `ui_text.toml` 去跑了 ok-rules 全套」，而那三個 toml **是 e-painpoints 自己的**（A3 的三個 id）⇒ **hook 的判斷是對的**，那個檔真的被 stage 了。而這個例子**仍然是 `-o` 那個好處的實例，只是方向要寫清**：那一趟跑 ok-rules 的是**我的 `git commit`**（389 個測試印在我那次呼叫裡），而我一個 toml 都沒碰 ⇒ **hook 判斷對、付錢的人不對**。已就地改成這個寫法。
- **而我那條規矩有兩個洞，第二個和它的前半相反**：`-o` 取的是**那個 path 整個工作樹的內容** ⇒ ①一個檔上有別人**未提交**的改動時用 `-o` 會把他們的改動一起提交（前半防的是別人 stage 的**別的** path，這一個是**同一個** path 的未 stage 改動）；②**`-o` 與 `git add -p` 互斥** —— `-o` 拿不到你挑的 hunk，而我原本寫的「要分 hunk 才 `add -p`，而那之後仍然要 `-o`」**自相矛盾**。兩個都已就地改。
- ⇒ 而 `Docs/ERROR_LOG.md` 那一句**現在可以寫**：我剛查過它**乾淨**（`git status --short --` 無輸出、`diff HEAD` 無輸出 ⇒ 先前那個 ` M` 的主人已經提交）⇒ 附加一段再 `commit -o` 是安全的，**而動手前要再看一眼**。

### A3 本體

- **20 列 ＝ 3 ＋ 17**（讀回來的，不是圖），第四列是「原作濾鏡 · 昼」，鍵 `studio:<no>`。`StudioFilterNoForKey` 把 `studio:`、`studio:x` 判成**不是**濾鏡鍵 —— 因為 `Atoi` 會答 0，**而 0 正好是「昼」** ⇒ 一個壞鍵本來會靜默選到第一條。面板、ini 檢查與守門**問同一支**。
- 解析放在面板，因為模組方向是 `OKStudio → KKUnityBundle`（`KKUnityBundle` 呼叫不到 `OKStudio`），而 `OpenKoikatsu` 兩邊都到得了 —— 和 A2 的 identity LUT 同一個方向問題。
- **兩支 `Set…` 都留著不是重複**：文字那一支記**路徑**（載得回來），texture 那一支記一張**別人持有**的貼圖（`FOKStudioCatalog` 的 `TStrongObjectPtr`，所以這邊是 weak handle）⇒ 合成一支會讓自訂 PNG 那張 transient 貼圖**沒有主人而被回收**。
- **「值（身分）永遠不是那個字」多一層：身分也不可以當參數穿過文字表。** 第一版把濾鏡名當 ICU 參數 `{name}`，讀回來是「原作濾鏡 · **晝**」而目錄寫的是 `昼` —— 成因 `ok-rules/src/locale.rs:434`：**鍵名含 "name" 的參數會套 `tr::script_name`（zhconv），而那是刻意的**（卡片的名字）。修法是那一列**在表外面組**（`OKReaderT(group) + " · " + 名字`），缺鍵的兩句把 `{name}` 改名成 `{which}`（一個帶中文的自訂 PNG 路徑同樣會被轉）。守門是三條編譯器看不見的性質。**而抓到它的是把控制讀回來**（今天第三次）。
- **兩件它自己踩到的**：①**A1 的守門當場抓到它** —— 第一版留了一個 `OK_NO_LUT` 的讀又加一個 ⇒ `calls=4`（預期 5）、`OK_NO_LUT` 2，**正是 A1 存在要防的兩個開關**（一道守門在落地同一天付清）；②`StudioStripConverter` 的量化以下反面臂（已裁）。
- **七條守門全綠，同一趟綠的建置**。其中兩條的設計值得記：
  - `StudioFilterLutIdentity` `hashed=17 of 17`，17 個 hash **逐筆等於 `f398b1d16` 那一趟記下來的表** ⇒ 拆 `FilterLut` 是純重構（比較對象帶來源與日期）。
  - `StudioFilterReachesPostProcess`（新）`checked=17 of 17 wrote=34 distinct=17`：斷言**送到 post process 的那張 LUT** 的 mip0 SHA-1 等於目錄那一張、`bOverride` 真、強度 1、我們的 volume 恰好 1、每筆 `wrote=2 of 2`。**而它明寫自己和 `StudioFilterKeys` 不是同一個斷言** —— 缺陷正好住在兩者之間（面板解析了一張而 actor 寫了另一張；或寫到相機沒寫到 volume）；**而「17 個 hash 互不相同」是它的正控**：少了它，「每一個都拿到 filter 0」會**逐列通過**。
- **兩張圖**：底 **0.089**（A2 那趟 0.088 ⇒ 跨趟穩定）；`Lut_Invert` mean **71.960**（底的 808 倍，原尺寸是真的反色）；`Lut_Flat` mean **1.762**（底的 20 倍，細微的也量得出來）**而 `changed>80` 是 0** ⇒ 那一欄只抓劇變，今天第三次。
- **三種壞鍵各一筆，全部落回原作預設並說出是哪一個**：`studio:999`／檔案不在／檔案在而**528×720 不是 256×16**（尺寸檢查真的響，而訊息指名尺寸）。三筆的組合框都讀回 `原作預設`；重開還在。
- **沒量的，它自己列齊**：一張卡一個機位；17 條只拍 2 張，其餘由 hash 守，**而 hash 守的是送進去的那張表、不是畫面上的樣子**（recipe 以外的東西把它吃掉，hash 照樣會過）；挑檔對話框是手動的。

### 裁決

**(R1) 收下 A3。** 三件最值錢：`Atoi` 答 0 而 0 是第一條（一個壞鍵本來會靜默選到「昼」）／兩支 `Set…` 的所有權理由（合成會讓那張 transient 貼圖沒有主人）／`StudioFilterReachesPostProcess` 明寫它和 `StudioFilterKeys` 之間住著什麼缺陷，**並且給那個比較一個正控**（17 個 hash 互不相同）。

**(R2) 「身分也不可以當參數穿過文字表」進 `Docs/ERROR_LOG.md`** —— 那個檔現在乾淨，附加一段再 `commit -o`（動手前再看一眼 `git status --short --`）。而那一條要帶成因（`locale.rs:434` 鍵名含 "name" 的參數會套 zhconv，**而那是刻意的**）與那個轉頭咬人的細節（帶中文的自訂 PNG 路徑同樣會被轉）。

**(R3) 我的 R4 框錯了，已進 AGENTS**：那 17 條**不是 cooked 資產**，沒有一個 pak 會含它們 ⇒ 「在不在 pak 裡」是範疇錯誤。正確的問法是「它是誰讀的、怎麼讀的」：Rust／普通檔案 IO ⇒ 問 manifest、打包自檢、以及那個套件帶不帶資源檔。**而共有的那一格仍然開著**：一個真的打出來的套件自己跑一趟，而 `package_studio_smoke.lua` **今天沒有任何一條斷言提到濾鏡** ⇒ 補那一條斷言（套件裡開卡、設 `studio:13`、讀回控制值與送到 post process 的 LUT hash）。**立一列，不在這一刀裡。**

**(R4) 下一步：D（裝 mod）。** 而那條滤镜 smoke 斷言排在 D 之前或之後都行，看它手上的順序 —— 它是「打完包要走一輪」的一格，不是 A 的一部分。

## 一之三百〇四　`N_move2` 結清（`8568660ce`）：**101 張卡上 `move2` 由 0 變 35（19 張）、`315 ＝ 35×9` 正好、其餘 4,437,980 個值逐字不變** ⇒「display only」從模組的契約升成一筆讀數；而它順手找到**前兩趟 UE `Succeeded` 是 `0 action(s)`** 的機制

`8568660ce`（`model_flags.rs`、`appearance.rs`、`Docs/ERROR_LOG.md`，+207/−3，未推送）。

### 讀數

- **缺陷**：`.contains("N_move2")` 問一個成員全部過 `to_ascii_lowercase` 的集合（`unity.rs:1468` 存、`:1490` 插進回傳的那一份）⇒ **從寫下那天起恆為 false**；而那個事實 11-19 就在帳上（`ERROR_LOG:7807`），**這個消費者躺了十九天**。
- **影響面**（改前改後同一支儀器、同一個 root、`catalog_items=39133`、同一份 101 張卡）：`move2_true` **0 → 35**（19 張卡：C029 5、C006 3、C011 3…）；`worn`／`worn_null` 兩趟都是 **767 / 0**。
- **`worn_null=0` 是拆開那個合併計數才看得到的一格**：767 個穿著的配件**每一個都有錄好的節點名集合** ⇒ 改前那 767 個 `Some(false)` **不是「沒錄」，是答錯**。
- **逐值比**：`compared=4437980 rows_changed=315 move2_changed=35 violations=0`，而 **`315 = 35 × 9` 正好** —— 那個整除同時說明**那 35 個槽的 `parent_editable` 全為真**（免費的推論）。`violations=0` ⇒ **「display only」從模組注解的契約升成一筆讀數**。登記只寫 UI 層、不帶畫面預期。
- **守門**：needle 那條**斷言兩半**（命名遊戲那個節點 ＋ 拼成查詢存的樣子 —— 單斷言一半是空的）；三態那條含 `Some(true)`（這棵樹上從來沒出現過 ⇒ 只能這樣斷言）。反面臂兩條、都編得過、都先用 `git diff` 證明套上了：大寫 ⇒ 101（**needle 那條紅、三態那條照樣綠，因為它測純函數** —— 那一句寫對了）；`None⇒Some(false)` ⇒ 101。比對工具自己也有 A/A（101 張對自己 0 差異）與三個毒化臂。
- **驗證**：`cargo check` ×2 EXIT=0；全量 `cargo test --release --lib` **680 passed; 0 failed; 574 ignored**；UE 兩個目標**強迫重連**（只改 `KKRustExtract.cpp` 的 mtime、內容 SHA 逐字相同）⇒ editor `14 action(s)`＋三條 `Link`、game `11 action(s)`＋`[10/11] Link`，都 Succeeded。

### 兩條 follow-up（都未修）

1. **`0 action(s)` 的機制（`ERROR_LOG:16997`）**：①`cargo check` 不產出 `.lib`；②`build-release.cmd` 實際跑 `--no-default-features` 而 **echo 沒寫**；③**三個 fingerprint 並存使 `ok_extract.lib` 的 mtime 會往回走**；④裸跑那一行少了腳本的 `RUSTFLAGS` ⇒ 第三份 artifact。
2. **game 目標不跑那個 PreBuildSteps** ⇒ 它連結的是「誰最後跑過 cargo」留下的那一份，而其中一趟 game 的 Link **吃到預設 features 的 lib**，而出貨組態是 `--no-default-features` ⇒ **兩個目標在「誰把 lib 建成對的組態」上不對稱**。
3. 殘餘（有界）：那 35 個是這 101 張卡穿到的；庫裡帶 `n_move2` 的是 **84 個 prefab／24 個 bundle**（11-19 的讀數，照實留著沒重數）⇒ 穿著其餘那些的卡會第一次看到那九列被提供，而這一趟沒有一張穿它們。

### 裁決

**(R1) 收下 `8568660ce`，`N_move2` 結。** 三個形式最值錢：**`worn_null=0`** 把「沒錄」換成「答錯」（拆合併計數那條規矩的第二個實例）／**`315 = 35×9` 正好**，而那個整除**免費地**證明了那 35 個槽的 `parent_editable` 全為真／**`violations=0` 在 4,437,980 個值上**，把「display only」從契約升成讀數。

**(R2) 而「大寫那一臂讓 needle 那條紅、三態那條照樣綠，因為它測純函數」那一句要留著** —— 它正是 A1 那一刀的教訓（**一個測純函數的守門不守接線**），而這一次是同一個人在同一趟裡自己認出來的。

**(R3) `0 action(s)` 那一筆進 AGENTS，它是「`compiled=0` 要指名前一趟」同一天的第二個實例 —— 而這一次找到了機制**：不是「沒有過期的檔」，是**那個產物的 mtime 往回走**。憑據改成**非零的 `action(s)` ＋真的 `Link` 行**；拿不到就強迫重連（改來源檔的 mtime 而內容 SHA 不變，並把「內容沒變」寫出來）。附帶：**一個 echo 和它實際跑的指令不一樣，是一行會說謊的 log** ⇒ 下一個人會照 echo 重現它，然後得到第三份 artifact。

**(R4) follow-up 2 比一列大：它碰到這個專案的驗證行。** 「改到共用程式碼要實際建置兩個目標並確認連結成功」今天只保證**連結了某一份 lib**，不保證它是出貨那個組態 ⇒ **下一刀**，而**先搜**（我今天已經兩次派了做完的事）：那個不對稱樹上有沒有人修過／`build-release.cmd` 有沒有別的呼叫點。修法是讓兩個目標都把 lib 建成同一個組態，**守門是一個記著 feature set 的戳、兩個目標各自斷言它**，而那支腳本說謊的 echo 同一刀改掉。
> **而影響面未量**：兩個 feature set 之間差什麼**沒有人讀過** ⇒ 不要據此回退任何東西，也不要先去通知各線「你們的驗證行無效」—— 那一句要等「差什麼」那一讀。

**(R5) 殘餘照它寫的留著**（84 個 prefab／24 個 bundle 是 11-19 的讀數、沒重數；這 101 張沒有一張穿其餘那些）。

## 一之三百〇五　**「先搜不要落刀」這一次抓到的是「前提是假的」** —— A 線的 follow-up 2 被它自己的第一步取消（`644c6d068`）；而我已經把那一條寫進 AGENTS，例子現在就地換掉

### A 線（`644c6d068`，只改 `Docs/ERROR_LOG.md`，就地更正）

- **數呼叫點**（照裁決，含 `.Build.cs` 與 `.Target.cs`）：`KKUnityBundle.Build.cs:62` 與 `KKRuntimePose.Build.cs:33-35` **對每一個 Win64 目標都跑 `build-release.cmd`（game 也跑），只是吞掉輸出** ⇒ **game exe 連結的一直是出貨組態**。
- 兩個 feature set **只差 `fsbex` 的四個 CLI 子指令、ABI 無差**。
- ⇒ **follow-up 2 的結論是假的**，而那一刀取消。

**(R1) 收下，而這一筆的價值在處方而不在結論**：「先搜不要落刀」前兩次抓到的是**「這件事已經做完了」**，這一次抓到的是**「前提是假的」** —— 同一個處方，兩種收穫，而第二種更貴（照那條 follow-up 落刀會去接一條不存在的缺陷，然後替它登記一個守門）。

**(R2) 我那條 AGENTS 的例子現在是假的，已就地換掉。** 原本寫的是「兩個目標都連結成功可以在兩個目標連結了不同組態的產物時成立」—— 那個一般陳述現在**沒有實例**，而照我自己的規矩（**一條規矩的例子錯了，傳得比一支錯的程式更遠**）它不能留著加一句註記了事。換成那一筆真正的機制：**一個被吞掉輸出的前置步驟，它跑了和沒跑在建置 log 上長得一模一樣** ⇒ 要判它跑不跑就去讀宣告它的那幾行，不要從「log 裡沒看到它的輸出」推；而**一個會吞掉輸出的步驟值得讓它印一行**（跑了、用哪個組態），沒有那一行，下一個人會把同一條推論再寫一次。

**(R3) 而「影響面未量，不要先往外說」這一次救了三條線。** 那條 follow-up 若照當時的樣子通知出去，三個 session 的驗證行都會被一句假的話作廢 —— 而那一句當時看起來只是謹慎。**`0 action(s)` ／ mtime 往回走 ／ echo 說謊**那三件**仍然成立**（它們是量到的），只有那條 follow-up 死。

**(R4) A 線下一步：`_LineColor` 對 `_linecolor`。** 而這一次**我自己先搜過**（照我那條新規矩）：帳本 9 筆／`ERROR_LOG` 3 筆，其中 `ERROR_LOG:4723` 只記了「原生材質 JSON 同時含兩個鍵」當成 PowerShell 解析的注意事項，**那條兩條路各自決定而值不同的缺陷沒有結**；而另一個候選（101 張的 `OKCARD size` 比例）帳本自己寫著「不擋任何事」⇒ 不派。
那一刀的形狀：**我們每個材質同時帶著 `_LineColor` 與 `_linecolor`**，身體上兩個值不同（alpha 0.251 對 0.125，c12 是 0.502）；而 **UE 的 `FJsonObject` 是不分大小寫的 TMap、後出現的蓋掉前面的 ⇒ UE 固定拿到 `_linecolor`**（0.125，決定的），而 **Rust 自己的 `line_color` 欄位那條路（`unity.rs:617`，完全同名優先）取到 `_LineColor`（0.251）** ⇒ **兩條路各自決定，而值不同。**
先做三件，**而第一件是寫入者標籤、不是讀碼**：①那兩個鍵各是誰寫的（兩個寫入者，照 `#[track_caller]` 那一族；而第一候選是「Forge 來源材質的鍵是小寫」那一筆 —— 若是，它們是**同一個邏輯參數的兩個來源**，而不是兩個參數）；②**分母**：101 張卡裡有幾個材質同時帶兩個鍵而值不同（照「只差大小寫的鍵對」那條，先報那個數）；③**哪些消費者讀哪一條**（已知有界：KKUTS 與 ForgeSkin 的 forward 與描邊 uniform 表裡都沒有 `_LineColor`，只有頭髮描邊、Emission、Studio 那幾支會讀）。
⇒ 讀完**先報**，不要連著落；而登記要帶**「統一之後哪一族的畫面會變」**（頭髮描邊是面積大的部件）。
⇒ **而那兩個鍵可能根本是兩個參數** —— 照 `_outline` 對 `_OUTLINE` 那一筆（只差大小寫的一對，其中一個由 keyword 驅動）⇒ **逐個讀宣告，不要統一假設它們是同一個**。

### e-painpoints（濾鏡 smoke）

- smoke **重跑全綠**，新那一步讀到 `ships the 原作 screen filters ok 20 rows (3 + 17); picked 原作濾鏡 · グリーンアクセント` —— 列數對上套件自己的 `studio_items.json`。
- **而修掉那個 `{}` 一下修好三步**：`switches through every language` 先前那個 FAIL **也是同一個成因**（它內部同樣呼叫 `ui_widgets {}`）⇒ 「跑完看它還在不在」的答案是**不在了**。
- 正在跑三條反面臂（計數、檔案不在、舊建置的 skip 路徑），跑完重建、提交，再進 D。

**(R5) 「三步一個成因」要寫進那一筆的回報**，照「一個以 X 為單位的計數會把一個成因乘上 X」：那不是修好三件事，是**一個成因**，而相異成因數是 1。而它和 12-08 那條（`call(tool, {})` 把空表編成 `[]`，而 ok-game-mcp 自 `1d4411988` 起只收 object）是**同一條**的第二次發作 ⇒ 那一條的處方要升級：**不是「下次注意」，而是讓那個 helper 不可能產生 `[]`**（空表一律編成 `{}`），否則同一個成因會在第三步上再乘一次。

## 一之三百〇六　濾鏡那一步的守門落地（`d7090edc2`）：**一個成因、三條紅線，相異成因數 1**；而「打完包要走一輪」在這棵樹上**按構造跑不了** —— 量到的分母是 `Saved/StudioRelease` 下 0 個 `.exe`

`d7090edc2`（5 個檔，全是它自己的，用 `commit -o`；我核過：`Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md`、`OKDisplayFilter.spec.cpp`、`package_reader_smoke.lua`、`package_smoke.lua`、`test_package_smoke_body.lua`，+175/−5）。

### 它做對的幾件

- **一個成因、三條紅線**：截圖／換語言（內部也呼叫 `ui_widgets {}`）／新那一步，三個 FAIL 訊息**逐字相同**（`the arguments must be a JSON object, got []`），helper 改一處三步一起綠 ⇒ 帳上與提交訊息都寫「相異成因數 1」，不寫成修好三件事。
- **處方升級成「不可能」**：收成具名的 `package_smoke.body(payload)`（空表／nil 一律 `"{}"`），配一條**純 Lua** 的反面臂 `Tools/tests/test_package_smoke_body.lua`（不必套件、不必開卡）—— 正面 `Ran 2 tests … OK`；改回 `json.encode(payload or {})` ⇒ `FAIL: no arguments is an object, not an array`。**那是我要的那一半**：讓它不可能產生 `[]`，而不是「下次注意」。
- **自我校準的不變式，不是門檻**：列數必須等於 **3 ＋ 套件自己 `studio_items.json` 宣告的濾鏡數**，再挑最後一列、`ui_set` 之後把控制**讀回來**要求 `filter_status` 空。而「只有三列」的兩個意思**分開了**：沒有 `filter_studio_group` 這個 id ⇒ 早於 12-08 的建置，skip 並**說出是哪一種**；有那個 id 而列數不對 ⇒ 資料沒進套件。
- **守門的邊界寫進注解**：那個 hash 守的是**送進去的那張表**，不是畫面 —— 寫入之後的任何東西（不讀 `ColorGradingLUT` 的 recipe、疊在上面的第二個 post process、別處的強度）都能原封不動通過它；畫面那一半 12-08 只手量過 17 條裡的 2 條。
- **§I.17 那個落點就地更正**：這一刀欠的是讀卡器那一支；Studio 自己那條（`OKSceneDocument.cpp:2449`）早於這一刀、是另一格。
- 它自己記下：那一趟用管線接了 `tail`，`ARM_EXIT=0` 是 `tail` 的結束碼不是 lua 的 —— 憑據是那行 `FAILED (failures=1)`（「一個包裝指令的結束碼是最後一步的」那一族，又一次）。

### 裁決

**(R1) 收下，而最值錢的是臂 1 順手暴露的那一個。** 它印出 `has 20 rows … so it should have 20` —— 條件用 `4 + declared` 而訊息寫死 `3 + declared`，**同一個數字寫了兩次** ⇒ 進 AGENTS：**一條反面臂的條件與它的訊息把同一個數字寫兩次 ⇒ 它響的時候那句話可能是假的**，而那是「不要寫第三份清單」住在守門裡的樣子（期望值是一份清單，訊息是它的第二份副本；兩份漂開時，響的那一刻讀到的是錯的那一份）。**而抓到它的是真的去跑那條臂並讀它印了什麼** —— 一條只被寫下來、沒有被讀過輸出的臂，和一條訊息自相矛盾的臂長得一模一樣。

**(R2) 「在真套件上未跑」那一列我核過，而它比它自己寫的大。** 它寫「這台機器上沒有任何真的套件」⇒ 我量了：`Saved/StudioRelease` 下 **0 個 `.exe`、0 個 `PACKAGE.json`**（九個資料夾全是 modkit／`.okmod`／log）⇒ **這棵樹上跑不起來任何一個套件**
⇒ 那不是「這一刀還沒驗完」，是**「打完包要走一輪」這條規矩在這棵樹上按構造不可做** ⇒ 進 AGENTS，並把它寫成**兩欄報**（①自測：臂響了幾條、正面綠沒有／②在真套件上跑過沒有，第二欄寫「不可做」而不是空著）。
⇒ **而要讓第二欄可填，成本是打一次完整的包（cook ＋ UAT）** —— 那是一刀、要排 slot，不是順手做掉的 ⇒ **現在不排**（這條線的主線是痛點九條，而那一打包會吃掉一整個 slot 窗口）；它自己一列，而**在它之前不要把任何一條新的 smoke 斷言算進「走過一輪」。**

**(R3) 放行進 D（應用內重建 mods 索引）。** 而 D 的第一步照舊是**先搜**：重建索引這條路上帳本已經有一整套規矩（**先 `cargo build --release` 再重建、重建後 UE 兩個目標都要再建一次、重建前備份 `base_v1`、前後各跑 `verify --sample N` 對照**，而 `write_mods_index` 會刪掉遊戲樹的兩個索引檔 ⇒ 跑前備份是**檔案複製**不是記憶體快照）⇒ 落刀前把那幾條逐條對一次，並明寫「這一刀碰不碰 `sources.okidx`」。

## 一之三百〇七　`_LineColor` 對 `_linecolor`：**協調者與子線各讀了一跳、各自宣告「UE 固定拿到 X」，而兩個 X 相反** ⇒ 那一列是**未判**，不是潛伏也不是缺陷；而 A 線量到的那一組數字（對卡片的）全部成立

`3d31856b8`（只加一個 `#[cfg(test)] #[ignore]` 的卡片 oracle，未推送；沒落任何刀）。

### A 線量到的（對**卡片**那一側，成立）

```
cards=101 ok=101 err=0 parts=4064 materials=4064 colour_keys=38922
case_pairs=1928  of_which_values_differ=1337   linecolour_pairs=786  linecolour_differ=597
linecolour_only_lower=0  only_upper=1621  neither=1657        786+0+1621+1657 = 4064 ✓
```

- **`only_lower=0`**：沒有任何材質「缺大寫而帶小寫」；而**那個加總同時說明沒有第三種拼法**（「分組和 ＝ 獨立量到的總數」那條規矩，又一次付清）。
- **這一族比 line colour 大得多**：1928 對只差大小寫的鍵對裡只有 786 對是它，同一份輸出裡還有 `_ShadowColor`／`_shadowcolor`、`_OverColor3`／`_overcolor3` ⇒ 整個 Forge property set 以兩種拼法並存，**1337 對值不同**。
- **消費者逐行分過**（照「綁定不等於 shader 讀它」）：真的綁進 cb 的 `_LineColor` 只有 `OutlinePrograms.inl:239`／`:371`（offset 64）、`:1663`（336）、`ForgeEmissionBindings.inl:27`（352）、`ForgeStudioBindings.inl:43`（528）；其餘 15 個檔是**預設**列。而 `KKUTSOutlinePrograms`／`KKUSSOutlinePrograms` 綁的是 **`_LineColorG`**（`:383` 由 `_LineDepth` 算的）—— **兩個不同的參數**。
- 它兩件沒量的都照實寫了，而**「寫入者標籤要在帶遊戲那條路上量」那一句自己先攔住了一個 0**（`unity.rs:4019` 在開 OK 卡時不會跑 ⇒ 否則會拿到一個「儀器不在那條路上」的 0）。

### 而兩邊的結論都不成立（我核過程式）

- **A 線寫**：`KKRuntimeSharedMaterial.cpp:319-320` 的 `Values` 是**明寫 case-sensitive** 的 TMap、`:360 FindValue` 先查完全同名 ⇒ 「`_LineColor` 在場時 UE 拿的就是它」⇒ 那一列是潛伏。
- **我先前寫**（這份帳本自己的舊讀數）：UE 的 JSON map 不分大小寫、後出現的蓋掉前面的 ⇒ 「UE 固定拿到 `_linecolor`」。
- **而 `Values` 是靠迭代 `(*Floats)->Values`／`(*Colors)->Values` 填的**（`:323-324`）—— 也就是**我讀的那一跳** ⇒ 上游若把兩個拼法摺成一個，下游那個大小寫敏感的 map **按構造只會收到其中一個，而它救不回來**。
- **而上游的政策還沒讀**：`FJsonObject` 繼承 `FJsonObjectSharedStringStorage`（`FStringType = UE::FSharedString`）或 `FJsonObjectStringStorage`（`FStringType = FString`）之一（`Dom/JsonObject.h:99`／`:248`／`:237`／`:309`），**由一個 build 開關決定**，而兩者的大小寫政策各自沒讀。
- ⇒ **那一列回到未判。** 既不能寫「潛伏、分母 0」，也不能寫「缺陷」。

### 裁決

**(R1) 進 AGENTS（已落）：一個值要經過兩個容器，而兩個容器的大小寫政策相反 ⇒ 讀其中任一個都會得到一個有信心的、錯的答案。** 而「我讀了消費者」聽起來正是對的做法 —— 這一筆裡**讀消費者的那一位得到的答案是反的**。做法：說「X 固定拿到 Y」之前把那條路上每一個容器各寫一行（哪一個、什麼政策、誰填它）；而**在上游量到的分母，對下游那個容器裡有什麼什麼都沒說**（`only_lower=0/4064` 是對卡片量的，在 UE 之前）。

**(R2) 它提的那道守門可能是空洞的。** 「斷言那兩處保持大小寫敏感，反面臂換回預設 ⇒ 必須響」—— 那條臂**會**響（`_shadowcolor`／C024 那條查找路徑仍在），**而它名義上那件事（1337 對全靠這個 map 擋著）不會被它守到**：上游摺疊時，這個 map 從來沒有同時收到兩個拼法 ⇒ **一條反面臂會響，不代表它守的是它名義上那件事**（和「identity 進 identity 出的正控對權重恆為真」同一族）。那個 1337 要守的是**跨兩跳**的斷言：兩個拼法都到得了，而消費者取到正確的那一個。

**(R3) 下一步只有一件，而它免費且決定性：量消費者最後真的拿到哪一個值。** `OK_MATERIAL_BINDING_AUDIT`（`:395-400`）本來就印最終的 `_LineColor` ⇒ 它在兩跳之後，兩種政策都分得開。要繞開 runner 清 `OK_` 變數那一層（`run_kk_card_shot.lua:153`，照「一個開關送不到被測路徑有三種方式」那條）。配一個**讀得出差別的輸入**：挑一張那 597 對之中、兩個值差得看得出來的卡（`cf_m_tooth` 的 0.5019999 對 0.5019608 差 4e-5 ⇒ **那張分不開，不要用它**）。
⇒ 拿到之後兩支都要寫出來：取到 `_LineColor` ⇒ 下游那一跳說話，A 線的結論成立、那一列是潛伏；取到 `_linecolor` ⇒ 上游摺疊，那是一條**活的**缺陷，而範圍是 1337 對而不是 597 對。
⇒ **而那個 build 開關（`FSharedString` 對 `FString`）順手讀一行**：它決定上游是哪一支，而兩支的政策要各讀一次 —— 不要假設它們同義（照「同義不代表我們讀的是對的那一張」）。

## 一之三百〇八　`_LineColor`：**三跳讀完、無缺口 ⇒ 摺疊是讀出來的，而範圍是 1337 對**；那一列從「未判」升成「機制已讀出、影響未量」。而我裁的那個「免費且決定性」的量測**在這族群上不可做**

`26d0359bd`（只動 `tests.rs`，無行為改動，未建 UE；它撤回自己 `3d31856b8` 的結論）。

### 三跳（每一跳都有行號，兩支儲存各讀一次）

1. **送出的順序**：`ok_part_material_metadata`（`ffi.rs:2506-2512`）序列化 `source_material`，`colors` 帶 `serialize_with="crate::ordered::map"`、`ordered.rs:9-11` 收進 `BTreeMap` ⇒ **按位元序**：`_LineColor`（`L`=0x4C）**先**、`_linecolor`（`l`=0x6C）**後**。
2. **上游摺疊，後者贏，而且是整個元素**：`AddValueToObject` → `SetField` → `JsonObject.cpp:68-70`（shared-string）與 `:159-161`（FString）**兩支都是 `Values.Add`**；兩支的 key funcs 都不分大小寫（`SharedString.h:100-107` 的 `UEOpEquals` 用 `ESearchCase::IgnoreCase`、`:132-135` 的 `GetTypeHash` 照內容算；`FString::operator==` 同樣）；`UE_USE_COMPACT_SET_AS_DEFAULT 0`（`ContainerAllocationPolicies.h:1912`）⇒ `SparseSet.h.inl:496-512` 的 `MoveByRelocate`，注解逐字「replace the existing element with the new element」⇒ **連鍵帶值取代整個元素**。`UE_JSONOBJECT_LEGACY_STRING_KEYS 0` 只選哪一支儲存，**兩支政策相同**（照裁決各讀一次，沒假設同義）。
3. **下游救不回來**：`KKRuntimeSharedMaterial.cpp:319-320` 那個 case-sensitive 的 `Values` 是 `:323-324` **迭代那個已摺疊的物件**填的。

⇒ **範圍 1337 對**（不是 597）；非 KKUTS／KKUSS ⇒ `:360` exact-first 查不到 ⇒ **取 uniform 預設**；KKUTS／KKUSS ⇒ `ToLower()` 回退 ⇒ **取小寫那一筆**。

### 裁決

**(R1) 那一列不留在「未判」，升成「機制已讀出（三跳無缺口）、畫面影響未量」。** 三跳每一跳都有行號、兩支儲存各讀一次、`MoveByRelocate` 的注解逐字引了 ⇒ **摺疊不是推論，是讀出來的**；沒讀的只有「它在畫面上看不看得出來」。寫成「未判」會讓下一個人把這三跳再推導一次（而那正是這一族最貴的那一步）。⇒ 帳上那一列的三欄：**機制＝已讀出／範圍＝1337 對（分母來自 101 張卡的 oracle）／影響＝未量**。

**(R2) 我裁的那個量測不可做，而那是我的錯，是同一條規矩的第二次付錢。** 我寫「`OK_MATERIAL_BINDING_AUDIT` 本來就印最終的 `_LineColor` ⇒ 免費且決定性」—— 而 ①它印的是 `B.Vectors` 裡的鍵（**只印 layout 宣告過的**）且 `!Outline`，而 `_LineColor` 真綁進 cb 的只有描邊與 ForgeEmission／ForgeStudio ⇒ 人物卡上那一行多半不出現；②被審計的名字裡三個**在查找之後被覆寫**，剩下由查找決定的四個在 4064 個材質上只差大小寫的配對**各自是 0**（活性：姊妹 oracle 1928 對）⇒ **挑不出一個它看得見又讀得出差別的輸入**。
⇒ 進 AGENTS，而**那條舊規矩升級**：這一次我**指名了欄位**而仍然錯 ⇒ 指名之外要問那一欄的**值域**（列舉的是宣告還是查找結果、哪幾個在它之後被覆寫、那個族群裡有沒有它看得見又讀得出差別的輸入）。

**(R3) 它提的最小儀器比我裁的那個對，放行。** 印上游物件的 `(*Colors)->Values.Num()` 並和我們送出的鍵數並排 —— **不依賴任何 layout 宣告、不依賴描邊與否，少一筆就是摺疊本身被量到**，而它落在**對的那一跳**上。那是「量輸出比擴大掃描便宜而且更完整」的同一條：量機制本身，不量它的下游影子。它在 `KKRuntimeSharedMaterial.cpp`（三組共用）⇒ 一次 UE 重建 ＋ 一個 slot：**先 `may-build`、單獨讀它的結束碼**（不要接管線）、`-MaxParallelActions=8`、握 slot ≤20 分鐘、用完關掉 Unreal 並 release。守門等那一讀之後設計，而它要**跨兩跳**（兩個拼法都到得了 ＋ 消費者取到對的那一個）。

**(R4) 那個錯誤住在同一筆提交的兩處、一對一錯 ⇒ 進 AGENTS。** oracle 的 doc 注解寫「later key by byte order silently wins」（對），而同一筆的提交訊息結論相反（錯）—— **讀的人照摘要走**。它就地改掉了不成立的那一處，那是對的處置。

**(R5) 它不碰 `Docs/ERROR_LOG.md` 是對的（`-o` 的洞①），而那個洞有第二個方向要先說。** 那個檔上現在有**兩線的改動混在工作樹裡**（量到：未提交 **+91 行**，含 reindex 快取那一則）⇒ **下一個用 `-o` 提交那個 path 的人會把另一線那一則一起帶走**。那不是誰的錯，是那個洞的另一半 ⇒ 處置：那一則**先放在自己的計畫文檔裡**，等那個 path 乾淨了再搬進 `ERROR_LOG`；而規矩那一句補上這個方向。

## 一之三百〇九　摺疊**量到了**（A 線的新儀器，一張卡摺掉 42 個 colour 鍵、9 個 float 鍵，110 個綁定當負控）；D1 落地（`c91485325`）帶出一條「只有長命行程會踩到的路」；而兩線**互相禮讓**把 `ERROR_LOG` 讓成了沒人提交

### A 線（R3 的儀器，第一趟就把摺疊從「讀出來」變成「量到」）

跨 ABI、兩側同一筆提交：`ffi.rs` 的 `ok_part_material_metadata` 多送 `colors_n`／`floats_n`（我們送出的鍵數），`KKRuntimeSharedMaterial.cpp` 在 `:324` 之後、`OK_MATERIAL_KEY_FOLD` 非空時印 `sent / folded / lost` —— **不依賴 layout 宣告、不依賴描邊與否**；缺欄位印 `?` 不是 0（照「解析失敗不可以產生一個通過的值」）。

`CrowdAPNG/C000.png`，讀卡器 editor `-game`：

```
rows=149  unparsed=0        （regex 覆蓋每一行，免費的檢查）
outline0=101 outline1=48    （描邊那一趟也印 ⇒ 審計看不到的那一半這裡看得到）
colors '?'=0 floats '?'=0   （兩個新欄位都到了）
colors: lost>0 的綁定 30、摺疊掉 42 個鍵   o_body_a 16→15、cf_O_face 13→12
floats: lost>0 的綁定  9、摺疊掉  9 個鍵   cf_O_namida_S/_M/_L 各 39→38
兩邊都 0 的綁定 110                        cf_O_noseline／cf_O_mayuge／cf_O_eyeline_kage／cf_O_eyeline
```

⇒ **正負兩臂在同一趟裡**，而「開關到了」的憑據是那 149 行只有帶著環境變數才出現。
⇒ UE 兩個目標都是**非零 action ＋ 真的 `Link` 行**（editor 19、game 6，`[5/6] Link`）。
⇒ **還沒提交**：全量 `cargo test --release --lib` 在跑，它不把一個還沒拿到的數字寫進驗證行。

**(R1) 收下，而那一列的三欄改成：機制＝已讀出並量到／範圍＝1337 對（卡片側）＋一張卡 51 個鍵（UE 側）／畫面影響＝未量。**

**(R2) 它順手命中的那一格自己一列**：`cf_O_namida_S/_M/_L` 的 **floats 也在摺疊**，而摺掉的是哪一個 float 鍵**還沒讀**（姊妹 oracle 目前只數 `colors`，要擴到 `floats`）—— 未量、而它照實標了。眼淚那三個部件同時命中 ⇒ 第一候選是同一個鍵名在三個部件上重複，不是三件事。

### e-painpoints（D1，`c91485325`，不碰 UE、不碰 `sources.okidx`）

- `modsindex::reindex(lib, mods_dir)`：整庫重建、不補列（`archive.id` 就是名次），丟掉這個行程記著的舊答案（庫的 handle ＋ `gamefs` 世代加一），CLI 的 `--oklib mods-index` 從此走同一段 ⇒ **不會有第二份走訪順序慢慢漂開**。
- **量到的兩件**：①**Windows 不讓你替換這個行程自己開著的檔** ⇒ 一次「重建」以存取被拒結束而重建一次都沒發生，**而 CLI 從來沒撞到，因為它跑完就結束** ⇒ 進 AGENTS（見下）；②那個 `debug_assert`（「建索引必須在庫還沒 activate 之前」）讀卡器按構造做不到，而**真 `mods/` 的讀取不會被庫的紀錄接走**（逐層讀出來的）⇒ 計畫裡「reindex 自己那條路上要失效的一層」**列錯了一層，已就地改**。
- **臂②在這個平台上做不出來**（被拒絕的正是「寫」那一步，那個狀態不存在）⇒ 寫成未覆蓋，不寫成已驗。**臂 A 第一次沒響而編輯確實套上了** —— 四個小寫名字在 NTFS 上本來就是排序過的 ⇒ 換成 `m/a/Z/B` 才 FAILED（那是「一條臂的擾動按構造到不了輸出」的同一族，而這一次是**夾具本身已經在它要打破的那個狀態裡**）。
- **四條紅不是它的，而它是用還原證明的**：把自己三個檔還原成 HEAD 再跑，四條逐條同樣 FAILED，而 `filtered out` 從 1255 變 1251 **正好是它新加的四條** ⇒ 還原真的套上了。

**(R3) 收下，而 §D.1c 那條硬約束要跟著 D2 走**：那個按鈕**不可以在開卡途中跑**（要支援得把 `Db` 的連線改成可關可重開）。D2（UE 那一半）未做，照它的順序排。

### (R4) 兩線互相禮讓，把 `ERROR_LOG` 讓成了沒人提交 —— 我量過，而那個結已經自己解開了

兩邊**各自**讀了那個 path、各自看到對方未提交的那幾則、各自把自己那幾則撤出來（兩邊都照 `-o` 洞①做對了）。而我量下去**那一刻那個 path 上只剩 e-painpoints 的三則**（+48 行，三個 `## 2026-12-08` 標題：Windows 替換檔／反面臂沒響／那張快取清單列錯一層），A 線的已經搬進 `Docs/KK_CARD_DATA_A_LINE_20261208.md`（未追蹤）
⇒ **e-painpoints 現在就可以提交它那三則**，而它讓的那個對象已經不在。
⇒ 進 AGENTS：**「我不碰那個 path」是按一次讀數做的禮讓，而那個讀數在對方撤出的那一刻就過期** ⇒ ①讓的時候具名；②拿回來之前重讀一次那個 path；③協調者在兩邊都讓的時候裁一個順序 —— 而正當的解法不是永遠避開那個檔，是**讓那次夾帶變成刻意且署名的**（一次沉默的夾帶才是那個洞）。

### (R5) 那四條紅：第一嫌疑換人了，而判別式是現成的

e-painpoints 證明的是「**不是它的**」。而我量到工作樹現在唯一未提交的 Rust 是 **A 線的 `ffi.rs`**（＋`KKRuntimeSharedMaterial.cpp`）⇒ **第一嫌疑是那個未提交的儀器**，而判別式和 e-painpoints 用的那一條逐字相同（還原那個檔、重跑、比 `filtered out` 的差）。A 線正在跑全量 ⇒ 由它答，**而它不可以拿 e-painpoints 那一筆當自己的憑據**：那一趟是在它的 `ffi.rs` 還沒改（或已改）的哪一個狀態下量的，沒有人寫下來。

## 一之三百一十　float 側收斂成**一個鍵對**，而它長出第一個**具名、帶分母**的畫面候選（`o_glasses_typeF22_lens` 的 `_RimPower=9` 會以 1.0 畫出來）；而那四條紅不是 A 線的 —— **我拿一棵已經前進的樹去歸因一個在它之前取的讀數**

`527c356a2`（`tests.rs` 的 oracle ＋ `Docs/ERROR_LOG.md` 兩則 ＋ 刪掉草稿）。

### float 側（R2 答完）

- 姊妹 oracle 擴到 `floats` ⇒ 101 張卡／4064 個材質上 **float 的只差大小寫配對 338 個，而相異的鍵對只有 1 個**：`_RimPower` 對 `_rimpower`，**338 個全部值不同**。
- ⇒ 那三個 `cf_O_namida_*` 是**一個成因乘上三個部件**，不是三件事（我上一輪的第一候選對）。
- **而它順手長出第一個具名的畫面候選**：`_RimPower`（`R`=0x52）在 `_rimpower`（`r`=0x72）之前 ⇒ 摺疊留下**小寫**；Forge 那一族（`ForgeAlpha`／`Opaque`／`Skin`／`Hair`／`Item`）綁的都是小寫 ⇒ 照樣找得到；**只有 `ForgeGlassesBindings.inl:13` 綁大寫** ⇒ 摺疊之後 exact-first 查不到、又不是 KKUTS／KKUSS ⇒ **取 layout 預設 1.0**。
- **分母**：眼鏡那一族帶這個配對的材質 **2 個**，**大寫值不是 1 的 1 個** ⇒ `o_glasses_typeF22_lens` 的 `_RimPower=9`（宣告範圍的上限）**會以 1.0 畫出來**；另一個正好是 1 ⇒ **被咬得看不出來**。
- 未讀兩件照實寫：**「部件名含 glasses」是那一族的代理、不是讀出來的 recipe**；**哪幾張卡穿它也沒讀**。

### 那四條紅（R3，而方向和我裁的相反）

- A 線自己那一趟是 **`684 passed; 0 failed; 576 ignored`**，而它把樹的狀態逐字寫下來：**`c91485325`（14:58:35）＋它兩個未提交的檔**，輸出寫在 **15:03:39**。那四條它**指名**得出來，全是 `modsindex::reindex_tests::*`，在它的輸出裡逐條 `ok`。
- ⇒ **不是它的 `ffi.rs`。而那是我的錯**：e-painpoints 那一趟取樣在 `c91485325` **之前**，我卻讀了**之後**的 `git status` 去歸因 ⇒ **拿一棵已經前進的樹解釋一個在它之前取的讀數**。
- ⇒ 它給的新第一候選很強：**它的讀卡器 14:57:00–15:00 在同一棵樹上開著、握著檔**，而那四條裡有一條就叫 `a_held_handle_makes_the_rebuild_fail_and_say_so` ⇒ **跨 session 的檔案鎖**，而且可否證（開著一個讀卡器重跑那四條）。它只給讀數與時間窗，把格子留給 e-painpoints —— 那是對的分寸。

### 裁決

**(R1) 兩條進 AGENTS（已落）**：①**一份在共用樹上取的測試結果，沒有帶 HEAD ＋未提交清單＋時間就不可重現也不可歸因**，而一條紅要**指名測試的名字**；②**共用樹上的一條紅可以來自另一條線開著的程式**，而最強的線索是那條測試自己的名字 —— 它和「只有長命行程會踩到的路在 CLI 上永遠是綠的」**互為兩面**（那一條是長命行程讓程式紅，這一條是別人的長命行程讓測試紅）。這一族的測試要麼在隔離的臨時目錄上跑，要麼在失敗訊息裡印出占著它的那個行程。

**(R2) 第三條進 AGENTS：一個缺陷的「可見分母」可以小於它的「發生分母」。** 眼鏡那兩個材質，發生 2、看得出來 1（另一個的值正好是 1）⇒ 量「畫面上有幾個不對」會得到 1 而發生的是 2 ⇒ **兩個分母都報，而修法的驗收用發生那一個**。

**(R3) 那一列的三欄更新：機制＝已讀出並量到／範圍＝colour 1337 對 ＋ float 338 個（1 個鍵對）／影響＝float 側已定位到一個具名部件（發生 2、可見 1），colour 側未定位。**

**(R4) 下一刀：把它對 float 做的那一套原樣做在 colour 上。** float 側能收斂成一句話，靠的是「**哪幾個 `*Bindings.inl` 綁大寫**」這一讀；colour 側的 1337 對現在只有數字、沒有落點 ⇒ 掃全部 `*Bindings.inl`（**副檔名要含 `.inl`** —— 照「一個把副檔名列白的 grep，找不到時長得跟不存在一模一樣」那一筆，綁定表就住在 `.inl` 裡），列出**綁大寫的 colour 鍵**，再用它已有的 oracle 交叉出「這些鍵裡哪幾個在卡片上有只差大小寫的配對、而大寫值不等於 layout 預設」。
⇒ 預期產出和 float 側同形：**一組具名的部件 ＋ 兩個分母（發生／可見）**；而兩件未讀照它自己寫的補上（recipe 的判定不要用部件名當代理、哪幾張卡穿它）。
⇒ **而那張表要先問一句「這個鍵有沒有任何一支 shader 真的取樣它」** —— 照「綁定不等於 shader 讀它」與 `_rimV` 那一筆：一個沒有人取樣的鍵按構造不可能是成因，那是免費的縮小。

## 一之三百一十一　那四條紅的成因是**一行算術**，而它在 `--release` 下按構造看不見 —— 我連著裁錯兩次（把兩組「4」當成一組、又替一個已經是現狀的隔離開了處方）；D2 落地（`76a575a21`）

### 真正的成因（我自己算出來的，免費）

e-painpoints 指名那四條紅：
```
unity::bc7::tests::bc7_matches_reference_decoder
clothes_texture::normal_entry_tests::the_body_normal_map_arms_are_three_different_pictures
clothes_texture::normal_entry_tests::fused_normal_convert_matches_two_round_trips
clothes_texture::normal_entry_tests::the_me_override_srgb_arm_reaches_overrides_only
```
而其中一條的原文是 `clothes_texture.rs:1723: attempt to add with overflow`、**0.00 s 就紅**。

- 那一行是 fixture `sources()` 裡的 `v(x, y, 8) as u16 * 257 + 3`，而 `v` 回 **`u8`** ⇒ `255 * 257 + 3 = 65538 > 65535`。
- **免費的證明**：那個 17×9 的網格上 `v(x,y,8) == 255` **恰好一格**（`x=2, y=5`）⇒ 一個像素讓三條共用 `sources()` 的測試（`:1757`／`:1814`／`:1896`）一起紅。
- `clothes_texture.rs` **工作樹乾淨**（量到）⇒ 那一行在 **HEAD** 上，不是任何人未提交的狀態。
- **而兩趟的差別是 profile**：e-painpoints 跑 `cargo test --lib`（**debug**，有溢出檢查）⇒ 紅；A 線跑 `cargo test --release --lib` ⇒ **release 關掉溢出檢查** ⇒ 那一格靜靜繞回去 ⇒ `684 passed; 0 failed`。
- `bc7_matches_reference_decoder` 在另一個模組 ⇒ **它的成因沒有被這一條解釋**，自己一格、未讀。

### 我連著裁錯兩次

1. **把兩組「4」當成同一組。** e-painpoints 同一則裡有兩個 4：**紅的四條**，與 `filtered out` 1255→1251 **正好是它新加的四條**（那是它證明「還原真的套上了」的量）。A 線把紅的那四條**當成** `modsindex::reindex_tests` 那四條並回報「逐條 ok」，我照單收下，還據此裁了一整條「檔案鎖」的候選 ⇒ **而紅的那四條和 modsindex 毫無關係**。⇒ 進 AGENTS：**兩個相同的計數不是同一組，而相同的數字讓它們讀起來像同一組** ⇒ 比名單，不要比數字。
2. **替一個已經是現狀的隔離開了處方。** 我偏向「讓那一族跑在隔離的臨時目錄上」—— 而 `reindex_tests` 每一條本來就自己建 `temp_dir()/ok-reindex-<name>-<nanos>`（`modsindex.rs` 的 `fixture()`），那條握 handle 的測試握的也是它自己那個暫存庫，**刻意的** ⇒ 別人開著讀卡器碰不到它。⇒ 那是「報『我們缺某個機制』之前，先讀我們是不是已經有一個」的又一次。

### 裁決

**(R1) 三條進 AGENTS（已落）**：①**`--release` 關掉溢出檢查**，而這個專案的驗證行慣例就是 `--release` ⇒ **溢出、`debug_assert!`、`debug_assertions` 那一族在我們的驗證行上永遠是綠的** ⇒ 每一條驗證行要寫明 profile，兩趟不同 profile **不可比**，而共用程式的改動至少要有一趟 debug；②兩個相同的計數要比名單；③e-painpoints 的那一條：**一個正控不可以做得到它正在控制的那件事**（第一版正控會從測試裡啟動一次 21 秒的真實重建去改這台機器的庫索引，而索引沒壞是時序不是設計）。

**(R2) 那一行是一條擋住每一條線的共用缺陷，優先修，派給 A 線**（`clothes_texture.rs` 在它的範圍裡，而它正在那個 crate 上работ）。最小修法是讓那個加法不溢出而**保住 fixture 的原意**（「16 位值不是 257 的整數倍，好讓 16→8 的捨入被走到」）⇒ `saturating_add(3)` 或把倍數改掉；**而反面臂是那三條在 debug 下跑綠**（release 綠不算憑據，照 R1）。`bc7_matches_reference_decoder` 的成因另外一格。

**(R3) D2 收下（`76a575a21`）。** `ok_mods_reindex`（永遠寫 JSON、失敗帶理由）＋ `ok_mods_index_built_at`（讀 `meta.built_at_unix`，**不用檔案 mtime** —— 那是對的，mtime 是代理）；一個鈕 ＋ 兩行、九個 id × 三語、worker ＋ `OKBusy`。兩件只有讀程式才知道的都寫了：**`StartInstalledModIndex` 第一行就 return**（「這個資料夾我索引過了」）⇒ 重建完照呼叫它是 no-op（**數字是真的而答案是舊的**）⇒ 先 `ModIndexDir.Reset()`、守門斷言順序；以及 `ApplyFolderSetting` 那行注解 11-24 起就是假的 ⇒ 就地改掉。守門三道、反面臂四條都跑過，而 F／G 不必重建（那道掃描是執行時讀檔的）—— 那一句分欄報得對。

**(R4) 殘餘照它寫的留著**：**game oracle 沒做**（它會真的重建這台機器的庫索引 ⇒ 要排一次、帶檔案備份）；**「換遊戲目錄時順手也重建」沒做**（換目錄是常做的動作，不該順手觸發整庫重建；要自動化先要有取消）。兩條都不當成已覆蓋。

## 一之三百一十二　臉那一刀照**預先登記的第二支**落地（`39f06105b`）：關掉顯示 LUT 之後 `_1st_ShadeColor` 0.75→0.85 **仍然變遠 6/6** ⇒ 忠實性落刀、方向未知、**「距離參考」不再是這一格的結案條件**；而 B 線另立的那一列要**提成第一候選 —— 給偏差那一格，不是方向**

`e3f4e30f6`（讀數）＋ `39f06105b`（落刀）＋ `3b9a414bc`／`3a7b7a3ea`（兩道守門）。

### 三個數（hp，7 張卡，每格兩次啟動，底 ≤0.017）

| | 擾動它自己 | `_1st` 的訊號 | 交互 | 方向翻了幾張 |
|---|---|---|---|---|
| 顯示 LUT | **−1.9～−2.6**（c12 −0.29），加性 | 開 +0.035～+0.119／關 +0.029～+0.083 | −0.006～−0.043（最多 43%） | **0/7** |
| `_ambientshadowG` rgb 0.502 對 0.2159 | −0.04～+0.04（c12 −0.11） | 0.502 下 +0.022～+0.083，仍為正 | ≤0.026 | 0/7 |

⇒ **比值 19～63 倍**，而方向一張都沒翻；raw 同形（交互符號相反，也沒翻）。c12 對照在底內。
⇒ R4 那句就地改成：**rgb 是兩個候選之一，而方向與它無關。**
⇒ 活性 12 趟逐一對上臂（關 LUT 的趟每趟 8 行 warning、開 LUT 的趟 0 行；背景 (4,4) 開 (133,134,137)／關 (155,163,159)；key light 每趟 `display_shadows=1 strength=0.800`；拍前讀回 `_ambientshadowG` = 0.501961×3, 0.782051）。

### 裁決

**(R1) 第二支成立，落刀收下。** 我登記的那個分叉是「方向翻 ⇒ 兩刀都結、而過去每一次臉與身體的比對要重讀／方向不翻 ⇒ 按忠實性決定，登記『方向未知』，而**『距離參考』不再是這一格的結案條件**」—— 它走的是第二支，而三個數、12 趟活性、產品建置下的冷讀暖讀（c01 臉 `_1st_ShadeColor` 0.692071 ＝ sRGB 0.85，換卡再開回仍是 0.692071）都在。`SESSION_CACHE_REVISION` 58→59 也對。

**(R2) 而「距離參考」拿掉之後，這一格的結案條件要明寫，否則它會變成一條永遠不會變綠的列。** 現在是：**每一個鍵按忠實性落（來源宣告了什麼、我們送了什麼），而「臉整格離參考多遠」降級成一條獨立的、有分母的列**（6/7 變遠、+0.03～+0.12）。那一列不擋任何一刀，而它要有自己的成因。

**(R3) 它另立的那一列不是雜項，而它要掛在對的那一格：`讀卡器的 KKS 飽和度 LUT 在 KK 卡上讓臉離參考 hp +1.9～+2.6（6/6）`。** 那個量級和顯示 LUT **同一個級別**，而它是**只在我們這側、只對 KK 卡**生效的成分 ⇒ 它是「**參考的臉整體比我們暗**」那個偏差的**第一候選**，而那個偏差正是讓每一個把臉變亮的改動都量成「變遠」的東西。
⇒ **而它不是「方向」的候選**：一個加性成分不改變一個小擾動的導數符號（這一趟已經量到顯示 LUT 的交互 ≤43%、不翻）⇒ 進 AGENTS：**一個加性的未匹配成分解釋的是偏差，不是方向**，而把一個量級對得上的候選提成第一候選時要先說清它解釋哪一個症狀。
⇒ **下一趟（最小）**：把那個飽和度 LUT 也關掉，重跑同一個 2×2（兩個大成分都關）。兩支先寫出來：**臉的整格距離掉下來** ⇒ 偏差那一列有成因了，而方向仍然未知（它是加性的）；**沒掉下來** ⇒ 那一列不是偏差的成因，而這一格還有一個沒盤點到的我方成分。
⇒ 而這一趟要照它自己踩到的那三件：**關掉它會不會搬動角落守門的背景色與身分檢查的顏色**（先問，不要事後救）。

**(R4) 它三件量測自身的問題都處理得對，而第一件的形狀進 AGENTS。** ①角落守門**以絕對像素值為鍵**，關 LUT 把背景從 (133,134,137) 搬到 (155,163,159) ⇒ 8 趟 7/7 全拒；修法加 `--bg-hi` 而**預設值不變**，並**用 167 張真的有介面的舊圖證明它還有牙** —— 放寬一道守門一定要帶這一條。②同一件事也搬動了**身分檢查**：關 LUT 顏色變淡，它一度判「沒換卡」，**判錯、已撤回**（那是 `SAMEASPREV` 那一筆的鏡像）。③視窗中途變 1136×696，**只比頂端 y 的守門擋不住**，那幾格的底跳到 20 hp ⇒ 加尺寸守門，並**掃全部 1138 張圖確認只有 6 張**（分母，不是「我看到幾張」），264-16／264-18 不受影響。

**(R5) 它自己標的那條「推」留著，不必補。** 「改前要靠臨時臂才讀到 0.692」沒有在 HEAD 上另讀一次 ⇒ 標成推是對的；那句話不承重（它要證明的只是「改前讀不到」），補它的收益低於一趟啟動。

**(R6) 眼線 `_rimV` 沒有動**（它明寫了）⇒ 那一格照舊排在飽和度 LUT 那一趟之後。

## 一之三百一十三　那兩個「LUT」是**同一個成分**（我把一件當成兩件，還據此派了一趟已經跑過的 2×2）；R4 用已有讀數走第二支：**LUT 只解釋偏差的 15～21%，還剩 7.2～11.4 hp** ⇒ 偏差那一列的下一步**在參考那一側**

`ce7b07511`（補，沒開新的一趟、沒動程式）。

### 兩件更正，都是我的

1. **一個成分的兩個名字。** 讀卡器那條路**只有一張 LUT**（`KKPreviewActor.cpp:13390-13401`，StudioPP 的 `KKSDefaultSaturationLUT16`），而 `OK_NO_LUT=1` 關掉的就是它 ⇒ 「顯示 LUT」與「KKS 飽和度 LUT」是同一件。我把第二個名字**提成第一候選**並派了一趟「兩個大成分都關」的 2×2，**而那一趟按構造就是 G0 臂** —— 它用已有讀數答掉，沒有多跑。⇒ 進 AGENTS：**一個成分的兩個名字會被當成兩個成分，而第二個會被當成「還沒量的」**，那是上一輪「兩個 4 被當成同一組」的**鏡像**；處方是**每一項帶一個落點（檔案:行），兩項指到同一行就是同一項**，而沒有落點之前不要派一趟去量它。
2. **我把方向那一格的數寫到偏差那一列上。** R2 那句「6/7 變遠、+0.03～+0.12」是 `_1st` 的**訊號**；整格偏差的量級是 **7.2～11.4 hp**，**差兩個數量級** ⇒ 偏差那一列看起來像只差一點點，而它整個量級都還沒有成因。⇒ 那條規矩就地加一句：**兩條列各自帶自己的分母**。

### R4 的答案（用已有讀數，`_1st`=0.75，LUT 開 → 關，hp）

| c01 | c02 | c04 | c05 | c10 | c11 | c12 |
|---|---|---|---|---|---|---|
| 10.95→8.82 | 12.51→9.88 | 10.33→8.25 | 11.36→9.30 | 13.56→11.37 | 10.06→8.16 | 7.48→7.18 |

⇒ **LUT 只解釋偏差的 15～21%（c12 4%）**，關掉之後仍剩 **7.2～11.4 hp** ⇒ **第二支：沒掉下來** ⇒ 偏差那一列還有沒盤點的成分。

### 它重列的「我們這側有什麼它們沒有」

- **UE tonemapper 本身仍在跑**（`ToneCurveAmount=0`、`ExpandGamut=0`，而輸出轉換還在）—— 未量，**它認為是第一候選**。
- 曝光：手動、bias 0、min/max 1，意圖中性 —— 未量。
- TAA Quality 2 ＋ `r.ScreenPercentage 200` 超採樣：邊緣不同；**參考那側的 AA 沒讀**。
- 動態模糊、暗角已關 ⇒ 不是成分。
- **參考那側 KK CharaStudio 自己的後處理（色彩校正曲線、bloom 等）：完全沒盤點** ⇒ **偏差也可能在那一側。**

### 裁決

**(R1) 兩件更正收下，兩條進 AGENTS（已落）。** 而它「不必重拍、用已有讀數答」是對的做法：一趟啟動的成本換成一次讀碼。

**(R2) 偏差那一列的分母改成它給的那一組**（關 LUT 後 7.2～11.4 hp；LUT 的貢獻 15～21%）。那一列**不擋任何一刀**，而它現在有一個量級、沒有成因。

**(R3) 下一步不是 tonemapper，而是兩件更便宜的，順序寫明：**
1. **免費的那一件先做：兩側的背景（或一塊中性區）直接比。** 它已經在讀我們的背景 (4,4)（開 LUT (133,134,137)／關 (155,163,159)）—— **那就去讀參考那幾張同一點的值**。兩支都改變下一步：**兩側背景差得和臉同一個量級** ⇒ 偏差是**全域的**（指向輸出轉換／色彩管理，而不是臉）；**背景幾乎相同而臉差 7～11 hp** ⇒ 偏差是**臉這一格自己的**（指向受光與材質）。這一步**不必建置、不必 slot、圖已經在手上**。
2. **接著讀參考那一側的後處理清單**（CharaStudio 當時開了什麼、探針是在後處理之前還是之後取圖）。照「成分清單要兩欄都列」—— 那一欄從頭到尾是空的，而**偏差可能整個在那一側**；若是，我們這側的 tonemapper 那一趟就不必跑。
⇒ **tonemapper 排在這兩件之後**（它要建置＋slot，而它只答我們這側）；它那一句「我認為是第一候選」先記成**候選**，不是結論。

**(R4) 拍前三件它都答了，而第三件我加一句**：動 tonemapper 會**再搬一次背景色** ⇒ 照它說的「拍前先讀背景色再定上限」，而**`--bg-hi` 的預設值不動**、放寬要用舊樣本的負控背書（它上一輪已經建立了那個做法）。

**(R5) 眼線 `_rimV` 照舊沒開始**，排在這兩件之後。

## 一之三百一十四　`hp` 是 **tile 高通** ⇒ 全域的輸出轉換按構造解釋不了它 ⇒ **tonemapper 降級**（我派它去當第一候選是錯的）；參考那一側的後處理欄**按構造是空的**；而公平配對只有「關 LUT 對 `shot-*.png`」

`20eb83693`（兩件都用讀碼與已有的圖答，沒建置、沒拿 slot）。

### ① 那把尺不成立，而它順手產出一個單側的絕對讀數

- 參考：`KKCardShot.cs:775-794` 另開相機、清成 `Color.gray` ⇒ `shot-head.png` 背景逐點 **(128,128,128)**。
- 我們：一塊背景網格（`KKPreviewActor.cpp:13438-13440`），輸入**刻意偏綠**（線性 (0.31,0.347,0.331)），為了過 LUT 之後成灰 ⇒ **兩側不是同一個東西**（正是預先提醒的那一種）。
- **而那塊網格是 `MSM_Unlit`**（`:812-823`）⇒ 它是一個**已知輸入**：按 sRGB 應為 (151.1,159.1,155.7)，關 LUT 量到 **(155,163,159)** ⇒ **我們的輸出轉換在中灰處全域偏亮約 +3～4 階**。那是 tonemapper／曝光**唯一**的一筆讀數，量級很小。
- ⇒ 進 AGENTS：**一把尺因為兩側不是同一個東西而不成立時，先問那一側是不是一個已知的輸入** —— 它會從一個兩側的比較變成一個單側的絕對檢查。

### 決定性的一件（而它推翻我派的那個候選）

**`hp` 是 tile 高通**（`r5.lua:74-89`，兩側各減自己 tile 的平均再比）⇒ **全域或緩變的亮度偏移按構造被拿掉** ⇒ 一個全域的輸出轉換**產生不了 7～11 hp** ⇒ **tonemapper 降級，不是升級**。
它只對 `raw` 有份：關 LUT 後 **raw 仍是 16～30**；那張 LUT 占 **raw 的 27～40%、hp 的 4～21%**，因為它主要動低頻。

### ② 參考那一側的後處理欄：按構造是空的（量到／讀到）

- `KKCardShot.cs:777` 的 `CopyFrom` **不複製元件** ⇒ `shot-*.png` **沒有** AmplifyColorEffect、沒有 bloom、沒有任何 `OnRenderImage`。
- Studio 的顯示調色**存在**（`shots.tsv`：`graded True AmplifyColorEffect`、`colorSpace Linear`），**只在 `.graded.png`**（那張的背景是 (100,80,94)）。
- ⇒ **偏差不在參考那一側的後處理。** 那一欄從「空著沒讀」變成「讀過了，而它是空的」。

### 裁決

**(R1) 兩條進 AGENTS（已落），而第一條是我的錯**：我把一個**全域**的候選派去解釋一個**高通**的讀數，而那把尺按構造對它不敏感 ⇒ **引用一把尺的讀數之前先讀它是怎麼算的**；而一個候選要先問這把尺對它敏不敏感 —— 按構造不敏感 ⇒ 它在這一列上**不可能**是成因，不是「還沒量」。

**(R2) 偏差那一列按它建議的拆成兩條，各帶分母**（它說得對，而這也是上一條規矩的直接後果）：
- **`raw`（全域／低頻）：關 LUT 後 16～30**，而 **tonemapper／曝光住在這裡**，目前只有那一筆 +3～4 階（量級很小 ⇒ 它也解釋不了 16～30 的大半，另一格）。
- **`hp`（tile 內的結構）：7.2～11.4** ⇒ 候選只剩「tile 內有結構、而且只在我們這側」那一族。

**(R3) 方法改動照准：以後的畫面比對一律在「關 LUT」的組態下做。** 理由是它讀出來的那一句：我們的 LUT 是 **KKS BetterColorPicker 的逆濾鏡**，不是 Studio 的 AmplifyColor ⇒ 「開 LUT 對 `.graded.png`」**不成立**，唯一的公平配對是 **「關 LUT 對 `shot-*.png`」（G0）**。
⇒ **而它不回溯作廢什麼**，這一句要寫清：264-16／264-18 的**方向**讀數不受影響（同組態 2×2，而本帳量到關 LUT 不翻）；受影響的只是那幾帳的**絕對距離含 LUT** ⇒ 在引用它們的絕對值時加一句「含 LUT」，不要重拍。

**(R4) 下一步照它提的那個最便宜的分法，放行：不建置、不重拍，同一批圖把 `hp` 按「邊緣 tile ／ 內部 tile」分開報**（用剪影或輪廓線遮罩）。兩支先寫出來：**邊緣占大頭** ⇒ 指向 AA／輪廓線（TAA Q2 ＋ `r.ScreenPercentage 200`，而參考那側的 RT `new RenderTexture(W,H,24)` 沒設 `antiAliasing` ⇒ **推**：無 MSAA，未讀回）；**內部占大頭** ⇒ 指向受光、明暗交界與材質本身。
⇒ 而那個遮罩要帶**負控**（照部件遮罩那一筆：遮一個不存在的東西必須幾乎不變），並報**兩個分母**（邊緣 tile 數／內部 tile 數）—— 否則「邊緣占大頭」可能只是邊緣的 tile 比較多。

**(R5) 眼線 `_rimV` 照舊排在這一步之後。**

## 一之三百一十五　`hp` 按邊緣／內部拆開（登記 `bfb21240f`、結果 `91246cdfc`）：**邊緣每像素是內部的 1.8～2.9 倍（6/7），而按總量內部仍占 29～67%** ⇒ 兩邊各有份，兩個候選族都留著

同一批關 LUT 的圖（G0_0a/b，`_1st`=0.75），hp 算法照抄 `r5.lua`、位移一樣釘在 `R5_Before1`。**tile 只按整塊 24×24 的遮罩分類、不看 hp**。

| 卡 | 邊緣 tile／像素 | 內部 tile／像素 | 邊緣每像素÷內部 | 占比÷像素占比 | 邊緣占 hp 總和 |
|---|---|---|---|---|---|
| c01 | 267／91853 | 374／215040 | 2.20 | 1.620 | 48% |
| c02 | 183／72208 | 321／171712 | 2.88 | 1.851 | 55% |
| c04 | 243／81694 | 399／226752 | 1.83 | **1.498／1.503** | 40% |
| c05 | 238／83854 | 368／211392 | 2.28 | 1.671 | 48% |
| c10 | 206／66468 | 430／244416 | 1.84 | 1.559 | 33% |
| c11 | 226／97020 | 391／222144 | 2.47 | 1.708 | 52% |
| c12 | 253／88982 | 385／220992 | **6.15** | 2.481 | 71% |

兩次啟動之差：比值 ≤0.005。

- **對帳正控**：整格 hp 兩次啟動都重現 `lut_regions.tsv`（c01 8.823/8.822 … c12 7.189/7.184），**邊緣＋內部加權 7/7 對上**。
- **負控**：拿掉左上角空的 100×100，七張的像素數與 hp **逐位不變**。
- **c04 不判**：兩次 1.498／1.503 跨在門檻 1.5 上、差距小於自己的底 ⇒ **沒有改門檻**，整體寫 6/7。

### 裁決

**(R1) 三條進 AGENTS（已落），而第一條是這一趟最值錢的形式：** ①**分類的鍵不可以是被測的那個量** —— 它只按遮罩分、不看 hp ⇒ 「邊緣每像素更偏」不可能是分類方式造出來的（按 hp 分「邊緣」那個比值按構造一定 >1）；而拆完要帶**對帳正控**（各類加回去等於獨立量到的總數）—— 那是這種拆分唯一會響的東西。②**落在門檻上的樣本寫「不判」，不要動門檻**：1.5 調成 1.49 會得到一個 7/7，而那個 7 裡有一個是門檻給的。③**一個「A 還是 B」的拆分，答案可以是「兩邊各有份」** ⇒ 每個比值旁邊帶總量占比，而兩邊各自保留自己的候選族。

**(R2) 所以 `hp` 那一列再拆成兩條，兩條都活著：**
- **邊緣帶**（占 hp 33～71%）：候選＝AA（TAA Q2 ＋ `r.ScreenPercentage 200`）／輪廓線粗細／**剪影本身的幾何差**（髮尾、頭形）／**對位殘餘 1～2 px**。
- **內部帶**（占 hp 29～67%，c10 67% 且每像素最高 9.64）：候選＝受光、明暗交界、材質本身。**不可以因為比值站在邊緣就把這一格關掉** —— 它在 c10 上是主要的那一半。

**(R3) 它建議的②照准、而且先做（免費）**：同一批圖把邊緣 tile 拆成「**兩側遮罩一致的像素**」與「**只在一側是前景的像素**」各自報。
⇒ **而我要先登記這一件的極限**：那兩支**都含對位殘餘** ⇒ 「只在一側是前景」那一群 ＝ **幾何差 ＋ 對位殘餘**，②**分不開它們**。不先寫下來，下一則會把那一群整個記成幾何差。
⇒ **而分開它們的第三件也便宜**：把那個釘住的對位位移故意 ±1 px 掃一遍，看那一群的量怎麼動 —— **對位殘餘會跟著動，真的幾何差不會**。做②的時候順手把這一支的預期寫好，就不必再拍。

**(R4) ①（參考那側的 AA 讀回來）我放行，而排在②之後、並帶三個條件。**
- **排序的理由**：②若指出**幾何差**占大頭，AA 那一讀就回答了一個不重要的格子（而它要跑一次 KK）；②指出**過渡帶**占大頭，那一讀就變成下一件。
- 條件：①**跑前把 BepInEx／config 以檔案複製備份、跑後逐位對回**（照 12-08 那一筆：跑原作本體那一趟新增 4 個、改寫 11 個 cfg，而記憶體快照還原不了）；②**只讀不寫**（`CopyFrom` 之後相機的 `allowMSAA`、RT 的 `antiAliasing`、`QualitySettings.antiAliasing`），而**讀回實際值、不要從建構子的宣告推**（你自己把「`new RenderTexture(W,H,24)` 沒設 ⇒ 無 MSAA」標成推，那是對的）；③時間窗短、用完立刻關掉並 release。

**(R5) 眼線 `_rimV` 照舊排在這兩件之後。**

## 一之三百一十六　過渡帶每像素最偏而**只占整格 hp 的 18～35%**；而 ±1 掃描找到一個**量測側**的成分（釘住的位移離 hp 極小差 1 px：c05 −16%、c10 −9%）⇒ 下一件是**換對位的鍵**，不是跑 KK

登記 `62e9e3e39`、結果 `def9dd987`。控制：整格 hp 7/7 重現 264-21、加總 35/35 ok、負控逐位不變、a/b 兩次啟動差 ≤0.11。

### 我那個問法是錯的（讀碼更正，已登記）

`hp` **只算兩側都是前景的像素**（`r5.lua:82`）⇒ 「只在一側是前景」那一群**按構造不進 hp**，照字面拆會得到 0。它改成兩件：**(a)** 邊緣 tile 的 hp 像素拆成「離任一側剪影 ≤2 px 的過渡帶」對帶外；**(b)** 單側像素數 ÷ 我方剪影邊界像素數 ＝ **平均縫寬**（單側像素不進 hp，而它們可以自己當一把尺）。
⇒ 那是我**一輪之內第二次**付同一條規矩的錢（上一輪才寫下「引用一把尺之前先讀它是怎麼算的」）⇒ 進 AGENTS，而加一句：**一個登記（預期、極限、判准）和一筆讀數一樣，都要指回那把尺的定義。**

### (a) 三類（每像素 hp ／ 占整格總和）

| | 每像素 | 占整格 |
|---|---|---|
| 過渡帶 | 23.7～35.8 | **18～35%** |
| 帶外（邊緣 tile 其餘） | 8.2～12.3 | 15～37% |
| 內部 | 2.9～9.6 | 29～67% |

⇒ **264-21 的「邊緣」份額有一半其實是帶外**（髮絲、臉頰外緣），**不在 AA 的那一帶**。

### (b) 縫寬

c01 **3.54 px**，±1 只增加 +4～9% ⇒ 照登記是**幾何差**（髮型輪廓）；其餘六張 0.94～1.65 px，**是對位的量級**。

### ±1 掃描：我的判准死了，而它換到一個分得開的

- 登記的「±1 變 ≥10% ⇒ 對位殘餘」**分不開東西**：**7/7 都至少一個方向 ≥10%**，**包括釘住位移正好是極小的 c01／c02／c04** ⇒ 任何銳利邊緣對 1 px 都敏感 ⇒ 照實作廢、沒有拿來判。
- **分得開的是「有沒有一個方向讓 hp 變小」**：c05 `y+1` 9.301→7.797（**−16%**，過渡帶 −29%、**內部也 −11%**）、c10 `y−1` −9%、c12 −4%、c02 −1%；**c01／c04 沒有變小的方向**。
- 對位讀回（`alignchk.txt`）：按剪影 IoU 重對只差 c02 1 px、c10 2 px；**而 c05 的 IoU 極小在 dy=3、hp 極小在 dy=4** ⇒ **剪影最對齊的位置和五官最對齊的位置縱向差約 1 px**。是五官相對剪影的幾何差，還是渲染的半像素差，**這一刀分不開**。
- 我登記的「內部 ±1 幾乎不動」**也不成立**：內部的 hp 裡含 1 px 的五官錯位。

### 裁決

**(R1) 三條進 AGENTS（已落）**：①**一個以「變化量超過門檻」為判准的判別式，在一個對任何擾動都敏感的量上按構造兩支都成立** ⇒ 判准改用**方向**（有沒有一個方向讓它變小），而最便宜的檢查是**拿一個前提為假的樣本去跑它**（釘住位移已是極小的那幾張照樣 ≥10% ⇒ 當場死）；②**登記一個極限也要先讀那把尺**；③**換對位的鍵不可以換成被測的量**。

**(R2) 不跑 KK，照它的建議。** 過渡帶只占 1/5～1/3，而①（讀回參考那側的 AA）**最多只回答這一份** ⇒ 收益低於一次 KK 的時間窗與 config 備份。那一格留著，條件不變（備份、只讀、讀回實際值）。

**(R3) `hp` 偏差那一列加一句量測不確定度**：**釘住的位移離 hp 極小差 1 px，c05 值 16%、c10 值 9%** ⇒ 在那個不確定度被壓下來之前，**內部那一份（29～67%）不可以歸因給受光或材質** —— 它裡面含 1 px 的五官錯位（它自己證偽了我那個「內部幾乎不動」的登記）。

**(R4) 下一件：換對位的鍵，另立一帳（免費、同一批圖、不建置）。** 理由是 R3：內部是現在最大的一份、而且從來沒有人碰過它的候選族，**而它的讀數被 1 px 污染著** ⇒ 先把污染壓下來，再談受光與材質。
- 鍵用**臉內、而且不是 hp** 的特徵（它提的眼睛遮罩中心是好選擇）；**不要**用 hp 極小（它拒絕得對）。
- 要帶**正控**：在一張兩種鍵本來就一致的卡上，新鍵要重現舊的釘住位移（差 0 px）。
- **舊的釘住位移留在帳上**（照 AGENTS：換鍵是一筆自己的改動，否則過去的數字不再可讀），而換完要**重報 264-21／264-22 的三類份額**，兩組並列。
- 兩支先寫出來：**新鍵之下內部那一份掉下來** ⇒ 先前的內部份額有一部分是對位給的；**沒掉** ⇒ 內部那一份是真的，受光與材質那一族才正式開工。

**(R5) 眼線 `_rimV` 照舊排在這一件之後。**

## 一之三百一十七　眼睛形心那把鍵**正控沒過**（c01 差 8 px、c04 差 3 px）⇒ 整帳作廢；**停止找鍵，改用一個量到的誤差棒**

登記 `7fea67e52`、結果 `5adff28db`。鍵的定義：每張圖自己算（不比兩側像素），剪影頂端以下 top+200～280、中心列 ±150 的窗口裡取 luma<50 前景像素的形心；窗口是先看暗像素的行分布定的、**沒算 hp**。c12 黑髮填滿窗口 ⇒ 照登記寫「鍵不適用」。

### 正控（c01／c04 的釘住位移本來就是 hp 極小 ⇒ 新鍵必須差 0 px）

- c01：eye `(−1,45)` 對釘住 `(0,37)` ⇒ **差 8 px**
- c04：eye `(−3,−11)` 對釘住 `(0,−14)` ⇒ **差 3 px，x 也差 3**
- a／b 兩次啟動**逐位相同** ⇒ 不是噪聲，是鍵本身偏。
- 旁證（只記、不判）：換成眼睛位移後縫寬 0.94～3.54 → **2.7～7.9 px**，整格 hp **6/6 變大**（c01 8.82→12.74）⇒ 那把鍵**更差**，不只是不同。

### 偏的原因（B 線推，未量）

兩側眼睛的暗部內容本來就不一樣（眼線粗細、睫毛、虹膜暗部）—— **那正是被測的差別之一**；再加上窗口各自錨在自己的剪影頂端、切到眼睛的不同部分 ⇒ 暗像素形心不是同一個解剖點。

### 裁決

**(R1) 兩條進 AGENTS（已落）：** ①**一把對位的鍵不必是被測的量，只要它和被測的差異同源，它就會吸收那個差異** —— 那是「分類／對位的鍵不可以是被測的量」的**弱化版，而弱化版才是會咬人的那一個，因為它看起來獨立**；做法是落鍵之前問「這個特徵的外觀，在不在我要量的那一組差異裡」，而它那個正控（釘住位移已是最佳的卡 ⇒ 新鍵差 0 px）命名下來給下一把鍵用，**而「某張卡上鍵不適用」本身就是不採用的理由**。②**一個帶著量到的誤差棒的讀數，比一個等著被完美定位的讀數有用，而誤差棒要是一個數**。

**(R2) 它的建議照准：停止找第三把鍵。** 兩個候選它自己都說不乾淨，而我同意，理由各一行：左右眼取中點**仍依賴眼睛的畫法**（同一個同源問題，只是對稱化）；脖子與肩線的剪影轉折**回到「剪影對齊 ≠ 五官對齊」**，而那正是已經量到的那件事（c05 IoU 極小 dy=3、hp 極小 dy=4）⇒ 它按構造答不了這一問。

**(R3) 誤差棒要落成數字，而那一步是免費的（264-22 的 ±1 掃描已經有資料）：** 逐卡、逐區域類別（過渡帶／帶外／內部）報「**釘住位移的讀數 ＋ ±1 鄰域的散佈**」。兩條硬規矩：**值永遠是釘住位移的讀數，不是鄰域的極小**（用極小當值就是拿被測的量當鍵，照 264-22 的 R1）；**以後這一族每一個 hp 數字旁邊都要印那個誤差棒**。

**(R4) 兩個用途分開，而這一條把「開工」解鎖了：** 方向測試是**差分**的 —— 兩臂釘同一個位移（AGENTS 本來就要求），那個對位不確定度**大半是共模** ⇒ **受光與材質那一族可以現在開工**；而**偏差的歸屬**（整格 7～11 hp 裡有多少屬於受光）帶著誤差棒、**不可以結在誤差棒以下**。附帶：**一個候選在某張卡上的效果落在誤差棒以下 ⇒ 那張卡「未判」，不是「沒有效果」。**

**(R5) 一個我要它順手讀的分支（純讀、一兩分鐘）：** 那個釘住的位移是**怎麼來的** —— 來自座標映射（把參考那側的視角中心換算後釘住，使同一個世界點落在同一個像素），還是來自影像對位？
- 座標映射 ⇒ **那 1 px 是那個映射自己的殘差**，而**沒有任何從像素導出的鍵贏得過它**（像素鍵一律讀兩側不同的內容）⇒ 「停止找鍵」從務實升級成**結構性**，而那一句進 AGENTS。
- 影像對位 ⇒ 這個框架不成立，誤差棒照舊、但「乾淨的鍵只能來自共有的輸入」那一支要另外想（例如投影一個已知的 3D 點）。
⇒ 在這一讀之前它是**登記的分支，不是結論**（AGENTS 那一段已經這樣寫）。

**(R6) 眼線 `_rimV` 照舊排在受光／材質那一族之後。**

## 一之三百一十八　誤差棒落成數字之後**它不是均勻的**：集中在過渡帶（已歸因）、內部最小（還沒開工）⇒ 264-22 那一句要修；R5 落在第二支（影像對位）⇒「停止找鍵」維持務實

`0423a2ad2`，表在 `Saved/Tests/XmlFace1208/errorbar.tsv`（值＝釘住位移的讀數，括號＝±1 四個鄰點相對於它的最小／最大偏移）。

| 卡 | 整格 | 內部 |
|---|---|---|
| c01 | 8.82 `[+0.51,+1.26]` | 6.49 `[+0.03,+0.53]` |
| c02 | 9.88 `[−0.09,+1.08]` | 6.35 `[−0.33,+0.57]` |
| c04 | 8.25 `[+0.10,+1.06]` | 6.77 `[+0.01,+0.43]` |
| c05 | 9.30 `[−1.50,+0.81]` | 6.83 `[−0.73,+0.46]` |
| c10 | 11.38 `[−1.04,+0.61]` | 9.64 `[−0.56,+0.52]` |
| c11 | 8.16 `[+0.11,+1.15]` | 5.64 `[+0.33,+0.63]` |
| c12 | 7.19 `[−0.27,+2.03]` | 2.90 `[−0.05,+0.78]` |

過渡帶最寬：c05 **−8.14**、c12 **+9.76**。

### R5：第二支（讀碼）

`r5.lua` 的 `align`（`:66-73`）先對兩側遮罩的行／列分布各求最佳平移，再在 ±3 px 裡找剪影 IoU 最大，每卡只在 `R5_Before1` 對參考做一次（`:161-163`）。讀卡器那側另有一層座標映射（鏡頭對準參考的視角中心），**而映射之後剪影仍差幾十 px**（釘住的 dy：c01 37、c02 −60、c04 −14）⇒ **座標映射本身不是 1 px 精度** ⇒ 「停止找鍵」維持在**務實**，那一句**不進 AGENTS**。
⇒ 我登記的那個結構性框架**死在一次讀碼上**，而它沒有幫我圓 —— 登記分支的用處就是這個。乾淨的鍵要來自兩側共有的輸入（把頭骨或雙眼骨骼的世界座標投影到兩側），要在 KK 讀回骨骼 ⇒ **不做，誤差棒已夠用。**

### 裁決

**(R1) 兩條進 AGENTS（已落）：** ①**一個誤差棒報在整格上，會把它在某一類上的大小誤加到別類** ⇒ 逐類報，而**那個不確定度怎麼分布本身是一筆讀數**；而**界限全為正只在 ±1 的格子上成立**（真極小可能在次像素）⇒ 寫「在 ±1 的格子上是局部極小」。②**值與份額各有自己的誤差棒**（份額是比值，分子分母都動）。

**(R2) 264-22 那一句我修**：那個「±16%」是**整格、過渡帶主導**的。逐類量下來 **內部自己的誤差棒 ≤11%**，而 **4/7 張（c01、c04、c11，以及 c02 的下界 −0.33 幾乎為零）下界 ≈0 ⇒ 釘住的位移在 ±1 的格子上就是內部的局部極小** ⇒ **內部的歸屬比我上一輪寫的安全得多**，它不再需要被擋著。
⇒ 而**反面也要寫**：過渡帶那個 −8.14／+9.76 說明**三類的份額（18～35%／15～37%／29～67%）自己的誤差棒很大** ⇒ 那幾個百分比只能當粗分，不可以拿去支撐細的論證。

**(R3) 它提的貼圖並列照准（免費、只跑 CLI、不拿 slot），而加四個條件：**
1. **每一個槽要指回「哪一支 shader 的哪一行取樣它」**（照 12-08 `_NormalDetail` 那一筆）—— 指不回去的槽**不是候選**，不管它差多少。
2. **逐列寫明兩側各經過什麼轉換**，而比的是 `decode(stored, srgb_flag)`、不是 stored bytes；兩側轉換不同的那幾列（已知 `_DetailMask` 我方 raw／參考 sRGB RT；參考的法線可能是取樣後回讀）**不可以宣告逐位相同或不同**，只能比統計與結構。
3. **樣本數按內容雜湊去重**（參考那 12 張裡 c03 與 c09 是同一份檔）—— 報「幾份獨立樣本」，不要報卡數。
4. **三態分開**：我方有／參考有／兩側都有，**不要把「缺席」折進「相同」**。

**(R4) 而它那句「剩下的材質輸入主要是貼圖」我要修**：臉那一格的成分清單**還有一列開著** —— `_OUTLINE`／**`_OUTLINE_ON` 那個 keyword 閘住的 pass**（264-10/11 標未判），而照 AGENTS 那一條，**一個 keyword 閘住的 pass 不出現在任何一欄 uniform 裡**。它可能只畫在輪廓，也可能畫進剪影內部 ⇒ **若畫進內部，它就是內部那一格的候選之一**。
⇒ 順手一讀（純讀，和貼圖那趟同一批資料）：參考那側 `_OUTLINE_ON` 開著嗎、我方臉的配方有沒有描邊 pass、那個 pass 畫在剪影內還是只在邊緣。

**(R5) 為什麼貼圖那一趟排在任何方向測試之前（寫下來以免被重排）：** 貼圖並列是一個**兩側的忠實性讀數**，**按構造對那個還開著的偏差免疫**；而**每一個方向測試都還被那個偏差傷著**（關 LUT 之後 raw 仍 16～30，而 unlit 網格那一讀說我們在中灰處偏亮 +3～4 階）⇒ 先做不依賴偏差的那一趟。

**(R6) 眼線 `_rimV` 照舊排在這一族之後。**

## 一之三百一十九　貼圖並列找到一個**確定的輸入錯誤**：臉的 `_NormalMap` 位元對、旗標錯 ⇒ 切線 y 參考 −0.017、我方 +0.459；而 `_MainTex` 的 G/B 一致偏高 **6 份獨立樣本**

登記 `ed61036f8`、結果 `ac19c1d80`。四個條件都照做：26 個槽各指回 `KKUTSProgram.inl` 的一行 `TextureN.Sample`（`_DetailMask` 有 3 行）；比**取樣值**不比位元（參考 dump ＝ `Blit` 進 sRGB RT 回讀 ＝ encode(取樣值)，`KKCardShot.cs:505-510`；我方取樣值 ＝ 旗標 ? decode(位元) : 位元）；方法正控是兩側 R、A 逐值相同（c01／c02 的 R 都 0.9612）；按雜湊去重逐列報獨立樣本數；三態分開（兩側都有像素的只有 `_MainTex`、`_NormalMap`；`_DetailMask` 參考只有元資料、表示法不同 ⇒ 另立一列、不判；我方另有 6 個槽參考未讀）。

### ① `_NormalMap`：確定的輸入錯誤，不依賴畫面距離

1 份獨立樣本（c01／c02／c04／c05／c10／c11 同一張；c12 兩側都沒有）。我方位元與參考 dump **逐位相同**（`a24c3690da9758ba`）⇒ 參考讀到 G=B=**0.4914**（平坦）；我方 UE 讀回 `srgb=0`（無 runtime 紀錄 ⇒ `KKRuntimeMaterial.cpp:325 Add(…,true)` ⇒ `:287 SRGB=!Linear`）⇒ 讀到 **0.7295**；KKUTS 用 `.wy` 解法線 ⇒ 切線 y 參考 **−0.017**、我方 **+0.459**。臉的 `_Is_NormalMapToBase／HighColor／RimLight` 都是 1、`_BumpScale`=1 ⇒ 進底色、高光、邊緣光。

### ② `_MainTex`：6 份獨立樣本一致偏亮偏淡

我方減參考（取樣值 RGB 均值）：c01 `(0,+.086,+.092)`、c02 `(0,+.087,+.080)`、c04 `(0,+.074,+.072)`、c05 `(+.033,+.080,+.090)`、c10 `(0,+.049,+.055)`、c11 `(+.047,+.040,+.038)`、c12 `(0,+.058,+.068)` ⇒ **G/B 7/7 為正、R 5/7 逐值相同**。尺寸另立一列（c04 c05 c10 c11 c12 參考 2048²、我方 1024²）。

### ③ `_OUTLINE_ON`（純讀）

參考開著；我方 KKUTS 臉（kind 5）**不看 keyword、一律畫描邊**（`KKRuntimeMaterial.cpp:238-248`，只有 `_OutlineAdjust<=0` 或 `line_width<=0` 才關）⇒ **兩側都畫**；是否畫進內部未量。

### 裁決

**(R1) 兩條進 AGENTS（已落）：** ①**一個「成對改」要先問哪一半是量到正確的** —— 位元逐位同來源 ⇒ 位元是對的那一半 ⇒ **只動旗標**；而「和 matcap 那一筆同一個形狀」只對症狀成立，**修法方向相反**（那裡多做一次 encode，這裡少解一次）。②**一個通道不對稱的偏移，按構造排除了每一個通道對稱的候選。**

**(R2) 修法：給 runtime 紀錄 `srgb=1`，不要拿掉 encode。** 我方沒有多做 encode，那就是來源的位元；拿掉會讓位元離開來源（而那是目前量到唯一正確的一半）。
⇒ 而這是 `Linear` 預設的**第三個呼叫點**（`:302` false／`:306` body true／`:325` `Add(…,true)`）⇒ 按槽的修法**不可以搬動另外兩處**，**每一處各要一道守門與一條反面臂**，守門斷言**送到著色器的值**（不是 stored bytes，照 12-04 那一筆）。
⇒ **而 body 那一處的「良性」要重讀**：當年的依據是 body 的位元是線性的。**同一把尺（ABI 交付位元 ＋ audit 旗標 ＋ 參考 dump）在 body 上是免費的** ⇒ 和差分臂同一趟做：若 body 的位元也是作者那份 sRGB 位元組，這條缺陷在 body 上也成立，而它一直被記成良性。

**(R3) 差分臂照准（它排第一，我同意），而拍前登記要含補償那一支：**
- 只改這一槽、兩臂釘**同一個位移**、帶 264-24 的**內部**誤差棒（≤11%，4/7 下界 ≈0）判；效果落在誤差棒以下 ⇒ 那張卡**未判**，不是沒有效果。
- **變近** ⇒ 內部那一格第一個具名成因。
- **變遠 ⇒ 不回退**（忠實性成立、位元與旗標兩側都讀出來了），而**第一候選是它在補償 `_MainTex` 那個偏亮**（照 12-08「一個錯的值可以在補償另一個未匹配的成分」）—— 這一句**必須在落臂之前寫下來**，否則下一個人會把它回退，而回退之後兩個錯又互相抵銷。

**(R4) ② 的成因查在 ① 之後**，而那個通道不對稱**已經免費關掉兩個候選**（重取樣、輸出轉換）⇒ 剩下的在膚色合成那一層；解析度那一列另立（參考 2048²／我方 1024²）。

**(R5) ③ 從「未判的成分」降級成「兩側都畫、範圍未量」**，而**兩件純讀（資料都在手上）**：①描邊那幾個 uniform（`_OutlineAdjust`／`line_width`／`_LineWidth`）**在不在 264-10/11 那組已對上的鍵裡** —— 在 ⇒ 範圍大致也對上，這一列關掉；②**臉的描邊 pass 讀不讀 `_LineColor`** —— 讀 ⇒ A 線量到的那條摺疊（UE 的 JSON 把 `_LineColor`／`_linecolor` 摺成一個、KKUTS／KKUSS 回退到小寫，兩個值 alpha 0.251 對 0.125）**就落在臉上**，那是一條跨線的具名候選。

**(R6) 眼線 `_rimV` 照舊排在這一族之後。**

## 一之三百二十　溢出那一族是**兩個成員，而第二個繞掉的是覆蓋主張**（`1c5a6aeee`）；而痛點線量出「剝掉中間層再重建」那條路按構造會弄丟飾品

### A 線（`1c5a6aeee`：`clothes_texture.rs` ＋ `unity/bc7.rs` ＋ `Docs/ERROR_LOG.md`）

- **成員一（值被繞回去）** `clothes_texture.rs:1723`：改前 debug `0 passed; 3 failed`、三條都 `attempt to add with overflow`、**0.00s**；`.saturating_add(3)` 只動 `x=2,y=5` 那一格（其餘 152 格逐字不變），而那一格變成 65535 ⇒ **它自己不再行使 16→8 的捨入**，已寫進注解。
- **成員二（覆蓋主張被繞掉）** `unity/bc7.rs:286`：`1` 從 `data[0]` 推成 u8 ⇒ `1u8 << 8` ⇒ 那個「把 modes 平均分散」的迴圈**在我們唯一會跑的 profile 裡從來沒有平均**。而它**沒有從指令語義推**：補一條「mode byte 的 `trailing_zeros` 必須等於 mode」的斷言，拿舊的那一行在 release 下跑 ⇒ `ARM_EXIT=101`、`round 7: the mode byte 0xc7 does not spell mode 7`。
- **分母**：兩處修完 debug 全量 `684 passed; 0 failed; 576 ignored`、1402.85s ⇒ **這一族在這個 crate 裡就這兩個**（而成員一綠之前這一問 0.00s 就停住、問不出來）。
- **debug 1402.85s 對 release 142.60s ＝ 9.8 倍** ⇒ 那是「驗證行一律 `--release`」的成本與它養成的原因。
- 驗證行兩個 profile **分開報並寫明樹的狀態**（debug 那趟是 `249f942f5` ＋ 這一筆；release 那趟之後又進了別線三筆 ⇒ 測試數 685，而那 +1 不是它的）。沒有重建 UE（只動 `#[cfg(test)]`）。
⇒ 我上一輪記成「未解釋」的 `bc7_matches_reference_decoder` **就是成員二**，那一列結掉。

### e-painpoints（E1 已實作未提交，在等 `appearance` 模組的 debug 全量）

- **§E.2／§H.4 那條路量下去是錯的**：套 ops ＋ 剝 ok 區塊 0.30 s（78.6 → 51.8 MB），再 `--oklib card` 封回去 **15.5 s**（→ 71.3 MB、`parts=81`），而那一趟自己印 `converted without 2 part(s) whose zipmods this machine lacks`（`[nep] hibari`、`[nep] klee`）＋ `137.7% ... (limit 100%)` ⇒ **那兩個飾品的資料在卡自己的 `okLc` 裡、被剝掉的那一半帶著** ⇒ **改一個飾品的掛點會讓另外兩個飾品消失，按構造。**
- 正確的那一刀**什麼都不剝**（`raw_card`，套完 ops 原樣寫出去），而那個 premise **從同一趟讀出來、沒有多跑任何東西**（`export_edited` 的 OK 卡分支問 `png_has_chunk(raw, CARD_CHUNK)`，而剝掉之後少 26.9 MB ⇒ 套完 ops 的位元仍帶 `okLb`／`okLc`）。
- 代價也寫下來了：`okLb` 的 session digest 成了舊的，而**開卡路徑一行都不讀它** ⇒ **`okcard-check` 的 digest 比對對工作卡不是守門**。
- 開卡處是**數出來的兩個**（`Session.Open(FString()`），兩處都接；工作卡在 worker 上做、按物件 id 命名、寫前先刪舊的、**不重用**（照「開卡不做每張卡的快取」）。`studio_patch` 走整個 USTRUCT 反射 ⇒ MCP 那一半免費。
- **而那一套守門差點整個空洞**：三道源碼掃描的終止符寫成 `"\n}\n"` 而檔是 **CRLF** ⇒ 一個都不匹配 ⇒ 本體跑到檔尾 ⇒「函式裡有沒有」變成「檔裡有沒有」，**第一趟是綠的**；抓到它的是 `key=145465`（300 字元的函式，整檔 170,962）⇒ 終止符四種都試 ＋ 每個呼叫點斷言本體長度對檔長的比例。另：兩條臂的還原錨點不夠獨特（`";"` 與空字串，544 與 115,254 命中），**工具大聲拒絕了而它看 `git diff` 才發現**。
- 殘餘照實留著：§E.4 的正面 game oracle 未做（要 Studio ＋ 一個 slot）、「換件」那一列待裁、工作卡在 Studio 結束後每個改過外觀的角色留一個檔。

### 裁決

**(R1) 三條進 AGENTS（已落）：** ①**一個靜默回繞繞掉的可以不是一個值，而是一個覆蓋主張 —— 而那比錯的值更糟：測試是綠的，而它覆蓋的是另一個東西**（做法照 A 線：補一條斷言覆蓋主張本身的檢查，拿舊的那一行在那個 profile 下跑；附帶「0.00s panic 讓同一趟後面的問題都不可問」與那個 9.8 倍）。②**一個「剝掉中間層 → 再重建」的來回，丟掉的是只有那個中間層持有的東西，而它在持有那些東西的機器上看不見**（而同一個操作在存檔路徑上是對的 ⇒ 寫下區別的條件）。③**一個行尾假設讓「函式本體」變成「整個檔」，而它第一趟是綠的**（CRLF 專案 ⇒ 終止符四種都試 ＋ 斷言本體對檔長的比例；附帶還原的錨點也要唯一，而「工具拒絕了」要被讀到）。

**(R2) A 線的下一刀：選項 1，而選項 2 當它的順手讀（都是純讀）。** 理由按決策價值不按成本：選項 1 決定**哪個預設適用、描邊那一趟跑不跑** ⇒ 它把那 786 從一個估計變成「真的有幾個進畫面」，而兩種結果**各自讓下一步不同**（多 ⇒ 真缺陷有分母；少 ⇒ 整列降級成潛伏）。選項 2 是眼鏡那一列畫面那一半的前提（要拍得先知道哪幾張卡穿它），免費。
⇒ **選項 3（修法本體）等 B 線那一讀**：我已經要它讀「臉的描邊 pass 讀不讀 `_LineColor`」—— 讀 ⇒ 畫面那一半在臉上、而 B 線的機具已經架好；不讀 ⇒ 可見集在頭髮／Emission／Studio，畫面那一半要另一組機位，那是另一個派工。**在那一讀回來之前不要落修法**（它動 101 張卡的材質輸出）。
⇒ 順便要它用一行確認 `OK_MATERIAL_KEY_FOLD` 那個跨 ABI 儀器的提交狀態（那一筆要兩側同一個提交 ＋ 驗證行寫明 profile）。

**(R3) e-painpoints：§E.2／§H.4 照它量到的改掉，正確的那一刀是 `raw_card`（已實作）。** 提交等那趟 debug 全量是對的（照 12-08 那條）。
⇒ 而**三件要跟著那一刀寫下來**：①`okcard-check` 的 digest 比對**對工作卡不是守門**（寫在那一刀旁邊，否則下一個人會拿它當守門）；②工作卡在 Studio 結束後每個改過外觀的角色留一個檔 ⇒ **那是一條洩漏的雛形**，要麼結束時清、要麼明寫它是刻意的並說上界；③§E.4 的正面 game oracle **排一次**（Studio ＋ 一個 slot ≤20 分鐘）。
⇒ 「換件」那一列我這一輪不裁：它要先答「換件之後 `okLc` 裡那幾個部件的資料還在不在」，而那正是 ② 那條規矩問的同一件事。

## 一之三百二十一　`_LineColor` 786 → **到得了 32 → 16 個材質／6 張卡／3 個相異大寫值**，而**兩個會把它收更窄的篩子都是假的**；眼鏡那一格走完整條鏈

A 線：`0594f9ded`（只加 `#[cfg(test)] #[ignore]` oracle 的計數器，無行為改動）；跨 ABI 儀器 `44007a823`（`ffi.rs` ＋ `KKRuntimeSharedMaterial.cpp` ＋文檔，**一筆**；驗證行 editor `19 action(s)`／game `6 action(s)`、兩條真的 `Link`、profile release）。

### 綁大寫 `_LineColor` 的五個落點，只有兩個這一族到得了

| 落點 | 配方 | 材質數 |
|---|---|---|
| `OutlinePrograms.inl:371` | ForgeHair（`main_hair`） | **11** |
| `OutlinePrograms.inl:239` | ForgeHairFront（`main_hair_front`） | **21** |
| `ForgeEmissionBindings.inl:27` | ForgeEmission | 0 |
| `ForgeStudioBindings.inl:43` | ForgeStudio（`main_item_studio` ＋ `_OKItemAlpha<1`） | 0 |
| `OutlinePrograms.inl:1663` | KoikanoHairSun0 | 0，而且**配方決定從來不回它**（6 處引用全是消費者、沒有一處 `return`） |

**其餘每一支描邊綁的是 `_LineColorG`**，而那個值 `KKRuntimeSharedMaterial.cpp:397` **算出來**（`(.5,.5,.5,1-_LineDepth)`）、一次都不讀卡片的 `_LineColor` ⇒ **按構造不受摺疊影響。**

⇒ **786 → 到得了 32 → 去重 16（卡,shader,材質名）→ 6 張卡（C014／C017／C023／C024／C095／C096）→ 相異值組 4、相異大寫值 3**；適用預設是描邊自己那張表的 `(0.5,0.5,0.5,1)` ⇒ 三個值沒有一個等於它。`32/16=2` 整 ⇒ 每個材質被數兩次（候選：同一材質掛兩個部件，**未讀**）。

### 兩個篩子都是假的

① **alpha 不是篩子**：那支程式**只讀 `cb0[4].xyz`**、`.w` 一次都沒讀 ⇒ 差的是 RGB，**16 個全部不同**（`(0,0,0)` 對 `(0.324,0.093,0.093)`）⇒ 今天頭髮描邊偏紅褐、卡片要黑。
② 「其餘描邊也綁 `_LineColor`」是假的（見上）。

**仍未讀的兩個合項**（所以 16 是**上界**）：(a) 那幾個部件的描邊那一趟**有沒有真的畫**；(b) 三個值都 < 0.5 ⇒ 同一支分支，那一支下游怎麼用它。

### 眼鏡（選項 2）

`rim_cards=1` ⇒ **C069 的 `o_glasses_typeF22_lens`**（`_RimPower=9`）；活性 `pair=2 upper_not_1=1`。整條鏈：`ForgeGlassesBindings.inl:13` offset 168 ⇒ `cb0[10].z`（`floor(168/16)=10`），`ForgeGlassesProgram.inl:38` `r1.w=r1.w*cb0[10].z` **真的取樣**；`:32` `type=3 (1.0,1.0,9.0,0.0)` ⇒ 預設 1.0、範圍 1..9 ⇒ **卡片要上限，摺疊畫成下限。**

### 裁決

**(R1) 兩條進 AGENTS（已落）：** ①**一個用來縮小範圍的篩子，它的那個維度必須是被消費的維度**（附帶兩句：一個被算出來的 uniform 把一整族按構造移出分母 —— 那是「名字相鄰的欄位」的正面用法；一個分母剛好是另一個的整數倍是重複計數的簽名，寫下來標未讀）。②**一格要從「綁定」升級成「取樣」才算進畫面，而「預設正好是範圍的端點」讓那個缺陷最大化。**

**(R2) 它順手答掉 B 線那一問 —— 結論成立而憑據要換。** 它寫「**ForgeSkin** 的描邊不綁 `_LineColor`（`:909`）⇒ 臉不讀它」，而**這幾張卡的臉多數是 KKUTS 不是 ForgeSkin** ⇒ ForgeSkin 那一行對一張 KKUTS 的臉什麼都沒說。**成立的憑據是上面那張五個落點的列舉**（KKUTS 的描邊不在裡面）⇒ 請它把那一句改寫成「依據是五個綁大寫的落點只有 ForgeHair／ForgeHairFront 到得了，KKUTS 的描邊不綁它」。照「掃錯那一支，0 筆會和不存在長得一樣」。

**(R3) 選項 3（修法）解鎖，而畫面那一半**不可以**是「靠近參考」—— 因為那 6 張卡沒有參考。** 那 6 張是 OK 卡，而參考集是 12 張 KK 卡 ⇒ 守門要改成四件：
1. **忠實性**：送出的值等於卡片宣告的那一個（斷言**送到著色器的值**，不是 stored bytes）。
2. **範圍**：那 1337 對裡真的被消費的只有 16 個 ⇒ 其餘按構造不改畫面（`_LineColorG` 是算出來的）—— 這一句已經量到了。
3. **負控**：**12 張參考卡按構造一格都不變** ⇒ **量出來**，不要宣告（這是這一刀唯一能用參考集做的事）。
4. **畫面**：那 6 張卡的頭髮描邊改前改後各一張，預期**由紅褐變黑**；而寫明這是**忠實性的畫面證據，不是靠近參考**。
⇒ **而 (a) 先讀**（那幾個部件的描邊那一趟有沒有真的畫）：它是「16 個上界」與「N 個真的進畫面」的差別，而第 4 件的預期要按它寫。

**(R4) `Docs/ERROR_LOG.md` 它讓著，而它具名了（照規矩）**：那個 path 現在有別線三則未提交（「剝掉再封回去」「函式本體錨點按錯行尾」「套用／還原的錨點要一樣獨特」）⇒ 我讓 e-painpoints 先提交那三則，之後 A 線再把自己這一則寫進去。**而拿回來之前重讀一次那個 path。**

## 一之三百二十二　臂 E 的綠是**按構造的 no-op**（擾動在滿足區內搬動）；那 15 條 automation **不是最後那趟建置跑的**（log 被覆寫）；而「換件」讀出來是**資料沒丟，形狀整個不同**

e-painpoints：`3de05a657`（`Docs/ERROR_LOG.md` 三則，62/0；拿回來之前重讀過 path、提交訊息寫明帶了哪三則與讓的對象；`-o` ＋ 無 `git add`）⇒ A 線可以接上那個 path。

### ① 臂 E：綠的理由是臂被設計反了

斷言 `Drop < Write`（`OKStudioAppearanceOpsTest.cpp:149`），而臂把 `DropAppearanceWork` 搬到**緊接在** `SaveStringToFile` **之前** ⇒ `Drop < Write` 照樣成立 ⇒ **擾動沿路到輸出的權重是零**。編輯套上了、編得過、斷言也有牙。要響，drop 必須搬到 write **之後**。
⇒ 順帶：那三道掃描是**執行時讀檔**的 ⇒ 那條臂**不需要建置**，那一趟的臂建置是純成本。

### ② 那 15 條綠與最後那趟綠的建置不是同一次

腳本三次建置寫同一個 log 檔 ⇒ 跑 automation 那一次的 `action(s)` 被覆寫 ⇒ 只剩**還原之後**那一趟（editor `4 action(s)` ＋ `Link …OKStudio.lib/.dll`；game `3 action(s)` ＋ `[2/3] Link OpenKoikatsu.exe`）。「它 exit 0（不然腳本停了）」是**推論**不是那一行 log。⇒ **正面 automation 要在最後那趟建置之後重跑**。Studio 自測還在跑（67 KB、尚無 selftest 行）。

### ③ E1 未提交；那趟 debug 全量的 log 找不到 ⇒ 不報那個數字，重跑並落檔

照「一份測試結果要帶 HEAD、未提交清單與時間」。其間唯一的程式改動是測試用 `.cpp` 的字串字面轉義（`TEXT("[{'key'...")` 的引號沒轉義 ⇒ MSVC 讀成使用者定義字面，C3680/C3688/C2288 六個錯同一行），Rust 的位元沒變。

### ④「換件」那一讀：資料**在**，而 pack 只會長

`wear_scoped`（`okclothes.rs:870`）只改角色 blocks、出口 `appearance::write_blocks` 留著 IEND 之前每一個 chunk ⇒ 換下來的部件記錄原樣留在 `okLc`；`oklib::merge_card_pack`（`oklib.rs:1134`）是**嚴格並集**（`entry().or_insert()` ＋ records 去重排序、無刪除），唯一會減的 `breed.rs:1208 pack_delta` **不在穿衣路徑上**。
⇒ 真正的形狀：**換上來那一件的資料只能從它自己的 pack 或這台機器的 zipmod 來**，而原版坐標卡**按構造不帶 pack**（注解逐字）⇒ 沒裝那些 mod 的機器上只有原版畫得出來 ⇒ **「換件只列原版」可能是 pack 的性質，不是面板的缺陷**。
⇒ **而它明寫最後那一句是推**：面板實際拿什麼清單作答**沒有讀**（E2 未做），也沒量過「穿一次之後 `okLc` 的 record 數」。

### 裁決

**(R1) 三條進 AGENTS（已落）：** ①**一條順序斷言的反面臂，擾動必須跨過那個順序** —— 在滿足區內搬動它的權重是零，而那條臂會綠、編得過、斷言也有牙（附帶：執行時讀檔的臂不需要建置）。②**一個會被覆寫的 log 檔，讓「這個綠取自哪一次建置」按構造不可答** ⇒ 每次建置一個檔名；而「exit 0 因為腳本沒停」是推論不是讀數。③**一條「只列出 X」的回報，可能是資料模型的性質，而面板看起來就是那個缺陷** ⇒ 兩層都要讀，而判別式是「在一台裝了那些 mod 的機器上再看一次」。

**(R2) ④ 那一列我按它讀到的改寫，而不結案 —— 判別式指名了：** 從「換件會丟資料」改成**「換上來那一件的資料只能從它自己的 pack 或這台機器的 zipmod 來」**（資料層已讀、嚴格並集、三個落點指名）。而結案要兩件：**(i) E2 那一讀**（面板實際拿什麼清單作答）；**(ii) 在一台裝了那些 mod 的機器上再看一次** —— 仍只列原版 ⇒ 面板缺陷；列得出來 ⇒ pack 的性質、這一列關掉。**在 (i) 之前那一列寫「候選：pack 的性質（推）」，不要寫成已結。**

**(R3) 而那個並集只會長 ⇒ 一個要量的分母：穿同一套衣服 N 次之後 `okLc` 的 record 數。** 重複穿同一套而 record 數在長 ⇒ 洩漏，而它會去撞 OK 卡那個**相對**上限（`pack>0` ⇒ ≤（原卡＋它需要的 zipmod）的 100%）。照「`wrote=N of M` 的分母要跨重複讀幾次」。免費、跟著 E1 那一刀做。

**(R4) ②：automation 在最後那趟建置之後重跑一次**，並且**先修腳本的 log 覆寫**（每次建置一個檔名）—— 那是這一族以後都還會咬人的那一行。臂 E 照它說的重做（drop 移到 write 之後、只跑 automation、`cp` ＋ `cmp -s` 還原、套用與還原各印改了幾處）。

**(R5) ④ 那一筆跟著 E1 落進 `Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md` §H.5**（三個落點 ＋ 那句注解 ＋「未讀的那一半」各一行），不留在 scratchpad —— 它要被引用。

## 一之三百二十三　`_LineColor` 那一條鏈讀完：**真的進畫面 0 個**（降級成潛伏）；而同一讀**推翻了修法的形狀** ⇒ 終態改成「不摺疊的傳輸」，而它排在主線之後

A 線：`0594f9ded`、`98e7df0e5`。

### (a) `outline_on=0 outline_off=32` ⇒ 真的進畫面 0 個

那兩支 Shader Forge 頭髮走 `session.rs:1186-1190` 的 else 支 ⇒ 閘門是 keyword `_OUTLINE_ON`，而那 32 個**一個都沒有** ⇒ `source_outline_enabled=false` ⇒ `Part.Outline` 假 ⇒ `KKPreviewRuntimeMaterials.inl:273` 從來不建那個描邊材質。**活性正控**（同趟、同謂詞、同語料）：`materials_with_any_keyword=3582`、`materials_with_OUTLINE_ON=**1758**`／4064 ⇒ **那個 0 是量到的。**
⇒ **786 → 32 → 16 → 0**；R3 的第 4 件（畫面）**不可做**，照登記那也是一個結論。
⇒ (R2) 的憑據也換掉了：「臉不讀 `_LineColor`」依據是**五個綁大寫的落點只有 ForgeHair／ForgeHairFront 到得了**，不是 ForgeSkin 那一行。

### 而同一讀推翻了選項 3 的形狀 ⇒ 沒落刀（對）

「挑贏家（大寫）」會打壞今天正常的查找：`FindValue`（`KKRuntimeSharedMaterial.cpp:374`）**刻意大小寫敏感**，`ToLower()` 退路**只給 `_Color`，或 KKUTS/KKUSS 且不是 `_ShadowColor`**；而小寫拼法綁在 KKUTS/KKUSS **以外**的表裡 —— `_rimpower` **35** 處、`_shadowcolor` **13** 處、`_overcolor3` **14** 處 ⇒ 那些查找沒有退路、會一起掉進預設；而 `:316-319` 的注解寫明那張大小寫敏感的 map **正是為了**擋 `_shadowcolor` 才加的。
⇒ **兩個拼法各有合法的消費者，而 JSON 那一跳只裝得下一個** ⇒ 正確的終態是**讓傳輸不摺疊**（`colors`／`floats` 改成 `[{name,value}]`、UE 那側不經 `FJsonObject` 的 map），跨 ABI **一筆兩側**。

順帶兩個讀：`unity.rs:620-626` 的 `color()` 是「完全同名優先、否則位元序最小」⇒ **Rust 自己的讀者拿大寫**而送出去的摺成小寫 ⇒ 那條「兩條路各自決定而值不同」的成因就在這裡；`Part.LineColor`（`KKPreviewActor.cpp:6242`）帶大寫那一份，只有**舊的 `MakeOutlineMaterial`** 在用，共用材質那條路不讀它。

### 裁決

**(R1) 兩條進 AGENTS（已落）：** ①**一個摺疊的兩側各有合法的消費者時，正確的終態是讓傳輸不摺疊，而不是挑一個贏家** —— 先數兩側各有幾個合法消費者，兩側都非零 ⇒ 挑贏家按構造是錯的；而那是「不要寫第三份清單」的姊妹（**不要用丟掉一個合法分支的方式解決一個歧義**，而那個丟掉在今天的樣本上看不見）。②**一條被量到「真的進畫面 0 個」的缺陷，它的優先序由主線決定，不是由它的機制多確定決定 —— 對機制的確定感不是報酬**（附帶：同一批檔案一次只有一個寫者）。

**(R2) 終態我認可，而這一刀排在主線之後。** 三個理由，都量到了：
1. **它移動主線 0** —— `_LineColor` 進畫面 0 個，而剩下唯一的畫面報酬 C069 的眼鏡**不在那 12 張參考卡裡**。
2. **那一刀要改的 `KKRuntimeSharedMaterial.cpp` 正是 B 線此刻在量的那個檔**（它要動 `:325` 那個 srgb 旗標、正在做差分臂）⇒ 一個跨 ABI 的傳輸改動會**污染它的改前改後**。
3. 它是跨 ABI 一筆兩側 ＋ 兩個 UE 目標 ＋ 一個涵蓋 4064 個材質的負控 ⇒ 成本不小，而報酬今天是一張卡的鏡片。
⇒ **所以現在要的是一條帶範圍的潛伏**（寫進 `Docs/ERROR_LOG.md`）：哪幾處、今天為什麼不生效、**以及它會自己長大**（多一支綁大寫名字的配方 ⇒ 靜默拿到小寫的值），再加上那個終態的設計（`[{name,value}]`）與「為什麼挑贏家是錯的」那三個數字（35／13／14）。

**(R3) A 線下一刀回主線：`_MainTex` 的 G/B 偏移成因。** B 線量到 **6 份獨立樣本 G/B 一致 +0.04～+0.09、R 5/7 逐值相同**，而那個通道不對稱**已經按構造排除**重取樣與輸出轉換 ⇒ 剩下的在**膚色合成那一層**（妝容層、`_overtex2` 的疊法），而那正是 A 線的檔。它是臉那一格 `raw` 偏差（16～30）的候選，**而它在那 12 張參考卡上**（和 `_LineColor` 相反）⇒ 移動主線。
⇒ 參考那側的貼圖 dump B 線已經有（`FaceDMRefU1208\Card<i>.face.tex0_MainTex.png`，帶 pixfnv 與逐通道統計）⇒ 先讀我方那條合成路徑的每一層、找出哪一層把 G/B 推上去；**先讀再量**。

**(R4) `Docs/ERROR_LOG.md` 的 path 空出來了**（e-painpoints `3de05a657`，62/0）⇒ 照規矩**拿回來之前重讀一次那個 path**，再把那幾則寫進去。

## 一之三百二十四　臉 `_NormalMap` 的差分臂 **6/6 同向變近**（而它照登記寫未判 —— 棒子用錯了，我更正）；body 那一讀把我上一輪「只動旗標」的依據換掉了

B 線：登記 `b88ac7f0b`、結果 `6cc926f1e`（本機）。

### 一、body 那一讀（在登記之前量）

去重後三對（c01/02/04/05/11 同一張、c10、c12）。**位元三對都與參考不同**，而**取樣值**逐像素差 max **0.0020**、G mean 0.0006～0.0011（分母是全部像素）；對照：同一份位元當 `srgb=1` 取樣 G 差 **0.17～0.28** ⇒ 那把尺分得開兩種表示。
⇒ **body 的位元已經線性化過，`srgb=0` 是對的** ⇒ R3 那一支（body 也是作者的 sRGB 位元）**不成立**；「良性」**成立而理由換掉**：body 這條路**先解了碼**，不是巧合相消。
⇒ 另立一列：**同一種槽有兩種表示**（body 線性位元＋`srgb=0`；臉 sRGB 位元＋`srgb=0`），而「臉是哪一層少解碼、body 是哪一層解的」**都沒讀**。

### 二、差分臂（組態：HEAD＋關 LUT＋陰影開＋key light 0.8＋環境陰影 Studio，兩臂各兩次啟動）

臂的活性：audit 讀回 N1 臉 `srgb=1` ×28、N0 是 `srgb=0`，而 body 五份 log 全部 `srgb=0`。取景 c06/c07 每趟 frame off（不在這 7 張裡）；N0b 的 c01/c02 單張重拍後 frame ok、dy 與其他三趟相同。產品設定每趟 diff 0、hash 不變。收尾：臨時檔拿回 HEAD、兩個 UE 目標重建成功、讀卡器 root 已回。

| 卡 | Δ（負＝變近） | 底 | 內部誤差棒 |
|---|---|---|---|
| c01 | −0.127 | 0.000 | 0.53 |
| c02 | −0.167 | 0.001 | 0.57 |
| c04 | −0.413 | 0.056 | 0.43 |
| c05 | −0.183 | 0.036 | 0.73 |
| c10 | −0.092 | 0.001 | 0.56 |
| c11 | −0.153 | 0.000 | 0.63 |
| c12（負控） | +0.001 | 0.001 | — |

它照登記判 **6/6 未判**（|Δ| 全在內部誤差棒內），並照列不改判的事實：Δ 在五個位移上**都不翻號**；整格／過渡帶／帶外三欄也 **6/6 負**（過渡帶 −0.6～−1.7）；**Δ 自己隨位移的變化最大 c04 的 0.138、其餘 ≤0.05**。「變遠」那一支沒有出現 ⇒ 補償 `_MainTex` 那個候選這一帳沒用到。

### 三、③ 兩件純讀

描邊 uniform：已比對且相同 —— `_OutlineAdjust` 2/2、`_OutlineColor_Adjust`、`_Is_LightColor_Outline`、`_Is_OutlineTex`、`_Is_BlendBaseColor`、`_BaseColor/_Color2/_Color3`、`_Unlit_Intensity`；未進比對而程式預設等於參考 —— `_Farthest_Distance` 100、`_Nearest_Distance` 0.5、`_Offset_Z` 0；**`_Outline_Width`：參考 0，而我們的程式只宣告、不讀 ⇒ 不是成分**（照「綁定不等於取樣」）。**而寬度與顏色走全域 `_linewidthG`／`_LineColorG`（`KKRuntimeSharedMaterial.cpp:387/388），參考側沒讀 ⇒ 未判。**
②**臉的描邊不讀 `_LineColor`**（KKUTS 描邊像素程式與主程式都只有 `_LineColorG`，`KKUTSOutlinePrograms.inl:17`、`KKUTSBindings.inl:91`）⇒ A 線那條摺疊**落不到 KKUTS 臉上** —— 和 A 線那張五個落點的列舉一致，兩條線的憑據現在對上了。

### 裁決

**(R1) 兩條進 AGENTS（已落）：** ①**一個 Δ 的判准不是絕對讀數的誤差棒 —— 兩臂釘在同一個位移時那個不確定度大半共模，而正確的棒子是 Δ 自己跨位移的變化**（換棒子的四個正當理由寫成範本）。②**「我方的位元對不對」的判准是這個專案對那個槽的約定（哪一層解碼），不是「位元是否等於來源那份 dump」。**

**(R2) 判准我換，而 6/6 從「未判」更正成「變近」。** 理由四條、都在手上：**①那個區分是 264-24 R4 事先登記的**；**②新棒子量到了而且同種**（Δ 跨位移變化 ≤0.05，c04 0.138）⇒ 逐卡 |Δ| 都超過它（c01 0.127／c02 0.167／c04 0.413／c05 0.183／c10 0.092／c11 0.153）；**③方向在兩種棒子下相同**（沒有在搶救一條會紅的臂，是把過度保守的未判更正成判）；**④旁證獨立**（五個位移不翻號、三欄 6/6 負、負控 +0.001 在底內）。
⇒ **而偏差那一列不換棒子**：絕對距離照舊用絕對的誤差棒，**只有 Δ 換。** 這一句要寫在帳上，否則下一個人會拿這個先例去鬆掉偏差那一列。
⇒ 它照登記保守、而且把不改判的事實照列出來，是對的做法：**判准由我換，而它不自己換** —— 那正是「不要替守門找理由」在子線那一側的正確形狀。

**(R3) 修法先讀一件，再選層 —— 而畫面證據不必重拍。** body 的約定是「**我方解碼、交付線性位元、旗標 0**」而臉不照它 ⇒ 兩層：**(A)** UE 給 runtime 紀錄 `srgb=1`；**(B)** 我方像 body 一樣先解碼。兩層**送到著色器的值相同** ⇒ 那筆 6/6 的證據對兩層都成立。
⇒ **先讀「body 是哪一層解的、臉是哪一層漏掉的」**：body 的解碼在一個共用落點而臉沒經過 ⇒ 選 **(B)**（一處、同一側、順手消掉「同一種槽兩種表示」那一列，而且**不必碰 `KKRuntimeMaterial.cpp` 那三個 `Linear` 呼叫點**）；臉的位元另有消費者非得是 sRGB ⇒ 選 **(A)**，而那時三個呼叫點各要一道守門與一條反面臂。
⇒ 我上一輪「只動旗標、不動位元」的裁決**依據作廢**（那時以為位元同來源就是對的那一半），**而結論待那一讀**。

**(R4) ③ 收下：** `_Outline_Width` 判「不是成分」對（參考 0 ＋ 我們不讀）。**而寬度／顏色那一列（全域 `_linewidthG`／`_LineColorG`，參考側沒讀）是 B 線手上唯一還能自己關掉的成分列** ⇒ 排在 (R3) 之後、用它那支參考探針讀一次。

**(R5) ② `_MainTex` 的成因不要兩條線一起挖**：我已經派給 A 線（膚色合成那一層是它的檔，而它在那 12 張參考卡上 ⇒ 移動主線）。B 線等它指名哪一層，**再跑差分臂**（那是只有 B 線做得到的那一半）。

## 一之三百二十五　臂 E 那句的字面是 `(2355 < 2149)` 不是 `>`（子線更正協調者的轉述）

原文逐字：`Expected 'dropped before the request is written (2355 < 2149)' to be true.` ⇒ 那個 `<` 是**斷言自己的主張**（`Drop < Write`），而印出來的兩個數說它為假。我轉述成了**真實的關係**（`2355 > 2149`）—— 意思對，**字面不是那樣**，而下一個人拿那串去 grep 在樹上與 log 裡都 0 命中。

**核過：那串錯的字面沒有進任何版控檔**（AGENTS.md 0、Docs/ERROR_LOG.md 0；計畫文檔那個 `2355` 命中是第 19 行一個檔名裡的數字，不是它）⇒ 只在對話裡出現過。

**裁決：就地加進那條規矩**（照「一條規矩的例子錯了，傳得比一支錯的程式更遠」）—— 那條臂的訊息要帶兩個位置的數字，**而斷言裡那個比較符號是它的主張、不是真實的關係**，不要轉述成真實的關係。

## 一之三百二十六　約定不是一種是**三種**（我的前提錯了）；臉**根本沒有法線落點** ⇒ 裁 **(A′)**：照 head 家族，位元不動、在 Rust 打紀錄 `[1,w,w,1,1]`

B 線（264-27，純讀）。

### body 在哪一層解碼

`extract.rs:836` → `convert_runtime_normal_map_me_override` → `clothes_texture.rs:925-937`（預設 `MeNormalSrgb::All`、`rows_effective(png, true, …)`）⇒ **在 Rust 把 G/B 線性化**；不寫紀錄 ⇒ UE `:325` `Linear=true` ⇒ srgb=0。來源是**卡片 ME 的 override**（`cf_body_00_base_n`，3539051 bytes），也就是作者的 sRGB 圖。

### 臉漏在哪裡

`cf_O_face normal_map` 85412 bytes、fnv `48e83065…`，與參考那份**位元相同**；runtime 紀錄裡**沒有** `_NormalMap`、也沒有 `_OKSourceNormalMap`。讀碼：臉主網格在 `extract.rs` 的 face 區塊（`compose_face_texture` → face/me masks `:1467-1481` → overlays/skin draw → emit `:1503`），**整條路上沒有任何法線轉換、也不打紀錄**；head 那邊有轉換（`head_body.rs:219-225`／`:259-263`）但它在 `resolve_head_detail_texture` 裡，而臉主網格**不是** head detail（`head_detail_source_spec` 對 `cf_o_face` 回 None），而且 head detail 的迴圈在 face emit **之後**。
⇒ **不是「漏了那個共用落點」，是根本沒有法線落點。**

### 三種並存的表示（我上一輪的前提錯了）

①body：線性位元、不寫紀錄、UE `Linear=true`；②matcap 族：線性位元 ＋ 紀錄 `[1,w,w,0,0]`；③head detail／配件／`push.rs` 的 `source_program||is_glasses`：**sRGB 位元 ＋ 紀錄 `[1,w,w,1,1]`**（`store_srgb=true`）。⇒ 「交付線性位元、旗標 0」**只對 ①② 成立**，而③就是 (A) 的形狀、只是在 Rust 打紀錄。

### 裁決

**(R1) 兩條進 AGENTS（已落）：** ①**同一個槽可以有好幾種並存的表示，而「約定」是按家族的** ⇒ 問「這個對象屬於哪一個家族」，而**缺陷是那個沒有家族的對象**；「同一種槽幾種表示」那一列**不是缺陷**。②**一行 log 把參數寫成字面字串，比一個呼叫點傳進來的常數更糟 —— 它可以和實際跑的那一支相反，而它讀起來像那一趟的讀數。**

**(R2) 裁 (A′)：照 head 家族，位元不動、在 Rust 打紀錄 `[1,w,w,1,1]`。** 四個理由：
1. **它照一個既有家族，而不是發明第四種**（「不要寫第三份清單」的姊妹）。
2. **位元不動 ⇒ 保留「位元逐位同參考」這條最便宜的守門**，而那條守門現在就是綠的。
3. **(B′) 會多一次 8-bit 量化**（encode → decode → 再存），而那個損失沒有任何人要。
4. **不必碰 `KKRuntimeMaterial.cpp` 那三個 `Linear` 呼叫點**（紀錄在 `:292` 就蓋掉預設）⇒ UE 一行不改、blast radius 最小，而那三個呼叫點是一個已經咬過人的雷區。
⇒ 而它明寫旗標（不靠「無紀錄」繼承預設）照「無紀錄不是中性的」，對。
⇒ **264-26 那筆 6/6 對 (A′) 成立**（兩層送到著色器的值相同）⇒ 不必重拍。

**(R3) 那行說反話的 log 跟著這一刀修**（`extract.rs:834-835` 的 `rows(false,false)` 與 `note_normal_map(…, false)`）：印**實際的引數**，呼叫點補的印 `(const)`。同一個檔、無行為改動 ⇒ 同一筆提交可以，而**提交訊息要把兩個 hunk 分別點名**。

**(R4) 守門照它的提議，而我加一條臂與一個正控：**
- 斷言**臉 `_NormalMap` 的取樣值 ＝ 參考那份的取樣值**（那是真正承重的量），並一併斷言**三元組**（位元、被取樣的那個名字 `_NormalMap`、旗標／mip 政策）。
- **臂一**：拿掉那一行紀錄 ⇒ 必須紅。
- **臂二**：紀錄寫成 `[1,w,w,0,0]`（srgb=0）⇒ 必須紅，**而訊息要指名 srgb** —— 少了臂二，那道守門守的是「有沒有紀錄」，不是「旗標對不對」，而旗標正是這一刀改的那一樣。
- **正控**：挑一張**真的有臉法線**的卡（c01 已讀到 85412 bytes）—— 挑到沒有的那張，「相等」會是空洞真理。
- `SESSION_CACHE_REVISION` 升一號，而那條反面臂的主張**降級成可量的那一個**：「**暖讀拿到的也是新輸出**」（照 12-08 那一筆：鍵含原始碼雜湊 ⇒ 「這個 bump 本身是那個原因」按構造不可量）。

**(R5) 撞檔：兩條線在不同的樹，所以這不是覆寫，是整合時的合併衝突。** B 線在 F 樹、A 線在 E 樹 ⇒ 不共用工作樹。而落點（`extract.rs` 約 `:1481-1499`）和 `compose_face_texture`（`:1430-1459`）同一個函式、相距約 30 行 ⇒ **整合時會撞**。三件：①**A 線此刻是在讀、不是在寫**（我派的是「先讀我方那條合成路徑的每一層」）⇒ B 線現在落刀沒有問題；②兩邊的 diff 各自壓到最小、**只碰自己那一段**；③我把行號範圍轉告 A 線，它要寫的時候知道那一段已經有人動過。

**(R6) 一個立案（不承重，不改這一刀的選擇）：** 參考 dump 的 `R=255`、A 存 x ⇒ 臉的位元**已經是 ME 轉換後的形式**，而**我們這一份為什麼已經是這個形式沒追**（`unity.rs:5730` 的 GPU readback 是候選）。
⇒ 而它指出一個更尖的不對稱：**body 的 ME override 走轉換器，臉的 ME override 不走** —— 兩個都是 ME override。那一列立案（「兩個 ME override 的消費者為什麼路不同」），**而我明寫它不承重**：(A′) 的四個理由一條都不依賴它。

**(R7) (R4) 描邊全域那一讀照舊排在這一刀之後**（它照我的順序沒動，對）。

## 一之三百二十七　那個 `0 of 83 parts moved` 是**等待不足**（`SyncNow()` 不涵蓋「worker 還在開」）⇒ 旁邊那兩格的「通過」是同一個 actor 自己對自己；而這一條**每一個 Studio oracle 都會踩到**

e-painpoints（§E.4 第二趟：儀器的洞已關上，`83 compared of 83`，一個部件都沒丟）。

### ① 輸入是對的（量到）

`#[ignore]` 診斷讀 C001 自己的槽：`ACCSLOT 0 type_id=122 id=28 parent="a_n_headside" worn=true`，而**空槽是 `type_id==120`**（`appearance.rs:277` 清槽寫的就是 120）⇒ 「我改到一個空槽」那一支死了。
⇒ 而一個儀器的形狀要記：那份 `properties` 報告**對 51 個槽每一個都給一行可編輯的 `parentKey`**（不管穿沒穿），整份報告 `.type` 與 `.id` 行**各 0 筆** ⇒ **「slot 0 有 parentKey」說不出那裡有沒有飾品。**

### ② 管線是對的（量到，而且是最強的那種對照）

走**讀卡器自己那條門**（`oklib::root_for_card` 把不存在的遊戲根映到基礎庫 → `session::open`，`ffi.rs session_open` 就是這條），把 Studio 寫出來的工作卡並排 C001：**`cf_hair_07_00_a` 移動 51.529 cm，其餘 57 個部件全部 0.000，>10 cm 的恰好 1 個**；而 `positions` 與 `rest_positions` **一起**移動（centroid 與 rest 逐值相同）⇒ 「讀錯陣列」那一支也死了。
⇒ 附帶一個門的讀數：`portable::load_outfit` 是 legacy `okPv` 那條門，對 OK 卡回 `PNG has no portable snapshot` —— **門錯了，不是卡壞了**；而 `configured_library()` **只認 `OK_BASE_LIBRARY`**，不設它 OK 卡會被當成原作卡而要 abdata。

### ③ 那個 0 是等待

`UOKStudioGame::SyncNow()`（`OKStudioGame.cpp:1706`）的迴圈條件是 `HasPendingBuilds()`，**而它不涵蓋「角色的 session 還在 worker 上開」**（`AOKSceneActor::OpeningCharacters()` 的注解逐字）；開一張 78 MB 的工作卡約 **8 s** ⇒ `After` 讀到**舊 session**。
⇒ **而它同時解釋旁邊那兩格為什麼「通過」**：`83 -> 83 parts` 與 `83 same, 0 different` 都是**同一個 actor 自己對自己**，而那 0.016～0.53 cm 是兩次讀之間**動態骨的漂移**（最大的正好是頂點最多的長髮）。
⇒ 修法三件（已落、重跑中）：`Settle()` 等到 `OpeningCharacters()==0 && !HasPendingBuilds()`（上限 60 s）；**把三次 settle 的秒數印出來**；加一格 **`Check(SettleWork > .2)`**。

### 裁決

**(R1) 兩條進 AGENTS（已落），而第一條照它自己的措辭寫：** ①**在 Studio 裡量任何東西之前，等的條件要是「沒有 worker 還在開 ＋ 沒有建置剩下」兩件，不是 `SyncNow()`；而等了多久要印出來並斷言它非零** —— 一個秒數接近零的 settle，和一個真的沒有變化長得一模一樣；而**一個「改前改後相同」的守門，在等待不足時按構造會通過**。②**一個錯的門會回報成「卡壞了」，而錯誤訊息描述的是那扇門的期望、不是卡的狀態**（附帶：對照最強的版本是**走產品自己那條門**；以及那份列舉 51 個槽的報告按構造答不了「這個槽是空的嗎」）。

**(R2) 它說「這一條不只是我這一刀的」—— 對，而傳播的管道就是 AGENTS 那一則，不必逐個通知。** 這個專案現在同時有幾條線在 Studio 裡量東西，而那一則是下一個人落第一道 Studio 守門之前會先讀到的地方。我不去動別組的樹。

**(R3) 而這一輪它自己抓到的那個形狀是這一刀裡最值錢的：** 它沒有在「`0 of 83` ⇒ 我的輸入沒用」停下來，而是去問「**我送的那個輸入到不到得了畫面**」，然後用**三個獨立的讀**（輸入／管線／等待）把 0 的歸屬釘住。那正是「一個 0 是儀器不存在」那一族的正確查法，**而這一次第三種形狀是「儀器在對的地方、而我讀得太早」。**

**(R4) 其餘照舊：** oracle 第三趟（建置 ＋ settle）與 debug 全量跑完 → **E1 提交**（驗證行四件：profile、HEAD、未提交清單、時間）→ R3 那個分母（穿同一套 N 次之後 `okLc` 的 record 數）→ E2。那三件跟著 `raw_card` 落。slot ≤20 分鐘、跑完關掉並 release。

## 一之三百二十八　(A′) 已落（`6394964cf`）：臉 `_NormalMap` 照 head 家族打紀錄 `[1,w,w,1,1]`，兩條守門綠、兩條反面臂紅；缺口是 **debug 全量**與**那個 bump 保護誰**

B 線（264-27 落刀，程式 `6394964cf`、帳 `86b9c1734`，只在本機、沒推）。

### 落了什麼

- 臉：`extract.rs` face 區塊，`face_alpha_blend` 之後、emit 之前；條件 `material_editor_converts_normals`；做法 `mark_face_normal_srgb`（＝head 家族的 `mark_native_runtime_normal_texture`）明寫 `[1,w,w,1,1]`。**位元不動、UE 一行不改** ⇒ 照 (A′) 的四個理由。
- log：同一筆提交、訊息分別點名兩個 hunk。arm 名改印實際引數（c01 `rows(source_srgb=true,flip=false)`），bundle 那支標 `(const)`；`note_normal_map` 改傳實際的 `src_srgb`（c01 `src_srgb=true`）⇒ **那行說反話的 log 修掉了。**

### 守門（兩條綠）

- 純測試 `face_normal_record_is_the_head_family_srgb`：紀錄存在、srgb=1、mip_policy=1。
- game oracle `face_normal_samples_like_the_original_at_the_abi`：正控 c01 真有臉法線（85412 bytes）；三元組（像素 FNV `a24c3690da9758ba`、srgb=1、mip=1）；**承重的量是取樣平均 G 0.4914／A 0.4970，與原作相同、容差 0.0005**；缺遊戲或缺卡印 SKIPPED。

### 反面臂（兩條紅，而且分工對）

- 臂一（拿掉那一行呼叫）：oracle 紅（`reaches the ABI with no runtime record`），**純測試照綠，因為它不看接線** —— 它自己寫明接線由 oracle 守。
- 臂二（紀錄寫成 `[1,w,w,0,0]`）：兩條都紅，訊息 `record srgb=0 (want 1)` ⇒ **守的是旗標，不只是「有沒有紀錄」。**

### 它自己標的未量：那個 bump 在這條路上是 no-op

`SESSION_CACHE_REVISION` 59→60，而那個鍵**只用在 OK 卡開卡快取裡**（`oklib.rs:1732-1763`）；**c01 是原作卡 ⇒ 這條路不經過那個快取** ⇒ 它沒有拿「連跑兩次都綠」當那一臂的讀數。要量它需要一張**帶臉法線的 OK 卡**（從 KK 卡轉、走 KK 的基礎庫），手上沒有。

### 裁決

**(R1) 收下 (A′)，兩條守門與兩條反面臂都照要求，而臂一／臂二的分工值得照抄：** 一條純測試守「值對不對」、一條 oracle 守「接線到不到得了」，而**臂一讓純測試照綠**正是它們覆蓋不同性質的證明 —— 它明寫了這一句，所以那個綠不是漏報。

**(R2) 一條進 AGENTS（已落）：一個快取版本號的 bump 可以落在一個按構造不讀它的族群上 —— 而它和一個生效的 bump 長得一模一樣；它保護的是誰要明寫。** 這是「派一個正控之前先問那條路會不會問到那個輸入」的第三個實例，**而這一次不生效的不是臂，是那一刀自己的一半**。做法：bump 時寫明它保護哪一族（這一筆：以後從 KK 卡轉出來的 OK 卡，而那一族今天不存在 ⇒ 未量、有界）；寫不出來就是儀式，而它的代價不是零 —— 它讓每一個**別的**族群的暖讀整批失效一次。
⇒ **不要回退那個 bump**（它對未來那一族是對的），而帳上與提交訊息要補那一句它保護誰。

**(R3) 一個實質缺口：profile 只有 release。** 全量 `655 passed／0 failed` 是 `--release`，而 `extract.rs` 是共用程式 ⇒ 照 12-08 那條（驗證行一律 `--release` ⇒ 溢位、`debug_assert!`、`debug_assertions` 那一族在我們的驗證行上永遠是綠的），**至少要對改到的那幾個模組跑一趟 debug**。A 線那一族（`clothes_texture.rs`／`unity/bc7.rs`）剛修完、debug 全量現在跑得完（684 passed／0 failed／576 ignored、1402.85 s）⇒ 這一趟不會被別人的 panic 擋住。跑完把 profile 寫進驗證行。

**(R4) 描邊那兩個全域量照它的程序，而三件要先做：** ①**跑前備份是檔案複製，不是記憶體快照**（runner 只留記憶體快照那個缺口已經咬過一次，11 個 cfg 被改寫而還原不了）⇒ 它說自己先複製一份 BepInEx/config，對，而**跑後逐檔比 hash**，不是只比它認得的那幾個鍵。②**時間窗先報**，給任何可能同時碰那個 KK 安裝的線。③**「原作」兩個字在這個專案預設是「原作＋使用者裝的東西」** ⇒ 讀出來的 `_linewidthG`／`_LineColorG` 要帶那台的版本與 plugins 清單，否則下一個人會把它當 vanilla 的值。

## 一之三百二十九　描邊寬度那一格關掉（兩側逐值相同）；顏色兩側同值**而那個相同落在 `_LineDepth=1` 這個端點上** ⇒ 有界潛伏，不是結案

B 線（264-28，程式與帳 `dbab06b5b`，只在本機、沒推）。

### 那一行探針改動的第一個輸出就是修正本身

全域分支原本只用 `GetGlobalVector`，而 float 全域量這樣讀會讀成 0 ⇒ 這一趟**本身就是那個修正的讀數**：`_linewidthG` 用 vector 讀得 **0**、用 float 讀得 **0.3025641**。
⇒ 正控 `_ambientshadowG` 讀到 `0.502×3 / 0.782`（已知的 Studio 值）⇒ 兩條路都張得開。
⇒ 這是「一個讀錯型別的存取器會回零而不報錯」那一族**在取讀數之前**被抓到的最強形式：少了那一行，`_linewidthG = 0` 會和「這個全域量不存在」長得一模一樣，而整個描邊那一格會被判成「原作沒有這個量」。

### 寬度：關掉（兩側逐值相同）

- 參考：`_linewidthG` = **0.3025641**（身體與臉、c01 與 c12，四份全部一樣），對上這個安裝的 `system.xml`（`lineWidth=0.3025641`、`lineDepth=1`）。
- 我方（`OK_OUTLINE_DUMP=1`）：從 MID 讀回 **0.302564**（臉與身體都是）⇒ **逐值相同。**
- BepInEx：跑前逐檔備份，跑後 config **3315** 檔、plugins **510** 檔都是 **0 differ** ⇒ 那是「跑前備份是檔案複製，不是記憶體快照」的正確執行。

### 顏色：兩側同值，而那個相同落在端點上

- 參考：`_LineColorG` = **`0.5,0.5,0.5,0`**。
- 我方**沒讀回**（那行 dump 只印寬度那一族）；按碼（`:388`）等於 `(.5,.5,.5,1−_LineDepth)`，而 `_LineDepth` 讀的是同一份 `system.xml` ⇒ 值是 `0.5,0.5,0.5,0`。它自己標成**「讀碼＋同一份設定」，不是讀數**，並說升成讀數只要把它加進那行 dump。
⇒ **而我加一層**：`lineDepth=1` ⇒ `1−_LineDepth` 取到 **0**，而 `_LineDepth−1`、`(1−_LineDepth)²`、一個恆為 0 的常數**在這一點全部也是 0** ⇒ 那個「相同」只釘住一條單參數家族的**一個點，而那個點正是它的端點**。

### 另立一件（它自己提的，對）

我們的描邊寬度是**合成值** `__OK_OutlineWidth = _linewidthG × _OutlineAdjust/3`（`:385`），而原作的頂點程式**直接讀那兩個量** ⇒ 兩個輸入都對上了，而**那個合成是否等價於原作的公式不在這一讀裡**。

### 裁決

**(R1) 寬度那一格關掉，收下。** 兩側逐值相同、兩張卡四份一致、對上 `system.xml`，而收尾乾淨（root 已還原到 `D:/KoikatuSunshinezz`、`DefaultGame.ini` diff 0、樹裡只剩 BuildStamp 與 `UserData/`）。

**(R2) 顏色那一格**不是**結案，而它要兩步，順序不要混：** ①**先升成讀數**（把 `_LineColorG` 加進那行 dump，成本一行）—— 在它升級之前那一格是「讀碼＋同一份設定」；②升級之後**它仍然只是在 `_LineDepth=1` 這一點相同，而那是端點** ⇒ 寫成**有界潛伏**：判別式是那個參數的第二個值（換一個 `lineDepth` 不同的安裝，或覆寫它）。
⇒ **而那個第二個值不必現在取**：今天沒有症狀、分母是這一個安裝。寫下來就夠，不要寫成「關掉了」。

**(R3) 一條進 AGENTS（已落）：兩個不同的公式會在一個退化點上給出同一個值 —— 而那個退化點常常正是預設值 ⇒ 一個「兩側相同」的比較在那裡按構造分不開它們。** 這是眼鏡 `_RimPower`「預設正好是範圍的端點讓那個缺陷最大化」的**鏡像**：那裡預設把缺陷放到最大，**這裡預設把它藏起來**。做法是一個比較通過時問那個相同發生在哪一點、那一點退不退化。

**(R4) 合成值那一件照它的立案，而它的判別式也要寫出來：** 兩個輸入都對上 ⇒ 分歧只可能在**合成的形式**（`× _OutlineAdjust/3` 對原作頂點程式裡的那兩行）⇒ 那是一個**讀**（原作頂點程式那兩行怎麼用這兩個量），不是一個量測；而它和 (R2) 一樣**今天沒有症狀**，排在主線之後。

**(R5) 排程：那條差分臂在等 A 線，而 debug 全量不等任何人** ⇒ **現在就跑那一趟**（上一輪 (R3) 要的，約 23 分鐘），不要在等 `_MainTex` 的時候空著。

## 一之三百三十　`_MainTex` 的表示法那一層**按構造關掉**（三段對稱）⇒ 剩下只有三個算術輸入，而它們要那 12 張卡 ⇒ 交 B 線；順手兩條無參考的列

A 線（`e-cardload`，帳 `02de103a1` 上一輪已落）。

### 我提的那個形狀死了，而它是逐段讀出來的

「臉沒走到的轉換」這個形狀在 `_NormalMap`／`_DetailMask` 上成立，**而 `_MainTex` 這一條鏈三段都對稱**：

| 段 | 讀到／量到的 | 結論 |
|---|---|---|
| 輸入 | 臉圖 `cf_face_00_t` **`srgb:false`**（量到），`clothes_texture.rs:142` 因此回 raw | KK 是 linear 工程（帳 `2b1299007`）⇒ Unity 對 `m_ColorSpace=0` 也回 raw ⇒ **一致** |
| 輸出 | `CustomTextureCreate.cs:181-187` 在那次 blit **前後強制 `GL.sRGBWrite=true` 再還原** | 那個 encode **本來就該在那裡**，而我們 `face_create.rs:76-77` 就是 encode ⇒ **一致** |
| 紀錄 | 臉走 `extract.rs:1469` 的 `mark_runtime_main_texture` ⇒ `[1,1,1,1,1]`；body 走 `head_body.rs:753` **同一支** | 欄位義是讀來的（`ffi.rs:2600-2601`：`[filter, wrap_u, wrap_v, srgb, mip_policy]`）⇒ **兩側 srgb 都是 1，沒有分叉** |

⇒ **剩下的範圍只有那三個算術輸入**：`mask.{r,g,b}`、`skin`、`skin_sub`，而它們要那 12 張卡 ⇒ **在 B 線的樹上。**
⇒ 它自己的分寸：差點把那個陣列的 index 0 讀成 srgb（第一個 1 看起來就像它），去讀 `ffi.rs` 的解包才對 —— 那正是「一個欄位的意義是一個未經量測的假設」。

### 兩條無參考的列（分母未量）

- **`extract.rs:1471-1478`**：`compose_face_texture` 回 `None` 的那一支設了 `texture_png`（`solid_png(skin_tint,512,512)`）**而沒有呼叫 `mark_runtime_main_texture`** ⇒ 那個槽變成**無紀錄** ⇒ 繼承呼叫點的預設，而那三個呼叫點的 `Linear` 彼此不同（`KKRuntimeMaterial.cpp:302`／`:306`／`:325`）。
- **`head_body.rs:387`**：同一個 `_MainTex` 槽寫 `[1,wrap,wrap,1,**0**]`，而其他每一個寫入者都是 mip_policy **1** ⇒ 同槽兩個寫入者、兩種 mip 政策。

### 裁決

**(R1) 收下，而那個形狀是我提的、它死了。** 分層：**方法適用**（逐段讀輸入／輸出／紀錄）、**機制不適用**（「臉沒走到的轉換」只在那兩個槽上成立）⇒ 這是「一條先例的方法適用而機制不適用」的第二次付錢，**而這一次我跨的是槽，不是時間** —— 照「同一個槽可以有好幾種並存的表示，而約定是按家族的」，一個機制在槽 X 上成立**不轉移到槽 Y**。
⇒ 而它沒有只說「不是它」，是**三段都讀出來**並各寫一行結論 ⇒ 那個「按構造不成立」才站得住。

**(R2) 那三個算術輸入交 B 線**（`mask.{r,g,b}`、`skin`、`skin_sub`）—— 照「派一個量之前先問那份資料在哪一棵樹」，而這一次是 A 線自己認出來的。B 線那條差分臂的前置從此變成**讀出那三個輸入兩側的值**，不是等一個「層」的名字。

**(R3) 兩條列各要一個分母，而第一條是那條規矩的第四個呼叫點：**
- `extract.rs:1471-1478` 的無紀錄：**它是「無紀錄不是中性的」在 `_MainTex` 上的第一例**（前三個都是法線槽）⇒ 分母是「`compose_face_texture` 回 `None` 的頻率」（101 張 OK 卡 ＋ 那 12 張），而**那個數決定它是潛伏還是現行**。
- `head_body.rs:387` 的 mip_policy 0：判別式是**那個 0 是不是那條路刻意的**（單層對整條 mip 鏈）⇒ 加**寫入者標籤**，並數有幾個部件經那一支。兩者都是純量測、在 A 線手上的 101 張上做得完。

**(R4) 一個更正收下：`Docs/ERROR_LOG.md` 那幾則上一輪已落（`02de103a1`），而我的收尾還把它列成待辦。** 我的錯；那一筆提交前重讀過 path、`3de05a657` 已進。

**(R5) 分工不重疊：** A 線做 (R3) 兩個分母（它有 101 張），B 線做那三個算術輸入（它有 12 張）。

## 一之三百三十一　那一格新紅的是**它自己的門檻**（0.01 cm 低於重建噪聲，18/83）；而身分那一支由三個獨立讀數死掉 —— 九個候選一起結清

e-painpoints（§E.4）。

### 身分那一支死了，而這次是三個獨立的讀數

三個快照是三個**不同**的 actor：`KKPreviewActor_5`／`_6`／`_7`（位址各不相同）⇒ 「我讀的是同一個 actor」那一支**不再開著**。
⇒ 連同髮束（這角色沒有 HairDeck）、status override（新角色 `StatusJson` 回空字串）、clothes-state scope（兩臂真的不同、結果相同）**一共死了九個候選**。

### 那一格的紅是門檻，不是程式

還原守門用 **0.01 cm** 判「這個部件動了沒有」，**而重建本身的噪聲比它大** ⇒ 83 個部件裡 **18 個**被判成動了。
⇒ 修法：**先量那個底，再按它判**（底 ＋ 十倍）。重跑中。

### 裁決

**(R1) 九個候選結清，而身分那一支的死法值得記：三個獨立的讀數（三個不同的 actor 位址）。** 上一輪那個 `0 of 83` 的歸屬是「讀得太早 ⇒ 同一個 actor 自己對自己」，而這一次它**證明了那三個快照確實是三個不同的 actor** ⇒ settle 的修法生效了，而那一格現在量的是真的差。

**(R2) 一條進 AGENTS（已落）：一個在量到噪聲底之前就挑好的門檻，報的是噪聲 —— 而一個很緊的門檻讀起來像嚴謹。**
⇒ **而它和同一個儀器的另一個失效模式互為鏡像**：讀得太早 ⇒ **什麼都沒動**（假的 0）；門檻低於底 ⇒ **什麼都動了**（假的 18）。**兩個都給出一個看起來合理的數字。**
⇒ 做法：門檻要從量到的底導出，而那個底是**這個操作**的底（重建、重開、換卡各自一個，不可跨操作沿用）；而兩邊都要分母（底量在幾個部件上、門檻之上有幾個）。

**(R3) 它自己抓到並改對了 —— 那是這一輪最值錢的一件。** 一個 0.01 cm 的門檻看起來就是在很小心，而它只說明挑它的人沒有量過底；它沒有拿那 18 個去配一個機制，而是回頭問那把尺。

**(R4) 順序不變：** 這一趟重跑 → debug 全量（`appearance`）→ **E1 提交**（驗證行四件：profile、HEAD、未提交清單、時間）→ 穿同一套 N 次之後 `okLc` 的 record 數那個分母 → E2。slot ≤20 分鐘、跑完關掉並 release。

## 一之三百三十二　兩條列的分母都是 **0**（各帶非零活性）：臉的無紀錄是潛伏；`mip_policy 0` **按構造不到 ABI**、不是缺陷 —— 而同一處**繞過了寫入者儀器**，那是獨立的一小列

A 線（`01d225a67`，只動 `#[cfg(test)]`）。

### (1) 臉的無紀錄分支（`extract.rs:1471-1478`）

`cf_O_face_parts=**101** of_which_no_MainTex_record=**0**` ⇒ 101 張 OK 卡沒有一張的臉送出一個沒有 `_MainTex` 紀錄的槽 ⇒ **潛伏，不是現行**；「今天繼承哪一個呼叫點的預設」那一問**今天沒有實例**，`:302`／`:306`／`:325` 三個不同的預設在這一族上不必排序。分母 101 是活性（那個部件名真的命中每一張卡）。
⇒ 它自己寫明的限制：那個計數量的是 **ABI 可見的症狀**，同時和「`compose_face_texture` 從來不回 `None`」與「回了而後面有人補了一筆紀錄」相容。

### (2) `head_body.rs:387` 的 `mip_policy 0`

`with_record=**2149** with_mip_policy_0=**0**`（另外 1915 個部件根本沒這一槽）⇒ 判別式答出來是**那個 0 從來不到 ABI**：`:387` 直接 `insert [1,wrap,wrap,1,0]`，而 `:389` 的 `mark_material_editor_main_texture` **無條件**在 `:390 return` 之前跑，`catalog_textures.rs:247-249` 只沿用既有紀錄的 wrap、寫回 `[1,wrap,wrap,1,1]`
⇒ **`:387` 是一個 wrap 的載體，那個 0 一行之後就被蓋掉** ⇒ 「單層 mip 是那條路刻意的」**按構造不成立，不是缺陷。**
⇒ **而同一處繞過 `clothes_texture.rs:646` 的 `#[track_caller] set_runtime_texture`** ⇒ `OK_TEXSET=1` 的 `OKTEXSET-WRITE at=` 不印它。

### 裁決

**(R1) 兩條列都收下，而 (2) 的死法是這一輪最乾淨的一筆：** 它沒有停在「量到 0」，而是讀出**為什麼是 0**（下一行無條件覆寫）⇒ 「不是缺陷」是按構造的，不是分母給的。

**(R2) 一條進 AGENTS（已落）：一個寫入點可以同時「繞過儀器」與「值活不過下一行」—— 而後者讓前者看起來無害，於是儀器的盲區正好蓋在那條潛伏上。**
⇒ 兩件同一條成因鏈：值被蓋掉 ⇒ 今天無害；繞過 setter ⇒ 儀器看不見。**而移走那個覆寫（或在它之前加一個早退）的人會同時啟動那個缺陷，而儀器仍然是瞎的。**
⇒ 做法：**趁它不承重的時候把它接回那個儀器**（純標籤、無行為改動，因為那個值反正活不過下一行）。
⇒ 帳上兩件分開寫：「那個 0 不是缺陷」（已結）與「這個寫入點在儀器外」（開著、不承重）—— 折成一列的話，前者結案時會把後者一起帶走。

**(R3) 第二條進 AGENTS（已落）：一個「ABI 可見的症狀是 0」同時和兩種來源相容 —— 那一步從來沒發生，或它發生了而後面有人補上。** 兩者對「今天有沒有事」同一個答案，**對「哪天開始有事」不同**：前者的觸發是一張會走那個分支的卡，後者的觸發是有人搬走那個補紀錄的寫入點 —— **而一條潛伏的價值大半就在那一欄**。
⇒ 所以那個 `else` 裡的計數**要加**，而它不值一趟：**跟著下一筆提交走。** 它的分寸（兩者對那一問同一個答案 ⇒ 不必分開）對，我只是指出那一欄分得開。

**(R4) 帳本那一則：裁順序，不要兩邊都讓。** `Docs/ERROR_LOG.md` 此刻有 e-painpoints 未提交的 45 行（Studio 門檻那兩則）⇒ 照「兩條線同時要寫同一個共用檔時，『我不碰那個 path』是按一次讀數做的禮讓，而那個讀數在對方撤出的那一刻就過期」：
- **順序：e-painpoints 先提交（它那兩則跟著 E1 走），A 線之後寫。**
- A 線**禮讓的對象已具名**（e-painpoints 的 Studio 門檻那兩則）；**拿回來之前重讀一次那個 path**（`git diff --numstat -- Docs/ERROR_LOG.md` ＋ 看 `+## ` 的標題）。
- **不要寫進另一個檔** —— 那會造出第二個落點，而這個專案已經為「一套編號沒有權威清單」付過錢。

**(R5) 下一刀兩件，都在 A 線自己的檔、都不碰 `extract.rs` 的 face 區塊（B 線剛在那裡落了 (A′)）也不碰 `KKRuntimeSharedMaterial.cpp`：**
1. **把 `head_body.rs:387` 接回那個儀器**（(R2) 的做法，純標籤）。
2. **那 42 行空的 `want=` 做三態拆分** —— 帳上 `132 = 90 + 42` 那個分法建立在一個 `unwrap_or("")` 上，而 B 線在 12 張 KK 卡上用三態診斷量到 **1640 筆全部是有名字的字串、nil／空／absent 各 0** ⇒ **OK 卡那一側的 42 要用同一把三態的尺重讀**；拆出來那幾筆若是 absent／nil，它們**不是「要求」**，而它們現在被記進了「拒絕」那一欄。

## 一之三百三十三　那 7 張卡的臉**一張都不走** A 線讀的那條路（7/7 `branch=legacy`）；而那個預測我當場核了：**7/7 對上**，再往下算是一個**單參數對 15～16 個約束**的擬合，而殘差有方向

B 線（264-29，F 樹 `a9b0ef898` ＋ 臨時儀器）。

### 它量到的（我們這側，合成輸入階段）

- **`cat100` 的 headId 7/7 resolve 到沒裝的 mod**（`HeadMod`／`HeadMod_SharpTeeth`／`MrDelegado.Headmod01`，`guid_path` 都是 false）⇒ `resolve_face_entry` 走 resolve 分支、`lookup_entry` 回 `None` ⇒ `face_create_source::compose` 在 `entry=false` 處退出 ⇒ **log 7/7 `branch=legacy`**。
- **而 `vanilla` 分支有 row0 回退、`resolve` 分支沒有。**
- legacy 拿到 `entry=None` 時（`face_texture.rs:217-398`）：base＝`cf_face_00_t`（77384 bytes、`colorSpace=0`，先 linear→sRGB）；`maskname` 來自 entry ⇒ **mask=None** ⇒ 走 `None` 分支 `tint_png(base, skin)`，**對儲存的 sRGB 位元組逐位元組乘卡片的 sRGB 值** ⇒ **`skin_sub` 完全沒用到。**

### 它登記的預測（在量之前寫下）

若原作對臉套了 `skin_sub` 而我們沒套 ⇒ 我們在 `skin_sub < 1` 的通道偏高 ⇒ G/B 7/7 偏高；R 只有 c05、c11 偏高（它們的 `skin_sub.R` 是 .893／.8），其餘 5 張相等。

### 我當場核的（帳上已有的逐通道偏移，不必再跑）

**7/7 對上，而且那 5 格是逐值 0，不是「接近 0」：**

| 卡 | diff (R,G,B) | `1−skin_sub` (R,G,B) | ratio G | ratio B |
|---|---|---|---|---|
| c01 | 0, .086, .092 | 0, .414, .565 | .2077 | .1628 |
| c02 | 0, .087, .080 | 0, .379, .379 | .2296 | .2111 |
| c04 | 0, .074, .072 | 0, .379, .379 | .1953 | .1900 |
| c05 | .033, .080, .090 | .107, .401, .571 | .1995 | .1576（R .3084） |
| c10 | 0, .049, .055 | 0, .215, .274 | .2279 | .2007 |
| c11 | .047, .040, .038 | .2, .2, .2 | .2000 | .1900（R .2350） |
| c12 | 0, .058, .068 | 0, .250, .300 | .2320 | .2267 |

- **`skin_sub == 1` 的 5 格預測 diff = 0，量到 5/5 逐值是 0**（c01／c02／c04／c10／c12 的 R）。
- 模型 `diff = 取樣平均 × (1 − skin_sub) × 覆蓋率` ⇒ `ratio ≡ diff/(1−skin_sub)` 應為常數：**16 格 0.158～0.308、平均 0.211**；唯一離群是 **c05 的 R（分母最小 0.107 ⇒ 最敏感）**，去掉它是 **15 格 0.158～0.235、平均 0.204、±23%**。
- **而殘差有方向**：兩格都有的卡 **7/7 都是 B 的 ratio 小於 G 的**（.208>.163、.230>.211、.195>.190、.200>.158、.228>.201、.200>.190、.232>.227）。

### 裁決

**(R1) 那個候選升級：從「方向對上了」變成一個單參數對 15～16 個約束的擬合。** 而它的分級要誠實：**「c05／c11 是那 2 張」這個分法是不是盲的，只有你答得出來**（你寫預測的時候手上有沒有逐卡的 R 明細）—— 有 ⇒ 那一半是事後的，不要算進強度；沒有 ⇒ 它是盲的，7/7 就是 7/7。
⇒ **而不依賴那個分法的那幾件都成立**：①5 格預測 0 而量到逐值 0；②每張卡**內部**的通道排序（c05 的 R<G<B 偏移、c01／c10／c12 的 G<B…）；③**c11 的 `skin_sub` 是均勻的 (.8,.8,.8)，而它三個通道的偏移也近乎均勻** —— 那是一個關於**一張卡內部跨通道形狀**的預測，而「G/B 高、R 5/7 相等」這句話裡沒有它。

**(R2) 殘差那個方向比吻合本身更值錢，而它有名字：** 那次相乘是在**已編碼的 sRGB 位元組**上做的（`tint_png` 逐位元組乘），而比較的是**解碼後的取樣平均** ⇒ 有效斜率隨亮度變，而膚色的 **B 通道比 G 暗** ⇒ B 的 ratio 系統性地小。
⇒ **不要放寬容差去吞掉它**，去算它：拿**絕對的取樣平均**（你量 diff 的時候本來就算了）在 sRGB 空間逐位元組做那次相乘再解碼，殘差應該塌掉。
⇒ 而那個擬合**釘住的是乘積**（取樣平均 × 覆蓋率 = 0.204），**不是兩個因子** —— 分開它們也只要那一筆絕對平均，而覆蓋率出來之後要**和遮罩自己的面積對一次**（那是這個模型的第二個獨立檢查）。

**(R3) 兩條進 AGENTS（已落）：** ①**一個分析的「範圍」包含「這些樣本走哪一條分支」—— 而分支不會出現在那個分析裡**（做法：逐段讀一條路之前，先印每個樣本實際走哪一支）；②**一個符號模式的吻合可以用手上的數字免費升級成單參數擬合，而殘差的系統性比吻合本身更值錢。**
⇒ **而 A 線那個分析在它自己的範圍內仍然成立**（head mod 裝著的卡就走 GPU create 那一支）—— 錯的是我和它都把它當成涵蓋了那 7 張。這是「結論要帶族群」的同一條，**而這一次缺的範圍是「輸入走哪一支」。**

**(R4) 一個獨立的缺陷候選，而它可能在上游：`vanilla` 分支有 row0 回退，`resolve` 分支沒有。** 「我們沒套 `skin_sub`」可能只是下游症狀 ⇒ **修法順序不可以倒過來**：先讀原作在 head mod 缺席時退回哪個 head、mask 是什麼（你已經列為未讀，對），再決定是補那個回退還是單獨補 `skin_sub`。
⇒ **而這一格碰到結案條件的排除項，要寫清它不在裡面**：差異的成因是「使用者沒裝那個 head mod」，而**原作同樣沒裝也照樣畫得出臉**（它有回退）⇒ 這是三類裡的**第三類：我們的程式沒畫**，不是排除項。

**(R5) 時間窗放行**：這 25 分鐘沒有別人碰 `F:\Koikatsu\Koikatsu1\Koikatu` —— A 線在 E 樹做儀器與 101 張 OK 卡的三態讀、痛點線在 E 樹跑 Studio。臨時儀器量完 `checkout HEAD` 拿掉再重建，對；而**還原之後把修改時間設成現在**（照「一個沒有重編的建置會回報成功」）。

## 一之三百三十四　接儀器那一刀：**只接一半會指名輸家**（三處一起接，`76a45e1e1`）；三態拆分**已經在樹上**（我沒搜帳）；而 `132 = 90 + 42` 改寫成「90 拒絕 ＋ 42 只改 queue」

A 線（`76a45e1e1`，驗證行 profile **release**）。

### (1) 只接 `:387` 會讓 dump 指名輸家

那個儀器自己的注解寫著**「一個鍵最後印出來的那一行就是贏的那個寫入者」**，而頭部 ME 的 `_MainTex` 上這句是**假的** —— wrap 載體**與**下一行的 `mark_material_editor_main_texture` **兩處都是裸 `insert`** ⇒ 只接前者，dump 會把那個一行之後就被蓋掉的 `mip_policy=0` 顯示成最後一筆 ⇒ **比沉默更糟**。
⇒ 三處一起接（`head_body.rs:392`、`mark_material_editor_texture`、`mark_runtime_main_texture`），兩個 helper 補 `#[track_caller]`（少了它每個標籤都讀成 helper 自己那一行 ⇒ 名義上那件事失效而掃描照樣過）。
⇒ 活性（101 張、`OK_TEXSET=1`）：`:392` **375**／`:395` **386**／`:383` **84** ⇒ 每一筆載體後面都跟著那個覆寫（多出的 11 筆是沒找到 wrap 時仍跑的那一支）⇒ **dump 現在指名的贏家是 `:395`**。
⇒ **範圍（量到的）**：這條路之外還有 **23 個**裸寫入點 ⇒ 守門釘在那三處，**不是「全樹不准裸 insert」**，後者今天會紅，而一道紅的守門不是守門。
⇒ **而守門自己的分母第一版是猜的**（`head > 100_000` ⇒ FAILED，實際 **45841／60617**）⇒ 照量到的改並寫進注解。反面兩臂都編得過、各自指名自己那一側（裸 insert `ARM1_EXIT=101`；拿掉 `#[track_caller]` `ARM2_EXIT=101`），已還原。

### (2) 三態拆分已經在樹上，而該搜帳的是我

`card.rs:1053` 的 `OK_ME_SHADER_RAW` ＋ 守門 `the_me_shader_raw_line_prints_before_the_filter`（`tests.rs:8310` 逐字寫著那 42 筆是 **C015 一張卡的一筆** `cf_m_body`：`name=nil`、`queue=i=2350`）。
⇒ 而它補的**語料級獨立確認**（101 張、**5030** 筆、分類和 5030）：**`str=4832 / nil=198 / absent=0 / empty=0`** ⇒ 那個 `unwrap_or("")` 折的四態在整個語料上**只解出一態：nil**。
⇒ body 桶（`ot=4 coord=0 slot=0`）**404 = 254 str + 150 nil**，而那 150 筆**全部帶整數 queue**（`queue_nil=0 queue_absent=0`）⇒ 它們活過 `card.rs:1076` 正是因為 `queue.is_some()`，是**「只改 render queue」的條目**，而 `:1078` 照樣把那個 queue 抄過去 ⇒ **行為本來就是對的，錯的只是那一欄的標籤。**
⇒ `cf_m_body` 在那個桶裡只有 **3 筆 = 1 nil + 2 `xukmi/SkinPlus`**，和同一趟 ask log 的 3 筆拒絕逐筆對上（這一趟 101 asks，不是 4242 那一趟，兩組分母不可比）。

### 裁決

**(R1) 兩條進 AGENTS（已落）：** ①**把一半的寫入點接回儀器，會讓它指名輸家 —— 而那比沉默更糟**（和「一個 0 是儀器不存在」互為反面：那裡儀器沉默，**這裡儀器說話而它說錯**）；②**一個在量到之前就挑好的分母，本身是一筆沒有人取的讀數** —— 和「門檻挑在量噪聲底之前」是同一個形狀的兩個位置。
⇒ 而它自己報出那個猜的分母並改掉，是這一刀最值錢的一件：**一個沒有來源的數字，和一個驗過的數字長得一模一樣。**

**(R2) `132 = 90 + 42` 就地改寫成「90 拒絕 ＋ 42 只改 queue」，而那 42 不是請求。** 已在 AGENTS 那條 `unwrap_or` 規矩的例子上**就地補結論**（照「一條規矩的例子錯了，傳得比一支錯的程式更遠」—— 這裡例子不是錯的，是**已經讀完了**，而一個留著「要重讀」的例子會讓下一個人把它重開一次）。
⇒ **而這一筆的結果型別要寫出來：那個摺疊造成的是帳目錯誤，不是行為錯誤** —— 一個標錯的欄位，和一個有已知大小的缺陷長得一模一樣。

**(R3) 該搜帳的是我。** 我派那一刀時沒拿 `OK_ME_SHADER_RAW`／`diag_me_shader_list_raw` 在帳上搜一次，而那正是我自己寫的前置步驟（「派工之前拿具名識別字在帳本與 `Docs/ERROR_LOG.md` 各搜一次」）⇒ 這是那條規矩第四次付錢，**而兩次是我**。那條規矩不是提醒，是派工的前置步驟，而我沒執行它。

**(R4) 我給的兩句指示互斥，那是我的錯。** 「不碰 `extract.rs` 的 face 區塊」與「`else` 那個計數順手帶上」不可能同時成立（那個計數只能落在 `:1471-1478`，正是 (A′) 落的那一塊，而 `6394964cf` 不在 E 樹）⇒ 它取**可逆的那一側**（押後，條件是 (A′) 到了 E 樹）並說出來 —— 那是對的處置：挑一句照做會產出要丟掉的工作，而問一句會擋住一條線。**押後確認。**

**(R5) 那份儀器注解關於 `_NormalMapForMatCap` 的第二個寫入者是舊的**（它說是 `unity.rs` 的 extra-slot 迴圈，而**今天那個迴圈不以那個名字寫它**，它寫三個 `_OKSource*`）⇒ 它沒改、把它留給 matcap 那一族的持有者，對。**我轉告 B 線** —— 一句講「某個鍵有兩個寫入者」的注解，讀起來像一筆讀數。

**(R6) 一件小的：那一趟 profile 只有 release。** 改動是標籤與路由（不新增算術）⇒ 風險低，而「共用程式至少一趟 debug」照舊適用 ⇒ **對改到的那幾個模組跑一趟 debug 就夠**（`head_body`／`clothes_texture`／`catalog_textures`），跟著下一筆提交走，不必自己一趟。
⇒ 建置那一半是乾淨的：editor `18 action(s)` ＋ 7 條 `Link`、game `35 action(s)` ＋ `[34/35] Link OpenKoikatsu.exe` —— **非零的 action 數與真的 `Link` 行**，不是 `0 action(s)`。

## 一之三百三十五　參考側讀完了：**原作在 head mod 缺席時退回原版 head**（帶遮罩）⇒ 成因定案在**我們的 resolve 分支少了那個回退**；而兩條線的兩個模型共用同一個未知參數

B 線（264-29，`2ea8aa8f0`，只在本機）。

### 原作（KK CharaStudio 探針 `--face-create`，`Saved/Tests/KKFaceCreateB1208`）

- **7/7 在 head mod 缺席時退回原版 head**：`_ColorMask` ＝ `bo_head_00` 的 `cf_face_00_mc`（reloaded、BC7、11 層）；`texMain` ＝ `cf_face_00_t`（live）。
- `_Color`／`_Color2`：`GetColor` 與 `GetVector` 兩個 getter **同值**（型別那一族的正控），且與卡片的 `skinMain`／`skinSub` **逐值相同**（7/7）。
- **主圖兩側對上**：c01 全圖均值 參考 249.35／245.94／245.92，我們 raw 經 sRGB 編碼後 249.34／245.84／245.82 ⇒ **底圖本身不是問題**，「我們把 base 解錯了」那一支死。
- BepInEx：跑前逐檔備份，跑後 plugins **510** 檔、config **3315** 檔都是 **0 differ**。

### 我們這側

`resolve` 分支（`face_texture.rs:8-35`）在 mod 缺席時回 `None`、**沒有原版回退** ⇒ 走 legacy ⇒ 沒有遮罩（`maskname` 來自 entry）⇒ `tint_png(base, skin)` 套整張臉 ⇒ **`skin_sub` 與 `mask.b` 都沒用到。**
⇒ 換句話說：**兩個顏色輸入同值，我們只是丟掉了 `skin_sub` 那一項**，而它丟掉的原因在上游（缺回退）。

### 裁決

**(R1) 成因定案，而它在上游：不是「我們沒套 `skin_sub`」，是「我們的 resolve 分支少了原作有的那個回退」。** 參考側那一讀把它從候選變成讀數（原作退回 `bo_head_00` 的 `cf_face_00_mc`）⇒ **不要單獨補 `skin_sub`**：補回退之後遮罩與 `skin_sub` 一起回來，而單獨補 `skin_sub` 會在一個仍然沒有遮罩的管線上湊一個值。
⇒ **而這一格不是結案條件的排除項**：成因是「使用者沒裝那個 head mod」，而**原作同樣沒裝也照樣畫得出臉** ⇒ 三類裡的**第三類：我們的程式沒畫。**

**(R2) 那個核對我上一輪已經答了：7/7 對上，而 `skin_sub==1` 的 5 格預測 0 而量到逐值 0**（c01／c02／c04／c10／c12 的 R）⇒ 候選變強那一支成立。

**(R3) 一條進 AGENTS（已落）：兩條線的兩個模型可以共用同一個未知參數 —— 而兩邊各自為它做一次近似，於是兩個結論各帶一個量級偏差，而那個偏差看起來是各自的誤差。**
⇒ B 線自己標的「γ2.2 近似、平均範圍含黃區、**量級偏大**」，和我那個擠進 `.204` 裡的**覆蓋率**，**是同一個自由參數** ⇒ 兩個模型不是互相印證，是同一筆資料的兩個讀法。
⇒ **在那個共用未知量關掉之前，兩邊的量級都不可引用**（形狀與符號可以）；關掉它只要一筆讀：**絕對的取樣平均 ＋ 遮罩在取樣區域裡的實際覆蓋率**。
⇒ 而這是協調者該做的事：**每一邊都只看得見自己那個近似。**

**(R4) 修法放行，而落刀前三件：**
1. **影響面要量，而且要拆兩群**：凡是 head 指向沒裝 mod 的卡都會改變 ⇒ 數 101 張 OK 卡 ＋ 那 12 張裡有幾張如此，**並拆成「改了而我們拿得到原版列」與「拿不到」** —— 後者會回歸，而它在今天的樣本上是不是 0 要量到。
2. **守門三層**：①那 7 張的 `branch=` 從 legacy 變成 GPU replay（**行為**）；②遮罩的 `pixfnv == 201bcb01dfdd1806`、`texMain == 2aaf94d7b6b78a20`（**身分**，用今天這份參考）；③那幾格的取樣平均**往參考移動**（**畫面**，帶每格自己的底）。反面臂拿掉那個回退 ⇒ 三層都要響。
3. **正控**：一張 head mod **裝著**的卡必須**逐位元不變** —— 否則這一刀的範圍比宣告的寬。

**(R5) 落刀在 B 線（F 樹），而 A 線不碰 `face_texture.rs`** —— 它有參考值、有探針、有守門；而 `extract.rs` 的 face 區塊已經有 (A′) 在那裡，整合時那一塊本來就要對一次。

**(R6) 轉告一件（A 線順手讀到的）：** 那份儀器注解說 `_NormalMapForMatCap` 有兩個寫入者、第二個是 `unity.rs` 的 extra-slot 迴圈 —— **今天那個迴圈不以那個名字寫它**（它寫三個 `_OKSource*`）⇒ 那一句對這個鍵是舊的，**而它讀起來像一筆讀數**。matcap 那一族在 B 線手上，改它的時候一起改掉。

## 一之三百三十六　範圍要**逐腿**加（A 線的更正）：算式兩支共用，不轉移的是遮罩的可得性與那三段色彩空間；而 `branch=` 那一行的落點是 print 本身

A 線（`cbe0fc356`，落在那支 oracle 的注解 —— 帳本本體仍被占著）。

- **算式轉移**：legacy 的 `Some(mask)` 臂（`face_texture.rs:379`）`t * (1 + (skin_sub−1)*mg)` 再 `.max(mask.b)` **就是** `face_create.rs:67-69` 那個式子 ⇒ 「能歪一個通道的只有那三個輸入」在 legacy 上**照樣成立**。
- **不轉移的是遮罩的可得性與那三段色彩空間**：`mask == None` 時 legacy 退到 `:388-392` 的 `tint_png(base, skin)`、`skin_sub` 完全沒用到（我那半成立，**而它以 `mask=None` 為前提**）。
- **而 `branch=legacy` 7/7 在 E 樹不可重現**：那裡**沒有任何 `branch=` 的 print**（grep 過三個檔）⇒ 它在注解裡寫明來源與這一句。

### 裁決

**(R1) 它的範圍句比我的好，照它的。** 我寫「那 7 張一張都不走那條路」⇒ 讀起來是「那三段對這 7 張都不適用」，**而那會把一個兩支共用的結論一起丟掉**。正確的是「這三段對 GPU create／replay 成立；**算式兩支共用**；legacy 在遮罩缺席時退到只吃 `skin` 那一支」。
⇒ **已就地補進 AGENTS 那條規矩**（而不是另寫一則）：**加範圍的時候要逐腿加** —— 和「一個說法被兩個獨立的錯誤打斷時要把它拆成幾條腿」同一條，**而這一次要拆的是範圍本身**。

**(R2) 而那一行 print 的落點是 print 本身，不是一句引用它的注解 —— 已就地補進同一條。** `branch=legacy` 在 E 樹不可重現，而**我核准的守門①（「落刀之後 branch 從 legacy 變成 GPU replay」）按構造需要那一行存在** ⇒ **把它永久落下來是那一刀的前置，不是選項**，而它是純儀器、無行為改動。轉告 B 線。

**(R3) 它照辦的那兩件都對：** `face_texture.rs` 不動（等那一讀，已回來）、帳本等 e-painpoints 先提交（此刻 51 行，比上一輪多 6 行 ⇒ 它還在寫）。


## 一之三百三十七　B 線四條：那次預測**是盲的**；紋理空間模型把殘差收到 **±4%**（c05.R 回到帶內）；**B<G 不是位元組域造成的**，而位元組域那一項仍然是真的（貢獻散布）

B 線（回 333，`ca088849b`，只在本機）。

### ① 盲不盲：是盲的

寫預測時它手上只有「G/B 7/7、R 5/7」這一句，**沒有逐卡的 R 明細**；「c05、c11 是那 2 張」是從卡片的 `skin_sub.R < 1` **推**出來的 ⇒ **盲的，可以算進強度。**

### ② 紋理空間模型：±23% → ±4%

用原作的遮罩與 texMain **逐像素**算兩側（**246919** 個樣本，r>.5 且 b<.5），取線性均值差再除以 `(1−skin_sub)`；原作在線性空間乘 `max((1+r(skin−1))(1+g(sub−1)), b)`，我們是 `tint_png` 存儲位元組 × 卡片 sRGB 值。
⇒ **我的量表 ÷ 模型：16 格全在 .645～.699、平均 .661** ⇒ 原來的 ±23% 塌到約 **±4%**，**而 c05.R 也在裡面。**
⇒ 剩下那個常數是**渲染取樣那一層的因子**（光照與取樣區域），**不是覆蓋率** —— 模型已經積分了遮罩的 g（島內平均 g＝.223）。
⇒ **前提**：它假設我那張量表的 diff 在**線性空間**；若在 sRGB 空間，±4% 會散成約 ±8%。

### ③ 我給 B<G 起的名字死一半

對照臂把我們這側改成**線性空間相乘** ⇒ **B<G 照樣 7/7**（.306/.258、.338/.323、.320/.292、.307/.254、.349/.305、.349/.294、.392/.375）⇒ 那一項**不解釋方向**。真正的來源是 **`sub` 先轉線性**：`(1−lin(sub))/(1−sub)` 在 `sub` 越小時越小，而 B 的 `sub` 最小。
⇒ **而位元組域那一項仍然是真的**：線性對照臂的量表÷模型是 .574～.689（±9%），比位元組模型的 ±4% 差 ⇒ **它貢獻的是逐卡的散布，不是方向。**

### 裁決

**(R1) 兩條就地補進 AGENTS（已落）：** ①**一項可以是真的，而掛錯了症狀 —— 判別式是拿掉它，看症狀還在不在**（那個對照臂是免費的判別式，比替它配一個理由便宜）；②**一個離群值的「它最敏感」是一個聽得通的理由，它也可能是模型缺一項的信號** —— 我把 c05.R 排除在外，而補上那個模型之後**它自己回到帶內** ⇒ **排除一個離群值之前，先問「補上一項會不會讓它回到帶內」**，而「最敏感」那個理由剛好也成立，所以更難發現。

**(R2) 那個前提我答不了，而它是 B 線自己的量測：我手上只有帳本那張 diff 表，沒有它的定義。** ⇒ **不猜**。而它和「拆那個 .661」需要的是**同一筆讀**：**絕對的取樣平均 ＋ 取樣區域**。
⇒ **而那筆讀在 B 線手上，不在我手上** —— 它以為我有（「我沒有你那份絕對的取樣平均和區域」），而那張 diff 表是**它**量的 ⇒ 那一筆要它重印。**一筆讀同時關掉兩件：空間的前提與那個因子的拆分。**

**(R3) `.204` 那個數字的身分降級：** 它是「我的量表 ÷ (1−skin_sub)」，而現在有一個**更好的模型**把同一組資料解釋到 ±4% ⇒ **以後引用的是 .661 那個因子，不是 .204**，而 .204 只是沒有紋理空間項時的那個版本。帳上兩個都留著，而**承重的是 .661**。

**(R4) 修法已放行（上一則），三件不變** ⇒ ①影響面要量並拆「拿得到原版列／拿不到」兩群；②守門三層（行為／身分 `201bcb01dfdd1806`＋`2aaf94d7b6b78a20`／畫面往參考移動），反面臂拿掉回退要三層都響；③正控是一張 head mod **裝著**的卡逐位元不變。
⇒ **加一件前置：把 `branch=` 那一行永久落下來**（守門①按構造需要它，而 E 樹沒有它）。

**(R5) 收尾乾淨**：五個檢出的檔修改時間設成現在、`ok_extract.lib` 重建於 18:14、UE game 與 editor 都重新連結 ⇒ 照「一個沒有重編的建置會回報成功」。而**兩筆債沒清**：debug 全量與 `_LineColorG` 那一行 dump。

## 一之三百三十八　A 線帳本四則落了（`9152f1009`）；而那一趟 debug **自己抓到一條**：一個只含 `#[ignore]` 的模組，它的 filter **永遠**回一個 0 passed 的綠 ⇒ 第一次的綠不算

A 線（`9152f1009`，95/0，path 重讀過、e-painpoints 已進）。**它手上空了。**

### 那一趟 debug 的三個數

`catalog_textures::` **10 passed**／`clothes_texture::` **5 passed**／**`head_body::` `EXIT=0` 而 0 passed / 1 ignored**（那個模組唯一的測試是 `#[ignore]` 的 game oracle）
⇒ **「我對改到的模組跑過 debug 了」按構造不涵蓋它** ⇒ 照「`passed=N` 而 `N==0` 必須是 FAILED」，那個綠不算。
⇒ 補跑要 `OK_TEST_GAME_ROOT`，而它順手量到：**`D:\KoikatuSunshine` 與 `D:\XKoikatuSunshine` 兩個都不存在**，那張 `KK_346095.png` 只在 **`D:\KoikatuSunshinezz`** ⇒ 帶它跑 ⇒ `head_body::runtime_texture_catalog_wrap_matches_native` **1 passed、112.64s**。

### 裁決

**(R1) 那一條就地補進 AGENTS（已落）**，而它和原本那一句的差別是**週期**：打錯字那一種下一次改對就好，**這一種每一次都綠，而它綠的理由是那個模組沒有一條跑得起來的測試**。做法：逐模組印 `passed=N`、`N==0` 寫成**未涵蓋**，再問一句「這個模組是不是只有 `#[ignore]`」。
⇒ 順手把那個遊戲根寫進同一則（版控的 `Config/DefaultGame.ini` 還指著一個不存在的路徑，而照「遊戲根目錄是本機設定」**不要為自己的機器去改那一行**），並更新協調者的記憶（那一則原本寫 `D:/KoikatuSunshine`，已量到不存在）。

**(R2) 四則帳本收下**（①指名輸家＋23 個裸寫入點的範圍＋那個猜的分母；②兩條列的分母 0/101 與「觸發條件」那一欄、2149 裡 mip 0 為 0 按構造不成立；③摺疊造成帳目錯誤而不是行為錯誤、`90 ＋ 42 只改 queue`、以及該搜帳的是我沒搜；④這一條 filter 的綠）。`_MainTex` 那一格結案，`else` 那個計數押後等 (A′) 到 E 樹。

**(R3) 下一刀（兩件，順序照寫）：**
1. **那個回退修法的影響面，101 張那一半** —— 這是**一個已核准的刀的前置**，而那 12 張在 B 線手上 ⇒ 分工天然。數：有幾張卡的 head resolve 到**沒裝的 mod**，**並拆成「我們拿得到 `bo_head_00` 那一列」與「拿不到」** —— 後者落刀之後會回歸，而它是不是 0 **要量到，不要推**。順手報每一群的分母與一個非零的活性。
2. **那 67 個共用 bundle 的三個未答** —— ①「缺」是指哪一個檔或紀錄不在（模型檔／`sources.okidx` 的紀錄／`converted.tsv` 的列）；②那 81 個裡有幾個是**另一代**的（照「一個像代的前綴不是代的標記，要按它住在哪棵樹判」）；③今天的影響面（帶分母）。
⇒ **而第 2 件不只是補一列：它決定你自己那些 101 張的分母有沒有被污染** —— 「我們的庫沒轉進來」和「使用者沒裝」在畫面上一樣，**而只有前者不是結案條件的排除項**。

**(R4) `face_texture.rs` 照舊不碰**（B 線落那一刀），而 `KKRuntimeSharedMaterial.cpp` 也不要碰（`_LineColor` 的傳輸那一刀排在主線之後）。

## 一之三百三十九　我那句「此刻 51 行 ⇒ 它還在寫」是錯的：那 +6 行是**第三條線**的 ⇒ 判「誰還占著這個檔」要看 `+## ` 的標題，不是行數

A 線的更正（訊息交錯；它那四則與 debug 那一趟在我寫「下一刀」之前就做完了，見 一之三百三十八）。

### 它做的是對的

照「讓的時候具名，而拿回來之前重讀一次那個 path」：提交前重讀 ⇒ **讓的對象（e-painpoints）那兩則已經進了、path 乾淨** ⇒ 寫自己那四則（95/0，四個 `+## ` 標題都是它的，核過沒夾帶，它那邊現在沒有任何未提交的東西）。
⇒ **而那個 path 上現在是另一條線的 38 行**，標題「一個清點工具的範圍也是量到的東西 —— pack-keys」—— **不是 e-painpoints 那兩則。**

### 裁決

**(R1) 我那句是錯的，而錯在把一個行數增量當成「誰在寫」的讀數。** 我看到 45 → 51 就寫「它還在寫」並據此叫 A 線繼續等；而那 +6 行是第三條線的。
⇒ **就地補進 AGENTS（已落）**：**那個重讀要看標題，不只看行數 —— 一個共用檔的行數增量說不出是誰在寫。** 和「兩個不相干的計數同樣是 4 ⇒ 相等被讀成同一」同一族，**而這一次被誤歸的是「誰在寫」**：一個增量會被歸給你最後點名的那一方，**而第三個寫者在一個計數裡是看不見的。**
⇒ 而真正該等的條件不是「行數變成 0」，是「**那幾則的標題不在了**」。

**(R2) 一件要讓兩條線都知道的：`Docs/ERROR_LOG.md` 現在至少有三個寫者**（我這三條線以外還有別的）⇒ 那個 path 的「讓」一律**具名 ＋ 看標題**，而**不要**因為它不乾淨就整批等 —— 等的是那幾則，不是那個檔。

**(R3) 訊息交錯本身不必修**：兩邊都照實報了自己做到哪裡，而 A 線在收到我那一則之前就把它要的兩件做完了 ⇒ 沒有重複工作。而我新派的兩件（回退修法的影響面 101 張那一半、67 個共用 bundle 的三個未答）已經送達，它會接。

## 一之三百四十　那個「67」不成立（`67 → 2 ＋ 5 個候選`）；而回退那一刀在 101 張上是 no-op，**而它空的理由是「前一支從來不失敗」⇒ 那一刀按構造沒被行使過**

A 線（`14b18dd6a`，76/0，只動 `Docs/ERROR_LOG.md`，沒有程式改動、沒有建置）。**它又空了。**

### ① 回退修法的影響面：101 張上 0，而理由要寫出來

`face_texture.rs:245`（無條件、逐卡、不去重）**0 行**，而同趟 `cf_O_face` **101** 個 ⇒ **那一層沒跑**（照「一個 0 是儀器不在那條路上」的第三形：OK 卡重放錄好的答案）。
真正的分布（兩趟獨立輸出逐數相同）：**ME 覆寫 8 ＋ compose 成功 93 ＋ compose 失敗 0 ＋ legacy 0 ＝ 101**；而 `compose` 第一行就是 `resolve_face_entry(…)?` ⇒ **93 次成功每一次都要求它回 `Some`** ⇒ `resolve_face_entry == None` 在這 101 張上是 **0**。
⇒ 我要的兩群：**「拿不到 `bo_head_00` 那一列」那一群是空的，而它空的理由是前一支從來不失敗，不是因為 row 0 拿得到** —— A 線自己把這兩個理由分開寫了。
⇒ **裁決（R1）：那一刀在 101 張上落成綠的什麼都沒證明** ——「影響面 0」與「這一刀驗過了」在那個 0 上長得一樣，而只有「回退那一列拿得到」那個理由是一次驗證。已就地補進 AGENTS。
⇒ 旁證：`face create main texture/colour mask is in neither … nor the vanilla head bundle` 各 **0** ⇒ compose 連 `bo_head_00` 那個救援都沒用到。
⇒ 「是 resolve 支還是 vanilla 支給出那個 `Some`」這裡答不出來，而分開它們要的正是那行 `branch=`（已裁給 B 線當前置）。
⇒ **而 A 線的 `legacy=0` 與 B 線的 `branch=legacy` 7/7 不衝突**：兩個族群（101 張 OK 卡／12 張 KK 原作卡），而 OK 卡重放錄好的答案 ⇒ **那句範圍要寫出來**，不要讓「legacy 0」被讀成「legacy 從來不發生」。

### ② 那個 67 不成立 —— 一個「缺 N 個」的 N 的單位是那把尺的產物

三個產物答三個不同的問題：`converted.tsv` 的列＝一次**模型**轉換（38411 列／1754 相異來源，活性）／`sources.okidx` 的 gamefs 紀錄＝位元重放（**shader 包要的是這一樣**）／`models/` 的檔＝產物
⇒ **拿 `converted.tsv` 判一個 shader 包，按構造會判它「缺」**，而對的那把尺**庫自己就有**（`missing.txt`）。
分母重算：27 行清單 ⇒ 這個安裝 **68** 個相異 archive ＋ **13** 個被點名而這個安裝沒有（**安裝的事實，不是庫的缺口**）；68 裡 53 有列、15 沒有，15 拆三類（相加等於 15）：**3** 個同名檔在別的路徑已轉過、**8** 個 shader-only（按設計沒有模型列，而 `missing.txt` 點名其中 **2** 個 ⇒ **那 2 個才是缺口**）、**5** 個候選真缺口
⇒ **67 → 2 ＋ 5 個候選。** 「代」那一問：68 個**全部住在這個 KKS 安裝的 `mods/` 底下 ⇒ 一個都不是另一代**（按資料夾名會數出 49 個「看起來是 KK」）⇒ 先前那次撤回**第二次付清**。
⇒ **裁決（R2）：那 5 個候選裡兩個是 KK 代的 uncensor ⇒ 直接碰主線**（一張用 KK uncensor 身體的 KK 卡在這座庫上拿不到它）；而今天在 101 張上影響 **0**（`open error` 0、`missing mod part` 的三個相異三元組沒有一個屬於那 5 個）、**12 張 KK 卡那一族在另一棵樹、未量**。
⇒ AGENTS 那三則（「使用者沒裝／庫沒轉進來／程式沒畫」那一組）已就地更正：67 那兩個數字現在帶著它們不成立的理由。

### 裁決（R3）下一刀

**A 線**：那 5 個候選逐個定性（哪一個檔或紀錄不在、它是不是 shader-only、`missing.txt` 有沒有點名它），**而兩個 KK uncensor 那一格先做** —— 它碰主線。不碰 `face_texture.rs`／`KKRuntimeSharedMaterial.cpp`。
**B 線**：回退那一刀的畫面與身分守門**只能來自 12 張那一族**（101 張按構造跑不到新那一支）；反面臂要讓那個回退**真的發火**，不是只把它拿掉。

## 一之三百四十一　臉 `_MainTex` 的回退已落（B 線 `a518cc6aa`）；**而我登記的守門①按構造永遠紅：GPU replay 是 KKS 專用的**

B 線（`a518cc6aa`，只在本機；它那邊帳本 264-30）。

### 它更正我的兩件

**(E1) 守門① 的後態不存在。** 我登記「落刀之後 `branch` 從 legacy 變成 GPU replay」，而 **GPU replay 是 KKS 專用的** —— KK 的 `mm_base` 裡 `cf_m_face_create` 的 shader 是 `Shader Forge/create_head`，`face_create_source::compose` 在 shader 檢查就回 `None`（`:121/:125`）⇒ **那 7 張修完仍然走 legacy，修法前後都一樣** ⇒ 照字面落它會得到**一道按構造永遠紅的守門**。
真正變的是 **legacy 內部的分支**（entry 有了 ⇒ 走 ColorMaskTex 那一支：遮罩＋skin＋`skin_sub`＋`mask.b`，不再整臉 `tint_png`）⇒ 它把①改成「**解析出 row 0、且遮罩名對上**」，並**另加一個欄位** `path=create_skinface|legacy`。已就地補進 AGENTS。

**(E2) 我給的身分守門用了一個跨實作的 hash。** 我寫「mask `pixfnv == 201bcb01dfdd1806`、`texMain == 2aaf94d7b6b78a20`」，而**探針的 fnv 是 Unity 讀回 RT 的位元組，我們解的是 BC7** ⇒ 兩支實作的 hash 不可比 ⇒ 它改用**名字**（`cf_face_00_mc`／`cf_face_00_t`／`bo_head_00`）。這是「跨樹／跨實作要比原值不比 hash」**我自己第二次付錢**（前一次是 12-04 的 FNV 低 40 位）。

### 影響面（兩群分開，而兩群的「0」理由不同）

- **12 張 KK compat 卡**：fallback **觸發 10 張**（9 張只有 `head.png` 變）；**c08** 的臉用卡片 ME 的 MainTex ⇒ 逐位元不變；**c06／c07** head mod 裝著（正控）⇒ 逐位元不變；**「拿不到原版列」那一群：0，而理由是「row 0 拿得到」（10/10 → row 0 タイプ０１）⇒ 被行使而且良性。**
- **101 張 OK 卡**：fallback **0/101**，臉路徑 `create_skinface` **93** ＋ ME **8** ⇒ 這一刀碰不到；而 **A 線在另一棵樹獨立量到同一個 93／8** ⇒ 兩條線、兩個儀器、同一個分割。
- strict **100 ok／1 error**（C011，缺 `okLt override bo_hair_b_00`），而它**在同一棵完整的樹上只把 `face_texture.rs` 換回 HEAD 重建後同一句照樣失敗** ⇒ 既有問題，不歸這一刀（歸屬的做法對）。
- **沒量的一群**：KKS 安裝下 head mod 缺席的原作卡（修後走 GPU replay、帶遮罩）⇒ 明寫未量。

### 畫面（我們÷期望，紋理空間）

修前→修後：c01 G 1.181→1.039／B 1.223→1.043；c02 1.171→1.038／1.165→1.035；c04 1.122→0.998／1.127→1.001；c05 1.135→1.002／1.182→1.009；c10 1.078→1.003／1.104→1.009；c11 1.054→0.985／1.057→0.988；c12 1.088→1.003／1.105→1.004。sRGB 平均絕對差 **9.9～19.9 → 2.6～6.7**。
⇒ **`skin_sub.R＝1` 的 5 張 R 修前修後都不動** —— 那正是 一之三百三十三 那個擬合**事先預測的 5 個退化格**，而它們照預測不動 ⇒ 那個擬合的例外預測對上了。
⇒ 剩下約 **±4% 未拆**，而它有一個**我們這側的未匹配成分**（腮紅、唇線，期望裡沒有）⇒ 照「成分清單兩欄都列」，那一項要列在**我們這側有而它們那側沒有**那一欄。

### 裁決（下一刀，四件，順序照寫）

1. **debug 全量那一筆這一刀還沒清** —— 它自己寫了「憑據是 release 655/0」，而 `face_texture.rs` 是**共用程式** ⇒ 照「`--release` 關掉算術溢出檢查」，release 全綠不可以單獨當憑據。最小形式：**對 `face_texture::` 跑一趟 debug 並印 `passed=N`**，`N==0` 寫成未涵蓋（照「一個只含 `#[ignore]` 的模組，它的 filter 永遠回一個 0 passed 的綠」）。
2. **畫面層的 R 那一行按構造不會響** —— c01 的 `skin_sub.R＝1` ⇒ 它在 c01 上是**空洞真理**（反面臂四行響、R 不響，它照實報了）⇒ 要麼在注解寫明它守不住什麼，要麼把 R 那一行換到 **c05 或 c11**（那兩張的 R 會動）。
3. **`SESSION_CACHE_REVISION` 61 要寫明它保護哪一個族群** —— fallback 在 OK 卡上 0/101 ⇒ 它保護的是**以後從 KK 卡轉出來的 OK 卡**，而那一族今天不存在 ⇒ 照「bump 一個版本號時明寫它保護哪一個族群」。
4. **那個沒量的族群立成一列並寫觸發條件**（KKS 安裝 ＋ head mod 缺席的原作卡 ⇒ 走 GPU replay 帶遮罩）；而 ±4% 的殘差照上面分欄。

**整合點**：F 樹的 debug 全量那 4 個失敗是**溢位那一族，E 樹已修**（`clothes_texture.rs:1723`、`unity/bc7.rs:286`）⇒ 在 F 同步之前，F 的 debug 全量不可能全綠，**而那和任何一刀無關** —— 要寫在 F 那一側的驗證行裡。

## 一之三百四十二　我派錯了那個「重印」：那張逐通道表的所有者未釘住，而那一問的落點是它自己登記的兩個 commit；而 `.661` 退場，因為它的消費者被那一刀取消了

B 線（一之三百三十八＋三百四十一，兩則交錯回我的 337／340）。

### (R1) 那個「重印絕對取樣均值」派錯了，而所有者這裡還沒釘住

B 線回「**那張表不是我量的**，我手上只有你轉述的 ratio」。而我回去讀帳：那一則（一之三百三十三 引用的那一節，`Docs/KK_CARD_COMPAT_PLAN_20261203.md:17945`）自己寫著「**登記 `ed61036f8`、結果 `ac19c1d80`**」，而那一節的方法描述是**參考側探針**（`KKCardShot.cs:505-510` 的 `Blit` 進 sRGB RT 回讀）
⇒ 我在 E 樹核了三個 hash：`ed61036f8`、`ac19c1d80`、`a518cc6aa` **三個都不在 E 樹** ⇒ 來源在 **F 樹那一側**，而 `a518cc6aa` 已知是 B 線自己的
⇒ **那一問用兩個 hash 就答得掉，而「不在 E 樹」只說它不在 E** ——F 樹上可能是 B 線、也可能是別的 session ⇒ **所有者未釘住，已把兩個 hash 送回去給它讀。**
⇒ 規矩就地補進 AGENTS：**派一個「重印那份輸出」之前先問那份輸出是誰量的，而那一問的落點是那一則自己登記的 commit**；而協調者轉述一筆讀數時要帶原量測者與那兩個 hash —— 不帶，下一輪它就變成一筆沒有主人的讀數（和「協調者自己合成的機制不可以掛在子線名下」同一族，**而這一次誤歸的是所有者**）。

### (R2) `.661` 退場 —— 它的消費者被那一刀取消了

那個因子（以及「線性還是 sRGB ⇒ ±4% 還是 ±8%」那個前提）的用途是解釋一個**落刀之前**的間接比較；落刀之後「我們÷期望」修前修後是**直接讀數** ⇒ 主線的結案條件不需要它 ⇒ **退場，不是留著當未判。**
⇒ 規矩補成：**一個「待拆」的量要指名它的消費者；消費者消失了 ⇒ 那一列退場** —— 否則一列未判會一直吸引派工（**這一次就吸引了我一次**）。

### (R3) 它已經做掉的三件，我那三個「後果」不必再改

① oracle 用 c01、回退在 c01 上會發火；101 張只記成「碰不到」，沒當正控也沒當分母（帳上補了我給的理由）。② 反面臂**真的跨過那個邊界**（同一張 c01 拿掉回退 ⇒ 四行響）。③ bit-identical 正控 c06／c07 ＋ oracle 斷言 c06 的 row 不是 0。

### (R4) 兩行 log 永久落下，而它解開了 A 線那一格

`face head guid=… has no list row; default head row 0 like the original (<row>)`（**只在 resolve 支落空時印**）＋ `face compose path=create_skinface|legacy`（每次 compose 都印）
⇒ **A 線同步 `a518cc6aa` 之後重跑那 101 張，「fallback 行 0 次」就是一筆讀數**，不必再從「compose 成功 93」去推 ⇒ 那是整合之後的一個免費升級，**而在同步之前 E 樹沒有那兩行**（它們在這次提交裡才加）。

### (R5) 仍然欠的只有一筆

**debug 全量對 `face_texture::`**（`a518cc6aa` 自己的憑據是 release 655/0，而那是共用程式）—— 已在 一之三百四十一 派出，狀態不變。
而 F 樹那 4 個 debug 失敗是溢位那一族、E 樹已修 ⇒ 整合前 F 不可能全綠，那一句要寫在 F 的驗證行裡。

## 一之三百四十三　那四件都做完了（B 線 `be62b01ce`）；而 `passed=N` 非零也可以涵蓋不到那一刀 —— 這一族的第三個成員；而所有者那一問兩側各付一次

B 線（一之三百四十二＋三百四十三，提交 `be62b01ce`，只改測試、注解與帳本，不改行為）。

### (R1) `passed=N` 非零而沒有一條經過被改的路 —— 這一族的第三個成員

`cargo test --lib face_texture::`（debug）是 **`passed=1／ignored=1`**，而通過的那一個是 **`taken_off_tests`，不經過 `resolve_face_entry`** ⇒ **按模組名過濾按構造涵蓋不到這一刀**；真正涵蓋它的是**另一趟**（那個 `#[ignore]` oracle 在 debug 下跑，**22 s**、開著溢位檢查、走過回退那一支與 c01／c11 的遮罩合成）。
⇒ 三個成員：①`0 passed`（filter 打錯字）／②`0 passed` 永久綠（只有 `#[ignore]`）／③**`N>0 passed` 而沒有一條經過被改的路** —— 三個都長成「我跑過了」。
⇒ 做法：**覆蓋主張要指名「哪一條測試走過被改的那個函式」，不要指名模組**；而這個專案上那條常是 oracle ⇒ 那一趟要在 debug 下跑並印秒數。已就地補進 AGENTS。
⇒ 而我上一輪派的「對 `face_texture::` 跑 debug」**本身就是指名模組的那種派法** —— 它照做了，而它自己發現那個覆蓋是空的。

### (R2) 畫面層 R 的處理比我要的好

c01 的 R 改標 `control:` ＋ 注解寫明它**守不住回退**、只抓「遮罩路徑動到不該動的通道」；而那個回退的 R 另找一張會動的卡（**c11 修後 229.83、負臂 237.07、±1.5，缺檔 FAILED 不 SKIPPED**）⇒ 反面臂五行響，c01 的 R（control）照預期不響。
⇒ 補成一條：**一行對登記的那個主張不敏感時，先問它對哪一個主張還有牙** —— 有 ⇒ 改標並寫明；沒有 ⇒ 刪掉。而換一張會動的輸入時，那張輸入缺席要 FAILED。

### (R3) 所有者那一問，兩側各付一次

B 線去讀那兩個 hash ⇒ **`ed61036f8`（16:13 登記）／`ac19c1d80`（16:17 結果）兩筆都是它自己的**（帳本 264-25，「`_MainTex` 我方 G/B 一致偏高 +0.04～0.09 7/7」就是那一筆）⇒ 它那兩句「不是我量的」是錯的，**所有者記回 B 線**，它會在 `Docs/ERROR_LOG.md` 補一行更正。
⇒ **同一條規矩同一天兩側各付一次**：我轉述時沒帶 hash，而它被問時沒去讀那一則自己登記的 commit（壓縮把那一輪的來源丟了）⇒ 補成：**「這是我量的嗎」和「這是誰量的」是同一個問法，兩邊的落點都是那兩個 hash** —— 壓縮之後「我沒量過」和「那不是我的」長得一模一樣。
⇒ 而 `.661` 已退場、不承重 ⇒ **只把所有者記對，不重印那份輸出。**

### (R4) 三、四兩件

`SESSION_CACHE_REVISION 61` 的注解寫明保護的族群（以後從 KK 卡轉出、而轉換時 head mod 缺席的 OK 卡；**那一族今天不存在**，未量、有界）。沒量的那一群立成一列（觸發條件：`mm_base` 的 shader 是 `create_skinface` 且 `cat100` 的 resolve 指向沒裝的 mod；修前 `tint_png`、修後 GPU replay 帶 row 0 遮罩與 `skin_sub`；判准是量 `path=` 修前修後再對 KKS 參考）。
±4% 的成分清單兩欄：**遮罩合成的空間**（我們在存儲 sRGB 位元組上算、最近鄰；期望在線性、雙線性）／**腮紅、唇線、痣、彩妝**與**KSOX 覆蓋層**（我們有，期望沒有）⇒ **那 4% 不可以整筆記成我們錯了。**

### (R5) 下一刀：回到主線的結案條件

臉的兩格（`_NormalMap`、`_MainTex`）都落了 ⇒ **重拍那 12 張的整格與分區比較**（修後對參考，同機位、`OK_NO_LUT=1`、每格帶自己的底與那個 ±1 px 的對位誤差棒），目的是答**「結案條件離結案還差哪幾格」**，逐格列出今天的成分清單（兩欄）。
⇒ 而**臉那一格的整格距離仍然不可結案**（未匹配的成分是整套光：讀卡器用捏人 trilight、參考拍在 CharaStudio ＋ Skybox 1.5）⇒ 這一趟只要一行**「餵同一組光」的成本**，不要做那件事。

## 一之三百四十四　第四種症狀：**換代替換**（兩代逐字同名 ＋ 索引沒有代那一欄 ⇒ 每一把「缺」的尺都說沒事）；而「它是不是 shader 包」按宣告不按路徑（5 → 2）

A 線（`1267f8524`，`Docs/ERROR_LOG.md` 102/0，上一輪就做完、訊息交錯）＋ e-painpoints（`a0c481c64`／`7788b7314`／`a7a8ab50d`）。

### (R1) 那 5 個候選收成 2，而剩下那 2 個不是缺口

**3 個是 shader 包**（按 `<Shader Name=` 宣告：25／36／10），**而它們的 bundle 一個都不住在 `shaders/` 底下** ⇒ A 線自己更正：**路徑是充分條件、不是必要條件**，拿它的否定去判「不是 shader 包」漏掉了 3 個 ⇒ **5 → 2**。已就地補進 AGENTS（而那段路徑判准正是我前一則寫進去的）。
剩下**兩個 KK uncensor 不是缺口，是換代替換**：兩代的 package guid、4 個身體 guid、4 個 bundle 路徑**逐字相同**，只有 KKS 那份在索引裡 ＋ 有 9 列 `converted.tsv`；`uncensor` 表 25 列裡 EV_MuscleBody 只有 KKS 那一列、`oo_base.unity3d` 的 override 只有 KKS base；**schema 沒有代那一欄**
⇒ **症狀是第四種：畫面上有一個身體，而它不是那張卡要的那一個** —— 不是缺件、不是退回原版、不是開不了卡
⇒ **而每一把尺都說沒事**（`open error` 0、`missing mod part` 不命中、`OKMODS unanswered` 0）⇒ 回報缺件的那三類要加這第四類，而它**按構造偵測不到**。已補進 AGENTS。
影響面兩欄：101 張 **0**（3 個三元組逐個核過，不屬於那 5 個、也不屬於那 55 個）／**12 張未量**。

### (R2) 我那句的順序要更正（A 線核的）

`face_create_source.rs:56` **第一句就是 `resolve_face_entry(…)?`**，shader 檢查在它**之後** ⇒ 結果那一半成立（KK 走不到 GPU replay），**而順序那一半相反：KK 卡上 `resolve_face_entry` 仍然被問了一次** ⇒ 那兩個讀數（F 樹 fallback 0/101、12 張 10/10 拿到 row 0）量的是一個**真的會發生**的呼叫。
⇒ 而它順便說明 B 線那兩行 print **都要**：`face compose path=` 只說走了哪一條，**說不出 compose 為什麼回 `None`**（在 `:56` 落空與在 shader 檢查落空，在那個標籤上長得一模一樣）—— 和「一個 `unwrap_or` 把三態折成同一個值」同一族，**而這一次折疊在一個路徑標籤上**。

### (R3) e-painpoints 的 R3 把問題整個翻過來了

我問的那個量**不動**（穿同一套 0 號服裝 5 次，`record 486／file 28／entry 133／answer 35` 五輪逐值相同）；**而檔案 78.6 → 208.4 MB，每輪正好 +25,963,368** —— ME 的 `TextureDictionary` 每穿一次就把同樣那 17 張**逐位元相同**的貼圖再附一份（`distinct=49` 不變、重數 1→2→6，ME 結構鍵的數目全不變 ⇒ 引用沒變多、字典在累積）。四層釘住：KK payload → KKEx → 只有 `com.deathweasel.bepinex.materialeditor` 在長（其餘 24 個頂層鍵逐位元不變）→ 嵌入的 PNG 70／87／104／155（每輪 +17）→ 逐個 hash。
⇒ 兩條規矩就地補進 AGENTS：**①一個清點工具要報它涵蓋到哪裡**（`pack-keys` 與它自己第一支 chunk 走訪**都在 IEND 就停**，替 78.6 MB 報出一份看起來完整的 27.3 MB 清單，而唯一會響的是「前幾 bytes ＋ 後幾 bytes ＝ 檔長」）；**②一個相對上限對一個「每輪都把上一輪算進分母」的增長按構造恆為真**（五輪 rc 全 0，擋它的只有絕對上限 512 MiB ⇒ **第 18 次穿同一套就寫不出來**）。
⇒ **裁決：那條洩漏修**（守門現成 `distinct=49` ＋ 跨重複次數的絕對檔長不得長，反面臂是把去重拿掉），而它改到寫卡 ⇒ 照共用程式那條驗證行。

### (R4) 一格 follow-up，不要當成成因

**55 個 zipmod 不在 `mods_index.db` 裡**（索引 11-25、它們 11-27，55/55；索引裡 0/7296 比索引新；55 個 zip 全部開得起來 ⇒ 不是讀取失敗），而 `converted.tsv`／`sources.okidx` 是**今天 07:17** ⇒ **兩個日期不同，索引過期解釋不了今天的 convert** ⇒ A 線標 follow-up、沒斷言（對）。
⇒ **裁決：先量分母，不要重建索引** —— 重建是一刀（先 `cargo build --release`、重建後 UE 兩個目標都要再建、前後各跑 `verify` 對照、先備份 `base_v1`）⇒ 第一問是「那 55 個裡有沒有任何一個被那 12 張或 101 張點名」。

### (R5) e-painpoints 的 E2 結清

沒有遊戲目錄時面板拿到的是「**欄位齊全、一個選項都沒有**」或一個 `os error 3`，**不是「只列原版」**（原版列也是 items，而它們一個都不在；這台機器 `Root=` 是空的）⇒ 那條路在這裡**產生不出那個症狀** ⇒ 只剩「有遊戲目錄、而那些 mod 沒裝」那一支（**排除法剩下的，不是講得通的解釋**）。
⇒ 獨立一件：**那份原版列在庫裡（`gamefs::read_dir` 走得到），而 `catalog()` 拿的是原樣 root、不掛庫** ⇒ 兩個修法差很多，而共用一道守門：**沒有遊戲目錄時 `items` 的數目要是一個說出來的數，不是靜默的 0。**

## 一之三百四十五　修後 12 張重拍：**34 格沒有一格落在底內，而整套光橫跨每一格 ⇒ 這一趟的絕對距離只能用來排序與找離群**；而 c11 torso 的底 `0.0000` 是一個待查的簽名

B 線（`3e8a198e0`，帳本 264-31，只在本機）。拍法：F 樹 HEAD（含 `a518cc6aa`、`be62b01ce`）、`kk_reader_shots --ref KKShotCoord12`、full／head／torso、`--bg-hi 170`、`OK_NO_LUT=1`＋`OK_ARM_AMBSHADOW=studio`＋`EnableShadows=True`（和 264-2x 同一個合成基底）、兩次獨立啟動各 34/36（c06／c07 的 head 被取景守門攔下，原因是已知的貼地平移）。每趟後 ini diff 0、遊戲目錄已還原、slot 已 release。

### (R1) 結論的形狀是對的，而它正是登記過的那一條

34 格沒有一格落在底內 ⇒ **一格都還不能結**；而整套光橫跨每一格 ⇒ **絕對距離只能排序、找離群，判不了任何一格是不是缺陷**（照「一把尺只對那個成分的一部分免疫時，要明寫它還不免疫於什麼」）。
hp（full／head／torso，括號是 torso 矩形）：c01 13.2／9.5／7.1（4.0）、c02 13.4／10.8／7.7（11.6）、c03 8.7／7.2／5.3（3.3）、c04 12.4／8.9／7.1（9.5）、c05 13.2／10.1／7.0（4.3）、c06 5.5／—／5.5（0.83）、c07 23.0／—／32.6、c08 7.7／10.7／7.8、c09 9.3／9.7／6.0（2.4）、c10 17.1／12.7／11.4（9.3）、c11 10.9／8.8／6.1（5.0）、c12 14.0／8.9／8.4。最小的 c06 矩形 0.83 對底 0.06、誤差棒 0.04 ⇒ **照樣開著。**
跨啟動 `|hp_a−hp_b| ≤ 0.045`，而 ±1 px 誤差棒 0.04～4.4 ⇒ **不確定度的大頭是對位，不是啟動**（確認了 264-24 那一條）。

### (R2) c11 torso 的底 `0.0000` 要查到底 —— 而它查清之前那一格的底不可用

兩趟**逐位元相同（同一個 hash）**，而原尺寸目視是正常的 c11 torso；B 線寫「為什麼這一格是決定性的，未判」—— 分寸對。
⇒ **而判別式是免費的：同一對裡別格不同**（c05 head 的 hash 就不同）⇒ 渲染器若對這張卡這個視角是決定的，c11 的另外兩格也該逐位元相同。第一候選是**那兩側指向同一份檔**（檔名碰撞、覆寫、或比對腳本把同一個檔比了兩次）。已就地補進 AGENTS：**底 0.0000 一律當成一個待查的簽名，而一個 0 的底會讓那一格的每一個差看起來顯著。**

### (R3) 離群三格的身分已經分開了

**c07**（iou .81、dy −126，貼地 ＋ Q 版 ⇒ **對位本身就是大成分**）⇒ 它的數字不可和別格並排。**c10** 四格都最高，而它正是 `_NormalMapDetail` 那一槽我方空的（原作那一槽是 RenderTexture）⇒ **兩欄裡唯一我們這一側的程式要補的那一格**。**c02／c04 的 torso 矩形（鎖骨帶）11.6／9.5，是別張的 2～4 倍，而鎖骨那一塊自己沒單獨量過。**

### (R4) 裁決：做「餵同一組光」那一臂（成本估得夠細，而它是每一格的閘門）

主成分是 **key light**（讀卡器的光是相機的子物件，`KKPreviewActor.cpp:12099-12118`）⇒ 加一個世界空間方向／顏色／強度的覆寫，對上 charaLight 的 forward `(0,−0.643,−0.766)`；強度與顏色未讀 ⇒ 參考側一趟探針（約 15 分鐘、要時間窗）。**SH 那一半幾乎是 no-op**（KKUTS 的 `_GI_Intensity＝0`、Forge* 不綁 SH、GI＝1 時 SHB／SHC 在底內）。約 30 分鐘、一次 UE 重建、兩次啟動當底。產出是**一份合成對照**（不對應讀卡器的任何產品畫面），**產品光照不動**。
四個條件：**①正控是讀回世界空間的 light forward 並和 `(0,−0.643,−0.766)` 比**（不是讀回 slider 的設定值）；**②底要在新組態重新量**（底是逐組態的，0.040～0.069 不可沿用）；**③拍前登記逐格的方向預期，而變遠也是一筆讀數**；**④登記哪幾格仍然不可結**（排除項那幾格、c06／c07 的貼地、c11 torso 的底待查）。

### (R5) 兩件跟著走

**排除項要帶分母並寫進結案條件**：c03／c12 的 KKUSS、c03／c09 的頭髮 xukmi、c12 的 `IBL_Shader_alpha` 都是**參考那台載不進** ⇒ 在這組參考裡不可比；而 **`Az/Standard*` 哪幾張、幾個部件沒有分母** ⇒ 補那個分母，並把這一類寫成**明寫的排除項**（和「我們把那個 shader 編譯進去了 ⇒ 我們不可能同樣缺」同一條）。
**c10 那一格是主線的下一個修法候選**，而它住在 ME override 那條線（`ok-extract`）⇒ 歸 A 線，排在它手上那兩件之後。

## 一之三百四十六　B 線證偽了我核准的那一臂：**那一趟的光早就匹配了，「餵同一組光」在這三個視角上是 no-op** —— 而那句話描述的是**產品組態**，不是這個合成基底

B 線（`0393958e9`，264-31 補記，只在本機）。**它沒有照核准去建那一臂，先證偽前提再回報 —— 那是對的做法。**

### (R1) 我的核准建立在一個假前提上，而那個前提在它自己的帳上兩輪前就被否證了

264-17/18 同一個合成基底：**主光在正面視角（pitch 0、yaw 0）按構造已對上**（讀卡器的光是相機子物件，取 `−Forward·cos40 + Up·sin40` ⇒ Unity `(0,0.643,0.766)`，與 charaLight forward `(0,−0.643,−0.766)` 一致；白、強度 1，`_LightColor0` 預設白）—— **而我要求的那個「世界空間讀回」正控，264-15 就做過了**；環境由 `OK_ARM_AMBSHADOW=studio` 匹配（拍前讀回 `(0.2159×3, 0.782)` 全對上）；SH 按構造不是成分（`_GI_Intensity=0`、Forge* 不綁 SH）；陰影開著；調色兩側都是**未調色**那一張（參考的 `shot-<view>.png`，graded 另存 `.graded.png`；我方關 LUT）。而 Close1208a/b 用的正是這個基底、三個視角都是正面。
⇒ B 線自己寫明原因：**「捏人 trilight 對 Studio」那句話描述的是產品組態，不是這個合成基底，而我沒回頭讀 264-17。**
⇒ 已就地補進 AGENTS：**成分清單的每一項要帶「它在哪一個組態下未匹配」**，而**核准一臂之前回頭讀「建起那個基底的那一則」** —— 成本一次 grep。而「搬對照、不要改產品」正是讓這兩個組態長期並存的那條規矩，所以這一族**按構造**會一再發作。

### (R2) 結論跟著降級，而方向是往上的

「絕對距離只能排序」→「**可解讀，前提是後處理兩側等價，而這一項未判**」；而**34 格一格都不能結照舊成立**。還開著的橫跨成分只剩**後處理鏈**（UE tonemapper／曝光對 Unity 的輸出），兩側都沒有讀數 ⇒ 寫成未判，**不寫「光照未匹配」**（它改對了）。

### (R3) 裁決：後處理那一項**先讀，不要拍**

照「引用一把尺的讀數之前先讀它是怎麼算的」：**`hp` 是 tile 高通 ⇒ 全域或緩變的亮度偏移按構造被拿掉**，而全域那一半**已經有界**（unlit 網格那一讀：中灰處偏亮 +3～4 階）⇒ **一個全域的輸出轉換解釋不了這 34 格的 hp。**
⇒ 所以要問的是**局部**那一類：**逐項列出兩側實際開著的後處理**（bloom、sharpen、AA、local exposure、tonemap 曲線），每項標 global／local；global 的那幾項 hp 按構造免疫；而 local 的才是候選 —— **而 AA 與幾何已經歸給過渡帶** ⇒ 真正的那一問是「**內部**那一類有沒有一個 local 的後處理成分」。
⇒ **灰板那一臂先不做**（它量的是全域那一半，而那一半已經有界）。而讀的時候順手帶一句：讀卡器那個 `APostProcessVolume` **每次開卡 spawn 一個而不銷毀**（已立案的洩漏）⇒ 讀它的時候要說清**哪一個 volume 生效**。

### (R4) c11 torso 的 `0.0000` 查清了 —— 第一候選死，第二候選是「兩次落在同一帧」

**不是檔名碰撞**（兩檔路徑不同、寫入相差 8 分鐘、沒有第三個同大小的檔）；**c11 另外兩格不同**（full 0.046、head 0.049，各約 31 萬像素變動）⇒ 渲染器不是決定的；而**常態的跨啟動差鋪滿整張圖、背景也有**（c10／c01 torso 約 23% 像素變），**而 torso 那張連背景的抖動都逐位元相同** ⇒ 兩次在同一組抖動上取圖 ⇒ 候選（推）：**抖動是帧序號的函數**，兩次剛好在同一帧，而帧序號沒讀回。
⇒ 已補進 AGENTS：**截圖時把帧序號讀回並印出來**（那樣一個 0 的底可以當場分類），**借鄰格的底要標「借的」**（這一筆借 torso 鄰格 0.058～0.069）。而這一條回頭說明**每一個截圖比較的噪聲底大半是這個抖動**，而它有一個可以讀回的鍵。

### (R5) 排除項的逐卡分母來了，而 Az 那一欄決定 11/12 張

讀卡片 ME 的 `MaterialShaderList`（只取 outfit 0 ＋角色本身），和參考 log 的 `Could not load shader` **逐卡對得上**（每件 2 行）：c01 2 件、c02／c04／c06 各 1、c03 3、c05／c11 各 2、c09 2、c10 2、**c12 9 件**、**c07／c08 0 件**。
**更正：c03／c09 的 xukmi 是牙齒（`cf_m_tooth`），不是頭髮** —— 而**那正是我在上一則寫的「頭髮 xukmi」** ⇒ 「一個 shader 的名字不等於它掛在哪個部件上」這一條**我自己又犯了一次**（同一個例子 12-07 就更正過）⇒ 帳本那一列要帶**部件名**，不要帶 shader 名。
⇒ **而 `bodytights`（Az）出現在 11/12 張** ⇒ **「我們對一個載不進的 Az shader 怎麼處理」這一讀決定 11 張那一格是排除項還是可比**：若是「ME shader 載不進就不換」（12-02）⇒ 兩側都停在原 shader ⇒ **可比，不是排除項**；而 KKUSS／xukmi／IBL 是我們照卡片換了、參考沒換 ⇒ 不可比 ⇒ 排除項。**那一讀先做。**

## 一之三百四十七　洩漏修好了（`8d7e5fd94`）；而我那兩道裁決各錯一個：**「兩道都要響」按構造做不到**、**那道 `items` 守門會是第四份副本**；而第四類的偵測一處、不必重建，**但它在 OK 卡上判的是轉卡那一刻**

e-painpoints（`8d7e5fd94`、`19e685cd7`）＋ A 線（第 2 件答完、第 1 件在量）。

### (R1) 洩漏結案 —— 守門正是那個相對上限抓不到的那一樣

`okclothes.rs` 的 `material_editor` 在 `wear` 那一支按內容（SHA-256）去重 ⇒ 真卡 C001 五輪從 **104.6／130.6／156.5／182.5／208.4 MB** 變成**第 1～5 輪全部 78,628,569 bytes 逐值相同**（第 1 輪還比她自己的卡小 8,329 bytes），PNG 重數 `w0`／`w1`／`w5` 三者相同（`blobs=50 distinct=49`）。
**而我那句「兩道都要響」按構造做不到**：`distinct=49` 在洩漏發生的整個過程中**都是 49** —— 那個欄位的名字正好對得上，**而它守的是反面那個失效**（「永遠回第一個 id」⇒ 字典少一張）⇒ 它寫成**兩條臂各守一半**。已就地補進 AGENTS：**一條反面臂對應一個失效模式，不是對應一道守門。**

### (R2) 而那道 `items` 守門我裁錯了：它要守的狀態按構造不存在，而且已經被守了四層

`catalog()` 第一行 `root.canonicalize()` 回的是**錯誤不是空清單**；`GameRootProblem()` 檢查四件、每件一句具名文字（六個 id 在 zh-CN／zh-TW 都有真句子）；命中時三個表面說 ＋ 露出按鈕；而 **`OKEditorAppearanceAudit` 的 stage 3／5 分別要一個原版項與一個 mod 項 ⇒「只列原版」會讓它紅** ⇒ 那道守門會是**第四份副本**。
⇒ 已補進 AGENTS：**裁一道新守門之前，先找「已經在斷言這件事的那個 audit 的哪一個 stage」。**

### (R3) E2 從排除法升級成量到的，並關掉

`ok-appearance` 對這台機器的真樹（`D:/KoikatuSunshinezz`，不開 UE、不要 slot）：**`items=39133 vanilla=1708 from_mods=37425 distinct_zipmods=5982` ⇒ 95.6% 是 mod 項** ⇒ 症狀只剩「那台機器沒裝那張卡要的 zipmod」，**正是結案條件的排除項** ⇒ E2 關掉。
而第 2 件是**一個有文件的設計**（`READER_UI_APPEARANCE_API.md` §0 逐字寫「不是 bug」）⇒ 掛庫是功能、不修 E2，而它四個前提裡決定性的那一個**未讀**（庫裡 `dir` 910 筆、`csv` 23,661 筆，而 `abdata/list/characustom` 的列舉在不在那 910 筆裡要一個會印 dir 鍵的診斷）。
順手一則進 AGENTS：**按完整點號 id 去搜 TOML 文字表按構造 0 命中**（表是區段 ＋ 裸鍵）。

### (R4) 第四類的偵測：一處、純儀器、不必重建 —— 而兩種開卡要分開報

卡片那一代**免費**（`card.rs:2334 card_is_kk()` 已存在、有測試，判准是 `marker.trim() == "【KoiKatuChara】"` **完全相等** —— Sunshine 與 Special Patch 的 marker 都**含** `KoiKatuChara` ⇒ **不可用子串**）。
archive 那一代索引裡沒有（`modsindex.rs:192-199` 五張表都沒有 `<game>` 欄 —— **那正是第四類按構造偵測不到的原因**），**而不必加欄**：`mods.rs:1480` 已經有「每個 archive 讀一次、快取的 manifest 解碼」，而**開卡路徑本來就在用它**（`accessories.rs:671`／`:746`）⇒ **不必重建索引**。落點一處：`extract.rs:3447-3453`（開卡**唯一**建 `guid_index` 的地方，卡片在 scope；`mods.rs:532-548` 那個漏斗裡卡片不在 scope，不要落那裡）。
⇒ **而它對 OK 卡判定的是轉卡那一刻**（`mods.rs:525` 的 `tree_answers::lookup_covered("guids", …)` ⇒ OK 卡重放錄好的 guid→archive，**開卡根本不問索引**）⇒ 已補進 AGENTS：**同一行儀器在兩種開卡上報的是兩個不同時刻**，而一條在 OK 卡上「沒事」的讀數說的是**轉卡那天沒事**。

### (R5) 那 55 個的第一層分層，而它和 B 線的 Az 那一欄是同一個事實的兩半

51 個相異 package guid ⇒ **25 個也被某個在索引裡的 archive 宣告**（答得出來，而其中跨代同名的那幾對正是第四類：`ucs.evaan_musclebody`、`KK_UncensorSelector.Base`、`xukmi.Shaders.VanillaPlus`、`SAC.ucspack`、`balls.color_match`、`uncensor.SoS`、`HarvexARC.MatCapShader`…）、**26 個索引裡一列都沒有**（真的答不出來：`KKUTS`（pizdatyi）、**三個 `Az.Shader.*`**、`MaterialEditor.AI Shaders`、`LIIAC_01/02`、GF、Syzyx、KG SquirrelGirl…）
⇒ **「被卡片點名」要對那 26 個問，不是對 55 個**（另外 25 個點名了也有人答，只是可能答成另一代）。
⇒ **而三個 `Az.Shader.*` 在那 26 裡，而 B 線同一天量到 `bodytights`（Az）出現在 11/12 張、參考那台載不進它** ⇒ **兩條線各量到同一個事實的一半**：我們的索引對 Az 一列都沒有、參考那台也載不進 ⇒ 兩側都停在原 shader 的可能性大增（而那會讓那 11 格**可比，不是排除項**）—— 接起來是協調者的工作，兩邊都已通知。
⇒ 那一扫在背景跑（101 張 6.6 GB，一輪一個 compiled 正則、兩個正控 ＋ 一個負控；第一版 30 個 needle 逐個 `IndexOf` 太慢，已停掉重寫）。**不重建索引。**

## 一之三百四十八　Az 那一欄：**不是場景差，而它也不是一條要落的刀 —— E 樹已經是兩代都走的，那是一次整合**；而那個 11/12 的分母裡 10 張的部件不在

B 線（`d2c90ca3a`，264-31 補記二，只在本機）。

### (R1) 我那個「11/12 ⇒ 這一讀決定 11 張」的槓桿大半是假的

B 線先問**對象在不在**：`bodytights` 掛在 slot 5 的連褲襪上，而那件連褲襪的 mod（[Frostation] Skin Tight Suit Pack）**沒裝** ⇒ **10/11 張兩側都把它摘掉**；`air_D`（c01／c10 的內鞋）一樣。
⇒ 那些 ME 指令**兩側都沒有對象 ⇒ 不是成分，也不是排除項**；**而參考 log 照樣印 `Could not load shader`** —— 那一行是為一個**不存在的部件**印的。
⇒ 真正有對象的只剩 **6 個部件／4 張卡**：c05／c11 的 `cf_O_eyeline`＝`Az/StandardAlphaAlt`、c03 的 `cf_O_eyeline`＝KKUSS ＋ `cf_O_tooth`／`cf_O_canine`＝`xukmi/HairPlusTess`、c12 的 `cf_shoes_o_baseball`＝KKUSS（對照：c05／c11／c12 的牙齒是 `Shader Forge/main_item`，卡片沒要求換）。
⇒ 已就地補進 AGENTS：**一個「對某個部件做某事」的紀錄，分母要先問那個部件在不在；而來源那一側的「載不進」log 不是那個部件存在的證據。**

### (R2) 成因是我們的閘門短路 —— 而那一刀**不要落**，E 樹已經有了

F 樹的 `me_shader_registration_derive`（`accessories.rs:311-322`）只讀 `kks_decomp\plugins\KKS_Plugins\KKS_MaterialEditor` 的 `default.xml`；KK 安裝沒有那個 KKS 路徑 ⇒ `:322` 直接回 `(true, None)` ⇒ `:690-692` 換掉 shader（臨時測試讀回：三個 Az、KKUSS、IBL、兩個 xukmi 在 KK 安裝上**全部 `(true, None)`**、0.01 s、樹沒讀、`me_shader_game_loads` 也沒被問到）⇒ 它判成我們的缺陷（**和 `Convert Normal Maps` 同一族**，對）。
**而我在 E 樹核了**：`me_shader_default_list`（`accessories.rs:325-329`）的 `LISTS` **兩代都在** —— `kks_decomp\…\KKS_MaterialEditor` ＋ **`kk_decomp\plugins\KK_Plugins\KK_MaterialEditor`**；而**函式的名字都不一樣了**（E 是 `me_shader_registration_now`，F 是 `…_derive`）⇒ **F 那一份是舊的，而 A 線 12-07 那一刀（`6ac052473`／`296ae12de`）正是這件事**。
⇒ **裁決：F 不落刀**，先核 F 有沒有那兩筆；沒有 ⇒ 這是一次**整合**，不是一刀。已補進 AGENTS：**報一處「只建了一代」之前在另一棵樹讀一次那個函式，而按路徑字面量搜、不要按函式名**。
⇒ **而這一格是主線的**：那 6 個部件從「排除項」移到「我們的程式」，**而整合之後它們可能直接就對了** ⇒ **F 同步 E 的 `ok-extract` 之後要重拍那 12 張**（而那也會一併帶進 `a518cc6aa` 以外的東西，順序交給整合）。

### (R3) 後處理逐項讀完了 —— 參考那一側**一個後處理都沒有**

參考（`KKCardShot.cs:842-861`）：探針新建相機、`camera.CopyFrom(Camera.main)`，而 **`CopyFrom` 不複製相機上的 image effect 元件**；RT 是 `RenderTexture(W,H,24)`、沒有 MSAA；調色只套在另存的 `.graded.png` ⇒ **比對用的 `.png` 是 shader 原始輸出。**
我方：global 全 0／關（曝光 Manual bias 0、ToneCurve 0、ExpandGamut 0、LUT 關）⇒ **hp 對這幾項免疫**；動態模糊、晕影 0；邊緣是 SMAA ＋ 200% 超採樣（**已歸過渡帶**）；**bloom 這條路徑沒有覆寫 ⇒ 推測是引擎預設、開著** ⇒ local、大核，hp 的 24 px 高通拿得掉大部分而小 mip 那一層留得下來 ⇒ **內部唯一的 local 候選**；tonemapper 的量化抖動 ±0.5 階（推）⇒ **推測就是那層鋪滿整圖的跨啟動底，按帧序號決定，正好對上 c11 那一格**。
哪一個 volume 生效不影響讀數（每次開卡都對所有既有 volume 重套 `ApplyStudioExposure`，LUT 只看行程級常數）—— 推，靠讀碼。
⇒ **裁決：下一步只讀生效的 bloom 強度，不拍。** 而因為**參考那側一個後處理都沒有**，bloom 非 0 就**自動**是「我們有、它們沒有」—— 不需要 A/B 去建立不對稱，A/B 只用來給它在 hp 上的量級定界。

### (R4) 帧序號那一行收下，排在 bloom 那一讀之後。

## 一之三百四十九　F 樹核完了：**整合，不是一刀** —— 而它缺的是那一刀的**兩半**，於是 F 樹的**轉換側也是單代的**

B 線（純讀，沒落刀）。

### (R1) 兩個 commit 在 F 庫裡**有對象，而都不是 F master 的祖先**

`6ac052473`（12-07 21:09，按卡片那一代讀 ME 註冊清單）與 `296ae12de`（21:50，兩代都走 decomp plugins）在 F 庫裡**都是 commit 對象**，而 `git merge-base --is-ancestor <c> HEAD` **兩個都 exit=1** ⇒ 都不在 F master 的歷史裡。
⇒ 「物件在」與「在歷史裡」是兩件事，**而只有後者決定被跑的那份程式** —— 前者讓整合便宜（不必 fetch），它不讓那個行為存在。

### (R2) 而按路徑字面量搜出來的是**兩半都缺**，不只註冊清單那一半

ME 註冊那一族在 F 只有 KKS 一條路徑（`accessories.rs:290`／`:312`（default.xml）／`:326`（目錄）／`:1489`，＋ `unity/tests.rs:212`／`:1230` 兩處測試），**一個 `kk_decomp` 都沒有**；而 **`oklib_convert.rs:54/61` 的走訪也只有 `kks_decomp/plugins`**（其餘 `kk_decomp` 命中全在注解引用裡）。
⇒ **F 缺的正是那一刀的兩半：註冊清單分代 ＋ 走訪／來源分類。**
⇒ **後果比 Az 那一欄大**：`oklib_convert` 是**轉換側** ⇒ **F 樹今天轉出來的東西（基礎庫、OK 卡）按構造是單代的**
⇒ 立一列：**F 樹上任何依賴「按代分叉」的讀數，說的是舊程式**；整合之前不要在 F 取這一族的新讀數，而已取的要標出來。
⇒ 這是前一則那條規矩（「那張表是逐樹的」）的**第二個後果**：第一個是誤報一條缺陷，第二個是**在舊程式上取讀數而不知道**。

### (R3) 裁：**不要 cherry-pick**，等整合

物件在手上 ⇒ 兩筆 cherry-pick 很便宜，**而那會讓 F 的 `ok-extract` 變成第三個狀態**（照「第三份 artifact」與「部分 cherry-pick 要用 `git diff <c>^ <c>` ＋ `git apply --index` 並對行數」那兩條，成本不是零），而 `ok-extract` 是三組共用 ⇒ 一次整合做完，不要兩筆局部取。
⇒ F 同步之後由 B 線重拍那 12 張，順序交給整合。

### (R4) 而那 6 個部件的畫面半邊，**可能連整合都不必等**
A 線那一問（帶兩代清單之後，KK 安裝上 `Az/StandardAlphaAlt`／`KKUSS`／`xukmi/HairPlusTess` 的答案是不是「不換」）在 E 樹上就答得掉 ⇒ 答「不換」⇒ 整合之後那 6 個部件直接對上，這一格不必再有自己的刀。

## 一之三百五十　bloom 讀出來了：**開著、0.675、而那是引擎預設，沒有人選過它** —— 核准一臂（**量級，不是方向**），而帧序號那一行排在它前面

B 線（純讀，沒拍）。組態：F 樹當前 DLL（`no_build`）、c01、遊戲目錄 `F:/Koikatsu/Koikatsu1/Koikatu`、`OK_NO_LUT=1;OK_ARM_AMBSHADOW=studio` ＋ `EnableShadows=True`（＝ `kk_reader_shots` 那個合成基底）。

### (R1) 它是「我們有、它們沒有」，而**沒有任何一層覆寫它**

唯一的 `PostProcessVolume_0`：`bUnbound=True`、**`bOverride_BloomIntensity=False`**、`BloomIntensity=0.675`、`BM_SOG`、**`BloomThreshold=-1`**、`BloomSizeScale=4`、六個 Tint 0.3465／0.138／0.1176／0.066／0.066／0.061；四個 `CameraComponent`（三個 `StudioLens` ＋ `CameraActor_0`）`bOverride_BloomIntensity` **全 False**、`PostProcessBlendWeight` 全 1；`r.DefaultFeature.Bloom=1`（**LastSetBy Constructor**）、`ShowFlag.Bloom=2`（沒被強制關）、`r.BloomQuality=5`。
程式面：`BloomIntensity=0` 只在 `PreserveWorld` 那一支（`KKPreviewActor.cpp:13310`，街區）、`r.DefaultFeature.Bloom 0` 只在 `:14352`、`:8153` 關的是 ToonShadowCapture 自己的 show flag ⇒ **讀卡器這條路三條都沒走到**，和讀數一致。
**而那個 False 是量到的**：同一份 dump 裡程式會設的那幾項讀出 `override=True` 且是設下的值（ExpandGamut 0、ToneCurveAmount 0、AEM_Manual、Vignette 0、MotionBlur 0）⇒ 「一欄全是 False 先懷疑那一欄的讀法」那條的正控過了。
⇒ 已進 AGENTS：**一個未匹配的成分可以是一個沒有人選過的引擎預設；分開它和一個刻意選擇的是「有沒有一處覆寫它」（`override=False` ＋ `LastSetBy`）**，而修法照「搬對照、不要改產品」：**加一個關掉它的臂，產品預設不動** —— 沒有文件不是改產品的理由，**也不是把它當成「已經匹配」的理由**。

### (R2) 核准一臂：`BloomIntensity` 0 對 0.675。而它量的是**量級，不是方向**

登記（拍之前）：
- **臂的活性**：每一臂拍前**讀回生效的 `BloomIntensity`**（0／0.675）；兩臂的畫面若處處 `mean ≈ 0`，那是**臂到不了那條路**，不是「bloom 沒作用」。
- **判的量**：`raw` 與 `hp` 兩欄都報，**逐區域類別**（過渡帶／帶外／內部）—— **內部是那個還開著的類別**；底用**逐格量到的底**（0.040～0.069），**c11 torso 那一格的底是借鄰格的（借的）**。
- **不要寫方向**：這一趟要的是「bloom 自己的擾動量級」與「那幾格還開著的訊號量級」之比；比值 ≫1 ⇒ 那幾格寫**「按量級不可解讀」**，而**不是**「bloom 是成因」或「那一刀錯了」。
- **只抓劇變的欄位不當判准**（`changed_px`）；看 `mean`／`mean_in`／`worst`。
- `BloomThreshold=-1` ⇒ 整張 scene color 都參與、不只亮部 ⇒ 它在內部是**全畫面的低通疊加** —— **這一句只讀程式語義，沒量**；而 `hp` 是 24 px 的 tile 高通 ⇒ 它拿掉慢的那一半，小核那幾層留得下來 ⇒ **它能不能住在 hp 上要靠這一臂量，不要先替它配一個答案**。

### (R3) 刀序改一格：**帧序號那一行排在這一臂之前**
它讓一個 0 的底可以當場分類（同一帧 ⇒ 不是底；不同帧而逐位元相同 ⇒ 要查的異常），**而這一臂會產生一整批新的底** ⇒ 先補那一行，再拍，兩件同一趟。

### (R4) 收尾照規矩走完了
遊戲目錄已還原成 `D:/KoikatuSunshinezz`、只停了自己的 pid 57152、slot 已釋放、`DefaultGame.ini` hash `CB93…EDB6` 沒變、工作樹只有原本就在的 `OKExtractBuildStamp.h` 與 `UserData/`。

## 一之三百五十一　**撤回：「整合之後那 6 個部件可能直接就對了」** —— 那份清單只關掉一個出口；而我派給 Az 的那一問按構造問不出東西

A 線（`901ddeecb`）＋ e-painpoints（`53d903b4e`）。

### (R1) 撤回 R4：**同一條規矩四天內我付第二次，而這一次方向反過來**

12-04 那條是「**不在清單裡**不等於走 fallback —— 前面可能有 early return」；這一次我從「**清單帶兩代了**」推出「那幾支就不換」。
A 線更正：**那份清單只關掉 `no-list` 那一個出口** ——
- **`KKUSS` 走 `kkuss` 出口 ⇒ 換，與清單無關**（`accessories.rs:530-532` 明寫是既定排除項）⇒ **c03 的眼線與 c12 的鞋子，整合之後不會自己對**；
- **`xukmi/HairPlusTess` 與 `Az/StandardAlphaAlt` 落到 `tree`**（逐安裝，而那台 KK 裝了沒有那兩家的包**未讀**）⇒ 那幾格**兩邊讀完才定類**。
⇒ 那 6 個部件**從「整合就好」降回「要兩邊讀完」**；整合仍然要做（它關掉 `no-list` 那一個出口，而轉換側那一半更大），**而它不是這 6 格的修法**。
⇒ 已就地在 AGENTS 那條規矩下補成第二次付錢，並寫明**兩個方向都要跑一次**。

### (R2) 而我派給 Az 的那一問**按構造問不出東西** —— 鍵選錯了

那三個 `Az.Shader.*` 是 **shader-only 包、0 列 `abdata/list/`** ⇒ **卡片的 resolve 按構造不會點名它們** ⇒ 「它們在 101 張裡被點名幾次」必然是 0，而那個 0 什麼都沒說。
⇒ Az 那一格要量的是「**ME 有沒有要求那 22 個 `Az/...` 名字**」，**不是 guid**。已進 AGENTS（和「一個 shader 的名字不等於它掛在哪個部件上」同族，**而這一次錯的是我選的那個鍵**）。

### (R3) 那 26 個的分母拆開了，而那個 0 不空洞
29 個宣告它們的 archive 裡 **16 個有 `abdata/list/` 列**（1～13 列）⇒ **真的有機會被點名，而 101 張一張都沒有**；**13 個一列都沒有** ⇒ 按構造必然 0（含三個 `Az.Shader.*` 的 KK／KKS 各一份、`KKUTS`、`MaterialEditor.AI Shaders`、`Animation_demo`、三個 `DS27.*`、`Ruine02.*`）。
⇒ **0 ⇒ 潛伏，立一列，不談重建**；而**那 12 張 KK 卡那個族群在另一棵樹、未量**。
兩則工具學進 AGENTS：**一個「假設為正」的控制**（A 線自報：四個正控裡兩個是它假設為正的，回 0）；**一個 needle 可以同時是兩種東西的名字**（`KKUTS` ＝ package guid ＋ 一支 ME shader ⇒ 加長 needle 分不開，分開它的是「有沒有 list 列」；`com.gf.clothes+` 對 `++`）。

### (R4) 第四類偵測的成本定了：**一處、純儀器、不加欄不重建**，而兩種開卡分開報
`extract.rs:3447-3453`（開卡唯一建 `guid_index` 的地方、卡片在 scope）；archive 那一代走 `mods.rs:1480` 既有的 per-archive 快取 manifest 解碼（**開卡路徑本來就在用它**）。它對 OK 卡印的是**轉卡那一刻** ⇒ **第一個用途是那 12 張，而那在 B 線那邊。**

### (R5) e-painpoints：掛庫那一格關掉；而它撤回一句我帳上carry 著的
掛庫的第一個前提**不成立** —— 庫**列得出** `abdata/list/characustom`、也知道那 18 個檔存在，**而它答不出內容**（全庫 `data unity3d` 只有 3 筆、`text_assets` 只有 27 筆）⇒ 整格關掉（**而它用的是既有的 `#[ignore] dump_library`，一行程式都沒加**）。
⇒ 並撤回一句：**「第 1 輪比原卡小 8,329 bytes ⇒ 原卡帶著一輪重複」被否證**（IEND 前逐位元相同，而一輪是 26 MB）—— 我帳上 一之三百四十七 carry 了那一句，就地更正。

## 一之三百五十二　bloom 那一臂量完了：**34 格沒有一格比值 ≫1（int 中位數 0.076）⇒ 那幾格按量級仍可解讀**；而主線的距離欄從此用 OFF，ON 並列

B 線（`efcf27ddf`，F 樹本地未推；帳本 ERROR_LOG 264-32；資料 `F:\OpenKoikatsu\Saved\Tests\Bloom1208.tsv`／`Bloom1208on`／`Bloom1208off`）。

### (R1) 讀數：bloom 在 raw 上是 6 階，在 hp 上不是 0，**而它不吃掉任何一格**

活性齊：ON **90/90 行**是 `override=False 0.675`、OFF **90/90 行**是 `override=True 0`（只設 StudioPP 的 `BloomIntensity=0`，**產品預設不動**）；同一個建置兩趟各 12×3，c06／c07 的 head 兩趟都卡在取景守門（和 Close1208 一樣）⇒ **34 格**。
整圖 direct：`mean 5.89～6.54`／`mean_in 6.58～8.01`／`worst24 8.06～23.53`，而底 0.040～0.069 ⇒ **每一格都遠在底外 ⇒ 這一臂到得了那條路**。主成分是**全畫面的抬亮**（`pert_raw` 約 6～7 階，`pert_hp` 小一個數量級）—— 和 `threshold=-1` 一致，**而「為什麼是這樣」只讀了程式語義、沒量**（照記）。
分區 `pert_hp/sig_hp`（**不寫方向**）：band 0.034／**0.086**／0.431、out 0.033／**0.077**／0.366、int 0.025／**0.076**／0.268。int 比值最高的幾格（c06 full 0.268、c08 full 0.249、c06 torso 0.215、c07 full 0.198）**正是 `sig_hp` 自己最小的那幾格**（1.3～1.9）。
⇒ **判：沒有一格 ≫1 ⇒ 那幾格按量級仍可解讀。** 這**不是**「bloom 是成因」，**也不是**「bloom 不是成分」。

### (R2) 裁：**主線的距離欄從此用 OFF，而 ON 並列一欄；`d_hp` 是 bloom 自己的貢獻，不是誤差棒**

OFF **少一個成分**（參考那一側一個後處理都沒有）⇒ 它是合成基底該有的樣子，而這和「搬對照、不要改產品」一致（`OK_NO_BLOOM=1` 加進基底，和 `OK_NO_LUT=1`／`OK_ARM_AMBSHADOW=studio` 同一列）。
**而 ON 那一欄要留著**，兩個理由：① 舊讀數（`3e8a198e0` 那 34 格）是 ON 的，不留就不可讀；② 它是**產品今天的樣子**。
⇒ `d_hp` ＝ ON − OFF ＝ **bloom 在那一格的貢獻，逐格、已量** ⇒ 它**不是誤差棒**（誤差棒是不確定度；這是一個已知成分的量）—— 兩者混起來會讓每一格的門檻虛高。

### (R3) 帧序號讀回落地了，**而它是一個代理**
`<png>.frame` 寫 `frame=<GFrameCounter> asked=… file=…`，`kk_reader_shots` 每張印 `frame=… mod8=…`、讀不到印 `frame=unread`。**而那是引擎的 `GFrameCounter`，不是視圖的 `StateFrameIndex`** —— B 線自己標了 ⇒ 已進 AGENTS：**一個讀回的鍵可能是一個代理**，而它的否證免費（兩張逐位元相同而 `frame` 不同、或 `frame` 相同而圖不同 ⇒ 不是那個鍵）。
**而它的反面臂是它自己第一版的失效**：在廣播裡先 Remove 自己再寫檔 ⇒ lambda capture 被銷毀 ⇒ 一個檔都沒寫，**而每張都誠實印 `unread`**；修好後兩趟 **40/40 讀到、0 unread** ⇒ 已進 AGENTS（**一個照實的「讀不到」順手給你一條免費的反面臂**，而一個 `or 0` 會讓那一趟看起來通過）。

### (R4) 第二個 0 的底：`Close1208` 的 **c05 head `floor_mean=0.0001`**
和 c11 torso 的 0 同一類，**而那兩趟沒有帧號可讀** ⇒ 兩格都標「借的」，用**有帧號的新一對**重量。那一對同時是 (R3) 那個代理的否證。

### (R5) 那台 KK 的包讀完了：**來源那一側真的沒有那兩家**
86 個 zipmod **全部讀得開**（另外 4 個讀不開的是我們自己的 `.ok_*` 快取）；`[xukmi][KK] Vanilla Plus v1.3.1` 宣告 15 支 shader、**有 `xukmi/HairPlus`、沒有 `HairPlusTess`**；**86 個 manifest 沒有任何一個宣告 `Az/...`**，`BepInEx/plugins` 下也沒有那兩家 ⇒ 和參考 log 的 `Could not load shader:xukmi/HairPlusTess` 一致。
⇒ **那四格（c05／c11 眼線 Az、c03 牙／犬齒 xukmi）的來源那一半定了：它載不進，所以它停在原 shader。** 我們這一半（`tree` 出口答什麼）要 A 線在 E 樹讀 —— 已派。
⇒ **而 KKUSS 那兩格（c03 眼線、c12 鞋子）是另一回事，自己一列**：它走 `kkuss` 出口、**既定排除項 ⇒ 換，與清單無關**，而參考那台也載不進 KKUSS ⇒ **一個寫死的排除項讓我們在來源載不進的情況下照樣換** ⇒ 修法的形狀和 12-02 那一刀（`me_shader_game_loads`：問這個安裝載不載得進）同一個，**而它今天不是一刀，是一列**。

### (R6) 單代資產的標記照辦
264-31 補記二的 Az 欄是在 **F 單代 `ok-extract` 的開卡閘門**上量的 ⇒ 標「舊程式」、整合後重量；`okcards_fallback`（head 回退）不在按代分叉那一族 ⇒ 標出來、不作廢。

### (R7) 收尾：中途停掉第一趟時腳本沒跑到還原那一步（已手動改回 `GameUserSettings.ini` 並照實報）
⇒ 那條「『記得還原』是一個會再犯的做法」補成第二次付錢：**開跑前先設成這一趟要的值**，而收尾的還原做成「不管成不成功都會跑」。遊戲目錄已還原、只停自己的 pid、slot 已釋放、ini hash 沒變。

## 一之三百五十三　**那個底的鍵釘住了：`GFrameCounter mod 8`，34/34 格乾淨分兩群；而「絕對帧號」被否** —— 兩格 0 的底換成量到的值，OFF 新基線出來了

B 線（`d3e18f73d`，F 樹本地未推；帳本 ERROR_LOG 264-33；`F:\OpenKoikatsu\Saved\Tests\Baseline1208off.tsv`）。
條件：`Bloom1208off` 與 `off2` 同一個建置的兩次啟動，基底加 `OK_NO_BLOOM=1`；兩趟 bloom 讀回 90/90 `override=True 0`、帧號 40/40 讀到、c06／c07 head 照舊 noshot ⇒ 34 格。

### (R1) 登記的否證跑完了，而它給出一個**鍵**，不只一個候選

- **mod8 相同的 6 格**（c02 full 7/7、c02 head 4/4、c03 head 2/2、c06 torso 1/1、c08 torso 4/4、c12 head 1/1）：`floor_mean` **全部 ≤0.0002**；
- **mod8 不同的 28 格**：0.0524～0.0674，**沒有例外** ⇒ **34/34 乾淨分成兩群**；
- **c06 torso 逐位元相同，而絕對帧號是 27889 對 28657** ⇒ **「同一帧」按登記被否**。
- 與 tonemapper 抖動按 8 帧循環相容 —— **那是推**；視圖的 `StateFrameIndex` 仍沒讀回。
- **而「近乎相同」不是逐位元相同**：那 6 格裡**只有 1 格**逐位元相同 ⇒ **判別那個簽名要用底的量級（≤0.0002 對 0.052～0.067），不要用「逐位元相同」** —— 後者更強也更罕見，拿它當判准會漏掉另外 5 格。
- 舊那兩格 0 的底回到群內：**c11 torso 0.0641（mod8 0/4）、c05 head 0.0594（7/4）** ⇒ **「借的」換成量到的值**（舊兩趟沒帧號，按規律幾乎一定是同 mod8）。
⇒ 做法進 AGENTS 並**取代**原來那句：**一對 A-vs-A 先看 mod8；相同 ⇒ 那一格不是底，要重拍到不同的 mod8**（腳本每張印 `mod8`，拍完當場分得開）。
⇒ 而這一條把「底 0.0000 是一個待查的簽名」**結掉**：不是檔名碰撞、不是渲染器決定的，**是一個鍵碰撞**，而那個鍵現在讀得回來。

### (R2) OFF 新基線
- **whole**：`d_hp` 0.005～2.07（最大 c07 full 2.07、c07 torso 1.71、c06 full 1.67、c08 full 1.66）；對位 ±1 的誤差棒**另列** 0.07～4.48，**沒有相加**（照裁）。
- **int**：`hp_off` 1.73～15.99、`d_hp` 0.013～0.97。
- **raw**：**OFF 比 ON 離參考更遠的有 29 格**（c01 full 32.13 對 27.63），更近的 5 格是 c06 full／torso、c08 full／torso、c12 head。B 線只報讀數、**不寫方向、不配機制** —— 對。
⇒ **而那正是「一個錯的值在補償一個同向的全域偏移」的形狀**（bloom 在 raw 上是 6～7 階的全畫面抬亮）⇒ 已進 AGENTS，**而不可以把 bloom 加回去**（參考那側一個後處理都沒有）；判別式是**那個偏移的符號**（我方整圖平均減參考整圖平均，ON／OFF 各一個，逐格），免費。
⇒ **兩欄分開寫**：`hp` 對全域偏移免疫 ⇒ **主線那一欄不受影響**；而 **`raw` 在被測成分本身是全域的時候按構造不可解讀**。

### (R3) 「記得還原」的第二次付錢落地了：`kk_reader_shots --root-after <目錄>`
開跑前就定好收尾還原成什麼；讀到的 before 已等於 `--game` 時印 WARN。反面測試：手動把 ini 改成 KK 再跑一張 ⇒ 印 WARN，收尾照樣還原成 `D:/KoikatuSunshinezz`。
**而它自己寫明那一刀的上界**：**一個從外面被殺的行程，還原邏輯本來就不會跑** ⇒ 現在的保護是「下一趟的 WARN ＋ `--root-after`」—— 殘餘有界、照記，不假裝關掉。
收尾：slot 已釋放、讀卡器 ini 是 `D:/KoikatuSunshinezz`、`DefaultGame.ini` hash 沒變、工作樹只剩原本就在的 build stamp 與 `UserData/`。

## 一之三百五十四　符號判別式做完了：**fg 的 OFF 34/34 為負 ⇒「我們的角色整體偏暗」立成一列**；而我派的那把尺少了範圍，B 線補上了

B 線（`b23c8c013`，F 樹本地未推；帳本 ERROR_LOG 264-34；`F:\OpenKoikatsu\Saved\Tests\Sign1208.tsv`）。

### (R1) 我那把尺少了範圍，而缺的那一半正好讓它測不到結論
我派的是「**我方整圖平均**減參考整圖平均的符號」—— 而**它被背景主導**：我們那塊背景板 OFF **逐格都是 +28.19**、ON 是 +34.0～34.2，**是常數**。
B 線改成兩個範圍：**fg**（兩側都是前景，用 OFF 對參考的輪廓位移）、**bg**（兩側都是背景，當對照）。
⇒ **fg 的 OFF：34/34 為負、−3.1～−36.2 ⇒ 照登記，偏移是真的 ⇒ 立一列「我們的角色整體偏暗」。**
⇒ **fg 的 ON：27 負、7 正**（c06 全部、c07 全部、c08 full／torso、c12 head）⇒ **bloom 的抬亮蓋過了那幾格的偏暗** —— 照裁，**不加回去**。
⇒ 已進 AGENTS：**一把尺的「範圍」和它的統計量是兩件事；派一個判別式要同時指定兩者**，而那塊背景板是**已知輸入** ⇒ 它正好是這把尺的對照（bg 是常數 ⇒ 尺沒壞；而 ON−OFF 那個常數差正是 bloom 在背景上的那一份）。

### (R2) 那兩群量級**我把它從雜項提成第一候選**，而前提要先驗
量級分兩群（**只列、沒配機制** —— 對）：**c06／c07／c08 是 −4～−9、c12 head −3**；**其餘卡 −13～−36**。
而 B 線自己指出它和 12-04 那組讀數對齊（**c06／c07／c08 的身體走 ForgeSkin，其餘卡的身體與臉是 KKUTS／KKUSS**），**並明寫沒拿它當成因**。
⇒ 照「一個被列進雜項的讀數，若它的量級正好能解釋症狀，它不是雜項、是第一候選」：**提上來**。
⇒ **而照同一條的反面**（「不要因為量級對得上就配一個機制」）：**先確認那兩個數量的是同一個量** —— 那組 shader 家族的讀數是**按卡**的，而這個偏移是**按格（視角）**的 ⇒ 要在**部件層**上並排才可比。

### (R3) 逐格成分表（OFF 基底，34 格）—— 這是結案條件的實際檢查清單
每格列 `hp OFF`／`hp ON`／`d_hp`／±1 誤差棒／底（**同 mod8 的 6 格標「不是底」**）／fg 偏移 ＋ 成分代號。
成分代號**每項帶落點與「在哪個組態下未匹配」**：**A** 臉合成（legacy、sRGB 位元組上算、遮罩最近鄰；只標 full 與 head）、**D** 整體偏暗、**E** 貼地（c06／c07）、**F** `_NormalMapDetail`（c10 確定、c01 標 `?`）、**J** c08 臉的 ME MainTex、**K** 鎖骨帶（c02／c04 torso）、**M** 照卡片換了 ME shader 的部件（c03／c05／c09／c11／c12）。
每一格都有的三項單獨列：**AA ＋ 超採樣**（band）、**mod8 抖動**（底）、**對位**。只在產品組態開著的分開列：**bloom／LUT／主光／ambientshadow／SH**。
讀法：**34/34 格仍然開著**；而**只有 c02／c04 的 full／head 四格除了 D 與 A 沒有別的成分** ⇒ **把 D 拆開之後最先可能結的就是那四格**。
⇒ 一個要補的欄（不急，等某一格的結案依賴它再補）：**M 是按卡標的，那個部件在那個視角看不看得到沒核** —— 照「一個 shader 的名字不等於它掛在哪個部件上」，看不到 ⇒ 那一格的 M 要畫掉。

### (R4) 裁：**接著把 D 拆到部件層**（身體／臉／衣服各自的 fg 偏移，分開 ForgeSkin 與 KKUTS）
登記兩支：**按家族分開 ⇒ D 拆成兩列具名的**（而那同時把 (R2) 那個第一候選釘住或殺掉）；**不分開 ⇒ 那個分群不是 shader 家族**，D 仍是一列而它的成因未知。
要求：**同一把尺**（同一個對位位移、同一個 fg∩fg 遮罩）才可比；而**部件遮罩用部件身分取**（讀卡器同一次啟動逐個 `HideParts` 再拍，負控是藏一個不存在的名字）——不要用座標畫框。

## 一之三百五十五　A 線：**兩支都答「不換」⇒ 那四格整合之後對得上，而對上的理由正是那份兩代清單**；而兩支的餘量不一樣，`Az/...` 只關了一道

A 線（`dc31beef5`，38/0，純讀、沒碰程式、未推）。**第四類偵測先前已落地**（`7e050238f`）—— 我那句優先序和它的回報交錯了。

### (R1) 逐個出口寫出來了（E 樹，行號今天的）
`memo-hit`（標籤在呼叫**前**設，命中就留著）→ **清單解析得到**（KK 那份 23 條，全是 `Shader Forge/*`）⇒ 既不是 `no-list` 也不是 `in-list` → `is_kkuss_shader`／`is_kkuts_shader` 都是**完全相等的列舉**（`lib.rs:291`／`:320`）⇒ 不中 → `:553` 的 `xukmi-standin` 要「`xukmi/` 開頭 **且**（family 含 `main_item_studio` 或 `xukmi_forge_stand_in` 非 `None`）」，而 `shader_family("xukmi/HairPlusTess")` ＝ **`shader forge/hair_plus_tess`**（小寫後以 `tess` 結尾 ⇒ **不觸發剝 `plus`**），`xukmi_forge_stand_in` 只認 `main_alpha`／`main_opaque` ⇒ `None` ⇒ 不中 → `ME_SHADER_HELD` 空 → `card-answer`／`unanswered` 只在有卡片答案表時問（錄製開卡沒有）→ **`why=tree`** → `in_tree`：`me_shader_game_loads` 找不到任何 archive 註冊這個名字 ⇒ `regs.is_empty()` ⇒ 回 `None` ⇒ `== Some(false)` 為假 ⇒ **不走 `tree-game-loads-false`** → manifest 回圈找不到 ⇒ **`why=tree-no-usable-registration` ⇒ `(false, None)`**（重複呼叫印 `tree-cached`）。
⇒ **那四格（c05／c11 眼線、c03 牙／犬齒）整合之後對得上參考** —— 而對上的理由是那份兩代清單：**在它之前 KK 根拿不到清單 ⇒ 走 `no-list` 那個「接受任何名字」的出口 ⇒ 換；有了它 ⇒ 落到 `tree` ⇒ 不換。**

### (R2) 而這一讀真正的產出：**兩支的餘量不一樣**
`:623-625` 的 `usable` 對 **`xukmi/*` 除了 `MainItemPlus` 一律 `false`** ⇒ **`HairPlusTess` 關了兩道**（沒註冊，就算註冊了也會被那一行拒掉）。
而 **`Az/StandardAlphaAlt` 不是 `xukmi/` 開頭** ⇒ 走 `shader_bundle_has_legacy_dxbc` ⇒ **在一個真的註冊了 `Az/...` 且帶 legacy DXBC 的安裝上，它會走 `tree-usable` ⇒ 換** —— 12-02 那一刀同一個形狀，**只關了一道**。
⇒ 而**這棵樹上 `[Acezen][KKS] Az.Shader.*` 是裝著的**，它有沒有一個 MaterialEditor manifest 區段註冊 `Az/...` **沒讀** ⇒ 那一格開著，**分母是這棵樹**；而 **B 線那台 KK 上那個包不存在 ⇒ 那四格的結論不受它影響**。
⇒ A 線明寫兩句要分開（**在包不存在的安裝上不換＝量到的／`Az/...` 在包存在的安裝上會不會換＝沒讀**）—— 對：**合成一句會把一條潛伏說沒了**。
⇒ 裁：**核准它那一次純讀**（這棵樹的 `[Acezen][KKS]` 有沒有註冊 `Az/...`），它把那條潛伏的分母關掉。

## 一之三百五十六　e-painpoints：E2a 落地並在真的 Studio 走過一遍 —— 而**兩道全綠的守門碰不到輸入的那一跳**

e-painpoints（`a28c4a84f` 面板 ＋ 四道守門、`f42ffd0fd` 帳上兩條）。畫面四步各走過一次：讀 1887 列 → 掛點改「帽子」→ 套用（**貓耳真的搬到帽子**）→ 清掉還原（貓耳回來）。驗證取自同一趟綠的建置：editor exit 0／13 action(s)／Link `.lib`＋`.dll`；game Development exit 0／12 action(s)／`[11/12] Link OpenKoikatsu.exe`；automation `OpenKoikatsu.Studio.Appearance` **8/8 `Result={Success}`**。

### (R1) 那兩道守門綠，而第一次按下去就失敗
`AppearanceEditsMerge`（純函數）＋ `AppearanceEditsAreStagedOnly`（源碼掃描）**兩道都綠**，而按下去是「讀飾品欄位失敗：系統找不到指定的路徑。(os error 3)」—— **場景存的卡片路徑可以是相對專案的**，每個消費者自己解析（`OKSceneActor.cpp:240` 的 `CardPath` 是檔案內靜態、面板拿不到，**而面板自己已經這樣寫過兩次**）⇒ 補第三道 `AppearanceCardPathIsResolved`。
⇒ 已進 AGENTS：**一個 op 的輸入是一個要解析的外部參照時，要有一道守門落在「解析」那一跳**；而同一個解析寫過兩次以上，就是一個共用解析點該出現的訊號。

### (R2) 而同一趟量到第二條：**「0.0 秒」是一個預設值，不是讀數**
`elapsed_seconds` 是 **CLI 的 `main` 加的**（`bin/ok-appearance.rs:28-29`）⇒ **走 FFI 它根本不存在** ⇒ `TryGetNumberField` 留下 0 ⇒ 頁面印一個看起來像讀數的 0.0；同族的還有**報告本身** —— FFI 在 `ffi.rs:207` 用 `?` 直接回去、**一個字都不寫**，而 CLI 的 `main` 會寫一份 `valid:false` ⇒ **「`Report` 欄是空的」＝報告從來沒被寫出來**。
⇒ 已進 AGENTS（和「一行 log 的某個欄位可能是呼叫點傳進來的常數」**互為反面**）；修法是**在消費者自己量**（面板兩端 ⇒ **4.37 秒／1887 列**，對照 CLI 冷 18.956／暖 ~7），守門兩臂都響。
⇒ 而它自己留了一格開著：**「`annotate` 在行程內是不是只付一次」只量過一次** —— 照記。

### (R3) E2b「換件」缺的是一個新的 op，不是遊戲目錄
`accessory_ops::NAMES` 今天只有 `accessory_transfer`／`accessory_copy`；要在 `appearance/ops.rs` 走 `super::patch(...)`，**而那條需要目錄、因此需要遊戲目錄** —— 兩件分開寫。

## 一之三百五十七　Acezen 那一讀：**「有」那一支成立 ⇒ 一條現行缺陷（分母＝這棵樹）**；而機制比那一支更要緊 —— **讓我們換的那一份位元，正是這座安裝永遠不會載入的那一份**

A 線（`f0a24fcfa`，只動 `Docs/ERROR_LOG.md` 79 行，**沒有改任何程式**）。

### (R1) 登記的「有」那一支成立
六個 `[Acezen] Az.Shader.*` **每一個都有 `<MaterialEditor>` 區段**（不是 `KK_MaterialEditor`）：Standard v5.6.0 註冊 12 支、**StandardMigrationToV5 v0.0.0 註冊 3 支（含 `Az/StandardAlphaAlt`）**、Unlit v2.1.0 註冊 7 支，KK 與 KKS 各一份 ⇒ **22 個名字每一個被註冊兩次**。
而它**沒有停在「註冊存在」**（照「註冊存在 ≠ 會換」）⇒ 用樹裡既有的 `#[ignore]` 診斷 `me_shader_table_vs_game`（**不是新落的刀**）量第二句：**`Az/StandardAlphaAlt` 與 `Az/StandardAlpha` 在這棵樹上 `ours=true` ⇒ 換** ⇒ **一條現行缺陷，分母是這棵樹**，修法另排。

### (R2) 而機制一起量到了，它比那一支更要緊
`me_shader_registration_in_tree`（`accessories.rs:611`）走 `me_manifest_sections` 的每一個 archive，**而那份清單只按區段標籤挑、沒有 `<game>` 那一欄**（`:745-757`）⇒ 一個 Sideloader **永遠不會載入**的 KK-only archive，它的區段照樣在清單裡。
兩份的 bundle **路徑逐字相同、位元不同**（KK **4,427,176** 對 KKS **1,127,167**，3.9 倍，**兩份都住在名字寫著 KK 的同一個目錄裡**）；清單順序 KKS 先、KK 後，而 KKS 那一份 `legacy_dxbc=false` 不 usable、回圈繼續 ⇒ **KK 那一份把它變成 `true`**
⇒ **讓我們換的那一份位元，正是這座安裝永遠不會載入的那一份**；而 **`_rimV`（`:628`）也從它讀**。
⇒ **兩件分開：結果（換）可能恰好對，而身分是錯的。** 已進 AGENTS，**並寫明它和第四類（索引沒有 `<game>` 欄）同一個根 ⇒ 補那一維會同時關掉兩列。**

### (R3) 再往外一層（按構造、分母未量）
`shader_bundle_has_legacy_dxbc` 問的是**非嵌套**那種 blob ⇒ 只對 2019 之前的 bundle 為真（四個區段逐一吻合：`5.6.2f1` true、`2019.4.9f1` false）⇒ **在 KKS 安裝上唯一能滿足 `usable` 的就是 KK 時代的那一份**；反面是 **一個只有 KKS 版的 ME shader，我們按構造一律答「不換」**。
⇒ 已進 AGENTS（**一個謂詞的真假由資產年代決定時，要問那個年代之外的整個族群得到什麼答案，而分母要量**）。

### (R4) 不對稱從讀程式升級成量到
`xukmi/HairPlusTess` 的 KK 副本**也是** `legacy_dxbc=true` 而 `ours=false` ⇒ **攔住它的是 `:625` 的 `starts_with("xukmi/")`，不是「沒有可用的註冊」** —— 兩個理由在 `ours=false` 這個讀數上長得一模一樣。

### (R5) 範圍三句與一句分寸
範圍：**這是這棵樹（KKS）的讀數**／**那四格的結論不受影響**（B 線那台 KK 沒有任何 manifest 宣告 `Az/...`，Vanilla Plus v1.3.1 不宣告 `HairPlusTess`）／**註冊與否是逐安裝的**（`HairPlusTess` 在這棵樹上 v1.7.2 被註冊、三個區段）。
分寸：那個診斷的 **`game=` 欄不是讀數**（它自己寫的 TSV 第二欄）⇒ `TOTAL same=2 differ=2` 跟著不可讀；可讀的是 `ours=`／`legacy_dxbc=`／`dxbc=`／`unity=`／`zip=`。而它那四行填充**順手當了控制**：`Az/Standard` 沒有人註冊 ⇒ 0 區段、`ours=false` ⇒ **「沒人註冊」與「註冊了而不 usable」在這份輸出上分得開。**

### (R6) 101 張那一件已經報過（`7e050238f` 的帳本那一則）
101/101 `replay=1`、`unread=guids`、`rows=none`、相異行型只有一種，採集端 0 條漏掉的 stderr；**帶遊戲那一側同趟一張原作卡是 `guids=26 same=1 universal=25`** ⇒ 兩種開卡分開報，照裁。

## 一之三百五十八　e-painpoints：**E2b 不必要遊戲目錄**；而 `annotate` 那一格跨次數量到了（4.48 → 2.72 秒）

e-painpoints（`947df70fb`、`3f273f189`，**都只動文檔**；E2b 的 op 還沒落刀）。
- **E2b 那一問答掉了，而答案是「它根本不必要目錄」**：既有的 `accessory_transfer`／`accessory_copy` 是**卡內搬運**，連 sideloader 的 resolve 列一起原樣搬（`accessory_ops.rs:1-14`、`:56`）⇒ 一個字都不問目錄；「換件」要的是**把五個欄位寫進 op**。
⇒ 那正是「落刀前先答『這個修法需要的資料存在嗎』」的收穫：**答案把那一刀的形狀換掉了**（從「需要目錄」變成「加五個欄位」）。
- **`annotate` 那一格跨次數量到**：同一張卡 **4.48 → 2.72 秒** ⇒ **它不是只付一次**（會掉但不會消失）⇒ 那一格從「只量過一次」升級成一個帶數字的讀數，而「只付一次」那個說法**被否證**。
- §J 的 #4 那一列已刷新。

## 一之三百五十九　**那份三欄表一直在樹上（`§J`，L2443）—— 我要了兩次**；而我把 `annotate` 那一格的狀態判錯了：**4.48 → 2.72 既不否證也不證實「只付一次」**

e-painpoints（`947df70fb`、`3f273f189`，都只動文檔）。

### (R1) 我這一條付第三次，而這一次它住在**第三份文檔**裡
那份九條三欄表在 `Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md` **§J，L2443 起**，而且**同一天剛被刷新過一列**；子線的回答是「搜 `§J` 或 `三欄` 就命中，原文貼在下面，你不必開檔」。
⇒ 我那條規矩寫的是「在帳本與 `Docs/ERROR_LOG.md` 各搜一次」—— **而落點是三處**：還有**那條線自己的計畫文檔**。已就地補進 AGENTS。
⇒ **要一份已經存在的表，成本是一次 grep；而要它兩次，成本是子線一趟。**

### (R2) 表本身（照抄，供排序用）
已落地：**#1** 裝 mod 要開關遊戲（D1 `c91485325`／D2 `76a575a21`，Rust 7 ＋ UE 3，反面五條臂逐條跑過）、**#4** 工作室控制飾品（E1 `a0c481c64`、洩漏 `8d7e5fd94`＋`53d903b4e`、**E2a `3079a5ed5`＋`a28c4a84f`**；UE 4＋4 ＋ §E.4 幾何平均門檻；Rust 一條去重測試；**E2b 未做**、E3 是有文件的產品決定）、**#5** 碰撞可視化（四筆；逐條 `EXIT=101` 讀過輸出）、**#9** 濾鏡可選（五筆；UE 7 條；三條臂、`FilterLut` 兩條各守一半）。
未開工：**#2**（判「不做，只補一條守門」`1e228cb80`）、**#3**（我們沒有這個動作）、**#6** 舌頭骨（**那一格「舌頭網格頂點權重掛哪幾根骨」仍未讀，而它決定做不做**）、**#7**（計畫說是一支 `continue`）、**#8**（8a／8b／8c 三件）。
⇒ **而那第三欄（「在真套件上跑過沒有」）對 #1 與 #9 是「不可做」**：這棵樹 `Saved/StudioRelease` 下 **0 個 `.exe`、0 個 `PACKAGE.json`** ⇒ 要可填得先**打一次完整的包（cook ＋ UAT）**，那是一刀、要排。
⇒ **裁：現在不排它。** 照「在它之前不要把一條新的 smoke 斷言算進『走過一輪』」—— 那一欄留「不可做」，而**等那一批 smoke 斷言夠一次打包的本錢再排**（今天那一批 ＝ #1 ＋ #9）。

### (R3) 我把 `annotate` 那一格判錯了，而子線的更正是對的
我寫「4.48 → 2.72 ⇒ 『只付一次』**被否證**」。
**而「只付一次」預測的正是這個形狀**（第二趟便宜 annotate 那一份，不是掉到 0 —— 讀卡、解析、properties 每一趟都要付）；**而它也不證實** —— CLI 的 annotate 差是 **~6.6 秒**，而這裡整趟第一次才 **4.48 秒** ⇒ 要嘛它在行程內遠比 6.6 秒便宜，要嘛它還在付，**這一趟分不開**（沒有一條只擾動 `annotate` 的臂，而 OS 檔案快取在同一個區間裡）。
⇒ 狀態改成「**第二趟便宜 1.76 秒（同卡、同 1887 列），成因未分**」。已進 AGENTS：**「只付一次」要寫成一個帶數字的預測／要把一個差歸給某一項需要一條只擾動那一項的臂／跨行程那個數字和行程內整趟量的不是同一個量**（而兩個數字擺在一起**看起來正像一個矛盾**）。
⇒ 分得開它的臂子線已經寫好、**免費但要一次啟動**：`OK_GAME_ROOT` 指到一個不存在的路徑讓同一個行程走**空 root**（`AppearanceGameRoot()` 要 `<root>/mods` 在才算），兩組各讀兩次 ⇒ 帶 root 與空 root 的差＝它在行程內的份，兩次之差＝它付幾次。而「再跨第 3、4 次」只能說「還在掉還是收斂」，**分不開是誰在掉**。

### (R4) E2b 開始落（照裁：五個欄位逐個寫出它從哪裡來；守門要有一道落在**解析那一跳**）

## 一之三百六十　D 拆完了：**身體那一項按家族分開、差一個數量級（KKUTS −32.7 對 ForgeSkin −3.3），而臉與頭髮不分家族** ⇒ D 拆成 D1～D4；而兩個**符號相反**的離群值抽出來各自一列

B 線（`f33b6385a`，F 樹本地未推；帳本 ERROR_LOG 264-35；`F:\OpenKoikatsu\Saved\Tests\Parts1208.tsv`／`Parts1208`／`Parts1208dump`）。

### (R1) 拍法與同一把尺（照裁，逐條都做了）
合成基底 OFF；同一次啟動每格拍 7 張（基底 → **neg（不存在的名字）** → body（`o_body_a`）→ +face → +hair → +clothes → **reset（不存在的名字）**，累加 `ok.Debug.HideParts`）；部件名單取自同一基底的 `DumpParts live`，**每張卡用自己的 live actor**；分三趟各 4 張卡、各自 claim／release、都用 `--root-after`。
**同一把尺**：部件像素＝藏掉那一組時變化的前景像素（**按身分取，沒用座標畫框**）、每格一個位移、範圍 fg∩fg 與 264-34 同一定義、tile 網格同一套。
**校準**：各部件加總的 `all` 和 264-34 的 fg 偏移**逐格對上**（c01 full −30.78 對 −30.76）。**負控**：neg 改動 ≤59 像素、reset ≤17（每張 1.6M）。**正控**：body 組每一格都抓到像素。

### (R2) 讀數與判（照登記的兩支：body 分開 ⇒ D 拆成具名的幾列）
- **body**：KKUTS 身體的卡 **27 格 −38.4～−10.3（中位數 −32.7）**；ForgeSkin 的 c06／c08 共 **5 格 −4.6～−1.5（中位數 −3.3）** ⇒ **差一個數量級**。
- **face**：KKUTS 卡 −8.0／ForgeSkin 卡 −8.9 ⇒ **不分**。**hair**（兩群都是 ForgeHair）：−14.9 對 −17.2 ⇒ **不分**。**clothes**（Forge\*）：c12 與 c08 都 −6～−8。
⇒ **D1 KKUTS 身體偏暗（−10～−38）／D2 頭髮偏暗（ForgeHair，所有卡，約 −15）／D3 臉偏暗（兩個家族都有，約 −8）／D4 衣服（約 −6）。**
⇒ 而 264-34 那個「按卡分兩群」**幾乎全是 D1**（身體佔前景像素的大頭）；旁證是 **c12 head 的身體只有 4400 像素、大頭是衣服 ⇒ 那一格只有 −3.1**。
⇒ **前提部分驗了**（這次是**部件層逐格並排**，所以和家族那組讀數可比）；**而沒釘住的是家族與卡仍然混在一起**（ForgeSkin 有效只有兩張，膚色、參數也不同）⇒ **「D1 由 KKUTS 那條路產生」是第一候選、沒釘住** —— 那個分寸對。

### (R3) 裁：要釘住就在同一張卡上只換身體的家族，而**先讀有沒有現成的開關，不要先做一個**
已知的那一個**不是它**：`OK_KKUTS_DEBUG`／`OKKKUTSDebugParent`（`KKRuntimeSharedMaterial.cpp:523-542`）**只替換 `M_KKUTS` 的 parent**（帳上記過它碰不到 `KKUTSItem`）—— 而**替換 parent 不等於換家族**：程式／槽表沒換，那量到的是另一件事。
⇒ 先讀兩處再決定：**配方選擇那一跳**（`:232` 按 `AdditionalShader` 挑 `KoikanoSkin` 那一族的那個映射）與 **ME shader 那條路**（卡片的 `MaterialShaderList` ⇒ 我們換不換）。
⇒ 沒有現成的 ⇒ **可以做一個臂**（環境變數閘、**預設關**，照「搬對照、不要改產品」），而它要：**活性＝讀回那個 body 物件實際拿到的配方名**（不是讀回那個環境變數）；**正控＝在一張 ForgeSkin 卡上強制成 KKUTS，它的 body 偏移要從 ~−3 走到 D1 那一帶**。
⇒ 登記兩支：**換了家族而偏移跟著走 ⇒ D1 釘在 KKUTS 那條路上**；**不跟著走 ⇒ 那是卡的事（膚色／參數），D1 要改名**。

### (R4) 兩個**符號相反**的離群值抽出來各自一列（已進 AGENTS）
- **c09 face +31～+35（三格都是，唯一明顯偏亮的臉）** —— 而 D3 是「約 −8」⇒ **這不是散布，是符號相反** ⇒ 一列。
- **c12 hair +19～+25**，而它的頭髮和別卡**同名** ⇒ 一列。
⇒ 兩列的第一問都不是「為什麼比較亮」，是**「這張卡在這個部件上有什麼是別卡沒有的」**（ME 條目、覆寫、另一支配方）—— **一次純讀**，排在 (R3) 之前（它更便宜）。
其餘只列：**c10 rest −65～−74**（3.5k～14.7k 像素，比別卡 rest 大一個量級，**內容沒核** ⇒ 一讀）、**c03 face −4～+1**（在 KKUTS 卡裡偏亮）。
**c07 排除是對的**：對位本來就是大成分（iou .81、dy −126），body 只有 1.4k／9.7k 像素、face +42～+53 ⇒ **位移沒對上，部件讀數不可用**。

### (R5) 收尾
三趟遊戲目錄都還原成 `D:/KoikatuSunshinezz`、ini hash 沒變、slot 已釋放。

## 一之三百六十一　**那個家族開關不必做了 —— 參考那側 9 張卡的身體與臉本來就是 KKUTS**，而對照（c08）現成 ⇒ **D1 當場釘住**；兩個離群值各有一個名字

B 線（`f166cc7c9`，更正在 `5ba5dc2b6`；F 樹本地未推；帳本 ERROR_LOG 264-36）。**全部純讀，沒開讀卡器、沒拿 slot。**

### (R1) 我核准的那個臂不必做，而理由是一筆純讀
參考 `parts.tsv` 的身體與臉 shader：**c01～c05、c09～c12 兩側都是 KKUTS**；**c07／c08 兩側都是 `main_skin`**；**c06 參考 `KKUTSitem`／我們 ForgeSkin**。
⇒ **D1 不是家族不同**：9 張卡兩側都是 KKUTS 而我們暗 −10～−38；**而對照正好現成 —— c08（兩側都是 `main_skin`）只有 −1.5～−4.6** ⇒ **D1 釘在「我們的 KKUTS 那條路」上，一個臂都不必做。**
⇒ 而**若真做了那個臂，量到的會是「我們的 ForgeSkin 對原作的 KKUTS」—— 一個新的不匹配**。已進 AGENTS：**做一個「換掉我們這側某個成分」的臂之前，先讀參考那一側的那個成分是什麼**（這是「搬對照、不要改產品」的鏡像：那裡是改產品去遷就量測，這裡是憑空加一個成分），而**對照常常已經在那張表裡**。
⇒ 它也把我點名的那三處讀完了：`OK_KKUTS_DEBUG`／`PATCH` 只改程式不換配方、`OK_ME_SHADER_LOADS=0` 只關「裝得進嗎」那一問、`:232` **沒有任何環境變數介入** ⇒ 現成的裡面沒有。

### (R2) c09 face +31～+35 ⇒ **參考那一側的污損** ⇒ 排除項
參考 c09 兩眼周圍各有一塊實心黑框，我們沒有；而帳上 **13934 行**已把 c07／c09／c10 的眼部整塊遮蓋歸入「污損不複製」、**17745 行**也記過 c09 head 被它污染 ⇒ **按既有裁決是排除項** ⇒ 那三格標「被參考污損污染」、**不進 D3 的統計**。
⇒ 這同時是我新加那條規矩的一個延伸：**符號相反的離群值的第一問「這張卡有什麼別卡沒有的」，答案可以在參考那一側。**

### (R3) c12 hair +19～+25 ⇒ **我們黑髮上多一層淺藍光澤**（觀察；值未讀）
兩側是同一組網格（`cf_hair_idol_b_00..04`、`main_hair` 對 ForgeHair）；參考的頭髮近乎純黑，而我們的黑髮上有淺藍光澤／邊光。**別卡是棕髮，那一層被暗部的差蓋過去；黑髮上它就成了主項。**
⇒ 這是觀察 —— **光澤的值（cat 433 的顏色、強度）沒讀** ⇒ 下一步就是那一讀。
⇒ 同一對圖順帶兩件，各自一列、未量：**參考 c12 有灰色粗眉（帶藍）而我們看不到眉毛**；**我們鼻梁有一條灰色竖帶而參考沒有**。

### (R4) c10 rest −65～−74 ⇒ **一層沒有標籤的膚色繪製物**（推）
藏掉四組之後都沒變的前景：head 視角 **19361 像素**、集中在肩臂（y 800～1000）、平均 RGB **(165,136,124)**，而 c01 只有 2814；並排看我們的肩臂有棕色斑駁、參考光滑。
⇒ **而 `HideParts`／`DumpParts` 只認帶 `OKPart` 標籤的部件 ⇒ 它在兩個工具裡都看不見** ⇒ 已進 AGENTS：**那一族的量測要永遠留一個 `rest` 並印它的像素數**（它是那兩個工具盲區唯一的窗口），而一張卡的 `rest` 比別卡大一個量級**就是一個沒標籤的東西在畫面上**。
是不是 c10 的 `cf_m_bodytights.003`／`air_D` **沒核** —— 要核得**列出那個 actor 的全部 primitive**（不經標籤，一個小工具）。

### (R5) c06 是新的一列：**參考 `KKUTSitem`／我們 ForgeSkin**，而它自己更正了初稿
初稿寫「我們沒有 `KKUTSitem` 配方」是**錯的** —— `KKRuntimeSharedMaterial.cpp:275` 有映射、綁定表也在；**缺的是上游沒把這個名字交下來，Rust 側對這個 ME 切換答了「不換」**，而**哪個出口答的沒讀**，候選正是 A 線在 E 樹讀過的 `tree`／`no-list` 閘門。
⇒ 亮度影響小（−2～−3）⇒ **它是「配方沒對上」那一列，不是 D1 的一部分。**

### (R6) 裁：D1 的下一步＝**c01 身體兩側逐項對 KKUTS 的 uniform**，而範圍這樣定
- **範圍＝那支 KKUTS 程式真的取樣的 uniform**（不是所有綁進去的鍵）—— **一個沒有任何 uniform 表讀的鍵按構造不可能是成因**，那是免費的縮小。
- **三欄**：我們的鍵／值、**參考那一側那個鍵的原文拼法**、**驅動它的 keyword 狀態**（keyword 和 uniform 擺同一張表）。
- **報一個分母**：兩側的鍵名裡有幾對**只差大小寫**（而比法要寫明：我們的 UE 把值放進不分大小寫的 `TMap` ⇒ 「不分大小寫」描述我們實際送了什麼，「分大小寫」描述原作那支 shader 會不會讀到它 —— **兩個問題都要記**）。
- **值要帶空間**：型別與 `[Gamma]` 標記**從宣告讀**（`_CustomAmbient` 那一筆咬過一次：宣告 0.6667 在我們管線裡會變 0.40198）。
- **已經由合成基底匹配的那幾項（`_ambientshadowG`、主光）照樣讀回來當前提檢查**（264-15／17／18 已匹配）—— 逐成分驗，不逐欄驗。

## 一之三百六十二　**我指的那個對照在 uniform 這個量上按構造是空的** —— c08 兩側都沒有 KKUTS uniform ⇒ 對照要跟著量走；而宣告層的大小寫那一問**整個收到我方**

B 線的中間讀數（一之三百六十一 (6) 的前置；參考那一趟還沒跑，時間窗已報：`F:/Koikatsu/Koikatsu1/Koikatu` CharaStudio，約 15 分鐘，只讀，runner 跑前備份 BepInEx config／plugins、跑後逐字比）。

### (R1) ①宣告層的大小寫：**那一問的跨側那一半關掉了**
141 個 uniform 裡 **95 個與屬性表逐字同名**、**0 個只差大小寫**、**46 個是全域／`_ST`／引擎值**（`95 + 46 = 141` 對上，分組和＝獨立數到的總數）；**uniform 表內、屬性表內的大小寫對都是 0**。
⇒ 所以那個分母（「這張表有幾列可疑」）在宣告層是 **0** ⇒ **剩下的只有我方**：`FindValue` 的 lowercase 回退從卡片 key 取值。
⇒ 它要加一個臨時 log（`OK_UNIFORM_SOURCE`，**不提交**）才量得到 —— 照「先補儀器，再談分母」。而那一行要印三樣：**卡片怎麼拼的那個 key／查找問的那個 key／值最後從哪一個來的**（`_LineColor` 對 `_linecolor` 那一筆就是這樣咬人的），而**呼叫點補的值要印 `(const)`**。

### (R2) ②**我那個對照在這個量上是空的** —— 同一條規矩當天付第二次
c08 當 D1 的對照是**對的**，因為那個量是**亮度偏移**（兩側同家族 ⇒ −1.5～−4.6）；而我把它一併寫成 **uniform 並排**的對照 ⇒ **我方 c08 身體是 ForgeSkin、參考是 `main_skin`，兩側都沒有 KKUTS uniform** ⇒ **對 KKUTS 專有的鍵按構造是空的**。
⇒ 已進 AGENTS（接在「一張對照卡的有效性是對那一次比較說的」底下）：**一個對照要跟著「量」走，不是跟著「那一刀」走**；一張對照**只在它實際持有那個量的那幾個鍵上有效**。
⇒ **c08 仍然有效的範圍**＝兩個家族共讀的鍵（光、SH、`_ambientshadowG` 那一類）—— 而那正好是我列的**前提檢查**那一組 ⇒ 那一半照原樣做。

### (R3) 裁：缺的那一半另加一張，而**同家族、偏移最小的那一張**
取 `Parts1208.tsv` 裡 **KKUTS body 偏移絕對值最小的那一格的卡（−10.3）**，和 c01（≈中位數／最大那一端）並排。
⇒ 它答的是**「哪幾個差異跟著量級走」**：值在兩張 KKUTS 卡上相同的鍵**解釋不了 −10.3 對 −38 的散布**，而它仍可能解釋**共同的那一份偏移** ⇒ 兩類分開報。
⇒ 它**不乾淨**（同家族的卡膚色與參數也不同）⇒ 每一張對照旁邊寫**它答哪一問**，不要只寫「對照」：
```
c08            ⇒ 兩家族共讀的鍵（前提檢查：光、SH、_ambientshadowG）
c01 對 最小那張 ⇒ 跟著量級走 vs 共同偏移（兩類分開）
任一張         ⇒ 都不答「這個鍵是不是成因」（那要一條值的臂）
```
⇒ 成本：同一趟多一張卡、同一組開關 ⇒ 核准，照這個範圍做；那張卡的卡號在報告裡寫出來（不要寫「最小那張」）。

### (R4) 那一趟的收尾照既有規矩
跑前先把那一趟要的值設上（不依賴上一趟有還原）、收尾的還原**不管成不成功都要跑**；備份是**檔案複製**不是記憶體快照；跑後逐字比的結果寫進輸出資料夾。

## 一之三百六十三　c06 的出口是 **`kkuts`** —— **我派下去的兩個候選與「這是整合」一次全錯**（它們都在一個更早的 early return 下游）；而順帶量到 **(R2) 那一維已經在，只是第二個消費者沒套上**

A 線（`d71bfa95b`，只動 `Docs/ERROR_LOG.md` 60 行；E 樹本地未推）。**純讀，儀器早就有（`OK_ME_LOADS_TRACE`），一行都沒補。**
**範圍**：那張卡與那座 KK 安裝**都不在這棵樹上**（12 張 KK 卡在 F 那一側，這台 `UserData\chara` 0 個檔）⇒ **它量不到 c06 自己那一行**；能量的是那個**名字**走哪一個出口。

### (R1) 出口是 `kkuts`，而我三個主張一次全錯
`KKUTSitem` 在 **`is_kkuts_shader` 的完全相等列舉**裡（`lib.rs:291-297`，十個名字含 `kkutsitem`），而那個分支（`accessories.rs:537`）**坐在清單檢查之後、`tree` 之前** ⇒ **它永遠到不了 `no-list`，也到不了 `tree`** ⇒ 和那份兩代清單（`6ac052473`／`296ae12de`）無關 ⇒ **不是整合、不是一刀。**
這棵樹上量到的（`OK_ME_LOADS_TRACE=1`）：
```
KKUTSitem:    registrations=[("KKSUTS",…[nHaruka] KKSUTS v2.2), ("KKUTS",…[Pizdatyi] KKUTS 2.5.1B)]
KKUTSclothes: registrations=[("KKSUTS",…[nHaruka] KKSUTS v2.2)]
```
兩個 guid 都活下來（`[Pizdatyi] KKUTS 2.5.1B` 的 `<game>` **是空的** ⇒ 任何遊戲 ⇒ 不跳過），兩份把同一個名字註冊在**同一個 bundle 路徑**（`chara/kkutsitem.unity3d`，`5.6.2f1` 對 `2019.4.9f1`）⇒ `:725-727` 命中 ⇒ **`Some(false)`** ⇒ `:548` 回 `(false, None)` ⇒ **`why=kkuts`**（`ours=false` 量到了；`:544` 的卡片答案與 `:546` 的 okstrict 這一趟都不適用 ⇒ `:548` 是唯一那條路）。對照 `KKUTSclothes` 只有一個註冊 ⇒ `Some(true)`，和既有守門一致。
⇒ 已進 AGENTS（接在那條清單閘門規矩底下，**同一天第三次**）：**派一個「哪一個出口答的」之前，先讀那個名字在出口順序裡的位置** —— 那幾個完全相等的列舉坐在清單與 `tree` 之前，**名字在列舉裡 ⇒ 它按構造到不了後面任何一個出口**，一次 grep。而**協調者寫進派工的候選是一個未經量測的假設，而它讀起來像一條線索**。
⇒ **歸屬分兩句**（它的形式照抄進規矩）：**①出口是 `kkuts`，判它的是 `me_shader_game_loads`，按構造對任何樹成立**；**②那座 KK 安裝上它答什麼只有 F 那一側量得到** —— 同一個儀器，讀 `KKUTSitem` 的 `registrations=[...]`；**而那一側更容易答 `Some(false)`**，因為 `:676` 的 `skipped` 是 `!kk && …` ⇒ **`kk=true` 時一個都不跳過**，連只宣告 KKS 的 archive 也算進去。

### (R2) 那一維**已經在**，只是第二個消費者沒套上 ⇒ A 層的成本整個換掉
`me_shader_game_loads` 的 `:673-676` **已經有 `<game>` 那一維**（注解逐字寫著 PlatformNotSupportedException），而 `me_shader_registration_in_tree` 的 `usable` 回圈（`:611`）走**同一份** `me_manifest_sections`、**沒有那一維**：
```
Az/StandardAlphaAlt / Az/StandardSkin
  game_loads 的 registrations：只有 [Acezen][KKS]        ← KK 那一份被跳過了
  in_tree 的 usable 回圈：兩個區段都看得到，[Acezen][KK] legacy_dxbc=true ⇒ ours=true
```
⇒ **不是「要加一個維度」，是「那個維度已經在，而第二個消費者沒有套上」** ⇒ 成本從「約五行新邏輯」變成**「把 `:673-676` 那個判斷搬到那份清單（或那個回圈）上」**。
⇒ **而它必須走 `manifest_games_allow`**：`:675` 那三個字面量是這個檔裡的**第五份**拼法清單，而它**只有 KKS 那半邊**（`kk=true` 時整個不生效）⇒ 不走那個謂詞就是**第六份**。
⇒ **影響面不變**（這棵樹 22 支 `Az/...` 從「換」翻成「不換」）⇒ **它仍要自己的畫面讀數** —— 一個維度從「要新增」降級成「要套上」，**不降級它的畫面主張**。已進 AGENTS。

### (R3) A 線自己抓到的兩個錯，兩條都記
- 第一趟拿 `OK_PROFILE=1` 去要那條行、**一行都沒有** —— 閘是 `OK_ME_LOADS_TRACE`（`:685`）⇒ **「一個 0 是儀器不存在」的第四個形狀：儀器裝了、在路徑上、而我打開的是另一個閘**（分開它的是去讀那個閘）。已進 AGENTS。
- 第一次落檔用 PowerShell 的 `*>`，`registrations=[...]` **被 console 按視窗寬度折斷、只剩前半**，改用 `cmd /c ... > file 2>&1` 才拿到整行 ⇒ **那條規矩第二次付錢**（已在帳上，不重複立）。

## 一之三百六十四　**KKUTS 的材質值兩側逐值相同** ⇒ D1 的成因不在 uniform 表裡；而一個前提檢查是假的 —— **`_ambientshadowG` 從 264-2x 起就沒匹配，而 264-31～36 的成分表一路寫著「已匹配」**

B 線（`9dd3ba068`，另有 `a7580ec48`：`ok.Mat` 也匹配 `OKPart` 標籤；F 樹本地未推；帳本 ERROR_LOG 264-37）。我方 c01／c03／c12 加參考 KK（`KKUni1208`，**141/141**，BepInEx config 跑前備份跑後逐字比 **0 differ**）。

### (R1) 主線的那一半結了：**值相同**
c01：**130 個 same、7 個 DIFF、4 個是我方沒有的引擎矩陣**。
**95 個 exact ＋ 34 個宣告預設的材質值，逐值相同（容差 1e-3）** —— ramp、陰影色、step／feather、`_GI_Intensity` 都在內。
⇒ **D1（我們的 KKUTS 身體比原作暗 −10～−38）的成因不在那張 uniform 表裡。** 這是這一輪的結案。
7 個 DIFF **全是全域量**：SH 四個與 ProbeVolume 兩個**按構造不是成分**（`_GI_Intensity=0`；`x=0` ⇒ 兩側都沒開 probe volume）⇒ **剩下恰好一個：`_ambientshadowG`。**

### (R2) 大小寫那一問**整個關掉**
宣告層 0 個（`95+46=141`）；我方來源 log 每個 uniform 印三樣（卡片 key／查找 key／值的來源）⇒ c01 **210** 個 key、c03 214、c12 208，**兩種拼法的 key 0 個、lowercase 回退 0 次**。
⇒ **「不分大小寫（我們送的）」與「分大小寫（原作讀的）」在這幾張卡上沒有任何差別** ⇒ 那一列關掉（分母＝這三張卡）。

### (R3) **前提檢查失敗，而它讓六則的成分表帶著一句假話**
我方 `0.019,0.027,0.039,**0.218**` 對參考 `0.502×3,**0.782**`（alpha 正好是 1−x，rgb 是 128/255）。
成因：`OK_ARM_AMBSHADOW` 那條**臨時臂在 264-2x 就被 `git checkout HEAD` 撤掉了**（帳 18865 行），今天全樹 grep **0 筆**。
⇒ **264-31～264-36 的 OFF 基底、以及今天那幾趟，成分表都寫著「環境陰影 Studio」而實際都沒匹配** ⇒ OFF 基底的成分表**少了這一項，自成一列**。
⇒ 已進 AGENTS（三條做法）：**①成分的「已匹配」要逐趟自己讀回，不可繼承**（那一欄帶「是哪一趟讀回的」）；**②撤掉一條臨時臂時去帳上搜它的名字，把它背書過的每一則標成前提失效**；**③已經靜默消失過一次的臂要落成進版控、預設關的閘** —— `git checkout HEAD` 撤得掉一個未提交的臂，撤不掉一個預設關的開關。
⇒ 而它和「一句關於未匹配的成分的描述可能是對產品組態說的」**互為反面**：那裡把已匹配寫成未匹配（核准了一個 no-op），**這裡把未匹配寫成已匹配（整批讀數的前提是假的）**。
⇒ 它**不寫成因**，那是對的分寸：我方 c03／c12 的值和 c01 相同 ⇒ **解釋不了卡之間的散布**，只可能是**共同的那一份偏移**；而 c08 也不同而偏移小 ⇒ 照登記的規則它不能單獨解釋 D1 —— **而那一項在 `main_skin` 裡的權重和 KKUTS 一不一樣沒量 ⇒ 那條排除未判**。
參考那三個 rgb 是哪個空間**未判**（getter 讀原值，寫入時用 `SetGlobalColor` 還是 `SetGlobalVector` 沒讀）。

### (R4) **我指的那張對照卡是按「格」挑的，而它屬於一張在那個量上偏大的卡**
我裁「KKUTS body 偏移絕對值最小的那一格的卡（−10.3）」⇒ 那是 **c12 head 那一格，而它的身體只有 4364 像素**，而 **c12 的 full／torso 是 −34**；**逐卡最小的是 c03**（−22.6／−15.2／−22.7）。**兩張都跑了，各寫它答哪一問** —— 那是對的處置。
⇒ 已進 AGENTS：**挑對照卡按「卡」的量挑，不要按「格」的極值挑**，而判別式免費且就在同一張表裡 —— **那一格的部件像素數比同卡別格小一個量級 ⇒ 它不代表那張卡的值**；連同**「持有那個鍵 ≠ 在那個鍵上可比」**（同一個鍵在兩支不同的程式裡效果可以不同 ⇒ 跨家族的對照要麼量權重，要麼寫未判）。

### (R5) 其餘兩列
- **c12 多 6 個材質 DIFF**（`_1st_ShadeColor` 灰對膚色、step 0.96 對 0.86 等）；**c01 沒有這些差異而 D1 相同** ⇒ **不進 D1，自成一列**。
- **keyword 未判**：參考材質上**沒有任何 KKUTS 的 shader_feature keyword**；而參考那一 pass 的燈有陰影，會不會選到帶 `SHADOWS_SCREEN` 的 blob 沒讀 ⇒ 這一項留在成分表上。

### (R6) 裁：`_ambientshadowG` 的值臂**排第一，而且落成進版控、預設關的閘**
理由是決策價值，不是成本：**值已經相同 ＋ 兩個全域按構造不是成分 ⇒ 那是 uniform 表裡剩下的唯一一項**，而兩種結果各自把下一步換掉 ——
```
餵 Studio 值 ⇒ 共同偏移大半消掉  ⇒ D1 的共同那一份是「這個成分從來沒匹配」，不是產品缺陷
餵 Studio 值 ⇒ 偏移幾乎不動      ⇒ 成因在 uniform 表之外（keyword／變體／多一個 pass／
                                   shadow blob／程式本身的受光），而那時候選清單是乾淨的
```
做法四條：
1. **把那條臂落成進版控、預設關的閘**（`OK_ARM_AMBSHADOW=studio`）—— 它已經靜默消失過一次，而六則的前提付了帳。
2. **活性＝拍前讀回那四個值並印出來**（照 ①，每一趟都讀，不要繼承）。
3. **尺要和 D1 同一把**：逐部件的 fg 偏移（我方減參考）、逐格一個位移、範圍 fg∩fg —— **不要用 hp 的那個數去比**（264-18 的 1.5～2.9 是臉的 hp，另一把尺）。
4. **分兩類報**：共同偏移那一份（c01／c03 都該往同一個方向走）與卡之間的散布（它按構造解釋不了 ⇒ 若散布也跟著變，那是第二個機制）。
登記：**若偏移幾乎不動，那不是「這一刀沒用」** —— 它把 D1 的候選從 uniform 表趕出去，而那是這一輪要的結果。

## 一之三百六十五　c06 的身體**根本沒人問** —— 比出口更上游還有一份手寫允許清單，而**E 早就換掉它了（`babfb12a8`）** ⇒ 我那句「不是整合」是錯的；Az 的分母是**主線 2 筆**

B 線（`7ca2077fd`，F 樹本地未推；帳本 ERROR_LOG 264-38）。純 CLI，沒開讀卡器、沒拿 slot；臨時追蹤已拿回 HEAD（`git diff --quiet` 0）並重建。

### (R1) 出口那一問的問法本身就錯了：**沒有任何出口答它**
F 樹上 c06 的身體**沒進入 `apply_me_shader`** —— 入口那一行 **c06 是 0 行、c01 是 1 行**（c01 接著就有 `me_shader_game_loads KKUTS`）。成因是**另一份更上游的手寫允許清單**：`switched_to_forge_skin`（F 的 HEAD `accessories.rs:894`，清單在 `:901`，八個名字 `koikano/main_skin | shader forge/main_skin | kkuss | kkussalpha | kkuts | kkuts_tess | kkutsalpha | kkutsalpha_tess`）**沒有 `kkutsitem`** ⇒ 身體留在 prefab 的 `main_skin` ⇒ 讀卡器那側就是 ForgeSkin ⇒ `KKUTSitem` 的 `registrations=[...]` 一行都沒印：**沒人問**。
⇒ 已進 AGENTS（**同一天第四次**）：**問「哪一個出口答的」之前，先數那個對象的入口那一行**（0 對非零）—— 「沒有任何出口答它」和「某個出口答了不換」在輸出上都是「沒有切換」。
⇒ **而那兩筆讀數不矛盾，它們是兩個不同問題的答案**：A 線答「**這個名字**被問到時走哪一個出口」（`kkuts`，按構造），B 線答「**這個對象**問不問」（不問）—— **兩個都成立，而我問的是錯的那一個。**

### (R2) **「兩樹這一段是否相同沒比」—— 協調者比了，一次 grep 就結掉**
B 線照實寫了未比（對的分寸）；而**E 早就把那份清單換掉了**：`me_shader_skin_recipe_is_ours`（走 `is_kkuts_shader`／`is_kkuss_shader`，`lib.rs:291` 含 `kkutsitem`、`kkutsitem_tess`、`kkutshair`、`kkutseye`、`kkutseyew`），提交 **`babfb12a8`**，注解逐字寫著「the reference KK draws c06's body as `KKUTSitem` while we drew Forge」，並記著它為什麼必須在問之前拒絕（交給註冊自己答會讓 **C035** 從 `ok` 變 `FAIL`）。
⇒ **所以 c06 那一層是整合，而我那句「不是整合」是錯的** —— 對的那一半只是「不是 12-07 那一支」。
⇒ 已進 AGENTS：**一個跨樹的不一致，落點已經被報出來時，比較它是協調者的工作**（`git log -S <那一則點名的謂詞或字面量>`）；而**「不是整合」要寫成「不是某一筆的整合」**。
⇒ **而整合是把拒絕往下搬，不是把它移走** ⇒ 登記：**整合之後 c06 的身體預期仍然是 ForgeSkin**，而拒絕點從允許清單搬到 `kkuts` 出口（同一個名字兩份註冊挂在同一個 bundle 路徑 ⇒ `Some(false)`）；**真的切過去了 ⇒ 還有一層沒讀。**

### (R3) 第三層，而它讓 F 樹整個 ME shader 族的讀數失效
在 KK 根上 `me_shader_registration_derive` 讀不到 `<root>\kks_decomp\…default.xml` ⇒ F 的 HEAD `:322` 直接回 `(true, None)` ⇒ **任何名字都答「已註冊」**，KKUTS 分支與 `me_shader_game_loads` 都走不到（帶不帶基礎庫都一樣）。c06 的臉（`cf_m_face_00 → KKUTSitem`）就是這樣被答「已註冊」的。**影響面沒量。**
⇒ 這正是「缺的那幾半若含轉換側，那棵樹上這一族的讀數說的是舊程式」**在主線上付錢**：
⇒ **成分表的 M 欄（「照卡片換了 ME shader 的部件」，c03／c05／c09／c11／c12）是在舊程式上量的** ⇒ 標成「**待整合後重量**」，不要當成今天的狀態。

### (R4) Az 的分母：**主線 2 筆**（12 張 KK 卡，按名字，outfit 0）
outfit 0 請求 **19 筆**，其中**部件真的在**的 **2 筆**：**c05 與 c11 的 `cf_m_eyeline_00_up → Az/StandardAlphaAlt`**。全部服裝合計 **183 筆**（CLI 只開 outfit 0 ⇒ 那 166 筆沒判部件在不在）。22 個名字裡出現 **3 個**（`Az/StandardCutoff`、`Az/StandardAlphaAlt`、`Az/StandardAlpha`）。沒 hit 的 17 筆都指向 outfit 0 沒穿的部件。
⇒ 裁：**(R2) 那一刀排在主線之後，寫成帶範圍的潛伏** —— 它移動主線 **2 格的眼線**，而那兩格的 M 欄本來就要整合後重量。
⇒ **而它會自己長大**，兩個方向都寫下來：**換一套服裝**（183 對 19，約十倍）、**多一支綁 `Az/...` 名字的 mod**。

### (R5) 量測工具的一條：`(\S*)` 在含空白的名字上也不匹配
`Shader Forge/main_alpha` 與 `MatCap/Bumped/Textured Multiply` 各 1 行被丟掉，**抓到它的是照印的 nomatch 行數**，核過不是 Az，計數改用 `(.*)$`。
⇒ 已進 AGENTS：那一族**三個成員** —— `(\S+)` 丟空欄位／`(\S*)` 丟含空白的欄位／兩者都讓計數偏低；**最後一欄用 `(.*)$`，而 nomatch 行數照印並逐行核一次。**

## 一之三百六十六　登記的那個預期**純讀核完了**（整合之後 c06 仍不換，拒絕點搬到 `kkuts`）；而 Az 第一欄是用壞的 regex 解的（nomatch **22640**）；一個空輸出檔的**四態**

A 線（`e46ad1e09`，只動它自己那個新檔；E 樹本地未推）與 e-painpoints（已寫進 `Docs/ERROR_LOG.md`）。

### (R1) 預期成立，而核它的是一次純讀
那一層另外兩個分支**按它們自己的前提都不適用**於帶遊戲那條路：**`:544`** 的 `tree_answers::lookup("me-shader", …)` 要 `table()`，而 `table()`（`tree_answers.rs:89-92`）要 OK 卡的 pack scope；**`:546`** 的 okstrict 只在嚴格開卡下成立 ⇒ **決定落在 `:547-548`**
⇒ **整合之後 c06 的身體仍然不換，拒絕點從允許清單搬到 `kkuts` 出口** —— 登記的預期由純讀核成立（畫面那一半等整合）。
⇒ **而它順手點出 `OK_ME_SHADER_LOADS=0` 會給出相反的答案** ⇒ 已進 AGENTS：**一個登記的預期要帶「哪個開關會讓它反過來」** —— 不帶，下一趟把那個開關設上的人會把它讀成否證。那是「一個預期要帶一條在任何假設下都必須成立的腿」的另一面（那一條說哪部分不可能錯，這一條說它在什麼條件下本來就不適用）。

### (R2) Az 第一欄作廢重解：**nomatch 22640 → 1**
A 線確認它那一趟踩過 `(\S*)`，當場作廢重解。
⇒ **那個「131 筆／24 張卡／4 個名字」是用壞的 regex 解出來的** ⇒ 要重報，而且**那剩下的 1 筆 nomatch 也要逐行核一次**（照同一條規矩：nomatch 行數照印並核，不要只看它變小了）。
⇒ 而這一筆回頭證明那條規矩的收益不是理論的：**22640 行被丟掉，而那一欄讀起來是一個完整的分母。**

### (R3) 一個空輸出檔的**四態**（e-painpoints）
那一趟 15 分鐘 0 行，**兩個成因疊在一起，而兩個都讓空檔案讀起來像「還在跑」**：
1. **`appearance:: -- --ignored` 把那一族最慢的 oracle 一起叫起來** —— `every_clothes_item_opens` 走**每一件**衣服，而這台機器 `catalog` 是 `items=39133`。
2. **`grep` 寫到檔案是區塊緩衝的** ⇒ 空檔案同時和**「還在編譯」「還在跑那個慢的」「沒有命中」「還沒 flush」**四態相容。
⇒ 已進 AGENTS：**長跑之前用同一個 filter 先 `--list`，印出它選了哪幾條**（同一個動作也答掉「`passed=N` 對不對」）；**整份輸出落檔再 grep**，而**一個長跑中途的 0 行不是讀數**。和「一個會安靜停止輸出的上限」同一族 —— **而這一次說謊的是緩衝，不是額度。**
⇒ 它改成整份落檔再 grep，並把 #6 那支純讀的診斷插進 `tests.rs`（#6 要的那一讀：舌頭網格的頂點權重挂在哪幾根骨 —— 它決定那一格做不做）。

## 一之三百六十七　**我那道「重報」的命令自己是錯的** —— 壞掉的 regex 只在第二欄，第一欄走 JSON；而那 15 分鐘的沉默**不需要**那個慢 oracle 就解釋得掉（兩條規矩都就地改了）

A 線（`fd6e00fa2`，只動它自己那個檔；E 樹本地未推）與 e-painpoints（已就地更正 `Docs/ERROR_LOG.md`）。

### (R1) 歸屬更正：**那個壞掉的 regex 只在第二欄**
我看到「我那一趟確實踩過 `(\S*)`（nomatch 22640 → 1）」就下令**第一欄也作廢重報、重新對帳** —— 而 **第一欄（131／24／4）走 `--compat-audit` 的 JSON，一個 regex 都沒經過**。
⇒ **我那道命令自己是錯的，而它讀起來像一次謹慎。** 已進 AGENTS：**下令重做之前，先問那幾個數各自是怎麼取的**（JSON／結構化輸出 對 regex 掃文字）—— 一個解析器壞掉的影響面是**那條路**，不是那一則回報；**同一個人同一則裡報的兩個數不是同一條路的證據。**
⇒ 而它關掉「兩邊一起偏」的方式照抄進規矩：**第三個獨立的量**（`4832` ＝ 三態診斷的 `str=4832`，另一支程式、另一個問法）—— 那是「分組和 ＝ 獨立量到的總數，而那個總數要用另一種方法取得」用在**對帳**上。
⇒ 它守那個解析的方式也照抄：**一個構造性不變式**（56950 行裡 `want=`／`registered=` **各恰好一個**、順序 **0 個顛倒**），不是抽樣核 —— **一個抽樣核過的解析器和一個在某一類行上壞掉的解析器長得一模一樣。**
⇒ 那 1 筆 nomatch 也逐行核了：**是 verify 自己的彙總行。** ⇒ 第一欄三個數**照原樣成立**，不必重報。

### (R2) 那 15 分鐘的沉默：**歸因更正，而方向是「不需要那個額外的嫌疑」**
e-painpoints 自己否證了上一則：**`appearance::` 的非 ignored 那一組在 debug 下自己就是三十分鐘級**（五條各超過 60 秒，30 分鐘跑完 62 條還沒完）⇒ **那 15 分鐘不需要 `every_clothes_item_opens` 就解釋得掉**。
⇒ **我那條規矩的例子錯了 ⇒ 就地改掉**（照「一條規矩的例子錯了，傳得比一支錯的程式更遠」）：規矩的主幹換成**「一個空輸出檔同時和四態相容，而其中一態是緩衝還沒 flush」**（整份落檔再 grep；長跑中途的 0 行不是讀數），而 filter 那一半降級成**「`--ignored` 真的多選了那一條仍然是讀數」⇒ 做法不變（先 `--list`）**。
⇒ 並補一句**新的、量到的**：**一個「兩個成因疊在一起」的歸因，要先問其中一個夠不夠。**
⇒ **而它順手量到一個成本**：「對改到的模組跑一趟 debug」在這個專案是**逐模組幾十分鐘級**的 ⇒ 那條規矩（共用程式至少要一趟 debug）照舊，**而排程時要把這個數算進去**，不要當成順手跑一下。

### (R3) 兩條線的狀態
- A 線：Az 第一欄成立；第二欄（部件真的在）跑完照原樣提交。
- e-painpoints：測跑完接 release 全量再提交（E2b 的 op ＋ #6 那支純讀診斷）。

## 一之三百六十八　Az 收起來：**那 131 筆全部指向同一個不存在的材質名 `Bonelyfans`** ⇒ OK 卡那一族影響面 0（而主線仍是 2 格）；而**第二欄早就落了，我又要了一次**

A 線（`296d34987` 收這一格、範圍補上兩個長大方向；第二欄的主體在 `9d08488bc`；E 樹本地未推）。

### (R1) 第二欄的數字（而它早就在樹上）
`want=Az/` 在 **56950 行** switch 裡 **0 行**；活性控制 `want=xukmi/*` **10465**、`want=KKUTS` **8865**（非零 ⇒ 那把尺是活的）。
為什麼 0：那 **131 筆全部 `ot=2`（配件）**，而**材質名只有一個 —— `Bonelyfans`，一個不存在的材質名**。
⇒ 已進 AGENTS：**報一個「N 筆」的分母時，同時報它有幾個相異的材質／部件名**（131 對 1 的時候那不是 131 個問題），而**那個名字存不存在要單獨問一次** —— 不存在 ⇒ 整個分母是惰性的。
⇒ 而這一筆同時是「**兩個族群可以給出不同的答案而兩個都對**」的乾淨例子：**101 張 OK 卡 0 ／ 12 張 KK 卡 2 格**（c05／c11 的眼線）⇒ 逐族群各一個數，不要合成一個。
⇒ **而第二欄的主體在 `9d08488bc`，我上一輪又要了一次** —— 那是「派工之前拿那個題目的具名識別字在三處各搜一次」的**第四次付錢**，而這一次我連那條線自己剛提交的那一筆都沒去讀。

### (R2) Az 這一格收起來，範圍帶兩個長大方向
**(R2)（`<game>` 那一維）排在主線之後，寫成帶範圍的潛伏**：今天主線 2 格、OK 卡 0；而它會自己長大 —— **換一套服裝**（全服裝 183 筆對 outfit 0 的 19，約十倍）、**多一支綁 `Az/...` 名字的 mod**。
那一刀的方案與成本在 **`9dea5849d`**（搬 `:673-676` 那個判斷到 `me_manifest_sections`／`:611` 那個回圈，**必須走 `manifest_games_allow`**，守門＝兩個消費者在同一個輸入上的輸出一致，反面臂＝把那個判斷拿掉 ⇒ 必須響）⇒ **落刀由協調者排，而現在不排。**

### (R3) A 線手上沒有待跑的東西
①的方案與成本已交；②在這棵樹上已結，剩下的半邊在 B 線。
⇒ 下一件交給它的是**成分表 A 欄（臉的 compose 在已編碼的 sRGB 位元組上相乘 ＋ 最近鄰遮罩）今天的狀態**：**已修／已量未修／不該修**，一行一個，從讀它自己的紀錄來，**不要重量**；已量未修就附一句那一刀的形狀與成本（不落刀）。

### (R4) e-painpoints
點名的那兩道純守門 debug 跑過了：**`passed=2`／0.00s，而 `passed` 等於我給的兩個 `--exact` 名字數** —— 那正是「一個具名 filter 的 EXIT=0 可以是 0 passed」那條的檢查做對的樣子。release 全量在跑（22:12:56 起），提交訊息已寫好，只差那一行的數字。
⇒ 純函數守門的 0.00s **沒有耗時活性**（照「耗時本身就是一個免費的活性訊號」的反面）⇒ 它的活性由**四條反面臂**提供（第四條 `ARM_EXIT=101` 並印 53 列真實 resolve）—— 那一句要留在驗證行裡。

## 一之三百六十九　A 欄：**已量未修，而我點的那兩層都在一條這 7 張不走的臂上** —— 真正那一刀在上游（`resolve_face_entry` 的 row0 回退），而它的前置讀已經回來了

A 線（純讀，沒改程式、沒提交）與 e-painpoints（三筆：E2b 的 op `b51380af7`、#6 的讀數 `2f89580eb`、E2c 的量測 `455af6043`；都只帶自己的檔，E 樹本地未推）。

### (R1) A 欄三件
1. **未修**：`face_texture.rs` 這條線一筆提交都沒有（`git log --` 最新是 `73ce98d9a`，與這一格無關），而兩半逐字還在 —— `:376-381` 的相乘讀 `p[c] as f32 / 255.0`（**已編碼的位元組，沒有解碼**）、`:366-368` 的遮罩取樣是 `mi.get_pixel(x*mw/w, y*mh/h)`（**整數最近鄰**）。讀數已落地：`tests.rs:7821-7860`（`#[ignore]` game oracle `the_vanilla_face_atlas_and_colour_mask_say_which_layer_can_tilt_a_channel`）＋ `Docs/ERROR_LOG.md:17561-17579`，提交 `6ebc0d4e4`／`cbe0fc356`。
2. **那一刀不在我點的那兩層** —— 那 7 張卡的臉 **7/7 `branch=legacy` 而且 `mask == None`**（`cat100` 的 headId resolve 到沒裝的 mod ⇒ `lookup_entry` 回 `None`）⇒ legacy 走 `:388-392` 的 `tint_png(base, skin)`、**`skin_sub` 一個都沒用到** ⇒ **「線性空間相乘」與「改遮罩取樣」都落在 `Some(mask)` 那一臂，而這 7 張不走它**。
   真正那一刀在上游：**`resolve_face_entry`（`:14-32`）的 `vanilla` 分支有 `.or_else(|| vanilla.get(100, 0))`，`resolve` 分支沒有** ⇒ 補上同一個 row0 回退，head mod 缺席時拿到原版 head **連它的遮罩** ⇒ 才進得了那一臂（而那一臂的算式 `:379-380` **逐字等於** `face_create.rs:67-69`）；**位元組域相乘要到那時候才是剩下的那個差**。成本：一個檔、一個函式、約一行 ＋ 守門，**不跨 ABI**。
3. **擋著它的是刀序，不是「不該修」** —— 而那個約束**登記在它自己守門的注解裡**（`tests.rs:7853-7856`：「`face_texture.rs` 在 B 線那一讀之前不可以碰」），**而那一讀已經回來了**（原作在 head mod 缺席時退回原版 head 並帶遮罩，`ERROR_LOG:17577-17579`）⇒ **前置條件現在滿足**。沒有任何「它在補償另一個未匹配成分」的紀錄（那個形狀是 `_1st_ShadeColor` 那一筆，另一格）。影響面：**101 張 OK 卡 0**（`resolve_face_entry == None` 0 次），**判定力在那 12 張 KK 卡，在 B 線那一側**。
⇒ 已進 AGENTS：**一個缺陷的讀數和它的修法可以落在不同的分支上** ⇒ 派一刀之前先問那個族群走哪一支（而這一次那個分支決定的是**修法的落點**）；**修法順序不可以倒過來**；而**把刀序的約束寫進那個會先被落的守門的注解裡**值得照抄 —— 寫在帳上下一個人不會去搜。

### (R2) 兩件要核的（都一行，純讀）
- **`face_texture.rs` 對 A 線是不可碰的路徑** ⇒ 那個檔現在是誰的寫者？（照「同一批檔案一次只有一個寫者」）—— 落刀要交給持有它的那一條。
- 帳上另有一則「臉的 resolve 回退」的影響面讀數（101 張 0／12 張觸發 10 張、row 0 拿得到 10/10）⇒ **那是這一刀的前置讀，還是一個已經落了的回退？** 若已落，落在哪個檔（`face_create.rs`？）—— 一次 `git log -S` 就答掉，而**它決定這一刀是「補一行」還是「同一個回退的第二個落點」**。

### (R3) e-painpoints 三筆
- **E2b 的 op**（`b51380af7`）：`accessory_change`，三道守門 ＋ 四條反面臂，UE 兩個目標**同一趟綠**。
- **#6 的讀數**（`2f89580eb`）：寫進計畫 §K ——**那一筆決定那一格做不做**，裁決要它用一句話說（見下）。
- **E2c 的量測**（`455af6043`）：`catalog()` **一個行程付一次**（冷 7.44 s／暖磁碟 1.94 s），**而決定那一刀的是 payload** —— 今天的 action 一次回 **43.5 MiB**，按分類＋分頁＋精簡之後**一頁 48 項是 6 KB**。實作未落。
⇒ 這是「先算，再設計實驗」用在一個效能刀上：**成本不在它看起來的那一層（走訪）**，而在**每一趟都付、而且大半沒人用的那個 payload**（一頁只顯示 48 項）—— 和「一個成本可以今天就在付，而它的產物進了一個沒人用的地方」同一條。

## 一之三百七十　`_ambientshadowG` 的值臂：**D1 幾乎不動（照登記 ⇒ 成因不在 uniform 表裡），而同一個臂把 D2 與 D4 大半消掉** ⇒ 那兩列的主體是一個被錯記成已匹配的成分，不是產品缺陷

B 線（臂 `4f94ca8c1`，**進版控、預設關**；帳本 264-39 `5479d0e8e`；F 樹本地未推）。

### (R1) 登記那一支成立：D1 幾乎不動
KKUTS 身體 **27 格中位數 −33.12 → −31.09**，逐格變化中位數 **+0.25**；c01 −33.2 → −33.0、c03 −22.6 → −21.2（同方向、量級遠小於 D1）。
⇒ **成因不在 uniform 表裡** —— 而這正是那個登記的用途：它事先寫下了這一刀的**預期上界**。

### (R2) 意外的那一半：**D2 與 D4 的主體就是這個成分**
頭髮 **−15.2 → −5.1**（KKUTS 卡）／**−17.2 → −4.3**（ForgeSkin 卡）；衣服 c12 **−6.6 → −1.6**、c08 **−6.2 → −1.8**；ForgeSkin 身體 −3.3 → −1.1；臉（D3）KKUTS −8.7 → −7.2、ForgeSkin −8.9 → −5.2（**大半還在**）。264-35 那張四列表已在 264-39 更新。
⇒ **D2、D4 不是產品缺陷，是那個從 264-2x 起沒匹配的成分** —— 而它們在翻過來之前排著「頭髮光澤」「衣服」兩條缺陷候選。
⇒ 已進 AGENTS：**一個被錯記成「已匹配」的成分，它造成的差會被歸成產品缺陷** ⇒ 一個成分翻成未匹配時**帳上每一列都要重算**；而**一個把幾列一起消掉的臂，證明的是那個成分的份額，不是那一刀修好了什麼**。

### (R3) 逐卡靈敏度分三群 ⇒ **變的是接收端**，而那一問免費
+0.1～0.4（c01/02/04/05/11）／+1.4（c03）／+3～8（c09、c10、c12）。而那個值 **12/12 張逐值相同**（`0.215861×3, 0.782051`；OFF2 `0.019/0.027/0.039/0.217949`）⇒ 變的只能是「有多少環境陰影到得了那個部件」。
⇒ **下一步（免費，從手上那份輸出）**：把**臂的逐卡效果**與 **D1 的逐卡量級**排在同一張表上看同不同序 —— 同序 ⇒ 同一個接收端同時驅動兩者 ⇒ D1 散布的第一候選就是它；不同序 ⇒ 兩件分開。

### (R4) 活性與對照（這一趟自己讀回，沒有繼承）
12/12 張每個槽讀回 `0.215861×3, 0.782051`；光、方向、`_GI_Intensity=0` 兩臂相同；同建置對照 OFF2（c01、c03）對 Parts1208 body 六格差 ≤0.02；尺與 D1 同一把（partsplit、fg∩fg、每格一個位移），負控 neg ≤50 px／reset ≤25 px；失敗只有 c06／c07 的 head 取景（與 Parts1208 同樣那兩格）；ini hash 不變、root 已還原。
參考 rgb 的空間：KK `Studio/SystemButtonCtrl.cs:1143` 是 `SetGlobalColor` ⇒ 0.2159（**讀加推，沒讀回 GPU**）。
**c08 那條排除**改由值臂直接給出（兩個身體家族上這一項都不是大偏移）⇒ 不再靠 c08。

### (R5) D1 下一步：**keyword／變體，而那一讀要換鍵**
B 線提的三個候選裡先排 keyword／變體 —— 理由是 uniform 表已經封閉（兩側逐值相同），而**一個 keyword 閘住的 pass 不在任何一欄 uniform 裡**。
⇒ **而「參考材質沒有任何 KKUTS 的 `shader_feature` keyword」這一讀對它自己提的候選什麼都沒說**：`SHADOWS_SCREEN` 是 `multi_compile`、由管線逐 pass 設，不住在材質的 keyword 清單裡 ⇒ 已進 AGENTS（**白名單是 keyword 的種類**）。
⇒ 要量的是**兩側那個 pass 實際選中的 blob**（我們移植的是 blob 12 ForwardBase），不是 keyword 的數目。

## 一之三百七十一　第 4 件補上：`_ambientshadowG` 的乘數是**逐像素的暗部權重**，不是常數閘 ⇒ 「D1 幾乎不動」要改寫成「這個取景的這些像素上權重小」；而 **uniform 表封閉不等於材質封閉 —— 貼圖不在那張表上**（`_RampGx` 成了 D1 的新候選，而那是我漏掉的一整類）

B 線（純讀，264-39 補記 `9633033cb`；F 樹本地未推）。那一則同時指出我上一則派工是在它的報告之前寫的 —— 而它**逐件對照**回報（1～3 已照做、第 4 件剛補），沒有重做任何東西，那是對的處理。

### (R1) 乘數讀完了，而它是逐像素的
- 第一處 `KKUTSProgram.inl:257-264`：`lerp(color·tint, color, r2.w)` ⇒ **只在暗部作用，權重 `1−r2.w`**。
- `r2.w` ＝ 逐像素的積：`_RampGx` 在 N·L 處的取樣（`:191-196`，Texture24）× 遮罩那一組（`:197-208`）⇒ **這條路上沒有 `_GI_Intensity` 那一類的常數閘**。
- 第二處 `:292`：`max(_LightColor0·0.6+0.4, rgb)`，白光下按構造 no-op。
⇒ **KKUTS 身體 +0.25 說的是「這些正面取景的身體像素上這一項總權重小」，不是「它在 KKUTS 裡沒作用」**；c09／c10 的 +6～+8 與「暗部像素多」相容（未量）。
⇒ 已進 AGENTS：**一個乘數可以是逐像素的、不是常數閘 ⇒ 那個上界不是一個數字，是取景的函數**；而那個權重本身可量 ⇒ **逐卡靈敏度從「未判的第二個機制」換成一個具名而且可量的量**，而**那個臂自己的逐格效果就是那個權重的量測**。

### (R2) 我漏掉的那一類：**貼圖**
264-37 封閉的是 **uniform**（130 同、95 精確 ＋ 34 宣告預設在 1e-3 內相等）—— 那一句對；**而我接著把剩下的候選只列了 keyword／變體／多一個 pass，把貼圖整類漏掉**。而 `_RampGx` 正是決定受光與暗部分界的那一張 ⇒ 它是 D1 的新候選，和 keyword／變體並列。
⇒ 已進 AGENTS：**封閉一張表時列出它涵蓋的欄位種類**（uniform／貼圖／keyword／變體／pass 數／render state），而剩下的候選按那張清單的**補集**列，不要憑記得列。

### (R3) 下一刀的順序（而第一件把後面兩件分流）
1. **比序（免費，手上那份輸出）**：臂的逐格效果（＝暗部權重的量測）對 D1 的逐格量級。
   - **同序** ⇒ D1 住在**暗部那條路** ⇒ `_RampGx` ＋ 遮罩那一組是第一候選。
   - **不同序** ⇒ D1 住在**受光那條路** ⇒ keyword／變體（blob）與多一個 pass 排前面。
2. **`_RampGx` 兩側並排**（第 1 件說同序才先做）：**貼圖要三件一起比** —— 位元、旗標（srgb／wrap／mip 政策）、以及**哪一支 shader 的哪一行取樣它**；而要帶一個**已知對得上的貼圖當正控**（照「一個比對要有一個已知對得上的對象當正控」）。
3. **keyword／變體**：量兩側那個 pass 實際選中的 blob（我們移植的是 blob 12 ForwardBase），**不要數材質的 keyword**（`SHADOWS_SCREEN` 是 `multi_compile`，不住在那張清單裡）。
排在後面、沒開始：c12 的 cat 433 光澤值、c10 的 `rest` 指認、多一個 pass、程式本身的受光。

## 一之三百七十二　比序回「不同序」、變體與多一個 pass 都關掉（而變體是**按符號**關的，那個量仍然沒讀）；而我自己一次 grep 找到 D1 的一個具名候選：**我們把 toon ramp 送進 `_RampG`，而 KKUTS 取樣 `_RampGx`，全樹沒有一處設它**

B 線（264-40 `9d76cfeb1`、264-41 `6351acb63`，兩件都沒跑新的量；F 樹本地未推）。

### (R1) 比序：不同序 ⇒ 兩件分開
Parts1208 對 Parts1208arm，KKUTS 身體 9 張、c12 head 排除。Spearman（|D1| 對臂的靈敏度）：full **−0.02**、head **−0.37**、torso **−0.72**、逐卡平均 **−0.72** ⇒ **四個視角都沒有正相關** ⇒ 「有多少環境陰影到得了身體」不驅動 D1 的散布。c09 高靈敏度／|D1| 大、c10 高靈敏度／|D1| 小、c03 兩者都低。
n 只有 8～9，而它**只用「沒有正相關」這一句、負相關不拿來推任何東西** —— 那個分寸對。
⇒ 已進 AGENTS：**一個否定的比序結果，約束的不只是它當初要判的那個候選** —— 任何經由同一個量驅動散布的候選都被它約束（而 `_RampGx` 正是經由同一個 `r2.w`）⇒ 那一句要在下一趟開跑之前登記。

### (R2) 變體**按符號**關掉，而那個量仍然沒讀
「參考選中哪個 blob」讀不回（Unity 5.6 沒有那個 API）；條件讀到 shadows=All ＋ 角色光 Soft 0.8，按規則推是 13。
⇒ 而它沒去湊那個讀數：拿**已經取回來的**逐指令比較（帳 17374，254 R3 比過 12 對 13）—— 差異**全部在陰影衰減那一段，衰減 ∈ [0,1]** ⇒ 參考跑 13 只會讓**參考更暗** ⇒ D1 只會變小 ⇒ **不管它選的是哪一個，變體解釋不了「我方更暗」**。
「多一個 pass」也一次純讀關掉：參考場景只有一盞燈（Directional Chara、`cullingMask 1024`）⇒ ForwardAdd 不畫。
⇒ 已進 AGENTS：**一個讀不回來的量，可以被它的符號上界關掉 —— 不必讀出它實際是哪一個**（而那個上界往往已經在一份舊輸出裡；反面：符號只關得掉方向錯的候選）。

### (R3) 我這一輪自己做的一次 grep（協調者，E 樹，純讀）
- `KKRuntimeMaterial.cpp:318` 與 `:333` 把 `V.ramp_png` 送進 **`_RampG`**（兩處）。
- KKUTS 取樣的是 **`_RampGx`**：`KKUTSBindings.inl:171`（slot 24，第三欄 `-1` ＝ 借別的槽的 sampler，**不是「不取樣」**）、宣告預設 `:327` **`white`**；而 `KKUTSProgram.inl:191-196` 確實取樣它（B 線 264-39 那一讀）。
- 全樹 `*.cpp/*.h/*.rs` **沒有任何一處設 `_RampGx`**，唯一命中是 `lib.rs:288` 的 KKUTS extra-slot 名字清單。
⇒ **形狀和 detail normal 那一筆逐字相同**，而那段註解就在 `:325-332`、**在 `:333` 的上面五行** ⇒ 已進 AGENTS（**一條寫在原地的註解不會修它的兄弟**；而它難被發現是因為那個槽有宣告的預設 `white` ⇒ 缺的那一份不變成黑的或缺件，只變成「沒有 toon ramp」）。
⇒ **而它還沒成立**：`_RampGx` 在 `lib.rs:288` 的 extra-slot 清單裡 ⇒ 若來源材質上有指派，Rust 會錄進 `shader_textures`、而 UE `:321` 那個回圈會 Add 它。原作是**執行時**才指派角色的 ramp ⇒ 來源材質上很可能沒有（和 detail normal 同一個理由）⇒ **決定性的那一讀是「KKUTS 部件上 slot 24 實際綁到什麼」**。
⇒ **符號未判**：`white` ramp ⇒ `r2.w` 偏大 ⇒ `1−r2.w` 偏小，**那正好和「臂在 KKUTS 身體上只有 +0.25」相容**（一個可以對帳的預測）；而「沒有 toon ramp 會讓我方更暗還是更亮」**沒讀**，不拿它推 D1 的方向。

### (R4) 順序改了：這一讀在貼圖那一趟之前
1. **`_RampGx` 那一讀**（我方這側、不跑原作、不占 slot）：KKUTS 部件上 slot 24 綁到什麼（帶一個已知綁得上的槽當活性）。綁到角色 ramp ⇒ 這個候選死；是 `white` 或空 ⇒ **一條具名缺陷，而且它的修法和 detail normal 那一刀同一個形狀**（兩側同一筆提交、斷言送到 UE 的三元組、不留孤兒紀錄）。
2. **貼圖那一趟**（`_RampGx`／`_MainTex`／shade map 兩側並排）：**第 1 件之後再開**，而它要跑參考 KK ⇒ 先報時間窗、**跑前備份是檔案複製不是記憶體快照**、跑後逐字比；貼圖要三件一起比（位元、旗標、哪一行取樣它）＋ 一個已知對得上的貼圖當正控。
3. 程式本身的受光排在貼圖之後。

## 一之三百七十三　**我那條分流的後半要撤回**：`_RampGx` 正是產生 `r2.w` 的那張圖 ⇒ 比序的 x 軸是那個候選的函數，null 相關正是它的預測 ⇒ 那一讀照做；而正控不可以用長度相等挑

B 線（264-40 補記 `79ee0b754`；F 樹本地未推）。它**照登記執行並明寫「(2) 不做」** —— 做對了，錯的是那個登記。

### (R1) 新數字
逐格（卡×視角）合併 26 格：Spearman(|D1|, 臂的逐格效果) = **−0.50**；逐視角 −0.02／−0.37／−0.72。⇒ **不同序**成立。

### (R2) 而「不同序 ⇒ `_RampGx` 不是第一候選」**不成立，撤回**
`_RampGx` 是 `r2.w` 的來源（`KKUTSProgram.inl:191-196`），而那個候選的主張就是「**我方的 `r2.w` 壞了**」（送 `_RampG`、取樣 `_RampGx`、全樹沒有一處設它、宣告預設 `white`）⇒ **比序的 x 軸是那個候選的函數**；它若為真，x 軸被夾住 ⇒ 相關按構造被破壞 ⇒ **那個 null 正是它的預測**。
⇒ 已進 AGENTS：**用一個比序去約束候選之前，逐個問「這個候選會不會改變那個 x 軸本身」** —— 會 ⇒ 它不在那個比序的射程裡（和「分類的鍵不可以是被測的量」同一族，而這一次被污染的是 x 軸）。
⇒ 分層：**「D1 的散布不由暗部權重驅動」仍然成立**（那是對 x 軸**如它被量到的樣子**說的）；作廢的只有「所以 `_RampGx` 不是第一候選」這一句。
⇒ 而 c09／c10 的 +3～+8 反過來是這一讀的一個**對帳項**：若 KKUTS 身體上 slot 24 全是 `white`，`1−r2.w` 應該近乎 0 而且逐卡近乎常數 ⇒ 那幾格的 +3～+8 就要由遮罩那一組（`:197-208`）解釋，不是 ramp。

### (R3) 補集（B 線按欄位種類清單列的）
uniform 已封閉（264-37）、keyword／變體與 pass 數已關（264-41）⇒ 剩下**貼圖**與 **render state**。而 `_RampGx` 本來就在「貼圖」那一類裡 ⇒ 它不是插隊，是那一類裡**最便宜的那一件**。

### (R4) 順序（兩件，不是兩趟）
1. **slot 24 那一讀**（我方這側、不跑原作、不占 slot、不必時間窗）：KKUTS 部件上 slot 24 實際綁到什麼，帶一個已知綁得上的槽當活性。
   - 綁到角色 ramp ⇒ 候選死。
   - `white` 或空 ⇒ **具名缺陷，修法與 detail normal 那一刀同形**（兩側同一筆提交、斷言送到 UE 的三元組、不留孤兒紀錄、正控挑一張真的有那樣東西的卡）；而它同時解釋「臂在 KKUTS 身體上只有 +0.25」。
2. **貼圖那一趟**（參考 KK 探針）：**`_MainTex` 一路 ＋ 把 `_RampGx` 一起放進槽清單**（同一個時間窗，不要分兩趟）。三件一起比：位元、旗標（srgb／wrap／mip 政策）、哪一支 shader 的哪一行取樣它。
   **正控改用雜湊或逐位元挑**，不要用「兩側都是 31985 B」—— 已進 AGENTS（這個專案量到過同尺寸、不同內容的 override）；挑不出逐位元相同的那一張 ⇒ 那是一筆讀數，不是沒有正控。
   開跑前：**報時間窗、跑前備份是檔案複製不是記憶體快照、跑後逐字比**。
3. render state（blend／ZWrite）排在後面。

## 一之三百七十四　`_RampGx` 成立：**KKUTS 身體 slot 24 實際綁到 `T_white(1x1)`，而 `_RampG` 在 KKUTS MID 上根本沒有那一槽** ⇒ 角色的 toon ramp 在這一族從來沒到過畫面；影響面量出來是**五張綁定表**，而修法不是改名

B 線（264-42 `96a0ecfe6`，純讀手上的 `ok.Mat show`，沒跑新的量；F 樹本地未推）＋ 協調者一次 grep（E 樹，純讀）。

### (R1) 讀數
- **KKUTS 身體 slot 24 `_RampGx` → `T_white(1x1)`**，c01／c03／c12 三張都是。
- **活性**：同一塊清單裡 `_MainTex`／`_LineMask`／`_NormalMap` 等有來源的槽都綁到真的 Texture2D（c01 十一張）⇒ 這把尺看得見「綁到了」。
- **材質參數裡根本沒有 `_RampG` 這一槽** ⇒ `KKRuntimeMaterial.cpp:318/:333` 送的那一份在 KKUTS MID 上**沒有落點**。
⇒ **一條具名缺陷，形狀與 detail normal 那一刀逐字相同。**

### (R2) 影響面：一次 grep 量出來 ＝ **五張**
宣告 `_RampGx` 的只有 **`KKUTS`（:171 slot 24）／`KKUTSAlpha`（:171 24）／`KKUTSHair`（:141 19）／`KKUTSItem`（:171 24）／`KKUTSEyeWhite`（:108 1）**；其中四張第三欄是 `-1`（**借別的槽的 sampler，不是「不取樣」**）。
**其餘三十幾張（Forge*／Koikano*／Xukmi*）宣告的是 `_RampG`** ⇒ 它們一直收得到我方那一份 ⇒ **把 `_RampG` 改名成 `_RampGx` 會打壞它們**。`KKUSS` 兩個名字都沒命中 ⇒ **它取樣什麼未讀**。
⇒ 已進 AGENTS：**一個「我方送錯槽名」的缺陷，影響面按「哪幾張綁定表宣告那個名字」量出來；修法逐配方按它自己取樣的名字綁，每個家族各要一道守門。**
⇒ 而 **`KKUTSItem` 在那五張裡** ⇒ 整合之後 c06 的身體若真的切到它，這一條跟著適用。

### (R3) 落刀之前要登記方向（這一筆有可能是在補償）
白 ramp ⇒ 暗部那一項的權重偏小 ⇒ 修好之後我方可能**更暗**，而 D1 本來就是「我方更暗」⇒ **修好可能讓 D1 變大**。
⇒ 照「一個錯的值可以在補償另一個未匹配的成分」：**那仍然是忠實的修法，不可以因此回退**；那一列寫成「忠實性成立、畫面待某個成分匹配」，並把抵銷關係寫出來（更亮的暗部 ⇄ 我方整體偏暗）。
⇒ 兩支都要事先寫：**D1 變小 ⇒ 它是（部分）成因；D1 變大 ⇒ 它是一條被 D1 掩蓋的忠實性缺陷，而 D1 的成因仍然開著。**

### (R4) 順序：(a) 先，而把三件併進同一個時間窗
1. **參考探針那一趟**（准）：`--tex-props _RampGx`（材質上是 null 就再讀全域）＋ `_MainTex` 一路 ＋ 貼圖三件比（位元、旗標、哪一行取樣它）。
   - **正控用雜湊或逐位元挑**，不要用「兩側都是 31985 B」。
   - 開跑前**報時間窗**；**跑前備份是檔案複製不是記憶體快照**；跑後逐字比。
   - 「執行時才指派」是**推** ⇒ 這一趟要把它變成讀數（哪一張 ramp、材質上還是全域、srgb／wrap）。
2. **修法**在那一趟之後（修法要抄的值還沒讀到）—— 兩側同一筆提交、斷言送到 UE 的三元組、不留孤兒紀錄、正控挑一張真的有那樣東西的卡；五個家族各一道守門 ＋ 反面臂。
3. render state（blend／ZWrite）排在後面。

## 一之三百七十五　貼圖那一趟開跑（時間窗已報、只讀、跑前檔案備份）；而**它宣告的那個洞正好落在機制預測的那一格** ⇒ 當場補範圍，或換一條不受那個洞限制的路（decomp）

B 線（開跑：參考 KK `F:/Koikatsu/Koikatsu1/Koikatu` CharaStudio，約 10 分鐘，只讀；卡 c01／c03；`--tex-info --tex-props <KKUTS 26 槽，含 `_RampGx`>`，dump `_MainTex,_RampGx,_LineMask,_Texture2,_Texture3,_liquidmask,_DetailMask,_Set_HighColorMask`；runner 跑前把 BepInEx config／plugins 複製到備份目錄、跑後逐字比）。

### (R1) 那個洞承重
它**先說出**探針的 `tex` 行只讀材質（`mat.GetTexture`），`_RampGx` 在材質上是 null 時「全域那一份這一趟讀不到，會照實寫『材質 null、全域未讀』」。
⇒ **而那正是那個機制的預測**（原作執行時才指派 ⇒ 按構造材質 null、值在全域）⇒ **那一趟按構造答不了它自己被派出去的那一問**，而修法要抄的就是那個值。
⇒ 已進 AGENTS：**一個誠實宣告的儀器洞，若它的範圍正好落在機制預測的那一格 ⇒ 它不是殘餘風險，是那一趟的主要目標**；宣告它是對的，而宣告不等於它不承重。

### (R2) 裁定：加一件，不為它多跑一趟
1. **這一趟就讀全域那一份**（`Shader.GetGlobalTexture` 那一類）。Unity 5.6 有沒有那個 API **沒讀過，不要假設有**；沒有就**不要硬湊**。
2. **改用 decomp 讀**（免費、不受 API 限制）：KK decomp（`F:/Koikatsu/Koikatsu1/Koikatu/kk_decomp`）裡**誰設那個 ramp、設成哪一張資產、材質上還是全域**（`ChaControl` 那一族），而**引用要標明是哪一份 decomp**。
⇒ 任一條成立 ⇒ 「執行時才指派」從**推**變成**讀數**，修法有值可抄；兩條都不成立 ⇒ 照實寫「這一趟拿不到那個值，而要拿到它需要什麼」，**不要留成待辦**。

### (R3) 其餘不變
`_MainTex` 一路三件比（位元、旗標、哪一行取樣它）；正控在兩側 dump 裡挑**逐像素相同**的一張，挑不出來記成一筆讀數；回報時附**那一趟 config 的逐字比結果**（哪幾個檔被改寫、還原了沒有）—— 那是放行「跑原作本體」的前提，一趟一句。

## 一之三百七十六　`_RampGx` 整條關掉：**參考材質也是 null，而 decomp 裡 `RampGx` 在 15194 個 `.cs` 裡 0 筆** ⇒ 兩側相同、我方忠實，那一刀不落；而「修法要抄的值那一讀排在修法之前」正是唯一會響的東西

B 線（264-43 `9b990b00c` 貼圖那一趟、264-44 `0bcab58d0` decomp 那一讀；F 樹本地未推）。

### (R1) 那一趟的正控與第一個關掉的候選
**正控（逐像素挑，不是長度）**：`_DetailMask`、`_MatCap_Sampler`、`_Set_MatcapMask`、`_Set_HighColorMask` 兩側逐像素相同（c01、c03 都是），c03 的 `_LineMask` 也是。
**① `_MainTex` 幾乎相同**：平均 |差| 0.04／0.27／0.08（c03 ≤0.02），而 D1 是 **−33** ⇒ **受光那一路的貼圖候選死**。

### (R2) `_RampGx`：我判的那條缺陷**不成立**
- **參考材質上的 `_RampGx` 也是 null**（264-43）。
- **KK decomp 裡設 ramp 的只有全域 `_RampG`**：`ChaShader.cs:247`（KK）、`Studio/SystemButtonCtrl.cs:1124`（KK CharaStudio，ramp 由 `sceneInfo.rampG` 查 `mt_ramp`，`:1113`）；**`RampGx` 在 15194 個 `.cs` 裡 0 筆**（範圍：Assembly-CSharp 2026、Managed 6663、plugins 6505 含反編譯的全部 BepInEx 外掛；zipmod 的 shader 沒有 C#、不在範圍內）。
⇒ **原作那一槽也畫宣告預設 `white`**（按 Unity 規則推，沒讀回 GPU）⇒ **兩側相同，我方忠實**。
⇒ 「我方送進 `_RampG` 的那一份在 KKUTS 上沒有落點」**是真的，而原作也一樣** ⇒ **那五張宣告 `_RampGx` 的綁定表不需要修法**；三十幾張宣告 `_RampG` 的照舊吃我方那一份，那是對的；**方向的登記也不必落**。`KKUSS` 取樣什麼**仍然未讀**。
⇒ 已進 AGENTS：**一個「我方沒送到」的讀數，不等於「它該被送到」** —— 而那個順序（修法要抄的值先讀）**這一輪救掉一刀**；我方那一側的讀數再乾淨、影響面量得再準、方向登記得再完整，都說不出對面有沒有。
⇒ 而答掉它的不是探針（只讀材質、全域讀不到、`GetGlobalTexture` 在 5.6 有沒有沒讀），是**第 2 條那個 decomp 的讀** —— 免費、不受 API 版本限制，而且它答的是「**有沒有任何設定者**」，比讀回一個值更強（缺席的主張 ＋ 掃過的範圍與分母）。
⇒ 分層：當時的依據是「原作執行時才指派」（**推**）；作廢的原因是參考材質 null ＋ decomp 0 筆。

### (R3) 新一列與只列的那幾筆
- **c01 `_LineMask`：參考 null、我方綁一張 31985 B**（c03 兩側相同）⇒ 和 c06 那一格同形，**不進 D1**，來源沒讀。
- 法線類（`_NormalMap`、`_Texture3`）標成「帳上已知的編碼差，只列」—— 而**法線按構造是受光的輸入** ⇒ 在 D1 這一問上它不是雜項。
⇒ 已進 AGENTS：**一個被標成「已知、只列」的差，若它是被測機制的輸入，它就不能只列** ⇒ 要**指名是哪一列、那一列已結沒有**（body `_NormalMap` 帳上已結：位元已線性化、`srgb=0` 對、取樣值最大差 0.0020；若說的是別的槽或別的部件，那是一列新的）。

### (R4) config 逐字比（放行「跑原作本體」的前提，一趟一句）
KKTex1208：config **3315 檔**、plugins **510 檔**，**0 differ** ⇒ 沒有檔被改寫、不需要還原；備份是**檔案複製**（`Saved/Tests/KKTex1208/bepinex_config_backup`）。

### (R5) D1 的補集與下一刀的順序
uniform、keyword／變體／pass、受光與 ramp 的貼圖都已關 ⇒ 剩 **render state** 與 **程式本身的受光與輸入（頂點法線、切線）**。
1. **先把那幾筆「已知編碼差」指名**（純讀，免費）：哪一列、已結沒有；`_Texture3` 是哪一支 shader 的哪一行取樣它。
2. **再把法線這個輸入往外推一層**（我方這側，帳上早就登記的那一件）：讀回 UE vertex buffer 的法線／切線，和我們送出的值並排 —— **N 是受光的輸入**，而 ABI 之後從來沒量過（UE 會按三角形算再逐頂點平均）。
3. **render state（blend／ZWrite）**排在後面：對不透明的身體，它造出整體偏暗 33 的先驗低，而那一讀便宜，留著。

## 一之三百七十七　A 欄那一刀是「補一行」且不撞任何人，**而它交給 B 線 —— 因為 A 線跑得到的族群按構造不行使那條路**；e-painpoints：#6 判不做（寫進 §K 帶觸發條件）、E2c 落（刀在 payload，不在 catalog）

A 線（純讀，沒改程式、沒提交）＋ e-painpoints（三筆已提交，等裁決）。

### (R1) A 線那兩件答完了
1. **`face_texture.rs` 沒有寫者**：`git status --short -- face_texture.rs face_create.rs face_create_source.rs extract.rs` **全空**，HEAD 那一筆是 `73ce98d9a`（12-05）⇒ **落刀不撞任何人**。
2. **那是這一刀的前置讀，不是一個已經落了的回退 ⇒ 這一刀是「補一行」**：全樹只有**一個** row0 回退（`face_texture.rs:30` 的 `.or_else(|| vanilla.get(100, 0))`，在 **`vanilla` 分支**上），`git log -S` 只命中 `ee2ca7e0e`（當初的重構搬過去的），**之後沒有任何一筆給 `resolve` 分支加過它**；全樹 `get(100, *0)` 只有那一行 ＋ `tests.rs:2529` 一處測試。
   而它**點明一個長得像的不是它**：`face_create_source.rs:71-72`／`:89-90` 的「`cf_face_00_t`／`cf_face_00_mc` 找不到 ⇒ 退到 `chara/bo_head_00.unity3d`」是**貼圖名**的回退，而它坐在 `:56` 的 `resolve_face_entry(...)?` **下游** ⇒ 按構造頂不了 entry 那一跳。

### (R2) 裁決：這一刀給 B 線，而理由不是擁有權
A 線自己量過 **101 張 OK 卡上 `resolve_face_entry == None` 是 0 次** ⇒ **它落的刀在它跑得到的族群上按構造一次都不會被行使**，而那樣的提交會落成綠的、什麼都沒證明；行使得到那條路的只有 B 線那 **12 張 KK 卡**（而參考側那一讀也在它手上）。
⇒ 已進 AGENTS：**一刀交給誰，由「哪一個族群行使得到那條路」決定，不由誰擁有那個檔決定**；擁有權只決定撞不撞檔，而那要用 `git status` 答。
⇒ **而交給 F 樹之前要先讀 F 的那個函式**（兩棵樹沒整合，F 落後好幾筆）：`resolve_face_entry` 在 F 是不是同一個形狀（`vanilla` 有那一行、`resolve` 沒有）—— 同形 ⇒ 在 F 落、帶 Rust 守門 ＋ 12 張的畫面；不同形 ⇒ 那是一個整合問題，回報形狀差別。
⇒ **排在 D1 那三件之後**（D1 是 −33、這一格約 −8），現在說出來是為了不讓它掉。

### (R3) e-painpoints
- **#6：不做。** 而會翻掉它的只有「head mod 的 `o_tang` 帶不帶鏈」那一格（未讀）⇒ **寫進 §K，而且要帶那個觸發條件**（照「一個 0 寫成潛伏時，要寫它的觸發條件」）—— 不帶，它會在某天被重新提一次。
- **E2c：落。** 而**刀在 payload，不在 catalog**：`catalog()` 一個行程付一次（冷 7.44 s／暖 1.94 s），而**每一趟都付的是那 43.5 MiB**，而一頁只顯示 48 項（分類＋分頁＋精簡之後約 6 KB）。
  守門：**每一趟 action 的 payload 位元組有上界**，並**跨重複次數量一次**（照「`wrote=N of M` 的分母要跨重複讀幾次」——這一族已經咬過一次洩漏）；反面臂＝把分頁拿掉 ⇒ 必須響。
  而它**不是**一個逐卡快取（`catalog()` 是共用資源那一類，允許）—— 那一句要寫在提交訊息裡，否則下一個人會以為它違規。
- 那條過期的 watch 它自己撤了（守的是它自己停掉的那一趟），證據換成點名的兩道守門（`passed=2`）＋ release 全量（690 passed／166.93 s）⇒ 對。

## 一之三百七十八　法線這個受光輸入兩側相同（≤0.002）、而畫身體那一支**不重算法線** ⇒ D1 的輸入全部量完都相同 ⇒ **剩下的只有 render state 與我們移植的那一段，而後者不在我給的那張補集清單上**

B 線（264-45 `681b930a5`、264-46 `eb0df858d`；F 樹本地未推）。

### (R1) 「已知編碼差」逐一指名（264-45，純讀兩份 dump，量法照 264-26）
- **`_NormalMap`**（c01 2048²／c03 4096²）：**就是 264-26 已結那一列** —— 取樣值差 mean 0.0006／0.0009、max 0.0020；對照（當 srgb=1）0.169／0.283，和 264-26 **逐字相同**。
- **`_Texture3`（liquid01_n）**：**新的一列，這一讀結掉** —— 差 0.0025／max 0.023（DXT5 解碼），對照 0.266；取樣在 `KKUTSProgram.inl:127`（Texture15 借 Sampler14），UV 是 `_Texture3_ST`，液體那一段。
⇒ **法線貼圖這個受光輸入兩側相同（≤0.002），不是 D1 的成因**；264-43 那句「只列」已改正。
- **`_Texture2`** 是這幾張裡唯一真的不同（512² 對參考 RT 2048²，`:126`，液體顏色）⇒ **自成一列、不進 D1**；液體項有沒有被乘進畫面**沒讀**。

### (R2) 法線往外推一層：先做了讀碼（264-46，明寫「讀，未量」）
- 畫身體的是 **`Mouth_0` `KKRuntimeSkeletalMeshComponent`（visible=1）**；`Skel_0` 那支 hidden。
- **那一支不重算法線**：`KKRuntimeRenderMesh.cpp:309` 直接 `SetVertexTangents`、T 對 N 做 Gram-Schmidt，**沒有按三角形算再平均** ⇒ **我當初擔心的那個機制不在這一支上**。
- 法線走 `Inverse.TransformVector`、`Inverse = Blend⁻¹`（`KKRuntimeMesh.cpp:126/137`），GPU 蒙皮再乘回 `Blend` ⇒ 靜止姿態可逆、不改方向。
- 剩下只有 vertex buffer 的 UE 預設 8 位打包（約 1/127）⇒ **按量級與方向造不出整片 −33，也不會單向偏暗**。
⇒ 已進 AGENTS：**「按量級造不出那麼大的差」關掉的是系統性那一半，不是全部**（隨機那一份是噪聲，不是被問的那個偏移）；那個讀回**降級、不作廢**，而要跑它需要什麼寫下來了（主控台指令讀 vertex buffer、**前提是 CPU 副本還在（`Init(…,CPU)` 旗標沒讀）**、建兩個目標、**占一個 slot**）。
⇒ **而我寫的「不占 slot」是錯的**：vertex buffer 只在讀卡器裡 ⇒ 已進 AGENTS（說「不占 slot／不跑原作」之前要問那個量住在哪個行程裡）。

### (R3) 那張補集清單**第二次短了**
我給的是 uniform／貼圖／keyword／變體／pass 數／render state —— **六項全是輸入**；而 D1 走完它們全部量到兩側相同 ⇒ 剩下 **render state** 與 **我們移植的那一段程式本身**，而後者**不在那張清單上**（第一次漏的是貼圖整類）。
⇒ 已進 AGENTS：**補集要含三類 —— 輸入／消費者（我們這側的實作）／輸出後處理**；而**每一類輸入都量到相同而輸出不同，那是一個按排除法得到的結論，不是一個還要量的候選**。

### (R4) 裁定
1. **法線讀回：降級、不跑**（兩種結果都不改變下一步，而它要一個 slot ＋ 兩個目標）。保留條件寫在 (R2)。
2. **render state（blend／ZWrite／ZTest／Cull／ColorMask／stencil）先做** —— 純讀、便宜，而它是補集裡最後一個輸入類。兩側都要（參考那份 dump 裡可能已經有）。
3. **render state 也相同 ⇒ 按排除法就是我們移植的那一段** ⇒ 那時做**逐指令比**（我們的 KKUTS 受光段對來源 blob 12 的同一段），不要再去找一個沒想到的輸入。那一步的形式照 254 R3。
4. A 欄那一刀（臉的 row0 回退）照前一則，排在這之後。

## 一之三百七十九　`KKUSS` 兩個 ramp 槽名都不宣告（48 個宣告站當活性）**而它照實寫了「換槽名當載體」那個尾巴**；67 → 2，而剩下那 2 個的主線那一半（12 張）在 F 樹未量 ⇒ 派 A 線把**跨代同名的 guid 列完整列出來**

A 線（兩件純讀，沒改程式）。

### (R1) `KKUSS` 的 ramp：宣告層 0，而尾巴有界
- 版控那份 `KKUSSBindings.inl` 的 **15 個貼圖槽逐個列出**（`_MainTex`／`_NormalMap`×2／`_NormalMapDetail`／`_NormalMask`／`_AlphaMask`／`_ColorMask`／`_DetailMask`／`_LineMask`／`_liquidmask`／`_overtex1-3`／`_Texture2`／`_Texture3`）⇒ **`_RampG` 與 `_RampGx` 一個都不宣告** ⇒ 沒有 `t#` 綁得到 ⇒ 按構造兩個都不取樣。
- **活性正控：同一個 grep 在版控的表裡命中 48 個宣告站**（KKUTS\*／Forge\*／Koikano\*／XukmiItem）⇒ 那個 0 是量到的。整個 KKUSS 族唯一的 ramp 槽是 `KKUSSHairBindings.inl:58` 與 `KKUSSOutlinePrograms.inl:253` 的 `_AnotherRamp`（皮膚那一支沒有）。
- **而它自己寫下那個有界的尾巴**：同一張表上 `_Texture2`／`_Texture3` 能當載體，把一張 ramp 影像用別的槽名送進去取樣 ⇒ 要排除得讀 `KKUSSProgram.inl` 哪一行取樣那兩個槽。
⇒ 已進 AGENTS：**一個「宣告層的 0」排除不了「換一個槽名當載體」**——「綁進 cbuffer 不等於著色器讀它」的前一層。
（`_RampGx` 整條已由 264-44 關掉（參考材質也是 null ＋ decomp 0 筆）⇒ 這一行不承重，而它仍然是一列讀數。）

### (R2) 67 那一格結案：**67 → 2**
三件都有落點 —— 「缺」的定義與「代」在 `75399f7e0`（對的那把尺是庫自己的 `missing.txt`；27 行清單 ＝ 這個 KKS 安裝 68 個相異 archive ＋ 13 個這個安裝沒有的，而 **68 個全部住在這個安裝的 `mods/` 底下、一個都不是另一代**）；5 個候選的定性在 `1267f8524`（3 個是 shader 包、**按宣告不按路徑**；2 個 KK uncensor 是**換代替換**不是缺口）；影響面在 `14b18dd6a`（101 張 0）＋ F 樹 `b4c2c1c0c`（12 張碰到庫缺的是 0 張）。
⇒ **而帳上 18652 行那一句仍然開著**：那 2 個的**換代替換**那一半（不是「缺」那一半）在 12 張 KK 卡上**未量**，而那一族在 F 樹。

### (R3) 派工：把跨代同名的那一組列**完整**出來
帳本 18876 行當時寫到 `HarvexARC.MatCapShader…` 就收尾 ⇒ **一個省略號讓 F 那邊的一行 grep 做不了**。要的形式：一行一個，**package guid ／ 它宣告的身體或部件 guid ／ 兩代各自的 bundle 路徑 ／ 索引裡在的是哪一代**，並帶分母（51 個相異 package guid 裡 25 個「也被某個在索引裡的 archive 宣告」，其中跨代同名的是幾個 ＝ 這張表的行數）；兩代同名**按它住在哪棵樹／哪個資料夾判，不要按檔名或前綴**（它自己那條規矩）。
⇒ 判定力寫進派工：這張表**只說哪些 guid 是歧義的**，說不出「12 張裡有沒有人踩到」——那一半是 B 線在 F 樹上對自己 12 張的 resolve 做一次 grep ⇒ **A 線這一趟的結束條件是那張表本身，不要推影響面**。
⇒ 撞檔：不碰 `face_texture.rs`（B 線那一刀的落點）、`KKRuntimeSharedMaterial.cpp`／`KKUTSProgram.inl`（B 線此刻在量的檔）。

## 一之三百八十　render state 兩側相同（264-47）⇒ **D1 按排除法落在我們移植的那一段**；而 A 欄那一刀 **F 早就落了（`a518cc6aa`，而是我自己放行的）—— 第四次同一條前置沒跑**

B 線兩則（264-30 回顧 ＋ 264-47 `d6142c087`，F 樹本地未推）。

### (R1) 我的重複派工，而這一次我自己是放行者
一之三百七十七 把 A 欄那一刀當成「補一行」派出去，而 **F 樹 HEAD 的 `resolve_face_entry` 兩個分支都有 row0 回退**（`a518cc6aa`，2026-12-08，帳本 264-30；`resolve` 分支在 `lookup_entry` 回 `None` 時退 `vanilla.get(100, 0)` 並印 `… no list row; default head row 0 like the original (<row>)`，注解引用 KK `ChaControl.cs:6721`／`:8576-8591`／`:3582-3588`；同一刀加了 `face compose path=create_skinface|legacy` 那行 print、`SESSION_CACHE_REVISION` 60→61）。`git log -S "default head row 0 like the original"` 只命中那一筆。
⇒ **而那一刀是我自己在一之三百三十五放行的**；更尖的是 AGENTS 那條「一個 no-op 的理由是逐族群的」**正是從那一趟得出來的**，連兩個族群的數字都寫在裡面。
⇒ 已進 AGENTS：**一條規矩不是那一趟做完了的紀錄** —— 規矩要帶來源的 commit 與帳本編號，派工之前搜**識別字**不是搜規矩；而**最容易被重派的是我自己放行過的那一刀**（放行在記憶裡是「我做了決定」不是「它做完了」）。
⇒ **攔住它的是我自己上一則的前置**（「交給另一棵樹之前先讀那棵樹的那個函式」）⇒ 那條規矩付清了一次，成本一行純讀。
⇒ **而 A 線那句「全樹只有一個 row0 回退、沒有任何一筆給 `resolve` 分支加過」在 E 樹成立、在 F 樹不成立** ⇒ 「全樹」要帶樹名（已通知 A 線）。
⇒ **E 缺 `a518cc6aa`（可能也缺 `be62b01ce`）** ⇒ 整合是**雙向**的（E 有 `babfb12a8` 等 F 沒有的）⇒ 已向使用者說明，不自行合併。

### (R2) 264-30 的守門（我要的那幾項它早就量了）
- **行使到**：12 張 KK 卡 **10 張觸發**（c01/02/03/04/05/08/09/10/11/12），**10/10 解析到 row 0 `タイプ０１`**；9 張只有 `head.png` 變；c08 的臉走 ME `MainTex`、輸出逐位元不變。
- **正控**：c06／c07 的 head mod 裝著 ⇒ 逐位元不變。
- **反面臂**：臨時開關拿掉回退，量完已刪。
- **OK 卡族群**：101 張觸發 0，和 A 線一致。
- **一個更正**：KK 下這 10 張修後**仍走 legacy**（KK `mm_base` 的 `cf_m_face_create` 是 `Shader Forge/create_head`），變的是 legacy 內部改走 `ColorMaskTex` 那一支（`:366-391`）⇒ 我寫的「位元組域相乘是剩下的那個差」在 KK 上對應的是**那一支的算式**，不是 `face_create.rs:67-69`，而**那一點沒有再讀**。

### (R3) render state 兩側相同（264-47）
- 原作（讀數，解析 KK 安裝的 `[nHaruka] KKUTS v2.3.zipmod` 的 `kkuts.unity3d` `m_ParsedForm`，pass 2 `FORWARD`）：blend src 1／dst 0／Add／colMask 15（`Blend One Zero`、不透明）、`zWrite 1`、`zTest 4`（LEqual）、offset 0/0、`culling` 名 `_CullMode` 內建值 **0（Off）**、stencil Always 全 Keep、`alphaToMask 0`。
- 我方：KKUTS 走 `BLEND_Masked`（`KKRuntimeSharedMaterial.cpp:716`）、兩面即 Cull Off（`:681`），而 `:458` 每次建材質都拿 parent 資產的 blend／兩面去對這兩個函數、不符回 `nullptr` ⇒ `MID_M_KKUTS_0 parent=M_KKUTS` 建出來了就是這兩個值。
- **沒讀的一格**：原作材質上 `_CullMode` 的執行值（不進 cbuffer）⇒ 它用量級關掉（不透明、寫深度的閉合網格上背面過不了 LEqual，Cull 只影響輪廓與開口）⇒ **照「關掉的是系統性那一份」收下**：D1 不受它影響，**而過渡帶那一類仍然開著**（那一類本來就有自己的分母：邊緣 tile 每像素是內部的 1.8～2.9 倍）。

### (R4) 裁定：輸入類全部關完 ⇒ 去逐指令比，而第三類用符號界先關掉
1. **逐指令比**（我們的 `KKUTSProgram.inl` 對 blob 12），它的順序對（先讀生成器刻意替換的那幾處 `replace_exact_once`，那是我們和來源唯一會不同的地方）⇒ 要求兩件：**那幾處有幾個（分母）**，以及機械翻譯那一半要一個**正控**（比一段沒改過的、得到 0 處不同）—— 少了正控，「相同」和「我的比法壞了」長得一樣。
2. **第三類（曝光／tonemapper）在 D1 上是合法候選**（D1 的尺是逐部件亮度偏移，不是 tile 高通）—— 而它用**符號界**先關掉：unlit 背景板量到我們的輸出轉換**中灰偏亮 +3～4 階**、bloom 又抬亮我們 ⇒ 兩者方向都錯。**而那個界只在中灰這一點成立** ⇒ 要完整關閉，在**膚色亮度**上再放一塊已知的 unlit 色塊量一次（便宜、決定性），排在逐指令比之後。

## 一之三百八十一　逐指令比第一趟就命中「消費者」那一類：**來源 VS 寫兩組世界向量（o3～o6 是轉置的、o3 不帶平移），而 PS 受光段讀轉置那一組 —— 我方兩組都送正確值** ⇒ 登記在讀數回來之前

B 線（時間窗：KK CharaStudio 5～10 分鐘，不占 Unreal slot；跑前複製 BepInEx config、跑完逐字比）。量：c01／c03／c12 每個 KKUTS renderer 的 `localToWorldMatrix`（renderer／transform／rootBone 三個 ＋ 3×3 離對稱多遠）＋ 材質上的 `_CullMode`。

### (R1) 這一筆落在哪一類
它正是**我那張補集清單漏掉的那一類（消費者＝我們這側的實作）**，而排除法上一則才剛把 D1 推到那裡 ⇒ 一趟就命中。

### (R2) 三條腿，而只有一條在這一趟量
- **腿①（讀數，已有）**：原作 pass 2 blob 4 的 VS 寫兩組 —— o9～o12 正確、**o3～o6 轉置**、**o3 不帶平移**；PS 的 `KKUTSProgram.inl:165-323` 讀 o3～o6（暖色係數 ±15%／高光／rim／v3 視線）。
- **腿②（這一趟量）**：KK 畫身體時那個物件矩陣帶不帶旋轉／平移。
- **腿③（未讀，而它承重）**：**我方 PS 那一段實際讀的是哪幾個輸入，而 wrapper 填進那幾個的是哪一組** —— 若產生器把 PS 改成讀正確那一組，則「wrapper 兩組都送正確」是自洽的、**沒有差**；要答它得去看 `replace_exact_once` 那張刻意替換清單裡有沒有這一處（有 ⇒ 它該帶理由；沒有而仍然不同 ⇒ 機械翻譯漏掉的一跳）。

### (R3) 事先登記（在讀數回來之前）
1. **矩陣近似單位（旋轉對稱、平移 0）⇒ 兩組相等 ⇒ 這個候選按構造死**，而那是「角色在原點、靜止姿態」最可能的結果 ⇒ **那個 null 不是量測失敗**。
2. **矩陣帶旋轉或平移 ⇒ 先算不要拍**：拿量到的矩陣 ＋ 已知的光方向（讀卡器的主光在正面視角已對上 Unity `(0,0.643,0.766)`），把那一段的輸出**兩種填法各算一次**，報**符號與量級**。
   - D1 是**我方更暗** ⇒ 原作（吃轉置那一組）**更亮** ⇒ 預期：把轉置那一組餵給那幾個輸入，**我方要變亮**。
   - 量級：D1 ≈ −33/255 ≈ −13%，而暖色係數每通道最多 ±15% ⇒ **量級對得上**；而照「不要因為量級對得上就配一個機制」—— 這一筆的機制是**從 blob 讀出來的**，不是配的，所以它可以當第一候選；而**符號算出來對不上就死**。
3. **符號或量級對不上 ⇒ 候選死，不占任何一趟畫面。**

### (R4) 影響面要按來源數，不按我方數
**來源那一側有幾支 VS 這樣寫兩組** —— 同一個轉置若 `Forge*` 的 VS 也有，則 **D2（頭髮 −5.1 殘餘）／D4（衣服 −1.6／−1.8 殘餘）是同一個成因**；只有 KKUTS 這樣寫 ⇒ 範圍是 KKUTS 族。那是一次純讀（同一套 blob 解析），而它決定這一刀是一格還是三格。

### (R5) 已進 AGENTS
**「我方送的是正確的值」可以正是那個缺陷** —— 忠實意味著重現來源的那個錯，而它在我方每一份輸出上都讀作「我們送對了」，所以沒有任何一道守門會響；和「一個錯的值可以在補償另一個未匹配的成分」**互為鏡像**（那裡是錯的值在抵銷，這裡是正確的值本身就是不忠實）。做法：判「我方與來源不同」要問**來源那一段讀的是哪幾個輸入**；落點是 wrapper 與 `replace_exact_once`；**先算，再拍**。

### (R6) 撞檔與驗證
那一刀的落點是 `KKRuntimeSharedMaterial.cpp`／`KKUTSProgram.inl`（**共用程式**）⇒ 整條驗證行（`cargo check --release` ＋ `--no-default-features` ＋ `OpenKoikatsu` Development ＋ `OpenKoikatsuEditor`，**至少一趟 debug**），而 A 線已被告知不碰這兩個檔。

## 一之三百八十二　跨代同名那張表落了（`820599316`，5 行、5/5 索引那側是 KKS）—— **而第 2 行覆寫的是原版的 `oo_base.unity3d` ⇒ 它的歧義碰到每一張卡的 base**；而「19 個判不出來」形狀一模一樣

A 線（`820599316`、`e18750cd5`，E 樹本地未推）。e-painpoints（五條反面臂全部跑過、讀了輸出）。

### (R1) 我差點記下第五次重複派工，而那是誤讀
A 線回「那張表**上一輪就落完了**」，而 `git log` 的順序是 **`696b71ebb`（我派工）→ `dbdfb244f` → `820599316`** ⇒ **它落在派工之後**，是照派工做的。
⇒ 已進 AGENTS：**帳本永遠落後子線一輪**（子線先落 commit、才落我帳本的散文 ⇒ 散文搜尋在「它剛做完」那個窗口上按構造有盲區，`git log --oneline -15` 一次涵蓋它）；**而「上一輪就做完了」是相對於它收到的那則訊息，不是相對於我派工的那一刻** ⇒ 兩個方向都用 commit 順序核，而後者防的是**一個假的自我批評**（一條記錯的「我又重派了」會讓下一輪的派工過度保守）。

### (R2) 那張表（結束條件達成）
分母自己對帳：55 個 archive 的 package guid 去重 **51 ＝ 26 索引裡一列都沒有 ＋ 25 也被某個在索引裡的 archive 宣告**（工具自己斷言三數相加）；25 逐個分桶 **5（跨代同名）＋1（同一代幾個 archive）＋19（`<game>` 判不出來）＋0 ＝ 25** ✓。掃描範圍：`D:\KoikatuSunshinezz\mods` **7351 個 zipmod／7350 份 manifest 讀到／zip 開啟失敗 0**；索引那側是 `mods_index.db` 的 7296 個 archive 相對路徑。
**5/5 的 `in_index` 全部落在 KKS-only 那一份，KK-only 一個都不在。**
1. `balls.color_match`（部件 guid 0）— 同一個 bundle 路徑逐字相同，222,022 B 對 539,849 B
2. **`KK_UncensorSelector.Base`（部件 guid 0）— `abdata/chara/oo_base.unity3d`，921,531 B 對 1,174,602 B ⚠ 覆寫的是原版的那一個名字 ⇒ 歧義碰到每一張卡的 base**
3. `ucs.evaan_musclebody` — 4 個部件 guid 兩代逐字相同；歧義的是那 4 個同名 bundle，KKS 多出的 2 個不歧義
4. `uncensor.SoS`（部件 guid `SoS`）— 同路徑同檔名，1,138,848 B 對 976,993 B
5. `xukmi.Shaders.VanillaPlus` — **3 個 archive**，而其中一份住在 `…KK_MaterialEditor` 底下卻宣告 KKS ⇒ **按資料夾判代在這一行會判錯**（「一個像代的前綴不是代的標記」）；而 12 個資料夾全部住在這一座 KKS 安裝的 `mods/` 底下 ⇒ **「哪棵樹」在這裡分不開任何一對，分得開的只有 `<game>`**
**控制**：帳上 18115-18118 獨立點名過三對（EV_MuscleBody／UncensorSelector Base／SoS），三對都落在 cross-generation 那一桶；18121-18125 的 `SAC.ucspack`＝`both`、`HarvexARC.MatCapShader`＝兩份都不宣告也逐字落在「判不出來」那一桶 ⇒ 五個桶沒有折成一個。

### (R3) 而「19 個判不出來」不是「19 個沒事」
它們**每一個也是兩個 archive 宣告同一個 package guid、而且只有其中一個在索引裡**，形狀和那 5 個一模一樣 —— 只是 `<game>` 在它們身上是空的（這把尺的分母 **875/7351 ＝ 11.9%**）⇒ 自己一列：**那一維在 11.9% 的 zipmod 上是空的，所以「補 `<game>` 那一欄」只關得掉 5，關不掉 19。**

### (R4) 第 2 行直接碰主線，而它不需要卡片的 resolve
`oo_base.unity3d` 是**原版的**名字 ⇒ 那個 override 對**每一張**卡生效，與卡片有沒有點名那個 package 無關。而參考那一側跑在 **KK 安裝**上（KK 的 Base override 存在）、我方這一側索引裡只有 **KKS** 那一份
⇒ **我方與參考在那個 bundle 上拿到的是不同的位元（921,531 B 對 1,174,602 B）**，而它**不在 uniform／貼圖／keyword／變體／pass／render state 任何一類裡**（那是 bundle 層，不是材質層）⇒ 它是一個**新的未匹配輸入**，而且照「換代替換」那條它**不是結案條件允許的排除項**。
⇒ 派 A 線三件純讀（E 樹，兩份 zipmod 都在這座安裝的 `mods/` 底下）：
1. 我方開卡時那個 override **實際套不套用**（哪一行、`<game>` 有沒有閘）；
2. 兩份 `oo_base.unity3d` 在**我們消費的那幾樣**上差什麼（bundle 內物件名、身體網格頂點數、貼圖清單）；
3. 若差的是身體網格或它的法線 ⇒ **登記方向**，而那和 D1 的尺（逐部件亮度偏移）對不對得上要先算，不要先拍。
⇒ B 線那半（12 張的 resolve 對那 5 個）**只對第 1、3、4、5 行需要**，排在它的逐指令比之後。

### (R5) e-painpoints
五條反面臂全部跑過**並讀了輸出**，各自 `EXIT=101`、各自的訊息；注解裡那句**未經執行的「臂跑過了」已就地換成實際印出來的那幾句** ⇒ 照「一條只被寫下來、沒有被讀過輸出的臂，和一條訊息自相矛盾的臂長得一模一樣」。`cargo check --release --lib --tests` 與 `--no-default-features` 都 0。
**而它自己抓到一個錯**：那三個具名測試只 `1 passed` —— 另外兩條住在 `appearance::accessory_ops::tests::`，它給的是 `appearance::tests::` ⇒ **那兩個名字按構造一條都選不到** ⇒ 這是「一道具名守門印的 `passed=N`，非零也可能小於滤器數 ⇒ 斷言 `passed == 預期條數`」那一條的**第二次付錢**，而這一次抓到它的是它自己。
⇒ 要它用更正後的路徑重跑並報 **`passed=3`**；而那個數字要寫進驗證行，不要只寫「三道守門綠」。

## 一之三百八十三　逐指令比：`.inl` 對來源 0 行不同（帶分母、正控、反面臂）—— **而讀卡器實際用的那個資產對 `.inl` 差 30 行，其中 28 行是取樣器改名** ⇒ 那 30 行排第一，不是我排的第三類

B 線（264-48，`f9af1bd19`；KK 一趟 `KKRMat1208`，F 樹本地未推）。

### (R1) 那一節做得乾淨，而它的標題只對 `.inl` 成立
- **分母**：產生器全檔刻意替換 **2 處，都在 outline VS；ForwardBase PS 0 處**。
- **正控**：從 KK 安裝的 zipmod 重取 blob 12，SHA 與 `.inl` 第一行相同；重新翻譯 681 行對 `.inl` 681 行 **0 不同**。
- **反面臂**：改一行（`-v3`→`-v9`）⇒ 報 1 行不同。
- **而讀卡器實際用的 `StreetDisplay27/M_KKUTS.uasset`（Custom 節點直接從檔案取出）681 行裡 30 行和 `.inl` 不同**：28 行**取樣器改名**（借槽的 `SamplerN` → 每張貼圖自己的 `TextureNSampler`）、1 行 `ok_atten`、1 行 `return float4(o0.rgb,1.0)`；wrapper 逐字等於 `:703`。
⇒ 已進 AGENTS 兩條：**①一個「用同一個翻譯器再翻一次、0 行不同」的正控是那個翻譯器的不動點** —— 它證明決定性（並關掉「有人手改過」），**不證明翻譯器對**（B 線自己寫了這一句）；**②逐指令比要比實際被跑的那一份**，而「只是改名」不是無害的（第三欄 `-1` 正是借槽，換成自己的 sampler **會改過濾與 wrap**，而那在位元與 uniform 的比對上按構造看不見）。

### (R2) 腿③與腿②都答了，而那個候選按登記的第 3 支死
- **腿③**：不在替換清單上；PS 照來源讀 `v3`～`v6`，wrapper 兩組都填正確世界值 ⇒ **差是真的**，不是自洽那一支。
- **腿②**（c01／c03／c12，config 3315＋plugins 510 **0 differ**）：身體 renderer **旋轉單位、平移 (0, 1.1435, 0)**；rootBone `cf_j_hips` 等向縮放；3×3 asym **0**。**反面控制：`n_tang` 的 root asym 0.676 ⇒ 那把尺會報非零。**
  ⇒ **法線框架兩組相同**；只有 o3 不帶平移 ⇒ 原作 `v3` ＝ 世界減約 1 m，而 `v3` 唯一的讀取點是 `:176` 的視線向量（rim／高光／視差）。
  ⇒ 同一趟讀到原作 **`_CullMode=0`** ⇒ 264-47 那一格補上了。
- **臂**（c01／c03，合成基底，log 確認補丁上了 `M_KKUTS`）：身體 Δ **c01 −0.01／−0.03／−0.03、c03 0.00** ⇒ **登記的第 3 支（符號與量級對不上）⇒ 這個候選對 D1 死**。臂在我那一則到之前就在跑，而結果落在第 3 支 ⇒ 沒多占畫面（它照實說了順序）。
- **而臉（同一材質）Δ −0.1～−0.3、往離參考的方向** ⇒ **補丁到得了，身體那一段是被遮罩壓掉的**（那是這一臂的活性證明）。

### (R3) 由此立一列：忠實性不成立，而畫面影響已知
我方 wrapper 把**正確的**世界值填給 `v3`～`v6`，而來源那一段讀的是**轉置、且 o3 不帶平移**的那一組 ⇒ **我方不忠實**，修法明確（填轉置那一組）。
畫面：身體 ≤0.03 階、臉 −0.1～−0.3（**往離參考的方向**）⇒ 照「一個忠實的修法讓畫面變遠 ⇒ 另一個成分未匹配」，**不可以因此回退**；而**臉那個 −0.3 要先量 Δ 自己的底**（跨位移的變化 ＋ 每格的底）才讀得成「變遠」—— 在那之前它是一個未判的小量。排在主線之後。

### (R4) 影響面（按來源數），而它有兩個具名的洞
掃了 **22 個 shader、60 個 pass**：轉置寫法**只在 KKUTS 族（6 個 pass）**，`mm_base` 的 `Shader Forge/main_skin` 等 **0**。
洞①：**D2／D4 用的 Forge `main_hair`／`main_item` 在各部件 bundle，不在掃描範圍內 ⇒ 未判**。
洞②：**每個 pass 只取第一個 VS ⇒ 這是下限**。
⇒ 兩個洞都寫進那一列；而候選對 D1 已死 ⇒ 不為此再掃。

### (R5) 裁定：那 30 行排第一，而第一問不是「它們寫什麼」
B 線建議先做膚色亮度那一塊（便宜、決定性、不重疊）—— 而照「排序不要按成本，按決策價值」：
1. **那 30 行排第一。** 它是**已經量到存在的差**、落在排除法指出的那一類（消費者）、而它的機制（借槽 sampler → 每張自己的 sampler ⇒ 過濾與 wrap）**在至今每一個比對上按構造都看不見**；而第三類那邊已有的兩筆讀數**方向都錯**（中灰偏亮 ＋ bloom 抬亮）。
   **而第一問是那個資產的來歷** —— 誰、哪一天、哪一版產生器烘的，對 `.inl` 那一版比一次：**資產是舊的 ⇒ 那 30 行是過期，修法是重烘**（而那會同時改畫面）；**是刻意的 ⇒ 那 28 行要逐行讀出兩邊各自解析到哪一組 sampler state（過濾、wrap、mip）**。一次讀，而它重排後面每一步。
2. **膚色亮度那一塊排第二**（保留，理由不變：它把第三類從「在中灰這一點方向錯」升級成完整關閉）。
3. `v6`／`v12` 手性、翻譯器本身的語義 —— 跟著 (1) 的結果走：(1) 若定位到 D1，這兩件降級成自己一列。

## 一之三百八十四　四個 package guid 的點名 **0/12**（活性：`LocalSlot` 數對上帳本的 resolve 數）—— **而那把尺只關得掉五行裡的三行**：覆寫原版路徑那一行按構造不適用，shader 包那一行按構造是瞎的

B 線（264-49，`cafda58b5`，F 樹本地未推）。

### (R1) 讀數與它自己的限定
- 量法：c01..c12 整檔位元組搜尋；**活性證明**＝逐張卡的 `LocalSlot` 數（一個 resolve 一個）c01 **171**／c03 **169**／c10 **172**，和帳上的 resolve 數相同 ⇒ **這個搜法看得到 resolve，那個 0 是量到的**。
- `ucs.evaan_musclebody`／`uncensor.SoS`／`xukmi.Shaders.VanillaPlus` 精確命中 **0**；`balls.color_match` 精確 **0**（c12 那一筆子字串命中是 UncensorSelector 的 `BallsGUID = bp.balls.color_match`，**BetterPenetration 那一個、另一個 package**）。
- **而它自己寫下那個限定**：這只搜「卡片點名」；覆寫原版路徑的那一種，點名的 0 說明不了它生效沒有（`KK_UncensorSelector.Base` 在 12 張裡**也是 0**）；而那四個 package 有沒有覆寫原版路徑**是 A 線那張表的欄位，它沒讀**。

### (R2) 逐行配尺（這一列 0 的真正結論）
| 行 | 它的 bundle 路徑 | 它靠什麼被點名 | 0/12 關得掉嗎 |
|---|---|---|---|
| 1 `balls.color_match` | `abdata/chara/balls_color_match.unity3d` | guid resolve（自己的名字） | **關掉** |
| 2 `KK_UncensorSelector.Base` | **`abdata/chara/oo_base.unity3d`（原版）** | 覆寫，對每張卡生效 | **按構造不適用** |
| 3 `ucs.evaan_musclebody` | `oo_base_musclef`／`musclef2`／`muscleM`／`muscleSFF` | guid resolve | **關掉** |
| 4 `uncensor.SoS` | `abdata/chara/deathweasel/sos_dick.unity3d` | guid resolve | **關掉** |
| 5 `xukmi.Shaders.VanillaPlus` | `abdata/chara/xukmi/shaders/vanillaplus.unity3d` | **ME 的 shader 名字** | **按構造是瞎的** |
⇒ 已進 AGENTS：**一張表的每一行要各帶它自己的尺**；對整張表用同一把尺會得到一整列 0，而**同一列 0 在這裡有三種意思**。
⇒ **而上面那一欄「它是不是覆寫原版路徑」我是按路徑與後綴讀的 ⇒ 那是推**；權威是基礎庫的原版 catalog ⇒ 補進 A 線的佇列（它正在讀 `oo_base`，同一塊）。

### (R3) 第 5 行不關，而它不碰 D1
shader 包由 ME 的名字要求 ⇒ 我們早就有證據它被行使（c08 的 `cf_m_eyeline_00_up` 要 `xukmi/EyeWPlus`／`SkinPlus`，c03 的眼線；101 張 OK 卡上 `want=xukmi/*` 10465 行）。
而**兩個不匹配疊在這一行上**：**代**（索引裡只有 KKS 那一份，KK-only 那一份不在）＋**版本**（這座 KKS 安裝是 1.7.2 兩份，而**參考那台 KK 裝的是 Vanilla Plus 1.3.1**，而帳上量過 KK 1.3.1 與 KKS 1.7.2 **不是同一支程式**：Forward 332 條／`cb0[46]` 對 442 條／`cb0[55]`，所有 blob 的 sha 都不同）。
⇒ **而它掛在眼線上，不是身體** ⇒ 它**不是 D1**，它併進 c08 眼線那一列（參考那側載入成功、我們擋在白名單外）。

### (R4) D1 的下一件已經裁了
我上一則（一之三百八十三）已經裁：**那 30 行（資產對 `.inl`）排第一，而第一問是那個資產的來歷**；膚色亮度那一塊第二；`v6`／`v12` 手性與翻譯器語義跟著 (1) 走。B 線那一則是在我的裁決到達之前寫的 ⇒ 重說一次就好，不是一個新的未決。

## 一之三百八十五　那 30 行的來歷：**資產不舊、那 30 行是刻意的、28 處改名逐處按構造忠實** —— 而剩下的差移到「兩側持有者那張貼圖自己的取樣狀態」

B 線（一之三百八十五／三百八十六，F 樹本地未推）。

### (R1) 來歷那一問答完了（我上一則排第一的那一問）
- `StreetDisplay27/M_KKUTS.uasset` **只有一個提交 `37c3e7df8`**（2026-11-09，Ermin610），**和 `KKUTSProgram.inl`／`KKUTSBindings.inl` 同一個提交**。
- 產生器 `PrepareRuntimeSharedMaterial.cpp` 之後的改動（11-11 三筆、12-08 `-MissingOnly`）**全在新的旗標之後**（`-LitOnly`／`-BiasOnly`／`-MissingOnly`）⇒ 預設那條路對 KKUTS 沒變。
- 資產裡的 wrapper 逐字等於今天的 `:703`，程式等於今天的 `.inl` ⇒ **今天重烘會給出同樣的文字**。
⇒ **二分的答案是「刻意的」** ⇒ 不是過期、不必重烘 ⇒ 下一步是那 28 行逐行讀，照登記。

### (R2) 那 28 行逐行讀完了，而它們是忠實的
- 改名規則（`:275`）：對每張 `Sampler>=0` 的貼圖，把 `SamplerN,` 換成 `Texture{index}Sampler,`，index 是**持有者**的。
- 逐處列 28 次取樣，**28/28 都對上持有者**（s13→`_MainTex`(16)、s14→`_NormalMapDetail`(20)、s12→`_overtex3`(13)、s0→`unity_ProbeVolumeSH`(10)…）。
- Unity 的語義正是如此：借用者用 `sampler_<持有者>`，**狀態來自持有者那張貼圖** ⇒ **改名這個變換本身沒有差**。
⇒ 借 s13（`_MainTex`）的 8 個：`_DetailMask`×3、`_ColorMask`、`_liquidmask`、`_LineMask`、`_RampGx`、`_NormalMask`；借 s14（`_NormalMapDetail`）的 4 個：**`_NormalMap`**、`_AlphaMask`、`_Texture2`、`_Texture3`。

### (R3) 而它從側面碰到一個已知的缺陷 —— **而那個後果沒有人量過**
我方 `_NormalMapDetail` **沒綁**（264-4x：送出的槽裡 0 筆，那一列已知、理由是專用欄位綁在死名字 `_NormalDetail` 上）
⇒ **同一件事有第二個後果**：借它 sampler 的那 4 張（**含身體法線**）的取樣狀態跟著退到預設資產 `T_bump`（1x1）。
⇒ 進 AGENTS：**一個「我方沒綁那一槽」的缺陷，後果不只「那一份不進畫面」——借它 sampler 的那幾張也跟著退**，而那在「送出的槽裡 0 筆」上看不見。

---

## 一之三百八十六　原作那一側的取樣狀態**全是預設** —— 而我方那一側的生死不在那張資產上，**在 SamplerSource**

### (R1) 讀數（`KKSmp1208`，c01／c03，config 3315＋plugins 510，**0 differ**）
- **每個持有取樣器的貼圖都是 `Bilinear`、`aniso=1`、`mipbias=0`。**
- address：**s13 的持有者 `_MainTex` 是 `Clamp`**；**s14 的持有者 `_NormalMapDetail`（1024² RT）與其餘持有者是 `Repeat`**。
- 它自己接著跑一趟（c01、約 3 分鐘、不占 slot）補 `QualitySettings.anisotropicFiltering` —— 上一趟那一行只在 `--uniforms` 時才印、**沒印到**，而它會蓋掉每張貼圖的 `aniso=1`（帳上 12-02 那一條：`m_Aniso` 全是 1 而 `ForceEnable` 會覆寫它）⇒ **對的補讀**。

### (R2) 我的裁決：**我方那一側要讀的是 SamplerSource，不是那張資產**
`Texture{N}Sampler` 在 UE 綁到哪一個 sampler 由那個 `TextureSampleParameter` 節點的 **SamplerSource** 決定：
`SSM_FromTextureAsset` ⇒ 用資產的設定（`T_bump` 的）；**`SSM_*_WorldGroupSettings` ⇒ 資產的設定根本不生效**，wrap 由群組寫死
⇒ **那時「`T_bump` 是 1x1」按構造不影響，整條候選當場死** ⇒ 那一跳**免費，而且決定生死** ⇒ 先讀它，再讀資產。
⇒ 進 AGENTS：**一個 sampler 的名字要能指回它的 SamplerSource**（「一個槽名要能指回哪一行取樣它」的姊妹條）。

### (R3) 而**按量級**先登記（否則「有差」會被讀成「找到 D1 了」）
原作全是預設 ⇒ 最可能是我方也一樣、**差為 0**（那是一個有價值的關閉：D1 的候選清單再少一條）。
而若有差，**差在 address mode**（`_MainTex` 的 `Clamp` 對我方可能的 Wrap）
⇒ **它只在 UV 出界的那些像素上 ⇒ 邊緣，按構造解釋不了 D1 那個整片 −33 的偏移**。
⇒ 逐行的尺（照一之三百八十四）：`_RampGx` 兩側都畫宣告預設 `white` ⇒ **白 ramp 上 Clamp 對 Wrap 按構造沒有差**，那一格自己關掉；`_DetailMask`／`_ColorMask`／`_LineMask`／`_NormalMask` 要問 UV 出不出界。

### (R4) D1 的順序
(1) 我方的 SamplerSource ＋ 生效的 filter／address／bias，兩側逐持有者並排（s13 與 s14 是**兩行、兩把尺**）。
(2) 膚色亮度那塊已知 unlit 色塊（把輸出轉換那一類從「中灰處方向錯」升級成完整關閉）。
(3) `v6`／`v12` 手性與翻譯器語義。

## 一之三百八十七　取樣狀態那一格：**關閉的結論留著，而那個量級論證不成立 —— 依據換成 12-04 的 mip 0 讀數**

B 線（264-50，`397c2908f`，F 樹本地未推）。來歷與 28 行那兩節見一之三百八十五。

### (R1) 它的量級論證我不收
它寫「filter／wrap／aniso **只改取樣核的形狀，不改平均值** ⇒ 系統性那一份關掉」。
**那句話只在那個量被線性消費時成立，而一條法線按構造不是**：`normalize → max(0,N·L) → ramp`，**三步都非線性**
⇒ `normalize(平均的法線) ≠ 平均的正規化法線`；一個更寬的核把法線平均得更平 ⇒ 受光往平均收
⇒ **按 Jensen 平均值跟著變，方向由 ramp 在暗部的曲率決定** ⇒ **核變寬可以是一個單向的亮度偏移**。
而同一趟它自己寫著「原作被強制到哪一級是**推的**」⇒ **兩側的核寬度沒有可比的讀數**，
而「兩邊都開著各向性」只說同方向、不說同寬度。
⇒ 進 AGENTS：**寫「這一項不改平均值」之前，把那個量的消費鏈逐步寫出來並標線性或非線性**；
有任何一步非線性（`normalize`／`max`／`saturate`／ramp／tonemap／`pow`）⇒ 那句話不成立。

### (R2) 而正確的關閉理由已經在帳上，而且是量到的
12-04 毒化 `_NormalMap` 的 mip ≥1 ⇒ **317 個像素差超過 80，全在輪廓那些掠射角**
⇒ **身體正面的像素只採 mip 0** ⇒ **核寬度（mip／aniso）在這個取景上按構造只碰輪廓**
⇒ 照「一個理由被換掉的刀，順序可以不變，而帳上要寫新的那個理由」：**結論留著，依據換掉。**

### (R3) 殘餘（它自己也列了兩格）
- **mip 0 上的 filter**（Bilinear 對 Point）：mip 0 那一筆**關不掉它**，而階梯化同樣過那三步非線性 ⇒ 開著，一次純讀（`T_bump` 的 filter ＋ 我方那個 sampler 生效的 filter）。
- **address**（我方 `_MainTex` 的 wrap 對原作的 `Clamp`）：開著，而已登記只碰 UV 出界的邊緣。
- **而 SamplerSource 那一跳仍然沒讀** ⇒ 每一句「我方的設定來自 `T_bump`」還是推的。

---

## 一之三百八十八　第三類（輸出轉換）**對 D1 完整關閉** —— 而它同時把那個「+3～4」收回成另一條路的性質

B 線（264-51，`4f99ac15b`，F 樹本地未推）。

### (R1) 做法比我登記的那一個強
我登記的是「在膚色亮度放一塊已知的 unlit 色塊」。它做的是**把被測材質自己的輸出換成已知的灰階**
（既有的 `OK_KKUTS_DEBUG=o0.xyz=floor(frac(v1.x)*8)/8`，**不必建置**，log 確認臂上了）
⇒ **量的正是 D1 那把尺走的整段**（身體材質的輸出 → PNG）。
讀數（c01 full／torso，R=G=B 直方圖峰）：**0／99／137／165／188／208／225／241**
對純 sRGB 編碼的期望 0／99.1／137.0／164.7／187.5／207.2／224.6／240.4 ⇒ **8/8 在 ±1 階內，膚色那一段也一樣**
⇒ 登記的第 1 支 ⇒ **第三類對 D1 完整關閉。**

### (R2) 而它更正了我寫在 AGENTS 的一句
「unlit 背景板量到我們的輸出轉換在中灰偏亮 +3～4 階」—— **那是 `MakeSolidMaterial` 那條路的性質**，
**身體材質那條路量到 0**（兩條路為什麼不同**未判**，不影響 D1）。
⇒ 進 AGENTS（兩處就地加範圍）：**一個「全域成分」的讀數要在被測的那條路上取** ——
一塊已知色的 unlit 板是**另一條材質路**，而它的讀數在「我們的輸出轉換」這句話上長得一模一樣；
而**最強的形式是把已知值放進被測那條路自己的輸出**。

### (R3) D1 的狀態與我裁的下一件
輸入、程式本體、取樣器（R2 的殘餘除外）、`v3`、輸出轉換都對上或不是成分 ⇒ **差在 `o0` 本身**。
它列四個候選並問我排哪一件。**我裁：先讀兩側的 `colorSpace`（Gamma 對 Linear）**，一次純讀，三支都先算好：
- 原作 **Gamma** ＋ 我們 **Linear** ⇒ 算：albedo 0.5、N·L 0.8 ⇒ gamma `0.5×0.8=0.40`（位元組 102）對 linear `0.5^2.2×0.8` 再編碼 `=0.457`（116）⇒ **我方更亮** ⇒ **按符號解釋不了 D1，這個候選當場死。**
- 原作 **Linear** ＋ 我們等效於在已編碼位元上乘（帳上 12-08 臉的 compose 正是這一族）⇒ **我方更暗** ⇒ **方向對，第一候選。**
- 兩側相同 ⇒ 不是成分。
⇒ 而這一讀**同時覆蓋它列的 (4)「參考那一側的輸出路」**：`colorSpace` 正是那條路的全局開關；
若它是 Linear，就照它對我方做的同一套逐級量原作那一側。
⇒ 旁證（只記、不推）：D2／D3／D4 **全部同向**（我方更暗 −15／−8／−6）⇒ 和一個全域的色彩空間差相容；
**而 −33 對 −6 差 5 倍 ⇒ 那個散布說它不是唯一的成因**，共同的那一份才可能是它。
⇒ 之後：(1) 頂點法線／切線讀回（264-46，降級未作廢，需要主控台指令＋兩個目標＋占 slot）→ (2) `v6`／`v12` 手性 → (3) 翻譯器逐指令語義。

## 一之三百九十　SamplerSource 那一格**整個關掉** —— 而它更正了我那條規則的例子，分母從「整片身體」收到**一張卡的 overlay**

B 線（264-52，`d0687b084`，F 樹本地未推；動了 `OKMaterialProbe.cpp`，兩個 UE 目標都建過）。

### (R1) 我裁的那一跳答完了，而答案是「用資產的設定」
產生器給 Custom 節點的是 `TextureObjectParameter`，它的 `Compile`（`MaterialExpressions.cpp:4134`）**不帶 SamplerSource**，預設 **`SSM_FromTextureAsset`**（`MaterialCompiler.h:348`）；Custom 節點傳的是 `<param>Sampler`（`HLSLMaterialTranslator.cpp:14401-14406`），**沒有共用取樣器的替換**
⇒ 狀態就是執行期綁在那個參數上的那張貼圖自己的設定 ⇒ **我那一跳的裁決方向對，而它沒有停在那裡，接著把兩側逐持有者並排。**

### (R2) 逐持有者並排 ⇒ 兩行都關掉
| 持有者 | address | 過濾 |
|---|---|---|
| s13 `_MainTex` | **兩側都是 Clamp** | 我方 Default→`AnisotropicPoint`／原作 Bilinear ＋ 品質 `ForceEnable` ⇒ **兩側都開了各向性**（照 12-02，`D3D12State.cpp:262` 同一個 case） |
| s14 `_NormalMapDetail` | 我方 Wrap／原作 Repeat ⇒ **相同** | 同上 |
⇒ **我 (4) 問的「那幾張的 UV 出不出界」不必問了**：address 兩側相同。AGENTS 那一段已就地從「仍然開著」改成關掉。

### (R3) 而它更正了我那條規則的例子 —— 機制留著、例子換掉、分母收小
我寫「我方 `_NormalMapDetail` 沒綁 ⇒ 借它的 4 張（含身體法線）跟著退」—— **c01／c03 上我方那一槽是綁著的**（1024² sRGB）⇒ 那 4 張**沒有退**。
帳上「送出的槽裡 0 筆」那一筆量的是 **c10**，或之後有一刀補上了 ⇒ **未判**（這是「一句寫進帳上而沒有範圍的結論」第 N 次，而這一次缺的範圍是**卡**）。
⇒ **真正的分母**：有借用者的持有者 **3** 個，我方沒綁的 **1** 個（s12 `_overtex3` ＝ `T_black`），而它的借用者 `_overtex2` **只在 c03 有實際貼圖**（overlay）⇒ 影響面從「整片身體」收到**一張卡的 overlay**；原作 `_overtex3` 的狀態沒讀 ⇒ **留一列**。
⇒ AGENTS 的那個括號已就地換成這一段（照「一條規矩的例子錯了，傳得比一支錯的程式更遠」）。

### (R4) 而那個被退回的論證，同一輪第二次
它第 4 點寫「兩側被強制到幾級各向性都沒讀，**按『均值不變』不影響 D1**」—— **那正是我上一則退回的那句話**。
⇒ **結論仍然對，依據換成那一筆讀數**：各向性只在 texel footprint 拉長時才取多樣本，而那正是高 mip 的情形 ⇒ **「身體正面只採 mip 0」同時關掉各向性的級數**。
⇒ 進 AGENTS：**一個被退回的論證，要連同它所有相鄰的格子一起重新配依據** —— 只退回發現它的那一格，它會在相鄰那一格原樣再用一次，**而那一次看起來是一個新的讀數**。

### (R5) 時間窗（不記成它沒照辦）
它末尾寫「照你的排序，下一件是 `v6`／`v12` 手性與翻譯器語義」—— 而我上一則（一之三百八十八）已把 **`colorSpace`** 裁成第一。它那一則寫在我的訊息之前（第 4 點還掛著被退回的論證即為證）⇒ **重說一次就好**，照「一句『上一輪就做完了』是相對於它收到的那則訊息」的對稱面。

### (R6) 整合清單又長了一筆
`ok.Mat show` 新印 `filter`／`address`／`lodbias`／`resolved`（`OKMaterialProbe.cpp`）**只在 F 樹** ⇒ E 樹沒有這個儀器。

## 一之三百九十二　`colorSpace` **兩側都是 Linear** ⇒ 登記的第 3 支（不是成分）—— 而參考那一側的輸出路**兩層都已封閉，那 8 塊方塊不做**

B 線（264-53，`b0006b7d6`，F 樹本地未推；純讀，沒有新跑）。

### (R1) 讀數
- 原作：texinfo 第一行 **`colorSpace Linear`**（`KKUni1208`、`KKSmp1208` 兩趟都有）。
- 我方：UE 線性；264-51 量到身體那條路是**精確的 sRGB 編碼**。
⇒ **登記的第 3 支（兩側相同 ⇒ 不是成分）** —— 我那三支算好的分支裡，中灰 102 對 116 那個「我方更亮」的情形沒有發生。
- 而它順手排除了**輸入端**那一支：`D1Uniforms1208.tsv` 的 `linearised` 欄把原作材質存的 gamma 值先線性化再比 ⇒ `_Color`／`_1st_ShadeColor`／`_2nd_ShadeColor`／`_HighColor`／`_MatCapColor` **全部 same（maxdiff ≤5.1e-7）**；貼圖兩側都是 sRGB 解碼（原作 `rt_sRGB=True`、我方 sRGB 旗標）。

### (R2) 它問「要不要在 KK 探針裡擺 8 塊 unlit 灰階方塊逐級量」—— **不做，而理由要寫出來**
**「輸出轉換」要分兩層**：
1. **framebuffer 的編碼**（兩條材質路共用）—— **已經量到**：清除色 `Color.gray` → PNG **128**，而 `colorSpace Linear` 下 `Color.gray` 當 sRGB 0.5 ⇒ 線性 0.2159 ⇒ 寫 sRGB RT ⇒ 編碼回 128 ✓ ⇒ **純編碼**。而**清除不經 shader ⇒ 那一點量的正是這一層**。
2. **材質裡的最後一段**（逐路不同）—— 原作那一側**已經由逐指令比封閉**（264-48：`.inl` 對來源 681 行 0 不同）。
⇒ **兩層都封閉，而那 8 塊方塊只會重新量第 1 層** ⇒ 照「一個兩種結果都不改變決策的量測，不值得花成本」。
⇒ 殘餘：**後處理**（已有讀數 —— 參考的比對圖是未調色的 `shot-head.png`，AmplifyColor 不在那一格）。
⇒ 進 AGENTS，並就地補完我上一則那條（「一個全域成分的讀數要在被測的那條路上取」）：
**我方兩條路的 +3～4 對 0 正說明那個差在材質裡，不在 framebuffer。**

### (R3) 時間窗（這一次是我的）
我上一則列的殘餘裡「SamplerSource 那一跳仍然沒讀」**是過期的** —— 264-52 已經讀碼（`SSM_FromTextureAsset`）並逐張印出我方狀態 ⇒ 那一格拿掉。照「帳本永遠落後子線一輪」，而**這一次落後的是我**。

### (R4) D1 剩下的三件，而我裁的順序換了
輸入（uniform／貼圖／ramp／keyword／變體／pass 數／render state／**顏色的線性化**）、程式本體（逐指令）、取樣器、`v3`、輸出轉換（**兩側**）⇒ 全部對上或不是成分。
剩下的三件**都在頂點屬性或翻譯器那一層**，而我把**手性排到頂點法線讀回之前**：
1. **`v6`／`v12` 手性** —— 而**第一步是一次純讀、不占 slot**：臉 `_NormalMap` 那一刀（A′）已落，而落刀之前量到「切線 y 參考 **−0.017** 對我方 **+0.459**」並歸因給 sRGB 旗標 ⇒ **修完之後那個切線 y 應該對上**。
   - 對上 ⇒ 手性沒問題，往下走。
   - **還是不對 ⇒ 手性是第一候選，而它是系統性的**（一個反掉的手性是一個符號，不是 1/127 的雜訊）⇒ 它解釋得了一個單向的偏移，而 264-46 的降級**只關掉了系統性的那一份裡的 8 位打包**，明寫「隨機的那一份仍然在」。
   - 而 AGENTS 已記著 UE 會套 `(X,Y,Z)→(−X,Z,Y)` 與 `w<0 ⇒ bFlipTangentY` ⇒ **那個轉換的正確性沒有被量過。**
2. **頂點法線／切線的讀回**（264-46，降級未作廢）—— 要主控台指令 ＋ 兩個目標 ＋ 占 slot ⇒ 排在純讀之後。
3. **翻譯器逐指令語義** —— 成本最高（逐指令對規格人工核），而它的前提是別的都排除了 ⇒ 最後。

## 一之三百九十三　**我上一則用一個點把一趟量測裁掉，那是錯的** —— 一個點證明不了一條曲線，而我方那一側量的正是 8 級

協調者自己的錯。B 線的那一趟（264-54，原作那一側的 8 級灰階，c01、約 5 分鐘、不占 slot）**放行**。

### (R1) 我錯在哪
我上一則（一之三百九十二 R2）寫「清除不經 shader ⇒ 那一點量的正是 framebuffer 那一層，**而且它是純編碼**」
⇒ **前半對，後半假**：它只證明**在 0.5 這一點**相等，而「編碼 ＋ 一條在 0.5 恰好相等的曲線」**給出同一個讀數**。
⇒ 而更尖的是：**我方那一側量的正是 8 級**（264-51）⇒ 那張兩側並排的表**一側 8 級、一側 1 點**
⇒ **按我自己在同一則裡引用過的規矩（「一張兩側並排的表，只要有一側的欄位沒讀完，它就不是封閉的」）它不是封閉的。**
⇒ 而「一套對稱的儀器在其中一層已經封閉時是純成本」這個理由，**只在兩側的樣本都跨過值域時才成立。**

### (R2) 而子線登記的三支裡，第三支正是我漏掉的那一支
它拍之前登記（`scratchpad pred264_54.md`）：
1. 8/8 在 ±1 內 ⇒ 純編碼，關掉這一格；
2. 整體偏一個方向 ⇒ 是原作那側的成分；
3. **只在某些級偏 ⇒ 非線性的輸出轉換**。
⇒ 第 3 支按構造是**一個點看不見**的那一種 ⇒ **它正是那一趟存在的理由。**
⇒ 進 AGENTS：**凡是主張一條轉換是純編碼、線性、恆等或單調，樣本要跨過它的值域**；一個點只能寫成「在 x 這一點相等」。
（和「一個比較通過時，問那個相同發生在哪一點，而那一點退不退化」同一族，**而這一條更強：不管退不退化，一個點按構造答不了曲線的形狀**。）

### (R3) 三支的後續我先登記
- **第 3 支成立** ⇒ 那是一條非線性的輸出轉換，**而它對 D1 是合法候選**（D1 的尺是逐部件的亮度偏移，不是 tile 高通 ⇒ 全域的輸出轉換不被按構造拿掉，照「一把尺決定哪一類候選是合法的」）；**方向要同時報** —— 原作偏亮 ⇒ 我方更暗 ⇒ **方向對，升成第一候選**；原作偏暗 ⇒ **按符號死**。
- **第 2 支成立** ⇒ 它和「那條 unlit 材質路自己多了什麼」**分不開**（正是我方 `MakeSolidMaterial` 那條路 +3～4 的鏡像）⇒ 要再問一次它是 framebuffer 還是那條 unlit 路；**而身體那條路的最後一段已由 264-48 封閉 ⇒ 那一問只影響歸因，不影響 D1 的候選清單。**
- **第 1 支成立** ⇒ 這一格關掉，而**那時它才真的封閉**（兩側都 8 級）。

### (R4) 儀器的分寸（照收）
`--ladder`（`OK_KK_LADDER=1`）在截圖相機前、畫面上緣 10% 擺 8 塊 unlit 方塊（`Hidden/Internal-Colored`，`_Color` 設成 k/8 的 gamma 值，線性化後正好 k/8）；**shader 找不到就印 FAILED、那一趟作廢** —— 那是「量測的解析失敗絕對不能產生一個通過的值」做對的樣子。
runner 照常備份並逐字比 BepInEx config。

### (R5) 手性那一格
照舊排在這一趟之後，仍然是一次純讀、不占 slot（一之三百九十二 R4）。

## 一之三百九十四　第四類（參考那一側的輸出路）**關掉** —— 而它另記的那一列 `.graded` 不是雜項，**是 c09／c12 兩條符號相反的列的第一候選**

B 線（264-54，`a6904b761`，F 樹本地未推）。那一趟正是我上一則更正後放行的。

### (R1) 讀數：登記的第 1 支
原作 `.shot-*.png` 8 級 **0／99／137／165／188／207／225／241**，期望（純 sRGB 編碼）0／99.1／137.0／164.7／187.5／207.2／224.6／240.4
⇒ **全部在 ±1 階內**；**full／head／torso／back 四個視角逐值相同**，每塊 441 個像素同值、R=G=B。
我方（264-51）只有 5/8 差 1 階（208 對 207）⇒ **兩側輸出路相同 ⇒ 第四類關掉。**
正控：`shots.tsv` 印出 `Hidden/Internal-Colored` 與 8 個上傳值、cullingMask 含層 10；角落清除色仍是 128。
KK 那一趟：config 3315／plugins 510 **都 0 differ**，`DefaultGame.ini` 的 hash 沒變。
⇒ **而這一筆回頭證明我上一則的更正是對的**：那一趟不是對稱性的練習，它把第 1 層從一個點擴成整個值域。

### (R2) 它另記一列給我歸類 —— 而我把它**升級**
`.graded.png`（AmplifyColor）是**強烈的非線性調色**：8 級 **0／32／94／137／171／198／222／244**，
低端壓很多（99→32、137→94）、高端抬一點（241→244）、**帶色偏**，清除色變成 **(100,80,94)**。
它寫「合成基底對照的是原圖 `.png`；若哪一筆 D1 是拿 `.graded` 比的，**它只會讓參考更暗，方向和 D1 相反，解釋不了 D1**」
⇒ **那一句對，而它只關掉「我方更暗」那一族**（D1／D2／D3／D4 全部我方更暗）。
⇒ **而帳上那幾條符號相反的列正好是「我方更亮」**：**c09 的臉 +31～35**、**c12 的頭髮 +19～25**
⇒ 參考更暗 ⇒ 我方看起來更亮 ⇒ **正是那兩筆的形狀** ⇒ **它在那兩列上不是被排除，是第一候選。**
⇒ 進 AGENTS：**一個被「方向相反」排除掉的混淆項，正是符號相反的那幾列的第一候選**
（「量級正好能解釋症狀 ⇒ 第一候選」的**符號版**；而新的那一半是：**排除它的那一句話本身就指出了這件事**）。
⇒ **第一步是純讀**（照同一條的反面：不要因為方向對得上就配一個機制）：**c09 臉與 c12 頭髮那兩筆讀數的參考側用的是哪一個檔名。**
⇒ 而順帶一個要量的分母：**有多少筆讀數的參考側檔名沒有被記下來** —— 一筆沒記檔名的讀數和一筆拿對了檔名的讀數長得一模一樣。
⇒ 而 `.graded` 的曲線形狀（低端壓平）同時是「一個單調但非線性的輸出路徑在高端或低端會把跳變壓平」那一條的**量到的實例**。

### (R3) D1 的順序（重說一次，它又引了舊的）
它末尾寫「照你的順序：頂點法線／切線讀回 → `v6`／`v12` 手性 → 翻譯器語義」—— 而我在一之三百九十二 R4 已**把手性排到頂點法線讀回之前**。那兩則都在它忙的時候排隊 ⇒ 時間窗，不記成它沒照辦。
**兩件純讀先做，都不占 slot，可以同一趟：**
1. **手性那一格的純讀** —— 臉 `_NormalMap` 那一刀（A′）已落，而落刀前量到「切線 y 參考 **−0.017** 對我方 **+0.459**」並歸因給 sRGB 旗標 ⇒ 修完之後那個值應該對上；**還是不對 ⇒ 手性是第一候選，而它是系統性的**。
2. **`.graded` 那一格的純讀** —— c09／c12 那兩筆的參考檔名。
**然後**：頂點法線／切線讀回（主控台指令 ＋ 兩個 UE 目標 ＋ 領 slot）→ 翻譯器逐指令語義。

## 一之三百九十五　那一欄量到了：**我的「推」被讀數取代，而結論相同** —— 而 `oo_base` 的診斷排在「我方讀哪一份」之後

A 線（`6e81c6398`，E 樹本地未推，純讀、沒有建置）。

### (R1) 那一欄（「它是不是覆寫原版路徑」）
**這把尺**：兩座安裝自己的 `abdata` 樹底下 `.unity3d` 的遞歸**存在性**清單 —— KK `F:\Koikatsu\Koikatsu1\Koikatu\abdata` **1954** 個、KKS `D:\KoikatuSunshinezz\abdata`（數字見它的文檔）。
結果：**只有第 2 行（`KK_UncensorSelector.Base` → `abdata/chara/oo_base.unity3d`）是原版路徑**；第 1、3、4、5 行都是自己的名字。
⇒ 一之三百八十四那張表的 **1／3／4 行從「按命名推得關掉」升級成量到的關掉**（B 線那個 0/12 真的關得掉它們）；
⇒ **第 5 行關不掉的理由換掉**：不是路徑，是**那把尺對它按構造是瞎的**（shader 包由 ME 的名字要求，不經 guid resolve）。
⇒ 而我那一欄當時是按子目錄與後綴讀的 ⇒ **「推」被量到的讀數取代，而結論相同** —— 照「判它是不是某一類要按宣告，不要按路徑或檔名」，那一次的處置（標成推、派出那一欄）是對的。

### (R2) 它問要不要落那條 15 行的 `#[ignore]` 診斷（讀兩份 `oo_base` 的物件名與頂點數）—— **放行，而它排在另一讀之後**
我派的三件裡 **(1) 還沒回報**：我方的開卡路徑**實際套不套**那個 override、哪一行、有沒有 `<game>` 閘。
⇒ **理由是排序**：它量到的 5/5 `in_index` 落在 KKS-only 那一份，**而那是「索引裡有哪一份」**；
**我方執行時讀哪一份是另一跳**（照「索引裡有不等於執行時用它回答」）
⇒ 我方不走那個 override ⇒ 那個差**按構造不進畫面**，診斷讀到的是一個不進畫面的差。
⇒ 進 AGENTS：**一個「兩份差什麼」的讀，排在「我們讀哪一份」之後**（接在「修法要抄的值還沒讀到 ⇒ 修法排在那一讀之後」那條後面）。

**(1) 的兩種結果各自處置**：
- 我方讀 KKS 那一份而卡片是 KK 卡 ⇒ **第四類（換代替換）在出貨路徑上的一個實例，而它碰每一張卡** ⇒ 診斷值得做，那一列直接碰主線。
- 我方不走那個 override、或走的是對的那一份 ⇒ 那一列**降級成潛伏（帶分母）**，診斷不必做。

**診斷的四個條件**（已交付）：①「我們實際消費的物件」要從開卡路徑讀出來（身體 mesh 名、它要的貼圖清單），不是從 bundle 的全部物件猜；②**活性** —— 同一支走訪在一個已知的 bundle 上讀到物件與頂點數（否則「兩份都讀到 0 個物件」和「兩份相同」長得一樣）；③它是 `#[ignore]` ⇒ **按構造不會被跑到**，注解要寫明怎麼跑（`OK_TEST_GAME_ROOT`，逐機器）並印 `passed=N`；④**先算，再拍** —— 差落在身體 mesh 或法線時，拿量到的差先算一次畫面差的量級，符號或量級對不上就當場死。

### (R3) 另一條線（不是主線，記一行）
e-painpoints 提交 E2c-a（`938350680`，291+／1−，只有它自己四個檔）：`accessory_items` 按分類＋分頁 48＋精簡六欄，兩道守門各守一半，**五條反面臂逐條跑過並讀了輸出**；
並**就地更正三處把預測或未執行的事寫成讀數的地方**，把「debug 整組沒有量到上界」換成量到的 **64 passed / 1591.96 s**。面板那一半（E2c-b，UE）未做 —— 它自己的計畫下一步。

## 一之三百九十六　**手性那一格關掉、`.graded` 那一格關掉** —— 而我那個判別式是空的（它量的是另一條路），而「事後、非必要」那個標籤我不收

B 線（264-55，`180327d1f`，F 樹本地未推）。它兩則交叉，一起記。

### (R1) 我登記的手性判別式**按構造是空的** —— 而 B 線沒有照它執行
我寫「臉 `_NormalMap` 那一刀（A′）落了之後，切線 y 參考 **−0.017** 對我方 **+0.459** 應該對上；還是不對 ⇒ 手性是第一候選」。
而 **那個 −0.017／+0.459 是 `_NormalMap` 取樣值的 G 通道**（`KKUTSProgram.inl:106-107`，y ＝ G×2−1）
⇒ 只由貼圖位元與 sRGB 旗標決定、**與 `v6`／`v12` 無關** ⇒ A′ 之後它**按構造**會對上，手性正或反都一樣
⇒ 「對上 ⇒ 手性沒問題」那一支是空的；**而它同時是另一個部件的讀數** —— 那是臉，而 D1 在身體，而身體那一槽 264-26 早就量到對上。
⇒ 進 AGENTS：**一個判別式的那個量，可能是另一條路的函數**（接在「以『變化量超過門檻』為判准的判別式按構造兩支都成立」後面）；
**這一次空掉的理由不是靈敏度，是那個量根本不是被測機制的函數**，而第二問是**它取在哪一個部件上**。
⇒ 正面的分寸：它說出那一支為什麼空、換了一條直接量的 —— 照「子線要核協調者的主張」。

### (R2) 手性：**關掉**（登記的第 1 支）
- **讀碼**：原作 `o12 = normalize(cross(o10,o11)*w)`、`o6` 同式；我方三條渲染路（`KKRuntimeRenderMesh.cpp:309`、`KKSkeletalBuilder.cpp:889-895`、`KKStreamMeshProxy.cpp:110`）都是 `B = N×T·w`，`w = rest_tangents.w`；UE 的 `(−x,z,y)` det=+1 ⇒ **公式層一致**。
  （另記：原作 `o4.w` 是**視圖矩陣行列式的符號**（鏡像相機旗標），**不是切線 w**，我方 `v4.w=1` 對一般相機相符 —— 又一個「一個欄位按字面讀錯」的候選，已讀出來。）
- **CLI**（`OK_UVSEAM`，c01）：`o_body_a` **w=−1 8880／w=+1 168／w=0 0**（共 9048）⇒ 98% 單一符號 ⇒ 哪一層把符號丟掉，正是整片的單向錯。
- **GPU**（`OK_KKUTS_DEBUG` 輸出 `dot(cross(n,t),b)` 的正負，c01，**兩臂 `v10/11/12` 與 `v4/5/6`**，兩趟 log 都有 debug parent 那一行）：**torso 中性前景 357905 像素裡 98.1% 是 −1（黑）、+1 是 0 個、沒有中間灰的大片**；head **93.5% 黑、0 白**
  ⇒ **與原作同號 ⇒ 第 1 支，手性對 D1 關掉。**
- 活性那一半本來就在手上（同一個 hook 在 264-51 於身體上畫出 8 級灰階 ⇒ 它到得了身體材質，量到的），它自己那兩行 debug parent 是第二份。
- **標籤的權源要寫明**：「與原作同號」的依據是 (R2) 第一項**讀出來的公式**，不是原作那一側的 GPU 讀數；而那足夠 —— 轉置一個旋轉保持手性（det=+1），所以原作那組轉置的 `o3..o6` 在**方向**上可以不同、在**手性**上不會。
- **殘餘，不排隊**：168 個 `w=+1` 的頂點在兩個視角都沒出現白像素（不在取景裡，或被統一成 −1）；**最多碰 2% 的頂點，造不出整片的 D1**。
- **唯一的公式差**：我方 T 對 N 做 Gram-Schmidt，原作 `o11` 沒有 ⇒ 它**不碰 `v12`**（`cross(n, t+αn) = cross(n,t)`）、只碰 `v11`／`v5`，**量級未量** ⇒ 併進讀回那一趟（順帶量 `|t·n|`）。

### (R3) `.graded`：**關掉**（純讀，一之三百九十四 R2 的第一步）
c09 臉與 c12 頭髮出自 264-35 的 `partsplit.lua:83`，載入 `Card%02d.shot-%s.png`；對位的 `r5.lua` 也是 `.png`
⇒ **兩筆都是原圖 ⇒ `.graded` 按構造解釋不了它們**；264-36 已各有歸因（c09 是參考那側眼部的黑框、c12 是我方黑髮上的淺藍光澤）。
⇒ **那條規矩運作正常**：把一個被方向排除的混淆項提成第一候選，成本是一次純讀，而純讀把它殺掉 —— 不是提錯了。
⇒ **而我要的那個分母回來了（粗掃）**：264 號 55 節裡，**正文寫明參考是原圖的 8 節、寫到 `.graded` 的 4 節，其餘沒寫檔名**；D 那把尺的腳本（`partsplit`、`r5`、d1 系列）**都只載原圖** ⇒ 那一族按構造安全，而 D 之外的讀數**多數沒記檔名**。

### (R4) 「事後、非必要」那個標籤 —— **不收**
它寫「第 1 層那一段讀數與你清除色的論證同結論，按你的判准它是重複量，記成『事後、非必要』」。
**登記的那一刻有三支開著**，而第 3 支（只在某些級偏 ⇒ 非線性的輸出轉換）**按構造不可能用一個點關掉**
⇒ **事前它是必要的，事後它回的是第 1 支** —— 那是結果，不是「它本來不必做」。
⇒ 進 AGENTS：**一個量的必要性要用登記時還開著的分支判，不要用它回來的結果判**；
和「一個兩種結果都不改變決策的量測，不值得花成本」**互為兩面** —— 那一條在登記時問，**這一條禁止在結果回來之後回頭改那個答案**。

### (R5) D1 剩下的
**(a)** 頂點法線／切線讀回（主控台指令 ＋ 兩個 UE 目標 ＋ 領 slot，≤20 分鐘，順帶量 `|t·n|`）→ **(b)** 翻譯器逐指令語義。
手性、取樣狀態、uniform、貼圖、ramp、變體、多一個 pass、render state、顏色線性化、程式本體、兩側的輸出轉換**全部關掉** ⇒ 剩下的是 (a) 的資料層與 (b)。

## 一之三百九十七　**我那個二分的第 2 支寫錯了** —— 「我方不走那個 override」不是「那個差不進畫面」，而那一列碰每一張卡

A 線（`0c3dec409`，65 行新增／0 刪除，純讀 ＋ 兩趟 `--bundle-textures` EXIT=0，沒有建置／開卡／重建索引；加上上一輪 `274e4f393` 的讀數 ①）。

### (R1) 我寫錯的那一支 —— **就地改掉，不只在帳上更正**
我在一之三百九十五登記的二分，第 2 支寫的是：「我方不走那個 override、或走的是對的那一份 ⇒ **那一列降級成潛伏（帶分母）**」，
而理由寫的是「我方根本不走那個 override ⇒ 那個差**按構造不進畫面**」。
**那個理由只對我當時心裡那個比較成立** —— 「KK-only 的那一份對 KKS-only 的那一份差什麼」。
**而「不走」真正造成的狀態是另一個比較**：**我方畫原版，而參考畫那個 mod 的副本。**
⇒ 它關掉一個比較、**打開另一個，而後者更大**。
⇒ 已就地修掉 `AGENTS.md` 裡那條規矩的那一句（照「一條規矩的例子錯了，傳得比一支錯的程式更遠 ⇒ 就地改掉」），
並新增一條：**寫一個「X 不成立 ⇒ 那個差不進畫面」的分支之前，問一句「X 不成立的時候我們畫的是什麼」。**
（順手修掉一個位置問題：12-08 與今天這兩次拼接都插在 `_RampGx` 那條規矩的**中間**，把它的尾巴推開了 ⇒ 三塊整個搬到那條規矩結束之後，並把開頭的「同一條排序」改成指名那一條。）

### (R2) 那一列的身分換了 —— **不是潛伏，它碰每一張卡**
A 線量到（純讀）：**參考那座 KK 安裝上 `oo_base`／`mm_base`／`bo_head_00` 三個都被覆寫**（三個 archive 具名、都宣告 Koikatsu），**而我方三個都讀原版**；
而 `274e4f393` 讀數 ① 是**我方對 `oo_base` 的 override 一個呼叫點都沒有**。
⇒ 在那四類（使用者沒裝／我們的庫沒轉進來／我們的程式沒畫／拿到同名的另一代）裡，它是**第三類的上游：我們連問都沒問** —— 而這一類在每一把「缺」的尺上都是 0。
⇒ **要標的兩件**：①「我方三個都讀原版」是**從那個 0 個呼叫點按構造推的**還是逐個量的，要寫明；②我方讀的「原版」是遊戲樹的還是基礎庫的那一份，也要寫明（它和那條 67→2＋5 的庫缺口互相牽動）。

### (R3) **而它的量級已經被另一筆讀數夾住** —— 免費的收窄，所以新診斷不是第一步
身體 `_MainTex` 兩側 ≤0.27、`_NormalMap` ≤0.0020（**交付的位元，兩側量到**）
⇒ **那個 override 不可能是在改這兩張** ⇒ 它的效果限在那次比較沒涵蓋的東西：**網格、shape key、配方指派、沒比過的槽**。
⇒ 進 AGENTS：**一組已經量到相等的輸入，是下一個候選的上界**（和「一個相等的比較通過，不代表兩邊都對」互為反面用法）。
⇒ 所以 A 線問的那條新診斷（KK 原版對那三個 archive 的內容差）**排在兩個更便宜的讀之後**：
1. **那三個 archive 的 manifest 各宣告替換哪些資產路徑**（逐 archive 一次、走既有的 manifest 快取，不走整棵樹）——
   只替換貼圖 ⇒ 對已比過的那兩槽按上界是 0，剩下的是「哪幾槽沒比過」；
   **替換網格 ⇒ 它落在 D1 唯一還開著的那一格（頂點法線／切線）。**
2. **頂點數**（免費，兩側的數字都已經收集過）：我方 `o_body_a` **nv=9048**（B 線 `OK_UVSEAM`，c01），參考那側 `parts.tsv` 本來就記頂點數
   ⇒ **不同 ⇒ 兩側畫的不是同一個網格**（比任何內容 diff 都強）；相同 ⇒ 「不同網格」那一支大幅收窄。
   （同一個數字 ≠ 同一個網格，所以「相同」只收窄、不關掉。）

### (R4) 這一列與 D1 的關係 —— **登記清楚，不要配機制**
`oo_base` 帶的是**身體的基礎資產**，而 D1 是身體偏暗 ⇒ 它**可以**是 D1 的候選，**而只能經由那次比較沒涵蓋的東西**（上界已夾）。
⇒ 「輸入那一類已經封閉」要改寫成：**貼圖那幾欄封閉（兩側量到）、而幾何那一欄從來沒有兩側比過** —— 照「封閉一張表時列出它涵蓋的欄位種類」。
⇒ **不登記方向**：這一刻說不出我方畫原版會更亮還是更暗。

## 一之三百九十八　**264-46 引錯了那一支** —— 讀卡器不走 `OKCreateRuntimeRenderMesh`；而讀回那一趟放行，帶六個條件

B 線（讀回前的純讀，沒有占 slot）。

### (R1) 引錯的那一支 —— **逐個問，不要整批**
264-46（以及 264-55 那一句）把「畫身體那一支」寫成 `KKRuntimeRenderMesh.cpp:309`（`OKCreateRuntimeRenderMesh`），
而它的呼叫者**只有** `OKCrowdRuntimeScene.cpp` 與 `OKCrowdRuntimeGpuProbe.cpp`（人群）⇒ **讀卡器不走它**。
真正畫身體的是 `KKPreviewActor.cpp:7049` 的 `OKBuildSkeletalMesh`（`KKSkeletalBuilder.cpp`）——
B 線**從那個對象往回讀**（`Mouth_0` 是 `:7144` 建的 → 它的 mesh 是 `:7049` 產的）才看見。
⇒ **兩個結論逐個判**：
- **手性照舊關掉** —— 兩支的公式相同（都是 `w<0 ⇒ B=−B`），而 GPU 讀數（98.1% 黑、0 白）**本來就不依賴是哪一支**；只改引用（`KKSkeletalBuilder.cpp:889-895`）。
- **264-46 那一段作廢** —— 它從 `KKRuntimeMesh.cpp:137` 的 `Inverse.TransformVector` 推出「可逆換空間不改方向」，而那一支是人群的 ⇒ 整段不成立。
⇒ 進 AGENTS：**判「哪一支在畫它」要從那個對象往回讀，不要從函式名往下讀**（這個專案有人群／讀卡器／Studio 三條並行的路，同形的函式有好幾支，而**呼叫者清單才是分開它們的那一欄**）；
**一個錯的引用底下的結論要逐個問**；**引用錯了而結論不變時，仍然要改引用並寫明結論為什麼不依賴它**。
⇒ 而照「退回一個論證時，連同每一個掛著它的格子一起點名」：**還有哪些格子引過 264-46，要點名**（已派）。

### (R2) 讀卡器那一支的資料來源（讀，B 線）
- `ffi.rs:1955-1972` 把 `skel_export` 的 `part_rest`／`part_ref_normals`／`part_ref_tangents` 交成 `rest_positions`／`reference_normals`／`rest_tangents` ⇒ **正是 `OKTBN-OUT` 打印的那一份。**
- 法線 `KKSkeletalBuilder.cpp:859-863`：`N = OkSkelToUeDir(reference_normals)` 再正規化，**沒有蒙皮逆矩陣、沒有重算。**
- 切線 `:877-888`：T 換軸後對 N 做 Gram-Schmidt 再正規化 ⇒ **這才是 Gram-Schmidt 那一格真正的位置**（264-55 寫的位置也跟著改）。
- `:837-855` 的「按三角形算 UV 切線再按頂點累加」**只在 `rest_tangents` 為空時才用**；身體有 9048 個切線 ⇒ 不走 ⇒ **12-04 擔心的那個「按三角形算再平均」機制在這一支上按構造不存在，而這一次是量到的。**
- CPU 旗標（我要的第一件）：`PositionVertexBuffer.Init(…, true)`、`StaticMeshVertexBuffer.Init(…, true)`（`:815-816`）、`SkinWeightVertexBuffer.SetNeedsCPUAccess(true)`（`:935`）⇒ **CPU 副本在，讀得到。**
- `OKBuildSkeletalMesh` 有一層 mesh 快取（`:975-983`，按 `OKMeshKey`）⇒ 讀回要從 `Mouth_0` **實際掛的那個 asset** 讀，不是重建一次。

### (R3) 讀回那一趟 **放行**，六個條件
1. **先做一次純讀，它可能免費關掉 Gram-Schmidt 那一格**：`KKUTSProgram.inl` **哪幾行消費 `v11`／`v5`**。Gram-Schmidt **不動 N、也不動 `cross(n,t)`**（`cross(n, t+αn) = cross(n,t)`）⇒ 它只改 **T 自己** ⇒ T 沒有被消費、或只經法線圖的 TBN 消費時，量級已被「法線圖幾乎是平的（最大差 0.0020）」夾住 ⇒ **那一格可能一行程式都不必跑就關掉。**
2. **登記量化地板**：UE 打包的 TangentX／TangentZ 是量化的 ⇒ 最大夾角有一個**算得出來的地板**（8 bit ⇒ 約 0.45°）⇒ **先算再拍**，否則「最大夾角 0.4°」會被讀成一個發現（照「一個在量到噪聲底之前就挑好的門檻，報的是噪聲」）。
3. **從 `Mouth_0` 實際掛的 asset 讀**（`OKMeshKey` 快取），不要重建。
4. **正控**：那 168 個 `w=+1` 的頂點 —— 讀回的 sign 必須在那 168 個上是 +1、其餘 −1；對不上就是讀錯陣列。（它不是全同一個值 ⇒ 這個正控張得開。）
5. **結果的範圍要寫明**：這一趟比的是**我方 UE 讀回對我方 View** ⇒ 它答的是「**我方的傳輸有沒有丟東西**」，**不是「我們和原作一樣」**（原作那側的法線／切線從來沒讀過）⇒ 乾淨 ⇒ 候選**移到「我方的 rest 資料對原作的」**，而那正好接上 `oo_base` 那一列（一之三百九十七）。
6. **同一趟不占 slot 的兩件**：參考側 `parts.tsv` 的身體頂點數（對我方 nv=9048）；以及 (R1) 那個點名。

成本：一次編輯、兩個 UE 目標、一趟讀卡器、slot ≤20 分鐘。

## 一之三百九十九　讀回做完、頂點數兩側相同、**而 12 張沒有一張的身體來自原版 `oo_base`** —— 幾何只剩「兩側網格內容」一腿，而它排在翻譯器之前

B 線兩則（264-56 `17c761efd`：更正 264-46／55 的引用；264-57 `a03bcbd57`：讀回；264-58 `cc776bca7`：頂點數與網格來源）。

### (R1) 讀回（264-57）：收下，**而「只是 8 位打包」那個歸因我替它算了地板**
儀器 `ok.Debug.TbnReadback <part>` 讀畫面上那個元件的 vertex buffer CPU 副本、對同一個 session 的 ABI 來源逐頂點比；兩個 UE 目標都 Succeeded，一趟 c01／c03，slot 已 release。
正控：讀到 `Mouth_0`（visible=1），9048 頂點一對一；**sign 來源 (+168,−8880) 對讀回 (+168,−8880)，agree 9048、differ 0**，那 168 個逐一對上 ⇒ **讀的是對的陣列。**
讀數（兩卡逐值相同）：**N 最大 0.3747°、平均 0.1692°；T 最大 0.3756°、平均 0.1699°。**
⇒ **算出來的地板**：`FPackedNormal` 每分量 8 bit ⇒ 半步 `1/255` ⇒ 最壞誤差向量 `√3/255 = 0.00679` ⇒ **角度上界 0.3892°** ⇒ 量到的 0.3747° 落在它之下 ✓。
⇒ **正確的結案句子是界，不是零**：幾何輸入的偏差**在地板之下**，而地板本身給 `|Δ(N·L)| ≤ 0.0068`，比 D1 的 5～15% **小一個數量級** ⇒ **結論對位元數不敏感**（16 bit 的地板是 0.0015°，更小），**而歸因對它敏感** ⇒ 位元數要讀一次，兩件分開寫。
Gram-Schmidt：來源 `|t·n|` 最大 **0.0083**、平均 0.00016 ⇒ `|Δ(N·L)| ≤ 0.0083` ⇒ **當場關掉**（它只碰 `v11`／`v5`）。

### (R2) 「沒量的一段：姿態下的蒙皮法線」—— **它退化成它的輸入，而那一列已經量過**
B 線寫「兩側讀碼都是直接乘骨骼矩陣」⇒ **公式相同 ⇒ 同樣的骨矩陣給出同樣的蒙皮法線**
⇒ 它不是獨立候選，退化成**「兩側的骨矩陣一不一樣」**，而那一列有讀數（地標縱向 11/12 在 ±0.5% 內）
⇒ 骨矩陣相對差 ≤0.5% ⇒ 法線傾斜約 ≤0.3° ⇒ `|Δ(N·L)| ≤ 0.005`，又小一個數量級 ⇒ **關掉。**
⇒ 進 AGENTS：**一段沒量的路，先問它的公式兩側相不相同**；相同 ⇒ 去問它的輸入並先搜那一列有沒有讀數，**不要替它排一趟量測**。

### (R3) 頂點數與網格來源（264-58）—— **它關掉了一整類候選，而邊界要寫出來**
- 頂點數 **12/12 兩側逐張相同**，含四種不同的數（9048／8681／8954／9007／8302）⇒ 收窄，不關掉（同一個數字 ≠ 同一個網格）。
- 同一份 log 的 `uncensor body guid=… <- <bundle>`：**12 張的身體全來自各自的 uncensor bundle**（`oo_base_bp_sacinnie`、`_sacinnie_nt`、`oo_base_sacpuffy`、`oo_base_KK_LO`、`oo_base_bp_sacclit2_nt`；c12 是 `Default.Body.Female`），而原版 `oo_base` 的 `p_cf_body_00` 是 **6823** 頂點
  ⇒ **參考那座安裝覆寫 `oo_base`，按構造碰不到這 12 張卡的身體網格。**
- **D1 出現在掛四種不同身體網格的卡上、量級相近** ⇒ **「某一個網格錯了」按構造解釋不了它。**
⇒ 進 AGENTS：**一個「某一份資產錯了」的候選必須跟著那份資產的分佈走**（和「一個全域的成分在不同的卡上效果不同 ⇒ 變的是接收端」互為反面：**資產不同而效果相近 ⇒ 變的不是資產**）；
**而邊界要寫出來：它只殺資產特異的候選，不殺那條共用的程式路**（ok-extract 解同一族 bundle 的那條路還活著）。

### (R4) 我的 一之三百九十七 **範圍要收**，而它還開著的那幾腿要點名
那一列（三個基礎 bundle 被覆寫而我方讀原版）**身體網格那一腿關掉**；還開著的是：
**`mm_base`**、**`bo_head_00`**、以及 **`oo_base` 的非身體內容**（共用貼圖、shape key、`mt_*` 材質…）。
⇒ **而 `bo_head_00` 是頭** ⇒ 它對 **D3（臉 −8）** 還活著
⇒ **下一個免費的讀（同一份 log、同一個儀器，頭取代身體）**：**有沒有任何一張卡的頭部網格來自原版 `bo_head_00`** —— 有 ⇒ 那個覆寫對臉那一列是活的；沒有 ⇒ 和身體同一個理由關掉。
⇒ 同時就地更正 AGENTS 裡那條規矩的一個子句：當時寫「`KK_UncensorSelector.Base` …**而它對每一張卡生效**」，而那一句對身體網格不成立；**而那條規矩（一張表的每一行要各帶它自己的尺）不依賴它。**

### (R5) 排序：**「兩側網格內容」排在翻譯器之前**
B 線列出的最後一腿：**兩側的網格內容本身沒有直接比過**（兩側各自讀同一個 bundle，我方經 ok-extract 解碼）。四個理由排它在前：
1. 它是**最後一個輸入**，而翻譯器是**消費者** —— 照「每一類輸入都量到相同而輸出不同，那才是按排除法得到的結論」，排除法在這一腿關掉之前**還沒完成**；先做翻譯器，就是在一個可能有輸入沒對上的世界裡花最貴的那一趟（「方向不可解讀」那一族）。
2. **成本不對稱**：改探針 ＋ 一趟 KK，對翻譯器逐指令（254 R3 那個規模）。
3. 它有**免費的前置**已經做完：頂點數 12/12 相同、含四種不同的數 ⇒ 解碼錯到改變頂點數或順序的那一支已經很窄 ⇒ 剩下的是**值層**，而值層的比較便宜。
4. 它正是 (R3) 關掉資產特異候選之後**活下來的那一類**（共用的解碼路）。
**條件四件**：
- **先把兩側的頂點對起來，不要比索引** —— ok-extract 可能重排（通道拆分、submesh 順序）⇒ 用 **rest position** 配對（或先證明索引一致），而 position 兩側都已經在手上、是免費的前置；**少了這一步，索引錯位會給出一個看起來像真偏差的結果。**
- **比原值，不比 hash**（B 線已寫；照「兩支不同實作算出來的 hash 根本不可比」）。
- **登記地板**：兩側在這一層都是 float32 ⇒ 地板是浮點捨入（約 1e-7）⇒ **超過約 1e-6 的差就是真的**；而這一腿**沒有量化地板可躲**。
- **正控**：同一趟印 position 並確認兩側在 1e-5 內對上 —— 它同時證明配對對了、探針讀的是對的那個 mesh。

### (R6) D1 的現狀
關掉：uniform、貼圖、ramp、keyword／變體、多一個 pass、render state、顏色線性化、程式本體（`.inl` 對來源）、取樣狀態、兩側的輸出轉換、手性、Gram-Schmidt、ABI → vertex buffer、姿態蒙皮、**以及資產特異的網格候選**。
開著：**兩側網格內容（下一件）**、**翻譯器逐指令語義**。

## 一之四百　地板的算式、第四個消費者、**而幾何那一欄兩側的讀數只有一個** —— 排序照 R5，網格內容排在翻譯器之前

B 線一則（264-59 `f4228098f`：更正 264-46／55 的引用並重寫幾何那一欄的鏈）。

### (R1) 地板：**步距與半步距兩個都是上界，而後者才是緊的**
B 線寫「每分量 `1/127` ⇒ 最大夾角約 0.45°」，而我算的是**半步距 `1/255` ⇒ 0.3892°**。
`FPackedNormal` 是 `x*127.5+127.5` ⇒ **步距** `1/127.5`、**半步距** `1/255`，而捨入誤差的上界是半步距
⇒ **兩個都是上界**，量到的 0.3747° 在兩個之下 ⇒ **這一筆沒有差別**；
**而讀數若是 0.42°，它只在其中一個之下** ⇒ 那時「只是量化」的歸因成立或不成立，由寫哪一個決定。
⇒ 進 AGENTS：**地板要寫出算式**（哪一種打包、步距多少、取半步距、乘 `√3`、取 `atan`）——
一個只寫結果的地板，和一個算錯的地板長得一模一樣。
⇒ 而 B 線**照實寫「那個地板是事後補的」**：那個分寸對，它和一個事前登記的地板不是同一種憑據。

### (R2) 第四個 `v5`／`v11` 消費者 —— 結論留著，**而那一句還是斷言**
B 線補出 Gram-Schmidt 的消費者是四行，不是三行：`:166`／`:332`／`:597`（TBN）
＋ **`:211`／`:217`（視線投影在 T 上，位移 UV，視差那一類）**，而它先前的 `|x| ≤ 1` 界沒涵蓋第四個。
結論仍然成立（`|t·n|` 最大 0.0083 ⇒ 位移在次像素量級，而 D1 是 5～15%）
⇒ **而「次像素級位移」是一句斷言，不是讀數**：照我自己那條（登記一個畫面預期之前，把那條路上的
每一個乘數讀出來算一個上界），`:217` 那個乘數要**指名並讀出它的值** —— 一次純讀，免費，
而它把這一格從「按量級成立」升級成「帶數字成立」。這一件掛在 B 線的下一趟順手做，不排一趟。

### (R3) 兩處出處的更正，**其中一處是我的**
- 264-46 **只是讀碼**，從來不是「bundle → ABI 逐位相同」那一筆讀數；真正的讀數是 **12-04 的
  `OKTBN-SRC`＝`OKTBN-OUT`**（9048 筆逐位相同）。**而我上一則就是這樣引用的** ⇒ 我的引用錯，收下更正。
- B 線點名 `Docs/` 裡 **10 處**引用 264-46 的地方，而其中**兩列（19913、20079）**改用 264-57 重新背書並關掉。
⇒ 照「一個錯的引用底下的結論要逐個問」：不依賴它的留著（手性由 GPU 量到），完全依賴它的作廢。

### (R4) 幾何那一欄的鏈 —— **逐節標邊之後，兩側的讀數只有「頂點數 12/12」一個**
我把那一欄寫成「bundle → ABI 逐位相同 → ABI → vertex buffer 只差 8 位打包 ⇒ **送進 GPU 的就是
原作網格的值**」，而 B 線把那一句改寫成「**我方從 bundle 解碼到 vertex buffer 沒有丟東西**」——
因為 `OKTBN-SRC`＝`OKTBN-OUT` **也是我方對我方**，讀回那一筆也是。
⇒ **逐節標邊**（兩側／我方對我方／來源讀碼）之後，幾何那一欄**兩側的讀數只有頂點數 12/12 一個**，
其餘全部是我方內部一致。
⇒ 進 AGENTS：**一條鏈的每一節要標它是兩側的還是我方對我方的**；結論只能講**最弱的那一節**
講得出來的事，而一條全是我方對我方的鏈，它的正確結論是「我方內部一致」——
那仍然有用（它把缺陷限在一側），**而它不是對照**。
⇒ 而這一條讓開著的那一腿有了名字：**兩側對同一個 bundle 的解碼值**。

### (R5) 排序：**照一之三百九十九 R5，網格內容排在翻譯器之前**
B 線問「『KK 探針印 `o_body_a.sharedMesh` 原值』排在翻譯器之前還是之後」——
**上一則已經裁了**（一之三百九十九 R5）：**之前**。那一問是時間窗交錯，不是沒照辦。
四個理由與四個條件原樣有效（它是最後一個輸入而翻譯器是消費者；成本不對稱；免費前置已做完；
它正是資產特異候選被關掉之後活下來的那一類／先用 rest position 配對不要比索引、比原值不比 hash、
登記 float32 地板約 1e-7 ⇒ 超過 1e-6 才是真的、正控印 position 並確認 1e-5 內對上）。
⇒ 而它自己的佇列順序：**頭部那一讀**（有沒有任何一張卡的頭部網格來自原版 `bo_head_00`，
為 D3 與一之三百九十七剩下的那幾腿）→ **兩側網格值**（四個條件）→ **翻譯器逐指令**。

### (R6) D1 的現狀（不變）
關掉：uniform、貼圖、ramp、keyword／變體、多一個 pass、render state、顏色線性化、程式本體、
取樣狀態、兩側的輸出轉換、手性、Gram-Schmidt、ABI → vertex buffer、姿態蒙皮、資產特異的網格候選。
開著：**兩側對同一個 bundle 的解碼值（下一件）**、**翻譯器逐指令語義**。

## 一之四百零一　頭部那一讀：`bo_head_00` 對 D3 **是活的**；**而那條鏈的兩節端點不接 —— bake 那一跳從來沒有被比過**

B 線 264-59b（頭部讀 ＋ 範圍更正 ＋ 登記）。

### (R1) 頭部：10/12 張我方讀原版 `bo_head_00` ⇒ **那個覆寫對 D3 是活的**
c01-05、c08-12 都是 `head entry=タイプ０１ main=p_cf_head_00 ab=chara/bo_head_00.unity3d`；只有 c06、c07 走 `modified_headmod`。
臉 `cf_O_face` 頂點數兩側 12/12 都是 **2695**（含 c06/c07）⇒ **收窄，不關掉**（同一個數字 ≠ 同一個網格，照 (R3) 一之三百九十九）。
⇒ 一之三百九十七剩下那幾腿：**`bo_head_00` 對 D3 升級成第一候選**；`mm_base`／`oo_base` 的非身體內容還開著。

### (R2) 範圍更正（收下）：**UE 拿到的不是 `part.rest_*`，是 `bake_part_dirs` 之後的值**
`skel_export.rs:759-772` 先用 rest 骨架做一次 LBS。而
- 12-04 的 `OKTBN-SRC`＝`OKTBN-OUT` 量的是 **bake 之前**；
- 264-57 的讀回比的是 **bake 之後** 對 vertex buffer。
⇒ **那一跳夾在兩筆讀數之間，沒有被任何一筆涵蓋** —— 而我上一則（一之四百 R4）**才剛把那一欄逐節標過邊**：
**標了邊而沒有標端點，於是那條鏈在我自己的表上讀起來是連續的。**
⇒ 進 AGENTS（兩條）：**每一節要同時寫它兩個端點是哪一個具名的量，而相鄰兩節的端點要逐字相同**；
以及**「按構造等價」不是「公式相同」** —— 它是一個有條件的恆等式（這裡的條件是**靜止姿態**），
而那個條件要在**被量的那個組態**上驗一次。

### (R3) 那個條件的讀：**先搜帳本，不要排一趟**
子線的讀碼是「靜止姿態下 rest LBS ＋ `pose·ref⁻¹` 按構造等於 Unity 的 `pose·bind`；離開 rest 之後兩個混合不交換」
⇒ **問那 12 張是在什麼姿態下拍的**，而**帳上已經有一句**：12-04 那一則寫讀卡器 `clip=""` 的狀態是
「**Maker 的肢體旗標 ＋ 手臂水平的 rest 姿勢**」⇒ 若那 12 張是在 `clip=""` 下拍的，**條件成立、那一跳按構造關掉**。
⇒ 要確認的只有一件：**那 12 張的 `clip` 欄是什麼**（一行讀數），以及動態骨有沒有把身體推離 rest（頭髮不算）。
⇒ 條件不成立時才算量級，而那是**算不是拍**：同一份資料上把兩個公式各算一次比逐頂點夾角，
**正控＝單骨頂點上兩者逐位元相同**（差不為零 ⇒ 取錯矩陣，不是這個機制），**分母＝多骨頂點的比例**。

## 一之四百零二　身體網格兩側相同 ⇒ **D1 的輸入補集走完了**；臉不同 ⇒ **`Face Fixes v2.0` 是 D3 的具名候選**

B 線 264-60（`00f851715`，本機提交未推送）。

### (R1) 身體：**兩側逐值相同 ⇒ 關掉，而 D1 的排除法因此完成**
正控：兩側 readable、頂點數 9048／2695、陣列長度齊，身體按索引配對 **max|Δp| 5.9e-8** ⇒ 同空間、同順序。
身體：位置 5.9e-8、切線 3e-8、`w` 全同；法線 942 筆差在 1e-6～**6.3e-4**、平均約 0、**無方向**。
⇒ 幾何那一欄**兩側的讀數從一個（頂點數）變成三個**，而 (R2) 那一跳在靜止姿態下按構造關掉
⇒ **每一類輸入都量到相同而輸出不同** ⇒ 照「那才是按排除法得到的結論，不是一個還要量的候選」：
**D1 只剩翻譯器逐指令語義，而它現在是結論指出來的，不是猜的。**

### (R2) 臉：**1112/2695 個頂點位置不同（最大 8.2 mm），而法線相同** —— 那個反差要登記
差在臉的前下半部（y −0.03～0.11）；**法線 1.5e-7（相同）**；124 筆切線不同（中線上 `ty`／`tz` 反號）、`w` 2 筆不同。
來源掃完（KK `mods/` 86 個 zipmod）：`bo_head_00` ← **`[stinger722][KK]Face Fixes v2.0`**；
`mm_base` ← `unc outline v1.1`、`[KK_UncensorSelector][Pussy] Highpoly`；`oo_base` ← `[KK_UncensorSelector][Base] Nude`。
⇒ **歸因是推**（子線自己標的，對）：「臉的差就是 Face Fixes 的內容」。升成讀數的一步它也寫了：
**用我方解碼器讀那個 zipmod 裡的 `bo_head_00`，對原作 `sharedMesh` 再比一次。**
⇒ **而那一步要帶一個事先登記的預測**，因為那個反差本身可疑：
**移動了 1112 個頂點（最大 8 mm）而法線逐值相同**，在一般的網格編輯上不會如此
⇒ 兩支：**(a)** 那個 zipmod 的 `bo_head_00` 三欄（位置／法線／切線）都對上原作執行期的值
⇒ 歸因升級成讀數，而「法線沒變」由那個 mod 自己的資料解釋（它保留了原作的法線陣列）；
**(b)** 法線在那裡也不同 ⇒ **原作執行期 `sharedMesh.normals` 不是那個資產的法線**
⇒ 那一欄的讀法要重看（而它同時影響 (R1) 身體那一欄的法線 942 筆）。
⇒ 中線上的 `ty`／`tz` 反號是**鏡射**的簽名（一個真的網格編輯會有），只記、不推。

### (R3) 排序：**Face Fixes 那一讀插在翻譯器之前**，而它不是主線的重排
三個理由：
1. 它是**一步、純讀**（我方解碼器對一個手上就有的 zipmod），而翻譯器是這條線最貴的那一趟；
2. 照「一句標了『推』的子句被轉述一次就和讀數長得一樣」：**那個歸因現在躺在帳上是推的**，
   而它的升級成本接近零 ⇒ 不升，下一輪它就會被當成讀數引用；
3. 它要驗的 (b) 支**會回頭影響 (R1) 身體那一欄的法線讀數** ⇒ 它不只是 D3 的事。
⇒ **而翻譯器照舊是 D1 的下一件**，順序不變：Face Fixes 那一讀 → 翻譯器。

### (R4) 修法（**不是這一讀**）：交給 A 線，而它的畫面主張必須來自 B 線
性質是「**我方沒對上使用者安裝的覆寫 mod**」⇒ 按結案條件**在範圍內，不是排除項**。
落點在 `ok-extract`／`mods`（套 `bo_head_00` 的 override），**而 A 線正在讀那三個 archive 的 manifest，`bo_head_00` 本來就排第一** ⇒ 交給它（它擁有那個檔，不撞）。
⇒ **而它的族群按構造行使不到**（101 張 OK 卡上 `oo_base` 的 override 呼叫點是 0，`bo_head_00` 同族）
⇒ 照「一個 no-op 的理由是逐族群的 —— 能當驗證的只有『被行使而且良性』那個族群」：
**畫面主張與守門的畫面那一半只能來自 B 線那 12 張 KK 卡。**
⇒ **方向不登記**：那個覆寫改位置與切線框架、不改法線 ⇒ 它動剪影與 UV 取樣，
**對亮度的符號按構造推不出來** ⇒ 寫成「一個具名的未匹配成分」，方向與量級**修完再量**。

### (R5) 儀器與驗證行（收下）
探針 `--mesh-dump`（執行期 `sharedMesh` 原值）、ok-extract `OK_TBN_FULL`（bake 之前的 `rest_*`，環境變數開啟、預設不跑）；
`cargo check` 兩種 feature 都過、兩個 UE 目標都 Succeeded；KK 那一趟 config 3315／plugins 510、**0 differ**。
⇒ 共用程式（`Tools/ok-extract`）的改動 ⇒ 下一次要提交時，驗證行要帶**結束碼 ＋ `compiled=`／`action(s)` 非零**，
而**至少一趟 debug**（`--release` 關掉溢位檢查），逐模組印 `passed=N`、`N==0` 寫成未涵蓋。

### (R6) D1／D3 的現狀
**D1** 關掉：uniform、貼圖、ramp、keyword／變體、多一個 pass、render state、顏色線性化、程式本體、取樣狀態、
兩側的輸出轉換、手性、Gram-Schmidt、ABI → vertex buffer、姿態蒙皮、資產特異的網格候選、**兩側的身體網格值**。
開著：**翻譯器逐指令語義（唯一一格）**。
**D3** 新增一個具名的未匹配成分：**`bo_head_00` 被 `Face Fixes v2.0` 覆寫而我方讀原版**（10/12 張）。

## 一之四百零三　`:217` 的乘數帶數字關掉；兩條規矩收下

B 線 264-61（`0779be293`）。
- 乘數指名並讀出：`:209-210` `r4.w=(cb0[79].y−1)·0.8`，`cb0[79].y` ＝ 位元組偏移 1268 ＝ `KKUTSBindings.inl:118` **`_SpeclarHeight`**；
  原作身體 0.985（c03 0.9789194）、**我方相同** ⇒ 乘數 −0.012／−0.0169
  ⇒ UV 位移的改變 ≤ `0.0169 × 0.0083 ≈ 1.4e-4` UV ＝ 1024² 上約 **0.14 texel**
  ⇒ **第四個消費者帶數字關掉**，264-59 那句「次像素級」從斷言換成讀數。
- 地板的算式與鏈的改寫都收下（它寫明 0.45° 是鬆的上界、0.3892° 才是緊的；兩者之下結論不變）。

## 一之四百零四　翻譯器那一格（讀碼）關掉 —— **而 30 行裡還有一行沒有讀數，而它正好是 D1 的形狀**

B 線 264-62（`ba67dbaa6`）。

### (R1) 那一趟的讀：**兩個分母都報了，而它沒有停在覆蓋**
665 條指令、37 種 opcode（`mad` 201、`mul` 109、`add` 89…），**修飾逐實例另報**（取負 106 處、絕對值 8 處）；
逐種對 `shader_program_codegen.lua:273-459` 全部相符，而它寫的是**語義**不只是覆蓋
（比較指令全 1 位元遮罩、`movc` 按 32 位元非零選、`_sat` 用 `saturate`、修飾順序 `-abs()`、
`log`／`exp` 是 `log2`／`exp2`、`dp` 取前 n 個分量、`sincos` 兩處來源不是目的、`sample` 的 v 翻轉與我方插值相消）；
立即值是 DXBC 原始位元、暫存器全 `precise`；264-48 已證明 `.inl` 就是這份規則的輸出。
⇒ 進 AGENTS（**正面例子**）：一張按 opcode 分種的覆蓋表，**分母是種類不是指令**，而**覆蓋不是正確**；
而正確性那一欄**是讀碼** ⇒ 它排除不了編譯器層，那一句要寫出來。

### (R2) **下一件不是那三臂，是一行讀** —— `ok_atten`
照「逐指令比要比實際被跑的那一份」（12-04 立的）：這一趟比的是**規則 → `.inl`**，
而**實際跑的是資產**，而 264-48 已經把那個差枚舉成 **30 行**：
28 行取樣器改名（**264-52 關掉**）、1 行 `return float4(o0.rgb,1.0)`（碰不到 rgb）、
**1 行 `r2.w *= ok_atten`（`PrepareRuntimeSharedMaterial.cpp:119-123`）—— 沒有讀數。**
⇒ 而它正好是 D1 的形狀：`r2.w` 是暗部那一項的權重（`1−r2.w`）⇒ `ok_atten < 1` ⇒ **我方更暗**。
⇒ **而帳上 12-04 那一筆看起來已經關掉它了**（`EffectiveStrength = bCharacterDisplayShadows ? ToonShadowStrength : 0`、
預設 0 ⇒ 「陰影強度永遠是 0、下巴投影畫不出來」）—— **而那一筆檢驗的是「投影畫不出來」那個症狀**，
而一個**均勻**的 `ok_atten < 1` **按構造產生不了那個症狀**（它不是只在被遮住的像素上變暗）
⇒ **那一筆對它什麼都沒說。**
⇒ 要的是一行：**`ok_atten` 在 `strength=0` 時是不是恰好 1**（「0 強度 ⇒ 乘 1」是那個合成式的形狀，是推的）。
⇒ 進 AGENTS：**一筆讀數排除的是它那個症狀，不是那個變數的整個值域。**

### (R3) 編譯器那一格：**先掃放大器，那是免費的；它決定那三臂值不值得建**
子線自己標了推：「`mad` 融合、`rsqrt`／`log2`／`exp2` 的近似都是 ulp 級，累積到 5～15% 不合理」。
⇒ 照「寫『這一項不改平均值／到不了那個量級』之前，把消費鏈逐步寫出來並標線性或非線性」：
**ulp 級要變成 5～15%，需要一個放大器** —— 除法、`rcp`、`rsq`、`log`、
以及任何會翻邊的 `saturate`／`max`／比較邊界。
⇒ 第一步（純讀，程式本體在手上）：**列出受光那一段裡每一個這類指令，並問它在身體像素上有沒有靠近它的奇點**
（`rsq` 的參數接近 0、`log` 的參數接近 0、除數接近 0、落在飽和邊界上的比較）。
- **一個都沒有** ⇒ 那個「不合理」升級成量級論證 ⇒ **編譯器那一格按量級關掉，三臂不必建**。
- **有** ⇒ 三臂的目標從 665 條收到那幾條，而**臂 2 的輸入要挑在那個奇點附近**，不是挑一般像素。

### (R4) 三臂：**核准，而排在 (R2)(R3) 之後，並且臂 3 不是選項**
- 臂 1（原作 DXBC 建成 D3D11 PS）＋臂 2（`.inl` 編成 HLSL，同一組 c01 的 cbuffer／貼圖／插值）
  **是一個單位**（臂 2 單獨沒有比較對象）；它們一起把**翻譯器＋編譯器**和其餘分開。
- 成本（一支 Rust D3D11 小工具、輸入大多在手上）**可接受**，因為**兩種結果都改變下一步**：
  不同 ⇒ 指名那幾條指令；相同 ⇒ 見下。
- **而「相同」那一支要事先登記**：每一類輸入都量到相同、程式也量到相同、而輸出仍然不同
  ⇒ **那不是一個還要量的候選，那是我的補集本身錯了** ⇒ 照「補集要含輸入／消費者／輸出後處理」，
  消費者這一格也關掉之後，剩下的只能是 **Custom 節點到 framebuffer 之間的 UE 那一層**
  ⇒ **臂 3 不是選項，它是「相同」那一支預先登記的下一步。**
- **而三臂一律要帶正控**：同一支程式對自己跑兩次逐位元相同（排除輸入不決定），
  以及一個**已知會動的擾動**（改一個 cbuffer 值 ⇒ 兩臂都要跟著動），否則「兩臂相同」和「兩臂都沒跑」長得一樣。

### (R5) bake 那一腿：**那一行 `clip` 的讀還沒做**
一之四百零一 (R3) 登記的：那 12 張的 `clip` 欄是什麼。帳上 12-04 寫讀卡器 `clip=""` 是
「Maker 的肢體旗標 ＋ **手臂水平的 rest 姿勢**」⇒ 成立 ⇒ bake 那一跳按構造關掉。
一行讀數，和 (R2) 一起做。

### (R6) D1 的現狀
關掉：uniform、貼圖、ramp、keyword／變體、多一個 pass、render state、顏色線性化、
**程式本體（規則 → `.inl`，逐指令讀碼）**、取樣狀態、兩側的輸出轉換、手性、Gram-Schmidt、
ABI → vertex buffer、姿態蒙皮、資產特異的網格候選、兩側的身體網格值。
開著三格，而前兩格各是**一行讀**：**① `ok_atten` 的值**、**② bake 的 `clip` 條件**、
**③ 編譯器層（先掃放大器，再決定三臂）**。

## 一之四百零五　Face Fixes 三欄各落一支 —— **位置那一欄是我沒登記的第三支：那個差不來自那個 mod**

B 線 264-63（`0373b9ebf`，只改帳本、未推）。儀器：臨時根 `F:\OpenKoikatsu\Saved\Tests\FaceFixRoot1209`，用連結搭的、只換 `bo_head_00`，KK 安裝沒動；**裡面有 junction，不要遞迴刪除**。

### (R1) 三欄各落一支
| 欄 | 支 | 讀數 | 結果 |
|---|---|---|---|
| 切線 | **(a)** | 原作對 mod 資產 3e-8、**0 個不同**，`w` 0 個不同 | 那 **124 筆升成讀數**：來自 Face Fixes |
| 法線 | **(b) 沒發火** | 原作對 mod 資產 **1.48e-7** | **執行期法線就是資產的法線** ⇒ 身體那 **942 筆不用重看** |
| 位置 | **(c)，我沒登記這一支** | **兩份資產彼此相同 7.5e-8**，原作對**兩者都**差 **8.2 mm**（1112 個頂點，下臉前方） | **那個差不來自那個 mod**；執行期還有別的改寫者，**沒有名字** |

正控：我方原版對 Face Fixes 切線 124 個不同 ⇒ 換的檔真的被讀到；身體對原作與 264-60 相同。
中線 `ty`／`tz` 反號只記（原作對 mod 資產這一對裡**沒有**反號 ⇒ 它屬於那 124 筆）。
⇒ 進 AGENTS：**一個具名的覆寫被歸因到幾個欄位時，要逐欄問「那兩份候選資產在這一欄上本來一不一樣」**
—— 相同 ⇒ 這一欄的差根本不來自它；而**只要有一欄對上了，整個歸因看起來就對了**。
（我登記的兩支**都預設了「那個差來自那個資產」** —— 第三支是「兩份資產相同而執行期和兩者都不同」。）

### (R2) 那個沒有名字的改寫者 —— **立成自己一列，不配機制**
分母：**1112/2695 個頂點、最大 8.2 mm、下臉前方（y −0.03～0.11）**；只碰位置，**不進法線與切線**；它是 **D3** 的，不是 D1（身體那一欄兩側相同）。
**而第一問不是它是什麼，是那個比較的兩個端點是不是同一個階段** —— 照今天上午那條
（相鄰兩節的端點要逐字相同）：原作那側是**執行期** `sharedMesh`，我方那側是 **bake 之前的 `rest_*`**
⇒ 若臉上有一個我方不在這一跳套的形變（臉 shape／FBS 被烘進網格），那個 8.2 mm 是**階段差，不是缺陷**。
⇒ **而它有一個很強的約束**：**身體用同一個儀器、同一組端點，對到 5.9e-8**
⇒ 階段差那一支必須解釋**為什麼只碰臉** ⇒ 兩支都還開著，而分開它們的是下面這些讀（都便宜）：
1. **換第二張卡再量一次**（一次 `--mesh-dump`）：臉參數不同的卡**位移圖案也不同** ⇒ 它由卡片資料驅動（臉 shape／ABMX）；**逐卡相同** ⇒ 全域的改寫者。**這一問分開整個類別。**
2. **那個位移落不落在臉 blendshape 的 delta 張成的空間裡** —— 落在 ⇒「shape 被烘進網格」；不落在 ⇒ 另一種改寫。
3. 原作那個 renderer 的 `sharedMesh` 是**資產本身還是一個實例**（名字帶 `(Clone)`／`Instance`）—— 一行讀。
⇒ **在這三件之前不要寫成缺陷，也不要寫成階段差。**

### (R3) A 線那一刀的方向預期要逐欄寫（我已經發過去）
套上 `bo_head_00` 的 override 之後：**切線那 124 筆會動**（可驗）；
**位置那 1112 筆按構造不動**（兩份資產的位置相同）；**法線本來就相同**。
⇒ 少了這一句，A 線套上覆寫、看到位置還差 8.2 mm，**會讀成修法沒生效**。

### (R4) 排序（確認）
B 線自己排的是「先讀烘焙條件（`clip`）→ 翻譯器」，而我上一則給的是三件：
**① `ok_atten` 的值 → ② `clip` 條件 → ③ 掃放大器（再決定三臂）**；它送這一則時我那一則還在佇列裡。
⇒ 順序不變，**①②③ 之後**才是 (R2) 那三件（D3，不在 D1 的關鍵路徑上）。

## 一之四百零六　bake 那一跳算完了 —— 男體按構造關掉、女體一個有數字的局部分歧；**而我那個「clip 空 ⇒ 關掉」被正確地拒絕了**

B 線 264-64（`59c7855a8`，ok-extract 加 `OKBAKEHOP` 診斷、只在 `OK_TBN_FULL` 下印；未推）。`DefaultGame.ini` hash 沒變、兩個 UE 目標都 Succeeded。

### (R1) 那個讀做對了，**而從它推出來的關閉是我的錯**
`clip` 欄：12-08 起 **140 份日誌、855 次開卡**，三種選動畫的行（game clip／Studio row／external）**全部 0 行**
⇒ D1 那幾趟全部 `clip=""`；**正控**是同一把 grep 在 12-04 PinScene 那兩份日誌裡抓到 `OK Studio animation row=`。
（它明寫這一讀在登記之前就做了，**是讀不是量** —— 那個分寸對。）
⇒ **而「`clip` 空 ⇒ 按構造關掉」不成立**：`bind_body` 是**不帶 shape 的 T-pose**，而 GPU 的姿態**帶 shape 與 ABMX**
⇒ `pose == bind` 不成立。**真正的條件不是那個欄位，是 `pose·bind⁻¹`。**
⇒ 進 AGENTS：**一個「按構造等價」的條件要寫成那個恆等式自己的量，不要寫成一個使用者層的狀態**
（和「一個讀回的鍵可能是一個代理」同一條，**而這一次那個讀本身沒有錯** —— 讀成功了，推出來的關閉是假的）；
而**這個專案裡寫姿態的不只動畫**：shape、ABMX、動態骨、PV 都寫。

### (R2) 改用算的，而結果分兩族
算式：我方兩跳 `normalize(Σw P·R⁻¹·normalize(Σw R·B·n))` 對 Unity 一跳 `normalize(Σw P·B·n)`；CLI 開卡，c01／c03／c12。
**正控**：單骨頂點 ≤1.2e-5°、unmatched 0。
- **c12（男體）**：`R·B` 的 3×3 偏差 **9e-7** ⇒ **按構造關掉，對任何姿態成立、含動態骨。**
- **c01／c03（女體）**：**14 根胸骨**（bust01/02/03、bnip 系列，左右各一）`R·B` 偏約 **21°**；
  多骨頂點 8658/9048，平均 **0.039°／0.057°**，最大 1.06°／2.15°，≥0.39° 的 **348（4.0%）／526（6.1%）**；
  主導骨是 spine03／spine02／bust02／bust01（都在 torso 框裡）。
  對 N·L：平均 ≤0.001、單點 ≤0.038、只在約 5% 的頂點 ⇒ **解釋不了 D1**（−13～−37 階、大片）
  ⇒ **一個真的局部分歧，記成一列。**

### (R3) 它沒算的那一件 —— **不要排 palette dump，先問支撐集**
它誠實列出：胸的 Ver02 動態骨在拍照那一帧把胸骨轉多少沒算，**而誤差會隨胸骨的相對旋轉放大**；要算就得在讀卡器 dump 一次那一帧的 palette。
⇒ **而放大改變量級，不改變支撐集** —— 一個權重裡不含那 14 根骨的頂點，**不管放大多少，誤差恆為零**
⇒ **那個支撐集是放大無關的覆蓋上界，而數它是免費的**（資料在手上）：
**身體有多少比例的頂點對那 14 根骨之一有非零權重**（連同它在 full／torso 兩個取景的可見像素比例，若便宜）。
- **支撐集小** ⇒ bake 那一跳**在任何放大之下**都解釋不了 D1 的覆蓋（大片）⇒ **palette dump 不必做**。
- **支撐集大** ⇒ 那個 dump 才有正當性，而它要取**拍照那一帧**。
⇒ 理由：D1 的症狀是**大片**，而放大只讓每個頂點的誤差變大、不會讓一個恆為零的頂點變成非零
⇒ 先量那個與放大無關的上界，再決定要不要拍。
（這個推論**還沒有被量到**，所以**不進 AGENTS**，先留在帳上；支撐集回來之後再決定它值不值得立成規矩。）

### (R4) 修法不登記，而那一列的身分要寫清
改成一跳、或讓 bind 樹對齊 bindposes —— **不修**，理由三條：
① 它在 D1 的門檻以下（≤0.038 單點、約 5% 頂點）；
② 它改的是**每一個場景共用的蒙皮路**（人群、街區、讀卡器、Studio）⇒ 一刀的範圍遠大於這一列；
③ **而它仍然是一條忠實性分歧**（我方的兩跳合成不是 Unity 做的那件事）⇒ 那一列**開著、帶數字**，不是關掉。
⇒ **而它的範圍要寫出來：這一筆是 `clip=""`。** 在任何有姿態的組態（街區、1 對 1、Studio）同一跳**更大**，
而**那裡沒有人量過** —— 而那正是使用者的產品線 ⇒ 自己一列，分母未量。

### (R5) 順序（不變，而它送這一則時我上一則還在佇列裡）
**① `ok_atten` 在 `strength=0` 時是不是恰好 1 → ② 掃放大器（除法／`rcp`／`rsq`／`log`、會翻邊的 `saturate`／比較，
問它在身體像素上有不有靠近奇點）→ ③ 那三臂（臂 1＋2 一個單位，臂 3 是「兩臂相同」那一支預先登記的下一步）**。
(R3) 的支撐集可以併進 ①② 那一趟（同一次 CLI 開卡）。Face Fixes 那個沒有名字的改寫者（D3）排在這些之後。

## 一之四百零七　`ok_atten` 與放大器都關掉了，三臂不必建 —— **而「UE 那一層開著」是我上一輪的登記，帳上早就有讀數；真正開著的是它的彩度那一半**

B 線 264-65（`5280b5e36`，F 樹本地未推）。①②③ 全做完：`ok_atten` 在 `strength=0` 時**恰好 1**
（讀碼 ＋ 執行期 `ok.Mat show`，c01 8/8、c03 6/6 全 `0.000000`，活性控制 `_SpeclarHeight 0.985`）
⇒ **264-48 那 30 行的最後一行關掉，整段差都關掉了**；
放大器掃過（`÷feather` 兩側同值 ≤4.8×、鏡面指數 ≤0.01 階、法線與 matcap 分母 ≥1、
rim 與 camera-roll 的係數是 0、`rsq` 離奇點很遠、法線 z 的 `sqrt` 輸入逐位相同）
⇒ **編譯器那一格按量級關掉，三臂照登記不建。**

### (R1) 它寫的「UE 那一層開著」—— **引用的是我的登記，而那一格帳上已經有讀數**
它寫「Custom 節點到 framebuffer 之間的 UE 那一層，也就是你在三臂『相同』那一支事先登記的下一步」。
**而 264-51（一之三百八十八）量的正是那一段**：`OK_KKUTS_DEBUG=o0.xyz=floor(frac(v1.x)*8)/8`
⇒ c01 full／torso 八個峰 `0/99/137/165/188/208/225/241` 對純 sRGB 編碼的期望
**8/8 在 ±1 階內，膚色那一段也一樣** ⇒ 當時的結論是「第三類對 D1 完整關閉」。
⇒ 而我這一輪補了一個**它沒寫、而我該驗的**那一跳：**那把尺量的是不是產品那條路**
—— `OKKKUTSDebugParent`（`KKRuntimeSharedMaterial.cpp:541-613`）是
`DuplicateObject<UMaterial>(Source,…)`：**同一個 `UMaterial` 的複本**，
只在 Custom 節點的程式字串裡、`return` 之前插一行；**下游整段（圖的尾端、blend、
後處理、framebuffer 編碼、PNG 寫出）是產品的那一份**
⇒ 照「比對要從實際被載入的那個產物取」，那一段的身分成立。
⇒ **所以那一格不是開著的，而我上一輪把它登記成「下一步」是錯的**（它早就被量過了）。

### (R2) **而它真正開著的那一半，是我和 264-51 都沒寫的：那把階梯只取樣了灰軸**
`o0.xyz=floor(frac(v1.x)*8)/8` 寫的是 **R=G=B** ⇒ 跨值域 ✓、**而只沿灰軸**。
**沿灰軸恆等不等於恆等**：一個彎彩度的轉換（3D LUT、飽和度曲線、逐通道不同的 tone curve）
**按構造**在那把尺上看不見 —— **而 D1 量在膚色上，膚色不在灰軸。**
- 已知的那一個成員（顯示飽和度 LUT，`KKPreviewActor.cpp:13390-13401`）在 D1 的基底上**是關著的**
  （`OK_NO_LUT=1`，帳上 18790／18935／19002 量到）⇒ **不是它**；
  **而那一族在被取樣之前不是空的。**
- **判別式免費、同一個 hook、不必建置**：三條逐通道的階梯（或一條帶固定彩度的階梯）
  ⇒ 逐通道對純 sRGB 編碼的期望比。三條都對上 ⇒ 輸出轉換逐通道獨立且恆等 ⇒ **整族關閉**；
  對不上 ⇒ 一個有名字的彩度相依轉換，而它的方向量得出來。
- **而 264-51 那一則沒有寫它自己的基底**（有沒有帶 `OK_NO_LUT=1`／`OK_NO_BLOOM=1`）
  ⇒ 照「一個『全域成分』的讀數要在被測的那條路上取」與「一個成分的『已匹配』要在每一趟自己讀回來」：
  **那一句要補上**；若那趟的基底和 D1 不同，它的恆等讀數是在另一條組態上取的。
⇒ 進 AGENTS：**一把沿一個軸的階梯，關不掉一個離那個軸彎的轉換 —— 而它在那把尺上恆為通過**
（「一個點證明不了一條曲線」的上一個維度：那裡是點對曲線，這裡是線對曲面）。

### (R3) 而順手量到一件比它大的：**那個合成基底有兩個臂沒進版控**
E 樹程式裡 **`OK_NO_LUT` 8 筆**（進版控、預設關、自己有守門 `OKDisplayFilter.spec.cpp`）⇒ 尺是活的；
**`OK_ARM_AMBSHADOW` 0 筆、`OK_NO_BLOOM` 0 筆** ⇒ **兩個都沒提交**
（`Plugins/` 是共用程式 ⇒ 在另一棵樹提交過的會出現在這裡；這個 0 的意思是「沒有提交」，
**不是**「F 的工作樹裡現在沒有」）。
⇒ **而 `OK_ARM_AMBSHADOW` 正是已經靜默消失過一次的那一個**（`git checkout HEAD`，AGENTS 有記）
⇒ 自 264-2x 起每一筆 D1／D2／D4 都引用這個基底，而**任一趟少了一個臂，成分表就帶一句假的「已匹配」**；
量級不小 —— `OK_NO_BLOOM` 自己是 29/34 格、c01 full 32.13 對 27.63。
⇒ **這一刀是已經在帳上的處方第二、三次付錢**：把那兩個臂落成**進版控、預設關的閘**；
而加上一個新的另一半：**每一趟的輸出印一行「我跑在哪些臂上」**（免費）——
有那一行，一個死掉的臂當場看得見。AGENTS 那一條已就地補上量到的分母與這一句。

### (R4) 而若那三條彩度階梯也對上 —— **那就是我的補集第三次短了**
輸入每一類、消費者（翻譯器）、輸出轉換全部關閉而輸出仍然不同
⇒ **問題不在候選清單，在那張補集本身**（第一次漏貼圖整類、第二次漏消費者自己）
⇒ 下一步不是再找一個候選，是**帶出處的補集重審**：
把進入一個身體像素的每一個量端到端列一次，每一項各寫**關掉它的那一筆讀數、那一筆的邊與兩個端點**。
我現在就點名兩項我認為沒在清單上的：
1. **TBN 以外的逐頂點插值** —— UV（`v1`、以及 uv2/3/4 的 `v2`）與**頂點色 `v8`**；
   264-60 那一組兩側比較涵蓋的是位置／法線／切線／`w`，**這幾個沒有**。
   而成本接近零：那個除錯 parent **已經有 `vcol` 與 `uv34` 兩個模式**（`:563-564`）
   ⇒ 我方那一側是一趟拍圖，參考那一側是一次 mesh channel 的讀，不必拍。
2. **`_ambientshadowG` 在今天的基底上到底匹不匹配** —— 它翻過一次，
   而讓它為真的那個臂正是 (R3) 那個沒進版控的 ⇒ **要在每一趟自己讀回來**，不可以從上一趟繼承。

### (R5) 順序
**① 三條彩度階梯 ＋ 把 264-51 的基底寫進帳（同一趟）→ ② 把那兩個臂落成預設關的閘、每趟印基底那一行
→ ③ 若 ① 對上：補集重審（含上面兩項）**。
而**編譯器那一格是讀碼＋量級，比執行弱** ⇒ 若補集重審也找不到東西，那三臂回來。
支撐集（身體有多少比例的頂點對那 14 根胸骨之一有非零權重）仍然是 palette dump 的門，**還沒回報**。
D3 那三件（沒有名字的臉改寫者）排在這些之後。

## 一之四百零八　支撐集量完 —— **胸以外恆為 0，而那個 0 與放大無關** ⇒ palette dump 不做；而我上一輪留在帳上的那個推論現在升成規矩

B 線 264-66（`ee4162c29`，F 樹本地未推）。它送這一則時我一之四百零七還在佇列裡（所以它仍寫「UE 那一層開著」—— 那一格已在一之四百零七 (R1) 更正）。

### (R1) 讀數
對那 14 根胸骨有非零權重的頂點：
- **c01／c03：2080/9048（23%）**，按靜止三角形面積 **8.2%**（三角形有一個角在集合裡就整片算進去 ⇒ **上界**），**全在胸**。
- **c12：0。**
- 兩張女卡**逐值相同** ⇒ 支撐集只看**權重與綁定姿態**，不看卡片。
- **正控**：同一趟的 `OKBAKEHOP` 主行和 264-64 逐字相同。

### (R2) 判 —— 它判對了，而理由要寫成「形狀」不是「量級」
胸以外**恆為 0**，而那個 0 **與放大無關** ⇒ 不管動態骨把胸骨轉多少，烘焙那一跳
**按構造不可能是一個大片的成因** ⇒ **palette dump 不做。**
⇒ **而它關掉的是「形狀」那一半**：支撐集**不給量級的上界** ⇒ 胸上的量級在放大之下沒有上界
⇒ 哪天有一列的症狀**落在那個支撐集上**（集中在胸），那個 dump 回來 ——
**而那一列不限於 D1**（它寫的是「只有 D1 被證明集中在胸上」，我把它放寬成任何一列）。

### (R3) 它列的那個未量 —— **不量，而理由要寫下來**
「這 8.2% 在 full／torso 兩個取景裡佔多少可見像素（torso 裡會更高）」：
照「一個兩種結果都不改變決策的量測，不值得花成本」——
**不管那個比例是多少，胸以外的覆蓋是 0** ⇒ 烘焙那一跳還是不可能是 D1 的大片成因；
而若以後有一列集中在胸，要量的是**量級**（那個 dump），不是像素比例
⇒ **兩種結果都不改變下一步** ⇒ **不拍**，而這一句要寫在那一列旁邊
（照「一個沒有消費者的未判，和一個等著被量的未判長得一模一樣」）。

### (R4) 而那個 23% 的範圍
支撐集是**那一份身體網格**的性質（c01／c03 逐值相同就是證據）
⇒ 它涵蓋共用那份網格的卡，**不是 12 張** —— 這 12 張掛著**四種**不同的身體網格
（9048／8681／8954／9007／8302，一之三百九十七）；c12 的 0 是量到的。
⇒ 那一列照登記留著：**開著、帶數字、不關**；範圍只到 `clip=""`，
有姿態的組態（街區、1 對 1、Studio）同一跳**更大而沒有人量過** ⇒ 自己一列。

### (R5) 進 AGENTS —— 我上一輪明寫「還沒被量到，所以不進 AGENTS」的那個推論，現在量到了
**「支撐集上界」：一個候選帶著一個未量的放大時，不要先去量那個放大 —— 放大改變量級、不改變支撐集，
而一個按構造恆為零的地方不管放大多少都還是零。** 做法：先問「那個放大按構造碰不到哪裡」，
那個集合免費（資料在手上）而且與放大無關；形狀對不上 ⇒ 候選關掉。
反面：**它只關掉形狀那一半，不給量級的上界。** 範圍：那個數字是那份網格的性質，不是那幾張卡的。
（和「一個讀不回來的量可以被它的符號上界關掉」同族 ⇒ 就地接在那一條後面。）

### (R6) 順序（不變，一之四百零七 已派）
**① 三條逐通道的彩度階梯 ＋ 把 264-51 自己的基底寫進帳 → ② `OK_ARM_AMBSHADOW`／`OK_NO_BLOOM`
落成進版控、預設關的閘 ＋ 每趟印一行「我跑在哪些臂上」→ ③ 若 ① 對上：帶出處的補集重審。**
D3 那三件排在這些之後。編譯器那一格是讀碼＋量級、比執行弱 ⇒ 補集重審找不到東西時那三臂回來。

## 一之四百零九　彩度那一族關掉（帶殘餘與範圍）—— **而我那個「兩個臂沒進版控」是錯的：那是整合缺口；而「264-51 的基底帳上寫了」也不成立**

B 線 264-67（`6c86d35c0`，F 樹本地未推）。兩個 UE 目標都 Succeeded、`DefaultGame.ini` hash 沒變、slot 已 release。

### (R1) ① 彩度階梯 ⇒ 關掉，而範圍要照規矩自己寫
`o0.xyz=floor(frac(v1.x)*8)/8*float3(1,0.75,0.6)`（比照膚色彩度），讀卡器、c01 full／torso：
- **臂 A（D1 基底）**：7 級 × 3 通道對逐通道 sRGB 編碼都在 ±1 階內，**只有最高級的 B 是 −1.7 階**；
  灰階在相近值時是 +0.5 ⇒ **B 相對偏低約 2 階**（略增彩度）⇒ **成因未讀，記成一列。**
- **臂 B（正控，LUT 開）**：k=1..7 落在 ±1 內的像素**全部是 0**；第 1 級 (99,86,77) → (48,10,8)
  ⇒ **這把尺看得見彩度。**
⇒ **判：彩度那一族在 D1 基底上關掉**（≤2 階、只在一個通道，而 D1 是 −13～−37 階）。
⇒ **而範圍要寫出來**（照我昨天那條規矩自己的要求）：那條階梯是**一條射線**（固定彩度比），不是一個色域
⇒ 它關掉的是**灰軸 ＋ 膚色那一條射線** —— 而那正是 D1 住的地方，**所以這一格夠了，
而它不是「輸出轉換恆等」**。AGENTS 那一條已就地補上這一段（讀數 ＋ 殘餘 ＋ 範圍）。

### (R2) ② **我那個「兩個臂都沒進版控」是錯的** —— 而我手上就有那條規矩
我在 E 樹量到 `OK_NO_LUT` 8 筆、`OK_ARM_AMBSHADOW` 0 筆、`OK_NO_BLOOM` 0 筆（帶活性控制）
—— **那個讀數成立**；而我寫的推論是「`Plugins/` 是共用程式 ⇒ 在另一棵樹提交過的會出現在這裡
⇒ 這個 0 的意思是沒有提交」—— **那預設了兩棵樹已經整合。**
量下去：兩個臂**早就進了 F 的版控、預設關**（`4f94ca8c1`／`efcf27ddf`，F 的 HEAD 與工作樹各 3／4 筆）
⇒ **那個 0 是整合缺口。**
⇒ 這正是帳上已有的那一條（「一處可能在另一棵樹上已經修好，而在這一棵上長得和完全沒修一模一樣
—— 而兩個半邊都進了版控，只是還沒整合」）⇒ **不寫新規矩，就地把我那個錯的例子換掉**，
並寫明分開它的是**去另一棵樹讀一次**。
⇒ **而那一條的骨幹不受影響**：`OK_ARM_AMBSHADOW` 確實被 `git checkout HEAD` 撤掉過一次（帳上有），
所以「每一趟印出它跑在哪些臂上」仍然必要 —— **而它當天落地，而且帶兩臂**：
拍完讀那個行程自己的日誌、印出實際生效的臂；**要了某個 `OK_NO_*`／`OK_ARM_*` 而日誌裡沒有對應那一行
⇒ FAIL、結束碼非 0**（正面三個臂都 confirmed；反面 `OK_ARM_NOPE=x` ⇒ FAIL），
並順手補掉一個洞（`OK_NO_LUT` 以前沒有自己的一行、會落進「LUT missing」那一支）。
⇒ 升級：那一半從**處方**變成**落地並帶反面臂**。

### (R3) 而它回「264-51 的基底帳上其實寫了」—— **我去讀了那一則，不成立**
一之三百八十八 整則裡 `基底`／`OK_NO`／`OK_ARM`／`組態` **一個都沒有命中**。
那一則寫的是「**log 確認臂上了**」，而那個「臂」是**除錯那個 hook（`OK_KKUTS_DEBUG`）**，
不是基底那三個 ⇒ **「那一趟跑在哪個基底上」帳上仍然沒有**（一句話的成本，請補）。
⇒ 這是「一個 needle 可以同時是兩種東西的名字」**住在我們自己的散文裡**：
這個專案的「臂」指兩組東西，而一句關於其中一組的確認會被讀成關於另一組的
⇒ 不寫新規矩，**就地把這個實例接在那一條後面**。

### (R4) ③ 補集重審 —— 它的形式要先定，否則它會變成「那兩項的清單」
它要做的兩項方法都對：UV／頂點色（`v1`／`v2`／`v8`）在**兩側網格 dump 加 uv0–3 與 colors、離線逐值比**
（同 264-60，不拍圖）；`_ambientshadowG` 讀這一趟的 arm 日誌行、和參考那一側比。
⇒ 而我加三件：
1. **那張表每一項三欄**：關掉它的那一筆讀數／**那一筆的邊**（兩側／我方對我方／來源讀碼）／**兩個端點**
   （哪一個函式的輸出、哪一個結構的欄位，而相鄰兩節的端點要逐字相同）——
   補集短過兩次，兩次都是因為條目少了這三欄。
2. **已經關掉的那些也要列**，連同出處；只列新的兩項不是重審。
3. `_ambientshadowG` 的**參考那一側要在同一趟讀回**，不可以引用上一輪
   （照「一個成分的『已匹配』要在每一趟自己讀回來」—— 那一格正是因此翻過一次）。
⇒ **而要先說出這張表真正的產物**：若每一項都關閉而輸出仍然不同，那不是「沒有東西可查」，
那是**其中某一筆「已關閉」的讀數端點配錯了或邊標錯了** ——
重審的價值就在把那一筆指出來，所以**不要停在「全部關閉而還是不同」**。

### (R5) 整合（給使用者的一列）
E 缺 F 的 `4f94ca8c1`／`efcf27ddf`（以及先前的 `a518cc6aa` 那一族），F 缺 E 的 `babfb12a8` 那一族
⇒ **兩個方向都要整合**，而那是使用者的決定；兩邊的提交都在本機、未推，我不合併、也要求兩邊不要 cherry-pick。

## 一之四百一十　補集重審做完 —— UV／頂點色兩側逐值相同；**而 `_ambientshadowG` 那一格不是「不完整」，是「那一跳沒有被比過」**，而最後一格我排的是量級臂不是矩陣比

B 線 264-68（`77a401443`，F 樹本地未推）。兩個 UE 目標 Succeeded、`cargo check` 兩種配置都過、KK 探針建過、`DefaultGame.ini` hash 沒變、slot 已 release。表裡逐項寫了那三欄（讀數／兩端／狀態）—— 形式照我上一則，收下。

### (R1) UV／頂點色：關閉，帶一個具名的局部殘餘
- **身體 9048／9048**：四組 UV 都 **≤4.8e-8**、>1e-6 的 **0 個**；**頂點色 0 個不同**。
- **臉**：四組 UV 都 **≤5.9e-8**；**兩側都沒有頂點色**。
- KK 那一趟 **config／plugins 0 differ**（照我上一則要的那一半）。
- `v8` 在程式裡只縮放 `_overtex1/2` 的 UV（乳頭、陰毛），值大多是 0/255 ⇒ 任何解碼下都不變；
  **UE 讀頂點色時有沒有 sRGB 解碼沒讀** ⇒ 影響局部（約 730 個頂點的 UV 縮放，≤3%）⇒ **一列，不是大片候選。**
⇒ 那一項從「沒在補集上」變成「兩側逐值相同」，而它正是我上一則點名的兩項之一。

### (R2) `_ambientshadowG` —— **我不收「有讀數但不完整」這個分類**
它落了一道每趟讀回的守門，而**它讀的是 MID（下游那一端）**：c01 8/8、c03 6/6 都是
`0.215861×3, 0.782051` ⇒ **alpha 對上參考的 0.782**（兩側，成立）。
**而 rgb 是 0.2159 對參考量到的 0.502**（＝128/255），差 **2.33 倍**，
而 0.2159 的理由是**讀碼**（來源 `Shader.SetGlobalColor` ＋ 那一側是線性色彩空間），**沒有 GPU 端的讀數**。
⇒ **問題不在「讀碼不夠強」，在那一跳的上游端點沒有印**：「我方讀到 0.2159」同時和三件相容 ——
**臂要求 0.502 而我方這條路多做一次 gamma→linear**／**臂只設 alpha**／**臂沒開**。
⇒ **而這不是帳目問題：那個 2.33 倍有沒有上界，取決於先前那個值臂改了哪幾個分量** ——
改了 rgb ⇒ 效果已量到（D1 中位數 −33.12 → −31.09，約 2 階）；
**只改了 alpha ⇒ 那個 2.33 倍今天沒有任何上界。**
⇒ 要的是**一個欄位**：那一行同時印**臂要求的值**與**落地的值**。進 AGENTS（就地接在端點那一條後面）。

### (R3) 最後一格（`cb4` 進 matcap）—— **我排量級臂，不排矩陣比**
它給兩個選項：兩側讀回 `UNITY_MATRIX_V` 逐值比／直接在 matcap 那一段做值的臂。**我排後者**，三個理由：
1. **它答的是「這是不是成分」，而矩陣比答的是「兩個矩陣一不一樣」** ——
   而矩陣相等推不出 matcap 的貢獻小，矩陣不等也推不出它能解釋 33 階。
2. **一條路的總貢獻是它裡面每一個候選的上界**，而量總貢獻是**一個臂**（`OK_KKUTS_PATCH_AFTER`／`OK_KKUTS_PATCH`
   那一族，不必建置），比兩側的逐值比便宜 ⇒ 若 matcap 的總量 ≤ 幾階，`cb4`、視空間法線、
   鏡頭滾轉那一支**整條按量級關掉**，矩陣根本不必讀。
3. **而那個臂的讀數不是「離參考多遠」** ——
   把 matcap 歸零會**憑空加一個新的不匹配**（參考那側有 matcap）
   ⇒ 照「一個『把我們這側的 X 換掉』的臂，在兩側的 X 本來就相同時量到的是另一件事」：
   **它量的是那一項自己的量級**，而那一句要寫在登記裡，否則回來的數字會被讀成一次方向測試。
⇒ **而同一趟免費再取一個數**：D1 在身體那幾格的 **`raw` 對 `hp`**（低頻對 tile 結構）——
那兩欄本來就在既有輸出裡。matcap 的誤差是**空間結構**的（查找位移 ⇒ 高光移位），
而 D1 若幾乎全在低頻，那一格**按形狀**也解釋不了它 ⇒ 兩個理由各自獨立。
⇒ **而「一條路的總貢獻是它裡面候選的上界」這一句還沒有被量到** ⇒ **先不進 AGENTS**
（照支撐集那一輪同一個分寸，而那個分寸已經付過兩次）；數字回來再決定。

### (R4) 而若這一格也關掉而 D1 仍在
照我一之四百零七 (R4) 的登記：**那就是補集本身第三次短了** ⇒ 不是再找一個候選，
而是**去看那張重審表裡哪一筆「已關閉」的讀數端點配錯了或邊標錯了** ——
而這一輪的 (R2) 正好是那種東西的第一個實例（一道綠的守門，而它只讀了一端）。
那三臂（D3D11）在那之後回來，而它們的理由仍然是「編譯器那一格是讀碼＋量級，比執行弱」。

## 一之四百一十二　`_ambientshadowG` 的身分被一個等式免費答掉 —— **而剩下那一問的兩支符號相反**；而 `cb4` 的順序我翻過來，依據換掉

B 線 264-69（`8b5e125eb`）、264-70（`378c8b4bf`），F 樹本地未推。

### (R1) 264-51 的基底補上了 —— 而三個臂的證據**強度不同，要標**
那一趟自己的日誌（`20261208-233434-3a8dd571.log`）：`OK arm OK_ARM_AMBSHADOW=studio`、`OK arm OK_NO_BLOOM=1` 都在、命令列帶 `EnableShadows=True`
⇒ **兩個是直接的臂行**；而 `OK_NO_LUT=1` 那時**還沒有自己的一行**，證據是舊 else 分支印的「LUT missing」2 行
⇒ **那是一次排除法**（那一行只在「LUT 檔不在」或「`OK_NO_LUT=1`」時出現，而 LUT 檔在）。
⇒ 收下，而那一支要標：它押在**「那一趟 LUT 檔存在」**上，而若那是**今天**讀的而不是那一趟讀的，它是一次跨時間的代換
（照「拿一個歷史基線來比之前，先問那一側的組態有沒有被後來的某一刀改掉」）⇒ 一句話，請補是哪一筆。

### (R2) `_ambientshadowG` —— **我要的那個欄位，身分那一半被一個等式免費答掉了**
兩側在同一小時讀回：參考 getter `0.5019608×3, 0.7820513`（colorSpace Linear、config／plugins 0 differ、檔案備份逐字比）；
我方 `0.2158605×3, 0.7820513`。而 **`0.2158605 ＝ Linear(0.5019608)`**。
⇒ 我上一則登記的三支裡**兩支按巧合死**：「臂只設 alpha」與「臂沒開」——
一條**不讀參考那個值**的路，不可能落在它的線性化值上**到 7 位**
⇒ **我方確實在要求參考那個值並轉換它。**
⇒ 照「處理一個巧合，找出兩邊是不是同一個來源，比算基率強」，**而這一次同源是一個等式**
⇒ **那個欄位的「身分」用途取消；「界」那一半照舊要它**（見 R3）。AGENTS 已就地補上這個精煉。

### (R3) **而剩下那一問換了形狀，而它的兩支符號相反 ⇒ 這一格不是關閉，是一條有符號的殘餘**
剩下的不是「我方在要求什麼」，是**「來源那一側的上傳有沒有做同一個轉換」**（`Shader.SetGlobalColor` ＋ 線性色彩空間，**讀碼**，GPU 端沒有讀數）：
- **有轉換** ⇒ 兩側 GPU 都拿到 0.2159 ⇒ **這一格關閉。**
- **沒有** ⇒ 來源的 GPU 拿到 **0.502（2.33 倍）** ⇒ 來源的暗部更亮 ⇒ **我方更暗**
  ⇒ **正是 D1 的方向**，而量級 2.33 倍。
⇒ 所以它**排在三臂之上**，而**最便宜的那一步不是跑一趟，是讀一行**：
**先前那個值臂到底寫了哪幾個分量** —— 寫了 rgb ⇒ 那一項的全幅已經被量到（D1 中位數 −33.12 → −31.09，約 2 階）
⇒ **整條殘餘按量級被夾在約 2 階，而 D1 是 −13～−37 階 ⇒ 這一格按量級關掉，不必新跑任何東西**；
只寫了 alpha ⇒ **今天沒有任何上界 ⇒ 它是第一候選。**
⇒ 這一步**零成本而且決定性**，所以它排在 `cb4` 之前。

### (R4) `cb4`：**我把順序翻過來，而依據換掉了**
我上一則排「量級臂先於矩陣比」，依據是**「那一格是一整條路，而一個臂便宜地夾住整條路」**。
而這張三欄表把那一格**收到一個未讀的輸入**（那一段其餘的都有讀數）
⇒ **依據不成立了** ⇒ 兩側逐值比**先做**，三個理由：
1. 一個**兩側相等**的讀數，對那張表是比一個量級上界**更強**的條目（它是「已匹配」，不是「它很小」）；
2. 探針此刻是熱的（264-48 §3 已能讀 renderer 矩陣），我方 `ok.Mat` 讀回 cb4 免費 ⇒ **現在最便宜**；
3. 而**不等**的時候那個量級臂自己回來（那時它要夾的是一個具名的差，不是一整條路）。
⇒ 照「一個理由被換掉的刀，順序可以不變，而帳上要寫新的那個理由」——**這一次順序也換了，兩件都寫。**
⇒ 而**形狀那個獨立的理由不變**：視角矩陣的旋轉給出的是**結構性**的 matcap 位移（查找移位 ⇒ 高光移位），
而 D1 是近乎均勻的變暗 ⇒ **不管矩陣相不相等，這一格按形狀解釋不了 D1**
⇒ 所以順便要那個免費的數：**D1 在身體那幾格的 `raw` 對 `hp`**（兩欄本來就在既有輸出裡）。

### (R5) 輸出轉換那一格 —— **它是我 (R4) 登記的那種東西的第一個實例，而「兩側各量過一次」不是對稱端點**
我方是 KKUTS 的 `o0` 注入階梯（**我方對我方**，端點＝身體材質的輸出 → PNG）；
參考是**另一個注入點**（unlit patch，264-54）⇒ **兩個不同的端點**，而兩個讀數各自乾淨
⇒ 照「相鄰兩節的端點要逐字相同」：**這一格今天寫成「已關閉」是錯的。**
⇒ 要的是**同一個具名量的兩端**：參考那一側一個走**身體材質自己的輸出**的已知值。
做不到 ⇒ 那一格要照實寫成
「我方：端到端量過（身體材質 → PNG）；參考：framebuffer 編碼一個點（清除色）＋程式最後一段由逐指令同一性（讀碼）
—— **不是同一個端點，而那就是殘餘**」，**不要寫成已匹配**。
⇒ 而它還有一個已知的洞要寫進去：**實際被載入的那個資產與 `.inl` 差 30 行**（28 行取樣器改名 ＋ `ok_atten` ＋ return）
⇒ 逐指令同一性涵蓋的是 `.inl`，不是被跑的那一份。

### (R6) 排序（這一輪）
**① 讀一行（值臂寫哪幾個分量）→ ② `cb4` 兩側逐值比 ＋ `raw`／`hp` → ③ 輸出轉換的對稱端點 → ④ 三臂。**
①②③ 全部關閉而 D1 仍在 ⇒ 照一之四百零七 (R4)：那是**補集第三次短了**，去翻那張表裡端點配錯或邊標錯的那一筆
—— 而 (R5) 已經是其中一筆。

## 一之四百一十三　A 線的行為臂做出來了，**而它自己的預測被自己否證 —— 臂有牙、分母錯了，兩件分開**

A 線（`e-cardload`，E 樹）回報：① 的活性數兩趟全量在背景跑；而**「raw ask ⇒ 101 張每一張都會失敗」那個預測被它自己的臂否證：11 張裡 9 張失敗、兩張沒有**。

### (R1) 收下，而兩件要分開寫
- **臂有牙（成立）**：9 張打不開 ⇒ 「那個新查詢對既有 OK 卡是可選的」**不是一句宣告，而是一個量到的性質** —— 那正是我要那條臂的理由。
- **分母錯了**：登記的是 101/101，量到 9/11。
⇒ 照「一個預測要帶一條在任何假設下都必須成立的腿」：那條腿是「**至少一個會失敗**」，而 101 那個數是**一個分母**
⇒ **分母落空不要回頭改那條腿**，去讀那幾個沒響的為什麼沒響。AGENTS 已就地補上這個形狀（行為臂的登記寫成兩條）。
⇒ 而它**照實報了** —— 沒有把 9/11 寫成通過，也沒有據此說那道守門沒用。

### (R2) 那兩張要一個讀，而它們今天分不開兩種意思
「沒失敗」同時和兩件相容：
1. **它們自己的 pack 已經錄了那個答案**（在有那份資料的機器上轉的）⇒ 那是「可選」正常生效；
2. **它們根本不問**（那張卡沒有走到那個 override）⇒ 那一格對它們**按構造**是惰性的。
⇒ 照「一個 0 寫成潛伏時，問它的觸發條件分不分得開」：**分得開，而且成本是一行**
（那兩張有沒有印那個 ask／它們的 pack 裡有沒有那條紀錄）
⇒ 要那一行，否則 9/11 的 11 自己也還不是一個讀過的分母。
⇒ **而更要緊的是 101 與 11 的差**：那一臂只跑了 11 張，而登記是對 101 張說的
⇒ 兩個數字要各自帶族群（跑了幾張／那一族共幾張），不要把 9/11 讀成「101 張裡大多數」。

### (R3) 活性數的那個論證成立，**而它是一個代理，要寫明它在哪一族上等號成立**
它的論證：`base_bundles_stage` 裡那條 `head FaceBlendShape mouth targets=` 的 print 是**無條件**的、在 3342 行，
而 ask 在 3074 行，**兩者之間沒有任何 early return**（第一個 `?` 在 3092 之後的男體分支）
⇒ **print 數 ＝ ask 數。**
⇒ 收下，而那個等號**只在那條路上沒有 early return 的那一族成立** ——
它自己指出第一個 `?` 在**男體分支** ⇒ **男卡那一族要自己一行**
（照「一個欄位由呼叫者補時，列出那個結構的每一個生產者」同一族：這裡是「列出那條路上每一個會跳過 print 的分支」）
⇒ 101 張裡有男卡（c12 那一型）⇒ 那個數在女卡上是等號、在男卡上是**下界**，兩個要分開報。

### (R4) 排序不變
① 的活性數（兩趟全量，背景）→ (R2) 那一行 → 然後才是 `bo_head_00 override` 那個精確數與「哪一趟印的」。
而驗證行照舊：逐模組 `passed=N`（`N==0` 寫成未涵蓋）、建置的結束碼與 `compiled=`／`action(s)`／`Link`，**全部取自同一趟**。

## 一之四百一十四　②③ 關掉 —— **而那張表「沒有沒讀的格子」是對材質 uniform 說的：全域 uniform 是另一個類別，而 `_ambientshadowG` 就是從那裡來的**

B 線 264-71（`92726f75b`，F 樹本地未推）。兩個 UE 目標 Succeeded、`DefaultGame.ini` hash 沒變、slot 已 release。

### (R1) ② 關掉 —— 而我登記的第三支也死了，死法要寫出來
那一行現在印三個值：
`requested rgb=Linear(128/255)=0.2158605 a=_ShadowDepth=0.7820513; before rgb=0.019,0.027,0.039 a=0.2179487; set rgb=0.2158605×3 a=0.7820513`
⇒ **臂改了 rgb 與 alpha 四個分量**，而**要求的本來就是線性值** ——
所以我登記的第三支（「臂要求 0.502 而我方這條路多做一次 gamma→linear」）**也死了**：
那個等式不是一次多做的轉換，是**我方的程式刻意把 128/255 當成 gamma 值線性化**
⇒ 那一跳的兩端現在都在帳上。
⇒ **界**：先前那次約 2 階的值臂量的是 **rgb＋alpha 一起**（不是只有 alpha）
⇒ 殘餘有上界，而**外插要寫出來**：那一臂量的區間是 rgb `0.019 → 0.2159`（幅 0.197），
而殘餘問的區間是 `0.2159 → 0.502`（幅 0.286，約 1.45 倍）⇒ **同一個數量級，約 2～3 階**
⇒ **按量級關掉**（D1 是 −13～−37 階）。
⇒ **而那道新的讀回守門缺它自己的反面臂**（它自己寫了「沒做」）：
把 `set` 的值毒化（或把 MID 讀回改成一個常數）⇒ 那道守門必須 FAIL、結束碼非 0。
照「一條沒有反面臂的斷言，要分清它是空洞還是被別的斷言蘊含」—— 一行，請補。

### (R2) ③ 關掉 —— **而它自己寫下的那個限定，要用一個上限把它變成數字**
`:636` 後插 `r0.w=0.0`（matcap 遮罩歸零），事先登記「量的是我方這一項自己的量級」✓、
正控（patch 那一行在、改變量遠大於跨啟動底）✓。
拿掉 matcap ⇒ **我方更暗**（這一項是加亮的）：身體框 c01 **−3.35 階**（p95 16、集中、有空間結構）、c03 **−0.38 階**；
同框 D1 是 **−37.5／−21.3**。
⇒ 量級與形狀兩條各自成立，`cb4`／視空間法線／鏡頭滾轉那一格**關掉，矩陣不讀** —— 收下。
⇒ **而它自己的限定成立而且要補完**：那是**我方**這一項在**目前查找位置**上的量級；
`cb4` 錯只是在同一張貼圖的別處查找，而那個變化範圍沒有直接量
⇒ **做法是量那一項的上限，不是去量那個位置**：同一個 patch 把 matcap 的取樣值**推到最大**（白）
⇒ `|最大 − 零|` 就是那一項的**全幅**，而**任何查找位置的誤差都被它夾住**，與 `cb4` 指向哪裡無關。
一發、不必建置。
⇒ 照「一個候選帶著一個未量的放大時，先量它的支撐集」**同一族**：
**一個與放大（或與位置）無關的上界，比去量那個放大便宜而且更強。**

### (R3) 這一則最值錢的是那個免費的數：**D1 約 90% 在低頻**
同框 `raw`／`hp`：c01 **39.70／4.00**、c03 **21.55／3.31**。
⇒ 這是一把**作用在整張候選清單上的形狀篩子**，不只是對 `cb4`：
**任何效果是結構性／高頻的候選，都解釋不了 D1 的主體**。
而 matcap 那一項自己的輪廓（p95 16、集中、有結構）**正是相反的形狀** ——
那是「一個候選的支撐集形狀和症狀的形狀對不上 ⇒ 關掉」的第二個實例。
⇒ 所以剩下的候選要**按「它會不會產生一個近乎均勻的偏移」重排**，而重排是免費的（形狀已經在手上）。

### (R4) 而那張表「沒有沒讀的格子」是**對材質 uniform 說的** ⇒ 補集第三次短了，而短在**全域 uniform**
264-37 那次封閉是「**材質的** 130 個逐值相同」；
**而 `_ambientshadowG` 從頭到尾是另外處理的** —— 它由 `Shader.SetGlobalColor` 設、
**不住在任何材質的屬性表裡** ⇒ 它之所以是一條獨立的候選，正因為那張表**按構造看不見它**。
⇒ **那就是證據**：全域 uniform 是一個**那張表沒有涵蓋的類別**，而它已經產出過一條候選。
⇒ 下一步（排在對稱端點那一臂之前，因為它是**純讀、可枚舉、而且近乎均勻**）：
**從來源的 `Shader.SetGlobal*` 呼叫點列出 KKUTS 程式讀的每一個全域**
（`_LightColor0`、`_WorldSpaceLightPos0`、`unity_SH*`、`_ambientshadowG`、`__OK_ShadowStrength`、以及掃出來的其餘），
逐個給一筆兩側讀數；而**一個全域在材質的 dump 上不是「相同」，是「缺席」**，而缺席與相同在那張表上長得一模一樣。
⇒ AGENTS 已就地把那張欄位種類清單的「uniform」拆成**材質屬性**與**全域**兩欄。
⇒ 而這一族**正合 (R3) 的形狀**：一個全域的受光項（光色、環境、SH、陰影強度）錯了，給出的正是**近乎均勻**的偏移。

### (R5) 輸出轉換那一格：**比它看起來弱 ⇒ 排在 (R4) 之後，先不要建那個替換 shader 的臂**
它點名「兩側注入點不對稱」當第一候選，方法是在參考那側也把身體材質的輸出換成同一條階梯 —— 方向對，**而成本高**（替換 shader 或材質常數）。
而讀下去那一節**比它看起來弱**：**兩側各自比的不是對方，是同一個絕對標準**（純 sRGB 編碼的期望值），
而兩側都落在 ±1 階內 ⇒ **兩段各自是恆等 ⇒ 它們合得起來**
⇒ 殘餘不是「沒有比過」，是一個**具名的代換**：「那一段與哪一個材質寫的像素無關」。
⇒ 而那個代換在我方**已經被量到會不成立**（unlit 板 +3～4 階對身體材質 0 階，兩條路不同）
⇒ 所以它**仍然是一列**，而它要問的是**參考那一側那個代換成不成立**，而不是重做那條階梯。
⇒ 排序：**(R4) 的全域枚舉（純讀）→ (R2) 的上限一發 → 這一格 → 三臂。**
⇒ AGENTS 已就地補上「端點不同時先問兩側各自比的是對方還是一個共同的絕對標準」，並寫明它**不放寬**那條規矩。

## 一之四百一十五　**我那個「約 2～3 階」是一個外插，不是一個界 —— 子線更正，我收下**；而 `_ambientshadowG` 回到開著

B 線（F／B 線 f-yvonne）回我放行那一則，交錯在 264-71 之後。

### (R1) **我的錯：外插當成了界，而且連著兩則寫了兩次**
那個臂量到的區間是 rgb **`0.019 → 0.2159`**；而那個候選問的區間是 **`0.2159 → 0.502`** ——
**落在量過的區間之外**。而我寫的是「幅 0.197 對 0.286、約 1.45 倍 ⇒ 約 2～3 階 ⇒ 按量級關掉」
（一之四百一十二 (R3) 與 一之四百一十四 (R1) 各一次）。
⇒ 子線的更正逐字是「**拿這個區間去給它定界是外推，不是讀數**」—— **成立，我收下。**
⇒ 而它為什麼不只是保守：那條路**按構造非線性**（暗部權重 `1−r2.w` ＋ tonemap）
⇒ **同樣的寬度不給同樣的效果**；而我自己帳上就有那一條
（「一個單調但非線性的輸出路徑在高端或低端會把跳變壓平」）。
⇒ **`_ambientshadowG` 回到開著**，而它仍然是「方向對」的那一類
（來源更亮 ⇒ 我方更暗 ＝ D1 的方向）⇒ **符號上界關不掉它，只有量到的界關得掉。**
⇒ 要的那一臂：**直接寫 raw 0.502**（一發、不必建置）。
那是它提的，而我同意的理由是**成本相同而它答的是那個候選本身**；
而「量那一項的全幅」（把 tint 推到兩端）是同成本的替代，它一次夾住每一個值
—— 兩者擇一，不要兩個都跑。AGENTS 已就地補上這一條。

### (R2) 更正二（它自己降級的）收下，而結論要跟著改寫
Ladder1208 那一趟「LUT 檔存在」是**排除式論證**，不是那一趟自己的讀數；
12-09 的臂 B 只證明**今天**檔案存在 ⇒ 替不了那一趟作證。
⇒ 所以那個基底要寫成「**兩個臂讀回確認 ＋ 一個由排除法推得，而它的前提是一次跨時間的代換**」，
**不要寫成「三個臂都確認」**（照「每一筆測試結果要帶取樣時的 HEAD、未提交清單與時間」同一族）。
⇒ 兩條都進 `Docs/ERROR_LOG.md` —— 對。

### (R3) 更正一（輸出轉換撤回）：**未判是對的，而理由比「沒有比過」窄**
看我 一之四百一十四 (R5)：**兩側各自比的不是對方，是同一個絕對標準**（純 sRGB 編碼），
兩側都在 ±1 階內 ⇒ 兩段各自是恆等、**合得起來** ⇒ 殘餘是一個**具名的代換**
（「那一段與哪一個材質寫的像素無關」），而那個代換**在我方已經被量到會不成立**（unlit 板 +3～4 階對身體材質 0 階）。
⇒ 所以它要問的是**參考那一側那個代換成不成立**，不是重做那條階梯
⇒ 排序不變：**全域枚舉 → 上限／raw 0.502 一發 ＋ 讀回守門的反面臂 → 這一格 → 三臂。**

### (R4) `cb4`：在飛了就讓它飛完 —— 而兩件要補，兩件都用手上的資料
它的讀碼很乾淨：我方 `cb4[9+c] = (vr[c], vu[c], vf[c], 0)`、`cb4[12]=(0,0,0,1)`（**平移列恆為 0**），
`vr/vu` 由 `ViewRight/ViewUp` 經 `(-x,z,y)`、`vf` 由 `ViewForward` 經 `(x,-z,-y)`（＝−forward）
⇒ 與 Unity 列主序 V 的第 0／1／2 行（right／up／−forward）一致；而程式只讀 `cb4[9..11]`。
事先登記（pitch=0 應為 `diag(−1,1,1)`）與那個限定（V 逐值相同只在兩側世界朝向一致時才等於視空間法線相同）都對。
⇒ 補兩件，**都不必新跑**：
1. **那個限定用手上的資料清掉**：相機座標是釘住的（`KKShotCoord12`），而**兩側角色的世界朝向**
   從既有的骨骼 dump 讀得出來（hips 的 forward）⇒ 不要為它排一趟。
2. **「程式只讀 `cb4[9..11]`」的範圍要寫出來**：那是對 **`.inl`** 說的。
   對**原作**那一側由 264-48 的逐指令同一性（681 行 0 不同）涵蓋；
   對**我方**，實際被載入的資產與 `.inl` **差 30 行**（28 行取樣器改名 ＋ `ok_atten` ＋ return）
   ⇒ **那 30 行沒有一行碰 `cb4` 的索引，而那一句要明寫**，不要讓它被讀成「資產與 `.inl` 相同」。
⇒ 而它與我 (R2)（matcap 的上限）**是兩條路通向同一格**：上限回來很小 ⇒ 這一讀變成多餘但更強的條目；
上限回來大 ⇒ 這一讀正是那時要的。兩個都做不算浪費，**而不要因為矩陣逐值相同就把上限那一發取消**
（那個上限夾的是整條 matcap 路，不只 `cb4`）。

### (R5) KK 時間窗：放行，而 config 的比較要三個數
放行（10 分鐘、c01／c03、tag ViewMat1209）。而那個比較**要三欄**：
**備份幾個檔／現在幾個檔／差幾個** —— 這個專案的已知失效模式正是**新增**
（跑原作本體那一趟**新增 4 個**、改寫 11 個 cfg）⇒ 一個按備份清單走的 `0 differ`
**按構造看不見那 4 個**，因為它們不在備份的清單裡。AGENTS 已就地補上第三欄。

## 一之四百一十六　A 線三件做完 —— **而它把那個代理從「降級」救成「涵蓋」，比我要的強一級**；而驗證行的數字寫在最後一刀之前

A 線（`e-cardload`，E 樹）兩筆本地提交 `a4179375e`、`0166566af`。

### (R1) ③ 它把我那條「男卡寫成下界」翻成「全部涵蓋」—— 而做法值得照抄
我要的是「列出那條路上每一個會跳過那個 print 的分支」，而它做的比那個強：
它**先照實說「那兩行之間沒有任何 early return」字面是假的**（那一段有三個早退點），
**再把三個列出來** —— 三個**全部回 `Err`**，而**那一趟 0 failed**
⇒ **一個都沒有發火 ⇒ print 數 ＝ ask 數，而男卡那一族一起涵蓋**
⇒ 活性 **101/101**，那個代理**不必降級**。
⇒ 做法進 AGENTS：**不要宣稱「沒有分支」，列出分支並用那一趟自己的結果證明它們沒發火** ——
「沒有」是一句容易字面為假的話，而「有 N 個而它們這一趟都沒發火」是一筆讀數；
而那個證明常常**已經在那一趟的輸出裡**（這一筆是 `0 failed`）。

### (R2) ①② 收下
- 判准從「下界 18」換成**精確 18/101**。
- 那兩張沒失敗的卡：答案是**「它們答得出那個問題」** ⇒ 落在我 一之四百一十三 (R2) 的 **(a)**
  （它們自己的 pack 已經錄了那個答案）⇒ **「可選」正常生效**，不是「它們不問」
  ⇒ 9/11 的殘餘讀完了，而那道守門的主張站得住。

### (R3) **而它自己抓到的那個錯要落成紀錄，不能只在對話裡說**
`0166566af` 的驗證行寫 **22/6**，**實際是 16/2** —— 它在最後一次編輯**之前**就把那個數寫好了。
⇒ 這是「驗證行要把建置與測試寫在一起並明寫同一趟」的**下一層**：
**「同一趟」不含「在最後一次編輯之後」** ——
一個寫在最後一刀之前的驗證行，描述的是一個**已經不存在的版本**，而它和一個取自同一趟的數字長得一模一樣。
⇒ 做法：**驗證行最後寫**，或提交前重取一次並貼回去；
**而提交之前拿那一刀自己的 diff 把計數對一次**（成本一眼，而那是唯一會響的東西）。
⇒ 而**提交訊息改不掉**（改它要改寫歷史）
⇒ 那個更正要落成一則**指名 `0166566af` 與真正的 16/2** 的紀錄（`Docs/ERROR_LOG.md`），
**不要只在對話裡說** —— 照「同一筆提交裡兩處說法相反時，讀的人照摘要走」。

### (R4) 排序
A 線這一輪三件都結了。下一件照原排程：`bo_head_00 override` 那個精確數與「哪一趟印的」已在 ① 一併回來
⇒ 它的隊列空了，**而驗證行的那則更正是它下一刀的前置**（一行，隨下一筆提交走）。

## 一之四百一十七　`cb4` 按值關掉 —— **而下一件不是對稱端點那一臂：它跳過了我排的第一件（全域枚舉，純讀）**

B 線 264-72（`c1cabec91`，F 樹本地未推）。

### (R1) `cb4` 關掉 —— 收下，而範圍與那一個推論要寫明
- 參考（`camera.worldToCameraMatrix`，c01／c03 × full／head／torso）：旋轉都是 `diag(−1,1,1)`、平移 `(0,−cy,−3)`，**與量前登記一致**。
- 我方（D1 基底、c01 torso、`OK_KKUTS_DEBUG=at`，n=12000）：也是 `diag(−1,1,1)`，量化一階約 0.006、**最大偏離 ≤1°**；四趟 reader log 都有注入行。
- 平移列：我方恆為 0、參考非 0，而程式只讀 `cb4[9..11]` ⇒ 不進被測的項。
- **朝向那個限定它自己清掉了，而且用的是手上的資料**：同一基底跑 `nrm` ⇒ 胸前世界法線約 `(0.27, 0, 0.95)`、身體朝 +z，而參考相機也在 +z
  ⇒ 兩側世界朝向一致 ⇒ V 相同就等於視空間變換相同。**那正是我要的那一步，而它沒有為它排一趟。**
⇒ **範圍**：我方只讀回 **c01 torso 一個取景**。而「它涵蓋另外兩個」是一個**推論**：
它押在「**我方三個取景的 V 建構相同**」上（參考那一側三個取景的旋轉相同是量到的）
⇒ 那一句要標著；而補它**不必 KK 時間窗**（我方三發，隨下一趟 reader 走，免費）。

### (R2) **順序更正：下一件是全域 uniform 的純讀枚舉，不是對稱端點那一臂**
它寫「下一步照你的排序做 ③」，而我 一之四百一十四 (R4)／一之四百一十五 (R3) 排的是：
**① 全域枚舉（純讀）→ ② raw 0.502 一發 ＋ 讀回守門的反面臂 → ③ 輸出轉換那一格 → ④ 三臂。**
⇒ 它跳到了 ③。理由重述一次，因為它是這一輪最重要的那一件：
- **① 是純讀**（來源 decomp 的 `Shader.SetGlobal*` 呼叫點）—— **不必跑遊戲、不占 slot、不要 KK 時間窗**；
- 它**可枚舉**（`_LightColor0`／`_WorldSpaceLightPos0`／`unity_SH*`／`_ambientshadowG`／`__OK_ShadowStrength`／掃出來的其餘）；
- 它**正合 D1 的形狀**（90% 低頻 ⇒ 近乎均勻的偏移，而一個全域的受光項錯了給的正是這個）；
- 而它**有先例**：`_ambientshadowG` 就是從這個類別來的，**而那張 130 個逐值相同的表按構造看不見它。**
⇒ ③ 要改探針在身體材質上注入 ＋ 一個 KK 時間窗，**是這幾件裡最貴的一件，而它的殘餘最小**（見 R3）。

### (R3) 而 ③ 動工之前有一次**純讀**可能整格關掉它 —— 先做那個
那一格的殘餘不是「沒有比過」，是一個**具名的代換**：「那一段與哪一個材質寫的像素無關」。
⇒ 那個代換在參考那一側**可以用一次純讀驗掉**：Unity 的 forward 不透明路徑在片段之後**按相機**而不是按材質
⇒ 會打破它的只有**逐材質的狀態**（blend、colour mask、ZWrite、sRGB write）
⇒ **讀原作身體材質與那塊 unlit 色塊的這幾個狀態並排** ——
**相同 ⇒ 代換成立 ⇒ 那一格用既有的 unlit 讀數關閉，不必注入任何東西。**
⇒ 成本：一次讀（render state 本來就在補集的欄位清單上）。只有它不同才要那條注入的臂。
⇒ 而「一個殘餘是具名的代換時，先問那個代換能不能用一次純讀驗掉」**還沒有被量到** ⇒ **先不進 AGENTS**，數字回來再定。

### (R4) config 的三個數還沒給
它報「config 3315 個檔 0 處不同、plugins 510 個 0 處不同」—— 而**那只排除改寫**。
我要的是**三個數：備份幾個檔／現在幾個檔／差幾個** ——
這個專案的已知失效模式正是**新增**（跑本體那一趟新增 4 個、改寫 11 個），
而一個按備份清單走的 `0 differ` **按構造看不見那幾個新增的**。一行，請補（已進 AGENTS）。

### (R5) 而 ③ 真的動工時，有一條硬約束要先寫下來
在參考那一側注入階梯＝**改原作的材質／shader** ⇒ 一律**只在執行期**做（`Material.SetX`／替換 shader），
**不可以寫進那座安裝的任何檔案**；而那一趟仍然要 (R4) 的三個數當事後證明。

## 一之四百一十八　**matcap 回到候選（全幅 ≈ D1 量級、形狀也對）；`_ambientshadowG` 按量到的界關掉；而我那條「表看不見全域」被就地證偽**

B 線 264-73（`1004eb40c`，F 樹本地未推）。四項全做完，而其中一項證偽了我前一輪才寫進 AGENTS 的那條規矩的**例子**。

### (R1) **我那條規矩的例子是假的 —— 就地改掉（已改）**
我寫：「`_ambientshadowG` 不住在任何材質的屬性表裡 ⇒ **那張表按構造看不見它**」。
**而那支探針在 `HasProperty` 為假時改用全域 getter 讀** ⇒ 264-37 的 `D1Uniforms1208`
對那 23 個全域**每一個都有一行**，而**那 7 個 DIFF 全部是全域行**。
⇒ 「按構造看不見」**假**；而真正的形狀**更尖**：
**那張表的「130 個逐值相同」是材質那一路量的，「7 個不同」是全域那一路量的，
而「封閉」兩個字是對整張表說的。**
⇒ 而這個專案**早就有那一欄**（`src=`）⇒ **它咬過兩次，而且方向相反**：
第一次 `src=material` 被讀成「材質上存了值」（它的意思是「宣告了」），
**這一次它的存在被整個忘掉，於是我宣告那張表對全域是瞎的。**
⇒ 照「一條規矩的例子錯了，傳得比一支錯的程式更遠 ⇒ 就地改掉」，AGENTS 那一段已換掉；
規矩本身（拆兩欄）留著，**而理由從「看不見」換成「兩欄由不同的讀路得到，因此不可比」**。
⇒ 順帶一個新的同族成員（B 線量到）：**`_FaceShadowG`／`_FaceNormalG` 只有 `PropertyToID`
（`ItemShader.cs:93-94`）、整個 decomp 裡沒有設定點** ⇒
**一個被 `PropertyToID` 取過 id 的名字，和一個真的被設過的名字長得一模一樣**，而只有後者是成分。

### (R2) 全域那一欄走完 —— **只剩一個洞，而它補上了**
程式讀 141 個 uniform ＋ 26 張貼圖，去掉 `_ST` 後 23 個不在屬性表裡。逐個狀態：
光、兩個描邊、`_Face*G`、OcclusionMask、ProbeVolume 兩側相同；SH 由 `_GI_Intensity=0` 按構造關掉（帶正控）；
`MatrixV` 由 264-72 關掉；`ObjectToWorld` 沒有直接讀。
⇒ **唯一的洞是 `_WorldSpaceCameraPos`，264-37 時我方一直沒讀過** ——
這一趟補上：`cb1[4]−v3` 在胸前 `(±0.06, ±0.06, 2.89) m`，參考相機 `(0, cy, 3)`、胸前約 2.9 m
⇒ 在解析度內（一階約 0.1 m）對上。**全域這一欄關閉。**

### (R3) `_ambientshadowG` **按量到的界關掉 —— 我那條外插換成了讀數**
新臂 `OK_ARM_AMBSHADOW=studio_raw`（量前已登記）：set=landed、差 3e-7。
身體框 B−A：**c01 +0.011、c03 +0.175 階**（方向變亮，與讀碼一致 —— `:286` 仍是 no-op，
`:257-262` 的因子 0.829→0.891、只作用在暗部）；同一把尺的 D1 **−45.84→−45.83、−26.74→−26.56**。
⇒ **那一格關閉。** 而我那個外插（「約 2～3 階」）實測是 **0.011／0.175** ——
**不只方法錯，數字也錯了約一個數量級，而且是往大的那一邊**
⇒ 這一筆是那條規矩（非線性 ⇒ 同樣的寬度不給同樣的效果）的量化證據。
讀回守門的反面臂（`OK_ARM_AMBSHADOW_POISON=1`）⇒ `max diff 0.01 FAIL`、結束碼 1 ⇒ **有牙。**

### (R4) **matcap 回到候選 —— 全幅 ≈ D1 量級，而形狀也對**
把 `_MatCap_Sampler` 的取樣推到白（對照是遮罩為 0 那一趟）：
身體框 **c01 +30.76**（p95 31.58，48600 個像素**全部**超過 2 階）、**c03 +29.69**；整帧 torso +28.8／+26.2。
而同框 D1 是 **−45.8／−26.7**。
⇒ **264-71 的 3.35 階量的只是我方這一項在當前查找位置上的大小，不是這條路的上界**
—— 正是我要那一發的理由，而它成立了：**量級論證不成立，那一格重開。**
⇒ **而形狀也過**：框內 p95 ≈ 平均 ⇒ 這一項若偏，給出的是**近乎均勻的偏移**，
正對上「D1 約 90% 在低頻」那把形狀篩子。
⇒ 已關的輸入：`cb4`、`_MatCap_Sampler` 位元、材質值。
**沒量的只剩「兩側取樣到的 matcap 顏色本身」**，而查找 UV 走 `:601-607`（含法線圖與切線框架）。

### (R5) **排序：先算，再拍 —— 那個界算得出來，而它不必 KK 時間窗**
- **①（免費、算術）那條路剩下的唯一自由度是查找 UV，而它是視空間法線的函數**
  ⇒ 把 `d(UV)/d(normal)` 乘上**已經量到的**法線一致度（`_NormalMap` 取樣值差 ≤0.0020、
  幾何法線 ≤6.3e-4、切線 3e-8、手性已量、`cb4` 逐值相同）⇒ **一個 UV 誤差的界**；
  再乘上**那張貼圖自己在身體正面那塊 UV 區域的梯度**（位元兩側相同 ⇒ **單側就算得出來**）
  ⇒ **一個顏色誤差的界，而它完全不需要參考那一側。**
  登記兩支：**界 ≪ D1 ⇒ 這條路在量到的一致度下按量級關閉**；**界 ≳ D1 ⇒ 它開著，才要 ②**。
- **②（我方一趟 reader，免費）`mcap` 與 `matuv` dump** —— 它同時是 ① 裡「貼圖梯度」那一半的輸入，隨 ① 走。
- **③（要 KK 時間窗）參考側的對稱讀法** —— 只有 ① 說它開著才做。
- **而符號要先登記**：推白讓我方**變亮** ⇒ matcap 要解釋 D1（我方**更暗**）
  只有在**我方取樣到的 matcap 比參考暗**時成立
  ⇒ **讀回來我方更亮 ⇒ 這條路方向錯、當場關閉。** 那一句在 ③ 之前寫下來，它讓 ③ 的兩支不對稱。

### (R6) 它自己撤回的那一句，收下
264-72 裡「與 `.inl` 差 30 行」當作撤回輸出轉換的理由 —— **收回**：那 30 行（28 行取樣器改名、
`ok_atten`、`return`）早已逐行關掉，而且沒有一行帶 `cb4` 的索引。那一格的殘餘仍然是那個**具名的代換**。

### (R7) config 三個數：**備份 3315／現在 3315／只在一邊 0／內容不同 0** ⇒ 新增那一欄也排除了。

### (R8) 編號：**`一之N` 是我的帳本的，`264-N` 是 B 線自己的**
它這一則寫「一之四百一十六（F／B 線）」，而 `一之四百一十六` 已經是 A 線那一則。
⇒ 照「一套編號要指名一個檔案當本體」：**子線回報一律用自己的 `264-N`**，`一之N` 由我發。

## 一之四百一十九　輸出轉換那一格**用一次純讀關掉，一個注入都沒做** —— 而 ForwardAdd 的符號正對上 D1，它的關閉押在「那一趟只有一盞燈」

B 線 264-74（`49755df1c`，F 樹本地未推）。它與我的 一之四百一十七／四百一十八 交錯發出，而四百一十八已經裁過全域枚舉、raw 0.502、反面臂與 config 三個數，這一則只處理新的。

### (R1) ③ 關掉 —— **而這是我上一輪刻意扣住的那條規矩的實例，現在可以進 AGENTS 了**
我 一之四百一十七 (R3) 排的是「③ 動工之前有一次純讀可能整格關掉它」，並明寫
「**那一條還沒有被量到 ⇒ 先不進 AGENTS，數字回來再定**」。數字回來了：
原作 KKUTS 各 pass 的 `m_State` 直接從安裝的 `[nHaruka] KKUTS v2.3.zipmod` 的 `kkuts.unity3d` 讀出 ——
FORWARDBASE `Blend One Zero`／ColorMask 15／ZWrite On／ZTest LEqual；
unlit 色塊 `One Zero`、ZWrite 1 是探針顯式設的（`KKCardShot.cs:959-961`）、ZTest Always 只決定畫不畫；
而 **sRGB write 是按 RT 的**，色塊與身體在**同一台相機、同一個 RT、同一次 `Render()`** 裡畫
⇒ **代換在參考側成立 ⇒ 那一格用既有的 unlit 階梯讀數關閉（兩側各自對純 sRGB 編碼在 ±1 階內），
而那條要改探針 ＋ 一個 KK 時間窗的注入臂一個都沒做。**
⇒ 成本比：**一次 zipmod 的純讀** 對 **改探針＋建置＋一個 KK 時間窗** ⇒ 約一個數量級。已進 AGENTS。

### (R2) **而它標出的那條「讀碼」的腿，可以用已經在手上的圖免費升級**
它照實標了一條不是讀數的腿：**探針沒設 unlit 色塊的 ColorMask**，而那支內建 shader 的
`m_ParsedForm` 在這座安裝上讀不出來（`unity_builtin_extra`／`unity default resources` 沒有 typetree）
⇒ 「按 Unity 內建源碼是 RGBA」是**讀碼**。那個分寸對。
⇒ **而它是免費可升級的**：ColorMask 若不是 RGBA，被遮掉的通道會留在**清除色**上
⇒ 那把 8 級階梯**逐通道對不上**（清除色是 128，而階梯有 8 級，最多一級會落在它附近）
⇒ **拿已經在手上的那幾張參考圖逐通道重讀一次就答掉它** ——
照「列出每一個缺口並用那一趟自己的結果證明它們沒發火」。一行，不必跑任何東西。

### (R3) ForwardAdd：**它的符號正對上 D1 ⇒ 它的關閉那條腿要查到底**
它順手讀到 FORWARD_DELTA 是 **`Blend One One`**（加性），而我方只實作 ForwardBase
⇒ **若參考場景有第二盞逐像素燈，參考會多一層近乎均勻的加亮 ⇒ 我方看起來更暗**
⇒ **那正是 D1 的方向，而且正是 D1 的形狀**（約 90% 低頻）。
它的關閉依據是「`lights.tsv` 兩趟都只有一盞啟用中的燈（Directional Chara，cullingMask 1024），
而 `sceneInfo.mapLight` 有設定但場景裡沒有對應的燈物件」—— 那是讀數，成立。
⇒ **而那兩趟是 `KKAmbG1209` 與 `ViewMat1209`，是 12-09 的診斷趟** ——
**而 D1 的參考像素來自哪一趟？** 照「一個成分的『已匹配』要在每一趟自己讀回來，不可以從上一趟繼承」，
以及「每一筆讀數要帶哪一側、哪一階段、哪一趟」：
⇒ 要問一句：**產生 D1 參考像素那一趟，它自己的 `lights.tsv` 是什麼**
—— 那一趟有自己的 dump ⇒ 一次純讀就答掉；沒有 ⇒ 這條腿是**繼承**的，要標著
（而重取它要一個 KK 時間窗，所以先確認有沒有，再談要不要）。
⇒ 在那之前，這一格寫「**關閉，而依據那一趟與參考像素是不是同一趟未核**」。
⇒ 而這條（「一個關於參考側的關閉，要在產生參考像素那一趟裡讀」）**先不進 AGENTS**：
核出來是同一趟就沒有這條規矩可寫。

### (R4) 排序不變（我 一之四百一十八 已發，與這一則交錯）
主線剩下的只有 **matcap**，而下一件是**算術**不是對稱讀法：
UV 誤差的界（已量到的法線／切線／手性／`cb4` 一致度）× 貼圖自己在身體正面那塊 UV 區域的梯度
（位元兩側相同 ⇒ 單側算得出來）⇒ **一個不需要參考那一側的界，不必 KK 時間窗**；
而符號先登記：推白讓我方變亮 ⇒ matcap 要解釋 D1 只有在**我方取樣到的比參考暗**時成立。
⇒ 再加 (R2) 的逐通道重讀與 (R3) 的那一問，三件都是純讀／純算。

## 一之四百二十　我方的全域枚舉回來了 —— **而它那句「待 B 線」已經被兩輪前的一筆讀數答掉了；而三個分母加不起來**

A 線 `2cedaf5c6`（E 樹本地未推，139/0，純讀、沒建置、沒占 slot、沒跑遊戲），落在
`Docs/A_KK_CARD_COMPAT_READINGS_20261208.md`。

### (R1) 三個分母收下 —— **而它們加不起來，要補一行對帳**
報的是：**我方落值 12／KKUTS 宣告 20／它宣告而我方沒送 4**（`unity_SHB*`、`SHC`，取預設 0）。
⇒ **12 ＋ 4 ＝ 16 ≠ 20** ⇒ 剩下的 4 個是什麼（引擎內建、UE 自己填的、還是我方走別的名字送）沒有一欄。
照「任何分組的表要帶一行『分組和 ＝ 獨立量到的總數』，而那個總數要用另一種方法取得」
⇒ 補一行**三類相加等於 20** 的對帳；一個加不起來的分母，和一個完整的分母在那一行上長得一模一樣。

### (R2) **而它那句「對面那四個的值要等 B 線」不必等 —— 兩輪前就答掉了**
它寫「方向未登記：對面那四個的值要等 B 線」，那個分寸對（不拿單側的缺口推方向）。
**而那一問已經有答案**：
- 我方的 `_GI_Intensity` 是 **`KKUTSBindings.inl` 宣告的預設 0**（`{"_GI_Intensity",3,false,(0,0,1,0)}`，
  版面 R=預設／G=最小／B=最大 ⇒ `Range(0,1)`、預設 0），而那正是**原作 shader 自己宣告的預設**
  ⇒ 一之（2026-12-04）那一筆的「第三支：和原作一樣」。
- 而**那個閘是量到的**（同日）：毒化 `SHAr.w`／`SHBr.z` 畫面逐位元不變；把 `_GI_Intensity` 設 1
  ⇒ 兩個毒化都把身體染紅 ⇒ **SH 那條路是通的，被乘成 0。**
- 而 B 線 264-73 的全域逐項狀態也寫「SH：`_GI_Intensity=0`，帶正控，**按構造不是成分**」。
⇒ **那 4 列（`unity_SHB*`、`SHC` 取預設 0）在兩側都被同一個閘乘成 0 ⇒ 不是成分，關掉。**
⇒ 這是「兩條線各自握著一個結論的一半、兩邊都不知道，接起來是協調者的工作」的又一次：
**A 線排了一個等待，而它等的那筆讀數在 B 線兩輪前的輸出裡。**
⇒ 唯一還要一次查的（免費）：**參考那側的 `_GI_Intensity` 在 264-37 的「相同」那一組裡嗎**
—— 在 ⇒ 兩側量到相同，這一格是讀數；不在 ⇒ 它是「兩側各自的宣告預設」，是讀碼加推，要標著。

### (R3) 排序
A 線：**只有 (R1) 那一行對帳，不開新戰線**（主線在 B 線的 matcap 算術上）。
而 (R2) 的那次查由我或 B 線做，不要為它排一趟。

## 一之四百二十一　對帳那一行補上了 —— **而補它的時候那一欄的意思翻了過來：不是「沒送」，是「明寫送 0」**

A 線 `209a795ca`（E 樹本地未推，37/0，純讀、沒建置、沒占 slot）。

### (R1) 對帳 ✓ —— **而它的價值不在那個等式，在它換掉了分類的鍵**
`12 + 3 + 1 + 4 = 20` ✓，而 **20 是另一種方法數出來的**（照「分組和 ＝ 獨立量到的總數」）。
而四類互斥，**分類的鍵是「那個值由哪一行程式決定」，不是那個名字**：
(a) 我方落值 **12**（`:405` 寫出、值由 `:381-403` 給）／(b) 跳過、由材質圖從 UE 的 view 自取 **3**／
(c) **1**／(d) **4**。
⇒ **而 (d) 那一欄的意思跟著翻過來**：第一版報「它宣告而我方**沒送** 4」，
補對帳之後是**「我方在 `:405` 無條件寫出 0」** ——
屬性預設表對它們 **0 筆**、同一張表對別的 **160 筆**（活性）
⇒ **那個 0 是我方寫的，不是 UE 的預設。**
⇒ 這是「無紀錄不是中性的，它繼承呼叫點的預設」的**鏡像**：那裡是缺席被讀成中性，
**這裡是一個明寫的 0 被報成缺席** —— 而兩者的失效模式不同（缺口要補；明寫的 0 是一個選擇，要問它對不對），
**而它們在「我方沒落值」那一欄上長得一模一樣。** 已進 AGENTS。
⇒ 而「加不起來的時候要先懷疑那一欄的意思，不是算術」這一句是這一筆的紅利：
那個 `16 ≠ 20` 本來只是一個漏掉的分類，而補它直接改掉了一列的身分。

### (R2) 「待 B 線」撤回，收下
它自己撤回了 —— `_GI_Intensity=0` 的閘在兩側把那 4 列乘成 0 ⇒ 關掉，與我 一之四百二十 (R2) 同。
⇒ **而那一格剩下的唯一一問仍然開著（免費）**：參考那側的 `_GI_Intensity`
在 264-37 的「相同」那一組裡嗎 —— 在 ⇒ 兩側量到相同；不在 ⇒ 它是兩側各自的宣告預設，讀碼加推，要標著。
由我或 B 線順手查，不為它排一趟。

### (R3) 排序
A 線**待命**（它自己這樣寫，對）。主線在 B 線的 matcap 算術上：
UV 誤差的界 × 貼圖自己在身體正面那塊 UV 區域的梯度（位元兩側相同 ⇒ 單側算得出來），
＋ 符號先登記（我方取樣更亮 ⇒ 方向錯、當場關閉）。

## 一之四百二十二　matcap 按量級關掉（界 0.84／0.09 對 D1 −45.8／−26.7）—— **而補集沒有關掉：一之三百八十一 那一格從來沒有被執行，而它四樣全中**

B 線 264-75（`e7a226a7b`，F 樹本地未推）。

### (R1) matcap 關掉 —— 收下，而三件要標著
- (a) UV 誤差的界：讀碼 `r3 = n + 2·(m−n)`（`_Is_NormalMapForMatCap=2`）、UV ≈ `0.5+0.5·視空間法線 xy`、tweak 0、lod 0；
  用已量到的一致度（兩張法線圖取樣值差 ≤0.0020、幾何法線 ≤6.3e-4、`cb4` 相同）最壞 `|δn_xy| ≤ 0.018` ⇒ **`|δUV| ≤ 0.009`**。
- (b) 顏色誤差的界 `255·sRGB'(L)·slope·max|∇M|·δUV`：**c01 平均 0.84**（p95 3.5、最大 148 單點）、**c03 平均 0.09**（p95 0.24）
  ⇒ 對同框 D1 **−45.8／−26.7** ⇒ **54 倍／290 倍的餘裕**。
- **而它用解方程式的方式把朝向與色彩空間釘住**（四種組合裡只有「v→1−v、sRGB 解碼」對上讀回的取樣值，
  誤差 0.0061／0.0004，次好的 0.10／0.04）—— 那是「用一個已知的方程式把它解出來」的又一次，免費而且決定性。
⇒ **要標著的三件**：
  **①`max|∇M|` 取在 δUV 球上還是取樣點上沒寫** —— 取在點上 ⇒ 一階近似在貼圖的硬邊處可能低估
  （那個「最大 148 單點」就是硬邊的簽名）；
  **②而那條腿不承重**：形狀那一腿獨立 —— 尾巴是落在陡邊上的少數像素（局部、高頻），
  **而 D1 約 90% 在低頻** ⇒ 即使量級那一腿在硬邊處低估，它按構造產生不了一個低頻的均勻偏移
  ⇒ 照「一條鏈的結論只能講最弱的那一節講得出來的事」，**兩腿一起關掉它，而量級那一腿自己帶一個一階的保留**；
  **③範圍**：只量了 torso 一個取景；而那個界隨 `_Is_NormalMapForMatCap` 線性放大
  ⇒ 它對 ≤2 的卡成立（帳上見過的最大是 2）。c03 的模型正控**不判**（那一項太小、與跨啟動噪聲同級），它照實寫了。
⇒ `cb4` 的 full／head 也補回了 `diag(−1,1,1)` ⇒ 264-72 那句「推論」**升成讀數**。

### (R2) **而「補集的每一格都關掉了」不成立 —— 那是它那張表，而我帳本上有一格從來沒有被執行**
它提議「回頭重審每一個已關的格」。那個直覺對，**而它的前提是假的**：
我去自己的帳本搜一次（關鍵字「轉置」）就命中 **一之三百八十一** —— 而那一格**四樣全中**：
- **機制是從 blob 讀出來的，不是配的**：原作 pass 2 blob 4 的 VS 寫兩組世界向量 ——
  `o9～o12` 正確、**`o3～o6` 轉置**、**`o3` 不帶平移**；而 PS 的受光段（`KKUTSProgram.inl:165-323`）**讀轉置那一組**
  （暖色係數／高光／rim／取自 `v3` 的視線）；**而我方 wrapper 兩組都送正確值 ⇒ 我方不忠實。**
- **量級登記過**：暖色係數每通道最多 **±15%**，而 D1 ≈ **−13%** ⇒ 對得上。
- **方向登記過**：D1 是我方更暗 ⇒ 原作（吃轉置那一組）更亮 ⇒ **餵轉置那一組，我方要變亮。**
- **範圍讀過**：22 個 shader／60 個 pass 裡**只有 KKUTS 族 6 個 pass** 這樣寫，`Shader Forge/main_skin` **0**。
⇒ **而那個範圍正好等於症狀住的地方**，而那是**已經在手上的**一筆讀數：
兩側都是 KKUTS 的 9 張是 **−10～−38**，而兩側都是 `main_skin` 的那張只有 **−1.5～−4.6**
⇒ **沒有任何別的候選有這個結構對應。**
⇒ 而它的登記逐字寫著「**先算，再拍**：拿量到的矩陣與已知的光方向，把那一段的輸出兩種填法各算一次
—— 符號與量級對不上 ⇒ 這個候選當場死，而不必占任何一趟畫面」**而那個算術四十則之後還沒有人跑。**
⇒ **這一格是我的帳目失誤**：我接受了「每一格都關掉」而沒有翻自己的帳本。已進 AGENTS。

### (R3) 排序
1. **一之三百八十一 的那個算術（零成本、不占 slot、不跑遊戲）** —— 兩種填法各算一次，報**符號**與**量級**；
   對不上 ⇒ 當場死；對得上 ⇒ 才排那條臂（填轉置那一組），而它的畫面預期**已經登記**（我方要變亮）。
2. **（免費、算術）把每一個「按量級 ≪ D1 關掉」的格子的界帶符號加起來一次** ——
   一個逐格成立的關閉**可以整體不成立**；總和 ≪ D1 ⇒ 那一支關掉；接近 D1 ⇒ 結論整個換掉。
   （這一條**先不進 AGENTS**，等那個和。）
3. **（免費、純讀）審那把尺本身** —— 它不在補集的三類裡（輸入／消費者／輸出後處理），
   而**比較的器械**是第四類：參考那一側用的是哪一個檔（`.png` 對 `.graded.png`）、哪一趟拍的、
   釘住的對位位移、那個框在兩側是不是同一批像素。
   （帳上那個未答的分母「**有多少筆讀數的參考側檔名沒有被記下來**」就在這裡。）
4. 只有 1～3 都空了，才做它提議的逐格重審 —— **而那時要按標籤排序**
   （我方對我方／讀碼／端點不同／代理／繼承的已匹配／參考側從來沒讀），不要按表的順序走。

## 一之四百二十三　ColorMask 與 `_GI_Intensity` 升成讀數；**而 ForwardAdd 的依據是往回繼承的 —— 而那一格不必重拍，它屬於那座安裝**

B 線 264-76（`ad44cc8cb`，F 樹本地未推，全部純讀、沒跑遊戲）。三件，而第三件要我裁。

### (R1) ColorMask 升成讀數 —— 而它用的是手上已經有的那幾張圖
`KKLadder1208` 的 c01 full／head／torso 三張未調色圖，八級階梯**每一級 R、G、B 三通道都相同**，
對純 sRGB 期望在 **±0.6** 內；第 0／8 級三通道都是 **0**，**而清除色是 128**
⇒ 任何一個通道被遮掉都會停在 128 ⇒ **RGB 三個通道都有寫。** 264-74 那一格的殘餘消掉。
⇒ 這是「一條讀碼的腿常常可以用那一趟自己的輸出免費升級」**付清的一次**，而且那個判別式
（清除色 128 ≠ 0）本來就在資料裡 —— **它是一個已經躺在那幾張圖裡的逐通道負控。**
⇒ 範圍要寫明：這一筆是 **RGB**，**alpha 沒讀**（PNG 這條路看不見它）；
而 alpha 在這個比較上按構造不承重（`Blend One Zero`，下游沒有任何東西讀那個 RT 的 alpha）
⇒ 不要把它記成「ColorMask 是 RGBA，量到的」。

### (R2) `_GI_Intensity` 兩側量到相同 ⇒ SH 那一格的依據是讀數
c01／c03／c12 的 KKUTS 身體（264-37 的 tsv 第 128／272／560 行）：**參考側材質 getter 讀到 0、我方卡片 key 也是 0**
⇒ 加上 12-04 的毒化正控（設成 1 身體就染紅）⇒ **那個閘是兩側量到相同，不是兩側各自的宣告預設。**
⇒ 一之四百二十 (R2) 那個保留（「不在『相同』那一組 ⇒ 它是讀碼加推，要標著」）**結掉**。

### (R3) **ForwardAdd：依據是往回繼承的 —— 而它不必重拍**
它照實報了：**產生 D1 參考像素的那一趟（`KKShotCoord12`，12-04）沒有 `lights.tsv`、`shots.tsv` 也沒有 light 行**
—— 當時探針還沒寫那兩樣 ⇒ 「只有一盞燈」對那一趟是**繼承**的，而那個讀數比它要背書的像素**晚**。
旁證（它明寫不是讀數）：同一座安裝、三趟 output_log 的插件逐項相同（各 169、0 差）、同一支探針、同一個啟動路徑；
而它還寫出值得查的理由：安裝裡有三個燈相關外掛（Light Manager、Unlimited Map Lights、
Studio Chara Light Linked To Camera），**它們在 12-09 兩趟都沒有多出燈，那是讀數；12-04 那一趟沒有讀數。**
⇒ **那個分寸對，而它問「要不要排一個 KK 時間窗重拍那一趟並同時 dump 燈」—— 兩個器械都不對：**
- **重拍只會給出「新的那一趟」的燈，而那又不是產生 D1 像素的那一趟** ⇒ 回填按構造做不到；
  對的器械是**重取整組參考，讓像素自己帶 dump**，而那屬於「審那把尺」那一格（③），不屬於這一格。
- **而在付那個成本之前先問那個量屬於那一趟還是屬於那座安裝** —— 我自己讀了探針（`Tools/GamePoseProbe/KKCardShot.cs`）：
  它**不建燈**（`:675` `Resources.FindObjectsOfTypeAll<Light>()`、`:668` `sceneInfo.charaLight`，只讀）、
  **也不載場景**（`:229-248` 只等 Studio 出現再 `AddObjectFemale.Add(card)`）
  ⇒ **燈是 CharaStudio 開新場的預設 ＋ 那幾個燈外掛** ⇒ 兩者都量到是常數（插件 169/169、外掛不多燈）
  ⇒ 那個關閉從「繼承」升成**「按構造，模一個具名的洞」**。
⇒ **剩下的洞是一次純讀，派給 B 線**（它手上有 KK 的 decomp）：
  **CharaStudio 開新場時 `sceneInfo.charaLight`／`mapLight` 的初值從哪裡來、有沒有從磁碟載**
  —— 沒有 ⇒ 那是程式寫死的預設 ⇒ **這一格按構造關閉、不必窗口**；
  有 ⇒ 那個檔的 mtime 對 12-04 就是判別式（舊 ⇒ 同一份設定；新 ⇒ 那一格重開，而它仍然只要一次讀）。
⇒ 規矩已進 AGENTS（三條，含「一個看起來需要重拍的格子，常常只需要先問那個量屬於那一趟還是屬於那座安裝」）。

### (R4) 排序不變
1. **一之三百八十一 的那個算術**（零成本）；2. 帶符號的界加總；3. 審那把尺（重取參考要帶自己的 dump 與檔名）；
4. 才按標籤逐格重審。(R3) 的那一次純讀跟著 1 走，不佔一趟。

## 一之四百二十四　**我上一則的 (R2) 是錯的 —— 一之三百八十一 在 F 樹執行過而且關著；而真正的發現是那把尺：同一張卡兩把尺差 8.3 階，參考檔的選擇再動 4～7 階**

B 線 264-77（`d7658cb3f`，F 樹本地未推，只做讀與算、沒跑遊戲）。

### (R1) **我的錯：那一格不是「從來沒有人跑過」，而我那次搜是按構造找不到它**
它在 F 樹帳本 **264-48**（F 的 `Docs/ERROR_LOG.md` 第 **19918** 行，標題裡就列著 一之三百八十一）
以一條臂執行過，**而那一趟在我那則「先算，再拍」到達之前就已開跑**（第 19968 行寫明）。
⇒ 我自己量了機制：**E 樹的 `Docs/ERROR_LOG.md` 只有 18755 行**，它引的那一行在 19918
⇒ **那一行按構造不可能在這棵樹上**；而 `一之三百八十一`／`KKRMat1208`／`partsplit2`／`Close1208`
在 E 樹**各 0 筆**，`轉置` 只命中一條 2026-10 的無關紀錄
⇒ **F 至少有 1200 行這棵樹從來沒見過。**
⇒ 而這正是我**上一則剛寫下的那條規矩的反面**：那一條說「協調者要搜自己的帳本再接受『都關掉了』」，
**而我只寫了對我有利的那個方向** —— 我搜了自己的帳本、找到它開著，**而那正是讓我有信心的東西**。
一個搜過自己帳本的「開著」，和一個真的開著的格子長得一模一樣。已進 AGENTS（三條，含
「派一個『從來沒有人跑過』的指控之前，先問那條線『這一格你那邊有結果嗎』」、
「共用檔案的行數差本身是一個可量的分母」）。

### (R2) 那一格關著 —— 而關它的是**按值為 0**，不是「估出來很小」
- **法線框架**（暖色係數、高光、rim 用的 N）：原作矩陣讀回（`KKRMat1208`，c01／c03／c12），
  renderer 與 rootBone 的 3×3 去縮放後 **asym = 0**；反面對照 `cf_j_tang_01` 報 **0.676** ⇒ 尺有牙。
  旋轉對稱 ⇒ `O2W^T = O2W`，而 o4～o6 又都經過 normalize ⇒ **與正確的那一組逐個相同**
  ⇒ 「暖色係數 ±15%」**按值為 0。**
- **o3**（`v3`，不帶平移）是唯一不同的輸入，只有 `:176` 視線一個讀點；臂把它換成「世界減 (0,1.1435,0)」
  ⇒ 身體 c01 −0.01／−0.03／−0.03、c03 0.00（底內），**而臉動了 −0.1～−0.3 ⇒ 補丁到得了這個材質**
  （那是「毒化量出沒變時先證明開關在被跑的路徑上」的正控，它做了）。
- **未判（它寫的）**：GPU 拿的是 renderer 矩陣還是 rootBone 矩陣 —— 兩者都是「世界減約 1 m」，
  若是單位矩陣則兩組完全相同。
⇒ **而我補一條它沒寫的殘餘**：那個關閉**鍵在這三張卡的 asym = 0** 上。
一個旋轉矩陣對稱 ⇒ 它是單位或某個 180° 旋轉 ⇒ **一張把身體 root 轉過的卡會讓它重開**；
那樣的卡不在這 12 張裡，**而分母沒量** ⇒ 立一列（有界、今天不可達）。
⇒ 而**那個範圍對應沒有跟著死**：KKUTS 族獨有 ⇒ 症狀住在我們的 KKUTS 那條路上，那一筆早就釘住了；
轉置的 VS 只是那條路**裡面**的一個候選，它死了不移動那個範圍。

### (R3) 帶符號的界加總 ⇒ 那一支關掉
`_ambientshadowG` raw +0.011／+0.175；`v3` −0.03／0（反向）；matcap 界 ≤0.84／0.09；
輸出轉換階梯 ≤1.7／1.7；SHB／SHC ≤0.01 ⇒ **合計 c01 ≈ +2.6、c03 ≈ +2.0**，比 D1 小一個數量級以上。
分母寫明：只算帳上有階數的格；按值或按構造為 0 的逐項列出；**唯一沒有階數所以沒加的是 bake hop**
（支撐集只在胸前 8.2% 面積 ⇒ 形狀上解釋不了整片低頻）。
⇒ **而這個結論對下一節那把尺是穩健的**：不管 D1 取 −45.8 還是 −37.5，+2.6 都小一個數量級。

### (R4) **真正的發現：帳上的 D1 不是一個數，而兩把尺都叫 D1**
兩把都對同一份**未調色**參考（`KKShotCoord12/*.shot-<view>.png`，12-04）：
- **尺 A**（264-48 的 partsplit2／Close1208）：按剪影對位、只取 HideParts 認作身體的像素 ⇒ c01 **−37.51**、c03 **−21.31**。
- **尺 B**（264-73～75）：固定框、不對位、框內全部像素 ⇒ **−45.84／−26.74**。
- **同一個框改對調色過的參考：−42.22／−19.61** ⇒ **參考檔的選擇自己就動 4～7 階。**
- 它自己寫明：那些「≪ D1」的關閉在**兩把尺下都成立**；**而尺 B 的框裡含不含非身體像素沒量**；
  而「有多少筆讀數的參考側檔名沒記下」只核了 264-48／Close1208／264-73～75（都是 ungraded），分母沒做完。
⇒ **同一張卡、同一份參考，兩把尺差 8.3／5.4 階，而兩者在帳上都叫 D1** ⇒ 已進 AGENTS
（「一格同時有幾把尺時那一列要按尺拆開」的下一層：**兩把尺都被那一列的名字吸收了**）。

### (R5) 它問「分母要不要整本做完」—— 不要，而先做那個分解
1. **分解尺 A 與尺 B 那 8.3／5.4 階**（免費，從手上的圖算）：尺 B 的框 ×（尺 A 的遮罩／無遮罩）
   ×（釘住的對位／不對位）四個組合 ⇒ 說出那個差裡多少是**對位**、多少是**框裡的非身體像素**；
   **正控：「對位＋遮罩」那一格必須重現尺 A 的 −37.51**（重現不了 ⇒ 壞的是比較的器械本身，那是更大的發現）。
   **這一步同時答掉它那句「框裡含不含非身體像素沒量」，而它是排序 3（審那把尺）的正確形式。**
2. **然後那個檔名分母，而要收窄**：不是逐則翻帳，是**那個選擇會改變結論的那幾則** ——
   (a) 符號相反的那幾列（c09 臉 +31～35、c12 頭髮 +19～25：調色讓參考在低端變暗
   ⇒ 對調色比會讓我方看起來更亮，**正是那兩筆的方向**，而那一步早就登記成純讀；
   4～7 階生不出 +31，所以它是**部分**解釋，不是全部）、(b) 每一個「≪ D1」的關閉（它說兩把尺都成立，風險低）、
   (c) 那一列的頭條數字。照「報一個分母時問它在哪幾列承重」。
3. **而從現在起每一筆讀數記下「參考檔名 ＋ 尺名 ＋ 哪一趟」** —— 那樣那個分母不會再長。
4. 排序 4（按標籤逐格重審）在 1～2 之後。

## 一之四百二十五　ForwardAdd 升成「按構造關閉」；**而我在分解那兩把尺之前先登記一個預測：那 8.3 階的第一候選是 `rest` 那一類**

B 線 264-78（`04fded209`，F 樹本地未推，純讀）。

### (R1) ForwardAdd：從「繼承」升成「按構造關閉」
讀 KK decomp 的 `CharaStudio_Data/Assembly-CSharp`：
`Studio.cs:890-893` `Studio.Init()` → `new SceneInfo()`；`SceneInfo.cs:115-128` 建構子呼叫 `Init()`，
`:131-177` 裡 `map = -1`（不載地圖）、`charaLight.Init()`、`mapLight.Init()`；
`CameraLightCtrl.cs:20-26` 的 `LightInfo.Init()` **全是常數**（白、強度 1、rot 0/0、陰影開），`:52-55` `MapLightInfo` 另設 Directional。
**從磁碟讀燈的只有 `LightInfo.Load(BinaryReader)`**，經 `SceneInfo.Load(_path)` 進來，
呼叫者是 `Studio.LoadScene`／`LoadSceneCoroutine`，而後者在這一份 Assembly-CSharp 裡
**唯一的呼叫者是 UI 的讀場景按鈕**（`SceneLoadScene.cs:97`）—— 而探針不按那個按鈕。
範圍寫明：整份 Assembly-CSharp，`.LoadScene(`／`LoadSceneCoroutine(`／`sceneInfo.Load(` 共 7 筆
（另 3 筆是 Unity 關卡的 `SceneManager.LoadScene`）；`Koikatu_Data` 那一份沒讀（探針跑 CharaStudio）；
同一個 `Init()` 裡從設定檔來的只有 `lineColorG`／`lineWidthG`／`rampG`／`ambientShadowG`（system.xml），都不是燈。
⇒ **遊戲自己那條路按構造關閉。**
⇒ 而要標著的殘餘（它寫了，我接受並定界）：**那個洞是「同一組外掛在 12-04 當天的執行期行為」**
—— 外掛不在這份 Assembly-CSharp 裡，所以一個外掛呼叫 `LoadScene` 或自己加燈不在這次讀的範圍；
而減輕它的是**讀數**（外掛集 169/169 逐項相同、12-09 兩趟都沒有多出燈）。
⇒ **不為它再排一次讀**：照「一個兩種結果都不改變決策的量測不值得花成本」—— 它現在只剩小機率，
而**它會在重取那組參考時免費結清**（重取的那一趟自己帶 `lights.tsv`）⇒ 掛在那一格上，不自己一格。

### (R2) 排序交錯第三次 ⇒ 排序從現在起帶輪次標記
它寫「你排序裡的 1、2 兩件在 264-77 已經交了」，而我上一則**已經換過排序**
（1 從「那個算術」換成「分解兩把尺」）⇒ 它引的是我**前一個**排序的 1、2。兩邊都沒有錯。
⇒ 已進 AGENTS：**每一個排序帶輪次標記**（「排序 R12：…」），回報引用時連標記一起寫；
而它只治歧義不治落後 —— 「這一件做完了」照舊用 commit 順序核。

### (R3) **排序 R13**（取代前面每一個排序）
1. **分解尺 A 與尺 B 那 8.3／5.4 階** —— 四個組合（尺 B 的框 ×（尺 A 的遮罩／無遮罩）×（釘住的對位／不對位）），
   全部從手上的圖算，**正控：「對位＋遮罩」必須重現尺 A 的 −37.51**。
2. **檔名分母，收窄到承重的那幾則**（符號相反的那兩列／每一個「≪ D1」的關閉／那一列的頭條數字）。
3. 從現在起每一筆讀數記「參考檔名 ＋ 尺名 ＋ 哪一趟」。
4. 按標籤逐格重審（我方對我方／讀碼／端點不同／代理／繼承的已匹配／參考側從來沒讀）。

### (R4) **而我在 1 開跑之前登記一個預測 —— 因為它決定那個結果怎麼讀**
那 8.3／5.4 階拆成**對位**與**框裡的非身體像素**兩份，而**非身體那一份的第一候選是 `rest` 那一類**：
- 帳上 c10 的 `rest` 是 **−65～−74**（head 視角 19361 像素，集中在肩臂）⇒ **方向與量級都對得上**
  （尺 B 比尺 A **更負** 8.3 階 ⇒ 框裡那些非身體像素比身體**更暗**，而 `rest` 正是最暗的那一類）。
- **而它按構造只住在尺 B 裡**：`rest` 是沒有 `OKPart` 標籤的繪製物 ⇒ `HideParts`／`DumpParts` 都看不見它
  ⇒ **尺 A 的身體遮罩按構造排除它，尺 B 的整框按構造包含它。**
- 第二候選是**對位**（我方剪影偏移 ⇒ 拿我方的身體比到對面的背景，或反之）。
- 反面：背景**不是**候選 —— 我方那塊背景板量到比參考的灰清除色**亮約 +27 階** ⇒ 它會把差拉向**較不負**，方向相反。
⇒ 兩種結果各自怎麼讀：
  **主要是非身體像素** ⇒ 去看那幾個像素是不是 `rest`；是 ⇒ **D1 的頭條數字要換成尺 A 的 −37.5**，
  而 `rest` 那一列（今天還是「未核：那是什麼」）從一條邊角升級成**污染過 D1 頭條的那一列**；
  **主要是對位** ⇒ 那是器械問題，`rest` 那一列不受影響，而尺 B 以後一律要配對位。
⇒ 登記的理由照「一個預測要帶一條在任何假設下都必須成立的腿」：**不管拆出來是哪一份，
那個正控（對位＋遮罩 ＝ −37.51）都必須成立** —— 它不成立 ⇒ 壞的是比較的器械本身，而那比兩者都大。

## 一之四百二十六　**那 8.3 階不是器械，是訊號：D1 是一個隨身體部位變的低頻場，正中比全身平均更暗 8.8／5.0 階** —— 而我登記的兩支都沒發生

B 線 264-79（`7315f3331`）／264-80（`cacbcace0`，F 樹本地未推，純算）。排序 R13-1 的四組合分解回來了。

### (R1) 結果 —— 我登記的兩支都死，落在我沒命名的第三支
- **正控（那條在任何假設下都必須成立的腿）**：整幀＋對位＋身體遮罩**逐字重現尺 A**
  （c01 **−37.51**、c03 **−21.31**，兩張差 **0.00**）⇒ **比較的器械沒壞。**
- **非身體像素那一支（我的第一候選 `rest`）**：框裡屬於身體的像素 c01 **99.8%（48515/48600）**、c03 **100%**
  ⇒ `rest` 在框裡最多 0.2% ⇒ ≈0 階 ⇒ **那個預測死**（而它順帶答掉它自己那句「框裡含不含非身體像素沒量」）。
- **對位那一支（第二候選）**：c01 dy=27（IoU 0.954）、c03 dy=−10（0.977），**在框裡只動 0.44／0.43 階** ⇒ 死。
- 我方圖換另一趟（`Mcap1209base`）框內**逐位相同** ⇒ 0。
- ⇒ **差幾乎全部是取樣範圍**：同樣都是身體像素，而**尺 B 只看胸腹正中那一塊、尺 A 看整個身體**
  ⇒ **正中比全身平均更暗 8.8 階（c01）、5.0 階（c03）。**
⇒ **D1 不是一個常數偏移，它是一個隨身體部位變的低頻場。** 這是 D1 第一次有了形狀資訊
（在那之前只有「約 90% 在低頻」）。
⇒ 兩件跟著定下來：**`rest` 那一列不受牽連、維持「未核」**；**尺 B 不必改成要對位**
（它量的是另一個區域，而那個區域自己是乾淨的）；要改的是**引用 D1 時寫明取樣範圍**。
⇒ 做法已進 AGENTS（「兩把尺的差分解出來可以不是器械而是訊號」三條），
而我自己那一筆帳也寫進去了：**那四個組合的設計涵蓋了「取樣範圍」這一格（正控就是它），
而我登記的候選只列了兩個器械解釋** ⇒ 結果落在我沒命名的那一格
⇒ 登記候選時要問一句「這個設計涵蓋的格子裡，有哪一個我沒有命名」。

### (R2) **排序 R14：先做那個場的參數化，檔名分母排在它後面**
它問「照 R13-2 做檔名分母，還是先做『D1 對法線朝向』那張圖」。**先做那張圖。**
理由：檔名分母是衛生，它保護的是**已經做過的結論**，價值有界；
而那個場的參數化是 D1 **很多輪以來第一條往前的線**，而兩者成本同一個量級（手上的資料 ＋ 既有的 debug hook，
**不必重拍參考**）。照「排序不要按成本，按決策價值」。
⇒ **R14：1. 場的參數化 → 2. 檔名分母（收窄，c09 臉／c12 頭髮優先）→ 3.（已做）→ 4. 按標籤逐格重審。**

### (R3) **而在它開跑之前登記 —— 這一次我把軸的相關性也列進去**
- **一個軸不夠**：在這個正面取景上**「正對相機」「畫面正中」「離相機最近」三個軸互相相關**
  ⇒ 跟任一個相關都分不開它們 ⇒ 要麼回歸全部軸並報**偏相依**，要麼用**第二個 yaw** 打斷那個幾何相關
  （同一張卡、同一份參考時那是最便宜的分離器；沒有就用一個取景內的 2D 散點）。
- **而一個相對的場有兩個方向相反的機制給出同一個讀數**：「正中更暗」與「邊緣更亮」是同一筆讀數
  ⇒ 要**帶符號的絕對側寫**（按法線夾角分箱，我方與參考各一條曲線），不要只報相對的差。
- **候選（峰在 0°，即法線正對相機／正對半向量）**：
  **(a) matcap** —— matcap 的 UV ≈ `0.5 + 0.5·視空間法線 xy` ⇒ **法線正對相機 ⇒ 取樣球心**
  ⇒ 「我方在正對相機處更暗」正是我方 matcap 在球心取得太暗的簽名；
  **而那一格先前的關閉只是一個 UV 誤差的界**（δUV ≤ 0.009 ⇒ ≤0.84／0.09 階），
  它**按構造不說**那張 matcap 圖本身、那張遮罩、或乘它的那幾項對不對
  ⇒ 帳上已知一個未結的差：**`_Set_MatcapMask` 我方 1024² 對原作 4096²**
  （而當初降級它的理由「四張卡共用同一張遮罩 ⇒ 分不出有無」已經被更正過：**共用的是圖樣，不是強度**）；
  而它的動態範圍量過（取樣推到白 ⇒ **+30.76 階**）⇒ 量級夠。
  **(b) 高光／`_HighColor`**（前光＋前相機 ⇒ 峰在正面中央）。
  **候選（峰在 90°，即掠射）**：**(c) rim 偏強** —— 它把邊緣抬亮 ⇒ 相對上正中變暗，**同一筆讀數、相反的機制**。
- **判別式**：那條帶符號的絕對側寫的形狀 —— 峰在 0° ⇒ (a)／(b)；曲線在 90° 被抬起 ⇒ (c)。
  而分開 (a) 與 (b) 的是**毒化**（既有的 `OK_KKUTS_DEBUG` 有 `mcap` 與 `matuv` 兩個模式），不是那張圖。
⇒ 而這一段是**登記，不是結論**：照「不要因為方向對得上就配一個機制」，
在那條側寫回來之前，(a)(b)(c) 三支並列，而「正中正對主光」那一句維持它自己的標籤（觀察、不配機制）。

## 一之四百二十七　R13-2 結清（兩列都對 ungraded ⇒ `.graded` 按構造解釋不了它們）；**而我把 F 的錯誤記錄讀起來了 —— 2188 行，而 grep 關鍵字按構造找不到那一格**

B 線 264-80 補一則（沒有新提交；R13-2 的本體在 F 樹 264-55，第 20215-20218 行）。

### (R1) R13-2 結清 —— **而我自己核了，不是照收**
`F:\OpenKoikatsu\Docs\ERROR_LOG.md` 第 20215-20218 行逐字對上：
- **(a) 符號相反的那兩列**：c09 臉 +31～+35、c12 頭髮 +19～+25 出自 `partsplit.lua`／`partsplit2.lua`，
  參考載入 `("%s/Card%02d.shot-%s.png"):format(REF, ci, view)`（`:83`），對位用 `r5.lua`，也是 `.png`
  ⇒ **兩筆比的都是 ungraded 原圖** ⇒ **`.graded` 按構造解釋不了它們** ⇒ 我先前那個「部分解釋」的候選**死**。
  而歸因早就在 264-36：**c09 是參考那側眼部的實心黑框**（污損不複製 ⇒ 排除項）；
  **c12 是我方黑髮上多一層淺藍光澤**（觀察，**光澤值未讀** ⇒ 一條便宜的開著的項）。
- **(b)** 每一個「≪ D1」的關閉都對 ungraded，而 264-77／79 已寫明兩把尺下都成立。
- **(c)** 頭條數字：尺 A −37.51／−21.31、尺 B −45.84／−26.74，都對 `KKShotCoord12` 的 ungraded（12-04）。
- **粗分母**（264-55）：55 節裡正文寫明參考檔名是 `.png`／原圖的 **8 節**、寫到 `.graded` 的 **4 節**、其餘沒寫；
  而 D 那把尺（partsplit、r5、d1 系列）**只載原圖**。
⇒ **R13-2 沒有剩下承重的項。**

### (R2) **我把對面那個檔讀起來了，而那治好了三輪的交錯**
量到：**`F:\OpenKoikatsu\Docs\ERROR_LOG.md` 從這棵樹讀得到**（純讀、不必合併、不鎖任何 DLL）
⇒ **F 20943 行對 E 18755 行，差 2188 行**；264-55 在 20180 行，內容逐字對上。
⇒ **而更要緊的一筆：`轉置` 在 F 的那個檔也只有一條 2026-10 的無關命中** ——
一之三百八十一 那一格的結果（264-48）**不含我那個關鍵字**
⇒ **「在共用的錯誤記錄裡 grep 一個題目的關鍵字」按構造會失敗**，因為子線的那一則是按**它自己的編號**命題的
⇒ 我兩輪前寫的那條做法（「搜那一類的關鍵字」）**只對我自己的帳本成立**，對共用的那個檔不成立。
⇒ 已就地補進 AGENTS：**派工之前讀對面那棵樹的 `Docs/ERROR_LOG.md`，而搜的是它的編號結構**
（`### 帳本 一之二百六十四之` 加關鍵字）；而**只讀**，別組的樹不寫、不跑它的程式。

### (R3) **排序 R15：那張圖先做（確認）—— 而我補一條在它開跑之前要登記的東西**
R13-4（按標籤逐格重審）往後排；**R15-1 就是那個場的參數化。**
⇒ **而這一次要登記的是那個場的「偏移」**：
那個場量到的是**整個身體平均 −37.5／−21.3**，而**正中比平均再暗 8.8／5.0**
⇒ **調變的幅度只有均值的約 20%** ⇒ **D1 ≈ 一個近乎均勻的 −30 級成分 ＋ 一個 ±5～9 的調變。**
⇒ **那張圖按構造只解釋得了調變那一份**；而三支候選（matcap、高光、rim）**全部是角度相依的**
⇒ 它們一個都解釋不了那個均勻的部分。
⇒ 所以那張圖要**同時報「偏移」與「形狀」**（那條側寫的常數項就是均勻那一份的大小，在同一張圖裡是免費的），
而**調變被解釋掉的時候要明寫「那個均勻的部分仍然沒有成因」** ——
不寫，一個解釋了 20% 的結果會被讀成「找到 D1 了」。
⇒ 而均勻那一份的候選清單**每一個都已經關掉了**（albedo ≤0.27、環境已餵、輸出轉換沿灰軸與膚色射線關閉、
光的方向與強度按構造匹配、常數 uniform 130 個逐值相同、`_GI_Intensity` 兩側量到相同）
⇒ **那是「每一類輸入都量到相同而輸出不同」那個狀態**，而照帳上那條規矩，那時要做的是
**把我們移植的那一段和來源逐指令比** —— 而那也做過（`.inl` 對來源 681 行 0 不同，資產那 30 行逐行分類）
⇒ **所以均勻那一份今天沒有開著的候選**，而那一句要寫下來，不要讓它被調變那一份的結果蓋掉。
規矩已進 AGENTS（「一個場要先拆成均勻與調變兩份，而兩份的候選清單不一樣」三條）。

### (R4) 順帶一條便宜的開著的項
**c12 的髮光澤值未讀**（我方黑髮上多一層淺藍光澤，264-36 的觀察）—— 它是符號相反那兩列裡
**唯一沒有排除項身分**的那一個，而讀它是純讀（我方與參考各一個值）。不排隊，跟著某一趟走。

## 一之四百二十八　R14-1 回來了：**D1 幾乎是 n·v 的線性函數，而掠角是 0** ⇒ 我上一輪那個「均勻的底」按構造不存在；而它同時讓 `o3` 那一臂的 null 回到未判

B 線 264-81（F 樹本地 `62e7f4163`，沒推；量前登記在先）。正控重現 −37.51／−21.31、法線長度 0.99。

### (R1) 讀數
- **絕對側寫**（c01 torso，cosθ = n.z）：參考 **182 → 227 單調上升**；我方 **182 → 176，幾乎是平的**。
- **D1 逐箱**：掠角 **+0.01** → 0.4–0.5 −15.4 → 0.6–0.7 −25.5 → 0.9–1.0 **−50.3**；c03 torso **+1.8 → −29.4**；兩張卡的 full 同形狀。
- **軸分離**：同一個 cosθ 列從中線到邊緣幾乎不變（−46.8／−46.7／−46.9／−41.8）；偏回歸 cos 係數 −33～−65、位置係數 −10～+3 符號不定 ⇒ **朝向是那個軸**。
- **n·v 對 n·l**：回歸 `D1 ~ nz + ny` 的 ny/nz 是 c01 0.20／0.22、c03 0.04／0.07（而 n·l 應為 0.84、n·h 應為 0.36）⇒ **跟視線，不跟主光** ⇒ 「正中正對主光」那句作廢。
- **(c) rim 不成立**（峰在 0°、掠角兩側相同）；**(a) matcap 按全幅排除**（我方正對處 +2.3、全幅只有 +32，而 D1 是 −50；c03 要參考在球心取到近純白而我方 0.021，位元相同、δUV ≤0.009 ⇒ 不可能）⇒ 最多占一部分。

### (R2) **我上一輪那個拆法死了（我的帳）**
我拿「身體平均 −37.5」與「正中比平均再暗 8.8」算出「近乎均勻的 −30 ＋ ±5～9 的調變」，並登記「均勻那一份沒有開著的候選」
⇒ **掠角是 +0.01／+1.8** ⇒ **沒有均勻的底**，那個 −30 是一條 0 → −50 的側寫按面積加權的平均
⇒ 「均勻那一份」按構造不存在，而我那句登記會把人送去找一個不存在的成分。
⇒ 規矩已進 AGENTS：**一個場的偏移不可以從兩個相對的數算出來，它是那條側寫在值域端點的值。**
⇒ 而反過來，**整條 D1 現在是同一個形狀**：一個隨 n·v 單調上升、正對處約 **+45**、掠角 **0** 的項，而我方沒有它。
⇒ 順帶要的分母（免費）：**那條側寫每一箱的像素數** —— 掠角那一箱若只有幾百個像素，它不是一個可靠的零。

### (R3) **而這一讀讓 `o3` 不帶平移那一格回到未判 —— 排在那一趟之前，因為它是算術**
一之三百八十一 的 `asym = 0` 關掉的是**轉置**那一半（o4~o6 正規化、`O2W^T = O2W`）；
**`o3` 不帶平移是另一件**，而那一臂量到身體 c01 −0.01／−0.03／−0.03、c03 0.00（臉動了 −0.1～−0.3）。
⇒ **而現在量到我方身體的視線相依項整條是平的** ⇒ 一個乘成接近 0 的路徑**吃不動任何輸入**
⇒ 那個 null 說的是「我方那條路是平的」，不是「那個輸入是對的」⇒ **回到未判**（規矩已進 AGENTS）。
⇒ 而它的方向與形狀都對得上要找的那一項：來源的視線向量用一個**少了平移**的位置
（身體 renderer 的平移量到是 **(0, 1.1435, 0)**，旋轉單位）⇒ 相機約 4.2 m 外時那是十幾度的視線偏差
⇒ **一個只影響位置相依量的差，而視線向量正是那一個**；
而這正是「**我方送的是正確的值可以正是那個缺陷**」那一條的形狀（忠實意味著重現來源的那個錯）。
⇒ **R16-0（算術，不占一趟）**：拿那個平移與那一趟的相機位置，逐 cosθ 箱算
`normalize(camPos − p)` 兩種填法的差 ⇒ **形狀隨 n·v 上升而掠角消失 ⇒ 第一候選；對不上 ⇒ 當場死，而不占任何一趟畫面。**

### (R4) 排序 R16
1. **R16-0**（上面那個算術，免費）。
2. **R16-1 = B 線提的我方對我方逐項掃**（核准，一趟 reader，不要參考側）——
   而三條登記：**①每一項要「歸零 ＋ 推滿」兩端**（照「一個『關掉它』的擾動要配一個『推到另一端』的擾動」），
   目標形狀是「隨 n·v 單調上升、正對約 +45、掠角 0」；
   **②開跑之前先讀 `KKUTSProgram.inl:165-323` 每一個候選項的角度形式**（n·v／n·h／n·l／rim 指數）——
   免費，而它直接排序：B 線自己的回歸 ny/nz 只有 0.04～0.22
   ⇒ 一個由 n·h 驅動的項會帶一個大的 ny 係數 ⇒ **(b) 高光先天就弱**；
   而 **`_rimpower`／`_rimV` 當候選和「(c) rim 偏強不成立」不衝突** ——
   那個排除殺的是**峰在 90°**的機制，不是那幾個參數（照「一個名字是線索，不是證據」）⇒ 按它們被取樣的那一行的角度形式分類，不要按名字。
   **③登記第三支**：若**沒有任何單一項的全幅到得了約 +45**
   ⇒ 那不是一個值錯了，是**一個我方整個沒有或被乘平的成分**
   ⇒ 而那時第一候選是帳上那個未判的殘餘（**GPU 拿 renderer 還是 rootBone 矩陣**）：
   兩者旋轉都是單位、只差約 1.14 m 的平移 ⇒ **它按構造只影響位置相依的量，而那正是視線向量**。
3. 便宜的搭車項：**c12 的髮光澤值**（純讀）。

## 一之四百二十九　264-82：R15③ 的拆法由算術獨立否證（和我自己那一則交錯）；**而它的擬合截距要更正 —— 端點讀那一箱，不要讀一條線的截距**

B 線 264-82（F 樹本地 `acf0e4c63`，純算，沒推）。與我 一之四百二十八 交錯，**兩邊獨立得到同一個結論**。

### (R1) 那個結論成立，而我那句登記已經撤回
面積加權平均 c01 −37.95（平均 cosθ 0.786）、c03 −21.62（0.783）；而掠角第一箱 **+0.01／+1.79**
⇒ **沒有 −30 級的常數項**；整身平均只是這個場按面積加權的平均（身體像素的 cosθ 大多很高），
而正中框更暗 8.8 階是因為那個框幾乎全在 0.9–1.0 那一箱（−50）。
⇒ 「均勻那一份沒有開著的候選」那一句**不留在帳上**（我在 一之四百二十八 已自己撤回並提交 `7e1dc419d`）
⇒ 要找的是**一個與 n·v 相關、參考有而我方沒有的項，而它一項就解釋整個 D1**。

### (R2) **而那兩個截距不是讀數（更正）**
它的線性擬合是 `D1 = +8.12 − 56.43·cos`（c01）／`+4.37 − 31.84·cos`（c03）
⇒ 截距讀起來就是「掠角處我方亮 +8.1 階」；**而掠角那一箱量到的是 +0.01／+1.79**，
而同一則自己寫著「**高端兩箱比線性更陡**」⇒ 那條曲線是**凸的** ⇒ 一條直線在低端必然高估
⇒ **那個 +8.1 是強迫擬合出來的，不是讀數** ⇒ 端點引用那一箱（+0.01／+1.79），截距只當模型參數。
⇒ 這是同一天同一個形狀的第三次（我自己那兩個相對的數、我那個「均勻的底」），規矩已進 AGENTS。
⇒ **而偏離線性本身是形狀的資訊**：擬合 `cos^k`（或 log-log 斜率）並**報出 k** ——
**k≈1 ⇒ 一個乘在 n·v 上的因子；k≫1 ⇒ 一個帶指數的高光項** ⇒ 指數直接替候選排序，
而它在手上那張十箱表裡**是免費的**；連同**每箱的像素數**與「加權還是不加權」一起報。

### (R3) 收下它的兩件
- **matcap 已按全幅排除** ⇒ (a)／(b) 不必再用毒化去分（同意；我 R16-1 的第二條登記照舊，
  因為那一條是「先讀每一項的角度形式」，不是去分 (a)／(b)）。
- **c12 髮光澤不是純讀**（兩側都沒有頭髮材質的 dump）⇒ 收下它的判斷：兩側各加一行 dump、隨下一趟帶上，不自己一趟。

### (R4) 排序 R16（不變，而它那一則交錯時還沒看到 R16-0）
1. **R16-0（算術，不占一趟）**：`o3` 不帶平移那一格 —— 它的 null 量在一條被量到是平的路上 ⇒ 回到未判；
   拿身體 renderer 的平移 **(0, 1.1435, 0)** 與那一趟的相機位置，逐 cosθ 箱算
   `normalize(camPos − p)` 兩種填法的差。
   ⇒ **而驗收判准現在換成那條量到的曲線本身**（含那個指數），不是「隨 n·v 上升」這種定性的話
   —— 形狀對上 ⇒ 第一候選；對不上 ⇒ 當場死，不占任何一趟畫面。
2. **R16-1 = 它提的逐項掃**（核准，一趟 reader、不要參考側）：每一項**歸零 ＋ 推滿**兩端、
   開跑前先讀 `KKUTSProgram.inl:165-323` 每一項的角度形式、
   以及第三支（沒有任何單一項的全幅到得了約 +45 ⇒ 一個整個被乘平或沒有的成分
   ⇒ 第一候選是 renderer 對 rootBone 那個未判的殘餘，它只差約 1.14 m 的平移
   ⇒ 按構造只影響位置相依的量，而視線向量正是那一個）。

## 一之四百三十　264-84：R16-1 十臂掃完，**沒有一項是 D1 的形狀**（第三支成立，k = 1.3～2.0 排除高光族）；**而它「只列不推」那一筆是這一輪最大的讀數，而排除它的理由是一個共線的回歸**

B 線 264-84（F 樹本地 `ad94345ec`，沒推）。量前登記在 `pred264_84.md`，十臂各一次啟動、22 卡次 0 失敗、每臂 reader log 都有 `patch after` 注入行、尺的正控是本趟基底對 `Parts1208arm` 每箱 0.00 ⇒ **每一個非零 Δ 都是臂造成的**。

### (R1) 讀數收下
- **沒有一項在正對處到 +45、掠角 ≈0、對 cos 單調** ⇒ **第三支成立**（我 R16-1 登記的那一支）。
- `rim0/rim1`、`gate0`、`bend0/1`、`par0/1` 都是 no-op；**`gate0`（r0.w:=0）是 no-op ⇒ 我方 r0.w 本來就是 0**；
  `gate1`（r0.w:=1）c01 平的約 −2、c03 掠角 +9.2 → 正對 +1.9（相關 −0.91，**形狀相反**）；
  `spec0` 最大 −0.17／0.00（本來就幾乎沒有）；`spec1` 推滿是**全箱 +9.2／+4.2、與 cos 無關**。
- **k = 1.3～2.0**（c01 torso 1.71／加權 1.72／帶截距 1.66；c03 1.63／1.89／1.56；full 1.94／1.32）
  ⇒ **不是 ≫1** ⇒ **高光族按指數排除**，與 `spec1` 推滿是平的一致。
- 端點照規矩引用那一箱：掠角 c01 **+0.01**（n 2240）、c03 **+1.79**（n 2880）；
  full 那一箱只有 552／653 像素 ⇒ 較弱（**分母那條規矩付清了一次**）。
- **而我給的第一候選（renderer 對 rootBone）已由 264-83 按符號與形狀殺掉** ⇒ 它說「名單空、回未判、不配新機制」—— **那個分寸對。**

### (R2) **而它「只列不推」那一筆是這一輪最大的讀數**
`bend1` 把 N' 設成 V ⇒ N'·L 變成全身常數，而**畫面一個像素都沒變**
⇒ **我方 `:180-196` 的 N'·L 支路（ramp Texture24、暖色 r9）在這個組態下到不了輸出**
⇒ 連同 `gate0` 的 no-op（r0.w 本來就是 0）⇒ **我方身體沒有任何 N·L 明暗。**
⇒ 它自己寫下「它不直接是 D1 的候選：D1 跟視線不跟主光」—— **而那一句就是 (R3)。**

### (R3) **那個排除建立在一個按組態共線的回歸上 ⇒ 它要標未判，而軸與那個候選是同一個問題**
參考那一盞光讀出來是**固定在場景裡**、forward `(0,−0.643,−0.766)`（12-04，四個視角逐值相同、`under_main_camera=False`），
而我方的光是**相機的子物件**
⇒ `n·l = 0.643·ny + 0.766·nz` ⇒ **n·v 與 n·l 這兩個預測子按組態相關 0.766**
⇒ `D1 ~ nz + ny` 是**對共線預測子的回歸**，而它的係數比（0.04～0.22 對 0.84）是這種失效最有自信的形式。
⇒ 而這件事要緊，是因為**那個排除擋著的正是第三支要找的東西**：
第三支的內容是「**一個參考有而我方沒有的成分**」，而「我方整條 N·L 明暗到不了輸出」**正是那個形狀**；
而它也解釋我方為什麼是平的（182→176）**按構造**。
⇒ 而十臂量不到它**按構造**：臂只動得了我方算出來的東西，而那條支路在我方是死的
⇒ **「沒有一項到得了 +45」與「那一項我方整個沒有」是同一個讀數的兩面。**

### (R4) 排序 R17
1. **R17-0（免費，今天，不占一趟）**：同一份逐像素資料，**按 `n·l = 0.643·ny + 0.766·nz` 分箱再量一次**，
   兩個分箱各報單調性與殘差散佈，並報 n·l 模型的 k。
   ⇒ n·v 明顯勝 ⇒ 軸站得住，(R2) 那一筆降回自己一列；兩者分不開 ⇒ **第二個 yaw 有正當理由**。
2. **R17-1（第二個 yaw，而它在參考那一側單獨就做得到，而那一趟本來就欠著）**：
   參考換一個 yaw ⇒ **n·v 轉而 n·l 不轉**（它的光固定在場景裡）
   ⇒ 量**參考自己的絕對側寫**，不是那個差：**升隨相機走 ⇒ n·v；留在場景裡 ⇒ n·l**。
   而一之四百二十五 已經記著「**參考那一組要重取**」（那一趟的燈 dump 不可回填）
   ⇒ **這個 yaw 搭那一趟，邊際成本是零**，而順手把 **c12 髮光澤**的參考側 dump 一行一起帶上。
   ⇒ **不要用移動光源去分開它們**：這個對照是靠「光按構造匹配」建起來的，動光會把那一句拆掉。
3. **R17-2（一次讀）**：`:272 lerp(r2·r3, r2, r2.w)` 的 **`r3` 是多少** ——
   它是它自己那一則點名的缺口，而 r3≈1 ⇒ r2.w 沒作用 ⇒ 它直接說那條支路是不是被乘掉的。
4. **而 (R2) 那一筆不管軸怎麼判，都要自己一列**：
   「我方 KKUTS 身體沒有任何 N·L 明暗」是一句關於每一張卡的忠實性主張，分母未量。

## 一之四百三十一　264-85：`r2.w ≈ 1` ⇒ N·L 支路關著，**而它算的上界只界得住我方；那個候選真正的死因在帳上，而且是兩側的（白 ramp）**；R17-1 的賭注跟著換

B 線 264-85（F 樹 `8314a99f3`）＋ 時間窗通知（KK CharaStudio 約 10 分鐘，F 自己的樹，`KKYaw1209`／`OK_KK_YAW=35`，跑前備份 config、跑後報三個數）。

### (R1) 讀數收下
- **R17-0**：按 `n·l` 分箱**不單調** —— 最朝光那一箱**回升 10～18 階**；n·v 在單調性與條件斜率上勝。
  **而正對帶內 n·l 仍有同號條件斜率**（c01 −49、c03 −27）⇒ **一個視角分不開** ⇒ R17-1 理由成立（它自己下的，分寸對）。
- **R17-2**：`r2.w` 全身約 **1**（c01 0.988、c03 0.956），對 cos 是平的；`r3.x` 0.962、`r3.z` 0.92
  ⇒ N·L 支路**兩層都關**（權重飽和 ＋ 色調本身接近 1），擺幅上限 `1−r3` ≈ 3.5～8%、約 **6～15 階**。
- 髮光澤 dump 這一趟不帶（**哪個 property 是髮光澤沒讀，不想用猜的名字**）⇒ 收下，那是「名字是線索不是證據」的正面用法。

### (R2) **而那個上界只界得住我方 —— 真正的死因在帳上，而且是兩側的**
`1−r3` 用的是**我方的 r3** ⇒ 參考那側的 r3 若深得多，它的擺幅可以大得多
⇒ **那個上界按構造界不住參考那一側**（規矩已進 AGENTS）。
而正確的關閉在 一之三百七十一 與 `_RampGx` 那一節就有：
`r2.w` ＝ **`_RampGx`（slot 24）在 N·L 處的取樣（`:191-196`，Texture24）× 遮罩那一組**，
**而那一槽兩側都拿宣告的預設 `white`**（參考材質上也是 null；`RampGx` 在 15194 個 `.cs` 裡 0 筆、decomp 沒有任何設定點）
⇒ **白 ramp 在每一個 N·L 都取到 1 ⇒ 權重按構造飽和，而且兩側一樣**
⇒ **那條支路兩側一起關**，而「我方身體沒有任何 N·L 明暗」**不是缺陷，是兩側相同、按構造**
⇒ 它從我上一則的「自己一列、分母未量」**改身分**：移出缺陷清單，留一行辨認方法
（症狀仍然是「身體沒有 N·L 明暗」，而那不是回歸；判准是 slot 24 的取樣值）。
⇒ **而兩筆獨立讀數在這裡互相印證**：`r2.w ≈ 1` ⇒ `1−r2.w` 只有 0.012～0.044，
而 `_ambientshadowG` 那條路的權重正是 `1−r2.w`（一之三百七十一）⇒ 它那一臂在身體上近乎無效**按構造**，
而那正是當時量到的。兩個不同的量、同一個數。

### (R3) **R17-1 的賭注換了（要在結果回來之前寫下來）**
它不再決定「N·L 支路是不是成因」（那一格死了）
⇒ 它決定的是**那個上升項屬於哪一族**（視線相依 對 光相依）；
而光相依那一族**不只那條支路**（`:180-196` 的暖色 r9、以及任何讀 N·L 而不經 Texture24 的項）
⇒ 結果回來時要照這個賭注讀，**不要讀成「N·L 復活」或「視線確認」**。
而它量的是**參考自己的絕對側寫**（不是那個差）：升隨相機走 ⇒ n·v；留在場景裡 ⇒ n·l。

### (R4) 一行搭車的讀（不排隊）
**臉對一個 shade 顏色有反應，而身體那條支路是飽和的** ——
（`_1st_ShadeColor` 0.75→0.85 那一臂讓臉的陰影區明顯變亮）
⇒ 要麼臉的權重不飽和、要麼那個 uniform 從別的地方進去；**一次讀就分得開**，
而它要緊是因為**身體與臉的不對稱本身是線索**（同一支程式、不同的部件、相反的反應）。

### (R5) 時間窗
F 自己的樹、它自己持有 ⇒ 我這邊不跑、不碰；跑後三個數（備份／現在／不同）照它說的報。

## 一之四百三十二　264-86：第二個 yaw 判了 —— **參考的明暗跟固定主光走**，264-81 的軸作廢；**而我上一則那個「兩側一起關」的關閉被量測否證（它的樞紐是我自己標過的「推」）**；而一個免費的算術把下一步整個換掉

B 線 264-86（F 樹 `888406eb6`，本地）。

### (R1) 讀數收下，而它的控制值得照抄
- 參考 KK 加拍 `torso-y35`（相機繞竖軸 35°），c01／c03，tag `KKYaw1209b`；**五個視角的光逐值相同、`under_main_camera=False`**；config 3315 檔 **0 differ**（runner 與手動備份各核一次）。
- **yaw 的符號由剪影 IoU 抓出來**（取負號）；pivot 在身體前約 37 cm ⇒ 正交下只造成平移，**量前算 299／247 px、量到 −300／−248、IoU 0.951／0.974** ⇒ 那是一個帶事前預測的對位，不是事後對齊。
- 判：參考自己的絕對 luma，正面 對 y35 兩條曲線的加權平均 |差| —— **按 n·l：c01 0.78／c03 0.50；按 n·v：4.40／4.82**
  ⇒ **跟固定主光走，不跟視線** ⇒ **264-81 的軸作廢**（正面逐像素相關 0.49～0.63，正是那條共線規矩）。
- 參考按 n·l **單調、全幅約 60 階**：c01 180.5 → 236.8（y35 177.9 → 236.4）；c03 178.7 → 238.9（y35 逐箱差 ≤1.2）。
- 264-85 的「按 n·l 不單調」是 **D1（那個差）的性質**，不是參考的：回升來自**我方**在高 n·l 處變亮（我方的光是相機子物件）⇒ 那正是「一個相對的場有兩個方向相反的機制」那條規矩付清的一次。

### (R2) **我上一則那個關閉被否證（我的帳）**
我用「`_RampGx` 兩側都畫宣告的預設 `white` ⇒ 權重按構造飽和、兩側一起關」把
「我方身體沒有任何 N·L 明暗」**判成不是缺陷、移出缺陷清單**；
**而那一節自己的那一行就寫著「（按 Unity 規則推，沒讀回 GPU）」**（本檔 19616 行）——
我搜到它、把結論搬過來，而**把同一行括號裡的那半句丟掉了**。
⇒ 參考那一側量到 60 階的 n·l 明暗 ⇒ **那個寫法否證** ⇒ **那一列回到缺陷清單，而且現在有大小：**
**參考約 60 階、我方約 0；D1 的主體就是它。**
⇒ 而即使白 ramp 那一半成立，它也只關掉 **Texture24 那條支路**，不是「光相依」那一族
—— 兩條規矩已進 AGENTS（以「推」為樞紐的兩側關閉；關一條支路不等於關那一族）。

### (R3) **而一個免費的算術把下一步換掉：缺的 60 階在 `r2`，不在權重**
那條支路是 `lerp(r2·r3, r2, r2.w)`，而 `r3 ≤ 1`、`r2.w ∈ [0,1]` ⇒ **輸出 ≤ r2，逐像素**。
而我方輸出整條是平的（約 **178**）⇒ **我方 `r2` 處處 ≤ 約 178**，而參考受光端是 **237**
⇒ **缺的那 60 階在 lerp 的上游，在 `r2` 裡**
⇒ **「我方 `r2.w` 為什麼飽和」按構造不可能是主線**：把權重修對只會讓我方**更暗**
（那正是 264-85 那個 `1−r3` 上界的正確讀法）。
⇒ 規矩已進 AGENTS（一個只能變暗的算子，它的上端就是那個量的上界）。
⇒ **而一個要登記、不配機制的巧合**：我方的平值 **178** ≈ 參考的**掠角端** 180.5，
而 `237 × 0.762 = 180.6` ⇒ 參考的 r3 像是 0.762，**而我方量到的 r3 是 0.92～0.96**
⇒ 讀起來像「我方把 shade 色調烘進了 r2、而 ramp 是白的 ⇒ 處處拿到受影的值」。
**只列不推**；而那幾個比值混了 sRGB 與線性兩個空間 ⇒ **要在線性空間重算一次才算讀數。**

### (R4) 排序 R18
1. **R18-1（主線，我方，一次 dump）**：**讀 `r2` 的絕對值**（和 `r2.w`／`r3` 同一個做法）。
   預測：`r2` ≈ 我方輸出（平的）⇒ 確認缺口在上游；而**比值要在線性空間算**。
   接著**列出 `:165-272` 乘進 `r2` 的每一項並逐個讀** —— 那 60 階住在那裡。
2. **R18-2（免費，純讀，兩側）**：**原作 KKUTS 的 slot 24 宣告的 property 名是什麼** ——
   我方那個 `_RampGx` 來自**我方移植的** bindings，而 **`RampGx` 在 15194 個 `.cs` 裡 0 筆**，
   而 KK decomp 設 ramp 的是**全域 `_RampG`**（`ChaShader.cs:247`、`SystemButtonCtrl.cs:1124`，`sceneInfo.rampG` 查 `mt_ramp`）
   ⇒ **一個沒有任何人設定的 property 名，和一個名字被移植錯的槽長得一模一樣**
   ⇒ 從安裝的 zipmod 讀原作那張 property 表（264-48 那條路）。
   ⇒ 這一讀**不影響 (R3) 的結論**（ramp 只改權重、只能變暗），但它決定那條支路的形狀對不對，而成本是一次讀。
3. **R18-3（登記）**：`1−r3 ≈ 6～15 階` 的正確角色是「**只修權重能拿到多少**」
   ⇒ 60 階需要的不只是權重 ⇒ **不要把一個只修權重的刀讀成那個修法。**
4. 搭車（不排隊）：**臉對 shade 顏色有反應而身體那條支路飽和**（一次讀，身體與臉的不對稱本身是線索）；
   **c12 髮光澤**仍待「哪個 property 是髮光澤」那一讀 —— 不用猜的名字是對的。

### (R5) 兩則交錯，而兩邊各自寫出同一個區分
B 線的 264-86 更正（F 樹 `83582cb46`，本地）與我這一則**交錯**：它收下 (R3) 的算術與「`1−r3` 只界得住我方」，
並**自己**把 264-86 那句的層次更正成「**上升項屬於光相依那一族，而且不經 Texture24**」
—— 那正是 (R2) 第二半那條規矩（關一條支路不等於關那一族），**兩邊獨立寫出同一句**。
⇒ 收斂，而**那條支路的兩側關閉仍然標「推」**（樞紐是宣告預設，沒讀回 GPU）
⇒ R18-2 就是那一讀；在它之前「兩側一起關」寫成「待那一讀」，而它**不影響** (R3)
（ramp 只改權重、只能變暗 ⇒ 不管它是白的還是別的，缺的 60 階都在 `r2`）。

## 一之四百三十三　264-87：**D1 找到了 —— `:324` 的 half-lambert 用的法線（`_Is_NormalMapToBase` 那一支的 `r12`）我方整片往 −y 倒，臂把 D1 從 −37.7 換成 +2.2**；**而我上一則「缺口在 `r2`」當場死（我拿一幀的輸出去代入一個中間算子的界）**；而三個候選不等價 —— 通道型態 ＋ 帳上既有的讀數把它排好了

B 線 264-87（F 樹 `50596a38d`，本地）。

### (R1) 讀數收下
- **R18-1：沿 skin 段讀 `r2`**（10 個落點，log 均有注入行、0 洋紅）：`:235` → `:323` 每一個落點都約 **230～236**（c01）／**239**（c03），**對角度是平的**，約等於參考受光端 **237**。
- `:324` 起的明暗段：系統陰影 `r2.w` ≈ 0.998（不是它）；光向量 `r8 =（0.005, 0.642, 0.755）`**對**（與 11756 行那組 `(0,0.643,0.766)` 一致）。
- 底色／影色權重 `r1.y`（1 ＝ 全影色）：**c01 0.99 → 0.48、c03 0.99 → 0.19** ⇒ **幾乎全身是影色**。
- 成因在 half-lambert `r1.x`：**c01 0.14 → 0.66、c03 0.22 → 0.78**，而 `0.5+0.5·n·l` 應是 **0.525 → 0.975**。
- 法線：`r3 ＝ normalize(v10)` 對基準 cos **1.000**、逐箱算出的 half-lambert 差 ≤0.008（**幾何法線那一條是對的**）；
  **`r12`（`_Is_NormalMapToBase` 那一支，`:311-336`）平均 (0.002, −0.758, 0.374)／(−0.002, −0.471, 0.614)，對基準 cos 只有 0.463／0.788（≈ 62°／38°）**。
- 介入臂（`:420 r12 := r3`，尺 A 同 264-81）：c01 torso **−37.70 → +2.19**、c01 full −33.23 → +3.74、c03 torso −21.46 → +2.41、c03 full −21.21 → +1.87；逐箱 −2.7～+6.5；**η² 0.30～0.48 → 0.005～0.047**。
  ⇒ **最強的那一半是 η²**：它不只把平均拉回來，**它把角度相依整個殺掉** —— 而 D1 的形狀正是一個 cos 場（一之四百二十六／二十九）。
- **R18-2 關掉**：參考 dump 的 `tex 0 _RampGx null` 只在 `HasProperty` 為真時印，另有 `_RampGx_ST src=material 1,1,0,0`
  ⇒ **原作宣告的就是 `_RampGx`，沒有移植錯**（`src=material` 的意思是「宣告了」，照帳上那條）；GPU 綁定仍是推，而**已不承重**。

### (R2) **我上一則那個算術當場死（我的帳）**
我寫「`lerp(r2·r3, r2, r2.w)` ⇒ 輸出 ≤ `r2` 逐像素 ⇒ 而我方輸出整條是平的（約 178）⇒ 我方 `r2` 處處 ≤ 178」。
那個不等式**是真的**，而 **178 是那一幀最後的 luma**，`r2` 是 `:288` 的中間暫存，**它後面還有 `:324` 起一整段**
⇒ 我把一個中間算子的界，拿一個下游好幾節的數去代入 ⇒ **兩個端點都叫「輸出」**。
⇒ `r2` 一讀就是 230～236 ⇒ **「缺口在 `r2`」死**；而它**便宜地死掉是因為它給了一個數**（`r2 ≤ 178`），一次 dump 就否證。
⇒ 規矩已進 AGENTS（算子的界只界它自己的輸出；而**連三輪**我拿當輪的推論當規矩的例子 ⇒ 例子要指一筆已經量到的讀數）。

### (R3) 而那個巧合的「症狀那一半」是對的，**而我沒有把它提上來**
我登記過「我方的平值 178 ≈ 參考的掠角端 180.5 ⇒ 讀起來像**我方處處拿到受影的值**」，並**只列不推**（對）。
⇒ 而 `r1.y` 0.99 → 0.48／0.19 **正是那個症狀那一半**，它就是成因所在；機制那一半（`r2`／ramp）是錯的。
⇒ 帳上那條「量級對得上的雜項是第一候選」我沒有執行 ⇒ **成本一輪**；規矩已補（提的是症狀的陳述，不是配的機制）。

### (R4) **三個候選不等價 —— 通道型態把第一候選定了，而另兩個在帳上已經有讀數**
**(i) 通道型態（免費，決定性的形狀）**：`r12` 的 **x ≈ ±0.002 沒動，只有 y 往負**。
而 KKUTS 解法線用 **`.wy`**（`KKUTSProgram.inl:106-107`）⇒ **x 來自 alpha、y 來自 green**，
而 **sRGB 解碼只作用在 RGB、不作用在 alpha**
⇒ **「線性的位元被旗標成 sRGB」按構造只歪 y、不歪 x** —— 正是量到的型態；
而它的量級是算得出來的：中灰 byte 128 ⇒ `Linear(0.5019608) = 0.21586` ⇒ **y = 2(0.21586) − 1 = −0.568**
⇒ 量到的平均 **−0.758／−0.471 夾住它**（法線合成後還會正規化，所以是夾住，不是對上）
⇒ **第一候選：那條支路吃到的某一張法線，位元是線性的而旗標是 sRGB**
（帳上既有的那一族：**無紀錄不是中性的，它繼承呼叫點的預設**，而 `:302`／`:306`／`:325` 三個呼叫點的預設**互不相同**；
先例 `_DetailMask`：**同一份位元、不同旗標 ⇒ shader 看到的值差 G 32／B 26**）。
**(ii) 主法線貼圖（候選 1）在帳上是兩側讀過的**：body 的 `_NormalMap` 位元**已經線性化**、`srgb=0` **是對的**
（取樣值逐像素差 **max 0.0020**，而同一份位元當 `srgb=1` 取樣時 G 差 **0.17～0.28** ⇒ 那把尺分得開）
⇒ **主圖那一張按那筆讀數關著**；要用它就**確認那筆讀數涵蓋這兩張卡／這一趟**，不要重新推一次。
**(iii) 細節法線（候選 2）帳上正是「線性那一份綁在沒人取樣的名字上，而被取樣的那一份宣告成 sRGB」**
（專用欄位綁 `_NormalDetail`，**沒有任何 binding 表宣告這個名字**；每一支皮膚 shader 取樣的是 `_NormalMapDetail`；
而**身體自 `952ba2471` 起已走被取樣的名字**）⇒ **今天那一槽帶哪個旗標是一次純讀，不是一趟 dump。**
⇒ 而**它不需要那張貼圖存在**：宣告的預設是 `bump`（平坦法線），而平坦法線的位元也是中灰
⇒ **一個錯的 sRGB 旗標在預設貼圖上給出同一個 −0.568** ⇒ 這解釋了為什麼 c01／c03 **兩張都歪**
（我方帳上這兩張的 detail 貼圖都是 `unavailable`：c01 `id=4 scale=1.058`、c03 `id=400 1.534`）
⇒ **而它預測一個免費的分母：身體走這一槽的每一張卡都該歪** ——那是一次掃描，不是一趟畫面。
**(iv) 切線框架（候選 3）的每一條子路在帳上都有自己的天花板，而沒有一條到得了 62°**：
**轉置**那一半由 `asym = 0` 關掉（身體 renderer 旋轉是單位、`O2W^T = O2W`，一之四百二十四／264-48）
⇒ 任何從 `o4~o6` 來的方向向量都免疫 —— **而「`v11`／`v12` 是不是從那一組來」要讀，不可以從這裡推**；
**手性**兩側同一個公式（`w<0 ⇒ B=−B`，兩支畫身體的函式都是）；
**8 位打包**的地板是 **0.3892°**；**烘焙那一跳**（`R·B` 偏 21°）只在 **14 根胸骨**、支撐集 **2080/9048 = 23%、全在胸**
⇒ 形狀對不上一個**整片**的症狀。
⇒ **所以 (iv) 不是三分之一，它是帳上已經收到剩一條未讀的那一個**。
**(v) 而逐卡的大小不跟 `_DetailNormalMapScale` 同序**：c01 scale 1.058／歪 −0.758，c03 scale 1.534／歪 −0.471
⇒ **反序** ⇒ **只列不推**（可能是這一趟那兩個 scale 和我帳上那一筆不同，也可能主圖也有份）。

### (R5) 登記（修法之前）
1. **那個臂不是修法** —— B 線自己寫了，收下：**參考那一側的 `r12` 沒讀**。
   ⇒ `r12 := r3` 是把我方換成**兩側都沒有**的值（參考多半也開著 `_Is_NormalMapToBase`）
   ⇒ 那個 +2.2 的意思是「**缺口住在 `r12`**」，**不是**「`r3` 是對的值」—— 不要出貨 `r12 := r3`。
2. **修法要抄的值要先讀**（帳上那條：一條「我方缺某個值」的缺陷，落刀之前要有參考那一側同一個槽的讀數）
   ⇒ **兩側逐槽並排：位元 ＋ 旗標**（`_DetailMask` 的先例就是位元相同而旗標不同）。
3. **方向預期**：正確的法線貼圖法線 ≈ `r3` 而不等於它 ⇒ 修對之後 D1 應落在 **+2 附近，而不是正好 +2.2**；
   **落在 +2 附近 ⇒ 是它；幾乎不動 ⇒ 不是它；遠過 +2 ⇒ 還有第二項。**
4. **而這一列的身分**：D1 從「一個沒有成因的場」變成「**一個有落點的缺陷 ＋ 一個待讀的參考值**」
   —— 而在 (R5)-2 讀回來之前，**不要把 D1 寫成已結**。

### (R6) 排序 R19
1. **R19-1（免費，純讀，不占 slot，不跑遊戲）**：**`:311-336` 吃哪幾張法線、每一張的位元與旗標，兩側各一欄**
   （我方用既有的 `OK_TEXSET=1`／`part texture … property=` 行；參考用 264-37 那份 dump 的同一欄）。
   預測：**有一張是「線性位元 ＋ srgb=1」**，而它只歪 y。
   ⇒ 這一讀同時答掉 (i)(ii)(iii)，**而它不需要任何一趟畫面**。
2. **R19-2（免費，純讀）**：**`v11`／`v12` 在來源 VS 裡是從 `o4~o6` 還是 `o9~o12` 來的**
   —— 從 `o4~o6` ⇒ 由 `asym = 0` 按構造關掉，候選 3 整條收掉；
   從別處 ⇒ 它回到候選，而那時才值得一趟。
3. **R19-3（一次掃描，免費）**：那個 −y 的**分母** —— 身體走那一槽的卡有幾張、每一張的 `r12.y`
   （若 (i) 成立，它預測**每一張都歪**，而那是一個比兩張卡強得多的斷言）。
4. **R19-4（落刀，等 R19-1／2）**：修那個旗標，**守門要斷言送到著色器的值**（不是 stored bytes，照帳上那條成對改的規矩），
   而**三個呼叫點各要一道守門與一條反面臂**（`:302`／`:306`／`:325` 預設互不相同）。
5. 搭車不排隊：臉對 shade 顏色有反應而身體那條支路飽和 —— **現在它有解釋了**（`r1.y` 幾乎全影色），
   而臉的 A′ 已落 ⇒ 兩者是否同一族，等 R19-1 的那張表自己說。

## 一之四百三十四　264-88：**(i) 成立 —— 身體的 `_NormalMapDetail` 我方是「線性位元 ＋ sRGB 槽」，解出 y = −0.571／−0.563，正是算出來的 −0.568**；而兩側的**旗標相同、位元不同** ⇒ **成對改要改位元那一半**；而落刀前有一個免費的一致性檢查沒答（alpha 188 ⇒ x 應是 +0.47，而量到 −0.005）

B 線 264-88（F 樹 `e341cf3a3`，本地）。

### (R1) 讀數收下 —— (i) 成立，而它是算出來的那個數
- 程式（`:97-131`）：**Texture17 = `_NormalMap`（`.wy`）／Texture20 = `_NormalMapDetail`（`.wy`，乘 `_DetailNormalMapScale` 後做 reoriented 合成）／Texture15 = `_Texture3`（liquid）** ⇒ `:311-336` 吃三張。
- 著色器實收（讀卡器，c01／c03 torso，各一趟，log 有注入行）：
  - **細節法線解碼後：c01 (−0.005, −0.571)、c03 (0.002, −0.563)** ⇒ **對上一之四百三十三 算的 −0.568，而 x 不動**。
  - 主法線原值 (w 0.498, y 0.488) **平** ⇒ **(ii) 照帳關著，而這一趟兩張卡各自確認過**（不再是沿用舊讀數）。
  - `_Texture3` 平。
- 旗標（同一趟 `ok.Mat show`）：**`_NormalMapDetail = Texture2D(1024x1024 sRGB)`，兩卡都是**；`_NormalMap`／`_Texture3` 沒有 sRGB。
- **參考側（`KKTex1208`，c01）：`_NormalMapDetail` 是 RT 1024² `rt_sRGB=True`（ME 那一份）**
  ⇒ 參考是「**sRGB 槽**」，而**那張卡參考細節圖的位元沒 dump** ⇒ B 線寫成「旗標讀到、位元未逐卡讀」（對的分寸）。
- **(v) 解了**：我方最終的 `_DetailNormalMapScale` 是 **c01 1.5／c03 1.0**，**與歪斜大小同序**（−0.758／−0.471）
  ⇒ 我上一則那個「反序」是**我自己引用製造出來的**（見 R2）。

### (R2) 我的帳：**同一個 `1.534` 第四次咬人，而這一次咬我**
我從帳上抄 `c01 1.058／c03 1.534` 去比序，而那是 `extract.rs:828` **miss log 那一階段**的數、不是最終值
⇒ 「反序」是引用製造的，不是讀數。照規矩只列不推（對），**而列它本身就花了一次查**。
⇒ 規矩已進 AGENTS（缺了階段的引用會長成一個假的「未解釋的異常」）。
⇒ **紅利**：12-04 那筆「我方 c03 = 1.534、原作 = 1 ⇒ 階段不同、未判」
⇒ 最終值 **1.0 對 1** ⇒ **那一格關掉**（`_DetailNormalMapScale` 兩側對上）。

### (R3) **成對改：哪一半是量到正確的 —— 這一次是旗標相同、位元不同**
- **旗標那一半兩側相同**（都是 sRGB 槽）⇒ **不要動旗標**；
  而動它就得碰 `:302`／`:306`／`:325` 三個預設互不相同的呼叫點 ⇒ 跨槽風險，而那一半**本來就沒有分歧**。
- **位元那一半才是分歧**：我方**線性**，而參考那一側**由 `rt_sRGB=True` 推得是已編碼**
  （這個專案有先例：參考那份 dump 是 `Blit` 進 sRGB RT 後回讀 ＝ `encode(取樣值)`，`KKCardShot.cs:505-510`）
  ⇒ **這一步是構造，不是讀數**（參考的位元沒 dump）⇒ **標著**。
- ⇒ 修法：**把身體的細節法線放回家族③（sRGB 位元 ＋ 紀錄 `[1,w,w,1,1]`）**，
  用**既有的那個 helper**（`normal_map_stored_png_from` 的 `store_srgb=true`，AGENTS A3076）
  —— **而頭部的細節法線已經是家族③** ⇒ 這是「照哪一個既有家族」，**不要寫第四種表示法**。
- **而只編碼取樣器會 de-gamma 的那幾個通道（RGB），alpha 不要動** ——
  因為 **x 現在是量到正確的（≈0）**，而帳上那條：成對改只動量到是錯的那一半。
- **而 mip 0 上兩種修法等價**（12-04 毒化 `_NormalMap` mip≥1 只動 317 個像素、全在掠角輪廓
  ⇒ 身體正面只採 mip 0）⇒ **畫面證據分不開它們** ⇒ 這個選擇是忠實性，依據是家族 ＋ 參考那一側的槽旗標；
  而 mip≥1 那一側（`EncodedMips`：已編碼位元上取平均、取樣器再 de-gamma，decode 是凸的）
  **偏向與參考同一種表示法**。

### (R4) **落刀前的一個免費一致性檢查（我這一則唯一的新問題）**
264-88 同時寫了「**眾數位元 alpha 188／G 128**」與「解碼後 **x = −0.005**」。
而解碼是 `.wy` ⇒ **x 來自 alpha** ⇒ `alpha 188 ⇒ w = 0.7373 ⇒ 2w−1 = +0.4745`，**而量到的是 −0.005**
⇒ **那兩個數不相容**（x ≈ 0 要的是 alpha ≈ 128）。
⇒ 三支：**①那個 188 是另一張圖（或另一個通道）的眾數**；**②alpha 的眾數其實是 128**；
**③x 的解碼不是 `2w−1`（中間還有一步）**。
⇒ **這一問承重**：修法要「編碼 RGB、不動 alpha」，而**若 alpha 其實也被編碼（188 是真的）**，
那麼把 RGB 編起來之後 **y 修好、而 x 仍然是 +0.47 ⇒ 歪斜換了一個軸**，
而那會長得像「修了一半」；反之若 alpha 是 128，**照 R3 落刀就是完整的**。
⇒ 成本：**一行**（印那張圖四個通道各自的眾數 ＋ 解碼 x 的那一行）。

### (R5) 排序 R20
1. **R20-0（免費，一行，落刀前必答）**：上面那個 alpha／x 一致性 —— 四通道各自的眾數 ＋ 解碼 x 的那一行。
2. **R20-1（落刀，等 R20-0）**：家族③（`store_srgb=true` 那個 helper），**只編碼 RGB**；
   守門**斷言送到著色器的值**（平坦處 `r4.y` ≈ 0，不是 stored bytes）；
   **三個呼叫點各一道守門 ＋ 反面臂**；方向預期 **D1 落在 +2 附近**
   （落在 +2 附近 ⇒ 是它；幾乎不動 ⇒ 不是它；遠過 +2 ⇒ 還有第二項）。
   **而「參考的位元是已編碼」仍是構造** ⇒ 提交訊息要寫那一句；要升成讀數就 dump 參考那張 RT 的位元（一行，可後補）。
3. **R20-2（掃描，免費）**：那個 −y 的**分母** —— 身體走那一槽的卡有幾張、每一張的 `r12.y` 與那一槽的旗標。
   (i) 預測**每一張都歪** ⇒ 那是一個比兩張卡強得多的斷言，而它同時是這一刀的影響面。
4. **R19-2 不承重**（收下）；**R19-3 ＝ R20-2**。
5. 搭車不排隊：臉對 shade 顏色有反應而身體那條支路飽和 —— 等 R20-2 那張表自己說它們是不是同一族
   （臉的細節法線已經是家族③ ⇒ 若臉不歪而身體歪，那張表就是它自己的證據）。
