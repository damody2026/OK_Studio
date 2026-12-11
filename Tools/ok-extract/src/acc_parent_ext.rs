//! **饰品挂到另一个饰品的骨（痛点 #8a(ii)）的存法** —— 协调者 2026-12-11 裁定的「路 2」。
//!
//! # 为什么不能写进 `parentKey`
//!
//! 原作的挂点**不是自由字串，是一个 C# enum**：`ChaControl.cs:2373` 的 `ChangeAccessoryParent`
//! 走 `Enum.Parse(typeof(RefObjKey), parentStr)`，而 `:2410` 是 `catch (ArgumentException) { return false; }`
//! —— **在 `SetParent` 之前就返回**。⇒ 一个它不认识的值不会崩、不会掉，而是让饰品留在
//! instantiate 时的父节点（`:10448` 的 `trfParent` ＝ 角色 `objTop`），
//! **带着一个为别的父节点写的 local transform 飘在原点附近** ——
//! 三种失败模式里最坏的那一种：**读不懂而静默挂错**。
//!
//! 而 `cf_j_*` 身体关节（痛点 #8a(i) 落地的那 36 个）是**可恢复**的同一个失败模式：
//! 装 `KK_MoreAccessoryParents`（它 patch 了 `Enum.Parse`，`MoreAccParents.cs:175`）就对了。
//! 我们自创的复合键**永远不可恢复** —— 没有任何外挂读得懂，也不会有。
//! **同一个失败模式，可恢复与不可恢复是两件事。**
//!
//! # 存法
//!
//! 1. **`parentKey` 永远写一个原作 enum 认得的值**，而且是**最近的合法祖先**：
//!    目标饰品自己挂在哪根身体挂点上就写那根（挂在发丝上 ⇒ 写 `a_n_head`）。
//!    ⇒ 拿回原作，那个饰品**挂在头上**（刚性、不随头发动），**位置大致对**，不会飘在脚下。
//!    **这是真正的降级，不是坏掉。**
//! 2. **复合键（哪一个饰品的哪根骨）存在我们自己的 chunk `okAp`**，不碰 `parentKey`。
//! 3. ⇒ **一个忽略 `okAp` 的读取端（原作、旧版的我们）读这张卡，得到的是那个合法父节点。**
//!
//! # 这里做的是存法，不是改法
//!
//! 几何那一半**没做**：让 `attachment_transform_chain` 取得父饰品的世界矩阵，
//! 并在每帧解算（`session.rs:2698` 一带的 shared solve／leader 分组／`acc_cache`）里排
//! **拓扑序**。本模块只侦测**格式层**的环（降级时走不出去）。

//! # 键为什么带套号（`outfit`）
//!
//! **饰品槽是按套各自一份的**：卡片的 `"Coordinate"` 是一个**阵列**，每套一份
//! （`card.rs:2729` 一带读 `arr.get(outfit)` 再 `apply_coordinate_slot(clothes, accessory, …)`），
//! 而 `accessory.parts` 就在那份位元组里。C001 的七套里 **outfit 0 有 31 个 MoreAccessories 槽、
//! 其余各 6 个**（#8b／#8c 两轮量过）⇒ **第 3 套的 slot 2 与第 0 套的 slot 2 是不同的饰品**
//! ⇒ 只以 `slot` 为键会跨套歧义。所以键是 `(outfit, slot)`。
//!
//! **而 `target_slot` 不另外带套号，因为挂点限定在同一套之内**：一个饰品只在它那一套里存在，
//! 挂到别套的饰品没有意义（原作连「挂到饰品骨」都没有，所以这是我们的设计决定，
//! 而同套是最保守、也唯一讲得通的那个）。`nearest_original_parent` 的 `parents`
//! 因此是**那一套**的 `parentKey` 阵列。
/// 复合键存在这个 PNG chunk 里。忽略它的读取端只看得到降级后的 `parentKey`。
pub const CHUNK: &[u8; 4] = b"okAp";

/// 原作 `ChaReference.RefObjKey` 里的**饰品挂点**（`a_n_*`，54 个），逐字从 decomp 的 enum 抄来。
/// 守门①比的就是这份名单：我们写进 `parentKey` 的值一定在里面。
pub const ORIGINAL_ATTACH_POINTS: [&str; 54] = [
        "a_n_hair_pony", "a_n_hair_twin_L", "a_n_hair_twin_R", "a_n_hair_pin",
        "a_n_hair_pin_R", "a_n_headtop", "a_n_headflont", "a_n_head",
        "a_n_headside", "a_n_megane", "a_n_earrings_L", "a_n_earrings_R",
        "a_n_nose", "a_n_mouth", "a_n_neck", "a_n_bust_f",
        "a_n_bust", "a_n_nip_L", "a_n_nip_R", "a_n_back",
        "a_n_back_L", "a_n_back_R", "a_n_waist", "a_n_waist_f",
        "a_n_waist_b", "a_n_waist_L", "a_n_waist_R", "a_n_leg_L",
        "a_n_leg_R", "a_n_knee_L", "a_n_knee_R", "a_n_ankle_L",
        "a_n_ankle_R", "a_n_heel_L", "a_n_heel_R", "a_n_shoulder_L",
        "a_n_shoulder_R", "a_n_elbo_L", "a_n_elbo_R", "a_n_arm_L",
        "a_n_arm_R", "a_n_wrist_L", "a_n_wrist_R", "a_n_hand_L",
        "a_n_hand_R", "a_n_ind_L", "a_n_ind_R", "a_n_mid_L",
        "a_n_mid_R", "a_n_ring_L", "a_n_ring_R", "a_n_dan",
        "a_n_kokan", "a_n_ana",];

/// 这个值原作的 `Enum.Parse` 认不认得（只问饰品挂点那 54 个；enum 本身还有 84 个别的用途的名字）。
pub fn is_original_attach_point(key: &str) -> bool {
    ORIGINAL_ATTACH_POINTS.contains(&key)
}

/// 一条「某个槽的饰品挂到另一个槽的饰品的某根骨上」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccBoneParent {
    /// 哪一套（`"Coordinate"` 阵列的索引）。**饰品槽按套各自一份**，见档头。
    pub outfit: usize,
    /// 被挂的那个饰品的槽（**在 `outfit` 这一套里**）。
    pub slot: usize,
    /// 挂点所属饰品的槽。
    pub target_slot: usize,
    /// 那个饰品私有骨架里的骨名（**不是全域唯一名** —— 这就是要复合键的原因）。
    pub bone: String,
}

/// **最近的合法祖先**：`slot` 这个饰品要挂到 `ext` 指定的饰品骨上，而写进 `parentKey` 的
/// 是沿着「挂点所属饰品」一路往上、第一个原作认得的挂点。
///
/// `parents` 是每个槽现在的 `parentKey`（索引即槽号）。走不出去就回 `None`：
/// **环**（A 挂 B 的骨、B 挂 A 的骨）、链上某个槽的 `parentKey` 原作也不认得、或槽号越界。
/// 呼叫端必须拒绝 `None`，不可以写一个猜的值进 `parentKey`。
pub fn nearest_original_parent(outfit: usize, slot: usize, parents: &[String], ext: &[AccBoneParent]) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    let mut at = slot;
    loop {
        if !seen.insert(at) { return None }                 // 环
        // **只看同一套的条目** —— 别套的 slot 2 是另一个饰品。
        let next = ext.iter().find(|e| e.outfit == outfit && e.slot == at)?;
        at = next.target_slot;
        let key = parents.get(at)?.as_str();                // 槽号越界
        if is_original_attach_point(key) { return Some(key.to_string()) }
        if !ext.iter().any(|e| e.outfit == outfit && e.slot == at) { return None }
    }
}

/// `okAp` 的内容：一行一条 `outfit<TAB>slot<TAB>target_slot<TAB>bone`。
/// 刻意用最笨的格式 —— 读它的人不必有 msgpack，而**读不到它的人本来就该看 `parentKey`**。
pub fn encode(items: &[AccBoneParent]) -> Vec<u8> {
    let mut out = String::new();
    for i in items {
        out.push_str(&format!("{}\t{}\t{}\t{}\n", i.outfit, i.slot, i.target_slot, i.bone));
    }
    out.into_bytes()
}

pub fn decode(bytes: &[u8]) -> Result<Vec<AccBoneParent>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "okAp is not UTF-8".to_string())?;
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.trim().is_empty() { continue }
        let mut f = line.split('\t');
        let (Some(outfit), Some(slot), Some(target), Some(bone), None) =
            (f.next(), f.next(), f.next(), f.next(), f.next())
            else { return Err(format!("okAp line {}: want outfit<TAB>slot<TAB>target<TAB>bone", n + 1)) };
        let bone = bone.trim_end_matches('\r');
        if bone.is_empty() { return Err(format!("okAp line {}: empty bone", n + 1)) }
        out.push(AccBoneParent {
            outfit: outfit.parse().map_err(|_| format!("okAp line {}: outfit {outfit:?}", n + 1))?,
            slot: slot.parse().map_err(|_| format!("okAp line {}: slot {slot:?}", n + 1))?,
            target_slot: target.parse().map_err(|_| format!("okAp line {}: target {target:?}", n + 1))?,
            bone: bone.to_string(),
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parents(v: &[&str]) -> Vec<String> { v.iter().map(|s| s.to_string()).collect() }

    /// **守门①：写进 `parentKey` 的值一定在原作的名单里。** 不需要卡片 —— 名单是从
    /// `ChaReference.cs` 的 enum 抄来的，所以这是纯函数断言。
    #[test]
    fn the_parent_key_we_write_is_always_one_the_original_accepts() {
        // 槽 1 的饰品挂到槽 0 的发丝骨上；槽 0 自己挂在 a_n_head。
        let p = parents(&["a_n_head", "a_n_head"]);
        let ext = vec![AccBoneParent { outfit: 0, slot: 1, target_slot: 0, bone: "cf_j_hair_01".into() }];
        let got = nearest_original_parent(0, 1, &p, &ext).expect("槽 0 挂在 a_n_head，降级该走得到");
        assert_eq!(got, "a_n_head");
        assert!(is_original_attach_point(&got), "降级值不在原作名单里：{got}");

        // 链式：3 挂 2 的骨、2 挂 1 的骨、1 挂 a_n_wrist_L ⇒ 一路往上。
        // 注意槽 2 的 `parentKey` 是空的：**链走得多於一跳，只在降级值还没写回去的时候** ——
        // 一旦槽 2 自己也降级成一个合法值，「最近的合法祖先」就在那里停（见下一个断言）。
        let p = parents(&["", "a_n_wrist_L", "", "a_n_head"]);
        let ext = vec![
            AccBoneParent { outfit: 0, slot: 3, target_slot: 2, bone: "b".into() },
            AccBoneParent { outfit: 0, slot: 2, target_slot: 1, bone: "b".into() },
        ];
        let got = nearest_original_parent(0, 3, &p, &ext).expect("链该走到 1");
        assert_eq!(got, "a_n_wrist_L");
        assert!(is_original_attach_point(&got));

        // 而槽 2 已经降级过（`a_n_head`）时，**就在那里停** —— 这才是「最近」的意思。
        let p = parents(&["", "a_n_wrist_L", "a_n_head", "a_n_head"]);
        assert_eq!(nearest_original_parent(0, 3, &p, &ext).as_deref(), Some("a_n_head"));

        // 环 ⇒ None（呼叫端拒绝，不可以猜一个值写进去）。
        // **两个槽的 `parentKey` 都还没有合法值**，所以走访真的绕回来。
        let ring = vec![
            AccBoneParent { outfit: 0, slot: 0, target_slot: 1, bone: "b".into() },
            AccBoneParent { outfit: 0, slot: 1, target_slot: 0, bone: "b".into() },
        ];
        assert_eq!(nearest_original_parent(0, 0, &parents(&["", ""]), &ring), None,
            "环该被拒，不是回一个猜的值");

        // 而**键一旦合法，环就挡不住降级** —— 走访在第一个合法键就停，不往环里走。
        // 这是这个存法的一个性质，不是侥幸：所以写出去的卡不会因为环而缺一个合法 `parentKey`。
        let legal = parents(&["a_n_head", "a_n_wrist_L"]);
        assert_eq!(nearest_original_parent(0, 0, &legal, &ring).as_deref(), Some("a_n_wrist_L"));
        assert_eq!(nearest_original_parent(0, 1, &legal, &ring).as_deref(), Some("a_n_head"));

        // 链上的 parentKey 原作不认得（`cf_j_*` 要外挂）⇒ 也是 None，不是把它写出去。
        let p = parents(&["cf_j_head", "a_n_head"]);
        let ext = vec![AccBoneParent { outfit: 0, slot: 1, target_slot: 0, bone: "b".into() }];
        assert_eq!(nearest_original_parent(0, 1, &p, &ext), None);

        // 槽号越界 ⇒ None。
        let ext = vec![AccBoneParent { outfit: 0, slot: 0, target_slot: 99, bone: "b".into() }];
        assert_eq!(nearest_original_parent(0, 0, &parents(&["a_n_head"]), &ext), None);

        // **套号是键的一部分**：同一个 slot 在不同套是不同的饰品，所以别套的条目不该被看见。
        // （卡片的 `"Coordinate"` 是每套一份的阵列，饰品就在那份里面 —— 见档头。）
        let p = parents(&["a_n_head", "a_n_head"]);
        let other_outfit = vec![AccBoneParent { outfit: 3, slot: 1, target_slot: 0, bone: "b".into() }];
        assert_eq!(nearest_original_parent(0, 1, &p, &other_outfit), None,
            "第 0 套看见了第 3 套的条目 —— 键少了套号");
        assert_eq!(nearest_original_parent(3, 1, &p, &other_outfit).as_deref(), Some("a_n_head"),
            "第 3 套自己的条目反而看不见");

        // 名单本身：54 条、都是 a_n_*、没有重复。
        assert_eq!(ORIGINAL_ATTACH_POINTS.len(), 54);
        assert!(ORIGINAL_ATTACH_POINTS.iter().all(|k| k.starts_with("a_n_")));
        let uniq: std::collections::HashSet<_> = ORIGINAL_ATTACH_POINTS.iter().collect();
        assert_eq!(uniq.len(), 54, "名单有重复");
        // 而原作认不得的那两类一定不在里面。
        assert!(!is_original_attach_point("cf_j_hair_01"));
        assert!(!is_original_attach_point("acc:3/cf_j_hair_01"));
    }

    /// **守门②：一个忽略 `okAp` 的读取端，读这张卡会得到那个合法父节点。**
    /// 这就是「原作读到它会怎么办」那一半 —— **不必有原作也验得出来。**
    #[test]
    fn a_reader_that_ignores_our_chunk_sees_a_legal_parent() {
        let ext = vec![AccBoneParent { outfit: 0, slot: 1, target_slot: 0, bone: "cf_j_hair_01".into() }];
        let mut written = parents(&["a_n_head", "a_n_head"]);
        // 存卡：parentKey 写降级值，复合键只进 chunk。
        let downgraded = nearest_original_parent(0, 1, &written, &ext).unwrap();
        written[1] = downgraded.clone();
        let chunk = encode(&ext);

        // 忽略 okAp 的读取端只看 parentKey。
        assert!(is_original_attach_point(&written[1]), "忽略扩展区的读取端会拿到非法值");
        assert!(!written[1].contains(':') && !written[1].contains('/'),
            "parentKey 里出现了复合键的语法：{}", written[1]);
        assert_eq!(written[1], "a_n_head");

        // 读得懂 okAp 的读取端拿回复合键，而且原样。
        assert_eq!(decode(&chunk).unwrap(), ext);
        // 坏掉的 chunk 要报错，不是静静地当成空的。
        assert!(decode(b"0\t1\t0\n").is_err(), "缺栏位该报错");
        assert!(decode(b"0\t1\t0\t\n").is_err(), "空骨名该报错");
        assert!(decode(b"0\tx\t0\tb\n").is_err(), "槽号不是数字该报错");
        assert!(decode(b"x\t1\t0\tb\n").is_err(), "套号不是数字该报错");
        // 套号真的走过一轮编解码，不是被当成 0。
        let two = vec![AccBoneParent { outfit: 5, slot: 2, target_slot: 1, bone: "z".into() }];
        assert_eq!(decode(&encode(&two)).unwrap(), two);
        assert_eq!(decode(b"").unwrap(), vec![]);
    }
}

// ─── 几何：挂到另一个饰品的骨上 ─────────────────────────────────────────────
//
// 这一格**没有外部权威**（原作连挂到饰品骨都没有），所以它必须命中判准 4 的例外：
// **收口到一条已经对齐过的路上，而守门比的是那条路。**
//
// 那条路是 `placement::attachment_transform_chain`（#8a(i) 那一格已经对齐原作），
// 它自己核对 fold 等於 `bone_world(body, head, name) * local`。
// 于是这里的性质写得出来：
//
//   **「挂到饰品 X 的骨 B」算出的世界变换
//     ≡ 「挂到 X 自己的身体挂点 P」（既有的路）∘ X 的本地摆放 ∘ X 私有骨架里 B 的那一段链**
//
// 守门比的就是这个等式 —— 而**矩阵复合的顺序**正是这一刀最可能错的地方。

/// 饰品 X 私有骨架里，骨 `bone` 相对 X 自己根部的变换。
/// `rig` 是 `AccessoryRuntime::private_rig()` 给的那个骨架（它的 world 已经是「相对 X 的根」）。
pub fn bone_in_private_rig(rig: &crate::pose::Skeleton, bone: &str) -> Option<crate::pose::Mat4> {
    rig.world_tf(bone)
}

/// **挂到饰品 X 的骨 B 上**：那个挂点的世界变换。
///
/// - `parent_world`：X 自己挂的那根身体骨的世界变换 —— **由既有那条路算出来**
///   （`placement::bone_world(body, head, X 的 parentKey)`，而 `attachment_transform_chain`
///   核对过它）。这一层刻意**不在这里重算**：收口到已对齐的路上，就是把它当输入收进来。
/// - `x_local`：X 自己的本地摆放（`AccessoryRuntime` 的 `local_placement`）。
/// - `rig`／`bone`：X 的私有骨架与那根骨。
///
/// 回传 `parent_world · x_local · rig_bone`。顺序就是性质，守门盯的是它。
pub fn attach_point_on_accessory(
    parent_world: &crate::pose::Mat4,
    x_local: &crate::pose::Mat4,
    rig: &crate::pose::Skeleton,
    bone: &str,
) -> Option<crate::pose::Mat4> {
    let b = bone_in_private_rig(rig, bone)?;
    Some(crate::pose::mat_mul_pub(&crate::pose::mat_mul_pub(parent_world, x_local), &b))
}

/// **解算顺序**：父饰品要先算完。回传槽号的拓扑序 —— **只含自己带 `okAp` 条目的那些**
/// （没有条目的祖先留在并行段，见 `children_done` 那一段的注解），且只含 `outfit` 这一套，
/// **有环就回 `None`** —— 呼叫端必须拒绝那一套的扩展挂点，
/// 不可以挂死、不可以堆叠溢出、也不可以静默吃掉一帧。
pub fn solve_order(outfit: usize, ext: &[AccBoneParent]) -> Option<Vec<usize>> {
    let mine: Vec<&AccBoneParent> = ext.iter().filter(|e| e.outfit == outfit).collect();
    if mine.is_empty() { return Some(Vec::new()) }
    let mut order: Vec<usize> = Vec::new();
    let mut state = std::collections::HashMap::<usize, u8>::new(); // 1 = 正在走, 2 = 完成
    // 递回会被恶意深度打爆，所以用显式堆叠。
    for start in mine.iter().map(|e| e.slot) {
        if state.get(&start).copied().unwrap_or(0) == 2 { continue }
        let mut stack = vec![(start, false)];
        while let Some((at, children_done)) = stack.pop() {
            if children_done {
                state.insert(at, 2);
                // **只收自己有条目的槽**（协调者 2026-12-11 的 (a)）：没有条目的祖先留在
                // **并行段**，而并行段跑在循序段之前 ⇒ 它已经解完。把它也收进来就成了 (b)
                // （传递闭包），会把可能最耗时的父饰品从并行段抽走。
                // 走访仍然经过它（环要侦测得到、顺序要排得对），只是不放进结果。
                if mine.iter().any(|e| e.slot == at) { order.push(at); }
                continue;
            }
            match state.get(&at).copied().unwrap_or(0) {
                2 => continue,
                1 => return None,                       // 环
                _ => { state.insert(at, 1); }
            }
            stack.push((at, true));
            // 它依赖的那个饰品（挂点所属的那一个）要先完成。
            if let Some(e) = mine.iter().find(|e| e.slot == at) {
                if state.get(&e.target_slot).copied().unwrap_or(0) != 2 {
                    stack.push((e.target_slot, false));
                }
            }
        }
    }
    Some(order)
}

#[cfg(test)]
mod geometry_tests {
    use super::*;
    use crate::pose::{Mat4, Skeleton, Tf};

    fn rig(bones: &[(&str, Option<i64>, [f32; 3])]) -> Skeleton {
        let mut tfs = std::collections::HashMap::new();
        let mut bone_ids = Vec::new();
        for (i, (name, parent, pos)) in bones.iter().enumerate() {
            let id = (i + 1) as i64;
            tfs.insert(id, Tf { sibling_index: None, name: name.to_string(), parent: *parent,
                pos: *pos, rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
            bone_ids.push(id);
        }
        let mut sk = Skeleton { names: Vec::new(), worlds: Vec::new(), rest: Vec::new(),
            smr_count: 0, tfs: tfs.into(), bone_ids, source_mesh: 0 };
        sk.rebuild_worlds();
        sk
    }

    fn close(a: &Mat4, b: &Mat4, what: &str) {
        for (i, (x, y)) in a.iter().flatten().zip(b.iter().flatten()).enumerate() {
            assert!(x.is_finite() && (x - y).abs() < 2e-5, "{what}: 第 {i} 项 {x} vs {y}");
        }
    }

    /// **守门（判准 4 的例外：收口到一条已经对齐过的路）**：
    /// 「挂到饰品 X 的骨 B」算出的世界变换，**必须等於**
    /// 「挂到 X 自己的身体挂点 P」∘ X 的本地摆放 ∘ X 私有骨架里 B 的那一段链。
    ///
    /// 右边那一项的第一段走的是**既有、已对齐原作的那条路**
    /// （`placement::attachment_transform_chain`，它自己核对 fold ≡ `bone_world(…) * local`）
    /// ⇒ **守门比的是那条路，不是「看起来合理」。**
    ///
    /// 而它不是恒等式：左边由 `attach_point_on_accessory` 一次复合算出，
    /// 右边由既有那条链的 fold 逐段复合 —— **复合的顺序错了，这条就会红**，
    /// 而顺序正是这一刀最可能错的地方。
    #[test]
    fn an_attach_point_on_an_accessory_agrees_with_the_already_aligned_chain() {
        // 身体：root → a_n_head（原作认得的挂点之一）。
        let body = rig(&[("cf_j_root", None, [0.0, 0.0, 0.0]), ("a_n_head", Some(1), [0.0, 10.0, 0.0])]);
        // 饰品 X 自己的私有骨架：X 的根 → 骨 B。
        let x_rig = rig(&[("x_root", None, [0.0, 0.0, 0.0]), ("cf_j_hair_01", Some(1), [1.0, 2.0, 3.0])]);
        // X 的本地摆放（原作的 N_move 一段）。
        // **带旋转与非均匀缩放**：纯位移的矩阵是**交换的**，第一版夹具因此根本没有测到顺序
        // —— 下面那条自检当场抓到了它（量测规矩「夹具以你没预料的方式失败时…」）。
        let s30 = (std::f32::consts::PI / 6.0 / 2.0).sin();
        let c30 = (std::f32::consts::PI / 6.0 / 2.0).cos();
        let x_local = crate::pose::trs([0.5, 0.0, -0.25], [0.0, 0.0, s30, c30], [1.0, 0.75, 1.25]);

        // 既有的路：「挂到 P」。chain 的 fold 就是它算出来的世界变换。
        let chain = crate::attachment_transform_chain(Some(&body), None, "a_n_head", &crate::pose::ident())
            .expect("既有那条路算不出 a_n_head，这条守门就没有权威可比");
        let p_world = chain.iter().fold(crate::pose::ident(),
            |m, tf| crate::pose::mat_mul_pub(&m, &crate::pose::trs(tf.pos, tf.rot, tf.scale)));
        // 活性证明：既有那条路真的算出了东西（不是单位矩阵混过去）。
        assert!(chain.len() >= 2, "既有链只有 {} 段，这个夹具没有在测复合", chain.len());
        close(&p_world, &crate::bone_world(Some(&body), None, "a_n_head").unwrap(),
            "既有那条路和 bone_world 不一致 —— 权威本身就对不上");

        // 右边：既有的路 ∘ X 的本地摆放 ∘ B 在 X 私有骨架里的那一段。
        let b_in_x = bone_in_private_rig(&x_rig, "cf_j_hair_01").expect("B 不在 X 的私有骨架里");
        let expected = crate::pose::mat_mul_pub(&crate::pose::mat_mul_pub(&p_world, &x_local), &b_in_x);

        // 左边：新的路。
        let got = attach_point_on_accessory(&p_world, &x_local, &x_rig, "cf_j_hair_01").unwrap();
        close(&got, &expected, "挂到饰品骨算出来的世界变换和既有那条路复合的结果不同");

        // 顺序真的在被测：把复合反过来会不同（否则这条守门是恒等式）。
        let reversed = crate::pose::mat_mul_pub(&crate::pose::mat_mul_pub(&b_in_x, &x_local), &p_world);
        assert!(reversed.iter().flatten().zip(expected.iter().flatten()).any(|(a, b)| (a - b).abs() > 2e-5),
            "这个夹具的三个矩阵交换得动 —— 换个有旋转／位移的夹具，否则顺序没有被测到");

        // 骨不在那个骨架里 ⇒ None，不是回一个单位矩阵假装成功。
        assert!(attach_point_on_accessory(&p_world, &x_local, &x_rig, "no_such_bone").is_none());
    }

    /// **环有自己的门，而且必须是「拒绝」** —— 不是挂死、不是堆叠溢出、不是静默吃掉一帧。
    /// 反面臂：把 `solve_order` 里那个「正在走」的状态拿掉 ⇒ 这条要响在**拒绝**上。
    #[test]
    fn a_cycle_is_refused_and_a_chain_comes_back_parents_first() {
        // 链：3 挂 2、2 挂 1 ⇒ 1 要排在 2 之前，2 要排在 3 之前。
        let chain = vec![
            AccBoneParent { outfit: 0, slot: 3, target_slot: 2, bone: "b".into() },
            AccBoneParent { outfit: 0, slot: 2, target_slot: 1, bone: "b".into() },
        ];
        let order = solve_order(0, &chain).expect("没有环，该给得出顺序");
        let at = |s: usize| order.iter().position(|x| *x == s);
        assert!(at(1) < at(2) && at(2) < at(3), "顺序不是父先算：{order:?}");

        // 环 ⇒ 拒绝（回 None），而且**这个呼叫本身要回得来** —— 挂死或崩都不算拒绝。
        let ring = vec![
            AccBoneParent { outfit: 0, slot: 0, target_slot: 1, bone: "b".into() },
            AccBoneParent { outfit: 0, slot: 1, target_slot: 0, bone: "b".into() },
        ];
        assert_eq!(solve_order(0, &ring), None, "环没有被拒绝");
        // 自己挂自己也是环。
        let self_ring = vec![AccBoneParent { outfit: 0, slot: 4, target_slot: 4, bone: "b".into() }];
        assert_eq!(solve_order(0, &self_ring), None, "自己挂自己没有被拒绝");
        // 长链不该把堆叠打爆（显式堆叠，不是递回）。
        let long: Vec<AccBoneParent> = (1..2000)
            .map(|s| AccBoneParent { outfit: 0, slot: s, target_slot: s - 1, bone: "b".into() })
            .collect();
        assert!(solve_order(0, &long).is_some(), "两千层的链该算得出来");
        // 别套的条目不参与（键带套号）。
        assert_eq!(solve_order(1, &chain).unwrap(), Vec::<usize>::new());
        assert_eq!(solve_order(0, &[]).unwrap(), Vec::<usize>::new());
    }
}

/// **扩展挂点集合的指纹** —— 拓扑序**不每帧算**，而是挂在这个指纹上、**集合改变时**重算一次。
///
/// 失效点定在哪：`session.rs` 的 `acc_fingerprint`（`:2567`）已经 hash 了
/// `parts.len()`（饰品增删）、`hidden_parts`、每个饰品的 `parent_key`（挂点改变）与
/// `local_placement`，而**它还不含 `okAp` 的条目** —— 所以每帧解算那一刀要把这个指纹
/// 也 hash 进去，顺序才会在「扩展挂点自己改了」时跟着失效。
///
/// 那个快取是**执行期**的（`OkSession::acc_cache`，按这一组饰品的组态，不写档、
/// 不按卡片 id 建索引，session 一关就没）⇒ **不是「每张卡的快取」**，
/// 符合 AGENTS.md「开卡不做每张卡的快取」那条硬规矩。
///
/// **条目的先后顺序不算组态的一部分**：同样的集合换个排列，指纹一样
/// （否则一次无关的重排就会白白让顺序失效，而 1 对 1 场景有 120 FPS 的目标）。
/// 整组条目的指纹（**含套号那一栏**），给 session 的组态指纹用 ——
/// session 不保存套号（它是 `open` 的参数），而它的 `acc_parents` 本来就只装自己那一套的。
/// 和 `ext_fingerprint` 一样**排列无关**。
pub fn ext_fingerprint_rows(ext: &[AccBoneParent]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut rows: Vec<(usize, usize, usize, &str)> = ext.iter()
        .map(|e| (e.outfit, e.slot, e.target_slot, e.bone.as_str()))
        .collect();
    rows.sort_unstable();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    rows.hash(&mut h);
    h.finish()
}

pub fn ext_fingerprint(outfit: usize, ext: &[AccBoneParent]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut rows: Vec<(usize, usize, &str)> = ext.iter()
        .filter(|e| e.outfit == outfit)
        .map(|e| (e.slot, e.target_slot, e.bone.as_str()))
        .collect();
    rows.sort_unstable();                   // 排列无关
    let mut h = std::collections::hash_map::DefaultHasher::new();
    outfit.hash(&mut h);
    rows.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod order_cache_tests {
    use super::*;

    fn e(outfit: usize, slot: usize, target: usize, bone: &str) -> AccBoneParent {
        AccBoneParent { outfit, slot, target_slot: target, bone: bone.into() }
    }

    /// **拓扑序的失效点有门守着**：集合改变 ⇒ 指纹不同；只是排列不同 ⇒ 指纹相同。
    ///
    /// 这条守的是「顺序不每帧算」那个决定：每帧只查，而**查的那把键必须在该失效的时候失效**。
    /// 反面臂：把 `rows.sort_unstable()` 拿掉 ⇒ 「排列无关」那条会响；
    /// 把 `rows.hash` 换成只 hash `rows.len()` ⇒ 「改 target／改骨」那两条会响。
    #[test]
    fn the_order_cache_key_changes_exactly_when_the_set_changes() {
        let base = vec![e(0, 1, 0, "b1"), e(0, 2, 1, "b2")];
        let k = ext_fingerprint(0, &base);

        // 排列无关（一次无关的重排不该让顺序失效）。
        let shuffled = vec![e(0, 2, 1, "b2"), e(0, 1, 0, "b1")];
        assert_eq!(ext_fingerprint(0, &shuffled), k, "只是排列不同，指纹却变了");

        // 增一条、删一条、改 target、改骨名 ⇒ 都要变。
        let mut more = base.clone(); more.push(e(0, 3, 2, "b3"));
        assert_ne!(ext_fingerprint(0, &more), k, "多了一条挂点，指纹没变");
        assert_ne!(ext_fingerprint(0, &base[..1]), k, "少了一条挂点，指纹没变");
        let retargeted = vec![e(0, 1, 9, "b1"), e(0, 2, 1, "b2")];
        assert_ne!(ext_fingerprint(0, &retargeted), k, "改了挂到哪一个饰品，指纹没变");
        let rebone = vec![e(0, 1, 0, "OTHER"), e(0, 2, 1, "b2")];
        assert_ne!(ext_fingerprint(0, &rebone), k, "改了挂在哪根骨，指纹没变");

        // 别套的条目不影响这一套的指纹（键带套号）。
        let mut other = base.clone(); other.push(e(3, 7, 6, "zz"));
        assert_eq!(ext_fingerprint(0, &other), k, "别套多了一条，这一套的指纹就变了");
        assert_ne!(ext_fingerprint(3, &other), k);
        // 空集合有自己的指纹，而且不等於有东西的。
        assert_ne!(ext_fingerprint(0, &[]), k);
        assert_eq!(ext_fingerprint(0, &[]), ext_fingerprint(0, &[e(5, 1, 0, "b")]),
            "第 0 套都是空的，指纹该一样");
    }
}

/// **解算要分成两段，因为既有的饰品解算是并行的。**
///
/// `session.rs` 的那一段（`:2800` 一带）把饰品**并行**解算
/// （`rayon::scope_fifo`，而且按上一帧的耗时排序抢吞吐 —— 那是为了 120 FPS 的那个目标）。
/// 而「父饰品先算完」是**循序依赖** ⇒ **两者冲突**：把一个 FIFO 并行 spawn 重排，
/// 并不会得到依赖保证。
///
/// 所以分成两段：**参与扩展挂点的那几个槽拿出来按拓扑序循序解算，其余照旧并行**。
/// 扩展挂点在今天的卡上是 **0 笔**（259 张卡量过）⇒ **快路径一动都不动**。
///
/// 回传 `(循序, 并行)`。`order` 是 `solve_order` 给的拓扑序（父在前）；
/// `indices` 是这一帧要解算的槽，**原本的顺序要保住**（那个顺序是耗时排序的结果）。
pub fn partition_for_solve(order: &[usize], indices: &[usize]) -> (Vec<usize>, Vec<usize>) {
    if order.is_empty() { return (Vec::new(), indices.to_vec()) }   // 今天的常态：原样照旧
    let involved: std::collections::HashSet<usize> = order.iter().copied().collect();
    // 循序那一段照拓扑序，而且只收这一帧真的要解算的。
    let here: std::collections::HashSet<usize> = indices.iter().copied().collect();
    let sequential: Vec<usize> = order.iter().copied().filter(|i| here.contains(i)).collect();
    // 其余照原本的顺序（耗时排序）并行。
    let parallel: Vec<usize> = indices.iter().copied().filter(|i| !involved.contains(i)).collect();
    (sequential, parallel)
}

#[cfg(test)]
mod partition_tests {
    use super::*;

    /// **没有扩展挂点时，这一帧的解算和今天逐位元相同** —— 那是这一刀的安全条件：
    /// 扩展挂点在今天的卡上是 0 笔（259 张量过），所以快路径必须一动都不动。
    #[test]
    fn with_no_extension_the_solve_is_exactly_what_it_is_today() {
        let indices = vec![35, 2, 7, 0];          // 耗时排序的结果，顺序有意义
        let (seq, par) = partition_for_solve(&[], &indices);
        assert!(seq.is_empty(), "没有扩展挂点却排了循序的一段：{seq:?}");
        assert_eq!(par, indices, "并行那一段的顺序被动过了 —— 那个顺序是耗时排序的结果");
    }

    /// 有扩展挂点时：**参与的照拓扑序循序**，**其余照原顺序并行**，而且两段**不重叠、不漏**。
    #[test]
    fn the_involved_slots_go_sequential_in_order_and_the_rest_stay_parallel() {
        // 3 挂 2、2 挂 1 ⇒ 拓扑序 1,2,3。
        let ext = vec![
            AccBoneParent { outfit: 0, slot: 3, target_slot: 2, bone: "b".into() },
            AccBoneParent { outfit: 0, slot: 2, target_slot: 1, bone: "b".into() },
        ];
        let order = solve_order(0, &ext).unwrap();
        let indices = vec![35, 3, 2, 7, 1, 0];
        let (seq, par) = partition_for_solve(&order, &indices);

        // 循序那一段是拓扑序（父在前），不是 indices 的顺序。
        // **槽 1 不在循序段**：它自己没有 `okAp` 条目 ⇒ 按 (a) 留在并行段，而并行段跑在
        // 循序段**之前** ⇒ 它已经解完。（2026-12-11 改的：原本 `solve_order` 把没有条目的
        // 祖先也收进来，那是 (b)，会把可能最耗时的父饰品从并行段抽走。）
        assert!(!seq.contains(&1), "没有自己条目的祖先被收进循序段了（那是 (b)）：{seq:?}");
        let at = |s: usize| seq.iter().position(|x| *x == s).expect("不在循序段里");
        assert!(at(2) < at(3), "循序段不是父先算：{seq:?}");
        // 并行那一段保住原顺序，而且**含那个没有条目的父槽**。
        assert_eq!(par, vec![35, 7, 1, 0], "并行段被动了顺序，或没收那个没有条目的父槽");
        // 不重叠、不漏：两段合起来正好是这一帧要解算的那些。
        let mut all = seq.clone(); all.extend(par.iter().copied());
        all.sort_unstable();
        let mut want = indices.clone(); want.sort_unstable();
        assert_eq!(all, want, "两段合起来不等於这一帧要解算的集合");

        // 拓扑序里有、这一帧没有要解算的（被藏起来、或 leader 带走了）⇒ 循序段不收它。
        let (seq2, par2) = partition_for_solve(&order, &[3, 0]);
        assert_eq!(seq2, vec![3], "循序段收了这一帧不解算的槽");
        assert_eq!(par2, vec![0]);
    }
}

#[cfg(test)]
mod untouched_fast_path_tests {
    /// **没有 `okAp` 的卡，输出逐位元不变 —— 而这一条主要是由构造保证的，门只钉那个构造。**
    ///
    /// 协调者点名的那道门：这一刀动的是**每张卡都走**的每帧解算，
    /// **风险不在新功能，在那 99% 不用这个功能的卡**。所以这一刀是这样切的：
    ///
    /// 1. `placement::attachment_transform_chain` **一个字都没动**，
    ///    挂到饰品骨走的是**另一个入口** `accessory_attachment_chain`
    ///    ⇒ 既有呼叫端的输出不可能变（同一份码、没有新分支）；
    /// 2. 每帧那一段的循序前置段整个包在 `if !ext_order.is_empty()` 里，
    ///    而 `ext_order` 在 `acc_parents` 为空时**根本不计算**（`is_empty()` 早退）；
    /// 3. `update` 里新增的那一行是 `if ext_order.contains(&index) {return;}`，
    ///    `ext_order` 空时**恒为 false**；
    /// 4. `partition_for_solve(&[], indices)` 回的并行段**逐位元**是传进来的顺序
    ///    （`partition_tests` 那条门）。
    ///
    /// 这里钉 1 与 3 的**形状**（源码层，照「以原始码文字为量的门」那一条的要求：
    /// 带活性证明、把支援的写法写在门旁边）。反面臂：拿掉那个 `is_empty()` 早退、
    /// 或把 `accessory_attachment_chain` 的内容搬进 `attachment_transform_chain` ⇒ 这条要红。
    #[test]
    fn the_cards_without_an_okap_section_go_down_the_very_same_path() {
        let placement = include_str!("placement.rs");
        let session = include_str!("session.rs");
        // 活性证明：两个档都读进来了，而且里面真的有那两个名字。
        assert!(placement.len() > 20_000, "placement.rs 只有 {} 字元", placement.len());
        assert!(session.len() > 100_000, "session.rs 只有 {} 字元", session.len());

        // ① 挂到饰品骨是另一个入口，而既有那支仍然只有一个定义。
        assert_eq!(placement.matches("pub(crate) fn attachment_transform_chain(").count(), 1);
        assert_eq!(placement.matches("pub(crate) fn accessory_attachment_chain(").count(), 1);
        // 既有那支的函式体里不许出现新路的任何一块（`attach_point_on_accessory` 只在新入口用）。
        let old_start = placement.find("pub(crate) fn attachment_transform_chain(").unwrap();
        let old_end = placement[old_start..].find("\npub(crate) fn ").unwrap() + old_start;
        let old_body = &placement[old_start..old_end];
        assert!(!old_body.contains("attach_point_on_accessory"),
            "新路渗进既有那支了 —— 没有 okAp 的卡就不再是同一条路");
        assert!(!old_body.contains("acc_parent_ext"),
            "既有那支开始认识扩展挂点了 —— 那就不是「一个字都没动」");

        // ② 每帧那一段：空集合早退 ＋ update 的那一行。两种写法都量
        //    （`is_empty()` 与 `.len()==0`；这道门只支援这两种，写在这里）。
        let empty_guards = session.matches("self.acc_parents.is_empty()").count()
            + session.matches("self.acc_parents.len() == 0").count()
            + session.matches("self.acc_parents.len()==0").count();
        assert!(empty_guards >= 1, "`acc_parents` 空时的早退不见了 —— 每张卡都会走进新路");
        // 参与的槽**不进并行段**，而这个筛子必须在**两个 dispatch 处**、
        // **不在 `update` 里面** —— 放在 `update` 里会把循序段自己那一趟也挡掉
        // （2026-12-11 的真 bug：那些槽整帧没人解算）。
        // **而这道门原本钉的就是那个有 bug 的构造**（它要求那一行在 `update` 里）——
        // 一道门钉住的是「你当时以为对的那个构造」，所以构造改了，门要跟着重新推一次。
        let dispatch_filters = session.matches("!ext_order.contains(i)").count();
        assert_eq!(dispatch_filters, 2,
            "两个 dispatch（并行与非并行）各要一个筛子，数到 {dispatch_filters} 个");
        assert_eq!(session.matches("if ext_order.contains(&index) {return;}").count(), 0,
            "那个筛子又回到 `update` 里面了 —— 循序段自己那一趟会被它挡掉");
    }
}

/// **排程的依赖安全**：每一条扩展挂点的 `target_slot`，要么**不在循序段里**
/// （那它在**并行段**、已经解完 —— 循序段跑在并行段之後），要么在循序段里**更前面**。
///
/// 这一格**今天量不到对错**（扩展挂点 0 笔 ⇒ 任何次序都对），所以它靠门，不靠跑一次。
/// 回 `Err` 时**指名是哪一个槽**。
/// **而第二半（2026-12-11 补）：每个参与的槽这一帧恰好被解算一次。**
/// 这一半是协调者点出来的：那个早退原本写在 `update` 里面，而 (a) 之後循序段也呼叫 `update`
/// ⇒ **循序段自己那一趟被同一行挡掉，那些槽整帧没人解算**。另一个方向同样致命：
/// 筛子漏了 ⇒ 并行段先用**还没就绪的父**算一次、再被循序段覆盖 ⇒ 症状是「有时对」。
pub fn schedule_solves_each_once(parallel: &[usize], sequential: &[usize], here: &[usize]) -> Result<(), String> {
    for i in here {
        let n = parallel.iter().filter(|x| *x == i).count() + sequential.iter().filter(|x| *x == i).count();
        if n != 1 { return Err(format!("槽 {i} 这一帧被解算 {n} 次（并行 {parallel:?}／循序 {sequential:?}）")) }
    }
    Ok(())
}

/// **`sequential` 这里是槽号**（卡片那一侧），不是 `parts` 的索引 ——
/// 两个索引空间，拿 part 索引来比会一条也找不到、永远 `Ok`（空转）。
pub fn schedule_is_dependency_safe(sequential: &[usize], ext: &[AccBoneParent]) -> Result<(), String> {
    let pos = |s: usize| sequential.iter().position(|x| *x == s);
    for e in ext {
        let Some(child) = pos(e.slot) else { continue };   // 这一帧没解算它
        match pos(e.target_slot) {
            // 父也在循序段 ⇒ 必须更前面。
            Some(parent) if parent >= child => return Err(format!(
                "槽 {} 挂在槽 {} 上，而它在循序段里排在 {} 之後（{sequential:?}）",
                e.slot, e.target_slot, e.target_slot)),
            // 父不在循序段 ⇒ 它在并行段，而并行段先跑完 ⇒ 安全。
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod schedule_order_tests {
    use super::*;

    fn e(slot: usize, target: usize) -> AccBoneParent {
        AccBoneParent { outfit: 0, slot, target_slot: target, bone: "b".into() }
    }

    /// **「父饰品不带 `okAp`、子带」那个夹具** —— 协调者点名的那一格，而它正是
    /// 「循序段跑在并行段之前」会错、而**今天量不到**的那一格（扩展挂点 0 笔）。
    ///
    /// 夹具：槽 1 是父（**自己不带任何 `okAp` 条目** ⇒ 它留在**并行段**），槽 2 是子。
    /// ⇒ 循序段只有 `[2]`，而父在并行段 ⇒ **只有「循序段跑在并行段之後」才安全**。
    ///
    /// **这个夹具自带「它测不测得到次序」的断言**（规矩「夹具以你没预料的方式失败时…」）：
    /// 若父也进了循序段，那这个夹具测的就变成「循序段内部的顺序」，
    /// 而**不是**「父在并行段」那一格 —— 下面那条 `assert!(!sequential.contains(&1))` 就是它。
    #[test]
    fn a_parent_without_an_okap_entry_is_solved_in_the_parallel_segment_which_runs_first() {
        let ext = vec![e(2, 1)];                       // 2 挂在 1 的骨上；1 自己没有条目
        let order = solve_order(0, &ext).expect("没有环");
        let here = vec![1, 2, 7];
        let (sequential, parallel) = partition_for_solve(&order, &here);

        // 夹具自检：父**不在**循序段（否则这个夹具测的是别的东西）。
        assert!(!sequential.contains(&1),
            "夹具退化了：父也进了循序段，那这条测的就不是「父在并行段」那一格（{sequential:?}）");
        assert!(parallel.contains(&1), "父不在并行段，那它这一帧没人解算（{parallel:?}）");
        assert!(sequential.contains(&2), "子不在循序段（{sequential:?}）");

        // 性质：这个排程是依赖安全的 —— 父在并行段，而并行段跑在循序段**之前**。
        schedule_is_dependency_safe(&sequential, &ext).expect("父在并行段，该是安全的");

        // 循序段内部也要对：3 挂 2、2 挂 1，三个都带条目 ⇒ 循序段里父要更前面。
        let chain = vec![e(3, 2), e(2, 1)];
        let order = solve_order(0, &chain).unwrap();
        let (seq, _) = partition_for_solve(&order, &[1, 2, 3]);
        schedule_is_dependency_safe(&seq, &chain).expect("拓扑序该是安全的");

        // **反面臂的那一面**：把循序段颠倒 ⇒ 必须被指名拒绝，而且讯息要点出哪个槽。
        let mut reversed = seq.clone(); reversed.reverse();
        let err = schedule_is_dependency_safe(&reversed, &chain)
            .expect_err("顺序反了却说安全");
        assert!(err.contains("挂在槽"), "错误讯息没有指名是哪个槽：{err}");
    }
}

#[cfg(test)]
mod solved_parent_tests {
    use super::*;
    use crate::pose::{Mat4, Skeleton, Tf};

    fn rig(bones: &[(&str, Option<i64>, [f32; 3])]) -> Skeleton {
        let mut tfs = std::collections::HashMap::new();
        let mut bone_ids = Vec::new();
        for (i, (name, parent, pos)) in bones.iter().enumerate() {
            let id = (i + 1) as i64;
            tfs.insert(id, Tf { sibling_index: None, name: name.to_string(), parent: *parent,
                pos: *pos, rot: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] });
            bone_ids.push(id);
        }
        let mut sk = Skeleton { names: Vec::new(), worlds: Vec::new(), rest: Vec::new(),
            smr_count: 0, tfs: tfs.into(), bone_ids, source_mesh: 0 };
        sk.rebuild_worlds();
        sk
    }

    fn differs(a: &Mat4, b: &Mat4) -> bool {
        a.iter().flatten().zip(b.iter().flatten()).any(|(x, y)| (x - y).abs() > 2e-5)
    }

    /// **「父饰品解算之後」那一半**（协调者点名的那条夹具自检，我上一刀缺的就是它）。
    ///
    /// 子饰品要的是 **X 解算之後**的世界变换 —— B 在 X 私有骨架里的位置**被 X 自己的动态骨动过**。
    /// 所以这条夹具要有两个 X：**解算前**与**解算後**（动态骨把 B 挪了），
    /// 而**夹具自带的那条断言是「这两个算出来的结果必须不同」** ——
    /// 若相同（例如 X 没有动态骨），那「读到的是解算後的 X」这件事**根本没被测到**。
    ///
    /// 排程那一半由 `schedule_is_dependency_safe` 守（父在并行段、并行段先跑完）；
    /// 这一条守的是**那件事真的有差别**，两条合起来才是「读到解算後的 X」。
    #[test]
    fn the_child_reads_the_parent_after_it_was_solved_and_that_really_differs() {
        let parent_world = crate::pose::trs([0.0, 10.0, 0.0], [0.0, 0.0, 0.0, 1.0], [1.0; 3]);
        let s30 = (std::f32::consts::PI / 6.0 / 2.0).sin();
        let c30 = (std::f32::consts::PI / 6.0 / 2.0).cos();
        let x_local = crate::pose::trs([0.5, 0.0, -0.25], [0.0, 0.0, s30, c30], [1.0, 0.75, 1.25]);

        // 解算前：B 在 authored 的位置。解算後：X 的动态骨把 B 挪了（这就是差别的来源）。
        let before = rig(&[("x_root", None, [0.0, 0.0, 0.0]), ("cf_j_hair_01", Some(1), [1.0, 2.0, 3.0])]);
        let after  = rig(&[("x_root", None, [0.0, 0.0, 0.0]), ("cf_j_hair_01", Some(1), [1.4, 1.1, 3.9])]);

        let got_before = attach_point_on_accessory(&parent_world, &x_local, &before, "cf_j_hair_01").unwrap();
        let got_after  = attach_point_on_accessory(&parent_world, &x_local, &after,  "cf_j_hair_01").unwrap();

        // **夹具自检**：两者必须不同，否则这条测不到「解算前／後」的差别。
        assert!(differs(&got_before, &got_after),
            "这个夹具里 X 解算前後算出来的一样 —— 次序根本没被测到，换一个会动的 B");

        // 而那个差别正好是 B 被挪动的那一段（经过 X 的本地摆放）⇒ 读错一个就是整条链错。
        let b_after = bone_in_private_rig(&after, "cf_j_hair_01").unwrap();
        let expected = crate::pose::mat_mul_pub(
            &crate::pose::mat_mul_pub(&parent_world, &x_local), &b_after);
        for (i, (x, y)) in got_after.iter().flatten().zip(expected.iter().flatten()).enumerate() {
            assert!((x - y).abs() < 2e-5, "第 {i} 项 {x} vs {y}");
        }
    }
}

#[cfg(test)]
mod solved_once_tests {
    use super::*;

    fn e(slot: usize, target: usize) -> AccBoneParent {
        AccBoneParent { outfit: 0, slot, target_slot: target, bone: "b".into() }
    }

    /// **每个参与的槽这一帧恰好被解算一次** —— 协调者点出的那一半。
    /// 两个方向都是真 bug 的形状：**0 次**（筛子把循序段自己也挡掉 ⇒ 整帧没人解算，
    /// 2026-12-11 实际发生过）与 **2 次**（筛子漏了 ⇒ 并行段先用未就绪的父算一次、
    /// 再被覆盖 ⇒ 症状是「有时对」）。
    #[test]
    fn every_involved_slot_is_solved_exactly_once() {
        let ext = vec![e(3, 2), e(2, 1)];
        let order = solve_order(0, &ext).unwrap();          // [2, 3]（1 没有自己的条目）
        let here = vec![35, 3, 2, 7, 1, 0];
        let (sequential, parallel) = partition_for_solve(&order, &here);
        schedule_solves_each_once(&parallel, &sequential, &here).expect("正常排程该是一次");
        schedule_is_dependency_safe(&sequential, &ext).expect("正常排程该是依赖安全的");

        // **0 次**：循序段被挡掉（筛子写在 update 里面那个 bug 的形状）。
        let err = schedule_solves_each_once(&parallel, &[], &here).expect_err("0 次却说没事");
        assert!(err.contains("被解算 0 次"), "讯息没指出是 0 次：{err}");
        assert!(err.contains("槽 2") || err.contains("槽 3"), "讯息没指名是哪个槽：{err}");

        // **2 次**：筛子漏了，参与的槽同时在两段里。
        let leaked: Vec<usize> = here.clone();              // 并行段没筛掉参与的
        let err = schedule_solves_each_once(&leaked, &sequential, &here).expect_err("2 次却说没事");
        assert!(err.contains("被解算 2 次"), "讯息没指出是 2 次：{err}");

        // 没有扩展挂点时：并行段就是全部，循序段空 ⇒ 每个恰好一次。
        let (seq0, par0) = partition_for_solve(&[], &here);
        schedule_solves_each_once(&par0, &seq0, &here).expect("空集合时也该是一次");
    }
}

/// 顶点质心。空的回 `[0.0; 3]` —— **而呼叫端要把顶点数一起印**：
/// 一个 `[0,0,0]` 有两个意思（真的在原点／根本没有顶点），今天已经栽过一次。
pub fn centroid_of(positions: &[[f32; 3]]) -> [f32; 3] {
    if positions.is_empty() { return [0.0; 3] }
    let n = positions.len() as f64;
    let mut acc = [0.0f64; 3];
    for p in positions { for k in 0..3 { acc[k] += p[k] as f64 } }
    [(acc[0] / n) as f32, (acc[1] / n) as f32, (acc[2] / n) as f32]
}

/// 挑出「要把 `rigid_follow_bone` 改掉」的那些 part —— **抽成纯函式，门才断言得了它的大小**。
///
/// 2026-12-11：原本那段写在 `open()` 里，用 `parts_of_accessory_slot`（它自己先
/// `runtime_accessory.is_some()`）去挑，外层再 `.is_none()` ⇒ **两个条件互斥 ⇒ 恒为空集**
/// ⇒ **(i) 从落地那天起一次都没跑过**，而它的反面测试验的是源码文字、对空集没有意见。
///
/// `parts`：每个 part 的 `(饰品槽, 是不是 runtime)`，顺序与 `session.parts` 相同。
pub fn rigid_retarget_plan(
    entries: &[AccBoneParent],
    parts: &[(Option<usize>, bool)],
) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for e in entries {
        for (i, (slot, is_runtime)) in parts.iter().enumerate() {
            if *slot != Some(e.slot) || *is_runtime { continue }
            out.push((i, e.bone.clone()));
        }
    }
    out
}

#[cfg(test)]
mod rigid_retarget_tests {
    use super::*;

    fn entry(slot: usize, bone: &str) -> AccBoneParent {
        AccBoneParent { outfit: 0, slot, target_slot: 0, bone: bone.to_string() }
    }

    /// **这道门断言的是那个集合的大小，不是某一行源码在不在。**
    /// 把那个互斥的过滤器放回去（挑的时候只收 runtime 的）⇒ 这里会变成 0 ⇒ FAILED。
    #[test]
    fn a_rigid_child_is_picked_and_the_plan_is_not_empty() {
        // part 0：runtime 的同槽（不该被挑）；part 1：刚性的同槽（该被挑）；part 2：别的槽。
        let parts = [(Some(3usize), true), (Some(3usize), false), (Some(4usize), false)];
        let plan = rigid_retarget_plan(&[entry(3, "_yure_hair_02d")], &parts);
        assert!(!plan.is_empty(), "挑出来的集合是空的 —— (i) 那一笔就是这样从未生效过");
        assert_eq!(plan, vec![(1usize, "_yure_hair_02d".to_string())],
            "该挑刚性那一个（index 1），而不是 runtime 的那一个");
    }

    /// 没有刚性子时应该是空的 —— 否则上面那道门会在任何输入上都绿。
    #[test]
    fn a_runtime_only_slot_yields_nothing() {
        let parts = [(Some(3usize), true), (Some(3usize), true)];
        assert!(rigid_retarget_plan(&[entry(3, "b")], &parts).is_empty());
    }
}


/// **「搬过去」要不要做**（2026-12-11 幂等化）。
///
/// 原本用一个 `bool`（「做过了」）防重 ⇒ **而开卡流程会重新生成 `positions`**
/// ⇒ 旗标留着、顶点回到原处 ⇒ **动作做了而结果被覆盖**
/// （同一张卡两次执行，一次量到搬後的质心、一次量到搬前的）。
///
/// 改成**幂等的目标状态**：记下「我们搬完时的质心」，每次拿当下的质心比 ——
/// **在那个位置就跳过，不在就再搬一次**。
/// `mark`：上一次搬完的质心（`None` ＝ 从来没搬过）。
pub fn needs_reparent(mark: Option<[f32; 3]>, now: [f32; 3], eps_m: f32) -> bool {
    match mark {
        None => true,
        Some(m) => {
            let d2 = (m[0] - now[0]).powi(2) + (m[1] - now[1]).powi(2) + (m[2] - now[2]).powi(2);
            d2 > eps_m * eps_m
        }
    }
}

#[cfg(test)]
mod reparent_idempotence_tests {
    use super::*;

    /// **这道门断言的是那个决策的行为**（不是某一行源码在不在）。
    /// 把 `needs_reparent` 换回「做过了就永远跳过」⇒ 第三个断言会红。
    #[test]
    fn a_rebuilt_part_is_moved_again() {
        // 从来没搬过 ⇒ 要搬。
        assert!(needs_reparent(None, [0.0, 1.0, 0.0], 0.001));
        // 已经在搬完的位置上 ⇒ 不要再搬（否则会搬两次）。
        assert!(!needs_reparent(Some([0.1, 1.1, 0.0]), [0.1, 1.1, 0.0], 0.001));
        // **被重建回原处 ⇒ 要再搬一次** —— 这一格就是 2026-12-11 量到的那个次序不稳。
        assert!(needs_reparent(Some([0.1, 1.1, 0.0]), [-0.05, 1.29, 0.05], 0.001),
            "顶点被重建回原处了，而我们跳过了 ⇒ 画面会停在旧位置");
        // 容差之内的抖动不算回退。
        assert!(!needs_reparent(Some([0.1, 1.1, 0.0]), [0.1004, 1.1003, 0.0], 0.001));
    }
}
