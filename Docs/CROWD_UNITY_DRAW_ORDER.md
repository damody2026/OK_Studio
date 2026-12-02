# 人群房间的 Unity 混合部件绘制顺序（2026-12-01，F 组）

读卡器与 OK Studio 已经按 Unity 的顺序给混合部件排名，**人群房间没有**，所以同一张卡在读卡器对、
在人群里错。这一份讲人群这一侧怎么做、为什么不照抄另两边的做法，以及它守不住什么。

相关：[Docs/ERROR_LOG.md](ERROR_LOG.md) 2026-12-01「ME 换成 main_item_studio_alpha 的旗袍不写深度」、
[Docs/CROWD_ROOM.md](CROWD_ROOM.md)。

## 要修的是什么

Unity 依队列顺序画透明部件，**队列里带 `ZWrite On` 的半透明 shader 会写深度**，所以它后面的东西
对之后画的每一个部件都被深度测试挡掉。C087（丽塔）的旗袍底布被 Material Editor 换成
`Shader Forge/main_item_studio_alpha`（队列 3000，原作写深度），吊带袜在队列 3060：原作里吊带袜
被旗袍挡住，我们这边 UE 的半透明不写深度，吊带袜整片画在旗袍上，看起来像半透明白蕾丝。

Rust 那一半（卡片里材质缺 shader 状态纪录）已由 `shader_states::complete_swapped` 修好
（`4023ebdda`），所以**人群这边拿到的 `_ZWrite` 已经是对的**；缺的只是「谁来排名」。

## 人群不能照抄读卡器／Studio 的做法

| | 读卡器 / OK Studio | 人群房间 |
|---|---|---|
| 一个角色由几个 primitive 画 | 每个部件一个 component | **一整个角色一个** `UInstancedSkinnedMeshComponent`（多 section） |
| 排名放哪里 | 每个 component 自己的 custom primitive data | 一个 component 只有**一份** custom primitive data |
| 写深度的部件 | 那个 component 自己开 custom depth、stencil = 它的排名 | custom depth 是整个 component 的开关 |

材质里的排名参数（`__OK_UnityDrawRank`）宣告成 `bUseCustomPrimitiveData`，所以 MID 改不动它；
那些材质母本是 `Tools/GpuPoseAudit/PrepareRuntimeSharedMaterial.cpp` 产的资产，改母本等于重产
三棵树共用的材质库，这一轮不动。

## 人群这一侧的做法

`Source/OpenKoikatsu/OKCrowdRuntimeDepthOrder.inl`：

1. `Commit` 时算出她哪些 mesh material slot 是「半透明且 `_ZWrite >= 0.5`」（`DepthOrderSlots`）
   与它们的队列（`DepthOrderQueues`，只为了日志）。
2. 有这种 slot 的角色多一个 component（`DepthOrderGpu`）：同一份 mesh、同一个姿态 provider，
   **只画 custom depth／stencil**，stencil = 1；其他 slot 换成一个半透明材质，custom depth 那一趟
   会跳过它（和前发那一份 `AttachFrontHair` 一模一样的手法）。
3. 她被画出来的那一份（`E.Gpu`）带排名 2，于是她的半透明材质在「stencil 比自己的排名小、
   custom depth 更近」的像素上丢掉自己（`OKAddUnityTranslucentDepthTest`）。
4. 没有这种 slot 的角色排名留 0 —— 0 就是不测试，所以**其他卡一行行为都没变**。
5. 前发那一份也写 custom depth，所以 `ForegroundStencil` 从 `1+I%254` 改成 `2+I%254`，
   把 stencil 1 留给写深度的部件；前发赢了那个像素时留下的 stencil 测试会忽略，宁可不丢、
   不要丢错东西。

## 它守不住什么（这不是读卡器那一套的等价物）

一个 component 只有一份排名，所以「排在写深度部件**之前**、又在它后面」的半透明 section
（队列更低，或同队列但更远）在这里会被丢掉，而 Unity 是把它混在写深度部件底下。
**差别只在写深度部件自己透的地方**，而且只发生在有写深度部件的角色身上。

C087 实际上有 **5 个**写深度的 slot，队列 2901、3000、3060、3150（日志那行印出来的），
所以队列更高的写深度部件也会去测队列更低的部件。救它的是材质里那个偏移：

```
CustomDepth < Depth*.999 - .5   // 要近上 0.5 cm 加 0.1% 才算挡住
```

贴在同一个面上的层（3150 的花纹贴在 3000 的旗袍上）差不到这个距离，所以互相不丢；
真的分得开的面（吊带袜在旗袍里面，差几公分）才会被挡，而那正是要修的。
吊带袜（3060）也是写深度的，但它在旗袍**里面**，旗袍的像素后面是它，不是前面，所以旗袍不会破洞。
**这是靠几何站得住，不是靠机制站得住**：哪天有一张卡的写深度部件在另一个半透明部件前面几公分，
这里会丢掉本该混进去的东西。

要做到逐 section 精确，得把她的 section 拆到两个画出来的 component（`ShowMaterialSection` 办得到），
但那会让她的半透明部件与**别的角色的**半透明部件之间的顺序改由 sort priority 决定，
跨角色顺序整个变掉 —— 判定那是更差的交换，没做。

## 开关与默认值

| 开关 | 默认 | 作用 |
|---|---|---|
| `OK_UNITY_DEPTH_TEST=0`（环境变数，和读卡器、OK Studio 同一个） | 未设 | 开场就不建那一份 copy、排名留 0；**反面测试用的硬开关** |
| `ok.Crowd.DrawOrder` | **1** | 0 在游戏跑着的时候整个关掉（copy 不画、排名回 0），同一个 process 里 A/B 用 |
| `ok.Crowd.DrawOrderRange` | **1500**（cm） | 远过这个距离的角色不进 custom depth（0：每个角色都进） |

距离这一条是效能必要的，不是调味：一百个角色全进 custom depth，render thread 多 4.5 ms
（见下面的量测）。远处那一点错画只有几个像素，和「15 m 外不画描边壳」是同一个取舍。
**代价说清楚：15 m 外的角色仍然是旧画法**，旗袍那类问题在远处还在。

## 验证

### 画面（C087，单人房间，`--editor --count 1 --follow C087`，1280×720 原尺寸）

| | 档案 |
|---|---|
| 改前＝反面测试（`OK_UNITY_DEPTH_TEST=0`） | `F:\OpenKoikatsu\Saved\Reports\f-crowd-c087\shots\C087-before-01.png` |
| 修正后 | `F:\OpenKoikatsu\Saved\Reports\f-crowd-c087\shots\C087-after-01.png` |

改前：吊带袜、内裤整片盖在旗袍上（白蕾丝，还看得到内裤颜色）；修正后旗袍干净，只有裙摆下面
露出来的白袜。关掉开关就回到旧样子，这就是反面测试：**守得住**。

### 谁会被影响：**全部 100 张，不是只有 C087**

日志每个角色印一行（`Runtime draw order <id>: depth-writing blended slots=N queues:...`）。
100 张卡**每一张**都至少有一个写深度的混合部件：33 张 1 个、27 张 2 个、20 张 3 个，
最多的 C001 与 alice 各 13 个。队列最常见的是 2901（眼睛／眼线，原作的虹膜本来就写深度）与
3000（衣服）。所以这不是「一张卡的修正」，是整个房间的画法改变。

### 效能：**同一个 process 里交错量**（跨 process 的趟数不可比，见 ERROR_LOG）

`run_crowd_room100.lua --count 100 --benchmark 30 --warmup 90 --cases`，一次载入、依序套用
`ok.Crowd.DrawOrder` / `ok.Crowd.DrawOrderRange` 各量 30 秒，off 与 on 交错，1920×1080：

| case | frame ms | render ms | draws |
|---|---|---|---|
| off ×3（第 2、3、4 段） | 8.96 / 9.18 / 9.17 | 7.09 / 7.27 / 6.82 | 5424 |
| on，15 m 距离（预设）×2 | 9.38 / 9.36 | 7.58 / 7.82 | 5424 |
| on，每个角色都进 ×2 | 11.89 / 11.94 | 11.87 / 11.92 | 5675 |

- **预设（15 m）：帧时间 +0.2 ms，draw call 不变**；off 自己三段的散布就有 0.22 ms，
  所以这个差在这个房间的噪声里，**说不出它是不是真的**，只能说「不大于噪声」。
- **不限距离：帧时间 +2.8 ms、render +4.8 ms、draw call +251**。这就是距离限制存在的理由。
- 由此推出每个近处角色约 +0.03 ms（2.8 ms ÷ 100）；房间的量测镜头是全景，15 m 内几乎没有人
  （on 的 draw call 和 off 一样），所以**上表的 on 量到的是地板不是天花板**，近距离的真实成本
  用「每人 0.03 ms」去估。
- 第一段（off-1，6.40 ms）明显比后面快，是还没暖完：**只看第 2 段以后**。
- 记忆体：`gpu_pose_peak_charged_bytes` 两边都是 78 405 776，没有变。那一份 copy 共用同一个
  mesh、同一个姿态 provider、同一批材质实例，新增的只有 100 个 component 本身。

### 其他卡没有变色或变暗

同一个 process 里翻 `ok.Crowd.DrawOrder` 拍前后（她在走路，所以姿势会差一点，但颜色、亮度、
哪一层盖哪一层看得出来）：

| 卡 | 写深度 slot | 档案 | 结果 |
|---|---|---|---|
| C001（最坏情况，13 个） | 2901 3000 2850 3030 | `shots\C001-on.png`、`C001-off.png`、`C001-on-2.png` | 开关两边一样；粉色连身衣的色调、肚脐与身体明暗都没变 |
| C019（有 3060 吊带袜那一层） | 2901 3000 2850 3060 | `shots\C019-on.png`、`C019-off.png` | 一样 |
| C087 | 2901 3000 3150 3060 | `shots\C087-cvar-on.png`、`C087-cvar-off.png` | off 回到白蕾丝、on 干净 —— **cvar 这个开关是真的在开关它**，上面那组效能 A/B 量的确实是开与关 |

（全部档案在 `F:\OpenKoikatsu\Saved\Reports\f-crowd-c087\shots\`。）

一开始我以为「只有有写深度部件的角色会变」，**那是错的**：100 张卡每一张都有。所以
「其他卡不变」靠的不是范围小，是那些卡的几何本来就不会互相挡 —— 这一点只能靠看，看了三张。

### 读卡器没有回归

这一轮改的档案只有 `Source/OpenKoikatsu/OKCrowd*`（`git diff --stat` 可查），读卡器与 OK Studio
的程式一行没动，`Plugins/` 与 `Tools/ok-extract` 也没动。
