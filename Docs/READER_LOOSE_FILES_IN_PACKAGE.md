# 读卡器用普通档案 IO 读的资料，在打包版里都在吗（2026-11-28）

读卡器的资料分两种。**cook 进 pak 的 uasset**（版面的 `.dui` 树、材质、模型）少了，UE 自己会吵；
**用普通档案 IO 读的散档**少了，多半没有人吵——程式照常跑，只是少做一件事。这份文件把后面这一类
盘点完，逐项回答两个问题：打包版里在不在？缺了会怎样？

判准照 F 补 `RESOURCES.json` 那条：**看档案存不存在，不看跑不跑得起来**。
「跑得起来」在这一类问题上没有资讯量——下表「缺了会怎样」那栏里，绝大多数是「静默退回预设」。

## 盘点表

「在哪一种套件」：**全部** = 版控内的档案，任何套件都有（含 program-only）；
**带资源的** = 在 `Tools/original_data_manifest.json` 里，只有带原作资料的套件有
（program-only 依设计不带，由被它覆盖的安装提供）。

| 资料 | 谁读它 | 在哪一种套件 | 缺了会怎样 | 自检 |
|---|---|---|---|---|
| `<stage>/Windows/OpenKoikatsu/Config/ReaderEditor/pages.json`、`pages.swiss.json` | `UOKReaderScreen::PagesFile()` | 全部（2026-11-28 起由 `stage_interaction_runtime.lua` 复制进 stage） | **静默**退回 builtin 的 49 页版型，报 1 problem 在 log 里 | 有 |
| `Content/UI/Reader`、`Content/UI/ReaderSwiss` 的 `.dui` 树（cook 进 pak） | 各套 UI | 全部 | 那一套起不来 | 有（查 staging manifest） |
| `Config/UncensorSelector.cfg` | `ok-extract`（`mods.rs`，旁边没有游戏的卡） | 全部 | **静默**用预设身体选择 | 有 |
| `Content/IndependentResources/StreetSocialData/name_overrides.json` | `OKReaderTalk` | 全部 | **静默**用卡片自己的名字 | 有 |
| `.../StreetSocialData/Localization/zh-TW/ui.toml` | `OKGalleryLightingControls::RampNames` | 全部 | **静默**用原作自己的 ramp 名字 | 有 |
| `Content/KKPreview/KKSDefaultSaturationLUT16.png` | `KKPreviewActor`（StudioCam 的色彩分级） | 带资源的 | **静默**不做色彩分级——画面颜色就是不一样，没有任何讯息 | 有 |
| `Content/KKPreview/Ramps/ramps.json` | `OKHGShading::RampCatalogue` | 带资源的 | **静默**没有 ramp 可选 | 有 |
| `.../MotionCatalogue/MotionCatalogue.json` | `OKMotionCatalogue::Loaded` | 带资源的 | **静默**（只在 log 里一行 Warning），动作清单是空的 | 有 |
| `.../BodyInteractions/catalog-v1.json`、`hit-reaction-v1.json` | `FOKBodyInteraction::WarmShared` | 带资源的 | 会吵：`缺少共享身體互動資料` | 有 |
| `Content/IndependentResources/base_v1/oklib.json`、`sources.okidx`、`mods_index.db`、`anims`、`studio/voice` | 开卡整条路径 | 带资源的 | 会吵：`OK base library missing` | 有（原本就有） |
| `Content/IndependentResources/RESOURCES.json` | 之后的 program 套件拿来对照 | 带资源的 | program 套件无从检查它覆盖的是什么 | 有（F 补的） |
| `<Saved>/Config/<平台>/OKReaderUi.ini` | `OKReaderUi::SavedName/Save` | 不进套件（执行时产生） | 第一次开是预设那套，正常 | 不需要 |

## 已知：套件没有 `Content/IndependentResources/v1`（2026-11-28 实测，已处理）

读卡器的**素材格套用**与**属性套用**（`OKGalleryAppearance.cpp`、`OKGalleryProperties.cpp`）会把
`Content/IndependentResources/v1` 当成 `resources` 传给 ok-extract。这个资料夹既不在版控、也不在
`original_data_manifest.json` 里，所以**任何套件都没有**——实际出货的
`E:\OKPackage\Studio-20261124-release-e` 也没有。本机它是 4.8 GB。

**产品决定（协调者 2026-11-28）：不塞进套件。** OK 卡的底线是「自带资源＋共用基础库就能开」，
`v1` 是独立卡的拆分共用包，不该每个使用者都背。

**实测：OK 卡不需要它，套用照样走得完。** 拿出货套件里的 OK 卡（`TestCards-20261118/crowd_C001.png`）、
套件自己的 `base_v1`、`resources` 指向那个不存在的 `v1`，跑
`ok-appearance <套件> <request.json> <report.json>`：

| 请求 | 结果 |
|---|---|
| `{"action":"apply","target":"eyebrow","item":"","resources":"<不存在的 v1>"}` | `valid: true`，0.20 s，输出 51.7 MB |
| 同上但 `"resources":""`（＝现在读卡器在套件里送的） | `valid: true`，0.16 s |
| 两个输出各跑 `ok_cards.lua verify` | `2 cards, 0 failed` |

原因在 `appearance.rs` 的 `export_edited`：卡片带 `okLc` 且有设定好的基础库时，整条独立卡拆分路径
**在读 `resources` 之前就返回了**；`v1` 只有**原作卡**（没有 `okLc`）才会用到。

**做法**（照「能走完就别让它看起来像坏的」）：
- `KKRustExtract.cpp`：只有资料夹真的在，才设 `OK_BUILTIN_RESOURCES`。
- `OKGalleryAppearance.cpp` / `OKGalleryProperties.cpp`：请求里的 `resources` 改走
  `OKPortableSplitResources()`（在就给路径，不在就给空字串），不再送一个指向不存在资料夹的路径。
- `appearance.rs`：真的需要它而它不在时，讲明白是哪一类卡、缺什么——
  「這張不是 OK 卡，編輯它的外觀需要獨立卡共用資源包（Content/IndependentResources/v1）；這個套件沒有附」。
  不静默、也不半套。

**没有验的**：原作卡（没有 `okLc`）在套件里按下套用，实际看到的就是上面那句——本机与出货套件里都没有
原作卡可测，这条是看程式码确认的，不是量到的。自检不加这一项：加了会让每个既有套件都失败。

## 一条更正

2026-11-28 commit `e9c978f76` 的说明里写「打包版根本没有这个资料夹，别人机器上就是 builtin 的 49 页」。
**这句话过头了。** 出货的套件根目录有 `Config/ReaderEditor/pages.json`（版控的 `Config/` 整个被复制进套件），
而套件里的启动器就是 `Tools/run_card_reader_development.lua`，它会把 `-ReaderPages=` 指到那一份。
所以旧套件的页面定义是**读得到**的，只是经由启动器、而不是经由游戏自己的 `ProjectConfigDir()`。

实际坏掉的是两件比较窄的事，都修了：
1. `-ReaderPages=` 会盖掉一套 UI 自己的页面定义（`355d52be4`），所以瑞士那套从加进来那天起一直在用预设那套的页面。
2. stage 自己没有 Config，所以游戏不经启动器就找不到页面（`e9c978f76`）；而且旧套件根目录那份里
   **没有 `pages.swiss.json`**（出货时还没有这一套）。

## 怎么加新的一项

1. 在上表加一列，写清楚谁读它、属于哪一种套件、缺了会怎样。
2. 如果缺了是**静默**的，自检一定要加——会吵的那种至少使用者看得到。
3. 自检加在 `Tools/package_studio_release.lua`：版控内的档案加进「每个套件都要有」那一组，
   manifest 里的加进 `if not program then` 那一组。
4. 加完做一次反面测试：把档案移走，`--zip-only` 重跑自检，确认它指名那个档案。

相关：[READER_UI_SETS.md](READER_UI_SETS.md)、[PROGRAM_ONLY_UPDATE_PLAN.md](PROGRAM_ONLY_UPDATE_PLAN.md)、
[OK_STUDIO_MOD_PACKAGE.md](OK_STUDIO_MOD_PACKAGE.md)
