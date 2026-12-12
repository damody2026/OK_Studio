# `BLEND_AlphaComposite` 那張名單的逐支判定（2026-12-13）

**改這張名單之前先讀這一份。** 名單在
[`KKRuntimeSharedMaterial.cpp:878`](../Plugins/KKRuntimePose/Source/KKRuntimePose/Private/KKRuntimeSharedMaterial.cpp)
（`OKRuntimeSharedMaterialBlendMode`）。

## 先讀這一條：**一個「它用錯 blend」的問題，可能根本不是 blend 的問題**

```
**查 blend 之前先看那支 shader 的 `zwrite` 與 `queue`**
⇒ `zwrite 1` ＋ 佇列 2450 的那一類，blend 是什麼幾乎不重要 —— **它根本不在混色那條路上**
⇒ **而那把問題換成一個更大的：**它為什麼在半透明名單裡?****
```
⇒ 這一份裡有兩個實例：**`Goo`**（`zwrite 1`／`queue 2450` ⇒ 本來該是 `BLEND_Masked`）
與 **`ForgeStudio`**（同樣，而且還有 `alpha_to_mask`）。

## 為什麼有這一份

UE 的 `BLEND_AlphaComposite` 要的是**預乘**的輸入：**`dst = Emissive + dst·(1 − Opacity)`**。
而烘 parent 的工具把 program 的輸出**原樣**接上去
（`Tools/GpuPoseAudit/Source/GpuPoseAudit/PrepareRuntimeSharedMaterial.cpp:311` 的
`EmissiveColor = PS.rgb`、`Opacity = PS.a`）—— **全樹沒有任何一處預乘**。
⇒ **所以一支 program 若沒有自己乘上 `o0.w`，它在這個 blend 下每個 `a<1` 的像素都會多加 `src.rgb·(1−a)`**
⇒ **那是一個提亮。**

⇒ **而這不代表名單上每一項都錯**：下面是逐支判過的結果。

## 七支的判定

| recipe | program 的輸出 | alpha | 原作那一支的狀態 | 判定 |
|---|---|---|---|---|
| **ForgeGlasses** | `ForgeGlassesProgram.inl:96` **`o0.xyz = r0.www × r0.xyz`** | `:97 o0.w=r0.w` | — | **它自己預乘 ⇒ `AlphaComposite` 正確。不要動它，翻了會變暗。** |
| **BetterMatcap** | `:203` 是個和，不預乘 | **`:212 o0.w = 1.0`** | — | **無害**：`a≡1` ⇒ `(1−a)=0` ⇒ 兩種 blend **恆等**（代數保證） |
| **XukmiItem** | `:459` 不預乘 | **`:460 o0.w = 1.0`** | — | **無害**，同上（代數保證） |
| **ForgeEyeWhiteLod** | `:45 o0.xyz = r0.xyz × r1.xyz`，不預乘 | `:32 o0.w=_MainTex.a`，`:11-13` clip 掉 `a<0.5` ⇒ **a ∈ [0.5,1]** | `Shader Forge/toon_eyew_lod0`：`zwrite 0`、`queue 3000` ⇒ **真的半透明** | **內部不一致，而它是一個「具名未答」。** 不預乘的輸出配一個要預乘的 blend ⇒ 每個 `a<1` 的像素多加 `src.rgb·(1−a)`。**曾收進決策包第④件，而 2026-12-13 撤回**：原作那一層的提亮量與我們**幾乎相同**（c01 原作 1,294 px／mean −37.0，我們 1,386／−38.4）⇒ **改它會讓我們偏離原作**。⇒ **不要據這個不一致去改 blend，先解釋為什麼兩側一樣。**（更早還寫過「原作比我們暗 8–9 ⇒ 忠實的是 Translucent」—— 那個 8–9 是**我們自己的前後差**，不是跨側讀數，已撤。） |
| **KKUSSAlpha** | `:313 o0.xyz = r0.xyz + cb0[21].xxx`，不預乘 | `:245 o0.w = lerp(1, r1.w, 0.96·(1−_Metallic))`（`_Metallic` 在 cb0 offset 332）⇒ **`_Metallic=1` 時恆 1，否則隨 `r1.w`（`:50-52` 是幾個 min）** | `KKUSSalpha`：`zwrite 0`、`queue 3000` ⇒ **真的半透明** | **同一風險，未結案**：問題確實是「哪一個 blend」⇒ **缺口：它的 `rtBlend0`，或一張用它的卡的畫面讀數**。**不在這次改動內。** |
| **Goo** | `:221` 是個和，不預乘 | `:225 o0.w = r2.w`，而 `:54 r2.w = r2.y × r2.x`；`:223-224` 用**同一個積**比 `_Cutoff` 做 clip | `Goo`：**`zwrite 1`、`queue 2450`** ⇒ **會寫深度的 alpha-test** | **同一風險，而問題**不是 blend****：一支寫深度、在 AlphaTest 佇列的 shader **本來就不該被當半透明畫** ⇒ 忠實的應是 `BLEND_Masked` ⇒ **缺口：「它該不該是半透明」，而那要先問它為什麼被放進 Translucent 名單。不在這次改動內。** |
| **ForgeStudio** | `:319 o0.xyz = r2.xyz + r0.xyz`，不預乘 | `:20-22` `o0.w = 2·saturate(2a) − 1`，`:23-24` clip 掉 `saturate(2a)<0.5` ⇒ **a ∈ [0, 1]，從 0 起跳 ⇒ `(1−a)` 可以到 1，是七支裡最大的** | `Shader Forge/main_item_studio`：**`zwrite 1`、`queue 2450`、`alpha_to_mask true`** ⇒ **alpha-to-coverage 的 cutout** | **不是忠實度問題**：對原作忠實的那一個我們**已經有了** —— 同一支 shader 的 `ForgeStudioOpaque`（不在 Translucent 名單 ⇒ `BLEND_Masked`）。`ForgeStudio` 只在 **Studio 自己把道具淡出**（`:296` `_OKItemAlpha < 1`）時才用 ⇒ **那是我們自己的功能，原作沒有這條路** ⇒ **沒有「原作」可比。而那個預乘的提亮**在這個功能上仍然存在**：淡出中的 Studio 道具會偏亮。** |

⇒ **而那三支（`KKUSSAlpha`／`Goo`／`ForgeStudio`）與第④件**共用一個閘**，而那個閘已經變了**：
```
它們原本等的是「原作那一側的 blend 是哪一個」⇒ **那個讀數已經到了（2026-12-13）**
而答案是：**那個提亮層兩側都有，在 c01 上幾乎相同**
⇒ **⇒ 所以它們的狀態從「待一個讀數」變成「**待一個解釋：為什麼兩側一樣**」**
⇒ **而那是一個**更難**的問題** ⇒ **所以它們更不該進包。**
```
⇒ **合計：1 支正確、2 支無害（代數保證）、1 支內部不一致而方向待讀數（已收）、
2 支同一風險未結案（`KKUSSAlpha`／`Goo`，各有具名缺口）、1 支不是忠實度問題但功能上會偏亮（`ForgeStudio`）。**
⇒ **⇒ 所以這張名單上「對的」那幾項是：`ForgeGlasses`（它預乘）、`BetterMatcap`／`XukmiItem`（a≡1 恆等）。**

## 這份表怎麼用

* **要翻這張名單裡的任何一項**：先在這裡找它那一列。
* **`ForgeGlasses` 一個像素都不准動**；`BetterMatcap`／`XukmiItem` 的「不動」是**代數保證**的
  ⇒ **它們是任何這類改動的免費對照組**：它們一動，該懷疑的是烘焙／守門，不是這個名單改動。
* **而 blend 烘進 parent**（`PrepareRuntimeSharedMaterial.cpp:205`），
  **執行時那條守門會比對它**（`KKRuntimeSharedMaterial.cpp:554`）
  ⇒ **改了名單而不重烘，每張卡都會 `parent schema/render state differs`。**

## 待答清單（三個具名缺口，而它們不在任何已批准的改動內）

| # | 問題 | 答它需要什麼 |
|---|---|---|
| 1 | **`Goo` 為什麼在 Translucent 名單裡？**（原作 `zwrite 1`／`queue 2450` ⇒ 會寫深度的 alpha-test） | 讀那個名單是怎麼建的；而這一問比 blend 大 |
| 2 | **`KKUSSAlpha` 忠實的 blend 是哪一個？** | 它的 `rtBlend0`（一支一次性的 CLI 診斷，**不要動基礎庫錄好的查詢**），或一張用它的卡的兩側畫面讀數 |
| 3 | **`ForgeEyeWhiteLod`：原作那一層的提亮量為什麼與我們幾乎相同？**（c01 原作 1,294 px／mean −37.0，我們 1,386／−38.4） | 一個解釋。**在那之前不要據那個碼側的不一致去改 blend** |

## 而 `ForgeStudio` 那一格的真相：**那個淡出在共用 parent 這條路上根本沒有作用**

**搜字：OKItemAlpha 不是 uniform 淡出沒有作用**

```
①`_OKItemAlpha` **不是一個 shader uniform** —— `ForgeStudioBindings.inl` 的名單裡沒有它
  （整棵樹只有三處：`:294` 的註解、`:296` 用它**選 recipe**、
   `KKPreviewRuntimeMaterials.inl:224` 把 `Actor->ItemAlpha` 塞進 `Part.Values`）
②而 `o0.w` 來自 **`_MainTex` 的 alpha**（`ForgeStudioProgram.inl:19-22`，Texture1 ＝ `_MainTex`）
  ⇒ **它與那個淡出值無關**
③所以 `ItemAlpha < 1` 的**唯一**作用是：**把 parent 從會寫深度的 `ForgeStudioOpaque`（Masked）
  換成會混色的 `ForgeStudio`（AlphaComposite）** —— 而不透明度仍然是道具自己的貼圖 alpha
④**而編輯器裡不走這條路**：`KKPreviewRuntimeMaterials.inl:226` 的 `#if WITH_EDITOR` 把淡出中的道具
  標成 `Uncovered` 並 `return 1` ⇒ **改走它自己的 graph**（那一行的註解自己寫著
  「in the editor its own graph draws it」）
```
⇒ **⇒ 所以預期的不是「越淡越亮」，是**幾乎什麼都不會發生****：
**一個貼圖 alpha ＝ 1 的道具，`a≡1` ⇒ `AlphaComposite` 與 `Translucent` 恆等 ⇒ 看起來不變。**
⇒ **⇒ 而那把這一格變成一個**只在打包版才壞**的功能**（編輯器裡是對的）——
**正是 AGENTS.md「打完包要走一輪」那一類。**
⇒ **而要驗它不必重烘**（那是現有 parent 的執行時行為），
**但要在**打包的 Studio**裡驗，不是在編輯器裡** —— 在編輯器裡它永遠是對的。
⇒ **而「`o0.w` 從 0 起跳」那個讀數仍然成立**，只是它的來源是貼圖 alpha：
**所以一個**貼圖本身半透明**的道具，在這條路上仍然會被多加 `src.rgb·(1−a)`。**

## 把那個淡出釘死：**打包版走共用 parent ⇒ 那個滑桿完全不生效**（2026-12-13）

**搜字：Studio 道具淡出 打包版不生效**

**① 兩條路，而只有一條實作了淡出**
```
**legacy／執行時那條路**（每個部件自己的材質）：**有實作**
   `KKPreviewActor.cpp:6061`  ShadowParams.ItemAlpha = item_draw ? clamp(ItemAlpha,0,1) : 1
   `:6067-6069`               `main_item_studio_alpha` ＋ AlphaToMask ⇒ 再乘 round(a×8)/8（對 8x MSAA 的覆蓋）
   `:7076`                    ItemAlpha<1 ⇒ Blend 改成 translucent
   `:2926-2936`               **Opacity ＝ 貼圖 alpha × 一個常數（＝ItemAlpha）** ⇐ 淡出真正發生的地方
**共用 parent 那條路**：**沒有實作**
   `KKPreviewRuntimeMaterials.inl:224` 把它塞進 `Part.Values["_OKItemAlpha"]`
   而 `_OKItemAlpha` **不是任何 shader 的 uniform**（不在 `ForgeStudioBindings.inl` 的名單上）
   唯一讀它的是 `KKRuntimeSharedMaterial.cpp:296`，而那裡只用它**選 recipe**
   ⇒ **而 `Opacity` ＝ `o0.w` ＝ `2·saturate(2×貼圖 alpha) − 1`**（`ForgeStudioProgram.inl:19-22`）
```
**② 而哪一條路被走，由 `#if WITH_EDITOR` 決定**
```
`KKPreviewRuntimeMaterials.inl:226`：`#if WITH_EDITOR  if(Actor->ItemAlpha<1.f){++Uncovered;return 1;}`
⇒ **編輯器裡**：淡出中的道具被踢出共用 parent，改走 legacy ⇒ **淡出是對的**
⇒ **打包版裡**：那一段不存在 ⇒ 走共用 parent ⇒ **淡出完全不生效**
```
⇒ **⇒ 一句話**：**打包版走共用 parent ⇒ `Opacity` ＝ 貼圖 alpha ⇒ **那個滑桿完全不生效**
（道具的不透明度不隨它改變）。**
⇒ **而那是「不生效」，不是「亂掉」** ——
**畫面上仍然是一個正常的道具，只是它不會淡；貼圖不透明的道具就一直不透明。**
⇒ **（而「`o0.w` 從 0 起跳」那個讀數仍然成立，只是來源是貼圖 alpha ⇒
  一個**貼圖本身半透明**的道具，在這條路上仍然會被多加 `src.rgb·(1−a)`。）**

**③ 它是一個 bug，不是一個忠實度選擇** ⇒ 所以**不進那個材質包**：
**判準在內部（淡出就該淡出）、不必重烘（這是現有 parent 的執行時行為）、而原作沒有這條路。**
⇒ **而要在畫面上驗它，只有打包的 Studio 那一趟算**（編輯器裡它永遠是對的 ⇒ 假通過）
⇒ **所以它綁在一個具名事件上：**下一次打包 Studio 時必跑****。

**④ 而這一類錯以後抓得到了**：`Tools/tests/test_part_values_readers.lua`
（每個塞進 `Part.Values` 的鍵都要有人讀；負臂種一個只寫不讀的鍵；
`OK_PART_VALUES_NO_KNOWN=1` 讓它在今天的樹上就 FAIL 以證明它有牙）。

## 順手的那張清單：`Part.Values` 的 18 個鍵，**兩個沒到畫面**

| 類別 | 幾個 | 哪些 |
|---|---:|---|
| **就是 shader 的 uniform 名** | 7 | `_MainTex_ST`／`_ShadowColor`／`_ShadowExtend`／`_alpha`／`_overtex2_ST`／`_rotation2`（＋`_EyeHighlight` 經翻名） |
| **刻意的「我們的名字 → shader 的名字」翻譯** | 9 | `_ShadowDepth`→`_ambientshadowG.a`（`:430`）、`_LineDepth`→`_LineColorG.a`（`:491`）、`_LineWidth`→`__OK_OutlineWidth`／`_linewidthG`（`:488`／`:490`）、`_VerticalShift`→`_KanoVerShift`（`:492`）、`_EyeHighlight`→`_isHighLight`（`:400`）、`_OverColor1`→`_overcolor1`（`:400`）、`_SpecularHeight`／`_LineTexOn`（`:406` 的直通名單）、`_OKEyeExpressionUVPrepared`（`:397` 的契約檢查）、`__OK_MainOpaquePlus`（`:1364` 的分支） |
| **沒到畫面** | **2** | **`_OKItemAlpha`**（只選 recipe ⇒ 淡出不生效，見上）、**`_EyeRotations`**（`KKRuntimeMaterial.cpp:262` 寫它，**全樹沒有任何一處讀它** ⇒ 死重；而共用路徑刻意把 `_rotation` 歸零、改用備好的 UV，所以它不是畫面缺陷） |

⇒ **所以那條「沒有名字的線」不是一個普遍的漏洞：樹上 16/18 都接上了，而 9 個是**刻意**改名的**
⇒ **而剩下那兩個，一個是 bug（淡出），一個是死重（`_EyeRotations`）。**

## 那個畫面臂**跑不了**，而原因是構造上的：**program-only 的套件永遠沒有道具目錄**（2026-12-13）

**搜字：打包版 Studio 道具目錄 NoGameRoot 跑不了**

**① 我跑了那一趟，而它停在一個具名的牆上**
```
用的那一份：**`E:\OKPackage\Prog-20261211-painpoints`**
   （stage `StudioPainPointsProg1211.stage`，`package.log` 第一行：
    **staged_at 2026-12-12 00:08:17，commit `aa73cca0f` ＋ local changes**；
    而那一行自己寫著 **「Program only: no original data, no cards」**）
啟動兩次（我自己的 pid 85768、84904，exe 在那份套件裡，控制埠 47890，兩個都已停）
⇒ `studio_catalog_search` 的 **item 一個都沒有**（effect 有十個，那些是我們自己的）
⇒ **⇒ 所以沒有道具可以放，那個臂放不出第一步**
```

**② 而那不是設定沒設對，是**構造****
```
`Tools/street_stage.lua:174-176`：
  -- A package (PACKAGE.json …) carries its own base library and no game: the cooked
  -- Config's game root … is not used (KKGameRoot -NoGameRoot).
  if path.is_file(path.join(root, "PACKAGE.json")) then args[#args+1] = "-NoGameRoot" end
⇒ **一個套件（有 `PACKAGE.json`）**一律**被加上 `-NoGameRoot`** —— 我在環境裡設 `OK_GAME_ROOT` 也沒用
  （log 的 command line 裡就是 `-NoGameRoot`）
⇒ **而 Studio 的道具目錄來自原作的 `abdata`** ⇒ **⇒ program-only 的套件裡它永遠是空的。**
```

**③ 而這一格的venue，現在**沒有****（這是一個工具缺口，不只是這個臂的問題）**
```
要驗「編輯器綠、打包紅」那一類，venue 要同時滿足兩件：
  ①**是 game 目標**（`WITH_EDITOR` 為假 ⇒ 走共用 parent 那條路）
  ②**有道具目錄**（要一個能淡出的道具）
而現在：
  **套件**：①有 ②沒有（上面那條構造）
  **checkout 的編輯器**：②有 ①沒有 ⇒ **假通過**
  **checkout 的 stage（game 目標）**：兩個都有 —— **但沒有辦法叫它起來**：
     `Tools/run_scene_editor.lua:80`
       `local stage_exe = (not path.is_file(project) or not path.is_file(editor_exe)) and newest_stage(root) or nil`
     ⇒ **在 checkout 裡 project 與 editor_exe 都存在 ⇒ 它永遠選編輯器，不會選 stage。**
```
⇒ **⇒ 所以結論是**：**那個臂的機制已經由碼確認（見上一節），而它的畫面驗證**目前沒有 venue****。
⇒ **而最便宜的補法是一個小改動**：**給 `run_scene_editor.lua` 一個「強制用 stage 的 game exe」的選項**
（例如 `-Packaged`），**那樣整個「編輯器綠、打包紅」那一類臂才有地方跑** ——
**而那比「為了驗一個 bug 去打一次帶資料的包」便宜得多。**
⇒ **（順帶：`Saved/StudioRelease/` 下的 `MsgArm1211` 與 `PainPoints1211` 兩個目錄**是空的**（0 個檔），
  只有 `PainPointsProg1211` 有東西，而真正的套件在 `E:\OKPackage\Prog-20261211-painpoints`。）**

**④ 而那個淡出在 UI 上是什麼形態（協調者問的，它決定這個 bug 的故事）**
```
**一個直接的滑桿**：`SOKStudioPanel.h:3179` `Float(TEXT("透明度"), …, 0.f, 1.f, 0.05f)` ⇐ 道具的屬性面板
**一個時間軸屬性**：`SOKStudioWindows.cpp:2865` 「道具透明度 (itemAlpha)」、`OKSceneDocument.cpp:1870` 的標籤
**而只有目錄裡標了 `bAlpha` 的道具才會淡**：`OKSceneActor.cpp:595`
   `Actor->ItemAlpha = !Entry || Entry->bAlpha ? Item->Alpha : 1.f`
```
⇒ **⇒ 所以那個 bug 的故事是**：**發布版裡，道具屬性面板上那個「透明度」滑桿**沒有作用**，
而時間軸上的「道具透明度」也淡不掉** —— **兩個都是使用者看得到的控制，所以它不是一個隱藏的瑕疵。**

## 那個淡出的修法：**一行，而且不必重烘**（2026-12-13）

**搜字：道具淡出 修法 RevealOverride 不必重烘**

**① 共用 parent 已經有一個可乘的 MID 參數**
```
`PrepareRuntimeSharedMaterial.cpp:220-222`（烘每一個 parent 時都加）：
   `RevealStart`    ⇐ `__OK_RuntimeRevealStart`（預設 −1）
   `RevealDuration` ⇐ `__OK_RuntimeRevealDuration`（預設 3）
   **`RevealOverride` ⇐ `__OK_RuntimeRevealOverride`（預設 −1）**
而產生的 program（`:245`）：
   `float RevealOpacity = RevealOverride>=0 ? saturate(RevealOverride) : (…時間淡入…);`
   `clip(RevealOpacity - 0.000001);`
而收尾（`:298`）：**`AlphaComposite` ⇒ `return o0 * RevealOpacity;`**
        （`:299` 其餘 ⇒ `return float4(o0.rgb, o0.a*RevealOpacity);`）
```
⇒ **⇒ 對 `ForgeStudio`（它是 `AlphaComposite`）那一句把 **rgb 與 alpha 一起乘** ——
**那正是**預乘式的淡出**，而對那個 blend 它是對的。**

**② 所以修法是一行**
```
**在共用 parent 那條路上，把那個部件的 MID 的 `__OK_RuntimeRevealOverride` 設成 `Actor->ItemAlpha`**
（`ItemAlpha < 1` 時；1 的時候留 −1 ＝ 不介入）
⇒ 位置：`KKPreviewRuntimeMaterials.inl` 裡做出 MID 之後（`:224` 那個 `Part.Values.Add` 旁邊），
  而**那一段 `#if WITH_EDITOR` 的繞路（`:226`）就可以拿掉** —— 兩條路從此行為一致。
```
**③ 而關鍵欄位：**不必重烘****
```
`__OK_RuntimeRevealOverride` 是**烘在每一個 parent 裡的 ScalarParameter**，而不是一張名單
⇒ **執行時 `SetScalarParameterValue` 就能動它**
⇒ 而它已經有別人在這樣用：`OKCrowdRuntimeScene.cpp:732`（reveal／tear）、
  `:860`／`:864`（`OK_RUNTIME_HIDE_PART`、撕裂）、`OKStudioTransparencyTest.cpp:116`
⇒ 而 `OKCrowdRuntimeScene.cpp:1522` 把「parent 有沒有 `__OK_RuntimeRevealStart`」當成一道守門
  （`Common runtime material lacks reveal support`）⇒ **所以每一個 parent 都有這一組。**
```
⇒ **⇒ 這個修法**不必重烘**，所以它可以**獨立出貨**，不必等那個材質包的決定。**

**④ 而它的一個風險要寫下來**
```
`__OK_RuntimeRevealOverride` 是**共用的那一個旋鈕**：人群的 reveal／tear 也用它
⇒ **在同一個 MID 上，兩個用途會互相覆寫**
⇒ 在 OK Studio 裡沒有人群的 reveal，所以實際上不衝突 —— **而那是一個「現在不衝突」，不是一個保證**
⇒ **所以那一行要寫明它只在 Studio 的道具路徑上設（`Part.ItemDraw` 那個分支裡），而不是對每個部件都設。**
```
⇒ **而驗收（照兩欄寫）**：
**該變的**：道具的不透明度跟著那個滑桿走（而 0 的時候 `:245` 的 `clip` 讓它整個不畫）；
**該不變的**：不是道具的部件一個像素都不准動（它們根本不進那個分支）、而人群的 reveal 不受影響。

## 那 9 個**刻意改名**的鍵（搜不到一個鍵名時先看這裡）

> **搜不到一個鍵名時先看這張表 —— 多半是改名了，不是漏了。**

| `Part.Values` 的鍵 | 到了 shader 裡叫 | 翻名的那一行 |
|---|---|---|
| `_ShadowDepth` | `_ambientshadowG` 的 **alpha** | `KKRuntimeSharedMaterial.cpp:430`（`:444` 另有 Studio 臂） |
| `_LineDepth` | `_LineColorG` 的 **alpha**（`1−depth`） | `:491` |
| `_LineWidth` | `__OK_OutlineWidth`／`_linewidthG` | `:488`／`:490` |
| `_VerticalShift` | `_KanoVerShift` | `:492` |
| `_EyeHighlight` | `_isHighLight` | `:400`（那張 Keys／Targets 對照表） |
| `_OverColor1` | `_overcolor1` | `:400` |
| `_SpecularHeight`／`_LineTexOn` | 同名直通 | `:406` 的名單 |
| `_OKEyeExpressionUVPrepared` | 不是 uniform，是**契約檢查** | `:397` |
| `__OK_MainOpaquePlus` | 不是 uniform，是**分支旗標** | `KKPreviewActor.cpp:1364`／`:5704`／`:6995` |

⇒ **所以搜一個鍵名搜不到時，先看這張表：它多半是改名了，不是漏了。**

## `_EyeRotations` 是一筆乾淨的死碼（具名待辦，**現在不要刪**）

**搜字：EyeRotations 死碼 具名待辦**

```
寫在 `KKRuntimeMaterial.cpp:262`：`P.Values.Add(TEXT("_EyeRotations"), …)`
**而沒有人讀它** —— 而那個「沒有」有同路徑的阳性對照（同工具、同路徑、同 include、同排除）：
   `_EyeRotations` **0** ／ `_isHighLight` **12** ／ `_ambientshadowG` **87** ／ `_OKShaderZWrite` **1**
   ⇒ **那個找法有效 ⇒ 那個 0 是真的 0**
**而範圍要明寫**：那個找法是 **`Plugins`＋`Source` 的 `.cpp/.h/.inl`** ——
   它**不含 Rust**（對照：`_OKShaderZWrite` 在 Rust 有 6 處、在 C++ 只有 1 處）
   ⇒ 所以另外查了一次：`_EyeRotations` 在 `Tools/ok-extract/src/*.rs` 也是 **0**
```
⇒ **⇒ 結論**：**寫了沒人讀，而共用路徑刻意把 `_rotation` 歸零、改用備好的 UV
（`KKRuntimeSharedMaterial.cpp:392-399`）⇒ **不是畫面缺陷，只是死重**。**
⇒ **現在不要刪**（共用碼，而別的線可能正在改那個檔）⇒ 留成具名待辦。

## venue 補起來了，而那個臂跑完了：**滑桿在 game 目標裡一個像素都不動**（2026-12-13）

**搜字：道具淡出 畫面驗證 Packaged 旗標**

**① 補的那一個小改動（`Tools/run_scene_editor.lua`，純新增）**
```
`-Packaged`：**即使這個 checkout 有編輯器，也跑最新 stage 的 **game** 執行檔**
⇒ 不帶它時**選法與之前逐字相同**（`o.packaged or` 加在原本那個條件前面）
⇒ 帶了而沒有可用的 stage ⇒ 明確報錯，不會悄悄掉回編輯器
```
**而它生效與選對的兩行證據（-DryRun）**：
```
帶 -Packaged ⇒ Stage: Integ1212b.stage (staged_at 2026-12-12 02:15:46, commit f928330a1 +local changes)
              "executable": "E:/OpenKoikatsu/Saved/StreetSocial/Build/Integ1212b.stage/Windows/OpenKoikatsu/Binaries/Win64/OpenKoikatsu.exe"
不帶      ⇒ "executable": "E:/PhysX/UE5.8/Engine/Binaries/Win64/UnrealEditor.exe"
```
⇒ **而 venue 的第二條也過了**：那個 stage 起來以後 `studio_catalog_search` 的 item **有東西**
（checkout 沒有 `PACKAGE.json` ⇒ 不加 `-NoGameRoot` ⇒ 道具目錄載得進來）。

**② 而我在這個臂上犯了一個錯，它正好是這一類臂的陷阱**
```
第一次我用的是一張玻璃桌（`2/12/650`）⇒ **它的目錄條目 `alpha` 不是 true**
⇒ `OKSceneActor.cpp:595` 會把 `ItemAlpha` **直接設成 1** ⇒ **⇒ 那時不管有沒有這個 bug，差異都一定是 0**
⇒ **⇒ 那是一個會「確認」出正確結論、而理由完全錯的臂。**
```
⇒ 改用**目錄裡 `alpha: true` 的**立方體（`0/0/1`，`スフィア`那一族的基本體）重跑。

**③ 而重跑的讀數（`-Packaged` 起的 game 目標，pid 84408，已停）**
```
**受試**：立方體 `0/0/1`，scale 3，透明度 **1 → 0.25**
   ⇒ **changed_px 0，mean 0.0** —— **位元級相同**
**同一個道具、同一條路徑的阳性對照**：把它 `bVisible: false`
   ⇒ **changed_px 9,186，mean 4.81，最差 tile 253.0** ⇒ **⇒ 那條路徑**抓得到變化****
```
⇒ **⇒ 所以那個 0 是真的 0：**那個滑桿在 game 目標裡一個像素都不動****。
⇒ （先前在玻璃桌上的那一組 0 與它的阳性對照 41 px／mean 1.48 保留在紀錄裡，**但它不是證據**，理由見②。）

## 這一筆 bug 的定稿

**搜字：道具透明度滑桿 發布版無效**

| 欄位 | 內容 |
|---|---|
| **症狀** | **發布版（game 目標）裡，道具的「透明度」滑桿沒有作用**，時間軸上的 `itemAlpha` 也淡不掉 |
| **範圍** | 兩個使用者看得到的控制（`SOKStudioPanel.h:3179` 的滑桿 0..1 步進 0.05 ＋ `SOKStudioWindows.cpp:2865` 的時間軸屬性）；**而能淡的道具是 `154 / 2,447`（6.3%）**（`base_v1/studio_items.json` 裡 `"alpha": true` 的筆數／`items` 總數，`OKSceneActor.cpp:595`／`SOKStudioPanel.h:3178` 都看這個旗標） |
| **成因** | `KKPreviewRuntimeMaterials.inl:226` 的 `#if WITH_EDITOR` 讓淡出**只在編輯器那條路上實作**；game 目標走共用 parent ⇒ `Opacity` ＝ 貼圖 alpha，`_OKItemAlpha` 只用來選 recipe |
| **修法** | 一行：把那個部件 MID 的 `__OK_RuntimeRevealOverride` 設成 `ItemAlpha`（只在 `Part.ItemDraw` 分支），並拿掉 `:226` 的繞路 ⇒ **不必重烘** |
| **狀態** | **碼上確認 ＋ 畫面上確認（上面那一組讀數）**；**修法未施作、未建置** |

⇒ **而「兩個都是使用者看得到的控制」把它從一個隱藏瑕疵變成一個會被回報的 bug**
⇒ **而它不必重烘 ⇒ 可以獨立出貨，不必等那個材質包的決定。**

## 那一行修法落下去的時候，要一起帶的三件（2026-12-13）

**搜字：道具淡出 修法 落地前要帶的三件**

**① 那個旋鈕是共用的 ⇒ 那句話要寫在**碼裡**，不是只寫在報告裡**
```
`__OK_RuntimeRevealOverride` 人群的 reveal／tear 也在用
（`OKCrowdRuntimeScene.cpp:732`／`:860`／`:864`）
⇒ 那一行只在 `Part.ItemDraw` 的分支裡設，而旁邊要有這一句注解：
   **「這個旋鈕與人群 reveal 共用；Studio 裡沒有人群 reveal，所以現在不衝突 —— 而那不是保證。」**
```
⇒ **⇒ 一個「現在不衝突」的共用資源，那句話要放在**下一個人會讀到的地方**。**

**② 修完以後兩條路**行為一致，但不會逐像素相同** ⇒ 先寫明，免得被當成新 bug**
```
legacy（編輯器）那條走 `KKPreviewActor.cpp:6067-6069`：
   `main_item_studio_alpha` ＋ AlphaToMask ⇒ **`*= round(a×8)/8`**（把 alpha 量化成 8 階）
共用 parent 那條沒有那個量化（`RevealOpacity` 是連續的）
⇒ **⇒ 所以以後有人比「編輯器對打包」會看到一點差，而那是**預期的****
```
⇒ **⇒ 一個忠實／預期的行為要被保護：寫在這裡，下一個人才不會把它當成一個新缺陷去「修」。**

**③ 而「淡到 0 就整個不畫」是**正確行為**，不是另一個 bug**
```
`PrepareRuntimeSharedMaterial.cpp:245`：`clip(RevealOpacity - 0.000001);`
⇒ `ItemAlpha` ＝ 0 ⇒ 那個道具**整個不畫**
```
⇒ **⇒ 一個淡到 0 的道具**就該消失** —— 而這與「淡到 0 會發光」那個錯推正好相反。
⇒ **⇒ 明寫出來，下一個人才不會以為那是另一個缺陷。**

## 而那個臂差一點第二次死在同一個陷阱上（2026-12-13）

**搜字：受試對象能不能動 同分支對照 _Color 9176**

**① 我在落刀前又問了一次「它撥得動嗎」，而這一次問的是**更深一層****
```
`OKSceneActor.cpp:592` 的註解寫著：ItemAlpha 是 **「the materials are made with」** 的參數
⇒ **⇒ 那表示它是**載入前**的東西** ⇒ **⇒ 那滑桿事後動，到底會不會重建那個道具？**
⇒ **⇒ 如果不會，那我那個 0 又是**另一個理由**的 0** —— 而結論仍然會是對的。
```
⇒ **⇒ 所以那個 0 要第三個對照：**同一個分支裡的另一個參數****。

**② 那個對照挑了兩次**
```
**第一次挑錯**：`_ShadowColor`（就在 `_OKItemAlpha` 上面兩行）⇒ **也是 0 px**
   ⇒ **但那不是「路死了」** —— 那個立方體正面受光，**畫面上根本沒有陰影區**
   ⇒ **⇒ 一個在這個畫面裡**看不見**的參數，改它當然 0** ⇒ 對照不成立
**第二次**：`_Color`（同一個分支，`ColorNames[0]`；目錄說這個立方體 `colors[0] = true`）
   ⇒ **changed_px 9,176、mean 3.37、最差 tile 177.1** —— **立方體變紅了**
```

**③ 於是那個 0 有了三個方向的保護**
```
**量法會動**：`bVisible:false` ⇒ **9,186 px**
**受試對象會動**：同分支的 `_Color` ⇒ **9,176 px**（⇒ 那條重建路徑是活的，而那個分支**真的在跑**）
**而透明度 1 → 0.25** ⇒ **0 px**
```
⇒ **⇒ 所以那個 0 是**關於透明度自己**的** —— 不是關於量法、不是關於受試對象、也不是關於重建路徑。
⇒ （而 `OKStudioGameTests.cpp:1561` 本來就寫著 **「changing an item colour rebuilds it with the colour」**，
  **⇒ 那是同一件事的碼側證據，而我是先量到才回去找到它的。**）

## 修法落了，而在**同一個 venue** 驗過（2026-12-13）

**搜字：道具淡出 修法已施作 驗收兩欄**

**① 改了什麼**
```
`KKPreviewRuntimeMaterials.inl`
  ①拿掉 `:226` 那段 `#if WITH_EDITOR` 的繞路（淡出不再只在編輯器裡實作）
  ②做出 MID 之後：`if(Part.ItemDraw && Actor->ItemAlpha<1) Material->SetScalarParameterValue(
     TEXT("__OK_RuntimeRevealOverride"), Clamp(Actor->ItemAlpha,0,1));`
  ③描邊同樣跟著淡（人群對自己的描邊也是這樣做：`OKCrowdRuntimeScene.cpp:1910`）
而三句註解寫進**碼裡**：共用旋鈕的警告／兩條路不會逐像素相同／淡到 0 整個不畫是正確行為
```
**建置**：`may-build` 單獨跑 ⇒ `go`（結束碼 0）；**game Development 成功（75.8 s）**、
**editor 成功（33.1 s）**，都帶 `-MaxParallelActions=8`；用完 release 了 slot1。

**② 驗收·該變的（在 `-Packaged` 起的 game 目標裡，立方體 `0/0/1`）**
```
**1 → 0.25** ⇒ **changed_px 9,167**、mean 2.90、最差 tile 152.4  ⇐ **修法前是 0**
**1 → 0**    ⇒ **changed_px 9,186**、mean 4.81、最差 tile 253.0
   ⇒ **⇒ 而那與修法前「`bVisible:false`」那一組**數字完全相同**（9,186／4.81／253.0）**
   ⇒ **⇒ 所以「淡到 0」現在與「隱藏」**逐像素等價** —— `:245` 的 `clip`，正確行為**
```

**③ 驗收·該不變的**
```
**噪聲底**：同一狀態連拍兩張 ⇒ **0 px**（所以下面那個 18 不是抖動）
**人物的像素**：放一個角色在旁邊，淡那個立方體 ⇒ `changed_in 5,816`／**`changed_out 18`**（mean_out 0.03）
   ⇒ 那 18 個在立方體**上方**（384,168），落在她身上
**而那 18 個不是這個修法造成的**（當場分離）：
   把透明度設 **0.99**（配方照樣切成 ForgeStudio，而那個旋鈕幾乎是 no-op）
   ⇒ **18 px、mean 0.03、tile 4.7、同一個位置** —— **與 0.25 那一組逐項相同**
   ⇒ **⇒ 它來自既有的配方切換 `ForgeStudioOpaque → ForgeStudio`（深度寫入 → 混合），
      而那個切換在這個修法之前就存在。**
**人群 reveal**：那一行只在 `Part.ItemDraw && ItemAlpha<1` 時設，而人物的部件不進那個分支
   ⇒ **碼上隔開；而人群那一側**沒有實際量過**（這裡沒有人群場景）。**
```

**④ 所以這一筆的狀態**
```
**碼上確認 ＋ 畫面上確認 ＋ 修法已施作並在同一個 venue 驗過**
而未做的那一半：**人群 reveal 沒有實際跑過**、**編輯器那一條路沒有重新量**
（兩條路現在行為一致但不逐像素相同，理由見上：AlphaToMask 的 `round(a×8)/8`）
```

## 編輯器那一條也驗了，而它**糾正了我自己寫進碼裡的一句話**（2026-12-13）

**搜字：道具淡出 編輯器沒有回歸 兩條路逐項相同**

**① 為什麼要補這一趟（它是一個真的回歸風險）**
```
我拿掉了 `:226` 的 `#if WITH_EDITOR` 繞路
⇒ **⇒ 編輯器**不再**把淡出中的道具標 `Uncovered` ＋ `return 1`**
⇒ **⇒ 所以編輯器現在走的也是共用 parent 那條新路** ⇒ **⇒ 使用者工作的地方可能變了**
```
⇒ **而它的 venue 正是我們判定「對偵測這個 bug 會假通過」的那一個** —— 見下面那條規矩。

**② 讀數（checkout 的編輯器，同一個立方體 `0/0/1`）**
```
**1 → 0.25** ⇒ **9,167 px、mean 2.90、tile 152.4、(408,360)**
**1 → 0**    ⇒ **9,186 px、mean 4.81、tile 253.0、(360,360)**
⇒ **⇒ 與 game 目標那兩組**逐項完全相同**（連最差 tile 的座標都一樣）**
⇒ **⇒ 所以：**編輯器沒有回歸**，而兩條路現在畫出**同一張圖****
```

**③ 而它糾正了我寫進碼裡的一句話 —— 那句話是錯的**
```
我原本寫：「兩條路行為一致，但**不會逐像素相同**：編輯器那條有 AlphaToMask 的 `round(a×8)/8` 量化」
**而實測說不是** ⇒ 理由：**拿掉那個繞路之後，淡出中的道具在編輯器裡**根本不再走那條 legacy 圖****
   ⇒ **⇒ 那個量化壓根遇不上**（那條圖仍然用在**沒有共用家族**的部件上，但與淡出無關）
⇒ **⇒ 已照實測改正那句註解，並重建兩個目標（game 98.7 s、editor 31.6 s，都成功）。**
```
⇒ **⇒ 而這一筆的教訓**：**一句「預先寫下的差異」也是一個預測** ——
**它和任何預測一樣要被量一次，而它寫在**碼裡**，所以錯了的代價比寫在報告裡更高。**

**④ 而「人群 reveal」留成一個具名缺口**
```
**碼上隔開**：那一行只在 `Part.ItemDraw && ItemAlpha<1` 時設，而人物的部件不進那個分支
**而沒有實際量過**（這裡沒有人群場景）
⇒ **具名待辦：下一次動到人群場景的那一筆，順手量一次 reveal／tear 有沒有被影響。**
```

# 交付：**發布版 Studio 的「透明度」滑桿沒有作用**（2026-12-13，已修）

**搜字：交付 發布版 透明度滑桿 沒有作用**

| 欄位 | 內容 |
|---|---|
| **症狀** | 在 game 目標（發布版、打包版）裡，OK Studio 道具屬性面板的「透明度」滑桿**一個像素都不動**；時間軸上的 `itemAlpha` 同樣淡不掉 |
| **範圍** | 兩個**使用者看得到**的控制：`SOKStudioPanel.h:3179` 的滑桿（0..1，步進 0.05）＋ `SOKStudioWindows.cpp:2865` 的時間軸屬性。能淡的道具是 **154 / 2,447 ＝ 6.3%**（`base_v1/studio_items.json` 裡 `"alpha": true` 的筆數；`OKSceneActor.cpp:595` 與 `SOKStudioPanel.h:3178` 都看這個旗標，所以其餘道具本來就不該淡） |
| **成因** | `KKPreviewRuntimeMaterials.inl:226` 的 `#if WITH_EDITOR` 繞路：淡出**只在編輯器那條自己的圖上實作**。game 目標走共用 parent，那裡 `Opacity` ＝ 貼圖 alpha，而 `_OKItemAlpha` 只用來選 recipe（`KKRuntimeSharedMaterial.cpp:296`），值沒有到畫面 |
| **修法** | 一行：做出 MID 之後 `if(Part.ItemDraw && ItemAlpha<1) SetScalarParameterValue("__OK_RuntimeRevealOverride", Clamp(ItemAlpha,0,1))`，描邊同樣跟著淡；並拿掉 `:226` 的繞路。**不必重烘**（那個 ScalarParameter 烘在每一個共用 parent 裡） |
| **狀態** | **碼上確認 ＋ 畫面上確認 ＋ 已施作 ＋ 在 game 目標與編輯器兩邊各驗一次，兩邊逐項相同** |
| **具名缺口** | **人群 reveal 未實測**：那個旋鈕與人群的 reveal／tear 共用（`OKCrowdRuntimeScene.cpp:732`／`:860`／`:864`），碼上以 `Part.ItemDraw` 隔開、人物部件不進那個分支，而這裡沒有人群場景可量 ⇒ 綁在「下一次動到人群場景的那一筆」 |
| **一個被改正的預期** | 曾預先寫下「兩條路不會逐像素相同（編輯器那條有 AlphaToMask 的 `round(a×8)/8` 量化）」⇒ **實測相同**，因為淡出中的道具在編輯器裡已不再走那條 legacy 圖 ⇒ **註解已照實測改正** |

**讀數（同一個立方體 `0/0/1`，目錄 `alpha: true`）**
```
                     1 → 0.25                        1 → 0
**game 目標**    9,167 px／2.90／152.4／(408,360)   9,186 px／4.81／253.0／(360,360)
**編輯器**       9,167 px／2.90／152.4／(408,360)   9,186 px／4.81／253.0／(360,360)
**修法前**       **0 px**（而同分支的 `_Color` 是 9,176 ⇒ 那條路是活的）
**而 1 → 0 那一組**＝ 修法前「`bVisible:false`」那一組的**同一組數字** ⇒ 淡到 0 與隱藏逐像素等價
**噪聲底**：同一狀態連拍兩張 ⇒ **0 px**
**該不變**：人物在旁邊時 `changed_out 18`（mean 0.03）⇒ 把透明度設 0.99（旋鈕近乎 no-op）
          得到**逐項相同的 18**／0.03／4.7／同座標 ⇒ **來自既有的配方切換，不是這個修法**
```
⇒ **而這一筆不進那個材質包** —— 那個包是三件加兩個撤回、等使用者一個是非題，
**而這一筆**不必重烘**，所以它是獨立的。**

