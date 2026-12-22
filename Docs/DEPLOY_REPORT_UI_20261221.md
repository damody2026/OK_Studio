# UI 交接包部署报告（2026-12-21）

交接包：`E:\OpenKoikatsu\ref\UI_handoff_20261220.zip`（DreamGUI 人物编辑器 UI，Swiss 风格首版：主壳 `WBP_CustomEditor`、脸部页 `WBP_CustomFacePage`、新功能临时页 `WBP_CustomNewFeatures`，共 7 个 `.dui`）。
解压在 `E:\OpenKoikatsu\Saved\UI_handoff_20261220\`（不进版控）。证据全部在 `E:\OpenKoikatsu\Saved\UI_DEPLOY_20261221\`。

## 结论

- 交接包部署成读卡器的**第六套 UI set `swisseditor`**（「瑞士人物編輯器」，Content `/Game/UI/Custom`，页面定义沿用 `pages.swiss.json`）。`-ReaderUI=swisseditor`、`設定 › 介面風格`、`ok.ReaderUI use swisseditor` 都能切。
- `dui check / compile / layout` 7 档全部有真实输出；整套 25 个 widget（6 个交接包组件 + 18 个控件 + 画面）用 `build_reader_ui.lua --set Custom` 编过（结束码 0，0 错误）。
- `OpenKoikatsuEditor`、`OpenKoikatsu` 两个目标编过、连结成功。
- 实机（E 树读卡器，editor 目标）：顶部 8 格切换、脸部 18 页签、新功能入口与卡片、返回、服装栏、右侧面板、3D 区透明、1920×1080／1280×720／2560×1440 都截了图（见下表）。
- 交接包自己写明未完成的项（材质编辑器等窗口、17 个脸部子页的专属控件、新功能只是导航占位）**仍未完成**，照列在最后。

## 落在哪里（对照读卡器 UI set 机制）

交接包的路由（`reader.page.*`、`reader.sub.*`、`reader.plugin_group.*`）正是 `Config/ReaderEditor/pages.swiss.json` 的 `name_id`，所以不另做页面定义：主壳只是另一套画面，读卡器的分类／子页／控件原样放进它的 `PageHost` 与 `GlobalBody` slot。

| 交接包 | 落点 |
|---|---|
| 7 个 `.dui` | `DUI/Custom/`（目标原本没有同名档，不需要备份） |
| 画面 | 新写 `DUI/Custom/ReaderScreen.dui`：`WBP_CustomEditor` 为根，`PageHost` 里放 `WBP_CustomFacePage`、`WBP_CustomNewFeatures`、读卡器的子页列（`SubMenuHost`）与页面列（`LeftScroll`），`GlobalBody` 里放读卡器右栏（`RightScroll`／`PluginHost`）；镜头栏、提示、进度条、名牌照契约节点名 |
| 控件 | `DUI/Custom/Controls/`：从 `DUI/ReaderSwiss/Controls/` 复制 18 个，资产路径改到 `/Game/UI/Custom/Controls/` |
| 编译清单 | `DUI/Custom/widgets.json`（组件 → 控件 → 画面的顺序） |
| 宿主 | `Source/OpenKoikatsu/OKReaderEditorShell.cpp`（新）＋ `OKReaderScreen.h/.cpp` 四处挂点、`OKReaderUi.h/.cpp`（`FStyle::bEditorShell` 与 set 注册） |
| 文字 | 三语 `ui_text.toml` 新增 `[reader.custom]`（34 条）与 `reader.page.new_features` |
| 注册 | `Config/DefaultGame.ini` cook 目录 `/Game/UI/Custom`、`Tools/package_studio_release.lua` UI set 自检表、`Tools/build_reader_ui.lua --set Custom|all` |

**没有覆盖任何既有档**，所以 `Saved/UI_DEPLOY_BACKUP_20261221/` 没有东西要放。交接包的 `Reference/`、`Assets/KK`、`Preview/`、`SwissRedesign` 截图、`Tools/*.py|*.js` 都没有进项目。

### 宿主怎么接（`OKReaderEditorShell.cpp`）

- 事件按名字以反射绑定：主壳 `OnNavigateRoute`／`OnBack`／`OnOutfitType`，脸部页 `OnFaceTab`，新功能页 `OnNavigateRoute`。
- 路由 = 分类的 `NameId` → `ShowCategory`；八格之后读卡器自己的状态反写 `ActiveCategory`（人物卡墙等不属于编辑器的分类：不亮任何格）。
- 脸部 18 页签 → 7 个读卡器子页，用交接包 `INTEGRATION.md` §4.2 的建议映射；「化妝」没有对应页：页签亮起、留在原页、提示一句。
- 新功能卡 → 高亮该卡并提示「是临时入口……它的栏位在『配件 › 屬性』的同名分段」（读卡器的外挂栏位本来就在那里）。
- 返回 → 读卡器的回人物卡墙（`HandleBackToLauncher`）。服装栏是按钮（交接包没给下拉）：每按一下切下一套，栏里显示目前那套的名字。
- 字：八格、服装标题、返回、右栏标题、18 页签、13 张卡、卡片说明行、新功能页注解，全部从文字表写入，换语言时重写（`RefreshChromeLabels`）。
- 左栏宽 604、右栏 192 是主壳定死的，这套没有拖拉把手（`TickResize` 在 `bEditorShell` 或没有 `LeftResizeHandle` 时不作用）。

## 跑了什么、真实结果

| 步骤 | 命令 | 结果 | 证据 |
|---|---|---|---|
| check | `Plugins/DreamGUI/.skill/dui.ps1 check DUI/Custom/<档>`（7 档） | 修完后 7 档 `RESULT=OK`；FacePage 25、NewFeatures 13、EditScreen 1 条都是 `info DUI5018`（组件尚未编译） | `dui_check.txt`、`dui_check_round2.txt` |
| compile | `dui.ps1 compile`（6 个 WBP） | 修完后全部 `RESULT=OK diagnostics=0` | `dui_compile*.txt`、`dui_editscreen_retry.txt` |
| layout | `dui.ps1 layout -Width 1920 -Height 1080 -Sizes "1280x720, 2560x1440"` | 见下「版面诊断」 | `dui_layout.txt` |
| 整套编译 | `Tools\lua\lua.exe Tools\build_reader_ui.lua --set Custom` | 25 个 `compiled and saved`，结束码 0 | `compile-widgets-Custom.log` |
| 文字表守门 | `Tools\tests\test_reader_text.lua` | 13 tests OK | — |
| 页面守门 | `test_reader_pages.lua`、`test_reader_pages_build_clean.lua` | 18 + 2 tests OK（含 UI set Content／widgets.json／ReaderScreen.dui 存在检查） | — |
| 建置 | `Build.bat OpenKoikatsuEditor|OpenKoikatsu Win64 Development -MaxParallelActions=8`（先 `may-build` 回 go） | 两个目标 0 | — |
| 实机 | `reader_launch` `-ReaderUI=swisseditor`，开 C000 进编辑 | 见下表 | `run_*.png`、`reader_run.log` |

### 实机截图

| 档 | 内容 | 结果 |
|---|---|---|
| `run_00_before_colour_fix.png` | 修色码前：未选中的格子、页签字全透明 | 发现交接包 bug（见下） |
| `run_01_face_1920.png` | 1920×1080，脸 + 18 页签 + 读卡器脸型滑杆 + 右栏 + 3D 透明 + 镜头栏 | 正常 |
| `run_02_face_tab_cheek.png` | 页签「臉頰」→ 脸型页（映射） | 正常 |
| `run_03_face_tab_eyebrow.png` | 页签「眉毛」→ 眉毛子页 | 正常 |
| `run_04_face_tab_makeup_notice.png` | 页签「化妝」→ 高亮 + 提示无对应页 | 正常 |
| `run_05_body_tile.png` | 「身體」格 → 身體页 + 读卡器 8 个子页 | 正常 |
| `run_06_new_features.png` | 「新功能」格 → 13 张卡 | 正常（第二行当时还显示路由 id，已改，见下） |
| `run_07_feature_card_and_outfit_step.png` | 点「內衣塑形」卡（红条＋提示）；点服装栏 → 服裝 2 重载 | 正常 |
| `run_08_system_tile.png` | 「系統」格 → 設定页 | 正常 |
| `run_09_1280x720.png` | 1280×720 | 等比缩放正常 |
| `run_10_2560x1440.png` | 2560×1440 | 等比缩放正常 |
| `run_11_back_to_card_wall.png` | 「返回」→ 人物卡墙，八格都不亮 | 正常 |

## 修了什么（部署时遇到的问题）

交接包的 `.dui` 只跑过离线 parser（它自己的 DELIVERY.md 写明本机没有 UE / DreamGUI 编译器），进真编译器后：

1. **`use "Theme.dui"` 读错档**（DUI3004）：`use` 以 `DUI/` 为根，改 `use "Custom/Theme.dui"`。
2. **`@slot VerticalAlignment = Middle`**（DUI4005）：面板槽只有 `Center`，21 处改掉（Text 的 `VAlign = Middle` 合法，不动）。
3. **组件用裸类名**（DUI3003）：补 `use "Custom/WBP_CustomTab.dui" as WBP_CustomTab` 等 4 行。
4. **事件名 `OnNavigate` 与 `UDreamTextUserWidget` 的函数同名**（DUI6014）：改名 `OnNavigateRoute`（35 处）。路由字串不变。
5. **EditScreen 转发组件事件参数**（DUI5011／DUI6011）：DreamGUI 不能把组件事件的参数经 `emit` 往外转，删掉两条转发；宿主直接在 Editor／FacePage 节点上收。EditScreen 是交接包的预览壳，读卡器不用它（用 `ReaderScreen.dui`）。
6. **EditScreen 里主壳实例 100×100、脸部页塌成 6×2**：组件实例补锚点拉满。
7. **色码格式写反（最严重）**：`Theme.dui` 写 `#FF000000`（ARGB），DreamGUI 读 `#RRGGBBAA`（`SwissPreset.dui` 的 `#0000001A` = 10% 黑）⇒ 墨色是 alpha 0 的红（完全透明）、红色只剩 11% 不透明。实机上所有未选中的格子／页签／标签都没字。4 个色码改成 `#000000FF`、`#F2EFE8FF`、`#DA291CFF`、`#D6D0C4FF`。
8. **脸部页内置 7 行 `emit OnShapeChanged(i, <滑杆>.Value)`**：单档编译过，但**载入时的重编**（依赖它的 Tab／FeatureCard 一编，它就被连带重编）看不到 `Native.Slider` 的变量，DUI5023 七条，连带主壳整个类坏掉、八格无字。`<->` 双向绑定在 Native.Slider 上也不行（参数不合）。改成 emit 该行自己的 prop（`Shape0..5`、`DetailPower`，滑杆是 `Value <- ShapeN`）。**行为差异**：送出的是 prop 现值而不是滑杆的新值；这 7 行在读卡器里 `ShowBuiltIn=false` 不显示、宿主也不收 `OnShapeChanged`，日后要用内置行时须由宿主把滑杆新值回写 prop 或改用 DreamGUI 滑杆。
9. **新功能卡第二行显示路由 id**（交接包的开发用占位）：违反「画面字一律从文字表来」，宿主改写成 `reader.custom.new_feature_detail`。
10. **从别的分类回到脸，页签停在「化妝」**：点格子时页签归零。
11. **非本任务但挡住建置**：两个测试档 `OKDisplayFilter.spec.cpp` 与 `OKModsReindex.spec.cpp` 都在匿名命名空间定义 `StripComments`，新加一个 `.cpp` 改变 unity 分组后撞名（C2084）；把后者改名 `StripCppCommentsForReindex`。

第 9、10 项改完后两个目标重建过，再开读卡器复验：`run_12_face_tab_reset_after_fix.png`（化妝 → 身體 → 臉，页签回到「全體」）、`run_13_new_features_detail_after_fix.png`（卡片第二行是表里的「臨時入口，還沒有自己的頁面」）。`run_06`／`run_07` 是改之前拍的，还看得到路由 id。

12. **人物被 UI 挡住**（使用者 2026-12-21）：开卡时的取景按整个视窗算，头顶被服装栏下的提示列盖住、脚被镜头栏盖住（`run_05`）。`OKReaderUi::FStyle` 加 `FrameDistance`（默认 1），swisseditor 设 1.3：开卡（`OKGalleryWidget.cpp` 的 `SetupStudioView` 之后）与「全身」按钮都把镜头拉远 1.3 倍，人物约缩成原本的 77%，落在提示列与镜头栏之间。其他 UI set 不变。复验：`run_14_frame_after_open.png`（开卡后）、`run_15_frame_full_button.png`（按「全身」）。两个目标重建为 0。

## 版面诊断（`dui layout`，未修，照列）

- FacePage：`ShapeUpVert`、`ShapeDownWidth` 0×2 px（DUI8003）；`FaceReset`／`MaterialBody`／`MaterialFace`／`MaterialFull` 428×22 < 24 px；内置 7 行塞进 456×384 的面板，`Label3` 超出 44 px、`Label4` 超出 147 px（DUI8008）。只在 `ShowBuiltIn=true` 时出现，读卡器关掉了。改尺寸就是改版面，留给设计方。
- NewFeatures 单独 1280×720：`EyeControl` 超出底部 19 px，`EyeShaking`／`UncensorSelector` 在画面外（单独排版没经主壳 ScaleBox；实机在主壳里 1280×720 全部看得到）。
- Editor 1280×720：`OutfitDropdown` 139×21 < 24 px（缩放所致）；DUI8005 顶差 1–2 px 若干。

## 还缺什么

交接包写明未完成的（它的 `Docs/DELIVERY.md`），部署后仍未完成：

- 其余 17 个脸部子页的**专属控件**：页签现在打开读卡器既有的 7 个子页（映射见上），不是交接包设想的 18 套独立控件；「化妝」没有页。
- 材质编辑器、类型／种类窗口、贴图载入／导出、系统读档／存档、部分 Mod 后续窗口：交接包只派发事件，读卡器这边也没接（脸部页内置行的材质三钮随 `ShowBuiltIn=false` 一起不显示）。
- 13 个新功能是**临时导航占位**：点了只高亮并告诉人栏位在哪里，没有自己的页面。
- 服装栏不是下拉，是「下一套」按钮。

部署带出的限制：

- 主壳内部用 ScaleBox 把 1920×1080 等比塞进视窗，而读卡器的 C++ 用 `LeftWidth=604` 等设计像素排版镜头栏／提示／名牌。16:9 视窗（实测三种解析度）两边一致；**非 16:9 或 `顯示字級`（UiScale）≠1 时两边会对不上**，没有测。
- 右栏 192 宽：读卡器右栏的抽屉、按钮在里面很挤（`ActionColumns=1`），长标签会截断；右上角「介面風格」下拉压在交接包的「確認操作面板」标题上（实机截图可见）。
- 子页按钮列（身體等分类）沿用 SwissPreset 的透明按钮，字偏淡。
- 新功能卡的名字由 C++ 写入，**第一次显示时会被截字**（`run_13`：「膚色覆蓋貼圖」只剩「色覆蓋貼圖」、「眼睛開合」「眼睛高光抖動」只剩「眼睛」、「身體替換」只剩「身體」）；重绘后完整（`run_07`）。同 `RefreshChromeLabels` 里 `PluginTitle` 那条注解说的问题：文字沿用 .dui 预设字串量出的宽度。没修。
- `reader.plugin_group.eye_control`／`eye_shaking` 在 zh-TW 原表里一个是「眼睛開合」一个是「眼睛高光抖動」，没问题；英文 tile 字为放进 64 px 用了缩写（`Acc.`、`Chara`、`New`）。
- 读卡器里只实测了 zh-TW；zh-CN／en 只过了文字表守门，没开画面看。

## 部署后修正（2026-12-21 晚）

- **「介面風格」下拉压在右栏标题上**（上面「部署带出的限制」第二条）：`FStyle::UiSwitchRight = 204`，下拉移到右栏左边、3D 画面的右上角（1920 画布 x 1524–1716、y 8–48），「確認操作面板」标题露出来。下拉本身 190 宽，「瑞士人物編輯器」末字仍被截。
- **新功能卡名字第一次显示被截**：`SyncEditorShell` 在新功能分类第一次显示时，把每张卡的名字经过空字串重写一次（隐藏时写入的字沿用 .dui 预设字串的宽度）。直接以 `-ReaderUI=swisseditor` 启动、第一次点「新功能」，13 张卡的名字都完整。
- **人物在可见区置中**：新的 `UOKViewCenterModifier`（相机 modifier，`FMinimalViewInfo::OffCenterProjectionOffset`）把画面中心横向移到左页与右栏之间的中点（`FStyle::bCenterInView`，只有 swisseditor 开）。只平移影像，镜头绕的还是她、距离不变；纵向不动（提示出现时可见区顶端会变，画面不跟着跳）。实测她的中线 x≈1164，可见区 604–1728 的中点 1166。

截图（本机）：`E:\OpenKoikatsu\Saved\KKMakerLayout\swiss_before_1920.png`、`swiss_after_1920.png`、`swiss_after_2560.png`。
## 脸部 18 个页签各有自己的页（2026-12-21 晚，协调者同意的做法）

- 页面定义：新增 `Config/ReaderEditor/pages.swisseditor.json`＝`pages.swiss.json` 的分类，脸部换成 `pages.maker.json` 的 18 个子页（全體、Head、耳朵、下顎、臉頰、眉毛、上睫毛、下睫毛、眼型、Eyes 2、眼睛、Eye Overlays、鼻子、嘴巴、Mouth 2、痣、化妝、全部變形），和交接包脸部页 18 个页签同序。`pages.swiss.json` 仍给 swiss（瑞士風格）用，没动。这份是拼出来的：改那两份的脸部或其他分类时要跟着改。
- `OKReaderEditorShell.cpp` 的 `FaceTabs`：18 个页签一对一对到上面 18 页；「化妝」现在有页，不再只是提示。
- 只在 KK／KKS 版面才出现的脸部专属东西，拆成独立开关 `FStyle::bMakerFacePages`（swisseditor 开）＋ `FStyle::MakerFace()`：脸型名称与骨骼名称用原作的叫法、左右眼复制写进卡片、瞳孔覆盖贴图的「每套服装分开」开关、专用挑选器换目标时清掉搜寻字。版面相关的（图示列、右栏预览面板、镜头栏位置、档案窗）仍只看 `bMakerLayout`。
- 其他 7 格（身體、頭髮、服裝、飾品、角色、系統、新功能）的页面定义和 `pages.swiss.json` 一字不差；骨骼列在非 maker 模式下本来就有 FaceHead／FaceEyes2 等分类，身體的骨骼页不受影响。
- 守门：`test_reader_pages_build_clean.lua`、`test_reader_text.lua` 加进新档；`package_studio_release.lua` 的 UI set 自检表 Custom 改查 `pages.swisseditor.json`。
- 顺手：「介面風格」下拉 190 → 230 宽（所有 UI set），「瑞士人物編輯器」最后一个字不再被截。
## 材质编辑器（Material Editor）接进 swisseditor（2026-12-21 晚）

交接包把材质编辑器写成「只派发 swiss-action、没接真实窗口」。读卡器的 Material Editor 本来就有（KK／KKS 用的那套：材质清单、复制／贴上修改、渲染器开关、重命名、着色器、渲染序列、属性、贴图、颜色），它是页面内容，不依赖 KK 版面，swisseditor 只是页面定义没接上。照 `pages.maker.json` 接在 `pages.swisseditor.json`：

- 脸：18 页本来就带着（全體的 Material Editor (Body)／(Face)／(All)，眉毛、眼型、鼻子、嘴巴页的 Material Editor 按钮）。
- 身體 › 皮膚：`material_scope: body`，页底多一个 Material Editor 按钮，按下在页里展开。
- 頭髮、服裝、飾品：各多一个子页「頭髮材質」「衣服材質」「配件材質」（`maker_material_hair|clothes|accessory`）；飾品页另有 `accessory/selected` 的 Material Editor 按钮（选中的那一栏）。
- 实测（C000）：衣服材質、配件材質列出材质、可编辑；頭髮材質显示「目前範圍內沒有可編輯的材質」——这张卡的粉发是配件（`[SolityL]Elysia_Hair`），头发槽是「なし」，和 KK 用的是同一份目录，不是这次的缺口。
- 顺手：swisseditor 的进度条跑马灯跑出框外压到左页／右栏（KK／KKS 早上修过的同一件事），`DUI/Custom/ReaderScreen.dui` 的 `BusyBar` 加 `Clipping = ClipToBounds`，`build_reader_ui.lua --set Custom --only WBP_ReaderScreen` 结束码 0。classic／swiss／industrial 的 `BusyBar` 也没有裁切，没动。

截图（本机）：`E:\OpenKoikatsu\Saved\KKMakerLayout\swiss_material_clothes.png`、`swiss_material_accessory.png`、`swiss_material_hair_empty.png`、`swiss_material_skin_button.png`。
## 种类视窗（2026-12-21 晚）

原作捏人点「○○の種類」会在参数面板旁边开一个种类选择窗。读卡器原本把种类格子展开在页面里那一行下面（KK／KKS 也是），后面的行被整个往下推。swisseditor 现在有自己的种类窗：

- `DUI/Custom/ReaderScreen.dui` 新增 `KindWindow`（`KindTitle` + `KindScroll`），在页面右边、3D 画面上（x 612、提示列下面到镜头栏上面，480×840）。
- `UOKReaderScreen::KindRowsInto(Page, Title)`：有种类窗的 UI set 把格子放进窗里（标题是那一行的字，例如「頭部種類 — Head Mod」），没有的照旧放进页面。六处从页面行开种类的地方都改走它（头部种类、特殊表现种类、眉毛、上下眼线、唇线、眼白／瞳孔等眼睛种类、痣与彩绘的种类和位置、身体皮肤细节）。
- 同一时间只有一个种类在窗里；再按一次那一行就关；换子页、换分类时窗清空、隐藏（`ClearPage`）。
- 窗开着时 HUD 的身高标尺不画（和颜色窗一样，`IsColourWindowOpen` 也看种类窗）。
- KK／KKS 没有这个节点，行为不变。头发／衣服／饰品的瑞士页面本来就把种类格子直接摆在页上（不是点开的），没动。

截图（本机）：`E:\OpenKoikatsu\Saved\KKMakerLayout\swiss_kind_head.png`（头部种类）、`swiss_kind_eyebrow.png`（眉毛种类）、`swiss_kind_closed.png`（再按一次关掉）、`swiss_kind_loading_busy_clipped.png`（进度条跑马灯裁在框里）。`swiss_kind_head_before_ruler.png` 是修标尺之前。
## 贴图载入／汇出（2026-12-21 晚）

交接包的「贴图载入／清空／导出」对的是 Overlay Mods（KSOX）：脸／身体覆盖图与底图、虹膜覆盖等。读卡器的覆盖图页本来就有完整功能（模板汇出、PNG 路径或档案选择器载入、汇出目前 PNG、清除、每套服装独立、监看汇入的 PNG、分发到其他服装）。swisseditor 脸部的「瞳孔覆蓋貼圖」页随 maker 18 页已经带着；这次在 `pages.swisseditor.json` 的身體加「皮膚覆蓋圖」子页（`maker_skin_overlays`／`skin_overlays`，照 `pages.maker.json`）。

实测（C000，1920×1080，`ok.ReaderScreen pages` = 58 页 0 问题）：
- 身体覆盖图：PNG 路径栏指定一张图 → 汇入 PNG，身体立刻换上 → 汇出目前 PNG 写出 `E:\OpenKoikatsu\Saved\OverlayExports\KSOX-1-0E01461F4E74C29A80B1DA9EDB7CC883.png`（882,720 bytes）→ 清除覆盖还原。原卡 `C000.png` 修改时间没变（2026-11-04）。
- 「匯出臉部範本」失败：画面说本机缺 `kks_decomp/plugins/KKS_OverlayMods/OverlayMods.Resources.face.png`。范本是 `KKS_OverlayMods.dll` 的内嵌资源，这台机器那个资料夹在、但没解出 PNG；KK／KKS 那套走的是同一个函数，是既有限制，不是 swisseditor 的问题。
- 测试途中读卡器视窗被放大成 3840×1978（不是测试指令造成的）；这个尺寸下 swisseditor 的介面風格下拉会压到右栏标题，留作后续。

截图（本机）：`E:\OpenKoikatsu\Saved\KKMakerLayout\swiss_texture_eye_overlays.png`、`swiss_texture_skin_overlays.png`、`swiss_texture_skin_imported.png`、`swiss_texture_skin_exported.png`、`swiss_texture_template_missing.png`。
## 读档／存档（2026-12-21 晚）

交接包的「系統 Load/Save 文件页」对的是原作的人物／服装档案。读卡器有 KK／KKS 那套的「人物檔案」页（`maker_files`：載入人物、儲存人物、載入服裝、儲存服裝、還原到載入時的狀態），不依赖 KK 版面；但「載入人物」到人物卡墙后**只读部分项目**（脸、身体、头发、人物资料、服装、脸／身体骨骼修改、皮肤与眼部覆盖、服装覆盖）、「載入服裝」只读衣服／配件／覆盖，这两处原本被 `bMakerLayout` 挡着，swisseditor 会退回整张卡读取。

- `FStyle::MakerFiles()`（`bMakerLayout || bEditorShell`）取代那 5 处闸门（`OKReaderScreen.cpp` 人物卡墙／服装卡墙的选项列与按卡动作）。
- `pages.swisseditor.json` 系統（設定／介面）最前面加「人物檔案」子页。
- 顺手修 KK／KKS 共用的一个错：部分读取后脸型／身形滑杆还显示读取前那张卡的数字（卡里已经是新值，`ok.ReaderScreen` 的参数查询读到 `shape.face.0` = 0.30、页面写 22）。`LoadMakerCharacterParts` 换卡后补 `SyncShapeSliders()`（脸型预设读取那条路本来就有）。

实测（1920×1080）：系統 › 人物檔案页 5 个按钮；載入人物 → 人物卡墙出现 9 个部分读取勾选；点 C001 → 读进工作卡、回到编辑页、模型换成 C001 的外观。**滑杆刷新的修正建好了但没测完**：第二次启动的读卡器（pid 84596）被别的程序操作后自己消失，经过记在 `Docs/ERROR_LOG.md`（2026-12-21「读卡器被别的程序操作后自己消失」）。

截图（本机）：`E:\OpenKoikatsu\Saved\KKMakerLayout\swiss_files_page.png`、`swiss_files_load_parts.png`、`swiss_files_loaded_stale_sliders.png`（修之前：模型已换、滑杆是旧值）。
补测（同晚，pid 66100，开之前 `game_instances` 确认 E 树没有别人的读卡器）：系統 › 人物檔案 › 載入人物，点 C001 → 脸型滑杆变成 30、35、-25、-40、44、5（就是卡里的值），**滑杆刷新确认**。名牌原本显示人物卡墙那个档案的名字，读进别人后仍是「fin 愛莉希雅1.1」：改成显示目前人物（`Selected` 的姓名，空的才退回档案名），这次显示「Alice」。截图：`E:\OpenKoikatsu\Saved\KKMakerLayout\swiss_files_loaded_sliders_name.png`。
## 13 个新功能页（2026-12-21 晚）

交接包的新功能 13 张卡原本只是导航占位（点了只亮卡、提示「栏位在配件 › 屬性的同名分段」）。现在每张卡有自己的页：

- `pages.swisseditor.json` 新增「新功能」分类（name_id 就是格子的路由 `reader.page.new_features`，所以格子会亮），13 个子页的 name_id 是各卡的路由 `reader.plugin_group.<key>`，内容是属性面板、只列那个外挂的栏位（`pickers.properties` = `group:reader.plugin_group.<key>`）。
- `PropertyInScope`：范围字串 `group:<text id>` 只比对属性列的 `group_id`（ok-extract `plugins.rs` 给的分组，13 个 key 与卡片一一对上）。
- 外壳：点卡片打开该外挂的子页（左边是 13 个外挂的子页列，可以直接换）；格子「新功能」还是打开卡片总览。目前打开哪个外挂页，那张卡就亮（不管从卡片、子页列还是 MCP 打开的）。没有这个分类的页面档时照旧提示。
- 「膚色覆蓋貼圖」页另外带着覆盖图工具（`skin_overlays`：范本汇出、载入、汇出、清除、每套独立）。
- 卡片第二行从「臨時入口，還沒有自己的頁面」改成「打開這個外掛存在卡裡的欄位」（三语）。

实测（C000）：材質編輯器 25 项、內衣塑形 292 项，可编辑；眼睛高光抖動「符合 0／2191 項」（这张卡没有这个外挂的资料）；膚色覆蓋貼圖页有覆盖图工具。

另：刚开卡、「整理外觀選項」那几秒，画面上的字会缺字（「身體替」少「換」、镜头栏「全身」以外只剩一个字、右栏 UMG 下拉「c00 性」少「感」），过一会儿自己恢复。UMG 也受影响，是字型快取的事，不是这次改动；早上看到的「新功能卡名第一次显示被截」应该也是同一件事。没有追。

截图（本机）：`E:\OpenKoikatsu\Saved\KKMakerLayout\swiss_nf_material_editor.png`、`swiss_nf_pushup.png`、`swiss_nf_eye_shaking_empty.png`、`swiss_nf_skin_overlay.png`、`swiss_nf_cards_detail_glyph_dropout.png`（新说明＋缺字）。
## 缺字修正、勾选框整行可点、KK／KKS 右栏收紧、转视角背景抖动（2026-12-21 夜）

**缺字的原因**（先猜错两次，见 `Docs/ERROR_LOG.md`）：DreamGUI 每帧只同步光栅化少量字形，其余交给背景的 `FDreamGlyphRasterizer`；它每个字型只有**一个**背景工作、一个一个排队做（distance field 每字约 6 ms）。一页新字很多时（材质编辑器页约 700 字），排在后面的字要等 4 秒多，那段时间这些字是空的。负面测试：`DreamGUI.Text.GlyphWorkerPriority 0` 重现截图里的「cf_m_ ody」「性」（少「屬」）「RendererProperty ist」，log「716 glyph(s) waited … the longest 4041 ms」。
- 修法：每个字型最多 `DreamGUI.Text.GlyphWorkers`（默认 4，1–8）个背景工作，各自持有 FreeType library／face；`DreamGUI.Text.GlyphWorkerPriority`（默认 1 = 高优先级 task）。字形等超过 0.1 s 就在 log 警告（每字型每 5 秒最多一条），以后缺字会留下记录。修后同一页最长等待 995 ms（原 4508），中文字型 143 ms（原 514）。
- 截图（开卡后马上、5 秒后各一张，都没有缺字）：swisseditor 繁／简、classic 繁／简、KK 繁／简，`E:\OpenKoikatsu\Saved\KKMakerLayout\glyph_*_open.png`、`glyph_*_later.png`。简中下有些资料名称仍是繁体（例如「左右手動作（獨立設定）」、骨骼名），是原本就有的，没动。

**人物背后的淡人形**：不是多画了一份模型。对比拉高后可见一圈贴身亮边与外面一大片模糊暗影；关 `ShowFlag.AmbientOcclusion` 后偏暗像素 532k → 113k，再关 `ShowFlag.Bloom` → 5.5k，关 `ShowFlag.DynamicShadows` 不再变化。是屏幕空间 AO（暗影）加 bloom（亮边），不是阴影也不是第二个模型。截图：`ghost_base_contrast.png`、`ghost_ao_off_contrast.png`、`ghost_ao_bloom_off_contrast.png`。

**勾选框整行可点**（所有 UI set）：`UOKDreamControl` 的 Toggle 把文字 Label 设为 raycast target 并挂 `UUIEventTrigger`，点文字等于点勾（停用时不动，`bPushing` 防止回写）。实测：KK 右栏点「主」字 → 主配件（含头发）隐藏、再点恢复；点「自動眨眼」字 → 勾取消并维持（镜像控件每帧跟 UMG 同步，所以 UMG 那边的值也改了）。截图 `toggle_caption_click_kk.png`、`toggle_caption_click_mirrored_kk.png`。

**KK／KKS 右栏收紧**：照原作 `CvsDraw`（标题行 20、下拉／滑杆行 24、勾选 20、间距 0）：`FStyle::RightCaptionHeight／RightControlHeight／RightToggleHeight`，`CompactMakerRight` 按控件种类设高度，分组间距 0。下拉选项太长原本会在 192 宽的栏里折成四行盖到下面（「嘴型 0：kuti_face.f00_def_cl…」），改成单行加「…」。截图 `right_compact_kk_zhTW.png`、`right_compact_kks_zhCN.png`。

**转视角时背景抖**：背景平面（`PlaceMakerBackground`，放在镜头前 10000）原本在 UMG `NativeTick` 里摆，那时这一帧的场景已经交出去，平面用的是上一帧的镜头 → 转视角时晚一帧、看起来抖。改在 `FWorldDelegates::OnWorldPostActorTick`（镜头更新之后、渲染之前）摆。**还没有用拖曳截图实测**。

**顺手修的崩溃（原本就有，2026-10-20 起）**：KKS 介面下读卡器在背景套用外观时切换语言，读卡器当掉（stack overflow）。`OnOutfitSelected` 在忙碌时先 `RefreshOutfitList()` 才检查 `bSuppressOutfitCombo`，而 `RefreshOutfitList` 的 `ClearOptions` 又触发同一个事件 → 无限递回。改成先忽略自己写入引发的事件。dump 解析：`UnrealEditor.exe.39244.dmp` 主执行绪 3181 层 `OnOutfitSelected → RefreshOutfitList → ClearSelection → OnSelectionChanged`。
补测（同晚，pid 82336，开之前 `game_instances` 只有自己）：
- **切语言当掉**：KKS 在背景「整理外觀選項」时连切三次语言（繁→简→繁），读卡器正常，修正确认。截图 `lang_switch_while_busy_kks.png`。
- **右栏搜寻框提示**：协调者指出「搜尋（名稱或編號，空格隔開多個詞）」在收紧后的 24 高列里折成两行、压到按钮与下拉。`CompactMakerRight` 把输入框的 Placeholder 改成单行加「…」，现在显示「搜尋（名稱或編號，空格隔…」。截图 `right_search_hint_ellipsis_kks.png`。
- **长下拉单行省略**：重现不出来。目录载好后各选项都是短名（デフォルト、嬉しい、カメラ），原本那串「嘴型 0：kuti_face.f00_def_cl…」只在目录还没载入的那一刻出现，这次开卡时没出现。程式与 UMG 镜像下拉的单行省略同一个做法，**未实机验证**。
- **转视角背景抖动**：**没测成**。控制通道的 `ui_mouse` 拖曳（down／move／drag 都试过）转不动读卡器镜头（`camera.yaw` 拖完仍是 0），程式化改镜头又测不出「晚一帧」；要真实滑鼠拖曳才看得到，需要使用者自己按住左键转一下确认。

## C 树补测五项（2026-12-21 夜，c-conquest，C 树 e1706e470，D:\PhysX\UE5.8）
编辑器与游戏两个目标在 C 树都重建成功；读卡器 KKS 介面 1600×900，`-GameRoot=D:/KoikatuSunshinezz`（只作用于这次启动，不改 `OKGameRoot.ini`）。截图都在 `C:\portable\OpenKoikatsu\Saved\OKControl\shots\`。五项都没有发现要改的程式。
- **换语言时忙碌提示跟着换（82d9ac201）**：通过。启动后「整理人物卡清单」要跑几十秒，在它执行时连切 简→繁→英→简：`ok.ReaderScreen state` 的 busy 栏同一个工作（已跑 21.2 s → 27.2 s，时间连续）标题与步骤每次都换成新语言，带参数的步骤「（3800/9587）」也换了（步骤每次进度回报都重说一次）。截图 `82004-0002.png`（简）、`82004-0003.png`（繁）、`82004-0004.png`（英）。开卡后的「套用外观」也看到同样结果：繁中时开始的工作，切简中后显示「套用外观…产生外观与可保存资源」。
- **「特殊表現強度」读取中的短提示（82d9ac201）**：通过。刚启动就开卡、属性还没读完时，那行只显示一行「读取目前角色的可编辑设定…」，没被属性页说明盖住，也没超出栏宽。截图 `82004-0005.png`、`92104-0001.png`。
- **目录还没载入时的长下拉单行省略（bc6bcaeb6）**：重现不出来。刚启动、外观目录还在整理时开卡，右栏表情下拉显示的是「眉型 0」「眼型 0」「嘴型 0」，展开选单也都是「嘴型 N」这种短名，没出现「嘴型 0：kuti_face.f00_def_cl…」那种长名，所以省略没被用到。截图 `82004-0005.png`、`82004-0007.png`。
- **按住左键转视角时背景不抖（bc6bcaeb6）**：拖曳中截到镜头正在转的画面（`92104-0006`～`0010`，拖完 yaw −158°）。拿背景区域（右侧 x 0.74–0.87、y 0.30–0.92，以及左下 x 0–0.31、y 0.77–0.94）和静止参考 `92104-0005.png` 用 `image_diff` 比对，变化像素都是 0、平均差 ≤0.02，背景图在画面上没有位移。程式时序也对得上：`LevelTick.cpp` 先在第 1847 行 `UpdateCameraManager`，第 1906 行才广播 `OnWorldPostActorTick`，平面用的是这一帧更新过的镜头。**两点没做到**：截图都是在一次移动之后才拍，不能保证拍到的那一帧镜头正在动；也没有在修正前的版本跑同一个比对做反面测试。
  之前写的「`ui_mouse` 转不动镜头」原因找到了：`AOpenKoikatsuPlayerController::PlayerTick` 只在 `FSlateApplication::IsActive()`（游戏窗口在前景）时才让拖曳接管镜头，窗口在后面时 `ui_mouse` 送的按键与移动都会被忽略。先把读卡器窗口切到前景再拖就会转。这台机器上 `WScript.Shell.AppActivate` 有时会被 `ShellExperienceHost` 挡住（回传 True 但没切过去），连续拖曳的几次因此都没转成。
- **KK／KKS 介面用原作物理（7a1fd8d3f）**：通过。旗袍卡 `19重绘爱莉希雅女仆v1.1.png` 第 1 套，T 字站姿正面／腿部，以及「立ち０１」腿部、半身，腰到大腿都没有锯齿深色块。日志：`OK reader UI set kks: enters the original maker profile (cloth 1->0 …)`。截图 `69872-0002.png`、`69872-0003.png`、`69872-0004.png`。

## F 树验证 bd13f9972（2026-12-22，e-120fps，F:\UE5.8）

`OpenKoikatsuEditor`、`OpenKoikatsu` 两个目标都建成。第一次建编辑器时 UBT 在排完工作后以 -1 退出，没有错误讯息，原样重跑就过，原因不明。读卡器 1920×1080，`-OKLane=f-verify1222`。验证中途依使用者要求停止，所以有没验到的项。截图在 `F:\OpenKoikatsu\Saved\Verify1222\`（本机）。

| 项 | 结果 | 说明 |
|---|---|---|
| 1 胸部穿模修正（KK_388415） | **没验到** | 只开了卡，没有拍照也没有对照 cover13；半脱、全脱都没做 |
| 2 KK／KKS「中文／原文」 | 起初**不通过**，修后通过 | 起初原文显示繁中（`kk_original.png`、`kks_original.png`），切换还会让肚子变大；修后见 `kk_original_reopened.png`（重开后仍是原文）、`kks_original_fixed.png`。下拉有值；classic／swiss／swisseditor 维持中文（`words_*.png`） |
| 3 KK1 配件（KK_103523） | **通过** | 狐耳、深蓝配件头发、军官帽都在，帽子盖住脸的位置和原作截图一致（`kk103523_ui.png`、`kk103523_side.png`） |
| 4 字形预热 | **通过** | 开／关各一轮，KK／KKS／classic 左右栏像素相同，没有缺字（`glyph_on_*.png`、`glyph_off_*.png`）；唯一不同的 85 px 是背景下拉留旧字，与预热无关，已修 |
| 5 街区 | **没验到** | 还没启动就停了；「原作物理与渲染设定没带进街区」也没验 |

修正三处，经过见 `Docs/ERROR_LOG.md` 2026-12-22：怀孕预设下拉、读卡器启动器带建 ok-rules、背景下拉的字（KKS 与再次重开没验）。

看到没修：面板字级 7（F 树这台的设定）时，KK 中文右栏「灯光」标题和折成两行的「主光水平角（0 镜头方向、正值往右）」叠在一起（`final_backdrop.png`）。
## F 树验证 bd13f9972（2026-12-22，e-120fps，F:\UE5.8）

`OpenKoikatsuEditor`、`OpenKoikatsu` 两个目标都建成。第一次建编辑器时 UBT 在排完工作后以 -1 退出，没有错误讯息，原样重跑就过，原因不明。读卡器 1920×1080，`-OKLane=f-verify1222`。验证中途依使用者要求停止，所以有没验到的项。截图在 `F:\OpenKoikatsu\Saved\Verify1222\`（本机）。

| 项 | 结果 | 说明 |
|---|---|---|
| 1 胸部穿模修正（KK_388415） | **没验到** | 只开了卡，没有拍照也没有对照 cover13；半脱、全脱都没做 |
| 2 KK／KKS「中文／原文」 | 起初**不通过**，修后通过 | 起初原文显示繁中（`kk_original.png`、`kks_original.png`），切换还会让肚子变大；修后见 `kk_original_reopened.png`（重开后仍是原文）、`kks_original_fixed.png`。下拉有值；classic／swiss／swisseditor 维持中文（`words_*.png`） |
| 3 KK1 配件（KK_103523） | **通过** | 狐耳、深蓝配件头发、军官帽都在，帽子盖住脸的位置和原作截图一致（`kk103523_ui.png`、`kk103523_side.png`） |
| 4 字形预热 | **通过** | 开／关各一轮，KK／KKS／classic 左右栏像素相同，没有缺字（`glyph_on_*.png`、`glyph_off_*.png`）；唯一不同的 85 px 是背景下拉留旧字，与预热无关，已修 |
| 5 街区 | **没验到** | 还没启动就停了；「原作物理与渲染设定没带进街区」也没验 |

修正三处，经过见 `Docs/ERROR_LOG.md` 2026-12-22：怀孕预设下拉、读卡器启动器带建 ok-rules、背景下拉的字（KKS 与再次重开没验）。

看到没修：面板字级 7（F 树这台的设定）时，KK 中文右栏「灯光」标题和折成两行的「主光水平角（0 镜头方向、正值往右）」叠在一起（`final_backdrop.png`）。

## F 树验证 b07b48caa 与修正（2026-12-22 下午，e-120fps，F:\UE5.8）

图在 `F:\OpenKoikatsu\Saved\Verify1222b\`（本机），1920×1080，面板字级 7。

| 项 | 结果 | 说明 |
|---|---|---|
| 1 胸部穿模（KK_388415） | **没验到** | 未接，请另行安排 |
| 2 街区 | **通过** | 打包版 stage FV1222，存档 UI 为 `kk`：`ok.ClothPx` 1、`OKPhysXSecondary.Enabled` 1、`ok.RenderStyle` 0，都还是程式默认值（LastSetBy Constructor），没有带进来。11 个角色载入完，Error 0 条（`street_klara_talk.png`）。只看了克拉拉、雷电将军和男主，没有逐一看十位女角 |
| 3 KKS 背景下拉换语言 | **通过** | 图片 → 画像 → 图片（`right_panels2.png`） |
| 4 右栏叠字 | 修后**通过** | KK／KKS、中文／原文都看过（`right_panels2.png`） |
| 5 swisseditor 文字 | **通过** | 四张表都补了；测试照登记的 UI set 逐套查 |
| 6 ok-update | **通过** | 九种情况的测试；旧执行档跑同一支 28 项失败 |
| 7 冒烟部件数 | 判定**通过**，整轮没跑 | 单元测试，加上旧完整包里 alice 的真实 log（83、82、77）：旧判定误报，新判定放行，画面上真的只有 77 时仍 FAIL。没有对打包好的套件跑完整的 `package_reader_smoke.lua` |
| 另外抓到：切语言关掉「看镜头」并改掉视线 | 修后**通过** | 切三次语言后仍在看镜头；手动拖滑块照常生效 |
