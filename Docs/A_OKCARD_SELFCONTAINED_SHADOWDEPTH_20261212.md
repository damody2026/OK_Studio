# 【自带一切被破坏】同一张 OK 卡在**有遊戲**与**没遊戲**时显示不同（A 线，2026-12-12）

这是一笔**交付**，不是一个待查：它违反的是使用者的硬规定。

## 它违反的那一条

AGENTS.md 与使用者的硬规定：**OK 卡自带一切** ——
「OK 卡（`--oklib card`／`cards` 转出的 APNG）**不需要遊戲与 zipmod**；转卡时用到的遊戲设定也录在卡内」；
而「卡片没录到的 mod 答案走基础库的点查询」。
⇒ **所以一张 OK 卡的外观不该取决於开卡那台机器上有没有装遊戲。**

## 实际发生的事（三处读碼，全部可重跑）

```
`session.rs:4747`        shadow_depth: crate::configured_shadow_depth(none)
`material_editor.rs:500` pub(crate) fn configured_shadow_depth(game_root: &Path) -> f32 {
`:501-507`                   读 game_root/UserData/config/system.xml 的 <shadowDepth>
                             .unwrap_or(**0.26**).clamp(0.0, 1.0)
`:508`                       1.0 - studio_depth
`ffi.rs:2155`            shadow_depth: sess.shadow_depth      ⇐ 一个 session 级的值，复制到每一个部件的 OkMeshView
```

而 UE 那一侧把它用成 `_ambientshadowG` 的 alpha：

```
`KKRuntimeSharedMaterial.cpp:430`
  if(OKNameIs(U.Name,"_ambientshadowG")){
    V = Scene.Ambient;
    if(const auto* X = P.Values.Find("_ShadowDepth")) V.A = Scene.StudioShadowGlobals ? X->X : 1 - X->X;
    if(!Scene.EnableShadows && Recipe != KoikanoSkin) V.A = 1;
```

⇒ **所以 `shadow_depth` 会改变画面**（它进到一个被逐像素算式读的 uniform；
而 `ForgeSkinProgram.inl:254-265` 的两分支混合以 `w` 为参数，分界在 `w = 0.5`）。

## 於是

| 开卡的机器 | `shadow_depth` | 结果 |
|---|---|---|
| 装了遊戲，且 `system.xml` 有 `<shadowDepth>` | `1 − 使用者的值` | 跟着那台机器的设定 |
| 装了遊戲，但没有那个设定 | `1 − 0.26 = 0.74` | 缺省 |
| **没有遊戲**（OK 卡该能单独开） | **`1 − 0.26 = 0.74`** | 缺省 |

⇒ **同一张 OK 卡，在两台机器上可以得到不同的 `shadow_depth`，而那会改变画面。**
⇒ 而这个值**既没有录进卡内**（不在 `okLc`／`okLt`），**也不是基础库答得出的目录答案** ——
它是一个**从开卡那台机器的遊戲设定读来的输入**，而那正是「自带一切」要排除的东西。

## 限定（本线没有量的东西）

- **本线未量画面幅度**：要一个「有 `system.xml` ／ 无 `system.xml`」的对照趟才有数字。
  ⇒ 而幅度的上界可以从那个混合式子推：`w` 从 0.74 到别的值，`r5` 在 `1−(1−w)(1−C)` 上移动
  （`w > 0.5` 那一支），所以**幅度取决於使用者的 `<shadowDepth>` 离 0.26 多远**。
- **而当 `EnableShadows=False`（现在的产品预设）时，`V.A` 被强制成 1** ⇒
  **⇒ 在现在的预设下，这个差异对 `Recipe != KoikanoSkin` 的部件是**被掩盖的****；
  ⇒ **⇒ 所以它会在「翻 `EnableShadows`」之後**才显露出来** ⇒ 那两笔交付是**耦合**的，要一起讲。

## 可能的修法（形狀，未落碼，而範围是协调者的）

1. **把 `shadow_depth` 录进卡内**（`okLt` 的一条目录答案，或 `okLc` 的一个值）⇒ 那符合「自带一切」；
   而代价是**既有的 OK 卡没有这一条** ⇒ 会变成一个新的「未作答的问题」，而那会让旧卡打不开
   ⇒ **所以要走 seal／remake 那条既有路径，而那在 AGENTS.md 里有明确的规矩**。
2. **或：在没有遊戲时用一个固定的常数**，并把那个常数写死在碼里（现在已经是 0.26，
   但它是**「读不到就用这个」**，不是**「OK 卡一律用这个」**）⇒ 差别在於**有遊戲时也不读它**。
3. ⇒ **而两者都会改变现有画面**，所以照协调者的处置：**做对、做完、放在开关後面、预设不变**。
