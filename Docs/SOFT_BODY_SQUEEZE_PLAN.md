# 角色软组织被刚体挤压变形：调研与计画（2026-12-24）

这一轮只调研、只写这份文档：没有改任何程式、没有建置、没有启动 Unreal。原始码行号取自 `E:\OpenKoikatsu` 的 `ca9ff514b`（2026-12-24）与引擎 `E:\PhysX\UE5.8` 当下的工作树。标「（推断）」的是读码后的判断，不是程式或文档里写明的事；标「未量测」的数字都还没有人跑过。

## 0. 结论

**推荐主方案：自制的「接触投影＋表面扩散＋体积补偿鼓出」几何形变，加一层黏弹性时间滤波，用 Rust 写在 `Tools/ok-extract`，结果走现成的外部 morph 管线 `AKKPreviewActor::SetPartWrapDeltas` 画出来。** 不用 PhysX 软体，不用神经网络，不改引擎，不改着色器。

理由四条：

1. **画的那一半已经在出货。** 小腹包覆、大腿臀部抖动、衣服盖住胸部，三个功能都是「Rust 算每顶点位移 → 外部 morph set」（`Plugins/KKUnityBundle/Source/KKUnityBundle/Private/KKPreviewActor.cpp:12197-12258`）。挤压只是再多一个求解器、一个新的 set id。
2. **不分卡、零预训练。** 只读「这张卡蒙皮后的顶点＋骨权重」，开卡时算一次区域遮罩；身形滑杆与 ABMX 都只动骨头（`Tools/ok-extract/src/session.rs:3195, 3201-3232, 3621-3622`），所以改身形不必重算遮罩，下一帧就跟上。
3. **所有显卡都能跑。** PhysX 5.11 的 FEM 软体只有 CUDA 路径（`E:\PhysX\PhysX-5.11.0\physx\source\physx\src\NpScene.cpp:1588-1590`），AMD／Intel 显卡没有这个功能。
4. **它不会炸。** 碰撞体是运动学的（位置由指令或动画给），每帧的目标位移是从零算出来的，位移有上限；没有会发散的积分。五根手指同时压，最坏是形状不够自然，不会抖飞。

**退路：粗网格 XPBD（表面粒子或体素格点＋体积约束＋shape matching），同样用 Rust、同样走 `SetPartWrapDeltas`。** 只在主方案通不过验收里「指缝鼓出的自然度」或「贴面滑动的拖拽感」时才换；输入、输出、遮罩、测试脚本全部沿用。

**第一阶段（一到两天）**：读卡器里用指令摆一块平板压左胸，看得到压扁与四周鼓出，MCP 读回压入深度与体积变化。内容见第 7 节。

**需要使用者决定的事**在第 8 节，共八条。

## 1. 现况：谁在算顶点，哪里可以挂

### 1.1 身体 mesh 每帧怎么走

- 身体与头是 UE 的 `USkeletalMesh`，由 UE 自己的 GPU 蒙皮画，没有自订 vertex factory。`OK_SKELMESH=1` 时 Rust 对身体与头跳过 CPU 蒙皮（`Tools/ok-extract/src/session.rs:3901-3905`）。
- 每个部件一个 `UKKRuntimePoseableMeshComponent`，名字 `Skel_N`（`KKPreviewActor.cpp:7187-7197`）；带 morph 的部件另由 `Mouth_N`（`UKKRuntimeSkeletalMeshComponent`）画，`Skel_N` 藏起来（`KKPreviewActor.cpp:7327-7343`）。女角身体开卡时就加了小腹的 morph（`Tools/ok-extract/src/belly_bulge.rs:80`），所以**看得见的女角身体是 `Mouth_N`**（推断）。
- 每顶点 4 根骨（`KKSkeletalBuilder.cpp:930, 946`）。Skin cache 在这个专案是关的（`KKPreviewActor.cpp:7198-7199`；引擎 `r.SkinCache.CompileShaders` 预设 0，`GPUSkinCache.cpp:92-94`），morph 走双缓冲那条路，靠 `Tools/EnginePatches/MorphDoubleBufferRead.patch`。
- 姿势上传：`RefreshSkinnedDisplay`（`KKPreviewActor.cpp:9073`）→ `OKBuildSkelPose`（`:9088`）→ `OKApplySkelPose`（`:9117, 9124`）→ `SyncMouthPose`（`:9130`）。
- 身体顶点数没有常数，随身体 mod 变：8302（`Docs/ERROR_LOG.md:16561`）、9048（`Docs/KK_CARD_COMPAT_PLAN_20261203.md:61`）、9437 与 9823（`Docs/CHARACTER_EDITOR_ERRORS.md:680`）。**所以「所有角色同一个拓扑」不成立**：UncensorSelector 换的身体顶点数不同，任何以顶点编号为键的预计算（模板四面体、按顶点训练的网络）都不能直接用。

### 1.2 已经有的「每帧逐顶点位移」

| 机制 | 位置 | 说明 |
|---|---|---|
| 外部 morph set | `KKPreviewActor.cpp:12197-12258`，宣告在 `KKPreviewActor.h:993` | 每次呼叫重建一个 morph（权重 1）。不同 set id 并存（`:12215`）。空阵列＝清除。 |
| 小腹包覆（最接近的先例） | `Tools/ok-extract/src/belly_bulge.rs:857`（`wrap_deltas`），背景 worker `:899-915` | 身体的皮肤包住一根移动的胶囊，回传顶点编号＋位移与法线变化。 |
| 大腿臀部抖动 | `Tools/ok-extract/src/thigh_jiggle.rs:416`，上传 `KKPreviewActor.cpp:12293-12312` | 开卡时从骨权重切出六个「岛」，每帧弹簧。唯一呼叫者是 `KKPairedPlayback.cpp:182`，**单独的读卡器里不跑**。 |
| 衣服自带骨架的 GPU 位移 | `Plugins/KKCrowdGpuPacking/Shaders/RuntimeDeform.usf`，请求在 `KKPreviewActor.cpp:9386-9393` | compute 蒙皮＋`Displacements` 缓冲。身体目前不走这条。 |
| 材质 WPO 变体 | `Source/OpenKoikatsu/OKHScene.cpp:3915, 4539-4540`（`ok.HScene.Wrap 2`） | 小腹包覆的另一种画法。 |

位移的约定：顶点编号＋Unity 米制位移，**mesh 本地、蒙皮之前**，可带法线变化。要把「摆好姿势后的世界位移」变回去，就对那个顶点的混合蒙皮矩阵求逆（`thigh_jiggle.rs` 的做法，约 `:400-403`）。

已经踩过、必须照着做的坑：

- morph 压缩的误差容许量单位是微米，要用 20（`KKPreviewActor.cpp:12245`）。
- 整组位移都低于容许量时压成 0 个 batch，render thread 的 `InitRHI` 会断言（`:12246-12248`；`Docs/ERROR_LOG.md:7705-7707`）。静止时必须送空阵列清掉，不能送一组很小的数。
- 被换掉的旧 set 要晚四帧左右才释放（`:12209-12214`）。
- 身体的包围盒不看外部 morph，只留 1 cm 余量（`KKRuntimeSkinBounds.cpp:180-195`）；鼓出超过 1 cm 时贴着画面边缘可能被剔除。
- UV 接缝上拆开的顶点要一起动（`belly_bulge.rs` 的 `add` 里有焊接步骤）。
- 不送法线变化，凹陷会被画成平的。

### 1.3 动态骨、verlet、布料

- 身体 DynamicBone_Ver02 只有四条链：左右胸 `cf_d_bust01_L/R`、左右臀 `cf_d_siri01_L/R`（`Docs/CHARACTER_EDITOR_ERRORS.md:678`；参数在 `Tools/ok-extract/src/dbone/ver02.rs:26-38`）。它是骨头层的晃动，另有一个 `crush` 参数按位移缩放骨头（`ver02.rs:613-623`）。
- 碰撞体只有球与胶囊，同一个结构带 `inside` 旗标（`Tools/ok-extract/src/dbone.rs:509-516`）；**没有平面或盒子**，地板是一颗 100 m 的球（`dbone/game_colliders.rs:119`）。
- 手的碰撞体有（自己的手、前臂、上臂胶囊，`game_colliders.rs:97-104`），**手指的没找到**。对方的手臂预设不撞胸（`ok.HScene.BustArmContact 0`，`Plugins/OKPhysXSecondary/Source/OKPhysXSecondary/Private/OKPhysXSecondary.cpp:156-157`）。
- `-OKPhysics=verlet`（`Source/OpenKoikatsu/OKCharacterController.cpp:77-100`）把 `OKPhysXSecondary.Enabled` 设 0，所有链由 ok-extract 自己步进；`Docs/CARD_READER_DREAMGUI.md:65` 说这是读卡器预设。
- 一帧的顺序（`session.rs`）：动画取样 `:3426-3451` → 手型／FK `:3591-3608` → ABMX `:3621` → Studio IK `:3635` → 头部视线与身体 Ver02 `:3678-3679` → 衣物链与 cover 场 `:3683-3721` → 骨架输出 `:3723-3726` → 衣服蒙皮、cover、抖动跟随、布料 `:2944-2975` → UE 上传。读卡器可以让这一整段在 worker 上提前一帧解（`ok.Animation.AsyncNativePose`，`KKPreviewActor.cpp:12402, 12440-12448`）。
- 布料模拟是 `Plugins/OKPhysXSecondary` 的 `OKFlexCloth.cpp`（NvFlex 1.2，预设）与 `OKPhysXCloth.cpp`（`PxDeformableSurface`）。`clothes_gpu.rs/.cpp` 是 D3D11 贴图合成，不是布料（推断，只看了它连结的库）。
- 布料撞的是身体胶囊（`OKFlexCloth.cpp:49`）与 Rust 的皮肤场（`Tools/ok-extract/src/cloth_skin.rs:1-12`，身体顶点抽稀到 1 cm、每帧摆姿势）；那个场只用骨架摆顶点，**看不到 morph 位移**（推断）。
- 「衣服被胸部穿模」的修正有两半：把布往外推（`Tools/ok-extract/src/belly_bulge/cover.rs:51, 769`，GPU 版 `ClothCover.usf`，`ok.ClothGpu 2`）与用 alpha 遮罩切掉穿出来的皮肤（`body_cover.rs`）。
- 皮肤被抖动移动时衣服怎么跟：`thigh_jiggle.rs:51-52`，离皮肤 4 cm 内的布跟着动、1.5 cm 内全跟（`follow_own` `:305`、`cloth_moves` `:339`）。这是「往内凹」时衣服该用的模型；`cover` 只会往外推。

### 1.4 触摸与手

- BodyTouch：滑鼠射线对 10 个手写的球／胶囊（`Source/OpenKoikatsu/OKBodyInteraction.cpp:90-109`），命中后触发全身 IK 反应（`:110-121`）。**胸部的碰撞体标成 `H/Aibu/Hit/muneL/R`，`Area()` 没有对应（`:14-18`），所以现在摸胸什么都不会发生。**
- 1 对 1 的爱抚是按部位按钮选的，不是射线（`OKHScene.cpp:461, 1262`）：播一段 clip、叠她身体的 `front.body` 动画层（`:1009, 1044`）、可以把那一侧的胸／臀链停住（`:1010-1011, 1064`）。胸部「被压下去」目前是动画层做的，骨头被压 0.7～1.8 cm（同组笔记 `e-120fps-caress-hand-scope.md`）。
- 爱抚时男角身体是藏起来的，看得见的手是独立的蒙皮道具 `FKKAnimatedItem`（`OKHScene.cpp:943-946, 1016-1039`）。Rust 那边有 `bone_world(name)`（`Tools/ok-extract/src/skinned_item.rs:52`），**C++ 公开类别没有取骨头的函式（`KKAnimatedItem.h`），要加一个**。
- 角色身上的骨头：`FOkSession::BoneWorldMatrix`（`KKRustExtract.h:325`）。手指骨名 `cf_j_thumb/index/middle/ring/little 01-03 _L/_R`（`Tools/ok-extract/src/mmdd.rs:173-200`）；男角骨架是否都带，没有确认。

### 1.5 控制与读回

- 读卡器新指令：在 `Source/OpenKoikatsu/OKCharacterMCP.cpp:893` 的「Unknown action」之前加一个 `S.Action==...` 分支；`reader_call` 原样转发任意栏位（`Tools/ok-game-mcp/src/control.rs:347, 384`），不必改 schema；只读的指令加进 `control.rs:94` 的清单。
- 现有的几何读回（`OKCharacterMCPGeometry.cpp:16-48`）读的是 `Skel_N`（`:31`），而 morph set 挂在 `Mouth_N`（`KKPreviewActor.cpp:12205, 12250`），**所以它读不到挤压后的形状**（推断）。验收不能靠它；这份计画让求解器自己回报数字。
- 截面量测 `body_sections` 在另一支人物编辑 MCP（`Tools/character_mcp/rust/src/geometry.rs:407`），只有水平面，也不在 ok-game 里。

## 2. 引擎里的 PhysX 5.11 实际接了什么

- PhysX 5.11.0 是 Flex 外挂里的第三方库（`E:\PhysX\UE5.8\Engine\Plugins\GameWorks\Flex\Source\ThirdParty\PhysX58\PhysX58Library.Build.cs`；版本记在 `...\Binaries\ThirdParty\PhysX58\Win64\sdk.json`：5.11.0、CUDA 12.8.1）。它**和 Chaos 并存**，刚体仍然是 Chaos（`TargetRules.Obsolete.cs:25, 37`：「Chaos is always enabled」）。
- 游戏的 `Plugins/OKPhysXSecondary` 自带一份完整的 5.11 标头，已经在用 GPU 场景与 `PxDeformableSurface`（`OKPhysXCloth.cpp:83-125, 130, 303-327`）。

| 功能 | 标头／二进位 | 有谁在用 | 游戏外挂今天能不能用 |
|---|---|---|---|
| GPU 场景（CUDA） | 有（`PhysXGpu.dll` 约 310 MB） | `OKPhysXCloth.cpp`、Flex bridge | 能，NVIDIA 限定 |
| FEM 软体 `PxDeformableVolume`（5.11 里 `PxSoftBody` 已经改名移除） | 有（`PxDeformableVolume.h`、`PxPhysics.h:697`） | **没有人** | 要做工：四面体化、cooking、渲染顶点嵌入、读回 |
| 四面体化 `PxTetMaker`（贴合 `PxTetMakerExt.h:44`、体素 `:59`） | 有 | **没有人** | 要做工；签名里不带 CUDA，看起来在 CPU |
| PBD 粒子 `PxPBDParticleSystem` | 有 | Flex bridge（`PhysX58Fluid.cpp:197`） | 经 Flex 能；粒子布料／刚体缓冲在 5.11 已移除 |
| NvFlex 1.2 布料 | 有（CUDA 与 D3D 两版 DLL） | `OKFlexCloth.cpp:104-150`（先 CUDA 再 D3D11，`:149-150`） | 能，已在用 |
| NvFlex 1.2 shape matching 软体（`NvFlexSetRigids`，`NvFlex.h:696`） | 有，DLL 有汇出 | **没有人**；`OKFlexCloth.cpp:60-91` 没绑这个函式，Ext DLL 也没带进游戏 | 要做工 |

关键限制，全部从原始码确认：

- 软体、可变形表面、粒子，场景不是 GPU 加速就拒绝加入（`NpScene.cpp:1529-1531, 1588-1590`）。**没有 CPU 路径。** `CHANGELOG.md:9` 要求 Volta 以上的 NVIDIA 显卡与 CUDA 12.8 的驱动。
- 软体的顶点位置在 CUDA 内存里（`PxDeformableVolume.h:137, 195`），标头里没有现成的 CUDA→D3D12 共享，要读回 CPU 或自己写互通。
- PhysX 的库与 DLL 被 git 忽略（`PhysX58\.gitignore:1`），新 clone 没有；`E:\PhysX\Build` 已不存在，动 SDK 等于整个重建。

UE 自带的形变技术在这个分支都没被动过，编辑器 DLL 都在，但专案 `.uproject` 一个都没启用：

- **Chaos Flesh**：实验性，自己一个求解器（`ChaosDeformableSolverComponent.cpp:271`），不吃 GPU，碰撞元件只收 static mesh（`ChaosDeformableCollisionsComponent.h:35`），要一份用 Dataflow 做的 flesh 资产。每张卡运行时生成这份资产是自己的大工程。
- **ML Deformer**：在编辑器里用 PyTorch 逐 mesh 训练（`MLDeformerEditorModel.h:169`），运行时核对 mesh 是否就是训练的那个（`MLDeformerModelInstance.cpp:269-303`），输入只有骨头与曲线，没有外部碰撞体。**不合用。**
- **Deformer Graph**：自订 kernel 可以写蒙皮后的位置（`OptimusNode_CustomComputeKernel.h:35`、`OptimusDataInterfaceSkinnedMeshWrite.h:31`），图的编译只在编辑器（`OptimusDeformer.h:303-304`），一个元件只能有一个 deformer（`SkinnedMeshComponent.cpp:2928`），材质要勾 `bUsedWithMeshDeformer`（`Material.h:711`）。可用，但我们的角色材质是运行时组的，要逐一确认。
- **自订 `UMeshDeformer`**（`MeshDeformer.h:18-33`、`SkeletalMeshDeformerHelpers.h:84-105`）：不改引擎就能把外部算好的位置写进顶点缓冲，但蒙皮要自己做。这是第五阶段搬上 GPU 时的候选。
- **外部 morph set**：改权重便宜；改位移就是每次重建一个缓冲（CPU 压缩 `MorphTargetVertexInfoBuffers.cpp:168`、新的静态 GPU 缓冲、每个 set 多一个 compute pass `SkeletalRenderGPUSkin.cpp:1555-1577`），没有原地更新。**这条路每帧的成本没有人量过**，是主方案最大的未知数，第一阶段就要量。

## 3. 外部做法

查不到的写在第 3.6 节，没有编。

### 3.1 PhysX 5 FEM 软体与 PBD

- 5.6（2025-04）起 GPU 原始码以 BSD-3 开放：<https://www.cgchannel.com/2025/04/nvidia-open-sources-physxs-gpu-simulation-code>
- 文档明写软体只支援 GPU、用 CUDA：<https://nvidia-omniverse.github.io/PhysX/physx/5.4.0/docs/SoftBodies.html>
- 两套四面体：碰撞用贴合网格，模拟用体素网格（示例取最长轴 20 格）；渲染顶点嵌入四面体；设逆质量 0 的顶点当运动学目标（文档说主要用来跟随动画角色）；材质的 Poisson 比到 0.5 为完全不可压；cooking「可能很慢」：<https://nvidia-omniverse.github.io/PhysX/physx/5.5.1/docs/DeformableVolume.html>

### 3.2 XPBD 与位置法

- Small Steps（Macklin 2019）：n 个子步各迭代一次，优于一大步迭代 n 次：<https://diglib.eg.org/handle/10.1145/3309486-3340247>
- Ten Minute Physics 第 12 课：高模显示网格嵌进低模四面体，例子是 6 万三角面只模拟约 3000 个四面体：<https://matthias-research.github.io/pages/tenMinutePhysics/12-softBodySkinning.pdf>
- 约束式稳定 Neo-Hookean（Macklin & Müller 2021），体积当硬约束：<https://matthias-research.github.io/pages/publications/neohookean.pdf>
- 只用表面三角形的体积约束，不要四面体（Diziol 2011）：<https://diglib.eg.org/handle/10.2312/SCA.SCA11.237-246>
- Position-Based Skinning（2015）：先 LBS 再用 PBD 补体积与抖动：<https://diglib.eg.org/handle/10.1111/cgf12533>
- Vertex Block Descent（2024）与 Augmented VBD（2025）：<https://arxiv.org/abs/2403.06321>、<https://graphics.cs.utah.edu/research/projects/avbd/>
- Fast Projective Skinning（2019）：实时蒙皮＋碰撞＋体积层，README 建议模拟顶点 3000～5000；GPL、GPU 版要 CUDA，只能读懂后重写：<https://github.com/mbotsch/FastProjectiveSkinning>
- 可移植的约束公式库（MIT）：<https://github.com/InteractiveComputerGraphics/PositionBasedDynamics>；VBD 参考实作（Apache-2.0）：<https://github.com/AnkaChan/Gaia>

### 3.3 几何法（不模拟）

- **时间无关的弹性—刚体接触形变器**（Brunel 等，I3D 2020）：每帧从零算，先求接触面让弹性体贴上去，再加可调体积守恒的鼓出。没有公开程式：<https://camillebr.github.io/Project_ElasticRigid.html>；2021 的延伸（弹性体互碰）：<https://camillebr.github.io/Project_Elastic.html>。**这是和主方案最像的已发表做法。**
- Implicit Skinning（SIGGRAPH 2013），用隐式曲面处理接触与鼓起：<https://www.irit.fr/recherches/VORTEX/publications/rendu-geometrie/SIG2013_Vaillant_et_al.pdf>
- Regularized Kelvinlets（Pixar，SIGGRAPH 2017）：弹性基本解的闭式，Poisson 比 0.5 时不可压，自带「压下去旁边鼓起」：<https://graphics.pixar.com/library/Kelvinlets/paper.pdf>。有专利 US10586401：<https://patents.google.com/patent/US10586401>。它解的是无限介质，不认识骨头与胸壁，也没有接触约束。
- Direct Delta Mush（EA SEED 2019）：<https://www.ea.com/seed/news/siggraph2019-direct-delta-mush>
- VRChat 的 PhysBones squish 只是骨链缩短，官方 wiki 说绑在骨上的几何不会被压扁：<https://wiki.vrchat.com/wiki/PhysBones>。Motchiri Shader（Booth 贩售）用接触胶囊检测手指、按遮罩在着色器里挤压，文档没写体积怎么算：<https://wataame89.github.io/documents-wataameya/en/motchiriShader/intro>

### 3.4 神经网络

- 参考展示的原话只有一句：「Real-time breast simulation in Unreal Engine 5 based on neural network to preserve the volume」（开发者 Patreon 帖标题 Interactive Breast Simulation：<https://www.patreon.com/ProjectH/posts/interactive-178537446>，原帖 403，只拿到摘要）。**网络结构、训练资料、是否逐角色训练、性能，全部查不到。**
- 我的推断（不是事实）：最可能是「离线 FEM 生成资料，小网络由姿势、重力方向、接触描述预测一组低维修正（morph 或子空间系数）」。那款游戏的角色数量少，逐角色训练可行；我们不行。
- 相关文献：
  - Contact-Centric Deformation Learning（SIGGRAPH 2022），以碰撞体为中心学接触形变场：<https://dancasas.github.io/docs/romero_SIGGRAPH2022.pdf>
  - General Collider Descriptors（SIGGRAPH Asia 2023），运行时支援没见过的碰撞体形状：<https://crisrom002.gitlab.io/projects/ColliderDescriptorsLearning>。这两篇都是逐物体训练。
  - SoftSMPL（2020），能跨体型，但只做运动引起的抖动、不处理接触：<https://arxiv.org/abs/2004.00326>
  - Neural-Augmented Kelvinlet（2025），解析先验＋网络学 FEM 残差：<https://arxiv.org/abs/2506.08043>
  - UE ML Deformer 文档（至少 3000 帧训练、逐角色）：<https://dev.epicgames.com/documentation/en-us/unreal-engine/ml-deformer-framework-in-unreal-engine>
- 能不能做成不分卡的通用模型：原则上只有「以局部接触描述子为输入、输出相对解析基底的残差」这一类可以，而且因为我们的身体 mod 拓扑不同（第 1.1 节），不能按顶点编号训练。训练资料要自己用离线 FEM 在身形空间里取样生成（引擎树里的 `PxDeformableVolume` 在开发机的 NVIDIA 卡上可以当资料生成器）。成本高、没有可抄的实作。

### 3.5 UE 生态里的现成品

- Chaos Flesh 文档自己说高分辨率四面体跑不了实时，运行时用低分辨率加离线缓存：<https://dev.epicgames.com/documentation/unreal-engine/chaos-flesh-overview>
- Kawaii Physics（MIT）是骨头层的伪物理，不做表面压痕：<https://pafuhana1213.github.io/KawaiiPhysics-Portal/en/docs>
- UE5 里的 Neo-Hookean XPBD 范例（无许可、三年没更新，只能参考）：<https://github.com/asaia/Softbody_Physics_UE5>
- 没有找到任何「Deformer Graph 做碰撞挤压」的社区 kernel，也没有找到同时满足「刚体接触＋体积守恒鼓出＋UE5＋不逐角色训练」的开源实作。
- Koikatsu 系的插件（PregnancyPlus、Pushup）都是滑杆驱动，不是接触驱动：<https://github.com/thojmr/PregnancyPlus>

### 3.6 查过但没查到的

参考展示的任何技术细节；PxTetMaker 与 cooking 的耗时、PhysX 软体的帧耗时；约 1 万三角面的四面体化实测时间（只有 Thingi10k 的平均：TetGen 约 2 秒、fTetWild 约 38 秒，<https://arxiv.org/pdf/2109.14434>）；Brunel 两篇与 Fast Projective Skinning 的计时表；Dead or Alive「Soft Engine」的技术资料；VaM 软体物理的底层实现；任何具名游戏用上述方法做肉感的公开说明。

## 4. 各方案

### A. PhysX 5.11 FEM 软体（`PxDeformableVolume`）

- 准备：每张卡开卡时把胸、臀、腹、大腿各切成闭合区域，体素四面体化＋cooking，算渲染顶点嵌入，把贴骨的四面体顶点设成运动学目标。耗时没有资料，NVIDIA 自己的文档说可能很慢；能不能压在几百毫秒内，**不知道**。
- 每帧：GPU 上解，结果读回 CPU 再送 morph，或自己写 CUDA→D3D12 互通。和布料的 FleX／PhysX GPU 场景抢同一张卡。
- 物理最正确：久按与回弹、指缝鼓出、板边板角都是它的本行。
- **致命处：只有 NVIDIA 显卡能跑。** 另外引擎里没有任何先例程式，库又被 git 忽略、重建代价大。
- 结论：不当主方案也不当退路。可以留作「开发机上生成参考解／训练资料」的工具。

### B. NvFlex 1.2 shape matching

- 有 D3D 版，不限 NVIDIA（AMD 实跑没有验证）。专案已经载入这套库做布料。
- 每张卡开卡时要在区域里撒粒子、分 cluster（`NvFlexExtCreateSoftFromMesh`，`NvFlexExt.h:520`；Ext DLL 还没带进游戏）。标头注明一个粒子不该属于多个 rigid（`NvFlex.h:680`），软硬过渡不好调。
- 2017 年的闭源二进位，没有原始码可修；shape matching 没有显式的体积守恒，鼓出靠粒子互斥。
- 结论：能做，但押在一套不会再更新的二进位上，体积行为不可控。不推荐。

### C. 自制粗网格 XPBD（退路）

- 准备：开卡时在每个区域建体素格点或抽稀的表面粒子（几百到两千个），贴骨的一层钉在骨头上，其余用距离＋体积（整体与局部）＋shape matching 约束；渲染顶点按权重跟格点。全是 Rust 里的纯几何，量级上是毫秒，**未量测**。
- 每帧：2000 粒子 × 4 子步，在一条 worker 上是一两毫秒的量级，**未量测**。
- 能给真正的动态：回弹过冲、久按后的蠕变、滑动时的摩擦拖拽。
- 风险：要调参才不抖（静止基准那一格最难过）；多指同时深压时约束互相打架，迭代数不够会软塌或穿透。
- 结论：退路。输出格式与主方案相同，可以在同一个 `squeeze` 模组里换求解器。

### D. 几何接触形变＋时间滤波（主方案）

每帧对每个区域做四步，全部在 Rust、在姿势解算那一段里（和 `thigh_jiggle::solve_step`，`thigh_jiggle.rs:325`，同一个位置，所以读卡器的提前一帧解算也带着它，不多一帧延迟）：

1. **接触投影。** 碰撞体用解析的有号距离：球、胶囊、圆角盒（平板，带边与角）、环（束带）。顶点落在碰撞体里就沿距离梯度推到表面；多个碰撞体取并集，Gauss-Seidel 扫两三轮，解决「被这根手指推出去又进了那根」。压入量以该顶点的「肉厚」封顶（开卡时由骨头代理胶囊算出，`dbone.rs:1489` 那组）。
2. **表面扩散。** 以接触顶点为固定值，在区域的 mesh 邻接上做几轮 Laplacian 平滑，让凹陷边缘圆滑地过渡到没动的皮肤；区域边界由骨权重遮罩压回零。
3. **体积补偿。** 算凹进去的体积 ΔV（位移·法线 × 顶点面积），按「离接触边缘近、朝外、遮罩内」的权重把 ΔV × 守恒比例沿法线分给没被压住的顶点，再做一次第 1 步把鼓进碰撞体的顶点推回来。指缝里的顶点没被压住又紧邻接触边缘，所以鼓出来的正是指缝。
4. **时间滤波。** 每个顶点的实际位移用一个二阶阻尼弹簧追目标（回弹），外加一个慢变量记「被压了多久」（蠕变，秒级时间常数）：久按放开后凹痕慢慢回来，短按立刻弹回。被压住的顶点在滤波后再投影一次，不会因为滤波落后而穿进碰撞体。位移全部低于阈值时送空阵列。

然后把世界位移乘回每个顶点的蒙皮逆矩阵，连同由变形后邻居重算的法线，交给 `SetPartWrapDeltas`（新的 set id）。

- 准备：开卡时由骨权重切区域（胸 `cf_j_bust*`／`cf_s_bust*`、臀 `siri`、腹、大腿，和 `thigh_jiggle` 切岛同一种做法）、建邻接与顶点面积、算肉厚。不读顶点编号以外的东西，身体 mod 换了拓扑照样成立；耗时量级是毫秒，**未量测**。不存任何每张卡的快取。
- 每帧：胸部区域约两千顶点 × 十几个碰撞体的距离计算，加十轮邻接平滑，量级远小于 1 ms，**未量测**。已知的对照：小腹包覆动约 1300 个顶点、一条 worker 上 5～9 ms（`Docs/H_SCENE_120FPS_PLAN.md:31, 759`），但那个算法重得多。
- **真正的未知数是画的那一半**：`SetPartWrapDeltas` 每次重建 morph 缓冲的成本没人量过。若它在 120 FPS 下吃不消，对策依序是：只在位移变化超过阈值时才重送；改走材质 WPO 读位移贴图（`ok.HScene.Wrap 2` 的先例）；最后才是自订 `UMeshDeformer`。
- 显存：每个 set 一个按顶点的缓冲，几十 KB，可以忽略。
- 它不是物理模拟：没有惯性波、没有真正的摩擦。贴面滑动时凹痕跟着板走，皮肤不会被「带着走」；要这个效果得加接触锚点与摩擦锥（有状态，但仍然简单），放在第二阶段的选做。
- 和 Kelvinlets 的关系：这里用的是 mesh 上的扩散与体积重分配，不用 Kelvinlet 的闭式解，避开那条专利（这是我的判断，不是法律意见）。

### E. 神经网络

- 逐角色训练的那一类（ML Deformer、ZivaRT、Contact-Centric）直接违反「不分卡」。
- 通用模型在理论上可行（局部描述子输入、残差输出），但没有可抄的实作，要先建一个离线 FEM 资料工厂，再训练、再写 compute shader 推理。而它要学的「相对解析基底的残差」，前提是先有方案 D。
- 结论：现在不做。方案 D 做完、验收通过后，若使用者仍觉得形状不够真，再评估当画质升级。

### F. Chaos Flesh／ML Deformer／Deformer Graph

见第 2 节。Chaos Flesh 与 ML Deformer 不合用；Deformer Graph 与自订 `UMeshDeformer` 是「把方案 D 的后几步搬上 GPU」时的候选位置，不是另一个方案。

## 5. 对照使用者的验收矩阵

「○」＝做得到，「△」＝做得到但要调或有条件，「✕」＝做不到或代价不合理。全部是设计判断，没有一格是量出来的。截图里没有 P9～P11 与 P19，这里不猜它们是什么。

| 格 | A PhysX FEM | B FleX | C XPBD（退路） | D 几何＋滤波（主） | E 神经 |
|---|---|---|---|---|---|
| P0 静止基准（不抖） | △ 求解器残差会微动，要休眠 | △ | △ 要调阻尼与休眠 | ○ 没接触时输出是空的 | ○ |
| P1 隔空掠过（不动） | ○ | △ 粒子有碰撞余量 | ○ | ○ 距离大于零就是零 | △ 取决于训练资料 |
| P2／P12 三阶慢压 | ○ | △ | ○ | ○ 压入量直接来自几何，单调 | △ |
| P3／P13 久按与短按 | ○ 要黏弹性材质参数 | △ 有 creep 参数 | ○ | △ 靠滤波的两个时间常数，是「像」不是「算出来的」 | △ 要循环网络 |
| P4／P5／P14／P15 板倾斜 | ○ | ○ | ○ | ○ 圆角盒的距离场本来就带朝向 | △ |
| P6／P16 三轴交错 | ○ | △ | △ 快速变向时迭代要够 | ○ 无状态，不累积误差 | △ |
| P7／P17 贴面滑动 | ○ 有摩擦 | ○ | ○ 有摩擦 | △ 凹痕跟着走，没有皮肤被拖的感觉；加锚点可补 | △ |
| P8／P18 板边与板角 | △ 受四面体分辨率限制 | △ 受粒子间距限制 | △ 受格点间距限制 | ○ 直接在渲染顶点上投影，锐度只受 mesh 密度限制 | △ |
| P20 全身巡检（小腹） | △ 每多一个区域多一份四面体 | △ | ○ | ○ 多一个遮罩而已 | ✕ 每个部位都要资料 |
| P21 大腿束带 | ○ | △ | ○ | ○ 环形碰撞体往内勒，上下鼓出由体积补偿给 | ✕ |
| 每张卡的准备 | 四面体化＋cooking，耗时不明 | 撒粒子＋分 cluster | 格点，毫秒级（未量测） | 遮罩＋邻接，毫秒级（未量测） | 无（若通用模型存在） |
| 显卡限制 | **仅 NVIDIA** | D3D 版理论上不限 | 无 | 无 | 无 |
| 五指稳定性 | △ 深压会翻转四面体 | △ | △ | ○ 有上限、不发散 | △ |

## 6. 并存：动态骨、衣服、多碰撞体

**动态骨谁先谁后。** 动态骨先（`session.rs:3678-3679`），挤压在骨架输出之后、对已经晃过的顶点位置做。两个问题与对策：

- 被压住时胸还在晃，皮肤会在手底下滑。对策是按接触量把那一侧的链停住或加阻尼，现成的开关在 1 对 1 里已经有（`OKHScene.cpp:1010-1011, 1064` 的 `HoldHerDynamics`）。
- 整只手把整个胸推向一边，这是骨头层的事，不该让表面位移去扛（会超过肉厚上限）。第二阶段把手／板的碰撞体也加进胸与臀的 Ver02 链（`ver02.rs:373-385`）。**这里有前车之鉴**：2026-10-23 胸臀和自己身体胶囊相撞时「凹进去又抖」，后来关掉了（`Docs/PHYSX_ERRORS.md:427-432`），规矩是加碰撞前先和原作的求解器对照。所以这一项做成可开关，预设关，验收过了才开。
- 1 对 1 的爱抚现在靠 `front.body` 动画层把胸骨压下去 0.7～1.8 cm。挤压做进去之后两者会叠加。要不要保留动画层，是使用者要决定的事（第 8 节第 4 条）。

**衣服。** 位移清单同时喂两个现成的东西：往外鼓的部分给 `cover_deltas`／`set_cover`（`belly_bulge/cover.rs:769, 51`），往内凹的部分用 `thigh_jiggle` 那套「4 cm 内跟着动、1.5 cm 内全跟」（`thigh_jiggle.rs:51-52, 305, 339`），把它从只认抖动的岛推广成认任何皮肤位移。隔着衣服摸时，接触应该从布的外表面算起：把每个皮肤顶点上方的布厚（跟随表里已经有皮肤到布的距离）加到碰撞判定上。模拟的裙子与袖子（FleX）则要让 `cloth_skin.rs` 的皮肤场带上位移，否则布会穿进凹痕或浮在鼓包上；放在第三阶段。

**多个碰撞体。** 五根手指＝15 个指节胶囊＋一个手掌圆角盒。并集距离取最小值，梯度取最深的那个，扫两三轮。因为每帧目标从零算、位移以肉厚封顶，最坏情况是两指之间的顶点被两边同时推、停在中间，不会振荡。

## 7. 分阶段

每个阶段的验收都用 `Tools/ok-game-mcp` 跑，碰撞体由指令摆放与推进，不碰真实滑鼠；每支测试带一个反面测试（把功能关掉，确认同一步真的 FAIL），照 `Docs/MEASUREMENT_RULES.md`。

### 第一阶段：读卡器里一块平板把胸压扁（一到两天）

做什么：

- 新档 `Tools/ok-extract/src/squeeze.rs`：胸部区域遮罩、邻接、顶点面积、肉厚；一个圆角盒碰撞体；第 4 节 D 的第 1～3 步（无状态，先不做时间滤波）；回传位移清单与一组统计（接触顶点数、最大压入深度、凹入体积、鼓出体积、区域体积相对静止的比值、求解毫秒）。
- FFI 与 C++：`ffi.rs`、`include/ok_extract.h`、`KKRustExtract.h/.cpp` 各加一组函式；`KKPreviewActor` 加 `UpdateSqueeze`，在读卡器的 tick 里呼叫，结果送 `SetPartWrapDeltas`（新 set id）；画一块半透明的调试平板。
- 控制：`OKCharacterMCP.cpp` 加 `squeeze_set`（碰撞体种类、在她骨架空间里的位置与朝向、尺寸）与只读的 `squeeze_stats`；CVar `ok.Squeeze 0/1`。
- 测试 `Tools/tests/squeeze_smoke.lua`：开一张固定的卡，跑 P0（无碰撞体：统计全零、截图与基准相同）、P1（平板离胸 2 cm 掠过：统计全零）、P2（压入 1／2／3 cm 三阶：最大深度逐阶增加、凹入与鼓出体积之比落在设定的守恒比例附近、截图与基准不同）；反面测试是 `ok.Squeeze 0` 下 P2 必须 FAIL。

看得见的成果：读卡器里平板压上左胸，压住的地方变平，四周鼓出来。

同时量三个数，决定后面的路：求解毫秒、`SetPartWrapDeltas` 的毫秒、开关前后的帧率。

注意：这一阶段会动 `KKPreviewActor.cpp`、`ffi.rs`、`lib.rs`，都是三组共用、而且此刻有别人未提交改动的档（`git status` 里就有）。要等那些改动提交，或由协调者排时段；提交前照规矩跑 `cargo check`（含 `--no-default-features`）并建 `OpenKoikatsu` 与 `OpenKoikatsuEditor` 两个目标。

### 第二阶段：整张矩阵（三到五天）

- 时间滤波（回弹与蠕变）；胶囊、球、环形碰撞体；多碰撞体；臀、小腹、大腿区域；法线重算；包围盒余量；接触时停住动态骨链。
- 可选：接触锚点与摩擦（贴面滑动的拖拽感）；手／板碰撞体进 Ver02 链（预设关）。
- 验收：把使用者那份矩阵逐格写成 `Tools/tests/squeeze_matrix.lua`，每格一段指令化的碰撞体轨迹＋截图＋统计断言。P3 断言的是「放开后凹痕深度随时间的曲线」：短按 0.2 秒内回到 5% 以下，久按 5 秒后放开在 0.5 秒时仍留有可量的残余。
- 这一阶段结束时决定：主方案过关就继续；指缝鼓出或滑动过不了使用者的眼，就在同一个模组里换成方案 C 的求解器。

### 第三阶段：衣服跟着变形（两到三天）

- 鼓出走 `cover`，凹入走推广后的跟随；隔着衣服的接触厚度；`cloth_skin.rs` 的皮肤场带位移。
- 验收：穿着紧身衣与胸罩各跑 P2、P7，断言「穿出布面的皮肤顶点数为零」（Rust 里量），加截图。

### 第四阶段：接进 1 对 1（三到五天）

- `FKKAnimatedItem` 加取骨头的函式，爱抚的手与手指道具每帧变成胶囊；其他 H 姿势里男角自己的手；BodyTouch 的滑鼠射线变成一颗指尖球（顺便补上胸部碰撞体没有对应的缺口，第 1.4 节）。
- 和 `front.body` 动画层的关系照使用者的决定处理。
- 验收：`pair_call` 进爱抚、摸左胸，统计里接触顶点数大于零、最大压入在合理范围；用 e-120fps 那条线的基准场景量帧时间，挤压开关前后的差要在预算内。

### 第五阶段：视量测结果

- 若 morph 重建是瓶颈：改走 WPO 位移贴图或自订 `UMeshDeformer`。
- 街区用的是另一条姿势路径（`Plugins/KKRuntimePose`，`Docs/CLOTH_PHYSX_HANDOFF_20261121.md:423`），`AKKPreviewActor` 上的这层只涵盖读卡器、1 对 1 与 Studio；街区要不要，另议。
- 神经网络残差：只有使用者明确要才开工。

## 8. 需要使用者决定的事

1. **接受主方案是「几何形变＋时间滤波」而不是真物理模拟或神经网络吗？** 我的建议是接受，先看第一、二阶段的画面再说。
2. **能不能接受某些效果只有 NVIDIA 显卡有？** 若不能（我的建议），PhysX FEM 软体就不进游戏。
3. **范围先做读卡器、1 对 1、Studio，街区以后再说，可以吗？**
4. **1 对 1 爱抚现有的 `front.body` 动画层**：挤压做进去之后是保留并叠加、调低，还是关掉改由挤压全权负责？我的建议是先保留、把挤压当作它上面的细节，实测后再定。
5. **柔软度从哪来**：建议直接吃卡片上的胸部柔软度滑杆（已经是即时生效的设定），臀、腹、大腿各给一个全域预设；还是要在读卡器里各自多一组滑杆？
6. **贴面滑动要不要「皮肤被带着走」的摩擦感**（第二阶段的可选项）。
7. **神经网络那条路要不要排进去。** 我的建议是不排，参考展示的做法查不到，而且它的前提是先有主方案。
8. **验收矩阵里截图上没有的 P9～P11 与 P19 是什么**，以及验收用哪一张卡当标准。

## 9. 风险

- **画的成本未知。** 每帧重建 morph 缓冲在 120 FPS 下行不行，没有人量过；第一阶段就量，不行有三层对策（第 4 节 D）。
- **共用的热档。** `KKPreviewActor.cpp`、`ffi.rs`、`session.rs` 三组都在改；照 `git commit -o` 的规矩，别人有未提交改动时不碰。
- **这是「像」不是「对」。** 没有内部应力，极端深压（超过肉厚）只能封顶，碰撞体会穿进去。1 对 1 的手是动画驱动的，这种情况本来就会发生，要在统计里报出来而不是藏住。
- **两个系统叠加。** 动态骨、`front.body` 动画层、挤压都会动胸部，调不好就是重复下压或互相抵消；对照原作的画面定预设值。
- **验收靠求解器自己报数。** 现成的几何读回看不到 morph（第 1.5 节），所以数字来自求解器内部；截图比对是独立的第二条证据，两者都要过。
