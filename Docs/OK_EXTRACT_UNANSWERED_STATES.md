# ok-extract 的「我们答不出来」状态清单（2026-12-08）

用途是**让结案条件的第二半有分母**：在这之前我们知道「有几种状态」，不知道「有几种到得了使用者眼前」。
**这份表不为任何一列落刀。**

每一列三栏：**1** 那个状态是什么（`档:行`）／**2** 它进不进得了使用者看得到的那份清单（读出来的）／
**3** 在 101 张 OK 卡上发生几次（带分母）。

---

## 第 2 栏是读出来的，不是从「它有印 log」推的

使用者看得到的那份清单只有一个入口：`outfit_gaps.rs` 的 `remember(key,row)`（`:122`）⇒
`EMPTY_SLOTS`（`:107`）⇒ `pub fn empty_slots()`（`:234`），消费者是 `oklib.rs:4015`
（`OKCARD missing <row>`）与 `oklib.rs:4130`（写进卡片的 `missing=` 栏）。
进得去的只有六个 reporter 与 `log()`：`report_empty_slot`（`:132`）、`report_vanilla_stand_in`（`:144`）、
`report_missing_mod_part`（`:159`）、`report_missing_mod_texture`（`:178`）、
`report_me_shader_list_unavailable`（`:199`）、`report_cross_category`（`:221`）、`log`（`:240`）。
非测试码里呼叫它们的地方**一共 11 处**（扫 `outfit_gaps::report_`）：`accessories.rs:370`、
`accessory_extract.rs:101`、`catalog_textures.rs:917`、`:919`、`extract.rs:1954`、`:2098`、`:2104`、
`:2198`、`push.rs:863`、`:873`、`:876`。

**只走 `eprintln!` 或 `crate::profile::line` 的，不在那份清单里。** `profile::line`（`profile.rs:57`）
的名字看起来像有闸门，而它是**无条件的** eprintln ＋ `ffi_log` ⇒ 它到得了读卡器的 log，
**而 log 不是那份清单**。

所以第 2 栏有三个值：

| 值 | 意思 |
|---|---|
| **清单** | 进 `empty_slots()` ⇒ 卡片的 `missing=` 与 `OKCARD missing` 那一行 |
| **开不了卡** | `okstrict.rs` 的 `Strict::gaps()`（`:47`）⇒ 开卡直接失败（level 2，自己会大声） |
| **只有 log** | stderr ＋ `ffi_log`。读卡器的 log 里有，使用者那份清单里没有 |

`outfit_gaps.rs:98-106` 的注解把前两层的分工写下来了。

## 第 3 栏量的是什么

`ok_cards.lua verify Content\CharacterCards\CrowdAPNG`（101 张 OK 卡，每张新行程、空暂存、无快取，
每套服装严格开，只靠 `okLc`／`okLt` ＋共用资源，`X:/NoGame`）——**那就是出货路径**。
两个阶段：`--oklib strict-check` 与 `--oklib outfit-gaps`，捕获到的 `ok-extract:` 行
**601656 行／202 个 card-phase 段／101 张卡**（`verify: 101 cards, 3 failed, 73 outfits lack items
(26 severe)`）。`lines` 是行数（一张卡 7 套服装 × 2 阶段，所以行数远大于部件数），
`cards` 是出现过那一行的卡数，分母 101。

**这个族群是 KKS 世代的 crowd 卡，不是那 12 张 KK 卡。** 几列的 0 是「这个族群没有那个状态」，
不是「不会发生」——逐列注明。

---

## A. 进得了 `empty_slots()`（清单）

| # | 状态（`档:行`） | 第 2 栏 | 101 张上 |
|---|---|---|---|
| A1 | 槽要了东西而什么都没做出来 `outfit_gaps.rs:132`（＋同键的 `log` `:240`） | 清单 | **214 行／27 张** |
| A2 | mod 没装而穿了同 id 的原版件 `:144` | 清单 | 0 行／0 张 |
| A3 | mod 没装而 id 是原版件 ⇒ 部件脱掉（照原作）`:159` | 清单 | **14 行／7 张** |
| A4 | mod 没装而那个 id 哪一类都没有 ⇒ 什么都不画 `:178` | 清单 | 0 行／0 张 |
| A5 | 这一代的 ME 注册清单拿不到 ⇒ 卡片的 shader 切换**没检查就接受** `:199` | 清单 | **0 行／0 张，而它有活性证明**：同族的 `me shader list generation=` **84 张**解析到清单（KKS、41 条、`from=<库>\kks_decomp\…`）⇒ 这个 0 是「没有发生」，不是「没装仪器」 |
| A6 | 那个 id 只有别的分类有 ⇒ 号码碰撞，不穿 `:221` | 清单 | **30 行／15 张** |

A5 要补一句：这个 reporter 的 doc 原本写「基础库两代的清单都没有 ⇒ 开 OK 卡不带游戏走的正是这条，
那是出货路径」。**量下来是反的**（84 张解析到、0 行发火），而那个 xml 既不在库的磁碟上也不在
`sources.okidx` ⇒ 排除法剩下**卡片自己的 pack**（转换时读过、录了进去）⇒ 它是**逐卡的性质**：
在没有 decomp 树的机器上转的卡才会走这条。注解已改（`Docs/ERROR_LOG.md` 2026-12-08 第九条）。

## B. 只有 log（**不在**那份清单里）

印出点全部是无闸门的 `eprintln!`／`profile::line`，所以这些 0 是这个族群上的读数。

| # | 状态（`档:行`） | 101 张上 |
|---|---|---|
| B1 | UncensorSelector 的 Random 身体解析不出 ⇒ **留原版身体** `mods.rs:1717` | 0／0 |
| B2 | 卡片／设定指定的身体不在已装的身体里 ⇒ 留原版 `mods.rs:1718` | 0／0 |
| B3 | 选了原版男体 prefab `p_cm_body_00` `extract.rs:3086` | 1／1（C018） |
| B4 | `exType` 我们不支援 ⇒ 当成普通男性画 `extract.rs:29`（由 `:216` 印） | 0／0（这个族群没有 ex 男卡） |
| B5 | 身体的 detail normal 那个 id 拿不到 `extract.rs:888` | **810／19** |
| B6 | 头部 prefab 没有 `cf_O_face` ⇒ 用原版 `p_cf_head_00` `extract.rs:1260` | 0／0 |
| B7 | 脸部合成失败 ⇒ 退回肤色 `extract.rs:1454` | 0／0 |
| B8 | 要了 FACE_FIXES 而找不到覆写 `extract.rs:3060` | 0／0 |
| B9 | 头的 KKEx resolve 没有列 ⇒ 用预设头 `extract.rs:3175` | 0／0 |
| B10 | 头的 ShapeAnime 资产不在 `extract.rs:3259` | 0／0 |
| B11 | 没有头部骨架 `extract.rs:298` | 0／0 |
| B12 | 没有独立的生殖部件网格 ⇒ 显示开关没东西可切 `extract.rs:1168` | 42／1（C018） |
| B13 | `_rimV`：一个 shader bundle 都没开 ⇒ `rim=None` 是「什么都没读」`accessories.rs:405` | 0／0 |
| B14 | ME shader 扣在 2026-12-07 之前的行为（`ME_SHADER_HELD`）`accessories.rs:456` | **32／28** |
| B15 | ME 的 MainTex 整槽 fallback 走到 `material_editor.rs:221` | **未量（见 C 组）** |
| B16 | 目录查不到（`catalog miss`）`catalog_textures.rs:959` | **6402／87** |
| B17 | KCOX 的 component renderer map 解析不到 `catalog_textures.rs:446` | 0／0 |
| B18 | 衣服 GPU 烘焙失败 ⇒ 退 CPU `catalog_textures.rs:201` | 42／17（同族正面对照 `native clothes GPU bake` **3277／101**） |
| B19 | 脸部贴图拿不到 `face_texture.rs:239` | 0／0 |
| B20 | 妆容的资产／列／mod 拿不到 `face_texture.rs:700`／`:704`／`:708` | 0／0／0 |
| B21 | 眼线阴影材质 slot1 没有 ⇒ 复制 stroke 改名顶上 `head_body.rs:119` | 0／0 |
| B22 | 这颗头不走 eye draw `head_body.rs:24` | 84／1（C094） |
| B23 | SexFaces 顶点数不合／来源 morph 拿不到 `lib.rs:1089`／`:1100` | 252／2（C061、C062）／0 |
| B24 | **ERROR** KKEx 指名的列不在 ⇒ 跳过（不退回原版同名件）`push.rs:851` | **163／2**（C004、C012） |
| B25 | 单配件重建退回整张重建 `portable.rs:428`／`:440` | 0／0 |
| B26 | 网格解码失败 `unity/mesh_decode.rs:810` | 0／0 |
| B27 | 网格被省略（顶点／索引 < 3；位置全零）`unity/mesh_decode.rs:923`／`:927` | 0／0 |
| B28 | 外部 Mesh 的 FileID 无效 `unity/prefabs.rs:444` | 0／0 |
| B29 | MonoScript 无效／解析不到（没有 local-ID fallback）`unity/references.rs:85`／`:100` | 0／0 |
| B30 | 法线来源的 GPU readback 失败 `unity.rs:5733` | 0／0 |
| B31 | Ver02 的 references／parameter 数不支援 `dbone/ver02.rs:132` | 0／0 |
| B32 | okmodel 这条路不支援那个 ME shader ⇒ 留原来的 `okmodel_view.rs:70` | 0／0 |
| B33 | 原生脸部合成 GPU 失败 `face_create_source.rs:181` | 0／0 |
| B34 | 某张贴图在那个 bundle 里找不到 `clothes_texture.rs:1316` | **43／21，而 43 行全部带「基础库没有那个 bundle 的内容、这里也没装游戏」那一句** ⇒ 21 张卡有一张遮罩是库没转进来的 |
| B35 | mod 没装 ⇒ 原作那一槽是 null 而**我们留着 prefab 自己的**（明写未改）`head_body.rs:415` | 0／0 |
| B36 | 头发的列拿不到 ⇒ 用遊戲的预设发型（照 `ChaControl` 的 `defId`）`extract.rs:2130` `fallback=true` | 42／1（C011） |

**B37~B39 是「我们刻意不问」而且照原作**，列在这里是为了不被下一个人当成缺口：

| # | 状态 | 101 张上 |
|---|---|---|
| B37 | 跳过 dummy 部件（配件 `extract.rs:1969`／头发 `:2110`） | 1134／27、**15366／99** |
| B38 | `rendAlpha` 且 alpha=0 ⇒ 原作关掉那个 renderer `accessories.rs:1218` | 108／1（C016） |
| B39 | ME 把这个网格藏起来 ⇒ 不画 `push.rs:738` | **12226／65** |

## C. 被 env 闸门关着 ⇒ 这一趟**未量**（它们的 0 不是读数）

| # | 状态（`档:行`） | 闸门 |
|---|---|---|
| C1 | 衣服没有列的 MainTex `extract.rs:2370` | `OK_DIAG` |
| C2 | KK 卡的 Status block 跳过（照原作）`card.rs:2650` | `OK_DIAG` |
| C3 | 头发的 resolve 明细 `extract.rs:2040` | `OK_DIAG` |
| C4 | ME 关掉的 renderer 数 `card.rs:643` | `card_diagnostics_enabled()` |
| C5 | `strip_all` 的 memo miss `mods.rs:136` | `OK_PROFILE` |
| C6 | 严格开卡的 gap 来源 `okstrict.rs:118` | `OK_STRICT_TRACE` |
| B15 | ME MainTex 整槽 fallback `material_editor.rs:221` | `OK_HAIR_PREDICATE`（`push.rs` 的 `hair_predicate_log()`） |

B15 是这条规矩自己咬人的例子：同一个仪器在 verify121（设了那个变数）量到 **73171 行**，
在这一趟印 **0 行**，而我的 tally 没有「闸门」那一栏 ⇒ 那个 0 长得和「不再发火」一模一样。

## D. 不说话的那一类（字面扫描按构造抓不到）

`unwrap_or`／`or_else`／`?` 把 `None` 变成一个值而一个字都不印：扫到 **3599 ＋ 1168** 个候选，
**这一类不能靠扫 needle 列举**。两个**具名**的例子证明它存在：

- `card.rs:2630` `info.sex = map_get(&val,"sex").map(as_i32).unwrap_or(info.sex)`，而那个预设是
  `card.rs:2505` 的 **1（女）** ⇒ 一张没有 `sex` 栏的卡**静静地当成女卡**。
  （限定：KK／KKS 写出来的卡一定有这个栏位 ⇒ 来源没有「栏位缺席」这个状态 ⇒ 这是我们的选择，不是分歧。）
- `accessories.rs:323` `let Ok(xml) = …default.xml else { continue }`
  ⇒ **哪一代的清单读不到，这个 `continue` 不说**；只有两代都读不到时 `:369` 才说一句（并报进清单）
  ⇒「一代读得到、另一代读不到」今天是**静默的**。

---

## E. 读到了而丢掉：我们带走的比来源说的少

和 D 组不同——这里**没有缺口、没有 fallback、没有一个 `None`**。来源答得出来，我们问到了，
而我们保留的那个型别装不下它 ⇒ 下游永远答不出那个数。这一类**在任何「答不出来」的扫描上
都看不见**，因为它一行 log 都不该有：程式照自己的型别正确地做完了。

这一组有**两个子形状**，分开记，因为修法不同：

- **(i) 读到了而没带走**：来源有一个值，我们保留的型别只装得下它的一部分（E1）。
- **(ii) 带走了而没人读**：值一路送到底，而终点没有任何消费者（E2、E3）。

| # | 子形状 | 状态 | 消费者 | 装不下／到不了什么 |
|---|---|---|---|---|
| E1 | (i) | `_rimV` 只带宣告，不带值 | `material_has_rim_property` → `apply_material_editor_remove_rim` | `Option<bool>` 装不下 `0.75`；只问「有没有」 |
| E2 | (ii) | `_NormalDetail`：绑给一个没人取样的槽 | **没有**（量到） | 整份 detail normal；**在 82/101 张上它是唯一的路 ⇒ 那一层没被套上**（已升级成缺陷） |
| E3 | (ii) | `_EyeRotations`：绑给一个没人取样的参数 | **没有**（量到）——而同一份资料另有一条到得了的路 | 那个**参数绑定**到不了画面；资料本身不丢 |

第 3 栏（在 101 张 OK 卡上几次）：E1 跟着 ME shader 切换走（`L3 me shader switch` 56944 行／84 张
是它的上界，而其中宣告 `_rimV` 的那几支没有逐支数）；E2 跟着「身体有 detail normal」走；
E3 **每一个部件一次**（无条件绑）。这三列都不是缺陷，所以没有为它们落刀。

`shader_has_rim: Option<bool>`（`accessories.rs` 的 `_rimV` 读）是一个**宣告**：
`Some(true)`＝「这支 shader 有这个 property」。消费者只有
`clothes_texture.rs:1118 material_has_rim_property` → `:1078` `apply_material_editor_remove_rim`
（照 ME 的 RemoveRim），它只问有没有 ⇒ **值一路到不了任何地方**。
而来源那一侧是有值的：装好的 KK bundle 替 `Shader Forge/main_alpha` 宣告 **`_rimV = 0.75`**
（2026-12-08 oracle `the_kk_shader_bundle_declares_rimv_as_the_reference_reads_it` 从同一份 bundle
读出同一个数；读的是 `m_ParsedForm.m_PropInfo.m_Props` 的 `m_DefValue`，R=预设／G=最小／B=最大）。

**今天这一列不是缺陷，是一个有界的损失**：没有人用那个数，所以没有画面会因此错。
它要立成一列的理由是另一个——哪天有人要「照来源的 rim 强度画」，
他会看到我们「已经在读 `_rimV`」而据此以为资料在手上，**而我们手上只有一个 bool**。
（同一天的教训：B 线读到 `main_hair = 0.5` 是**材质值**，而装好的 bundle 在 `main_hair` 上
宣告的是 0.75 ⇒ **宣告预设与材质值是两个量**，这一列只说宣告那一个。）

### E2：`_NormalDetail`

身体的 detail normal 在 `extract.rs` 同时进两个地方：`shader_textures["_NormalMapDetail"]`
（`:1056`，shader 真正取样的那个名字）与专用栏位 `part.normal_detail`（`:1065`）。
UE 那一侧 `KKRuntimeMaterial.cpp:325` 把专用栏位绑成 **`_NormalDetail`**（带 `Linear=true`），
而**没有任何 binding 表宣告这个名字**——每一支皮肤 shader 取样的都是 `_NormalMapDetail`
（`KKUTSBindings.inl:167`、`KKUSSBindings.inl:80`、`ForgeSkinBindings.inl:54`、
`KoikanoSkinBindings.inl:70`；`KKRuntimeSharedMaterial.cpp:350-351` 只把 `_NormalDetail_ST`／
`_NormalDetailScale` 对应过去，**不含贴图**）⇒ 那一份线性的位元**不进画面**。

**它今天无害，而它曾经有害过一次**：直到 2026-12-08，shader 取样的那个槽**没有纪录**
⇒ 泛用回圈的预设把它当 sRGB ⇒ UE 对一份不是 gamma 编码的位元再 de-gamma 一次
（`9af22bc0d` 的回归）。补纪录那一刀（`952ba2471`）修的是取样的那一个，
而 `_NormalDetail` 这一份仍然绑在没人取样的名字上。
⇒ 立成一列的理由：**「我们有送线性的那一份」这句话是真的，而它没有用**，
而一个槽名要能指回「哪一支 shader 的哪一行取样它」——指不回去的，和没送一样。

**而「无害」那两个字在 2026-12-08 当天就被量掉了（更正，这一列升级成缺陷）：**

机制是一张**名字对应表**，`KKRuntimeSharedMaterial.cpp:350-351`：
`Keys[]` 是我们 ABI 的名字、`Targets[]` 是 shader 的名字，
而 `_NormalDetailScale → _DetailNormalMapScale`、`_NormalDetail_ST → _NormalMapDetail_ST`
**两个同伴都在表上，贴图自己不在** ⇒ 比例与 ST 翻译得过去，贴图翻不过去。

身体的 detail normal 有**两个落点**，而一张卡走哪一个由身体的 shader 家族决定：
- `shader_textures["_NormalMapDetail"]`（`extract.rs:1056`，**条件是身体材质是 KKUSS／KKUTS**）
  ⇒ shader 真的取样的那个名字 ⇒ (a) 那一刀修的是它的旗标。
- `part.normal_detail`（`:1065`，**无条件**）⇒ 绑成 `_NormalDetail` ⇒ 没有人取样。

101 张 OK 卡（KKS crowd）上量到：`part.normal_detail` 有值的 **3432 个身体部件／82 个段落**，
而 **`_NormalMapDetail` 纪录 0 个身体部件、`extract.rs` 的写入 0 行**
（同趟 `push.rs:527` 写了 568 次给衣服／配件 ⇒ needle 与仪器都是活的，1150050 行 OKTEXSET）
⇒ **这个族群的身体一个都不走第一个落点**，只走那个死掉的名字
⇒ 而 shader 那一侧 `_NormalMapDetail` 宣告的预设是 **`bump`**（平坦法线，
`ForgeSkinBindings.inl:77`、`KKUSSBindings.inl:104`、`KKUTSBindings.inl:294` 都是）
⇒ **我们有那张图、而身体的 detail normal 根本没有被套上**，在 82/101 张上。

**三个交叉检查**（量到的，不是推的）：
1. **帐对得上**：身体部件 **4242** 个，其中 `_NormalMapDetail` **3432** ＋
   `body normal detail unavailable` **810** ＝ **4242** ⇒ 每一个身体部件要么有那张图、
   要么印了「拿不到」，没有第三种。
2. **一个部件只有一条线**：`note_part_textures` 把专用栏位（`:540`）与 `shader_textures`
   （`:546`）**印成同一个格式** ⇒ 那 3432 行本身说不出来自哪一个集合。而 3432 < 4242
   （不是 2×）⇒ **一个部件只有一条**；再加上「`_NormalMapDetail` 纪录 0 个身体部件」而
   (a) 之后那个 insert 与它的纪录是**同一个条件、同一段** ⇒ 来自专用栏位。
3. **张数是逐卡数的，不是段落数**：82 张有、19 张印「拿不到」、82 ＋ 19 ＝ 101、**没有重叠**
   （`sections=` 那一栏是按卡名分组的，但这一笔是另外逐卡数出来的）。

**而来源那一侧也要有一笔，否则这只是「我们和自己不一致」**：
`ChaControl.ChangeSettingBodyDetail` 把清单的 normal／line detail 指给 draw 材质、接着设
`DetailNormalMapScale`（`extract.rs:846-847` 的注解记着这条，而那是移植它的时候读的），
而 `ForgeSkinBindings.inl:54` 宣告 `_NormalMapDetail`、`:77` 给它预设 `bump`
—— **那张宣告是从原作 shader 抽出来的** ⇒ 原作那一侧取样它、也会被指定一张
⇒ 我们这一侧有图而槽是空的，**是分歧，不是口味**。

**分层写**：「表上没有贴图」「两个落点」「3432／0」「预设是 bump」都是**量到的**；
而「所以画面上那一层不见了」是**推论**——`_NormalDetail` 在 6741 个文字档里 1 个出现点
（就是它自己那行 `Add`）、85614 个 `.uasset` 里 0 个，所以推论很强，
**而画面那一半要 B 线确认**。修法在 UE 侧（把贴图加进那张对应表，或让两个落点都写取样的那个名字）
⇒ 不是我这条线的刀，交协调者。

### E3：`_EyeRotations`

`KKRuntimeMaterial.cpp:262` 把 `V.eye_rotations[0..2]`（ABI 的 `float eye_rotations[3]`，
`ffi.rs:1439`／`ok_extract.h:370`，来源是 `eye_draw.rotations`）绑成材质参数 `_EyeRotations`
⇒ **没有任何东西取样这个名字**（量到，范围见下；而 `Bindings.inl` 里连一个带 `rot` 的宣告都没有）。

**而这一列比 E2 弱，要写清楚**：同一份三个浮点数**另有一条到得了画面的路** ——
`KKPreviewActor.cpp:6658` 把它抄进 `ShadowParams.EyeRotations`（眼睛贴图那条）
⇒ **资料没有丢**，死掉的只是那个参数绑定。它今天的成本和 E2 一样：
让「我们把眼睛的旋转送给材质了」这句话成立而无用。

### 这一组是怎么扫出来的（范围，以及它抓不到的）

**问题**：我们送出去的每一个槽名／参数名，能不能指回一个取样它的地方。三个族群，逐个扫：

1. **OURS**＝`ok-extract` 写进 `shader_textures`／`shader_extra_textures`／`runtime_textures` 的名字
   —— 220 个 `.rs`、**59 个字面量命中、21 个相异名字**。
   **这个扫描按构造看不见用变数当键的写入**（`push.rs:518` 的 `for name in [...]`
   ⇒ `mark_native_runtime_normal_texture(&mut mesh, name)`）⇒ 它要配一份**执行期的写入者标签**
   （`OK_TEXSET` 的 `at=档:行`），而那正是同日纠正一句错话的东西（ERROR_LOG）。
2. **UEBIND**＝`KKRuntimeMaterial.cpp`／`KKRuntimeSharedMaterial.cpp` 的 `Add(TEXT("…"))`
   —— **23 个相异名字**。
3. **DECL**＝任何 `*Bindings.inl` 宣告的名字 —— 65 个档、**375 个相异名字**。

OURS 有 9 个、UEBIND 有 5 个不在 DECL 里。**而 DECL 只涵盖移植过来的 KK shader 家族**
⇒ 对我们自己的 UE 材质（`M_Forge*`、okmodel 那条）来说那是**错的族群**，它的 0 不是证据
⇒ 再扫两层：**6741 个 UE 侧文字档**（`.cpp .h .hpp .inl .usf .ush .cs .ini .json .lua .txt`
—— 副档名列白咬过人，`.inl` 一定要在里面）与 **85614 个 `.uasset`／`.umap`（34.3 GiB，
参数名在二进位档里是明文 FName）**。

`.uasset` 那一层的**正控是决定性的**：`_AlphaMask` 在 **2024** 个档里、`_MainTex` **3764**、
`_NormalMapDetail` **251**（`M_ForgeSkin`、`M_KKUSS`、`M_KoikanoSkin`、`M_XukmiItem`…）
⇒ **材质图确实是这些名字的消费者族群** ⇒ 候选在那里的 0 才算一笔读数。
而 `_NormalDetail` **0 个档**、`_EyeRotations` **0 个档** ⇒ E2、E3 成立。

**近似命中，逐笔写明为什么不算**（都有具名消费者，只是不在 `Bindings.inl` 那个族群里）：
`_DetailAlbedoMap`（`KKPreviewActor.cpp:6603`）、`_OKLightmap`（`:6475`）、
`_OKLightmapDirection`（`:6483`）、`_OKReflection`（`:6573`）、`_OKSkyCube`（`:4828`）、
`_RoughnessMap`／`_MetallicMap`（`:6763`，PBR 头发那条）
⇒ 它们走的是我们自己的 UE 材质，不是移植的 shader 家族。
`__OK_RuntimeMaterialSchema`／`__OK_RuntimeMaterialFamily`／`__OK_OutlineApprox` 是我们自己的记帐
参数，由 `GetScalarParameterValue` 读回（`KKRuntimeSharedMaterial.cpp:435/446`、
`OKCrowdRuntimeShadow.inl:20`）。`_OKSourceNormalMap`／`_OKSourceNormalMapDetail` 在 UE 侧
**0 个出现点而那是按设计如此**（Rust 内部的来源纪录，本来就不跨 ABI）——
**一个按设计如此的键，它的 0 命中和一个悬空的键长得一模一样**，所以这两笔要写出来。

**(i) 那个子形状目前只有 E1**：扫 13 个 `Option<bool>` 栏位，其余 12 个在来源那一侧本来就是
布尔（`display_penis`／`visible`／`light_enable`／`renderer_skinned`…），
而 `unity.rs:4063` 的 `srgb = tex.color_space != 0` 对一个 enum 来说装得下
⇒ **在我扫过的这个范围里，(i) 只有一列**。没有为了凑数去立第二列。

---

## 扫描的范围，与它抓不到的

范围：`Tools/ok-extract/src`，**220 个 `.rs`、16 个目录、162740 行**（Lua 递归走访）
⇒ 任何「没有」都是「我走过的这 220 个档里没有」。needle 一律**纯字串**比对
（Lua pattern 的 `-` 是懒惰量词：`ok-extract: ` 当 pattern 用会 0 命中，而那和「不存在」长得一样）。

逐族候选数（含注解与测试）：`note_` 100／`unavailable` 34／`fallback` 378／`keeping base mesh` 1／
`unresolved` 36／`accepted without` 2／`held` 116／`miss`（含 missing／mismatch）889／`instead` 204／
`stand-in` 17／`cannot` 268／`unknown` 85／`default` 2762／`unwrap_or` 3599／`or_else` 1168／
`outfit_gaps::report_` 12（11 个呼叫点＋1 行注解）／`empty_slots` 19／
**`ok-extract:` 541（110 在 `mod tests` 之后 ⇒ 码里 431 处会说话）**。最后那个数是这张表的活性证明。

**近似命中，逐笔写明为什么不算**：`fallback` 那 378 里绝大多数是 `gamefs::fallback_*`
（`gamefs.rs:219-470`、`:1107`、`:1392`…）——那是「除了基础库还可以读哪个安装」，不是答不出来的状态；
`card.rs:748-778` 的 `pushup_shape(v, fallback)` 是参数名；`cardbake.rs` 的 `Entry::fallback` 是栏位名。
`held` 那 116 里只有 `ME_SHADER_HELD` 那一支是状态。

**抓不到的两类**：D 组（不靠字面量的静默预设），以及 C 组（被闸门关着的行——闸门本身扫得出来）。
