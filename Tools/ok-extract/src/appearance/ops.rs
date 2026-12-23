//! Composite editor operations: one action a person takes in the original editor, expanded into the whole set of
//! fields that action writes, so the card is patched **once**.
//!
//! Why this exists. In the original (`ChaCustom/CvsHair.cs`) moving the hair colour picker is not one field: with the
//! four settings of `CustomBase.CustomSettingSave` — `hairSameSetting`, `hairAutoSetting`, `hairOutlineSetting`,
//! `hairGlossSetting`, **all four `true` in a fresh install** — it writes every hair slot's `baseColor`,
//! `startColor`, `endColor`, `outlineColor` and `glossColor`: up to 4 slots × 5 colours from one drag. Our editor's
//! property panel writes the one float the slider owns, so a card edited here never looks like a card edited there.
//! That is the real gap on the hair pages, not "the colours cannot be read" (the walk has always exposed them).
//!
//! Why one patch and not a burst of sets. Each `properties_apply` rewrites and reopens the card, so sending the
//! sixteen edits one at a time is both sixteen reopens and fifteen visible half-states (base changed, gradient not
//! yet). The expansion here returns the edits; the caller hands them to `patch_properties` in a single call.
//!
//! The constants are the original's and are not interchangeable: the automatic gradient is **-0.3 / +0.15**, while
//! "take the eyebrow (or underhair) colour as the hair colour" is **-0.2 / +0.1**. They look like the same idea.
//! Outline is **-0.4**, gloss **+0.3**, and both reset buttons recompute from each slot's *own* base colour.
//! `Docs/CHARACTER_EDITOR_PARITY_HAIR_EYES.md` §7 lists every write set with its source line.
use super::properties;
use serde_json::{Value as J, json};
use std::collections::BTreeMap;

/// Unity's `Color.RGBToHSV` / `Color.HSVToRGB` for the one thing the editor does with them: keep hue and saturation,
/// move value. Writing it as "scale the channels" (what `properties::restyle` does for the street's salon) gives a
/// different colour as soon as the hue is not grey, which is why this is here rather than reusing that.
pub(crate) fn shift_value(rgb: [f64; 3], by: f64) -> [f64; 3] {
    let (r, g, b) = (rgb[0], rgb[1], rgb[2]);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let v = (max + by).clamp(0.0, 1.0);
    if max <= 0.0 { return [v, v, v] } // black has no hue to keep: the original's HSVToRGB(h, s, v) returns grey
    let s = (max - min) / max;
    let h = if max == min { 0.0 } else if max == r { (g - b) / (max - min) / 6.0 }
        else if max == g { (2.0 + (b - r) / (max - min)) / 6.0 }
        else { (4.0 + (r - g) / (max - min)) / 6.0 };
    let h = if h < 0.0 { h + 1.0 } else { h };
    hsv_to_rgb(h, s, v)
}

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> [f64; 3] {
    let i = (h * 6.0).floor();
    let f = h * 6.0 - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - f * s), v * (1.0 - (1.0 - f) * s));
    match (i as i64).rem_euclid(6) {
        0 => [v, t, p], 1 => [q, v, p], 2 => [p, v, t],
        3 => [p, q, v], 4 => [t, p, v], _ => [v, p, q],
    }
}

/// Every editable property's current value, by key. The expansion reads the card through the same catalogue the UI
/// does, so an op can only touch fields the editor already admits to owning.
struct Now(BTreeMap<String, f64>, BTreeMap<String, String>);

impl Now {
    fn read(original: &[u8], outfit: usize) -> Result<Self, String> {
        let rows = properties::catalog_properties(original, outfit)?;
        // 第二份是**卡片本身的欄位**（`list_paths`，每個純量一行）。可編輯清單只吐浮點與布林
        // （`walk()` 的規矩），所以整數欄位 —— 瞳孔的圖樣 `id` 與漸層遮罩 `gradMaskId` —— 在第一份裡
        // **一個都沒有**：`eye_copy` 當初照原作把七個欄位都要過來，於是**每張卡都失敗**
        // （2026-12-18 實機按下去才發現，見 Docs/ERROR_LOG.md）。整數照原樣從卡片讀，寫回時走
        // `patch_paths`（那條路保留欄位型別，整數還是整數）。
        Ok(Now(rows.iter().filter_map(|p| Some((p["key"].as_str()?.to_string(), p["value"].as_f64()?))).collect(),
            properties::list_paths(original, outfit)?.into_iter().collect()))
    }

    /// 卡片上那個整數欄位（不在可編輯清單裡的那種）。不是整數就當作沒有，不四捨五入。
    fn int(&self, key: &str) -> Option<i64> { self.1.get(key)?.parse::<i64>().ok() }

    fn has(&self, key: &str) -> bool { self.0.contains_key(key) }

    /// A colour as the card stores it: four keys `<prefix>.0..3` (RGBA). Absent channels are not invented.
    fn colour(&self, prefix: &str) -> Option<[f64; 3]> {
        let c = |i: usize| self.0.get(&format!("{prefix}.{i}")).copied();
        Some([c(0)?, c(1)?, c(2)?])
    }

    /// The hair slots this card actually has. The original has four (`ChaFileDefine.HairKind`: back, front, side,
    /// option) and asks the enum for the count; we ask the card, so a card with more parts is dyed whole instead of
    /// its first four.
    fn hair_slots(&self) -> Vec<usize> {
        (0..16).filter(|i| self.has(&format!("hair.parts.{i}.baseColor.0"))).collect()
    }
}

/// The operations plus the caller's own per-field edits, as one list for one patch. An edit wins over an operation's
/// field: the editor stages a colour row while the person drags it, and the action is what that staged value means
/// (drag the main colour, then apply: the colour is the edit, the gradient and outline come from the operation), so
/// the value the person is looking at must not be overwritten by the expansion of their own drag.
/// 回傳兩份：可編輯清單上的那些欄位（照 `patch_properties` 的允許清單寫），以及**整數欄位**
/// （不在那份清單裡，照 `patch_paths` 按路徑寫，型別保持整數）。
pub(super) fn expand_with_edits(original: &[u8], outfit: usize, ops: &[J], edits: &[J])
    -> Result<(Vec<J>, Vec<(String, J)>), String> {
    let (rows, paths) = expand(original, outfit, ops)?;
    let mut out: BTreeMap<String, J> = rows.into_iter()
        .filter_map(|e| Some((e["key"].as_str()?.to_string(), e["value"].clone()))).collect();
    for edit in edits {
        let key = edit["key"].as_str().ok_or("修改清單缺少欄位名稱")?;
        out.insert(key.to_string(), edit["value"].clone());
    }
    Ok((out.into_iter().map(|(key, value)| json!({"key": key, "value": value})).collect(), paths))
}

/// `{"op": …}` → the edits it writes. The caller patches them in one go; a later op in the same list overwrites an
/// earlier one's field, in list order, exactly as clicking twice would.
pub(super) fn expand(original: &[u8], outfit: usize, ops: &[J]) -> Result<(Vec<J>, Vec<(String, J)>), String> {
    if ops.is_empty() || ops.len() > 64 { return Err("動作清單數量錯誤".into()) }
    let now = Now::read(original, outfit)?;
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    let mut paths: Vec<(String, J)> = Vec::new();
    for op in ops {
        let name = op["op"].as_str().ok_or("缺少動作名稱")?;
        match name {
            "hair_base_color" => hair_base_color(&now, op, &mut out)?,
            "hair_color_to_eyebrow_and_underhair" => {
                // The original takes slot 0's base colour, not the page you are on (CvsHair.cs btnReflectColor).
                let c = now.colour("hair.parts.0.baseColor").ok_or("卡片沒有頭髮顏色欄位")?;
                set_colour(&now, "face.eyebrowColor", c, &mut out);
                set_colour(&now, "body.underhairColor", c, &mut out);
            }
            "hair_from_eyebrow" | "hair_from_underhair" => {
                let from = if name == "hair_from_eyebrow" { "face.eyebrowColor" } else { "body.underhairColor" };
                let c = now.colour(from).ok_or("卡片沒有這個顏色欄位")?;
                for slot in now.hair_slots() {
                    set_colour(&now, &format!("hair.parts.{slot}.baseColor"), c, &mut out);
                    set_colour(&now, &format!("hair.parts.{slot}.startColor"), shift_value(c, -0.2), &mut out);
                    set_colour(&now, &format!("hair.parts.{slot}.endColor"), shift_value(c, 0.1), &mut out);
                }
            }
            "eyebrow_from_hair" | "eyebrow_from_underhair" |
            "underhair_from_hair" | "underhair_from_eyebrow" |
            "eyebrow_to_hair_and_underhair" | "underhair_to_hair_and_eyebrow" => {
                let (from,to) = match name {
                    "eyebrow_from_hair" => ("hair.parts.0.baseColor","face.eyebrowColor"),
                    "eyebrow_from_underhair" | "underhair_to_hair_and_eyebrow" => ("body.underhairColor","face.eyebrowColor"),
                    "underhair_from_hair" => ("hair.parts.0.baseColor","body.underhairColor"),
                    _ => ("face.eyebrowColor","body.underhairColor"),
                };
                let rgb=now.colour(from).ok_or("缺少来源颜色")?;
                let alpha=now.0.get(&format!("{from}.3")).copied().unwrap_or(1.0);
                let copy_alpha=|key:&str, alpha:f64, out:&mut BTreeMap<String,f64>| {
                    let key=format!("{key}.3");
                    if now.has(&key) { out.insert(key,alpha); }
                };
                set_colour(&now,to,rgb,&mut out);
                copy_alpha(to,alpha,&mut out);
                if matches!(name,"eyebrow_to_hair_and_underhair"|"underhair_to_hair_and_eyebrow") {
                    for slot in now.hair_slots() {
                        let prefix=format!("hair.parts.{slot}");
                        for (field,rgb,alpha) in [("baseColor",rgb,alpha),
                            ("startColor",shift_value(rgb,-0.2),1.0),("endColor",shift_value(rgb,0.1),1.0)] {
                            let key=format!("{prefix}.{field}");
                            set_colour(&now,&key,rgb,&mut out);
                            copy_alpha(&key,alpha,&mut out);
                        }
                    }
                }
            }
            "hair_reset_outline" | "hair_reset_gloss" => {
                let (field, by) = if name == "hair_reset_outline" { ("outlineColor", -0.4) } else { ("glossColor", 0.3) };
                for slot in now.hair_slots() {
                    // Each slot from its own base colour, not from the page's: the reset buttons walk the array.
                    let base = now.colour(&format!("hair.parts.{slot}.baseColor")).ok_or("卡片沒有頭髮顏色欄位")?;
                    set_colour(&now, &format!("hair.parts.{slot}.{field}"), shift_value(base, by), &mut out);
                }
            }
            "eye_copy" => {
                // `PupilInfo.Copy`: seven fields in one write, so "copy the left eye" cannot leave the gradient behind.
                let from = op["from"].as_u64().filter(|i| *i < 2).ok_or("眼睛來源只能是 0 或 1")? as usize;
                let to = 1 - from;
                for field in ["baseColor", "subColor"] {
                    let c = now.colour(&format!("face.pupil.{from}.{field}")).ok_or("卡片沒有瞳孔顏色欄位")?;
                    set_colour(&now, &format!("face.pupil.{to}.{field}"), c, &mut out);
                    let alpha = format!("face.pupil.{from}.{field}.3");
                    if let Some(value)=now.0.get(&alpha) {
                        out.insert(format!("face.pupil.{to}.{field}.3"),*value);
                    }
                }
                for field in ["gradBlend", "gradOffsetY", "gradScale"] {
                    let key = format!("face.pupil.{from}.{field}");
                    let v = *now.0.get(&key).ok_or("卡片沒有瞳孔欄位")?;
                    // As the card has it: the editable list's way of writing rounds these to what their sliders show, and the
                    // copy was then a shade off the eye it came from (2026-12-23).
                    paths.push((format!("face.pupil.{to}.{field}"), json!(v)));
                }
                // 圖樣與漸層遮罩是整數，可編輯清單裡沒有它們（見 `Now::read`）。原作的 `PupilInfo.Copy`
                // 連它們一起複製，所以這裡照樣複製，只是走按路徑寫的那條路。
                for field in ["id", "gradMaskId"] {
                    let key = format!("face.pupil.{from}.{field}");
                    let v = now.int(&key).ok_or("卡片沒有瞳孔欄位")?;
                    paths.push((format!("face.pupil.{to}.{field}"), json!(v)));
                }
            }
            _ => return Err(format!("不支援的動作：{name}")),
        }
    }
    Ok((out.into_iter().map(|(key, value)| json!({"key": key, "value": value})).collect(), paths))
}

/// The colour picker on a hair page, with the four settings of the original. Each flag defaults to **true**, as in a
/// fresh install: a caller that sends none gets the original's behaviour, not the single-field one.
fn hair_base_color(now: &Now, op: &J, out: &mut BTreeMap<String, f64>) -> Result<(), String> {
    let field = op["field"].as_str().unwrap_or("baseColor");
    if !matches!(field, "baseColor" | "startColor" | "endColor" | "outlineColor" | "glossColor") {
        return Err("未知的髮色欄位".into());
    }
    let rgba = op["rgba"].as_array().ok_or("缺少顏色")?;
    if rgba.len() < 3 { return Err("顏色需要三或四個數值".into()) }
    let mut c = [0.0; 3];
    for (i, slot) in c.iter_mut().enumerate() {
        let n = rgba[i].as_f64().ok_or("顏色格式錯誤")?;
        if !(0.0..=1.0).contains(&n) { return Err("顏色超出 0..1".into()) }
        *slot = n;
    }
    let flag = |key: &str| op[key].as_bool().unwrap_or(true);
    let (same, auto, outline, gloss) = (flag("same"), flag("auto"), flag("outline"), flag("gloss"));
    let slots: Vec<usize> = if same { now.hair_slots() } else {
        let slot = op["slot"].as_u64().unwrap_or(0) as usize;
        if !now.has(&format!("hair.parts.{slot}.{field}.0")) { return Err("卡片沒有這個頭髮槽位的顏色".into()) }
        vec![slot]
    };
    if slots.is_empty() { return Err("卡片沒有頭髮顏色欄位".into()) }
    for slot in slots {
        let at = |field: &str| format!("hair.parts.{slot}.{field}");
        set_colour(now, &at(field), c, out);
        if field != "baseColor" { continue; }
        if auto {
            set_colour(now, &at("startColor"), shift_value(c, -0.3), out);
            set_colour(now, &at("endColor"), shift_value(c, 0.15), out);
        }
        if outline { set_colour(now, &at("outlineColor"), shift_value(c, -0.4), out) }
        if gloss { set_colour(now, &at("glossColor"), shift_value(c, 0.3), out) }
    }
    Ok(())
}

/// Write R, G and B, and leave alpha alone — the original's colour windows for hair keep it (`_useAlpha: false`),
/// and a colour whose channels this card does not have is skipped rather than created.
fn set_colour(now: &Now, prefix: &str, rgb: [f64; 3], out: &mut BTreeMap<String, f64>) {
    for (i, v) in rgb.iter().enumerate() {
        let key = format!("{prefix}.{i}");
        if now.has(&key) { out.insert(key, *v); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_hair_colour_respects_each_slots_linkage() {
        let fields = ["baseColor", "startColor", "endColor", "outlineColor", "glossColor"];
        let mut current = BTreeMap::new();
        for slot in 0..4 {
            for field in fields {
                for channel in 0..4 {
                    current.insert(format!("hair.parts.{slot}.{field}.{channel}"), 0.5);
                }
            }
        }
        let now = Now(current, BTreeMap::new());
        for field in &fields[1..] {
            for same in [true, false] {
                let mut edits = BTreeMap::new();
                hair_base_color(&now, &json!({
                    "field": field, "same": same, "slot": 2, "rgba": [0.1, 0.2, 0.3]
                }), &mut edits).unwrap();
                assert_eq!(edits.len(), if same { 12 } else { 3 });
                for slot in 0..4 {
                    for (channel, value) in [0.1, 0.2, 0.3].into_iter().enumerate() {
                        let key = format!("hair.parts.{slot}.{field}.{channel}");
                        assert_eq!(edits.get(&key).copied(), (same || slot == 2).then_some(value));
                    }
                }
            }
        }
    }

    /// Hue and saturation survive a value shift; the original clamps rather than wrapping, so a bright colour's
    /// "+0.3 gloss" stops at white instead of coming back round as black.
    #[test]
    fn a_value_shift_keeps_the_hue_and_clamps() {
        let brown = [0.4, 0.25, 0.1];
        let darker = shift_value(brown, -0.3);
        assert!(darker.iter().zip(brown).all(|(a, b)| *a < b + 1e-9), "{darker:?}");
        let hue = |c: [f64; 3]| (c[1] - c[2]) / (c[0] - c[2]);
        assert!((hue(darker) - hue(brown)).abs() < 1e-6, "hue moved: {darker:?}");
        assert_eq!(shift_value([1.0, 1.0, 1.0], 0.3), [1.0, 1.0, 1.0]);
        assert_eq!(shift_value([0.0, 0.0, 0.0], -0.4), [0.0, 0.0, 0.0]);
    }

    /// Black keeps no hue in the original either (`RGBToHSV` of black gives s = 0), so lightening it must give grey
    /// and not a colour out of nowhere.
    #[test]
    fn black_lightens_to_grey() {
        let grey = shift_value([0.0, 0.0, 0.0], 0.3);
        assert!((grey[0] - 0.3).abs() < 1e-9 && grey[0] == grey[1] && grey[1] == grey[2], "{grey:?}");
    }
}

#[cfg(test)]
mod merge_tests {
    use super::*;
    use serde_json::json;

    /// The staged row wins over the same field coming out of an operation: the person is looking at the colour they
    /// dragged, and an expansion of their own drag must not replace it with a recomputed one. Skipped where the card
    /// is absent -- cards are not in version control, so this runs on a machine that has one.
    #[test]
    fn a_staged_edit_wins_over_the_operations_field() {
        let card = std::path::Path::new("../../Content/CharacterCards/StreetHeroines/alice.png");
        if !card.exists() { return }
        let bytes = std::fs::read(card).unwrap();
        let (rows, _paths) = expand_with_edits(&bytes, 0,
            &[json!({"op": "hair_base_color", "rgba": [0.2, 0.6, 0.9]})],
            &[json!({"key": "hair.parts.0.baseColor.0", "value": 0.9})]).unwrap();
        let at = |key: &str| rows.iter().find(|r| r["key"] == key).map(|r| r["value"].as_f64().unwrap());
        // The dragged channel keeps the staged value; the fields only the operation writes come from the operation
        // (gradient start at value -0.3, so 0.6 on the blue channel), and the whole set is still one list.
        assert_eq!(at("hair.parts.0.baseColor.0"), Some(0.9));
        assert_eq!(at("hair.parts.0.baseColor.2"), Some(0.9));
        assert_eq!(at("hair.parts.0.startColor.2").map(|v| (v * 1000.).round()), Some(600.));
        assert!(rows.len() >= 60, "one write, every field the action touches: {}", rows.len());
    }

    /// 原作的 `PupilInfo.Copy` 連圖樣與漸層遮罩一起複製，而那兩個是**整數**，可編輯清單
    /// （`catalog_properties`，只吐浮點與布林）裡一個都沒有 ⇒ 舊的 `eye_copy` 向那份清單要它們，
    /// **每張卡都回「卡片沒有瞳孔欄位」**（2026-12-18 在讀卡器裡按下去才發現）。這個測試盯著兩件事：
    /// 前提（整數不在清單裡）還成立，以及整數確實從卡片本身讀出來、走按路徑寫的那條路。
    #[test]
    fn eye_copy_carries_the_integer_fields_the_editable_list_never_shows() {
        let card = std::path::Path::new("../../Content/CharacterCards/StreetHeroines/alice.png");
        if !card.exists() { return }
        let bytes = std::fs::read(card).unwrap();
        let listed = properties::catalog_properties(&bytes, 0).unwrap();
        assert!(!listed.iter().any(|p| p["key"] == "face.pupil.0.id"),
            "可編輯清單竟然有整數欄位了：這個測試的前提與 eye_copy 的寫法都要重想");
        // 讓兩眼的圖樣不同，才看得出有沒有真的複製過去。
        let two = properties::patch_paths(&bytes, 0, &[("face.pupil.1.id".into(), json!(7))]).unwrap();
        let on_card: BTreeMap<String, String> = properties::list_paths(&two, 0).unwrap().into_iter().collect();
        let id0: i64 = on_card["face.pupil.0.id"].parse().unwrap();
        assert_eq!(on_card["face.pupil.1.id"], "7", "前置的改寫沒生效，後面的比對就沒有意義");
        assert_ne!(id0, 7, "這張卡左眼本來就是 7，換一個值再測");

        let (rows, paths) = expand(&two, 0, &[json!({"op": "eye_copy", "from": 0})]).unwrap();
        let path_at = |key: &str| paths.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_i64().unwrap());
        assert_eq!(path_at("face.pupil.1.id"), Some(id0), "圖樣沒有跟著複製");
        assert!(path_at("face.pupil.1.gradMaskId").is_some(), "漸層遮罩沒有跟著複製");
        // 顏色與三個漸層數值照舊走可編輯清單那條路，而且寫的是**右眼**。
        assert!(rows.iter().any(|r| r["key"] == "face.pupil.1.baseColor.0"));
        assert!(paths.iter().any(|(k, _)| k == "face.pupil.1.gradScale"));
        assert!(!rows.iter().any(|r| r["key"] == "face.pupil.0.baseColor.0"), "來源那一眼不該被改");
        // 寫回去真的成立（整數欄位在 patch_paths 那條路上還是整數）。
        let after = properties::patch_paths(&two, 0, &paths).unwrap();
        let back: BTreeMap<String, String> = properties::list_paths(&after, 0).unwrap().into_iter().collect();
        assert_eq!(back["face.pupil.1.id"], id0.to_string());
    }
}
