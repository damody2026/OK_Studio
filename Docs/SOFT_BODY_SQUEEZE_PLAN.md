# 角色软组织被刚体挤压变形：调研与计画（2026-12-24）

## 2026-12-24 暂停（同日已解除）

**这项工作暂停，等使用者回来决定。在那之前不实作、不拍图、不跑验收、不另挑卡、不继续设计。**

**同日更新：使用者回来后决定重挑成年角色的验收卡。** 候选卡写在第 10A 节，每一张都看过出处与画面。**使用者已确认第 10A 节的三张卡（原话：「可以，就這三張」），暂停解除**：第一阶段照第 11 节继续，验收卡用第 10A 节的三张。下面作废的五张卡维持作废，「先确认是成年角色再看数字」那条规矩继续有效，这一段其余文字留作纪录。

原因：F 组拍图前看了第 10 节三张验收卡的画面。`C002` 是小学生年纪的角色，`C023` 是高中生，`C045` 看不出年龄。这个功能要接进 1 对 1 爱抚；未成年或看起来未成年的角色不能拿来做压胸的画面与验收。

错在挑卡的流程：第 10 节的卡是写这份文档的对话只按胸围滑杆与柔软度的数字挑的，没有看卡上的角色是谁、几岁、长什么样。数字挑不出这件事。

因此：

- **第 10 节的三张验收卡（`C002`、`C045`、`C023`）与两张备用卡（`C019`、`C026`）全部作废。** 备用卡同样只看过数字，没有确认过角色，一并作废。第 11.4 节里「对第 10 节的三张卡各跑一遍」与断言顶点数 9080／9727／9080 的部分跟着失效。已经用这些卡得到的数字（第 4 节的求解时间与体积比、第 10 节的顶点数）只说明求解器在这几个 mesh 上的行为，不能当验收结果，也不要再用这些卡重跑或拍图。
- **之后挑卡，第一步是确认角色是成年人，而且看起来是成年人**：要看卡的资料（角色设定、年龄、出处）与画面，两样都看，不能只看数字；有一样说不准的就不用。确认过了才轮到胸围、柔软度、身体拓扑这些条件。挑谁、由谁确认，等使用者决定。
- 这条不只管验收卡：这个功能做出来的任何截图、影片、示范，用的角色都照同一条。

各树停在的提交（协调者 2026-12-24 给的清单；哪一笔是什么，只有标了的两笔是这份文档确知的）：

| 树 | 提交 | 状态 |
|---|---|---|
| C | `1234df7c4`、`0fd9d08fd` | `0fd9d08fd` 是求解器 `squeeze.rs` |
| F | `831a20718`、`b8e4bc7e6`、`9dccb1e3d`、`d7f96569e` | `831a20718` 是假位移量测 |
| E | 只有这份文档 | 没有程式改动 |

`ok.Squeeze` 预设是 0，所以已经合进去的程式在任何模式下都不会自己动作。

下面的内容是暂停之前的计画，保留原样供之后接手；其中第 10 节已作废。

这一轮只调研、只写这份文档：没有改任何程式、没有建置、没有启动 Unreal。原始码行号取自 `E:\OpenKoikatsu` 的 `ca9ff514b`（2026-12-24）与引擎 `E:\PhysX\UE5.8` 当下的工作树。标「（推断）」的是读码后的判断，不是程式或文档里写明的事；标「未量测」的数字都还没有人跑过。

**2026-12-24 追记**：第一阶段开工后，C 组（求解器，C 树 `0fd9d08fd`）与 F 组（假位移量测，F 树 `831a20718`）回报了实测数字，已写进第 2、4、9、10、11 节对应的地方，并注明是哪一组回报的。那些数字是他们量的，不是写这份文档的对话量的。

## 0. 结论

**推荐主方案：自制的「接触投影＋表面扩散＋体积补偿鼓出」几何形变，加一层黏弹性时间滤波，用 Rust 写在 `Tools/ok-extract`，结果走现成的外部 morph 管线 `AKKPreviewActor::SetPartWrapDeltas` 画出来。** 不用 PhysX 软体，不用神经网络，不改引擎，不改着色器。

理由四条：

1. **画的那一半已经在出货。** 小腹包覆、大腿臀部抖动、衣服盖住胸部，三个功能都是「Rust 算每顶点位移 → 外部 morph set」（`Plugins/KKUnityBundle/Source/KKUnityBundle/Private/KKPreviewActor.cpp:12197-12258`）。挤压只是再多一个求解器、一个新的 set id。
2. **不分卡、零预训练。** 只读「这张卡蒙皮后的顶点＋骨权重」，开卡时算一次区域遮罩；身形滑杆与 ABMX 都只动骨头（`Tools/ok-extract/src/session.rs:3195, 3201-3232, 3621-3622`），所以改身形不必重算遮罩，下一帧就跟上。
3. **所有显卡都能跑。** PhysX 5.11 的 FEM 软体只有 CUDA 路径（`E:\PhysX\PhysX-5.11.0\physx\source\physx\src\NpScene.cpp:1588-1590`），AMD／Intel 显卡没有这个功能。
4. **它不会炸。** 碰撞体是运动学的（位置由指令或动画给），每帧的目标位移是从零算出来的，位移有上限；没有会发散的积分。五根手指同时压，最坏是形状不够自然，不会抖飞。

**退路：粗网格 XPBD（表面粒子或体素格点＋体积约束＋shape matching），同样用 Rust、同样走 `SetPartWrapDeltas`。** 只在主方案通不过验收里「指缝鼓出的自然度」或「贴面滑动的拖拽感」时才换；输入、输出、遮罩、测试脚本全部沿用。

**第一阶段（一到两天）**：读卡器里用指令摆一块平板压左胸，看得到压扁与四周鼓出，MCP 读回压入深度与体积变化。内容见第 7 节。

**使用者已经决定的事**在第 8 节（2026-12-24）；三张验收卡在第 10 节；第一阶段三组各自照着做的接口约定在第 11 节。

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
- **外部 morph set**：改权重便宜；改位移就是每次重建一个缓冲（CPU 压缩 `MorphTargetVertexInfoBuffers.cpp:168`、新的静态 GPU 缓冲、每个 set 多一个 compute pass `SkeletalRenderGPUSkin.cpp:1555-1577`），没有原地更新。**这条路每帧的成本没有人量过**，是主方案最大的未知数，第一阶段就要量。**追记（F 组实测，`ok.Squeeze.Fake`，F 树 `831a20718`）：2000 个顶点每帧重建，上传那一次呼叫 0.13 ms，game thread 加 render thread 一共多 0.22 ms；全身顶点上传 0.40～0.45 ms。** 低于第 11.2 节定的 1.0 ms 停点，所以外部 morph 这条画法在 120 FPS 下可以用，不必换。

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
- 每帧：胸部区域约两千顶点 × 十几个碰撞体的距离计算，加十轮邻接平滑，量级远小于 1 ms，**未量测**。已知的对照：小腹包覆动约 1300 个顶点、一条 worker 上 5～9 ms（`Docs/H_SCENE_120FPS_PLAN.md:31, 759`），但那个算法重得多。**追记（C 组实测，C 树 `0fd9d08fd`）：五张卡各压 1、2、3 cm，求解最多 1.1 ms；鼓出与凹入的体积比 0.89～0.91；区域体积最多少 1.8%。** 比上面估的「远小于 1 ms」慢，仍在第 11.4 节 4.0 ms 的门槛内。
- **画的那一半原本是最大的未知数，F 组已经量了**（数字在第 2 节末）：每帧重建 morph 缓冲在 2000 顶点时 game＋render 多 0.22 ms，可以接受。原先准备的三层对策（只在位移变化时重送、改走材质 WPO、自订 `UMeshDeformer`）里，第一层已经是约定（`revision` 不变就不重送，第 11.2 节），后两层目前用不上。
- 显存：每个 set 一个按顶点的缓冲，几十 KB，可以忽略。
- 它不是物理模拟：没有惯性波、没有真正的摩擦。贴面滑动时凹痕跟着板走，皮肤不会被「带着走」；要这个效果得加接触锚点与摩擦锥（有状态，但仍然简单）。使用者已决定要做，排在第二阶段的必做项，带一个可调的摩擦参数（第 8 节第 6 条）。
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
- **必做：贴面滑动的摩擦**（使用者 2026-12-24 决定）。被压住的顶点记住上一帧在碰撞体表面上的接触点（锚点）；碰撞体沿切向移动时，锚点带着顶点走，切向位移超过「摩擦系数 × 压入深度」就滑开。切向位移和法向凹陷一样经过表面扩散，所以周围的皮肤被一起带着走。参数是 `OkSqueezeParams.friction`（0＝现在的无摩擦，1＝几乎不滑），第一阶段的结构里已经留了位置；读卡器从 `squeeze_set` 的 `params.friction` 给，另有 CVar `ok.Squeeze.Friction`（预设 0.5）。
- 可选：手／板碰撞体进 Ver02 链（预设关）。
- 验收：把使用者那份矩阵逐格写成 `Tools/tests/squeeze_matrix.lua`，每格一段指令化的碰撞体轨迹＋截图＋统计断言。P3 断言的是「放开后凹痕深度随时间的曲线」：短按 0.2 秒内回到 5% 以下，久按 5 秒后放开在 0.5 秒时仍留有可量的残余。P7／P17 断言的是「接触顶点的切向位移」：`friction` 0.5 时板滑 2 cm，接触顶点的平均切向位移要大于 2 mm 且小于 2 cm（被带着走、但会滑开）；`friction` 0 时必须是 0（这同时是 P7 的反面测试）。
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

## 8. 已决定的事（使用者，2026-12-24）

使用者的原话：「1 接受 2 接受 3 可以 4 保留 5 用卡片的胸部柔軟度 6 要，多一個參數調 7 缺的就不管了，你依需求選 3張卡」。

1. **主方案用几何形变＋时间滤波。** 接受。
2. **某些效果只有 NVIDIA 显卡有：接受。** 主方案仍然是所有显卡都能跑的几何法。NVIDIA 限定的加强（例如 `PxDeformableVolume`）以后可以当选配，不排进第一到第四阶段。
3. **范围先读卡器、1 对 1、Studio。** 街区以后再说。
4. **1 对 1 爱抚的 `front.body` 动画层保留。** 挤压叠在它上面当表面细节；第四阶段实测时只调挤压这一侧的量，不动动画层。
5. **柔软度用卡片的胸部柔软度**（`body.bustSoftness`，Rust 里是 `bust_softness`，`Tools/ok-extract/src/card.rs:236, 2350`；读卡器改它已经是即时的，`ffi.rs:3781-3782`）。不另加滑杆。臀、腹、大腿没有对应的卡片栏位，各用一个写在程式里的预设值。实际卡片上这个值的范围是 0.258～1.534（第 10 节的资料），求解器夹到 0～1.5 再用。
6. **贴面滑动要有「皮肤被带着走」的摩擦感，多一个参数可调。** 排进第二阶段的必做项（第 7 节）；参数 `friction` 在第一阶段的结构里先留位置（第 11.1 节），第一阶段不读它。
7. **神经网络不排。** 验收矩阵里截图上没有的 P9～P11 与 P19 不管。验收卡三张，见第 10 节。

## 9. 风险

- **画的成本已量**（F 组，第 2 节末）：2000 顶点每帧重建多 0.22 ms，全身上传 0.40～0.45 ms。第四阶段接进 1 对 1 后在那个场景再量一次，因为那里同时还有小腹与大腿的 set。
- **共用的热档。** `KKPreviewActor.cpp`、`ffi.rs`、`session.rs` 三组都在改；照 `git commit -o` 的规矩，别人有未提交改动时不碰。
- **这是「像」不是「对」。** 没有内部应力，极端深压（超过肉厚）只能封顶，碰撞体会穿进去。1 对 1 的手是动画驱动的，这种情况本来就会发生，要在统计里报出来而不是藏住。
- **两个系统叠加。** 动态骨、`front.body` 动画层、挤压都会动胸部，调不好就是重复下压或互相抵消；对照原作的画面定预设值。
- **验收靠求解器自己报数。** 现成的几何读回看不到 morph（第 1.5 节），所以数字来自求解器内部；截图比对是独立的第二条证据，两者都要过。

## 10. 验收卡（三张）——已作废（2026-12-24，见文档最前面的「暂停」）

**这一节的三张卡与两张备用卡都不能用**：它们只按数字挑，没有确认角色是不是成年人，其中至少两张是未成年的角色。下面的内容只留作纪录，不要照着开卡、拍图或跑验收。

只看资料挑的，没有开卡。资料来源：`Tools/ok-extract/target/release/ok-chara.exe fields <卡>` 读出的 `body.shapeValueBody.4`（胸围滑杆）、`body.bustSoftness`、`body.bustWeight`，对 `Content/CharacterCards/` 下 CrowdAPNG、StreetHeroines、Demo 共 120 张女角卡各跑一次；胸围滑杆最小 0.166、中位数 0.602、最大 1.000。身体顶点数来自既有文档，不是这次量的。

| 档 | 卡 | 胸围滑杆 | 柔软度 | 重量 | 身体 | 理由 |
|---|---|---|---|---|---|---|
| 小 | `Content/CharacterCards/CrowdAPNG/C002.png` | 0.190 | 0.450 | 0.450 | 9080 顶点（C 组实测） | 接近最小值。肉最薄，最先碰到「压入量以肉厚封顶」那条路，也是最容易把鼓出算过头的情形。 |
| 中 | `Content/CharacterCards/CrowdAPNG/C045.png` | 0.540 | 0.500 | 0.390 | 9727 顶点（C 组实测；`Docs/CHARACTER_EDITOR_ERRORS.md:685` 在 10 月记的是 9437，和现在量到的不同，原因没有查） | 接近中位数，而且身体和另外两张不是同一个拓扑：遮罩、邻接、肉厚都得从这张卡自己的 mesh 算出来，以顶点编号写死的东西在这张卡上会错。 |
| 大 | `Content/CharacterCards/CrowdAPNG/C023.png` | 1.000 | 0.665 | 0.234 | 9080 顶点（C 组实测） | 滑杆最大值。区域顶点跨度最大、鼓出最明显，体积比值的断言在这张卡上最有鉴别力。 |

**裁定（2026-12-24）：三张不换。** 实测已经有两种拓扑（9080 与 9727），「至少两种」的条件成立。C023 留着是因为它是胸围滑杆的最大值，换成 C019（0.800）会丢掉最大的那一端，而第三种拓扑对求解器不构成新的情形（它不认顶点编号，C045 已经证明这一点）。C019 仍是备用。

备用（三张里有打不开或不合用的再换）：

- `Content/CharacterCards/CrowdAPNG/C019.png`：胸围 0.800，柔软度 0.814，BP Profundis 身体 9823 顶点（`Docs/CHARACTER_EDITOR_ERRORS.md:680`），第三种拓扑。
- `Content/CharacterCards/CrowdAPNG/C026.png`：胸围 0.720，柔软度 1.250（超过 1）；用来看柔软度夹值。旧文档说它是 9437 顶点身体，没有重新量。

E 组第一步要做的两件确认：

1. 三棵树的 `Content/CharacterCards/CrowdAPNG/` 都有这三张（角色卡只在本机，不进版控）。
2. 用 `squeeze_stats` 回传的 `body_verts` 把三张卡的身体顶点数记进测试的输出，并断言它们是 9080、9727、9080（C 组在 C 树量到的数字）。在 E 树量到不同的数，先停下来回报，不要改断言：那代表两棵树的基础库或 UncensorSelector 设定不一样，三组的结果就不能互相比。

## 10A. 验收卡（2026-12-24 重挑，使用者已确认）

使用者决定重挑。这次的顺序反过来：**先看是谁，再看数字。**

怎么确认的：

1. 出处：`Content/CharacterCards/CrowdAPNG/sources.tsv` 记着每张卡原本的档名，档名里有角色名。只取原作设定是成年女性的角色；设定是学生、年龄不明、或设定成年但外表像小孩的，一律不取。档名只有编号（`KK_…`）、看不出是谁的卡，也不取。
2. 画面：把卡里的静态预览图抽出来逐张看过（只读卡档里的图，没有开卡、没有启动 Unreal），外表是成年女性才留下。
3. 两样都过了，才读胸围滑杆与柔软度（数字同第 10 节的来源，`ok-chara.exe fields`）。

验收卡三张：

| 档 | 卡 | 角色（出处档名） | 胸围滑杆 | 柔软度 | 重量 | 理由 |
|---|---|---|---|---|---|---|
| 偏小、偏硬 | `Content/CharacterCards/CrowdAPNG/C087.png` | 丽塔（`kks_重绘丽塔_abmx修复.png`），成年女仆 | 0.582 | 0.461 | 0.323 | 成年角色里胸围最小的一张，柔软度也在下半段。 |
| 中 | `Content/CharacterCards/CrowdAPNG/C091.png` | 卡芙卡（`kks重绘卡芙卡v1.2普装abmx修复.png`），成年女性 | 0.680 | 0.752 | 0.642 | 胸围接近中间，重量最大。 |
| 大、软 | `Content/CharacterCards/CrowdAPNG/C035.png` | 雷电将军（`…_Raiden Shogun.png`），成年女性 | 0.762 | 1.000 | 0.250 | 三张里胸围与柔软度都最大；柔软度正好在 1.0。 |

备用两张（同样看过出处与画面）：

- `Content/CharacterCards/CrowdAPNG/C004.png`：贞德 Alter（`Jeanne Alter V1.2.png`），胸围 0.694，柔软度 0.320（偏硬的一端）。
- `Content/CharacterCards/CrowdAPNG/C077.png`：奥古斯塔（`kks sp奥古斯塔 abmx修复.png`），胸围 0.718，柔软度 0.752。

和旧的三张相比，少掉的东西要说清楚：

- **胸围的两端没有了。** 候选的范围是 0.582–0.762；旧表的 0.190 与 1.000 都是未成年角色的卡，不能用。「肉很薄、压入量以肉厚封顶」与「滑杆最大值」这两个情形，这三张卡盖不到。要盖，只能找成年角色而胸围在两端的卡，现有的卡里没有看到确定符合的；不要为了补这两端去用说不准的卡。
- **身体顶点数与拓扑还没有量。** 这五张卡都没有开过。「至少两种拓扑」的条件成不成立，要等恢复后由求解器的 `body_verts` 读出来才知道；不成立就从备用卡里换。第 11.4 节里断言 9080／9727／9080 的部分已失效，新的数字等量到再填。
- 柔软度超过 1 的夹值情形（旧备用卡 `C026`，1.250）没有对应的卡；`softness` 参数可以直接给大于 1 的值来测，不需要靠卡。

没取的例子（只列判断方式，不是完整清单）：设定是学生的角色、设定成年但外表是小孩的角色、VTuber 的形象卡（背后是真人）、档名只有编号的卡。

**使用者 2026-12-24 确认：「可以，就這三張」。** 第 11.4 节里「对第 10 节的三张卡各跑一遍」改读成这一节的三张；顶点数的断言等第一次量到 `body_verts` 再填，量到之前那条断言不跑。要换卡（含换成备用卡以外的卡）得重新走上面三步并再问使用者。

## 11. 第一阶段接口约定

三组照这一节各做各的，不必等对方。任何一组要改这一节的东西，先改这份文档再改程式。空间与单位全部沿用现有的约定：**她的骨架空间、Unity 米**（和 `ok_belly_wrap_deltas` 的 `at` 相同，`Tools/ok-extract/include/ok_extract.h:177-180`）；输出的位移是 **mesh 本地、蒙皮之前、Unity 米**。

### 11.1 Rust 的 C ABI（C 组）

下面这一段可以直接贴进 `Tools/ok-extract/include/ok_extract.h`：

```c
/* ---- Squeeze: her soft tissue pressed by rigid colliders (Docs/SOFT_BODY_SQUEEZE_PLAN.md) ---- */

/* The regions her body is cut into at open, from its bone weights. Phase 1 solves 0 and 1 only. */
enum { OK_SQUEEZE_BUST_L=0, OK_SQUEEZE_BUST_R=1, OK_SQUEEZE_HIP_L=2, OK_SQUEEZE_HIP_R=3,
       OK_SQUEEZE_BELLY=4, OK_SQUEEZE_THIGH_L=5, OK_SQUEEZE_THIGH_R=6, OK_SQUEEZE_REGIONS=8 };

/* One rigid collider, kinematic: where the caller says it is, this frame. Her skeleton space, Unity metres.
   kind 1, a rounded box: half = its half extents along its own x, y, z (its flat faces lie at +-half: the box's outer size), radius the rounding
   of its edges and corners, cut inwards: it never makes the box larger (0 sharp; clamped to the smallest of half).
   Its distance is that of a box of half extents (half - radius), less radius. kind 2, a capsule: its segment runs along its own y, half[1] its half length,
   radius its radius; half[0], half[2] unused. kind 0: skipped. */
typedef struct OkSqueezeCollider {
    int32_t kind;
    int32_t id;          /* the caller's own tag */
    float   center[3];
    float   rot[4];      /* unit quaternion x, y, z, w: its own axes in her skeleton space */
    float   half[3];
    float   radius;
} OkSqueezeCollider;     /* 52 bytes, no padding */

/* volume_keep: the share of the dented volume that bulges out round the contact, 0..1 (0.9 when out of range).
   softness: below 0, read off her card (bust softness, as ok_editor_body_physics sets it live); else 0..1.5.
   friction: phase 2 (how far her skin is dragged along a sliding collider, 0..1); phase 1 ignores it. */
typedef struct OkSqueezeParams {
    float volume_keep;
    float softness;
    float friction;
    float reserved[5];   /* zero */
} OkSqueezeParams;       /* 32 bytes */

/* What the last ok_squeeze_solve did. Lengths in metres, volumes in cubic metres, times in milliseconds. */
typedef struct OkSqueezeStats {
    uint32_t struct_size;            /* in: sizeof(OkSqueezeStats) of the caller; out: bytes written */
    int32_t  body_part;              /* her body's session part index, -1 none */
    uint32_t body_verts;             /* vertices of that part */
    uint32_t colliders;              /* colliders set (kind != 0) */
    uint32_t solves;                 /* ok_squeeze_solve calls that ran the solver, since open */
    uint32_t revision;               /* goes up each time the moves handed out differ from the last ones */
    uint32_t contact_verts;          /* skin vertices held on a collider's surface */
    uint32_t moved_verts;            /* vertices in the moves handed out (each moved 50 micrometres or more) */
    uint32_t region_verts[8];        /* vertices of each region (OK_SQUEEZE_*), 0 a region she has none of */
    uint32_t region_moved[8];        /* of moved_verts, by region */
    float    max_depth_m;            /* how deep the colliders reach under her posed skin before the solve */
    float    max_move_m;             /* the longest move handed out */
    float    residual_depth_m;       /* how deep they still reach after it (over cap_m only) */
    float    cap_m;                  /* the thickest flesh of the regions in contact: no move is longer */
    float    dent_volume_m3;         /* volume pressed in */
    float    bulge_volume_m3;        /* volume pushed out round it */
    float    region_volume_m3[8];    /* each region's volume now (cones from its anchor to its triangles) */
    float    region_rest_m3[8];      /* the same with no moves, this pose */
    float    prepare_ms;             /* cutting the regions, once per body */
    float    solve_ms;               /* the last solve */
} OkSqueezeStats;

/* Her colliders from now on: replaces the whole list (copied; n 0 none), params NULL the defaults. Returns n, -1 bad input. */
int32_t ok_squeeze_set(OkSession* s,const OkSqueezeCollider* colliders,uint32_t n,const OkSqueezeParams* params);
/* Her skin's moves for the pose the session holds now, dt seconds on (phase 1 has no state: dt unused). Her body's
   session part index in out_part; up to max (vertex index, then 6 floats: the move in the mesh's own space, Unity metres,
   and the turn of its normal there), as ok_belly_wrap_deltas. Returns the count: 0 nothing moves (clear the set);
   -2 no female body; -1 bad input. out_revision as OkSqueezeStats.revision: the same value as last time means the
   same moves, nothing to draw again. By the thread that owns the session, the session idle (as ok_thigh_jiggle). */
int32_t ok_squeeze_solve(OkSession* s,float dt,int32_t* out_part,uint32_t* out_idx,float* out_d,uint32_t max,uint32_t* out_revision);
/* The last solve's numbers. Returns 1, -1 bad input (struct_size too small). */
int32_t ok_squeeze_stats(OkSession* s,OkSqueezeStats* out);
/* Where a region is in the pose the session holds now, no colliders needed: out9 = its apex (the vertex furthest out
   along its own outward axis), that axis (unit), then its radius across the axis, its depth along it, and 0.
   Her skeleton space, metres. Returns 1, 0 she has no such region, -1 bad input. */
int32_t ok_squeeze_probe(OkSession* s,int32_t region,float* out9);
```

内存与生命期：

- 所有缓冲都是呼叫者的。`ok_squeeze_set` 把碰撞体与参数复制一份，回来之后呼叫者的阵列可以立刻释放。没有任何函式回传指向 Rust 内存的指标，所以没有「何时失效」的问题。
- `out_idx` 给 `max` 个 `uint32_t`，`out_d` 给 `max × 6` 个 `float`。`max` 给身体顶点数（`body_verts`）就一定够；不够时只写前 `max` 个，回传值也是写了几个。
- 状态跟着 session：`ok_session_close` 时释放。身体部件被换掉（换衣服时身体重建、重新开卡）之后，Rust 在下一次 `ok_squeeze_solve` 自己重切区域（`prepare_ms` 会再出现一次），回传的顶点编号永远对着 `out_part` 那个部件当下的 mesh。
- 不存任何每张卡的快取（开卡的硬规定）。
- 三个结构都只在尾端加栏位。`OkSqueezeStats` 用 `struct_size` 对版本；`OkSqueezeParams` 用 `reserved`。

行为上的约定（F、E 两组靠这些写程式与断言）：

- 没有碰撞体、或没有任何顶点和碰撞体接触（接触的定义见下面「接触的定义」）：回传 0，`contact_verts`、`moved_verts`、`max_move_m`、`dent_volume_m3`、`bulge_volume_m3` 全是 0，`revision` 不变（若上一次有位移，则加一，让 UE 清掉）。**碰撞体还没碰到皮肤就是 0**，没有碰撞余量。
- 短于 50 微米的位移不交出来（外部 morph 的容许量是 20 微米，整组都低于它会让 render thread 断言，`KKPreviewActor.cpp:12245-12248`）。
- UV 接缝上位置相同的顶点交出相同的位移。
- 每个位移的长度不超过 `cap_m`。
- 第一阶段只切、只解 `OK_SQUEEZE_BUST_L` 与 `OK_SQUEEZE_BUST_R`；其余区域的 `region_verts` 是 0。
- 诊断讯息用 `crate::ffi::ffi_log`，不用 `eprintln!`（AGENTS.md 的规定）。

**接触的定义（裁定，2026-12-24；C 组实作时提出，C 树 `0fd9d08fd` 的 `squeeze.rs` `Press`）。**

原先写的是「顶点落在碰撞体里才算接触」。这在薄的碰撞体上是错的：平板厚 1 cm，压进 3 cm 时胸尖已经在板的另一面，只推盒子里面的顶点，皮肤会从板后穿出来。改成：

- 每个碰撞体对每个区域有一个**压入方向** w（指向那个区域的肉的中心）与**朝着肉的那一面**。圆角盒用一个面压（连同它磨圆的边与角）；胶囊用侧面压，肉在它端点之外时用端面压。
- 一个顶点和这个碰撞体接触，当且仅当三条都成立：①沿垂直 w 的方向看，它落在那一面的轮廓里；②它在那一面的外侧（那一面还没越过它的不算）；③它离那一面不超过「碰撞体沿 w 的厚度＋`cap_m`」。也就是：**在碰撞体里面的，加上沿压入方向已经被它整个穿过的，都算接触**；接触的顶点沿 w 被推到那一面上。
- 第③条的上限是为了不让身体另一侧的碰撞体（背后的板、埋在身体里的东西）抓到胸部。
- `max_depth_m` 是接触顶点里离那一面最远的距离；`residual_depth_m` 用同一个定义在求解后再量一次。

对验收矩阵各格的影响，读过 C 组的程式后的判断（没有跑）：

- **平压、三阶慢压、倾斜（P2～P5）**：正确，而且比原定义好。倾斜的板用它的面法线推，轮廓外的皮肤不动、可以鼓起。
- **两指之间**：没有副作用。每根手指的轮廓只是一条宽 2r 的带子，两指之间的顶点在两条带子之外，不算接触，体积补偿把它们抬起来；抬起来的顶点再经过同一个判定，仍然在带子之外。拇指与四指从两侧对握也没有问题：每个碰撞体的范围只往「背离肉的中心」那一侧延伸，不会越过中心抓到对面的皮肤。
- **板边（P8 的一半）**：可以。轮廓的边界就是板边，边外的皮肤是自由的，边上有磨圆的剖面。
- **已知的不连续点一：盒子换面。** 现在选哪个面是看肉的中心在盒子哪个轴上「超出最多」。板平压着再沿面滑得很远时（滑动量大于「中心到板面的距离＋约 5.5 cm」，以 6 cm 半宽、1 cm 厚的板算），选的面会从大面跳到窄的侧面，压入方向转 90 度，那一帧形状会跳。第一阶段的格子碰不到它（P1 隔空、P2 不滑）；**第二阶段做 P7 贴面滑动、P8 板角、P6 三轴交错之前必须先修**：压入方向要随碰撞体的姿势连续变化，建议改成按面法线与区域轴的夹角选面，在两个面夹角相近时混合两个方向。配一个连续性测试：板从平压连续滑到完全离开、以及倾斜 0 到 90 度每度一步，相邻两步的 `max_move_m` 之差不超过 2 mm。
- **已知的不连续点二：压过头会放开。** 压入量超过「厚度＋`cap_m`」的顶点不再算接触，会弹回原位。1 cm 的板在 `cap_m` 小于 2 cm 的卡上压 3 cm 就会碰到。测试的处理见第 11.4 节（那一阶跳过并记下）；第二阶段把这条上限改成渐变（超出的部分把位移平滑地减到封顶值，而不是放开）。
- **板角（P8 的另一半）、三轴交错（P6）**：一个盒子一次只用一个面压，角或棱斜着顶进去时，是用那一个面的方向近似的；不会穿透（盒子里的顶点都会被推出那一面），但推的方向不是最近的表面。属于第二阶段，和不连续点一一起处理。
- 胶囊的压入方向在手指穿过肉的中心线时也会翻面；那要压进超过七成肉厚才会发生，先记下不处理。

`OkSqueezeCollider` 的结构与四个函式的签名都不因此改变。

C 组自己的验收（不需要 Unreal）：`squeeze.rs` 里的单元测试，用一颗程式生成的球面 mesh 当区域，断言上面每一条行为约定，外加第 11.4 节 P2 的数字；`cargo test --release -j 8 --lib squeeze`、`cargo check -j 8` 与 `cargo check -j 8 --no-default-features` 都过。

### 11.2 UE 侧（F 组）

- `KKRustExtract.h/.cpp`：`FOkSession` 加 `SqueezeSet`、`SqueezeSolve`、`SqueezeStats`、`SqueezeProbe` 四个薄包装，对应上面四个函式。
- `KKPreviewActor.h/.cpp`：
  - `void AKKPreviewActor::SetSqueezeColliders(const TArray<FOkSqueezeCollider>&, const FOkSqueezeParams&)`：存下来并呼叫 `SqueezeSet`。
  - `void AKKPreviewActor::UpdateSqueeze(float DeltaSeconds)`。
  - `bool AKKPreviewActor::GetSqueezeStats(FOkSqueezeStats&) const`，另带 UE 这边的三个数：上一次上传花的毫秒、上传次数、set 目前在不在。
- **set id：`0x4F4B5351`（'OKSQ'）。** 现有的是 'OKWR' `0x4F4B5752`（小腹，`KKPreviewActor.h:993`）、'OKTJ' `0x4F4B544A`（大腿，`KKPreviewActor.cpp:12263`）、'OKRN' `0x4F4B524E`（法线，`KKPreviewPlainLooks.cpp:19`）。
- **`UpdateSqueeze` 在一帧里的位置**：`AKKPreviewActor::Tick` 里，这一帧的姿势已经套上之后（`RefreshSkinnedDisplay`，`KKPreviewActor.cpp:9073` 之后），**每一帧都呼叫，不管这一帧有没有重解姿势**：静止不播动画时读卡器不会重解姿势，但碰撞体可能被指令移动了。配对播放接管 tick 时（`KKPairedPlayback.cpp:182` 那一段），在 `UpdateThighJiggle` 之后呼叫；这一处第一阶段可以先不接。
- `UpdateSqueeze` 的流程：
  1. `ok.Squeeze` 是 0、没有 session、或没有碰撞体且 set 不在：直接回。
  2. `SqueezeSolve`。回传的 `revision` 和上次相同：什么都不做（**静止的平板不会每帧重建 morph**）。
  3. 回传 0 或负数：`SetPartWrapDeltas(Part,{},{},{},0x4F4B5351)` 清掉，记下 set 不在。
  4. 否则把 `out_d` 拆成位移与法线变化，`SetPartWrapDeltas(Part,Idx,Deltas,Normals,0x4F4B5351)`，量这一次呼叫的毫秒。
- 身体部件被重建的三个地方（`KKPreviewActor.cpp:5544, 8347, 8561`，现在只清预设的 set id）要一并清 'OKSQ'。
- 关掉 `ok.Squeeze` 的那一帧清掉 set。
- 可见的平板：一个半透明的盒子（胶囊同理），照 `SetSqueezeColliders` 给的位置画，`ok.Squeeze.Show 0` 关掉。它只是画出来的，不参与任何 UE 碰撞。
- 鼓出超过 1 cm 时身体包围盒的余量不够（`KKRuntimeSkinBounds.cpp:180-195`）；第一阶段先记在回报里，不改。

**F 组先做的事：用假位移量「每帧重建 morph」的成本**，不需要 Rust：

- CVar `ok.Squeeze.Fake N`（N > 0）时 `UpdateSqueeze` 不叫 Rust，自己造 N 个身体顶点的位移（顶点编号 0..N-1，沿固定方向 5 mm × sin(时间)，每帧都不同），照样走 `SetPartWrapDeltas(…,0x4F4B5351)`。
- 量 N = 500、2000、全部身体顶点三档，各量：这一次呼叫的 game thread 毫秒（现成的 trace scope `KK_SetPartWrapDeltas`，`KKPreviewActor.cpp:12199`）、render thread 多出来的毫秒、开关前后的帧时间。读卡器里量，照 `Docs/MEASUREMENT_RULES.md`。
- 回报这三档的数字。**2000 顶点那一档的 game thread 加 render thread 超过 1.0 ms（120 FPS 一帧 8.33 ms 的 12%）就先停下来问**，因为那代表要换画法（第 4 节 D 的三层对策），接口的 UE 这一半会变。

### 11.3 读卡器指令与 CVar（F 组实作，E 组使用）

加在 `Source/OpenKoikatsu/OKCharacterMCP.cpp:893` 的「Unknown action」之前；`squeeze_stats` 加进 `Tools/ok-game-mcp/src/control.rs:94` 的只读清单（这一行由 F 组改，C 组不碰 `ok-game-mcp`）。两个指令都在游戏执行绪上、下一帧的 `UpdateSqueeze` 之后才回覆，所以回覆里的数字就是这次设定的结果。

**`squeeze_set`**（`reader_call {"action":"squeeze_set", ...}`）。两种给法，二选一：

直接给碰撞体（她的骨架空间、米）：

```json
{"action":"squeeze_set",
 "colliders":[
   {"id":1,"kind":"box","center":[0.08,1.25,0.12],"rot":[0,0,0,1],"half":[0.06,0.06,0.005],"radius":0.003},
   {"id":2,"kind":"capsule","center":[0.08,1.25,0.12],"rot":[0,0,0,1],"half_length":0.02,"radius":0.008}],
 "params":{"volume_keep":0.9,"softness":-1,"friction":0}}
```

照区域摆一块平板（测试用这个，不必知道这张卡的胸在哪）：

```json
{"action":"squeeze_set",
 "place":{"region":"bust_L","depth_m":0.02,"tilt_deg":[0,0],"slide_m":[0,0],
          "half":[0.06,0.06,0.005],"radius":0.003},
 "params":{"volume_keep":0.9}}
```

- `place` 的意思：用 `ok_squeeze_probe` 取这个区域的顶点 A 与朝外的轴 n，平板朝身体的那一面的中心放在 `A − n × depth_m`，面的法线是 n。盒子自己的 z 轴对着 n（`half[2]` 是板厚的一半），所以**盒子的中心是「那一面的中心 + n × half.z」，不再加 `radius`**：`half` 就是盒子的外缘，面就在 `half` 处，`radius` 只把边与角往内磨圆、不让盒子变大，大于最小的 `half` 时夹住（C 组 2026-12-24 实作时提出的读法，确认就是本意）。`depth_m` 是「板面越过最初接触点多远」：负的＝还隔着空气，0＝刚碰到，正的＝压进去。`tilt_deg` 是板绕自己的 x、y 轴转的角度（左右倾斜、上下倾斜），`slide_m` 是板沿自己的 x、y 轴的平移（贴面滑动）。倾斜以朝身体那一面的中心为轴心（板心因此跟着摆动，面中心的 `depth_m` 不变）；滑动沿没倾斜时的板面方向，先滑再倾。**顶点 A 与轴 n 在没有碰撞体的状态下取一次，之后同一个区域的 `place` 都用那一次的值**（不然板会追着被压扁的胸走）；`"reprobe":true` 重取。
- `region` 的名字：`bust_L`、`bust_R`（第一阶段只有这两个；其余 `hip_L`、`hip_R`、`belly`、`thigh_L`、`thigh_R` 回错误 `"region not built"`）。
- `"colliders":[]` 或 `"clear":true`：清掉全部碰撞体。
- `params` 可省，省掉的栏位用预设（`volume_keep` 0.9、`softness` -1 读卡片、`friction` 0）。

回覆（两个指令相同）：

```json
{"ok":true,"enabled":true,"colliders":1,
 "body_part":0,"body_verts":9727,"solves":12,"revision":3,
 "contact_verts":214,"moved_verts":1380,
 "region_verts":{"bust_L":1650,"bust_R":1650},
 "region_moved":{"bust_L":1380,"bust_R":0},
 "max_depth_m":0.02,"max_move_m":0.0199,"residual_depth_m":0.0,"cap_m":0.071,
 "dent_volume_m3":3.1e-5,"bulge_volume_m3":2.8e-5,
 "region_volume_m3":{"bust_L":4.97e-4,"bust_R":5.0e-4},
 "region_rest_m3":{"bust_L":5.0e-4,"bust_R":5.0e-4},
 "prepare_ms":3.2,"solve_ms":0.4,
 "set_shown":true,"uploads":3,"upload_ms":0.3,
 "softness":0.5,
 "place":{"region":"bust_L","apex":[0.08,1.25,0.13],"axis":[0,0,1],"radius_m":0.06,"depth_extent_m":0.07}}
```

（上面的数值只是示意格式，不是量出来的。）`ok.Squeeze` 是 0 时 `enabled` 为 false，其余求解栏位全 0、`set_shown` false。没有女角身体：`{"ok":false,"error":"no female body"}`。

**`squeeze_stats`**：不带栏位，只读，回覆同上（不改任何状态、不触发求解）。

**CVar**：

| 名称 | 预设 | 意思 |
|---|---|---|
| `ok.Squeeze` | 0（第一阶段） | 1：求解并画出来。0：不求解，清掉 set。 |
| `ok.Squeeze.Show` | 1 | 画出碰撞体。 |
| `ok.Squeeze.Fake` | 0 | N > 0：不叫 Rust，每帧送 N 个假位移（量成本用）。 |
| `ok.Squeeze.Friction` | 0.5 | 第二阶段才有作用；第一阶段先不加这个 CVar。 |

### 11.4 `Tools/tests/squeeze_smoke.lua` 的通过条件（E 组）

**2026-12-24 更正：截图一律穿着衣服，P2 的截图门槛取消，验收卡是第 10A 节的三张；改动与实测结果见第 11.6 节。下表其余照旧。**

用法照其他 smoke 测：`Tools\lua\lua.exe Tools\tests\squeeze_smoke.lua`，经 `Tools/ok-game-mcp/target/release/ok-game-mcp.exe call …` 操作读卡器（`reader_launch`、`reader_call`、`ui_exec` 下 CVar、`ui_screenshot`、`image_diff`），全程不碰真实滑鼠。对第 10 节的三张卡各跑一遍；每张卡：开卡、停在预设站姿、不播动画、等开卡稳定，再开始。

平板固定为 `half` [0.06, 0.06, 0.005]、`radius` 0.003，区域 `bust_L`，`volume_keep` 0.9。下面的 d 是 `depth_m`，`期望位移 = min(d, cap_m)`。

| 格 | 做法 | 通过条件（全部要成立） |
|---|---|---|
| 基准 | `ok.Squeeze 0`，没有碰撞体，同一视角连拍两张 | 两张的 `image_diff` 记为噪声底 N（给后面用）；`squeeze_stats.enabled` 为 false |
| P0 静止基准 | `ok.Squeeze 1`，没有碰撞体，等 30 帧 | `contact_verts` = 0；`moved_verts` = 0；`max_move_m` = 0（恰好 0，不是很小）；`set_shown` = false；截图与基准的差 ≤ 2N |
| P1 隔空掠过 | d = −0.02（板离胸 2 cm），`slide_m` 的 x 从 −0.08 到 +0.08 走 9 步 | 每一步：`contact_verts` = 0；`moved_verts` = 0；`max_move_m` = 0；`set_shown` = false。走完的截图（板藏起来，`ok.Squeeze.Show 0`）与基准的差 ≤ 2N |
| P2 三阶慢压 | d = 0.01、0.02、0.03，各等 10 帧 | 每一阶：`contact_verts` > 0；`max_depth_m` 与 d 相差 ≤ 0.001；`max_move_m` 在 [0.9 × 期望位移 − 0.001, 期望位移 + 0.001]；d ≤ `cap_m` 时 `residual_depth_m` ≤ 0.0005；`bulge_volume_m3 / dent_volume_m3` 在 [0.8, 1.0]；`bust_L` 的体积变化 \|现在 ÷ 静止 − 1\| ≤ 5%；`region_moved.bust_R` = 0；`solve_ms` ≤ 4.0。三阶之间：`max_move_m` 与 `dent_volume_m3` 逐阶不减，且第三阶大于第一阶。第三阶的截图（板藏起来）与基准的差 ≥ 5N |
| 放开 | 接在 P2 之后 `clear`，等 10 帧 | 同 P0 的全部条件（第一阶段没有时间滤波，放开就回原样） |
| 反面测试 | `ok.Squeeze 0`，d = 0.02 | 把 P2 的条件原样套上去，**必须 FAIL**（`contact_verts` = 0、截图差 ≤ 2N）。这一格 PASS 了，代表这支测试测不出功能有没有开 |

每张卡另外记下、不设门槛的数：`body_verts`、`region_verts.bust_L`、`cap_m`、`prepare_ms`、`solve_ms`、`upload_ms`、开关前后的帧时间。小胸的那张卡 d = 0.03 可能超过 `cap_m`，那一阶 `residual_depth_m` 会大于 0，这是预期的，照上表用期望位移判。

**压过头的那一阶跳过。** 板厚 1 cm（`half[2]` 0.005 的两倍）。某一阶的 d 大于 `cap_m + 0.008` 时（接触定义第③条的上限是 `cap_m + 0.010`，留 2 mm），那一阶不判，输出里记「超出范围」与当时的 `cap_m`；三阶里至少要有两阶在范围内，否则这张卡算 FAIL（代表这张卡不适合当这一档的验收卡，回来换卡）。

门槛里两个数的来由：体积变化 5% 是因为 6 cm 半径的胸被平板压进 3 cm，凹入的体积约是整个区域的两成多，守恒比例 0.9 时净损失约 3%，留一点余量；`bulge ÷ dent` 的下限 0.8 是 0.9 减去「鼓出后又被板推回去」的那一部分。三张卡跑完若这两个数明显不合，先回来改这份文档的门槛并写明原因，不要在脚本里悄悄放宽。

C、F 两组的程式还没合进来之前，E 组先做：脚本骨架、基准与噪声底那一格、反面测试那一格（功能不存在时它本来就该是 FAIL 的样子），以及第 10 节的两件确认。

### 11.5 分工与不相撞的规矩

| 组 | 树 | 只动这些档 | 交付 |
|---|---|---|---|
| C | `C:\portable\OpenKoikatsu` | `Tools/ok-extract/src/squeeze.rs`（新）、`src/ffi.rs`、`src/lib.rs`、`include/ok_extract.h` | 四个 C 函式＋单元测试 |
| F | F 的树 | `Plugins/KKUnityBundle` 的 `KKRustExtract.h/.cpp`、`KKPreviewActor.h/.cpp`；`Source/OpenKoikatsu/OKCharacterMCP.cpp`；`Tools/ok-game-mcp/src/control.rs` 的只读清单一行 | `UpdateSqueeze`、两个指令、三个 CVar、可见的平板、假位移的成本数字 |
| E | `E:\OpenKoikatsu` | `Tools/tests/squeeze_smoke.lua`（新） | 测试脚本＋三张卡的结果 |

- **C 组第一个提交只放接口**：标头里的宣告与 `ffi.rs` 里四个函式的空实作（`ok_squeeze_set` 回 n、`ok_squeeze_solve` 回 0、`ok_squeeze_stats` 填零回 1、`ok_squeeze_probe` 回 0）。这样 F 组的 C++ 从一开始就连结得过，不必等求解器写完。之后的提交再填内容，签名不变。
- F 组在拿到 C 组那个空实作之前，先做假位移的量测（不需要 Rust 的任何符号）。
- 三组都照 AGENTS.md：`git commit -o <自己的档> -F <讯息档>`，别人有未提交改动的档先不碰；改到共用程式码的提交要建 `OpenKoikatsu` 与 `OpenKoikatsuEditor` 两个目标；建置与工具最多 8 条执行绪；建置前问 `may-build`。
- E 这棵树此刻 `ffi.rs`、`lib.rs`、`KKPreviewActor.cpp` 都有别的对话未提交的改动（2026-12-24 的 `git status`）；这正是 Rust 与 C++ 的部分分给 C、F 两棵树、E 只写一个新 Lua 档的原因。
- 设计上的问题（门槛、结构栏位、`place` 的语意）回来问写这份文档的对话，改了就先改这一节。

### 11.6 第一阶段实测（2026-12-24，E 树 `d11522466` 加上未提交的测试脚本）

**先改一条规矩：这个功能的任何截图都只能是穿着衣服的画面。** 不把衣服藏起来拍，就算只给程式比对、没有人看也一样（图会留在磁碟上）。写这份文档的对话第一版脚本为了让凹陷看得见，截图时藏了衣服，并用 `C091` 试跑了一轮；协调者指出后已停掉，那一轮的八张图已删除，没有人打开看过。因此第 11.4 节改成这样读：

- 压下去的那几格（P2）只以 `squeeze_stats` 的数字判，另加两条：`set_shown` 为 true、`uploads` 比上一阶多（位移确实交给了绘制端）。原表里「第三阶的截图与基准的差 ≥ 5N」**取消**：穿着衣服时衣服还不会跟着凹，这一条在第一阶段没有诚实的判法；那张图的差只记下来，不设门槛。
- 穿衣的截图只判「不该动的时候画面等于基准」（P0、P1、放开、反面测试，≤ 2N）。比的是 `image_diff` 的 `tile`（变化最大的 24 px 格的平均差），不是整张图的 `mean`：后者四舍五入到 0.01，凹陷这种小范围的变化读不出来。噪声底 N 取三张未碰触画面里差最多的一对（她会呼吸、眨眼；只取一对时 P0 会误判）。
- **「衣服跟着凹」是第二阶段的待办**（和摩擦一起做），不靠脱衣服绕过。

跑法：`Tools\lua\lua.exe Tools\tests\squeeze_smoke.lua`（不带参数就是第 10A 节的三张卡）。结果：**126 项检查，3 项失败**，失败的三项都在 `C087`、都是画面比对，见下面「`C087` 的画面」。

求解器的数字（d = 0.01／0.02／0.03 三阶，范围是三阶里的最小到最大）：

| 卡 | `body_verts` | `region_verts.bust_L` | 接触顶点 | 位移顶点 | `solve_ms` | `upload_ms` | 鼓出÷凹入 | 体积变化 | `bust_R` |
|---|---|---|---|---|---|---|---|---|---|
| `C087` | 9823 | 1007 | 407–564 | 912–963 | 1.02–1.34 | 0.09–0.16 | 0.895–0.905 | 0.15%–1.51% | 0 |
| `C091` | 9823 | 1007 | 401–545 | 912–958 | 1.15–1.18 | 0.09–0.12 | 0.900–0.902 | 0.11%–1.15% | 0 |
| `C035` | 9823 | 1007 | 358–488 | 755–936 | 1.07–1.40 | 0.10–0.12 | 0.897–0.905 | 0.03%–0.58% | 0 |

- 三张卡三阶都在范围内（没有「超出范围」），压入深度与最大位移都等于 d（差 ≤ 0.1 mm），板内没有残留。
- P0、P1（9 个位置）、放开：`contact_verts`、`moved_verts`、`max_move_m` 都恰好是 0，`set_shown` 为 false。
- 反面测试：`ok.Squeeze 0` 时 P2 的条件有 4 项不过、`contact_verts` 为 0，测试分得出开与关。
- `prepare_ms` 2.30–2.51。开关前后的帧时间这次没有量。
- **三张卡的身体都是 9823 顶点、同一个拓扑。** 第 10A 节说的「至少两种拓扑」这三张没有盖到；备用的两张还没量。求解器不认顶点编号（旧卡上已见过 9080 与 9727 两种），所以这不挡第一阶段，但第 11.4 节的顶点数断言现在填 9823／9823／9823。

**`C087` 的画面：放一个碰撞体，她髋部的衣服就变了（未修）。** P1、放开、反面测试三格的画面与基准差 43.6（门槛 1.2），三次同一个数；差在髋部旗袍开衩处，多露出一截内层衣物，和胸部无关，这时求解器回报的位移是 0。两个对照实验（同一张卡、穿着衣服）：

| 做法 | 与基准的差 |
|---|---|
| 功能关着、什么都不放，等 5／10／20 秒 | 0.5／0.5／0.5 |
| 功能开着、什么都不放 | 0.5 |
| 功能开着、板离胸 2 cm（位移 0） | 43.7 |
| 清掉、再关功能 | 43.6／43.6 |
| **功能关着**、直接给一个离她 2 m 的方块（不探测身体、不求解、方块隐藏） | 43.7 |
| 清掉 | 43.6 |

所以和求解器无关（它根本没跑），也不是衣服自己随时间变；是 `SetSqueezeColliders` 之后的事，最可疑的是 `DrawSqueezeColliders` 建的那个显示用 `UStaticMeshComponent`：它挂在她的 actor 底下，而 `KKPreviewActor.cpp` 里有二十多处会扫过 actor 的全部 `UMeshComponent`（推断，还没找到是哪一处）。清掉之后元件还留着，所以画面不会回去。`C091`、`C035` 没有这个现象。这是第一阶段收尾前要修的一件事；修法的方向是那个显示元件不要算成她的部件（不挂在她的 actor 上，或打上标记让那些扫描跳过），改的是 `KKPreviewActor.cpp`。

## 12. 第二阶段设计（2026-12-24，只写了设计，一行程式都还没写）

范围照协调者 2026-12-24 的安排：时间滤波、摩擦、柔软度倍率、**衣服跟着凹**（原本排在第三阶段，提前到这里，因为第一阶段实测已经看到穿着衣服时皮肤从衣服边缘鼓出去而衣服不动）。胶囊与多碰撞体、臀／腹／大腿区域照第 7 节原样留在第二阶段后半，不在这一节。下面每一项都没有量过；标了数字的门槛是设计时算的，实测不合就回来改这一节，不在测试里放宽。

程式还没写的原因：E 树此刻和整合后的验证共用，未建置过的 Rust／C++ 留在工作树里会让别人的建置跟着失败；等拿得到建置的时段再写，写一项建一项。

### 12.1 参数与统计怎么加（不破坏第一阶段的接口）

`OkSqueezeParams` 的 `reserved[5]` 依序启用，大小不变（仍是 32 bytes），旧呼叫端给 0 就是「用预设」：

| 栏位（原 `reserved[i]`） | 意义 | 给 0 时 | 范围 |
|---|---|---|---|
| `softness_scale`（0） | 乘在柔软度上的倍率 | 1.0 | 0.25–3 |
| `press_tau_s`（1） | 压入的时间常数 | 0.03 | 0.005–0.5 |
| `release_tau_s`（2） | 放开回弹的时间常数 | 依柔软度，见 12.2 | 0.01–1 |
| `creep`（3） | 久按后残留的比例上限 | 0.15 | 0–0.5 |
| `cloth`（4） | 衣服跟随：1 开、−1 关 | 开 | — |

`OkSqueezeStats` 靠 `struct_size` 往后加栏位（旧的呼叫端给旧大小，照旧只填到它认得的地方）：`filtered_move_m`（滤波后的最大位移）、`creep_charge`（0–1）、`tangent_mean_m`、`tangent_max_m`、`slipping_verts`、`cloth_parts`、`cloth_moved_verts`、`cloth_unfollowed_parts`、`cloth_poke_verts`、`cloth_ms`。读卡器的 `squeeze_stats` 原样多回这几个栏位。

### 12.2 柔软度：卡片的值乘一个倍率

使用者定的：「用卡片的胸部柔软度，再多一个参数调」。

- 生效的柔软度 = clamp(卡片的 `bustSoftness` × `softness_scale`, 0, 1.5)。`params.softness` ≥ 0 时仍然是直接指定（测试用），这时倍率照样乘。
- 入口三个：`squeeze_set` 的 `params.softness_scale`；CVar `ok.Squeeze.Softness`（预设 1，乘在同一个地方，给使用者现场调）；读卡器之后要不要做成滑杆，等使用者看过效果再说。
- 柔软度现在影响的三个量照旧（`squeeze.rs` `solve_region`：扩散轮数 6 + 10×soft、每轮保留 0.80 + 0.08×soft、沿皮肤的影响距离 5 cm + 3 cm×soft），第二阶段再加一个：回弹时间常数（12.3）。
- 卡片的编辑器改柔软度（`ok_editor_body_physics`）下一帧就要反映，不重开卡：求解每帧读 `session.bust_softness`，本来就是这样。

验收（`C091`，d = 0.02，其余同第 11.4 节的平板）：

| 做法 | 条件 |
|---|---|
| `softness_scale` 0.5、1、2 各压一次 | `moved_verts` 逐档不减且 2 的那档 > 0.5 的那档；`max_move_m` 三档都在 [0.9d − 0.001, d + 0.001]（柔软度只改范围，不改压入量）；鼓出÷凹入三档都在 [0.8, 1.0] |
| `softness_scale` 100 | 生效值被夹在 1.5：统计与 `softness` 直接给 1.5 的那次逐项相同 |
| 反面：倍率栏位不传 | 与 `softness_scale` 1 的那次逐项相同（证明预设就是 1，不是 0） |

### 12.3 时间滤波：压入快、回弹慢、久按留痕

求解器每帧照旧先算出「这一帧无状态的目标位移」g（第一阶段的整套结果，凹入与鼓出都在里面）。新增每顶点两个状态，只存在有位移的区域顶点上（一侧胸约 1000 顶点，每顶点 24 bytes）：

- 快的那一层 u：朝目标走，u += (g_fast − u) × (1 − exp(−dt ÷ τ))；目标比现在大（正在压）用 `press_tau_s`，比现在小（正在放）用 `release_tau_s`。`release_tau_s` 给 0 时 = 0.03 + 0.02 × 柔软度（柔软度 1 是 0.05 秒）。
- 蠕变 k（整个区域一个数，0–1）：有接触时以 3 秒的时间常数往 1 充，没有接触时以 1.5 秒往 0 放。目标拆成 g_fast = (1 − `creep` × k) × g，另有一份「残留」r = `creep` × k × （最近一次有接触时的 g），画出来的位移 = u + r 的滤波值。久按之后放开，u 很快回去，r 跟着 k 慢慢消。
- 因为是同一组体积守恒的位移场按比例混合，混合后的鼓出÷凹入比例不变（一阶近似），不必重算体积补偿。
- dt 用实际的帧间隔，夹在 0–0.1 秒；掉帧不会让它爆掉（指数形式本来就稳定）。
- 碰撞体拿掉之后还要继续算，直到最大位移小于 50 µm 才停、并撤掉 morph set。UE 端 `UpdateSqueeze` 现在的早退条件是「没有碰撞体、没有新要求、而且没有东西正画着」，第三个条件已经让它继续跑，不必改。
- 统计分两个数：`max_move_m` 仍是无状态目标的最大位移（第一阶段的断言照旧成立），`filtered_move_m` 是真正画出来的。

验收（`C091`，d = 0.02；时间用测试自己给的 dt 推进，不靠真实时钟：加一个只在测试用的 `squeeze_set` 栏位 `step_s`，让读卡器用这个 dt 连算 N 步再回答，这样不受机器忙不忙影响）：

| 格 | 做法 | 条件 |
|---|---|---|
| 压入 | 放上平板后 0.03／0.1／0.3 秒 | `filtered_move_m` ÷ d 在 [0.55, 0.72]／≥ 0.93／≥ 0.99 |
| 短按（P3 前半） | 压 0.3 秒后清掉，再过 0.2 秒 | `filtered_move_m` ≤ 0.05 × d |
| 久按（P3 后半） | 压 5 秒后清掉，再过 0.5 秒 | `filtered_move_m` 在 [0.03, 0.20] × d（留痕看得见、但不夸张）；再过 6 秒 ≤ 50 µm 且 `set_shown` 为 false |
| 守恒 | 压入途中每 0.02 秒取一次 | 鼓出÷凹入一直在 [0.8, 1.0] |
| 反面 | `press_tau_s`、`release_tau_s` 都给 0.005、`creep` 给一个极小的正数 | 「短按」那格照过、「久按」那格**必须 FAIL**（残留 < 0.03 × d）：证明留痕来自蠕变，不是来自测试等得不够久 |

成本估计：每顶点几次乘加，远小于现在 1.0–1.6 ms 的求解；门槛沿用 `solve_ms` ≤ 4.0。

### 12.4 摩擦：贴面滑动时皮肤被带着走

设计照第 7 节第二阶段那一条，补上细节：

- 每个接触顶点记一个锚点：第一次碰到某个碰撞体（认 `id`）时，它在那个碰撞体**自己的座标系**里的位置。碰撞体之后怎么动，锚点跟着动；锚点现在的世界位置减掉当初的世界位置，投影到接触面的切面上，就是「想被带着走的量」t。
- 上限：|t| ≤ `friction` × 当下压入深度 × 1.0，再以区域横向半径的四分之一封顶。超过就滑：把锚点往回挪到刚好在上限上（下一帧从那里继续），这个顶点算进 `slipping_verts`。离开接触就丢掉锚点。
- t 和法向凹陷一样沿皮肤扩散（同一组权重），所以没被直接压到的皮肤也被拖着走。切向位移近似不改体积，不做补偿。
- 经过 12.3 的同一个滤波器（切向用 `press_tau_s`，放开用 `release_tau_s`）。
- `friction` 给 0 就是第一阶段的行为，这也是预设之外唯一会让第一阶段测试结果改变的参数，所以 `squeeze_smoke.lua` 仍然明确给 0；CVar `ok.Squeeze.Friction` 预设 0.5 只在 `params.friction` 没给时生效。

验收（`C091`，d = 0.02，平板沿自己的 x 滑 2 cm，分 10 步）：

| 格 | 条件 |
|---|---|
| `friction` 0.5 | `tangent_mean_m` 在 (0.002, 0.020)；`tangent_max_m` ≤ 0.5 × 0.02 + 0.001；滑到底时 `slipping_verts` > 0；`max_move_m` 的断言照第一阶段 |
| `friction` 1.0 | `tangent_mean_m` 大于 0.5 那次 |
| 滑回原位 | `tangent_mean_m` ≤ 0.001（不留下一个被拖歪的胸） |
| 平板离胸 2 cm 做同样的滑动 | `tangent_mean_m` = 0，`contact_verts` = 0 |
| 反面：`friction` 0 | `tangent_mean_m` 恰好为 0，第一格**必须 FAIL** |

第 9 节记的那个不连续（圆角盒滑远时接触面的选择会翻）要在这一项之前修，否则锚点会在翻面的那一帧跳；修法照第 9 节（按面法线与区域轴的夹角选面并混合），加一个「滑动 9 步、相邻两步的 `max_move_m` 差 ≤ 2 mm」的连续性测试。

### 12.5 衣服跟着凹

现况（第 1 节）：衣服跟着身体位移走的现成路有两条，都以「身体顶点的位移清单」为输入，格式和挤压交出去的一模一样（顶点编号 + 6 个 float）。

- 鼓出：`belly_bulge/cover.rs` 的 `cover_deltas(session, body_moves)`，把盖在上面的衣服顶点往外推到皮肤之上。
- 跟随：`thigh_jiggle.rs` 的衣服那一份（`cloth_moves`，对应 `ok_thigh_jiggle_cloth` 与 UE 的 `UpdateThighJiggleCloth`）：离皮肤 4 cm 内的衣服顶点按邻近的皮肤顶点的位移加权带着走，贴得越近跟得越满。

做法：

1. **哪些衣服**：`render_visible`、角色是会盖住胸的那几类（上衣、胸罩、连身的衣服；`thigh_jiggle.rs` 现成的 `covers(role)` 只排除鞋子，这里还要加上区域过滤）、而且有顶点落在受压区域 4 cm 内的部件。不相干的衣服（鞋、袜、手套）不算、不上传。
2. **位移怎么算**：衣服顶点的位移 = 邻近皮肤顶点位移的加权和，凹入与鼓出一视同仁（跟随那条路的做法，不用 `cover_deltas` 的「只往外推」）。映射在开卡时或衣服换了的时候算一次（每张卡、每套衣服都是当场算，不存档）；身形滑杆只动骨头，不必重算。
3. **怎么送到画面**：新函式 `ok_squeeze_cloth(s, out_part, out_idx, out_d, max)`，形状照抄 `ok_thigh_jiggle_cloth`；UE 新增 `UpdateSqueezeCloth`，每件衣服一个 `SetPartWrapDeltas(part, …, 'OKSQ')`，没有位移的衣服撤掉它的 set。同一件衣服上 'OKSQ' 与 'OKTJ'、'OKWR' 各是各的 set，叠加由引擎做。
4. **自带骨架的衣服**（`runtime_accessory`，走 CPU 顶点那条路）与**布料模拟中的衣服**（NvFlex／PhysX 布料）：第二阶段**不跟**，只在统计里数出来（`cloth_unfollowed_parts`），并在文档记下是哪些卡的哪些衣服。布料模拟那条要改的是模拟的碰撞体（把挤压的碰撞体也交给布料），是另一件事，排在第四阶段之前再评估。
5. **隔着衣服的接触厚度**：碰撞体压的应该是布面，不是皮肤。区域内衣服顶点到皮肤的平均距离（上限 5 mm）当作厚度，从碰撞体的压入量里扣掉；没有衣服盖着就是 0。`squeeze_stats` 回 `cloth_thickness_m`。
6. **穿出布面的皮肤**：算完之后数「区域内、位移后跑到最近的衣服面外侧的皮肤顶点数」（`cloth_poke_verts`），和静止时的数相比不能变多。

验收（三张验收卡，全程穿着衣服；**这里才恢复第 11.4 节被取消的截图门槛**）：

| 格 | 条件 |
|---|---|
| P2 d = 0.03 | `cloth_parts` ≥ 1；`cloth_moved_verts` > 0；`cloth_poke_verts` 不大于同一姿势静止时的值；截图与基准的差 ≥ 5N（衣服真的凹了）；`cloth_ms` ≤ 1.0 |
| 放开（滤波走完后） | `cloth_moved_verts` = 0，每件衣服的 'OKSQ' set 都撤掉；截图 ≤ 2N |
| 没有衣服盖着胸的装扮 | `cloth_parts` = 0，`cloth_thickness_m` = 0，其余同第一阶段 |
| 反面：`params.cloth` −1 | `cloth_moved_verts` = 0，第一格的截图条件与 `cloth_poke_verts` 条件至少一项 **FAIL** |

代价估计（都没量过）：F 组第一阶段量到每 2000 顶点的 morph 上传约 0.13 ms；胸前通常是上衣加胸罩两件，受影响的顶点各在几百到两千之间，估上传 0.2–0.4 ms、映射求值 0.1–0.3 ms，合计先以 `cloth_ms` ≤ 1.0 为门槛。超过就先砍「影响距离 4 cm」再考虑别的。

**验收卡的装扮要先确认。** 第一阶段的截图用的是每张卡的第 0 套。`C035` 的第 0 套盖住的地方很少，压下去时皮肤从衣服边缘鼓出去；「截图一律穿着衣服」的用意在这一套上落空。第二阶段的截图测试要为每张卡指定一套胸前有完整布料的装扮（按卡里衣服的资料挑：上衣与胸罩两格都有东西；挑完看一眼确认），`squeeze_smoke.lua` 加 `--outfit`；在那之前，`C035` 的截图格只用数字判、不留图。

### 12.6 顺序与要动的档

| 步 | 内容 | 档 |
|---|---|---|
| 1 | 12.1 的参数与统计栏位（空的，回预设／0）＋ 12.2 柔软度倍率 | `squeeze.rs`、`ok_extract.h`、`KKRustExtract.h/.cpp`、`OKCharacterMCP.cpp`、CVar 一行在 `KKPreviewActor.cpp` 挤压那段 |
| 2 | 12.3 时间滤波＋测试用的 `step_s` | `squeeze.rs`、`OKCharacterMCP.cpp` |
| 3 | 第 9 节的翻面不连续＋12.4 摩擦 | `squeeze.rs` |
| 4 | 12.5 衣服跟随 | `squeeze.rs`（或新档 `squeeze_cloth.rs`）、`thigh_jiggle.rs` 只读借用它的映射、`ffi.rs`、`ok_extract.h`、`KKRustExtract.h/.cpp`、`KKPreviewActor.cpp` 挤压那段 |
| 5 | `Tools/tests/squeeze_matrix.lua`：上面四张验收表，每张带它的反面测试 | 新档 |

每一步各自建置（`cargo check` 两种、UE 两个目标）、各自提交；第 1 步先进去，后面的步骤才不会互相等。Rust 单元测试跟着每一步加在 `squeeze.rs` 里（滤波的时间曲线、摩擦的上限与滑回、衣服映射在合成网格上的结果），这些不需要 Unreal。

### 11.7 第一阶段收尾（2026-12-24，接在 11.6 之后；写在第 12 节后面只是因为文档往后加）

**`C087` 的修法已提交（`fccdd142e`）。** 找到的事：`UpdateForegroundHair`（`Plugins/KKUnityBundle/Source/KKUnityBundle/Private/KKPreviewRuntimeMaterials.inl:55`）以「她的元件数」当闸门（`:58-59`），数目一变就整段重跑。显示碰撞体的平板原本是她 actor 的元件，放上、拿掉各让它重跑一次，还被算进她的遮挡物（log 里 50 → 51 → 50）。修法是平板不再是她的元件（outer 是 world，挂在她的根节点下跟着走），她结束时在 `EndPlay` 清掉。

- 验证过的：改之后放平板、拿掉平板，读卡器 log 都不再出现「OK foreground eyes」那一行（改之前各一次）；两个 UE 目标建成功；smoke 全过（下表）。
- **没有验证的：`C087` 髋部的画面是否不再变。** 那要拍图，而这张卡预设的装扮不合「胸前与下身都有完整布料」（见下），没有拍。
- **还没解释的：** 那段重跑为什么会让髋部的衣服变样。用 `OK_FOREGROUND_DUMP=1` 把开卡时与之后强制重跑时列出的 54 个 mesh 逐行比对，名字、部件编号、是不是头发都完全相同；所以「衣服被一换一地重做、清单停在旧元件上」这个推断**不成立**。重跑做的事（重设前景材质三个参数、对每个 mesh 设 CustomDepth 与 stencil、清单变了才换 SceneCapture 的 ShowOnly 清单）读起来都不该动到衣服。可能的方向只剩两个，都没证实：清单里弱指标的比较让 ShowOnly 清单被整份换掉而触发了别的事，或者变样的原因其实是「她多了一个元件」这件事本身、而不是这段重跑。这是和挤压无关的既有问题（换头、换部件也会改元件数），要查得用一张装扮合规、而且重现得出来的卡。

**截图的规矩再收紧一层（协调者 2026-12-24）：** 只有看过装扮、胸前与下身都有完整布料的卡才留截图；其余只用数字。`C035` 的第 0 套盖住的地方很少；`C087` 的第 0 套胸前完整、但下身是高开衩；`C091`、`C004`、`C077` 的第 0 套没有人看过。所以 `squeeze_smoke.lua` 现在**预设不拍任何图、不写磁碟**（`2d1798364`），每一格只以 `squeeze_stats` 判；`--pictures` 只给确认过的卡用。第 11.4 节里所有「截图 ≤ 2N」的条件因此暂时都不跑，等每张卡指定出合规的装扮（脚本要加 `--outfit`）再恢复。

改完后的结果（只用数字）：

| 卡 | 检查 | `body_verts` | `region_verts.bust_L` |
|---|---|---|---|
| `C087`、`C091`、`C035` | 114 项，0 失败 | 9823／9823／9823 | 1007 |
| 备用 `C004` | （两张合计）76 项，0 失败 | 9265 | 1007 |
| 备用 `C077` | | 9437 | 1007 |

- **「至少两种拓扑」现在盖到了**：五张确认过的卡里有三种身体（9823、9265、9437），求解器在三种上都过，一行顶点编号都没有写死。胸部区域在三种身体上都是 1007 顶点（三种身体的胸是同一块网格，推断）。
- 开关前后的帧时间还没量（要独占）。

### 12.7 做到哪里（随做随记）

| 步 | 提交 | 验证 | 和上面设计不同的地方 |
|---|---|---|---|
| 1 柔软度倍率 | `f66492994` | Rust 7 过；两个 UE 目标；smoke 三张卡 141 项全过；CVar 那一项只用 `C087` 跑过 | 统计的栏位叫 `softness`（读卡器回 `softness_used`）。倍率本身先夹在 0.25–3 再乘，所以 `softness_scale` 100 配卡片柔软度 0.46 得到的是 1.38 而不是 1.5；测试改成 `softness` 1 × 100 来验夹值。 |
| 2 时间滤波 | `2bd1602ca` | Rust 9 过；两个 UE 目标；smoke 三张卡 171 项全过；整套 `cargo test --release --lib` 901 过 0 失败 | 见下 |
| 3 选面＋摩擦 | `341597c98` | Rust 11 过；两个 UE 目标（同一棵树的另一个对话连同这些改动建的）；smoke 三张卡 189 项全过 | 见再下面 |

第 2 步和 12.3 不同的三点：

- **没有滤波的开关是 `press_tau_s` < 0**（不是另一个栏位）。第一阶段的每一格都这样给，所以它们的数字和之前逐项相同；预设（0）是有滤波的。
- **测试的时钟不是 `squeeze_set` 的 `step_s`，而是另一个指令 `squeeze_step`（`dt_s`、`steps`）加 CVar `ok.Squeeze.Manual 1`**（开着时每帧不求解，只有 `squeeze_step` 推进）。一次推进很多步时只画最后一步。
- **`filtered_move_m` 量的是交出去的位移，在 mesh 自己的空间里**，和 `max_move_m`（她骨架空间里的压入量）差一个骨头缩放：三张验收卡上 2 cm 的压入交出去是 1.88–1.92 cm。所以时间曲线的断言比的是「同一次压入、没有滤波时交出去的最大位移」，不是 d；这样量到的是 0.632／0.964／1.000（0.03／0.1／0.3 秒），和算的一样。12.3 表里其余的门槛照旧，都过：短按后 0.2 秒剩 1.8%–2.9%，按 5 秒后蠕变 0.811、放开 0.5 秒剩 8.4%–8.6%，再 6 秒归零并撤掉 morph set；不要蠕变时同样的久按 0.5 秒后剩 0。

第 3 步和第 9 节、12.4 不同的地方：

- **选面的修法不是「按面法线与区域轴的夹角并混合」**，而是看她肉的中心落在盒子哪一面那一侧（各轴的距离除以盒子那一轴的半长）。薄板的平面一路压到底，真的移到旁边才换面；小方块（指节那种）照样会选朝着肉的那一面。测试每 1 mm 滑一步滑到 16 cm，相邻两步的最大位移差都 ≤ 2 mm，滑到底位移恰好是 0。
- **「滑回原位 `tangent_mean_m` ≤ 0.001」改了**：接触边缘压得浅，上限（摩擦 × 该处深度）也小，那里的皮肤去程就滑开了，回程会被往反方向带一点。这是摩擦本来就有的迟滞，不是误差。单元测试改成「滑 3 mm 再滑回，平均切向位移小于去程的五分之一、且不到 0.5 mm」（量到 0.12 mm）；抬起再放回才是重新算、恰好 0。
- 被带着走之后再把顶点推出碰撞体一次：不推的话，原本在板的圆角边旁边的皮肤被带到平面底下，会留 2 mm 在板里。
- **`ok.Squeeze.Friction` 这个 CVar 还没有。** 它要动 `KKPreviewActor.cpp`，提交当时那个档有别人未提交的改动。摩擦现在只能从 `squeeze_set` 的 `params.friction` 给，预设 0（关）。
- 三张验收卡量到的：摩擦 0.5、板滑 2 cm，平均切向位移 7.5–7.9 mm、最大 10.0 mm（正好是 0.5 × 2 cm），169–192 个顶点在滑；摩擦 1 是 13.5–14.8 mm；摩擦 0 恰好是 0；压入深度不变、板内没有残留。

第 4 步只做了一半（`571ab49a4`），而且**做出来的那一半在三张验收卡上一件衣服都带不动**：

- 做了的：`Tools/ok-extract/src/squeeze_cloth.rs`（衣服顶点绑到 4 cm 内最近的四个皮肤顶点、凹入鼓出都跟、数站到布外的皮肤）；求解器在时间滤波之后对「挂在身体骨架上的衣服」做跟随，经 `ok_squeeze_cloth` 交给 UE，每件衣服一个 'OKSQ' morph set；`params.cloth` < 0 关掉；统计 `cloth_parts`、`cloth_moved_verts`、`cloth_unfollowed_parts`、`cloth_poke_verts`、`cloth_poke_rest`、`cloth_ms`，读卡器另回 `cloth_shown`。Rust 15 过。顺便补上了 `ok.Squeeze.Friction`（预设 0.5；没给 `friction` 时用它，压着的时候改也立刻生效；smoke 三张卡 195 项全过）。
- **12.5 的前提错了。** 那一节把「自带骨架的衣服」当成少数、留到以后。实际上 `C087`／`C091`／`C035` 的衣服**全部**是自带骨架的（`skel_kind` 4、`runtime_accessory` 有值；各 11／5／3 件，上衣与胸罩都是），没有一件挂在身体骨架上。它们画的时候不是能挂 morph set 的元件，所以这条路碰不到它们；UE 端 `UpdateSqueezeCloth` 的上传在真实的卡上还没有被跑到过，只编译过。smoke 的衣服那一格三张卡都印「没有可跟的衣服，不判」，那不是通过。
- 要走的路（还没做）：自带骨架的衣服是在 `session.rs` 里它自己的求解中移动顶点的，就是 `thigh_jiggle::follow_own` 被呼叫的那四处；再由 `cloth_gpu` 决定这件衣服从 CPU 顶点画、还是留在 GPU 上加位移。挤压要在那四处旁边加自己的一步（那里的位置已经在骨架空间，`squeeze_cloth` 的结果可以直接用），并登记成第三种让衣服改走那条路的原因。那是 1 对 1 每帧都在跑的地方，也是布料 GPU 等价性守门盯着的地方，改动面比前三步大，做不做、何时做由协调者定。

**第 4 步的后半做了（`b02f81061` Rust、`bbf024005` C 接口与 UE），但只验了一部分就因为整合被叫停：**

- 做法：`squeeze::follow_own` 加在 `session.rs` 衣服自己的求解那四处（`thigh_jiggle::follow_own` 旁边）；求解器把被压皮肤的位移留给它，衣服下一次求解时带着走（所以衣服比皮肤晚一次求解）。没有人被压着时那一步只读一个 atomic。`cloth_gpu` 多第三种「改走 CPU 那条路」的原因。UE 端 `SqueezeCpuParts` 让这些衣服从求解结果画，压入有变化时要求再算一次姿势。
- 量到的（Rust 开卡测试，压 3 cm）：`C087` 12 件自带骨架的衣服里 6 件盖在胸前、带动 1173 个顶点；`C091` 6 件里 2 件、1742 个；`C035` 4 件里 1 件、805 个；最大位移不超过压入深度。板没碰到、`cloth` 关着、放开之后，衣服的输出与没碰过挤压时**逐位元相同**，也不留状态。读卡器里：每张卡盖在胸前的衣服都跟、都画出来，衣服那一步 0.02–0.03 ms。
- **那个开卡测试的第一版是空的**：它用 `skin_all()` 触发衣服求解，而那个函式只在共用 session 才跑衣服的求解，「不变」是白过的。看到「压着也没有衣服动」才发现。改成直接呼叫 `render_solved_accessories()`，并先断言求解真的算出了东西。
- **「站到布外」的量具换过，旧的那个不能用**：直接数「在绑定的布外面的皮肤顶点」，没压着时就有三五百个（衣服顶点本来就不正好盖在它绑的皮肤顶点上），压着时 493→502 看不出是什么。改成只量这次压入造成的（比没压时多突出 0.5 mm 以上）才看到真的有：`C087` 36 个、`C091` 19 个，最多 2 mm。成因是四个皮肤顶点的加权平均在压入量变化陡的地方比正下方的皮肤凹得深；修法是衣服沿朝外方向的位移不比它最近的皮肤顶点更往内（最近的皮肤完全没动也算，这个漏洞是单元测试抓到的）。修完三张卡都是 0。这是失败之后才换的量具；门槛 0.5 mm 没有为了过而调，修之前之后用的是同一个。
- **没验的**：读卡器 smoke 在最后一版上只跑到一半（`C087`、`C091` 的衣服格全过，`C035` 没跑到；停下前 151 项过、0 项失败）；整套 `cargo test` 在修穿出之后没重跑（之前 907 过）；**布料 GPU 等价性守门一次都没跑**（没有一键脚本，只有读 log 的 `cloth_gpu_gate_smoke.lua`）；开着时多出的帧时间没量；接进 1 对 1 不在这次范围。画面上衣服看起来对不对没有证据（仍然只用数字）。

还没做的：上一段「没验的」那几项、第 5 步（`squeeze_matrix.lua`；目前第 1–4 步的验收格先加在 `squeeze_smoke.lua` 里）、12.8 记的「姿势与碰撞体没变就沿用上一帧」。

### 12.8 开关前后的帧时间（2026-12-24，E 树 `2bd1602ca`，独占量测）

读卡器 1600×900、不限帧率（`t.MaxFPS 0`、`r.VSync 0`），平板压左胸 2 cm、有时间滤波（预设参数）、碰撞体不画。每种情形撷取 8 秒，读 Unreal 的 CSV 效能纪录，丢掉前 30 帧取中位数；只有数字，没有拍图。量测脚本是一次性的，没有进专案。

| 卡 | 情形 | 帧 | 帧 p95 | 游戏线程 | 绘制线程 | GPU |
|---|---|---|---|---|---|---|
| `C087` | 关（两次） | 3.44／3.32 | 4.33／4.12 | 3.43／3.31 | 2.44／2.42 | 1.49／1.49 |
| | 开，持续压住 | 4.37 | 5.14 | 4.36 | 2.46 | 1.51 |
| | 开，每半秒压一次放一次 | 4.34 | 5.58 | 4.34 | 2.54 | 1.52 |
| | 再关 | 3.26 | 4.06 | 3.24 | 2.39 | 1.49 |
| `C091` | 关（两次） | 3.34／3.35 | 4.16／4.23 | 3.33／3.34 | 2.39／2.41 | 1.54／1.54 |
| | 开，持续压住 | 4.55 | 5.37 | 4.55 | 2.49 | 1.56 |
| | 开，每半秒压一次放一次 | 4.49 | 6.08 | 4.49 | 2.57 | 1.56 |
| | 再关 | 3.31 | 4.13 | 3.30 | 2.40 | 1.53 |
| `C035` | 关（两次） | 3.36／3.37 | 4.19／4.19 | 3.36／3.37 | 2.43／2.45 | 1.48／1.47 |
| | 开，持续压住 | 4.59 | 5.53 | 4.59 | 2.53 | 1.50 |
| | 开，每半秒压一次放一次 | 4.57 | 6.12 | 4.56 | 2.61 | 1.50 |
| | 再关 | 3.55 | 4.51 | 3.54 | 2.52 | 1.47 |

单位都是毫秒。读法：

- **开着的代价是游戏线程多 1.0–1.2 ms**，和求解器自己回报的 `solve_ms`（0.98–1.02）对得上；绘制线程多 0.05–0.15 ms，GPU 多 0.02 ms 以内。同一件事量两次的差是 0.01–0.12 ms（`C035` 最后那次「再关」高了 0.18 ms，原因没查），所以绘制线程与 GPU 的差已经接近噪声。
- **「每帧都要重画位移」并不比「压住不动」贵**：反复压放时几乎每帧都重新上传（8 秒内上传一千多次，每次 0.10–0.17 ms），帧的中位数没有变高，只有 p95 高了 0.4–0.7 ms（那段时间测试自己每 0.25 秒起一个行程下指令，p95 里混着它）。
- **贵的是求解本身，而且压住不动时每帧都重算一遍。** 现在只要有碰撞体，每帧都从头解（她的姿势可能在变）。以 120 FPS 的 8.33 ms 预算，1.1 ms 是 13%。能省的地方有两个，都还没做：姿势与碰撞体和上一帧相同时直接沿用上一帧的结果（读卡器静止站姿时就是这样）；区域离碰撞体还远时不解。接进 1 对 1（第四阶段）之前要先做第一个，并在那个场景重量。
