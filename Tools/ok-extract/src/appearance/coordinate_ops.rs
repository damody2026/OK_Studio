//! **Adding a wardrobe slot.** The original's wardrobe is seven fixed `coordinate` entries, and that number is written
//! into its card format. Ours is not: `card.rs:2730` is `info.coordinate_count = arr.len();` -- the `Coordinate` block
//! is a msgpack array of one binary blob per outfit, and the reader draws `Selected.Outfits.Num()` of them. So what we
//! were missing was never the capacity, it was the **action**: nothing could put an eighth entry into that array.
//!
//! **Append only, and that is a rule, not a shortcut.** The outfit number is part of the identity of rows kept
//! elsewhere: MaterialEditor's texture and property rows carry `CoordinateIndex` (`textures.rs` `Row.coordinate`,
//! and `ObjectType` 1|2 rows are read back only for the matching outfit), and MoreAccessories keeps its extra slots
//! per coordinate in its own KKEx XML (`extra.rs`). Appending at the end leaves every existing number pointing at the
//! same outfit. **Inserting or removing in the middle would renumber every outfit after it** and silently move those
//! rows onto the wrong clothes -- the "index as a key" defect AGENTS.md has recorded twice. Removal is therefore not
//! here: it needs a migration of every coordinate-keyed row plus a gate that counts them, which is its own knife.
//!
//! **What the original does with an eighth outfit: it cannot read it.** `ChaFileCoordinate` is a fixed-length array
//! there, so a card with more than seven entries is ours only. A card saved back for the original has to be cut to
//! seven, and that is the caller's decision to state, not something this silently does.
use super::{blocks_from_card,write_blocks,decode,encode};
use std::collections::BTreeMap;
use rmpv::Value;

/// How many outfits the card holds. A card whose `Coordinate` block is a single blob instead of an array (the shape
/// `card.rs` falls back to) counts as one.
pub(super) fn count(original:&[u8])->Result<usize,String>{
 let blocks=blocks_from_card(original)?;
 let v=decode(blocks.get("Coordinate").ok_or("缺少服裝區塊")?)?;
 Ok(match v {Value::Array(a)=>a.len(),_=>1})
}

/// Clone every row of the new outfit's sidecars: MaterialEditor's rows and MoreAccessories' extra slots.
///
/// **Why a copy of the `Coordinate` blob is not a copy of the outfit.** Measured on C001 before this existed: the
/// appended outfit came out with the same clothes and the same 26 accessories, but **9 MaterialEditor rows instead of
/// 27 and 0 extra accessory slots instead of 6** -- those rows do not live in the blob. MaterialEditor keeps them in
/// its own KKEx section, keyed by `CoordinateIndex`, and MoreAccessories keeps an `<accessorySet type="N">` per
/// outfit. So an outfit "copied" without them wears the same items with the wrong textures and is missing the extra
/// slots entirely, which looks like a bug and is one.
///
/// **Found by the gate, not by reading**: the first version of this knife copied the blob only, and the gate that
/// compares the new outfit against the one it came from is what printed those numbers.
// `types` says which MaterialEditor object types to clone (1 clothes, 2 accessory) and `extra_slots` whether
// MoreAccessories' set comes too: a copy of the clothes alone must not drag the accessories' rows with it.
fn copy_sidecars(blocks:&mut BTreeMap<String,Vec<u8>>,src:usize,dst:usize,types:&[i64],extra_slots:bool)->Result<(usize,usize),String>{
 let Some(raw)=blocks.get("KKEx").cloned() else{return Ok((0,0))};
 let mut kkex=decode(&raw)?;
 // MaterialEditor: walk **every** packed list in its section rather than a list of names, and clone the rows that
 // name an outfit (`ObjectType` 1 = clothes, 2 = accessory; 0 is the body and 4 the hair, which no outfit owns).
 // A name list here would go stale the next time the plugin adds a family; the shape (a packed array of maps with
 // `ObjectType` and `CoordinateIndex`) is what the rows actually have in common.
 let mut rows=0usize;
 if let Ok(data)=super::textures::section_data(&mut kkex){
  let names:Vec<String>=data.as_map().into_iter().flatten().filter_map(|(k,_)|k.as_str().map(str::to_string)).collect();
  for name in names {
   let list=super::textures::packed(data,&name);
   if list.is_empty(){continue}
   let mut cloned=Vec::new();
   for row in &list {
    let int=|k:&str|row.as_map().and_then(|m|m.iter().find(|(key,_)|key.as_str()==Some(k)).and_then(|(_,v)|v.as_i64()));
    let (Some(object),Some(coordinate))=(int("ObjectType"),int("CoordinateIndex")) else{continue};
    if !types.contains(&object)||coordinate!=src as i64 {continue}
    let Value::Map(m)=row else{continue};
    let mut copy:Vec<(Value,Value)>=m.clone();
    if let Some((_,v))=copy.iter_mut().find(|(k,_)|k.as_str()==Some("CoordinateIndex")){*v=Value::Integer((dst as i64).into());}
    cloned.push(Value::Map(copy));
   }
   if cloned.is_empty(){continue}
   rows+=cloned.len();
   let mut all=list;all.extend(cloned);
   let mut packed_bytes=Vec::new();
   rmpv::encode::write_value(&mut packed_bytes,&Value::Array(all)).map_err(|e|e.to_string())?;
   let Value::Map(m)=data else{return Err("MaterialEditor 資料格式錯誤".into())};
   if let Some((_,slot))=m.iter_mut().find(|(k,_)|k.as_str()==Some(name.as_str())){*slot=Value::Binary(packed_bytes);}
  }
 }
 // MoreAccessories: a new `<accessorySet type="dst">` holding the source set's accessory nodes verbatim. Text, not a
 // DOM rewrite, for the same reason `extra.rs` does it this way: unknown attributes of other plugins must survive.
 let extra=if extra_slots {super::extra::clone_set(&mut kkex,src,dst)?} else {0};
 // The sideloader's resolve rows, which say which zipmod item an id is. Without them a copied outfit's mod accessory
 // opens as whatever another mod numbers the same -- measured on C001/C000: a new outfit copied from one wearing
 // `Elysia_Hair` showed the id with no GUID beside it until these came along. `accessory_ops::apply` carries them for
 // a slot copy; an outfit copy needs the same thing for every slot of the outfit.
 if extra_slots {
  let rows=super::accessory_ops::resolver_rows(&mut kkex)?;
  let old:Vec<(Option<String>,Value)>=rows.iter().map(|r|(super::accessory_ops::row_property(r),r.clone())).collect();
  for slot in 0..20+4096 {
   let (from,to)=(super::accessory_ops::resolve_property(src,slot),super::accessory_ops::resolve_property(dst,slot));
   let row=old.iter().find(|(p,_)|p.as_deref()==Some(from.as_str())).map(|(_,r)|r.clone());
   if row.is_none()&&!old.iter().any(|(p,_)|p.as_deref()==Some(to.as_str())) {continue}
   // The destination's own row goes first: two rows for one slot and the plugin reads the first.
   rows.retain(|r|super::accessory_ops::row_property(r).as_deref()!=Some(to.as_str()));
   if let Some(row)=row {
    let mut v=match &row {Value::Binary(b)=>decode(b)?,v=>v.clone()};
    super::set(&mut v,"Property",to.as_str().into())?;
    rows.push(match row {Value::Binary(_)=>Value::Binary(encode(&v)?),_=>v});
   }
  }
 }
 blocks.insert("KKEx".into(),encode(&kkex)?);
 Ok((rows,extra))
}

/// **Copying one outfit's clothes onto another outfit that already exists** (the original's 服裝複製 window). The
/// destination keeps its number, so nothing that is keyed by outfit number moves: only the contents change.
///
/// What is copied, and why in this shape:
/// - the `clothes` section of the destination's blob, always -- that is what "the clothes" means;
/// - with `accessories`, the `accessory` section too, **and** MoreAccessories' `<accessorySet>` for that outfit,
///   because an extra slot lives in both places and the two have to agree (`extra.rs`, `accessory_ops.rs`);
/// - MaterialEditor's rows for what was copied (`ObjectType` 1 clothes, 2 accessory): the destination's own rows for
///   those types are **removed first** and then the source's are cloned with the destination's `CoordinateIndex`.
///   Appending without removing is what `copy_sidecars` may do for a brand new outfit, where there is nothing to
///   remove; here it would leave two rows for one material and the plugin reads the first.
///
/// `makeup` is not touched: it is the outfit's own section in the blob but it is not clothes, and the original's
/// window does not move it either.
pub(super) fn copy(original:&[u8],src:usize,dst:usize,accessories:bool)->Result<Vec<u8>,String>{
 if src==dst {return Err("來源和目的是同一套服裝".into());}
 let count=count(original)?;
 if src>=count||dst>=count {return Err(format!("服裝索引超出範圍（這張卡有 {count} 套）"));}
 let mut blocks=blocks_from_card(original)?;
 // Read the source's sections first: `sections` walks one outfit at a time, and the write below is on the other.
 let mut taken:BTreeMap<String,Value>=BTreeMap::new();
 {
  let mut reading=blocks.clone();
  super::properties::sections(&mut reading,src,|name,v|{
   if name=="clothes"||(accessories&&name=="accessory"){taken.insert(name.to_string(),v.clone());}
   Ok(())
  })?;
 }
 if !taken.contains_key("clothes"){return Err("來源服裝沒有衣服資料".into());}
 super::properties::sections(&mut blocks,dst,|name,v|{
  if let Some(from)=taken.get(name){*v=from.clone();}
  Ok(())
 })?;
 // The sidecars: drop the destination's rows for the copied object types, then clone the source's.
 let types:&[i64]=if accessories {&[1,2]} else {&[1]};
 let mut removed=0usize;
 if let Some(raw)=blocks.get("KKEx").cloned() {
  let mut kkex=decode(&raw)?;
  if let Ok(data)=super::textures::section_data(&mut kkex){
   let names:Vec<String>=data.as_map().into_iter().flatten().filter_map(|(k,_)|k.as_str().map(str::to_string)).collect();
   for name in names {
    let list=super::textures::packed(data,&name);
    if list.is_empty(){continue}
    let before=list.len();
    let kept:Vec<Value>=list.into_iter().filter(|row|{
     let int=|k:&str|row.as_map().and_then(|m|m.iter().find(|(key,_)|key.as_str()==Some(k)).and_then(|(_,v)|v.as_i64()));
     let (Some(object),Some(coordinate))=(int("ObjectType"),int("CoordinateIndex")) else{return true};
     !(types.contains(&object)&&coordinate==dst as i64)
    }).collect();
    if kept.len()==before {continue}
    removed+=before-kept.len();
    let mut packed_bytes=Vec::new();
    rmpv::encode::write_value(&mut packed_bytes,&Value::Array(kept)).map_err(|e|e.to_string())?;
    let Value::Map(m)=data else{return Err("MaterialEditor 資料格式錯誤".into())};
    if let Some((_,slot))=m.iter_mut().find(|(k,_)|k.as_str()==Some(name.as_str())){*slot=Value::Binary(packed_bytes);}
   }
  }
  // MoreAccessories: the destination's set goes away before the source's is cloned onto that number, because
  // `clone_set` refuses to merge two sets (the plugin reads the first and the second would be silently dead).
  if accessories {super::extra::remove_set(&mut kkex,dst)?;}
  blocks.insert("KKEx".into(),encode(&kkex)?);
 }
 let (rows,extra)=copy_sidecars(&mut blocks,src,dst,types,accessories)?;
 if std::env::var("OK_DIAG").is_ok(){eprintln!("ok-extract: coordinate_copy {src}->{dst} accessories={accessories} me_removed={removed} me_rows={rows} extra_slots={extra}");}
 write_blocks(original,blocks)
}

/// Append one outfit, copied from `from` (default: the last one). Returns the new card bytes.
///
/// A copy, not an empty entry: an empty `Coordinate` blob is not a valid outfit (the open parses clothes, accessory
/// and makeup sections out of it), and the original's own "add" in Studio copies too.
pub(super) fn append(original:&[u8],from:Option<usize>)->Result<Vec<u8>,String>{
 let mut blocks=blocks_from_card(original)?;
 let raw=blocks.get("Coordinate").ok_or("缺少服裝區塊")?.clone();
 let mut v=decode(&raw)?;
 let Value::Array(slots)=&mut v else{return Err("這張卡的服裝區塊不是陣列，沒有可以增加的服裝槽".into())};
 if slots.is_empty(){return Err("這張卡沒有任何服裝".into());}
 if slots.len()>=64{return Err("服裝槽已達上限 64".into());}
 let index=from.unwrap_or(slots.len()-1);
 let source=slots.get(index).ok_or("服裝索引超出範圍")?.clone();
 let slots_len=slots.len();
 if !matches!(source,Value::Binary(_)){return Err("服裝資料格式錯誤".into());}
 slots.push(source);
 blocks.insert("Coordinate".into(),encode(&v)?);
 let (rows,extra)=copy_sidecars(&mut blocks,index,slots_len,&[1,2],true)?;
 if std::env::var("OK_DIAG").is_ok(){eprintln!("ok-extract: coordinate_add from={index} to={slots_len} me_rows={rows} extra_slots={extra}");}
 write_blocks(original,blocks)
}

#[cfg(test)]
mod tests {
 use super::*;
 const CARD:&str="Content/CharacterCards/CrowdAPNG/C001.png";
 fn card()->Option<Vec<u8>>{
  let p=std::path::Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C001.png"));
  crate::gamefs::read(p).ok()
 }

 /// Each outfit, read through the paths that actually key on the outfit number -- the rows themselves, not counts,
 /// so a row that moved to another outfit is caught and not only a row that vanished.
 fn readings(bytes:&[u8],outfits:usize)->Vec<(Vec<i32>,usize,Vec<serde_json::Value>,Vec<(usize,String,String)>)>{
  let blocks=blocks_from_card(bytes).unwrap();
  (0..outfits).map(|outfit|{
   let card=crate::card::parse_card_bytes_mode(bytes,outfit as i32,false).unwrap();
   (card.clothes_ids.to_vec(),card.accessory.len(),
    super::super::textures::list(bytes,outfit).unwrap_or_default(),
    super::super::extra::worn(&blocks,outfit).unwrap_or_default())
  }).collect()
 }

 /// **Adding an outfit appends, and nothing that was already there moves.**
 ///
 /// The denominator (printed; from the diagnostic above, on C001): **7 outfits**, and the rows keyed by the outfit
 /// number are **55 MaterialEditor rows + 31 MoreAccessories slots on outfit 0**, **27 + 6** on each of the other
 /// six. This compares all four readings of every existing outfit by content, every block of the card but `KKEx`
 /// (which must grow -- the copied rows live there) byte for byte, each existing outfit's blob byte for byte, and
 /// the new outfit against the one it was copied from.
 ///
 /// The failure it exists for is the "index as a key" one: an insert in the middle would renumber outfits 1..6 while
 /// their MaterialEditor rows kept their own `CoordinateIndex`, so those rows would describe different clothes.
 /// Nothing would error; the card would just wear the wrong textures.
 #[test]
 fn adding_an_outfit_appends_and_leaves_every_existing_outfit_alone(){
  let Some(bytes)=card() else{return};
  let before_outfits=count(&bytes).unwrap();
  assert!(before_outfits>=2,"a card with one outfit cannot show that the others stay put: {before_outfits}");
  let before=readings(&bytes,before_outfits);
  let after_bytes=append(&bytes,None).unwrap();
  let after_outfits=count(&after_bytes).unwrap();
  assert_eq!(after_outfits,before_outfits+1,"the card did not gain exactly one outfit");
  let after=readings(&after_bytes,after_outfits);
  let shape=|r:&(Vec<i32>,usize,Vec<serde_json::Value>,Vec<(usize,String,String)>)|(r.0.clone(),r.1,r.2.len(),r.3.len());
  eprintln!("COORDADD outfits {before_outfits}->{after_outfits} source={:?} new={:?}",
   shape(&before[before_outfits-1]),shape(&after[after_outfits-1]));
  for (i,(b,a)) in before.iter().zip(&after).enumerate(){
   assert!(b==a,"outfit {i} changed: before {:?} after {:?}",shape(b),shape(a));
  }
  let (src,new)=(&before[before_outfits-1],&after[after_outfits-1]);
  assert!(src.0==new.0&&src.1==new.1,"the new outfit does not wear what it was copied from: {:?} vs {:?}",shape(src),shape(new));
  assert_eq!(new.2.len(),src.2.len(),"the new outfit has {} MaterialEditor rows, the one it was copied from has {}",new.2.len(),src.2.len());
  assert_eq!(new.3.len(),src.3.len(),"the new outfit has {} extra accessory slots, the one it was copied from has {}",new.3.len(),src.3.len());
  // Byte level: the blocks that must not move, and the blobs of the outfits that were already there.
  let (b0,b1)=(blocks_from_card(&bytes).unwrap(),blocks_from_card(&after_bytes).unwrap());
  assert_eq!(b0.keys().collect::<Vec<_>>(),b1.keys().collect::<Vec<_>>(),"the block list changed");
  for (k,v) in &b0 {if k!="Coordinate"&&k!="KKEx" {assert!(v==&b1[k],"block {k} changed ({} bytes -> {})",v.len(),b1[k].len());}}
  assert!(b1["KKEx"].len()>b0["KKEx"].len(),"KKEx did not grow, so the copied rows are not in it");
  let slots=|v:&Value|match v {Value::Array(a)=>a.clone(),_=>vec![]};
  let (s0,s1)=(slots(&decode(&b0["Coordinate"]).unwrap()),slots(&decode(&b1["Coordinate"]).unwrap()));
  assert_eq!(s1.len(),s0.len()+1);
  for (i,blob) in s0.iter().enumerate(){assert!(blob==&s1[i],"outfit {i}'s bytes changed");}
  assert!(s1[s1.len()-1]==s0[s0.len()-1],"the appended blob is not the source blob");
 }

 /// The `properties` report names how many outfits the card has, because the panel cannot ask for "copy this slot
 /// from outfit k" without it -- and because the number is the card's, not a constant (痛点 §8b).
 #[test]
 fn the_properties_report_names_how_many_outfits_the_card_has(){
  let Some(bytes)=card() else{return};
  let dir=std::path::Path::new(crate::test_support::project_path!("")).join("Saved/Tests/CoordinateCount")
   .join(format!("{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  std::fs::create_dir_all(&dir).unwrap();
  let request=serde_json::json!({"action":"properties","card":crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C001.png"),
   "outfit":0,"cache":dir.to_string_lossy()});
  let request_path=dir.join("request.json");
  std::fs::write(&request_path,request.to_string()).unwrap();
  let report=super::super::request(std::path::Path::new("X:/NoGame"),&request_path).unwrap();
  assert_eq!(report["valid"],serde_json::json!(true),"{}",report["error"]);
  assert_eq!(report["outfits"],serde_json::json!(count(&bytes).unwrap()),"the report's outfit count is not the card's");
  assert!(report["outfits"].as_u64().unwrap()>1,"a one-outfit card cannot show that this is read, not assumed");
  let _=std::fs::remove_dir_all(&dir);
 }

 /// The whole action, end to end, on a raw card and with no game folder (`raw_card`, the path OK Studio's work card
 /// takes): a report that says `valid`, and a card on disk that holds one more outfit.
 #[test]
 fn the_action_writes_a_card_with_one_more_outfit(){
  let Some(bytes)=card() else{return};
  let before=count(&bytes).unwrap();
  let dir=std::path::Path::new(crate::test_support::project_path!("")).join("Saved/Tests/CoordinateAdd")
   .join(format!("{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  std::fs::create_dir_all(&dir).unwrap();
  let output=dir.join("added.png");
  let request=serde_json::json!({"action":"coordinate_add","card":crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C001.png"),
   "outfit":0,"raw_card":true,"output":output.to_string_lossy(),"cache":dir.to_string_lossy()});
  let request_path=dir.join("request.json");
  std::fs::write(&request_path,request.to_string()).unwrap();
  let report=super::super::request(std::path::Path::new("X:/NoGame"),&request_path).unwrap();
  assert_eq!(report["valid"],serde_json::json!(true),"{report}");
  let written=std::fs::read(&output).unwrap();
  assert_eq!(count(&written).unwrap(),before+1,"the written card does not hold one more outfit");
  let _=std::fs::remove_dir_all(&dir);
 }

 /// **What keys on the outfit number, and how many rows do so on a real card.** Printed before the knife, because
 /// "appending is safe" is a claim about those rows: if any of them counted from the end, or stored a count, append
 /// would move them too.
 #[test]
 #[ignore = "diagnostic: how many rows key on the outfit number (prints a table)"]
 fn diag_rows_that_key_on_the_outfit_number(){
  let Some(bytes)=card() else{eprintln!("COORD no card at {CARD}");return};
  let outfits=count(&bytes).unwrap();
  eprintln!("COORD outfits={outfits}");
  let blocks=blocks_from_card(&bytes).unwrap();
  for outfit in 0..outfits {
   let tex=super::super::textures::list(&bytes,outfit).map(|r|r.len()).unwrap_or(usize::MAX);
   let extra=super::super::extra::count(&blocks,outfit).unwrap_or(usize::MAX);
   eprintln!("COORD outfit={outfit} me_texture_rows={tex} more_accessory_slots={extra}");
  }
 }
}
