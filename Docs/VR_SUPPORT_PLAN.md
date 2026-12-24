# 游戏本体支持 VR：现况、接口与分工

使用者 2026-12-24：「新增遊戲本體對vr的支援」。

## 结论

1. **可以做，走 OpenXR。** 三棵树用的引擎都已经编好 OpenXR 外挂，不必改引擎。
2. **启用 OpenXR 外挂有一个陷阱。** 引擎选显卡时就会问 OpenXR，这会叫起机器上的头显运行时；没戴头显、加了 `-nohmd` 也一样。所以共用基础是一个很早加载的外挂 `OKVR`：没带 `-OKVR` 时，它在选显卡之前把 OpenXR 摘掉，其余什么都不做。
3. **一次画两眼（instanced stereo）是必要条件。** 瓶颈在 render thread，逐眼画等于翻倍。它要换一套着色器，所以只在 `-OKVR` 时打开。打包版要在 cook 时就决定，见「打包」。
4. **没有头显也能测。** `-OKVR=fake` 在窗口里并排画左右眼，头和手的姿势由 `ok.VR` 给，不碰任何运行时。
5. **真头显还没试过。** 手柄按键、延迟、舒适度只能由使用者戴上去确认。

## 一、现况（只读调查，原始码以 F 树与 `F:\UE5.8` 为准）

### 引擎与机器

| 项目 | 结果 |
|---|---|
| OpenXR 外挂 | `Engine/Plugins/Runtime/OpenXR`，编辑器版 DLL 已编好；预设不启用（`OpenXR.uplugin:13`）。D、E 盘的引擎也有 |
| SteamVR 外挂 | 这版引擎没有。SteamVR 经它自己的 OpenXR 运行时使用 |
| 叫起运行时的地方 | `WindowsD3D12Device.cpp:838` 问显卡 → `OpenXRHMDModule.cpp:170` → `InitInstance`（`:692`）。`-nohmd` 只挡 `LaunchEngineLoop.cpp:7073` 与 `UnrealEngine.cpp:4594`，挡不住这里 |
| 假立体 | `-emulatestereo`（`UnrealEngine.cpp:4588`），固定瞳距与视角，自己不会动 |
| 一次画两眼 | `vr.InstancedStereo`（`SceneRendering.cpp:371`、`StereoRenderUtils.cpp:64`），专案目前没开 |
| 反锯齿 | TAA（`DefaultEngine.ini:25`）。VR 里转头会糊，换法还没查 |

这台机器（只读登录表与档案，没有启动任何运行时）：装了 Pimax 与 SteamVR，OpenXR 目前指向 Pimax（`C:\Program Files\Pimax\Runtime\PiOpenXR_64.json`）；装置清单里没有接上的头显。

### 各模式怎么决定视角

读卡器、1 对 1、街区、Studio 都是 `-game` 的不同 GameMode，各自摆一台相机，再 `SetViewTarget`（`KKPreviewActor.cpp:13460`、`OKInteractionMode.cpp:653`、`OKStreetSocialScene.cpp:1100`、`OKStudioGame.cpp:199`）。读卡器还会每帧抢回视角。

所以共用基础不加新相机、不抢视角，而是在引擎问「从哪里看」的最后一步（`LocalPlayer.cpp:730` 的 `SetupViewPoint`）换成头的位置。各场景的相机照旧运作。

### UI

| 种类 | 用在哪里 | VR 里 |
|---|---|---|
| Slate（贴在 viewport） | 街区整层、Studio 面板、1 对 1 的一部分 | 头显里看不到；直接装进 `AOKVRPanel` |
| UMG | 读卡器旧介面、1 对 1 | `TakeWidget()` 后同上 |
| DreamGUI | 读卡器 classic、swiss 等 | 自己的绘制，会分左右眼画（`DreamUIRenderer.cpp:1311`），但贴在画面上没有深度。它支持画到贴图与世界空间（`DreamCanvas.h:20`），要换画布模式 |

### 角色与材质

- **补画 pass**：着色器已分左右眼（`SourceMaterialMesh.usf:11`、`:31`），C++ 这边自己设单一画面范围（`OKSourceMaterialMesh.cpp` 的 `SetViewport`）。只有街区与人群走这条，读卡器不走。要实际跑假立体才知道右眼对不对。
- **卡通光跟着头转**：`_WorldSpaceLightPos0` 取自 `ResolvedView.ViewForward`，共八处：`KKNativeSkin.cpp:72`、`KKForgeOpaque.cpp:176`、`KKForgeAlpha.cpp:199`、`KKForgeItem.cpp:174`、`KKMainItemPlus.cpp:176`、`KKMainOpaquePlus.cpp:188`、`KKPreviewActor.cpp:2009`、`KKPreviewActor.cpp:4342`。

### 原作的 VR

详见 C 组调查（`KoikatsuSunshine_VR_Data`）。它是独立的执行档，只有标题、自由模式选单与摆好的场景。可借用：大选单叫出时定位、之后不跟头；重新置中；手柄上的面板；拖动世界（适合摆好的场景）。`abdata/vr` 只有选角与场景资料，没有走路或对话的做法。

## 二、共用接口（`Plugins/OKVR`）

| 启动参数 | 作用 |
|---|---|
| 没有 | 和以前一样。OpenXR 从引擎的登记表摘掉，运行时不会被加载 |
| `-OKVR` | 真头显 |
| `-OKVR=fake` | 假立体，运行时同样不会被加载 |
| `-OKVREyesApart` | 逐眼各画一次，只供量测对照 |

`Plugins/OKVR/Source/OKVR/Public/OKVR.h` 与 `OKVRPanel.h` 的用法（模块名 `OKVR`，`OpenKoikatsu.Build.cs` 由 F 加好）：

| 要什么 | 用哪个 |
|---|---|
| 现在是不是 VR | `OKVR::Active()` |
| 窗口不在前面也收输入 | `OKVR::HasFocus(窗口在前面)` |
| 人站在哪里 | `StandAt(地板, 朝向)`；没叫过就跟着场景的相机（`FollowCamera`） |
| 分段转身、重新置中 | `TurnBy(度)`、`Recenter()` |
| 头与手（世界坐标，cm） | `Head()`、`Hand(哪只, 输出)`；手的 X 轴是指的方向 |
| 按键 | `Down`、`Pressed`、`Released`、`Squeeze`、`Stick`。左手的 A、B 是 X、Y |
| 卡通光的方向 | `LightForward(相机朝向)`；平面时原样还回来，VR 时两眼同一个、慢慢跟 |
| 淡出淡入、边缘变暗 | `Fade(到多少, 几秒)`、`Vignette(0..1)` |
| 世界里的面板 | `AOKVRPanel::Open(世界, 任何 SWidget, 像素大小, 宽几 cm)`，再 `PlaceInFront`、`FollowBeyond(度)` 或 `HoldIn(手, 偏移)` |
| 面板放在世界里的某处 | `PlaceAt(位置, 朝向)`；不给朝向就面对人现在的头。放下后不跟着人走 |
| 面板显示或隐藏 | `Show(开关)`。**不要用 `SetActorHiddenInGame`**：读卡器、Studio、1 对 1 进场时会把世界里所有物件藏起来，基础每帧会照 `Show` 的值还原 |
| 数字键盘 | `OKVR::OpenNumberPad(世界, {标题, 现值, 最小, 最大, 小数位, 确定后, 取消后})`（`OKVRNumberPad.h`）。一次一块；超出范围时「OK」按不下去；回呼里用到的东西请用弱引用 |
| 瞄准线、瞬移弧线 | `DrawRay(手, 一串点, 颜色, 落点要不要画圈)`，要显示的期间每帧叫一次；没叫的那帧就是平常的直线。点用 `ArcTo(起点, 落点)` 或 `ArcThrown(起点, 方向, 地板高度)` 算 |

- **比例**：1 cm 对 1 cm，和角色一致；`StandAt` 之后，人的身高就是真实身高。
- **面板的点击**：每只手是 Slate 的一个虚拟使用者（`UWidgetInteractionComponent`），扳机是左键，摇杆上下是滚轮。系统鼠标与键盘焦点都不动。没有用 `OKSlateInput::PointAt`，因为它点的是游戏窗口的像素，世界里的面板不在窗口上。
- **帧序**：头与手在世界开始更新之前读入，所有场景同一帧看到同一份；「刚按下」只出现一帧。
- **手柄对应**：先给 Touch 与 Index 两种，其他手柄靠运行时自己转换。**没有实机试过。**

## 三、没有头显怎么测

经 MCP 的 `ui_exec`：

| 指令 | 作用 |
|---|---|
| `ok.VR` | 印出 JSON：头、手、按键、指到面板的哪个像素、引擎还找不找得到 OpenXR（`openxr_reachable`）、运行时的加载器有没有进到进程里（`openxr_loaded`）、还有多少着色器没编完（`shaders_left`，编完之前拍的图没有面板、脸是灰的） |
| `ok.VR head X Y Z [俯仰 偏航 翻滚]` | 头的姿势，房间坐标，cm |
| `ok.VR hand left\|right X Y Z [...]`、`hand right lost` | 手的姿势、追踪不到 |
| `ok.VR aim right X Y Z` | 手转向世界里的一点 |
| `ok.VR point right 像素X 像素Y` | 手指向最新那块面板的像素 |
| `ok.VR button right trigger 1`、`ok.VR stick left 0 1` | 按键与摇杆 |
| `ok.VR stand / follow / turn / recenter / fade / vignette` | 同接口 |
| `ok.VR place X Y Z [偏航]` | 把最新那块面板放到世界里 |
| `ok.VR arc right [X Y Z]`、`ok.VR arc right off` | 画弧线：到指定落点，或抛到脚下的地板高度 |
| `ok.VR pad 现值 最小 最大 小数位`、`ok.VR pad said` | 开数字键盘、读回结果 |
| `ok.VR panel`、`ok.VR panel 0` | 开、关一块试验面板，印出按了几次、滑杆在哪 |

自动测试：`Tools\lua\lua.exe Tools\tests\vr_fake_smoke.lua`（先验证没带 `-OKVR` 时什么都没变，再验证头、手、面板、读卡器介面）。

左右眼图用 `ui_screenshot`，左半是左眼，右半是右眼。

## 四、分工

| 组 | 做什么 | 只改 |
|---|---|---|
| F | 共用基础、读卡器、Studio | `Plugins/OKVR`、`.uproject`、读卡器与 Studio |
| C | 街区：第一人称、瞬移、舒适度、效能、手机与对话面板 | 街区自己的档 |
| E | VR 时卡通光的方向固定、两眼同值（八处材质，以 `OKVR::Active()` 分支）；读卡器的身高尺与右上角选单进板子 | 那八处材质、读卡器这两个元件 |
| 未定 | 1 对 1 的 VR：E 不做，等使用者决定 | |

共用基础缺什么请提出来，由 F 改；各场景以 `OKVR::Active()` 分支，没带 `-OKVR` 时行为不能变。

## 五、打包

开了一次画两眼，着色器要另一套，打包版只带 cook 当时的那一套。所以打包版的 `-OKVR` 有两个选择，还没定：

- 整个专案改成 cook 时就开：一份包两用，平面模式的代价要先量。
- 另外 cook 一份 VR 包：平面版完全不变，包多一份。

在那之前，VR 只在开发版（编辑器执行档 `-game`）可用。

## 六、还没做

| 项目 | 说明 |
|---|---|
| 卡通光固定方向（E 做） | 接口 `LightForward` 已有，街区的显示光可以先用；读卡器已在 `UpdateCameraKeyLight` 接上：执行时的共享材质本来就由参数喂光方向。上面八处里现生的六支材质与顶点色材质，带 `-OKVR` 启动时才多接 `OKKeyLightOverride`／`OKKeyLightDir`（`KKMaterialExposure.cpp` 的 `OKViewerLightComponent`），由 `ApplyOwnKeyLight` 喂；没带时着色器文字一字不变。`KKPreviewActor.cpp:2009` 本来就有这个参数；`:4342` 是水面，不是角色，还没改。假立体近看（约 1.2 米）转头 40 度：改前腿上冒出一片阴影，改后与没转头时一样，左右眼一致。平面图 5 张卡、两条材质路径改前改后最多差 1 级（与重拍一次的起伏相同） |
| 读卡器、Studio 的面板 | 读卡器假立体跑过，两眼的画面与用手点分页换页都看过：整张介面画到贴图、放在一块板上，手点到的像素经 `OKSlateInput` 送回原介面（`OKReaderVR.cpp`）；身高尺在 VR 里是立在她旁边的一把真尺（0～300 cm，位置看人站在哪里，不看头转向哪里；`OKReaderVR::Beside`），右上角的介面选单是板子上一按就展开的按钮列（下拉清单会另开窗口，板子上没有地方；不列旧版 UMG，它没有可以上板子的画面，换过去就回不来）。Studio 直接把面板装进 `AOKVRPanel`，假立体跑过：按钮、透过板子点物件、拖移动轴都通（`Tools\tests\vr_studio_smoke.lua`），下拉清单也通；读卡器四套介面（classic、swiss、kk、kks）的分页、滑杆、清单、文字框与 KK／KKS 的色盘都用手走过（`Tools\tests\vr_interfaces_smoke.lua`）。classic 与 swiss 走到的页面没有出现颜色栏，没测到 |
| 补画 pass 的右眼 | 已照引擎的做法改成主眼一次画两眼（`OKSourceMaterialMesh.cpp`），街区还没实跑 |
| 立体的代价 | 读卡器已量（第七节）；街区、低配机器与真头显还没量 |
| 头部延迟补偿 | 目前用 game thread 读到的姿势，没有在送画面前再修正一次；要有头显才验得了，先不写 |
| KK／KKS 的背景图 | 只是远处一张约 40 度宽的平面图，四周是黑的 |
| 惯用手 | 设定与接口（`OKVR::Main()`）有了，还没有场景用它 |
| 中文输入 | 文字键盘只有英数与符号 |

## 七、量到的数字

2026-12-24，假立体，C012（预设服装），RTX 5090，整机独占，每种 12～15 秒，中位数。**低配机器与真头显的数字没有。**

### 每眼 2000×2200（头显的量级）

**Studio 的几行实际只有每眼 1600×1800**：它的启动器没带 `-ForceRes`，视窗被压成 3200×1800（截图尺寸核对过）。读卡器有读回，是 2000×2200。Studio 要带 `-ForceRes` 重量。

| 模式 | 设定 | 一帧 ms | GPU ms | 显存 MB |
|---|---|---:|---:|---:|
| 读卡器 | 画布 200% | 6.52 | 6.17 | 4809 |
| 读卡器 | **画布 100%（预设）** | 3.13／3.09 | 1.79／1.79 | 2202 |
| 读卡器 | 画布 100%＋轻量 | 3.08 | 0.90 | 2175 |
| 读卡器 | 画布 70%＋轻量 | 3.07 | 0.78 | 2175 |
| Studio（一个角色） | 画布 200% | 7.37 | 3.94 | 3871 |
| Studio | **画布 100%（预设）** | 7.66／7.61 | 1.52／1.54 | 2053 |
| Studio | 画布 100%＋轻量 | 7.53 | 1.14 | 1913 |
| Studio | 画布 70%＋轻量 | 7.53 | 1.06 | 1911 |

- **读卡器平常以 200% 画**（四倍像素再缩小，为了细线）。这一节的旧版没有发现，把它当成头显大小的代价；「一帧 7.1 毫秒、显存多 2.1 GB」要作废。VR 现在由 `ok.VR.Canvas` 决定，预设 100%，细线会比 200% 粗糙，嫌锯齿可以调高。
- **目标是 120 FPS（8.33 ms，5090＋9950X3D，不降画质）。** 读卡器到了。**Studio 没有到**：一个角色约 7.6 ms，三个角色（C012、C087、C091）22 ms，95 百分位 34 ms。
- Studio 的时间在 game thread 等角色的解算：每个角色每帧都解一次布料与头发摆动，等最慢那一个约 12 ms。画布与轻量都帮不上。还没有动手省。
- **72 Hz（13.9 ms）的低配目标**：不知道到不到。轻量让 GPU 时间在读卡器少一半、在 Studio 少四分之一，可以拿来估，但没有在低配机器量过。
- **100% 时卡住的是 game thread，不是 GPU**：读卡器约 3.1 毫秒，Studio 约 7.6 毫秒。低配机器的 CPU 较慢，Studio 要先看这里；轻量帮不上。
- 「轻量」关掉环境遮蔽、光晕、萤幕反射、镜头光斑、色散、景深，抗锯齿改用 FXAA。

守门：`Tools\tests\vr_frame_guard.lua`（读卡器 C012、每眼 2000×2200、中位数 ≤ 8.33 ms；整机独占才算数，自带反面）。**写好了，还没有跑出过结果。** `ok.VR state` 的 `frame` 会报最近 300 帧的中位数、95 百分位、目标与实际画布大小，目标用 `ok.VR.TargetMs` 改。假立体要 `t.MaxFPS 0`、`r.VSync 0` 才有意义；真头显由运行时定节奏，看 `late_share`。

### 遮挡查询

| 模式 | 画布 | 预设 | 关掉查询 | 改用 HZB |
|---|---|---:|---:|---:|
| 读卡器 | 100% | 3.13／3.09 | 3.09 | 3.13 |
| Studio | 100% | 7.66／7.61 | 7.57 | 7.58 |
| Studio | 200% | 7.37 | 7.41 | 没量 |

（一帧毫秒）**省不到，维持预设。** 等查询结果只是「GPU 还没画完」显现的地方，画布 100% 时 GPU 不是瓶颈，也就没有等待。读卡器在 200% 时关掉查询会怎样没有量。街区由 C 量。

### 一次画两眼与逐眼各画（每眼 1600×1600，画布 200%）

| 怎么画 | 一帧 ms | GPU ms | 绘制次数 | 显存 MB |
|---|---:|---:|---:|---:|
| 平面 | 2.95／2.89 | 2.42／2.41 | 308 | 2039 |
| 一次画两眼 | 4.04／3.92 | 3.62／3.59 | 342 | 3004 |
| 逐眼各画 | 4.07／3.94 | 3.61／3.60 | 558 | 3007 |

那时瓶颈在 GPU，所以少掉的绘制次数看不出好处。**读 `RenderThreadTime` 要先扣掉等 GPU**：看 `Exclusive/RenderThread/InitViews_Scene`，换一个解析度，跟着涨的就是在等。

## 八、用户真机测试步骤

**还没有人在真的头显上跑过。** 下面的步骤照程式与引擎的写法列出；标「没验证」的地方请以实际看到的为准。

### 1. 启动前

1. 打开 Pimax Play，接上头显，等它显示头显与两只手柄都已连接。这台机器的 OpenXR 已经指向 Pimax，不用另外开 SteamVR。
2. 用 Index 手柄或其他要经 SteamVR 定位的手柄时，先把 SteamVR 开起来（没验证）。
3. 关掉其他正在跑的游戏与编辑器，显存留给头显：读卡器与 Studio 在头显大小的画布约用 2.2 GB。
4. 在 Pimax Play 里把房间的地板高度校正好。程式用地板当 0，没校正时人会浮起来或陷下去。

### 2. 启动

按 `Win + R`，贴上其中一行：

| 要试什么 | 指令 |
|---|---|
| 读卡器 | `F:\OpenKoikatsu\CardReaderDevelopment.cmd -NoBuild -- -OKVR` |
| Studio | `F:\OpenKoikatsu\SceneEditor.cmd -- -OKVR` |

没有 `-OKVR` 就是平常的平面版，不会碰头显。

**第一次会比较久。** 立体用另一套着色器，读卡器约六百多个，编完之前她的脸是灰的或红的、面板可能看不到。等画面左上角的 `Preparing Shaders` 消失再看。总共要多久没有量到，请预留几分钟；之后再开就不用等。F 树的读卡器已经编过一次，但真头显可能还会多编几个。

### 3. 进去以后

| 动作 | 结果 |
|---|---|
| 转头、走动 | 视角跟着动 |
| 手指向面板，按扳机 | 点按；按住可以拖滑杆 |
| 摇杆上下 | 捲动 |
| 左手选单键（读卡器） | 把面板移回正前方 |
| 左手选单键按住 0.7 秒 | 打开「VR 设定」 |
| 手指向面板，按住握把 | 抓着面板走；同时推摇杆可以拉近推远 |
| 两只手都抓着同一块 | 拉开变大，靠近变小 |
| 按一下文字框 | 跳出文字键盘；`OK` 送出，`X` 关掉 |

「VR 设定」里有：画布大小、画质（完整／轻量）、姿势（站着／坐着）、坐着时的眼高、惯用手、重设朝向与身高。改了马上生效并存下来（`GameUserSettings.ini` 的 `[OKVR]`），也能用指令读写：`ok.VR.Canvas`、`ok.VR.Light`、`ok.VR.Seated`、`ok.VR.EyeHeight`、`ok.VR.LeftHanded`，`ok.VR state` 一次列出全部。

- **坐着玩**：先选「坐着」，坐正看前方，再按「重设朝向与身高」。之后眼睛在设定的高度（预设 160 cm）。
- **惯用手**：给各场景用（`OKVR::Main()`）。读卡器与 Studio 两只手本来就都能点，看不出差别；选单键固定在左手，因为 Touch 手柄只有左手有。
- **文字键盘只有英数与符号**，不能打中文。

请特别看这几件：

- 两眼看到的是不是同一个画面、有没有哪只眼缺东西。
- 她的大小与地板高度对不对。
- 转头时她脸上的阴影会不会跟着晃（应该不会）。
- 手的光束指的方向和手一致吗；每个按键有没有反应。
- 面板的字看不看得清、距离舒不舒服。
- 觉得晕就先拿下来，记下当时在做什么。

### 4. 出问题看哪里

| 症状 | 先看 |
|---|---|
| 头显里没画面，桌面窗口正常 | log 里搜 `OK VR:`。正常会有 `both eyes are drawn`，另一行的 `system=` 是 `OpenXR`。`system=none` 表示没接上 OpenXR，再搜 `LogHMD` 看原因 |
| 手看不到或按键没反应 | log 里搜 `hands' buttons`；目前只对应 Touch 与 Index 两种手柄 |
| 画面卡 | 在 Pimax Play 把画质或解析度调低再试 |

log 的位置：读卡器在 `F:\OpenKoikatsu\Saved\Logs\CardReader\`，Studio 在 `F:\OpenKoikatsu\Saved\Logs\SceneEditor\`，取时间最新的一份。回报时请附上那一份，并写头显与手柄的型号。

### 5. 目前没有的

瞬移与转身只在共用基础里，读卡器与 Studio 还没有接；1 对 1 的 VR 未定；打包版不支援。
