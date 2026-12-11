# 原作／外挂九条痛点对到本专案（2026-12-07）

**资料来源**：使用者 2026-12-07 丢来的一张截图，是一位原作重度使用者列的九条痛点。环境是
**基于 madevil 环境的旧 g 大包（2025.1.28）＋部分魔改的 KK1，kkapi 1.4.2.1.1，bp 环境没动**。
使用者自己的备注：「大多是插件功能问题，kk 本体的问题更多还是在优化占用和加载速度上」。

**这份文件描述的是原作那个环境，不是本专案的缺陷回报。** 九条里有几条我们已经做了一半或做完，
有几条按构造在我们这边根本不成立。

**本轮只有计画，没有任何实作**（使用者明说「先不要做」）：没有改任何程式、没有落刀、没有建置。
这一份只提交 `Docs/PAIN_POINTS_PLAN_20261207.md` 这一个新档。

**引用规矩**：行号都是读出来的，并注明是哪一棵树／哪一份 decomp。
KK decomp＝`F:\Koikatsu\Koikatsu1\Koikatu\kk_decomp`，KKS decomp＝`D:\KoikatuSunshinezz\kks_decomp`，
我们的树是 E（`E:\OpenKoikatsu`）。读不出来的一律写「**未读**」，不推。

---

> ## 这条线的范围：**「原作有、我们没有」的缺口已经清空了**（2026-12-11）
>
> 这九条痛点里，**凡是「原作做得到、我们做不到」的，都已经做完或结案**。
> 剩下的三格**都不是相容性缺口**：
>
> | 剩下的 | 为什么不做（或要你决定） |
> |---|---|
> | **饰品挂到衣服骨**（#8a 的一部分） | **原作也做不到** ⇒ 这是新增功能，列在 §10.5 等你决定 |
> | **在画面上直接改碰撞**（#5 第二步） | **原作没有这个介面** ⇒ 新增功能，列在 §10.5 等你决定 |
> | **材质复制贴上的窗、「新增一套服装」的按钮** | 核心都做好了，**而做这个窗等於替你挑一个预设**（贴上时要不要清掉旧的那几列、新的一套从哪里来）⇒ 等你说要哪一种，再做 |
>
> **支撑这一句的读数**：原作里一个饰品的「父」只能是那 54 个挂接点
> （`ChaReference.cs` 的 `RefObjKey` 共 138 个名字，其余 84 个是身体与脸部的物件，
> 例如 `HeadParent`、`ObjFace`、`k_f_handL_00`）
> ⇒ **一个衣服骨都没有，一个饰品骨都没有。**
>
> ⇒ 所以这条线**不是「做不完」，是「原作那一侧已经问完了」** ——
> 接下来做什么，是「要不要加新功能」的问题，而那是你的决定，不是我们的。

## 0. 一张表

| # | 痛点 | 我们这侧现在 | 要做什么 | 成本 | 优先 |
|---|---|---|---|---|---|
| 1 | 装 mod 必须开关游戏 | **一半**：捏人素材目录有即时监看；开卡那条走 `mods_index.db`，只有 CLI 能重建，而且行程内快取 | 应用内重建索引＋让行程重开索引 | M | **2** |
| 2 | ME 重置贴图不即时 | **做完了（做法不同）**：`textures_apply` 写回卡再重开卡 | 不做；只补一条守门钉住它 | S | 8 |
| 3 | ME 材质复制贴上是「添加」 | **没有**这个功能（我们没有「复制材质编辑」这个动作） | 要做就做成「覆盖」语义 | M | 7 |
| 4 | 角色饰品不能在工作室控制 | **一半**：逐栏显示／隐藏有了；改饰品本身（换件、位移、换挂点）没有 | 工作室角色面板接上既有的 appearance 写入 | M–L | **3** |
| 5 | 捏人碰撞只有滑块、没有可视化碰撞球 | **同样只有滑块**（`cf_hit_*` 一堆数值列）；整棵树 0 个 DrawDebug | 画出碰撞球／胶囊的叠加层 | M | **1** |
| 6 | 头模没有可靠的舌头骨骼 | **同样没有**：H 场景是整块舌头网格刚体搬动 | 给舌头一条自己的骨链（或明确记成不做） | L | 6 |
| 7 | 怀孕插件服装变形时不时失效 | **做完了一部分**：PregnancyPlus 7.8 的雕形已移植，身体＋私有骨架衣服都会跟着变 | 补「饰品化的衣服」那一类 | S–M | 5 |
| 8 | 饰品绑衣服／饰品骨骼、多服装槽、服装饰品化叠穿 | **分三半**：MoreAccessories 支援了；挂点清单只有 54 个 `a_n_*`；服装槽数由卡片决定、没上限 | 拆成三件各自排 | S / M / L | 4（拆） |
| 9 | 捏人滤镜绑死 | **一半**：LUT 的管线有了，工作室能选滤镜，读卡器写死一个档 | 读卡器加滤镜选择 ＋ 强度 | S | **1** |

---

## 1. 装 mod 必须要开关游戏

**1. 它在原作那边是什么**
Sideloader（BepisPlugins）在 `Awake()` 一次把 `mods/` 全部载完：
`plugins/KK_BepisPlugins/Sideloader/Sideloader/Sideloader.cs:348`（`Awake`）→ `:382`
（`LoadModsFromDirectories`）。整支外挂没有第二个载入点，所以「装了要重开」是**按构造**的，
不是哪里写坏了。

**2. 我们这侧现在有什么**
两条路，行为**不一样**，这是最要紧的一格：

- **捏人／外观素材目录（会即时更新）**：`Tools/ok-extract/src/appearance.rs:171-182` 的 `CachedCatalog`
  带一个目录监看 `watch`，`catalog()` 每次先问 `watch.changed()`；监看本体是
  `Tools/ok-extract/src/appearance/catalog_watch.rs`（Windows `ReadDirectoryChangesW`，常驻执行绪，
  注解里记了交付延迟实测 ≤2.14 ms）。目录本身由 `appearance.rs:158-170` 的 `catalog_disk` 走一次
  `all_zipmods` ＋ 每包 `catalog_from_zipmod` 建出来。**所以丢一个新 zipmod 进去，捏人的清单会自己更新，
  不必重开。**
- **开卡（不会）**：开卡的 GUID／override 一律问基础库的 `mods_index.db`
  （`Tools/ok-extract/src/modsindex.rs:28`），而那个索引**只有库建置会写**
  （`modsindex.rs:137` 的 `build` 注解明写 "library build only (`--oklib shared-ignore`), never an open"；
  CLI 入口 `Tools/ok-extract/src/oklib.rs:5066` 的 `"mods-index"`）。开卡永远不准走整棵树
  （`modsindex.rs:590` `tree_scan_forbidden`，AGENTS.md 的硬规定）。
  而且 `Db` 是**每个行程开一次就快取住**（`modsindex.rs:395` 的 `open()`，`OnceLock` 的清单；
  `Db::open` 在 `:277`）。读卡器只**读**它、从不建它
  （`Source/OpenKoikatsu/OKGalleryWidget.cpp:1312` `StartInstalledModIndex`，注解明写
  「It used to be built here … 2026-11-24」改成读库的 DB）。

⇒ **我们这边的现状是「装 mod 必须跑一次 CLI 重建索引，而且要重开读卡器」**，
在「要不要重开」这件事上和原作一样，在「还要多一个命令列步骤」上比原作差一点。

**3. 要做什么**
目标一句话：**在读卡器里装 mod 之后，不重开也能开到那个 mod 的卡。**
落点两段：
- Rust（`modsindex.rs`）：增量更新 `mods_index.db`（只读新增／改动／消失的 archive），
  并给 `open()` 一个「丢掉这个库的快取、重新开」的入口。
- UE（`Source/OpenKoikatsu/OKReaderScreen.cpp` 的 設定 › 遊戲目錄 那一页，`:3136` 的
  `ApplyFolderSetting` 旁边）：一个「重新索引 mods」按钮，走 `OKBusy`（Docs/READER_BUSY_PROGRESS.md）。
  **先不要**做成自动监看：`mods/` 有 7,000+ 包，监看到一次写入就重建会在使用者解压缩的中途开火。

**4. 成本与风险**
**M**。碰的是**三组共用**的 `Tools/ok-extract`（`modsindex.rs`）＋ `Source/`，所以改完要三方建置
（`cargo check` ＋ `--no-default-features` ＋ `OpenKoikatsu` 与 `OpenKoikatsuEditor`）。
风险：`mods_index.db` 的 schema 由写它的那支 ok-extract 决定，UE 链的 Rust 比它旧就会整个忽略索引
（AGENTS.md 已记，2026-11-27）；增量更新要**不动 schema**，否则会把那个坑再踩一次。
另一个风险：`view()`／`visible()`（`modsindex.rs:420-453`）按 `gamefs::fallback_generation()` 做记忆，
丢快取时这一层也要一起失效，否则「索引更新了而开卡还是旧答案」会长得像索引没更新。

**5. 守门长什么样**
- 正面：一个 Rust 测试，临时 `mods/` 建两包 → 建索引 → 问 GUID A 命中、GUID B 不命中 →
  **同一个行程内**丢进 B 包、呼叫重建＋丢快取 → B 命中。`catalog_watch::settle` 已经有
  （`mods.rs:302-311` 在用），拿来等交付。
- **反面测试**：同一条测试里，**不**呼叫那个「丢快取」入口 ⇒ B 必须**仍然不命中**。
  没有这一臂，「它本来就会命中」和「我们的重建生效了」长得一模一样。
- 第二道：增量重建后的 DB 与整库重建的 DB，`archive`／`guid`／`override` 三张表逐列相同（带分母：列数）。
  反面：故意漏掉一包 ⇒ 列数不等 ⇒ FAILED。

---

## 2. ME 重置贴图不能即时反馈，必须手动刷新

**1. 它在原作那边是什么**
**读到了，而且是逐字的。** KK 的 `MaterialEditorCharaController.RemoveMaterialTexture`
（`plugins/KK_Plugins/KK_MaterialEditor/KK_Plugins.MaterialEditor/MaterialEditorCharaController.cs:2920`，KK）
只做两件事：把那一列的 `TexID` 设成 null、必要时整列删掉；**它从来没有呼叫 `MaterialAPI.SetTexture` 把原图放回去**，
而且自己印了一行给使用者看：

> `"Save and reload character or change outfits to refresh textures."`（同档 `:2927`）

对照同一个档的 `SetMaterialTextureOffset`（`:2943`）结尾是
`MaterialAPI.SetTextureOffset(go, …)` —— **偏移是即时的，清除贴图不是**。
原因在结构上：外挂只记得自己指派了哪张图，没有留下被它盖掉的那张原图的 handle，
所以「还原」只能靠重建整个角色。

**2. 我们这侧现在有什么**
**这一条我们按构造没有。** 我们的贴图不是「执行时盖在材质上的一笔覆写」，而是**卡片里的一列**：
- 读：`Tools/ok-extract/src/appearance/textures.rs`（276 行，`action: "textures"`，
  由 `appearance.rs:592-597` 分派）。一列的身分是 `(object, coordinate, slot, material, property)` 五个栏位。
- 写：`action: "textures_apply"`，一次一批，写出一张**新的卡**。
- UE：`Source/OpenKoikatsu/OKGalleryProperties.cpp` 的 `LoadTextureRows`（`:261`）与
  `ApplyTextureChanges`（`:282`）。`ApplyTextureChanges` 的回呼最后一段是
  `G->SetWorkingCardPath(Output); G->PreviewResourceSignature.Empty(); G->OnLoad3D();`
  —— **写完就重开那张卡**，画面自己换过去，不必使用者去「刷新」。
  页面在 `Source/OpenKoikatsu/OKReaderScreen.cpp:1557`（材質貼圖）。
- 语义照原作三件事办（`textures.rs` 开头的注解，出处是 KKS 的
  `MaterialEditorCharaController.cs` 1281／2166／2512）：相同 bytes 重用 id、清除只清 `TexID` 不删列、
  存档前 purge。规格写在 `Docs/READER_UI_APPEARANCE_API.md` §11。

**3. 要做什么**
**不做新功能。** 要做的只有一件：**把「清除之后画面确实回到原图」钉成一条守门**，
因为今天它成立的理由是「重开卡」，而重开卡这条路以后有人为了省开卡时间去绕过（增量套用），
这一条就会安静地变回原作那个样子。

**4. 成本与风险**
**S**。只动测试，不动共用程式。

**5. 守门长什么样**
- 一条 Rust 测试：取一张带 ME 贴图的卡 → `textures_apply` 一笔 `{"clear":true}` → 重新 `textures` 读回 →
  那一列的 `tex_id` 是 null、而同列的 `offset`／`scale` **还在**（这是原作 `RemoveMaterialTexture` 的语义）。
- **反面测试**：把清除实作成「删掉整列」⇒ `offset`／`scale` 一起不见 ⇒ FAILED。
- 画面那一半**守不住**（纯视觉）：只能靠「开卡一次之后送到着色器的那个贴图 handle 变了」这个计数，
  不要用截图对比当守门（它会在纹理相近时静静通过）。

**6. 做完了（2026-12-11，commit `6f954a17f`），而留下一条前置条件给以后的人**

守门已经在（`textures.rs` 的 `clearing_a_texture_keeps_the_rows_offset_and_scale`，
**不需要卡片、平常就会跑** —— 为此把 `apply` 的改列那一段抽成纯函数 `edit_rows`，
理由见 [量测规矩](MEASUREMENT_RULES.md) 「只能挂 `#[ignore]` 的门，等于没有门」）。
反面臂（清除改成删整列）响。

**而上面第 5 条最后那一行不是注记，是一条前置条件**（协调者 2026-12-11 核过，写在这里是为了
让下一个人不必读完整段才知道）：

> 今天「清除之后画面回到原图」成立，靠的是 `ApplyTextureChanges`（`OKGalleryProperties.cpp:282`）
> 写完就 `OnLoad3D()` **重开整张卡**。那道新守门只看 `edit_rows` 的结果，**看不到画面**。
> ⇒ **谁把套用改成增量（为了省开卡时间不再重开卡），就必须在同一笔里补上
> 「送到着色器的贴图 handle 变了」的计数门**；否则那一改会**静静地**让清除语义失守，
> 变回原作那个「要存档重读才看得到」的样子，而现有的门全绿。
> 计数门，不是截图对比 —— 截图会被取景、AA、上采样搅进来，那一族已经付过很多学费。

另外，第 5 条本来写的「目前没有任何一张卡带 `Offset`／`Scale`」**是错的**：
量到 CrowdAPNG 101 张／2953 列有 offset 42、scale 67，本机原作卡 146 张／3749 列有 59／88，
而且 74／100 列是**没有 TexID、只有 offset/scale** 的列 ⇒ 那条分支在真卡上会走到。
诊断是 `diag_rows_that_carry_offset_or_scale`（`OK_TEX_CARDS=<资料夹>`）。

---

## 3. ME 材质复制贴上不是覆盖而是添加

**1. 它在原作那边是什么**
这一条在 ME 里有**两个**不同的东西，使用者讲的很可能是后者，两个都读了：

- **「複製材質」（MaterialCopy）**：`MaterialEditorCharaController.cs:368` 的 `MaterialCopy` 类，
  `:1482` 实际做的是 `MaterialAPI.CopyMaterial(go, MaterialName, MaterialCopyName)` ——
  它**本来就是「新增一个材质槽」**，不是覆盖。这个「添加」是设计。
- **「複製／貼上材质编辑」（MaterialCopyEdits / MaterialPasteEdits）**：
  `MaterialEditorCharaController.cs:2318`／`:2359`（入口在 `MEMaker.cs:435`／`:441`）。
  `MaterialPasteEdits` 从 `:2364` 到 `:2419` **只是逐项把 CopyData 里的 shader、float、keyword、color、texture、
  projector 一个个 `Set…` 到目的材质上** —— 它**没有**先清掉目的材质自己已有的那些编辑。
  ⇒ 贴到一个已经改过的材质上，旧的那几项留着，新的叠上去。这就是「添加而不是覆盖」。

**2. 我们这侧现在有什么**
- 材质数值的读写有：`Tools/ok-extract/src/material_editor.rs`（596 行）＋
  `appearance/properties/plugins.rs` 的 ME 区段（`plugins.rs:39` 起的 `PluginSection` 表）。
- 贴图的读写有（见第 2 条）。
- **「把 A 材质的编辑整组复制到 B 材质」这个动作，我们一个都没有。**
  掃過的範圍：`Tools/ok-extract/src/appearance/` 全部（`ops.rs`、`properties*`、`textures.rs`、
  `accessory_ops.rs`）里 **0 笔**材质层级的 copy/paste；活性证明：同一个目录里
  `accessory_ops.rs` 的 `accessory_transfer`／`accessory_copy` 两个动作是**有**的
  （`accessory_ops.rs:18` 的 `NAMES`），所以「0 笔」是量到的，不是搜错地方。

**3. 要做什么**
目标：**把一个材质上的 ME 编辑整组复制到另一个材质，语义是「覆盖」。**
落点：Rust `appearance/`，照 `accessory_ops.rs` 的形状再加一个 ops 模组
（`material_copy_edits` / `material_paste_edits`），UI 在读卡器的材質貼圖／属性页旁边。
关键设计决定一句话：**贴上之前先把目的材质在这五个清单里的所有列删干净，再写入来源的列。**
另外要提供「只贴某几类」（只贴颜色／只贴贴图）的选项，否则「覆盖」会把使用者想留的也清掉——
原作那个「添加」行为会被某些人当成功能在用。

**4. 成本与风险**
**M**。碰 `Tools/ok-extract`（三组共用）。风险：ME 的五张清单
（`MaterialShaderList`／`FloatProperty`／`KeywordProperty`／`ColorProperty`／`TexturePropertyList`）
加上 `TextureDictionary` 的引用计数——清掉一列之后要照 `PurgeUnusedTextures`（2512）再 purge 一次，
不然卡片会带着死图。

**6. 做完了（2026-12-11，commit `554609533`），而留下一个**待使用者定**的产品决定**

动作 `material_paste` 已经在（`material_ops.rs` 的 `paste`／`apply`），守门钉的是
**就地 upsert**（第一笔匹配五元组的列带新值 ＋ 列数不变），不是「新值存在」——
理由见帐本 §U 的那张表：读取端改成 first-wins 之后，附加一列的写法会从「侥幸正确」变成
**静默 no-op**，而「新值存在」那种门会绿。

> **待定（使用者的偏好，不是我们顺手挑的预设）：贴上时要不要清掉目的材质上
> 「来源没提到」的那些列？**
>
> - **现在的预设是 `overwrite=false` ＝ 原作行为**（`MaterialPasteEdits` 不先清，
>   所以目的材质自己原有的编辑会留著 —— 这正是使用者说的「添加而不是覆盖」）。
> - `overwrite=true` 是**我们自己加的**「真覆盖」，另有 `kinds` 可以只贴某几张清单
>   （原作那个「添加」有人当功能在用）。
> - **做 UI 的人不要替使用者挑**：窗上要让它看得见（一个勾，或两个按钮），
>   并且预设停在原作行为那一边。

**5. 守门长什么样**
- 正面：A 材质有 3 笔颜色 ＋ 1 张贴图，B 材质先有 2 笔 float。复制 A → 贴到 B ⇒ B 的 float **0 笔**、
  颜色 3 笔、贴图 1 张（带分母：逐清单的列数）。
- **反面测试**：把「先清干净」那一步拿掉 ⇒ B 的 float 还是 2 笔 ⇒ FAILED，而且讯息要说清是哪一张清单。
  （这一臂正是原作的行为，所以它必须红。）
- 第二道：贴上后 `TextureDictionary` 没有任何没人引用的项（分母：字典项数 vs 被引用数）。

---

## 4. 角色饰品不能在工作室控制

**1. 它在原作那边是什么**
KK 的 CharaStudio 对角色饰品**只有显示／隐藏**：
`Managed/CharaStudio_Data/Assembly-CSharp/Studio/MPCharCtrl.cs:324`（`AccessoriesInfo`）、
`:594`（`OnClickAccessories`）→ `Studio/OCIChar.cs:1082` 的 `ShowAccessory(int _id, bool _flag)`，
它只写 `charFileStatus.showAccessory[_id]`。
饰品的**件别、位移、挂点**在 Studio 里没有任何入口（那是捏人的事）。
有没有外挂补上这一块：**未读**（使用者那台装了 `KK_Accessory_States`、`MoreAccessories`，
两者都在 `kk_decomp/plugins` 的目录清单里，但它们在 Studio 里做了什么我没有读）。

**2. 我们这侧现在有什么**
- **显示／隐藏：有，而且是逐栏的。** `Plugins/OKStudio/Source/OKStudio/Private/OKSceneActor.cpp:225-229`
  （`show_accessory` 阵列）、`OKStudioImport.cpp:824-827`（从 KStudio 场景读进来，21 栏）、
  Rust 侧 `Tools/ok-extract/src/studio_status.rs`（关掉的饰品栏在 resolve 阶段就不载入，
  见 `Docs/OK_STUDIO_PLAN.md:502`）。面板有「全部／逐栏」（`OK_STUDIO_PLAN.md:496`、`:503`）。
- **挂点：有**，但那是「把**道具**挂到角色的 `a_n_*` 节点」，不是改角色自己的饰品：
  `OKStudioCatalog.cpp:107-110`／`:469`、`OKStudioControl.cpp:405`／`:555`，54 个挂点。
- **改饰品本身（换件、换挂点、位移、颜色）在工作室里没有。** 但是**同一套写入能力在读卡器已经有了**：
  `Tools/ok-extract/src/appearance/properties.rs` 的 `accessory.parts.<slot>.*`
  （`parentKey`／`addMove`／四组颜色／`hideCategory`／`noShake`，见 `properties.rs:307-308`），
  以及 `accessory_ops.rs` 的转移／复制。
  ⇒ **这一条我们缺的是「工作室那一侧的接线与面板」，不是能力。**
- `Docs/OK_STUDIO_PLAN.md:331` 自己把「角色的 MaterialEditor、ClothColliders、SkinEffects」
  列在未完成的状态清单上；饰品那一行（逐栏显示）已经在 R8 做完。

**3. 要做什么**
目标：**在 OK Studio 的角色面板上改这个角色的饰品（换件、换挂点、位移、颜色），改完立刻看到。**
落点：UE `Plugins/OKStudio`（面板 ＋ `studio_*` MCP 的一个新动作），Rust 那边**尽量不新增能力**，
改成从 Studio 呼叫既有的 `appearance` 写入路径。
一个要先答的问题（**落刀前必答**）：Studio 的角色是从 OK 卡开出来的 session，
改一笔饰品是要「改卡再重开 session」（和读卡器一样），还是要一条「对已开的 session 就地换件」的路？
前者简单但在大场景里会卡；后者是新能力。**这一问没答之前不要排工。**

**4. 成本与风险**
**M–L**，取决于上面那一问。碰 `Plugins/OKStudio`（F 组在用）＋ 可能碰 `Tools/ok-extract`。
风险：Studio 的场景快取键带角色状态（`OK_STUDIO_PLAN.md:502`「session 快取鍵帶入狀態」），
加一类可改的状态就要进那个键，否则「改了没反应」会出现在第二次载入时。

**5. 守门长什么样**
- 正面：`studio_*` 的 game oracle（`OKStudioGameTests.cpp` 已经有一条饰品的：`:1019-1047`，
  关掉全部饰品栏 ⇒ 画出来的 `acc*` 部件数从 >0 变 0，**带分母**）。照那条的形状再加一条：
  换掉 slot 3 的挂点 ⇒ 那个部件的世界座标移动 > N cm，而**其他部件一个都没动**。
- **反面测试**：把写入接到一个不存在的 slot ⇒ 必须报错，不可以静默成功；
  以及把「改完重建」那一步拿掉 ⇒ 座标不变 ⇒ FAILED。
- 守不住的：好不好看。那只能人看。

---

## 5. 捏人里修改碰撞只能靠纯数据和滑块，没有可视化的碰撞球

**1. 它在原作那边是什么**
捏人里能改的「碰撞」是 ABMX 的 `cf_hit_*` 骨（头、肩、胸、躯干…）的缩放，介面就是数值滑块。
使用者那台**装了 `CollidersDebug.KK`**（`kk_decomp/plugins/CollidersDebug.KK` 这个目录在，读目录读到的），
那支外挂做的就是把碰撞体画出来——**所以「没有可视化」说的是捏人本体没有，不是整个生态没有**。
另外同一个目录里有 `KK_ClothColliders`。这两支的实作**未读**。

**2. 我们这侧现在有什么**
- **滑块：有，而且很完整。** `Source/OpenKoikatsu/OKBoneControls.h` 里成排的 `cf_hit_*` 列：
  头（`:30-33`）、肩（`:237-240`）、胸（`:207` 一带）、躯干上／下段（`:255-262`）…
  —— 和原作一样是「纯数据和滑块」。
- **碰撞资料我们是有的**：`Tools/ok-extract/src/dbone.rs`（3,802 行）＋
  `Tools/ok-extract/src/dbone/game_colliders.rs`（`KKS_Colliders 1.3` 的移植：设定档／扩充卡资料的优先序、
  产生的身体碰撞体），以及互动用的那一套原作 primitive collider
  （`Source/OpenKoikatsu/OKBodyInteraction.h:8` 的 `FOKBodyTouchCollider`，
  `OKBodyInteraction.cpp:62-73` 从 JSON 读 `radius`／`height`／`direction`／`SphereCollider`）。
- **可视化：0。** 掃過的範圍是
  `Plugins/KKUnityBundle/Source/KKUnityBundle/Private/*.cpp` ＋ `Source/OpenKoikatsu/*.cpp`
  共 **144 个档**，`DrawDebugSphere|DrawDebugCapsule|DrawDebug` **0 笔**；
  活性证明：同一个范围 `SetWorldLocation` **34 笔**，所以这个 0 是量到的。
  也没有任何 `ok.*Collider*` 的 cvar（同范围 0 笔）。

**3. 要做什么**
目标：**在读卡器的捏人画面上把碰撞球／胶囊画出来，跟着姿势走，可以点选、拖动。**
分两步，第一步就有大半价值：
- 第一步（只读）：一个 cvar／勾选，把 `dbone` 那一侧已经算出来的碰撞体
  （中心、半径、方向、挂在哪根骨）画成半透明线框。落点：UE，
  `Plugins/KKUnityBundle/.../KKPreviewActor.cpp` 的 Tick 旁边，资料从 `FOkSession` 多开一个读取端。
- 第二步（可编辑）：点中一颗 → 它对应的滑块高亮／拖动直接改那颗。落点同上 ＋ `OKBoneControls`。

**4. 成本与风险**
**M**（第一步偏 S）。碰 `Plugins/KKUnityBundle`（三组共用）＋ `Source/`，要三方建置。
风险低：只读的叠加层不改任何输出。
一个要先答的问题：我们**同时有两套碰撞**——动态骨的 collider（`dbone`）和互动用的 primitive collider
（`OKBodyInteraction`）。**先说清楚要画的是哪一套**，两套都叫「碰撞」，混在一起画会让人改错东西。

**5. 守门长什么样**
- 正面：一个 game oracle，开启叠加层 ⇒ 画出来的 debug 形状数 == `dbone` 回报的 collider 数
  （**带分母，两边都印**）；把某颗的半径滑块从 1 改成 2 ⇒ 那颗的半径读回来也 ×2，其余不变。
- **反面测试**：把叠加层关掉 ⇒ 形状数 0；把资料来源换成空阵列 ⇒ 形状数 0 **而且**要印一行说它是空的
  （不可以静默，「没有碰撞」和「读不到碰撞」长得一样）。
- **不要用截图当守门**：半透明线框在不同背景上的像素差没有判别力，用计数与读回的数值。

---

## 6. 头模没有可靠的舌头骨骼

**1. 它在原作那边是什么**
**读到了一个有分母的结果**：在 `kk_decomp/Managed/CharaStudio_Data/Assembly-CSharp/`（**623 个 .cs**）里
出现过的 `cf_J_*` 骨名**共 77 个不同的名字**，其中和嘴有关的只有
`cf_J_MouthBase_rx`、`cf_J_MouthBase_ty`、`cf_J_MouthLow`、`cf_J_Mouth_L`、`cf_J_Mouth_R`、`cf_J_Mouthup`
—— **没有一个是舌头**。舌头是一块网格 `o_tang`（我们这侧照它处理：
`Tools/ok-extract/src/head_body.rs:978-1009`、`face_shapes.rs:19`）。
**范围的边界要写清楚**：这是「**程式码里出现过的骨名**」，不是「模型里有没有这根骨」——
骨名也可能只住在 bundle 的 prefab 里而程式从不提它。所以正确的说法是
**「原作程式没有命名任何舌头关节」**，不是「模型里没有」。后者**未读**。

**2. 我们这侧现在有什么**
**我们也没有舌头骨，而且已经为此做了一个绕路。**
一对一 H 场景要让舌头伸出来／往上抬，做法是**把整个舌头部件当刚体搬**：
`Source/OpenKoikatsu/OKHScene.cpp:2492` 的 `TickTongue()` ——
它收集 `MouthSlots` 里 `InsideBit&4` 的那几个 component，用 `J_MouthCavity` 当支点、
`J_Mouth_L`／`J_Mouth_R`／`J_Nose_tip` 定方向，整块转过去。
注解里自己写着：**`// to between her mouth's corners (no J_MouthBase_s on these heads)`**（`:2514`）。
控制项有 `ok.HScene.TongueLength`（`:207`）、`TongueUp`／`TonguePitch`／`TongueUpIn`／`TonguePitchIn`
（`:2480-2482`，面板列在 `:272-276`）。另外嘴型靠 blendshape（`_sita`／`_name` 那一族，`:2497`）。

**3. 要做什么**
目标：**舌头有自己的一条骨链（根在 `cf_J_MouthCavity`，2–3 节），能被动画与 IK 驱动。**
落点：Rust（`skel_export.rs` 给舌头网格加骨并重算权重）＋ UE（H 场景从刚体搬动改成驱动那条链）。
这是**造一个原作没有的东西**，不是移植，所以要先答一个问题：
**舌头网格的顶点权重现在挂在哪几根骨上？** —— **量过了（2026-12-11，commit `1e79a7aba`）：**
**`o_tang` 的 246 个顶点 100% 挂在单一一根 `cf_J_MouthCavity` 上，原作根本没有舌骨链。**
⇒ 所以加链技术上好加（不必重新蒙皮），**而这个读数同时决定了它该不该做**：
**原作没有的东西，做出来不会让任何一张卡更像原作** ⇒ 这是「造新东西」，不是「修复遗失」
⇒ **不由相容性这条线决定**，进 §10.5 的清单（下面第 (3) 条）。

（原本写在这里的「挂在一堆嘴部骨上就要先重新蒙皮」那个分支**没有发生**。）

**4. 成本与风险**
**L**。碰 `Tools/ok-extract`（共用）＋ 改骨架输出，会动到 `SESSION_CACHE_REVISION`
（AGENTS.md：改 transform 之前先把那本变更清单从尾巴往前读一遍）。
风险高：骨架一变，既有 OK 卡的开卡答案与快取都要对一次；而收益只在一对一的几个镜头上。
**建议：先做上面那一问（读权重），再决定要不要做；很可能的结论是「不做，刚体搬动够用」，
那就把它明写成一条排除项，不要留成「待办」。**

**5. 守门长什么样**
- 正面：舌头链的最末节转 20° ⇒ 舌尖顶点移动 > N cm，而**嘴唇与牙齿的顶点一个都没动**（带分母：动了几个／总共几个）。
- **反面测试**：把链的权重设成全 0 ⇒ 舌尖不动 ⇒ FAILED；把 20° 改成 0° ⇒ 必须完全不动（逐位元）。
- 守不住的：好不好看。只能人看，而且**对照图要同姿势同表情**。

---

## 7. 怀孕插件的服装变形时不时会失效

**1. 它在原作那边是什么**
要先分清**两支不同的外挂**：
- `KK_Pregnancy`（在 `kk_decomp/plugins/KK_Pregnancy`，读目录读到的）：走 ABMX 的骨效果
  （`KK_Pregnancy/PregnancyBoneEffect.cs`），**不动网格**，所以衣服也不会「变形」，只是跟着骨走。
- **PregnancyPlus**：会真的把身体与衣服的网格吹起来的那一支。**它不在这份 decomp 里**
  （`find plugins -ipath "*Pregnanc*"` 只回 `KK_Pregnancy` 的 12 个档），
  所以「衣服变形为什么会时不时失效」的机制 —— **未读**。
  合理的方向（**是推论，不是读数**）：它要在衣服网格建好之后重算一次；换服装、换饰品、
  别的外挂重建了那个 renderer，就会在它重算之前／之后插进来。**不要拿这句去排工。**

**2. 我们这侧现在有什么**
**移植了 PregnancyPlus 的雕形，而且衣服确实会跟着变。**
- `Tools/ok-extract/src/pregnancy.rs`（174 行），开头：
  `//! Maker mesh sculpting, following the installed PregnancyPlus 7.8 controller.`
  `sculpt()` 是那一整套（`inflationSize`／`Multiplier`／`Roundness`／`MoveY/Z`／`StretchX/Y`／
  `ShiftY/Z`／`TaperY/Z`／`Drop`／`ClothOffset`／`FatFold*`，16 个控制项，列在
  `Tools/ok-extract/src/editor_mods.rs:60`）。
- 卡片里读得到也写得回（`card.rs:196` 的 `CardInfo::pregnancy`，`card.rs:2779-2780` 从 KKEx 读；
  `editor_mods.rs:24-25`／`:58-60` 写回）。
- 套用的顺序是定好的：`editor_mods.rs:64-78`（bone modifiers → pregnancy → sliders），
  C ABI 在 `ffi.rs:3229`。
- 读卡器有面板：`Source/OpenKoikatsu/OKCharacterController.h:406` `BuildPregnancyControls`、
  `OKGalleryBoneControls.cpp:154`／`:172`（在「腹部」那一页）。
- **衣服**：`pregnancy.rs::apply` 的回圈第一支就是
  `if part.role.starts_with("clothes") && part.runtime_accessory.is_some()`
  —— 私有骨架的衣服走 `editor_bind_source` 重算、重算法线、`replace_source`。
  已经有一条测试钉住它：`portable_belly_updates_gpu_source_and_restores_exactly`
  断言 `"wearing clothes must follow belly"`，并且断言关掉之后**逐位元还原**。
- **缺口（读出来的）**：同一个回圈的第二支是
  `if part.skel_kind!=1 || part.runtime_accessory.is_some() { continue; }`
  ⇒ **`role=="accessory"` 的部件一律跳过**。所以「饰品化之后的衣服」在我们这边**也不会跟着肚子变**
  —— 和使用者第 8 条括号里讲的是同一件事，只是我们这边的原因是一条**明写的规则**，
  不是插件之间的时序竞争。

**3. 要做什么**
目标：**饰品栏里的衣服（饰品化叠穿）也跟着肚子变形。**
落点：Rust `pregnancy.rs` 那一支 `continue`。做法不是直接放行所有饰品
（一副眼镜跟着肚子吹起来是灾难），而是**按那个部件的权重判**：
它的顶点有没有挂在 `cf_s_spine02`／`cf_s_waist01`／`cf_s_waist02` 上——
衣服类的饰品会，眼镜耳环不会。这个判断**那一支里已经写好了**（`pregnancy.rs` 的 `allowed`／`excluded`），
只是没有套到 accessory 那一类上。

**4. 成本与风险**
**S–M**。只碰 `Tools/ok-extract/src/pregnancy.rs`（三组共用，要三方建置）。
风险：会**改画面**——今天不动的饰品明天会动。所以这一刀要先列出「哪些饰品会被这个判断放行」
（一张卡一行：部件名、命中的骨、顶点数），拍前登记预期，不要和别的改动一起落。

**5. 守门长什么样**
- 正面：扩充既有的 `portable_belly_updates_gpu_source_and_restores_exactly`：
  取一张**把衣服做成饰品**的卡，断言 `changes` 里有 `role` 以 `accessory` 开头的一项（带顶点数）。
- **反面测试**（两臂，这条边界上有两个性质）：
  ① 同一张卡的**眼镜／耳环**部件必须**一个顶点都没动**（它们不挂腰骨）——
     把那个权重判断拿掉 ⇒ 这一臂 FAILED。
  ② 关掉 pregnancy ⇒ **逐位元**还原（既有测试已有这一臂，要让它涵盖新放行的那几个部件）。
- 带分母：每一张测试卡印「放行了几个部件／总共几个饰品部件」。

---

## 8. 饰品绑定服装／饰品骨骼、增加多个服装槽、可靠的服装饰品化叠穿

这是三件事，**要拆开排**，三件的成本差了一个数量级。

### 8a. 饰品绑到服装骨／别的饰品的骨
> **状态定案（2026-12-11，协调者核过）**
>
> **已成立：饰品可以挂在别的饰品的骨上。**
> 静止与播放两个状态下，那个子饰品的顶点**都落在挂接点上**
> （顶点质心 − 挂接点：**+0.72 cm**／**+0.81 cm**，顶点数 2641 两态相同）。
> 卡片里存的父一律写成原作认得的挂接点之一（54 个 `a_n_*`），
> **所以这种卡拿回原作游戏也开得起来，只是饰品回到那个挂接点上。**
>
> **两条还没覆盖的路（现在不补，各自带出生条件）：**
>
> | 还没覆盖的 | 什么时候会遇到 | 多常见 |
> |---|---|---:|
> | ~~子饰品自己带动态骨时走另一条路~~ **量过了：也是对的** | — | 会晃的那种占约七成（原作卡 91/123、另一组 68/97） |
> | **不会晃的子饰品目前只在一条绘制路上生效** | 走另一条绘制路的卡 | 已量：也是对的 |
> | **「不会动的饰品」（刚性）挂上去之後还不会跟着父走** | 把一个不会动的饰品当子挂上去 | **2026-12-11 挂上去了**：它移到新挂点旁、跟着新挂点的大小缩放（原作也是这样），换卡再开回来位置一样，**那张卡走动作时也稳稳跟着那根骨**（静止、走路、暂停差 0.12 毫米）—— **换一个角色、换一根饰品、换一根骨也一样**（两组几何、静止／站立／蹦跳三种姿势，差 0.00000 毫米；先前报过的 0.6 毫米是量测用的尺丢了 shear，已更正；而它自己的姿态有 1.3%–3.3% 的斜切误差，侧视上看不出来，没修） |
>
> ⇒ **第一条已经量掉了（2026-12-11）**：拿一个会晃的饰品当子挂上去，
> **静止与播放两态同样落在挂接点上**（质心 − 挂接点 +0.70／+0.79 cm，
> 与不会晃的那一侧 +0.72／+0.81 一致）⇒ **两条路吃的是同一个输入**。
> **而这是一张卡、各一个样本** —— 不是「全部覆盖」。
> **而还有一条绘制路一个样本都没有**（`update_render_follow`，锚 0 次）——
> 手上两张卡都不走它 ⇒ 那一条**不是「量过是对的」，是「还没量过」**。
> 要不要补，由协调者排（这不是相容性缺口，是我们自己这个新功能的覆盖率）。
>
> **而这一整格原作没有**：原作的饰品父只能是那 54 个挂接点
> （`ChaReference.RefObjKey` 共 138 个名字，其余 84 个是身体／脸部物件，
> 例如 `HeadParent`、`ObjFace`、`k_f_handL_00`、`CORRECT_*`）
> ⇒ **一个衣服骨都没有，一个饰品骨都没有** ⇒ **这是新增功能，不是修相容性**；
> 使用者点名要的，所以做了，而**降级写法**是它不破坏相容性的原因。


> **功能边界（2026-12-11 量到的，不是推的）**：挂到**别的饰品的骨**上（`okAp`）
> **只在有动画在播时成立**。静止时（`pose_mode: 0`）UE 走 `ApplyPoseFrame`，
> 那趟动态饰品解算（`update_dynamic_accessories_pass`）**整趟不跑**
> ⇒ 子饰品停在卡片自己那个合法降级 `parentKey` 给的位置。
> 闸在 `KKPreviewActor.cpp:9944` 的 `PoseMode == 2`。
> ⇒ **使用者开一张卡站着不动时，它不在挂点上。**
> 而**挂接是几何的、不是动态的** ⇒ 静止时也套用一次是可做的，那是另一刀
> （见 [帐本 §AR5](PAIN_POINTS_IMPL_1_4_5_9_20261207.md)）。

**1. 原作**
原版的饰品挂点是一张固定的 `a_n_*` 清单（54 个）。
**那个 54 从 2026-12-11 起是量过的，不是沿用的**：原作 `ChaReference.cs` 的 `enum RefObjKey` 共 138 个名字，其中 `a_n_*` **恰好 54**（`acc_parent_ext.rs` 逐字抄了那份名单，
并有一条守门断言它 54 条、全 `a_n_*`、无重复）。
`KK_MoreAccessoryParents`（`kk_decomp/plugins/KK_MoreAccessoryParents`）把**身体关节**补进那张清单
（`KK_MoreAccessoryParents/InterfaceEntries.cs:58-74` 一带列了 `cf_j_thumb01_L` … `cf_j_little03_R` 等手指骨）。
**它补的是身体骨，不是衣服骨或别的饰品的骨** —— 所以使用者要的那一步，连这支外挂也没到。

**2. 我们这侧**
- 挂点清单：`Tools/ok-extract/data/editor_accessory_parents.json`，**55 笔**（一个空字串 ＋ 54 个 `a_n_*`），
  读到的前几个是 `a_n_hair_pony`、`a_n_hair_twin_L`…、最后是 `a_n_dan`／`a_n_kokan`／`a_n_ana`。
  —— 和原版一样，**没有** `cf_j_*`。
- 但是 **UI 是自由输入 ＋ 下拉**，不是只有下拉：
  `Source/OpenKoikatsu/OKGalleryProperties.cpp:126`（`kind=="parent"` 建一个 `UOKPropertyParent` 文字框
  ＋ 一个从 `EditorPropertyParents` 来的下拉）；清单外的值会被标出来
  （`appearance.rs:282-288` 的 `mark_unknown_parents`，注解自己写「不是卡片能有的全部」）。
- 执行时怎么解析：`Tools/ok-extract/src/placement.rs:540` 的 `resolve_acc_parent`
  （照 `ChaControl.cs:10352` 的规则：卡片有就用卡片的，没有就用目录的），
  实际摆放走 `placement.rs:443-462` 的 `attachment_transform_chain`，
  它是**按名字**在 body／head 骨架里找（`body.world_tf(name)`）。
  ⇒ **一个 `cf_j_*` 的名字在结构上有机会直接解析得到** —— **未量**，一张卡就能试出来。
- **衣服骨：按构造不行。** `Tools/ok-extract/src/wardrobe.rs:4-5` 明写
  「clothes add no bone to it（`skel_export::build` 的 rig 只有身体、头、头发树）」
  ⇒ 衣服的骨不在那棵骨架里，按名字找不到。
- 饰品的骨：同理，饰品是私有骨架（`runtime_accessory`），不在共用 rig 上。

**3. 要做什么**
三段，价值递减、成本递增：
- **(i) 把 `cf_j_*` 身体关节补进挂点清单**（追上 `KK_MoreAccessoryParents`）。
  落点：`editor_accessory_parents.json` ＋ 先做那一个量测（`cf_j_*` 到底解不解析得到）。
- **(ii) 挂到别的饰品的骨**：要让饰品的私有骨架能被当成挂点来源，落点 `placement.rs` ＋ `skel_export.rs`。
- **(iii) 挂到衣服的骨**：要先让衣服的骨进 rig，那是改骨架输出，和第 6 条同一个量级。

**4. 成本**：(i) **S**；(ii) **M**；(iii) **L**。(ii)(iii) 都碰 `Tools/ok-extract` 与骨架输出，
(iii) 会动 `SESSION_CACHE_REVISION`。

**5. 守门**
- (i)：把一个饰品的 `parentKey` 设成 `cf_j_index01_L` ⇒ 它的世界座标跟着那根手指的 FK 走
  （转 30° ⇒ 移动 > N cm）。**反面**：设成一个不存在的名字 ⇒ 必须**报出来**，
  不可以静默退回原点（「挂到了」和「退回预设」在画面上分不开）。
- (ii)(iii)：同形，另外要一臂「挂点那个部件被藏起来时，挂在它上面的东西怎么办」——
  这一臂今天没有答案，要先定。

### 8b. 增加多个服装槽

**1. 原作**：固定 7 套（coordinate）。写死在卡片格式里。

**2. 我们这侧**：**没有上限，是资料决定的。**
`Tools/ok-extract/src/card.rs:2693` 是 `info.coordinate_count = arr.len();`
—— 读到几套就是几套；读卡器用 `Selected.Outfits.Num()`
（`Source/OpenKoikatsu/OKGalleryWidget.cpp:1679-1681`、`:2003` 夹在 `0..N-1`）。
⇒ **我们少的是「新增一套」这个动作，不是格式上的限制。**

**3. 要做什么**：一个 `appearance` 的新 op：`coordinate_add`／`coordinate_remove`／`coordinate_copy`。
落点 Rust `appearance/ops.rs`，UI 在服装那一页。
**一句要写进文件的话**：超过 7 套的卡，**原作读不了**（它的阵列固定长度）。
所以这个动作只对 OK 卡开放，或者存回原作卡时要明讲会掉。

**4. 成本**：**M**。碰 `Tools/ok-extract`。风险：`coordinate` 是 ME 贴图列、饰品、physics
等等好几处的身分栏位的一部分（`textures.rs` 的 `Row.coordinate`、`extra.rs` 的 MoreAccessories XML），
**插入／删除一套会让后面那几套的号码整个位移** —— 这是「按序号当键」那一族的缺陷
（AGENTS.md 已记过两次）。所以：**只准在末尾新增，删除要同时搬动所有以 coordinate 为键的列，
并且有一条守门数它们。**

**5. 守门**
- 正面：一张 7 套的卡新增第 8 套 ⇒ `coordinate_count==8`，而**前 7 套的每一个可编辑栏位逐位元不变**
  （带分母：比对了几个栏位）。
- **反面测试**：把「只准末尾新增」改成「插在中间」⇒ ME 贴图列的 `coordinate` 对不上 ⇒ FAILED，
  讯息要印出对不上的列数。

### 8c. 可靠的服装饰品化叠穿

**1. 原作**：把衣服做成饰品塞进饰品栏，就能叠穿第二件。
使用者说这样之后 PregnancyPlus 的衣服变形会失效。

**2. 我们这侧**：MoreAccessories 的 20+ 栏**支援**
（`Tools/ok-extract/src/appearance/extra.rs`、`card.rs:1208-1211` 的 `append_more_accessories`、
`compat_audit.rs` 把 `moreaccessories` 列进 `supported`）。
**而「饰品化的衣服不跟着肚子变」在我们这边也成立，原因读出来了，就是第 7 条那一支 `continue`。**
已知的另一个边界：`appearance/accessory_ops.rs:14` ——
MoreAccessories 的槽在它自己的 KKEx XML 里，所以饰品**复制／转移**对那些槽是
**明确拒绝**的（不是半套，是拒绝）。

**3. 要做什么**：
- 怀孕那一半 → **就是第 7 条**，不要重复排工。
- 复制／转移支援 20+ 槽 → 落点 `accessory_ops.rs` ＋ `extra.rs`。

**4. 成本**：**S–M**（第 7 条做完就去掉一大半）。

**5. 守门**：见第 7 条；复制那一半的反面测试是「来源是 20+ 槽 ⇒ 今天必须拒绝并说明」，
做完之后改成「复制成功且来源槽不变」。

---

## 9. 捏人不能自定义滤镜，默认绑死那个发紫高对比滤镜

**先和我们自己那个有文件的美术决定对一次。**
`Docs/CHARACTER_MINIMALIST_NO_SHADOW.md` 记的是**另一件事**：Minimalist 是一张 `mt_ramp`
（`rampGUID=Augh.MinimalShadow`），加上 `Config/DefaultGame.ini` 的
`[OpenKoikatsu.CharacterDisplay] EnableShadows=False` —— 那是**阴影与 ramp**，不是色彩滤镜。
它是刻意的，有文件，而且已经记了副作用（靠 `_ShadowColor` 上色的衣服会掉色）。
⇒ **第 9 条在我们这边不是「预设对不对」的问题**（预设是刻意的），
**是「使用者能不能自己换」的问题。** 这一句要写在工单上，否则下一个人会去改 ini。

**1. 它在原作那边是什么**
捏人画面套的是一层画面滤镜；KKS 的那张表被 `KKS_BetterColorPicker` 反推出来过
（我们的 `saturation_lut.rs` 开头就写着出处是它内嵌的 64³ 表）。捏人本体没有给使用者换的入口：
**未读**（我没有去读 `CvsDrawCtrl` 或 CharaCustom 的 post-process 设定）。

**2. 我们这侧现在有什么**
- **滤镜本体有，而且是从原作反推出来的**：`Tools/ok-extract/src/saturation_lut.rs`（120 行），
  产出 `Content/KKPreview/KKSDefaultSaturationLUT.png`（512×512）与 `KKSDefaultSaturationLUT16.png`
  （256×16，UE 的色彩分级图集）。CLI 是 `--oklib saturation-lut`（`oklib.rs:5222`）。
- **后制管线有，而且 LUT 是个参数**：`Plugins/KKRuntimePose/.../KKRuntimeDisplayProfile.cpp:46`
  的 `OKApplyRuntimeDisplayProfile(FPostProcessSettings&, UTexture2D* LUT)` ——
  关 tone curve／expand gamut／自动曝光／动态模糊／暗角／bloom，然后
  `S.ColorGradingLUT = LUT; S.ColorGradingIntensity = LUT ? 1 : 0;`。
- **读卡器那一侧是写死的**：`Plugins/KKUnityBundle/.../KKPreviewActor.cpp:13390` 与 `:13311`
  两处都是 `ColorLookupTextureFromPngFile(.../KKPreview/KKSDefaultSaturationLUT16.png)`，
  强度固定 `1.f`，唯一的开关是**环境变数** `OK_NO_LUT=1`（`:13391`）——
  没有 cvar、没有 UI、不能换别的档。
- **而工作室已经能选滤镜了**：`Plugins/OKStudio/.../OKStudioCatalog.cpp:96-100` 读 `filters`，
  `:148-155` 连 **mod 的萤幕滤镜**（`bundle <zipmod>|<bundle>`，LUT 由 `studio-mods` 录下来）都收，
  `studio_catalog kind=filter`（`Docs/OK_STUDIO_MCP.md:50`）。
  ⇒ **这一条在工作室做完了，缺的只有读卡器那一侧的接线。**
- 另外读卡器右侧已经有一整页「光影風格」（`Source/OpenKoikatsu/OKGalleryLightingControls.cpp`）：
  算图风格（`:54`，Koikatsu／HG）、六个预设（`:38-48`）、ramp、主光水平／俯仰角、亮度、阴影强度，
  都存在 `GameUserSettings` 的 `OpenKoikatsu.ReaderLighting`。**滤镜是这一页唯一缺的那一列。**

**3. 要做什么**
目标：**读卡器的「光影風格」页加一列「畫面濾鏡」：无／原作预设／工作室目录里的任何一个／自订 PNG，
加一个 0..1 的强度。**
落点：UE 只做一处 —— `OKGalleryLightingControls.cpp` 加一列，`KKPreviewActor.cpp:13311/13390`
那两处的硬编码换成读那个设定。Rust 不动。
**顺手要做的**：把 `OK_NO_LUT` 这个环境变数改成（或同时接上）那一列的「无」，
留两套开关是下一次「改了没反应」的来源。

**4. 成本与风险**
**S**。碰 `Plugins/KKUnityBundle`（三组共用）＋ `Source/`，要三方建置。
风险一条，必须写进工单：**低记忆体模式下 LUT 会全黑**——
`Docs/ERROR_LOG.md:6670` 记过，`BULKDATA_SingleUse` 的贴图先 `TextureFromPngFile` 上传一次，
再改 `SRGB=false`／`LODGroup` 后二次 `UpdateResource()` 时像素已经没了，整个画面变黑。
**换一张 LUT 必须走和现在同一条建立顺序**，不要自己另写一个载入。

**5. 守门长什么样**
- 正面：同一张卡、同一个机位，滤镜设成「无」与「原作预设」各拍一张 ⇒
  `image_diff` 的 `mean` 必须**明显超过同组态 A-vs-A 的噪声底**（两个数都印出来）。
  **不要用 `changed_px`**：它只数亮度差 > 80 的像素（`Tools/ok-game-mcp/src/main.rs:579`），
  调色这种全域小位移它会印 0（AGENTS.md 已记）。
- 强度那一列：0 ⇒ 和「无」落在噪声底内；1 ⇒ 和「原作预设」落在噪声底内；0.5 ⇒ 两者之间
  （逐通道单调）。
- **反面测试**：把「换 LUT」那一刀接到一个**不会被跑到**的分支上 ⇒ 三张图都一样 ⇒ FAILED。
  （这是必要的：`KKPreviewActor` 有 `PreserveWorld` 与一般两条路径，两处各一个 LUT 赋值，
  只改一处会让另一个模式静静保持旧样子，而那和「滤镜没作用」长得一模一样。）
- 低记忆体那一条：在 `OKRuntimeLowMemory` 开着时也拍一张，断言不是全黑（印平均亮度，带分母）。

---

## 10. 优先序

> **挑下一条的三条准则（2026-12-11，协调者核过）：**
> 1. **一个便宜的量测若能决定「整条要不要做」，它的杠杆比直接做一条大得多** ——
>    先把决定权拿到手，再谈要不要花力气（#6 那一格就是这样做掉的，见帐本 §V）。
> 2. **在还有「存不存在」没定的项目旁边，不要先开大工程**（#5 第二步是 M+）。
> 3. **会逼出一个还没人决定的选择的项目，现在不要做** —— 做 #3／#8b 的 UI 尾巴
>    等於由我们替使用者挑 `overwrite`（见 §10.5）。
> 5. **不可逆的那一半先做，它的回报是「发现错的时候还改得动」。**
>    实例（2026-12-11）：#8a(ii) 先做存法、后做几何 ⇒ 协调者在**还没有任何生产者**的时候
>    看出键缺了套号（饰品槽按套各自一份）⇒ **零迁移成本**改掉。
>    若先做几何、等有卡写出去了才发现，那就是要动已经存出去的卡。
> 4. **优先挑「原作有、我们没有」的缺口；「原作也没有」的那种，除非使用者点名，否则不做。**
>    理由：前者**有权威可验收**，后者的守门只能验合理性 ——
>    而这条线的全部价值都来自**可对照的读数**。（#6 就是按这一条结案的。）
>
> **2026-12-11 重新盘点：下面那张表是 12-07 写的，而它现在大半过时。**
> 这几天 E 线与别条线各自落刀，排前面的几条**都已经做掉了**；
> 挑下一条之前**先读这一节**，不要照 12-07 那张表排工。
> （这一节本身也是「计划里的描述都是待量的断言」的实例：我本来要做排第 1 的 #9，
> 一量发现 UI、接线、守门都已经在。）

| # | 现状（2026-12-11 实测） | 证据 |
|---|---|---|
| **1 装 mod 要重开** | **做完了** | `FOkSession::ReindexMods` ＋ 读卡器「重新索引 mods」按钮（`OKGalleryWidget.cpp:1344-1372`，走 `OKBusy`、完成后 `ModIndexDir.Reset()` 重读） |
| **2 ME 重置贴图** | **做完了**（守门） | `textures.rs` 的 `clearing_a_texture_keeps_the_rows_offset_and_scale` ＋ 反面臂（`6f954a17f`） |
| **3 ME 复制贴上** | **Rust 做完、无 UI** | `material_paste`／`material_ops::paste`（`554609533`）；UI 与真卡 round-trip 明写未做 |
| **4 工作室控制饰品** | **大半做了** | Studio 面板的饰品区（`SOKStudioPanel.h` 里 178 处 `Acc`）：换件、复制／转移到槽、挂点、暂存与套用（§Q、§Q.3） |
| **5 碰撞可视化** | **第一步做完了** | `KKTickColliderOverlay`／`ok.Reader.ShowColliders`（42 处）；**第二步（在画面上改碰撞）未做** |
| **6 舌头骨** | **结案：不做**（2026-12-11，量过之后判的，**不是待决定**） | 原作的 `o_tang` **246 顶点全刚性挂在 `cf_J_MouthCavity` 一根上**（权重合计 246.0 ＝ 246 × 1.0），牙齿用 6 根 ⇒ **不是我们没解析到，是原作就没有**。做它＝造一套原作没有的东西（自建骨链 ＋ 重刷 246 顶点权重，没有可继承的分段资料），**且没有权威可对照**（守门只能验「动起来合不合理」）⇒ 既不是匯入匯出的忠实度缺口、验收标准还主观。读数见帐本 §V |
| **7 怀孕＋饰品化衣服** | **做完了** | `pregnancy.rs` 的判断改成看权重（`7255acae6`） |
| **8a(i) 身体关节当挂点** | **做完了** | `editor_accessory_parents.json` 55 → 91（`954a50b14`） |
| **8a(ii)(iii) 挂衣服骨** | **未做** | 要改骨架输出，和 #6 同一个量级 |
| **8b 多服装槽** | **做完了**（Rust） | `coordinate_add`（`b33df1a06`）；「新增一套」的按钮未做 |
| **8c 饰品复制** | **做完了** | 额外槽的复制／转移、Studio 面板的窗（`b33df1a06`、`19c7851ad`、`4cca6bdf7`） |
| **9 滤镜** | **做完了**（别条线） | 读卡器「光影風格」页的 `畫面濾鏡` 一列（`OKGalleryLightingControls.cpp:51-67,219`：无／原作预设／工作室目录／自订 PNG）＋ `AKKPreviewActor::ApplyDisplayFilter`（路径与强度都是参数，`OK_NO_LUT` 收敛成一处）＋ 守门 `Source/OpenKoikatsu/Tests/OKDisplayFilter.spec.cpp` |

⇒ **真正还空着的格子只剩三个**：**#5 的第二步**（在画面上改碰撞）、**#6**（而它先卡在一格未读的量测）、
**#8a(ii)(iii)**；外加几个「有核心、没 UI」的尾巴（#3 的窗、#8b 的「新增一套」按钮）。

### 12-07 的原表（留档，**不要照它排工**）


依据三栏打分，再排。**不是全部都高。**

| 排 | # | 使用者痛感 | 我们离它多远 | 会不会解锁别的条 | 合计理由 |
|---|---|---|---|---|---|
| 1 | **9 滤镜** | 中（他骂得很凶） | **很近**：管线有、工作室做完了、只缺一列 UI | 不解锁别的 | **S 成本拿到一条完整的抱怨**，先做它 |
| 1 | **5 碰撞可视化** | 高 | 近：资料都在，缺一个只读叠加层 | 解锁「改碰撞」整条工作流 | 第一步就有大半价值 |
| 2 | **1 装 mod 要重开** | 高 | 中：一半做了（捏人目录会即时更新） | 解锁所有「装了 mod 再试」的迭代 | **它拖慢的是我们自己的迭代**，不只使用者的 |
| 3 | **4 工作室控制饰品** | 中 | 中：能力有、缺接线与面板 | 解锁工作室的角色编辑整条 | 是「接线」不是「造能力」，值 |
| 4 | **8b 多服装槽** | 中 | **很近**：格式本来就没上限 | — | S–M，但有「按序号当键」的坑，守门要先设计 |
| 5 | **7 怀孕＋饰品化衣服** | 中低 | **很近**：一支 `continue` | 同时结掉 8c 的一半 | 便宜，但会改画面，要单独落刀 |
| 6 | **8a(i) 身体关节当挂点** | 中低 | 很近（可能只差一张 JSON） | — | 先做那一个量测再决定 |
| 7 | **3 ME 复制贴上** | 低 | 远：我们连这个功能都没有 | — | 原作那个「添加」还有人当功能用，不急 |
| 8 | **6 舌头骨** | 低 | 远 | — | L 成本、收益窄；**先读权重再决定做不做** |
| — | **2 ME 重置贴图** | — | **已经没有这个问题** | — | 只补一条守门，不排工 |
| — | **8a(ii)(iii) 挂衣服骨** | 低 | 很远（要改骨架输出） | — | 和第 6 条同一个量级，一起考虑 |

---

## 10.5　等使用者定的（**一个清单，不要散在各节**）

这条线上的待决定项**都写在这里**，因为散在各节会被弄丢，而使用者真的来看时
**一次决定两件比两次各决定一件省**。每条三行：问题／现在停在哪一边（为什么）／决定了会动到什么。
**不要再新增第三个**（这也是现在不做 #3、#8b 那两个 UI 尾巴的理由：做窗就等於替使用者挑）。

### (1) OK 卡的 `okLt` 目录答案要不要刷新

- **问题**：改到被基础库录下来的查询之后，旧卡里录的是旧答案。要不要用
  `OKLIB_REFRESH=<查询>` 重录那些来源？
- **现在停在**：**不刷**。理由是 2026-12-01 的读数：141 个受影响来源里只有 `co_bra_00` 由库作答，
  刷了会让 51 张卡打不开，而**说不出画面会错在哪**（AGENTS.md 的规矩：说不出就不刷）。
- **决定了会动到**：重录那些来源 ＋ 重新 verify 抽样；**旧卡可能缺新问题的答案而打不开**
  （严格卡目前只能从原作卡 remake 再 `set-identity`）。

### (2) ME 贴上时要不要清掉「来源没提到」的列

- **问题**：`material_paste` 的 `overwrite`。原作**不清**（`MaterialPasteEdits:1761` 只是逐项 `Set…`，
  所以目的材质自己原有的编辑会留著 —— 这正是使用者说的「添加而不是覆盖」）。
- **现在停在**：**`overwrite=false` ＝ 原作行为**（不传就是它）。`true` 是我们自己加的「真覆盖」，
  另有 `kinds` 可以只贴某几张清单。
- **决定了会动到**：读卡器／Studio 那个窗的预设与长相（一个勾还是两个按钮），
  以及要不要把「只贴颜色／只贴贴图」做成常用选项。

> **~~(3) 饰品挂到另一个饰品的骨~~ 2026-12-11 当天就撤下来了，清单回到两条。**
> 放上去的前提是「唯一可走的路会破坏往返」；而协调者给的**路 2** 不破坏往返 ——
> `parentKey` 永远写**最近的合法祖先**（原作 enum 认得的 `a_n_*`），复合键进我们自己的
> chunk `okAp` ⇒ **拿回原作是合法降级，不是坏掉** ⇒ 不需要使用者裁。
> 存法已落地（`Tools/ok-extract/src/acc_parent_ext.rs`，两条不需要卡片的守门）；
> **几何那一半还没做**（见帐本 §Z）。**不要再新增第三条。**


---


### (3) 舌头要不要能动（#6）

**原作的舌头只有一根骨、没有骨链；要让舌头能动，是新增功能，不是修相容性。**

- **量到的**：`o_tang` 的 246 个顶点 **100% 挂在单一一根 `cf_J_MouthCavity`** 上
  （2026-12-11，commit `1e79a7aba`）⇒ **原作没有舌骨链**。
- 我们这侧现在的做法是**把整块舌头当刚体搬**（一对一 H 场景，`ok.HScene.Tongue*` 那几个控制项）
  —— 和原作一样，所以**没有任何一张卡因为这件事而不像原作**。
- 要做的话是**加一条我们自己的骨链**（Rust 改骨架输出 ＋ UE 改驱动），成本 **L**，
  而且会动到开卡的答案与快取。

**⇒ 所以这不是「以后不做」，是「不由 KK 卡相容性这条线决定」。**
由使用者决定要不要把它当成一个新功能来排。
## 11. 哪几条按构造不是我们的事

- **第 2 条（ME 重置贴图不即时）**：原作的成因是「外挂只记得自己写了什么、没留原图的 handle，
  所以只能叫你重开」（`MaterialEditorCharaController.cs:2920` 那一行讯息）。
  我们**没有外挂这一层** —— 贴图是卡片里的一列，改完写出新卡再开一次
  （`OKGalleryProperties.cpp` 的 `ApplyTextureChanges` 结尾 `OnLoad3D()`）。
  **这一条在我们这边不存在。** 要做的只有「别让它以后变回去」的守门。
- **第 3 条（复制贴上是添加）的前半**：ME 的「複製材質」（`MaterialCopy`）本来就是
  `MaterialAPI.CopyMaterial`，**设计上就是新增一个材质槽**（`MaterialEditorCharaController.cs:1482`）。
  那不是缺陷。使用者抱怨的应该是后半（`MaterialPasteEdits`）。
  **写工单时要只做后半**，别顺手把前半「修」成覆盖。
- **第 1 条的一半**：捏人的素材目录在我们这边**已经会即时更新**（`catalog_watch`）。
  剩下的只有开卡那条路。工单上要写清是哪一半，否则会有人去做一个已经有的监看。
- **第 9 条的预设值**：我们的无阴影画风是**刻意的、有文件的**
  （`Docs/CHARACTER_MINIMALIST_NO_SHADOW.md`，`a4f2c5fd1`，2026-10-20）。
  这一条**只做「可不可自订」，不动预设**。
- **「优化占用和加载速度」**（使用者的备注，不在九条里）：这一条在我们这边是**另一条线**，
  已经有自己的基准与文件（`Docs/CARD_OPEN_PERF_20261117.md`，标准冷开基准
  `Tools\card_open_baseline.lua`）。**不要把它折进这九条的任何一条。**

---

## 12. 这份文件里标「未读」的格子

排工之前这几格要先补，或者明写「不补也能排」：

| 条 | 哪一格 | 为什么没读 |
|---|---|---|
| 2 | 原作 UI 为什么不刷新（`MaterialEditorAPI` 的 `ItemInfo`／`ItemTemplate` 那一层） | 不影响结论（成因在 controller 那一行已经读到），没往下读 |
| 4 | 有没有外挂在 Studio 里补上饰品编辑（`KK_Accessory_States`、`MoreAccessories` 的 Studio 侧） | 只读了目录名，没读实作 |
| 5 | `CollidersDebug.KK`、`KK_ClothColliders` 的实作 | 只读了目录名 |
| 6 | 舌头网格的顶点权重实际挂在哪几根骨 | 要读模型资料，没读；**这一格决定第 6 条做不做** |
| 6 | 模型 prefab 里有没有程式从不提的舌头骨 | 我掃的范围是 KK decomp 的 623 个 .cs（77 个 `cf_J_*` 名字），**不是模型** |
| 7 | PregnancyPlus 衣服变形失效的实际机制 | 那支外挂不在这份 decomp 里（`find` 只回 `KK_Pregnancy` 的 12 个档） |
| 8a | `cf_j_*` 当 `parentKey` 在我们这边解不解析得到 | 读到了程式路径（`placement.rs:443-462` 按名字找），**没量**；一张卡就能试 |
| 9 | 原作捏人滤镜能不能换（`CvsDrawCtrl` / CharaCustom 的 post-process） | 没读 |

---

## 13. 不要从这份文件推出去的事

- 这九条里的数字与行号都带了**哪一棵树／哪一份 decomp**。KK 与 KKS 的同名档行号不同，
  引用到另一份上会指到别的东西（AGENTS.md 已记）。本文里凡标「KK」的都是
  `F:\Koikatsu\Koikatsu1\Koikatu\kk_decomp`。
- 本文所有「0 笔」都写成「**我掃过的范围是 X，这个范围里 0 笔**」，并且带一个同范围的非零计数当活性证明。
  没有活性证明的那几格已经标成「未读」。
- 本文所有「要做什么」都只到**落点**为止，没有实作细节，也没有任何一行是量过的。
  排工的人要先把「守门长什么样」那一栏当成验收条件写进工单，**包含它的反面测试**。
