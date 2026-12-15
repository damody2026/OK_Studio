# 一對一場景 120 FPS 計畫

2026-11-08 的靜態研究：只讀程式碼與既有紀錄，沒有編譯，也沒有新量測。下面的 ms 估值都是推測，要用 trace 證實後才算數。

目標：實玩解析度 1920×1080，每幀 8.33 ms。開始條件：C 組街區攻略完成後（使用者 2026-11-07）。

## 現況

| 來源 | 條件 | 結果 |
|---|---|---|
| `H_SCENE_ADDITIONS_PLAN.md:420` | 11-05 安靜機器，`Int1105E`，1280×720 | 43～50 FPS；遊戲執行緒 19～25 ms，render 3～5 ms，GPU 2～3 ms |
| `INTERACTION_ALL_CONTROLS_120FPS_PLAN.md:115` | 10-07 展示場景乾播放，1600×1000 | 5.8 ms |
| `EGalWardrobe3` 測試截圖 | 11-07，雷電將軍，未插入，機器未確認安靜 | 62～75 FPS |

結論：瓶頸在遊戲執行緒，不是 GPU。從 5.8 ms 到 19～25 ms 的差距沒有文件解釋，這是第一個要查的。街區的遊戲執行緒優化幫不到一對一，因為街區 Tick 在 `TickPrivate` 就返回。

每幀順序：`SyncAsync` 等上一幀 → 顯示 → `ReadPairSessions`（肚子、衣物、讀 Rust）→ 這些全跑完才啟動下一幀解算。所以解算和主執行緒的工作沒有重疊。

## 嫌疑（依估計影響排序）

| # | 問題 | 位置 | 估值 | 改法 |
|---|---|---|---|---|
| 1 | `IsOpen()` 的 `Handle != nullptr` 會走轉型運算子並等解算，每幀至少兩次，抵銷背景解算（已看程式確認） | `KKRustExtract.h:173`、`OKHScene.cpp:1889`、`OKInteractionMode.cpp:453` | 2～6 ms | 改用 `Handle.Raw` |
| 2 | 解算太晚啟動，worker 在顯示和讀取時閒置 | `KKPairedPlayback.cpp:74→112` | 2～5 ms | sync 後先 snapshot，立刻啟動解算 |
| 3 | 遺留 DIAG 寫檔與統計，在衣物路徑上（已看程式確認） | `belly_bulge/cover.rs:415-422`、`56-65`、`215` | 未知 | 移除（本來就要移除） |
| 4 | 每幀在遊戲執行緒重建 morph set，本體和外框各壓一次 | `KKPreviewActor.cpp:10177`、`10201-10216` | 1～4 ms | 壓縮移到 worker，本體和外框共用 |
| 5 | 全狀態保留後，隱藏部件仍在解算、蒙皮、更新 pose | `session.rs:2279-2310`、`KKPreviewActor.cpp:7944`、`8021`、`8322` | 1～4 ms | 隱藏時跳過，重新顯示時 settle |
| 6 | `ReadPairSessions` 的同步 Rust 讀取，`skin_check` 全掃 | `belly_bulge.rs:486`、`536-547` | 1～3 ms | 不送用不到的點，降頻，空間索引 |
| 7 | ToonShadow 每人每幀 capture，1024² RGBA32f | `KKPairedPlayback.cpp:139`、`KKPreviewActor.cpp:7604` | CPU 0.5～2 ms | 隔幀交錯、R32F；遊戲執行緒降下來後才是下一關 |
| 8 | `RefreshSkinnedDisplay` 主迴圈 | `KKPreviewActor.cpp:7902`、`10992`、`KKSkeletalBuilder.cpp:1021` | 1～2 ms | 批次取 pose，移除環境變數查詢 |
| 9 | `wrap_solve` 5～9 ms，單 worker，120 FPS 時會趕不上 | `belly_bulge.rs:745` | 影響更新率 | 只算影響範圍，重用 buffer |
| 10 | 每幀 UMG 文字，`DevLine` 22 參數 | `OKHScene.cpp:1462-1478` | 0.2～1 ms | 值變才更新，降到 5 Hz |

還沒量的成本：`TickPrivate` 每幀把街上角色移到地底（`OKStreetSocialContacts.inl:474`）；水槍濕面累積後 `OK_PaintTick` 曾到 50 ms。

## 順序

1. 不改程式，用現有 `EGalWardrobe5` 量基準：佔名額，1080p，走正常流程進場，固定一個姿勢，分未插入、抽插、加快三段。控制埠 `/fps` 每秒取樣 `game_ms`、`render_ms`、`gpu_ms`。
2. 第一批小改一起編：第 1、3 項，加上 `ReadPairSessions`、`UOKHScenePanel::NativeTick`、`SetPartWrapDeltas` 的 trace scope。這三處現在沒有 scope。
3. 錄 trace（`-Trace default,cpu,gpu,frame`，`-GameArgs "-OKNativeTrace"`），用 Insights 匯出，重排嫌疑。第 1 項改完後排序可能會變。
4. 依 trace 做第 2、4、5 項。第 2 項影響最大也最危險，要確認讀到的是同一幀的資料。
5. 遊戲執行緒進 8 ms 後再看 render 和 GPU：ToonShadow、外框。

## 進度（2026-11-08）

量法：1920×1080，雷電將軍，背面騎乘位，鎖定，鏡頭固定；閒置、抽插（速度 1）、加快（速度 3）各取 8 秒 `/fps`，ABA 交替，機器上只有一個 Unreal。腳本在 scratchpad（`perf_measure.lua`、`run_perf.sh`）。

| 版本 | 改動 | 閒置 | 抽插 | 加快 |
|---|---|---|---|---|
| EGalWardrobe5 | 基準 | 83.7 | 73.7 | 74.8 |
| EGalPerf1 | `IsOpen` 用 raw、移除 DIAG、補 trace scope | 83.3 | 73.6 | 76.5（無差別） |
| EGalPerf2 | 解算進行中，H 面板的 tick 延到下一幀 `OnSessionsIdle` | 89.2 | 77.4 | 81.5 |
| EGalPerf3／4 | 隱藏部件（全狀態保留的另一狀態、脫掉的）不解算、不蒙皮 | 110.2 | 94.8 | 88.4 |

trace 的結論，和靜態研究的排序不同：

- 第 1 項（`IsOpen`）量不到差別。真正的等待在 H 面板的 tick：它在 Slate tick 讀寫 session，第一次呼叫就等背景解算，每幀 3.5 ms。改成解算進行中時延到配對下一幀的空閒點（解算啟動前）執行。
- 配對解算約 8 ms，其中 7 ms 在等動態骨（配件與衣物鏈）。全狀態保留後衣物部件約多一倍，隱藏的也在解算和蒙皮。現在 Rust 依 `ok_session_set_parts_hidden` 跳過隱藏部件，重新顯示時重設那條鏈並要求一幀解算（暫停中也會）。
- 水槍 `OK_PaintTick` 每幀約 3 ms，只在射精後有液體時才有，不是閒置成本。

剩下（Perf3 trace，抽插中 10.5 ms／幀）：解算 5.6 ms（動態骨等待 4.3），解算啟動前串行的顯示 2.3 ms、`ReadPairSessions` 1.6 ms、場景 tick 0.7 ms，主執行緒仍等解算 3.1 ms。下一步：縮短解算前的串行段（第 2 項，要先把 `ReadPairSessions` 讀的骨頭改成讀 session），或縮短動態骨。

### 第二輪（2026-11-08 下午）

細分後，解算啟動前的串行段：顯示 2.3 ms、`ReadPairSessions` 1.5 ms（包覆 0.51、背部裁切 0.46、凸起 0.25、皮膚檢查 0.22，平均分散）、場景 tick 0.7 ms。解算裡女角最長：衣物物理 1.37 ms，配件 2.47 ms，其中衣服推出肚子／胸部（`CoverPush`）每件最多約 1 ms、`CoverField` 每角色 0.3 ms。

不等解算（`ok.Anim.PairNoWait`，使用者 2026-11-08 提議，像 render thread 那樣）：解算沒做完的 tick 保留姿勢，時間補給下一次解算。`/fps` 加了 `pair_frames`，量角色姿勢真正的更新率：

| EGalPerf9 | 畫面 FPS（閒置／抽插／加快） | 角色姿勢 Hz |
|---|---|---|
| 不等（3） | 256 / 210 / 131 | 88 / 76 / 73 |
| 每幀等（0） | 110 / 96 / 86 | 110 / 99 / 89 |

畫面幀率上去，角色反而變慢：主執行緒多畫一倍多的幀，和解算搶 CPU，而且做完的解算要等下一個 tick 才接走。衣服推出改成件內平行、密集索引，在每幀等的模式下量不出差別（Perf7 109／95／92）。

### 第三輪（2026-11-08 傍晚，協調者轉達恢復）

`PairNoWait` 加畫面上限 120：畫面 117～120，角色只剩 60 Hz（解算鏈放不進一幀，變成每兩幀一次）。預設改回 0，程式保留。

| 版本 | 改動 | 閒置 | 抽插 | 加快（姿勢 Hz） |
|---|---|---|---|---|
| EGalPerf9（每幀等） | 基準 | 110 | 99 | 89 |
| EGalPerf10 | `CoverField` 和衣物物理同時建（`rayon::join`，骨架先取快照） | 115 | 102 | 96 |
| EGalPerf11 | 配對顯示時串流生成門檻降到 4096 頂點（`GKKStreamParallelMinVertices`，只在 `ShowFrame` 內） | 130 | 114 | 100 |
| EGalPerf12 | `back_exit` 整身蒙皮快取（同一姿勢只算一次）、平行蒙皮與三角形測試 | 130 | 116 | 110 |
| EGalPerf13 | `past` 凸起頂點清單快取＋平行；皮膚檢查改網格 k 近鄰（測試確認與線性掃描完全相同） | 130 | 115 | 104（雜訊內） |

Perf11 trace（抽插）：每換一次姿勢 8.85 ms＝解算 4.87（取樣 0.64、接觸 0.66、動態骨 3.5：女角身體 0.3 → 衣物鏈 1.4 → 配件 1.45）＋串行段 3.7（顯示 1.47、讀取 1.56、場景 tick 0.65）。主執行緒其餘 2.8 ms 和解算重疊。

加快階段（射精後有液體）變成主執行緒瓶頸：水槍每幀 4.8 ms（`OK_PaintMaskTransport` 1.7 ms 單執行緒、表面頂點已平行），解算只等 0.5 ms。

剩下要到穩定 120 的路，都是結構性的：

1. 顯示和下一次解算重疊：解算結束時在 worker 上發布顯示要讀的資料（骨架矩陣、私有部件串流），`ShowFrame` 讀發布的那份；`ReadPairSessions` 的 `HBone` 改讀 session。串行段可省 1.5 ms。
2. 水槍遮罩傳輸移到背景（它的累加刻意串行，要整段搬，不是拆）。
3. 小項：包覆的 C++ 陣列轉換（約 0.5 ms 未細分）、場景 tick 0.4～0.65 ms。

衣物鏈（1.4 ms）依 Unity 順序串行處理重疊的鏈，不平行化；全狀態保留沒有讓它變多（每個 prefab 一份）。

### 水槍遮罩傳輸移到背景（EGalPerf14）

`ok.Paint.AsyncTransport`（預設 1）：每個表面步驟的遮罩傳輸延到 tick 畫完上色後，在 worker 上跑到下一個 tick 開頭（或任何公開呼叫）為止；滴落改用上一步的傳輸結果。量測腳本加了第四段「射精後」8 秒。

| 版本 | 閒置 | 抽插 | 加快 | 射精後（姿勢 Hz） |
|---|---|---|---|---|
| EGalPerf13（A 兩次） | 130 | 110～118 | 102～103 | 92～100 |
| EGalPerf14 | 131 | 119 | 107～109 | 104～105 |

trace（射精後）：傳輸已全部在背景（主執行緒只等 0.15 ms）。主執行緒每幀 10.3 ms，仍是瓶頸：配對 4.1（顯示 2.2、讀取 0.9、場景 tick 0.43）、水槍上色 3.0（她的身體是骨架網格，上色走 CPU 蒙皮：`PaintCoatingVertices`、atlas 填塊 0.9、擷取幾何 0.6、貼圖上傳 0.55）、Slate 0.9、街區 0.4。要再降，水槍上色得走 GPU（現有 GPU 上色只支援 `UKKAffineProceduralMeshComponent` 來源）。

### 水槍 atlas 填塊與上傳平行（EGalPerf15）

atlas 填塊兩塊以上就分到執行緒池（以前 32 塊以下單執行緒），上傳先排好每塊位置再平行複製每一列（以前主執行緒逐列複製，尖峰 2.7 ms）。同一場 ABA：

| 版本 | 閒置 | 抽插 | 加快 | 射精後（姿勢 Hz） |
|---|---|---|---|---|
| EGalPerf14 | 128 | 116 | 109 | 102 |
| EGalPerf15 | 134 | 123 | 117 | 112 |
| EGalPerf14 | 132 | 119 | 109 | 103 |

trace（EGalPerf15 射精後，主執行緒 10.0 ms／幀）：配對 4.3（雙角色顯示 2.1、等求解 0.95、讀取 0.9 其中包覆 0.55、場景 tick 0.43）、水槍 2.6（上色 0.9、atlas 填塊 0.73、擷取幾何 0.63、上傳 0.38）、Slate 0.3。求解約 5.1 ms（配件 1.2×2、衣服貼皮推開 0.48×4、衣物物理 0.94×2）。

試過無效：衣服貼皮推開（`pushes_from`）的環狀擴散與翻面檢查改平行（EGalPerf16，ABA 在雜訊內），已還原。

試過無效（二）：衣服貼皮推開另建只含靜止皮膚的格子（EGalPerf17，結果逐位元相同，ABA 在雜訊內），已還原。

抽插 trace（EGalPerf15，主執行緒 8.58 ms／幀）：等求解 2.1 ms，所以抽插卡在求解鏈「顯示 1.47 → 讀取 1.15 → 場景 tick 0.73 → 求解 4.9」。求解關鍵路徑：取樣 0.63 → 接觸 0.6 → 身體 0.28 → 衣物物理 1.41（依 Unity 順序串行）→ 她的配件 1.86（尾巴是衣服貼皮推開 0.7～1.1）。顯示裡能移出鏈的只有配件串流的生成與上傳（0.52 ms），它直接讀 Rust 的頂點記憶體，下一次求解會換掉那塊；身體姿勢套用（0.3 ms）不能移，H 場景的 `HBone` 讀的是元件骨頭。

剩下的路是結構性的：顯示讀求解結束時發布的快照、與下一次求解重疊（拿掉 0.95 ms 等待，主要幫抽插／加快），以及水槍上色改走 GPU（骨架網格目前走 CPU 蒙皮）。

### 顯示拆兩段，配件串流和下一次求解重疊（EGalPerf18）

`ok.Anim.PairSplitDisplay`（預設 1）：`RefreshRuntimeAccessories` 拆成 `PrepareRuntimeAccessories`（遊戲執行緒讀 session，配件頂點的指標改指向我們自己的副本：大部件本來就有逐位元快照 `RuntimeSourceGeometry`，其他部件另外複製到 `RuntimeDeferredGeometry`）和 `FinishRuntimeAccessories`（轉換、生成、上傳，只讀副本）。配對的 `Advance` 在顯示時只做前半段，後半段在下一次求解啟動後才做（`FinishDeferredStreams`，任何離開 `Advance` 的路徑都會做完），和求解並行。畫面仍是同一幀：串流在這個遊戲幀內、畫面送出前就生成好。

肚子變形（`ReadPairSessions`、`ReadBulge`、衣服覆蓋）照使用者要求不移到求解之後，仍和顯示同一幀讀 session（使用者 2026-11-08：不要因為雙緩衝讓肚子變形慢一幀，怕陰莖穿模）。

安靜機器（c-conquest 暫停，只有一個 Unreal），同一執行檔切換開關，姿勢 Hz（閒置／抽插／加快／射精後），每段確認狀態（WLoop、OLoop、OUT_A）：

| ok.Anim.PairSplitDisplay | 閒置 | 抽插 | 加快 | 射精後 |
|---|---|---|---|---|
| 0 | 124 | 116 | 114 | 100 |
| 1 | 138 | 127 | 128 | 102 |
| 0 | 127 | 118 | 118 | 99 |

射精後 trace（EGalPerf18，主執行緒 9.9 ms／幀）：配對 3.6（等求解只剩 0.18，延後的串流 0.81 在求解期間跑），水槍 3.5（上色 1.5、等遮罩傳輸 0.6、步進 0.5、atlas 上傳 0.36），Slate 1.75，H 讀取 1.1（包覆 0.57、皮膚檢查 0.38、凸起 0.13），場景 tick 0.45。射精後已不等求解，瓶頸是主執行緒本身。

量測腳本注意：整合後姿勢名稱後面多了「　New」，第一次按「插入」只出「沒戴套插入」的提示，要按到狀態離開 Idle；每段量完要記狀態，不然量到的是沒插入的閒置。

### 衣服覆蓋檢查平行與兩個無效嘗試（EGalPerf19～22）

`BellyWrapTake` 主執行緒 0.56 ms 幾乎都在 `keep_cover`：每件會包覆的衣服各算一份蒙皮 palette 再抽樣碰她被推的皮膚。改成各件衣服用 rayon 平行（`COVER` 鎖先放掉），trace 0.56 → 0.39 ms。安靜機器 ABA（姿勢 Hz，抽插／加快）：EGalPerf18 129/129、128/127，EGalPerf20 133/132、136/134、131/131。

試過無效，已還原：

- 水槍遮罩傳輸任務改高優先度、各表面 `ParallelFor`（EGalPerf19、21）：射精後 ABA 在雜訊內（每次液體量不同，射精後一段在 92～120 Hz 間跳）。trace 看出原因：她身體那一個表面的傳輸一次就 10 ms 以上，比一幀長，每次表面步進（約每秒 13 次）下一幀開頭都要等，平行化分不開單一表面。
- H 面板文字值沒變不 `SetText`、`DevLine` 降到 5 Hz（EGalPerf19）：Slate 每幀 0.83～0.87 ms 不變。

EGalPerf21 射精後 trace（主執行緒 10.05 ms／幀）：水槍 3.6（上色 1.4、等傳輸 0.82、步進 0.57）、配對 3.5（顯示 1.2、延後串流 0.83、讀取 0.97）、Slate 1.7。抽插與加快已穩定在 120 以上；射精後要到 120，水槍傳輸得跨幀（畫面先用上一步的遮罩、只在下一次表面步進前才等），或上色走 GPU。


### 大學城（新地圖）的一對一（2026-11-13）

一對一移到大學城後，在 1920×1080、安靜的機器上量，ABA 交替（EGalVerify195 ↔ EGalPerfCity1），結果如下：

| 版 | 閒置 | 抽插 | 加快 | 射精後 |
|---|---|---|---|---|
| EGalVerify195（改動前） | 165／166 | 146／150 | 136／137 | 133／136 |
| EGalPerfCity1（改動後） | 168／165 | 141／153 | 135／139 | 133／134 |

四段都在 120 以上，game 6～7.5 ms，GPU 約 3.3 ms，瓶頸仍是主執行緒。同一時段第一次量到抽插 125、射精後 113，那次是 c-street-city 剛還 slot、機器還沒完全安靜，不算數。

trace（-statnamedevents）裡大學城才有的開銷約 0.8 ms／幀：
- 隱藏的平面反射約 640 個仍在 tick，約 0.2 ms。
- 街區 Tick 0.4 ms：TickAutoFriendship 0.15、TickRestroom 0.09、TickCampusProximity 0.065。
- OKCrowdController 加 CityEnvironmentController 約 0.12 ms。

EGalPerfCity1 的改動：
- 平面反射隱藏時一併關掉 tick。
- 自動成為朋友改為每 0.1 秒問一個人。
- 廁所與校園樓梯／辦公室判斷只在男主角移動後才重算。

trace 估計省約 0.4 ms，但 ABA 的差距落在雜訊（±3 FPS）內。剩下的大項仍是配對解算鏈：等 worker 1.0 ms、顯示 1.8 ms、讀取 1.0 ms。

大學城第二輪（2026-11-13，EGalPerfCity1 ↔ EGalPerfCity3 ABA，獨佔整台機器）：

| 版 | 閒置 | 抽插 | 加快 | 射精後 |
|---|---|---|---|---|
| EGalPerfCity1 | 166／172 | 156／151 | 140／141 | 137／136 |
| EGalPerfCity3 | 188／180 | 148／158 | 146／140 | 133／142 |

trace（-statnamedevents，抽插）：
- 整幀 7.11 → 6.71 ms。
- keep_cover：衣服碰到她被推的皮膚後，同一批先留在 CPU 路線 8 幀再重驗；沒碰到仍每幀查。OK_HWrapTake 0.31 → 0.08 ms。
- 街區 Tick 0.39 → 0.09 ms（EGalPerfCity1 的節流）。
- skin_now 平行化反而變慢：OK_HSkinCheck 0.23 → 0.28 ms，因為解算正佔著 worker pool。已撤回。

主執行緒省下的時間全變成等解算：KK_PairOKWait 0.65 → 1.40 ms。關鍵路徑已經是背景的配對解算本身，下一步要縮短解算，或讓顯示與下一次解算重疊。

native trace（EGalPerfCity4，-OKNativeTrace -statnamedevents，抽插）：
- 背景解算 KK_NativeFrameWait 每幀 4.47 ms（牆鐘）：等動態骨 2.52、等取樣 0.92、接觸 0.76、驗證 0.18。
- 動態骨內各 rayon 執行緒的加總：衣服貼皮推開 CoverPush 2.64（PushAt 1.21、PushRings 0.50）、配件 2.55、衣物物理 0.75、身體物理 0.50。這些早已平行；PushAt 每頂點看格子，不改結果就沒有便宜的空間。之前「只看上一幀推過的附近」的近似算法，使用者否決過（推得慢）。
- 每幀 ≈ 顯示加讀取（序列約 2.4 ms）+ 解算 4.5 ms ≈ 6.9 ms，所以抽插的上限約 145～155 FPS，和實測一致。

要再往上，只剩兩條結構性的路：顯示改讀解算結束時發布的快照，與下一次解算重疊（省掉序列的 2.4 ms）；或縮短解算本身（衣服貼皮推開、配件）。

顯示與下一次解算重疊，第一步（ok.Anim.PairLateDisplay，2026-11-13 預設開）：
- 兩個角色照舊在解算空檔裡，從同一份解算結果讀完 session，包括大腿晃動的資料。寫回 session 的動作（視線、頭部注視、IK、陰莖大小、衣服包覆）也都留在這段時間內。
- 下一次解算啟動後，才做兩件不讀 session 的 UE 工作：臉部零件跟上身體骨架（SyncMouthPose）、大腿晃動的 morph 上傳（KK_LateDisplay 約 0.4 ms）。顯示的仍是剛解完的那一幀。
- 身體骨架不能延後：H 場景的 HBone 讀的是 BodySkel 的骨頭。
- ABA（EGalPerfCity5，同一個執行檔，開關 0/1 交替，獨佔整台機器）：

| 開關 | 閒置 | 抽插 | 加快 | 射精後 |
|---|---|---|---|---|
| 0 | 154／171 | 156／131 | 136／141 | 134／130 |
| 1 | 171／171 | 166／147 | 148／141 | 140／129 |

開關 1 時正面看她頭頸接合、加快時大腿和衣服都正常（Saved/StreetSocial/Play-20261113T144711/control_shots/）。
## 量測規則（來自街區經驗）

- 正式數字一律無 trace、編譯行程 0、只有一個 Unreal；trace 只用來定位。
- A/B 用同一場交替切換，或 ABA 且基準漂移 ≤10%。
- 量多個姿勢和鏡頭方向，用實玩解析度；720p 的數字不算。
- 不把跨執行緒的 CPU 合計加成幀時間。
- 先拆到最細的區段再改。世界矩陣、骨架簽章那次猜錯過。
- 測試用成年角色（雷電將軍、貞德、貞德·Alter）。

## 不要重走

百人矩陣路線（平行 bone packing、GPU matrix gather、exact pose 重用、`RHICmd` 批次、16 workers）都沒有收益。一對一候選裡 `GeometryJobs`、`CoatingParallel`、`WorldReuse`、`AssignedWorldFrame`、`SharedBodyIndex`、`FrozenTransform` 也試過無效。60 Hz pose bank 不能代替雙人即時解算。`ParallelFor` 不加 `BackgroundPriority` 曾凍結主執行緒。多一個 scene renderer 就有固定成本。

### 最重女角全穿（2026-11-13 晚，蘭＝第 9 位，正常位）

- City10（5b8a7a96f）：配件／衣服的平行派工照上一幀耗時由大到小排。效果在雜訊內。
- City11（1b3b99986）：包覆的翻面修正只重驗變動的三角形，跟隨表改成密集陣列並平行。結果不變，FPS 也在雜訊內。
- 單執行緒剖析（OK_NATIVE_WORKERS=1、RAYON_NUM_THREADS=1、OKAnim.Profile），每幀工作：
  - 包覆 9.8 ms：格子推開 3.3、翻面 1.8、外圈 1.3、抬起 clear 1.3、抬起 rise 0.9、跟隨 0.6
  - 衣服蒙皮約 3.9 ms
  - 8 執行緒時配件 pass 牆鐘約 6 ms，平行效率只有約 40%。
- 上限診斷（City11）：

  | 條件 | loop FPS |
  |---|---|
  | 全穿 | 約 80 |
  | 全穿，關掉包覆（`ok.HScene.ClothCover 0`） | 104 |
  | 裸體 | 145 |

  就算包覆完全不做，全穿也到不了 120。差的部分是 CPU 蒙皮的衣服本身：約 32 件衣服的 CPU 蒙皮、主執行緒上傳頂點（KK_SourceRanges 約 1.8 ms），以及 render 從 4.6 ms 增加到 6.4 ms。
- 要讓全穿到 120，只剩結構性的路：
  - 衣服回到 GPU 蒙皮，包覆的推開改成 GPU 上的位移（compute，或每幀上傳的稀疏位移），不再整件從 CPU 上傳；
  - 或把包覆算進下一次解算（晚一幀顯示，像 WrapAsync）。

  兩條都要先由使用者決定。

- 晚一幀顯示（使用者選的，c675cad99，已撤回）：
  - 做法：衣服先套用上一幀算好的推開，這幀的推開丟到 native pool 背景算。
  - 結果：蘭全穿 loop 74～76 FPS，沒有比當幀算快；同一個執行檔關掉晚一幀還有 85。
  - 原因：背景工作和下一次解算搶同一個 8 執行緒的 pool，沒有離開最長路徑。
  - 剩下的路：衣服回 GPU 蒙皮，推開改成 GPU 位移。
### 分流與上限（2026-11-14）

- 9a1f1def9：`ok.HScene.ClothCoverSplit` 也分開大腿晃動的衣服（預設 0）。衣服跟隨皮膚的對照表包含她全身的皮膚，原本只要衣服貼著身體就被當成碰到晃動。改成只看晃動區域後，蘭的 CPU 衣服從 25 件降到 20 件。FPS 只有 after 78→81，其他階段不變；剩下 20 件確實在推開或晃動範圍內。
- 診斷指令 `ok.PrivateGpuGates`：列出每個部件走 GPU 或 CPU 的原因。
- 上限（EGalSplit4，蘭全穿，`ok.HScene.ClothCover 0` 加 `ok.ThighJiggle 0`，衣服全走 GPU）：idle 132～145、loop 132～134、fast 124～136、after 127～147 FPS。所以只要推開和晃動不把衣服留在 CPU，全穿就能過 120。
- 蘭全脫（EGalOcc5）：idle 164～172、loop 154～156、fast 146～158、after 145～153 FPS，正常。
- 還沒做（使用者 2026-11-14：做不到就算了）：推開與晃動改成 GPU 上的位移。Rust 照舊在背景算蒙皮與位移，但只輸出有動到的頂點；`RuntimeDeform.usf` 在 PostTransform 之後、轉 UE 座標之前加上每頂點位移；`OKEvaluatePrivateGpuPosition` 也加同一份位移。CPU 路徑上這兩者都只改位置、不改法線，所以結果可以和 CPU 相同。
### 衣服推開與晃動上 GPU（2026-11-14，使用者：「把 lan 的衣服物理全部都用 gpu 算，優化到 120fps」）

量測：EGal1114c，蘭全穿，正常位。

| 設定 | loop FPS | 配對解算 |
|---|---|---|
| 預設 | 77 | 9.1 ms |
| 推開關掉 | 106 | 5.8 ms |
| 晃動關掉 | 84 | 8.3 ms |
| 兩個都關 | 146 | 4.0 ms |

`OKAnim.Profile`：推開本身在解算執行緒上佔約 3.3 ms，`cover.garments` 各執行緒合計 9.2 ms/幀。
- push_at 3.1 ms
- flip 1.6 ms
- rings 1.2 ms
- lift_clear 1.0 ms
- follows 1.0 ms
- lift_rise 0.7 ms

CPU 蒙皮加晃動跟隨約 1.8 ms。每幀大約是解算時間再加 3 ms 顯示。

結論：只把上傳搬到 GPU（Rust 照樣在 CPU 蒙皮和推開，只把位移交給 GPU 加）最多到約 83 FPS。這部分已寫好：`ok.ClothGpu`、Rust `cloth_gpu.rs`、`RuntimeDeform.usf` 的 `Displacements`。要到 120，推開演算法本身也要在 GPU 上算，同一套算法、不用近似：

1. 每幀的皮膚場在 CPU 建一次（`CoverField::from_still`，已和衣服鏈平行），上傳後所有衣服共用：
   - skin (p0, p, n)
   - grid（展平成 CSR）
   - follow
   - Lift 的 way／side／skin／belly／grid
   - 大腿晃動的 moves
2. 每件衣服的固定資料在 CPU 算一次，上傳一次：
   - 鄰接表（CSR）、三角形
   - follows 的四近鄰對照（`map_to_skin`）
   - 晃動的四近鄰對照（`map_for`）
   - 兩張對照都在第一次看到這件衣服時，用 CPU 蒙皮的位置建。
3. 每件衣服每幀的 GPU pass：
   1. 蒙皮到 native 空間（PostTransform 之後）。
   2. follows：用對照表從 follow 加總。
   3. Lift：
      - rise 每頂點平行算。
      - clear 依三角形順序逐一累加，每個三角形讀到前面改過的 rise，所以在 GPU 上也要單執行緒依序做，只處理落在 Lift 範圍內的三角形。
      - rings 六輪：原本就用上一輪的快照，等於 Jacobi，可以平行。
   4. push_at 每頂點平行。
   5. rings 六輪（同樣 Jacobi）。
   6. flip 六輪：每輪平行檢查三角形，每個頂點乘上 0.5 的翻面三角形數次方。CPU 原本對同一頂點每個翻面三角形各減半一次，乘 2 的冪在浮點數上是精確的。
   7. 晃動跟隨：用對照表加總。
   8. 加到位置上，再轉 UE 座標並打包（現有的 DeformPacked）。
4. 開關 `ok.ClothGpu 2`（預設 0）：1 是只把上傳搬到 GPU，2 是推開也在 GPU 上算。逐段比對 CPU 路徑的頂點，再截圖比對外觀與貼合。

#### 實作與量測（2026-11-14 上午）

- `ok.ClothGpu 2` 已接上：
  - Rust 每幀把皮膚場整理成一塊 `uint32`，依修訂版號給出每件衣服的固定資料（`cloth_gpu.rs`、`cover.rs gpu_field/gpu_garment`）。
  - C++ 每個 actor 每幀讀一次皮膚場，衣服固定資料依版號快取。
  - `ClothCover.usf` 照上面的步驟計算，結果交給 `RuntimeDeform.usf` 加上去。
- 截圖（正常位，兩個角度，`ok.ClothGpu 0/1/2/0`）：
  - 模式 1、2 的外觀與貼合相同。
  - 和模式 0 只差膝上一個花紋貼片的深淺：模式 1 本來就這樣，屬於 GPU 顯示路線，不是推開造成的。
- 每件衣服的多個 section 原本各算一次，改成第一個 section 算完，其餘沿用；GPU view 每件衣服只建一次。
- 量測：

| 設定 | loop FPS | game | render | GPU | 配對推進 |
|---|---|---|---|---|---|
| 0（預設） | 78 | 12.8 | 6.7 | 4.2 | 9.1 ms |
| 1 | 79 | 13.0 | 7.4 | 4.4 | 9.2 ms |
| 2 | 71～73 | 7.0 | 15～16 | 6.8～8.4 | 4.9 ms |
| 2，跳過 clear（只診斷，結果不對） | 101 | 10.1 | 7.9 | 6.9 | — |

- Insights trace：模式 2 每幀多出約 10 ms GPU 時間（`FXSystemPreRender` 範圍內），來源是 clear 的單執行緒迴圈。
- clear 改法（結果不變）：
  - `ClearHits` 平行找出每個三角形內的皮膚取樣點，記下權重和要到的高度；這兩者都不讀 rise。
  - `Clear` 用一個 64 執行緒的 group 分批讀入命中數，第一個執行緒照三角形順序只做加減。
  - 命中超過容量時退回原本的單執行緒迴圈。
  - 結果（EGalCloth6）：模式 2 loop 98 FPS（預設 81），game 8.1、render 9.8、GPU 5.9 ms，配對推進 5.1 ms；截圖與先前一致。
- 接著把 rings 每輪的擴張與平均合成一個 pass：兩組 buffer 輪流讀寫，算式不變，每件衣服少 12 個 pass（EGalCloth7）：101 FPS，render 只少 0.3 ms。
- Insights：render thread 每兩幀建一次 private GPU graph，每次約 4.2 ms，大多是 RDG 處理每個 pass 的開銷（約 11 件衣服 × 33 個 pass）。
- 改成每件衣服一個 RDG pass，各步驟在 pass 裡依序 dispatch，中間插 UAV barrier；GPU 上做的事相同（`ok.ClothGpuOnePass`，預設 1，0 是每步一個 pass）。EGalCloth8：

| 設定 | loop FPS | game | render | GPU |
|---|---|---|---|---|
| 0（預設） | 82 | 12.7 | 6.9 | 4.2 |
| 2，每步一個 pass | 103 | 9.4 | 8.8 | 6.6 |
| 2，一個 pass | 107 | 8.4 | 7.7 | 5.8～8.0 |

- 截圖（兩個角度）與模式 0 一致。剩下的差距 game、render、GPU 三條線各差約 1 ms，都要再壓。
- Rust `gpu_ready` 每幀為了確認晃動對照表在不在，把整張表寫出來：改成只檢查（EGalCloth9：118 FPS，配對推進 4.2 ms）。
- 皮膚場每幀只讀一次（記住上次大小），上傳 GPU 時不再多複製一份（EGalCloth10）：

| 設定 | idle | loop | fast | after | 配對推進 |
|---|---|---|---|---|---|
| 0（預設） | 89 | 78 | 77 | 72 | 9.3 ms |
| 2（第一次） | 143 | 121 | 120 | 118 | 4.1 ms |
| 2（第二次） | 141 | 120 | 122 | 117 | 4.0 ms |

- 蘭全穿正常位，模式 2 達到約 120 FPS。
- 其他體位與女角（EGalCloth10，2026-11-14）：蘭（9）與雷電將軍（2），騎乘位、後背位（可屁眼）、站立抱起、側位、正常位，各兩個角度，依序截 `ok.ClothGpu 0 → 2 → 0`。比對 1540 px 寬的場景區（每 2 px 取樣，差值 > 60 的像素數）：A 是 0 對 2，B 是 0 對 0′（只有動畫本身在動）。20 組裡 18 組 A < B；騎乘位第二個角度兩位女角都是 A > B（3790 對 1815、8996 對 5889），看圖是第一張拍時鏡頭還沒轉到位，2 與 0′ 兩張一致。衣服外觀與貼合未見差異。
- 騎乘位第二個角度重截（轉鏡頭後等 5 秒）：雷電將軍 A 2001 對 B 1937；蘭 A 7465 對 B 3524，差異集中在左側飄動的髮帶（頭髮物理，三張截圖時間不同），背包、裙子、腿上衣物三張一致。
- 安靜機器（佔兩個 slot）ABAB，蘭全穿正常位，EGalCloth10：

| 設定 | idle | loop | fast | after | after 的 render |
|---|---|---|---|---|---|
| 2 | 141.6 | 121.9 | 119.4 | 118.9 | 10.0 ms |
| 0 | 92.0 | 81.3 | 80.3 | 75.8 | 6.7 ms |
| 2 | 141.2 | 121.0 | 122.0 | 115.6 | 7.7 ms |
| 0 | 92.0 | 80.8 | 81.6 | 75.7 | 6.5 ms |

- 模式 2 的 after（插入後）只有 116～119，四段沒有全部 ≥ 120，預設維持 0。下一個瓶頸看 after 段的 render thread（7.7～10 ms，模式 0 只有 6.5）。
- 找瓶頸（after 段 Insights＋`profilegpu`）：render thread 的 VisibilityCommands 每幀等約 3 ms，等的是 occlusion query，也就是等 GPU；GPU 上 WorldTick 的衣服 graph 有 7.9 ms，其中 ClothCover 6.6 ms，Step4（ClearK）3.65 ms（23 件，最長 0.585 ms）。ClearK 是一條 thread 依序走過所有三角形（大件衣服 3～7 萬個三角形，大多沒有取樣），每步都等全域記憶體。render thread 落後時，下一幀的回條還沒好，衣服 graph 變成兩幀才送一次（`KKPreviewActor.cpp` 的 Pending）。
- ClearK 改寫（只改 `ClothCover.usf`，EGalCloth11.patch）：每 512 個三角形由 64 條 thread 並行讀取樣數、依原順序列出有取樣的；每 64 個一批，各 thread 並行讀自己三角形的角與高度，算出前面哪些與它共用角；之後一輪一輪跑，前面共用角的都做完了才跑。同一輪跑的不共用任何角，每個角收到的加法和順序與一條 thread 依序做時相同，算式也相同。
- 安靜機器 ABAB（EGalCloth10 執行檔＋EGalCloth11.patch）：

| 設定 | idle | loop | fast | after |
|---|---|---|---|---|
| 2 | 141.3 | 128.2 | 128.4 | 126.3 |
| 0 | 93.1 | 82.3 | 81.9 | 76.6 |
| 2 | 138.0 | 126.8 | 127.0 | 125.7 |
| 0 | 93.6 | 83.3 | 82.4 | 62.3 |

- 截圖（蘭，正常位、騎乘位、側位、後背位，各兩個角度，0→2→0）：8 組裡 5 組 A < B，另外 3 組 A 只比 B 多 5～15%，看圖衣服一致，差在動作本身。
- 四段都 ≥ 120，預設改成 `ok.ClothGpu 2`（協調者代使用者決定：目標就是 120 FPS，畫面已驗證）。
- 診斷 cvar：`ok.ClothGpuSkip`（每個步驟一個位元，只用來找成本，結果會錯）。
- 打包注意：global shader 改了，要自己的 runtime patch（`rebuild_street_social_patch.lua --output`），並以 `-PatchDir` 啟動；共用 patch 的 `RuntimeGlobalShaderPatch-*_P.pak` 會蓋過新 base 的 shader（見 `Docs/ERROR_LOG.md`）。
- 預設改 2 後的建置（EGalCloth12，不下任何指令）：idle 137.3、loop 129.9、fast 128.7、after 128.0；雷電將軍正常位、騎乘位各兩個角度 A 都小於 B。

#### 上面那套截圖對照的射程（2026-12-15 補）

上面證明「模式 2 與模式 0 一致」用的是截圖：0→2→0 三張，A（0 對 2）與 B（0 對 0′，只有動畫自己在動）比差值像素數，A < B 就算一致。它**能排除**的是看得出來的錯：衣服穿模、推開沒推、整件飄走、翻面、某一步整個沒跑。它**排除不了**的是「差一點點但一致地差」：位移差在幾個像素以內、或落在被遮住的地方、或和動畫本身的變化同量級時，A < B 照樣成立。所以它不是逐頂點等價的證據，只是「畫面上沒看到差」。逐頂點的 CPU 對 GPU 對照（讀回 GPU 位移，和 `ok.ClothGpu 0` 時 Rust 算的逐頂點比，印最大差與超標數，並做反面測試）到 2026-12-15 還沒有。

#### 逐頂點的 CPU 對 GPU 守門（`ok.ClothGpuVerify`，2026-12-16 做，還沒定案）

上一段說「逐頂點對照還沒有」，這一段是它。**碼還沒提交**（成因未清），讀數與裁決先記在這裡。

**接點與做法**：`OKResidentGpuDeform.cpp:43/44` 是一個 `if / else if`，模式 2 走 `OKAddClothCoverPasses`、
模式 1 走 `CreateStructuredBuffer(S.Displacement)`，**同一個變數、同一種版面（每個 source 頂點一個 `float4`）、
同一個消費者**（`RuntimeDeform.usf` 的 `P += Displacements[].xyz`），所以比這個緩衝，不比畫出來的頂點（那頭
還混了打包、量化與法線）。`ok.ClothGpuVerify`（獨立旗標，預設 0；**不塞成 `ok.ClothGpu 3`**，模式號是產品開關）
開著時：Rust 照樣把這件衣服交給 GPU（產品路徑不變），**同一次 solve 裡也把 CPU 那份算完**，收在另一張表
（`cloth_gpu.rs` 的 `VERIFY_*`，不碰 `MOVES`，因為 `put` 會連帶 `put_cpu` 把衣服從 GPU 路線拿下來 ——
那就是把要量的東西改掉了）。**同一幀兩份，不是跑兩趟**：配對時鐘與頭髮物理一直在動，兩趟對不齊（上面
2026-11-14 那次「騎乘位 A > B」其實是鏡頭還沒轉到位，就是這個教訓）。比對是**稠密**的（稀疏的
`(index, delta)` 散射成每頂點一格），否則看不見「CPU 沒動、GPU 動了」那一類。

**量到的（蘭 girl 9、正常位 1046、outfit 0、背景「街道」、1280×720、`-Editor` 路線、佔 slot1；`garments`／
`vertices` 是跨幀累計，不是一幀的量）**：

| 狀態 | 幀 | moved（累計） | base_max | base 超標 | drawn_max | >1e-5 | >1e-3 |
|---|---:|---:|---:|---:|---:|---:|---:|
| 剛按下體位（含轉場） | 114 | 8.05 M | **1.8688 m** | 7.09 M | 1.8688 m | 7.10 M | 7.09 M |
| 穩定 Idle | 860 | 5.39 M | **0.000000305 m** | **0** | 0.001674 m | 86 | 1 |
| 抽插 WLoop | 449 | 28.52 M | 0.000000317 m | **0** | 0.010494 m | 10,985 | 797 |
| 抽插 WLoop（第二窗） | 299 | 9.54 M | 0.000000305 m | **0** | 0.011162 m | 265 | 77 |

1. **`ok.ClothGpu 1` 一直靠的那個假設第一次被量過**：它把 **Rust 算的位移加到 GPU 蒙皮出來的位置上**，
   也就是暗含「GPU 蒙皮 ＝ Rust 蒙皮」。量到的是 **0.31 µm、超過 10 µm 的頂點 0 個** ⇒ **成立**。
   （這也是為什麼位移可以逐頂點比：底座相同，差的才是位移本身。）
2. **轉場不能讀**：剛換體位那一窗 `base` 差 **1.87 m**（她整個人換位置的距離），期望值與 GPU 的 palette
   隔著一次換姿勢。⇒ **`base` 一超標，那一窗的 move／drawn 讀數就不能用**，裁決判 **INVALID 不判 FAIL**
   （那是量具的問題，不是產品的）。`base` 這一段就是守門自己的自檢。
3. **剩下的差分兩個機制**，兩個都發生在正常遊玩的狀態裡：

   **其一（已坐實）：共用一個硬門檻上的雙穩判定。** 翻面檢查
   （`ClothCover.usf:323` ↔ `cover.rs:464`，同一個 `0.2`、同一個 `<=`）只要落在不同側，那個頂點的 push 就
   差**正好一次減半**；而減半是兩條路線裡唯一的 `* 0.5`，0.5 在二進位浮點上精確 ⇒ **差 2 的 k 次冪 ⇔
   兩邊數到的翻面三角形數差 k**。診斷印兩邊的減半次數，`ratio == 2^(差)` 吻合到五、六位
   （2.000000／0.500001／0.124995／0.062501／0.031246／15.999890／32.000164），而門檻餘量貼在零
   （448 筆小於 5e-10、約 150 筆落在 1e-9～1e-8）。**同一個頂點（`part=51` 的 8609／8611）在相鄰幾幀之間
   來回換邊**（784 幀 `gpu=0,cpu=5`、830 幀 `gpu=5,cpu=0`）⇒ 不是「GPU 算錯」，是兩條路線各自每幀落在
   不同側。被它影響的頂點要麼被推 1.18 mm、要麼幾乎不推（0.037 mm），中間沒有過渡。

   **其二（未解，2026-12-16 立案）：和翻面無關的那一類。** 254 筆，跨**第 36～991 幀、9 件衣服**
   （38/39/40/41/49/51/53/54/60），`halvings` 兩邊都 0（246/254），`flip_edge` 停在初始值 ——
   意思是**那個頂點周圍沒有任何三角形成為翻面候選**（`FlipSetK` 要「三個角不全為零」且「有面積」才置旗），
   所以「沒進過翻面檢查」對 GPU 為 0 的那 118 筆是**結果不是原因**。分三支：GPU 為 0 的 118、CPU 為 0 的 81、
   **兩邊都推但比值任意的 55**（0.4065、0.1199、1.2015、1.1469 …… 不是 2 的冪）。
   `cell_fraction` 最小 0.0019（≈50 µm，是位置噪聲 0.31 µm 的 150 倍）⇒ **`floor(C/REACH_M)` 的格子
   binning 全量否證**；`flat_triangles` 全為 0 ⇒ **接縫上的退化三角形不參與**。
   線索：那 55 筆裡出現**成對的頂點**（`part=41` 的 1086/1087、1088/1089）**讀數逐位相同** ——
   同一個幾何位置的重複頂點（UV 接縫裂開那種），**不被任何三角形引用** ⇒ 既無候選也無減半 ⇒
   它的推開只能從環狀擴散來，而環狀擴散吃的是鄰居表與 `Lifted`。
   而 `Moved(J)=Pos[J]+Lifted(J)`（`usf:277`）裡，**`Pos` 量過了（0.31 µm），`Lifted`（follow＋rise）一次
   都沒量過** —— 它是目前唯一沒被核對、卻直接決定推開輸入的中間量。下一刀從它開始。

**門檻（2026-12-16 裁決）**：
- **凍**：`ok.ClothGpuVerifySoft` = 1e-5 m（噪聲底 3.1e-7，約 30 倍餘裕）、`ok.ClothGpuVerifyHard` = 1e-3 m。
  兩個數寫在這裡，**不要只留在 cvar 的預設值裡**：預設值會被後來的人改，這裡的理由不會。
- **凍**：`base` 超標 ⇒ INVALID；`garments == 0` ⇒ **NO-DATA 不判 PASS**（旗標沒生效、模式不是 2、
  沒有衣服上 GPU 都落在這裡）；沒有基準 ⇒ NO-BASELINE（位移單獨說不出畫出來的布對不對）。
- **不凍**：`drawn`。定「容許 0.01% 超硬帶」等於替還沒查清的發散發免死金牌，定「必須 0」等於把沒查的缺口
  寫成標準。而且**在現行演算法下 `drawn_over_hard == 0` 不可能恆成立**：不是精度不夠，是一個硬門檻上的
  雙穩判定，同一頂點下一幀還會換邊。要讓它恆為 0 得給那個判定遲滯、或改成連續權重 ——
  **那是產品行為的改動，不歸這條守門線決定**。所以 `drawn` 目前是「報數字＋列頂點」，不設 PASS/FAIL。
- **smoke 解析不到報表那一行就直接 FAIL**，不准因為沒讀到數字而放行。

**`follow` 與 `lift` 這兩段到現在一個有效樣本都沒有（2026-12-16，未解決）**：

三趟（正常位 idle／抽插、種付壓制抽插、她高潮後）量下來，這兩段的最大差都是 **0**，而同一行的
`with_follow`／`with_lift`（這一窗有幾件衣服的那兩段是開著的）也都是 **0**。
**「兩邊一致」和「兩邊都沒跑」在讀數裡長得一樣**，所以那個 0 不能當成驗過
（規矩那一節：[MEASUREMENT_RULES](MEASUREMENT_RULES.md)「一個永遠為零的量會一直點頭」）。
守門為此多報 `samples=`（兩邊至少一邊非零的筆數）與 `not_exercised=`，樣本數 0 的段印 `NOT-EXERCISED`。

**開關那條鏈（讀出來的，不是猜的）**：
`follows_any` 要 `delta.is_some()`（`cover.rs:211`）→ `delta` 來自 `body_moves`（`:192`）→ H 場景傳進來的是
她肚子的 wrap 位移（`KKPreviewActor.h:379`；讀卡器那條路是 **no belly moves**，而且 `bUsePrivateGpuPlayback`
註解寫著「opt in only while the interaction scene owns playback」⇒ **整條衣服 GPU 路徑只在 1 對 1 場景跑**，
讀卡器裡量不到）→ wrap 要 `!E.IsZero() && TipInside >= 6 cm`（`OKHScene.cpp:4512`／`:4518`，`TipInside` 是他的
龜頭沿自己的軸越過她入口的公分數，`:4856`）→ 而整個 wrap 區塊只在
`BulgedHer==Girl && BulgePart!=INDEX_NONE` 時才被呼叫（`:4736`）。

**量到的**：插入靜止時 `tip_inside = 6.36`（**過了 6 的門檻**），`BulgePart = 0`
（log：`H scene: belly bulge morphs on part 0, opening kokan.open`），`ok.HScene.Wrap` 與 `WrapAsync` 都讀回 1，
**可是 `wrap_verts = 0`、`wrap_ms = 0`、`wrap_solve_ms = 0`** —— 那個區塊連時間都沒計到。
⇒ **門檻不是攔住它的那一關**，斷點在更上游，而剩下的候選（`PenisTip()` 讀不讀得到龜頭 ⇒ `bGlans`）
從面板的 view 看不出來。

**走錯過的兩條，記下來省得重走**：
- **換體位**（種付壓制、她高潮）：`with_follow` 照樣 0。姿勢不是開關，別再試。
- **`ok.HScene.WrapTest`**（「every wrapped skin moved this many metres up her mesh instead」）**不能拿來製造正面樣本**：
  它是在已經產生的那組 `D` 上改寫（`:4519`），`D` 空的時候什麼也造不出來。**反面測試的鉤子不是正面樣本的來源。**
- 懷孕（`/hscene {"preg":{"belly":…}}`）也不通：`ApplyPregnancy` 走 `ApplyEditorMods` **重建她的身體幾何**，
  不會變成 `body_moves`。
- `2023` 是 `PenisPanelToggle`（陰莖設定**面板**收合），不是把他的部件藏起來（`OKHScene.h:247`）——
  原本以為「隱藏」會讓 `PenisTip()` 讀不到，這條假設作廢。

#### 守門自己的反面測試（2026-12-16；**沒做過反面測試的檢查，不知道它測不測得出來**）

守門報 PASS 只說明「兩邊算出來的數接近」，不說明「不接近時它會喊」。兩條臂：

**粗臂（已驗，成功，而且指對了段）**：`ok.ClothGpuSkip 16`（升降那一段的 sequential clear）⇒

```
skip=16 ... drawn over_hard=7258 | lift over_hard=7020 | follow max_m=7.509e-09 | verdict=FAIL
```

不只 `verdict=FAIL`：**`lift` 那一欄點名了被破壞的正是升降那一段**，而 `follow` 仍是 7.5e-09。
⇒ **五段分開報不是擺設，它會定位，不是只有紅/綠。**

**細臂（第一版沒紅，是測試的錯）**：`ok.ClothGpuVerifyInject`。第一版注入的是**比例**（成品位移 ×1.00001），
而門檻是**公尺**（soft 1e-5、hard 1e-3）—— 1 公釐 × 1e-5 ＝ 1e-8 公尺，**比軟帶小五百倍**，那一趟印 PASS
是**正確答案**。改成**加絕對公尺**，而且加在 `D.x` 上：守門比的是向量差的長度，往單一軸加 `Inject`
就讓那個差**正好等於 `|Inject|`**，刻度對得上也不隨姿勢浮動。
跑法是**兩個點**，只看它會不會響是不夠的：

| 注入 | 預期 |
|---|---|
| `ok.ClothGpuVerifyInject 0.002`（跨過硬帶） | `verdict=FAIL`、`drawn over_hard > 0` |
| `ok.ClothGpuVerifyInject 0.00002`（貼著軟帶） | `drawn over_soft > 0` 而 `over_hard = 0` |

兩趟都要 `inject=` 印在讀數裡（和 `skip=` 一樣）：**一個注入過的跑絕不能被讀成乾淨的跑**。
跑完還原成 0 並讀回確認。

**守門的 smoke**：`Tools\lua\lua.exe Tools\tests\cloth_gpu_gate_smoke.lua <game.log> [--expect pass|fail] [--injected] [--skipped]`
—— **解析不到報表那一行就 FAIL**，不准因為讀不到數字而放行。它自己的反面測試跑過四條（沒有那一行、
`verdict=` 改名、`drawn` 欄改名、乾淨的跑卻宣稱注入過），全部如預期紅。

#### 五段各自的狀態（2026-12-16 收尾，蘭、正常位、產品預設，`displayed=true` 已是預設所以不帶環境變數）

| 段 | 靜止（插入） | 抽插 WLoop | 結論 |
|---|---:|---:|---|
| `base`（兩路線各自蒙皮的位置） | 3.375e-07 | 3.061e-07 | **可用**，這是守門的自檢；噪聲底約 3e-7 |
| `follow`（布跟著皮膚走） | **5.665e-09**，超標 0 | **2.981e-08**，超標 0 | **一致，定案** |
| `lift`（抬升） | **1.416e-07**，超標 0 | **1.274e-05**，超軟帶 4、超硬帶 0 | **一致** |
| `move` / `drawn`（畫出來的布） | 9.515e-04，超硬帶 **0**（PASS） | 8.413e-03，超硬帶 66（FAIL） | 差異**全部**落在這一段 |

⇒ **兩段中間的 stage 都對得上，發散只在最後的 push／flip。** 成因是已坐實的**雙穩折半判定**
（`dot(was,now) <= 0.2*|was|*|now|` 這個硬門檻，同一頂點下一幀還會換邊，比值是精確的 2^k），
**不是回歸，也不是 GPU 算錯**；要讓它恆為 0 得給那個判定遲滯或改成連續權重，那是產品行為的改動。

**洛天依那組（2.8e-7、超硬帶 0）與蘭這組（1e-3～8e-3、有超硬帶）並列，人與服裝都不同，兩者不能互推**：
一窗乾淨只證明「在那個狀態下等價」。

**而 `follow` 的 5 公分與 `lift` 的 4.8 公分都是量具讀錯位置，不是產品的差**（同一個錯犯了兩次，
見 [MEASUREMENT_RULES](MEASUREMENT_RULES.md)「診斷量要在那一段結束的當下取」）：
前者原本在最後的 `ResultK` 讀 `Follow[J]`，後者改到 `RiseHeldK` 之後仍然早了一層 ——
升降那一段是 `Rise → ClearCandidates → ClearHits → Clear → RiseHeld → RiseRing ×6`，
**`RiseHeld` 後面還有六輪平滑**，而 CPU 的 `Lift::moves` 正是做完自己那六輪才回傳 `way * rise`。
搬到 `Round==5` 的當下之後，兩段分別掉到 5.7e-09 與 1.4e-07（**七個數量級**）。

**四欄診斷欄位是守門能說話的原因**（缺一欄就會把下面這些讀成「一致」或「發散」）：

| 欄 | 擋掉的誤讀 | 蘭這組的實測 |
|---|---|---:|
| `samples=` ／ `NOT-EXERCISED` | 「兩邊都沒跑」冒充「兩邊一致」 | 五段都有樣本 |
| `follow_absent=` ／ `lift_absent=` | CPU 沒算那一段，卻比到零陣列 | 12,720 ／ 14,808 |
| `one_sided=` | 一邊跑了那一段、另一邊沒跑，被讀成差異 | 12,679～14,808 |
| `stale=` | **差一幀**（`WrapAsync=1` 下 cover 下一幀才取）被讀成布不一樣 | 827～859（約 5%） |

**打開之後的第一組讀數（2026-12-16，`OK_VISIBLE_SON=1` 的量測行程，沙盒 EVerify、控制埠 48210、洛天依、正常位）**：

| 窗 | `with_follow` | `drawn` / `base` / `move` 最大 | **`follow`** | **`lift`** | 裁決 |
|---|---:|---:|---:|---:|---|
| 插入靜止 | 3591（`not_exercised=none`） | **2.75e-7** / 2.75e-7 / 1.21e-7，超硬帶 **0** | 樣本 441,797，**最大 4.95e-2** | 樣本 3,584，最大 1.70e-3 | PASS |
| 抽插 WLoop | 2817 | **2.76e-7** / 2.76e-7 / 1.85e-7，超硬帶 **0** | 樣本 286,109，**最大 5.65e-2** | 樣本 869，最大 4.42e-2 | PASS |

**那兩段終於有樣本了**（`not_exercised=none`，這是這條線第一次）。但**中間兩段差到 5 公分、頭尾卻對到 0.2 µm，
這組讀數自相矛盾**：`Moved(J)=Pos[J]+Lifted(J)`，follow 真差 5 公分的話畫出來的布不可能只差 0.2 µm。
⇒ **所以不把它當成發散報出去**，先當**量具自己的問題**查：兩邊很可能根本不是同一個量
（最可能是**差一幀** —— `WrapAsync=1` 下 cover 在工作執行緒上算、下一幀才取，而 `drawn`／`base` 兩端同屬一個 job，
中間這兩段的 CPU 擷取未必和 GPU 那一幀的 `Follow[J]`／`Rise[J]` 對齊）。**成因未清之前，這兩欄不作數。**
順帶：這一輪的 `drawn` 乾淨到 2.8e-7（之前蘭那幾窗是 1e-2、有超硬帶），**人與服裝不同**，兩者不能互相推論。

**斷點讀出來了（2026-12-16）：他沒有陰莖網格，所以整個 wrap 從來沒跑過。**

`ok.HScene.WrapLog 2` 每一幀、每一個狀態（口交 pose、正常位 Idle、**插入後 InsertIdle**）印的都是同一行：

```
H wrap: not read -- her 1 him 1 aligned 1 his root bone 1 his glans 0
```

`Him->Session.PenisTip()` 回 false ⇒ `:4745` 當場 return ⇒ **`ReadBulge` 一次都沒被呼叫**（所以 `wrap_ms` 與
`wrap_solve_ms` 恰好是 0 —— 那一行賦值在兩條分支之外，async 也會跑到，兩個都是 0 就代表整段沒執行；
`bulge_at=""`、`belly_out=-1` 是同一件事的旁證，它們在 `ReadBulge` 末尾才寫）。
⇒ 連帶把「顶点表没建」那條假設**從構造上**排除：`BellyWrapPrepare()` 在 wrap 區塊內，那一整段沒被走到。

再往下一層，Rust 這邊的 `ok_penis_tip` 現在會說出原因（新增，按原因只說一次，走 `ffi_log`）：

```
LogOkExtract: Warning: ok_penis_tip: no glans read -- no penis mesh part
```

而開卡時的那行把三個輸入都印了：

```
ok-extract: uncensor Penis displayed=false sex=0 card=- genderbender=Some(true) visibleSonAlways=false candidates=1
```

`candidates=1`（**來源有**）、`card=-`（他的卡沒寫 `DisplayPenis`）、`visibleSonAlways=false`
⇒ `genital_shown` 判 false ⇒ `o_dankon` 被 `retain` 掉 ⇒ session 裡沒有陰莖部件。

**而那個 `visibleSonAlways` 是由 `OK_VISIBLE_SON` 決定的（`card.rs:2490`），全專案沒有任何 UE 程式設定它**
（grep 只有 Rust 讀的那兩行與文檔），儘管 `card.rs:2488` 的注解寫著
「`OK_VISIBLE_SON=1` turns it on, **which is what the H scene and the one-on-one need**」。
⇒ 街區這個行程裡沒人設它 ⇒ **1 對 1 場景裡他沒有陰莖網格，於是 wrap、`PenisClipDeltas`、`BellyBulgePast`
這一家子全都靜靜地沒在跑，而且一聲警告都沒有**（這條警報就是為此補的）。這已經超出這條守門線的範圍，
是否該由街區自己設這個環境變數，交協調者分派。

量這條線用：`$env:OK_VISIBLE_SON=1` 之後自己跑 `Tools\run_street_social_development.lua -Control -Editor`
（子行程繼承環境變數；`game_launch` 不帶環境變數），**不改產品預設、不提交任何開關**。

⇒ 讀那條鏈自己的開關的工具（已做）：`ok.HScene.WrapLog <秒>`（預設 0）每隔幾秒印
`mode / async / in / tip_inside / entrance / have / verts / cloth_parts / cloth_verts / glans / bulge_part / cover`，
而且**在兩個提早 return 的地方也印**（`:4734` 的「her／him／aligned／his root bone／his glans」與 `:4736` 的
`bulge_part`）—— 否則「一行都沒有」會被讀成「cvar 沒開」。

**順手記的兩件**：
- **用 cvar 在不在，證明跑的是哪一支二進位**：`ok.ClothGpuVerify` 第一次讀回是 `Constructor: 0` ——
  舊的執行檔根本沒有這個 cvar，所以「讀得到」本身就證明那是剛建的那支。
- 這一輪踩到的三個量具錯誤（印九位小數讓「小於最小可印單位」變成「恆等於零」、哨兵值與真讀數混在同一欄、
  只讀 worst N 或前幾幀就說「全部」「只在」）寫進 [MEASUREMENT_RULES](MEASUREMENT_RULES.md)（`4ba6df1c9`）。

#### 2026-12-15 重量（整合後，Integ1215E）：只有 idle 是乾淨的

> **wrap off（2026-12-16 補註）**：這一節的讀數是在 1 對 1 裡**他沒有陰莖網格**的條件下量的（`144a35989` 之前，`displayed=false`），插入時 wrap 那一家子（包覆、`PenisClipDeltas`、肚子頂起）**一次都沒跑**。12-15／12-16 這幾節彼此可比（兩臂都沒 wrap），**但都不能對 11-14**（那時 wrap 有跑）；模式 2 對模式 0 的差也要在 wrap 真的跑起來之後重量。

條件：stage `Integ1215E`（`ad09dae99`），沙盒 E120，1920×1080，獨佔（`claim --need-gb 60`，整機只有這一個 Unreal、沒有編譯），無 trace。蘭（girl 9），正常位 1046，背景「街道」。同一個遊戲行程裡 `ok.ClothGpu` 2 0 2 0 交替，每次設完都 `game_exec ok.ClothGpu` 讀回（全部是設定值、`LastSetBy: Console`），等 5 秒，再 8 次 `/fps`（GAverageFPS）取平均。

| 段 | ClothGpu | FPS | game | render | GPU ms |
|---|---|---:|---:|---:|---:|
| idle | 2 | 111.8 / 110.6 | 8.8 / 9.1 | 5.0 / 5.4 | 3.8 / 3.8 |
| idle | 0 | 77.9 / 79.3 | 13.4 / 12.5 | 5.6 / 5.0 | 2.1 / 2.0 |
| 射後（`WS_IN_A`） | 2 | 116.1 / 121.9 | 9.1 / 7.7 | 5.4 / 5.3 | 3.4 / 3.5 |
| 射後（`WS_IN_A`） | 0 | 86.5 / 86.2 | 11.1 / 11.3 | 5.5 / 5.6 | 1.9 / 1.9 |

- **loop 這次沒量到**：第一次按「插入」被「保險套用完了，怎麼辦？」擋下，狀態一直是 Idle，所以腳本記成 loop／fast 的兩段其實都還是 idle（數字與 idle 同級，不列）。第二次按才進 `InsertIdle`；按加快進 `WLoop` 之後狀態自己往前走，量的時候已經是射後的 `WS_IN_A`。要量 loop 得先處理保險套那一問、並讓狀態停在 loop（鎖住或放慢）。
- idle 的模式 2 是 111 FPS，11-14 是 137～141；但**模式 0 也一起掉了**（78～79，11-14 是 92～93），兩邊都少了約 15～20%。所以這不能直接讀成「衣服 GPU 路徑退化」：背景（這次是街道）、整合進來的其他改動都可能。模式 2 對 0 的差（+32～33 FPS，game thread 約少 4 ms）和 11-14 同一個量級。
- 射後段模式 2 只有 116～122，沒有穩過 120；game thread 7.7～9.1 ms 是上限所在。
- 截圖確認：`Saved/StreetSocial/Play-20261215T234131/control_shots/shot.0001.png`（正常位、她穿著衣服，但下身因體位露出）。「全穿」與 11-14 是否同一套衣服沒有逐件核對。

#### 2026-12-15 補量 loop（同條件，狀態鎖在 WLoop）

> **wrap off（2026-12-16 補註）**：這一節的讀數是在 1 對 1 裡**他沒有陰莖網格**的條件下量的（`144a35989` 之前，`displayed=false`），插入時 wrap 那一家子（包覆、`PenisClipDeltas`、肚子頂起）**一次都沒跑**。12-15／12-16 這幾節彼此可比（兩臂都沒 wrap），**但都不能對 11-14**（那時 wrap 有跑）；模式 2 對模式 0 的差也要在 wrap 真的跑起來之後重量。

腳本 `cloth_loop.lua`（scratchpad）的做法，下一個人照做就不會再撞：
- **保險套那一問**：第一次按「插入」（2009）可能停在「保險套……用完了。怎麼辦？」（hint「沒戴套插入」，狀態仍是 Idle）；再按一次「插入」就不戴套插入。腳本按到狀態變成 `Insert*` 為止（最多 3 次），這次是第 2 次進 `InsertIdle`。
- **狀態留在 loop**：插入前按「鎖住她」（2017）與「鎖住他」（2018），再按加快（2001）進 `WLoop`。**每一筆取樣前後都讀回狀態**，前後都不是要的狀態就丟掉，不算進平均。這次 8 組 × 8 筆＝64 筆全在 `WLoop`，丟掉 0 筆。
- 第二次按加快沒有進 `SLoop`（狀態仍是 `WLoop`），所以下表沒有 fast 段，後四筆是 loop 的重複。

| 段 | ClothGpu | FPS | game | render | GPU ms |
|---|---|---:|---:|---:|---:|
| loop（WLoop） | 2 | 99.2 / 98.4 / 96.7 / 96.7 | 9.7 / 10.1 / 9.9 / 10.8 | 5.9 / 5.5 / 5.7 / 6.0 | 3.7 / 3.7 / 3.6 / 3.8 |
| loop（WLoop） | 0 | 72.0 / 73.1 / 71.8 / 72.4 | 14.3 / 13.6 / 13.9 / 13.4 | 6.2 / 5.7 / 5.7 / 5.4 | 2.1 / 2.0 / 2.0 / 2.3 |

- 開關每次讀回都是設定值、`LastSetBy: Console`（8/8）。
- **loop 目前 97～99 FPS，沒有到 120**；11-14 的 EGalCloth10/11/12 是 121～130。模式 2 仍比 0 多約 26 FPS、game thread 少約 4 ms。上限在 game thread（約 10 ms）。

#### 未解：整條線的基準一個月掉了約兩成（2026-12-15 立案，還沒追）

> **wrap off（2026-12-16 補註）**：這一節的讀數是在 1 對 1 裡**他沒有陰莖網格**的條件下量的（`144a35989` 之前，`displayed=false`），插入時 wrap 那一家子（包覆、`PenisClipDeltas`、肚子頂起）**一次都沒跑**。12-15／12-16 這幾節彼此可比（兩臂都沒 wrap），**但都不能對 11-14**（那時 wrap 有跑）；模式 2 對模式 0 的差也要在 wrap 真的跑起來之後重量。

事實：同樣是蘭、正常位、`ok.ClothGpu` 2 對 0，兩種模式一起掉，比例相近：

| | 11-14（EGalCloth10～12） | 12-15（Integ1215E） |
|---|---|---|
| idle，模式 2 | 137～143 | 111 |
| idle，模式 0 | 89～93 | 78～79 |
| loop，模式 2 | 120～130 | 97～99 |
| loop，模式 0 | 78～83 | 72～73 |

兩輪已知的差別與還不知道的：
- 這一輪：沙盒 E120 存檔、街區地點進一對一、H 面板「背景：街道」、腳本預設鏡頭（從遠處斜看，見截圖）、1920×1080、`/fps` 的 GAverageFPS 8 次平均、建置 `Integ1215E`（整合三棵樹之後）。
- 11-14 那一輪：文件只寫了蘭、正常位、安靜機器 ABAB、stage 名；**背景、鏡頭距離、解析度、取數方法、她當時的衣服件數都沒記**。這本身就是要補的教訓：讀數要連條件一起記。

可能的原因（各自怎麼分）：
1. **場景與鏡頭**（背景街道 vs 室內、鏡頭遠近）：會同時影響 0 和 2，和「兩邊一起掉」相符。分法：同一個 Integ1215E 換背景（2022）與鏡頭重量，看能不能回到 11-14 的量級。最便宜，先做這個。
2. **一個月內合進來的一對一功能**（愛撫道具、舌頭、水槍、體液、H 面板讀數等）在每幀多吃了 game thread：game thread 從 11-14 推算的約 7～8 ms 變成 10 ms。分法：Insights 錄 loop 段，看 game thread 每幀的 scope 分項，和 11-14 留下的 `OKAnim.Profile`／trace（若還在）比對；或在兩個提交之間二分。
3. **整合帶進來的 C／F 樹改動**（共用的 `Plugins/`、`Tools/ok-extract`）：同上，二分能分出來。
4. **量法不同**（`/fps` 的 GAverageFPS vs 當時的讀法、取樣時間長短）：會讓絕對值不可比，但 0 對 2 的差仍可比。分法：找出 11-14 的量測腳本或在同一份 stage 上用兩種讀法各量一次。
5. **機器狀態**（驅動、背景程式）：這次是獨佔，但 MuMu 之類常駐程式沒有記。分法：量之前記下整機 CPU 佔用。

在 1 被排除之前，不要把這兩成算到任何一個程式改動頭上。

#### 2026-12-16：場景能解釋大部分，loop 模式 2 還差約一成

> **wrap off（2026-12-16 補註）**：這一節的讀數是在 1 對 1 裡**他沒有陰莖網格**的條件下量的（`144a35989` 之前，`displayed=false`），插入時 wrap 那一家子（包覆、`PenisClipDeltas`、肚子頂起）**一次都沒跑**。12-15／12-16 這幾節彼此可比（兩臂都沒 wrap），**但都不能對 11-14**（那時 wrap 有跑）；模式 2 對模式 0 的差也要在 wrap 真的跑起來之後重量。

同一個 `Integ1215E`、同一個執行檔、同一個遊戲行程，只換 H 面板背景（2022：街道 → 灰色）與鏡頭（`hscene` 的 `orbit [0,12,200]`，正面全身）。紀律同上（開關讀回 8/8、每筆前後讀回狀態、不對就丟；這三輪丟 0 筆）。

| 段 | 條件 | 模式 2 FPS | 模式 0 FPS | 模式 2 game ms |
|---|---|---:|---:|---:|
| idle | A 街道、開場鏡頭 | 108.5 / 111.8 | 77.2 / 80.9 | 8.3～9.0 |
| idle | B 街道、正面全身 | 111.5 / 113.1 | 78.8 / 84.3 | 8.6～8.7 |
| idle | C 灰色、正面全身 | 130.6 / 129.7 | 87.6 / 88.8 | 7.7～7.8 |
| loop（WLoop） | A 街道 | 102.1 / 105.2 | 74.5 / 76.9 | 9.3～9.6 |
| loop（WLoop） | C 灰色 | 117.1 / 115.8 | 82.3 / 81.8 | 8.4～8.6 |

- **鏡頭**（A→B）幾乎沒有影響。**背景是主因**：灰色比街道 idle 多 19 FPS（模式 2）、10 FPS（模式 0），loop 多 13／6 FPS；render 少約 1 ms、GPU 少約 1 ms，game thread 也少約 1 ms（街道背景有東西在 tick）。
- 和 11-14 比（推定當時是灰色或同類簡單背景，文件沒記）：
  - idle：模式 2 130 對 137～143、模式 0 88 對 89～93 —— 大致回來了，模式 2 還差約 5%。
  - loop：模式 0 82 對 78～83 —— 完全回來了；**模式 2 116～117 對 120～130 —— 還差約一成，沒有過 120**。
- 結論：那兩成大部分是「背景街道 vs 簡單背景」的條件差，11-14 的讀數只在簡單背景下成立。剩下的是 **loop 模式 2 約 10 FPS（game thread 約 1 ms）**，背景解釋不了，要從其餘四個原因找（下一個最便宜的：Insights 錄灰色背景 loop 的 game thread，看哪些 scope 比 11-14 多）。
- 另一條：街道背景是實際遊玩的樣子，**實玩時模式 2 loop 只有約 100～105**。
- 中途踩到一次：`hscene {"speed":1}` 不會讓插入後的她動起來，狀態停在 `InsertIdle`；要按加快（2001）才進 `WLoop`。那一趟的「loop」其實是 `InsertIdle`，讀數作廢沒列。狀態過濾擋不住這種錯，因為要的狀態本身就取錯了 ⇒ 開量前先確認要的狀態名是 `*Loop`，不是就停。

#### 一對一 FPS 的量法（照抄用，2026-12-16 定稿）

每一次量都要連同這些一起記下來，少一項讀數就不能和別次比：
1. **條件**：stage 名與提交、沙盒、解析度（`r.SetRes 1920x1080w`）、女角（girl 編號）、體位（按鈕編號）、**H 面板背景（2022 的標籤）**、鏡頭（`orbit [yaw,pitch,dist]` 或「開場鏡頭」）、機器狀態（`claim --need-gb 60` 獨佔、有沒有別的 Unreal／編譯、有沒有 trace）。
2. **進到要量的狀態**：
   - 進一對一（`hscene {"open":girl}`，失敗重試）→ 體位分頁 20 → 體位按鈕。
   - 先按「鎖住她」2017、「鎖住他」2018（按下後標籤變成「解鎖她／解鎖他」才算鎖上）。
   - 插入 2009：可能先停在「保險套……用完了。怎麼辦？」（狀態仍是 Idle），**再按一次 2009** 就不戴套插入；按到狀態是 `Insert*` 為止（最多 3 次）。
   - 加快 2001 進 `WLoop`。**`speed` 參數不會讓她動起來**。
   - 讀回狀態，要的是 `*Loop` 才開始量，不是就停。
3. **取數**：同一行程裡開關交替（2 0 2 0）；每次設完 `game_exec <cvar>` 讀回，要是設定值且 `LastSetBy: Console`；等 5 秒；`/fps` 取 6～8 筆，**每筆前後各讀一次 `hscene` 狀態**，不是要的狀態就丟掉並記下丟了幾筆。
4. 這三輪用的腳本 `cloth_scene2.lua` 只在 e-120fps 的 scratchpad（會被清掉，不進版控）；上面 1～3 就是它做的全部，照著用 `ok-game-mcp call hscene／game_exec／game_call /fps` 重寫即可。

#### 拿今天的 `OKAnim.Profile` 對 11-14 時能比什麼（2026-12-16）

- **11-14 的分項全是模式 0 量的**（EGal1114c：`cover.push_at` 3.1、`flip` 1.6、`rings` 1.2、`lift_clear` 1.0、
  `follows` 1.0、`lift_rise` 0.7、`cover.garments` 9.2、配對推進 9.1 ms）。模式 2 那幾組（EGalCloth8～10）
  **只記了總數**：FPS、game／render／GPU，以及配對推進 4.0～4.2 ms，**沒有任何分項**。
- 所以：**模式 2 的分項不能拿去對 11-14**，沒有基準，只能和同一趟的模式 0 互比。要逐項對 11-14，只能錄
  **模式 0** 對 EGal1114c（那是 CPU 衣服路徑的回歸，不直接回答「模式 2 為什麼慢一成」）。
- 模式 2 能直接對上 11-14 的只有 `OKAnim.Profile` 行尾的 **`pair advance`**（11-14：4.0～4.2 ms）。
  先只讀這一個：約 4 ms ⇒ 多出來的約 1 ms game thread 不在配對推進裡，Insights 看推進以外的；
  約 5 ms ⇒ 再拆 `pair.*`／`finish.*`／`acc.*`。
- 量的條件照上面「一對一 FPS 的量法」記，**模式 2 與模式 0 各一組**（`OKAnim.Profile reset` 之後取樣的幀數也記）。
- 對照表骨架（11-13 單執行緒、11-14 模式 0 分項、11-14 模式 2 總數，各列出處行號）在協調者的共享筆記
  `e120fps-okanim-profile-1114-skeleton.md`；讀數出來後填回這一節。
- **wrap off**：12-15／12-16 的全部讀數（idle 111／78、loop 97～99、灰底 loop 116～117、模式 2 對 0 的差）都是
  他沒有陰莖網格、wrap 一次都沒跑的條件下量的；11-14 的建置早於 12-04，那時 wrap 有跑。所以「灰底 loop 模式 2
  還差約一成」是拿少了 wrap 的今天比有 wrap 的 11-14，**真正的差距只會更大**。下一趟用含 `144a35989` 的新 stage，
  模式 2 與模式 0 各一組重量（衣服 GPU 路徑省下的量在 wrap 真的跑之後未必同一個量級），再讀 `pair advance` 對 4.0～4.2。

#### 2026-12-16：wrap on 第一趟，`pair advance` 約 3 ms（比 11-14 的 4.0～4.2 少）

條件：stage `E120Wrap1216b`（程式碼＝`2f881c578`，含 `144a35989`；打的時候 `git status` 只剩生成檔），沙盒 E120，
1920×1080，獨佔（`claim --need-gb 60`），蘭（girl 9）、正常位（1046）、鎖住她／他、插入後按加快進 `WLoop`，
**H 面板背景：灰色**，鏡頭 `orbit [0,12,200]`。同一行程 `ok.ClothGpu 2 0 2 0`，每次設完讀回（`LastSetBy: Console`）、
等 5 秒、`OKAnim.Profile reset`、6 次 `/fps`（前後各讀一次狀態，0 筆丟棄），再讀 `OKAnim.Profile`。
**wrap 真的在跑**：`ok.HScene.WrapLog 5` 五行裡插入的三行 `in 1 … verts 1290／1314／1271 … glans 1`，另外兩行
是抽出的那一刻（`in 0`、`tip_inside` 3.8／4.8 cm、`verts 0`），不是 wrap off。

| `ok.ClothGpu` | loop FPS | game | render | GPU | `pair advance`（平均／最大，樣本數） |
|---|---|---|---|---|---|
| 2 | 94.1 | 10.2 | 4.7 | 4.2 | 3.09／9.73 ms，77 |
| 0 | 68.3 | 14.0 | 4.7 | 1.3 | 4.49／7.39 ms，55 |
| 2 | 95.0 | 10.6 | 4.7 | 3.7 | 3.05／9.93 ms，72 |
| 0 | 67.7 | 14.7 | 4.5 | 1.2 | 4.65／8.22 ms，58 |

- **這一趟只回答一件事**：模式 2 的 `pair advance` 約 **3.1 ms**，不是 4 也不是 5，比 11-14 模式 2 的 4.0～4.2 還少。
  ⇒ 和 11-14 比多出來的 game thread **不在配對推進裡**；下一步（Insights）要看推進以外的部分。
- 同一個灰底、同一個鏡頭，wrap off 的 12-16 是模式 2 116～117／模式 0 82（上面那節）；這一趟 wrap on 是 94～95／68。
  兩趟是不同的 stage（`Integ1215E` 對 `E120Wrap1216b`），**這個差不能全算在 wrap 頭上**，只是記下來。
- **讀 `OKAnim.Profile` 的一個陷阱**：配對播放時 `apply_total` 的幀數是 0，指令印的「N frames」退成 1，
  所以那一行裡的分項（`cover.*`、`acc.*`、`clothes.*`…）**不是每幀，是 reset 以來的總和**（例如模式 0 的
  `cover.garments=584` 是約 7 秒的總和）。只有行尾的 `pair advance` 是正確的平均（它自己帶樣本數）。
  要用分項，得自己除以那段時間的幀數，或改指令。
  指令的改法（沒有幀數時印「total/calls=average」並明說是 reset 以來的累計，不再印「1 frames, ms per frame」）
  另一筆提交，建過兩個 UE 目標才落地；在那之前這一行照舊是累計。
- **11-14 那組分項的單位**：印法從第一個提交起沒變，配對播放從來不累計 `apply_total` ⇒ 11-14 那一行印出來的
  也是**累計值**，文件上的「ms/幀」是手算換過的，**分母沒記**（原始 log 已不在）。旁證它換成的是「每次配對推進」：
  11-14 關推開讓配對推進 9.1→5.8 ms（少 3.3），對上 push_at 3.1；今天模式 0 的累計除以配對推進的樣本數 55，
  得 push_at 4.2、flip 1.9、rings 1.3、lift_clear 1.1、follows 0.7、lift_rise 0.9、garments 10.6，和 11-14 同一量級。
  所以 11-14 的分項**大致是每次推進的毫秒**，但分母是推定的，只能看量級，不能逐項比到 0.1 ms。
- 腳本 `pair_adv.lua`（e-120fps 的 scratchpad，不進版控）；原始輸出與每次的分項整行在同一個 scratchpad 的 `pairadv_r1.txt`。

## 2026-11-18 水槍（體外射精後）獨佔量測

改動：`d3b94305d`（大腿晃動 morph 留在 CPU、可上色元件名單每秒重建）、`bbe276ac8`（搬運前的複製移到 worker）、`5dfb34bcb`（插入時面板讀數每 4 幀算一次）。之前在吵機器上量的數字（同時有別的 Unreal 在編譯、壓包）只拿來看方向，不拿來算省多少。

條件：獨佔整台機器（`unreal_slot.lua claim --need-gb 60`，07:16～07:50 機器上沒有別的 Unreal、自動化測試或 Insights）；**背景有使用者的 MuMu 模擬器，整機 CPU 約 16%**，和別台機器比時要記得。1920×1080，貞德·Alter（girl 1），全身衣服 3100，正常位 1046，`/hscene` 2005 體外射精；stage 加 `-PatchDir Saved/StreetSocial/Build/NH1115.patch`。順序 a→c→a→c→b，每段 8 次 `/fps` 取平均；trace 在射精後（after 段之後）錄約 6 秒。

| 版本 | idle | loop | fast | after |
|---|---|---|---|---|
| 1118a（改動前，e7b34e6f2） | 187.6 | 76.7 | 74.8 | 90.2 |
| 1118c（bbe276ac8） | 193.4 | 124.0 | 126.2 | 134.6 |
| 1118a | 187.1 | 76.2 | 80.3 | 96.1 |
| 1118c | 194.3 | 124.7 | 121.6 | 129.9 |
| 1118b（d3b94305d） | 194.6 | 123.7 | 121.6 | 126.5 |

插入後的遊戲執行緒每幀 11.9～14.7 ms → 6.8～10.1 ms。

射精後 trace 的幀時間分佈（GameThread 的 FEngineLoop::Tick）：

| 版本 | 幀數 | p50 | p90 | p95 | p99 | 最差 | > 8.33 ms |
|---|---|---|---|---|---|---|---|
| 1118a | 806 | 9.42 | 14.54 | 15.14 | 19.49 | 26.16 | 92% |
| 1118c | 1210 | 6.56 | 9.57 | 10.19 | 11.24 | 24.72 | 22% |
| 1118a | 847 | 10.11 | 11.59 | 11.84 | 12.62 | 25.73 | 96% |
| 1118c | 1154 | 6.95 | 10.34 | 11.17 | 13.65 | 22.96 | 26% |
| 1118b | 1153 | 6.78 | 10.56 | 11.21 | 12.35 | 24.86 | 31% |

- p50 降約 3 ms，p99 第一對 19.5 → 11.2、第二對 12.6 → 13.7（第二對 p99 沒有改善；那趟 1118a 錄到的 6 秒裡 p90～p99 都很集中，原因沒查）。
- **最差幀沒降**（23～26 ms 兩邊都有）：改動後的最差兩幀都是 GC（`ConditionalCollectGarbage` 約 18 ms，其中 `NotifyUnreachableObjects` 約 11.5 ms），水槍只佔 1 ms 左右。改動前的最差幀才是水槍（`OK_PaintTick` 14～18 ms，`RefreshGeometries`／`PrepareGeometry`）。下一步若要壓最差幀，要看 GC，不是水槍。
- 改動後仍有偶發的水槍高峰：可上色元件名單重建那一幀（`OK_PaintDiscoverList` 3.4 ms，每秒一次）、一次 `OK_PaintStep` 11 ms。
- 1118d（FOKPaintPose 的 morph 累加依權重快取）沒跑：吵機器上量到只省 0.04 ms/幀，改動已撤回，不在任何提交裡。
- 剩下的平均大項：`KK_PairAdvance` 約 2～3 ms（其中 `KK_PairRoleDisplay` 1.4～2 ms）、`OK_PaintTick` 約 1～3 ms。
## 2026-11-18 GC 垃圾來源與重用池（未完成量測）

名詞：**液滴** ＝ `OKArousalDrops`（她身上掛著的濕潤小球，StaticMeshComponent）；**滴落** ＝ `OKPaintSprayer` 的流下水滴與地板污漬（KKAffinePMC／ProceduralMeshComponent，各帶一個 MID 與 BodySetup）。

最差幀是 GC（見上節），GC 的成本隨物件數超線性成長（legacy pak 沒 IoStore，Notify／Collect 搶 linker 鎖；c-lowspec 文件 §10，不調 GC cvar）。要壓它只能少產生垃圾。量法：`obj list` → `obj gc` → `obj list`，45 秒窗口內兩次清單的類別數差＝產生的垃圾。

獨佔量測（1118c＝改動前、1118e＝只做液滴重用池），體外射精後再插入的 45 秒：

| 類別 | 1118c | 1118e | 誰產生 |
|---|---|---|---|
| MaterialInstanceDynamic | 2,687 | 未記 | 滴落 |
| BodySetup | 2,687 | 未記 | 滴落 |
| KKAffinePMC | 1,851 | 未記 | 滴落 |
| ProceduralMeshComponent | 836 | 未記 | 滴落 |
| NiagaraComponent | 390 | 未記 | 水槍特效 |
| StaticMeshComponent | 664 | 0 | 液滴 |
| 合計（淨垃圾） | 9,574 | 未記 | |
| 每次 GC 收掉的物件 | 8,035／10,363 | 8,747／9,971 | |
| GC 總耗時 | 缺 | 缺 | |

- **7% 怎麼來**：液滴的 StaticMeshComponent 664 ÷ 淨垃圾 9,574 ≈ 7%；滴落四類合計 8,061 ≈ 84%，加 Niagara 88%。所以只做液滴池，每次 GC 收的物件數不會降（1118e 的 8,747／9,971 和 1118c 同一量級），要動的是滴落。
- **GC 總耗時那格為什麼缺**：這兩趟忘了開 `gc.DumpAnalyticsToLog 1`，game.log 只有收掉的物件數，沒有每次 GC 的分段耗時。之後的量測腳本已把它和 `log LogGarbage Log`、`t.HitchFrameTimeThreshold 15`、`stat dumphitches` 一起開。
- 之後做了滴落的重用池（流下的水滴藏起來重用、地板污漬到 MaxFloorStains 上限時搬最舊那塊重用，MID 留在元件上、BodySetup 在 `bUseAsyncCooking=false` 時沿用）：stage EFps1118g。1118c 對 1118g 的獨佔量測（四類物件數、GC 總耗時、最差單幀、地板污漬目視）**因 C／E／F 整合暫停沒跑**，整合後補。
- Niagara 不做池：會和 OwnedFX 的管理衝突，先不動。
### 2026-11-18 重用池 A/B（ok.Paint.Pool，同一個 stage 交錯量測）

`ok.Paint.Pool`（預設 1）：0 時液滴、滴落與地板污漬回到改動前的「用完就毀、下次新建」，所以同一個 stage（EFps1118h，base `BaseE1118A`）就能 A/B，不必再打改動前的版本，兩版之間也沒有別的差異。獨佔 slot，背景只有 MuMu 模擬器（整機約 11～15%）。順序 0→1、1→0 交錯各一趟；每趟同一張卡（女主 1，衣服 3100，姿勢 1046，體外射精 2005），開 `gc.DumpAnalyticsToLog 1`、`log LogGarbage Log`、`t.HitchFrameTimeThreshold 15`、`stat dumphitches`。

插入期間 45 秒的淨垃圾（`obj list` → `obj gc` → `obj list` 的差）：

| 類別 | Pool=0 第一趟 | Pool=0 第二趟 | Pool=1 第一趟 | Pool=1 第二趟 |
|---|---|---|---|---|
| KKAffineProceduralMeshComponent | 2,022 | 1,932 | 0 | 0 |
| ProceduralMeshComponent | 522 | 853 | 0 | 0 |
| MaterialInstanceDynamic | 2,544 | 2,785 | 0 | 0 |
| BodySetup | 2,544 | 2,785 | 0 | 0 |
| StaticMeshComponent（液滴） | 674 | 668 | 0 | 0 |
| NiagaraComponent | 445 | 441 | 423 | 430 |
| 淨垃圾合計 | 9,210 | 9,922 | 881 | 888 |

Pool=1 剩下的 881～888：Niagara 約 430（這輪不動，要改用引擎元件池，會和 OwnedFX 衝突）、H 面板按鈕一排約 94×4（OKHSceneButton／ButtonSlot／TextBlock／WrapBoxSlot，要先量是不是每次開面板整排重建）、KKSpeechWave 約 82。

GC（量測中自然觸發的那次＋量測剛結束那次；最差單幀是那次 GC 前後 1.5 秒內、名稱裡帶 GC 範圍的卡頓幀）：

| | Pool=0 第一趟 | Pool=0 第二趟 | Pool=1 第一趟 | Pool=1 第二趟 |
|---|---|---|---|---|
| 量測中 GC：收掉物件 | 7,914 | 8,501 | 1,349 | 1,363 |
| 量測中 GC：總耗時 | 31.8 ms | 34.5 ms | 13.2 ms | 11.1 ms |
| 量測中 GC：最差單幀 | 18.7 ms | 23.1 ms | 16.9 ms | 22.9 ms |
| 量測後 GC：收掉物件 | 14,226 | 9,429 | 518 | 513 |
| 量測後 GC：總耗時 | 50.9 ms | 54.4 ms | 17.3 ms | 17.4 ms |
| 量測後 GC：最差單幀 | 61.0 ms | 69.8 ms | 26.3 ms | 30.0 ms |

- GC 總耗時是那次收集各段相加（Reachability、NotifyUnreachable、Purge 的多次 iteration），會分散到幾幀；對 120 FPS（8.3 ms）有意義的是最差單幀那列。
- 量測中那次 GC 的最差單幀兩版都在 17～23 ms，沒拉開：物件少了，但 Reachability（約 4～6 ms，掃整個 16 萬物件）和固定開銷還在。物件多時（量測後那次，P0 9～14k）單幀才拉到 61～70 ms，Pool=1 是 26～30 ms。
- 窗口內 ≥15 ms 的卡頓：P0 329／385，P1 24／191（P1 兩趟差很多，原因沒查）。最差的幾幀（56～107 ms）兩版都有，是按 H 面板按鈕那一刻 Slate 的 Draw Window，和池子無關。
- FPS（每秒 `/fps` 取 8 次的平均，只看方向）：loop／fast／after，P0 113/109/110 與 101/74/90，P1 130/125/127 與 133/103/105。
- 地板污漬：兩版射精後與再插入後同一鏡頭（orbit 90,35,160）各一張，污漬的形狀和位置一樣；image_diff 差最多的那塊是她的身體動作（不同時刻的姿勢），不是污漬。P0 每趟有 500～850 個 ProceduralMeshComponent 垃圾，表示污漬確實到了 MaxFloorStains 上限、在替換，所以 P1 也走到了「搬最舊那塊重用」這條路。

## 一對一完整流程的最差十幀（2026-11-18，EFps1118j＝master 18bf278d5）

量法：`Saved/StreetSocial/Build/EFps1118j.stage`，視窗 1920×1080，獨占（`--need-gb 60`），全程只用 MCP（`game_launch`、`hscene`、`game_exec`、`game_trace_start/stop`），`t.HitchFrameTimeThreshold 15` + `stat dumphitches`，Insights trace（default,cpu,frame）`Saved/Profiling/route_j2.utrace`。流程：開一對一（貞德·Alter）→ 說一句話 → 愛撫分頁 → 站立愛撫 → 摸胸 → 親吻 → 放開 → 體位分頁 → 正常位 → 插入 → 加快 ×2（她自己高潮在裡面，「射在外面」沒出現）→ 事後 → 關閉，共 154 秒。時間是離 trace 開始的秒數；階段由腳本記下的時間點對上。

整段：22,405 幀，p50 6.31、p90 9.71、p99 12.72、最大 303 ms；超過 8.33 ms 的幀佔 19%。這段沒有發生 GC，最差十幀裡也沒有 GC 與 Niagara。

| # | 幀長 | 時間 | 階段 | 主因（GameThread） |
|---|---:|---:|---|---|
| 1 | 303.1 ms | 25.5 s | 點「站立愛撫」後第一次摸 | `OK_HCaressItems` 284 ms：第一次用到時同步生成愛撫道具（他的手等，`FKKAnimatedItem::Spawn`），其中 `KK_PreviewCookedRole` 84 ms，其餘約 190 ms 沒有子 scope（道具開 session、讀 controller 等） |
| 2 | 218.7 ms | 8.7 s | 進場：第一次切到配對狀態 | `KK_PairAdvance` 共 132 ms（`KK_PairNative` 69＋27 ms、`KK_ThighJiggleCloth` 19 ms）＋ H 面板 `OK_HTickWantState` 50 ms |
| 3 | 176.6 ms | 9.1 s | 進場就緒 | **`FPngImageWrapper::Compress` 125 ms**：`OKInteractionMode.cpp` 就緒時的 `high-interaction.png` 證據截圖（`ReportPath` 非空就拍），PNG 在遊戲執行緒上壓縮 |
| 4 | 175.7 ms | 39.9 s | 放開 → 換回 Idle | `OK_HTickWantState` 64 ms（`KK_ThighJiggleCloth` 32 ms）＋ `OKInteractionWidget` 的 `KK_SessionSharedWait` 41 ms |
| 5 | 151.8 ms | 6.5 s | 進場：載入她 | `Sync_RenderingThread` 等 `KK_PreviewSessionBatch` 146 ms（`KK_PreviewPartRange` 88、`KK_CookedRoleParts` 38） |
| 6 | 116.8 ms | 65.8 s | 加快（WLoop） | `OK_HTickWantState` 77 ms：`KK_ThighJiggleCloth` 46 ms、`OK_HTickAhegao` 11 ms |
| 7 | 109.7 ms | 4.7 s | 進場：介面啟動 | `OK_IM_Activate` 35 ms（`OK_Act_Widgets` 21）、`OK_IM_HerLoaded` 15 ms、H 面板 29 ms |
| 8 | 93.9 ms | 9.3 s | 進場後第一個動作 | `KK_NativeAnimation` 80 ms（第一次取樣新的 controller） |
| 9 | 93.8 ms | 4.4 s | 進場：載入她 | `OK_IM_HerLoaded` → `KK_CookedRoleParts` 92 ms |
| 10 | 78.9 ms | 0.0 s | 開一對一的請求 | `OKControl /private` 74 ms（請求本身同步做的開場工作） |

次一級（11、12 名）：9.0 s 的 78 ms（`OK_HTickSounds` 43 ms 第一次載入愛撫喘息 cue，加 `KK_SessionSharedWait` 20 ms）、69.8 s 的 77 ms（又是 `OK_HTickWantState`，`KK_ThighJiggleCloth` 44 ms）。

歸類：
- **每次換狀態都會再來**：`KK_ThighJiggleCloth` 在換狀態那幀花 19–46 ms（#2、#4、#6、第 12 名），流程中出現 4 次，是唯一在進場之後重複出現的。
- **第一次用到才付**：愛撫道具（#1，全程最大）、喘息 cue（第 11 名）、新 controller 第一次取樣（#8）。可以在進場等待時預先做。
- **進場一次性**：#3（證據截圖，正常遊玩不需要）、#5、#7、#9、#10。
- `stat dumphitches` 記到 53 次 ≥15 ms，最大一筆 218.7 ms；#1 的 303 ms 沒寫進 log，所以這張表以 trace 為準。

下一步先不改。要改的話，按收益排的候選是：#3 證據截圖只在跑稽核時拍（或改到背景執行緒壓縮）；#1 愛撫道具在進場等待時預先生成；`KK_ThighJiggleCloth` 換狀態時的重建。每項都要在同一個 stage、同一條流程上做前後對照。

### 修第 1 項：愛撫道具改在背景開（`ok.HScene.CaressPrepare`）

改法：進入愛撫時（讀到 `caress_items.json` 那一刻），在背景執行緒把他的手、手指、舌頭（kind 0–2）的 session 與道具打開，同時讀好每個道具層會用到的 controller 狀態與男方膚色；第一次摸只在遊戲執行緒生成 actor（`LoadSession`），每幀最多生成一件。`FKKAnimatedItem::Spawn` 拆成 `Open`（任何執行緒）與 `Spawn(Source)`（遊戲執行緒），舊的 `Spawn` 等於兩者接著做。`ok.HScene.CaressPrepare 0` 是改之前的做法，用來在同一個 stage 做前後對照。

對照：stage `EFps1118k`，同一路線、同一相機，獨占，先 0 後 1 各一趟（`route_k0`／`route_k1`）。

| | 第一次摸胸那幀 | `OK_HCaressItems` | 其中開道具 | 其中生成 | 全段 p50／p99 | 全段最長 |
|---|---:|---:|---:|---:|---:|---:|
| CaressPrepare 0 | 208.7 ms | 192.2 ms | 99.1 ms | 78.4 ms | 5.93／12.48 ms | 229.3 ms（進場） |
| CaressPrepare 1 | 99.5 ms | 83.2 ms | 0（背景） | 81.6 ms | 5.89／12.60 ms | 198.8 ms（進場） |

- 那一幀少了約 110 ms，剩下的是遊戲執行緒上的 `LoadSession`（建網格、材質），這次沒動。
- 兩趟都只生成了右手（`p_handR`），之後每次 `OK_HCaressItems` 都在 5–8 ms 以內。
- 手的位置兩趟一樣：同一根骨頭 `k_f_mune03L_02`、同一個座標、同一個狀態（`Te_mune_sawari_R`→`Te_mune_D_momu_R`），見兩趟 game.log 的 `Animated item p_handR` 行。這次沒有截圖。
- 第一次量（`route_j2`）同一幀是 303 ms，這次 0 是 208.7 ms；同版本兩趟之間的差就有這麼大，所以只看同一 stage 交錯跑的這兩趟。
- 修後這一幀在 `route_k1` 排第 5（前 4 名都在進場）；最長一幀從這項換成進場的 198.8 ms。

### 修第 3 項：證據截圖改在背景壓 PNG（`ok.Interaction.AsyncShot`，`065d8bc4a`；2026-12-15 量）

改法見 `065d8bc4a`：就緒時的 `high-interaction.png` 仍由引擎在下一次繪製時讀回像素，但改綁 `OnScreenshotCaptured`，把 PNG 壓縮與寫檔丟到 thread pool（先寫 `.tmp` 再搬過去）；`ok.Interaction.AsyncShot 0` 是改之前的做法（引擎在遊戲執行緒上壓 PNG）。

量法：stage `EFps1215a`（`74f7b5cf6`，`--skip-cook --skip-base --skip-patch`，`-PatchDir NH1115.patch`），視窗 1920×1080，獨占（`claim --need-gb 60`，`may-build` 回 go，量的時候整機只有這一個 Unreal、沒有編譯行程），**沒有 trace**，`t.HitchFrameTimeThreshold 15` + `stat dumphitches`。同一個執行檔、同一個遊戲行程裡開關一對一九次：先一次暖機（1，不計），再 0 1 1 0 0 1 1 0。每次開之前 `game_exec ok.Interaction.AsyncShot` 讀回，九次都是設定的值、`LastSetBy: Console`。讀數是 game.log 裡「Shared interaction ready」那行之後 0.3 秒內最長的一幀（dumphitches 的 `Thread Hitch` 行）。

| AsyncShot | 第 1 次 | 第 2 次 | 第 3 次 | 第 4 次 | 位置 |
|---|---:|---:|---:|---:|---|
| 0（改前） | 187.7 ms | 183.6 ms | 182.6 ms | 179.1 ms | 都在就緒後 +0.22 s |
| 1（改後） | 49.3 ms | 18.8 ms | 19.6 ms | 57.5 ms | 49.3／57.5 在 +0.09–0.10 s，另兩次沒有突出的幀 |

- 0 的四次都重現了卡頓（179–188 ms，中位 183 ms），量具有接上；1 的四次都沒有。1 那兩次的 49／57 ms 落在就緒後第一、二幀，不是 0 卡頓的那個位置（+0.22 s），暖機那次（1）也是 +0.23 s 的 47.9 ms，沒有 180 ms 級的幀。那一幀約少 125–165 ms。
- 這段時間其他幀都在 17–21 ms（就緒後幾秒「正在載入」提示還在、兩人剛開始播放），所以 1 的 18.8／19.6 就是一般幀。這不是穩態 FPS 的讀數。
- 檔案：九張 `high-interaction.png` 都寫出來了（`Saved/StreetSocial/Play-20261215T212833/HighInteraction/<id>/`），全部 1920×1080、2.43–2.86 MB，System.Drawing 都能解碼，沒有殘留 `.tmp`。2.86 MB 的兩張正是 1 的 18.8／19.6 ms 那兩趟：她在另一個房間、背景不同（打開看過一張 2.86 MB、一張 2.43 MB 的，內容正常）。所以 1 那 49／57 ms 有沒有是跟著地點走、還是殘留的讀回成本，這九次分不出來；0 的四次全在 2.43 MB 那個地點。

## 2026-11-19 讀卡器行程的 RDG 串行對 1 對 1 的代價（e-fork-2）

讀卡器為了迴避 GPU PageFault，整個行程以 `r.RDG.ParallelExecute=0` 啟動（`Docs/CARD_READER_DREAMGUI.md`），從讀卡器進的 1 對 1 也是串行。量了同一張卡、同一個動作、0 與 2 各兩趟（stage `EFork1119u`，1600×1000，獨佔）：

| 啟動參數 | 趟 | 平均 FPS | 遊戲執行緒 | 算圖執行緒 | GPU | 120 FPS 錯過 |
|---|---|---:|---:|---:|---:|---:|
| `r.RDG.ParallelExecute=0`（讀卡器現行） | 1 | 82.46 | 12.11 ms | 5.05 ms | 3.51 ms | 31.3 % |
| 同上 | 2 | 87.08 | 11.47 ms | 4.60 ms | 3.40 ms | 27.4 % |
| 不設（引擎預設 2） | 1 | 87.72 | 11.39 ms | 4.26 ms | 3.12 ms | 26.9 % |
| 同上 | 2 | 84.56 | 11.82 ms | 4.43 ms | 3.48 ms | 29.5 % |

平均 84.8 對 86.1 FPS，差約 1.5 %，在趟與趟的雜訊內；遊戲執行緒 11.4–12.1 ms 是瓶頸，串行只讓算圖執行緒多約 0.5 ms。街區進的 1 對 1 是另一個行程，不受影響；量 120 FPS 時用街區那條路徑，或注意讀卡器行程的算圖執行緒多這 0.5 ms。
