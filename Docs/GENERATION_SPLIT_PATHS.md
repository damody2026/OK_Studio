# 按代分叉的清单（KK / KKS）

2026-12-07 建。这个专案同时读 **KK**（Koikatsu 1）与 **KKS**（Sunshine）两代的原作资料，
而「只建了其中一代的路径」会**一处一处地出现**：12-07 一天里同形的有三处（ME 注册清单只建 KKS 路径／
`_rimV` 只找 KKS 的 bundle 名／`oklib_convert` 的走访清单只有 `kks_decomp/plugins`）。
它每一次都以**另一个症状**出现，而那时没有人会把它连回前一次。

这张表是为了**修一处时把同族走一遍**。每一列写「KKS 怎么走／KK 怎么走／今天是不是只有一代」，
并带行号；判不了的写**未判**，不拿它排除任何东西。

> **这张表自己的范围**：下面「扫描」一节写明扫过什么。表外还有几处没被发现是**可能的**——
> 扫描的范围与精度都写在那一节里，不要把「表上没有」读成「不存在」。

## 一、原作资料的路径与名字

| 项目 | KKS 怎么走 | KK 怎么走 | 今天 | 依据 |
|---|---|---|---|---|
| MaterialEditor 注册清单的**目录** | `kks_decomp\plugins\KKS_Plugins\KKS_MaterialEditor` | `kk_decomp\plugins\KK_Plugins\KK_MaterialEditor` | **两代都建** | `accessories.rs:318-319`（`6ac052473`） |
| 同上的**档名** | `KK_Plugins.Resources.default.xml` | `KK_Plugins.Resources.default.xml` | 两代**同名** | `accessories.rs:323`；两边磁碟上各核过一次 |
| 同上的**内容** | 41 条，含 `Koikano/*` | **23 条，全是 `Shader Forge/*`** | 两份不同 | 12-07 量到 |
| `_rimV` 的 shader bundle 名 | `KK_Plugins.Resources.EC_Shaders.unity3d`、`KK_Plugins.Resources.KKS_Shaders.unity3d` | `KK_Plugins.Resources.KK_Shaders.unity3d` | **只有 KKS** | `accessories.rs:395-396` |
| BetterColorPicker dll | `BepInEx/plugins/KKS_BetterColorPicker.dll` | `BepInEx/plugins/KK_BetterColorPicker.dll`、`…/KK_Plugins/KK_BetterColorPicker.dll` | 两代都建（**正面例子**） | `saturation_lut.rs:86-89` |
| 碰撞设定 | `Config/KKS_Colliders.cfg`（**我们专案的**一份档案，不是游戏的） | 同一份 | 两代共用一份；**KK 自己的碰撞设定是否不同＝未读** | `dbone/game_colliders.rs:88` |

**档名那一列要紧**：两代的 xml 都叫 `KK_Plugins.Resources.default.xml`，分叉在**目录**
⇒ 一个按档名去找的扫描在这里会输出「没有分叉」，而它是错的。

### `_rimV` 那一列今天为什么只有 KKS

KK 的那个 bundle 名量过影响面：12 张卡上**正好一列**（c06 `cf_m_eyeline_kage`，唯一 `in-list` 的
那一列，`rim` 由 `None` 变 `Some(true)`），上界按构造是 1（`_rimV` 只在 `in-list` 那一支读 bundle）。
**没有人读过参考那一侧 c06 的眼线有没有宣告 `_rimV`** ⇒ 一个没有参考值的改动落在六列已验的旁边
会被归给它们 ⇒ 把那个名字**退出来**（`c4fd786d8`），只留下一行出声的 log：
一个 bundle 都没开就印「`rim` 是 `None` 因为什么都没读，不是因为这个 shader 没宣告它」。
重新落它只需要**一笔参考侧读数**，不必重新论证整刀。

## 二、基础库转换（`oklib_convert.rs`）

| 项目 | KKS 怎么走 | KK 怎么走 | 今天 | 依据 |
|---|---|---|---|---|
| 走访哪些目录 | `kks_decomp/plugins` | `kk_decomp/plugins` | **两代都建**（今天补） | `oklib_convert.rs:54` |
| 哪些档案算 library **source** | `starts_with("kks_decomp/plugins/")` | `starts_with("kk_decomp/plugins/")` | **两代都建**（今天补） | `oklib_convert.rs:73` |

这两行是**同一刀的两半**，不可只落一半：

- `default.xml` 不是 `.unity3d`，所以它不经 `:71` 的 `bundle` 判断，而是走 `:70` 的
  「`abdata/` 之外的 `.xml` 一律读一次」⇒ **对 xml 来说 `:54` 就够了**。
- 而 `.unity3d`（例如 `_rimV` 要的那个 shader 包）要 `:73` 把它归类成 `character`
  才会 `push` 进 `sources` ⇒ **只改 `:54`，那个 bundle 会被走访、却按构造永远不会变成来源**。

**这两行今天都不改画面**：它们只在**下一次转换**生效，而裁定是**不重新转换基础库**；
既有 OK 卡也不必 remake（`me-shader` 的答案录在每张卡自己的 pack，旧卡重放今天的答案＝降级）。
所以这里**刻意没有一个会绿的守门**——一个绿守门会说这件事已经完成了。

## 三、不是分叉，但名字看起来像

| 项目 | 实际 | 依据 |
|---|---|---|
| 库的 `game` 栏位 | `oklib.json` 的 `game`＝`"kk"`／`"kks"`，**两代都建**；缺栏位时回 `None`＝「**未定**」是刻意的答案（doc：never a guess），不是缺陷 | `oklib.rs:13`、`oklib.rs:2217 library_game()` |
| 外挂显示名 `KKS_Accessory_States` | 那是**显示名**；比对用的是 `guid:"Accessory_States"` ⇒ 行为与代无关 | `appearance/properties/plugins.rs:42` |
| 外挂 GUID `KK_PregnancyPlus`／`KK_InvisibleBody`／`KK_AnimationController` | 这些外挂在**两代里都叫 `KK_*`** ⇒ 不是分叉 | `card.rs:2776/2784`、`compat_audit.rs:244` 等 |
| 输出档名 `KKSDefaultSaturationLUT*.png`、`char_*.kks.png`、`kk_{id}` | **我们自己**产物的名字，不是去读原作的键 | `saturation_lut.rs:117-118`、`studio_scene.rs:1289`、`material_editor.rs:431` |

## 四、出货路径那个空闸门：有界的残余风险

`me_shader_registration` 在**两份注册清单都解析不出来**时对任何 shader 回 `(true, None)`
（`accessories.rs:322`）⇒ 卡片要换成什么 shader 就换，没有检查。而**不带游戏开 OK 卡走的正是它**。
三个量到的条件并列：

1. **基础库两份 `default.xml` 都没有。** 扫 `sources.okidx`（`gamefs` 真正查的那一份），
   用索引自己的拼法（**全小写＋正斜线**，混大小写的 needle 不管在不在都不会命中）：
   `kks_plugins` 0 笔、`default.xml` 0 笔；活性与分母 `abdata` 14023 笔、`.unity3d` 14489 笔。
2. **库的 `game` 是 `None`。** 按设计如此（上面第三节）⇒ 开卡那一侧问不出「这张卡是哪一代」。
3. **不带游戏的那个组态按构造没有 decomp 树**（根是 `X:/NoGame` 一类）。
   反过来：**给了真的游戏根，这台机器上清单是找得到的**——(A) 落地后量到 47 个换 shader、
   `generation=KK`、11 个被拒（牙 4 ＋ 眼线 2 ＋ SkinPlus 1 ＋ 保留 4）。

**而第 3 点底下那句「所以那个空闸门是出货路径专有的」是反的，2026-12-08 量到**（更正）：
101 张 OK 卡、`X:/NoGame` ＋基础库（就是出货路径）里 **84 张解析到清单**
（`me shader list generation=KKS names=41 from=<库>\kks_decomp\plugins\…\KKS_MaterialEditor`），
`why=no-list` **0 行**、`report_me_shader_list_unavailable` **0 行**，其余 17 张根本没问。
第 1 点仍然成立（那个 xml 不在库的磁碟、也不在 `sources.okidx`，两边都核过）
⇒ 排除法剩下**卡片自己的 pack**：转换时读过它、录了进去。
**所以清单是逐卡的性质，不是库的性质**——在有 decomp 树的机器上转的卡带着清单，
没有的才走那条空闸门。那一列仍然要存在（那张卡的闸门真的是空的），
只是「出货路径专有」四个字是错的，而**一个「库里没有」不等于「开卡时拿不到」**：
问之前要列出那条路上**所有的提供者**（卡 pack／库磁碟／库索引／游戏根），
一个 0 要写成「我问的是哪一个提供者，那里 0 笔」。

**而这同一笔读数把下面那个耦合从推论变成量到的**：那 84 张是 KKS 卡、用 KKS 的 **41** 条答，
而**一张 KK 卡在这座库上也会被那 41 条答**，不是 KK 自己的 23 条——
因为答它的是卡片 pack／库这一侧，而不是卡片那一代。**现在它在出货路径上量到了。**

**这道闸门今天不是静默的**：走到那个出口会把一列写进使用者看得到的那份清单
（卡片的 `missing=`／读卡器的 log），而那一列明写是哪一种缺——
`was accepted without checking`，不是「少一个 mod」（`outfit_gaps.rs`，守门 `4ce3a35cc`）。

**要把它填起来，先要解一个耦合**：一座库只装一个游戏的原版资料，而
**一座 KKS 库替一张 KK 卡作答会用错那一代的清单**（41 条 vs 23 条，第一节）
⇒ 光把清单录进库，闸门会从「空的」变成「用错那一代作答」，而后者更难发现。
`game` 栏位是解这个耦合的材料，**而它绝不可以手写**：它守的是「外来卡」判定，
写错一个代比没有更糟（会开始拒对的卡或收错的卡）。

**还没做的那一段**：端到端（不带游戏开 OK 卡、且捕捉得到 `ok-extract` 的 stderr）没有跑过
⇒ 风险不是那条臂到不了，是**守门没有涵盖「到达」那一段**。

## 五、扫描（这张表的范围与精度）

`Tools/ok-extract/src/**/*.rs`，**192 个档案、16 个目录**，排除 `tests.rs` 与档名含 `test` 的；
取每一个含 `KKS`／`kks`／`KK_`／`KK.`／`kk_` 的**字串字面量**，共 **241 笔**。
把字面量里的代字样抹掉当 key（长的先抹，`KKS` 绝不会被读成 `KK`），在**同一个档案内**分组：
一个 key 两种拼法都有 ⇒ 那一处两代都建（**15 个**，这是分组规则的活性证明）；
只有一边 ⇒ 单代（**126 个**）。

- **不合成 needle。** 第一版是「把 KKS 换成 KK 去搜」，而它产生
  `kks_decomp\plugins\KK_Plugins\KK_MaterialEditor` 这种**按构造永远不会命中**的 needle
  ⇒ 两代都建的那一处被报成单代。一个不可能命中的 needle 和「不存在」长得一模一样。
- **那 126 个里大多数不是分叉**：原作卡的测试 fixture 档名（`KK_091207.png` 一族）、
  `#[ignore]` 的 skip 讯息、我们自己产物的名字。上面四节是**逐个读过**之后留下的。
- **已知的精度缺口**：key 只抹代字样，所以多一层目录会被分成两个 key——
  `…/KK_Plugins/KK_BetterColorPicker.dll` 因此被报成单代，而它那一处其实两代都建。
  反过来，**同一个分叉若住在两个不同档案里，这个扫描看不到**（它只在档案内分组）。
- 另有一类这个扫描按构造抓不到：**不靠字串字面量**的分叉（旗标、`enum`、按呼叫者传进来的代）。
  例如 `accessories.rs:623-638` 的 `section(zip, kk)` 用一个 `kk: bool` 分流 manifest 的 tag
  （KK 三个／KKS 两个）、各自一份 `RECORDED_*` 与 scan 名——**那一处两代都建**，而它不在上面的 241 笔里。

> 所以每一个「0 笔」都要写成「**我扫过的范围是 X，这个范围里 0 笔**」。
