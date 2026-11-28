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

### 实跑（2026-11-29，补上「没有验的」那一条）

上面那句原本只看过程式码。现在在**出货套件的根目录**上，用**现在这棵树的** `ok-appearance.exe`
（读卡器套用走的就是它）各跑了一次，原作卡从 `D:\KoikatuSunshinezz\UserData\chara\female` 拿一张
放进 `E:\OKPackage\NoV1Cards`，`OK_BASE_LIBRARY` 指到套件自己的 `base_v1`：

| 卡 | 请求 | 结果 |
|---|---|---|
| 原作卡 `Alice_keiyuu.png` | `apply` target `eyebrow`，`resources:""` | `valid:false`，0.16 s，`這張不是 OK 卡，編輯它的外觀需要獨立卡共用資源包（Content/IndependentResources/v1）；這個套件沒有附` |
| 同上 | `properties_apply` 改一格 `face.detailPower` | 同一句，0.23 s |
| 同上 | `resources` 指向套件里不存在的 `v1` | `這張不是 OK 卡，編輯它的外觀需要獨立卡共用資源包，而它不在：<路径>` |
| OK 卡 `TestCards-20261118/crowd_C001.png` | `apply` target `eyebrow`，`resources:""` | `valid:true`，0.31 s，写出 51.7 MB |

**所以三件事都成立**：原作卡不会静静失败、不会被当成成功、讲的是缺什么而不是指向一个不存在的资料夹；
OK 卡在同一个没有 `v1` 的套件里照样套得完。

两点是跑的时候才看到的：

- `configured_library()` 读的是 `OK_BASE_LIBRARY`。**不设它，连 OK 卡都会被判成「不是 OK 卡」**
  （`export_edited` 的提前返回要卡片有 `okLc` **而且**有设定好的基础库）。读卡器自己会设，
  但用 `ok-appearance.exe` 手动重现时忘了设，就会看到一句与事实相反的讯息。手动重现一律带上它。
- 输出档旁边的 `<output>.source.png` 是 `create_new` 开的；上一轮留下来没清，下一轮会拿到
  `檔案存在。 (os error 80)` 这种光秃秃的 OS 错误。读卡器每次请求用新的 GUID 当档名，不会撞；
  只有手动重现会。

### 在读卡器里实跑（2026-11-29，把 CLI 那半补成整件事）

上面那一轮是拿 `ok-appearance.exe` 对着套件根目录跑的，**不是读卡器**。补跑读卡器才发现：
**原作卡在套件里根本走不到「套用」那一步**——它在「载入3D」就被挡住了，因为套件没有原作游戏，
也不该有。所以这件事真正该验的是开卡那一下讲了什么。

跑法（出货套件覆盖安装到一个有 `base_v1` 的既有安装，就是 [PROGRAM_ONLY_UPDATE_PLAN.md](PROGRAM_ONLY_UPDATE_PLAN.md)
第 4 节写的玩家装法；覆盖时**先删再写**，不要直接覆写：fixture 跟出货包共用 hard link，原地截断会连
那个包一起改掉）：

| 当时画面上写什么 | 判断 |
|---|---|
| 改之前：`game_root missing abdata:`（冒号后面空的） | **不合格**。既不是人话，又指着一个不存在的路径——正是这次要抓的那三种之一 |
| 改之后：`這張是原作卡，要開它得有原作遊戲的 abdata，而現在沒有設遊戲目錄。` 另加两行：去哪里设、发布包为什么没有 | 合格。红色常驻通知，卡片列那一张也标着「開不了：」 |

改的是 `Tools/ok-extract/src/lib.rs` 的 `no_abdata()`（`extract.rs` 与 `lib.rs` 两处共用一句），
分成「没设游戏目录」与「设了但底下没有 abdata」两种讲法；后者才印路径，所以不会再出现冒号后面空着。

顺带量到的两件事：

- **套件里 OK 卡开不开得了，跟资源版本有关**：这次用的 fixture 的 `base_v1` 是 schema 1，新程式要 2，
  于是 OK 卡被资源闸挡下（讯息本身是对的，告诉你怎么重建索引）。冒烟测把这种情形讲成
  **skipped 并附上闸的原话**，不报成读卡器的错——它不是读卡器坏了，是这份安装的资源比程式旧。
- **MCP 进不了编辑模式**：`reader_call` 会编辑卡的动作全都要求「已经在人物编辑模式」，而把卡从
  卡墙带进编辑模式的只有「載入3D」那颗按钮，没有对应的 `reader_call`。冒烟测只好用 `ui_press`
  配上从套件自己的文字表查出来的按钮字。这是 MCP 的一个缺口，值得之后补。

### 自检与冒烟测

套件自检（只看档案在不在）**不加**「有没有 `v1`」这一项：加了会让每个既有套件都失败，而且没有 `v1`
本来就是产品决定。这件事改由 `Tools/tests/package_reader_smoke.lua` 走一遍——它跑的是套件自己的读卡器：

- `says why an original card cannot be opened here`：套件里没有 `v1` 时，用 `--original-card <png>`
  指定的原作卡开一次，画面上要讲出为什么（含「原作」与 `abdata`）。三种讲了等于没讲都算 FAIL：
  开发用的那句 `game_root missing abdata`、冒号后面空着的路径、以及完全没提缺什么。
  它若真的**开起来了**也算 FAIL（没有 `v1` 又没有游戏，不该开得起来）。
  没给 `--original-card` 就说自己被跳过（套件本来就不带原作卡）。
- `ships one text table per language, each readable`：套件带的三份 `ui_text.toml`，同一区段里不能有
  重覆的键（重覆一次整张表就读不下去，画面每个字都变 id），三份的 `reader.*` id 数量要一样。
- `switches through every language`：用 `ok.ReaderLang use <zh-TW|zh-CN|en>` 在套件里真的换一轮再换回来，
  而且每换一次要确认那个语言的一句字**真的出现在画面上**（只看指令回 `ok` 不够：表不见时照样回 ok，
  画面却整片变 id——2026-11-29 把 `en/ui_text.toml` 搬走就是这样混过去的）。
  旧 build 没有这个指令就说自己被跳过。
- `asked for no id the tables lack`：走完上面之后，翻套件里最新那份读卡器 log，不能有 `table has no id`。

**checkout 的那两支 i18n 测试在套件里跑不了**：`Tools/tests/test_reader_text.lua` 读的是
`Source/OpenKoikatsu`、`Tools/tests/test_reader_pages.lua` 读的是 `Plugins/KKCard/...` 与
`Source/OpenKoikatsu/OKBoneControls.h`，套件两者都没有。上面那四步是套件**能**回答的那一半。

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
