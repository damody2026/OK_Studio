# 读卡器 KK／KKS 两套 UI 对齐原作捏人画面的位置（2026-12-21）

协调者转达使用者：「幫我處理 KK 跟 kks風格的排版位置跟原作差異過大 問題」。只改 `kk`（`DUI/ReaderKK/`）与 `kks`（`DUI/ReaderKKS/`）两套，其他 UI set 不动；只验 1920×1080 及以上（使用者更正：720p 不处理）。

## 原作数值从哪来

原作捏人画面是内建场景 `CustomScene`（KK：`Koikatu_Data/level2`；KKS：`KoikatsuSunshine_Data/level3`，场景序号由 `globalgamemanagers` 的 BuildSettings 查到），不在 abdata。用本机一次性的读取脚本（UnityPy，脚本在 scratchpad，不进版控）把场景里每个 `RectTransform` 的 anchorMin/Max、anchoredPosition、sizeDelta、pivot 换算成 1920×1080 画布上的矩形，并解出 `LayoutElement`／`VerticalLayoutGroup`／`GridLayoutGroup` 的原始字段（版面多由 LayoutGroup 驱动，场景里存的子项 sizeDelta 是 0）。只取数值，没有复制任何原作素材。

本机结果（不进版控）：`E:\OpenKoikatsu\Saved\KKMakerLayout\kk_customscene_rects.txt`、`E:\OpenKoikatsu\Saved\KKMakerLayout\kks_customscene_rects.txt`。

| 区块 | 原作节点 | KK（1920×1080） | KKS（1920×1080） |
|---|---|---|---|
| 顶部分类图示 | `CvsMainMenu/BaseTop/tgl*` | 64×64，从 (4,4) 起每格 72（间距 8），7 格 | 72×72，从 (4,4) 起每格 72（相接），7 格 |
| 图示后的格子 | `tgl_BGM` | 96×64，x 508 | 104×64，x 508 |
| 服装选择 | `CvsCoordinateType/coordinateType` | x 632，标题 208×32（y 4）+ 下拉 208×32（y 34），到 y 66 | x 632，标题 280×48（y 4）+ 下拉 208×32（y 52），到 y 84 |
| 左侧子项列表 | `CvsMenuTree/00_FaceTop`（VerticalLayoutGroup spacing 8）+ `tglAll` LayoutElement | (4,96)，每项 120×32，间距 8 | (4,96)，每项 124×32，间距 8 |
| 参数窗 | `tglAll/AllTop`（LayoutElement min 456） | x 148，y 96，宽 456（到 x 604） | 同左 |
| 参数行 | `sldTemp` | 行高 36，无间距；名称 x+8 宽 160；滑杆宽 144；数值 40；重置 54×24 | 同左 |
| 右侧面板 | `CvsDraw/tglPopup` + `Top` | 顶端折叠钮 192×24（y 0），面板 x 1728 宽 192，y 24–1080 | 折叠钮 230×40（y 8），面板 x 1690 宽 230，y 48–1050 |
| 角色名 | `CvsCharaName/charaname` | (1108,997)，512×64 | 同左 |
| 颜色窗 | `CvsColor/Top` | (632,752)，400×312 | 同左 |
| 离开钮 | `CvsEtc/btnExit` | (4,1012)，64×64 | 同左 |

## 改了什么

- `Source/OpenKoikatsu/OKReaderUi.h`：`FStyle` 加 `RightTop`／`RightBottom`、`MakerRailIcon`／`MakerRailGap`／`MakerRailTextSlot`、`MakerSubHeight`／`MakerSubGap`、`PageSpacing`、`CaptionWidth`、`OutfitX`、`NamePlateX`、`CameraBarEnd`，默认值都等于原来的写死值，其他 UI set 不受影响。
- `Source/OpenKoikatsu/OKReaderUi.cpp`：`kk`、`kks` 两套填原作数值（见上表）。
- `Source/OpenKoikatsu/OKReaderScreen.cpp/.h`：
  - `Layout()`：右栏上下边、镜头栏终点、名牌与服装栏的 x 改读样式；视窗换比例时重新排（`LaidOutViewport`）。
  - 顶栏：图示宽、间距读样式；`材質貼圖`、`Mods` 这两个原作没有的分类，叠成两行放进原作 BGM 钮那一格（`MakerRailStack`），顶栏保持一排。
  - 子项列表：行高、间距读样式（32／8）。
  - 页面行距读 `PageSpacing`（0：原作的 36 行紧贴）。
  - 行名称宽读 `CaptionWidth`（160）；不在左侧页面里的行（右栏）用 64，否则 192／230 宽的右栏被 160 的名称吃光、滑杆宽 0。
  - 右栏底部三颗档案钮单行缩字。
- `DUI/ReaderKK/`、`DUI/ReaderKKS/`：
  - `ReaderScreen.dui`：左栏 608 宽、内距 4；顶栏与内容的间距让子项列表落在 y 96；子项列表宽 120／124、与参数窗间距 24／20（参数窗落在 x 148、宽 456）；拿掉页面上方的分类标题（原作没有）；服装栏 (632,4) 208 宽；提示列与进度条挂在服装栏下方（y 74／92）；名牌 (1108,997) 512×64；右栏 192／230 宽。
  - `Controls/Nav.dui`：图示钮 64／72 见方。
  - `Controls/Button.dui`、`Input.dui`、`Choice.dui`、`Spin.dui`：外框 36 高、内容 28 高（原作 36 行里放 24 高的钮）。
  - `Controls/Slider.dui`：根宽 240 → 96（左侧页面的滑杆是填满的，不受影响；窄右栏里不必先留 240）。右栏滑杆不见的真正原因是行名称宽 160，见 [ERROR_LOG](ERROR_LOG.md) 2026-12-21。

## 对照结果

量法：读卡器 `-ReaderUI=kk`／`kks` 开 C000（`Content/CharacterCards/CrowdAPNG/C000.png`）进编辑，截图（MCP 截图缩成 1600 宽，量到的像素 ×1.2 换回 1920 画布，读数误差约 ±2）。2560×1440 的版面与 1920 等比（画布按高度 1080 缩放），两张图各区位置比例一致。

截图（本机，不提交）：

| | 改前 | 改后 1920×1080 | 改后 2560×1440 |
|---|---|---|---|
| KK | `E:\OpenKoikatsu\Saved\KKMakerLayout\before_kk_1920.png` | `E:\OpenKoikatsu\Saved\KKMakerLayout\after_kk_1920.png` | `E:\OpenKoikatsu\Saved\KKMakerLayout\after_kk_2560.png` |
| KKS | `E:\OpenKoikatsu\Saved\KKMakerLayout\before_kks_1920.png` | `E:\OpenKoikatsu\Saved\KKMakerLayout\after_kks_1920.png` | `E:\OpenKoikatsu\Saved\KKMakerLayout\after_kks_2560.png` |

中途一轮（右栏滑杆不见）：`E:\OpenKoikatsu\Saved\KKMakerLayout\round1_kk_1920.png`、`E:\OpenKoikatsu\Saved\KKMakerLayout\round1_kks_1920.png`。

| 区块 | 原作 | 改前 | 改后 | 差 |
|---|---|---|---|---|
| 顶栏图示 | KK 64 见方、每格 72；KKS 72 相接 | 约 48 见方、间距 5，文字分类接在后面 | KK 64／72；KKS 72／72 | 对齐 |
| 图示后的格子 | KK 96×64；KKS 104×64 | 两颗文字钮横排约 104＋72 | 两颗文字钮上下叠在一格：KK 96；KKS 92 | KKS 窄 12（见下） |
| 子项列表 | (4,96)，120／124×32，间距 8 | (4,≈80)，约 112×28，间距 2 | (4,96)，120／124×32，间距 8 | 对齐 |
| 参数窗 | x 148，宽 456（到 604） | x ≈133，到 ≈557；分类标题占一行 | x 148，到 604（滚动条 6 在内） | 对齐 |
| 参数行 | 行高 36、无行距 | 约 52（44＋8） | 36、无行距 | 对齐 |
| 行名称宽 | 160 | ≈113 | 160 | 对齐 |
| 行内滑杆／数值／重置 | 滑杆 324–468、数值 492–532、重置 542–596 | — | 滑杆 324–468、数值 492–532、重置 542–596（见文末「剩下的差距」） | 对齐 |
| 服装选择 | (632,4) 208 宽，到 y 66／84 | 被提示列盖住，看不到 | (632,4) 208×62／208×80 | 位置对齐；原作上方的「服装」标题牌没有做（我们只有下拉） |
| 右栏 | KK x 1728 宽 192，y 24–1080；KKS x 1690 宽 230，y 48–1050 | KK 388 宽、KKS 356 宽，y 64–1080 | KK x 1728 宽 192，y 24–1080；KKS x 1690 宽 230，y 48–1050 | 对齐（KK 的「介面風格」下拉移到右栏左边） |
| 角色名 | (1108,997) 512×64 | 贴右栏左边、y ≈955 | (1108,997) 512×64 | 对齐 |
| 镜头栏 | 原作没有 | 两栏之间整宽 | x 624–1100（停在名牌左边），y ≈1006–1068 | 自有功能 |
| 提示列／进度条 | 原作没有 | 顶端 y 12，盖住服装选择 | 右上角、右栏左边 12、y 56 起，宽 420（见文末「提示移到右上角」） | 自有功能 |

## 还差什么、为什么

- ~~**KK 右栏顶端低 24**~~（已改，见文末「剩下的差距」）：原作 KK 的折叠钮只有 24 高（y 0–24），面板从 y 24 开始；读卡器右上角是所有 UI set 共用的「介面風格」下拉（约 40 高），右栏得让出 48。KKS 的原作折叠钮本来就是 40 高、面板从 48 开始，所以 KKS 对得上。
- **KKS 图示后那格窄 12**：原作 KKS 的 BGM 钮 104 宽，右缘 612 已经超过它自己参数窗的 604；读卡器的左栏内侧到 604，放 104 会折到第二排、子项列表被推下去，所以改 92。
- **文字分类放在 BGM 格**：`材質貼圖`、`Mods` 是读卡器自己的分类，原作没有；为了让顶栏维持一排（子项列表才落在 y 96），两颗叠在原作 BGM 钮那一格。
- **左栏是整片面板**（已改，见文末「左栏镂空」）：子项列表与参数窗现在各是一块浮在 3D 画面上的窗，高度随内容；底部「返回启动器／编辑／人物卡／衣服卡／设定」那排仍是读卡器自己的页签结构（原作只有左下角 64×64 的离开钮）。
- ~~**右栏内容的排法**~~（已改）：原作右栏是「标题一行、控件一行」上下叠；读卡器右栏原是「名称＋控件」同一行（名称 64 宽），表情下拉在 KK 的 192 宽里「眉型 0」会折成两行。
- ~~**颜色窗 (632,752) 没对照**~~（已改）：读卡器原本把色相／彩度／明度展开在参数窗里那一行下面，现在 KK／KKS 开在原作位置的独立窗。
- **1280×720**：使用者决定不处理（协调者 2026-12-21 更正），没有截、没有调。

## 验证

- `Plugins/DreamGUI/.skill/dui.ps1 check`（`-Engine E:\PhysX\UE5.8`）：两套 `ReaderScreen.dui`、`Nav`／`Button`／`Choice` 都 `RESULT=OK`，0 错 0 警告。
- `Tools\build_reader_ui.lua --set ReaderKK`、`--set ReaderKKS`：结束码 0（各 20 个 widget）；改 `Slider.dui` 后 `--only WBP_OKSlider` 再编，结束码 0。日志 `E:\OpenKoikatsu\Saved\KKMakerLayout\compile-ReaderKK.log` 等。
- `OpenKoikatsuEditor`、`OpenKoikatsu` 两个目标 Development 建置结束码 0（最后一轮在所有 C++ 改动之后）。
- 读卡器实机：KK、KKS 各在 1920×1080 与 2560×1440 开卡截图，右栏滑杆、表情下拉、档案钮都在。其他 UI set 没有开来看；它们的样式值全是默认（与改前写死的数一样）。

## 提示移到右上角（2026-12-21 下午，使用者的决定）

使用者：「這些訊息提示可以移動到右上角的空白 才不會檔住臉」。原先进度条和结果提示横跨两栏之间（KKS 1920×1080 下 x≈624–1673、y≈92–200），正好压在「全身」取景的脸上。

- 新增 `OKReaderUi::FStyle::NoticeWidth`（默认 0＝维持横跨 3D 画面）与 `NoticeRightGap`（12）。大于 0 时 `UOKReaderScreen::Layout()` 把 `Notice`、`Busy` 定为这个宽度、右缘距右栏 `NoticeRightGap`；提示出现时也不再把取景往下推（`UOKReaderScreen::ViewSpan`）。
- `kk`、`kks` 设 `NoticeWidth = 420`、`NoticeTop = -56`（「介面風格」下拉底边 y 48 再往下 8）；两套 `ReaderScreen.dui` 的 `Notice`／`Busy` 改锚右上角 (1,1)、pivot (1,1)。
- 「服裝 1」下面那块空框是 `OutfitBar` 的底板比内容高（KK 62、KKS 80，下拉只要 36＋上下各 6）：两套改成 48 高，底板刚好包住下拉。
- 其他 UI set 的 `NoticeWidth` 是 0，行为不变。

实测位置（1920 画布）：KKS 进度条／提示 x 1258–1678、y 56 起；KK x 1296–1716、y 56 起（右栏 1728）；两者都在头部右边，不碰右栏、不碰脸。2560×1440 画布相同。截图：

- `E:\OpenKoikatsu\Saved\KKMakerLayout\corner_kks_1920_open.png`（开卡中，进度条＋「已載入3D」）
- `E:\OpenKoikatsu\Saved\KKMakerLayout\corner_kk_1920_switch.png`、`corner_kks_1920_switch.png`（换 UI 的提示）
- `E:\OpenKoikatsu\Saved\KKMakerLayout\corner_kks_2560_open.png`（开卡后两行的缺 mod 提示）
- `E:\OpenKoikatsu\Saved\KKMakerLayout\corner_kk_2560_switch.png`、`corner_kks_2560_switch.png`

验证：两套 `ReaderScreen.dui` `dui check` 0 错；`build_reader_ui --only WBP_ReaderScreen` 两套结束码 0；`OpenKoikatsuEditor`、`OpenKoikatsu` 建置结束码 0。

## 左栏镂空（2026-12-21 下午，使用者的决定）

使用者：「左下的選單應該要鏤空 跟原作一樣」。改前左栏是从顶栏到底的一整片实心底色，子项列表与参数窗下面一大块空白也被盖住。

- 两套 `ReaderScreen.dui`：`LeftFace` 改成全透明、不收点击（名字留给程序绑定）；子项列表包进 `SubMenuWindow`、参数窗包进 `PageWindow`，各自一块 `ui.Panel` 底板，槽位顶端对齐；右缘的拖拉宽度把手不再画成一条整栏高的竖条（拖拉照旧，靠位置判断）。
- 底部页签：`TabOff` 原本是透明底（靠后面的整片面板衬着），新增 `TabSolid` 给非当前页签一块底色（KK `#3B3353`、KKS `#DAEBEB`，各取自己 preset 的次要按钮色），按钮之间与后面是空的。
- `OKReaderUi::FStyle::bFloatingLeft`（只有 `kk`、`kks` 为 true）：`UOKReaderScreen::FitFloatingWindows` 每帧把两块窗的槽位高度定成「内容高度」与「到页签列为止的可用高度」取小者；超过就在窗里滚动，滚动条自动隐藏（内容放得下时不出现）。只有一组子项的分类，列表窗随列表一起隐藏。
- 其他 UI set 的 `bFloatingLeft` 为 false，dui 也没动。

实测（1920×1080 与 2560×1440，KK、KKS 各一）：「臉›全体」参数窗 468 高、下缘约 y 571，以下看得到人物与背景；「身子›身體全部形狀」内容 1584、窗高 909（`pagefit view_fraction=0.574 ok`）在页签列上方截止并可滚动。截图：

- `E:\OpenKoikatsu\Saved\KKMakerLayout\float_kk_1920_short.png`、`float_kk_1920_long.png`
- `E:\OpenKoikatsu\Saved\KKMakerLayout\float_kks_1920_short.png`、`float_kks_1920_long.png`
- `E:\OpenKoikatsu\Saved\KKMakerLayout\float_kk_2560_short.png`、`float_kk_2560_long.png`
- `E:\OpenKoikatsu\Saved\KKMakerLayout\float_kks_2560_short.png`、`float_kks_2560_long.png`

验证：两套 `dui check` 0 错 0 警告；`build_reader_ui --only WBP_ReaderScreen` 两套结束码 0；两个 UE 目标建置结束码 0；`test_reader_pages.lua` OK。
## 剩下的差距（2026-12-21 傍晚，协调者排的五项）

只改 `kk`、`kks`；新样式栏位的默认值等于原来的写死值，其他 UI set 不变。

1. **进度条移动段画出框外**：没有百分比时的移动段从框左外滑到框右外（`UDreamProgressBar::ApplyPercent`），以前横跨画面看不出，挪到右上角后碰到右栏。两套 `ReaderScreen.dui` 的 `BusyBar` 加 `Clipping = ClipToBounds`，裁在进度条自己的框里。
2. **KK 右栏顶端回到 y 24**：新增 `FStyle::UiSwitchRight`（默认 12）。`UOKCharacterController::RefreshReaderSwitch`（开机与每次换 UI 都跑）按它摆「介面風格」下拉；`kk` 设 204，下拉移到右栏左边、右缘与提示框对齐（1920 画布 x 1524–1716、y 8–48），`RightTop` 改 24。下拉不缩成原作折叠钮的 24 高，16 号字放不下。
3. **参数行照原作 `sldTemp`**：新增 `FStyle::RowGap`／`RowInset`／`RowValueWidth`／`RowValueGap`／`RowResetWidth`／`RowResetGap`（默认 6／0／56／0／68／0，和原来一样）。`kk`、`kks` 设 8／8／40／16／54／2，名称 156–316、滑杆 324–468、数值 492–532、重置 542–596，合计正好是参数窗的 456。形状行（`Mirror` 的 ShapeBox 行）和 `BuildMakerRate` 的比例行（上高光垂直位置、瞳孔位置等）都套用。
4. **右栏标题一行、控件一行**：新增 `FStyle::bStackRowCaptions`（`kk`、`kks` 为 true）。右栏由 `BuildMakerPreviewPanel` 自己建，所以改在那里：`BuildMakerSceneChoice` 的名称（眉型／眼型／嘴型／眼睛視線／頸部朝向）先单独一行，下一行才是 ‹ 下拉 ›；`SliderRow` 的滑杆行（眼睛開合、嘴巴開合、眉毛開合、左右眼視線、光影）也拆成两行。KK 192 宽里「眉型 0」不再折行。
5. **颜色窗**：两套 `ReaderScreen.dui` 加 `ColourWindow`（原作 `CvsColor/Top`：(632,752) 400×312，`ui.Panel` 底板）与 `ColourHost`。`BuildMakerRgb` 在有这两个节点的 UI set 里，把颜色名称和色相／彩度／明度三条滑杆放进窗里；其他 set 照旧展开在那一行下面。`ClearPage` 换页时清空并关窗。

实测（1920 画布，MCP 截图 ×1.2）：颜色窗 x 632–1032、y 752–1064；KK 右栏从 y 24 起；参数行名称从 x 156 起，重置钮右缘约 596。2560×1440 等比。截图（本机，不提交）：

- `E:\OpenKoikatsu\Saved\KKMakerLayout\gap_kk_1920_busy.png`（开卡中，移动段在框内）
- `E:\OpenKoikatsu\Saved\KKMakerLayout\gap_kk_1920_right.png`（KK 右栏上下叠、下拉在右栏左边）
- `E:\OpenKoikatsu\Saved\KKMakerLayout\gap_kk_1920_colour.png`、`gap_kks_1920_colour.png`（「臉›眼睛」开「虹膜主色」的颜色窗，参数行）
- `E:\OpenKoikatsu\Saved\KKMakerLayout\gap_kk_2560_colour.png`、`gap_kks_2560_colour.png`

已知还不一样：
- 颜色窗里只有色相／彩度／明度三条滑杆和名称，没有原作的色盘方块与色条；色码栏仍在参数窗那一行。
- 读卡器的身高标尺（`OKHUD` 画的）画在颜色窗上面；颜色窗开着时盖住镜头栏的「全身…背面」几颗钮（原作没有镜头栏）。
- 痣与唇线的透明度滑杆（`BuildMakerRate` 由调用端放在页面）仍在参数窗里，不在颜色窗。
- 「特殊表現強度」那种由 UMG 行镜像、不经形状行或比例行的参数行，没有套用行样式。

验证：`build_reader_ui --set ReaderKK|ReaderKKS --only WBP_ReaderScreen` 结束码 0；`OpenKoikatsuEditor`、`OpenKoikatsu` 两个目标建置结束码 0（最后一轮在全部 C++ 改动之后）；`test_reader_pages.lua` OK；`check_no_cards --all` 没有卡。
## 颜色窗补齐、右栏到底（2026-12-21 晚，协调者排的第二批）

- **身高标尺不再画在颜色窗上**：标尺是 `AOKHUD::DrawHUD` 画的，压在 DreamGUI 上面；颜色窗开着时不画（`UOKReaderScreen::IsColourWindowOpen`）。
- **色盘方块与色条**：两套 `ColourWindow` 改成按锚点排的整块（不再是 VerticalBox）：标题 (12,6)；饱和度／明度方块 (12,36) 200×200，四角渐层白、纯色相、黑、黑（`corners-gradient`）；色相条 (222,36) 20×200，由上到下红黄绿青蓝洋红红；方块上的圆圈、色条上的横标记；当前颜色预览 (254,36) 134×72；色码栏 (254,116)；方块下面 (12,244) 376×60 放透明度。按住方块或色条拖拉（`UOKReaderScreen::TickColourWindow`，读 DreamGUI 自己的指针，和左栏拖拉把手同一种做法）只动标记与预览，放开时写进卡片（和滑杆一样）。色码栏输入一样写入。参数窗那一行只留色块，色码移进窗里。
- **痣、唇线的透明度**：`BuildMakerRate` 的调用端改用 `ColourRowsInto(Page)`，窗开着时放进窗里那一行（名称 96 宽、不内缩）。
- **「特殊表現強度」这类从 UMG 复制的参数行**：`Mirror` 的横排面板分支在 sldTemp 样式的 set 里，名称＋滑杆开头的页面行也套用行间距、名称宽、数值与重置钮宽度。
- **右栏到底**：上下叠之后内容 1874 高、视窗 897，`ok.ReaderScreen pagefit` 的 `rightfit ... ok`，滚轮滚到底看得到「左眼視線」到光影的「重置」。没有收紧行距。

实测（1920 与 2560）：拖色条把虹膜主色从 #B6CFFF 拖到绿、再拖方块到 #359630，两次都写进去（卡片文件没有被改，只是这次会话的待保存修改）。快速点一下（同一帧按下又放开）不会取色，要按住拖。截图：

- `E:\OpenKoikatsu\Saved\KKMakerLayout\colour2_kk_1920_window.png`（色盘、色条、预览、色码，标尺不见）
- `E:\OpenKoikatsu\Saved\KKMakerLayout\colour2_kk_1920_lipline_alpha.png`（唇线颜色＋透明度在窗里）
- `E:\OpenKoikatsu\Saved\KKMakerLayout\colour2_kk_1920_special_row.png`（特殊表現強度对齐）
- `E:\OpenKoikatsu\Saved\KKMakerLayout\colour2_kk_1920_right_end.png`（右栏滚到底）
- `E:\OpenKoikatsu\Saved\KKMakerLayout\colour2_kk_2560_window.png`、`colour2_kks_2560_lipline.png`