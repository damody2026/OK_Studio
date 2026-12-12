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

