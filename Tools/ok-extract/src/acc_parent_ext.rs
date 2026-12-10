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
