# `xukmi/MainAlphaPlus` 的最後一層覆蓋：設計筆記（2026-12-12）

協調者問四件。**第 4 問先答，而它的答案改變了另外三問的順序**：問題不在「c07 走錯了站台」，
也不只是「我們缺一支程式」，而是**我們根本沒有告訴 UE 那是一支 xukmi 的 shader**。

本筆記只讀碼，沒有實作。範圍：讀卡器／人群／街區共用的 `KKRuntimeSharedMaterial` 那條路。

---

## 第 4 問（先答）：我們已經有一個 `Xukmi*` 族，而它到不了

UE 這一側已經有兩個：

| recipe | 選它的 shader 名 | 狀態 |
|---|---|---|
| `XukmiItem` | `xukmi/MainItemPlus`（`KKRuntimeSharedMaterial.cpp:287`） | 程式、bindings、parent 都在，**而且到得了** |
| `XukmiEyeWhite=71` | `xukmi/EyeWPlus`（`:310`） | 程式、bindings、parent 都在，**而沒有任何卡到得了** |
| （無） | `xukmi/MainAlphaPlus` | **沒有登記**，所以落回 vanilla `main_alpha` |

而 `XukmiEyeWhite` 的 enum 注解自己寫著原因（`KKRuntimeSharedMaterial.h:28-31`）：

> `ok-extract` still keeps the prefab shader for every `xukmi/` switch but `MainItemPlus`
> (`accessories.rs me_shader_registration_derive`), so no card reaches it yet
> (`Docs/ERROR_LOG.md` 2026-12-08).

**所以阻塞的那一層在 Rust**：除了 `MainItemPlus`，每一個 `xukmi/` 的 Material Editor shader 切換，
我們都把 **prefab 原本的（vanilla）shader 名**往上送 ⇒ UE 拿到的是 `Shader Forge/main_alpha`
⇒ 它當然選 vanilla 的 recipe。

⇒ **兩個直接的後果**：
1. **就算今天把 `MainAlphaPlus` 的程式生成出來、recipe 加上去、parent 烘好，也不會有任何一張卡走到它**
   —— 因為送上來的名字還是 vanilla 的。**先做 UE 那一半是白做。**
2. **而有一個現成的試點**：`XukmiEyeWhite` 的 UE 那一半**已經完整**，只缺 Rust 那個名字。
   ⇒ **把 `EyeWPlus` 的登記打開，是一個一行的改動，而它立刻可以驗證整條路**
   （名字上來了嗎 → recipe 選對了嗎 → parent 找得到嗎 → 畫面變了嗎），
   **而這一切都不必先生成任何新程式。**

**⇒ 建議的順序**：**先用 `EyeWPlus` 證明那條路（一行，Rust，A 線），再投資 `MainAlphaPlus` 的程式。**
若 `EyeWPlus` 那一行打開之後路不通，那麼 `MainAlphaPlus` 的程式生出來也不通，而我們會在**便宜**的那一步
知道。這正是「一支臂要先證明它在那條路上」用在一個還沒開始的工作上。

---

## 第 1 問：那一步該落在哪裡

**不要改 vanilla `main_alpha` 的 recipe。** 影響面是整批衣服：`ForgeAlphaMasked=2` 與
`ForgeAlphaTranslucent=3` 是兩個最常用的 recipe，而 `main_alpha` 另外還掛著一整套 depth pass 機制
（`KKRuntimeSharedMaterial.cpp:915-991`、`KKRuntimeSharedMaterial.h:38-62`、
`OKCrowdRuntimeScene.cpp:119-900` 的人群版本、`KKPreviewActor.cpp:3880`／`:11513` 的 bias 實例）。
動它會同時動到讀卡器、人群與街區三個場。

**⇒ 加一個專屬 recipe，照現有的模式。** 那個模式已經有十個實例：`Tools/` 下
`generate_runtime_forge_{eye,eyew,hair,nose}.lua`、`generate_runtime_kkut s.lua`、`generate_runtime_kkuss.lua`、
`generate_runtime_koikano_{eye,eyew}.lua`、`generate_runtime_outlines.lua`、`generate_runtime_studio_alpha.lua`，
產物進 `SharedShaders/` 並由 `AdditionalMaterialPrograms.inl` 收進來（`:68-69`、`:84-85` 就是兩個 Xukmi 的）。
⇒ **這一格不需要新機制，只需要再走一次那個模式。**

## 第 2 問：要交付什麼

從原作那支 pixel program 讀到的（`--index 6`，sha `9770f471…`）：
`o0.xyz = 著色×(1-a) + (t12.rgb × cb0[46].rgb × cb0[47].x)×a`，而 `a = t12.w × cb0[46].w`。

* **顏色**：`cb0[46].rgb` 與卡的 `skinMainColor` 每通道在 2.5% 內（B 線量的）⇒ **從卡送**，
  而那是 Rust 那一側的工作（牽到 A 線）。
* **`t12`**：**未讀**。它在我們這一側是什麼、拿不拿得到，我沒有量過 —— 而這是這一格最需要的那個讀數。
  具體要讀的是：**那支 program 的 `cb0[n]` 名字與 `t12` 的 slot 名**，而那要把扁平表接到
  parsed form 的 `m_ConstantBuffers`（協調者先前裁定那個接合**不必做**，改由 B 線 dump 材質的完整屬性表）
  ⇒ **所以這一問的下一步是 B 線那張屬性表，而不是我再讀一次 DXBC。**
* **而 `cb0[47].x` 沒有 saturate** ⇒ 它可以大於 1 ⇒ 交付時不要自己夾。

## 第 3 問：烘焙期還是執行時

**烘焙期。** 照那張兩欄表（`KKRuntimeSharedMaterial.cpp` 檔頭）：一個**新 recipe** 要的
`OKRuntimeSharedMaterial{Varyings,Program,Layout}`、`...ParentName`、`...BlendMode`、`...Translucent`、
`...TwoSided` **全部在烘的那一欄** —— 由 `Tools/GpuPoseAudit/.../PrepareRuntimeSharedMaterial.cpp:263`
寫進 `/Game/IndependentResources/RuntimeMaterials/`。
⇒ **所以它與重烘那件事是同一個成本結構，要一起排**（協調者要的就是這一句）。
⇒ 而 `XukmiEyeWhite` 的注解說它的 parent 是「baked into the current roots with `-MissingOnly`」
⇒ **`-MissingOnly` 是現成的做法：只烘缺的那一個，不重烘整批** ⇒ **這讓第 1 問那個「加一個 recipe」
的烘焙成本遠低於那個被擱置的全量重烘。**

---

## 沒做的那一半（明寫）

* **`t12` 是什麼、我們有沒有** —— 沒讀，等 B 線的屬性表。
* **`EyeWPlus` 那一行打開之後會不會真的通** —— 沒試，而那正是建議的第一步。
* **幾個部件走 vanilla `main_alpha`** —— 沒數。第 1 問的結論不靠這個數
  （它靠的是 `main_alpha` 掛著三個場共用的 depth pass 機制），但那個數若要，一趟 CLI 就有。
* **`cb0[46]`／`cb0[47]` 的真實屬性名** —— 沒有，見第 2 問。

---

## 修正（2026-12-12，比上面那一節晚）：那個阻塞的機制不是「只有 `MainItemPlus` 被特別處理」

上面引的 UE enum 注解（`KKRuntimeSharedMaterial.h:28-31`）說的是**症狀**。讀了 Rust 那一側之後，
機制是一張**資料檔的閘**：

`accessories.rs:325-343` 的 `me_shader_default_list` 讀 **Material Editor 自己的
`KK_Plugins.Resources.default.xml`**（從 `kks_decomp\plugins\KKS_Plugins\KKS_MaterialEditor` 或
`kk_decomp\plugins\KK_Plugins\KK_MaterialEditor`），而 `me_shader_registration_derive:451` 的
`registered` 就是「這個 shader 名在不在那張清單裡」。清單讀不到時（`why=no-list`）**什麼都接受**。

⇒ **所以有兩道閘，而它們是不同的失敗，修法也不同**：

| 閘 | 日誌長什麼樣 | 意思 | 修法 |
|---|---|---|---|
| A | `registered=false` | **那張清單沒有這個名字** ⇒ 我們拒絕這次切換，留著 prefab 的 shader | 要接受它，就是決定「接受 Material Editor 自己沒登記的 shader」—— **一個設計決定，不是一行** |
| B | `registered=true` 而 `became=` 一支 Forge 替身 | 接受了，然後被映射成站台 | 加那一族的 recipe（本筆記上半的工作） |

而那一行日誌（`accessories.rs:1026`）**同時印 `registered=` 與 `became=`**，而注解明寫
`became=` 是賦值**之後**才讀的，正是為了分開這兩者。

⇒ **所以「c08 的 `want=xukmi/SkinPlus registered=false` 是不是同一個機制」這一問，光讀碼答不了，
而那一行日誌已經答得了**：
* c07 的 `MainAlphaPlus` 若是 `registered=true` ＋ `became=` 替身 ⇒ 閘 B ⇒ 與 c08 **不同格**；
* 若兩張都是 `registered=false` ⇒ 閘 A ⇒ **同一格，兩個症狀**，而那一格的標題是那張 `default.xml`。
⇒ **這是 A 線手上那條線的一個欄位讀數，不是我該斷言的。**

### 而上半那個「一行的試點」要收回措辭

上半寫「打開 `EyeWPlus` 的登記是**一行**」。**若 `EyeWPlus` 不在那張 `default.xml` 裡，那就不是一行**
—— 它是閘 A，而閘 A 的「打開」是一個設計決定（接受 MaterialEditor 自己沒登記的 shader，
而那會一併放進別的沒登記的名字）。
⇒ **試點的前置因此有兩個數，而兩個都是 A 線的讀數**：
1. **有哪張卡要求 `xukmi/EyeWPlus`**（協調者已派）；
2. **而它的 `registered=` 是什麼** ⇒ `true` ⇒ 試點確實便宜；`false` ⇒ **試點要換成 `MainItemPlus` 當正對照**
   （協調者的③分支），因為打開閘 A 不是一個試點，是一個決定。

## 烘焙那個成本是**兩個**，不是一個（協調者 2026-12-12 的裁決）

| 動作 | 影響面 | 誰批 |
|---|---|---|
| **增補**一個新 parent（`-MissingOnly`） | 不動任何既有資產；範圍是一個新名字；刪掉那個資產就回到今天（可逆） | **協調者**，在試點證明路通之後 |
| **重烘**既有 parent | 重寫三組共用的 `/Game/IndependentResources/RuntimeMaterials/`，會影響別組 | **使用者**（原本那條線不變） |

⇒ 所以本筆記第 3 問的「烘焙期」要讀成**增補**那一欄，而不是那個被擱置的全量重烘。

---

## 閘 A 不是一個設計決定，是**我們只讀了原作兩個註冊來源中的一個**（2026-12-12，讀原作碼）

協調者問能不能把閘 A 從「要不要接受沒登記的 shader」變成一個量測。**比那更好：它是一個讀數，而且讀完了。**

**原作的閘**（`kk_decomp/.../MaterialEditorAPI/MaterialAPI.cs:604-616`）:
```csharp
MaterialEditorPluginBase.LoadedShaders.TryGetValue(shaderName, out var value);
if (value?.Shader == null) { Logger.Log(...); return false; }
```
⇒ 原作問的是「**這一局載入了它嗎**」。

**而那張字典有兩個來源**（`KK_Plugins.MaterialEditor/MaterialEditorPlugin.cs:330-360`）：
1. 外掛自己內嵌的 `KK_Plugins.Resources.default.xml` → `LoadXML(...)`；
2. **然後 `foreach (Manifest value in Sideloader.Manifests)`，取 `Root.Element("MaterialEditor")`
   （或 `"KK_MaterialEditor"`）→ 再 `LoadXML(...)`** ⇒ **每一個 zipmod 的 manifest 都能註冊 shader。**

**而我們的閘 A 只讀第一個。** 所以差集不必量，它就是「被 zipmod manifest 註冊的那些名字」——
而那正好是我們在追的那一族。直接讀那個 zipmod 的 manifest（`[xukmi][KK] Vanilla Plus v1.3.1.zipmod`）：

```
<KK_MaterialEditor> 一節，註冊 14 支：
  xukmi/EyePlus          xukmi/EyeWPlus         xukmi/HairFrontPlus   xukmi/HairPlus
  xukmi/MainAlphaPlus    xukmi/MainAlphaPlusTess xukmi/MainItemAlphaPlus xukmi/MainItemPlus
  xukmi/MainOpaquePlus   xukmi/MainOpaquePlusTess xukmi/SkinPlus       xukmi/SkinPlusReflect
  xukmi/SkinPlusTess     xukmi/SkinPlusTessReflect
```

⇒ **結論，而它把兩格併成一格**：
* **原作在裝了這個 zipmod 的機器上，`LoadedShaders` 有這 14 支；我們的 `default.xml` 一支都沒有**
  ⇒ 我們拒絕全部 14 支。
* ⇒ **c07 的 `MainAlphaPlus` 與 c08 的 `SkinPlus` 是同一格的兩個症狀**，而那一格的標題是
  **「我們沒有讀 zipmod manifest 的 `<MaterialEditor>` 區塊」**。
* ⇒ **而這不是產品決定，是一個缺陷**：讀那個區塊就是實作原作的第二個註冊來源，不是「放寬一個閘」。
  （我上一節寫的「打開閘 A 是一個設計決定」**錯了** —— 它之所以看起來像決定，是因為我以為我們那張清單
  就是原作的清單。）
* ⇒ **而 `MainItemPlus` 是唯一例外的原因也清楚了**：有人把需要的那一個名字特例化了，而不是去讀那個來源。

### 於是試點那一題也不必跑了

`EyeWPlus` 在那 14 支裡 ⇒ 我們的 `registered=` 對它必然是 `false` ⇒ 照協調者的分支本來要「換
`MainItemPlus` 當正對照、而那個決定等使用者」。**但既然閘 A 是缺陷而不是決定，順序變成**：
1. **讀 zipmod manifest 的 `<MaterialEditor>`／`<KK_MaterialEditor>` 區塊**（Rust，A 線；我們已經在
   解析這些 manifest 拿 GUID，所以來源已經在手上）；
2. 那之後 `EyeWPlus` 自然 `registered=true`，而 `XukmiEyeWhite` 那一族**立刻**有車走到它
   ⇒ **那就是試點，而且不必先做任何決定**；
3. **再**投資 `MainAlphaPlus` 的程式與 parent（`-MissingOnly` 增補）。

**仍然沒做的**：那 14 支裡我們有幾支有 recipe（目前只有 `MainItemPlus` 與 `EyeWPlus` 兩支），
所以第 1 步之後會有一批 `registered=true` 而 `became=` 替身的名字 —— **那是閘 B，而它的量就是那張清單。**

