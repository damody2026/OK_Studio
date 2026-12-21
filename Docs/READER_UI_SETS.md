# 读卡器的多套 UI 与切换机制（2026-11-28）

读卡器（`CardReaderDevelopment.cmd`）的界面不再只有一套。

这份讲的是**版面**；界面上的**字**怎么进文字表、什么算身份不入表、换语言时要重写哪些控件，写在 [读卡器的多语言](READER_I18N.md)。每一套 UI 的 `.dui` 里只留一个看得懂的默认字，开机与换语言时由 `RefreshChromeLabels()` 覆写。

**UI 集合（UI set）** 是一整棵自己的 widget 树——版面、控件外观、配色、字阶都是自己的——共用同一份人物数据、同一套页面机制、同一个 MCP 接口。加一套 UI 的代价是一棵 `.dui` 树加注册表里的一行，不是复制一份 `UOKReaderScreen`（3470 行）。

目前六套：

| 名称 | 画面 | widget 来源 | 页面定义 |
|---|---|---|---|
| `classic`（预设介面） | 2026-11-18 起的版面：左栏分页与分类、中间 3D 视窗、右栏抽屉（[CARD_READER_DREAMGUI.md](CARD_READER_DREAMGUI.md)） | `DUI/Reader/` → `/Game/UI/Reader/` | `Config/ReaderEditor/pages.json` |
| `swiss`（瑞士风格） | 四区网格、纸与墨加一点红、两级字阶、细线无圆角 | `DUI/ReaderSwiss/` → `/Game/UI/ReaderSwiss/` | `Config/ReaderEditor/pages.swiss.json`（22 页） |
| `industrial`（工业控制台） | 浅灰面板、亮黄选中标记、深色分隔线和切角按钮 | `DUI/ReaderIndustrial/` → `/Game/UI/ReaderIndustrial/` | `Config/ReaderEditor/pages.json` |
| `kk`（KK 界面） | 深紫工作区，各区位置照原作 KK 捏人画面（[READER_MAKER_LAYOUT_20261221.md](READER_MAKER_LAYOUT_20261221.md)）：上方主分类图标、套装选择、左侧部位列表与参数窗、右侧预览设置 | `DUI/ReaderKK/` → `/Game/UI/ReaderKK/` | `Config/ReaderEditor/pages.maker.json` |
| `kks`（KKS 界面） | 浅青工作区，各区位置照原作 KKS 捏人画面（[READER_MAKER_LAYOUT_20261221.md](READER_MAKER_LAYOUT_20261221.md)）：上方主分类图标、套装选择、左侧部位列表与参数窗、右侧预览设置 | `DUI/ReaderKKS/` → `/Game/UI/ReaderKKS/` | `Config/ReaderEditor/pages.maker.json` |
| `swisseditor`（瑞士人物編輯器） | 2026-12-20 交接包的人物编辑器主壳：上方八格主分类、左侧脸部 18 页签／子页与参数（604 宽）、右侧确认操作面板（192 宽），宿主在 `OKReaderEditorShell.cpp`，部署见 [DEPLOY_REPORT_UI_20261221.md](DEPLOY_REPORT_UI_20261221.md) | `DUI/Custom/` → `/Game/UI/Custom/` | `Config/ReaderEditor/pages.swiss.json` |
| `legacy`（旧版 UMG） | 最早的 UMG 画面 `UOKGalleryWidget`，留着做对照 | 没有 DreamGUI 画面 | `Config/ReaderEditor/pages.json` |

**预设仍然是 `classic`，没有退步。** 什么都不指定时开的就是它（2026-11-28 实机确认：`ok ui=classic ... pages=ReaderEditor/pages.json`）。

---

## 1. 怎么切换

右上角的下拉菜单显示当前界面，可直接选择任意一套界面。

其他入口和启动选择如下。

| # | 入口 | 怎么用 |
|---|---|---|
| 1 | 启动参数 | `CardReaderDevelopment.cmd -- -ReaderUI=swiss`；MCP 是 `reader_launch` 的 `extra: ["-ReaderUI=swiss"]`。`-LegacyReader` 仍然有效，等于 `-ReaderUI=legacy`（旧旗标没废除） |
| 2 | 画面上的选单 | DreamGUI 界面的 `设定 › 介面风格` 可选择全部界面 |
| 3 | 主控台指令 | `ok.ReaderUI list｜state｜use <名称>`（给 MCP `ui_exec` 与测试用） |
| 4 | 存下来的选择 | 界面切换和控制台切换会保存到 `Saved/Config/<平台>/OKReaderUi.ini` 的 `[OK.Reader] UiSet`。启动参数优先，未指定且没有记录时使用 `classic` |

```
ok.ReaderUI list     列出每一套，* 是目前这套
ok.ReaderUI state    ok ui=swiss label=瑞士風格 screen=up saved=swiss pages=...
ok.ReaderUI use <名称>
```

打错名字不会让读卡器没有画面：log 写出「没有这个名称、有哪些」，照样开预设那套（`OKReaderUi::Active()`）。

### 换的时候发生什么

切换**立刻生效**，不必重开读卡器——人物、服装、相机、编辑到一半的数值都留着。原因是 **UMG 控制项才是模型**：`UOKCharacterController` 那棵 UMG 树持有全部状态与处理常式，DreamGUI 画面只是镜像它（架构图见 [CARD_READER_DREAMGUI.md](CARD_READER_DREAMGUI.md)）。所以换 UI 只是把上面那层换掉：

```
UOKReaderScreen::SwitchTo(name)
  ├ OKBusy::FScope「切換介面：…」     ← 重建页面会超过 0.5 秒，挂进度条（marquee，不编百分比）
  ├ 旧画面：ClearCardTiles() → AdoptReaderScreen(nullptr) → RemoveFromParent()
  ├ OKReaderUi::Use(name) / Save(name)
  └ 新画面：Open(controller) → AdoptReaderScreen(screen)
```

`UOKCharacterController::AdoptReaderScreen` 是 UMG 那层藏起来／还原的唯一出口（透明＋`HitTestInvisible`＋内容 `Collapsed`，或反过来），启动路径与切换共用它，不会两边写法不一致。新画面开不起来（例如那套的 widget 还没编）时，读卡器**留在旧版 UMG 控制项上**并在通知框说明，不会变成什么都没有。

2026-11-28 实机走过：`swiss → classic → legacy → swiss` 四段都成功，角色与服装全程保留，没有崩溃；主控台指令与画面上的按钮两条路径都试过。

---

## 2. 怎么再加一套 UI

照这八步走。前五步是必要的，第 6–8 步看你要不要自己的页面与打包；第 9 步不是步骤，是这一轮踩过的坑。

### 第 1 步：复制一棵现成的树

```powershell
# 在专案根目录。<Name> 是这套 UI 的代号，例如 ReaderDark
# 1) 复制：DUI/Reader → DUI/<Name>
# 2) 每个 .dui 的 class 行：/Game/UI/Reader/... → /Game/UI/<Name>/...
# 3) 每个 .dui 的 use 行：指到你自己的 preset（第 2 步）
```

瑞士那套就是这样来的，比从零写省事也不容易出错。

> **名字是契约。** `UOKReaderScreen` 按名字找这些节点并把控制器的东西填进去：
> `LeftPanel`、`RailHost`、`SubMenuHost`、`CategoryTitle`、`LeftScroll`、`LeftResizeHandle`、
> `CameraBar`／`CameraBarHost`、`NamePlate`／`CardName`、`RightPanel`、`RightScroll`、`PluginHost`、
> `Notice`／`NoticeText`、`Busy`／`BusyText`／`BusyBar`、`Tab0`–`Tab3`、`BackToLauncher`。
> **版面随你排，名字不能改也不能少**，少一个那块就不会被填。

### 第 2 步：要自己的配色就写一份 preset

**复制** `Plugins/DreamGUI/DUI/Presets/*.dui`（`Paper.dui` 是浅色的，`Default.dui` 是深色的）到 `DUI/`，改值、**保留全部名称**。不能 `use` 别人的再覆盖——同名宣告两次是 `DUI3014`。然后那棵树的每个档案写 `use "<你的>.dui" as ui`。

`DUI/SwissPreset.dui` 就是 `Paper.dui` 的改值版，可以直接当范本。

### 第 3 步：控件外观要另外写（**最容易漏的一步**）

preset 的 `style` 区块**碰不到控件自己的外观**。`Native.Slider`／`TextInput`／`Dropdown`／`ProgressBar`／`ScrollBox`／`Toggle`／`RadioButton`／`SpinBox` 各有自己的 style struct，不写就是 DreamGUI 的预设深色与蓝色——在浅色版面上特别刺眼。写法是 `StyleSource = Inline` 加 `Style.<栏位>`，巢状的也可以（`Style.Bar.Thickness`）：

```
Native.Slider Slider {
    StyleSource = Inline
    Style.TrackThickness = 2
    Style.TrackColor = @ui.Edge
    Style.FillColor = @ui.EdgeStrong
    Style.HandleSize = (14, 14)
    Style.HandleHovered = @ui.Accent
}
```

**连画面自己的 `BusyBar`、`LeftScroll`／`RightScroll` 也要写**——它们在 `ReaderScreen.dui` 里，不在 `Controls/`，很容易只改了 `Controls/` 就以为做完了（2026-11-28 就是这样漏掉进度条，载入卡片时蹦出一条蓝色）。

栏位表在本文 §4。

### 第 4 步：`DUI/<Name>/widgets.json`

列出每个 widget。`parent` 一律 `/Script/OpenKoikatsu.OKDreamControl`，画面本身是 `/Script/OpenKoikatsu.OKReaderScreen`。照抄 `DUI/Reader/widgets.json` 改路径即可。

### 第 5 步：编出 widget 蓝图

```powershell
.\Tools\lua\lua.exe Tools\build_reader_ui.lua --set <Name>
```

`--set all` 编全部。需要先建好编辑器目标；编辑器开着时存档 `.dui` 会自动重编。**DUI 把不认得的属性名当错误**，所以这一步编得过，就表示你写的 `Style.<栏位>` 名称都是真的。

### 第 6 步：注册

`Source/OpenKoikatsu/OKReaderUi.cpp` 的 `Sets()` 加一笔：`Name`／`Label`／`About`／`Content`（就是 `<Name>`）／可选的 `PagesFile`／`FStyle`。

`FStyle` 是 C++ 才知道的那几个数字（面板宽度、顶栏高度、通知位置、分类栏按钮宽、素材格大小），加上几个**只有浅色、透明或窄面板才会踩到的旗标**：

| 旗标 | 不给会怎样 |
|---|---|
| `CurrentMark` | 分类栏与二级选单的「你在哪一页」只剩文字 100% 对 70% 深浅，等于没有标记 |
| `DisabledDim` | 冻住的页面看起来仍然可按（停用只改盒子颜色，文字颜色不变） |
| `bNoticeOnPaper` | 控制器那些为深色介面挑的青／黄／白通知在浅底上看不见 |
| `SelectedFrame` | 素材格「目前套用的是哪一格」只有标题前一个「▶」；格子一小就看不出来 |
| `ActionColumns` | 右栏 `人物編輯` 九个动作固定三栏；面板一窄，长标题就盖到隔壁按钮（深色介面有底，看不出来） |
| `bDrawersOpen` | 右栏开起来是四条折着的标题，一眼看不到任何工具 |
| `PickTile` | 素材格固定 112×150；窄面板上排不满，宽面板上排不密 |
| `CardTile` | 卡片墙的卡固定 156×252；在 557 的栏位里两张之后空一条白边 |
| `bGroupHeadings` | 长页面（全部屬性 96 页）是一面没有分段的墙 |
| `bMotion` | 切页是瞬间换掉（预设介面一直是这样） |
| `bSpaceHides` | Space 不做任何事，两块面板一直在 |
| （毛玻璃没有旗标） | 毛玻璃是 `DUI/ReaderSwiss/ReaderScreen.dui` 里的两个 `BackgroundBlur` 节点；别的 set 没有这两个节点，所以程式什麽都不做——比旗标更硬的保证 |

这些预设介面都不受影响（留空＝走原本的路径），所以**不会有人替你先发现**。

`PickTile` 还有一个对子：**格子大小要和这套的 `Controls/PickTile.dui` 写成一样**，因为 `.dui` 里的图片尺寸不会跟著槽位缩，
槽位小了图片就凸出去。两边都写了注解互指。

### 第 7 步：要自己的页面就加一份

`Config/ReaderEditor/pages.<name>.json`，在 `Sets()` 里用 `PagesFile` 指过去。schema 见 [READER_DATA_DRIVEN_PAGES_DESIGN.md](READER_DATA_DRIVEN_PAGES_DESIGN.md)；`builder` 只认 C++ 认得的那几个（`game_root`、`ui_rate`、`ui_set`、`eye_overlays`、`okclothes_grid`、`breed`、`hairdeck`）。不给就跟预设那套共用 `pages.json`。

### 第 8 步：打包与测试

- `Config/DefaultGame.ini` 加 `+DirectoriesToAlwaysCook=(Path="/Game/UI/<Name>")`。这些资产是**按路径载入**的，没有地图参照它们，不加就不会进包。
- 有自己的页面定义，就确认它**进得了打包版**：UAT 只把 `Config/Default*.ini` 收进 pak，其余 Config 一律不进，
  所以 `Config/ReaderEditor/*.json` 是由 `Tools/stage_interaction_runtime.lua` 另外复制到
  `<stage>/Windows/OpenKoikatsu/Config/ReaderEditor/`（散档，放在打包版 `FPaths::ProjectConfigDir()` 看的地方）。
  新增一份 `pages.<name>.json` 不必改那支脚本（它复制整个资料夹），但要在
  `Tools/package_studio_release.lua` 的 UI set 表上加一列，自检才挡得住「这套整个没进包」。
- **自检表要跟著 `Sets()` 走**：`package_studio_release.lua` 对每一套查两件事——页面定义散档在不在、
  `Manifest_UFSFiles_Win64.txt` 里有没有 `OpenKoikatsu/Content/UI/<Content>/WBP_ReaderScreen.uasset`。
  判准是**档案在不在**，不是读卡器跑不跑得起来：少了这些它不会崩，会安静退回 builtin 版型。
- `Tools\lua\lua.exe Tools\tests\test_reader_pages.lua`：里面有一条会检查每一套宣告的 `Content` 资料夹与 `PagesFile` 真的存在。
- `Tools\lua\lua.exe Tools\tests\reader_ui_sweep.lua --set <name>`：**拿真实卡片扫一轮**。
  它把一个资料夹的卡一张张开起来，走过「版面会随卡片变」的四页，每页用 `ok.ReaderScreen pagefit` 判定
  （左页对左捲动框、右栏对右捲动框，任一边捲不到底就是 MISMATCH；每页还有一个高度下限，低于它算空页）。
  101 张约一小时（一次 MCP 呼叫约 2 秒），分批跑（`--from`／`--to`），批次之间放掉 Unreal 槽。
  **它判不出横向溢出**，所以会换行的东西还是要自己看一眼。

### 第 9 步：这一轮真正踩到的坑

做第二套的时候，这六件事各花了一轮试错。先看过，别再走一遍。

1. **镜像有两条路，加东西要两边都顾。** `UOKReaderScreen::Mirror` 是第一次建的时候走的；
   `SyncAll` 在 UMG 面板的子项数量变了之后会走 `MirrorChildren` 重镜一次（「全部屬性」正是这种
   —— 行是后来才到的）。分组标题第一版只加在 `Mirror` 里，结果那一页永远没有标题。
   现在两条路都走 `MirrorRows`。
2. **`UDreamScrollBox` 只在 `AddContent` 的时候量一次内容高度。** 内容后来变高（页面先建空的再填、
   右栏的抽屉展开）它不知道，捲动条按旧高度画、滚轮没反应。要在高度变了之后自己呼叫
   `RefreshContentExtent()`；`UOKReaderScreen::Tick` 每六帧比一次左页与右栏的高度。
   `ok.ReaderScreen pagefit` 两行就是在判这件事。
3. **节点栏位绑到的是 `UDreamWidget`，不是元件本身。** 把 `Face` 宣告成 `UDreamRectBlock*`
   编得过、跑起来**永远是 null**，什麽也没画，也不会报错。要 `Cast<UDreamRectBlock>(Face->GetVisual())`。
4. **会换行的文字要自己钉住。** 格子的标题是绝对定位在下方的，长标题不会把格子撑高，只会往外溢、
   盖到别的东西。`OverflowType = Ellipsis` 加 `@slot { MaxDesiredSize = (0, 高度) }`。
   `pagefit` 判不出这个。
5. **毛玻璃不用自己写材质**：`BackgroundBlur`（`DreamGUIExtensions`）是 DreamGUI 自绘渲染器自己的
   后处理视觉，screen-space canvas 直接吃。说明在
   [`Plugins/DreamGUI/Docs/concepts/backdrop-effects.md`](../Plugins/DreamGUI/Docs/concepts/backdrop-effects.md)。
6. **毛玻璃放错地方会变一片灰**：这类后处理视觉若在「被单独画出来的容器」里（`GroupOpacity < 1`、
   非 Normal 的 `GroupBlendMode`、`GroupMask`、`Isolation = Isolated`）读到的是群组自己的贴图，
   背后什麽都没有。容器的 `RenderOpacity` **不算**群组（每个小孩各自淡），所以用
   `RenderOpacityTo` 做面板淡入淡出是安全的；`ApplyAlphaToBlur` 预设开著，alpha 淡掉模糊强度会跟著淡。

---

## 3. 第二套（swiss）做到哪里

资料来源是使用者给的设计包 `OKStudio-UI-Swiss-v0.21.1.zip`（瑞士国际主义）。解在 `Saved/Incoming/okstudio-ui-swiss/`，**不进版控**（里面有原作衍生的截图）。包里的 `design/tokens.json` 是唯一数值源，`docs/TASKS.md` 是 T1–T14 任务单。

### 做了的

- **四区网格**：分类栏 127 ＋ 参数栏 430（两者合起来是左面板 557）、3D 视窗、工具栏 279；顶栏 76 高。左面板右缘仍可拖拉**加宽**，但最小就是设计宽度（缩进去就不在网格上了，`FStyle::LeftMin`）。
- **三色两字阶**：纸 `#F2EFE8`、墨 `#000000`、红 `#DA291C`，其余一律由透明度派生（0.10／0.20／0.55）；页标题 40，其余 11–12。写在 `DUI/SwissPreset.dui`。
- **直线**：圆角、阴影、渐层全部关掉，分隔线是 20%／10% 墨色细线，捲軸是平的灰色方块。
- **七种控件**（T3–T6）：滑杆 2px 墨 20% 轨道＋墨色方形滑块、hover 变红；输入框／下拉／数字框是淡墨色凹槽、无圆角、墨色文字；勾选与单选都是方框（瑞士没有圆控件）；下拉清单画在**不透明**纸色上（它浮在 3D 视窗上）。
- **自己的资讯架构**：编辑分页 6 类 22 页。预设那套的 `pages.json` 一个字都没动，两份互不影响。
- **目前在哪一页看得出来**：分类栏与二级选单上，你正在的那一项带红色淡底（`CurrentMark`／`PaintEntry`）。不用墨色实心，因为标记只换按钮样式不换文字颜色，填满墨色会变成黑底黑字——和 `TabOn` 不填满同一个理由。
- **忙的时候看得出来**：进度条是墨色 marquee、通知文字是墨色（警告仍是红色）、**此刻不收输入的控件整个淡到 40%**。
- **右栏是打开就看得到的工具面板**（T9）：区块预设展开（`FStyle::bDrawersOpen`，标题照样能折），区块之间一条细线、标题是 10px 微标签、没有自己的底板——面板本身已经有框了。`人物編輯` 的九个动作按 `FStyle::ActionColumns` 分列（瑞士 2 栏，预设仍是 3 栏；三栏在 279 宽的面板上会让 `進入1對1互動場景` 盖到隔壁按钮）。设计包的 T9 要的是 KK1 那 18 个区块（`docs/KK-TOOLPANEL.md` 是从 KK1 的 `CvsDraw` 抽出来的），那些工具这裡本来就有（表情、视线、嘴型、左右手、动画、人物编辑），缺的只是「一眼看得到」。
- **素材格对上 `control.grid`**（T8）：四栏（`FStyle::PickTile`，瑞士 84×112；预设仍是 112×150 ＝ 三栏），**目前套用的那一格四边是 2px 墨框**（`FStyle::SelectedFrame`，预设透明＝只有标题前的「▶」，和以前一样）。T8 原文说「素材格要新写、资料自己从 abdata／mods 读」——**这个前提在这个专案不成立**：读卡器早就有素材格，它镜像 UMG 的外观选择器（`UOKAppearanceButton`），资料就是从 abdata 与 mods 建出来的外观目录（配件 7885 项、髮型 306 项）。设计包作者没有源码，看不到这件事。
- **长页面有分段**（T7）：行标题是「组名／细项」的（`物理／頭髮（後髮）`、`臉部／眉毛顏色／紅`），连续三行以上同组、且同一栏有两组以上时，组名会以一条 hairline ＋ 10px 标签插在那一段前面（`FStyle::bGroupHeadings`，新控件 `Controls/Section.dui`）。页面定义档给不了这个（`items` 没有 `section` 栏位，设计包 `docs/PAGES-VALIDATION.md` 实测过），所以是从标题推的。
- **卡片墙填满栏位、选中的那张有墨框**（T10 的可做部分）：卡片大小进了 UI set（`FStyle::CardTile`，瑞士 174×274），选中那张四边 2px 墨框（和素材格共用 `UOKDreamControl::ShowChosen`）。
- **两片面板是毛玻璃**（T14）：各有一个 `BackgroundBlur`（DreamGUI 自己的后处理视觉，`DreamGUIExtensions`）垫在纸色底下，16px 模糊、纸色 88% 盖上去，面板本身只剩 1px 的 55% 墨边框。**不用自己写材质，也不用开 RT**——设计包 OVERLAY.md §4 以为自绘 canvas 吃不到现成元件，实际上 DreamGUI 有。`ok.ReaderGlass 0` 关掉模糊、底色换回 96% 纸（规范的降级，手动，没有自动侦测）。收面板时 alpha 淡出会一起把模糊淡掉（`ApplyAlphaToBlur`）。
- **Space 收起两侧面板**（T13）：两块各往外滑 12 设计像素并淡出（167ms、cubic-out），窗口只剩 3D 视图；**模型不动、不重新取景**——面板本来就是盖在视图上的，收走只是把底下露出来。淡出跑完才 `SetShown(false)`，所以看不见的面板不会吃掉点击。再按一次 Space，或游标停在萤幕左右任一边 8 设计像素内 400ms，就拿回来；游标在输入框里的时候 Space 不作用。收起时左上角有「Space 顯示面板」（走既有的 notice）。
- **切页有动效**（T11）：开出来的页面从左边 24 设计像素滑进来并淡上去（167ms、cubic-out），前几行再依序淡入（每行 40ms，上限前 24 行、前 10 个梯次）；hover／按下是控件样式自己的 `TransitionDuration`（0.12）。只动 render opacity 与 render offset，**不碰 layout**。页面是建好、可以点了之后才开始动的，动画期间按什麽都立刻生效；连续三帧超过 12ms 就自动关掉，`ok.ReaderMotion 0` 可以手动关掉。
- **读卡主干全通**（实机）：扫目录 → 选卡 → 载入 3D → 换服装；进度条、通知框、相机列、卡片墙缩图、右栏抽屉、MCP 全部照常。

### 刻意偏离设计规范的地方（理由都是**看得到、按得到比合规重要**）

| 规范 | 实作 | 为什么 |
|---|---|---|
| 滑块 10×10 | **14×14** | 这是 1080 高画面上的设计像素，10 在 1280×720 窗口里只有 6.7 个实际像素，而滑块就是整个拖曳目标 |
| 勾选框／单选 13×13 | **18×18** | 同上，13 不到 9 个实际像素。18×18 用真实滑鼠点过，点得中 |
| 素材格 54×54、只有 8px 序号、没有标题 | **84×112，有标题，没有序号** | 54 塞不下中文标题，而两张同髮型的 mod 缩图是靠名字分辨的（「類型 1881・模組」） |
| 右栏 18 个区块一屏全展开、不可折叠 | **预设展开，但仍可折叠** | KK 的区块每个几行；这裡光「動作與表情」一个就比面板高（量到内容 3870、面板 980），不给折就只能一直滚 |
| 卡片墙 6 栏 × 2 列、灰度 | **两栏、保留彩色** | 六栏要在 380 宽的栏位里把卡缩到看不清；灰度会让「靠缩图认人」这件事变难，而那正是卡片墙的用途 |
| 素材格的 8px 序号 | **不做** | 格子的标题本来就带编号（`類型 1881・模組`），再放一个序号就是同一格裡第三种文字。规范的格子没有标题才需要序号 |
| 右栏「哪一页显示哪些工具」 | **不做** | KK 的 18 个区块是编辑器各页的工具，所以要跟著页面换；这裡右栏的四块（表情、左右手、动画、人物编辑）是角色的全域状态，每一页都用得到，跟著页面藏起来只会让人找不到 |
| 面板收起状态存档 | **不存** | 下次启动一定是两块都在。开起来是空画面，会让人以为读卡器坏了 |
| 整屏卡片墙 | **不做，卡片墙留在左面板** | 2026-11-28 协调者替使用者定的：整屏牆要动的是整个版面的骨架（左面板本来就不准盖掉相机列与 3D 视窗），为一套皮肤改骨架不值得。不要再把这条当待办 |
| 行进场逐行延迟 40ms（不限行数） | **只对前 24 行、前 10 个梯次** | 规范的示意图是 7 行；这裡「全部屬性」一页 60 行，照抄要两秒半才到齐 |
| hover 120ms、按下 90ms 两个时长 | **都是 0.12** | DreamGUI 一个 style struct 只有一个 `TransitionDuration`；0.12 仍在规范允许的 90–200ms 内 |

### 没做的

T1–T14 都收掉了（做了、或列进上面的偏离表）。留著的只有两条**量不出来的验收**，不是没做的功能：

| # | 项目 | 状态与我的判断 |
|---|---|---|
| T11 验收第 1 条 | 「切 10 页，Game 增量 ≤ 0.3 ms」 | **没量到**。用 `stat unit` 截图量了两组 on／off（各 18 次切页）：2.62／1.91 与 1.93／2.43，两组方向相反——差异落在这个量法的杂讯里（约 ±0.7ms）。要判这一条得用 CSV profiler 取动画那几帧的 Game 分布。静止时没有常驻成本 |
| T14 效能那条 | 「模糊 pass ≤ 0.4 ms」 | **没判定**。A／B 量到 2.86ms／2.17ms（差 0.69ms），但重测时另一个 session 的 Unreal 开始吃 GPU，机器不安静，那个数只能当上限。要判这一条得在空机上用 GPU profiler |

两条都要**空机**才量得出来（C 在跑街区、F 在跑配种的时候别量，量到的只是别人的 GPU）。

### 验到哪里、哪里没验到

- **101 张 CrowdAPNG 全扫过**（`Tools\lua\lua.exe Tools\tests\reader_ui_sweep.lua --set swiss`）：
  第一轮四页（配件›全部屬性、配件›飾品、衣服›外觀選擇、人物卡總欄›人物卡）**404 checks／0 bad**；
  第二轮两个素材格页加上「空页」判定 **202 checks／0 bad**。
- **12 张极端卡 × 两套 DreamGUI 介面**（本机整个卡片库里挑出来的：档案最大的 C049／C048／C052／C057
  各 130–157 MB、最小的 C006／C067／Male01／minimal_kks、`[KK]` 来源的 lan 与两张洛天依、
  以及一张自己造的「无暱称＋60 字档名」）：**swiss 48 checks／0 bad、classic 48 checks／0 bad**。
- **legacy 扫不了，也不需要扫**：它根本没有 DreamGUI 树（`Sets()` 里它连 `Content` 都没有），
  `ok.ReaderScreen` 回「no reader screen」。它的卡片列是 UMG 的单行文字列，长档名在面板边缘被裁掉、
  不会溢出到别处——也就是说它没有 `CardTile`／`PickTile`，这一类问题在它身上不存在。

### 打包版验到哪里（2026-11-28）

> 打包版可以用 MCP 驱动，不必人手点。整轮有现成的一行：
> `Tools\lua\lua.exe Tools\tests\package_reader_smoke.lua <套件资料夹>`——起来、开卡、换衣服、
> 三套 UI 各切一次并确认重开存得住、截图、停，哪一步失败就印出重跑那一步的命令。打完包就跑它。
> 机制（`OK_ROOT` 加 `ok-game-mcp.exe call`）与注意事项在
> [STREET_SOCIAL_GAME_MCP.md](STREET_SOCIAL_GAME_MCP.md)「驅動套件裡的遊戲／讀卡器」。
>
> 页面定义有**两个**来源：stage 自己的 `Config/ReaderEditor/`，以及套件根目录那一份
> （stage 没有时，启动器用 `-ReaderPages=` 指过去）。两个都搬走，读卡器才会退回 builtin 版型——
> 2026-11-28 做反面测试时量到的，只搬走一个它照样是好的。


在树里过不等于打包版能用。这一轮照 F 踩到的那类问题（打包版少了 `RESOURCES.json`，GUI 正常、CLI 整条死）
把三套 UI 在**打包版**里实走一遍，查出两个本来就坏的东西，都修了：

| 查的事 | 结果 |
|---|---|
| `-ReaderUI=swiss` 起得来 | 可以；`ok.ReaderUI state` 答 `ui=swiss saved=…` |
| 每套读到**自己**的页面定义 | 修好后可以：swiss 读 stage 自己的 `pages.swiss.json`（9 分类 32 页 0 problems），classic 读同一个资料夹的 `pages.json`（9 分类 41 页 0 problems）。**修之前打包版根本没有这个资料夹**，启动器指回 checkout，别人机器上就是 builtin 的 49 页 |
| `設定 › 介面風格` 换得动 | 可以，classic 与 swiss 两套的那一页都在打包版里点过 |
| **换了存得住（重开还是那套）** | 修好后三套都可以。**修之前一套都存不住**：`UGameUserSettings::ValidateSettings()` 版本验不过时会 `FindBranch("GameUserSettings")->Delete()`，把整个 GameUserSettings.ini 清掉（种在旁边的探针段一起消失）。选择改存 `<Saved>/Config/<平台>/OKReaderUi.ini` 后才留得下来 |
| `ok.ReaderUI use <名称>` | classic／swiss／legacy 三套都换得动，也都写得进档案 |
| 打包自检挡不挡得住 | 挡得住：拿掉 `pages.swiss.json` → `reader UI set page definition missing`；从 manifest 拿掉 `UI/ReaderSwiss/WBP_ReaderScreen.uasset` → `reader UI set not cooked into the pak` |

用的包：`Saved/StreetSocial/Build/StudioUiSets1128b.stage`（`rebuild_street_social_runtime.lua --studio`，
第二轮用 `--skip-cook --skip-base` 只重编执行档），自检跑的是
`package_studio_release.lua --program-only --out E:\OKPackage\UiSetsCheck`（唯一的 failure 是既有的
`breeding not tried`，跟 UI 无关）。

没在打包版里验的：各套的版面扫描（`reader_ui_sweep.lua` 那 101 张与 12 张极端卡都是在树里跑的；
版面是同一批 `.dui`，打包版只是换个载入来源）、以及下面那两条要空机才量得出来的效能项。

### 不只是 UI：读卡器用普通档案 IO 读的资料

同一类问题不限于版面。读卡器还有一批资料是用普通档案 IO 读的（色彩转换表、ramp 目录、动作目录、
身体互动资料、几份设定与文字表），少了多半**不会崩，只会静默退回预设**。盘点表、每一项缺了会怎样、
自检加在哪里，在 [READER_LOOSE_FILES_IN_PACKAGE.md](READER_LOOSE_FILES_IN_PACKAGE.md)；
那份文件里也更正了下面这段关于页面定义的说法（旧套件的页面定义其实读得到，是经由启动器）。

### 照使用者的方式走一遍，发现了什么

三套介面各走一遍、把看得到的控制一个一个按过去的结果（六条编号发现，按「使用者照正常流程会不会踩到」
排序，哪几条修了）在 [READER_WALKTHROUGH_FINDINGS_20261128.md](READER_WALKTHROUGH_FINDINGS_20261128.md)。

### 预设介面也有同一个缺陷（没改，等你决定）

`DUI/Reader/Controls/CardTile.dui`（classic 自己的那份）的标题**没有** `OverflowType` 与高度上限，
所以「**档名长且卡内没有暱称**」的卡在 classic 的卡片墙上会换成四行、**压在缩图上**（2026-11-28 实机拍到）。
swiss 那两个档案已经修了，classic 没动，因为这一轮的硬性要求是预设介面一帧都不能变。

- 触发条件很窄：卡片墙平常显示的是暱称，只有没有暱称时才退回档名；这批 129 张本机卡最长的档名是 19 字，
  两行就放得下，所以日常看不到。
- 要修的话就是 swiss 那两行：`OverflowType = Ellipsis` 加 `@slot { MaxDesiredSize = (0, 36) }`
  （classic 的格子是 252 高、内距留 252-212-4 = 36）。`PickTile.dui` 同理（150-110-2 = 38）。

### 其他覆盖缺口

- **`pagefit` 判不出横向溢出**。上面那个缺陷就是这样漏掉的——标题是绝对定位在格子下方的，长标题不会把
  格子撑高，高度没变所以 `pagefit` 说 ok。往后加会换行的东西，要嘛比照 swiss 办理，要嘛自己看一眼。
- **「部件特别多」这个维度压不到版面**：配件›全部屬性 列的是固定的属性清单，实测七张差异很大的卡
  都落在 3546–3660 之间（只有空壳测试卡 minimal_kks 是 274）。真正随配件数变的是模型与素材格的内容，
  不是这一页的长度。
- **真实卡片的档名都不长**：本机 129 张最长 19 字，所以「长名字」这一类只能靠自己造卡试。
- `Spin`／`Radio`／`Progress`／`Color` 四个控件**编得过、也套了样式，但没有在画面上看过**——
  只有 mod 页会用，本机装的 mod（Hello）只有勾选框。
- 设计包的 `tools/verify_ui.py` 没跑：专案不收 `.py`，而且它量的是设计稿，不是这里的实机画面。

---

## 4. DreamGUI 控件外观：只能从 style struct 改

**这条是查证过的事实，别再试错一遍。**

`Native.Slider` **不吃**自己写的 `Fill`／`Handle` 子 widget。`UDreamSlider` 的注解讲得很清楚：它的五个节点（track、fill area＋fill、handle area＋handle）是**程式建的，不是资产**，`Fill`／`Handle` 这两个属性是指向那些程式建出来的节点的 `TWeakObjectPtr`，不是 `.dui` 可以填的插槽。

另一条同类的事实（2026-11-28 踩过）：`UOKDreamControl` 上那些节点栏位（`Button`／`Picture`／`Face`／`Swatch`…）绑到的是 **`UDreamWidget`**，
不是元件本身。把 `Face` 宣告成 `UDreamRectBlock*` 编得过、跑起来永远是 null，什麽也没画；要 `Cast<UDreamRectBlock>(Face->GetVisual())`。
**这种 null 在画面上看起来像「效果很淡」而不是「没生效」**，别用肉眼判，截图逐像素量（当时四格的框都是 (219,217,210) 1px，改对之后选中那格是 (0,0,0) 2px）。

能改外观的是控件自己的 style struct，定义在 `Plugins/DreamGUI/Source/DreamGUIControls/Public/Controls/DreamControlStyles.h`：

| struct | 有用的栏位 |
|---|---|
| `FDreamSliderStyle` | `TrackThickness`、`TrackColor`、`FillColor`、`HandleSize`(FVector2D)、`Handle{Normal,Hovered,Pressed,Focused,Disabled}`、`TransitionDuration` |
| `FDreamTextInputStyle` | `Height`、`CornerRadius`、`Background{,Hovered,Focused,Disabled}`、`TextColor`、`PlaceholderColor`、`FontSize`、`CaretColor`、`CaretWidth`、`SelectionColor`、`ErrorColor` |
| `FDreamDropdownStyle` | `Height`、`CornerRadius`、`Face{Normal,Hovered,Pressed,Focused,Disabled}`、`TextColor`、`ArrowColor`、`ListBackground`、`ItemHeight`、`Item{Hovered,Focused,Disabled}`、`CheckColor`、`FontSize` |
| `FDreamToggleStyle`／`FDreamRadioButtonStyle` | `BoxSize`、`TickSize`／`DotSize`、`CornerRadius`、`Box{Normal,Hovered,Pressed,Focused,Disabled}`、`TickChecked`／`DotChecked`、`TickUnchecked`／`DotUnchecked` |
| `FDreamProgressBarStyle` | `Height`、`CornerRadius`、`TrackColor`、`FillColor` |
| `FDreamSpinBoxStyle` | `Height`、`CornerRadius`、`ButtonWidth`、`Button{Normal,…}`、`FieldBackground{,Hovered}`、`TextColor`、`FontSize` |
| `FDreamScrollBoxStyle` | `Background`、`CornerRadius`、巢状的 `Bar`：`Bar.Thickness`、`Bar.CornerRadius`、`Bar.TrackColor`、`Bar.Handle{Normal,Hovered,Pressed,Focused}` |

### 「停用」只改盒子颜色，而且要往上问

停用**不会**改文字颜色，只换控件盒子的那一个颜色。所以在透明按钮上，停用的淡底反而比正常的透明更明显，黑字照旧——等于反向讯号。浅色 set 因此用 `DisabledDim` 把整个控件淡掉。

判断式是重点：**读卡器很少停用单一控件**，它停用的是整个面板（套外观素材时的 `ShapePanel`）或整个控制器（写人物卡时），而 UMG 的子控件自己的 enabled 旗标仍是 `true`——`S->GetIsEnabled()` 在一整页冻住时每个控件都说「我好得很」。`UOKDreamControl::Sync` 因此往上走整条 parent 链问，链尾的控制器是 `UUserWidget`、不在 `GetParent()` 链上，要另外问一次。

**这只是外观**：`IsOperable()`（以及 MCP 报什么、拒绝什么）仍只看控件自己的旗标，没有跟着放宽——改它会动到 `ui_press`／`ok.ReaderScreen` 在那些时段的行为，而别的 session 的脚本正在用。

---

## 5. MCP

新 UI 的控制 MCP 读得到也改得到（AGENTS.md 的要求），因为 UMG 那层是共用的模型：

| 工具 | 在第二套 UI 上 |
|---|---|
| `ui_widgets` | 照常列出画面上的按钮与控制项（2026-11-28 在 swiss 上实测：相机列、分类栏、二级选单、滑杆、数值栏、`OutfitCombo` 全在） |
| `ui_set`／`ui_press` | 照常（实测 `ui_set OKGalleryWidget/OutfitCombo = 服裝 3`，模型换了服装） |
| `ui_state`／`ui_screenshot`／`ui_mouse` | 照常（`ui_mouse` 实测点得中 18×18 的勾选框、hover 得到滑杆） |
| `reader_call state` | `screen` 多了 `ui`（`classic`／`swiss`）；`legacy` 时没有 `screen` 物件，改报最上层的 `reader_ui` |
| `ui_exec` | `ok.ReaderUI list｜state｜use <名称>` 切换与查询；版面导览仍是 `ok.ReaderScreen tab｜category｜sub｜press｜set｜width` |
| `ui_exec ok.ReaderGlass 0｜1` | 毛玻璃的开关。0 = 纸 96%、不模糊（规范的降级，也是量测用）。预设 1；介面没有玻璃节点的话这个开关没有作用 |
| `ui_exec ok.ReaderScreen panels ｜ panels 0｜1` | 查询与设定两侧面板收起／展开（`space_hides=` 说这一套吃不吃 Space）。要拍只有模型的画面时用 `panels 0` |
| `ui_exec ok.ReaderMotion 0｜1` | 切页动效的开关（量测、或不想要动效的人）。预设 1；介面本身没有动效的话这个开关没有作用 |
| `ui_exec ok.ReaderScreen pagefit` | 两行：`pagefit` 是左边那一页，`rightfit` 是右栏（区块数、内容高、视窗高、`scroll_end`、`need`、`view_fraction`）。两边都该是 `ok` |

素材格的格子**不在** `ui_widgets` 里（配件页 7885 项，列出来没有意义）——两套介面都一样，不是第二套的毛病。
格子用 `ui_mouse` 点，资料用 `reader_call appearance_page`（`page`：`eyebrow`／`hair`／`accessory`）与 `reader_call ops` 读写。

`rightfit` 是 2026-11-28 加的，起因是右栏的捲动范围会过期：`UDreamScrollBox` 只在 `AddContent` 时取一次内容高度，
折一个区块之后内容从 3870 掉到 1700、`scroll_end` 还停在 3052（往下多滚一千三百多像素的空白）。
`UOKReaderScreen::Tick` 现在每隔几帧重取一次（左边那一页 2026-11-18 就这么做了），`rightfit` 的判断是**双向**的，
所以「滚过头」也会报 MISMATCH。

---

## 6. 相关档案

| 档案 | 作用 |
|---|---|
| `Source/OpenKoikatsu/OKReaderUi.h/.cpp` | UI 集合的注册表、解析（旗标 → 旧旗标 → 存档 → 预设）、存档 |
| `Source/OpenKoikatsu/OKReaderScreen.cpp` | `SwitchTo`、`ok.ReaderUI`、`BuildUiSetPage`（设定页）、`PaintEntry`、`NoticeOnPaper`、按集合取 widget 路径／页面档／版面数字 |
| `Source/OpenKoikatsu/OKGalleryWidget.cpp` | 启动时按集合决定开不开 DreamGUI 画面；`AdoptReaderScreen` |
| `DUI/SwissPreset.dui` | 瑞士配色与字阶（preset 的全部名称，值换掉） |
| `DUI/ReaderSwiss/` | 第二套的 widget 树 |
| `Config/ReaderEditor/pages.swiss.json` | 第二套的页面定义 |
| `Tools/build_reader_ui.lua` | `--set <名称>｜all` 编 widget 蓝图 |
