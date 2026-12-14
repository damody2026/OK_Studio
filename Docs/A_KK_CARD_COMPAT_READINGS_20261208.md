# A 线（KK 卡相容／`Tools/ok-extract`）的读数，2026-12-08

这些条目本来要写进 [Docs/ERROR_LOG.md](ERROR_LOG.md)，而取样时那个 path 上有**另一条线未提交的
28 行**（标题「一个 `cmd | grep > file` 的空档案，和『还在编译』『在跑那个慢的』『grep 还没 flush』
长得一模一样」，不是我的）⇒ 照「一个共用档上有别人未提交的改动时不要碰它」，这一则落在这里，
那个 path 乾净之后再并回 `ERROR_LOG.md`。判「谁还占着」看的是 `+## ` 的标题，不是行数。

## 2026-12-12 虹膜偏亮：**本格所有「只有 c08」的推论作废**，而那个筛连带失效

**先读这一句**：**「只有 c08 有这个症狀」从头到尾没有读数**，而 B 线一量就倒（补註一一八）：
```
虹膜上缘以下的平均 luma（原作／我们，L｜R）
  c08  d1–d4  46/107 39/112 46/117 42/124 ｜ 45/94 34/96 44/103 49/109   ⇒ 我们亮 ~60–75
  c12  d2–d5  81/110 80/117 82/125 90/139 ｜ 76/119 87/122 99/122 …      ⇒ 我们亮 ~30–45
  c01  d2–d7  148/166 … 151/181           ｜ 146/166 … 155/183           ⇒ 我们亮 ~18–30
限定：我们是 gaze 0、原作是各卡自己的 gaze ⇒ 只支持「不独有」，不支持量化
```
⇒ **现在的形狀是「**每张卡都偏亮，c08 最大**」，不是「只有 c08」。**
⇒ **而那让「它随不随卡而变」这个筛**整个失效**** ⇒ **凡被「它不随卡而变」排除掉的输入，全部回到候选集**
（`_LightColor0`、ambient alpha 那条政策、**而最强的是我们 port 漏掉的那一项** —— 一个 port 的缺口不随卡而变，
而它的形狀正好是「每张卡都偏亮、幅度不同」，方向也对）。

**成因确认（c08 的 11 列）：**只有 c08 的眼线不跟着眼球缩放****
```
rest→skin 的跨度比（条件＝gaze 0、全开；基準＝各部件自己的 rest 跨度）
  卡    虹膜    眼白    **眼线**   眼线/眼白   整体尺度
  c08   2.26x  2.34x   **1.67x**   **0.71**    2.34x   ⇐ **眼线落後 29%**
  c12   0.65x  0.59x    0.67x      1.14       0.59x
  c01   0.69x  0.67x    0.69x      1.03       0.67x
而「眼线伸到虹膜上方」（以眼白跨度为单位）：rest 0.468 ⇒ skin **c08 0.079／c12 0.577／c01 0.486**
```
⇒ **三张卡里只有 c08 的眼线跟不上眼球，而 c08 正是唯一有那 11 列的卡**（c12 差 1 列、c01 差 1–2 列）
⇒ **⇒ 成因确认，而它是**这张卡特有**的，不是构造上的**
⇒ **而 c08 的整体尺度是另两张的 3.5 倍（2.34x 对 0.59x／0.67x）** ⇒ **候选机制：一个眼球吃满、眼线只吃到部分的尺度，而它只在尺度大的卡上看得出来**
⇒ 已排除的随卡输入：**身形**（关掉逐位元相同）、**ABM／ABMX**（`OK_ABM_DUMP=Eye` ⇒ printed=0 of 32）、**骨的缩放**（无偏离 >0.1）；
   而**脸部 FBS** 关掉後覆盖回来 80%（0.00799 ⇒ 0.01441）⇒ **它是成因的一部分，但不是全部。**

**作废：那条 `s` 曲线（基準错 ＋ 符号错）**
```
对齐之後 c08 比原作**暗**（−16／−25），而 c12／c01 偏亮（+71／+64、+33／+33）
⇒ 「c08 偏亮最多」整个是错位的产物 ⇒ **那条曲线从「暫停」改成「作废」（读数留着）**
⇒ **而新的形狀是：两张卡偏亮、一张卡偏暗** ⇒ **「我们到处偏亮」的解释死了。**
```

**二次排除：贴图左右不对称（而这一次死在一个预先写下的预测上）**
```
校正後的左右差：c08 8.1／c12 3.6／c01 1.2；而贴图不对称 5.73／6.37／**9.55**
⇒ 预测「c01 最大」而实际 **c01 最小** ⇒ **反向** ⇒ **排除，而这一次比第一次乾净**（第一次死在基準错的 18 上）
```

**复活的候选：贴图左右不对称（原排除理由已倒）**
```
原排除理由：**反相关** —— c08 的贴图最对称（mean|L−R′| 5.73）而画面左右差最大（**18**）
而那个 18 是**基準错误**的产物：用两侧各自的虹膜上缘重算之後 **18 → 8**（底约 3）
⇒ **而 8 与 5.73 是同一个量级** ⇒ **那个反相关没了** ⇒ **候选复活**
而机制完整：**我们两眼的取样是精确镜像**（`baked_R ＝ 1 − baked_L`）
   ⇒ 一张**本身左右不对称**的贴图被镜像取样，两眼就得到不同结果，量级 ≈ 贴图的不对称
   ⇒ 而原作有 per-eye 的 U 不对称（视线项）⇒ 它取的不是镜像位置 ⇒ 可能正好不放大那个不对称
待：**c12／c01 用两侧各自上缘重算的左右差** ⇒ 与贴图不对称（c08 5.73／c12 6.37／c01 9.55）**同序 ⇒ 确认**
```
⇒ **而这一笔的形狀与下面那条依赖线同家**：**一个**排除**也可能建在一个後来被修正的数字上**
⇒ **所以「撤回要写下我是因为什麼撤的」对**排除**一样适用** —— 我那一笔的理由是「反相关」，而相关性用的是 18。

**方法註（免得下一个人拿错的数去比）**：我们读回的 `_MainTex_ST` 是 `1, 1, ±0.026854, −0.050259` ——
**scale 是 1,1 因为 ST 烘进了 UV**，所以那个 `±0.026854` 只是**视线增量**，不是等效 offset
⇒ **要与原作比的是算出来的等效 ST**（`IRISST` 那一行的 `st`），不是这个 readback。

**本格的依赖线（读这一格之前先读这一行）**：
```
「那个执行时的输入到不了画面」这个断言，支撑着本格好几笔结论
而它现在**只对 rgb 成立** —— alpha 那一路有人追到输出（`:11 → :16 分支 → :18-19 → :24 → :73 → :76`，无地板）
⇒ **所以凡写着「因为那个输入到不了画面，所以……」的笔，要重读一次**
```
⇒ **而由此一条规矩**：**一个**撤回**也可能建在一个**後来被撤回的断言**上** ⇒ **所以撤回时要写下「我是因为什麼撤的」**，
那样上游翻案时找得到所有跟着它倒的那些笔（本格今天有三笔这样倒过，其中一笔是我自己的：
我曾据此把「只改 alpha ⇒ 0.7862」那个算术整笔作废，**而那个算术的前提已经恢复，那笔撤回因此收回**）。

**而我们这一侧的虹膜 albedo 分布（12 张 KK 卡，`head_cf_Ohitomi_L02.png` 的平均 luma，A>128）**：
```
101.17（c12）104.42（c08）134.81（c07）151.61 ×9（c01,c02,c03,c04,c05,c09,c10,c11）155.24（c06）
⇒ **不是连续分布：九张**完全相同****（px 数也都是 4,317 ⇒ 同一张原版虹膜贴图），另外四张各不相同
⇒ 而那个「二元」是**卡有没有换过虹膜贴图**，不是一个 shading 输入 ⇒ **当不了那个线索**
```
⇒ **而一个附带的对照值得留**：被量过的三张里，**albedo 低的两张（c08 104、c12 101）正是偏亮最多的两张**
（~60–75／~30–45），而 albedo 在尖峰上的 c01（151.6）偏亮最少（~18–30）
⇒ **与「我们缺的是一个只在暗处咬得深的暗化项」相容**；而 c08／c12 的 albedo 次序与偏亮次序**互换**
（101 < 104，却是 c08 偏亮更多）⇒ **所以 albedo 不是唯一的变数**（原作视线 c08 最大，v −0.3254）。

**而两侧比对仍然成立的（这一类不依赖那个筛）**：
```
ST（scale ＋ offset）：等效 scale 1.0561292／1.1361287 ＝ 原作 1.0561／1.1361（到四位）；
                      offset 的差由视线解释（反解 v=−0.325、h=+0.219／−0.219，两眼都吻合到三位小数）
贴图内容（`_MainTex`）：两侧相符（A≥128 47,915 对 48,035、luma 均值两侧都 107）
覆盖的位置          ：两侧都烘进同一个动态 UV（`extract.rs:3138` 用同一个 `st`）
`_overcolor2`       ：阶段差（`Linear(0.9714) = 0.9362`，到四位）
**`_shadowcolor`**  ：**单一排除** —— 它与原作那一侧相符（卡间不变那半边已随上面那个筛失效）
`_ambientshadowG`   ：**测过，而执行时的输入到不了画面**（值是打包时烘的；而原作那支 program 有那一项）
```
⇒ **而 `_expression`／`_overtex1`／`_overtex2` 若要查，要查的是**贴图内容**，不是它们的参数**
（那两张的 ST 与 `_overcolor1/2` 早先都对过：同源、而 `_overcolor2` 只差一次解码 ⇒ 省掉重走一次参数比对）。

**而那条暗带的归因已确认**（B 线补註一一六，重读 `C07StripOrig_1212` 的现成影像）：
```
          base              藏掉眼白                  藏掉虹膜
  y840  718–724／872–878   718–727／868–877（更宽）   none
  y860  **none**           719–727／870–878           none
  y875  **none**           718–726／869–877           none
  而中间那两道（758–766／841–849）三张都有 ⇒ 一个天然的阴性对照
```
⇒ **虹膜画那两条带，而原作的眼白盖住它们**；而机制：**offset 已排除**（`MainAlphaPlus` FORWARD 0／0）、
**几何也排除**（原作网格自己的 bind 空间里那两个部件就已交错，见 `3aaaf1ad2`）⇒ **机制未知。**

**⇒ 而这一节自己付过两次钱，两条都记在这里**：
- **一个「只有 X 有这个症狀」的前提就是整段推论的分母，它要在**第一轮**就有读数** ——
  我们在第 N 轮才量它，而那之前已经据它把候选集缩到三张贴图、还排除掉好几个输入。
- **一条写进文檔的「还没做」，会在它被做完之後变成**错的**，而一个错的「还没做」比不写更糟**（它让下一个人重做一次）
  ⇒ **所以凡写「某件事还没做」，要写**它由谁做**，否则就只写「要什麼才能答」**
  （这一节原本写着「藏掉眼白那个检验还没做」，而它当时已经做完了半小时）。

## 2026-12-12 决定：**眼白维持 `toon_eyew_lod0` 族，不为 luma 翻回 `main_alpha`**（协调者裁）

**读这一条之前先知道它为什麼在这里**：画面上的数字**看起来**支持翻回去，所以没有这段理由，下一个人会直接翻掉它。

```
修前 194,189,172（main_alpha）  ／  修後 **217,214,205**（toon_eyew_lod0）  ／  **原作 187,184,171**
（B 线 2d73db0d7：c07 那 527 px，位置在眼白透过前髮露出来的地方，平均 |Δ| 10.3 → 28.2）
```
**而翻回去买不到正确性，理由是两支 program 的输出 alpha**：
```
toon_eyew_lod0（ForgeEyeWhiteLodProgram.inl）  o0.w = r0.w = **_MainTex.a**，而 _Color 只读 .rgb（cb0[4].xyz）
main_alpha（ForgeAlphaProgram.inl）            o0.w = min(两个闸 max 遮罩, Texture4.a)
而 c07 眼白那张 `_MainTex` 整张 **a = 1.0**（262,144 px 实测，2026-12-12）
⇒ **两支在这张卡上的输出 alpha 都是 1.0** ⇒ **「让输出 alpha 跟着 `_Color.a`」在两支上都不存在**
```
**而原作那一侧的机制是另一个属性**（e-painpoints 逐位元组：`cb0[40].z` 偏移 648 ＝ **`_Alpha`**；而
`xukmi/MainAlphaPlus` 的 65 个属性里**没有 `_Color`**）⇒ **原作的输出 alpha ＝ 贴图 alpha × `_Alpha`**，
而 c07 的 `cf_m_sirome_00` 上 **`_Alpha` = 0.0**（我们这一侧实测）⇒ **原作在那里画 0 px，而我们画 36,635 px 的白。**

⇒ **所以 194 与 217 都在画一个原作不画的东西，而 194 只是另一条著色链刚好在 luma 上更近**
⇒ **规矩**：**一个数字更近，不等於那条路更对 —— 当两条路都在做一件原作不做的事时，近的那一个是**偶然****；
选它就是把一个偶然钉进产品，而下一个人会以为它有道理（与 `OK_EYES_OPEN_MAX=0.67` 同一张补偿值清单）。

- **开关**：`OK_EYEWHITE_STANDIN=0` 回到 `main_alpha` —— **保留给归因量测，不是一个产品选项**（`6b3e0949e`）。
- **这个决定什麼时候重新评估**：**等「输出 alpha 跟着来源 `_Alpha`，并在那个阶段写深度」那一刀落下来之後重量**。
- **而那一刀还缺两个数**：`_AlphaOptionZWrite` 与 `_AlphaOptionCutoff` 在 c07 的材质与 manifest XML 两处都**不存在**
  （manifest 只宣告 `("_Cutoff", 0.1)`）⇒ 在力的值是 shader 资产自己的属性预设，**我们这一侧没有读那一层**。
  而这三个都是**c07 这张卡的决定**（`_AlphaOptionZWrite` 这个名字说明作者预期材质改它）⇒ **修法要跟着来源值走，不能写死。**

## (R2) 的影响面：那 22 支 `Az/...` 里只有 4 支真的被要求，131 笔／24 张卡；而这 131 笔**一个都没有到达任何部件**，因为它们指的是一个这些卡上不存在的材质名

要的是那一刀（把 `<game>` 那一维套到 `in_tree` 的 `usable` 回圈上）移动主线多少。
键是**「ME 有没有要求那 22 个名字」**，不是 guid —— 那三个 `Az.Shader.*` 是 shader-only 包、
`abdata/list/` 0 列 ⇒ 卡片的 resolve 按构造不会点名它们。

### 第一栏：ME 有没有要求（卡片自己的宣告）

**儀器是树里既有的 `--compat-audit`**（`compat_audit.rs:460 collect_me_shaders`，走
`blocks_from_card` 读卡片自己的 `MaterialShaderList` 的 `ShaderName`）—— 不必补，也不必写 regex：
它逐个名字给 `total_files`／`active_files`／`total_entries`。它那个 `continue`
（`:473` 的 `filter(|s| !s.is_empty())`）在这个语料上丢不掉东西：**它整个语料的
`total_entries` ＝ 4832，和先前三态诊断的 `str=4832` 逐字相同**（`nil=198` 正是它跳过的那些）
⇒ 两把尺的分母是同一个语料，免费的对帐。

101 张 OK 卡、52 个相异 ME shader 名字、4832 笔。其中 `Az/` 开头的有 **5 个**名字，
而**只有 4 个在那 22 支里**：

| 名字 | 几张卡 | 几笔 |
|---|---:|---:|
| `Az/StandardCutoff` | 20 | 83 |
| `Az/StandardAlphaAlt` | 11 | 34 |
| `Az/StandardAlpha` | 5 | 13 |
| `Az/StandardEye` | 1 | 1 |
| **合计（22 支里的）** | **24 张（并集）** | **131** |

（整目录一趟与逐卡 101 趟两种跑法都给 131 ⇒ 对帐过；逐卡那趟 `failed_cards=0`。
24 张是 C037…C065 的一段连续编号。）

**而第五个名字 `Az/StandardDebug`（6 张卡、23 笔）不在那 22 支里** —— 它在这棵树上
**一个 manifest 区段都没有注册**（`me_classified.tsv` 查不到它，而同一份表里
`xukmi/Debug/WireframeTess` 查得到 ⇒ 那个「查不到」是量到的）⇒ 它今天就落到 `tree` 的
无可用注册、本来就不换 ⇒ **(R2) 那一刀碰不到它**，自己一列。
Az 这一族在这 101 张上的总请求是 `131 + 23 = 154`，其中 23 笔今天已经是不换。

### 第二栏：其中几笔部件真的在 —— **0**

做法：101 张 OK 卡全部开一遍（`ok_cards.lua verify --jobs 8 --stderr-grep "me shader switch"
--stderr-lines 100000`，`101 cards, 0 failed`），而 `apply_me_shader` 那一行
（`accessories.rs:842`）**只在 override 查找命中时才印** ⇒ 它印出来就代表那个部件在。
（那一行走 `profile::line`，而 `profile::line` **没有闸**、一律印 stderr ⇒ 这一栏不会是
「儀器没被打开」的 0。）

- `me shader switch` **56 950 行**，43 个相异 `want=`，**`want=Az/` 0 行**。
- 控制（同一份输出里已知非零的量）：`want=xukmi/*` **10 465** 行、`want=KKUTS` **8 865** 行
  ⇒ 那个 0 是量到的。
- 覆盖：那 24 张宣告卡**每一张都有自己的区段**（0 张缺），每张 850～1 340 行
  ⇒ 不是「那几张没被开到」。（84/101 张有区段 —— 另外 17 张一行都没印，
  因为它们一个 ME shader 条目都没有；那 17 张不含任何宣告卡。）
- 解析：`want=` 的值**含空白**（`Shader Forge/main_alpha`）⇒ 第一版 `want=(\S*)` 把
  22 640 行判成不匹配，改成「`want=` 取到 ` registered=` 为止」之后 `UNPARSED=1`
  （那 1 行是 verify 自己的彙总行）⇒ 照「量测的解析失败绝对不能产生一个通过的值」，
  第一版那一趟作废。

**为什么 0** —— 用树里既有的 `OK_ME_SHADER_RAW=1`（`card.rs:1053`，印在 `continue` **之前**）
把那 24 张的 ME 条目整个 dump 出来（`37 516` 行，`UNPARSED=1`）：

- 那些 Az 条目**全部 `ot=2`（配件）**，散在 `coord=0..6`、`slot=1..7`；
- **材质名只有一个**：`str=Bonelyfans`，**2205 行全部是它**（相异成因 **1 个**，
  不是 131 个）—— 照「一组同方向的差异很可能是一个类别，不是 N 件」。
- 而 C037 整趟开卡里**一个材质都不叫 `Bonelyfans`**（0 行），
  同一趟 `role=accessory` 的 switch 行读到 **8 个**别的材质名
  （`acc`／`acs_m_watch01`／`earring`／`hair`／`hairpin`／`hairpin_gem`／
  `mf_m_primmaterial`／`rin murasame outfit material accessory`）⇒ 那个 0 是量到的；
- 而那几个 `(coord, slot)` **在卡片里真的有配件**（`OK_DIAG=1` 的 `acc slot`：
  coord 0 slot 1 是 `type=121 id=47593364`…）。

⇒ **那 131 笔指的是一个这些卡上不存在的材质名**。两个成因在这一趟上**分不开**：
**(a)** 那个配件在转卡时被摘掉（而 `verify` 的「outfits lack items」没点名 C037）、
**(b)** ME 条目是旧的 —— Material Editor 按 `(coord, slot)` 留着条目，作者後来换了那个配件
⇒ 一个指向不存在材质的残留条目。**两者都意味着原作也不会套上它**，所以对
「我们和原作一致吗」这一问同一个答案；要分开它们要去读那个 slot 的 id 在卡片的 pack 里有没有资料。

### ⇒ 结论：(R2) 那一刀对主线移动 0（在这 101 张上量到），而 12 张 KK 卡那一问在 B 线那一侧

- **范围**：OK 卡开卡**重放卡内录好的答案**（`accessories.rs:544` 的 `card-answer`／`okLt me-shader`），
  **不问这棵树** ⇒ (R2) 按构造不改今天这 101 张的开卡，它改的是**录制那一侧**（带游戏转卡）。
  所以第一栏的 131 说的是「当年转这几张卡时那个答案由这棵树给」，而第二栏的 0 说的是
  **那些指令今天一笔都到不了任何部件** ⇒ 两条路上它都移动 0。
- **12 张 KK 卡**：那张卡与那座安装都不在这棵树上 ⇒ **要 B 线那一侧量**（同样两栏：
  `--compat-audit` 数宣告，`me shader switch` 的 `want=Az/` 数到达部件的）。
- ⇒ 那一刀是**一条带范围的潜伏**，而**它会自己长大，两个方向各带一个量**：
  **(i) 换一套服装** —— B 线在 12 张 KK 卡上量到 outfit 0 请求 19 笔，而全服装是 **183 笔**
  （约十倍）⇒ 今天这个「只开 outfit 0」的取样本身就压低了分母；
  **(ii) 多一支绑 `Az/...` 名字的 mod** ⇒ 这棵树的 22 支会变多，而它们一律落到 `tree`。
  第三个方向是最直接的：任何一张新卡只要把 `Az/...` 指给一个**真的存在**的材质，它就立刻生效。
  （而 B 线那 19 笔里**部件真的在的只有 2 笔**（c05／c11 的 `cf_m_eyeline_00_up`），
  那两格的「我们换不换」要在整合之后重量 —— F 的 `derive` 在 KK 根上回 `(true, None)`
  ⇒ 任何名字都答「已注册」。）而那时它会往哪一边动是量到的前提：
  **UE 这侧没有任何 `Az` 配方** —— `Plugins`／`Source` 底下 `Az/Standard`／`Az/Unlit`／
  `Az/Emission`／`Az/ShadowCaster` **0 个命中**，而**同一个 glob 下
  `KKUTSBindings`／`MID_M_KKUTS` 有 3 个命中** ⇒ 那个 0 是量到的
  ⇒ 今天那条路会把材质名换成一个没有任何配方认得的名字（UE 用通用材质画它）
  ⇒ 翻成「不换」**可能是变好**，而那是一个画面主张 ⇒ **未判**。

### 索引那一层是不是同一个判断 —— 同一个谓词，两个落点，互不覆盖

搬 `in_tree`（或 `me_manifest_sections`）只关掉「**按区段标籤挑 archive 来答『这支 shader
注册了没有』**」那一层。第四类（跨代替换）住在 `guid_archive` 的排名回圈里，答的是**另一个问题**
（「这个 GUID 由哪一个 archive 提供」）⇒ 它要自己那一个条件（B1／B2）。
两处用的**判准**是同一个（`manifest_games_allow` 对 archive 的 `<game>`），
**而关掉其中一个不关掉另一个** ⇒ 先前那句「补那一维会同时关掉两列」要改写成
「**同一个判准，两处各落一次**」。

## 更正一个归属：那个坏掉的 regex 住在**第二栏**的采集脚本里，第一栏一个 regex 都没经过

协调者读成「131／24／4 是用坏的 regex 解出来的 ⇒ 要重报」。**不是**：

- **第一栏走的是 `--compat-audit` 的 JSON**（Rust 那一侧算的 `total_entries`／`active_files`），
  PowerShell 只做 `ConvertFrom-Json` 与字典查找 ⇒ **那三个数没有经过任何 regex**。
  重新从 JSON 直接取一次（不经我先前任何脚本）：`StandardAlpha 5 张／13 笔`、
  `StandardAlphaAlt 11／34`、`StandardCutoff 20／83`、`StandardEye 1／1`
  ⇒ **4 个名字、131 笔**，全语料 `4832`、`cards=101`；逐卡那份 TSV 不用 regex 重算一次
  ⇒ `rows=101 unparsable=0`、**24 张卡、131 笔** ⇒ 两条路一致。
- **那个 `(\S*)` 只在第二栏**（解 `me shader switch` 那 56 950 行）⇒ 已经作废重解，
  而第二栏报出来的 0 是改正后那一趟的。

**而那剩下的 1 笔 nomatch 逐行核了，照它的原文**：

```
verify: 56950 of 1265875 captured line(s) matched "me shader switch", in 84 card-phase section(s)
```

⇒ 它是 **`verify` 自己的彙总行**：我的子串筛子命中它，是因为**那一行把 filter 的文字
`"me shader switch"` 引在里面**；它没有 `want=`／`registered=` ⇒ 不是一笔读数，正确地被排除。

**而「nomatch 变小了」不是判准**（照「一个落在量化以下的擾动不是弱臂，是没有臂」的同一个分寸）：
改正后那一趟另外量了一个**构造性的**检查 —— 56 950 行 `ok-extract:` 的 switch 行里，
**`不是恰好一个 ` want=`` 的 0 行、`不是恰好一个 ` registered=`` 的 0 行、顺序颠倒的 0 行**
⇒ 「取 ` want=` 到 ` registered=` 之间」这个切法**在这份输出上没有歧义**，不只是「比较少出错」。

## 登记：`babfb12a8` 整合到 F 之后，c06 的身体预期仍然不换，而拒绝点搬到 `kkuts` 出口

协调者问的是「`babfb12a8` 之后那一层还有别的分支吗 —— `:544` 的卡片答案、`:546` 的 okstrict
在带游戏那条路上适不适用」。**纯读，两个都不适用**，依据是它们各自的前提：

- **`:544` `tree_answers::lookup("me-shader", …)`** 要 `table()`，而 `table()`（`tree_answers.rs:89-92`）
  第一行 `if recording() { return None }`、第二行 `crate::oklib::pack_scope()?`
  ⇒ **只有 OK 卡的 pack scope 打开时才有答案**；c06 是 KK 原作卡带游戏开 ⇒ 没有 pack scope
  ⇒ 回 `None`、不短路。
- **`:546` `okstrict::active().is_some()`** 只在 OK 卡的严格开卡下成立 ⇒ 同一条路上也不适用。
- ⇒ 决定落在 **`:547-548`** ⇒ `me_shader_game_loads` ⇒ 同一个名字两份注册挂在同一个 bundle 路径
  ⇒ `Some(false)` ⇒ `(false, None)` ⇒ **不换**。
- **旁证（已量，不是读碼）**：12 张 KK 卡带游戏那条路上先前量到 `reg=true` 29 列
  ⇒ 那一趟确实走到了 `:547-548`（`:544`／`:546` 若适用就不会有那些读数）。

⇒ **整合之后的预期**：c06 的身体仍是 ForgeSkin，而**拒绝点从那份八个名字的手写允许清单
搬到 `kkuts` 出口**；真的切过去了 ⇒ 还有一层没读。

**而那一层还有一个分支，它是一个量测的坑**：`:547` 的 `OK_ME_SHADER_LOADS=0`
⇒ 直接回 `drawn`（＝换）⇒ 任何带着这个环境变数取的读数会得到相反的答案。
量这一格的时候要确认它没设。

### 顺带：`OK_DIAG=1` 让一张 OK 卡的严格开卡失败

直接跑 `ok-extract X:/NoGame --oklib strict-check <lib> C037.png` 带 `OK_DIAG=1`
⇒ `EXIT=1`、`okLt cat: every entry` 一个未答的问题；而同一张卡在 `verify`（只带
`OK_PROFILE=1`）那一趟是 `ok`。⇒ **那个诊断在严格模式下问了一个既有资产答不出的问题**，
正是「一个新查询在既有资产上必须是可选的」那一条，而犯在一个只该印东西的闸上。
影响面：只在 `OK_DIAG=1` ＋ 严格开卡时；那一趟的 `acc slot` 与 switch 行照样印了，
所以上面那几笔读数不受它影响。未修，自己一列。

## 跨代同名的那一组 package guid：完整的表（没有省略号），而「代」只有 `<game>` 读得出来

派工要的是「哪些 guid 是歧义的」，**说不出「12 张里有没有人踩到」** —— 那一半要 B 线在 F 树上
grep 它自己那 12 张的 resolve。这一趟的结束条件就是这张表。

**分母（相加对上，不是从各组加起来推的）**：那 55 个 archive 的 package guid 去重 **51**，
其中 **26 个索引里一列都没有**（`guids_only55.txt`）、**25 个也被某个在索引里的 archive 宣告**
（51 − 26 = 25，工具自己断言这三个数相加）。那 25 个逐个分桶：

| 桶 | 数目 | 成员 |
|---|---|---|
| **跨代同名（`<game>` 判得出来）** | **5** | 下面那张表的 5 行 |
| 几个 archive 同一代 | 1 | `WW_Familiars`（`both` ＋ `universal`） |
| **`<game>` 判不出来** | **19** | `SAC.ucspack`（`both`，一个正当的双代 archive）、`HarvexARC.MatCapShader`（两份都不宣告）、`Cetol` 那一族 11 个、`*.mod` 那一族 5 个、`Arknights_Surtr_123` |
| 只有一个 archive | 0 | — |

`5 + 1 + 19 + 0 = 25` ✓。扫描范围：`D:\KoikatuSunshinezz\mods` **7351 个 zipmod**、
**7350 份 manifest 读到**、**zip 开启失败 0**、5 秒；索引那一侧是 `mods_index.db` 的
**7296 个 archive 相对路径**（`in_index` ＝ 那个相对路径在不在这份清单里）。

**而那 19 个「判不出来」不可以读成「19 个没事」**：它们**每一个也是两个 archive 宣告同一个
package guid、而且只有其中一个在索引里**，形状和那 5 个一模一样 —— 只是
`<game>` 在它们身上是空的（这把尺的分母是 875/7351 ＝ 11.9%，2026-12-08 量的）。

### 那 5 行（package guid ／ 它宣告的部件 guid ／ 两代各自的 bundle 路径 ／ 索引里在的是哪一代）

**五行的索引那一侧全部是 KKS** —— 5/5 `in_index` 落在 KKS-only 那一份，KK-only 那一份一个都不在。

1. **`balls.color_match`** ｜ 部件 guid：**0 个**（manifest 不宣告部件）
   - `[KK-only]` **不在索引** `Sideloader Modpack - KK_UncensorSelector/[DeathWeasel] Color Matching Balls v1.0.zipmod`，1 个 bundle `abdata/chara/balls_color_match.unity3d`，222,022 B
   - `[KKS-only]` **在索引** `Sideloader Modpack - KKS_UncensorSelector/[DeathWeasel] Color matching balls v1.0.zipmod`，同一个 bundle 路径**逐字相同**，539,849 B
2. **`KK_UncensorSelector.Base`** ｜ 部件 guid：**0 个**
   - `[KK-only]` **不在索引** `Sideloader Modpack - KK_UncensorSelector/KK_UncensorSelector Base.zipmod`，`abdata/chara/oo_base.unity3d`，921,531 B
   - `[KKS-only]` **在索引** `Sideloader Modpack - KKS_UncensorSelector/KKS_UncensorSelector_Base.zipmod`，**同一个路径**，1,174,602 B
   - ⚠ 这一个覆写的是**原版的** `oo_base.unity3d`（不是一个自己的名字）⇒ 它的歧义会碰到每一张卡的 base
3. **`ucs.evaan_musclebody`** ｜ 部件 guid：**4 个，两代逐字相同** —— `Evaan_Fmusclebody`、`Evaan_Fmusclebody2`、`Evaan_Mmusclebody`、`Evaan_SFFmusclebody`
   - `[KK-only]` **不在索引** `Sideloader Modpack - KK_UncensorSelector/[KK][Female]EV_MuscleBody.zipmod`，**4** 个 bundle：`oo_base_musclef`／`oo_base_musclef2`／`oo_base_muscleM`／`oo_base_muscleSFF`（都在 `abdata/chara/`），18,849,332 B
   - `[KKS-only]` **在索引** `Sideloader Modpack - KKS_UncensorSelector/[KKS][Female]EV_MuscleBody.zipmod`，**6** 个 bundle：上面那 4 个**逐字相同** ＋ `CHAD_Clothes.unity3d`、`mt_mask_chad.unity3d`，25,505,631 B
   - ⇒ **歧义的是那 4 个同名 bundle**，KKS 那两个多出来的不歧义
4. **`uncensor.SoS`** ｜ 部件 guid：**1 个 `SoS`（两代相同）**
   - `[KK-only]` **不在索引** `Sideloader Modpack - KK_UncensorSelector/[DeathWeasel] SoS Uncensor v1.3.zipmod`，`abdata/chara/deathweasel/sos_dick.unity3d`，1,138,848 B
   - `[KKS-only]` **在索引** `Sideloader Modpack - KKS_UncensorSelector/[DeathWeasel] SoS Uncensor v1.3.zipmod`，**同一个路径、同一个档名**，976,993 B
5. **`xukmi.Shaders.VanillaPlus`** ｜ 部件 guid：**0 个** ｜ **3 个 archive**，三份的 bundle 路径都是 `abdata/chara/xukmi/shaders/vanillaplus.unity3d`
   - `[KK-only]` **不在索引** `Sideloader Modpack - KK_MaterialEditor/[xukmi][KK] Vanilla Plus v1.7.2.zipmod`，687,135 B
   - `[KKS-only]` **在索引** `Sideloader Modpack - Exclusive KKS/xukmi/[xukmi][KKS] Vanilla Plus v1.7.2.zipmod`，744,637 B
   - `[KKS-only]` **不在索引** `Sideloader Modpack - KK_MaterialEditor/[xukmi][KKS] Vanilla Plus v1.7.2.zipmod`，618,374 B

### 而「按资料夹判代」在第 5 行上会判错 —— 那正是「一个像代的前缀不是代的标记」

4/5 行的资料夹名和 `<game>` 一致（`Sideloader Modpack - KK_UncensorSelector`
对 `…KKS_UncensorSelector`）；**而第 5 行有一份住在 `Sideloader Modpack - KK_MaterialEditor`
底下、而它自己的 manifest 宣告 KKS** ⇒ 按资料夹会把它判成 KK。
而这 12 个资料夹**全部住在这一座 KKS 安装的 `mods/` 底下**（`KKSImportedMods/…`、
`Sideloader Modpack…` 各几个）⇒ **「哪棵树」在这里分不开任何一对**，分得开的只有 `<game>`。

**控制**：帐上 18115-18118 行**独立**点名过三对（EV_MuscleBody／UncensorSelector Base／SoS），
这一趟三对都落在 cross-generation 那一桶 ⇒ 两笔读数对上；而 18121-18125 行写的
`SAC.ucspack`＝`both`、`HarvexARC.MatCapShader`＝两份都不宣告，也逐字落在「判不出来」那一桶
⇒ 那五个桶没有折成一个。
工具与原始输出：`crossgen.ps1`／`crossgen.tsv`／`crossgen.out.txt`（scratchpad，不进版控）。

## 第 2 行（`KK_UncensorSelector.Base` 覆写原版 `oo_base.unity3d`）的三个读数

派工说这一行「不需要 B 线那半的 grep」，因为它覆写的是**原版那个名字**。读下去那一句成立，
**而「两侧拿到不同的位元」的理由和派工写的不一样** —— 下面第 1 个读数把它换掉了。
这一节只有读数，没有影响面、没有落刀。

### ① 我方开卡**根本不套用**那个 override —— 对 `oo_base.unity3d` 一个呼叫点都没有

全树 `override_bundle`／`_with_source`／`_source` 的呼叫点逐个列出（`Tools/ok-extract/src`，
非测试）：`accessories.rs:123`（`entry.main_ab`）、`catalog_textures.rs:593`、
`clothes_texture.rs:35/57/98/1316/1364/1368`、`extract.rs:3074`（字面
`"chara/bo_head_00.unity3d"`）、`extract.rs:3125`（`"studio/base/00.unity3d"`）、
`face_create_source.rs:124`、`face_texture.rs:69/107/171`、`h_playback.rs:223/271`
⇒ **没有一个传 `chara/oo_base.unity3d`**。

而读 `oo_base` 的那几处一律是**磁碟路径**，不经那一层：
- `extract.rs:3062` `let body_bundle = game_root.join("abdata/chara/oo_base.unity3d");`
  （`base_bundles_stage`，身体网格与骨架）
- `shape.rs:1493` → `load_keys_named` 的 `game_root.join("abdata").join(bundle)`（`cf_anmShapeBody`）
- `unity.rs:566`（`FullBodyBipedIK` 设定）、`anim.rs:391`、`anim.rs:3159`、`lib.rs:690`（预取）、
  `h_playback.rs:327/798/820`、`mmdd.rs:1548/1604/1616`
- 连**原版身体描述子**都是磁碟那一份：`mods.rs:1732/1738`
  `file: "chara/oo_base.unity3d"` ＋ `zipmod: game_root.join("abdata/chara/oo_base.unity3d")`

`gamefs.rs` 里 `override` 只出现在注解（`:308/:1772/:1842/:1927`），**没有一层在 `read`／
`read_source` 底下偷偷套 override** ⇒ 那几个磁碟读就是磁碟读。

**活性（这是一个缺席的主张，所以它需要）**：同一个档 `extract.rs:3074` 对
`chara/bo_head_00.unity3d` **有**一个 override 呼叫点（在 `OK_FACE_FIXES` 底下，预设关）
⇒ 那个 grep 抓得到这种呼叫，而它在 `oo_base` 上 0 笔。

⇒ **`<game>` 那一维在这里无从谈起，因为那条路不存在。** 而若哪天有人把它接上去：
`build_override_index`（`mods.rs:996-1008`）是 `m.entry(n).or_insert_with(..)`、**没有任何
`<game>` 过滤**，而走访（`collect_zipmods_walk_stat`，`:1162-1204`）**不排序**（注解 `:995` 写
「sorted walk」而程式没有；`:701/:1704/:2012` 是刻意排的）⇒ 赢家由 `read_dir` 顺序决定；
而今天磁碟上 `D:\KoikatuSunshinezz\mods\.ok_override_index.tsv` 那一列的赢家是
`Sideloader Modpack - KKS_UncensorSelector\KKS_UncensorSelector_Base.zipmod`。
`manifest_games_allow`（`mods.rs:47-54`）存在，而它的消费者只有 StripAll `:62`、migrate `:197`
与 `extract.rs:3460-3463` ⇒ **override 那条路上一个都没有**。

**分母**：这座安装 7351 个 zipmod 里**恰好 2 个**带 `abdata/chara/oo_base.unity3d`，
而**两个宣告同一个 package guid `KK_UncensorSelector.Base`**：
`[KK-only]` entry 918,158 B／zip 921,531 B，`[KKS-only]` entry 1,171,219 B／zip 1,174,602 B；
zip 开启失败 0；活性控制：带 `abdata/chara/bo_head_00.unity3d` 的 archive 1 个（非零）。

### ② 两份在**我们消费的那几样**上差什么：贴图清单量到了，物件名与网格顶点数**未读**

两份都从 zip 取出来（sha256 `4B55B7C9…`（KK）对 `312564E4…`（KKS）⇒ **不是逐位元相同**），
各跑一次 `ok-extract X:/NoGame --bundle-textures <档>`（EXIT=0）：

| 贴图 | KK 那一份 | KKS 那一份 |
|---|---|---|
| `gomu_t` | 131072 px | 131072 px |
| `gomu_n` | 131072 | 131072 |
| `cf_dummy_mc` | 4096 | 4096 |
| `cf_tang_md` | 65536 | 65536 |
| `cf_tang_n` | 65536 | 65536 |
| `Ramp_Bell` | 1024 | — |
| `matcap_gomu` | — | 262144 |
| `blue128` | — | 4096 |

⇒ 共有 5 张（px 逐个相同）、KK 独有 1 张、KKS 独有 2 张。
而**我方程式一个都不按名字读这 8 张**：八个名字在 `Tools/ok-extract/src`（含 `unity/`）与
`Private/*.cpp` 里各 **0 笔**；活性控制是我们确实按名字读的那几个
（`p_cf_body_00` 10 笔、`cf_anmShapeBody` 8、`FullBodyBipedIK` 14、`p_cf_head_bone` 38）
⇒ 那个 0 是量到的。**有界的尾巴**：一张贴图仍可能由 bundle 内的材质／prefab **按参照**到我们
手上（不经名字）—— 而那正好是下面那个未读的一半。

**未读的那一半要照实写**：`--bundle-textures` 是这棵树 CLI 上**唯一**读得到 bundle 内容的入口
（`lib.rs:1429 bundle_texture_report` 是唯一导出的那一支）⇒ **物件名与身体网格顶点数今天拿不到**，
而「贴图清单」这把尺按构造看不见 Mesh／GameObject／TextAsset ⇒ 不可以从它推「这个 override
没有身体网格」（那是「一个把副档名列白的 grep，找不到时长得跟不存在一模一样」）。
要拿到它需要一条 `#[ignore]` 诊断（`parse_bundle_cached` ＋ 列出物件名与 class id ＋
`mesh_decode` 的顶点数，约 15 行，纯新增）—— 派工说**不要落任何刀**，所以这里只写它的成本。

### ③ 方向：触发条件**未判**，不是「不是它」

派工的触发是「**若差的是身体网格或它的法线**」，而那正是 ② 未读的那一半 ⇒ 这一格
**按构造今天做不了**。两件先算得出来的：

- 那 8 张贴图**按我们这条路进不了身体的受光**（0 笔按名字读 ＋ 名字本身是舌头／胶／dummy 遮罩
  ⇒ 不是身体 forward 那一段取样的槽）⇒ 它们解释不了 D1 那个**整片** −33/255（≈ −13%）的偏移。
- 而「网格或法线」那一支仍然开着，所以那一句要写成**未判**；落在 D1 还是自成一列，等 ② 的
  物件清单读出来再说。

### 而派工那一句要改一个字：差的不是「KK 的位元对 KKS 的位元」

Sideloader 的覆写是**逐物件、第一个含那个名字的 bundle 赢**（KK decomp
`plugins/KK_BepisPlugins/Sideloader/Sideloader/BundleManager.cs:58-91`：`Bundles` 以**原版
bundle 路径**为键、值是一个 **List** 的 loader，`val.Contains(name)` ⇒ `val.LoadAsset(name, type)`
就回传；回圈继续只为了在 debug logging 开着时印「被多个 zipmod 覆写」的警告），
而 `Bundles` **只装 zipmod 的 bundle、不装原版那一份**（`Sideloader.cs:702`
`AddBundleLoader(bundleInfo.LoadBundle, bundleInfo.BundleTrimmedPath)` —— 键是**原版**路径）
⇒ override 没有的名字仍然落回原版：挂钩在**载入某个 asset** 那一刻
（`Sideloader.cs:837`，`else if (BundleManager.TryGetObjectFromName(...))` ⇒ 真才
`context.Complete(...)`），**回 false 时它什么都不做** ⇒ 原本那次载入照旧跑完。

⇒ 两侧的差是「**原版** 对 **原版 ＋ override 里有的那几个物件**」，
**不是**「KK 那一份的位元对 KKS 那一份的位元」。
索引里那一份是 KKS 的（上面那张跨代表的第 2 行）**只有在哪天我们开始套这个 override 时**才会
变成一个「代」的问题 —— 而那一刀在 `oklib`／索引那一层，不在这里。

**控制与范围**：这一节的读数全部在 E 树（`master`，`db5c2f942` 当时）、遊戲根
`D:\KoikatuSunshinezz`、KK decomp `F:\Koikatsu\Koikatsu1\Koikatu\kk_decomp`；
纯读，没有建置、没有开卡、没有重建索引。
工具与原始输出：`oobase.ps1`／`oobase.out.txt`、两份取出来的 bundle（scratchpad，不进版控）。

## 补那张表的一欄：每一行的 bundle 路径是不是「覆写原版路径」—— 按**原版那一侧**查，不按名字

派工照路径与後缀推得「只有第 2 行是原版」，并自己标明那是推。量下去**那个推成立**，
而第 3 行正是它最该被量的那一个：那四个 bundle 叫 `oo_base_musclef` 等等，
**和原版的 `oo_base` 共用前缀而它们不是原版** —— 照名字判两边都讲得通。

**这把尺**：两座安装自己的 `abdata` 树底下的 `.unity3d` 递归清单（存在性，不是名字）——
KK `F:\Koikatsu\Koikatsu1\Koikatu\abdata` **1954** 个、
KKS `D:\KoikatuSunshinezz\abdata` **1106** 个（两份不同的清单，不是同一个）。
**两代各查一次**，因为「原版」是逐代的：一个路径可以在 KK 是原版而 KKS 没有。
**控制（两个方向都张得开）**：已知原版 `chara/bo_head_00.unity3d`、`chara/mm_base.unity3d`、
`studio/base/00.unity3d` 两代都 `True`；一个捏造的 `chara/zzz_not_real.unity3d` 两代都 `False`。

**为什么不用 `base_v1/sources.okidx` 当这把尺**：它的 label 形如
`zip-entry <archive>|<bundle>`（`missing.txt` 里逐字如此）⇒ **mod 的 bundle 路径就嵌在 label 里**
⇒ 一个路径命中**分不开**「原版纪录」与「zip-entry 纪录」⇒ 那把尺按构造打不开。
（照「一个 needle 可以同时是两种东西的名字 —— 分开它的不是调 needle」。）

| 行 | bundle 路径 | KK 原版 | KKS 原版 | 这一欄 | B 线 0/12 关得掉吗 |
|---|---|---|---|---|---|
| 1 `balls.color_match` | `chara/balls_color_match.unity3d` | False | False | **自己的名字** | **关得掉** |
| 2 `KK_UncensorSelector.Base` | `chara/oo_base.unity3d` | **True** | **True** | **覆写原版路径** | **关不掉**（对每张卡生效） |
| 3 `ucs.evaan_musclebody` | `chara/oo_base_musclef.unity3d`／`…f2`／`…M`／`…SFF`（4 个，两代逐字相同） | False ×4 | False ×4 | **自己的名字** | **关得掉** |
| 3（KKS 多出来的两个） | `chara/CHAD_Clothes.unity3d`／`chara/mt_mask_chad.unity3d` | False | False | 自己的名字 | （本来就不歧义） |
| 4 `uncensor.SoS` | `chara/deathweasel/sos_dick.unity3d` | False | False | **自己的名字** | **关得掉** |
| 5 `xukmi.Shaders.VanillaPlus` | `chara/xukmi/shaders/vanillaplus.unity3d` | False | False | **自己的名字** | **关不掉** —— 理由不是路径（见下） |

⇒ **0/12 关掉的是 3 行（1、3、4），量到的**；帐上那句「按命名推得关掉 3 行」里的**成员与数目
都对**，而依据从推换成了量 —— 而**第 5 行关不掉的理由和第 2 行不同**：

- **第 2 行**：路径是原版 ⇒ 任何卡都会读那个名字，「卡片点名」那把尺对它什么都没说。
- **第 5 行**：路径是它自己的名字，**而那把尺对它按构造仍然是瞎的** —— shader 包由 ME 的
  **shader 名字**要求、不经 guid resolve（B 线自己点出的）⇒
  **「路径不是原版」关掉的是「覆写原版路径」这个理由，不等于关掉那一行。**

⇒ 所以这一欄的正确读法要分两件：**「是不是原版路径」决定「它会不会在没有人点名时被读到」的
其中一条路，而不是全部**。一个有自己名字的 bundle 照样可以被每一张卡读到，只要**别的东西**
参照它（第 5 行就是：一个共用的 shader 包）—— 两件不要折成一句。

**顺带一个从库自己来的读数（同一份 `missing.txt`，全 6 行）**：第 5 行那两份住在
`Sideloader Modpack - KK_MaterialEditor` 底下的副本（KK 与 KKS）**逐字出现在 missing 里**，各 1 次：
`GAMEFS zip-entry mods/sideloader modpack - kk_materialeditor/[xukmi][kk] vanilla plus v1.7.2.zipmod|abdata/chara/xukmi/shaders/vanillaplus.unity3d`
（KKS 那一份同形）⇒ **这座库录过对它们的读、而库里没有那个位元**；
而在索引里的那一份（`Exclusive KKS/xukmi/…`）**不在** missing ⇒ 和先前那张表的 `in_index` 对上
（两笔独立的读数指向同一个结论）。

**范围**：E 树 `master`（`274e4f393` 当时）；两座安装的 `abdata` 为唯读递归列举；
库是 `Content/IndependentResources/base_v1`（`oklib.json` ＝ `{"format":"oklib","game":"kks","version":2}`）。
纯读，没有建置、没有开卡、没有重建索引。

## (1) 已经答了（`274e4f393`），而照它自己的二分那一列降级成潜伏 —— **而参考那一侧把那一列换了身分**

派工说「(1) 还没回报」—— 它在 `274e4f393` 的读数 ①：**我方开卡对 `oo_base.unity3d` 的 override
一个呼叫点都没有**（13 个 `override_bundle*` 呼叫点逐个列出，没有一个传它；读 `oo_base` 的十几处
一律是磁碟路径；活性是**同一个档** `extract.rs:3074` 对 `bo_head_00` 有一个），
而 `<game>` 那一维无从谈起**因为那条路不存在** ⇒ 落在它二分的第二支
（「我方根本不走那个 override」）⇒ **那一列降级成潜伏、诊断不必按原目标做**。

### 潜伏那一列的分母（这座 KKS 安装）

`D:\KoikatuSunshinezz\mods\.ok_override_index.tsv` **22 702 列**，
而其中**覆写原版路径的只有 25 列**（对 1106 个原版 `.unity3d` 取交集；其余 22 677 列是 mod
自己的名字）。那 25 列里**两个是 base bundle**，而它们正是我方从磁碟读的那两个：
`chara/oo_base.unity3d`（`extract.rs:3062`，永远磁碟）与 `chara/bo_head_00.unity3d`
（`extract.rs:3074` 有 override 呼叫点，**而它在 `OK_FACE_FIXES` 底下、预设关**）。
剩下 23 列是 `mt_*`／`co_*`／`thumb/*` 那一族，而它们的消费者（`catalog_textures.rs:593`、
`clothes_texture.rs:35/57/98`、`face_texture.rs:69/107/171`）**确实**会问 override
—— **这一句是读碼，不是量到的**（逐路径哪一个消费者读它没有逐个验）。

### 而真正碰主线的那一读：**参考那一座 KK 安装上，同样三个人物 bundle 被覆写，而我方三个都不套**

`F:\Koikatsu\Koikatsu1\Koikatu\mods\.ok_override_index.tsv` **978 列**，
覆写原版路径的 **16 列**（对 1954 个 KK 原版 `.unity3d`）—— **而 16 里有 13 是地图与 h 场景**
（`[katarsys][KK]kPlug Maps v3`：`h/common/8x_00`、`map/list/mapinfo`、`map/scene/*`、
`map/thumbnail`）⇒ **碰到人物的只有 3 个**，而三个 archive 的 manifest 都宣告 `<game>=Koikatsu`
（⇒ Sideloader 在那座安装上会载入它们）：

| 原版路径 | 覆写它的 archive | manifest guid ／ 版本 | 那一笔 entry |
|---|---|---|---|
| `abdata/chara/oo_base.unity3d` | `KK_-ExclusivesAndUncensors\KK Uncensors\[KK_UncensorSelector][Base] Nude.zipmod` | `KK_UncensorSelector.Base` ／ 1.1 | 918 158 B |
| `abdata/chara/mm_base.unity3d` | `KK_-ExclusivesAndUncensors\KK Exclusives\[stinger722][KK]unc outline v1.1.zipmod` | `[stinger722]unc_outline` ／ 1.0 | 1 598 405 B |
| `abdata/chara/bo_head_00.unity3d` | `KK_-ExclusivesAndUncensors\KK Exclusives\[stinger722][KK]Face Fixes v2.0.zipmod` | `Face Fixes` ／ 2.0 | 3 358 025 B |

而我方那三条路：`oo_base` 磁碟（`extract.rs:3062`）、**`mm_base` 磁碟**
（`extract.rs:3065` 的 `gamefs::read_source`，而 `:3063-3064` 的注解写明那一份带的是
**身体的 draw material**：`ChaControl.InitBaseCustomTextureBody`）、
`bo_head_00` 只在 `OK_FACE_FIXES` 底下（预设关，而它带的是**脸的网格／骨架／shape 动画**）
⇒ **三个具名的未匹配输入，而它们在 bundle 层** —— 不在 uniform／贴图／keyword／变体／pass 数／
render state 那六类里（那六类都是材质层）。
而照 Sideloader 的逐物件语义，那个差是「**原版** 对 **原版 ＋ 那三个 archive 里有的那几个物件**」。

（**范围**：这座 KK 安装的 `mods/` 底下有 `.ok_override_index.tsv` ⇒ 有人拿 ok-extract 指过它；
而「B 线的参考图就是在这座安装上拍的」**我没有独立读到**，那一句要 B 线或协调者确认。）

### 而 KK／KKS 那一对**按构造不是主线那个差** —— 而「长度相等」差点让我把它当成同一份

参考那一侧用的那个 override 是**第三份 bundle**：
它的 `oo_base` entry **918 158 B，和这座 KKS 安装里 KK-only 那一份逐字同长**，
**而 sha256 不同** —— `FBB72EF5…`（参考）对 `4B55B7C9…`（KKS 安装里的 KK 版）
⇒ 照「一个用长度相等挑出来的正控，可能只是长度相等」，这里它当场咬人。
而两份的**贴图清单逐行相同**（6 张、px 逐个相同：`Ramp_Bell` 1024／`gomu_t` 131072／
`gomu_n` 131072／`cf_dummy_mc` 4096／`cf_tang_md` 65536／`cf_tang_n` 65536，两趟 EXIT=0）
⇒ **内容层对得上，而位元不同**；候选是 CAB 名（`BundleManager.cs:21-39 RandomizeCAB` 会改写
header 里的 `CAB-` 字串）—— **未读，不拿它当结论**。
对照第三角：KK 的**原版** `oo_base` 是 **35 110 210 B**（`F345D16D…`）⇒ override 是一个
小的逐物件补丁，不是整包替换（和 `Sideloader.cs:837` 那个挂钩的语义一致）。

⇒ **那条 15 行诊断的目标因此换了**：不是比这座 KKS 安装的那两份（它们对主线按构造不相干），
而是比 **KK 原版 `oo_base`（35 110 210 B）对参考那座安装的 918 158 B override**，
而**同一个形状在 `mm_base` 与 `bo_head_00` 上各一个** ⇒ 三个 bundle，不是一个。
所以我**没有落它**：放行的条件是 (1) 先答，而 (1) 的答案把它的目标换掉了 ⇒ 新目标要它裁。

**范围**：E 树 `master`（`6e81c6398` 当时）；两座安装的 `abdata` 与 `mods` 为唯读；
纯读 ＋ 两趟 `--bundle-textures`（EXIT=0），没有建置、没有开卡、没有重建索引。

## (2)(4a)(4b)：两件标签、三份 override 的宣告与贴图层、而帐上「Face Fixes 省略脸贴图」那一句的范围是 KKS

### (2) 两件标签

**「我方三个都读原版」是按构造，而那个构造的两条腿都是量到的** ——
(i) `override_bundle*` 的 13 个呼叫点里传那三个路径的 **0 个**；
(ii) 读它们的那几行是 `game_root.join("abdata/chara/…")`（`extract.rs:3062`／`:3065`、
`shape.rs:1493`、`unity.rs:566`…）。**逐个量的版本需要一个会印「我开了哪个档」的 gamefs 读 log，
今天没有**（照「先补儀器，再谈分母」—— 而这里不必补，因为那个构造已经封闭）。
**而 `bo_head_00` 多一个条件**：它**有**呼叫点（`extract.rs:3074`），所以「读原版」还取决于
`OK_FACE_FIXES` 没设 ⇒ **预设关 ⇒ 预设读原版**，而一趟设了它的量测会得到相反的答案。

**我方读的「原版」是哪一份，逐条路不同**：那几行走 `crate::gamefs::read_source(game_root.join(…))`
⇒ **带游戏那条路是游戏树磁碟上那一份**；而 OK 卡那条路（`X:/NoGame` ＋ 基础库）
gamefs 走 **replay**（`oklib.rs:8` 的模组注解逐字：「replaying answers it from the model」；
进入点 `oklib::ensure_library`）⇒ **是库里录好的那一份**（`sources.okidx`）。
⇒ **同一行程式在两条路上读的是两个来源**，而那正是它和「67 → 2 ＋ 5」那条库缺口互相牵动的地方：
库缺一笔 ⇒ OK 卡那条路少那个位元；而带游戏那条路不受它影响。

### (4a) 那三个 archive 的 manifest **什么资产都没宣告** —— 宣告只在档案清单里

逐 archive 读（`<game>` 三个都是 `Koikatsu`）：

| archive | 条目 | manifest 宣告了什么 |
|---|---|---|
| `[KK_UncensorSelector][Base] Nude.zipmod` | manifest.xml 2813 B ＋ 两个目录 ＋ **`abdata/chara/oo_base.unity3d` 918 158 B** | guid／name／version 1.1／author DeathWeasel／`<game>`，**＋ 16 组 `<migration>`**（`guidUncensor`→`guidBody`／`guidPenis`／`guidBalls`）；**没有任何 `<body>`／`<oo_base>`／`<asset>` 区段** |
| `[stinger722][KK]unc outline v1.1.zipmod` | manifest.xml 346 B ＋ **`abdata/chara/mm_base.unity3d` 1 598 405 B** | 只有 guid `[stinger722]unc_outline`／version／author／`<game>`，描述空白 |
| `[stinger722][KK]Face Fixes v2.0.zipmod` | manifest.xml 400 B ＋ **`abdata/chara/bo_head_00.unity3d` 3 358 025 B** | guid `Face Fixes`／2.0／authors stinger722, Anon11, enimaroah；描述逐字「Face outline fix by stinger722, **mesh fix for lower right eye** by Anon11 and enimaroah」 |

⇒ **派工那一问（「各宣告替换哪些资产路徑」）在这一层没有答案**：Sideloader 的替换是**隐含的**
（zip 里任何 `abdata/…` 档），而三份**各只 ship 一个 bundle** ⇒ 宣告层给的就是那三个路径本身。
而「只替换贴图／也替换网格」要看**bundle 内容**，所以这一问落回那个未读的一半。

**贴图层我用既有的尺量到了**（三趟 `--bundle-textures`，EXIT=0）：

- `oo_base` 的 override：**6 张**（`Ramp_Bell` 1024／`gomu_t`／`gomu_n` 131072／`cf_dummy_mc` 4096／
  `cf_tang_md`／`cf_tang_n` 65536）—— 而**我方生产程式一个都不按名字读**（先前量到 0/8）。
- `mm_base` 的 override：**10 张**，而其中有**身体那几张**：`cf_body_00_base_n` **1 048 576**（1024²）、
  `cf_body_00_line` 1 048 576、`cf_body_00_md` 262 144、`cm_body_00_md` 262 144、
  `cm_body_00_n` 1 048 576、`cf_face_00_mp` 1 048 576、`cf_body_01_ml` 262 144、
  `cf_body_01_mp` 1 048 576、`liquid01_t`／`liquid01_n` 262 144。
  按名字读到的：`cm_body_00_n` 2 笔（`extract.rs:366`、`pose.rs:846`）；
  `cf_body_00_base_n`／`cf_body_00_md`／`cm_body_00_md` **只在 `tests.rs` 命中**（生产程式不按名字读它们
  ⇒ 有界的尾巴：它们仍可能由材质按参照到我们手上）。
- `bo_head_00` 的 override（**KK 那一份**）：**18 张**，含 **`cf_face_00_t` 1 048 576 与
  `cf_face_00_t_low` 1 048 576**、`cw_t_sirome` 262 144、`cf_namida_00_t`、`cf_t_tooth_00`、
  `cf_face_00_ml`／`_md2`、`Ramp_StateLine60`、`blue180`、`liquid01_*`、`cf_tang_*`、`cf_dummy_mc`。
  按名字读到的：**`cf_face_00_t` 22 笔**（`extract.rs:1310/3147/3166`、`face_create_source.rs:18`…）、
  `cw_t_sirome` 7 笔（`head_body.rs:498`、`session.rs:7613-7615`）。

**而「有没有也替换网格」这把尺答不了，而我原本想用的那个量级论证按构造不成立**：
bundle 是压缩的 —— `mm_base` 的 override 里贴图的 raw 量约 **6 400 KiB**，而档案只有 **1 561 KiB**
⇒ 「贴图占满了整个档 ⇒ 只有贴图」这个推法在这里直接死（照「量测的解析失败绝对不能产生一个
通过的值」的同一个分寸，一个按构造不成立的论证不要拿来当结论）。

## 2026-12-10 R14 第 (1) 项的措辞改正，与徽章那一行的无条件读数

### 一、`ours=` 不是呼叫端常数，是卡自己的栏位 ⇒ 那条的载重栏位换掉

按符号重锚（不照行号，F 树与 E 树的行号不同）：`face_texture.rs` 里印 `ours=` 的那条
`profile::line`，格式字串里写的是 `ours={id}`，而那个 `id` 就是同一个 `for` 回圈的回圈变数，
绑的是 `card.eyeline_up_id` / `card.eyeline_down_id` / `card.nip_id` —— **和同一行 `card_id=`
是同一个变数**。所以它印的是卡片自己写的栏位，不是我方算出来的答案；拿它去看「我方和原作分不分歧」
**按构造就看不到**（两边印同一个数，恒等，不是互相印证）。

⇒ R14 第 (1) 项「缺 mod 的 resolve 回退」那一行，载重的栏位是：
- **`original=`** —— 原作在这台机器上算出来的值（被摘掉时是 `99999999`）；
- **`installed=`／`rows=`** —— 那个 mod 在不在、它的列读到几笔（分母那一半）；
- **`colors=`** —— `_Color` 那一半。

`ours=` 只能当「卡写了什么」读。此前把它当成「我方的答案」的任何一句话，照这一条改。

### 二、徽章：把「只在载到时才说话」的那一行改成无条件（`catalog_textures::apply_clothes_emblems`）

B 线那条 **c08 缺 `o_emblem_01_a`** 原本是从「CLI log 里没有 `catalog texture cat=431`」
推出 `emblemeId` 大概是 0 —— 那是推论。而那条路按构造分不开三种情形：

| 情形 | 以前的 log | 为什么分不开 |
|---|---|---|
| 卡没写徽章（`id == 0`，`card.rs` 的 `unwrap_or(0)` 把 absent／nil／0 折成同一个值） | 静默 | `if id != 0` 直接跳过，连呼叫都没有 ⇒ 不可能有行 |
| 卡写了，但我们拿不到那个 mod 的列／资产 | 静默 | 载图失败不说话 |
| 载到了 | 有行 | —— |

中间那一种正好是「我方的缺陷」那一种，而它和第一种长得一模一样（都是零行）。
照 `note_catalog_miss` 的同一条分寸（「`rows=0` 本身分不开『这个 id 什么都不指』和
『我们从来没读过那个类别的列』」，而两条查询在 2026-12-04 之前**一行都不印**，所以它们的沉默
什么都不代表），改成一行**无条件**的：

```
ok-extract: clothes emblem kind={clothes_kind} id1={} id2={} got1={} got2={} dropped={}
```

`got` 三态：`not-asked`（`id == 0`）／`loaded`／`missing`。`dropped` 是 `retain_mut`
真的删掉的徽章 mesh 数 —— 部件就是在那里不见的（`textures[slot]` 是 `None` 就 `false`），
所以把它放在同一行：`dropped>0` 配 `got=not-asked`，读的是「这件衣服带着徽章 renderer
而卡片没给它上图」；配 `got=missing`，读的是「卡点名了而我们缺」。

落刀之后的方向登记（**这一刀本身不改任何行为**，只是装仪器）：c08 那一列从「哪一层缺未读」
变成可读；而 `catalog_textures.rs:4-6` 记着的是**和 `toon_eyew_lod0` 相反的极性**
——没有选图时原作的 shader 是**裁掉**徽章，而一张白色回退会反过来画出那片光秃的徽章多边形
⇒ 若 c08 真是 `not-asked`，「我们没有这个部件」可能是**忠实的**，参考那片徽章来自别处；
这一条不可以从 `_MainTex` 那一侧的答案推过来（两个实例的正确答案不同向）。

## 2026-12-11 那 7 件衣服的顶点数：三条 ok-extract 路径逐字相同，差不在它们之间

量法（只读，没改码）：同一张卡、**同一个安装**（`F:\Koikatsu\Koikatsu1\Koikatu`，世代不是变量）、
同一个 outfit，数两端的 `v ` 行：
- `ok-extract <game> <out> <card>` —— `placement::write_mesh` 写的是 `mesh.obj`（decode 当时
  由 `mesh_decode.rs:1017` 的 `mesh_to_obj(&pos,…)` 烘好的字串）；
- `ok-extract <game> --posed-objs <dir> <card>` —— `lib.rs:1372` 写的是 `part.positions`，
  **而 session push 的 `n_verts` 就是同一个阵列**（`ffi.rs:2033` `n_verts: p.positions.len()`）。

c07（FOMO，outfit 0）：

| mesh | extract 的 `mesh.obj` | `--posed-objs`（= `n_verts`） | 走基础库（`OK_READER_LIB`） |
|---|---:|---:|---:|
| `o_bot_skirt01_a` | **979** | **979** | **979** |
| `o_top_inner_a` | **3434** | **3434** | **3434** |
| `o_top_jacket06_a` | **3914** | **3914** | **3914** |
| `o_bra_a` / `o_shorts_a` / `o_socks_high01` / `o_shoes_uwabaki01` | 2324 / 1000 / 956 / 1486 | 同 | 同 |

35 个部件逐个比，**三条路径一个数都不差**。而这三个数正好是 B 线那张表的「参考」栏
（979 / 3434 / 3914）⇒ **「CLI 的 OBJ vs session 的 `n_verts`」这个分歧按构造不存在**：
两边读的是同一个 `positions`，`ffi.rs:2033` 就是那一行。所以 2591 / 3912 / 5593 只出现在
**读卡器那一次开卡**上，不在 ok-extract 的这两条路径之间。

### 跨世代同名那个假设是**按构造死的**，比那 37 行 log 更硬

不必去读 F 树的 log：拿同一张 KK 卡对 KKS 安装开，CLI **直接拒绝**（结束码 1）：

```
ok-extract error: …FOMO_CCB-114.png is a Koikatsu 1 card and D:\KoikatuSunshinezz is a
Koikatsu Sunshine installation. The two games' id lists are different lists, so opening it
from there would draw other items that happen to have the same numbers.
```

（`oklib::refuse_card_of_another_game`。）⇒ 那一次开卡**根本没发生**，不是「发生了而取对了」。
这和 R14 第 (3) 项不冲突：第 (3) 项是**同名资产在索引里只有 KKS 那一份**，走的是
manifest／`sources.okidx` 那一层，不是这一层的安装守门。

### 而「按名字比」这把尺本身有一个按构造的洞：同名 mesh 的顶点数**随 coordinate 变**

同一张 c07：`o_top_inner_a` 在 outfit 0／1 是 **3434**，在 outfit 2 是 **2489**；
bot 槽在 outfit 0／1 是 `o_bot_skirt01_a`（979），outfit 2 换成 `o_bot_pants01_a`（744）。
⇒ **mesh 名字不是跨 coordinate 的身分**。所以「某件衣服比参考大」这个读数，只有在
**两端的 outfit 都钉住**时才算读数；没钉住时它和「两端看的是不同的 list 列」分不开
（和 `ours=` 那条同一个毛病：两个量不是同一个量）。

### 下一步在 B 线那一端，不在这里

要的是：**同一张卡、同一个安装、同一个 outfit**，`ok.Debug.SessionVerts` 的数与上表并排。
若在钉住的 outfit 上仍然 2591，那么差出在**读卡器那一次开卡比 CLI 多做的事**
（appearance 的即时服装可见度／状态变体那一族），而不在 `positions` 这个阵列上；
`entries.rs` 的穿着状态规则仍是待验嫌疑，但目前**一个数都还没指到它**。
Face Fixes 的 description 自己写着 mesh fix ⇒ **线索，不是证据**（它是一个人写的字串）。

### 而 (4a) 的红利：帐上「Face Fixes 省略 `cf_face_00_t`」那一句的范围是 **KKS**，而参考那一代**有**它

`extract.rs:3144-3155` 的注解逐字写着两件：
「`[DeathWeasel][KKS] Face Fixes` overrides chara/bo_head_00.unity3d and **is what the game actually
loads**」、「Its bundle **omits cf_face_00_t/_mc**, so the custom face texture keeps using the vanilla
bundle's textures」，以及那个决定的理由：「its meshes ship **changed UVs** and its detail maps are not
provided, so rendering the override against the vanilla textures (which this pipeline uses) is worse
than the vanilla meshes. **Keep vanilla** until the override's own textures + cf_m_face shader can be
reproduced.」

两份各量一次（同一把尺、同一个指令）：

| 那一份 | 贴图数 | `cf_face_00_t` | `cf_face_00_t_low` | 独有的 |
|---|---:|---|---|---|
| **KKS** `[DeathWeasel][KKS] Face Fixes v2.0`（2 851 568 B） | 14 | **没有** | **没有** | `cf_face_00_md` 1024²、`idol_khohoaka` 1024²、`blue128` |
| **KK** `[stinger722][KK]Face Fixes v2.0`（3 358 025 B，**不同作者、guid `Face Fixes`**） | 18 | **有**（1024²） | **有**（1024²） | `cf_face_00_t`／`_t_low`、`blue180`、`cf_face_00_mp` 那一族 |

⇒ **那一句注解在 KKS 上成立（控制过了），而在参考那一代上不成立** ——
「override 自己的贴图没提供」正是「keep vanilla」那个决定的依据，
而 **KK 那一份提供了脸的主贴图** ⇒ 那个决定在 KK 卡这条线上**要重读**（照「一句写进帐上而没有
范围的结论，会在它的族群之外被当成普遍规则」，而这里缺的范围是**那个 archive 的代**）。
而今天两代都一样不套（`OK_FACE_FIXES` 预设关）⇒ 参考画 Face Fixes 的头（修过的眼睛网格、
脸的描边、**而在 KK 上还有它自己的脸贴图**），我方画原版的头。

### 对派工第 3 点的一个限定：那个上界是**身体**那两槽的，脸那一格不在它里面

「`_MainTex` ≤0.27、`_NormalMap` ≤0.0020 ⇒ 那个 override 不可能在改这两张」成立**对身体**；
而 `bo_head_00` 的 override 改的是**脸**那一族（`cf_face_00_t` 我方按名字读、22 个落点），
**而脸那一格另有一列开着的偏差** ⇒ 身体那个上界对它什么都没说。
两件分开写：**身体** ⇒ 效果限在网格／shape key／配方指派／没比过的槽（照派工）；
**脸** ⇒ 多一个具名的贴图层未匹配输入（只在 KK 那一代）。

### (4b) 顶点数：**这棵树上做不了，两端都在 B 线那一侧**

我方的 `o_body_a nv=9048` 是 **B 线**用 `OK_UVSEAM` 在 c01 上量的（不是这棵树的读数），
而参考那侧的 `parts.tsv` **不在这台机器上**（`E:\OpenKoikatsu\Saved` 底下 `parts.tsv` **0 个**、
`*UVSEAM*` **0 个**）；而我也产不出我方那一端：**那 12 张 KK 卡不在这台机器上**，
连参考那座 KK 安装的 `UserData\chara`（与 `chara\female`）里 **png 都是 0 个**
⇒ 照「派一个量之前，先问那份资料在哪一棵树」，(4b) 要 B 线做。

**范围**：E 树 `master`（`0c3dec409` 当时）；两座安装的 `mods`／`abdata`／`UserData` 唯读；
五趟 `ok-extract --bundle-textures`（EXIT=0，`RAYON_NUM_THREADS=8`）；
纯读，没有建置、没有开卡、没有重建索引。

## (a) 那三个 override 各替换什么 —— 而仪器已经有了，那条 15 行诊断不必写

**仪器**：`tests::list_bundle`（`tests.rs:1433`，吃 `OK_LIST_BUNDLE`，**不是 `#[ignore]`**，没设环境变数就早退 ⇒ 全量跑它是 no-op）
＋ 既有的 `--bundle-textures`。⇒ 照「先搜有没有现成的仪器」：**协调者放行的那条诊断不必写**。

逐 bundle，**原版 对 override**（名单差集，不是数目）：

| bundle | 原版 | override | 网格 | 贴图名差集 |
|---|---|---|---|---|
| `bo_head_00`（KK） | 19 网格／18 贴图（19 191 442 B） | **19／18**（3 358 025 B） | 名单相同，`cf_O_face` **两侧都是 2695 verts** | **18 对 18，两个方向各 0** |
| `mm_base`（KK） | **0 网格**／10 贴图（5 865 110 B） | **0／10**（1 598 405 B） | 两侧都没有网格 | **10 对 10，两个方向各 0** |
| `oo_base`（KK） | 44 网格／12 贴图（35 110 210 B） | **8／6**（918 158 B） | **严格子集** | **严格子集 6/12，一张新的都没有** |

**活性**：同一支二进位、同一趟，四个 bundle 报 **19／0／8／44** ⇒ `mm_base` 的 0 是量到的，不是仪器不在；
而**原版 `mm_base` 也是 0** ⇒ 那是**这个 bundle 家族的性质**，不是那个 override 的。

### 2（派工的优先）`bo_head_00`：它替换**整套头部网格 ＋ 全部 18 张贴图**

19 个网格逐个（verts）：`cf_O_face` **2695**、`cf_O_face_atari` 2397、`cf_O_eyeline` 364、
`cf_O_eyeline_low` 364、`cf_O_mayuge` 298、`cf_Ohitomi_L`／`_R` 107、`cf_Ohitomi_L02`／`_R02` 179、
`cf_O_tooth` 242、`cf_O_canine` 42、`o_tang` 246、`cf_O_namida_S`／`_M`／`_L` 304／364／494、
`cf_O_noseline` 90、`cf_O_gag_eye_00`／`_01`／`_02` 240。
⇒ **D3（脸 −8）那一格它活着，而且是网格与贴图两层都换掉**（而贴图那一层我昨天已经量到它含
`cf_face_00_t`／`_t_low`，而我方按名字读 `cf_face_00_t` 22 笔）。

**而要先登记一个预期给 B 线正在跑的那一读**：两侧 `cf_O_face` **都是 2695 verts**
⇒ 「有没有任何一张卡的头部网格来自原版 `bo_head_00`」**若用顶点数判，按构造会回「相同」而关不掉这一格** ——
和「一个用长度相等挑出来的正控，可能只是长度相等」同一条，**而这一次那个量是顶点数**。
分得开它的是 **UV 与顶点位置**，而**那个仪器也已经有了**：`okmodel_view.rs:946` 的
`OK_SOURCE_BUNDLE` ＋ `OK_SOURCE_PREFAB`（直接从 game bundle 解 UV）。
而帐上 `extract.rs:3150` 那一句正是「its meshes ship **changed UVs**」⇒ **同拓扑、不同 UV 是预期的形状**。

### 1 `oo_base`：它**替换身体网格**，而顶点数在这里也是瞎的 —— **原版自己就有一个 8302 的 `o_body_a`**

原版 `oo_base` 里叫 `o_body_a` 的网格**有四个**：**2501／8302／2479／6823**（同名不同物件）；
override 只 ship 一个，而它是 **8302**（另外七个：`o_dankon` 257、`o_gomu` 361、`o_mnpa` 48、
`o_mnpb` 69、`o_dan_f` 131、`o_tang` 246、`o_shadowcaster` 1360）。
⇒ B 线量到的「12/12 顶点数相同、c12 ＝ 8302」**和两种状态都相容**：
**我方读原版的 8302** 与 **参考读 override 的 8302**
⇒ **那一腿对 c12（`Default.Body.Female`）关不掉**；
对其余 11 张关掉，**而理由不是顶点数**，是「**它们的身体来自各自的 uncensor bundle，按构造不经 `oo_base`**」。
（协调者引的「原版 `p_cf_body_00` 是 6823」成立 —— 6823 是那四个里的另一个。）
而 override 的**贴图是严格子集、没有一张新的，而且身体那几张不在里面**
（原版有 `cf_body_00_t`／`_t_low`／`_mc`／`_mc_low`／`cm_body_00_mc`／`_mc_low`，override 只有
`cf_dummy_mc`／`cf_tang_md`／`cf_tang_n`／`gomu_t`／`gomu_n`／`Ramp_Bell`）
⇒ **`oo_base` 这一列剩下的只有那一个身体网格（只对 c12）加上共用的 tang／gomu／`cf_dummy_mc`／`Ramp_Bell`**。

### 3 `mm_base`：**0 网格、10 张贴图 1:1 换掉**（名单两侧完全相同）

⇒ 照协调者的上界（身体 `_MainTex` ≤0.27、`_NormalMap` ≤0.0020，**两侧量到的交付位元**），
**它不可能在改那两槽**；剩下的是那 10 张里**没比过的**那几张
（`cf_body_00_line`／`_md`／`cm_body_00_md`／`cf_face_00_mp`／`cf_body_01_ml`／`_mp`／`liquid01_*`）。
而 `cm_body_00_n` 是**男**体法线 ⇒ 这 12 张女卡上按构造不消费 —— **未量，标著**。

### 边界：B 线那一读只杀资产特异的候选，不杀那条共用的程式路

「**我方不套 override**」那条缺陷**本身还在**（13 个 `override_bundle*` 呼叫点里传那三个路径的 0 个）。
它今天的影响面逐格：

- **身体网格**：11 张 **0**（按构造不经 `oo_base`）／**c12 未判**（顶点数碰撞，见上）；
- **身体贴图**：**0**（override 根本不 ship 它们）；
- **`mm_base` 的 10 张**：已比过的两槽 **0**（上界）／其余**未比**；
- **头部网格与 18 张头部贴图**：**整个开着**，而它正对着 D3。

**范围**：E 树 `master`（`15c529866` 当时）；两座安装 `abdata`／`mods` 唯读；
release profile 的 `--lib` 测试二进位（`cargo test --release -j 8 --lib --no-run` EXIT=0、1m12s），
`tests::list_bundle` 四趟各 `1 passed`／EXIT=0；五趟 `--bundle-textures` EXIT=0；
`OK_DUMP_DIR` 指到 scratchpad ⇒ 专案里没有产物。
纯读：没有开卡、没有重建索引、没有改任何一行程式。

## 那个 override 索引数不出「有几个 archive 覆写同一条路径」—— 它只报赢的那一个；而第二个持有者的 manifest 把一整个 body 宣告出来了

### 量到的：86 个 zipmod 里有 **4 个**命中，而 `mm_base` 有**两个**持有者

直接扫 KK 安装 `mods/` 底下**全部 86 个 zipmod 的 zip 条目**（找那三条原版路径）：

| 原版路径 | archive | entry |
|---|---|---|
| `abdata/chara/bo_head_00.unity3d` | `[stinger722][KK]Face Fixes v2.0` | 3 358 025 |
| `abdata/chara/oo_base.unity3d` | `[KK_UncensorSelector][Base] Nude` | 918 158 |
| `abdata/chara/mm_base.unity3d` | `[stinger722][KK]unc outline v1.1` | 1 598 405 |
| `abdata/chara/mm_base.unity3d` | **`[KK_UncensorSelector][Pussy] Highpoly`** | **1 622 024** |

**而 `.ok_override_index.tsv` 对 `mm_base` 只列一行**（`unc outline`）
⇒ `build_override_index`（`mods.rs:996-1008`）是 `or_insert` 的**先到先留**
⇒ **那个索引答不了「有几个 archive 覆写这条路径」，它只答「谁赢」**
⇒ 我上一笔写的「覆写原版路径 16 列」是**路径数，不是 archive 数**，而它对第二个持有者**按构造是瞎的**
（照「一个清点工具的范围也是量到的东西」）。要那个分母只能扫 zip 条目（这一笔：4/86）。

### 而「谁赢」在我方是**非决定的** —— 落刀之前要先定它

两份 `mm_base` 的**贴图名单完全相同**（各 10 张，两个方向差集各 0），**而位元不同**（1 598 405 对 1 622 024）
⇒ 「谁赢」改的是**内容，不是名单** ⇒ 一个按名单的检查看不出来。
而我方 `collect_zipmods_walk_stat`（`mods.rs:1162-1204`）**不排序**（它的注解写着 sorted walk，而程式没有排）
⇒ 先到先留 ＋ 未排序的 `read_dir` ⇒ **我方的赢家逐机器、逐趟可能不同**
⇒ **这一刀不可以继承它**：要和参考一致，得先读 Sideloader 自己的载入顺序（`Sideloader.cs:702`
那一族的 `AddBundleLoader` 顺序）—— **未读**，而它是这一刀的前置。

### 第二个持有者的 manifest **不是**裸的：它宣告了一整个 UncensorSelector body

`[KK_UncensorSelector][Pussy] Highpoly` 的 manifest（guid `uncensor.highpoly`、author haruka、`<game>Koikatsu`）
有完整的 `<KK_UncensorSelector><body>`：`<oo_base><file>chara/oo_base_highpoly.unity3d</file>
<asset>p_cf_body_00</asset><mainTex>cf_body_00_t</mainTex><colorMask>cf_body_00_mc</colorMask></oo_base>`，
**而紧接着一个 `<oo_base>` 的兄弟节点** `<mm_base><file>chara/mm_base.unity3d</file>
<material>cf_m_body_Copy</material></mm_base>`
⇒ 所以它那个 `abdata/chara/mm_base.unity3d` **是一个路径碰撞，不是一个想当 Sideloader override 的档**
（作者的意思是「这个 body 的材质从这个档读」）。

**而那个兄弟节点在两侧都是死的 —— 原作自己也不读它。** 权威逐字：
`UncensorSelector.cs:994-1000`（**KK**）是
`XElement xElement2 = bodyXMLData.Element("oo_base"); if (xElement2 != null) { MMBase =
xElement2.Element("mm_base")?.Value; BodyMaterial = xElement2.Element("material")?.Value; … }`
⇒ 它把 `mm_base`／`material` 一律**从 `<oo_base>` 里面**取（看起来是上游自己的笔误，第二个 `if`
再查了一次 `oo_base`）⇒ 对这份 manifest 两者都取不到
⇒ `:1001`／`:1009` 退回 `Defaults.MMBase` 与 `Defaults.BodyMaterialFemale`。
**而我方 `mods.rs:1375-1376` 的取法逐字相同**（`extract_tag(block,"oo_base").and_then(|b|extract_tag(&b,"mm_base"))`
／`…,"material")`，缺就退回 `chara/mm_base.unity3d` 与 `cf_m_body`）
⇒ **我方与原作一致，这里没有缺陷** —— 照「一条『我方缺某个值』的缺陷，落刀之前要有参考那一侧
同一个槽的读数」：那一侧读完了，所以这一列**关掉，不立案**。
（而 `highpoly` 不在那 12 张卡的身体名单里 ⇒ 就算它活着，今天影响面也是 0。）

### 落刀之前的一个硬约束：套 override 会产生一笔既有 OK 卡没有的 gamefs 纪录

带游戏那条路读 `chara/bo_head_00.unity3d` 今天的来源是**游戏树磁碟**；改成从 zipmod 读
⇒ 那笔 gamefs 纪录的 label 从档案路径变成 **`zip-entry <archive>|<bundle>`**
（label 格式是量到的：`base_v1/missing.txt` 逐字如此）
⇒ **既有的 OK 卡没有录过那一条** ⇒ 严格开卡会在那个缺口上失败（`okLt` 答不出）
⇒ 照「一个新查询在既有资产上必须是可选的」：这一刀要**答不出就退回今天的行为**，
而守门是「**拿一张今天的 OK 卡，改完之後还是开得了**」，反面臂是把它做成必答 ⇒ 那张卡打不开。
（机制是读碼 ＋ 量到的 label 格式；**「既有卡会打不开」本身我没有开卡验过**，标著。）

**范围**：E 树 `master`（`c3a47faa7` 当时）；KK 安装 `mods/` 唯读（86 个 zipmod 的 zip 条目扫描、
一个 entry 解到 scratchpad）；一趟 `--bundle-textures` EXIT=0；KK decomp
`F:\Koikatsu\Koikatsu1\Koikatu\kk_decomp`。纯读，没有改程式、没有开卡、没有重建索引。

## `bo_head_00` 那一刀落了 —— 而覆盖主张要逐半写：wrapper 那一半有行为臂，adoption 那一半在这棵树上行使不到

### 那一刀是三处改动

1. **`extract.rs`：套上那个 override，而且从位元套，不经暂存档。** 旧版把 override 写进
   **一个固定的暂存档名** `%TEMP%\ok_bo_head_00.unity3d` 再从那条路径重读
   ⇒ 同时开卡的两个行程会互相覆盖那个档，而 `sqlcache::file_key` 盖的章就是那条共用路径
   ⇒ prefab 快取可能被钉在**另一张卡的位元**上。
   **而这个缺陷四十几行之下已经被修过一次**：list head 那条路自己的注解逐字写着
   「Read from the bundle in memory (it was written to one temporary file name that cards opening at once
   overwrote for each other)」—— 照「一条写在原地的注解不会修它的兄弟」，那条注解没有修它的兄弟。
   新版 adoption 落在 list head 之前（游戏的顺序：list entry 自己的 `MainAB` 赢过一个被替换的原版档），
   形状与 list head 那条路逐字相同：parse → 要求 `cf_O_face` → 贴图名单合并（override 优先、原版补缺）→
   `zip_key(archive, …)` 当快取键 → `load_head_keys_named_bytes` 取 shape 曲线。
   **顺带省掉一次读**：旧版的合并会**再读一次**原版 head bundle（19 MiB）来补贴图，新版的 `head_texs`
   本来就是原版那一份 ⇒ 少一次 `read_source` ＋ 一次 parse。
2. **`mods.rs`：`override_bundle_with_source_optional`。** 严格开卡重放卡片自己录好的答案，而
   **2026-12-09 之前转的卡从来没有被问过「哪个 archive 覆写 `bo_head_00`」**
   ⇒ 直接问会走到 `override_lookup` 的 `tree_answers::unanswered` ⇒ 举一个
   `okLt override abdata/chara/bo_head_00.unity3d` 的缺口 ⇒ **那张卡打不开**。
   照「一个新查询在既有资产上必须是可选的」：严格 ＋ 不在录 ＋ 卡里没有这条答案 ⇒ 回 `None`
   （＝那些卡当初转出来时的行为）；**录制与非严格开卡照问** ⇒ 从现在起转的卡带着答案、吃得到 override。
3. **把那段注解换成量到的。** 旧注解的反对意见（「它的 bundle 省略 `cf_face_00_t`/`_mc`」、
   「它的 detail map 没有提供，所以拿它的网格去配原版贴图比原版网格更差」）**是逐 archive 的，不是逐代的**，
   而它对参考那一份不成立，见下。

### 预设可以打开的依据：那个反对意见我两份都量了

`--bundle-textures`（`RAYON_NUM_THREADS=8`、EXIT=0 两趟，2026-12-09）：

| archive | 贴图数 | `cf_face_00_t` | `cf_face_00_mc` |
|---|---:|---|---|
| **`[stinger722][KK]Face Fixes v2.0`**（参考那座 KK 安装那一份） | **18** | **有**（1024²，另有 `_t_low`） | **有**（1024²，另有 `_mc_low`） |
| `[DeathWeasel][KKS] Face Fixes v2.0` | **14** | 没有 | 没有 |

⇒ 旧注解那句话**对 KKS 那一份成立、对 KK 那一份不成立** ⇒ 判准不是「哪一代」，是
**「这一份 archive 有没有带脸自己的那两张贴图」**：带 ⇒ 套（没有混搭）；不带 ⇒ 留原版（会混搭，而混搭
正是那句话对的地方）。`OK_FACE_FIXES=1` 照旧强制套、`=0` 强制留原版。
而那个判准是**免费的**：`texture_directory()` 只读 metadata、不解码（`unity.rs:2474`），
而 `dir.complete` 为假时不判（「一个缺席的主张要带它的分母」）。

### 逐栏的方向预期（协调者 2026-12-09 的要求，照抄进注解里）

B 线 264-63（`0373b9ebf`）两份资产逐栏并排 ⇒ 套上覆写之後：

| 栏 | 预期 | 依据 |
|---|---|---|
| **切线** | **会动，124 笔** | 原版对 mod 资产 3e-8／0 个不同 ⇒ 那 124 笔来自 Face Fixes |
| **法线** | **不动** | 两份资产 1.48e-7 ⇒ 执行期法线就是资产的法线 |
| **位置** | **按构造不动**（1112 笔、最大 **8.2 mm** 还在） | 两份资产彼此 7.5e-8，而原版对**两者都**差 8.2 mm ⇒ **那个差不来自这个 mod**，它有另一个还没有名字的改写者 |

⇒ **「套上覆写之後位置还差 8.2 mm」不是这一刀没生效**，那一句进了程式注解（不只帐本），
因为下一个读那段程式的人正是会那样读它的人。
**而方向（D3 的 −8 会不会变近）不登记** —— 那个覆写改切线框架、不改法线，修完再量，而量它的是 B 线。

### 覆盖主张逐半（协调者 2026-12-09 的要求：指名走过那个函式的那一条，不要指名模组）

照「一个 `N>0 passed` 而没有一条经过被改的路，和 `0 passed` 长得一模一样」：

- **`mods.rs` 那一半（override 的套用与那个 optional wrapper）：那 27 条 `mods::` 测试里零条走过它。**
  `override_bundle_with_source`／`_optional` 在 `mods.rs` 的命中只有 **1031–1104 行的实作本体**，
  一条测试都没有 ⇒ **按模组报的 `mods:: passed=27` 对这一半是空的**。
  **而走过它的是那 101 张 OK 卡自己**，所以这一半的行为凭据是下面那条**行为层**的反面臂，
  不是扫描层的。
- **`extract.rs` 那一半（adoption 分支）：今天的凭据只有那道源码扫描 ＋ 四条反面臂。**
  这棵树上 **adoption 一次都不进**（下面的分母）⇒ **行为与画面那一半要等 B 线那 12 张 KK 卡**
  （照「一个 no-op 的理由是逐族群的 —— 能当验证的只有『被行使而且良性』那个族群」）。

### 行为层的反面臂：那个 wrapper 是承重的，而且是量到的

同一份建置、只换那一个呼叫点（`_optional` → `override_bundle_with_source`），
`ok_cards.lua verify Content\CharacterCards\CrowdAPNG --jobs 8 --sample 10`（11 张）：

| 臂 | 结果 |
|---|---|
| **raw ask**（把 wrapper 换掉） | **`11 cards, 9 failed`**，`EXIT=1`；九张（C000/C020/C030/C040/C050/C060/C070/C080/C090）逐张
「the OK card has 1 unanswered question(s) its open needs」，原文 **`okLt override abdata/chara/bo_head_00.unity3d`** |
| **还原**（`_optional`，同一组 11 张） | **`11 cards, 0 failed`**，`EXIT=0` |

⇒ 「既有卡会打不开」从**标著的推论**升级成**读数**（上一笔写的是「我没有开卡验过，标著」）。
而那九张之外的两张是 **C010 与 `nun_angel.png`**（这一组的第 11 张不是 C100），
**而它们正是下面那 18 张里的两张** —— 它们答得出那个问题，所以不举缺口：**9 ＋ 2 ＝ 11，逐张对上**。

### 活性与分母（2026-12-09 两趟全量，都用 `--stderr-grep` 所以零带分母、计数不被额度截断）

- **那个 ask 被问到 101 次，逐卡恰好一次。** 数的是 `base_bundles_stage` 里那条**无条件**的
  `ok-extract: head FaceBlendShape mouth targets=`（ask 在 `extract.rs:3074`、它在 `:3342`）
  ⇒ **101 个 section × 1 ＝ 101，全部在 `strict-check` phase**
  ⇒ 「`base_bundles_stage` 无条件问它」从**读碼**升成**读数**
  （照「一个通过的 verify 和一个从来没被问到的 ask 长得一模一样」）。
  **而那个代理的等号要写明它靠什麼**（照「列出那条路上每一个会跳过那个 print 的分支」）：
  那两行之间**有三个早退点** —— `check_preempted()?`（`:3078`）、男体 prefab 没有 `o_body_a`（`:3092`）、
  男体 renderer 没有来源骨架（`:3096`）—— **而三个全部回 `Err`**
  （`check_preempted` 的本体就是 `Err(...)`／`Ok(())`）⇒ 任一个发火那张卡就会 failed
  ⇒ **那一趟 `101 cards, 0 failed` ⇒ 一张都没从中间出去 ⇒ 等号对 101 张全部成立**。
  所以它**不是只对女卡成立**：那三个早退点里两个在男体那一支，而它们是错误退出、不是正常跳过
  ⇒ 等号不依赖「这 101 张里有没有男卡」（**而那件事本身未读**，它也不影响这个等号）。
- **那个判准被行使 18 次，而 18 是精确数不是下界**：`--stderr-grep "bo_head_00 override"`
  ⇒ **18 个 section × 1 ＝ 18 of 101，全部在 `strict-check`**，原文是
  `… \[DeathWeasel][KKS] Face Fixes v2.0.zipmod not adopted: it ships 0 of cf_face_00_t/cf_face_00_mc
  (directory complete=true)` ⇒ 那个 override **从基础库的共用 mod 解得到**
  （它在 `Tools/base_library_shared_mods.txt` 里）⇒ 判准说「不套」
  ⇒ **`adopted` 0 行、`has no cf_O_face` 0 行、缺口 0、`0 failed`**。
  那 18 张：C006/C007/C008/C009/C010/C011/C013/C014/C022/C023/C033/C036/C066/C067/C083/C095/C096/`nun_angel`
  —— **它们是答得出那个 override 问题的那一群**（而**为什麼是这 18 张没读**：一个候选是转卡那天
  别的呼叫点问过同一个 key，标著，不拿它推东西）。
  ⇒ 於是那条反面臂的预测**精确化**：raw ask 会让 **101 − 18 ＝ 83 张**打不开，不是 101 张
  （样本里不属於那 18 张的 9 张**全部**失败、属於的 2 张**全部**通过，n=11 完全一致）。
  **而两个数字各带自己的族群**：那条臂**跑了 11 张**（`--sample 10`），而登记是对**那一族 101 张**说的
  ⇒ 「9/11」不可以读成「101 张里大多数」；对 101 张的那一句（83）**是推的**，依据是那 18 张的名单。
- **那两张没失败的卡（C010、`nun_angel`）今天分得开两种意思，而答案是 (a)**：
  **(b)「它们根本不问」死了** —— 上面那一趟 101 个 section**含这两张**，它们都问了；
  **(a)「它们答得出那个问题」成立** —— `not adopted` 那一行住在
  `if let Some((archive, bytes)) = head_override`**里面**（`extract.rs:3201`／`:3233`）
  ⇒ 它印出来就代表 wrapper 回的是 `Some` ⇒ `tree_answers::lookup("override", …)` 答出来了
  ⇒ 「可选」在它们身上是**正常生效**，不是惰性。
- **就地更正我上一笔**（同一份文档）：我把那个 18 写成「下界」，理由是「额度截断 ＋ 混了不只一趟开卡」，
  **两个理由都是假的** —— `--stderr-grep` 先筛再套额度（每卡 1 行，远在 20 之下）⇒ 没有截断；
  而「混了不只一趟」是**我自己的归属脚本错**：它的 header regex 只拼 `C\d{3}\.png`，
  而这一组第 11 张卡叫 `nun_angel.png` ⇒ 落在它 section 里的那一行被归给了前一个 header `C090`
  ⇒ 於是「C090 印了它而它在臂上失败」这个矛盾是脚本造出来的。
  （照「一个按名字猜出来的范围，和一个完整的扫描，在输出上长得一样」——
  而这一次那个 needle 不是用来找东西，是用来**归属**，所以它没有 0 命中可以露馅。）
- **adoption（真的套上）一次都没有**：它需要一份**带那两张贴图**的 archive（＝那座 KK 安装那一份），
  **而那座安装没有卡**（`UserData\chara` 与 `chara\female` png 各 0 个）
  ⇒ 这台机器上开不出一张会走到 adoption 的卡。
- 带游戏那条路（本机唯一的游戏根 `D:\KoikatuSunshinezz`，KKS）：`.ok_override_index.tsv` 22702 行，
  `bo_head_00`／`mm_base`／`oo_base.unity3d` 命中 **0** 行（7351 个 zipmod）⇒ `head_override` 是 `None`。

### 给 B 线那一趟的一行判别式（这一侧给不出来的那一半）

那段程式**自己会说它走了哪一支**，所以那一趟不必另外加仪器 —— 三行互斥：

- `bo_head_00 override adopted from <archive> meshes=19 textures=18 (+0 kept from vanilla)` ⇒ **套上了**
  （而 `+0` 本身是一个读数：18 张全带 ⇒ 原版一张都不必补）；
- `bo_head_00 override has no cf_O_face for main=p_cf_head_00, keeping vanilla` ⇒ 那一份**没有那个 prefab**
  ⇒ 我这一侧没有卡可以先验这一点，**标著**（而它退回原版，不会把头弄掉）；
- `bo_head_00 override from <archive> not adopted: it ships N of …` ⇒ 判准说不套（KK 那一份 N 应该是 2）。

拿不到这三行里的任何一行 ⇒ 那座安装的 `mods/` 没有那个 override，或者那张卡走的是 list head 那条路。

### 守门与四条扫描层的反面臂

`tests::the_head_override_is_adopted_from_memory_and_asked_optionally`（源码扫描，剥注解、两个窗口
各带量到的分母：`base_bundles_stage` 15950 bytes / 剥完的 `extract.rs` 167327 bytes、wrapper 742 bytes；
窗口丢了主题就 FAILED 而不是通过）。守四件：**没有 `temp_dir()`／`fs::write`**、
**那个 ask 走 optional wrapper**、**判准同时点名两张贴图**、**wrapper 真的测那三个合项**。

四条反面臂（2026-12-09，**每一条都编得过而且跑起来**，各 `EXIT=101`）：

| 臂 | 结果（原文） |
|---|---|
| 把位元再写回 `temp_dir()` | `base_bundles_stage uses `temp_dir()` again: …` |
| 把 ask 换回 `override_bundle_with_source`（同型别 ⇒ 编得过） | `the `bo_head_00` override is asked for without the optional wrapper: …` |
| 判准砍成一张贴图 | `the adopt-or-not predicate no longer names `cf_face_00_mc`: …` |
| 从 wrapper 删掉 `tree_answers::recording()` | ``override_bundle_with_source_optional` no longer tests `tree_answers::recording()`: …` |

还原後同一条 `test result: ok. 1 passed`。

### 未量的（标著，不要读成「没事」）

- **那两张没举缺口的卡**：已答（是 C010 与 `nun_angel`，它们在那 18 张里）。
  **而「为什麼是那 18 张」未读** —— 那个问题今天才加，所以它们的答案不是这一刀录的。
- **新转的卡会多录一笔 override 的位元**（那条 `zip-entry <archive>|<bundle>` 的 gamefs 纪录）
  ⇒ 体积影响**未量**。那个相对上限的分母含「它需要的 zipmod」，所以很可能吸收得掉 —— **那是推的**。
- **`foreground_queues_of_head` 的 installation fallback**：它拿的是 `head_bundle`（原版那条路径），
  所以 adoption 之下那个 fallback 读的是**原版 prefab 的 queue**。
  **而那正是 list head 那条路今天的形状**（它也只换 `head_prefab_src`，不换 `head_bundle`）
  ⇒ 一致、不是这一刀引入的；而它只在「卡片要求 foreground eyes ＋ 那笔答案没录到」时才走。
- 那两份 archive 的 18／14 是 `--bundle-textures` 量的，**没有落成 oracle**：它要一台有那座 KK 安装的机器，
  而本机那座没有卡；而那个名单是 **archive 的性质，不是我们的**。
- **全量 `verify` 的两个数跨日不可比**：今天 101 张是 `0 failed`、`53 of 707 lack`（25 severe），
  而 12-08 我量到的是 `2 failed`（C032／C071）、`73 of 707`（26 severe）
  ⇒ **C032／C071 今天开得了**（有人把那个库里缺的模型搬进 E 的基础库），而那不是这一刀做的
  （一张缺基础库模型的卡，不会因为 head override 而变得开得了）
  ⇒ 两笔读数**资产状态不同、不可比**；这一刀的不回归靠的是 **`0 failed` 这个地板**，不是那个差。

## 2026-12-09 我方这一侧的「全域 uniform」枚举 —— 两侧并排的另一半（纯读，不建置、不占 slot）

### 0. 先报命中（派工要的那一步：搜 `SetGlobal`／`ShaderGlobals`／`_LineColorG`，命中就报而不重做）

| 落点 | 已经在帐上的那一句 |
|---|---|
| `Docs/ERROR_LOG.md:14026` | 16 个 `Forge*Bindings.inl` 只读 `_LightColor0`、`_WorldSpaceLightPos0` 与**材质的** `_ambientshadowG`；没有 `unity_SH*`、没有 `glstate_lightmodel_ambient`（`ForgeMDK` 是例外）。活性：同一份抽取在 KKUTS 上记到了 `unity_SHAr..SHC` |
| `Docs/ERROR_LOG.md:8370` | `ApplyLightingScales` 在 MID 上写 `_ambientshadowG`／`unity_AmbientSky`／`unity_SHA*`，而那两支图不读 ⇒ **写了而到不了** |
| `Docs/ERROR_LOG.md:17182` | `OK_MATERIAL_BINDING_AUDIT` 的 `_ambientshadowG`／`_LightColor0`／`_ShadowColor` 在查找**之後**被覆写 ⇒ 对「哪一个拼法赢」是瞎的 |
| `Docs/ERROR_LOG.md:17398` | 其餘描边绑 `_LineColorG`，而它是**算出来**的（今天 `KKRuntimeSharedMaterial.cpp:397`） |
| `Docs/ERROR_LOG.md:9936`／`:9938` | `_ambientshadowG` 的 alpha 在皮肤是 0、其餘是 1 |
| `Docs/ERROR_LOG.md:14559` | 无阴影画风（`a4f2c5fd1`，有文件）同时把 alpha 设 1、`_ShadowColor` 设白（今天 `:392`） |
| `Docs/CARD_READER_DEVELOPMENT.md:384-389` | `_linewidthG`／`_LineWidthS` 进 `OKRuntimeOutlineLayout`，`OK_OUTLINE_DUMP=1` 读得回来 |
| 计划文档 `:17237` | `__OK_ShadowStrength=0.8`、`_ambientshadowG.a=0.218`、KKUTS forward 的 uniform 表裡**没有** `_ShadowColor` |

⇒ 这一则不重复以上任何一笔；下面是那张完整的表。

### 1. 第一个结构性读数 —— 它决定第④欄能答什麼

**`KKUTSBindings.inl` 按构造分不开「全域」与「材质」**：Unity 把没有具名 cbuffer 的全域**一起折进 cb0**。
141 列 uniform 的分布是 **cb0 125／cb1 1／cb2 9／cb3 1／cb4 1／cb5 4**，而
`_LightColor0`（cb0 off=32）、`_linewidthG`（856）、`_ambientshadowG`（864）、`_LineColorG`（896）、
`_GI_Intensity`（1672）**全部在 cb0**，和材质属性混在一起；只有 cb1..cb5 那 16 列是 Unity 自己的
per-view／per-draw 区块（`_WorldSpaceCameraPos`／`_WorldSpaceLightPos0`＋7 个 SH＋
`unity_OcclusionMaskSelector`／`unity_ObjectToWorld`／`unity_MatrixV`／4 个 `unity_ProbeVolume*`）。

⇒ **第④欄答的是「宣告了」，不是「宣告成全域」** —— 那个分界住在 **setter 那一侧**（B 线那一半），
**不可以从 cb 索引推**。照「一个索引的数值也是一个要读宣告的东西」。
（顺带：`_RampGx` 在这张表裡是**贴图槽**（`:171` slot 24、sampler `-1` ＝借槽），不是 uniform 列；
uniform 列裡有的是 `_RampGx_ST`（`:97`）。所以下面「absent」那一欄的 `_RampGx` 与帐上
`:171` 那一笔不矛盾 —— 两者说的是两种列。）

### 2. 我方这一侧：全域怎麼进到 KKUTS（整条包装链，逐跳）

消费端只有一处：`OKPrepareRuntimeSharedMaterialBinding`（`KKRuntimeSharedMaterial.cpp:313`）的
uniform 回圈（`:375-406`）。全域有**三条**互不相同的通道，而它们的优先序是写死的（後面的赢）：

| 通道 | 落点 | 范围 | 读卡器那条路上有什麼 |
|---|---|---|---|
| (A) 按名字写死的赋值 | `:381-400`，14 处 | 逐名、所有家族共用 | **生效**（见下表） |
| (B) `Scene.Uniforms`（`TMap<FName,FLinearColor>`） | `:401`（只对 `unity_*`）、`:376`（probe 矩阵列）、`:431`（SHB/SHC，且要 `UsesVertexAmbient`） | 只有 `unity_` 前缀 | 只有 `unity_SHAr/g/b` 三个 |
| (C) `Scene.Globals`（`TMap<FName,FLinearColor>`，`:403`，`Convert(…,U.Gamma)`） | 宿主的 `Shader.SetGlobal*` 对应物 | 任意名字 | **空的** |

(C) 空是**读到的**，不是推的：`FKKRuntimeMaterialScene::Globals` 的 doc 逐字写着
「Empty for cards.」（`KKRuntimeSharedMaterial.h:9-11`），而全树写 `Actor->StudioShaderGlobals` 的
**只有两处、都在 `Plugins/OKStudio`**（`OKSceneActor.cpp:541`／`:3060`）；读卡器那一行
（`KKPreviewRuntimeMaterials.inl:189`）把它原样接进 `Scene.Globals`，所以读卡器开卡时它是空 map。
⇒ **`FOKScenePost::ShaderGlobals()`（`OKSceneDocument.cpp:2383-2391`）在读卡器这条路上按构造不生效**，
它的四条公式（`_ambientshadowG` ＝ `(AmbientShadow.rgb, 1−AmbientShadowG)`、
`_LineColorG` ＝ `(.5,.5,.5,1−LineColorG)`、`_linewidthG` ＝ `(LineWidthG,0,0,0)`、
`_KanoVerShift` ＝ `ShaderType==0?0:1`）只在 OK Studio 那一侧产生值 —— 列在这裡是为了把那一欄填满，
**而 D1 的那 12 张不走它**。

逐 uniform 的四欄（① 绑定表的拼法／② 谁写的／③ 值怎麼来的／④ KKUTS 宣告不宣告）：

| ① 名字 | ② 写入者（整条链） | ③ 值怎麼来的 | ④ KKUTS 宣告 |
|---|---|---|---|
| `_LightColor0` | `:381` `V=Scene.Light` ← 预设 `FLinearColor::White`（`KKRuntimeSharedMaterial.h:8`）；读卡器那条路**没有任何一处写它**（全树 `.Light=` 只有 `OKSceneActor.cpp:1002`，Studio） | 常数（白） | **宣告** cb0 off=32 |
| `_WorldSpaceLightPos0` | `:382` ← `Scene.LightDirectionUnity`，预设 `(0, .6427876, .7660446)`（同上，40°）；读卡器不覆写 | 常数（**算式**：`−Forward·cos40 + Up·sin40` 的 Unity 对应值，帐上 264-15 已读回世界空间） | **宣告** cb2 off=0 |
| `_ambientshadowG` | `:388` ← `Scene.Ambient`，**由 `OKApplyCharacterMakerLighting`（`KKRuntimeDisplayProfile.cpp:18`）写成 `(0.019, 0.027, 0.039, 0)`**；呼叫链：`KKPreviewRuntimeMaterials.inl:189` 与 `KKPreviewActor.cpp:6930`（後者 `bStudioCompare` 时跳过） | rgb 常数（捏人 trilight，`ChaShader.ChangeAmbientShaodwColor`）；**alpha 是算出来的**：`StudioShadowGlobals?_ShadowDepth:1−_ShadowDepth`，而 `OKApplyCharacterMakerLighting` 把 `StudioShadowGlobals=false`（`:20`）⇒ 取 `1−_ShadowDepth`；再被 `!EnableShadows ⇒ A=1` 覆盖（非 KoikanoSkin） | **宣告** cb0 off=864 |
| `_linewidthG` | `:396` | 读卡（`P.Values["_LineWidth"]`） | **宣告** cb0 off=856（dim 1） |
| `_LineColorG` | `:397` | **算出来**：`(.5,.5,.5,1−_LineDepth)`，`_LineDepth` 读卡 | **宣告** cb0 off=896 |
| `unity_SHAr`／`SHAg`／`SHAb` | `:401`（`unity_` ⇒ 查 `Scene.Uniforms`）← `KKRuntimeDisplayProfile.cpp:27-29`，**无条件**写 | 常数表（9+9+3 个字面量，`:23-25`）＋**算式** `Pack(C)=(C[3],C[1],C[2],C[0]−C[6])`；来源注解指 `Saved/ShaderDxbc/runtime_maker_lighting.txt`（**那个档三棵树都不存在**，帐上已记） | **宣告** cb2 off=608/624/640 |
| `unity_OcclusionMaskSelector` | `:399` | 常数 `(1,0,0,0)` | **宣告** cb2 off=720 |
| `unity_AmbientSky` | `:400` ← `Scene.Ambient` | 同 `_ambientshadowG` 的 rgb | **absent** ⇒ 这条路在 KKUTS 上是 no-op |
| `unity_WorldTransformParams` | `:400` | 常数 `(0,0,0,1)` | **absent** |
| `unity_SpecCube0_HDR`／`SpecCube1_HDR` | `:400` | 常数 `(1,1,0,1)` | **absent** |
| `_ShadowColor` | `:391`（读卡值，非 KoikanoSkin）＋`:392`（`!EnableShadows ⇒ 白`） | 读卡／常数白 | **absent**（帐上 `:17237` 已记） |
| `_KanoVerShift` | `:398` | 读卡（`_VerticalShift`） | **absent** |
| `__OK_OutlineWidth`／`__OK_OutlineSkinWidth` | `:394`／`:395` | 读卡＋**算式**（`_LineWidth × _LineWidthS × _OutlineAdjust/3`） | **absent**（它们是**我们自己**加的描边参数，走 `OKRuntimeOutlineLayout`） |
| `__OK_ShadowStrength` | **不经这条路**：`KKPreviewActor.cpp:12674` 直接 `SetScalarParameterValue` 到 MID | 设定（`ToonShadowStrength`，预设 0）× `bCharacterDisplayShadows` | **absent**（我们自己的图参数，不是 Unity 全域） |
| `unity_ProbeVolumeParams`／`SizeInv`／`Min` | `:401`（`Scene.Uniforms`，读卡器**没有**加）⇒ 取 layout 预设 | 预设 | **宣告** cb5 |
| `unity_ProbeVolumeWorldToObject` | `:376` 特例（逐列 `_Row%d`，`Scene.Uniforms` 没有 ⇒ 单位矩阵） | 单位矩阵 | **宣告** cb5 off=16（Rows=4） |
| `unity_ObjectToWorld`／`unity_MatrixV` | **跳过**（`Automatic(U)`：`Rows!=0`，`:93`／`:377`）⇒ 由材质图自己从 UE 的 view 取 | 引擎 | **宣告** cb3／cb4（Rows=4） |
| `_WorldSpaceCameraPos` | **跳过**（`Automatic` 具名，`:93`） | 引擎 | **宣告** cb1 off=64 |
| `unity_SHBr`／`SHBg`／`SHBb`／`SHC` | **两条路都不给值**：① `:401`（`unity_` ⇒ 查 `Scene.Uniforms`）查不到 —— `OKApplyCharacterMakerLighting` **只写 SHA 三个**（`KKRuntimeDisplayProfile.cpp:27-29`，注解逐字「main_skin has no SHB/SHC」）；② `:431` 那条另外的补写对 KKUTS **按构造不跑** —— `OKRuntimeSharedMaterialUsesVertexAmbient`（`KKRuntimeVertexAmbient.cpp:20-27`）只含 Koikano 那一族（13、17–22、24、25、27–34），**而 KKUTS=63** | 取 layout 预设 **0** | **宣告** cb2 off=656/672/688/704 ⇒ **这就是缺口** |

### 3. 三个分母

- **我方送出的全域（KKUTS 这一支实际会落值的）＝ 12**：
  `_LightColor0`、`_WorldSpaceLightPos0`、`_ambientshadowG`、`_linewidthG`、`_LineColorG`、
  `unity_SHAr/g/b`、`unity_OcclusionMaskSelector`、`unity_ProbeVolume{Params,SizeInv,Min}`（取预设）。
  另有 **3** 由材质图自取（`unity_ObjectToWorld`、`unity_MatrixV`、`_WorldSpaceCameraPos`）、
  **1** 取单位矩阵（`unity_ProbeVolumeWorldToObject`）。
  而我方按名字写死、**而 KKUTS 不宣告**的有 **8** 个（`unity_AmbientSky`、`unity_WorldTransformParams`、
  `unity_SpecCube0_HDR`、`unity_SpecCube1_HDR`、`_ShadowColor`、`_KanoVerShift`、
  `__OK_OutlineWidth`、`__OK_OutlineSkinWidth`）⇒ 在这一支上**按构造是 no-op**（它们是别的家族的）。
- **KKUTS 宣告的全域族 ＝ 20**（逐个列出，依 cb／offset）：
  cb0 `_LightColor0`(32)、`_linewidthG`(856)、`_ambientshadowG`(864)、`_LineColorG`(896)；
  cb1 `_WorldSpaceCameraPos`(64)；
  cb2 `_WorldSpaceLightPos0`(0)、`unity_SHAr`(608)、`unity_SHAg`(624)、`unity_SHAb`(640)、
  `unity_SHBr`(656)、`unity_SHBg`(672)、`unity_SHBb`(688)、`unity_SHC`(704)、
  `unity_OcclusionMaskSelector`(720)；cb3 `unity_ObjectToWorld`(0)；cb4 `unity_MatrixV`(144)；
  cb5 `unity_ProbeVolumeParams`(0)、`unity_ProbeVolumeWorldToObject`(16)、
  `unity_ProbeVolumeSizeInv`(80)、`unity_ProbeVolumeMin`(96)。
  （筛法：`unity_`／`glstate_` 前缀、`_WorldSpace*`、`_LightColor0`，加帐上已具名的 Koikatsu `*G`
  三个；**`_FaceShadowG`／`_FaceNormalG` 不算** —— 它们是卡片的 `_FaceShadow`／`_FaceNormal`
  在 `:365` 被改名过去的材质值，照「一个名字的切法本身就是一个未经量测的假设」。）
- **它宣告而我方没送 ＝ 4**：`unity_SHBr`、`unity_SHBg`、`unity_SHBb`、`unity_SHC`
  （取 layout 预设，而那是 0）。**那一欄就是缺口**，而它**按构造**如此、不是一次组态意外：
  那张 SH 表是**为 `main_skin` 写的**（它只有 L0/L1），而 **KKUTS 比它多宣告这四列**
  ⇒ 照「一个成分的来源是为另一个家族写的」，这个缺口跟着「读卡器的捏人光只有一份」那一列走。
  ⇒ 形状上它合 D1（L2 带是低频、近乎均匀），而**方向不登记**：这一则是纯读，
  原作那一侧那四个的值是多少**由 B 线的 `Shader.SetGlobal*` 枚举答**，没有它这四个只能写成
  「我方是 0，而对面是多少未读」。而帐上 `:14026` 的 `Forge*` 不读 SH 是**另一个家族**，
  对 KKUTS 什麼都没说。

### 4. 大小写政策（两种比法，两个问题，两个都记）

- **我方的全域通道是 `TMap<FName,FLinearColor>`**（`Scene.Globals`／`Scene.Uniforms`，
  `KKRuntimeSharedMaterial.h:8-11`）⇒ `FName` 查找**不分大小写** ⇒ 一个全域不管用什麼拼法送，
  只要字母相同就绑得上那一列。这一句描述的是**我方实际送了什麼**。
- **原作那一侧 shader 的读是分大小写的** ⇒ 「那支程式会不会读到它」要用分大小写比。
- 而**材质值那条路和全域这条路政策相反**：`Values` 是刻意**分大小写**的
  （`:319-320` 的 `FCaseSensitiveKeys`，注解写明它是为了挡 `_shadowcolor`），
  **而它的上游 `FJsonObject::Values` 不分大小写、会摺叠**（`:325-328` 的注解逐字写着这一层，
  并有 `OK_MATERIAL_KEY_FOLD` 量它、缺计数印 `?` 不印 0）。
  ⇒ 照「一个值要经过两个容器，而两个容器的大小写政策相反」：**全域走 `FName`（不分），
  材质走 JSON（不分）→`Values`（分）**，两条路不可混谈。
- **可疑列的分母：这张表自己的 141 个名字里，只差大小写的配对 ＝ 0**
  （活性：同一支腳本从同一个档解出 141 列 ⇒ 那个 0 是量到的）。
  ⇒ 全域这一欄**没有**「两个拼法撞在一起」的列；而**两侧**的配对数要等 B 线那张表才算得出来。

### 5. 活性与范围

- 每一个「absent」旁边的非零总数：**同一支腳本从 `KKUTSBindings.inl` 解出 141 列 uniform**
  （cb0 125／cb1 1／cb2 9／cb3 1／cb4 1／cb5 4，矩阵列 3），
  而 `_RampG`／`_RampGx`／`__OK_ShadowStrength`／`_ShadowColor`／`unity_AmbientSky`／
  `unity_WorldTransformParams`／`unity_SpecCube0_HDR`／`glstate_lightmodel_ambient`／
  `_LineWidthS`／`_KanoVerShift`／`_Time` 一个都不在那 141 裡
  ⇒ 那几个 absent 是量到的，不是「我掃的范围不对」。
- 这个档在树上有三份（`Plugins/KKRuntimePose/.../SharedShaders/` 这一份是被建置的，
  另两份在 `Saved/Crowd/RuntimeMaterialBakeHost/` 与 `Saved/Interaction/FreeTalk01Host/` 底下）
  —— 上面的数字取自**被建置的那一份**。照「逐指令比要比实际被跑的那一份」：
  读卡器实际载入的是 `StreetDisplay27/M_KKUTS.uasset` 的 Custom 节点，而**它和 `.inl` 差 30 行**
  （帐上已记，28 行取样器改名）⇒ 本则只主张 `.inl` 的宣告，不主张那个资产的。
- **范围**：只读。没有改任何档、没有建置、没有占 slot、没有跑游戏。
  不含来源那一侧的 `Shader.SetGlobal*` 枚举（**B 线**），也不含那 4 个 SH 缺口的方向。

### 6. 那三个分母的对帐（四类相加 ＝ 20），以及那 4 列是哪一种「没送」

上一节的 `12` 与 `4` **加不起来**（`12 + 4 = 16 ≠ 20`）—— 缺的那一行在这裡。
分类的鍵是**那个值由哪一行程式决定**（不是由它的名字），四类互斥：

| 类别 | 由哪一行决定 | 个数 | 成员 | 值是「读数」还是「宣告的预设」 |
|---|---|---|---|---|
| (a) 我方落值 | `:405`（回圈写进 MID），值由 `:381-403` 给 | **12** | `_LightColor0`、`_WorldSpaceLightPos0`、`_ambientshadowG`、`_linewidthG`、`_LineColorG`、`unity_SHAr/g/b`、`unity_OcclusionMaskSelector`、`unity_ProbeVolume{Params,SizeInv,Min}` | 前 8 个是**写死的常数或读卡算出来的**（见上节③欄）；`unity_ProbeVolume{Params,SizeInv,Min}` 三个**是 layout 预设**（`Scene.Uniforms` 没有它们 ⇒ `:401` 查不到） |
| (b) 跳过，由材质图自己从 UE 的 view 取 | `Automatic(U)`（`:93`／`:377`） | **3** | `_WorldSpaceCameraPos`（具名）、`unity_ObjectToWorld`、`unity_MatrixV`（`Rows=4`） | — （UE 自己填，不经我方的值） |
| (c) `:376` 特例，逐列 `_Row%d` 取单位矩阵 | `:376` | **1** | `unity_ProbeVolumeWorldToObject`（`Rows=4`） | 单位矩阵（程式写死的 `(&V.R)[Row]=1`） |
| (d) 没有任何通道给值 ⇒ 取 `U.Default` | `:377` `V=U.Default`，再由 `:405` 写出 | **4** | `unity_SHBr`、`unity_SHBg`、`unity_SHBb`、`unity_SHC` | **宣告的预设** |
| | | **20** | | |

**`12 + 3 + 1 + 4 = 20`** ✓，而 `20` 是另一种方法数出来的（第 3 节那张按 cb／offset 逐个列出的清单，
来自腳本解析那 141 列 uniform 的筛选），不是把这四类加起来得到的。

**那 4 列是哪一种「没送」**：是**「我方明写送 0」**，不是「UE 自己会填」。
依据两笔：① 那四个名字在这个档的**属性预设表裡 0 筆**（活性：同一支腳本从同一个档数到 **160** 筆属性
预设列）⇒ `U.Default` 保持 `FLinearColor::Black` ＝ 0；② `:405` **无条件**把 `V` 写进 MID
（`B.Vectors.Add` ＋ `__A` 那个 scalar）⇒ 那个 0 真的被送出去，不是留空让 UE 补。
⇒ 所以这一欄的正确说法是「**我方送 0**」—— 而它是不是缺口由下一段决定，不由这个 0 决定。

**而那一问不必等 B 线，它两轮前就答掉了（协调者接起来的）**：这条路被
`_GI_Intensity` 乘成 0 ⇒ 那 4 列在两侧都不进画面。三笔，分层标著：
- **宣告**（读碼）：`_GI_Intensity` 的 uniform 列在 `:128`（cb0 off=1672、dim 1），
  属性预设列在 `:281` `{… ,3,false,FLinearColor(0,0,1,0),""}`，版面 R=预设／G=最小／B=最大
  ⇒ `Range(0,1)`、**预设 0**；而 12-04 那一笔判它「**和原作一样**」（原作 shader 自己宣告的预设）
  —— 那一句是**读碼加推**，不是 GPU 读回。
- **闸是量到的**（12-04，B 线）：毒化 `SHAr.w`／`SHBr.z` ⇒ 画面逐位元不变；把 `_GI_Intensity` 设 1
  ⇒ **两个毒化都把身体染红** ⇒ SH 那条路是通的、**被乘成 0**（正控成功，所以那不是「量不到」）。
- **B 线 264-73** 的全域逐项状态也写「SH：`_GI_Intensity=0`，带正控，按构造不是成分」。
⇒ **那 4 列关掉**：它们不是 D1 的成分，而关掉它们的不是「两侧的值相同」（对面的 SHB/SHC 一般非零），
**是那个乘成 0 的闸在两侧都是 0**。照「一个量是不是成分之前，把它那条路上的每一个乘数也读出来」。
⇒ 而上一节那句「对面那四个的值未读、要等 B 线」**撤回**：分寸对（不拿单侧的缺口推方向），
**而那个等待是多餘的** —— 那笔读数两轮前就在另一条线的输出裡。
照「两条线各自握着一个结论的一半，接起来是协调者的工作」：**排一个等待之前先搜那个题目**。

## 2026-12-11 R14 第 (4) 项（ME `manifest.xml` 的 `DefaultValue`）：一半已经落了，另一半量到了 17 处

### 落了的那一半：身体／脸的皮肤 shader 切换，20/20

`me_shader_xml_defaults` + `apply_me_shader_xml_defaults` 已经在（读 `<Property … DefaultValue>`，
Float／Color 两种套上去，Texture／Keyword 不建模而计进第三栏），录进卡内走
`tree_answers::record("me-shader-defaults")`，而没录到那一份的旧卡**照旧开**（不是缺口）。
呼叫点只有一个：`accessories.rs:1220` 的 `apply_me_body_xml_defaults`，在身体／脸那一次切换之后。

12 张 KK 卡（`F:\Koikatsu\Koikatsu1\Koikatu`，`--posed-objs`，每张 EXIT=0）：
24 个询问点里 **20 个 `supported=true` 且 `written=93`、`not_modelled=0`**，
c07／c08 的 4 个是 `want=-`（卡没点名那两个材质的 ME shader，**按构造不在域里**）⇒ 那一半 **20/20**。

### 没落的那一半：`apply_me_shader` 每一次成功切换都该套，而 **49 次切换里 17 次没有**

仪器本来就在（`accessories.rs:965`，**每一次** ME 换 shader 都印一行），所以这是读数不是推论：

| | 次数 |
|---|---:|
| `me shader switch` 行（12 张卡） | **49** |
| 其中 `registered=true`（真的换成了那个名字） | **38** |
| 其中有 `me xml defaults` 跟在后面 | **20** |
| **其中没有** | **17** |

（20 ＋ 17 ＝ 37，比 38 少 1：`(card, material)` 这把尺上有一个材质被切了两次而只有一行预设，
**这是尺的粗糙，不是少掉一笔**，照实记。）

没套到的那 17 次按材质（分母是 12 张卡）：

| 材质 | 次数 | 卡 |
|---|---:|---|
| `cf_m_eyeline_kage` | 5 | c01 c02 c06 c10 c12 |
| `cf_m_sirome_00`（`xukmi/MainAlphaPlus`） | 4 | c07 |
| `cf_m_hitomi_00`（`KKUTSeye`） | 4 | c12 |
| `cf_m_eyeline_00_up`（`KKUSS`／`KKUTSeyew`） | 2 | c03 c12 |
| `cf_m_tang`（`KKUTS`） | 1 | c12 |
| `cf_m_shoes_baseball`（`KKUSS`） | 1 | c12 |

⇒ **影响面不是 0**。c07 正好是「身体／脸没点名、眼白切了 4 次」的那张 ⇒ 两个族群互不包含，
不能拿身体那一半的 20/20 推这一半。

**而这 17 笔不是一族，分母是 13 + 2 + 1 + 1**（2026-12-11 两次修正：原本写「全在眼睛那一族」，
和上表自己对不上 —— 舌与鞋不是眼睛族；而 B 线 264-150 又更正了 2 笔的归类，见下表）：

| 子族 | 笔数 | 为什么 |
|---|---:|---|
| 真的有 ME XML 预设而没套 | **13** | 其中 c07 的 `sirome_00` 4 笔因两臂都坏帧**未量** |
| **没有预设可套** | **2** | c06 kage 切到 `Shader Forge/main_alpha`、c03 `eyeline_00_up` 切到 `KKUSS`，**两者根本没有 ME XML 注册** ⇒ 原作也没有东西可写 ⇒ **不是「漏套」** |
| `cf_m_tang`（舌）潜伏 | **1** | 闭嘴正面取景量不到 |
| `cf_m_shoes_baseball`（鞋）排除 | **1** | B 线 264-144：c12 的 KKUSS 参考载不进，两侧不可比 |

下面这张旧表是**切换次数**的分布（不是「漏套」的分母），留着当来源：

| 子族 | 笔数 | 为什么不能一起裁 |
|---|---:|---|
| 眼睛族（`eyeline_kage`／`sirome_00`／`hitomi_00`／`eyeline_00_up`） | **15** | 同形状、同取景，B 线那张图裁的是这一族 |
| `cf_m_tang`（舌） | **1** | 属已同意维持**潜伏**的那条（`head/o_tang/_NormalMap` y=−0.568、11 张卡，`ForgeItemBindings.inl:35/76/88` 真的采样它）：触发是**张嘴或另一个取景**，闭嘴正面图上恒为 0 |
| `cf_m_shoes_baseball`（鞋） | **1** | B 线 264-144 的**排除项**（c12 的 KKUSS 参考载不进，两侧不可比） |

### 裁决（2026-12-11，B 线 264-150 / `3d58311ce`）：**这一刀不落**，而且不是暂缓

量测臂 `OK_ME_SWITCH_XML_DEFAULTS=1`（**预设关**，跟 R28 同一个形状：量得到、不生效）。
臂真的有写：eyeline_kage c01/c02/c10 `moved=92`、c12 `eyeline_00_up`／kage 76、hitomi 77，
c07 sirome 只动 `_Cutoff=0.1`。画面（abs-diff >9 的像素、读卡器、KK 安装、outfit 0、`head` 取景，
两臂只差那一个环境变数，参考 `KKShotCoord12` head graded）：

| 卡 | 动了几个像素 | \|off−ref\| → \|on−ref\| |
|---|---:|---|
| c01 | 11 px | 29.1 → **44.4** |
| c02 | 15 px | 37.0 → **41.4** |
| c12 | 2 px | 0.0 → **11.2** |
| c10 | 0 px | — |
| c03（控制，臂对它什么都不写） | 0 px | — |
| c07 | 两臂都坏帧 ⇒ 未量 |

两层结论，第二层比第一层重要：
1. **量级上看不见**：每张 ≤15 px / 1.6M；
2. **方向一致，而且这是第二次**：画面有动的三张**全部离原作更远，没有一张更近**；
   配上身体那一半「套上后脸在 6/6 张上离参考更远」⇒ **合起来 9/9 往远离原作，0 往更近**。

⇒ 这把这一项整条**翻转**了：不是「我们缺一个功能」，而是
**mod 宣告的预设值不是原作画出来的东西**。照使用者的判准（有帮助就做、没帮助就不做），
**不落**，而这是量过之后的决定，不是等图。

**它只对「像原作」这个判准成立。**判准若改成「忠实于 mod 的宣告」，这一刀的答案会翻过来
—— 这两个判准在这里**已经分叉两次**（身体那一半 6/6、眼睛这一半 3/3），别让后人以为是同一件事。

**还开着、标著不追**：76–92 个键被写进去而画面几乎不动，B 线的推论是
「读卡器给这些部件的材质大多不读这些键」，而**它自己标明 recipe 没核**
⇒ 要用这句得去核 recipe 的参数表；在那之前它是推论，不能当成「所以这些键没用」。

### 落刀之前写下的那一段（保留，它是裁决的前半）

身体那一半的注解已经记着：套上去之后**脸在 6/6 张上离参考更远**（`_1st_ShadeColor` 0.75→0.85），
而光、LUT、`_ambientshadowG` 都排掉之后没有别的成分 —— 也就是「忠于原作」与「更像参考」在这里
**已经分叉过一次**。眼睛那一族是同一个形状，而方向要一张图才知道
⇒ 照第 (1) 项的处理：**读数在这里，图归 B 线**，落刀等图。
闸门照 R14 写的那一个：拿一张今天的 OK 卡，改完之后还是开得了。
（**那张图已经回来了，答案是不落** —— 见上一节；这一段留着，因为它写的「方向要一张图才知道」
正是那次裁决成立的理由：方向不是预设的，是量到的。）

### 顺带一条量测法的坑（自己踩到的）

把 CLI 的 stderr 用 `Out-File` 存下来时，PowerShell **按主控台宽度折行**，于是
`want=(\S+) … became=(.*)` 这个 regex 数到 **0 行** —— 而 0 看起来和「真的没有切换」一模一样。
照「量测的解析失败绝对不能产生一个通过的值」：先把续行接回去（只有 `^ok-extract:` 开头的是新行）、
再和 `Select-String -SimpleMatch` 数到的 **49** 对账，对不上就是解析坏了。
第二个坑：`want=Shader Forge/main_alpha` 的**名字里有空白** ⇒ `(\S+)` 漏掉 1 笔（49→48），
也是靠那个对账抓到的。

## 2026-12-11 R14 第 (2) 项：库的缺口，逐个艺品说清哪一样不在（三把尺并排）

量的是这棵树的 `Content/IndependentResources/base_v1`（只读）与那个 KKS 安装
`D:\KoikatuSunshinezz\mods`（只读）。**没有重建索引**。

### 一、`missing.txt` 整份只有 4 行，而它量的是 gamefs 纪录那一样

| 次数 | archive（这个安装里**档案都在**） | bundle | `converted.tsv` 有几列 |
|---:|---|---|---:|
| 1 | `…kk_materialeditor/[xukmi][kk] vanilla plus v1.7.2.zipmod` | `chara/xukmi/shaders/vanillaplus.unity3d` | **0** |
| 1 | `…kk_materialeditor/[xukmi][kks] vanilla plus v1.7.2.zipmod` | 同上 | **0** |
| 18 | `…modpack/nep/[nep] hibari stuff v1.0.zipmod` | `chara/hibari/hibari.unity3d` | **0** |
| 2 | `…modpack/nep/[nep] klee stuff v1.0.zipmod` | `chara/klee/klee.unity3d` | **0** |

而「vanilla plus」在 `converted.tsv` 里**有 9 列**，键是
`…modpack - exclusive kks/xukmi/[xukmi][kks] vanilla plus v1.7.2.zipmod|chara/xukmi/shaders/vanillaplus.unity3d`
（同一个 bundle 路径，只是 archive 路径不同）
⇒ **同名 bundle 在另一个 archive 路径下已经转过**（就是「3 个同名档在别的路径已转过」那一类）
⇒ 对这两个 xukmi：缺的是**这条 `archive|bundle` 键上的 gamefs 纪录**，不是内容。
照「shader 包按设计没有模型列」，这里 `converted.tsv` 的 0 **按构造不是读数**；
而 hibari／klee 各 7 MB 的角色 mod，0 列就是**真的没有模型**（18 次与 2 次问询都落空）。
⇒ **补它的成本**：这 4 条都是「把那个 archive 转进库」，而 xukmi 那两条只要 gamefs 纪录
（它的内容已经在库里，另一个键下）。

### 二、KK 代 uncensor：**4 个 archive，三把尺全读 0**

这个安装的 22 个 uncensor zipmod 里，**4 个在 `converted.tsv` 一列都没有**，而它们各自的
KKS 双胞胎都有列：

| KK 代 archive（0 列） | KKS 双胞胎（列数） |
|---|---:|
| `kk_uncensorselector/kk_uncensorselector base.zipmod` | `kks_…_base.zipmod` **9** |
| `kk_uncensorselector/[kk][female]ev_musclebody.zipmod` | `[kks][female]ev_musclebody.zipmod` **38** |
| `kk_uncensorselector/[sac] uncensor selector pack v0.9.2.zipmod` | 同名 KKS 那份 **126** |
| `kk_uncensorselector/[deathweasel] color matching balls v1.0.zipmod` | 同名 KKS 那份 **1** |

三把尺逐个：**`converted.tsv` 0 列**（读数）／**`missing.txt` 一行都没点名它们**
（⇒ 没有任何一次读取失败过：问询在 guid／bundle 路径那一层就被双胞胎答掉了）／
**`models/` 没有它们自己的产物**（0 列的推论，未逐档列举，标著）。
⇒ 这正是「每一把『缺』的尺都读 0」被量到的那个样子。

### 三、而「加一栏 `<game>`」只解得开 3 个里的 3 个，解不开 SAC 那一对

逐字读那四对的 manifest（guid／`<game>`／bundle 路径）：

| 对 | guid | `<game>` | bundle 路径 |
|---|---|---|---|
| UncensorSelector base | **同**（`KK_UncensorSelector.Base`） | 未读 | **同**（`chara/oo_base.unity3d`） |
| EV_MuscleBody | **同**（`ucs.evaan_musclebody`） | `Koikatsu` ／ `Koikatsu Sunshine` | 重叠（KKS 那份另外多带 `chad_clothes` 等） |
| DeathWeasel balls | **同**（`balls.color_match`） | `Koikatsu` ／ `Koikatsu Sunshine` | **同**（`chara/balls_color_match.unity3d`） |
| **SAC ucspack** | **同**（`SAC.ucspack`） | **两份都写 `Koikatsu,Koikatsu Sunshine`** | **同** |

⇒ 对前三对，**`<game>` 是唯一区分它们的东西**（guid 与 bundle 路径逐字相同）
—— 和第 (3) 项加到 ME 那条路上的正是同一维；
⇒ **而 SAC 那一对连 `<game>` 都分不开**（两份都宣告两代，只差资料夹名）
⇒ 「索引加一栏 `<game>`」这个修法**按构造解不开它**。
这一句一定要留着，否则下一个人会以为加完那一栏这一族就收干净了。

**而「解不开」是哪一种，一定要讲准**（2026-12-11 改写；原本写成「那一对要别的键
（archive 路径本身）」，那句照字面看像是在「按宣告判、不要按路径判」那条原则上
开一个「遇到难的就回去看路径」的后门 —— 而那条原则正是这一族从 67 → 5 → 2+2 靠的那一刀）：

- **宣告在它能区分的地方仍然是对的尺**：base／MuscleBody／balls 三对就是 `<game>` 分开的；
- **SAC 那一对是宣告「真的分不开」，不是宣告「判错了」** —— 两份都写
  `Koikatsu,Koikatsu Sunshine`，所以它们**按自己的宣告就是同样适用于两代**。
  不是尺坏了，是**被量的东西本身没有那个区别**；
- 所以要补的**不是改用路径当判准**，而是**索引的键要能同时容纳两份**：
  键做成每个 `(archive, bundle)` 唯一，两代的副本就各自存在、不互相盖 ——
  archive 在这里是**身分的一部分**，不是用来推断世代的线索。

一句话：**宣告判得了的归宣告；宣告判不了的，不要改用路径去猜，要让键容得下两份。**

## 2026-12-11 R14 第 (1) 项的 ①：回退呼叫点按符号逐个，带各自那个 0 的理由

「缺 mod 时的 resolve 回退」要的是 **(b) 这一侧**：卡点名一个 mod、那个 mod 不在、
原作写 99999999 而我们留着同号的原版列。按符号列（不按行号，行号两棵树与两天都会漂）：

### 已经照原作做、而且三种结果都印得出来（不是开着的回退点）

- **`catalog_textures::catalog_texture_rows_in`** —— 唯一那条「附上同号列」的路
  （`rows.extend([mod_catalog.get(cat,id), vanilla.get(cat,id)])`），而它**只在
  `face_texture::absent_mod_takes_the_id_off` 回 false 时才走到**；回 true 就
  `ResolvedRow::TakenOff` 提早 return，并且经 `outfit_gaps::report_missing_mod_part` ／
  `report_missing_mod_texture` **报给使用者看得到的那份清单**。三种结果各有一行
  （装了而列里没那一列／没装而取下／没装而不取下）。
  入口：`load_catalog_png`、`_ab`、`_allow0`，以及 **`load_catalog_display_texture`**。
- **`load_catalog_display_texture`** —— 12-04 写的「它的 miss 路一行 log 都没有 ⇒
  『423/424/401 没有 miss』不是读数」**现在过时了**：它三个落空分支各有一次
  `note_catalog_miss`，`why=` 逐个不同（没有任何一列／第一列的贴图栏是空的、
  `ChangeTexture(null)` 才是权威／有列但 bundle 解不开）⇒ 那三种沉默现在分得开。
- **`extract.rs` 的身体乳首那一格**、**`list.rs`**、**`oklib.rs`** 的呼叫点：同一个谓词。

### 开着、而且是**刻意**开着的一个

- **`head_body::resolve_head_detail_texture`** —— 谓词问了、也印了
  （「原作这里是 99999999、它的贴图是 null；我们留着 prefab 自己的（**尚未改**）」），
  **画法没动**。理由记在原处：改成透明之后**12 张里有 8 张的部件数变了，而没有一张图解释得了**
  ⇒ 等 B 线那张图。这一格的 0 是「**刀还没落**」，不是「落了而没有影响」。

### 开着、而**按构造是忠实的**（0 的理由不是「没发生」）

- **`accessories::select_card_clothes`** 的 `mod_catalog.get(cat,slot) → vanilla.get(cat,slot)`
  —— 它**挂在 `guid.is_empty()` 底下**：只有「卡根本没点名任何 mod、那就是一个原版 id」
  才会走到，而那正是 Sideloader 的作法 ⇒ **不是缺 mod 的回退**。
  （卡点名了而 mod 不在那一支走 `lookup_entry`，`.filter(|e| … e.category_no == cat)` 把
  跨类别的答案丢掉 —— 那一支**还没有自己的读数**，标著。）
- **`accessories::select_card_top_subparts`** 的 `find(sid) → vanilla.get(cat,default) → vanilla.get(cat,0)`
  —— 这三级是**原作自己的**（`ChaControl.ChangeClothesTopPartsAsync` →
  `LoadCharaFbxDataNoAsync`，sailor `{0,0,1}`／jacket `{0,1,1}` 再到 0）
  ⇒ 跟着它才是忠实；C071 的反例是我们**少画**（原作画预设衬衫、我们把部件丢了）。

### 开着、未定性（要量，别先猜）

- **`clothes_texture::build_clothes_patterns`** 的 `vanilla.get(430,id) → mod_catalog.get(430,id)`
  （衣服图样）与 **`clothes_texture::studio_pattern_png`** 的 `vanilla.get(430,id)?`；
- **`extract::extract_session_from_info`** 里配件那一行
  `mod_catalog.get(a.type_id, a.id) … map(accessory_extract::by_number)`（**按号**取）。

### 两个**按构造侦测不到**的盲点（要写进守门，不是量掉）

1. 原作在「配件 ＋ 捏人场景 ＋ `Sideloader.KeepMissingAccessories` 开着」时写的是 **1**，不是
   99999999（KK `UniversalAutoResolver.cs` 那两个分支）—— 而 **id 1 是一个真的原版列**
   ⇒ 和「卡片真的要求它」**分不开、也侦测不到**。
2. 卡上没有 Sideloader resolve 时，原作走 **`CompatibilityResolve`**（KK
   `UniversalAutoResolver.cs:1231`）**按号**解析 ⇒ 同一个号在两边指向不同东西时，
   「取下」这把尺按构造看不到。

⇒ 所以 ② 那个「101 张上 `part=stand-in` 0 行」**不是「这一族没问题」**：它是
「部件那一层的刀已经落了而这个族群里没有被行使」，而上面「刻意开着」那一格的 0
是刀还没落 —— **两种 0 不可以写在同一栏里**。

### 四、顺序是硬的：先有那一栏，才能转 KK 那一份

因为 guid 与 bundle 路径逐字相同，**今天就把那 4 个 KK archive 转进库，会盖掉／别名掉
KKS 那一份的纪录**（库是按那个键答问题的）⇒ 那是**比现在更坏**的状态
（现在是「拿到另一代的资产」，转完会变成「两代互相盖」）。
⇒ 成本不是转换的时间，是**索引的键要先容得下两份**（每个 `(archive, bundle)` 唯一，
而不是只多一栏「代」—— 多一栏解不开 SAC 那一对，见上一节）；在那之前这 4 个不要转。

## 2026-12-11 `resolve_head_detail_texture`：旧那一改**实验设计有误**，对的臂做好了，8 张卡列名

### 一、旧读数「12 张里有 8 张部件数变了」作废，而它作废的理由不是量错

`head_body.rs` 自己的注解就写着
「Unity substitutes its own default for a null texture property, **which is not the same as a transparent one**」，
而 `face_texture.rs` 已经量到：原作取下 id 时仍 `SetTexture(prop, null)`，Unity 代入
**shader 宣告的**预设，而 `Shader Forge/toon_eyew_lod0` 实测 `deftex=white`
（`bo_head_00`／`bo_head_50`／`chara/54/chara_data_00`），**两个内建代替品都不透明**。
⇒ 「改成透明」是**第三种行为**，既不是原作也不是我们现在的做法
⇒ **那不是「没有一张图解释得了」，是那个实验不该那样设**。
两个臂各有自己的机制，**同一个 `_Cutoff` 的两个方向**，不互相矛盾，而证据等级不同
（2026-12-11：先写成「机制反了」是错的 —— 那条机制讲的是**另一个臂**）：

| 臂 | 机制 | 方向 | 证据等级 |
|---|---|---|---|
| 透明（**不存在于码里**） | 全透明的 texel 被 `_Cutoff` clip 掉（`ForgeEyeWhiteLodProgram.inl:11-13` 在 `_MainTex.a < 0.5` 上 clip） | 部件**整个消失** | **推论** —— 那个臂没进版控，旧的「8 of 12」无法重拍 |
| 宣告预设＝不透明白（`OK_HEAD_DETAIL_TAKEN_OFF=1`） | `a=1` ⇒ 什么都不被 clip ⇒ 一个本来被 clip 掉的部件开始画 | **多画一个**（`cf_O_eyeline_kage`） | **读数**，8 张（本节三） |
而且那个臂**没进版控、那 8 张也没列名** ⇒ 它是一个**重现不了的孤数**
（教训：一个读数的输入没被记下来，它就不能被重拍）。

### 二、对的臂：`OK_HEAD_DETAIL_TAKEN_OFF=1`，**预设关**

代入的是 shader 宣告的预设（这一族就是**不透明白**），不是透明；形状与下面鼻线那一格
（`cat==414` 的明确零选择，已经代入宣告的预设而不是留着 prefab 的贴图）相同。
预设关 ⇒ 不开它什么都不变。

### 三、12 张卡逐张 —— **这是「宣告预设（不透明白）」臂量到的**，不是透明臂

哪一个臂，是这一格的关键，所以写死在这里：下表两列是
**臂关（今天的行为：留着 prefab 自己的贴图）** 对 **`OK_HEAD_DETAIL_TAKEN_OFF=1`（代入
shader 宣告的预设＝不透明白）**。**透明那个臂不存在于码里**（它没进版控，我也没有重建它）
⇒ 「透明臂下部件数会不会变」**没有读数**（只有上一节那条标成推论的机制：全透明被 clip ⇒ 消失）。
所以这 8 张是**对的域**，而旧那个「8 of 12」与这里的 8 张**数目相同纯属两回事**：
旧的量的是第三种值、而且无从重现，**不要把两个 8 读成同一笔**。

（同一支 release CLI、同一个安装、outfit 0，部件数＝`--posed-objs` 写出的 `.obj` 个数）

| 卡 | 臂关 → 臂开 | 谓词触发 | 多出来的部件 | 那一格是什么 |
|---|---|---:|---|---|
| c01 c02 c04 c05 c10 c11 | **22 → 23** | 1 | `cf_O_eyeline_kage` | `cf_o_eyeline_kage` cat=412 id=9986 |
| c09 | **22 → 23** | 2 | `cf_O_eyeline_kage` | `cf_o_eyeline` cat=412 id=9986 ＋ kage |
| c07 | **35 → 36** | 2 | `cf_O_eyeline_kage` | `cf_o_eyeline` cat=412 id=1899 ＋ kage |
| c03 c08 | 23 → 23 ／ 27 → 27 | **0** | — | **谓词一次都没触发**（按构造不在域里） |
| c06 c12 | 23 → 23 ／ 27 → 27 | 1／2 | — | 只有 `cf_o_noseline` cat=414（那一格**本来就**代入宣告的预设，所以写白不会多出部件） |

⇒ **那「8 张」是 c01 c02 c04 c05 c07 c09 c10 c11**，而方向是**多一个部件**（`cf_O_eyeline_kage`），
不是少 —— 和透明那一改的方向相反，而且**逐张都有理由**，不再是谜。
### 三之二、原作那一侧**长什么样**，是从编译出来的程式推出来的（而且已经和图对上）

这一段原本埋在 `head_body.rs` 的注解里，搬上来，因为它决定了还要拍什么：
`ForgeEyeWhiteLodProgram.inl:11-13` 在 `_MainTex.a < 0.5` 上 clip（0.5 是 `_Cutoff` 宣告的预设、
烘进 blob 里），`:32` 写 `o0.w = _MainTex.a`，`:29/:31` 在不被 clip 时留下 `rgb = 1 * _Color`
⇒ 白给 `a=1` ⇒ **原作把整片眼线画成该槽 `_Color` 的实心不透明环**，而颜色来自卡片
（`registered id … colors=` 印得出来）。而 B 线拍的原作图**已经对上**（每只眼睛一圈实心不透明环）。
⇒ 所以**原作那一侧不必再拍**；要拍的只剩**我们这一侧开臂之后像不像那个环**。

### 四、接下来

B 线可以拍了：两臂只差 `OK_HEAD_DETAIL_TAKEN_OFF`，判准和第 (4) 项一样是
**「离原作更近还是更远」**，而这一次方向不要预设 —— 第 (4) 项的 9/9 正是「宣告的预设不等于
原作画出来的东西」，而这一格的宣告预设是**由原作那一侧的机制（null ＋ Unity 代入）直接推出来的**，
两者不是同一个来源，不可以互推。

## 2026-12-11 第 (1) 项：「卡点名了而 mod 不在」那一支在 12 张 KK 卡上的读数

`push::lookup_entry` 的三条分支（相异三元组，各报告函数自己去重）：

| 分支 | 12 张合计 | 几张卡 | 意思 |
|---|---:|---:|---|
| `missing mod part`（取下，照原作） | **29** | 9 | mod 没装、而那个 id 落在一个**纯原版列**上 ⇒ 部件下架 |
| `missing mod texture` | **34** | 11 | 没装、而那个类别**没有任何**该 id 的列 ⇒ 什么都不画 |
| `other category`（号碰撞，丢掉） | **19** | 11 | 只有别的类别有那个 id ⇒ 不穿 |
| **`vanilla stand-in`（穿上同号原版列）** | **0** | 0 | —— |
| `KKEx entry missing` | **0** | 0 | —— |

⇒ **(b) 那一侧「我们留着同号的原版列并穿上」在这 12 张上一次都没发生**，
而它是 0 的理由是：每一次都先被前两条分支接走（纯原版列 ⇒ 取下／没有列 ⇒ 不画），
或是跨类别的号碰撞被丢掉 —— **不是「这个族群里没有缺 mod」**（缺 mod 的事件有 29+34+19＝82 个）。
这和 101 张 OK 卡上 `part=stand-in` 0 行是**两个族群、同一个结论**，
而 OK 卡那一边的 0 还多一层（它重放录好的答案）。

## 2026-12-11 眼线那一格：逐槽读数落地，而**卡片存的颜色栏位一个都解释不了原作的环色**

B 线的图（264-151）：原作 **7/7** 每只眼睛一圈实心环，臂关 0/7，臂开 7/7（形状更近），
**而颜色只对 3/7**（原作 c01 c02 c10 白、c04 c05 c11 淡紫、c09 黑；我们开臂后恒为近白）
⇒ 落刀是拿「没有环」换「颜色错的环」，所以**不落**。
下面是我这一侧为它补的逐槽读数（新的一行 `head detail slot`，**无条件**）。

### 一、我们实际把哪个颜色给了哪个槽（12 张，`head_body.rs:130-133` 的对应落成读数）

| 部件 | 材质 | key | tint 来源 | 量到的值 |
|---|---|---|---|---|
| `cf_o_eyeline` | `cf_m_eyeline_00_up` | `EyelineUpTex` | `card.eyelineColor` | **`[0,0,0,1]` 黑**（出现它的卡：c07 c09） |
| `cf_o_eyeline_kage` | `cf_m_eyeline_kage` | `EyelineShadowTex` | `card.skinMainColor` | **近白肤色**（c01 `[1.0,0.919,0.893]`、c04 `[0.951,0.921,0.887]`、c09 `[1.0,0.937,0.917]`…） |
| `cf_o_eyeline_low` | `cf_m_eyeline_down` | `EyelineDownTex` | `card.eyelineColor` | 多数黑 |

⇒ **我们开臂画出来的那圈就是 slot 1（kage）**，吃的是肤色 ⇒ **与卡的眼线色无关地恒为近白**，
这和 B 线「3/7 碰巧对、c09 误差最大」同向。而 B 线量到 `materials[0]._Color=eyelineColor` 八张全黑，
和上表第一列**逐字一致**（两端对上了）。

两件顺手量到的，各自改变结论：
- **c04 根本没有 `cf_o_eyeline` 这个部件**（只有 kage）⇒ 淡紫按构造不可能来自 slot 0；
- **c09 两个部件都在**（黑 stroke ＋ 白 kage），而开臂后它反而最远（139.8→174.1）
  ⇒ 那圈白 kage **盖住了本来对的黑 stroke** ⇒ 这个臂不只「让缺的东西出现」，
  **也会盖掉本来画对的东西** —— 这是「形状 7/7 更近」这句话的一个反例，必须和它并排写。

### 二、两个候选故事都在我们这端被量掉了

1. **「原作的环是 slot 0 的 `eyelineColor`」**：上表 slot 0 处处黑，而原作 6/7 不是黑 ⇒ 死（B 线先量掉的）。
2. **「原作 kage 的颜色＝`skinMainColor`，除非该卡的 ME 覆写了 `cf_m_eyeline_kage` 的 `_Color`」**：
   12 张的每个 eyeline 部件 `me_color=None`；而且**不是查错键** —— 卡片自己的 ME 转储
   （`card::print_me_entries`）在 c01／c04／c09 上各有 **610／617／618** 条 `COLOR`，
   **提到 `eyeline`／`kage` 的 0 条** ⇒ 预测「c04 c05 c11 c09 有覆写」在我们这侧**不成立**。
3. **我自己提的「淡紫＝眼影色」也死了**：`card.eyeshadowColor` 在
   c01 c02 c03 c04 c05 c09 c10 c11 c12 上**逐字相同**（`[0.6714,0.5128,0.4796]`）
   ⇒ 它在白环／淡紫环／黑环三组上同值，**按构造解释不了那个 3/3/1 的分裂**。

⇒ **结论：卡片存的颜色栏位（eyelineColor／skinMainColor／eyeshadowColor／ME `_Color`）没有一个
能产生原作那个 per-card 环色。**剩下的变量不在颜色栏位，而在**贴图内容／prefab 那一侧**
（而 cat 412 id 9986 那个 mod 本来就没装 ⇒ 原作在这台机器上也是取下状态，
它那圈颜色只能来自它自己代入的东西或别的部件）。下一个最便宜的栏位是 `card.head_id`
与各卡的 412／413 id（本行已印 cat／id，head id 未印），**未量，标著**。

**⚠ 上面这一节的「颜色」那一半在 2026-12-11 稍后被作废**（量的是坏仪器，见下一节）：
`33646c019` 的臂写的是**未乘 tint 的纯白**，所以「我们恒为近白」是臂的缺陷、不是产品行为；
`skinMainColor`／`eyelineColor`／`eyeshadowColor`／`me_color` 那几个**读数本身**仍然成立。

## 2026-12-11 那个臂本身有缺陷：它没照它自己引用的那条程式做

### 一、机制（碼上直接看得出来，`head_body.rs`）

这一族的 `_Color` **不是留在 draw 材质上**：`:360-368` 先按部位选 base colour
（`_kage` → `card.skin_color`、其他 eyeline → `card.eyeline_color`）、`:369-371` 让卡的 ME `_Color`
覆写它，然后 **`:378-380` 用 `tint_png(png, color)` 把那个颜色乘进 PNG 里**。
而 `33646c019` 的臂写 `solid_png([1.;4],8,8)` 之后就 `return` ⇒ **根本走不到 `:378`**
⇒ 它产生的是 **`rgb = 1`**，而它自己上面三行的注解引的是 **`rgb = 1 * _Color`**
（`ForgeEyeWhiteLodProgram.inl:29/:31`）。**注解与实作在同一个 hunk 里就不一致了。**

⇒ 留下来的形状：**一个臂要忠实于它自己引用的那条程式。**引用写对了不代表实作照做；
而这种不一致正好会被「臂有作用吗」那种检查放过（臂确实有作用，只是作用错）。

### 二、修法与反面臂（都用现成的一份选择，没有第二份清单）

`head_detail_source_spec` 回的 `tint` 就是 `:360-368` 那段选择（**同一份**），
`me_color` 是卡对这个材质的 ME `_Color`（与脸的 overcolour 同一个查询）⇒
臂改成写 `solid_png(me_color.unwrap_or(tint), 8, 8)`，并把 `written=`／`tint=`／`me_color=`
一起印出来（否则下一次仍然分不开「没乘」与「乘了但值不对」）。
**反面臂 `OK_HEAD_DETAIL_TAKEN_OFF=notint`**：写回未乘的白。

| 卡 | 部件 | `arm=1` 写进去 | `arm=notint` |
|---|---|---|---|
| c09 | `cf_o_eyeline`（**slot 0**） | **`[0,0,0,1]` 黑**（＝`eyelineColor`） | `[1,1,1,1]` 白 |
| c09 | `cf_o_eyeline_kage`（slot 1） | `[1.0,0.937,0.917]` 近白 | `[1,1,1,1]` 白 |
| c01 | kage | `[1.0,0.919,0.893]` | 白 |
| c04 | kage | `[0.951,0.921,0.887]` | 白 |

⇒ 反面臂**有牙**（c09 的黑回到白）。而这一张表同时解释了三件：
- **我们恒为近白**：臂吐未乘 tint 的白；
- **c09 的黑环是 slot 0 × `eyelineColor`**（B 线的更正：那张的归属是 **slot 0，不是 slot 1**），
  乘了 tint 之后我们在那张上就对得上；
- **c01 c02 c10 的「3/7 对上」不是我们对了**：kage 的 tint 本来就近白，乘与不乘几乎同值。

⇒ **B 线那份「颜色只对 3/7」的裁决作废**（它量的是未乘 tint 的臂，不是产品行为）；
**形状那一半（7/7 vs 0/7）不受影响**。c04 c05 c11 的**淡紫仍未解**，与这个修正无关。

### 三、alpha 那一格：**已核，全 1.0**，而语义那一半还是补上了

「乘上 tint」与「把 tint 当成那张图」**不是同一件事，差在 alpha**：正常路
`tint_png(白图, color)` 的 alpha 来自那张**白图**（＝1），而 `solid_png(color)` 的 alpha
来自**颜色栏位自己的 a**；而程式读的是 `o0.w = _MainTex.a`（`ForgeEyeWhiteLodProgram.inl:32`），
**不是 `_Color.a`** ⇒ 任何一张 `_Color.a < 1` 的卡会被画成半透明的环，而原作那边不透明。

量到的（现成的逐槽那一行就印了 alpha，不必重跑）：有 eyeline 部件的 **10 张**
（c03／c12 没有）里，`eyeline_color.a` 与 `skin_color.a` **逐张都是 1.0**，
各部件实际写进去的 `tint.a` 也全是 1.0 ⇒ **这一批的风险是 0**。
⇒ 所以 B 线 264-151 那句「c04／c11 我们的环看起来半透明而原作实心」（目视、alpha 未量）
**另有来源、仍开着** —— 不是 alpha。

臂仍改成 **rgb 取 tint、a 固定 1**：在这 12 张上按构造逐位元相同，
写成这样是因为**它会错的那张卡现在没人手上有**（这正是那种「手上这批全绿、换一批就错」的东西）。

### 四、`e543e1518` 那份「卡上没有」是量过一圈的没有，而它的尺是**结构**不是距离

一共比了 **4 个栏位**（外加 2 个由它们导出的槽 tint）：
`card.eyelineColor`（slot 0 的 tint）、`card.skinMainColor`（slot 1／kage 的 tint）、
`card.eyeshadowColor`、以及卡的 **ME `_Color` 覆写**（`me_color`，并以卡自己的 ME 转储
`card::print_me_entries` 核过：c01／c04／c09 各 610／617／618 条 `COLOR`，提到
`eyeline`／`kage` 的 **0** 条）。

**淡紫那三张「最接近哪一个、差多少」这一问我这边答不出来，而原因要写明**：
我手上**没有原作那个环的量化 RGB**（B 线给的是目视「淡紫」），所以任何「差多少」都会是
拿一个没有数的量去比 —— 照「量测的解析失败不能产生一个通过的值」的同一分寸，不写。
我用的判别式是**结构**，而它比距离更强：`eyeshadowColor` 在 c01 c02 c10（白环）与
c04 c05 c11（淡紫）上**逐字相同** ⇒ 一个在两组上同值的栏位，**按构造产生不了那个分裂**，
不必知道环色的数值也能排掉它；`eyelineColor` 处处黑、`skinMainColor` 处处近白，同理。

**而「没比过的」也列出来，免得这栏被读成穷举**：各卡的 `head_id` 与 412／413 的 id、
prefab／贴图内容本身、脸贴图的合成层（眼影以外）、以及卡上其他颜色栏位（唇、腮红、眼、发）。
⇒ 这一栏的正确读法是「**与环色同构的那 4 个栏位都比过了、都排掉了**」，
不是「卡上任何东西都比过了」。

## 2026-12-11 「KKUTS ⇒ 画不透明白」在程式里找不到依据：量出来的是第三种形状

B 线 264-154 的反面控制把 `d085850d7` 打下来：c09（slot 0 黑环）对上，而
**c01 c02 c10 的 kage 环从 `(255,255,255)` 变成 `(255,238,232)`／`(255,245,238)`／`(255,237,228)`**，
原作是纯白 ⇒ 那三张**变远**。协调者提的分流是「kage 被 ME 切成 KKUTS ⇒ 不乘 `skin_color`」，
并要求**不要照那条相关性硬写**，而是用立 `toon_eyew_lod0` 那套方法把 KKUTS 这一格量出来。量了：

### 一、宣告那一格：**KKUTS 的 `_MainTex` 也是 `deftex=white`** ⇒ 分不开

`--oklib shader-prop _MainTex kkuts`（`bundles=1`，仪器自报涵盖面）：
`shader=KKUTS property=_MainTex type=4 deftex=white desc=BaseMap`，
`KKUTSalpha`／`KKUTSeye`／`KKUTSeyew`／`KKUTShair`／`KKUTSitem` 同样 white
⇒ 「贴图为 null 时代入白」**两族相同**，这一格不是判别式。
（第一次跑用 `kkuts.unity3d` 当过滤，仪器回 `bundles=0 declarations=0` ——
**那个 0 是没装上**，不是「没有宣告」；它自己把涵盖面印出来才看得出来。）

### 二、「有没有宣告 `_Color`」也分不开：**KKUTS 两者都宣告**

`shader-prop color kkuts`（`bundles=1 declarations=494`）：KKUTS 宣告 `_BaseColor`、
`_Color`、`_Color2`、`_Color3`、`_overcolor1..3`、`_ColorMask`… ⇒ `_Color` **在**。

### 三、程式实际乘的是什么：**`_MainTex × ((_Color − 1) + 遮罩) × _BaseColor`**

`KKUTSBindings.inl` 给 cb 偏移（`_BaseColor` 64 ⇒ `cb0[4]`、`_Color` 80 ⇒ `cb0[5]`），
而 `KKUTSProgram.inl:403-412`（装机 DXBC 的逐字转写）：

```
r10.xyz = _Color.xyz - 1
r10.xyz = mad(r11.zzz, r11.xyw, r10.xyz)   // r11 = Texture21（颜色遮罩）的取样
r10.xyz = r10.xyz * _BaseColor.xyz
r10.xyz = r0.xyz   * r10.xyz               // r0 = _MainTex 的取样（:20）
```

⇒ **KKUTS 确实消费 `_Color`**，不是忽略它；它画出什么还取决于**那张颜色遮罩**与 `_BaseColor`
（遮罩全 1 时 `r10 = _Color`；遮罩 0 时 `r10 = (_Color − 1) × _BaseColor`，对近白的 `_Color`
会是近黑）⇒ **「KKUTS ⇒ 不乘 skin_color、画不透明白」在程式里没有依据**。

### 四、所以这一刀**没有改**，而待验的候选换成了「那张遮罩与 `_BaseColor`」

分流条件既不是「是不是 KKUTS」（相关性）、也不是「有没有宣告 `_Color`」（两者都有）、
也不是「宣告预设是不是白」（两族都是白）。照「判别式要是机制，不是『那三张这样做才对』」，
**在量到 KKUTS 那条路上 `_ColorMask` 与 `_BaseColor` 各是什么之前，不改分流**。
下一步是**我方在一张 KKUTS-kage 上送出的 `_Color`／`_BaseColor`／`_ColorMask` 三个值**
（前两个现成，遮罩那一张要看送没送）——那是这三张「原作纯白」唯一还没读的入口。
而 c04 c05 c11 的淡紫**照协调者的交代不动**（两版都错、来源不明，去拟合它是往错模型上拟合）。

### 五、那一类的分母：**49 笔切换 → 38 笔真的换成了 → 9 笔目标不宣告 `_Color`（＋2 笔未量）→ 而只有 1～2 笔真的属于这一类**

协调者把形状写成一句与部位无关的话：**游戏往属性 X 写颜色；mod 把那个材质切成一个不宣告 X 的
shader ⇒ 那一写是 no-op，生效的是新 shader 自己宣告的预设。**分母两半我手上都有
（`apply_me_shader` 的切换行 ＋ `shader-prop` 的宣告），交集量出来：

| 目标 shader | 宣告 `_Color`？ | 笔数（registered=true） | 落在哪 |
|---|---|---:|---|
| KKUTS | **yes**（而且 `KKUTSProgram.inl:403-412` 真的采样它） | 22 | body／head |
| KKUTSeyew | yes | 2 | head |
| KKUTSitem | yes | 3 | body／head |
| **KKUTSeye** | **no**（40 笔 color 类宣告里没有它） | 4 | c12 `cf_m_hitomi_00` |
| **xukmi/MainAlphaPlus** | **no**（6 笔） | 4 | c07 `cf_m_sirome_00` |
| **Shader Forge/main_alpha** | **no**（2 笔，而且只扫了 3 个 bundle ⇒ 信心较低） | 1 | c06 `cf_m_eyeline_kage` |
| KKUSS | **未量** —— `shader-prop … kkuss` 回 `bundles=0`（过滤没匹配到，**仪器没装上**） | 2 | c03 `cf_m_eyeline_00_up`、c12 `cf_m_shoes_baseball` |

**而「目标不宣告 `_Color`」还不等于这一类**：这一类要求**游戏往那个部位写的就是 `_Color`**。
`ChangeSetting{Eyeline,Eyebrow}Color` 那一族是 `_Color`；而**眼珠与眼白的颜色是经 RT 写进贴图的**
（`CreateEyeTexture`／`CreateEyeWhiteTexture`），不走 `_Color` ⇒ **KKUTSeye 的 4 笔与
MainAlphaPlus 的 4 笔按构造不在这一类里**（它们少的是别的东西，不是这一写）。
⇒ 这个族群里真正属于这一类的是 **c06 的 `cf_m_eyeline_kage`（1 笔，Forge/main_alpha）**
与 **c03 的 `cf_m_eyeline_00_up`（1 笔，KKUSS，宣告未量）** ⇒ **1～2 笔 / 38**。

⇒ **所以这不是一类大洞，而刀的范围也不该落在「是不是 KKUTS」上**：
KKUTS 是这 38 笔里最大的一族（22 笔）而它**宣告且采样 `_Color`** ⇒ c01 c02 c10 的纯白
**不是 no-op 造成的**，那三张的成因仍然开着，唯一还没读的入口是
我方在 KKUTS-kage 上送出的 `_BaseColor` 与 `_ColorMask`（见上一节的算式）。
而 c06 那 1 笔要真的确认，还缺「Forge/main_alpha 的完整属性表」（本次只扫了 3 个 bundle）。

### 六、三个判别式量完：**宣告那两格成立，遮罩那一格把推导推翻了一半，而顺序那一格给出一个可查的条件**

**(1) KKUTS 自己 bundle 里的宣告**（不是 ME XML）：
`_Color def=1,1,1,1`（白）、`_BaseColor def=1,1,1,1`、**`_ColorMask deftex=black`**。

**(3) 遮罩那一项是 `_ColorMask`**（`KKUTSBindings.inl` 的附加贴图表第 **21** 号 ⇒ 程式里的 `Texture21`），
**而它落空时代入黑（0），不是白** ⇒ 把算式代进去：
> **⚠ 这一段的公式读错了，整段作废（见「二十三」）。** 原文是
> `r10 = mad(mask.r, (_Color − 1), 1)` —— **以遮罩为权重、从 1 往 `_Color` 做 lerp**，
> 不是把遮罩加进去。遮罩宣告是黑（权重 0）⇒ 结果是 **1（纯白）**，而 `_Color` 不进输出。
> 下面四行保留原样只为留下记录，**不要引用它们**。

`out = _MainTex × ((_Color − 1) + 遮罩) × _BaseColor`，`_MainTex=1`、`_BaseColor=1`、遮罩=0
⇒ `out = _Color − 1`，而 `_Color=1` 时是 **0（黑）**。
⇒ **「纯白 ⇒ 逼出 `_Color = 1`」这个推导不成立**：它假设遮罩落空代白。
纯白要 `(_Color−1)+遮罩 = 1` ⇒ **遮罩必须真的在、而且是白**，同时 `_Color=1`
⇒ 两个未知、一条方程，`_Color` 单独钉不住（但「`_Color` 白 ＋ 遮罩白」与纯白自洽）。

**(2) 顺序／谁写 kage 的 `_Color`（KK 反编译 `ChaControl.cs`，唯读）**：
- `ChangeSettingEyelineColor`（`:4127`）只写 **`materials[0]`**（stroke）的 `_Color`＝`eyelineColor`
  —— **它根本不碰 `materials[1]`**；
- kage 的颜色在紧接着的 **`UpdateEyelineShadowColor`（`:4140`）**：
  `materials[1].SetColor(_Color, fileBody.skinMainColor)`，
  **而它前面有一道闸**：`if (2 > base.rendEyelineUp.materials.Length) return false;`

⇒ **一个按材质数就能查的条件**：若 `rendEyelineUp` 的材质数 **< 2**，kage 的 `_Color`
**从来没有被写过** ⇒ 它留在 shader 自己宣告的**白** ⇒ 原作那三张的纯白就有机制，
而且与 (1) 量到的 `_Color def=1,1,1,1` 吻合。**这一格还没量**（要读那三张在原作那边
`rendEyelineUp.materials.Length`，或至少读我方 `renderer_material_slot(ids,1)` 拿不拿到第二槽）。

### 七、KKUSS 那 2 笔从悬空拉出来了：**按构造不在这一类**

不是修过滤 —— 扫了这个安装全部 **86** 个 zipmod 的 manifest，`Name="KKUSS"` 命中 **0**
⇒ **没有任何 archive 注册 KKUSS** ⇒ 那 2 笔走的是「ME 注册清单没解析出来、于是任何名字都放行」
那条**空闸**路（`me_shader_registration` 的那一支，`outfit_gaps` 另有报它），
**根本没有 shader 可以宣告任何属性** ⇒ 它们属于已知的空闸族，不是「写了等于没写」那一类。
⇒ **这一类在这个族群里恰好 1 笔**（c06 `cf_m_eyeline_kage` → Forge/main_alpha），
而它定案仍缺 Forge/main_alpha 的完整属性表。

## 2026-12-11（二）prefab authored 的 `_Color`：解释得了白那三张，解释不了淡紫，而那道闸死了

B 线 264-155 量到原作环的中位 RGB（**不是距离**：我们那侧的遮罩是相减来的、原作那侧是圈来的，
两种遮罩不是同一个东西，它只回答「原作那个环是什么颜色」）：
白 c01 c02 c10 = `(255,255,255)`、黑 c07 c09 = `(0,0,0)`、
淡紫 c04 `(196,178,220)` c05 `(203,175,222)` c11 `(201,171,207)`（**B 最高**，而我们两版都是 R 最高
⇒ **色相错，不只深浅**）。于是加了两条无条件读数（`prefab_color=`／`head_id=`、`slot1_from=`）：

### 一、slot 0 的平手打破了：**写入路径是真的**

c07 c09 的 slot 0（`cf_o_eyeline`）**prefab authored `_Color` 是白 `(1,1,1,1)`**，
而原作量到纯黑 ⇒ **白的 prefab 画不出黑** ⇒ 那一写（`eyelineColor(0,0,0,1)`，
`ChaControl.cs:4054`）**确实落到 slot 0 上**。
⇒ 不需要去找「`eyeline_color` 不是黑」的卡来破这个平手，这一批自己就破了。

### 二、那道闸死了：**全 12 张 `slot1_from=renderer`**

`renderer_material_slot(ids,1)` 在 12 张上**全部**答得出来 ⇒ 第二槽永远在
⇒ 原作 `2 > rendEyelineUp.materials.Length`（KKS `:4069`）**不触发**
⇒ `UpdateEyelineShadowColor` 真的把 `skinMainColor` 写进 kage ⇒ 「kage 的 `_Color` 没被写过」**不成立**。

### 三、kage 的 prefab `_Color` 分成两个值，而那个分界与白／淡紫**完全重合**

| 卡 | kage prefab `_Color` | 原作环色 |
|---|---|---|
| c01 c02 c10 | **`(1,1,1,1)` 白** | **纯白** ✓ 3/3 |
| c04 c05 c11 | `(0.941,0.855,0.830)` ≈ (240,218,212) 暖 | 淡紫 (196,178,220) **✗** |
| c07 c09 | 同上暖（kage）；slot 0 白 | 黑（来自 slot 0） |

材质名、`id`（9986）、`keys`（`EyelineShadowTex`）两组**逐字相同**，`head_id` 也不分界
（c01 与 c04 同为 1，c10 是 15）⇒ **同名同 id 的 kage 材质在两组上 authored 值不同**
（来自不同 bundle／被不同 mod 覆盖），而那正好与白／淡紫同分界。

⇒ **结论（三组各自报，不替规则圆）**：
- 白那三张：prefab 白、观测白，**一致但不具鉴别力**（prefab 说与「KKUTS 路上 `_Color` 留在宣告的白」都预测白）；
  而**与「写了 skinMainColor」矛盾**（skin 是暖的，不是纯白）⇒ 这一格仍开着。
- 淡紫三张：prefab 是**暖的**、观测是 **B 最高**的淡紫 ⇒ **prefab 解释不了它**，一条规则的预测在这组破了。
- 黑两张：解释完整（slot 0 的 `eyelineColor`，见第一节）。
- `eyeshadowColor` 这次是**按数字**排掉的：`[0.6714,0.5128,0.4796]` ≈ (171,131,122)，R 最高、B 最低，
  与目标色相相反（先前的结构论证有洞 —— 它预设两组走同一条路，而白那组另有成因）。

### 四、待量（不扩大这一刀）

- `ChangeSetting{Eyebrow,LipLine,Cheek}Color` 那一族：我们是不是也在那些部位覆写了 prefab authored 的
  `_Color`？**先量分母再决定动不动**（同 R14 (3) 与 49/38/9/1～2 那一套）。
- Forge/main_alpha 的完整属性表（c06 那 1 笔的定案）。
- 淡紫那三张剩下的入口：原作那边 kage 的 `_MainTex` 是不是**真的落空**
  （若没落空，`out = 贴图 × skin` 就可能是 B 最高的淡紫）。

## 2026-12-11（三）淡紫三张结案：**卡上没有这个颜色，来源在卡外**

### 一、三张的 `skinMainColor` 都是暖的 ⇒ 那条推导对三张一起钉住

c04 **(242,235,226)**、c05 **(249,233,227)**、c11 **(245,229,215)**，**全部 R > G > B**；
而 `toon_eyew_lod0` 的式子是 `out = 1 × _Color`（`_MainTex` 落空代白），观测是 **B 最高**
⇒ 已知的任何 `_Color` 候选（`skinMainColor`、prefab 那个暖值）**都给不出它**。
（PowerShell 换算的坑：`[math]::Min(1, 0.95)` 的多载会把 `0.95` 先转成 int `1`，
一整排变 255／0 而且**长得像真数字**；一律写 `1.0`／`0.0` 并附自检值。）

### 二、`eyeshadowColor` 按数字出局

三张都是 **(171,131,122)**（R 最高、B 最低）；对 c04 的目标 (196,178,220)
Δ=(25,47,98)、欧氏 ≈ **111** ⇒ 不是它。
（先前那个结构论证的洞也记下：「两组逐字相同」只在两组走同一条路时构成排除。）

### 三、把卡上**每一个** B 最高的栏位扫一遍（新的无条件读数 `card blue-dominant colours n=`）

| 卡 | 目标 | 卡上所有 B 最高栏位 | 最近 |
|---|---|---|---|
| c04 | (196,178,220) | `eyeSubColor`(126,131,151)、`whiteSubColor`(225,227,234) | **59** |
| c05 | (203,175,222) | ＋`underhairColor`(161,177,179) | **58** |
| c11 | (201,171,207) | ＋`nailColor`(121,211,242) | **67** |

⇒ **一个都对不上**：最近的 `whiteSubColor` 还差 58–67，而它是近灰的眼白副色（B−R 只有 9，
目标是 24／19／6）；`eyeSubColor`／`whiteSubColor` 在白组与淡紫组**逐字相同**，连分组都解释不了；
唯二逐卡不同的（c05 `underhairColor`、c11 `nailColor`）在 c04 上根本不存在。
⇒ **结论：那圈淡紫不是卡上任何颜色栏位，来源在卡外**（最活的候选仍是合成进脸贴图的眼影层，
或原作那边 kage 的 `_MainTex` 其实没落空）。

### 四、臂在那三张上的「形状更近」是落点巧合

原作那圈淡紫既然不是 kage 画的（式子＋数字），而 B 线量过我们这侧的环「100% 是
`cf_O_eyeline_kage`」⇒ **两侧画的是不同东西，落点碰巧重叠** ⇒ 那个「形状更近」不算这一刀的功劳，
真正的缺口是「原作在那里画的那个东西，我们根本没画」。

### 五、共用工作树那两处红的可复现条件（照 `985cafaf2` 记）

当时 HEAD `1d1f4704c`，工作树上**别条线未提交**的改动：
`Tools/ok-extract/src/appearance.rs`、`appearance/coordinate_ops.rs`、
`Plugins/OKStudio/.../OKStudioAppearanceOpsTest.cpp`、`SOKStudioPanel.h`
⇒ 红的 `appearance::accessory_ops::tests::moves_are_checked_before_anything_is_written`
与 UE 的 `SOKStudioPanel.h(4043) C2660` 都落在那些档上；我这几笔只加无条件读数、没有行为改动
⇒ **不是我造成的**，别人提交完大概自己绿，不追。
（2026-12-11 后续：UE 两个目标重建后**都 EXIT=0** —— 那条线把 `SOKStudioPanel.h(4043) C2660`
修掉了，这本身就是那处红归属的证据。）

## 2026-12-11（四）三个判别式做完：**没有任何机制能给出 `_Color = 1`**

### 一、`SetShader` 不会把 `_Color` 打回预设（机制读，不是推论）

`kk_decomp/plugins/KK_Plugins/KK_MaterialEditor/MaterialEditorAPI/MaterialAPI.cs:604` 起：
`val.shader = value.Shader` —— **Unity 换 shader 时按名字保留既有属性值**；之后只有
**XML 宣告了 `DefaultValue` 的属性**会被覆写（那个 `foreach (value4 in value2.Values)` 回圈，
`Float`／`Color`／`Texture`／`Keyword` 四支）。
而 KKUTS 的 ME XML **没有 `_Color`**（只有 `BaseColor`、`1st_ShadeColor` 等 13 个颜色预设，已量）
⇒ **`_Color` 不被覆写** ⇒ 它留着 `UpdateEyelineShadowColor` 写进去的 `skinMainColor`（暖）。

### 二、原作那边 KKUTS **载得进来**，所以切换真的发生

`SetShader` 开头 `value?.Shader == null` 会直接 return（材质留在 prefab 的 shader），
而我方对应的谓词是 `me_shader_game_loads`／标签 `tree-game-loads-false`。
12 张的切换行里 **22 笔 KKUTS 全部 `registered=true`**（`why=kkuts` 10 笔、`memo-hit` 12 笔），
**没有一笔**被 `tree-game-loads-false` 挡下 ⇒ 这个安装上它载得进来 ⇒ 切换成立。

### 三、于是 `_Color = 1` 没有出口

三个判别式的读数接起来：
1. KKUTS 自己宣告 `_Color def=1,1,1,1`（白）—— 但那是**没人写过时**才生效的值；
2. 写入**真的发生**（那道 `2 > materials.Length` 的闸全 12 张不触发），且 `SetShader` 不打回预设；
3. 遮罩项 `_ColorMask` 落空代**黑** ⇒ `out = _MainTex × ((_Color−1)+0) × _BaseColor`
   ⇒ `_Color` 为暖肤色时截断到 **0（黑）**。

⇒ 这条路在 c01 c02 c10 上**既给不出白、也给不出暖，而是黑**；观测是**纯白 (255,255,255)**
⇒ **那些像素不是这条式子产生的** ⇒ 白那三张与淡紫三张**是同一个形状**：
原作在那里画的东西，与我们画的 `cf_O_eyeline_kage` 不是同一个（落点重叠）。
⇒ 臂的管辖范围再缩一次：**真正由它负责而且已经对上的只剩 slot 0（c07 c09，乘 `eyeline_color`，
写入路径已证）**；白那三张要先确定「是谁画的」才谈得上颜色。分流仍不改。

## 2026-12-11（五）槽号那个警报不成立：prefab 那端 `cf_O_eyeline` **只有两个槽**

B 线从参考 `parts.tsv` 读到 kage 是「`cf_O_eyeline` 的 slot 2」，若真是 index 2，
游戏那两笔按**字面 index** 的写入（`ChangeTexture(materials[0]/[1], …)` KK `ChaControl.cs:4122/4123`、
`materials[0].SetColor(_Color, eyelineColor)` `:4054`、`materials[1].SetColor(_Color, skinMainColor)` `:4073`
—— 都是 index，不是按材质名找）就碰不到它，我们给 kage 套 `skin_color` 会是按构造错、而且影响所有卡。

新的无条件读数（`eyeline shadow … slots=`，把 0..5 槽的材质名全印出来）在 12 张上**全部**是：

```
index0 = cf_m_eyeline_00_up , index1 = cf_m_eyeline_kage , index2..5 = 无
```

⇒ **只有两个槽，kage 就在 index 1** ⇒ 我们的建模是对的，`head_body.rs:362-363` 与
`face_texture.rs:1000-1001` 的注解不必改，**那个「影响所有卡」的按构造错不存在**。
两端对账的提示：参考 `parts.tsv` 的槽号很可能是 **1-based**（他们的 slot 2 ＝ 我们的 index 1 ＝ kage）。
⇒ 这也不会顺便解释那个白：kage 确实被游戏写了（闸不触发、写入落在 index 1）。

## 2026-12-11（六）淡紫的**来源指认到了**：它在我们合成的脸贴图里，而且逐卡对上

### 一、前提成立：原作那边 kage 的 `_MainTex` **是 null**

既有日志里那一行，c01 c04 c05 c09 c11 **逐字相同**：

```
registered id property=eyelineUpId cat=412 card_id=9986 guid=8246asdf.GS_UpperEye
local=100008797 rows=1 installed=false original=99999999 ours=9986
```

⇒ 那个 mod 没装（`installed=false`）⇒ 原作把 id 取下（`original=99999999`）
⇒ `GetTexture` 的 `GetListInfo(type, 99999999)` 回 null ⇒ `mat.SetTexture(_MainTex, null)`
（KK `ChaControl.cs:3444` 起的两个 `ChangeTexture` 多载与 `GetTexture`）
⇒ **`out = 代入值 × _Color`**，而代入值重量过：`toon_eyew_lod0` 的 `_MainTex` **`deftex=white`**
（同一批 `toon_nose_lod0` 是 **`black`**，正好佐证我们把这一栏建模成「代入宣告的那张」没错 ——
鼻线我们就是写 `solid_png([0,0,0,0])`）。

### 二、脸贴图那一半：**我们的脸贴图里有那个淡紫，而且分组逐卡对上**

扫我们合成的 `head.png`（1024²，取样 262144 个不透明像素，阈值 B>R+8 且距目标 <40）：

| 卡 | 近似淡紫的像素 | 最接近 | 原作观测环色 |
|---|---:|---|---|
| c04 | **7375** | d=8 (332,156) rgb=(198,170,218) | 淡紫 |
| c05 | **7376** | d=8 **同一点** (332,156) | 淡紫 |
| c11 | **7376** | d=8 **同一点** (332,156) | 淡紫 |
| c01 | **0** | 整张连一个 B>R+8 的像素都没有 | 纯白 |
| c10 | **0** | 同上 | 纯白 |

bbox x=332..692、y=6..178。⇒ **原作环色的分组被我们自己的脸贴图逐卡复现**
⇒ 那个颜色的**来源**是脸贴图里烘好的化妆层（`cf_O_face` 画它），
**不是卡上任何颜色栏位、也不是 kage 的 `_Color`** ⇒ 先前「卡上没有、来源在卡外」那一笔的「卡外」具体化了。

### 三、仍开着的一格（照实留）：代入白为什么没把它盖掉

代入值是**不透明**白（a=1，`toon_eyew_lod0` 的 clip 在 `a<0.5` 不会丢），
所以原作的 kage 按这条式子应该画出一圈 `1 × skinMainColor`（暖）把脸贴图盖掉；
而 B 线量到的是脸贴图的颜色 ⇒ **还差一个机制**。两个候选：
①那些淡紫像素落在 kage 网格**自己的洞里**（B 线 264-157 的三分类里有「在它的洞里」一栏，
而「在外面」只 8%）⇒ 根本不矛盾，差别只在我们的环比原作胖；
②原作那个部件另有不画的理由（`ChangeSettingEyelineUp` 里**没有**可见性分支，只有两次
`ChangeTexture`，所以若是这一支，机制不在 `ChaControl`）。
⇒ 这一格要的是「把淡紫像素按『在部件上／在洞里／在外面』数出来」，那是 B 线那一半。
在它回来之前**不落刀**。
（后续：B 线 264-157 已经数过，不要重做：c04 60/1/39、c05 50/41/8、c11 51/40/8，
c01 85/15/0、c09 75/9/15；c05 c11 有四成落在我们 kage 轮廓的洞里，**方向与候选①一致**，
但那 40% 是**我们遮罩的性质**，不是原作的 ⇒ 旁证，不是证明。）

## 2026-12-11（七）开卡那两个断口是**两件事**，归属与处置相反

### 一、我的那一个：探针问了一个新问题，而卡的入场条件因此变了（已修）

痛点线实机报 `the OK card has 3 unanswered question(s) … ok_extract::head_body::eyeline_shadow_mesh;
material_named … cf_m_eyeline_00_up`。那个名字（`_00_up`，不是 `_kage`）只能来自**我那条列举
0..6 槽的探针**：`renderer_material_slot(ids, 0)` 内部就是 `material_named("cf_m_eyeline_00_up")`。
它**从未提交**，只活在我建出来的二进位里（所以 diff 里看不到），`3aaca4f5e` 撤掉并重建了 UE 两个目标。
协调者把它归到 `b99024272`，但那一笔只是**提取变数**（`-shadow.mat=source.renderer_material_slot(…,1)`
→ `+let from_renderer=…; +shadow.mat=from_renderer`），**没有新增查询**。
⇒ 这是 `3aaca4f5e` 那条规矩的第二个实例，而且代价升级了：
**在开卡路径上多问一个问题不是「读而已」，它改变了卡的入场条件**（`okLt` 多一条没人答得出的问题
⇒ 既有 OK 卡与以它为底的工作卡开不了），而不只是「测试红」。

### 二、别人的那一个：`okLt cat 420 7426`，而影响面是**所有既有 OK 卡**（仍在）

`ok_cards.lua verify Content\CharacterCards\StreetHeroines --sample 6` ⇒ **3 张抽样全失败**
（`3 cards, 3 failed`；`keqing.png`、`luo_tianyi_mz.png`、`alice.png`），
而未答的问题里**完全没有眼线那一族**，是 **`okLt cat 420 7426`**。
呼叫点在开卡路径上：`extract.rs:883`／`:889` 的
`load_catalog_png(… 420, card.body_detail_id, "LineMask"／"NormallMapDetail" …)`，
`git log -L` 指向 **`48969a7e5`（12-04 22:10「4xx 目錄查找帶 resolve、共用落點與守門」）**
⇒ 4xx 那条线的工作（按**题材**归属：该提交的标题就是 4xx 目录查找）。
⇒ 处置相反：**①要修（已修），②不追、交回那条线**；帳本里只写「卡开不了」，下一个人分不开这两件。

（想做的那个实验 —— 在 `992115d8a` 的 detached worktree 里建一份 ok-extract 跑同一张卡 ——
`git worktree add` 在 temp 磁碟上以 `Could not reset index file` 失败，没有残骸、主工作树未受影响；
所以②的归属目前靠呼叫点与 `git log -L`，不是实验。）

### 三、更正：②**也是我的债**，不是「4xx 别人那条线」

`48969a7e5`（12-04 22:10）的标题是「整合前封存 E 樹工作區：4xx 目錄查找帶 resolve、共用落點與守門」，
内文写明「A 線那一刀與隨行的儀器、守門，整合前一併提交（未驗證，使用者 2026-12-04 指示：
編譯過就整合，測試修正留到整合之後）」⇒ **那是 A 线（我）自己的封存提交**，
`extract.rs:883/889` 正是它那 11 个呼叫点里的两个。
⇒ 延后的理由（使用者当时同意「測試修正留到整合之後」）在 **12-11 整合落地**（`992115d8a` 已上 master）后**到期**。

## 2026-12-11（八）`okLt cat 420 7426` 的四件诊断（只诊断，范围交协调者）

### 1. 这是什么问题、在什么条件下问

`ChaListCatalog::get(420, 7426)`（`list.rs:247-253`）：在 OK 卡**录好的目录视图**上问
「类别 420、id 7426 是哪一列」；严格模式下没录到就 `okstrict::gap(|| "okLt cat 420 7426")`（`list.rs:250`）。
问它的是开卡路径上的 `extract.rs:883` 与 `:889`：
`load_catalog_png(… 420, card.body_detail_id, "LineMask")` 与同一 id 的 `"NormallMapDetail"`，
**条件只有「卡解析成功、身体 mesh 有材质」—— 没有旗标、没有 if，开卡必问**。
类别 420 的原版只有 id 0..3（读数：`vanilla_ids=4 vanilla=[0,1,2,3]`）⇒ 7426 必是 mod 的列。

### 2. 哪一类：**第三方 mod ⇒ 答案在每张卡自己的 pack，不是基础库作答**

扫 KKS 安装的 mods：(420, 7426) 由 **`[Blanketman] Additional Skin Pack v2.3.zipmod`**
（`abdata/list/characustom/00/mt_body_detail_ABSmodL.csv`）提供，**唯一命中**；
而它**不在** `Tools/base_library_shared_mods.txt`（34 行逐行看过）
⇒ 非共用 mod ⇒ 照 AGENTS.md，**刷库对它按构造无效**。
而旧卡的 pack 是在这个查询**存在之前**录的 ⇒ 它们**永远不可能**有这条答案。

### 3. 影响面

| 卡资料夹 | 抽样 | 失败 |
|---|---:|---:|
| `Content/CharacterCards/CrowdAPNG` | 26 | **22**（85%） |
| `Content/CharacterCards/StreetHeroines` | 3 | 3 |
| 合计 | 29 | **25** |

⇒ 不是全军覆没（4 张通过：`body_detail_id` 落在原版 0..3 或已录到的卡），但**产品核心路径对多数旧卡是断的**。
（顺带读数，非本题：`16 of 182 outfits lack items (5 severe)`。）

### 4. 三条路的代价与建议

| 路 | 代价 | 判断 |
|---|---|---|
| **(a) 开卡路径不要求这条答案** | 旧卡立刻能开；**对旧卡画面零损失** —— 它们 pack 里本来就没有这张 `LineMask`／`NormallMapDetail`，要求它只把卡挡在门外、不会多画出任何东西。新卡（转换时录得到）行为不变 ⇒ 12-04 那一刀**只退掉「旧卡也要有它」这一半**，而那一半从来不存在 | **建议这一条** |
| (b) 刷基础库 | 按构造无效（非共用 mod 的答案不在库里）；还要备份 `base_v1`、重录后可能让别的旧卡缺新问题 | 排除 |
| (c) `remake` 每张卡 | 使用者层级代价（CrowdAPNG 101 张 ＋ StreetHeroines ＋ 工作卡） | 最后手段 |

照 AGENTS.md 那句「**先說出不刷畫面會錯在哪，說不出就不刷**」的同一把尺：
**说不出旧卡因此会错在哪**（没有那张贴图的卡，过去与现在都没有它）。
实作形状（提案）：把那两个 `load_catalog_png` 的目录查询改成「问而不记成必答」——
`okstrict` 已有先例 `crate::okstrict::scanning(|| …)`（`accessories.rs:548`），
或在 `list.rs:250` 那条 gap 上给这一类查询一个「可缺」标记。**落点与范围交协调者裁，我不动手。**

## 2026-12-11（九）**撤回上一节的第 3 件与整个结论：`cat 420` 不是断口，那组读数来自带探针的旧 exe**

### 一、怎么发现的：反面臂没有牙

照 (a) 落完刀之后跑反面臂（撤掉 `okstrict::optional` 包装 ⇒ 旧卡该又开不了），结果**同样五张照样 0 失败**
⇒ 让它们能开的不是那一刀。逐一排掉：`base_v1` 近 3 小时**零修改**（库没被动到）、
卡档 mtime 还是 11-04（卡没被改）、近 90 分钟**没有任何提交**动过
`list.rs`／`catalog_textures.rs`／`extract.rs`／`okstrict.rs`、`verify` 的抽样是确定的（同一组卡名）。

### 二、真正的原因：**`cargo test --lib` 与 `build-release.cmd` 都不建 `ok-extract.exe`**

而 `ok_cards.lua verify` 跑的正是那支 exe。`3aaca4f5e` 撤掉探针之后我只跑了 `cargo test --lib`
与 UE 两个目标（后者走 `build-release.cmd`，只建 **lib**）⇒ **exe 还带着那条探针**
⇒ 05:07–05:13 那几次 verify 量到的是「探针还在」的世界。
重建 exe（05:23）之后，**既无探针、也无 `optional` 修复**的干净二进位上：
`CrowdAPNG` **26/26 过**、`StreetHeroines` **3/3 过**。

### 三、因此撤回与退回

- **撤回**：「`okLt cat 420 7426` 让 25/29 张旧卡开不了」与由它推出的「产品核心路径断著」。
  cat 420 在 HEAD 上**不是 gap**；那一行确实出现在当时 `seal` 的讯息里，但它**不致命**。
- **退回**：`okstrict::optional` ＋ 两个呼叫点的包装 ＋ 那支测试**整个 `git checkout` 退掉**
  （不留不需要的程式）。唯一真实的断口是**我那条从未提交的探针**，而它在 `3aaca4f5e` 已修。
- 守门②那组读数仍是有用的副产品：`CrowdAPNG/C008` 的 pack **录了 cat 420（id 7429）**，
  而 C036／C096／C100 没有 420 答案也能开 ⇒ **原版 id 0..3 由基础库作答，不需要卡自己录**。
- `16 of 182 outfits lack items (5 severe)` 仍单独一列（与这一笔无关）。

### 四、规矩的第三面（比前两面刺人）

「加上去／撤掉两跑一致」这个检查，**必须重建受测的那个产物才算跑过**：
我撤了探针、跑了 lib 的测试、建了 UE 两个目标，却**没重建 exe**，
于是「撤掉之后」那一跑量到的还是「加上去」的世界 ⇒ 由此推出的影响面、分类、三条路的权衡**全部作废**。
配套的检查很便宜：**报任何 CLI 读数之前，先核那支 exe 的 mtime 比改动新**
（`cargo test --lib`／`cargo check`／`build-release.cmd` 都不会动它）。

## 2026-12-11（十）「宣告 ⇒ 执行期代入」：**这棵树答不了，而两族的程式都与原作的像素矛盾**

先讲量的是哪个产物：这一格问的是**原作（Unity 执行期）**，不是我们的 CLI 也不是读卡器
⇒ **跑我们的产物答不了它**。这棵树里对它的依据读出来是**我们自己注解里的论断**
（`head_body.rs:461-484`、`face_texture.rs:991`），引的是 **bundle 的宣告**（`deftex=white`）
⇒ 「宣告 ⇒ 执行期真的绑那张」从来没量过，而我们一路把两者当同一件在用。

可量的是**后果链**，两族的程式都读了（都是装机 DXBC 的逐字转写）：

| 族 | alpha 测试 | 输出 | 代入宣告的白（a=1）之后 |
|---|---|---|---|
| `toon_eyew_lod0` | `clip(_MainTex.a < 0.5)`（`ForgeEyeWhiteLodProgram.inl:11-13`） | `rgb = 1 × _Color`，`o0.w = _MainTex.a`（`:29/:31/:32`） | **画出不透明的一圈 `_Color`**（kage 的 `_Color` 是 `skinMainColor` ⇒ 暖） |
| `KKUTS` | `min(_MainTex.a, Texture18…) − _Cutoff < 0 ⇒ clip`（`KKUTSProgram.inl:19-28`） | `rgb = _MainTex × ((_Color−1)+_ColorMask) × _BaseColor`（`:403-412`），**`o0.w = 1.0` 常数**（`:687`） | **会画**；`_ColorMask` 落空代黑 ⇒ `rgb ≈ skin−1` 截断 ⇒ **近黑**；遮罩若是白 ⇒ `rgb = skin`（暖） |

（更正我自己同一轮内的误读：`:28` 不是「alpha ≠ 0 就丢」，而是 `min(_MainTex.a, 遮罩) < _Cutoff` 的
正常 alpha 测试；`o0.w` 是常数 1，**不**取自 `_MainTex.a`。）

⇒ **两族在「代入宣告的白」之下都画不出 B 线量到的东西**：
淡紫三张（`toon_eyew_lod0`）会是暖环而量到的是脸贴图的化妆层；
白三张（KKUTS）会是近黑或暖而量到的是纯白。
⇒ **这个前提与原作自己的像素在两族上都矛盾** ⇒ 它很可能是假的（执行期代入的不是那张），
或者**原作根本没把这两个部件送进画面**。
⇒ 最便宜的下一刀在**原作那一侧**：那两个部件在原作的部件表里是不是 `active`／可见
（B 线的 `parts.tsv` 已经有这一栏，`namida` 那一列就是这样查掉的）——**那是 B 线那一半，不是我的**。
而我这一侧能确定的是：白三张的脸贴图**零个** B 最高像素（近白）、淡紫三张有那层化妆
⇒ **「部件没画、露出脸贴图」一条就同时解释两组**，而它要的证据正是上面那一栏。

## 2026-12-11（十一）同一把尺换颜色去扫：**那条规则只解释淡紫三张，白与黑都不在脸贴图里**

把淡紫那次成功的那把尺（扫**我们自己合成的** `head.png`）换颜色，限定在淡紫那次量到的环位置
bbox（x=332..692、y=6..178，1024²，每 2 px 取样 ⇒ n=15747），三轮各自带另两组当反面控制：

| 卡 | 近白(≥250,250,250) | 近黑(≤12,12,12) | 近淡紫 | bbox 内中位 RGB | 原作环色 |
|---|---:|---:|---:|---|---|
| c01 | **0** | 0 | 0 | (158,101,99) | 纯白 |
| c02 | **0** | 0 | 0 | (158,101,101) | 纯白 |
| c10 | **0** | 0 | 0 | (191,157,152) | 纯白 |
| c04 | 0 | 0 | **7375** | (173,159,191) | 淡紫 ✔ |
| c05 | 0 | 0 | **7375** | (173,159,191) | 淡紫 ✔ |
| c11 | 0 | 0 | **7375** | (173,159,191) | 淡紫 ✔ |
| c07 | 0 | **0** | 0 | (158,101,101) | 纯黑 |
| c09 | 0 | **0** | **7375** | (173,159,191) | 纯黑 |

⇒ 三件：
1. **近白在白那三张上是 0、近黑在黑那两张上也是 0**
   ⇒「那块区域看到的全部来自脸贴图里烘好的层」**对白族与黑族不成立** ⇒ **不是一条规则解释八张**。
2. 淡紫那一族复现（c04 c05 c11 的命中数与中位色**逐位相同** ⇒ 像是同一层共用的化妆贴图）。
3. **c09 的脸贴图里也有那层淡紫，而原作在那里是纯黑**
   ⇒ 连「脸贴图里有 ⇒ 画面上看得到」都不成立：c09 有东西盖在它上面，
   而那正好是我们模型里会画、且写入路径已证的 **slot 0 笔画（`eyelineColor`=黑）**。

⇒ 规则覆盖 **3/8**。白族与黑族的颜色既不在脸贴图里、也不是 kage 的 `_Color` 给得出的
（那两族的 `_Color` 候选全是暖的，已量）。照「有一组对不上就照实报、别替它圆」：
**不谈可见性那把刀，也不先量分母** —— 规则不成立时分母量的是错的东西。

**一个正分要标出来**：c09 的脸贴图里也有那层淡紫，而原作在那里是**纯黑**
⇒ 它被 **slot 0 的笔画（`eyelineColor`=黑）**盖住，而那一格是我们模型里**唯一被原作像素正面确认**的一格
（prefab authored `_Color` 是白、观测是黑 ⇒ 黑只能来自游戏那一写）。

## 2026-12-11（十二）四面规矩（先放在这个档，共用档干净再搬）

`Docs/MEASUREMENT_RULES.md` 与 `Docs/ERROR_LOG.md` 现在都带着**别条线未提交**的改动，
`git commit -o` 会把人家的一起提交 ⇒ 照 AGENTS.md「不乾淨就等他們提交、**或把那段話先寫在自己的文檔裡**」
先写在这里。写两次比丢掉便宜。

### 规矩一：仪器会漏进被量的东西里 —— 探针要有「加上去／撤掉」两跑一致

- A 线 2026-12-11：为了回答「kage 材质是不是真在 index 1」，在开卡路径上列举
  `renderer_material_slot(ids, 0..6)`。读数对（12 张全是两个槽），但整套测试从 1 支红变 **13 支**；
  退回我自己那一个档就全绿、改回来又红 ⇒ **对不存在的槽做查询会扰动被比对的状态**。
- B 线同日：变体用 CVar（`HideParts`）控制，而 CVar **活过了那一张卡** ⇒ 下一张的「普通」图已经是藏著的。
⇒ **任何探针（新 log、新查询、新变体旗标）落地前跑两次：加上去一次、撤掉一次，两次的被量量必须一致。**

### 规矩二：开卡路径上多问一个问题，不是「读而已」

它改变了**卡的入场条件**：`okLt` 多一条没人答得出的问题 ⇒ 既有 OK 卡与工作卡开不了。
同日那条从未提交的探针就是这样让另一条线的实机整趟开不了卡的。
⇒ 推论：**共用工作树里未提交的改动不只污染测试读数，还污染别人正在跑的产品路径**；
一支只在自己机器上的探针，在别人眼里就是产品的行为。
⇒ 配套：**「不报错」有两种做法 —— 一种只放宽入场（`okstrict::optional`，转换照旧录答案），
一种连记录都不做了（`okstrict::scanning`，转换时标成「树的、不进卡」⇒ 新卡也录不到）。
症状一样，后果相反。**

### 规矩三：两跑一致只有在「你改的东西真的在你跑的那个产物里」时才成立

| 要量的东西 | 跑的是哪个产物 | 要先重建什么 |
|---|---|---|
| `cargo test --lib` | Rust lib | `cargo build --lib` 自带 |
| `ok_cards.lua verify`／任何 CLI 读数 | **`ok-extract.exe`** | `cargo build --release --bin ok-extract`（`--lib` 与 `build-release.cmd` **都不建它**） |
| 读卡器／Studio／实机 | UE 连结的静态 lib | `build-release.cmd` ＋ UE 两个目标 |

⇒ **报任何 CLI 读数之前，先核那支 exe 的 mtime 比改动新。**
同日的代价：撤了探针、跑了 lib 测试、建了 UE，却没重建 exe
⇒「撤掉之后」那一跑量到的还是「加上去」的世界 ⇒ 由它推出的影响面、分类与三条路权衡全部作废。

### 规矩四：前提量不到时，去量它的后果链

把前提在**每一个**分支上的预测推出来，逐一对观测；**所有**分支都矛盾 ⇒ 前提死，而你一次都没碰它本身。
同日的实例：「Unity 执行期代入宣告的那张白」在 `toon_eyew`（⇒ 暖环）与 KKUTS（⇒ 近黑或暖）
两族的预测都与原作像素矛盾 ⇒ 前提死，而我从头到尾没有去量 Unity 的执行期。

## 2026-12-11（十三）「写入没落上」这个理由被读数反对：ME 根本不写 `_Color`，而实例是同一批

> **⚠「遮罩=1 且 `_Color`=1」这个逼死作废（见「二十三」）**：它的前提是遮罩落空代**白**，
> 而遮罩宣告是**黑**，且公式是**以遮罩为权重的 lerp** ⇒ 遮罩=0 时结果**就是** 1（纯白），
> 两项都不必为 1。下面保留原样只为留下记录。**控制那一句仍然成立**（三张肤色互异而输出逐位相同），
> 而二十三节给了它机制：`_Color` 的权重是 0、根本不进输出。

协调者的代数我同意：原作在 c01 c02 c10 是正好 `(255,255,255)` ⇒ `out=1`，
而 `_MainTex`（代入宣告白）=1、`_BaseColor`（ME XML 预设）=1、颜色不可能 >1
⇒ **遮罩=1 且 `_Color`=1**，两项同时被逼死。控制也成立：那三张的肤色**互异**而输出是**逐位相同**的纯白
⇒ 环色与卡的肤色无关。

但「为什么是 1」这一步，这一轮的读数**反对**「游戏那笔写入在 ME 换 shader 之后没落上」：

| 环节 | 读数（KK 反编译，唯读） |
|---|---|
| ME 的属性命名 | **补 `_` 前缀**：`HasProperty("_" + propertyName)`、`SetColor("_" + propertyName, …)`（`MaterialAPI.cs:263-282`） |
| KKUTS 的 XML | 118 个 `<Property>`、93 个带 `DefaultValue`，**没有 `Name="Color"`** ⇒ **ME 从不写 `_Color`**；`MainTex`／`ColorMask` 有宣告但**没有 DefaultValue** ⇒ `SetShader` 的贴图分支 `continue` 跳过 ⇒ `_ColorMask` 维持未设 |
| `SetShader` | `val.shader = value.Shader`，作用在**既有材质**上（`:604` 起）；KKUTS 宣告 `_Color` ⇒ Unity 按名字**保留**它 |
| 材质实例 | `GetMaterials` 回 **`renderer.materials`**（`:75-78`）⇒ 与 `ChaControl` 写入的是**同一批实例** |

⇒ 每一个量到的环节都说 **`_Color` 留着 `skinMainColor`（暖）** ⇒ 与代数要的 `1` 硬碰
⇒ **白族还不能算结案**，缺的是「为什么那个写入没有到达现在在画的那个材质」。
能给出 `_Color=1` 的唯一已量候选仍是那个巧合：kage 的 **prefab authored `_Color` 恰好在
c01 c02 c10 上是 `(1,1,1,1)`**（其余五张 `(0.941,0.855,0.830)` 暖）⇒ 3/3 对上白族。
下一刀最便宜的是**把那个巧合的分母撑大**：在更多卡上量「kage 的 authored `_Color` 是白」与
「kage 被 ME 切成 KKUTS」这两件的共现率；共现 ⇒ 机制在那条路上，不共现 ⇒ 巧合，另找。

## 2026-12-11（十四）`fb4063ac9`（折叠改 first-wins）之后，**分族原样成立**

痛点线把 `card.rs` 四个折叠点从 last-wins 改成 first-wins（原作读取端取第一列）。
那一刀会动摇我这一格的**分族依据**（kage 的 shader 是 KKUTS 还是 `toon_eyew_lod0`），
因为同身分重复正是「shader 名字取错」的形状（它的实例：C092 原作 `KKUTS`／我们 `main_opaque`）。
⇒ 用含那一刀的 exe（05:50:51，规矩三的那条检查）**只重量这一件**，其余旧读数不重取：

| 卡 | 眼线相关的 ME 切换 | kage 实际 shader |
|---|---|---|
| c01 c02 c10 | kage → **`KKUTS`**，`registered=true` | **KKUTS**（与修前相同） |
| c04 | **没有**眼线 ME 切换 | prefab `toon_eyew_lod0` |
| c05 c11 | 只有 slot 0 → `Az/StandardAlphaAlt`，**`registered=false`**（被拒） | kage 仍是 prefab |
| c07 c09 | **没有**眼线 ME 切换 | prefab（黑族吃 slot 0 的 `eyelineColor`） |
| 其他 | c03 slot0→`KKUSS`、c06 kage→`Shader Forge/main_alpha`、c08 两槽皆被拒、c12 两槽→`KKUTSeyew` | — |

⇒ **白／淡紫／黑三族的分界不是 last-wins 取错的产物。**

### 规矩五：从权威来源正确读出的推论，也还是推论

`fb4063ac9` 是**从反编译逐字读出碰撞规则**、据以推论「同身分重复按构造不可能」，**然后被真卡推翻**
（CrowdAPNG 71577 列里同身分重复 304、真冲突 38；本机原作卡 378／69）。
⇒ 这是「我们自己文档里的否定都只是断言」那条的第四个实例，而且来源是反编译、不是我们的注解。
我这一格压着的两个同类推论：**「ME 换 shader 会重建材质」已被读数否掉**
（`GetMaterials` 回 `renderer.materials`，与 `ChaControl` 同一批实例）；
**「执行期代入等于宣告」仍未量**，而上一节正是用「量它的后果链」绕过它。

## 2026-12-11（十五）`cf_O_eyeline` 的 submesh 数：**1**，而那个「原作从不画 slot 1」的说法死在这里

一次性的跑（只印**结构上已有**的数字、不新增任何查询 —— 这正是 12-11 那条探针与这次的区别；
量完撤掉并重建，两跑一致：同一张卡的部件数 22 = 22）：

```
OKSUBMESH eyeline name=cf_O_eyeline submeshes=1 ranges=[(0, 1716, 0)] verts=364 indices=1716
```

c01 c04 c07 三张逐字相同（364 verts 与 B 线的读数对上），而材质槽是 **2**。
⇒ 形状是「材质数 > submesh 数」，**而 Unity 对它的做法是把多出来的材质再画一次到最后一个 submesh 上**
（原作双 pass 描边的惯用手法，也是我们自己两条注解写的：`head_body.rs:111`、`accessories.rs:1306-1308`）
⇒ **slot 1 在原作是会画的，不是从来不画** ⇒ 「原作不画 kage ⇒ 化妆层透出来」这条**死**。
（而它本来也过不了另一半：若 slot 1 从不画，白族的纯白只能来自 slot 0，而 slot 0 吃 `eyelineColor`=黑。）
⇒ 注意这两条注解本身仍是**断言**（规矩五），只是这一次它与「白族的白」这个独立观测一致。

## 2026-12-11（十六）那 11 笔被拒的 ME 切换：**6 笔是预期缺口、5 笔可疑**，而且自带控制

49 笔切换 / 38 笔 `registered=true` ⇒ 11 笔被拒，理由全是 `tree-no-usable-registration`（10）
＋ `tree-cached`（1，c08 对同一决定的快取命中）。按与 KKUSS 同一个方法查注册（扫全部 86 个 zipmod 的 manifest）：

| 目标 shader | 被拒 | 注册它的 archive | 判定 |
|---|---:|---|---|
| `xukmi/HairPlusTess` | 4（c03×2、c09×2） | **0** | 预期缺口（mod 不在，原作也载不到） |
| `Az/StandardAlphaAlt` | 2（c05、c11） | **0** | 预期缺口 |
| `xukmi/SkinPlus` | 1（c08） | **1** `[xukmi][KK] Vanilla Plus v1.3.1.zipmod` | **可疑** |
| `xukmi/EyeWPlus` | 4（c08，含 1 笔快取） | **1** 同一个 zipmod | **可疑** |
| 控制：`xukmi/MainAlphaPlus` | 0（**接受** 4 笔） | **1** 同一个 zipmod | 证明那包读得到、注册可用 |

⇒ 差别是**逐 shader 名**的，不是「那一包读不到」⇒ 那 5 笔要查（而 R14 (3) 的前例正是
**我们自己手写的拼法让 KK 树上一笔都不跳过**，也就是拒绝谓词曾经是错的）。
**先报分母与理由，没有动谓词。**

## 2026-12-11（十七）cull 那条假设死了；而那 11 笔 = 6 预期 ＋ 1 一致 ＋ **4 笔过时的拒绝**

### 一、kage 不是 front-cull 的描边第二 pass

读库里**已经存在**的 `shader_states.json`（679 个 shader，mtime 11-03，**没有写库**）：

| shader | cull | outline pass | zwrite | queue |
|---|---|---|---|---|
| `Shader Forge/toon_eyew_lod0`（kage 的 prefab shader） | **2＝Back** | **false** | **0** | **3000** |
| `KKUTS` | **2＝Back** | true | 1 | 2450 |
| 对照 `Shader Forge/main_alpha` | 0＝Off | true | 1 | 3040 |
| 对照 `Shader Forge/toon_nose_lod0` | 2 | false | 0 | 3000 |

⇒ **两族 cull 相同（都是 Back）**，而且有 outline pass 的是 **KKUTS、不是 kage 那一族**
⇒ 「slot 1 是 front-cull 的描边第二 pass、被正面几何遮住」**不成立**。
⇒ 这组读数掉出的两个**真实**差异是 **queue 与 zwrite**：
kage 那族在 **3000（透明队列）且 `zwrite=0`**，KKUTS 在 **2450、`zwrite=1`** —— 下一个候选在这里。

### 二、那 11 笔：两条路，而其中 4 笔的拒绝已经过时

| 名字 | 笔数 | Rust 侧理由 | UE 那张表 | 判定 |
|---|---:|---|---|---|
| `xukmi/HairPlusTess` | 4（c03、c09） | `tree-no-usable-registration` | 无 | **预期**（0 个 archive 注册） |
| `Az/StandardAlphaAlt` | 2（c05、c11） | 同上 | 无 | **预期**（0 个 archive） |
| `xukmi/SkinPlus` | 1（c08） | **手写族规则**：`xukmi/*` 除 `MainItemPlus` 一律 `usable=false`（`accessories.rs:663`） | **无**配方 | 与它自己写的前提一致（「要先有 UE 程式」） |
| **`xukmi/EyeWPlus`** | **4**（c08，含 1 笔 `tree-cached`） | 同一条族规则 | **有**：`KKRuntimeSharedMaterial.cpp:271` → `XukmiEyeWhite`（`:724` 另有它的 vertex program） | **过时的拒绝**：那条族规则的前提已经满足 |

而 `MainAlphaPlus` 为何过得去也量到了：它走另一条具名路 **`why=xukmi-standin`**（3 笔 standin ＋ 1 笔 `memo-hit`）
⇒ **不是同一个谓词自相矛盾，是两条路**；两张表的不同步方向与预期相反
（**UE 有而 Rust 拒**，不是 Rust 有而 UE 漏）。
⇒ 11 笔 = **6 预期 ＋ 1 与前提一致 ＋ 4 过时**。**没有动谓词。**

## 2026-12-11（十八）queue／zwrite 那条后果链：**第一半死（结构＋几何都死），第二半站得住**

### 一、第一半（淡紫三张被深度拒掉）：结构上先死

在淡紫那三张上，`cf_O_eyeline` 的两个材质槽**用同一个 shader**（`toon_eyew_lod0`；c04 根本没有眼线 ME 切换，
c05 c11 的切换只落在 slot 0 而且被拒）⇒ 两槽的 **queue（3000）、`zwrite`（0）、`ZTest`** 完全相同，
而且画的是**同一批三角形**（`submesh=1`、1716 indices，kage 是 stroke 的复制）
⇒ **深度／队列不可能把 slot 1 藏起来而让 slot 0 画出来**：要么两个都过，要么两个都被拒。

### 二、而几何量出来它根本没被拒

从 `--posed-objs` 的 OBJ 量（c04）：`cf_O_eyeline` 364 verts、`cf_O_face` 2695 verts；
眼线 bbox `x −0.0630..0.0630  y 1.4718..1.5113  z 0.0291..0.0658`；
取样 46 个眼线顶点、各找最近的脸顶点比前后：**46/46 眼线更靠前**，平均 z 差 **+0.00015**
⇒ 那片几何**在脸前面**，`ZTest LEqual` 会过 ⇒ **不是被脸的深度拒掉**。
⇒ 第一半**死**（结构与几何两条都死），而且这组数字也把「共面／略在其后」那个前提量掉了。

### 三、第二半（白族）与读数相容，但它只是半条

白族正好满足「两槽状态不同」：slot 1 被 ME 换成 **KKUTS（queue 2450、`zwrite=1`）**、slot 0 仍是
`toon_eyew_lod0`（3000、0）⇒ slot 1 在更早的队列画并写深度 ⇒ 盖在 slot 0 的黑笔画之上
⇒ 与 B 线量到的**纯白**一致（而它的输入全在预设：遮罩=1、`_Color`=1）。
⇒ **这条机制解释白族、不解释淡紫**，与前几轮一样是半条。

### 四、淡紫那三张还缺的那一个读数（B 线手上就有）

> **原作在 c04 c05 c11 的眼线位置，到底有没有那道黑色笔画（slot 0）？**

- **有** ⇒ 几何过了深度、slot 0 画得出来 ⇒ slot 1 没有理由被藏 ⇒ 这一族的成因不在渲染状态；
- **没有** ⇒ 整片 `cf_O_eyeline` 在原作都没画出来，问题换成「为什么整片不画」（而那与我们**画了**它矛盾）。

### 五、这一类论证自己成一类：**结构性的杀法**

第一半是**从结构**（同 shader ⇒ 同 queue／zwrite／ZTest；`submesh=1` ⇒ 同一批三角形）杀掉的，
**不需要任何新读数**就削掉一整族「渲染状态」机制 —— 比再跑一轮量测便宜得多。
与「量后果链」（规矩四）并列：后果链要跑读数，结构性杀法只要两个已知事实互相矛盾。

## 2026-12-11（十九）那个前提的形状：现在是这一格唯一还站着的候选

我们一路把两件事当成同一件在用：

> **A：bundle 里宣告的 `deftex`**（`shader-prop` 读到的那一栏，例如 `toon_eyew_lod0` 的 `_MainTex deftex=white`）
> **B：Unity 在执行期拿给一个 `SetTexture(prop, null)` 之后的属性的那张贴图**

而「两族都用 A 的白」已经被后果链证明与原作像素矛盾（淡紫三张会是暖环、白三张会是近黑或暖）
⇒ **A = B 这个等号是错的**。B 线那一答（原作那三张看不看得到 slot 0 的黑笔画）会决定它错成什么样：

| 若执行期代入的是 | `toon_eyew` 的后果 | 对得上吗 | **附带的矛盾（不要跳过）** |
|---|---|---|---|
| **透明（a=0）** | `_MainTex.a < 0.5` ⇒ 整片被裁 ⇒ slot 1 不画 ⇒ 淡紫露出 | 淡紫 ✔ | **c07 c09 的 slot 0 也落空、也该被裁，而它们的黑环看得到** ⇒ 这一支还欠一个解释 |
| 黑（a=1） | 不被裁、`rgb = 0 × _Color` ⇒ 画出**黑**环 | 淡紫 ✘ | — |
| 灰／其他 | `rgb = 灰 × _Color` ⇒ 暖灰环 | 淡紫 ✘ | — |
| 属性没绑、采样成 0 | 同「透明」 | 淡紫 ✔ | 同上那个矛盾 |

⇒ 目前唯一能解释淡紫的那一支，**同时与黑族的观测矛盾**；两半都要成立才算机制。

## 2026-12-11（二十）`EyeWPlus` 那 4 笔：影响面与「去掉重复」的修法提案

### 一、两张按名字走的表，漂移是**双向**的

| | UE 那张配方表（`KKRuntimeSharedMaterial.cpp`，**11 个名字**） | Rust 那侧（`accessories.rs:649-665`） |
|---|---|---|
| 形状 | 逐名字的字串比对：`KKUSS`／`KKUSSalpha`／`KKUSShair`／`KKUSSitem`／`KKUTS`／`KKUTSalpha`／`KKUTSeye`／`KKUTSeyew`／`KKUTShair`／`KKUTSitem`、**`xukmi/EyeWPlus`** | **族规则**：`xukmi/MainItemPlus` 查 DXBC、其余 `xukmi/*` 一律 `false`、其他查 legacy DXBC；另有一条具名路 `xukmi-standin` |
| `xukmi/EyeWPlus` | **有**配方（`:271` → `XukmiEyeWhite`，`:724` 有 vertex program） | **拒**（族规则）⇒ **过时** |
| `xukmi/MainAlphaPlus` | **没有**配方 | **接受** 4 笔（`why=xukmi-standin`）⇒ 另一个方向的漂移 |

### 二、影响面（结构那一半；不动程式，从既有日志读）

那 4 笔若被接受，c08 上改变的是 **3 个材质 4 笔**：`cf_m_sirome_00`×2、`cf_m_mayuge_00`、`cf_m_eyeline_kage`
⇒ 走 UE 的 `XukmiEyeWhite` 配方，而不是维持 prefab shader。
（`cf_m_eyeline_00_up` 的 `xukmi/SkinPlus` **不在这一刀内**：UE 无配方 ⇒ 与族规则自己的前提一致。）
12 张代表卡里**只有 c08** 命中；更大的分母（101 张 CrowdAPNG 里有多少张 ME 要 `EyeWPlus`）还没量。

### 三、修法提案（**不落**，等协调者裁）

照「一个拼法、没有第六个清单」：
1. **首选 —— 从 UE 那份名单导出**：Rust 侧的 `usable` 对 `xukmi/*` 改成「**出现在 UE 配方名单里**就按 DXBC 判，否则 false」，
   名单放**一个共同来源**（一份双方都读的资料档），而不是在 Rust 里再手写一次。
2. **退一步 —— 一道钉住两份一致的门**：Rust 测试解析 `KKRuntimeSharedMaterial.cpp` 的
   `AdditionalShader.Equals(TEXT("…"))`（11 个名字），与 Rust 侧的接受集合比对，不一致就红；
   **反面臂**：从任一侧拿掉一个名字 ⇒ 门要红。成本低、无执行期代价，而且把**无声漂移**变成红灯。
3. 两者都要带 `cargo check`（两种 feature）＋ UE 两个目标 ＋ debug 跑一次（动到共用码）。

## 2026-12-11（二十一）`_Cutoff` 那条死（预测 B）；而**绘制顺序**与**贴图绑定**是新的已量事实

**预测写在量之前**（规矩四，互斥两支）：A＝kage 的 `_Cutoff` > 1 或其 alpha 输入恒被裁 ⇒ 一个数字解释八张；
B＝kage 的 `_Cutoff` 与 stroke 相同 ⇒ 这条死。**结果是 B。**

一次性的跑（只印 `MeshMaterial` 上已有的 `floats`／`tex_slots`／`keywords`／`render_queue`，不新增查询；
量完撤掉重建，两跑一致：c01 的部件数 22 = 22；exe 06:16:48）。八张卡（白 c01 c02 c10／淡紫 c04 c05 c11／黑 c07 c09）：

| 读数 | slot 0 `cf_m_eyeline_00_up` | slot 1 `cf_m_eyeline_kage` |
|---|---|---|
| `_Cutoff` | **0.5** | **0.5**（八张逐字相同）⇒ **预测 B** |
| `_alphaTest` | 0.5（**c07 例外：0**） | 0.5（八张全同） |
| **材质自己的 `render_queue`** | **2903** | **2902** ⇒ **kage 先画、stroke 画在它上面** |
| prefab 贴图槽 | **`tex=[]`** | **`tex=[]`** ⇒ prefab 里两个都**没有贴图** |
| 混合状态 | `_SrcBlend=1`(One)、`_DstBlend=10`(OneMinusSrcAlpha)、`_Mode=3`、`_ALPHAPREMULTIPLY_ON`、`_ZWrite=0` | 同上 |
| shader | `Shader Forge/toon_eyew_lod0` | 同上（白族被 ME 换成 KKUTS） |

### 这组读数改掉了什么

1. **`_Cutoff` 不是差别**：两个材质、八张卡，同一个 0.5 ⇒ 「kage 被自己的 `_Cutoff` 裁掉」**死**。
   （而旧那条「`_Cutoff 0.5`」没写明材质 ⇒ 本来就不能当 kage 的值用：**一个属性值是你量的那个材质上的值**。）
2. **绘制顺序是新的**：kage **2902**、stroke **2903** ⇒ 原作里 **kage 先、stroke 后**，
   与 B 线量到的「深色细带**压在**淡紫上」一致 ⇒ 淡紫要露出来，只需要 **kage 在那片区域贡献为零**。
3. **两个材质在 prefab 里都没有贴图**（`tex=[]`）⇒ 执行期只有 **slot 0 被游戏写进一张**
   （`ChangeSettingEyelineUp` 的眼线 RT），**slot 1 从头到尾没有人给它贴图**
   （`UpdateEyelineShadowColor` 只写 `_Color`）⇒ **在前提 3（同 shader／同状态／同几何）之下仍然存在的唯一不对称，是贴图绑定。**
4. 混合是 **premultiplied One／OneMinusSrcAlpha、不写深度**：一张 `a=0, rgb=0` 的代入会让该片**完全不改变背景**
   —— 不需要 clip 就看不见。这与「落空代入并不阻止绘制」（前提 2）不冲突，因为**那两个「落空」不是同一件**：
   c07 c09 落空的是**我们**对 ME 指定贴图的解析，而游戏那侧 slot 0 仍有它自己的 RT。
5. **而淡紫仍未解释完**：`toon_eyew_lod0` 宣告的是 `_MainTex deftex=white`（已量）⇒ 代入白 ⇒ `a=1` ⇒ 画得出来 ⇒ 暖环，与淡紫矛盾。
   （**原本这一行还写著「白族要 `_MainTex=1 且遮罩=1` ⇒ 两族要求的代入互相反向」—— 那一半作废**，
   见「二十三」：KKUTS 的公式是**以遮罩为权重的 lerp**，遮罩宣告黑 ⇒ 白族用**同样的宣告白**就给出纯白
   ⇒ **两族要求的代入其实一致**，只是 `toon_eyew` 那侧用它会画出暖环，所以仍与淡紫矛盾。）
6. 一个单卡离群值记下来：**c07 的 slot 0 `_alphaTest=0`**（其余七张 0.5），而 c07 正是黑族。

### 规矩七：**「我们没解析到那张贴图」≠「那个属性上没有绑贴图」**

前者是我们这侧的结果，后者是游戏那侧的状态。把两者当同一件，推导会**凭空多出一个反例**
（12-11：c07 c09 的 slot 0 在我们这侧落空，被当成「游戏那侧也是 null 却画得出来」，
于是得出「落空代入不阻止绘制」—— 而游戏那侧 slot 0 始终有它自己的眼线 RT）。
这与规矩「宣告 ≠ 执行期代入」是同一个混淆的另一面。

## 2026-12-11（二十二）那句「空槽采样为 0／新材质吃新预设」的两半，**各自死在一个读数上**

| 半 | 读数 | 结果 |
|---|---|---|
| 「ME 新造的材质吃 KKUTS 宣告的预设」⇒ 纯白 | KKUTS 宣告：`_MainTex deftex=white`、**`_ColorMask deftex=black`**、`_Color def=1,1,1,1`、`_BaseColor def=1,1,1,1`（`--oklib shader-prop … KKUTS`，覆盖率 `bundles=1`，就是那个 KKUTS zipmod）⇒ 代进 `KKUTSProgram.inl:403-412`：`rgb = 1 × ((1−1) + 0) × 1 = 0`，而 `o0.w = 1.0` 是常数（`:687`）⇒ **不透明的黑** | **死**（与量到的纯白矛盾） |
| 「ME 换 shader 是从新 shader 造一个新材质」 | `MaterialAPI.cs:626`：`Material val = objectMaterials[i]; int renderQueue = val.renderQueue; val.shader = value.Shader;` —— 作用在**既有**材质上；该档里的 `new Material(` 只有 `:68`（**Projector** 专用）与 `Export.cs:149`（导出） | **死**（没有新材质） |

⇒ 两半都不成立 ⇒ 「序列化材质的空贴图槽采样为 0、而新材质吃新预设」这句话**不能解释白族**。
（它的淡紫那一半仍然只需要「空槽贡献为零」，但那是前提 A≠B 的一个未量取值，不是已量事实。）

### 顺带：ME 的切换会**保留 render queue**

`:628-633`：`value.RenderQueue` 没给而 `preserveRenderQueue` 成立时 `val.renderQueue = renderQueue`
⇒ 被换成 KKUTS 的 kage **很可能仍是 2902** ⇒ 仍先画、stroke（2903）后画
⇒ 与 B 线看到的「白环 ＋ 压在上面的深色细带」一致。

### 规矩八：**一个名字是你用的那张索引表给的名字**

（别条线 2026-12-11 的实例：一律用 `bind_body` 当骨名表，而 `part.bone_idx` 的索引空间跟著
`part.skel_kind` 走 ⇒ 印出「舌头挂在左前臂」。**数字全对，错的只有名字**，而
**一张错的索引表不会报错，它会给你一份格式完全正确的答案**。）
⇒ 配套：**凡按索引取名字／取属性的读数，要同时印出「用的是哪张表」**。
与规矩「一个属性值是你量的那个材质上的值」同族。

#### 自证：槽号那三张表，没有错位（靠名字对上的）

| 表 | 它是什么 | 我哪个数字来自它 |
|---|---|---|
| 一 | `renderer_material_names_unity()` 的 per-renderer **有序材质名单**（该 renderer 的 `m_Materials` 顺序；memo 名 `renderer_materials`） | **两个都来自它**：slot0 = `mats.first()`（`unity.rs:5657`）、slot1 = `slots.get(1)`（`unity.rs:3938`）⇒ 同一张表、同一个索引空间 |
| 二 | B 线从 prefab 枚举的 `index0`／`index1` | 名字与表一**逐字一致**（`cf_m_eyeline_00_up`／`cf_m_eyeline_kage`，12/12 卡） |
| 三 | 原作 `materials[0]`／`materials[1]`（KK `ChaControl.cs:4122/4123`）；Unity 的 `Renderer.materials` 是同一个 `m_Materials` 顺序的执行期实例阵列 | 名字也对上：slot0 被 `ChangeSettingEyelineColor` 写＝`cf_m_eyeline_00_up`；kage 由「长度 ≥ 2」那道闸门守着 |

`parts.tsv` 的 1-based 是**显示偏移**，不是另一个索引空间；`cat 420`／`id 7426` 是 `get(cat,id)` 的**键**、不是位置索引；
`render_queue=2902/2903` 的那条读数本来就把 queue 印在**材质名旁边**。
**没有另加枚举探针**：枚举缺席槽会问出新查询，而那正是 12-11 那 13 个测试红的来源
⇒ 这一类自证改用「印出每个数字的来源路径」。

## 2026-12-11（二十三）**白族结案**：公式是以遮罩为权重的 lerp，而遮罩宣告是黑 ⇒ 纯白

### 先更正我自己的读数（它改变结论）

我先前把 KKUTS 的颜色链写成 `rgb = _MainTex × ((_Color−1) + _ColorMask) × _BaseColor` —— **读错了**。
原文（`KKUTSProgram.inl:403-411`，绑定由 `KKUTSBindings.inl:5/6/107/108/168` 核对）：

```
r10 = cb0[5] − 1                 // _Color − 1          (offset 80 = cb0[5])
r11 = Texture21.Sample(...)      // #21 = _ColorMask    (宣告 black)
r10 = mad(r11.xxx, r10, 1)       // ← 1 + mask.r × (_Color − 1)
… mask.y / mask.z 再往 cb0[71]=_Color2 / cb0[72]=_Color3 做两次同形 lerp …
r10 = r10 × cb0[4]               // × _BaseColor        (offset 64 = cb0[4])
r10 = r0  × r10                  // × _MainTex
o0.w = 1.0                       // 常数（:687）
```

⇒ 它是**以遮罩为权重、从 1 往 `_Color` 做 lerp**，不是把遮罩加进去。

### 于是白族关掉了，而且它解释了那个控制组

ME 把 kage 换成 KKUTS ⇒ `_MainTex` 未绑（prefab `tex=[]`，已量）⇒ 宣告 **white** = 1；
`_ColorMask` 未绑（XML 无 `DefaultValue`，已量）⇒ 宣告 **black** = 0
⇒ **三个颜色项的权重全是 0** ⇒ `r10 = 1` ⇒ ×`_BaseColor`（XML `1,1,1,1`）⇒ ×`_MainTex`(1)
⇒ **rgb = 1**，而 `o0.w = 1.0` ⇒ **不透明纯白** ✔
⇒ 并且 **`_Color`（＝游戏写的 `skinMainColor`，暖）的权重是 0、根本不进输出**
⇒ 这正是「三张肤色互异的卡给出**逐位相同**的纯白」那个控制组读数的机制。

### 作废的两节（不要再被引用）

- 「`out = 1` ⇒ **遮罩 = 1 且 `_Color` = 1**」那个代数**作废**：它的前提是遮罩预设为白，而遮罩宣告是**黑**。
- 「KKUTS 在全部预设之下给出**不透明的黑**」（本档二十二节第一列）**作废**：那是同一个读错的公式算出来的。
  二十二节第二列（**没有新材质**）不受影响，仍然成立。

## 2026-12-11（二十四）原作的 ME 换 shader **会套用 XML 的 `DefaultValue`**，而这把 R14 (4) 推回去重看

`MaterialAPI.cs:634-650`：换 shader 之后
`foreach (ShaderPropertyData …) { if (DefaultValue.IsNullOrEmpty()) continue; SetFloat / SetColor / SetTexture }`
⇒ **原作对每个带 `DefaultValue` 的属性都会套**；KKUTS 是 **118 个属性里 93 个带值**，
颜色链上带值的有 `BaseColor=1,1,1,1`、`Addcolor=1,1,1,1`、`HighColor=1,1,1,1`、
`1st_ShadeColor=0.85`、`2nd_ShadeColor=0.75`、`Is_LightColor_Base=1` 等；
而 **`MainTex`／`ColorMask` 没有 `DefaultValue`、`Color` 整个不在 XML 里** ⇒ 这三个维持原状
（正是上一节用到的那三个）。

⇒ **与 R14 (4) 的关系**：那一刀（`OK_ME_SWITCH_XML_DEFAULTS=1`）量的是
「**我们**套用 XML 预设之后画面 9/9 更远」⇒ 裁定不落。
现在这条读数说**原作是会套的** ⇒ 两者不矛盾，但 R14 (4) 的裁定要重看：
**更可能是我们套的方式不对（套了哪些、顺序、是否连未带值的也动），而不是不该套。**
这两件是同一批资料的两问，在帳本里要连着看。

### 规矩九：在我们这侧量到「有」是证据，量到「没有」只说明我们没有

淡紫那次能用「我们合成的 `head.png` 里有那层淡紫」当证据（逐卡复现）；
但「近白在白那三张上是 0」（`367ddfff2`）量的是**我们自己合成的**脸贴图
⇒ 它只说「**我们的**脸贴图那里没有近白」，**不能**排除原作那侧有
⇒ **白族「来自脸贴图」那个候选从来没有被真正排除过**（虽然二十三节已经用另一条路关掉了白族）。
与「一个 0 是你量的那个样本上的 0」同族，这次换池子换的是**哪一侧**。

## 2026-12-11（二十九）R14 (1)：`lookup_entry` 五个出口各自的读数（47 张开成功的 KK 卡）

### 那条分支的五个出口（`push.rs:822-879`，唯读）

| 出口 | 条件 | 结果 |
|---|---|---|
| ① | 卡点名的 zipmod**在**、而且有那一列 | 用 mod 的那列（正常） |
| ② | zipmod 在、**但没有那一列** | `ERROR KKEx entry missing` ＋ **跳过**（**不**退回原版目录：那会拿同号的原版网格冒充并盖掉错误） |
| ③ | 没有 zipmod，而命中的是**别的分类** | `other category` ＋ 跳过（号码碰撞，不是那件东西） |
| ④ | 没有 zipmod、同分类，而那列是**纯原版 bundle** | `missing mod part` ＋ 跳过（**原作也是把那件脱掉**：99999999 ⇒ 回预设） |
| ⑤ | 没有 zipmod、同分类，而那列**不是**纯原版 bundle | `vanilla stand-in` ＋ **真的穿上**（而且说出来，不静默） |

### 分母（291 张卡池里开成功的 **47** 张 KK 人物卡，逐张开、逐类数）

| 类别 | 笔数 | 命中卡数 |
|---|---:|---:|
| `outfit N item missing`（槽级报告） | **653** | **47／47（每一张都有）** |
| `missing mod texture` | 66 | 33 |
| **`other category`（③ 号码碰撞）** | **46** | **37** |
| `missing mod part`（④ 原作脱掉） | 38 | 13 |
| `vanilla stand-in`（⑤ 真的穿上） | **1** | 1 |
| `ERROR KKEx entry missing`（②） | 0 | 0 |
| `me shader list unavailable` | 0 | 0 |

**读数的限界**：653 笔里只有 **216 笔**被我的 `why=` 取到（全是
`no archive here declares its GUID`），其余 437 笔的尾巴没被这个正则吃到
⇒ **「why 分布」只覆盖 216/653**，不要当成全貌。

### 而这一轮我自己又造了一个假 0，当场抓到

第一遍我用 `cross` 当匹配词数「号码碰撞」那一类 ⇒ 得到 **0**。
而那条报告印的是 **`other category`**（`outfit_gaps.rs:268`）⇒ 正确数字是 **46 笔／37 张**。
同一遍还漏掉 `missing mod texture`（66／33）。
⇒ 与「101 张那个 0」同族，但错在**更前面一步**：不是分母里混进没量到的东西，
而是**仪器根本没对准那一类**。
⇒ **规矩**：数「某一类报告有几笔」之前，先从**印它的那一行程式**抄下行首字串，不要凭记忆写匹配词。

## 2026-12-11（三十六）主线收口条件的盘点（写完就停，不据它自己开新工作）

> ### 计数（**2026-12-11 晚：协调者撤回一笔归类後，重述**）
> **当前：9 (丙)**，而上一版报的「8 (丙)」已失效。这一轮的两次移动：
>
> | 笔 | 先前 | 现在 | 为什么动 |
> |---|---|---|---|
> | c12 的眉毛（清单补对） | (丙) | **(甲)** | 缺 mod 代入白 ⇒ 两侧同因（`7ed9e20e4`），**没有被撤回** |
> | 眉毛那道蓝线（7 张） | 一度 (甲) | **回到 (丙)** | B 线开阴影後整条眉毛变**深藏青／紫**，而原作是**灰眉＋只在下缘一道** ⇒ 「我们把它关掉了」讲不通，**因为打开也是错的** |
> | 淡紫那一圈（3 张） | 一度「暂 (甲)」 | **回到 (丙)** | 开阴影後是**暗李子色**（c04 (66,25,67)／c11 (67,19,54)／c05 (76,28,69)）：**色相对、暗约 3 倍、铺满整圈** |
>
> ⇒ **10 → 8 → 9**：c12 那一笔仍是 (甲)，而眉毛与淡紫**合成一笔 (丙)**（下面量到它们同一个成因）。
> 系统性仍剩 **2**（眼睑开合、色调），**(丙)7 是「读数已过期、待重拍」**，
> 而 **(丙)4（粉色亮面）已排除与阴影项有关**（B 线：开阴影後完全不变）。
>
> ### 而那一笔归进排除、**要被看见**（这一句**仍然成立**，只是范围缩小）：
> **无阴影画风把原作 `_shadowcolor` 画的那道笔画整条关掉**，影响 12 张里 7 张的脸。
> 这不是「阴影变淡」那种差异 —— 原作用那个属性画的是一道**看起来像线稿**的笔画。
> 使用者可能会说「我没打算连眉毛的细节一起拿掉」，而他要**看得到这个代价**才决定得了。
> ⇒ **一笔归进排除但被看见的差异，和一笔被忽略的差异，不是同一件事。**
> **而「关掉」只是其中一半**：打开之後我们画成**全域满强度**，所以它**同时**是一笔 (丙)。

> ### 一句话结论（2026-12-11 修正，原来那句**低估**了缺口）
> **唯一还没对上的画面差异是「眼线环」，涉及八张卡（c01 c02 c04 c05 c07 c09 c10 c11）；
> 其中六张的机制已经量清，另三张（淡紫 c04 c05 c11）还缺一个读数。**
> （c04 c05 c11 两边都算，所以是八张里的三张。）
> 其余全部落在「**已对齐**」或「**已声明的排除**」，而每一条都带它的 commit。
>
> **原来写的「只剩淡紫三张」是错的**：B 线的 12 张全量对照第一批回来，**c01 c02 在 HEAD 预设下也没有白环**
> （参考有）—— 即 264-151 的「arm off ⇒ 0/7 ring」⇒ **我们这侧现在根本不画那个眼线环**。
>
> ### 而这是一条方法：**一个「机制已量清」的格子放进「已对齐」之前，要先问「那画面现在对上了吗」**
>
> 这两个问题在读数里长得**很像**，而它们可以**一个绿、一个红**：
> 白族（KKUTS ⇒ 纯白）与黑族（slot 0 后画、吃 `eyelineColor`）的**机制**量清楚了、关掉了，
> 而**像素没有对上**，因为画它的那支臂（`OK_HEAD_DETAIL_TAKEN_OFF`）**预设关着**。
> ⇒ 我把「机制已量清」写进了「已对齐」那一栏，混了两件事（签核的是协调者，写的是我）。

使用者定的收口条件：**12 张参考卡在读卡器 vs KK 原作，同一正交相机、同一场景语意，
差异只来自使用者没装的 mod；缺口在同样缺的时候与原作一致；读卡器列出缺的 GUID；加上写明的排除。**

### 已满足／已对齐（各带来源）

| 条目 | 读数 | 来源 |
|---|---|---|
| 出口 ③ 跨分类命中 | 原作 `GetListInfo` 按 `(分类, id)` 查、任一层失败回 null，`ChaControl.cs` **13/13** 处呼叫都检查 null ⇒ 原作也跳过 ⇒ **对齐**；那 46 笔（37／47 张）是预期缺口 | `b476b3873` |
| 出口 ④ mod 不在而 id 是纯原版 | 原作把那件**脱掉**（99999999 ⇒ 回预设）⇒ 对齐；38 笔／13 张 | `717b18be1` |
| `other category` 那一行的语意 | 它是**我们那张平表**的性质（原作连这个概念都没有），而那一行现在**自己讲出来**，并保留 `part=` 标签供卡面向清单降级 | `8265d4892` |
| c08 的徽章 | 四件服装**全部 `emblem:[false,false]`** ⇒ 没有徽章槽 ⇒ 不会画 ⇒ **没有第二个缺口** | `af5634d96` |
| `653 笔 item missing`（47／47 张） | 收口成**一个预期原因＝使用者没装那些 mod**（两个发射点共用去重键 ⇒ 216／437 不是两种原因；`why` 只有一种值）⇒ **正是那条写明的排除** | `916cbfae3`／`b0cc1ae1e` |
| 缺 GUID 的清单本身 | 带原因的行 **216 → 451／653（69%）**（去重优先留带原因的那一笔），一行一槽、正反两向有测试 | `916cbfae3` |
| `EyeWPlus` 那 4 笔 | 两份手写清单的漂移修掉＋一致门（活性证明＋双向＋反面臂）；影响面 1／47 | `b7fcf5993`／`9130d08e9` |
（**眼线那两列已于 2026-12-11 移到下面「还开着」**：机制已量清 ≠ 画面对上了。）

### 已声明的排除

- **c03 的眼线与 c12 的鞋**：`KKUSS` 不在本机（86 个 zipmod 里 0 个注册），而我们自己的程式画得出来
  ⇒ **我们比参考更完整**，不是缺陷（`accessories.rs:534` 的注解原文）—— `ea8b276e7`；
- `EnableShadows=False` 的无阴影美术方向、贴地、污损不复制（既有排除，非本轮读数）。

### 还开着的，各带条件

| 条目 | 状态与条件 | 来源 |
|---|---|---|
| **眼线环：八张卡（c01 c02 c04 c05 c07 c09 c10 c11）我们这侧不画** | **唯一还没对上的画面差异**。机制已量清（白族 KKUTS ⇒ 纯白、黑族 slot 0 吃 `eyelineColor`），**而缺的是「让它画出来」那一步** —— 画它的那支臂（`OK_HEAD_DETAIL_TAKEN_OFF`）**预设关着**（B 线 12 张对照第一批：c01 c02 在 HEAD 预设下也没有白环，即 264-151 的 arm off ⇒ 0/7 ring） | `e7f049705`／`87168d53d` |
| 其中**淡紫三张（c04 c05 c11）**另缺一个读数 | kage 那个空 `_MainTex` 槽**在原作执行期**的取值；**不加探针、不动程式量不到** ⇒ 停住（这三张在八张之内） | `87168d53d` |
| **「让它画出来」是另一个决定，不在这一节的范围** | 那支臂预设关着有历史（它曾经发出错的颜色，`d085850d7` 才修好 rgb＝tint 那一半）。要不要翻成预设开取决于两件：①淡紫三张在臂开着时会不会画错（**现在会** —— 还缺那个读数）；②白族黑族那六张在臂开着时对不对。**②可以在不动产品的前提下量**（环境变数开臂、拍那六张、与参考比），**①不行** ⇒ 等 12 张拍完、(丙) 清单齐了再排优先级 | `d085850d7` |
| 第 4 步的 202 笔归因 | **不做**；**唤醒条件＝`why` 出现第二种值** | `916cbfae3` |
| 案一（名单只存一份资料档、C++ switch 由它生成） | **不排程**（门已收掉无声漂移那一半） | `9130d08e9` |
| **R14 (5)** | 贴图那一半**已修**；而 `_NormalDetail_ST` 与 `_NormalDetailScale` 两个写入仍落在**没人宣告**的名字上（见三十五）⇒ 两行改名级别，但「那个 ST 实际上有没有非预设值」**我没量** ⇒ 交协调者排 | 三十五 |
| `Forge/main_alpha` 那一笔（c06） | 有表可查、**单一个案**（表里没有 `_Color`）⇒ 不是一族 | `717b18be1` |

**这一节写完即停**：它的用途是让使用者一页看懂「主线离收口差什么」，不是派工单。

## 2026-12-12（一百七十九）曝险扫描的结果：**121 张里 2 张触发**，而第二张是一个**我们从来没看过的**缺陷

### 一、分母与触发（四处回退，`skipped=` 的笔数）

```
12 张参考卡 ＋ 8 张本机卡 ＋ 101 张 CrowdAPNG（4 ＋ 97）＝ **121 张**
:2059  > 0.04  头发 baseColor   ⇒ **1 张**（c12，4 个部件）  已查清、已修、臂挂着
:1919  > 0.05  瞳孔 baseColor   ⇒ **1 张**（C020，2 笔）     ⇐ **新**
:1980  > 0.15  肤色             ⇒ **0 张**
:1988  > 0.05  肤色第二色       ⇒ **0 张**
```
**C020 的实测**：`EYECOLOR skipped=pupil.baseColor value=[0.0, 0.0, 0.0, 1.0] sum=0`（两笔，左右眼各一）
**而同一张卡的肤色是正常的**（`SKINCOLOR picked=skinMainColor value=[0.99, 0.925, 0.901] sum=2.82`）⇒ **那两个闸互相独立地被验证了一次。**

### 二、而原作那一侧同样是**无条件**的

```
ChaControl.cs:3880  array2[i].SetColor(ChaShader._Color, base.fileFace.pupil[i].baseColor);
```
⇒ **一张黑瞳的卡，原作送 0；而我们跳过它、留着预设** ⇒ **我们画出一个不是黑的瞳孔**
⇒ **与头发那一格**完全同形****（原作无条件、我们有一个没有依据的下限、而只有「卡里那个值刚好近黑」时才看得见）。

### 三、所以这一族的状態

**四处里两处有具名的复现案例**（c12 的头发、C020 的瞳孔），**两处在 121 张上 0 触发**（肤色那两处）。
⇒ **而那个「一起带去拍板」的决定现在有两个确定的受益者，而不是一个。**
⇒ **而 C020 是 `CrowdAPNG` 那一批（KKS 衍生）** ⇒ **範围也更宽了一格：这不是只有 KK 参考语料才会碰到的事。**
⇒ **画面後果还没拍**（瞳孔的预设值是什麼、画出来差多少，要 B 线拍 C020 的眼部特写）。

**而这一笔是那个曝险扫描第一次**自己找到**一个缺陷**，而它只花了 121 趟 CLI 与四行诊断
⇒ **「未观察到」与「不存在」的差别，这一次用 97 张卡买了下来。**

## 2026-12-12（一百七十八）虹膜那三个输入的**来源侧**：两侧都从卡的 hlUp／hlDown 来，而 `_expression` 不在一般载入路上

### 一、原作那一侧（具名的行，读到的）

```
ChaControl.cs:4045  ChangeTexture(rendEye[i], mt_eye_hi_up,   fileFace.hlUpId,   MainAB, EyeHiUpTex,   ChaShader._overtex1, "")
ChaControl.cs:4081  ChangeTexture(rendEye[i], mt_eye_hi_down, fileFace.hlDownId, MainAB, EyeHiDownTex, ChaShader._overtex2, "")
ChaControl.cs:5500  material.SetFloat(ChaShader._isHighLight, value)        （每个 rendEye 一次）
ChaControl.cs:5581／5590  renderer.material.SetTexture(ChaShader._expression, value2)
```
⇒ **`_overtex1`／`_overtex2` 是卡的上／下高光（`hlUpId`／`hlDownId`）**，**而它们的属性名是在 `ChangeTexture` 的参数里具名的**，不是猜的。
⇒ **而 `_expression` 的写入点是 `:5581`／`:5590`（表情那一族，另有 `AhegaoPlugin` 改它的 offset）** ⇒ **不在一般的「载入一张卡」路上**
⇒ **所以三个候选里 `_expression` 在来源侧大致排除**（**要完全排除，还要确认那趟原作截图没有触发表情路径**）。

### 二、而我们这一侧：同一个来源，但走的是另一条路

`appearance/eye_overlay.rs:30-37` 的注解与 `applies()` 写着：
> **「the extra overlay slots are skipped on the iris, whose highlights come from the card's own hlUp/hlDown types instead (`appearance` 410/411)」**

⇒ **所以 `!applies("cf_m_hitomi_00","overtex1")` 不是「我们不送那张贴图」** ——
**它是「虹膜上不接受 ME 的 overlay 覆盖列，因为那两张由卡的 410／411 类型自己供给」**
⇒ **与原作 `:4045`／`:4081` 的来源（`hlUpId`／`hlDownId`）是同一个** ⇒ **这一条不是差异。**
⇒ **而「我们实际送到材质上的是哪四张、uniform 各是什麼」是落地侧，e-painpoints 从读卡器印**（分工：我答来源、它答落地）。

### 三、所以这一格现在的形状

| 候选 | 来源侧的答案 | 还缺什麼 |
|---|---|---|
| `_MainTex` | 两侧都是卡的 `hitomi` 贴图 | **逐张卡的实际内容比对**（只排除一个候选，不能当「贴图没问题」）|
| `_overtex1/2` | **两侧同源**（`hlUpId`／`hlDownId`） | 我们**实际**送没送到（落地侧，e-painpoints）|
| `_expression` | **不在一般载入路上**（`:5581`／`:5590` 是表情那一族）| 原作那趟截图有没有触发表情路径 |

⇒ **而那三个 uniform（`_exppower`／`_isHighLight`／`_overcolor1/2`）**：`_isHighLight` 原作每个 rendEye 设一次（`:5500`）；
`_overcolor1/2` 我们从卡的 `hl_up_color`／`hl_down_color` 送（`head_body.rs:53`）⇒ **与原作的 `ChangeSettingEyeHiUpColor` 同源。**

## 2026-12-12（一百七十七）那 9 次全套红的拆解：**8 支不同的测试，而只有 1 次是抖动**

### 一、时序（每一份 log 的具名失败行）

```
t15 20:52  catalog_textures::…::an_absent_archive_takes_a_vanilla_shaped_id_off_and_keeps_a_mod_shaped_one
t20 22:32  material_editor::me_head_shadow_tests::a_head_materials_me_shadow_colour_resolves
t45 03:38  shape::station_tests::a_label_survives_a_forwarding_layer
t54 05:11  material_editor::kage_tint_tests::the_eye_lines_colour_reaches_the_material
t56 05:13  （同上）＋ kage_tint_tests::the_kage_is_tinted_with_the_cards_skin_colour_and_the_stroke_is_not
t59 05:18  （同上）
t62 05:30  face_create_source::kk_create_shader_tests::the_kk_spelling_is_off_by_default_and_both_sites_share_the_list
t63 05:33  outfit_gaps::tests::the_me_shader_list_being_unavailable_reaches_the_report_the_player_sees
t80 08:49  unity::tests::bundle_path_cache_validates_file_and_parser_lifetime   ⇐ 唯一的抖动
```
**全套跑 82 次，红 9 次，8 支不同的测试**（眼线那一支 3 次，全在 05:11–05:18 的七分钟内）。

### 二、而它们**不是**同一族，也不是被忽略的真红

**每一次红都紧贴那一刻我自己在那个区域的编辑**（05:11–05:18 正是眼线／kage 那一刀的来回），
**而每一次的下一次全套都是绿的**（t55、t57、t58、t60、t61 都不在红名单里）
⇒ **那是守门**正在做它的事**：它抓住了一个做到一半的编辑，而我当场修掉。**
⇒ **只有 `t80` 那一笔是抖动**（成因是全域 generation，已修）⇒ **真正的抖动率 1/82 ≈ 1.2%，不是 11%。**

### 三、所以那个推论要更正，而方向是好消息

> **「每十次有一次红 ⇒ 所以每一次绿都有 10% 是运气」不成立。** 做到一半时的红与抖动的红是**两件事**：
> 前者是守门起作用（而它的频率只反映当天改了多少东西），後者才会污染一个绿。
> **要分开它们只要一件事：看那一次红的下一次是不是绿、以及红的那一支是不是当时正在动的区域。**

⇒ **所以今晚那些「781 / 0」的可信度，取决於那 1.2%，而不是 11%**；而那一笔已经修掉
（`f1240661b`，而它的修法是把测试自己的前提写对，不是序列化）。

## 2026-12-12（一百七十六）上眼线那个 `1,1,1` 是一个**具名的契约**，而原作只有两个写入点

### 一、原作那一侧（数完全部出口，KK decomp）

`rendEyelineUp` 全部 11 次出现里**只有两次写颜色**：
```
ChaControl.cs:4131  materials[0].SetColor(_Color, fileFace.eyelineColor)    ⇐ 笔触（c01 是 0,0,0）
ChaControl.cs:4150  materials[1].SetColor(_Color, fileBody.skinMainColor)   ⇐ kage（亮）
（:4122／:4123 是 ChangeTexture，两个 slot 各换一张贴图；其余是 null 检查与指派）
而下眼线：:4135  rendEyelineDown.material.SetColor(_Color, fileFace.eyelineColor)
```
⇒ **所以原作的三条线各吃一个具名栏位，而贴图是未染色的。**

### 二、而我们那个 `1,1,1` 的来历：**`head_body.rs:392-401`**

```rust
let cpu_tints_color = matches!(cat, 406 | 412 | 413);   // 眉毛、上眼线、下眼线
…  if cpu_tints_color && key.eq_ignore_ascii_case("_Color") { continue; }   // 不让 ME 的 _Color 进来
…  if cpu_tints_color { set_material_color(mesh, "_Color", [1.0; 4]); }     // 中和那个 uniform
```
⇒ **它既不是补偿、也不是漏写，而是一个具名契约**：**我们在 CPU 把颜色烘进贴图（`:576` 的 `tint_png`），所以把 uniform 中和成白，免得乘两次**
⇒ **那正是今晚髮族那个 `color²` 缺陷的同一个契约**（我在 `f6a2b268a` 修的就是它的反面：烘了却没中和）。
**而範围要讲明**：**那一段在 `is_kkuts && detail_spec.is_some()` 里** ⇒ **c01 走它（c01 的 shader 是 KKUTS）**；
**而 `:669-676` 那条原生路写的是**卡的原值****（注解写着「the card's eyelineColor, raw」）
⇒ **两条路对同一个 uniform 的处置相反，而那解释了 B 线看到的 `1,1,1`（上眼线、KKUTS）与 `0,0,0`（下眼线）。**

### 三、所以这一格的差是**架构上的**，不是某个值算错

| | 贴图 | `_Color` | shader 怎麼用 `_Color` |
|---|---|---|---|
| 原作 | **未染色**（65..216） | `eyelineColor`（c01 = 0） | **不是单纯乘数**（B 线证伪了那个前提） |
| 我们（KKUTS 路） | **已染色**（c01 = 0） | 1,1,1（中和） | 替身**当乘数**用 |

⇒ **两侧各自自洽，而结果不同** ⇒ **而修法不在「换一个值」，在「替身的语义」**（那支 shader 怎麼消费 `_Color` 由 e-painpoints 读）。
⇒ **而一个正对照要记**：**kage 那一条两侧相符**（原作 `1,0.919,0.893` ＝ `skinMainColor`，我们 `1,0.825,0.773` ＝ 它的 sRGB 解码）
⇒ **它证明我们在那一条线上读对了栏位、也做对了解码** ⇒ **所以 `:4150` 那条链是通的，问题只在上眼线那一条。**

## 2026-12-12（一百七十五）那个「c09 不一致」是我的 regex，而**我自己立的那条规矩不够** —— 折行落在单字中间

### 一、更正

**`ask`／`switch` 的语义差是真的**（`ask` 在 `:959`／`:979`（`want=-`，还没有请求）与 `:1269`／`:1277`（`want=<目标>`）印；
`switch` 在 `:1025` 印，带 `registered=／was=／became=`），**但它不是那个不一致的原因。**
**原因是我的 regex**：c09 的 switch 行里 `registered=` 被 PowerShell 的折行切成 **`regi stered=false`**，
而我把 `[\r\n]+` 接成**一个空白** ⇒ **`registered=(\w+)` 配不上** ⇒ **c09 整个掉出来。**

⇒ **所以我自己写的那条规矩（任何跨两个栏位的 regex 要跑在重组过折行的文字上）**不够**：**
> **折行会落在**单字中间**，而不只落在两个栏位之间 ⇒ 所以要用**空字串**重接（`-replace "\r?\n",""`），
> 不是用空白。接成空白会留下 `regi stered`，而那看起来像「那一行不存在」。**

**而「在查清之前用保守的那一个数」这个处置，这一次选到的是错的那一个**（我用了 0，真值是 2）
⇒ **所以那条操作面要补**：**保守的那个数只在「两个扫描都正确、只是集合不同」时才安全；
而先要排除的是「其中一个扫描本身坏了」—— 而那便宜得多：把两个扫描的**原始行**各印一条出来看。**

### 二、而重接之後的真值（12 张，switch 行，含材质名）

| 卡 | 材质 | want | registered | why |
|---|---|---|---|---|
| c03 | `cf_m_tooth` | `xukmi/HairPlusTess` | false | `tree-no-usable-registration`、`tree-cached` |
| c07 | `cf_m_sirome_00` | `xukmi/MainAlphaPlus` | **true** | `xukmi-standin` ×3、`memo-hit` |
| c08 | **`cf_m_eyeline_00_up`** | `xukmi/SkinPlus` | false | `tree-no-usable-registration` |
| c08 | `cf_m_sirome_00`、`cf_m_mayuge_00`、`cf_m_eyeline_kage` | `xukmi/EyeWPlus` | **true** | `tree-usable` ×3、`tree-cached` |
| c09 | `cf_m_tooth` | `xukmi/HairPlusTess` | false | `tree-no-usable-registration` ×2 |

### 三、而那张表给出一条线索（材质名以前没有被读出来过）

**c08 那一笔被拒的 `SkinPlus`，它的材质是 `cf_m_eyeline_00_up`** —— **正是 B 线在量的那条上眼线。**
⇒ **所以「我们拒绝了 `SkinPlus`、保留 Forge recipe」与「上眼线的色调差」在同一个材质上**
⇒ **那两件以前被当成两格**（一个是 shader 注册，一个是贴图／颜色）⇒ **而它们至少共用一个材质。**
⇒ **而 c07 的 `MainAlphaPlus` 落在 `cf_m_sirome_00`（眼白），不是衣服** ⇒ **「`MainAlphaPlus` 是衣服那一族」这个假设也要丢掉。**
**⇒ 这一节是读数，不是结论**：**同一个材质不等於同一个成因，而 B 线量的是我们两侧都画了的那条线，而 `SkinPlus` 这一笔我们根本没换 shader。**

**（而这一节的三条规矩本来该进 `Docs/MEASUREMENT_RULES.md`，暂记在这里：e-painpoints 正要重排那个档，
而一个重排整个档案的编辑碰上不乾净的工作树，事後谁的 hunk 都分不开 —— 今晚已经为这件事付过一次钱。）**

## 2026-12-12（一百七十四）Vanilla Plus 的 manifest 注册 **15 支**，而那张表就是闸 B 的工作量

### 一、清单（读 `F:\Koikatsu\Koikatsu1\Koikatu\mods\[xukmi][KK] Vanilla Plus v1.3.1.zipmod` 的 `manifest.xml`）

| # | 名字 | 我们有 UE 程式？ | 12 张卡的 `want=` 笔数 | 目前 `became=` |
|---|---|---|---|---|
| 1 | `xukmi/SkinPlus` | 无 | **1**（c08） | Forge（`ME_SHADER_HELD` 刻意拒） |
| 2 | `xukmi/SkinPlusReflect` | 无 | 0 | — |
| 3 | `xukmi/SkinPlusTess` | 无 | 0 | — |
| 4 | `xukmi/SkinPlusTessReflect` | 无 | 0 | — |
| 5 | `xukmi/HairPlus` | 无 | 0 | — |
| 6 | `xukmi/HairFrontPlus` | 无 | 0 | — |
| 7 | `xukmi/EyePlus` | 无 | 0 | — |
| 8 | **`xukmi/EyeWPlus`** | **有**（`XukmiEyeWhite=71`） | **4**（c08） | **`xukmi/EyeWPlus`**（已通） |
| 9 | `xukmi/MainOpaquePlus` | 无 | 0 | — |
| 10 | `xukmi/MainOpaquePlusTess` | 无 | 0 | — |
| 11 | **`xukmi/MainAlphaPlus`** | 无（**具名替身** `XUKMI_STANDIN`） | **4**（c07） | Forge 替身 |
| 12 | `xukmi/MainAlphaPlusTess` | 无 | 0 | — |
| 13 | **`xukmi/MainItemPlus`** | **有**（`XukmiItem`） | **0** | — |
| 14 | `xukmi/MainItemAlphaPlus` | 无 | 0 | — |
| 15 | `xukmi/Debug/WireframeTess` | 无（除错用） | 0 | — |

⇒ **15 支而不是 14 支**（第 15 支是 Debug 的）；**有车的只有三支**：`EyeWPlus`（4，已通）、`MainAlphaPlus`（4，替身）、`SkinPlus`（1，刻意拒）。
⇒ **所以排程依据很窄**：**除了这三支，其余 12 支在这个语料上一张卡都不问。**

### 二、而一个顺手的闭合：**`xukmi/HairPlusTess` 不在那份 manifest 里**

c03（与我前一轮扫到的 c09）要求的是 **`xukmi/HairPlusTess`**，而那份 manifest 注册的是 `HairPlus` 与 `HairFrontPlus`，**没有 `HairPlusTess`**
⇒ **所以它的 `registered=false` 不是我们比原作严，是那个名字真的没有被任何来源注册**
⇒ **而那与 B 线量到「参考机的 KK 也载不进 c03／c09 的牙齿」一致** ⇒ **那一格关掉，而理由现在是双边的。**

### 三、而「那个 0.04 下限」是一个**被复制过四次**的形状（协调者问的那个数）

| 位置 | 闸 | 挑的是什麼 | 状态 |
|---|---|---|---|
| `card.rs:1919` | `> 0.05` | 瞳孔渐层（`pupils[i].grad_scale` 附近） | **未检查** |
| `card.rs:1980` | **`> 0.15`** | 肤色（`skinMainColor → skinColor → mainColor → color`） | **未检查，而它的下限是头发那个的近四倍** |
| `card.rs:1988` | `> 0.05` | 肤色的第二段 | **未检查** |
| `card.rs:2059` | `> 0.04` | 头发（已查清、已修、臂挂着） | 定案 |

⇒ **所以这一类问题有四个成员，而只有一个被检查过** ⇒ **而肤色那个 0.15 的分量最大：一张刻意深肤色的卡会被换掉**（**未观察到，c12 的肤色不深**）。

### 四、而眼线色**没有**那个回退 ⇒ ④⑥是两个独立的 c12 特例

`card.rs:1928-1933`：`eyebrowColor` 与 `eyelineColor` **都是直读 `parse_color`，没有任何下限或候补栏位**
⇒ **所以 c12 的眼线色不会被换掉** ⇒ **协调者那两支判读里的「没有」成立** ⇒ **④（下眼线位置）与⑥（上眼线色调）不能并进髮色那一格，各自是独立的 c12 特例。**

### 五、而三格仍然是三格（并格撤回的纪录）

**c07（接受＋替身不完整）／c08 `EyeWPlus`（已通）／c08 `SkinPlus`（具名刻意差）** —— **三个机制。**
**而它被併过又被拆开**，原因是一个被撤回的前提（「我们没读 zipmod manifest 的 `<MaterialEditor>` 区块」—— 那条路在 `accessories.rs:640-660` 本来就有）
⇒ **而拆开它的是那个 `why=` 栏位的值本身**：**`tree-no-usable-registration` —— `usable` 就在名字里。**

## 2026-12-12（一百七十三）`xukmi/*` 的全盘点：**三个不同机制，而那个「no card reaches it yet」已经过期**

### 一、12 张参考卡上每一笔 `want=xukmi/*`（既有 log，无需重跑）

| 卡 | want | 笔数 | `why=` | `registered=` | 机制 |
|---|---|---|---|---|---|
| c07 | `xukmi/MainAlphaPlus` | 4 | **`xukmi-standin`** | **true** | **接受**，走具名替身 recipe（`XUKMI_STANDIN`） |
| c08 | `xukmi/EyeWPlus` | 4 | **`tree-usable`／`tree-cached`** | **true** | **名字照实送上去了**（`XUKMI_WITH_UE_PROGRAM`） |
| c08 | `xukmi/SkinPlus` | 1 | `tree-no-usable-registration` | false | **拒绝**（`xukmi/* ⇒ false` 那一条） |
| c03、c09 | `xukmi/HairPlusTess` | 各 2 | `tree-cached` | false | 拒绝（c03／c09 的牙齿，B 线已验证原作也载不进） |
| c01 c02 c04 c05 c06 c10 c11 c12 | — | 0 | — | — | 不问 |
| **`xukmi/MainItemPlus`** | — | **0** | — | — | **12 张里一张都不问** |

### 二、所以那个阻塞的描述过期了，而过期的是 **UE 那一侧的注解**

`KKRuntimeSharedMaterial.h` 的 `XukmiEyeWhite=71` 旁写着
「ok-extract still keeps the prefab shader for every xukmi/ switch but MainItemPlus … **so no card reaches it yet**」
⇒ **而 `accessories.rs:646-653` 已经改成从一张清单拼那个条件**，而那一段自己的注解写着
「the hand-written one refused `xukmi/EyeWPlus` for months after UE grew its program (**measured 2026-12-11**)」
⇒ **`XUKMI_WITH_UE_PROGRAM = ["xukmi/MainItemPlus", "xukmi/EyeWPlus"]`** ⇒ **c08 今天就是 `tree-usable registered=true`。**
> **所以那个「一行试点」不必做 —— 它已经在树里，而 c08 的四笔眼白现在就能拍。**

### 三、而 c07 与 c08 **不是**同一格（协调者问的那一句）

**三个机制，而它们的处置完全不同**：
1. **c07 `MainAlphaPlus`**：**接受**，走 `XUKMI_STANDIN` 的具名替身 ⇒ **不是「落回 vanilla」**，而且那个清单自己带着双向的钉子（名字拿到 UE 程式就必须搬到另一张清单，否则例外会无声过期）；
2. **c08 `EyeWPlus`**：**已经通了**（上面二）；
3. **c08 `SkinPlus`**：**唯一真正被拒的**，而理由在 `:557-566` 的 `ME_SHADER_HELD`——**「a recipe we can draw beats a name we cannot」**，而两支 shader 我们都没有。
⇒ **所以两格不并，而「并掉两格」那个预期要撤回。**
⇒ **而那个正对照（`MainItemPlus`）在 12 张上一张都不问** ⇒ **若照原计画拿它当正对照，会得到一个「什麼都没发生」的结果，而那正是协调者担心的「把『路不通』与『没有车』搞混」。**

## 2026-12-12（一百七十二）那个 0.04 下限那一格的处置（**唯一还缺的是一个是或否**）

```
成因：定案（c12，语料里唯一的黑髮卡；原作 SetColor(_Color, baseColor) 无条件，
      而我们的「和 ≤ 0.04 就跳过」让我们选了 endColor 0.15）
分母：20 张卡里只有 c12 被影响（skipped=baseColor：c01..c11 共 0 笔、8 张本机卡 0 笔、c12 4 笔）
      ⇒ 那个下限不在保护任何卡，它只在制造这一格
正确性：送 0 是对的（原作的行为里没有那个下限的依据）
风险  ：只有 c12 会变，而它变成原作那样（黑髮卡的黑）
修法  ：已在树里，预设关（OK_HAIR_BASECOLOR=1）
验收  ：B 线已验 —— 髮区 45.2 → 9.8，原作 7.7，gloss 带在同一个位置，均值／sd／分位／剖面全部对上
        ⇒ 9 倍变 1.3 倍
★状态★：**等使用者授权才翻预设**（不是等更多读数）—— 「不要翻产品预设」是使用者给的约束，
        而协调者明确答覆它没有被解除、它也不会去取得授权
残差  ：翻了之後 1.3 倍，剩下在 rim 与那张主贴图上（而那张贴图在 c01 上已证实无可见後果）
```
**翻预设时该一起做的两件**：**①把那个 `> 0.04` 整个拿掉，不要留成 fallback ②留一支反向臂 `OK_HAIR_BASECOLOR=floor` 给前後对拍。**

## 2026-12-12（一百七十一）那一格的範围限定，与它在「单卡结论」那个曝险里的位置

**範围**：**c12 是语料里唯一的黑髮卡** ⇒ **髮族那一格的成因（我们挑 `endColor`）在这个语料上只影响这一张。**
**而那个限定要写得明显**，因为 B 线的盘点是：**12 个开着的格子里 11 个是单卡结论，而 7 个在 c12。**

⇒ **而这一格是那 7 个里第一个被**跨卡对照**检验过的**（用 c01）⇒ **而检验的结果是一半撤回、一半定案**：
| 在 c12 上的候选 | c01 的对照 | 结果 |
|---|---|---|
| 我们多喂一张 `_MainTex`（原作是 null） | 两侧均值与结构相符（luma 128.0 对 129.9、sd 18.3 对 19.6、剖面同形） | **撤回**（事实成立、无可见後果） |
| 我们挑错颜色栏位（`endColor` 对 `baseColor`） | c01 的 `baseColor` 非黑 ⇒ 两侧同栏位 ⇒ 三位小数全中 | **定案**（只在 `baseColor` 为黑的卡上发生） |

> **所以那个曝险（单卡结论）值得一格一格清，而清的方法就是这个：拿一张**条件不同**的卡去对同一个候选。
> 一半的候选会在那里死掉，而活下来的那一半会连带把自己的範围讲清楚。**

## 2026-12-12（一百七十）那个 0.04 下限的分母：**20 张里 1 张**，而那一张上它给的是错的值

### 一、读数（`HAIRCOLOR skipped=baseColor` 的笔数，一趟 CLI 一张卡）

```
12 张参考卡 c01..c11 ：skipped=0，picked=baseColor ×4（每张）
c12                  ：skipped=4，被跳过的值 [0,0,0,1] ⇒ picked=endColor ×4（0.15）
8 张本机卡           ：skipped=0，picked=baseColor ×4（每张）
────────────────────────────────────────────────────────────
合计 20 张，skipped 只在 1 张上发生
```
⇒ **那个下限在 20 张卡里只起作用一次，而那一次它把「原作会送的 0」换成了 0.15** ⇒ **它没有在保护任何卡，它只在制造那一格。**

### 二、而它的来历查不到，而那本身是答案

`git log -S'> 0.04' -- Tools/ok-extract/src/card.rs` ⇒ **只有两笔**：我今天那一笔，与**压缩过的初始提交**
（`a4f2c5fd1`，2026-10-20，讯息是整个仓库的说明）⇒ **那个下限的理由从来没有被写下来**
⇒ **所以协调者第三支判读（「先问它为什麼被放进来」）的答案是「查不到」** ⇒ **而那正好与第一支判读相容：它是死碼。**

### 三、而正确性与风险要分开（协调者的要求）

**正确性**：原作 `ChaControl.cs:4396` **无条件**用 `baseColor` ⇒ **一张卡的 `baseColor` 是 0，送 0 就是对的** ⇒ **那个下限在原作行为里没有依据。**
**风险**：**20 张里只有 c12 会变**，而它会从 0.15 变成 0（画面预测 47 → 约 16，原作 ≤6）
⇒ **「正确而且看起来也对」** —— 因为那张卡本来就是黑髮卡，而原作的黑髮正是黑的。

### 四、而我**没有**自己翻那个预设

**我手上有一条「不要翻产品预设」的规矩**（本 session 的既有约束）⇒ **所以臂留在 `OK_HAIR_BASECOLOR=1`（预设关）**，
而**翻预设要使用者或协调者带着那个授权来**。
**而要翻的时候该一起做的两件已经写好**：**①把那个下限整个拿掉，不要留成 fallback**（留着的死分支会误导下一个人）
**②留一支反向臂**（`OK_HAIR_BASECOLOR=floor`）给 B 线拍前後。

## 2026-12-12（一百六十九）那个 0.0196 不是替代预设，是 **0.15 解码後的值** —— 而 0.15 来自我们挑错栏位

### 一、整条链到小数六位

```
c12 卡里（实测 HAIRCOLOR 那一行）：baseColor [0,0,0,1]   startColor [0,0,0,1]   endColor [0.15,0.15,0.15,1]
我们 pick_hair_color 的「和 ≤ 0.04 就跳过」 ⇒ 跳过 base 与 start ⇒ 选 endColor 0.15
UE KKRuntimeSharedMaterial.cpp:133-136 Convert(…, Gamma) ⇒ Linear(0.15) = 0.019607
B 线读回                                                              0.0196        ✓ 六位
原作 ChaControl.cs:4396 material.SetColor(_Color, baseColor) ⇒ 0  ⇒ 读回 0,0,0      ✓
```
⇒ **所以「5/255 是一个不要全黑的地板」那支死了**：**碼里没有那个常数，它是 0.15 解码後的数。**
⇒ **而 B 线自己算的「若我们的是解码过的值，原作该读到 ≈0.149」正是 `endColor` 的 0.15**
⇒ **两条线从两端独立收敛到同一个数，而中间那一步（挑错栏位）是我这一侧的。**

### 二、而那也解释了为什麼「颜色空间」那一问在 c01 上是死的、在 c12 上看起来活着

**c01**：`baseColor` 不是黑 ⇒ **我们挑到 `baseColor`** ⇒ 两侧同一个栏位 ⇒ **只差一次解码，而那次解码两边都有**（`GetColor` 给存值、shader 收线性值）⇒ **对上。**
**c12**：`baseColor` 是黑 ⇒ **我们挑到 `endColor`** ⇒ **两侧不是同一个栏位** ⇒ **差的不是空间，是来源。**
⇒ **而那一组读数看起来像「颜色空间差一次解码」，因为 0.15 与 0 之间恰好有一次解码的形状** ⇒
> **一个「差一次解码」的外观，可能是「两边读的不是同一个栏位」。要分开它们，只要把**两边各自用了哪个栏位**印出来。**

### 三、所以这一格的状态

**成因定案（一张卡，c12，语料里唯一的黑髮卡）**：**我们在 `baseColor` 为黑时跳到 `endColor`。**
**修法已在树里，预设关**：`OK_HAIR_BASECOLOR=1`（`ba29fc0b5`）⇒ **strict 臂实测送 0，与原作一致。**
**而残差照旧**：预测画面落到约 16 而原作 ≤6 ⇒ **这一刀把 9 倍变成约 2.6 倍，不是结案**；
**而「我们多喂一张 `_MainTex`」那一支已由 B 线在 c01 上撤回**（两侧均值与结构相符 ⇒ 那张贴图没有可见签名）。

## 2026-12-12（一百六十八）那三个数是一个 **mod 的预设值** —— 而 `ChaControl` 根本不写头发影色（更正我上一笔）

### 一、读数

KK decomp 全树 grep `_ShadowColor`（C#）⇒ **写它的只有两处**：
- **`ItemComponent.cs:187`**（Studio 道具，`_info.color[6]`）；
- **`KK_Plugins\KK_HairShadowColorControl\HairShadowColorControlPlugin.cs`**。
**而 `ChaControl.cs` 里一笔都没有**（只有 `UpdateEyelineShadowColor`／`ChangeSettingEyeShadowColor`，那是眼线与眼影）
⇒ **所以「原作在载入时按发色算头发影色」是错的，那是我上一笔的推测，这里更正。**

### 二、而那三个数就是那支 mod 的预设

```csharp
// HairShadowColorControlPlugin.cs:188
_DefaultColor = new Color(0.83f, 0.87f, 0.94f);
```
⇒ **B 线量到的原作值 0.830,0.866,0.941 与它逐位吻合。**
**而它的写入路径只有一条**（`:104-118 SetShadowColor`，由 maker 的滑杆回呼叫起）
⇒ `component.SetMaterialColorProperty(kind, ObjectType.Hair, material, "ShadowColor", …)`
⇒ **它写出来的是一笔 ME 记录（`ot=Hair`）** ⇒ **那正是帳本一百五十二说的「髮的影色是 maker mod 的 ME 资料」，现在有了出处与数字。**

### 三、而这里有一个矛盾，它是下一个读数

**c12 的 ME 颜色记录里 `ot=3`（头发）＝ 0 笔**（一百六十七）⇒ **这张卡没有那笔 ME 记录**
⇒ **那麼参考机上那 0.83 是从哪里来的？** 两个候选：
1. **参考机装了那支 mod，而那个值是它在**载入时**把自己的预设推上去的**（而 `:104` 那条路只在 maker 里跑 ⇒ 要找别的呼叫点）；
2. **参考机载到的头发材质资产自己带 0.83**，而我们载到的那一份带白 ⇒ **两边载的不是同一个资产**。
**⇒ 而第 2 个候选可以在我们这侧便宜地测**：**把我们载到的每个头发部件的 `_ShadowColor` 印出来**
⇒ 若全是白 ⇒ 要问参考机那一侧；若有 0.83 ⇒ 那是交付路上掉了。
**⇒ 而这一格的分类因此变了**：**不是「原作游戏多做一步」，而是「一个 mod 的预设值」** ⇒ **要不要跟它对齐是产品决定**
（**而那正好落在那张「具名的刻意差异」表的界线上**）。

### 四、顺手一个填上去的具名未读

那支 `SHADERPROP` 仪器在 **KK 树**上响了（上一轮是 0 行）：
**`Shader Forge/main_opaque`、`main_opaque_low`、`main_emblem` 全部 `flags=0 gamma=false`**
⇒ **`[Gamma]` 在 KK 世代那几支上同样不存在** ⇒ 而 `toon_eyew_lod0` 仍然未读（那张卡没开到它）。

## 2026-12-12（一百六十七）「谁把头发的 `_ShadowColor` 设成 1」：**没有人** —— 那是资产自己的值，而原作那 0.83 不在卡里

### 一、链是完整的，没有断点

```
卡的 ME 颜色 → push.rs:697 me_shadow_color(role 泛用，头发确实走 push) → part.shadow_color
             → KKRuntimeMaterial.cpp:260 Vec(TEXT("_ShadowColor"), V.shadow_color) → 材质
```
**而预设不是 1**（`session.rs:1239-1240`）：
```rust
shadow_color: if shader starts_with("unlit/")||("cm3d2/") { [1.0;4] }
    else { mat.color("_ShadowColor").unwrap_or([0.628,0.628,0.628,1.0]) }
```
⇒ **所以 1,1,1 只能是「那个头发材质自己序列化了白」** —— 不是我们覆写的，也不是缺省值。

### 二、而原作那 0.830,0.866,0.941 **不在卡里**

`OK_ME_COLOR_RAW` 一趟（c12）：**412 笔 ME 颜色记录，`ot=1` 61／`ot=2` 340／`ot=4` 11，而 `ot=3`（头发）＝ 0 笔。**
⇒ **这张卡从来没有设过任何头发的 ME 颜色** ⇒ **所以原作那个 0.83 不是 MaterialEditor 给的**
⇒ **它是游戏自己在载入时算的**（KK 的 `ChaControl` 那一族按发色写影色，与 `_ambientshadowG` 同类的 per-card 设定）
⇒ **而那正是我们少的一步**：**我们交付资产自己的白，而原作每张卡都覆写它。**

### 三、所以这一格的形状（而它不是 `v1.z`）

**具名下一步**（KK decomp，`F:\Koikatsu\Koikatsu1\Koikatu\kk_decomp`）：
> **`ChaControl` 里设定头发材质 `_ShadowColor` 的那一处 —— 它从哪个栏位算出 0.830,0.866,0.941。**
**而那是一个「原作算、我们不算」的缺口，和 `v1.zw`（原作喂、我们喂 0）是两个独立的缺口**
⇒ **而 B 线量到的「亮 9 倍」两者都解释不了**（`_Color`＝0 把乘法项全乘成 0），**所以那一格仍然是它正在定位的那个加法项。**
**⇒ 三件分开记，不要合**：**①`v1.zw` 的 UV2（真缺口，修法在烘焙输入）②头发影色我们不覆写（真缺口，成因在原作的 per-card 设定）③深髮区亮 9 倍（成因是某个没被 `_Color` 乘到的项，B 线在定位）。**

## 2026-12-12（一百六十六）「眼线环我们不画」那一笔**帳没回填** —— 它对笔触与眉毛已经是预设开

### 一、协调者问的三件

**①那一笔**：**2026-12-11 的修正**（§2517-2523，摘要表在 §2558）：
> **唯一还没对上的画面差异是「眼线环」，涉及八张卡（c01 c02 c04 c05 c07 c09 c10 c11）**，
> 源头是 264-151 的「**arm off ⇒ 0/7 ring**」⇒ 当时的结论是**我们这侧根本不画那个眼线环**。
**②那是哪个部件**：**`cf_O_eyeline` 的两个材质槽**（机制已量清：**白族 KKUTS ⇒ 纯白**、**黑族 slot 0 吃 `eyelineColor`**），
**而画它的那支臂是 `OK_HEAD_DETAIL_TAKEN_OFF`**（`head_body.rs:724-760`）。
**③有没有後续：有，而帳上没回填。**

### 二、回填：那支臂对**笔触与眉毛**已经不需要 env

`head_body.rs:745-755`（现在的碼）：
```rust
// **The two families this is now the default for: the stroke and the eyebrow.**
let drawn_line = (ln.contains("eyeline") && !ln.ends_with("_kage")) || ln.contains("mayuge");
if mode == "1" || mode == "notint" || drawn_line {
```
⇒ **眼线笔触（非 kage）与眉毛现在走那条替换路，不必开 env** ⇒ **§2517／§2558 那句「我们这侧根本不画」对这两族已经过期。**
**而刻意留在外面的两族也写明了**（`:751-753`）：**kage**（要配方分支与 ambient alpha 一起，读数四十九／五十三）
与**鼻线**（「不画」本来就对，画一块有色不透明反而会把刚量到 0 的那条带子带回来）。
**⇒ 所以那一格现在的状态是**：**笔触与眉毛已画（预设）／kage 与鼻线刻意不画／而画得对不对是另一问**
（**B 线 12 张的最新一轮才有资格说，而那正是协调者要派的「存在／缺席」比对**）。

### 三、而这一笔的教训比它的内容值钱

**一个「我们完全不画 X」的结论，在它被某一刀修掉之後，帳上不会自己变。**
⇒ 而它差一点让协调者把一个**已经修掉**的东西排到最高优先级。
> **规矩：一个「缺席」类的结论，要在帳上写出「谁会让它出现」（那支臂、那个开关、那条路），
> 而不是只写「我们不画」 —— 那样下一个人读到它时，才有一个可以去看一眼的东西。**
**⇒ 而这一次能回填，正是因为那一笔写了臂的名字（`OK_HEAD_DETAIL_TAKEN_OFF`）** ⇒ **一个 grep 就看出它变了预设。**

## 2026-12-12（一百六十五）c12 的头发**全部有 UV2** ⇒ 那支臂该在 c12 上量；而「最重要的栏位放行尾」这条规矩是写反的

### 一、c12 的数（F 线的树只读，输出写在自己树里）

```
cf_hair_idol_b_00  verts=1871  uv2=1871
cf_hair_idol_b_01  verts=1985  uv2=1985
cf_hair_idol_b_02  verts=3890  uv2=3890
cf_hair_idol_b_03  verts=2759  uv2=2759
cf_hair_idol_b_04  verts=2808  uv2=2808
（对照：cf_O_face 2695/2695、o_body_a 8302/8302）
```
⇒ **五个头发部件全部有 UV2，而且是满的** ⇒ **那支 `OK_HAIR_UV2` 的臂在 c12 上量就有判读**
（**髮族那一格的原作侧基线 —— 深髮区 4,901 px、原作 12.9 对我们 49.0 —— 正是 c12 的**）
⇒ **而它同时证实痛点线那条规律**：**原作头发 `cf_hair_*` 有 UV2**。

### 二、而那条「最重要的栏位放行尾」是写反的

协调者的论证：**截断总是从尾巴开始** ⇒ **所以最重要的栏位要放在行尾**。
**前半对，後半与前半矛盾**：**尾巴先被吃掉 ⇒ 要保住的栏位必须在**行首**。**
⇒ **而我上一轮落的就是行首**（`c85401620`：`me shader switch why=in-list role=… material=…`）⇒ **做法是对的，叙述要改。**
**而规矩的正确形式**：
> **一行诊断里最重要的那个栏位放在**行首** —— 任何读取端的截断都从尾巴开始，而那个栏位若在尾巴，那一行就等於没印。**

### 三、而「谁截的」这一问要分清，因为它决定修法

**我们这一侧不截**：`profile::line` 把整个字串原样写出（`eprintln!` ＋ `ffi_log`），
而那个 `why=` 的标签是 `&'static str`，在来源处完整。
⇒ **所以截断发生在读取端**（grep 的视窗、限栏的检视器、或我自己在报读数时写的 `{0,120}`）
⇒ **而那表示「把上限提高」在我们这边没有东西可调** ⇒ **能做的就是栏位顺序，而那已经做了。**
**⇒ 而这一件本身是今晚那一族的一个变体**：**「印了却读不到」的第三种成因是**读取端**，而前两种（没印、印了别的）都在我们这边**
⇒ **所以下一次看到「那一行被截断」，先问是谁截的，再决定要不要改碼。**

## 2026-12-12（一百六十四）B 线在等的那两个分母：**仪器早就有了**，而我自己量了 —— 而其中一个数是我的分母滑了

### 一、不必加碼：`OK_ME_SHADER_RAW` 本来就印卡自己的键

`card.rs:1076-1095` 已经有：`me shader raw ot= coord= slot= material= name= queue=`，**一笔记录一行**
⇒ **「把 ME 记录自己的 slot 也印出来」这件事不必做** ⇒ **今晚第四次「先看那支 dump 已经有什麼」**
（而这一次它省掉的是**另一条线的一轮等待**，不只是我的一趟）。

### 二、两个分母（六张 KK 卡，我自己的树）

```
合计 ME shader 记录        305 笔
ot=4（人物／头部那一族）     20 笔，而其中 slot≠0 = 0 笔
Koikano/*                   0 笔
slot≠0 合计               107 笔 —— 全在 ot=1（衣）与 ot=3（髮），而那两族我们本来就用非 0 slot
```
⇒ **①slot 那个假设在这个语料上死了**：**头部细节的 ME 记录全部记在 slot 0，而我们正是只查 slot 0**
⇒ **c08 的成因不是键的 slot**（而 `why=` 那一行仍会说出是哪一个出口）；
⇒ **②`Koikano/*` 触发条件 0 笔**（六张卡）⇒ **那一格留着三件齐备的触发条件，等 B 线的 12 张。**

### 三、而材质名那个候选也查了：**`me_mat_key` 不去卡自订的後缀，而头部那一族没有因此漏掉**

`card.rs:255-276`：`me_mat_key` 只小写化、去 `(instance)`、把 `cm_m_body` 映成 `cf_m_body`
⇒ **不去後缀** ⇒ 而卡里那些名字确实带後缀（`cf_m_face_眼影`、`cf_m_face_eyewshite_眼白4`、`水袖2`、`wazi`）
⇒ **所以「我们配不上那些名字」是一个有机制的候选** ⇒ **而实测：`ot=4` 配不上的 = 0 笔。**

### 四、而那一趟里有一个数是我的分母滑了，写下来

我先算出「**72 笔记录，72 笔配不上**」⇒ **那个数是错的，而错在分母**：
**我拿来比对的「我们查过的材质名」只有 15 个** —— **那是那一次开卡实际开到的部件（预设那套服装）**，
而卡的 72 笔记录涵盖**所有 coordinate 与所有部件** ⇒ **「配不上」里绝大多数是「这一趟没开到它」。**
> **而唯一能用的那个数是 `ot=4` 的 0** —— 因为头部那一族在任何一趟都会开到。
**⇒ 这正是今晚那条规矩打在我自己身上**：**每一个带分母的结论要说出那个分母是从哪一条路数出来的**
⇒ **而我这一次是自己抓到的，没有送出去。**

### 五、而髮族那个 vertex blob：**不在树里**（协调者①答了）

`SharedShaders/` 的髮族 `.inl` **全是像素程式**（`ForgeHairProgram.inl` 第 1 行 `Exact installed DXBC`；
`KKUTS`／`KKUSS` 那几支写明 `pixel DXBC`），而 `Tools/shader_program_codegen.lua` 只读 `progFragment`
（痛点线同时查到同一件事）⇒ **这一问不是免费的** ⇒ **而路在**：`Tools/generate_runtime_forge_hair.lua`
从 `KK_Plugins.Resources.EC_Shaders.unity3d` 按 `raw_index` 取 blob，**换成 `progVertex.m_SubPrograms` 就拿得到**
⇒ **那支小工具在痛点线的区（`Tools/`），它已报备。**

## 2026-12-12（一百六十三）「具名的刻意差异」清单 —— 给量测那一侧先看一眼的那张表

**为什麼要这张表**：B 线量的是「我们对原作」的差，**而每一笔刻意的差都会被读成缺陷**（c03 已经花掉它一趟）。
**收录标准**：**碼的注解自己说「这不是缺陷／这是刻意的／这与原作不同」且点名了对象或条件**；
**不收**「还没做」「近似」「未量」（那些是缺口，不是政策）。

| 位置 | 刻意的差 | 具名对象／条件 |
|---|---|---|
| `accessories.rs:529-532` | ME 指名的 shader 只要**我们有程式画得出来**就换，即使参考机的 KK 载入不了那个套件 | **c03 的眼线、c12 的鞋**（「we are more complete than the reference」） |
| `catalog_textures.rs:767` | 那一对的今天行为**刻意不是原作的**（`None` 那一支） | 该函式的 `None` arm |
| `clothes_texture.rs:500`（＋`tests.rs:2825`） | 不透明来源保留红色当 x（DXT5nm 从 alpha 读）⇒ **刻意比原作亮** | 不透明法线来源（2026-11-28） |
| `clothes_texture.rs:2091`、`extract.rs:869` | `normal_raw()` 开着时**刻意没有那支 sRGB 臂** | 法线来源那一族 |
| `ffi.rs:2747`、`session.rs:1588` | pin 是**刻意离开 KK 的 per-scene 语义**，不是保真修正 | host 端的 pin |
| `head_body.rs:310` → `okchara.rs:969`、`portable_hair.rs:149` | 那两处**刻意**把 `_MainTex` 标 srgb=0（与这一条路相反） | OK 卡／可携髮的 `_MainTex` |

### 而「要不要给它们开关」：我也倾向不加，而量测对齐已经有两根现成的杆子

**不加新开关的理由**：每一条都是「往好的方向」的差，**而一条可选路是一条要维护的路**。
**而逐像素比对时要把那条差关掉一次** ⇒ **现成的**：
- **`OK_ME_SHADER_LOADS=0`**（`accessories.rs:547`／`:620`）：**不去问那台游戏载入了什麼**，直接用我们的答案 ⇒
  **它是反向的杆子**（放宽，不是收紧）；
- **`OK_ME_SHADER_FILTER`**（目前只在测试里，预设 `main_hair`）。
**⇒ 所以真正缺的是一根「只接受参考机载入得到的」杆子** ⇒ **建议形状**：
> **`OK_ME_SHADER_REFERENCE_ONLY=1` ⇒ `kkuss`／`kkuts`／`xukmi-standin` 三个出口改为拒绝**（**预设关**）
> ⇒ **那样一次量测就能把「刻意的差」拿掉，而产品行为一个字不动。**
**⇒ 而它要等逐像素比对真的开始再做**：**现在加等於多一条没有消费者的路。**

## 2026-12-12（一百六十二）`v1` 不是顶点色，是**每个族自己定义的 varying** —— 而髮族那一支一个字都没设

### 一、`v1.xy` 是 UV，证据在它自己的用法

`ForgeHairProgram.inl` 里 `v1.xy` 被**五次**配上 `_ST` 式的 scale/offset 常数
（`cb0[7]`、`cb0[4]`、`cb0[8]`、`cb0[13]`、`cb0[9]`）去取样五张贴图 ⇒ **它是 UV，不是 COLOR。**
⇒ **所以「Unity 对缺席的 COLOR 给 (1,1,1,1)」那一句在这一格不适用**（痛点线量的 `colors=0` 仍然有用：
**它排除了顶点色这个候选**，而它量的通道这支程式从头到尾没读）。

### 二、而 `v1` 在我们这一侧是**每个 recipe 自己写的**

`KKRuntimeSharedMaterial.cpp` 的 varyings 函式里，`v1.zw` 由各族明写：
```
ForgeSkin      :758  v1.zw=float2(SecondaryUV.x,1-SecondaryUV.y)   ← UV2
KKUTSEye       :786  同上
ForgeGlasses   :789  同上
KoikanoSkin    :791  同上
KKUTSEyeWhite  :787  v1.zw=float2(1,0)                             ← 字面常数
KKUSS／KKUSSHair :782-783  v1=float4(t.x,b.x,wn.x,wp.x)            ← 整个 v1 是 TBN 打包
```
**而 `ForgeHair` 没有自己的 arm** ⇒ 它落到 `:790` 的 `Packed`，**那一段只设 `v2`／`v3`／`v4`，`v1` 一个字都没动**
⇒ **所以髮族的 `v1.zw` 是预设（0,0），而不是 UV2。**

### 三、而那正好打在那个影色项的输入上

```
:96   r2.x = mad(r0.w, 0.005, v1.z)
:100  r2.z = mad(r0.w, r1.w,  v1.w)
```
⇒ **`v1.z`／`v1.w` 都被那条链读** ⇒ **我们永远喂 0，而原作的髮 vertex program 喂什麼是具名未知。**

### 四、而「头发有没有 UV2」我量了，答案是**有些有**

`OK_TBN_FULL` 一趟（KKS 卡）：
```
hair_f143.SideL      verts=574  uv2=0     ← 没有
hair_f143.SideR      verts=1009 uv2=0     ← 没有
cf_hair_f_31_02_i_c  verts=441  uv2=441   ← 有
```
⇒ **有 UV2 的部件上，我们丢掉了一个原作可能在用的逐顶点输入** ⇒ **那是一个有範围的真缺口**
（没有 UV2 的部件上两侧都拿预设，不是缺口）。

### 五、而要把它变成结论，差一个读数（具名）

> **原作 `Shader Forge/main_hair` 的 vertex program 往 `TEXCOORD1`（也就是 `v1.zw`）写的是什麼？**
**若是 UV2 ⇒ 修法是一行**（照 `ForgeSkin` 的形状加 `v1.zw=float2(SecondaryUV.x,1-SecondaryUV.y)`）；
**若是别的（打包的旗标、位移、字面常数，像 `KKUTSEyeWhite` 那样）⇒ 要照那一支写。**
**⇒ 而在那之前不要改**：**`KKUTSEyeWhite` 写的是字面 `(1,0)`，所以「别族都填 UV2」不足以推论髮族也是。**

### 六、而那同时解掉协调者那个矛盾

它的两支出路（两侧预设不同／预设相同）**都建立在「`v1.z` 是顶点色」上，而那个前提是错的**
⇒ **真正的形状是：两侧的 `v1.zw` 由各自的 vertex program 决定，而我们那一支写的是 0。**
⇒ **所以「所有影色臂都没反应」仍然可能是缺陷，而不是预期行为** —— **但成因在 varying，不在参数，也不在顶点色。**

## 2026-12-12（一百六十一）那三问答了：「注册」在两侧是两个意思，**而那是刻意的** —— c03 是具名的例外

### 一、我们的判准（三层，按顺序）

1. **`in-list`**（`accessories.rs:478`）：**MaterialEditor 自己的 `KK_Plugins.Resources.default.xml`**
   （`kks_decomp\…KKS_MaterialEditor` 41 条／`kk_decomp\…KK_MaterialEditor` 23 条，两份都读、按序试）；
2. **我们的族**（`:533 kkuss`／`:537 kkuts`／`:553 xukmi-standin`）：**「我们有一支程式画得出它」**；
3. **tree 那条**（`:581` 起，`tree`／`tree-cached`／`tree-game-loads-false`／`tree-usable`／`tree-no-usable-registration`）：
   **被录的 `me-shader` 答案**，而**它找不到就拒绝**。
**而 `no-list`（`:474`）是「接受任何名字」那个出口** ⇒ **101 张 OK 卡上 0 行**（而它是 per-card 的性质：
清单由卡自己的 pack 提供，84 张答出 KKS 的 41 条）。

### 二、而原作的判准是另一个量

`:956-957` 写着：**`MaterialAPI.SetShader` 在那支 shader 不在 `LoadedShaders` 里时回 false**
⇒ **原作问的是「这台游戏实际载入了哪些 shader」，我们问的是「我们画不画得出来」** ⇒
> **「注册」在两侧是两个意思 —— 今晚那一族的第五次，而这一次两个意思都是对的。**

### 三、c03 那个例外：**碼里已经具名，而它是刻意的**

`:529-532`（原文）：
> **This branch sits after the list check and before the tree path, so a registration list that does not
> name `KKUSS` cannot refuse it: our own program draws it, which is why c03's eyeline and c12's shoes are
> a stated exclusion (we are more complete than the reference, whose KK could not load the package).**
⇒ **所以 B 线那个例外 1（c03 的 kage：我们 `KKUSS`、原作 vanilla）不是缺陷，是一个写下来的刻意差异**：
**那张卡的 ME 指名了一支 KK 那台游戏载入不了的 shader，原作因此退回 vanilla，而我们有那支程式。**
**而预期的读数**：**c03 那一行的 `why=` 会是 `kkuss` 或 `xukmi-standin`**（不会是 `in-list`）。

### 四、而一个顺手排除掉的候选（相减过了）

**世代差那一条不解释 c03**：KKS 的 41 条减 KK 的 23 条 ＝ **18 条，全是 `Koikano/*` 加 `custom/silhouette`、
`shader forge/shadowcast`、`shader forge/main_texture_studio`** ⇒ **没有一条是 `xukmi`／`KKUSS`**
⇒ **所以「KK 卡被 KKS 的 41 条管」（`:470-472`，`Docs/GENERATION_SPLIT_PATHS.md` §4）只会误放 `Koikano/*`**
⇒ **那是另一格的候选，不是这一格的成因。**

### 五、所以 B 线那三个例外各归各位

| 例外 | 判读 |
|---|---|
| c03 kage：我们 `KKUSS`／原作 vanilla | **刻意，碼里具名**（我们更完整）⇒ **不是缺陷** |
| c08 kage：原作 `xukmi/SkinPlus`／我们 vanilla 族 | **真正的那一个** ⇒ 等那一行的 `want=／why=`（`no-request` ⇒ 键找不到；`tree-*` ⇒ 被录的答案拒绝） |
| c07 眼白：原作 `xukmi/MainAlphaPlus`／我们 `ForgeAlphaMasked` | **已知的近似，不是缺陷**，而画面效果未量 ⇒ 修法取决於那一行的 `supported=` |

## 2026-12-12（一百六十）脸的 sRGB 那一刀到画面了，而它一刀修掉两个可见缺陷 —— 第四个落点

### 一、驗收（B 线 `6b645beed`）

```
audit：cf_O_face _DetailMask srgb=1     （此前每一个建置都是 0）
额头：原作 241,231,231 / 落刀前 217,205,204 / 落刀後 240,229,228
鼻下：原作 240.3 sd 7.9 / 落刀前 229.6 sd 12.1 / 落刀後 238.7 sd 9.5
守门：c03 额头（G=0）前後逐字相同 ✓
```
⇒ **一个成因、两个症状**（鼻下那道「影」就是 detail mask 的鼻线被我们取得太强，不是阴影）
⇒ **而「G=0 的地方不该动」那条守门真的没动** ⇒ **那是这一刀範围正确的证据，不只是「没壞」。**

### 二、而这一格的完整叙述要连着落点一起讲

> **成因在 12-11 就定案**（sRGB 的 RT 对无旗标的 Texture2D，算术预测额头与鼻下两点都中），
> **而落点找了四次**：`resolve_head_detail_texture` → `unity::attach_material_texs` → 那个 KKUTS 早退
> → **真正的那一处是 `extract.rs:1636-1639` 的 `remove("_DetailMask")`**（卡有 ME detailmask 时换掉 PNG、
> 顺手丢掉取样记录，而没有人重标）。**前三次都在「脸在读卡器那棵树上不走的路」上。**
> **而第四次的关键是一个栏位**：`keys=`（见 MEASUREMENT_RULES 的「問『這個東西在不在』的時候，印出同一個容器裡還有什麼」）。

**而协调者那一半也记上**：**三次落点它都批准了，而三次都没有要一个「它在读卡器上真的变了」的读数**
⇒ **那是「门与 log 都不等於画面」在协调者身上的样子。**

### 三、残差与一个三小时前就写好的判别点

**残差**：额头 B 差 3、鼻下 **sd 还高 1.6**（而 sd 那一项的意义正是「那条线还没有完全变成原作那条」）。
**而判别点是耳朵**：先前那支等价臂（`_DetailMaskScale` = 0.2134）让额头落到 240 **而耳朵过亮**（183 对原作 172）
⇒ 当时的结论是**一个常数换不掉一条曲线** ⇒ **所以耳朵落在 172 附近 ⇒ 这一刀真的修好了，而且事後证明那个判断；
仍然偏亮 ⇒ 曲线在那一带还不对，这一格只能半结案。**（**写过而用上了 —— 与今晚那一族相反的一次。**）

## 2026-12-12（一百五十九）眼线那一格换了形状：**ME 过的部件把颜色烤进贴图**，而那让一支臂的数字作废

### 一、真正的早退不是 `has_tex`

**`head_body.rs:536 if let Some(png) = me_maintex(…) { … :573 return; }`** ⇒ **卡有那个部件的 ME 主贴图时走这一支**：
```
:537-545  base_color = mayuge→eyebrowColor / _kage→skinMainColor / eyeline→eyelineColor
:546-548  draw_color = ME 的 color 覆写 .or(base_color)
:555-557  mesh.texture_png = tint_png(png, draw_color)      ← 烤进贴图
:573      return                                             ← 在颜色写入那一支之前
```
⇒ **`ok.Mat show eyeline _Color` ＝ 1 在那条路上是设计如此**，**而 `has_tex=false` 只是我 stamp 的栏位**
（印的是 `texture_png.is_some()`，而这一支**之後**才填它）。

### 二、而那让 B 线那支臂的数字作废

**它的臂是在 UE 里设 `_Color=0.35`，而那个部件的贴图里已经乘过 `eyelineColor`** ⇒ **同一个颜色乘了两次** ⇒
> **「43,39,37 → 33,29,28、差从 +14 收到 +4」不是「送对了值」的证据，而是双重套用刚好压到那个区间。**
**⇒ 所以「把 `eyelineColor` 送到 `_Color`」在 ME 过的部件上是错的修法。**
**而我那一刀的範围是对的**（它在 `:573` 之後 ⇒ **ME 过的部件永远到不了它**）⇒ **但它也因此解释不了那组读数。**

### 三、新的候选（有机制、方向对、量级不足）

`tint_png`（`unity/tints.rs:461-469`）**在贴图自己的 sRGB 编码空间逐通道相乘**（`p * c` 在 0..255，没有线性化），
**而原作在 shader 里乘 `_Color`，也就是解码成 linear 之後**。
**纯幂次下两者相等，而 sRGB 暗部有一段直线的 toe ⇒ 恰好在眼线住的亮度上不相等，而我们偏亮**
（手算：贴图 128、颜色 0.35 ⇒ 我们 ≈45、原作 ≈41）⇒ **方向对，量级不足（B 量到 43 对 29）**
⇒ **候选，不是结论**；**分辨它的臂**：把 `tint_png` 改成在 linear 乘再编码回去（**会动到所有 ME 过的头部细节 ⇒ 要裁**）。

### 四、而 ME 换 shader 那一问（协调者②）：**我们有读、也有套，而它挂在「注册」上**

- **卡里有那一类记录**：`card.rs:1060` 读 `ShaderName`（`card.me_shader`）；
- **我们套**：`accessories.rs:943 apply_me_shader`，**头部在 `head_body.rs:372` 呼叫**（就在那个函式里）；
- **而 `:961 if registered`** ⇒ **只有当 `me_shader_registration(game_root, shader)` 说那支 shader 已注册时才换**
  ⇒ **那正是 `okLt me-shader` 那个被录的查询** ⇒ **若它答「没有」，我们静静留在原版材质上。**
- **而诊断已经存在**：`me shader ask role= material= want= supported=`（本机卡上是 `want=- supported=-`，**这张卡没有请求**）。
⇒ **所以那一问收成一条 grep，给 B 线**：**眼线那几个材质的 `me shader ask` 行里 `want=` 与 `supported=` 是什麼。**
**`supported=no` ⇒ 成因定案**（我们还在原版材质上 ⇒ **而那一句同时解释第三类的「值从别的材质漏过来」与「我们的脸跑 `_Flat`」**）。

## 2026-12-12（一百五十八）**洋红是合成本身**，而材质两代一样 ⇒ 认对 shader 名字不够

### 一、那个便宜的分割：CLI 自己的输出就是洋红

| 开关 | `path=` | `FACECOMPOSITE` |
|---|---|---|
| 关 | `legacy` | `rect_mean=(249,237,228)` `whole_mean=(243,226,217)`（正常的脸） |
| **开** | `create_skinface` | **`rect_mean=(255,0,255)` `whole_mean=(240,34,255)`** |

⇒ **合成的输出本身无效，不是 UE 那一侧的绑定** ⇒ **协调者的第二支判读成立**（而它倾向的也是这一支）。
（`FACETEX bytes` 也从 179301 掉到 32270 —— **一张几乎单色的图压得小**，那是同一件事的第二个读数。）

### 二、而材质两代一模一样 ⇒ 差别在 shader 程式

`FACECREATE-SLOTS`（新加的一行，无条件）：
```
KK   shader="Shader Forge/create_head"    tex_slots=["_paintmask=cf_face_00_mp"]
KKS  shader="Koikano/create_skinface"     tex_slots=["_paintmask=cf_face_00_mp"]
```
⇒ **材质带的东西完全一样** ⇒ **洋红不是「材质少了一个槽」。**
**而真正的差别在我们怎麼喂它**：`face_create_source.rs:173-175` 的 `textures=[…]` 是**按位置**排的
（`mask, cheek, main, lipline, paint0, paint_mask, paint1, mole, …`），**而那个顺序取自 KKS 那支 shader 的 register 配置**
⇒
> **认了 KK 那支的名字，不等於知道它的 register 配置与参数集 —— 两代的 shader 共用一个材质名与一个工作，
> 不共用一份 register 配置。而那正是「我们假设两个世代的同一条路是同一个东西」。**

### 三、所以那一格的状态（请照这个读）

- **仍然成立**：**KK 卡的脸从来没有走过真正的合成**（`b40258c4c` 的那个对照读数没有被动摇）；
- **被推翻**：**「只要认对 shader 名字就能走通」** —— 那是我那一刀隐含的假设，而它错了；
- **而开关预设关着 ⇒ 没有任何回归**；**而「开」那一侧目前不可用，所以 B 线那六项画面读数不该在它上面做**；
- **下一步要的不是名字，是表**：**`create_head` 自己的 register／参数配置**（texture 槽对到哪个 register、cb 的配置）
  ⇒ **那和 `Forge*.inl` 那一族是同一种工作**（我们有产生那些表的工具），**而它同时是 `[Gamma]` 那一读要用的同一份资料。**

### 四、而这一笔是今晚那条规矩最纯的一个实例（协调者的话）

> **「GPU bake 跑了、没有 REJECT、`path=create_skinface`」全部是真的 —— 而那一关只有看画面才过得了。
> 一个「流程跑完了」不是一个「结果对了」。**
**而今晚三次是同一件事**：**门只读原始碼的文字**（那一行在档案里，不是会跑）、
**log 只报流程的阶段**（跑完了，不是对了）、**而两者都不等於画面**
⇒ **检查的对象比检查的结论浅一层。**

## 2026-12-12（一百五十七）髮的影色去了哪：**它被一个光照权重挡着，而权重 0 时那一项恰好变 1**

### 一、那五次读的去向（`ForgeHairProgram.inl`，带 installed DXBC SHA）

```
:107  r6    = 1 - cb0[17].wxyz          // cb0[17] = _ambientshadowG（偏移 272）
:109  r1.w  = cb0[17].w*0.5 + 0.5
:113  r2.yzw= saturate(select(0.5<r1.w, …))      // 底层：ambient shadow 那一组
:115  r2.yzw= r2.yzw * cb0[6].xyz        // ← _ShadowColor 第一次：乘上去
:116  r2.yzw= r2.yzw + r2.yzw            //   ×2
:117  r4    = cb0[6].xyz - 0.5           // ← 第二次
:120  r4    = (0.5 < cb0[6].xyz)         // ← 第三次：逐通道分支
:121  r2.yzw= saturate(select(r4, r3, r2))
```
⇒ **那是一个 overlay／hard-light 混合：`_ShadowColor` 是叠在 `_ambientshadowG` 上的那一层**
（`0.5` 的分支、`×2`、`1-2(1-a)(1-b)` 的形状都在）。

### 二、而它的权重是光照项，而那正是「臂没反应」的机械解释

```
:92-95  r0.w = dot(normalize(cb2[0].xyz), r2.xyz)   // NdotL（cb2[0] 是光方向）
:96     r2.x = r0.w*0.005 + v1.z                    // 加上一个顶点输入
:105    r0.w = r6.x - r2.x
:106    r0.w = r0.w * 0.5
:123    r3.yzw = 1 + r0.w * (混合结果 - 1)          // ← 权重在这里
```
⇒ **`r0.w ≤ 0` 时 `r3.yzw` 恰好是 1 ⇒ 那一整项不作用** ⇒
> **`_ShadowColor` 设成任何值都不会动一个像素 —— 不是因为它没有消费者，
> 而是因为它的消费被一个光照权重乘成了 0。那是「臂没反应」的第四种意思的机制。**

### 三、而这推出一个便宜的分辨臂（给 B 线，一行 `ok.Mat set`）

**改 `_ambientshadowG`（`cb0[17]`）而不是 `_ShadowColor`**：
- **它动了画面 ⇒ 这条链是活的，只有 `_ShadowColor` 那一支被权重挡掉**（那时要查为什麼权重在深髮区是 0）；
- **它也不动 ⇒ `r0.w` 在那里就是 0** ⇒ **整条「阴影色」在我们的 renderer 里是惰性的**
  ⇒ **而那一句同时解释「深髮区亮 3.5 倍」与「臂完全没反应」，一个成因两个症状。**
**而若是後者，该查的是权重的输入**：**光方向 `cb2[0]`**、**`v1.z` 那个顶点输入**（UV／ramp 坐标那一族）
⇒ **两者都不是材质参数** ⇒ **那一格就不是「颜色取值」，而是「我们喂进去的光照或顶点资料」。**

## 2026-12-12（一百五十六）KK 脸合成的开关：**两边实测，而那个阻挡项的读数回答不了它要回答的问题**

### 一、开关（`OK_FACE_CREATE_KK=1`，预设关，`167e37c57`）

两处一起认 KK 的拼法（材质那一关与 pixel DXBC 那一关 —— 原本都只认 KKS，开了第一关会在第二关失败）。
**实测（KK 树，klara）**：关 ⇒ `path=legacy`；**开 ⇒ `path=create_skinface`，无任何 reject／fallback**
⇒ **两关都过、GPU bake 跑了 ⇒ 这张 KK 卡的脸第一次由原作自己的合成产生。**
**门**：清单的两个分支 ＋ **「档里不准再把 shader 名字写死成 KKS」** ＋ 反面臂 101。

### 二、而那个阻挡项（`ok_cards.lua verify` 开与关）：**数字一样，而它证明不了该证明的事**

| 卡组 | 关 | 开 |
|---|---|---|
| `CrowdAPNG --sample 10`（11 张） | 11 cards, **0 failed**, 4/77 outfits lack items (0 severe) | **完全相同** |
| `StreetHeroines`（18 张全跑） | 18 cards, **1 failed**, 21/126 lack items (2 severe) | **完全相同** |

**而那个 1 failed 在两边都有** ⇒ **既存的，不是这一笔造成的**（请不要把它算在这个开关上）。
**⇒ 但这个读数有一个限界，而我自己点出来**：
> **这些 OK 卡若是 KKS 来源的，那麼开关对它们本来就不生效 —— 那个比较测的是「没有回归」，
> 而不是协调者要的那一件：「KK 来源的既有 OK 卡在开关开着时还开不开得了」。**
**而我无法在本机确认这几组卡的世代**（卡内的游戏树记录不是纯 ASCII，前 4 KB 扫不出来）
⇒ **所以这一格的阻挡项仍然未解**，而要解它需要**一张 KK 来源的既有 OK 卡**（或先转一张、再在开关两边 verify）。
⇒ **这是「检查回答的是另一个问题」那一族的第十个**：**一个开关在那组样本上本来就是 no-op。**

## 2026-12-12（一百五十五）**眼线的颜色落了**（上下两条）；而髮族的签名扫描否掉了一整条推论

### 一、那一刀（`head_body.rs`，上下眼线的 `_Color`）

**成因**：写 `_Color` 的那一支的条件是 **`ln.ends_with("_kage")`** ⇒ **只有眼线阴影被写**，
**而上／下眼线留着 prefab 的 1** —— 尽管 `head_detail_source_spec(:222/:226)` 早就替它们选了 `eyelineColor`，
**而我们的 log 也印了那个颜色**。
**落刀**：新增 `else if ln.contains("eyeline")`，写 `me_color.unwrap_or(tint)`、**原始值不转换**
（B 线的臂：原始 0.35 对上 ⇒ 43,39,37 → 33,29,28，原作 29,27,25，差从 +14 收到 +4）。
**实测**（klara，`OK_PROFILE=1`）：
```
eyeline color written=_Color part=cf_o_eyeline      prefab_was=Some([1,1,1,1]) tint=[0.976, 0.887, 0.662, 1]
eyeline color written=_Color part=cf_o_eyeline_low  prefab_was=Some([1,1,1,1])
EYEFAMILY part=cf_O_eyeline … mat_Color=Some([0.976, 0.887, 0.662, …])
```
⇒ **上下两条都涵盖**（B 线问的那一件）⇒ **而「17／19 对 24」那个未解项可能跟着关掉，要它在同一张图上量。**
**两道门**：`the_eye_lines_colour_reaches_the_material`（**钉这一支自己的第一行注解当锚**，
不是 `ln.contains("eyeline")` —— 那个拼法在档里有三处，钉它会把别人的分支算进窗口）
＋ **只删我这一支的 insert 的反面臂 ⇒ 101**。

### 二、而「我们算对了却没到材质上」这是今晚第三次 —— 有没有共同的窄口？**没有**

| | 算对了的东西 | 它为什麼没到 |
|---|---|---|
| 1 | `_DetailMask` 的 srgb 位 | **落点那个函式，脸不经过它**（`resolve_head_detail_texture` 服务头部细节） |
| 2 | 2048 的画布 | **下游另一层把它对折**（`OKRuntimeTextureMaxDimension=1024`，不同的层） |
| 3 | `eyelineColor` | **写入那一支的条件漏了这个 case**（只有 `_kage`） |

⇒ **三个形状互不相同：错的落点、下游的夹限、漏掉的分支** ⇒ **没有一个位置能一次修掉三格。**
**而共同的那件事不在碼里，在仪器里**：
> **三次的 log 印的都是「我们挑的值」，不是「材质上的值」 —— 所以一行 `我们送了 X` 从来不是证据。**
**而那一半是可以修的，而且这一刀已经照做**：**新那行同时印 `prefab_was=`（写之前材质上的值）与写进去的值**
⇒ **一行就能分辨「没送」与「送了被覆写」** ⇒ **请把这个形状当成这一类 log 的最低要求。**

### 三、髮族的签名扫描（协调者③，纯读碼）：**没有一支符合**

B 线的签名是「`_Color` 有效、`_ShadowColor` 无效」。扫我们手上全部髮族（bindings 的 cb 偏移 → program 的读取次数）：

| 族 | `_Color` | 影色 | 符合？ |
|---|---|---|---|
| ForgeHair／ForgeHairFront | `cb0[12]` ×1 | **`cb0[6]` ×5** | ✗ |
| KKUSSHair | `cb0[9]` ×1 | **`cb0[13]` ×5** | ✗ |
| KKUTSHair | `cb0[5]` ×1 | **`cb0[63]` ×5** | ✗ |
| KoikanoHairSun0／1 | `cb0[7]` ×1 | **`cb0[11]` ×5** | ✗ |

⇒ **每一支都读影色五次，而只读 `_Color` 一次** ⇒ **「影色没有消费者」在任何一支上都不成立**
⇒ **照协调者的第三支判读：那表示影色在那一支里被别的东西乘成 0、或被覆写** ⇒ **而那是「臂没反应」的第四种意思的变体。**
**而一个附带的观察**：**五次读 对 一次读** ⇒ **影色参与的运算比 `_Color` 多**，
**而那恰好是「它容易被某一项乘成 0」的形状**（例如一个 ramp 或 mask 在那一带是 0）。

## 2026-12-12（一百五十四）**KK 卡的脸从来没有走过真正的合成** —— 挡住它的是一个 shader 名字

### 一、读数（同一支 CLI、同一个指令，只换游戏树）

| 树 | `cf_m_face_create` 的 shader | 结果 |
|---|---|---|
| **KK**（`F:/Koikatsu/Koikatsu1/Koikatu`） | **`Shader Forge/create_head`** | **`FACECREATE-REJECT` ⇒ `path=legacy`** |
| **KKS**（`D:/KoikatuSunshinezz`） | `Koikano/create_skinface` | **`path=create_skinface`** |

挡住它的那一行是 **`face_create_source.rs:130`**：
`if material.shader != "Koikano/create_skinface" { return None; }`
（**而同一个名字还在 `:176` 被用来找 pixel DXBC** ⇒ 两处都只认 KKS 的拼法。）

### 二、而这不是「保真度差一点」，是两个不同的合成

- **create 那一支**（`face_create::bake`）**画原作那一组分层**：mask 调制的 main ＋ **cheek ＋ lipline ＋ paint×2 ＋ mole**，
  每层有自己的 UV 矩形与颜色（`face_create.rs:67-75`，顺序与 `ChaControl.cs:3610…3768` 一致）；
- **legacy 那一支**（`compose_face_texture_legacy`）**是手写的近似**：基底贴图 ＋ tint ＋ **口腔填色**（`face_texture.rs:440-469`）
  ⇒ **那几层它一层都不画。**
⇒ **所以 B 线量到的「下唇线比较细、比较浅」（~1 px／最暗 194 对原作 ~3 px／176，而且 1024 与 2048 逐值相同）
有了成因**：**我们显示的是基底贴图自带的那条线，而不是原作画上去的 lipline 那一层。**
⇒ **而它一次解释一整族**：**cheek、paint、mole 同样没画** ⇒ **那张「我们少画了一层」的清单其实是「少画了五层」。**

### 三、而四个出口原本全部无声（这一格的方法论）

`path=legacy` 只说结果 ⇒ **它从不说是哪一个测试拒绝的**。这一趟补了四个名字：
`FACECREATE-FALLBACK`（list entry／GPU quality）与 **`FACECREATE-REJECT`**（材质不存在／**shader 名字不符**）。
⇒ **而找到它要四轮**，而其中两轮是我自己的错：
**①我先答了「六层我们全都画」—— 那是 create 那一支的碼，而两张卡与读卡器走的都是 legacy**
（**今晚第三次「答了另一条路」**）；
**②而我扫 `?` 出口的 regex 窗口只到 `:92`，函式却长到 `:215`** ⇒ **漏掉真正的那一个**
（**今晚第二次窗口太短**；上一次的教训是「先数出现次数」，这一次是「先确认窗口覆盖整个函式」）。

### 四、修法的形状（未落刀，要协调者裁）

**认 KK 的拼法**（`Shader Forge/create_head`）＋ **`:176` 的 DXBC 查询同样加上那个名字**
⇒ **而那会让每一张 KK 卡的脸从「手写近似」换成「原作的合成」** ⇒ **那是一个很大的画面变化**，
⇒ **所以要 B 线先量**：**换过去之後，脸整体与原作的差是变小还是变大**（**下唇线该变成 ~3 px／176 那一带**）
⇒ **而这一刀落下去之前，`absent=`／`okLt` 那一类的影响也要想**（**create 那一支会去读 create 材质与它的贴图**）。

## 2026-12-12（一百五十三）眉色那一刀：**Rust 送的就是原作那个值**，而多那一次解码在 UE，**而它带着一个成文的理由**

### 一、我们这一侧的读数（klara，KK 树，`OK_PROFILE=1`）

```
EYECASE  part=cf_O_mayuge       material=cf_m_mayuge_00  shader=Shader Forge/toon_eyew_lod0
         exact="_shadowcolor"=[0.6298235, 0.6403289, 0.747]
EYEFAMILY part=cf_O_mayuge  delivered _ShadowColor=[0.6298235, 0.6403289, 0.747, 1.0]
          mat_shadowcolor=Some([0.6298235, 0.6403289, 0.747, …])
```
⇒ **①资产序列化的拼法是小写 `_shadowcolor`，与那一族宣告的拼法一致**（`ForgeEyeWhiteLodBindings.inl:7`）
⇒ **「孤儿值被我们用大小写 fallback 复活」那个嫌疑在这张卡上不成立**；
⇒ **②值就是 B 线说的原作那三个数**；**③而 Rust 原值送出，一次都没转。**
**而宣告预设也正是同一组**（`:19` `FLinearColor(0.6298235…, 0.6403289…, 0.747…)`）⇒ **三者同值。**

### 二、多那一次解码在哪：**UE，而且是一条写明理由的碼**

`KKRuntimeSharedMaterial.cpp:112-114`：
```cpp
// Unity Color properties are sRGB-authored even without [Gamma].
float Linear(float V){return V<=.04045f?V/12.92f:FMath::Pow((V+.055f)/1.055f,2.4f);}
```
⇒ **精确的 sRGB 曲线** ⇒ **`Linear(0.6298235) = 0.3545`** ⇒ **就是 B 线量到的那个数。**
（另有一处是旧的 UE 材质图：`KKPreviewActor.cpp:2091-2101` 对 `ShadowTint` 做 `Pow(…, 2.2)`，
注解写「Convert the gamma-space material value for emissive output」⇒ **同一个意图的另一条路**。）

### 三、而这让那一刀多一个必须先问的疑点（落刀前）

Unity 的规则是：**Linear 专案里 `Color` 属性在上传时由 sRGB 转成 linear，除非 shader 宣告 `[Gamma]`。**
⇒ **所以我们那条转换可能正是 Unity 的行为，而不是缺陷** ⇒ **分辨它的是一个问题**：
> **B 线那个「原作 0.6298」是从哪里读的 —— 材质上存着的值（`material.GetColor`），还是 GPU 常数缓冲区里上传後的值？**
- **存着的值 ⇒ 两侧都是 0.6298**（我们存的也是）⇒ **那个比较是「原作的存值 对 我们的上传值」，两个不同的量**
  ⇒ **这一格可能根本没有缺陷，而那一刀会把一个正确的转换拆掉**；
- **常数缓冲区的值 ⇒ 原作没有转** ⇒ **那麼那个属性应该是 `[Gamma]` 宣告的** ⇒ **我们的转换对它是错的**
  ⇒ **而修法是「这一族不转」，而不是「全部不转」。**
⇒ **这是「检查回答的是另一个问题」那一族的第九个**（**同一个名字的两个量：存值与上传值**）。

### 四、而两件收尾（协调者的裁决与撤回）

**①那个场景 env 整段撤掉了**（`AOKStreetSocialScene::BeginPlay`，-12 行，回到原状）：
**UE 的 1024 比我的 2048 紧 ⇒ GPU 贴图本来就是 1024 ⇒ 那个夹限一点 VRAM 都没省**
⇒ **而既然要绑住下游，那一层政策就是多余的** ⇒ **一层胜过两层，所以撤掉而不是改注解。**
**②而合成那一侧的上限改成跟着下游**：`our_canvas_cap()` 的预设 **＝ 1024**，
**而它读的是 UE 读的同一个变数 `OK_RUNTIME_TEXTURE_MAX`**（只接受 2048／4096）
⇒ **一个旋钮同时动两层**，`OK_OVERLAY_CANVAS_CAP` 仍可覆写（给只量合成的臂）。
> **一个夹限不该高过它下游那个夹限 —— 高出来的那一段是算了再丢掉。**
**而那一刀的机制全部保留**（画布规则、`KSOX.cfg`、三道门、`INSTALLATION_SETTINGS`、两层快取键）
⇒ **它是「正确但目前被下游夹住」，不是失败** ⇒ **UE 那个上限日後提高时它立刻有用。**
**③而那个大小写我照①改了**（不是只加注解）：**`RTSITE` 印部件自己的拼法（`cf_O_face`），比对仍用小写**
⇒ **因为下一个人不会先读注解再 grep。**

### 五、而 2048 的臂正式结案（B 线量的，我的结论跟着改）

**尺寸真的到了**（`OK runtime texture max side 2048`、脸三张卡都 `2048x2048 sRGB`）**而画面一个像素都不差**
（眼／嘴的 `mean|dx|` 逐卡相同到小数第二位；c12 下唇线剖面逐值相同）⇒ **维持 1024。**
> **而那支 2026-12-04 的量测臂在产品里当了八天的预设值 —— 这一条比今晚任何一条都更该被看见。**

## 2026-12-12（一百五十二）头发的阴影色：**原作那个值是一个 mod 写进卡里的，而我们四个套用点里没有一个是头发**

### 一、先把「我们少了阴影项」那一支判掉

`ForgeHairBindings.inl` **routed**：`{"_ShadowColor", 0, 96, 4, 0, 0}` ⇒ **cb 偏移 96 ⇒ `cb0[6]`**；
而 `ForgeHairProgram.inl`（**header 带 `Exact installed DXBC; SHA256 b756d52d…` ⇒ 它就是原作装着的那支**）
**读 `cb0[6]` 五次** ⇒ **那一族确实消费这个参数** ⇒ **「我们少了那一项」死了。**
**而宣告预设是 `0.628, 0.628, 0.628`**（`GForgeHairProperties`）⇒ **所以「我们是 1」不是预设，是被谁覆写的。**

### 二、原作那个值从哪来：**一个角色编辑器的 mod**

`kk_decomp\plugins\KK_Plugins\KK_HairShadowColorControl\HairShadowColorControlPlugin.cs`（**KK 世代**）：
`:34 ShadowColorPropertyName = "ShadowColor"`、`:104 SetShadowColor(...)`、`:118`
`component.SetMaterialColorProperty((int)kind, MaterialEditorCharaController.ObjectType.Hair, val.material, "ShadowColor", …)`
⇒ **玩家在捏人画面选髮影色，plugin 把它写进 MaterialEditor 的角色资料** ⇒ **也就是存在卡里**
（ObjectType **3 ＝ hair**，属性键 **`shadowcolor`** —— 没有底线，而我们那一侧 `trim_start_matches('_')` 正好对得上）。

### 三、而我们那一侧少了什麼（候选，在我的区）

`apply_me_shadow_color` 的**全部四个呼叫点**：`extract.rs:1196`（**body**）、`:1686`（**head**）、
`:2003`（**head**）、`:2030`（**head**）⇒ **没有一个是 `hair`**，
**而头发在 Rust 侧是自己的 role**（`extract.rs:2153/2161/2183/2230/2240/2245` 的 `role.contains("hair")`）
⇒ **候选：卡里有髮影色，而我们从不套到头发** ⇒ 材质留在资产的 1 ⇒ **不压暗 ⇒ 深发区亮 3.5 倍。**

### 四、而这个候选有一个前提要先量，不要直接落刀

**它只解释「卡里真的有那一笔 ME 资料」的卡** ⇒ **要 B 线答一件**：
**那几张卡的 ME 颜色里有没有 `ObjectType=3`（hair）、属性 `shadowcolor` 的项？**
- **有 ⇒ 成因定案，修法是把那个套用点补到头发那一支**；
- **没有 ⇒ 原作的 0.830／0.866／0.941 来自别处**（plugin 的 `_DefaultColor` 在载入时套、或资产本身）
  ⇒ **而那时「补套用点」会是一个套不到东西的改动。**

**而还有一件对不上，要 B 线一起答**：**它用 `ok.Mat set` 设了 40 个 slot 却一个像素都没动**
⇒ **若绑的是 ForgeHair，`cb0[6]` 被读五次，设了该有变化** ⇒ **所以要它回报头发那些 slot 的材质名**
（`ok.Mat show`）：**`KoikanoHairSun0..7`／`KKUSSHair`／`ForgeHairFront` 都是另一族、另一套 cb**
⇒ **这正是「臂没反应有两种意思」的第三种：臂打在另一族上。**

## 2026-12-12（一百五十一）停止猜落点：**让每一个 writer 自己报名** —— 而那个仪器一半已经存在

### 一、为什麼不再猜

**脸的 `_DetailMask` 在 B 线四张卡上都是 `srgb=0`，而 body 与五个头发部件都是 `srgb=1`**
⇒ 那条路整体是通的，只有脸没拿到 ⇒ **而我已经猜错两次落点**（`resolve_head_detail_texture`、
`attach_material_texs`），**每一次的代价是别人的一整趟开卡**。
⇒ **所以改成：每一个会写 `runtime_textures` 的地方印出自己的名字。**

### 二、而一半已经存在（又一次「先找现有的那个」）

**`clothes_texture::set_runtime_texture` 本来就有 `OK_TEXSET=1`**，印 `OKTEXSET-WRITE at=<档>:<行>`，
**而它带 `#[track_caller]`，连「每个 wrapper 都要带，否则站名指到 wrapper」都写在注解里**（264-91）。
⇒ **它的缺口是**：**它只看那个漏斗** ⇒ **直接的 `.insert` 与 `.remove` 它一行都看不到**
⇒ **而脸的设定正是在漏斗之外被决定的。**

### 三、所以 `RTSITE` 补的是那个缺口（`OK_RTSITE=1`／`=<属性清单>`，`OK_CARD_TEX_SIZES` 时自动跟 `_DetailMask`）

| 站 | 在哪 | 它能做的事 |
|---|---|---|
| `unity.attach_material_texs` | `unity.rs` | 写入条目（我那一刀的位置） |
| `head_draw_overrides.me-detailmask.non-native` | `head_body.rs:99` | **删掉条目**（ME 有 detailmask 而材质不是 native item） |
| `push.non-source-program` | `push.rs` | **删掉条目** |
| `catalog.assign_display_texture_settings` | `catalog_textures.rs` | 写 **part**（不是 mesh），没有 sampling 时**删掉** |
| `session.appearance-extend` | `session.rs` | mesh → part 的搬运 |
| `<档>:<行>` | `set_runtime_texture` 的每个呼叫点 | helper 那一族（`mark_material_editor_texture` 等） |

**而警报让它响过一次**（自己那条规矩）：以 `OK_RTSITE=_MainTex` 开 klara ⇒
`catalog_textures.rs:448 ×8`、`head_body.rs:893/782/1032/524/977/521`、`extract.rs:1616` ⇒ **helper 那一族报名正常。**
**本机 `_DetailMask` 的读数**：`cf_o_face cf_m_face_00` **只由 `unity.attach_material_texs` 写，`srgb=1`，没有任何 remove**
⇒ **我这边是对的** ⇒ **所以 B 线那四张（KKUTS 脸）的 `RTSITE` 是答案所在。**

### 四、而两件收尾（协调者裁的）

**①多角色场景的夹限我自己接**（`AOKStreetSocialScene::BeginPlay`，街区与百人房走同一个入口）：
`OK_OVERLAY_CANVAS_CAP=1024` ＋ 一行 `OK overlay canvas cap=1024 (multi-character scene)` ＋ 呼叫点旁写明理由
（8 GB VRAM、十个角色、一张 2048² RGBA 脸 16 MB）；**而启动器给了明确值就不覆盖**（量测臂还能调高）。
> **原则：是我的改动造成那个风险，收尾就是我的 —— 把自己制造的缺口交给别条线，等於让他们在不知情下替我付代价。**
**②而那个 memo 洞硬化了**（不留「目前无害」）：`view_memo` 的键加上 `(KSOX 倍数, 我们的夹限)`
⇒ **因为①之後夹限是由场景在启动时设的** ⇒ 旧的前提（一 process 一政策）已经只剩一半。

## 2026-12-12（一百五十）**UE 自己有一个 1024 的上限**，而它就是「Rust 算出 2048、画面还是 1024」的全部解释

### 一、那一行碼

`KKRuntimeMaterial.h:4`：**`inline constexpr int32 OKRuntimeTextureMaxDimension = 1024;`**
`KKRuntimeMaterial.cpp:152`（`OKBuildRuntimeTextureMips`）：
```
int32 TargetWidth=Width,TargetHeight=Height; const int32 MaxSide=OKRuntimeTextureMaxSide();
while(TargetWidth>MaxSide||TargetHeight>MaxSide){ …对折… }
if(TargetWidth!=Width||TargetHeight!=Height) M=Resize(M,Settings,TargetWidth,TargetHeight);
```
而 `OKRuntimeTextureMaxSide()`（`:44-50`）：**读 `OK_RUNTIME_TEXTURE_MAX`，而它只接受 2048 或 4096**，
否则用那个常数 **1024**；**而它的注解自己写着那是 2026-12-04 的一支量测臂**
（「whether shrinking 2048 sources to 1024 matters on screen」）。
⇒ **所以每一张 runtime 贴图在 UE 这一侧都被夹到 1024** ⇒ **我们合成的 2048 回到 1024**
⇒ **而 srgb 旗标活着（它是另一个栏位）** ⇒ **B 线那组读数（`1024x1024 sRGB`、画面只差 4／9 像素）一字不差地对上。**

### 二、而这把两件事同时解决

**①画布那一格的「没解释」解释完了**：**Rust 侧对（legacy 那条路会跟着长大 —— `face_texture.rs:297-306`
把 KSOX FaceOver 先合成、`(w,h)` 才取尺寸）；UE 侧夹掉。**
**②而那个一行的臂不必写碼**：**`OK_RUNTIME_TEXTURE_MAX=2048` 开读卡器** ⇒ 脸该变 2048、画面该变
⇒ **若变 ⇒ 成因定案；若不变 ⇒ 还有第三道夹。**

### 三、而协调者裁的「第二层」其实已经存在，而且在我下面一层

**我加的 `OK_OVERLAY_CANVAS_CAP`（预设 2048）夹的是「合成的画布」**（影响合成成本与 OK 卡大小）；
**而 UE 的 `OKRuntimeTextureMaxDimension`（1024）夹的是「GPU 贴图」**（影响 VRAM）。
⇒ **两者都在，而现在 UE 那个更紧** ⇒ **所以多角色场景的保护「其实已经有了」**，
而要让读卡器看到 2048，**该动的是 UE 那个常数／env，不是再加一个我的**。
⇒ **而这正是今晚那条规矩的又一次**：
> **在加一个夹限之前，先找现有的那个** —— 我加了一个 2048 的上限，而真正生效的是下游一个 1024 的上限，
> **它比我的早八天，注解里还写着它自己的量测臂。**

## 2026-12-12（一百四十九）脸贴图的生产者：**两条路都在 Rust**，而画布写死在 create 那一支

### 一、生产者（协调者问的三件，读碼答）

**①谁产生**：`face_texture.rs:208-227` 只有两条路，**都是 Rust**：
`face_create_source::compose`（log `face compose path=create_skinface`）与 `compose_face_texture_legacy`（`path=legacy`）。
**而 create 那一支里面有一个 GPU 烘焙**：`face_create_source.rs:180`
`crate::face_create_gpu::bake(&shader, &textures, &inputs, size, size, quality)`
⇒ **它不是另一个「最终贴图的生产者」，而是 create 这条路的实作** ⇒ **而 CLI 上它回 None、落到 legacy**
（本机两张卡都印 `path=legacy`）⇒ **所以 CLI 与读卡器走的可能是不同的那一支，这一点本身要印出来才知道。**

**②画布从哪里来**：**`face_create_source.rs:170` 写死 `if character_hi_poly() {1024} else {512}`**，
而那个 `size` 直接喂给 `bake(size, size, …)` ⇒ **脸的 base 画布是 1024**；
**而 KSOX 的 overlay 在 `:184` 之後才套**（`composite_overlay`）⇒ **我那一刀长大的是「合成的输出」，不是 create 的画布**
⇒ **两件事都对、但不是同一个尺寸**：B 线在读卡器 log 读到的 `canvas=2048` 是合成那一步，**而 create 仍然在 1024 烘**。

**③那个 srgb 位**：与 GPU 无关 —— 它走的是 part 的 `runtime_textures`（已修，一百四十八）。

### 二、所以那一行 log 加了（协调者要的那个，永久挡掉这一类来回）

**`FACETEX part= size= bytes= _MainTex=[srgb… mip…]`**（`report_face_main_texture`，**不behind env var，两边都写**）
⇒ 它印的是**part 交出去的那份 bytes**（尺寸直接读 PNG 的 IHDR）⇒
**读卡器里把它与 `ok.Mat show cf_O_face _MainTex` 并排，就把问题切成两半**：
- **FACETEX 2048 而 UE 1024 ⇒ 掉在 UE 那一侧**；
- **FACETEX 1024 ⇒ 掉在我们这一侧**（合成的输出没有成为 part 的贴图）。
**本机读数**：`luo_tianyi_2024`／`klara` 都是 `size=1024x1024 _MainTex=[srgb1 mip1]`、`path=legacy`
⇒ **而两张都没有脸 overlay** ⇒ **本机复现不了那个案例，那一行要在读卡器上读。**

### 三、而顺手发现一个快取的洞（还没改）

`face_texture.rs:221` 的 `view_memo` 键是 `card.source_digest ＋ skin ＋ skin_sub ＋ overlays 的雜凑`
⇒ **不含 KSOX 的倍数、也不含我们的夹限** ⇒ **同一个 process 里若那个政策变了，会拿到旧尺寸的结果。**
（`png_transform_cache` 那一层我已经把两者放进键了，而这一层没有。）
⇒ **读卡器一个 process 一个政策 ⇒ 目前无害**；**而它是「新读一份设定要问三个地方」的第三个** ⇒ 见下一条规矩。

### 四、规矩（协调者①要的那条，而它现在有三个洞不是两个）

> **每多读一份那台机器上的设定，要同时问三件**：
> **①它要不要进 OK 卡的清单**（`gamefs::INSTALLATION_SETTINGS` —— 否则卡不可携）
> **②它要不要进快取的键**（`png_transform_cache` —— 否则跨设定互相污染）
> **③它要不要进 process 内的 memo 键**（`view_memo` 那一族 —— 否则同一次执行里改了政策会拿到旧答案）。

### 五、而那条画布规则现在有两处独立复现（协调者要的注明）

**B 线归纳（7 点，有效样本 3）＋ 我这边 3 例（含「不长大」那一支的负例）** ⇒ **共 6 例、两处独立、含负例**
⇒ **`canvas = clamp(max(base, 最大 overlay), base, base × mult)` 从归纳升级为可以依赖的规则。**

## 2026-12-12（一百四十八）那一刀的位元没走到画面 —— **而两道门全绿，因为它们守的是「我们写对了」**

### 一、读数（协调者的②，一行就分辨出来）

我在 `DETAILMASK` 那一行补上那个五元组（`rt=[filter wrap,wrap srgb mip]`）⇒ 跑真卡：
```
rt=[filter1 wrap0,0 srgb0 mip11]      ← 改之前（而两道门是绿的）
rt=[filter1 wrap0,0 srgb1 mip11]      ← 改之後（sg／klara／lan 三张都是）
```
⇒ **分支是「Rust 这一侧」**：**`cf_O_face` 在开卡时不经过 `resolve_head_detail_texture`** ——
那个函式走的是**头部细节**（眉毛、眼线…，`extract.rs:1861/:1960`），**而脸不走它**
⇒ 位元留在一个没人读的地方，part 从 mesh 建起来时还是 0。
**而 C++ 那一侧是无辜的**：`KKRuntimeMaterial.cpp:292` 明明写着 `S.SRGB = Raw.srgb != 0;`
（`ok_part_texture_settings` 回 0 时才抄，而 FFI 读的是 `s.parts[i].runtime_textures`，`ffi.rs:2672-2675`）。

### 二、修法：**marks 要落在「条目被写进去的那一处」**

移到 `unity::attach_material_texs` 里 `_DetailMask` 条目被 insert 的那一行旁边
（scope 用部件名 ＋ 材质名，`cf_O_face` 与 `cf_m_face_00` 任一含 `face` 即算）
⇒ **那是脸的遮罩躲不掉的唯一一处** ⇒ **没有顺序窗口。**
（借用上要用 map 版 `mark_face_detail_mask_srgb_map`：那里材质已经从 mesh 借出去了。）

### 三、而两道门为什麼没挡住（协调者③，而这是这一族的下一级）

- 第一道守**「键／位元算得对」**（`settings[3] == 1`）—— 它是对的；
- 第二道守**「有人呼叫」**（档里有那个 call）—— 它也是对的；
- **而没有人守「它被消费者拿到」** ⇒ 而那正是出问题的那一段。
⇒ **补了第三道**：钉在**写入条目那个漏斗**上（`the_binding_site_marks_it`，反面臂 101）。
⇒ **而第四级我做不到，所以写明**：
> **「位元在 mesh 上」是测试看得到的；「位元到了 UE 建出来的那张贴图上」需要一个 session、一棵游戏树与读卡器**
> ⇒ **答它的是两行 log**：我这支仪器的 `rt=[… srgb …]`，与读卡器侧 `OK_MATERIAL_BINDING_AUDIT` 的 `srgb=`
> （`KKRuntimeMaterial.cpp:298`，**那一行本来就在，不必新加碼**）
> ⇒ **所以这一类的一刀，门全绿不代表做完 —— 做完是「有人读过那两行之一」。**

### 四、而这是同一个晚上第二次「我们这一侧变了、画面没变」

第一次是 Pregnancy（`rest` 变了而画面没动，痛点线）。**两次的共同形状**：
**改动落在一个「看起来是那条路」的函式里，而真正的那条路从旁边绕过去** ⇒
**而两次都是读数（不是门）发现的。**

## 2026-12-12（一百四十七）今晚最省钱的一条规矩：**设计臂之前，先找那个东西自己的文件**

> **在设计一个臂之前，先找那个东西自己的文件** —— **一个 plugin 的 cfg 注解、一个 shader 的档头、
> 一个工具的 `--help`，都可能把你要量的那条规则直接写出来。**
> **实例**：`Texture size limit` 的三个值与它们各自的语义，就写在那台机器的 `KSOX.cfg` 注解里；
> 而为了分辨两个模型，协调者差点让 B 线去**改使用者的游戏安装**（那个请求已撤回 —— **动使用者的安装要有
> 必要性，而必要性没了**）。
> **而同一族的第二个实例是今晚更早那一次**：`KKUTSProgram.inl` 的档头带着原作已安装 pixel shader 的
> **DXBC SHA256** ⇒ 「我们与原作的式子是不是同一条」本来也不必量。

> **而延伸一句**：**连「使用者那台是多少」也有两个答案 —— 他改过的，和 mod 的预设。**
> （`KSOX.cfg` 的预设 `OriginalX2` 就是後者，而它推翻了这一格的裁决。）

## 2026-12-12（一百四十六）那个上限不必用臂去分辨 —— **KSOX 自己的 cfg 把规则写出来了**，而预设就是 ×2

### 一、出处：这台机器上的 `KSOX.cfg`（`BepInEx/config/KSOX.cfg`，Skin Overlay Mod v7.1）

```
[General]
## If an overlay has a higher resolution than the base image, allow the finished texture to be this much
## larger than the base image size. Original will force the same resolution as the original texture,
## OriginalX2 will allow sizes up to twice as large. …
# Setting type: TextureSizeLimit
# Default value: OriginalX2
# Acceptable values: Original, OriginalX2, Unlimited
Texture size limit = OriginalX2
```

⇒ **规则不是归纳出来的，是那个 plugin 自己描述的**：
> **画布只在「overlay 比 base 大」时长大，而长大的上限是 base 的倍数：`Original` ＝ ×1（强制 base）、
> `OriginalX2` ＝ ×2、`Unlimited` ＝ 不设限。**

⇒ **而协调者那两个模型因此判了**：**①「上限＝base × KSOX 的倍数」成立**；
**②「恒为 base×2、与设定无关」被 cfg 的描述否掉**（`Original` 明写「强制与原贴图同解析度」）
⇒ **那个臂（把设定改成 `Original` 重拍）会确认它，而答案已经有出处，不必等。**

### 二、而有一件把「影响面」整个翻过来：**预设就是 `OriginalX2`**

**`# Default value: OriginalX2`** ⇒ **一个装了这个 mod、从来没动过设定的玩家，拿到的就是 ×2**
⇒ **所以这不是「开了那个设定的少数机器」** ⇒ **是「装了 KSOX 且没特意关掉的所有机器」**
⇒ **而「我们固定 base」在那些机器上一律偏小** ⇒ **这让「跟那个设定」的理由比我原本评估的强。**
（**而这也是今晚那条「原作是多少有两个答案」的延伸**：**连「使用者那台」也有两个答案 —— 他改过的，和 mod 的预设。**）

### 三、所以那条画布规则（脸与身体同一段逻辑）

**`canvas = clamp(max(base, 最大的 overlay), base, base × mult)`**，`mult` ＝ 1／2／∞（照 `Texture size limit`）
⇒ **我们现在是 `canvas = base`** ⇒ **＝ `mult = 1` 的那一支** ⇒ **在设 `Original` 的机器上我们已经对了。**
⇒ **而缺的那一半是「有更大的 overlay 时长到它、并夹在上限」** ⇒ **脸与身体是同一段逻辑的两个呼叫点**（协调者①）
⇒ **所以身体不必引入新画布机制，我原本那句「要先引入一个画布」可以收回：
「输出＝base 自己的尺寸」本来就是这条规则在 `mult=1` 或「没有更大 overlay」时的样子。**

### 四、而我自己一个范围要更正（协调者④）

**我写过「眼 overlay 原生 2048–4096」** —— **那不是从 B 线那 12 张来的，是从我本机这 8 张来的**
（`lan` 的眼 overlay 4096²、`mz` 的 512²）⇒ **而 B 线那 12 张里只有 c12 有眼 overlay，且是 512²（＝眼画布）。**
⇒ **两个人各自都对，而差别在量的是哪几张卡** ⇒ **所以那张三栏表的每一个数都要带卡群**：
**「原作画布」来自 decomp（与卡无关）；「overlay 原生」我这一栏是本机 8 张，B 线那一栏是它的 12 张。**

## 2026-12-12（一百四十五）答两件：**我们不读那个设定**，而「换两个常数」不够 —— 身体那一侧根本没有画布

### 一、①我们读不读 KSOX 的 `Texture size limit`？**不读。**

**我们读的 BepInEx 设定是这四份**：MaterialEditor（`clothes_texture.rs:1226/1270`、`entries.rs:721`）、
Colliders（`dbone.rs:2814`）、Sideloader（`mods.rs:104`、`entries.rs:722`）、
UncensorSelector（`mods.rs:1410` 的 `UNCENSOR_CONFIG`）⇒ **KSOX 的那一份不在其中。**
**而我们读 KSOX 的只有卡内那一段 plugin data**（`breed.rs:455/551` 的 `KSOX`、`clothes_texture.rs` 的
`ksox_overlay_png`）⇒ **那是卡的资料，不是那台机器的设定** ⇒ **`Texture size limit` 在 `.cfg` 里，我们没碰。**
⇒ **要读它，路已经铺好**（照 `UNCENSOR_CONFIG` 那个形状一行就能加）。

**而有一件必须一起做，否则会破掉「OK 卡自带一切」**：
`gamefs.rs:226` 的 **`INSTALLATION_SETTINGS`** 是**会被录进 OK 卡的设定清单**（目前 `system.xml` ＋ uncensor 等）
⇒ **新读的那份 cfg 要加进这张清单** ⇒ **否则在一台 KSOX ×2 的机器上转出的 OK 卡，到别处开会变成另一个解析度**
⇒ **那就不是「卡自带」了。**

### 二、②「把那两个画布常数换成从设定算出来的值」—— 脸是，身体不是

| 部位 | 我们现在怎麼决定画布 | 要跟设定得做什麼 |
|---|---|---|
| **脸** | **`face_create_source.rs:170`：`if character_hi_poly() {1024} else {512}`** | **换成从设定算**（一行） |
| **身体** | **没有画布常数** —— `clothes_texture.rs:1857-1858` 自己写着：合成「走 base 的 texel」，**输出就是 base 自己的尺寸** | **要先引入一个画布**（合成前把 base 缩放到算出来的尺寸）⇒ **比换常数大** |
| 眼 | 另一处（512） | 第三处 |

⇒ **所以②的答案是「脸是、身体不是」** ⇒ **而那也解释了 c12 身体为什麼刚好是 2048**：
**不是因为我们跟了游戏的身体画布，而是因为那张卡的 base 恰好是 2048** ⇒ **一个巧合，不是一个规则。**
（**这正是今晚第三次「数字对、机制不是那个」**。）

### 三、而三条规矩进帐（两条是协调者的）

> **「原作是多少」有两个答案**：**原版的碼是多少**，和**使用者那台机器实际跑出来是多少**。
> 两边都要讲明是哪一个，**否则两个正确的读数会看起来互相矛盾**（1024 对 2048 那一次）。

> **一个「我不猜」比一个「很可能」值钱** —— 後者会被下一个人当成读数引用。

> **而取样那一格不关闭，只降级**：高频对照（眼线 2.04/2.02、唇 1.19/1.02、耳缘 0.58/0.62）**两侧同样平滑**
> ⇒ 但那张 FaceOver **是软边的** ⇒ **它分辨「点取样 对 面积平均」的力道弱**
> ⇒ **所以结论是「已知的结构差，目前量不到後果」，附触发条件：日後遇到硬边或细线的 overlay，这一问重开。**

## 2026-12-12（一百四十四）落刀前的扫描：**sRGB 旗标**在我们这侧是从哪里来的，而哪些该是 RT 的

### 一、我们那个旗标的位置与来源

`ExtractedMesh::runtime_textures` 的五元组是 **`[filter, wrap_u, wrap_v, srgb, mip_policy]`**（`unity.rs` 的注解）
⇒ **第 4 栏就是 sRGB。**
**而绝大多数写入点抄的是「来源 Texture2D 自己的旗标」** —— `texture_sampling_named(name)`，例如
`unity.rs:5777-5785` 的 `_DetailMask`、`:5835` 的 `_ColorMask`、`:5729/5742` 的那一族、`extract.rs:773`、
`okmodel_view.rs:552`、`clothes_texture.rs:1570`、`catalog_textures.rs:1203`。
⇒ **所以我们是「忠於那张资产」，而原作在那个位置是「忠於它自己合成出来的 RT」** ⇒ **两者不是同一件事。**

### 二、而原作哪些位置其实是合成 RT（decomp 数得出来）

| 原作的合成来源 | 出处 | 对应我们哪一类 |
|---|---|---|
| **脸的 detail** | `ChaControl.cs:4224` `ChangeTexture(customTexCtrlFace.matDraw, mt_face_detail, …)` | **脸的 `_DetailMask`（已定案的那一处）** |
| **身体的 detail** | `ChaControl.cs:4893` `ChangeTexture(customTexCtrlBody.matDraw, mt_body_detail, …)` | **身体的 `_DetailMask`** ⇒ **同一类，而还没查** |
| 脸的 main（paint／cheek／lipline／mole 叠上去） | `:3610/3665/3690/3715/3729/3743` ＋ `:3768 SetNewCreateTexture()` | 我们合成的脸 `_MainTex` |
| 眼白与眼睛 | `:3792 ctCreateEyeW`、`:3870` 的 eye 阵列 | 我们烘的眼白／虹膜 |
| 衣服（三个 create） | `:2821 new CustomTextureCreate[3]` | 我们合成的衣服贴图与遮罩 |

**而那些 RT 都是 `CustomTextureCreate` 造的**：`:39 new RenderTexture(baseW,baseH,0,rtFormat)`、`:40 useMipMap=true`、
`:186 Graphics.Blit(texMain, createTex, matCreate, 0)` ⇒ **B 线探到的 `rt_sRGB=True` 就是这一类。**
⇒ **预测（而它是这一刀之外的第二处）**：**身体的 `_DetailMask` 很可能同样少了 sRGB** ⇒ **一个便宜的验法**：
`DETAILMASK role=body …`（我那支仪器对 body 也印得出）＋ B 线在原作侧探一次 `rt_sRGB`。

### 三、而我们硬写旗标的那几处**有理由，不要顺手改掉**

`okchara.rs:969`、`portable_hair.rs:149` 把 `_MainTex` 写成 **srgb=0**，而注解写着：
**「The native Forge pass runs in gamma space: feed the encoded albedo without an sRGB decode.」**
而 `portable_hair.rs:163/205`、`portable_hairdeck.rs:500` 写 **srgb=1**（那是 PBR 那一支）。
⇒ **所以「0」不是漏标，是一个有出处的政策** ⇒ **而这一刀会和那条政策擦边，必须讲清楚**：
> **那条政策讲的是「native pass 里的 albedo」**；**而 B 线量到的两个点（0.107 ＝ srgb→linear(0.361)，两处都吻合到 1 阶）
> 说明原作在 DetailMask 这一张上确实解码** ⇒ **政策是逐张的，不是全域的** ⇒ **不能用那条注解去否定这一刀，
> 也不能用这一刀去否定那条注解。**

### 四、所以这一刀的形状（而我建议的写法）

**把脸的 `_DetailMask` 标成 sRGB（整张，R 与 B 一起解码），与原作那张 RT 一致** ——
**而不是「只解 G」**：原作那张整张是 sRGB，**R 走高光那一项也会跟着变，那是对的，不是副作用**（协调者②）。
**验收用耳朵那一点分辨「改对」与「调过头」**：等价臂证明一个常数（0.2134）会让耳朵过亮（183 对 172）
⇒ **一个常数替代不了一条曲线**，而 sRGB 解码就是那条曲线。

## 交付物（A 线）：~~overlay 的解析度是一个产品决定，不是一个缺陷~~
# **已推翻（2026-12-12）：那是一个会影响多数使用者的保真度缺陷，而推翻它的是一行预设值**

**这一格原本的裁决是「A：维持现状（固定 base）」，理由是「与原作一致」。那个裁决错了，而原因只有一句**：
> **`KSOX.cfg` 的 `Texture size limit` 预设值就是 `OriginalX2`**（`# Default value: OriginalX2`）
> ⇒ **一个装了 KSOX、从来没动过设定的玩家拿到的就是 ×2**
> ⇒ **我们固定 base，在「装了 KSOX 且没特意关掉的所有机器」上一律偏小。**

**而当初那三个选项的叙述把 ×2 说成「那个玩家自己选的」—— 那是错的**：他什麼都没选，**mod 的预设替他选了**。
⇒ **所以「不要把一个 mod 的设定写成产品预设」这条规矩仍然对，而它在这里指向相反的方向**：
**照那个 mod 的规则走（包含它的预设），才是「那台机器实际会画出来的样子」。**
⇒ **新的裁决（协调者 2026-12-12）**：**跟那个设定**，而实作分两层（见下方「两层」一节）。
**以下保留原本的三栏表与三个选项，因为那些数字仍然有效；而「建议 A」那一段已经作废。**

### 两层（协调者的裁决）：**忠实与可跑是两件事，而把「我们夹了」说出来**

1. **游戏的规则照 cfg 走**：`canvas = clamp(max(base, 最大 overlay), base, base × mult)`，`mult` ＝ 1／2／∞
   （`Original`／`OriginalX2`／`Unlimited`）⇒ **这一层忠实，不打折。**
2. **而我们自己的上限另外一条**：`Unlimited` 下 1024 的 base 配 4096 的 overlay ⇒ 画布 4096 ⇒ **单张脸 RGBA 64 MB**，
   而目标机器是 **16 GB RAM／8 GB VRAM、街区同时十个角色** ⇒ **单角色／可凑近的场合（读卡器）放到规则算出来的值；
   多角色场合夹在我们自己的上限（base×2 或绝对 2048，取小）。**
   **⇒ 而那个夹限要看得见**（一行 log 或一个 cvar）—— **不要默默夹。**
   **理由**：**忠实与可跑是两件事，而把「我们夹了」说出来，比假装没夹诚实。**

### 原本的交付物（数字仍有效，裁决已推翻）


**这一节是交付物，不是读数纪录**；它要回答的是「我们要不要为 overlay 加大合成画布」。
（读数的出处：一百二十九 画布常数、一百三十 卡内贴图盘点、一百三十一 KSOX 全实作、一百三十三 合成是走样、
一百三十五 三栏表，以及 B 线给的 12 张卡分布。）

### 一、现状（三栏，都是量过的数）

| 部位 | **原作画布** | **参考机器（KSOX `OriginalX2`）** | **overlay 自己的原生尺寸** | **我们现在** |
|---|---|---|---|---|
| 脸 | **1024**（`hiPoly?1024:512`） | 2048 | **最大 4096** | **1024** |
| 身体 | **2048**（`hiPoly?2048:512`） | 4096 | 4096 | 来源尺寸（c12 为 2048） |
| 眼 | **512** | 1024 | 2048–4096 | **512** |

**出处**：KK `ChaControl.cs:8846/8870`、KKS `ChaControl.cs:10717/10741` ⇒ `CustomTextureCreate.cs:39` 的
`new RenderTexture`。**那是游戏自己的常数，不是 `system.xml` 的画质项，也不是来源贴图的尺寸。**

**而「参考机器」那一栏不是保真度目标** —— **它是一个 mod 设定（KSOX `Texture size limit = OriginalX2`）下的结果。**
**下一个看到 2048 就想追的人，追的是那个玩家的设定，不是原作的行为。**（协调者 2026-12-12 批准 A 时的标题句。）

### 二之二（切出来的一格）**同一个画布、不同的取样** —— 而这一格留在 A 里面

**问题**：在同样 1024 的画布上，**原作是怎麼把一张 4096 的 overlay 降下来的？**
**原作那一侧有出处**：`CustomTextureCreate.cs:39-40` ⇒ `createTex = new RenderTexture(baseW, baseH, 0, rtFormat)`、
**`createTex.useMipMap = true`**；而画的那一刀是 **`:186 Graphics.Blit(texMain, createTex, matCreate, 0)`**
⇒ **GPU 过的一张全屏四边形，硬体过滤，而缩小时会依 UV 导数挑 mip**（**若来源贴图有 mip chain**）。
**我们那一侧**：`composite_overlay_rgba` 是 **CPU 在 base 的 texel 中心做一次双线性取样**
⇒ **没有 mip、没有导数、没有 LOD** ⇒ **4:1 缩小时永远取最高一层。**
⇒ **所以同一个 1024 画布上，两侧的取样可能不同**：**原作若取到 mip 2，那是面积平均（柔）；我们永远是点取样（花）。**
**而那一半没有出处**：**overlay 的 `Texture2D` 有没有 mip，取决於 KSOX 建它的时候怎麼写的**
⇒ **那是 mod 的碼，我们这棵树上没有** ⇒ **明写「没有出处」，不要猜。**

**而验证它有一个陷阱（协调者点的，正是今晚那条）**：
**B 线量到两侧的脸贴图在额头与脸颊只差 ±2** ⇒ **而那两处是平坦场**
> **一个在平坦场上做的对照，无法回答任何关於解析度的问题。**
⇒ **要比的是高频处**：**眼线、唇线、DetailMask G 那些硬边** ⇒ **比边缘的锐利度与有没有锯齿／摩尔纹，不是中位数。**
**我们那张用 `OK_FACE_DUMP` 导得出**（`face_composed.png`、`detailmask_cf_O_face.png`），**原作那张 B 线有。**
⇒ **这一格的结论决定 A 是不是真的「与原作一致」** —— **A 的前提就是那四个字。**

### 二、影响面与机制（两句话）

**影响面**：**B 线量的 12 张里 8 张带脸 overlay，全部被我们缩到 1024**；而我本机 8 张里 7 张带 KSOX
（身体 2048²、脸 1024²、眼最大 4096²）⇒ **这不是个别卡的现象。**
**机制**：`composite_overlay_rgba` **走的是「base 的每个 texel 取样一次 overlay」，没有面积平均**
⇒ **一张 4096 的 overlay 贴到 1024 的画布上，每 16 个 overlay texel 只有 1 个被看到**（一百三十三）
⇒ **所以损失是走样（细线断、硬边锯齿），不是柔和的降采样。**

### 三、而最要紧的一句：**原作也是这样**

**原作的脸画布就是 1024** ⇒ **原作同样把一张 4096 的 overlay 合成到 1024 上** ⇒
> **我们现在的行为与原作一致** ⇒ **这一格不是缺陷，而「参考机器看起来更细」是因为它开了 KSOX 的
> `Texture size limit = OriginalX2`（一个 mod 设定），不是因为原作如此。**
⇒ **所以这是一个产品决定**：要忠於原作，还是要忠於「装了那个 mod 的玩家看到的样子」。

### 四、三个选项（成本与後果）

| 选项 | 行为 | 成本 | 後果 |
|---|---|---|---|
| **A 保持现状（忠於原作）** | 脸 1024／身体来源／眼 512 | **0** | 与原作逐像素可比；带 4096 overlay 的卡细节走样，**而原作也走样** |
| **B 跟上 `OriginalX2`** | 画布 ×2（脸 2048、眼 1024） | **脸贴图 bytes ×4**、合成时间增加；每张卡都受影响 | 与「装了 KSOX ×2 的玩家」一致；**与原作不再逐像素可比**（比较基准要同时改） |
| **C 跟 overlay 的原生尺寸** | 画布取 max(原作, overlay) | 最高 4096² ⇒ **bytes ×16**，开卡变慢、VRAM 压力 | overlay 完整呈现；**而原作从来不长这样** |

**~~我的建议：A（现状），而把这一格从缺陷清单移到「可选的画质设定」。~~**
**（已作废 2026-12-12：见本节开头。下面那三条理由里，第①条「与原作一致」讲的是「原版」，
而使用者那台机器装了 KSOX ⇒ 它实际画出来的是 ×2；第②条「受益只有 8/12」也错了，
因为受影响的不是「开了设定的人」而是「装了 mod 的人」。第③条「它该是一个设定而不是预设」仍然对，
而正确的读法是：那个设定已经存在，它属於 KSOX，我们该读它、而不是替它决定。）**

理由：**①它与原作一致，而这条线的目标是「KK/KKS 卡正确地导入导出」**（使用者的排序 R14）
**②B／C 的成本落在每一张卡上，而受益只有带高解析 overlay 的那 8/12**
**③而若要做，它应该是一个设定（像 KSOX 自己那样），不是一个预设** —— **不要把一个 mod 的设定写成产品预设**
（一百三十一那一条）。
**⇒ 而要改成 B 只需要动一个地方**：那两个画布常数的来源（`face_create_source.rs:170` 的
`if character_hi_poly() {1024} else {512}` 与身体那一侧）**＋ 一个开关** ⇒ **一刀的大小是小的，贵的是比较基准。**

## 2026-12-12（一百四十三）②那个候选在碼上是弱的 —— 而协调者的判读表少了第三支

### 一、为什麼「材质没带 `_notusetexspecular`」是弱候选（两个理由，都在碼上）

**①我们那张 Properties 表的预设就是原作 shader 的 property block。** 证据是同一批表里那些
**只可能来自 Unity property block 的值**：`ForgeAlphaBindings.inl:96-113` 的 `_AlphaMask` 宣告 **white**、
`_Texture2` **black**、`_Texture3` **bump**（一百三十四查过，而它们与原作的行为吻合）
⇒ **那麼 `_notusetexspecular` 的宣告 0（`KKUTSBindings.inl:311`）也是原作的预设**
⇒ **材质没带它的时候，原作那一侧同样得到 0** ⇒ **两侧一样，净效果不会差。**
**②而 Unity 的材质通常把它 shader 的全部属性都序列化进 `m_Floats`** ⇒ **一个真的挂在 KKUTS 上的材质，
几乎一定带着这个属性** ⇒ **「没带」这件事本身不太可能发生。**
**（而交付那一侧没有问题：浮点整包 `std::mem::take` 过去，没有白名单 —— 一百四十一。）**
⇒ **所以它仍然值得量**（一行的成本），**但它不该是唯一的候选。**

### 二、而协调者的判读表少了第三支，而那一支现在是领先的

他写的两支是：**原作有而我们没有 ⇒ 成因定案**；**两侧相同 ⇒ 指向 UE 的图与 program 不一致**。
⇒ **而第三支**：**两侧相同，而两侧的量测条件也不同** —— **我们那张图是平光拍的**（一百四十二：
`M_KKUTS_Flat` ＋ 他们自己量到的 `__OK_ShadowStrength=0`）
⇒ **那麼「输出不同」还没有要求任何碼上的不一致** ⇒ **要先把条件对齐再比。**
⇒ **而三支的分辨成本差很多**：**第三支只要一次重拍**（阴影打开／`default` 预设）；
**第二支要去比对一张 UE 材质图与一支 DXBC 列表** ⇒ **所以顺序应该是 ①、③、②。**

## 2026-12-12（一百四十二）**原作那一支有出处，而它与我们同一条式子** ⇒ 差别在那条式子**之後**，而我们那侧是平光

### 一、②的答案：有出处，而且就是我一直在读的那一支

`KKUTSProgram.inl` 的档头：**`// Exact installed pixel DXBC SHA256 a22134dd80658a6037dfff5e90480001c7097ed70d49aa0dbe0eea3b23a4a53e`**
⇒ **那是原作「已安装的那支 pixel shader」的反编译列表，连 SHA 都在** ⇒ **不是我们的重写，而是出处本身**
（`ForgeSkinProgram.inl` 是同一种档，协调者也是这样看它的）。
⇒ **所以原作那一支的 G 项就是 `:322-323`**：
`r0.w = _notusetexspecular·R − G` ⇒ `albedo = saturate(albedo + r0.w × _DetailMaskScale)`
⇒ **两侧同一条式子**（我们跑的就是这份列表）⇒ **而 G、`_DetailMaskScale` 两侧也相同（92、0.72）**
⇒ **所以 3.7 倍不可能出自这一行，它出自这一行之後的事。**

### 二、而这一行之後的事是「亮／暗混合」—— 而我们那一侧是**平光**

**`M_KKUTS_Flat`**：`_Flat` 是我们的**無陰影（平光）变体**，有三处可查 ——
`OKLitSwap.cpp:57` 把 `_Flat` 去掉去找非平光的那个父材质；`OKCrowdRuntimeScene.cpp:450` 的
`ok.FaceFlatten`／`OKRuntimeFlatFaceParent`；`OKGalleryLightingControls.cpp:48` 的灯光预设
`flat`＝「無陰影（平光）」（而 `:43` 另有 `default`＝「原作預設」）。
**而 B 线自己量到的 `__OK_ShadowStrength = 0`（c03 与 c12 都是）** ⇒ **读卡器那一侧的角色阴影是关的**
（帳上 12-04 那一笔：`EffectiveStrength = bCharacterDisplayShadows ? ToonShadowStrength : 0`）。
⇒ **所以我们的那张图是在「没有阴影项」的状态下拍的** ⇒
> **任何依赖明暗的量，两侧都不是同一个条件在比** —— **而他们那条「k 随阴影程度变化」的曲线正是这种量。**

### 三、而它同时解释了今晚那个没解释的臂

**`_1st_ShadeColor` 设成红色、两只耳朵一点都没变红** ⇒ **当时读成「我们的耳朵不吃 1st shade」**
⇒ **而平光变体里本来就没有 shade 项** ⇒ **那个臂没有活性不是因为耳朵特别，是因为整张脸都没有那一项。**
⇒ **一个臂在一个「把被测机制关掉了」的状态下跑，它的无反应不是证据。**

### 四、所以下一步是一次重拍，而不是改碼

**要 B 线在「角色阴影打开／`default` 预设」下，对同一张 c12、同一取景再量一次**：
- **额头回到 241 那一带、耳朵回到 0.698／0.644 ⇒ 我们这一支没有缺陷，整件事是量测条件不同**（而那也要写进帳）；
- **仍然 217 ⇒ 缺陷在亮／暗混合那一段，而那时才需要改碼**，目标曲线用他们量的那条。

**而帳上这一条要分开写**（照协调者今晚那条）：**本节是「照原作的碼读的」**（DXBC ＋ SHA）；
**而若最後落到调曲线，那是「对着读数调的」** —— 两者可信度不同。

## 2026-12-12（一百四十一）我本机八张卡的脸**全部**在 ForgeSkin ⇒ KKUTS 那三个数我量不到；而 DM.B 两支都不读

### 一、八张全扫过了（`SKINSHADE` 那一行）

| 卡 | `cf_O_face` 的 shader |
|---|---|
| klara／lan／luo_tianyi_2024／ai／gsf／mz／sg／qiu_wuji | **全部 `Shader Forge/main_skin`** |

⇒ **本机没有一张卡的脸走 KKUTS** ⇒ **`_notusetexspecular` 与 DM 的 R 在 c12 上是多少，我在这棵树上量不出来**
⇒ **那三个数只能从 B 线那侧出**（它有 c12），**而我那支仪器一行就给齐**：
`OK_CARD_TEX_SIZES=1`（可加 `OK_FACE_DUMP=<dir>`）⇒
`DETAILMASK role=head part=cf_O_face slot= size= rect_mean=(R,G,B) whole_mean=(R,G,B) _DetailMaskScale= _notusetexspecular=`
**而换 `OK_FACE_UV_RECT=u0,v0,u1,v1` 就能把额头／脸颊／耳朵各量一次。**

### 二、而「到不到得了 UE」这一问答掉了：浮点没有白名单

`session.rs:3999-4000`、`:4125` 是 `std::mem::take(&mut mat.floats)` ⇒ **整包过去，没有筛**
⇒ **材质带了 `_notusetexspecular`，它就到得了**；**而 KKUTS 那一族也确实把它布线**（偏移 1316）
⇒ **所以剩下的候选只有一个形状**：**c12 的脸材质根本没带这个属性 ⇒ 我们补宣告预设 0 ⇒ R 那一项整个消失。**
**（而本机卡读到的 `_notusetexspecular=0` 是 main_skin 材质带来的 0，不能当 KKUTS 那一族的证据。）**

### 三、一个新的判别点：**DM 的 B 两支都不读**

本机的 DM（`cf_face_00_md`）**R＝0、G＝0、B＝102（额头）／78（整张）** ⇒ **它是一张只有 B 的图。**
**而 KKUTS 的链只用 R 与 G**（`:322`）；**ForgeSkin 的链用 G（经 `min`）与 R（高光）** ⇒ **两支都不读 DM.B。**
⇒ **所以 B 线那个「三通道各比一次」的臂有一个很强的判读**：
**比中 B ⇒ 我们读了碼上没有的通道** ⇒ **那表示 UE 那张 `M_KKUTS_Flat` 的图与这支 program 不一致**
（而那是另一个成因，比「数值不同」严重）；**比中 G ⇒ 通道对，差在那两个数；比中 R ⇒ 我们把高光那一项当压暗用了。**
**而 ForgeSkin 那一支里那个「与 DM 无关的压暗」是 `_LineMask.B`，不是 DM.B** —— 两者都是 B 通道，**但来自不同的图** ⇒
**那个区别要留着，否则「比中 B」会被读成两件不同的事。**

### 四、而我那两次读不到，真正的原因找到了（不是窗口太短）

**log 档里长行会被折行，而折点落在 token 中间** ⇒ 档里实际是 `_notusetexspecula r=0`、`rect_mea n=(…`
⇒ **`_notusetexspecular=` 这个字串在档里根本不存在** ⇒ 我两次 regex 都没命中。
⇒ **而我第一次的解释（「窗口 230 字太短」）是错的** —— 加大窗口後第三次仍然没命中，才看出是折行。
> **一个失败的读取有两种原因：范围不够，与资料被改写过**；而我先猜了前者，**因为它比较容易修**。
> **判别**：**先数一次它出现几次**（次数不受折行影响）⇒ **有次数而读不到内容 ⇒ 是改写，不是范围。**

## 2026-12-12（一百四十）**脸有两支 shader，而我上一封读的是另一支** —— 而这件事本身答掉了那两个候选

### 零、自报：族读错了

**我们这边 `cf_O_face` 的 shader 是 `Shader Forge/main_skin`**（我自己的 `SKINSHADE` 一直印着它）
⇒ **它走 ForgeSkin 那一族，不是 KKUTS** ⇒ **而我上一封（一百三十九）读的 `KKUTSProgram.inl:321-323` 是 KKUTS 的链。**
**那条读数本身没错，但它适用的是「脸在 KKUTS 上」的卡** ⇒ **而「哪一支」现在是这一格的第一问。**

### 一、ForgeSkin 的 `_DetailMask` 链（它取样两次，而两次用不同通道）

`ForgeSkinBindings.inl`：`_DetailMask` 是 **reg 10**（宣告预设 **black**）、`_LineMask` 是 **reg 13**。
**取样点 A（`ForgeSkinProgram.inl:200-205`）** ——
```
r8    = DM.sample(uv_A);   r8.xyz = 1 - r8.ywz        // r8.x = 1 − DM.G
r4.w  = min(r6.x, r8.x)                               // r6.x = 1 − LineMask.B × _DetailNormalMapScale
r2.w += r4.w × r3.w ;  r1.w = r1.w × r2.w             // 进「亮／暗混合」那条纯量
```
**而那条纯量的落点（`:229-232`）**：`r3.w = min(r1.w, r3.w)` ⇒ `r1.xyz = 1 + r3.w×r1.xyz`
⇒ **`r1.xyz = albedo × (1 + s·X) + R³ × _SpecularColor`**
**取样点 B（`:216-221`）** ——
```
r9 = DM.sample(uv_B);  t = saturate(DM.R × 1.6667);  r6.xzw = t³ × cb0[14].xyz   // cb0[14] = _SpecularColor
```
⇒ **①G 走 `1 − G`，而且是经 `min()` 与 `_LineMask` 合并（不是相乘 ⇒ 两个遮罩不会复利）**
**②R 走 `R³ × 镜面色`** ⇒ **那是高光，不是压暗**
**③而 ForgeSkin 根本没有 `_DetailMaskScale` 这个 uniform**（`ForgeSkinBindings.inl` 里只有 `_DetailMask_ST`／贴图／预设）
⇒ **它在这一族是「宣告了也没布线」那一类**（和 `_ShadowColor` 在 skin 族同一个状况，见一百二十八）。

### 二、所以协调者剩下的那两个候选，碼这样判

| 候选 | 判 |
|---|---|
| **`_2nd_ShadeColor` 那一条** | **两支的 DM 链里都没有它**；1st／2nd shade 是 KKUTS 族的概念，ForgeSkin 的 DM 根本不碰 ⇒ **死** |
| **「另一个通道」** | **成立，而且有两个**：**R（经 R³ 乘镜面色）**；而更重要的是 **`min()` 的另一半是 `_LineMask.B × _DetailNormalMapScale`** ⇒ **一个与 DM 无关的遮罩在同一条纯量上压暗** ⇒ **这正好解释「原作 G=0 而我们仍降 5」**（若那里 LineMask 不是 0）——**而前提是 c12 的脸在 ForgeSkin 上** |

### 三、而一个推论，它比上面两条都重要

**B 线的臂「`ok.Mat set cf_O_face _DetailMaskScale 0` ⇒ 250」有效** ⇒ **而 `_DetailMaskScale` 只在 KKUTS 族布线**
⇒ **c12 的脸很可能在 KKUTS 上，不是 ForgeSkin** ⇒ **那麼一百三十九那条公式（加在 albedo 上、`k_spec·R − G`）才是 c12 的那一支**，
**而这一节的 ForgeSkin 链是我本机卡的那一支。**
⇒ **要 B 线给一行就能定案**：**c12 开卡时 `SKINSHADE role=head part=cf_O_face … shader=` 印的是哪一个。**
⇒ **而两条路各自的下一步不同**：
**KKUTS ⇒ 去读 `_notusetexspecular` 与 DM 的 R**（一百三十九那三个数，而那一族只有一个 G 项）；
**ForgeSkin ⇒ 去读 `_LineMask` 与 `_DetailNormalMapScale`**（那里的第二个压暗来源不是 DM）。

### 四、两条规矩（一条是协调者自报的，一条是我的）

> **一个吻合的数值模型不是一个机制** —— 协调者两次给出误差 3% 以内的模型，两次机制都错（`t`、`t²`）。
> **而用一个点定公式，吻合也不算证据**：要两个条件不同的点；今晚救回来的是阴影侧那只耳朵。

> **而我这一条**：**读一支 shader 的公式之前，先确认那个部件真的走那一支** —— 我有一支一直在印 shader 名的仪器
> （`SKINSHADE`），而我仍然照着族名去读了另一支的链。**「同一个属性名在不同族里的布线完全不同」这件事我自己在
> 一百二十八写过**（`_ShadowColor` 在 `KKUTSHair` 布线、在 skin 族没有）⇒ **写过而没用上，等於没有。**

## 2026-12-12（一百三十九）那条公式读出来了 —— **它是加在 albedo 上的，不是调制阴影**；而要对的是三个数

### 一、公式（`KKUTSProgram.inl:321-323`，而这支是原作 DXBC 的移植）

```
r3     = Texture19.Sample(...)                       // _DetailMask，reg 19
r0.w   = _notusetexspecular * r3.x - r3.y            // = k_spec·R − G
r0.xyz = saturate(r0.xyz + r0.w * _DetailMaskScale)  // 直接加在 albedo 上
```
**而那两个 uniform 的身分查到了**：`cb0[82].x = _DetailMaskScale`（偏移 1312）、
**`cb0[82].y = _notusetexspecular`**（1316），`KKUTSBindings.inl:124-125`。
⇒ **三件事定下来**：
**①G 压暗、R 加回来**，而 **R 的开关是一个 specular 旗标**（这个耦合很怪，但它就在原作的 DXBC 里）；
**②两者都乘 `_DetailMaskScale`**；
**③而它是 saturate 後直接进 albedo** ⇒ **协调者的假设③（「原作只调制阴影项、而额头是受光侧所以只贡献一点」）
被碼推翻**：在原作自己的程式里这一项与 N·L 无关，它在光照之前就改掉了底色。
⇒ **而我们这支是那支的移植，所以公式不可能两侧不同** ⇒ **差别只能在它读的那三个数。**

### 二、而我们读到的那三个数（新仪器 `DETAILMASK`，一行就有）

`luo_tianyi_sg`：
```
DETAILMASK role=head part=cf_O_face slot=cf_face_00_md size=1024x1024
rect_mean=(R0,G0,B102,a255)  whole_mean=(R0,G16,B78,a255)
_DetailMaskScale=declared-default(0.5)  _notusetexspecular=0
```
⇒ **①额头 G=0**（和「只有 c12 有」一致）**②R 整张都是 0** ⇒ **R 那一项在这张卡上本来就不作用**
**③`_notusetexspecular=0`**（材质带着 0，不是我们补的）
**④而 `_DetailMaskScale` 这张卡的材质根本没带** ⇒ **我们补上宣告预设 `0.5`**（`KKUTSBindings.inl:328`）。

### 三、所以要 B 线在原作侧读的是这三个（而 G=92 已经有了）

| 要读的 | 为什麼它能解释 −13 对 −37 |
|---|---|
| **`_notusetexspecular`（c12 的脸）** | **若原作是 1 而 R≈0.29** ⇒ `r0.w = 0.29 − 0.361 = −0.071` ⇒ **×0.72 ≈ −0.05** ⇒ 线性下 254→≈247；**而我们 0** ⇒ `r0.w = −0.361` ⇒ ×0.72 = −0.26 ⇒ 线性下 254→≈224 ⇒ **这正是 241 对 217 那个量级** |
| **`_DetailMask` 的 R（额头）** | 他们给了 G=92 但没给 R；**R 是那个补偿项，没有它这题算不完** |
| **`_DetailMaskScale` 的原作宣告预设** | **我们的是 0.5**；卡没带值时两侧就从不同的地方起算（c12 两侧都是 0.72 ⇒ 这一项在 c12 上可能无关，但在别的卡上会） |

**判读**：**R≈0.29 且 `_notusetexspecular`＝1 ⇒ 成因定案，修法是把那个旗标接上去**（而不是去改阴影项）；
**R＝0 而旗标两侧都是 0 ⇒ 公式与输入都相同，那麼差别在那张 mask 本身**（我们合成或采样它的方式）。

### 四、而我自己又犯了一次「读法把证据切掉」

这一行印出来了，**而我第一次读它的 regex 只开了 230 字的窗口** ⇒ **行比窗口长，`_notusetexspecular=` 落在窗外**
⇒ **我的脚本印出「没有 DETAILMASK 那一行」** ⇒ **而那是「有话、我没听完」，不是「没有话」。**
⇒ **这是「没有」那一族的第八面**：**讯号发了、也到了，而读它的那支工具把它截断** ⇒
**而判别一样便宜**：**先数一次它出现了几次（`Matches('DETAILMASK').Count`），再去读内容** —— 次数与内容分开问。

## 2026-12-12（一百三十八）脸那一支在 albedo 之後乘的东西：**26 张贴图的穷举**，而嫌疑落在 `_overtex`

### 一、我们那支 KKUTS 脸程式实际取样的全部贴图（寄存器 ＝ `GKKUTSTextures` 的第一栏）

| reg | 槽名 | 来源 | 取样次数 |
|---:|---|---|---:|
| 0／2 | `_1st_ShadeMap`／`_2nd_ShadeMap` | 原作材质（宣告 white） | 1／1 |
| 1 | `_ShadingGradeMap` | 原作材质 | 1 |
| 3／4 | `_Set_HighColorMask`／`_HighColor_Tex` | 原作材质 | 1／1 |
| 5 | `_Set_RimLightMask` | 原作材质 | 1 |
| 6／7／8 | `_NormalMapForMatCap`／`_MatCap_Sampler`／`_Set_MatcapMask` | 原作材质 | 1 each |
| 9 | `_Emissive_Tex` | 原作材质 | 1 |
| 10 | `unity_ProbeVolumeSH` | 引擎 | 1 |
| **11／12／13** | **`_overtex1`／`_overtex2`／`_overtex3`** | **卡的 ME（`property=overtex1..3`）** | 1 each |
| 14／15 | `_Texture2`／`_Texture3` | 原作材质（液体） | 1／1 |
| **16** | **`_MainTex`** | 我们合成的脸贴图 | 1 |
| 17 | `_NormalMap` | 原作材质／ME | 1 |
| 18 | `_AlphaMask` | 原作材质 | 1 |
| **19** | **`_DetailMask`** | 原作材质／**ME（`property=detailmask`）** | **3（唯一多於一次的）** |
| 20 | `_NormalMapDetail` | 原作材质／ME | 1 |
| 21 | `_ColorMask` | 原作材质／**ME（`property=colormask`）** | 1 |
| 22／23 | `_liquidmask`／`_LineMask` | 原作材质 | 1／1 |
| 24 | `_RampGx` | **宣告 white、两侧都不绑** | 1 |
| 25 | `_NormalMask` | 原作材质 | 1 |

⇒ **「albedo 之後乘上去的东西」是这张表减掉 `_MainTex`** ⇒ **而其中卡能改的只有四族**：
**`_overtex1/2/3`、`_DetailMask`、`_ColorMask`、`_NormalMap(Detail)`**（其余跟着原作材质走，两侧同一个 bundle）。

### 二、而嫌疑落在 `_overtex`，理由有三

**①它是卡绑的**：本机 8 张里 **klara／lan／luo_tianyi_sg 都在脸材质上绑了 `overtex2`（`cf_m_face_脸`，1024²）与 `overtex3`
（`cf_m_face_00_lian`，1024²）**，而 **luo_tianyi_2024／ai／mz／qiu_wuji 一张都没有** ⇒ **「只有某些卡有」这个性质天然成立。**
**②它不在 `_MainTex` 里** ⇒ **正好解释 B 线那个矛盾**（两侧合成 albedo 只差 ±2，而画面差 24 阶）。
**③一张手绘的 overlay 正是「跟着发际线、下缘一条硬线」的形状** —— 那是人画的边界，不是光照算出来的。

### 三、给 B 线的清单（照协调者的判读②）

**在原作侧量这四族在额头区域的值，并与我们的并排**：
**`_overtex1`／`_overtex2`／`_overtex3`（先量这三个）、`_DetailMask`（它被取样三次）、`_ColorMask`、`_NormalMapDetail`**。
**而我们这一侧的读数已经可以直接拿**：`OK_CARD_TEX_SIZES=1` 的 `CARDTEX me_tex ot=4 material=cf_m_face_* property=…`
⇒ **c12 绑了哪几个、多大，一行就有**；**而 c03（没有洞的那张）同样跑一次，差集就是嫌疑。**
**判读**：**c12 有而 c03 没有的那一项 ⇒ 成因**；**两张都有而内容不同 ⇒ 比那张图的额头区域**；
**两张都没有 ⇒ 这四族清空，回到原作材质那一侧（那时两侧是同一个 bundle，差别只能在我们读错槽或读错方向）。**

## 2026-12-12（一百三十七）我那道门也是「断言了上游那张已经对的表」—— 而现在补上了钉呼叫点的那一道

### 一、自核的结论：是，那个形状在我这里也成立

协调者那条：**「一道门要断言的是被改的那条规则，不是它上游那张已经对了的表」。**
**我那一刀改的规则是**：**角色自己的四个 emit（身体／脸／头部细节／kage）要去问卡的 ME `shadowcolor`。**
**而我两道门断言的是**：`a_head_materials_me_shadow_colour_resolves` ⇒ **查找的键形**；
`the_override_lands_on_the_part_that_was_just_emitted` ⇒ **helper 的行为**
⇒ **两者在这一刀之前就已经是对的**（查找早就存在，而 `push.rs:659` 一直在用它）
⇒ **把那四个呼叫点全删掉，这两道门照样绿。**
**（而这一点我当时在测试注解与提交讯息里写明过「呼叫点由真卡的 `ME-SHADOW` 读数见证」** ⇒
**而那只是把限界写下来，不等於把它守住** —— **一个写在注解里的限界不会在别人删掉呼叫点时变红。）**

### 二、补上的那一道（结构门，而它有反面臂）

`every_character_emit_asks_for_the_cards_shade_colour`：
`include_str!("extract.rs")` 里 `apply_me_shadow_color(` 至少四处，且 `push.rs` 仍然问 `me_shadow_color(`。
**行为门需要一棵游戏树，所以这一道是结构的** —— **而那正是它的用处：有人删掉一个呼叫点时它当场红。**
**反面臂**：拿掉身体那个呼叫点 ⇒ **`FAILED … found 3 call(s) in extract.rs`** ⇒ **红在数量上**；还原 ⇒ 绿。
**而讯息里写明了「若真要移除一个 emit，改那个数字并说出是哪一个，不要删掉这道门」** ——
因为它守的那个缺陷（卡的覆写被静静丢掉）**不留下任何错误**。

### 三、而这个形状今晚的计数（协调者数的，加上我这一笔）

①`769 passed` 不含那道门（它没被收集）②它嵌在另一个 fn 里，名字从未出现
③它断言的对象不是被改的那条规则（痛点线）④那个 base 答的不是「含不含这张地图」（协调者）
⑤**而我这道门属於③**（断言上游那张已经对的表）。
⇒ **五次的共同形状是同一个**：**证据是真的、检查也真的跑了，而它答的不是那个问题。**
⇒ **而便宜的判别也是同一个**：**把被改的那条规则翻回去，看那道门会不会红** —— 不红，它就不在守它。

## 2026-12-12（一百三十六）整合後的生命线核过了，而那个别名**没有**变成死分支

### 一、我那一刀在整合後还活着（协调者要的两样，都指名跑过）

**①指名测试**：`cargo test --release -j 8 --lib a_head_materials_me_shadow_colour_resolves`
⇒ `running 1 test … ok`、`1 passed; 0 failed; 1372 filtered out` ⇒ **它确实在跑，不是被过滤掉的那种绿。**
**②真卡那一行**：`luo_tianyi_sg` ⇒
`ME-SHADOW role=head part=cf_O_mayuge was=[0.6298,0.6403,0.747] me=[1,1,1] now=[1,1,1]`（`cf_O_eyeline` 同）
⇒ **`was ≠ now` ⇒ 机制活着。**
**而限界**：协调者要的「linear 0.84 那一带」是 **c06／c08** 的值，**我手上没有那套编号** ⇒ **那一半仍由 B 线核**；
我能核的是「这一行还在、而且确实改写了交付值」。
（F 线碰 `card.rs` 只加了一支诊断 `diag_me_eyeline_entries`，键形没动 —— 而这两样把「低风险」变成「确认过」。）

### 二、而 `cm_m_body → cf_m_body` 那个别名**不是**死分支（协调者②的答案）

`card.rs:275`（`me_mat_key` 里）：`if key == "cm_m_body" { return "cf_m_body".to_string(); }`
**上游那一刀（`e6f1899d6`）改的是「交付哪一个材质」**（男娘卡的身体来源是女体 ⇒ 交付 `cf_m_body`）；
**而这个别名改的是「查找用的键」** ——
**`o_body_a` 这个 renderer 在两种性别上都叫 `cf_m_body`，而 *draw* 材质才分性别**（`ChaControl.cs:8837`）
⇒ **一张真男体的卡（卡 sex=0、身体来源也是男）仍然会交付 `cm_m_body`** ⇒ **它的 ME 条目写的是 renderer 的名字**
⇒ **那时这个别名仍然是唯一让它们对上的东西** ⇒ **分支仍然会触发，只是覆盖的那一例变小了。**
**而「叠两次」按构造不可能**：别名只改键、不改交付的材质名；而若交付的已经是 `cf_m_body`，这个别名就是 no-op
⇒ **两者相合是幂等的。**

**而协调者要的那一句规矩照记，但要连同这次的更正**：
> **一个缺陷在下游被绕过之後，上游的修法会让那个绕路变成一个永远不触发的分支 —— 它无害，但要明写，否则下一个人会把它当成遗漏，或者更糟，再绕一次。**
> **而这一次的答案是「它没有变成那种分支」** ⇒ **所以第二句同样要写**：**判它死不死，要问「还有没有任何一种输入会走到它」，
> 而不是问「刚才那个症状还会不会发生」** —— 前者是构造，後者只是一个样本。

## 2026-12-12（一百三十五）那块不透明矩形**不在**我们合成完的脸上，而那个 UV 矩形确实落在额头那一带

### 一、三栏尺寸表（那个产品决定要看的东西）
**（2026-12-12 补，B 线的分布）**：**12 张里 8 张带脸 overlay，而我们把它们全部缩到 1024**
⇒ **这一格不是「一张卡的现象」，是八张卡都中** ⇒ 而那把它从「值得记」推到「值得排进产品决定」。


| 部位 | 原版（游戏常数） | 那台参考机器（常数 × KSOX `OriginalX2`） | overlay 原生 | 我们现在 |
|---|---|---|---|---|
| 脸 | **1024** | 2048（c12 实测 4096 的 overlay 进 1024 画布） | **4096** | **1024** |
| 身体 | **2048** | 4096 | 4096 | **来源尺寸**（c12 的 2048、klara ≥2048、B 线量到别张 1024） |
| 眼（klara） | **512** | 1024 | 2048 | **512** |

**而 B 线 c12 的两行就是这张表的证据**：`OVERLAY-RATE base=1024 overlay=4096 out=1024`（脸，每边 4×）、
`base=2048 overlay=4096 out=2048`（身体，每边 2×）；**而 c08 `overlays=0`** ⇒ 它不在这一格里。
⇒ **忠於原版 ⇒ 脸不动、身体要画布**；**忠於那台机器 ⇒ 再 ×2**；**追 overlay 原生 ⇒ 比那台机器还细。**

### 二、而那块不透明矩形**不在我们的合成结果里**（答协调者的那一问）

新仪器 `FACECOMPOSITE`（`OK_FACE_DUMP=<dir>` 另外把合成结果写成 `face_composed.png`）：
**`luo_tianyi_2024`（`FaceOver 1024²`）⇒ `rect_mean=(248,234,227) rect_px=69736 whole_mean=(241,221,214)`**
⇒ **那块区域比整张还亮，而且与 overlay 那块的 (180–198,149–165,144–160) 差得远**
⇒ **我们没有把那块不透明矩形以那个强度画上去。**
**而限界写明**：这张不是 c12（我手上没有那套编号）⇒ **c12 要由 B 线跑同两行**
（`OK_CARD_TEX_SIZES=1` 出 `FACECOMPOSITE`，`OK_FACE_DUMP` 出档）⇒ **而判准就是那两个平均值：
rect 比 whole 暗、且接近 (180–198,…) ⇒ 画上去了；像这张一样更亮 ⇒ 没画上去。**

### 三之二（2026-12-12 更正）那块矩形**落在下巴，不是额头** —— 而那是上一节那个轴错的第二个受害者

**三轴那一版跑出来**：
`sel x[-0.028,0.030] y[1.284,1.310] z[0.004,0.050]` / `mesh x[-0.085,0.085] y[1.284,1.476] z[-0.063,0.079]`
⇒ **`frac x 0.33..0.67  y 0.00..0.14  z 0.48..0.80`**
⇒ **y 才是高度**（mesh 的 y 跨 19 cm，那是头的上下）⇒ **选中的那 176 个顶点在 y 的最下 14%**
⇒ **那是下巴／颚下那一带，不是额头。**

**而我上一节写「确实落在额头那一带」是错的** —— 那个结论继承了第一版仪器「用 z 当高度」的轴错：
**z 的 0.48..0.80 看起来像「上半」，但 z 是深度** ⇒ **一个名字对、轴错的数字，会把结论也带错。**
⇒ **规矩补一句**：**一个轴标错的仪器不只给错数字，它给出的是一个读起来合理的错结论** —— 而它正好与
「形状吻合」的期待一致，所以特别难察觉；**察觉它的是那个三轴版，而不是再看一次同一个数。**

**⇒ 而这让 overlay 这条双重地死掉**：**①我们没有把那块矩形以那个强度画上去**（第二节的两个平均值）
**②它根本不在额头上** ⇒ **额头那块斑与这张 `FaceOver` 无关。**

### 三、~~而那个 UV 矩形确实落在额头那一带~~（**已被三之二更正：那是下巴**；以下为当时的原文与数字）

新仪器 `FACEUV`（`OK_FACE_UV_RECT=u0,v0,u1,v1`，预设就是 B 线读到的 u 0.31–0.68、v 0–0.18）：
`part=cf_O_face verts=176 sel x[-0.028,0.030] y[1.284,1.310] z[0.004,0.050]`
⇒ **x 几乎对称於中线（±3 cm）、y 只有 2.6 cm 的一条窄带、z 在前侧** ⇒ **那是额头正中那一带，不是别处。**
⇒ **所以「形状吻合」不是巧合**；**而第二节说我们没画它** ⇒ **两件事放一起 ⇒ 额头那块斑不是这张 overlay 画的**
⇒ **overlay 这条可以划掉，回到脸的合成链**（照协调者给的那两支判准）。

### 四、而我这支仪器自己踩了一次「名错轴」

第一版印「fraction of the head's height」却用 z 算 —— **而真实的头上 y 才是高度**（1.284–1.310 m），
z 是 14 cm 的深度 ⇒ **那个数字名字对、轴错**。改成**三轴各印一次比例**，让读的人从资料里挑哪一轴是上，
**而不是继承我的猜测**。

## 2026-12-12（一百三十四）肚子那个洞：Forge 衣服的 clip 链读全了 —— **而剩下的唯一出口是「那些三角面是背面」**

### 一、那条 clip 的三个项（答协调者的「alpha 从哪一个槽来」）

`ForgeAlphaProgram.inl:14-31`（`ForgeOpaqueProgram.inl:16-26` 同形）：
```
r0.x = (v6.x != 0) ? 1 : 1 - _outline
keep = min( max(1-_alpha_a, _AlphaMask.x), max(1-_alpha_b, _AlphaMask.y) ) * _MainTex.w
clip when min(r0.x, 10*keep) < 0.5
```
**寄存器由结构定案**：`struct FOKForgeTexture { Name; Index, Sampler, Dim; }`（`KKRuntimeSharedMaterial.cpp:48`）
⇒ **第一个数字才是寄存器** ⇒ **Texture4 ＝ `_MainTex`、Texture5 ＝ `_AlphaMask`**（两族相同）。
**而我先把第二栏读成寄存器、因此说过「clip 跑在 `_Texture2`／`_Texture3` 上」—— 那是错的，更正在此。**
`_Texture2`／`_Texture3` 是液体图样与它的法线（实测绑的是 `liquid01_t`／`liquid01_n`），**clip 根本不读它们。**

### 二、而三个项逐一对照 B 线的读数

| 项 | 宣告预设／我们交付的 | B 线量到的 | 结论 |
|---|---|---|---|
| `_AlphaMask`.xy（被 `_alpha_a/_alpha_b` 启用） | **未绑 ⇒ 宣告 white ⇒ 过**（`ForgeAlphaBindings.inl:100`） | 那两件**没有 `_AlphaMask` 槽** | **不是它**（也解释了「没有那个槽为何仍会消失」的疑问：消失的路不在这一项） |
| `_MainTex`.w | 合成出来的 MainTex | **0.00% 透明** | **不是它** |
| `(v6.x != 0) ? 1 : 1 - _outline` | **我们每件衣服都交付 `_outline=1.0`**（实测 klara 八件全是 `Some(1.0)`） | — | **只剩它** |

**而 `v6` 在 forward 那一支是正面旗标**：`KKForgeOpaque.cpp:142`／`KKForgeAlpha.cpp:165`
`v6 = float4(asfloat(FaceSign>0 ? 0xffffffff : 0), 0, 0, 0)` ⇒ **正面 `v6.x≠0` ⇒ `r0.x=1` ⇒ 不剪**；
**背面 `v6.x=0` ⇒ `r0.x = 1-_outline = 0` ⇒ 整片剪掉** —— **而那是对的行为**（原作用它在描边开启时藏背面）。

### 三、所以剩下的唯一出口：**那块区域被当成背面在光栅化**

⇒ **假设**：肚子那块的三角面在我们这边是**背面朝向摄影机**（绕序／法线翻转，或该区是内衬的内面）
⇒ **而 `_outline=1` 时背面按设计被剪掉** ⇒ **布不见、皮肤透出来**
⇒ **而「两层同一块」正好解释得通**：内衬与外套在肚子那一带都有朝内的面（塞进去的那一段）。
**而乾净对照也对得上**：c07／c08 同一件 jacket 没有洞 ⇒ **它们那一带的朝向是对的** ⇒ **差别在 c12 的几何／形变**
（极端体型或 ABMX 把那一带翻过去，或法线反了）。

**判别很窄（给 B 线，一臂）**：**把那两个材质的 `_outline` 设成 0（或强制 `v6.x≠0`）再拍一次**
⇒ **洞补起来 ⇒ 成因是朝向／绕序，不是 alpha**（那时该查的是那一带的三角面绕序与法线）；
**洞还在 ⇒ 这条链也排除，回到更上游。**
**而这一臂天然有反面**：c08 不该有任何变化（它本来就没有洞）。

### 四、新仪器 `CLOTHESCLIP`（常开，每个部件一行）

`part= role= shader= gate= _alpha_a= _alpha_b= _outline= _AlphaMask_slot= alphamask_tex= maintex= liquid=[…]`
⇒ **三个 clip 项与那个交付闸门在同一行** ⇒ 两张卡的差别是一个 diff，不必再开一次卡。
**而 `gate=` 是故意印在外面的**：那些槽只在 `source_program || is_kkuts || is_kkuss` 时交付，
而 `source_program`（`push.rs:752`）是一张 shader 名字白名单 ⇒ **印在分支里面，就会让唯一值得量的那一支沉默。**

## 2026-12-12（一百三十三）一格：**我们不尊重 overlay 的解析度**（眼睛 ＋ 身体画布合并）

### 一、三个参考值并排（而「丢几倍」取决於忠於哪一个）

| 比较对象 | 眼睛（我们 base 512、overlay 2048） |
|---|---|
| **相对 overlay 自己** | **丢 16×（面积）** |
| **相对那台参考机器**（KSOX `Texture size limit = OriginalX2` ⇒ 512×2 ＝ **1024**） | **丢 4×（面积）** |
| **相对原版 KK（没有 KSOX）** | **无损失** —— 原作基底就是 512 |

⇒ **所以「修到哪」不是技术问题，是产品决定**：**忠於原版 ⇒ 不动**；**忠於那台装了 KSOX 的机器 ⇒ 目标 1024**；
**追 overlay 自己 ⇒ 2048，而那比参考机器还细** ⇒ **照「别把一个 mod 的设定写成产品预设」，预设应该是原版那一栏。**

### 二、而它与「身体没有画布」是同一格

两者都是**「我们不照 overlay／基底该有的解析度去配画布」**：
**眼睛** 512 的基底吃 2048 的 overlay；**身体** 没有画布、在来源贴图（常是 1024）上就地合成，而游戏的身体画布是 2048。
⇒ **合并成一格，产品决定同一个，代价一起算**：
**眼睛 512→1024 ＝ +3 MB／角色**（0.75→3 MB RGBA，两眼共一张罩时更少）；
**身体 1024→2048 ＝ +12 MB／角色**，→4096 ＝ +60 MB；**百人房间 ×100 是上限。**

### 三、而读碼读出一件比「降解析度」更重的事：**那不是降采样，是 aliasing**

`composite_overlay_rgba`（`clothes_texture.rs`）：
```
for 每个 base texel (x,y):
    p = sample_rgba_linear(over, (x+0.5)/w, (y+0.5)/h)      // 双线性，取在 base texel 中心
    value = lerp(base_linear, p, p.a * max(base.a, p.a))      // 线性空间
```
⇒ **2048 的 overlay 合到 512 的基底：每 16 个 overlay texel 只取 1 个样，没有面积平均**
⇒ **丢掉的不是「细节」而已，是会产生 aliasing**（高频内容直接走样；而游戏在 1024 画布上以 GPU 取样，走样少得多）
⇒ **所以这一格的症状不只是「糊」，也会是「花」** ⇒ **而那正好是一个硬边区域会出现差异的另一个理由。**
**而顺手记一个未验的第二候选**：那个权重是 `p.a * max(base.a, p.a)`，**而 Unity 一般的叠法是 `lerp(base, over, over.a)`**
⇒ **base 半透明时两者不同**（base 不透明时相同）⇒ **我没有对过原作那支 shader，所以只列为候选、不当结论。**

### 四、under／over 的顺序（我们这一侧）

**under 在底色合成之前**：脸 `face_create_source.rs:76`（type 4）、身体 `head_body.rs:988/1032`（type 3）；
**over 在之後**：身体 `extract.rs:1023`（type 1）、脸 `face_create_source.rs:183`／`face_texture.rs:624`（type 2）；
**眼睛** `head_body.rs:824`（under 7/9）与 `:844`（over 8/10）。

### 五、「没有」那一族的**第七面**（协调者要求记）

前六面都假设那里有一个发声者：**①按构造看不见 ②那一行不含这个资讯 ③扫法／范围错 ④有人关掉了
⑤被包进别人的讯息里 ⑥换了个名字** ⇒ **⑦那里根本没有发声者。**
**而第七面最隐形，因为它看起来和「一切正常」一模一样** —— KSOX 那条路上从来没有一行 log，
而「log 里没有 KSOX 行」被读成「我们没读」。

### 六、而加诊断自己要先过的一关（我今天踩过）

> **加一支诊断时，先问「所有的路都经过这里吗」—— 而最容易漏掉的那条路，往往正是你要量的那一条。**

`OVERLAY-RATE` 第一版放在 PNG 包装层 ⇒ **身体那条在已解码影像上串接、不经过它** ⇒ **而身体正是唯一带 2048 overlay 的部件。**
**而沉默要先排除快取短路**：身体那张没有这一行，`OK_NOCACHE=1` 再跑仍然没有 ⇒ **才敢说它真的无损失。**

## 2026-12-12（一百三十二）我们**是**读资产自己的值（所以那个前提不成立）—— 而真正剩下的一问是**拼法的大小写**

### 一、Q1：基线不是「父材质的宣告预设」，是**资产自己的值**

[`session.rs:1239-1240`](../Tools/ok-extract/src/session.rs)：
`shadow_color = mesh.mat.color("_ShadowColor").unwrap_or([0.628, 0.628, 0.628, 1.0])`
（Unlit/CM3D2 另给白）⇒ **先读资产，读不到才落回 0.628 灰** ⇒ **而 UE 那边的宣告预设只有在我们「什麼都不交付」时才生效。**
⇒ **所以「我们只交付宣告预设＋卡的 ME 覆写」这个前提不成立。**

**而实测否掉「一个固定淡紫」这件事本身**（klara，新的 `EYECASE` 行）：
`cf_m_mayuge_00`（`Shader Forge/toon_eyew_lod0`）⇒ `exact="_shadowcolor"=[0.6298, 0.6403, 0.747]`；
**`cf_m_sirome_00`（同一个 shader）⇒ `exact="_shadowcolor"=[0.903, 0.9424, 1.0]`**
⇒ **同一张卡、同一族、两个不同的值** ⇒ **我们这一侧是逐材质的，不是一个常数。**
⇒ **那个「固定淡紫」是那些 Forge 眉／kage 材质刚好共用的值，不是我们的管线填的。**

### 二、Q2：`m_SavedProperties` 我们解得到（`colors`／`floats` 就是它）

`unity.rs` 的 `MeshMaterial { colors: HashMap<String,[f32;4]>, floats: … }` 就是那张表 ⇒ **没有缺口要接。**

### 三、而真正剩下的一问很窄：**那个拼法是不是孤儿**

**Unity 以「确切名字」解析 shader 属性**（大小写有别）⇒ **一个材质序列化了 `_ShadowColor`、而它现在的 shader 宣告的是
`_shadowcolor`，那个值就是孤儿，原作会改用 shader 的宣告预设。**
**而我们的 `color()` 会大小写不敏感地回退**（`unity.rs:620-626`）⇒ **我们会把孤儿捡回来当阴影色。**
**而这正好是 c12 kage 那一处的形状**：`M_KKUTSEyeWhite_Flat` 宣告的是**白**
（`KKUTSEyeWhiteBindings.inl:237`，并且有路由，偏移 832）⇒ **我们若什麼都不交付，它会是白的**
⇒ **所以淡紫是我们交付的** ⇒ **而我们交付的来自资产** ⇒ **问题只剩「资产里那个键的确切拼法是什麼、现在的 shader 又宣告哪个」。**

**⇒ 一行就定（`EYECASE`，已提交）**：
**`exact="_shadowcolor"` ＋ shader 是 `KKUTSeyew` 那一族 ⇒ 拼法相符、不是孤儿** ⇒ **那麼原作也该读到它**
⇒ **B 线那个「原作 (1,1,1)」就是读到 shader 的宣告预设、不是材质的值**（两边在量不同的东西）；
**`exact="_ShadowColor"`（大写）＋ shader 宣告 `_shadowcolor` ⇒ 孤儿** ⇒ **我们捡回来、原作用白** ⇒ **真缺陷，修法精准。**
**而 klara 上没有孤儿**（拼法相符）⇒ **这个机制在我手上的卡没有发生过，所以我不把它当结论报，只当那一行要分的两支。**

### 四、而「同一条规则两个名字」这一族：`_LineColor` 那条手工特例

`session.rs:1241-1249`：`_LineColor` 读不到时，**若 shader 是 Forge 的头发族就用 (0.5,0.5,0.5,1)**，
注解写着「**MaterialEditor.LoadShader 会把替换 shader 的属性预设暴露出来，即使旧材质没有序列化那个属性**」
⇒ **那正是同一条规则，被手写了一次** ⇒ **而通则缺的那一半是**：
**旧材质「以旧 shader 的拼法」序列化过那个属性时，该赢的仍然是新 shader 的宣告预设，不是那个孤儿。**
⇒ **若第三节那一行验出孤儿，这一刀就是把这条规则做成通则（而不是再手写一个特例）。**

## 2026-12-12（一百三十一）KSOX：我们四种皮肤 overlay 全都实作 —— 而**身体那一格翻转了**（条件成立）

### 一、Q2：我们读 KSOX，而且读全（所以额头不能用「我们不实作」解释）

`card.ksox` 是 `(coordinate, type) → PNG`（`card.rs:199-201`：**1 BodyOver、2 FaceOver、3 BodyUnder、4 FaceUnder**），
呼叫点：**1** `extract.rs:1023`；**2** `face_create_source.rs:183`、`face_texture.rs:624`；
**3** `head_body.rs:988/1032`；**4** `face_create_source.rs:76`、`face_texture.rs:293`；
**眼睛 7/8/9/10** `head_body.rs:824/844`。
⇒ **「原作那台机器套了一个我们不实作的 overlay」不成立。**
**而还能差的是三件**：**①合成的速率**（KSOX `OriginalX2` 让成品到基底 2×，而我们的脸画布是游戏自己的 1024）；
**②选了哪个 coordinate 的 overlay**（`ksox_overlay_coordinate`：先 outfit、再 0、再任意一个）；**③混色的色彩空间。**
**而 overlay 自己的影像边界是硬边** ⇒ **速率或空间差一点，差异就正好沿着那条边出现** ⇒ 那块「下缘近水平硬线」的斑符合这个形状。

### 二、Q1／Q3 的仪器（B 线一趟拿齐）

`OK_CARD_TEX_SIZES=1` ⇒ `KSOX coord=… type=… name=… size=WxH bytes=…` 逐条＋`KSOX summary overlays=N`；
**`OK_KSOX_DUMP=<dir>` 把每一张 overlay 写成 `ksox_c<coord>_t<type>_<name>.png`**（写失败印 `WRITE-FAILED`，
**因为一个不存在的档会被读成「卡里没有 overlay」**）⇒ **可以直接与 `darkmap_head.png` 叠。**

### 三、本机 8 张（那个注脚要贴在几笔读数上：7/8）

| 卡 | overlays | 内容（去重後） |
|---|---:|---|
| klara | 21 | **BodyOver 2048²**、EyeL/ROver 2048² |
| lan | 14 | EyeL/ROver **4096²** |
| luo_tianyi_2024／ai | 21 | FaceOver **1024²**、EyeL/ROver 512² |
| luo_tianyi_gsf | 21 | **BodyOver 2048²**、EyeL/ROver 2048² |
| luo_tianyi_mz | 14 | EyeL/ROver 512² |
| luo_tianyi_sg | 21 | **BodyOver 2048²**、EyeL/ROver 2048² |
| qiu_wuji | 0 | — |

（21 ＝ 7 个 coordinate × 3 型别。）**⇒ 8 张里 7 张带 KSOX** ⇒ **那个注脚是常态，不是例外。**

### 四、而我一百三十那条「身体按条件不做」**翻转**（自报）

**那一轮只扫了 `me_tex`（MaterialEditor 贴图）** ⇒ 身体材质上一条都没有 ⇒ 我据此说「纯成本」。
**而 KSOX 的 overlay 在另一张图（`card.ksox`）里，三张卡带着 2048 的 `BodyOver`** ⇒ **条件成立。**
**而我们确实把它砍半**：`composite_overlay_rgba`（`clothes_texture.rs`）是**按基底的 `(w,h)` 逐 texel 跑**、
对 overlay 取样 ⇒ **输出是基底的尺寸** ⇒ **2048 的 overlay 合到 1024 的基底上就是 1024。**
⇒ **规矩**：**盘点一个「有没有更细的输入」的问题时，要扫完所有输入来源** ——
卡里的贴图至少有两张图（`me_tex` 与 `ksox`），**只扫一张就下结论，会把成立的条件读成不成立。**

### 五、所以身体那一格现在的形状（规则 ＋ 代价，仍然不动手）

**原作的链**：**画布 2048（游戏常数）→ KSOX 最多到 2×（4096）**。
**我们的链**：**没有画布（来源 1024）→ overlay 合成又塌回 1024** ⇒ **两段各短一截，而第一段修好第二段就不损失**
（2048 基底 ＋ 2048 overlay ⇒ 不砍半）。
**代价**：身体输出 1024→2048 ＝ **+12 MB／角色**（4→16），合成的 texel 数 ×4
（那支注解写着 2048 的身体单执行绪约 90 ms ⇒ 1024 约 22 ms）；百人房间 ×100 是上限。
**而这一步是严格更忠实的**：**它对齐的是游戏自己的常数**（2048），**不是 KSOX 的 `OriginalX2`**
—— 那一层仍然是产品决定（照你①那一笔）。

## 2026-12-12（一百三十）卡自带贴图的盘点：脸的 1024 已经是忠实的那个数，而身体那一格按条件不做

### 一、仪器（`OK_CARD_TEX_SIZES=1`）

`CARDTEX me_tex ot=… material=… property=… size=WxH` 逐条印卡自带的 ME 贴图尺寸（IHDR 直读，坏档印 `?x?`），
末行 `CARDTEX summary entries=… widest=…`。**问的是「有没有比 1024 的基底更细的输入」** ——
因为原作那个 2048 画布是把来源升采样进去的，**只有当某个输入更细时，大画布才真的保住东西。**

### 二、本机 8 张的读数

| 卡 | 条目 | 全部最大边 | **ot=4（角色物件）最大的那一条** |
|---|---:|---:|---|
| klara | 85 | 4096 | `cf_m_face_00_lian/maintex` **2048²** |
| lan | 107 | 2048 | `cf_m_face_00/colormask` **2048²** |
| luo_tianyi_2024 | 178 | 8192 | `cf_m_eyeline_00_up/maintex` 512² |
| luo_tianyi_ai | 148 | 8192 | `cf_m_eyeline_00_up/maintex` 512² |
| luo_tianyi_gsf | 148 | 4096 | `cf_m_face_cavity_口腔7/maintex` 2048² |
| luo_tianyi_mz | 49 | 3008 | `cf_m_eyeline_00_up/maintex` 512² |
| luo_tianyi_sg | 141 | 4096 | `cf_m_eye_eyewshite/maintex` 2048² |
| qiu_wuji | 31 | 4096 | `cf_m_eyeline_00_up/maintex` **4096²** |

**而「全部最大边」那一栏多半是衣服的** —— 衣料我们在来源自己的尺寸上就地合成（`clothes_texture.rs:205`）⇒ **没有损失。**
**身体材质（`material` 含 `body`）：8 张里一张都没有任何 ME 贴图。**

### 三、结论（而它比「有收益／纯成本」都准）

**①脸：我们的 1024 已经是忠实的那个数，不动。** 即使卡带着 2048 的脸 maintex（klara、lan），
**原作那个画布也是 1024** ⇒ **原作同样丢掉那一半** ⇒ **把我们的脸做大是「比原作更细」，那是不忠实，不是修好。**
**⇒ 忠实 ≠ 细节最大化**，这一格正是那句话的例子。
**②身体：按条件不做。** 原作有一张 2048 画布、我们没有画布（在来源上就地合成）⇒
**而我们这个做法在来源更细时结果是等於或优於原作的**（来源 2048 ⇒ 我们就是 2048，原作画布也 2048）；
**真正会差的是合成的「光栅化率」** —— 罩／叠层／图样是逐 texel 的非线性合成，在 2048 上算再取样
与直接在 1024 上算，边缘不同 ⇒ **所以要大画布才划算的条件是「身体合成的某个输入比身体基底更细」**
⇒ **本机 8 张：身体材质上一条 ME 贴图都没有** ⇒ **那张 2048 画布在这个样本上解析不出任何新东西** ⇒ **纯成本。**
**③而上限留在帳上**：身体 1024→2048 ＝ +12 MB／角色、→4096 ＝ +60 MB，百人房间 ×100。

### 四、而 B 线那 12 张要自己跑一次这个盘点

判准就是第三节那两句：**`ot=4` 且 material 含 `body` 的条目里有没有 >1024 的** ⇒
**有 ⇒ 身体画布有收益，那时才谈 +12 MB**；**没有 ⇒ 按条件不做，记一行。**
**而脸那一栏不必看**：原作就是 1024，我们已经一致。

## 2026-12-11（一百二十九）合成贴图尺寸：原作的规则是两个常数（脸 1024／身体 2048，KK 与 KKS 相同）

### 一、我们这一侧（Q1）

**脸是写死的**：[`face_create_source.rs:170`](../Tools/ok-extract/src/face_create_source.rs) ——
`let size = if character_hi_poly() { 1024 } else { 512 };`，而 `character_hi_poly()`（`entries.rs:796`）
读 `OK_FACE_HIPOLY`、**预设 true** ⇒ **实务上永远 1024。**
**而身体根本没有画布**：`head_body.rs:987-1043` 是把颜色**合成在来源贴图自己身上**
（`apply_body_create_colors_rgba(&mut img, …)`）⇒ **我们身体是 1024，是因为来源那张就是 1024**
（和衣料那条同一个做法：`clothes_texture.rs:205`「4096 是 albedo 自己的尺寸，这里不做缩放」）。
⇒ **所以「我们四处全 1024」这件事，脸与身体是两个不同的机制。**

### 二、原作的规则（Q2）：是常数，不是来源尺寸、也不是 system.xml 的画质项

| 来源 | 身体 | 脸 |
|---|---|---|
| **KK** `ChaControl.cs:8846` / `:8870` | `(!hiPoly) ? 512 : 2048` | `(!hiPoly) ? 512 : 1024` |
| **KKS** `ChaControl.cs:10717` / `:10741` | `hiPoly ? 2048 : 512` | `hiPoly ? 1024 : 512` |

**两代一字不差** ⇒ **规则就是一对常数，脸与身体不同**（`CustomTextureControl.Initialize(..., num, num)`
→ `CustomTextureCreate.cs:39` 的 `new RenderTexture(baseW, baseH, 0, rtFormat)`）。
⇒ **我们的脸（1024）正好是对的**；**而身体该是 2048 的画布，我们没有画布。**

### 三、而 B 线那组「原作 c12 脸 2048、身体 4096」超过了原作自己的常数（要先定这一点）

**原作在 hiPoly 下最大就是脸 1024／身体 2048** ⇒ **2048／4096 不可能来自游戏本体的碼** ⇒ **两种可能**：
**①那个安装有外挂在 patch 这两个常数**（高解析贴图类的 BepInEx 外挂会改它）⇒
**那麼「对齐 4096」不是对齐原作，是对齐那台机器的 mod** ⇒ **我们要对齐的是常数，不是那个读数**；
**②读到的不是 create 出来的那张**（例如是某个 HD 身体 mod 的 `_MainTex` 本身）⇒ **身分错了。**
⇒ **请 B 线先分这两种**（看那个安装的 `BepInEx/plugins` 有没有这类外挂、或把 `hiPoly` 与那张的来源一起报）
⇒ **而在分清之前不要照 4096 动手**，否则我们会把一个 mod 的设定写成产品预设。

### 四、代价（Q3）

**一张 RGBA8：2048² ＝ 16 MB、4096² ＝ 64 MB**，脸与身体各一张、每个角色一份
⇒ **身体从 1024 升到 2048 是 +12 MB／角色**（4 → 16），**升到 4096 是 +60 MB／角色** ⇒ 百人房间那种场景直接乘 100。
**GPU 合成的工作量按像素数走：每翻一倍 ×4。**
**而忠实度的收益有条件**：原作那个 2048 画布是**把来源升采样**进去的 ——
**基底肤色贴图本身是 1024** ⇒ **只有当某个输入比基底更细时（2048 的 overlay、ME 贴图、图样）**，大画布才真的保住细节；
**卡上没有更细的输入时，它是纯成本。**
⇒ **所以建议的形状是**：**画布跟原作常数（脸 1024／身体 2048），而不是跟任何读数**；
**而身体那条要先有画布才能谈尺寸**（现在是在来源上就地合成）。

### 五、而「尺寸只改解析度」这句在萤幕上不对（收下协调者那一笔）

不同解析度 ⇒ 取样落在不同 mip ⇒ 渐变带上较大的足迹把颜色推向邻域平均
⇒ **所以 {额头、中线} 的色偏有一部分可能就是这个** ⇒ 而那个距离臂（近了变小 ⇒ mip／过滤；近远一样 ⇒ 内容）是对的减法。

## 2026-12-11（一百二十八）`_ShadowColor` 在皮肤那几族是**宣告而未路由** ⇒ 那个差异是摆设（而我自己的「待比项」也错了）

### 一、判别点不是「有没有宣告」，是「有没有进 constant buffer」

每一族的 bindings 有**两张表**：`G<族>Uniforms`（**路由**：名字 → cb 偏移）与 `G<族>Properties`（**宣告**：型别与预设）。
**只在 Properties 里 ⇒ 没有任何 cb 槽承载它 ⇒ 编译後的程式没有寄存器读得到它 ⇒ 它不可能影响画面。**

| 族 | `_ShadowColor` | `_ShadowExtend` |
|---|---|---|
| `KKUTSItem`（B 线量到的父材质 `M_KKUTSItem_Flat`） | **只在 Properties**（`:306`，预设 0.628 灰） | 只在 Properties |
| `KKUTS`、`KKUTSAlpha` | **只在 Properties** | 只在 Properties |
| `ForgeSkin`（KK 卡的脸与身体） | **只在 Properties** | 只在 Properties |
| `KKUTSHair` | **在 Uniforms**（`:88`，偏移 1008） | — |

**而「程式有读 `cb0[63]`」这个反例要讲清楚**：`KKUTSItemProgram.inl:192` 确实读了
`r8.xy=mad(r2.ww,cb0[63].xy,cb0[63].zw)` —— **而偏移 1008 在 Item／KKUTS 的布局里是 `_RampGx_ST`**
（Hair 才是 `_ShadowColor`）⇒ **那一行是 UV 的缩放平移，不是阴影色** ⇒ **布局是每族自己的，同一个 cb 槽在不同族装不同东西。**

### 二、三问的答案

**①原作那支 Item／KKUTS 程式有没有用 `_ShadowColor`？没有。** 属性在材质面板里存在（所以原作材质**带着**
(1, 0.8963, 0.836)，B 线读到的是真的），**而编译後的 pixel 程式没有槽读它** ⇒ **那个值是惰性的** ⇒ **差异是摆设**
⇒ **{额头、中线} 回到贴图／合成那一侧。**
**②我们这一侧也宣告了**（`KKUTSItemBindings.inl:306`）**而同样没路由** ⇒ **MID 上没有这个参数是对的，不是漏转录。**
**而这对上了那 40 族那一笔**：**那 40 个是「宣告」的族，而宣告 ≠ 路由** ⇒ **KKUTSItem 在 40 个里面、MID 上仍然没有，两件事不矛盾。**
**⇒ 而这精修了我自己那一笔**：`KKRuntimeSharedMaterial.cpp:432` 那道交付闸门**只对有路由的族有意义**
（Hair／Eye／EyeWhite／Koikano 衣服那些 x2 的族）。
**③影响面：零。** 那个参数在 Item／KKUTS／KKUTSAlpha／ForgeSkin 上都不被读 ⇒ 不是全身性的。

### 三、而我自己上一条「待比项」错了（更正）

一百二十七里我请 B 线并排 `_ShadowColor` 与 `_ShadowExtend` ——
**而这两个在 ForgeSkin 上同样只宣告、未路由** ⇒ **那两个数并排出任何差异都解释不了画面** ⇒ **那条待比项作废。**
**规矩**：**并排一个着色参数之前，先确认它在那一族的 `Uniforms` 表里** —— 不在表里的参数，两边不同也不影响画面，
而它会让人花一整轮去比一个摆设。

### 四、另两条

**`_1st/_2nd_ShadeMap`：等价，这一条关掉。** 我们的 deftex 字串就是从原作的属性宣告转录来的，
`KKUTSItemBindings.inl:183` 的最後一栏是 `TEXT("white")` ⇒ **原作对那两个槽的宣告预设就是 white**
⇒ 原作未绑落回 white、我们绑 `T_white(1x1)`，**等价**。
**`Mouth_1`／`Skel_1` 是我们自己的命名**（`OKCardPreviewCapture.cpp:294` 的 `Skel_%d`，`%d` 是 `Part.SessionIndex`）
⇒ **那个名字不带部件语意，只是 session 里第几个部件** ⇒ **不是认错部件**；
**而要确认身分请看我们 log 行里的 `part=`**（`o_body_a`／`cf_O_face`），不要从 `Skel_1` 这种名字推。

## 2026-12-11（一百二十七）ME shadowcolor 那一刀的范围更正：**实测两处眉毛过，而 kage 是版本问题**

### 一、范围更正（协调者要求写明）

**那句「只合四个里的一个」说的是「被否掉的那个形状」**（ME 切换 ⇒ 改用新 shader 的宣告预设 ——
只有 c12 的白等於新族预设），**不是我落的那一刀的覆盖面。**
**而落的那一刀（套用卡的 ME `shadowcolor`）实测覆盖两处**：
**c06 眉 (0.677738, 0.746884, 0.787412) ＝ linear(0.842, 0.879, 0.900) ✓**；
**c08 眉 0.664540×3 ＝ linear 0.835 ✓**（而 c08 整张脸罩中位 (133,141,159) → (155,162,159)，
原作 (155,164,158)；偏蓝 20,637 → 9,781，原作 9,828）
⇒ **落在原作那个数上，不是落在 0** ⇒ **这是「修到对的值」而不是「把项关掉」的那一种。**
⇒ **帳上的范围是 c06 眉 ＋ c08 眉**，而不是一处。

### 二、而 kage 不在那一跑里 —— 是版本，不是机制

**B 线验收的是 `6f408903c`**，**而那一笔只补了头部细节那个回圈**（一个 emit 点）
⇒ **kage 走的是它自己的 emit 点（`extract.rs` 的 kage 分支）** ⇒ **那一跑里它根本没套。**
**而 `31ce10c76` 已经把四个 emit 都补上**（身体／脸／头部细节／**kage**），
**而 sg 实测 kage 那一条也到了**：`ME-SHADOW role=head part=cf_O_eyeline_kage … now=[1,1,1]`。
⇒ **所以请用 `31ce10c76` 之後的建置重验那两个 kage。**

**而重验之後要分两种，判别就在同一行**（`OK_ME_COLOR_RAW=1` 下的 `ME-SHADOW-MISS`）：
**`entries_for_key=0` ⇒ 那张卡没有 kage 材质的 ME 覆写** ⇒ **这一刀修不到它，成因是「我们带的材质不是原作那一张」**
（c12 的白 ＝ `KKUTSeyew` 的宣告预设 ⇒ ME *shader* 切换那一格）；
**`entries_for_key>0` 而值仍是淡紫 ⇒ 这一刀在 kage 上没生效，要找原因。**
⇒ **而这个验收本身有分辨力**：**c12 的目标是白、而该族宣告预设是淡紫** ⇒ 「没变」是真的没变。

### 三、而 c08 的两处不必然同一个成因

**c08 眉过了（ME 覆写）而 c08 kage 没过** ⇒ **若 c08 的 ME 覆写只写在眉毛材质上、没写在 kage 材质上**，
那 c08 kage 与 c12 kage 同一格（材质选错），**与眉毛那一格无关** ⇒ **同一张卡两个部件、两个成因**，
而那一行 `entries_for_key` 一眼可分。

## 2026-12-11（一百二十六）那一刀到了 MID，而它看不出来 —— 因为我们交付的值就等於旧的预设

### 一、不需要重烤（第二支），而验收的问法本身选错了

**`:432` 在 `OKPrepareRuntimeSharedMaterialBinding` 里，是执行期的碼** ——
**`ddce162bb` 那句「要重烤」只适用於 varyings**（那段字串只有离线产生器读）⇒ **这一刀不需要。**
**而「四处仍读 (0.354473, 0.367664, 0.517860)」是预期的**：
**那个值既是 layout 的宣告预设、也是我们交付的值**（`EYEFAMILY` 在 klara 上逐部件印过：
交付的 `_ShadowColor` ＝ 材质自己的 `_shadowcolor` ＝ 那个淡紫）
⇒ **修前 MID 读到它是因为落回预设、修後读到它是因为交付的就是它** ⇒ **两个数相同，而原因不同。**
⇒ **所以那个验收问的是「MID 的值有没有变」，而这一刀在「我们交付的值恰好等於预设」的卡上不可能让它变。**

### 二、而 B 线自己的对照臂里有正向证据：**那一刀确实到了 MID**

**对照臂里有一笔 `c06 kage 仍 (1,1,1)`** ——
**而 `(1,1,1)` 不是 `ForgeEyeWhiteLod` 的宣告预设（那是淡紫），也不可能来自 `:433` 的洗白**
（洗白只认大写，而这一族宣告的是小写）
⇒ **那个白只能是「我们交付的值」** ⇒ **`:432` 的新条件确实把交付值送进了小写那一槽。**
⇒ **所以这一刀成立，而 FAIL 的那四处是另一回事：我们交付的值本身是错的。**

### 三、所以那四处的成因回到「换 shader 之後谁的预设算」（一百二十一节）

**那四处（c06 眉、c08 眉与 kage、c12 kage）的共同点是「原作那个材质不是淡紫」**
⇒ **而我们交付的是淡紫** ⇒ **也就是我们那个部件带的材质不是原作 renderer slot 1 那一张**
⇒ **回到 ME shader 切换那一格**：`MaterialEditor.LoadShader` 会改用新 shader 的属性预设
（`session.rs:1243-1245` 自己的注解，只对 `_LineColor` 用上）⇒ **而 `KKUTSeyew` 的 `_shadowcolor` 预设正是白。**
⇒ **下一刀的形状**：**ME 切换时把颜色属性重新落在新 shader 的宣告预设上**（而卡自己的 ME 覆写仍优先）。

### 四、而那条反面臂的限界要补上（协调者问的）

**它跑在 binding 那一层**（`OKPrepareRuntimeSharedMaterialBinding` 的 spec）
⇒ **它证明的是「一个交付的值会到达那一槽」** ⇒ **不证明「交付的值是对的」。**
⇒ **规矩的限界**：**「红成现场那个数」只对那一层成立**；
**要越层，反面臂得跑在产品走的那条路上**（这里是读卡器）⇒ **而这正是今天那条「门咬不到产品比没有门更糟」的另一面。**

### 五、而 `v3=0` 并不是「有条件的」—— 它同时解释两个部件

**协调者的担心是「kage 的交付端 NDOTL 正常（56.6%）而眉毛 100%，所以 `v3=0` 只在眉毛成立」。**
**而那两个读数量的不是同一个东西**：
**`NDOTL` 量的是「我们交到 UE 的法线」**（我的诊断读 view 的 `normals`）—— **它们是好的，两端一字不差**；
**而 `v3=0` 发生在更後面：父材质的 vertex 碼把法线丢掉，没有交给 pixel 程式** ⇒ **两者完全相容。**
⇒ **而不同的画面图样只是「模型集合不同」**：
**眉毛的阴影集中在下缘（上 0.0%／下 88.9%）而我们整条都画 ⇒ 相对超出最大在上方、整体 ≈6.7×**；
**kage 的阴影集中在上／侧（下 15.6%）而我们整圈都画 ⇒ 相对超出最大在下方 ⇒ 正是「下 ×4」。**
⇒ **一个成因、两个部件、两种图样** ⇒ **那个合併切开一半的判断可以收回：它们在同一格。**
**而 `cf_O_face` 与 `o_body_a` 不在这一格**：**它们是 KKUTS 族，varyings 确实交了 `wn`**（`:765`／`:768`）
⇒ **额头与中线另找成因**（而它们本来也吃白 ramp，不走阶梯）。

### 六、而 NDOTL 扩到那三个部件不需要改碼

**交付端 kage 是常设，`mayuge`／`cf_O_face`／`o_body_a` 在 `OK_FACE_NORMALS=1` 之下**（`47e03ee65`）
⇒ **B 线那一跑带上这个环境变数就有**（而我在那一笔里把它收进环境变数，正是因为 `role=="head"` 会盖到十八个零件）。
**而预期先写死**：**`mayuge` 的交付端 NDOTL 应该仍是 28% 左右，不是 100%** ——
**因为断点不在法线** ⇒ **若它真的接近 100%，那反而说明法线也坏了，是另一格。**

## 2026-12-11（一百二十五）成因是一行：`ForgeEyeWhiteLod` 的 varyings 把法线那一槽交成 `0`

### 一、那一行与那条链

**`KKRuntimeSharedMaterial.cpp:760`**：`ForgeEyeWhiteLod` 的 varyings 是 `v2=float4(wp,1); v3=0;`
**而它的程式把 `v3` 当法线**（`ForgeEyeWhiteLodProgram.inl`）：
```
:33-35  rsqrt(dot(v3.xyz,v3.xyz)) * v3.xyz        // normalize(v3)
:36-39  dot(normalize(cb1[0]), 上式)              // cb1[0] = _WorldSpaceLightPos0
:40-41  mad(那个 dot, _RampG_ST) → Texture1.Sample // 这一族唯一的着色项
```
⇒ **`v3 = 0` ⇒ `rsqrt(0)` 是 inf、`inf*0` 是 NaN ⇒ ramp 以 NaN 取样 ⇒ 每个顶点都落在阴影端**
⇒ **「整条眉毛淡紫」（B 线逐像素 21／21，原作 3／20）、kage 环过大、而下方 ×4 正好与模型说的「下方最少」相反。**
⇒ **而这同时否掉三个候选**：**不是光**（两侧已验相同）、**不是空间**、**不是法线被变换改掉**
—— **法线根本没有交进那一族的程式。**
⇒ **而 `_RampG` 那一问仍值得报**：它正好把「贴图没绑」与「法线没交」这两个候选分开
（**绑的是真 ramp ⇒ 这一行就是成因**）。

### 二、刀与门

**源头改成 `v3=float4(wn,0)`。**
**而门写成一般形式**：`OpenKoikatsu.Runtime.Varyings.NormalizedSlots` ——
**对每个 recipe，凡是程式里出现 `dot(vN.xyz,vN.xyz)`（它自己承认把那一槽当方向）的槽位，
varyings 不得交常数进去**；并且断言「至少检查到一个槽」，**免得变成空跑的绿**。
**反面臂**：把 `v3=0` 放回 ⇒ **`Result={Fail}`，而讯息是 `hands v3 a direction, not a constant (got "0")`**
⇒ **红成那个常数本身**（协调者升格的那条形式）。还原後两个目标各重建（`BACK_EDITOR=0`、`BACK_GAME=0`）。

### 三、而有一个部署事实，范围不在我这一棵树

**那个字串只有离线产生器在读**（`PrepareRuntimeSharedMaterial.cpp:263`），**而它一律拒绝重烘已存在的 root**（`:175`）
⇒ **现有每一个 `M_ForgeEyeWhiteLod*` 都还带着 `v3=0`**，而它们分布在几十个 root
（`R777`…`R1145`、`StreetDisplay*`、`StreetHG*`、`Studio*`，含 `_Fg`／`_Flat`／`_Fg_Flat`），**而且在版控内**
⇒ **要生效必须重烘，而那是跨 C／E／F 的共享版控资产，会改变每张卡的眼白／kage／眉毛着色**
⇒ **我没有自行重烘、也没有删任何资产；这一步交协调者。**
**而落下後的预期先写死**：**眉毛从「整条」变成「下缘一条细带」（模型：上 0.0%／下 88.9%）、kage 下方那个 ×4 收回**；
**若 11 张眉毛的颜色也变了，那是没预期到的副作用，要报。**

## 2026-12-11（一百二十四）逐窗口的预测对上了**原作**，而我们整片都在阴影端 ⇒ 范围那一格有了一个新的首选成因

### 一、新读数（`NDOTL-WIN`，两端都印；klara，来源端）

| 部件 | upper | side | lower |
|---|---|---|---|
| `cf_O_mayuge` | **0.0%**（0/80） | 22.2%（20/90） | **88.9%**（64/72） |
| `cf_O_eyeline_kage` | 66.7%（40/60） | 97.5%（78/80） | **15.6%**（25/160） |
| `cf_O_face` | 19.3% | 78.8% | 74.8% |
| `o_body_a` | 53.3% | —（0/0） | 70.9% |

（窗口定义在零件自己的 bbox：上／下各三分之一，`side` 是中段里宽度外侧四分之一；**数的是顶点，不是像素**，
而顶点数一併印出来，因为只有十个顶点的窗口说不了一个用几百像素量出来的比例。）

### 二、而眉毛那一格的答案不是「口径」也不是「模型错」——**模型对，而它对的是原作那张图**

**模型预测眉毛的阴影端「几乎只在下缘」**（上 0.0%、下 88.9%）
⇒ **而 B 线描述的原作正是「淡紫只在下缘一条细带」** ⇒ **模型预测的是原作的画面。**
⇒ **而我们是「整条眉毛淡紫」** ⇒ **所以偏离的不是那个集合，是「我们没有在用那个集合」**
⇒ **也就是我们这一侧表现得像 `ramp(N·L) ≡ 0`（永远取阴影端）。**

**而 kage 的三栏把这件事钉得更死**：**模型说下方最少（15.6%）**，
**而 B 线量到的超出最大的正是下方（×4）** ⇒ **方向相反** ⇒ **同一个结论：我们不是按那个集合在画。**

### 三、而「永远取阴影端」有一个具体的机制候选，而它已经半边成立

**那一族的 `_RampG` 没有属性列**（只有 uniform 与贴图槽）
⇒ **父材质对「没有宣告预设」的贴图槽给的是 `FColor(0,0,0,0)`**（`PrepareRuntimeSharedMaterial.cpp:191` 的 else）
⇒ **若那个槽在执行期没有真的绑上游戏的 ramp，取样就是黑 ⇒ `ramp(N·L) = 0` ⇒ 整片阴影端。**
**而「整片阴影端」正好同时产生这四个症状**：眉毛整条淡紫（6.7×）、kage 环过大、
**下方窗口 ×4（而模型说那里最少）**、以及「颜色对、范围错」这个组合。
**我们这一侧已知的那一半**：**session 有 ramp**（`RAMP label=session bound=yes … 硬阶梯`）、
**而 `KKRuntimeMaterial.cpp:318` 逐零件 `Add("_RampG", V.ramp_png…)`**，
**而 `V.ramp_png` 是 session 层的同一份**（`ffi.rs:2128`）⇒ **每个零件的 view 都带着它。**
⇒ **所以缺的是最後一步的读数，而它只要一行**：
**请 B 线在眉毛／kage 的 MID 上报 `_RampG` 绑的是哪一张**（`ok.Mat show … _RampG`）——
**是游戏那张 256×4 的硬阶梯 ⇒ 这个候选死，范围要另找**；
**是 1×1 的黑（父材质的 stand-in）⇒ 成因坐实，而四个症状一次有解释。**

## 2026-12-11（一百二十三）来源端那一读已经在手上，而它让眉毛那一格出现一个矛盾

### 一、来源端的四组（`014858b3b`，klara，`OK_FACE_NORMALS=1`）

| 部件 | 顶点 | 低於 0.5 | p5 / 中位 / p95 | 平均法线 |
|---|---:|---:|---|---|
| `o_body_a` | 9048 | 63.3% | 0.000 / 0.165 / 0.956 | (-0.000, 0.006, 0.158) |
| `cf_O_face` | 2695 | 65.5% | 0.000 / 0.282 / 0.788 | (-0.000, −0.289, 0.409) |
| `cf_O_eyeline_kage` | 364 | **56.3%** | 0.232 / 0.483 / 0.913 | (0.000, −0.184, 0.869) |
| `cf_O_mayuge` | 298 | **28.2%** | 0.458 / 0.554 / 0.657 | (-0.000, −0.208, 0.899) |

### 二、而那个判准在来源端是空的（要讲明，否则会以为比过了）

**协调者的判准是「我们低於 0.5 的比例明显高於原作」** ——
**而来源 bundle 的法线就是原作的输入，两侧同一个 mesh、同一组法线**（这句是协调者自己写的）
⇒ **来源端只有一个数，不存在「我们对原作」** ⇒ **那个判准在这一端无法套用。**
⇒ **有意义的那一对是「来源 对 交付」**（我这一端 对 B 线那一端）：
**相同 ⇒ 我们的变换没动法线**；**不同 ⇒ 差在变换，而那是我这边的事。**
（而两端印同一组数字、同一个顺序，就是为了这一点。）

### 三、而眉毛那一格出现一个矛盾（族已定之後才看得出来）

**族定了**：c12 的眉毛我们 `M_ForgeEyeWhiteLod_Fg_Flat`、原作 `Shader Forge/toon_eyew_lod0` ⇒ **同族**；
12 张里 11 张 `ForgeEyeWhiteLod_Fg`、c08 是 `XukmiEyeWhite_Fg`（原作那侧也是 `xukmi/EyeWPlus`）⇒ 都在阶梯那一族。
⇒ **所以阶梯模型对眉毛成立** ⇒ **而它预测「阴影端只出现在 28.2% 的顶点上」。**
**但 B 线量到的是「整条眉毛淡紫」**（c12：原作 239／243 px、我们 1,626／1,628，≈6.7×）
⇒ **28% 对 6.7× 对不起来。**

**两种可能，而它们的下一步不同**：
**①那把尺的阈值宽，连「受光端」也算进淡紫** —— **而受光端是 `base × _Color`**，
而我们印出来的眉毛 `mat_Color` 是白（`EYEFAMILY` 那一行）⇒ **受光端就是眉毛贴图本身**
⇒ **若贴图本身是灰紫调，宽阈值会把整条都算进去** ⇒ **那不是范围缺陷，是计数口径。**
**②范围真的不是阶梯那一组** ⇒ **那硬阶梯模型在眉毛上不成立，要重想**（而 kage 那一格仍成立）。
⇒ **请 B 线做一件便宜的**：**沿一条穿过眉毛的垂直线，报每个像素的颜色**（或把淡紫阈值收紧再数一次）
⇒ **若淡紫只占约三成、而其余是眉毛本色 ⇒ ①（口径）**；**若整条都明显偏紫 ⇒ ②（模型）。**
**而这一问现在才值得问**：`d4edab8b9` 之後，**11 张眉毛的阴影端从「宣告预设」变成「材质自己的值」，
而那两个值在这 11 张上相同** ⇒ **眉毛的范围数不该因为那一刀而变** ⇒ **所以修前的那张表仍然可比。**

## 2026-12-11（一百二十二）那个固定淡紫的来源就是我那一刀的另一半，而「双写」不存在（第三支）

### 一、值的来源：**`KKRuntimeSharedMaterial.cpp:432`，而它是那 27 处之一**

```cpp
:432  if(OKNameIs(U.Name,TEXT("_ShadowColor")) && Recipe!=KoikanoSkin)
          if(const auto* X = P.Values.Find(TEXT("_ShadowColor"))) V = Convert(…);   // 交付
:433  if(!Scene.EnableShadows && OKNameIs(U.Name,TEXT("_ShadowColor"))) V = White;  // 洗白
```
**两行先前都靠不分大小写的 `==`** ⇒ 改成区分大小写之後：
**`:433` 不再洗白那 9 族（目的，已验证）**，**而 `:432` 也不再把材质自己的值交给那 9 族**
⇒ **它们一律落回 layout 的宣告预设** ＝ `ForgeEyeWhiteLod` 的 0.62982… 线性 ＝ **(0.3545, 0.3677, 0.5179)**
⇒ **正是 B 线在 12 眉 ＋ 9 kage 上量到的那一个固定值**，而「原作是淡紫的 16 处我们对、不是的 4 处全错」
也正是「我们套的是那个预设」会有的形状。
**②材质自己的值读进来过吗**：**读了、也送了** —— Rust 逐材质读（`session.rs:1240`），
而我逐部件核过（klara 的八个眼睛部件交付值全等於自己材质的 `_shadowcolor`）
⇒ **是在 `:432` 这个比对上被丢掉** ⇒ **修法是名字映射，不是补一次读取。**

**⇒ 而对帐要更正一句**：**那一刀做了两件事** —— 停止掩盖（对）**与**停止交付材质自己的值（错）
⇒ **眉毛那笔「回归」有一半是後者**；不回退仍然对，但帐要写成两件。

### 二、而「同一个 MID 被写入两个拼法」不存在（协调者的第三支）

**写进 `B.Vectors` 的地方只有三个**（`KKRuntimeSharedMaterial.cpp`）：
`:397` probe volume 的矩阵、**`:457` 逐 uniform，键是 `*U.Name`（那一族自己的拼法）**、
`:483` 只处理 `unity_SHBr/g/b/C`。
**而全树（`Plugins/**`、`Source/**`）没有任何一处用硬写死的拼法 `SetVectorParameterValue`／`Vectors.Add`
那个参数**（ordinal 搜两个拼法，零命中）。
⇒ **所以一个 MID 上这个槽只被写一次，而且用的是那一族宣告的拼法** ⇒ **安全。**
⇒ **而那个条件已经有一条免费的检查**：spec `OpenKoikatsu.Runtime.ShadowColor.NameCase` 断言
**没有任何一族同时宣告两个拼法（`Both==0`）** —— **那正是「不可能双写」的前提**，
比注解强，因为它每次跑测试都会检查。（注解仍然加，写明 MID 的键不分大小写。）
**而来源资料那一侧的残余风险**：Unity 材质**可以**同时存两个拼法（`unity.rs:618-619` 为 `_LineColor`
记过这件事）⇒ **那时我们只会送出一个**（`color()` 精确优先、再不分大小写回退）
⇒ **风险不在 MID 撞名，而在「我们挑了哪一个」** ⇒ 值得一个诊断，排在范围那一刀之後。

### 三、而洗白那一格照协调者的裁定 park，条件写死

**「无阴影洗白仍覆盖大写那 40 族，而原作不洗」** ——
**已知它在 namida 上让值离开原作**（我们 (1,1,1) 对原作 0.628，`M_ForgeGlasses_Flat`），**画面未现形**。
**park 的理由（协调者）**：它是产品决定（`:389-390` 写的是避免皮肤／头发自阴影的瑕疪）、不是转录缺陷；
而目前没有画面现形的例子。
**⇒ 现形条件（自动升级）**：**任何一个大写族、在画面上看得见、且原作那个值明显不是白的部件。**

## 2026-12-11（一百二十一）那个淡紫是**材质自己的值、读对了** ⇒ 成因在「换 shader 之後谁的预设算」

### 一、先说我自己的一笔仪器错（它差点变成一个假缺陷）

**第一版把 `EYEFAMILY` 那段印在 `session_parts.push` 之前** ⇒ `last()` 是**上一个**部件
⇒ 印出来的是「上一个部件的 delivered」对「这个部件的材质」⇒ **半数眼睛部件看起来「交付了别人的颜色」**，
**而那个图样完美到像一个真缺陷**（每行拿到前一行的值、偶尔出现硬写的灰 0.628）。
**抓到它的是「先核仪器」那一条**：我去读 `color()` 的查找规则，发现它**本来就会不分大小写回退**
（`unity.rs:620-626`）⇒ **只带小写 `_shadowcolor` 的材质不可能落到灰色 fallback**
⇒ **那个读数自相矛盾 ⇒ 仪器错，不是行为错。** 搬到 push 之後，**八个部件全部对上自己的材质。**

### 二、修好之後的读数（klara，KK）

| 部件 | shader | delivered `_ShadowColor` | 材质的 `_shadowcolor` |
|---|---|---|---|
| `cf_O_mayuge` | `toon_eyew_lod0` | (0.6298, 0.6403, 0.747) | **同值** |
| `cf_O_eyeline_kage` | `toon_eyew_lod0` | (0.6298, 0.6403, 0.747) | **同值** |
| `cf_O_eyeline`／`_low` | `toon_eyew_lod0` | (0.6298, 0.6403, 0.747) | **同值** |
| `cf_Ohitomi_L02`／`R02` | `toon_eye_lod0` | (0.8145, 0.8501, 0.9020) | **同值** |
| `cf_Ohitomi_L`／`R` | `toon_eyew_lod0` | (0.903, 0.9424, 1.0) | **同值** |

⇒ **(0.6298, 0.6403, 0.747) 线性化 ＝ (0.3545, 0.3677, 0.5179) ＝ B 线量到的 (0.354, 0.368, 0.518)**
⇒ **所以那个淡紫是「材质自己的值、读对了、照颜色属性规则线性化」**
⇒ **协调者的 ①（读了别的材质）与 ②（套了宣告预设）都不成立**（而那一族的宣告预设是白，更不是它）。

### 三、所以成因挪到一个具体的地方：**换 shader 之後谁的预设算**

**c12 那一侧有 ME 的 shader 切换**（B 线的 log：`toon_eyew_lod0 → KKUTSeyew`）
⇒ **而原作那个材质读到白** ⇒ **`KKUTSeyew` 宣告的 `_shadowcolor` 预设正是白**（`KKUTSEyeWhiteBindings.inl:237`）
⇒ **而我们保留的是旧 Forge 材质的淡紫。**
**而「换 shader 会改用新 shader 的属性预设」这件事我们自己的注解早就写着**：
`session.rs:1243-1245`「`MaterialEditor.LoadShader` exposes the replacement shader's property defaults even when
the old material did not serialize that property」—— **只是那里只对 `_LineColor` 用上。**
⇒ **候选成因（下一步要读的那一段）**：**我们的 ME shader 切换没有把颜色属性重新落在新 shader 的宣告预设上**
⇒ **这正好同时解释「同族、值不同」**（B 线 264-235）。
**而方向也对**：淡紫 → 白 ⇒ **我们比原作更紫、更暗**，与量到的环一致。

### 四、而 `_Color` 是**另一个**成因（不是同一个）

**我们 (1,1,1) ＝ `KKUTSEyeWhite` 宣告的 `_Color` 预设**（`:236`）⇒ **我们这一格「什麼都没送」**；
**而原作读到 (1, 0.96, 0.96) ⇒ 原作也不在宣告预设上** ⇒ **两边各自偏离，不是同一条路**
⇒ **两个成因，不是一个**（而 `55bcc5de4` 已改变我们这一侧送什麼 ⇒ **请重量再比**）。

## 2026-12-11（一百二十）四个部件的 N·L 读齐了，**而它否掉那个合併的范围**：阶梯只管查 `_RampG` 的那一族

### 一、读数（klara，来源端；`OK_FACE_NORMALS=1`）

| 部件 | 顶点 | **低於 0.5** | p5 / 中位 / p95 | 平均法线 |
|---|---:|---:|---|---|
| `o_body_a` | 9048 | **63.3%** | 0.000 / 0.165 / 0.956 | (-0.000, 0.006, 0.158) |
| `cf_O_face` | 2695 | **65.5%** | 0.000 / 0.282 / 0.788 | (-0.000, −0.289, 0.409) |
| `cf_O_eyeline_kage` | 364 | **56.3%** | 0.232 / 0.483 / 0.913 | (0.000, −0.184, 0.869) |
| `cf_O_mayuge` | 298 | **28.2%** | 0.458 / 0.554 / 0.657 | (-0.000, −0.208, 0.899) |

（两端都印：`as_emitted`／`as_prepared` 在 CLI，`as_delivered` 在 FFI；kage 的交付端常设，其余在 `OK_FACE_NORMALS=1` 之下，
因为 `role=="head"` 会盖到十八个头部零件。）

### 二、而「四个症状、一个量」的范围要收窄 —— 阶梯不管脸也不管身体

**阶梯是 `_RampG` 的**，而**只有那 9 个眼睛／眉毛族查 `_RampG`**。
**脸与身体是 KKUTS**，它查的是**另一个槽 `_RampGx`**（`KKUTSBindings.inl:171`，Texture24），
**而那个槽有属性列、宣告预设是 `white`**（`:327`）—— **`_RampG` 在眼睛族反而没有属性列**。
**而两侧都没绑 `_RampGx`**（一百一十二节）⇒ **脸与身体吃的是白 ramp ⇒ 没有阶梯、没有两块平色**
⇒ **它们的 N·L 只经过 ±2% 的 tint**
⇒ **所以上表 63.3%／65.5% 不是「阴影端被画在多大范围上」，它只是「有多少法线背着光」**
⇒ **额头与中线不是同一个量的实例** ⇒ **那个合併在这两格上不成立**（kage 那一格成立）。
**而这也和一百一十八节一致**：额头的 N·L **高於**脸颊（0.9258 对 0.6232）⇒ 它本来就不该更暗。

### 三、而眉毛要先确定它在哪一族

**klara 的 `cf_O_mayuge` 只有 28.2% 低於阶梯** ⇒ **若眉毛真走阶梯，淡紫就只该出现在那 28%**
⇒ **与 B 线看到的「整条眉毛淡紫」不一致** ⇒ **两种可能**：
**①c12 的眉毛走 `KoikanoBrow`（那 9 族里唯一的眉毛）而 klara 的不是** ⇒ 那要用 c12 的数；
**②眉毛根本不走阶梯** ⇒ 那它的淡紫是另一个机制（而「整条都是」正像是「一个常数颜色」而不是「一个范围」）。
⇒ **请 B 线报 c12 那条眉毛的 shader 名**（一个字串），这一格就定了。

### 四、而颜色那一半（overlay 并排）：**式子相同、空间不同，而那解释不了 kage 的一成**

1. **式子相同，而且是「由构造相同」**：**我们跑的就是那支转录的 DXBC**（`ForgeEyeWhiteLodProgram.inl:20-28`），
   **没有第二份实作** ⇒ **分支点 0.5 两边同一个，因为是同一行碼。**
2. **而空间不同**：`KKRuntimeSharedMaterial.cpp:119` 是 **`V.Gamma = P.Gamma || P.Type==0`**，
   接着 **`V.Default = Convert(V.Default, V.Gamma)`**，而 `Convert` 是逐通道 sRGB→线性（`:115`）
   ⇒ **颜色属性（Type 0，含 `_shadowcolor` 与 `_Color`）在绑定前被线性化**
   （`_shadowcolor` 0.6298… → 0.3545…，正是我那条 spec 钉住的值）
   ⇒ **而原作那一侧是 gamma 空间的专案，shader 收到的是 authored 的 0.6298** ⇒ **协调者的第二支（gamma）。**
3. **而 `base` 是什麼**：**`_MainTex` 的取样值**，`:29` 才另外乘 `_Color` ⇒ **`base` 没有预乘 `_Color`**；
   **而两侧的 kage `_MainTex` 都是 null ⇒ 白 ⇒ `base = 1`。**
4. ⇒ **而这一步把第 2 点挡掉**：**`overlay(1, b) = 1 − 2(1−1)(1−b) = 1`，在任何空间都是 1**
   ⇒ **base 为白时阴影端与 `_shadowcolor` 无关** ⇒ **空间差解释不了那一成。**
   ⇒ **所以那一成只能在後面的项**（`:43-45` 的 `max(_LightColor0·0.6+0.4, _ambientshadowG)`，
   而 `_ambientshadowG` **在那一族没有属性列**）**或在受光端的 `_Color`**
   ⇒ **而 `_Color` 这一刀刚落（`55bcc5de4`）** ⇒ **那个 ×0.9 的读数早於它** ⇒ **请先重量，再谈一成。**

## 2026-12-11（一百一十九）ramp 结案：**同一个安装、同一个 id、同一张 `gt_ramp_01`** —— 而「id 不是身分」有一个实例

### 一、两侧读的是同一个 `system.xml`

| 侧 | 游戏根目录 | `rampId` | `rampGUID` |
|---|---|---|---|
| 参考（B 线那一跑） | `F:\Koikatsu\Koikatsu1\Koikatu` | **1** | **（没有这一行）** |
| 我这几跑的 CLI | 同上 | **1** | **（没有这一行）** |

⇒ **同一个档、同一个设定** ⇒ **协调者的第一支** ⇒ **而资产身分也印出来了**：

```
ok-extract: RAMP source id=1 guid=<none> bundle=chara/mt_ramp_00.unity3d tex=gt_ramp_01
            root=F:/Koikatsu/Koikatsu1/Koikatu
ok-extract: RAMP label=session bound=yes size=256x4 bytes=474 digest=6bbaba33bb1bc2f4 （u=0.5 的硬阶梯）
```
⇒ **原作读的也是这个安装的 `abdata/chara/mt_ramp_00.unity3d` 里的 `gt_ramp_01`**
⇒ **ramp 结案**（B 线那一侧产不出 digest，所以这一格的强度到「同设定、同资产」为止，不到「同位元」）。

### 二、而顺手撞到一个实例：**`rampId` 不是身分**

**读卡器设定的游戏根目录是 `D:/KoikatuSunshinezz`（KKS）**（`Saved/Config/WindowsEditor/GameUserSettings.ini`
的 `[OKGameRoot] Root=`，它覆写 ini），**而那个安装的 `system.xml` 是 `rampId=1` ＋ `rampGUID=Augh.MinimalShadow`**
⇒ **同一个 id 1 在两个安装里是两张不同的图**（一边 vanilla 的 `gt_ramp_01`、一边一个 zipmod 的「最小阴影」）
⇒ **所以「两边都是 rampId=1」不等於「同一张 ramp」。**
**而它不会污染这十二张 KK 卡的比较**：**KK1 的卡开不进 KKS 安装**（CLI 明讲
`klara.png is a Koikatsu 1 card`）⇒ **KK 卡的开卡一定走 KK1 那个根目录。**
⇒ **但 B 线那一侧要讲清楚一件事**：**它拍我们这一侧时读卡器用的是哪一个根目录** ——
**若将来拿 KKS 卡做同样的比较，我们这一侧会用 `Augh.MinimalShadow` 而 KKS 原作那一跑也会**，仍是同侧对同侧；
**真正要防的是「一边 KK1、一边 KKS」的跨安装比较。**
⇒ **写成规矩**：**ramp 的身分是（安装、id、GUID），不是 id。**

### 三、而这一跑有两件要照实说，都是别线的

- **整套测试有一跑红**：`catalog_textures::catalogue_resolve_tests::an_absent_archive_takes_a_vanilla_shaped_id_off_…`
  （`catalog_textures.rs:1469`）⇒ **隔离跑：拿掉我那一笔印字 EXIT=0、放回去也 EXIT=0**
  ⇒ **不是我的那一笔**；而**乾净重跑整套 767/0 绿** ⇒ **当时树上有别线正在写 `session.rs`**
  ⇒ **记成「整套跑的一次 flake，隔离与重跑都绿，归不到我的改动」，不记成「绿」。**
- **编辑器目标第一次 `LNK1104`**（`OKHGShading.dll` 被别组的编辑器锁着）⇒ **没动他们的程序，稍後重试 EDITOR=0。**

## 2026-12-11（一百一十八）法线那一读做成两端，而它一次服务两格 —— 而额头那一格的数据指反方向

### 一、仪器（`stage=` 两端，kage 的那一支多了交付端）

| 读数 | 来源端 | 交付端 |
|---|---|---|
| 脸的逐区法线 | `FACE-NORMALS … stage=as_emitted`（`extract.rs`，`OK_FACE_NORMALS=1`） | `stage=as_delivered`（`ffi.rs`，建 view 时） |
| kage 的 N·L 分布 | `NDOTL … stage=as_prepared`（`extract.rs`） | **`stage=as_delivered`（`ffi.rs`，新加）** |

**为什么要两端**：**法线在「零件做好」与「view 交出去」之间会被变换**（`rig_mesh`、`remap_part_to_body`）
⇒ **一端的读数不是另一端的断言**，而**环是从交付端画的**。
**而交付端只在 FFI 里有**（CLI 不建 view）⇒ **那一行要在读卡器的 log 里读**，B 线那一跑就有。

### 二、来源端的数（klara，KK1）

```
FACE-NORMALS part=cf_O_face stage=as_emitted space=unity up=+Y front=+Z verts=2695
             bbox=(-0.105,1.361,-0.073)..(0.105,1.570,0.085)
  region=forehead_top  verts=71  mean=(-0.0000,0.3055,0.9522) coherence=0.8570 NdotL=0.9258
  region=cheek_control verts=154 mean=( 0.0000,-0.1986,0.9801) coherence=0.7376 NdotL=0.6232
NDOTL part=cf_O_eyeline_kage stage=as_prepared normals=364 below_step=205 (56.3%)
      min=0.071 max=0.954 mean=0.547 step=0.5
```

### 三、而额头那一格：**数据指的是反方向**

**额头 0.9258 对脸颊 0.6232** ⇒ **光自上前方来 ⇒ 我们这一侧的额头是「更亮」的那一区**
⇒ **「我们的额头偏暗」不可能由这一端的法线造成**（法线说它应该更亮）。
**而脸那一族本来也不吃阶梯**：脸是 KKUTS、查的是 `_RampGx`，**那张两侧都是白**（一百一十二节）
⇒ **N·L 在脸上只经过 ±2% 的 tint** ⇒ **那一格的成因不在「明暗方向」这一族里。**
⇒ **所以额头要回头看 B 线那个读数实际量到的是什么**（贴图／叠加／ambient），**而不是继续找「谁把它变暗」。**

### 四、而 kage 的范围与颜色在硬阶梯下是两个独立的量（协调者的裁定，照记）

**环的「范围」＝ `N·L < 0.5` 的那一组法线**（由法线决定，不由亮度决定）；
**环的「颜色」＝ 那两块平色**（`_Color` 与 overlay(`_shadowcolor`)）。
⇒ **所以 `_shadowcolor` 的下扫诊断有一个预先写死的预期：颜色会动、而计数不该动**
⇒ **计数真的不动 ⇒ 范围那一格的成因是法线**（与额头同一个输入，但那一格已经由三节否证，所以这里要看交付端）。

## 2026-12-11（一百一十七）那一组是 **9 个族，不是 31 个**（而它们全是眼睛／眉毛，kage 是其中一个）

### 一、先更正一个数

**「40 对 9」是两个独立的计数，不是 40 里面分出 31**：
**40 个族宣告大写 `_ShadowColor`、9 个族宣告小写 `_shadowcolor`**，而**两者的交集是 0**（机械核过）。
**而改动的方向是**：旧的比较不分大小写 ⇒ `U.Name == TEXT("_ShadowColor")` **也打到小写的那 9 个**
⇒ 它们在无阴影预设下被洗白 ⇒ **修好之後不洗的就是那 9 个**（大写那 40 个行为不变）。

### 二、那 9 个族与它们的 shader 名

| 族 | shader 名 | 来源包 |
|---|---|---|
| `ForgeEye` | `Shader Forge/toon_eye_lod0` | KK 原版（Shader Forge） |
| `ForgeEyeWhite` | `Shader Forge/toon_eyew_lod0` | 同上 |
| **`ForgeEyeWhiteLod`** | `Shader Forge/toon_eyew_lod0` | 同上 —— **kage 走的就是这一个** |
| `KKUTSEye` | `KKUTSeye` | KKUTS |
| `KKUTSEyeWhite` | `KKUTSeyew` | KKUTS |
| `KoikanoEye` | `Koikano/main_eye` | Koikano 头 mod |
| `KoikanoEyeWhite` | `Koikano/main_eyew` | 同上 |
| `KoikanoBrow` | `Koikano/main_eyeb` | 同上（**唯一的眉毛**） |
| `XukmiEyeWhite` | `xukmi/EyeWPlus` | xukmi shader pack |

⇒ **部件面是同一小把：虹膜、眼白、kage、眉毛**，**而它跨五个 shader 包**（Forge／KKUTS／Koikano／xukmi）
⇒ **所以 B 线要量的不是「30 个没人看过的族」，而是「眼睛那一组部件，在每张卡实际落到哪个包」。**
**klara（KK1）实测**：虹膜 `cf_ohitomi_l02`／`r02` → `toon_eye_lod0`（ForgeEye），
而 manifest 里的部件名有 `hitomi`×12、`eyeline`×9、`mayuge`×3、`kage`×3、`eyew`×0。

### 三、所以那一刀的影响面讲清楚了

**先前被洗白、现在不洗的是「虹膜／眼白／kage／眉毛」这一组** ——
**kage 是其中一个（所以环出现了），而另外那几个部件没有人单独看过。**
⇒ **三支（给 B 线）**：**往原作走 ⇒ 顺手的收获**；**离开原作 ⇒ 回归，那时再谈要不要只对 kage 那一族恢复旧行为**；
**在那 12 张卡上根本不出现（Koikano／xukmi 这两包要装了头 mod 才有）⇒ 记一格「改对了而且在现有样本上无影响」。**
⇒ **而方向上要先讲明一件事**：**原作那一侧这些材质也带着 `_shadowcolor` 的宣告值**
⇒ **「不洗白」本来就是忠实的那一边** ⇒ **若量出来离开原作，要先怀疑我们对那个值的用法，而不是回去洗白。**

## 2026-12-11（一百一十六）那 27 处的影响面：**只有一个名字的行为变了**（而两族要在帳上分开）

### 一、清单（机械产生：27 个呼叫处、22 个不同字面，对照 292 个宣告为 uniform 的名字）

| 字面 | dim | 改成区分大小写後 |
|---|---|---|
| **`_ShadowColor`** | 4（颜色） | **变了 ⇒ 先前也打到 `_shadowcolor`** |
| `_Color`、`_Color2`、`_Color3`、`_LineColor`、`_LineColorG`、`_GlossColor`、`_LightColor0`、`_ambientshadowG`、`_WorldSpaceLightPos0`、`_Time`、`unity_ProbeVolumeWorldToObject`、`unity_OcclusionMaskSelector`、`unity_WorldTransformParams`、`unity_SpecCube0_HDR`、`unity_SpecCube1_HDR` | 4 | **不变（无大小写变体）** |
| `_linewidthG`、`_KanoVerShift` | 1 | 不变 |
| `_WorldSpaceCameraPos`、`unity_AmbientSky`、`__OK_OutlineWidth`、`__OK_OutlineSkinWidth` | —— | 不变（其中两个不是 layout 名，是我们自己的参数） |

⇒ **21 个字面在 292 个宣告名里没有任何只差大小写的同名** ⇒ **它们改前改後逐位元相同**
⇒ **唯一变的是 `_ShadowColor`／`_shadowcolor` 那一组**（**40 族 vs 9 族**，9 族是眼睛那一族）
⇒ **而它正是「会上色」的那一个**（dim=4，眼白家族的阴影端）
⇒ **所以 B 线要比的参数只有一个、要看的族只有 9 个** —— 其余 21 个不必比。

### 二、而那 29,491 px 不是它（协调者用祖先关系排除）

`git merge-base --is-ancestor 4b39f7e6b bc9ac4054` ⇒ **不是** ——
**`4b39f7e6b` 18:53 才存在，而那次比较的建置约 18:30** ⇒ **时间上不可能**
⇒ **那一笔留在「第一次合併的其他改动、未归因」那一栏，不要再往这个方向查。**
⇒ **而这是一条好用的排除法**：**一个提交能不能解释一个读数，先问它在那个建置里存不存在**（祖先关系／时间），
**再谈机制** —— 比起读碼便宜得多。

### 三、而两族要在帳上分开（协调者的裁定，我同意并照记）

| 族 | 意思 | 实例 |
|---|---|---|
| **拿错来源** | **我们交付的是 draw material**，所以凡是「住在它上面的东西」都被当成渲染参数用 | ①ME 颜色查不到（`cm_m_body`）②`_OutlineAdjust` 落回预设 ③`_linetexon`／`_LineMask` 被挂到渲染材质 |
| **漏一次写入** | **资料是对的、规格也在，而那一步没跑** | ④kage 的 `_Color`：`head_detail_source_spec` 早就给了 `card.skin_color`，而上色路径用 `!ln.ends_with("_kage")` 把它排除 |

⇒ **第四个实例属於第二族 ⇒ 根因（第一族）那一刀仍然不重启。**
⇒ **而第二族的影响面是全卡同向**：**`prefab_was` 在 klara 与 c04 同值**（(0.9411765, 0.8545074, 0.8304498)）
⇒ **那是头部 bundle 的属性、不是卡的** ⇒ **所以 kage 偏暖偏暗在所有用那个头 bundle 的卡上都一样**，不是某张卡的事。

### 四、而一条规矩（协调者从这一刀归纳的，照记）

**碰到一条「刻意不做」的注解时，不要绕过它，也不要照它停手** ——
**先读它给的理由，再说明那个理由在这一刀上成立或不成立**
（这一次：那条注解说 kage 不上色是因为「要连 recipe 分支与 ambient alpha 一起」，
**而这一刀只动颜色、不动贴图与 alpha** ⇒ 理由不适用）。

## 2026-12-11（一百一十五）ramp 比完了：**来源忠实、而它是一个硬阶梯** ⇒ 环的形状就是 `N·L = 0.5` 的等值线

### 一、我们这一侧的 ramp（新的常设诊断，一行）

```
ok-extract: RAMP label=session bound=yes size=256x4 bytes=474 row=2 digest=6bbaba33bb1bc2f4
  u0.0=(0,0,0) u0.1=(0,0,0) u0.2=(0,0,0) u0.3=(0,0,0) u0.4=(0,0,0)
  u0.5=(255,255,255) u0.6=(255,255,255) … u1.0=(255,255,255)
```
⇒ **它是一个在 u=0.5 的硬阶梯，没有渐层。**

**而来源是忠实的**（`material_editor.rs:389-427`）：**`UserData/config/system.xml` 的 `rampId`／`rampGUID`**
⇒ category 432 ⇒ **游戏自己设定的那一张**（有 GUID 时从那个 zipmod、否则从 vanilla abdata）
⇒ **我们读的就是游戏读的那一张** ⇒ **ramp 不是「我们绑错」**
⇒ **而协调者担心的「没绑会落到白」不成立、但方向更糟**：**`_RampG` 在那一族没有属性条目**（它是 Unity global）
⇒ **父材质对「没有宣告预设」的槽给的是 `FColor(0,0,0,0)`**（`PrepareRuntimeSharedMaterial.cpp:191` 的 else）
⇒ **若真的没绑，那一族会整片钉在阴影端** —— **而 `KKRuntimeMaterial.cpp:318` 确实逐零件绑了 `V.ramp_png`** ⇒ 没发生。
⇒ **要 B 线回报的只剩一个数**：**参考那一跑的 `rampId`／`rampGUID`**（或那张图的 digest）⇒ **同一张 ⇒ ramp 结案。**

### 二、而硬阶梯让「形状」变成一个可算的量

**那一族的着色是 `lerp(shade_end, lit_end, ramp(max(N·L,0)))`、而且只有这一条**
⇒ **ramp 是阶梯 ⇒ 没有中间值** ⇒ **画出来的形状就是 `N·L = 0.5` 在那个 mesh 上的等值线**：
**在它之上取 lit end、在它之下取 shade end，中间没有过渡。**

**而那个量读出来了**（新的常设诊断）：
```
ok-extract: NDOTL part=cf_O_eyeline_kage normals=364 below_step=205 (56.3%)
            min=0.071 max=0.954 mean=0.547 step=0.5 (the ramp's own, not a chosen threshold)
```
⇒ **环被阶梯切成两块：56.3% 走阴影端、43.7% 走受光端，界线是硬的**
⇒ **这正好是 B 线描述的「整圈都有、而上缘更硬」** ⇒ **形状的机制讲完了，而它不需要几何差。**

### 三、所以差别收敛到**两端的颜色**，而其中一端我们已经知道不同

| 端 | 式子 | 原作 | 我们 |
|---|---|---|---|
| 受光端 | `base × _Color` | **`_Color` (0.951,0.921,0.887)** | **(0.871,0.700,0.657)** |
| 阴影端 | `overlay(base, _shadowcolor)` | 淡紫 | **淡紫（`4b39f7e6b` 之後相同）** |

⇒ **同一个 mesh、同一组法线、同一张 ramp ⇒ 两块平色的「位置」两侧一样**
⇒ **所以看起来不同的只能是那两块的「颜色」** ⇒ **而唯一还不同的是 `_Color`**
⇒ **那就回到 `UpdateEyelineShadowColor` 那一次 `skinMainColor` 写入**（一百一十四节三节）
⇒ **所以协调者派给 B 线的那两个数（`prefab_color=` 与 `skinMainColor`）现在是这一格的最後一问**，不是旁证。

## 2026-12-11（一百一十四）kage 三问：**submesh 那一支死（而死因是结构性的）**、`_Color` 不是第四个实例、而形状剩一个候选

### 一、submesh：**资料说只有一个**，而 Unity 的规则让这一支不可能成立

**新栏位**（加在既有那条诊断上，开卡就有）：
```
ok-extract: eyeline shadow slot1_from=renderer renderer=[4843885811896750693] submeshes=1
            ranges=[(0, 1716, 0)] indices=1716 clone_covers=whole mesh (the only submesh)
```
⇒ **没有 submesh 1 可以限制**；
⇒ **而更强的一点在 Unity 的规则**：**材质数多於 submesh 数时，多出来的材质重画「最後一个」submesh**
（**我们自己的注解早就记着**：`head_body.rs:112`「Unity renders slot1 of rendEyelineUp on the **same last
submesh** as slot0」）⇒ **所以原作的材质 [1] 也覆盖整个 mesh** ⇒ **「原作只画 submesh 1」不成立**
⇒ **协调者第二支** ⇒ **而覆盖面不是差别的来源。**
**而边界要讲明**：**这个数字是 klara（KK1）的** —— **眼线 mesh 随卡／mod 不同**
⇒ **请 B 线在 c04 上读同一行**；**若 c04 是 2，这一支复活。**

### 二、而 alpha 也不是（读了那支程式的 alpha 链）

`ForgeEyeWhiteLodProgram.inl`：
```
:9-10  r0 = Texture0.Sample(_MainTex, uv*_MainTex_ST…)
:11-13 if (r0.w − 0.5 < 0) clip(-1)        // ← 对 _MainTex.a 的 0.5 alpha test
:32    o0.w = r0.w                          // 输出 alpha 也是 _MainTex.a
```
⇒ **两侧的 kage `_MainTex` 都是 null ⇒ 取样成白 ⇒ alpha 1 ⇒ 不裁、也不渐变**
⇒ **覆盖面与 alpha 两侧相同** ⇒ **形状差只剩「同一支程式里唯一随位置变的项」：`N·L` 查 `_RampG`**
（`:33-42`，而那一族的着色**只**走这一条）⇒ **而 `_RampG` 是 session 层的贴图**（`clothes_texture.rs:669/691`：
`CaptureRuntimeMaterials` 里第一个 `Add` 胜出）⇒ **它不是白、而且两侧都该是游戏的那张**
⇒ **所以下一个要比的是「那个环上各处的法线」**，而那正好是我新仪器量的东西（一百一十三节），**只是要换到眼线那个零件上。**

### 三、`_Color`：**不是第四个实例，根因的出生条件不触发**

**`slot1_from=renderer`** ⇒ **我们拿的就是 renderer 的材质 [1]、就是原作那一张**
⇒ **不是 draw material** ⇒ **「我们交付 draw material」那一格没有第四个实例。**
**而那个值的差有一个机制候选，它也在我们自己的注解里**：
**`materials[1] = EyelineShadowTex × skinMainColor`**（`extract.rs:1912`，`ChaControl.cs:4046/4073`）、
而 **`UpdateEyelineShadowColor` 只在 `2 > materials.Length` 时提早返回**（`head_body.rs:462`，KK `:4140`／KKS `:4065-4073`）
⇒ **这个 renderer 有 slot 1 ⇒ 原作那一侧「会」写 `skinMainColor`**
⇒ **而原作读到的 (0.951,0.921,0.887) 比 c04 的肤色 (0.957,0.732,0.617) 淡得多**
⇒ **所以要分辨的是「原作写进去的是什么」与「我们交付的是材质的 authored 值还是写过的值」**
⇒ **而这两个数我们本来就印**（`head_body.rs:467` 的 `prefab_color=` ＝ 材质 authored 的 `_Color`，
与那一行的 `skinMainColor`）⇒ **请 B 线在 c04 上报这两个数**：
**ours ＝ authored ⇒ 我们少做那一次写入（成因有名字）；ours ＝ skinMainColor ⇒ 那原作写的不是它，要回头读 KKS 那一段。**

## 2026-12-11（一百一十三）逐区法线读完了：**额头的 N·L 比脸颊「高」** ⇒ 那一支不只不成立，方向是反的

### 一、读数（`OK_FACE_NORMALS=1`，klara 的 `cf_O_face`，as_emitted，unity 空间 +Y 上 +Z 前）

| 区 | 顶点 | 平均法线 | coherence | **N·L** |
|---|---|---|---|---|
| **forehead_top** | 71 | (−0.0000, **+0.3055**, 0.9522) | 0.857 | **0.9258** |
| **cheek_control** | 154 | (0.0000, **−0.1986**, 0.9801) | 0.738 | **0.6232** |

（bbox (−0.105, 1.361, −0.073)..(0.105, 1.570, 0.085)，全脸 2695 顶点。）

⇒ **额头是「上前方」、而光也是上前方 (0, 0.6428, 0.7660)** ⇒ **额头更朝光**
⇒ **若 N·L 驱动着色，额头该比脸颊「亮」0.9258/0.6232 ≈ 1.49 倍**
⇒ **而实测额头比脸颊暗 25 阶** ⇒ **方向相反** ⇒ **协调者第三支（「N·L 与脸颊接近 ⇒ 不是 N·L 来的」）成立，而且更强：不是接近，是高。**
⇒ **而我自己先前那句「朝上变暗在正确实作里也会发生」在这张脸上不适用** ——
**因为那个「朝上」的区在这个网格上是朝上「前」，不是朝上**（脸颊才是略朝下的那一个）。

### 二、所以下一步是协调者第三支指的那一族

**B 线量过原作是关的**：`_RimLight` 0、`_HighColor_Power` 0、`_Tweak_*` 0。
**而我们这一侧那一族是开着的**（既有诊断，每张卡都印）：
```
ok-extract: face material=cf_m_face_00 shader=Shader Forge/main_skin rimV=Some(0.4) rimPower=Some(0.1) faceNormal=None shadowColor=Some([1.0, 0.8963008, 0.836, 1.0])
```
⇒ **而要讲清楚边界**：**klara 是 KK1 的 `Shader Forge/main_skin`，不是 c12 的 KKUTS**
⇒ **这只说明「那条诊断印得出来」，不说明 c12 的值** ⇒ **请 B 线在 c12 上读同一行。**

### 三、仪器

`material_editor.rs` 的 `report_face_normal_regions(part, stage, positions, normals)`：
**逐区**（区界从零件自己的 bbox 来，换一个头的尺度仍成立）、**印平均方向＋coherence（1.0 ＝ 该区自洽）＋N·L＋顶点数**，
**而不是一个全脸 spread**（`PART-NORMALS` 的 175.7° 是脸自己的曲率，对逐区没有分辨力）。
**两端都接了**：`extract.rs` 的 face/emit（`as_emitted`）与 `ffi.rs` 的 `OkMeshView`（`as_delivered`）
⇒ **「我们有没有把法线变换错」不必拍照就能答**（读卡器那一端要 B 线跑，本机 CLI 不建 view）。
**两个防护**：**法线数与顶点数不符时印 `MISMATCH (no region read)` 并放弃**（否则会把 i 的位置配到别人的法线），
**而空的区印「region empty …, so this is not a reading about normals」**（一个空读数不能被当成「那里没有倾斜」）。

## 2026-12-11（一百一十二）**ramp 正式结案 —— 而是从原作 shader 自己的属性表读的**（顺带验了四个预设与一个 1.5）

### 一、读法（这一笔的价值在来源，不在数字）

**协调者点出的限制是对的**：先前我说「原作 null ＝ 白」用的是**我们自己绑定表抄来的预设**
⇒ **那不能回答「那支 shader 自己宣告什么」**。
⇒ **而读得到**：`Tools/generate_runtime_kkuts.lua` 那一族产生器就是从
**`m_ParsedForm.m_PropInfo.m_Props`** 转录的 ⇒ 用同一条路（`ok.kit.call{"zip-member"}` ＋ `cg.shader_tree`）
读**安装的 KKUTS zipmod**（`D:/KoikatuSunshinezz/mods/.../[Pizdatyi] KKUTS 2.5.1B.zipmod`，`abdata/chara/kkuts.unity3d`，
shader `KKUTS`，**160 个属性**）。

### 二、读到的（原作 shader 的宣告，不是我们的转录）

| 属性 | type | 原作宣告的预设 | 对照我们的转录 |
|---|---|---|---|
| **`_RampGx`** | 4（贴图） | **`white`** | **相同** ⇒ **ramp 结案** |
| `_Outline_Sampler` | 4 | `white` | 相同 |
| `_BakedNormal` | 4 | `white` | 相同 |
| `_DetailMask` | 4 | **`black`** | 相同 |
| `_LineMask` | 4 | **`black`** | 相同 |
| `_MainTex` | 4 | `white` | 相同（**一百零八节那一句的来源侧证据**） |
| **`_linetexon`** | 2 | **1.0** | 相同 ⇒ **「不写 ＝ 开」是原作自己宣告的** |
| **`_OutlineAdjust`** | 3（范围） | **3.0（0..6）** | **相同** |

⇒ **ramp 那一格正式关掉**：**两侧的宣告预设都是白、而两侧的材质都没绑** ⇒ **它是恒等的常数**
⇒ **不可能造成「随法线朝上而变灰」** ⇒ **额头那一格的输入只剩法线**（程式、ramp、光向都已量成两侧相同）。
⇒ **而这一句要写上**：**「剩下法线」是逼出来的，不是挑出来的。**

### 三、而它顺手改进了 `_OutlineAdjust` 那一笔的说法

**一百零三节我说「我们落回宣告预设 3.0、原作材质是 1.5 ⇒ 我们宽 2 倍」** ——
**现在知道 3.0 不是我们转错，而是那支 shader 自己的预设** ⇒ **所以 1.5 是原作在「材质上」写的值**
⇒ **缺陷的形状更精确了**：**不是「预设不同」，是「原作材质写了一个值、而我们没有把它送过去」**
（而为什么没送：**我们交付的是 draw material**，那一格的根因）。
⇒ **而这也是一条规矩的实例**：**一个预设不能从我们的转录反推，要读那支 shader 自己的来源** ——
**而这一次读完，我们的转录在这 8 个属性上一字不差**（**所以此前那几节的预设论述不必撤回**）。

## 2026-12-11（一百一十一）三件答完：`:415` 坐实（反面臂）、`_linetexon` 的 C++ 无罪（两臂）、而开阴影有一条不改 ini 的路

### 一、`:415` 的 authored vs delivered：**坐实，而且是用反面臂**

| | 值 |
|---|---|
| **authored**（宣告预设，没有任何规则时它就是这个） | **淡紫**（线性 0.354473／0.367664／0.517860 ＝ sRGB 0.62982／0.64033／0.74700） |
| **delivered（旧行为）** | **白 (1,1,1)** |
| **delivered（改成区分大小写後）** | **淡紫** |

**反面臂怎么做的**：把 `OKNameIs` 的 `FString` overload 临时改回 `ESearchCase::IgnoreCase`（**等价於旧的 `==`，而且一行就改到全部 27 处**）⇒ 重建 ⇒ `OpenKoikatsu.Runtime.ShadowColor.NameCase`
**红，并印出 `keeps its lilac, got 1.0000,1.0000,1.0000`** ⇒ **白只能来自那一行** ⇒ **`:415` 就是写它的人**
（而 B 线在实机读到的 (1,1,1,1) 与这个数字一致）。还原後重建 **EDITOR=0**（dll 19:07:27）。
⇒ **而这同时答了「authored 有没有被印出来」**：**不必印** —— **宣告预设就是 authored，而它在层里读得到。**

### 二、开阴影不必改 `ini`（给 B 线那条验收腿）

`KKRuntimeDisplayProfile.cpp:13-15`：
```cpp
bool OKCharacterDisplayShadowsEnabled(){
 bool Enabled=true;if(GConfig)GConfig->GetBool(TEXT("OpenKoikatsu.CharacterDisplay"),TEXT("EnableShadows"),Enabled,GGameIni);return Enabled;
}
```
⇒ **它每次呼叫都重读 `GConfig`、没有 cache** ⇒ **UE 的命令列 ini 覆写就够**：
```
-ini:Game:[OpenKoikatsu.CharacterDisplay]:EnableShadows=True
```
⇒ **磁碟上的 `DefaultGame.ini` 一个字都不动，产品预设不变** ⇒ **那条腿回到 B 线手上。**

### 三、`_linetexon`：**C++ 的 binding 无罪（两臂都测了）**，而链上每一步都该是 0

**新守门**：`KKRuntimeLineTexOn.spec.cpp` / `OpenKoikatsu.Runtime.LineTexOn.Delivery` ——
**直接喂一个带 `_LineTexOn=0` 的零件进 binding** ⇒ **`_linetexon` 绑成 0（Success）**；
**对照臂送 1 ⇒ 绑成 1**（所以这支测试有分辨力，不是「预设刚好一致」）。
**而链上每一段都读过了**：

| 步 | 行 | 值 |
|---|---|---|
| extract 写 | `extract.rs:950` | **0**（印 `stage=as_written_here`） |
| 零件取 | `session.rs:1318` `mesh.mat.float("_linetexon").unwrap_or(1.0)` | 该是 0（`:1160` 的 emit 在 `:744` 那个 block 内，缩排 8 ⇒ **同一个 `mesh`**） |
| view 取 | `session.rs:5021` `line_tex_on: p.line_tex_on` | 零件的值 |
| 送进 C++ | `KKRuntimeMaterial.cpp:257` `Scalar(TEXT("_LineTexOn"),V.line_tex_on)` | 进 `P.Values` |
| binding | `KKRuntimeSharedMaterial.cpp:446` | **照送（上面那支测试证的）** |

**而那条 skin 路径（`KKPreviewActor.cpp:6889-6924` 的 `SkinScalar(TEXT("_LineTexOn"),…)`）不是正常路径**：
`:6886-6887` 只在 `WITH_EDITOR` **且没有 cooked 共用父材质**时跑，注解自己写着
「**a part on a shared parent draws with that instance; no skin graph of its own**」。
**而本机 CLI 两张卡都没有 `late float write` 那一行** ⇒ **新鲜抽取时没有人覆写我的 0。**

⇒ **所以剩下的候选是「那一次开卡读的不是新鲜抽取的值」** —— **OK 卡会重放录好的答案**
（AGENTS.md 那一条：**程式修好了、录着旧答案**）⇒ **在修之前转的卡，录的 `line_tex_on` 还是 1。**
⇒ **而为此加了一个常设诊断**（`ffi.rs`，`OkMeshView` 建立处，身体与头一律印）：
```
ok-extract: line pass delivered role=body part=o_body_a line_tex_on=0.000 stage=as_delivered
```
⇒ **它印的是跨 ABI 的那个数字** ⇒ **它与 `as_written_here` 那一行一比，就知道是「值没算对」还是「值被重放盖掉」**
⇒ **请 B 线在下一次开卡时一起 grep 这两行。**

### 四、而 kage 的 `_Color`：**诊断已经在印了，不必新加**

`head_body.rs:127-128` 每次开卡都印：
```
ok-extract: eyeline shadow slot1_from=renderer|named-fallback renderer=[...]
```
⇒ **`named-fallback` 代表我们没拿到 renderer 的 slot 1、而是按名字找了 `cf_m_eyeline_kage`**
⇒ **那两张材质的 authored `_Color` 不同是理所当然的** ⇒ **请 B 线报那个字** ——
**`renderer` ⇒ 来源对、差别在别处；`named-fallback` ⇒ 来源就不是同一张材质，那是成因。**
（而协调者已排除「拿到肤色」那一支：c04 的身体／脸是 (0.957,0.732,0.617)，与我们的 (0.871,0.700,0.657) 不同。）

## 2026-12-11（一百一十）那个比较改成区分大小写了 —— **而影响面不只 kage：是眼睛那一族 9 个**

### 一、影响面（量出来的，不是估的）

| | `_ShadowColor`（大写 C） | `_shadowcolor` |
|---|---|---|
| **以 uniform 宣告**（会进 binding、会被那条规则碰到） | **40 族** | **9 族** |
| 只在 property 清单（宣告预设，不进 binding） | 44 − 40 = **4 族**（**`ForgeSkin` 是其中之一**） | 10 − 9 = 1 族 |

**而那 9 族正好是眼睛那一族**：`ForgeEye`、`ForgeEyeWhite`、`ForgeEyeWhiteLod`、`KKUTSEye`、`KKUTSEyeWhite`、
`KoikanoBrow`、`KoikanoEye`、`KoikanoEyeWhite`、`XukmiEyeWhite`
⇒ **所以这一刀改的不只是 kage 那个环**：**每张卡的眼白、眼睛、眉毛的阴影端，在无阴影（我们的预设）下
原本都被洗成白，现在会用各自的 `_shadowcolor`**
⇒ **这要请 B 线连眼睛一起重拍，不能只看 kage。**
**而没有任何一族同时以 uniform 宣告两种拼法**（量过）⇒ **不会在 `FName` 键的 binding 里塌成一格 ⇒ 这一刀是够的。**
**而「只在 property」那 4 族（含 `ForgeSkin`）两种情况下都没被影响** —— 它们的 `_ShadowColor` 根本不进 binding。

### 二、改了什么

`KKRuntimeSharedMaterial.cpp`：新增 `OKNameIs`（`FString` 与 **`FName`** 两个 overload，都用
`ESearchCase::CaseSensitive`），**把该档 27 处 `U.Name==TEXT(...)`／`V.Key==TEXT(...)` 全部换掉**。
**两种键都要**：layout 的名字是 `FString`，而 binding 的 map 是 **`FName` 键 —— 而 `FName` 的比较同样不分大小写**。
**改之前验过安全**：**那 22 个不同字面每一个都有「完全同拼法」的宣告**（或根本不是 layout 名）
⇒ **没有任何一处匹配是靠大小写不敏感才成立的** ⇒ **唯一会改变结果的就是 `_ShadowColor` 那一组。**

### 三、守门：一支**测行为**的自动化测试（而它抓到我两个错）

`KKRuntimeShadowColorCase.spec.cpp` / `OpenKoikatsu.Runtime.ShadowColor.NameCase`：
**在 `EnableShadows=false` 下真的跑一次 binding** —— `toon_eyew_lod0` 必须保住它的淡紫、而 `main_hair`
的 `_ShadowColor` 必须仍然被洗成白；外加「两种拼法必须分属不同族」与「眼白那族宣告的是小写」。
**跑的结果：`Result={Success}`**（而 spec 改动 18:49:46 → `UnrealEditor-KKRuntimePose.dll` 18:50:53 →
测试 18:51:09 ⇒ **它跑的是新碼**）。
**而它第一次与第二次跑都抓到我自己的错**：
1. **我用 sRGB 的数字去断言一个线性空间的值**（层给出的是 (0.354473, 0.367664, 0.517860)，sRGB 回去才是
   0.62982／0.64033／0.74700）⇒ **又是「同一个色彩空间」那一面**；
2. **我拿 `ForgeSkin` 当对照** —— 而它的 `_ShadowColor` 只在 property 清单里、**从来不进 binding**
   ⇒ 对照臂读到空值 ⇒ **改用 `ForgeHair`（而它要 `Unlit` 才解得出 recipe）。**

### 四、**而我的量测工具自己踩了同一个坑三次**（要记）

| 次 | 工具 | 症状 |
|---|---|---|
| 1 | PowerShell 的 `-ne` | `"_shadowcolor" -ne "_ShadowColor"` 是 **false** ⇒ 那一对被我自己滤掉，第一次扫出「0 个碰撞」 |
| 2 | PowerShell 的 hashtable | **键不分大小写** ⇒ 三种拼法共用一个桶，`Keys` 里只有一种 |
| 3 | `Group-Object` | 同样不分大小写 ⇒ `ForgeEye/_shadowcolor` 被归到 `_ShadowColor` 组 |

⇒ **规矩**：**量一个「大小写造成的 bug」时，量测工具本身可能带着同一个 bug**
⇒ **先用一个已知答案的最小例子验工具**（我若先问「`_shadowcolor` 与 `_ShadowColor` 在我的工具里相等吗」，
三次都会当场发现）⇒ **这是「仪器的覆盖范围要自己断言」那一条的新面。**

### 五、而第二个表面没动（C024 那一笔不在这一刀里）

**`P.Values` 是 `TMap<FString,FVector4f>`、binding 是 `TMap<FName,...>`，两者的查找都不分大小写**
⇒ **「卡的 `_shadowcolor` 被一个 `_ShadowColor` 的查找找到」那一半仍在**（该档 `:320-321/:338` 记的
C024 近黑头发就是它）⇒ **我这一刀修的是「规则打到谁」，不是「查找找到谁」** ⇒ **两者是同一个成因的两个表面。**

## 2026-12-11（一百零九）(b)：**我们吃 `_shadowcolor`，而预设就是那个淡紫** —— 而无阴影那条路用大小写不敏感的比较把它洗白

### 一、混法（`ForgeEyeWhiteLodProgram.inl:20-45`，逐行）

```
:20-28   r1 = overlay(base, cb0[5])        // cb0[5] = _shadowcolor（offset 80）
                                           // :22-23 2ab、:24-26 1−2(1−a)(1−b)、:27 以 b>0.5 选边
                                           // ⇒ 它是 OVERLAY，不是 lerp
:29      r2 = base × cb0[4]                // cb0[4] = _Color（offset 64）⇒ 受光端
:33-39   N·L（v3 法线 · cb1[0] 光向）
:40-41   N·L → U → Texture1 取样            // cb0[7] = _RampG_ST ⇒ 与 KKUTS 同一个机制
:31/:42  r0 = lerp(r1, r2, ramp)           // ⇒ 两端之间按光照混合
:43-45   × max(_LightColor0*0.6+0.4, _ambientshadowG)
```
⇒ **所以协调者问的那一句成立，而要更精确**：**`_Color` 是受光端，`_shadowcolor` 以 overlay 混进 base 成为阴影端，
两端由 N·L 查 ramp 混合。**

### 二、而那个淡紫**本来就在我们这一侧**

**`ForgeEyeWhiteLodBindings.inl:19`**：`_shadowcolor` 的**宣告预设** ＝
**(0.62982350587844849, 0.64032888412475586, 0.74699997901916504, 1.0)**
⇒ **与 B 线在原作 kage 上量到的 (0.630, 0.640, 0.747) 一字不差**
⇒ **那个淡紫是 shader 自己的预设，原作的卡根本没有写它** ⇒ **我们这一侧也不缺它。**

### 三、**而无阴影那条路会把它洗成白，而机制是大小写**

```cpp
:415  if(!Scene.EnableShadows && U.Name==TEXT("_ShadowColor")) V=FLinearColor::White;
```
⇒ **UE 的 `FString::operator==` 是大小写不敏感的** ⇒ **`_shadowcolor` 与 `_ShadowColor` 在这一行相等**
⇒ **我们预设无阴影 ⇒ kage 的 `_shadowcolor` 被设成白 ⇒ 画出来会是白环，不是淡紫环。**
⇒ **而这不是那一行的意图**：`:389-390` 的注解讲的是**皮肤／头发**那一族
（「their self-shadow is removed with `_ShadowColor`」）⇒ **它打到眼白那一族是大小写带来的附带伤害**；
⇒ **而这个风险这个档自己记过**：**`:320-321`「FString's default case-insensitive map bound it as
`_ShadowColor`（C024's near-black hair）」** ⇒ **同一个名字、同一个坑，第二次。**

### 四、所以结论分两层（照协调者的要求）

| | 事实 | 是不是缺陷 |
|---|---|---|
| **(a)** | **没绑 `_MainTex` ⇒ 取样成不透明白**（一百零八节）⇒ **语义是对的** | **不是缺陷** —— 而缺陷是 `extract.rs:1929` 那个 `texture_png.is_some()` 闸把零件整个删掉 |
| **(b)** | **我们吃 `_shadowcolor`、混法是 overlay＋N·L ramp、预设就是那个淡紫**；**而 `:415` 在无阴影下把它洗白，因为比较不分大小写** | **由协调者裁**（「无阴影」那条排除项涵不涵盖它）；**而「那一行打到别族」是一个独立的、可命名的形状** |

### 五、而这给 B 线那个预览一个可否证的预测

**它把 `_shadowcolor` 设成原作那个值、在无阴影下拍** ⇒ **照这一读，`:415` 会把它洗白 ⇒ 应该看到白环**
⇒ **若它看到淡紫环，那我这一读（大小写相等）就是错的** ⇒ **两种结果都有意义。**

## 2026-12-11（一百零八）kage：**不是「取样成透明」，是那个零件从来没被产生** —— 一个 `is_some()` 闸

### 一、先把「没有 `_MainTex` 时取样成什么」答掉：**白，而且不透明**

| 步 | 行 |
|---|---|
| cooked 父材质为每个贴图槽建一张预设 | `PrepareRuntimeSharedMaterial.cpp:184-192` —— `Slot.Default` 是宣告里的字串，**`"white"` ⇒ `FColor::White`（alpha 255）** |
| 执行期**只验证**父材质对每个槽都有预设（没有就 `Fail`） | `KKRuntimeSharedMaterial.cpp:491` |
| **而 MID 只设零件实际提供的那些槽** | `:494` |

⇒ **一个零件没提供 `_MainTex` ⇒ 那个参数留在父材质的 `T_white` ⇒ 取样成不透明白**
⇒ **与 Unity 的「null ⇒ 白」一致** ⇒ **三支里的第一支（我们实作成透明）不成立。**

### 二、而那就出现一个矛盾，矛盾指出了真正的成因

**若 `_MainTex` 真的没绑，`OK_HEAD_DETAIL_TAKEN_OFF=1`（把贴图强制成不透明白）就不可能改变结果**
—— **而 264-151／152 量到它一开就画出环** ⇒ **所以「画不画」不在取样那一层。**

**`extract.rs:1929`**：
```rust
if let Some(kage) = kage.filter(|kage| kage.texture_png.is_some()) {
```
⇒ **kage 只有在「它有贴图」时才会被 emit 成一个零件**；
**而 `head_body.rs:114-115` 正是刻意把它清掉的那一步**（`shadow.texture_png = None`，为了对上原作的 null）
⇒ **两件事合起来：我们把 kage 整个零件删掉了** ⇒ **「什么都不画」不是取样的结果，是那个零件不存在。**
⇒ **这是协调者三支里的第三支**：**那条路上根本不是「取样」，而是「有没有这张贴图就决定画不画」。**
⇒ **而这也解释那个旗标**：它让贴图变成 `Some` ⇒ **闸过了 ⇒ 零件被 emit ⇒ 环出现。**

### 三、修法与预测

**修法**：**让 kage 在没有贴图时也被 emit**（父材质的 `T_white` 已经提供 Unity 的 null⇒白语义，第一节证过）。
**预测**：**我们会画出一个接近白／肤色的环** —— **那正是他们在那个旗标下看到的**
⇒ **这一修只会得到白环，不会得到淡紫环** ⇒ **颜色是另一格**（协调者已派 B 线读 `_Color`）。
**而风险要先讲**：`:1930-1934` 那段注解记着 **kks_Saria** 的教训 ——
**kage 的 blend／shader 家族与 stroke 不同**，取错会让整个零件被拒（`Unsupported shared material family`）
⇒ **所以放宽这个闸要保留「用 kage 自己的 blend」那一行**，并且**在没有贴图时也要能解出它的家族**
⇒ **我建议的形状**：**闸改成「有材质就 emit」而不是「有贴图才 emit」**，而验收要有一张 **没有 slot 1 的卡**
（那种卡本来就不该有 kage）来确认我们没有多产生一个零件。

## 2026-12-11（一百零七）受光半边：**两侧是同一支程式** ⇒ 那个假设在碼这一层就死了，而差只能在输入

### 一、先排除「UE 替我们多打了一次光」

**`LitOnly` 是另一组父材质**，只在带 `-LitOnly` 跑 `PrepareRuntimeSharedMaterial` 时产生（`:155`、`:198`、`:202`），
**而它是唯一会把结果接到 `BaseColor` 让 UE 重打光的那一支**（`:301`）。
⇒ **而执行期全树一笔 `_LitOnly` 都没有**（在 `Plugins/`、`Source/` 里 grep 0 命中）
⇒ **读卡器从不绑那一组** ⇒ **我们走的是 `EmissiveColor`（`:311`）、UE 不重打光**
⇒ **UE 这一侧没有多乘 N·L。**

### 二、而我们的受光半边**就是**原作那支（转录）

**cooked 的父材质里那段程式是 `OKRuntimeSharedMaterialProgram(Recipe)`**（八十九节：`:275`／`:300`）
⇒ **我们与原作跑的是同一段 DXBC** ⇒ **「我们乘了 N·L 而原作是平的」在碼这一层不可能成立**
⇒ **三支里的第二支：两侧一样** ⇒ **所以差只能在那支程式的输入** ⇒ **下一步确实要印法线**（协调者的第二支）。
⇒ **而我可以指名要印哪一个**：`:189` 的 `r8.xyz` —— **那是进 dot 的法线**，在我们这条路上由
**网格法线 ＋ 法线贴图**合成 ⇒ **要逐区印（额头／头顶 vs 脸颊当对照），来源与交付两端**
（`PART-NORMALS` 先前只报整张脸的 spread，**从来没有逐区看过** —— 这一点协调者说对了）。

### 三、而顺手读到 N·L 在那支程式里**怎么**被用（两件，都是新的）

```
:186-188  L = normalize(cb2[0])            // _WorldSpaceLightPos0
:189      r4.w = dot(L, r8.xyz)            // ← N·L
:191      r2.w = max(N·L, 0)
:192      r8.xy = mad(r2.ww, cb0[63].xy, cb0[63].zw)   // cb0[63] = _RampGx_ST
:195      r8 = Texture24.Sample(Sampler13, r8.xy)      // Texture24 = _RampGx
:196      r2.w = r3.w * r8.x
:193-194  r9 = mad(max(N·L,0)+0.5, (0.15,0.2,0.3), (0.85,0.8,0.7))  // 一个随 N·L 的淡色项
```
⇒ **「朝上变暗」在原作里是实作成「用 N·L 当 U 去查一张 ramp」**，不是乘法
⇒ **而 `:193-194` 那个淡色项在 N·L 0.766 与 0.643 之间只差约 2%** ⇒ **它解释不了 −31。**

### 四、**而我早先记成「漏接、先不修」的那一笔，可以撤回一半**

**Texture24 ＝ `_RampGx`（`KKUTSBindings.inl:171`），宣告预设 "white"（`:327`）**；
**而我们是会带这个槽的**（`lib.rs:284-290` 的 `KKUTS_EXTRA_TEXTURE_SLOTS` 列了 `_RampGx`）
⇒ **带不带取决於来源材质有没有** ⇒ **而 B 线的 `--tex-props` 读到原作那张是 null**
⇒ **两侧都是 null ⇒ 两侧都取样成白 ⇒ ramp 在两侧都贡献 1.0**
⇒ **所以 ①额头的差不可能来自 ramp；②而我先前记的「`SetDisplayRamp` 筛 `_RampG`、KKUTS 宣告 `_RampGx`」
那个漏接，只影响「把游戏的 ramp 当成一种显示风格」那个功能，不影响忠实重现一张 `_RampGx` 为 null 的卡**
⇒ **那一笔从「缺陷待修」降成「功能限制」。**

### 五、而协调者那句提醒我照抄进这一格

**「朝上变暗」本身在正确实作里也会发生**（N·L 0.643 ＜ 0.766）
⇒ **这一格的问题从来不是「有没有变暗」，是「变暗多少」**（我们 −31、原作 −6）
⇒ **防止下一个人把「朝上变暗」本身当成缺陷。**

## 2026-12-11（一百零六）范围核过了：**落点是「身体那一条路」，脸没被碰** —— 而那 24 笔必须留着

### 一、怎么核的（不是看函式名字，是看作用域）

`mat.floats.insert("_linetexon", …)` 在 **`extract.rs:950`**，缩排 16；
而 **`:744` 是 `if let Some(mesh) = body_mesh.as_mut() {`**，缩排 4；
**`:745`–`:960` 之间没有任何一行回到缩排 ≤ 4** ⇒ **那一句在身体那个 block 之内**
⇒ **改的只有身体的材质，脸的 KKUTS 材质没被碰**（它保留自己的 `_linetexon`，而它必须保留：
**脸是唯一既带这个参数、又真的画出东西的非身体部件 —— c12 头部 24 笔**）。
⇒ **而这个边界现在钉在呼叫点的注解里**，连同「ForgeHair／ForgeOpaque 根本不宣告这个参数」与
「非身体部件修前就只有 0–2 px 的闪烁」——**让下一个人不会把这一刀推广成「KKUTS 这个家族」。**

### 二、而男性身体的手：这笔缺陷的可见度不只锁骨

**c12（男性身体含手）修前 1,157 px，而 c01 是 136** ⇒ **而那张 `_LineMask` 的内容本来就有「手指／指甲」那几笔**
（六十九节量到的）⇒ **我们在男性身体的手上也画了原作不画的线** ⇒ **两边对得上，而这解释了 8 倍的差。**

### 三、一个计数的陷阱（协调者记的，我这边也记）

**先前「`_linetexon` set on 40 slots」那句数的是槽、不是参数** ⇒ **「设在 N 个地方」的回报要先问它数的是什么**
⇒ **与今天那条「一个极值要配上它的分布」同族：一个数字要配上它的单位与母体才算读数。**

### 四、而这一轮踩到一次归属

`cargo check --no-default-features` 一度 **NODEF=101**，而**三个 error 全在 `acc_parent_ext.rs:895`**
（另一条线未提交、正在改的档 —— 我去读它时它已经变成 705 行），**我的两个档一个 error 都没有**；
**重跑即 NODEF=0**。
⇒ **记一句**：**共用工作树里一个失败的守门，第一件事是看它的落点属於谁** ——
**而「我的改动没出现在错误清单里」比「重跑过了」是更强的证据**（重跑可能只是对方刚好存了档）。

## 2026-12-11（一百零五）阶段一落了：**身体的渲染材质上 `_linetexon` 是 0，不跟着卡走**

### 一、一个要先讲明的陷阱：**「不写」不等於 0**

**`_linetexon` 的宣告预设是 1**（`KKUTSBindings.inl:310`）⇒ **不写那个键 ⇒ 线项仍然开**
⇒ **所以忠实的最小改法是「写 0」，不是「不写」**（原作那侧之所以不画，是因为它的渲染材质上
**遮罩是 null**，旗标多少都无所谓）。
⇒ **这一句值得记**：**「照原作不供」与「达成原作的行为」在有宣告预设的键上是两件事。**

### 二、改了什么

`material_editor.rs` 新增 `body_render_line_pass_flag(_card_draw_add_line) -> 0.0`，
`extract.rs:927` 改用它 ⇒ **身体的渲染材质上 `_linetexon` 恒为 0**；**贴图没动、其他部件没动**
（不碰 `extract.rs:629-630` 那条复制路径）。
**而那支函式的注解写明它是第三个实例**，以及根因为什么被刻意搁置（协调者的裁定与两条出生条件）。

**守门**：`the_renderers_body_line_pass_is_off_whatever_the_card_asks` ——
**卡的两个值都断言 0**（只测 `true` 那一侧的话，旧的 `if draw {1}` 也会过），
外加「它必须是一个真的 0、可以被 caller 写进去」。**反面臂**：把它改回跟着卡走 ⇒ **红（REVERSE=101）。**

**实测**（`klara`，而那张卡要求画线）：
```
ok-extract: body line pass _linetexon=0 stage=as_written_here (card.body_draw_add_line=true)
```
⇒ **那一行把「卡要什么」与「材质拿到什么」并列印出来** ⇒ 可以直接复核这一改。

### 三、而落点不是赌的

**B 线先前的 A/B 已经量过**：旗标 0 ⇒ 锁骨 **−23.7 → −11.1**（原作 −10.6）、**中线与中央躯干不动**
⇒ **这一次是「照已知的落点去落」** ⇒ **而协调者钉的三条验收由 B 线跑**
（身体 `lt0` 对 plain ＝ 0 笔、锁骨停在 ≈−11、其他部件的 line 项不受影响 —— **而第三条要拍躯干以外**）。

### 四、阶段二要先量的那条路

`extract.rs:629-630` 把 `base.line_mask_png` **复制给其他 mesh** ⇒ **要先量「哪些 mesh 拿到它、它们的
`_linetexon` 是多少」** ⇒ **若别的部件靠它画线就不能动** ⇒ 量完再决定要不要连 `_LineMask` 也不写。

## 2026-12-11（一百零四）锁骨：**贴图是对的、旗标是对的，而两者都挂错了阶段** —— 同一个根因的第三个实例

### 一、那张 `Texture2D_40` 是什么（我量过）

**是游戏自己的 `_LineMask`**：1024×1024、**bytes=31985**、digest `61f7a824d2a59779`；
**G 通道 2949 个 texel >16，R 与 B 全空**；**内容是锁骨 V、手指／指甲、两个点（一个在肚臍）、一排下弧**
（六十九节）⇒ **与 B 线量到「我们多画的那一组」逐项吻合**（锁骨 V ＋ 两肩一笔 ＋ 肚臍一点）
⇒ **不是「别的用途的贴图被接到这个槽」** ⇒ **三支里的第一支不成立。**

### 二、我们从哪两条路拿到它，而旗标从哪来

| 来源 | 行 |
|---|---|
| **draw material 的 `_LineMask` 槽** | `extract.rs:760-762` |
| **category 420（`mt_body_detail`）的 `LineMask` key** | `extract.rs:953-956` |
| **`_linetexon` ＝ `card.body_draw_add_line`，写在交付（渲染）材质上** | **`extract.rs:927/950`** |

### 三、而原作把这**同两样**放在 create 材质上

| | `_LineMask` | `_linetexon` |
|---|---|---|
| **原作** | **`matDraw`**（`ChaControl.cs:4893`） | **`matDraw`**（`ChaControl.cs:4877`，同样读 `body.drawAddLine`） |
| **我们** | **交付的渲染材质** | **交付的渲染材质**（`extract.rs:950`） |

⇒ **所以原作的渲染材质上 `_LineMask` 是 null、`_linetexon` 动 0 个像素 —— 那是「本来就不该在那里」的结果，不是它关掉了什么**
⇒ **而我们把合成那一步的输入与旗标，整组挂到了渲染那一步** ⇒ **我们画了原作在这一步不画的线。**
⇒ **这是八十八节那个根因的第三个实例**（第一是 ME 颜色查不到、第二是 `_OutlineAdjust` 落回预设）
⇒ **一句话**：**我们交付的是 draw material，所以凡是「住在 draw material 上的东西」都被当成渲染参数用了。**

### 四、修法与它的验收（而我这一刀没落，理由在最後）

**最小且忠实的改法**：**身体的渲染材质不要带 `_linetexon`／`_LineMask`**
（照原作：那两样属於合成）⇒ **而 B 线的 `lt0` 那一跑已经预先验过它的落点**：
**锁骨 −23.7 → −11.1，而原作 −10.6；中线与中央躯干不动** ⇒ **正好落在协调者钉的 ≈−11，不是 0。**

**而我没有现在落它，两个理由**：
1. **验收条件 1 与 3 要读卡器**（`lt0` 对 plain 要 0 笔、锁骨要停在 ≈−11）⇒ **我这侧跑不了**；
2. **而「身体」的边界要先讲清楚**：`extract.rs:629-630` 会把 `base.line_mask_png` **复制到其他 mesh**
   ⇒ **动它可能连带影响不只 `o_body_a`** ⇒ **而协调者钉的第 2 条正是「别把其他部件的 line 项连带关掉」**
   ⇒ **所以要么只改身体那一条（按 role／mesh 名），要么先量那一条复制影响了谁。**
⇒ **我建议的形状**：**只在身体那一条路上不写 `_linetexon`**（不动贴图、不动其他部件），**而验收照协调者三条**。

## 2026-12-11（一百零三）`_DetailMask` 解释不了 7 倍，而**同一条链上有一个 2 倍**：`_OutlineAdjust`

### 一、②答了：**取样、B 通道、当宽度乘数**（而数字一算它就不够）

```
:658  r1 = Texture2.Sample(...)          // _DetailMask（vertex 侧的 Texture2）
:659  r0.y = 1 − r1.z                    // ← B 通道，而且是「1 减」⇒ B 大 ⇒ 宽度小
:663  r0.x *= r0.y                       // 乘进宽度
```
⇒ **第一支的机制成立**，**但量不对**：原作那张的身体区 **B = 13–38**（协调者给的）
⇒ `1 − B/255` = **0.85–0.95**，而我们预设 black ⇒ ×1
⇒ **我们最多宽 1/0.85 ≈ 1.18 倍**，**而实测差是 1.09/0.15 ≈ 7 倍、0.69/0.31 ≈ 2.2 倍**
⇒ **`_DetailMask` 最多解释几个百分点，不是那个差** ⇒ **照规矩，它过不了自己的验收。**
⇒ **而它的分布也限定了它**：中线 B=0 ⇒ 那里本来就 ×1 ⇒ **它连「中线为什么没有」都碰不到**（协调者已归到 shell 预设关）。

### 二、而同一条链上有一个确切的 2 倍（新读数）

**链**（`KKUTSOutlinePrograms.inl:647-666`）：
```
t = saturate((|pos − camera| − _Nearest_Distance) / (_Farthest_Distance − _Nearest_Distance))
width = t²(3−2t) × _linewidthG × _OutlineAdjust × 0.001 × (1 − _DetailMask.B) × _Outline_Sampler.R
```
| 参数 | 原作（B 线 dump） | 我们 | 结果 |
|---|---|---|---|
| `_Farthest_Distance` | **100** | **我们一笔都没供** ⇒ 宣告预设 **100**（`:489`） | **相同** |
| `_Nearest_Distance` | **0.5** | 同上 ⇒ 预设 **0.5**（`:490`） | **相同** |
| **`_OutlineAdjust`** | **1.5** | **交付的材质不带它** ⇒ 宣告预设 **3.0**（`:551`） | **我们 2 倍** |
| `_linewidthG` | 全域 0.3025641 | 全域（`Character.UpdateGlobalShader`，不在材质上） | 待比 |

**新印行**（`extract.rs` 的 body draw mat 那一行加两栏）在 `klara` 上读到：
```
body draw mat=cf_m_body shader=Shader Forge/main_skin … outline_adjust=None linewidth=None
```
⇒ **`None` 是读数不是空白**：它说「这张材质不带那个值 ⇒ 壳会用宣告预设 3.0」
⇒ **2 倍正好对上 0.69 对 0.31（2.2 倍）那一对**，而 1.09 对 0.15 还差一个因子
⇒ **所以这一格是「至少两个乘数」，不是一个。**

### 三、而这一笔接回八十八节那个结构错

**我们交付的是 draw material**（`CustomTextureControl` 那张），**而描边参数住在 renderer 的材质上**
⇒ **「交付错一张材质」不只影响颜色查表，它也让描边的宽度参数整个落回预设**
⇒ **协调者要我单独立一格的那一句（「凡是按交付材质的名字／值去查的东西都受它影响」）有了第二个实例。**
⇒ **给 B 线一问**：**在 c01／c12 上跑新印行**，看 `outline_adjust=` 是 `Some(1.5)` 还是 `None`
（**`klara` 是 KK1 的 ForgeSkin，不能代表 KKUTS 那一族**）。

## 2026-12-11（一百零二）描边宽度的全链：**`_BakedNormal` 被旗标关着，而宽度遮罩是 `_Outline_Sampler`**

### 一、`_BakedNormal` 的语义（而它预设不参与 ⇒ 不是成因）

```
:686  r3 = Texture1.SampleLevel(...)                 // _BakedNormal
:687  r3.xyz = r3.xyz*2 − 1                          // ← 解包 ⇒ 它是一张「切线空间法线贴图」
:688-693  dir = r3.x*T + r3.y*B + r3.z*N             // 用 TBN 组出推的方向（T/B 在 :679-684 以叉积算出）
:697  pushed = normalize(dir)*width + v0             // 沿烘好的法线推
:698  plain  = v1*width + v0                         // 沿「顶点法线」推
:700  pos = lerp(plain, pushed, cb0[14].x)           // cb0[14].x = _Is_BakedNormal（offset 224）
```
⇒ **而 `_Is_BakedNormal` 的宣告预设是 0**（`:497`）⇒ **预设下那张白贴图完全不参与、壳沿顶点法线推**
⇒ **「我们全走预设 ⇒ 方向被歪掉」不成立**
⇒ **而照协调者那条验收**（机制必须预测「折缝处偏大」）：**沿插值顶点法线推是标准做法，预测不出 7 倍的超宽**
⇒ **`_BakedNormal` 这一支出局**（**而这正是那个前检的价值：我自己挑的那一件，被自己的读数否掉了**）。

### 二、而真正乘在宽度上的是**两张遮罩**，而我们两张都走「不衰减」的预设

```
:658  r1 = Texture2.Sample(...)                      // _DetailMask
:659  r0.y = 1 − r1.z                                // ← 它的 B 通道「减」宽度
:660  r0.z = cb0[17].x * cb0[19].x                   // _linewidthG(272) × _OutlineAdjust(304)
:662  r0.y *= 0.001                                  // 单位换算
:663  r0.x *= r0.y
:665  r1 = Texture0.SampleLevel(...)                 // _Outline_Sampler
:666  r0.x *= r1.x                                   // ← 宽度遮罩，直接相乘
```

| 贴图 | 我们的来源 | 宣告预设 | 预设的效果 |
|---|---|---|---|
| `_Outline_Sampler` | **全树 1 笔** ⇒ 没有 | **"white"** | **×1 ⇒ 处处不衰减** |
| `_DetailMask` | 有读（category 420）但**只给渲染 shader** | **"black"** | **`1 − 0 = 1` ⇒ 也不衰减** |

⇒ **所以我们这一侧「宽度从来不会被遮罩降下来」**，**而原作若供了其中任一张，它在身体某些区域会把宽度降低**
⇒ **这正好预测「我们更宽」**（等效黑宽 **1.09／0.69 对 0.15／0.31**）⇒ **通过协调者那条验收**
⇒ **候选从 `_BakedNormal` 换成 `_Outline_Sampler`（与 `_DetailMask` 的 B 通道）。**

### 三、给 B 线的一问（已在它要的那份 dump 范围内）

**原作描边材质上的 `_Outline_Sampler` 与 `_DetailMask` 是不是有内容的贴图**
（而 `_Is_BakedNormal` 的值也顺手要，若它是 1，第一节那一支要复活）。
⇒ **而我这侧能先答的**：**`_DetailMask` 我们是有那张图的**（`extract.rs:937-957` 的 category 420）
⇒ **若原作是用它遮宽度，那我们不是「少一张图」，而是「没把它接到描边那一侧」** ⇒ **那是接线，不是取得。**

## 2026-12-11（一百零一）（丙)7 结案：**那条中线的终点是一个早先就登记好的决定**

### 一、结案（B 线 264-206）

**我们的身体预设没有描边 shell** —— `ok.Mat list o_body_a` 只有 8 个 `MID_M_KKUTS_*`，而读卡器自己印了四次：
```
OK skin shell inputs part=o_body_a on=0 body=1 pass_known=0 pass_outline=0
                     source_outline=1 shader_kind=0 outlinable=1
```
⇒ **被 `OK_SKIN_SHELL_SOURCE=1` 挡着、预设关**，**而关着的理由是量过的**（264-100／101：
我们的 shell 更宽更暗 —— 等效黑宽 1.09／0.69 px 对 0.15／0.31；开起来 9 张卡的平均 |x−ref| 从 43 变 68），
**登记的方向是「宽度对上之後再开」**。
⇒ **所以（丙)7 的中线与乳下缘细边是那个已排程项的症状，不是新缺陷**
（数字也对上：原作关掉描边後乳下缘 −31.5／−35.3、我们 −34.4／−37.3，差 2–3；中线 −29.0 → −6.4、我们 −1.7）。
⇒ **而我昨天那一读（一百节）仍然有用**：它说明了**为什么宽度对不上** ——
**那三张宽度／方向的输入（`_Outline_Sampler`、`_BakedNormal`、`_DetailMask`）我们全走宣告预设**
⇒ **「宽度对上之後再开」这件事有了具体的下一步，而不只是一个待办。**

### 二、而（丙)7 只剩一笔：锁骨，我们更深约 13

**原作 −10.6、我们 −23.7**，**而两侧都不是描边画的**（原作关掉描边它不动、我们根本没 shell）
⇒ **来自贴图或着色** ⇒ **等 B 线在那两张合成贴图上量同一个窗**（零成本）⇒ **贴图相同 ⇒ 那一问是我的。**

### 三、仪器边界一笔（B 线查出来的，记进帳）

**`--hide-ab` 那一组臂，连 plain 那一张都与常规拍摄差 28,536 笔（max 255）**，**而常规跑之间差 0**
⇒ **那个模式在拍第一张之前就改了描边的画法**（臂里硬黑、常规里淡灰虚线）
⇒ **264-205 的 −235.8 那一族只在那一跑内有效，不要与 −29／−1.7 并列。**
⇒ **这与今天那条「比较之前先确认两侧在同一个什么里」是同一族的第五个面：同一个拍摄模式。**

### 四、而两件旧待办的状态

| 待办 | 状态 |
|---|---|
| 亮度两种都印 | **已落**（`12a99c96a`：`chan=luma601` ＋ `chan=mean3` 同窗同框；我们 `body.png` 内部 −7.7／−8.2） |
| `cm_m_body` | **已落**（**`75a1cbef0`**：别名在 `me_mat_key`，762 passed、反面 101、两个 UE 目标都建过）—— 三问的答案在八十八节，**而「改名会不会让别人按名字找不到」答案是「会」**，所以修法走的是**比对键正规化**那一条、**没有改交付的材质名** |

## 2026-12-11（一百）我们的描边：**有独立 pass、是反向外壳，而没有任何「内部折」侦测**

### 一、结构（三支里的第一支与第三支都不成立，答案在中间）

| 问 | 读数 |
|---|---|
| 有没有独立的描边 pass | **有**：`Outline` 是自己一组父材质（`PrepareRuntimeSharedMaterial.cpp:205` `BlendMode = Outline ? BLEND_Masked : …`、`:313-334` 另建一支 WPO） |
| 线怎么产生 | **把顶点沿法线往外推的壳**，而那个位移**不是我们手写的**：`:329` `OKRuntimeOutlineVertexProgram(Recipe)` —— **原作描边 vertex program 的转录**，`__OK_OutlineApprox` 预设 **0** 就是用它（1 才是旧的手写近似） |
| 有没有「相邻面夹角」那类侦测 | **没有**：全树 `crease` 的真正命中是 **0**（两笔是 `FavorIncreased`），`ReverseCulling`／`bTwoSided` 也都 0 |
| 那它会不会在折处出现 | **会** —— 而这句话是我们自己的注解写的：`KKPreviewActor.cpp:2861-2863`「**the reverse outline shell through the surface at folds and thin fingers**」 |

⇒ **所以「我们只画剪影外缘」那一支不成立**：**反向外壳在折处本来就会露出来**
⇒ **而「我们也侦测内部折、条件更严」也不对** —— **我们根本没有条件**，
**露不露出来是壳宽与折的深浅算出来的** ⇒ **这一笔是量的问题，不是开关的问题。**

### 二、而宽度由什么调（这决定「胸口为什么推不出来」）

**描边的 vertex program 只取样三张**（`KKUTSOutlinePrograms.inl` 的 vertex layout，`:268/:627/:987`）：
**`_Outline_Sampler`（宽度遮罩，宣告预设 "white"）、`_BakedNormal`（预设 "white"）、`_DetailMask`（预设 "black"）**，
而 `_linewidthG` 在 offset 272。
⇒ **而 `_LineMask` 不在描边程式的任何贴图槽里**（它只作为属性预设出现在 `:155`）
⇒ **我原本「`_LineMask` 的 G 没有胸口笔画 ⇒ 它把描边宽度遮成 0」那个猜测否证** —— **查了才知道。**
⇒ **而我们这一侧那三张几乎没有来源**：全树 `_Outline_Sampler` **1 笔**、`_BakedNormal` **3 笔**
⇒ **都走宣告预设** ⇒ **`_BakedNormal` 用预设白，等於「壳沿著 mesh 法线推」而不是沿著烘好的法线推**
⇒ **而「壳沿哪个方向推」正好决定它在折处露不露出来。**

### 三、所以给 B 线的两问（都在原作材质上，一行就有）

1. **原作描边材质上的 `_BakedNormal` 与 `_Outline_Sampler` 是不是有内容的贴图**
   （而不是 null／白）⇒ **有 ⇒ 我们少了那两张输入，而它正好改变壳的方向与宽度**；
2. **而 264-173 那个「中线不随 `_linewidthG` 动」要重读**：
   **若我们的壳在胸口根本推不出表面，那改宽度当然不动** ⇒ **要改成「把 `_linewidthG` 调到夸张的大（例如 ×10）看中线会不会出现」**
   ⇒ **出现 ⇒ 是量不够（壳太窄或方向不对）**；**不出现 ⇒ 是那条壳在那里被别的东西挡住。**
⇒ **而这一读的附带价值**（协调者点出的）：**（丙)7 第 2 件「锁骨我们更暗」与头发描边更粗，都挂在同一个实作上**
⇒ **若 `_BakedNormal` 真的缺，三件会一起动** ⇒ **那才是这一刀的价值，不是一笔中线。**

## 2026-12-11（九十九）**第二支：同样两张图、不同阶段** —— 原作把线烘进贴图，我们交给渲染 shader

### 一、原作合成（`cf_m_body_create` ＝ `matDraw`）的输入清单（KK 反编译，逐行）

`ChaControl.cs` 的 `customTexCtrlBody` 呼叫共 **40** 笔，其中：

| 输入 | 行 |
|---|---|
| `SetMainTexture(mainTexture)`（`cf_body_00_t`）、`_ColorMask` | `:4655`／`:4686` |
| `_Color`（肤色）、`_Color2`（sub）、`_Color4`（晒痕）、`_Color5`（指甲） | `:4661`／`:4692`／`:4778`／`:4784` |
| **两层 paint**：`_Color3`＋`_paint1`、`_Color6`＋`_paint2` | `:4708/4728`／`:4743/4763` |
| **`mt_nip`（乳晕）＋ `_nipsize`／`_nip_specular`／`_overcolor1`** | `:4803/4814/4825/4836` |
| **`mt_underhair` ＋ `_overcolor2`** | `:4851/4866` |
| **`_linetexon = body.drawAddLine`，设在 `matDraw` 上** | **`:4877`** |
| **`mt_body_detail` → `_NormalMapDetail` 与 `_LineMask`，两次，设在 `matDraw` 上** | **`:4892-4893`** |
| `_DetailNormalMapScale = body.detailPower`、`_SpecularPower(Nail)` | `:4904/4916/4927` |

### 二、而我们读的是**同样那两张**、同样两个 key ⇒ **「少读一张」否证**

`extract.rs:937-957`：category **420**（`mt_body_detail`）的 **`LineMask`** 与 **`NormallMapDetail`**
—— **与原作 `:4892-4893` 的两个 key 逐字相同**。
⇒ **差别是阶段**：

| | `_LineMask`／`_NormalMapDetail` 交给谁 | `_linetexon` 写在哪 |
|---|---|---|
| **原作** | **`matDraw`（create 材质）** ⇒ **烘进那张 2048 RT 的 RGB** | **`matDraw`**（`:4877`） |
| **我们** | **渲染 shader**（`mesh.line_mask_png`／`body_normal_detail_png`） | **渲染材质**（`extract.rs:935`） |

⇒ **协调者三支里的第二支**，而它把今天一串读数一次串起来：
- **原作那张 RT 的 RGB 很深（R 低到 83）而来源贴图是平的** ⇒ **那些线就是 create 那一步画的**；
- **我们的贴图只有 −7.7／−8.2**（肤色乘法的结果）⇒ **线不在贴图里**；
- **而我们画面上仍有锁骨那一笔、甚至更深** ⇒ **那是 KKUTS 的线条通道即时算的**（另一套算法与参数）
  ⇒ **「有的浅有的深」终於有一个机制上的解释：两侧的线由不同阶段产生。**

### 三、一个可判的预测（请 B 线量，一行就够）

**若原作的线是烘进贴图的，那它渲染材质上的 `_linetexon` 没有理由再开一次**
⇒ **预测：原作 `cf_m_body`（渲染材质）上的 `_linetexon` 应为 0**（或线会被画两次）。
⇒ **而我们那一侧是 1**（`extract.rs:935` 写在渲染材质上）⇒ **两侧若如此，这一笔就从「差异」变成「我们把阶段搬错了」。**
⇒ **而修法形状**：**把 `_LineMask`／`_NormalMapDetail` 搬进合成那一步**（像脸那条路读 create 材质那样），
**同时关掉渲染端的线条通道** —— **而那是两处一起改，不是加一个旗标。**

### 四、而两种亮度都印了（B 线要对齐的最後一条）

`chan=luma601` 与 `chan=mean3` 同窗同方框各印一次。实测（内部）：
**我们 `body.png` 601 = −7.7、平均 = −8.2**；**原作来源贴图两者都是 0.0** ⇒ **B 线那把尺上我们是 −8.2。**

## 2026-12-11（九十八）B 线在等的那个数字：**方框 = 11 texels**，而我现用的就是它

### 一、读数（`klara`／`o_body_a`，`OK_UV_DENSITY=1`）

```
UVDENSITY part=o_body_a tex=2048x2048 edges=46524
  texels-per-unit q1=1080.22 median=1219.79 q3=1428.04
  window=0.0078 units box=11 (q1 9 .. q3 11)
  bbox=[-0.7,0.0,-0.1]..[0.7,1.5,0.1]
audit-edge v0=(-0.079,0.026,0.098) uv=(0.95906,0.93865)
           v1=(-0.075,0.027,0.091) uv=(0.93078,0.98376)  world=0.0081 texels=…
```
⇒ **单位是公尺**（bbox 高 **1.5**、臂展 1.4）⇒ **0.78 cm = 0.0078 unit**
⇒ **方框 = 1219.79 × 0.0078 ≈ 9.5 → 11 texels（q1 9、q3 11）**
⇒ **而我那支 relief 用的 r=5（11×11）本来就落在这个范围** ⇒ **B 线那四条阻碍里的「空间」这一条消掉了。**

### 二、而我第一次跑它时自己踩了单位（记一笔，修法在码里）

第一版把 `0.78` 当成 mesh 的单位乘上去 ⇒ **印出 `box-for-0.78=951`**（951 texels！）
⇒ **而 bbox 就在同一行上写着 1.5** ⇒ **两个数放在一起就看得出来，所以这一笔是被自己的输出抓到的。**
⇒ **修法**：那个距离改成**显式参数**（`window=0.0078 units`，`OK_UV_BOX_UNITS` 可覆写）
**并印在它产生的那个数字旁边** ⇒ **一个没有印在结果旁的换算系数，与一个没写明的单位是同一个陷阱。**

### 三、而我那三条定义（B 线要对齐的另外三条）

| 它问的 | 我这支的答案 |
|---|---|
| 亮度定义 | **Rec.601**（0.299/0.587/0.114）—— **而 B 线用的是 `(R+G+B)/3`** ⇒ **两者不同，要对齐**（而我也量 alpha，那一侧没有定义问题） |
| 统计量 | **最小值**：`deepest` 是**全图**最小、`interior-deepest` 是**排除 r 圈之後**的最小、grid 每格是**该格**最小 ⇒ **与 B 线的「窗内最小值」同类** |
| 邻域 | **r=5 的方框、含自己 11×11、边界 clamp** ⇒ **与 B 线的 11 px 同形，而现在也确认同距离** |

⇒ **所以剩下的差别只有亮度定义那一条**（601 vs 平均）—— **而那一条在「原作那张 RT 对我们的 `body.png`」这一量上要先统一**，否则两张图的 ridge 不可比。

## 2026-12-11（九十七）**撤回：「那几笔笔画烘在贴图 alpha 里」是我的仪器的边界 artifact**

### 一、怎么发现的（而我早就有那张 grid、只是没看）

同一支仪器印的 16×16 grid（`klara`，KK1 的 `cf_body_00_t`）：
```
alpha   y00 |2111111111111112|      ← 整列
        y01 |1..............1|      ← 只有第一／最後一格
         …   （y02–y14 同形）
        y15 |2111111111111112|      ← 整列，四角最强
```
⇒ **那个 `deepest=−16.2`、「4 个 texel ≤ −10」全部落在图的边框**
（`relief_stats` 在边界用 `saturate`／`min` 把邻域 clamp，邻域一边被截 ⇒ 边缘自己产生落差）
⇒ **那张贴图的 alpha 内部是平的** ⇒ **七十／七十一节起我一直讲的「笔画烘在 alpha、两侧逐项相同」整笔撤回。**
⇒ **而我们的 `body.png` luma grid 的 `1` 在内部**（y01/y04–y08 的 x02、x09–x10）⇒ **那一侧是真的结构。**

### 一之二、仪器修好了，而新栏位把它钉成数字

`interior-deepest=`（排除边界 r=5 的那一圈）与全图的 `deepest=` 并排印：

| 图 | 通道 | size | **全图最深** | **内部最深** | ≤ −10 |
|---|---|---|---:|---:|---:|
| 原作 `cf_body_00_t` | luma | 2048² | 0.0 | **0.0** | 0 |
| 原作 `cf_body_00_t` | **alpha** | 2048² | **−16.2** | **0.0** | 4 |
| 我们 `body.png` | **luma** | 2048² | **−7.7** | **−7.7** | 0 |
| 我们 `body.png` | alpha | 2048² | −16.2 | **0.0** | 4 |

⇒ **两侧 alpha 的 −16.2 都是边框，内部都是 0.0** ⇒ 撤回成立；
⇒ **而我们的 luma 内部是 −7.7（真的结构）而原作内部是 0.0**
⇒ **方向反过来：我们的贴图里多了原作那张没有的结构**（来自 overlay 那条路，九十五节的 `:889-895`）。
**守门**（`material_editor.rs` 的 `a_border_only_artefact_is_not_reported_as_content`）：
一张「内部平、只有边框不同」的图 ⇒ **全图必须仍然读到那个边框**（它是真的）、
**而内部必须读 0**，而 grid 的每一格都必须落在边框上；**反面测试**：
把那个内部判断拿掉 ⇒ **内部读 −45.8，红（REVERSE=101）**。

### 二、连带作废的（请不要再往下推）

| 结论 | 状态 |
|---|---|
| 「两侧 alpha 完全相同（−16.2、同样 4 个 texel）⇒ 那几笔两侧同一份」 | **撤回**（两侧相同的是**边框**） |
| 「同一份贴图结构，原作放大成 −29、我们衰减成 −1.7」 | **前提没了** ⇒ **协调者正要下的那句很强的话，请先别下** |
| 九十五／九十六「缺的那一步是把 alpha 的笔画叠进 RGB」 | **前提没了**：**alpha 里没有笔画可叠**（而「我们没读 `cf_m_body_create`、脸那条路会读 `cf_m_face_create`」那个**结构差仍然成立**，只是它不再有这个动机） |
| 「原作 `cf_body_00_t` 的 RGB 是纯白」 | **仍成立**（luma deepest 0.0），**而现在它更尖锐**：**那张图里既没有 RGB 结构、也没有 alpha 笔画** ⇒ **原作画面上那道 −29 的中线不是来自这张贴图** |

### 三、所以（丙)7 第 1 件的问法又换了，而这次换到一个我还没找过的地方

> **原作画面上那道胸口中线，到底来自哪一张图／哪一步？** —— **不是 `cf_body_00_t`（内部平的）、
> 不是 `_LineMask` 的 G（六十九节：胸口一笔都没有）** ⇒ **剩下的候选是 create 合成的其他输入**
> （`cf_m_body_create` 的那几张图）、**或某张 `_overtex`／overlay**、**或那一侧的 `_DetailMask`／法线**。
⇒ **而这一次我不猜，先读 `cf_m_body_create` 的槽位**（脸那侧的做法在 `face_create_source.rs:120`）。

### 四、规矩（今天第二条由我自己踩出来的）

> **报「最深」之前先看它在哪里** —— 一个全图极值可能整个来自边界条件。
> **而我有那张 grid 却没看它**：那支仪器的两半（极值与位置）是同一次印出来的，
> **我用了第一半、把第二半留在 log 里，而答案就在第二半。**
⇒ **配套**：**邻域型的量测要嘛排除边界、要嘛把边界单独报一格**（而我现在选後者：grid 已经做到，
只要**看它**；而把「内部最深」与「全图最深」分开印，是下一刀该补的）。

## 2026-12-11（九十六）中线那一问：**第二支** —— 贴图里完好无损，而没有任何一步把它变成暗度

### 一、第一支否证：**我们的合成没有降解析度**（新读数）

同一支仪器量两张（`klara`，KK1）：

| 图 | size | luma deepest | alpha deepest | alpha ≤ −10 |
|---|---|---:|---:|---:|
| 原作来源 `cf_body_00_t` | **2048×2048** | 0.0（RGB 纯白） | **−16.2** | **4** |
| 我们的合成 `body.png` | **2048×2048** | −7.7 | **−16.2** | **4** |

⇒ **两张同尺寸、alpha 逐项相同** ⇒ **「1–2 px 的笔画在半解析度下消失」在「我们的贴图合成」这一段否证**
⇒ **那一道在我们交付的贴图里还在、而且与原作同深。**

### 二、而那个「1024」有实体，只是在**交付之後**，而且解释不了中线

`KKTextureRuntime.cpp:163-174` **`OKLowMemoryFirstMip`**：**低记忆体模式下跳 mip 到
`kk.RuntimeTextureLowMemoryMaxSize`（预设 512）以内** ⇒ **一张 2048 的贴图会以较小的 mip 上传**
⇒ **这就是 B 线看到「我们是 1024² Texture2D」的机制**（而原作是 2048² 的 RT）。
⇒ **要 B 线核两件**：读卡器那一跑 `OKRuntimeLowMemory()` 开不开、`kk.RuntimeTextureLowMemoryMaxSize` 是多少。
⇒ **而它不能解释中线**：那一道在我们这侧**本来就不会被画出来**（见下）⇒ **解析度只会影响我们真的画的那些笔画**
（`_LineMask` 那一族）⇒ **而那些我们是更深、不是更浅** ⇒ **两件事分开记。**

### 三、第二支成立，而**缺的那一步有名字、而且脸那条路已经有了**

| 侧 | 那条 alpha 怎么变成暗度 |
|---|---|
| **原作** | `CustomTextureControl` 用 **create 材质**（`cf_m_body_create`，`ChaControl.cs:8838`）合成那张 RT ⇒ **那一步把 alpha 的笔画叠进 RGB** |
| **我们（脸）** | **会读 `cf_m_face_create`**（`face_create_source.rs:120`），而 `face_create.rs:54-56` 正是那个叠法：<br>`let alpha = sample[3] * color[3] * mask;`<br>`base[c] += alpha * (sample[c] * color[c] - base[c]);` |
| **我们（身体）** | **没有这一步**：`apply_body_create_colors_rgba`（`unity/tints.rs:113-142`）只做 `base * skin * sub_tint * nail_tint`，**而 alpha（`c==3`）跟着同一个回圈被当成 alpha 写回** ⇒ **从来不进 RGB**；**而我们从来没读 `cf_m_body_create`**（全树 0 笔） |

⇒ **成因坐实，而它的形状是「身体少了脸已经有的那一步」** ⇒ **不是改一个值。**
⇒ **预测（照规矩）**：**补上那一步後，中线应该从 −1.6 走向参考的 −29 一带**，
**而锁骨那一笔不该变**（它来自 `_LineMask`，不经这条路）⇒ **两笔的变化方向不同，正好可以互相当对照。**
⇒ **而修法要先知道一件我还没读的**：**`cf_m_body_create` 的 shader 把哪几张图、以什么顺序叠**
（脸那侧是 `face_create_source.rs` 从材质读出来的）⇒ **那是下一刀，不该猜。**

## 2026-12-11（九十五）（丙)7：**那条 alpha 在我们这侧从来没变成 RGB 的暗度** ⇒ 两个来源，各在一侧

### 一、第一支成立：**合成器把 alpha 当 alpha，不当线条**

`head_body.rs:897-905` → `apply_body_create_colors_sampled` → **`unity/tints.rs:113-142`**：
```rust
for c in 0..4 {                                   // ← alpha（c==3）也走这个回圈
    let base = if c<3 { base_lut[p[c]] } else { raw_lut[p[c]] };
    let value = base * skin_l[c] * sub_tint * nail_tint;      // :140
    p[c] = …                                      // alpha 仍然写回 alpha
}
```
⇒ **那条 alpha 只被乘上肤色的 a 与两个色调，然後仍然是 alpha** ⇒ **它从来没有被合进 RGB。**
⇒ **而 KKUTS 那一侧也不会把它变成暗度**：`_MainTex.a` 只进 `min(_AlphaMask)` → 减 `_Cutoff` → `clip`
（八十七节，`:25-28`）⇒ **整条管线里没有一步把那几笔笔画画出来。**
⇒ **而原作有**：它的身体贴图是 `CustomTextureControl` 用 **create 材质**（`cf_m_body_create`，
`ChaControl.cs:8838`）即时合成的 ⇒ **那一步才是把 alpha 的笔画烘进 RGB 的地方，而我们没有它。**

### 二、而「锁骨我们更深」是**另一个来源**：线条通道

| 读数 | 依据 |
|---|---|
| **KKUTS 有完整的线条族**：`_LineMask`（Texture23，**宣告预设 "black"**）、`_linetexon`（预设 1）、`_linewidthG`、`_LineColorG` | `KKUTSBindings.inl:86/87/91/98/170/296/310` |
| **而程式确实跑它**：`:200` 取样 Texture23、`:251` 乘 `_LineColorG`、`:302`／`:309` 用 `_linewidthG`／`_linetexon` | `KKUTSProgram.inl` |
| **而那张 `_LineMask` 的 G 通道里有什么**：**锁骨 V、手指／指甲、两个点（一个在肚臍）、一排下弧 —— 胸口一笔都没有** | 六十九节（`klara` 的实测：2949 个 >16 的 texel，R 与 B 全空） |

⇒ **所以「有的浅有的深」不是一个增益，是两个来源各在一侧有东西**：
**胸口中线与肋弧只存在於贴图 alpha（我们不画）**；**锁骨存在於 `_LineMask` 的 G（两侧都画，而我们更深）。**

### 三、照规矩，连带算出它对那几个位置各预测什么

| 位置 | 我们的来源 | 预测 | 实测（我们 / 参考） |
|---|---|---|---|
| 胸口中线 | **没有任何来源**（alpha 不进 RGB、G 通道那里空） | **≈0** | **−1.6 / −29** ✓ |
| 肋弧 | 同上 | **≈0** | −3.0 / −26 ✓ |
| 锁骨内侧 | **`_LineMask` 的 G（线条通道）** | **与参考同号、而量由 `_linewidthG`／`_LineColorG` 决定 ⇒ 可以更深** | **−28.6 / −15.7** ✓ |
| 下胸缘 | **两者都有一点**（G 的下弧 ＋ 参考那侧还有 alpha） | **我们较浅但不为 0** | **−33 / −79** ✓ |

⇒ **四个位置的符号与量级都对得上**，而它预测的是**两种机制**、不是一个方向
⇒ **这正是协调者要的那个条件**（只能解释一个方向的机制不算成因）。
⇒ **而它可以被 B 线那张「我们减参考」的差异图一眼判掉**：
**我们的笔画应该落在 `_LineMask` G 的那几处（锁骨 V、手指、肚臍点、下弧），
而参考多出来的那几笔应该落在贴图 alpha 的那 4 个深 texel 一带（胸口）。**

## 2026-12-11（九十四）**6a 整笔作废（跨阶段比较）**，而我自己有一笔要更正；`cm_m_body` 的窄修法落了

### 〇、我的错：**我从一份被截断的清单读出了「不存在」**

八十九节我写「读卡器从不碰 `ToneCurveAmount`」—— **错**：
**`KKPreviewActor.cpp:13017-13020` 把 `ToneCurveAmount` 与 `ExpandGamut` 都设 0**（`ApplyStudioExposure`）。
**错的方式**：我那个 grep 带了 `Select-Object -First 14`，**而命中被截在前 14 笔** ⇒ 我把「列表里没看到」当成「档里没有」。
⇒ **规矩**：**一份有上限的清单答不了「有没有」这种问题 —— 要先数（`.Count`），再看。**
⇒ **而它的下游**：八十九／九十三节把 tone curve 当成「唯一活候选」**整个作废**（它本来就关着）。

### 一、而上游也作废：**6a 是跨阶段比较**（协调者的读数）

| | 我们 | 原作 |
|---|---:|---:|
| **都未上色** | **66／38／43** | **66／37／43** |
| 都上色 | 82／50／52 | 87／49／55 |

⇒ **未上色对未上色差 0／1／0** ⇒ **6a 在 c01 躯干上不存在**
⇒ **九十～九十三那四节的「要解释的差」没有了**：
**②（lerp 在哪个空间）标成「前提作废，未执行」**（不是未答）；
**那个「两端一起向内收」的验收条件整笔作废**（它从 164／246 对 176／242 算的，而那两个数不同阶段）。
⇒ **而九十～九十三里仍然成立的是那些结构读数**（旗标被读、语义是换底、乘与 lerp 的形式、
`Convert` 在 `:101/381`）—— **它们是程式事实，不依赖那组像素。**

### 二、而 `cm_m_body` 不受这一笔影响，所以它落了（**窄修法**）

**它不是像素比较**：卡的 ME 颜色记在 `cf_m_body` 下、而我们拿 `cm_m_body` 去比 ⇒ 与上色阶段无关。
**三问的答案在八十八节**（名字与原作同一条规则、原作那张是 draw material、`replaced=<none>`）。
**修法落在 `me_mat_key`（`card.rs:255-277`）**，理由写在码里：
**这支函式就是 ME 的比对键，两侧都过它** ⇒ 在这里正规化，比在每个查表点各加一次别名窄而且不漏。
```rust
if key == "cm_m_body" { return "cf_m_body".to_string(); }
```
**守门**（`card.rs:3515-3531`）：别名、`(Instance)` 形式、**女卡那边没被改写**、
**`cm_m_ex_body_00` 不受影响**（那是另一张 draw material，`ChaControl.cs:8843`），
外加一个 **c12 形状的查表**（条目存在 `cf_m_body` 下、从 `cm_m_body` 查得到）。
**反面测试**：拿掉那一行 ⇒ **`card.rs:3522` 红（REVERSE=101）**。
⇒ **而我没有做①**（读进 renderer 自己的材质）：它会改变交付的 shader 家族，**要先量**。

## 2026-12-11（九十三）②**过不了那个验收条件**：颜色路径上每一步都是乘或端点保持的 lerp

### 一、验收条件（协调者用 B 线的读数写的）

**y450 两端：参考 暗 176／亮 242；我们 暗 164／亮 246**
⇒ **成因必须同时「抬暗端 12、压亮端 4」＝两端一起向内收** ⇒ **只压暗端的解释顶多是成因之一。**

### 二、而颜色路径上每一步是什么（逐行）

| 行 | 形式 | 对两个平台做什么 |
|---|---|---|
| `:419`／`:454` | `r0 * cb0[8]`／`* cb0[11]`（`_1st/_2nd_ShadeColor`） | **乘** |
| `:456` | `mad(cb0[12].x, r0*r9−r0, r0)` ＝ `r0*(1 + cb0[12].x*(r9−1))` | **乘**（r9 是光，`:394`） |
| `:457-458`／`:459-460` | `mad(r1.x, r0−r11, r11)`／`mad(r1.y, r0−r10, r10)` | **lerp，端点保持**（两端取到 0／1 时就是那两个端点色） |
| `:285-286` | `r5 = mad(_LightColor0, **0.6**, **0.4**)` 然後 `max(r5, _ambientshadowG)` | **仿射，但作用在光上** ⇒ 之後整体相乘 ⇒ **对两个平台是同一个缩放** |

⇒ **全部是「乘」或「端点保持的 lerp」** ⇒ **换空间只会改 lerp 带内的中间阶，
而两个平台要嘛不动、要嘛被同一个因子同向搬动** ⇒ **不可能一端上、一端下。**

### 三、所以②的答案是**过不了**（而这正是协调者要的那种否证）

| 候选 | 预测 | 实测要求 | 判定 |
|---|---|---|---|
| **②换空间** | 两平台**同向**（或不动）、带内中间阶变化 | **两端相反方向** | **过不了 ⇒ 排除在平台区之外** |
| **①tone curve** | 中段斜率 > 1 ⇒ **加大中间调对比 ⇒ 关掉後两端一起向内收** | 同上 | **唯一满足的** |

⇒ **②只剩「过渡带内部曲度」那一格**（九十二节已钉），而**那一格还没有任何读数**
⇒ **要判它得量带内 x688→716 那 28 px 的逐点落差。**
⇒ **而亮端那 +3…+4 若在①之後仍留着，它就回到协调者③那一笔**
（**原作 `_MainTex` 是 2048² 的 RT、我们是 1024² 烘出来的贴图** ⇒ **合成差**）——
**而那一笔只会动亮端（base 本身）、不会抬暗端** ⇒ **与①不冲突，是两笔。**

## 2026-12-11（九十二）②的空间**确实两侧不同**，而它对平台区**预测 0 阶** ⇒ 射程只有过渡带

### 一、两侧在哪个空间（而第二列是我没法自己核的那一项）

| 侧 | 输入到那支程式时的空间 | 依据 |
|---|---|---|
| **我们** | **linear** | 贴图 `Tex->SRGB = Settings ? Settings->srgb != 0 : **true**`（`KKTextureRuntime.cpp:154`）⇒ **UE 取样时线性化**；Color 型 uniform 走 `Convert`（`KKRuntimeSharedMaterial.cpp:101/381`） |
| **原作** | **sRGB（gamma）** —— **若 KK 的 Unity 专案是 Gamma color space** | **这一项我核不到**（专案设定不在反编译的 C# 里）⇒ **标成未核**；而那支程式本身**没有任何 gamma 编解码**，所以它吃到什么就是 Unity 给它什么 |

⇒ **同一支程式、不同空间的输入** ⇒ **协调者三支里的第一支在结构上成立**（而前提那一项未核）。

### 二、而照新规矩，把它预测的数字算出来 —— **它预测 0 阶**

取 B 线的平台亮度 **lit ≈ 240**（它把阴影压平後整个躯干 237–242），`_1st_ShadeColor` 原作 **0.7008**、
我们 **0.449 ＝ linear(0.7008)**：

| 侧 | 算式 | 阴影平台 | 预测落差 | 实测 |
|---|---|---:|---:|---:|
| 原作（gamma 乘） | `240 × 0.7008` | **168** | **72** | **66** |
| 我们（linear 乘再编码） | `encode(lin(240/255) × 0.449) = encode(0.871×0.449=0.391)` | **168** | **72** | **82** |

⇒ **两侧的乘法预测同一个数（≈72）** —— 正是九十一节那个「纯乘法在幂律下交换」的数值版
⇒ **②对平台区预测的差是 ~0 阶，而实测两侧相差 16 阶（66 vs 82）**
⇒ **②不可能是平台区那个差的成因。**

### 三、所以三支的答案是**第三种写法**：②没死，但它的射程被钉住了

- **平台区（阴影侧 −6…−12、受光侧 +3…+4）**：**②排除** ⇒ **①tone curve 是唯一的活候选**
  （而它正好「改落差而不动分界」，连敏感度不对称也一起解释：曲线斜率逐阶不同 —— 协调者这一句我同意）；
- **过渡带内部的曲度**：**②仍活** —— `:437`／`:442-444`／`:456` 那一族 lerp 与加法**不交换**，
  在 linear 做会把带内的中间阶往下拉（暗侧权重更大）⇒ **而 B 线量的是中点与宽度（两侧相同），没量带内的逐阶曲线**
  ⇒ **要判它得量带内 x688→716 那 28 px 的逐点落差，而不是只量端点。**
⇒ **而这一笔要连带记一个代价**：**②若成立，修法是把那一族 lerp 搬回 gamma 空间**，
**而那等於让整支程式跑在 gamma** ⇒ **那是全族父材质的改动（不只 KKUTS）** ⇒ **不是一行**。

## 2026-12-11（九十一）旗标换的是**阴影层的底（贴图 vs base）**，而我们乘的**也是贴图×色** ⇒ 两个假设都否证

### 〇、标成**已否证**（协调者要求）

| 预测 | 结果 |
|---|---|
| 「旗标 1 ⇒ `_1st_ShadeColor` 该被忽略、改用 base」⇒ 设成 base 值後落差 ≈66／37／43 | **已否证**（B 线：落差 → ≈9／0／0，躯干平成 ~237–242） |
| 「我们乘的是一个平的 `_1st_ShadeColor`，而原作乘的是贴图×色」 | **已否证**（见下：**我们乘的也是 base×色**，而 base 带 `_MainTex`） |

### 一、第 1 问：那个旗标在来源里换的是**底**（从程式读，不从名字推）

```
:416  r11 = Texture0.Sample(...)                 // Texture0 = _1st_ShadeMap（宣告 index 0，预设 "white"）
:418  r0 = mad(_Use_BaseAs1st, r0−r11, r11)      // = lerp(_1st_ShadeMap, base, flag)
:446-448  同形，Texture2 = _2nd_ShadeMap（index 2，预设 "white"），flag = _Use_1stAs2nd
```
⇒ **B 线那个猜测是对的**：**旗标换的是「第一／第二阴影层的底要用 base 还是那张 ShadeMap 贴图」。**

### 二、第 2／3 问：槽位有、绑的是预设白；而我们在阴影区乘的是 **base × 色**

| 问 | 答 |
|---|---|
| 我们有 `_1st_ShadeMap`／`_2nd_ShadeMap` 槽吗 | **有**（`KKUTSBindings.inl:147/149`，index 0／2，**宣告预设 `"white"`**） |
| 旗标 1 时它们影响画面吗 | **不影响**（`:418`／`:448` 选的是 base 那一侧） |
| 我们在阴影区乘什么 | **`r0 * cb0[8]`（`:419`）＝ base × `_1st_ShadeColor`**，而 **base 是 `_MainTex` 加 overlay 累积出来的**（`:19`→`:60`）⇒ **是贴图×色，不是平的常色** |

⇒ **所以结构两侧相同** ⇒ **「我们少了贴图那一项」不成立** ⇒ 剩下的差只能在**数值与空间**。

### 三、而数值那一侧我找到了确切的来源（这是新的）

| 读数 | 依据 |
|---|---|
| **Color 型属性（Type 0）一律被转成 linear 才喂进那支程式** | `KKRuntimeSharedMaterial.cpp:101` **`V.Gamma = P.Gamma \|\| P.Type == 0;`**，而 `:96-97` 的 `Convert` 用 sRGB 分段曲线 |
| **实机值走同一条路**（不只 Default） | **`:381` `if(const auto* Authored=FindValue(U.Name)) V=Convert(*Authored,U.Gamma);`**（`:426` 全域值同） |
| `_1st_ShadeColor` 是 **Type 0** | `KKUTSBindings.inl:185`（`{_1st_ShadeColor, **0**, false, …}`） |

⇒ **这就是 `0.700893 → 0.449` 的来源**（B 线两侧对上的那一组）。
⇒ **而我不说它是成因，因为纯乘法在幂律下会交换**：
`encode(lin(b)·lin(t)) = b·t` ⇒ **若输出最後有 sRGB 编码，乘数转不转都一样**
⇒ **真正不交换的是那些加法与 lerp**（`:437` 的 `_Set_SystemShadowsToBase`、`:442-444` 的混合、
`:456` 的再叠、`max(…, _ambientshadowG)`）**与 tone curve**
⇒ **所以候选的排序不变：①tone curve（最便宜）→ ②这一族 lerp 在哪个空间做**，
**而「我们的乘数被转成 linear」是②的机制说明，不是独立的第三个候选。**

### 四、而 B 线那笔形状的发现收进盘点：**那一类是两格，不是一格**

**`_1st` 单独设 1 ⇒ y520 落差 41（参考 37）、y450 落差 76（参考 66），而臀部那条带要两个都设才消失**
⇒ **第一与第二阴影各管一块区域，目标深度要分别对齐**；
**而敏感度仍不对称**（原作纯蓝 max 18 阶、我们 `_1st`→1 有 40 阶，旗标相同）⇒ **这一条仍未解释。**

## 2026-12-11（九十）那个 yes／no 的答案是 **yes（第二支）**，而那两个旗标的语义不是「忽略 `_1st_ShadeColor`」

### 一、四个旗标**逐个被读**（offset → cb 格 → 行号）

| 键 | offset | cb 格 | 程式里 |
|---|---:|---|---|
| `_Use_BaseAs1st` | 96 | `cb0[6].x` | **`:418`** |
| `_Use_1stAs2nd` | 100 | `cb0[6].y` | **`:448`** |
| `_Is_LightColor_Base` | 104 | `cb0[6].z` | `:414` |
| `_Set_SystemShadowsToBase` | 200 | `cb0[12].z` | **`:437`** |
| `_Tweak_SystemShadowsLevel` | 204 | `cb0[12].w` | **`:429`** |
| `_1st_ShadeColor` | 128 | `cb0[8]` | `:419` |
| `_2nd_ShadeColor` | 176 | `cb0[11]` | `:454` |

⇒ **「那两个旗标在我们这侧是死的」那一支（第三支）不成立**，
⇒ **而「我们没有照它做」（第一支）也不成立** —— **那张图跑的就是原作那支程式**（八十九节）。

### 二、而它们的语义是**换底，不是忽略颜色**

```
:416  r11 = Texture0.Sample(...)          // Texture0 = _1st_ShadeMap
:417  r0.xyz = r0.xyz - r11.xyz
:418  r0.xyz = mad(_Use_BaseAs1st, r0.xyz, r11.xyz)     // = lerp(_1st_ShadeMap, base, flag)
:419  r11.xyz = r0.xyz * cb0[8].xyz                     // **_1st_ShadeColor 永远乘进来**
…
:446-448  同一形状：lerp(_2nd_ShadeMap, 第一层结果, _Use_1stAs2nd)
:454  r0.xyz = r0.xyz * cb0[11].xyz                     // **_2nd_ShadeColor 永远乘进来**
```
⇒ **旗标选的是「第一／第二阴影层的**底**要用 base 颜色还是那张 ShadeMap 贴图」**；
⇒ **`_1st/_2nd_ShadeColor` 是乘数，与旗标无关、永远作用** ⇒
**「真时 `_1st_ShadeColor` 该被忽略」这个前提不成立** ⇒ **那个假设整支作废。**
⇒ **而协调者预测的「把我们的 `_1st` 设成 `_BaseColor` 的值 ⇒ 落差变成 ≈66／37／43」会落空**
（设成 1.0 只会让阴影层**更亮**，而不是回到原作那条曲线）—— **而那一趟仍值得跑，它判的就是这一句。**

### 三、而「原作把 `_1st` 设纯蓝只动 max 18 阶」在这个结构下**不是矛盾**

`_1st_ShadeColor` 乘在**第一阴影层**上，而那一层还要经 `:437` 的 `_Set_SystemShadowsToBase`
与 `:442-444` 的混合、`:456` 的 `cb0[12].x` 再叠 ⇒ **第一层在最终像素里的占比可以很小**
⇒ **「只动 18 阶」说的是那一层占比小，不是「那个值没被用」** ⇒ **两侧的读数都成立。**

⇒ **所以这一类的成因仍未定，而候选剩两个**：
**①tone curve**（八十九节，读卡器过 filmic ＋ ExpandGamut、人群场景刻意关掉；**只动落差、不动位置**，形状对得上）；
**②那两张 ShadeMap 贴图与 `_ShadingGradeMap` 两侧是不是同一张**
（**旗标是 1 ⇒ 底用 base，那两张贴图就不该影响**；但 `_ShadingGradeMap`（Texture1，`:427` 以
`cb0[14].y` 当 mip 取样）走的是另一条路）⇒ **而①便宜得多，建议先判①。**

## 2026-12-11（八十九）**那张 cooked `M_KKUTS` 里跑的就是转录的那支程式** ⇒ 嫌疑落在它外面

### 一、第一支排除：**我们没有另写一份「N·L → 明暗」**

| 读数 | 依据 |
|---|---|
| 那张父材质是一支 **`UMaterialExpressionCustom`**，而它的 body 就是转录的程式 | `PrepareRuntimeSharedMaterial.cpp:212`（建节点）、**`:275` `FString Program = OKRuntimeSharedMaterialProgram(Recipe);`**、`:300` `PS->Code = Code + Program;` |
| 所有 cb 常数**由宣告清单自动写出**（`cb{I}[{J}]` 逐格） | `:232-242`（先全部清 0，再按 `L.Uniforms` 每一项写回） |
| **step／feather 全族都在程式里**（不是硬阈值） | `KKUTSProgram.inl:438-441`（`cb0[14].z` − `cb0[14].w` ＝ `_1st_ShadeColor_Step` − `_Feather` 的平滑段）、**`:449-452`**（第二段同形，`cb0[15].x/.y`） |

⇒ **「我们少实作了那一族里的某几项」不成立** ⇒ **而协调者连带问的那份「宣告里有而图里没实作」的清单，
在这个结构下是空的**：**那张图不是手写的节点图，cb 是从宣告清单生成的**
⇒ **宣告里有的键一定有一格放它**（而它有没有被程式读到，由程式决定，不由我们决定）。

### 二、而嫌疑落在程式**外面**，有一个具体的候选

那支 Custom 节点的输出有两条接法：
```
:301  if (LitOnly) { Ed->BaseColor.Expression = PS; ... Roughness .55 / Specular .35 / 自订法线 }
:311  else        { Ed->EmissiveColor.Expression = PS; }
```
⇒ **`-LitOnly` 是另一组父材质**（`:155`「-LitOnly is its own set of parents」）
⇒ **B 线报的 `M_KKUTS`（没有 Lit 后缀）走的是 `EmissiveColor`** ⇒ **UE 不再打一次光**（这一支也排除）
⇒ **但它仍然要过 UE 的 tone curve。**

| 读数 | 依据 |
|---|---|
| **`ToneCurveAmount` 预设 1.0**，而注解写明「**Set ToneCurveAmount and ExpandGamut to 0.0 to fully disable tone curve**」 | 引擎 `Scene.cpp:438`、`Scene.h:1592-1593` |
| **人群场景刻意把它关掉** | `OKCrowdScene.cpp:498` `Post.ToneCurveAmount = FilmComparison ? 1 : 0`，并在 `:501` 把 `toneCurve=`／`expandGamut=` 印进 log |
| **而读卡器从不碰它** —— 它只动 `ColorGradingLUT`（显示滤镜） | `KKPreviewActor.cpp:12565-12671` 全族只有 `bOverride_ColorGradingLUT`／`ColorGradingIntensity` |

⇒ **所以读卡器的拍摄是过 filmic 曲线 ＋ ExpandGamut 的，而人群场景不是**
⇒ **而那种曲线只改「同一个亮度映到哪个阶」，不改分界在哪、也不改过渡宽度**
⇒ **这正是 B 线三条扫描线的形状**（分界中点与过渡宽度两侧**完全相同**、只有落差差 +6~12／+3~4 阶）。

**而这是候选不是定论，而且判它很便宜**：**把 `ToneCurveAmount` 与 `ExpandGamut` 设成 0 重拍**
⇒ **落差收敛 ⇒ 成因坐实**（而那时要讨论的是「读卡器该不该关它」，**那是产品预设，我不自己翻**）；
**不收敛 ⇒ 曲线排除**，嫌疑回到那一族参数的值（B 线正在对的 step 族）。
⇒ **而要注意方向**：S 曲线对阴影是压暗还是抬亮要**量**，不能从形状推
（我只敢说「它只动落差、不动位置」，那一点是可以从它的定义讲的）。

## 2026-12-11（八十八）**`cm_m_body`：名字是对的，用途不是** —— 我们把「合成用的材质」当成了交付材质

### 一、名字不是我们造的，而且与原作逐字同一条规则

| 侧 | 读数 |
|---|---|
| 我们 | `extract.rs:739` `bundle.material_named(if card.sex == 0 { "cm_m_body" } else { "cf_m_body" })` |
| **原作** | **`ChaControl.cs:8837`（KK）`string drawMatName = ((base.sex != 0) ? "cf_m_body" : "cm_m_body");`** |

⇒ **同一条规则、同一组名字** ⇒ **「我们自己按 sex 造了一个名字」那一支不成立。**

### 二、而原作那张是 **draw material**，不是 renderer 上的材质

`ChaControl.cs:8835-8848`：那个名字连同 `createMatName = "cf_m_body_create"` 一起交给
**`CustomTextureControl.Initialize(...)`** ⇒ **它是「合成身体贴图」用的那张材质**
（而 `sex==0 && exType==1` 时整组换成 `cm_m_ex_body_00`，`:8839-8844`）。
⇒ **而 renderer（`o_body_a`）上的材质是另一张** —— B 线实机读到 **`cf_m_body|KKUTS`**，
**而卡的 ME 颜色条目就是记在那个名字下**（c12：只有 `material=cf_m_body`，**完全没有 `cm_m_body` 那一条**）。

### 三、而我们这一侧只有一张，所以那张就被当成交付材质

新印行（`extract.rs:771-786`，`body draw mat=… replaced=…`）：
```
body draw mat=cf_m_body shader=Shader Forge/main_skin replaced=<none> …   （klara，女卡）
```
⇒ **`replaced=<none>`** ⇒ **身体 mesh 原本不带任何材质** ⇒ **我们不是覆写掉 renderer 的材质，
而是那张 draw material 是唯一来源** ⇒ **renderer 自己的材质从来没被读进来**
（`ExtractedMesh` 上也没有那个栏位）。
⇒ **所以**：**女卡两者同名（都 `cf_m_body`）⇒ 看起来对**；
**男卡 draw 是 `cm_m_body`、renderer 是 `cf_m_body` ⇒ 名字对不上 ⇒ 整组 ME 颜色被跳过**
⇒ **这解释了为什么这一笔只打到男卡**，与 B 线的资料一致（c01 女 610 条生效；c12 男 423 条、身体那两个 shade color 从未套用）。

### 四、修法形状**两条**，而我不替协调者选（因为代价不同）

| 修法 | 作用点 | 代价 |
|---|---|---|
| **①把 renderer 的材质读进来**（照 `head_body.rs:1035` 对其它部件的做法：`material_named(&part.material)`） | 结构正确，连 shader 家族一起对上 | **动的是交付的材质本身**；而 B 实机看到 body 跑 **KKUTS**（来自卡的 ME shader switch），若 renderer 那张的 shader 家族不同，交付的家族会变 ⇒ **要先量，不能盲修** |
| **②只在 ME 比对时做名字正规化**（`cm_m_body` → `cf_m_body`） | 窄，只影响查表 | 不修正「我们交付的是 draw material」这件事 ⇒ 治症不治因 |

⇒ **而协调者问「改那个名字会不会动到别的地方」，答案是会**：交付的材质名同时被
**ME float 查表**（`me_float` 的 key）、**ME 颜色查表**、**shader 家族的 recipe**（按 `AdditionalShader` 选父材质）
与**读卡器那一侧按名字找 MID**（B 线 grep 的就是那些名字）用到
⇒ **直接改名是共用面上的改动，不是一行修法** ⇒ **②窄而安全、①正确而要先量**，建议顺序是先②止血、再量①。

## 2026-12-11（八十七）**那条 alpha 在 KKUTS 里只做 clip** ⇒ 它不是线条的来源

### 一、逐行（`KKUTSProgram.inl`，而 `_MainTex` 是 **Texture16**，不是 Texture13）

**先更正一个我自己差点踩的陷阱**：那三个栏位是 **`{Name, Index, Sampler, Dim}`**
（`KKRuntimeSharedMaterial.cpp:25`）⇒ `{_MainTex, **16**, 13, 2}` 是 **Texture16／Sampler13**；
**照「第二个数字是槽」去追会追到 `_overtex3`**（`{_overtex3, 13, 12, 2}`）。

```
:19  r0.xyzw = Texture16.Sample(...)            // _MainTex：rgb 是底色，w 是那条 alpha
:21  r1.xyzw = Texture18.Sample(...)            // _AlphaMask
:25  r0.w = min(r0.w, r1.x)                     // alpha 与 _AlphaMask 取小
:26  r0.w = r0.w - cb0[53].x                    // cb0[53] = _Cutoff（offset 848 = 53*16）
:27-28  if (r0.w < 0) clip(-1.0);               // 丢掉这个 pixel
:30  r0.w = dot(r1.xy, r1.xy)                   // **立刻被覆写**
```
⇒ **`_MainTex` 的 alpha 在 KKUTS 下只是 alpha-test 的输入，不进任何着色项**
⇒ **协调者那一问的答案是：它不被用。**
⇒ **而推论是**：`cf_body_00_t`（RGB 纯白、笔画全在 alpha）**在 KKUTS 下不可能画出那些线**
⇒ **原作的身体 `_MainTex` 不是那张来源贴图，而是执行期合成出来的那张**
（KK 的 `CustomTextureControl` 把各层烘进一张 render texture）
⇒ **所以「我们合成一张 body.png」这件事本身是对的方向，而两侧要比的是合成**後**的 RGB。**

### 二、而「我们的 RGB −7.7 → 画面 −1.6」仍然是我们这一侧的事实，嫌疑换成那两层 overlay

底色之後，程式把两层叠上去，**而两层都是「往一个颜色拉」的 lerp**：
```
:52-55  r2 = Texture12.Sample(...)              // _overtex2，cb0[69] = _overcolor2（offset 1104）
        r0.w = r2.w * _overcolor2.w             // 权重 = 那层的 alpha × 颜色的 a
        r0.xyz = lerp(r0.xyz, r2.xyz*_overcolor2.xyz, r0.w)
:57-60  同样一段，Texture13 = _overtex3，cb0[70] = _overcolor3（offset 1120）
```
⇒ **若这两层在我们这一侧是「满版、几乎不透明」的，它们会把底色的线直接盖平**
⇒ **这正好能产生「贴图里有 −7.7、画面只剩 −1.6」的形状**，而它**只用我们自己这一侧的东西就能查**。
⇒ **下一步（我这侧可做）**：量我们交给 body 的 `_overtex2/_overtex3` 与 `_overcolor2/3`
（**存不存在、alpha 的分布、颜色的 a**）—— **而三支先写死**：
**两层都不存在或 a=0** ⇒ 不是它们，嫌疑回到底色合成的强度；
**存在而 a 很大** ⇒ **一笔有来源的缺陷**（我们多叠了原作没有的层，或叠错了值）；
**存在而 a 小** ⇒ 盖不平那么多 ⇒ 嫌疑回到合成。

## 2026-12-11（八十六）**`_ShadowColor` 那一支要更正**，而 `cm_m_body` 只有一个判断点

### 一、更正：**KKUTS 根本没有宣告 `_ShadowColor`**

| 读数 | 依据 |
|---|---|
| **KKUTS 宣告的是 `_1st_ShadeColor`（预设 0.75）与 `_2nd_ShadeColor`（预设 0.60）** | `KKUTSBindings.inl:11/14/185/189` |
| **KKUTS 的宣告里没有 `_ShadowColor`**（整份 0 笔） | 同上 |
| **而 `_ShadowColor` 是 ForgeSkin／main_skin 那一族的键**（宣告预设 0.628） | `ForgeSkinBindings.inl:81` |

⇒ **所以「原作的 KKUTS 上有 `_ShadowColor`，而我们的 cooked `M_KKUTS` 缺了这个项」这个说法要更正**：
**Unity 的材质会保留它换 shader 之前序列化的属性** ——
`cf_m_body` 原本是 main_skin（那一族有 `_ShadowColor`），**卡的 ME 把它换成 KKUTS 之後，
那个属性仍然留在材质上、但新 shader 不宣告它** ⇒ **KKUTS 读不到它** ⇒ **它是 inert 的残留。**
⇒ **而我们的 cooked `M_KKUTS` 没有那个参数，正是「照 KKUTS 的宣告建的」应有的样子**
⇒ **这不是缺口。**
⇒ **而这是候选不是定论**：我读的是**我们转录的那支 KKUTS**；若原作那一侧装的是**另一个版本的
ME shader 包**（它的 KKUTS 真的宣告了 `_ShadowColor`），结论就反过来
⇒ **B 线那侧可判**：**在原作里改 `_ShadowColor` 重拍，画面动不动** ——
**不动 ⇒ inert，我这支成立；动 ⇒ 它们那支 KKUTS 真的吃它。**

**而协调者那条规矩仍然成立，而且更强**：
> **一个「改 A 就让画面对了」的结果，在 A 本身已被证明忠实时，意味着缺的是别的东西**
⇒ 所以 264-179 那一趟**不能当修法**（把忠实的 `_1st/_2nd` 改坏去凑画面）—— **这一点不受上面的更正影响。**

### 二、`cm_m_body`：**只有一个判断点，而它就是卡的 sex**

```rust
// extract.rs:3206-3217
// ChaControl.Load: sexFemale selects p_cf_body_00 or p_cm_body_00.
if parsed_card.as_ref().is_some_and(|card| card.sex == 0) {
    let (male_meshes,_) = parsed_body.meshes_for_maindata("p_cm_body_00");
    ...
    eprintln!("ok-extract: selected male body prefab p_cm_body_00");
}
```
⇒ **我们选 `cm_` 的唯一原因是 `card.sex == 0`（男）** —— **没有别的路径会走到那个 prefab。**
⇒ **而它自己就印一行** ⇒ **B 线在 c12 的 CLI log 里 grep `selected male body prefab`**：
- **有那一行** ⇒ **我们把 c12 判成男卡**：若 c12 是女卡 ⇒ **一笔有来源的缺陷，而且远不止颜色**
  （整个身体 prefab、骨架、材质都会是男性那一套）；
- **没有那一行而材质仍叫 `cm_m_body`** ⇒ 那名字来自别处 ⇒ **换一个问题**。
⇒ **而原作那一侧用的是同一条规则**（`ChaControl.Load` 依 sexFemale 选）⇒
**若两侧的 sex 相同，两侧的 prefab 就该相同** ⇒ **「原作画 `cf_m_body`、我们画 `cm_m_body`」本身就说明
两侧对那张卡的 sex 判定不一致**，而这与 ME 颜色条目记在哪个名字下**是两件事**（协调者说得对）。

### 三、而 ME 颜色那条 raw 印行补上了（协调者要的三件之一）

`OK_ME_COLOR_RAW=1` ⇒ `ME-COLOR-RAW ot=.. coord=.. slot=.. material=.. key=.. property=..`
（`card.rs:1023-1033`，**印在那两个 `continue` 之後、写进 map 之前**，而**多印 `key=`**：
`me_mat_key(mat)` 才是我们实际比对用的东西，而这一问正是关於比对）。
**活性**：`lan` 上 **38 笔**（例：`material=cf_m_face_脸 key=cf_m_face_脸 property=overcolor2`）
⇒ **B 线可以直接跑 c01／c12 看那些颜色条目记在 `cf_m_body` 还是 `cm_m_body` 下。**
**而 `PART-NORMALS` 搬到 `OkMeshView` 那件已於 `3dec9f8c6` 落地**（含 part/role 与 `delivered=`／`count=`）。

## 2026-12-11（八十五）仪器搬家：**那道 ABI 不是读卡器跨的那一道**

### 一、我错在哪（而逻辑上它是对的，所以更该记）

我把 `PART-NORMALS` 放在 `ffi.rs` 的 **`ok_part_skin_palette`** —— **它确实是一道 ABI 边界**，
**只是不是读卡器跨的那一道**：
- 它的呼叫者是 **`KKRuntimeMesh.cpp:75/251/252`、`KKExactSkinning.cpp:127/128`**（我自己 grep 过）；
- **而读卡器拿部件几何走 `Session.PartAt(...)` → `OkMeshView`**
  （`KKPreviewActor.cpp:5683/5757/5836/5935`，我自己 grep 过）。
⇒ B 线那一趟 **0 行**，而它先排掉了两个假解释（**建置是对的**：lib → stamp → dll → **editor 目标真的重连**；
**旗标也到了**：同一个 `--launch-env` 里的 `OK_HEAD_DETAIL_TAKEN_OFF` 印出了自己的 arm 行）
⇒ **所以「0 行」是读数：那支函式根本没被呼叫。**
⇒ **规矩**：**把仪器放在「跨界那一刻」之前，先确认实机跨的是哪一道界** ——
**便宜的检查就是 grep 那支函式的呼叫者，看 `KKPreviewActor` 在不在里面。**

### 二、搬过去了，而两件照协调者钉的做

```
ok-extract: PART-NORMALS part=<名> role=<角色> verts=N normals=M delivered=sent|empty (null)
            count=matches|MISMATCH spread=..deg dirs=..
```
1. **带部件名与 role** —— 旧格式几个部件的行分不出来（**又一次「不具分辨力的栏位」，而这次是事前挡住的**）；
2. **`delivered=` 从新那一段自己读出来**：这条路的条件是 **`p.normals.is_empty()`**，
   **没有数量检查** ⇒ **不能照抄旧路的 `len()==n ? ptr : null`**，
   否则那一栏会印一个**在这条路上不成立**的判断。
   ⇒ **而「数量对不上」在这条路上不会被挡，它会照送** ⇒ 所以**另给一栏 `count=`**，
   **它答的是另一种风险，不是 null 与否。**
⇒ **这正是那条「一道门要比对两侧时，从对侧的档读出它的格式，不要在门里复述它」的同一个形状。**

## 2026-12-11（八十四）**重标与盘点，总整理**（这一节取代先前各版的零散更新）

### 〇、撤回一笔（协调者的读法，而我上一节把它记了下来）

八十三节第四段那句 **「我们的 luma −7.7、原作 0.0 ⇒ 我们的 RGB 多了一层结构」** —— **无效比较，撤回**：
**我们那张是合成後、原作那张是合成前**，不是同一个阶段。
⇒ **而拿掉它之後剩下的那一半更强，因为它只用我们自己这一侧的数**：
> **我们自己的 `body.png` 在那几条线上有 −7.7 的 luma 结构，而画面上只剩 −1.6（中线）／−4.5（肋弧）**
> ⇒ **我们的着色把我们自己贴图里已有的结构压平了。**
**而两侧 alpha 逐项相同（−16.2、同样 4 个）那一半仍然成立**（合成不动 alpha）。

### 一、盘点里要放在最前面的那一行

> **在这一族上，我们交付的材质值与原作逐位元相同；差异全在「那些值之後怎么被用」。**

四笔支撑（原本分开记，现在并成这一行）：
`_ambientshadowG` 的 **rgb 常数**（`ChaShader.cs:252`）、**阴影开时的 alpha**（`= depth`，`:253`）、
**`_shadowcolor` 换算 linear 後**（(0.630,0.640,0.747) → (0.354,0.367,0.517)）、
**kage 的 `_Color`**（c04：0.95089287, 0.9213291, 0.887217，与我们 CLI 的 tint 逐位元相同）。

### 二、现况（取代六十七／七十三节的盘点）

| 笔 | 现况 |
|---|---|
| 鼻梁暗带、眼线黑族（c07 c09）、c12 无眉毛 | **已修并验收**（`8c01fa0d9`，带−侧 0・+0.9；c09 (0,0,0) 逐位元） |
| **(丙)7 身体细线** | **归属第三次移动**：线项 → 贴图 → **我们的着色压平我们自己贴图里的结构**（−7.7 → −1.6） |
| **(丙)6a 背光皮肤太暗** | **已定位**（代入暖近白後腹部 255,230,224 对参考 255,228,223）；**修法问题改写成**：「**我们那张 cooked `M_KKUTS` 的 `_1st/_2nd_ShadeColor`，烘进去的值从哪来、该是多少**」—— **不要再问「推导 vs 固定」** |
| **(丙)6b 受光区色调＋胸口线＋眉色** | 未答；**地基**：受光脸部皮肤由材质参数决定且线性反应 |
| 眉毛蓝线 7 ＋ 淡紫 3（**一类三笔**） | **共同成因是阴影项**（三者的颜色来源都已确认）；**而错的各不相同**：眉毛错在**分界位置**、淡紫环错在**量** ⇒ **不声称一个修法解三个** |
| 白族 3（kage） | 未解释；**结构两侧一致**（同 mesh 同 UV）⇒ 等 B 线的 `PART-NORMALS` 交付侧读数 |
| 粉色亮面 | (丙)，已排除与阴影项有关 |
| 系统性 2 | 眼睑开合、色调 |
| **`_RampG`／`_RampGx` 静默无效** | **漏接，而裁决是现在不修**（两侧都用宣告的白 ⇒ 对画面无已知影响）；**处置是让它不要静默** |
| **我们 RGB 多一层结构** | **撤回**（无效比较，见上） |

### 三、已死的候选（**写明理由，别再复活**）

| 候选 | 怎么死的 |
|---|---|
| `_ambientshadowG` 值不对 | 与原作捏人路**逐位元相同** |
| 环境差异可解释这一族 | 代入参考那一组 ⇒ **0 收敛** |
| 我们没消费那一项 | 我们**有**（`max` 下限）；**而原作对它同样不反应** |
| ramp 不是同一份 | **两侧都 `_RampGx null`** |
| `*s == 0` 挡掉 kage 的 ME | **c01 记的就是 slot=0 且 switch 成功**；c04／c09 根本没有那一条 ⇒ **而那一行管的是 `me_color`，shader switch 走 `me_shader`**（别再怀疑同一行） |
| 我们把 kage 拆成 part ⇒ 成因 | 结构两侧一致 |
| 眉色 ×0.955 | **巧合**（原作 c12 `_Color` 也是 0.7、`_MainTex` 也 null） |
| 我们交的法线是均匀的 | 来源 **44.3°／65.0°**（`klara`；c12／c04 待 B 线用同一行仪器补） |

### 四、规矩（今天这一批已搬进 `Docs/MEASUREMENT_RULES.md`）

**四个面**（阶段／色彩空间／索引空间／状态）、**单边读数判不了案**、**仪器覆盖要可断言**、
**工具够不够取决於当下那一问**、**内容住在哪个通道不是细节**、**先看自己的码有没有量过**。

## 2026-12-11（八十三）颜色仪器的读数：**活性有了，而那两问我这侧答不满**

### 一、活性（先证明它会响，再报 0）

四张我自己的卡：`klara`／`qiu_wuji`／`luo_tianyi_2024` **colour=0、float=0**；
**而 `lan` 响了一笔**：
```
late colour write stage=me_color key=_color role= material=cf_m_face_00
    was=(0.981000,0.871536,0.807882,1.000000) now=(0.976471,0.929412,0.939331,1.000000)
```
⇒ **卡的 ME 把我们算出的肤色覆写成它自己写好的值** —— 正是这支仪器要抓的那一类。
⇒ **所以其余三张的「0 笔」是读数，不是仪器死掉**（这条规矩今天第三次用上）。

### 二、而那两问我这侧答不满，原因是卡：**我的卡不是 KKUTS**

| 问 | 我这侧能说的 | 为什么不满 |
|---|---|---|
| `_BaseColor` 0.955105（脸）vs 1.0（身体） | **四张卡上没有任何写入者**（ME 颜色、XML 预设都没写它）⇒ **它来自 bundle 材质自己的值**，**而「脸与身体不同」正是因为那是两张不同的材质** | `_BaseColor` 是 **KKUTS 的键**，而我的卡走 ForgeSkin ⇒ **我这边根本不会有那个键** |
| `_1st/_2nd_ShadeColor` 推导 vs 固定 | **我们没有推导式**（七十六节逐行）⇒ 值只可能来自**卡的 ME／XML 预设／bundle 材质**三者之一 | 同上：**要一张 KKUTS 的卡**才看得到那两个键被谁写 |

⇒ **结论的形状已经定了，缺的只是一张卡** ⇒ **仪器在 CLI 里，B 线跑 c01／c12 就有读数。**
⇒ **而「推导 vs 固定」这个二分我建议改写**：**两侧都是「写好的值」** ——
原作是**材质资产自带**（人物程式没有设定点，七十五节）、我们是**卡的 ME／XML 预设／材质自带**
⇒ **真正的问题是「两侧的那张材质是不是同一个 shader 的同一组键」**，而那是七十六节那个结构问题。

### 三、而我那个换算假设有了可判的判准

**`0.449／0.523 ≈ linear(0.70)／linear(0.75)`** ——
**仪器印的是「写进去的值」** ⇒ **若 B 线跑出 `now=(0.70…)／(0.75…)` 而实机 MID 读到 0.449／0.523
⇒ 换算存在於交付之後**；**若印出来就是 0.449／0.523 ⇒ 没有换算，那两个值本来就是这样写的**。
⇒ **在那之前它仍然是假设**（我在颜色那条路上找不到任何 sRGB→linear 转换）。

### 四、协调者点出的那一笔「方向相反」，照他说的单独记

**我们的 `body.png` luma −7.7、原作 `cf_body_00_t` luma 0.0（RGB 纯白）**
⇒ **我们的 RGB 多了一层结构而原作没有** ⇒ **与「线条不够深」方向相反** ⇒ **独立的一笔未答，不合进（丙)7。**
**而我补一句机制上的提醒（不是答案）**：我们那张是**合成後**的（肤色与 overlay 烘进 RGB），
**原作那张是合成前**的来源 —— **两者本来就不是同一个阶段的东西**
⇒ **要判它，得拿原作「合成後」那一张来比，而那一张我这侧没有。**

## 2026-12-11（八十二）法线三问：**来源有变化**，而「交付那一侧」现在有仪器了

### 一、第 1／2 问（已答，接八十一）

**我读的是 session 的 `mesh.normals`，不是 OBJ** ⇒ 协调者那句提醒成立并且已经避开：
**OBJ 没有 `vn` 只说明那个输出器不写它**（CLI 的 OBJ 从来不写法线），**与我们交付什么无关**。
读数（`klara`）：`cf_O_mayuge` **44.3°／42 个方向**、`cf_O_eyeline` **65.0°／114 个**。
⇒ **而 B 线要的 c12／c04 我这台机器没有那两张卡** ⇒ **那一行仪器已经在 CLI 里**
（`OK_DIAG` 的 `HDET … spread= dirs=`）⇒ **B 线用它自己那份 CLI 跑 c12／c04 就有**。

### 二、第 3 问：那个数**就是来源那一侧**

`HDET` 这一行印在**头部细节 mesh 刚载入、还没进我们任何处理之前**（`extract.rs:1703`，紧接着
`head_jobs.push`）⇒ **它读的就是原作 bundle 里那份 mesh 的法线** ⇒ **来源有变化（44.3°／65.0°），
不是均匀。** ⇒ **协调者三支里的第一支的前半成立**（来源有变化），
**而後半（我们交出去的是不是均匀）在今天之前没有任何一侧量得到。**

### 三、而「交付那一侧」的仪器这一刀补上了

`OK_PART_NORMALS=1`（`ffi.rs:1146` 那一点，**跨 ABI 的那一刻**）印：
```
ok-extract: PART-NORMALS verts=N normals=M delivered=yes|null (count mismatch) spread=..deg dirs=..
```
- **`delivered=` 那一格是关键**：那一行下面就是 `normals: if normals.len()==n { ptr } else { null }`
  ⇒ **数量对不上就送 NULL**，而那在画面上就是「整片同向」的极端版；
- **两条路都印**（`profile::say_once` → `eprintln!` ＋ `ffi_log`）⇒ **读卡器的 log 里读得到**
  （AGENTS.md 那条：`eprintln!` 在 UE 里一声都没有）；
- ⇒ **而这条路 CLI 走不到**（CLI 不经 FFI）⇒ **要 B 线在读卡器里跑**，而那正是它那三样工具读不到的那一格。

⇒ **三支的判别因此变成**：**来源 44.3°／65.0°（已量）vs 交付 `delivered=`／`spread=`（待 B 线）**
⇒ **交付是 null 或 ~0° ⇒ 第一支坐实**；**交付也是 44°／65° ⇒ 第三支（材质吃不吃法线）**，
**而那时「原作的眉毛自己产生不出那道分界」那一支也跟着被答掉** —— 协调者说得对：
**一个已排在前面的量测，顺手答掉了後面那一问。**

## 2026-12-11（八十一）那一族**只靠 `N·L` 取 ramp** 来变化，而**我们的法线是变化的**

### 一、那支 program 到底靠什么变化（`ForgeEyeWhiteLodProgram.inl`，全文 48 行）

```
:33-39  r0.w = dot(normalize(v3.xyz), normalize(cb1[0].xyz))     // N·L，cb1[0] = _WorldSpaceLightPos0
:40-41  r2.xy = mad(r0.ww, cb0[7].xy, cb0[7].zw); Texture1.Sample(...)   // 用 N·L 当 U 取 _RampG
:42     r0.xyz = mad(r2.xxx, lit, shadowed)                      // 明暗分界完全由 ramp(N·L) 决定
:43-45  r1 = _LightColor0*0.6+0.4;  r1 = max(r1, _ambientshadowG.xyz);  o0.xyz = r0.xyz * r1
```
⇒ **这支程式里唯一能在部件上「有空间变化」的东西就是法线**（`v3`，grep「normal」是 0 笔，
因为它以 `v3` 的形式出现 —— **一个名字上的陷阱，记一笔**）。
⇒ **而它确实取 `_RampG`**（`Texture1`，而那一张我们有绑）⇒ **这一族与 KKUTS 的 `_RampGx` 不同，别混。**
⇒ **所以「眉毛整条一个值」只可能来自：法线不变、或 ramp 查表退化、或那张材质不是这支程式。**

### 二、我们交的法线（新仪器 `normal_spread`，`OK_DIAG` 的 HDET 行）

| 部件 | verts／normals | **spread（离平均最大角）** | **方向数（5° 量化）** |
|---|---|---|---|
| `cf_O_mayuge` | 298／298 | **44.3°** | **42** |
| `cf_O_eyeline` | 364／364 | **65.0°** | **114** |
| `cf_O_noseline` | 90／90 | 46.2° | 58 |
| `cf_O_canine` | 42／42 | 172.4° | 32 |

⇒ **不是「整片同向」，也不是「没交法线」** ⇒ **协调者三支里的第二支**：
**两侧都变化 ⇒ 成因不在我们交的法线，范围要换。**
**而守门两端都钉了**：单一方向必须读 ~0°、±30° 的扇形必须读 28–32°、**空的必须报 0 个方向**
（「没交法线」与「全同向」是两个发现）。

### 三、而 B 线那个材质名给了下一个入口：**`_Flat`**

`M_KKUTS_**Flat**`／`M_ForgeEyeWhiteLod_**Flat**` 的 `_Flat` 是**脸部压平**那一支
（`KKRuntimeSharedMaterial.cpp:530-543`，`OKRuntimeFlatFaceParent`）：**顶点位移**，由 `ok.FaceFlatten` 控制，
**而读卡器是「live」⇒ 即使强度 0 也一直挂在 `_Flat` 父材质上**（`:534-535` 那段注解写明）。
⇒ **两个要问的（B 线那一侧）**：
1. **拍摄时 `ok.FaceFlatten` 的值是多少**；
2. **若把那几个部件换回不带 `_Flat` 的父材质重拍，眉毛的均匀会不会消失**
   ⇒ **会 ⇒ 那是我们自己的产品功能在改画面**（而且参考那一侧没有这个功能）；
   **不会 ⇒ `_Flat` 排除，回到「ramp 查表退化」那一支**（而那要看那张 cooked 图怎么取样 `_RampG`）。
⇒ **而这是候选，不是读数**：`_Flat` 的顶点位移在 `.uasset` 里（第四侧），**我读不到它动不动法线。**

## 2026-12-11（八十）两侧贴图的数（补报）、颜色版仪器，与**重标第三版**

### 一、两侧贴图：**三支里的第一支**（数字补报，先前只写在七十一节没报出去）

| 贴图 | luma | **alpha** |
|---|---|---|
| **原作 `cf_body_00_t`**（我们合成前，`origin=cf_body_00_t`，97534 B） | **0.0**（RGB 纯白） | **−16.2；低於 −10 的 texel 共 4 个** |
| **我们交付的 `body.png`**（352088 B） | **−7.7**；低於 −10 的 **0 个** | **−16.2；同样 4 个** |
| 我们的画面（B 线，c01 中线／肋弧） | **−1.6／−4.5** | — |
| 参考的画面 | **−33.6／−32.6** | — |

**而「中线／肋弧那两块」不需要另外量**：**整张贴图最深就是 −16.2**
⇒ **那两块不可能是 −30**（一个上界就够判这一支）。
⇒ **三支里的第一支：两侧贴图都浅，而参考画面是 −33.6 ⇒ 原作在着色里把它放大了。**
⇒ **（丙)7 剩下那一半是「压平在着色」，不是「缺贴图内容」** ——
**而 alpha 两侧逐项相同（−16.2、同样 4 个）**，所以「我们丢了内容」也排除掉了。

### 二、颜色版 late write（含协调者要求的那个条件）

- **清单明写**：`LATE_WRITE_COLOR_KEYS = [_BaseColor, _1st_ShadeColor, _2nd_ShadeColor, _ShadowColor,
  _Color, _shadowcolor, _ambientshadowG]`，**而守门第一支就断言「这七个都在清单里」**；
- **`_ambientshadowG` 同时加进浮点清单** —— 它**被当纯量 depth 讨论、被当颜色交付**，
  **一个问题不该因为落在另一半的清单上而问不到**（这正是那次 `late float write` 的教训）；
- 接在**两个颜色写入者**上：`me_color`（卡自己的 ME 颜色）与 `me_xml_defaults`（换 shader 的 XML 预设），
  **都带 `was=`**（「卡设了 0.955」与「卡把我们的 1.0 改成 0.955」是两个发现；无前值印 `was=none`）；
- **反面测试**：把 `_BaseColor` 从清单拿掉 ⇒ **`REVERSE=101`**，覆盖断言红并点名那个 key。
⇒ **跑那 12 张卡的那一侧就能一次答两问**：`_BaseColor 0.955105` 的来源、`_1st/_2nd_ShadeColor` 的来源
（而後者正好能钉死我那个 **`0.449/0.523 ≈ linear(0.70)/linear(0.75)`** 的假设）。

### 三、重标第三版（接七十六）

| 笔 | 内容 |
|---|---|
| **kage 结构两侧一致** | 同 mesh 同 UV、index 0／1，十二张卡；**协调者「我们拆成 part ⇒ 成因」的说法撤回** |
| **`*s == 0` 升为白族／淡紫族主嫌** | `accessories.rs:1300`；**候选，待 B 线两笔读数** |
| **ramp 漏接但不修** | 两侧都用宣告的白 ⇒ **对画面无已知影响**；处置是**让它不要静默**，排到主线之後 |
| **0.955 是巧合、已排除** | 留在帳本不删 |
| **`_shadowcolor` 两侧同值**（转 linear 後逐位元） | 又一笔「我们是忠实的」 |
| **先看自己的码有没有量过** | 协调者的：**在推测我们和原作「结构不同」之前，先看我们自己的码有没有量过它**（kage 那段注解、`cf_O_canine` 同形） |

## 2026-12-11（七十九）kage：**mesh 与 UV 就是原作那一份**，差在「拆成 part」与 recipe

### 一、我们怎么做出 kage（`head_body.rs:114` 起，逐行）

```rust
let mut shadow = stroke.clone();                                   // ← eyeline 的**同一份 mesh**
shadow.name = format!("{}_kage", stroke.name);
let from_renderer = source.renderer_material_slot(&stroke.renderer_ids, 1);   // ← renderer 的**第 1 个材质槽**
shadow.mat = from_renderer.or_else(|| source.material_named("cf_m_eyeline_kage"));
shadow.texture_png = None; shadow.runtime_textures.remove("_MainTex");        // ← 刻意拿掉 _MainTex
```
⇒ **第 1 问**：我们的 kage **不是另造的几何** —— 它是 **eyeline 的 clone ＋ 那个 renderer 的第 1 号材质**，
**也就是原作「同一个 renderer 的第 2 个材质」那一份**，只是**我们把它画成一个独立 part**。
⇒ **第 2 问已经有量过的读数，就写在那段注解里**（2026-12-11 的一次探针）：
**index 0 = `cf_m_eyeline_00_up`、index 1 = `cf_m_eyeline_kage`、再往下没有，十二张卡都如此**
⇒ **同一份 mesh、同一组 UV、第二个材质槽** ⇒ **与原作结构一致。**
⇒ **而 `_MainTex` 我们是刻意拿掉的** ⇒ **与 B 线量到的原作 `_MainTex null` 一致**（c01）。
⇒ **所以协调者三支里的第一支成立：mesh／UV 相同，只是拆成两个 part。**

### 二、而剩下的那一半（第 3 问）是 recipe，而它有一个具体的嫌疑

- 我们的 kage **沿用那个 slot-1 材质自己的 shader** ⇒ **它是哪一支，取决於那张材质被 ME 换过没有**；
- **而 B 线量到原作那一侧是 KKUTS（c01）／KKUTSeyew（c12）** ⇒ **原作那张材质被 ME 换过**；
- **而我们的 ME 套用有一个槽的条件**：
  ```rust
  // accessories.rs:1300
  if *t == 4 && *coord == 0 && *s == 0 && *material == name {      // ← s 必须是 0
  ```
  ⇒ **若卡的 ME 条目把 kage 记在 slot 1，这个条件会把它整条挡掉**
  ⇒ **那样我们的 kage 就留在原本的 `toon_eyew_lod0`，而原作在 KKUTS** ——
  **而那正好是白族／淡紫族那一组的形状**（我们那条路交付 `white × _Color`）。
- **而这是候选、不是读数**：`s` 在那个键里的语义我还没有从 `card.rs` 的 parser 确认，
  **而我手上没有那 12 张卡，所以我验不了**（`parse_material_editor_colors`，`card.rs:992`）。
⇒ **要两件读数才定案，两件都在 B 线那一侧**：
  ① **那些卡的 ME 条目里，kage 那张材质记的 slot 是 0 还是 1**；
  ② **我们实机那个 kage part 的 recipe／shader 是什么**（若是 `toon_eyew_lod0` 而原作是 KKUTS ⇒ 成因坐实）。

### 三、今天的两笔结案一并记

- **眉色那个 0.955 是巧合，已排除**（原作 c12 的 `_Color` **也是 0.7**、`_MainTex` **也是 null** ⇒ 两侧同积）
  —— **留在帳本当「已排除的巧合」，不删**；
- **原作 `_shadowcolor` (0.630,0.640,0.747) 转 linear ≈ (0.354,0.367,0.517) ＝ 我们阴影开时那个 MID 的值，
  逐位元相同** ⇒ **又一笔「我们是忠实的」**。
  ⇒ **规矩**：**两侧数字对不上时，先问它们是不是同一个色彩空间**（这一笔未换算前看起来差 0.28）。
  **而这一条我今天也用过一次**：`0.449／0.523` ≈ `linear(0.70)／linear(0.75)` —— 当时我标成假设，
  **现在它多了一个同形的实例，但仍然没有被证实**（那条路上我找不到转换）。

## 2026-12-11（七十八）**撤回 ramp 那个成因**，而那个选单的静默无效是**漏接**

### 一、撤回（我上一节写成了成因，现在作废）

七十七节的「**第一支成立：原作是渐层、我们是白 ⇒ 6b 的成因**」**不成立，撤回**。
B 线量了原作那一侧（264-181）：**body 与 face、两张卡都是 `_RampGx null`**
⇒ **原作也什么都没绑、用的就是 shader 宣告的预设白** ⇒ **两侧相同，ramp 不是 6b 的成因。**
⇒ 我那两小问（我们的白怎么绑的／原作 `_RampG` 的内容）**一并撤回，不留在待办里。**
**而仍然成立的读数**：游戏的全域 ramp 确实是 **256×4、474 B、sha1 `0B120119CA1119D8`** 的阶梯，
**而 KKUTS 不吃它** —— 这是事实，只是**它不解释 6b**。

### 二、重标加三笔

| 笔 | 内容 |
|---|---|
| **ramp 候选死掉** | 两侧都 `_RampGx null` ⇒ 相同 |
| **`_RampG`／`_RampGx` 的静默无效** | 见第三节，**是一笔独立的产品缺陷，与 6b 无关** |
| **「未核就标未核」** | 协调者的：**往下传的「原作那一侧是这样的」，若没有读数，一律标未核**（今天第七次推错，而「toon 都用 ramp」听起来比前六次更像常识 ⇒ **更危险**） |

### 三、那个选单：**漏接**（而修法有一个限制）

```cpp
// KKPreviewActor.cpp:12183   按键过滤：没有 `_RampG` 的材质直接 return，连 Slots 都不加
if (!Parent || !Parent->GetTextureParameterValue(FMaterialParameterInfo(TEXT("_RampG")), Current)) return;
```
- **KKUTS 的身体与脸只有 `_RampGx`**（`KKUTSBindings.inl:171/327`）⇒ **永远被这一行跳过**；
- **全树没有任何地方写 `_RampGx`**，也**没有一行说「KKUTS 不适用 ramp」** ⇒ **不是刻意排除**；
- **而系统别处是知道 `_RampGx` 的**（`lib.rs:283-290` 的 `KKUTS_EXTRA_TEXTURE_SLOTS`）
  ⇒ **这一支只是没跟上** ⇒ **判定：漏接。**
- **两个呼叫端的行为不同，而这是它为什么「静默」**：
  - 产品扫描那条**会报错**：`ProductRampSlots<=0` ⇒ `"No material exposes _RampG"`（`:12232-12237`）；
  - **而读卡器的 ramp 选单忽略回传值**（`OKGalleryLightingControls.cpp:571` 只呼叫、不看 `Slots`）
    ⇒ **选单静默**，而且**静默地只换一部分**（头发／眼睛若在 Forge 家族会变、身体不变）
    ⇒ **最糟的那种**：使用者看到画面有变，於是以为整个角色都换了。

**而修法的方向有一个限制，先讲明再排**：**原作的 `_RampGx` 是 null** ⇒
**预设绝不能改成「把游戏 ramp 绑上去」**（那会让我们比现在更不像原作）。
⇒ 这一刀只该做两件：**让那个选单也能写到 `_RampGx`（使用者主动选了才写）**，
以及**让 Gallery 那条把覆盖不到的部件讲出来**（现在是静默）。
⇒ **照协调者的指示，我没有动它。**

## 2026-12-11（七十七）**原作的 ramp 是 256×4 的阶梯，而 KKUTS 那一侧我们给的是宣告预设白**（**第三节的成因结论已於七十八撤回**）

### 一、内容量到了（照 `_LineMask` 那一套给身分）

| | 值 |
|---|---|
| **原作／游戏的全域 ramp**（`configured_ramp_png`，`rampId` 选的那一份） | **256×4，474 bytes，sha1 `0B120119CA1119D8`**，内容是**左黑右白的 toon 阶梯** |
| 我们交付它的键 | **`_RampG`**（`KKRuntimeMaterial.cpp:318`） |
| **而 KKUTS 要的键** | **`_RampGx`**（槽 24），**宣告预设 `"white"`**（`KKUTSBindings.inl:327`） |
| **谁绑 `_RampGx`** | **没有人**（全树只有绑定表与 `KKUTS_EXTRA_TEXTURE_SLOTS` 那份名单） |
⇒ **B 线在实机看到的 `T_white(1x1)` 就是那个宣告预设** —— **不是「本来就该白」，是没人绑** ⇒
**我们在 KKUTS 的身体与脸上等於没有 ramp**，而 toon 的受光明暗主要由 ramp 决定。
⇒ **协调者两支里的第一支成立**：**原作是渐层、我们是白** ⇒ **6b 的成因**，
**而修法是「让它绑对」，不是改参数。**

### 二、而修法有一个必须先确认的点（所以我没有直接落）

`_RampG`（ForgeSkin，槽 12）与 `_RampGx`（KKUTS，槽 24）**是不同 shader 的不同槽**，
取样方式要从 `KKUTSProgram.inl:195` 那一行的 UV 来源确认**是否与 ForgeSkin 同一种座标**
（Forge 那侧是 LdotN 当 U）。**同一张图绑到用法不同的槽上，会得到另一种错**。
⇒ **而 B 线正在试 `render_style` 切换（载入游戏 ramp 再重拍）** ⇒ **它答画面、我答内容与绑定**，
两边对上再落那一刀。

### 三、那个 0.955105（协调者的 ②）

**全树没有这个常数**（`0.955` 只在 `texture_bake.rs:281` 一个**门槛判断**里，与颜色无关）
⇒ **它不是我们写死的值** ⇒ 来源与 `_1st/_2nd_ShadeColor` 同一族：
**卡自己的 ME 颜色**（`accessories.rs:1297-1311`）或 **ME shader XML 预设**
⇒ **身体是 1.0，正是因为那张材质没有对应的 ME 条目**（逐材质比对）。
⇒ **要钉死是哪一个，仍然要那支「颜色版 late write」**，而它要在有那 12 张卡的那一侧跑。

### 四、盘点加一句地基（协调者的 ③，照收）

> **受光脸部皮肤确实由材质参数决定、而且线性反应**（`_BaseColor`／`_GI_Intensity`／`_LightColor0` 有效，
> `_Unlit_Intensity` 无效）⇒ **6b 从「不知道由什么决定」变成「由材质决定，而我们还没找到对的那一个」。**

## 2026-12-11（七十六）阴影色：**「固定 vs 推导」这个形状不成立**，而真正的问题在 shader 本身

### 一、重标加两笔

| 笔 | 依据 | 范围 |
|---|---|---|
| **`_ambientshadowG` 整条结案**（三支全死） | **(文)＋(实)** 两侧 | 不留半开候选 |
| **（丙)6 拆成 6a／6b，而 6a 已定位** | **(实)** B 线代入（腹部差 1–2 阶） | 6a＝背光皮肤太暗；6b＝受光色调＋胸口线＋眉色，**未答** |

### 二、我们那两个值是谁写的（逐行）

```rust
// accessories.rs:1297-1311   卡自己的 MaterialEditor 颜色，按材质名比对，**无白名单**
for ((t, coord, s, material, prop), value) in &card.me_color {
    if *t == 4 && *coord == 0 && *s == 0 && *material == name {
        let requested = if prop.starts_with('_') { prop.clone() } else { format!("_{prop}") };
        mat.colors.retain(|existing, _| !existing.eq_ignore_ascii_case(&requested));
        mat.colors.insert(key, *value);      // ← 任何 key，含 _1st/_2nd_ShadeColor
    }
}
```
⇒ **我们没有「从卡的某个欄位推导阴影色」的式子** —— 三个可能的来源都是**别人写好的值**：
**卡自己的 ME 颜色**（上面这段）、**ME shader XML 预设**（`accessories.rs:844-853`）、
**bundle 材质自带的颜色**。
⇒ **所以「他们固定、我们推导」这个形状不成立**；B 线看到的「逐卡逐 MID 不同」，
**正是卡自己的 ME 资料逐卡逐材质不同**。

### 三、而原作那个值也是「写好的」，这把问题逼到 shader 本身

- **原作人物程式没有任何地方设身体的 `_ShadowColor`**（七十五节；全 decomp 只有 Studio 道具用的）
  ⇒ **它是材质资产自带的常数** ⇒ **逐卡相同 (1,0.896,0.836,1) 正是这个形状。**
- **而两侧的键根本不是同一组**：`_ShadowColor` 是 **main_skin 那一族**的属性；
  **KKUTS 没有这个键**，它有的是 `_1st/_2nd_ShadeColor`（而 ramp 也换成 `_RampGx`）。
⇒ **真正要先答的是一个结构问题，而它只能在 B 线那一侧量**：
> **参考那张 `cf_m_body` 的 _shader_ 名字是什么？**
> （`cf_m_body` 是**材质名**，ME 换 shader 之後材质名不变 ⇒ **材质名相同不代表 shader 相同**。）
- **参考也是 KKUTS** ⇒ 两边同一支 shader、而值不同 ⇒ 回到「谁写了那些值」；
- **参考是 `Shader Forge/main_skin`（没换）而我们换成了 KKUTS** ⇒ **那才是 6a／(b) 的共同成因**，
  而且一次解释三件事：阴影色的键不同、ramp 的键不同、我们对那些量的反应与原作不同。
⇒ **而这一支与我们自己的记录冲突，要讲明**：`accessories.rs:1115` 的注解写著
「12 KK cards … every KKUTS body's values match the reference after it」(ledger 264-10)
⇒ **当时的证据支持「原作也换到 KKUTS」** ⇒ **两笔证据冲突，我不选，交给那一问的读数。**

### 四、修法先不要落（理由是 B 线自己的读数）

**我们的值逐 MID 不同** ⇒ **一刀全设成同一个常数是错的修法**；
而「改成原作的推导式」也不成立 —— **原作那一侧没有推导式，它是材质自带的常数**。
⇒ **在第三节那一问答完之前，这一族没有正确的修法可落。**

## 2026-12-11（七十五）**ramp 那一族名字不同，而 KKUTS 那个槽我们从来没绑过**

### 一、`_ambientshadowG` 整条结案（三支都死，收成一笔）

| 支 | 结果 |
|---|---|
| ①我们的值不对 | **死**：与原作捏人路**逐位元相同**（`ChaShader.cs:252-253` ＋ `Character.cs:340-341`） |
| ②两侧环境差异可解释这一族 | **死**：代入参考那一组後**三项 0 收敛**（B 线 264-177） |
| ③我们没有消费那一项 | **死**：我们**有**消费（`cb0[54]`，`KKUTSProgram.inl:257/259/262/286`），而它是 `max` 下限；**而原作对它同样不反应**（B 线 264-178）⇒ **两侧都不消费（在那些像素上）** |
⇒ **那个全域与皮肤／线条／眉色无关，整条收掉，不留半开的候选。**

### 二、而 ramp 这一族**不是命名差异**（这一笔是今天最强的候选）

| 读数 | 依据 |
|---|---|
| 我们把 ramp 交付成 **`_RampG`** | `KKRuntimeMaterial.cpp:318`（`Add(TEXT("_RampG"), V.ramp_png, …)`） |
| **ForgeSkin 确实吃 `_RampG`**（全域那一份，`Config.EtcData.rampId` → `ChaShader.ChangeRampTexture`） | `ForgeSkinBindings.inl:43/65`、`Character.cs:284/334` |
| **而 KKUTS 没有 `_RampG`**：它宣告的是 **`_RampGx`**（槽 24，**宣告预设 `white`**）与 `_RampGx_ST` | `KKUTSBindings.inl:97/171/327` |
| **而 KKUTS 真的取那个槽**：`Texture24.Sample(Sampler13, …)` | `KKUTSProgram.inl:195` |
| **而全树没有任何地方绑 `_RampGx`** —— 它只出现在绑定表与 `KKUTS_EXTRA_TEXTURE_SLOTS`（那条路只在**材质自己指名**一张贴图时才会带），**没有「退回全域 ramp」的路** | `lib.rs:283-290` 的名单；全树 grep 无其他写入者 |

⇒ **候选（强，而且与所有读数相容）**：**在 KKUTS 的身体上，我们的 ramp 取到的是宣告预设的白**
⇒ **没有 toon 的明暗渐层** ⇒ **皮肤整体偏暗／笔画被压平／对环境项不敏感**，三件都是这一个形状。
⇒ **而它正是协调者点出的那个「唯一的另一处参数名不对应」** —— **不是良性的。**
⇒ **判别很便宜，在 B 线那一侧**：**读实机那张 `MID_M_KKUTS_*` 上的 `_RampGx` 绑了什么**
（空／白 ⇒ 候选成立；绑着一张真的 ramp ⇒ 候选死，而那时要问它是哪一份）。
⇒ **而我这一侧还没答的**：**原作的 KKUTS（MaterialEditor 那支）把什么喂给 `_RampGx`** ——
那要读 ME 的 shader 包，不是 decomp，**我还没读，所以这一半是空的。**

### 三、`_ShadowColor` 那一问的两半

- **原作那一侧**：**人物程式里没有任何地方设身体材质的 `_ShadowColor`** ——
  全 decomp 只有 Studio 的 `ItemShader._ShadowColor`／`ItemComponent.cs:187/279`（道具用）
  ⇒ **参考那个 (1, 0.896, 0.836, 1) 是材质资产自带的值**（不是卡、不是场景）。
- **我们这一侧**：`_1st/_2nd_ShadeColor` 的三个可能写入者见七十三节，**而 0.449／0.523 仍未定到是哪一个**
  ⇒ **要那支颜色版的 late write**（现有那支只管 float），**而它要在有那 12 张卡的那一侧跑**。

## 2026-12-11（七十四）**撤回那笔排除**，而「我们没消费它」也不成立：它是一个 `max` 下限

### 一、撤回（我上一笔已经写进去了，现在作废）

七十三节那张盘点里的 **「新：对照条件不一致 ⇒ 量化成一笔有数的排除」** —— **不成立，撤回**。
B 线把 `_ambientshadowG` 代成参考那一组（rgb 0.502³、alpha 0.782）重拍，**三项一个都没往参考靠**
（c12 眉上皮肤 (231,206,211) → (229,201,204)，参考 (250,231,236)；眉毛本体不变；
c01 中线／肋弧 −1.6／−4.5 → −1.6／−5.1，参考 −33.6／−32.6），而那一趟是乾净的。
⇒ **「因此那些着色差异可归因於它」死掉**（那是协调者的推论，被代入推翻）。
⇒ **而两笔读数存活、不动**：**我们的值与原作捏人路逐位元相同**（七十二）、
**参考是 Studio 灯光下拍的、两侧那个全域确实不同**。

### 二、而新候选「我们没有消费那一项」**也不成立**，而真正的形状解释得了那个 0

| 读数 | 依据 |
|---|---|
| **KKUTS 宣告它**：`{TEXT("_ambientshadowG"),0,864,4,0,0}` ⇒ **`cb0[54]`** | `KKUTSBindings.inl` |
| **而程式读它 4 次** | `KKUTSProgram.inl:257/259/262/286` |
| **决定性的那一行：`r7.xyw = max(r5.xyz, cb0[54].xyz)`** | `:286` |

⇒ **环境阴影色在这支程式里是「着色结果的下限」（`max`），不是一个乘法。**
⇒ **一个下限只在被它夹到的地方生效** ⇒ 代成 0.502 之後，**只有着色值本来低於 0.502 的像素会动**
—— 而那正是 B 线量到的**头发外缘那 14k 像素**；**脸、眉、胸口的皮肤本来就亮於 0.502，所以一点都不动。**
⇒ **所以那个 0 不是「我们没吃」，是「这一项在那些像素上本来就不该起作用」** ——
**两侧的读数因此一致**：B 线从画面量、我从码读，同一个答案。
⇒ **而它顺带排除掉一件事**：**这一项不可能解释亮部皮肤的 20 阶差**（下限夹不到亮部），
**无论两侧的值差多少倍** ⇒ **那 18× 的 rgb 差，对这一族本来就是无关的量。**

**适用范围**（照我自己的规矩标）：这是 **(文)**，而且读的是**转录的那支 program**；
实机走 cooked `M_KKUTS` 的图（第四侧）⇒ **严格说未证实**。
**而 B 线的代入实验与它一致**（只有深阴影像素动）⇒ **两条独立的路同一个答案**，所以我当它成立，
并在这里写明它是怎么成立的。

### 三、⇒ 盘点那一行改写

| 先前（七十三） | 现在 |
|---|---|
| 「新：对照条件不一致 ⇒ 量化成一笔有数的排除」 | **撤回**。存活的是两笔读数（值相同／环境不同），**而「因此解释了那一族」已被代入推翻** |
| （无） | **新增**：**`_ambientshadowG` 是 `max` 下限 ⇒ 它与亮部皮肤那一族无关**，两条独立的路一致 |

⇒ **（丙)6 色调、眉色 ≈0.95、（丙)7 的压平** 三笔**全部回到未答**，而**少了一个候选**。

## 2026-12-11（七十三）`_1st/_2nd_ShadeColor` 的来源（能定的与不能定的），与**重标第二版**

### 一、我们那两个值：三个可能的写入者，而我这台机器定不了是哪一个

| 写入者 | 写什么 | 依据 |
|---|---|---|
| 我们的 recipe 预设 | `_2nd_ShadeColor` **0.6** | `accessories.rs:1123`（注解自己写著「our recipe default」） |
| **ME shader XML 预设**（卡切到 KKUTS 时） | `_2nd_ShadeColor` 0.6 → **0.75**；脸的 `_1st_ShadeColor` 0.75 → **0.85** | `accessories.rs:1123-1127`、`oklib.rs:1671-1674` |
| 卡自己的 ME 颜色 | 任意（**无白名单**，同 `apply_me_floats`） | `accessories.rs:1079-` |

⇒ **B 线量到的 0.449／0.523 不是我们的 recipe 预设（0.6／0.75）** ⇒ 来自後两者之一。
⇒ **而一个算术上的巧合值得记下，但它是假设、不是读数**：
**sRGB→linear(0.70) = 0.448**、**linear(0.75) = 0.5225** ⇒ 与 0.449／0.523 几乎逐位元
⇒ **候选**：那两个值是「0.70／0.75 的线性表示」。**而我没有在材质颜色那条路上找到这个转换**
（`KKRuntimeMaterial.cpp` 的 `SRGBToLinearTable` 是**贴图像素**用的）⇒ **未证实，不要当结论。**
⇒ **要定案需要一支「颜色版的 late write」**（现有那支只管 float）⇒ 那是下一刀，
**而它要在有那 12 张卡的那一侧跑**（我的卡不做 ME 换 shader，`KKUTS` 0 笔）。
⇒ **原作那侧的 `_ShadowColor (1, 0.896, 0.836)` 我没有对应的键可对**
（协调者已指出：我们的 `M_KKUTS` 没有 `_ShadowColor`）⇒ **逐键硬对在这里没有意义**，
而「它是不是 Studio 场景给的」这一问要等那支颜色仪器或 B 线的场景 dump。

### 二、重标第二版（七笔新的，接六十六那张表）

| 笔 | 依据 | 适用范围／更正 |
|---|---|---|
| **读卡器是 editor build**（`UnrealEditor -game`） | **(实)** B 线 log | ⇒ 六十五那条「game 目标 ⇒ 被编掉」**理由作废**，结论仍成立（真因是 cooked-parent 条件） |
| **实机 parent 是 `M_KKUTS`** | **(实)** B 线列举 | ⇒ 「身体是 ForgeSkin」**只对我的卡成立**；**逐卡而定** |
| **(丙)7 第三次换位**：线项 → 贴图 → **着色对 alpha 的用法** | **(交)** 两侧贴图 ＋ **(实)** 画面 | 两侧 alpha 逐项相同 ⇒ 内容没丢 |
| **`_ambientshadowG` 0.26 是 fallback，不是我们算的** | **(文)** `configured_shadow_depth` ＋ `Character.cs:340` | **协调者自己的更正**；**一个被转述多次的「我们算出 X」，其实是「X 是预设值」** |
| **「强制成 1 ≈ 3.85 倍」作废** | **(实)** B 线 | 分母用的是 fallback；正确是 **alpha 1.000 vs 0.782（1.28×）**，主差在 **rgb（≈18×）** |
| **参数名不一一对应**（我们 `M_KKUTS` 无 `_ShadowColor`） | **(实)** B 线 | ⇒ **逐键对照只在两侧都有那个键时才有意义** |
| **参考是在 CharaStudio 拍的** | **(实)** B 线 ＋ **(文)** `SceneInfo.cs:163/166` | ⇒ **一笔新的「对照条件不一致」**，不是缺陷也不是画风决定 |

### 三、盘点重述（第二版，接六十七）

**关掉的（今天）**：鼻梁暗带、眼线黑族、c12 无眉毛（已修）；**(丙)7 的「线项」那条链**（结案，换位）。
**剩下的，而今天多了一个分类轴**（协调者点出的，值得写死）：

> **今天关掉的都是贴图主导的；仍然开着的全部是着色主导的。**
> 而那个分布本身就是「对照环境不同」这个候选的证据。

| 笔 | 现况 |
|---|---|
| **眉毛蓝线 7 ＋ 淡紫 3**（合成一笔） | (丙)，着色主导；**色相对、量与位置错** |
| **白族 3**（kage） | (丙)，**仍未解释**；kage 那一刀是下一个动作 |
| **(丙)6 色调 12 张**（皮肤暗约 20 阶） | (丙)，着色主导；**今天第一次有数字** |
| **(丙)7**（身体细线） | **换位到「着色对贴图 alpha 的用法」**：贴图 alpha 两侧相同（−16.2），我们画面 −1.6、参考 −33.6 ⇒ **原作在着色里放大** |
| **眉色 ≈0.95** | 待 B 线的代入实验；**我那条机制问已由协调者正式取消** |
| **粉色亮面** | (丙)，已排除与阴影项有关 |
| **系统性 2** | 眼睑开合、色调 |
| **新：对照条件不一致** | **参考在 Studio（`_ambientshadowG` 0.502/0.782）、我们在捏人（0.019,0.027,0.039/0.218）** ⇒ 裁决：**不改产品、不重拍**，量化成一笔有数的排除 |

**而那句产品话不变**：无阴影画风把原作 `_shadowcolor` 画的那道笔画整条关掉，影响 7 张脸；
**而「关掉」只是一半**（打开後我们画成全域满强度）。

## 2026-12-11（七十二）`_ambientshadowG`：**原作自己的两条路就不同，而我们逐位元等於捏人路**

### 一、捏人／人物路（KK `Assembly-CSharp`，逐行）

```csharp
// Manager/Character.cs:338-342
if (shadowD) {
    shadowDepth = Config.EtcData.shadowDepth;          // system.xml 的 <shadowDepth>
    ChaShader.ChangeAmbientShaodwColor(shadowDepth);
}

// ChaShader.cs:250-255（原作的拼字就是 "Shaodw"）
public static void ChangeAmbientShaodwColor(float depth)
{
    Color value = new Color(0.019f, 0.027f, 0.039f);   // rgb：硬常数
    value.a = depth;                                    // alpha = depth，**不是 1 − depth**
    Shader.SetGlobalColor(_ambientshadowG, value);
}
```
⇒ **rgb 是那三个常数、alpha 是 `shadowDepth` 本身**（这台机器 0.2179487 ⇒ **0.218**）。
**全 decomp 里只有这一个呼叫者**（另一个是 VR 的同一支）。

### 二、Studio 路（KK `CharaStudio_Data\Assembly-CSharp`，逐行）

```csharp
// SceneInfo.cs:163   場景的环境阴影颜色，预设灰 128
ambientShadow  = Utility.ConvertColor(128, 128, 128);   // 128/255 = 0.50196 ⇒ **0.502**
// SceneInfo.cs:166   而深度的预设是同一个 system.xml 的值
ambientShadowG = Manager.Config.EtcData.shadowDepth;
// SystemButtonCtrl.cs:1143（B 线读的）  a = 1 - ambientShadowG  ⇒ 1 − 0.2179487 = **0.782**
```
⇒ **Studio 的 rgb 是场景参数（预设灰 128 ＝ 0.502，而且使用者可调：`icAmbientShadow`）**，
**捏人路根本没有这个参数**（那里是硬常数）；
⇒ **而 alpha 两条路用的是同一个 `shadowDepth`，只是约定相反**（`depth` vs `1 − depth`）。

### 三、⇒ 三支里的第一支成立

| | 原作捏人路 | 原作 Studio 路 | 我们 |
|---|---|---|---|
| rgb | **(0.019, 0.027, 0.039)** 常数 | **0.502** 场景参数（可调） | **(0.019, 0.027, 0.039)** ⇒ **等於捏人路** |
| alpha | **`depth` = 0.218** | **`1 − depth` = 0.782** | 阴影开 **0.218** ⇒ **等於捏人路**；**产品预设强制 1** |

- **我们交付的值与原作捏人路逐位元相同** ⇒ **没有第二次反转、没有 bug**
  （协调者第二支证伪；而那个 0.218／0.782 是**同一个数的两面**，两侧都没算错）；
- **参考那一组 (0.502,…,0.782) 只可能来自 Studio** ⇒ **差异是「参考在 Studio、我们在捏人」**
  ⇒ **归属是「对照条件不一致」，不是缺陷**（而决定权回到使用者那句「同一个场景语义」）；
- **而 rgb 那 13–26× 的差，是原作自己两条路之间的差** —— 不是我们与原作的差。
- **仍是我们自己的产品选择的那一半**：**无阴影画风把 alpha 强制成 1**（1 vs 捏人路的 0.218），
  **这一笔与参考用哪条路无关**，照旧挂在那条「要被看见」的排除上。

## 2026-12-11（七十一）**两侧贴图量完了**：内容两侧相同，所以差在「怎么用它」

### 一、仪器差点答成反话（自己抓到）

我把原作那张 `cf_body_00_t` dump 出来（`OK_TEXSRC_DIR`，并**标明 origin**，免得悄悄量到纯色回退），
第一次量到 **`deepest=0.0`** —— 而 **97534 bytes 的 2048² 不可能是纯色** ⇒ 去看了图：
**它的 RGB 是纯白，笔画全在 alpha 里**。
⇒ **若照原样报，我会说「原作的贴图没有笔画」，而那张贴图除了笔画什么都没有。**
⇒ 仪器改成 **luma 与 alpha 都量**，并写进注解：**内容住在哪个通道，不是单位的细节。**

### 二、读数（同一单位：亮度减 11×11 邻域均值）

| 贴图 | luma | **alpha** |
|---|---|---|
| **原作 `cf_body_00_t`**（我们合成前，`origin=cf_body_00_t`，97534 B） | 0.0（纯白） | **−16.2，4 个 texel ≤ −10** |
| **我们交付的 `body.png`**（352088 B） | **−7.7** | **−16.2，同样 4 个** |
| 我们的画面（B 线） | **−1.6** | — |
| 参考的画面（B 线） | **−33.6** | — |

### 三、⇒ 结论（协调者三支里的第一支）

- **alpha 两侧逐项相同** ⇒ **我们没有丢掉贴图内容**，合成把它原样带过来了；
- **而贴图自己的笔画最深只有 −16.2**（luma 侧我们烘成 −7.7），**参考画面却是 −33.6**
  ⇒ **原作在着色里把它放大了** ⇒ **缺的是那个放大，而那是一条新链**；
- **而我们还反向多走一段**：−7.7 的 luma 在画面上只剩 −1.6（约 5 倍压平）。
⇒ **(丙)7 的归属因此第三次移动**：线项 → 贴图 → **着色对贴图 alpha 的用法**。
**而这一笔是「贴图主导」的量，不受「参考是 Studio 拍的」那一笔影响** —— 两侧的贴图都是本机档案。

### 四、下一问（而它现在很窄）

**原作怎么用 `_MainTex.a`？** 我们把 alpha 烘进 RGB（−7.7），而原作画面是 −33.6
⇒ 候选是「alpha 当线稿遮罩、在着色里乘下去」，**而这是候选、不是读数** ⇒ 要从码读。

## 2026-12-11（七十）贴图里那几笔**最深只有 −7.7**（我们这一侧；另一侧还缺）

### 规矩（协调者的，照收）

> **一个「我们的值是 X」的读数，要配上「原作那一侧同一个量是多少」才判得了案。**

### 仪器

`relief_stats`／`report_texture_relief`（`OK_TEX_RELIEF=1`）：**亮度减 11×11 邻域均值**，
与 B 线用的同一个单位 ⇒ 数字可以直接并排。报 `deepest`、低於 −10／−20／−30 的 texel 数，
与 16×16 的「每格最深值」格（`#`≤−30、`3`≤−20、`2`≤−10、`1`≤−4）。
**而管线里那个呼叫点拿到的是合成前那张（量到 `deepest=0.0`、bytes=97534：纯色）** ⇒
加了 **`OK_TEX_RELIEF_FILE=a.png,b.png` 档案模式**，所以**两侧的任何一张 PNG 都量得了**
（这正是上面那条规矩要的形状）。
守门三支：**平坦贴图必须读 0**、**40 阶的一笔线要读到 −32..−39**（而线端窗口裁切会更深 −38.0，
算得出来，所以区间要涵盖它 —— 我第一版钉在中段值上，**正确的仪器把它打红了**）、
**2 阶的一笔线不可以被报成强的**（否则分不出 −2 与 −30，而那正是这一问的全部）。

### 读数（`klara` 的 `body.png`，我们交付的合成贴图）

```
RELIEF size=2048x2048 bytes=352088 deepest=-7.7 below-10=0 below-20=0 below-30=0
```
格子里只有 `1`（≤−4）那一级，分布在上三分之一（鎖骨／胸口一带）与右上（手）。

| 量 | 值 |
|---|---|
| **我们的贴图**（本节） | **最深 −7.7，低於 −10 的 texel：0 个** |
| 我们的画面（B 线，c01 胸口中线） | **−1.6** |
| 参考的画面（B 线） | **−33.6** |
| **原作的贴图** | **未量** ← 缺这一格，而判案要它 |

⇒ **能说的**：我们这一侧**贴图里就没有 −30 那种笔画**（整张一个都没有），
而**着色又把 −7.7 再压到 −1.6**（约 5 倍）⇒ **两段都有损失**。
⇒ **不能说的**：哪一段是病灶。**原作贴图若也只有 −8** ⇒ 病灶在着色（原作在着色里放大）；
**若是 −30** ⇒ 病灶在我们的贴图（合成压平，或取到另一份）。
⇒ **下一步**：把原作那张身体贴图（bundle 里的 `_MainTex`）用同一个档案模式量一次。
**而我这侧现在没有「把 bundle 贴图单独写出来」的模式**（`OK_TEXSEEN_DIR` 写的是交付那张）
⇒ 要嘛我加一个 dump，要嘛 B 线从实机那张材质把它取下来。

## 2026-12-11（六十九）**遮罩的笔画组看见了**：胸口那三笔不在这条线项里

### 一、仪器补上「位置」（协调者撤回了他自己先前的裁决，理由对）

> **一个工具的范围够不够，取决於当下那一问；问题换了就要重估，而不是沿用上次的裁决。**
> 直方图答「有没有结构」，**答不了「那些笔画在哪里」** ⇒ 加了：**16×16 占位格（文字）**、
> **bbox（texel 与 UV）**、**PNG 输出**，以及 **`bytes=`／`digest=`（档案身分）**，
> 三者都仍带 `texels-read=` 与那句「解不出图是仪器失败」。

### 二、读数（`klara`，KK1 安装 `F:/Koikatsu/Koikatsu1/Koikatu`）

```
LINEMASK-G part=o_body_a texels-read=1048576 size=1024x1024 min=0 max=255 mean=0.33
           bytes=31985 digest=61f7a824d2a59779
LINEMASK-G above=2949 bbox=(58,1)-(1015,684) uv=(0.057,0.001)-(0.991,0.668)
LINEMASK-R above=0 bbox=None        ← 红通道全空
LINEMASK-B above=0 bbox=None        ← 蓝通道全空
```

- **`bytes=31985` 与 B 线 CLI 侧量到的 `line=31985` 同值** ⇒ 极可能同一个档
  （digest 给了，B 线可以直接对；**而我手上没有那 12 张卡**，这是我能给的最强身分证据）；
- **图里实际有的笔画**（`linemask-g-o_body_a.png`）：**鎖骨 V、手指／指甲那几笔、
  两个点（其一在肚臍位置）、下方一排短弧** —— **胸口一笔都没有**；
- ⇒ **与 B 线实机量到的完全一致**（鎖骨 V、两肩各一笔、肚臍一点、胸下什么都没有）。

### 三、而红通道全空，顺带把一笔旧结论从「代数」升成「内容」

`lineMaskR = (1 − Line.r × Scale)×0.5 + 0.5`，而 **`Line.r ≡ 0`** ⇒ **`lineMaskR ≡ 1`**
⇒ 那一项**对我们、对原作都画不出任何东西**（同一个档）。
⇒ 我先前「`r5.w` 只会加强、不可能夹掉线」是从码推的；**现在它有内容佐证**。

### 四、⇒ 协调者那三支里的第三支：**那三笔烘在身体贴图里**

我把**我们交付的身体 `_MainTex`** 也看了（同一次执行的 `body.png`，2048×2048）：
**胸口中线、肋弧、鎖骨、乳下缘那几笔都在里面**，而且是**极低对比**的素描线。
⇒ **参考那三笔不是这条线项画的**，所以：
- **(丙)7 这条链（`_LineMask` → `linePower` → `lineWeight`）整段结案**：
  遮罩是游戏自己的、内容两侧同一份、而它**本来就没有胸下那一笔**；
- **而缺陷换了位置**：我们交付的贴图**有**那些笔画，画面上却只剩 −1.6（参考 −33.6）
  ⇒ **问题在「贴图自己的笔画在我们这边被压平了」**，那和 B 线量到的
  **皮肤整体暗 20 阶**（（丙)6 色调）是同一个区域的两笔读数，**而我不在这里替它们合并成一个成因**。
- **下一个量（谁来做都行，我这侧也做得了）**：用 B 线那套「亮度减 11×11 邻域均值」
  **量我们交付的那张 `_MainTex` 自己**的中线／肋弧对比 ⇒
  **贴图里就只有 −2** ⇒ 缺的是贴图（或我们合成时洗掉了）；
  **贴图里有 −30 而画面只剩 −1.6** ⇒ 压平发生在着色，那是另一条链（而它与色调那一笔很可能同源）。

## 2026-12-11（六十八）**前提更正两笔，与 c09 那个分岔的机制**

### 〇、一条跟着今天全部验收走的限界（协调者的，我照收）

> **今天所有像素验收都在 editor build（`UnrealEditor -game`）上做的；打包後的读卡器是 game exe**
> ⇒ **两者可能走不同分支** ⇒ 这正是 AGENTS.md 要求「打完包要走一轮」的那个理由，
> 而**今天没有任何一笔读数来自打包版**。**这不是翻案，是一句必须跟着结论走的限界。**

### 一、我那条理由错了（结论活）

**我写的**：读卡器跑 game 目标 ⇒ `#else` ⇒ 那支原生皮肤被编掉。
**而 B 线量到**：这棵 checkout 的读卡器是 **editor build**（log 载入 `UnrealEditor-KKUnityBundle.dll`）。
⇒ **那个编译开关在这里没有生效**；我核了真正的原因，就在上面两行：

```cpp
#if WITH_EDITOR                                                        // :6876
if ((View.shader_kind == 5 || View.shader_kind == 7) && !ShadowParams.CookedMaterial)  // :6878
```
⇒ **挂在 cooked shared parent 上的部件永远进不去** ⇒ 那一行**实测 0 次出现**
（不是印了 `error=Runtime uses cooked…`）。
⇒ **结论不变（那支 program 没跑），而理由是 cooked-parent 那个分支。**
**而我那条理由本身就是一个我没核过的前提** ——「读卡器是 game 目标」我从没量过，
**正是我前一节刚立的那条规矩**。

### 二、而「身体是 ForgeSkin」只对我的卡成立

- `OKRuntimeSharedMaterialParentName` 的 parent 名字由 **recipe** 决定（`M_KKUTS` ⇔ recipe KKUTS，`:699`）；
  `AdditionalShader == "KKUTS"` ⇒ recipe KKUTS（`:274`）；
- **B 线实机列出的是 `MID_M_KKUTS_N parent=M_KKUTS`** ⇒ 那些卡的身体是 **KKUTS**；
- **而我手上四张卡的 log：`Shader Forge/main_skin` 各 3 笔，`KKUTS` 0 笔、`xukmi` 0 笔**
  ⇒ **这一族是逐卡而定的**（看那张卡的 ME 有没有换 shader）；
- **而程式里早有记载**：`accessories.rs:1115` 的注解写著
  「**12 KK cards, ledger 264-10: every KKUTS body's values match the reference after it**」。
⇒ **要看的图是 `M_KKUTS` 的；而重标的问句照协调者改成：
「这个部件走的是 cooked parent 吗？若是，实机那张 parent 是哪一个？」**（这一问有读数可答。）

### 三、c09 的 `_linetexon`：**自报 1、实机 0 —— 机制找到了，是「两笔讲的不是同一个时刻」**

| 环节 | 读到／写到什么 |
|---|---|
| 我的自报 | `extract.rs:898` 印 `card.body_draw_add_line` ⇒ **写进去那一刻的值** |
| **交付值** | **`session.rs:1279`：`mesh.mat.float("_linetexon").unwrap_or(1.0)`** ⇒ session 组装时**再读一次** |
| **而中间有两个写入者** | **`apply_me_floats`（`accessories.rs:1079-`）没有 key 白名单** —— 卡的 ME 指名什么 key 就写什么，大小写不敏感地**替换**既有的；**`apply_me_shader_xml_defaults`（`:844`）**写 XML 的 keys，而**那 12 张卡的身体正好走这条（换到 KKUTS）** |

⇒ **所以协调者那两支里是第一支**：**交付路上有人重写它**，而**我的自报不知道那件事发生过**。
⇒ **而这是一个类，不是一笔**：任何「我在某一点印了一个值」的自报，都只答「我们算了什么」，
**不答「材质最後拿到什么」**。
**⇒ 我不预设 B 线读错**（它那一栏是 `ok.Mat` 从实机材质读的、c01 c04 都是 1、只有 c09 是 0，有组内对照）。

### 四、仪器（这一刀落了）

- **`profile::LATE_WRITE_KEYS` ＋ `late_write_line`／`late_write`**（`profile.rs`）：
  四个 key（`_linetexon`、`_linewidthG`、`_DetailNormalMapScale`、`_LineMask_ST`）——
  **「某个早期仪器已经把它印成我们的值」的那一族**。
- 接在**两个写入者**上：`me_override`（ME floats）与 `me_xml_defaults`（shader 切换的 XML 预设），
  **都带 `was=`** —— 「ME 写了 0」与「ME 把我们的 1 盖成 0」是两个不同的发现。
- **自报那一行改标 `stage=as_written_here`** ⇒ 它不再看起来像交付值。
- **先前那支只对 `_DetailNormalMapScale` 开的报告**（`accessories.rs:1105`）併进来 ——
  **同一个盲区咬了第二个 key**，所以它该是一族、不是一笔。
- 守门三支（`late_float_write_tests`）：四个 key 全覆盖、`was`／`now`／`stage` 都在、
  **不相关的 key 必须不响**（`_Color`／`_MainTex_ST`／`_nipsize`／`_ShadowColor`）；
  **反面测试**：把 `_linetexon` 从清单拿掉 ⇒ **`REVERSE_EXIT=101`，两支红并点名那个 key**。

⇒ **B 线现在可以直接答 c09**：拿我这支 CLI 跑 c09，看有没有
`late float write stage=me_override key=_linetexon was=Some(1.0) now=0.000000`（或 `me_xml_defaults`）。
**有** ⇒ 分岔解释完，而「卡的 ME 关掉了线稿」本身可能就是对的（那时两边都没错）；
**没有** ⇒ 分岔在 ABI 之後（UE 侧），而那时要查的是 `View.line_tex_on` 到 MID 之间。

## 2026-12-11（六十七）验收全过（B 线 264-170／`16fadbc2a`）⇒ **三笔关掉**，与盘点重述

### 一、拍到的（四条预测逐条命中）

| | 参考 ／ 第一刀 ／ **第二刀** |
|---|---|
| c09 环 | (0,0,0) ／ (255,255,255) ／ **(0,0,0)** |
| c07 环 | 目视黑环（第一刀是白） |
| c12 眉毛 | (169,156,168) ／ (255,255,255) ／ **(177,166,174)** |
| 鼻梁 c06・c12（带−侧） | 0・+0.8 ／ −31・−35.9 ／ **0・+0.9** |
| 白族・淡紫族・部件数 | **维持不变**（仅 c02 的 G 239→240 一阶） |

⇒ **而这是「预测写在拍摄之前」那种成立**：`8c01fa0d9` 的提交讯息里就写著
「c09 → 黑、c12 → 灰、鼻梁不动、白族与淡紫族不变、部件数不变」。

### 二、重标表要加的三笔背书（接六十六）

| # | 改成 |
|---:|---|
| 1 | 透明⇒不画、白⇒出现：**(实) ×2 → ×3**，而且**修法本身**现在有验收（c09 (0,0,0)、c07 目视） |
| 2 | 鼻梁「不画」：**(实) 已是数字门槛**（0・+0.9 对参考 0・+0.8） |
| 4 | 颜色被跳过：**(实) 两端都有** —— 白环被拍到，**修後的颜色也被拍到**（c12 (177,166,174)） |
| 18 | 「预测、未量」⇒ **已量，全中**（这一列从待办变成读数） |

**而机制那一层（1b／2b／3c／8／10）仍然是 `cooked 未确认`** —— 验收证明的是**行为**，
不是**我对那个行为的解释**。⇒ 这一条不要因为验收通过就放宽。

### 三、盘点重述（协调者报使用者用这一份）

**关掉三笔**，而它们的关法不同，分开说：

| 笔 | 怎么关的 | 数字 |
|---|---|---|
| **鼻梁暗带**（c06 c12） | **修好了，而且是主线第一个达到数字门槛的修法** —— 门槛来自**参考**（0・+0.8），不是来自我们觉得好看 | 带−侧 **0・+0.9** |
| **眼线黑族**（c07 c09） | **修好了** | c09 **(0,0,0)** 逐位元对上 |
| **c12 无眉毛** | 先前已归 (甲)（缺 mod、两侧同因），**而现在不只是「可解释」，是真的对上了** ⇒ 以**已修**关掉，比归进排除更强 | **(177,166,174)** vs 参考 (169,156,168)（差 8–10 阶，见下） |

⇒ **计数两种说法都给，免得口径不一**：**(丙) 9 → 7**（鼻梁、眼线黑族两笔来自 (丙)）；
**而连 c12 眉毛那一笔（原已归 (甲)）一起算，这一轮共关掉三笔**。

**剩下的，逐笔现况**（归属这几天动过的两笔写清楚）：

| 笔 | 现况 |
|---|---|
| **眉毛蓝线 7 张 ＋ 淡紫 3 张（合成一笔）** | **(丙)**（曾一度归 (甲)，已撤回）。描述：**色相对、混入的量与位置错** —— 原作局部沿缘淡，我们全域满强度。色相来自两侧同一个常数 `_ambientshadowG (0.019,0.027,0.039)`；位置来自我们代入的那张贴图 |
| **白族 3 张**（c01 c02 c10 的 kage） | **(丙)，仍未解释**。这一刀证明它**不被眼线那一刀顺手修好**（三栏逐位元相同）⇒ kage 那一刀是下一步（recipe 分支 ＋ ambient alpha 一起） |
| **c12 眉毛的 8–10 阶残差** | **待答**，而协调者给了一个可免费核的解释：那道**还没修的蓝紫下缘**本来就在那个 40×6 patch 里 ⇒ 在参考压低均值、在我们这边不存在 ⇒ **方向正好对**；切掉 patch 下缘几列再比，缩小 ⇒ 归「下缘缺笔画」 |
| **粉色亮面**（`cf_O_face`） | **(丙)**，**已排除与阴影项有关**（开阴影後完全不变）；三支里**支②（贴图内容）**由排除法留下，而「亮面」那一半未量 |
| **身体那条细线** | **(丙)**，而这几天把那条链上**所有与卡无关的候选都排除**了；**下一步不在文字里** —— 实机那张 cooked parent 要两个读数（`OK native preview skin … error=` 那一行、身体部件实机材质的 `_LineMask`／`_LineTexOn`／`_LineWidth`），已派 B 线 |
| **系统性 2** | 眼睑开合、色调 |

**而那句产品话（不变，要被看见）**：
**无阴影画风把原作用 `_shadowcolor` 画的那道笔画整条关掉，影响 12 张里 7 张的脸** ——
**而「关掉」只是一半**：打开之後我们画成**全域满强度**，所以它**同时**是一笔 (丙)。

## 2026-12-11（六十六）**适用范围重标**：哪一句能当前提用

### 规矩（这一条是今天最贵的）

> **抄链法的前提是「你抄的那条链，是实机在跑的那一条」—— 而这个前提我们从来没有核过。**
> 它的恶性在于：**抄链比假设可靠，正是因为它读的是「真的在跑的东西」；那个前提一破，
> 它的全部优势就没了，而读起来一样确定。**
> ⇒ 并且：**一个结论的可用性来自它的依据**（如同一条规矩的说服力来自它的实例）。

**三类依据**：**(文)** 只靠程式／设定档文字；**(交)** 交付侧的实测（我的 CLI 读到我们产出的东西，
与 renderer 无关）；**(实)** 实机读数（B 线在跑著的读卡器上拍到）。
**适用范围**：`编辑器` ＝ 那段文字只证明编辑器那一侧；`图` ＝ 已核对 `KKPreviewActor` 那支 C++ 图也一样；
`cooked 未确认` ＝ 实机那张 cooked parent 没量过；`无关` ＝ 不依赖 renderer。

### 重标表

| # | 结论 | 依据 | 适用范围 |
|---:|---|---|---|
| 1 | **透明代入 ⇒ 眼线什么都不画；不透明白 ⇒ 环出现** | **(实)** B 线两次拍摄（臂开黑族 2/2 对上；`2307637d9` 後形状出现） | **无关**（量的是画面结果） |
| 1b | *那是因为 `_MainTex.a−0.5` 的 clip*（机制） | **(文)** `ForgeEyeWhiteLodProgram.inl:9-13` | **编辑器**／`cooked 未确认` ⇒ **机制别当前提** |
| 2 | **鼻梁 alpha 0 ⇒ 不画**（结果） | **(实)** 带−侧 0 与 +0.9 | **无关** |
| 2b | *因为那支程式无 clip、`o0.w=r0.w*cb0[3].w`*（机制） | **(文)** `ForgeNoseProgram.inl:10` | **编辑器**／`cooked 未确认` |
| 3 | **(丙)3／淡紫不是 (甲)：色相对、量与位置错** | **(实)** B 线 `EnableShadows=True` 两组 | **无关** |
| 3b | *`_ambientshadowG` 两侧 rgb 逐位元相同*（值） | **(文)** `ChaShader.cs:250-255` ＋ `KKRuntimeDisplayProfile.cpp:18` | **无关**（两端都是交付侧的值） |
| 3c | *哪个 cb0 槽消费它、overlay 的形状* | **(文)** `ForgeEyeWhiteLodProgram/Bindings` | **编辑器**／`cooked 未确认` |
| 4 | **颜色被跳过（上色只在「找到贴图」那条路上）** | **(文)** 但是**结构性**的（`head_body.rs` 早退 vs `extract.rs` 在其後） ＋ **(实)** 白环被拍到 | **无关**（在 Rust 交付侧） |
| 5 | **`_linetexon` 交付＝卡的 `body_draw_add_line`** | **(交)** 自报，4 张卡 1/1/0/0 | **无关** |
| 6 | **`_linewidthG`＝0.3025641＝原作同值** | **(交)**＋**(文)** `system.xml`、`EtceteraSystem.cs:21` | **无关** |
| 7 | **`_LineMask_ST` 名字对、值恒等 (1,1,0,0)** | **(文)** `KKRuntimeMaterial.cpp:261`、`session.rs:1234` | **无关** |
| 8 | **`r5.w` 只会让线更强，不可能夹掉它** | **(文)** DXBC `:203/:304/:307` | **编辑器 ＋ 图**（`lineMaskR` 逐项对上 `:2355`）／`cooked 未确认` |
| 9 | **`_LineColorG` 两侧同式；`lineDepth=1` 不是病灶** | **(文)** `KKRuntimeSharedMaterial.cpp:420`／`ChaShader.cs:259`／`:2362-2370` | 式子**无关**；「线仍在」属 **图**／`cooked 未确认` |
| 10 | **G 是那条线的指数** | **(文)** DXBC `:301-303` ＋ 图 `:2356` | **编辑器 ＋ 图**／**`cooked 未确认`** ⇒ G 分布**不能单独判定实机** |
| 11 | **我们交付的 `_LineMask` 内容**（`klara`：99.74% 全 0 ＋ 2730 有结构） | **(交)** 我的仪器 | **无关**（量的是我们产出的 PNG） |
| 12 | **kage 的贴图是 `EyelineShadowTex` 栏位、不是执行期 RT** | **(文)** KK decomp `ChaControl.cs:4123` | **无关**（原作行为的权威来源） |
| 13 | **cat 412/414/406 的缺 mod 相关性（8／2／1）** | **(交)** 12 张卡的 CLI | **无关** |
| 14 | **眉毛 7 张交付的是真贴图（18264 B、512²、100 色）** | **(交)** CLI | **无关** |
| 15 | **`_NormalDetail_ST` 是传输名、不是死名字** | **(文)** 转译表两半 | **无关**（都在交付侧的 C++） |
| 15b | *而我那一刀（`3c5dda279`）在画面上的影响* | **未量** —— 回归与回退都**没有**实机读数 | **诚实标空** |
| 16 | **`_NipToggle` 是死写入、但无害** | **(文)** 三侧都没有 ＋ 图的 `"Nip"` 输入 | **图**／`cooked 未确认` ⇒ 「无害」是**图**上的判断 |
| 17 | **`ForgeSkinProgram.inl` 实机没跑过** | **(文)** `KKNativeSkin.cpp:27-29/106-107`、`:814-822` | **无关**（讲的就是 renderer 的选择） |
| 18 | **鼻梁修後仍 ≈0、c09→黑、c12→灰** | **预测，未量** | **待 B 线** |

### 我核你那三笔的结果（不是照抄）

- 第一笔**要再切一刀**：**结果**（透明⇒不画、白⇒出现）**有实机背书**，
  **而「因为那个 clip」是文字**，且**眼线那个部件的 renderer 也没核过**
  （`OKMakeNativeSkinMaterial` 只管皮肤，眼线走 `ApplyPartMaterial`／`MakePartMaterial` 那支图）
  ⇒ **机制不能当前提，结果可以**；
- 第二、第三笔同形，我照你的意思标成 2／2b、3／3b／3c **两层**；
- **而第 15b 是我自己加的**：我今天那一刀的回归与回退**都没有实机读数**
  ⇒ 「改回来了」只有文字依据，**画面上从没验过**。**这一格我不写成已验。**

## 2026-12-11（六十五）**我们追的那支 program 不是实机在跑的那一支**（(甲)），而它撞上第四侧

### 一、哪一支在跑（读出来的）

| 事实 | 依据 |
|---|---|
| 身体的 shader 名字是 **`Shader Forge/main_skin`** ⇒ recipe = **ForgeSkin** | 我手上四张 KK1 卡的 CLI log 各 3 笔；`KKRuntimeSharedMaterial.cpp:236-237` 的名字→recipe |
| **而那支「原生皮肤材质」只支援 `KoikanoSkin`** ⇒ ForgeSkin 直接 `return nullptr`（`"Unsupported native preview skin recipe"`） | `KKNativeSkin.cpp:28-29` |
| **而它整支在非编辑器建置里被编掉**：`#else` ⇒ `return nullptr`，讯息 **`"Runtime uses cooked common skin parent"`** | `KKNativeSkin.cpp:27/106-107` |
| 而读卡器跑的是 **game 目标**（非编辑器）⇒ `OKSharedParents()` **无条件 true** | `KKPreviewActor.cpp:814-822` |

⇒ **结论：`ForgeSkinProgram.inl` 那支 DXBC 转录，在读卡器里从来没有跑过。**
我（和协调者）从六十三往前所有「抄链」读到的那条路，是**编辑器那一侧**的；
实机跑的是 **cooked common skin parent**（`M_ForgeSkin` 那一族，`KKRuntimeSharedMaterial.cpp:699`）。

### 二、而那条链的公式本身是忠实移植（所以那些读数没有白做）

`KKPreviewActor.cpp:2355-2370` 用 C++ 组出来的那支图，逐项对得上 DXBC 的尾巴：

| 图 | DXBC |
|---|---|
| `lineMaskR = (1 − Line.r*Scale)*0.5 + 0.5` | **`r5.w`**（`:203`，红通道 ＋ `_DetailNormalMapScale`） |
| `linePower = pow((1−LineWidth)*0.8+0.2, Line.g)` | **`:299-303`**（G 当指数） |
| `lineWeight = lerp(1, min(lineMaskR, linePower), saturate(LineTexOn))` | **`:304`／`:306`**（`min` ＋ `_linetexon`） |
| `return lineWeight*(finalDiffuse − lineOverlay) + lineOverlay` | **`:307`** `o0.xyz=mad(r0.www,r1.xyz,r0.xyz)` |

⇒ 公式、极性、各量的意义**都成立**；我那些排除（`r5.w` 只会加强、`_LineColorG` 两侧同式、
`_linewidthG` 与原作同值、`_linetexon` 是卡的欄位）**在这支图上一样成立**。
（而 `lineDepth=1 ⇒ lineAlpha=0 ⇒ lineOverlay=0 ⇒ `return lineWeight*finalDiffuse`` —— **线仍在**，
所以 `lineDepth` 也不是病灶；我本来以为抓到了，读了 `:2366-2370` 才看清。）

### 三、而遮罩**两条路都有交付** ⇒ 「没绑上」这一支死了

- PNG 路：`LineTex = LinearTextureFromPngBytes(View.line_mask, …)`（`:6734-6738`），
  `SkinTexture(TEXT("_LineMask"),LineTex)`（`:6928`）；条件里的 `OK_SKIP_PART_MAPS` **预设空**；
- cooked 路：**`Add(TEXT("_LineMask"), V.line_mask, V.line_mask_len, true)` 就在那张烘焙清单里**
  （`KKRuntimeMaterial.cpp:333`）⇒ cooked 材质自己带着它。
- 而**若** `LineTex` 是 null，图会取 `Constant4Vector` **黑**（`:2379-2382`）⇒ `Line.g=0` ⇒
  `linePower=1`、`lineMaskR=1` ⇒ **`lineWeight=1` ⇒ 完全没有线** —— 这是那一支的**机制**，
  但前提（没交付）已被上面两条排除。

### 四、⇒ 这一问撞上第四侧，而下一步不在文字里

实机那张材质是 **cooked parent（`.uasset`）** ⇒ **它的图有没有那个线项、`_LineMask` 参数有没有被绑，
不是可 grep 的文字**（正是今天那个「类级门做不到」的同一个盲区）。
⇒ **下一个量必须在跑著的读卡器里取**，而且有两个现成的抓法：
1. **读卡器 log 里那一行**：`OK native preview skin name=… textures=N ready=0 error=…`
   （`KKPreviewActor.cpp:6949`）—— 在 game 目标里它应该是
   **`ready=0 error=Runtime uses cooked common skin parent`**；**那一行就证明实机走的是 cooked parent**；
2. 身体那个部件实机材质的**参数**：`_LineMask` 绑了什么、`_LineTexOn`／`_LineWidth` 是多少
   （`CookedTexture` 走的是 `CookedMaterial->GetTextureParameterValue`，所以那些参数在材质上）。
⇒ **这两件都在 B 线那一侧（它有跑著的读卡器），我这边只有 CLI。**

### 五、而我那支 G 通道仪器的适用范围要缩小（自我更正）

它量的是**我们交付给材质的那张 PNG**（`line_mask`），那一侧是对的、读数也有效
（`klara`：1,048,576 texel、99.74% 全 0 ＋ 2,730 个有结构）。
**但「G 是那条线的指数」这句话属于那支 program／那支图**，而**实机那张 cooked 材质读哪个通道、
读不读，未量** ⇒ 所以 **B 线在 c01 c04 c09 上跑出的 G 分布，不能单独判定实机有没有线**。
⇒ **仪器没错，它答的问题比我原本以为的窄。**

## 2026-12-11（六十四）颜色那一刀：**上色确实被跳过了**（协调者两支里的第一支）

### 读出来的（不是照假设改）

| 问 | 答 | 依据 |
|---|---|---|
| 那条代入分支有没有经过上色？ | **没有** | 上色是 `head_body.rs:599` 的 `tint_png(&png, draw_tint)`，**只在「找到贴图」那条路上**；缺贴图时函式早退，而 `2307637d9` 的代入写在 `extract.rs:1751+`、**在它返回之後** ⇒ 白是**构造上的必然** |
| 我们交付给那个材质的 `_Color` 是什么？ | **不是颜色的来源** | 这一族的颜色**烘进贴图**（同上），`_Color` 留在 prefab；所以「`_Color` 是白」不是病灶，病灶是那张贴图没被乘 |

⇒ **第一支成立：补上上色。** 而那支臂（`OK_HEAD_DETAIL_TAKEN_OFF=1`）**本来就写对了**
（`head_body.rs:525-533`：`me_color.unwrap_or(tint)`、**rgb 取颜色、alpha 取 1**，因为程式读 `o0.w=_MainTex.a`）
—— 它只是被 env 关着。⇒ **把它变成这两族的预设**，而**不是**又写一份。

### 改了什么（范围写死）

- **只有「画出来的线」那两族**：`(eyeline && !_kage) || mayuge` ⇒ 在 `head_body.rs` 的缺贴图分支里代入
  **宣告的白 × 槽颜色**（alpha 1）；
- **kage 不进来**（要连 recipe 分支与 ambient alpha 一起）、**鼻梁不进来**（它现在「不画」已经量到 0 与 +0.9，
  一块不透明的彩色方块会把那条带带回来）；
- `extract.rs` 那一格降为**最後保险**（只有在 `head_detail_source_spec` 连颜色都给不出时才会到），
  注解写明它为什么会是白；
- 那一行报告改走 `profile::line`（**两路**），因为它现在是产品路径上的线、而拍摄读的是读卡器的 log。

### 在真卡上量到（不是「测试绿了」）

`qiu_wuji` 缺 `cf_o_mayuge` ⇒ 这一刀被走到：
`written=[0.44285712, 0.36160633, 0.25938776, 1.0] tint=同上 me_color=None source=default for the drawn-line families`，
**交付的贴图实测 8×8 RGBA(112, 92, 66, 255)** —— 那张卡自己的眉色，**不再是 (255,255,255)**。

### 门（加在原来那道上）

①`head_body.rs` 里**那两族的选择式**还在（它一变，就是代入又搬回了会跳过上色的地方、或 kage／鼻梁被拉进来）；
②那里的写入**仍是 `[color[0], color[1], color[2], 1.]`** —— **纯白的写入正是拍摄量到的那个缺陷**。

### 预测（写在拍摄之前）

**c09 的环 → 黑**（`eyeline_color`，参考 (0,0,0)）、**c12 的眉毛 → 灰**（`eyebrow_color`，参考 (169,156,168)）；
鼻梁**不动**（仍是 0 与 +0.9）；白族与淡紫族**仍不变**（这一刀仍不碰 kage）；部件数不变。

## 2026-12-11（六十三）`min(r5.w, r0.w)` 与 `r0.w → o0`：**两个与卡无关的候选都排除了**

### 先从程式定极性（这一次我自己定，不先写两支）

`ForgeSkinProgram.inl:307`：`o0.xyz = mad(r0.www, r1.xyz, r0.xyz)` ⇒ 展开是
**`o0 = r0.xyz + r0.w × (lit − r0.xyz)`**（因为 `:298` 把 `r1.xyz` 变成 `lit − r0.xyz`，
`lit = r1.xyz*r2.xyz`）⇒ **`r0.w = 1` ⇒ 纯 lit ⇒ 没有线；`r0.w < 1` ⇒ 被拉向 `r0.xyz` ⇒ 那就是线。**
⇒ **「`r0.w` 越小 = 线越明显」，而这是从那一行读出来的，不是假定的。**

### 一、`r5.w`：**只能让线更强，不可能把它夹掉** ⇒ 死

链（逐行）：`:197` 取 `_LineMask` → `:198` `r6.xz=mad(-r6.zx,cb0[19].xx,1)`
（**注意 `.zx` 交换**：`r6.z = 1 − lineMask.**R** × `_DetailNormalMapScale`）
→ **`:203` `r5.w = mad(r6.z, 0.5, 0.5)`** → `:304` `r0.w = min(r5.w, r0.w)`。

| lineMask.R × scale | `r6.z` | **`r5.w`** | `min` 的作用 |
|---|---|---|---|
| 0 | 1 | **1** | 不动（`r0.w ≤ 1`） |
| 1（scale 1） | 0 | **0.5** | 把 `r0.w` 压到 ≤0.5 ⇒ **线更强** |
| 1.5（ME 在 c01 身体给的 scale） | −0.5 | **0.25** | 压得更低 ⇒ **线更强** |

⇒ `r5.w ≤ 1` 恒成立 ⇒ **`min` 只会让 `r0.w` 变小或不变** ⇒ 依上面的极性 **只会让线更明显**
⇒ **它不可能是「线不见了」的原因。排除，而且不必等任何一张卡。**

### 二、`r0.xyz`（线的另一端）＝ `_LineColorG` 那一支：**两侧逐式相同** ⇒ 死

`:291-295` 是一个以 **`cb0[5]`** 为轴的 hard-light 分支（`r0.w=2a`、`(0.5<a)`、`saturate`、`r3.xyz*`），
而 `cb0[5]` 在 `ForgeSkinBindings.inl:6` 是 **`_LineColorG`**（offset 80）。

| | 公式 | 来源 |
|---|---|---|
| 原作 | `SetGlobalColor(_LineColorG, Color(0.5,0.5,0.5, 1−depth))` | `ChaShader.cs:259` |
| **我们** | `V=FLinearColor(.5,.5,.5,1−Depth)`，`Depth` 取 `_LineDepth` | `KKRuntimeSharedMaterial.cpp:420` |
| depth 的值 | **这个安装的 `system.xml`：`<lineDepth>1</lineDepth>` ⇒ a = 0**（两侧读同一个档） | `material_editor.rs:518` |

⇒ **我们交付的就是原作那条式子、而且 depth 读自同一个档** ⇒ **排除。**
（a=0 时 `r0.xyz` 变 0 ⇒ `o0 = r0.w × lit` ⇒ 线成为纯乘法的压暗，**仍然会出现**，所以 a=0 本身不是缺陷。）

### ⇒ 那一条尾巴上已经没有与卡无关的候选

`_linetexon`（交付＝卡的欄位）、`_linewidthG`（0.3025641＝原作同值）、`_LineMask_ST`（恒等）、
`r5.w`（只会加强）、`_LineColorG`（两侧同式）**全部排除** ⇒ **剩下的就是那三张卡上 `_LineMask` 的 G 通道**
⇒ **等 B 线跑那支仪器**，而我这张卡的分布（近乎全 0 ＋ 约 2730 个高 g）不替它作答。

## 2026-12-11（六十二）G 通道那支仪器：**活性证明到位，而第一笔读数的极性和两支预写都不同**

### 仪器

`OK_LINEMASK_G=1`（预设关），印一行：
`LINEMASK-G part=<部件> texels-read=<数> size=WxH min=.. max=.. mean=.. hist[0..255 by 10]=[..]`，
走 `say_once` ⇒ **stderr ＋ `ffi_log` 两路**（CLI 与读卡器都读得回）。
**`texels-read=` 印在前面并断言 > 0**：一个解不出图的执行必须报「仪器失败」，
**不能读起来像「遮罩是空的」** —— 那正是第四种失效（夹具没载入 ⇒ 0 笔 ⇒ 看起来像答案）。
门：拿一张左半 g=0、右半 g=255 的 4×2 夹具，断言读到 8 个 texel、各半 4 个，
**且 9（红／蓝的值）不得出现在读到的绿里**（否则这一行报的是别的通道）。

### 活性证明（我手上的真卡，`klara`，KK 安装）

```
LINEMASK-G part=o_body_a texels-read=1048576 size=1024x1024 min=0 max=255 mean=0.33
hist=[1045846, 458, 458, 303, 295, 269, 303, 267, 224, 153]
```

⇒ **读到 1,048,576 个 texel（不是 0）** ⇒ 仪器有响，交给 B 线不会出现「空结果分不清两种原因」。

### 而这笔读数的极性，两支预写都没写对

协调者预写的两支是「g 几乎恒为 **1** ⇒ 内容就是答案」与「g 有结构 ⇒ 问题在更下游」。
实测是**第三种形状**：**g 近乎恒为 0**（99.74% 落在最低桶，mean 0.33），
**外加约 2,730 个有结构的 texel**（1..9 桶分布均匀 ⇒ 像一条**抗锯齿的软边线**，max 255）。

而按程式（`ForgeSkinProgram.inl:301-307`）**g 的高低哪一边才是线**：
`r0.w=pow(base,g)`、`base≈0.758`（由 `_linewidthG=0.3025641` 来）⇒ **g=0 给 1、g=1 给 0.758**；
再 `min(r5.w,·)`、`−1`、`_linetexon*·+1`、`o0.xyz=mad(r0.www,r1.xyz,r0.xyz)`
⇒ **r0.w 越小，混进去的 `r1` 越少** ⇒ **线出现在 g 高的地方**。
⇒ 所以「g 近乎全 0 ＋ 少量高 g」正是**一条细线该有的分布**，**不是**「遮罩是空的」。

⇒ **初步落在协调者那两支的「下游」那一支**，而**这是我手上这张卡**、不是 c01 c04 c09
⇒ **判定要等 B 线在那三张上跑**（那三张才是「`_linetexon=1`、参考有线、我们 0 px」的那一组）。
**我不把这张卡的分布当成那三张的答案。**

## 2026-12-11（六十一）鼻梁那一笔：**我错了，参考没有暗带** ⇒ 修法是「不画」，验收是那个数字

B 线以数字量的（264-167／`d8688fb59`，纯读图）：

| | 带内 | 左侧 | 右侧 | **带−侧** |
|---|---:|---:|---:|---:|
| 原作 c06 | 242 | 242 | 242 | **0** |
| 原作 c12 | 245.5 | 244.6 | 244.7 | **+0.9** |
| **我们 c06** | 199 | 229.8 | 230.2 | **−31** |
| **我们 c12** | 207.8 | 243.7 | 243.7 | **−35.9** |

对照：我们 c01 −0.5、c09 +0.1（⇒ 那条带只在 c06 c12，不是取样条的假象）；
原作 c01 −8.2（鼻侧有很淡的阴影，**远浅于**我们那条带）；原作 c09 **作废**（侧带落在黑环上 +115.6）。

⇒ **灰（臂关）与白（臂开）都是我们加上去的东西** ⇒ **修法不保留任何一条带**
⇒ 照「只在证明会对上的那一族代入，其余不画 ＋ 列 GUID」的判准：**鼻梁走「不画」那一支**，
而若宣告的预设恰好等于「看不见」那也行 —— **判准是数字，不是哪条实作路径**。
**验收行：c06 与 c12 的「带−侧」要落到 ≈0（原作 0 与 +0.9），现在是 −31 与 −35.9。**
（提案第五条那句「参考有暗带、先不要动」**作废**，取而代之。）

### 两条规矩

> **一个人只能用自己有仪器的那一侧说事实；另一侧要么引用，要么留空。**
> 我手上没有原作那一侧的仪器 ⇒ 关于原作的每一句都要有来源：**B 线的某一笔，或 KK decomp 的某一行**
> （像引 `ChaShader.cs:250-255`、`ChaControl.cs:4122-4123` 那样）。
> 先前两次守住了（`_linetexon` 的原作欄位写「未取」、眉毛蓝边写「原作侧我没量」），
> **而这一次的例外差点进了一份修法。**

> **一个目视判断与一个有数判断冲突时，有数的那个胜，而目视那个不算被推翻** ——
> 它是同一件事的**较弱版本**（B 线 264-161 当初就是目视、而且主动讲明了没有数）。

## 2026-12-11（六十）那支「写出去的名字 vs 宣告的名字」一次性全量扫描：**它把两类写者混在一起**

照协调者的指示**先当一次性读数跑、不先做成门**。结果与**它自己的缺陷**：

| | 数 |
|---|---:|
| 宣告表（所有 `SharedShaders/*.inl`）里的名字 | 411 |
| 转译表两侧（`Keys[]`＋`Targets[]`，两张表） | 27 |
| 点查询消费的名字（`Values.Find(TEXT(..))`／`Name==TEXT(..)`，全 Plugins） | 66 |
| 我抓到的「写出去的名字」 | 74 |
| **三侧都查不到的** | **23** |

**而那 23 笔里 22 笔不是缺陷，是我的扫描抓错了东西**：`KKPreviewActor.cpp` 里同名的
`Scalar(…)`／`Vec(…)` 在 `:4050/:4131/:4242` 是**材质图节点建构器**（`UMaterialExpressionScalarParameter`），
而 `:7400-7419` 那一段是 **MID 参数**（`Dynamic->SetScalarParameterValue(TEXT("_Tiling"),…)`、
`_Transparency`、`_OKLux`、`_RimSize`…，海水材质）⇒ 它们由 **UE 材质图**消费，
**而材质图的参数名在 `.uasset` 里、不是可 grep 的文字** ⇒ **那是第四侧，我的扫描看不见。**

**真正的一笔：`_NipToggle`。** `KKRuntimeMaterial.cpp:259` 把它写进传输 map，
而**宣告表没有、转译表没有、点查询也没有** ⇒ **那个写入到不了任何地方**；
**而同一个值由另一条路交付**（`KKPreviewActor.cpp:1792` 喂进材质图的 `"Nip"` 输入）
⇒ **死写入，但无害**（功能是好的）。

⇒ **结论：这支扫描现在不能升成门。** 要升，先得**按名字走的 API 把写者分类**
（uniform 传输 vs 材质图参数 vs MID），否则它会把整个海水材质报成死名字 —— 而那正是
我今天在 `_NormalDetail_ST` 上犯的同一个错的**自动化版本**：**一个只看一侧的判准，会把管线另一侧
的名字全部误判。** 74 个里真正的一笔是 `_NipToggle`，而它无害 ⇒ **这个缺陷的类级版本还没有仪器。**

## 2026-12-11（五十九）**我今天那一刀是回归，而我把它改回来了** —— 传输名不是宣告名

### 发生了什么

`3c5dda279` 我把 `KKPreviewActor.cpp` 的两个绑定名改成「宣告名」：
`_NormalDetailScale` → `_DetailNormalMapScale`、`_NormalDetail_ST` → `_NormalMapDetail_ST`，
理由是**我们的 `*Bindings.inl` 两个旧名都不宣告**。那个读数是对的，**而结论是错的**。

真正的链（这一次读到底了）：

1. `SkinScalar`／`SkinColor`（`KKPreviewActor.cpp:6898-6899`）写进的是 **`SkinPart.Values`**，即**传输 map**；
2. 皮肤 recipe 在 `KKRuntimeSharedMaterial.cpp:361` 与 **`:367`** 有**两张** `Keys[] → Targets[]` **转译表**
   （`:369` 执行）：`_NormalDetailScale`→`_DetailNormalMapScale`、`_NormalDetail_ST`→`_NormalMapDetail_ST`、
   `_LineTexOn`→`_linetexon`、`_NipSize`→`_nipsize`…；
3. 而 uniform 取值是 `FindValue(U.Name)`（`:377`／`:381`），**`FindValue` 只查转译後那个 `Values`、
   从不查 `P.Values`**。

⇒ 所以那两个旧名**本来就该在宣告表里缺席** —— 它们活在**转译表的输入侧**。
⇒ 我把它们改成宣告名之後，**转译表再也找不到那两个 key** ⇒ 两个值**一个都没进 shader**，
而画面退回 shader 预设。**我把一个有效的管线改断了，而且那一刀当时「验证全绿」。**

### 为什么当时的门没拦住

我那道门钉的是「**绑定名必须出现在宣告表里**」—— 而那正是**我自己假设的不变式**。
真正的不变式是：**绑出去的名字要嘛是宣告名、要嘛是转译表的 Keys[] 之一**。
⇒ 门已改成这一条（`accessories.rs` 的 `the_detail_normal_bindings_use_names_our_tables_declare`），
并**联集两张 Keys[] 表**（只取第一张只会抓到 8 个 ⇒ 活性断言当场抓到）。
**反面臂**：把名字换成两侧都没有的 `_NormalDetail_ST_BOGUS999` ⇒ 门**红**并点名那个名字
（实测 `REVERSE_EXIT=101`，还原後绿）。

### 而协调者派的「去修另外两个写者」**不能做**

`KKRuntimeMaterial.cpp:261` 与 `KKRuntimeSharedMaterial.cpp:367` 那两处写的正是**传输名**
（一个是写进 `P.Values`、一个是转译表自己的 Keys[]）⇒ **把它们也改成宣告名会把这条管线两头一起断掉**。
⇒ **那一笔「死名字」的报告是我报错的**（我只看了宣告表、没看转译表）。**撤回。**

### 规矩（这一条是从自己身上学的）

> **一个名字「在表里查不到」有两种意思：它真的没人要，或者它活在管线的另一侧。**
> ⇒ 判一个名字是死的之前，**要走完它的交付链**（谁写它、谁读它、中间有没有翻译），
> 而不是在一张表里找不到就下结论。
> ⇒ 而最危险的形状是：**那一刀会「验证全绿」** —— 因为门钉的是我当时以为对的那个构造。

## 2026-12-11（五十八之二）鼻梁那一格：**我写的「参考有暗带」是推论，不是读数** ⇒ 事实待确认

协调者指出我与 B 线 264-161（「Nose-bridge band (**ours only**): c06 c12」）相矛盾。
**查来源：我那句话没有读数支撑** —— 它是从协调者给的验收条件
「c12 的鼻梁暗带不能变白」**反推**出「参考有暗带」。⇒ **是我引进的未验事实，不是两份读数打架。**
⇒ 提案里那一句**撤回**，那一族标成 **「事实待确认」**（B 线已去量 c06 c12 的鼻梁参考像素）。
而无论结果，**那一族都先不动**；两支的方向相反：参考有 ⇒ 我们那条灰带量错了（白会更糟）；
参考没有 ⇒ 那里该是皮肤，灰与白**都是我们多画的**。

> **规矩**：**两条线对同一个像素讲了相反的事实时，先停下来量它** —— 而这种冲突最容易被
> 「反正那一格先不动」盖过去，然後在三个月後以某一方的版本被写进修法。
> **而先要问的是：这两句话各自的来源是什么** —— 今天那一句是**我的推论**，一问就清楚了。

## 2026-12-11（五十八）**「没有警报」有两个原因**，而我们三条自报的出口已经核过（走 `ffi_log`）

### 规矩（并进「反面臂沉默有两个原因」那一族，它是同一个）

> **「没有警报」有两个原因 —— 条件没发生，或警报本身没接上。**
> ⇒ **每加一条新警报（log、诊断、自报），先让那个条件发生一次、看它响**，再去相信它的沉默。
> **而最阴的一种是：安静的正是那个本来要替你吵的东西。**

### 这一条今天的代价（别条线付的）

**在 UE 里 Rust 的 `eprintln!` 不会进 log** —— `LogOkExtract:` 那些行走的是**注册的 callback**
⇒ 只用 `eprintln!` 写的诊断**在读卡器里一声都没有**，只有走 CLI 时看得见。
痛点线把「挂不上就大声报」与它的 trace 都写成 `eprintln!` ⇒ 在读卡器里完全安静，
**而它差点把「没有日志」读成「那段程式没跑」** —— 正是上面那条规矩的第二个原因。

### 我们这边：**三条自报全部已经两路**（核过，不是推论）

`profile::line`（`profile.rs`）的本体就是两行：`eprintln!("{text}")` ＋ `crate::ffi::ffi_log(0,&text)`
⇒ 而 `say_once` → `line`、`announce_arm` → `say_once` ⇒ **`OK arm …`、`body line pass _linetexon=…`、
`body line base _linewidthG=…` 三条都会进读卡器自己的 log** ⇒ **这一轮没有要改的**。

**帳本：那个「两路」是有意识的决定，不是多余。** 理由写在这里，免得後来的人把它当重复：
**视窗化的 Unreal 没有 console**（`eprintln!` 掉进虚空），**而 CLI 没有注册 host callback**
（`ffi_log` 无处可去）⇒ **只有两路都写，同一行才能在两种执行方式下都被读回**，
而 `kk_reader_shots` 读的正是**读卡器那一侧**。

## 2026-12-11（五十七）那个标量**不是断点**（0.3025641，而且与原作同值）；ST 也不是 ⇒ **只剩遮罩内容**

### 一、`_linewidthG`：**交付 0.3025641，而原作在同一个安装上是同一个值**

链（逐段都读了）：`material_editor.rs:506` 读 `system.xml` 的 `<lineWidth>`（缺省 0.5、clamp 0..1）
→ `extract.rs:2977` 的 `line_width` → ffi → `KKRuntimeMaterial.cpp:256` 的 `_LineWidth`
→ **`KKRuntimeSharedMaterial.cpp:419`：`if(U.Name==TEXT("_linewidthG")) V.R=_LineWidth`**。

| | 值 | 来源 |
|---|---|---|
| **我们交付** | **0.3025641** | 这个安装的 `UserData/config/system.xml`（自报实测，见下） |
| **原作读的同一格** | **0.3025641** | 同一个档（`Character.UpdateGlobalShader` → `ChangeLineWidth`） |
| 原作出厂预设 | 0.307 | `Config/EtceteraSystem.cs:21`（`:86` 重设亦同） |

⇒ **不是 0** ⇒ `pow(mad(1−w,0.8,0.2), g)` 的**基非 1** ⇒ **那条线没有被这个标量压平**
⇒ **协调者那两支里的第二支成立**。
（顺带读到同一个档的 `<shadowDepth>` 是 **0.2179487**、`<lineDepth>` 是 **1**。）

**自报已经加上**（`material_editor.rs`，与 `_linetexon` 同形）：
`ok-extract: body line base _linewidthG=0.3025641 (read from system.xml)`，
**而它说得出是「读到的」还是「用预设的」** —— 因为一张卡在它自己的遊戲外被打开时会落到 0.5，
那两种情形在画面上不一样、在读数上必须分得开。
门：`body_line_base_tests` 钉三支 —— 树里**有** `<lineWidth>` ⇒ 用它；**没有** ⇒ 0.5；
**而两支必须不相等**（否则那一行分不开「读到」与「预设」，它喂的量测就没有价值）；外加 clamp 那一支。

### 二、`_LineMask_ST`：**名字对、值是恒等变换** ⇒ 也不是断点

`KKRuntimeMaterial.cpp:261` 确实写 **`_LineMask_ST`**（而表里有 **25 处**宣告 ⇒ 名字活的），
而值来自 `session.rs:1234`，**缺省 `(1,1,0,0)`** ⇒ **UV 不会塌**。
⇒ 「ST 没被写 ⇒ 取到单一 texel ⇒ 均匀没有线」这一支**死了**。

### 三、而同一趟抓到**第二类的新实例**（死的 `_ST` 名字，这次有两个写它的地方）

| 名字 | 表里宣告 | C++ 写它 |
|---|---:|---|
| **`_NormalDetail_ST`** | **0 处** | **`KKRuntimeMaterial.cpp:261`、`KKRuntimeSharedMaterial.cpp:367`** |
| `_NormalMapDetail_ST` | 9 处 | `KKRuntimeSharedMaterial.cpp:368`、`KKPreviewActor.cpp:6917`（**今天改对的那一个**） |

⇒ 我今天那一刀（`3c5dda279`）只改到**三个写者里的一个** ⇒ **另外两个还在写一个没有人宣告的名字**。
⇒ **这正是那个「逐名字对照全部绑定 vs 全部宣告」的类级门该抓的东西**（候选，未排程）。
**我没有顺手改**（共用码、而范围是协调者的；这是一笔**新发现、待裁**）。

### 四、所以现在只剩一个

**遮罩的内容**：`_LineMask` 的 **G 通道**（`ForgeSkinProgram.inl:301-303` 拿它当指数）。
我方身体部件的 `_LineMask` 有 bytes（31985–429754），**而里面是什么没量**
⇒ **那个 dump 现在是对的下一步**（协调者已预先批在这个条件下）。

## 2026-12-11（五十六）身体那条线的 pass **整条都在、而且被消费** ⇒ 走第二支（内容或绑定）

### 问的是什么

`_LineMask` 与 `_linetexon` 在我们身体那支程式里**有没有被读**。方法与证 `_shadowcolor`
那次相同（它**自带正控**：那一次读得到 ⇒ 方法有效）。读的是
`SharedShaders/ForgeSkinProgram.inl`（311 行）与 `ForgeSkinBindings.inl`（109 行）。

### 答：**两个都被读，而整条 pass 从头到尾都在**

绑定表：`_LineMask` **贴图槽 13／sampler 5**（`:66`，`deftex=black` `:79`）、
`_LineMask_ST` cb0 offset **256 ⇒ cb0[16]**（`:18`）、`_DetailNormalMapScale` offset **304 ⇒ cb0[19].x**（`:22`）、
**`_linetexon` offset 308 ⇒ cb0[19].y**（`:23`，预设 1 `:93`）、`_linewidthG` offset **480 ⇒ cb0[30].x**（`:41`）。
程式里逐行（行号是 `ForgeSkinProgram.inl`）：

| 行 | 程式 | 意思 |
|---:|---|---|
| 196 | `r6.xy=mad(v1.xy,cb0[16].xy,cb0[16].zw)` | UV 由 **`_LineMask_ST`** 变换 |
| **197** | `r6.xyzw=Texture13.Sample(Sampler5,…)` | **`_LineMask` 被取样**（槽 13／sampler 5 对上绑定表） |
| 198 | `r6.xz=mad(-r6.zx,cb0[19].xx,1)` | 遮罩的 **R／B** 与 **`_DetailNormalMapScale`** 合（只写 `.xz`，**`.y` 保留**） |
| 299 | `r0.w=(-cb0[30].x+1)` | **`_linewidthG`** ⇒ `1−linewidth` |
| 300 | `r0.w=mad(r0.w,0.8,0.2)` | 线宽映到 0.2–1.0 |
| 301–303 | `r0.w=exp2(log2(r0.w)*r6.y)` | **`pow(基, _LineMask 的 G 通道)`** ⇒ **逐像素的线** |
| 304–305 | `min(r5.w,r0.w)`、`−1` | 与另一项取小 |
| **306** | `r0.w=mad(cb0[19].y,r0.w,1)` | **`_linetexon` 是最後那个开关**（0 ⇒ `r0.w=1` ⇒ 中性） |
| 307 | `o0.xyz=mad(r0.www,r1.xyz,r0.xyz)` | 乘进最终颜色 |

⇒ **第一支（「我们根本没实作那条 pass」）死了**：遮罩被取样、它的 **G 通道**当指数、
开关在末端被读、结果进 `o0`。⇒ **走第二支：内容或绑定** ⇒ **那个 dump 现在值得建**。

### 而这条链自己点出第三个量，而它比遮罩内容更便宜

线的**基**是 **`_linewidthG`**（`cb0[30].x`），而我们这侧
`material_editor.rs:506` 的 `configured_line_width` 从 `system.xml` 读 `<lineWidth>`、
**缺省 0.5**、clamp 0..1；原作 `ChaShader.ChangeLineWidth` 由 `GraphicData.lineWidth` 设。
⇒ **若我们交付的 `_linewidthG` 是 1**，第 299–300 行给 `r0.w=0.2`；**若是 0**，给 `1.0`
⇒ **`pow(1, G) ≡ 1` ⇒ 整条线被压平**，**而遮罩正确、开关也开着都救不回来**。
⇒ **这是一个比「遮罩内容」便宜的判别式**（一个标量、一行自报就问得到，和 `_linetexon` 同形），
而我**没有量它的交付值**（没有诊断印它）⇒ **列为下一问，不自己扩**。

### 没答的（明写）

遮罩的**内容**（需要那个 dump）；`_linewidthG` 的**交付值**；以及 B 线那四张
（我们说 `false` 而参考有线）—— 协调者已排在後面，**不在这一问里**。

## 2026-12-11（五十五）修法提案（**不动码**）：那张缺的贴图**逐族属于哪一类**，与验收条件

### 一、两侧的栏位对照（原作 decomp vs 我们的表）—— **栏位我们全对**

| 族 | 原作从哪拿（KK decomp） | 我们 | 一致？ |
|---|---|---|---|
| 眼线本体 slot 0 | `ChaControl.cs:4122` cat `mt_eyeline_up` ＋ **`EyelineUpTex`**；`_Color=eyelineColor`（`:4131`，**只写 slot 0**） | `head_body.rs:146` 412 ＋ `EyelineUpTex` ＋ `eyeline_color` | **是** |
| **kage slot 1** | `ChaControl.cs:4123` **同一 cat／id**，栏位 **`EyelineShadowTex`** —— **不是执行期的 RT** | `head_body.rs:144` 412 ＋ `EyelineShadowTex` ＋ `skin_color` | **是** |
| 眉毛 | `:4179` cat `mt_eyebrow` ＋ **`EyebrowTex`** | `:139` 406 ＋ `EyebrowTex` | **是** |
| 鼻梁 | `ChangeSettingNose`（`:4199`）cat `mt_nose` ＋ **`NoseTex`** | `:148` 414 ＋ `NoseTex` | **是** |

⇒ **（乙）那一类在这里不成立**：kage 的贴图是**清单的第二个栏位**，不是 `CreateEyeWhiteTexture` 那种 RT
（我先前把 kage 讲成「游戏用 RT 写 slot 0」是把**虹膜／眼白**那条路错套到这一族）。
⇒ 所以那张贴图缺，**只因为提供那一列的 mod 不在**，而原作此时拿到 **null ⇒ shader 宣告的预设**。

**而一个「0 处」不是读数**：我查 `MayugeTex` 在我们这侧 0 处 —— **原作的栏位名就是 `EyebrowTex`**，
我问错了名字。⇒ 这是「仪器量到我自己的猜测」的第五种形状，记在这里免得日後被当成死名字。

### 二、逐族归类

| 族 | 缺时原作得到 | 我们现在代入 | 类别 |
|---|---|---|---|
| 眼线本体 | 宣告的 **white**（a=1 ⇒ 不被 clip ⇒ 实心环，颜色＝`eyelineColor`） | **全透明** 32×32（a≡0）⇒ 被 `_Cutoff` clip ⇒ **什么都不画** | **(丙) 代入值错** |
| kage | 宣告的 **white** | 宣告的 white，**但** `_Color`＝肤色且阴影项 alpha 被强制 1 ⇒ 桃色满圈 | **(丙) ＋ 放大器** |
| 眉毛 7 张 | — | **贴图是真的**（18264 B／512²／100 色，七张逐位元相同） | **不属于三类**：贴图在，缺的是别的 |
| 眉毛 c12 | 宣告的 white | 全透明代入物（217 B） | **(丙) 代入值错** |
| 鼻梁 c06 c12 | 宣告的 white | **暗半透明** `[0.04,0.03,0.04,0.35]` | **(丙)**，**而参考有暗带** ⇒ 见下 |
| 牙齿 | 宣告的 white | **white** | **(丙) 已经对** |

### 三、提案

1. **把「代入什么」从各写一份，改成一条由表决定的规则：代入该 slot 的 shader 宣告的 `deftex`。**
   这正是 `OK_HEAD_DETAIL_TAKEN_OFF=1` 那支臂在做的事，而牙齿那一格**本来就这样做、而且是对的**
   —— 所以这不是新机制，是**把一条已经对的规则套到其余四格**。
2. **但它只对黑族成立**（B 线：黑族 2/2 对上、白族与淡紫族不对）⇒ **规则要按 recipe 分支**：
   白族的 kage 被 ME 换成 **KKUTS** ⇒ 宣告集合不同 ⇒ 要用 **KKUTS 的宣告**，不是 `toon_eyew_lod0` 的。
3. **淡紫族还有第二个缺陷：放大器。** 那一族留在 `toon_eyew_lod0`，而阴影项的 alpha 在无阴影预设下
   被强制 1（原作 0.26）⇒ 代入白之後它仍会满强度 ⇒ **那一格要连 alpha 一起处理**，
   或**索性不画这个部件**（见 4）。
4. **缺 mod 的那一支本来就该走「不画 ＋ 列进缺口清单」**：那张清单已经补好
   （`7ed9e20e4`：head detail 这条路现在也会 `report_missing_mod_part`／`_texture`）
   ⇒ **诚实的缺，比一块编出来的颜色好**；而它与 1 不冲突 —— 1 是「要画就照宣告画」，
   4 是「这一格该不该画」，**而「该不该画」是产品决定，我不自己翻**。
5. **鼻梁这一族先不要动。** 参考**有**暗带，而宣告的白会把它变白（B 线臂开时正是如此）
   ⇒ **这一族的「正确」还没量清**：要先问参考那条暗带是不是 vanilla `mt_nose` 真有贴图、
   或由别的 slot 画的。**不量清就改，等于拿一族换一族。**

### 四、验收条件（**直接用 B 线那张表；一族弄坏就不算修法**）

- **黑族 c09**：kage ＝ (0,0,0)、环的形状对（臂已达成，不能退）；
- **白族 c01 c02 c10**：要变成**纯白环**（现在是几乎看不见的浅肤色）；
- **淡紫族 c04 c05 c11**：要变成**淡紫那一族**（参考 (198,170,218)），**不是**暗李子、**不是**桃色；
- **c12 的鼻梁暗带不能变白**；
- 12 张的**部件数不得因此改变**。

### 五、提案里**没有**的东西（明写）

不写代数、不预测颜色值；参考那条鼻梁暗带的来源**没量**；白族 KKUTS 的宣告集合**没量**；
而 **B 线开阴影那一组仍暗 3 倍是一笔未答**（那一组 alpha 是对的 0.26 ⇒ 另有来源，**目前没有候选**）。

## 2026-12-11（五十四）两条规矩：**没有位置的量解释不了有位置的差异**；**同一个常数的色相吻合不是读数**

### 一、**一个全域常数没有位置 ⇒ 它不可能解释一个有位置的差异**

一般形式：**在为「局部／沿缘／有形状」的差异提出成因之前，先问那个候选在空间上变不变。**
不变的量（全域常数、单一 uniform、per-material 的值）只能解释**强度**，解释不了**范围**；
范围只能来自**逐像素或逐顶点**那一层。
⇒ 这一条是**不必量就能用**的：协调者原本只要先问一句「它是常数吗」。

### 二、**两侧用同一个常数时，色相吻合是恒成立的 —— 它不是读数**

`_ambientshadowG` 两侧都是 `(0.019, 0.027, 0.039)`（逐位元相同）⇒ **B>G>R ⇒ 蓝紫是必然的**
⇒ 「色相对上了」**分不开任何两种可能**。
⇒ 这是「**断言恒成立**」这一族在**跨侧比对**上的形状：先问「这个吻合有没有可能不成立」，
不可能，就别把它写成证据。

### 三、帳本上两笔（**不要让它们看起来已经结案**）

1. **未答**：B 线开阴影那一组的「暗约 3 倍」—— alpha 在那一组是对的 0.26 ⇒ **另有来源，且无候选**；
2. **待补**：`OpenKoikatsuEditor` 这个建置目标。唤醒条件：**别条线那个编辑器关掉之後补建**
   （`83ae685ee` 那一轮它锁着 DLL ⇒ `LNK1104`）。**不为了凑齐去停别人的程式，也不写成验过了。**

## 2026-12-11（五十三）`_ambientshadowG`：**两侧都是全域常数，而 rgb 逐位元相同** ⇒ 差异不在它的值

### 一、它是什么（我们这侧，读表）

**常数（float4 uniform），每一支 shader 都是**，从来不是贴图、也不是逐顶点：
`_ambientshadowG` 在 **70 个** `*Bindings.inl` 的 uniform 表里出现（`ForgeSkin:42` offset 496、
`ForgeEyeWhiteLod:8` offset 96、`KKUTS:88`、`Koikano*`、`Outline*`…），**全部是 `,4,0,0`（float4）**，
而 texture 表里**一次都没有**。喂它的是 `KKRuntimeSharedMaterial.cpp:391`：`V=Scene.Ambient`
（一个**场景全域**），alpha 从 `_ShadowDepth` 来。
⇒ **协调者那条「常数 ⇒ 全域均匀」的支成立**，而下面一节说明它**不足以**解释差异。

### 二、原作那一侧（KK 世代 decomp，`kk_decomp/Assembly-CSharp/ChaShader.cs:250-255`）

```csharp
public static void ChangeAmbientShaodwColor(float depth) {
    Color value = new Color(0.019f, 0.027f, 0.039f);
    value.a = depth;
    Shader.SetGlobalColor(_ambientshadowG, value);
}
```

⇒ **原作也是一个全域常数**（`SetGlobalColor`），而 rgb 是 **(0.019, 0.027, 0.039)**。
我们这侧 `KKRuntimeDisplayProfile.cpp:18` 写的是 **`FLinearColor(0.019f, 0.027f, 0.039f, 0.f)`**
⇒ **三个数逐位元相同**（那一行的注解本来就写著它取自 `ChaShader.ChangeAmbientShaodwColor`）。

⇒ **所以「色相对」是必然的**：那个常数 **B(0.039) > G(0.027) > R(0.019)** ⇒ **蓝紫**，
而那正是 B 线量到的 (66,25,67)／(67,19,54)／(76,28,69) 的色相。**那个蓝紫是原作自己的颜色。**

### 三、alpha：原作 **0.26**，而我们**在无阴影时强制 1**

- 原作：`Character.cs:285` `shadowDepth = Config.EtcData.shadowDepth`，预设 **0.26**
  （`Config/EtceteraSystem.cs:17`、`Character.cs:29`、`CustomConfig.cs:156` 重设也是 0.26）；
- 我们：`material_editor.rs:493` 从 `system.xml` 读 `<shadowDepth>`（缺省 0.26）後**存 `1−depth`**，
  UE 端 `V.A = StudioShadowGlobals ? X : 1−X`，而 maker 设定档里 `StudioShadowGlobals=false`
  ⇒ **算回 0.26，是对的**；
- **但** `KKRuntimeSharedMaterial.cpp:391` 末端：`if(!Scene.EnableShadows && Recipe!=KoikanoSkin) V.A=1;`
  ⇒ **产品预设（无阴影）下 alpha 被强制 1**，即原作量的 **1/0.26 ≈ 3.85 倍**。

### 四、而这解释哪一半、不解释哪一半（分清）

| 现象 | 这一节解释了吗 |
|---|---|
| **色相**（蓝紫、B≥R） | **解释**：两侧同一个常数 |
| **产品预设下的量** | **解释**：alpha 被强制 1 ⇒ ≈3.85 倍 |
| **B 线开阴影那一组仍然暗 3 倍** | **不解释** —— 那一组 alpha 走的是 `1−X`＝0.26、是对的 ⇒ 暗出来的量**另有来源** |
| **「全域、满强度」而原作「局部、沿缘」** | **不是常数造成的** —— 一个全域常数**没有位置**；位置来自**乘在它上面的逐像素那一项**，而在 kage／眉毛这一族那一项是 `_MainTex × _Color`，**而我们的 `_MainTex` 是代入物**（眼线实测 217 bytes／32×32／a≡0；kage 是宣告的白）⇒ **和链 1 同一个成因**，阴影项只是放大器 |
| **身体斑块、虹膜浅蓝** | **没量** —— 那些部件有**真的**贴图，上面那条「缺贴图」的说法**用不上**；不要顺手算进去 |

⇒ **一句话**：那个常数两侧相同，所以它定了**色相**；**量**在产品预设下被 alpha=1 放大约 3.85 倍；
而**位置**（全域 vs 沿缘）要问那一项逐像素的因子，**在眉毛与 kage 上就是我们代入的那张贴图**。
⇒ 眉毛 7 张与淡紫 3 张**合成一笔 (丙)**，而它和链 1 是**同一个机制的两面**。
**我没有动 `EnableShadows` 或那个 display profile 的预设**（产品决定）。

## 2026-12-11（五十二）`_linetexon` 自报的**活性证明**：它印得出来，而且**分得开**（1 与 0 都量到）

同一支 release CLI、**KK 安装**（`F:\Koikatsu\Koikatsu1\Koikatu`）、`Content/CharacterCards/RefCards20261109`
的 4 张**KK1 世代**卡，每张 EXIT=0：

| 卡 | 自报那一行 |
|---|---|
| `klara` | `body line pass _linetexon=1 (card.body_draw_add_line=true)` |
| `lan` | `body line pass _linetexon=1 (card.body_draw_add_line=true)` |
| `qiu_wuji` | `body line pass _linetexon=0 (card.body_draw_add_line=false)` |
| `luo_tianyi_ai` | `body line pass _linetexon=0 (card.body_draw_add_line=false)` |

⇒ 三件事同时得到：**①那一行真的印**（4/4，不是「0 个档」那种空转）；
**②它不是常数**（1 与 0 都出现 ⇒ 它**分得开**，一个永远印同一个值的仪器答不了这一问）；
**③我们这侧的接线是通的** —— 交付值**等于**卡的 `body_draw_add_line`
⇒ **线稿那一关在我们这侧不是被整体关掉的**。

### 而 (丙)7 那 12 张的值**不在这台机器上**（明写）

`F:\Koikatsu\Koikatsu1\Koikatu\UserData\chara\female` **现在是空的**
⇒ 那 12 张今天我开不了 ⇒ **那一格的读数要从 B 线那一侧取**，而自报已经进了读卡器的 log，
正是 `kk_reader_shots` 读回的地方。两条出路都已经先写死：
- 那 7 张交付 **1** 而线仍没出现 ⇒ 往 **`_LineMask` 的内容**去问（那时才值得动那个 dump）；
- 那 7 张交付 **0** ⇒ 问题在**我们为什么给 0**（卡的欄位解析，或原作并不看这个欄位）。

## 2026-12-11（五十一）那一行「目前开着哪些臂」补上环境变数臂：**修法在印的那一侧**

### 洞在哪（量到的）

`Tools/kk_reader_shots.lua:671-686` 的做法是**读回读卡器自己的 log**、grep `OK arm NAME=VALUE`
（**刻意不从 `--launch-env` 取**：一支悄悄掉出去的臂会让那一趟每张表都声称一个它没有的状态，
ERROR_LOG 264-67）。而 **`OK_HEAD_DETAIL_TAKEN_OFF` 自报 0 处**（实测 grep）
⇒ 那一行印 `<none>` 而臂其实开着 ⇒ **一个看起来和真的一模一样的假保证**。

### 改了什么

`profile.rs` 加两个东西（而不是在呼叫点各写一份字串）：
- `arm_line(name, value)` —— **纯函数**，就是 `OK arm NAME=VALUE` 这个形状，让门能拿它去比；
- `announce_arm(name, value)` —— 走 `profile::line`（**stderr ＋ `ffi_log` 两路**，因为视窗化的
  Unreal 没有 console，而那支扫描看的就是读卡器的 log），**每个 `NAME=VALUE` 说一次**
  （每进程一次会「第一张卡印、其余看起来像没有臂」）。
`head_body.rs` 那支臂生效处呼叫它。

### 门（两道）

1. **形状从对侧读**：门去读 `Tools/kk_reader_shots.lua`、断言它真的含 `OK arm (OK_`
   （**找不到就 FAIL** —— 否则这道门钉的是我自己的复述），再检查我们那一行满足那个 Lua pattern
   的要求（值非空、不含 `:`、不含空白，否则会被截断）；
2. **说一次／值变了再说一次／另一支臂不被吞掉**：`announce_once` 的纯版本直接断言三种情形。

### 范围（明写）

我**只**让这一支臂自报。Rust 侧 `OK_*` 的环境读取有数十处，而**大多不是臂**（快取、诊断、开关），
**全面盘点不在这一问里** ⇒ 这一刀修的是「那一行看不见环境变数臂」这个**机制**（helper ＋ 门），
而**哪些臂该自报要一支一支来**。

## 2026-12-11（五十）两条规矩：**从对侧读格式**，与**在共用活树上怎么干净地验自己那一刀**

（两条都该进 `Docs/MEASUREMENT_RULES.md`，**而那个档此刻带着别条线的未提交改动** ⇒ `-o` 洞① ⇒ 先留这里。）

### 一、一道门要比对「两侧是否一致」时，**从对侧的档读出它的格式，不要在门里复述**

2026-12-11 的实例：臂自报那道门不自己写 `OK arm NAME=VALUE` 的 pattern，
而是**读 `Tools/kk_reader_shots.lua`**、断言那个档里真的有 `OK arm (OK_`（找不到就 FAIL），
再拿我们要印的那一行去比它所要求的形状（值里不能有空白、不能有 `:`，否则那个 Lua pattern 会截断）。
⇒ **复述的那种门，钉住的是「我对对侧的信念」，不是对侧。** 两侧于是不可能悄悄漂开。
（同族：「一道门钉住的是你当时以为对的那个构造」——而这一条是那一族**做得到的处方**。）

### 二、共用活工作树上，**只有「HEAD ＋ 只有我的改动」是干净的验法**

别条线未提交的改动会让整个 crate 的**测试建置**红掉（今天两次：`acc_parents`、`ext_parent_world`），
而那不是我的 bug、也不该让我的刀无限期押着。做法：

```powershell
git archive HEAD Tools/ok-extract Tools/ok-card-mods Tools/vendor Tools/kk_reader_shots.lua Plugins Source Config -o t.tar
tar -xf t.tar -C <干净树>        # 105 MB，含 path 依赖与门要读的那几个档
# 覆盖进自己那几个档，然后在那里跑全套测试与 --no-default-features
```

**而 UE 两个目标不必搬进去**：那种破坏只在**测试码**，而**非测试 lib 的 `cargo check` 是绿的**
⇒ **UE 连的是 lib，不是测试** ⇒ 两个目标在主树就建得起来。
⇒ 组合：**测试走干净树、UE 两目标走主树**，而**提交讯息要讲明哪一项在哪里验的**
（「报『测过了』时连 scope 一起报」的具体形式）。

## 2026-12-11（四十九）淡紫那一族：我们这侧算出的是**无阴影的肤色**，而淡紫来自**被我们白化的那个阴影项**

### 追程式与表（不做代数）

`ForgeEyeWhiteLodBindings.inl` 的 offset → cb0 槽，逐行抄下来：

| 输入 | offset | cb0 槽 | 宣告预设 |
|---|---:|---|---|
| `_Color` | 64 | **cb0[4]** | `0.5, 0.5, 0.5, 1` |
| **`_shadowcolor`** | 80 | **cb0[5]** | **`0.6298235, 0.6403289, 0.7469999, 1`（B 最高）** |
| **`_ambientshadowG`** | 96 | **cb0[6]** | — |
| `_MainTex` | 贴图槽 0 | — | **`deftex=white`** |

而 `ForgeEyeWhiteLodProgram.inl` 实际算的顺序（只抄它写了什么）：

1. `r0 = Texture0.Sample(…)`（`_MainTex`）；`r0.w − 0.5 < 0 ⇒ clip`；
2. `r1 = (-cb0[6].wxyz + 1)`、`r1.xyz = mad(-r1.xxx, r1.yzw, 1)`、`r1.w = mad(cb0[6].w, 0.5, 0.5)`
   ⇒ **阴影项由 `_ambientshadowG` 建出来**；
3. `r1.xyz = r1.xyz * cb0[5].xyz`、`r3 = (0.5 < cb0[5].xyz)`、`r1 = saturate(select(r3 ? r2 : r1))`
   ⇒ **那个阴影项再与 `_shadowcolor` 逐通道叠（overlay 形状：大于 0.5 走另一支）**；
4. `r2.xyz = r0.xyz * cb0[4].xyz` ⇒ **`_MainTex × _Color`**；`r1.xyz = r1.xyz * r2.xyz`；
   `r0.xyz = mad(r0.xyz, cb0[4].xyz, -r1.xyz)` ⇒ 最後由光照／ramp 在「亮」与「暗」之间选。

### 我们这侧那三个输入实际是什么

| 输入 | 我们给它什么 | 依据 |
|---|---|---|
| `_MainTex` | **没有** —— `eyeline_shadow_mesh` 明确 `shadow.texture_png=None; runtime_textures.remove("_MainTex")` ⇒ UE 绑不到东西 ⇒ 用**宣告的 white** ⇒ `a=1` ⇒ **不被 clip** | `head_body.rs` 的 `eyeline_shadow_mesh`、绑定表 `_MainTex deftex=white` |
| **`_shadowcolor`** | **被白化** —— `if(!Scene.EnableShadows && U.Name==TEXT("_ShadowColor")) V=FLinearColor::White;`（大小写不敏感，匹配得到 `_shadowcolor`） | `KKRuntimeSharedMaterial.cpp` |
| **`_ambientshadowG`** | 同一个模式下 **alpha = 1** —— 那段注解自己写著「Other families still use alpha 1 in that mode; **their self-shadow is removed with `_ShadowColor`**」 | 同上 |

⇒ 第 2、3 步的阴影项被**中性化**，剩下的就是第 4 步的 **`_MainTex(white) × _Color`**
⇒ **一片平的肤色调**。

### 而这个预测正是 B 线量到的

**臂关＝肤色、臂开＝不透明桃色**（不是淡紫）⇒ 与「阴影项被白化後只剩 `white × _Color`」一致。
⇒ **淡紫在原作来自那个阴影项**（偏蓝的 `_shadowcolor` 叠在肤色上），而**我们把那一项白掉了**
⇒ **与眉毛那道蓝线同一个成因**（四十六），只是这一次被白化的结果不是「少一道线」而是「整片变肤色」。

### 我**没有**做的事（界线）

**我没有**把那个 overlay 算成数字去预测 `(198,170,218)`。
我能说的只有**方向**：宣告的 `_shadowcolor` 是 **B 最高**，而参考那个环也是 **B 最高**（198,170,218）
—— 这是**方向性证据，不是数值吻合**。要真的对上数字，需要原作侧的 `_ambientshadowG` 与光照项，
**那两个我没量**。⇒ 所以这一节的结论只到「**成因是那个被白化的阴影项**」，不到「淡紫＝某个公式」。

### 白族（c01 c02 c10）不在这一节里

它们的 kage **被 ME 换成 KKUTS** ⇒ 输入集合不同（`_ColorMask` 那一族）⇒ 分开问，这一节不碰。

## 2026-12-11（四十八）**仪器没做到你以为它做到的事 —— 四种，而四种都长成「绿／没有变化」**

（这一条本来要搬进 `Docs/MEASUREMENT_RULES.md`，**而那个档此刻又带着别条线的未提交改动**
（三节繁体：「一支回報『我們沒有這個問題』的掃描…」等）⇒ **`-o` 洞①** ⇒ 先留在这里，等它干净再搬。）

| # | 形状 | 实例 |
|---|---|---|
| ① | **门量到了自己** | `OK_NO_LUT` 数到自己的 log 字串；断言文字就在断言自己里面 |
| ② | **变体按构造不可能生效** | `cf_O_eyeline_kage` 在 HEAD 不存在；`EnableShadows=True` 只接到一半 |
| ③ | **你以为你弄坏了，其实没弄坏** | 反面臂的替换字串带中文注解 ⇒ PowerShell 编码让它没匹配上 ⇒ 那一臂根本没装上，而门「通过」 |
| ④ | **夹具／仪器根本没被载入** | `OK_SHADER_DIAG_DUMP` 只设了一半；补齐后那段码又接在我没走的入口上 ⇒ **两次「0 个档」都不是读数** |

⇒ **处方同一个：每一步都要有活性证明** —— 门要证明它看的是**交付物**、变体要证明**设定生效**、
弄坏要证明**真的弄坏了**、而吃外部夹具的门**要先断言它读到的笔数 > 0**。
（④ 是协调者**预测**出来的，而它在同一天就撞上了：预测有效的规矩比事后解释的规矩值钱。）

## 2026-12-11（四十七）身体那条细线**不是 `_ShadowColor`**（说死），而同一支 shader 里的候选是 `_LineMask`×`_linetexon`

### 枚举：`Shader Forge/main_skin` 宣告 **40 个**输入，其中与 shadow／line 有关的四个

| 输入 | 原作宣告 | 我们的表 | 一致？ |
|---|---|---|---|
| `_ShadowColor` | `0.628000020980835` ×3, 1 ⇒ **中性灰** | `ForgeSkinBindings:81` = `0.62800002098083496` ×3 | **逐位元相同** |
| `_linetexon` | `def=1,0,0,0` ⇒ **预设开** | `:23` cb0 offset 308、`:93` 预设 `1.0` | 相同 |
| `_LineMask` | `deftex=black` | `:66` 槽 13／sampler 5、`:79` 预设 black、`:18` `_LineMask_ST` offset 256 | 相同 |
| `_ShadowExtend` | `def=1,0,1,0` | （身体 skin 有绑） | — |

### 判定：那条细线**不是 `_ShadowColor`**，两个互相独立的理由

1. **B 线的负控**：`--launch-extra` 开 `EnableShadows=True` 时**阴影颜色那一半确实生效了**
   （c09 c10 长出斑块），**而那条细线仍然没有出现** ⇒ 若它是 `_ShadowColor`，它本来应该出现；
2. **宣告值是中性灰**（`0.628`³，不像眼线那个 `0.630/0.640/0.747` 是蓝的）
   ⇒ 它画的是**大面积的暗**，不是一道**界线分明的细线** —— 而「斑块」正是中性灰阴影该有的样子。

⇒ **说死**：身体那条细暗线／乳沟线**不是** `_ShadowColor`。
（而「`EnableShadows=False` 把身体的 `_ShadowColor` 也改成白」这件事**仍然成立** ——
那个白化是无条件的，不分 recipe；它只是**不解释那条线**。）

### 同一支 shader 里剩下的候选：`_LineMask` × `_linetexon`

那正是原作的「线稿」通道（`VisibleAddBodyLine` 切的就是 `_linetexon`），而**两侧的宣告完全一致**，
我们也都绑了（`_LineMask` 在身体 skin 的表里 6 处、`_linetexon` 4 处），
而身体的 `_LineMask` **每张卡都有 bytes**（31985 ～ 429754，见四十一）。

**而它缺的两个读数我今天量不到，明写**：
1. **`_linetexon` 的交付值**（1 还是 0）—— 它来自 `card.body_draw_add_line`（`extract.rs:879`），
   而**没有任何诊断印它**（`dump_outfit_audit.rs:122-126` 印 `_ShadowColor`／`_LineColor`／
   `_DetailNormalMapScale`，**没有** `_linetexon`）；
2. **`_LineMask` 的内容**（那条胸下线在不在那张遮罩里）—— 唯一会把它写成档的 dump
   （`session.rs:5179` 的 `log_shader_inputs`，门是 **`OK_SHADER_DIAG`＋`OK_SHADER_DIAG_DUMP`**）
   **只接在另一个 session 入口上**，CLI 这条路**到不了它**（实测：两个开关都设、`dump 档数 = 0`、
   log 里 `SHADER_INPUT` **0 行**）。

### 而这一次的 0 正是**预测中的第四种仪器空转**

我先只设了 `OK_SHADER_DIAG_DUMP`、没设 `OK_SHADER_DIAG` ⇒ dump 目录空的；
补上之后**还是 0**，因为那段码接在我没走的入口上。
⇒ **两次「0 个档」都不是读数，是仪器没响** —— 而我能分辨出来，只因为先问了
「**>0 才算仪器有响**」。这就是协调者预测的第四种：**夹具根本没被载入**。

## 2026-12-11（四十六）眉毛那道蓝边**是 `_shadowcolor`**，而我们用白色把它关掉了（枚举答出来的）

### 枚举：`Shader Forge/toon_eyew_lod0` 宣告的输入**只有 4 个**

| 输入 | 宣告预设（`--oklib shader-prop`，16 行／4 个 bundle 都一致） | 我们绑了吗 |
|---|---|---|
| `_MainTex` | `deftex=white` | **绑**（眉毛 18264 bytes） |
| `_Color` | `0.5, 0.5, 0.5, 1` | **绑**（而眉色我们是**烘进贴图**：`tint_png`） |
| `_Cutoff` | `0.5`（已烘进程式，`a<0.5` clip） | — |
| **`_shadowcolor`** | **`0.6298235, 0.6403289, 0.7469999, 1`** ⇒ **B > R、B > G ⇒ 蓝／淡紫** | **绑**（见下） |

⇒ **那道「眉毛下缘的蓝／紫笔画」只能是 `_shadowcolor`** —— 枚举的好处正是它答得出「没有别的候选」。

### 两侧都对得上，而我们把它关掉了

1. **我们自己的表里也是同一个蓝值**：`ForgeEyeWhiteLodBindings.inl:19`
   `_shadowcolor = (0.62982350587844849, 0.64032888412475586, 0.74699997901916504, 1)`
   —— 与游戏宣告**逐位元相同**；`:7` 说它在 **cb0[5]**（offset 80），`_Color` 在 cb0[4]（offset 64）；
2. **程式确实消费它**：`ForgeEyeWhiteLodProgram.inl` 里 `r1.xyz = r1.xyz * cb0[5].xyz`
   与 `0.5 < cb0[5].x` 的混合模式分支，之后再乘 cb0[4]（`_Color`）与 `r0`（`_MainTex`）
   ⇒ **阴影色进得了输出**；
3. **而我们把它改成白的**：`KKRuntimeSharedMaterial.cpp` 的注解自己写著
   「the card-resolved `_ShadowColor`（ME overrides, **the 0.628 shader default**）」，
   紧接着 **`if(!Scene.EnableShadows && U.Name==TEXT("_ShadowColor")) V = FLinearColor::White;`**；
   `KKPreviewActor.cpp:1356` 的预览材质路径同样 `ShadowTint = FLinearColor::White`
   ⇒ **`EnableShadows=False` 下那个蓝色贡献整个消失** ⇒ **只剩灰色**。
   （名字大小写不同仍然匹配，因为 UE 的 `FString::operator==` 不分大小写。）
4. **负控也吻合**：c04 c06 是**细深眉** ⇒ 下缘那道阴影笔画本来就几乎看不见 ⇒ **两边一样**，
   正是 B 线量到的。

### 判定：这一格落在「无阴影美术方向」那条排除里，而**那条排除的名字比它涵盖的小**

⇒ (丙)3 的成因**不是卡相容缺陷**，是**我们自己的产品设定**（`EnableShadows=False`）
顺手关掉了 **toon 阴影色**，而原作用那个色在眉毛下缘画了一道蓝／紫。
⇒ 这正是协调者转述的那件事（`_ShadowColor` 设白、`_ambientshadowG.a` 设 1）的**一个具体后果**，
而它该归到那条**措辞修正后**的排除里 —— **归类由协调者裁**（B 线正在改那条文字）。
⇒ **我没有去动 `EnableShadows`**：那是产品决定，而且会动到所有卡的受光。

## 2026-12-11（四十五）缺 GUID 清单补上 head detail 整类 ⇒ **c12 的眉毛从 (丙) 变 (甲)**

### 为什么漏（量到的）

- 说出它的只有 `head_body.rs:465` 那条 **eprintln**，而它**不经过** `report_*`、不进 `empty_slots()`；
- **而 `catalog_textures.rs:941-945` 其实早就有同一个两分支回报** —— 只是 head detail 这一族
  **从来没走到那里**：c12 的 `catalog resolve cat=` 行**只有 401 与 403**，
  而它的眉毛（画面上整条没有）在 14 笔缺口行里被点名 **0 次**。

### 改了什么（`head_body.rs:465` 的 `texture_id_taken_off` 分支）

| 条件 | 报哪一条 | 那个理由为什么成立 |
|---|---|---|
| `vanilla.get(cat,id).or(mods.get(cat,id))` 是 `Some(e)` | `report_missing_mod_part(cat,id,guid,&e.name)` | 「那个 id 是纯原版项目，所以部件脱掉」**只有**在那个 row 存在时才真 |
| 是 `None` | `report_missing_mod_texture(cat,id,guid)` | 「那个分类里没有任何项目有这个 id，所以什么都不画」 |

guid 取**同一个** resolve（与 `texture_id_taken_off` 同一个 predicate）——
`face_texture.rs:970-972` 警告过：较松的匹配会取到同分类的**另一个** resolve、**报错 mod**。
去重键是 `(kind, cat, id, guid)` ⇒ 在这里再说一次**不会**重复报（下面的 13→11 就是它在工作）。

### 活性证明（12 张参考卡，改完之后）

| 卡 | 新增的缺口行 |
|---|---|
| c01 c02 c04 c05 c09 c10 c11 | 各 1 笔 `cat412/id9986` |
| c07 | 1 笔 `cat412/id1899` |
| c06 | 1 笔 `cat414/id511` |
| **c12** | **2 笔：`cat414/id1914`、`cat406/id502`** ← 眉毛 |
| c03 c08 | 0 笔 |
| **合计** | **11 笔／9 张卡** |

**13 条 eprintln ⇒ 11 笔**：c07 c09 的 `eyeline` 与 `eyeline_kage` 同 `cat412`、同 id
⇒ 去重并成一笔，这正是去重键该做的（而不是漏报）。

### 门

`head_body.rs` 的 `head_detail_reported_categories::every_head_detail_category_is_still_reachable_by_name`：
**纯函数**（不要卡、不要游戏、不要 bundle），钉 **名字 → 分类** 四条
（`cf_o_mayuge`→406、`cf_o_eyeline`→412、`cf_o_eyeline_low`→413、`cf_o_noseline`→414），
活性证明是「四条都要找到」。
**反面臂**：把其中一条指到错的分类 ⇒ 门红并**点名那一行**
（`` `cf_o_noseline` now resolves category 414 instead of 999 ``）；还原后绿。

**而第一次做反面臂时我自己踩了一次**：替换字串里带中文注解，PowerShell 的编码让它**没匹配上**
⇒ 那一臂根本没装上，而门「通过」了 ⇒ 第二次改用**不含中文**的字串，并**先验证档案真的变了**
（印出「档案里现在有 999 吗? True」）再跑。
⇒ **反面臂本身也要有活性证明**：先证明你真的弄坏了它，再去看它红不红。

### 回报

**c12 的眉毛从「不明缺陷」变成「已写明的排除」**（卡点名了而 mod 不在、原作也设 null）
⇒ **一笔 (丙) 变一笔 (甲)**，靠把清单补对，**不是**靠改画面。

## 2026-12-11（四十四）眉毛那 7 张**不是代入的实色，是真贴图** ⇒ 与 c09 的眼线**不同成因**

### 读数（12 张的 `cf_O_mayuge` 的 `_MainTex`，既有 FIELDS 行 ＋ 导出档逐像素）

| 卡 | bytes | 尺寸 | 不透明像素 | 偏蓝紫（`B>R+8` 且 `B>G+8`） | 相异颜色 | 中位 R | 组 |
|---|---:|---|---:|---:|---:|---:|---|
| **c01 c02 c03 c05 c09 c10 c11** | **18264（七张相同）** | 512×512 | 7887 | **0** | **100** | 183 | **受影响** |
| c04 | 24254 | 512×512 | 4403 | 0 | 92 | 145 | 对照（两边一样） |
| c06 | 19919 | 512×512 | 3852 | 0 | 85 | 128 | 对照（两边一样） |
| **c12** | **217** | **32×32** | **0** | — | — | — | 眉毛整条没有 |
| c07 / c08 | 12701 / 11480439 | — | — | — | — | — | |

⇒ **100 种相异颜色 ⇒ 有内部渐层 ⇒ 真贴图，不是代入的实色**（代入物长什么样有现成对照：
**c12 的 `217 bytes／32×32／0 个不透明像素`**，与 c07 c09 眼线那两笔同一个东西）。
⇒ **支「7 张都是真贴图」成立 ⇒ 与 c09 眼线那条链不同成因**，不能并进那个格子。

### 那道蓝边在**我们读到的来源贴图**里也没有（间接，而假设已验证）

`unity::tint_png`（`tints.rs:461-470`）是**纯逐通道乘法**（`p[i] * c[i]`，带 clamp），
而 c01 的眉色 tint 是 **`[0.8214, 0.8214, 0.8214]`＝中性灰** ⇒ **通道比例完全保留**
⇒ **来源若有一道蓝边，乘完仍然是蓝的**；而我们交付的那张 **偏蓝紫像素 0**（七张都是）
⇒ **我们读到的那张来源贴图没有蓝边**。
这是**间接**读数（乘法的逆推），而它依赖的两个前提都已验证：纯乘法、tint 中性。

### 明确的界线：**原作画出来的那道蓝边，我没量**

我量得到的是「**我们绑了什么**」与「**我们读到的来源贴图里有什么**」。
**原作在画面上那道蓝／紫笔画从哪里来，我没有量**（要么是第二个颜色属性／第二层，
要么是我们根本没读到的来源）—— **不要**用「我们没有」去推「那一侧没有」。
⇒ 下一步若要答它，需要原作侧的属性宣告或一次拍摄，不在我这一侧的仪器范围内。

## 2026-12-11（四十三）支②的判别式是**贴图内容**，不是材质；而「亮面」那一半仍未量

### 读数一：那层淡紫在哪几张卡的脸贴图里（`head.png`，逐像素）

| 卡 | 紫调像素（`B>G+12` 且 `R>G+6` 且 `B≥R`） | 最近 `(198,170,218)` 的点 |
|---|---:|---|
| **c09** | **63954** | **`(332,156)`，距离 0** |
| **c04** | **64070** | **`(332,156)`，距离 0** |
| **c05** | **63973** | **`(332,156)`，距离 0** |
| c01 | **0** | — |
| c06 | **0** | — |
| c12 | **0** | — |

（c11 由前一轮同方法量到同一个点、7375 命中。）
⇒ **三张受影响的卡在同一个像素座标上有同一个值** ⇒ 同一个来源层；
而对照卡**一个都没有** ⇒ **判别式是贴图内容，不是材质**。

### 读数二：材质那一侧**不区分两组**（所以「材质做了什么」不是差异的来源）

肤色（`cf_o_eyeline_kage` 那一行的 tint ＝ `card.skin_color`）与「淡紫 × 肤色」：

| 卡 | `skin_color` | `(198,170,218) × 肤色` | 形状 |
|---|---|---|---|
| c04 | `[0.951,0.921,0.887]` | `(188,157,193)` | R,B > G |
| c05 | `[0.976,0.915,0.889]` | `(193,156,194)` | R,B > G |
| c09 | `[1.000,0.937,0.917]` | `(198,159,200)` | R,B > G |
| c11 | `[0.960,0.897,0.845]` | `(190,152,184)` | R,B > G |
| **c01（对照）** | `[1.000,0.919,0.893]` | `(198,156,195)` | R,B > G |
| **c10（对照）** | `[1.000,0.915,0.875]` | `(198,156,191)` | R,B > G |

⇒ **乘法对两组给出同样的形状** ⇒ 它不是判别式；对照卡**没有东西可乘**（那一层是 0）。
而这个乘积的**色相**（R,B > G ⇒ 偏粉／紫）与 B 线描述的「粉色」**一致** ——
**但这是算术，不是画面**：`_MainTex(淡紫) × 肤色 _Color` 能解释**色相**，
**解释不了「亮面」**（高光那一侧我**没有**量到，需要 specular 路径或一次拍摄）。

⇒ 支②现在的形状：**同一张贴图、同一条材质路径，而那一层只在四张卡上存在**
⇒ 下一步要分的是「那一层本身该不该在那里」（参考那里是淡紫／黑，而我们是粉＋亮）
⇒ 需要高光那一半，而那要 B 线的拍摄或一次 specular 量测。

## 2026-12-11（四十二）两件收口：差异的**符号**，与「缺 GUID 清单漏掉 head detail 整类」这一笔独立待办

### 一、鼻梁暗带与粉色亮面是**同一个符号**：我们画了参考**没有**的东西

读数到此分得出两种符号，而它们的修法方向相反：

| 符号 | 实例 | 成因 |
|---|---|---|
| **我们画了参考没有的东西** | **鼻梁暗带**（c06 c12，2／2）、**粉色亮面**（c04 c05 c09 c11） | 鼻带＝`extract.rs:1740` 我们自己代入的 `solid_png([0.04,0.03,0.04,0.35],32,32)`；粉色＝同一张脸贴图被材质画成粉（支②） |
| 我们少画了参考有的东西 | 眼线环（c07 c09 被 clip、c01 c02 c10 没有 kage 部件）、c12 眉毛 | 代入全透明被 clip／那支臂预设关着／head detail 的 mod 不在 |

⇒ **鼻梁暗带不是「缺 mod」**，是**我们自己的代入**（它连 `cat 420` 都不需要 —— c06 根本没有那张图）。
写明这一点是因为两种符号的修法方向相反：一种要**停止画**，一种要**开始画**。

### 二、独立待办：**卡面向的缺 GUID 清单漏掉 head detail 整类**

这是对那套仪器的判决，不是（丙)2 的附注：**c12 的眉毛肉眼就看得见没了，而那 14 笔缺口行点名它的是 0 笔**。

| 项 | 内容 |
|---|---|
| **漏掉哪些类** | head detail 这一族：**`cat 406` 眉毛、`412` 眼线、`413` 下眼线、`414` 鼻线**（`head_detail_source_spec` 列的就是这些），外加同路径的 `hitomi`／牙齿 |
| **为什么漏** | 说出它的是 `head_body.rs` 的 `head detail …: the mod is not installed` **eprintln**，而那条**不经过** `report_*`／不进 `empty_slots()` ⇒ 读卡器那张清单看不到它 |
| **影响面（实测）** | 12 张参考卡里 **9 张**至少有一笔这种行（c01 c02 c04 c05 c07 c09 c10 c11 c12），共 **13 笔**；其中 **c12 的眉毛是肉眼可见的缺件** |
| **补它的成本** | **低**：那一行同时呼叫 `report_missing_mod_part`（语意已经对：「原作也脱掉／也设 null」那一族）。要加的是 `part/category/id/guid` 四个值，而那一行手上全有 |
| **为什么该补** | 收口条件之一是「**读卡器列出缺的 GUID**」。一个看得见的缺件而清单不说，那张清单对使用者就不够用 |

**提案，未落**（要不要落由协调者排：它会让那张清单多出 13 笔／9 张卡的行）。

## 2026-12-11（四十一）`cat 420` 那个假设：**鼻梁暗带与它无关**（c06 根本没有那一行），而那两张图都不在死名字上

### 第一步：12 张的 `body_detail_id`（既有的 `body normal detail stage=card_value` 行）

| 卡 | 那一行 | 暗带？ |
|---|---|---|
| c02 | `id=2 scale=1.498 bytes=463952` | |
| c04 | `id=2 scale=1.498 bytes=463952` | |
| c09 | `id=3 scale=0.796 bytes=484402` | |
| **c12** | **`id=3 scale=2.000 bytes=484402`** | **← 暗带** |
| **c06** | **（没有这一行 ⇒ `cat 420` 的 `NormallMapDetail` 没载进来）** | **← 暗带** |
| c01 c03 c05 c07 c08 c10 c11 | （没有这一行） | |

⇒ **两张暗带卡在这条轴上不同类**：c06 **没有**那张图，而**和 c12 同 `id=3` 的 c09 没有暗带**
⇒ **这个假设被削弱，鼻梁暗带与 `cat 420` 无关。**
而（三十八）／（四十）已经把它钉在另一处，且解释力更强：**`extract.rs:1740` 的 `noseline` 那一支
代入 `solid_png([0.04,0.03,0.04,0.35], 32, 32)`** —— 一块 **32×32 的实色暗半透明**，
铺在鼻线 mesh 的 UV 岛上 ⇒ **「矩形」这个形状正是它**，而且 c06 c12 **2／2** 都解释得到。

### 第二步：那两张图绑到哪个名字 —— **都不在死名字上**

| 名字 | 我们的宣告表 | 原作／mod 侧 | 身体部件实际 bytes |
|---|---:|---:|---|
| `_LineMask` | **57 处** | **274 处** | c01 c06 31985、c02 c04 129145、c09 304191、c12 429754（**都有**） |
| `_NormalMapDetail` | **26 处** | 5 处 | c02 c04 534650、c09 419838、c12 584845、c06 **53561917** |
| `_linetexon`（`VisibleAddBodyLine` 的开关） | **14 处** | 6 处 | — |

⇒ 「我们把它绑在一个没人宣告的名字上」这一支 **排除**（三个名字都有宣告、也都有 bytes）。

### 而这一步翻出一条该给 B 线的线（**不是结论，是时序**）

**同族的那个缺陷今天确实存在过，而它正好打在「细节法线的强度」上**：
`_DetailNormalMapScale` 这个值（`extract.rs:877` 从 `card.body_detail_power` 写进材质）
在 UE 那侧**一直被写进死名字 `_NormalDetailScale`**，直到今天 `3c5dda279` 才改对
⇒ **在那之前，身体的细节法线强度从来没有到过 shader**（而每卡 22–33 个部件带非零值，c01 身体 1.5）。
⇒ **若 B 线那次 A／B 的建置早于 `3c5dda279`**，那「参考有、我们没有」的细线这一类
**在那个建置上本来就不可能出现**；重建后再拍一次才算读数。
**这是时序推断，不是我量到那条线会出现** —— 要 B 线有 slot 与参考图才验得出来。

## 2026-12-11（四十）条 1 的链全通了：**我们代入全透明，原作代入 shader 宣告的白** —— 而根因是同一个 block 的三支

### 读数（既有仪器，没加探针）

| 卡 | `cf_O_eyeline` 的 `_MainTex` | 尺寸 | `a≥128` 的像素 | alpha 最大 |
|---|---:|---|---:|---:|
| **c09** | **217 bytes** | **32×32** | **0** | **0** |
| **c07** | **217 bytes** | **32×32** | **0** | **0** |
| c04（对照，笔画画得出来） | 184742 | 1024×1024 | 113107 | 255 |
| c01（对照） | 28974 | 512×512 | 30907 | 255 |

12 张卡的 `_MainTex` 长度：**只有 c07 c09 是 217**，其余 28974 ～ 9186195
⇒ 而 c07 c09 正是「**连 slot 0 的贴图也落到那个未安装的 mod**」的那两张。

### 链（两侧都有量到的依据）

1. **我们这侧**：`extract.rs:1744`（`mesh.texture_png.is_none()` 之后的那个 block）
   给眼线／眉毛代入 **`solid_png([0,0,0,0], 32, 32)`** —— **全透明**（实测 32×32、alpha 全 0）；
2. `ForgeEyeWhiteLodProgram.inl:9-13`（唯读，`0xbf000000` 就是 −0.5）：
   `r0 = Texture0.Sample(…)` ⇒ `r1.x = r0.w − 0.5` ⇒ `if (r1.x < 0) clip(-1.0)`
   ⇒ **`_MainTex.a < 0.5` 整张 clip** ⇒ component `visible=1 hidden_in_game=0` 而画面上什么都没有
   （正是 B 线在 c09 上量到的）；
3. **原作那侧**：贴图是 null ⇒ Unity 代入 shader **宣告**的预设，而 `Shader Forge/toon_eyew_lod0`
   宣告 **`deftex=white`**（608 个 `chara` bundle 里 3 处宣告，**没有一处是 black**）⇒ `a=1` ⇒ 不被 clip
   ⇒ `rgb = 1 × _Color` ⇒ **整片实色环**，颜色来自卡（c09 的 `eyelineColor` 是黑）
   ⇒ 正是 B 线在原作上量到的 **实心黑环 `(0,0,0)`**。

⇒ **两侧同一个处境（贴图落到未安装的 mod）给出相反画面，而差别就是「代入什么」：
我们代入全透明（被 clip），原作代入 shader 宣告的白（画出来）。**

### 而根因是**同一个 block 的三支**，这解释了三笔 (丙)

```rust
if mesh.texture_png.is_none() {
    if ln.contains("hitomi")            { simple_iris_png() }
    else if ln.contains("noseline")|…   { solid_png([0.04,0.03,0.04,0.35],32,32) }  // ← 鼻梁暗带（c06 c12，2/2）
    else if ln.contains("eyeline")|"mayuge" { solid_png([0.0,0.0,0.0,0.0],32,32) }  // ← 眼线看不见（c07 c09）、眉毛（c12）
    else if tooth|canine|tang           { solid_png([1.0;4],8,8) }                  // ← 这一支做对了：白
}
```

- **鼻线那一支代入的是「暗、半透明」**（`rgb≈0.04, a=0.35`）⇒ 一块暗带，而原作代入宣告的白
  ⇒ 这就是 c06 c12 的 2／2；
- **眼线／眉毛那一支代入全透明** ⇒ 被 clip ⇒ 什么都没有；
- **而牙齿那一支的注解自己写著正确做法**：「A missing source MainTex uses the shader's white default」
  ⇒ **同一个 block 里，一支做对、两支做错**。
- 眼线那一支的注解写著「The game simply has no texture on that pass」 ——
  **这个前提就是错的那一步**：游戏确实没有贴图，而 Unity 会代入 shader 宣告的预设（白），
  不是「不画」。⇒ 错的前提写在注解里，于是代入值跟着错。

### 修法与界线

`OK_HEAD_DETAIL_TAKEN_OFF` 那支臂做的**正是**「取不到贴图时代入宣告的白」，
而 `d085850d7` 已把它从 `rgb=1` 修成 `rgb = tint` ⇒ **修法大概已经在树上，只是预设关着**。
**而我没有去翻那个预设**：那是**八张卡**都会动到的产品决定，而淡紫三张在臂开着时会画什么**还没量**
（协调者明确划的界线）⇒ 由它排「臂开着拍八张」给有 slot 与参考图的 B 线。

### 白族与淡紫不在这条链上（各自独立）

- **c01 c02 c10（白族）**：HEAD 根本**没有 kage 部件**（那支臂开着才拆得出来）⇒ 另一个原因，不是 clip；
- **c04 c05 c11（淡紫）**：那一层在我们的脸贴图里，而 `cf_O_face` 画成粉色亮面 ⇒ 见（三十九），
  支①支③已排除，剩支②。

## 2026-12-11（三十九）粉色亮面那个三叉：**支①与支③都排除，剩支②（同一张贴图，材质把它画成粉色）**

### 支①「我们扫的那张不是真正被画的那张」——**排除**

两件读数合起来：

| 读数 | 内容 |
|---|---|
| 长度对照（5 张卡） | 导出的 `head.png` 与 `OKTEXSET-FIELDS` 印的 `cf_O_face` **`_MainTex` 欄位长度逐张相同**（c01 263415、c04 432591、c05 457229、c06 289241、c12 328157）⇒ 我扫的就是那个欄位 |
| 那两笔 ME 记录 | `OKTEXSET-SLOTS … name=cf_O_face runtime=6 shader_textures=4 **record_without_bytes=2 ["_MainTex","_NormalMap"]**` ⇒ ME 记了要换 `_MainTex`，**而没有 bytes** |

而 UE 那侧（`KKRuntimeMaterial.cpp:283-333`，唯读）三件事决定结果：
1. `Add` 在 `!Bytes && Length==0` 时 **什么都不绑**（`:284`）；
2. `Add` 是**先写者赢**（`:285` 的 `for(Existing) … return true`）；
3. `shader_textures` 回圈跑在 `Add(TEXT("_MainTex"),V.png,…)` **之前**（`:321` vs `:333`），
   而**脸是 skin**（`ShaderKind` 不在 `2/8/9/11` 那个 item 分支里）。

⇒ 那两笔「有记录没 bytes」是 **no-op** ⇒ **绑进 `cf_O_face._MainTex` 的就是 `V.png`**，
而 `V.png` 就是 part 的 `png`（`ffi.rs:2058`），也就是导出那一份（`session.rs:6172` 的断言：
`part.png == mesh.texture_png`）。**⇒ 支①排除。**

### 支③「是同一张的其中一层，而合成的后一步覆盖掉了」——**排除**

那层淡紫是在**最终合成结果**里量到的（7375 命中、最近点 `(332,156) rgb=(198,170,218)`，
c01 c10 为 0 的负控），而上面刚证明**最终合成结果就是被绑的那一份** ⇒ **没有「后一步」** ⇒ 排除。

### ⇒ 剩**支②**：同一张贴图，而材质／shader 把它画成粉色亮面

**而这是消去法得到的，不是正面量到的** —— 我**没有**量到高光／gloss／ramp 把淡紫变粉的那一步。
支②里**已排除一个候选**：ME 把 `cf_m_face_00` 切成 **KKUTS** 这件事**不区分两组** ——
12 张里 9 张都切（c04 c05 c09 c11 受影响，而 **c01 c02 c03 c10 c12 也切**，c06 切 `KKUTSitem`、
c07 c08 没切）⇒ 「因为切了 KKUTS 才粉」这条死。

### 这一问的形状，和我们反复踩的那个同族

**「你量的那个产出物，是不是真的就是被用的那一个」** —— 同族的前两次是
「`cargo test --lib` 不建 `ok-extract.exe`」与「断言押在被生成的输出、而变量住在产生器」。
这次的分辨方式是**一条链**：档 ← `p.png` → FFI `V.png` → UE `Add(_MainTex, V.png)`，
而链上那个会抢先的东西（ME 的 `shader_textures`）被量出**没有 bytes**。

## 2026-12-11（三十八）**一个机制解释三笔 (丙)**：head detail 的「mod 不在」我们保留 prefab 贴图、原作设 null

### 读数（12 张参考卡，既有的 `head detail … the mod is not installed` 行，没加探针）

| 类别 | 哪几张卡有「mod 不在」 | B 线看到的症状 | 对应 |
|---|---|---|---|
| **412 眼线** | **c01 c02 c04 c05 c07 c09 c10 c11（8 张）** | 「我们这侧没有眼线环」的**正是这八张** | **8／8** |
| **414 鼻线** | **c06 c12（2 张）** | 「鼻梁暗带，我们这侧才有」的**正是这两张** | **2／2** |
| **406 眉毛** | **c12（1 张）** | 「眉毛整条没有」的**正是这张** | **1／1** |

而那一行自己讲了机制（`head_body.rs` 的 head detail 路径）：

```
head detail cf_o_mayuge cat=406 id=502 shader=Shader Forge/toon_eyew_lod0:
the mod is not installed, so the original has 99999999 here and its texture is null;
we keep the prefab's own (not yet changed)
```

⇒ **原作把贴图设成 null，我们保留 prefab 自己的** ⇒ 三个部位的表现不同只因为 prefab 那张贴图长得不同
（眼线：画不出环；鼻线：一块暗的；眉毛：空的）。

### 为什么这**不**落在那条写明的排除里

收口条件写的是「差异只来自使用者没装的 mod」**而且**「缺口在**同样缺**的时候与原作一致」。
这三笔的 mod 两侧**同样缺**，而画面**不一致** ⇒ **是真 (丙)**，不是 (甲)。
⇒ 而它们共用一个根因 ⇒ **修一处可能同时动到八张＋两张＋一张**。

### 仪器的验收：**卡面向的缺 GUID 清单漏掉这一整类**

c12 的眉毛肉眼就看得见没了，而 **那 14 笔缺口行里点名它的是 0 笔**
（`item missing`／`missing mod part`／`other category`／`missing mod texture` 全都没有）——
说出它的是**另一条**行（`head detail …: the mod is not installed`），而那条**不进** `empty_slots()`。
⇒ 收口条件要求「读卡器列出缺的 GUID」，而 **head detail 这一类（cat 406/412/413/414）整类不在那张清单上**
⇒ **仪器的缺口**，不是画面的缺口。**最便宜的修法**：那一行同时呼叫 `report_missing_mod_part`
（它已经是「原作也脱掉／也设 null」那一族的正确语意）。**提案，未落。**

### 两件仍未量（明讲）

1. **`cf_O_mayuge` 在 bundle 侧有几个材质槽**：我们这侧**没有**第二材质路径
   （`eyeline_shadow_mesh` 是**专为眼线手写**的：复制 stroke、改名 `_kage`、取 renderer slot 1 或具名后备），
   所以真有 slot 1 我们也不会建那个部件。而要读 bundle 侧的槽数只能像（十五）那样一次性跑 ——
   且那段注解已记著**代价**：枚举不存在的槽会扰动状态（当时让 13 个测试变红）⇒ **没跑**。
2. **原作在 id 缺失时是否另有回退**：若它真的设 null，参考那一侧也不该有环，而参考**有** ⇒
   这一问在原作／B 那一侧，不在我这边。

### 而眉毛那道蓝线，两支便宜候选都已排除

| 候选 | 读数 | 结论 |
|---|---|---|
| 蓝线在我们合成的**眉毛贴图**里但被抹平 | c01 c05（受影响）与 c04 c06（对照）**偏蓝紫像素都 0.0%**；c01 c05 中位 RGB `183,183,183`（＝`tint 0.82`×白，**结构上就中性灰**） | **不在** |
| 蓝线在我们合成的 **`head.png`** 里 | 偏蓝紫比例 c01 **0.0%**、c05 **0.7%**、c04（对照）**0.7%**、c06 0.0%、c12 0.0% ⇒ **与受影响集合不相关**（c04 与 c05 还逐数相同 1884） | **不相关** |

⇒ 剩下的候选就是第 1 件没量的那个（第二材质槽），而眉毛那七张与眼线八张**形状相同**
（都在 head detail 这一族）⇒ 它很可能也走上面那同一个机制，**但这是假设，没量**。

### 鼻梁暗带：矩形那个形状指向贴图，而读数把它钉在**部件**上

扫我们合成的 `head.png`：c06 与 c12 **没有**共同的暗带（两者同时比另三张暗最多只有 **3 阶**，是噪声；
c12 整张还更亮：233 vs 220）⇒ **不在脸贴图合成那一侧** ⇒ 走另一支：**另一个部件画的**
⇒ 而它正是 **cat 414 鼻线的 2／2**（协调者猜的 `toon_nose_lod0` 那一族是对的方向，
而机制不是「黑色预设」，是**我们保留了 prefab 的鼻线贴图，而原作把它设 null**）。

## 2026-12-11（三十七）R14 (5) 收口：Scale 是**活的**、ST 是**潜在的**，两行都改名并上门

### 两个名字的正确拼法（都有表可查）

| 我们原本写的 | 该写的 | 我们的绑定表宣告 | 原作／mod 侧宣告 |
|---|---|---:|---:|
| `_NormalDetailScale` | **`_DetailNormalMapScale`** | **26 处**（`ForgeSkinBindings:22`、`KKUTSBindings:103`、`KoikanoSkinBindings:18`…） | **87 处** |
| `_NormalDetail_ST` | **`_NormalMapDetail_ST`** | **9 处** | 0（Unity 的 `_X_ST` 是自动生成，不列在属性表里，所以这个 0 是预期） |

`session.rs` 读的也正是这两个 key（`_DetailNormalMapScale`、`_NormalMapDetail_ST_x..w`）⇒ 两侧对得上。

### 12 张参考卡上的读数（用既有 audit 行，**没加探针**）

| 名字 | 读数 | 性质 |
|---|---|---|
| **Scale** | 每卡 **22–33 个部件非零**，而且 **ME 主动覆写**（c01 身体 `stage=me_override was=Some(0.0) now=1.5`） | **活的**画面缺口 |
| **ST** | 12 张卡 **0 个部件**非预设（分母每卡 22–35 行，仪器有响） | **潜在**缺口 |

⇒ **两种都修**，差别只在：Scale 这一改**有画面后果**（细节法线强度本来根本没到 shader），
ST 这一改今天**没有**画面后果，但**写到一个没人宣告的名字本身就是错的** ——
哪天有卡带非预设 ST，它会静默地什么都不做。

**而 ST 那一栏我量错过一次**：第一轮用 `OK_PROFILE=1`，而 `OKTEXSET-ST` 的门是 **`OK_TEXSET=1`**
⇒ 第一轮「有 ST 行的部件数 = 0」是**针扎错了**，不是「全是预设」。
（第五次。分辨方式还是同一个：**先看分母**，`OKTEXSET` 行数 0 就不是读数。）

### 门

`accessories.rs` 的 `the_detail_normal_bindings_use_names_our_tables_declare`：
从 `KKPreviewActor.cpp` 解析三个 binder（`SkinScalar`／`SkinColor`／`SkinTexture`，**支援的写法写在门旁**），
**按它们携带的资料**找出细节法线三件套（不是按名字 —— 名字正是被测的东西），
再断言每一个都出现在 `Plugins/**/SharedShaders/*.inl` 的宣告里。
两道活性证明：解析到的绑定 **≥20**、找到的宣告表 **≥10**，否则 FAIL。

**而这道门第一次跑就抓到我自己的 parser bug**（名字收尾引号后面紧跟 `TEXT(` 的 `)`，
我切参数时切成空字串）⇒ 它**红**了而不是悄悄通过 —— 这正是活性证明存在的理由。

## 2026-12-11（三十五之二）一个「名字对不对」的问题，**分母是名字，不是那一格**

协调者对 R14 (5) 写的两支互斥预测（「原作没人用它 ⇒ 无后果 ⇒ 结案」／「原作有人用 ⇒ 真缺口」）
**对任何一个名字都不成立** —— 因为那一格里有**四个名字**，而它们各自落在不同格：

| 名字 | 落在哪一格 |
|---|---|
| `_NormalMapDetail`（贴图） | 原作侧 5 处 ＋ 我们宣告 ⇒ **已修** |
| `_NormalDetail`（旧名） | 两侧 0 ⇒ 死名字，已不再用 |
| `_NormalDetail_ST` | 我们**宣告的是** `_NormalMapDetail_ST`（9 处）⇒ 写入落空 ⇒ **还开着** |
| `_NormalDetailScale` | 两侧都 0 处宣告 ⇒ 写入落空 ⇒ **还开着** |

⇒ **把四个名字当一件问，就问不出互斥的答案。**
这条和「数字上的分裂，先怀疑仪器」同一族：**先确定自己在数什么的单位**（这里是**名字**），
再去设计那支预测。

## 2026-12-11（三十五）R14 (5)：贴图那一半已修，而 `_ST` 与 `Scale` 仍落在没人宣告的名字上

**明讲查的是哪一侧**：下表「原作／mod 侧」来自 `--oklib shader-prop _ unity3d 8`
（覆盖率 **bundles=1954、declarations=16221**，扫的是本机**游戏 bundle ＋ 已安装 zipmod**的宣告），
「我们」来自 `Plugins/**/SharedShaders/*.inl` 的绑定表（唯读）。

| 名字 | 原作／mod 侧宣告 | 我们的绑定表 | 判定 |
|---|---:|---:|---|
| `_NormalMapDetail`（贴图） | **5 处**，全是 `Shader Forge/main_skin`、`deftex=bump` | 多处（`KKUTSBindings:167`、`KKUSSBindings:80`、`ForgeSkinBindings:54`、`KoikanoSkinBindings:70`…） | **已修**：`KKPreviewActor.cpp:6913` 绑的就是它；`KKRuntimeMaterial.cpp:325-329` 的注解记著那一刀 |
| `_NormalDetail`（旧名） | **0** | 0 | 死名字，贴图已不再走它 |
| **`_NormalDetail_ST`** | 0 | **0**（我们宣告的是 `_NormalMapDetail_ST`，**9 处**） | **还开着**：`KKPreviewActor.cpp:6906` 写旧名 ⇒ 那个 ST **到不了任何 shader** |
| **`_NormalDetailScale`** | 0 | 0 | **还开着**：`:6902` 写进一个两侧都没人宣告的名字 |

⇒ 所以这一格**不是**「原作没人用它 ⇒ 无画面后果 ⇒ 就地结案」：
**贴图那一半已经修好**，而同族的 **`_ST` 与 `Scale`** 仍写在死名字上，其中 `_ST` 有合理的画面后果
（细节法线的 tiling／offset 退回预设）。两处都在 `KKPreviewActor.cpp`（不在我的只读清单里），
是两行改名级别的修法 —— 但**「`ShadowParams.NormalDetailST` 实际上有没有非预设值」我没量**
⇒ 不自己落刀，交协调者排。

## 2026-12-11（三十四）`KKUSS` 那个 `bundles=0`：**仪器没坏，是那个 shader 不在本机** ⇒ 收掉

| 问 | 答 |
|---|---|
| `shader-prop … kkuss` 回 `bundles=0`，是「针扎错了」吗？ | **不是**。扫全部 86 个 zipmod 的 manifest：**0 个 archive 注册 `Name="KKUSS"`** ⇒ 没有 bundle 可扫 ⇒ 这个 0 是正确读数 |
| 那 c03 的 `registered=true` 从哪来？ | `accessories.rs:534` 的**刻意短路** `is_kkuss_shader`（`why=kkuss`），排在清单检查之后、树路径之前 |
| 它的理由（注解原文的意思） | 我们自己的 UE 程式画那一族，所以「一份没有列 KKUSS 的注册清单不能拒绝它」⇒ **c03 的眼线与 c12 的鞋是已声明的排除**（我们比参考更完整，那台机器的 KK 载不动那个包），**不是缺陷** |
| 「仪器没装上」的原因 X ／成本 Y | **X＝那个 shader 不在本机**（不是拼法、不是分类、不是扫描集合）；**Y＝取得并安装 KKUSS 包** —— **而且不需要**：对错不靠它判定 |
| 「是一族还是一个个案？」 | **c03 与 c06 不同族** ⇒ c06（`main_alpha` 不宣告 `_Color`）是**单一个案**；c03 属于另一个**已记录**的桶 |

⇒ **不新建扫描、不改工具**，这一格结案。

## 2026-12-11（三十三之三）协调者的三条裁定，照它写下

### 一、规矩**由产出那个实例的那条线写**；另一条线只补实例、不新增节

两条线各自把同一条规矩写进同一个档，谁都没错 —— 是**没说谁写**。
⇒ 「过度失效是绿的」与「开卡不做每张卡的快取（可判定版本）」**归痛点线**（实例是它量的）
⇒ 我撤回自己那两节是对的，**而且不必再搬**；我若有自己的实例，等那个档干净后**只加实例、不加节**。
⇒ 而我那次是用**编辑精确撤回**、不是 `git checkout --`（档粒度会连同未提交的工作一起退掉）
⇒ 这是「以档为单位的操作碰到以 hunk 为单位的意图」那条的**正向实例**：撤回后那个档只剩他们的 42 行。

### 二、**位置性的操作，碰到以身分为单位的意图**（这一族能预测下一个坑）

- `--amend` 改的是「**HEAD 上那一笔**」，不是「**我那一笔**」—— 而共用分支上 HEAD 随时被推进
  （这次已经推到 `d67e635db`）；
- `git commit -o <档>` 取的是那个 path **整个工作树**的内容，不是我挑的那些 hunk；
- `git checkout --` 是**档粒度**，不是我要撤的那个 hunk。
⇒ **预测下一个**：`git reset HEAD~1`、`git revert HEAD`、`git push --force`、`git stash`／`stash pop`
—— 全都以**位置或档**指定，而意图是「**我的那一笔／我的那几行**」
⇒ **在共用树上用它们之前，先核「那个位置现在是不是我的」。**
而这一条的来源是一次**近失**而不是一次事故：**正是那个检查挡下来的**（所以它证明检查有效）。

### 三、中文 commit 讯息那条的收口

坑不在「用什么写」，在**事后加工**：我用 PowerShell 的 `-replace` ＋ `Set-Content` 去补验证那一行。
⇒ **讯息档一次写完，验证那一行也包含在内；写完不要再用任何 shell 工具去改它。**

## 2026-12-11（三十三之二）`916cbfae3` 的讯息是乱码 —— 内容正确，而那是我自己踩的旧坑

那一刀（`pass=` 栏位 ＋ 去重优先留带原因的那一笔）的**内容与验证都正确**，
但 **commit 讯息整段是乱码**：我用 PowerShell 的 `-replace` ＋ `Set-Content -Encoding UTF8`
去把一行验证结果补进讯息档 ⇒ 踩了「**中文 commit 讯息要用 Write 工具写**」那条已知的坑。

**而我没有 `--amend` 修它**：修之前先核 HEAD，发现**已经被别条线推进到 `d67e635db`**
⇒ `--amend` 会改写**他们的**那一刀 ⇒ 照「共用树上不要改写历史」留着，用这一节更正。
⇒ 它那一刀的讯息内容，等同本档「三十三」整节（第 1～4 步与驗證行）。

**两条合起来**：
- 讯息档（任何含中文的）**一律用 Write 工具写**，不要用 PowerShell 的字串改写；
- 要 `--amend` 之前**先核 HEAD 还是不是自己那一刀** —— 共用分支上 HEAD 随时会被别条线推进，
  而 `--amend` 永远改写 HEAD，不管那是谁的。（这次正是这个检查挡下来的。）

## 2026-12-11（三十三）重叠量到了 ⇒ 落便宜的那一步；而那 653 笔**收口成一个预期原因**

### 第 2 步：重叠（291 张卡池里开成功的 47 张，`OK_DIAG=1`）

| | 笔数 |
|---|---:|
| 保留的行 `pass=push`（带 `why`） | **216** |
| 保留的行 `pass=catalogue`（无原因） | **437** |
| **被去重吃掉的第二趟：push 迟到** | **235** |
| 被去重吃掉的第二趟：catalogue 迟到 | 90 |
| **重叠（两趟都看到的缺口）** | **325／653（49.8%）** |

**216 + 437 = 653，与加 `pass=` 栏位之前一致** ⇒ 这是「我没改行为」的可验证形式。

### 第 3 步落了：去重**优先留带原因的那一笔**

那 437 笔里 **235 笔 push 那一趟其实走到了、手上就有 `why`**，只是迟到被去重吃掉
⇒ `remember` 改成「后到的那一笔带 `why=` 而存著的没有 ⇒ 取代」
⇒ 带原因的行 **216 → 451／653（69%）**，**完全不动选取路径**。
仍然**一行一槽**；反向不降级（后到没原因的不会盖掉有原因的）—— 两向都有测试。

### 第 4 步**不做**，而它带唤醒条件

残量 **202 笔**只有目录那一趟看得到 ⇒ 要它们带原因得把原因从选取路径接出来（贵）。
**但归因在实质上已经完成**：`why` 只有**一种**值（`no archive here declares its GUID`），
而整族 653 笔已定性成「**使用者没装那些 mod**」⇒ 那 202 笔缺的是**仪器覆盖率**，不是知识。

> **第 4 步不做。唤醒条件：`why` 出现第二种值。**
> （届时「只有一种原因」不再成立，那 202 笔的归因才重新有知识价值。）

这是「例外要有过期机制」的正向版本：**一个延后也要带它的唤醒条件**，否则它和「忘了」长得一样。

### 主线上的那句话

**那 653 笔（47／47 张卡每张都有）收口成一个预期原因：使用者没装那些 mod。**
推导链：两个发射点字眼相同且共用去重键 ⇒ 带不带原因取决于哪一趟先到 ⇒ 216／437 不是两种原因；
而有 `why` 的那些里 `why` 只有一种值 ⇒ 落在主线收口条件**已经写明的那条排除**
（差异只来自使用者没装的 mod）⇒ **这一族结案，不是待办**。

### 那个新仪器**预设关闭**

`gap seen again pass=…` 只在 **`OK_DIAG=1`** 下印，而且只印已有资料、**不问任何新查询**
⇒ **开卡路径没有多一笔**。（它存在的理由：去重只留先到的那一笔，所以「重叠」在既有输出里是隐形的。）

### 规矩「数字上的分裂，先怀疑仪器」的**正向**实例

> **若凭感觉选，我会选成第 4 步那条贵的。**
> ⇒ 先量那一步（重叠 325／653、push 迟到 235），省下的是**整条贵路**。

（这两条规矩本来要搬进 `Docs/MEASUREMENT_RULES.md`，**而那个档此刻带着别条线的未提交改动**
—— 两节繁体的「過度失效是綠的」与「開卡不做每張卡的快取」⇒ **`-o` 洞①成立** ⇒ 我把自己那两节
**精确撤回**（用编辑改回去，不是 `git checkout --`，那正是规矩十三），内容先留在这份档里，等它干净再搬。）

## 2026-12-11（三十二）那 437 笔「没有 `why`」：**不是 (a) 也不是 (b)，是两个发射点共用一个去重键**

**预测写在读之前**（互斥）：(a) 多数是同一原因、只是走了不记录它的路 ⇒ 修仪器；
(b) 真的不同原因 ⇒ 要像五个出口那样画新图。**读程式的答案是 (a) 的实质，但机制比预期的更前面。**

- `report_empty_slot` 有 **5 个呼叫点，全部传非空的 `why`**：
  `extract.rs:2015`（`no archive here declares its GUID`）、`:2159`／`:2165`（`no catalogue entry for it…`）、
  `:2259`、`accessory_extract.rs:101`（变数 `why`）⇒ **没有「不设 `why` 的路径」这种东西。**
- **而 `outfit_gaps::log`（`:290-300`）是第二个发射点**，印的字眼一模一样
  （`ok-extract: card … outfit N item missing part=… cat=… id=… guid=…`），
  **按构造没有 `source=`／`why=`**：它的资料是 `Gap`，而 `Gap` 只有 `part/category/id/guid`（`:33-39`）。
  它只从 `extract.rs:3642` 被叫一次 —— **目录那一趟**。
- **两者注册同一个去重键**（`:295` 的注解自己写了）⇒ **同一个缺口最后带不带原因，取决于哪一趟先到**
  ⇒ 216／437 那个分裂**不是不同原因**，是**哪一趟先到**。
- 复核（12 张代表卡，折行接回后）：`item missing` **293 笔、取到 `why` 的 141 笔**，
  而 `why` 分布只有**一种**值（`no archive here declares its GUID`）⇒ 与上面的机制一致：
  有 `why` 的全部来自 `report_empty_slot` 的同一个呼叫点。

**要修的是仪器，而它比「在那条路上也设 `why`」贵一点**：目录那一趟（`of_outfit`，`:59-`）是从
`select_card_clothes` 回 `None` 推出缺口的，**原因留在选取路径里面**（`lookup_entry` 那一层）
⇒ 要让 `Gap` 带原因，得把它从选取路径接出来。
**最便宜的中间步**：让两条行**可区分**（目录那一趟印 `item missing (catalogue pass)`），
这样「数某一类有几笔」不会再把两者混成一堆。**提案，未落。**

## 2026-12-11（三十一之二）`other category` 那一行现在讲出自己的来历

那一行 **37／47 张卡都会印**，而它进的是卡面向的 `empty_slots()` 清单
⇒ 一行把**我们资料结构的性质**说成卡的缺陷，污染的正好是「我缺哪些 mod」那张清单。
改成（`outfit_gaps.rs:264-267`）：

```
why=a number collision in OUR catalogue, not a gap in the card: one flat table answers across
categories, while the game asks per category and never sees this row. Nothing is worn, and the
original wears nothing either
```

并在注解里写明原作侧依据（`ChaListControl.cs:9/41-53`、`ChaControl.cs` 的 13/13 null 检查）、
它是这一族**印最多**的一行（46 笔／37 of 47），以及它保留 `part=other-category` 标签
供卡面向清单把它排在真正缺 GUID 的行之下。
（改之前核过：既有测试只钉 `part=`／`cat=`／`source=`，**没钉 `why=`**。）

## 2026-12-11（三十一）出口 ③ 的原作侧答案：**原作也跳过** ⇒ 我们对齐（预测 A）

**预测写在读之前**（互斥）：A＝原作的查表**按分类** ⇒ 自己分类落空即 null ⇒ 那件东西被丢掉
⇒ 我们对齐；B＝原作会落到别的分类那一列 ⇒ 我们在 **37／47 张卡**上是错的。**结果是 A。**

读数（KK 反编译，唯读）：
- `ChaListControl.cs:41-53`：`GetListInfo(type, id)` 是 `dictListInfo[type]` 再 `[id]`
  （`:9` 的型别是 `Dictionary<CategoryNo, Dictionary<int, ListInfoBase>>`）
  ⇒ **按分类**查；`TryGetValue` 任一层失败就 `return null`。
  ⇒ **别的分类那一列根本到不了呼叫端手上**。
- 呼叫端的分母：`ChaControl.cs` 里 `GetListInfo(` 共 **13 处**，
  **13/13 都在 3 行内有 null 检查**（`!= null`／`== null`），0 处没有
  ⇒ null 的后果一律是「这一项不套用」，不是拿别的东西顶。

⇒ **出口 ③ 对齐，这一格结案**：那 46 笔（37／47 张卡）是**预期缺口**。
⇒ 而更要紧的是它反过来说明**「跨分类命中」是我们自己造出来的现象**：
我们的 `get_slot` 在本分类没有时会**跨分类回答**（`list.rs`：「then the lowest category」）——
原作的容器结构**产生不出**那个答案 ⇒ `report_cross_category` 把它拒掉，
正是把我们这张平表拉回原作的按分类语义。（与 `fb4063ac9` 那条「原作是 `List` 而我们折成唯一键」同族：
**容器形状不同，答案就会多出来或少掉。**）

### 顺带补上 ② 那个 0 的解释（照「一类恰好 0 时要讲得出为什么」）

②（`ERROR KKEx entry missing`：zipmod **在**、但没有那一列）的 0 **不是仪器没对准** ——
匹配词是从 `push.rs:851` 抄的。活性控制：以 `OK_DIAG=1` 跑 5 张代表卡，
c07 有 **5 笔 `lookup … zip_hit=Some`**（其余四张 0 笔）⇒ **那条分支进得去**
⇒ 这个 0 的意思是「这个卡池里，zipmod 在的时候**都有那一列**」。
**限界**：机会数很小（5 张里只有 1 张、共 5 笔有 zip 命中）⇒ 这个 0 的分母薄，别当成「这类问题不存在」。

### 头条数字与下一个分母（写进计划，不在这一轮做）

**`outfit N item missing` 653 笔、47／47 张卡每张都有** —— 这是这台机器上 KK 卡相容度的头条数字。
限界：只有 **216／653** 被 `why=` 取到（全是 `no archive here declares its GUID`）
⇒ **还有 437 笔没有归因**，那 437 就是下一个分母。

## 2026-12-11（三十）`Shader Forge/main_alpha` 的完整属性表：**它不宣告 `_Color`**

`--oklib shader-prop _ unity3d 8`（覆盖率 **bundles=1954、declarations=16221**；main_alpha 出现 728 行
＝ 26 个属性 × 28 个 bundle，内容逐字相同）⇒ 它的 **26 个属性**是：

`_MainTex`(white)、`_AlphaMask`(white)、`_AnotherRamp`(white)、`_NormalMap`(bump)、`_DetailMask`(black)、
`_liquidmask`(black)、`_Texture2`(black)、`_Texture3`(bump)、
`_ShadowColor`(0.628,0.628,0.628,1)、`_SpecularColor`(1,1,1,0)、
`_SpeclarHeight`(0.985)、`_SpecularPower`(0)、`_rimpower`(0.5)、`_rimV`(0.75)、`_ShadowExtend`(0.5)、
`_outline`(1，Back Culling)、`_DetailBLineGA`(0)、`_LiquidTiling`(0,0,2,2)、
`_liquidftop`／`_liquidfbot`／`_liquidbtop`／`_liquidbbot`／`_liquidface`(0)、
`_alpha_a`(1)、`_alpha_b`(1)、`_Cutoff`(0.5)。

⇒ **表里没有 `_Color`** ⇒ **c06 那一笔（`cf_m_eyeline_kage` 被 ME 换成 `Shader Forge/main_alpha`）
确实属于「游戏写 `_Color`、而目标 shader 不宣告它」那一类**（之前只是推论，现在有完整属性表）。
⇒ 它是那一族里**唯一**由这张表确认的成员（另一笔 c03 走 KKUSS，宣告仍未量 ⇒ `bundles=0`，仪器没装上）。
⇒ 这一格是底层盘点、不是主线，量到这里停。

## 2026-12-11（二十八）三条规矩的正确形式，与两个 UE／卡片侧的读数

### 规矩十：门的红要红在**自己的工作树**，推到共用分支的那一笔必须是绿的

「红着交付、明写为什么红」只在**独占的树**上成立。这棵树 C／E／F 共用，红测试会让别组的验证变红
（AGENTS.md 的硬规定）⇒ 正确形式是：
**门落进工作树的那一刻要是红的（验过、记下红在哪、两个方向各点名），而推上共用分支的那一笔是绿的。**
（2026-12-11 的做法：门一刀、修法一刀，**同一轮落完**。）

### 规矩十一：以原始码文字为量的门，最危险的不是漏抓，是**抓到一部分之后指错人**

`MainItemPlus` 在 `KKRuntimeSharedMaterial.cpp:248` 用 `==TEXT("…")`，其余用 `.Equals(TEXT("…"),…)`
⇒ 只抓 `.Equals` 的门**不会平凡通过**，它会**红在一个无辜的名字上**（看起来在工作、报的还是具体名字）。
⇒ 这种门除了活性证明（数量下限 ＋ 锚点），还要**把被量物的所有写法都量一遍**，
并把「我支援哪几种写法」写在门旁边。

### 规矩十二：例外要有**过期机制**

一个没有过期机制的例外，会在它的前提消失之后继续生效，**而且没人会发现**。
⇒ `XUKMI_STANDIN` 的每一条都被反向钉住：它哪天拿到 UE 程式，门就红着要求把它搬走。

### 规矩十三：以**档**为单位的操作，碰到以 **hunk** 为单位的意图，就会多做或少做

- 2026-12-11（我）：反面臂要撤销**一个 hunk**，我用 `git checkout --`（**档粒度**）
  ⇒ 连同那个档里**还没提交的门**一起退掉，得重写；
- AGENTS.md 已有的兄弟：`git commit -o <档>` 取的是**那个 path 整个工作树的内容**
  ⇒ 会把**别人**在同一个档里未提交的改动一起提交。
⇒ 同一句话的两个方向：自己的工作被多撤，别人的工作被多提交。

### UE 侧的一个限界（协调者核出，我这边照它读）

`MakePartMaterial`（`KKPreviewActor.cpp:1352`）**是编辑器限定的**：`ApplyPartMaterial`（`:3851`）在
`#if !WITH_EDITOR` 那一支 `:3858` **无条件 `return`** ⇒ 打包版只有两种结局：
有 `Shadow->CookedMaterial` 就用它，否则 `SetRenderInMainPass(false)`／`SetRenderInDepthPass(false)`／
`SetCastShadow(false)`、**整个不画**。⇒ **任何依赖 `MakePartMaterial` 的行为都是编辑器限定**，
谈 UE 那侧的配方时要分清是哪一支。

### c08 的徽章：**服装没有徽章槽**（而原始 id 这条路量不到）

- **已量**：c08 的四件服装在 appearance 模型里**全部 `emblem: [false, false]`**
  ⇒ 没有徽章槽 ⇒ 徽章 id 即使非 0 也不会被画 ⇒ **c08 身上没有这一类的第二个缺口**。
- **未量**：`emblemeId`／`emblemeId2` 的**原始数值**。`properties` 这条路不带它们
  （379 个 `clothes.parts.*` 键只有 `colorInfo`／`hideOpt`／`sleevesType`），
  而 `cat 431` 走的是**目标（targets）**那条路 ⇒ 要数值得走编辑器／MCP 或加探针，**没加**。
- **限界**：`emblem: [false,false]` 是**服装支援不支援**的能力旗标（清单列给的），
  不是「卡上写了 0」—— 两者不同，不要当同一件引用。

## 2026-12-11（二十七）案二落了：一致门（`b7fcf5993`，红）＋ 放行 `EyeWPlus`（`9130d08e9`，绿）

- **门**（`accessories.rs` 的 `me_shader_xukmi_gate_tests`）：解析 `KKRuntimeSharedMaterial.cpp` 里
  对 `AdditionalShader` 的比对名字，与我们这侧 `xukmi/*` 的接受集合**双向**比。
  - **活性证明**：`>= 20` 个名字 ＋ 三个锚点（`KKUTS`／`xukmi/EyeWPlus`／`KKUSSitem`）；
    **反面臂**：把匹配词换成不存在的 token ⇒ 红在「parsed only 0 names」，**不是平凡通过**。
    （一个什么都没找到的解析器必须失败 —— 否则单向比对会 vacuously green。）
  - 解析器吃 UE 的**两种写法**（`==TEXT("…")` 与 `.Equals(TEXT("…"),…)`）：这一点是量出来的 ——
    `MainItemPlus` 在 `:248` 用的是前者，只抓 `.Equals` 会漏掉它、门就会**红错人**。
  - standin 那一侧（`MainAlphaPlus`：我们接受、UE 无配方）是**宣告的例外**，而例外被**反向钉住**：
    它哪天拿到 UE 程式就必须搬走，否则例外会无声过时。
- **落在今天的树上是红的**，而真实的漂移就是它的正面控制（不是人造的反面臂）：
  `UE has a program, we refuse the switch: ["xukmi/EyeWPlus"]`。
- **修法**：`usable` 的条件改成从 `XUKMI_WITH_UE_PROGRAM` 念，**不再手写名字**（手写那一份在 UE 长出
  程式之后还拒了它）；名单加入 `xukmi/EyeWPlus` ⇒ 门转绿。
- **为什么不把共用树留在红的状态**：这棵树 C／E／F 共用，红的测试会让别组的验证变红
  ⇒ 门与修法分成两刀**但同一轮落完**，树最后是绿的。
- **案一**（名单只存一份资料档、C++ 那个 switch 由它生成）**留在计划、不排程**：
  影响面 1/47，而门已经把「无声漂移」那一半收掉了。
- **`9130d08e9` 的驗證补完（两个 UE 目标都过）**：那一刀当时只建了 game 目标（`may-build` 回
  **wait／EXIT=3**，点名另一条线的编辑器 pid 50704 锁着 DLL）。该编辑器关闭后再单独跑一次
  `may-build` ⇒ `go`／EXIT=0 ⇒ 建 **`OpenKoikatsuEditor` Win64 Development** `EXIT=0`。
  连结链：`ok_extract.lib` 07:15:52 → `OpenKoikatsu.exe` 07:16:20 →
  `UnrealEditor-OpenKoikatsu.dll` 07:16:43（两个产物都比 lib 新 ⇒ 都重连过）。
  **没有改写 `9130d08e9` 的讯息**：它上面已经有别的提交，而共用树上改写历史会伤到别人
  ⇒ 补记写在这里并指名那一刀（规矩十三的同一个精神：别用粗粒度的操作去做细粒度的事）。
- 一个自己的失误：做反面臂时用**整档 regex 改写 ＋ `git checkout --`** 撤销，把同一个档里
  **还没提交的门**一起退掉、得重写一次 ⇒ **反面测试要用能精确撤销的手段（改回去），
  不要用 `git checkout --` 去撤销一个还带着未提交工作的档。**

## 2026-12-11（二十六）`EyeWPlus` 的分母：**47 张开成功的 KK 卡里 1 张**，而且就是 c08

### 先撤回一个我自己产出的假读数

我扫 101 张 `Content/CharacterCards/CrowdAPNG` 得到「0 张要 `xukmi/*`」——
那 **101 次开卡全部失败**：它们是 **KKS** 卡而我指向 KK 安装，工具明确拒绝
（「… is a Koikatsu Sunshine card and … is a Koikatsu 1 installation」），`obj=0`、
连一条 `me shader switch` 都没有 ⇒ 那个 0 是**拒绝的产物，不是读数**。
⇒ 这正是「量测的解析失败绝不能产出一个『通过』值」挡的东西。

### 改用 291 张的混合卡池，失败分类后再算分母

| 类别 | 张数 | 它是什么 |
|---|---:|---|
| **开成功的 KK 人物卡** | **47** | 真分母 |
| 世代不符（KKS 卡、`KKCoordeF` 服装卡） | 61 | 工具明确拒绝 |
| 其他错误 | 183 | 抽样 14 张：绝大多数是 **`no payload after IEND`** ⇒ **根本不是人物卡**（overlay／maintex／eye 等贴图 PNG） |

⇒ **47 张里有 `xukmi/*` 切换的 4 张；要 `EyeWPlus` 的 1 张**，
即 `Koikatu_F_20261120235925769_Kipfel_CCB-114.png` ——**就是 c08 本人**（4 笔切换）。
⇒ 影响面：**1/47**（而 12 张代表卡里 1/12）；修法的收益是这一张卡上 3 个材质 4 笔走对配方，
而它的**价值不在张数**，在于那是两份手写清单**已经漂移**的证据（反方向还有 `MainAlphaPlus`）。

## 2026-12-11（二十五）眼线这一格**停在这里**的状态（带着全部已量事实）

### 已关掉

| 族 | 机制（全部已量） |
|---|---|
| **白 c01 c02 c10** | ME 把 kage 换成 **KKUTS** ⇒ `_MainTex` 未绑 ⇒ 宣告白=1、`_ColorMask` 未绑 ⇒ 宣告黑=0 ⇒ 颜色项权重全 0 ⇒ `rgb = 1`、`o0.w = 1.0` ⇒ **不透明纯白**；`_Color`（暖肤色）权重 0 ⇒ 三张肤色互异却**逐位相同**。B 线独立从**形状**也判定「白是 kage 画的」（填满整个 kage 轮廓、边缘贴边 2.8–4.1 px；分母只有 c01＋c02，c02 有 34% 在轮廓外 ⇒ 它写「最可能」）⇒ 两条互相加码 |
| **黑 c07 c09** | slot 0 吃游戏写的 `eyelineColor`（prefab authored 是白而观测是黑 ⇒ 只能来自那一写）；B 线藏 kage 只动 5 px、环还在 |

### 已排除（各带读数）

- 「多出来的材质槽不画」：submesh=1、材质 2 ⇒ 多出的材质**再画一次**同一个 submesh；
- 「kage 是 front-cull 的描边第二 pass」：两族 cull 都是 **Back**，有 outline pass 的是 KKUTS 不是 kage；
- 「深度／队列藏住 slot 1」：两槽同 shader ⇒ 同状态、同一批三角形（结构性）；几何上眼线 46/46 顶点在脸**前面**；
- 「kage 的 `_Cutoff` 把它裁掉」：两槽、八张卡都是 **0.5**；
- 「ME 换 shader 新造材质、吃新预设」：`val.shader = value.Shader` 作用在**既有**材质上，该档的 `new Material(` 只给 Projector 与导出；
- 「白来自脸贴图」：B 线的形状读数关掉（而我们这侧「近白是 0」那条**不算**排除，见规矩九）。

### 还开着的：只有淡紫三张（c04 c05 c11）

它只需要一件事：**kage 那个空的 `_MainTex` 槽在执行期贡献为零**。
而「宣告 ≠ 执行期代入」（A≠B）那个取值**在不加探针、不动程式的前提下量不到**
⇒ 照协调者的停止条件停在这里，**不为了关掉它而加探针**（12-11 那 13 支红就是这样来的）。

**下一步要量什么**（留给有量测手段的时候）：一个 `SetTexture(prop, null)` 之后的 `toon_eyew` 材质，
在**原作执行期**对 `_MainTex` 采样出来的 RGBA。分母：淡紫 3/8 张（我们合成的脸贴图里逐卡复现，
最近距离 d=8 在同一个像素 (332,156)），反面控制 c01/c10 **0** 个蓝占优像素。

### authored 白那个候选的分母（补完停住节用；量完就停）

kage 的 **prefab authored `_Color`**，八张卡：**白 `(1,1,1,1)` 恰好在 c01 c02 c10**（3/3 对上白族），
其余五张是暖的 `(0.941,0.855,0.830)`。⇒ 分母 **3/3 within 8**。
而它的**解释角色已经被二十三节取代**，分两面说清楚：

- **白族不需要它**：那三张的 kage 是 KKUTS，而 KKUTS 的颜色项**权重是遮罩**（宣告黑=0）
  ⇒ authored `_Color` **根本不进输出** ⇒ 白与它是否为白**无关**（白来自 `_MainTex` 的宣告白）。
- **而 `toon_eyew` 那一族需要它**：`ForgeEyeWhiteLodProgram.inl:29/31` 是 `rgb = 1 × _Color`
  ⇒ authored `_Color` **直接进输出** ⇒ 淡紫那三张（authored 暖）预测**暖环**
  ⇒ 与观测的淡紫矛盾 ⇒ 这正是「还开着」那一问的另一种说法。

⇒ 所以那个 3/3 是个**巧合**（三张 authored 白的，恰好就是三张被 ME 换成 KKUTS 的），
而且它现在**不承担任何解释**。分母记在这里，停住。

### （历史）白族当时缺的那个数字

KKUTS 的代数要 **`_MainTex = 1` 且 `((_Color−1)+_ColorMask) = 1`**；
已量：`_Color` 由游戏写成 `skinMainColor`（暖，而 ME 不写 `_Color`）、`_ColorMask` 宣告是**黑**、ME 不写它
⇒ **没有任何已量来源给得出那个 1** ⇒ 白族的输入来源仍未定，而唯一还站着的候选是
「kage 的 prefab authored `_Color` 恰好在 c01 c02 c10 是 `(1,1,1,1)`」这个 3/3 的巧合（分母还没撑大）。

## 2026-12-12（二十七）独立小格：**c07 的上眼皮中段左右不对称 ~1 px**（一个没有症狀对应的真事实）

| 栏 | 内容 |
|---|---|
| **事实** | c07 的上眼皮中段（±40%，逐栏、镜像对齐）L／R 差 **mean 0.0088 直径（≈1.1 px）、max 0.0541（≈6.8 px）**；而 **c08／c01 为 0.0001–0.0002** ⇒ c07 是另两张的 **32–88 倍** |
| **可重现性** | 两种分箱（9 栏取中央三栏平均 ＝ 0.0064／20 栏逐栏 mean ＝ 0.0088）**同一量级** ⇒ 不是分箱假象。而那个 `max 0.0541` **降级**：只有一栏（frac +0.15），该栏 L／R 各只有 **4／7** 个顶点 ⇒ 在那个顶点数下「每栏取最低点」是嘈杂的估计量 ⇒ **承重的是那个 ~1 px 的带平均** |
| **它解释不了什麼** | c07 单眼 22–37 列那个现象 —— **那个现象已证实是合成**（B 线 add.156：那些「露出」是皮肤被压暗约 10，不是虹膜色；而它就是 c07 那两条带，EyeSort 反转会让它们消失）⇒ **所以这个不对称**没有要解释的对象** |
| **旁证（粗）** | 整张脸网格的镜像检验：**c07 24.0%** 的顶点没有镜像伴点，**c08 13.1%／c01 14.0%**（全部 2,695 顶点）⇒ 13–14% 是底，c07 约 **1.7 倍**。**限定：四舍五入键值比对、容差 1e-4，容差边缘会被算成缺伴点 ⇒ 只能说方向，说不出多少** |
| **要不要追** | **现在不追**（没有症狀对应，而它是 1 px）⇒ **而若将来 c07 出现一个真的几何单眼现象，这是第一个该查的地方** |

⇒ **而这一格为什麼要单独开**：它是「一个未解释的几何事实，而它要解释的那个现象已经改名」⇒
**若让那一格的结案把它一起带走，它就从帳上消失了**，而下一次有人会重新发现它。

## 2026-12-12（二十八）那张「我们这一侧两眼对称」的表（逐项带数字，取代原来那句「全镜像」）

| 量 | c07 | c08 | c01 | 判读 |
|---|---|---|---|---|
| 虹膜网格上缘 L−R ／直径 | 0.0000 | 0.0000 | 0.0002 | 对称（五张卡版见二十四） |
| 上缘内外斜率 | 0.0102／0.0102 | 0.0117／0.0117 | 0.0107／0.0105 | 对称 |
| 眼线遮盖 reach ／直径 | 0.2325／0.2325 | 0.0829／0.0830 | 0.3291／0.3293 | 对称 |
| **上眼皮中段（逐栏）** | **mean 0.0088** | 0.0001 | 0.0001 | **c07 破了它**（见二十七） |
| 材质 | 两眼共用 `cf_m_hitomi_00` | 同 | 同 | 对称（结构性） |
| 虹膜贴图 | byte-identical | 同（SHA `EECB9F22…`） | 同 | 对称 |
| 取样位置 | `baked_R = 1 − baked_L` 精确 | 同 | 同 | 对称 |
| **`uv2`／`uv3`** | **`mean_R+mean_L = 1.000000`** | 同（逐位元） | 同（逐位元） | **精确镜像** |
| **`uvs`** | **0.998483** | 同（逐位元） | 同（逐位元） | **镜像 ＋ 一个固有的 −0.001517（≈0.19 px）** |
| `uv4` | n=0 | n=0 | n=0 | 虹膜没有这一条 |
| 法线（N·L） | — | 0.469／0.471（0.4%） | — | **不对称，但归到亮度那一格**（遮挡是几何，光改不了遮挡） |

⇒ **而 expression UV（`ok_part_eye_expression_uvs`）不必单独量**：`EyeDraw::expression_uv`
（`eye_gaze.rs:26`）是 `uvs` 与 `main_texcoord_st` 的**纯仿射函数**（kind 1 ＝ 乘加 ST，kind 2 ＝ 原样）
⇒ **它镜像与否完全由这两者决定，而它继承 `uvs` 的同一个 0.0015，不新增不对称。**

⇒ **这张表的用途**：**任何「单眼」的现象，先对一遍这张表** —— 一个结构性的对称一次排掉所有
「我们这一侧的某个量不对称」的候选；而现在它还多一个功能：**它指名 c07 的眼皮是唯一的例外**。

## 2026-12-12（二十九）**眼部来源资产的固有性质表** —— 比对这个网格之前先读这一份

> **这里的每一个数都是那个资产**本来就有的**，不是我们算出来的。**
> 比对眼部任何东西之前先读它：今晚我们在**同一个虹膜网格**上付了两次
> （一次把缩放比当长宽比、一次把一个固有的 UV 偏移当成可能的不对称），而两次的成本各是一轮量测＋一个错误的方向。

### 几何

| 性质 | 值 | 从哪里读的 |
|---|---|---|
| 虹膜部件顶点数 | `cf_Ohitomi_L02`／`R02` 各 **179** | `SKINREST … n=` |
| 眼白顶点数 | **随卡而变，不是固有性质**：c08／c01 各 **107**，而 **c07 各 36** ⇒ **c07 用的是另一个眼白网格** ⇒ 而它的 rest y 跨度也不同（0.03419 对 0.04317）⇒ **这一列原本写 36，那是 c07 的值被当成共用值（2026-12-12 更正）** | `SKINREST … n=` 三张卡 |
| 眼线顶点数 | `cf_O_eyeline` **364**；`cf_O_eyeline_low` **364** | 同上 |
| 脸网格顶点数 | `cf_O_face` **2,695** | 同上 |
| **虹膜的原生长宽比（rest b/a）** | **0.9019**（c07／c08／c01 三张**相同**）⇒ **横向比竖向宽** | rest 顶点的 y 跨度 ÷ x 跨度 |
| **虹膜网格是共用的，眼白不是** | 虹膜 rest 跨度三张卡**逐位元相同**（y 0.04560、x 0.05056）⇒ 共用；**而眼白随卡**（c07 36 顶点／y 0.03419；c08・c01 107 顶点／y 0.04317）⇒ **所以「rest 是两侧共用的 bind」这句话对虹膜成立、对眼白**不成立** —— 凡拿 rest 当共用基線，先确认是哪一个部件** | `SKINREST … rest` 三张卡 |
| **【B 线那个「预设黑贴图 alpha ＝ 1」被碼推翻（两条预设路都是 0）；而链收到只剩一项，而那一项也量成 0 ⇒ 於是矛盾落在**那个 masked 的 return 改写**上，而它在已建好的资产里，我读不到】** | **①那两条预设路都是 alpha 0**：`KKRuntimeOutlineVertex.cpp:26`（解 `"black"` 这个名字）⇒ **`FColor(0,0,0,0)`**；`KKPreviewActor.cpp:1249-1250` 的 `OKAppearanceEmptyTexture()` ⇒ **`Memzero(Pixels,4)`** ⇒ **⇒ **两条独立的路都是 (0,0,0,0) ⇒ 她那个候选死，而高光那一项在 T_black 下是 **0**** ⇒ **⇒ **②而那个 max 的三项我把名字钉死了**：`ForgeEyeBindings.inl` 的偏移 ÷16 ⇒ `_MainTex_ST` 48/16＝**3**、`_overtex1_ST` 64/16＝**4**、`_overtex2_ST` 96/16＝**6**、`_expression_ST` 144/16＝**9**、`_isHighLight` 128/16＝**8**、`_exppower` 160/16＝**10**，而贴图表是 `_MainTex` 0／`_expression` 1／`_overtex2` 2／`_overtex1` 3 ⇒ **与 program 的 `cb0[3]`／`cb0[4]`／`cb0[6]`／`cb0[9]`、`cb0[8]`、`cb0[10]` 与 `Texture0..3` **六比六全中** ⇒ 那个映射是证明不是推论** ⇒ 於是 `:60` 展开 ＝ **`o0.w = max(_MainTex.a, 高光.a × _isHighLight, 表情.a × _exppower)`** ⇒ **⇒ **③而 `_expression` 我量了：**三张卡全是 `expression=none`、`shader_tex_keys=[]`**** ⇒ 它在读卡器那一侧也落到 `"black"` 预设 ⇒ **表情那一项也是 0** ⇒ **⇒ **所以 `o0.w` 应该就等於 `_MainTex.a` ⇒ **那个像素应该被裁掉** —— 而画面说没有 ⇒ **一个真的矛盾****** ⇒ **⇒ 而那个矛盾有一个具名的落点：`KKRuntimeSharedMaterial.cpp:683-684` 的註解说 **parent builder 会按 blend mode 改写 program 最後那个 `return o0;`，而 masked 的改成 `return float4(o0.rgb, **1.0**);`** ⇒ **⇒ **而 ForgeEye 是 `BLEND_Masked`（`:878`，而它也不在 `:784` 的 translucent 範围）⇒ **若它的 return 也被那样改写，alpha 就是 1，主贴图的透明永远到不了 opacity mask ⇒ 洞与黑色同时解释完**** ⇒ **⇒ 而**我读不到它**：全树 `o0.rgb` 只有 **2 命中**，都在那个註解与那个 debug 函式的锚点清单里（而那个 0 这一次是真的：阳性对照就是註解本身）⇒ **那个改写发生在材质资产建置时，不在 runtime C++** ⇒ 而那个註解只点名 **M_KKUTS**，没有点名 ForgeEye ⇒ **所以「`M_ForgeEye_Fg_Flat` 的 return 有没有被改写」是已建好资产的性质 ⇒ 具名未验，而它是这一格唯一剩下的一问** | 九处读碼 ＋ 三趟 CLI ＋ 两次带阳性对照的扫描；**驗證：782 passed / 0 failed / 604 ignored、`--no-default-features` 0、`may-build` go、两个 UE 目标各 0（exe 21:32:41、dll 21:33:04）** |
| **【而我撤回又再撤回一次，而那本身要记】** | 我先说 `:687` 那个 `return float4(o0.rgb,1.0)` 的改写是成因 ⇒ 再因为 `ForgeEyeProgram.inl:77` 是 `return o0;` 而**宣布那个假设死** ⇒ 而现在 `:683-684` 的註解说**那个 `return o0;` 正是被改写的对象** ⇒ **⇒ **所以我第二次那个「死」判错了：我拿**原始档**的内容去否证一个**建置时改写**的假设，而那两者本来就应该不同**** ⇒ **⇒ 而规矩：**一个「原始档里长这样」的读數，否证不了一个「建置时被改写」的假设 —— 那两者本来就不同；要否证它，得读那个**产物******（而那正是今晚第四次「我读的是哪一条路」，而这一次是「哪一个阶段的产物」） | 自我更正；**而这一笔是今晚唯一一个我判死又判活的假设** || **【那个判别子答了，而答案是协调者的第一支：**同一个 `face_detail_entry`，两个不同的清单** —— 错的是 `--oklib` 那条路】** | 协调者问「读卡器与 CLI 走的是同一个 `face_detail_entry` 吗」⇒ **⇒ 我用**同一个游戏根、同一张原作 PNG**，只把 `--oklib card <base_v1>` 拿掉（＝普通 extract 那条路）：**c07 `overtex1=none overtex2=none`、c01 同样、而 `IRISHL` **0 笔**（那一支 `?` 提早回传）；而 c08 照样解对（`id=1/2` ⇒ 9240 B／7776 B）** ⇒ **⇒ **所以：**那个分歧不在函式里，在它的输入里** —— 带 `--oklib` 的那条路的 mod 清单里有那些 mod 列（基础库的索引），而普通那条路没有 ⇒ **命中协调者预先写下的第一支，而那一支他自己标成「优先，因为它影响的远不只高光」****** ⇒ **⇒ 而它同时把 B 线那个问题答掉（她问「为什麼读卡器 `lens=0` 而 CLI 解出东西」）：**读卡器走的是普通那条路，而它回传 `none` —— 与参考一致 ⇒ 读卡器是对的，而对的行为**已经在这棵树里****** ⇒ **⇒ **所以那个缺陷的範围窄到：**`--oklib` 转卡那条路**，而它的产物是 OK 卡 ⇒ **那张错的高光会被烘进卡内 pack，永久地**（协调者那条「落在转换路径上的缺陷要问它会不会被写进一个保存的产物」） | 三趟 CLI（**输入：同一游戏根 ＋ 同一原作 PNG，差别只有 `--oklib`**）；**而「那张卡的 pack 里真的有那张错的贴图」我没有验（要先有一张转出来的 OK 卡）** |
| **【而 c07 那个洞的「中间一层」找到了：ForgeEye 的输出 alpha 是**三层取 max**，所以主贴图透明**不足以**裁掉那个像素】** | B 线要的关键读碼：共用 ForgeEye 在 `_MainTex` alpha ＝ 0 时输出什麼、它的 `BLEND_Masked` opacity 从哪来 ⇒ **⇒ **①`:878`**：ForgeEye 不在 AlphaComposite 清单、也不在 `OKRuntimeSharedMaterialTranslucent`（`:784` 的範围）⇒ **`BLEND_Masked`** ✓ **②`ForgeEyeProgram.inl:77` ＝ `return o0;`** ⇒ alpha 是带出来的（**我原本以为是 `:687` 那个 `return float4(o0.rgb, **1.0**)` 的改写 ⇒ 那个假设死**）**③而 `:60` ＝ **`o0.w = max(r0.w, r1.w)`**，而 `:59` ＝ `r1.w = max(r1.w, r3.y)` ⇒ 展开成 **`o0.w = max(_MainTex.a, 高光项, 表情项)`**（`:36` 的 `Texture0` 用 `cb0[3]` 的 ST ⇒ `_MainTex`；`:47` 的 `r0.w = r2.w * cb0[10].x` 来自 `cb0[9]` ST 的 `Texture1` ⇒ `_expression`；`:51/:55` 的 `r3` 来自 `cb0[6]`／`cb0[4]` ⇒ 那两层 overtex） ⇒ **⇒ **所以：**主贴图在那里是 (0,0,0,0)（我实测第 384–460 列整列 alpha＝0、RGB＝0，100%），而输出 alpha 仍可由表情层或高光层撑起来 ⇒ 那个像素没被裁掉 ⇒ 我们画了**** ⇒ **⇒ 而那是一个**忠实的移植**（这些 program 是从原作反编译出来的）⇒ **所以差异必在它的**输入**：那张表情贴图、它的 ST（我们这一侧 `_expression_ST` ＝ **(3, 3, −1, −0.8)**，非单位）、或 `cb0[10].x`／`cb0[8].x`** ⇒ **⇒ 下一问具名：**原作那一侧的 `_expression_ST` 与那张表情贴图在那几列的 alpha** —— 而那在 B 线 | 六处读碼 ＋ 一次读档（我 dump 的 PNG）；**而「表情层在那几列的 alpha 到底是多少」我没有量 ⇒ 具名未验** |
| **【而 B 线要的逐顶点 TSV 倒出来了，而它独立重现她那个区间】** | 新诊断（`OK_IRISDUMP` 下多写一个 TSV）：`E:\OpenKoikatsu\Saved\Reports\A_IrisDump_20261212\c07\cf_ohitomi_{l02,r02}.sample_uvs.tsv`，每行 `index / u / v / row_if_flip / row_if_noflip` ⇒ **⇒ **`row_if_flip` 範围 **154.2 … 446.4**（179 个点），而她的原作探针是 **150–441** ⇒ 两个独立来源的同一个区间**；而 **≥384 的点有 **21 个（12%）**** ⇒ **⇒ **那把她 add.280 那个区间估计换成一个逐顶点计数**** ⇒ **⇒ 而 **v 的约定我明写在诊断里**：那些是 Unity UV（v 由下往上），而这一支 shader 自己做 `lerp(v, 1-v, UVFlip)`（`:36`）⇒ **由上往下数的列是 `(1-v)*512` 或 `v*512`，取决於那个 `UVFlip`，而那个值我没有读到 ⇒ 两种都附上让对面挑**（而不是猜一个） | 一支新诊断 ＋ 一趟 CLI；**驗證：782 passed / 0 failed / 604 ignored、`--no-default-features` 0、`may-build` go、两个 UE 目标各 0（exe 21:20:39、dll 21:20:59）** |
| **【而 `KoikanoNose` 那个具名未验关掉了，而答案是**可达**，所以那一笔不封存】** | `KKRuntimeSharedMaterial.cpp:277`：`if(AdditionalShader==TEXT("Koikano/main_nose")) return EKKRuntimeMaterialRecipe::KoikanoNose;` ⇒ **⇒ **那个 recipe 只在 shader 是 `Koikano/main_nose` 的部件上选中 ＝ 鼻子，而**每个 Koikano shader 的角色都有鼻子** ⇒ **人群与 H 场景都会跑到它 ⇒ 那个潜伏是**可达**的**** ⇒ **⇒ **所以那 5 处未配对的 `_WorldSpaceLightPos0` 写入（`OKCrowdRuntimeScene.cpp:682/715/717`、`OKHScene.cpp:3245/3246`）不是不可达 ⇒ **我不封存它，而把它留成「具名、可达、剂量未量」**（剂量要一次画面比对，而那不是这条线） | 一次 grep；**而「那一支在那两个场景里实际被选中」我是从条件推的，不是从执行期读的 ⇒ 这一行是推论** || **【c07 的覆盖差**不在缩放**：第二条路（绕开 ST，量 UV）独立确认 —— 而它的阳性对照**第一次不过**，当场拦下一个会被当成读數的数字】** | 协调者要第二条路（直接量 UV 的有效缩放，不经过 ST），并提醒要标 **pre-fold／post-fold**（同名而不同阶段：读卡器回读的 `_MainTex_ST` 缩放**恆为 1**，因为缩放在 `extract.rs:3281` 被烘进 UV；可比的是 `runtime.st()`）⇒ **⇒ 新诊断 `IRISUV`（`sample_uvs` 的跨距 ÷ 原始 UV 的跨距 ＝ 有效缩放）⇒ **⇒ **而第一版的阳性对照当场不过**：c08 算出 **[1.0005, 1.0014]** 而不是 [1.0561, 1.1361] ⇒ 成因是我拿 `part.uvs` 当分母，而 `:3281` 传给 `apply` 的 `main` 是 **`runtime.raw_uvs`** ⇒ **两个不同来源，那个比值没有意义** ⇒ **那个对照把一个会被当成读數的数字当场拦下来（而我没有报它）**** ⇒ **⇒ 换对分母後**三张卡一致**：**c08（对照）[1.0566908, 1.1376691] 对 st [1.0561292, 1.1361287]**、**c07 [0.9005826, 1.0218680] 对 st [0.9, 1.0200014]**、c01 [1.2257831, 1.2903721] 对 st [1.22, 1.28] ⇒ **⇒ **残差一致地是 +0.05% / +0.14%，来自 `kind==1` 那条 `rotate`（一个旋转会让 bbox 稍微变大）—— 而那个一致性本身是签名**** ⇒ **⇒ **所以：**我们 c07 的有效缩放就是 0.9 × 1.02，与原作相符，而这一笔不经过 ST** ⇒ **覆盖差不在缩放，B 线那个 alpha／`_Cutoff` 候选站住****** ⇒ **⇒ 而可比性有协调者给的阳性对照：**同一个比对在 c08 上逐位相符过**（我们 pre-fold 1.0561292×1.1361287 对参考 runtime 1.0561×1.1361）⇒ 所以 c07 若不符，那个不符会是真的 | 一支新诊断（**自带阳性对照，而它第一次就抓到量法错**）＋ 五趟 CLI；**驗證：782 passed / 0 failed / 604 ignored、`--no-default-features` 0、`may-build` go、两个 UE 目标各 0（exe 21:10:05、dll 21:10:26）** |
| **【而那个 8.16 倍残留照协调者的规矩结案，标明「以规矩结案，未再量」】** | 规矩：**一个被分解出来的分量，不一定与另一侧同名的分量可比 —— 分解只保证那个合成结果相同**；而那个合成结果**已经在两个独立样本上验过**（B 线：R02 Δx −0.4 px、L02 +0.1 px）⇒ **⇒ **所以「我们 ±0.0268537（共模）对参考 ±0.00375（镜像）」是「**镜像在哪一步发生**」的陈述，不是一个缺陷：**我们是 Rust 出共模、UE 加镜像；参考是镜像已在它的输入里** ⇒ 同一个交付值，不同的切法**** ⇒ **⇒ 而那条规矩的推论值得单独记：**当一个分解与一个已验过的交付值矛盾，那个矛盾约束的是那个分解，不是那个交付值**** | **以规矩结案，未再量** || **【臂 1 答了，而它换出一笔**真的缺陷**，而不是任何人提过的那一个：mod 高光 id 查不到时**静默回传一个别的列**】** | **输入（照新规矩写在同一行）：游戏根 `F:/Koikatsu/Koikatsu1/Koikatu`、卡片 `F:\OpenKoikatsu\Saved\KKCompatCards\cNN.png`（**原作 PNG，不是 OK 卡、没有 pack**）、基础库 `Content/IndependentResources/base_v1`** ⇒ **⇒ 新诊断 `IRISHL`（印 `cat`／`id`／解到的贴图名／解到的 `main_ab`）：**c08**（id **1**／**2**，原版）⇒ `cw_t_hitomi_hi_u_001` 来自 `chara/mt_eye_hi_up_00.unity3d`、`cw_t_hitomi_hi_d_002` 来自 `chara/mt_eye_hi_down_00.unity3d` ⇒ **两层都对**；**c01**（id **1773**，mod）⇒ **`cw_t_hitomi_hi_d_013`**，而那是一张 **down 贴图被配到 up 槽**（`cat=410`）；**c07**（id **1788**，mod）⇒ `cw_t_hitomi_hi_u_002` 来自 **`chara/_kero/CMS_NT_00.unity3d`** —— **一个与高光完全无关的 bundle**；而两张卡的**第二层**（id **1919**，mod）⇒ 贴图名是字面的 **`"none"`**，同样来自 `_kero/CMS_NT_00` ⇒ **⇒ **所以我那个「512²」不是「解对了」，是**解错了**：mod id 在正确的清单里查不到时，`face_detail_entry` **静默回传一个别的列**，而我们就把别人的贴图画成高光**** ⇒ **⇒ 而那一层的守卫只挡 `name.is_empty()` 与 `name=="0"`（`head_body.rs:40`）⇒ **挡不住字面的 `"none"`**，而那一层照样产出 **9016 bytes**（与 c02–c05 的「预设对」同一个值 ⇒ 一个回退） ⇒ **⇒ **剂量**：参考那一侧在那两层画**没有东西**（mod 不在场 ⇒ null），而我们画**一张别的高光贴图** ⇒ **任何一张高光 mod 不在场的 KK 卡都会多画一层高光，而且是错的那一张**** ⇒ **⇒ 而它同时让 B 线与我两边的读數都成立：**她的 T_black 对她的输入是对的；而我的 512² 对同一个输入是**错的**** —— 而那正是协调者第一个判读（同一输入下不一致 ⇒ 真的 bug），只是「错」的那一边是我们 | 一支新诊断 ＋ 三趟 CLI；**驗證：782 passed / 0 failed / 604 ignored、`--no-default-features` 0、`may-build` go、两个 UE 目标各 0（exe 20:59:43、dll 21:00:04）**；**而「画面上看起来怎样」没有验** |
| **【而 c07 那个洞：缩放**两侧相同**（0.9 / 1.0200014 对 0.9 / 1.02）⇒ 那一支出局】** | 协调者要我算 c07 的 `runtime.st()` 缩放并与原作的 (0.9, 1.02) 比 ⇒ **⇒ **而我三趟既有 log 都印着同一个值：**`[0.9, 1.0200014, 0.025019336, −0.061701592]`**** ⇒ **⇒ **x 逐位相符、y 差 1.4e−6 ⇒ **缩放不是那个洞的成因**** ⇒ 命中他预先写下的第二个判读 ⇒ **换 B 线那个候选（在那个 ST 下取样跑出贴图的 alpha 区、alpha clip／`_Cutoff`）** ⇒ **⇒ 而那个缩放**不依赖视线**，所以这一笔不受今晚那个「状態不可比」影响（而我仍然记下：那三趟都是零视线） | 三趟既有 log 的交叉确认 |
| **【而 `_WorldSpaceLightPos0` 先判再交：72 支 program 里**只有一支**用到那个分量 ⇒ 从「头号」降成「一处潜伏」】** | 照协调者那条「一个在别人地盘上的发现，要先用自己能做的最便宜的手段判它真不真」⇒ **⇒ 先把名字换成索引：`_overtex1_ST` 的绑定是 `{…,0,64,4,…}` 而 B 线读到它是 **`cb0[4]`**（64/16 = 4）⇒ **栏位 2 ＝ buffer、栏位 3 ＝ byte offset、索引 ＝ offset/16**（而那是必要的一步：**program 用索引不用名字，所以在 program 里 grep 名字永远是 0 命中** —— 那正是我早先那个 `-Path **` 之外的第二种「0 不是读數」）⇒ **⇒ 而 `_WorldSpaceLightPos0` 的 75 处绑定里 **70 处是 `{2,0,4,0,0}`（＝`cb2[0]`）、5 处是 `{1,0,4,0,0}`（＝`cb1[0]`，眼白／眉那几张）** ⇒ **⇒ 扫 72 支 `*Program.inl`：**`cb2[0].w` **1 命中**（`KoikanoNoseProgram.inl:17`：`r0.yzw=mad(cb3[7].xyz,cb2[0].www,r0.yzw);`）、`cb2[0].` 共 243 命中（其馀 242 全是 `.xyz`）；`cb1[0].w` **0 命中**（`cb1[0].` 17 命中）**** ⇒ **⇒ **所以那 5 处未配对的写入（`OKCrowdRuntimeScene.cpp:682/715/717`、`OKHScene.cpp:3245/3246`）只有在**鼻子那一支 program** 跑到时才有後果 ⇒ **从「头号」降成「一处潜伏，範围 ＝ `KoikanoNose`」**，而我**不往别组派工**（别组的树只读不写） | 一次索引换算 ＋ 两次扫描（带阳性对照：`cb2[0].` 243 命中说明那个索引是活的）；**而「鼻子那一支在人群／H 场景跑不跑到」我没有验 ⇒ 具名未验** || **【那个 2–2 分裂的链走完了：`_EyeLayer{0,1}` → `_overtex1/2` 的桥在 `:502`，而它**先 Remove 再条件 Add** ⇒ 缺口就是 `eye_texture_lens == 0`】** | B 线给出分裂与高光 id 完全对齊（c08 id 1/2、c12 6/6 ＝ 原版 ⇒ 绑真贴图；c01 1773/1919、c07 1788/1919 ＝ mod ⇒ T_black）并问「共用 ForgeEye 从哪里解 `_overtex1/2`」⇒ **⇒ 链：**①`KKRuntimeMaterial.cpp:334`**：`for(I=0..1) Add(FString::Printf("_EyeLayer%d",I), **V.eye_textures[I], V.eye_texture_lens[I]**, false, true)` ⇒ 那两张以 **`_EyeLayer0/1`** 这个名字进 `P.Textures` **②`KKRuntimeSharedMaterial.cpp:502`**：`if(Recipe==ForgeEye||KoikanoEye||(KKUTSEye&&bUsesEyeDraw)) { for(Layer=0..1) { Target = Layer?"_overtex2":"_overtex1"; **B.Textures.Remove(Target);** for(Slot : P.Textures) if(Slot.Property=="_EyeLayer{Layer}") B.Textures.Add(Target, Slot.Texture); } }` ⇒ **⇒ **所以那个桥是**对的**，而 `_EyeLayer` 在 38 张绑定表里 **0 命中**是**刻意的内部传输名** ⇒ **我那个「这是 `_NormalMapDetail` 陷阱（`:325-332` 註解记的那个）再来一次」的假设**死**** ⇒ **⇒ **而真正的缺口在那个 `Remove` 之後的条件 `Add`：若 `_EyeLayer{Layer}` 不在 `P.Textures`（亦即 `eye_texture_lens == 0`），那个槽**被移掉而没有东西补上** ⇒ T_black**** ⇒ **⇒ 而 OK 卡**确实**录那两张：`session.rs:4053-4057` 以 `eye_texture_{layer}`（slot 名 `overtex1`／`overtex2`）写出、`:4149-4150` 读回，而 `:4057` 的 `shared = !is_unique(...)` 决定它存进**基础库**（原版贴图）还是**卡内**（mod 贴图）⇒ **⇒ **所以下一个读數在她那一侧，而它很窄：**她开的那张 c01／c07 OK 卡的资源包里有没有 `eye_texture_0/1`****（有 ⇒ 缺口在载入；没有 ⇒ 转卡时那个 mod 不在场，而 `absent=` 当时会列出来） | 五处读碼（两个 plugin）＋ 两处 Rust；**而那个「包里有没有」我读不到（我没有她那张 OK 卡）⇒ 具名、已交 B 线** |
| **【而那个「右眼 x」结案：那三个数是三个阶段，而镜像发生在 **UE**，不在 Rust ⇒ 我那笔比的是错的阶段】** | 协调者要我先确认那三个数是同一个量 ⇒ **⇒ 算出来：**我们 `st()` 的 z 从零视线到参考那一侧的视线，**两眼各动 +0.0268537，一模一样**（差 0.00E+00）** ⇒ **⇒ **所以我们的视线在 z 上是**共模**的：它只动中点（−0.0280647 → −0.0012110），**完全不动镜像幅**（两边都是 0.0305893）**** ⇒ **⇒ 而 B 线的读卡器回读是 **R02 `_MainTex_ST` z ＝ −0.026854**、L02 ＝ **+0.026854** ⇒ **带符号、两眼相反** ⇒ **⇒ **所以镜像是在 UE 那一侧做的（`:10716` 的 `Rows` ＋ `:10726` 的合成），而 Rust 的 `st()` z 是**合成前**的量 ⇒ **我那笔「右眼 x」拿我们的 Rust z 去比参考的 ST z，比的是两个不同阶段 ⇒ 结案，不记成存活的缺陷****** ⇒ **⇒ 而那同时解释 B 线那个「用 −0.026854 给 R02，Δx 是 −0.4／+0.1 px」：**读卡器那一侧的镜像结构与参考一致**** ⇒ **⇒ 而剩下的那一问换了形狀，而它是**协调者第三个判读**的样子：若该比的是「视线部分」，那我们的是 **±0.0268537**（共模）而参考的是 **±0.00375**（镜像）—— **而幅度 8.16 倍、模态不同；而那两者都要在同一个阶段上重新量过才算一笔**（而读卡器那一侧的 ±0.026854 与参考结构一致，所以这更像是我取错了比较点） | 程式外算术（带自我校验）＋ B 线两笔回读；**而「同一阶段的重新比较」我没有做 ⇒ 具名未验** |
| **【而 B 线替我那个读碼结论做了经验检验，而它过了 —— 三张主贴图逐像素相符】** | 我从 `head_body.rs:1020-1021` 读出「`head_uses_eye_draw` 为真 ⇒ 没把高光烘进 `_MainTex`」，并**预先登记**那三张 dump 为会推翻它的证据 ⇒ **⇒ B 线比对（alpha>128 的平均绝对亮度差）：**c07 0.46／c01 0.51／c08 0.21**（原样）对 **38.5／51.9／91.6**（把我们的翻转）⇒ 每一条列带都在 1 以内** ⇒ **⇒ **所以三件同时成立：**没有烘进去的高光**（我的读碼结论过了）、**没有 v 翻转**（`flip_png_v` 那个候选再死一次，而这次在贴图空间）、**没有 KK／KKS 的虹膜美术差异****** ⇒ **⇒ 而方法面：**一个读碼的结论附一个会推翻它的经验检验** —— 那一次只花她一个比对，而它把一个「读碼说的」变成「两条独立路径说的」 | B 线 add.271 的比对（她那一侧的器具）；**而那是我这一侧 dump 的 18 个 PNG 的第一次用途** || **【那个 `__A` 拆法的影响面：116 个 uniform 全部走它，而 runtime 有 11 处写了向量而**窗口内也没有 `__A`** —— 头号是 `_WorldSpaceLightPos0`，它的 w 是方向光／点光的旗标】** | `KKRuntimeSharedMaterial.cpp:499`：`if(U.Dim==1) B.Scalars.Add(name, V.R); else { B.Vectors.Add(name, V); **if(U.Dim==4) B.Scalars.Add(name+"__A", V.A);** }` ⇒ **⇒ **所以**每一个** Dim==4 的 uniform 都被拆成「向量 ＋ 独立 scalar」—— 那不是虹膜专有的一个单点，是一个系统性的形狀**** ⇒ **⇒ **母体**：扫 74 张 `*Bindings.inl`，Dim==4 的条目遍布每一张（`KKUTSBindings` 56、`ForgeItemBindings` 36、`ForgeEyeBindings` 10 …），**不同名字共 116 个** ⇒ **⇒ **风险面**：runtime 的 `SetVectorParameterValue` 共 **92 处**（其中参數名是字面 `TEXT("…")` 的 **71 处**，另 21 处是算出来的名字，**这个扫描看不到**），而全树写 `__A` 的只有 **9 处** ⇒ **⇒ 交叉比对後**具名的清单**（参數名在那 116 个里，且 **±8 行的窗口内**也没有同名的 `__A`；**第一版只看同一行，而 `_overcolor2` 的配对在 3 行後 ⇒ 那一版会给假阳性，所以换了窗口**）：**`_WorldSpaceLightPos0` ×5**（`OKCrowdRuntimeScene.cpp:682/715/717`、`OKHScene.cpp:3245/3246`）、**`_MainTex_ST` ×1**（`KKPreviewActor.cpp:4914` —— **与今晚那个缺陷同一族的第二个写入点**）、`_LightColor0` ×2（`OKHScene.cpp:3211/3218`）、`_Color`（`KKPreviewActor.cpp:7503`）、`_Color4`（`:7406`）、`unity_SpecCube0_HDR`（`:5460`）⇒ **共 11 处** ⇒ **⇒ **而头号是 `_WorldSpaceLightPos0`：在 Unity 的约定里它的 **w 是 0（方向光）／1（点光）的旗标** ⇒ **丢了 w，一个点光会被当成方向光（或反之）** —— 而那是人群场景与 H 场景，不是虹膜**** ⇒ **⇒ 而三个限定我自己标：**①只看字面参數名（71/92）②`__A` 若写在更远处或经由 helper 就看不到 ③「没有配对」不等於缺陷 —— 只有当那个 uniform 的 w 真的有意义、而那次向量写入本意是要更新它时才是**（而 `_WorldSpaceLightPos0` 恰好两个条件都像成立） | 一次交叉比对（母体 74 档 ＋ 风险面 678 档）；**而那 11 处**没有一处被验证过会在画面上出错** —— 具名未验，而 `_WorldSpaceLightPos0` 是其中最值得先验的 || **【我撤回自己两笔：那个 w 缺口与那个 8.16 倍**都是状態伪影** —— 在参考那一侧的视线下，四项**全部相符**（z 差 2e−7）】** | 协调者指出我取的是 `runtime.st(**0., 0.**)`（零视线）而参考是真视线（`h=0.2193`、`v=−0.325357`），而缩放与共同项不依赖视线、z 的镜像幅与 w **都依赖** ⇒ **⇒ 我用 `eye_gaze.rs:186-201` 的式子在程式外重算（**先自我校验：我的重算重现程式印出的 `st(0,0)` 到 7 位小数 —— 一个内建的阳性对照**），再代入参考那一侧的视线：**`cf_ohitomi_l02` ＝ (1.0561292, 1.1361287, **−0.0318002**, **−0.0065524**)**，而参考 ＝ (1.0561, 1.1361, **−0.0318**, **−0.0066**) ⇒ **⇒ **z 差 **2e−7**；w 在四位小数下**就是** −0.0066；xy 本来就相符 ⇒ **四项全部相符****** ⇒ **⇒ **所以我那两笔（「w 的缺口就是视线 y」「镜像幅 8.16 倍且反号」）**都撤回**：它们是拿一个零视线的值去比一个真视线的值 —— 而那个 0.9981 的正确读法是协调者的那一个：**那两个状態差一个视线 y**，同一个数字两种读法**** ⇒ **⇒ 而**一笔窄的存活**：`cf_ohitomi_r02` 在同一个视线下是 **+0.0293783**，而参考另一眼是 **−0.0243** ⇒ **一眼对到 2e−7、另一眼符号与幅度都不同 ⇒ 右眼的 x 偏移是一个真的、独立的问题**（而 `st()` 里唯一的逐眼输入是 `settings[10]`） | 程式外重算（带自我校验）＋ 既有 log；**驗證：782 passed / 0 failed / 604 ignored、`--no-default-features` 0、`may-build` go、两个 UE 目标各 0（exe 20:39:57、dll 20:40:26）** |
| **【而缺陷甲仍然存活，而它的机制在 UE 的每帧更新里，而我从碼这一端确认了 B 线的 add.267】** | B 线读到 `_MainTex_ST__A = 0.050259` 而 **`_overtex1/2_ST__A = 0`**，并问我从碼确认「有没有东西每帧写那两个」⇒ **⇒ 我递归 grep 两个 plugin ＋ `Source/OpenKoikatsu`（678 个档，**带阳性对照 `_MainTex_ST` 130 命中**；第一次用 `-Path **` 得到 0 命中 —— **那个 0 是器具的产物，不是读數**）⇒ `_overtex1_ST` 15 命中、`_overtex2_ST` 14 命中，而**除了绑定表（`ForgeEyeBindings.inl:6/8` 等）之外唯一的写入点是 `KKPreviewActor.cpp:6845-6846`**，而它被 `shader_kind == 7`（main_skin）挡住 ⇒ **虹膜连建材质时都拿不到** ⇒ **⇒ 而每帧那一支（`:10714-10727`）：`const FLinearColor ST(Su*Base->R, Sv*Base->G, Ou*Base->R+Base->B, Ov*Base->G+Base->A); M->SetVectorParameterValue("_MainTex_ST", ST); M->SetScalarParameterValue("_MainTex_ST__A", ST.A);` ⇒ **只写 `_MainTex_ST` 与它的 `__A`，没有任何一行写 overtex 的** ⇒ **⇒ **所以：**我们算对的那个 ST（含 w）每帧只送给主贴图，高光那两层从头到尾拿不到视线** ⇒ 剂量 **0.0503 UV ≈ 9.5 列**（B 线那把尺 189 列/UV）⇒ **缺陷甲成立，机制具名，而它不在 Rust 这一侧**** ⇒ **⇒ 而顺手一个具名未验：`:10745` 在 `View.eye_draw` 为真时推的是 `UpdateStreams(..., Part.UVs, Part.UV4, **Part.UV2**, **Empty**, ...)` ⇒ **第四个 UV 流是空的**，而我们两层高光各要一条 —— 那可能是对的（UV2 载着其中一条），也可能掉了一条，**我没有验** | 一次递归 grep（带阳性对照）＋ 两处 UE 读碼；**而那个 `__A` 的实际值是 B 线的读卡器读數，不是我的** |
| **【而 c01 在 CLI 这一侧第一次读到：它也有真的 512² 高光 ⇒ 读卡器那一侧的 T_black 是同一个假陰性】** | 协调者指出 c01 从来没在 CLI 侧读过（我那十张是 c02–c07、c09–c12）⇒ **⇒ 补读：**c01 `cf_ohitomi_l02`：shader `Shader Forge/toon_eye_lod0`，overtex1 **8708 B / 512×512**、overtex2 **9016 B / 512×512**、`enabled=1`**** ⇒ **⇒ **所以 c01 与 c07 一样：**转换这一侧有真贴图，而读卡器那一侧报 T_black** ⇒ 而 c01 正是今晚结案过的那一格 ⇒ **那个结案要重评**** ⇒ **⇒ 而 PNG 也 dump 出来了（新诊断 `OK_IRISDUMP`，写在 `E:\OpenKoikatsu\Saved\Reports\A_IrisDump_20261212\{c01,c07,c08}\cf_ohitomi_{l02,r02}.{maintex,overtex1,overtex2}.png`，共 18 个档）⇒ **而那同时是对我那个读碼结论的经验检验：若 `bake_iris` 真的把高光烘进 `_MainTex`，那张 PNG 里会有高光像素 —— 而 `head_body.rs:1020-1021` 说没有** ⇒ 逐像素那一半在 B 线（她有原作那张） | 一支新诊断 ＋ 三趟 CLI；**而那 18 个 PNG 本身还没有被比对过 —— 具名未验** || **【两个矛盾一次解开，而都不是缺陷 —— 两边在读不同的参數；而那条「一个 uniform 有四个地点」要加第五个：**呼叫点**】** | **①虹膜高光不住在 `_overtex1`／`_overtex2`**：`KKPreviewActor.cpp:1711-1713` 建那两层取样时 `ParameterName` 是 **`KKAppearanceEyeUp`／`KKAppearanceEyeDown`**，而 `Texture` 在 `Shadow->EyeTextures[Layer]` 为空时换上 **`OKAppearanceEmptyTexture()`** ⇒ **⇒ **所以 B 线读到 `_overtex1/2 = T_black(1x1)` 是在读**空槽**，而我 CLI 的 512² 是真的 ⇒ **两边读數都真，而它们讲的是不同的参數** ⇒ 矛盾结案**（而那两张进不进去的闸在 `:6700` 的 `!bCookedTextures`，`:5984` ＝ `CookedMaterial && OKSharedParents() && FirstLoadOption("C6")` ⇒ **那是一个真的「高光没画」机制，条件是那个载入选项**）⇒ **⇒ **②而她覆写的那个 ST **不在那条路径里****：`:1715` 是 `MakeRuntimeEyeUV(Mat, Layer+1)` —— **没有传 ST**，而 `:1151` 的签章预设是 **`FLinearColor(1,1,0,0)`** ⇒ **⇒ **所以那两层用的是硬写在呼叫点的单位 ST ⇒ 覆写 `_overtex*_ST` **动不了它** ⇒ 「w 是死的」要改成「那两层的整个 ST（xyzw）都不在路径里」—— **而那不是一个丢失的分量，是一个不存在的连线**** ⇒ **⇒ 而对照 `:1423`：`_MainTex` 传的是 `Shadow->MainTexST`（真的 ST）⇒ **主贴图那一层的 ST 是活的** ⇒ 於是她那个「x 动了 924 px、y 一动不动」有解：**她动到的是主贴图那一层，高光是画在它上面的 blob，所以质心跟着整个虹膜横移，而高光自己的 UV 从头到尾没变** ⇒ **⇒ 而 `:1169` 那个 y 偏移 `1 − ST.y − ST.w` 是一个 **Unity→UE 的 v 翻转约定，而它是对的**（`v_ue' = v_ue*s + (1−s−t)` 正是 `v_unity' = v_unity*s + t` 在 `v_unity = 1−v_ue` 下的形狀）；而在那两层上 ST 是单位 ⇒ 算出来是 **0** ⇒ **它也不是那 9.5 列** ⇒ **⇒ **而那两层真正的 per-vertex 输入是 `KKEyeUV{Channel}Row{Axis}` 两个向量参數，由 `FitEyeUVRows`（`:1178`）在载入时**拟合**出的一个 2×3 仿射 ⇒ **那 9.5 列若在 UE 侧，它在那个拟合里，而 `Row1` 的第四个分量就是那个 v 平移 —— 直接读得到**** | 六处 UE 读碼；**而那个 `KKEyeUV*Row*` 的实际值我没读到（它是执行期参數，不在碼里）⇒ 具名未验，已交 B 线** |
| **【而 c07 的 `_MainTex` 没烘高光 —— 那个 legacy 分支候选死，而答案在碼里，不必 dump】** | `head_body.rs:1020-1021`：`bake_iris_with_space(..., **if head_uses_eye_draw(mesh) {None} else {hl_up.as_deref()}**, ...)` ⇒ **⇒ **高光只在 `head_uses_eye_draw` 为**假**时才烘进 `_MainTex`**** ⇒ 而 `head_body.rs:10-15` 的已知清单含 `Koikano/main_eye`、`Shader Forge/toon_eye_lod0`、`KKUTSeye` ⇒ **c07 的 shader 在清单里 ⇒ 为真 ⇒ 没烘** ⇒ **⇒ **所以 c07 的 `_MainTex` 里没有高光像素 ⇒ B 线那个 `texture_bake.rs:184` legacy 分支的候选**死**，而「c07 不在交集上」那个推论跟着死（回到她原本的乾淨排除）**** ⇒ **⇒ 而这一笔的方法面值得记：**那一问原本要一张 PNG ＋ 她那一端一次比对，而碼里一个分支条件直接答掉了 —— 而那比那张 PNG 强，因为它给出的是**範围**（哪些 shader 走哪一支），不是一个样本** | 两处读碼；**而那是今晚第二次「画面那一端的一问被碼那一端免费答掉」** |
| **【而我撤掉自己一笔：`Koikano/main_eye` **不是** mod shader】** | B 线更正：**`Koikano/main_eye` 是我们这一侧的 KKS 原版 shader 名**（原作那一侧把 c08 读成 `toon_eye_lod0`）⇒ **⇒ **所以我那个「用 mod shader 的那一组（c06／c07/c08）正好是今晚三张异常卡」的相关**作废****（它本来也只标成相关不是成因，但它的前提错了）⇒ **⇒ 而那条规矩：**一个 shader 名在两棵树上可能指同一支 shader 的两个名字 —— 跨侧比对 shader 名之前，先确认那两个名字的对应**** ⇒ 而同时收下她第二笔：**`hlUpX`／`hlDownX` 在 KK **本来就不存在****（`ChaControl.cs:3909/3926` 只有 `hlUpOffsetY`／`hlDownOffsetY`）⇒ **那个 0.5 回退是对的** ⇒ 而照协调者那条规矩，**「本来就没有」这件事必须写下来，否则下一个人会把它当成「名字不同」再查一次** | 两笔同侧更正，各自采用 || **【那个 ST 分解成三项，而三项各自给出一个判决 —— 而其中一项把 B 线那个 0.0503 独立对上，差 0.19%】** | 我们传进 `eye_gaze::apply` 的 `st`（c08，`runtime.st(0.,0.)` ⇒ **零视线**）：**L02 = (1.0561292, 1.1361287, −0.05865387, −0.05680431)**、**R02 = (1.0561292, 1.1361287, **+0.0025246**, −0.05680431)**；参考 (1.0561, 1.1361, −0.0318, −0.0066)，而她两眼是 −0.0243／−0.0318 ⇒ **⇒ 分解成三项：**①缩放 xy 逐位相符**（4 位小数内，那是参考的精度）✓ **②z 分解成「共同项 ± 镜像幅」：ours 共同 **−0.0280646**、ref 共同 **−0.02805** ⇒ **差 1.46e−5，也是逐位相符** ✓；而 ours 镜像幅 **+0.0305893**、ref **−0.00375** ⇒ **8.16 倍，而且反号**** **③w：ours −0.0568043、ref −0.0066 ⇒ 差 **−0.0502043**，而 (ref−ours)/0.0503 = **0.9981**** ⇒ **⇒ **所以那个 w 的缺口**就是**每帧的视线 y 偏移，差 0.19% —— 而那是从碼这一端**独立**对上画面那一端的一笔**** ⇒ **⇒ **而②给出一个**新的、独立的**缺陷：x 的镜像幅 8.16 倍且反号 —— 而它正是 B 线交回去那个「原作同号、我们反号」的结构差，而它现在有一个精确的分解：**共同项逐位相符，只有镜像那一项错**** ⇒ **⇒ 而形狀那一问同时答掉了：`eye_gaze.rs:46-49` 是**纯 `v*scale + offset`，没有置中项**，而 B 线读到原作 shader 是 `v1.zw * cb0[4].xy + cb0[4].zw` ⇒ **同一个形狀，两边都不需要置中 ⇒ 置中那个假设死**（而缩放与共同项的逐位相符就是那个等价的证明） | 四张卡的现成 log ＋ 程式算术；**驗證：782 passed / 0 failed / 604 ignored、`--no-default-features` 0、`may-build` go、两个 UE 目标各 0（exe 20:22:13、dll 20:22:33）** |
| **【而那七张「参考侧是 null」的格子，我们**都画了** —— 与「两侧都没画」相反；而 mod shader 那一组正好是今晚三张异常卡】** | 新诊断 `IRISTEX`（印那两层**绑的贴图 bytes 与 PNG IHDR 尺寸**，不是 ST —— 因为**一个单位的 ST 不代表没绑贴图**）⇒ **⇒ 十张卡 `cf_ohitomi_l02`：c02 8708/9016、c03 8708/9016、c04 8708/9016、c05 8708/9016、**c06 8638/7842**、**c07 7902/9016**、c09 8708/9016、c10 8708/9016、c11 8708/9016、**c12 7812/7606** —— **全部 512×512、`enabled=1`，没有一张是 T_black 或 null**** ⇒ **⇒ **所以那七格的比对**不在交集上**：我们画了一层高光而参考那一侧没有 ⇒ 「我们对」会被报成「我们差」**** ⇒ **⇒ **而 c07 具体不是 T_black ⇒ B 线那个质心那一步**要**做**（已先行单独送出，省她一个 hide／unhide 对）** ⇒ **⇒ 而 **8708/9016** 是预设对（`hlUpId`／`hlDownId` 的预设），c06／c07／c12 三张不同 ⇒ 卡片自己指定了高光 id ⇒ **⇒ **而 shader 的分组：`Koikano/main_eye`（mod）＝ **c06、c07、c08**；其余九张是 `Shader Forge/toon_eye_lod0` ⇒ **用 mod shader 的那一组正好是今晚被量到异常的那一组**（c06 的残差、c07 的洞、c08 的 9.5 列）—— **而那是一个相关，不是一个成因**** | 一支新诊断 ＋ 十趟 CLI（五张 exit 1 是既有的输出大小闸，`IRISTEX` 行仍印出，不影响读數）；**钉参數：未钉（零视线）** || **【那个「w 被丢掉」不成立，而我连杀三个候选，换出一个**绝对**候选：`flip_png_v`】** | 协调者把那 9.5 列的形狀缩成「一个 float4 的 w 被丢掉」⇒ **⇒ **而 `eye_gaze.rs:46-49` 两个分量**都用了**（`st[2]` 给 x、`st[3]` 给 y，再各加 `offsets[layer]`）⇒ **w 没有在 Rust 侧被丢掉**** ⇒ 於是我从同一段的三个**固定逐层变换**下手，各杀一个：**①`texcoord_st[layer]`**：四张卡全是 `[1,1,0,0]` ⇒ 不是它 **②那个 `rotate(uv, rot[0]+rot[layer+1]-0.5)`**：实测 `rotations=[±0.0032…0.0112, 0.5, 0.5]` ⇒ `0.5-0.5` 抵销，只剩 `rot[0]` 那一点（而 c01 的 `kind==2` 根本不转）⇒ 不是它 **③`offsets[layer]`**：**c08／c07 全零，而 c01 `[[0,−0.1],[0,0.098]]`、c06 `[[0,−0.1],[0,0.0892]]`** —— 量级正对 9.5 列（≈0.045 UV）⇒ 看起来就是它 ⇒ **⇒ 而它来自卡片（`head_body.rs:54-55` 的 `lerp(0.1,−0.1,hl_*_y)`）⇒ **而 `hl_*_y` 的预设也是 0.5**（`card.rs:2653`）⇒ 「0 的两种身分」 ⇒ **⇒ 於是加一个**存在性**读數（`card.rs`，`OK_DIAG` 闸）：**`hlUpY`／`hlDownY` 在四张卡**都在**** ⇒ **⇒ **所以 c07／c08 的 0.5 是卡片自己写的中点，不是回退 ⇒ **这个候选也死**** ⇒ **⇒ 而顺手一个真的发现：**`hlUpX`／`hlDownX` 在四张 KK 卡上**都不在**** ⇒ 所以那两个 x 偏移在每一张上都回退成 0.5 ⇒ 偏移 0（而 B 线说 x 那一半由每帧视线偏移解释，所以这可能是对的 —— **但它是一个具名的、未与原作对照过的回退**） | 一支新诊断（存在性）＋四趟 CLI（**钉参數：未钉**）＋三处读碼；**驗證：782 passed / 0 failed / 604 ignored、`--no-default-features` 0、`may-build` go、两个 UE 目标各 0（exe 20:10:16、dll 20:10:37）** |
| **【而换出来的那个候选：`head_book.rs:41` 的 `flip_png_v`，而它是**绝对**的不是**差分**的】** | `head_body.rs:30-42` 载那两张高光贴图有**两条来源**：**`:32` Material Editor 的那一张**用原样**；`:41` 目录那一张**经过 `flip_png_v`**** ⇒ **⇒ **一个贴图层级的 v 翻转给出一个固定的 y 位移，而且**与 ST 无关** —— 而那正是「加了 0.0503 几乎不动」的签名**** ⇒ **⇒ 而我先查它是不是 c08 与 c01 的**差分**：c08 有 18 笔 ME `overtex*` 贴图，**但都在 `cf_hm_face_neck_00`／`cf_hm_lipline_00`／`cf_hm_sirome_00` 上、各 106 bytes（1×1 的占位）**，**不在 `cf_m_hitomi*`**；c01 一笔都没有 ⇒ **⇒ **所以两张卡的虹膜都走 `:41` 那条、都翻 ⇒ 它**不是**那个差分**** ⇒ **⇒ **而它仍然是一个**绝对**候选：若原作不翻，那麼**每一张卡**的高光都有一个固定的 y 位移 —— 而 9.5 列正是那个样子**** ⇒ **⇒ 判别子（在 B 线那一端，而且便宜）：**那 9.5 列在 c01／c06 上也有吗**？**每一张都有 ⇒ 那个翻转是首选；只有 c08 有 ⇒ 它出局** ⇒ 而另一件要记：**`:32` 与 `:41` 的 v 方向不一致本身是一个潜伏的不一致**，它会咬任何一张真的用 ME 覆写虹膜 overtex 的卡 | 四处读碼 ＋ 两趟现成测试的再分析；**而那个判别子未跑（它在另一侧）** || **【而这一笔推翻 `extract.rs:3175` 註解里的一句话】那个 ST **不是**从材质来的 —— 我们的材质本身就是单位，而同一行的 `_expression_ST` 非单位** | 新诊断 `OK_IRISST_FLOATS`（印那个部件材质自己带的 `*_ST_*`）⇒ **⇒ **c08 `cf_ohitomi_l02`／`r02`：shader **`Koikano/main_eye`**（一个 **mod** shader），32 个 `*_ST_*` ⇒ **`_overtex1_ST_x=1 _y=1 _z=0 _w=0`**（`_overtex2_ST` 同）**；**c01：shader `Shader Forge/toon_eye_lod0`，16 个 ⇒ 同样单位** ⇒ **⇒ **而**同一行**的 `_expression_ST_x=3 _y=3 _z=−1 _w=−0.8` **非单位** ⇒ 那是一个**内建的阳性对照**：我们的 ST 解析确实会带出非单位的值**** ⇒ **⇒ **所以「我们是单位」的第一种身分（**材质真的是单位**）**成立**，而不是回读的器具问题** ⇒ **⇒ **而那推翻 `extract.rs:3175` 的「no `ChaControl` line sets a per-texture ST, **so that value comes off the material**」—— 它不在材质里**** ⇒ **⇒ 而它与同一段 `:3184-3185` 自己的下一句**一致**：「EyeLookMaterialControll overrides MainTex ST **each Update**」⇒ **⇒ **所以原作那个 (1.0561, 1.1361, −0.0318, −0.0066) 是**执行期**套上去的视线 ST，而「one ST shared by `_MainTex`, `_overtex1` and `_overtex2`」正是那一个**** ⇒ **⇒ **而我们的等价物就是 `:3183` 折进 `uv2`／`uv3` 的那一份（`eye_gaze::apply(st, main, up, down)` —— 两个高光各拿一份变换後的 UV）⇒ **所以设计上我们是对的**** | 一支新诊断 ＋ 两趟 CLI（**钉参數：未钉**）；**驗證：782 passed / 0 failed / 604 ignored、`--no-default-features` 0、`may-build` go、两个 UE 目标各 0（exe 19:47:57、dll 19:48:18）** |
| **【而这一格现在只剩一个问题，而它在 UE 那一侧】** | 既然那个变换折进 `uv2`／`uv3`，剩下的唯一问题是：**UE 的虹膜材质把 `_overtex1`／`_overtex2` 从**哪一条 UV** 取样** ⇒ **⇒ 而我把 UE 那一侧读到的四件记下来**：①`KKPreviewActor.cpp:6029-6030` `ShadowParams.Texcoord2ST/Texcoord3ST` 的**预设**来自 Rust 的 `texcoord2_st`／`texcoord3_st` ②`:6844-6846` 只在 **`bFaceForgeOverlay = (View.shader_kind == 7)`** 时用 `_overtex1_ST`／`_overtex2_ST` **盖掉**它们 —— 而 `tests.rs:8320` 给出 `shader_kind == 7` ＝ **`Shader Forge/main_skin`** ⇒ **虹膜不是它** ③`:1790` 那个 overlay 取样的 ST 输入用 `bNip ? Texcoord2ST : Texcoord3ST` —— **而那一段在 `:1741` 的 `bBodyOverlay` 分支里** ④`:5710` 对非 Forge 的 kind 才 `AddSlot("_overtex1"/"_overtex2"/"_overtex3")` ⇒ **⇒ **所以虹膜 overlay 的 UV 来源我**没有**定位到，而那是这一格唯一剩下的一问**** ⇒ **⇒ 而若它取 uv0（未变换的那一条），那 B 线那个「一群特定亮度、约一成面积、暗约 20 的高光位移」就直接解释掉了 —— **而那是一个候选，不是一个结论** | 六处 UE 读碼；**而那一问具名未验** || **【`_overtex*_ST`：又是同一个陷阱，而那四个数字**就写在註解里****】** | 协调者问三件（那个 ST 从哪来／我们为什麼产单位／几张卡非单位）⇒ **⇒ **而答案在 `extract.rs:3173-3178`，而它带着**同一组数字****：「The reference machine reports **one ST shared by `_MainTex`, `_overtex1` and `_overtex2`（**1.0561, 1.1361, -0.0318, -0.0066** on c08）**… Here the same `st()` goes into the **dynamic UV** for all three, and `main_tex_st` is then **identity** — so this line is what says whether our ST equals theirs (2026-12-12)」⇒ **⇒ **而 B 线报的 (1.056, 1.136, −0.032, −0.0066) 与它逐位相符 ⇒ 这是同一个读數，不是一个新发现**** ⇒ **⇒ **所以「我们产出单位」是**刻意的、而且已记载**：那个变换被折进 `draw.apply(st, raw_uvs, &mut part.uv2, &mut part.uv3)`（`:3183`），而 `main_tex_st` 随之设为单位（`:3186`），理由写在 `:3184-3185`「EyeLookMaterialControll overrides MainTex ST each Update. Its transform is **already on the dynamic UV stream**」** ⇒ **⇒ **於是那个「ST 是单位」不是一个缺陷，是一个**不同的载体** —— 而这是「引一行当证据时连它後面两行一起读」那条规矩今天的**第三个**实例**** | 四处读碼 |
| **【而那三问的分层答案（照那条「先问它该在哪一层做」）】** | **①那个 ST 不在卡的 Material Editor 里**：用现成的 `card::print_me_entries`（`OK_ME_CARD`，不必改碼）跑 ⇒ **c08 的 `FLOAT` 是 **0 笔**（整张卡没有任何 ME float 记录）** ⇒ **⇒ **所以原作那个值不可能来自 c08 的 ME**** ⇒ 而对照：**c01 有 1017 笔 FLOAT、其中 88 笔是 `*_st_*`**（`cf_m_hair_f_31` 的 `colormask_st_*`／`hairgloss_st_*`）⇒ **⇒ **所以那个通用 ME ST 重放（`extract.rs:1064-1068`，筛任何结尾 `_st_x/y/z/w` 的属性）是真的有在做事，只是 c08 没有东西给它做** ⇒ **②我们这一侧没有 `_overtex*_ST` 这个栏位**：`_overtex1_ST`／`_overtex2_ST` 在整个 crate **0 命中**；而 `session.rs` 的 Part 有 `overtex_png`／`overtex2_png`／`overcolor`／`overcolor2`，**没有** `overtex*_st`；而同一个档里 `_ColorMask`／`_texcoord2`／`_texcoord3`／`_MainTex`／`_AlphaMask`／`_NormalMap` **各有**一份 `*_ST_{x,y,z,w}` 的读取（`:1203`／`:1228`／`:1233`／`:1260`／`:1265`／`:1270`）⇒ **⇒ **所以那是一份**具名清单**，而 overtex 不在上面 —— 而照 `:3183` 它也不需要在上面**** ⇒ **③几张卡非单位**：这一问在**原作那一侧**，本线答不了（我们这一侧全部是单位，**而那是设计**）；只知道 c08 非单位、c01 是 null（没有 overtex） | 四处读碼 ＋ 两趟现成测试（**未改碼**） |
| **【而剩下的真问题换了形狀，而我**没有**验它】** | 既然那个变换折进 `part.uv2`／`part.uv3`，那麼真问题变成：**UE 那一侧的虹膜 overlay 是不是从 uv2／uv3 取样** ⇒ **⇒ 而我只验到一半：`KKPreviewActor.cpp:1803-1804` 的 `OverlaySample(OverTex, **1**, true)`／`(OverTex2, **2**, false)` 配 `NumCustomizedUVs = 3 或 4`（`:1745`）**确实**是从 CustomizedUV 1／2 取样 —— **但那一段在 `:1741` 的 `bBodyOverlay` 分支里，那是**身体** overlay，不是虹膜**** ⇒ **⇒ **所以「虹膜的 `_overtex1`／`_overtex2` 在 UE 走哪一条 UV」我**没有**验，而那正是这一格现在的那一问**** ⇒ **⇒ 而 B 线那个症狀（一群特定亮度、约一成面积、暗约 20 ⇒ 一个画在不同位置的高光）若成因在这里，那它是**UV 流的内容**，不是那个 ST | 两处读碼；**而那个「虹膜走哪一条 UV」是一个具名的未验** || **【LUT 第①层：过，而反面测试强到不能更强】32768 个像素全部 0 差，而错的列序 32768 个全部差、最大 255** | 新测试 `studio_items::lut_layer_one::lut_amount_matches_reference`（`#[ignore]`，参考路径走 **`OK_LUT_REF`** —— 不把别棵树的路径写进版控）：我们从 `abdata/studio/filter/00.unity3d` 解出的 `Lut_Amount`，对 B 线 dump 的 `Card01.lut.png`（F 树，**唯读**） ⇒ **⇒ **①两侧版面同为 1024×32（而那正是协调者记的「px 全部 32768」）** ⇒ **⇒ **②列序 `31 − g`（翻转）：**最大通道差 0、差异像素 0／32768****** ⇒ **⇒ **③而列序 `g`（照写）：**最大通道差 255、差异像素 32768／32768****** ⇒ **⇒ **所以那个 `31 − g` 的翻转从一个**未决**（旧 probe `lut_probe::filter_lut_mapping` 当初把两种列序都印出来，正是因为没人知道哪个对）变成一个**读數***** ⇒ **⇒ 而那个反面测试是**结构性**的，不是附加的：它与通过**在同一趟算出来**，而 assert 要求「恰好一个列序相符」⇒ **两个都相符会 FAIL（那表示表是对称的、这个比对分不出列序）、零个相符也 FAIL** ⇒ **⇒ **而实测的反面强度是满的：错的那一个在 100% 的像素上差整个值域 ⇒ 没有静默通过的空间**** ⇒ **⇒ 而协调者加的那条限定满足：**这一格纯比那张表自己的數值，不经画面、不依赖任何跨图对位**（而那要紧，因为同日刚证明那条路有 1.0–1.3 列的系统误差）；**而算术全写在 Rust 里**，不经 PowerShell —— 同日它的數值语义已经制造过两个假读數 | 一支新测试；**驗證：782 passed / 0 failed / 604 ignored、`--no-default-features` 0、`may-build` go、两个 UE 目标各 0（exe 19:31:59、dll 19:32:21）**；**对 F 树唯读，输出留在 E 树** || **【那一趟读卡器：②③在产品里也确认了，而④量不到 —— 而那是器具的缺口，不是一个答案】** | 领 slot1（**19:19–19:33，14 分鐘，用完立刻关掉自己的 PID 并 release**）跑本树的开发读卡器（`UnrealEditor -game`，不动任何设定档，用这棵树自己游戏目录开得了的卡 —— index 1 `[Card] March_7th_keiyuu.png`，正好是那支 UE 测试的 fixture 之一）⇒ **⇒ **①环境变數的阳性对照成立**：我自己那个 `OK_EYECORRECT`（Rust 读、经 `ffi_log` 进 UE log）在读卡器里**印了 3 次**，而六个數与 CLI 逐字相同（`up8=0 down9=0.33 side10=0.17 open_min4=0 fixed6=-0.1 gaze_gate11=1`）⇒ **⇒ **所以②（闸开不开）与③（那三个资产值）在**产品里**也确认了，不只是 CLI**** ⇒ **⇒ **②而 `OK_EYERATE_TRACE` 的 `EYERATE` 是 **0 笔**** —— 而照规矩先核：同一趟 `LogTemp: Display` **2196 笔**、`ok-extract`（经 `ffi_log`）**1390 笔**、`parts=` 与 `own_graph` 各 2 笔（卡真的开了）、而那个环境变數已由上面的阳性对照证明进得去 ⇒ **⇒ **所以那个零不是闸、不是管道、不是未载入 —— 是 `KKPreviewActor.cpp:10601` 那一行所在的路径在这个状態下**没有被走到**** ⇒ **⇒ 而读 `EffectiveFaceRate`（`:10571`）给出一个具名的候选：**`:10577` `if(bManualFaceControl[Index]) return …` 在那条 gaze 修正**之前**早退** —— 而读卡器的脸部滑桿正是会设那个旗标的东西（**而这是候选，不是读數**）；另两个候选是「`EffectiveFaceRate` 在静態视图根本没被呼叫」与「那个 trace 自己的 gate」；而 `:10579` 的 `if(Fixed>=0.f) return Fixed` **不是**候选，因为我们量到 `fixed6=-0.1`（负值 ⇒ 不早退） ⇒ **⇒ **所以④（交付值）**仍然未量**，而照协调者预写的那一支：**报它，先补器具，而不要用那条链的中间值代替它**** | 一趟读卡器（slot1，14 分鐘）＋三处读碼；**限定：这一趟用的是一张 KKS 卡（本树游戏目录），不是 KK 的 c01 —— 而本问（「交付的是哪一个值」）与卡无关，但那六个數是这颗头的** || **【自查：本线的帳有没有被那个对位误差污染】一列依赖、其馀不依赖** | 协调者要 B 线把她那批 add. 逐笔标成「依赖对位／不依赖」，理由是那个整數髮顶对位静默污染了**未知數量**的过去读數 ⇒ **⇒ 而那个判準对本线同样适用，所以本线自己过一遍** ⇒ **⇒ **①不依赖对位（本线绝大多数）**：CLI 的数值读數（权重、UV bbox、顶点 bbox、卡片栏位、`EYECORRECT` 的六个數）、反编译读碼、程式算术、以及**在各自己空间裡的比对**（那个 364 点逐点比是在 **Unity 世界坐标**里对同一个顶点 index 比，不经过任何螢幕对位；虹膜 UV 是在 **UV 空间**里比）⇒ **这些全部乾淨** ⇒ **⇒ **②而唯一一列**用了螢幕影像**的是那趟打包版读卡器（五张卡、`own_graph` 与「有没有整片灰」的目视）**⇒ **⇒ 而它**不依赖对位**：那是「这个部件有没有变成一片单色」的存在性判读，没有拿两张图相减、也没有量任何边的位置** ⇒ **⇒ **所以本线帳上**没有**一列需要降级 —— 而这不是运气：本线的器具是 CLI 的数字与反编译，而那条污染只走螢幕影像的相减**** | 一次本线自查；**限定：这是对本线帳的分类，不是对 B 线那批的** |
| **【範围定了：十二张】那条式子在十二张卡上最大误差 6.0e-8，而那个全域钉值在八张卡上差一点** | B 线把 `Up 0／Down 0.33／Side 0.17` 在**十二张**卡上各读一次 ⇒ **十二张全部相同**；而那条式子预测十二张的 `correctOpenMax`，**最大误差 6.0e-8** ⇒ **⇒ **所以「预设视线下读卡器画面不变」在这十二张上成立，而那条式子的範围是「gaze 非零」**** ⇒ **⇒ 而十二张的权重是 **67／66／66／66／66／67／74／67／66／66／67／66** ⇒ **⇒ **所以 `OK_EYES_OPEN_MAX=0.67` 这个钉值在那八张「66」的卡上也差一点（与 c07 用 0.75 同一种取整问题）**** ⇒ **⇒ **操作面：以後的钉值要**逐卡从那条式子算**，不要用一个全域值 —— 而那正是「跨样本要报钉参數」那条规矩的下一步：**不只是报它，还要让它对每一张卡都对**** | 转述 B 线十二张的读數 ＋ 本线一条操作面；**本线未自行复核那十二张** || **【这一格关掉，而它顺手结掉碼里一个既存的未决】我们实际解析到的三个常數**正是参考那一侧的值**，而那个闸是**开**的** | 新诊断 `OK_EYECORRECT`（`extract.rs` 紧接 `head_face_settings[11]` 之後，两边都印）跑四张卡（**钉参數：未钉任何覆写**）⇒ **四张全部 `up8=**0** down9=**0.33** side10=**0.17**`（head `p_cf_head_00`）** ⇒ **⇒ **而那正是 B 线在原作量到的 Up 0／Down 0.33／Side 0.17（十二张卡相同）⇒ **我们从来没有回退到 `unity.rs:3406` 的错预设 0.1／0.3／0.1******** ⇒ **⇒ 而顺带三个数**：`gaze_gate11=**1**` ⇒ **UE `KKPreviewActor.cpp:10582-10586` 那条 `OKEyeCorrectOpenMax` 分支是**开**的**；`open_min4=0`；`fixed6=**-0.1**` ⇒ **负值 ⇒ `FBSBase` 的 `if (0 <= FixedRate)` 覆写**不会**触发** ⇒ **⇒ **所以那条链在产品里是完整的、餵对的、而且闸是开的**** ⇒ **⇒ **於是「我们缺那条式子」整个结论作废（我已於 `09b09a018` 撤回），而读卡器预设 92 对原作 67 **全部**下游於「预设视线 ＝ 0」—— 那是 add.206 那个产品待决，不是一个 bug**** ⇒ **⇒ 而它同时结掉 `unity.rs:3433` 那条既存未决：**那条註解担心「实机读到 `up8 = 0`，而 0 既不是资产的值也不是预设 0.1」—— 而 **0 就是资产的值** ⇒ 那一笔一直是对的，被当成了可疑** | 一支新诊断 ＋ 四趟 CLI；**驗證：782 passed / 0 failed、`--no-default-features` 0、`may-build` go、两个 UE 目标各 0（exe 19:16:22、dll 19:16:43）** || **【更正我自己，而这一笔推翻我今晚最大的那个「发现」】那条 `correctOpenMax` 链 **UE 侧已经实作了**，而碼里 2026-12-11 就记着这件事** | 我先前说「我们读了全部输入却在眼睑这一阶段一个都没用（`correct_open_max`／`LerpAccel`／`open_rate` crate 内 0 命中）」⇒ **⇒ **那句话对 Rust crate 成立，而对**产品**不成立**** ⇒ 查 `ffi.rs:2367`（整个 12 元素阵列按 index 暴露给 UE）再查 UE 侧 ⇒ **⇒ **`KKPreviewActor.cpp:10585` 就是那条链**：`OKEyeCorrectOpenMax(Maximum, EyeGaze[0], EyeGaze[2], FaceRuntimeSetting(**8**), **9**, **10**)`，`:10586` `if(Correct>=0.f) Maximum=Correct; // **FBSBase negative sentinel**`，`:10593` `Lerp(FaceRuntimeSetting(4), Maximum, BlinkEyeRate)` ⇒ **`FBSBase.cs:143-148` 整条（哨兵 ＋ `Lerp(OpenMin, b, openRate)`）在 UE 侧是齊的**** ⇒ **⇒ 而它还有一支现成的断言：`KKFaceBlendShape.spec.cpp:487-488` `TestTrue(TEXT("**native sqrt gaze correction**"), IsNearlyEqual(Correct, Atof(*F[9]), **2e-6f**))`** ⇒ **⇒ **而 `KKPreviewActor.cpp:10595-10599` 的註解（2026-12-11，比我早一天）已经写明同一件事，而且分得比我细**：「原作…交给 `FBSBase`…⇒ 实机量到 cl 33／op 67…而我们这一侧**烘进网格的那一份**是 `apply_default_fbs` 的 clamp(0,0.92) ⇒ 8／92」** ⇒ **⇒ **所以我今晚那个「成因找到」是一次**重新发现**，而碼里既有的框架更准：区分「**烘进网格的那一份**（Rust）」与「**每帧这一条**（UE）」** ⇒ **⇒ **而我量到的 92 是**前者**；至於**後者**在读卡器里算出什麼、闸门开不开、那三个资产值读到多少，那三问正是那段註解自己点名的未决，而器具是 `OK_EYERATE_TRACE=1`**** ⇒ **⇒ **於是「那 25 点是不是一个产品缺陷」我**不知道** —— 它取决於 UE 那条每帧的链有没有把烘进去的那一份盖掉，而那要一趟读卡器，不是一次读碼** | 五处读碼（Rust FFI ＋ UE 实作 ＋ UE 测试 ＋ UE 註解）；**而本线没有跑读卡器去验那条每帧的链** || **【这一格落地：眼线几何**整条**相符】逐点最大差 **3.0e-7**，而 y 下界差 **1e-7**** | 钉 `OK_EYES_OPEN_MAX=0.67`（与原作那份 dump 同一个状態，两侧都 33／67）跑一趟 OBJ 输出，取 `head_cf_O_eyeline.obj`（364 顶点），对 B 线的 `Card01.bakedmesh-cf_O_eyeline.tsv` 的 `w*` 栏（pos ＋ rot·b，rot 为单位）⇒ **⇒ **①bbox 六个界**到小數第六位全部相同**（x[−0.063098, 0.063116] y[1.352693, 1.395781] z[0.031081, 0.066989]）—— 而我们的 OBJ 本来就在 Unity 世界空间、公尺、Y up，**不需要任何转换**** ⇒ **⇒ **②逐点（row i ＝ sharedMesh 顶点 i）：**最大差 3.002e-7（顶点 #146）、平均 1.696e-7、超过 1e-5 的点 **0 个******** ⇒ **⇒ **③而症狀所在的 y 下界：我们 1.3526931、她 1.3526932 ⇒ 差 **−1.0e-7**（而一个螢幕列在这个尺度上约 1e-3 m）**** ⇒ **⇒ **所以整条眼线几何管线（rest → 骨 → shape key → 蒙皮）是对的 ⇒ **shape key 那一支也出局**** ⇒ **⇒ **於是那 1–2 列只剩「画出来的那一步」（取样／描边／混合）—— 而那与虹膜那一格**收敛到同一个地点**** ⇒ 而顺手确认 B 线那个 `useScale` 假设：**若 BakeMesh 还要再乘一次 lossyScale (0.86, 0.90, 0.90)，我们会差 10–14%，而我们差 1e-7 ⇒ 假设成立** | 一趟 CLI（**钉参數：`OK_EYES_OPEN_MAX=0.67`**）＋读 F 树一份唯读 TSV；**限定：那 3e-7 的量级就是我们 OBJ 的列印精度（~7 位），所以这是「在可量测范围内相同」，不是「逐位元相同」** || **【独立复核：四张全中】那条式子在四张卡上残差 ~1e-7，而用 Rust 的截断正好是 67／67／67／74** | 以 B 线实测的头部常數（**Up ＝ 0／Down ＝ 0.33／Side ＝ 0.17**，`OpenMax` 0.92、`openRate` 1）与四个实测角度（c01 v=−0.341684 h=0.214048／c06 −0.312911 0.218227／c08 −0.325357 0.219300／c07 −0.101999 0.220071）**在本线独立算一遍**：`num2 = min(1−0, 0.92) = 0.92`；`num3 = −0.33·√(−v) − 0.17·√\|h\| ` clamp 到 `[−0.33, 0]` 再 `×0.92` ⇒ **算出 0.6701755／0.6771090／0.6735850／0.7496685，对她的 0.6701754／0.6771089／0.6735849／0.7496684 ⇒ 残差 7.5e-8／6.6e-8／1.3e-7／7.2e-8** ⇒ **⇒ **四张、零自由参數、两边各自算一遍 ⇒ 这条式子成立**** | 一次本线程式复核；**钉参數：不适用（纯算术）** |
| **【抓住我自己一个会制造假分歧的错】PowerShell 的 `[int]` 是**四舍五入**，而 Rust 的 `as i32` 是**截断**** | 第一次复核我用 `[int]($com*100)` 印整數权重 ⇒ 得 **67／68／67／75**，而 B 线报的是 **67／67／67／74** ⇒ **⇒ 那看起来是「两张卡不符」** ⇒ **⇒ 而 `face_shapes.rs:291` 的 `fbs_integer_open_percent` 是 `(open*100) **as i32**` ＝ **截断**** ⇒ **⇒ 改用 `[math]::Truncate` 重算 ⇒ **67／67／67／74，四张全对**** ⇒ **⇒ **所以那个「不符」是我的器具的取整语义，不是一个分歧 —— 而它差一步就被报出去**** ⇒ **⇒ 而判别子很便宜：**两边的取整语义要先对齐，再比整數** | 两次本线程式复核 |
| **【更正协调者的前提②】那个 clamp 的上界**不是字面的 0**，是 `EyeLookUpCorrect` —— 所以「预设视线下是 no-op」是**有条件**的** | 他推论「那条式子在读卡器预设视线 (0,0) 下给 0.92 ＝ 我们现在的值 ⇒ 接上去一个像素都不会变」⇒ **⇒ 而 `FaceBlendShape.cs:67` 是 `Mathf.Clamp(num3, min, **EyeLookUpCorrect**)`，而 `:59` 是 `num2 = 1 − **EyeLookUpCorrect**`（再 cap 到 OpenMax）** ⇒ **⇒ **所以那两处都由 `Up` 决定；而这四颗头 `Up ＝ 0` ⇒ 上界恰好是 0、`num2` 恰好是 0.92 ⇒ **他的结论在这四张卡上成立****** ⇒ **⇒ **而若某颗头 `Up ＝ 0.1`（正是我们 `unity.rs:3406` 的**错预设**）⇒ `num2 = min(0.9, 0.92) = 0.9` ⇒ **v=h=0 时权重 ＝ 90，不是 92**** ⇒ **⇒ **所以「接上式子而不改那三个常數」**会**改变读卡器的预设画面（92 → 90）—— 而那正好是他③那句「两半是同一个修法」的一个具体数字**** | 两处反编译 ＋ 一次程式试算 |
| **【前提①：我这一侧答不了】读卡器静止时那两个 rate 是不是 0，是一个执行期状態** | `eye_gaze.rs:186／205／214` 的 `st`／`st_rolled`／`st_look` 都从呼叫者收 `h,v`；而 `session.rs:1697` 选哪一个取决於 `look` 是不是 `Some`，而 `eye_look.rs:177-181` 的 `Runtime::look()` 在 `following && unlimited()` 以外回 `None` ⇒ **⇒ **`following` 是执行期状態 ⇒ 这一问读碼答不了**** ⇒ **⇒ 所以他那个前提①**不是**靠我的读碼成立的，而是靠 **B 线的 `GazeDefault_c1`（读卡器预设 gaze ＝ (0,0,0)）那个读數** ⇒ **⇒ 而要在读卡器里确认，器具是我 `eef1907a9` 那个 `IRISUV-PATH`（它正好印哪一个映射跑了） | 四处读碼；**而本线没有跑读卡器去验它** |
| **【候选死】ABMX 没有「眼睛开度」那一类参數** | 他要我只查一句 ⇒ `abmx.rs` 对 `eye`／`Eye` **0 命中**；而它的资料结构只有 `AbmData { scale, length, pos, rot }` 与 `AbmBone { name, location, coord }` ⇒ **⇒ **ABMX 在我们这一侧是纯骨修改器，没有任何混合权重／开度栏位 ⇒ 那个候选从碼这一侧也死**** ⇒ **⇒ 而它同时与 B 线的读數一致：**c07 的 74 全部来自它自己的小 \|v\|（−0.102 对另三张约 −0.32）** | 两处读碼 || **【更正我自己】那个 92 是**没钉**，不是一个状態差 —— 钉 0.67 後我们的眼线正好 **33／67**** | 重跑（`OK_EYES_OPEN_MAX=0.67` ＋ `OK_EYE_WEIGHTS=1`，c01）：**`cf_O_eyeline` ⇒ `elu00_def_cl=33.0000` `elu00_def_op=67.0000`；`cf_O_eyeline_low` ⇒ `ell00` 同值；`cf_O_face` ⇒ `f00` 33／67** ⇒ **⇒ **所以①那个钉值机制在**眼线**上也到得了（补上 B 线那个「c01 的眼线没有直接读數」的限定）②而我先前报的 92／8 是**产品预设**，不是一个状態差 ⇒ **我把它写成「前置条件不成立」是错的**** ⇒ **⇒ 而协调者点名这是「**跨样本的表要报每一个样本自己的钉参數**」那条规矩的**第三个实例，而这一次犯它的是我** —— 我把一个**没钉**的读數与一个**钉着量的**原作读數并排 ⇒ **一个钉值差被读成一个状態差** ⇒ **⇒ **而那 25 点仍然是一个真的产品缺陷（产品裡眼睛比原作张得开），只是它**不是**那 1–2 列的成因** —— B 线的对照截图本来就钉着 0.67，而那个症狀在钉着的条件下照样在 | 一趟 CLI，**钉参數：`OK_EYES_OPEN_MAX=0.67`**（本列遵守那条新规矩） |
| **【排除一个候选输入】卡片上的 `eyesOpenMax` 在四张卡上**全是 1**** | 新问题是「什麼输入在 c01／c06／c08 给 67，而在 c07 给 74」⇒ 而最直接的候选是那个卡片栏位（`extract.rs:147` 正是从 `parsed_card.eyes_open_max` 取 `status`）⇒ **⇒ 以 `OK_DIAG=1` 读四张卡（`extract.rs:160`）：**c01 ＝ 1／c06 ＝ 1／c07 ＝ 1／c08 ＝ 1**** ⇒ **⇒ **照协调者自己的筛法（「一个候选输入若在四张卡上是同一个值，它就不是那个输入」）⇒ **这个候选排除**** ⇒ **⇒ 而那同时说明我们那个 92 的来源：**`clamp(1.0, 0, 0.92)` ＝ 0.92，四张卡都一样** ⇒ **⇒ **所以我们这一侧对四张卡给同一个开度，而原作给两种 —— 那个逐卡差异只能来自原作那条 `correctOpenMax` 的链（它依赖**视线**与**头部资产的三个 `EyeLook*Correct`**，两者都逐卡不同）** ⇒ **⇒ **於是那条机制是目前唯一通过这个四点筛法的候选** | 四趟 CLI（c06／c08 exit 1 是既有的输出大小闸，不影响这个读數）；**钉参數：未钉任何覆写** |
| **【我自己提、自己排除】`extract.rs:3183` 的 `st(0., 0.)` **不是**一个缺陷** | 我看到那一行把虹膜 UV 烘成 **视线 (0,0)**，而原作的实机视线是 −0.3417 ⇒ **⇒ 那看起来正是那 1 列偏移的成因** ⇒ **⇒ 而往下读两行：`:3184-3186` **「EyeLookMaterialControll overrides MainTex ST each Update. Its transform is already on the dynamic UV stream.」**＋`part.main_tex_st=[1.,1.,0.,0.]`** ⇒ **⇒ **所以 `(0,0)` 是**烘焙的基线**，实机视线走的是另一条动态 UV 流（`eye_gaze.rs:166／206／223`，它们收真的 `h,v`）⇒ **这个候选死**** ⇒ **⇒ 而救它的正是「**引一句要把整句读完**」那条规矩 —— 而这是它今天的第二个实例，两次都是我自己 | 三行读碼；**而「那条动态流在读卡器裡真的拿到 −0.3417」未验** || **【成因找到，而它和虹膜那一格是**同一个输入****：原作的眼睛张开上限被**视线方向**改写，而我们整段没做** | 顺着 `ChaControl.cs:5664` 往下读到：**`FBSBase.cs:143-148`** `float b = (correctOpenMax >= 0) ? **correctOpenMax** : OpenMax; float num = Mathf.Lerp(**OpenMin**, b, **openRate**); if (0 <= **FixedRate**) num = FixedRate;` ⇒ **⇒ **所以 `OpenMax` 只是一个被盖掉的预设，不是权重**** ⇒ 而 `correctOpenMax` 由 **`FaceBlendShape.cs:54-69`** 设：`num2 = min(1 − **EyeLookUpCorrect**, OpenMax)`；`num3` 由 **`GetAngleVRate()`／`GetAngleHRate(EYE_L)`** 经 `MathfEx.LerpAccel`（`MathfEx.cs:6-9`：**`Lerp(from, to, sqrt(t))`**）算出，clamp 到 `[−max(Down,Side), Up]`，再 `*= OpenMax`；`correctOpenMax = num2 + num3` ⇒ **⇒ **而那正是驱动虹膜 UV 的**同一个 `angleVRate`** —— 我们把它用在虹膜上，却没有用在眼睑上**** ⇒ 而我们这一侧：`unity.rs:3425-3431` **读了全部输入**（`EyesCtrl.OpenMin`、`FixedRate`、三个 `EyeLook*Correct`），**而 `correct_open_max`／`LerpAccel`／`open_rate` 在整个 crate 是 **0 命中**** ⇒ **⇒ **所以我们读了那些输入，然后在眼睑这一阶段把它们全丢掉，直接拿 `clamp(card, 0, 0.92)` 当权重** | 五处反编译 ＋ 三处本侧读碼 ＋ 一次程式试算 |
| **【部分预测，零自由参數】那条公式只用垂直视线就吃掉 25 点裡的 18 点** | 代入 **B 线量到的 `angleVRate = −0.3417`** 与 `unity.rs:3406` 的预设常數（`up=0.1 down=0.3 side=0.1`、`OpenMax=0.92`、`openRate=1`、`angleHRate=0`）：`num2 = 0.900000`；`num3 = −0.3 × sqrt(0.3417) = −0.175365`；clamp 不动；`*= 0.92 ⇒ −0.161336`；**`correctOpenMax = 0.738664` ⇒ 开眼权重 = 74** ⇒ **⇒ **我们是 92、原作是 67 ⇒ 这条公式一步把误差从 25 点降到 7 点，而方向全对**** ⇒ **⇒ **而那 74 是一个**预测**（只用一个实测输入与程式码常數，没有拟合）**** ⇒ 而剩下的 7 点：若全由水平项补，需要 **`|angleHRate| ≈ 0.5570`** ⇒ **⇒ **而这个 0.5570 是一个**拟合**，不是预测 —— 它是一个要去量的数，不是一个结论**** ⇒ **⇒ 所以要把 67 预测到底，缺两个读數：**c01 的 `GetAngleHRate(EYE_L)`**，以及**那颗头资产上三个 `EyeLook*Correct` 的真值**（我这趟 `OK_FACE_PROPS=1` 得到 **0 笔**，而同一趟 stderr 有 13338 行、`FACE` 出现 50 次 ⇒ 那个 0 不是整趟的闸；而 `unity.rs:3433` 的註解已记着 2026-12-11 实机量到 `up8` 读出 0 —— **所以那三个常數的真值本身是一个既存的未决问题**） | 一次程式试算；**而那 74 用的三个常數是我们的**预设**，不是读到的值 ⇒ 这是本笔最大的限定** || **【前置条件：不成立】我们 dump 时刻的 live 权重是 **8／92**，不是 33／67 ⇒ 那个 BakeMesh 逐点比**现在不能跑**** | 协调者把「我们 dump 时刻的 live 权重 ＝ 33/67 吗」升成那个逐点比的前置条件，并预写了三支判读 ⇒ **⇒ 而答案是**不是****：`OK_EYE_WEIGHTS=1`（c01）给 `elu00_def_cl=8.0000`／`elu00_def_op=92.0000` ⇒ **⇒ 照他第二支判读：**先别跑那个逐点比 —— 两侧眼睑在不同位置，那个差无法解释**** ⇒ **⇒ **而那个差距本身就是候选：我们把眼睑放在一个它不该在的位置（92 对 67，而方向正是症狀）**** ⇒ **⇒ 所以要先定「那 67 从哪来」，再跑逐点比；而那时逐点比会变成**验收**，不是**诊断** | 一趟 CLI 的读數 ＋ 他预写的判读 |
| **【候选死，而是一支现成的测试判掉的，不是我读的缺席】我们的 kage **共用**同一组 shape key 与权重** | 协调者的候选：原作的 kage 是**第二个材质槽**（共用顶点与 shape key），我们是**後造的独立 mesh**（不必然共用）⇒ 若不共用，它的边缘会落在别处，而那正是症狀 ⇒ **⇒ 而 `KKFaceBlendShape.spec.cpp:224-253` 这支现成的测试**正好断言这件事**：`cf_O_eyeline_kage` 与 `cf_O_eyeline` 的 **face pattern 數（三个 control）、close／open 通道对、morph 數、每个 morph 的 `FaceBaselineWeight`、顶点 index、以及三轴 delta** 全部相等（`:221` 的註解写明理由：「Unity's second eyeline material shares the same SMR/FBS deformation」）⇒ **⇒ **所以我们的 kage 拿到的是同一组 27 个 shape key 与同一个权重 ⇒ 这个候选死**** ⇒ **⇒ 而顺带两件对上原作**：我们的 CLI 印 `me shader switch … material=cf_m_eyeline_kage want=**KKUTS** … became=KKUTS` —— **而 B 线说原作那个第二材质槽正是 KKUTS** ⇒ **两侧的 shader 也一致** | 一处读碼（现成测试）＋一趟 CLI 的 log；**限定：那支测试带 `KKTEST_SKIP_WITHOUT_GAME()`，而 fixture 是两张 **KKS** 卡（`[Card] March_7th_keiyuu`／`Alice_keiyuu`）—— 不是 KK 卡，而我**没有在这棵树跑过它** ⇒ 所以「它对 c01（一张 KK 卡）也成立」是**推论**，不是读數** |
| **【同一条规矩第三次】`FBSW` 裡 **0 笔 kage** 是一个**阶段边界**，不是一个缺席** | `OK_EYE_WEIGHTS` 那趟印了 18 个部件，**没有一个含 kage** ⇒ 而若照字面读，那就是「我们的 kage 没有 shape key」—— **正是协调者那个候选的第一名** ⇒ **⇒ 而同一趟的 log 裡 kage **出现六次**（`kage clearing _MainTex`、`HDET-ENTRY`、`MESHADERDECL`、`me shader switch`、`HEADDETAIL`、`head detail slot`）⇒ **⇒ **所以它在这个流程裡**存在**，只是不以自己的名字走过 `apply_fbs`（它是一份把 morph 搬过去的 clone）**** ⇒ **⇒ **那个零是一道阶段边界 —— 而这是「0 行时看兄弟诊断」那条规矩今天的**第三个**实例，也是第一次它挡下的是一个**别人**的候选** | 两趟 CLI 的同一份 log || **【排除】虹膜 UV 两侧**逐项相同**（她的四位精度内）** | B 线的原作探针（`EyelineMesh_c01_1212`，0 differ）给 `cf_Ohitomi_L02`：**179 verts**、u[0.2349, 0.8548]、v[0.1856, 0.7441]；**我们**：**179 verts**、u[0.234942, 0.854803]、v[0.185580, 0.744101] ⇒ 四个界的差 **0.000042／0.000003／0.000020／0.000001**，**全部落在她的四位精度内**，顶点數相同 ⇒ **⇒ **所以「两侧 UV 差约 0.04」那一支**排除**** ⇒ **⇒ 而 v 跨距我们 0.558521、她 0.558500 ⇒ **那个换算的基數两侧一致** ⇒ 於是「1 列 ＝ 0.022341 UV 对残差 5.7e-5 ⇒ 392 倍」这个论证的两端都站得住 | 两侧各一趟；**而那个「0.04 ＝ 虹膜高的 1/25」仍是 B 线给的，本线未量螢幕列數** |
| **【眼线 rest 几何：排除，而且是反方向】** | 她的原作：上眼线 364 verts y[**0.049172**, 0.118728]、下眼线 364 y[**0.049118**, 0.118787]；**我们**：364 y[**0.049265**, 0.118728]、364 y[**0.049211**, 0.118787] ⇒ **顶点數相同、上界逐位元相同，而我们的下界**高** 0.000093（两条线都是）** ⇒ **⇒ **而症狀是「我们的下缘**低** 1–2 列」 ⇒ 那个差是**反方向**的** ⇒ **⇒ **所以 rest 几何不但不解释那个差，它还让待解释的量变大**** | 两侧各一趟 |
| **【最强的候选，而方向对】我们的眼睑混合是 8／92，原作那一帧是 33／67** | `OK_EYE_WEIGHTS=1` 跑 c01：**`cf_O_eyeline` ⇒ `elu00_def_cl=8.0000` `elu00_def_op=92.0000`（27 个通道裡只有这两个非零）**；`cf_O_eyeline_low` 同形（`ell00` 8／92）⇒ **⇒ 而 B 线读到原作那一帧是 **33／67**（其馀 25 组 0，两条线都是）** ⇒ **⇒ **同样的两个通道、同样「其馀全 0」的形狀，而权重差 **25 点****** ⇒ **⇒ **方向对**：我们**更张开**（92 对 67）⇒ 眼睑线被拉得更靠「张开」那一端 ⇒ **而症狀正是我们的下缘更低**** ⇒ 而我们那个 92 的来源：`face_shapes.rs:254` `status.clamp(0.0, 0.92)`，**而原作 `ChaControl.cs:5664` 是 `eyesCtrl.OpenMax = Mathf.Clamp(maxValue, 0f, 0.92f)` —— 逐字相同** ⇒ **⇒ **所以那个 0.92 的上限我们是对的；错的（若错）是**我们把上限当成了当前值**** | 一趟 CLI ＋ 一处反编译；**而两侧是否同一时刻未定 —— 见下一列** |
| **【我自己的机制猜测，自己排除】那个 67 **不是** `FaceListCtrl` 来的** | 我顺着 `FaceListCtrl.cs:199` 的 `blendEye.Start(e.OpenMax, **info.openMaxEye**, 0.3f)` 推测原作把 OpenMax 混到**每个表情预设自己的 `openMaxEye`**，而我们没有 ⇒ **⇒ 而 `:144` 显示那张表是 **`h/list/HFaceList_<chaNo>_<voiceKind>_<action>`**** ⇒ **⇒ **那是 **H 场景**的表情表，不是静态读卡的脸**** ⇒ **⇒ 而我们 `h_playback.rs:1121` **已经**读了那个 `openMaxEye` ⇒ **⇒ **所以这条路不是那 25 点的解释，我自己把它排除掉**** ⇒ **⇒ 於是剩下的解释是**眨眼／控制器当前状態**，而那正是协调者的警告与 B 线那个逐帧 dump 要答的 | 三处读碼；**而这一笔是本线自己提出又自己排除的候选** || **【改写，而不是撤回】眼线的颜色：**两侧把同一个乘积拆在不同的因子上**** | 我先前的理由（「颜色在 `_Color`，所以我们 CLI PNG 纯黑是预期的」）**错了** —— 实测我们的 `_Color` 是 **(1,1,1,1)**。**而那个结论站着，只是它站在别的东西上**：B 线读到 `ForgeEyeWhiteLodProgram.inl` 的颜色 ＝ **`tex.rgb × _Color`**，而**原作 c01 上眼线的 `_Color` ＝ (0,0,0)** × 一张**有颜色的** RT ＝ **黑**；**我们 (1,1,1)** × 一张 **RGB-0** 的贴图 ＝ **黑**（下眼线的 `_Color` 两侧都是 0）⇒ **⇒ **乘积两侧都是黑 ⇒ 不是缺陷**** ⇒ **⇒ 而两份读數**不矛盾**：她量的「我们是 (1,1,1)」与我量的逐位元一致 ⇒ **⇒ **所以那个「只在 alpha > 128 上比 RGB」的更窄量测**不必跑**：原作的 `_Color` 是 0，而 `0 × 任何东西 ＝ 0`，那张 RT 有没有颜色与画面无关** ⇒ **⇒ 而那条算术只有一个洞：**原作 `_Color` 的 alpha 没被报**（我们的是 1）⇒ 若原作的 a 也是 0，那条眼线会整条不可见，而那是另一件事 ⇒ **那一问已派给 B 线** | 我这一侧一趟 CLI ＋ B 线的 shader 与 `_Color` 读數；**而本线未量任何像素** |
| **【规格：具名、已排程、不急】一个绕过 `sources.okidx` 读取的旗标** | **它要绕的**：`sources.okidx` 錄好的查询答案的**读取**（让它现算），**而不是**那三个快取（`.ok_cache.sqlite`、基础库建出的 session 开卡快取、以及 `OK_NOCACHE` 已经涵盖的那些）。**它不可以改的**：产品预设，以及任何输出的**内容**（它只换「答案从哪裡来」）。**用法**：同一张卡带／不带各跑一趟，逐像素比 ⇒ **差不为 0 ＝ 錄的答案与现在的碼不一致，而那个差就是落差**。**而它的反面测试是规格的一部分，不是验收的一部分**：故意把一个錄好的答案弄旧（改一个被錄的查询的碼而不重錄基础库）⇒ **确认那个检测器真的变红** ⇒ 再还原 —— **理由：它坏掉的样子是回 0，而 0 和通过一样**。**不急的理由**：①它是共用碼（三组共用 ⇒ 一整圈 `cargo check` ×2 ＋ 两个 UE 目标）②它会改行为（要进那张「会改行为」的栏，与 `OK_DQSH`／`OK_NOCACHE` 并列）③**没有人被它堵着**，而主线是 KK 卡相容。**而那个「不急」失效的时机是：下一次有人改到一个被錄的查询而说不出影响面** | 规格，未实作 || **【答协调者那一问】`st[3]` 是**加**在 UV 上的，所以两个数字在同一个尺度上 —— 而那个换算是 **392 倍**，不是 700** | `eye_gaze.rs:227`：**`*uv = [raw[0]*st[0] + st[2], raw[1]*st[1] + **st[3]**]`** ⇒ **⇒ **`st[1]` 是乘的，而 `st[3]` 是**加**的，单位就是 UV**** ⇒ **⇒ 所以「1 列的取样偏移」与「`st[3]` 的残差」确实可比，**但要先把「虹膜跨距的 0.04」换成 UV**** ⇒ 而本趟量到 **`cf_Ohitomi_L02` 的 UV v 跨距 ＝ 0.558521** ⇒ **⇒ **1 列 ＝ 0.04 × 0.558521 ＝ 0.022341 UV**，而我的残差是 5.7e-5 UV ⇒ **比值 392 倍**** ⇒ **⇒ **所以他的结论成立（那个偏移不在 `st[3]` 裡），只是倍數是 392 不是 700** | 一处读碼＋一趟 CLI 的 UV 读數；**而那个 0.04（＝1/25 列）是他给的，本线未量螢幕列數** |
| **【虹膜 UV，c01】左右眼同跨距、镜像位移；而两个眼线的 UV **逐位元相同**** | `cf_Ohitomi_L02` u[0.234942, 0.854803] v[0.185580, 0.744101] span=(0.619861, **0.558521**)；`cf_Ohitomi_R02` u[0.143680, 0.763541] v 同上、span 同上 ⇒ **⇒ 左右只差 u 的位移（镜像），**v 完全相同**** ⇒ 而 `cf_Ohitomi_L`／`_R`（107 verts，外层）span=(0.615015, 0.561385) ⇒ 而 **`cf_O_eyeline` 与 `cf_O_eyeline_low` 的 UV box **完全相同**（u[0.011107, 0.987666] v[0.109580, 1.013972]）** ⇒ **⇒ 再次确认它们是同一份 mesh 的两次画 ⇒ **下一步要原作同一份 mesh 的 UV 才比得出来** | 一趟 CLI（90 笔 `EYELINE`，9 个部件）；**限定：只有我们这一侧** |
| **【报一个缺席】这一层**没有** `cf_O_eyeline_kage` 这个 mesh** | 本趟的名字过滤含 `eyeline`，而出现的只有 `cf_O_eyeline` 与 `cf_O_eyeline_low` ⇒ **⇒ **在 `skin_mesh_impl` 这一层，我们没有一个叫 `kage` 的独立 mesh**** ⇒ **⇒ 而读卡器的 `head_parts` 清单**有** `cf_O_eyeline_kage`（本日那一趟打包版读到）⇒ **⇒ **所以它是在这一层**之後**被造出来的，而不是从 bundle 来的一个 renderer**** ⇒ **⇒ 而 B 线报原作那一侧「`kage` 不是一个 renderer，是 `cf_O_eyeline` 的第二个材质」⇒ **⇒ **两边对得上：原作是第二个材质槽，我们是一个後造的独立 mesh —— 而那是一个具名的结构差异，不是一个缺失**** ⇒ **⇒ 而「它的第二个材质槽一併报」这一问**在这一层答不了**：`mesh.mat` 是单一个 ⇒ 要在造出 kage 的那一层才看得到 | 一趟 CLI 的缺席 ＋ 一次打包版读卡器的部件清单；**而「我们那个後造的 kage 与原作第二材质槽画得一不一样」未查** || **【眼线几何 dump，c01】`cf_O_eyeline` 与 `cf_O_eyeline_low` 是**同一份几何**，而它骑在一根 y 被压到 0.858 的骨上** | 新诊断 `OK_EYELINE`（`placement.rs`，**放在 `OK_SKINDIAG` 那一块之前**）：**上眼线 `cf_O_eyeline`**：verts **364**、bbox x[−0.094063, 0.094063] y[**0.049265**, 0.118728] z[0.060897, 0.106231]；**下眼线 `cf_O_eyeline_low`**：verts **364**、bbox x[−0.093905, 0.093905] y[**0.049211**, 0.118787] z[0.060822, 0.106042] ⇒ **⇒ **两者的 `lowest_y` 只差 0.000054，顶点數相同，骨与权重相同 ⇒ 它们是**同一份形狀的两次画**，差别只在 blend shape 组（`eye_line_u` 对 `eye_line_l`）与材质**** ⇒ **骨**：两者都是 `cf_J_Eye_rz_R`／`cf_J_Eye_rz_L` 各 w≈102.7，**而那根骨的 scale 是 (1.068000, **0.858066**, 1.000000)** —— **一个把眼区垂直压到 0.858 的非均匀 scale**，而 B 线读到的原作同一根骨**正是 1.0680／0.8580664**（逐位元相同，已於 `996e8c1c7` 确认）；第三根是 `cf_J_FaceUp_ty`（均匀 0.852645）⇒ **shape key**：**27 个**，而上眼线的 `elu00_def_cl` 只动 **342／364** 个顶点（其馀多数动 364）⇒ **⇒ **所以「成因在 mesh 或 shape key」这两支裡，**mesh 与骨两侧已知相同**，剩下的是 shape key 这一支** | 一趟 CLI（c01，50 笔 `EYELINE`，5 个不同部件）；**限定：只量了我们这一侧；原作同一份几何的 bbox 未取** |
| **【更正我自己】眼线的 `_Color` 是**白**的 ⇒ 我先前说「颜色在 `_Color` 所以 CLI PNG 纯黑是预期的」**站不住**** | 实测：`cf_O_eyeline` 与 `cf_O_eyeline_low` 的材质 **`_Color=(1.0000,1.0000,1.0000,1.0000)`**（shader `Shader Forge/toon_eyew_lod0`，另有 `_shadowcolor=(0.6298,0.6403,0.7470,1)`）⇒ **⇒ **`_Color` 是白的 ⇒ 颜色只能来自 `_MainTex`**** ⇒ **⇒ **所以 B 线那个「原作贴图有颜色、我们是 RGB 0」不能用「颜色在 `_Color`」解释掉 —— 我上一笔那个结论错了**** ⇒ **⇒ 而它仍然可能不是缺陷，而那要一个更窄的量：**只在 alpha > 128 的像素上比 RGB**（若原作的非零 RGB 落在透明区，画面上两侧仍然相同）** ⇒ **⇒ **所以这一问要退回去重量，而我先前把它结案成「不是缺陷」是错的** | 一趟 CLI 的材质读數；**本笔未重量那个贴图** |
| **【顺手】泪滴部件骑在一根 scale (0.401774, 1, 1) 的骨上** | `cf_O_namida_L／M／S`（494／364／304 verts）第三根骨是 `cf_J_Eye07_s_R`／`cf_J_Eye06_s_R`，**scale (0.401774, 1, 1)／(0.403710, 1, 1)** ⇒ **⇒ 那是一个 **0.40 倍的单轴压缩**，比 c01 的 `cf_J_ChinTip_Base`（2.22 倍单轴拉伸）方向相反而同样极端** ⇒ **⇒ 所以若那个法线／逆转置的问题是真的，**这三个部件也在它的範围内**** | 同一趟；**而这是观察，不是结论** || **【判掉，而它挡住一个会被写进 AGENTS 的错工具】`OK_NOCACHE` **绕不过**基础库錄的答案** | 协调者问它绕过的是哪一个「錄着的答案」。三处读碼：**①`sqlcache.rs:145`**：`disabled()` 在 `OK_NOCACHE` 下为真 ⇒ **它绕过遊戲资料夹的 `.ok_cache.sqlite`**（prefab／inventory）；**②`oklib.rs:1488-1492`**：它还绕过**第三个**东西 —— **由基础库建出来的 session 开卡快取**（`session_cache_dir()` 回 None）；**③而 `sources.okidx` 共 14 处命中，**没有任何一处与 `OK_NOCACHE` 同行**** ⇒ **⇒ **所以它绕过①与那个 session 快取，而**绕不过②**（`meshes_for_maindata`、`me-shader` 那一族錄在基础库裡的查询答案）** ⇒ **⇒ **於是「带／不带 `OK_NOCACHE` 跑两趟逐像素比」**检测不到**「程式修好了、基础库还錄着旧答案」那个常设问题**** ⇒ **⇒ **所以那个想法不该写进 AGENTS.md —— 它会给出一个恆为 0 的差，而那会被读成「錄的答案是新的」**** ⇒ 而它**仍然**是一个「量测改变系统」的臂（`:1488` 的註解自己写着「acceptance runs with OK_NOCACHE, the game does not」）⇒ 留在那张表裡 | 三处读碼；**限定：只看了 `OK_NOCACHE` 的 40 个命中与 `okidx` 的 14 个，没有追 `oklib::active()` 那条间接路径的全部分支** |
| **【具名的刻意分歧，而它要防一次未来的「整理」】`okchara.rs` 的逆矩阵 对 `pose.rs` 的朴素 3×3** | 两处对**同一个数学**做法不同，而**那不该被统一**：**`okchara.rs:131-136`** 建 `sn = (1/g)δ + (1/r − 1/g)aᵢaⱼ`（`s` 的逆）⇒ 它服务的是 `okchara.rs:1-10` 写明的**自製内容管线**（authored character → Tripo meshes → fitted to the Koikatsu skeleton）⇒ **它的正确性判準是**几何正确****；**`pose.rs:3562` `skin_directions`** 用骨矩阵的**朴素上 3×3** ⇒ 它服务的是**还原原作的蒙皮** ⇒ **它的正确性判準是**对 Unity 忠实**（而 Unity 的标準线性混合蒙皮正是朴素 3×3）** ⇒ **⇒ **所以「还原」与「自製」的判準在这里是**相反**的：还原要连原作的瑕疵一起照抄，自製要几何正确**** ⇒ **⇒ **而一个後来的人看到「同一个数学两种写法」，最自然的动作就是统一它 —— 而统一会弄坏其中一个**** ⇒ 而 `okchara.rs:128` 的 `g`「keeps the **authored** limb thickness」也是造型意图，不是数学 ⇒ **⇒ 落在那张表的**第一格**（刻意，理由写着，而两段註解本身就是那个紀錄） | 两处读碼；**而 `pose.rs` 那一半仍然要那条原作证据（第二条：曲面部件两侧比明暗）才升级成「已验」** || **【判掉】`:232` 对那五张卡**全部不成立** ⇒ 那条和解推论死，而两个读數**真的对立**** | 用既有的 `print_me_entries`（`card.rs:3325`，`OK_ME_CARD` 驱动，**不必改碼**）dump 五张卡的全部 MaterialEditor 条目：**c03 164／c05 163／c09 163／c11 163 个 `SHADER` 条目，而 `MainOpaquePlus` 与 `ReflectCol` **各 0****；**c08 有 **9** 个 `MainOpaquePlus` 切换，**而 `ReflectCol` 仍是 0**** ⇒ **⇒ 而 `mark_main_opaque_plus`（`accessories.rs:1159-1161`）**要求有反射颜色才标记**** ⇒ **⇒ **所以 `__OK_MainOpaquePlus` 在五张卡上一个都没被设 ⇒ `:232` 的条件全部为假**** ⇒ **⇒ **於是「编辑器的 1 来自 `:232`、打包版拿到 Forge 的 main_opaque parent」那条和解推论死**** ⇒ **⇒ **而那两个读數（编辑器 `own_graph=1` 对打包版 `own_graph=0`／`left out=0`）仍然对立，要再找**** ⇒ 而附带：c08 那 9 个切换**没有反射颜色**，照 `:1142-1143` 的註解「a card that switches the shader without a reflection colour **keeps drawing exactly as before**」⇒ **那是刻意且无害的** | 五次 `print_me_entries`；**阳性对照：每张卡都回了上百个 `SHADER` 条目，所以那些 0 不是空跑** || **【第一条走完：陰性，而它有资讯】蒙皮不在 shader 裡** | 扫全部 **54 个 `Forge*Program.inl`**：`BoneMatrix`／`boneMatrix`／`blendweight`／`BLENDWEIGHT` **全部 0 命中**（`skin` 3 笔是名字，`normal` 0 笔，而 `v4.xyz` 105 笔是插值进来的输入）⇒ **⇒ **所以那条法线变换不在我们移植的那些 program 裡**** ⇒ **⇒ 而那正是协调者预写的那一支：**它在引擎的原生碼裡（Unity 的 `SkinnedMeshRenderer`），而那既不在 C# 反编译也不在我们的 dump 裡**** ⇒ **⇒ **所以第一条到此为止，要第二条（挑一个曲面部件两侧比明暗）** | 一次扫描，54 个档；**限定：只扫了 program dump，没扫 UE 自己的 vertex factory** |
| **【第二问答掉：两处的需求本来就不同】`okchara.rs` 做的不是蒙皮，是**把自製 mesh 套到原作骨架上**** | `okchara.rs:1-10` 的模组註解：**「OK character cards made from an authored character（illustration → part images → **Tripo meshes** → rigged → **fitted to the Koikatsu skeleton**）」** ⇒ **⇒ **那是我们自己的内容管线，不是在还原原作**** ⇒ **⇒ **所以它的需求是**几何正确**（把自製 mesh 贴上去而不歪），而 `pose.rs` 的需求是**对 Unity 忠实****** ⇒ **⇒ **於是两处不同不是疏漏，是两个不同的目标** —— 而那正好支持「`pose.rs` 的朴素 3×3 可能是对的」那一读** ⇒ 而 `:128` 的註解也说了它那个 `g`：「stretched along the bone by the length ratio, scaled across it by `g`（**keeps the authored limb thickness**）」⇒ **⇒ 那是一个造型意图，不是一个还原意图 | 一处读碼 |
| **【扫完】九个钉参數的臂裡，**两个**会改行为，其馀七个是纯观察者** | 协调者问的那一题（照我那个更正，问法改成「**那个臂餵的值，会不会让系统走一条产品上不会走的路**」）：**`OK_FACE_NORMALS`／`OK_EYEBONE`／`OK_IRISUV`／`OK_PROFILE`／`OK_EYES_OPEN_MAX`／`OK_EYE_MODE`／`OK_SHARED_PARENTS`** 的命中全是「印或不印」的守卫（`OK_SHARED_PARENTS` 只在 `#if WITH_EDITOR` 裡读一次，而它的**预设就是产品的那一条**）⇒ 而**两个例外**：**①`OK_DQSH`（`placement.rs:470`）打开「区域受限的双四元數蒙皮」 ⇒ **它换掉蒙皮演算法本身**，而预设是关的 ⇒ 带着它量到的是一个产品上不存在的系统**；**②`OK_NOCACHE`（`oklib.rs:1491` 等 5 处）让查询 **return None** ⇒ **它不只是慢一点：一个被快取的答案与一个现算的答案若不同，带着它量到的是後者**（而那正是「程式修好了、基础库还录着旧答案」那一格的反面）** | 一次扫描；**限定：只扫了这九个具名的臂，不是所有环境变數** || **【判掉】打包版那一趟：`own_graph=0` × 14，而真正的 `left out` **零笔**** | 协调者给的一次 grep，跑在我那一趟自己的 log（`Saved/Logs/CardReader/20261212-175333-7b06d09e.log`，`-abslog` 走我这棵树所以它还在）：**14 次载入每一次都是 `parts=23 own_graph=0`**（c08 是 `parts=27 own_graph=0`）；而 `:261` 那个格式 `Part %d (%s) left out` **零笔** ⇒ **⇒ 走他预写的第二支：**那些部件在打包版裡真的被共用母材质覆盖了 ⇒ 那个洞不发生**** ⇒ **⇒ 所以 0/5 的地位是：**既不是平灰，也不是少一个部件，而是没有发生**** ⇒ **⇒ **而这同时解释了他那个 `own_graph = 1`**：`:242` 的自增是 `#if WITH_EDITOR`，打包版裡只有 `:261` 点得着 ⇒ **编辑器數的是「会拿到自己 graph 的部件」，打包版數的是「被漏掉的部件」—— 两个數字都对，而它们數的不是同一件事** | 一次 grep（两个样式）＋ 14 行读數；**限定：这是那个 stage（`b3d43f13a + dirty`）上的结果** |
| **【换出来的新问题，比原来那个利】那一个部件在**两种建置裡用不同的材质**** | 既然编辑器裡它 `own_graph = 1`（走 `ApplyPartMaterial` 自己的 graph，卡片的值烘进 HLSL），而打包版裡它 `own_graph = 0`（走共用母材质）⇒ **⇒ **同一张卡的同一个部件，在编辑器与打包版裡是两条不同的材质路径**** ⇒ **⇒ 而那不是「有没有材质」的问题（两边都有），是**它们画出来一不一样**的问题** ⇒ **⇒ **而那正是「量测与产品走不同路径」那条规矩的另一个实例，只是这次的两条路径是「开发者看到的」与「使用者看到的」** ⇒ **⇒ 而它可验：同一张卡在两种建置裡截同一个角度比一比 | **本线未验**；而要它值得跑，先要知道是**哪一个**部件（协调者那个 `own_graph = 1` 的 log 裡有名字） |
| **【工具的错，自己抓住】我第一次 grep 把那个數字**截掉**了** | 我先印「`own_graph` 14 笔」然後印那 14 行 —— 而我的印法 `.Substring(0, 170)` 把 `own_graph=0` 切掉了，画面上看到的是 `…parts=2` 结尾 ⇒ **⇒ 於是我一度以为那 14 行**不含**那个欄位（它们看起来只是 `cooked shared materials` 行）** ⇒ **⇒ 救它的是**计數与内容矛盾**：`Select-String -SimpleMatch 'own_graph'` 回 14，而印出来的行裡看不到它 ⇒ 两者不能同时为真** ⇒ **⇒ 而那与 119 字折行那一笔同族：**一个截断的显示会让一个存在的欄位看起来不存在**** ⇒ 而另一笔同趟的：`left out` 的朴素 grep 命中 1 笔，**而它是布料那行的 "0 boxes round her left out"** ⇒ **⇒ **所以那一问要用 `:261` 的完整格式 `Part \d+ \(.*\) left out` 才问得对**** | 两次 grep 的自我矛盾 || **【定位＋而它可能不是 bug】那个法线矩阵：骨蒙皮走朴素 3×3，而 Unity 的标準蒙皮也是** | ①**位置**：`pose.rs:3562` `skin_directions`（`skin_normals` 唯一的实作）对每根骨取 `palette[bi] = posed[bi]·binds[bi]` 的**上 3×3** 直接乘法线（`:3586-3588`），**不是逆转置** ⇒ 而 `rot_normal`（`pose.rs:3514`）、`mat_dir`（`skel_export.rs:151`）、`vector`（`cloth_skin.rs:37`）**三个 helper 也全是朴素 3×3** ⇒ ②**而我先前那个陰性「整个 crate 没有矩阵转置」字面为真但**误导****：`okchara.rs:131-136` **做对了** —— 它直接建 `sn[i][j] = (1/g)δ + (1/r − 1/g)aᵢaⱼ`，正是 `s` 的逆（`s` 对称 ⇒ 逆转置＝逆），`normal = rot·sn` ⇒ **⇒ **所以「没有 `transpose` 这个字」推不出「没有做逆转置」—— 我扫的是字，结论下在行为上**** ⇒ ③**而转折**：**Unity 的标準线性混合蒙皮对法线用的也是同一个骨矩阵的 3×3**，不是逆转置 ⇒ **⇒ **所以「修成逆转置」可能让我们**离开**原作，而不是靠近它**** ⇒ **⇒ **於是这一格的下一步不是套教科书修法，是去确认原作实际怎麼做**（而本专案的目标是还原原作，不是数学上正确）** ⇒ ④**而附带一笔**：`pose.rs:3548-3558` 那个测试**用同一个写法算期望值** ⇒ **⇒ 它永远抓不到这件事 —— 一个重写了被测物的测试 | 五处读碼；**限定：Unity 蒙皮那一句本线未在反编译／shader 裡证实，它是我对标準做法的认识 ⇒ 要一条证据才能定案** || **【答】眼线的颜色**两种建置走同一条**，所以 c09 的黑另有成因** | ①眼线的颜色**不在贴图裡**：它是材质的 `_Color`（`face_texture.rs:1011-1015`：`eyelineUpId` 的 `materials[0]._Color = eyelineColor`、`materials[1]._Color = skinMainColor`；`eyelineDownId` 的 `material._Color = eyelineColor`）⇒ **⇒ **所以我们 CLI PNG 是 RGB 0 是预期的，那不是一个 bug**（颜色在 `_Color`，贴图只带形狀与 alpha）** ⇒ ②而打包版走的是共用母材质那条（平灰 0/5 已证实），而那条在 `KKRuntimeSharedMaterial.cpp:565` 是**泛型**地 `for(auto& V : B.Scalars) SetScalar…; for(auto& V : B.Vectors) SetVector…` ⇒ **没有任何 `#if WITH_EDITOR`** ⇒ ③而决定走哪条的 `OKSharedParents()`（`KKPreviewActor.cpp:814-822`）是 **`#if WITH_EDITOR` 读 `OK_SHARED_PARENTS != "0"`／`#else return true`** ⇒ **⇒ **所以编辑器裡预设**也是** true**** ⇒ **⇒ **两种建置预设走同一条 ⇒ 那个「编辑器有染色、打包版没有」的猜测不成立 ⇒ c09 的黑另有成因** | 三处读碼；**本线未在编辑器版开过 c09，所以「c09 在编辑器版是什麼样子」仍未答** |
| **【更正我自己】那个 `MakePartMaterial` 的洞，**两种建置预设都走不到****，而那一行我只读了一半 | 我拿 `KKPreviewActor.cpp:812` 的註解建那个预测，而我引的是「**Always in a packaged game**」那半句 ⇒ **⇒ 而**同一句**接着写「**in the editor and -game unless `OK_SHARED_PARENTS=0`**」** ⇒ **⇒ **所以共用母材质是两种建置的**预设**，而 `MakePartMaterial` 是那个例外，不是编辑器的常態**** ⇒ **⇒ **於是那个 0/5 本来就该被我预测到，而不是一个意外**** ⇒ 而那个洞**仍然是真的**（没有共用母材质可覆盖的部件 `:3861` 不会早退 ⇒ 落到 `:3315` 的 nullptr ⇒ `:3871` 的平灰），只是它的触发条件比我说的窄得多 ⇒ **⇒ 而协调者量到那五张卡 `own_graph = 1`，与这一趟的 0/5 并存的唯一方式是：那个量是在**另一个条件**下取的（例如 `OK_SHARED_PARENTS=0`，或 `own_graph` 数的是别的东西）—— **而那一问归他** | 一处读碼；**而这一笔是本线自己的错：我引了那一行却只读了它的前半句** || **【更正我自己】产品裡 `unlimited()` 是**开**的 ⇒ 使用者追视时走的是 `st_look`，不是 `st_rolled`** | `eye_look.rs:119` `static UNLIMITED = AtomicBool::new(**!cfg!(test)**)` ⇒ **产品为 true、只有测试为 false**；而 UE 侧 `KKPreviewActor.cpp:152` 的 `ok.EyeUnlimited` **预设也是 1** ⇒ **⇒ 所以 `Runtime::look()`（`eye_look.rs:177-181`）的 `!unlimited()` 那个早退**在产品裡不发生**** ⇒ **⇒ **於是只要 `self.following`（pattern kind 1／3／4，即她真的在追一个目标），`look()` 就是 `Some` ⇒ 走 `st_look`**** ⇒ **⇒ 而读卡器预设 gaze (0,0,0) 且不追视 ⇒ `following` 为假 ⇒ 走 `st_rolled`** ⇒ **⇒ **所以分界不是「量测对产品」，是「不追视对追视」**：不追视走已验的那条，追视走另一条 | 三处读碼（`eye_look.rs:119/177-181`、`KKPreviewActor.cpp:152`）；**本线未在追视状態下量过任何东西** |
| **【而 `st_look` 不是一个未验的岔路，是一个**有记录的刻意偏离**】** | `eye_look.rs:128-131` 写明理由：**「As rates the iris went a set distance on the texture, whatever the size of her iris and her eye (2026-11-04, 100 cards: **15 to 55 degrees for one 35 degree turn**)」** ⇒ **⇒ 所以 rate 那条路让虹膜在贴图上走一段**固定距离**，而眼睛大小不同 ⇒ 同一个 35° 转头在 100 张卡上看起来是 15°～55°** ⇒ **⇒ `st_look` 改成按**那隻眼自己的 UV 跨距**正规化（`LOOK_REACH = [0.315, 0.42]`、`LOOK_MOST = 50°`，`l[2] = sin(turned) × 0.42`）** ⇒ **⇒ **所以「原作从不除那个數」与它并存的方式是：那是刻意不照原作，而理由记在碼裡**** ⇒ **⇒ 而它落在那三类偏离的**好的那一类**：註解说了它**为什麼发生**，也说了它**为什麼应该**（带一个 100 张卡的量测）** ⇒ **⇒ 而**仍然未验的是那个修法本身**：那段註解引的是**问题**的量测，不是**修法**的验收 | 一处读碼；**本线未验那个修法** |
| **【答 B 线】`st_look(0, 0) ≡ st_rolled(h=0, 0) ≡ st(0, 0)`，没有常數项** | `st_look` 从 `st(0.,0.)` 起算，两个增量都带 `x`／`y` 为因子 ⇒ `y = 0` 时 `st[3]` 不变；而 `st_rolled(h, v)` 在 `|v| ≤ 1` 时就是 `st(h, v)` ⇒ **⇒ **所以零视线上两条逐位元相同 ⇒ 读卡器的预设画面不受这个岔路影响，只有非零视线的模式才受**** | 两处读碼；**纯推导，未跑** |
| **【候选，而 R14 下不追】下巴轮廓线 ＝ 描边挤出沿着一个没有用逆转置变换的法线** | 协调者问那个长期待办讲的是明暗还是形狀 ⇒ **两者都不是**：`Docs/ERROR_LOG.md:2672` 写的是「使用者本輪明確暫緩下巴輪廓**線**，未修改下巴／**outline擠出演算法**」，`MATERIAL_SHADER_TESTS307.md:61` 同样讲「下巴輪廓依使用者要求暫不處理」 ⇒ **⇒ 它是**描边**（outline 挤出）** ⇒ **⇒ 而**描边正是沿法线挤出的**** ⇒ **⇒ **所以那个候选不但没死，还更利**：一个法线被错误地倾斜，会直接把挤出的方向带歪，而 c01 的 `cf_J_ChinTip_Base` 是 **2.2193587／1／1 —— 一个 2.2 倍的单轴拉伸，非均匀 scale 最极端的形式**** ⇒ **⇒ **而 R14 把描边／upscale／SMAA 那一族整条停了**** ⇒ **⇒ 所以这一笔只记成候选，**本线不追它**** | 两处文檔；**限定（逐字）：本线未量它在画面上的样子；而「两者有没有关係」未查** || **【预测被推翻 0/5】打包版那五张卡**没有一块平灰**** | `CardReaderDevelopment.cmd -Stage StudioItemAlpha1212 -CardDirectory F:\OpenKoikatsu\Saved\KKCompatCards`（pid 30820，17:53–17:59）开 **c03／c05／c08／c09／c11**，每张截图看 ⇒ **五张全部正常著色，没有任何一块是引擎的平灰预设** ⇒ **⇒ 所以「`MakePartMaterial` 在 `#if !WITH_EDITOR` 回 nullptr ⇒ `:3871` 的 `GetDefaultMaterial` 接手 ⇒ 每张卡一块平灰」那个具名预测**在这个 stage 上 0/5**** ⇒ **⇒ 走协调者预写的「none」那一支：**`OKSharedParents()` 在这个 stage 裡覆盖了那些部件**，而那本身是一个读數 ⇒ 下一步是查那个 stage 的 bake scope** ⇒ **限定：那个 stage 是 `b3d43f13a + dirty`，所以这是一个**存在性**结果，不是逐卡对应 | 五张卡各一次 open ＋ 一张截图；`parts_len` 对 `drawn_parts_num`：c03/c05/c09/c11 都是 23 对 22，c08 是 27 对 26 |
| **【顺手看到，另一格】打包版上 c08 的眼睛严重放大变形、c09 的眼周整片黑** | 同一趟截图：**c08** 的双眼大到盖住半张脸 —— 而那正是我们量到的 `cf_J_Eye_rz_R` scale **1.9000002, 2.3, 1.0**（四张卡裡最大的 spread 1.300）；**c09** 的眼周是**一整片黑**（不是灰，所以与上一列那个平灰预测无关）⇒ **⇒ 两件都**不是这一趟要问的**，而两件都是**肉眼可见的错**** ⇒ **⇒ 而 c08 那一件给那个「非均匀 scale」的候选一个**画面上的**样本，而不只是一个数字 | 两张截图；**本线未量幅度、未查成因** |
| **【工具的错，自己抓住】我的备份**静默地只抓到一部分**，而我读到那个数字却没对它** | 动别人 stage 的设定前，我 `Copy-Item $cfg $bak -Recurse` 备份它的 `Saved\Config`，输出说「**1 个档**」—— 而我**前一次呼叫才刚列出那裡有 3 个档** ⇒ **⇒ 而我没拿这两个数字对一下** ⇒ **⇒ 事後看，备份裡只有 `CrashReportClient\…\CrashReportClient.ini`，**我真正要保护的 `Windows\GameUserSettings.ini` 根本不在裡面**** ⇒ **⇒ 所以还原那一步当场失败（`Copy-Item -Recurse` 又把目录套进了巢状目录）** ⇒ **⇒ 结局没事，因为我改用「只移除我加的那一节」把它精确还原（`[OKGameRoot]` 已移除、`[ScalabilityGroups]` 等读卡器自己写的留着、`stage.json` 的 `staged_at` 未动）** ⇒ **⇒ **而重点是：我以为我有的那张安全网，当时并不存在** | 一次备份＋一次还原；**而这一笔是本线自己的错，不是别人的** || **【定案，证据等级③】我们的 gaze → UV 链**事前预测出原作四张卡的 `_MainTex_ST`，零自由参數**** | B 线给了原作探针读到的**未四捨** `_MainTex_ST`（L）与四张卡的 `GetAngleVRate()`。拿**我们这一侧的公式**（`eye_gaze.rs:186-201`）＋**我们自己读到的 `s11`／`s13`**＋**她的 v**，事前算 `st[3]`：**c01 预测 −0.082335 对 −0.0823｜c06 +0.067041 对 +0.0670｜c08 −0.006543 对 −0.0066｜c07 −0.050684 对 −0.0507** ⇒ **⇒ **四张全中，最大残差 5.7e-5（＝她四位小數的四捨）**** ⇒ 而 scale 那一半 `sy = 1 + s13` 对她的 `_MainTex_ST[1]` **四张逐位元相同**（1.28／0.9445／1.1361／1.02）⇒ **⇒ 而其中 c06 吃到一个**只有照着实作才会有的细节**：它的 `s13` 是**负的**，而 `lerp` 的 `t.clamp(0,1)` 把 gain 从 0.778 钉成 **1.0** —— **少了那个 clamp，c06 会偏 0.0087，是残差的 200 倍** ⇒ **⇒ **所以这不只是公式一样，是连边界行为都一样**** | 四张卡（我们的 `IRISUV` 四个槽）× 她的 v 与 `_MainTex_ST`；**限定：`st[2]`（水平）没算，因为她没给 `GetAngleHRate`** |
| **【作废】「每张卡的虹膜都被放错、全体缺陷、一行符号修法」** | 那个 gain ≈ −1 的符号模型**整个作废**：B 线 `9d2ba99f1` 读到原作的 `GetAngleVRate()` 在四张卡上**都是负的**（c01 −0.341684／c06 −0.312911／c08 −0.325357／c07 −0.101999），而 `ok.EyeGaze` 第三个参數就是那个量（`KKPreviewActor.cpp:10656`）⇒ **⇒ **整晚餵进去的 +0.3417 掉了那个负号**** ⇒ **⇒ 所以「我们要设到 ≈−0.34 才吻合」正是**我们对**的证据 ⇒ **⇒ 而上面那一列把它从「一致」升成「事前预测」** | B 线的更正；而本线先前那九项碼比对与这一列的预测都站着 || **【定案＋範围】那个 gaze v 的符号与 gain **在 Rust 裡都没错**，而那个非均匀 scale 的缺口是**全体的**** | ①**符号与 gain**：`eye_look.rs:253-254` 与原作 `EyeLookCalc.AngleVRateCalc`（`:333-352`）**逐项吻合** —— 分支条件 `s[6] <= s[5]` ＝ `downBendingAngle <= upBendingAngle`；`v >= 0 ⇒ -inv(0, positive, v)` ＝ `0f - InverseLerp(0, upBendingAngle, angleV)`；另一半同理；`clamp(…, -m, m)` ＝ `InverseLerp` 自带的 ±1；而取的是 `self.angles[**0**][1]` ＝ `eyeObjs[**0**].angleV`（左眼）⇒ **⇒ **所以协调者那两支（「就是一个符号」／「gain 差一个因子」）**都不落在这段 Rust 裡****。②**而③那一问有东西**：`session.rs:1711` 有**两条**映射 —— `st_rolled`（原作那条）与 `st_look`（**我们自己的，gain 是那隻眼的 raw UV 跨距，原作从不除那个數**），而 `look` 只在交进来的 rates 恰好等於求解器上次发布的那组时才是 `Some`（`:1697`）⇒ **⇒ **从外面钉 v 的量测走 `st_rolled`，正常遊玩走 `st_look`**** ⇒ **⇒ 而 CLI 开卡裡 `IRISUV-PATH` **0 笔**（同档另三个诊断各 20／91／819 笔 ⇒ 那个零是真的）⇒ **`set_eye_gaze_rates` 开卡时不被呼叫** ⇒ **那个分支只在执行期决定 ⇒ 它在读卡器那一层，不在 CLI**** | 两处对读（我们 `eye_look.rs:251-255`／原作 `EyeLookCalc.cs:333-352`）＋四张卡各一趟 CLI |
| **【範围】非均匀 scale：四张卡每张 **9–11 根**（共 97 根），不是 c07 一格** | 新统计（`shape.rs`，`OK_EYEBONE` 下一行）：**c01 11／97**（worst `cf_J_ChinTip_Base` **2.2193587, 1, 1**，spread 1.219）、**c06 10／97**（worst `cf_J_ChinLow` 0.9/1.104/0.95）、**c07 9／97**（worst `cf_J_Eye_rz_R` 1.01/1.37/1.0）、**c08 9／97**（worst `cf_J_Eye_rz_R` **1.9000002, 2.3, 1.0**，spread 1.300）⇒ **⇒ **所以「没有用逆转置」那个缺口影响的是每一张卡的九到十一根骨，而不是一张卡的一根**** ⇒ **⇒ 而那个陰性的範围现在是**整个 crate**：13 个 `transpose` 命中**每一个都是 `Option::transpose`**，没有一个是矩阵转置** ⇒ **⇒ 而一个**连带的观察（不是结论）**：c01 的 worst 是 `cf_J_ChinTip_Base`（2.22/1/1），而**下巴轮廓**是这个专案清单上一个已知的待办 —— 两者有没有关係本线没查 | 四张卡各一趟；**限定：只报计數与 worst，那 9–11 根的全名单要另一个 dump** || **【排除】虹膜 UV 那条链两侧**逐项相同**，所以 B 线那 0.71 不在它裡面** | 新诊断 `OK_IRISUV`（`extract.rs:3141`）印那四个卡片驱动的槽与原作的同一组常數。而对读 KK 反编译：**`waits` (−100, 100, −100, 100) ＝ `EyeLookMaterialControll.cs:101-104`**；**`limits` (−100, 100, −80, 80) ＝ `:105-108`**；**`power 0.001` ＝ `:114`**；**`xy = [h + s10, v + s11]` ＝ `:147-148` 的 `GetAngleHRate + offset.x` 与 `GetAngleVRate + offset.y`**；**`mag > 1` 正规化 ＝ `:150-153`**；**`line(s4, s3, …)` ＝ `Lerp(DownWait, UpWait, InverseLerp(−1, 1, y))`（`:155`）**；**`clamp(y, s7, s8)` ＝ `:177` 的 `Mathf.Clamp(…, UpLimit, DownLimit)`**；**`+(1−sy)*0.5` ＝ `:201` 的 `value += scale * -0.5f`**；而 `s10`／`s11` 的来源 **`ChaControl.cs:3943/3960` 的 `Mathf.Lerp(0.2, -0.6, pupilX)`／`Mathf.Lerp(-0.5, 0.5, pupilY)` 与我们 `:3136/3137` 逐字相同**，含右眼的 `*= -1`（`SetEyeTexOffsetX`）⇒ **⇒ **九项逐项吻合 ⇒ 那 0.71 不在这个函式裡**** ⇒ **⇒ 而下一个候选被推到上游：**那个 mesh 自己的 base UV（B 线点名的 `cf_Ohitomi_*02`）**，或我们餵进去的那个 `v` 与 `GetAngleVRate()` 不是同一个量 | 九处对读（我们四处／原作五个档位）＋四张卡各 20 笔 `IRISUV`；c01 读到 `pupil=(x 0.45, y 0.569678, w 0.79, h 0.76)` ⇒ `s10 = ∓0.16`、`s11 = +0.069678` |
| **【差一步的错，自己抓住】那个 `offset.y = −0.2` 是**初值**，不是我们少了的常數** | 我在调查中途认定 `EyeLookMaterialControll.cs:115-116` 的 `offset = (±0.2, −0.2)` 是一个我们少了的常數 —— **幅度方向也对**（我们偏高），而 `pupil_y = 1` 时我们给 +0.5、它给 −0.2 ⇒ 差 0.7，**与 B 线量到的 0.71 几乎吻合** ⇒ **⇒ 而那是一个巧合**：**`SetEyeTexOffsetY(float value) { offset.y = value; }`** ⇒ `ChaControl.ChangeSettingEyePosY` 一跑就覆写它 ⇒ **⇒ **所以那两行是初值，而我们的对应是对的**** | 一处读碼（那个 setter）；**而本笔在报出去之前自己抓住它** || **【答 c07】我们 c07 的 `cf_J_Eye_tx_L` **也带**那个 ≈10° 的 x 旋转与非均匀 scale** | post-abmx-head（45 次呼叫 1 个不同值）：`rot = (0.087117, 0.002586, −0.005216, 0.996181)`、`rotEulerDeg = (**9.9970**, 0.2468, 359.4216)`、`scl = (**1.25, 1.1, 0.85**)` ⇒ **与 B 线读到的原作逐位元相同** ⇒ **⇒ **所以那个旋转不是两侧之差，是 c07 对另三张之差，而它两侧都有**** ⇒ **⇒ 於是「盘的法线被倾斜 ⇒ n·l 低 ⇒ w 低」那个机制给一个**可验的预测：原作的 c07 因子也该比原作自己的另三张低**** ⇒ **⇒ 而若原作的 c07 没有那个离群，那个机制就死（或我们套它的方式不同）** | 四张卡 post-abmx-head；对侧是 B 线的 KK 探针 |
| **【候选，未读完】那个非均匀 scale 对法线的处理** | `scl = (1.25, 1.1, 0.85)` 是**非均匀**的 ⇒ **而一个非均匀 scale 会倾斜法线，除非用逆转置**。扫 `rig.rs`／`placement.rs`：只找到 `mesh.rest_normals = mesh.normals.clone()`（`rig.rs:229,466`），**没有看到任何 `transpose`／`inverse` 的法线处理** ⇒ **⇒ 所以这是一个具名的待查：我们把那根骨的非均匀 scale 套到虹膜法线时用的是哪一个矩阵** ⇒ **⇒ 而若不是逆转置，法线被倾斜的量会与原作不同，**而那只在带非均匀 scale 的卡上出现 —— 而 c07 正是那一张** | 两个档的扫描；**只扫了两个档，所以这是候选不是结论** |
| **【参考侧设定】那个 `0.218` 的来源，以及产品根上它是 `0`** | B 线读到 `F:/Koikatsu/Koikatsu1/Koikatu/UserData/config/system.xml` 的 `<shadowDepth>**0.2179487**</shadowDepth>`（`<SelfShadow>True`）⇒ **`X = 1 − 0.2179 = 0.782`，而我们取 `1 − X = 0.218`** ⇒ **「数是对的，分支是错的」确认**。⇒ **而产品预设的根 `D:/KoikatuSunshinezz` 是 `shadowDepth **0**`、`SelfShadow False`** ⇒ **⇒ 在那个根上 `X = 1`，非 Studio 支给 **a = 0**** ⇒ **⇒ **所以在使用者真正的遊戲根上那一条套的是整份陰影色，而不是 0.218 那一点点**** ⇒ **⇒ **而整晚量到的 ×0.90／−19～−27／−8.7～−34.4 全部是在 KK 根上量的，产品根那个状態从未被量过** | B 线两处设定读數；**本线未在产品根上量过任何一个** || **【定案】眼骨链在 ABMX 之後**两侧逐项相同**（四张卡，十九个量）** | B 线用我那支 `EyeBoneProbe.cs` 在 KK 读原作，我用 `OK_EYEBONE` 的新 `stage=post-abmx-head` 读我们这一侧。**对上的**：`cf_J_Eye_tx_L` pos.y 四张（0.0049038／−0.0041827／0.0227823／−0.0008021）、`cf_J_Eye_tx` 的 rot.z 三张（3.9144／2.1000／1.1290 对她的 3.914／2.100／1.129）、c07 的 rot.x **9.9970°** 与 scale **1.25／1.1／0.85**、`cf_J_Eye_rz_L` 的 pos.x 四张（0.0052143／0.0055314／−0.0445161／0.0022143）与 scale 四张（1.0680,0.8580664／1.0900,0.9271528／1.9000002,2.3000000／1.0100,1.5755000）、`cf_J_FaceBase` pos.y（c01 0.012；c06／c07 0.002）与 scale（c06 1.2185106／1.05／1.1999999；c08 x 1.0214400）、`cf_J_Eye_tz` scale（**c07 z 0.8、c06 x 0.95**）⇒ **⇒ **十九个量全部在六位小數内相同**** | 四张卡 × 45 次呼叫（每一个量**45 笔只有 1 个不同值** ⇒ 服装与穿着状態不改变它们）；对侧是 B 线的 KK 探针读數 |
| **【唯一不符】c07 的 `cf_J_Eye_tx` euler z：她 1.400°，我们 359.4216°（＝ −0.578°）** | 而**那个差只出现在唯一一张 rot.x ≠ 0 的卡上**（c07 的 x ＝ 9.997°，另三张 x ＝ 0 且 z 完全吻合）⇒ **⇒ **那是一个 Euler 分解顺序不一致的签名，不是资料不同**** ⇒ **⇒ 所以要比的是**四元數**，不是 euler：我们 c07 `cf_J_Eye_tx_L` 的 `rot = (0.087117, 0.002586, −0.005216, 0.996181)`，而它的 x 分量给 `2·asin(0.087117) = **9.997°**` ⇒ **与她的 x 逐位元吻合** ⇒ **⇒ 所以那个 quaternion 本身大概是对的，而 z 的 1.978° 之差要先排除换算** | 一处算术＋一个结构论证（差只在 x≠0 的那张卡上）；**本线的 euler 换算是自己写的（`shape.rs` 的 `quat_to_euler_deg`，假设 Unity 的 `Ry·Rx·Rz`），而那个假设未经独立验证** |
| **【更正我自己】`cf_J_Eye_txdam_L` 在 ABMX 之後**不是**四张卡相同** | 我先前报「十二张卡完全相同（pos −0.053035, 0.004, 0）⇒ 它只能产生一个全域位移，不能产生逐卡变化」—— **而那是 ABMX **之前**的值**。post-ABMX：**c07 是 −0.0550349，另三张是 −0.0530349**（差 −0.002）⇒ **⇒ 而那正是 ABMX 做的事（那根骨不在 `DST_HEAD` 裡，所以捏脸滑桿不碰它，**但 ABMX 碰**）** ⇒ **⇒ 所以那一句的限定要加上「在哪一个 stage」 | 四张卡 post-abmx-head 读數；**而那笔错的根因是一个未标 stage 的读數**（见规矩档「一个前提被搬离它的上下文」） || **【打包版的洞，已定】没有共用 parent 的部件在 `WITH_EDITOR == 0` 下拿到**引擎预设材质**（平灰），而且无声** | 协调者问的是「`KKRuntimeSharedMaterial` 那条路有没有後备」—— **而那条路不是读卡器走的**：`OKCreateRuntimeSharedMaterial` 的非测试呼叫者只有 `OKCrowdRuntimeGpuProbe.cpp` 与 `OKCrowdRuntimeScene.cpp`（人群），**`KKPreviewActor` 一次都没呼叫它**。读卡器那条是 `KKPreviewActor.cpp:3869` 的 `MakePartMaterial`，而它的 `#else` 在 `:3315` **`return nullptr`**。⇒ **而後备在 `:3871-3874`：`if(!Mat) Mat = UMaterial::GetDefaultMaterial(MD_Surface);`** ⇒ **⇒ 所以那个部件**不是没有材质，是拿到引擎的平灰预设**** ⇒ **⇒ 症状是「那一块变成平灰」，而不是崩溃或不画**。而範围由 `:3861` 界定：有共用 parent 的部件取 `Shadow->CookedMaterial` 并提早 return，**根本到不了 `MakePartMaterial`**；而 `OKSharedParents()`（`:814-821`）在打包版是 `#else return true` ⇒ **⇒ 所以打包版只有「没有共用 parent 的部件」掉进那个洞** ⇒ **⇒ 而那正好是协调者量到的 c03／c05／c08／c09／c11 各一个（`own_graph` 扣掉负控後 ＝ 1）** ⇒ **⇒ 所以那个贵的一半现在有一个**具名预测**：那五张卡在打包版各有一块平灰 | 六处读碼（`KKPreviewActor.cpp:1352,3315,3861,3869,3871-3874,814-821`）＋一次呼叫者扫描（22 个非测试呼叫者，全部在人群两档）；**本线没有打包、没有跑套件** |
| **而那个洞是「被记录下来的意外」，不是未知** | `KKPreviewActor.cpp:809-813` 的註解自己写着：那个编辑器的 per-part transient graph 「**stays only for the parts no shared parent covers**」，而「**Always in a packaged game**」说的是 `OKSharedParents()` ⇒ **作者知道那些部件需要编辑器的那条路，而 `#else return nullptr` 表示打包版裡它们什麼都没有** ⇒ **⇒ 所以它落在协调者那张「三种偏离」表的**第三格**：有註解，而那个註解说的是「为什麼会这样」，不是「为什麼该这样」** | 一处读碼 |
| **【协调者自核】`Material_N` 的落点条件 ＝ 结案** | 它是 `MakePartMaterial` 在 `ShaderKind` 9／8／2／11／20 那几支都不命中（`Shadow->NativeItem` 等不存在）时，落到 `:1372` `NewObject<UMaterial>` 临时建的那一个。帳上 264-145 已这样写过，而协调者这一次**独立从碼确认** ⇒ **那一格从「推」升成「读到的」** | 协调者读碼（本线未复核） |
| **【协调者自核】c08 徽章 `emblemeId` 的直接读取 ＝ 已知而刻意不追** | 帳上 8951 行：`emblemeId`／`emblemeId2` 的原始数值未量，**而 `properties` 这条路不带它们** ⇒ 所以那不是「没人做」，是**那条路读不到，要另一条**。而 264-145 那个结论（c08 的 `emblemeId` 很可能是 0）是**由 `catalog texture cat=431` 那一行的缺席推的**。⇒ 裁定：**一个非差异不值得一个新器具** ⇒ **而条件写明：若那一格後来变成一个真的差异，这个未量就要补** | 协调者裁定（本线未复核） || **【撤回】那三个虹膜因子反解出的 `depth` 0.203～0.212** | B 线更正了她自己的前提：**虹膜不在 `w = 0`**（虹膜是一个平盘，`n·l` 在它上面是常數 ⇒ `w` 是常數而不是 0），所以「那个因子就是 S 本身」不成立 ⇒ **我那个反解整个作废**。而她的 `ok.Mat show` 读到 **c06／c08／c07 的落点值完全相同** ⇒ **那个 alpha 是一个**全域**值，不是逐卡的** ⇒ **⇒ 於是我那个「逐卡来源仍然需要」也作废**；而那个统计论证（SE 对 IQR）**本身仍然对，但它判的是一组作废的输入** | 一笔撤回；根因是一个**我没有验证的前提**（我接受了「因子＝S」而没有问 `w` 是不是 0） |
| **【确认＋第二个面】我们走**非 Studio 支**，而原作那一趟走**Studio 支**；而那个 alpha 也套了错的那一支的公式** | B 线 `ok.Mat show` 的落点（阴影开）：我们 `_ambientshadowG` ＝ **(0.019, 0.027, 0.039, a 0.217949)**；原作 ＝ **(0.502×3, a 0.782)**。而 `0.502 × 255 = **128.0**` ⇒ **原作是 128 灰 ⇒ `SystemButtonCtrl.cs:1168` 的 Studio 支**；而 `(0.019, 0.027, 0.039)` 是 `ChaShader.cs:221` 的**非 Studio** 支 ⇒ **⇒ **我们取错了分支，而那是我那笔「128 灰」bug 的直接确认****。而 alpha：`1 − 0.782 = **0.218000**` ⇒ **逐位元就是我们那个值** ⇒ **⇒ 所以我们套的是**非 Studio 支的公式**（`a = 1 − X`）；而我们手上那个 `X = 0.782` **正好等於原作 Studio 支的 a** ⇒ **⇒ **那个数是对的，分支是错的****⇒ **⇒ 所以修法的位置是一行：`KKRuntimeSharedMaterial.cpp:430` 的 `Scene.StudioShadowGlobals` 在这一趟是 false，而原作那一趟在 Studio 支上** | 四个落点读數（B 线）＋原作侧两处读碼＋两处算术；**而这修正我自己先前「两支都对」那一句：那一句对的是**公式**，而**实际走的分支**是错的** |
| **【修正】`depth` 的在效值是 0.218，而它是全域的** | `X = 1 − depth = 0.782` ⇒ **`depth = 0.218`**，而**不是 `configured_shadow_depth` 的缺省 0.26**；而三张卡的落点**完全相同** ⇒ **它是一个全域来源**（`system.xml` 的 `<shadowDepth>`，或 `ShadowParams.AmbientDepth` 的一个全域值）⇒ **⇒ 所以那个「逐卡 vs 全域」的争论由那一趟判掉了：**全域**** | 一个落点读數＋一处算术 || **【具名 bug】`Scene.StudioShadowGlobals` 那一支的 rgb 该是 128 灰，而我们两支都用 `Scene.Ambient`** | 原作有两条路径：**非 Studio**（`Character.cs:411` → `ChaShader.cs:219-224`）rgb＝`(0.019, 0.027, 0.039)`、a＝`depth`；**Studio**（`SystemButtonCtrl.cs:1166-1170`）rgb＝`sceneInfo.ambientShadow`（缺省 `Utility.ConvertColor(128,128,128)`，`SceneInfo.cs:166`）、a＝`1 − ambientShadowG`。而我们 `KKRuntimeSharedMaterial.cpp:430` **两支都用 `V = Scene.Ambient`** ⇒ 乘數 `(1−w)(1−C)`：原作 Studio **0.1300** 对我们 **0.2551** ⇒ **效应只有 51.0%**。**而这是一个具名的 bug，不是那个「翻了之後走错方向」的解释** —— 砍到 51% 只把 c06 的 −15.7 变成约 −8，仍然不到 +2.2 | 原作侧五处读碼＋我们侧一处＋一处算术；**本线未量它在画面上的幅度** |
| **【逐卡】B 线那四个虹膜因子反解出的 `depth` 是 0.203～0.212，不是 0.26** | 虹膜整片落在 `out = S·albedo` 的分支（B 线 `91dc0c7b9`，per-pixel IQR ±0.01）⇒ **那个因子就是 S 本身**；而 `S = 1 − (1−w)(1−C)`、`C = 0.019` ⇒ 反解 `depth = 1 − w`：c01 **0.2031**、c06 **0.2114**、c08 **0.2088**、c07 **0.3368**。而我们这一侧算的是 `configured_shadow_depth` 的缺省 **0.26** ⇒ **三张卡差 25.6%，而 c07 差得更多且方向相反** ⇒ **⇒ 所以送到 shader 的那个 alpha 不是 `1 − 0.26`**，而候选来源有两个：`KKRuntimeMaterial.cpp:256`（`V.shadow_depth`）与 `KKPreviewActor.cpp:6921`（`ShadowParams.AmbientDepth`，**它能逐卡不同**） | 四个实测因子（B 线）＋两处读碼＋一处反解算术；**那个探针自己设的 shadow globals 由 B 线查，本线不碰** |
| **c07 的 0.6696 不能用「同一个槽裡一个不同的 `_shadowcolor`」解释** | 固定另三张反解的 `w = 0.7886`，要得到 `S = 0.6696` 需 `1 − C = 1.5628` ⇒ **`C = −0.5628`** ⇒ 不可能。而若那是一个**独立的乘性因子**，它的大小是 **×0.8448／0.8421／0.8362**（对 c06／c08／c01）⇒ **⇒ 所以要找的是「什麼供应一个 ≈0.845 的均匀乘數」，而不是「C 是多少」**。而 B 线另两个候选（gaze v 0.102、`OK_EYES_OPEN_MAX` 0.67）**先天不像**：那个因子**逐像素均匀**（IQR ±0.01），而视线与眼睑开合改变的是取样位置与遮挡，不是一个均匀的色调乘數 | 一处反解算术（两个方向都算）＋B 线的 per-pixel IQR || **【自带一切被破坏】同一张 OK 卡在**有遊戲**与**没遊戲**时显示不同** | `session.rs:4747` 的 `shadow_depth` 来自 `material_editor.rs:500-509` 的 `configured_shadow_depth(game_root)`：它读 **遊戲的 `UserData/config/system.xml` 的 `<shadowDepth>`**，**缺省 0.26** ⇒ 回传 `1.0 − depth`。而那个值经 `ffi.rs:2155` 复制到**每一个部件的 view**，再进 UE 的 `_ambientshadowG.a`（`KKRuntimeSharedMaterial.cpp:430`）⇒ **它会改变画面**。⇒ **所以一张 OK 卡在装了遊戲的机器上（读到使用者的 `<shadowDepth>`）与在没有遊戲的机器上（落回 0.26）**显示不同** ⇒ **而那违反使用者的硬规定「OK 卡自带一切、开卡不读整棵 mods 树、卡片没录到的走基础库」** ⇒ **这个值既没有录进卡内（`okLc`／`okLt`），也不是基础库答得出的目录答案** | 三处读碼；**本线未量画面幅度**（要一个有／无 `system.xml` 的对照趟） |
| **而那条遮蔽着色路径在 `alpha = 1` 时整个变成恆等（`ForgeSkin`，逐步代入）** | `ForgeSkinProgram.inl:254-265`，以 `cb0[31].w = 1`（＝ `V.A=1`）代入：`:254` `r9.x = 1−w = 0` ⇒ `:255` `r5.xyz = 1 − r9.x·(1−C) = 1` ⇒ `:256` `r6.x = 0.5w+0.5 = 1.0` ⇒ `:258` `(0.5 < 1.0) = true` ⇒ **`:260` 的 select 取 `r5.xyz = 1`，所以 `:259` 那条 `.xyz` 的分支**不会被选到**** ⇒ `:261` `1−r5 = 0`、`:262` `r2·1` 不变、`:265` `1 − r4·0 = 1`。而 `w = 0` 那一支取 `:259` ⇒ `r5 = C` ⇒ **它是一个两分支混合，分界在 `w = 0.5`**（`w>0.5` 走 screen 式 `1−(1−w)(1−C)`；`w≤0.5` 走 `2w·C`）⇒ **⇒ 所以 `:259` **抵消不了** `.w`；而仍然活着的只有 `:283` 的 `max(r3.xyz, cb0[31].xyz)`，它用 `.xyz`、与 alpha 无关，**而它是一个与光色取 max，不会把逐像素的那一项还回来**** | `ForgeSkinProgram.inl:254-265,283` 逐行代入 |
| **那条差在**眼白的上缘**，而虹膜自己没动（十二张卡）** | **rest**：`虹膜上缘 y` **十二张全是 0.09854**（逐位元相同）⇒ **虹膜没动**；而 `眼白上缘 y` ＝ 十张 **0.09624**／**c06・c07 0.09195**（低 0.0043）⇒ 於是 `虹膜上缘 − 眼白上缘`（以虹膜 x 跨度归一）＝ 十张 **0.0455**（组内逐位元相同）／**c06・c07 0.1303** ⇒ **2.86 倍，差 0.085 直径**。**skin**：十张 **0.0257–0.0755**／**c06 0.1085・c07 0.1103** ⇒ **两组不重叠**（组内最小 0.1085 ＞ 另一组最大 0.0755）⇒ **分组经摆姿仍成立** | `SKINREST`，**十二张卡**，不折行的捕获 |
| **而眼皮**不**分组（所以它被排除）** | `虹膜上缘 − 上眼线的眼皮边缘`（限在虹膜的 x 跨度内）：**rest** 十张 **0.9745**／c06・c07 **0.9763** ⇒ **几乎相同**；**skin** 全体 0.6333–1.1927，而 **c06 0.7358 与 c07 1.1927 落在两端** ⇒ **那两张在眼皮关係上不同组** ⇒ **眼皮排除** | 同上 |
| **而那个 36 顶点眼白与 107 的差是**範围**，不是**形狀**** | 眼白上缘轮廓（x 分五格，各格最高点与整体顶点的距离／虹膜直径）：十张 **0.094 / 0.021 / 0.000 / 0.001 / 0.050**；c06・c07 **0.086 / 0.020 / 0.000 / 0.003 / 0.045** ⇒ **逐格同序、同量级** ⇒ **轮廓形狀相同，差的是整体高度** ⇒ 所以不是单纯的取样／插值差异（边界位置本身不同） | 同上 |
| **眼白网格：十二张卡 2 对 10** | **c06・c07 ＝ 36 顶点／rest y 0.03419／虹膜·眼白比 1.3337**；**其余十张 ＝ 107 顶点／0.04317／1.0563**（两组内部各自**逐位元相同**）。而**判别子不是** headId（c06・c07 与多数 107 的卡同为 1）、**不是**头部 prefab（十一张的脸都是 2695，而 c12 是 2780 的 mod 头却是 107）、**也不是**材质身分（两组的眼白材质都是 `cf_m_sirome_00`）⇒ **同一个材质名下的另一个网格**。另有三个独立指纹：**`uv2` 通道**（36 那组 n=36 全零／107 那组 n=0 不存在）、**rest 法线**（36 那组来源 n=0）、**UV 範围**（x[0.276,0.802] 对 x[0.230,0.845]）| `SKINREST`／`SKINMAT`／`SKINUV`，**十二张卡** |
| **而这一笔不依赖协调者那个已撤回的算术** | 它真正站在四个输入上，全部在模型空间、全部是本线自己量的：**①虹膜 rest 跨度三张卡逐位元相同**（虹膜网格共用）**②眼白 36／107 与 y 0.03419／0.04317 ③rest 的比 1.3337／1.0563 ④skin ÷ rest ＝ 0.966／0.966／1.025**（摆姿只动 ±3.4%）。协调者那个「c07 低 0.111／c08 高 0.080、符号相反」已於 2026-12-12 撤回（它的两个端点都不是虹膜的边）⇒ **那只是第五个让它看起来更稳的输入，不是它需要的** ⇒ **下一个人会看到那条引用，所以这一列写明它** | 本线三趟＋十二张卡 |
| **虹膜/眼白的竖向跨度比在 rest 里就定了** | rest：**c07 1.3337**／c08・c01 **1.0563**；而 skin ÷ rest 只有 0.966–1.025 ⇒ **我们的摆姿只动了 ±3.4%** ⇒ **那个比是**资产**决定的，不是我们摆出来的** | 同上 |
| **「整体尺度」是模型空间的量** | ＝ 眼白 posed ÷ bind 的 y 跨度比 ⇒ **模型空间、而且是单侧量**（posed 只有我们有）⇒ **它与模型空间的虹膜大小同序、与画面虹膜宽**反序**** ⇒ **不能与任何画面量直接配对**（那两张影像的「像素÷比值」差 1.92 倍）| 本表二十八／`0b221b8` |
| 虹膜与眼白在 rest 的 z 交错 | 眼白 z [0.0743, 0.0905]、虹膜 z [0.0710, 0.0911]（c07） ⇒ **交错是原作资产的**，不是我们摆出来的 | `SKINDIAG … rest` |
| 两眼顶点次序有没有对应 | **没有任何东西保证** ⇒ 逐顶点相减无效，要用对次序不敏感的统计 | 碼（无对应保证） |
| 脸网格的镜像基線 | **13–14% 的顶点没有镜像伴点**（c08 13.1%／c01 14.0%）⇒ 这张网格**本来就不是**精确镜像；而 c07 是 24.0%（约 1.7 倍）| 键值比对，容差 1e-4（粗，只能说方向）|

### UV

| 性质 | 值 | 备註 |
|---|---|---|
| `uvs` 的两眼镜像 | **`mean_R + mean_L = 0.998483`** ⇒ 偏 **−0.001517**，而 **c07／c08／c01 逐位元相同** | **不随卡变 ⇒ 是网格自己的 UV（≈0.19 px）** |
| `uv2`／`uv3` | **1.000000**（範围 `1 − R` 与 `L` 六位全同） | **精确镜像** |
| `uv4` | 三张卡两眼都 **n=0** | 虹膜没有这一条 |
| expression UV | **不是独立性质**：`EyeDraw::expression_uv`（`eye_gaze.rs:26`）是 `uvs` 与 `main_texcoord_st` 的纯仿射函数 | 继承上面那个 −0.001517 |

### 贴图

| 性质 | 值 | 备註 |
|---|---|---|
| 虹膜 `_MainTex` 尺寸 | **512 × 512** | 离线 CLI 输出的部件贴图 |
| 它的 **alpha 通道** | **双峰**：a=255 占 **14.6%（c01）／15.2%（c12）**；a<250 占 85.3%／84.8%；min 0；mean 37.72／38.97 | ⇒ **圆盘上 a ≈ 1、圆盘外 ≈ 0** |
| **byte-identical 的那一组** | **c01 c02 c03 c04 c05 c09 c10 c11（八张）**，平均 luma 151.61、px 4317 | **而 SHA 只抽验了 c01／c03／c09／c11 四张**；另四张（c02／c04／c05／c10）是**以平均 luma ＋ px 数分组**，不是 SHA 核过 |
| 而那八张**不是**一个乾淨的对照组 | **ST 分三组**（`s10` 有 −0.160／−0.2498／−0.2818），而**脸型／眼型捏人参数各不同** ⇒ 法线与眼皮遮住的比例也不同 | ⇒ **所以八张之间的任何散布，已经有两个已知来源（ST ＋ 几何），不必先假设一个隐藏输入** |

### 着色（`ForgeEye`，虹膜那一支）

| 性质 | 值 |
|---|---|
| 属性表长度 | **十一个**（`_MainTex`、`_overcolor1`、`_overtex1`、`_overcolor2`、`_overtex2`、`_isHighLight`、`_expression`、`_exppower`、`_shadowcolor`、`_rotation`、`_Cutoff`）|
| **没有的** | **任何 `_Alpha`／`_AlphaOption*`**；**任何 `_LineWidth`／`_linewidthG`／`__OK_OutlineWidth`** ⇒ **虹膜吃不到描边** |
| `_Cutoff` | 宣告（预设 0.5）而 **在 program 的 79 行里一次都没出现** ⇒ **宣告而不读** |
| 输出 alpha 的式子 | `o0.w = max( _expression.a×_exppower , max( _MainTex.a , max(overtex2.a·oc2.w, overtex1.a·oc1.w)×_isHighLight ) )` ⇒ **逐像素，没有标量 alpha** |
| **`_exppower`** | **十二张卡全部 0.0** ⇒ **上面那个式子的第一项恆为 0** ⇒ 实际是 `o0.w = max( _MainTex.a , max(overtex2.a·oc2.w, overtex1.a·oc1.w) )` ⇒ **一个被常数关掉的项，下一个人不必再追它**（而它与 `_Cutoff` 是邻居：**一个是没人读，一个是读了但乘以 0**）|
| **`_isHighLight`** | **十二张卡全部 1.0**；而原作那一侧的 keyword 也带 `_ISHIGHLIGHT_ON` ⇒ **两侧都开** ⇒ **「随卡变化」与「一侧有一侧没有」两支都排除**；**而「同一个特徵、不同的幅度／形狀」未查**（keyword 只说开或关，不说多亮、多大、在哪里）⇒ **那是一个具名缺口，不是一个阴性** |
| c12 的材质身分 | 材质名 **`Iris`**，不是 `cf_m_hitomi_00` ⇒ **另一个资产（多半来自 mod）**；**而值完全一样**（floats 863 字元、colors 30 字元逐字相同）⇒ **所以它是「另一个母体」是因为**资产身分**，不是因为参数不同** |
| `_shadowcolor` 的 shader 预设 | (0.62982, 0.64033, 0.74700, 1.0)；而**卡录进来的值** c08／c01／c12 都是 [0.8144706, 0.8500516, 0.9019608] |

⇒ **而这张表的用法**：**凡要据一个宣告的属性推论，先确认它在 program 里出现过**（一次 grep，今晚救下两条推论：
`_Cutoff` 与 `_EyeRotations`）；**凡要比两张卡的同一个量，先看这张表里有没有一项已经解释了那个差。**

## A 线交棒时的两个具名未驗（2026-12-12 收尾，接手时的起点）

1. **共用材质那条路（ForgeEye 走的）自己的档里没有 `const float UVFlip`** ⇒ 它的前言不知道从哪来，而**那正好是我们唯一在乎的那一支**。八个 builder（`KKForgeAlpha.cpp:164`、`KKForgeItem.cpp:139`、`KKForgeOpaque.cpp:141`、`KKMainItemPlus.cpp:141`、`KKMainOpaquePlus.cpp:153`、`KKNativeSkin.cpp:52`、`KKRuntimeOutlineVertex.cpp:93`、`OKStudioSky.cpp:421`）全部写 `=1.0` ⇒ **八比八是归纳，不是那一支的观测**。紧的三分法（三支都是 grep）：①共用那条路上另有定义 ②ForgeEye 的 program 根本不引用它 ③编译失败 —— 而③不成立，因为它画得出来。
2. **而那个 masked return 改写的条件**：**已答，不再是未驗** ⇒ `Tools\GpuPoseAudit\Source\GpuPoseAudit\PrepareRuntimeSharedMaterial.cpp:297` ＝ `if(!Translucent) Program.ReplaceInline(TEXT("return o0;"), TEXT("return float4(o0.rgb,1.0);"));` ⇒ **条件就是「非 translucent」，没有执行期闸**；而 ForgeEye 不在 `KKRuntimeSharedMaterial.cpp:784` 的 translucent 範围、`:878` 给它 `BLEND_Masked` ⇒ **opacity 恆为 1 ⇒ 什麼都不裁** ⇒ 那三个 alpha 全 0 却照样画出来的矛盾**解掉**，而 c07 的洞与 L02 的灰 125 远组是同一个机制。
   - **而这一笔的两个教训比它本身重要**：①我前一次「全树只有 2 命中」只扫了 `Plugins`，而那个建造器在 `Tools/GpuPoseAudit` ⇒ **一个 grep 的範围就是它的母体，没报母体的 0 会变成结论**（今晚第三次）；②**`Docs/ERROR_LOG.md:25364`／`:23527`／`:24006`／`:1152` 早就各记着这件事** ⇒ 问「我方为什麼这样」之前先搜那份纪录，它是我们自己的反编译。
## 2026-12-14 眼白深度偏移：那个 50 mm 的阳性对照把「没接上」与「轴错」分开

| 讀數 | 来源 |
|---|---|
| **夹击的两端不分开，而那**不是**「旋钮没接上」** | 基线（深度开、偏移 0）对 **+0.3 mm** ＝ `changed_px` **5,818**、最差格子 mean 209.9 @(744,672)；对 **−0.3 mm** ＝ **5,799**、mean 209.9 **@(744,672)** ⇒ **符号翻过来只动 19 个像素、最差格子同一个**。照「两端都没出现 ⇒ 旋钮没接上」本该回头查旋钮 —— 而真相是第三种。 |
| **那行诊断响了，但它作用在别的量上** | `OK eye white depth offset part=13 cf_Ohitomi_R mm=-0.300 **delta=X=0.030**` ⇒ 碼跑到了、值也送进去了，**但那个轴不是朝前**。而把它救出来的是**诊断印了 `delta` 这一栏**：送进去的 mm 是意图，印出来的 delta 才是事实。 |
| **而换成 `GetActorForwardVector()` 之後 delta **还是** `X=0.030`** | ⇒ 两者同轴 ⇒ **换了名字没换轴**，一次建置＋两趟拍摄白跑。 |
| **50 mm 的阳性对照（离退化值最远）一趟就说出答案** | `changed_px` **5,818 → 12,054**（mean 0.72 → 1.13），而对照图 `diff_big.png` 显示那个形狀**往侧边滑**（黑楔左移、轮廓左偏）⇒ **①旋钮是活的 ②X 是左右轴 ③0.3 mm 的侧移是次像素** ⇒ **「没接上」与「接上了但轴错」长得一模一样，而分开它们只花一趟。** |
| **换拍摄工具就要重拍基线** | 上一轮手改 ini 拍的是 1280×720，`Tools\shoot_card_face.lua` 拍的是 1600×1000 ⇒ `image_diff` 直接以 `sizes differ` 拒绝。**这次是器具挡住了我**；若两张尺寸相同而设定不同，同样的落差会变成一个看起来正常的假读數。 |

**而一个结构问题（不是运气）**：三次建置被挡（pid 4464／5864／62172，都是 e-dreamui 的编辑器）⇒ **slot 机制允许两个持有者同时在场，而这棵树的 DLL 与 Live Coding 一次只容得下一个建置者** ⇒ `claim --wait` 解不了它（我领到了 slot，挡我的是另一个 slot 的持有者）。协调者已认下这是调度错并排开；工具层面另算。

**下一步（未做）**：`AXIS=Y` 的 50 mm 阳性对照 —— **要先确认画面是往前后动（形狀变、不是整体滑动）**，确认了才回到 ±0.3 定符号，否则符号是猜的 → 再跑 0.1／0.3／0.6 夹击 → 过判准才跑 c08／c12。