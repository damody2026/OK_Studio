# KK / KKS 人物编辑器 DreamUI 分类顺序修正计划

工作目录 `C:\portable\OpenKoikatsu`，引擎 `D:\PhysX\UE5.8`。用户对照图在 `C:\Users\Damody\AppData\Local\Temp\codex-clipboard-8508be6e-2e22-47f0-80ce-b175d9974f6f.png`。左边深色是当前实现，右边白底是目标顺序。按右边从上到下核对，保留 DreamUI 自制视觉。

## 1. 优先修正脸部左栏

| 序号 | 目标入口 | 核对内容 |
| --- | --- | --- |
| 1 | 全体 | 头部种类和缩略图 → 恢复当前头型的默认面部 → 面部宽度、上方前后、上方上下、上方尺寸、下方前后、下方宽度 → 特殊表现种类和强度 → Material Editor 的 Body、Face、All 三个入口 |
| 2 | Head | Head Scale、Head Position、Head + Neck Scale、Upper Head Scale、Upper Front Head Scale、Lower Head Scale 1、Lower Head Scale 2、Head Collision Scale。各有数值输入和重置 |
| 3 | 耳朵 | 尺寸、Y 角度、Z 角度、上方形状、下方形状 → 三组各自独立的双侧、左、右选择。第一组共用 Ear Scale 与 Ear Offset，第二组 Upper Ear Scale，第三组 Lower Ear Scale |
| 4 | 下颚 | 下巴与下颚参数 |
| 5 | 脸颊 | 脸颊参数 |
| 6 | 眉毛 | 眉型和眉毛参数 |
| 7 | Upper Eyelashes | 独立上睫毛选择 |
| 8 | Lower Eyelashes | 独立下睫毛选择 |
| 9 | 眼型 | 眼部形状 |
| 10 | Eyes 2 | 核对对应扩展眼部参数 |
| 11 | 眼睛 | 眼球、瞳孔及眼部外观 |
| 12 | Eye Overlays | 眼部覆盖贴图 |
| 13 | 鼻子 | 鼻部参数 |
| 14 | 嘴巴 | 基础口型 |
| 15 | Mouth 2 | 核对并接入扩展嘴部编辑 |
| 16 | 痣 | 痣的选择和位置 |
| 17 | 化妆 | 化妆参数 |
| 18 | 全部变形 | 汇总脸部变形 |

## 2. 核对绑定和布局

两版分别核对 Assembly-CSharp/ChaCustom 下的 CustomChange*Menu 和 Cvs*，结合 plugins 下 KKABMX 或 KKSABMX 的 KKABMX.GUI/InterfaceData.cs 和 KKABMX_GUI.cs 核对插入位置、左右分组、数值倍率和重置逻辑。其他插件按实际注册位置核对。逐页记录源控件、DreamUI 入口、实际写入字段、条件显隐与回读结果，标出缺项和重复项。覆盖脸、身体、头发、服装、配件、角色、系统和预览。核对 KKS 的 CvsInterest 等版本差异。

- 从 Config/ReaderEditor/pages.maker.json、OKReaderScreen.cpp、现有页面构建器和三种语言表追踪到每个真实控件。核对用户图中的中英文标签和页名，确保切页、控制路径、语言切换一致。保持现有功能可达，禁止用重复页面或空按钮填数。
- 参照本机 KK 与 KKS 各自的分类注册、插件扩展入口和操作流程，核对其余主分类顺序与子页，记录两版差异。有差异的项目分别配置。截图未展示的项目以可查证的资料为准。参考目录为 F:\Koikatsu\Koikatsu1\Koikatu\kk_decomp 和 F:\Koikatsu\Koikatsu2\KoikatuSunshine\kks_decomp。
- 调整左侧按钮高度、间距与文字适配，在常用窗口尽可能同时看到全部 18 个入口，较小窗口能滚动到最后一项。保持右上角界面下拉菜单，右栏依次为紧凑服装状态、配件显示、表情、视线、姿势、灯光、背景。

## 3. 验收

遵守项目 AGENTS.md，按改动增量编译。在 KK、KKS 分别读取实际显示的菜单逐项与上表比对，点开每页核对内容和选中状态。重点确认上、下睫毛分开生效，Eyes 2、Mouth 2、Eye Overlays 各自可用。提供两套实机截图、顺序对照和具体未解决项。若缺少扩展来源，明确指出受影响的入口和已查到的依据。保留共用工作树内其他改动，原作资料、角色卡与截图只留本机。
