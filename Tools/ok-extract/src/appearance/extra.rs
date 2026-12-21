//! MoreAccessories slots retain their original XML order and resolver identity.
use super::*;
fn data(v:&mut Value)->Option<&mut Value>{match v{Value::Array(a)=>a.get_mut(1),v=>Some(v)}}
fn xml(v:&mut Value)->Option<&mut Value>{let Value::Map(m)=v else{return None};for(k,v)in m{if k.as_str().is_some_and(|s|s.eq_ignore_ascii_case("moreAccessories")){let Value::Map(m)=data(v)? else{return None};return m.iter_mut().find(|(k,_)|k.as_str()==Some("additionalAccessories")).map(|(_,v)|v);}}None}
pub(super) fn append(blocks:&mut BTreeMap<String,Vec<u8>>,outfit:usize)->Result<(),String>{
 let mut v=if let Some(b)=blocks.get("KKEx"){decode(b)?}else{Value::Map(Vec::new())};
 if xml(&mut v).is_none(){let Value::Map(m)=&mut v else{return Err("模組資料格式錯誤".into())};if m.iter().any(|(k,_)|k.as_str().is_some_and(|s|s.eq_ignore_ascii_case("moreAccessories"))){return Err("既有額外飾品資料格式無法安全擴充".into())}m.push(("moreAccessories".into(),Value::Array(vec![1.into(),Value::Map(vec![("additionalAccessories".into(),"<additionalAccessories version=\"2.0.21.1\"></additionalAccessories>".into())])])));}
 let value=xml(&mut v).ok_or("無法建立額外飾品資料")?;let s=value.as_str().ok_or("額外飾品 XML 格式錯誤")?;let doc=roxmltree::Document::parse(s).map_err(|e|e.to_string())?;
 let set=doc.descendants().find(|n|n.has_tag_name("accessorySet")&&n.attribute("type").and_then(|v|v.parse::<usize>().ok())==Some(outfit));
 let mut s=s.to_string();if let Some(n)=set{if n.children().filter(|n|n.has_tag_name("accessory")).count()>=4096{return Err("額外飾品欄位超過安全上限".into())}let range=n.range();let raw=&s[range.clone()];if raw.trim_end().ends_with("/>"){let end=range.end-raw.len()+raw.rfind("/>").ok_or("服裝節點格式錯誤")?;s.replace_range(end..range.end,"><accessory type=\"120\" /></accessorySet>");}else{let pos=range.start+raw.rfind("</").ok_or("服裝節點格式錯誤")?;s.insert_str(pos,"<accessory type=\"120\" />");}}else{let root=doc.root_element();let range=root.range();let raw=&s[range.clone()];let node=format!("<accessorySet type=\"{outfit}\"><accessory type=\"120\" /></accessorySet>");if raw.trim_end().ends_with("/>"){let end=range.start+raw.rfind("/>").ok_or("額外飾品根節點格式錯誤")?;s.replace_range(end..range.end,&format!(">{node}</additionalAccessories>"));}else{let pos=range.start+raw.rfind("</").ok_or("額外飾品根節點格式錯誤")?;s.insert_str(pos,&node);}}
 *value=s.into();blocks.insert("KKEx".into(),encode(&v)?);Ok(())
}
/// Copy one outfit's extra slots to another outfit number (for `coordinate_ops::append`): a new
/// `<accessorySet type="dst">` holding the source set's `<accessory .../>` nodes **verbatim**, so every attribute --
/// including ones this build does not know -- comes along. Returns how many slots were copied.
///
/// `dst` must not have a set yet (appending a new outfit is the only caller): if it does, this refuses rather than
/// merging two sets, because MoreAccessories reads the first match and the second would be silently dead.
/// Copy one extra slot onto another (for `accessory_ops`): the destination `<accessory>` node becomes the source
/// node's attributes **verbatim**, so `parentKey`, the three move sets, the colours and any attribute this build does
/// not know travel together. Both slots must already exist; `slot` is the editor's number (20 and up).
///
/// It writes only this plugin's XML. The slot's `PartsInfo` in the `Coordinate` blob is the caller's half -- the card
/// keeps an extra slot in BOTH places (measured on C001: outfit 0's blob holds 51 parts for 20 base + 31 extra slots),
/// and the two have to agree or the plugin and the game read different accessories.
pub(super) fn copy_slot(kkex:&mut Value,src_outfit:usize,src_slot:usize,dst_outfit:usize,dst_slot:usize)->Result<(),String>{
 let value=xml(kkex).ok_or("缺少額外飾品資料")?;
 let s=value.as_str().ok_or("額外飾品 XML 格式錯誤")?;
 let doc=roxmltree::Document::parse(s).map_err(|e|e.to_string())?;
 let node=|outfit:usize,slot:usize,doc:&roxmltree::Document|->Result<std::ops::Range<usize>,String>{
  let index=slot.checked_sub(20).ok_or("額外飾品欄位錯誤")?;
  doc.descendants().find(|n|n.has_tag_name("accessorySet")&&n.attribute("type").and_then(|v|v.parse::<usize>().ok())==Some(outfit))
   .ok_or_else(||format!("服裝 {outfit} 沒有額外飾品資料"))?
   .children().filter(|n|n.has_tag_name("accessory")).nth(index)
   .map(|n|n.range()).ok_or_else(||format!("服裝 {outfit} 沒有第 {} 個額外飾品欄",index+1))
 };
 let (from,to)=(node(src_outfit,src_slot,&doc)?,node(dst_outfit,dst_slot,&doc)?);
 if from==to {return Err("來源和目的是同一個額外飾品欄".into())}
 let source=s[from].to_string();
 let mut s=s.to_string();
 s.replace_range(to,&source);
 *xml(kkex).ok_or("無法寫回額外飾品資料")?=s.into();
 Ok(())
}
/// Exchange two extra slots' `<accessory>` nodes (for `accessory_ops`'s swap). Not two `copy_slot` calls: the first
/// one would overwrite the node the second still has to read, so this takes both texts first and then writes the
/// **later range first**, which leaves the earlier range's offsets still valid.
pub(super) fn swap_slots(kkex:&mut Value,outfit_a:usize,slot_a:usize,outfit_b:usize,slot_b:usize)->Result<(),String>{
 let value=xml(kkex).ok_or("缺少額外飾品資料")?;
 let s=value.as_str().ok_or("額外飾品 XML 格式錯誤")?;
 let doc=roxmltree::Document::parse(s).map_err(|e|e.to_string())?;
 let node=|outfit:usize,slot:usize,doc:&roxmltree::Document|->Result<std::ops::Range<usize>,String>{
  let index=slot.checked_sub(20).ok_or("額外飾品欄位錯誤")?;
  doc.descendants().find(|n|n.has_tag_name("accessorySet")&&n.attribute("type").and_then(|v|v.parse::<usize>().ok())==Some(outfit))
   .ok_or_else(||format!("服裝 {outfit} 沒有額外飾品資料"))?
   .children().filter(|n|n.has_tag_name("accessory")).nth(index)
   .map(|n|n.range()).ok_or_else(||format!("服裝 {outfit} 沒有第 {} 個額外飾品欄",index+1))
 };
 let (a,b)=(node(outfit_a,slot_a,&doc)?,node(outfit_b,slot_b,&doc)?);
 if a==b {return Err("來源和目的是同一個額外飾品欄".into())}
 if a.end>b.start&&b.end>a.start {return Err("兩個額外飾品欄的節點重疊".into())}
 let (text_a,text_b)=(s[a.clone()].to_string(),s[b.clone()].to_string());
 let mut s=s.to_string();
 let (first,first_text,second,second_text)=if a.start<b.start {(b,text_a,a,text_b)} else {(a,text_b,b,text_a)};
 s.replace_range(first,&first_text);
 s.replace_range(second,&second_text);
 *xml(kkex).ok_or("無法寫回額外飾品資料")?=s.into();
 Ok(())
}
#[cfg(test)]
pub(super) fn xml_for_diag(kkex:&mut Value)->Option<String>{xml(kkex).and_then(|v|v.as_str().map(str::to_string))}
/// Take one outfit's `<accessorySet>` out (for `coordinate_ops::copy`, which then clones the source's onto that
/// number). Text, not a DOM rewrite, for the same reason the rest of this file is: attributes this build does not
/// know must not be dropped on the way through. Returns how many `<accessory>` nodes went with it; an outfit with no
/// set of its own is not an error.
pub(super) fn remove_set(kkex:&mut Value,outfit:usize)->Result<usize,String>{
 let Some(value)=xml(kkex) else{return Ok(0)};
 let Some(s)=value.as_str() else{return Ok(0)};
 let doc=roxmltree::Document::parse(s).map_err(|e|e.to_string())?;
 let Some(node)=doc.descendants().find(|n|n.has_tag_name("accessorySet")&&n.attribute("type").and_then(|v|v.parse::<usize>().ok())==Some(outfit)) else{return Ok(0)};
 let count=node.children().filter(|n|n.has_tag_name("accessory")).count();
 let range=node.range();
 let mut s=s.to_string();
 s.replace_range(range,"");
 *xml(kkex).ok_or("無法寫回額外飾品資料")?=s.into();
 Ok(count)
}
pub(super) fn clone_set(kkex:&mut Value,src:usize,dst:usize)->Result<usize,String>{
 let Some(value)=xml(kkex) else{return Ok(0)};
 let Some(s)=value.as_str() else{return Ok(0)};
 let doc=roxmltree::Document::parse(s).map_err(|e|e.to_string())?;
 let set=|n:usize,doc:&roxmltree::Document|doc.descendants().find(|d|d.has_tag_name("accessorySet")&&d.attribute("type").and_then(|v|v.parse::<usize>().ok())==Some(n)).map(|d|d.range());
 if set(dst,&doc).is_some(){return Err(format!("服裝 {dst} 已經有額外飾品資料"))}
 let Some(range)=set(src,&doc) else{return Ok(0)};
 let source=&s[range.clone()];
 let inner=match (source.find('>'),source.rfind("</")) {
  (Some(open),Some(close)) if close>open => source[open+1..close].to_string(),
  _=>String::new(), // `<accessorySet type="N" />`: an outfit with no extra slots
 };
 let count=roxmltree::Document::parse(&format!("<r>{inner}</r>")).map_err(|e|e.to_string())?
  .root_element().children().filter(|n|n.has_tag_name("accessory")).count();
 if count==0 {return Ok(0)}
 let node=format!("<accessorySet type=\"{dst}\">{inner}</accessorySet>");
 let root=doc.root_element().range();let raw=&s[root.clone()];
 let mut s=s.to_string();
 if raw.trim_end().ends_with("/>"){let end=root.start+raw.rfind("/>").ok_or("額外飾品根節點格式錯誤")?;s.replace_range(end..root.end,&format!(">{node}</additionalAccessories>"));}
 else{let pos=root.start+raw.rfind("</").ok_or("額外飾品根節點格式錯誤")?;s.insert_str(pos,&node);}
 *xml(kkex).ok_or("無法寫回額外飾品資料")?=s.into();
 Ok(count)
}
pub(super) fn targets_for(blocks:&BTreeMap<String,Vec<u8>>,outfit:usize)->Result<Vec<Target>,String>{
 let mut out=targets();let Some(b)=blocks.get("KKEx")else{return Ok(out)};let mut v=decode(b)?;let Some(s)=xml(&mut v).and_then(|v|v.as_str())else{return Ok(out)};
 let doc=roxmltree::Document::parse(s).map_err(|e|e.to_string())?;let count=doc.descendants().filter(|n|n.has_tag_name("accessorySet")&&n.attribute("type").and_then(|v|v.parse::<usize>().ok())==Some(outfit)).flat_map(|n|n.children().filter(|n|n.has_tag_name("accessory"))).count();
 if count>4096{return Err("額外飾品欄位超過安全上限".into())}
 for i in 20..20+count{for template in targets().into_iter().filter(|t|t.section=="accessory"&&t.path=="parts.0.id"){let mut t=template;t.key=format!("accessory{i}_{}",t.category);t.label=t.label.replacen("配件欄 1：",&format!("額外配件欄 {}：",i+1),1);t.label_id="reader.appearance.accessory_extra".into();t.label_args.insert("n".into(),(i+1).into());t.block="KKEx".into();t.section="accessory_extra".into();t.path=format!("parts.{i}.id");t.property=format!("accessory{i}.ChaFileAccessory.PartsInfo.id");out.push(t);}}Ok(out)
}
/// What the outfit's extra slots hold: (slot, type, parentKey), the empty ones left out.
pub(super) fn worn(blocks:&BTreeMap<String,Vec<u8>>,outfit:usize)->Result<Vec<(usize,String,String)>,String>{
 let Some(b)=blocks.get("KKEx")else{return Ok(Vec::new())};let mut v=decode(b)?;let Some(s)=xml(&mut v).and_then(|v|v.as_str())else{return Ok(Vec::new())};
 let doc=roxmltree::Document::parse(s).map_err(|e|e.to_string())?;
 Ok(doc.descendants().filter(|n|n.has_tag_name("accessorySet")&&n.attribute("type").and_then(|v|v.parse::<usize>().ok())==Some(outfit)).flat_map(|n|n.children().filter(|n|n.has_tag_name("accessory"))).enumerate()
  .filter(|(_,n)|n.attribute("type").is_some_and(|t|t!="120")).map(|(i,n)|(i+20,n.attribute("type").unwrap_or_default().to_string(),n.attribute("parentKey").unwrap_or_default().to_string())).collect())
}

pub(super) fn slot_attributes(blocks:&BTreeMap<String,Vec<u8>>,outfit:usize,slot:usize)->Result<Vec<(String,String)>,String>{
 let index=slot.checked_sub(20).ok_or("額外飾品欄位錯誤")?;
 let mut block=decode(blocks.get("KKEx").ok_or("缺少額外飾品資料")?)?;
 let text=xml(&mut block).and_then(|value|value.as_str()).ok_or("缺少額外飾品 XML")?;
 let doc=roxmltree::Document::parse(text).map_err(|e|e.to_string())?;
 let set=doc.descendants().find(|node|node.has_tag_name("accessorySet")&&node.attribute("type").and_then(|n|n.parse::<usize>().ok())==Some(outfit))
  .ok_or("缺少服裝的額外飾品")?;
 let part=set.children().filter(|node|node.has_tag_name("accessory")).nth(index).ok_or("額外飾品欄位不存在")?;
 Ok(part.attributes().map(|attr|(attr.name().to_owned(),attr.value().to_owned())).collect())
}

/// Some plugin versions also serialize expanded PartsInfo rows. Keep known fields in an existing mirror in sync.
pub(super) fn mirror_field(part:&mut Value,field:&str,value:Value)->Result<(),String>{
 match field {
  "type"|"id"|"parentKey"|"hideCategory"|"noShake"|"partsOfHead"=>super::set(part,field,value)?,
  _=>{
   let path=match field.as_bytes() {
    [b'c',b'o',b'l',b'o',b'r',layer @ b'0'..=b'3',channel]=>{
     let Some(index)=b"rgba".iter().position(|c|c==channel) else{return Ok(())};
     format!("color.{}.{index}",layer-b'0')
    }
    [b'a',b'd',b'd',b'M',b'o',b'v',b'e',group @ b'0'|group @ b'1',kind @ b'0'..=b'2',axis]=>{
     let Some(index)=b"xyz".iter().position(|c|c==axis) else{return Ok(())};
     format!("addMove.2.{}.{index}",(group-b'0')*3+(kind-b'0'))
    }
    _=>return Ok(()),
   };
   // Other plugin versions store the values only in XML or use a different array shape in the mirror.
   if let Ok(target)=super::at(part,&path){*target=value;}
  }
 }
 Ok(())
}
pub(super) fn patch(bytes:&[u8],t:&Target,item:Option<&Item>,outfit:usize)->Result<Vec<u8>,String>{
 let mut v=decode(bytes)?;let value=xml(&mut v).ok_or("缺少額外飾品資料")?;let s=value.as_str().ok_or("額外飾品 XML 格式錯誤")?;let doc=roxmltree::Document::parse(s).map_err(|e|e.to_string())?;
 let index=t.path.split('.').nth(1).and_then(|s|s.parse::<usize>().ok()).and_then(|i|i.checked_sub(20)).ok_or("額外飾品欄位錯誤")?;
 let node=doc.descendants().find(|n|n.has_tag_name("accessorySet")&&n.attribute("type").and_then(|v|v.parse::<usize>().ok())==Some(outfit)).ok_or("缺少本套服裝額外飾品")?.children().filter(|n|n.has_tag_name("accessory")).nth(index).ok_or("額外飾品欄位不存在")?;
 let mut attrs:BTreeMap<String,String>=node.attributes().map(|a|(a.name().into(),a.value().into())).collect();
 attrs.insert("type".into(),item.map(|i|i.entry.category_no).unwrap_or(120).to_string());attrs.insert("id".into(),item.map(|i|i.entry.id).unwrap_or(0).to_string());
 attrs.entry("parentKey".into()).or_insert_with(||item.map(|i|i.entry.parent.clone()).unwrap_or_default());attrs.entry("hideCategory".into()).or_insert("0".into());attrs.entry("noShake".into()).or_insert("false".into());
 for g in 0..2{for k in 0..3{for axis in ["x","y","z"]{attrs.entry(format!("addMove{g}{k}{axis}")).or_insert(if k==2{"1"}else{"0"}.into());}}}
 for c in 0..4{for channel in ["r","g","b","a"]{attrs.entry(format!("color{c}{channel}")).or_insert("1".into());}}
 let mut replacement="<accessory".to_string();for(k,v)in attrs{replacement.push_str(&format!(" {k}=\"{}\"",v.replace('&',"&amp;").replace('"',"&quot;").replace('<',"&lt;")));}replacement.push_str(" />");let range=node.range();let mut s=s.to_string();s.replace_range(range,&replacement);*value=s.into();encode(&v)
}
/// Overwrite attributes of extra slot `slot` (20 and up) of `outfit` in the KKEx block: where `patch` keeps what the slot
/// had (`parentKey`, `addMove..`, `color..`), the street's accessories (properties.rs `wear`) start from their own.
pub(super) fn set(bytes:&[u8],slot:usize,outfit:usize,values:&[(String,String)])->Result<Vec<u8>,String>{
 let mut v=decode(bytes)?;let value=xml(&mut v).ok_or("缺少額外飾品資料")?;let s=value.as_str().ok_or("額外飾品 XML 格式錯誤")?;let doc=roxmltree::Document::parse(s).map_err(|e|e.to_string())?;
 let index=slot.checked_sub(20).ok_or("額外飾品欄位錯誤")?;
 let node=doc.descendants().find(|n|n.has_tag_name("accessorySet")&&n.attribute("type").and_then(|v|v.parse::<usize>().ok())==Some(outfit)).ok_or("缺少本套服裝額外飾品")?.children().filter(|n|n.has_tag_name("accessory")).nth(index).ok_or("額外飾品欄位不存在")?;
 let mut attrs:BTreeMap<String,String>=node.attributes().map(|a|(a.name().into(),a.value().into())).collect();
 for(k,val)in values{attrs.insert(k.clone(),val.clone());}
 let mut replacement="<accessory".to_string();for(k,v)in attrs{replacement.push_str(&format!(" {k}=\"{}\"",v.replace('&',"&amp;").replace('"',"&quot;").replace('<',"&lt;")));}replacement.push_str(" />");let range=node.range();let mut s=s.to_string();s.replace_range(range,&replacement);*value=s.into();encode(&v)
}
/// How many extra slots `outfit` has (empty ones included): the next appended one is slot 20 + this.
pub(super) fn count(blocks:&BTreeMap<String,Vec<u8>>,outfit:usize)->Result<usize,String>{Ok(targets_for(blocks,outfit)?.iter().filter(|t|t.section=="accessory_extra").count()/10)}
#[cfg(test)]mod tests{use super::*;
 #[test]fn new_extra_slots_preserve_order_and_other_outfits(){let mut b=BTreeMap::new();append(&mut b,0).unwrap();append(&mut b,1).unwrap();append(&mut b,0).unwrap();assert_eq!(targets_for(&b,0).unwrap().len(),targets().len()+20);assert_eq!(targets_for(&b,1).unwrap().len(),targets().len()+10);assert_eq!(targets_for(&b,2).unwrap().len(),targets().len());}
 /// `clone_set` copies the nodes verbatim, and refuses an outfit that already has a set -- MoreAccessories reads the
 /// first `accessorySet` of a type, so a second one would be silently dead slots.
 #[test]fn cloning_an_outfits_extra_slots_copies_unknown_attributes_and_refuses_an_occupied_outfit(){
  let fixture="<additionalAccessories><accessorySet type=\"0\"><accessory type=\"122\" id=\"7\" unknown=\"keep\" /><accessory type=\"120\" /></accessorySet></additionalAccessories>";
  let mut v=Value::Map(vec![("moreAccessories".into(),Value::Array(vec![1.into(),Value::Map(vec![("additionalAccessories".into(),fixture.into())])]))]);
  assert_eq!(clone_set(&mut v,0,3).unwrap(),2,"both slots of outfit 0, the empty one included");
  let text=xml(&mut v).unwrap().as_str().unwrap().to_string();
  assert!(text.contains("<accessorySet type=\"3\"><accessory type=\"122\" id=\"7\" unknown=\"keep\" /><accessory type=\"120\" /></accessorySet>"),"{text}");
  assert!(text.contains("<accessorySet type=\"0\">"),"the source set is gone: {text}");
  assert_eq!(clone_set(&mut v,0,3).unwrap_err(),"服裝 3 已經有額外飾品資料");
  assert_eq!(clone_set(&mut v,9,4).unwrap(),0,"an outfit with no set copies nothing");
 }
 #[test]fn extra_slot_selection_keeps_outfits_unknown_fields_and_stable_indices(){
 let fixture="<additionalAccessories><accessorySet type=\"0\"><accessory type=\"120\" unknown=\"keep\" /></accessorySet><accessorySet type=\"1\"><accessory type=\"120\" /></accessorySet></additionalAccessories>";
 let raw=encode(&Value::Map(vec![("moreAccessories".into(),Value::Array(vec![1.into(),Value::Map(vec![("additionalAccessories".into(),fixture.into())])]))])).unwrap();let blocks=BTreeMap::from([("KKEx".into(),raw.clone())]);let all=targets_for(&blocks,0).unwrap();assert_eq!(all.len(),targets().len()+10);let t=all.iter().find(|t|t.key=="accessory20_122").unwrap();let item=Item{key:"fixture".into(),guid:"test.mod".into(),source:"test.zipmod".into(),entry:crate::list::ListEntry{category_no:122,id:123,parent:"a_n_headtop".into(),..Default::default()}};let changed=patch(&raw,t,Some(&item),0).unwrap();let mut v=decode(&changed).unwrap();let text=xml(&mut v).unwrap().as_str().unwrap();assert!(text.contains("unknown=\"keep\""));assert!(text.contains("addMove02x=\"1\""));assert!(text.contains("type=\"122\""));assert!(text.contains("id=\"123\""));assert!(text.contains("parentKey=\"a_n_headtop\""));assert!(text.contains("<accessorySet type=\"1\"><accessory type=\"120\" /></accessorySet>"));assert_eq!(targets_for(&BTreeMap::from([("KKEx".into(),changed)]),0).unwrap().len(),all.len());
 }
}
