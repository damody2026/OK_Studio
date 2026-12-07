# 第 1／4／5／9 条的实作计画（2026-12-07）

承接 [Docs/PAIN_POINTS_PLAN_20261207.md](PAIN_POINTS_PLAN_20261207.md)（九条痛点对到现有程式）。
那一份只排了优先序与落点，**这一份是这四条的实作计画**：落点到函式、分成几刀、每刀的守门与它的反面测试、
以及落刀前必须先答的那几问。

**本轮仍然只有计画，没有实作**：没有改任何程式、没有建置。只提交这一个新档。

**这一份新读出来的东西**（上一份没有的）都带行号，树是 E（`E:\OpenKoikatsu`）。

---

## 0. 四条的顺序与依赖

| 刀 | 条 | 先决 | 碰到谁 | 估 |
|---|---|---|---|---|
| A | **9** 读卡器画面滤镜 | 无 | `Plugins/KKUnityBundle`、`Source/` | S |
| B | **5-1** 碰撞只读叠加层 | 先答「画哪一套」 | `Tools/ok-extract`（新 FFI）、`Plugins/KKUnityBundle` | M |
| C | **5-2** 点选／拖动改碰撞 | B | 同 B ＋ `Source/OKBoneControls` | M |
| D | **1** 应用内重建 mods 索引 | 先答「全量重建要多久」 | `Tools/ok-extract`、`Source/` | M |
| E | **4** 工作室改饰品 | 先答「怎么把编辑带进场景」 | `Plugins/OKStudio`（＋**不改** Rust） | M |

**A、B、D 彼此独立，可以并行**；C 接在 B 后面；E 自成一条。
四条都碰**三组共用**的程式（`Tools/ok-extract`、`Plugins/`、`Source/`），所以每一刀落完都要：
`cargo check` ＋ `cargo check --no-default-features` ＋ 建 `OpenKoikatsu` 与 `OpenKoikatsuEditor` 两个 UE 目标，
并在提交讯息写「驗證：」那一行。建置前先问 `Tools\unreal_slot.lua may-build`，**读它的结束码**，不要接进管线。

**撞档**（这是共用工作树）：A 与 B／C 都会动 `KKPreviewActor.cpp`，**按符号落刀、不要按行号**
（A 动 `SetupStudioView`，B／C 动 `Tick` 与一个新函式），两刀不要同时在手上。

---

## A. 第 9 条 —— 读卡器的画面滤镜可以选

### A.0 目标
**读卡器的「光影風格」页多一列「畫面濾鏡」：无／原作预设／目录里的任何一个／自订 PNG，加一个 0..1 的强度；
改了立刻看到，重开还在。预设值不动。**

### A.1 现状（读出来的）
- 套用点只有一个函式：`AKKPreviewActor::SetupStudioView(bool PreserveWorld)`
  （`Plugins/KKUnityBundle/Source/KKUnityBundle/Private/KKPreviewActor.cpp`），**里面两处**：
  - `:13311-13312`（`PreserveWorld==true` 那一支，写 StudioCam 自己的 `PostProcessSettings`）
  - `:13390-13396`（一般那一支，写它 `:13381` spawn 出来的 `APostProcessVolume`，unbound、priority 100）
  两处都写死 `KKPreview/KKSDefaultSaturationLUT16.png`，强度写死 `1.f`，唯一开关是环境变数
  `OK_NO_LUT=1`（`:13391`，**而且只有一般那一支看它**，`PreserveWorld` 那一支不看）。
- LUT 载入器 `ColorLookupTextureFromPngFile`（同档 `:649-682`）**已经做对了两件事**：
  按路径快取并 `AddToRoot()`（`:656-657`、`:679-680`，注解记了 2026-11-19 一次开卡泄两张的事），
  以及**在第一次 `UpdateResource()` 之前**就设好 `SRGB=false`／`LODGroup`／`Filter`／`NeverStream`（`:672-678`）。
  ⇒ **上一份里我担心的低记忆体全黑（`Docs/ERROR_LOG.md:6670`）不适用于这条路**，
  那条记的是「先建好再改 SRGB 二次上传」的另一种写法。**新的载入不要自己写，一律走这个函式。**
- 页面：`Source/OpenKoikatsu/OKGalleryLightingControls.cpp`。
  组合框的既有样板在 `:162-194`（算图风格、预设、ramp 三个 `UOKMotionComboBox`）：
  都是「建一次 → 填 `XxxKeys` 与 label id → `SetSelectedIndex` → 绑 `OnXxx` → `Labeled(...)`」，
  语言变了由 `RefreshLightingLabels()` 重写文字（`:240-246`）。
  设定存在 `GameUserSettings` 的 `[OpenKoikatsu.ReaderLighting]`（`:283-285` 一带在写 `Style`）。
- Ramp 的那一列（`:179-193`）是**现成的样板**：清单来源 `OKRenderRamps()`，中文名从
  `IndependentResources/StreetSocialData/Localization/zh-TW/ui.toml` 的 `ramp_<key>` 读（`:60-72`）。
- **工作室已经有滤镜目录**：`Plugins/OKStudio/.../OKStudioCatalog.cpp:96-100`（游戏自己的）、
  `:148-155`（**mod 的萤幕滤镜**，`bundle` 是 `<zipmod>|<bundle>`，LUT 由 `studio-mods` 录下来），
  MCP 是 `studio_catalog kind=filter`。

### A.2 设计
一个新设定 `Filter`（键字串）＋ `FilterIntensity`（float），存在同一个 `[OpenKoikatsu.ReaderLighting]`。
解析成一个 PNG 路径 ＋ 一个强度，交给**一个新的公开函式**：

```
void AKKPreviewActor::ApplyDisplayFilter(const FString& LutPath, float Intensity);
```

它做三件事，**和现在那两处写的东西逐字相同**，只是值从参数来：
1. 对自己的 StudioCam（`PreserveWorld` 那一支今天写的那一个）；
2. 对世界里的 `APostProcessVolume`（用 `:13375` 已经在用的 `TActorIterator<APostProcessVolume>`，
   不要新存一个指标：那一支本来就可能有好几个，而且 `SetupStudioView` 会再 spawn）；
3. `LutPath` 为空 ⇒ `ColorGradingIntensity=0` 并把 `ColorGradingLUT` 设 null（不是「不写」——
   不写会留着上一次的，而「留着上一次的」和「这一次就是那一张」长得一模一样）。

然后 `SetupStudioView` 的**两处都改成呼叫它**（两处共用一条路，这是这一刀的要点之一：
今天两处各写各的，改一处另一处会静静保持旧样子）。

清单从哪来：
- 第一项固定「無」（空键）。
- 第二项固定「原作預設」＝ `Content/KKPreview/KKSDefaultSaturationLUT16.png`。
- 其余从**工作室那份滤镜目录**读（`studio_items.json` 的 `filters`），只收**解得出一张 256×16 或 512×512 PNG**的项；
  解不出来的**不要静默跳过**，印一行「这个滤镜没有可用的 LUT，略过」并计数。
- 最后一项「自訂 PNG…」，走 `UOKReaderScreen::PickFile` 的同一支对话框（`OKReaderScreen.cpp:2837`）。

`OK_NO_LUT=1`：保留，但改成**只是把预设值设成「無」**，不是另一条路。
（留两套开关是下一次「改了没反应」的来源。）

### A.3 分刀
- **A1（骨架）**：加 `ApplyDisplayFilter`，把 `SetupStudioView` 两处改成呼叫它，行为与今天**逐位元相同**。
  这一刀不加 UI、不加设定，**它唯一的目的是把两处合成一条路**。
- **A2（UI 与设定）**：加那一列组合框 ＋ 强度滑杆 ＋ `[OpenKoikatsu.ReaderLighting]` 的两个键 ＋ 文字表 id
  （照 `Docs/READER_I18N.md`：`reader.light.filter`、`reader.light.filter_intensity`、
  `reader.light.filter_none`、`reader.light.filter_default`、`reader.light.filter_custom`，
  组合框建一次，`RefreshLightingLabels()` 要补上它们）。
- **A3（目录）**：接上工作室的 `filters`，含「解不出 LUT」的那一行与计数。

### A.4 守门（每一刀各自）
- **A1**：同一张卡、同一机位，改动前后各拍一张 ⇒ **落在同组态 A-vs-A 的噪声底内**
  （两个数都印：这一趟的 mean／worstTile，和同组态自己对自己的 mean／worstTile）。
  **反面测试**：把其中一处（`PreserveWorld` 那一支）故意不改成呼叫新函式、而把新函式的预设路径改成空 ⇒
  那个模式的画面必须**变**（证明两条路都真的被这一刀接上了）；没有这一臂，A1 只证明了一般那一支。
- **A2**：三张图 —— 「無」／「原作預設」／强度 0.5。
  - 「原作預設」vs 今天 ⇒ 噪声底内；
  - 「無」vs「原作預設」⇒ **mean 明显超过噪声底**（两个数都印）；
  - 0.5 ⇒ 逐通道落在前两者之间（**不是** mean 落在之间：mean 可以在中间而通道不单调）。
  - **不要用 `changed_px`**：它只数亮度差 > 80 的像素（`Tools/ok-game-mcp/src/main.rs:579`），
    调色这种全域小位移它会印 0。
  - **反面测试**：把「改了就重套」那条讯号拿掉（只写设定、不呼叫 `ApplyDisplayFilter`）⇒
    三张图一样 ⇒ FAILED。
  - 重开还在：写了设定 → 关 → 开 → 读回的键与强度相同（纯值比对，不用图）。
- **A3**：目录里能用的滤镜数 ≥1（**带分母**：目录共 N 项、能用 M 项、略过 N−M 项并逐项印原因）。
  **反面测试**：把一项的 LUT 档挪走 ⇒ 必须印那一行并计数，**不可以**让它从清单里静静消失。

### A.5 先答的问题
- 工作室的 `filters` 里那些 LUT 的**格式**是什么（Unity 的 3D LUT？已经转成 256×16 了吗）——
  **未读**。A3 落刀前要读一次 `studio-mods` 写下来的 `file` 到底是什么；不是 256×16 就要先转。
  **这一问只挡 A3，不挡 A1／A2。**

### A.6 不做什么
- **不动预设**。我们的无阴影画风是刻意的、有文件的（`Docs/CHARACTER_MINIMALIST_NO_SHADOW.md`，`a4f2c5fd1`）。
  这一刀只做「可不可自订」。
- 不动街区与人群那一侧（它们走 `OKApplyRuntimeDisplayProfile` 与 manifest 的 `display_lut`，
  已经是可设定的）。

---

## B／C. 第 5 条 —— 碰撞可视化

### B.0 目标
**B（只读）**：读卡器里一个开关，把角色身上的碰撞体画成半透明线框，跟着姿势走。
**C（可编辑）**：点中一颗 ⇒ 对应的滑杆高亮，拖动直接改它。

### B.1 现状（读出来的）
- **我们有三套叫「碰撞」的东西，第一件事是说清楚画哪一套：**
  1. **动态骨的角色碰撞**（原作 `DynamicBone` 的 collider）：
     `Tools/ok-extract/src/dbone.rs:509-516` 的 `struct BodyCollider { transform: i64, center: [f32;3],
     radius: f32, height: f32, direction: usize, inside: bool }`，
     成组放在 `:2317` 的 `BodyColliderSet { colliders: Vec<(String /*骨名*/, BodyCollider)> }`，
     session 里是 `self.body_colliders`（`session.rs:2660` 在用）。
  2. **KKS_Colliders 产生的那一组**：`Tools/ok-extract/src/dbone/game_colliders.rs`（1.3 的移植，
     设定档／扩充卡资料的优先序、`breast`／`floor`／`skirt` 三个旗标），
     在 `dbone.rs:2379` 的 `ordinary_colliders(body, flags, i==1)` 产出，**分两组**（索引 0／1）。
  3. **互动用的 primitive collider**（HitReaction）：`Source/OpenKoikatsu/OKBodyInteraction.h:8` 的
     `FOKBodyTouchCollider`，从 JSON 读 `radius`／`height`／`direction`／`SphereCollider`
     （`OKBodyInteraction.cpp:62-73`）。**这一套是另一回事，不在这一刀里。**
- **已经有一个「摆好姿势的碰撞帧」可以直接读**：`dbone.rs:2372-2386`
  ```
  pub(crate) struct CharacterColliderFrame { native: Vec<ColliderPose>, ordinary: [Vec<ColliderPose>;2], flags }
  CharacterColliderFrame::new(body: &Skeleton, native: &BodyColliderSet, flags) -> Self
  ```
  `ColliderPose = (BodyCollider, Mat4, f32 /*scale_z*/)`（`:2411`）。
  session 每帧就是这样建的（`session.rs:2660-2661`，身体一份、衣服骨架一份）。
  ⇒ **资料是现成的、而且是已经摆好姿势的世界矩阵，不必重算。**
- **它们一个都没有跨 C ABI**：`Tools/ok-extract/src/ffi.rs` 里 `ollider` **0 笔**
  （唯一一处 `:2383` 是注解）；活性证明：同一个档里 `pub unsafe extern "C" fn ok_session_*` 有 49 个。
- **UE 侧 0 个 debug draw**：掃 `Plugins/KKUnityBundle/Source/KKUnityBundle/Private/*.cpp`
  ＋ `Source/OpenKoikatsu/*.cpp` 共 **144 个档**，`DrawDebug` **0 笔**；
  活性证明：同范围 `SetWorldLocation` **34 笔**。
- 滑杆那一侧已经很完整：`Source/OpenKoikatsu/OKBoneControls.h` 的 `cf_hit_*` 列
  （头 `:30-33`、肩 `:237-240`、胸 `:207` 一带、躯干上／下段 `:255-262`）。

### B.2 设计
**读出来的那一侧（Rust，新一个 FFI）**，照 `ffi.rs` 既有的约定
（`(out: *mut u8, cap: i32) -> i32`，例如 `ok_session_animation_names` 在 `:2665`）：

```
ok_session_body_colliders(s: *mut OkSession, out: *mut u8, cap: i32) -> i32
```
回传 JSON：
```jsonc
{"colliders":[
  {"group":"native",      // native | ordinary0 | ordinary1
   "bone":"cf_hit_bust02_L",
   "center":[x,y,z], "radius":r, "height":h, "direction":1, "inside":false,
   "world":[16 个 float]}  // ColliderPose 的 Mat4，Unity 空间
 ],
 "flags":{"installed":true,"breast":true,"floor":false,"skirt":true},
 "counts":{"native":N0,"ordinary0":N1,"ordinary1":N2}}
```
作法：在 session 上用**今天每帧就在用的那一行**建帧
（`CharacterColliderFrame::new(body, &self.body_colliders, flags)`），再把它摊平。
`CharacterColliderFrame` 要加一个 `pub(crate) fn rows(&self) -> …`（它今天只公开 `bone_ids()`）。

**`counts` 是分母，必填**：`native` 是 0 而 `ordinary*` 非 0，和「这张卡真的没有 native collider」
长得一模一样；三个数都印，才分得开「读不到」与「真的没有」。

**画的那一侧（UE）**：
- `AKKPreviewActor` 加一个 `ok.Reader.ShowColliders`（0 关／1 native／2 ordinary／3 全部）的 cvar，
  和一个读卡器勾选框（挂在「光影風格」隔壁或「身形」页，**位置由 UI 那一组决定，不在这一刀里定**）。
- 在 `Tick` 里（姿势已经算完之后）呼叫那个 FFI，把每一颗用
  `DrawDebugCapsule`／`DrawDebugSphere` 画出来（`height<=0` 或 `height<=2*radius` ⇒ 球）。
  `direction` 是 Unity 的 0/1/2 = x/y/z 轴 —— **这一格要读 `collide_particle_world`
  （`dbone.rs:903`）怎么用它，照它写，不要自己猜轴**。
- Unity→UE 的变换用既有的那一支（`AKKPreviewActor::ActorLocalToUnity` 的反向，
  `OKHScene.cpp:5158` 一带在用），**不要新写一个**。
- 三组各一个颜色，画面上同时印一行「native N0／ordinary0 N1／ordinary1 N2」。

**C（可编辑）**：点选用 `DrawDebug` 画不出来的东西 —— 要做的是
「滑鼠位置 → 射线 → 和每颗胶囊求最近交点 → 选中」。落点同一个函式，选中之后把
`bone`（例如 `cf_hit_bust02_L`）丢给 `OKBoneControls` 那一侧找对应的列并高亮；
拖动直接改那一列的值，**走和滑杆完全一样的那条写入路径**（不要另开一条，否则两条会漂）。

### B.3 分刀
- **B1**：Rust 的 `rows()` ＋ FFI ＋ 一条离线测试。**不碰 UE。**
- **B2**：UE 的 cvar ＋ 画出来 ＋ 那一行计数。
- **C1**：射线选中 ＋ 高亮对应滑杆。
- **C2**：拖动改值。

### B.4 守门
- **B1**：离线测试，开一张已知的卡 ⇒ `counts` 三个数都 > 0（**带分母**，数字逐字写进断言）；
  每一颗的 `world` 是有限值、`radius > 0`。
  **反面测试（两臂，这条边界上有两个性质）**：
  ① 把 `BodyColliderSet` 换成空的 ⇒ `counts.native == 0` **而且**回传里有一行说它是空的
     （不可以回一个空阵列就算了：「没有碰撞」和「读不到碰撞」长得一样）；
  ② 把 `flags.breast` 关掉 ⇒ `counts.ordinary*` 必须**变小**（证明旗标真的到得了这条路，
     而不是我们读到一份与旗标无关的固定清单）。
- **B2**：game oracle —— 开启 ⇒ 画出来的形状数 **== FFI 回报的总数**（两个数都印）；
  关掉 ⇒ 0。
  **位置正确性**用**骨骼偏移**判，不要用截图：取一颗挂在 `cf_hit_head` 上的，
  它的世界中心与 `BoneWorldMatrix("cf_hit_head")` 的平移差 == `center` 经过那个矩阵的结果，
  **容差写出来**（例如 < 0.01 cm）。
  **反面测试**：把 Unity→UE 的变换拿掉（直接用原值）⇒ 这个比对必须 FAILED，
  并印出差了多少 —— 没有这一臂，一个轴搞错了的叠加层在正面镜头上看起来完全正常。
- **C1**：点在一颗的正中央 ⇒ 选中的是它；点在两颗中间的空白 ⇒ 没有选中（**两臂都要**）。
  **反面测试**：把射线求交换成「永远回第一颗」⇒ 第二个样本 FAILED。
- **C2**：拖动 ⇒ 那一列滑杆的值变了 **而且** 下一帧 FFI 读回来的 `radius`／`center` 跟着变
  （两端都读，这是「同一棵树上量两端」）。
  **反面测试**：把写入接到一个**不是**滑杆用的那条路 ⇒ 滑杆的值不变 ⇒ FAILED。
- **守不住的**：好不好看、线框清不清楚。只能人看。
  **不要用截图当守门**：半透明线框在不同背景上的像素差没有判别力。

### B.5 先答的问题（挡 B2）
- `BodyCollider::direction` 的 0/1/2 对应哪一个轴，以及 `height` 是全长还是半长 ——
  **读 `dbone.rs:903` 的 `collide_particle_world` 与 `:946` 的那个建构子**，照它写。
  **这是一个 enum／语义的问题，按惯例猜一定会错**（`wrap=1`、`mip_count` 那一族）。
- `inside` 是什么意思（内向碰撞？）—— 同上，读出来再决定画法。

### B.6 不做什么
- 不画互动用的那一套（`FOKBodyTouchCollider`）。要画也是另一刀、另一个颜色、另一个开关。
- 不改任何碰撞的**行为**。这一刀是只读 ＋ 改既有滑杆的值，**不新增可调的量**。

---

## D. 第 1 条 —— 应用内重建 mods 索引

### D.0 目标
**在读卡器里装了 mod 之后，按一下就能开到那个 mod 的卡，不必关掉游戏、不必开命令列。**

### D.1 现状（读出来的）
- 索引是 `<library>/mods_index.db`（`Tools/ok-extract/src/modsindex.rs:28`），
  **只有库建置会写**：`build()`（`:137`，注解明写 "library build only … never an open"）
  ＋ `write()`（`:181`）；CLI 入口 `oklib.rs:5066` 的 `"mods-index"` → `oklib.rs:3885` 的 `write_mods_index`。
- **`write()` 已经是原子的**（`:182-183` 建在 `.new`、`:259-261` 先删旧档再 rename，
  注解写了「持有旧 handle 的 reader 继续读旧的」）⇒ **写入这一侧不必改。**
- **`archive.id` 就是走访顺序**（`:205` 的注解：「`archive.id` IS the walk position, so every query orders
  candidates by it and no row carries an order of its own」）
  ⇒ **不可以做「插一列进去」式的增量更新**：插在中间会把后面每一列的名次推走，
  而名次决定同一个 bundle 被哪个 archive 提供（`:130-134` 的注解记了「只保留全域赢家就改掉了 6 套服装」）。
  这正是「按序号当键」那一族。**所以这一刀的做法是整库重建，不是补列。**
- 行程内的快取有三层，**三层都要失效**：
  1. `modsindex::open()`（`:395`）按库路径快取 `Arc<Db>`（`OnceLock<RwLock<Vec<…>>>`）；
  2. `modsindex::view()`（`:420`）按 `(mods_dir, gamefs::fallback_generation())` 记住那棵树的档名集合；
  3. `mods::collect_zipmods` 的 memo（`mods.rs:1055`）也按 `fallback_generation()`。
  ⇒ **(2)(3) 只要把 `FALLBACK_GENERATION` 加一就一起失效**（`gamefs.rs:1777` 的计数器，
  今天由 `set_overlay`（`:257`）、`set_fallback`（`:302`）、`set_narrow_mods`（`:369`）在加）。
- 捏人素材目录**不必管**：它自己有监看（`appearance.rs:171-182` ＋ `appearance/catalog_watch.rs`），
  丢一个 zipmod 进去就会自己更新。
- 读卡器今天只**读**索引：`Source/OpenKoikatsu/OKGalleryWidget.cpp:1312` 的 `StartInstalledModIndex`
  （注解自己写「It used to be built here … 2026-11-24」）；
  設定 › 遊戲目錄 换资料夹时会呼叫它（`OKReaderScreen.cpp:3152`）。

### D.2 设计
**Rust 新增一个公开入口**（`modsindex.rs`，`oklib.rs` 的 `mods-index` 与它共用同一段）：

```
pub fn reindex(lib: &Path, mods_dir: &Path) -> Result<(usize, usize), String>
```
它＝`build()` → `write()` → **丢掉 `open()` 对这个库的快取** → **`gamefs` 的世代加一**。
再包一个 C ABI：`ok_mods_reindex(lib, mods_dir, out, cap) -> i32`，回一行 JSON
（`{"archives":N,"guid_rows":G,"override_rows":O,"seconds":T}`）。

**UE**：設定 › 遊戲目錄 那一页加一个「重新索引 mods」按钮
（`OKReaderScreen.cpp:3136` 的 `ApplyFolderSetting` 旁边），走 worker ＋ `OKBusy::FScope`
（`Docs/READER_BUSY_PROGRESS.md`：超过 0.5 秒的动作都要上进度条），
完成后呼叫 `StartInstalledModIndex`（它会重读那份 GUID 表）。
**换游戏目录时顺手也呼叫它**（今天换目录只重读、不重建，所以换到一个没索引过的目录是空的）。

**不做自动监看**：`mods/` 有 7,000+ 包，使用者解压缩到一半就开火会把一次重建变成十次。
按钮 ＋ 一行「上次索引于 …（`meta.built_at_unix` 已经在写，`:254`）」就够。

### D.3 分刀
- **D1**：`reindex()` ＋ 三层快取失效 ＋ 离线测试。**不碰 UE。**
- **D2**：C ABI ＋ 读卡器按钮 ＋ 进度条 ＋ 「上次索引于」。
- **D3（只有在 D1 量到太慢时才做）**：跳过没变的档 —— **不是增量写**，
  是「这棵树的档名＋大小＋mtime 和上次一样 ⇒ 整个跳过不重建」。
  走访顺序不变，所以不碰上面那个名次的坑。

### D.4 守门
- **D1**：一条 Rust 测试，临时 `mods/` 两包 → `reindex` → GUID A 命中、B 不命中 →
  **同一个行程内**丢进 B 包 → `catalog_watch::settle` 等交付（`mods.rs:302-311` 已经这样用）→
  `reindex` → B 命中。
  **反面测试（两臂，这条边界上有两个性质）**：
  ① 第二次**不**呼叫 `reindex` ⇒ B 必须**仍然不命中**（证明不是它本来就会命中）；
  ② `reindex` 里**只**重建写档、**不**丢快取 ⇒ B 必须**仍然不命中**（证明那三层快取真的挡着，
     而且我们丢对了）。少了 ②，「写了新档」会被当成「生效了」。
- **D1 的第二道**：`reindex` 出来的 DB 与 `--oklib mods-index` 出来的 DB，
  `archive`／`guid`／`override` 三张表**逐列相同**（列数先印，当分母；再逐列比）。
  **反面测试**：故意漏掉一包 ⇒ 列数不等 ⇒ FAILED 并印出差了几列。
- **D1 的第三道（最要紧的）**：**走访顺序没变** —— 重建前后 `archive.id → path` 的对应逐列相同。
  **反面测试**：把 `build()` 里的 `zips` 排序一次 ⇒ 这一道必须 FAILED
  （`:139-141` 的注解记过，排序改掉了六套服装）。
- **D2**：game oracle —— 按一下按钮 ⇒ `meta.built_at_unix` 变新、读卡器的 GUID 表笔数变了（两个数都印）。
  **反面测试**：把按钮接到一个不存在的库路径 ⇒ 必须**报出来**，不可以静默成功。

### D.5 先答的问题（挡 D1 的范围）
- **整库重建在使用者这台要多久**（`mods/` 7,296 包、110.2 GiB，
  数字出自 `Docs/MOD_CATALOG_SUPPORT_20261126.md`）。`build()` 是 rayon 平行、每包读
  guid／override／migration／uncensor 四样（`:143-152`），都只读 zip 的目录区、不解压。
  **量一次**（`ok-extract <game> --oklib mods-index <lib>` 计时，冷与暖各一次）再决定：
  - 几秒 ⇒ D3 不必做；
  - 几十秒以上 ⇒ D3 要做，而且按钮要能取消。
  **这一问很便宜，而且它决定 D 这条刀的形状，所以先做它。**

### D.6 不做什么
- **不做增量写列**（上面那个名次的坑）。
- 不自动监看 `mods/`。
- 不碰开卡时「永远不走整棵树」那条硬规定（`modsindex.rs:590` 的 `tree_scan_forbidden`）：
  `reindex` 是一个明确的使用者动作，不是开卡。

---

## E. 第 4 条 —— 工作室里改角色的饰品

### E.0 目标
**在 OK Studio 的角色面板上改这个角色的饰品：换件、换挂点、位移／旋转／缩放、颜色；
改完看得到，存进场景、读回来还在。**

### E.1 现状（读出来的）
- **显示／隐藏已经有，而且逐栏**：面板在
  `Plugins/OKStudio/Source/OKStudio/Private/SOKStudioPanel.h:3392-3407`
  （「飾品」那一个 `Cycle` ＋ 21 个 `Check`，第 21 个标「擴充飾品（MoreAccessories）」）；
  资料栏位 `FOKSceneCharacter::AccessoriesShown`（`Public/OKSceneDocument.h:453`，
  注解「20，然后每个额外 MoreAccessories 栏一个值；空＝照卡片」）。
- **状态怎么到角色身上**：`OKSceneActor.cpp:211` 的 `StatusJson(C)` 把它写成 JSON
  （`:225-229` 写 `show_accessory`），开 session 时带进去
  （`:831` 与 `:931` 的 `Session.Open(..., StatusJson(...))`）。
- **什么时候重建**：`OKSceneActor.cpp:509-511` 的
  `PrepareKey(C) = Card|Outfit|ClothesStates|StatusJson|HairDeck|HairDeckOpts`
  —— **这个键一变就重开那个角色**。面板上那一页自己写着「**狀態（-1 照卡片；改了會重建角色）**」
  （`SOKStudioPanel.h:3381`）⇒ **「改了会重建」在工作室已经是讲好的代价，不必再争论。**
- **改饰品本身的能力在 Rust 已经有，而且 UE 任何模组都叫得到**：
  - 能力：`Tools/ok-extract/src/appearance/properties.rs` 的 `accessory.parts.<slot>.*`
    （`parentKey`／`addMove`／四组颜色／`hideCategory`／`noShake`，见 `:307-308`）、
    换件（`properties.rs:283-310` 的「穿上」那一段，会挑同骨的槽或第一个空槽）、
    `appearance/accessory_ops.rs` 的转移／复制、`appearance/extra.rs` 的 MoreAccessories 槽。
  - 叫法：`FOkSession::AppearanceRequest(Root, 请求 json 路径, 回报 json 路径, Error)` ——
    一个**静态**进入点，读卡器就是这样用的（`Source/OpenKoikatsu/OKGalleryAppearance.cpp:153`）。
    ⇒ **这一条不需要新的 Rust 能力。**
- **缺口**：`FOKSceneCharacter` 里没有「这个角色的外观改过什么」这个栏位，
  `PrepareKey` 自然也没有它。

### E.2 设计
**关键决定（这一问上一份标成「落刀前必答」，这里给答案与理由）：
存「编辑清单」，不存「改好的卡」。**

理由：`FOKSceneCharacter::Card` 是一个**路径**，场景档存的是这个路径。
若改成指到一张 `Saved/` 下的工作卡，场景就不可携（换一台机器打不开，而且 `Saved/` 是可丢弃的，
见 `Docs/STREET_SAVED_DISPOSABLE.md`）。存编辑清单则场景仍然指原卡，编辑跟着场景走。

落点：
1. `FOKSceneCharacter` 加一个栏位
   ```
   /** 这个角色的外观编辑（appearance ops 的 JSON 阵列；空＝照卡片）。改了会重建角色。 */
   UPROPERTY(...) FString AppearanceOps;
   ```
   并加进 `SameState()`（`OKSceneDocument.h:469-473`）与 `PrepareKey`（`OKSceneActor.cpp:511`）。
   **`PrepareKey` 里放它的雜湊，不要放全文**（那个键会被印进 log 与快取键）。
2. 建角色时（`OKSceneActor.cpp:826-831` 的 `Opening` 那条 worker）：
   `AppearanceOps` 非空 ⇒ 先用 `FOkSession::AppearanceRequest` 把原卡 ＋ ops 套成一张暂存卡
   （落在 `Saved/OKStudio/AppearanceWork/<雜湊>.png`，**按 ops 的雜湊当档名，所以同一组编辑只算一次**），
   再用那张暂存卡开 session。空 ⇒ 完全走今天的路（**这一支必须逐位元不变**）。
3. 面板：`SOKStudioPanel.h` 那一页「飾品」下面加一个子页，
   每一栏一列（件、挂点、位移、颜色），改了就往 `AppearanceOps` 追加／取代一笔 op。
   目录（有哪些饰品可选）走 `appearance` 的 `catalog` 动作，和读卡器同一份。
4. MCP：`studio_*` 加一个动作（读：列出这个角色的饰品栏；写：送一批 ops），
   让 `Docs/OK_STUDIO_MCP.md` 那张表补上。

### E.3 分刀
- **E1（管线，没有 UI）**：栏位 ＋ `SameState`／`PrepareKey` ＋ 建角色那条路 ＋ 场景存读 ＋ MCP 的读写动作。
  用 MCP 送一笔 ops 验证。**这一刀最重要，UI 可以晚一轮。**
- **E2（面板）**：那个子页。
- **E3（VNGE／时间轴）**：`OKStudioVnge.cpp` 那边也有一份角色状态的 patch／复制
  （`:1353-1357`、`:1508`、`:2599-2605`、`:2773`）—— **新栏位要进那几处**，
  否则「复制角色」「时间轴的状态 patch」会把它掉在半路。
  **E3 不是可选的**：漏了它是一个沉默的缺陷，而且只在复制角色时发作。

### E.4 守门
- **E1**：
  - 正面（game oracle，照 `OKStudioGameTests.cpp:1019-1047` 那条饰品测试的形状）：
    送一笔「把 slot 3 的挂点改成 `a_n_hand_L`」⇒ 那个部件的世界座标移动 > N cm，
    **而其他部件一个都没动**（**带分母**：动了几个／总共几个）。
  - **`AppearanceOps` 为空那一支逐位元不变**：同一个场景，改动前后建出来的角色
    `PrepareKey` 与部件清单**逐字相同**。
    **反面测试**：把「空就走旧路」那个判断拿掉（一律跑 appearance）⇒ 这一道必须 FAILED
    （它会证明那条新路不是无害的）。
  - 存读：存场景 → 读回来 ⇒ `AppearanceOps` 逐字相同，而且重建出来的部件清单相同。
    **反面测试**：把栏位从场景序列化里拿掉 ⇒ 读回来是空的 ⇒ FAILED。
  - 快取：**同一张卡、同一组 ops 连开两次**，第一次冷、第二次暖 ⇒ 两次的部件清单相同。
    （「升了快取键要有反面测试」那一条：只验冷读等于没验。）
- **E3**：复制一个带 ops 的角色 ⇒ 副本的 `AppearanceOps` 相同且画出来一样。
  **反面测试**：只改 `OKStudioVnge.cpp` 的其中一处、漏掉另一处 ⇒ 必须有一条测试红
  （所以那几处**每一处各一条断言**，不要合成一条）。
- 守不住的：好不好看。人看。

### E.5 先答的问题
- **换件需要目录，目录在工作室里读得到吗**：读卡器的 `catalog` 动作走
  `appearance.rs:158-182`，要一个**游戏根目录**（`root.join("mods")`）。
  工作室开的是 OK 卡，**可能根本没有设游戏目录** ⇒ 那时「换件」没有清单可选。
  ⇒ **先答**：没有游戏目录时这一页显示什么。
  我的建议（要使用者或协调者裁）：**换件那一列在没有游戏目录时停用并说明**，
  其余（挂点、位移、颜色）照常可用 —— 它们不需要目录。
  **这一问只挡 E2 的「换件」那一列，不挡 E1。**
- 工作室的角色可能是从 KStudio 场景汇入的，卡片是转出来的 OK 卡；
  `appearance` 的写入对 OK 卡成不成立 —— **未读**。读卡器那边是对原作卡与 OK 卡都做
  （`bIndependentCards` 两条路都走），但工作室这一侧没有人验过。**E1 的第一个量测就验它。**

### E.6 不做什么
- **不做「对已开的 session 就地换件」**。那是一条新能力（今天任何角色状态改动都是重建），
  而且它会让 Studio 和读卡器两条路漂开。重建慢的话，另立一条效能的工作。
- 不动饰品的显示／隐藏（已经有了）。
- 不把道具挂点（`accessory_point`）那一套混进来 —— 那是「把道具挂到角色」，不是「改角色的饰品」。

---

## F. 这份计画里仍然标「未读」的格子

| 刀 | 哪一格 | 挡什么 |
|---|---|---|
| A3 | 工作室 `filters` 里那些 LUT 的实际格式（`studio-mods` 写下来的 `file` 是什么） | 只挡 A3 |
| B2 | `BodyCollider::direction` 的轴对应、`height` 是全长还是半长、`inside` 的意思 | 挡 B2，**必读** |
| D1 | 整库重建在这台机器上要多久（冷／暖） | 决定 D 的形状，**先做** |
| E1 | `appearance` 的写入对 OK 卡成不成立（工作室这一侧没人验过） | 挡 E1，第一个量测就验 |
| E2 | 没有游戏目录时「换件」这一列怎么办（要裁决） | 只挡 E2 的一列 |

**这五格都很便宜**（四个是读、一个是计时），而且每一格都会改掉它那一刀的形状。
**排工时先把它们做完，再开第一刀。**

---

## G. 共通的规矩（这四条都适用）

- **每一个「0 笔」「没有」「全部」旁边带分母与一个非零的活性证明。**
  这份文件里的两个 0（`ffi.rs` 的 collider、144 个 .cpp 的 `DrawDebug`）都带了。
- **每一道守门都要有它的反面测试，而且反面臂必须编译得过** —— 一个被型别系统保证的断言，
  它的反面臂红在编译器，那道守门从来没被证明抓得到任何东西。
- **守门要守编译器看不见的性质**：`None`、预设值、呼叫顺序、旗标组合、走访顺序。
- **不要用截图当守门**，除非同机位、同状态、同组态，而且**噪声底是那一个矩形自己量的**；
  `changed_px` 只能当旁证（它只数亮度差 > 80 的像素）。
- **一刀落完就量，不要把两刀的改动堆在一次量测里**（尤其 A 与 B 都动 `KKPreviewActor.cpp`）。
- 提交讯息写「驗證：」那一行（`cargo check` × 2 ＋ 两个 UE 目标的结果），
  **每一步的憑據是它自己印出来的那一行**（`test result:`、`GAME_EXIT=`、`EDITOR_EXIT=`），
  不是包装指令的结束码。
