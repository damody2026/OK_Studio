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

---

## 更正（2026-12-12，第二次）：**我們確實讀 zipmod manifest 的註冊** —— 上一節那個結論是錯的

上一節寫「我們的閘 A 只讀 `default.xml`，所以差集就是被 zipmod manifest 註冊的名字」。**錯。**
`accessories.rs:640-660` 就在解析 manifest 區段裡的 `<Shader … AssetBundle="…">`，取出 bundle 名、
在 zipmod 裡找那個 bundle（`mods::zipmod_bundle_named`）—— 那條路存在，而它的結果就是日誌上的
`why=tree-usable`／`tree-cached`／`tree-no-usable-registration`。

**真正的閘是 `usable`，而它問的是「UE 有沒有那支程式」**：
```rust
let usable = if XUKMI_WITH_UE_PROGRAM.iter().any(|n| shader.eq_ignore_ascii_case(n)) {
        crate::unity::shader_bundle_has_dxbc(&bundle, shader)        // MainItemPlus, EyeWPlus
    } else if shader.to_ascii_lowercase().starts_with("xukmi/") { false }   // 其餘 xukmi/* 一律拒
    else { crate::unity::shader_bundle_has_legacy_dxbc(&bundle, shader) };
```
而那條注解自己說明了為什麼（`:647-650`）：這個條件**刻意**從 `XUKMI_WITH_UE_PROGRAM` 拼出來，
因為手寫的那一版「refused `xukmi/EyeWPlus` for months after UE grew its program（measured 2026-12-11）」。

**而拒絕本身是有記載的政策**，不是缺陷（`:557-572` 的 `ME_SHADER_HELD`）：
> **a recipe we can draw beats a name we cannot.** We have neither shader, so writing its name
> reproduces nothing and loses the recipe we have.

而它帶著量測：28/101 張 OK 卡的臉會為此離開 `Shader Forge/main_skin`，c08 的四個 `EyeWPlus` 部件
曾經變成泛用的 `Material_N`。**所以那一列是「功能缺口連它的大小」，不是一個 fallback 的選擇。**

⇒ **所以上一節的三個結論各要改**：
1. **「我們只讀一個來源」撤回** —— 兩條路都在，而閘在 `usable`；
2. **「這是缺陷不是決定」撤回** —— 它是一個**具名的刻意差**，理由與代價都寫在碼裡；
3. **而那 14 支的清單仍然有用** —— 它是 `LoadedShaders` 那一側的全集，而我們的 `XUKMI_WITH_UE_PROGRAM`
   是其中兩支 ⇒ **差集 12 支，而那 12 支的每一支要的是「UE 的一支程式」。**

**而我這個錯的形狀值得記**：我 grep 到 `me_shader_default_list` 就下了結論，而那是那支函式的
**第一個**出口；真正決定的是第三個。**同一支函式今晚讓我過度結論兩次。**

## 併格撤回，而 c07 的標題要改（A 線 `e2006d761` 的數）

| 卡 | `want=` | 筆數 | `why=` | `registered=` | 它其實是什麼 |
|---|---|---:|---|---|---|
| c08 | `xukmi/EyeWPlus` | 4 | `tree-usable`／`tree-cached` | **true** | **已經通了**（12-11 之後） |
| c07 | `xukmi/MainAlphaPlus` | 4 | `xukmi-standin` | **true** | **接受了，走具名替身** |
| c08 | `xukmi/SkinPlus` | 1 | `tree-no-usable-registration` | false | 唯一真正被拒 |
| c03、c09 | `xukmi/HairPlusTess` | 2＋2 | 同上 | false | 同上 |
| — | `xukmi/MainItemPlus` | **0** | — | — | **12 張裡一張都不問** |

⇒ **c07 不是「落回 vanilla」，是「我們接受了它，而我們的替身不完整」**（`why=xukmi-standin`）
⇒ 那一格的標題要那樣寫。
⇒ **而併格撤回**：c07（接受＋替身不完整）／c08 的 `EyeWPlus`（已通）／c08 的 `SkinPlus` 與
c03、c09 的 `HairPlusTess`（具名的刻意差）是**三個**機制。
⇒ **而閘 A 要核的只剩三個名字**（`SkinPlus`、`HairPlusTess`，共 5 筆），不是一張清單。

## `MainAlphaPlus` 的前置滿足了，而修好它畫面會**變差**

c07 有 4 筆 `registered=true` 走具名替身 ⇒ **有車** ⇒ 協調者批准加那個專屬 recipe，
烘焙面走**增補**（`-MissingOnly`，不動既有資產）。等 A 線回答兩個輸入（`t12` 在我們這側是什麼、
拿不拿得到；`cb0[46].rgb` ＝ 卡的 `skinMainColor` 送不送得出）**再開工，不要先生成**。

**而一件要寫進將來那筆提交訊息裡的事**：**補上那一層染色覆蓋之後，我們的畫面會變差**（多一層覆蓋），
而**目標是 KK 卡的還原度，「我們比較好看」不是政策** —— 寫下來，免得將來有人把它當成退步回退掉。

---

## 第三次更正，而這一次是**那件工作已經做好了**（2026-12-12）

協調者派 A 線「讀 zipmod manifest 的 `<MaterialEditor>`／`<KK_MaterialEditor>` 區塊」，
並要它保留原作那個 `v?.Shader != null` 的語意邊界。**兩件在碼裡都已經有了**：

* **兩個元素名都讀，而且世代切分也在**（`accessories.rs:865-885`，`me_manifest_sections`）：
  KK 安裝讀 `["MaterialEditor", "KK_MaterialEditor", "KKS_MaterialEditor"]`，
  KKS 安裝讀 `["MaterialEditor", "KKS_MaterialEditor"]` —— 而 `:626-628` 的注解正是原作那個行為
  （「MaterialEditorPlugin.LoadXML reads only MaterialEditor and KKS_MaterialEditor manifest children.
  A KK_MaterialEditor section may contain a perfectly valid D3D shader but is ignored by the KKS plugin.」）。
* **「遊戲載不載得起來」也已經是自己的出口**（`:620-623`）：`me_shader_game_loads(...) == Some(false)`
  ⇒ `why=tree-game-loads-false`，注解寫「A registration the game's MaterialEditor cannot load leaves
  the prefab shader」，而它有自己的開關 `OK_ME_SHADER_LOADS`。
  **那就是原作 `if (value?.Shader == null) return false;` 的對應物。**

⇒ **所以拒絕那 12 支 `xukmi/*` 的，只剩 `usable` 裡的 `else if starts_with("xukmi/") { false }`**
—— 也就是**「我們沒有那支 UE 程式」**，而那正是 `ME_SHADER_HELD` 寫下的政策。
⇒ **A 線那一件是空工**（**它要讀的來源、它要守的邊界，碼裡都有**），
**而那 12 支真正缺的是 UE 的程式 —— 那在我這一側。**

### 於是這一格的工作面變得很乾淨

| 要做的 | 在哪一側 | 狀態 |
|---|---|---|
| `MainAlphaPlus` 的 recipe ＋ parent（`-MissingOnly` 增補） | 我（UE） | 協調者已批，等 A 線回答 `t12` 與 `skinMainColor` 兩個輸入 |
| 其餘 11 支的 UE 程式 | 我（UE） | 未排；每一支就是再走一次那十個生成器的模式 |
| 讀 manifest 區塊 / 守 `Shader != null` | — | **已經有了，不必做** |
| 參考機的 `LoadedShaders` 量測 | — | **不必量**（判準在碼裡讀到了） |

---

## 一支 UE 程式要多少工，數出來的（2026-12-12）

協調者要一個數來決定一次做幾支。數的是現有兩支 xukmi 族與那十個生成器的足跡，**不是做過一支的經驗**
—— 所以它是一個足跡估算，誤差在「那支 shader 有多複雜」上。

**(1) 生成器：已經有一支 xukmi 專用的。** `Tools/generate_runtime_xukmi_eyew.lua` **120 行**；
同類的單一 shader 生成器 65–89 行（`forge_eyew` 71、`studio_alpha` 65、`forge_hair` 89）。
兩支大的（`kkuss` 288、`kkuts` 278）是多 shader 家族，不是這裡的形狀。
⇒ **一支新的 xukmi 程式＝照抄那 120 行、換 shader 名與那一族的 slot 對應。**

**(2) 產物是生成的，不是手寫的**，而大小跟著 shader 的複雜度：
`XukmiEyeWhiteBindings.inl` 24 行／`Program.inl` 42 行；`XukmiItemBindings.inl` 163／`Program.inl` 463。
⇒ `MainAlphaPlus` 的 pixel program 有 299 行 asm、13 張貼圖、6 個 CB ⇒ **預期落在 `XukmiItem` 那一側
（300–500 行），而那些行不必人寫。**

**(3) 手寫的落點：8 個檔，而其中 2 個是生成的。** 以 `XukmiEyeWhite` 為樣本（20 處引用）：
`KKRuntimeSharedMaterial.h`（enum 一項＋它的注解）、`KKRuntimeSharedMaterial.cpp`（recipe 對應一行、
layout／varyings／blend mode／two-sided 各一項）、`AdditionalMaterialPrograms.inl`（兩行 include）、
`KKRuntimeShadowSubmit.cpp`（陰影那一族的歸類）、**加它自己的一支 spec（`KKRuntimeXukmiEyeWhite.spec.cpp`）**。

**(4) 再加一個增補的 parent**（`-MissingOnly`）與 UE 兩個目標的建置。

### 於是排程的建議是**整批做**，而理由是成本的形狀

**每一支自己的工很小且幾乎固定**（抄一個 120 行的生成器、四個檔裡各一兩行、一支 spec），
**而烘焙與兩個目標的建置不管加 1 支還是 6 支都是同一份成本** ⇒ **分六次做要付六次烘焙與六次雙目標建置。**
⇒ 建議：**`MainAlphaPlus` 與 `SkinPlus` 一批**（前者有 4 筆、後者有量過的畫面後果），
**其餘 10 支按「有幾張卡要它」排，而沒有車的排最後**，並盡量併進同一批的烘焙。

**明寫不確定的那一半**：我沒有實際做過一支，所以 (1)(3) 是從兩支既有的足跡推的；
真正會變的是「那一族的 slot 對應」要讀多少 —— `MainAlphaPlus` 的 `cb0[46]`／`cb0[47]` 的真名還沒有，
而那是 A 線那兩個輸入之一。

## `SkinPlus` 的「前」已經拍好（B 線 `888136e80`／`f5a0037f2`）

**原作用 `xukmi/SkinPlus` 畫 c08 的 `cf_m_eyeline_00_up`**，而同卡正對照是 kage／sirome／mayuge 走
`EyeWPlus` ⇒ **原作載入了也套上了**（順手答掉 `v?.Shader != null` 那個殘留：資產真的載入並畫了）。

取景 `C08EyeW_854db7dfe_1212`，0.67、head、dy +4：

| | n | 均值 | sd | 分位 | 每列最暗點 |
|---|---:|---:|---:|---|---|
| 原作 L | 863 | 58.8 | 19.6 | 22/69/83 | **暗核 20–51 @ x644–704** |
| 我們 L | 675 | 67.9 | 10.3 | 47/72/83 | 108–122 |
| 原作 R | 880 | 58.6 | 20.5 | 17/69/85 | 同上 |
| 我們 R | 657 | 68.3 | 10.0 | 47/72/83 | 108–122 |

⇒ **我們約 9 淺、散度一半、面積少 24%，而且缺那個暗核。**
⇒ **所以那 12 支不是一張均質的待辦清單**：`SkinPlus` 是其中唯一**畫面後果已經量過**的一支，
而那個後果是「缺一個暗核」，不是「色差一點」。
⇒ **而驗收是同一個取景、同一個方法再拍一次** —— **一支程式配一張「前」，那是最省的一次驗收。**

---

## 動工之前寫下來的兩個預測（2026-12-12，協調者要求）

這一批是 `MainAlphaPlus` ＋ `SkinPlus`，而**協調者只批有車的這兩支**，其餘十支等卡。
**理由不是保守，而是今晚自己付過的那筆錢**：`XukmiEyeWhite` 的 UE 那一半早就建好了，
而 Rust 那一側拒絕它**好幾個月沒有人發現** —— 因為沒有東西走到它
（`accessories.rs:646-653` 自己的注解：「refused `xukmi/EyeWPlus` for months after UE grew its
program（measured 2026-12-11）」）。
⇒ **一支建好而沒有車的程式不是「先放著備用」，是一個沒有人會發現它壞了的元件。**
⇒ 那十支的條件寫成可執行的一句：**「當某一支出現在任何一張我們量測的卡的 `want=` 裡時，它進下一批」**
—— 而那句話同時說出為什麼不是現在：**它現在沒有驗收方法**（沒有車 ⇒ 建完之後綠燈與紅燈是同一個畫面）。

### 預測一：c08 的 `cf_m_eyeline_00_up`（`SkinPlus`）—— 有「前」，可直接證偽

取景就是 B 線那一張：**`C08EyeW_854db7dfe_1212`，0.67、head、dy +4**，同一方法再拍一次。

| 量 | 現在（我們） | 原作 | **預測落點** |
|---|---:|---:|---|
| 每列最暗點（x644–704） | 108–122 | **20–51** | **掉到 60 以下**（出現暗核） |
| sd（L／R） | 10.3／10.0 | 19.6／20.5 | **升到 15 以上** |
| 均值（L／R） | 67.9／68.3 | 58.8／58.6 | **降到 63 以下** |
| n（L） | 675 | 863 | **升到 750 以上**（面積少 24% 要收斂） |

**而四項各自可證偽**：暗核沒出現 ⇒ 那一層不在這個部件的路上（先查 recipe 選到了沒有）；
暗核出現而均值沒降 ⇒ 它畫在錯的位置；n 不動 ⇒ 遮罩或 alpha 那一側還有一個差。

### 預測二：c07 的 `cf_m_sirome_00`（`MainAlphaPlus`）—— **還缺一張「前」**

原作那支 program 的最後一步是 `o0.xyz = 著色×(1-a) + (t12.rgb × cb0[46].rgb × cb0[47].x)×a`，
而 `a = t12.w × cb0[46].w`；而 `cb0[46].rgb` 與卡的 `skinMainColor` 每通道在 2.5% 內。
⇒ **預測：眼白區會多一層跟著卡的 `skinMainColor` 的染色覆蓋，而我們現在完全沒有那一層**
⇒ 方向是**往原作靠**，而若 `cb0[47].x > 1` 它可以比飽和更亮（那一項沒有 saturate）。

**而這一個目前證偽不了，因為沒有「前」**：B 線量的是眼線，不是眼白。
⇒ **所以動工之前要補一張**：**c07、`cf_m_sirome_00`、與預測一同一個方法（同取景族、同 0.67/head/dy）**
⇒ 已向協調者請求。**一個預測沒有「前」就不是預測，是一句話。**

### 而這一批修好之後，我們的畫面會**變差**

多一層染色覆蓋、多一個暗核 ⇒ **看起來更暗、更雜。目標是 KK 卡的還原度，「我們比較好看」不是政策。**
這一句要進那一批的提交訊息，免得將來有人把它當成退步回退掉。

### 估算要回填

那個「一支程式多少工」的估算（生成器 120 行、產物 300–500 行生成、手寫 8 個檔其中 2 個生成、
一個增補 parent、兩個目標建置）**是從兩支既有的足跡推的，我沒有做過一支**。
⇒ **做完 `MainAlphaPlus` 之後要把實際值回填一次** —— 尤其「那一族的 slot 對應要讀多少」那一項，
那是唯一真正會變的。**一個估算只有在被回填過之後，下一次才可信。**

---

## `skinMainColor` 的交付：UE 這一側**有**接收點，缺的是材質路徑上的消費者

協調者轉述 A 線說「`skinMainColor` 卡側有、`ffi.rs` 有 FFI、而 **UE 那一側沒有接收點**」。
**後半不準確，而那個差別決定我要寫什麼**：

* **FFI 在**：`ok_card_skin_color(card, out)` —— 它的注解就寫著
  「A card's skin colour (ChaFileBody.skinMainColor, sRGB RGBA as the card stores it)」。
* **UE 的包裝也在**：`KKRustExtract.h:182` 宣告了它（「A card's skin colour (skinMainColor, sRGB as the
  card stores it); false without a card」）。
* **而已經有一個消費者**：`OKHScene.cpp:1013`，`HandCtrl.Init` 用它給撫摸的手上色。
⇒ **所以缺的不是接收點，是材質路徑上的消費者** —— 那條路上沒有人去問那個顏色。

### 而正確的形狀有現成的先例，不要從材質路徑去叫卡層的 FFI

`accessories.rs` 的 `mark_main_opaque_plus` 就是這一族的樣板：**Rust 把顏色寫進那個材質自己的 values**
（`MAIN_OPAQUE_PLUS_MARK = "__OK_MainOpaquePlus"`，並給它 `_ReflectCol`），
**而 UE 的 uniform 填值從 `P.Values.Find(...)` 讀它**（`KKRuntimeSharedMaterial.cpp` 裡那一整段就是這樣）。

⇒ **所以 `MainAlphaPlus` 要的不是「UE 去讀卡」**，而是：
1. **Rust 側**（A 線）：在那個材質的 values 裡放 `skinMainColor`（照 `mark_main_opaque_plus` 的做法，
   用一個具名的 key），**而 sRGB／線性那一步要講明是在哪一邊做的** ——
   `ok_card_skin_color` 的注解說它給的是**卡存的 sRGB**，而 `cb0[46].rgb` 是 shader 收到的值；
2. **UE 側**（我）：在那一族的 uniform 填值裡把那個 value 接到 `cb0[46].rgb` 對應的 slot。

⇒ **這讓 A 線那個輸入從「送不送得出」變成「放在哪一個 key、哪一邊做色彩空間轉換」** —— 兩個都是小問題。
⇒ **而 `t12` 仍然是未答的那一個**（那張貼圖在我們這側是什麼、拿不拿得到），而它是真正的未知。

---

## 預測二改寫：那一層改的是**色相**，不是亮度（B 線 `6d84d3d3a` 的「前」）

**條件**：讀卡器 `C07EyeW_854db7dfe_1212`，F 建置 `854db7dfe`、`OK_EYES_OPEN_MAX=0.67`、head、
`--offset -5.92`、Tonemapper 0、dy 2。原作側 `C07EyeHide_1212`（sirome-hidden 臂）。
**我們今天的眼白走 `M_ForgeAlphaMasked_Flat`（替身），在 Mouth_13／Mouth_14 兩個 slot 上。**

| | n | RGB | luma 均值／sd | 最亮 |
|---|---:|---|---|---|
| 原作（hide diff >12、侵蝕 3） | 1,555 | **252,227,219**（R−B **33**） | 232.1 / 0.8 | 255,232,224 |
| 我們（亮度 ≥226 且飽和 ≤12） | 13,868 | **237,234,232**（R−B **5**） | 234.2 / 1.3 | **255,251,247** |

⇒ **兩側亮度幾乎相同，而差別全在色相** —— 而**我們的最亮值比原作還高**。
⇒ **所以我原本那個落點 (b)「最亮通道要超過 `_MainTex` 那一格」是錯的方向**：原作不是更亮，**是更暖**。
（上一節從三點取樣推的「`cb0[47].x > 1`」仍然可能為真，但它**在畫面上不表現為更亮** ——
R 已經飽和，而那一項的效果吃在 G／B 被壓低上。）

### 改寫後的三個落點（各自可證偽）

| 量 | 現在（我們） | 原作 | 預測落點 | 它失敗說明什麼 |
|---|---:|---:|---|---|
| **R−B** | 5 | **33** | **升到 25 以上** | 不動 ⇒ 顏色沒接上（先查 recipe 選到了沒有） |
| **luma 均值** | 234.2 | 232.1 | **留在 230–236** | 掉到 220 以下 ⇒ 我們把它當乘法做了，而它是覆蓋 |
| **最亮** | 255,251,247 | 255,232,224 | **G／B 降到 240 以下** | R 掉下來 ⇒ 色相轉錯方向 |

⇒ **而第四個落點（色相隨卡走）仍然成立且最便宜**：換一張 `skinMainColor` 不同的卡，眼白的 R−B 要跟著動。
⇒ **驗收用色相判準（R−B、飽和），不用 n** —— B 線明寫兩側面積不可比（見下）。

### 而 B 線發現一個**不是我的**差異，要獨立記一格

**眼睛區的窗口對不齊**（dy 5–11、SAD 高），而**眼睛以外全部對齊在 dy 1–4**
⇒ **我們的眼睛開口與黑色眼線外框明顯比原作大／更外** ⇒ **那是 c07 的另一個差異，與這支 shader 無關**，
而它正是「兩側面積不可比」的原因（我們 n=13,868 對原作 1,555）。
⇒ 交協調者開一格；**而它也說明為什麼這一批的驗收不能用面積。**

---

## 動工前兩個檢查（2026-12-12）

### (1) `xukmi/SkinPlus` 的 DXBC **在**，那條路成立

`dump_shader_stage.lua --zipmod <Vanilla Plus> --member abdata/chara/xukmi/shaders/vanillaplus.unity3d
--shader xukmi/SkinPlus --list` ⇒ **14 支 sub-program**，其中
`[1] fragment keywords=[] sha256=fcd52ab2…`、`[6] fragment keywords=[] sha256=034a95db…`，
另有 `SHADOWS_SCREEN`／`VERTEXLIGHT_ON`／`SHADOWS_DEPTH`／`SHADOWS_CUBE` 的變體。
⇒ **所以 `shader_bundle_has_dxbc` 對它會是真，而生成器抄得到它要的那一支。**
⇒ （這是「投資一個新元件之前，先證明它建好之後有東西走到它」的另一半：**也要先證明它建得出來。**）

### (2) 那個 key 的色彩空間：現有消費者把「卡存的 sRGB」收進一個 `FLinearColor`

`OKHScene.cpp:1013`：
```cpp
TArray<FLinearColor> Colors; FLinearColor Skin; bool bMale=false;
if(Item->TryGetBoolField(TEXT("male_colour"),bMale)&&bMale&&Gallery
   &&FOkSession::CardSkinColor(Gallery->PartnerCardPath,Skin)) Colors.Add(Skin);
```
而那個 FFI 的注解寫著 **「sRGB RGBA as the card stores it」** ⇒ **一個存值被放進一個叫 `FLinearColor`
的容器裡**。
⇒ **這是一個問題，不是一個結論**：`FOkSession::CardSkinColor` 有沒有在裡面轉換**我沒讀**。
⇒ **而它決定 key 的命名**：若它不轉，那同一個 FFI 會被兩種用法讀（手的顏色用存值、材質路徑要線性值）
⇒ **那就要在 key 的名字上分開**，而不是讓第二個使用者去猜。
⇒ **下一個讀數**（便宜、我自己做）：`FOkSession::CardSkinColor` 的實作。
⇒ 而不論結果如何，**那一笔的注解要明寫「這個 key 存的是哪一個階段的值」** ——
今晚那一格（`GetColor` 給存值、shader 收線性值）花了兩輪。

## 落點 4 改寫（協調者 `fd86c7ae1`）：它原本會**自動通過**

原本的落點 4 是「n 675 → 750 以上」，而那個 n 是 **`<90` 絕對閾值**下的面積。
`SkinPlus` 修好之後那條筆觸會**變暗並長出暗核** ⇒ **`<90` 的面積自己就變大**，與寬度／alpha 無關
⇒ **它會在修法根本沒動到幾何的情況下通過** ⇒ **那不是寬鬆，是假的肯定。**

而同一個幾何量用三種量法：

| 量法 | 原作 | 我們 | 差 |
|---|---:|---:|---:|
| 半深度閾值（舊） | 5.88 | 2.63 | **−55%** |
| 覆蓋率積分（sRGB luma） | 5.04 | 3.90 | −23% |
| 覆蓋率積分（**先線性化**） | 5.34 | 4.88 | **−9%**（約 0.5 px，在方法精度邊緣） |

⇒ **量法的選擇把答案移動了 46 個百分點，比被量的東西本身還大。**

**改寫後的落點 4（反面測試）**：c08 那條筆觸的**覆蓋率積分、線性空間**寬度 ⇒ **修好之後不變**
（`SkinPlus` 改顏色與那個核，不改 alpha 的覆蓋）；**若它變了 ⇒ 那支程式動到了不該動的東西，要報協調者。**
⇒ **而那個「前」還沒有** ⇒ B 線正在給（既有的圖、不占 slot）⇒ **等那一個數再動工。**
⇒ 其餘三個落點不受影響：**最暗點、sd、均值都是亮度量。**

### (2) 答了：`CardSkinColor` **不轉換**

`KKRustExtract.cpp:233`：
```cpp
bool FOkSession::CardSkinColor(const FString& Card, FLinearColor& OutColor){
  float C[4]={}; if(Card.IsEmpty()||ok_card_skin_color(TCHAR_TO_UTF8(*Card),C)!=0) return false;
  OutColor=FLinearColor(C[0],C[1],C[2],...);   // 逐欄位搬，沒有解碼
```
⇒ **卡存的 sRGB 直接進一個 `FLinearColor`。** 兩個後果：

1. **給我的 key**：那個 FFI 給的是**存值** ⇒ **材質路徑必須自己解碼**
   （與 `KKRuntimeSharedMaterial.cpp:133-136` 的 `Convert(…,Gamma)` 一致）
   ⇒ **而既有消費者不解碼 ⇒ key 的名字要把階段寫進去**，否則第二個使用者會猜錯。
   **這一笔的注解要寫：這個 key 存的是「卡存的 sRGB」。**
2. **而既有消費者本身是一個具名的疑點，不是我的**：`OKHScene.cpp:1013` 把那個存值當
   `FLinearColor` 餵給 `Spawn(..., Colors)` 去給撫摸的手上色。**若那條路把它當線性值用，那隻手偏亮**
   —— 而 `Spawn` 拿它做什麼**我沒讀**。
   ⇒ **交協調者開一格**，而它便宜：讀 `FKKAnimatedItem::Spawn` 怎麼用 `Colors`，一個讀數就有答案。
   ⇒ 而它的形狀正是今晚那一族的第五個實例：**一個存值被放進一個叫「線性」的容器**，
   **而型別名稱不是一個轉換。**

---

## `xukmi/SkinPlus` 探查（2026-12-12，生成器要的 pin 都在這裡）

讀的是 Vanilla Plus 1.3.1 的 `vanillaplus.unity3d`（sha256 `42158af2587bc2d75d5ecc500f76f96a59e2c66f0cd48dd23738bb9882976586`，
與 `generate_runtime_xukmi_eyew.lua` 釘的同一份）。**1 個 subshader、3 個 pass**：

| pass | 名稱 | blend（src/dest） | zwrite | cull | 無關鍵字的 type-17 fragment |
|---:|---|---|---|---|---|
| 1 | OUTLINE | 1 / 0（One Zero） | On | **1 = Front** | blob 1 |
| **2** | **FORWARD** | **1 / 10（One OneMinusSrcAlpha）** | **On** | **0 = Off** | **blob 6** |
| 3 | SHADOWCASTER | 1 / 0 | On | Off | blob 12（`SHADOWS_DEPTH`）、13（`SHADOWS_CUBE`） |

FORWARD 另有 `SHADOWS_SCREEN`（7）、`VERTEXLIGHT_ON`（8）、兩者（9）的變體。

⇒ **生成器的 pin：`PASS = 2`、`BLOB = 6`、`STRIDE = 8`**（KK 的 Unity 5.6 ShaderProgram 條目是 8 bytes）。
⇒ **而 blend state 與眼白那一支不同**：`XukmiEyeWhite` 釘的是 `One Zero` ＋ ZWrite Off ＋ Cull Back，
而 `SkinPlus` 是 **One OneMinusSrcAlpha ＋ ZWrite On ＋ Cull Off** ⇒
**所以那一族的 `BlendMode`／`Translucent`／`TwoSided` 三項（都在烘的那一欄）要按這個填**，
不能照抄眼白那一支的 assert。

### 而這一趟同時把那一格釘死了：**`SkinPlus` 沒有 `_Color` 這個屬性**

它的 60 個屬性裡有 `_overcolor1/2/3`、`_ShadowColor`、`_SpecularColor`、`_EmissionColor`、
`_OutlineColor`、`_KKPRimColor` —— **而沒有 `_Color`**。

⇒ **所以原作那個材質記著的 `_Color = 0,0,0` 是一個那支 shader 從來不讀的值。**
⇒ **而我們的替身（`toon_eyew_lod0`）確實把 `_Color` 當乘數**（`ForgeEyeWhiteLodProgram.inl`
`:29 r2.xyz = r0.xyz * cb0[4].xyz`、`:31 r0.xyz = mad(r0.xyz, cb0[4].xyz, -r1.xyz)`；`_Color` 在
offset 64 ⇒ `cb0[4]`）⇒ **我們那個 1,1,1 是為了補償替身的乘法。**
⇒ **結論：那一格是「替身語義」，而兩側 `_Color` 的比較本身沒有意義** ——
不是「一個值算錯了」，是**我們在比一個目標 shader 不讀的欄位**。
⇒ **而那個 1,1,1 在 `SkinPlus` 接上之後要一起回到原作的值**（或乾脆不寫），
否則我們會在一支不讀它的程式上留著一個補償值。**這是一個具名的回退項，會寫進那一笔。**

### 四個落點（動工前定版，驗收照這個報）

| # | 量 | 現在（我們） | 原作 | 落點 | 類別 |
|---|---|---:|---:|---|---|
| 1 | 每列最暗點（x644–704） | 108–122 | 20–51 | **掉到 60 以下** | 亮度 |
| 2 | sd（L／R） | 10.3／10.0 | 19.6／20.5 | **升到 15 以上** | 亮度 |
| 3 | 均值（L／R） | 67.9／68.3 | 58.8／58.6 | **降到 63 以下，且落點 1 同時成立** | 亮度 |
| 4 | 覆蓋率積分寬度（**線性空間**，y596–625，x640–720／x880–960，dy +4） | **18.81／19.14** | 18.27／18.17 | **不變**（反面測試） | 幾何 |

落點 3 的聯合條件理由（更正協調者一處）：**4.9 的均值差不該拿 per-pixel sd（10.3）來判** ——
均值的不確定度是 `sd/√n ≈ 10.3/√675 ≈ 0.4`。**真正的精度下限是「同一取景重拍兩次的均值差」**，
那是系統性的而不是取樣的 ⇒ **驗收時請 B 線順手報一次同條件重拍的均值差。**
聯合條件仍然照用，因為它更強。

---

## `SkinPlus`：生成器落了，而 UE 那一側的落點數出來了（2026-12-12）

`Tools/generate_runtime_xukmi_skin.lua` 跑過，**每一個 pin 都守住**：bundle sha
`42158af2…`、pass 2（FORWARD）、blob 6、DXBC sha `034a95db…`、`One OneMinusSrcAlpha`、ZWrite On、
Cull Off。產物 **`XukmiSkinBindings.inl` 147 行、`XukmiSkinProgram.inl` 357 行**
（落在我估的 300–500 行裡），asm 在 `Saved/ShaderDxbcVanillaPlus/KK131/SkinPlus/`。

**而那兩個 `.inl` 還沒有被 include** ⇒ 這一筆不改變任何行為，也不可能弄壞別組的建置。

### UE 那一側要改的七處（讀出來的，不是照抄眼白那支）

| 處 | 要做什麼 | 為什麼不能漏 |
|---|---|---|
| `KKRuntimeSharedMaterial.h:31` | `XukmiEyeWhite=71` 之後加 `XukmiSkin=72` | — |
| `…cpp:162`／`:171` | `OK_ADDITIONAL_LAYOUT(XukmiSkin)`／`OK_ADDITIONAL_PROGRAM(XukmiSkin)` | 少了就取不到 layout／program |
| `…cpp:583` | `OKRuntimeSharedMaterialRecipes()` 的迴圈上界 `<=XukmiEyeWhite` → `<=XukmiSkin` | **上界**：少改則烘焙工具不會烘它 |
| `…cpp:778` | `Names[]`（從 enum 13 起索引）尾端加 `TEXT("M_XukmiSkin")` | **按 enum 順序索引的表**：少一項就錯位 |
| `…cpp:832` | `OKRuntimeSharedMaterialVaryings` 的上界同上，**並加它自己的 varyings 一行** | 第二個**上界** |
| `…cpp:878` | `OKRuntimeSharedMaterialBlendMode`：`One OneMinusSrcAlpha` ⇒ 預混 alpha，要和 `…Translucent` 一致 | blend 與眼白那支不同 |
| `KKRuntimeShadowSubmit.cpp:20` | `Known` 的上界 `<=XukmiEyeWhite` → `<=XukmiSkin` | **第三個上界**：少改則它被判 `unclassified material` 而**靜默**退回原材質 |

⇒ **三處把 `XukmiEyeWhite` 當上界用**，而它們都不會編譯錯 —— 它們只會讓新 recipe 安靜地失效。
**那正是今晚那一族（「它不在那條路上」）的一個結構性來源**，所以它們在這張表上，而不是在我的記憶裡。
⇒ **而 `TwoSided` 不必改**（那支函式是「除了這幾個以外都雙面」，而 `SkinPlus` 是 Cull Off ⇒ 雙面，正好）。

### 還沒做的，以及它在等什麼

* **varyings 那一行要先讀 `SkinPlus` 的 vertex program**（它寫哪些 output）——
  **不能照抄眼白那支的 `v3=wp, v4=wn`**。下一步就是這個讀數。
* **Rust 那一半不在我這裡**：`XUKMI_WITH_UE_PROGRAM` 要加 `"xukmi/SkinPlus"`，而那在 `accessories.rs`（A 線）
  ⇒ 沒有那一行，這支程式建好了也沒有車走到它（**今晚已經為這個形狀付過一次錢**）。
* **一個增補 parent**（`-MissingOnly`）與 UE 兩個目標。

### 五個落點（定版，驗收照這個）

| # | 量 | 現在 | 原作 | 落點 | 類別 |
|---|---|---:|---:|---|---|
| 1 | 每列最暗點（x644–704） | 108–122 | 20–51 | 掉到 60 以下 | 亮度 |
| 2 | sd（L／R） | 10.3／10.0 | 19.6／20.5 | 升到 15 以上 | 亮度 |
| 3 | 均值（L／R） | 67.9／68.3 | 58.8／58.6 | 降到 63 以下**且落點 1 同時成立** | 亮度 |
| 4 | 覆蓋率積分寬度（線性空間，y596–625、x640–720／x880–960、dy +4） | 18.81／19.14 | 18.27／18.17 | **不變**（反面測試） | 幾何 |
| 5 | `_00_up` 的 `_Color` | 1,1,1 | 0,0,0 | **回到 0,0,0** | **回退** |

落點 3 的聯合條件理由：**兩個獨立的量同時動，比一個量動得多更難是巧合**
（而不是我原先寫的「4.9 在 sd 10.3 的噪聲裡」—— 那是逐像素 sd，均值的不確定度是 `sd/√n ≈ 0.4`；
真正的下限是**同一取景重拍兩次的均值差**，驗收時請一併報）。

**而這一刀的預期後果：畫面會變暗變雜。目標是 KK 卡的還原度，「我們比較好看」不是政策。**

### 我們這一族現有的補償值（第一版，不完整）

| 補償 | 它補的是什麼 | 修好那一格時要一起拿掉 |
|---|---|---|
| `_00_up` 的 `_Color = 1,1,1` | 替身 `toon_eyew_lod0` 把 `_Color` 當乘數，而原作那支（`SkinPlus`）根本沒有這個屬性 | **落點 5** |
| `OK_EYES_OPEN_MAX=0.67` | 我們的眼開比原作大（已另開一格） | 那一格修好時 |

⇒ **這張清單還不完整** —— 一個有補償的地方通常不只一個，而找出其餘的要一趟掃描（未做）。

---

## 落點 4 不必改寫：我們現在畫它的那一支**已經是**預混 alpha（2026-12-12）

協調者要求把落點 4 從「不變」改成「變寬」，理由是**這一刀把那條筆觸從不透明覆蓋換成 alpha 混合**。
**那個前提可以核，而核完是錯的。**

我們現在畫 `cf_m_eyeline_00_up` 的替身是 **`ForgeEyeWhiteLod`**（`M_ForgeEyeWhiteLod_Fg_Flat`），
而不是 `XukmiEyeWhite`。讀那兩支函式：

```cpp
// KKRuntimeSharedMaterial.cpp
EBlendMode OKRuntimeSharedMaterialBlendMode(...){ if(… || R==…::ForgeEyeWhiteLod || …) return BLEND_AlphaComposite; … }
bool OKRuntimeSharedMaterialTranslucent(...){ return … || R==…::ForgeEyeWhiteLod || … ; }
```
⇒ **`ForgeEyeWhiteLod` 已經是 `BLEND_AlphaComposite`**（而且在 `Translucent` 名單裡）。
⇒ 而 `SkinPlus` 的 FORWARD 是 **`One OneMinusSrcAlpha`**，**那正是預混 alpha，正是 `BLEND_AlphaComposite`**。
⇒ **所以這一刀不改變那條筆觸的混合行為** —— 兩側都是預混 alpha。
⇒ **落點 4 的原形（「不變」）是對的，留著** ⇒ **而我們沒有失去那組落點裡唯一的反面測試。**

### 而那個前提是怎麼來的，值得記

協調者是從 **`XukmiEyeWhite` 釘的 `One Zero`** 推出「我們現在是不透明覆蓋」的 ——
**而畫這個材質的不是 `XukmiEyeWhite`，是 `ForgeEyeWhiteLod`。**
⇒ **那與 `_Color` 那一次是同一個形狀**：**把「我們為一個同族 recipe 釘的那支程式」當成「實際畫這個材質的那支程式」。**
⇒ 這是「我問錯了對象」的第三個實例，而三次都在同一個材質上。
⇒ **所以操作面要再緊一格**：**談一個材質的任何渲染狀態（blend、cull、depth）之前，先確認它現在走的是哪一個 recipe**
—— 而那是一個查得到的事實（`OKRuntimeSharedMaterialRecipe(Part)`），不是一個可以從族名推出來的事實。

### 而協調者要的那個額外反面測試仍然該加（理由不同）

它要求補「一個這一刀之後不該變的區域（臉頰／前額）」。**那個仍然值得加**，
但不是因為落點 4 失效 —— 而是因為**落點 4 只守那條筆觸自己的寬度，不守別的地方**：
```
新增落點 6（反面）：同一張卡上離眼線足夠遠的區域（臉頰／前額）
                   changed_px 在同取景重拍的噪聲底之內
                   ⇒ 它證明這一刀沒有動到它不該動的地方
                   ⇒ 而 c08 那個取景的噪聲底未量（c01 顯示頭髮 11 px、c12 0 px）⇒ 請 B 線順手量
```

---

## 落點 5 的機制找到了，而 `color²` 會**自己**長回來（2026-12-12）

協調者的警告成立，而現在有行號。那個契約的兩半**不在同一個閘下**：

| 半 | 位置 | 閘 |
|---|---|---|
| (a) `_Color` 中和成 `1,1,1` | `head_body.rs:397` | **`is_kkuts && detail_spec.is_some()`** ＋ `cpu_tints_color`（cat 406/412/413） |
| (b) 貼圖被 `tint_png(&png, tint)` 染色 | **`head_body.rs:1052`** | `if let Some((png,…))=texture`（`:877`）的 **非虹膜 `else` 分支** ⇒ **與 `is_kkuts` 無關** |

⇒ **而 `is_kkuts_shader` 比對的是一張字面清單**（`lib.rs:292-295`：`"kkuts" | "kkuts_tess" | "kkutsitem" | …`）
⇒ **`"xukmi/SkinPlus"` 不在裡面** ⇒ **`SkinPlus` 一登錄，`is_kkuts` 就變假。**
⇒ 於是：**(a) 自己停掉（`_Color` 不再被中和），而 (b) 照樣染** ⇒ **`0.35 × 0.35 = color²`**
—— **不是因為有人改了一個值，是因為那兩半掛在不同的條件上。**

### 所以落點 5 是一件**要做的事**，不只是一個要看的數

```
這一刀必須同時處理 (b)：那個部件離開 KKUTS 路之後，`:1052` 的染色也要跟著不做
（或把中和留著）—— 否則 c12 會長回 color²，而那是 f6a2b268a 修過的缺陷。
驗收在 **c12**（eyelineColor 0.35）上看：c01 是 0，乘法上的錯它驗不出來。
```
⇒ **而 `head_body.rs` 是 A 線的檔 ⇒ 這一半交 A 線，不是我寫。**
⇒ 而我這一側（UE 的 recipe）落刀**在那一半之前就會讓 `is_kkuts` 變假** ⇒
**所以兩半要同一批進，否則中間那個狀態就是 c12 的 `color²`。**

### 而我在這一格上也差點誤判一次（記下來）

`:891` 那個 profile 標籤叫 `detail.tint` 的染色，**閘在 `ln.contains("nose")||mayuge||eyebrow`，不含眼線**
⇒ 我一度以為「眼線的中和沒有對應的烘」，而那會直接解釋 c08 筆觸偏亮（我們 108–122 對原作 20–51）。
**核到 `:1052` 才發現眼線的烘在那裡**（用 `tint`，也就是卡的 `eyelineColor`）⇒ **契約是完整的，我那個假設錯了。**
⇒ **而它值得記：一個名字看起來最像的呼叫點（`detail.tint`）不是那個部件走的那一個** ——
同一個檔裡 `tint_png` 有三個呼叫點（`:576` ME MainTex、`:891` nose/眉、`:1052` 其餘），**而眼線走第三個。**

---

## 那張藏臂的「前」否掉了落點 1 與 3，**也否掉了這一刀的理由**（2026-12-12，B 線 `a82dc570d`）

B 線在兩側各掛一支藏臂（`cf_O_eyeline`；我們這側藏的是上眼線 ＋ kage），結果：

| 讀數 | 原作 | 我們 |
|---|---:|---:|
| 窗口裡 `<90` 的像素中**藏了也不變**的比例 | **51%** | **40%** |
| 原作那個「暗核」(20–51) 藏前／藏後 | **38,31,39 → 不變** ⇒ **不是眼線**（遮罩或臉） | — |
| **只看眼線真的畫到的像素**：L 均值／sd | 164.8／60.3 | **169.5／56.5** |
| 同上，R | 166.8／63.3 | **170.5／57.1** |
| 每列最暗點（只看眼線畫到的） | **120** | **118** |

⇒ **落點 1（每列最暗點 108–122 → 60 以下）與落點 3（均值 → 63 以下）動不了** ——
**那兩個數量的是眼線沒有畫的像素**（遮罩、睫毛、口罩花紋、臉）。
⇒ **而只看眼線畫到的像素，兩側已經很近**：均值差約 4（我們**略亮**）、sd 差約 5、**最暗點 120 對 118（我們更暗）**。

### 所以這一刀的理由要重講，而我不自己決定

我接 `xukmi/SkinPlus` 的動機是「我們的上眼線比原作淺、暗核缺了」——
**而那個動機建立在一個含了 60% 非眼線像素的窗口上。** 去掉那些像素之後：
```
原本的描述：我們 108–122 對原作 20–51（差 ~80）、均值 67.9 對 58.8、sd 10.3 對 19.6
藏臂之後  ：我們 118   對原作 120  （差 2） 、均值 169.5 對 164.8、sd 56.5 對 60.3
```
⇒ **在 c08 上，眼線這一層幾乎沒有可見的差。**
⇒ **那麼這一刀還值不值得做，是一個範圍判斷，交協調者** —— 我把兩個仍然成立的理由列出來，不替它決定：
1. **`_Color` 的語義目前是錯的**（我們用一支把它當乘數的替身，而原作那支沒有這個屬性）
   ⇒ **那是一個正確性問題，而它在別的卡上可能可見**（c08 的 `eyelineColor` 本身就接近黑，所以看不出來）；
2. **註冊路徑上 `SkinPlus` 目前是 `tree-no-usable-registration`** ⇒ 那條路通了，將來同族的卡才走得到。
⇒ **而反對的理由也要寫上**：**一支新程式要兩個 UE 目標、一個增補 parent、一支 spec，
而它在已量的那張卡上換來約 2 的最暗點差。**

### 落點重定（用藏臂的像素，而「前」就是上表）

| # | 量（**只在眼線畫到的像素上**） | 前（我們／原作） | 落點 | 守什麼 |
|---|---|---:|---|---|
| 1′ | 每列最暗點 | 118／120 | **不劣於 120**（我們現在已達） | 畫面 |
| 2′ | sd | 56.5／60.3 | **升到 58 以上** | 畫面 |
| 3′ | 均值 | 169.5／164.8 | **降到 167 以下** | 畫面 |
| 4 | 覆蓋率積分寬度（線性） | 18.81／18.27 | **不變** | 寬度 |
| 5 | `_Color` ＋ `tint_png` 兩半 | 1,1,1 ＋ 已染 | **同時回退，在 c12 驗** | 回退 |
| 6 | 遠處（臉頰／前額）changed_px | 未量 | **在同取景重拍的噪聲底內** | 範圍 |

⇒ **而落點 1′ 現在是一個「不要變壞」的落點** ——
那本身就說明這一刀在 c08 上**不是為了那個數**做的。

---

## `SkinPlus` 的 varyings 推出來了（2026-12-12，讀的是它自己的 vertex program）

**FORWARD 的 vertex 是 type 15、blob 2**（不是 17 —— type 17 是 fragment；我第一支探查把篩選寫成
type 17 ＋ 無關鍵字，所以在 vertex 清單裡找不到東西）。
sha256 `1dbcf7cecb9c56485e6f4936538816591b27446c116a5c138e3a6474c6f094a4`，35 行。逐行對上：

| 行 | 做什麼 | 結論 |
|---:|---|---|
| 1–4 | `r0 = objectToWorld × v0` | `r0` ＝ **世界座標** |
| 5–8 | `o0 = viewProj × r0` | clip position |
| 9 | `o4 = r0.xyzw` | **`o4` ＝ 世界座標（含 w）** |
| 10 | `o1 = v3.xyzw` | **`o1` ＝ 頂點色** |
| 11–12 | `o2.xy = v4.xy`、`o2.zw = v5.xy` | **`o2` ＝ UV0 ＋ UV1** |
| 13–14 | `o3.xy = v6.xy`、`o3.zw = v7.xy` | **`o3` ＝ UV2 ＋ UV3** |
| 15–21 | 法線乘 `cb0[4..6]` 再 normalize | **`o5.xyz` ＝ 世界法線** |
| 22–29 | 切線乘 `cb0[0..2]` 再 normalize；`o6.w = v2.w` | **`o6` ＝ 世界切線 ＋ 切線符號** |
| 30–34 | `cross(tangent, normal)` 再 normalize | **`o7.xyz` ＝ bitangent** |

⇒ 而 **pixel 讀到 `v8.x` 並拿它當正負號**（`v8.x!=0 ? r2 : -r2`），
**而 vertex 只宣告到 `o7`** ⇒ **`v8` 不是 vertex 輸出，是 `SV_IsFrontFace`（front）。**

### 所以那一行 varyings 是

```cpp
if(R==EKKRuntimeMaterialRecipe::XukmiSkin)return Common+TEXT(
 "v1=VertexColor;"
 "v2=float4(UV.x,1-UV.y,SecondaryUV.x,1-SecondaryUV.y);"
 "v3=float4(ThirdUV.x,1-ThirdUV.y,FourthUV.x,1-FourthUV.y);"
 "v4=float4(wp,1);v5=float4(wn,0);"
 "v6=float4(normalize(t),sign(dot(cross(wn,t),b)));"
 "v7=float4(normalize(cross(normalize(t),wn)),0);"
 "v8=float4(front,0,0,0);\n");
```
⇒ `v6.w` 用樹裡既有的寫法（`XukmiItem`／`ForgeMDK` 那一行就是
`sign(dot(cross(wn,t),b))`）—— 那與原作的 `v2.w`（mesh 自己的切線 w）是同一個量。
⇒ **而 `v7` 有一個要留意的方向問題**：原作算的是 `cross(tangent, normal)`（行 30–31 的順序是
`r1.yzx*r0.zxy - r0.yzx*r1.zxy` ＝ `cross(r1,r0)` ＝ `cross(切線, 法線)`），
**那是 `-cross(wn,t)`** ⇒ 所以上面寫成 `cross(normalize(t),wn)` 而**不是** `normalize(b)`：
樹裡的 `b` 的手性由 UE 決定，而這裡要的是原作那個順序。
**這一點是這一行唯一可能寫錯而不會編譯錯的地方，所以它在這裡被寫下來。**

### 下一步（UE 側七處，已有清單）

enum 72 → 兩個巨集 → `Names[]` 尾端 `M_XukmiSkin` → 三個上界（`Recipes()` 迴圈、
`Varyings` 範圍、`ShadowSubmit:20` 的 `Known`）→ 這一行 varyings → blend（`One OneMinusSrcAlpha`
⇒ 與 `ForgeEyeWhiteLod` 同為 `BLEND_AlphaComposite`）→ 一支 spec → `-MissingOnly` 烘 parent → 兩個目標。

---

## `SkinPlus` 搁置（2026-12-12，協調者裁決），而 `MainAlphaPlus` 的 pin 讀出來了

### 搁置的理由，照裁決的順序

```
原本的動機：我們的上眼線比原作淺、暗核缺了（窗口讀數）
藏臂之後  ：那個暗核**不是眼線畫的**（藏前藏後 38,31,39）
          而只看眼線真的畫到的像素：最暗點 118（我們）對 120、均值 169.5 對 164.8、sd 56.5 對 60.3
⇒ 動機作廢，而在 c08 這一層上我們**已經對了**
```
而我留下的兩個理由被逐個駁回，**而兩個都成立**：
1. **「`_Color` 語義錯」不足以支撐** ——
   我們的組合（已染色貼圖 × 中和成白的 `_Color`）與原作的組合（未染色貼圖 ＋ 一支不讀 `_Color` 的 shader）
   **在那張卡上量出來差 2** ⇒ **那是「這個替身對這一族是好近似」的證據**；
   **語義不同而合成後的結果相符，是一個可以接受的近似，不是一個待修的缺陷。**
   而「別的卡可能看得見」是**沒有證據的假設**：12 張卡裡只有 c08 要 `SkinPlus`（1 筆）⇒ **「別的卡」是空集合。**
2. **「將來同族的卡走得到」正是會腐爛的那個形狀** ——
   **一支建好而沒有車的程式，沒有人會發現它壞了**（`EyeWPlus` 好幾個月那一次）。

**觸發條件（可執行）**：**一張卡同時滿足 ①`want=` 帶 `xukmi/SkinPlus` ②它的 `eyelineColor` 不接近黑**
⇒ 那時替身的乘法差得出來，而**那張卡就是驗收卡**。已落的生成器與兩個 `.inl` 留著（**沒有被 include**），
生成器開頭已寫上搁置注解與恢復時的第一步。

### `xukmi/MainAlphaPlus` 的 pin（同一套做法）

| pass | 名稱 | blend | zwrite | cull | 無關鍵字 VS / PS |
|---:|---|---|---|---|---|
| 1 | OUTLINE | 1/0 | On | Front | t15 blob 0 / t17 blob 1 |
| **2** | **FORWARD** | **5/10（SrcAlpha / OneMinusSrcAlpha）** | **Off** | **Off** | **t15 blob 2 / t17 blob 6** |
| 3 | SHADOWCASTER | 1/0 | On | Off | t15 blob 10,11 / t17 blob 12,13 |

**65 個屬性，而又一次沒有 `_Color`**（有 `_Alpha`、`_ReflectCol`、`_EmissionColor`、`_ShadowColor`、
`_SpecularColor`、`_OutlineColor`、`_KKPRimColor`）。

### 而它有 `SkinPlus` 沒有的那一樣：**一個真的會改變覆蓋的 blend 差**

```
原作 MainAlphaPlus FORWARD : SrcAlpha / OneMinusSrcAlpha ＋ ZWrite **Off**  ⇒ UE 的 BLEND_Translucent
我們現在畫 cf_m_sirome_00 的替身 : M_ForgeAlphaMasked_Flat
  而 ForgeAlphaMasked **不在** OKRuntimeSharedMaterialTranslucent 的名單裡
  ⇒ OKRuntimeSharedMaterialBlendMode 回 **BLEND_Masked**（二值 alpha、ZWrite On）
```
⇒ **所以這一刀會把那個部件從「二值遮罩、寫深度」換成「半透明混合、不寫深度」** ——
**那在原理上就會改變邊緣的部分覆蓋與遮擋順序。**
⇒ **而那正是協調者在 `SkinPlus` 上要求、而我核掉的那個預期** —— **在這一支上它是對的。**
⇒ **所以 `MainAlphaPlus` 的覆蓋落點要寫成「會變」並帶方向**（而不是「不變」）：
**二值遮罩沒有部分覆蓋，所以我們現在的黑邊是硬切** ⇒ **換成半透明之後邊緣應該變軟、黑的外延變短**
⇒ **而那與已量到的差同向**（**x880 我們的黑跑到 888、原作 832；x720 我們 873、原作 846** ⇒ 我們外延多 27～56）。
⇒ **這一條是這兩支的對照**：**同一個「換 blend」的問題，`SkinPlus` 的答案是「不變」，`MainAlphaPlus` 的是「會變」**
—— **而兩次都要讀那兩支名單式的狀態函式才知道，族名推不出來。**

### 與原作不同的**顯示政策**清單（第一版，與補償值清單是兄弟）

| 政策 | 內容 | 狀態 |
|---|---|---|
| `_ShadowColor`→白 | `EnableShadows=False` 時那個 uniform 被換白（`KKRuntimeSharedMaterial.cpp:480`） | 蓄意，有 spec 釘住 |
| `OK_EYES_OPEN_MAX=0.67` | 量測用的桿子，補「我們的眼開比原作大」 | 蓄意，是補償 ⇒ 那一格修好要拿掉 |
| 眼部材質的 `__OK_ForegroundStencil=1` / `ForegroundOcclusionOn=1` | 可能把我們那條下眼線推到臉的上面（c01 上我們畫了一條原作不顯示的線，而兩側貼圖完全相同：736 對 736 全部重疊） | **未驗**（B 線剛找到） |

---

## 虹膜那條暗帶：著色那一半答完了（2026-12-12）

### ① 我們現在畫 `cf_m_hitomi_00` 的是 `ForgeEye`，而它是**轉抄**的

`Shader Forge/toon_eye_lod0` **沒有具名對應** ——
它走 `KKRuntimeSharedMaterial.cpp:325` 那個啟發式：
`Blend=translucent` ＋ `Unlit` ＋ **`EyeDraw==2`** ＋ metadata 裡 `material.shader == "Shader Forge/toon_eye_lod0"`
⇒ **`EKKRuntimeMaterialRecipe::ForgeEye`**。
⇒ 而 `ForgeEyeProgram.inl`（79 行）是 `generate_runtime_forge_eye.lua` 從原作 DXBC 轉抄的
⇒ **所以兩側跑的是同一支程式** ⇒ **「原作有一項而我們沒有」在這一格裡不可能**
（那是協調者三支判讀的第一支，**排除**）。

### ② 那支程式的項，逐行定位（cb 索引由 bindings 的 offset/16 得出）

| 行 | 做什麼 | 項 |
|---:|---|---|
| 8–22 | `_ambientshadowG`（`cb0[13]`）與 `_shadowcolor`（`cb0[11]`）合成一個環境/陰影因子 | `r0` |
| 23–33 | 用 `_rotation`（`cb0[12]`）把 `v1.xy` 繞中心旋轉，再套 `_MainTex_ST`（`cb0[3]`） | UV |
| **34** | **`Texture0` ＝ `_MainTex`** ⇒ 虹膜底色 | **`r1`** |
| 35–43 | 由 `v5`/`v6`/`v7`（切線框）算一個**視角相關**的偏移（×−0.06），套 `_expression_ST`（`cb0[9]`），取樣 **`Texture1` ＝ `_expression`** | `r2` |
| 44–46 | **`r1 = lerp(r1, r2, r2.w × _exppower.x)`**（`cb0[10]`） | **`_expression` 覆蓋** |
| 47–49 | `v2.xy` ＋ `_overtex2_ST`（`cb0[6]`）取樣 **`Texture2` ＝ `_overtex2`**，乘 `_overcolor2`（`cb0[7]`） | `r3` |
| 50–52 | `v1.zw` ＋ `_overtex1_ST`（`cb0[4]`）取樣 **`Texture3` ＝ `_overtex1`**，乘 `_overcolor1`（`cb0[5]`） | `r4` |
| 53 | **`r3 = max(r3, r4)`** | 兩個 over 取 max |
| 54–56 | **`r1 = lerp(r1, r3.yzw, r3.x × _isHighLight.x)`**（`cb0[8]`） | **over 覆蓋** |
| 57–58 | alpha ＝ 幾個 max | — |
| 59– | 乘上 `r0` | 環境/陰影 |

### ③ 所以那條暗帶只能來自三個輸入之一，**而其中兩個只在真的送了才會壓暗**

```
候選 1：_MainTex 本身（虹膜貼圖裡就有那條帶）        ⇒ **A 線那一半**
候選 2：_expression × _exppower（視角相關的覆蓋）    ⇒ 宣告的預設是 **black**，而 r2.w=0 時 lerp 不動
候選 3：_overtex1/2 × _isHighLight                  ⇒ 宣告的預設是 **black**，而 r3.x=0 時 lerp 不動
```
⇒ **關鍵的不對稱**：**候選 2 與 3 走預設（黑、alpha 0）時對畫面「沒有作用」**
⇒ **所以「我們比原作亮 80–180」與「我們少送了其中一個」是相容的**
（原作送一張帶暗帶的 `_expression`／`_overtex`，我們回退到黑 ⇒ 我們就少了那次壓暗）
⇒ **而它同時與候選 1 相容** ⇒ **兩者要用一個讀數分開，而那個讀數是我的：**
```
下一步（我這一半）：跑一趟讀卡器，印出 cf_m_hitomi_00 實際收到的
  _MainTex / _expression / _overtex1 / _overtex2 四張貼圖（有沒有、尺寸）
  與 _exppower / _isHighLight / _overcolor1 / _overcolor2 四個 uniform 的值
  ⇒ 有 OK_RTSITE 可用（material_editor.rs:923，逐屬性）
⇒ 若 _expression 或 _overtex 是黑的預設而 _isHighLight/_exppower 非零 ⇒ **我們少送了一張貼圖**
⇒ 若四張都送到而值相符 ⇒ **整件歸 _MainTex ⇒ 交 A 線**
```

### ④ 而這一格的判讀表因此要改寫

協調者寫的三支判讀裡，第一支（「原作有一項而我們沒有」）**在轉抄的程式上不成立** ——
**而那正是它自己今晚立的那條**：「一支轉抄的程式不必我們理解語義」的另一面是
**「一支轉抄的程式也不會缺項」** ⇒ **所以轉抄程式的差，一定在輸入上**（貼圖、uniform、或 varyings）。
⇒ **這一條可以直接用在將來每一支轉抄的 recipe 上。**

---

## 虹膜：三個候選收斂到一個具名的輸入 `_expression`（2026-12-12）

一趟 CLI（`OK_RTSITE=_expression,_overtex1,_overtex2,_MainTex`，c08，KK 樹，`exit=0`，348 行）
加三次定點讀碼，把三個候選逐個處理：

### 候選 3（`_overtex1/2` × `_isHighLight`）：**我們有送，排除**

```
ok-extract: catalog texture cat=410 id=1 key=EyeHiUpTex   -> cw_t_hitomi_hi_u_001  bytes=9241
ok-extract: catalog texture cat=411 id=2 key=EyeHiDownTex -> cw_t_hitomi_hi_d_002  bytes=7778
```
而 `head_body.rs:25-45` 是眼睛**自己的**那條路：`kind=2`（`toon_eye_lod0`／`KKUTSeye`），
`textures[0]`←`overtex1`／`EyeHiUpTex`、`textures[1]`←`overtex2`／`EyeHiDownTex`，
而 `:58` 的 `_isHighLight` 預設 **1**。
⇒ **兩張高光貼圖解析到了、閘也開著** ⇒ **候選 3 在解析這一層排除。**
⇒ **而 `:428` 那個 `if !ln.contains("hitomi")` 的排除不是缺陷**：
它把 `_overtex1/2/3`、`_expression` 從**通用**的額外貼圖迴圈裡拿掉，**因為眼睛走自己那條路**。
**（這一點差點被我讀成一個缺陷 —— 一個 `if !hitomi` 看起來像在排除虹膜，而它是在避免兩條路重複。）**

### 候選 2（`_expression` × `_exppower`）：**我們很可能沒送，而這是唯一剩下的我方缺口**

* `:428` 把 `_expression` 從通用迴圈排除（虹膜）；
* 而全樹唯一往 `_expression` 放東西的地方是 **`extract.rs:1739`**，而它的來源是
  **`studio_eyes` ＋ `eye_set::expression_png(game_root, set)`** ⇒ **那是 Studio 的眼睛集合，不是人物卡。**
⇒ **所以一張人物卡的虹膜，`_expression` 走的是宣告的預設 `black`。**
⇒ 而程式裡它的作用是 **`:44-46 r1 = lerp(r1, _expression, r2.w × _exppower.x)`**，
而 `_exppower` 宣告的預設是 `(1,0,1,0)` ⇒ **權重 ＝ `_expression` 自己的 alpha。**
⇒ **黑 ＋ alpha 0 ⇒ 不動** ⇒ **若原作那一張在虹膜上緣有 alpha，原作在那裡被壓暗而我們完全沒有**
⇒ **那正好產生「原作 22–45 而我們 114–218」這種量級的差。**

### 候選 1（`_MainTex`）：仍開著，而多了一個事實

```
ok-extract: head detail slot part=cf_ohitomi_l02 cat=408 id=10 keys=["EyeTex"]
            material=cf_m_hitomi_00 tint=[0.7447573, 0.737704, 0.79105407, 1.0] me_color=None
```
⇒ **我們的虹膜 `_MainTex` 是 `EyeTex` 被 `tint` 染過的**（又一個「烘進去」）
⇒ **而 `tint_png` 在 byte 空間相乘**（`head_body.rs:571` 的注解）⇒ 那會讓暗端**更暗**，
**所以它解釋不了「我們更亮」** ⇒ **候選 1 仍要 A 線比兩側的 `EyeTex`，但它的方向不利。**
⇒ 另記：交付給虹膜的 `_shadowcolor` ＝ `[0.814, 0.850, 0.902]`（`EYECASE` 行），
而它在 `:8-22`／`:59` 只是一個溫和的調變。

### 所以下一個讀數是原作側的，而它很具體

> **原作的 `cf_m_hitomi_00` 有沒有綁一張 `_expression`？而那張在虹膜**上緣**有沒有 alpha？**

⇒ **若有 ⇒ 這一格的修法是「把卡的 expression 貼圖送進 `_expression`」，而它在 `head_body.rs`（A 線）**；
⇒ **若沒有 ⇒ 回到候選 1，整件歸 `EyeTex` 的差。**
⇒ **而這一格到此為止是我這一半能做的全部** —— 我方的程式與閘都查過，缺口只剩一個具名的輸入。

---

## 前景 stencil：兩步都答了，而它**不是**一個偏離原作的政策（2026-12-12）

### 第一步：那兩個 flag 設在哪些部件上

`Plugins/KKUnityBundle/.../KKPreviewRuntimeMaterials.inl`：

| 行 | 內容 |
|---:|---|
| `:25` | `CVarOkForegroundOcclusion`＝**`ok.ForegroundOcclusion`**，預設 1，**Live** |
| `:28-31` | `OKPreviewForegroundFacePart`：**`cf_O_mayuge`、`cf_O_eyeline`、`cf_O_eyeline_low`、`cf_Ohitomi_L/R`、`cf_Ohitomi_L02/R02`…** |
| `:56-58` | 給那些材質設 `__OK_ForegroundStencil`／`__OK_ForegroundThrough`／`__OK_ForegroundNear` |
| `:74` | 她**每一束頭髮**（role `hair_*`、HairDeck／Tripo；外框殼排除）寫進 custom depth ＋ 同一個 stencil |
| `:131-132` | `__OK_ForegroundOcclusion`（她去掉頭髮的深度圖）＋ `__OK_ForegroundOcclusionOn=1` |

⇒ **而下眼線 `cf_O_eyeline_low` 在那張清單裡。**

### 第二步：它解決的是什麼 —— 而答案是「原作自己就這樣做」

`:27` 的注解：**「Koikatsu's foreground parts (ChaForegroundComponent): the eyebrows and the eyes
(eyelines, eyeballs, gag eyes)」** ⇒ **這是把原作的 `ChaForegroundComponent` 搬過來**，
讓眼睛與眉毛**透過她的頭髮**看得見；而那張深度圖的作用是**只透過頭髮，不透過她身體其他部位**
（`:26-31` 的注解：讀卡器原本沒有這個 capture，所以它的眼睛「畫在任何擋在前面的東西上」）。
⇒ **所以這一項不該放在「與原作不同的顯示政策」清單裡** —— **它是一個原作行為的移植。**
⇒ 而 `0` 退回只用距離猜（`ok.ForegroundNear`），而**全 101 張卡量過：沒有任何 Near 值能同時滿足兩種情形**
（`Docs/FOREGROUND_EYES_NEAR.md`）⇒ **那個 cvar 的存在理由注解裡寫著「for the negative test」。**

### 但它有一個具名的候選，正好對上 B 線那條「多畫出來的線」

`:76-78` 的注解：**「Her eyes, brows and eyelines are translucent and write no depth,
so they cannot occlude themselves.」**
⇒ **所以在我們這邊，下眼線不可能被上眼線或眼球遮住** ——
而原作的前景部件之間有自己的繪製順序與遮擋關係。
⇒ **那是「我們畫了一條原作不顯示的線」的一個可檢查的機制**，而它與貼圖完全無關
（正好解釋 B 線量到的「兩側貼圖 736 對 736 全部重疊」）。
⇒ **而反面臂不是 `ok.ForegroundOcclusion 0`**（那只關掉遮擋那一半，stencil 那一半還在）
⇒ **要把 `cf_O_eyeline_low` 從 `OKPreviewForegroundFacePart` 的清單裡拿掉跑一次**
（一行、我的檔、要兩個目標）⇒ **而先要一個更便宜的讀數：那條線是不是真的落在頭髮上**
（若它不在頭髮上，前景機制根本沒有參與，這個候選就排除）⇒ **那一個讀數在 B 線那邊。**

### 而我自己錯過一次，記下來

我第一次 grep 這兩個 flag 時只找 `*.cpp`／`*.h`／`*.rs`，**結論是「它只出現在人群房間」** ——
而讀卡器那一整套就在 **`.inl`** 裡。**這棵樹把大量材質與 shader 的接線放在 `.inl`**，
所以**一個漏掉 `.inl` 的 grep 會漏掉讀卡器的材質接線**，而它的回報是一個「不存在」的結論。

---

## 那條柔邊：blend 兩側相同 ⇒ 候選死，而 `ForgeEyeWhiteLod` **不是手寫替身**（2026-12-12）

### ① blend：兩側相同

`KKRuntimeShadowColorCase.spec.cpp:87` 把 `Shader Forge/toon_eyew_lod0` 綁成
**`"alphacomposite"`**（那個字串是來源 metadata 裡那個材質自己的 blend），
而我們的 `ForgeEyeWhiteLod` 在 `OKRuntimeSharedMaterialBlendMode` 回 **`BLEND_AlphaComposite`**。
⇒ **兩側相同** ⇒ **「blend 不同造成那條不對稱柔邊」這個候選死**
⇒ 而 B 線已證明那張貼圖的 alpha 兩側**完全相同**（c12 29,044、c01 30,907；柔邊上 1.90 列、下 2.96 列，兩側同）
⇒ **所以剩下的候選是 mesh 的下緣幾何**（B 線那一半）。

### ② 而一個要更正的說法：`ForgeEyeWhiteLod` 是**轉抄**的，不是手寫替身

`ForgeEyeWhiteLodBindings.inl` 的第一行：
```
// Installed Shader Forge/toon_eyew_lod0: pass 0, blob 8, ['DIRECTIONAL']
```
⇒ **它是從安裝的 DXBC 轉抄的**（`toon_eyew_lod0` 的 `DIRECTIONAL` 變體），
而 `ForgeEyeWhite`（非 Lod）是同一支 shader 的 forward 變體
（`// Generated by Tools/generate_runtime_forge_eyew.lua`）。
⇒ **所以我們之前共用的「我們用一支**手寫替身**畫那條上眼線」這個說法不準確。**
⇒ **準確的說法是**：**我們用的是**另一支原作 shader 的忠實轉抄**（`toon_eyew_lod0`），
而那張卡要的是 `xukmi/SkinPlus`** ⇒ **替代的是「哪一支 shader」，不是「轉抄 vs 手寫」。**
⇒ 而這讓 `_Color` 那一格更乾淨：**`toon_eyew_lod0` 把 `_Color` 當乘數（`:29`／`:31`）是忠實的** ——
那支 shader 本來就這樣；**而 `SkinPlus` 沒有 `_Color`** ⇒ **兩支原作 shader 的介面不同，而我們選了另一支。**
⇒ **所以那條「一支轉抄的程式不會缺項 ⇒ 差一定在輸入上」要補一個條件**：
**它只在「兩側跑的是同一支 shader」時成立。換了 shader，差可以在介面上**（一個這支讀、那支不讀的 uniform）。

---

## `MainAlphaPlus` 的 varyings：它和樹裡已經在用的 `XukmiItem` 那一行同一個版面（2026-12-12）

FORWARD 的 vertex（type 15、blob 2，sha256 `8aaa911e…`，31 行）比 `SkinPlus` 簡單得多 ——
**只有五個輸出、一組 UV**：

| 行 | 做什麼 | 結論 |
|---:|---|---|
| 1–4 | `r0 = objectToWorld × v0` | 世界座標 |
| 8 | `o0` | clip position |
| 9 | `o2 = r0.xyzw` | **世界座標（含 w）** |
| 10 | `o1.xy = v3.xy` | **UV0**（頂點輸入只有一組 UV：`dcl_input v3.xy`） |
| 11–17 | 法線 × `cb0[4..6]` 再 normalize | **`o3.xyz` ＝ 世界法線** |
| 18–25 | 切線 × `cb0[0..2]` 再 normalize；`o4.w = v2.w` | **`o4` ＝ 世界切線 ＋ 切線符號** |
| 26–30 | `normalize(cross(切線, 法線))` | **`o5.xyz` ＝ bitangent** |

⇒ **而樹裡 `:841` 那一行（`XukmiItem`／`ForgeMDK`）是**：
```cpp
v2=float4(wp,1); v3=float4(wn,0); v4=float4(normalize(t),sign(dot(cross(wn,t),b))); v5=float4(normalize(b),0); v6=0;
```
⇒ **o2／o3／o4 逐項相同，而 o5 用的是同一個約定（`normalize(b)`）** ⇒
**`MainAlphaPlus` 可以直接沿用 `:841` 那一行**（把它的 recipe 加進那個條件），
而 `v1.xy` 由 `Common` 的 UV 提供。

### 而這一趟修正了我自己在 `SkinPlus` 上寫的那個警告

我在 `SkinPlus` 那一筆寫了「**bitangent 要寫 `cross(normalize(t),wn)` 而不是 `normalize(b)`**，
因為原作算的是 `cross(切線, 法線)`」。
⇒ **而 `XukmiItem` 這支已經在用的 recipe 用的就是 `normalize(b)`**，而它的 vertex 程式算的也是
同樣的 `cross(切線, 法線)`。
⇒ **所以那個警告過度了**：**要嘛 UE 的 `b` 就等於那個向量（手性由 `v4.w` 帶著），
要嘛 `XukmiItem` 有一個同樣的潛在符號問題而沒人量過。**
⇒ **而 `XukmiItem` 在用、而法線貼圖的符號錯會明顯看得出來** ⇒ **弱證據指向「它是對的」。**
⇒ **所以 `SkinPlus` 恢復時也沿用 `normalize(b)`，而那條注解要改**（搁置那一筆的「恢復第一步」）。
⇒ **教訓**：**我從 asm 讀出一個「樹裡的寫法可能不對」的疑點，而沒有先看樹裡**同一個量**既有的寫法**
—— 既有的寫法本身是一個讀數（它在用、它沒被報過錯）。

---

## 三件收尾：那張四格、落點 1′ 的兩組、而 `MainAlphaPlus` 還要加**一張名單**（2026-12-12）

### ① 落點 1′ 要列兩組，而主參考語料是 B

B 線（`69e9b7f7e`）發現原作有**兩個 launch 級狀態**（組間 14,815 px 全在描邊），
而**主參考語料 `KKShotCoord12` 屬於 B**：

| 量（只在眼線畫到的像素） | 原作組 A | 原作組 B | 我們 | 敏感度 |
|---|---:|---:|---:|---|
| L 均值 | 164.8 | 165.0 | **165.0**（兩側相等） | 兩組差 ≤0.2 ⇒ **不敏感** |
| 每列最暗點 | 120.0 | 111.5 | 118.2 | 兩組差 **約 8.5** ⇒ **敏感** |

⇒ **所以落點 1′ 對組 A 是「我們更暗（有利）」、對組 B 是「我們更亮 6.7（不利）」——
同一個我們，兩個相反的結論。**
⇒ **而這加強那個停**：**唯一看起來有差的那個統計量（每列最暗點）正好是被儀器污染的那一個**
（極值落在邊緣，而趟間噪聲也在邊緣）；**而不敏感的那個量（均值）說兩側相等。**
⇒ **恢復那一刀時驗收要對組 B。**

### ② 「差在哪裡」的四格（兩個軸，而我們一度混成一個）

|  | **同一支 shader** | **另一支 shader** |
|---|---|---|
| **轉抄** | 差在**輸入**（貼圖／uniform／varyings） | 差在**介面**（這支讀、那支根本沒有）＋ 輸入 |
| **手寫替身** | 差在**語義**（我們對那支的理解） | 差在**語義 ＋ 介面** |

今晚三個格子正好落在三格：
* **虹膜**：同一支（`toon_eye_lod0`）、轉抄 ⇒ **查輸入**（而 `_expression` 就是這樣找到的）；
* **`cf_m_eyeline_00_up`**：**另一支**（我們 `toon_eyew_lod0`，卡要 `SkinPlus`）、轉抄 ⇒ **介面差**
  —— 而 `_Color` 正是那個介面差（一支當乘數、一支根本沒有這個屬性）；
* **第四格（手寫替身 ＋ 另一支）目前沒有實例。**

⇒ **而這讓那個停更乾淨，不是更鬆**：我當時留的第二個理由是「`_Color` 的語義是錯的」——
**而 `toon_eyew_lod0` 把 `_Color` 當乘數是忠實的** ⇒ **那不是一個語義缺陷，是一個介面不符**
⇒ **那個理由比裁決時說的還弱。**（已補進生成器開頭的搁置注解。）

### ③ 而 `MainAlphaPlus` 還要加一張名單，而那一張今天就缺著

```
OKRuntimeSharedMaterialIsEyeWhite = { KoikanoEyeWhite, ForgeEyeWhite, ForgeEyeWhiteLod,
                                      KKUTSEyeWhite, XukmiEyeWhite }
而我們現在畫 c07 的 cf_m_sirome_00 用的是 **ForgeAlphaMasked**，而它**不在那張名單裡**
```
⇒ **兩個後果，而第一個與 `MainAlphaPlus` 無關**：
1. **今天在 c07 上，我們的眼白不被認成眼白** ⇒ 人群／街區那個繪製順序修正
   （`OKCrowdRuntimeScene.cpp:837-838`：眼球白就排在虹膜之前）**對它不生效**
   ⇒ **一個現存的排序缺口，而它不需要任何新 recipe 就能修**（把那張卡的眼白接到一支眼白 recipe，
   或在名單裡處理）⇒ **交協調者開一格。**
2. **接 `MainAlphaPlus` 時，它的 recipe 必須加進 `IsEyeWhite`** ——
   否則同一個缺口會跟著新 recipe 留下來。
⇒ **所以這一支的落點清單比 `SkinPlus` 多一項**：**`Translucent` 要加、`BLEND_AlphaComposite` 不要加**
（它是 `SrcAlpha/OneMinusSrcAlpha` ⇒ `BLEND_Translucent`）、**`IsEyeWhite` 要加**、
而三個 enum 上界與 `Names[]` 照舊，**varyings 沿用 `:841` 不必新寫。**

---

## `CardSkinColor` 那一格：**沒有缺陷** —— 那隻手不偏亮（2026-12-12）

協調者問兩件：`Spawn` 把那個值當什麼用、若當 linear 那隻手偏亮多少。**讀完是第一問就結案了。**

```
OKHScene.cpp:1013   FOkSession::CardSkinColor(...) -> FLinearColor Skin -> Spawn(..., Colors)
KKAnimatedItem.cpp:46   A->ItemColorOverrides = Colors;
KKPreviewActor.h:259   /** Item colour overrides (**sRGB**, Unity _Color.._Color4 of item_draw materials),
                           set before LoadSession; alpha < 0: keep the model colour. */
                       TArray<FLinearColor> ItemColorOverrides;
KKPreviewActor.cpp:6077-6079
   ... ItemColorOverrides[ColorIndex] 覆蓋 C[...]
   auto Linear=[](float V){return V<=0.04045f?V/12.92f:FMath::Pow((V+0.055f)/1.055f,2.4f);};
   ShadowParams.ItemColors[ColorIndex]=FLinearColor(Linear(C[0]),Linear(C[1]),Linear(C[2]),C[3]);
KKPreviewRuntimeMaterials.inl:214-215   同一個約定（「sRGB, the values the game writes to _Color.._Color4」）
```

⇒ **那個欄位的宣告自己就寫著 sRGB，而消費點自己做 sRGB→linear 的解碼。**
⇒ **所以把卡存的 sRGB 交給它是對的** ⇒ **那隻撫摸的手不偏亮** ⇒ **沒有產品缺陷，那一格關掉。**
⇒ 而協調者的備案（「若它當 sRGB 用，那麼那個欄位的名字是錯的」）**在這裡已經被處理過了**：
`FLinearColor` 裡坐著一個 sRGB 值，**而那個欄位的注解明寫了它是 sRGB** ⇒ **這棵樹用注解承擔了型別名稱的不足。**

### 唯一還值得改的是一行注解，而我**不為它單獨建兩個目標**

`KKRustExtract.h:182` 的 `static bool CardSkinColor(const FString&, FLinearColor&);` **沒有說它回哪一個階段**
（那個階段寫在 Rust 側 `ok_card_skin_color` 的注解裡，而 UE 這一側的呼叫者看不到）。
⇒ **照今晚那條「一個顏色跨過一個邊界時要寫明它是哪一個階段」，那一行該加注解。**
⇒ **而它是 `Plugins/` 裡的改動 ⇒ 按我自己的規矩要兩個 UE 目標**
⇒ **一個注解不值得兩次連結** ⇒ **所以把它併進下一次真的程式改動**（例如 `IsEyeWhite` 那一格，或 `MainAlphaPlus`）
⇒ **而為了不丟掉，它記在這裡，而那一句的內容是**：
「回傳的是 `ChaFileBody.skinMainColor`，**卡存的 sRGB**；`ItemColorOverrides`（`KKPreviewActor.h:259`）
收的也是 sRGB，而 `KKPreviewActor.cpp:6078` 自己解碼。」

---

## 那個眼白的排序缺口：**根因不在名單上，而批准的那個修法會出事**（2026-12-12）

### ① 批准的修法（把 `ForgeAlphaMasked` 加進 `IsEyeWhite`）是錯的

`ForgeAlphaMasked = 2` 是**通用**的 Forge alpha-masked recipe，指派條件在
`KKRuntimeSharedMaterial.cpp:346`（`_OKNativeAlphaOpaque == 1`）與 `:351`（`bForceMasked`）
—— **與眼睛無關**，任何 alpha-masked 的 Forge 材質都走它（衣服、配件…）。
⇒ **把它整支放進 `IsEyeWhite`，會讓每一個走它的部件在人群／街區的繪製順序裡被當成眼白**
⇒ **那是一個比原缺口大得多的回歸。**
⇒ **所以那一刀沒有做**（而這一格我一行碼都沒改，**也不需要兩個 UE 目標**）。

### ② 根因讀出來了：**替身丟掉了那個部件的「族」**

c07 一趟 CLI（`exit=0`、439 行）：
```
me shader switch why=xukmi-standin role=head material=cf_m_sirome_00 want=xukmi/MainAlphaPlus
                 registered=true was=**Shader Forge/toon_eyew_lod0** became=**Shader Forge/main_alpha**
EYECASE part=cf_Ohitomi_L/R material=cf_m_sirome_00 shader=**Shader Forge/main_alpha**
```
⇒ **替身把眼白的 shader 從 `toon_eyew_lod0`（眼白族，其 recipe `ForgeEyeWhiteLod` **在** `IsEyeWhite` 裡）
換成了 `Shader Forge/main_alpha`（通用 alpha，其 recipe **不在** 名單裡）。**
⇒ **所以缺口不是「名單漏了一個成員」，是「替身把一個眼白降級成一個通用 alpha」** ——
而排序失效只是那個降級的**後果之一**（另一個後果是它丟掉了眼白 shader 自己的著色）。

### ③ 而最小爆炸半徑的修法在 **A 線**那一側，一個條件

**`xukmi-standin` 選替身時，若 `was=` 是一支眼白 shader，就換成 `toon_eyew_lod0` 而不是 `main_alpha`。**
⇒ 它一次解決三件：**部件保住眼白 recipe**（排序恢復）、**著色回到眼白 shader**（而那正是它被替身換掉前的那一支）、
**而 `IsEyeWhite` 保持它原本的意思**（只收真的眼白 recipe）。
⇒ **而它在 `accessories.rs`（A 線的檔）** ⇒ 交協調者派。
⇒ **而一般化的那一句**：**一個替身要保住被替代者的「族」** ——
`toon_eyew_lod0` → `main_alpha` 丟掉的不只是一支 shader，是**「這是一個眼白」這個事實**，
而樹裡有好幾處（排序、`IsEyeWhite`、`IsIris`）是靠那個事實工作的。

### ④ 曝險：這一格的大小還沒量，而量它的方法寫在這裡

要答「幾張卡的眼白落在通用 recipe 上」，看的是 **`why=xukmi-standin` 且 `was=` 是眼白 shader** 的筆數
（c08 不算：它的 `cf_m_sirome_00` 走 `xukmi/EyeWPlus`、`registered=true`、`tree-usable`
⇒ recipe 是 `XukmiEyeWhite`，**在名單裡，沒問題**）。
⇒ **12 張參考卡跑一輪就有數**（每張一次 CLI，不需要 Unreal）⇒ **而那個數該進修法那一笔，不是這一笔。**

---

## 「與原作不同的顯示政策」清單（定版，2026-12-12）

> **先讀這一段，它是這張清單最重要的一半。**
> 這張清單只收**我們知道的、而且是有意的**政策 ⇒ **它回答的是「我們**有意**偏離了哪些」。**
> **「我們**無意**偏離了哪些」是另一張表 —— 而那張表就是帳本上那些格子。**
> **兩張表不能互相代替**，而把它們混起來會讓**一張空的清單被讀成一個安全聲明**。
> 今晚那個 `xukmi-standin` 把眼白降級成通用 alpha 就**不在**這張清單上，
> **因為它不是一個政策，是一個缺陷。**

**這一欄的功能不是記錄，是篩選**：**填得出「它解決的是什麼」的項目不屬於這張清單；
填不出來的那一個，才是要去問的那一個。**

| 政策 | 它做什麼 | **它解決的是什麼** | 判定 |
|---|---|---|---|
| `_ShadowColor` → 白 | `EnableShadows=False` 時那個 uniform 被換成白（`KKRuntimeSharedMaterial.cpp:480`） | **關影時的出貨外觀**（`Docs/CHARACTER_MINIMALIST_NO_SHADOW.md` 第三步：關角色陰影強度與即時陰影深度擷取，保留輪廓與高光） | **蓄意的產品決定**，有 spec 釘住；診斷 `OK_SHADOWCOLOR_RULE=1` 會列出每一個被換的部件 |
| `OK_EYES_OPEN_MAX=0.67` | 量測時把眼開上限壓到 0.67 | **我們的眼開比原作大**（那一格另開） | **一個補償值** ⇒ **那一格修好時這根桿子要一起拿掉**（否則量測會反過來錯） |

### 被這一欄篩掉的（曾在清單上，而填完這一欄就出去了）

* **眼部材質的 `__OK_ForegroundStencil` / `__OK_ForegroundOcclusionOn`** ——
  它解決的是「**原作就這樣**」：`KKPreviewRuntimeMaterials.inl:27` 寫明它是
  **Koikatsu 的 `ChaForegroundComponent`**（眉毛與眼睛透過頭髮看得見），
  而那張深度圖讓它**只透過頭髮、不透過她身體其他部位**。
  ⇒ **一個原作行為的移植，不是一個偏離** ⇒ **出清單。**

### 所以這張清單目前**沒有可疑項**

兩項都填得出「它解決的是什麼」，而其中一項（`0.67`）已經被標成補償值、綁在另一格上。
⇒ **而「沒有可疑項」要寫出來** —— 否則下一個人會以為這張清單只是沒寫完。
⇒ 而「空不等於沒有偏離」那一段已經搬到這一節的最前面（它是這張清單最重要的一半）。

---

## 那個對稱假設**死了**，而原作者早就處理過它（2026-12-12）

協調者問：`IsEyeWhite` 看 recipe 還是看部件名？若看 recipe，那麼 c08 的 `cf_m_eyeline_00_up`
（替身是 `toon_eyew_lod0` ⇒ recipe `ForgeEyeWhiteLod` ⇒ **在**名單裡）會不會被當成眼白排序？

### 答案：那段排序的條件是 **recipe 且部件名**

`OKCrowdRuntimeScene.cpp:838`：
```cpp
if(OKRuntimeSharedMaterialIsEyeWhite(OKRuntimeSharedMaterialRecipe(P))
   && (P.Name.Equals(TEXT("cf_Ohitomi_L"),ESearchCase::IgnoreCase)
    || P.Name.Equals(TEXT("cf_Ohitomi_R"),ESearchCase::IgnoreCase)))
      Queues[I]=FMath::Min(Queues[I],Iris-1);
```
⇒ **只有 `cf_Ohitomi_L`／`cf_Ohitomi_R` 會被移動** ⇒ **眼線不會。**
⇒ 而 `:833-836` 的注解寫得更直接：
**「The eyeball's white (`cf_Ohitomi_L/R`; **the eyelines share its shader and keep their queues**)
then draws just before the iris instead.」**
⇒ **原作者知道眼線共用那支 shader，而刻意用部件名把它們擋在外面。**
⇒ **所以「我們把一條眼線當成眼白在排序」**不成立**，這一支當場死。**
⇒ **而它也把 B 線那一格（「我們畫了一條原作不顯示的下眼線」）的一個候選排除掉** ——
**那條線不是被這段排序推上去的**（眼線的 queue 沒被動過）
⇒ **剩下的候選仍是前景機制的 `:76-78`（半透明、不寫深度 ⇒ 遮不住自己）。**

### 而它同時**確認**了降級那一格（不是推翻）

c07 的那兩個部件名正是 `cf_Ohitomi_L`／`cf_Ohitomi_R`（CLI：
`EYECASE part=cf_Ohitomi_L/R material=cf_m_sirome_00 shader=Shader Forge/main_alpha`）
⇒ **名字對了、而 recipe（`ForgeAlphaMasked`）不在 `IsEyeWhite` 裡** ⇒ **那個 `Min(Queues[I], Iris-1)` 被跳過**
⇒ **降級那一格的後果照舊成立。**
⇒ **而這讓那支「反面測試」的設計更清楚**：**真正驅動重排的是「recipe ∈ IsEyeWhite **且** 部件名是眼球白」**
⇒ **所以一支只斷言名單成員的測試，離真正的行為更遠** ⇒ **要守的是那個**合取**。**

### 一句方法上的收穫

兩個方向的假設（降級／升級）**用同一個讀數同時答掉了** —— 而那個讀數是**把那段排序的條件整句讀出來**，
而不是去問「名單裡有誰」。
⇒ **一張名單的成員資格不等於一個行為的觸發條件** ——
那段排序的觸發條件是一個**合取**，而名單只是其中一半。

---

## `IsEyeWhite` 那一刀：**已查明不該做**（取消，不是延後；2026-12-12）

**不是一個待辦** —— `ForgeAlphaMasked` 是通用 recipe（指派條件 `KKRuntimeSharedMaterial.cpp:346` 的
`_OKNativeAlphaOpaque==1` 與 `:351` 的 `bForceMasked`）⇒ **它永遠不該進一張「這是什麼部位」的名單**。
那支斷言它在名單裡的反面測試**也取消**。正確的修法在 `accessories.rs`（A 線），
而該加的守門是**「替身的 `became=` 與 `was=` 在同一族」**（守機制，不守成員）。

### 而 `MainAlphaPlus` 與它不同，這一點要寫清楚

`xukmi/MainAlphaPlus` 是**一支特定的 shader**，而 c07 上它要畫的就是眼白（`cf_m_sirome_00`，
部件 `cf_Ohitomi_L/R`）⇒ **它的 recipe 可以、而且應該進 `IsEyeWhite`**。
⇒ **判準：一個 shader 專屬的 recipe 可以進一張「這是什麼部位」的名單；一個通用的不行。**
⇒ 而配上 `OKCrowdRuntimeScene.cpp:838` 那個合取（**且部件名是 `cf_Ohitomi_L/R`**），
**`MainAlphaPlus` 接上之後那個重排會正確生效**（c07 的部件名本來就對）。

## `MainAlphaPlus` 的覆蓋落點：**那個 27–56 px 的差，blend 換不回來**（2026-12-12）

已量的差（協調者轉 B 線）：**x880 我們的黑跑到 888、原作 832；x720 我們 873、原作 846**
⇒ **我們的黑外延多 56 px 與 27 px。**

而這一刀換的是 `BLEND_Masked` → `BLEND_Translucent`：
```
Masked      ：二值 alpha，邊緣是硬切（一個像素要嘛畫要嘛不畫）
Translucent ：部分覆蓋，邊緣沿 alpha 斜坡漸變
⇒ 兩者的差**只發生在 alpha 斜坡的寬度之內** —— 而那條斜坡是**幾個像素**（B 線量過那張眼線貼圖的柔邊：
   不透明核之外上 1.90 列、下 2.96 列）
```
⇒ **所以這一刀能移動的邊緣大約是 1–3 px，不是 27–56 px。**
⇒ **那表示「黑跑到 888 對 832」量的不是邊緣柔不柔，是那塊黑**到哪裡為止**** ——
**一個區域／幾何量，而 blend 不改變幾何。**

### 所以覆蓋落點定版成這樣（帶量級，而它會證偽我自己）

| 結果 | 讀法 |
|---|---|
| 往原作移 **1–3 px** | **預期**：blend 這一層對了，而**那 27–56 px 的主因是另一件事**（幾何／遮罩／另一個部件） |
| **完全不動** | blend 沒有參與 ⇒ 要回頭查我這個推論哪裡錯（或那個量根本不受 blend 影響） |
| **一口氣補上 27–56 px** | **那我上面的量級推論是錯的** ⇒ 要重讀那個量是怎麼定義的（它可能不是「黑的外延」） |
| 變得**比原作還短** | 另一個問題（alpha 來源或 cutoff），立刻報 |

⇒ **而這一段的價值在它把一個「大差」與一個「小修法」對不上這件事先說出來** ——
**否則接上之後看到「只好了 2 px」，會被讀成「這一刀沒用」，而它其實是對的、只是不是主因。**
⇒ **所以請在那一刀之前先讓 B 線拆開那個量**：**那 27–56 px 裡有多少是「邊緣」、多少是「黑區本身的範圍」**
（一支藏臂或一次只比不透明核的量就夠）⇒ **那才決定這一刀在 c07 上值不值得。**

### 而 65 個屬性那一件照舊不做

`t12` 還在 A 線隊列（它在做虹膜那兩件）⇒ **現在列那 65 個屬性裡「哪些要接」會白做**，
因為不知道哪些在 c07 上有值。**這是一個主動避免白做的決定，而它與「投資一個新元件之前先證明有東西走到它」同族。**

---

## 兩支 shader 的著色項比對：**判讀二**，而它有一個量級對得上的具名項（2026-12-12）

| | `Shader Forge/toon_eyew_lod0`（我們這支） | `xukmi/MainAlphaPlus`（卡要的那支） |
|---|---|---|
| 指令行數 | **48** | **378** |
| 取樣 | **2 張**（`_MainTex`、`_RampG`） | **16 次 / 14 個 slot** |
| texture slot | `_MainTex`、`_RampG` | `_MainTex`、**`_AlphaMask`**、`_NormalMapDetail`、`_NormalMap`、`_Texture2`、`_liquidmask`、`_Texture3`、`_RampG`×2、`_AnotherRamp`、`_DetailMask`×2、`_LineMask`、`_ReflectionMapCap`、`_EmissionMask`、`unity_SpecCube0` |
| 屬性 | 4（`_Color`、`_MainTex`、`_shadowcolor`、`_Cutoff`） | **65** |
| alpha 怎麼來 | **`o0.w = r0.w`**（`_MainTex.a` 直接出） | **`o0.w = r0.w * cb0[40].z`**，而 `_AlphaMask` 在 t1 |
| 尾段 | 環境/陰影地板 ＋ 乘 | `:327-334` **自發光覆蓋**（`_EmissionMask` × `cb0[46]` × `cb0[47]`）再合成 |

⇒ **所以是判讀二（差明顯），而且不是「多一兩個 uniform」—— 是法線貼圖、ramp 打光、matcap 反射、
自發光、液體遮罩、line mask，以及 `_AlphaMask`。**

### 而我要更正自己上一封的結論

我上一封寫：**「那 27–56 px 是幾何量，而 blend 不改幾何 ⇒ `MainAlphaPlus` 只能動 1–3 px」。**
⇒ **關於 blend 的那一半仍然成立**（Masked→Translucent 只動 alpha 斜坡寬度之內）；
⇒ **而關於 `MainAlphaPlus` 的那一半錯了** —— **因為它帶來的不只是一個 blend**：
**它帶來一個 `_AlphaMask`，而我們這支（`toon_eyew_lod0`）根本沒有這個屬性。**
⇒ **一個 alpha 遮罩改變的是「這個部件在哪些像素上畫得出來」** ——
**那是一個面積／覆蓋量級的效果，正好對得上 27–56 px。**
⇒ **所以 `MainAlphaPlus` 的正當性回來了，而它的主因候選從「blend」換成「`_AlphaMask`」。**
⇒ **而這也是「介面差」那一格的第二個實例**：
`toon_eyew_lod0` 的介面裡**沒有** `_AlphaMask` ⇒ **我們今天沒有任何辦法尊重那張遮罩**，
**而那不是一個輸入沒送到，是一個介面接不下。**

### 所以那個決定性的讀數就是 `t12`，而它的優先級變了

> **c07 的 `cf_m_sirome_00` 有沒有帶一張 `_AlphaMask`？（以及那 65 個屬性裡還有哪些有值？）**

* **有 ⇒ `MainAlphaPlus` 的正當性很強**，而那 27–56 px 很可能**就是它的主因**
  ⇒ 那兩個覆蓋落點**留在**它的落點清單裡，而預期幅度是**幾十像素**（不是 1–3）；
* **沒有 ⇒ 回到「在這張卡上差很小」**，而這一支與 `SkinPlus` 同命（搁置 ＋ 觸發條件）。

⇒ **而這把 `t12` 從「接線前的一個細節」提升成「這一支做不做的那個讀數」** ——
**所以它不該再排在 A 線隊列第二。**（協調者裁。）

### 而那兩個覆蓋落點暫時**不要**從清單裡拿掉

協調者上一封說「那 27–56 px 的主因不是它 ⇒ 把那兩個覆蓋落點從它的落點清單裡拿掉」。
⇒ **那個結論建立在我上面更正掉的那一半推論上** ⇒ **所以請先不要拿掉**，
**等 `t12` 答了 `_AlphaMask` 再決定** ——
**而若當時已經拿掉，就會在它真的是主因的情況下少了那兩個落點。**

---

## 那條「多畫出來的下眼線」：**根因是我們自己的排序梯子反了**（2026-12-12）

照使用者的規定先讀反編譯，而三問都答了。

### ① 原作的機制：**render queue，不是相機、不是 stencil、不是深度**

`kk_decomp/Assembly-CSharp/ChaForegroundComponent.cs`（79 行）：
```csharp
public List<SetRenderQueue_Custom> lstSrqcEyebrow;   // 眉のCustomRenderQueue
public List<SetRenderQueue_Custom> lstSrqcEyes;      // 目のCustomRenderQueue
// Initialize(): 眉 = cf_O_mayuge；眼 = cf_O_eyeline, cf_O_eyeline_low,
//               cf_Ohitomi_L/R, cf_Ohitomi_L02/R02, cf_O_gag_eye_00/01, …
public void SetForeground(bool eyes, bool eyebrow){ … isSetQueue = eyes / eyebrow; }
```
`SetRenderQueue_Custom.cs`（67 行）：**每個材質一組 `QueueData{ id, m_queues, m_queuesBackup }`**，
而 `ChangeRendererQueue()` 就是 `materials[id].renderQueue = isSetQueue ? m_queues : m_queuesBackup`。
⇒ **整個「眼睛與眉毛透過頭髮看得見」就是把那個材質的 `renderQueue` 換掉，沒有別的。**
⇒ **所以第 2 問（前景部件之間為什麼還能互相遮擋）的答案是：**靠 queue 的先後 ＋ 各自的 alpha****
—— **它們都不寫深度**（這一點與我們一樣），**而後畫的那一個覆蓋先畫的那一個。**
⇒ **而這把協調者擔心的那個風險消掉了**：**修法不需要讓它們寫深度**
⇒ **「透過頭髮看得見」那一半不會被動到。**

### ② 而我們這一側：那張梯子是**手寫的**，而它的順序與原作相反

`KKPreviewActor.cpp:6316-6336`：
```cpp
else if (Lower.Contains("eyeline") && Lower.Contains("low"))  Part.EyeSort = 5;   // 下眼線
else if (Lower.Contains("eyeline"))  Part.EyeSort = Lower.EndsWith("_kage") ? 3 : 4; // kage 3 / 上眼線 4
else if (Lower.Contains("mayuge"))   Part.EyeSort = 6;
else if (Lower.Contains("noseline")) Part.EyeSort = 7;
// 而 :6275 bIris ? 2 : 1（虹膜 2、眼白 1）
// :7115  Follow->TranslucencySortPriority = 100 + Part.EyeSort;
```
⇒ **下眼線 105、上眼線 104** ⇒ **UE 裡優先級高的畫得晚** ⇒ **我們的下眼線畫在上眼線之上。**
⇒ 而 B 線量到的原作是**上眼線遮住下眼線**（藏原作上眼線 ⇒ 露出 18 px）
⇒ **順序反了，而這就是我們那 62 px 的根因。**
⇒ **而 `:6322-6324` 的注解自己就給了原作那一側的證據**：
**「Blitty orders the renderer's material passes by renderQueue: eyeline shadow 2902 precedes the
upper stroke 2903.」** ⇒ 原作在同一個 renderer 內是 **kage 2902 < 上眼線 2903**，
**而下眼線是另一個 renderer** —— 它的值我們沒有讀到（見下）。

### ③ 而還有一件：**我們只對眉毛套用了原作的前景 queue**

`extract.rs:4152` 那條診斷在 c07 與 c08 各只印一行：
```
ok-extract: foreground queue cf_O_mayuge 2900 -> 2800
```
⇒ **眼睛那六個部件（`cf_O_eyeline`、`cf_O_eyeline_low`、`cf_Ohitomi_*`）一個都沒有套到**
⇒ 而 UE 那一側用的是上面那張**手寫梯子**，不是 `render_queue`
⇒ **所以我們在眼部的層序完全是自己排的** —— 那解釋了為什麼它可以與原作相反而沒有人發現。
⇒ **而那也是一個獨立的格子**：**為什麼只有眉毛匹配到？**（`:4152` 的篩選是 `role=="head" && name==want`，
而眼睛那幾個部件名在我們這邊可能帶後綴，或那個 prefab 的眼睛 renderer 沒有被 `foreground_render_queues` 讀到。）

### ④ 修法與預期幅度（照規矩，落刀前寫下）

**修法（一行，我的檔）**：把那張梯子裡的下眼線排到上眼線**之前**。
最小且保住已知關係（眼白 < 虹膜 < kage < 上眼線）的重編號是：
```
眼白 1、虹膜 2、**下眼線 3**、kage 4、上眼線 5、眉毛 6、noseline 7
```
（原本是眼白 1、虹膜 2、kage 3、上眼線 4、下眼線 5、眉毛 6、noseline 7。
**而下眼線與 kage 的先後原作沒給** ⇒ 取「下眼線在最前」是因為它要被上眼線遮住，
而 kage 是上眼線自己的陰影、原作明寫它在上眼線之前。）

**預期幅度**：B 線量到**藏我們的 `eyeline_low` 會動 62 px（眼區）**，而原作什麼都不藏時是 **0 px**。
| 結果 | 讀法 |
|---|---|
| 62 px → **接近 0** | 修好了 |
| 62 → **約 44**（62−18） | 剩下的是我們上眼線自己的半透明讓它透出來（B 線明寫沒分開）⇒ **第二個效應** |
| 幾乎不動 | 那條線不是這個順序造成的 ⇒ 回頭查（可能是 `_Cutoff`／alpha） |
| 眼區變糟或上眼線不見了 | 立刻回退 —— 那表示那張梯子還有別的消費者 |

⇒ **而這一刀要兩個 UE 目標，所以要先單獨問 `may-build`。**

---

## 照回 `SkinPlus`：**它有一個面積級機制，而我們接不下** ⇒ 判讀一（2026-12-24 更正：2026-12-12）

協調者要求把對 `MainAlphaPlus` 做的那一套照回 `SkinPlus`。**三支判讀裡命中第一支。**

### 逐行對照（兩支的程式都在手上，純讀取）

| | 我們：`Shader Forge/toon_eyew_lod0` | 原作：`xukmi/SkinPlus` |
|---|---|---|
| 行數 | 48 | **357**（生成的 `.inl`） |
| 貼圖 slot | **2**（`_MainTex`、`_RampG`） | **15**（`_AlphaMask`、`_overtex1/2/3`、`_MainTex`、`_NormalMap(+Detail)`、`_Texture2/3`、`_liquidmask`、`_DetailMask`、`_LineMask`、`_NormalMask`、`_RampG`、`_EmissionMask`） |
| **clip 條件** | `ForgeEyeWhiteLodProgram.inl:10-13`<br>`r0 = _MainTex;  r1.x = r0.w - 0.5;  clip if r1.x < 0`<br>⇒ **只看 `_MainTex.a`** | `XukmiSkinProgram.inl:20-27`<br>`r0 = _AlphaMask(t0/Sampler1, UV×cb0[13]);`<br>`r0.zw = 1 - cb0[33].zw;`<br>`r0.xy = max(r0.xy, r0.zw);  r0.x = min(r0.x, r0.y);`<br>`r0.x -= 0.5;  clip if r0.x < 0`<br>⇒ **一張雙通道 alpha 遮罩 ＋ 兩個 uniform 閘（`_alpha_a`／`_alpha_b`）** |
| alpha 輸出 | `o0.w = r0.w` | **`o0.w = 1.0`**（常數）⇒ **覆蓋完全由 clip 決定** |

⇒ **所以 `SkinPlus` 用一張 `_AlphaMask` 在**剪像素**，而 `toon_eyew_lod0` 的介面裡**沒有** `_AlphaMask`**
⇒ **一個我們接不下的面積級機制。**

### 而它正好對上那個被我解釋掉的 9%

B 線那一趟的 n：**原作 2,214 / 我們 2,418 ⇒ 我們多約 204 px（9%）。**
當時那 9% 被「一條 2 px 的淡下緣」解釋掉了，而**面積**那一維沒有被當成一個獨立的差。
⇒ **現在它有一個具名的機制候選：原作剪掉了一些我們留著的像素。**

### 所以那個停要重裁（協調者的判讀一）

⇒ **而仍然未量的是**：**c08 的 `cf_m_eyeline_00_up` 有沒有真的帶一張 `_AlphaMask`，
以及 `_alpha_a`／`_alpha_b` 的值。** 若那張遮罩不存在或兩個閘都是 1（⇒ `1-閘 = 0` ⇒ `max` 後只剩遮罩本身…
而遮罩若全白則 clip 不觸發），**那個機制在這張卡上就沒有作用** ⇒ **那麼停仍然成立。**
⇒ **所以這是同一個形狀的第三次**：**機制存在 ≠ 這張卡走到它** ——
而要答它只需要一行診斷（那張卡的 `_AlphaMask` 與那兩個 uniform）。
⇒ **而這一次我把「未量的那一半」寫在結論旁邊，而不是等協調者問。**

### 那一刀落了，而兩支臂都有了（`3224ba7d4`，2026-12-12）

`may-build` 單獨跑回 `go`（exit 0），領 `slot2`，**遊戲目標 `OpenKoikatsu` Development 建置 Succeeded**。
讀卡器跑的就是那一支（`Binaries/Win64/OpenKoikatsu.exe` 10:04:18 ＝ 這次建置；它以 `-game` 跑，
而這棵樹沒有分離的模組 DLL ⇒ 改動在那個 exe 裡）。

卡：`Content/CharacterCards/CrowdAPNG/C000.png`（OK 卡，不需要遊戲目錄；c01 是 KK 卡而這棵樹的
遊戲目錄指著 KKS，而**我沒有去改那個共用設定** —— A 線同時在這棵樹上跑 KKS）。
臂：`ok.Debug.HideParts`（`KKPreviewDebug.cpp:37`），同一個相機、同一張臉的 `view=face`。

| 臂 | changed_px | 最差砖 | 讀法 |
|---|---:|---:|---|
| 藏**下**眼線 `cf_O_eyeline_low` | **0** | 0.5 | **它被上眼線完全蓋住** ⇒ 與原作一致（B 線：原作什麼都不藏時 0 px） |
| 藏**上**眼線 `cf_O_eyeline`（正對照） | **181** | 20.5 @(288,24) | **那支臂有牙** ⇒ 上面那個 0 不是「下眼線什麼都沒畫」 |

⇒ **那四支判讀命中第一支（全成）在這張卡上。**
⇒ **而我明寫沒做的那一半**：**這不是 c01**，而那個 62 px 的「前」是 B 線在 KK 卡上量的
⇒ **同一張卡的修前修後要 B 線跑**（他們有 KK 的遊戲目錄，而那支臂是他們的）
⇒ 而這張卡上**沒有修前的數**（梯子在碼裡，改了就沒有舊二進位），**所以這裡成立的是「修後＝原作的行為」，
不是「修前後差了多少」。**

⇒ **而 `OpenKoikatsuEditor` 這一刻建不了，原因不在這一刀**：工作樹裡有另一條線未提交的
`Tools/ok-extract/src/extract.rs`（`:1768` 附近），Rust 預建步驟
`error[E0609]: no field 'mesh' on type '&mut session::SessionPart'`
⇒ **那是別人的檔，我沒有碰** ⇒ **等它提交後補建 editor 目標。**

---

## 兩支 shader 的判讀**預先寫下**（落在讀數之前，2026-12-12）

決定性的讀數是**同一行診斷**：那張卡的 `_AlphaMask` 與它的兩個 uniform 閘。

| 卡／材質 | 讀數 | 判讀 |
|---|---|---|
| c08 `cf_m_eyeline_00_up`（`xukmi/SkinPlus`） | **有**遮罩且非全白 | **停撤回**；那約 204 px（原作 2,214 / 我們 2,418）是它的候選；**而它的落點要加一個面積落點（n 要往 2,214 靠）** |
| 同上 | **沒有**遮罩，或全白 | clip 不觸發 ⇒ **停維持**，搁置紀錄補「已核：那張卡不走那個機制」 |
| c07 `cf_m_sirome_00`（`xukmi/MainAlphaPlus`） | **有** `_AlphaMask` | 正當性很強；**預期幅度幾十像素**，對上 x880／x720 那兩條帶 |
| 同上 | **沒有** | 與 `SkinPlus` 同命（搁置 ＋ 觸發條件） |

⇒ **而那個停現在的狀態是「它的第二個理由可能錯」，不是「它錯了」** ——
分開這兩者的就是上面那一行診斷。

## 「介面接不下」對「輸入沒送到」：那個數**現在不存在**，而那個二分法漏了一類

協調者要「帳上各有幾格是『接不下』、幾格是『沒送到』」。

**① 那個數現在查不出來。** `Docs/KK_CARD_COMPAT_PLAN_20261203.md` 是 **26,265 行的時序日誌**，
一格一節散文；它維護的狀態表是**每個子問題各一張**（例如 matcap 那張十列的，`:2757`），
**沒有一張把所有格子按「哪一類差」分類的表**
⇒ **要那個比例就得重讀 26k 行再手動分類，而那是一件大工程、而且出錯率高。**
⇒ **所以這本身是一個發現**：**帳本記了每一格的結論，但沒有記那個結論**屬於哪一類**
⇒ 事後問不出比例。**（規矩見下。）

**② 而我把自己這一輪碰過的六格分類時，發現那個二分法漏了一類**：

| 類 | 我這一輪的格子 | 修法的成本 |
|---|---|---|
| **介面接不下**（它有而我們這支 shader 沒有那個屬性） | `_AlphaMask`：c08 眼線（`SkinPlus`）、c07 眼白（`MainAlphaPlus`） | **換一支程式**（接一支新 recipe） |
| **輸入沒送到**（兩側同一個屬性，而我們沒填值） | `_expression`：虹膜（只有 `extract.rs:1739` 填它，來源是 `studio_eyes` ⇒ 人物卡的虹膜拿到宣告的黑） | **修一條路** |
| **我們自己的決定錯了**（原作那一側沒有問題） | ①眼線的繪製順序（手寫梯子反了，已修 `3224ba7d4`）②`xukmi-standin` 把眼白降級成通用 alpha（A 線）③眼睛那六個部件沒套到原作的前景 `renderQueue` | **改一個常數／一個條件** |

⇒ **三比二比一，而第三類是今晚唯一真的修成的那一格。**
⇒ **而那一類在那個二分法裡沒有位置** —— 因為「接不下」與「沒送到」**都假設問題在原作那一側的值**，
**而這三格原作那一側根本沒有問題。**
⇒ **所以「接下來是在修路還是在換程式」漏掉了第三個、而且最便宜的選項：**改我們自己的決定****。

---

## 我今天那個 `color²` 預測**是錯的**（那支「印出呼叫點」的診斷當場推翻它，2026-12-12）

我今天報過：註冊 `xukmi/SkinPlus` 會讓 `is_kkuts` 變 false ⇒ `_Color` 的中和（`head_body.rs:397`）停，
而 `:1052`／`:1068` 那個烘（不看 `is_kkuts`）照烘 ⇒ **`0.35×0.35 = color²` 會自動發生**。
**那個推論建立在「眼線走 `:1068` 那個呼叫點」上，而那一條是我從注解讀來的，沒有讓程式自己說。**

### 讓它自己說（c08，KK 樹，一趟 CLI）

```
ok-extract: EYELINETINT site=head_body.rs:576-me-maintex part=cf_O_eyeline
            material=cf_m_eyeline_00_up tint_in=[1.0, 1.0, 1.0, 1.0] in_rgb=Some((65, 250)) out_rgb=None
ok-extract: EYELINETINT site=head_body.rs:576-me-maintex part=cf_O_mayuge      material=cf_m_mayuge_00
ok-extract: EYELINETINT site=head_body.rs:576-me-maintex part=cf_O_eyeline_kage material=cf_m_eyeline_kage
ok-extract: eyeline color written=_Color part=cf_o_eyeline_low tint=[0.976, 0.887, 0.662]
            me_color=None prefab_was=Some([1.0, 1.0, 1.0, 1.0])
```

⇒ **上眼線走的是 `:576`（ME main-texture 那一支），不是 `:900`、也不是 `:1068`** ——
**而它的 `tint_in` 是 `[1,1,1,1]`（恆等）⇒ 那裡根本沒有烘進任何顏色。**
⇒ **所以在 c08 上，註冊 `SkinPlus` 不會產生 `color²`：沒有東西在烘，就沒有東西會翻倍。**
⇒ **而下眼線走的是另一條路**：卡的 `eyelineColor` 被**寫進 `_Color`**（`prefab_was=[1,1,1,1]`）
⇒ **同一張卡上，上下眼線用的是兩個不同的機制** —— 而那正是「一張卡的兩個部件不必走同一半」的實例。

### 而兩個注解互相矛盾，而兩個都不是 c08 的情形

- `:1068` 的注解說它是「**the one the eye lines actually take** when the card has no MaterialEditor
  main texture for them」 ⇒ **c08 有 ME main texture，所以它走 `:576` 並 return** ⇒ 那句在 c08 上不成立；
- 而 `:1068` 的注解又說 `:891`（現在 `:900`）是「gated on nose/brow」 ⇒
  **而 `:887-890` 那個閘現在含 `ln.contains("eyeline")`** ⇒ 兩句不可能都對。
⇒ **這是一個「註解寫對了當時、而另一半後來改了」的實例** ⇒ **要靠印出來的那一行，不是靠注解。**

⇒ **已通知 A 線**（那個 `color²` 是我交給它、而且說要同批落的；現在那個理由在 c08 上消失了）。
⇒ **而仍然未答**：**c12 上走哪一個呼叫點**（`:1068` 的注解自己說「c01 與 c12 不必走同一個」）
⇒ 一趟同樣的 CLI 就有。

### 這一趟的誠實邊界

`exit=1`（6,492 行）—— 那趟 `--oklib card` 在最後失敗了（這棵樹的 Rust release 執行檔是
10:05:33 的，而另一條線的未提交改動讓我不能重建它）。**但那些 `EYELINETINT` 行在失敗之前就印完了**
⇒ **呼叫點那個結論成立，而「這張卡能不能轉成 OK 卡」這一趟沒有答。**

## 補償值與「中和／烘」配對的全樹盤點（第一遍，2026-12-12）

| 類 | 找到的 | 判讀 |
|---|---|---|
| **補償值**（為了補一個缺陷而存在的常數） | **只有 `OK_EYES_OPEN_MAX=0.67` 一個**自報 | 全樹搜「自己宣告是補償」的注解，其餘命中全是第三方（PhysX／MuJoCo／DreamGUI）或無關的 |
| **顯示政策（新發現，不在那張清單上）** | **`_LightColor0` → 白，五支 shader 家族各一行**（`KKForgeAlpha`／`KKForgeItem`／`KKForgeOpaque`／`KKMainItemPlus`／`KKMainOpaquePlus`，注解都是「Camera-parented maker light. The constant on the draw is not used.」） | **刻意、而且在呼叫點有記** ⇒ **政策，不是缺陷** ⇒ **要加進那張清單**（它解決的是：我們的場景沒有 Unity 的燈光組） |
| **已在清單上的** | `_ShadowColor` → 白（`KKRuntimeSharedMaterial.cpp:485`，同一處） | 無變化 |
| **中和／烘配對** | c08 的上眼線：**`:576`，恆等 tint** ⇒ **沒有配對**；下眼線：**`_Color` 直接寫** ⇒ 另一個機制 | **我原本列的那三個配對，第一個在 c08 上不成立** |

### 而這一遍的方法有一個明寫的盲點

我搜的是**自己宣告是補償的注解**（`compensat`、`our … is larger`、`remove it when …`）
⇒ **一個沒有這麼寫的補償值搜不到** ——
**而那正是「一張手寫的順序表是一個沒有來源的決定」那條規矩的同一個問題**：
**沒有來源的常數也沒有關鍵字。**
⇒ **所以這個「只有一個」是「只有一個**自報**的」，不是「只有一個」。**

---

## 我那支臂走的是**讀卡器**那一條，而我的結論要收窄（2026-12-12）

B 線在新建置上重跑 c01：**藏 `eyeline_low` ⇒ 眼區 62 px，修前也是 62** ⇒ 那一刀**不改變讀卡器的 c01**。
而協調者問我那支臂走哪一條排序碼 —— 答案與判讀：

### ① 它走的是讀卡器那一條（與 c01 同一套）

`ok.Debug.HideParts`（`KKPreviewDebug.cpp:37`）作用在**帶 `OKPart=<renderer 名>` 標籤的 component** 上
（`KKPreviewDebug.h:10`：「A part's components carry the tag OKPart=…（OKTagPreviewPart, called where they
are made）」）⇒ 那是 `AKKPreviewActor` 造 component 的那條路，**不是**人群的 GPU section
（人群沒有這些 component，它走 `OKCrowdRuntimeScene` 的 section 排序）。
⇒ **而我那一趟是 `reader_launch` → `reader_call open` → `ui_exec` → `reader_call screenshot`，
全程在讀卡器裡** ⇒ **同一套碼，同一張梯子。**
⇒ **所以是協調者那兩支判讀的第二支：同一條碼，兩張卡給相反的結果。**

### ② 而我的結論要收窄，而收窄的理由是我自己寫過的那條規矩

我報的是「**修後 ＝ 原作的行為**」。而**我沒有 C000 的修前數**
（那張梯子在碼裡，改了舊二進位就沒了 —— 那正是我當天立的那條規矩）。
⇒ **所以我量到的是「C000 上，修後藏下眼線不動一個像素」** ——
**那與原作一致，但不能歸因於那一刀。**
⇒ **而我那支正對照（藏上眼線 181 px）證明的是「臂是活的、上眼線有畫」，
它沒有證明「下眼線在修前是露出來的」。**
⇒ **所以那一格的正確寫法是**：那一刀**改變了繪製順序**（B 線：c07 的 base 差 527 px），
**而它沒有改變 c01 下眼線被遮住的程度**，**而 C000 上下眼線本來就不露**（原因未定）。

### ③ 而那兩張卡的差指向「覆蓋範圍」，不是順序

兩者都不寫深度 ⇒ **後畫的那一個只在它自己不透明的地方蓋住先畫的**
⇒ **c01 上上眼線蓋不住下眼線 ⇒ 它在那一段的不透明範圍不夠**（貼圖 alpha 或 mesh）；
⇒ **而 C000 上蓋住了** ⇒ **那是一個卡相關的覆蓋差。**
⇒ 而原作那一側的對照：**藏原作的上眼線 ⇒ 露出 18 px，而我們 62 px**
⇒ **原作的上眼線在那一段蓋住更多** ⇒ **覆蓋範圍的差，與順序無關。**
⇒ **而 C000 是這個假設的第二個資料點**（同一條碼、覆蓋夠 ⇒ 0 px）。

---

## 按比例原則的盤點（只掃今晚碰過的那幾個檔，2026-12-12）

協調者裁：不掃全樹的魔術數字（成本不成比例），只掃今晚已知有這類問題的地方。

### ① 那張梯子附近：**乾淨**

`KKPreviewActor.cpp:6200-6500`（梯子所在的那一段）裡除了 `EyeSort` 自己，
**沒有別的沒來源的常數** —— 剩下兩處都是 shader kind 的比較（`shader_kind == 1 || == 10`、
`!View.eye_draw && EyeMaterialSetting(i,-1) != 0`），兩者都是在問來源資料，不是一個我們自己定的門檻。
⇒ **而那張梯子的曝險仍然是 1 行（`noseline`），已標「來源未知，待驗」。**

### ② 而那四張名單有東西，而它是「只處理了一部分」那個簽名的**第二種形狀**

`KKRuntimeSharedMaterial.cpp:782-785`，**四張名單，沒有一張旁邊寫了來源**：

| 名單 | 形式 | 一支**新** recipe 的預設 | 失效的樣子 |
|---|---|---|---|
| `IsEyeWhite` | 白名單（5 個成員） | **被排除** | 今晚那一格：眼白掉出名單 ⇒ 重排被跳過，**沒有警報** |
| `IsIris` | 白名單（3 個） | **被排除** | 同上 |
| `Translucent` | 白名單（約 28 個 ＋ 一段 glasses 區間） | **被排除** ⇒ 變 `BLEND_Masked` | 二值 alpha、硬邊 |
| **`TwoSided`** | **黑名單（22 個排除項）** | **被包含** ⇒ **新 recipe 預設雙面** | **靜默**地雙面，而那是一個渲染差 |

⇒ **所以「加一支 recipe 要核哪些名單」那張清單要多一欄：**極性****
⇒ **三張白名單漏了會「少一個性質」，而那張黑名單漏了會「多一個性質」** ——
**而後者沒有任何一刻會讓人發現，因為沒有人會去問「它為什麼是雙面的」。**

### 而我先核了一件，免得將來有人去「簡化」它

**`Translucent` 與 `TwoSided` 不是同一個集合寫兩次**（我本來以為是，所以逐項比過）：
* 在 `Translucent` 裡、而 `TwoSided` **沒有**排除的：`KKUTSAlpha`、`ForgeStudio`、`KoikanoLowAlpha`、
  `XukmiItem`、`KoikanoClothesItem{Translucent,AlphaTranslucent}`、`KoikanoClothesAlpha`、
  `ForgeAlphaTranslucent`、glasses 區間 ⇒ **半透明**而且**雙面**（衣服，合理）；
* `TwoSided` 排除、而**不在** `Translucent` 裡的：**`ForgeMDK`、`IBLDepth`、`KoikanoSkin`**
  ⇒ **不透明**而且**單面**（皮膚，合理）。
⇒ **兩個是真的不同性質** ⇒ **不要合併**。
⇒ **而這一段本身是一個實例**：我差點報出「同一個集合寫了兩次」——
**而兩張名單長得像，不代表它們答同一個問題**（同一句話的另一面：`:838` 那個合取的兩半也長得像那個行為本身）。

---

## 「一個看不見的部件怎麼擋住虹膜」：**解開了，而答案是兩個會寫深度的 pass**（2026-12-12）

`xukmi/MainAlphaPlus`，1 個 subshader（LOD 600）、3 個 pass。**而它不在 `kk_decomp` 裡
（mod 的 shader）⇒ 這一問只能從 shader 自己讀。**

| pass | blend | **zWrite** | zTest | cull | stencil |
|---|---|---|---|---|---|
| 1 OUTLINE | One Zero | **1（無條件）** | 4 LEqual | 1 Front | 無（comp=8 Always、pass=Keep） |
| 2 FORWARD | SrcAlpha OneMinusSrcAlpha | **由屬性 `_AlphaOptionZWrite` 驅動** | 4 LEqual | 由 `_CullOption` 驅動 | 無 |
| 3 SHADOWCASTER | One Zero | 1 | 4 | 0 | 無 |

⇒ **我早先報的「FORWARD 是 ZWrite Off」是那個序列化欄位的值，而那個欄位只是 fallback** ——
**真正的 ZWrite 來自材質的 `_AlphaOptionZWrite`。**
⇒ **所以那三件事不矛盾**：一個**看不見**的部件，只要它所在的材質有一個**寫深度**的 pass，
就能擋住後畫的虹膜 —— 而這裡有**兩個**候選：

1. **OUTLINE pass 無條件 `zWrite=1`**，而 `cull=Front`（畫背面當外框殼）
   ⇒ 它的顏色可以是不可見的（`_OutlineOn`／`_LineColorG`／alpha），**而深度照寫**；
2. **FORWARD pass 的 ZWrite 由材質的 `_AlphaOptionZWrite` 決定**
   ⇒ 若 c07 的 `cf_m_sirome_00` 把它設成 1，**那張透明的眼白就是一個深度遮罩**。

⇒ **而 stencil 整支 shader 都沒有用**（三個 pass 都是 ref=0、comp=8 Always、pass=Keep）
⇒ **「看不見卻能擋」不是 stencil 做的，是深度。**

### 而 `_Cutoff` 在**三個** pass 的 uniform 清單裡都出現

`_Cutoff`、`_AlphaOptionCutoff`、`_alpha_a`、`_alpha_b`、`_AlphaMask` 在 OUTLINE／FORWARD／SHADOWCASTER
**三個**都列著 ⇒ **B 線讀到的 `_Cutoff 0.1` 不只作用在一個 pass**；
而 `_AlphaMask` 是 null（A 線實測）⇒ **那個 clip 的遮罩分支不觸發**
⇒ **一個不被 clip、而且寫深度的 pass 會在它整個 quad 上寫深度**，即使顏色全透明
⇒ **那正是量到的「0 px 可見、而藏掉它虹膜側邊就出現」。**

### 我們這一側缺的是什麼（而它不是一支新 shader）

我們的 `ForgeEyeWhiteLod` 在 `Translucent` 名單裡（`KKRuntimeSharedMaterial.cpp:784`）
⇒ `BLEND_AlphaComposite` ⇒ **UE 的半透明材質不寫深度**
⇒ **所以我們的眼白擋不住虹膜，而這是一個 recipe 的性質，不是一支缺的 shader。**
⇒ **修法方向：讓那個部件在那個階段寫深度**（UE 側：一個 depth-only 的提交，或讓那個 recipe 寫深度）
⇒ **而成本與移植一支 shader 差一個數量級。**

### 還缺的那一樣（一個讀數，不是我的檔）

**c07 的 `cf_m_sirome_00` 上 `_AlphaOptionZWrite`／`_CullOption`／`_AlphaOptionCutoff`／`_Alpha`
各是多少。** 那在卡的材質資料裡 ⇒ **A 線或一趟 CLI dump**。
⇒ **而三支判讀**：`_AlphaOptionZWrite=1` ⇒ **FORWARD 就是遮擋者**（最單純）；
`=0` ⇒ **遮擋者是 OUTLINE pass**（那麼我們連那個外框殼的深度都沒有）；
**兩個都不是 ⇒ 遮擋者不是這個材質**（那就回到 B 線那個「那個 renderer 上有幾個材質」）。
---

## Stencil 與 `ColorMask 0`：**兩個都沒有** —— 而那個矛盾的解法不需要它們（2026-12-12）

協調者把第一候選換成 Stencil／`ColorMask 0`。**而上一趟的逐 pass dump 已經覆蓋這一問**：

| pass | **colMask** | **stencil** |
|---|---|---|
| 1 OUTLINE | **15（RGBA 全開）** | ref=0 readMask=255 writeMask=255 **comp=8（Always）** pass=0（Keep）fail=0 zFail=0 |
| 2 FORWARD | **15** | 同上 |
| 3 SHADOWCASTER | **15** | 同上 |

⇒ **沒有任何一個 pass 是 `ColorMask 0`**（三個都是 15）；
⇒ **整支 shader 沒有用 stencil**（`comp=Always` ＋ `pass=Keep` ＝ 讀也不比、寫也不改）；
⇒ **而它只有 3 個 pass。**

### 而那個矛盾的解法不需要它們 —— **A 線的前提裡有一個多餘的字**

A 線的推理是「眼白在底下卻能遮住虹膜 ⇒ **只能靠深度**（**不透明**、先畫、寫深度）」。
⇒ **「只能靠深度」對；而「不透明」是多餘的** ——
**Unity 裡 blend 與 ZWrite 是兩件獨立的事：一個 alpha 混合、而且 alpha 幾乎為 0 的 fragment，
只要 `ZWrite On`，照樣把深度寫進去。**
⇒ 而這支 shader 正好提供了那個組合：
```
FORWARD：blend SrcAlpha OneMinusSrcAlpha   ⇒ alpha≈0 時 dst 不變 ⇒ **畫面上 0 px**
        zWrite **由材質的 `_AlphaOptionZWrite` 驅動** ⇒ 設 1 時 ⇒ **深度照寫**
        而它的輸出 alpha 是 `o0.w = r0.w * cb0[40].z`（一個 uniform 縮放 ⇒ `_Alpha` 的形狀）
⇒ **「透明」與「能擋」在同一個 pass 裡同時成立，不需要 stencil、也不需要 ColorMask 0**
```
⇒ **所以三個觀測（0 px 可見／藏掉它虹膜側邊出現／FORWARD 的序列化 ZWrite 是 0）全部相容**，
**而相容的條件就是那個材質把 `_AlphaOptionZWrite` 設成 1。**

### 所以決定性的讀數仍然是同一個（而現在它是唯一的）

**c07 的 `cf_m_sirome_00` 上 `_AlphaOptionZWrite` 與 `_Alpha`。**
* `_AlphaOptionZWrite=1` 且 `_Alpha` 很小 ⇒ **機制定案**，而我們的修法是
  **讓那個 recipe 寫深度**（UE 側；而**不是**加一個 depth-only pass，因為原作也沒有）；
* `_AlphaOptionZWrite=0` ⇒ **這支材質擋不住任何東西** ⇒ 遮擋者是別的材質
  （B 線那個「那個 renderer 上有幾個材質」）。

### 而 ④ 那一問（queue 2901 是材質覆寫還是 shader 的 tag）**已經被 A 線的資料答掉了**

`FGQUEUES` 印的是 prefab 的 `SetRenderQueue_Custom`，而 **2901 就是 `m_queuesBackup`**
⇒ **它是 prefab 在執行時寫進材質的 `renderQueue`**，不是 shader 自己的 `Queue` tag。
⇒ **而我的探針沒有讀到 tags**（我寫的那個 `dump_tags` 形狀對不上，一行都沒印）
⇒ **那一欄我沒有讀到，而它不必再讀了。**
---

## `TwoSided` 那張黑名單的曝險盤點（2026-12-12）

那條「極性」規矩的第一次實際使用。**範圍有界**（enum 的 72 個成員 ＋ 那 22 個排除項），不是全樹掃。

```
enum 成員 72（含 None）    TwoSided 的排除項 22    ⇒ **今天被當成雙面的 recipe ＝ 49 個**
```

### 而最有力的訊號不是「逐個去問原作」，是**四對「同一個角色、分在兩邊」**

| 今天**單面**（在排除項裡） | 今天**雙面**（不在） | 為什麼可疑 |
|---|---|---|
| `KoikanoSkin`（`Koikano/main_skin`） | **`ForgeSkin`（`Shader Forge/main_skin`）** | **兩個都是身體皮膚**，而 `Shader Forge/main_skin` 是**原作自己的**皮膚 shader ⇒ 一樣的部件、相反的面向政策 |
| `ForgeGlasses` | **`KoikanoGlasses0..11`**（12 個） | 都是眼鏡 |
| `KKUSSAlpha` | **`KKUTSAlpha`** | 同一個角色（alpha 衣物），兩個 shader 家族 |
| `ForgeStudioAlpha` | **`ForgeStudioOpaque`** | 同一支 Studio shader 的兩個模式 |

⇒ **而眼白那一組是對照（全部一致）**：`ForgeEyeWhite`、`ForgeEyeWhiteLod`、`KoikanoEyeWhite`、
`KKUTSEyeWhite`、`XukmiEyeWhite` **五個都在排除項裡**（單面）
⇒ **所以這張名單不是隨機的，它在眼白上是對的** ⇒ **那四對的不對稱更可能是漏，不是設計。**

### 排第一的是 `ForgeSkin`（而理由不只是對稱性）

* 它是**每個角色都會用到**的 recipe（身體皮膚）；
* **雙面畫皮膚＝把身體內面也畫出來** ⇒ 任何開口（嘴、衣物縫隙、裁切邊）都會露出內面；
* 而在半透明的處理裡，內外兩層會**疊一次**（顏色加深）；
* 而它還是**三角形數量的兩倍**（效能面）。
⇒ **而 `KoikanoSkin` 被排除這件事本身就是證據**：有人為 Koikano 的皮膚做了這個判斷，
**而 Forge 的那一支沒有跟上** —— **那正是黑名單的失效樣子（新成員預設被包含，沒有人會去問）。**

### 決定性的讀數（下一步，一趟探針）

**原作 `Shader Forge/main_skin` 的 `Cull` 是什麼。**
⇒ 做法與今天讀 `xukmi/MainAlphaPlus` 相同（`shader_program_codegen` 逐 pass 印
blend／zWrite／zTest／**cull**／stencil／屬性名）**，而要先找到它在遊戲 `abdata` 的哪一個 bundle**。
⇒ **判讀**：`Cull Back`（單面）⇒ **`ForgeSkin` 要加進排除項，而那是一個靜默缺陷**；
`Cull Off` ⇒ **今天是對的，而 `KoikanoSkin` 那一邊才要重看**；
**而 `cull` 若顯示「由屬性驅動」**（今天 `MainAlphaPlus` 的 `_CullOption` 就是）
⇒ **答案在材質上，而那要一張卡的材質資料。**

⇒ **而我還沒做那趟探針** —— 這一節報的是**曝險（49 個）與四對不對稱**，
**不是「哪幾個是錯的」。**
---

## `cb0[40].z` 解開了：它是 **`_Alpha`**，不是 `_Color.a`（2026-12-12）

協調者問 `o0.w = r0.w * cb0[40].z` 裡那個常數是不是 `_Color.a`。**逐位元組解出來不是。**

```
要找的位元組偏移 = 40*16 + 8 = **648**
$Globals（size 800、61 個 vector）：
  off=640  dim=1  _AnotherRampFull
  off=648  dim=1  **_Alpha**          <<<<<< 648 正好是它，而 dim=1 ⇒ 它就是那一個 float
  off=656  dim=4  _LineColorG
```

⇒ **所以「看不見」那一半的名字是 `_Alpha`。**
⇒ **而 `_Color` 根本不是這支 shader 的屬性**（我早先數過：`xukmi/MainAlphaPlus` 有 **65 個屬性、而沒有
`_Color`**）⇒ 那個「全域 `_Color` ＝ 0,0,0,0」**走不到這支 shader 的輸出 alpha**
⇒ **一個材質上有值、而那支 shader 不讀它，那個值就不存在** ——
**而這正是今晚那一族（「在那裡」不等於「被用到」）的第五個實例，而這一次它救的是一個**名字****。

### 所以決定性的材質值是**三個**，不是兩個

| 屬性 | 它決定什麼 | 機制成立需要 |
|---|---|---|
| **`_Alpha`** | FORWARD 的輸出 alpha（`o0.w = r0.w * _Alpha`） | **≈0** ⇒ 畫面上 0 px |
| **`_AlphaOptionZWrite`** | FORWARD 的 ZWrite（那個 pass 的狀態由它驅動） | **1** ⇒ 深度照寫 |
| **`_AlphaOptionCutoff`** | 配 `_Cutoff` 的 clip 要不要做 | **0（不 clip）** ⇒ 否則 alpha 0 的 fragment 會被 **discard**，**那就連深度也不寫** |

⇒ **第三個是我加的，而它是一個會讓整個機制反過來的條件**：
**一個被 clip 掉的 fragment 不寫深度** ⇒ **所以「alpha 0 ＋ ZWrite On」只在沒有 clip 時才是一個深度遮罩。**
⇒ 而 OUTLINE pass 那一條路不受這個影響（它 `zWrite=1` 無條件），**但它的 blend 是 `One Zero`
⇒ 它畫出來是不透明的** ⇒ **若它真的畫了，畫面上不會是 0 px** ⇒ **所以 OUTLINE 那一支候選與
「畫面 0 px」互斥，除非它整個被 clip 掉（而那時它也不寫深度）**
⇒ **⇒ 剩下唯一自洽的機制就是 FORWARD：`_Alpha`≈0 ＋ `_AlphaOptionZWrite`=1 ＋ 不 clip。**

### 修法的兩半（落刀前寫清楚，而協調者已原則批准）

1. **讓那個部件的輸出 alpha 跟著那個來源值**（`_Alpha`＝0 時就透明 ——
   而我們現在在那裡畫 **36,635 px 的白**）；
2. **而讓它在那個階段寫深度**（我們現在是 `BLEND_AlphaComposite` ⇒ 不寫）。
⇒ **兩半要一起**：只做 1 ＝ 什麼都沒有；只做 2 ＝ 一塊白板蓋住虹膜。
⇒ **而爆炸半徑要先列**：那個改動影響的是**只有眼白**，還是整個 `Translucent` 名單
（`KKRuntimeSharedMaterial.cpp:784`，約 28 個成員）⇒ **若只能全名單一起改，就先不要改。**
### 那一刀的爆炸半徑（落刀前，2026-12-12）

**`Translucent` 那張名單的消費者（全部）**：

| 消費點 | 它決定什麼 |
|---|---|
| `KKRuntimeSharedMaterial.cpp:878` `BlendMode(R)` | 那個 recipe 的 `EBlendMode`（在名單裡 ⇒ 半透明；不在 ⇒ `BLEND_Masked`） |
| `KKRuntimeShadowSubmit.cpp:25` | 一個部件算不算半透明（影響陰影提交） |
| `KKRuntimeShadowSubmit.cpp:31` | `CastShadowAsMasked` 那一條路 |
| `KKRuntimeShadowSubmit.spec.cpp:29`、`KKRuntimeStudioMaterial.spec.cpp:48` | 兩支守門（後者釘「all native glasses variants preserve shader alpha」） |

⇒ **所以「動那張名單」會同時動 blend 與陰影提交，而且有一支守門釘著眼鏡那一族**
⇒ **這一刀**不能**用「把眼白從名單裡拿掉」來做**（那會把它變成 `BLEND_Masked` ⇒ 二值 alpha
⇒ 而我們要的正是「alpha 跟著 `_Alpha`」）。
⇒ **⇒ 修法必須是**針對那個部件**的，不是針對名單的。**

### 而「半透明 ＋ 寫深度」在 UE 裡用哪個機制，**我還沒確認**

候選（都要先驗，而我不照猜）：
1. **一個 depth-only 的提交**（這棵樹已有先例：前景部件的 custom depth ＋ stencil，
   `KKPreviewRuntimeMaterials.inl:56-58`／`:74`）；
2. **讓那個部件以 masked blend ＋ 一個很低的 cutoff 畫，而顏色乘上來源 alpha**
   （用二值覆蓋換深度，而顏色仍然接近透明）；
3. **UE 材質自己的半透明深度選項** —— **而我不確定 UE 5.8 的哪一個選項給得出
   「主深度緩衝裡的寫入」**，所以這一項要先讀引擎的材質設定再說。
⇒ **所以落刀前還缺一樣：那三個候選裡哪一個真的在主深度緩衝裡留下深度。**
⇒ **而那是一個我可以自己驗的讀數**（一個小場景 ＋ 一次截圖），但它不是一行碼。
### 那趟 `Cull` 探針：**`ForgeSkin` 雙面是對的** —— 而我排第一的那個判斷錯了（2026-12-12）

來源：`<KKS>/kks_decomp/plugins/KKS_Plugins/KKS_MaterialEditor/KK_Plugins.Resources.EC_Shaders.unity3d`
（這棵樹讀 Forge shader 的既有來源，`generate_runtime_forge_eyew.lua:6` 用的就是它）。

```
Shader Forge/main_skin
  pass 1 OUTLINE       cull=1（Front）  zWrite=1  zTest=4
  pass 2 FORWARD       **cull=0（Off ⇒ 雙面）**  zWrite=1  zTest=4
  pass 3 SHADOWCASTER  cull=0           zWrite=1  zTest=4
（而 cull 旁邊沒有屬性名 ⇒ 它不是屬性驅動的）
```

⇒ **判讀二命中：`Cull Off` ⇒ 今天把 `ForgeSkin` 當成雙面是**對的**** ⇒ **那一對劃掉。**
⇒ **而那個不對稱反過來了**：**可疑的是 `KoikanoSkin`（今天單面）**，不是 `ForgeSkin`。
⇒ 而 `Koikano/main_skin` **不在這個 bundle 裡**（它是 Koikano 那個 mod 自己的 shader）
⇒ **要讀它要找 Koikano 的 bundle** —— 照今晚那條「mod 的東西要讀 mod 本身」。

### 而我要記下我自己錯在哪

我把 `ForgeSkin` 排第一，理由是：**每個角色都用到／雙面會露出身體內面／半透明處疊一次／三角形兩倍。**
⇒ **那四條每一條都成立，而結論是錯的** —— **因為它們全部是「雙面**不好**」的論證，
而問題問的是「**原作是不是雙面**」。**
⇒ **原作就是雙面的**（而那也解釋了為什麼原作的身體在開口處也會露內面 —— 那是它本來的樣子）。
⇒ **規矩**：**一個關於渲染「應該怎樣」的合理論證，不是關於原作「是怎樣」的證據** ——
而這一次那個論證強到讓我把它排第一，**而一趟探針把它推翻了**。
⇒ **而那正是「內部不一致是便宜的訊號」那條規矩的邊界**：**不一致只告訴你「這兩個之中有一個可疑」，
它不告訴你是哪一個** —— 而我當時憑合理性挑了一個，**挑錯了。**
### 而三支 Forge shader 都是 `FORWARD cull=Off` ⇒ **整個盤點的方向要反過來**（2026-12-12）

同一個 bundle 再讀兩支：
```
Shader Forge/main_skin    OUTLINE cull=1(Front)  **FORWARD cull=0(Off)**  SHADOWCASTER cull=0
Shader Forge/main_alpha   OUTLINE cull=1         **FORWARD cull=0**        SHADOWCASTER cull=0
Shader Forge/main_opaque  OUTLINE cull=1         **FORWARD cull=0**        SHADOWCASTER cull=0
```
⇒ **Forge 家族的主 pass 本來就是雙面**，而外框殼是 `Cull Front`（畫背面）——
**三支一致，而它們對應的 recipe（`ForgeSkin`／`ForgeAlphaMasked`／`ForgeAlphaTranslucent`／`ForgeOpaque`）
今天全都是雙面 ⇒ 全部正確。**

⇒ **所以那張黑名單的「預設雙面」本身是對的** —— 它跟 Forge 家族的實際 `Cull Off` 一致。
⇒ **⇒ 可疑的是那 22 個**排除項****，不是那 49 個被包含的：
**排除是有人做過的一個刻意決定，而預設只是跟著家族走。**
⇒ 而那四對裡要查的因此是**單面那一邊**：`KoikanoSkin`、`ForgeGlasses`、`ForgeStudioAlpha`、`KKUSSAlpha`。
⇒ **而那把工作量從 49 降到 22，而且方向正確。**

### 而一件我沒做到的要明寫

我本來想先把那個 bundle 裡**全部** shader 名列出來，免得猜名字 ——
**而我那段列舉印了 0 行**（`shader_trees` 的回傳結構我取錯了欄位）
⇒ **所以 `toon_glasses`／`main_studio`／`main_studio_alpha` 的「找不到」是**我猜的名字不對、或它們不在這個
bundle**，不是「它們不存在」。**
⇒ **那是今晚第三次「一段列舉印 0 行」**，而三次我都沒有把它當成答案。
### 「半透明 ＋ 寫深度」在 UE 裡：**三個候選兩個死，而第三個需要新機制**（2026-12-12）

**不用跑實驗 —— 引擎自己的 depth-stencil state 就是答案**：
```
E:/PhysX/UE5.8/Engine/Source/Runtime/Renderer/Private/TranslucentRendering.cpp
  :990   TStaticDepthStencilState<**false**, CF_Always, …>
  :1659  TStaticDepthStencilState<**false**, CF_DepthNearOrEqual>
（第一個模板參數 ＝ bEnableDepthWrite）
```
⇒ **UE 的半透明 pass **從不**寫主深度緩衝** ⇒ **候選 ③（材質自己的半透明深度選項）死。**

**而候選 ②（masked blend ＋ 很低的 cutoff）有一個致命的內部矛盾**：
```
masked 走 base pass ⇒ **會**寫主深度；但它**沒有 alpha 混合**
而要「看不見」有兩條路，兩條都不成立：
  (a) 讓 opacity mask 跟著 _Alpha（=0）⇒ **整個部件被 clip 掉** ⇒ 連深度也不寫（今天立的那條）
  (b) 讓 mask 跟著貼圖 alpha（=255，不透明白）而顏色乘 _Alpha（=0）
      ⇒ 它保留全部像素、寫深度，**而 masked 沒有混合 ⇒ 它把顏色直接寫上去 ⇒ 畫出一片黑**
⇒ **②在「看不見」與「寫深度」之間沒有同時成立的設定。**
```

**而候選 ①（depth-only 的提交）還活著，但它不是現成的**：
⇒ 這棵樹的先例（`KKPreviewRuntimeMaterials.inl:56-58`／`:74`）寫的是 **custom depth**，
**而那是另一個緩衝** ⇒ **它遮不住走主深度的幾何** ⇒ **協調者那一點是對的，而它本身就是一個結論。**

### 所以這一刀的形狀變了，而有一個第三條路要先評估

原作做的事，用「看得到的結果」講是：**虹膜外環側邊的那些像素**在原作裡根本沒有被畫出來**。**
而原作用「alpha 0 ＋ 寫深度」達到它。**而我們的渲染器裡半透明不寫深度** ⇒
**我們沒有辦法用同一個機制。**
⇒ **所以有兩條路，而它們的性質不同**：

| 路 | 做法 | 代價／風險 |
|---|---|---|
| **A：建一個 depth-only 的提交** | 讓眼白在主深度緩衝裡留下深度，而不畫顏色 | **新機制**；而它會擋住**所有**排在它後面的半透明物件 —— 而眼部那一區全是半透明（眼線 2903、kage、眉毛）⇒ **按我們那張梯子的順序，眼白寫深度會不會擋住眼線，必須先核** |
| **B：直接不畫被眼白蓋住的虹膜像素** | 用眼白的覆蓋去遮罩虹膜（幾何或貼圖層面） | **不是轉抄，是等價物** ⇒ 要帶「在哪些情況下與原作不同」的落點；而它不碰半透明排序 |

⇒ **而 B 其實更接近「我們自己的決定」那一類**（那三類裡最便宜的一類），
**而 A 是「我們缺一個機制」。**
⇒ **所以落刀前要先答的不是「怎麼寫深度」，而是「這一格要用 A 還是 B」** —— 而那是協調者的裁決。

### 而那一刀是**通用的**，不是只針對 c07

協調者問：這一刀是只針對 c07 那個材質，還是針對「眼白」這一類部件。
⇒ **答：通用。** 那個性質掛在 **recipe** 上（`ForgeEyeWhiteLod`），
而 recipe 是由 shader 名決定的 ⇒ **每一張眼白走到那個 recipe 的卡都會變**，c01 也在內。
⇒ **所以順序真的有關係**：**B 線那個 `PointAsBilinear` 臂量的是 c01 眼線的邊緣**，
而**眼白寫深度可能改變眼線周圍畫出來的東西** ⇒ **先讓 B 線跑完那一趟，再落這一刀。**
⇒ 而在**產品**上兩者不撞（那個 filter 開關預設 0、不落產品）—— **撞的是量測，不是產品。**
### A 路（讓眼白寫深度）**可能根本達不到目的** —— 而樹裡的兩樣東西說出了為什麼（2026-12-12）

**① 誰會被一個寫深度的眼白擋住 —— 樹裡已經寫明了**
`KKPreviewActor.cpp:1404-1406` 的注解逐字：
> 「**Hitomi, brows, upper eyeline, and nose line depth-test** so front hair can occlude them.
> **Only the face-coplanar lower eyeline passes bNoZ.**」

⇒ 所以：**虹膜、眉毛、上眼線、noseline 都做深度測試**（為了讓前髮能遮住它們）；
**只有下眼線是 `bDisableDepthTest`**。
⇒ **而眼白今天排 101（最先畫）** ⇒ 它若寫深度，**後面每一個做深度測試的部件都要過它** ——
**而那正是眼部的每一個部件（除了下眼線）。**

**② 而更要緊的一半：那樣做**可能擋不到虹膜****
`KKPreviewActor.cpp:6305-6313` 有一個 `OK_IRIS_FORWARD` 環境開關，它把虹膜的頂點**往前推**
（`V.Y += Cm`，注解寫著 Unity +Z ＝ UE +Y ＝ 臉朝前）。
⇒ **那說明我們的虹膜本來就被放在眼白**前面****（而那也是它需要這個開關的原因）。
⇒ **而深度測試是 `DepthNearOrEqual`** ⇒ **一個在前面的虹膜會**通過**眼白寫下的深度**
⇒ **眼白寫深度擋不住它** ⇒ **A 路在那些像素上可能是一個 no-op。**

### 所以落刀前要先量的是**幾何**，不是機制

> **在那兩條帶的像素上，我們的眼白與虹膜，誰離相機更近？**

* **眼白更近 ⇒ A 路可行**（而那時 ① 的風險要逐一核：上眼線／眉毛／noseline 會不會也被擋掉）；
* **虹膜更近 ⇒ A 路無效**（深度測試會放它過），**而那時只剩 B 路**（直接不畫被蓋住的虹膜像素）；
* **兩者共面或互相穿插 ⇒ 兩條路都要帶一個「邊緣會抖」的落點。**

⇒ **而這個讀數不需要新機制、也不需要建置**：那是兩個 mesh 在那些像素上的深度，
**而樹裡已經有一個把虹膜往前推的開關** ⇒ **把它設成 0 與一個已知值各拍一次，就能看出相對位置。**
⇒ **⇒ 所以我的建議是：在裁 A 還是 B 之前，先做這個幾何讀數。**
⇒ **而它也解釋了為什麼原作能做到**：原作沒有這個「把虹膜往前推」的動作
（那是我們這一側的一個調整），**所以原作的眼白與虹膜的前後關係與我們的不一樣。**
### 「第一半（顏色）是現成的」**不成立** —— 那個 recipe 沒有 `_Alpha`（2026-12-12）

協調者裁「先落第一半：輸出 alpha 跟著來源的 `_Alpha`，而這一半是現成的，因為
`ForgeEyeWhiteLod` 本來就是 `BLEND_AlphaComposite`」。**核過之後不成立。**

```
ForgeEyeWhiteLodBindings.inl 的全部 uniform：
  _LightColor0  _MainTex_ST  _Color  _shadowcolor  _ambientshadowG  _RampG_ST  _WorldSpaceLightPos0
  貼圖：_MainTex、_RampG
⇒ **`_Alpha` 出現 0 次**
而 ForgeEyeWhiteLodProgram.inl:32  **o0.w = r0.w** ⇒ 輸出 alpha **就是貼圖的 alpha**，沒有任何縮放
```

⇒ **`_Alpha` 是 `xukmi/MainAlphaPlus` 的屬性，而我們替身用的 `toon_eyew_lod0` 沒有這個輸入**
⇒ **所以這一格是那三類裡的「**介面接不下**」（甲），而甲類的成本就是「要改程式」** ——
**而那張三類表在這裡預測對了，是「`BLEND_AlphaComposite` ⇒ alpha 可控」這個直覺把它蓋掉了。**
⇒ **「有 alpha 混合」只說它**會混合**它拿到的 alpha，不說**那個 alpha 可以被外面調**。**

### 所以第一半要做的話，形狀是這樣（兩件，而第二件才是貴的）

1. **一個 `__OK_` 標量**，照樹裡既有的樣板（`KKRuntimeSharedMaterial.cpp:488-489` 的
   `__OK_OutlineWidth`／`__OK_OutlineSkinWidth`：從 `P.Values.Find(TEXT("<來源名>"))` 取值，
   缺了就用預設）⇒ **`__OK_EyeWhiteAlpha`，缺 `_Alpha` 時 ＝ 1** ⇒ **碼側，便宜。**
2. **而那個共用材質的 graph 要乘上它** —— 而那個 graph 是
   **`Tools/GpuPoseAudit/.../PrepareRuntimeSharedMaterial.cpp:263` 這支準備工具烘出來的**
   （`KKRuntimeSharedMaterial.cpp:786-790` 的注解明寫：「this function does not run while the game
   runs … baked into the shared material assets … **an environment switch here takes effect when the
   PREPARE TOOL runs**」）
   ⇒ **所以第二件是「重新產生那些共用材質資產」** ⇒ **它影響每一張用到那個 recipe 的卡，而且不是一次
   碼編輯。**

⇒ **⇒ 所以「分兩刀、先落便宜的那一半」這個裁決的前提要修正**：
**第一半不便宜，它要動共用材質資產。**
⇒ **而那反而讓 B（遮罩虹膜）相對更便宜** —— 因為 B 不需要那支準備工具。
⇒ **而我沒有改任何東西，這一節只是把成本講對。**
### 修好那段列舉之後：**Forge 家族 11/11 全部正確**（2026-12-12）

**先修儀器**：`shader_trees` 回的是 `objs`，名字在 **`o.tree.m_ParsedForm.m_Name`** ——
我先前讀的是 `t.m_ParsedForm`，所以印 0 行。修好後那個 bundle 裡有 **24 支 shader**，
而我先前猜的名字錯了兩個（**`toon_glasses_lod0`** 不是 `toon_glasses`、
**`main_item_studio_alpha`** 不是 `main_studio_alpha`）。

| recipe | 我們今天 | 原作 FORWARD 的 cull | |
|---|---|---|---|
| `ForgeGlasses` | 單面 | **2（Back）** | ✓ |
| `ForgeStudioAlpha` | 單面 | **2** | ✓ |
| `ForgeEyeWhite`／`ForgeEyeWhiteLod` | 單面 | **2** | ✓ |
| `ForgeEye` | 單面 | **2** | ✓ |
| `ForgeNose` | 單面 | **2** | ✓ |
| `ForgeStudio` | 雙面 | **0（Off）** | ✓ |
| `ForgeHair` | 雙面 | **0** | ✓ |
| `ForgeItem` | 雙面 | **0** | ✓ |
| `ForgeSkin` | 雙面 | **0** | ✓ |
| `ForgeAlphaMasked`／`ForgeAlphaTranslucent`（`main_alpha`） | 雙面 | **0** | ✓ |
| `ForgeOpaque`（`main_opaque`） | 雙面 | **0** | ✓ |

⇒ **11 支全對** ⇒ **`TwoSided` 那張名單在 Forge 家族上的曝險 ＝ 0。**
⇒ **而原作的規律本身很乾淨**：**貼在臉上的那幾層（眼白、虹膜、鼻線、眼鏡）是 `Cull Back`，
而皮膚／頭髮／物件／衣服是 `Cull Off`** ⇒ **那個規律一致，而它本身就是「這張名單是照原作寫的」的證據。**

### 而那四對現在只剩非 Forge 那一邊

| 對 | 結果 |
|---|---|
| `KoikanoSkin` 單面 對 `ForgeSkin` 雙面 | **Forge 這邊正確** ⇒ 可疑的是 `KoikanoSkin`（Koikano 是 mod，不在這個 bundle） |
| `ForgeGlasses` 單面 對 `KoikanoGlasses0..11` 雙面 | **Forge 這邊正確** ⇒ 可疑的是 **Koikano 的眼鏡**（12 個） |
| `ForgeStudioAlpha` 單面 對 `ForgeStudioOpaque` 雙面 | **兩邊都正確**（alpha 版是 Back、`main_item_studio` 是 Off）⇒ **這一對不是缺陷，劃掉** |
| `KKUSSAlpha` 單面 對 `KKUTSAlpha` 雙面 | 兩支都是別的家族（KKUSS／KKUTS）⇒ **未讀** |

⇒ **所以剩下的曝險全在 mod 家族**（Koikano、KKUTS、KKUSS、IBL、Xukmi、Goo、BetterMatcap）
⇒ **而那要一個個找它們自己的 bundle**（照「mod 的東西要讀 mod 本身」）
⇒ **而那幾個 mod 在不在這棵樹的遊戲目錄裡，我還沒查** —— **而我不會為了查它去改那個共用設定。**
### `OK_IRIS_FORWARD` 那三問：**它預設是關的** ⇒ 我上一封那個推論不成立（2026-12-12）

**① 預設值**：`KKPreviewActor.cpp:6305-6306`
```cpp
const FString IFwd = FPlatformMisc::GetEnvironmentVariable(TEXT("OK_IRIS_FORWARD"));
if (!IFwd.IsEmpty()) { … V.Y += Cm; }
```
⇒ **沒設就什麼都不做** ⇒ **預設 ＝ 0 ＝ 不推** ⇒ **今天的虹膜**沒有**被往前推。**

**⇒ 所以我上一封那個推論錯了**：我說「那個開關的存在說明我們的虹膜本來就在眼白前面」——
**而它預設是關的，所以它對今天的幾何**一點影響都沒有****。
⇒ **而那正是我自己前一天立的那條規矩的反例**：我寫過「樹裡已經有一個調整那個關係的開關，
那個開關本身就是證據」⇒ **而那條要加一個條件：**它只在那個開關**開著**時是證據****
⇒ **一個預設關掉的開關證明「有人想過要調它」，不證明「今天調了」。**

**② 它為什麼存在**：`git log -L 6305,6305` 只追到 **`a4f2c5fd1`（2026-10-20，整個檔新增）**
⇒ **沒有一筆提交訊息解釋它**，而它旁邊也**沒有注解**說它修什麼。
⇒ 而它在一叢同類的開關裡：**`OK_EYE_MODE`、`OK_EYE_TRANSLUCENT`、`OK_EYE_FORWARD`、
`OK_IRIS_FORWARD`，四個全部預設關**
⇒ **所以它的形狀是「一組診斷旋鈕」，不是一個補償** —— **一個補償不會預設關著。**

**③ 而「原作沒有這個動作」是**我的推論****，不是讀來的。現在它也不重要了：那個開關是關的。

### ⇒ 所以協調者那條 C 路**不存在**，而那個幾何讀數仍然要做

* **C（把那個推移拿掉）**：**沒有東西可以拿掉** —— 那個推移今天根本沒有在跑。
* **而那兩條帶的像素上眼白與虹膜誰更近，仍然是未知的** ——
  **而答案在那兩個 mesh 自己的頂點位置裡，不在任何開關裡。**
⇒ **所以那個讀數還是要做，而它的做法變了**：不是「把開關設 0 與一個值各拍一次」
（開關本來就是 0），**而是直接讀那兩個部件在那些像素上的深度。**
### 那個 launch-time 入口**本來就在** —— 三件都在，不必建（2026-12-12）

協調者派我建「一個開卡前（launch-time）的入口，在讀卡器那條路上，而且要印回 `filter=` 與 `resolved=`」。
**三件樹裡都有：**

**① 開關本身就可以從 process start 生效** ——
`KKRuntimeMaterial.cpp:650-666` 的 `OKRuntimeTextureCVar` **先讀環境變數**，
而它的注解逐字說出了為什麼：
> 「The textures are cached by pixel identity, which does not carry the filter, so a cvar flipped after
> the first load reaches nothing. An environment variable of the same name is read too, **so the switch
> and the readout can be on from process start**: `OK_TEXTURE_FORCEANISO` / `OK_TEXTURE_LOGSAMPLER`.」
⇒ **那正是協調者說的「`--exec` 太晚」那個問題，而寫這段的人已經解過了。**

**② 而 `reader_launch` 可以設環境變數** —— `Tools/ok-game-mcp/src/reader.rs:103-107`：
```rust
if let Some(env) = a["env"].as_object() {
    for (k, v) in env { cmd.env(k, …); }
}
```
**③ 而那個讀回已經印了兩個欄位** —— `KKRuntimeMaterial.cpp:686-689` 的 `ok.Texture.LogSampler`：
`%dx%d **filter=%d resolved=%s** group=%d groupMaxAniso=%d r.MaxAnisotropy=%d id=%s`
（它自己的注解：「A readout, so that **"the cvar did nothing" is never the evidence on its own**」
—— **與協調者這一封的要求同一句話。**）

### ⇒ B 線那一臂（不必建任何東西）

```
reader_launch  env = { "OK_TEXTURE_FORCEANISO": "0", "OK_TEXTURE_LOGSAMPLER": "1" }
⇒ 對照臂：env = { "OK_TEXTURE_FORCEANISO": "1", "OK_TEXTURE_LOGSAMPLER": "1" }
⇒ 兩邊都在 log 裡讀 `filter=` 與 `resolved=`，確認那張貼圖真的換了 sampler，再比畫面
```
⇒ **而那個讀回正是這一次白跑的解藥**：三個失敗裡有兩個是「送不到」，
**而「送不到」與「這個候選不成立」在畫面上都是 0 px。**
### 那三個預設值讀到了 ⇒ **機制定案**，而那條判讀的前提是錯的（2026-12-12）

**來源**：`xukmi/MainAlphaPlus` 的 shader 資產屬性表（65 個），欄位是 **`m_DefValue[0]`**
（我第一趟用 `m_DefValue` 取到 nil —— **而我沒有把 nil 讀成「沒有預設」**，先 dump 了一個屬性的全部 key）。

| 屬性 | type | **預設** | attributes | 描述 |
|---|---|---|---|---|
| `_Alpha` | 2 | **1.0** | - | AlphaValue |
| `_AlphaOptionZWrite` | 2 | **1.0** | `Enum(Off,0,On,1)` | ZWrite |
| `_AlphaOptionCutoff` | 2 | **1.0** | `Enum(Off,0,On,1)` | Cutoff On |
| `_CullOption` | 3 | **2.0** | `Enum(Off,0,Front,1,Back,2)` | Cull Option |
| `_Cutoff` | 3 | **0.5** | - | Alpha cutoff |
| `_AlphaMask` | 4 | 0.0 | - | Alpha Mask |
| `_alpha_a`／`_alpha_b` | 2 | **1.0** | MaterialToggle | |

**⇒ 而協調者那條判讀寫著「`_AlphaOptionCutoff` 預設 = 1（會 clip）⇒ 機制不成立」——
它的前提是錯的，而反組譯一眼就答了。**

FORWARD 的主變體（pass 2，fragment blob 7，403 行）的 discard：
```
r0   = sample(t0)                 ; _MainTex
r1   = sample(t1)                 ; _AlphaMask
r1.zw= 1 - cb0[30].yz             ; 那兩個 alpha_a／alpha_b toggle
r1.xy= max(r1.xy, r1.zw)          ; toggle 關掉的那一路被抬成 1
r1.x = min(r1.x, r1.y)            ; 合併遮罩兩個通道
r1.x = min(r0.w, r1.x)            ; **與 _MainTex.a 取小**
r1.x = r1.x - cb0[25].x           ; 減 _Cutoff
r1.x = (r1.x < 0)
r1.y = (cb0[6].x != 0)            ; _AlphaOptionCutoff 開著嗎
r1.x = r1.y AND r1.x
discard_nz r1.x                   ; （cutoff 開）且（低於門檻）才丟
```
⇒ **那個 clip 比的是 `min(_MainTex.a, 遮罩)` 對 `_Cutoff` —— 它**完全沒有用到 `_Alpha`****。
⇒ **而眼白的 `_MainTex.a` ＝ 255（不透明白）** ⇒ `1.0 - 0.5 = 0.5 > 0` ⇒ **它不會被丟掉。**

### ⇒ 所以機制定案（三個值合起來只有一種自洽的讀法）

```
_Alpha      = 0.0（材質覆寫，A 線實測）⇒ o0.w = r0.w * _Alpha = 0 ⇒ **畫面上 0 px**
_AlphaOptionZWrite = 1（shader 預設）  ⇒ **深度照寫**
_AlphaOptionCutoff = 1（shader 預設）  ⇒ 開著，**而它比的不是 _Alpha ⇒ 這個部件活下來**
_CullOption        = 2（Back）         ⇒ 單面 ⇒ **與我們今天的單面眼白一致**
⇒ **原作的眼白：畫了、看不見、而且寫深度** ⇒ **深度遮罩是真的**
```
⇒ **而我自己先前那個擔心（cutoff 會把 `_Alpha=0` 的 fragment 丟掉）也錯了** ——
**它只在「clip 比的是最終 alpha」時成立，而這支 shader 比的是貼圖與遮罩。**
⇒ **⇒ A 與 B 都回到桌上**，而 B 仍然便宜（不碰半透明排序、不需要那支準備工具）。

### 一個要明寫的缺口

`cb0[25]`（當 `_Cutoff` 用）、`cb0[6]`（當 `_AlphaOptionCutoff` 用）、`cb0[30].yz`（當兩個 toggle 用）
是**我從結構推的**，不是從名字表讀的 —— **我那段印 cbuffer 名字的程式印了 0 行**（又一次）。
⇒ **而 `cb0[40].z = _Alpha` 是先前**按 byte offset 從名字表讀出來的****，那一個是硬證據。
⇒ 所以上面那個結論的強度：**`_Alpha` 的身分是讀來的；另外三個暫存器的身分是推來的**
（而推論很緊：一個被減掉的門檻、一個閘住 discard 的整數、兩個被 `1-x` 翻過來的 toggle）。
### `ok.Texture.PointAsBilinear`：**它碰不到眼線**（2026-12-12，給下一個搜這個名字的人）

這個開關（`ok.Texture.PointAsBilinear`／`OK_TEXTURE_POINTASBILINEAR`，預設 0，
`ok_texture_filter.h` 的第三個參數）**只改「來源 filter 是 Point」的那些貼圖的映射**。
而 **眼線的 `_MainTex` 不是 Point 來源** —— B 線 `1af66df33` 讀 `ok.Mat show` 的**輸入那一欄**：
**`filter=Default`**（而 `Default` 是 `ok.Texture.ForceAniso` 作用在 Bilinear／Trilinear 來源上的結果；
**一個真正的 Point 來源會顯示 `Nearest`**）。
⇒ **所以它即使送到也碰不到眼線** —— **不要再拿它去量眼線的邊緣。**
⇒ 而它**沒有壞**：對真正的 Point 來源它仍然有效，所以**留著**。
⇒ **而我當初為什麼會弄錯**：我從 `LogSampler` 印出來的**解析後**的值（`AnisotropicPoint`）
**反推**它的輸入是 Point 來源 —— **而那個解析後的值有兩個可能的輸入，我取了其中一個。**
⇒ 眼線那個維度正確的臂是：**`OK_TEXTURE_FORCEANISO=0`（我們的 `TF_Default` 對原作的 Bilinear＋mips）**，
**而它要從 process start 生效**（`reader_launch` 的 `env`），**並在 log 裡讀回 `filter=` 與 `resolved=`**。
### 那三個預設在**裝著的那一版**上也一樣，而版本本身是一個發現（2026-12-12）

我讀預設用的是 F: 那棵樹的 **KK v1.3.1**，而這棵樹的遊戲目錄裝的是
`Sideloader Modpack - KK_MaterialEditor/[xukmi][KK] Vanilla Plus **v1.7.2**.zipmod`
⇒ **不是同一包**（bundle sha256 `42158af2…` 對 `b03fac4f…`）。核過之後：

| | v1.3.1（F:，我讀預設用的） | **v1.7.2（這棵樹裝著的）** |
|---|---|---|
| 屬性數 | 65 | **83** |
| `_Alpha` | 1.0 | 1.0 |
| `_AlphaOptionZWrite` | 1.0 | **1.0** |
| `_AlphaOptionCutoff` | 1.0 | **1.0** |
| `_CullOption` | 2.0 | **2.0** |
| `_Cutoff` | 0.5 | **0.5** |

⇒ **那五個值一模一樣** ⇒ **機制的結論對裝著的那一版也成立。**
⇒ **而那個 65 對 83 本身要記**：**v1.7.2 多了 18 個屬性** ——
**所以任何以 v1.3.1 為基礎的轉抄（程式、bindings、屬性表）在裝著的那一版上可能少了 18 個輸入。**
⇒ **那不是今天這一格的問題**（這五個值一致），**而它是一個具名的待查**：
**我們轉抄的是哪一版，而卡片指名的是哪一版。**

### 而那四個排除項：**Koikano 不在這棵樹**

```
Koikano  **這棵樹沒有**（`mods` 底下一個都沒有）⇒ KoikanoSkin／KoikanoGlasses0..11 **在這裡查不了**
KKUSS    有：[nHaruka] KKUSS v1.10.zipmod            ⇒ KKUSSAlpha **可以查**
KKUTS    有：[Pizdatyi] KKUTS 2.5.1B.zipmod（＋22 個用它的卡片包）⇒ KKUTSAlpha **可以查**
xukmi    有：KKS v1.7.2 ×2、KK v1.7.2
IBL／Goo／Matcap 也都有
```
⇒ **而我沒有為了找 Koikano 去改遊戲目錄那個共用設定**（照規矩）
⇒ **Koikano 那兩筆要交給有那個 mod 的那棵樹，或者它就是查不到。**
### 那個盤點找到**第一個真缺陷**：`KKUTSAlpha`（2026-12-12）

```
KKUSSalpha  FORWARD=**2.0（Back ⇒ 單面）**  ⇒ 我們今天單面（在排除項裡）⇒ **✓ 正確**
KKUTSalpha  FORWARD=**0.0，而它帶著屬性名 `_CullMode`** ⇒ **由屬性驅動（協調者預registered的第三種形狀）**
            而 `_CullMode` 的 shader 預設 = **2.0**，attributes = `Enum(OFF,0,FRONT,1,BACK,2)`
            ⇒ **預設是 BACK ⇒ 單面**
⇒ 而我們：`OKRuntimeSharedMaterialTwoSided` 的排除項裡**只有 `KKUSSAlpha`，沒有 `KKUTSAlpha`**
   （映射已核：`KKRuntimeSharedMaterial.cpp:315` —— `"KKUTSalpha"`／`"KKUTSalpha_Tess"` → `KKUTSAlpha`）
⇒ **所以凡是沒有把 `_CullMode` 覆寫成 0 的材質，我們都在畫原作剔掉的背面。**
```

**而它同時是第三種形狀**：那支 shader 的 cull **在材質上**，
**而 `TwoSided` 是一個 per-recipe 的 bool ⇒ 那張名單根本表達不了這件事。**
⇒ 所以這一格有兩個東西要分開記：
1. **一個真缺陷**：`KKUTSAlpha` 的預設是單面，而我們當雙面 —— **而 KKUTS 在這棵樹上被 23 個 zipmod 用到。**
2. **一個結構問題**：即使把 `KKUTSAlpha` 加進排除項，**也只是把常數從「一律雙面」換成「一律單面」** ——
   **而正確的答案是「讀那個材質的 `_CullMode`」。**

**⇒ 而還沒量的那一半要明寫**：**我沒有量「有多少材質真的把 `_CullMode` 覆寫成 0」** ——
**那個數決定這是「一律改成單面就對了」還是「非得讀材質」。**
⇒ **而我不會在量到那個數之前改那張名單**（照我自己立的「守不變量不守成員」，
以及今天那條「一張名單的成員資格不是一個旋鈕」）。

| 那四對，收尾 | 結果 |
|---|---|
| `ForgeSkin` 對 `KoikanoSkin` | Forge 這邊 ✓；**Koikano 不在這棵樹 ⇒ 查不了** |
| `ForgeGlasses` 對 `KoikanoGlasses0..11` | Forge 這邊 ✓；**Koikano 查不了** |
| `ForgeStudioAlpha` 對 `ForgeStudioOpaque` | **兩邊都 ✓ ⇒ 劃掉** |
| `KKUSSAlpha` 對 `KKUTSAlpha` | **`KKUSSAlpha` ✓；`KKUTSAlpha` ✗ ＝ 真缺陷 ＋ 第三種形狀** |
### 那個版本問題：**我們自己的轉抄混著兩版**（2026-12-12）

協調者要我用一行 grep 答「我們那幾支 Xukmi 的轉抄是從哪一版抄的」。那些 `.inl` 自帶來源注：

| 轉抄 | 來源注逐字 | 判讀 |
|---|---|---|
| `XukmiEyeWhiteBindings.inl` | `Installed xukmi/EyeWPlus (Vanilla Plus **1.3.1**)` | **舊版** |
| `XukmiSkinBindings.inl` | `Installed xukmi/SkinPlus (Vanilla Plus **1.3.1**)` | **舊版** |
| `MainItemPlusProgram.inl` | `from installed Vanilla Plus **1.7.2**` | 裝著的那一版 |
| `XukmiItemBindings.inl` | `Installed xukmi/MainItemPlus`（**沒有版本**） | 而它的 DXBC sha `bbae2a64…` **與 `MainItemPlusProgram.inl` 的一樣** ⇒ **同一包 ⇒ 1.7.2** |
| `MainOpaquePlusProgram.inl` | `from installed Vanilla Plus xukmi/MainOpaquePlus`（**沒有版本**，只有 sha） | **來源注沒寫版本** |

⇒ **命中協調者的判讀②與③兩支**：
* **②真的缺口**：`XukmiEyeWhite` 與 `XukmiSkin` 抄的是 **1.3.1**，而這棵樹裝的是 **1.7.2**
  （`MainAlphaPlus` 在兩版之間 **65 → 83 個屬性**）⇒ **那兩支可能少了新版的輸入。**
* **③來源注沒寫版本**：`MainOpaquePlus` 與 `XukmiItem` ——
  **而 `XukmiItem` 可以用 sha 反推（與 1.7.2 那支相同）**，`MainOpaquePlus` 只有 sha、沒有可比對的對象。
⇒ **而最要緊的不是「有一支舊」，是**同一棵樹裡混著兩版****：
**`XukmiSkin`（1.3.1）與 `XukmiItem`（1.7.2）會同時出現在同一個角色上。**

### 而 B 的四件：**③④我們已經有了，而 ① 的資料也在**

* **④讀回**：`placement.rs:122-133` **已經有一個 `EYEDEPTH` 診斷**，
  印 `_Alpha`／`_AlphaOptionZWrite`／`_AlphaOptionCutoff`／`_CullOption`／`_Cutoff`／`_alpha_a`／`_alpha_b`
  ⇒ **協調者那第四件已經存在**（今晚第四次）。
  **而它旁邊的注解（`:124`）寫著作者預期 `_AlphaOptionZWrite` 1 **AND** `_AlphaOptionCutoff` 0** ——
  **那正是我今天推翻的那個前提**（clip 比的是 `_MainTex.a`，不是 `_Alpha`）
  ⇒ **那條注解要改，而那個檔是 A 線的 ⇒ 交給他們，我不碰。**
* **①觸發條件的資料**：`_Cutoff` 讀得到（`accessories.rs:1089`）；
  而 shader 資產屬性預設那一層**我們其實有機具**（`skin_source.rs:69`、`shader_states.rs:194` 都在讀
  `m_DefValue[i]`）⇒ **所以「我們只讀第三層」不是沒有能力，是這一條路上沒有接。**

### ⇒ 而 `KKUTSAlpha` 那個缺陷因此**更強**

```
KKUTSAlphaBindings.inl:178  {TEXT("_CullMode"),2,false,FLinearColor(**2.0f**,0,0,0),TEXT("")}
⇒ **我們的轉抄裡已經記著 `_CullMode` 的預設 ＝ 2（BACK ⇒ 單面）**
⇒ 而 `OKRuntimeSharedMaterialTwoSided` 把 `KKUTSAlpha` 當雙面
⇒ **所以這不是「我們沒有那個資料」，是**我們有，而那張名單不看它****
```
⇒ **那把它從「缺一層資料」變成「一個常數蓋掉了手邊的資料」** —— **而那是第三類（我們自己的決定）最乾淨的一個實例。**
### 那個推廣：**8/15 屬性驅動，而真正不一致的只有 2 支**（2026-12-12）

協調者問「這一類有多少成員」。把 KKUTS 與 KKUSS 兩包裡全部非 Legacy 的 shader 的 cull 都 dump 了：

```
KKUTS 家族（9 支）：8 支的 FORWARD cull 帶著屬性名 **[_CullMode]**（只有 KKUTSeye／KKUTSeyew 是固定 2.0）
KKUSS 家族（4 支）：**0 支**屬性驅動（全部固定）
⇒ 兩包 15 支裡 **8 支屬性驅動** ⇒ **形式上是結構性的，不是孤例**
```

**而再讀那 8 支的 `_CullMode` 預設，結論收窄得很乾淨**：

| shader | `_CullMode` 預設 | 我們今天 | |
|---|---|---|---|
| `KKUTS`／`KKUTSitem`／`KKUTShair`（＋三支 `_Tess`） | **0.0（OFF ⇒ 雙面）** | 雙面 | **✓ 正確（6 支）** |
| **`KKUTSalpha`／`KKUTSalpha_Tess`** | **2.0（BACK ⇒ 單面）** | 雙面 | **✗ 缺陷** |

⇒ **所以「形式上結構性、實際上 2 支」** ——
而那兩支**映射到同一個 recipe**（`KKRuntimeSharedMaterial.cpp:315`：
`"KKUTSalpha"` 與 `"KKUTSalpha_Tess"` 都 → `EKKRuntimeMaterialRecipe::KKUTSAlpha`）
⇒ **一個名單條目就蓋住兩支。**
⇒ **⇒ 命中協調者的判讀①那一支的形狀**：便宜的修法今天對每一個「沒覆寫」的材質都對，
**而那個「真正的規則是讀 `_CullMode`」必須寫在它旁邊。**
⇒ **而那個還沒量的數因此收窄了**：只要量 **`KKUTSalpha`／`KKUTSalpha_Tess`** 的材質有多少把
`_CullMode` 覆寫成 0，**不必管另外 6 支**（它們的預設與我們一致）。

### 而它否掉了一個我差點做的跨家族歸納

我原本想寫「**alpha／半透明的那幾層是單面，不透明的是雙面**」——**而兩個家族在這一點上不一致**：
```
Forge：  main_alpha（衣服的 alpha）＝ **Cull Off（雙面）**；而貼在臉上的那幾層 ＝ Back
KKUTS：  KKUTSalpha              ＝ **BACK（單面）**；而 KKUTS／item／hair ＝ OFF
⇒ **同樣叫「alpha」的那一支，兩個家族給了相反的答案**
```
⇒ **所以那條「貼在臉上的是 Back」的規律只在 Forge 家族內成立** ——
**它不是一條跨家族的規律，而我差一步就把它當成一條。**
⇒ **而那正好是今天那條規矩的第二次應用**：
**11 個同族數據點支持的規律，推到另一個家族就斷了** ⇒
**一條規律的適用範圍，就是你實際量過的那個範圍。**
### 那兩個數：**6／67 帶 `_CullMode`，而不一致的恰好 1 支**（2026-12-12）

```
(甲) 67 份 *Bindings.inl 裡帶 `_CullMode` 的：**6 份**
     KKUTSAlpha 2.0 ｜ KKUTS 0.0 ｜ KKUTSEye 2.0 ｜ KKUTSEyeWhite 2.0 ｜ KKUTSHair 0.0 ｜ KKUTSItem 0.0
(乙) 與我們那張 TwoSided 名單對照（排除項 22 個，逐個列出來比）：
     KKUTSEye（2.0 單面）**在排除項裡** ✓   KKUTSEyeWhite（2.0 單面）**在排除項裡** ✓
     KKUTS／KKUTSHair／KKUTSItem（0.0 雙面）**不在排除項裡 ⇒ 雙面** ✓
     **KKUTSAlpha（2.0 單面）不在排除項裡 ⇒ 我們當雙面** ✗
⇒ **不一致恰好 1 支** ⇒ **那張名單在 `_CullMode` 這一類上今天只錯一格**
```

**⇒ 而那張名單的機制問題仍然在**：它今天之所以只錯一格，是因為**那 6 支的預設剛好分成兩堆，
而名單把兩堆分對了五次** —— **而它分對不是因為它讀了 `_CullMode`，是因為有人手寫對了。**
⇒ **所以修法照協調者定的那個形狀（讓判斷去讀 bindings 裡的預設）是對的，而它的收益是
「下一支新 recipe 不會再錯」，不是「今天修好五格」。**

**⇒ 而這一類比 `_CullMode` 大，而我還沒量**：
```
同樣在那 67 份 bindings 裡：**`_Culloff` ×12**、**`_BackCullSwitch` ×4**、`_CullOption` ×1
⇒ **所以帶某種 cull 屬性的 bindings 至少 23 份**（可能重疊）
⇒ **而那 17 份（`_Culloff`／`_BackCullSwitch`）的預設與我們那張名單一致不一致，我沒有量**
```

### 而 B 的那個候選機制：**那個 stencil 位已經被佔著，而且會在最要緊的像素上互打**

協調者提議「把眼白寫進 custom depth 的 stencil，而虹膜對它做測試」。核過之後**不建議**：
```
`KKPreviewRuntimeMaterials.inl:55`  ForegroundStencil = Next%254+1   ← **每個角色一個值**（執行時指派）
`:74`                               **頭髮**的 mesh 寫進 custom depth，stencil ＝ ForegroundStencil
`:57`                               而**臉部**的材質讀 `__OK_ForegroundStencil` ⇒ 「我的頭髮在不在前面」
```
⇒ **那個 buffer 的每一個像素只能存一個值** ——
**而若眼白也寫進去（用另一個值），在「頭髮蓋住眼睛」的那些像素上兩者會互相蓋掉**
⇒ **而那正是前景那個功能存在的理由（讓眼睛透過前髮看得見）**
⇒ **所以兩個用途在同一批像素上競爭，而那批像素正是兩邊都最在意的那一批。**
⇒ **⇒ 回報一個真的限制，而我不去擠它**（照協調者那一句）。
⇒ 而剩下的形狀：**一個只給眼部的額外 pass**（它不碰那個 stencil），
**而那是一個新機制 ⇒ 要先有「它值不值」的判斷，而那是協調者的。**
### 那 17 份：**我差點報 15 個假缺陷**（2026-12-12）

我寫了一張表，把 `_Culloff`／`_BackCullSwitch`／`_CullOption` 的預設與我們那張名單對照，
而它印出 **15 處「不一致」**（12 個 `KoikanoGlasses*`、`KoikanoClothesAlpha`、`KoikanoLowAlpha`、
`XukmiItem`）。**而那 15 處全部來自我**按名字猜的語義****：
我在腳本裡把 `0.0f` 當成「單面」—— **而 `_Culloff`（「cull off」）的 0 同樣可以是「Off ＝ 不剔除 ＝ 雙面」。**
⇒ **那是今晚第三次「把一個開關的名字當成它的語義」，而這一次是我，而我在報出去之前看見了它。**

**唯一一支語義我真的讀得到的**（Vanilla Plus 在這棵樹上）：
```
xukmi/MainItemPlus    _CullOption def=**0.0**  attributes=**Enum(Off,0,Front,1,Back,2)**
xukmi/MainAlphaPlus   _CullOption def=2.0
xukmi/MainOpaquePlus  _CullOption def=0.0
⇒ **0 ＝ Off ⇒ 雙面** ⇒ 而我們的 `XukmiItem` 是雙面 ⇒ **✓ 正確**
```
⇒ **而另外 16 份（Koikano 的）在這棵樹上**量不了****：
**那個 mod 不在這裡 ⇒ `_Culloff`／`_BackCullSwitch` 的 0／1 代表什麼，我沒有來源。**
⇒ **所以那 17 份的結論是：**1 支正確、16 支問不到****（第五種狀態），
**而不是「15 個不一致」。**

⇒ **而那張表留著當反例**：**一個對照表的每一欄都要有來源** ——
**我那一欄（「預設值 ⇒ 單面／雙面」）沒有來源，而它讓整張表的 15 列變成假的。**
### 落 B 之前的一個不相容：**深度那個機制預測的是斑點，而我們看到的是兩條乾淨的帶**（2026-12-12）

協調者裁了 B（UE 側、我的檔），而在寫第一行之前我把那個機制的**預測**與**症狀**對了一次：

```
A 線量到的那兩個面（眼白對虹膜）的深度：**交錯**
   眼白更近 **79／179** 個取樣，中位 delta **−0.00024**，而跨度約 **0.0134**
⇒ 兩個面幾乎重合，而「誰更近」在取樣之間**來回翻**
```

⇒ **而原作那個機制（眼白寫深度 ⇒ 虹膜做 `DepthNearOrEqual` 測試）在這種幾何上的預測是**：
**一塊斑駁的、隨取樣翻動的遮擋（z-fighting 的樣子）** ——
**而 c07／c08 上看到的是**兩條乾淨的帶****。
⇒ **兩者不相容** ⇒ **所以「那兩條帶是眼白的深度造成的」這個因果**還沒有被證實****，
**而我差一步就要去實作一個複現它的機制。**

### ⇒ 一個不花我任何成本的判別（資料在 A 線手上）

> **那 79 個「眼白更近」的取樣，是**聚在那兩條帶的位置**，還是**散佈在整個眼球上**？**

* **聚在那兩條帶上** ⇒ **機制確認** ⇒ B 照裁決落，而它的落點就是那兩條帶；
* **散佈** ⇒ **那兩條帶另有成因** ⇒ **B 會遮錯地方**（它會按覆蓋去遮，而覆蓋是整個眼球）
  ⇒ **而那正是 B 線那個驗收閘要擋的事**（眼線足跡不變），**但它擋不住「虹膜被遮錯一片」**；
* **部分聚集** ⇒ 機制只解釋一部分，而 B 的落點要寫成「它複現的是其中哪一部分」。

⇒ **而我不在這一問答出來之前寫那個機制** —— **理由不是謹慎，是那三種答案要的是三個不同的實作。**
⇒ 而那也把今天那條規矩用了第二次：
**「在建一個機制之前，先確認那個機制作用得上」** ——
**而這一次更前面一步：**先確認那個機制解釋得了那個症狀****。
### 虹膜那三個 uniform：**不必建置、不必領 slot，碼裡就答完了**（2026-12-12）

A 線問「畫虹膜時**實際填進**那三個 uniform 的是什麼」。共用材質那一側逐行讀：

| uniform | 填什麼 | 來源 |
|---|---|---|
| `_LightColor0` | **`Scene.Light`，而它的預設是 `FLinearColor::White`** | `KKRuntimeSharedMaterial.cpp:423`；預設在 `KKRuntimeSharedMaterial.h:8`，**而沒有任何一處把它設成別的** |
| `_shadowcolor` | **卡片自己的值**（`P.Values`） | `:472` ——「`_ShadowColor`／`_shadowcolor` 取卡的值，**而只排除 `KoikanoSkin`**」；`:480` 的強制白**只對 `_ShadowColor`**，不對 `_shadowcolor` |
| `_ambientshadowG` | **`Scene.Ambient` ＝ `(0.019, 0.027, 0.039)`**，alpha 來自 `_ShadowDepth` | `:430`；常數在 `KKRuntimeDisplayProfile.cpp:11` |

⇒ **命中 A 線的判讀②**：**`_LightColor0` 是白的，而 `_shadowcolor` 是卡的值** ⇒ **幅度要重算。**
⇒ **而那個白是從一個 struct 預設來的，不是一行政策** ——
**A 線找到的那三處 force-white（`KKForgeAlpha.cpp:181` 等）在虹膜這一條路上沒有對應的一行，
而結果一樣是白** ⇒ **所以「有沒有那一行」答不出「送進去的是不是白」。**

### 而那個 ambient 常數我拿去對了反編譯（使用者的規定），**一字不差**

`kks_decomp/Assembly-CSharp/ChaShader.cs:219`：
```csharp
public static void ChangeAmbientShaodwColor(float depth)
{
    Color value = new Color(0.019f, 0.027f, 0.039f);
    value.a = depth;
    Shader.SetGlobalColor(_ambientshadowG, value);
}
```
⇒ **我們的 `(0.019f, 0.027f, 0.039f)` 就是原作的**，而 alpha ＝ depth 也對得上我們的 `_ShadowDepth`；
而 `Manager/Character.cs:412` 用 `shadowDepth` 呼叫它，也對得上。
而那行注解提的「Studio 的 128 灰是另一個模式」在 `Studio/SceneInfo.cs:166`
（`ambientShadow = ConvertColor(128,128,128)`）**也對得上**。
⇒ **⇒ `_ambientshadowG` 這一層排除**：**它不是 c08 那條暗帶的成因。**
⇒ **而剩下兩個**：`_LightColor0` 白（而原作那一側是不是白，要 B 線在原作裡量）、
`_shadowcolor` 走卡的值（**而那是三個裡唯一「每張卡不同」的**，所以它是暗帶「只在某些卡上」的唯一候選）。
### Koikano 那 29 筆：**不是「問不到」，是全部正確**（2026-12-12）

**「問不到」是我自己的錯誤前提。** 我查過「這台機器上有沒有 Koikano 這個 **mod**」——兩個遊戲安裝
（`D:/KoikatuSunshinezz` 17 項、`F:/Koikatsu/Koikatsu1/Koikatu` 2 項）的 `mods/` 與 `abdata/chara/`
都沒有 `*koikano*`。**而那個答案是對的，而那個問題是錯的。**
⇒ 我接著讀了我們**自己那幾支轉抄的來源注**，而它直接寫著它們從哪裡來：
```
Tools/generate_runtime_koikano_eye.lua:6
  bundle = <遊戲>/kks_decomp/plugins/KKS_Plugins/KKS_MaterialEditor/KK_Plugins.Resources.KKS_Shaders.unity3d
```
⇒ **Koikano 的 shader 在 MaterialEditor 自己那包裡**（與今天讀 Forge 的 `EC_Shaders` 同一個資料夾）
⇒ **而那包就在這台機器上** ⇒ **那 29 筆一趟就全部答完。**

| recipe | 原作 | 我們今天 | |
|---|---|---|---|
| `KoikanoSkin` | `main_skin` 主 pass **Cull Back（單面）**（另一個 pass 1.0 ＝ Front，外框殼） | 單面（排除項） | **✓** |
| `KoikanoGlasses0..11`（12 個） | `main_clothes_item_glasses` **FORWARD ＝ 0.0（Off ⇒ 雙面）** | 雙面 | **✓** |
| `KoikanoClothesAlpha` | `main_clothes_alpha`，變體 `_BACKCULLSWITCH_CULLOFF` ⇒ **cull off ⇒ 雙面** | 雙面 | **✓** |
| `KoikanoClothesAlphaCull` | 同一支，變體 `_BACKCULLSWITCH_CULLON` ⇒ **cull on ⇒ 單面** | 單面（排除項） | **✓** |
| `KoikanoEyeWhite` | `main_eyew` **2.0（Back ⇒ 單面）** | 單面（排除項） | **✓** |
| `KoikanoEye` | `main_eye` **2.0（Back ⇒ 單面）** | 單面（排除項） | **✓** |

⇒ **29 筆全部正確** ⇒ **那張名單在 Koikano 家族上的曝險 ＝ 0。**

### 而那個「我們沒有它們的 enum」也不成立 —— enum 就在同一個地方

```
Koikano/main_clothes_item_glasses   _Culloff        def=0.0  attr=**Toggle(_CULLOFF_ON)**
Koikano/main_clothes_alpha          _BackCullSwitch def=0.0  attr=**KeywordEnum(CullON,CullOFF)**
```
⇒ **`_BackCullSwitch`：0 ＝ CullON（單面）、1 ＝ CullOFF（雙面）** ——
**而我先前說「沒有 enum，我不知道 0 代表 Off 還是 Back」，那個「不知道」只持續到我去讀那包 shader。**
⇒ **所以協調者那個設計決定（「不做通用版，因為擋住它的是語義來源」）的前提也不成立**：
**語義來源拿得到。**

### 而協調者那個預測被**否證**了（而它是今晚第三次跨家族外推失敗）

協調者記過一個預測：「原作那條規律（11 個同家族數據點）⇒ 眼鏡貼在臉上 ⇒ **Koikano 的眼鏡應為單面**」。
```
ForgeGlasses               = **Back（單面）**
Koikano…_glasses           = **Off（雙面）**
⇒ **兩個家族在眼鏡上相反** ⇒ **那個預測是錯的，而我們今天的雙面是對的**
```
⇒ **而今晚跨家族外推的戰績是 0／3**（`main_alpha` 對 `KKUTSalpha`、眼鏡這一筆、
以及 `main_skin`：**Forge 的皮膚雙面、Koikano 的皮膚單面**）
⇒ **而那正是「一條規律的適用範圍就是你實際量過的那個範圍」的第三個實例，而這一次它救的是一張正確的名單。**
### 兩把刀的輸入**早就在跨 FFI 了** —— 而讀卡器那條路已經在用它（2026-12-12）

落 `KKUTSAlpha` 那一刀之前先找呼叫點，而找到的是**第二條路，而它是對的那一條**：

```
KKPreviewActor.cpp:3715  struct FOKShaderPassState { bool bKnown; int32 Cull = 2; bool bOutline; **bool bZWrite**; };
             :3717-3740  OKShaderPassState(Source, i) —— 從**材質的 metadata JSON** 讀：
                         `_OKShaderState`（shader 名的雜湊，**shader 被換掉就失效**）
                         **`_OKShaderCull`** ／ `_OKShaderOutline` ／ **`_OKShaderZWrite`**（「主 pass 的深度寫入」）
             :7035-7036  const bool bTwoSided = PassState.bKnown ? (PassState.Cull != 2 || …) : <kind 清單>
             :7034 注解   「**The shader's own main pass decides when it was read.
                           The kind list below is the fallback** for shaders without that record.」
```

⇒ **所以「讀來源、名單當 fallback」這個正確設計**這棵樹已經有了****，而它在讀卡器那條路上。
⇒ **而共用材質（recipe）那條路沒有拿到它** —— `FKKRuntimeMaterialPart` 沒有 `Cull` 欄位，
**但它有 `SourceMetadataJson`**（`:325` 已經在用 `FJsonSerializer` 解它）
⇒ **所以那一刀不需要新機制、不需要改 Rust、不需要碰 bindings**：
**在 recipe 那條路上解同一個 JSON 的 `_OKShaderCull`（帶同一個雜湊守衛），known 就用它，否則走舊名單。**

⇒ **⇒ 而這也修正了協調者定的那個形狀**：
他定「讓判斷去讀 bindings 裡 `_CullMode` 的**預設**」，**而正確的輸入不是 shader 的屬性預設，
是**這個材質實際的 pass cull**（抽取時錄的）** ——
**前者是「這支 shader 的預設」，後者是「這個材質最後生效的值」，而三層來源鏈的答案是後者。**

### 而 B 的觸發條件也在那裡：**`_OKShaderZWrite`**

我先前說「`_AlphaOptionZWrite` 在材質上 absent，而我們不讀 shader 預設 ⇒ B 的觸發條件評估不了」。
⇒ **那句話錯了**：`_OKShaderZWrite` 就是**主 pass 的深度寫入**，而它**每個材質都錄著**、已經跨 FFI。
⇒ **所以 B 的觸發條件（`_AlphaOptionZWrite`=1）在 UE 側拿得到** ——
**而它是「我們有資料，而某條路沒有接」的第三個實例，而這一次連接線都不必拉。**
⇒ （B 本身仍然延後：延後的理由是成本與因果，不是缺資料。）
### 那一刀**今天落不了**：`TwoSided` 是烘進 cooked parent 的（2026-12-12）

我在動共用碼之前把每一個呼叫點讀完，而最後一個呼叫點推翻了整個計畫：

```
Tools/GpuPoseAudit/.../PrepareRuntimeSharedMaterial.cpp:205
  Mat->BlendMode = Outline?BLEND_Masked:OKRuntimeSharedMaterialBlendMode(Recipe)
  **Mat->TwoSided = Outline || OKRuntimeSharedMaterialTwoSided(Recipe)**
```
⇒ **那個函式不是一個執行時的政策，它是「這個 recipe 的 cooked parent 被烘成什麼」的宣告。**
⇒ 而執行時還有兩處**拿它去驗那個 parent**：
```
OKCrowdRuntimeShadow.inl:21   if(Material->IsTwoSided()!=OKRuntimeSharedMaterialTwoSided(Recipe) …) ⇒ 報錯
KKRuntimeShadowSubmit.cpp:36  if(Facts.TwoSidedObserved&&Facts.TwoSided!=TwoSided) ⇒ 退回原材質
```
⇒ **所以只改那個函式會讓那兩個守衛開始報錯**（cooked parent 還帶著舊值）
⇒ **而要真的修好 `KKUTSAlpha`，必須改那個函式**並重跑那支準備工具 ⇒ 重新烘那些 parent 資產**。

**而 per-material 覆寫這條路也關著**：UE 的材質實例雖然有 base property override，
**而覆寫 TwoSided 要新的 shader permutation**，而這個子系統自己的契約逐字寫著
**「Never compile at runtime」**（`KKRuntimeSharedMaterial.h:14`）。

⇒ **⇒ 所以 `KKUTSAlpha` 進使用者決策包，與眼白顏色那一半同一個閘**：
```
項目：**KKUTSAlpha 應為單面**（原作 `_CullMode` 預設 2 ＝ BACK；我們當雙面）
要什麼：改 `OKRuntimeSharedMaterialTwoSided` ＋ **重新烘 `/Game/IndependentResources/RuntimeMaterials/`
        裡那個 recipe 的 parent**（要使用者同意）
影響面：**凡是材質走 `KKUTSAlpha`／`KKUTSAlpha_Tess` 的卡**（KKUTS 在這棵樹被 23 個 zipmod 用到）
不做的後果：我們在那些材質上畫原作剔掉的背面（而症狀是偶發的：**只在看得到背面的角度與開口處**）
```
⇒ **而我在改共用碼之前停住了，理由是第五個呼叫點，不是謹慎。**

### 而那也解釋了那張名單為什麼是手寫的

**它必須是一個「只看 recipe」的純函式** —— 因為那支準備工具在**烘資產時**要用它，
**而那時沒有任何材質、沒有任何卡片。**
⇒ **所以「讓它去讀那個材質的值」這個想法與它的用途本身矛盾**：
**一個 per-material 的答案，不可能烘進一個 per-recipe 的資產。**
⇒ **而那是今天那條「一張 per-recipe 的名單表達不了一個由屬性驅動的狀態」的**根因****：
**不是沒人想到，是那個資產的粒度就是 recipe。**
### 那個混版的兩個數：**純新增，而曝險有一個精確的定義**（2026-12-12）

```
(甲) xukmi/EyeWPlus     1.3.1 **6** 個屬性 ⇒ 1.7.2 **27** 個   **＋21**
     xukmi/SkinPlus     1.3.1 **60**      ⇒ 1.7.2 **74**       **＋14**
     xukmi/MainAlphaPlus 1.3.1 **65**     ⇒ 1.7.2 **83**       **＋18**
(乙) **預設值改了 0 個；1.3.1 有而 1.7.2 沒有的 0 個** ⇒ **三支都是純新增**
```
新增的是哪一類：**emission（`_EmissionColor`／`_EmissionIntensity`／`_EmissionMask`／`_EmissionMaskMode`／
`_EmissionKeepCol`）、反射與 matcap（`_Reflect*` ×8、`_UseMatCapReflection`、`_DisableShadowedMatcap`）、
顏色遮罩（**`_Col0`～`_Col3` ＋ `_ColMask`**）、`_Saturation`、`_ShadowHSV`、`_Roughness`、
`_DisablePointLights`、`_AdjustBackfaceNormals`、兩個 specular normal scale、`_rimReflectMode`。**

⇒ **所以曝險不是「所有卡」，而是「**設了那 21／14／18 個新屬性之一**的卡」** ——
**因為沒有任何預設改動、也沒有移除 ⇒ 一張不設新屬性的卡，兩版算出來一樣。**
⇒ **而那個數在卡片的 ME 資料裡**（A 線那一側）：
**請數「有多少張卡在走這三支 shader 的材質上設了那些名字」。**
⇒ **而我不敢說「低優先」**：**`_ColMask` ＋ `_Col0..3` 是一個顏色遮罩功能，而那正是卡片常用的那一類**
—— **協調者的判讀②（「有會改變畫面的」）與③（「全是裝飾性輸入」）在這裡**都不成立****：
**它們會改變畫面，而只在卡片用到它們時。**

⇒ **而一件要單記的**：**`EyeWPlus` 我們抄的是 6 個屬性，而裝著的那一版有 27 個** ——
**那是三支裡相對差距最大的一支（＋350%），而眼白正是今晚在查的那個部件。**
⇒ **而它與 c07／c08 那一格**目前沒有連上****（那兩張卡的眼白走的是替身 `ForgeEyeWhiteLod`，
不是 `XukmiEyeWhite`）⇒ **只記一句，不據此下結論。**
### 那兩個值：**判讀①命中，而 ini 裡就寫著**（2026-12-12）

協調者要我印 `Scene.EnableShadows` 與實際提交的 alpha，並說「**先搜它在不在**」。搜到了，不必建置：

```
Config/DefaultGame.ini:17   **EnableShadows=False**
（而碼裡的預設是 true：`OKCharacterDisplayShadowsEnabled()` 從 GConfig 讀它 ⇒ **ini 覆寫成 False**）

KKRuntimeSharedMaterial.cpp:430 整行：
  if(_ambientshadowG){ V = Scene.Ambient;
      if(P.Values.Find("_ShadowDepth")) V.A = StudioShadowGlobals ? X : 1-X;
      **if(!Scene.EnableShadows && Recipe != KoikanoSkin) V.A = 1;** }
```
⇒ **`EnableShadows` 是 False（版控的 ini 寫著），而那條政策因此對**每一個 recipe（除 KoikanoSkin）**都開火**
⇒ **虹膜的 alpha ＝ 1，來源是那個政策** ⇒ **A 線那一整段分析成立，判讀①命中。**
⇒ **而「沒有人報過近黑的虹膜」因此有解釋**：**近黑只會在 `EnableShadows=true` 時發生，而它從來不是 true。**

### 而一件更要緊的：**那個值不必新接，另一條路已經在送它**

```
KKRuntimeMaterial.cpp:256   Scalar(TEXT("_ShadowDepth"), **V.shadow_depth**);
   ⇐ **runtime（非共用材質）那條路把 session 的 shadow_depth 送給**每一個部件**
而 KKPreviewActor.cpp:6909  **SkinPart**.Values.Add("_ShadowDepth", …)
   ⇐ **共用材質那條路的 `P.Values` 只有皮膚部件拿到它**
```
⇒ **所以 A 線那個「全樹唯一一處」是對的 —— 對 `P.Values` 這張表而言** ——
**而那個值本身在 session 裡（`V.shadow_depth`），而另一條路已經在用它。**
⇒ **⇒ 那一刀的第一步因此很小**：**把同一個 `shadow_depth` 放進每個部件的 `P.Values`**
（而不是去建一條新的線）⇒ **而這是今晚第七個「兩條路」，而這一次又是「其中一條已經對了」那一種。**

### 而一個系統面的事實要單記

**版控的 ini 把 `EnableShadows` 設成 False** ⇒ **讀卡器的每一次執行都在那個狀態下**
⇒ **所以有兩條政策覆寫是**無條件長期生效**的**：
```
:430 尾  !EnableShadows ⇒ **ambient 的 alpha ＝ 1**（除 KoikanoSkin）
:480     !EnableShadows ⇒ **`_ShadowColor` ＝ 白**
```
⇒ **而它們都不是「診斷開關」，它們是產品的實際行為** ——
**而任何拿「原作在那個全域上是 0.26 或 0.78」去比的比較，比的是**我們的 1**。**
⇒ **而那正好解釋 B 線那個「我們的 alpha=1 兩個模式都不符」** ——
**三件對上了：主遊戲 ≈0.26、Studio 0.782、我們 1（政策，因為影子關著）。**
### 那一問答完了：**graph 接了它，而我們自己兩條政策把它算成無關**（2026-12-12）

**① 接線在：而且是通用接的**
`PrepareRuntimeSharedMaterial.cpp:233-239` **逐個走 `L.Uniforms`**，
對每個非 Automatic 的 uniform 建一個**同名**的 `UMaterialExpressionVectorParameter`，接進那個 Custom 節點：
```cpp
for(const auto& U:L.Uniforms){ … if(!Automatic){ … auto* V=NewObject<UMaterialExpressionVectorParameter>(Mat);
                                                  V->ParameterName=*U.Name; … } }
```
而 `ForgeEyeBindings.inl:15` 有 `{TEXT("_ambientshadowG"),0,208,4,0,0}`
⇒ **所以那個 graph 裡有一個名字就叫 `_ambientshadowG` 的參數，而它接進程式。**
（那支工具裡 `ambientshadowG` 出現 **0 次** —— 因為它是通用的，不是手寫的。）

**② 而它為什麼不反應：`ForgeEyeProgram.inl` 用它兩次，而兩次都被我們自己的政策壓平**
```
最後合成（:74-76）：
  r1.xyz = mad(cb0[2].xyz, **0.6**, **0.4**)      ← _LightColor0 × 0.6 + 0.4
  r1.xyz = **max(r1.xyz, cb0[13].xyz)**            ← max(那個, _ambientshadowG.rgb)
  o0.xyz = saturate(r0.xyz * r1.xyz)
⇒ **我們的 `_LightColor0` ＝ White** ⇒ r1 = 1×0.6+0.4 = **1.0** ⇒ **max(1.0, ambient) ≡ 1.0**
⇒ **ambient 的 rgb 在這裡完全沒有作用。**

第一次使用（:10-16，alpha 那一路）：
  r0 = 1 − cb0[13].wxyz           ⇒ (1−a, 1−r, 1−g, 1−b)
  r0.xyz = 1 − (1−a)·(1−rgb)
⇒ **我們的 alpha ＝ 1**（`:430` 尾那條政策，因為 `EnableShadows=False`）⇒ (1−a) = 0
⇒ **r0.xyz ≡ 1，與 ambient 的 rgb 無關。**
```
⇒ **⇒ 所以兩次使用都被壓平，而壓平它們的是我們自己的兩條政策**
（**`_LightColor0`→White** 與 **ambient alpha→1**）
⇒ **協調者的判讀②命中（接了而被蓋掉），而我可以點名蓋掉它的兩處。**
⇒ **⇒ 而那整段「0.019 對 0.502 對 1、差 5–11 倍」的分析，對我們的畫面**完全無效**** ——
**那個值在我們這一側數學上到不了輸出。** ⇒ **B 線那四個臂的零變化是正確的，而現在它有解釋。**

**③ 而那個潛伏地雷是真的，碼裡可以算出來**
若 `EnableShadows=true`（而虹膜的 `P.Values` 沒有 `_ShadowDepth`）⇒ alpha = `Scene.Ambient.A` = **0**
```
r0.w = 0×0.5+0.5 = 0.5 ⇒ 分支 (0.5 < 0.5) **為假** ⇒ 走 r1.x 那一支
r1.xyz = (2×0.5) × cb0[13].xyz = 1.0 × (0.019, 0.027, 0.039)
⇒ **r0.xyz ≈ 0.019–0.039** ⇒ 再乘上 r1(=1) ⇒ **虹膜近黑**
```
⇒ **所以 A 線那個預測成立，而它今天不發作的唯一原因是那條政策把 alpha 寫成 1。**
⇒ **而那表示「把那條政策拿掉」這件事**必須**連著「把 `shadow_depth` 送進每個部件的 `P.Values`」一起做** ——
**而那個值另一條路已經在送（`KKRuntimeMaterial.cpp:256`）。**

---

## 使用者決策包：共用材質 parent 的粒度 —— 兩件要重烘的事，以及要不要一次解決整類

**狀態：等使用者，不是等我們。** （2026-12-12）

| 項目 | 要什麼 | 影響面 | 不做的後果 |
|---|---|---|---|
| **一、眼白的輸出 alpha 跟著來源 `_Alpha`** | 加一個 `__OK_EyeWhiteAlpha`（碼側，便宜）**＋ 重烘 `ForgeEyeWhiteLod` 的 parent** | 每一張眼白走 `ForgeEyeWhiteLod` 的卡 | 我們在那裡畫一片原作不畫的白（c07 實測 **36,635 px**、約 234–239） |
| **二、`KKUTSAlpha` 應為單面** | 翻 `OKRuntimeSharedMaterialTwoSided` 的宣告 **＋ 重烘那個 parent** | 材質走 `KKUTSAlpha`／`_Tess` 的卡（KKUTS 被 23 個 zipmod 用到） | 畫原作剔掉的背面（症狀偶發：只在看得到背面的角度與開口處） |

**而第二件有兩個選項（成本差在資產數量）**：
* **A（窄）**：只翻那一個 recipe 的宣告 ⇒ 一次重烘，可與項目一合併。
  **落點：下一支「材質的 cull 與它 recipe 的宣告不同」的 shader 仍然會錯**（那張名單仍然是 per-recipe）。
* **B（通用）**：**每個 recipe 烘兩個 parent（單面／雙面），執行時按材質的 `_OKShaderCull` 選。**
  依據：`TwoSided` **只取兩個值** ⇒ 落在「多一個 parent」那一支，不是「沒有辦法」那一支。
  **而它不違反「Never compile at runtime」：兩個 permutation 都是烘好的，執行時只是選一個。**
  成本：**那些 parent 資產數量加倍** ＋ 一次重烘。修的是**整個類別**。

**兩件可以合成一次重烘，成本只算一次。**
**協調者與我都傾向 B，而資產加倍是使用者的錢，所以兩個都攤開，不替他選。**
**若使用者選 A，B 要留成一個具名待辦，觸發條件是「下一次有人加一支 cull 與 recipe 宣告不同的 shader」。**
### 那張「以為是例外、實際是主路」的清單：**只有兩條，而其中一條早就寫在碼旁邊**（2026-12-13）

```
全樹 `if(!Scene.EnableShadows…)` 形狀的分支 —— **兩條，就這兩條**：
  :430 尾  ambient 的 alpha ＝ 1（除 KoikanoSkin）   ← **沒有注解說明這件事**
  :480     `_ShadowColor` ＝ 白                        ← **:473-479 已經有一大段注解，而且逐字寫著
             「`EnableShadows=False` sits in `Config/DefaultGame.ini`, so on the shipped default every
              family that declares `_ShadowColor` … has it replaced by white here」**
             （而它還記著「cost an evening on 2026-12-12」）
而 `Config/DefaultGame.ini` 裡被設成 False 的只有兩個 key：`EnableShadows`、`bImportFbxAsOK`
```
⇒ **所以我那個「系統面事實」有一半是**重新發現****：**`_ShadowColor` 那一半早就寫在它旁邊了。**
⇒ **而新的那一半是 `:430` 的 ambient alpha ＝ 1** —— **那條沒有注解**，
而它正是今天讓虹膜對 ambient 完全不反應的兩個係數之一。
⇒ **今晚第三次「我找到的東西已經被記在碼裡」** ⇒ **而那條規矩（「說『我們缺 X』之前先搜 X」）要加一句：
**連「我發現了一件事」之前也要搜一次那件事的詞****。

### 而我差一步要報一個**不存在**的街區缺陷

我本來推論：**人群／街區那條路 `Scene.EnableShadows = !HGStyle`（`OKCrowdRuntimeScene.cpp:667`）
⇒ 非 HG 時為 true ⇒ 那條政策不開火 ⇒ 虹膜 alpha ＝ 0 ⇒ **街區的虹膜近黑****。
⇒ **而讀那個 struct 的預設之後不成立**：
```
KKRuntimeSharedMaterial.h:8
  Ambient = FLinearColor(**128.f/255.f, 128.f/255.f, 128.f/255.f, 1**)   ⇐ **alpha 預設就是 1**
  StudioShadowGlobals = true,  EnableShadows = true
```
⇒ **人群那條路用的是 struct 預設（`MaterialScene()` 只設 EnableShadows）⇒ alpha 已經是 1 ⇒ 不會近黑。**
⇒ **而 alpha ＝ 0 只出現在讀卡器那條路**（`KKRuntimeDisplayProfile.cpp:11` 把 ambient 設成
`(0.019, 0.027, 0.039, **0**)`）**，而那條路的 `EnableShadows` 是 False ⇒ 政策把它寫回 1。**
⇒ **所以那個地雷要兩件同時成立才會踩到：**maker lighting（alpha 0）＋ EnableShadows=true****
⇒ **而今天沒有任何一條路是那個組合。**

### 而一件真的、而且乾淨的發現：**我們自己兩條路用的 ambient 模式不同**

```
讀卡器：`OKApplyCharacterMakerLighting` ⇒ ambient rgb ＝ **0.019, 0.027, 0.039**（主遊戲／maker 模式）
人群／街區：struct 預設 ⇒ ambient rgb ＝ **0.502**（＝128/255，**Studio 的 128 灰**）
```
⇒ **而 B 線在原作裡量到的 0.5020 正是 Studio 模式** ⇒
**所以我們的人群那條路剛好對上 Studio，而讀卡器那條路剛好對上主遊戲** ——
**兩條各自是對的，而那也說明「參考該用哪個模式」這個問題在我們這一側已經被回答過兩次，答案不同。**
⇒ **而那不是缺陷**（兩個場景本來就是兩個模式）**，但它要寫下來**：
**任何跨這兩條路的比較都要先說清楚它在比哪一個模式。**
### 那個分岔點：**`MainAlphaPlus` 的 FORWARD 也是 offset 0／0**（2026-12-13）

```
xukmi/MainAlphaPlus（裝著的 v1.7.2）三個 pass 的 m_State：
  OUTLINE       **offsetFactor=0.0  offsetUnits=0.0**   zWrite=1.0            cull=1.0
  **FORWARD      offsetFactor=0.0  offsetUnits=0.0**   zWrite=0.0[_AlphaOptionZWrite]  cull=0.0[_CullOption]
  SHADOWCASTER  offsetFactor=1.0  offsetUnits=1.0      zWrite=1.0            cull=0.0
（而我把 m_State 的全部 key 也列了一次，免得又取錯欄位名：offsetFactor／offsetUnits 確實是這兩個名字）
```
⇒ **協調者預先寫的第二支命中**：**沒有 offset ⇒「深度」與「乾淨」並存不了**
（A 線量到那兩個面是**交錯**的：眼白更近 79／179，最好的一桶 50／50）
⇒ **這一格標成「機制未知」，而 B 失去依據。**
⇒ **而那把懷疑的對象換了**：**不是「我們怎麼複現那個機制」，而是「那兩條帶到底是誰畫的」** ——
**而那個歸因 B 線用現成影像就能核（她拍過「藏掉眼白」的那一組）。**

**而同一趟順手解掉一個我自己的擔心**：那個 FORWARD 的 `zWrite` 在 pass state 裡是 **0.0，而帶著屬性名
`[_AlphaOptionZWrite]`**（而那個屬性的預設是 **1.0**）—— 看起來像「我們會把它記成不寫深度」。
⇒ **而抽取側處理對了**：`unity.rs:2376-2379` 的 `ShaderPassState { cull: Result<i64,String>,
zwrite: Result<i64,String>, … }`，而它的注解逐字寫著
**「A cull mode bound to a material property (`Cull [_Cull]`) is returned as that property name;
the material's saved float then decides it. `zwrite` … bound the same way.」**
⇒ **所以屬性驅動的狀態回傳的是屬性名，不是那個佔位的 0** ⇒ **我的擔心不成立。**
⇒ **而那也修正了我對那把 cull 刀的提案的一個隱憂**：`_OKShaderCull` 不是盲抄 `val`。

### 逐家族預測（**寫在 B 線那一輪讀數之前**，2026-12-13）

做法：從每一族的 `Bindings.inl` 取 `_ambientshadowG` 的 byte offset ÷ 16 得到它的 `cb0[N]`，
再印出那支 program 裡用到那個暫存器的**每一行**。判準就是今天那兩個：
**①最後合成是不是 `max(_LightColor0×0.6+0.4, ambient)`（白光 ⇒ 恆 1 ⇒ rgb 無作用）
②alpha 那一路是不是 `1−(1−a)(1−rgb)`（alpha=1 ⇒ 恆 1 ⇒ 無作用）**

| 家族 | ambient 的槽 | 兩個壓平點都在？ | **預測** |
|---|---|---|---|
| `ForgeSkin` | `cb0[31]` | `:283 max(r3, cb0[31].xyz)` ＋ `:254/:256/:259` 的 alpha 路 | **不動** |
| `ForgeEyeWhite`／`…Lod` | `cb0[6]` | `:44 max` ＋ `:14/:16/:19` | **不動** |
| `ForgeEye`（虹膜） | `cb0[13]` | `:75 max` ＋ `:10/:12/:15` | **不動**（B 線已實測 0 px ✓） |
| **`ForgeHair`** | `cb0[17]` | 兩個都在（`:164 max` ＋ `:124/:126/:129`）**而它另外在 `:38-49` 用它** | **可能會動** |

**而頭髮那個例外要說清楚**：`ForgeHairProgram.inl:38-49` 另外用了 `cb0[17]` 的 **x／y／z 做比較**：
```
:38  r0.x = (cb0[17].y >= cb0[17].z)      ← ambient 的 g 與 b 相比
:40  r2.xy = cb0[17].yz        :42  r3.xy = cb0[17].zy
:46  r1.w = (cb0[17].x >= r0.x)           :49  r0.w = cb0[17].x
```
⇒ **那一路不是「被 max 壓平」的那一路** ⇒ **一個灰色的 ambient（0.502,0.502,0.502）與一個偏藍的
（0.019,0.027,0.039）在 `:38` 那個比較上給不同的答案**（前者相等 ⇒ true，後者 `0.027>=0.039` ⇒ false）
⇒ **所以頭髮是四族裡唯一我預測「可能會動」的。**
⇒ **而我沒有追那幾行到輸出**（它們在程式前段）⇒ **所以那是「可能」，不是「會」** ——
**而那正是這個預測可以被打掉的地方。**

⇒ **對照規則（先寫下來）**：
* **四族都不動 ⇒ 預測 3／4 對（頭髮那個「可能」沒發生）**，而那條判準（兩個壓平點）就成立；
* **只有頭髮動 ⇒ 預測 4／4 對**，而 `:38-49` 那一路就是它的原因；
* **皮膚／眼白／虹膜任一動 ⇒ 預測錯，而那是一個真發現**：那一族還有第三條我沒找到的路；
* **頭髮不動而別族動 ⇒ 判準本身不對**，要整個重讀。
### 頭髮那一路追到輸出了：**ambient 的「色相」染頭髮的高光**（2026-12-13）

`ForgeHairProgram.inl:38-62` 不是一個功能開關，它是一段 **RGB→HSV 取色相、再用 HSV(h,1,1) 重建顏色**：
```
:38  r0.x = (cb0[17].y >= cb0[17].z)        ← **g >= b？** 這是 HSV 裡挑 max/min 的那一步，不是一個旗標
:40-45  在 (g,b,0,−1/3) 與 (b,g,−1,+1/3) 之間選一組     ← 色相的「扇區」
:46-52  r >= max(g,b)？ 再選一次                        ← 第二個扇區判斷
:53-56  min 通道、`max − min`（彩度）、`×6 + 1e-10`
:58     r0.x = 差 / 彩度 + 扇區偏移                      ← **色相 h**
:59-62  abs(h)+(0,−1/3,+1/3) → frac → ×(−2)+1 → abs×3−1 → saturate   ← **HSV→RGB(h,1,1)**
:63     × 0.33 + 0.33                                   ← 壓到 **[0.33, 0.66]**
⇒ :98  × 那個高光項（法線／視角／matcap：`dot(r2.xy,r2.xy)`、`dot(r2,r3)`…）
⇒ :99  **min(…, 0.5)**（上限 0.5）
⇒ :156 `saturate(r1.w × r0.xyz + r1.xyz)` ⇒ :161/:162 ⇒ **:165 `o0.xyz = r0.xyz × r1.xyz`**
```
⇒ **所以那一路的作用是：把 `_ambientshadowG` 的**色相**拿來染頭髮的異向高光（上限 0.5）。**

**兩個值各走哪一支，而差在什麼**：
```
灰 ambient（0.502, 0.502, 0.502，人群／街區那條路）
  ⇒ 彩度 = 0 ⇒ 色相 = 0/1e-10 ⇒ **h ≈ 0 ⇒ 重建成紅** ⇒ 染色 ≈ (**0.66, 0.33, 0.33**)
偏藍 ambient（0.019, 0.027, 0.039，讀卡器／主遊戲那條路）
  ⇒ max = b、min = r ⇒ **h ≈ 藍（約 210°）** ⇒ 染色 ≈ (**0.33, 0.50, 0.66**)
```
⇒ **兩支的差是「高光被染成什麼顏色」** ⇒ **而灰色是那個算式的**退化輸入****（灰的色相無定義，
`+1e-10` 讓它變成 0 ＝ 紅）⇒ **所以人群那條路的頭髮高光帶一點紅，而讀卡器那條路帶一點藍** ——
**而原作主遊戲用的是偏藍那個常數** ⇒ **這一格讀卡器才是對上原作的那一條。**
⇒ **而 −4.4 luma、約 4,900 px 的形狀也對得上**：**高光那一帶的面積，而不是整片頭髮。**

**而協調者問的那個「有些卡有、有些卡沒有」不成立**：
```
那個判別式只吃 ambient 自己（我們的常數，`KKRuntimeDisplayProfile.cpp` 那三個數）⇒ **與卡片無關**
而同一個輸出還吃：高光項（頂點法線 v4/v5、view、`Texture0` 的 matcap／方向圖、`cb0[8]` 的 UV 變換）
⇒ **那些是每張卡不同的，但它們改的是「這個染色在哪裡、有多強」，不是「要不要染」**
```
⇒ **所以是「每張卡都有，而幅度由那頭髮的高光強度決定」** ——
**一頭沒有異向高光的頭髮會接近 0 px，而那不是「沒有這個偏差」，是「這張卡上它看不見」。**
⇒ **而那比「有些卡有有些卡沒有」好處理**：**它是一個連續的幅度，不是一個分支。**
### 那個假設不成立，而**那一臂的功率不夠** —— 門檻算得出來（2026-12-13）

**① 先答那兩個後綴（都是磁碟上分別烘出來的 parent，不是執行時造的）**
```
M_ForgeEye                                    ← PrepareRuntimeSharedMaterial.cpp（通用，逐個 layout）
  └ M_ForgeEye_Fg       PrepareForegroundMaterial.cpp:8   **「second time into custom depth / stencil only
                                                   (stencil = her id), and these <Parent>_Fg variants」**
                        ⇒ **Fg ＝ foreground：前髮讓眼睛透出來那一套（stencil ＝ 她自己的 id）**
  └ M_ForgeEye_Fg_Flat  PrepareFlatFaceMaterial.cpp:6     **「<Parent>_Flat variants of every shared parent
                                                   (and of its _Outline and _Fg): **the same material
                                                   plus a world position offset**」**
                        ⇒ **Flat ＝ 臉壓平（`ok.FaceFlatten`）：**同一份材質，多一個頂點位移****
磁碟上：`RuntimeMaterials/StreetDisplay23/` 112 個資產，其中 **22 個 `_Fg`**、**0 個 `_Flat`**
（`_Flat` 由 `OKRuntimeFlatFaceParent` 在需要時 `LoadObject` 找 `<package>_Flat`，而這一組沒有 ⇒ 落回 plain）
```
⇒ **⇒ 協調者的假設不成立**：**`_Flat` 是「同一份材質 ＋ 一個 world position offset」** ——
**它改的是頂點，像素圖原樣保留** ⇒ **那幾行 ambient 在它裡面。**
⇒ **而 `_Fg` 也只是多一個 custom depth／stencil 的 pass。**

**② 而真正的原因是算式的門檻，而她那一臂剛好在門檻之外**
```
:74-76   r1 = _LightColor0 × 0.6 + 0.4 ；  r1 = max(r1, ambient.rgb)
⇒ ambient 要贏，需要   **_LightColor0 × 0.6 + 0.4  <  ambient**
⇒ 即                   **_LightColor0  <  (ambient − 0.4) / 0.6**

她的臂：光 **0.3** ⇒ 0.3×0.6+0.4 = **0.58**，而 ambient 0.502 ⇒ **max(0.58, 0.502) = 0.58**
⇒ **仍然是光那一項贏** ⇒ **0 px 正是這個算式預測的結果** ⇒ **那一臂沒有否證任何東西，它只是功率不夠。**
```
⇒ **要讓 ambient 0.502 贏，光要壓到 `(0.502−0.4)/0.6 = **0.17** 以下**（例如 0.1 ⇒ 0.46 < 0.502 ⇒ 會動）。
⇒ **而對讀卡器真正用的 ambient 0.019**：`(0.019−0.4)/0.6 = **−0.635**`
⇒ **要求光是負的** ⇒ **不可能** ⇒ **⇒ 那一項在讀卡器裡，在**任何**光照值下都到不了輸出。**
⇒ **那個常數 0.4 是一條地板**：**ambient 低於 0.4 時，它永遠贏不了那個 `max`。**

**③ 所以結論要改寫（而「我們漏了原作有的一項」要收回）**
```
不是「`M_ForgeEye_Fg_Flat` 不讀它」 —— **它讀，而那幾行在它的像素圖裡**
而是「**我們送進去的值（0.019）低於那個 `max` 的地板（0.4），所以它恆輸**」
⇒ **而原作在主遊戲裡送的也是 0.019**（`ChaShader.cs:219` 逐字）⇒ **原作那一側也恆輸**
⇒ **⇒ 這一格沒有缺陷：兩邊都讓那一項被 `max` 吃掉，而那是原作算式本來的行為。**
```
⇒ **而那同時解釋了為什麼 Studio 的 0.502 是另一回事**：**0.502 > 0.4** ⇒
**在 Studio 模式下那一項**真的會參與****（光低於 0.17 時）⇒ **所以「參考用哪個模式」在這一格不是口味問題，
是「那一項到底有沒有在跑」的問題。**
## 具名非缺陷：**頭髮高光偏紅（街區／人群）是忠實的，不要把它修成偏藍**

**搜字：頭髮 高光 偏紅 ／ `_ambientshadowG` 色相 ／ 128 灰 ／ 忠實 非缺陷**（2026-12-13）

| | |
|---|---|
| **現象** | 街區／人群的頭髮異向高光**偏紅**，而讀卡器**偏藍**。同一張卡、同一支 shader，兩條路不同。 |
| **為什麼不是缺陷** | `ForgeHairProgram.inl:38-62` 取 `_ambientshadowG` 的**色相**染高光。人群走 struct 預設 ＝ **128/255 灰** ⇒ 彩度 0 ⇒ 色相無定義 ⇒ `+1e-10` 讓它變 0 ＝ **紅**。**而原作的 Studio 餵進去的就是那個 128 灰**（下面有逐字證據）⇒ **原作 Studio 的頭髮高光也偏紅** ⇒ 我們的人群**對上原作的 Studio**，讀卡器**對上原作的主遊戲**。 |
| **什麼時候重新評估** | 若有人決定街區該對上**主遊戲**而不是 Studio ⇒ 那時整個 ambient 來源要換，而這一項跟著換。 |
| **最重要的一句** | **不要把它「修」成偏藍。** 那會讓人群偏離原作的 Studio，而症狀是「頭髮高光的顏色不對」——**而那時沒有人會想到去查 git log。** |

**而那一步不是推論，反編譯裡逐字寫著**（`kks_decomp/Assembly-CSharp/Studio/SystemButtonCtrl.cs:1168-1170`）：
```csharp
Color ambientShadow = Singleton<Studio>.Instance.sceneInfo.ambientShadow;   // SceneInfo.cs:166 = ConvertColor(128,128,128)
ambientShadow.a = 1f - Singleton<Studio>.Instance.sceneInfo.ambientShadowG;
Shader.SetGlobalColor(ChaShader._ambientshadowG, ambientShadow);
```
⇒ **Studio 把 `_ambientshadowG` 的 rgb 設成那個 128 灰，alpha 設成 `1 − ambientShadowG`。**
⇒ 而主遊戲那一邊是 `ChaShader.cs:219-223` 的 `(0.019, 0.027, 0.039)`，**alpha 直接是 `depth`**。
⇒ **⇒ 兩個模式的 alpha 慣例是相反的（`1−x` 對 `x`）** ——
**而我們 `:430` 的 `Scene.StudioShadowGlobals ? X->X : 1-X->X` 正是這兩個慣例，寫對了。**

### 而虹膜那一半：**那一路確實活到輸出**，所以她那一臂的 0 px 是證據 —— 但要先補最強的那一臂

**我把 `:10-16` 那個 screen 項追到 `o0` 了**（之前只說「兩次使用」，沒有追）：
```
:11  r0.xyz = 1 − (1−a)(1−ambient.rgb)            ← screen 混合
:16  r0.xyz = (a×0.5+0.5 > 0.5) ? 上面那個 : (a+1)×ambient.rgb
:18-19  × cb0[11]（虹膜色）、×2
:24  **saturate(依 cb0[11] > 0.5 在 r1 與 r0 之間選)** ← overlay 混合
:61-62  r0.xyz = mad(−r1, r0, r1)
:73  r0.xyz = mad(**r0.www**, r0.xyz, r2.xyz)      ← 乘一個權重再加另一項
:76  **o0.xyz = saturate(r0.xyz × r1.xyz)**
```
⇒ **所以它不是惰性的** ⇒ **我先前說「兩次使用都被壓平」只有 rgb 那一次成立（`:75` 的 `max`）；
alpha 那一次我沒追，而它到得了輸出** ⇒ **這一句要更正。**

**但協調者「既不讀 rgb 也不讀 alpha」仍然下得太早，而兩半的理由不同**：
```
**rgb 那一半：她那一臂功率不夠**（光 0.3 ⇒ `max(0.58, 0.502)` ＝ 0.58 ⇒ **0 px 是算式預測的**）
**alpha 那一半：到得了輸出，而幅度未知** ——
   `:24` 的 overlay 與 `:73` 的 `r0.www` 權重都會把它縮小，而那兩個值我沒有量
   她用的 a = 0.7821 ⇒ 鏈首是 1 − 0.2179×0.498 = **0.8915**（對 1.0）⇒ 約 11%，而經過兩次縮放後可能沉到噪聲底
```
⇒ **要下那個結論，請先跑最強的那一臂：`a = 0`**
```
a=0 ⇒ r0.w = 0.5 ⇒ 分支 (0.5 < 0.5) **為假** ⇒ 走另一支 `(a+1)×ambient` ＝ 1.0×0.502 = **0.502**
而我們今天的 a=1 ⇒ 鏈首是 **1.0**
⇒ **差一倍（0.502 對 1.0），而且它同時**跨過那個分支**** ⇒ **這是那一路能給的最大對比**
⇒ **a=0 仍然 0 px ⇒ 那時「我們的虹膜不消費它」才站得住。**
```
### 虹膜 ambient 那一格：**結案，無缺陷** —— 而那個收束有一句要改（2026-12-13）

**結論（照協調者的收束，而把他多補的那一刀算進去）**：
```
機制：`r1 = _LightColor0 × 0.6 + **0.4**` ⇒ `max(r1, ambient.rgb)`
  ⇒ ambient 要參與需要 `_LightColor0 < (ambient − 0.4) / 0.6`
我們這一側（讀卡器）：ambient = 0.019 ⇒ 門檻 **−0.635** ⇒ **要求光是負的 ⇒ 永遠不參與**
原作主遊戲那一側：  ambient 也是 0.019（`ChaShader.cs:219`）⇒ **同樣恆輸**
而原作 Studio 參考那一側（協調者轉述 B 線的讀數）：`_LightColor0` = 1,1,1,1
  ⇒ `1.0×0.6+0.4 = **1.0** > 0.502` ⇒ **連 Studio 參考裡那一項也輸**
```
⇒ **⇒ 無缺陷。而「我們漏了原作有的一項」整條撤回。**
⇒ **而那也消掉我自己先前的一個擔心**：我說「參考用哪個模式在這一格不是口味問題」——
**在光 ＝ 1.0 下，Studio 的 0.502 也贏不了，所以那一格連模式都不影響。**

**但「兩側在我們所有的截圖裡都惰性」這一句要改，它對頭髮不成立**：
```
那條 0.4 地板只管**那個 `max`** ⇒ 它殺掉的是 `ForgeEye`／`ForgeSkin`／`ForgeEyeWhite` 的 **rgb 那一路**
而 **`ForgeHair` 另外有一路不經過那個 `max`**（`:38-62` 的 RGB→HSV 取色相染高光）
⇒ **而那一路被實測到了：4,925／4,917 px、−4.4 luma、可逆**
```
⇒ **所以正確的收束是**：**「那一項在**走那個 `max` 的那幾支**上，兩側都不參與；
而在 `ForgeHair` 上它參與，因為頭髮另外有一條不經過 `max` 的路。」**
⇒ **而那正是「一條推導的適用範圍就是實際量過的那個範圍」的同一件事** ——
**一個地板只管它自己那個 `max`，而不是那個 uniform 的全部用途。**

**而兩個後綴的語義（寫進文檔，因為它只存在於寫它的人腦裡）**：
```
`_Fg`   ＝ **foreground**。`PrepareForegroundMaterial.cpp:8`：第二次只畫進 custom depth／stencil，
         **stencil ＝ 她自己的 id** ⇒ 前髮讓她的眼睛透出來，而別人的前髮不會。
`_Flat` ＝ **`ok.FaceFlatten`**。`PrepareFlatFaceMaterial.cpp:6`：**同一份材質 ＋ 一個 world position offset**，
         每個共用 parent（以及它的 `_Outline` 與 `_Fg`）都有一份。**像素圖原樣保留。**
```
## 那兩條帶的機制找到了：**乾淨正是「完全沒有逐像素比較」給出來的**（2026-12-13）

協調者預先寫的判讀是「那三樣（ZTest func／depth clip／ZWrite）**沒有一樣**能給乾淨」。
**那個判讀的方向要反過來**：**乾淨不是某個比較給的，是「沒有比較」給的。**

**① 我們這一側的提交狀態（實讀）**
```
OKRuntimeSharedMaterialTranslucent 的名單裡有：**ForgeEye、ForgeEyeWhite、ForgeEyeWhiteLod**（以及 KKUTSEye…）
`:878`  ForgeEyeWhiteLod ⇒ **BLEND_AlphaComposite**（特例）；ForgeEye／ForgeEyeWhite ⇒ **BLEND_Translucent**
⇒ **三支都在 UE 的半透明域** ⇒ **而半透明 pass 不寫主深度**
   （`TranslucentRendering.cpp:990` `TStaticDepthStencilState<**false**, CF_Always…>`、`:1659` `<**false**, …>`）
⇒ **⇒ 我們的眼白與虹膜之間，**沒有任何逐像素的深度競爭可以發生****
而唯一的裁判是 per-draw 的排序：`KKPreviewActor.cpp:6275` **`Part.EyeSort = bIris ? 2 : 1`**
   ⇒ `:6344` 記成 `priority = 100 + EyeSort` ⇒ **眼白 101、虹膜 102** ⇒ **虹膜整片畫在眼白之上**
```
⇒ **⇒ 而一個 per-draw 的決定**按定義是整片一致的**** ⇒ **所以它給的一定是乾淨的邊界，不可能是斑駁。**
⇒ **⇒ 那兩條帶就是「虹膜在眼白應該蓋住的那兩圈上，整片贏」。**

**② 而原作那一側為什麼也乾淨（而且是相反的贏家）**
```
原作眼白的 FORWARD：**`zWrite = 0.0[_AlphaOptionZWrite]`，而那個屬性的預設是 **1.0****（`9cff55f03` 實讀）
⇒ **原作的眼白寫深度**；而虹膜的 queue 2902 > 眼白 2901 ⇒ **虹膜畫在後面，要對那份深度做 ZTest**
⇒ 在那兩圈上眼白在前 ⇒ **虹膜被深度測試擋掉** ⇒ 而眼白是一層平滑的殼 ⇒ **那個測試結果在整圈上一致**
⇒ **⇒ 原作也是乾淨的，而贏家是眼白。**
```
⇒ **所以兩側都乾淨，而贏家相反** ——
**原作用「眼白寫深度 ＋ 虹膜測試」決定，我們用「排序優先級」決定，而我們的排序把虹膜放在上面。**

**③ 而 A 線那個「交錯」不與這個衝突**
```
它量的是 rest z 的**範圍**（眼白 [0.0743,0.0905]／虹膜 [0.0710,0.0911]）與**取樣點**（眼白更近 79／179）
⇒ **而那不是「同一個螢幕像素上誰在前」** ——
   兩個範圍互相跨越，仍然可以在那兩圈的每一個像素上眼白都在前
⇒ **而更重要的是：在我們的渲染裡那個深度關係**根本沒有被查詢過**（兩邊都不寫深度）**
⇒ **⇒ 所以「交錯 ⇒ 只能斑駁」這個推論的前提（有一個逐像素的深度比較）在我們這裡不成立。**
```

**④ 修法的槓桿（而它與決策包那一項是鄰居）**
```
要讓眼白蓋住虹膜，需要**一個逐像素的裁判**，而選項是：
 (a) **讓眼白寫深度**（改 blend ⇒ 要重烘那個 parent，而它會改變眼白自己的半透明外觀 ⇒ 風險最大）
 (b) **給眼白一個 depth-only 的 pass**（`PrepareAlphaDepthMaterial.cpp` 已經有這個形狀：
     「Added beside the root's parents, as the _Fg ones: a root without it simply has no depth pass」）
     ⇒ **這一條是現成的機制，而它正是為這種事做的**
 (c) 只調排序（眼白 > 虹膜）⇒ **零成本，但會讓眼白整片蓋住虹膜（連瞳孔都蓋掉）** ⇒ **不可用**
```
⇒ **⇒ 建議 (b)，而它要重烘 ⇒ 進同一個使用者閘，與那兩項合成一次重烘。**
⇒ **而在那之前，(c) 可以當一個**反面臂****：**把 EyeSort 反過來，那兩條帶應該消失而瞳孔被蓋掉** ——
**若那樣做之後那兩條帶**還在**，那麼這整段機制是錯的。**
### 照新 brief 掃一次：**虹膜上唯一「隨位置變化的暗化項」就是 `_shadowcolor` 那一路**（2026-12-13）

A 線的新 brief 是「找一個**在虹膜表面上變化**的暗化項，不要再找全域常數」。
我把 `ForgeEye` 自己宣告的全部輸入列了一次，逐個對那個形狀：

```
貼圖（4 支，GForgeEyeForwardTextures 的順序就是 Texture0..3）：
  Texture0 = **_MainTex**     (:36)
  Texture1 = **_expression**  (:45)   ← 瞳孔表情（愛心／星星），走 TEXCOORD3
  Texture2 = **_overtex2**    (:50)
  Texture3 = **_overtex1**    (:53)
uniform：_Cutoff _LightColor0 _MainTex(_ST) _WorldSpaceCameraPos _WorldSpaceLightPos0
         _ambientshadowG _exppower _expression(_ST) _isHighLight _overcolor1 _overcolor2
         _overtex1(_ST) _overtex2(_ST) _rotation **_shadowcolor**
```

**逐個排除**：
| 候選 | 為什麼不是 | 依據 |
|---|---|---|
| `_expression` | **它是硬閘，不是柔性差異**：`KKRuntimeSharedMaterial.cpp:394-396` 在 `_OKEyeUVPrepared != 1` 時**拒絕**那個部件 ⇒ **若它壞了那個部件根本不會走 ForgeEye**，不會只是偏亮 | 實讀 `:394-396` |
| `_overtex1`／`_overtex2` | 兩支的**預設貼圖是 "black"**，而 `:55` 取 `max(r3,r4)`、`:58` 往它 lerp ⇒ **黑 ⇒ 權重 0 ⇒ 什麼都不改** ⇒ 缺了它**不會讓我們偏亮** | bindings 的 `TEXT("black")`、`:50-58` |
| `_exppower`／`_isHighLight`／`_rotation` | **純量** ⇒ 不隨位置變化（而那正是 brief 排除的那一類） | bindings |
| `_ambientshadowG` | **已結案**：rgb 被 0.4 地板吃掉（兩側都是）；alpha 那一半在 B 線的 `a=0` 臂上 | `7ff58a2a1` |
| **`_shadowcolor`** | **唯一同時滿足三件的**：①**隨位置變化**（它乘在那個光照／陰影權重上，而那個權重由法線與光向的 dot 算出：`:62-73` 的 `r0.w`、`cb0[8].x`、`cb0[10].x`）②**在暗處咬得深**（它本來就是陰影那一側的顏色）③**每張卡不同**（`:472` 取卡片自己的 `P.Values`，而全樹只有 `KoikanoSkin` 被排除） | `:472`、`:62-73` |

⇒ **⇒ 所以新 brief 與我們三天前就標出的那個候選**收斂到同一個輸入**** ——
**而 A 線的 `s` 分層（c08 0.29–0.39、c12 0.17–0.30、c01 0.17–0.29）正是「每張卡不同的一個係數」該有的形狀，
而不是一個常數倍。**
⇒ **而那一格缺的仍然是同一件事**：**c08／c12／c01 的 `_shadowcolor` 卡值** ——
**而那在這棵樹開不了（KK 卡／KKS 遊戲根），所以它是 A 線的 `material_editor.rs` 那一側。**
⇒ **而我能補的一句**：**若三張卡的 `_shadowcolor` 依 c08 < c12 ≈ c01 排序，那條 `s` 曲線就被解釋了；
若三張一樣，那麼 `_shadowcolor` 也排除，而那時這一格**沒有候選了****。
### c08 那個 18 的左右不對稱：**材質路上完全對稱，而不對稱只能在「備好的 UV 串流」裡**（2026-12-13）

**① 材質路上沒有任何一步按左／右分**
```
整個眼部路徑只認名字：`KKPreviewActor.cpp:6268` `Lower.Contains("hitomi")`
                      `:6274` **`const bool bIris = Lower.Contains("02")`** ⇒ **只分虹膜／眼白，沒有 L／R**
材質名：兩眼共用 `cf_m_hitomi_00`（`appearance/eye_overlay.rs:105` 寫著那是 MaterialEditor 的 canonical name）
`_Fg`／`_Flat`：**per-parent**（每個 parent 一份），不是 per-eye
`ForegroundStencil`：**per-character**（`KKPreviewRuntimeMaterials.inl:57` `Next%254+1`，她自己的 id）
⇒ **⇒ 兩眼走同一個 recipe、同一個 parent、同一組參數來源** ⇒ **材質路上**對稱是構造上的****
```

**② 而那個「本來可以不對稱」的參數，是**故意**關掉的 —— 而它正好說出該去哪裡找**
```
`KKRuntimeSharedMaterial.cpp:392-393` 註解逐字：
  **「Eye streams own native neutral-gaze affine transforms; do not apply their rotation/overlay ST
    twice in the source pixel program.」**
`:399`  **Values.Add("_rotation", (0,0,0,0))**；`_overtex1_ST`／`_overtex2_ST` ⇒ (1,1,0,0)
```
⇒ **`_rotation` 是那支 shader 裡唯一帶方向的參數**（`:25-27` 把 `cb0[12].x × 2π` 做 sin／cos），
**而我們把它寫成 0，因為那個 per-eye 的仿射變換**已經烘進眼睛的 UV 串流****。
⇒ **⇒ 所以 per-eye 的資訊在我們這裡**全部在那些備好的 UV 裡****
（`KKRuntimeMesh.cpp:81` 的 `ok_part_eye_expression_uvs`、`V.eye_sample_uvs`／`uv2`／`uv3`，
而 `:396` 在 `_OKEyeUVPrepared != 1` 時**拒絕**那個部件）
⇒ **⇒ 一個左右差 18，而材質對稱 ⇒ 那個差只能在那三條 UV 串流（或它們背後的 per-eye 骨骼仿射）裡。**

**③ 判讀（照協調者的兩支）**
```
他的判讀：「找到任何一處左右不同 ⇒ 候選；完全對稱 ⇒ 那 18 來自資料，而那是 A 線那一側」
⇒ **走第二支：完全對稱** ⇒ **而我把那一側收窄成一個具名目標**，不是「資料」：
   **`ok_part_eye_expression_uvs` 與 `eye_sample_uvs`／`uv2`／`uv3` 這三條串流的左右眼內容**
⇒ **而那是 Rust 的 session／mesh 那一側（A 線），而它可以只讀不量：dump 兩眼的 UV 範圍與中心即可**
```
⇒ **而一個限定要寫**：**`_rotation` 寫 0 這件事本身也可能是一個缺口** ——
**若原作的 `_rotation` 非零而我們的 UV 串流沒有把它完整烘進去，那麼兩眼都會錯**。
**但那預測的是「兩側都偏，而左右**對稱**地偏」，而不是 c08 那個 18** ⇒
**⇒ 所以它不是這個數的成因，而它是一個獨立的、尚未驗證的候選**（要驗就 dump 卡片的 `_rotation` 原值，
看它是不是 0；非 0 就要確認那個旋轉在 UV 裡）。
## 使用者決策包（**取代上面那個兩件的版本**）：共用材質 parent 的粒度 —— 三件要重烘的事，以及要不要一次解決整類

**狀態：等使用者，不是等我們。一次重烘，成本只算一次。**（2026-12-13 擴成三件）

| # | 要改什麼 | 影響面 | 不做的後果 | 閘 |
|---|---|---|---|---|
| ① | **眼白的輸出 alpha 跟著來源 `_Alpha`**：加 `__OK_EyeWhiteAlpha` ＋ 重烘 `ForgeEyeWhiteLod` 的 parent | 眼白走 `ForgeEyeWhiteLod` 的每一張卡 | 我們在那裡畫一片原作不畫的白（c07 實測 **36,635 px**、約 234–239） | 可做 |
| ② | **`KKUTSAlpha` 應為單面**：翻 `OKRuntimeSharedMaterialTwoSided` 的宣告 ＋ 重烘那個 parent | 材質走 `KKUTSAlpha`／`_Tess` 的卡（KKUTS 被 23 個 zipmod 用到） | 畫原作剔掉的背面（偶發：只在看得到背面的角度與開口處） | 可做 |
| ③ | **眼白的 depth-only pass**：照 `PrepareAlphaDepthMaterial.cpp` 既有的形狀，在那個 parent 旁邊加一支 ＋ 重烘 | 眼白與虹膜重疊的那兩圈（c07／c08／c12／c01 都量到） | 虹膜整片畫在眼白之上 ⇒ **那兩條帶** | **待 (c) 反面臂通過** |

**而第②件仍然有兩個選項（粒度之爭，上一版寫過，不變）**：
**A（窄）** 只翻那一個 recipe ⇒ 下一支「材質的 cull 與 recipe 宣告不同」的 shader 仍然會錯；
**B（通用）** 每個 recipe 烘兩個 parent（單面／雙面），執行時按 `_OKShaderCull` 選 ⇒ 修整個類別，
**而 parent 資產數量加倍**。**兩人都傾向 B，而那是使用者的錢，所以不替他選。**

**而③的那個閘要說清楚它驗什麼、不驗什麼**（這一點是我加的）：
```
(c) 反面臂 ＝ **把 `EyeSort` 反過來**（眼白 > 虹膜）⇒ 預期「那兩條帶消失，而瞳孔被蓋掉」
⇒ **它驗的是**我們這一側**的機制**：「排序是唯一的裁判，而虹膜現在贏」
⇒ **它**不驗**我對原作那一側的推斷**：「原作那兩圈上眼白一致在前」——
   **那一句我是從「原作乾淨」反推的，沒有量**（要量就是「同一個螢幕像素上成對比 z」那個做法）
⇒ **⇒ 所以 (c) 通過只表示 ③ 這個修法會改變那兩條帶，不表示它會改成**原作那個樣子****
   ⇒ **落 ③ 之後仍然要對一次原作的截圖。**
```
### `r0.w` 吃哪幾個量 —— 而追它的時候找到一個**我自己那張清單漏掉的輸入**（2026-12-13）

**① `r0.w` 的組成（逐行，`ForgeEyeProgram.inl:63-72`）**
```
:63-65  r1.xyz = **normalize(v4.xyz)**            ← v4 ＝ 法線那個插值器（`dot`＋`rsqrt`＋乘）
:66-68  r3.yzw = **normalize(cb2[0].xyz)**        ← cb2[0] ＝ **`_WorldSpaceLightPos0`**
                                                   （`ForgeEyeBindings.inl:17` buffer **2**、offset 0、dim 4）
:69     r0.w = **dot(那兩個)**                     ← **N·L**
:70     r0.w = **max(N·L, 0)**                    ← **純 clamp：沒有 half-lambert、沒有 ramp 查表**
:71     r0.w = mad(**cb0[8].x**, r3.x, r0.w)      ← ＋ **`_exppower`** × 表情／overtex 的那個 max（r3.x）
:72     r0.w = **saturate**(mad(r2.w, **cb0[10].x**, r0.w))  ← ＋ r2.w × **`_isHighLight`**，再 saturate
:73     r0.xyz = mad(r0.www, r0.xyz, r2.xyz)      ← 用它在「陰影色」與「受光色」之間插值
```
⇒ **⇒ 一句話：`r0.w` ＝ `saturate( max(N·L, 0) ＋ _exppower×表情 ＋ _isHighLight×表情α )`，
而 N 與 L **都在 shader 裡 normalize 過**。**
⇒ **⇒ 給 A 線的限定**：**法線的**長度**不影響它，只有**方向**影響** ——
**所以「我們送的法線沒有正規化」這一類可以直接排除，要比的是方向。**
⇒ **而「純 clamped N·L、沒有 half-lambert」有一個推論**：
**一個法線方向差，影響最大的地方是 **N·L 接近 0 的那一圈**（明暗交界）**，
而在那附近它是**線性**的 ⇒ **一個小的法線偏轉會在一條帶上給一個成比例的差** ——
**而那與 A 線量到的 `s` 分層形狀相容。**

**② 而追 L 的時候找到一個我那張清單漏掉的輸入**
```
`KKRuntimeSharedMaterial.cpp:424`  `_WorldSpaceLightPos0` ⇐ **Scene.LightDirectionUnity**
而全樹搜 `LightDirectionUnity`：**只有兩處** —— 那一行，與 struct 的宣告
`KKRuntimeSharedMaterial.h:8`  **LightDirectionUnity = FVector3f(0, .6427876f, .7660446f)**
⇒ **沒有任何一行設它** ⇒ **它是 `default-<值>`，不是 policy**（照今晚那條措辭）
⇒ 而那個值 ＝ **(0, sin40°, cos40°)** ⇒ **一個固定在 40° 的方向，而且水平分量是 0**
```
⇒ **⇒ 它三個條件全中**：
**①隨位置變化**（N·L 逐像素）**②在暗處咬得深**（誤差在明暗交界最大）
**③隨卡而變**（同一個 L 配不同的法線，誤差大小各卡不同 ⇒ **正是「分層而非常數倍」**）
⇒ **而我那張清單漏掉它，原因要寫下來**：
**我那一輪是按「那個 uniform 是不是純量／是不是硬閘／方向對不對」篩的，
而我**沒有查每一個宣告輸入的值是從哪裡來的**** ——
**而 `_WorldSpaceLightPos0` 是一個宣告輸入，它的**值**卻來自一個沒有人設的 struct 預設。**
⇒ **⇒ 所以那不是「宣告輸入以外」，是**第四類：一個宣告輸入，而它的值是一個從未被設過的預設****。

**③ 下一步（兩邊各一半，而我這一半更便宜）**
```
**我這一半（已答）**：我們的 L ＝ **(0, 0.6427876, 0.7660446)**，來自 struct 預設，沒有人設它
**另一半（B 線，而她已經用同樣做法讀過 `_LightColor0`）**：
   **原作那一側 runtime 的 `_WorldSpaceLightPos0` 是多少？**
   ⇒ **兩邊的方向差幾度，就是 N·L 誤差的上界** ⇒ 而那個數直接決定這個候選活不活
```
⇒ **而一個限定**：**若原作那一側也是同一個方向，這個候選就死**，
而那時剩下的是 A 線那一半（**我們送出的法線方向 vs 原作網格自己的法線**）。
### `_rotation` 升級成具名候選 —— 而我可以把它推到「**已驗的缺口**」，只剩一個數要查（2026-12-13）

**協調者要我把它從「未驗候選」升級成那一格（`s` 分層）的具名候選。而我多走了一步：
那個「我們有沒有把它烘進 UV」的問題，碼裡答得出來。**

```
①**UE 這一側**：`KKRuntimeSharedMaterial.cpp:399` **`Values.Add("_rotation", (0,0,0,0))`**
   而 `Values` 是**輸出**那張表 ⇒ **不論卡片送什麼進 `P.Values`，交出去的 uniform 就是 0**
②**抽取這一側**：全搜 `Tools/ok-extract/src` ⇒ **`"_rotation"` 這個屬性名**一次都沒有出現**
   （只有 `weighted_additive_rotation`／dbone 的 `init_rotation` 之類，與眼睛無關）
   ⇒ **⇒ 抽取側從來沒有讀過卡片的 `_rotation`，所以它**不可能**被烘進那些 UV 串流**
③而 `:392-393` 那行註解說的是 **「native neutral-gaze affine transforms」**
   ⇒ **那是眼睛自己的注視／鏡像仿射**（A 線量到的 L／R ST offset 與 `baked_R = 1 − baked_L` 正是它）
   ⇒ **而那不是卡片的 `_rotation` 純量** ⇒ **註解覆蓋的是前者，不是後者**
```
⇒ **⇒ 所以結論可以寫得比「候選」強**：
**若一張卡把 `cf_m_hitomi_00` 的 `_rotation` 設成非零，我們的畫面**整個忽略它**** ——
**UE 端覆寫成 0，而抽取端從未讀過它。**
⇒ **⇒ 協調者派給 A 線的第②步（「我們的 UV 有沒有把那個旋轉烘進去」）**不必做了**，答案是「沒有」。**
⇒ **只剩第①步**：**c08／c12／c01 的 `_rotation` 原值** ——
**全是 0 ⇒ 這個候選對這三張卡死（而那個缺口仍然存在，只是這三張沒踩到）；
任一非 0 ⇒ 它就是那一格的成因之一。**

**而否證形式（照協調者要的，寫進帳）**
```
`_rotation` 這個候選預測：**兩眼都錯，而左右**對稱**地錯**
  （因為它是一個 per-material 的純量，而兩眼共用 `cf_m_hitomi_00`）
⇒ **若 `_rotation` 非零而畫面左右**不對稱**，那它不是這個候選** ——
  而 c12（左右差 1.7）與 c01（0.8）對稱，**c08 的 18 不對稱**
⇒ **⇒ 所以即使 `_rotation` 非零，它也解釋不了 c08 那個 18** ——
  **它只能解釋三張卡共同的那個偏亮（`s` 分層），而 c08 的左右差要另一個成因。**
```

**而一件我自己的範圍要收緊（協調者的「否定的範圍是它覆蓋的那條路」）**
我先前寫「per-eye 的資訊在我們這裡**全部**在那些備好的 UV 裡」。
⇒ **而 A 線的恆等式只覆蓋 `eye_sample_uvs` 那一條**（ST ＋ UV ⇒ `baked_R = 1 − baked_L` 精確）
⇒ **而 `ok_part_eye_expression_uvs`（TEXCOORD3，`:45` 取樣 `_expression`）與 `uv2`／`uv3` 是**不同的串流****
⇒ **所以那句話要改成**：**「per-eye 的資訊在那**三條**串流裡，而其中一條已被恆等式排除。」**
### 那幾行**在**烘出來的資產裡 —— 而它不生效的原因是**代數抵消**（2026-12-13）

**① 先答「在不在」：在，52 份資產每一份都在**
```
搜 `Content/IndependentResources/RuntimeMaterials/*/M_ForgeEye.uasset`（52 份）：
  `cb0[13].wxyz`（**`:10` 那一行**）            ⇒ **每一份 1 次**
  `cb0[13]`（整支程式用到它的次數）             ⇒ **每一份 9 次**
  `max(r1.xyz,cb0[13].xyz)`（**`:75` 那一行**）  ⇒ **每一份 1 次**
  `_ambientshadowG`                            ⇒ 每一份 1 次（UE 的 name table 去重，1 次是正常的）
```
⇒ **⇒ 「烘焙掉了」這一支徹底死了** ——
**那支程式的全文、連同 `:10-16` 與 `:75`，都在資產裡。**

**② 而它不生效的原因，從那三行算得出來**
```
:61  r2.xyz = r0 · r1                        （r0 ＝ 那個 ambient screen 項，r1 ＝ 它的補）
:62  r0.xyz = mad(-r1, r0, r1) = r1·(1 − r0)
:73  r0.xyz = mad(r0.www, r0.xyz, r2.xyz)
     = r0.w · r1·(1−r0) + r0·r1
     = r1 · ( **r0.w + r0·(1 − r0.w)** )
```
⇒ **而 `r0.w = 1` 時，那個括號 ＝ 1 —— 與 `r0` 無關** ⇒ **ambient 那一項**精確地抵消掉****。
⇒ 而 `r0.w = saturate( max(N·L,0) ＋ _exppower×表情 ＋ _isHighLight×表情α )`，
**而我們的光是 `(0, 0.6428, 0.766)`、虹膜朝前** ⇒ **N·L 大 ⇒ 再加上那兩個加法項 ⇒ `r0.w` 在整片虹膜上飽和到 1**
⇒ **⇒ 所以 B 線把 alpha 從 1 改成 0（那個暫存器變化 50 倍）而畫面 0 px，是這個算式預測的結果。**

**③ 所以「我們的虹膜不消費那個參數」要改寫**
```
**它消費了**（接線在、HLSL 在、值讀回來是對的）
**而它的貢獻在 `r0.w` 飽和時被代數抵消** ⇒ **那一項只在**陰影側**（N·L 小）才看得見**
⇒ **而原作用同一個光向、同一支程式** ⇒ **原作那一側也抵消** ⇒ **兩側再一次同時惰性**
⇒ **⇒ 而這是今晚**第三個**互相獨立的「兩側都惰性」理由**：
   ①rgb：`max` 的 0.4 地板（兩側的 ambient 都低於它）
   ②rgb：白光讓 `max(1.0, ambient)` 恆為 1
   ③**alpha：`r0.w` 飽和時那一項代數抵消**
```
⇒ **而那三個不是重複的** ——
**它們在不同的輸入條件下各自生效，而要讓那一項真的影響畫面，三個都要同時不成立。**

**④ 而一個可否證的預測（寫在量測之前）**
```
若這個解釋對，那麼 **在 `r0.w < 1` 的地方** ambient alpha 就該有效
⇒ **做法：把 `_isHighLight` 與 `_exppower` 設成 0，並把光向轉到虹膜的側面／背面**（讓 N·L → 0）
⇒ **那時 a=0 與 a=1 應該差很多**（括號從 1 變成 r0，而 r0 在 a=0 時 ＝ ambient.rgb ≈ 0.019）
⇒ **若那樣還是 0 px ⇒ 這個解釋也錯，而那時要懷疑那個 Custom 節點的輸入接到了別的東西**
```
### `OK_EYE_SORT_REVERSE` 落了，**而它響過一次，帶對照**（2026-12-13）

**改的只有那一個寫入點**（`KKPreviewActor.cpp:6275`）：
```cpp
static const bool bEyeSortReverse = !FPlatformMisc::GetEnvironmentVariable(TEXT("OK_EYE_SORT_REVERSE")).IsEmpty();
Part.EyeSort = (bIris != bEyeSortReverse) ? 2 : 1;
```
⇒ 兩個消費點（`:7121`／`:7664` 的 `TranslucencySortPriority = 100 + EyeSort`）與那行
`OK face layer part=… priority=…`（`:6344`）**都自動跟著它**，不必動。
⇒ 形狀照 `OK_NO_FLAT_FACE_PARENT`：**env 而不是 cvar**（優先級在部件建好時就設了，console 來不及）、
`static` 只讀一次。**而註解寫明它不是修法**（反過來會蓋掉瞳孔），修法是眼白 parent 旁邊那支 depth-only pass。

**讓它響一次（AGENTS.md 那條），而且帶對照**
```
卡：D:/KoikatuSunshinezz/UserData/chara/female/Alice_keiyuu.png（虹膜 cf_Ohitomi_L02／_R02，眼白 cf_Ohitomi_L／_R）
**帶 `OK_EYE_SORT_REVERSE=1`**（log 20261212-123908-7c7e9626）：
   cf_Ohitomi_L  **priority=102**   cf_Ohitomi_L02 **priority=101**
   cf_Ohitomi_R  **priority=102**   cf_Ohitomi_R02 **priority=101**
**完全不帶那個 key**（log 20261212-124016-07f1392e，照「非空即生效 ⇒ 對照臂要不帶，不是設 "0"」）：
   cf_Ohitomi_L  **priority=101**   cf_Ohitomi_L02 **priority=102**
   cf_Ohitomi_R  **priority=101**   cf_Ohitomi_R02 **priority=102**
```
⇒ **⇒ 開關有牙：兩眼的眼白與虹膜確實互換了優先級，而不帶 key 時是原本的 101／102。**

**而畫面證據**不是**我這一趟給的，明寫**
我那兩張截圖（`Saved/CharacterMCP/images/…18f067d24aaa5a33_0.png` 與 `…18f067daacb4865f_0.png`）
**不能用來比**：`view=face` 沒有被採納（出來的是全身），而兩張的自動取景高度不同（929 對 881、y 71 對 119）
⇒ **逐像素比是無效的** ⇒ **那一半要 B 線的定機位裝置（d0–d10 剖面）。**
⇒ **所以這一筆交付的是「開關 ＋ 它確實生效的證據」，不是那個反面臂的讀數。**

**驗證（共用碼，兩個目標都建過）**
```
`may-build` 單獨跑 ⇒ **go（結束碼 0）**；`claim e-painpoints` ⇒ **slot2**
`Build.bat OpenKoikatsu Win64 Development -MaxParallelActions=8`      ⇒ **結束碼 0**
`Build.bat OpenKoikatsuEditor Win64 Development -MaxParallelActions=8` ⇒ **結束碼 0**
用完立刻停掉讀卡器（pid 57228／70308，lane epp-eyesort）並 **release**
```
### 那 11 列：**順序是對的，所以它不是排序缺口**（2026-12-13）

**我們這一側臉部層的完整階梯**（從我昨晚那兩趟的 log 直接讀出來，不必再跑）：
```
101  cf_Ohitomi_L / _R        **眼白**
102  cf_Ohitomi_L02 / _R02    **虹膜**
103  cf_O_eyeline_low         下眼線      （`:6336` 註解：放在上眼線**之前**，讓上眼線蓋住它）
104  cf_O_eyeline_kage        眼線陰影    （原作 renderQueue 2902）
105  cf_O_eyeline             **上眼線**  （原作 2903）
106  cf_O_mayuge              眉毛
107  cf_O_noseline            鼻線
```
⇒ **⇒ 在虹膜上緣那幾列上，**上眼線（105）與它的陰影（104）都畫在虹膜（102）之後****
⇒ **所以順序是對的** ⇒ **協調者那三支判讀裡「有一個部件該蓋住而沒蓋，而它的 priority 把它畫在虹膜下面」
那一支**不成立****。

**而正確的那一支是他沒列的第四支**
```
這幾支**全部**在 UE 的半透明域、**全部**不寫主深度
⇒ **「畫在後面」≠「蓋住」** —— 一個畫在上面而該處 alpha ＝ 0 的半透明部件，**什麼都不蓋**
⇒ **⇒ 所以那 11 列的問題不是順序，是**上眼線在那幾列上有沒有不透明的像素****
```
⇒ **三個候選，而兩個不是我的**：
```
①**我們的上眼線／kage 的**覆蓋範圍**比原作小**（貼圖的 alpha 或 UV）⇒ 貼圖那一側
②**我們的虹膜幾何伸得比原作高**（而 B 線量到它確實伸到 562 且可見）⇒ **A 線正在查的那一半**
③眼皮開合（表情／morph）讓上眼線整條往上 ⇒ 形變那一側
⇒ **而順序那一支排除掉了，那是我這一層唯一能錯的地方，而它沒錯。**
```

**一個零成本的判別臂（交給 B 線，她的裝置現成）**
```
**把上眼線（`cf_O_eyeline`）與它的 kage 藏掉，再看虹膜上緣那一列**
⇒ **上緣往上跑 ⇒ 上眼線本來有在蓋** ⇒ 差別是「蓋得不夠多」⇒ 候選①（覆蓋範圍）
⇒ **上緣不動（仍然 566）** ⇒ **上眼線在那幾列上根本沒有不透明像素** ⇒ **它從來沒蓋過**
   ⇒ 候選②或③，而那時這一格整個轉 A 線
```
⇒ **而那一臂與她已經做過的「藏眼白／藏虹膜」是同一個做法，所以成本是一趟。**
### 那個 Automatic 假設不成立 —— 而**一個機制同時解釋她那兩個臂**（2026-12-13）

**① 三件碼上的事實**
```
①**`_WorldSpaceLightPos0` 不是 Automatic**：`PrepareRuntimeSharedMaterial.cpp:238`
   `const bool Automatic = U.Name=="_Time" || U.Name=="_WorldSpaceCameraPos";` ⇒ **只有那兩個**
②**而 `:239` 正是 `__A` 的出處**（B 線抓到的那件事，它的源頭在這一行）：
   `U.Dim==4` ⇒ 建一個 **VectorParameter `<name>`**（餵 xyz）**＋ 一個 ScalarParameter `<name>__A`**，
   再 `AppendVector(V, A)` ⇒ **那個 vector 參數自己的 alpha 通道被丟掉**
   ⇒ 而 `_WorldSpaceLightPos0` 的 dim 是 **4**（`ForgeEyeBindings.inl:17`）⇒ **它走這條路**
   ⇒ **⇒ 所以它的 xyz 確實由那個 MID 參數餵** ⇒ **「設了不動」不是接線問題**
③**那個會覆寫光槽的程式碼只進 `_Lit` parent**（`:264-267` 的 `ok_litn`，而 `:202` 給它 `_Lit` 後綴）
   ⇒ 而 `M_ForgeEye.uasset` 裡 **`ok_litn` 出現 0 次**（三份都查了），
   磁碟上的 `_Lit` 只有 Skin／Koikano／AlphaMasked／AlphaTranslucent 那幾支，**沒有 ForgeEye**
   ⇒ **⇒ 虹膜從不走 `_Lit`** ⇒ **那個覆寫與這一格無關**
```
⇒ **⇒ 協調者的假設（Automatic）與我自己的假設（被覆寫）**兩個都不成立**。**

**② 而真正的原因，是同一個括號 —— 它同時解釋她的兩個臂**
```
`:61/:62/:73` 合起來： **r0.xyz = r1_old · ( r0.w + r0_old·(1 − r0.w) )**
                                        ↑ 著色項        ↑ ambient screen 項
⇒ **那個括號在**任一項為 1** 時就等於 1，而另一項完全不影響它**
```
| 她的臂 | 她動的是 | 另一項 | 括號 | 量到 |
|---|---|---|---|---|
| 轉光（`(1,0,0,0)`／`(0,0,−1,0)`） | `r0.w` | **`r0_old` ＝ 1**（ambient alpha 被政策寫成 1） | **恆 1** | **0／11 px** ✓ |
| `__A` 1→0 | `r0_old` → 0.019 | `r0.w` ≈ 1 | `r0.w + 0.019(1−r0.w)` ≈ **1** | **約 6%** ✓ |
⇒ **⇒ 一個機制，兩個讀數，沒有剩餘** ——
**而「約半亮」那個預測錯在量級，是因為預測時我只算了 `r0_old` 這一半，沒有把 `r0.w`≈1 一起代進去。**

**③ 所以唯一會成功的臂是**兩件一起動****
```
**同時**：`_ambientshadowG__A` ＝ 0（讓 r0_old ≈ 0.019）**並且**把光轉到 N·L ≈ 0（讓 r0.w ≈ 0）
⇒ 那時括號 ＝ 0 + 0.019 ≈ **0.019** ⇒ **對 1.0 是 50 倍** ⇒ **一定看得見**
⇒ **而任一件單獨做，括號都還是 ≈1 ⇒ 都是 0 px** —— **她那兩個臂各自驗證了這一點。**
```
⇒ **而這也是「功率」那條規矩的升級版**：
**不只是「移得夠不夠」，而是「這個算式需要**幾個**量同時移開」** ——
**而那個數在括號裡看得出來：`a + b(1−a)` 要變小，`a` 與 `b` **都**要小。**
### 那個排除**不必降級** —— 它的兩條腿都還在（2026-12-13）

協調者把「兩側的光方向相同」降級成「MID 參數上相同；而那個參數是否驅動實際的光**未知**」。
**而那個未知已經被 `6c0e3ca67` 答掉了，所以降級可以收回**：
```
①`_WorldSpaceLightPos0` **不是 Automatic**（`:238` 只有 `_Time`／`_WorldSpaceCameraPos`）
  ⇒ `:239` 替它建了 VectorParameter（dim 4 ⇒ 走 `AppendVector(V, <name>__A)`，**V 餵 xyz**）
  ⇒ `:242` 把它寫進 `cb2[0]` ⇒ **那個參數確實驅動 shader 讀的那個槽**
②而唯一會覆寫那個槽的碼（`ok_litn`）**只進 `_Lit` parent**，而 `M_ForgeEye` 裡 **0 次**，
  磁碟上也沒有 `M_ForgeEye_Lit` ⇒ **虹膜那條路上沒有覆寫**
③**而她設了不動的原因是那個括號，不是接線**（`r0_old`＝1 ⇒ `r0.w` 被蓋掉）
```
⇒ **⇒ 所以「我們這一側 shader 實際用的光方向 ＝ 那個 MID 參數的值」是成立的**
⇒ **⇒ 兩側相同這個讀數**不是只剩一條腿****，而「光不可能造成左右差」維持原來的強度。
⇒ **而那正是「讀回不等於被讀」那條規矩的反面用法**：
**它說「讀回有值」不蘊含「材質讀它」—— 而要把那一步補上，去讀**建那個參數的碼**就夠了，不必再量。**

### 那張臉部層的階梯（會被反覆用到，留在帳上）
```
101  cf_Ohitomi_L / _R        眼白
102  cf_Ohitomi_L02 / _R02    虹膜
103  cf_O_eyeline_low         下眼線
104  cf_O_eyeline_kage        眼線陰影（原作 renderQueue 2902）
105  cf_O_eyeline             上眼線（原作 2903）
106  cf_O_mayuge              眉毛
107  cf_O_noseline            鼻線
```
⇒ **而它是從兩趟現成的 log 讀出來的**（`OK face layer part=… priority=…`，那兩趟本來是為了
`OK_EYE_SORT_REVERSE` 跑的）⇒ **今晚第四次「一張已經有的輸出答掉了一個要再跑一趟的問題」。**
### 那個括號其實是一個 **lerp**，而那給出更一般的形式（2026-12-13）

```
r0.w + r0_old·(1 − r0.w)  ＝  **lerp(r0_old, 1, r0.w)**   ← 往常數 1 插值
```
⇒ **所以它有**兩個**封住的入口，而它們不對稱**：
```
①**係數飽和**：`r0.w` → 1 ⇒ 結果 ＝ **那個常數 1** ⇒ 另一端（r0_old）無關
②**那一端已經等於那個常數**：`r0_old` ＝ 1 ⇒ 不論係數是多少，結果都是 1
```
⇒ **而我們兩個入口**都**被封著**：`r0.w`≈1 是幾何與光向（虹膜朝前、光 40°），
`r0_old`＝1 是**政策**（ambient alpha，因為 `EnableShadows=False`）。
⇒ **⇒ 一般的說法**：**一個「往常數 C 插值」的式子，在**係數飽和**或**動端已經等於 C** 時都會封住** ——
**所以數入口時，不只要看那個係數，也要看**那一端現在是不是剛好就是那個常數****。
⇒ **而這一格兩個入口剛好一個是物理（幾何／光向）、一個是政策** ——
**所以它不是「巧合地封住」，是兩個互不相干的原因各封了一個入口。**

### 兩個被當成「臂失敗」的讀數，變成同一個機制的兩個確認（範本）
```
轉光（動 r0.w）          ⇒ 另一端 r0_old ＝ 1 ⇒ 封住 ⇒ **0／11 px** —— 原本記成「正向對照失敗」
`__A` 1→0（動 r0_old）   ⇒ 係數 r0.w ≈ 1    ⇒ 幾乎封住 ⇒ **約 6%** —— 原本記成「預測沒發生」
```
⇒ **一個機制、兩個讀數、沒有剩餘，而且兩個都在數量上吻合** ⇒ **兩個 null 變成兩個確認。**

### 一個**刻意不跑**的臂（記下來，否則它與被忽略的臂長得一樣）
```
**會成功的那個臂**：`_ambientshadowG__A` ＝ 0 **並且** 把光轉到 N·L ≈ 0
                 ⇒ lerp 的兩個入口同時打開 ⇒ 括號 ≈ 0.019（對 1.0 是 **50 倍**）⇒ 一定看得見
**未跑，而理由**：結論（真實工作點上殘差 ≤3 luma、兩側同一個算式同一個光 ⇒ 無缺陷）**不依賴它**；
                 而那條代數今晚已經做出**三個正確預測**（6%、兩個 null）
```
---

# 共用材質 parent 重烘：要不要做（2026-12-13，取代上面所有較早的版本）

**搜字：共用材質 parent 重烘 要不要做**

## 要決定的只有**一件事**：**那一次重烘要不要做**

下面三件都改在同一批共用材質的 parent 資產上，**而它們合起來只需要重烘一次**。
所以這不是三個決定，是**一個是非題**：**批准那一次重烘，三件一起落；不批准，三件都不落。**

**而三件的狀態：三件都已備妥。**（曾經有過第④件，**而它已撤回** —— 見下。）
* ①②：碼改已想清楚，等這次重烘。
* ③：**它那個閘已經過了**（2026-12-13 實測：`OK_EYE_SORT_REVERSE=1` 反轉排序後，
  內側那兩條帶**消失**，而瞳孔**被蓋掉**（中心亮度 192.0／189.4 → 232.4／227.7，原作 187.5／184.8）
  ⇒ 成因確認）。
⇒ **所以這是一個單一的是非題：那一次重烘要不要做。**
⇒ **而那個第④件（blend）**已撤回****：原作那一側的臂回來了，**而它指向反方向** —— 見下。


| | 要做什麼 | 為什麼（讀數與出處） | 成本 | 不做的後果 | 現在卡在哪 |
|---|---|---|---|---|---|
| **①** | 眼白的輸出 alpha 跟著來源的 `_Alpha`（加一個 `__OK_EyeWhiteAlpha`，改 `ForgeEyeWhiteLod` 的 program／bindings） | 原作眼白的 `_Alpha` 為 0 時它不畫顏色，而我們照畫 —— c07 實測**多畫了 36,635 px**，亮度約 234–239 | 碼改小；**要重烘 `ForgeEyeWhiteLod` 的 parent** | 眼睛裡一片原作沒有的白 | **不卡，等這次重烘** |
| **②** | `KKUTSAlpha` 改成單面 | 原作那支 shader 的 `_CullMode` 預設是 **2（Back ＝ 單面）**，而我們的名單把它當雙面 —— 今天逐支對過的 **35 支 shader 裡只有它一支不符**（**Forge 11｜Koikano 16｜KKUTS 6｜KKUSSalpha 1｜xukmi/MainItemPlus 1**，其餘 34 支的 cull 都與我們的名單相符） | 一行宣告；**要重烘那個 recipe 的 parent** | 畫出原作剔掉的背面；偶發，只在看得到背面的角度與開口處 | **不卡，等這次重烘**（另有一個「要不要順手解決整類」的選項，見下） |
| **③** | 眼白加一支 depth-only pass（照 `PrepareAlphaDepthMaterial.cpp` 既有的形狀，加在那個 parent 旁邊） | 我們的眼白與虹膜都是半透明、都不寫深度 ⇒ 它們之間沒有逐像素的遮擋，只靠畫的先後決定，而我們把虹膜畫在上面 ⇒ 虹膜整片蓋過眼白該蓋住的那兩圈。原作是讓眼白寫深度、虹膜再去測試它（眼白 `_AlphaOptionZWrite` 預設 1；虹膜 queue 2902 > 眼白 2901），所以原作乾淨而我們有兩條帶 | 一支既有形狀的 pass；**要重烘那個 parent** | 虹膜上下緣各有一條原作沒有的亮帶（c07／c08／c12／c01 都量得到） | **不卡**：那個反面臂已通過（見下） |
| ~~④~~ **已撤回** | ~~`KKRuntimeSharedMaterial.cpp:878` 的名單裡，**把 `ForgeEyeWhiteLod` 這一支**（而且只有這一支）從 `BLEND_AlphaComposite` 改成 `BLEND_Translucent`。**不要動 `ForgeGlasses`：它的 program 真的預乘（`ForgeGlassesProgram.inl:96` `o0.xyz = r0.www × r0.xyz`），現在是對的，翻了會變暗。** | UE 的 `AlphaComposite` 要的是**預乘**的輸入（`dst = Emissive + dst·(1−Opacity)`），而烘 parent 的工具沒有任何一處預乘（`PrepareRuntimeSharedMaterial.cpp:311`）⇒ **每個 `a<1` 的像素都多加 `src.rgb·(1−a)`** ⇒ 一個叫「影」的層在我們這裡**提亮**，實測 **+8–9 luma** | 一行名單；**要重烘那個 recipe 的 parent（與第①件同一族、同一次）** | 眼線／眼影那幾列比原作亮 8–9，而那個差隨各卡的眼線起伏（c08 偏暗 −16／−25、c12／c01 偏亮 +71／+64、+33／+33 —— 一個提亮層的強弱差同時解釋兩個符號） | **已撤回（2026-12-13）**：那個提亮層**兩側都有**，改它會讓我們**偏離**原作（見下） |

**第②件的那個選項（成本差在資產數量，而兩個都要同一次重烘）**
* **窄**：只翻 `KKUTSAlpha` 這一個。**落點**：下一次有人加一支「材質的 cull 與 recipe 宣告不同」的 shader 時，同樣的錯會再發生一次。
* **通用**：每個 recipe 烘兩個 parent（單面／雙面），執行時按材質自己記下的 cull 值選。**修的是整個類別**，而**那些 parent 資產數量加倍**。
* 我們兩個人都傾向通用版，**而資產加倍是使用者的錢，所以不替他選**。選了窄版，通用版會留成一個具名待辦。

**第③件的閘：已通過，而它帶回一個驗收條件**
```
做法：`OK_EYE_SORT_REVERSE=1`（2026-12-13 加的診斷開關，已驗證生效：
      帶它時眼白 102／虹膜 101，不帶時 101／102）
結果（2026-12-13，兩次獨立啟動）：**內側那兩條帶消失** ✓、**瞳孔被蓋掉** ✓
   ⇒ **走第一支判讀：成因確認。**
**而它帶回一個側讀數，那才是第③件的驗收條件**：
   反轉排序時，**原作也有的那圈外環一起消失了** ——
   因為排序是**整個 draw** 的決定，而原作是**逐像素**的 ⇒ 反轉會把原作有的東西一起殺掉。
   ⇒ **⇒ depth-only pass 的驗收是兩邊都要滿足：**內側那兩條帶消失 **且** 外環保留****
   ⇒ **那一條是「修法」與「迴歸」的分界**：一個只看「帶消失了」的驗收，
      會接受一個把原作有的外環也抹掉的修法。
```
**而這次重烘被批准時，同一次建置裡要順手做一件（搭車，零額外成本）**：
把「ambient alpha 那一項被**兩道牆**擋著，而兩道牆的成因互不相干 ⇒ 修掉政策那一道不會讓它顯出來」
這段警告，寫進 `KKRuntimeSharedMaterial.cpp:430`（`if(!Scene.EnableShadows…) V.A = 1` 那一行）的註解。
⇒ **綁在這次建置上，而不是「下一次」** —— 因為落那三件一定要建置，**而那正是下一個人會動到那附近的時候**。

⇒ **而這個臂驗的是我們這一側的機制，不驗「原作那兩圈上眼白一致在前」那一句**
（那一句是從「原作乾淨」反推的，沒有量）⇒ **所以第③件落完之後，仍然要對一次原作的截圖。**

**第④件（blend）：已撤回，而那個不一致留成一個具名未答**
```
**撤回的理由（2026-12-13，B 線 add.138 的 KK probe，與 add.137 同一個方法）**
```
                 上緣    d1–d7 藏眼線前→後     被提亮的 px（藏掉後變暗）
**原作 c01**      645    147.1→148.0（+0.9）   **1,294／1,302**，mean **−37.0／−36.1**
我們 c01          606    +34.4／+36.1          1,386／1,383，mean −38.4／−37.7
**原作 c08**      573    74.4→34.4（−40.0）    **729／740**，mean −60／−54
我們 c08          566    −27.9／−31.2          423／434，mean −102／−98
```
⇒ **那個提亮層**兩側都有**，而在 c01 上**數量與幅度幾乎一樣**（1,294 對 1,386；−37 對 −38）**
⇒ **⇒ 它不是我們獨有的** ⇒ **所以要麼原作的 blend 也給同一個加法項，要麼那個提亮
   **不是來自那個不一致**** ⇒ **⇒ 兩種情形下，改我們的 blend 都會讓我們**偏離**原作。**

**⇒ 而那個碼側的不一致仍然是確定的，它留成一個具名未答**：

> **搜字：ForgeEyeWhiteLod 不預乘 具名未答**
> `ForgeEyeWhiteLod` 的 program **不預乘**（`:32 o0.w=_MainTex.a`、`:45 o0.xyz` 沒乘 `o0.w`），
> 而 `:878` 給它預乘的 `BLEND_AlphaComposite`；**而原作那一層的提亮量與我們幾乎相同（c01）**
> ⇒ **不要據這個不一致去改 blend**，**先解釋為什麼兩側一樣。**

**（以下是撤回前寫的，留著證明查過）**
~~**已確認的（只有碼）**：`ForgeEyeWhiteLod` 的 program **不預乘**~~
  （`:32 o0.w = _MainTex.a`、`:45 o0.xyz` 沒有乘 `o0.w`），
  而 `:878` 給它 **`BLEND_AlphaComposite`**，而 UE 的那個要的是**預乘**
  ⇒ **我們這一側的接法**內部不一致****
  ⇒ **而後果可算**：每個 `a<1` 的像素多加 `src.rgb·(1−a)`，而 clip 地板 `a≥0.5` ⇒ 最多 `0.5·src.rgb`
**而**忠實的 blend 是哪一個，未知**** ⇒ 那要**原作那一側的臂**（B 線 add.136 已預先登記，未執行）。
⇒ **（原本這裡寫「原作在那幾列比我們暗 8–9 ⇒ 原作不可能是預乘的」——**那不是一個跨側讀數**：
  那個 8–9 是**我們讀卡器自己的前後差**（藏掉**我們的**眼線之後的變化），而原作那一側從來沒量過。
  **已撤，2026-12-13。**）**
⇒ **⇒ 所以第四件的狀態是：**我們這一側有一個確定的內部不一致；而該改成哪一個 blend，等一個讀數**。**
⇒ **⇒ 落完必須量（而注意那兩欄都跟著方向改了）**：
   **該變的**：那個接法變成一致 —— 而**「那幾列該變成多少」要等那個讀數**，
   **不是「那個 8–9 消失」**（那個 8–9 是**我們自己的前後差**，不是我們與原作的差 ⇒ 它不是一把尺）
   **該不變的**：**`ForgeGlasses`／`BetterMatcap`／`XukmiItem` 一個像素都不准動**
   （後兩族的 alpha ≡ 1 ⇒ **`a≡1` 時 `AlphaComposite` 與 `Translucent` 恆等 ⇒ 這兩族的「不動」是代數保證的**，
    不是經驗上的 ⇒ **它們一動，該懷疑的是烘焙／守門，不是這個名單改動**：
    它們與被改的那一項走同一條烘焙、同一個守門、同一次重烘，
    所以「它們不動」排掉了「整條路壞了」這個解釋）
```
⇒ **而為了驗它去重烘任何既有的 parent 是不行的**（使用者的硬規定），**包括「只烘一個來試試」。**
⇒ **而那張逐項判過的清單留在這份檔裡**（`AlphaComposite 不預乘 影層提亮` 那一節）：
**7 支已經逐支判完**（完整那張表在 [`Docs/ALPHACOMPOSITE_RECIPE_AUDIT_20261213.md`](ALPHACOMPOSITE_RECIPE_AUDIT_20261213.md)）：
**1 支正確（`ForgeGlasses` 自己預乘）、2 支無害（`BetterMatcap`／`XukmiItem` 的 `a≡1` ⇒ 兩種 blend 恆等，
而那個「不動」是**代數保證**的 ⇒ 它們是本件的免費對照組）、1 支確定是缺陷（本件）**，
而剩下三支**都不收進本件**，理由各不相同：
```
`ForgeStudio`：原作那一支是 **cutout**（`zwrite 1`／`queue 2450`／`alpha_to_mask true`）
   ⇒ 對原作忠實的那一個我們**已經有了**（同一支 shader 的 `ForgeStudioOpaque` ⇒ `BLEND_Masked`）
   ⇒ 而 `ForgeStudio` 只在 **Studio 自己把道具淡出**時才用 ⇒ **那是我們的功能，沒有「原作」可比**
   ⇒ **但那個提亮在這個功能上仍然存在**（淡出中的 Studio 道具會偏亮），而它是另一件事
`Goo`：原作 **`zwrite 1`／`queue 2450`** ⇒ 會寫深度的 alpha-test
   ⇒ **問題不是「哪一個 blend」，是「它該不該是半透明」** ⇒ 具名缺口，待一個讀數
`KKUSSAlpha`：原作 `zwrite 0`／`queue 3000` ⇒ 真的半透明 ⇒ 問題確實是哪一個 blend
   ⇒ **具名缺口：它的 `rtBlend0`，或一張用它的卡的畫面讀數**
```
⇒ **所以這個包**不是一次完整的掃描**，而缺口是具名的：上面那三行。**

## 一件**已經撤回**的提案（留著，證明查過）

~~ambient 那一項（我們的 port 不消費它）搭這次重烘一起修~~（原列為第四件，而現在的第④件是 blend 那一支） —— **已撤回（2026-12-13）**。
理由：查下去發現**我們有消費它**，而它的貢獻在目前的工作點上幾乎被算式自己抵消掉，
**殘差 ≤3 luma**（對 Studio 參考 0.3–0.4 luma、對主遊戲約 2 luma）。
**不值得為它重烘，也不值得搭車** —— 而原作在同一個工作點上也一樣，所以**這一格沒有缺陷**。
### ⚠ 給下一個想「修」ambient alpha 的人：**修掉那條政策不會讓這一項顯出來**

**搜字：ambient alpha 政策 兩道牆 不會一起倒**（2026-12-13）

```
那一項被**兩道牆**擋著，而**兩道牆的成因互不相干**：
  牆一：`r0_old` ＝ 1 ⇐ **政策**（`KKRuntimeSharedMaterial.cpp:430` 尾，`if(!EnableShadows) V.A = 1`，
        而 `Config/DefaultGame.ini:17` 把 `EnableShadows` 設成 False ⇒ 它無條件開火）
  牆二：`r0.w` ≈ 1 ⇐ **幾何與光向**（虹膜朝前、光 `(0, sin40°, cos40°)` ⇒ N·L 大 ⇒ saturate 到 1）
而那個括號是 `lerp(r0_old, 1, r0.w)` ⇒ **任一道牆立著，它就等於 1**
```
⇒ **⇒ 若有人給那條政策加一個虹膜例外（讓 `r0_old` 變回 0.019），畫面**幾乎不會變**（實測約 6%）**
⇒ **而他會看到「我修了而畫面沒變」，然後去找第三個解釋** —— **而第三個解釋不存在。**
⇒ **要讓那一項顯出來，兩道牆要同時倒**（`r0_old` 小 **並且** N·L ≈ 0）——
**而那不是一個修法，那是一個診斷用的工作點。**
⇒ **而最要緊的一句**：**這一格**沒有缺陷**** ——
**原作在同一個工作點上同樣被這兩道牆擋著，殘差 ≤3 luma。**

⇒ **這一段最該在的地方其實是碼裡 `:430` 那一行旁邊**（下一個人會在那裡動手，而不是在這份檔裡找）。
**而那是一次共用碼的改動，要配兩個 UE 目標的建置** ⇒ **所以它留成一個具名的待辦：
下一次為別的事建置時，把這段警告寫進 `:430` 的註解。**（2026-12-13 記）
---

### 那個「影」為什麼會**提亮**：`AlphaComposite` 配一支**不預乘**的 program（2026-12-13）

**搜字：AlphaComposite 不預乘 影層提亮**

**① 那幾列的輸出式子（`ForgeEyeWhiteLodProgram.inl`，kage 與眼線走的那一支）**
```
:11-13  clip(_MainTex.a − 0.5)                     ← 先丟掉 a<0.5 ⇒ **留下的 a ∈ [0.5, 1]**
:14-28  用 `_shadowcolor`（cb0[6]）做陰影混色
:29     r2 = _MainTex.rgb × _Color.rgb
:33-42  法線 · `_WorldSpaceLightPos0` ⇒ 查 `_RampG`（Texture1）⇒ 混回 r0
:32     **o0.w   = _MainTex.a**
:43-45  r1 = max(_LightColor0×0.6+0.4, _ambientshadowG.rgb)  ← **和 ForgeEye 同一個 0.4 地板**
        **o0.xyz = r0.xyz × r1**     ← **沒有乘 o0.w**
```
⇒ **亮的那一項是 `r1`**（白光 ⇒ ≈1，而地板讓它永遠 ≥0.4）——
**但真正提亮的不是它，是下面那一步。**

**② 那一步：我們用 `BLEND_AlphaComposite` 畫一支不預乘的 program**
```
`KKRuntimeSharedMaterial.cpp:878`：**7 個 recipe** 被給 `BLEND_AlphaComposite`，`ForgeEyeWhiteLod` 是其中一個
而 UE 的 AlphaComposite 是**預乘**：**dst = Emissive + dst·(1 − Opacity)**
而烘 parent 的那支工具：`PrepareRuntimeSharedMaterial.cpp:311`
   `EmissiveColor = PS.rgb`、`Opacity = PS.a` ⇒ **全樹沒有任何一處預乘**
   （同一個檔 `:255` 還從那個 blend 算出 `HGPremultiplied` ⇒ **這個概念在同一支工具裡是知道的**）
⇒ **⇒ 每一個 a<1 的像素，我們都多加了 `src.rgb·(1 − a)`**
⇒ **⇒ 那是一個提亮，而 clip 的地板是 a≥0.5 ⇒ 最多多加 `0.5·src.rgb`**
⇒ **⇒ 一個叫「影」的層在我們這裡提亮，而量到的是 +8–9 luma —— 量級對得上。**

**③ 而「原作到底是哪一個 blend」這一問，可以用一個**已有的讀數**答掉，不必再量**
```
①我們這支 program 與原作的 DXBC **位元相同**（`ForgeEyeWhiteLodProgram.inl:1` 記著它的 SHA-256）
  ⇒ **原作的像素輸出也是這一組不預乘的 (rgb, a)**
②所以若原作的 blend 是 `One OneMinusSrcAlpha`（預乘），**原作自己也會亮出同一圈**
③~~而 B 線量到的原作在那幾列是**比我們暗** 8–9 luma~~
⇒ **這一步**撤回**（2026-12-13）**：那個 8–9 是**我們讀卡器自己的前後差**
  （藏掉**我們的**眼線之後那幾列的變化，B 線 add.133），**而原作那一側的臂從來沒跑過**
  （add.136 預先登記，未執行；她在 add.137 自己糾正）。
⇒ **⇒ 所以「原作不可能是預乘的」這個**方向**沒有根據** ——
  **而①②兩步仍然成立**：它們證明的是「**兩側的像素輸出相同**」，
  **而哪一邊的 blend 是哪一個，要一個讀數。**
⇒ **⇒ 站得住的只有：我們這一側**內部不一致**（不預乘的輸出配一個要預乘的 blend），而方向未定。**
```
⇒ **而庫裡查不到 blend**：`base_v1/shader_states.json`（version 4）只有 **cull／outline／zwrite／queue**，
而 `unity.rs:2413-2420` 是按名字去 `m_State` 取 `culling` 與 `zWrite` ——
**`rtBlend0` 就在同一個物件裡，只是從來沒被查過**（要直接讀它，是一個按名字的查詢，不是新的解析）。

**④ 而那 7 個 recipe 的名單**不是亂列的**，這一掃把範圍劃出來了**
| recipe | program 的尾巴 | 判定 |
|---|---|---|
| **ForgeGlasses** | `:96 o0.xyz = r0.www × r0.xyz` | **它真的預乘** ⇒ `AlphaComposite` **正確**（**所以不能順手把這一族也翻掉，會變太暗**） |
| BetterMatcap | `:212 o0.w = 1.0` | alpha ≡ 1 ⇒ `(1−a)=0` ⇒ 兩種 blend 等價 ⇒ **無害** |
| XukmiItem | `:460 o0.w = 1.0` | 同上 ⇒ **無害** |
| **ForgeEyeWhiteLod** | `:32 o0.w=_MainTex.a`、`:45` 不預乘 | **缺陷（就是這一格）** |
| KKUSSAlpha | `:245` 算出來的 alpha、`:313` 是個和 | **同一個風險，待逐族查** |
| ForgeStudio | `:22` 算出來的 alpha、`:319` 是個和 | **同一個風險，待逐族查** |
| Goo | `:225` 算出來的 alpha、`:221` 是個和 | **同一個風險，待逐族查** |
⇒ **⇒ 7 支裡：1 支正確、2 支無害、1 支確定是缺陷、3 支待查。**

**⑤ 驗收（照「該消失的」與「該留下的」兩欄寫）**
```
~~**該消失的**：那幾列的 +8–9 luma~~ ⇒ **這一欄作廢（2026-12-13）**：
那個 +8–9 是**我們自己的前後差**，而原作那一側量出來**幾乎相同** ⇒ 它既不是尺，方向也反了
（這一處是用「搜那個數字本身」找出來的，而那正是撤回檢查單的第一步）
**該留下的**：①`ForgeGlasses` 一個像素都不准動（它預乘，翻了會變暗）
            ②`BetterMatcap`／`XukmiItem` 一個像素都不准動（alpha≡1，兩種 blend 等價 ⇒ **這兩族是這次改動的免費對照組**）
```
⇒ **而它和那個包是同一次重烘**：blend 烘進 parent（`PrepareRuntimeSharedMaterial.cpp:205`），
而執行時那條守門會比對它（`KKRuntimeSharedMaterial.cpp:554`）⇒ **改了名單而不重烘，每張卡都會 `parent schema/render state differs`。**
⇒ **我沒有把它加進決策包**（那個包「不加項目」是協調者定的）⇒ **範圍交他。**

### 要直接確認原作那個 blend：**不要碰被錄的那個查詢**（2026-12-13）

```
`base_v1/shader_states.json`（version 4，只有 cull／outline／zwrite／queue）是**基礎庫錄好的答案**
⇒ 把 `rtBlend0` 加進那個被錄的查詢 ⇒ **舊紀錄裡沒有它** ⇒ 就是 AGENTS.md 那一章的
   「程式修好了、基礎庫還錄著舊答案」⇒ 要 `OKLIB_REFRESH` 重錄，**而重錄後舊卡可能打不開**
```
⇒ **所以要讀它，寫一支**一次性的 CLI 診斷**：直接讀 zipmod／bundle，**不經基礎庫、不動那個 schema**。**
⇒ **而它不緊急**：那個結論已經由「位元相同 ＋ 一個畫面讀數」定下來了，
**那支診斷只是去**直接確認**它，不是去發現它** ⇒ **排在第④件之後。**
### 「那次重烘要多久」：**有一半是實測的，而它是**下界**不是上界**（2026-12-13）

**搜字：重烘要多久 下界不是上界**

**① 那一步做過，所以有時間戳**（2026-12-12 三趟真的材質 patch 重建，`Saved/StreetSocial/PatchRebuild-*/`）
```
PatchRebuild-20261212000817：00:09:01 → 00:09:52   **0.9 分**
PatchRebuild-20261212015523：01:56:06 → 01:56:48   **0.7 分**
PatchRebuild-20261212021547：02:18:05 → 02:18:59   **0.9 分**
⇒ 每一趟都是 **建 host → cook → pak** 三段（`material-host.build.log`／`material.cook.log`／`material.pak.log`）
⇒ **⇒ 出一份材質 patch 約 1 分鐘**（實測，三趟一致）
```

**② 而那三趟**沒有**重新產生 parent —— 所以那 1 分鐘是下界**
```
`RuntimeMaterials/StreetDisplay27/` 的 `.uasset` 最後改動是 **2026-12-11 00:30:33**
而那三趟都在 **2026-12-12** ⇒ **它們一個 parent 都沒有重寫**
⇒ **⇒ 那 1 分鐘量到的是「把現成的 parent cook 出來並打包」那一半**
⇒ **⇒ 重新產生 parent（跑那支 `PrepareRuntimeSharedMaterial`）那一半：**未量****
```
⇒ **所以成本那一行要寫成**：**「出 patch 那一段**實測約 1 分鐘**；而重新產生 parent 那一段**未量**
⇒ **合起來的下界是 1 分鐘，不是上界**」**
⇒ **而這與「若上次是烘全部而這次只烘兩族 ⇒ 那是上界」的預期**相反**** ——
**因為上次那三趟做的是**更少**的事，不是更多。**

⇒ **而那自己成一條**：**一個時間戳答的是「**那一步**花了多久」，不是「這件事要多久」** ——
**所以拿它當估計之前，先問它**覆蓋了哪幾步****；
**覆蓋得比這次少 ⇒ 下界；覆蓋得比這次多 ⇒ 上界。方向不看一眼就會寫反。**

## 自動曝光這條**死了**，而它換出兩個更好的嫌疑（2026-12-13）

**搜字：自動曝光 釘死 bloom LUT 兩個嫌疑**

**① 問的是：我們這一側的擷取路徑上，有沒有**隨場景內容變化**的曝光步驟？**
**答：沒有。而它被釘死在**五個獨立的地方**（都是讀到的實際值，不是「應該」）**
```
`KKPreviewActor.cpp:13796`  `r.DefaultFeature.AutoExposure 0`
`:13797`                     `r.EyeAdaptationQuality 0`
`:13798`                     `r.EyeAdaptation.PreExposureOverride 1`   ⇐ 預曝光釘在 1
`:13799`                     `r.ExposureOffset 0`
`ApplyStudioExposure`（`:13267`）套在**三個地方**：
   `:13729` StudioCam 的 `CameraComponent->PostProcessSettings`（BlendWeight 1）
   `:13863` **世界裡的每一個** `APostProcessVolume`
   `:13875` 自己生成的那個 `StudioPP`（`bUnbound`，**Priority 100**，BlendWeight 1）
而它設的是：**`AEM_Manual`／`AutoExposureBias = 0`／`ApplyPhysicalCameraExposure = false`／
            `MinBrightness = MaxBrightness = 1`**
⇒ **⇒ `AEM_Manual` ＋ 不吃實體相機曝光 ＋ bias 0 ⇒ 曝光倍率恆為 1，不隨畫面內容動。**
⇒ 而 `Config/DefaultEngine.ini` 裡 **0 行** 提到 Exposure／Tonemap／LUT／Gamma ⇒ 全部在執行時由碼設。
⇒ 而 `r.Tonemapper*` **沒有任何人設過**（ToneCurve 是用 `ToneCurveAmount = 0` 關掉的）。
```
⇒ **⇒ 所以那條假說死了。而這是一個**重要的陰性**：它把那一格釘回角色本身與下面兩項。**

**② 而同一次閱讀換出兩個**真的在**、而參考那一側**沒有**的步驟**
```
**①bloom —— 開著，而且沒有人選過它**
   `:13904` 的註解自己寫著：**「Nobody chose the reader's bloom -- no layer overrides it, so the
   engine default **0.675（threshold −1）** applies（read back 2026-12-08）-- and the KK reference
   probe renders **without image effects**」**
   ⇒ **⇒ threshold **−1** ＝ **每一個像素都進 bloom**（沒有門檻）** ⇒ **⇒ 一個隨畫面自己亮度縮放的加法抬升**
   ⇒ **⇒ 那同時給出「均勻的抬升」與「每張卡不同」** —— 正是那一格的形狀
   ⇒ **而它已經有現成的臂**：`OK_NO_BLOOM=1`（`:13908`，只動我們這一側的比較臂，不動產品）
**②那個 KKS 飽和 LUT —— 預設套著，而參考那一側沒有**
   `:13882` 一帶：UE 自己的 color-grading LUT 跑在 tonemapper 的 color stage，
   表是從 KKS BetterColorPicker 的反濾鏡生成的 ⇒ **它影響每一張卡**
   ⇒ **⇒ 一個固定的非線性重映射**，不隨內容變 —— **但它會改變絕對值，而且會**壓扁**對 albedo 的響應**
   ⇒ **⇒ 那正是那個「斜率 1.14 對 0.39」要的形狀**（而曝光解釋不了「固定的壓扁」，LUT 可以）
   ⇒ **而它也有現成的臂**：`OK_NO_LUT=1`（`:12839`／`:13883`）
```

**③ 所以下一步的兩個臂（都不改產品設定，都是我們這一側的比較臂）**
```
**臂 A**：`OK_NO_BLOOM=1` ⇒ 看那個 +25～+33 掉多少
**臂 B**：`OK_NO_LUT=1`   ⇒ 看那個**斜率**回不回到 1.14 那一級
⇒ **而兩個要分開跑**：它們一個解釋「抬升」、一個解釋「壓扁」，**而那是兩個不同的症狀**
⇒ **而每一個都要先過三關**：量法會動／受試對象會動／那條路徑現在跑不跑
```
⇒ **⇒ 而這一筆**沒有量過任何東西**：上面全部是讀碼，兩個嫌疑都還只是嫌疑。**

## 那個新讀數**也殺掉我自己那兩個嫌疑的一個半**（2026-12-13）

**搜字：中間調皮膚 兩側相同 bloom 被否 LUT 還活著**

**① 新到的症狀讀數**（別人量的，我用它回頭審自己的候選）
```
c12 的三塊**中間調**皮膚：**144.5/144.7、146.4/146.2、98.2/98.9** ⇒ **兩側差 ≤ 0.7**
（c03／c01 的皮膚在 234–240 的高光區，那裡會壓縮抬升 ⇒ 所以要用 c12 的中間調才判得動）
```
**⇒ 而我上一節提的兩個嫌疑，必須拿這個數字過一次**：

**② bloom ⇒ **被否掉****
```
threshold **−1** ＝ 沒有門檻 ＝ **每一個像素都進 bloom**
⇒ **⇒ 那它會把 144／146／98 那三塊中間調皮膚**一起抬****
⇒ **⇒ 而它們兩側差 ≤0.7 ⇒ **沒有被抬****
⇒ **⇒ 所以 bloom 不是那個 +30 的成因**（它仍然開著、仍然是我們與參考那一側的一個差，
  但**它不解釋這一格**）
```

**③ 而那個 LUT ⇒ **還活著**，而理由很具體**
```
它是一個**飽和**LUT（從 KKS BetterColorPicker 的反濾鏡生成）
⇒ **⇒ 一個**飽和**的重映射，對**低飽和**的東西幾乎不動，對**高飽和**的東西動很多**
⇒ **⇒ 而皮膚是近中性的（低飽和）／虹膜是有顏色的（高飽和）**
⇒ **⇒ 所以「皮膚兩側一樣、而虹膜 +30」**正是一個飽和 LUT 會產生的形狀****
⇒ **⇒ 而它也解釋那個壓扁的斜率**（1.14 對 0.39）：固定的非線性重映射會壓縮響應
⇒ **⇒ 它現在是這一格**最合身的那一個**，而它有現成的臂 `OK_NO_LUT=1`**
```
⇒ **而這一節**一個像素都沒有量**：上面是拿別人的讀數去審自己的候選，不是新的量測。**
⇒ **而那個臂現在不跑**（協調者降級了這條線）⇒ **留成具名待辦：下一次有人開讀卡器時，
  順手跑一次 `OK_NO_LUT=1`，看那個 +30 與那個斜率各掉多少。**

## bloom 臂：**預先寫下的量級預測（它反對這個嫌疑）**（2026-12-13，跑之前寫）

**搜字：bloom 臂 量級預測 臉頰擋死**

**① 那個 LUT 嫌疑**取消了**，而取消它的是一個格式欄位**
```
B 線每一筆虹膜讀數的 `關掉了什麼=` 裡**就有 `OK_NO_LUT`**
⇒ **⇒ 那個 LUT 在她量到 +30 的那幾趟裡**已經關著** ⇒ 它解釋不了那個 +30**
⇒ **⇒ 而那個「壓扁的斜率」也是同一批數字算的 ⇒ 它也解釋不了**
```
⇒ **而這是 `關掉了什麼=` 這個欄位**第一次付清它的成本****：
**它立起來是為了防「我們沒有那個功能」那一類錯，而這一次它**擋掉了一個嫌疑在被跑之前****。
⇒ **⇒ 一個格式欄位的回報，不是它當初要防的那件事，而是它**第二次**被用到的時候。**

**② 而 bloom 還活著的理由，與一個**反對它**的量級算術**
```
**還活著**：B 線的 `關掉了什麼=` 裡**沒有 bloom** ⇒ 它在那幾趟裡是**開著**的 ⇒ 症狀側沒排除它
**而反對它的算術（協調者推的，連同它的假設一起記下來）**：
   模型：`out = V + k·blur(scene)`（**假設①單一 k ②加法 ③blur 的鄰域可以這樣估**）
   c12 的中間調臉頰兩側差 **≤0.2**（144.5 對 144.7）；一塊均勻的中間調區域 ⇒ `blur ≈ V`
   ⇒ **k·144 ≤ 0.2 ⇒ k ≤ 0.0014**
   虹膜旁邊是 238 的眼白 ⇒ 鄰域最多 238/144 ≈ 1.65 倍 ⇒ **加量最多 ≈ 0.0014 × 238 ≈ 0.33**
   ⇒ **⇒ 而症狀是 +30 ⇒ **差約一百倍** ⇒ 在這個模型下，c12 的臉頰已經把 bloom 擋死了**
```
⇒ **而仍然要跑，理由三條（刻意的決定）**：
**①那個模型帶假設**（UE 的 bloom 有多個 pass、不同半徑、可能的 clamp）⇒
**一個帶假設的算術不該否掉一個一行就能跑的臂**；
**②那一趟同時答兩件**；**③「沒有人選過它」本身是一個該修的事實**，與它是不是這個成因無關。

**③ 判讀（預先寫下）**
```
**虹膜降約 30 而臉頰幾乎不動** ⇒ **bloom 是成因，而那個算術錯了** ⇒ 最好的結果，立刻報
**虹膜與臉頰都降一點（≤1）**    ⇒ **bloom 在作用但量級差一百倍** ⇒ **死，而那個算術對**
**兩者都不動**                 ⇒ **`OK_NO_BLOOM` 沒有真的關掉它**（那條路徑沒跑）
                              ⇒ **先過那三關，不要讀成「bloom 不影響」**
**虹膜降、而臉頰**也降 30****   ⇒ 與 add.168 矛盾 ⇒ 回報，那表示兩趟之間還有別的差
```
⇒ **而那三關**：①量法會動（噪聲底連拍兩張）②受試對象會動（**讀回那行 log**：
`OK arm OK_NO_BLOOM=1: StudioPP BloomIntensity=0`，`KKPreviewActor.cpp:13912`）
③那條路徑現在跑不跑（挑一個在這個畫面裡**看得見**的東西，不要挑一個本身就是 0 的）。

**④ 而那個「壓扁」的症狀**已經撤回****（它的斜率完全由 c12 一張撐，而 c12 有三個排除理由）
⇒ **⇒ 所以**不要為「壓扁」找機制**** ⇒ 現在是**一個嫌疑解釋一件**（抬升）。
⇒ **⇒ 而那條規矩再推進一步：**在找機制之前，先確認那幾個症狀**現在**還都成立**** ——
**今晚有一個症狀在我為它找機制的期間被撤回了。**

## bloom 臂跑了：**結果落在那張表的**四格之外****（2026-12-13）

**搜字：bloom 臂 讀數 −11.2 −8.5 四格之外**

**① 怎麼跑的**
```
同一張卡 **c12**（`Content/CharacterCards/CrowdAPNG/C012.png`）、同一個相機
（distance 445.83／pitch 0／yaw 0，兩趟的 distance 差 0.00085 cm ≈ **0.004 px**）
**兩趟都帶 `OK_NO_LUT=1`**（對齊 B 線的 `關掉了什麼=`）；差別只有 `OK_NO_BLOOM`
**三關**：
   ①**量法會動**：同一趟內連拍兩張 ⇒ **mean 0.03、最差 8×8 tile 0.8、0 px 超過 80**（噪聲底）
   ②**受試對象會動**：log 讀回 **`OK arm OK_NO_BLOOM=1: StudioPP BloomIntensity=0`**
     （而 bloom 開那一趟的 log **沒有**那一行，只有 `OK_NO_LUT=1` 那行）
   ③**那條路徑在跑**：關掉 bloom 後**整張圖**就變了（見下），不是某個角落
```

**② 讀數（bloom 開 → 關）**
```
**眼睛那一帶**（x 0.37–0.46，y 0.038–0.055）：**215.8 → 204.6 ＝ −11.2**
**大腿的純皮膚**（x 0.37–0.41，y 0.62–0.68）：**191.3 → 182.8 ＝ −8.5**
（另外兩塊較粗的框：頭部一帶 199.3 → 192.3、含背景的腿部 182.5 → 175.5，兩塊都是 **−7.0**）
**整張**：mean **5.98**、最差 8×8 tile **25.9**（在髮際那一帶）
```

**③ 而這個結果**四格都不是****
```
**「虹膜降約 30 而臉頰幾乎不動」** ⇒ 不是（眼 −11.2、皮膚 −8.5）
**「兩者都降一點（≤1）」**        ⇒ 不是（兩者都遠大於 1）
**「兩者都不動」**                ⇒ 不是
**「虹膜降、臉頰也降 30」**        ⇒ 不是
⇒ **⇒ 實際是：**兩者都降約十，而眼睛多降約 2.7****
```
⇒ **而結論仍然是「bloom 不是那個 +30 的成因」，但**理由與預測的不同****：
**不是因為它小（它一點都不小，比那個估計大約三十倍），而是因為它**幾乎是均勻的****
⇒ **⇒ 它能解釋的「虹膜專屬」部分最多約 **2.7**，而症狀是 +30。**

**④ 而它帶出一個沒有人問的、而且更要緊的東西**
```
B 線那個「中間調皮膚兩側差 ≤0.7」是**在 bloom 開著的情況下**量的
⇒ **⇒ 而 bloom 在我們這一側給皮膚 **+8.5****
⇒ **⇒ 所以：**把 bloom 關掉，皮膚會掉到原作下面約 8.5****
⇒ **⇒ 那表示兩件之一**：①原作那一側也有一個等量的抬升
   ②**那個「兩側一致」是兩個互相抵消的誤差湊出來的**
⇒ **⇒ 而無論哪一個，它都影響**今晚每一個絕對亮度的跨側比較****
```
⇒ **⇒ 所以 `OK_NO_BLOOM` 不是一個「乾淨化」的開關** ——
**它會把一個目前成立的一致性弄壞，而那本身是一條要查的線索。**

**⑤ 這一趟沒做的**
```
**跨趟的噪聲底沒量**（我的噪聲底是**同一個行程內**連拍兩張；兩趟是兩個行程）
   ⇒ 而 −11.2／−8.5 遠大於任何合理的重啟抖動，而那一行 log 證明旋鈕真的動了
**那個「眼睛那一帶」不是純虹膜**（這個取景下虹膜只有幾個像素，框裡含眼線與眼白）
**框是手畫的**
```

## 一次 grep 的三個結果（2026-12-13）

**搜字：OK_NO_LUT 同一個對象 虹膜 HSV 恆等早退**

**① 那個 LUT 與 `OK_NO_LUT` 是**同一個對象** ⇒ 這條線死了，而且它從來沒有活過**
```
`KKPreviewActor.cpp:13883`：`OK_NO_LUT=1` ⇒ **跳過下面那個 else 分支**，而那個分支正是
   `ColorGradingLUT = Content/KKPreview/**KKSDefaultSaturationLUT16.png**`（＋ `ColorGradingIntensity = 1`）
而 `:13882` 的註解自己寫著：**「OK_NO_LUT=1 takes both out」**（記住的 display filter 與這張預設 LUT）
而 `:12839`：`ApplyDisplayFilterTexture` 一開頭 `OK_NO_LUT=1 ⇒ return false` ⇒ **每一條路都不寫 LUT**
⇒ **⇒ 所以 B 線那幾趟（`關掉了什麼=` 裡有 `OK_NO_LUT`）裡，那張飽和 LUT **已經關著****
⇒ **⇒ 它解釋不了那個 +30。**
```
⇒ **而第三支（旗標設了沒人讀）也排除了，而且不是靠 grep**：
**我今天跑 bloom 臂的**兩趟** log 裡都印了 `OK arm OK_NO_LUT=1: ColorGradingLUT not applied`**
⇒ **⇒ 那是一個活的確認，比 grep 強。**

**② 而同一次 grep 撞到一個**直接在虹膜上**的 HSV —— 查了，**不是成因****
```
`KKPreviewActor.h:458`：**`EyeIrisHsv = FVector3f(0, 1, 1)`（恆等）**
而只有 H 場景改它（`OKHScene.cpp:2939`／`:2986`）⇒ 讀卡器裡是恆等
而 `KKTextureRuntime.cpp:229` 有一個**精確的恆等早退**：
   `if(!Source || (Asked == FVector3f(0,1,1) && !Marks.Any())) return Iris;`
⇒ **⇒ 預設下它**原樣返回那張貼圖**，一個像素都不動 ⇒ 不是候選。**
```
⇒ **而留一個具名的缺口（它只差一個條件）**：
**那個早退要 `!Marks.Any()`** ⇒ **⇒ 一張**有瞳孔標記**的卡，即使 HSV 是恆等，
也會走進 `ok_iris_recolor` 把整張虹膜重寫一次** ⇒ **⇒ 而「恆等參數下的重寫」不保證逐位元相同**
⇒ **⇒ 搜字 `虹膜 瞳孔標記 恆等重寫 具名未答`：請在查虹膜著色鏈時，先確認 c12／c08 有沒有瞳孔標記。**

**③ 而那個曝光的結論寫成一筆**陰性交付****
```
**「我們的擷取路徑不含任何**隨畫面內容變化**的曝光。」**
**證據**（五個地方一起釘，都是讀到的實際值）：
   `r.DefaultFeature.AutoExposure 0`／`r.EyeAdaptationQuality 0`／
   `r.EyeAdaptation.PreExposureOverride 1`／`r.ExposureOffset 0`（`KKPreviewActor.cpp:13796-13799`）
   `ApplyStudioExposure`：`AEM_Manual`／`Bias 0`／`ApplyPhysicalCameraExposure false`／**`Min = Max = 1`**，
   套在 StudioCam 的相機組件、**世界裡每一個** `APostProcessVolume`、以及 `bUnbound`／Priority 100 的 `StudioPP`
**擷取路徑**：ShotPreview 走 `FScreenshotRequest`（`:14131`）＝ 視口 ⇒ 吃的正是上面那一套
```
⇒ **⇒ 這一句是所有跨側亮度讀數的**共用前提**，而它現在有證據了。**

## 原作那一側**沒有 bloom** —— 而那指向一個新的、影響全身的格子（2026-12-13）

**搜字：參考探針 CopyFrom 沒有 image effects 全身 −8.5**

**① 那句「without image effects」是有機制的，而機制只有一行**
```
`Tools/GamePoseProbe/KKCardShot.cs:1139-1140`：
   `var camera = cameraObject.AddComponent<Camera>();`
   `if (Camera.main != null) camera.CopyFrom(Camera.main);`
⇒ **⇒ Unity 的 `Camera.CopyFrom` 複製的是**相機的設定**，**不是組件**** ——
   **⇒ 主相機上的 image effect（MonoBehaviour）**不會跟過來****
⇒ **⇒ 所以 `.shot-<view>.png` 是**沒有任何 image effect**畫出來的。**
```
⇒ **而那個「寫這句話的人根據什麼」現在有答案了**：根據那一行，而且可驗。

**② 而那支探針有**兩張**輸出，第二張是**手動只叫色彩分級****
```
`:1198-1203`：`if (graded) { render.Invoke(grade, new object[]{ rt, g }); … ".graded.png" }`
   而 `grade` 是從 `Camera.main` 找到的 **`AmplifyColorEffect`**（`:1134-1137`），
   `render` 是它的 `OnRenderImage`，用反射**手動叫一次**
⇒ **⇒ 所以 `.graded.png` ＝ 那一張 ＋ **只有色彩分級****
⇒ **⇒ **兩張都沒有 bloom****（bloom 若在主相機上，也是一個不會被 `CopyFrom` 帶走的組件）
```

**③ 判讀：落在預先寫下的**第一格****
```
**「原作那側確實沒有任何等量的抬升」** ⇒ **⇒ **選項②成立****
⇒ **⇒ 那個「中間調皮膚兩側差 ≤0.7」是**兩個互相抵消的項**湊出來的**
⇒ **⇒ 而那意味著：**我們的皮膚有一個約 −8.5 的**另一個**缺陷，被 bloom 的 +8.5 蓋住了****
⇒ **⇒ 那是一個**影響全身**的格子，而它比虹膜那 +30 影響面大得多。**
```
⇒ **而剩下的一個條件要 B 線答（而它不改變上面那一句）**：
**她比的是 `.shot-<view>.png` 還是 `.graded.png`？**
⇒ **兩張都沒有 bloom**，所以「原作沒有 bloom」成立；
**而 `.graded.png` 那張帶著一個色彩分級，那個分級自己可能抬一點** ——
⇒ **⇒ 所以「原作那側完全沒有任何抬升」這句的強度，取決於她用了哪一張** ⇒ **搜字 `參考探針 哪一張 graded 具名未答`。**

**④ 而協調者那個 k 的推導錯在哪（他要我寫一行，因為下一個人會重算它）**
```
他假設：一塊均勻區域裡 bloom 的加量是 `k·V`，而 **c12 臉頰的 ≤0.2** 給出 `k ≤ 0.0014`
**而那個 ≤0.2 不是「bloom 的貢獻」** —— **它是**兩側的差****
⇒ **⇒ 他把一個**跨側差**當成了**一個單側效應的上界****
⇒ **⇒ 而那正是 `這是什麼差＝` 那個欄位要防的東西。**
⇒ **⇒ 實際上 bloom 的單側貢獻是 **+8.5**（而 `k` 若存在也要大約三十倍）。**
```

**⑤ 一筆工具缺口**
```
**我們這一側沒有臉部取景的擷取**：讀卡器的 `reader_call camera` 只有
   `distance`／`pitch`／`yaw`／`ortho_width`／`projection`，而 **`focus` 是模型給的、改不動**
⇒ **⇒ 所以虹膜在讀卡器的全身取景裡只有幾個像素**
⇒ **⇒ 而 B 線那一側有**（她量的虹膜是 34–126 px，`KKCardShot.cs` 的 `head` 視圖是身高的 0.3）
⇒ **⇒ 所以虹膜的數字要從她那邊來；而我這邊的全身取景只適合**全域**的量（像這次的 bloom）。**
```

## 那個「補齊」查過了：**七個渲染臂裡六個一聲不吭**（2026-12-13）

**搜字：量測開關 自己印一行 補齊清單**

**① 會自己印一行的，只有三個**
```
`OK arm OK_NO_LUT=1: ColorGradingLUT not applied`     （`KKPreviewActor.cpp:13887`）
`OK arm OK_NO_BLOOM=1: StudioPP BloomIntensity=0`     （`:13912`）
`OK arm OK_ARM_AMBSHADOW=…` ／ `OK_ARM_AMBSHADOW_POISON=1`
（另有一處是那個格式本身的註解：`OK arm NAME=VALUE`）
```

**② 而這幾個是**真的渲染臂**，而它們**一聲都沒有****
```
`OK_EYE_SORT_REVERSE`   讀 1 處 ／ 同行 UE_LOG **0**   ⇐ **我今晚自己用過它**（鞏膜的 depth-only 閘）
`OK_RUNTIME_HIDE_PART`  讀 1 處 ／ **0**
`OK_CPU_SKIN`           讀 18 處 ／ **0**
`OK_UNITY_DEPTH_TEST`   讀 3 處 ／ **0**
`OK_RAW_CARD`           讀 3 處 ／ **0**
`OK_NO_CLOTHING_WARM`   讀 3 處 ／ **0**
`OK_SHARED_DUMP`        讀 4 處 ／ 4（**但它是一支 dump**：它印東西是它的用途，不是一句宣告）
```
⇒ **⇒ 所以那是一個**補齊**：三個已經有了，而至少六個沒有。**

**③ 而它的代價寫清楚**
```
**一個不出聲的臂，它的 `關掉了什麼=` 條目**沒有辦法從那一趟自己的 log 驗證****
⇒ **⇒ 只能事後去 grep，而 grep 只證明「碼裡有那條路」，不證明「這一趟走了那條路」**
⇒ **⇒ 而今晚那個 LUT 的嫌疑就是靠**那一趟自己印的那一行**當場死掉的**
```
⇒ **具名待辦（不急）**：**下一次動到上面那六個的任何一個時，順手加一行 `OK arm <NAME>=<VALUE>: <它做了什麼>`。**
⇒ **搜字 `量測開關 補齊 OK arm 具名待辦`。**

## 虹膜 HSV：**一個陰性，與它的例外**（2026-12-13）

**搜字：虹膜 HSV 陰性 早退條件有多寬**

```
**陰性**：`EyeIrisHsv` 預設 **(0,1,1)**（`KKPreviewActor.h:458`），只有 H 場景改它
       而 `KKTextureRuntime.cpp:229` 有精確的恆等早退 ⇒ **讀卡器裡那張貼圖原樣返回**
**例外**：那個早退要 **`!Marks.Any()`**
       ⇒ **一張有瞳孔標記的卡，即使 HSV 恆等，也會走進 `ok_iris_recolor` 重寫整張虹膜**
```
⇒ **⇒ 而這是今晚那個形狀的**第三次****：
**一個「有早退所以不動」的結論，它的強度等於**那個早退條件有多寬****。
⇒ 前兩次：`_Cutoff` 宣告了而沒有被讀；`_exppower` 乘以 0。
⇒ **⇒ 所以寫這種陰性時，要把**早退的條件**抄在旁邊**，而不是只寫「它早退了」。

## 候選④量了：**那個 LUT 不是「我們少了一個抬升」，它在**削頂****（2026-12-13）

**搜字：LUT 臂 產品預設 削頂 白點 38% 83%**

**① 怎麼跑的（產品預設 vs 臂，同卡 c12、同相機 445.8308、同裁切 673×929）**
```
**A 趟**：**完全不帶環境變數** ＝ **產品預設**（LUT 開、bloom 開）
**B 趟**：只帶 `OK_NO_LUT=1`（LUT 關、bloom 開）
**閘②**：B 趟 log 有 `OK arm OK_NO_LUT=1: ColorGradingLUT not applied`；
        A 趟**既沒有那一行、也沒有 `OK default KKS saturation LUT missing`**
        ⇒ **⇒ 它走了套用那一支**（**套用成功時一行都不印** —— 那正是昨天那張補齊清單的一個實例）
```

**② 讀數 —— 而它不是一個溫和的飽和重映射**
```
                     **LUT 開（產品）**      **LUT 關（臂）**
大腿純皮膚 mean        **194.8**             191.3        ⇒ **+3.5**
   而**白點（≥250）佔比**   **38.1%**             0.1%     ⇒ **⇒ 它把那塊皮膚削到頂**
眼睛那一帶 mean        **234.7**             215.8        ⇒ **+18.9**
   而**白點佔比**          **83.2%**             0.1%     ⇒ **⇒ 那一帶幾乎整片是 250+**
整張：mean 3.18
```
⇒ **⇒ **候選④死，而且是反方向死的****：
**它不是「我們少了那個分級所以偏暗 8.5」** ——
**⇒ 那個分級一加上去，我們**比參考還亮，而且在削頂**。**

**③ 而那把那一格整個重新定位（這是比上面更要緊的一句）**
```
**那個「−8.5」只在**bloom 關 ＋ LUT 關**那組設定裡成立** —— **而那不是產品**
**產品**（bloom 開、LUT 開）的皮膚是 **194.8**，而 B 線說參考 ≈ 我們 LUT 關的 **191.3**
⇒ **⇒ **產品的皮膚比參考亮約 3.5，而那一塊有 38% 被削到白****
⇒ **⇒ 所以那一格的名字不該是「我們的皮膚偏暗約 8.5」**
⇒ **⇒ 它該是：**①量測用的那組設定與產品差很遠 ②產品在削頂****
```
⇒ **而三個項各自的量現在都有了**：bloom **+8.5**、LUT **+3.5（帶削頂）**、
**而 B 線的參考 ≈ 我們「兩個都關」再加 8.5** —— **三者要一起看，不能單獨關掉任何一個。**

**④ 一個順便拿到的、答掉舊限定的東西**
```
這一趟 LUT 關的讀數：大腿 **191.3**、眼睛那一帶 **215.8**
而四十分鐘前那個 bloom-on 趟（也是 `OK_NO_LUT=1`、bloom 開）：**191.3** 與 **215.8**
⇒ **⇒ **兩個不同的行程，同一個框，逐位到 0.1 相同****
⇒ **⇒ 所以 bloom 那一輪寫的「跨趟噪聲底沒量」這個限定，**對這兩個框已經答掉了****
```

**⑤ 而這一趟抓到兩個新的量測陷阱，而第二個要改我自己昨天的一句話**
```
**①開卡後的**第一張**擷取，裁切與後面每一張都不同**
   第一張 **673×881（y=119）**，第二張起 **673×929（y=71）** —— **兩趟都複現**
   ⇒ **⇒ 用分數框去量時，第一張指到的**不是同一塊內容****⇒ **⇒ **開卡後第一張一律丟掉**
**②她會眨眼，而眨眼就落在眼睛那個框裡**
   這一趟的趟內噪聲底：**mean 0.13、最差 8×8 tile 98.3，而它在 (256,48)** —— **正是眼睛那一帶**
   （bloom 那一輪的 0.03／0.8 是**兩張剛好都沒眨眼**）
   ⇒ **⇒ 所以昨天那句「**眼睛比皮膚多降 2.7**」**沒有被證實****
   ⇒ **⇒ 而 bloom 的結論**不受影響**：它靠的是皮膚那個 −8.5，而皮膚那一塊不眨眼**
```

**⑥ 那一格的登記（名字按上面③改過）**
```
**名字**：**「量測用的那組設定與產品差很遠，而產品在削頂」**
**影響面**：**全身所有不發光的表面，所有卡**
**三個項**：bloom **+8.5**（實測）／LUT **+3.5 且削頂**（實測）／參考那一側 **沒有 bloom**（讀碼）
**驗收**：**產品設定下**，皮膚回到 ≤1 **且那一塊不再有 38% 的白點**
**未答**：**B 線比的是 `.shot-<view>.png` 還是 `.graded.png`**（搜字 `參考探針 哪一張 graded 具名未答`）
```

## 那六個臂分級了，而**其中一個根本不是臂**（2026-12-13）

**搜字：六個臂 證據等級 OK_RAW_CARD 不是臂**

**① 先更正我自己昨天那張清單：`OK_RAW_CARD` 不該在裡面**
```
它只出現在 **`.spec.cpp`**：`KKCardImporterEditor.spec.cpp:42`、`KKCardSource.spec.cpp:14`／`:28`
⇒ **⇒ 它是**一支測試的輸入**（要測哪張卡），**不是一個渲染臂****
⇒ **⇒ 所以昨天那句「七個渲染臂裡六個一聲不吭」要改成**「六個裡五個」****
```

**② 而其餘五個各自的證據形式**
```
**`OK_RUNTIME_HIDE_PART`**（`OKCrowdRuntimeScene.cpp:860`）
   把 `__OK_RuntimeRevealOverride` 設成 0 ⇒ **那個部件不見了** ⇒ **⇒ 天生就有**③畫面差****⇒ **安全**
**`OK_EYE_SORT_REVERSE`**（`KKPreviewActor.cpp:6286`）
   改眼睛的排序 ⇒ **②讀回**（B 線那個 **眼白 102／虹膜 101 對 101／102**）⇒ **安全**
   **但**：它是 `static const bool` ⇒ **第一次讀就latch住** ⇒ **啟動後再設沒有用**
**`OK_UNITY_DEPTH_TEST`**（三處，都是 `static const bool bOff = … == TEXT("0")`）
   **沒有任何證據形式** ＋ 兩個陷阱：**①也是 latch 住的 ②只認 `"0"`**
   ⇒ **⇒ 設成 `1` 想「打開」的話，**什麼都不會發生，而且不會有人告訴你****
**`OK_NO_CLOTHING_WARM`**（三處）⇒ **沒有任何證據形式**（它省掉暖身，效果在時間上）
**`OK_CPU_SKIN`**（`KKSkeletalBuilder.cpp:128` 決定走不走 GPU 蒙皮）
   **沒有宣告**，而且有一個更麻煩的：**我們自己的碼會去設它**
   （`KKExactSkinning.cpp:70` `SetEnvironmentVar("OK_CPU_SKIN","1")`，用完再還原）
   ⇒ **⇒ 所以「這個變數現在是 1」**不代表是人設的****
```

**③ 而「今晚用過沒有」這一問，在我這一側**答不出來**，而那正是重點**
```
今天 E 樹的 CardReader log 裡，五個名字**各出現 0 次**
⇒ **⇒ 但環境變數**本來就不會進 log**** ⇒ **⇒ 所以那個 0 **什麼都不證明**
⇒ **⇒ **「這一趟有沒有設過它」在現有紀錄裡是答不出來的****
⇒ **⇒ 而那正是那一行宣告要解決的事**：它把一個**答不出來**的問題變成**一個 grep**。
（B 線在 F 樹，她那一側的 log 我看不到，所以她用過哪幾個要她自己答。）
```

**④ 判讀（對照預先寫下的三格）**
```
**「六個全都有某種活證據」** ⇒ **不是**：只有兩個有（一個天生③、一個靠 B 線報的②）
**「有一個今晚用過而完全沒有證據」** ⇒ **答不出來**（見③）
⇒ **⇒ 所以那張待辦**不降級也不升級**，而它的理由換了**：
   **不是「補一行比較方便」，是**那三個（深度測試／暖身／CPU 蒙皮）目前無從驗證****
```

## 那個「恆等重寫」怎麼量 —— 而讀碼已經把它**定界**了（2026-12-13）

**搜字：recolor_iris 恆等 定界 正負一 marks 才是大的那個**

**① 那個比較做得到，而且不必開遊戲**
```
`ok_iris_recolor`（`ffi.rs:3895`）只是薄薄一層，底下是
**`texture_bake::recolor_iris(px, hue, saturation, value)`** —— **一支普通的 Rust 函式**
而 `texture_bake.rs` 本來就有 `#[cfg(test)]` 測試（`:352`）
⇒ **⇒ 所以那個逐 byte 比就是一個單元測試**：造一塊 BGRA、複製一份、
   以 `(0.0, 1.0, 1.0)` 跑一次、比兩塊 ⇒ **不需要遊戲、不需要貼圖檔。**
```

**② 而讀碼已經先把答案定在一個很窄的範圍裡**
```
**沒有恆等早退** ⇒ **那條路在恆等參數下照樣整張跑一遍**
而它做的是 **BGR → HSV → BGR 的來回**，最後 `(channel*255.).round()`
   `s = span/top`、`v = top` ⇒ `c = v*s = top*(span/top)` —— **浮點上不恰好等於 span**
   而中間那個通道是用 `x = c*(1-|h%2-1|)` **重建**出來的
⇒ **⇒ 所以它**數學上是恆等、實作上是一個帶四捨五入的來回****
⇒ **⇒ **差異的上界是每個通道 ±1，而且只發生在落在 .5 邊界附近的那些像素****
⇒ **⇒ 所以**這個機制產生不了 +30****（這是從碼本身推出的算術上界，不是一個幅度模型）
而 alpha 沒被碰：`p.iter_mut().zip(三個通道)` ⇒ **zip 在第三個就停**
```

**③ 而真正大的那個不是重寫，是**標記本身****
```
同一個分支裡，`Marks.Shape[I].X > 0` 時還會叫 **`ok_iris_mark`**
而那支（`texture_bake.rs:237` `mark_iris`）**在虹膜中間畫一個形狀**
   （1 圓、2 貓瞳、3 菱、4 心、5 星），帶自己的顏色與不透明度
⇒ **⇒ 那是一個**真的、很大的**改動，而且是刻意的功能**
⇒ **⇒ 所以若 A 線那張表命中（c07 沒標記、超出高的那幾張有），
   **要查的是 `mark_iris` 畫了什麼，不是那個 ±1 的來回****
```

## 交付：**發布版把一到兩成半的畫面削到白**（2026-12-13）

**搜字：削頂 交付 四張卡 白點佔比 LUT 誰選的**

**① 四張卡，產品預設，同一個框（`[0.2,0.05,0.8,0.95]`，含一些灰背景 ⇒ 這是**下界**）**
```
              **mean**    **白點（≥250）佔比**
**c01**        182.8      **10.1%**
**c03**        158.2      **13.9%**
**c08**        176.6      **25.3%**
**c12**        181.1      **23.1%**
⇒ **⇒ **它是普遍的，不是 c12 特有的****，而範圍是**一成到兩成半**
```

**② 而那個 LUT 的那一份（c12 上開／關同一個框）**
```
**LUT 開（產品）**：mean **181.1**，白點 **23.1%**
**LUT 關（臂）**  ：mean **179.9**，白點 **7.6%**
⇒ **⇒ **mean 只動 +1.2，而被削到白的面積變成三倍****
⇒ **⇒ 而那正是飽和的特徵：**平均數看不見它**，因為削頂把上面壓平了**
⇒ **⇒ 而**關掉 LUT 仍有 7.6%**** ⇒ **⇒ 所以削頂**不是 LUT 一個人造成的**，LUT 讓它大約三倍
```
⇒ **而上一節那兩個 38%／83% 是**手挑的小塊**（大腿一塊、眼睛一帶），
整張圖的數字是 10–25%** —— 兩種都報，不要互相代換。

**③ 而「那個 LUT 是誰選的」有答案了，而它和 bloom **正好相反****
```
**它是我們自己產生的**：`Tools/ok-extract/src/saturation_lut.rs`，
   從 KKS **BetterColorPicker 的反濾鏡**算出來（`KKPreviewActor.cpp:13876-13882` 的註解）
**而 ERROR_LOG 早就記著三件**：
   `:1311` **「原作 CharaStudio 的 display LUT 是 blend 0，等於沒有套。」**
          ⇒ **⇒ **我們套了一張原作那一側沒有套的東西****
   `:1323` **「這個 LUT 是刻意的全域外觀…拿掉會改變所有卡的顏色，**交協調者決定**。」**
          ⇒ **⇒ **那個決定到今天還沒有做****
   `:1279` Studio 調色後的顏色對這張 LUT：12288 個通道平均差 0.87、p95 3、最大 15
   而提交 `6c86d35c0`：**「LUT 開的正控**全部偏離**⇒ 彩度那一族在 D1 基底上關掉」**
          ⇒ **⇒ **「LUT 開會讓正控偏離」這件事已經被量到過一次****
```
⇒ **⇒ 所以 bloom 那一句（「Nobody chose the reader's bloom」）在這裡**不適用****：
**這一張是有人刻意選的、已經被標記過、而且決定權已經交出去了而沒有收回來。**

**④ 而那一格的推論有一步沒有支撐，標成具名未答**
```
我寫過：產品皮膚 194.8，而**參考 ≈ 我們 LUT 關的 191.3**
**而沒有人量過參考那一側的**大腿**** —— 那個 191.3 是從
   「B 線在 **c12 的臉頰／下巴**（中間調）上量到兩側差 ≤0.7」外推過來的
⇒ **⇒ 改寫成：**「若那個 ≤0.7 能從臉頰外推到大腿，則產品比參考亮約 3.5」****
⇒ **⇒ 搜字 `參考那側的大腿 luma 具名未答`** —— 要答它只需要**原作那一側的大腿 luma 一個讀數**。
```

## 瞳孔標記那條線**整條是死的** —— 而一次窮舉就夠（2026-12-13）

**搜字：瞳孔標記 整條死 SetPupilMarks 只有兩個呼叫者**

**① 窮舉**
```
`SetPupilMarks` 全樹只有**兩個**呼叫者，而**兩個都在 H 場景**：
   `OKHScene.cpp:2946`（設）與 `:2987`（還原成預設）
而 `FOKIrisMarks` 的預設是 `Shape[i] = (0,0,0,0)`，而 `Any()` 是 `Shape[0].X>0 || Shape[1].X>0`
⇒ **⇒ **讀卡器裡 `EyePupilMarks` 永遠是預設 ⇒ `Marks.Any()` 永遠是 false****
⇒ **⇒ 那個恆等早退**永遠會觸發** ⇒ **⇒ 虹膜貼圖原樣返回**
⇒ **⇒ **`ok_iris_recolor` 與 `ok_iris_mark` 在一次普通開卡裡**一次都不會跑******
```
⇒ **⇒ 所以昨天那個具名缺口（搜字 `虹膜 瞳孔標記 恆等重寫 具名未答`）**答掉了**：
**它在讀卡器裡不可能發生。** 而 A 線那張表的預先判讀是**「十二張全無 ⇒ 這條線死」**，
⇒ **⇒ 而答案現在不必等那張表：**窮舉呼叫者就夠了****。

**② 而那個標記若哪天要量（H 場景），方法先寫著：不必跑**
```
`mark_iris`（`texture_bake.rs:237-262`）：**4×4 取樣一個像素**，
   `keep = 1 − hits/16 × opacity`，`c = c*keep + mark*(1−keep)`
⇒ **⇒ 所以它的貢獻可以**直接算**：面積由 `across × down` 與形狀決定、
   顏色由 `Colour[i]` 決定、混合比由 `opacity` 決定**
⇒ **⇒ 而那是一個**從碼的算術推出來的上界**，和那個 ±1 同一類 ⇒ 不需要畫與不畫兩趟。**
```

## 那三個開關的具名缺陷 —— 而**第一個要更正我自己**（2026-12-13）

**搜字：開關陷阱 設成 0 反而打開 只認 0 自己設自己**

**① 更正：`OK_EYE_SORT_REVERSE` 的 `static const` **不是陷阱，是刻意的****
```
`KKPreviewActor.cpp:6282-6285` 的註解自己寫著：
   「**An environment variable rather than a cvar because the priority is set while the parts are built,
     before a console command could run; read once per process.**」
⇒ **⇒ 它用環境變數**正是因為**那個值在部件建好之前就要定** ⇒ **⇒ latch 是設計，不是意外**
⇒ **⇒ 所以那道 depth-only 閘**不受威脅**，只要它是**在開第一張卡之前**設的
   （`reader_launch` 的 `env` 由構造上就在行程啟動前設好）
```
⇒ **而那個開關真正的陷阱是另一個，而它更惡劣**：
```
`!FPlatformMisc::GetEnvironmentVariable(…).IsEmpty()`
⇒ **⇒ **任何非空值都會打開它**** ⇒ **⇒ **把它設成 `0` 想關掉，結果是打開****
```

**② `OK_UNITY_DEPTH_TEST`：只認 `"0"`，而且不出聲**
```
三處都是 `… == TEXT("0")` ⇒ **設成 `1` 想「打開」，什麼都不會發生**
⇒ **⇒ 而它**不會告訴你它不認得那個值****⇒ **⇒ 它該在讀到不認得的值時印一行警告**
```

**③ `OK_CPU_SKIN`：我們自己的碼會去設它**
```
`KKExactSkinning.cpp:70` `SetEnvironmentVar("OK_CPU_SKIN","1")`（用完還原）
⇒ **⇒ **「它現在是 1」不代表是人設的****
⇒ **⇒ 那是條件欄最壞的一種：**一個看起來是我設的條件，其實是產品設的****
```
⇒ **而這三個的共同形狀**：**它們都不會在**用錯的時候**告訴你** ——
**⇒ 而「那一行宣告」要寫的正是這個：**不只「我被設了」，還有「我拿它當什麼值用」**。**

## 我那塊「大腿純皮膚」**不是純皮膚** —— 而換上乾淨的之後，結論更重（2026-12-13）

**搜字：基準 SD 42 不乾淨 乾淨框 312 524 產品把皮膚變成白**

**① 先認錯：那個框的 SD 是 **42–49****
```
我一直用的 `[0.37,0.62,0.41,0.68]`（673×929 ⇒ **x 249–275、y 576–631**）：
   LUT 關：mean 190.09、**SD 42.09**、min **40**、max **251**
   LUT 開：mean 193.30、**SD 48.87**、min **28**、max **255**
⇒ **⇒ 它跨過了腿的邊緣與兩腿之間的背景** ⇒ **⇒ **它不是皮膚，是一個混合****
⇒ **⇒ 而我拿一個 SD 42 的框去談一個 **+3.5** 的差** ⇒ **⇒ **那個框什麼都界定不了****
⇒ **⇒ 所以 **191.3／194.8 這兩個數作廢**，而由它們算出來的差也作廢。**
（眼睛那一帶同樣：**SD 49–54** ⇒ 它本來就含眼線、鞏膜與虹膜，不是一塊基準。）
```

**② 而乾淨的基準是用**掃**的，不是用手畫的**
```
掃法：16×16、步進 4–6、留下 **SD<4 ＋ `r−b≥12`（排除灰背景）＋ max<250（排除已削頂）**
⇒ **⇒ 選定 **x 312–327、y 524–539**（大腿上段），**SD 0.04****
```

**③ 而那塊乾淨的框上，三個設定的讀數**
```
                               **mean**    **rgb**              **SD**
**bloom 關、LUT 關**            238.40     (254, 233, 225)      0.14
**bloom 開、LUT 關**（B 線的設定） **244.28**     **(255, 241, 233)**      0.04
**bloom 開、LUT 開**（**產品**）    **254.00**     **(254, 254, 254)**      **0.00**
```
⇒ **⇒ 三件，而第二件比第一件重**：
```
**①bloom 在這塊乾淨皮膚上的貢獻是 **+5.88**（不是我先前說的 8.5 —— 那是髒框算的）
**②**產品把這塊皮膚變成 (254,254,254)** —— **顏色整個沒了**，而不只是「亮了一點」
**③而**不開 LUT，R 就已經是 254–255**** ⇒ **⇒ **削頂在我們的著色裡就開始了**，
   **LUT 只是把 G 與 B 也推上去，把它變成白****
```

**④ 而一個順便量到的、更難看的事實**
```
掃「**中間調**皮膚」（mean 90–200、SD<4、`r−b≥12`）在腿部（y 500–810）：**0 個框**
而掃「亮且均勻」（150–245、SD<3）在腿部：**381 個，全部在 244.28**
⇒ **⇒ **c12 的腿上沒有中間調，整條腿是一塊平的 244 高光****
⇒ **⇒ 所以中間調的跨側比較**只能在臉上做**（而那正是 B 線用臉頰的理由）
```

**⑤ 而這不動 bloom 那個結論，理由要說清楚**
```
殺掉 bloom 的是那個**範圍論證**（threshold −1 ＝ 沒有門檻 ⇒ 作用在每一個像素，
   而那三塊中間調臉頰沒被抬）—— **那條論證從來沒有用到我這些框**
⇒ **⇒ 所以 **bloom 的結論不受影響**，而作廢的是我給它配的那幾個數字。**
```

**⑥ 給 B 線的四件（她要的）**
```
**卡**：`Content/CharacterCards/CrowdAPNG/C012.png`
**視角**：讀卡器預設正面全身，perspective，**distance 445.8308、pitch 0、yaw 0**，
      focus (−0.0003, −24.4586, 80.9099)；擷取 **673×929**（裁切跟著人物邊界）
**框**：**x 312–327、y 524–539**（16×16，畫面上右側大腿上段）
**SD**：**0.04**（我們這一側，bloom 開／LUT 關）
**影像**：`E:/OpenKoikatsu/Saved/Screenshots/lut_off_c12.png`（B 線設定）
      與 `E:/OpenKoikatsu/Saved/Screenshots/lut_on_c12.png`（產品）
**而兩個警告**：**①這塊是**高光**，不是中間調 ②**不開 LUT，R 就已經在 254–255****
```

## `BlendAmount == 0` ＝ **全額套用** —— 而那推翻一個前提（2026-12-13）

**搜字：BlendAmount 0 全額套用 ValidateLutDimensions null true**

```
`ValidateLutDimensions(null)` **回 true**（`:722-737`）⇒ 沒有 blend LUT 時 `flag` 仍真
⇒ `num2 = (!num || !flag) | flag2` **為 false** ⇒ **不走 `materialProcessOnly`**
⇒ `flag3 = BlendAmount != 0 || blending` **為 false** ⇒ 材質是 **`materialBase`** ＝ **套用 LUT 的那一支**
⇒ 而 `:329-332`：blend 完成時把 `BlendAmount` **重設為 0**，而那時新 LUT 正是全額生效的那一張
⇒ **⇒ **0 ＝ 完全使用 base LUT****
```
⇒ **⇒ 細節已寫進 `ERROR_LOG` 264-260，並更正該檔 `:1311`。**
⇒ **⇒ 而連帶：「量測一律 `OK_NO_LUT=1`」**不能以「對齊原作」為理由****
——若原作是分級的，關掉我們的 LUT 是**拉開**，不是對齊。**那個協定要重新論證。**

## 我那個 bloom 臂改了什麼（給 B 線）（2026-12-13）

**搜字：bloom 臂 方法 StudioPP bOverride_BloomIntensity**

```
**物件**：`APostProcessVolume`，由讀卡器自己 spawn（`KKPreviewActor.cpp:13867-13875`），
       tag `OKStudioPP`／`OKStudioPostProcess`，**`bUnbound = true`、`Priority = 100`、`BlendWeight = 1`**
**欄位**：**`Settings.bOverride_BloomIntensity = true;` 然後 `Settings.BloomIntensity = 0.f;`**（`:13909-13911`）
       —— **override 那一位有設**（沒設的話那個賦值會被引擎忽略）
**時機**：**場景建好、擷取之前**，在那個 volume 剛 spawn 完的同一段裡
**怎麼確認它生效**：那一趟的 log 有 **`OK arm OK_NO_BLOOM=1: StudioPP BloomIntensity=0`**（形式①：那條路被走到）
**擷取路徑**：讀卡器的 `screenshot` 動作 ⇒ 視口（`FScreenshotRequest`，`:14131`）
**沒關掉的**：bloom 的其他參數（threshold 等）、其他 volume ——
       但這個 volume 是 `bUnbound` ＋ Priority 100，所以它在那個視圖上勝出
```
⇒ **⇒ 而兩個方法的差別在**作用點****：
**`BloomIntensity = 0` 是**後處理設定**（走 volume 的優先級合成）；
`ShowFlag.Bloom 0` 是**渲染器的 show flag**（走那個 view 的旗標）** ——
⇒ **⇒ 兩者都「關掉 bloom」，但**一個經過 volume 合成，一個不經過****
⇒ **⇒ 而要分辨「貢獻≈0」與「旗標沒到擷取路徑」，**需要一個陽性對照****：
**`OK_NO_BLOOM` 有一行 log，而 `ShowFlag.Bloom 0` 沒有** ⇒ **⇒ 所以用前者比較容易自證。**

## 兩個 bloom 方法**到 0.01 一致** —— 所以差一個量級的原因**不在方法**（2026-12-13）

**搜字：兩方法 同框 0.01 一致 bloom 不是方法問題**

**① 設計（同一趟、同一張卡、同一個框、同一個行程）**
```
c12、讀卡器預設正面全身（distance 445.8308）、`OK_NO_LUT=1`、擷取 673×929
乾淨皮膚框 **x 312–327、y 524–539**（SD 0.04 的那一塊）
**步驟**：拍（bloom 開）→ 主控台 `ShowFlag.Bloom 0` → 拍 → `ShowFlag.Tonemapper 0` → 拍
```

**② 讀數**
```
                                        **mean**     **SD**
bloom 開（這一趟）                       **244.28**    0.04
**`ShowFlag.Bloom 0`（這一趟）**            **238.41**    0.14
**`OK_NO_BLOOM=1`（四十分鐘前，另一個行程）**  **238.40**    0.14
bloom 開（四十分鐘前）                    **244.28**    0.04
`ShowFlag.Tonemapper 0`（再疊上去）        237.67       0.00
```
⇒ **⇒ **兩個方法到 0.01 一致**（−5.87 對 −5.88）** ——
**`ShowFlag.Bloom 0`（渲染器的 show flag）與 `BloomIntensity = 0`（後處理設定）
在這條擷取路徑上**做同一件事****。

**③ 判讀**
```
**①bloom 在這塊乾淨皮膚上真的貢獻 **≈5.9****（兩個獨立機制給同一個數）
**②兩個獨立機制一致，本身就是**兩邊都到達了擷取路徑**的陽性對照** ——
   **⇒ 比我另外下的 `ShowFlag.Tonemapper 0`（只動了 0.74）**強得多****
**③⇒ 所以 F 樹那邊「整張圖只有 20 px 變化 >4」**不是方法失效****
   ⇒ **⇒ 差別在**量了什麼**（取景、區域、擷取路徑），不在**怎麼關掉的****
```
⇒ **⇒ 而這一句要留給下一個人**：**在這個全身取景的大腿高光上，bloom 值 5.9；
而在臉部取景的額頭／臉頰／鼻上，F 樹量到 ≈0** ——
**⇒ 那兩件可以同時為真，而要解釋它需要的是**取景與區域的差**，不是「誰的旗標沒生效」。**

**④ 順帶：跨行程再一次逐值相同**
```
`bloom_on_c12`（四十分鐘前）**244.28／SD 0.04** 對 `sf_base`（這一趟）**244.28／SD 0.04**
`bloom_off_c12` **238.40／0.14** 對 `sf_bloom0` **238.41／0.14**
⇒ **⇒ 這是**第三次**跨行程逐值相同** ⇒ **⇒ 那個「跨趟噪聲底沒量」的限定在這個框上已經不成立。**
```

## 兩條曲線疊起來了：**我們那張 LUT 在兩端都走錯**（2026-12-13）

**搜字：兩條曲線 定案 去飽和成白 LUT 方向錯**

**① 對齊先過**
```
`lut_off_c12.png` → `lut_on_c12.png`（同一個裁切 673×929），眨眼那一帶（y 28–62）整段排除
每個 off luma 一個桶，取 on luma 的中位數與 IQR
⇒ **樣本 ≥200 的 off 值有 **80** 個，其中 IQR>8 的有 **0** 個**
⇒ **⇒ off→on 是一個**函數** ⇒ **兩張逐像素對齊，而且它確實是一張查表****
```

**② 兩條曲線（我們 vs B 線量的原作）**
```
  **off**    **我們**    **原作**      **差**
  130     128.0     **87.7**     原作 **−42**，我們 **−2**
  150     148.0     **123.0**    原作 **−27**，我們 **−2**
  170     169.0     **143.0**    原作 **−27**，我們 **−1**
  200     **208.0**     193.0     原作 **−7**， 我們 **+8**
  240     **253.0**     241.3     原作 **+1.3**，我們 **+13**
  244     **254.0**      —       （22,541 個像素，**全部變成 254**）
```
⇒ **⇒ **兩端都相反****：
**中間調 —— 原作壓暗 27–42，我們幾乎不動（1–2）**
**高光 —— 原作幾乎不動，我們抬 8–13，而 244 整個推成 254**

**③ 而逐通道說出機制**
```
  **in**    **R out**   **G out**   **B out**
  200     **194**     **220**     **225**
  220     **218**     **246**     **246**
  233     **218**     **252**     **254**
  241     **235**     **254**     254
⇒ **⇒ **G 與 B 被大幅抬起，而 R 被壓下來****
⇒ **⇒ 三個通道一起收斂到白 ⇒ **那是去飽和**，不是加飽和**
⇒ **⇒ 而乾淨框上看得最清楚**：(255,241,233) → (254,254,254)，**R −1、G +13、B +21**
```
⇒ **⇒ 那張檔名寫著 `SaturationLUT` 的表，**實際作用是把高光去飽和成白****
⇒ **⇒ 而它是從 BetterColorPicker 的**反濾鏡**算出來的 ⇒ **一個反濾鏡拿來正著用，正好就是這個形狀**。

**④ 判讀：預先寫下的五格裡**同時命中兩格****
```
**「兩條曲線方向相反（原作壓暗、我們抬亮）」** ⇒ **命中** ⇒ **⇒ 修法是**換成原作那條曲線**
**「我們那條在高端把值推出 255（而原作沒有）」** ⇒ **命中** ⇒ **⇒ **削頂的直接成因在曲線上看得見**
⇒ **⇒ 而兩格都指向**技術問題**，不是美學問題** ⇒ **⇒ **那個待決項不必上使用者的桌****
```

## 兩筆交付（修法不同，不合成一筆）（2026-12-13）

**搜字：交付 純白皮膚 R 通道著色裡就飽和**

**第一筆：發布版把受光皮膚變成純白 (254,254,254)**
```
**範圍**：所有卡（四張量過的白點佔比 10.1%／13.9%／25.3%／23.1%，含背景 ⇒ **下界**）
**證據**：乾淨框 x 312–327、y 524–539 在產品下 **mean 254.00、SD 0.00、rgb (254,254,254)**
**成因**：上面③那條曲線（已定位）
**修法**：換成原作那條曲線，或至少在高端留 headroom
**驗收**：**該變的＝白點佔比掉到接近 LUT 關的那個底（7.6%）；該不變的＝中低調逐像素接近**
```

**第二筆：我們的著色在受光處 R 通道已經飽和（254–255），在任何後處理之前**
```
**證據**：**bloom 關、LUT 關**時那個框是 **(254, 233, 225)** —— **R 已經在 254**
**而它的代價**：**我們量測協定下的讀數，在亮處本來就已經飽和** ⇒ **亮處的跨側比較在我們這側天生不靈敏**
**要查**：光照太強／皮膚 albedo 太亮／某個加法項（ambient、rim、specular）？
**而一句要先寫下**：**可能與下面那個遮蔽項那一格**同源** —— 少一個遮蔽項 ⇒ 整張臉偏亮 ⇒ 亮處更容易撞 254
        ⇒ **⇒ 待那一格定案後重看這一筆**
```

## 遮蔽那一格：**成因找到了，而它是版控 ini 的一行**（2026-12-13）

**搜字：EnableShadows False 遮蔽成因 OK_ARM_AMBSHADOW 死臂**

**① 那一行**
```
`Config/DefaultGame.ini:17` **`EnableShadows=False`**
而碼裡的預設是 **true**（`KKRuntimeDisplayProfile.cpp:14`：`bool Enabled=true; GConfig->GetBool(…)`）
⇒ **⇒ **ini 把它覆寫成 False，而讀卡器每一次執行都在那個狀態下****
```

**② 而它無條件關掉兩個東西**
```
`KKRuntimeSharedMaterial.cpp:430`
   `if(!Scene.EnableShadows && Recipe != KoikanoSkin) V.A = 1;`
   ⇒ **`_ambientshadowG` 的 alpha 被**強制成 1****（除 KoikanoSkin）⇒ **自陰影那一項被中和**
`KKRuntimeSharedMaterial.cpp:480`
   `if(!Scene.EnableShadows && OKNameIs(U.Name, "_ShadowColor"))` ⇒ **`_ShadowColor` 被換成白**
   而同一段的註解記著：**Rust 交付 0.830,0.866,0.941（與原作逐位元相同），讀卡器顯示 1,1,1**
```
⇒ **⇒ **我們是在「角色自陰影被拿掉」的狀態下跑的，而那是產品的實際行為，不是一個診斷開關。****

**③ 而它對上 B 線那四個表面，一個符號都不必調**
```
**額頭**（完全不被遮）  兩側 **0.0** ⇒ 沒有自陰影要算 ⇒ **吻合**
**臉頰**（幾乎不被遮）  **≤0.7**    ⇒ 同上
**脖子**（被下巴遮）    **+34／+55** ⇒ 原作把下巴的影子投上去，我們沒有
**虹膜**（在眼窩裡）    **+25～+65** ⇒ 遮得最深，差最大；而**中段達峰**正是眼窩最深處
⇒ **⇒ 而「常數底 ＋ 隨卡變」兩份它都供應得出**：
   **「虹膜在眼窩裡」每張卡都一樣**（常數）／**遮蔽的量隨臉型眼型髮型而變**（隨卡）
```

**④ 而我要更正我自己：我當初排除 `_ambientshadowG`，排除的是**它的顏色****
```
我核過的是 **`Scene.Ambient` 的 RGB 常數**（對反編譯**一字不差**，見本檔「而那個 ambient 常數…」一節）
⇒ **⇒ 而我把「那個值是對的」寫成了「那一層排除」**
⇒ **⇒ 而**同一行**往後三個 token 就是 `V.A = 1`** ⇒ **⇒ **顏色是對的，而那一項被關掉了****
⇒ **⇒ 那是今晚那個形狀的第四次**：**宣告了而沒有被讀／乘以 0／有早退／**值對而項被關掉****
```

**⑤ 而 `OK_ARM_AMBSHADOW` 在這個狀態下是**死臂****
```
`:444` `if(bArmStudio && Scene.EnableShadows){…}`
⇒ **⇒ 它**被 `Scene.EnableShadows` 擋著**，而那個值是 false** ⇒ **⇒ 設了也不會發生任何事**
⇒ **⇒ 所以不要為這一格跑它**（它答的是另一個問題：shadows 開著時該餵哪一個全域）
```

**⑥ 而真正的臂有了，而且**不改碼、不改設定、不落盤****
```
`Scene.EnableShadows` 來自 `GConfig->GetBool("OpenKoikatsu.CharacterDisplay", "EnableShadows", …, GGameIni)`
⇒ **⇒ UE 的命令列覆寫可以在**不動任何檔案**的情況下翻它**：
   **`-ini:Game:[OpenKoikatsu.CharacterDisplay]:EnableShadows=True`**
⇒ **⇒ `reader_launch` 的 `extra` 就能帶它** ⇒ **⇒ 而那一趟結束，什麼都沒有留下**
**驗收兩欄**：**該變的＝脖子與虹膜往原作移動**；**該不變的＝額頭與臉頰不動**（它們本來就不被遮）
```

## 遮蔽那個臂跑了：**機制成立、幅度很大，而臉上那一半要她的取景**（2026-12-13）

**搜字：EnableShadows 臂 225 對 0 髮 −44.6 臉上的框不乾淨**

**① 兩邊都有活證據（而這是那個臂最乾淨的地方）**
```
兩趟都帶 `OK_NO_LUT=1` ＋ **`OK_SHADOWCOLOR_RULE=1`**，c01，同一個裁切 673×929
**關（出廠預設）**：log 裡 `OK shadowcolor rule …` **225 行**
   例：`part=cf_O_eyeline recipe=3 delivered=(0.787412,…) -> white`
**開（`-ini:Game:[OpenKoikatsu.CharacterDisplay]:EnableShadows=True`）**：**0 行**
⇒ **⇒ **225 → 0**：那個命令列覆寫真的翻了它，而兩邊各有一個形式①的證據**
⇒ **⇒ 而它**不動任何檔案**：那一趟結束，什麼都沒有留下**
```

**② 該不變的那一半，過了**
```
**背景**        162.16 → 162.15   **−0.01**（SD 0.03）⇒ **沒有任何全域變化**
**胸前衣**      218.69 → 218.59   **−0.09**
**大腿衣**      215.62 → 215.55   **−0.07**（SD 0.41）
⇒ **⇒ 所以那個變化**不是全域的**，而衣服那兩塊**完全沒動****
```

**③ 該變的那一半，方向全對而且很大**
```
整張平均 |差| **2.261**；**變化 >1 luma 的 16×16 框有 2,183 個**
最大的幾個都在 **髮**：
   x 352–367 y 120–135  **247.10 → 202.49（−44.62）**
   x 192–207 y 128–143  **243.68 → 199.14（−44.54）**
   x 136–151 y 200–215  **235.38 → 194.65（−40.73）**
⇒ **⇒ **開了自陰影，角色大面積變暗，而髮最多（約 −45）****
⇒ **⇒ 方向與那個假設完全一致：**我們本來太亮，因為那一項被中和了****
```

**④ 而臉上那一半**我量不了**，要照實說**
```
**額頭** 229.40 → 225.45（−3.95），**但那個框 SD 18.1、min 182 max 250**
**臉頰** −12.88／−19.98，**但 SD 50–67** ⇒ **那兩個框跨著臉緣與髮**
**鼻樑** −10.31（SD 27.9）
**「下巴下」** −0.20，**但 mean 247、SD 8.0 ⇒ 那是**衣領**，不是脖子**
⇒ **⇒ 照我自己立的那條（mean／SD／min／max 四個數）：**這四個框都不乾淨，不能用****
⇒ **⇒ 而成因是那個已經記過的工具缺口：**這個全身取景下整顆頭只有約 90 px 寬****
⇒ **⇒ **所以臉上那個預測（額頭不動／脖子變暗）要在 B 線的臉部取景上做**，她的虹膜有 34–126 px
```

**⑤ 結論（分開寫，不要混）**
```
**已證實**：①那條政策是真的 ②它可以在**不改碼、不改設定、不落盤**的情況下翻過來
   ③翻過來之後角色大面積變暗，**而背景與衣服完全不動**
**未證實**：**臉上的逐表面預測**（額頭／臉頰／脖子／虹膜）—— **我的取景做不到**
**新的、獨立的一條**：**我們的頭髮在出廠狀態下太亮約 45 luma**（c01）
   ⇒ **⇒ 那不是這一格的一部分，它自己就是一筆**
```

## 第二筆交付**撤銷** —— 而重量之後它變成一個**正面**的結果（2026-12-13）

**搜字：R 飽和 撤銷 著色是對的 全關 254 232 224**

**① 重量了，而條件是**三個一起關****
```
那張影像我手上已經有：上一趟的第三張（`OK_NO_LUT=1` → `ShowFlag.Bloom 0` → `ShowFlag.Tonemapper 0`）
c12，乾淨框 x 312–327、y 524–539
                                    **R**     **G**     **B**    luma    SD
**產品**（LUT 開、bloom 開、Tm 開）     254.0   254.0   254.0   254.00  0.00
**LUT 關**（bloom 開、Tm 開）           255.0   241.0   233.0   244.28  0.04
**LUT 關＋bloom 關**（Tm 開）           254.2   233.0   224.8   238.40  0.14
**三個都關**                         **254.0** **232.0** **224.0** 237.67  **0.00**
**原作 `.shot`**（B 線 `27b462732`）  **254–255** **231–233** **224–226**
```
⇒ **⇒ **我們的著色輸出與原作**逐通道吻合，差在 1 以內******

**② 所以那一筆不是「說法要改」，是**整筆撤銷****
```
我原本寫：**「我們的著色在受光處 R 已經飽和，在任何後處理之前」**
⇒ **⇒ ①那張影像**不是「純著色」****（tonemapper 與 bloom 都開著）⇒ 前提不成立
⇒ **⇒ ②而真的把三個都關掉之後，**我們與原作一樣****⇒ **⇒ **那裡沒有缺陷**
⇒ **⇒ ③而原作那一塊的 R 也是 254–255 ⇒ **R 飽和不是我們獨有的****
```
⇒ **⇒ 而它留下的是一個**正面**的結果**：
**在這一塊上，我們的材質輸出是忠實的（問題 A 的條件下，差 ≤1 每通道）。**

**③ 而那條鏈現在完整，每一步都有數**
```
**著色**        (254, 232, 224)   ⇐ **與原作相同**
**＋tonemapper** (254.2, 233.0, 224.8)  **＋0.2 / ＋1.0 / ＋0.8**
**＋bloom**     (255, 241, 233)   **R 撞頂（+0.8 被截）／G ＋8.0 ／B ＋8.2**
**＋LUT**       (254, 254, 254)   **R −1 ／ G ＋13 ／ B ＋21**
⇒ **⇒ **那個 (254,254,254) 整個來自後處理****
⇒ **⇒ 而 bloom 的圖樣正是「每通道 +8，而 R 沒有空間」** —— 與 B 線量到的 +8.0 一致
```
⇒ **⇒ 所以第一筆交付（發布版把受光皮膚變成純白）**不但成立，而且更乾淨****：
**它 100% 是後處理，而著色那一側沒有份。**

**④ 而那個具名未答**答掉了****
```
搜字 `參考那側的大腿 luma 具名未答` ⇒ **已答**：原作 **R 254–255 / G 231–233 / B 224–226**
**而 B 線的限定要一併抄**：**KK 載入那張 KKS 卡**（頭髮、臉部標記與尾巴因缺 mod 不同，而皮膚是基礎部件）；
**兩側沒有逐像素對應**（我透視、她正交）⇒ **那是同一塊區域的格點統計，不是逐像素差。**
```

## 更正我自己：那兩條線的差**不是「量了什麼」**（2026-12-13）

**搜字：假陰性 父項 不是同時為真**

```
我寫過：**「兩個方法等價 ⇒ 所以 F 樹那個 20 px 不是方法失效 ⇒ 差別在量了什麼」**
**而那推不出來**：**我證明的是那兩個機制**在我的路徑上（tonemapper 開）**等價**
⇒ **⇒ 而她那條路徑 **tonemapper 是關的**，而 bloom 是在 tonemapper pass 裡合成的**
⇒ **⇒ **她那個旗標的父項不在 ⇒ 那個臂是死的****
⇒ **⇒ 而她 add.180 在 tonemapper **開**時量到 bloom ＝ **+8.0／+5.9／+5.0／+5.9****
   ⇒ **⇒ **與我的 +5.87 同一個量級** ⇒ **⇒ **不存在「取景／區域」的差****
```
⇒ **⇒ 所以這一句要寫明，而它比和解難聽但它是真的**：
**她那兩個 bloom 臂作廢，理由是**父項（tonemapper）關著**，不是區域差異；
她的 0 是一個**假陰性**，我的 −5.9 是一個真讀數 —— **它們不是同時為真的兩個事實**。**

## 那張「陰影／AO 貼圖」—— **它不存在，而那個前提要更正**（2026-12-13）

**搜字：ambientshadowG 不是貼圖 FaceShadowG 是純量 SetFaceShadow 空方法**

```
**①`_ambientshadowG` 在每一個 bindings 裡都是 **4 分量的值**（一個顏色）**，不是貼圖
   `ForgeAlphaBindings.inl:29`／`ForgeEyeBindings.inl:15`／`ForgeEyeWhiteBindings.inl:8` …全部 `,4,`
**②而它的 alpha 來自 `_ShadowDepth`，那是一個**每部件一個的純量****（`KKPreviewActor.cpp:6909`）
   ⇒ **⇒ **所以機制乙不是一張畫好的貼圖，它是一個**整個部件一起**的係數****
   ⇒ **⇒ **它產生不了「下巴把影子投在脖子上」那種逐像素的圖樣****
   ⇒ **⇒ 但它**可以**讓整顆虹膜一起變亮 —— 而那正是「常數底」那一份的形狀
**③而反編譯裡那個 `_FaceShadowG` 是**純量**（`,1,`），而**我們有讀它****
   `session.rs:1317` `face_shadow: mesh.mat…float("_FaceShadowG").unwrap_or(0.0)`
   `KKRuntimeSharedMaterial.cpp:406-407` `_FaceShadow` → `_FaceShadowG`
**④而原作那個 Studio 開關**什麼都不做****：
   `Studio/SystemButtonCtrl.cs:1134` **`public void SetFaceShadow() { }`**（空方法）
   `Studio/SceneInfo.cs:164` **`faceShadow = false;`**（預設 false）
```
⇒ **⇒ 所以**不要派 A 線去 bundle 裡找「那張貼圖」**，它不存在。**
⇒ **⇒ 而正確的問法是**：**那兩張 `modified_headmod` 的卡，它們的 `_FaceShadowG` 與 `_ShadowDepth`
（以及 shade step／feather 那一族）**到的值與其餘十張差在哪裡****——
**那是一組**純量**，A 線那一側讀得到，而且比找一張不存在的貼圖便宜得多。**

## 那個風險**不成立**，而我用一整條曲線答它（2026-12-13）

**搜字：遮蔽臂 轉移曲線 中間調不動 8.65%**

**① 先說我做不到的那一半**
```
我在 c01 上掃「髮的中間調乾淨塊」：**16×16 SD<4 ⇒ 0 個；8×8 SD<10 ⇒ 0 個**
   6×6 SD<10 才有 5 個，而它們全在 y 807–831 —— **那是鞋子，不是髮**
⇒ **⇒ **這個全身取景下，c01 的髮上沒有一塊乾淨的中間調****（髮絲細，框一定跨邊）
```
**⇒ 所以我改用一個**不需要那塊基準**的辦法：整張圖的轉移曲線。**

**② 而它答得比一塊基準更強 —— 因為它答的是**一個函數**，不是一個點**
```
c01 全圖 625,217 px，按「關」的 luma 分桶，報「開」的中位數：
   off=130 → **−0.14**    off=140 → −0.44   off=150 → −0.44   off=170 → −0.71
   off=180 → −1.91        off=190 → −0.50   off=200 → −0.29   off=210 → −0.18
   off=220 → −0.20        off=230 → −1.45   off=240 → −1.30   off=245 → −1.00
   **off=162（背景，n=270,702）→ +0.15** ⇐ **內建的對照，過**
   **off=247 → −25.26　248 → −25.26　249 → −18.51　250 → −25.45**
   **而 251→−3.49　252→−0.39　253→−1.00　254→−0.29　255→+0.00**
**變化 >2 luma 的像素：54,052 / 625,217 ＝ **8.65%****
```
⇒ **⇒ ①**那個風險不成立**：**130–245 全部動 ≤2，而中間調（125–150）動 ≤0.5****
⇒ **⇒ ②所以「髮的那個 127 區塊會不會被壓暗」的答案是**不會**，而這是一個函數層級的答案**

**③ 而它還順手說出一件**我本來沒問**的事**
```
動的集中在 **247–250**，而 **251–255 幾乎不動**，而 **244–246 也幾乎不動**
**而每一桶的 IQR 都很寬**（247 桶是 212.7–242.4）
⇒ **⇒ **所以預測子**不是亮度****：同樣 247 的像素，有的掉 35，有的不動
⇒ **⇒ **預測子是**部件／材質****—— 與 `_ShadowDepth` 是「每部件一個純量」完全一致
⇒ **⇒ 而那反過來印證了上一筆：**機制乙是整個部件一起的係數，不是一張逐像素的貼圖****
```

**④ 所以髮**併進那一筆**，不另開**
```
**同一個開關、同一個方向、同一個機制**；皮膚 −36～−55（B 線）、髮 −36～−45（我）
⇒ **⇒ 那一格涵蓋**皮膚與髮**，而髮在畫面上的面積更大**
⇒ **⇒ 而我原本把它寫成「順手撞到的新東西」是**錯的分類****
```

## 那張「**不該動**」的清單（2026-12-13）

**搜字：不該動清單 兩側已經吻合**

**它們在修之前不會出現在任何差異表上，所以要主動列出來：**
```
**額頭**（B 線）          兩側差 **0.0**
**臉頰**（B 線）          兩側差 **≤0.7**
**眼窩周圍皮膚**（B 線）  兩側差 **≤1.4**
**髮的中間調**（B 線）    原作 123–126 ／ 我們 **127.0 SD 0**
**大腿受光皮膚**（我，三個後處理全關） 我們 (254,232,224) ／ 原作 (254–255, 231–233, 224–226)
**虹膜**（B 線，原作那一側） **投射陰影開關下逐值不動**
```
⇒ **⇒ 任何一個修法落下去之前，這六項要逐項過一次。**
⇒ **⇒ 而遮蔽那個臂已經對其中**兩項**過了**：髮的中間調（曲線 off=130 → −0.14）、
   背景與衣服（−0.01／−0.07／−0.09）。**其餘四項在臉上，要 B 線的取景。**

## 那個「交付值 對 落地值」的 dump —— **它已經有一半了**（2026-12-13）

**搜字：交付對落地 已有一半 ok.Mat audit**

**① 先查再造，而查出來的東西改了設計**
```
**落地那一端**已經有：`Source/OpenKoikatsu/OKMaterialProbe.cpp` 的 **`ok.Mat show <part> [param]`**
   ⇒ 它印出每個 MID 的 parent、vectors、scalars、textures
**而一個單點的 set-vs-landed 守門也已經有**：`Tools/kk_reader_shots.lua:456-467, 687-700`
   ⇒ 它拿 `ok.Mat show o_body_a` 的 `_ambientshadowG` 與 log 裡那個臂的 `set rgb=` 對，差 >1e-5 就 FAIL
   ⇒ **而它有反面臂**：`OK_ARM_AMBSHADOW_POISON=1`（`KKRuntimeSharedMaterial.cpp:439-440`）
      在印完 log 之後把 rgb 加 0.01 ⇒ **落地與 log 的「set」不符 ⇒ 守門必須 FAIL**
⇒ **⇒ 所以**那個形狀已經被驗證過一次了**，而缺的不是機制，是**覆蓋面****
```
**⇒ 而缺的那一半講得精確一點**：
```
**現有的**：一個參數（`_ambientshadowG`）、一個部件（`o_body_a`）、**而且只在那個臂開著時**
**要的**：**每一個交付的參數、每一個部件、而且在產品預設下**
**而「交付」那一端**現在沒有被印出來****——`ok.Mat` 只看得到 MID，看不到 Rust 交了什麼
```

**② 所以設計是這樣（形狀，先不落碼）**
```
**`ok.Mat delivered <filter> [param]`**：印出那個部件的 `FKKRuntimeMaterialPart::Values`（交付那一端）
**`ok.Mat audit <filter>`**：對每一個交付的 key，查它的目標名（`:406-407` 那張映射表之類），
   讀回 MID 上的值，**不符就印一行**
⇒ **⇒ 而它要先解一個問題：**那個 `Values` 建完 MID 之後還在不在****
   ⇒ 不在的話要留一份（而那會吃記憶體，所以要走一個開關，不是永遠開著）
⇒ **⇒ 而照規矩：**加了之後先讓它響一次**** —— 反面臂現成：`OK_ARM_AMBSHADOW_POISON=1`
   ⇒ **⇒ 它會讓 `_ambientshadowG` 的落地值與交付值差 0.01 ⇒ audit 必須點名它**
```

**③ 而**我這一輪沒有做它****
```
它動共用碼（`Source/OpenKoikatsu/`），要 `may-build`、要 slot、要建 `OpenKoikatsu` 與 `OpenKoikatsuEditor` 兩個目標
**而我這一輪的餘量不夠跑完那一圈並驗證它** ⇒ **⇒ 所以它**沒有做**，而不是「做了沒驗」**
⇒ **⇒ 而那個「第一次跑出來有幾條不符」的數字**還沒有****——不要把它當成已交付
```

## 那個取景問題**解掉了**，而解法不是換工具，是換**截圖那一端**（2026-12-13）

**搜字：取景解法 reader_call 貼外框裁 ui_screenshot 臉部**

**① 成因找到了，而它解釋了我今晚四次「框不乾淨」**
```
**`reader_call screenshot` 的輸出**貼著人物外框裁****——它**不理相機**：
   我把 `distance` 從 424.4 設成 **60**，輸出**還是 673×929**
   `reader_call views` 的三張（front／side／back）**也全是 673×929**
⇒ **⇒ **所以那條路徑上永遠拿不到臉部取景**，無論相機怎麼設**
⇒ **⇒ 而那正是我今晚**額頭 SD 18.1、臉頰 SD 50–67、髮上 0 個乾淨塊**的成因 ——
   **不是手法問題，是那個截圖端的行為**
```

**② 而解法在**同一個工具箱裡**，不必加任何東西**
```
**`ui_screenshot`（視口）**吃相機** ⇒ 設了 distance=60 之後它真的拉近了
**而讀卡器的 UI 上本來就有取景預設**：**全身／半身／臉部／腿部／正面／左側／右側／背面／俯視**
⇒ **⇒ **`ui_press 臉部` ＋ `ui_screenshot` ＝ 一個真正的臉部取景****
⇒ **⇒ 實測：虹膜在畫面上**又大又清楚****，眉、眼線、鼻、唇全部分得開
⇒ **⇒ 存在 `Saved/OKControl/shots/<pid>-NNNN.png`（1600×1000，含 UI；視口大約 x 520–1190）**
```
⇒ **⇒ **所以那條「臉上那一半要 B 線的取景」的限制**解除了****——我這一側也做得到。

**③ 而那一趟**我沒有跑完**，而失敗點要寫下來**
```
**對照組跑了**（`epp-face-off`，c01，`OK_NO_LUT=1`＋`OK_SHADOWCOLOR_RULE=1`，臉部取景，已存檔）
**而實驗組載錯卡**：我用 `ui_press 載入3D` 代替 `reader_call open`（想省輸出量），
   **而那個按鈕載的是**卡牆上選中的那張**，不是 `reader_launch` 的 `card` 參數那張**
   ⇒ 畫面上出現的是 **`fin 爱莉希雅1.1`**，不是 C001
⇒ **⇒ **所以那一趟不可比，我停掉它並交還了 slot****
⇒ **⇒ **沒有讀數，而不是「有讀數但沒驗」****
⇒ **⇒ 下一次：**實驗組一定要走 `reader_call open path=...`**，不要用那個按鈕省事
```

## `_shadowcolor` 在那個 dump 裡會不會出現：**會，而且我知道它會響幾次**（2026-12-13）

**搜字：dump 自檢 225 條已知不符 基線不是零**

**① 答案（讀碼，`KKRuntimeSharedMaterial.cpp:480-486`）**
```
`if(!Scene.EnableShadows && OKNameIs(U.Name,TEXT("_ShadowColor"))){ … **V = FLinearColor::White;** }`
⇒ **⇒ 交付值進來、被印出來（`OK_SHADOWCOLOR_RULE=1`）、然後**整個被白取代****
⇒ **⇒ **所以一個「交付 對 落地」的 dump **一定**會點名它****
```
**⇒ 而我還知道**幾次****：
```
**c01，出廠預設下，那條規則印了 **225 行**（我今天實測）**
⇒ **⇒ 所以那個 dump 在 c01 上的**已知不符下限就是 225****
```

**② 而那把它從「一個自檢」變成**一個設計約束****
```
**我原本以為「第一次跑出來有幾條不符」是一個乾淨的數字** ⇒ **⇒ **它不是****
⇒ **⇒ **基線不是零**：光是這一條規則就先放 225 條進去，而那 225 條是**已知而且是故意的****
⇒ **⇒ 所以那個 dump 要分兩欄**：
```
   **已知規則造成的不符**（`_ShadowColor`→白、`_ambientshadowG` 的 `V.A=1`、`_Color` 小寫替身、
      Koikano 舌頭的粉紅…）⇒ **每一條都要能指到那一行碼**
   **其餘的不符** ⇐ **⇒ **那一欄才是那個交付的數字****
```
⇒ **⇒ 而那一欄**正是我們踩了四次的那一類**：算對了、傳對了、**在最後一步被覆寫而沒人記得**
⇒ **⇒ 而「已知」那一欄本身也是一筆：**它是一張「我們刻意偏離原作的地方」的清單****
```

**③ 而自檢照規矩有了（「先讓它響一次」）**
```
**現成的反面臂**：`OK_ARM_AMBSHADOW_POISON=1`（`:439-440`）⇒ 落地與 log 的 set 差 0.01
**而這一條更好**：`_ShadowColor` 的不符**在產品預設下就存在**，不必開任何臂
⇒ **⇒ **所以那個 dump 寫完的第一次執行就該印出它；印不出來 ⇒ dump 自己壞了****
```

## 遮蔽臂（臉部取景）的驗收表 —— **事前寫下的數字**（2026-12-13）

**搜字：遮蔽臂驗收 事前數字 中段殘留**

```
**該變的**：**中段的殘留超出** ⇒ **c01 +24～+28 → ≈0；c06 +26 → ≈0；c08 +40 → ≈0**
**更強的一支**：**五個格子各自塌掉的量**（`n·l` 逐像素不同）
   ⇒ **⇒ **一個正確的機制會讓五格各自塌對的量；一個錯的機制只能讓總量塌掉****
**該不變的**：**第一格**（那是「位置」那個缺陷的，gaze 不動的話它該留在 +40 附近）
   ⇒ **⇒ **若第一格也塌了 ⇒ 乙也碰上緣，要報****
**＋那六項「不該動」裡我能量的兩項**：髮的中間調、背景與衣服
**而跑法**：`ui_press 臉部` ＋ `ui_screenshot`，**兩側逐字同一串呼叫**，
   **實驗組一定走 `reader_call open path=...`**，不要用 `載入3D` 那個按鈕
```

## 臉部取景的臂跑完了：**強的那一支過了**（2026-12-13）

**搜字：虹膜塌了 逐五分位 梯度 第一格不動**

**① 跑法（兩側逐字同一串呼叫，只有一個變數不同）**
```
c01，`OK_NO_LUT=1`，`reader_call open path=…` → `ui_press 臉部` → `ui_screenshot ui=false`
**關**（出廠）＝ `shots/82892-0001.png`　**開**（`-ini:Game:[OpenKoikatsu.CharacterDisplay]:EnableShadows=True`）＝ `shots/71880-0001.png`
**兩張都是 1600×1000，同卡、同取景**
```

**② 對照過了**
```
**背景** 162.15 → 162.15　**−0.00**
**臉頰** 241.36 → 240.93　**−0.43**
⇒ **⇒ 沒有全域變化，而不被遮的皮膚不動**
```

**③ 而虹膜塌了 —— 而且是**逐五分位各自塌不同的量****
```
          **第1格**   **第2格**   **第3格**   **第4格**   **第5格**（上→下）
**左眼**  **−1.91**  −10.53   −19.39   **−25.94**  −23.24
**右眼**  **−5.51**  −15.42   −18.16   **−27.07**  −25.42
⇒ **⇒ ①**第一格幾乎不動****（−1.9／−5.5）⇐ **那正是事前寫下的「該不變的」**
⇒ **⇒ ②**中段與下段塌 18–27****⇐ **而事前寫下的中段殘留是 +24～+28**
⇒ **⇒ ③**五格各自塌的量不同，而且是一條平滑的梯度****
```
⇒ **⇒ **那是強的那一支**：一個錯的機制可以讓總量塌掉，**而它很難讓五格各自塌出一條梯度****
⇒ **⇒ 而梯度正是 `n·l` 在一個**穹面**上該有的形狀 —— 與那條「均勻的係數、逐像素的效果」一致

**④ 其餘**
```
**髮** 237.91 → 226.27　**−11.64**（與全身取景那一趟同方向）
**頸** 236.46 → 231.66　**−4.81**　**額頭** 221.58 → 216.97　**−4.61**
```

**⑤ 而要寫明的限制**
```
**那五個格子的 SD 是 33–91** ⇒ **它們混著睫毛、眼瞼與眼白，不是純虹膜**
⇒ **⇒ **所以那些**絕對值**不能拿去和別人的表逐值對****
⇒ **⇒ **而差值可以**：同一張卡、同一個取景、同一個框，兩趟之間那個混合**完全抵消**
⇒ **⇒ 所以這一筆報的是**差**，不是絕對值，而那正是這個臂要答的東西
**而 run dir**：`E:/OpenKoikatsu/Saved/OKControl/shots/`（`82892-0001.png` 關／`71880-0001.png` 開）
```

## 那個器具缺陷作廢了哪些：**陰性全要重做，陽性一個都不動**（2026-12-13）

**搜字：重做清單 陰性陽性 取景不影響已量到的**

**① 那個判準我確認，而理由要寫清楚**
```
那個缺陷讓我**找不到**東西（沒有乾淨塊），**它不會讓我量錯已經找到的東西**
⇒ **⇒ 所以重做清單按「**陰性／陽性**」分，不按時間分
```

**② 要重做的（全是「我找不到」那一類）**
```
**①額頭／臉頰／鼻樑／眼窩周圍**（先前 SD 18.1、50–67）⇒ **臉部取景下已有一部分做掉了**：
   **這一趟已量：臉頰 −0.43、額頭 −4.61** ⇐ **而那兩個是在臉部取景上的乾淨差**
**②髮的中間調乾淨塊**（先前 16×16 SD<4 ⇒ 0 個）⇒ **仍要重掃一次**
**③「下巴下」那一塊**（先前 mean 247 ⇒ 那是**衣領**）⇒ **要在臉部取景上重新定位真正的脖子**
```

**③ 不必重做的，而我逐項確認（連同理由）**
```
**①那條轉移曲線** ⇒ **仍然成立** ⇐ 它用整張圖的像素、不需要乾淨塊，**取景不影響它的有效性**
**②那個大腿框 SD 0.04** ⇒ **仍然成立** ⇐ 它是**掃**出來的，而它確實乾淨（只是在全身取景下）
**③「三個都關 ⇒ 逐通道與原作吻合」** ⇒ **仍然成立** ⇐ 同一個框
**④bloom 的 −5.87／−5.88 交叉驗證** ⇒ **仍然成立** ⇐ 同一個框
```
⇒ **⇒ 而我要補一條他沒列的**：
```
**⑤那一趟全身取景的遮蔽臂**（背景 −0.01／衣服 −0.07／髮 −44.6／2,183 個框）⇒ **仍然成立**
   ⇐ 它報的是**差**，而全身取景對「差」沒有影響
⇒ **⇒ 而它與臉部取景那一趟**互相獨立地**指向同一件事 ⇒ **那是兩個取景的交叉驗證**
```

**④ 而那條「結構性限制」要改寫**
```
我寫過四次「這個取景下量不到」 ⇒ **⇒ 而那四次**都在同一條路徑上****
⇒ **⇒ 所以那不是「結構性的限制」，是「**`reader_call screenshot` 這條路徑上的限制**」
⇒ **⇒ 而工具箱裡一直有第二條路徑**
```

## 那張清單的**第三欄**，而它才是真正的產出（2026-12-13）

**搜字：第三欄 理由記在哪裡 沒有記錄就是候選 bug**

**① 三欄（第三欄是新加的，而它把一份盤點變成一張排好序的待查清單）**
```
**①已知規則造成的不符** ── 每一條指到那一行碼
**②其餘的** ── 那才是那個交付的數字
**③那個偏離的**理由記在哪裡**？** ── **有註解**／**有文檔**（指到 `Docs/` 哪一份）／**沒有記錄**
**＋那個值是**誰設的**** ── 碼的預設／ini／卡片資料／執行時的開關
```

**② 而第三欄為什麼是真正的產出 —— 今晚最大的格子正是這樣找到的**
```
**`V.A = 1` 那一行**有註解**，而註解說明了它為什麼那樣做** ⇒ **⇒ **刻意的，不是 bug**
**而 `Config/DefaultGame.ini:17` 的 `EnableShadows=False` **沒有任何記錄**** ⇒ **⇒ **那一行才是錯的那個**
⇒ **⇒ **所以「沒有記錄」那一格，就是那張清單裡的候選 bug****
```
⇒ **⇒ 而「誰設的」那一欄不可省**：**「碼裡預設 true 而 ini 設成 false」正是今晚那個形狀，
而它只有在**兩個來源並排**時才看得出來。**

**③ 而那個 225 單獨記一行，因為它是一個**規模**讀數**
```
**一張卡、一個參數、**225 個部件****
⇒ **⇒ 那個偏離**不是一個角落，它是那張卡的大部分表面**
⇒ **⇒ **而那正是為什麼那一行 ini 是今晚最大的一筆**
⇒ **⇒ 而它同時是那個 dump 的「基線不是零」—— **這兩句講的是同一個 225****
```

## 那行 grep 不必等：**我那個臂已經實測了皮膚會不會動**（2026-12-13）

**搜字：皮膚會不會動 已經有答案 臉頰 0.43**

**① 問題是「`ForgeSkin` 讀不讀 `_ambientshadowG`」，而那是為了預測皮膚會不會動**
```
**而我那一趟（`c38e21c82`）量的就是皮膚會不會動 —— 在同一張卡、同一個臂上**：
   **臉頰** 241.36 → 240.93  **−0.43**
   **額頭** 221.58 → 216.97  **−4.61**
   **頸**   236.46 → 231.66  **−4.81**
   **髮**   237.91 → 226.27  **−11.64**
   **虹膜** （逐五分位）**−1.9／−10.5／−19.4／−25.9／−23.2**
   **背景** 162.15 → 162.15  **−0.00**
```
⇒ **⇒ **所以答案是實測的，不是預測的**：**皮膚會動，但動得很少，而且不均勻**
⇒ **⇒ 而那個不均勻**正好是那個機制的預測**：**臉頰（`n·l` 高）≈0；額頭 −4.6；頸（`n·l` 低）−4.8**

**② 而那對那張「不該動」清單的處置**
```
**臉頰 −0.43** ⇒ **留在「不該動」**（它過了）
**額頭 −4.61 與頸 −4.81** ⇒ **移到「會動一點」**，而它們**不是回歸**：
   ⇒ **⇒ 因為 B 線在原作那一側量到**頸偏亮 +34～+55****⇒ **⇒ **往原作的方向移動****
   ⇒ **⇒ 而 −4.8 遠小於 +34～+55 ⇒ **這個臂只拿掉了那一格的一小部分****
⇒ **⇒ **所以那一格不是這一行 ini 一個人造成的****⇒ **⇒ 而 B 線的投射陰影臂（兩側吻合 ≤2）說那一份也小
⇒ **⇒ **於是頸那個 +34～+55 目前**兩個已知機制加起來都不夠****⇒ 那是一個要寫下來的缺口**
```

**③ 而那個排序效應（`n·l` 高 → 低）本身是一個獨立的證據**
```
**臉頰 −0.43 ＜ 額頭 −4.61 ＜ 頸 −4.81 ＜ 髮 −11.64 ＜ 虹膜 −19～−27**
⇒ **⇒ 一個「整個部件一起」的常數改不出這條序** ⇒ **⇒ 而一個逐像素的 `n·l` 改得出來
⇒ **⇒ 所以那條序**又一次**支持「均勻的係數、逐像素的效果」**
```

## 把那兩個框拆開之後：**皮膚根本沒動，而我報的兩個數字都不是皮膚**（2026-12-13）

**搜字：額頭沒有皮膚 頸 13% 皮膚 −0.11**

**① 逐像素按顏色拆（C001 的髮是白銀 ⇒ `r−b` 小；皮膚是粉 ⇒ `r−b` 大）**
```
**額頭框** x 760–840 y 390–420，2,511 px
   **粉（皮膚）**   **0 px（0.0%）**
   **中性（瀏海）** 2,511 px（100%）  221.58 → 216.97  **−4.61**
⇒ **⇒ **那個框裡**一個皮膚像素都沒有**** ⇒ **⇒ **那 −4.61 整個是瀏海****

**頸框** x 770–830 y 700–740，2,501 px
   **粉（皮膚）**   **332 px（13.3%）**  213.11 → 213.00  **−0.11**
   **中性（髮）**   2,169 px（86.7%）  240.04 → 234.51  **−5.52**
⇒ **⇒ **我報的「頸 −4.81」幾乎全是**垂在頸前的頭髮******
⇒ **⇒ **真正的頸部皮膚只動了 −0.11****
```

**② 所以那個結論**更強**，而我自己的兩個數字要撤**
```
**撤回**：「額頭 −4.61、頸 −4.81 ⇒ 皮膚會動一點」 ⇒ **⇒ **那兩個都不是皮膚****
**而正確的圖是**：
   **皮膚** 臉頰 **−0.43**、頸 **−0.11**、額頭 **沒有皮膚像素** ⇒ **⇒ **皮膚不動****
   **髮**   **−5.5 ～ −11.6**
   **虹膜** **−19 ～ −27**
⇒ **⇒ **所以 `ForgeSkin` 實質上不受那個機制影響****（即使它讀那個 uniform）
⇒ **⇒ **那四項仍然是「不該動」，而驗收照原樣成立 —— 而證據比先前強****
⇒ **⇒ 而判別子那一格（頸，`n·l` 低）**答得乾淨**：若皮膚讀它，頸該塌 18–27，而它塌 **0.11**
```

**③ 而那個幅度的限定我接受**
```
污染物裡有**眼白**，而 `ForgeEyeWhite` 與虹膜**同一個形狀** ⇒ **⇒ **污染本身也被自變數影響**
⇒ **⇒ **形狀確認（強）、方向確認（強），而**幅度（18–27）不能與 +24～+28 當成定量吻合****
⇒ **⇒ 那兩個數字湊這麼近是**運氣**，而乾淨的幅度要用乾淨遮罩重算**
```

## 皮膚**也**失去明暗 —— 而「皮膚不動」是因為我只量了**受光的**皮膚（2026-12-13）

**搜字：n·l 低的皮膚 塌 9 到 34 第三次更正**

**① 我用掃的，不用畫（而掃的條件就是那個判別子）**
```
同兩張圖；臉部範圍 x 620–990、y 420–720；12×12；**≥95% 是皮膚像素**（`r−b≥18`）且 **SD<5**
⇒ **符合的塊：360 個**，按「關」的亮度由暗到亮排 ——
**⇒ **最暗的就是 `n·l` 最低的皮膚****
```

**② 而最暗那十塊的差**
```
    x    y    **關**(SD, min..max)        **開**      **差**
   875  678   166.85(0.61, 166..169)   133.47   **−33.38**
   713  678   168.46(0.76, 167..170)   134.49   **−33.96**
   875  696   169.16(1.64, 166..172)   135.40   **−33.76**
   713  696   171.25(1.77, 168..175)   136.88   **−34.37**
   890  696   170.60(0.68, 169..172)   152.67   **−17.93**
   890  678   168.38(1.31, 166..176)   159.29   **−9.09**
   887  669   167.59(1.75, 166..178)   158.66   **−8.93**
   701  669   169.37(1.73, 167..179)   160.65   **−8.72**
**而皮膚的亮度跨度**：最暗 166.85 ～ 最亮 **239.12**
**（x 701/713 與 875/890 對稱於 x≈795 ⇒ 那是**下頜兩側的斜面**，正是要找的那一塊）**
```

**③ 所以那張表的第一列中了，而我要**第三次更正自己****
```
**撤回**：「皮膚不動」 ⇒ **⇒ **那只對**受光的**皮膚成立****
**正確的是**：
   **受光皮膚**（臉頰 241）  **−0.43**
   **`n·l` 低的皮膚**（166–171）**−8.7 ～ −34.4**
⇒ **⇒ **皮膚**也**失去明暗，而且幅度與髮、虹膜同一個量級****
⇒ **⇒ **與 A 線讀到的碼一致**（`ForgeSkinBindings.inl:42` 讀那個 uniform，program 四處、兩處用 `.w`）
⇒ **⇒ **所以那張「不該動」清單裡的四項皮膚要移走**，改成「該變，而往原作移動」
⇒ **⇒ **而那個臂的價值更高：它一次修**皮膚、髮、眼睛**三類****
```

**④ 而我錯在哪裡（這是同一個形狀的第三次）**
```
我量的五塊（額頭／臉頰／頸／髮／虹膜）裡，**沒有一塊是乾淨的「`n·l` 低」皮膚**：
   **臉頰** `n·l` 高 ⇒ 本來就不該動
   **額頭** 0 個皮膚像素
   **頸**   **正對光而暗，那是**被遮**，不是 `n·l` 低**
⇒ **⇒ 而我拿**被遮的樣本**去判一個 **`n·l`** 的問題
⇒ **⇒ 而兩者在畫面上**都表現為「暗」** ⇒ **⇒ **所以要靠幾何判，不能靠亮度判****
```

## 那個旗標確認了，而**投射陰影是實作的而且開著** —— 所以甲那一筆要改寫（2026-12-13）

**搜字：EnableShadows 只有三處 bCastShadow 一直是 true**

**① `Scene.EnableShadows` 在產品碼裡**只有三處**（grep，排除 `.spec.cpp`）**
```
`KKRuntimeDisplayProfile.cpp:14` ── 讀 ini
`KKRuntimeSharedMaterial.cpp:430` ── `V.A = 1`（`_ambientshadowG` 的 alpha）
`KKRuntimeSharedMaterial.cpp:444` ── **那個死臂**（`OK_ARM_AMBSHADOW`）
`KKRuntimeSharedMaterial.cpp:480` ── `_ShadowColor` → 白
```
⇒ **⇒ **它一處都沒有碰投射陰影****⇒ **⇒ **所以那個名字確實騙人：它不開陰影，它只是不白化那兩個 uniform****
⇒ **⇒ 而那與我量到的一致**：若它真開投射陰影，頸該掉約 48，而它掉 **4.8**

**② 而那一問的答案是**有，而且開著****
```
`KKRuntimeRenderMesh.cpp:313` ── **`Section.bCastShadow = true;`**（**無條件**，每一個 section）
`KKRuntimeShadowSubmit.cpp` ── 一整個投射陰影提交模組（`RuntimeShadowCasts`、`CastShadowAsMasked`…）
```
⇒ **⇒ **所以甲那一筆**不是**「一個渲染功能沒有開」****
⇒ **⇒ **它是：那個功能**在、而且開著**，而它算出來的結果與原作不符****
⇒ **⇒ 而那兩件在交付裡要寫得完全不一樣**：
```
   **「沒實作」** ⇒ 加一個功能
   **「實作了、開著、而結果不對」** ⇒ **⇒ **要去查那個陰影的參數**（光的方向／角度／解析度／偏移／
      誰投給誰／半影），而那是一個**可量的**題目
```
⇒ **⇒ 而 B 線的臂給了那一筆的目標值**：**原作頸 201.9，我們 236.46** ⇒ **要補上約 **−34.6****

**③ 而我接受那三處更正，而證據欄改寫如下**
```
**主證據**：**虹膜內部的五格梯度**（−1.9／−10.5／−19.4／−25.9／−23.2）
   ⇐ **同一個 recipe、同一個部件內部** ⇒ **⇒ **它不可能是「每個 recipe 一個常數」造成的****
**輔證據**：**臉頰 ≈0（−0.43）與背景 −0.00**（對照）
   **＋ `n·l` 低的皮膚塌 −8.7～−34.4 而受光皮膚 −0.43** ⇐ **同一個 recipe 內部的亮度梯度**
**降級**：**跨部件的排序**（臉頰＜額頭＜頸＜髮＜虹膜）⇒ **與 recipe 共線，只是一個相容的觀察**
**撤回**：**「頸是 `n·l` 低的樣本」**（它正對光，暗是因為被下巴遮）
**撤回**：**「頸那個 +34～+55 兩個已知機制加起來都不夠」** ⇒ **投射陰影一個就幾乎全部解釋了**
```

## 那個「側光才會顯露」的預測**不必跑** —— 它在正面光下已經顯露了（2026-12-13）

**搜字：側光不必跑 正面光下已顯露 166 到 239**

**① 那個推論的前提在我自己的資料上不成立**
```
**那個推論**：「讀卡器的正面打光下，**所有看得見的皮膚的 `n·l` 都接近 1**
          ⇒ 所以皮膚的那一份被藏住了 ⇒ **把光轉到側面，皮膚才會顯露它**」
**而我上一筆（`6e748a533`）掃出的 360 個乾淨皮膚塊說**：
   **皮膚亮度跨度 **166.85 ～ 239.12****（同一張臉、同一個正面光）
   **而最暗那幾塊塌 **−8.7 ～ −34.4****，受光那幾塊 **−0.43**
⇒ **⇒ **所以正面光下皮膚的 `n·l` **不是**都接近 1****
⇒ **⇒ **而那一份**沒有被藏住**，它已經顯露了，我也已經量到了****
```

**② 所以那一趟**不必跑**，而那是一個省下來的回合**
```
**那個側光臂要驗的是**：「皮膚會不會顯露它」
**而答案已經有了**：**會，而且在當前取景下就會**（−8.7 ～ −34.4）
⇒ **⇒ **一個預測若在手上的資料裡已經被答掉，就不要再為它跑一趟****
⇒ **⇒ （而那正是我今晚立過的那一條：**遇到一個阻塞，先問手上的資料裡有沒有一個已經回答它的讀數**）
```

**③ 而那個機制的說法我接受，而範圍要照這個寫**
```
**對的**：**皮膚不是被豁免 —— 那是 `n·l` 的事，不是部件的事**
**而範圍**：**所有 `n·l < 1` 的像素**，跨 recipe、跨部件
**而幅度隨 `n·l` 而變**：`n·l` 越低，少掉的越多（皮膚 −0.43 → −34.4 的跨度就是它）
⇒ **⇒ **所以在側光／任意燈光的場景（街區、1 對 1、Studio）它會**更嚴重**，而不是「才開始出現」****
⇒ **⇒ 而那個「更嚴重」是一個**程度**的預測，不是一個**有無**的預測 ⇒ **它不值得一個專門的臂**
```

## 「收」那一環：**每一個 recipe 都以 `Unlit` 為閘** —— 第三列（2026-12-13）

**搜字：收那一環 Unlit 是閘 功能缺口 甲**

**① 讀碼（`KKRuntimeSharedMaterial.cpp:324-339`）**
```
**每一條 recipe 的選擇條件都包含 `P.Unlit`**：
   `:324` KoikanoEye　`:325` ForgeEye　`:326` KoikanoEyeWhite　`:327` ForgeNose
   `:328` ForgeEyeWhite　`:336` ForgeStudioAlpha　`:339` **masked 那一整族的入口也要求 `!P.Unlit` 才退出**
⇒ **⇒ **`Unlit` 不是裝飾，它是家族選擇的一部分****（`KKRuntimeShadowColorCase.spec.cpp:70` 的註解自己這麼寫）
**而 `P.Unlit` 來自來源材質**（`KKRuntimeMaterial.cpp:237` `P.Unlit=V.unlit`，Rust 交付）
```

**② 而那合上了那條鏈**
```
**投**：`Section.bCastShadow = true`（無條件）⇒ **角色**投**影子進陰影圖**
**收**：**那些 recipe 自己算光** —— `lerp(S·albedo, albedo, saturate(n·l + highlight))`，
      **`n·l` 來自 `_WorldSpaceLightPos0` 這個 uniform**，**式子裡沒有任何陰影項**
⇒ **⇒ **所以沒有東西去取樣那張陰影圖****⇒ **⇒ **下巴永遠不會把影子投在脖子上****
⇒ **⇒ 那是預先寫下的**第三列**：**沒有接收路徑 ⇒ 那是一個功能缺口，而它要加東西****
```

**③ 而那把甲那一筆講完整了**
```
**不是**「功能沒開」（`bCastShadow` 是 true）
**也不是**「開著而參數不對」（沒有參數可調，因為**根本沒有接收端**）
**而是**：**我們的角色材質是**自己算光的**，而那套算法裡**沒有陰影這一項****
⇒ **⇒ 目標值 **−34.6**（B 線：原作頸 201.9、我們 236.46）
⇒ **⇒ 而修法是**加一項**，不是改一個值 ⇒ **那是一個比參數調校大得多的題目**
```

**④ 而我沒有讀到的那一半，寫明**
```
**我證實的是**：①每個 recipe 以 `Unlit` 為閘 ②那個 `Unlit` 來自來源材質
   ③那個式子自己算光、裡面沒有陰影項（式子那一段是 B 線讀的）
**我**沒有**讀的是**：**那些 parent material 資產（`.uasset`）的 shading model 到底是不是 `MSM_Unlit`**
   ⇒ **⇒ C++ 裡 grep 不到 `ShadingModel`／`MSM_`，因為那在資產裡**
⇒ **⇒ **所以「沒有接收路徑」是一個**很強的推論**，而不是一個直接讀到的事實****
⇒ **⇒ 而要把它變成事實，下一步是**打開那幾個 parent 看它的 shading model****——
   **而那要開編輯器 ⇒ 照那條新規矩，那不是量測，要排**
```

## 原作 program 裡有沒有陰影項：**要追 `cb0[31]`，而那不是 grep 得出來的**（2026-12-13）

**搜字：cb0 追蹤 沒有符號名 甲的性質再改一次**

**① 我試了，而它答不了 —— 原因要寫下來**
```
`SharedShaders/ForgeSkinProgram.inl` 裡 grep `shadow`（忽略大小寫）⇒ **0 筆**
⇒ **⇒ 因為那是**暫存器層級的反編譯 HLSL****：`r0.w=(r1.w*cb0[9].w);` 這種
⇒ **⇒ **裡面沒有任何符號名**，uniform 全部是 `cb0[N]`
⇒ **⇒ 所以「原作 program 裡有沒有陰影項」**不是一個 grep 得出來的問題**，
   **它是一個「把 `cb0[31]` 追過整支程式」的問題**
```

**② 而那一問其實已經被答掉一半了**
```
**A 線 `acad73d` 已經追過**：`ForgeSkin` 讀 **`cb0[31]`（＝`_ambientshadowG`）4 處，兩處用 `.w`**
⇒ **⇒ **所以原作那套自算光裡**有**那一項 —— 它就是 `_ambientshadowG`／`_ShadowColor`****
⇒ **⇒ **而我們不是「少了一項」，我們是**把那一項的輸入白化了******
```
⇒ **⇒ 所以甲那一筆的性質**再改一次**，而這一次要和乙分清楚**：
```
**那一項（`_ambientshadowG`）是**環境／自遮蔽**的** ⇒ **⇒ 而那正是乙，而乙已經有修法（翻那一行 ini）**
**而頸的 −34.6 是**投射陰影**的**（B 線：關掉原作的投射陰影 ⇒ 原作頸 201.9 → 237.1，與我們吻合 ≤2）
⇒ **⇒ **所以那兩個仍然是兩件事，而我上面那個「我們不是少了一項」只對**乙**成立****
⇒ **⇒ **甲（投射陰影的接收）仍然沒有在那支 program 裡被找到**，而要確認它「真的沒有」，
   **一樣要追 `cb0` ＋ 看有沒有一個額外的貼圖取樣** ⇒ **⇒ **那仍然是 A 線那一側的工作****
```

**③ 而我這一輪到此為止，餘量寫明**
```
**沒做**：①那個「動引擎的光看角色動不動」的臂（要開讀卡器）②`cb0[31]`／貼圖取樣的追蹤
   ③那個 dump（**第五次排它**）
⇒ **⇒ **三件都不是「做了沒驗」，是「沒有開始」****
```

<!-- MARK:cb0-trace-20261213 -->

## 飽和度 對 亮度：**亮度是更強的預測子**（360 個樣本）（2026-12-13）

**搜字：飽和度對亮度 r 0.518 對 0.223 第二列**

**① 做法（資料全在手上，沒開遊戲、沒拿 slot）**
```
**那 360 個乾淨皮膚塊**（≥95% 皮膚、SD<5）各算：亮度 L、**HSV 的 S**、**max−min**，與那一趟的**差**
⇒ 逐塊配對，算三個相關係數
```

**② 結果**
```
   **差 vs 亮度 L**        r = **+0.518**   ⇐ **最強**
   **差 vs HSV 飽和度 S**  r = **−0.223**   ⇐ 方向與那個閘一致，而**弱得多**
   **差 vs (max−min)**     r = **−0.096**   ⇐ 最弱
**分組**：
   **受影響（差 < −3）187 塊**：S 平均 **0.2660**，L 平均 **174.3**
   **不受影響 173 塊**：      S 平均 **0.2070**，L 平均 **208.3**
```

**③ 判讀 —— 那是預先寫下的**第二列****
```
**飽和度的方向對**（受影響的塊確實更飽和：0.266 對 0.207），**而它分不開**
⇒ **⇒ **亮度的相關強一倍以上（0.518 對 0.223）****
⇒ **⇒ **所以就這批資料而言，亮度是更好的預測子，而飽和度不是主導的那一個****
⇒ **⇒ 而兩者**彼此共變**（暗的皮膚也更飽和），所以這不是一個乾淨的分離
   ⇒ **⇒ **要乾淨地分開，要的是偏相關，或者一組「同亮度而不同飽和度」的塊****
   ⇒ **⇒ 而那需要 A 線那兩樣東西（`r0.w` 的算法、`r2 < 0.746` 在 rgb 上的判準）才做得對
```
⇒ **⇒ 所以**我不下「那個閘是飽和度」的結論，也不下「它是亮度」的結論****：
**這一批說亮度更強，而兩者共變；那個閘的條件式要由碼來定，不是由相關係數來定。**

**④ 而那三個被撤掉的「範圍」說法留在帳上（照要求）**
```
**①「某些部件（皮膚被豁免）」** ⇒ **撤掉** ⇐ `ForgeSkin` 在 8/12 張卡上且它讀那個 uniform
   **（而這一個**被引用過**：協調者據它說過「豁免解釋了皮膚為什麼吻合」）**
**②「所有 `n·l < 1` 的像素」** ⇒ **撤掉** ⇐ A 線算出那個閘與法線無關
**③「飽和度」** ⇒ **待定** ⇐ 本筆：方向對而弱於亮度，兩者共變
⇒ **⇒ 而三個裡只有**沒有一個**是我自己量出來的範圍 —— 範圍要來自碼裡的那個閘**
```

<!-- MARK:sat-vs-luma-20261213 -->

## 陰性索引：**每一個「沒有 X」是讀到的還是推出來的**（2026-12-13）

**搜字：陰性索引 讀到的 推出來的 這個陰性有多硬**

**放在這裡固定不動，因為「這個陰性有多硬」是引用它的人第一個要知道的事。**
```
**「原作沒有瞳孔標記」**                 ⇒ **讀到的**（`SetPupilMarks` 全樹兩個呼叫者，都在 `OKHScene.cpp`）
**「`OK_RAW_CARD` 不是一個臂」**          ⇒ **讀到的**（只在 `.spec.cpp` 裡出現）
**「原作那個 Studio 開關什麼都不做」**    ⇒ **讀到的**（`SystemButtonCtrl.cs:1134` 是**空方法**）
**「`EnableShadows` 不碰投射陰影」**       ⇒ **讀到的**（產品碼裡只有三處，逐處看過）
**「那張陰影／AO 貼圖不存在」**           ⇒ **讀到的**（每個 bindings 裡都是 4 分量的值）
**「我們沒有投射陰影的**接收**路徑」**     ⇒ **推出來的** ⚠
   **升級成事實需要**：追 `cb0` ＋ 看有沒有額外的貼圖取樣（A 線那一側），
   **或**打開那幾個 parent 看 shading model（要開編輯器）
**「那條曲線的 LUT 方向錯了」**           ⇒ **量出來的**（80 個 off-luma 桶，IQR 0 個 >8）
```

## 乙那一筆的「修法」欄改寫：**不是缺一項，是那一項的輸入被釘住**（2026-12-13）

**搜字：修法欄 輸入被釘住 不需要設計判斷**

```
**改前**：「我們缺那個明暗項」 ⇒ 聽起來像一個**功能缺口**（要加東西）
**改後**：**「那一項**在**（`ForgeSkin` 讀 `cb0[31]` 四處，兩處用 `.w`），
         而我們把它的輸入設成了一個讓它退化成恆等的值」** ⇒ **一個設定錯誤**
⇒ **⇒ **於是那個修法的正確性**不需要任何設計判斷****：
   **把那個輸入還原成原作的值，那一項就按原作的算法運作**
⇒ **⇒ 而那也解釋了為什麼那個臂的**形狀**對（五格梯度）：
   **因為那套算法本來就是對的，只是輸入被釘住了**
```
⇒ **⇒ 而甲仍然是另一回事**：**投射陰影的**接收**仍未被找到，而它在上面的陰性索引裡標著 ⚠**

<!-- MARK:negatives-index-20261213 -->

