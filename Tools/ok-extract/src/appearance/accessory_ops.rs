//! The original editor's accessory copy and transfer (`ChaCustom/CvsAccessoryCopy.cs`, `CvsAccessoryChange.cs`):
//!
//! - `{"op":"accessory_transfer","from":a,"to":b}`: slot `a` of the shown outfit copied onto slot `b` of the same outfit
//!   (the "轉移" window; the original keeps the source slot too).
//! - `{"op":"accessory_swap","a":x,"b":y}`: the two slots of the shown outfit exchanged (the change window's 互換,
//!   which the original does by copying twice through its own buffer).
//! - `{"op":"accessory_copy","from_outfit":o,"to_outfit":d,"slots":[..]}` copies the selected slots to the
//!   same slots in `d`. Omitting `to_outfit` uses the shown outfit.
//!
//! What moves is the slot's `ChaFileAccessory.PartsInfo` (kind, item, parent, the three move sets, colours, hide
//! category, no-shake) and the sideloader resolve row that says which zipmod item the id is
//! (`outfit<o>.accessory<s>.ChaFileAccessory.PartsInfo.id`): without that row a mod accessory copied by id alone would
//! open as whatever another mod numbers the same. Material Editor rows follow the slot in the same write.
//! Other plugins can handle their own data on
//! `reader.accessory_copy` / `reader.accessory_transfer` (Docs/OK_MOD_HOOKS.md).
//!
//! **MoreAccessories' extra slots (20 and up) are included** since 痛点 §8c: such a slot lives in two places -- its
//! `PartsInfo` in the `Coordinate` blob (the card keeps the whole array: measured on C001, outfit 0's blob holds 51
//! parts for 20 base + 31 extra slots) and its `<accessory>` node in the plugin's own KKEx XML -- so `apply` writes
//! both halves, and the sideloader resolve rows need nothing new (they already spell an extra slot the same way:
//! `outfit0.accessory21.ChaFileAccessory.PartsInfo.id`). Copying **between** the two kinds (a base slot onto an extra
//! one or back) is refused rather than half-done: it would mean building one record out of the other.
use super::*;
use serde_json::Value as J;

pub(super) const NAMES: &[&str] = &["accessory_transfer", "accessory_copy", "accessory_swap"];

/// (source outfit, source slot, destination slot) for every op, the destination outfit being `outfit`.
fn moves(outfit: usize, ops: &[J]) -> Result<Vec<(usize, usize, usize)>, String> {
    // The card's own 20 slots plus MoreAccessories' extra ones. The real upper bound is the card's -- how many slots
    // that outfit actually has -- and it is checked in `apply`, against the data; this is only the syntactic bound
    // (the same 20+4096 `changes` uses, whose 4096 is `extra`'s own guard).
    let slot = |v: &J, what: &str| v.as_u64().map(|n| n as usize).filter(|n| *n < 20 + 4096).ok_or_else(|| format!("{what} 不是飾品欄"));
    if ops.is_empty() || ops.len()>64 {return Err("動作清單數量錯誤".into());}
    let mut out = Vec::new();
    for op in ops {
        match op["op"].as_str().unwrap_or("") {
            "accessory_transfer" => {
                let (from, to) = (slot(&op["from"], "from")?, slot(&op["to"], "to")?);
                if from == to { return Err("來源和目的是同一個飾品欄".into()); }
                out.push((outfit, from, to));
            }
            // `{"op":"accessory_swap","a":x,"b":y}`: the two slots exchanged. Expressed as the two moves x->y and
            // y->x, which is correct here because `apply` reads every source before it writes any destination; the
            // plugin's XML half is the one place that has to know it is a swap (see `apply`).
            "accessory_swap" => {
                let (a, b) = (slot(&op["a"], "a")?, slot(&op["b"], "b")?);
                if a == b { return Err("來源和目的是同一個飾品欄".into()); }
                if (a >= 20) != (b >= 20) { return Err(format!("飾品欄 {a} 和 {b} 一個是卡片本身的欄、一個是額外飾品欄，不能互換")); }
                out.push((outfit, a, b));
                out.push((outfit, b, a));
            }
            "accessory_copy" => {
                let from_outfit = op["from_outfit"].as_u64().map(|n| n as usize).ok_or("缺少 from_outfit")?;
                if from_outfit == outfit { return Err("來源和目的是同一套服裝".into()); }
                let slots = op["slots"].as_array().filter(|a| !a.is_empty()).ok_or("缺少要複製的飾品欄")?;
                if slots.len()>4116{return Err("配件欄位數量錯誤".into());}
                let mut seen=std::collections::HashSet::new();
                for s in slots {
                    let s=slot(s,"slots")?;
                    if !seen.insert(s){return Err("重複指定配件欄位".into());}
                    out.push((from_outfit,s,s));
                }
            }
            other => return Err(format!("不支援的動作：{other}")),
        }
    }
    if ops.len()>1 && out.len()>64 { return Err("動作清單數量錯誤".into()); }
    Ok(out)
}

/// Decode the accessory payload after the length-prefixed clothes payload.
pub(super) fn parts_of(blocks: &BTreeMap<String, Vec<u8>>, outfit: usize) -> Result<Vec<Value>, String> {
    let coordinate=decode(blocks.get("Coordinate").ok_or("缺少服裝區塊")?)?;
    let slot=match &coordinate {
        Value::Array(outfits)=>outfits.get(outfit).ok_or("服裝索引超出範圍")?,
        single=>single,
    };
    let mut bytes=std::io::Cursor::new(slot.as_slice().ok_or("服裝資料格式錯誤")?);
    let clothes=crate::card::read_i32_le(&mut bytes)?;
    let start=4+u64::try_from(clothes).map_err(|_|"服裝長度錯誤")?;
    bytes.set_position(start);
    let size=usize::try_from(crate::card::read_i32_le(&mut bytes)?).map_err(|_|"飾品長度錯誤")?;
    let from=bytes.position() as usize;
    let mut accessory=decode(bytes.get_ref().get(from..from+size).ok_or("飾品資料截斷")?)?;
    at(&mut accessory,"parts")?.as_array().cloned().ok_or_else(||"飾品資料格式錯誤".into())
}

pub(super) fn resolve_property(outfit: usize, slot: usize) -> String { format!("outfit{outfit}.accessory{slot}.ChaFileAccessory.PartsInfo.id") }

/// The resolver rows' list in a KKEx map (either key spelling), created when absent.
pub(super) fn resolver_rows(kkex: &mut Value) -> Result<&mut Vec<Value>, String> {
    const NEW: &str = "com.bepis.sideloader.universalautoresolver";
    const OLD: &str = "EC.Core.Sideloader.UniversalAutoResolver";
    let has = |v: &Value, k: &str| v.as_map().is_some_and(|m| m.iter().any(|(x, _)| x.as_str() == Some(k)));
    let key = if !has(kkex, NEW) && has(kkex, OLD) { OLD } else { NEW };
    if !has(kkex, key) { set(kkex, key, Value::Array(vec![1.into(), Value::Map(vec![("info".into(), Value::Array(Vec::new()))])]))?; }
    let Value::Map(map) = kkex else { return Err("模組資料格式不支援".into()) };
    let plugin = map.iter_mut().find(|(k, _)| k.as_str() == Some(key)).map(|(_, v)| v).ok_or("解析器資料不足")?;
    let data = match plugin {
        Value::Array(a) => a.get_mut(1).ok_or("解析器資料不足")?,
        v => v,
    };
    match at(data, "info")? { Value::Array(list) => Ok(list), _ => Err("解析器清單格式不支援".into()) }
}

pub(super) fn row_property(row: &Value) -> Option<String> {
    let mut v = match row { Value::Binary(b) => decode(b).ok()?, v => v.clone() };
    at(&mut v, "Property").ok()?.as_str().map(str::to_owned)
}

/// `{"op":"accessory_transfer"|"accessory_copy", ...}` applied to `original`'s outfit `outfit`, as one write.
pub(super) fn apply(original: &[u8], outfit: usize, ops: &[J]) -> Result<Vec<u8>, String> {
    let outfit = match ops.iter().find(|op| op.get("to_outfit").is_some()) {
        Some(op) if ops.len() == 1 && op["op"] == "accessory_copy" => {
            op["to_outfit"].as_u64().and_then(|n| usize::try_from(n).ok()).ok_or("目標服裝格式錯誤")?
        }
        Some(_) => return Err("指定目標服裝的配件複製必須單獨送出".into()),
        None => outfit,
    };
    let moves = moves(outfit, ops)?;
    let mut blocks = blocks_from_card(original)?;
    // Sources read before anything is written: a transfer list may chain (0->1, 1->2 copies the old slot 1).
    let mut sources = BTreeMap::new();
    let mut extra_sources = BTreeMap::new();
    for &(o, s, _) in &moves {
        if let std::collections::btree_map::Entry::Vacant(entry) = sources.entry(o) {
            entry.insert(parts_of(&blocks, o)?);
        }
        if s<20 {sources[&o].get(s).ok_or("飾品欄超出範圍")?;}
        else if !extra_sources.contains_key(&(o,s)){
            extra_sources.insert((o,s),super::extra::slot_attributes(&blocks,o,s)?);
        }
    }
    properties::sections(&mut blocks, outfit, |name, v| {
        if name != "accessory" { return Ok(()); }
        let Value::Array(parts) = at(v, "parts")? else { return Err("飾品資料格式錯誤".into()) };
        for &(o,s,to) in &moves {
            // Name both slots, as the swap (`accessory_swap`) and the later arm of this copy do: "you cannot copy
            // between those" is no help when the player does not know which of the two was the extra one. The
            // short sentence that stood here from 2026-12-21 dropped the numbers, and
            // `copying_between_a_base_slot_and_an_extra_slot_is_refused` caught it.
            if (s>=20)!=(to>=20){return Err(format!("飾品欄 {s} 和 {to} 一個是卡片本身的欄、一個是額外飾品欄，不能互相複製"));}
            let Some(dst)=parts.get_mut(to) else {
                if to>=20 {continue;}
                return Err("飾品欄超出範圍".into());
            };
            if let Some(src)=sources[&o].get(s){*dst=src.clone();}
            if let Some(attrs)=extra_sources.get(&(o,s)){
                for (field,raw) in attrs{
                    let value=match field.as_str(){
                        "type"|"id"|"hideCategory"=>raw.parse::<i32>().ok().map(Value::from),
                        "parentKey"=>Some(Value::from(raw.as_str())),
                        "noShake"|"partsOfHead"=>Some(Value::Boolean(raw.eq_ignore_ascii_case("true"))),
                        _=>raw.parse::<f32>().ok().filter(|v|v.is_finite()).map(Value::F32),
                    };
                    if let Some(value)=value{super::extra::mirror_field(dst,field,value)?;}
                }
            }
        }
        Ok(())
    })?;
    if let Some(raw) = blocks.get("KKEx").cloned() {
        let mut kkex = decode(&raw)?;
        // The extra slots of MoreAccessories (痛点 §8c). A slot of 20 and up is kept in **two** places: its
        // `PartsInfo` in the `Coordinate` blob, which the loop above has already copied (measured on C001: outfit 0's
        // blob holds 51 parts, 20 base + 31 extra), and its `<accessory>` node in this plugin's XML, which is what
        // the plugin itself reads and which carries `parentKey`, the move sets and the colours. So an extra slot
        // needs both halves, and this is the second one.
        //
        // **Mixed directions are refused, not half-done.** Copying a base slot onto an extra one (or back) would mean
        // building one record out of the other -- the XML node out of a `PartsInfo` map, attribute by attribute -- and
        // a mapping that silently drops a field is exactly how "it copied" and "it copied wrong" become
        // indistinguishable. Refusing says so out loud; it is its own knife.
        // A swap arrives here as the pair (s->to) and (to->s). Two `copy_slot` calls would be wrong -- the first
        // overwrites the node the second still has to read -- so the pair is recognised and swapped once.
        let mut swapped_pairs: Vec<(usize, usize)> = Vec::new();
        for &(o, s, to) in &moves {
            let is_swap = o == outfit && moves.iter().any(|&(p, x, y)| p == outfit && x == to && y == s);
            match (s >= 20, to >= 20) {
                (true, true) if is_swap => {
                    let pair = (s.min(to), s.max(to));
                    if !swapped_pairs.contains(&pair) { super::extra::swap_slots(&mut kkex, outfit, s, outfit, to)?; swapped_pairs.push(pair); }
                }
                (true, true) => super::extra::copy_slot(&mut kkex, o, s, outfit, to)?,
                (false, false) => {}
                _ => return Err(format!("飾品欄 {s} 和 {to} 一個是卡片本身的欄、一個是額外飾品欄，不能互相複製")),
            }
        }
        let rows = resolver_rows(&mut kkex)?;
        let old: Vec<(Option<String>, Value)> = rows.iter().map(|r| (row_property(r), r.clone())).collect();
        for &(o, s, to) in &moves {
            let (src, dst) = (resolve_property(o, s), resolve_property(outfit, to));
            let row = old.iter().find(|(p, _)| p.as_deref() == Some(src.as_str())).map(|(_, r)| r.clone());
            rows.retain(|r| row_property(r).as_deref() != Some(dst.as_str()));
            if let Some(row) = row {
                let mut v = match &row { Value::Binary(b) => decode(b)?, v => v.clone() };
                set(&mut v, "Property", dst.as_str().into())?;
                rows.push(match row { Value::Binary(_) => Value::Binary(encode(&v)?), _ => v });
            }
        }
        super::material_ops::replace_accessory_slots(&mut kkex, outfit, &moves)?;
        blocks.insert("KKEx".into(), encode(&kkex)?);
    }
    write_blocks(original, blocks)
}

#[cfg(test)]
mod extra_slot_diag {
    use super::*;

    /// **Where does the 20-slot wall actually sit, and what would a copy of an extra slot have to carry?**
    /// (痛点 §8c: copy/transfer "對那些槽是明確拒絕的". Printed before deciding whether this is a missing ability or a
    /// missing wire.)
    fn c001() -> Option<Vec<u8>> {
        crate::gamefs::read(std::path::Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C001.png"))).ok()
    }
    fn xml_node(bytes: &[u8], outfit: usize, slot: usize) -> Option<String> {
        let blocks = blocks_from_card(bytes).ok()?;
        let mut v = decode(blocks.get("KKEx")?).ok()?;
        let xml = super::super::extra::xml_for_diag(&mut v)?;
        let doc = roxmltree::Document::parse(&xml).ok()?;
        let n = doc.descendants().find(|n| n.has_tag_name("accessorySet")
            && n.attribute("type").and_then(|v| v.parse::<usize>().ok()) == Some(outfit))?
            .children().filter(|n| n.has_tag_name("accessory")).nth(slot - 20)?;
        Some(xml[n.range()].to_string())
    }
    fn resolver_props(bytes: &[u8]) -> Vec<String> {
        let blocks = blocks_from_card(bytes).unwrap();
        let mut kkex = decode(blocks.get("KKEx").unwrap()).unwrap();
        resolver_rows(&mut kkex).unwrap().iter().filter_map(row_property).collect()
    }

    /// **Copying an extra slot copies both halves of it.** (痛点 §8c; before this, any slot of 20 and up was refused.)
    ///
    /// The denominator, measured on C001 and printed by the diagnostic above: outfit 0 has **31 extra slots** (19 of
    /// them worn) and its blob holds **51 parts**; outfits 1..6 have **6 extra slots** (2 worn each). The two slots
    /// this copies are chosen for what they test: **slot 20** is an original item (no sideloader resolve row) and
    /// **slot 21** is a mod item (its row is `outfit0.accessory21.…`), so one copy exercises the row path and the
    /// other proves it is not required.
    #[test]
    fn copying_an_extra_slot_carries_its_xml_node_and_its_resolve_row() {
        let Some(bytes) = c001() else { return };
        let blocks = blocks_from_card(&bytes).unwrap();
        let before_src = super::super::extra::worn(&blocks, 0).unwrap();
        let before_dst = super::super::extra::worn(&blocks, 1).unwrap();
        // Liveness: the source wears these two, the destination does not.
        assert!(before_src.iter().any(|(s, _, _)| *s == 20) && before_src.iter().any(|(s, _, _)| *s == 21),
            "C001 outfit 0 no longer wears extra slots 20 and 21: {before_src:?}");
        assert!(!before_dst.iter().any(|(s, _, _)| *s == 20 || *s == 21),
            "C001 outfit 1 already wears those slots, so nothing would move: {before_dst:?}");
        assert!(resolver_props(&bytes).iter().any(|p| p == "outfit0.accessory21.ChaFileAccessory.PartsInfo.id"),
            "slot 21's resolve row is gone, so this test no longer covers the row path");
        let ops = vec![serde_json::json!({"op":"accessory_copy","from_outfit":0,"slots":[20,21]})];
        let after_bytes = apply(&bytes, 1, &ops).unwrap();
        let after_blocks = blocks_from_card(&after_bytes).unwrap();
        let after_dst = super::super::extra::worn(&after_blocks, 1).unwrap();
        eprintln!("ACCCOPY src={before_src:?} dst_before={before_dst:?} dst_after={after_dst:?}");
        for slot in [20usize, 21] {
            let want = before_src.iter().find(|(s, _, _)| *s == slot).unwrap();
            let got = after_dst.iter().find(|(s, _, _)| *s == slot)
                .unwrap_or_else(|| panic!("outfit 1 did not get extra slot {slot}: {after_dst:?}"));
            assert_eq!((got.1.as_str(), got.2.as_str()), (want.1.as_str(), want.2.as_str()), "extra slot {slot} came over wrong");
            // The whole node, attribute for attribute: the move sets and colours travel too.
            assert_eq!(xml_node(&after_bytes, 1, slot), xml_node(&bytes, 0, slot), "extra slot {slot}'s node is not the source's");
        }
        // The source outfit keeps its slots (the original's copy window does too).
        assert_eq!(super::super::extra::worn(&after_blocks, 0).unwrap(), before_src, "the source outfit changed");
        // The resolve row for the mod item now names the destination, and the one that never existed was not invented.
        let props = resolver_props(&after_bytes);
        assert!(props.iter().any(|p| p == "outfit1.accessory21.ChaFileAccessory.PartsInfo.id"), "slot 21's resolve row did not follow");
        assert!(props.iter().any(|p| p == "outfit0.accessory21.ChaFileAccessory.PartsInfo.id"), "the source's resolve row was taken away");
        // The card's own 20 slots of the destination outfit are untouched.
        let (b0, b1) = (parts_of(&blocks, 1).unwrap(), parts_of(&after_blocks, 1).unwrap());
        assert_eq!(b0.len(), b1.len(), "the destination outfit's parts array changed length");
        for slot in 0..20 { assert!(b0[slot] == b1[slot], "base slot {slot} of the destination changed"); }
        assert!(b0[20] != b1[20] || b0[21] != b1[21], "neither extra part changed in the blob, so only the XML moved");
    }

    /// **A swap exchanges both halves of both slots.** Written because the obvious implementation -- two copies --
    /// is wrong in the plugin's XML: the first one overwrites the node the second still has to read, and the result
    /// is both slots holding what the source held. This asserts the thing that implementation would get wrong.
    ///
    /// Slots 20 and 21 of C001's outfit 0 again (one original item, one mod item with a resolve row), so the swap is
    /// exercised on the XML half and the row half at once.
    #[test]
    fn swapping_two_extra_slots_exchanges_their_nodes_and_rows() {
        let Some(bytes) = c001() else { return };
        let blocks = blocks_from_card(&bytes).unwrap();
        let before = super::super::extra::worn(&blocks, 0).unwrap();
        let worn = |slot: usize, list: &[(usize, String, String)]| list.iter().find(|(s, _, _)| *s == slot).cloned();
        let (was20, was21) = (worn(20, &before), worn(21, &before));
        assert!(was20.is_some() && was21.is_some(), "C001 outfit 0 no longer wears extra slots 20 and 21: {before:?}");
        let (node20, node21) = (xml_node(&bytes, 0, 20), xml_node(&bytes, 0, 21));
        assert!(node20 != node21, "the two slots hold the same node, so a swap would be invisible");
        let after_bytes = apply(&bytes, 0, &[serde_json::json!({"op":"accessory_swap","a":20,"b":21})]).unwrap();
        let after_blocks = blocks_from_card(&after_bytes).unwrap();
        let after = super::super::extra::worn(&after_blocks, 0).unwrap();
        eprintln!("ACCSWAP before={before:?} after={after:?}");
        // The nodes crossed over -- not both equal to one of them, which is what two copies would leave.
        assert_eq!(xml_node(&after_bytes, 0, 20), node21, "slot 20 did not get slot 21's node");
        assert_eq!(xml_node(&after_bytes, 0, 21), node20, "slot 21 did not get slot 20's node");
        assert_eq!(worn(20, &after).map(|w| (w.1, w.2)), was21.clone().map(|w| (w.1, w.2)), "slot 20 is not wearing what 21 wore");
        assert_eq!(worn(21, &after).map(|w| (w.1, w.2)), was20.clone().map(|w| (w.1, w.2)), "slot 21 is not wearing what 20 wore");
        // Every other extra slot stayed where it was.
        for (slot, a, b) in &before {
            if *slot == 20 || *slot == 21 { continue; }
            assert_eq!(worn(*slot, &after).map(|w| (w.1, w.2)), Some((a.clone(), b.clone())), "extra slot {slot} moved");
        }
        // The resolve row that named slot 21 now names slot 20 (the mod item went there) and no row was invented.
        let props = resolver_props(&after_bytes);
        assert!(props.iter().any(|p| p == "outfit0.accessory20.ChaFileAccessory.PartsInfo.id"), "the mod item's resolve row did not follow it");
        // The card's own 20 slots are untouched.
        let (b0, b1) = (parts_of(&blocks, 0).unwrap(), parts_of(&after_blocks, 0).unwrap());
        for slot in 0..20 { assert!(b0[slot] == b1[slot], "base slot {slot} changed"); }
    }

    /// A swap between a base slot and an extra slot is refused, like the copy between them.
    #[test]
    fn swapping_a_base_slot_with_an_extra_slot_is_refused() {
        let Some(bytes) = c001() else { return };
        let refused = match apply(&bytes, 0, &[serde_json::json!({"op":"accessory_swap","a":3,"b":21})]) {
            Err(e) => e,
            Ok(_) => panic!("swapping slot 3 with extra slot 21 was allowed"),
        };
        assert!(refused.contains("3") && refused.contains("21"), "the refusal does not name both slots: {refused}");
    }

    /// Copying between the card's own slots and MoreAccessories' is refused, and says which two slots.
    #[test]
    fn copying_between_a_base_slot_and_an_extra_slot_is_refused() {
        let Some(bytes) = c001() else { return };
        // `unwrap_err` is deliberately not used here: the Ok side is a whole card, and a failing assertion would
        // print every byte of it (a reverse arm did exactly that once).
        let refused = |from: u64, to: u64| match apply(&bytes, 0, &[serde_json::json!({"op":"accessory_transfer","from":from,"to":to})]) {
            Err(e) => e,
            Ok(card) => panic!("copying slot {from} onto {to} was allowed ({} bytes written)", card.len()),
        };
        // The wording changed in 525bc2e1a (「不能在原生槽位和額外飾品槽位之間複製」); what this test holds is that it is
        // refused and that the refusal says the other slot is an extra one.
        assert!(refused(0, 24).contains("額外"), "{}", refused(0, 24));
        assert!(refused(24, 0).contains("額外"), "{}", refused(24, 0));
    }

    #[test]
    #[ignore = "diagnostic: the shape of a MoreAccessories slot and its resolver rows (prints a table)"]
    fn diag_what_an_extra_slot_copy_would_have_to_carry() {
        let path = std::path::Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C001.png"));
        let Ok(bytes) = crate::gamefs::read(path) else { eprintln!("ACCX no card"); return };
        let blocks = blocks_from_card(&bytes).unwrap();
        let outfits = crate::card::parse_card_bytes_mode(&bytes, 0, false).unwrap().coordinate_count;
        for outfit in 0..outfits {
            let base = parts_of(&blocks, outfit).map(|p| p.len()).unwrap_or(usize::MAX);
            let extra = super::super::extra::count(&blocks, outfit).unwrap_or(usize::MAX);
            let worn = super::super::extra::worn(&blocks, outfit).unwrap_or_default();
            eprintln!("ACCX outfit={outfit} base_parts={base} extra_slots={extra} worn_extra={worn:?}");
        }
        // The resolver rows: which spelling names an extra slot, if any.
        let mut kkex = decode(blocks.get("KKEx").expect("C001 has KKEx")).unwrap();
        let rows = resolver_rows(&mut kkex).unwrap().clone();
        let props: Vec<String> = rows.iter().filter_map(row_property).collect();
        let accessory: Vec<&String> = props.iter().filter(|p| p.contains("accessory")).collect();
        eprintln!("ACCX resolver_rows={} accessory_rows={}", props.len(), accessory.len());
        for p in accessory.iter().take(8) { eprintln!("ACCX row={p}"); }
        let extra_rows: Vec<&&String> = accessory.iter().filter(|p| (20..40).any(|n| p.contains(&format!("accessory{n}.")))).collect();
        eprintln!("ACCX rows_naming_an_extra_slot={} {:?}", extra_rows.len(), extra_rows);
        // The attributes one extra slot node carries: what a copy has to take along.
        let mut v = decode(blocks.get("KKEx").unwrap()).unwrap();
        let xml = super::super::extra::xml_for_diag(&mut v).unwrap_or_default();
        if let Some(cut) = xml.find("<accessorySet") {
            eprintln!("ACCX xml_len={} first_set={}", xml.len(), &xml[cut..(cut + 420).min(xml.len())]);
        }
    }
}

/// `{"op":"accessory_change","slot":s,"category":c,"id":n,"guid":"…","name":"…","parent":"…","hide_hair":b}`:
/// the original editor's "pick another accessory for this slot" (`CvsAccessory.cs`), as one self-describing op.
///
/// **Self-describing on purpose.** `patch` takes exactly five things out of an `Item`
/// (`appearance.rs`: `entry.id`, `entry.info("HideHair")`, and the resolve row's `guid` / `entry.category_no` /
/// `entry.name`; the extra slots also read `entry.parent`), and all of them fit in the op:
///
/// | op field | where the panel gets it | what `patch` does with it |
/// |---|---|---|
/// | `slot` | the slot the person is editing (the page's 槽 combo) | picks the target `accessory<slot>_<category>` |
/// | `category` | the chosen item's `category_no` (121..130) | the slot's `type`, and the target |
/// | `id` | the chosen item's `entry.id` | the slot's `id` |
/// | `guid` | the chosen item's zipmod GUID, empty for an original item | the sideloader resolve row (`resolver_value`) |
/// | `name` | the chosen item's list name | that row's `Name` |
/// | `parent` | the item's authored attach point | the extra slots' `parentKey`, when the slot has none yet |
/// | `hide_hair` | the item's `HideHair` list flag | hides the hair under a head accessory |
///
/// So **replaying one of these needs no catalogue and therefore no game folder**, exactly like
/// `accessory_transfer` / `accessory_copy` above, which carry the resolve row with them. Only *choosing* the item
/// (showing the person a list) needs `catalog()`; that is the editor, not the asset. An op that names a zipmod this
/// machine does not have opens like any card that names a missing zipmod: the part is not drawn and the GUID is
/// listed -- not an open failure.
pub(super) const CHANGE: &str = "accessory_change";

/// `(target key, item)` for each change op, checked before anything is written. `id: null` (or no `id`) takes the
/// slot off; the target key is still needed then, so `category` is required either way.
pub(super) fn changes(ops: &[J]) -> Result<Vec<(String, Option<Item>)>, String> {
    if ops.is_empty() || ops.len() > 64 { return Err("動作清單數量錯誤".into()); }
    let mut out = Vec::new();
    for op in ops {
        if op["op"].as_str() != Some(CHANGE) { return Err(format!("不支援的動作：{}", op["op"].as_str().unwrap_or(""))); }
        // 20 original slots plus the MoreAccessories ones, whose upper bound `extra` already guards (4096).
        let slot = op["slot"].as_u64().map(|n| n as usize).filter(|n| *n < 20 + 4096).ok_or("飾品欄錯誤")?;
        // 120 is "the slot is empty", not a category you can select: taking the slot off is `id: null` with the
        // category whose target does the clearing (`coordinate` writes `type = 120` when the item is None).
        let category = op["category"].as_i64().map(|n| n as i32).ok_or("缺少飾品分類")?;
        if !super::ACCESSORY_CATEGORY_IDS.iter().any(|(c, _, _)| *c == category) { return Err(format!("不是飾品分類：{category}")); }
        let item = match op["id"].as_i64() {
            None => None,
            Some(id) => {
                let id = i32::try_from(id).map_err(|_| "飾品編號超出範圍".to_string())?;
                let guid = op["guid"].as_str().unwrap_or("").to_string();
                let mut extra = std::collections::HashMap::new();
                if op["hide_hair"].as_bool() == Some(true) { extra.insert("HideHair".to_string(), "1".to_string()); }
                Some(Item { key: String::new(), guid, source: String::new(), entry: crate::list::ListEntry {
                    category_no: category, id, name: op["name"].as_str().unwrap_or("").to_string(),
                    parent: op["parent"].as_str().unwrap_or("").to_string(), extra, ..Default::default() } })
            }
        };
        out.push((format!("accessory{slot}_{category}"), item));
    }
    Ok(out)
}

// These tests live at `appearance::accessory_ops::tests::`, not `appearance::tests::` -- the module is a file of
// its own. A `--exact` filter written from memory as `appearance::tests::a_change_op_...` selects nothing, and the
// run still goes green beside the tests that did match (`passed=1` where three were asked for, 2026-12-08).
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn moves_are_checked_before_anything_is_written() {
        assert_eq!(moves(1, &[json!({"op": "accessory_transfer", "from": 2, "to": 5})]).unwrap(), vec![(1, 2, 5)]);
        assert_eq!(moves(1, &[json!({"op": "accessory_copy", "from_outfit": 0, "slots": [3, 4]})]).unwrap(), vec![(0, 3, 3), (0, 4, 4)]);
        assert!(moves(1, &[json!({"op": "accessory_transfer", "from": 2, "to": 2})]).is_err());
        // 痛点 §8c 之前這一行是 `is_err()`（「20 以上一律拒絕」）。現在額外飾品槽是收的，而**混著**才拒絕，
        // 那道拒絕在 `apply` 裡（它要看卡片才知道哪些槽存在）⇒ 這裡只管語法：20 以上是合法的槽號。
        assert_eq!(moves(1, &[json!({"op": "accessory_transfer", "from": 22, "to": 20})]).unwrap(), vec![(1, 22, 20)],
            "an extra slot is a slot now (痛点 §8c)");
        assert!(moves(1, &[json!({"op": "accessory_transfer", "from": 2, "to": 20 + 4096})]).is_err(), "and the syntactic bound still holds");
        assert!(moves(1, &[json!({"op": "accessory_copy", "from_outfit": 1, "slots": [0]})]).is_err());
        assert!(moves(1, &[json!({"op": "accessory_copy", "from_outfit": 0, "slots": []})]).is_err());
    }

    #[test]
    fn a_resolve_row_follows_its_accessory() {
        let row = |p: &str, m: &str| Value::Binary(encode(&Value::Map(vec![("ModID".into(), m.into()), ("Property".into(), p.into())])).unwrap());
        let mut kkex = Value::Map(vec![("com.bepis.sideloader.universalautoresolver".into(), Value::Array(vec![1.into(), Value::Map(vec![("info".into(), Value::Array(vec![
            row(&resolve_property(0, 3), "mod.a"), row(&resolve_property(1, 3), "mod.old"), row("other", "mod.c")]))])]))]);
        let rows = resolver_rows(&mut kkex).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(row_property(&rows[1]).as_deref(), Some(resolve_property(1, 3).as_str()));
    }

    #[test]
    fn a_change_op_carries_everything_patch_needs() {
        let op = json!({"op": "accessory_change", "slot": 3, "category": 122, "id": 77,
            "guid": "test.mod", "name": "Test Hat", "parent": "a_n_headtop", "hide_hair": true});
        let got = changes(&[op]).unwrap();
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, "accessory3_122", "the slot and category pick the target");
        let item = got[0].1.as_ref().expect("an item");
        // The five things `patch` reads, each from the op and not from a catalogue.
        assert_eq!(item.entry.id, 77);
        assert_eq!(item.entry.category_no, 122);
        assert_eq!(item.guid, "test.mod");
        assert_eq!(item.entry.name, "Test Hat");
        assert_eq!(item.entry.parent, "a_n_headtop");
        assert_eq!(item.entry.info("HideHair"), "1");
        // Taking the slot off: no id, and the category is still what names the target that clears it.
        let off = changes(&[json!({"op": "accessory_change", "slot": 0, "category": 121})]).unwrap();
        assert_eq!(off[0].0, "accessory0_121");
        assert!(off[0].1.is_none());
        // An original item has no GUID, and then `resolver_value` writes no resolve row -- that is the vanilla case.
        let vanilla = changes(&[json!({"op": "accessory_change", "slot": 1, "category": 125, "id": 2})]).unwrap();
        assert_eq!(vanilla[0].1.as_ref().unwrap().guid, "");
        assert_eq!(vanilla[0].1.as_ref().unwrap().entry.info("HideHair"), "");
    }

    #[test]
    fn a_change_op_is_checked_before_anything_is_written() {
        let ok = |v: J| changes(&[v]).is_ok();
        assert!(!ok(json!({"op": "accessory_change", "slot": 0, "id": 1})), "no category");
        assert!(!ok(json!({"op": "accessory_change", "slot": 0, "category": 120, "id": 1})), "120 is the empty slot, not a category");
        assert!(!ok(json!({"op": "accessory_change", "slot": 0, "category": 105, "id": 1})), "a clothes category is not an accessory one");
        assert!(!ok(json!({"op": "accessory_change", "slot": 20 + 4096, "category": 121, "id": 1})), "past the extra-slot bound");
        assert!(!ok(json!({"op": "accessory_change", "slot": 0, "category": 121, "id": 5_000_000_000i64})), "an id that is not an i32");
        assert!(!ok(json!({"op": "accessory_transfer", "from": 0, "to": 1})), "changes() takes only its own op");
        assert!(changes(&[]).is_err(), "an empty list");
        assert!(changes(&vec![json!({"op": "accessory_change", "slot": 0, "category": 121, "id": 1}); 65]).is_err(), "over the list bound");
        // And the extra slots are in range, where transfer/copy refuse them (they are not in the card's 20).
        assert!(ok(json!({"op": "accessory_change", "slot": 20, "category": 121, "id": 1})));
    }

    #[test]
    #[ignore = "needs Content/CharacterCards/CrowdAPNG/C000.png"]
    fn transfer_and_copy_on_a_real_card() {
        let card = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Content/CharacterCards/CrowdAPNG/C000.png")).unwrap();
        let blocks = blocks_from_card(&card).unwrap();
        let before = parts_of(&blocks, 0).unwrap();
        let used = before.iter().position(|p| p.as_map().is_some_and(|m| m.iter().any(|(k, v)| k.as_str() == Some("type") && v.as_i64() != Some(120)))).expect("a worn accessory");
        let empty = before.iter().position(|p| p.as_map().is_some_and(|m| m.iter().any(|(k, v)| k.as_str() == Some("type") && v.as_i64() == Some(120)))).expect("an empty slot");
        let out = apply(&card, 0, &[json!({"op": "accessory_transfer", "from": used, "to": empty})]).unwrap();
        let after = parts_of(&blocks_from_card(&out).unwrap(), 0).unwrap();
        assert_eq!(after[empty], before[used]);
        assert_eq!(after[used], before[used], "the source slot stays");
        let target_before = parts_of(&blocks, 1).unwrap();
        let out = apply(&card, 0, &[json!({"op": "accessory_copy", "from_outfit": 0, "to_outfit": 1, "slots": [used, empty]})]).unwrap();
        let out_blocks = blocks_from_card(&out).unwrap();
        let target_after = parts_of(&out_blocks, 1).unwrap();
        assert_eq!(parts_of(&out_blocks, 0).unwrap(), before);
        for (i, part) in target_after.iter().enumerate() {
            assert_eq!(part, if i == used || i == empty { &before[i] } else { &target_before[i] }, "slot {i}");
        }
        assert!(apply(&card, 1, &[json!({"op": "accessory_copy", "from_outfit": 0, "to_outfit": 0, "slots": [used]})]).is_err());
    }
}
