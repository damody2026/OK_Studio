# A 线（KK 卡相容／`Tools/ok-extract`）的读数，2026-12-08

这些条目本来要写进 [Docs/ERROR_LOG.md](ERROR_LOG.md)，而取样时那个 path 上有**另一条线未提交的
28 行**（标题「一个 `cmd | grep > file` 的空档案，和『还在编译』『在跑那个慢的』『grep 还没 flush』
长得一模一样」，不是我的）⇒ 照「一个共用档上有别人未提交的改动时不要碰它」，这一则落在这里，
那个 path 乾净之后再并回 `ERROR_LOG.md`。判「谁还占着」看的是 `+## ` 的标题，不是行数。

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
