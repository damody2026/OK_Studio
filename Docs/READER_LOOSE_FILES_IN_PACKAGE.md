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

## 还没解决的一项：`Content/IndependentResources/v1`

读卡器的**素材格套用**与**属性套用**（`OKGalleryAppearance.cpp`、`OKGalleryProperties.cpp`）把
`Content/IndependentResources/v1` 当成 `resources` 传给 ok-extract，`KKRustExtract.cpp` 也会把
`OK_BUILTIN_RESOURCES` 设成这个路径。

这个资料夹**既不在版控、也不在 `original_data_manifest.json` 里**，所以它不在任何套件里——
查过实际出货的 `E:\OKPackage\Studio-20261124-release-e`，确实没有。本机它是 4.8 GB。
`portable_resources.rs` 的 `builtin_root()` 拿到环境变数就直接回传，不检查存不存在，
所以打包版里这条路径是指向一个不存在的资料夹，坏起来是在真的去读某个资源的时候。

**没有验**：打包版里实际按下素材套用会发生什么（会报错还是能用 OK 卡自己的 `okLc` 走完）。
在确认之前不加自检，因为现在加就是让每个既有套件都失败；也没有把 4.8 GB 塞进套件，那是产品决定，不是打包 bug。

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
