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
相機對準她的臉部骨骼（`cf_J_FaceUp_ty`，退而求其次 `cf_J_FaceBase`），距離 45 cm，拍正面與側面。
截圖用 `screenshot` 的 `target: "viewport"`（固定 1600×1000），不是三視圖的 `views`：`views` 會裁到
角色外框，功能打開多畫出來的像素會把圖**變大**，`image_diff` 就以 `sizes differ` 拒絕（2026-12-01）。

**拍之前要先把她凍住**（`slomo 0`，拍完 `slomo 1`）。每個數字都是相隔幾秒的兩張圖相減，時鐘跑著
她的頭髮和胸口就一直在動，差出來的大半是「她動了」，不是功能畫的。2026-12-01 第一輪沒凍，
101 張裡有 **32 張讀到「`Near` 調小反而透更多」**——物理上不可能，就是這件事。凍住之後同一批卡
三個 `Near` 都單調了，而且第一輪判為「垮掉」的 C000（216→24）其實一點沒垮（215.8／215.8／215.8）。
沒凍的那一輪留在 `Saved/fg_sweep_unfrozen.txt` 當反例，**不要拿它的數字挑值**。

腳本的 `SAMEASPREV` 會誤報同一個角色的兩張卡：C041 與 C042 都是 `[Makise]Yvonne`，臉一模一樣。
判它是不是真的換卡失敗，用「換個順序再量一次」：先載別人再載它，數字一樣就是真的有換
（C042 在 C041 之後與在 C043 之後都是 front 166.4／side 42.9）。2026-12-01 那一輪 100 次換卡，
真正換不乾淨的 **0 次**。

> `D = image_diff(ok.ForegroundThrough 0, ok.ForegroundThrough 0.5)`

`Through 0` 把頭髮那一項整個關掉，而且**和 `Near` 無關**，所以每張卡只拍一次。
`D` 就是「透過頭髮」這個功能自己畫出來的那些像素，不含別的。兩個方向：

| 視角 | 代表什麼 | 收緊 `Near` 時希望看到 |
|---|---|---|
| 正面 | 該透的：前髮蓋在眼睛上 | `front_tile` **不能垮**，垮了表示長瀏海的卡被自己的頭髮遮成瞎的 |
| 側面 | 畫過頭的：一綹頭髮躺在鼻梁上 | `side_tile` **要掉下來** |

兩邊都滿足的值才算答案。兩邊找不到同時滿足的值，就表示這個參數真的分不開，要走下一節的正確解——
不要挑一個兩邊都勉強的數字。

### 量到的結果：這個量法**不成立**，不要照它挑值（2026-12-01）

101 張卡跑了兩輪（不凍 `Saved/fg_sweep_unfrozen.txt`、凍住 `Saved/fg_sweep.txt`，
影像 `Saved/FgEyeSweep2/`、`Saved/FgEyeSweep3/`）。兩輪都挑不出值，**而且問題出在量法本身**，
不是「這個參數分不開」。先把量法修對，再談 `Near` 要設多少。

三件事各自都足以讓數字作廢：

1. **讀數不單調。** `Near` 調小只可能透得更少。凍住之前 101 張裡有 32 張讀到「`Near` 小反而透更多」，
   凍住之後還有 34 張（`foreground_eye_pick.lua` 會印這行 `noise check`）。
2. **她會眨眼，`slomo 0` 擋不住。** C010 在 `near=12` 那張是閉著眼拍的，`3`／`2` 是睜的，
   於是它被算成「240→105 垮掉」。臉部時鐘是獨立的
   （`AKKPreviewActor::SetAutomaticBlink`，讀卡器 UI 的 `reader.face.auto_blink`），
   要量就得先把它關掉——目前沒有主控台指令或 MCP 入口可以關，這是要補的東西。
3. **側面那張根本沒照到臉。** `yaw -90` 是絕對角度，她面朝哪邊不固定，
   抽查 12 張有一大半拍到的是後腦和耳朵（`Saved/fg_side_0.png`）。那些「側面差值」
   量的是頭髮對頭髮，與鼻梁上的穿透無關。

**而且就算修好前兩項，這個指標問的問題也是錯的。**
`D = image_diff(Through 0, Through 0.5)` 數的是「這個功能畫了多少像素」，不是「畫錯了多少」。
從側面看，眼睛透過自己的頭髮顯出來**本來就是這個功能要做的事**，所以「側面差值要掉下來」
這個條件會把功能正常運作也判成壞的。難怪 101 張裡只有 21～30 張「兩邊都過」。

#### 要量對，得這樣量

畫錯的定義是明確的：**功能畫在離她眼睛很遠的地方**（鼻梁、臉頰、擋在前面的大腿）。
所以要的不是全畫面像素數，是**遮罩內／外**：

- 用 `measure` 拿兩顆眼球的骨骼座標，相機參數是腳本自己設的，把它們投影到畫面上；
- `D` 落在眼／眉範圍內 → 功能正常；落在範圍外 → 穿透。只數範圍外的那些。
- 眨眼要先關掉（見上面第 2 點，需要補一個 `ok.Reader.AutoBlink` 之類的開關）。
- 側面要用**相對她臉朝向**的角度，不是絕對 `yaw -90`。

在這之前，`Near` 要設多少**沒有量出來的答案**，不要從上面兩個檔案裡挑一個數字。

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
