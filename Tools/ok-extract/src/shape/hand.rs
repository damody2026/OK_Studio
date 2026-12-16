//! KKS ChaControl.UpdateAlwaysShapeHand / ShapeHandInfo: a late rotation
//! override of the authored 30 finger targets, not the legacy HandAnimeCtrl.
use super::*;

pub(crate) const TARGETS: [&str; 30] = [
    "cf_j_index01_L", "cf_j_index02_L", "cf_j_index03_L",
    "cf_j_little01_L", "cf_j_little02_L", "cf_j_little03_L",
    "cf_j_middle01_L", "cf_j_middle02_L", "cf_j_middle03_L",
    "cf_j_ring01_L", "cf_j_ring02_L", "cf_j_ring03_L",
    "cf_j_thumb01_L", "cf_j_thumb02_L", "cf_j_thumb03_L",
    "cf_j_index01_R", "cf_j_index02_R", "cf_j_index03_R",
    "cf_j_little01_R", "cf_j_little02_R", "cf_j_little03_R",
    "cf_j_middle01_R", "cf_j_middle02_R", "cf_j_middle03_R",
    "cf_j_ring01_R", "cf_j_ring02_R", "cf_j_ring03_R",
    "cf_j_thumb01_R", "cf_j_thumb02_R", "cf_j_thumb03_R",
];

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct HandShapes {
    #[serde(serialize_with="crate::ordered::map")]
    keys: HashMap<String, Vec<Keyframe>>,
    rows: Vec<CatRow>,
    count: usize,
    enabled: [bool; 2],
    rotations: [[f32; 3]; 30],
}

// The integer stored with each frame is not its selection index. GetInfo uses
// the serialized List ordinal, and GetKeyCount uses the first serialized list.
fn read_keys(data: &[u8]) -> Option<(HashMap<String, Vec<Keyframe>>, usize)> {
    let mut pos = 0;
    let n = read_i32(data, &mut pos)?;
    if !(1..=10000).contains(&n) { return None; }
    let mut keys = HashMap::new();
    let mut first_count = 0;
    for list in 0..n {
        let name = read_dotnet_string(data, &mut pos)?;
        let count = read_i32(data, &mut pos)?;
        if !(0..=10000).contains(&count) { return None; }
        if list == 0 { first_count = count as usize; }
        let mut sequence = Vec::new();
        for _ in 0..count {
            read_i32(data, &mut pos)?;
            let mut xyz = [[0.0; 3]; 3];
            for vector in &mut xyz {
                for value in vector {
                    *value = read_f32(data, &mut pos)?;
                    if !value.is_finite() { return None; }
                }
            }
            sequence.push(Keyframe { pos: xyz[0], rot: xyz[1], scl: xyz[2] });
        }
        if keys.insert(name, sequence).is_some() { return None; }
    }
    if pos != data.len() { return None; }
    Some((keys, first_count))
}

fn angle_blend(a: f32, b: f32, blend: f32) -> f32 {
    // Mathf.LerpAngle uses Repeat then the shortest positive 180-degree tie,
    // and clamps t. Quaternion slerp or raw Euler lerp has different results.
    let delta = (b - a).rem_euclid(360.0);
    a + (if delta > 180.0 { delta - 360.0 } else { delta }) * blend.clamp(0.0, 1.0)
}

impl HandShapes {
    pub(crate) fn load(game: &Path) -> Self {
        let assets = match crate::mods::override_bundle(&game.join("mods"), "chara/oo_hand.unity3d") {
            Some(bytes) => crate::list::text_assets_from_bytes(&bytes),
            None => text_assets_from_bundle(&game.join("abdata/chara/oo_hand.unity3d")),
        };
        let key_data = assets.iter().find(|(name, _)| name == "cf_anmShapeHand");
        let category = assets.iter().find(|(name, _)| name == "cf_customhand");
        let Some((keys, count)) = key_data.and_then(|(_, data)| read_keys(data)) else { return Self::default(); };
        let Some(text) = category.and_then(|(_, data)| std::str::from_utf8(data).ok()) else { return Self::default(); };
        let rows = parse_cat(text, &TARGETS);
        if rows.is_empty() { return Self::default(); }
        let mut result = Self { keys, count, rows, ..Self::default() };
        // InitShapeHand calls SetShapeHandValue(i,0,0,0) for both sides.
        for side in 0..2 { result.set(side, false, 0, 0, 0.0); }
        result
    }

    pub(crate) fn count(&self) -> usize { self.count }

    pub(crate) fn set(&mut self, side: usize, enabled: bool, a: usize, b: usize, blend: f32) -> bool {
        if side >= 2 || !blend.is_finite() { return false; }
        if !enabled && self.count == 0 { self.enabled[side] = false; return true; }
        if a >= self.count || b >= self.count { return false; }
        // Validate before applying so a failed caller cannot half-change the
        // currently selected pose. Valid assets follow ChangeValue exactly.
        let rows: Vec<_> = self.rows.iter().filter(|row| row.category == side as i32).collect();
        if rows.is_empty() || rows.iter().any(|row| self.keys.get(&row.name)
            .is_none_or(|keys| a >= keys.len() || b >= keys.len())) { return false; }
        for row in rows {
            let keys = &self.keys[&row.name];
            for axis in 0..3 {
                if row.use_rot[axis] {
                    self.rotations[row.id as usize][axis] = if row.get[1] {
                        angle_blend(keys[a].rot[axis], keys[b].rot[axis], blend)
                    } else { 0.0 };
                }
            }
        }
        self.enabled[side] = enabled;
        true
    }

    /// `apply` with the 30 finger bones looked up once per skeleton (the key is the skeleton's bone list), local
    /// rotations only: the caller rebuilds the world matrices when this returns true.
    pub(crate) fn apply_cached_locals(&self, skel: &mut Skeleton, cache: &mut crate::session::BoneIdCache) -> bool {
        if self.enabled == [false, false] { return false; }
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        skel.bone_ids.hash(&mut h);
        let key = h.finish();
        if cache.key != key || cache.ids.len() != TARGETS.len() {
            let ids = crate::pose::animator_root_id(skel).map(|root| crate::pose::subtree_ids_pub(root, &skel.tfs))
                .unwrap_or_else(|| skel.bone_ids.clone());
            let mut by_name: HashMap<&str, i64> = HashMap::new();
            for id in ids { if let Some(tf) = skel.tfs.get(&id) { by_name.entry(tf.name.as_str()).or_insert(id); } }
            cache.ids = TARGETS.iter().map(|name| by_name.get(*name).copied()).collect();
            cache.key = key;
        }
        for (index, id) in cache.ids.iter().enumerate() {
            if !self.enabled[index / 15] { continue; }
            if let Some(tf) = id.and_then(|id| skel.tfs.get_mut(&id)) { tf.rot = crate::pose::euler_deg_to_quat(self.rotations[index]); }
        }
        true
    }

    pub(crate) fn apply(&self, skel: &mut Skeleton) {
        if self.enabled == [false, false] { return; }
        // ShapeHandInfo is initialized under the actual body Animator tree.
        // Private mod rigs with identical joint names are not another target.
        let ids = crate::pose::animator_root_id(skel).map(|root| crate::pose::subtree_ids_pub(root, &skel.tfs))
            .unwrap_or_else(|| skel.bone_ids.clone());
        let mut by_name = HashMap::new();
        for id in ids { if let Some(tf) = skel.tfs.get(&id) { by_name.entry(tf.name.clone()).or_insert(id); } }
        for (index, name) in TARGETS.iter().enumerate() {
            if !self.enabled[index / 15] { continue; }
            if let Some(tf) = by_name.get(*name).and_then(|id| skel.tfs.get_mut(id)) {
                tf.rot = crate::pose::euler_deg_to_quat(self.rotations[index]);
            }
        }
        skel.rebuild_worlds();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires actual CharaStudio ShapeHandInfo probe fixture"]
    fn all_hand_shapes_match_installed_game_rotations_and_preserve_other_channels() {
        use crate::pose::{Skeleton, Tf};
        let text = crate::gamefs::read_to_string("../../Saved/Tests/HandShapes275/GameHandShapes.json.hand-shapes.tsv").unwrap();
        let mut baseline = HashMap::new();
        let mut hand = HandShapes::load(&crate::test_support::active_library());
        let mut skel = Skeleton { names: vec![], worlds: vec![], rest: vec![], smr_count: 0,
            tfs: HashMap::new().into(), bone_ids: vec![], source_mesh: 0 };
        let mut cases = 0;
        let mut compared = 0;
        let mut max_error = 0.0f32;
        for line in text.lines() {
            let c: Vec<_> = line.split('\t').collect();
            match c[0] {
                "count" => assert_eq!(hand.count(), c[1].parse::<usize>().unwrap()),
                "baseline" | "bone" => {
                    assert_eq!(c.len(), 13);
                    let f: Vec<f32> = c[3..].iter().map(|s| s.parse().unwrap()).collect();
                    let tf = Tf { name: c[2].into(), parent: None, sibling_index: None,
                        pos: f[0..3].try_into().unwrap(), rot: f[3..7].try_into().unwrap(), scale: f[7..10].try_into().unwrap() };
                    if c[0] == "baseline" { baseline.insert(baseline.len() as i64, tf); }
                    else {
                        let actual = skel.tfs.values().find(|a| a.name == tf.name).unwrap();
                        assert_eq!(actual.pos, tf.pos, "position {}", tf.name);
                        assert_eq!(actual.scale, tf.scale, "scale {}", tf.name);
                        let err = [-1.0f32, 1.0].into_iter().map(|sign| (0..4)
                            .map(|i| (actual.rot[i] * sign - tf.rot[i]).abs()).fold(0.0f32, f32::max))
                            .fold(f32::INFINITY, f32::min);
                        assert!(err <= 2e-5, "case {} {} quaternion error {} actual {:?} native {:?}", c[1], tf.name, err, actual.rot, tf.rot);
                        max_error = max_error.max(err); compared += 1;
                    }
                },
                "case" => {
                    assert_eq!(baseline.len(), 34);
                    skel.tfs = baseline.clone().into(); skel.bone_ids = (0..34).collect();
                    assert!(hand.set(0, false, 0, 0, 0.0)); assert!(hand.set(1, false, 0, 0, 0.0));
                    assert!(hand.set(c[2].parse().unwrap(), c[3] == "1", c[4].parse().unwrap(), c[5].parse().unwrap(), c[6].parse().unwrap()));
                    hand.apply(&mut skel); cases += 1;
                },
                "cases" => assert_eq!(cases, c[1].parse::<usize>().unwrap()),
                _ => panic!("unknown native fixture row"),
            }
        }
        assert_eq!(cases, 2 * (hand.count() + 5)); assert_eq!(compared, cases * 34);
        eprintln!("KKS actual hand control: patterns={} cases={} bone_comparisons={} max_quaternion_error={:.9}", hand.count(), cases, compared, max_error);
    }

    #[test]
    fn hand_angles_follow_unity_repeat_clamp_and_positive_180_tie() {
        assert_eq!(angle_blend(350.0, 10.0, 0.5), 360.0);
        assert_eq!(angle_blend(10.0, 350.0, 0.5), 0.0);
        assert_eq!(angle_blend(0.0, -180.0, 0.5), 90.0);
        assert_eq!(angle_blend(0.0, 10.0, 2.0), 10.0);
        assert_eq!(angle_blend(0.0, 10.0, -1.0), 0.0);
    }

    #[test]
    fn native_hand_asset_has_valid_both_side_categories_and_rejects_bad_selection() {
        let mut hand = HandShapes::load(&crate::test_support::active_library());
        assert!(hand.count() > 20);
        for side in 0..2 {
            for pattern in 0..hand.count() { assert!(hand.set(side, true, pattern, 0, 0.0)); }
        }
        let old = hand.rotations;
        assert!(!hand.set(2, true, 1, 0, 0.0));
        assert!(!hand.set(0, true, hand.count(), 0, 0.0));
        assert!(!hand.set(0, true, 1, 0, f32::NAN));
        assert_eq!(old, hand.rotations);
        assert!(hand.set(0, false, 0, 0, 0.0));
        assert_eq!(hand.enabled, [false, true]);
        eprintln!("KKS hand shape patterns={} targets={}", hand.count(), hand.rows.len());
    }

    /// 2026-12-02 的「手指擺姿勢後被拉長」當天就收回了（`Docs/ERROR_LOG.md`：俯視一看五根手指正常，
    /// 那條扁平尖片是正面看 T-pose 手臂的透視）。收回的理由是**碼只寫 `tf.rot`**，而那是一句讀碼讀出來的話：
    /// 有人再加一行寫 `pos`／`scale` 就不成立了，而畫面上那種差別**要換一個機位才看得見**。
    /// 所以把那次失敗寫成一個測試：手型只能轉，**指節長度不歸它管**。
    /// 第二組同時答掉那天真正被懷疑的東西：那張卡的 ABM 手掌縮放是非等比（1.13／1.017／1.017），
    /// 父層非等比＋子層旋轉會讓世界空間的指節長度真的變動 —— 量出來是百分之幾，做不出一條尖片。
    fn finger_skeleton(hand_scale: [f32; 3]) -> (crate::pose::Skeleton, Vec<(i64, i64)>) {
        use crate::pose::{Skeleton, Tf};
        let tf = |name: &str, parent: Option<i64>, pos: [f32; 3], scale: [f32; 3]| Tf {
            name: name.into(), parent, sibling_index: None, pos, rot: [0.0, 0.0, 0.0, 1.0], scale };
        let mut tfs: HashMap<i64, Tf> = HashMap::new();
        tfs.insert(1, tf("cf_j_hand_L", None, [0.1, 1.2, 0.0], hand_scale));
        tfs.insert(2, tf("cf_j_hand_R", None, [-0.1, 1.2, 0.0], hand_scale));
        let mut segments = Vec::new();
        for (index, name) in TARGETS.iter().enumerate() {
            let id = 10 + index as i64;
            let joint = index % 3; // 01 掛在手掌上，02／03 接在前一節後面
            let parent = if joint == 0 { if index < 15 { 1 } else { 2 } } else { id - 1 };
            tfs.insert(id, tf(name, Some(parent), [0.03 - 0.008 * joint as f32, 0.004, -0.002], [1.0, 1.0, 1.0]));
            segments.push((parent, id));
        }
        let bone_ids: Vec<i64> = tfs.keys().copied().collect();
        (Skeleton { names: vec![], worlds: vec![], rest: vec![], smr_count: 0,
            tfs: tfs.into(), bone_ids, source_mesh: 0 }, segments)
    }

    #[test]
    fn hand_shapes_only_rotate_so_a_finger_cannot_get_longer() {
        let mut hand = HandShapes::load(&crate::test_support::active_library());
        assert!(hand.count() > 20);
        let length = |skel: &crate::pose::Skeleton, a: i64, b: i64| {
            let (wa, wb) = (crate::pose::world_of_id(a, &skel.tfs), crate::pose::world_of_id(b, &skel.tfs));
            ((0..3).map(|r| (wa[r][3] - wb[r][3]).powi(2)).sum::<f32>()).sqrt()
        };
        // 第三組是第二組的對照：同樣放大 1.13，但**等比**。回到 0 ⇒ 那幾個百分點是非等比帶來的，
        // 不是手型寫了什麼（2026-12-16 量到：非等比 9.07%，而且是**變短**；等比放大 0.0005%）。
        for (label, hand_scale, allow) in [
            ("等比手掌", [1.0f32, 1.0, 1.0], 2e-4f32),
            ("這張卡的 ABM 手掌縮放 1.13/1.017/1.017（非等比）", [1.13, 1.017, 1.017], 0.15),
            ("等比放大 1.13", [1.13, 1.13, 1.13], 2e-4),
        ] {
            let (base, segments) = finger_skeleton(hand_scale);
            let rest: Vec<f32> = segments.iter().map(|(a, b)| length(&base, *a, *b)).collect();
            assert!(rest.iter().all(|v| *v > 1e-4), "the fixture's finger joints must be apart to begin with");
            let (mut worst, mut cases) = (0.0f32, 0);
            for side in 0..2 {
                for pattern in 0..hand.count() {
                    let mut skel = base.clone();
                    assert!(hand.set(0, false, 0, 0, 0.0));
                    assert!(hand.set(1, false, 0, 0, 0.0));
                    assert!(hand.set(side, true, pattern, (pattern + 1) % hand.count(), 0.37));
                    hand.apply(&mut skel);
                    cases += 1;
                    // 兩條路：`apply`（整副重建）與 `apply_cached_locals`（每幀那條）。兩條都要只寫旋轉，
                    // 而且要寫出同一個結果 —— 只守一條，另一條加了寫 scale 的一行照樣過得去。
                    let mut cached = base.clone();
                    assert!(hand.apply_cached_locals(&mut cached, &mut crate::session::BoneIdCache::default()));
                    for (index, name) in TARGETS.iter().enumerate() {
                        let id = 10 + index as i64;
                        let (before, after) = (base.tfs.get(&id).unwrap(), skel.tfs.get(&id).unwrap());
                        assert_eq!(after.pos, before.pos, "{label}: hand shape moved {name}");
                        assert_eq!(after.scale, before.scale, "{label}: hand shape scaled {name}");
                        let live = cached.tfs.get(&id).unwrap();
                        assert_eq!(live.pos, before.pos, "{label}: cached hand shape moved {name}");
                        assert_eq!(live.scale, before.scale, "{label}: cached hand shape scaled {name}");
                        assert_eq!(live.rot, after.rot, "{label}: the two hand shape paths disagree on {name}");
                    }
                    for (index, (a, b)) in segments.iter().enumerate() {
                        let now = length(&skel, *a, *b);
                        let drift = ((now - rest[index]) / rest[index]).abs();
                        assert!(drift < allow, "{label}: {} changed by {:.3}% (side {side} pattern {pattern}): {:.6} -> {:.6}",
                            TARGETS[index], drift * 100.0, rest[index], now);
                        worst = worst.max(drift);
                    }
                }
            }
            eprintln!("hand shapes: {label}, {cases} cases, worst finger segment length change {:.4}%", worst * 100.0);
        }
    }
}
