# OK Studio：场景卡的 5867 个道具是几种型号（2026-12-01，F-sceneload）

先量不改。题目：`item_spawn_ms`（约 18 s）值不值得为它动共用码 `Plugins/KKUnityBundle`。
判准是重复率：5867 个 spawn 里有几种不同型号——重复率高，共享 mesh／material 的上限就大。

## 数字（`koikatu_cs0003420_2.okscene`，8806 物件／5867 道具，冷开）

| 量的东西 | 数 | 平均重复 |
|---|---:|---:|
| 实际 spawn 出来的道具 | **5 867** | — |
| 不同的来源模型（`model|prefab`） | **50** | **117 ×** |
| 不同的开启结果（模型＋改变 mesh 的建置选项：FK、Material Editor 的 shader／renderer、bone override） | **50** | 117 × |
| 不同的外观（再加 spawn 时套的颜色与材质参数） | **158** | 37 × |

最多的几种（型号：重复次数）：cube00 **1 387**、cylinder00 607、kihon37c 572、kihon37 512、
kihon35 512、kihon15c 310、trapezoid02 225、p_acs_meka_i 187。光第一种就占全部 spawn 的 24%。

「不同的开启结果」等于「不同的来源模型」（都是 50），表示这张场景没有任何道具是靠 FK 或
Material Editor 改过几何的——5867 个开启里，每一种模型的建置输入完全相同。

## 这 18 s 里有多少是共享能碰的

`item_spawn_ms` 拆成两半（计时加在 OKStudio 自己的 `SpawnPreview` 里，没有碰共用码）：

| 字段 | ms | 每个道具 | 是什么 |
|---|---:|---:|---|
| `item_spawn_ms` | 17 970 | 3.06 ms | 这一段的全部 |
| └ `item_spawn_actor_ms` | **1 367** | 0.23 ms | `World->SpawnActor` 与 actor 设定——每个道具都要一个，共享不掉 |
| └ `item_spawn_load_ms` | **16 359** | 2.79 ms | `AKKPreviewActor::LoadSession`：建 mesh、材质、贴图——**这才是共享能省的** |

同一趟 `ready_ms` 65 675 ms，所以能碰的是 **16.4 s／25%**；上限（50 次 LoadSession 取代 5867 次）
几乎就是这 16.4 s，但真正要做出来还得处理 158 种外观的材质参数（共享 mesh 之后每个道具仍可能要
自己的 material instance）。

## 这些数字从哪里来，怎么确认数的是 spawn 真正建的

两条互相独立的路径给出同一组数：

1. **程式里数**：计数就放在 `SpawnPreview` 回传了 actor 之后（`BuildObject` 的 Item 分支），
   一个成功 spawn 记一次，所以它数的正是 `item_spawn_ms` 计到的那些 spawn，不是文件里有几个物件。
   这一趟 `spawns` = **5867** = `items` = `gate_opens`（开启次数），三个数对上。
2. **离线从场景档数**：直接读 `koikatu_cs0003420_2.okscene`（JSON），数 item 的
   `(group, category, no, model, prefab)` → 5867 个 item、**50** 种；再加 `colors`／`patterns`／
   `materialEdits`／`emission*` → **158** 种，最大的几种是 1228、572、512、512、237、176，
   与程式里 `top_visuals` 完全一致。

统计只在 `ok.Studio.SyncDetailTimers` 开着时累计，关掉时一个字串都不建。

## 还没做的与注意

- **没有动共用码**，也没有实作任何共享；这份只是量。
- 这台今天的基线本身有波动：同一个建置连跑两趟 `ready_ms` 是 78 404 与 65 675 ms
  （第一趟是开机后第一次开，OS 快取冷）。要拿 `ready_ms` 做 A/B 的人先跑暖机趟。
  11-20 当时是 62 735 ms，中间 11 天别组的改动没有重新归因。
- `ok.Studio.ItemOpensAhead` 调高这条已经否掉：11-17 量到 8 个同时开启峰值 16.5 GB，
  低配 16 GB 的目标不容许拿记忆体换 1 秒。
