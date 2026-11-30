# 目前支援的 KK／KKS mod 與外掛（2026-11-29 盤點）

這份清單是從 `Tools/ok-extract/src` 的程式碼整理出來的，**沒有逐一開卡驗證**。來源主要是：

- [card.rs](../Tools/ok-extract/src/card.rs)：角色卡 `KKEx` 的分派（約第 2511 行起）
- [card_plugins.rs](../Tools/ok-extract/src/card_plugins.rs)：通用的角色卡外掛
- [appearance/properties/plugins.rs](../Tools/ok-extract/src/appearance/properties/plugins.rs)：讀卡器外掛頁可編輯的外掛資料
- [studio_scene.rs](../Tools/ok-extract/src/studio_scene.rs)、[studio_scene_plugins.rs](../Tools/ok-extract/src/studio_scene_plugins.rs)：Studio 場景外掛
- [mmdd.rs](../Tools/ok-extract/src/mmdd.rs)、[vnge.rs](../Tools/ok-extract/src/vnge.rs)、[vnge_ext.rs](../Tools/ok-extract/src/vnge_ext.rs)：MMD 與 VNGE
- [compat_audit.rs](../Tools/ok-extract/src/compat_audit.rs)：相容性稽核的分類表（`supported`／`partial`／`ui_or_meta`／`unsupported`）
- [Tools/base_library_shared_mods.txt](../Tools/base_library_shared_mods.txt)：基礎庫的共用 mod

「支援」指程式會讀這份資料並用在顯示或匯入上。這不代表每種寫法、每個版本都已經和原作逐像素一致。

## 一、角色卡外掛（KKEx 擴充資料，開卡時讀取並套用）

| 外掛 | KKEx 鍵 | 實作內容 | 程式位置 |
|---|---|---|---|
| Sideloader | `com.bepis.sideloader.universalautoresolver`（也認 `EC.Core.Sideloader.UniversalAutoResolver`） | 依 zipmod GUID 找到實際用的部件；外觀編輯時整份重寫，不給手動改 | `card.rs` `parse_kkex`、`appearance.rs` |
| UncensorSelector | 含 `uncensorselector` 的鍵 | 身體 `BodyGUID`、陰莖 `PenisGUID`、睪丸 `BallsGUID`；設定檔依序讀卡片旁、專案 `Config/`、遊戲的 `.cfg` | `card.rs`、`mods.rs` |
| ABM／ABMX（BonemodX） | `KKABMPlugin.ABMData` | 解碼 LZ4 + MessagePack 的骨骼修改；編輯器用 `bone.*` 改（無損寫回） | `abmx.rs`、`editor_mods.rs` |
| MaterialEditor | `com.deathweasel.bepinex.materialeditor` | 開關 renderer 顯示、換貼圖、顏色、float、換 shader、複製材質、貼圖 offset／scale | `card.rs` `parse_material_editor_*`、`material_editor.rs` |
| KoiSkinOverlayX | `KSOX` | 皮膚 overlay | `card.rs` `parse_ksox` |
| KoiClothesOverlayX | `KCOX` | 衣服 overlay 和衣服遮罩 | `card.rs` `parse_clothes_overlays`／`parse_clothes_masks` |
| Pushup | `com.deathweasel.bepinex.pushup` | 依服裝改胸部形狀，保留未套用前的身形 | `card.rs` `apply_pushup_shape` |
| HairAccessoryCustomizer | `com.deathweasel.bepinex.hairaccessorycustomizer` | 髮飾的頭髮顏色 | `card.rs` `parse_hair_accessories` |
| MoreAccessories | `moreAccessories` | 超過 20 格的額外飾品欄（`additionalAccessories` XML） | `card.rs` `append_more_accessories` |
| DynamicBoneEditor | `com.deathweasel.bepinex.dynamicboneeditor` | 動態骨參數覆寫 | `card.rs` `parse_dynamic_bone_editor` |
| Colliders | `com.deathweasel.bepinex.colliders` | 胸部、地板、裙子碰撞的開關 | `dbone/game_colliders.rs` |
| EyeControl | `com.deathweasel.bepinex.eyecontrol` | `EyeOpenMax`、`DisableBlinking` | `card_plugins.rs` `apply_eyecontrol` |
| EditFangs | `org.njaecha.plugins.editfangs` | 虎牙網格 `cf_O_canine` 的變形（照原外掛邏輯移植） | `card_plugins.rs` `apply_edit_fangs` |
| ClothingBlendShape | `nakay.kk.ClothingBlendShape` | 衣服 blendshape 權重（預設 20.0 加上卡上存的值） | `card_plugins.rs` `apply_clothes_blend_shapes` |
| AccStateSync | `madevil.kk.ass` | 依穿著狀態或自訂群組顯示、隱藏飾品；新版（version ≥ 6）與舊版格式都讀 | `card_plugins.rs` `parse_acc_state_sync` |
| KKS_Accessory_States | `Accessory_States` | 卡上沒有 `madevil.kk.ass` 時，轉成 AccStateSync 的資料來用 | `card_plugins.rs` `parse_accessory_states` |
| PregnancyPlus | `KK_PregnancyPlus` | 腹部膨脹的 `inflation*` 數值與開關 | `card.rs`、`editor_mods.rs` |
| InvisibleBody | `KK_InvisibleBody` | 隱藏身體 | `card.rs` `invisible_body` |

### 只能在讀卡器外掛頁編輯、不影響畫面

| 外掛 | KKEx 鍵 |
|---|---|
| HairShadowColorControl | `HairShadowColorControl` |
| EyeShaking | `com.deathweasel.bepinex.eyeshaking` |

讀卡器外掛頁可編輯的完整清單見 `plugins.rs` 的 `PLUGIN_SECTIONS`。ABMX 和 Sideloader 刻意不放進這個清單：ABMX 用 `bone.*` 編輯，Sideloader 的 resolve 清單不能手改。

### 只當成中繼資料，不做任何處理

AdditionalCardInfo、AuthorData、MigrationHelper、PluginListTool、KKAPI（`marco.kkapi`），以及名稱含 maker、sliders、autosave 等純 UI 外掛的資料（`compat_audit.rs` 的 `ui_or_meta`）。

不在以上清單的外掛，稽核時都會標成 `unsupported`。

## 二、Studio 場景外掛（OK Studio 匯入原作場景時用）

| 外掛 | KKEx 鍵 | 實作內容 |
|---|---|---|
| Timeline | `timeline` | 攝影機、物件、骨骼、IK、表情、燈光、道具顏色等軌道，曲線用 cubic Hermite 插值 |
| KKPE／HSPE | `kkpe` | 角色與道具的骨骼 TRS、blendshape；Timeline 裡的動態骨與碰撞參數、FBBIK 權重 |
| NodesConstraints | `nodesConstraints` | 物件與骨骼／IK 之間的約束 |
| KK_AnimationController | `KK_AnimationController` | 當成約束的備援來源 |
| MaterialEditor | `com.deathweasel.bepinex.materialeditor` | 場景道具的材質 |
| TreeNodeNaming | `org.njaecha.plugins.treenodenaming` | 工作區樹狀節點的自訂名稱 |
| SaveCameraObjectFOV | `com.rikkibalboa.bepinex.savecameraobjectfov` | 各攝影機物件的 FOV 與主攝影機 FOV |
| MoarCamz | `orange.spork.moarcamzplugin` | 額外的 Studio 攝影機欄位 |
| StudioSceneSettings | `com.deathweasel.bepinex.studioscenesettings` | 近／遠裁切面、陰影距離、地圖遮罩 |
| StudioImageEmbed | `com.deathweasel.bepinex.studioimageembed` | 內嵌的 PNG／JPEG 背景與邊框圖 |
| ShadowSettings | `ShadowSettings`、`com.shallty.shadowsettings` | 陰影設定 |
| LightSettings | `LightSettingsData`、`com.rikkibalboa.bepinex.lightsettings` | 燈光設定 |
| LightSwitch | `lightSwitch` | 燈光開關 |
| StudioCharaLightLinkedToCamera | `com.jim60105.kk(s).studiocharalightlinkedtocamera` | 角色燈光鎖定在攝影機上 |
| RendererEditor | `rendererEditor` | 只支援 Timeline 裡的 `targetEnabled`、`Float_*`、`Color_*`、`Vector4_*`、貼圖 offset／scale 軌道 |
| ShalltyUtils | （Timeline 軌道） | 只支援物件與骨骼的單軸位置、旋轉、縮放軌道；`com.shallty.shalltyutils` 本身只當中繼資料 |
| MMD Director | `mmddirectorData`（v2）、`-mmddirector` 資料夾（v1） | VMD 角色動作轉成 `.okanim`（含 IK、扭轉分散等），VMD 攝影機轉成 Studio 攝影機軌道 |
| KKVMDPlay | `KKVMDPlayExtSave` | 讀 XML，找到 `.vmd` 與音訊 |
| VNGE | `vnge_kfa`、`vnge_kfa2`、`vnge_sss`、`vnge_sssadv`、`vnge_sssb`、`vnge_actor`、`vnge_physics`、`vnge_sound`、`vnge_sound_extdata`、`vnge_vnss` | 關鍵影格動畫（Bezier、FK、IK、表情、攝影機）、場景狀態、角色、物理、聲音、劇本 |
| VNGE rig | `vnge_rig` | **只支援一部分**（`partial`） |

只當中繼資料：`CharaStudioTweak`、`com.shallty.shalltyutils`、`RSkoi_ComponentUtil`。

Timeline 也支援 MaterialEditor（float、color、貼圖 offset／scale）、PregnancyPlus（`inflation`）、EyeShaking（`shakingEnabled`）、NodesConstraints（`constraintEnabled`／`constraintPos`／`constraintRos`）的軌道。完整清單見 `compat_audit.rs` 的 `classify_timeline_interpolable`。

## 三、當成資源讀取的 mod

依 [Tools/base_library_shared_mods.txt](../Tools/base_library_shared_mods.txt)：

| 類別 | 內容 |
|---|---|
| Sideloader zipmod | 2026-11-24 起整棵 `mods/` 都算共用資源，轉進基礎庫；卡片沒錄到的 mod 用 `mods_index.db` 查 |
| 全域修正與身體 | `KKS_Fixes`、`KKS_UncensorSelector`、`KK_UncensorSelector`、`BetterPenetration` |
| 覆蓋原版路徑的 bundle | 身體外框修正、和服遮罩、眼睛皮膚、臉部彩繪等（清單裡 `zipmod|abdata/...` 那幾行） |
| 陰影 ramp | `[dak]cgramp`、Minimalist Shadows、RevRamp、Shade Mod、More Shadow Types、YamadaMod ramp、ZMR shadow；依遊戲 `UserData/config/system.xml` 的 `rampGUID` 選用 |
| MaterialEditor shader 包 | `KK_MaterialEditor`、xukmi、nharuka |

BetterPenetration 目前會讀它的身體和部件包。[belly_bulge.rs](../Tools/ok-extract/src/belly_bulge.rs) 有腹部隆起相關的程式，但還沒確認是否完整移植了 BP 的插入變形。

### 支援的 shader（`compat_audit.rs` 的 shader 分類）

原作 Shader Forge 系列，以及 `standard`、KKUSS（`kkuss`、`kkussitem`、`kkussalpha`、`kkusshair`）、KKUTS（`kkuts`、`kkutsitem`、`kkutsalpha`、`kkutshair`、`kkutseye`、`kkutseyew`，含 `_tess` 版本）、`ibl_shader`、`ibl_shader_alpha`、`goo`、`bettermatcap`、`da/chara/oil painting`、`harvexarc-xray`／`harvexarc/xray`。不在名單上的 shader 都標成 `unsupported`。

## 四、和整合包外掛名錄的交叉比對

比對對象是 `C:\Users\Damody\Downloads\插件名录.txt`：「洋葱协议（轻量启动器版）1.5.0」，2026-11-29 20:24 匯出，共 801 筆 BepInEx 外掛加 3 筆 ModKit。名錄裡的同一個外掛常重複出現（KK、KKS 各一份），下面以 GUID 去重。

**比對方法**：拿名錄的 GUID 和名稱搜尋 `Tools/ok-extract/src`、`Source/`、`Plugins/` 的程式碼。名錄外掛是否會在卡片或場景存資料，是依各外掛的一般行為判斷，**沒有逐一核對外掛原始碼**；標「待確認」的也還沒拿實際卡片驗證。

### 4.1 名錄裡有，專案已實作

| 名錄 GUID | 專案的處理 |
|---|---|
| `com.bepis.bepinex.sideloader` | 解析 zipmod 與 resolve 清單 |
| `com.bepis.bepinex.extendedsave` | 讀角色卡與場景的 `KKEx` 區塊（所有外掛資料都靠它） |
| `com.deathweasel.bepinex.uncensorselector` | 讀身體、陰莖、睪丸的 GUID 與設定檔 |
| `KKABMX.Core` | 讀並編輯 `KKABMPlugin.ABMData` |
| `com.deathweasel.bepinex.materialeditor`（含 `.maker`、`.studio`） | 讀角色卡與場景道具的材質編輯 |
| `KSOX`、`KCOX` | 皮膚、衣服 overlay 和遮罩 |
| `com.deathweasel.bepinex.pushup` | 胸部形狀 |
| `com.deathweasel.bepinex.hairaccessorycustomizer` | 髮飾顏色 |
| `com.joan6694.illusionplugins.moreaccessories` | 額外飾品欄 |
| `com.deathweasel.bepinex.dynamicboneeditor` | 動態骨參數覆寫 |
| `com.deathweasel.bepinex.colliders` | 胸部、地板、裙子碰撞的開關 |
| `com.deathweasel.bepinex.eyecontrol` | 眼睛張開上限、停止眨眼 |
| `org.njaecha.plugins.editfangs` | 虎牙變形 |
| `nakay.kk.ClothingBlendShape` | 衣服 blendshape |
| `madevil.kk.ass` | AccStateSync |
| `Accessory_States` | 轉成 AccStateSync 的資料 |
| `KK_PregnancyPlus` | 腹部膨脹 |
| `com.deathweasel.bepinex.invisiblebody` | 隱藏身體（卡上的鍵是 `KK_InvisibleBody`） |
| `nakay.kk.CopyChaBodyMat` | 複製身體材質給指定 renderer（`extract.rs`） |
| `com.deathweasel.bepinex.accessoryclothes` | 飾品型衣服（`accessories.rs`，會先檢查遊戲裡有沒有這個 DLL） |
| `ClothesToAccessories` | 衣服或頭髮轉成飾品元件的邏輯（`accessories.rs`） |
| `com.rclcircuit.bepinex.modboneimplantor` | mod 骨骼植入與身體綁定（`dbone/implant.rs`） |
| `animal42069.KKbetterpenetration` | 讀 BP 的身體與部件 zipmod；插入變形是否完整移植，待確認 |
| `com.joan6694.illusionplugins.timeline` | Studio Timeline 軌道 |
| `com.joan6694.kkplugins.kkpe` | KKPE 骨骼、blendshape、動態骨 |
| `com.joan6694.illusionplugins.nodesconstraints` | 約束 |
| `com.deathweasel.bepinex.animationcontroller` | 當成約束的備援來源 |
| `org.njaecha.plugins.treenodenaming` | 工作區節點名稱 |
| `orange.spork.moarcamzplugin` | 額外攝影機欄位 |
| `com.deathweasel.bepinex.studioscenesettings` | 裁切面、陰影距離、地圖遮罩 |
| `com.deathweasel.bepinex.studioimageembed` | 內嵌背景與邊框圖 |
| `ShadowSettings`（Madevil） | 陰影設定 |
| `starstorm.lightsettings` | 燈光設定 |
| `com.jim60105.kk.studiocharalightlinkedtocamera` | 角色燈光鎖定攝影機 |
| `KK_VMDPlayExtSavePlugin` | 讀 `KKVMDPlayExtSave`，VMD 轉成 `.okanim` |
| `a43c1bf8-…`（UnityConsoleK_VNGE）、IronPython | VNGE 場景資料（kfa、sss、actor、vnss 等）；`vnge_rig` 只支援一部分 |

### 4.2 只做了一部分

| 名錄 GUID | 現況 |
|---|---|
| `com.joan6694.hsplugins.renderereditor` | 只支援 Timeline 裡的 RendererEditor 軌道，場景裡 RendererEditor 本身的設定沒讀 |
| `com.shallty.shalltyutils` | 只支援 Timeline 的單軸軌道 |
| `com.deathweasel.bepinex.eyeshaking` | 只能在讀卡器外掛頁編輯原始資料，畫面上沒有效果 |
| `Marco.SkinEffects` | `KKCardReader` 只讀處女膜相關狀態給街區用，汗水、淚水、紅暈等皮膚效果不顯示 |
| `com.essu.stiletto`、`JiarongGu.HighHeelPlugin.Modified` | 只在 MMD 匯入時讀 Stiletto 的 `.txt` 高跟鞋設定；一般開卡不套用 |

### 4.3 名錄裡有，會在卡片或場景存資料，專案還沒實作

這些是缺口：卡片或場景帶了它們的資料時，OK 這邊會忽略。

**角色卡相關**

| 名錄 GUID | 外掛 | 備註 |
|---|---|---|
| `com.deathweasel.bepinex.moreoutfits` | More Outfit Slots | 超過預設數量的服裝欄；專案依索引讀服裝陣列，可能已經能讀到，待確認 |
| `madevil.kk.ca` | Character Accessory | |
| `madevil.kk.mr` | Material Router | |
| `madevil.kk.AAAPK` | AAAPK | 飾品掛到其他骨骼 |
| `madevil.kk.BendUrAcc` | BendUrAcc | 飾品骨骼變形 |
| `marco.MoreAccParents`、`SMAP` | 更多飾品掛點 | |
| `nakay.kk.ChaAlphaMask` | Character Alpha Mask | |
| `org.njaecha.plugins.dbde` | DynamicBoneDistributionEditor | 也會存在場景 |
| `org.bepinex.plugins.TitiYureEditor`、`KKS_TitiYureEditor` | 胸部晃動編輯 | |
| `com.snw.bepinex.breastphysicscontroller` | BreastPhysicsController | |
| `prolo.chararmorpher` | Character Morpher | |
| `LewdCrestX`、`picolet21.koikatsu.LewdCrest` | 淫紋 | |
| `KK_Pregnancy` | 懷孕（不是 PregnancyPlus） | |
| `marco.becometrap` | Become Trap | |
| `OverlayLayers`、`TexSwap` | Madevil 的貼圖類外掛 | |
| `Keitaro.SkinAssEffects` | Additional Ass Skin Effects | |
| `ClothColliders` | 衣服碰撞（設定在 zipmod 裡） | |
| `madevil.kk.BonerStateSync`、`madevil.kk.DynamicBoner`、`madevil.kk.AccGotHigh` | H 相關狀態 | |
| `HairShadowColorControl` | — | 名錄裡**沒有**這個外掛；專案只能在外掛頁編輯 |

**Studio 場景相關**

| 名錄 GUID | 外掛 |
|---|---|
| `com.deathweasel.bepinex.fkik` | FK 與 IK 同時開 |
| `orange.spork.advikplugin` | AdvIK |
| `com.animal42069.additionalfknodes` | 額外的 FK 節點 |
| `com.animal42069.kkstudiobetterpenetration` | Studio 版 BetterPenetration |
| `org.njaecha.plugins.objimport` | 匯入 OBJ 模型 |
| `org.njaecha.plugins.StudioItemIK` | 道具 IK |
| `org.njaecha.plugins.VideoPlate` | 影片面板 |
| `org.njaecha.plugins.timelinevmdsync`、`org.bepinex.plugins.Timeline_loop` | Timeline 延伸 |
| `com.shallty.blendshapecreator` | BlendshapeCreator |
| `Countd360.CharaAnime.KK` | CharaAnime |
| `keelhauled.lightmanager` | Light Manager |
| `com.deathweasel.bepinex.studiocustommasking` | 自訂遮罩 |
| `com.deathweasel.bepinex.twolut` | 兩組 LUT |
| `StudioEffectSettings`、`org.bepinex.plugins.PostProcessingRuntime` | 後製效果 |
| `com.joan6694.illusionplugins.cameraeditor` | CameraEditor |
| `com.rskoi.particleeditor` | 粒子編輯 |
| `RSkoi.robcupisz.LightShafts` | 光束 |
| `RSkoi.LiquidShaderWobblePlugin`、`com.liquid.shader.wobble` | 液體 shader 晃動 |
| `Vaaskr.StudioBustAdjuster` | 胸部調整 |
| `com.jim60105.kk.studiotextplugin` | 場景文字 |
| `madevil.kk.SceneInfoManager` | 場景資訊 |
| `KK_VMDPlayPlugin` | VMD 播放本身（存檔資料 `KKVMDPlayExtSave` 已支援） |
| `com.deathweasel.bepinex.shaderswapper` | 換 shader（設定在外掛設定裡） |
| `AccessoriesToStudioItems` | 飾品轉成 Studio 道具 |

### 4.4 專案有實作，但名錄裡沒有

| 外掛 | 說明 |
|---|---|
| SaveCameraObjectFOV（`com.rikkibalboa.bepinex.savecameraobjectfov`） | 名錄裡沒有 rikkibalboa 的外掛 |
| `com.rikkibalboa.bepinex.lightsettings`、`com.shallty.shadowsettings` | 名錄裡用的是 `starstorm.lightsettings` 與 Madevil 的 `ShadowSettings`，專案兩種鍵都認 |
| MMD Director（`mmddirectorData`） | 它是 VNGE 的 Python 腳本，不是 DLL，所以名錄裡不會有 |
| `EC.Core.Sideloader.UniversalAutoResolver` | EC 版的 Sideloader 鍵 |
| `Accessory_States` 的 KKS 版、`KK_InvisibleBody` 等卡上的鍵 | 卡上的資料鍵和名錄的 DLL GUID 不同，實際上是同一個外掛 |

### 4.5 名錄裡其他不需要轉換資料的外掛

這些外掛不在卡片或場景存資料，或只影響原作遊戲的介面與執行環境，OK 不需要相容：

- **翻譯**：XUnity AutoTranslator、ResourceRedirector、各家翻譯 DLL（Google、DeepL、Bing、Baidu 等）、TranslationTools、`koikatsu.kk.chinese`
- **修正與最佳化**：IllusionFixes（`Fix_*`、`KK_Fix_*`）、`gpack.*`、BepInEx.Utility 系列
- **介面與製作工具**：ConfigurationManager、BrowserFolders、QuickAccessBox、Maker 系列（MakerSearch、MakerAdditions 等）、Studio 介面調整（StudioWindowResize、StudioAddonLite、TreeNodeOrdering 等）、Madevil 的 MaterialEditor 輔助（`mebs`、`mec`、`meh`）、PlusPack 系列
- **遊戲玩法與 H 場景**：KoikatuGameplayMods、HSceneOptions、MobAdder、Boop、Bulge、AnimationLoader 等
- **畫面與硬體**：Graphics Settings、Rim Remover、ShadowQualitySettings、KKUS、DLSS、FSR、XeSS、OptiScaler、VR（VRGIN、Main Game VR、kPlugVR）
- **函式庫與執行環境**：.NET 與 Microsoft 執行庫、HarmonyX、MonoMod、MessagePack、MonoTorrent、KKManager、SB3Utility、AssetStudio 等

名錄開頭的 3 筆 ModKit（`org_openkoikatsu_dream_panel`、`org_openkoikatsu_glass_shader`、`org_openkoikatsu_toon_post`）是本專案的 OK Mod，不是原作外掛。

## 五、怎麼查某張卡或某個場景缺什麼

`compat_audit.rs` 會把卡片與場景用到的外掛、Timeline 軌道、shader 逐項分成 `supported`／`partial`／`ui_or_meta`／`unsupported`，要知道具體缺哪些，跑一次稽核最準確。讀卡器的 `unknown_plugin_sections` 也會列出卡上有、但外掛頁還不認得的 KKEx 區段。
