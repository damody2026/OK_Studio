//! Decoder for the KKABMPlugin.ABMData (ABM/ABMX "BonemodX") extended card
//! data: LZ4-compressed MessagePack `List<BoneModifier>` (version 2).

use rmpv::Value;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AbmData {
    pub scale: [f32; 3],
    pub length: f32,
    pub pos: [f32; 3],
    pub rot: [f32; 3],
}

impl Default for AbmData {
    fn default() -> Self {
        Self {
            scale: [1.0; 3],
            length: 1.0,
            pos: [0.0; 3],
            rot: [0.0; 3],
        }
    }
}

impl AbmData {
    pub fn is_empty(&self) -> bool {
        self.scale == [1.0; 3]
            && self.length == 1.0
            && self.pos == [0.0; 3]
            && self.rot == [0.0; 3]
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AbmBone {
    pub name: String,
    pub location: i32,
    pub coord: Vec<AbmData>,
}

/// The modifiers of one outfit: KKABMX applies a coordinate-specific modifier's `CoordinateModifiers[coordinateType]`
/// (the worn outfit). The session and its pose code apply coordinate 0, so an open keeps only its outfit's: a card that
/// narrows a skirt for one outfit (C051: cf_d_sk_top z 0.7) narrowed it in every outfit, and the legs went through it.
pub fn for_outfit(abm: &[AbmBone], outfit: usize) -> Vec<AbmBone> {
    abm.iter().map(|b| if b.coord.len() > 1 {
        AbmBone { name: b.name.clone(), location: b.location, coord: vec![b.coord.get(outfit).copied().unwrap_or_default()] }
    } else { b.clone() }).collect()
}

impl AbmBone {
    /// Modifier for a coordinate (0 when not coordinate-specific).
    pub fn for_coord(&self, coord: usize) -> AbmData {
        if self.coord.len() == 1 {
            self.coord[0]
        } else {
            self.coord.get(coord).copied().unwrap_or_default()
        }
    }
}

fn num(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}

fn arr3(v: &Value) -> [f32; 3] {
    match v.as_array() {
        Some(a) => [
            a.first().map(num).unwrap_or(0.0),
            a.get(1).map(num).unwrap_or(0.0),
            a.get(2).map(num).unwrap_or(0.0),
        ],
        None => [0.0; 3],
    }
}

/// Strip a MessagePack ext header (ext8/ext16/ext32) and return its payload.
fn strip_ext(b: &[u8]) -> Option<Vec<u8>> {
    match *b.first()? {
        0xc7 => {
            let n = *b.get(1)? as usize;
            b.get(3..3 + n).map(|s| s.to_vec())
        }
        0xc8 => {
            let n = u16::from_be_bytes([*b.get(1)?, *b.get(2)?]) as usize;
            b.get(4..4 + n).map(|s| s.to_vec())
        }
        0xc9 => {
            let n = u32::from_be_bytes([*b.get(1)?, *b.get(2)?, *b.get(3)?, *b.get(4)?]) as usize;
            b.get(6..6 + n).map(|s| s.to_vec())
        }
        _ => None,
    }
}

fn map_get<'a>(m: &'a [(Value, Value)], k: i64) -> Option<&'a Value> {    m.iter().find(|(kk, _)| kk.as_i64() == Some(k)).map(|(_, v)| v)
}

fn parse_data(v: &Value) -> AbmData {
    let g = |i: usize| -> Option<&Value> {
        if let Some(m) = v.as_map() {
            map_get(m, i as i64)
        } else {
            v.as_array().and_then(|a| a.get(i))
        }
    };
    AbmData {
        scale: g(0).map(arr3).unwrap_or([1.0; 3]),
        length: g(1).map(num).unwrap_or(1.0),
        pos: g(2).map(arr3).unwrap_or([0.0; 3]),
        rot: g(3).map(arr3).unwrap_or([0.0; 3]),
    }
}

/// Decode `boneData` (the raw ext blob from the card) into bone modifiers.
pub fn decode(binary: &[u8]) -> Vec<AbmBone> {
    // Outer MessagePack value is an ext type (99); its body is
    // [msgpack int: uncompressed length][LZ4 block].
    let payload: Vec<u8> = strip_ext(binary).unwrap_or_else(|| binary.to_vec());
    let (ulen, hdr) = match payload.first().copied() {
        Some(b) if b <= 0x7f => (b as usize, 1),
        Some(0xcc) => (payload.get(1).copied().unwrap_or(0) as usize, 2),
        Some(0xcd) => (
            u16::from_be_bytes([*payload.get(1).unwrap_or(&0), *payload.get(2).unwrap_or(&0)])
                as usize,
            3,
        ),
        Some(0xce) => (
            u32::from_be_bytes([
                *payload.get(1).unwrap_or(&0),
                *payload.get(2).unwrap_or(&0),
                *payload.get(3).unwrap_or(&0),
                *payload.get(4).unwrap_or(&0),
            ]) as usize,
            5,
        ),
        Some(0xd2) => {
            let b = [
                *payload.get(1).unwrap_or(&0),
                *payload.get(2).unwrap_or(&0),
                *payload.get(3).unwrap_or(&0),
                *payload.get(4).unwrap_or(&0),
            ];
            (i32::from_be_bytes(b).max(0) as usize, 5)
        }
        _ => (0, 0),
    };
    let body = if hdr > 0 && hdr <= payload.len() {
        &payload[hdr..]
    } else {
        &payload[..]
    };
    let out = if ulen > 0 {
        match lz4_flex::block::decompress(body, ulen) {
            Ok(o) => o,
            Err(_) => body.to_vec(),
        }
    } else {
        body.to_vec()
    };
    let Some(v) = rmpv::decode::read_value(&mut &out[..]).ok() else {
        return Vec::new();
    };
    let Some(arr) = v.as_array() else {
        return Vec::new();
    };
    // `OK_ABM_DUMP=1` prints the first three entries, `OK_ABM_DUMP=<text>` every entry whose debug form
    // contains that text (one bone, without reading past a cap). The last line carries the denominator:
    // a cap that just stops printing reads the same as "there was nothing else".
    if let Ok(filter) = std::env::var("OK_ABM_DUMP") {
        let want = if filter.is_empty() || filter == "1" { None } else { Some(filter) };
        let mut printed = 0usize;
        eprintln!("ok-extract: ABMDUMP ulen={ulen} entries={}", arr.len());
        for e in arr.iter() {
            let text = format!("{e:?}");
            if want.as_deref().is_some_and(|w| !text.contains(w)) { continue; }
            if want.is_none() && printed >= 3 { continue; }
            eprintln!("ok-extract: ABMDUMP entry={text}");
            printed += 1;
        }
        eprintln!("ok-extract: ABMDUMP printed={printed} of {} filter={want:?}", arr.len());
    }
    let mut res = Vec::new();
    for bm in arr {
        let (name, coord_v, loc) = if let Some(m) = bm.as_map() {
            (
                map_get(m, 0).and_then(|v| v.as_str()).unwrap_or("").to_string(),
                map_get(m, 1).cloned(),
                map_get(m, 2).and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            )
        } else if let Some(a) = bm.as_array() {
            (
                a.first().and_then(|v| v.as_str()).unwrap_or("").to_string(),
                a.get(1).cloned(),
                a.get(2).and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            )
        } else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let coord = coord_v
            .as_ref()
            .and_then(|v| v.as_array())
            .map(|a| a.iter().map(parse_data).collect())
            .unwrap_or_default();
        res.push(AbmBone {
            name,
            location: loc,
            coord,
        });
    }
    res
}

#[cfg(test)]
mod collider_bone_value_diag {
    /// **痛点 #5「补那 7 根滑桿」的价值分母**：真卡上有多少张带着那 7 根碰撞体骨的
    /// ABMX 值，而那些值是不是 1.0（＝与不改无异）。
    ///
    /// 型别层面「可能」才值得数：ABMX 的资料是**按名字的任意骨**（`AbmBone { name: String, … }`），
    /// 而 ABMX 的**进阶介面**（`KKABMX_AdvancedGUI.cs:243` 的 `BoneSearcher.GetAllBones`）
    /// 列出骨架上的全部骨 ⇒ 原作使用者改得到这 7 根，只是**基本介面**（`InterfaceData.cs`）
    /// 没有给它们标签 —— 而我们那张表是从基本介面产生的。
    ///
    /// `OK_ABMX_CARDS=<dir>[;<dir>] cargo test --release --lib collider_bone_value_diag -- --ignored --nocapture`
    #[test]
    #[ignore = "需要本机的卡片"]
    fn diag_cards_carrying_values_on_the_seven_collider_bones() {
        const MISSING: [&str; 7] = ["cf_hit_bust00", "cf_hit_neck", "cf_hit_spine02",
            "cf_hit_spine03", "cf_hit_spine03_2", "cf_hit_waist01", "cf_hit_waist02"];
        // 活性证明用的那一边：这 11 根**有**滑桿（`InterfaceData.cs` 给了标签）。
        const HAVE: [&str; 11] = ["cf_hit_arm_", "cf_hit_berry", "cf_hit_bust02_", "cf_hit_head",
            "cf_hit_shoulder_", "cf_hit_siri_", "cf_hit_spine01", "cf_hit_spine02_",
            "cf_hit_thigh01_", "cf_hit_thigh02_", "cf_hit_waist_"];
        let Ok(dirs) = std::env::var("OK_ABMX_CARDS") else { eprintln!("ABMXCOL set OK_ABMX_CARDS"); return };
        for dir in dirs.split(';').filter(|d| !d.is_empty()) {
            let Ok(rd) = std::fs::read_dir(dir) else { eprintln!("ABMXCOL dir={dir} unreadable"); continue };
            let (mut cards, mut with_abm) = (0usize, 0usize);
            let (mut cards_missing, mut cards_missing_nonunit) = (0usize, 0usize);
            let (mut cards_have, mut cards_have_nonunit) = (0usize, 0usize);
            let mut per_bone = std::collections::BTreeMap::<String, (usize, usize)>::new();
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()).map(|x| !x.eq_ignore_ascii_case("png")).unwrap_or(true) { continue }
                let Ok(info) = crate::card::parse_card(&p) else { continue };
                cards += 1;
                if info.abm.is_empty() { continue }
                with_abm += 1;
                let (mut hit_missing, mut hit_missing_nonunit) = (false, false);
                let (mut hit_have, mut hit_have_nonunit) = (false, false);
                for b in &info.abm {
                    // 「非 1.0」＝ 任一 coord 的 scale／length 偏离 1、或 pos／rot 偏离 0。
                    let nonunit = b.coord.iter().any(|c| c.scale.iter().any(|v| (v - 1.0).abs() > 1e-6)
                        || (c.length - 1.0).abs() > 1e-6
                        || c.pos.iter().chain(c.rot.iter()).any(|v| v.abs() > 1e-6));
                    if MISSING.contains(&b.name.as_str()) {
                        hit_missing = true;
                        if nonunit { hit_missing_nonunit = true }
                        let slot = per_bone.entry(b.name.clone()).or_default();
                        slot.0 += 1;
                        if nonunit { slot.1 += 1 }
                    } else if HAVE.iter().any(|h| b.name.starts_with(h)) {
                        hit_have = true;
                        if nonunit { hit_have_nonunit = true }
                    }
                }
                if hit_missing { cards_missing += 1 }
                if hit_missing_nonunit { cards_missing_nonunit += 1 }
                if hit_have { cards_have += 1 }
                if hit_have_nonunit { cards_have_nonunit += 1 }
            }
            println!("ABMXCOL dir={dir} cards={cards} with_abm={with_abm} \
                missing7_cards={cards_missing} missing7_nonunit={cards_missing_nonunit} \
                have11_cards={cards_have} have11_nonunit={cards_have_nonunit}");
            let per: Vec<String> = per_bone.iter().map(|(b, (n, nu))| format!("{b}:{n}/{nu}nonunit")).collect();
            println!("ABMXCOL dir={dir} per_bone=[{}]", per.join(" "));
        }
    }
}
