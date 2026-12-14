# KK 卡相容：要使用者決定的事（2026-12-12 夜）

> **2026-12-14 更新**：使用者對 c07 那個修法說了「落下去」。它**做完了，而且是關著的**——
> 開著的時候畫面一個像素都不動（量過），原因已經縮到一格：那個 overlay 沒有被畫。見四之三之一。
> 這一份其餘的狀態不變。

這一份是給**使用者讀的**，不是流水帳。證據與過程在
[`Docs/KK_CARD_COMPAT_PLAN_20261203.md`](KK_CARD_COMPAT_PLAN_20261203.md) 與
[`Docs/A_KK_CARD_COMPAT_READINGS_20261208.md`](A_KK_CARD_COMPAT_READINGS_20261208.md)（A 線 adds、B 線 add.238–290）。

**沒有任何一條落地。** 產品外觀一行未改，等這一份的答覆。

量測的對象是 12 張參考卡 c01–c12（`F:\OpenKoikatsu\Saved\KKCompatCards\`），
參考安裝是 `F:\Koikatsu\Koikatsu1\Koikatu`（KK）。

---

## 一、要你答的一個產品問題

### A1　KK 卡要不要用它自己來源遊戲的眼睛約定？

一張 KK 卡在我們這裡是用 **KKS 的頭部資源與 KKS 的眼睛 shader 約定**畫出來的。
今晚量到的幾件事都掛在這個選擇上，而它不是一個 bug——**它是一個沒有人決定過的預設**。

- 範圍：整條 KK 卡相容線，不只眼睛。
- 不答它的後果：下面 B1 的修法要往哪邊修（跟 KK 還是跟 KKS）沒有基準。
- 旁支（同一個問題的小版本）：**眨眼／視線的預設值目前是 0**。
  原作同一張卡在它自己的預設視線下，眼睛開度是 67；我們是 92。
  **兩邊的公式逐位相符**（誤差 1e−7，12 張卡全部），差的只有那個預設視線。
  所以這 25 點**不是缺陷**，是這個預設的後果。

---

## 二、三個 bug（不是選擇，是壞了）

### B1　眼睛的高光不跟著視線走 ✅ 機制與劑量都量過

- **症狀**：原作的眼睛高光會隨視線移動，我們的釘死在原處。
- **機制**：每幀的視線只寫給主貼圖
  （`KKPreviewActor.cpp:10727` 寫 `_MainTex_ST` 與它的 `_MainTex_ST__A`），
  **高光那兩層的 ST 與它的 `__A` 從來不被寫**。
  四分量參數在 `KKRuntimeSharedMaterial.cpp:499` 被拆成「RGB 向量 ＋ 一個獨立 scalar `<名>__A`」，
  而那個 scalar 沒有人寫。
- **劑量（實測，c08）**：x 偏 ∓4.4 px → **0.0 / +0.1 / +0.2**；
  y 偏 **−9.5 / −9.0 列 → +0.3 列**（四個 blob 全部）。
  對照臂（只寫向量、`__A` 留 0）重現 −9.5 / −9.0。
- **範圍（兩條獨立路徑同一個答案）**：
  畫面上 **ForgeEye（c08）與 KKUTSEye（c12）兩支不同 shader 都有同一個缺口**；
  碼上是**所有 `eye_draw` 為真的部件**，與卡片、與 shader 無關。
- **修法形狀**：凡每幀寫 `_MainTex_ST` 的地方，把同一個視線 ST（**含 `__A`**）一併寫給
  `_overtex1_ST` / `_overtex2_ST`。
- **未驗**：**修法本身**。今晚是用手動常數復現機制，那證明「那個值在那個視線下對」，
  不證明「它會自己跟著變」。驗收條件已寫好：
  兩個視線，第二個的預期 Δy ≥ 10 列且與第一個反號，預期值跑之前寫下來，
  並帶「高光減主貼圖錨」的不變量。

### B2　~~mod 的高光 id 查不到時，轉換**靜默回傳別的一列**~~　**← 已撤回（見 B2 之一）**

- **症狀**：卡片指名的高光 mod 不在場時，我們不是「沒有高光」，而是**畫了一張別的高光**。
  - c01（id 1773）→ 一張 **down** 貼圖被配到 **up** 槽
  - c07（id 1788）→ 來自 `chara/_kero/CMS_NT_00.unity3d`，**一個與高光無關的 bundle**
  - 第二層（id 1919）→ 貼圖名是字面的 **`"none"`**，而守衛只擋空字串與 `"0"`
    （`head_body.rs:40`）⇒ 擋不住它 ⇒ 照樣產出一張 9016 B 的預設貼圖
- **哪一邊錯**：**我們**。同一個輸入下讀卡器什麼都不畫（與原作一致），**是 CLI 解錯了**。
- **為什麼它比看起來重**：CLI 這一側的產物是 **OK 卡** ⇒
  **那張錯的高光會被錄進卡內 pack，永久地**。顯示的錯隨程式修好自動消失，錄進卡裡的錯不會。
- **未答**：那張錯的貼圖**進不進 pack**（要在缺那個 mod 的安裝上轉一張卡再讀 pack；
  判別子是「它是哪一張」，不是「它空不空」）。
- **範圍未定**：`face_detail_entry` 還被哪些欄位呼叫（眉毛、睫毛、痣、眼白都可能走它）
  ——**那個呼叫點清單就是這一條真正的範圍**。
- 這條與下面 B3、與 `unwrap_or` 那個掃描是**同一個病的三層**：
  欄位缺席補預設／id 查不到換一列／哨兵值漏列。
  專案的硬規矩是「缺的就是錯」⇒ **一個查不到應該是一個錯誤，不是一個看起來合理的替代品**。

### B2 之一　撤回 B2：那一列是**對的**，而它的內容就是那樣（2026-12-12 深夜，協調者自己量的）

我用 `OK_DIAG=1` 把 c01 的 `--oklib card` 轉換跑了一遍（CLI，無 slot），而那條路自己印出來：

```
catalog resolve cat=410 id=1773 guid=moderchan.CharamakerSupportMOD slot=1773 local=100061552 -> row id=1773
catalog texture cat=410 id=1773 key=EyeHiUpTex  -> row id=1773 name=タイプ１４（下） ab=chara/mt_eye_hi_down_00.unity3d
catalog resolve cat=411 id=1919 guid=moderchan.CharamakerSupportMOD slot=1919 local=100061538 -> row id=1919
catalog texture cat=411 id=1919 key=EyeHiDownTex -> row id=1919 name=なし          ab=chara/_kero/CMS_NT_00.unity3d
```

- **解析是對的**：卡片指名的 GUID 找到了，而拿到的是 **id=1773 那一列本身**，不是別的一列。
- **而那一列自己的名字就是「タイプ１４（下）」**（type 14 **下**），bundle 就是 `mt_eye_hi_down_00` ⇒
  「一張 down 貼圖進了 up 槽」**是那個 mod 自己寫的**，不是我們挑錯。
- **而 `"none"` 也不是一個我們漏擋的哨兵**：cat 411 id 1919 那一列的名字是 **「なし」**（＝「無」），
  資產是 `_kero/CMS_NT_00`（那個 mod 自己的佔位 bundle）⇒ **我們忠實地用了它。**
- ⇒ **為什麼兩側不同**：那個 mod（`moderchan.CharamakerSupportMOD`）**在基礎庫裡有，而參考安裝沒有**
  ⇒ 原作畫不出來，我們畫得出來 ⇒ **那是第五節那條交集規矩，而這是它今晚第三次咬人。**

> 我把一行診斷輸出裡「看起來不對的貼圖檔名」升級成「一個最高嚴重度的 bug，而且會永久烘進卡裡」，
> **而我沒有先問那一列自己怎麼稱呼它自己**。
> ⇒ **一個「我們拿到的東西看起來不對」的判斷，要先讀那個來源自己怎麼稱呼它**——
> 而一個貼圖檔名裡的 `hi_d` 不說明它被放錯槽，**那個 mod 自己的列名才說**。

**還開著的**（這一撤之後剩下的）：那個 up 槽拿到一張 down 貼圖，是那個 mod 的設計、那張卡的選擇，
還是那個 mod 的列寫錯——**未答，而它不是我們的缺陷**。

### B3　~~`"none"` 這類哨兵值漏擋~~　**← 一併撤回：那是列名「なし」，我們沒有漏擋**

- `head_body.rs:40` 的守衛是一個「幾個已知空值」的清單（`is_empty()`、`== "0"`），
  **而它的完整性沒有被任何東西保證**。
- **未答**：KK 的反編譯裡那個欄位在「沒有」時寫的是什麼。
  若原作也寫 `"none"` ⇒ 那是一個約定而我們漏讀了（一行修法）；
  若原作寫空字串 ⇒ 那個 `"none"` 是某個 mod 自己寫的 ⇒ 守衛要擋的是一整類自訂哨兵。

---

## 三、具名但不落地（含啞彈）

| 項 | 狀態 |
|---|---|
| 三個頭部常數（Up 0 / Down 0.33 / Side 0.17） | 證據完整、12 張卡全部相符，**但在這 12 顆頭上劑量為零** ⇒ 一個啞彈。未測的頭上範圍不明。**不落地。** |
| `hlUpOffsetY = 0.1 − 0.2·hlUpY` 原作**不 clamp** | 我們 `head_body.rs:27` 的 `lerp` 會 clamp。在這 12 張上**看不見**（每一張超出範圍的卡，它的高光貼圖都是 null）。參考安裝有 SliderUnlocker。 |
| `_rotation` 修法 | 八個部位完整、4/4 逐位相符。**未落地。** |
| 我方虹膜邊緣無部分覆蓋（`bake_iris` AlphaToMask 門檻） | 原作 c07 有 436 個部分 texel，我們 0 個。症狀＝鋸齒邊，**未量**。c07 那個洞的中間組（421／365 px）已歸因為黑區邊緣的 AA 混色，**而它與這 436 的接近未被分開過**——要量這一格時那是現成的起點。 |
| `_WorldSpaceLightPos0` 的 w 沒有被寫（5 處） | 72 支 program 裡只有 `KoikanoNoseProgram.inl:17` 用到 `cb2[0].w` ⇒ 從「可能遠大於虹膜」降成**一處潛伏，範圍＝ `KoikanoNose`**。它在人群／H 場景跑不跑到**未驗**。 |
| 「寫了向量而忘了 `__A`」這個形狀的影響面 | **71 處裡的 11 處**未配對，**另有 21 處（名字是算出來的）結構上掃不到**。那 21 處需要一個執行期印出實際寫過的參數名的器具。 |
| c08 殘差 | 每眼約 30 px（約 0.6% 遮罩），與眼別無關，接近器具噪聲 ⇒ **以精度陳述結案**。重開條件：一個能分辨 10 luma 以下差異的對位與指標。 |
| ~~**重烘共用材質會「造出」一個新缺陷**~~ | **撤回（2026-12-12 深夜，我自己核的一行）**：`KKRuntimeSharedMaterial.cpp:784` 的 translucent 清單裡**有 `EKKRuntimeMaterialRecipe::ForgeEye`** ⇒ 現在的碼與已烘好的 asset **一致**（兩邊都 Translucent）⇒ **沒有重烘的危害，`:297` 那個 alpha ← 1 的改寫對 ForgeEye 從來不適用**。<br>我是把另一條線「ForgeEye 不在 `:784` 的範圍」這句話寫進來的，**而核它只要一行，而那一行在我自己的樹裡**。⇒ **凡一個他人給的碼上事實要寫進交付物，而它只要一行就能自己核，就自己核——而那一行比任何一次更正便宜。** |

---

## 四、今晚結案的（不需要你答，列出來是為了讓上面那些可以被引用）

- **眼皮開度那一格**：不是缺陷（見 A1 旁支）。
- **c07 的「洞」**：門檻 30 下 n1564／1174 ⇒ **70% 是未裁的透明 texel**（虹膜網格的下緣取到
  alpha ＝ 0，而我們沒有裁掉），亮組是門檻假影。
  同一個機制預測 **c08 沒有洞** ✓（而那是一個既存的事實）。
  **這一格不是閉合的**（2026-12-12 深夜更正，見下）。
- **`Material_N` 的落點條件**（這一格原本是「推的」，2026-12-13 自己從碼上讀過）：它是
  `KKPreviewActor.cpp:1352` 的 `MakePartMaterial` 在 `ShaderKind` 9／8／2／11／20 那幾支都不命中
  （`Shadow->NativeItem` 等不存在）時，落到 `:1372` `NewObject<UMaterial>` 臨時建的那一個。
- **c08 徽章 `emblemeId` 的原始數值**：**已知而刻意不追**。`properties` 那條路不帶它
  （`clothes.parts.*` 只有 `colorInfo`／`hideOpt`／`sleevesType`），`cat 431` 走的是 targets 那條
  ⇒ 要數值得走編輯器／MCP 或加探針。裁定：**一個非差異不值得一個新器具**；
  **條件**：那一格若後來變成一個真的差異，這個未量就要補。
- 三個被殺掉的候選：`flip_png_v`、`texcoord_st`／rotation／`offsets[layer]`、虹膜縮放
  （c07 兩側 pre-fold 縮放 **x 逐位相符、y 差 1.4e−6**，而第二條獨立路徑同一個答案）。
- 一個對位偽影：舊工具用「髮頂整數列差」對位，實際整臉差 −36.7 而用了 −38 ⇒
  它造出過一個「只在眼睛區」的差異，而那個差異**不存在**。新工具帶反面測試（擋下自己兩版）。

---

### 四之一、一個更正，以及它的教訓（2026-12-12 深夜）

上面 c07 那一條我原本寫成「數值閉合」。**那寫早了**：當時有一個會檢驗它的量還在路上，
**而那個量是我自己派的**。它回來的結果落在我預寫的第四支（雙峰）：

| 眼 | 中間組 n | 距最近黑像素 ≤3.5 px | > 10 px |
|---|---|---|---|
| R02 | 421 | **306（73%，一個環）** | 42 |
| L02 | 365 | 186（51%） | **135（37%，一個分開的區域）** |

- **環**：寬 1.6／1.9 px，而黑區周長 260／196 px ⇒ 幾何檢驗（環寬 × 周長 ≈ 中間組）對上。
  但它是 **AA 混色**還是**我們那個硬 alpha 邊**，**沒有被分開過**（那要 UV→畫面的 Jacobian）。
- **L02 那 135 px**：在黑區的框內、不碰任何黑像素，**我們畫灰 125 而原作是眼白 201** ⇒
  既不是環，也不是「透明 texel 被畫成黑」（那會是 ≈0）⇒ **成因未知，一個新格子。**

⇒ 所以 c07 現在是：**黑區（約 70%）已解釋｜環：候選｜L02 那 135 px：未解**。

> **一個交付物不要寫進任何「結案」，只要有一個會檢驗它的量還在路上**——
> 而一份決策包的價值在於它的狀態可以被信任，**而一個一小時內就翻掉的「已結案」，
> 比一個誠實的「未決」傷害更大**。

## 四之三、c07 的黑新月：**成因已定**（2026-12-13 凌晨，這是這一夜唯一一個走到底的因果）

**症狀**：c07 的虹膜下緣有一片不透明的純黑新月（R02 約 1140 px、L02 約 820 px），原作同一張卡沒有。

**成因**：那圈黑是**貼圖自己的**——`cf_Ohitomi_*` 的虹膜貼圖在盤緣外有一圈完全不透明（alpha 到 255）而 RGB ＝ 0 的環（頂段第 136–159 列、底段第 344–367 列）。兩側的網格**都取樣到它**（原作第 149–441 列、我方第 155–446.7 列，差約 6 列），所以**原作也在畫它**——**而原作的眼白網格用深度把它遮掉了，我方沒有**。

**判它的那組臂**（原作那一側，四個 arm 加一個交叉格）：

| 原作隱掉 | 新月那些像素的平均（R02／L02） | < 30 的像素 |
|---|---|---|
| 什麼都不隱 | 232.9／234.4 | 0 |
| 虹膜 | 233.4／234.6 | 0 |
| 眼線 | 232.9／234.4 | 0 |
| **眼白** | **10.7／10.6** | **692／416** |
| **眼白＋虹膜** | **233.4／234.6** | **0** |

⇒ 隱白則黑出現、**連虹膜一起隱則黑消失** ⇒ 那個黑是原作虹膜的環，而眼白蓋着它。而眼白先畫（queue 2901 < 2902）⇒ **不是混合次序，是深度**：眼白在前面且寫深度，凹進去的虹膜在眼白開口之外過不了深度測試。而我方的虹膜與眼白 asset **都帶 `bDisableDepthTest`** ⇒ 什麼都不遮。

**修法（會改外觀，所以沒有落地，留給使用者決定）**：讓虹膜被眼白遮住（深度測試，或一個等價的遮罩）。
**而它有一個限制，但那個限制是可繞的**：「透過頭髮看見眼睛」那個功能靠 `PrepareForegroundMaterial.cpp:93` 的 `bDisableDepthTest=true`（我核過）——**但 `:85-88` 那段自己就在 shader 裡做深度比較**（`open=Pixel<=Depth.x+0.05`，另有 `Occ` ＝ 不含前髮的身體深度）⇒ **所以「眼白的遮擋」可以加進同一個 `shown` 項，不必把硬體深度測試打開。**

**而它同時解釋了幾個舊讀數**：位元組（fnv 逐位元相符）、每層 mip、綁定與 UV 全部正確；取樣到的 alpha ≈ 1 是**真的**（那圈環真的不透明）；那個 V 劑量讓新月**變大**（透明的超出從 85 列縮到 8 列，而環的投影滑向網格下緣）；而隱掉**我方**的眼白什麼都不變（我方從來沒遮過）。

**那個「開口」不是一張遮罩，是幾何**（2026-12-13 補，量自我方自己的匯出）：我方眼白的貼圖**整張不透明**（512×512 全部 alpha 255，一個 0 都沒有）⇒ 所以沒有任何貼圖側的開口形狀可抄。而眼白與虹膜的深度是一個碗：虹膜的 z 隨半徑遞減（0.04034 → 0.04017 → **0.03947**），而眼白的平均 z ＝ **0.0402** ⇒ **虹膜的外緣比眼白的面凹進去約 0.7–0.9 mm，而中心幾乎與它重合**。

⇒ **所以修法的餘量只有 0.7–0.9 mm，而 `_Fg` 現有那個深度比較的容差是 `+0.05` cm ＝ 0.5 mm**（`PrepareForegroundMaterial.cpp:85`）⇒ **兩者只差 1.4–1.8 倍** ⇒ 走那條路要先確認那個容差在這個尺度上夠用，**而「眼白當遮擋」不能用一張貼圖遮罩代替：那個資訊只在深度裡。**

### 四之三之一、這個修法**做了，而且它現在是關著的**（2026-12-14，使用者說「落下去」之後）

使用者批准落地，所以我把它做完了——**而做完之後量到的事，使它不能以開著的狀態落地**。

**做了什麼**（三處，都在這棵樹）：
1. `Tools/GpuPoseAudit` 既有的 `PrepareForgeAlphaDepthMaterial` 加 `-SourceName` 已經支援任何 parent，
   所以**不必改那支工具**：`Tools/prepare_face_materials.lua` 多跑五個眼白家族 ×（本體、`_Flat`）
   ⇒ `M_*EyeWhite*_Depth` 十個，三個根各一份。**既有的 parent 一個都沒有重烘**（工具自己會「kept」）。
2. `KKRuntimeSharedMaterial.{h,cpp}`：`ok.EyeWhiteDepth`（`OK_EYE_WHITE_DEPTH` 設起始值）、
   泛用的 `OKLoadRuntimeDepthParent(Root, <parent>_Depth)`、以及**兩個開關分家**
   （眼白的 pass 與 main_alpha 的 pass 共用同一個登錄表，但各自的 cvar 只切自己那一類，
   否則 `ok.ForgeAlphaDepth 0` 會把眼白的也拔掉，一個開關的對照會量到另一個）。
3. `KKPreviewRuntimeMaterials.inl`：眼白的部件掛上 `<它自己畫的那個 parent>_Depth`。

**三件量到的事**（c07，讀卡器，`ok.ShotPreview` 的臉部機位，兩趟各自的行程）：

| 臂 | 相對基準變了幾個像素 |
|---|---|
| `ok.EyeWhiteDepth` 0 → 1 | **0** |
| 同上，再加 `OK_FORGE_ALPHA_DEPTH_ONLY=1`（**只畫 overlay、不畫本體**） | **0** |
| `OK_EYE_SORT_REVERSE=1`（把眼白畫在虹膜之後） | **5,995**，最差格子正在眼睛上 |

- 第三行是**正面證據**：我方的眼白網格**確實蓋得住**那片黑新月 ⇒ 「用深度遮」這條路的前提成立。
- 前兩行是**它為什麼還不是修法**：pass 建了、登錄了、也**真的掛上了那 12 個部件**
  （`ok.EyeWhiteDepth 0` 印 `12 part overlays switched`），但**連「只畫 overlay」都改不了一個像素**
  ⇒ **那個 overlay 根本沒有被畫** ⇒ 深度從來沒進過緩衝區。
  **而那一格當晚就答出來了**：**engine 的 overlay 材質永遠不給深度。**
  `SkeletalMeshSceneProxy.cpp:837` 把 overlay 的 batch 標成 `bOverlayMaterial=true`＋`CastShadow=false`
  ——那是一個「裝飾」，不是遮擋物；而專案自己的 `KKStreamMeshProxy.cpp:508` **刻意不設**那個旗標，
  所以同一個機制在**程序網格**的部件（main_alpha 的衣服）上是一個普通的 draw、寫得了深度，
  而眼睛的部件是 **poseable／skeletal**，走引擎那條 ⇒ 顏色畫得出來、深度進不去。
  三個臂把它釘死：把 pass 換成引擎預設灰材質 ⇒ 眼睛區 **657 px 變了**（overlay 真的在畫）；
  新加的診斷 **96 筆掛上、0 筆被丟掉**（不是被 `OKOverlayToDraw` 擋掉）；最後是引擎那兩行碼。
  ⇒ **修法形狀改了**：`_Depth` 材質要變成一個**真的 draw**（眼白多一個自己的 component 或多一個 section），
  而**那還沒做**。**起點（省下一次摸索）**：每個部件**本來就有兩個 component**——診斷印出的
  `Skel_N`（`KKRuntimePoseableMeshComponent`，compute 蒙皮）與 `Mouth_N`（`KKRuntimeSkeletalMeshComponent`），
  而 `KKPreviewActor.cpp:859 HideComputeSkel` 就是把其中一個藏起來的那段
  （`SetRenderInMainPass(false)`／`SetRenderInDepthPass(false)`＋一個 Hidden 材質）⇒
  **「多一個會寫深度的跟隨 component」在這棵樹裡已經有現成的形狀**，不必從零做。下面這個候選已經被上面那三個臂否決，留著是為了不要有人再撿：`KKStreamMeshProxy.cpp:717` 說**每個部件的 component
  都帶 `bUseAnimatedStreams`** ⇒ 它們**是**走 `FKKStreamSceneProxy`、而那支 proxy **會**畫 overlay，
  所以不是「proxy 不畫」。剩下的候選是 `OKOverlayToDraw` 的條件本身：它要求**部件的 material(0)
  正好是 pass 登錄時的那一個**，而眼睛的部件載入後還會被換材質（視線／眨眼會 `SetMaterial`）
  ⇒ 一換就不相等、overlay 被丟掉。**這是候選不是結論**，證實它只要一行診斷
  （把 material(0) 與登錄鍵一起印出來）。
- ⇒ 所以 `ok.EyeWhiteDepth` **預設 0**：開著只多十二個不畫的 overlay，而畫面一個像素都不欠。
  **產品外觀與落地前逐像素相同（量過，不是推的）。**
- 一路上另外兩件事，寫下來省下一輪：`_Fg` 那一支**不能**做成 masked 的深度 pass
  （它自己讀 scene depth，而 opaque pass 的材質不准讀 ⇒ 編不過），所以 pass 取的是**去掉 `_Fg`、保留 `_Flat`**
  的那一個——`_Fg` 只改發什麼色，不動頂點；`_Flat` 會動。而讀卡器裡**每一個頭部部件都走 `_Flat`**
  （`OKRuntimeFlatFaceParent` 對讀卡器是 live 的，即使強度 0）⇒ 第一版那個 `!Flat` 的條件讓整條分支一次都沒跑到。

**還沒讀的**：原作那個眼白的開口形狀由什麼決定（它是一個 mod shader，`xukmi/MainAlphaPlus`）——不過依上面這一段，它大概也不在貼圖裡。

**而這個修法影響幾張卡——要三件事同時成立**（這一段是給決定用的，不是給結案用的）：①貼圖**底段**那圈環是黑的；②網格超出那個盤；③下眼瞼沒蓋住它。十二張裡**只有 c07 已知三件都成立**。量過的另兩張：

| 卡 | 不透明的列 | 頂環 | 底環 |
|---|---|---|---|
| c07 | 143–362 | 1227/1227 黑 | **1152/1152 黑** |
| c08 | 97–401 | 931/931 黑 | **0/903，不是黑的** |
| c12 | 121–381 | 0/976 | 0/980（沒有黑環） |

⇒ **c08 的網格也超出**（83–407 對盤 97–401，兩端各超 14／6 列）——所以它不是「沒超出」，**是它底段那一圈是虹膜色而不是黑**；而它那圈**頂環**是黑的，若同樣沒被遮，位置在虹膜上緣、上眼瞼底下，**所以是「看不見」而不是「沒發生」**。而 c12 沒有黑環 ⇒ 不管超出多少都不會有黑洞（它本來就是一個無力的樣本）。
⇒ **所以這個成因是在一張卡上建立、在兩張卡上沒有被推翻，而不是在三張卡上確認的。** 而 c08 那 0.6–0.8% 的殘差**與「同一個機制的淺色版」相容**（未分離）——那是 c08 那一格的重開鉤子。

> **方法上，這一格的價值在那個交叉格**：「隱白 ⇒ 黑出現」只證明白蓋着某個東西，**而「隱白＋虹膜 ⇒ 黑消失」才指認那個東西是誰** ⇒ **凡要證明「甲遮着乙」，不是兩個 arm，是四個：空白、隱甲、隱乙、隱甲又隱乙——而那個交叉格是唯一能把「誰在畫」與「誰在遮」分開的一格。**

### 四之三之二、「原作巩膜那个开口」：**没有开口这个东西**，前提要收回（2026-12-14，只读研究，e-dreamui）

协调者问的是三问：那个开口是**几何**还是**着色**；出处在哪；我方对应的是哪一层。
**答案是「两者都不是」——「开口」这个词本身要收回**，而三问仍然都有答案。

#### ①②：原作巩膜在**整个 quad** 上写深度，虹膜还看得见靠的是 `LEqual` ＋ 0.7–0.9 mm 的凹陷

| 读数 | 出处 |
|---|---|
| `xukmi/MainAlphaPlus` 三个 pass：FORWARD 的 **zWrite 由材质的 `_AlphaOptionZWrite` 驱动**、zTest **4（LEqual）** | [`XUKMI_MAINALPHAPLUS_PLAN_20261212.md:1715-1718`](XUKMI_MAINALPHAPLUS_PLAN_20261212.md)（shader 不在 `kk_decomp` 里，是 mod shader，只能从 shader 自己读，`:1712`） |
| `_AlphaMask` 是 null ⇒ **clip 分支不触发** ⇒ 一个不被 clip 又写深度的 pass **在它整个 quad 上写深度** | 同上 `:1736-1740` |
| 三个 pass **都没有 stencil、都没有 `ColorMask 0`**（colMask 15、comp=Always、pass=Keep） | 同上 `:1763-1771` |
| 虹膜的 z 随半径 0.04034 → 0.03947，眼白面平均 0.0402 ⇒ **外缘比眼白凹进去 0.7–0.9 mm，中心几乎重合** | 本文件四之三 `:192` |

⇒ **把这四条摆在一起，机制就齐了，不需要任何开口**：巩膜在整片上写深度，而 `ZTest LEqual` 之下
**虹膜中心的 z 与眼白相等 ⇒ 过得了；外缘凹进去 ⇒ 过不了**。所以原作遮掉的**只有那一圈外缘**
（连同它取样到的那圈不透明黑环），虹膜本体照画。

**而「不是几何」这一侧我这一轮有一个独立的反证**：我方与原作读的是**同一份巩膜网格**（我们从同一个
bundle 转出），把它拿来写深度之后，c07 **虹膜右上角被吃掉一块黑楔形**（`b65299c5c`：`changed_px` 5,820，
原尺寸裁图 `Saved/Tests/EyeWhiteDepthDraw/c07_lefteye_stack.png`）⇒ **那张网格没有洞**；
有洞的话它写深度盖不到虹膜中央。

#### ③：我方对应的层是**两处**，而缺的那一样不是一支 shader

1. **recipe 的 blend**：`ForgeEyeWhiteLod` 在 `Translucent` 名单里（`KKRuntimeSharedMaterial.cpp:784`）
   ⇒ `BLEND_AlphaComposite` ⇒ UE 的半透明材质不写深度（`XUKMI_MAINALPHAPLUS_PLAN_20261212.md:1744-1746`）。
   这是「我们为什么一开始什么都不遮」的那一层。
2. **`_Depth` 母材质的 `OpacityMask`**：接的是 program alpha（`PrepareAlphaDepthMaterial.cpp:54-56`），
   而 c07 眼白那张 `_MainTex` **整张 a = 1.0**（262,144 px 实测，[`A_KK_CARD_COMPAT_READINGS_20261208.md:132`](A_KK_CARD_COMPAT_READINGS_20261208.md)）
   ⇒ **那个 mask 等于没有，它也在整个 quad 上写深度——和原作一样。**

⇒ **所以我方与原作在「遮多少」上并没有差别，差别在「深度写在哪个 z 上」。**
这也是为什么沿轴偏移治不了它：偏移是整片平移，而症状是**形状**不对
（A 线 50 mm 正控量到形狀往侧边滑，`594240776`，与此相容）。

#### 下一格：两个可量的嫌疑（**不是候选清单，是两条有验法的**）

**(a) 深度孪生没有 morph。** `UpdateFollowerComponent` 只搬骨头
（`Engine/Private/Components/SkinnedMeshComponent.cpp:1884`），morph 权重是每个 component 自己的
⇒ `LeaderPoseComponent` 指向 `Mouth_N` **不会**把它的 blend shape 带过去，而眼白的 morph 不少
（`cf_Ohitomi_R` shapes=27、max_delta 0.037 m，2026-12-02 实测）。表情把眼白推移多少，孪生的深度就差多少。
**验法**：把孪生的 morph 权重与 `Mouth_N` 同步（或两边都把所有 morph 归零）再比 on/off；
楔形消失或换形状 ⇒ 坐实。

**(b) `_Fg` 到底动不动顶点。** pass 取的是「去掉 `_Fg`、保留 `_Flat`」的那个母材质
（`KKPreviewRuntimeMaterials.inl:291-297`），前提是「`_Fg` 只改发什么色、不动顶点」——
**那一句写在注解里，没有量过**。**验法**：同一个部件分别用 `_Flat` 与 `_Fg_Flat` 算出顶点位置比一次。

**没答出来的一问**：c07 的 `cf_m_sirome_00` 上 `_AlphaOptionZWrite` 实际是多少。
它在材质与 manifest XML 两处都不存在（`A_KK_CARD_COMPAT_READINGS_20261208.md:145`）⇒ 生效的是
**shader 资产自己的属性预设，而我们这一侧没有读那一层**。缺的是一趟能读出 shader 资产属性预设的 dump。
**而这一问不挡下一格**：上面的机制在 `_AlphaOptionZWrite=1` 之下成立，而「原作确实在遮」已由
四之三那组臂直接量到（隐眼白则黑出现、连虹膜一起隐则黑消失）。

### 四之三之三、眼眶那一大片黑：**是上眼线那张 8×8 不透明黑贴图，和深度无关**（2026-12-14，只读，e-dreamui）

使用者点名「眼框的黑色 mask 要修正」之后查的。**结论：那片黑不是排序、不是深度、不是巩膜，
是上眼线部件的 `_MainTex` 解析成了一张 8×8、整张不透明的黑贴图，而我们的 program 把它涂满整片眼睑。**

> **【同日更正，先读这一段再读下面】** 下面那张表量的是**离线 CLI 导出的部件贴图档**，
> **不是读卡器实际绑上去的 `_MainTex`**（我当时的措辞「我方解析到的 `_MainTex`」**overclaim 了**）。
> A 线後来在读卡器里加了 `OK_HDET_TEX` 把真的那张倒出来（`cc12c4b64`）：
> **c07 `cf_O_eyeline` 是 11457 B／512×512、一条正确的细弯睫毛，alpha 95.1% 全透明、4.4% 不透明、均值 11.9**
> （c09 26029 B、c01 28974 B，都 512×512）⇒ **读卡器那一侧贴图拿到了、形狀也是对的。**
> ⇒ 所以「那片黑＝贴图解析成 8×8」这个归因**对读卡器不成立**，连同它推出的那条
> `3408 return null` → `SetTexture(null)` → `deftex=white` 的链（那仍然是「mod 真的没装」时的行为，
> 但这两张卡不是那个情形：mod 装着、贴图也解到了）。**问题整个在 UE 侧**：
> 一张 95% 全透明的睫毛图，为什么画出来是一整片不透明黑。
>
> **而下面那张表自己变成了一个没人解释的读数，别把它当噪音**：
> **同一张卡、同一个部件，离线 CLI 导出的是 8×8／整张 A=255／RGB 全 0（c07 与 c09 逐字节相同），
> 而读卡器拿到的是 512×512／95% 透明的真睫毛。** 两条路**解出不同的东西**——
> 这一问**答不出，缺的是**：CLI 那一侧 `head_cf_O_eyeline.png` 是从哪个材质槽／哪个属性写出来的
> （它可能根本不是 `materials[0]._MainTex`），以及那张 8×8 是不是某个导出预设。
> **它要紧，因为 OK 卡与烘焙走的是 CLI 那一侧**（若那里真的拿 8×8 不透明黑，产品里会带着它）。

#### 读数（两张卡各一趟离线 CLI，`ok-extract F:/Koikatsu/Koikatsu1/Koikatu <out> c07|c09.png`）

| 部件 | 我方解析到的 `_MainTex` | alpha |
|---|---|---|
| **`cf_O_eyeline`（上眼线）** | **8×8**，c07 与 c09 **逐字节相同**（SHA256 `D3144CC6…`，而且是 c07 整个输出里唯一一个 145 B 的 png） | **A=255 100%，RGB 全 0** |
| `cf_O_eyeline_kage`（眼线阴影） | **没有贴图**（manifest 里这个部件没有 `texture` 键） | — |
| `cf_O_eyeline_low`（下眼线） | c07 **16×16**／c09 **512×512** | c07 **A=0 100%**；c09 **A=0 97.1%**、mid 2.8% |
| `cf_O_mayuge`（眉毛） | 512×512 | **A=0 98.3%**、A=255 0.9% |
| `cf_Ohitomi_L`（眼白） | 512×512 | **A=255 100%**（独立复核四之三那个 262,144 px 的读数） |
| `cf_Ohitomi_L02`（虹膜） | 512×512 | A=0 86.0%、A=255 13.8% |

⇒ **这一族的形状本来就在贴图的 alpha 里**——眉毛 98.3% 透明、c09 的下眼线 97.1% 透明就是**自带的对照**；
**而上眼线这张是 8×8、整张不透明、整张黑。**

我方 `ForgeEyeWhiteLod`（`toon_eyew_lod0`）的输出 alpha ＝ `_MainTex.a`、`_Color` 只读 `.rgb`
（[`A_KK_CARD_COMPAT_READINGS_20261208.md:130`](A_KK_CARD_COMPAT_READINGS_20261208.md)），
而上眼线那个槽吃的 tint 是 `card.eyelineColor`，c07 上是 **`[0,0,0,1]` 黑**（同上 `:1624`；
**出现这个部件的正是 c07 与 c09 两张**）⇒ **整片上眼睑的 sheet 被涂成不透明黑。**

#### 原作那一侧凭什么是淡的（出处）

`kks_decomp/Assembly-CSharp/ChaControl.cs:4040-4046`——**一个 renderer 上两个材质**：
`materials[0]` ← `EyelineUpTex`（眼线笔画）、`materials[1]` ← `EyelineShadowTex`（眼睑阴影），
**两个都绑到 `ChaShader._MainTex`**，资产名带 `addStr = "_{headId}"` 后缀（`:4041-4043`）；
`_Color` ＝ `fileFace.eyelineColor`（`:4054`），而那个颜色在捏人 UI 上**不带 alpha**
（`ChaCustom/CvsEye01.cs:280` 的 `_useAlpha: false`）。

⇒ **原作那一层的「淡」是 `_MainTex` 的 alpha 决定的，不是 `_Color`、也不是 clip**；`_Color` 只上色。
⇒ 所以这件事的性质是**贴图解析**，不是着色链，也不是 recipe。

#### 给 A 线藏臂的预测（直接可证伪）

* 藏掉 **`cf_O_eyeline`** ⇒ **整片黑消失**（c07 与 c09 都该如此）；
* 藏掉 `cf_O_eyeline_kage`（没贴图）与 c07 的 `cf_O_eyeline_low`（整张 A=0）⇒ **画面不动**。
* **若藏掉 `cf_O_eyeline` 之后黑还在，这个成因就是错的**，回到巩膜那一侧。

#### 答不出的那一问（明写缺什么）

那张 8×8 到底是**真的资产**，还是**查不到时的退化值**。两张卡逐字节相同、又是 c07 输出里唯一的 145 B png
⇒ **像**同一个退化值，**而我没有证据**。缺的是一次比对：上眼线那一行
（c07 cat 412 id 1899、c09 id 9986，`A_KK_CARD_COMPAT_READINGS_20261208.md:1572-1573`）的
`EyelineUpTex` 资产名（含 `_{headId}` 后缀）**对上**我方实际去查的那个名字——一行解析日志就够，这一轮没有。

### 四之三之四、原作遇到解不到的贴图 id 时怎么办：**它不检查，照样把 `null` 设上去**（2026-12-14，只读，e-dreamui）

这一节直接决定护栏怎么写，所以每一句都带出处。**而第一句就推翻了那个最顺手的写法。**

#### ① 那条路径，具体到行（`kks_decomp/Assembly-CSharp/ChaControl.cs`）

```
3377  GetTexture(type, id, assetBundleKey, assetKey, addStr)
3379    listInfo = lstCtrl.GetListInfo(type, id)
3380    if (listInfo != null) { … LoadAsset … return texture2D; }   // 载不到时 texture2D 仍是 null（:3406）
3408    return null;                                                 // ← id 不在清单里（＝ mod 没装）就是这一支
3368  ChangeTexture(mat, …)
3372    Texture2D texture = GetTexture(…);
3373    mat.SetTexture(propertyID, texture);                          // ← 无条件设，null 也设
```

⇒ **既不是「留原贴图」、也不是「跳过这个 renderer」、也不是「给一张 white」**：
它把 `_MainTex` **设成 `null`**。而 `ChangeSettingEyelineUp`（`:4026-4047`）**没有任何按 id 开关 renderer 的判断**
（它只检查 `rendEyelineUp` 是否为空、材质数是否 ≥2）⇒ **原作在缺图时照画这一层。**

#### ② 那么 `null` 之後采样到什么：**`white`，而这一条也有出处**

Unity 对未指派的贴图属性采样的是 **shader 宣告的预设**；而原作 MainAlpha 那一族的宣告我们这边有一份
**从原作产生的**表：[`ForgeAlphaBindings.inl:95-99`](../Plugins/KKRuntimePose/Source/KKRuntimePose/Private/SharedShaders/ForgeAlphaBindings.inl)
（档头：`Generated by Tools/generate_forge_alpha333.lua; native EC MainAlpha bindings`）——
`_MainTex` → **`white`**，而同一张表里 `_NormalMap` → `bump`、`_DetailMask` → `black`、`_liquidmask` → `black`
⇒ **这张表是逐属性区分的，不是一律 white** ⇒ 它是转录自原作的宣告，而 `_MainTex` 在那里就是 `white`。

⇒ **所以原作在同样的缺图状态下，画的也是那片不透明黑**（white × `_Color`=(0,0,0,1)，输出 alpha=1）。

#### ③ 对护栏的一行结论

> **「原作缺图时不画这层 ⇒ 我们也不画」是假的。** 原作照画，而且画出来的和我们现在一样黑。
> 所以 `has_tex=false` 就不画是一个**刻意的偏离**，不能以「跟原作一致」为由写下去——
> 要写就标成偏离、而且**要响**（`crate::ffi::ffi_log`，不是 `eprintln!`），否则它会把解析失败一起藏掉。

两件附带的，都影响那个护栏的形状：
* **不要把 `_Color` 近黑放进条件**。缺图是缺图，颜色是颜色；一张卡的眼线**本来就是黑的**而贴图解析失败时，
  那个合取仍然成立，于是它藏掉的是一个**真的**缺陷；而往後任何新的解析失败只要颜色不黑就漏出去。
  ~~**按 `has_tex=false` 单独判，并且记一行。**~~ **← 这半句错了，当天就被 A 线的全量扫描推翻**：
  `has_tex` 跑过 12 张，**每一张每一笔 head detail 都是 false**（含画得好的 c08／c12）
  ⇒ 单独判它会**把所有卡的所有 head detail 都吞掉**。正确的判别子是**完全分离**的那一个：
  **「这张卡请求了某个 head-detail slot（cat／id），而那张贴图没有落地」**（2/2 对 10/10，无例外）
  ⇒ **不是 `has_tex`，也不是颜色**（反对颜色那一半仍然成立，见上）。**而教训是同一条**：
  一个条件要先看它在**画得对的那些卡**上取什么值，否则「它在坏卡上成立」证明不了任何事。
* **真正的修法在解析那一层**：~~这台机器的 KK 安装有 86 个 zipmod，**没有一个名字含 eyeline／eyelash**
  ⇒ cat 412 id 1899（c07）与 9986（c09）在这里多半**真的不在**。~~
  **← 这一句是错的，被直接读數推翻**（A 线读解析记录）：
  ```
  c07  cat=412 card_id=1899 guid=moderchan.CharamakerSupportMOD  local=100061293 rows=1 installed=true
  c09  cat=412 card_id=9986 guid=8246asdf.GS_UpperEye            local=100008797 rows=1 installed=true
  ```
  **两个 mod 都装着，只是名字里没有 eyeline**（一个叫 CharamakerSupportMOD、一个叫 GS_UpperEye）
  ⇒ **「原作在这台机器上同样缺图、所以也会画黑」那个论证的前提不成立**，据它下的「落护栏」裁决已撤回。
  ⇒ 真正的缺陷是**那一列在、local id 也解到了，而 `material[0]._MainTex` 没到**——一个消费路径的缺陷，
  **不是缺 mod 的合理后果**。
  ⇒ **而我的错法正是规矩里那条**：**扫一个字，不能对一个行为下结论**——档名是元资料，
  **装没装是读得出来的事实**（`registered id property=… installed=`）。真正的修法仍在解析那一层，
  只是层次换了：不是「去装那个 mod」，是「为什么装了还没到」。

#### 答不出的两问（明写缺什么）

1. **原作那张「该有的样子」的参考图是在什么状态下拍的。** 照上面 ①②，在**这台机器的这个状态**
   ~~（那个 mod 不在）~~**（那个 mod 其实装着，见上面那段更正 ⇒ 这个前提作废：原作在这里拿得到贴图，
   不会画黑）** 原作应该也是黑的 ⇒ 参考图要么来自装了那个 mod 的机器，要么那片淡紫粉**不是这个部件画的**。
   ~~**答不出是哪一个，缺的是参考图的采集条件**~~ **← 当天答出来了（协调者）：那片淡紫粉根本不是原作参考图，
   是 A 线在我们自己的读卡器里藏掉 `cf_O_eyeline` 之后露出来的底层**（藏臂 18,096／18,242 px）
   ⇒ 它不是「原作该有的样子」，是「这层不画时下面长什么样」——**而那恰好就是护栏生效后的画面**。
   ⇒ **我们没有「装了那个 mod 的参考图」** ⇒ **护栏不是过渡，是这台机器上唯一能做的改善**
   （而上面那 86 个 zipmod 的读数是这个结论的另一半）。
   ⇒ 顺带：~~**我们现在画的那片黑不是 bug，是忠实**~~ **← 连同「护栏不是过渡」一起作废**（同日，见上）：
   那两个 mod 装着、local id 也解到了 ⇒ **原作在这里拿得到那张贴图，画出来不是黑的**
   ⇒ **我们画的那片黑是 bug，不是忠实**，而护栏只能是过渡，真修法在那条消费路径。
2. **原版（id 0）的 `EyelineUpTex` 的 alpha 是不是睫毛形狀。** 手上 12 张卡里只有 c07／c09 有这个部件，
   而两张都解不到 ⇒ **没有一张能拿来量**。缺的是直接从 `abdata` 读 `mt_eyeline_up` 第 0 行的那个资产
   （我这一轮没有不动碼就能读它的路）。**而它不挡护栏**：原作的回退是 shader 的 `white`，不是那张资产。

## 四之三之五、掛著那兩件的只讀定位（2026-12-15，**不開 Unreal、不動碼**）

### 甲、`cards_total=0`：**不是掃描壞了，是設定就指著一個沒有卡的遊戲**

`cards_total` 不是另一個計數，它**就是** `Entries.Num()`（[`Source/OpenKoikatsu/OKCharacterMCP.cpp:171`](../Source/OpenKoikatsu/OKCharacterMCP.cpp)
的 `R->SetNumberField(TEXT("cards_total"),G->Entries.Num())`），而 `Entries` 只在
[`UOKCharacterController::ScanAndShow`](../Source/OpenKoikatsu/OKGalleryWidget.cpp)（`OKGalleryWidget.cpp:1383-1476`）裡被填。
它有兩條分支，**由 `CurrentCardDirectory` 空不空決定**（`:1404` `bIndependentCards = !CardFolderSetting.IsEmpty()`）：

| 分支 | 走法 | 掃什麼 |
|---|---|---|
| A 獨立卡資料夾（`CurrentCardDirectory` 非空） | `:1419-1453`，**worker thread**，`FindFilesRecursive(*.png)` **遞迴** | 過濾式是 `!OKIsHiddenCardPath && (PortableSourcePath 非空 \|\| OKIsOriginalCharacterCard)` |
| B 遊戲自己的卡（`CurrentCardDirectory` **空**） | `:1455-1473`，**game thread**，`FindFiles` **不遞迴** | 固定四個相對路徑：`UserData/chara/female`、`UserData/chara/male`、`DefaultData/chara/female`、`DefaultData/chara/male`，根目錄是 `UKKGameRoot::Get()->Root` |

**這台機器上它是 0，原因量得出來，而且兩個條件都成立：**

1. `Saved/Config/WindowsEditor/GameUserSettings.ini` 的 `[OKGameRoot]` 裡 **`CardDirectory=`（有這個 key，值是空的）**。
   空值**是一個選擇**，不是「沒選過」——`OKGalleryWidget.cpp:1284-1289` 寫明「An empty value is a choice too --
   the game's own card folders -- so "never chosen" is the key being absent」，而 `:1396-1398` 的 `bChosen` 只看 key 在不在
   ⇒ **啟動器給的 `OK_CARD_DIRECTORY_DEFAULT`（裸跑是 `Content/CharacterCards/CrowdAPNG`，`Tools/run_card_reader_development.lua:104-113`）被正確地讓位**
   ⇒ 走分支 B。
2. 同一段設定裡 `Root=F:/Koikatsu/Koikatsu1/Koikatu`（KK 相容那條線設的）。**那個安裝裡一張人物卡都沒有**：

   | 分支 B 掃的四個資料夾 | 在不在 | `*.png` |
   |---|---|---|
   | `UserData/chara/female` | 在 | **0** |
   | `UserData/chara/male` | 在 | **0** |
   | `DefaultData/chara/female` | **不在** | — |
   | `DefaultData/chara/male` | **不在** | — |

   整個 `UserData/` 底下有 423 個 png，**沒有一個在 `chara/`**（330 個在 `Overlays/LewdCrest`、45 個在 `frame`，其餘是 cardframe／pattern 之類）。

⇒ **`cards_total=0` 在這個設定下是正確答案**，讀卡器沒有數錯。要讓它非 0，是把 `Root` 指到有卡的安裝（`D:/KoikatuSunshinezz`：`UserData/chara/female` 146 張、`DefaultData/chara/female` 40 張），或在「人物卡總欄 › 選擇人物卡目錄」選一個卡片資料夾。

**它什麼時候會是 0 —— 清單（上面是第 1、2 條；其餘是讀碼讀出來、未各自重現）：**

| # | 條件 | 出處 | 畫面上看得出來嗎 |
|---|---|---|---|
| 1 | `CardDirectory=` 空值被當成「用遊戲的資料夾」，而遊戲根指著沒有卡的安裝 | `:1284-1289`／`:1396-1398`／`:1455-1473` | **只有 `InspectorText` 一行 `reader.cards.none_in_folder`** |
| 2 | 遊戲根的 `UserData/chara/{female,male}` 不存在或沒有 `*.png` | `:1457-1462` | 同上 |
| 3 | 分支 B **不遞迴** ⇒ 卡放在 `UserData/chara/female/<子資料夾>/` 裡的一張都不算 | `:1462` `FindFiles`（對照分支 A 的 `FindFilesRecursive`） | 看不出來 |
| 4 | `-NoGameRoot`（套件啟動會帶）⇒ `DefaultRoot()` 回空 ⇒ 分支 B 的 `Folder` 是空字串 | [`KKGameRoot.cpp:61-70`](../Plugins/KKSideloader/Source/KKSideloader/Private/KKGameRoot.cpp) | 看不出來 |
| 5 | **掃描還沒回來**：分支 A 是 worker，`Entries` 要等 `AsyncTask` 落回 game thread 才被換上（`:1444-1451`）⇒ 這段期間 `cards_total` **就是 0** | `:1426-1453` | **UI 看得出來，MCP 看不出來**（下一列） |
| 6 | 另一個資料夾在讀的期間被要求 ⇒ `CardScanGeneration` 不符 ⇒ 這一趟的結果**整個丟掉**，`Entries` 停在空的 | `:1447` | 看不出來 |
| 7 | 分支 A 的過濾式兩邊都不成立：`OKIsOriginalCharacterCard` 只在 **IEND 之後的前 64 bytes** 裡找 `KoiKatuChara`（`:1251-1258`），padding 更長的卡會被判成不是卡 | `OKGalleryWidget.cpp:1239-1263` | 看不出來 |
| 8 | 路徑上任何一段以 `.` 開頭（`OKIsHiddenCardPath`）⇒ 整個資料夾被略過 | [`OKCharacterController.h:22-31`](../Source/OpenKoikatsu/OKCharacterController.h) | 看不出來 |

**順帶一個真的缺口（第 5 列那個）：MCP 的 `busy` 不含 `bCardScanInFlight`**
（`OKCharacterMCP.cpp:142` 的 `Busy()` 只看 `bLoadInFlight||PreparingPreview||bPropertyBusy||bAppearanceBusy||bAnimationPreparing||bPortableSaveInFlight||bApngCaptureInFlight`）
⇒ 掃描中的 `reader_call state` 回的是 **`cards_total: 0, busy: false`**，和「這個資料夾真的沒有卡」**一模一樣**。
**畫面上分得出來，MCP 分不出來**：DreamGUI 的計數在 `bCardScanInFlight && All==0` 時會說「正在掃描」
（[`OKReaderScreen.cpp:2770-2776`](../Source/OpenKoikatsu/OKReaderScreen.cpp)，註解寫明「an empty wall says so rather than
『人物卡 0 張』, which reads as 『there are none here』」），而**舊 UMG 的那個標籤沒有這個守門**
（`OKGalleryWidget.cpp:1609` 的 `reader.cards.total`＝「共 {count} 張卡片」，無條件印 `Entries.Num()`）。
使用者截圖上那句「共 0 張卡片」就是**後者**那個 id。

**已修（`ddf9fcb7c`，2026-12-15）**：`Busy()` 第一項補上 `bCardScanInFlight`，只補這一個條件。
兩面都在實跑的讀卡器上看到，**而且兩次的 `cards_total` 都是 0** —— 要分開的正是這兩個：
掃描中（`ok.ReaderScreen cardfolder D:/KoikatuSunshinezz/UserData`，18,454 個 png 逐張探測）
⇒ `cards_total: 0, busy: true, status: "busy"`；空資料夾掃完 ⇒ `cards_total: 0, busy: false, status: "applied"`。
後者就是反面測試：補了條件之後「真的 0」仍然不是 busy。**這個狀態現實裡幾乎碰不到，要刻意製造**
（一般資料夾 100 多張，掃描在下一次 mailbox 往返之前就結束了，試兩次都沒響）。
**而這一條的規矩是**：同一個狀態，兩條路說法不同 ⇒ 先問「**哪一條路上的人會據此做決定**」。
這次是外部 AI，它沒有第三個讀數可以分，所以該補的是 MCP 那一側，不是畫面那側
（畫面那側本來就分得出，`OKReaderScreen.cpp:2770-2776`）。

**答不出的**：那張截圖是哪一套 UI 畫的。這台的設定是 `[OK.Reader] UiSet=swiss`（DreamGUI），而
`reader.cards.total` 這個 id 在 `.dui` 裡**一行都沒有**（只有 `OKGalleryWidget.cpp:1609` 用它）
⇒ 要嘛那張截圖不是這套 UI、要嘛那個舊標籤在 swiss 底下仍然被畫出來。**缺的是**：一張標明 UI set 的截圖，
或在 swiss 底下看一眼 `CardCountLabel` 的可見性。

### 乙、原版 `EyelineUpTex` 的 alpha：**是睫毛形狀，量到了**

拿**遊戲自己出的卡**（`D:/KoikatuSunshinezz/DefaultData/chara/female/お嬢様.png`，離線 `ok-extract`，`RAYON_NUM_THREADS=4`，exit 0）
量它導出的那三張。這張卡**一個 mod 都沒有**（`registered id property=eyelineUpId cat=412 card_id=5 guid=- local=-1
rows=0 installed=no-row original=5 ours=5`）：

| 導出的貼圖 | 尺寸 | A=0 | A=255 | 中間值 | meanA |
|---|---|---|---|---|---|
| `head_cf_O_eyeline.png`（`EyelineUpTex`，cat 412 **id 5**） | 512×512 | **78.0%** | 7.6% | **14.4%** | 21.4 |
| `head_cf_O_eyeline_kage.png`（`EyelineShadowTex`） | 512×512 | 98.7% | 0.8% | 0.5% | 2.2 |
| `head_cf_O_eyeline_low.png`（`EyelineDownTex`，cat 413 id 1） | 512×512 | 98.3% | 0.1% | 1.6% | 0.6 |
| 對照：c07 那張（CLI 導出） | **8×8** | **0%** | **100%** | 0% | 255 |

⇒ **原版那層本來就是「大半透明＋一條帶柔邊的實線」**（78% 全透、14.4% 是半透的邊、只有 7.6% 全不透）
⇒ **「回退到原版貼圖」是畫得出睫毛的，不是畫一塊**。那 8×8 全不透明黑在這張表上是**唯一**的異類。

**這一條答的是「能不能回退」，不是「id 0 長什麼樣」**：量到的是 **id 5**，不是 id 0。
遊戲出的這張卡選的就是 5，而 `Tools/ok-extract/src/face_texture.rs:1061` 的測試也把 5 註成「plain vanilla」。
**缺的是**：`(412,0)` 這一列的 ChaList row（它的 `EyelineUpTex` 指向哪個 asset）與那張 asset 的 alpha。
已知的只有：那個 bundle 裡**有** `cw_t_eyeline_up_000`（262,144 px＝512×512）、`cw_t_eyeline_up_000_low`（65,536）
與 `cw_t_eyeline_kage_000`，而且都 `decodes`
（`ok-extract F:/Koikatsu/Koikatsu1/Koikatu --bundle-textures abdata/chara/mt_eyeline_up_00.unity3d`，exit 0）。
**同尺寸同家族不等於同 alpha**，這一步還是推論，沒有量。

### 丙、副產品：**`has_tex=false` 連一張 mod 都沒有的原版卡也是 false**

同一趟的 `HDET-ENTRY part=cf_O_eyeline prefab_shader=Some("Koikano/main_eyew") has_tex=false has_spec=true`
——這張卡 cat 412 `rows=0 installed=no-row`、id 查得到、貼圖也正常畫出來（上表 78% 全透那張就是它導出來的）。
⇒ A 線用 12 張 mod 卡證的那件事，**從另一邊也成立**：`has_tex` 描述的是 prefab 上那一刻有沒有貼圖，
**跟那張卡的貼圖最後拿不拿得到無關**，單獨拿它當判別子一定是錯的。這是我 12-14 那個條件被推翻的第二個獨立證據。

## 四之二、這一夜被**撤回**的（列出來，是為了不要有人把它們再撿起來）

| 撤回的結論 | 推翻它的是什麼 |
|---|---|
| 「mod 高光 id 查不到 ⇒ 靜默回傳別的一列」（B2） | 一趟 `OK_DIAG=1` 的轉換：解析是對的，而**那一列自己的名字**就是「タイプ１４（下）」 |
| 「`"none"` 是漏擋的哨兵」（B3） | 同上：那是列名「なし」 |
| 「高光的 `__A` 是死通道 / 不是 clamp」 | 回讀讀的是向量，而被消費的是 `<名>__A`（差三個字元） |
| 「我方 ST 的 w 缺口是一個缺陷」、「鏡像幅 8.16 倍」 | 兩側的狀態不可比：一邊在零視線、一邊在真視線 |
| 「右眼 x 是一筆存活的問題」 | 我方的 z 是**合成前**的量，鏡像在 UE 那一側做 |
| 「c07 的洞是 `bake_iris` 烘進去的」 | 一個分支條件（`head_uses_eye_draw` 為真就不烘） |
| 「那個洞的中間層是 3× 的 `_expression_ST`」 | 那張貼圖**不存在**（`_exppower = 0`、`_expression = T_black`） |
| 「黑色來自描邊那一個 pass」 | 虹膜只有一個 component、一個 parent；那「4 個」是三次開卡的重複行 |
| 「T_black 的格式把 alpha 吃掉了」 | `TC_VectorDisplacementmap`（未壓縮）；而 runtime 貼圖是 `PF_B8G8R8A8`，也未壓縮 |
| 「c07 數值閉合」 | 一個我自己派出去、還在路上的距離讀數（L02 是雙峰的） |
| 「12 張卡的預先登記實驗」 | 它指定的反駁者 c12 的虹膜是一道縫，**那個反駁在那張圖上看不見** ⇒ 計分的只有建立這個機制的那兩張 |

**而這一夜的五個「器具的產物被當成讀數」**（兩個是我的）：對位用髮頂整數列（±1.3 列）｜`-Path **` 給 0 命中｜
一個比值的分母取錯而答案落在 1 附近（看起來像「沒有縮放」）｜`2>&1` 給的假 `exit 255`｜
一份 log 的重複行被當成「有 4 個 component」。

## 五、沒有被驗的事（讀上面任何一條之前先讀這一段）

- **兩側比對只在「兩側都有同一組資源」的交集上有效**。
  12 張裡有 **10 張**的高光 id 是參考安裝沒有的 mod ⇒ 那些格子兩側都畫不出高光 ⇒
  **比對有效，但盲**：它驗不出我們自己那一側的缺陷（B2 就是這樣被遮住的，
  而它被發現不是靠比對，是靠讀卡片自己的資料）。
- **材質那幾條讀數的範圍是「編輯器路徑，而且是沒有共用 parent 的部件」**（2026-12-14 自己核的）：
  打包版（`!WITH_EDITOR`）的 `ApplyPartMaterial`（`KKPreviewActor.cpp:3853-3858`）**根本不呼叫
  `MakePartMaterial`** —— 部件要嘛拿 `Shadow->CookedMaterial`（`OKPrepareCookedRole` 烘好的共用 parent），
  要嘛**整個不畫**（`SetRenderInMainPass(false)`）；而**編輯器裡**只要部件有共用 parent，`:3861` 也在呼叫之前就回去了。
  ⇒ 凡「某個部件的材質落在 `MakePartMaterial` 的哪一支」這類話，**只描述讀卡器／編輯器預覽、且那個部件沒有共用 parent 的情形**，
  不描述打包後的遊戲。`:1354-1356` 那三個在 `#if WITH_EDITOR` 之前的早回（TripoPBR／NativeSkin／陰影色）在打包版同樣到不了。
  **對照（這才是這一條的用處）**：B1 那個站點 `SetEyeGaze`（`:10668-10733`，含 `:10727` 寫 `_MainTex_ST`）
  **沒有任何 `WITH_EDITOR` 守衛** ⇒ **B1 的機制與修法是整個執行期的，不受這一條限制。**
- B1 的修法、B2 的 pack 後果、B3 的 KK 約定、第三節每一條，都還沒有被量或沒有被落地。
- 這一夜沒有跑：`ok_cards.lua verify`、`card_open_baseline.lua`、任何打包或整合。
- 產品設定一行未改；每一趟讀卡器都報了 slot 釋放與遊戲根還原。
