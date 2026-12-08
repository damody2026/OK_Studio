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
| `_rimV` 的 shader bundle 名 | `KK_Plugins.Resources.EC_Shaders.unity3d`、`KK_Plugins.Resources.KKS_Shaders.unity3d` | `KK_Plugins.Resources.KK_Shaders.unity3d` | **两代都建**（12-08 落地） | `accessories.rs:405-409`（`4e811c3c2`），守门 `the_rim_read_opens_all_three_generations_shader_bundles` |
| BetterColorPicker dll | `BepInEx/plugins/KKS_BetterColorPicker.dll` | `BepInEx/plugins/KK_BetterColorPicker.dll`、`…/KK_Plugins/KK_BetterColorPicker.dll` | 两代都建（**正面例子**） | `saturation_lut.rs:86-89` |
| 碰撞设定 | `Config/KKS_Colliders.cfg`（**我们专案的**一份档案，不是游戏的） | 同一份 | 两代共用一份；**KK 自己的碰撞设定是否不同＝未读** | `dbone/game_colliders.rs:88` |

**档名那一列要紧**：两代的 xml 都叫 `KK_Plugins.Resources.default.xml`，分叉在**目录**
⇒ 一个按档名去找的扫描在这里会输出「没有分叉」，而它是错的。

### `_rimV` 那一列：退出来过一天，12-08 带着参考值落地

KK 的那个 bundle 名量过影响面：12 张卡上**正好一列**（c06 `cf_m_eyeline_kage`，唯一 `in-list` 的
那一列，`rim` 由 `None` 变 `Some(true)`，`rim_non_null` 31→32、`rim_unknown` 1→0），
上界按构造是 1（`_rimV` 只在 `in-list` 那一支读 bundle）。
当时**没有人读过参考那一侧 c06 的眼线有没有宣告 `_rimV`** ⇒ 一个没有参考值的改动落在六列已验的旁边
会被归给它们 ⇒ 先把那个名字**退出来**（`c4fd786d8`），只留下一行出声的 log：
一个 bundle 都没开就印「`rim` 是 `None` 因为什么都没读，不是因为这个 shader 没宣告它」。

**那一笔参考侧读数到了，所以它落地了**（`4e811c3c2`，12-08）：B 线读出参考那支 shader
**宣告 `_rimV = 0.75`**，同一欄在 `main_skin`（0、0.4）、`main_hair`（0.5）、`main_item`（0）上读成值、
在 `toon_eye*`／`Standard` 上读成缺席，35/35 列与 `KKGI1204` 相同（12-07）。
守门两半分开：名字（离线，带分母 3）与**值**（`the_kk_shader_bundle_declares_rimv_as_the_reference_reads_it`，
`#[ignore]` 的游戏 oracle，`OK_TEST_KK_ROOT` 指向 KK 安装，缺资料**失败**而不是静默跳过）。
**我们带过去的是「宣告」不是那个值**：`shader_has_rim: Option<bool>` 只喂
`material_has_rim_property`／`apply_material_editor_remove_rim`；UE 的配方对一个没存 `_rimV` 的材质
用不用 0.75，是 UE 那一侧没有人读过的一列。

⇒ **重新落一个退出来的名字只需要那一笔读数**，不必重新论证整刀 —— 这一列是那句话的实例。
而**这一行写成「只有 KKS」而程式已经是三个名字，就会让下一个人去落一个已经落了的刀**（12-08 发生过）。

## 二、基础库转换（`oklib_convert.rs`）

| 项目 | KKS 怎么走 | KK 怎么走 | 今天 | 依据 |
|---|---|---|---|---|
| 走访哪些目录 | `kks_decomp/plugins` | `kk_decomp/plugins` | **两代都建**（`296ae12de`，12-07） | `inventory` 的 `for dir in [...]` 走访清单（12-08 时在 `oklib_convert.rs:65-66`） |
| 哪些档案算 library **source** | `starts_with("kks_decomp/plugins/")` | `starts_with("kk_decomp/plugins/")` | **两代都建**（同一刀） | `inventory` 里的 `decomp_plugins`（12-08 时在 `:77`） |

**依據那一欄写符号 ＋ 「某日时的行号」，不写光一个行号**：这一节的注解在 12-07 之后长了十几行，
而 12-08 有人按旧的 `:54` 去读，**那里现在正好是解释这一刀的注解** ⇒ 读起来像「只有 KKS」仍然成立，
于是整块工作被重新派了一次。**一个漂移的行号指到讲那件事的注解，比指到不相干的程式更难发现。**

这两行是**同一刀的两半**，不可只落一半：

- `default.xml` 不是 `.unity3d`，所以它不经 `bundle` 那个判断，而是走它前一行的
  「`abdata/` 之外的 `.xml`／`.cfg`／`.csv`／`.txt`／`.png` 一律读一次」⇒ **对 xml 来说走访清单就够了**。
- 而 `.unity3d`（例如 `_rimV` 要的那个 shader 包）要 `decomp_plugins` 把它归类成 `character`
  才会 `push` 进 `sources` ⇒ **只改走访清单，那个 bundle 会被走访、却按构造永远不会变成来源**。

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
2. **库的 `game` 是 `None`。** 按设计如此（上面第三节）⇒ **缺的是库那一侧，不是卡那一侧**：
   卡是哪一代**读得出来**，而且是按它是什么读的 —— `card::card_is_kk`（`card.rs:2333`）读卡片 PNG
   里的 marker 并**精确相等**比 `【KoiKatuChara】`（注解写明为什么不能用子串：Sunshine 与 Special Patch
   的 marker 都带 `CharaSun`／`CharaSP`），**不看档名也不看前缀**
   （那条规矩是 12-08「`kk_` 前缀不是代的标记」那一笔撤回换来的）。
   `oklib.rs:2245 card_is_foreign_to_library` 就是拿这个去对库的 `game`
   ⇒ 两边各读到了什么决定它答不答这张卡，而库是 `None` 时两者比不起来。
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

**端到端那一段 12-08 跑了**（不带游戏开 OK 卡 ＋ 捕捉 `ok-extract` 的 stderr，101 张）
⇒ 上面那笔「84 张解析到清单、`why=no-list` 0 行」就是它。它建立的是**`in-list` 那一支到得了**；
**那个空闸门这一族 101 张一次都没走到**（0 行）⇒ 它的「到达」仍然没有被任何守门涵盖，
而现在知道的是：**在这个族群上它的分母是 0**，踩到它的是「在没有 decomp 树的机器上转出来的卡」。

**而它现在说得出自己是哪一种 0**（12-08）：`me_shader_default_list` 之前只在**找到**时印
`generation=`／`names=`／`from=<目录>`，**找不到时一行都不印** —— 而呼叫点的 `why=no-list` 只说
「caller 走了接受任何名字那个出口」，不说那个查找为什么空的。四种状态要做的事完全不同：
根本没有 decomp 树／有树而 xml 不在／xml 在而读不出来（不是 UTF-8）／**xml 读到了而解析出零条**。
最后那一种是**解析失败穿着一个「通过」的值**：空集合会让每一个 ME shader 过不了 `in-list`、
落到 tree path 去（而 tree path 会拒绝它不认得的）—— 所以**行为保持原样是两害里轻的那一个**
（把它当成 `None` 就是接受任何名字那个出口，正是牙与眼线怎么坏的），**被修的是那个读数**。

形式是一个标签而不是一行 `profile::line`：stderr 上的一行在行程内断不了言，而那一行**印的就是
标签本身**，所以守门不可能通过而 log 讲另一件事。标签里带的是那次读自己的 `io::ErrorKind`
（`NotFound`／`InvalidData`），**刻意不另外查一次「目录在不在」**：这条路上多一个 tree query
就是多一个**被记录的问题**，而既有的 OK 卡没有它的答案（`okLt`，而 `reseal` 封不了）。
守门 `the_list_lookup_says_which_generation_answered_or_which_kind_of_nothing`（四个状态），
反面臂是把标签写成常数 ⇒ `FAILED`、exit 101、讯息指名它自己那一侧（`... from: list`）。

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

### 12-08 重扫一次：范围、它自己的精度，以及为什么和 12-07 的数字不可比

同一个范围（`Tools/ok-extract/src/**/*.rs`，**192 个档案、16 个目录**，排除 `tests.rs` 与档名含 `test` 的），
而**取字面量的实作是这一趟自己写的**：regex `"(?:[^"\\]|\\.)*"`，留下含 `KKS`／`kks`／`KK_`／`KK.`／`kk_` 的，
代字样抹掉当 key（长的先抹），在同一个档案内分组。两趟：

| 趟 | 剥注解 | 字面量 | 两代都建 | 单代 |
|---|---|---:|---:|---:|
| A | 否 | 206 | 13 | 128 |
| B | 是（逐行去掉 `//` 之后的部分，命中 16466 行） | 171 | 10 | 114 |

- **和 12-07 那三个数（241／15／126）不可比**：字面量总数 206≠241 ⇒ 两趟的提取器不是同一个
  ⇒ **`13 < 15` 不可以读成「有一处从两代变回单代」**。要有可比的基线，就得记下提取器本身。
- **`both` 是下界，而抓到它的是一个已知为正的落点**：`clothes_texture.rs:1114-1117` 的程式里
  **四个拼法都在**（直接 grep 过）⇒ 它是两代都建；**而 B 趟把它丢了**（A 趟的 both 清单里有它）
  —— 逐行剥注解会在某处把引号配对弄歪，之后整个档案的字面量配对就偏了。
  ⇒ 剥注解修掉了 single 清单的噪声（52→19 笔像路径的），**而它自己引入了一个「假单代」的失效模式。**
  一个为找分叉而建的扫描，必须有一个**已知两代都建的落点**当控制，否则它的 `both` 不知道掉了几个。

**B 趟 19 笔像路径／档名／bundle 名的单代字面量，逐笔读过**（分类相加＝19，这是它自己的检查）：

| 笔数 | 是什么 |
|---:|---|
| 10 | 原作卡的测试 fixture 档名（`KK_226176.png` 一族） |
| 3 | 读出来**在 `#[test]` 里面**：`dbone/ver02.rs` 的 `/KKS_Colliders_`（**我们自己产物**的名字）、`dbone.rs` 写的假树 `BepInEx/plugins/KKS_Colliders.dll`、`unity.rs` 的 `#[ignore]` fixture 路径 |
| 2 | 已在上面表上的列：我们专案自己的 `Config/KKS_Colliders.cfg`；`KK_Plugins.Resources.default.xml`（**两代同名**，所以「单代」在这里是对的） |
| 2 | `#[ignore]` 的 skip 讯息（`set OK_KK_ROOT …`） |
| 1 | 已知的精度缺口：`KK_Plugins/KK_BetterColorPicker.dll`（多一层目录 ⇒ key 被分成两个，它其实两代都建） |
| 1 | 提取器的误配（`mmdd.rs`，一个跨行吃掉的「字面量」） |

⇒ **这个范围、这个提取器，这一趟 0 笔新的分叉。** 而「不靠字面量的分叉」（旗标、`enum`、
呼叫者传进来的代，例如 `section(zip, kk)`）按构造仍然不在这 171 笔里。

> 所以每一个「0 笔」都要写成「**我扫过的范围是 X，这个范围里 0 笔**」。
