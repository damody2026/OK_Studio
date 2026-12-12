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
