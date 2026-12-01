# 前景眼睛／眉毛與 `ok.ForegroundNear`（2026-12-01）

讀卡器與街區裡，她的眼睛、眼線與眉毛會**透過她自己的頭髮**畫出來（使用者 2026-11-22：
「眼睛、眼框、眉毛應該要跟前髮混色，畫出半透明的效果」，後來更正為「不是前髮，是頭髮跟眼睛相關的
元件半透明混合畫」）。這份文件記的是這個功能**畫過頭**的那一面：眼白被畫到擋在前面的鼻梁、臉頰或
大腿上，以及為什麼現在是靠 `ok.ForegroundNear` 頂著、正確解又是什麼。

相關程式：
- [`Plugins/KKUnityBundle/Source/KKUnityBundle/Private/KKPreviewRuntimeMaterials.inl`](../Plugins/KKUnityBundle/Source/KKUnityBundle/Private/KKPreviewRuntimeMaterials.inl)
  `UpdateForegroundHair()`：她每一塊頭髮寫 custom depth／stencil（stencil = 她自己的 id），
  並把 `__OK_ForegroundStencil`／`Through`／`Near` 寫進那些臉部材質。
- [`Tools/GpuPoseAudit/Source/GpuPoseAudit/PrepareForegroundMaterial.cpp`](../Tools/GpuPoseAudit/Source/GpuPoseAudit/PrepareForegroundMaterial.cpp)
  產生 `<Parent>_Fg` 材質（`Tools/prepare_face_materials.lua` 呼叫它）。
- [`Source/OpenKoikatsu/OKCrowdRuntimeScene.cpp`](../Source/OpenKoikatsu/OKCrowdRuntimeScene.cpp)
  第 1058 行起：街區／人群場景的遮擋截圖（`OccluderGpu` + `EnsureForegroundCapture`）。

## 這些材質怎麼判斷要不要畫

`<Parent>_Fg` 是半透明父材質的複本，**`bDisableDepthTest=true`**，深度自己在 shader 裡算：

```
open = Pixel <= Depth + 0.05;                                  // 前面沒有東西（它取代掉的深度測試）
own  = On < 0.5 || Pixel <= Occ + eps;                         // 她身上沒有別的東西擋著
hair = Id > 0.5 && Stencil == Id                               // 擋著的是她自己的頭髮
       && abs(Custom - Depth) <= max(0.5, Depth * 0.002)
       && dot(normalize(Normal), Camera) > 0                   // 原作的背面剔除
       && own && Pixel - Depth < Near;                         // 而且那撮頭髮離眼睛夠近
shown = max(open, hair * Through);
```

`Through` 是透多少（街區 1，讀卡器 0.5）；`Near` 是「多近的頭髮才讓它透過去」，單位公分。

## 畫過頭是怎麼發生的

只有頭髮會寫 custom depth，所以 `abs(Custom - Depth)` 很小**本來是想表示「最前面那個面就是頭髮」**。

問題是**一撮頭髮貼在鼻梁或臉頰上時，頭髮和皮膚的深度只差不到 1 mm**，這個條件照樣成立。
於是最前面的其實是鼻子，眼球還在後面 2～3 cm，眼白卻被畫到鼻子上。
大腿壓在臉前面、而一綹頭髮正好壓在大腿上，是同一回事。

`own` 那一項本來就是防這件事的：用「她去掉前髮的身體」從同一個鏡頭拍的深度
（`__OK_ForegroundOcclusion`），只要有別的部位擋在前面就不透。**但讀卡器沒有這張截圖**
（`__OK_ForegroundOcclusionOn` = 0 → `own` 恆為 1），所以讀卡器只剩 `Near` 擋著。
`PrepareForegroundMaterial.cpp` 的注解自己寫了這件事。

## `Near` 本來就是分開這兩件事的那個參數

- 該透的前髮：離眼球約 **0.5～1 cm**。
- 不該透的自己的鼻梁／臉頰：離眼球約 **2～4 cm**。
- 擋在臉前的大腿、手臂：更遠。

舊的預設 12 cm 把三者全放行了。收緊到前髮那一段，就把後兩者擋掉。

### 怎麼量的（不靠人看圖）

[`Tools/foreground_eye_sweep.lua`](../Tools/foreground_eye_sweep.lua)，**讀卡器只開一次、在裡面換卡**
（使用者 2026-11-30：不要一直開關程式；而且一張卡一個讀卡器會把「在同一個實例裡換卡換不乾淨」這個
缺陷蓋掉，所以腳本反過來用它當檢查——每張卡的 Through-0 正面圖跟上一張比，一模一樣就寫
`SAMEASPREV`，表示讀卡器沒換角色，那是另一條要修的 bug，不是重開的理由）。
截圖用 `screenshot` 的 `target: "viewport"`（固定 1600×1000），不是三視圖的 `views`：`views` 會裁到
角色外框，功能打開多畫出來的像素會把圖**變大**，`image_diff` 就以 `sizes differ` 拒絕（2026-12-01）。

量的東西是
> `D = image_diff(ok.ForegroundThrough 0, ok.ForegroundThrough 0.5)`

`Through 0` 把頭髮那一項整個關掉，而且**和 `Near` 無關**，所以每張卡的對照圖只拍一次。
但 **`D` 的總量不是答案**：它數的是「這個功能畫了多少像素」，不是「畫錯了多少」。從側面看，
眼睛透過自己的頭髮顯出來本來就是功能要做的事，所以「差值要掉下來」會把功能正常運作判成壞的
（2026-12-01 前兩輪就是栽在這裡，見下面的「量錯的那兩輪」）。所以 `D` 要**分成圈內與圈外**：

| | 代表什麼 | 收緊 `Near` 時希望看到 |
|---|---|---|
| `in` 落在眼睛／眉毛的圓圈內 | 該透的：前髮蓋在眼睛上 | **不能垮**，垮了表示長瀏海的卡被自己的頭髮遮成瞎的 |
| `out` 落在圓圈外 | 畫過頭的：一綹頭髮躺在鼻梁上、臉頰上、擋在臉前的大腿上 | **要掉到 0** |

兩邊都滿足的值才算答案；找不到就表示這個參數真的分不開，要走下一節的正確解，不要挑一個兩邊都勉強的數字。

**圓圈，不是方框。**她的鼻梁就在兩眼之間，框得下兩隻眼睛的方框一定也框得下鼻梁上的穿透。所以是
眼睛與眉毛各一個圓（半徑 1.9／1.7 公分），`image_diff` 新增的 `circles` 參數做聯集。

量這件事本身要先解決四個會讓數字作廢的問題，每一個都是 2026-12-01 真的踩到的：

1. **她會眨眼，`slomo 0` 擋不住。** 臉部時鐘是獨立的（`AKKPreviewActor::SetAutomaticBlink`，讀卡器 UI 的
   `reader.face.auto_blink`），而且本來**沒有任何主控台指令或 MCP 入口能關它**。補了
   `ok.Reader.AutoBlink [0|1]`（[`OKEyeCameraAudit.cpp`](../Source/OpenKoikatsu/OKEyeCameraAudit.cpp)），
   每載入一張卡之後設一次。身體與頭髮還是靠 `slomo 0`。
2. **相機角度不能用絕對值。** `yaw -90` 的「側面」在她面朝別的方向時拍的是後腦。`measure` 現在回傳
   `face` 區塊（兩眼、兩眉的世界座標與畫面座標，加上她的朝向向量，
   [`OKCharacterMCPGeometry.cpp`](../Source/OpenKoikatsu/OKCharacterMCPGeometry.cpp)）：正面就是站在
   她臉朝的方向，側面是從那裡轉 90 度。焦點用兩顆眼球的中點，不是臉部骨骼。
3. **多數卡的身體骨架沒有 `cf_J_Eye_t_L`。** 讀卡器的眼睛稽核也是，所以它落到「頭骨往上 8 公分、往前
   7 公分」的備援——拿去當相機位置夠用，拿去當遮罩就差了快 2 公分，圓圈會畫在眉毛上。她們實際有的是
   瞳孔骨骼 `cf_J_hitomi_tx_L` 與眼瞼環 `cf_J_Eye01_s_L`，現在依序找 `cf_J_Eye_t_L` →
   `cf_J_hitomi_tx_L` → `cf_J_Eye_tx_L`，都沒有才用備援。
4. **沒量過噪聲底就不知道數字有沒有意義。** 每個數字都是相隔幾秒的兩張圖相減。什麼都不改拍兩張，
   差了 **448 個像素**——比這個功能畫的還多。全部是右下角那個一直在跳的 FPS 讀數。所以 `image_diff`
   又加了 `clip`：只看她的頭那一塊（眼睛中點四周 7 公分），框外的像素根本不看。另外關掉 TAA
   （`r.AntiAliasingMethod 0`），不然每根頭髮的邊緣都在次像素抖動。
   修完之後噪聲底是 **0**，而且腳本**每張卡都拍第三張「什麼都沒改」的圖**寫成 `NOISE` 一行：
   數字旁邊永遠附著它自己的誤差。

遮罩對不對是**用眼睛確認**的，不是信的：`image_diff` 的 `mark` 會把圓圈畫成綠色、圈外變化的像素畫成
紅色、圈內的畫成藍色、裁切框外的壓暗，存成一張圖（`--mark`）。
證據：`Saved/FgMaskTest/C010_on12_front_mark.png`（圓圈落在她的眼睛上）、
`Saved/FgMaskTest/noise_C041.png`（臉上一點紅都沒有，紅的只有右下角的 FPS 數字）。

腳本的 `SAMEASPREV` 會誤報同一個角色的兩張卡：C041 與 C042 都是 `[Makise]Yvonne`，臉一模一樣。
判它是不是真的換卡失敗，用「換個順序再量一次」：先載別人再載它，數字一樣就是真的有換
（C042 在 C041 之後與在 C043 之後都是 front 166.4／side 42.9）。2026-12-01 那一輪 100 次換卡，
真正換不乾淨的 **0 次**。

### 量錯的那兩輪（2026-12-01，留著當反例）

第一輪不凍（`Saved/fg_sweep_unfrozen.txt`、影像 `Saved/FgEyeSweep2/`）、第二輪凍住
（`Saved/fg_sweep.txt`、`Saved/FgEyeSweep3/`），101 張卡各跑一次，兩輪都挑不出值。
**不要拿這兩個檔案的數字挑值**，它們量的不是要問的那件事：指標是全畫面的 `D` 總量，側面角度是絕對的
`yaw -90`，眨眼沒關，噪聲底沒量。那時「`Near` 調小反而透更多」的讀數有 32／101 與 34／101——
物理上不可能，就是這四件事加起來。教訓寫在 [ERROR_LOG](ERROR_LOG.md)：
**先問「我這個數字漲了代表什麼」，再花三小時去量它。**

### 量對之後的答案（2026-12-01 第三輪）：**沒有任何 `Near` 同時滿足兩邊**

`Saved/fg_sweep4.txt`、影像 `Saved/FgEyeSweep4/`。101 張卡，`Near` = 12（基準）／3／2。
這一輪的數字可以用：**噪聲底 100／100 張都是 `in=0 out=0`**（兩張什麼都沒改的圖，一個像素都沒變），
「調小反而透更多」從前兩輪的 32／101、34／101 降到 **1／100**（C003 的側面圈外 258 → 275，
7% 的擺動，不影響結論）。漏掉 1 張：C042 載入時回 `wrong_screen`（讀卡器換卡的另一個缺陷，
已記為待修），它和 C041 是同一個角色。

判準：圈內保住 ≥80%（功能還在）、圈外掉 ≥50%（穿透消失），兩邊都過才算這張卡過。

| `Near` | 功能保住 | 穿透消失 | **兩邊都過** |
|---|---|---|---|
| 3 公分 | 81／100 | 77／100 | **62／100** |
| 2 公分 | 54／100 | 93／100 | **50／100** |

但真正的理由不是「過不了八成」，是**這兩件事在距離上重疊，不是調得準不準的問題**：

| 卡 | `Near`=12 | 3 | 2 | 說明 |
|---|---|---|---|---|
| C005 正面圈外 | 61 | 61 | 61 | 她臉上那片穿透**完全不隨 `Near` 變**，表示它貼在臉上不到 2 公分 |
| nun_angel 正面圈外 | 1309 | 1302 | 1303 | 同上，而同一張卡的圈內從 9733 掉到 4584 |
| C014 正面圈內 | 1303 | 1305 | **0** | 她的前髮離眼睛超過 2 公分，`Near`=2 就整個瞎掉 |
| C094 正面圈內 | 2010 | 2004 | **0** | 同上 |

C005 要擋掉的東西比 C014 要透過的東西**更靠近臉**。只要還是用一個距離門檻，
不管設幾公分都會同時發生「C005 還在穿透」與「C014 看不見」。
**所以沒有值可選，也不要挑一個兩邊都勉強的數字**——`Near` 留在預設 12 公分，
它的作用只是擋掉遠處的東西（例如背景的頭髮或道具），近處要靠下一節的正確解。


## 正確解：讀卡器也該有那張遮擋截圖

`Near` 是用距離去猜「擋在前面的是不是頭髮」。真正能回答這個問題的是 `own`：
**把她去掉前髮的身體，從同一個鏡頭再拍一張深度圖**，眼睛只在「那張圖裡也沒有東西擋著」時才透。
那樣前髮離臉多遠都不影響，長瀏海的卡也不會因為把 `Near` 調小而透不到。

shader **已經支援**（`__OK_ForegroundOcclusion` 是貼圖參數，`__OK_ForegroundOcclusionOn` 是開關），
缺的只是讀卡器這一側沒有人去填。街區／人群場景是這樣做的
（`OKCrowdRuntimeScene.cpp` 1058 行起，`SetupForeground` / `EnsureForegroundCapture`）：

1. 用 `UInstancedSkinnedMeshComponent` 把她的身體**再做一份**，前髮那幾個 slot 換成不寫深度的材質，
   `SetVisibleInSceneCaptureOnly(true)`；
2. 一個 `USceneCaptureComponent2D`，`CaptureSource = SCS_SceneDepth`、`RTF_R32f`、每幀抓；
3. 把那張 render target 寫進她每一個臉部材質的 `__OK_ForegroundOcclusion`，`...On` 設 1。

**讀卡器要做要付的代價**：讀卡器不走人群那條 GPU 路徑（`AKKPreviewActor` 是一堆
procedural／skeletal component，不是 `UInstancedSkinnedMeshComponent` + transform provider），
所以第 1 步不能照抄，等於為讀卡器的部件重做一份「只給截圖看的身體」，
再加每幀一次深度截圖的成本（人群那邊量過約 2.4 ms 的 render thread，而且是整場共用一張）。
讀卡器一次只有一到兩個角色，成本會低一些，但工作量是一個完整的 stage，不是改個數字。

**所以：** 有人嫌某張卡「頭髮離臉遠，眼睛透不出來」時，先看這一節——那不是 bug 冒出來，
是收緊 `Near` 換來的，要根治就是把上面這段做掉，不是再把 `Near` 放大回去。

### 做掉了（2026-12-01）：`ok.ForegroundOcclusion`

讀卡器現在也有那張遮擋截圖，預設開著。做法比上面估的便宜，因為**不需要第 1 步**：

讀卡器的每個部件本來就是各自的 component，所以截圖只要用
`PRM_UseShowOnlyList` **列出她身上不是頭髮的那些部件**就好——不必再複製一份身體，也不必多一次蒙皮。
人群那邊要複製，是因為一個女角整個身體是一個 `UInstancedSkinnedMeshComponent`，沒辦法只列其中幾個 slot。

- [`KKPreviewRuntimeMaterials.inl`](../Plugins/KKUnityBundle/Source/KKUnityBundle/Private/KKPreviewRuntimeMaterials.inl)
  的 `AKKPreviewActor::UpdateForegroundCapture()`：`SCS_SceneDepth`、`RTF_R32f`、`TF_Nearest`、
  每幀抓、`bRenderInMainRenderer`（和人群一樣，不另開一個 scene renderer），
  render target 跟著 viewport 改大小、相機跟著玩家相機走，寫進每個臉部材質的
  `__OK_ForegroundOcclusion` 與 `__OK_ForegroundOcclusionOn`。
- 遮擋名單在 `UpdateForegroundHair()` 分類頭髮時順便收集：**不是頭髮、而且不是外框殼**的 mesh
  component。外框殼要排除，它是她自己的放大複製，會把她自己的眼睛關起來；眼睛、眼線、眉毛是半透明的，
  本來就不寫深度，不會遮到自己。
- `ok.ForegroundOcclusion 0` 回到只靠距離猜的舊行為（反面測試用）。
- **配對播放要另外叫一次**：`AKKPairedPlayback::Start` 會把兩位角色自己的 Tick 關掉
  （[`KKPairedPlayback.cpp`](../Plugins/KKUnityBundle/Source/KKUnityBundle/Private/KKPairedPlayback.cpp)），
  所以它的 `Advance` 裡也要叫 `UpdateForegroundCapture()`，否則截圖會停在擺姿勢那一刻的鏡頭位置——
  而 1 對 1 正是當初看到「眼睛畫在大腿上」的地方。

#### 101 張全掃的結果（2026-12-01，`occ0` = 關、`occ1` = 開）

量法和 `Near` 那三輪同一套（`Tools/foreground_eye_sweep.lua`，正面＋側面各一張，
圈內 `in` 是眼睛該透出來的量、圈外 `out` 是漏到眼眶外的穿透，含兩張同樣的圖當噪聲底）。
C042 是 `wrong_screen`（它開卡後停在別的頁），其餘 100 張：

| | 關 → 開 | |
|---|---|---|
| 正面圈外（穿透） | 4601 → 4564 | −0.8% |
| **側面圈外（穿透）** | **32825 → 25006** | **−24%** |
| 正面圈內（該透的） | 82688 → 81806 | −1.1% |
| 側面圈內 | 122827 → 112712 | −8.2% |

- **穿透變多的只有 3 張**，各 +2～+5 px（C003、C013 側面，C071 正面），是她自己身體邊緣一兩個像素，不是新破洞。
- **43 張的側面穿透下降**，其中 C067 219→7、C006 114→5、C011 179→41、C016 179→37 是整片消失。

圈內掉下 0.8（可能是改壞）的，正面只有 1 張、側面 14 張，逐張看原尺寸圖：

| 卡 | 掉的是什麼 | 判定 |
|---|---|---|
| C093 正面 543→**0** | 她右半張臉被一個白色大配件擋住，舊行為把整隻眼睛畫在**那個配件上面** | 正是要修的 bug |
| C027 側面 254→33 | 眼線弧本來畫在壓過眼睛的髮絲**上方**，現在停在髮絲後 | 對 |
| C016 側面 4100→3247 | 遠端那隻眼本來連臉頰輪廓**外面**都畫，現在只留在頭上 | 對 |
| C089 51→1、C072 67→25、C098 73→54 等 | 絕對量都在百位以下，側面本來就只露一點點 | 不具代表性 |

**另一邊（離臉遠的正面頭髮該透的照樣要透）**：遮擋名單裡**沒有任何頭髮**，
所以頭髮離臉多遠都擋不住眼睛，這是結構上的保證，不是調出來的。
證據是正面總量只掉 1.1%，而且透出來最多的那幾張一個像素都沒少：
C065 10478→10478、C045 4377→4380、C021 4985→4984、nun_angel 9733→9584（0.985）。

**反面測試**：`ok.ForegroundOcclusion 0` 就是舊行為，1 對 1 那個角度
（1 對 1 場景裡的女角、脫衣、插入·正常位、`yaw 80 pitch -5 distance 70 focus [18,-55,18]`；**不是 C001**：1 對 1 不吃讀卡器載入的卡，見 ERROR_LOG 2026-12-02）
關掉時拍得到眉毛／眼線畫在她自己大腿上，開著時沒有，差 2888 px 全集中在大腿那一格
（`Saved/Reports/occ-before-thigh-20261201.png`、`occ-after-thigh-20261201.png`、`occ_hscene_mark.png`）。
守門確實會因為接掉遮擋輸入而 FAIL。



#### 換成最終版 binary 之後的抽查，以及抓到的量法漏洞

101 張是在 `TStrongObjectPtr` 那版 editor binary 上量的；改成 `TWeakObjectPtr`、兩個目標都重建之後，
抽 C001／C016／C065／C093 四張重量，**開啟後的讀數逐位對得上**
（C001 2203 vs 2199、C016 3240 vs 3247、C065 10477 vs 10478、C093 0 vs 0），改法等價。

但其中一張曝露了量法的一個漏洞：**C016 的 `occ0` 側面讀到 `side_out=158055`**，同一張卡上一輪是 179、
開啟後兩輪都是 37。看原尺寸圖才知道那一張拍到的是**還沒轉過去的鏡頭**（畫面上方還停在「正面」），
拿兩個不同構圖去 diff，整個畫面都算成差異。GEOM 與噪聲底都正常，所以噪聲底擋不住這種錯。

回頭查 101 張那一輪有沒有被污染：拿 `occ0`／`occ1` 兩張側面圖的檔案大小當代理
（構圖一樣時只有眼睛那幾百個像素會變），**101 張全部在 2‰ 以內，而那張壞的是 58‰**——那一輪乾淨。

`Tools/foreground_eye_sweep.lua` 已補上守門：`outside` 超過 20000 就在該列印 `STALE_VIEW`
並註明不可採用（101 張裡最大的合法讀數是 4957，差一個數量級）。

#### 第 101 張（C042）的結論：它誰都開不了，不是這一刀的事

掃描裡 C042 一直回 `wrong_screen`，「100／101」不算全過，所以查到底：

- **必定重現**，只載 C041、C042 兩張也一樣，不是偶發。
- `wrong_screen` 是**後果**：開卡失敗 → 前一位角色退場 → 畫面不在編輯模式。
  真正的原因在讀卡器 log 裡：
  `the OK card has 2 unanswered question(s) its open needs:
  okLt override abdata/chara/[makise]yvonne.unity3d; okLt override abdata/chara/yvonne_ae_bra.unity3d`。
- **`seal` 補不起來**：只給基礎庫缺 2 項；帶上原作遊戲 `D:/KoikatuSunshinezz` 那 2 項解決了，
  又露出另外 5 項（`kks.co_top_70.zipmod` 裡找不到 `p_cf_top_norinori00.unity3d`，
  以及 `okLt cat 411 1911`／`420 7428`／`423 700`）。這張卡目前無法完整封裝。
- **和眼睛這條線無關**：它在遮擋改動之前（`Saved/fg_sweep4.txt`）就已經是同樣的失敗，
  開卡在拿到任何畫面之前就掛了。

所以「全部 CrowdAPNG 卡要過」這一關，在能開的 100 張上是全過；C042 是一張壞卡，
要修屬於卡片資料／oklib 那條線（留給別人，不在這一刀裡）。

掃描已補 `LOADWHY`：`LOAD` 失敗時去讀讀卡器 log 印出真正的原因，
反面測試過（載得好的卡、讀不到的 log 都不印）。
