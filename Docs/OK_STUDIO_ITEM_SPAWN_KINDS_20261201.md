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

## 那 16 s 在哪：量完之後，共享这一刀不值得做

重复率支持共享（50 种 mesh 对 5867 次 spawn），但**成本不在共享能拿掉的地方**。在 `LoadSession`
里逐段加计时（`KKPreviewLoadProfile.h`，默认关、关着时一次时钟都不读），同一趟 `item_spawn_load_ms`
17 300 ms 的组成：

| 段 | ms | 每部件（5908 个） | 是什么 |
|---|---:|---:|---|
| `load_part_range_ms` | 11 605 | — | 建部件的回圈，下面六段相加 11 544，收口 |
| ├ `part_tail_ms` | **5 716** | 0.97 ms | ApplyPartMaterial 之後：tagging、skel／GPU 路径、mouth slots |
| ├ `part_head_ms` | 2 663 | 0.45 ms | 从 session 取出部件、名字／角色／各种 flag |
| ├ `part_setup_ms` | 2 728 | 0.46 ms | 贴图与材质输入（含 `component_ms` 474：建元件、attach、register） |
| ├ `part_material_apply_ms` | 245 | 0.04 ms | `ApplyPartMaterial` |
| ├ `mesh_section_ms` | **147** | 0.02 ms | `CreateMeshSection`——**共享几何能省的就只有这个** |
| └ `part_geometry_ms` | 45 | 0.008 ms | session 的顶点转成 UE 的阵列 |
| `load_cooked_role_ms` | 4 049 | 0.69 ms／道具 | `OKPrepareCookedRole`（共用 parent 那条路） |
| `load_finalize_ms` | 994 | — | |
| `load_setup_ms` | 934 | — | toon shadow 目标、capture、骨架等 |

材质与贴图**本来就已经共用**：5908 个部件只建了 **181** 份材质、**8** 张贴图
（`OKFindEqualMaterialGraph`：只差参数的 graph 共用一份 material，各自给 MID）。

所以：
- **共享 mesh 的上限是 147 ms**（ready_ms 的 0.2%），而代价是一个会静默画错的快取键。不做。
- **共享材质／贴图已经做掉了**，没有第二次可以做。
- 成本是**分散的每部件工作**（头 0.45＋尾 0.97＋setup 0.46 ≈ 1.9 ms／部件），没有单一热点。

### 顺手证伪的两件事

1. **「每部件的除错日志」不是主因。** 一趟场景载入写 85 000 行 LogTemp／11 MB（每部件约 14 行），
   但同一个建置交错跑 `-LogCmds="LogTemp off"`（UE 的 `UE_LOG` 先查抑制再求值参数，所以连 CRC 都不算；
   确认：85k 行 → 2k 行、`OK part png` 0 行）只省 `load_part_range_ms` 687 ms、`ready_ms` 1.3 s。
   那条会对四张来源图各做一次整张 CRC32 的 identity log 仍然关到了 `OK_PART_IDENTITY_LOG=1` 後面
   （它是最贵的一行，留着也没好处；要查 batch-order 回归时设环境变数就回来）。
2. **我自己量错过一次，写在这里免得下次再信那个数。** 第一版把
   `FOkCardProfileScope IdentityScope(...)` 直接放在回圈 body 里、没有自己的区块，析构要到**整个
   iteration 结束**才跑，於是它报了 9 472 ms——那其实是「identity log 之後的全部工作」。
   RAII 计时器一定要自己的 `{}`，或者用 `FOkCardProfilePhase` 在该结束的那一行 `Stop()`。

### 下一个人要动的话

剩下的是 `part_tail_ms` 5.7 s 与 `part_head_ms` 2.7 s，各约 1300 行、没有单一热点；以及
`load_cooked_role_ms` 4.0 s（`OKPrepareCookedRole`，道具走的是共用 parent 那条路）。
这三块都在读卡器也走的同一条路上，动之前要先在**那一段里面**再做一轮归因，不要凭这份表就下刀。

## 第三轮：「道具要不要做这些工作」——答案是「这些工作有一半是同一个问题问了 11.5 次」

协调者要的分类是「角色才需要／道具也需要」。读完 `part_head`、`part_setup`、`part_tail` 三段，
实际情形不是「道具在替角色做事」：`part_tail` 整段是一长串 `if (Comp && !bBody && !bFaceDraw && ...)`，
那是**道具自己的** shader 家族分派（mod 材质、HarvexARC/XRay、Unlit/Glitch3DProjection、
StylizedWater、FX/MirrorReflection、Particles/Additive、sun visible、stage effect、skybox、modulate、
outline、draw order）。角色才需要的段落（嘴型 slot、眼／脸、skel、头发、body alpha mask、native skin）
都有自己的条件，方块进不去。

真正的成本是**问法**：

| 量到的 | 数 |
|---|---:|
| `shader_name_calls` | **67 677**（5908 个部件，平均 **11.5 次／部件**） |
| `shader_name_ms` | **9 975**（147 µs 一次） |
| `metadata_json_calls` / `_ms` | 85 343 / 4 773 |
| `metadata_bytes` | **246 509 947**（为了读一个字串，取并 parse 了 **246 MB** JSON） |
| `material_value_calls` / `_ms` | 110 882 / **74**（直接 FFI，便宜） |

`FOkSession::MaterialShaderName(i)` 的实作是：`MaterialMetadataJson(i)`（两次 FFI 取大小与字节、
UTF8 转换）＋ **`FJsonSerializer::Deserialize` 整份 metadata**，然後读 `material.shader` 一个字串。
而一个部件的路径上有 **21 个呼叫点**（head 3、setup 7、tail 11），每个判断都重新 parse 一次。

同一趟的三段是 head 2 924＋setup 3 058＋tail 6 196 = 12 178 ms，
**其中 9 975 ms（82%）就是这一个查询**；整个 `item_spawn_load_ms` 19 298 ms 的 **52%**。

`load_cooked_role_ms` 4 581 的组成：`role_instance_ms` 3 201（每部件 0.54 ms 的 MID）、
`role_parent_ms` 240、`role_texture_ms` 116。那是每个部件真的需要的材质实例，不是重复提问。

### 所以下一刀不是「跳过道具不需要的工作」

跳过要承担「跳过条件写错就静默画错」；而这里**什么都不用跳过**：
把 `MaterialShaderName(i)` 在一个部件的迭代里问一次、存成局部变数再用，答案一字不差，
画面零风险，而且**读卡器走同一条路，会一起变快**（不是拿场景的秒数换开卡变慢）。

要确认的只有一件事：一个部件的迭代**之内**，session 的 material metadata 会不会被改掉
（例如 `ApplyPartMaterial` 之後有东西写回 session）。会的话局部变数就不能跨越那个点，
得分成「改之前」与「改之後」两个值。这要读码确认，并且用毒化测守住：
刻意让两处读到不同的 shader 名字时，守门测必须 FAIL。
