# 很大的原作场景卡：冷开变快（2026-11-18，F 树，f-studio-ui）

使用者要求：「能快速读取 `E:\OpenKoikatsu\ref\很大的卡`」。那六张 PNG（130–615 MB）**不是角色卡，是原作 KStudio 场景**
（IEND 后面是场景版本 `4.2`／`1.0.4.2`、ColorCorrection、camera…），在 OK Studio 里走「导入原作场景」那条路。
样本复制在 `F:\OpenKoikatsu\Saved\BigCards\`（本机，不进版控）。

## 63-2.png（4 角色、395 物件、365 MB 场景 JSON）的冷开分布（改前）

| 阶段 | 秒 |
|---|---:|
| 场景导出（Rust）＋解析 JSON | 约 9.4（导出 5.0 —— JSON 超过 64 MB 缓冲区，**导出跑了两次**；解析 2.8） |
| 4 个子行程转 OK 卡，**全部失败** | 9–11.5 |
| 失败后回到本行程依序**再转一次，同样失败** | 约 19 |
| 之后的建构（`build_ms`） | 4.5–6.5 |

转卡失败的原因：这几位角色用到的 zipmod 不在基础库、F 机器上也没有（`[makise]zzz-ling`、`taka_co_panst_02` 等），
`ok-extract` 回报 `the OK card lacks N thing(s) ...`。那是**对这张卡、这份库、这棵 mods 树的确定结论**，同一次转换在
本行程再跑一次只会再说一次。角色最后都以原作卡开启。

## 第一处（已改、已量）：子行程判定「缺资料」的卡，本行程不再重转

`OKStudioImport.cpp`：`ConvertCardsInWorkers` 把「exit 1 且输出含 `the OK card lacks`」的卡记进
`CardsUnconvertible`（带那行结论），走树时直接拿结论当 note，只保留「场景旁边有 mods 资料夹」那条重试。
其他失败（崩溃、被杀）照旧回本行程重转。关闭开关：`OK_NO_UNCONVERTIBLE_SKIP=1`（回旧行为）。
另外加了一行 log：`import scene export X s, JSON Y MB parsed in Z s`。

**A/B**（同一执行档、开关切换、交错两轮、冷开＝全新行程第一个场景、`OK_NOCACHE=1`、`RAYON_NUM_THREADS=8`、
F 树 `8bf22542f` ＋ 未提交的改动、编辑器 `-game`、`OKStudio.ProfileSceneLoad 1 exit`）：

| | 第 1 轮 `ready_ms` | 第 2 轮 | 中位数 |
|---|---:|---:|---:|
| 旧（`OK_NO_UNCONVERTIBLE_SKIP=1`） | 41 409 | 42 553 | **41 981** |
| 新 | 24 347 | 24 659 | **24 503** |

**−41.6%（约 −17.5 s）**。`load_call_ms` 旧 36.9／37.2 s → 新 17.8／18.5 s。
开关确认真的在切：每趟日志的 `opened ... in` 旧 36.6／36.8 s、新 17.5／18.1 s。
这个收益只在「卡缺 mods」的机器上有（使用者给测试者的环境正是如此）；卡能转成功的机器上行为不变。

## 缺 zipmod 的角色照样转成 OK 卡（`6059c50f8`）

使用者要求：缺的部件不显示，身体一定要显示，有模型没材质就用预设材质。转卡时「只有本机没有的 zipmod 才补得上」的缺口
不再让整张卡失败：照样写出 OK 卡、记进 `okAb` 区块，严格开卡接受它们。关闭开关 `OK_STRICT_CONVERT=1`。

六张场景的 38 位角色全部转成（CLI `--oklib card-outfit`，outfit 0）：

| 场景 | 角色 | 每张略过的部件 |
|---|---:|---|
| 63-2 | 4 | 2–6 |
| 2026_0221_1637_17_768 | 5 | 4–15 |
| 65 | 3 | 4–6 |
| SD42 full | 10 | 2–6 |
| [EveKaczmarek] Evelyn on Top | 8 | 1–9 |
| 認識阻害おじさんvs授業中ギャル（TimeLine） | 8 | 3–6 |

改之前这 38 张全部转卡失败。OK Studio 实际导入 63-2：4/4 角色转成 OK 卡、身体完整、缺 zipmod 的头发等不显示
（`Saved/Reports/scene-load/big63-absent_63-2_pass0.png`）。

## 第二处：贴图搬出场景 JSON（`4a07d42fa`，CLI 与 UE 端都已量）

63-2 的 365 MB JSON 里 359 MB 是 MaterialEditor 道具贴图的 base64 PNG（200 处，去重后 270 MB）；
SD42 full 是 142 MB base64、去重后 15.5 MB；65 是 130 → 46.5 MB。

- `studio_scene.rs`：`export()` 结尾 `texture_edits_to_files`：每张不同的贴图写成卡目录里的 `mat_<sha256 前 10 位元组>.png`，
  JSON 的 `text` 换成 `file`。关闭开关 `OK_SCENE_TEXTURES_INLINE=1`。附 `unbase64` 与往返测试。
- `OKStudioImport.cpp`：读 `file`，每个档案只编码一次 base64 进 `Edit.Text`（文件格式不变），读完删掉那些档案。

预期拿掉「导出跑两次」与大部分 JSON 解析（63-2 约 5 s）。

**CLI 导出 A/B**（同一执行档，`OK_SCENE_TEXTURES_INLINE=1` 对照，各一趟）：

| 场景 | 内嵌 JSON | 档案版 JSON | 写出的贴图档 | 导出 ms 内嵌 → 档案 |
|---|---:|---:|---:|---:|
| 63-2 | 347 MB | 3 MB | 143 | 3610 → 4150 |
| 65 | 297 MB | 2 MB | 41 | 3231 → 3491 |
| SD42 full | 144 MB | 8 MB | 7 | 1530 → 1417 |
| Evelyn on Top | 20 MB | 0.3 MB | 10 | 2695 → 2399 |
| TimeLine | 34 MB | 1 MB | 10 | 689 → 725 |
| 2026_0221 | 4 MB | 0.1 MB | 1 | 1708 → 1628 |

Rust 导出本身差不多（写档多 0.3–0.5 s）；省下的在 UE 端：JSON 不再超过 64 MB 缓冲区（不再导出两次），也不必解析几百 MB。

**正确性**：六张场景两种 JSON 去掉贴图栏位与输出资料夹之后**逐位元组相同**；452 处贴图引用，每个档案重新编成 base64
都与内嵌版本的文字完全相同（含 JPEG 贴图，副档名一律写 `.png`，UE 端按内容辨识格式）。

**UE 端导入 A/B**：同一执行档，交错两轮；`OK_SCENE_TEXTURES_INLINE=1` 是旧行为。冷开，`OK_NOCACHE=1`，
`RAYON_NUM_THREADS=8`，F 树 `fe70e946e`（整合 #16 之后）。量测时机器上**还有另一个 Unreal**（e-fork-2 的读卡器），
所以绝对数字偏高、`build_ms` 抖动大，请看同轮的差值。

| 场景 | | 导出＋解析 s（两轮） | `load_call_ms` 中位数 | `ready_ms` 中位数 |
|---|---|---|---:|---:|
| 63-2 | 内嵌（347.7 MB JSON） | 6.38+3.12／5.38+3.05 | 22 689 | 27 894 |
| 63-2 | 档案（3.6 MB JSON） | 3.94+0.23／3.01+0.13 | **18 420** | **25 112** |
| 65 | 内嵌（297.3 MB JSON） | 4.57+2.67／4.53+2.59 | 21 960 | 33 781 |
| 65 | 档案（2.6 MB JSON） | 2.76+0.10／2.39+0.09 | **18 903** | **31 855** |

导出＋解析：63-2 约省 5.3 s，65 约省 4.5 s。`load_call_ms` 各省 4.3／3.1 s，`ready_ms` 各省 2.8／1.9 s。
`ready_ms` 少省的那一截，是两轮 `build_ms` 的抖动（65 档案版第 1 轮 14.2 s，其余 11.7 s 左右）。
开关确认真的在切：每趟日志 `import scene export ... JSON X MB` 的 X 是 3.6／2.6 MB 对 347.7／297.3 MB。
两种都是 4/4、3/3 角色转成 OK 卡（`import converted`）。

## 其余五张场景进 OK Studio（实拍，`cf87fee50` 的建置，1920×1080）

冷开，`OK_NOCACHE=1`，每张一个全新行程。截图在 `F:\OpenKoikatsu\Saved\Reports\scene-load\big-look<N>_<场景>_pass0.png`
（建好的成品）与 `..._loading.png`（建构中第 40 帧）。

| 场景 | 角色转成 OK 卡 | 子行程转卡 s | `ready_ms` |
|---|---:|---:|---:|
| 2026_0221_1637_17_768 | 5/5 | 18.9 | 25 783 |
| 65 | 3/3 | 14.7 | 29 646 |
| SD42 full | 10/10 | 23.0 | 34 643 |
| [EveKaczmarek] Evelyn on Top | 8/8 | 16.8 | 24 363 |
| 認識阻害おじさんvs授業中ギャル（TimeLine） | 8/8 | 19.3 | 30 198 |

五张成品都看得到角色身体和场景（道具、背景、文字看板）。卡片引用、但本机没有的 zipmod，它们的部件不显示，
这是照使用者 2026-11-18 的决定：「部份沒有成功的元件就不顯示 但身材一定要顯示」。缺的多数是头发，所以角色是光头。
根因是本机没有那些 zipmod：F:、C:\portable\KoikatuSunshine、D:、E: 都找不到（抽查 4 个），
基础库 `sources.okidx` 只记了路径，所以转卡时没有资料可以封进 OK 卡。要补齐，只能拿到那些 zipmod 再重转（`okId` 不变）。
33 张 OK 卡各缺哪些部件（`okAb` 区块原文）整理在协调者的共享笔记 `f-studio-ui-okab-missing-parts-20261118.md`，
约 40 个 zipmod，最常见的是 `[dale] ecchange v1.5`、`[makise]zzz-ling`、`[xne]swimset01`。

**别把两种「缺」混在一起：**

- **转卡时就没有的部件**（这 33 张卡）：卡一产生就没有那些资料，缺口记在 `okAb` 区块里。
  这种卡在任何机器上开都一样缺，和那台机器有没有原作游戏无关。补法是拿到 zipmod 重转（`okId` 不变）。
  测「没有原作游戏的电脑能不能开 OK 卡」时，这些卡缺部件不能算成「没有游戏就开不了」。
- **开卡时才缺的部件**：卡里有资料，却开不出来（严格开卡回报缺口，而且那条缺口不在卡的 `okAb` 里）。
  这才是 bug，违反 OK 卡自带资源的契约。
载入中那张显示 Slate 载入框（「載入場景」、进度条、「已建 n / 共 n 個物件」）。
SD42 另外用 1024×576 窗口开一次，载入框完整没被裁掉（`big-small-sd42_SD42 full_loading.png`）。
那次的建构阶段场景名是空的，因为匯入的场景在存档前没有自己的档名；已改成沿用匯入时的场景名。
量的时候机器上同时还有别的 Unreal（slot 机制下另一格），`ready_ms` 只能当参考。

## 还没看的

- `character_open_ms` 约 9.8 s（以原作卡开那 4 位角色，在 worker 上）。
- `OKSceneActor.cpp` 的 `EditTexture`：改成只解码一次、快取键改用 CityHash，并加了 `OK_EDIT_TEXTURE_OLD=1` 关闭开关。
  代码已在 `496dabade`（共用工作树被一起提交）。63-2 冷开交错 A/B 三轮（机器上同时有别的 Unreal）：

  | | `build_ms` 第 1／2／3 轮 | `ready_ms` 第 1／2／3 轮 |
  |---|---|---|
  | 新 | 7 269 / 7 755 / 5 878 | 27 224 / 33 135 / 23 750 |
  | 旧（`OK_EDIT_TEXTURE_OLD=1`） | 6 236 / 9 500 / 5 462 | 25 566 / 29 180 / 21 439 |

  **量不出差别**：同一模式轮与轮之间就差 2–4 s，比 63-2 那 143 张贴图省下的解码时间大得多。
  改动保留，开关也还在，但不能写成「变快了」。第 2 轮两边的成品截图（`etx-63-new-2_63-2_pass0.png`／`etx-63-old-2_…`），
  动画时刻不同，不能逐像素比；看得到的 MaterialEditor 贴图（左上角的文字看板）两边一致。

## 2026-11-19：这份的降级标注

完整的自查与规矩写在
[OK_STUDIO_SCENE_LOAD_PERF_20261117.md](OK_STUDIO_SCENE_LOAD_PERF_20261117.md) 的
「2026-11-19：照量测标准自查」那节，这里只标这份自己的两处。

- **「`load_call_ms` 中位数／`ready_ms` 中位数」那张表：`n=2`，不该写中位数。** 两个点没有中位数。
  表里那一栏请读成「两轮各一个值」，原始值就在左边「导出＋解析 s（两轮）」同一列的格式里；
  **以后 n<3 一律直接印原始值与 n，不印中位数、平均或幅度百分比。**
- **这份的 A/B 仍然可用**，而且是目前最硬的一组：同一执行档、交错两轮，**并且有开关真的生效的正面迹象**
  （每趟日志 `import scene export … JSON X MB` 的 X 是 3.6／2.6 MB 对 347.7／297.3 MB）。
  要看的是**同轮差值**，不是绝对值——量测时机器上还有另一个 Unreal，绝对数字本来就偏高，这点原文已经写了。
- 「同一执行档」目前仍是**断言**：那时还没有 `batch_header.json`。以后每趟写表头，它才变成证据。

## 2026-11-27：光頭的 14 張卡重轉好了（F 組 f-yvonne）

- **上面「本機沒有那些 zipmod」不對。** 2026-11-27 全盤列出 14 774 個 zipmod，`UserData/Studio/scene` 裡帶 `okAb` 的 14 張卡（63-2 四張、SD42 full 十張）缺的 14 個 zipmod 全都在 `D:\KoikatuSunshinezz\mods`（多數另有一份在 `D:\ModpackStage\KKS\mods`）。11-18 只找了 `D:\KoikatuSunshine`、`C:\portable\KoikatuSunshine`、E:、F: 四處，抽查 4 個。
- 光頭與缺件一一對得上卡內 `okAb`：Belle（63-2 #62／#198）缺 `[makise]zzz-ling.zipmod` 2 個部件就是她的頭髮；SD42 有 3 張缺 `[V-Katsu]Clothes and Hair - Part 1` 的 `vhair02_b/f_02`、3 張缺 `[makise]nv zhu`；其餘是衣服、襪子、紋理。不是配種那條的三個原因（overlay 路徑當 key、子卡 guids 答案、HairDeck 捐贈部件）：那些是開卡時找不到卡內有的資料，這裡是卡一做出來就沒有那些資料。
- 修法：同一個場景匯入用的指令（`--oklib card-outfit <遊戲> <基礎庫> <卡> <輸出> <服裝> <執行緒>`），遊戲根換成 `D:/KoikatuSunshinezz`，每張照場景裡的服裝重轉。腳本與紀錄：`Saved/Reports/okab-reconvert-20261127/`（`reconvert.lua`、`reconvert.txt`，原卡備份在 `backup/`）。
  - 輸入要是**去掉 ok* 區塊但留著 `okId` 的卡**：直接給 OK 卡，封卡時會把輸入原本的 `okAb` 原樣帶進新卡（`seal` 的 `known = absent_parts(card)`），缺口照舊；全部去掉又會算出新的 `okId`（`keep_identity` 只在輸入帶 `okId` 或 `okLb` 時沿用）。這兩種都試過，結果都沒換卡、已還原。
  - 結果：14 張 `okId` 全部不變、`okAb` 全部消失，卡變大（例如 SD42 char_1775 9.1 → 48.7 MB）。char_1273 第一次重轉仍留 2 個缺口，同一個指令重跑就沒了，原因沒查。
  - `Tools/ok_cards.lua verify`（每張一個新行程、無快取、每套服裝嚴格開卡）：14 張 0 失敗；6 套服裝有 minor 提示（`bra`／`bottom` 指名 99999999），不算失敗。
  - 實拍：SceneEditor 開 63-2，資源檢查「0 項缺件」（`Saved/OKStudio/mcp_ui/okab-after-63-2.png`），Belle 有頭髮與衣服（`okab-after-63-2-loaded.png`）；修前同一畫面資源檢查 4 項缺件、Belle 光頭（`okab-resources-63-2-win.png`）。
- **同一批判斷下轉出的其他卡**（全樹掃 `okAb`：`Content/CharacterCards` 0 張，`UserData` 32 張，清單 `Saved/Reports/okab-reconvert-20261127/userdata_okab.tsv`）：
  - `UserData/Studio/import/` 的 30 張（63-2、65、SD42 full、2026_0221_1637_17_768、Evelyn on Top 的匯入快取；重開同一張原作場景時會沿用）不知道當初用哪套服裝，改用 `--oklib card` 轉全部服裝（`reconvert_list.lua`，原卡在 `backup_list/`）：30 張全修好，`okId` 不變。缺的 zipmod 全在 `D:\KoikatuSunshinezz\mods`（中文檔名的五個要用 PowerShell 才找得到，`cmd dir` 列出來是亂碼）。
  - `ok_cards.lua verify`（已加 ABSENT 判定）對這 30 張加上場景的 14 張：44 張 0 失敗、0 張 ABSENT。另有 21 套服裝列出沒有來源的物件，其中 severe 6 套：2026_0221 的 `char_170`、`char_363` 服裝 1／2／4 指名 `hair_accessory:200560`，沒有任何 zipmod 提供（服裝本身指名缺件，不是 `okAb`），沒處理。
  - `UserData/okbreed/` 的 2 張配種卡沒重轉：缺的 `[jq][b2.3]lan_head_v1.0.zipmod` 全盤都沒有；另外三個九泉 zipmod 在 `D:\KoikatuSunshinezz\mods\Sideloader Modpack`。配種卡帶遺傳資料，交給配種那條線決定怎麼重做。
  - `Saved/` 下另有 117 張帶 `okAb` 的卡，是測試與轉換的中間產物，沒動。
- 以後碰到 `okAb`：先用 Studio 的資源檢查（U280）或 `okAb` 區塊看缺哪些 zipmod，再全盤找那些檔名（不要只抽查幾個資料夾），找得到就照上面的方法重轉。


## 待辦（2026-11-27 留下，都是**缺來源**，不是 `okAb` 轉卡缺件）

兩件都要「找到那個 mod，否則就是開不出來」，不能靠重轉或改程式補。

| 卡 | 缺什麼 | 現況 | 歸屬 |
|---|---|---|---|
| `UserData/okbreed/` 的 2 張洛天依配種卡（`…luo_tianyi_2024_7001.png`、`…_7002.png`） | `[jq][b2.3]lan_head_v1.0.zipmod`（頭模） | 全盤找過（D:、C:\portable、E:、F:，PowerShell Unicode 搜尋）都沒有；同卡另缺的三個九泉 zipmod 在 `D:\KoikatuSunshinezz\mods\Sideloader Modpack`。配種卡帶遺傳資料，不能用一般 `--oklib card` 重做 | 配種線（f-breeding） |
| `UserData/Studio/import/2026_0221_1637_17_768_b0af0c56_cards/char_170.png`、`char_363.png` | 服裝 1、2、4 指名 `hair_accessory:200560`，沒有任何 zipmod 提供（`ok_cards.lua verify` 的 outfit-gaps 判 severe） | 卡片本身指名的物件不存在，重轉也一樣；那幾套服裝少那個頭髮配件 | 找到提供 200560 的 mod 後重轉 |


### 2026-11-28：配種那一列已結案，`lan_head` 其實不需要存在
重新量過（HEAD，F 樹）：那兩張卡是 **11-27 兩個修之前** 配出來的，`okAb` 記的是那一次配種看不到的東西，不是這台機器真的少了什麼。
- `c17bbe570`（`gamefs` 的 overlay 對同檔名、`names` 相同但在別的資料夾下的條目做別名回退）與 `939e93350`（`tree_answers::lookup_covered` 精確命中也要做聯集）之後，母卡 pack 裡的那些部件查得到了。
- 用同一對父母、同樣的種子 7001／7002 重配：`ok_cards.lua verify UserData/okbreed` 從「44 cards, **2 failed**」變成「44 cards, **0 failed**」，兩張都沒有 `okAb`；`--oklib hair-check` 兩張都 ok（頭髮是 `hair_a_0`／`hair_b_1` 配件，29845 tris）；`strict-check` 無輸出、exit 0。
- 父母自己都是乾淨的（`verify` 兩張 ok、沒有 `okAb`），所以資料一直都在卡裡，只是舊的那次配種透過「只用路徑當 key」的 overlay 看不到。
- 剩下的 `OKGAPS severe`（服裝 5 的 `top:3185 bottom:3186`，7002 另有 `shorts:1234`）是**父卡 `luo_tianyi_2024` 自己就缺**的（它自己服裝 5 缺 `top:3185 bottom:3186 shorts:1234 gloves:3188 accessory:1005 accessory:3120`），按 `OKBREEDGAPS` 的規則「子女只能缺父母也缺的」，這是對的，不是配種的洞。`breed_hair_sweep.lua -Pair lan.png,luo_tianyi_2024.png` 新配的子女也是 `OKHAIRCHECK ok` ＋ `OKBREEDGAPS ok`。

所以**不要再去找 `[jq][b2.3]lan_head_v1.0.zipmod`**：它沒有也開得出來。以後碰到配種卡報 `okAb`，先確認它是不是在這兩個修之前配的，重配一次再說。（`char_170`／`char_363` 的 `hair_accessory:200560` 那一列不變，那是卡片指名的物件真的沒有來源。）
