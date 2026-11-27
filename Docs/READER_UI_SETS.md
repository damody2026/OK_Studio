# 读卡器的多套 UI 与切换机制（2026-11-28）

读卡器（`CardReaderDevelopment.cmd`）的界面不再只有一套。**UI 集合（UI set）**是一整棵自己的 widget 树——版面、控件外观、配色、字阶都是自己的——共用同一份人物数据、同一套页面机制、同一个 MCP 接口。加一套 UI 的代价是一棵 `.dui` 树加注册表里的一行，不是复制一份 `UOKReaderScreen`（3470 行）。

目前三套：

| 名称 | 画面 | widget 来源 | 页面定义 |
|---|---|---|---|
| `classic`（预设介面） | 2026-11-18 起的版面：左栏分页与分类、中间 3D 视窗、右栏抽屉（[CARD_READER_DREAMGUI.md](CARD_READER_DREAMGUI.md)） | `DUI/Reader/` → `/Game/UI/Reader/` | `Config/ReaderEditor/pages.json` |
| `swiss`（瑞士风格） | 四区网格、纸与墨加一点红、两级字阶、细线无圆角 | `DUI/ReaderSwiss/` → `/Game/UI/ReaderSwiss/` | `Config/ReaderEditor/pages.swiss.json`（22 页） |
| `legacy`（旧版 UMG） | 最早的 UMG 画面 `UOKGalleryWidget`，留着做对照 | 没有 DreamGUI 画面 | `Config/ReaderEditor/pages.json` |

**预设仍然是 `classic`，没有退步。** 什么都不指定时开的就是它（2026-11-28 实机确认：`ok ui=classic ... pages=ReaderEditor/pages.json`）。

## 怎么切换

四个入口，优先级从高到低：

1. **启动参数**：`CardReaderDevelopment.cmd -- -ReaderUI=swiss`。
   `-LegacyReader` 仍然有效，等于 `-ReaderUI=legacy`（旧旗标没有废除）。
   MCP：`reader_launch` 的 `extra: ["-ReaderUI=swiss"]`。
2. **画面上的选单**：`设定 › 介面风格`（三套 UI 里都有这一页）。按下去立刻换，并存下来。
3. **主控台指令**（给 MCP `ui_exec` 与测试用）：
   ```
   ok.ReaderUI list              列出每一套，* 是目前这套
   ok.ReaderUI state             ok ui=swiss label=瑞士風格 screen=up saved=swiss pages=...
   ok.ReaderUI use <名称>        立刻换成那套，并存下来
   ```
4. **存下来的选择**：`Saved/Config/WindowsEditor/GameUserSettings.ini` 的 `[OK.Reader] UiSet`。上面三种方式选过之后，下次开读卡器就是它；没选过就是 `classic`。

打错名字不会让读卡器没有画面：log 里写出「没有这个名称、有哪些」，照样开预设那套（`OKReaderUi::Active()`）。

### 换的时候发生什么

切换是**立刻生效**的，不必重开读卡器——人物、服装、相机、编辑到一半的数值都留着。原因是**UMG 控制项才是模型**：`UOKCharacterController` 那棵 UMG 树持有全部状态与处理常式，DreamGUI 画面只是镜像它（[CARD_READER_DREAMGUI.md](CARD_READER_DREAMGUI.md) 的架构图）。所以换 UI 只是把上面那层换掉：

```
UOKReaderScreen::SwitchTo(name)
  ├ OKBusy::FScope「切換介面：…」      ← 重建页面会超过 0.5 秒，挂进度条（走 marquee，不编百分比）
  ├ 旧画面：ClearCardTiles() → AdoptReaderScreen(nullptr) → RemoveFromParent()
  ├ OKReaderUi::Use(name) / Save(name)
  └ 新画面：Open(controller) → AdoptReaderScreen(screen)
```

`UOKCharacterController::AdoptReaderScreen` 是 UMG 那层藏起来／还原的唯一出口（透明＋`HitTestInvisible`＋内容 `Collapsed`，或反过来），启动路径与切换共用它，不会两边写法不一致。
新画面开不起来（例如那套的 widget 还没编）时，读卡器**留在旧版 UMG 控制项上**并在通知框说明，不会变成什么都没有。

2026-11-28 实机走过：`swiss → classic → legacy → swiss` 四段都成功，角色与服装 3 全程保留，没有崩溃；主控台指令与画面上的按钮两条路径都试过。

## 第二套（swiss）做到哪里

资料来源是使用者给的设计包 `OKStudio-UI-Swiss-v0.21.1.zip`（瑞士国际主义；解在 `Saved/Incoming/okstudio-ui-swiss/`，**不进版控**：里面有原作衍生的截图）。包里的 `design/tokens.json` 是唯一数值源，`docs/TASKS.md` 是 T1–T14 任务单。

**做了的**：

- **四区网格**：分类栏 127 ＋ 参数栏 430（两者合起来是左面板 557）、3D 视窗、工具栏 279；顶栏 76 高。左面板右缘仍可拖拉**加宽**，但最小就是设计宽度（缩进去就不在网格上了，`OKReaderUi::FStyle::LeftMin`）。
- **三色两字阶**：纸 `#F2EFE8`、墨 `#000000`、红 `#DA291C`，其余一律由透明度派生（0.10／0.20／0.55）；页标题 40，其余 11–12。写在 `DUI/SwissPreset.dui`。
- **直线**：圆角、阴影、渐层全部关掉，分隔线是 20%／10% 墨色细线。
- **自己的资讯架构**：编辑分页 6 类 22 页（设计包重排的 `pages.json`），预设那套的 `pages.json` 一个字都没动，两份互不影响。
- **忙的时候看得出来**（2026-11-28 补）：进度条是墨色（不是 DreamGUI 预设的蓝）、通知文字是墨色或红色（不是为深色介面挑的青／黄／橘／绿，那些在纸上几乎看不见）、**此刻不收输入的控件整个淡到 40%**。
  最后一条尤其要紧：读卡器很少停用单一控件，它停用的是**整个面板**（套用外观素材时的 `ShapePanel`）或**整个控制器**（写人物卡时），
  而 UMG 的子控件自己的 enabled 旗标仍是 true，所以 `S->GetIsEnabled()` 在一整页冻住时每个控件都说「我好得很」——
  `Sync` 因此是往上走整条 parent 链问（链尾的控制器是 `UUserWidget`，不在 `GetParent()` 链上，要另外问一次）。
  预设介面的控件是实心的，本来就有停用色，所以 `DisabledDim` 留 1 ＝ 不碰它。
  **这只是外观**：`IsOperable()`（以及 MCP 报什么、拒绝什么）仍只看控件自己的旗标，没有跟着放宽——改它会动到
  `ui_press`／`ok.ReaderScreen` 在那些时段的行为，而别的 session 的脚本正在用。
- **目前在哪一页看得出来**（2026-11-28 补）：分类栏与二级选单上，你正在的那一项带红色淡底。
  原本只有「其余项淡到 70%」这一个标记 —— 那在预设介面够用（它的按钮是实心的，一个变暗的实心方块看得出来），
  但瑞士的按钮是透明的，于是只剩文字 100% 黑对 70% 黑，**第一眼根本看不出自己在哪**（这是我把按钮改透明时带进来的）。
  做法是 `OKReaderUi::FStyle::CurrentMark`：留空（预设介面就是留空）＝ 维持原本只靠变暗的行为，一个像素都没变；
  给了颜色就画上淡底（`PaintEntry`，`OKReaderScreen.cpp`）。不用墨色实心，因为标记只换按钮样式不换文字颜色，
  填满墨色会变成黑底黑字 —— 和 `TabOn` 不填满是同一个理由。
- **读卡主干全通**（实机）：扫目录 → 选卡 → 载入 3D → 换服装；进度条、通知框、相机列、卡片墙缩图、MCP 全部照常。

- **控件外观**（T3／T4／T5／T6，2026-11-28 补）：滑杆是 2px 墨 20% 轨道＋墨色方形滑块、hover 变红（`tokens.control.slider.thumbHover`）；输入框、下拉、数字框是淡墨色凹槽、无圆角、墨色文字；勾选框与单选都是方框（瑞士没有圆控件），下拉清单画在**不透明**的纸色上（它浮在 3D 视窗上）。

**怎么改到的（这条是事实，别再试错一遍）**：**`Native.Slider` 不吃自己写的 `Fill`／`Handle` 子 widget。**
`UDreamSlider` 的注解讲得很清楚——它的五个节点（track、fill area＋fill、handle area＋handle）是**程式建的，不是资产**，
`Fill`／`Handle` 这两个属性是指向那些程式建出来的节点的 `TWeakObjectPtr`，不是 `.dui` 可以填的插槽。
能改外观的是**控件自己的 style struct**（`Plugins/DreamGUI/Source/DreamGUIControls/Public/Controls/DreamControlStyles.h`），
在 `.dui` 里写成 `StyleSource = Inline` 加上 `Style.<栏位>`：

| 控件 | 有用的栏位 |
|---|---|
| `FDreamSliderStyle` | `TrackThickness`、`TrackColor`、`FillColor`、`HandleSize`(FVector2D)、`Handle{Normal,Hovered,Pressed,Focused,Disabled}`、`TransitionDuration` |
| `FDreamTextInputStyle` | `Height`、`CornerRadius`、`Background{,Hovered,Focused,Disabled}`、`TextColor`、`PlaceholderColor`、`FontSize`、`CaretColor`、`CaretWidth`、`SelectionColor`、`ErrorColor` |
| `FDreamDropdownStyle` | `Height`、`CornerRadius`、`Face{Normal,Hovered,Pressed,Focused,Disabled}`、`TextColor`、`ArrowColor`、`ListBackground`、`ItemHeight`、`Item{Hovered,Focused,Disabled}`、`CheckColor`、`FontSize` |
| `FDreamToggleStyle`／`FDreamRadioButtonStyle` | `BoxSize`、`TickSize`／`DotSize`、`CornerRadius`、`Box{Normal,Hovered,Pressed,Focused,Disabled}`、`TickChecked`／`DotChecked`、`TickUnchecked`／`DotUnchecked` |
| `FDreamProgressBarStyle` | `Height`、`CornerRadius`、`TrackColor`、`FillColor` |
| `FDreamSpinBoxStyle` | `Height`、`CornerRadius`、`ButtonWidth`、`Button{Normal,…}`、`FieldBackground{,Hovered}`、`TextColor`、`FontSize` |

**没做的（照实写）**：

- **两处刻意偏离规范的尺寸，理由都是按得到比合规重要**：滑块画 **14×14** 不是 10×10，勾选框与单选画 **18×18** 不是 13×13。这些是 1080 高画面上的设计像素，所以 10 在 1280×720 的窗口里只有 6.7 个实际像素、13 不到 9 个，而滑块与方框就是整个拖曳／点击目标。18×18 那个 2026-11-28 用真实滑鼠点过，点得中。
- **卡片墙没有改成 6 栏 × 2 列的灰度墙**（T10）：卡片列表在左面板里（557 宽），不是整屏，照搬会挤成一团。
- **数字框、下拉、勾选的样式只在读卡器会用到的那几个页面看过**；`Spin`／`Radio`／`Progress`／`Color` 四个只有 mod 页会用，本机装的 mod（Hello）只有勾选框，所以那四个**编得过、也套了样式，但没有在画面上看过**。
- **素材格（T8）、右栏 18 区块工具面板（T9）、分组标题（T7）、动效（T11）、浮层与毛玻璃（T13／T14）都没做。**
- 设计包的 `tools/verify_ui.py` 没有跑（专案不收 `.py`；而且它量的是设计稿，不是这里的实机画面）。

## 再加第三套

1. `DUI/<Name>/` 底下放一棵树：`ReaderScreen.dui` 加 `Controls/*.dui`，`class` 行指向 `/Game/UI/<Name>/…`。
   最省事也最不会出错的起手式是照抄一套现成的再改（Swiss 就是这样来的）：
   ```powershell
   # 复制 DUI/Reader → DUI/<Name>，把 class 行与 use 行换掉，再改几何
   ```
   **名字是契约**：`UOKReaderScreen` 按名字找 `LeftPanel`、`RailHost`、`SubMenuHost`、`CategoryTitle`、`LeftScroll`、`LeftResizeHandle`、`CameraBar`／`CameraBarHost`、`NamePlate`／`CardName`、`RightPanel`、`RightScroll`、`PluginHost`、`Notice`／`NoticeText`、`Busy`／`BusyText`／`BusyBar`、`Tab0`–`Tab3`、`BackToLauncher`。版面随你排，名字不能改也不能少。
2. 要自己的配色就再写一份 preset：**复制** `Plugins/DreamGUI/DUI/Presets/*.dui` 到 `DUI/`，改值、保留全部名称（同名宣告两次是 `DUI3014`，所以不能 `use` 别人的再覆盖），然后那棵树的每个档案 `use "<你的>.dui" as ui`。
3. `DUI/<Name>/widgets.json` 列出每个 widget（`parent` 一律 `/Script/OpenKoikatsu.OKDreamControl`，画面本身是 `/Script/OpenKoikatsu.OKReaderScreen`）。
4. 编出 widget 蓝图：
   ```powershell
   .\Tools\lua\lua.exe Tools\build_reader_ui.lua --set <Name>
   ```
   （`--set all` 编全部；需要先建好编辑器目标。编辑器开着时存档 `.dui` 会自动重编。）
5. `Source/OpenKoikatsu/OKReaderUi.cpp` 的 `Sets()` 加一笔：`Name`／`Label`／`About`／`Content`（就是 `<Name>`）／可选的 `PagesFile`／`FStyle`（面板宽度、顶栏高度那几个 C++ 才知道的数字）。
   **如果你那套的按钮是透明的或底色是浅的，这三个旗标都要给**：`CurrentMark`（否则「你在哪一页」只剩文字深浅，等于没有标记）、
   `DisabledDim`（否则冻住的页面看起来仍然可按）、`bNoticeOnPaper`（否则控制器那些为深色介面挑的青／黄／白通知在浅底上看不见）。
   这三条都是**浅色或透明介面才会踩到的坑**，预设介面不受影响，所以不会有人替你先发现。
6b. **控件的外观不在 preset 里**：`Native.Slider`／`TextInput`／`Dropdown`／`ProgressBar`／`ScrollBox` 这些控件各自有
   style struct，preset 的 `style` 区块碰不到它们，不写就是 DreamGUI 的预设深色与蓝色。连**画面自己的**
   `BusyBar`、`LeftScroll`／`RightScroll` 也要写（它们在 `ReaderScreen.dui` 里，不在 Controls/）。
   巢状的也可以：`Style.Bar.Thickness`、`Style.Bar.HandleNormal`（ScrollBox 的捲軸）。
6. `Config/DefaultGame.ini` 加 `+DirectoriesToAlwaysCook=(Path="/Game/UI/<Name>")`（这些资产是按路径载入的，没有地图参照它们，不加就不会进包）。
7. 要自己的页面就加 `Config/ReaderEditor/pages.<name>.json`（schema 见 [READER_DATA_DRIVEN_PAGES_DESIGN.md](READER_DATA_DRIVEN_PAGES_DESIGN.md)；`builder` 只认 C++ 认得的那几个）。
8. `Tools\lua\lua.exe Tools\tests\test_reader_pages.lua`：里面有一条会检查每一套宣告的 `Content` 资料夹与 `PagesFile` 真的存在。

## MCP

新 UI 的控制 MCP 读得到也改得到（AGENTS.md 的要求），因为 UMG 那层是共用的模型：

| 工具 | 在第二套 UI 上 |
|---|---|
| `ui_widgets` | 照常列出画面上的按钮与控制项（2026-11-28 在 swiss 上实测：相机列、分类栏、二级选单、滑杆、数值栏、`OutfitCombo` 全在） |
| `ui_set` / `ui_press` | 照常（实测 `ui_set OKGalleryWidget/OutfitCombo = 服裝 3`，模型换了服装） |
| `ui_state` / `ui_screenshot` | 照常 |
| `reader_call state` | `screen` 多了 `ui`（`classic`／`swiss`）；`legacy` 时没有 `screen` 物件，改报最上层的 `reader_ui` |
| `ui_exec` | `ok.ReaderUI list｜state｜use <名称>` 切换与查询；版面导览仍是 `ok.ReaderScreen tab｜category｜sub｜press｜set｜width` |

## 相关档案

| 档案 | 作用 |
|---|---|
| `Source/OpenKoikatsu/OKReaderUi.h/.cpp` | UI 集合的注册表、解析（旗标 → 旧旗标 → 存档 → 预设）、存档 |
| `Source/OpenKoikatsu/OKReaderScreen.cpp` | `SwitchTo`、`ok.ReaderUI`、`BuildUiSetPage`（设定页）、按集合取 widget 路径／页面档／版面数字 |
| `Source/OpenKoikatsu/OKGalleryWidget.cpp` | 启动时按集合决定开不开 DreamGUI 画面；`AdoptReaderScreen` |
| `DUI/SwissPreset.dui` | 瑞士配色与字阶（preset 的全部名称，值换掉） |
| `DUI/ReaderSwiss/` | 第二套的 widget 树 |
| `Config/ReaderEditor/pages.swiss.json` | 第二套的页面定义 |
| `Tools/build_reader_ui.lua` | `--set <名称>｜all` 编 widget 蓝图 |
