//! What the worn models allow, for the property editor: the maker hides the colour layers, options, sleeve types and
//! emblems a garment's `ChaClothesComponent` lacks (`CvsClothes.CheckUseColor`／`ChangeEmblemVisible`) and the accessory
//! colours its `ChaAccessoryComponent` lacks (`CvsAccessory.ChangeUseColorVisible`). Rows get `available` (false: the
//! game ignores the value for this model) and colour rows `default` (the model's `defMainColor0x`, 初期設定).
//! A garment or accessory whose model is not found gets nothing: the row stays as it was.
//!
//! `available:false` means the maker does not show the row; it is never a write limit (an edit is taken as usual). The
//! value stays in the card, and switching back to a model that has the thing must find it again — refusing the edit
//! while the row is hidden would leave a value that can never be changed back. Pages work the same way: `pages` below
//! is what the maker lets you click (`CustomChangeClothesMenu.InteractableSetting`), not what may be written.
use super::*;
use crate::unity::ClothesOptionGroups;

// ChaFileDefine.defClothesSubColor, identical in KK and KKS. The sub-prefabs
// determine which controls exist; GetClothesDefaultColor uses this palette.
const SUB_TOP_COLORS:[[f32;4];4]=[
 [0.882,0.882,0.882,1.0],
 [0.376,0.431,0.529,1.0],
 [0.882,0.882,0.882,1.0],
 [0.784,0.352,0.352,1.0],
];

fn worn_item<'a>(selection:&J,items:&'a [Item],key:&str)->Option<&'a Item>{
 let item=selection.get(key)?.get("item")?.as_str()?;items.iter().find(|i|i.key==item)
}

fn accessory_field<'a>(key:&'a str,slot:usize,base:&str,extra_suffix:&str)->Option<&'a str>{
 if slot<20 {key.strip_prefix(base)}
 else {key.split_once(extra_suffix).filter(|(prefix,_)|prefix.starts_with("plugins.MoreAccessories.")).map(|(_,field)|field)}
}
/// The accessory node the second move group needs, **lowercase because that is how the query stores it**:
/// `prefab_node_names_unity` lowercases every name it keeps (`unity.rs:1468`, inserted into the returned set
/// at `:1490`), so a needle spelled the way the game spells the node can never match. `.contains("N_move2")`
/// was therefore **false for every model from the day it was written** -- 2026-11-19 recorded that the store
/// is lowercase, and the predicate kept asking in capitals for nineteen days, which is why nobody has ever
/// seen those rows offered. Asserted by `the_second_move_needle_matches_the_stored_spelling`.
const SECOND_MOVE_NODE:&str="n_move2";

/// Whether the second move group's rows (`addMove.2.{3..5}`) are offered. `None` means **leave them as they
/// were**: the model was recorded before node names were kept, so "has the node" is unknown, and writing
/// `false` would hide rows whose value the card may legitimately hold (the module comment: `available` is
/// never a write limit). The one exception is a slot whose parent/move rows are not offered at all -- then
/// the whole group is off for a reason that does not depend on the model.
fn second_move_available(move2:Option<bool>,parent_editable:bool)->Option<bool>{
 match move2 {Some(m)=>Some(parent_editable&&m),None=>(!parent_editable).then_some(false)}
}

fn source(root:&Path,item:&Item)->Option<std::sync::Arc<(crate::unity::SourceBytes,Option<PathBuf>)>>{
 let zip=(!item.source.is_empty()).then(||PathBuf::from(&item.source));
 crate::accessories::accessory_bundle_shared(root,zip.as_deref(),&item.entry)
}
pub(super) fn accessory_colors(root:&Path,item:&Item)->Option<[[f32;4];4]>{
 let bytes=source(root,item)?;
 crate::unity::accessory_default_colors_recorded(&bytes.0,&item.entry.main_data).flatten()
}
fn garment(root:&Path,item:&Item)->Option<ClothesOptionGroups>{
 if item.entry.main_data.is_empty()||item.entry.main_data.eq_ignore_ascii_case("p_dummy"){
  return Some(ClothesOptionGroups{def_colors:[[1.0;4];3],..Default::default()});
 }
 let shared=source(root,item)?;
 // None: a model recorded before this query (an older OK card's own model), so its switches are unknown. The rows stay
 // as they were. Told by the store saying "not recorded", never from the value: a garment whose groups are legitimately
 // all defaults (no option, no sleeves, no colour layer) must still have its rows marked.
 crate::unity::clothes_option_groups_recorded(&shared.0,&item.entry.main_data)
}

fn sub_top_channels(subs:&[ClothesOptionGroups])->([bool;4],[bool;2]){
 let mut colors=[false;4];
 let mut emblems=[false;2];
 for sub in subs {
  for (used,sub_used) in colors[..3].iter_mut().zip(sub.use_color){*used|=sub_used;}
  colors[3]|=sub.has_accessory_renderer;
  for (used,sub_used) in emblems.iter_mut().zip(sub.emblem){*used|=sub_used;}
 }
 (colors,emblems)
}

fn annotate_clothes_layer(row:&mut J,prefix:&str,base:[f32;4]){
 let Some(suffix)=row["key"].as_str().and_then(|key|key.strip_prefix(prefix)) else{return;};
 let Some((field,channel))=suffix.split_once('.') else{return;};
 let Some(index)=channel.parse::<usize>().ok().filter(|i|*i<4) else{return;};
 let value=match field{
  "baseColor"=>base[index],
  "patternColor"=>1.0,
  _=>return,
 };
 row["default"]=json!(value);
 row["maker_default"]=json!(value);
}

/// Which clothes pages the maker lets you click, from the list entries (no model needed):
/// - `bot`: off when the top's `Coordinate` is 2 (a one-piece; `ChaControl.notBot`).
/// - `bra`: off when the top's `NotBra` is 1; a sailor top (Kind 1) takes it from its sub-part a instead, a jacket
///   (Kind 2) from sub-part a or b (`ChangeClothesTop`／`ChangeClothesTopParts` set `notBra` in that order).
/// - `shorts`: off when the bra's `Coordinate` is "2" (`ChangeClothesBra` sets `notShorts`).
/// - `male_bra`: the bra page exists for a male character only when the list has a bra whose `Sex` is not 3 or 99
///   (`CustomBase.IsMaleCoordinateBra`; a female always has it).
/// Display only: what the card holds for a page that is off is kept and editable (see the module comment).
fn pages(selection:&J,items:&[Item])->J{
 let info=|key:&str,field:&str|worn_item(selection,items,key).map(|i|i.entry.info(field).trim().to_string());
 let is=|v:Option<String>,want:&str|v.is_some_and(|v|v==want);
 let top_kind:i32=info("clothes0","Kind").and_then(|k|k.parse().ok()).unwrap_or(0);
 let not_bot=is(info("clothes0","Coordinate"),"2");
 let not_bra=match top_kind {
  1=>is(info("sub200","NotBra").or_else(||info("clothes0","NotBra")),"1"),
  2=>is(info("sub210","NotBra"),"1")||is(info("sub211","NotBra"),"1"),
  _=>is(info("clothes0","NotBra"),"1"),
 };
 let not_shorts=is(info("clothes2","Coordinate"),"2");
 let male_bra=items.iter().any(|i|i.entry.category_no==107&&!matches!(i.entry.info("Sex").trim().parse::<i32>(),Ok(3|99)));
 json!({"bot":!not_bot,"bra":!not_bra,"shorts":!not_shorts,"male_bra":male_bra,"top_kind":top_kind})
}

/// Annotate `props` (from `catalog_properties`) and return the per-garment summary (`clothes_model`).
pub(super) fn annotate(root:&Path,cache:&Path,original:&[u8],outfit:usize,props:&mut [J])->Result<J,String>{
 let items=catalog(root,cache)?;let targets=extra::targets_for(&blocks_from_card(original)?,outfit)?;
 let selection=current_selection(original,outfit,&targets,&items)?;
 let set=|props:&mut [J],prefix:&str,available:bool|{
  for p in props.iter_mut().filter(|p|p["key"].as_str().is_some_and(|key|key.starts_with(prefix))){
   p["available"]=json!(available);
  }
 };
 let mut summary=serde_json::Map::new();
 for kind in 0..9usize {
  let Some(item)=worn_item(&selection,&items,&format!("clothes{kind}")) else{continue};
  let top_kind:i32=item.entry.info("Kind").trim().parse().unwrap_or(0);
  let (use_color,emblem,opt,sleeves,defaults)=if kind==0&&matches!(top_kind,1|2){
   // The parent list entry can name a dummy prefab. Its Kind picks exactly
   // one family; the other three sub-targets reflect the same stored IDs.
   let base=if top_kind==1{200}else{210};
   let subs:Vec<_>=(base..base+3).filter_map(|cat|{
    worn_item(&selection,&items,&format!("sub{cat}")).and_then(|sub|garment(root,sub))
   }).collect();
   let (colors,emblems)=sub_top_channels(&subs);
   // If the recorded sources omit some sub-parts, keep unresolved layers
   // reachable. A positive flag can still be proven by a resolved sub-part.
   let colors=colors.map(|used|(used||subs.len()==3).then_some(used));
   (colors,emblems,[false;2],[false;3],SUB_TOP_COLORS)
  }else{
   let Some(g)=garment(root,item) else{continue};
   ([Some(g.use_color[0]),Some(g.use_color[1]),Some(g.use_color[2]),Some(false)],
    g.emblem,g.opt_present,if kind==0{g.sleeves_present}else{[false;3]},
    [g.def_colors[0],g.def_colors[1],g.def_colors[2],[1.0;4]])
  };
  for (i,(used,base)) in use_color.into_iter().zip(defaults).enumerate() {
   let prefix=format!("clothes.parts.{kind}.colorInfo.{i}.");
   if let Some(used)=used{set(props,&prefix,used);}
   for row in props.iter_mut(){annotate_clothes_layer(row,&prefix,base);}
  }
  match kind {
   2=>{for i in 0..2{set(props,&format!("clothes.hideBraOpt.{i}"),opt[i]);set(props,&format!("clothes.parts.2.hideOpt.{i}"),false);}}
   3=>{for i in 0..2{set(props,&format!("clothes.hideShortsOpt.{i}"),opt[i]);set(props,&format!("clothes.parts.3.hideOpt.{i}"),false);}}
   _=>{for i in 0..2{set(props,&format!("clothes.parts.{kind}.hideOpt.{i}"),opt[i]);}}
  }
  if kind==0 {
   set(props,"clothes.parts.0.sleevesType",sleeves.iter().any(|on|*on));
   if let Some(row)=props.iter_mut().find(|p|p["key"]=="clothes.parts.0.sleevesType"){
    row["maker_options"]=json!(sleeves);
   }
  }
  summary.insert(kind.to_string(),json!({"use_color":use_color,"option":opt,"sleeves":sleeves,
   "emblem":emblem,"default_colors":defaults,"top_kind":if kind==0{json!(top_kind)}else{J::Null}}));
 }
 // Accessories: useColor01..03 and rendAlpha (the 4th colour) of the worn item's ChaAccessoryComponent; whether the
 // parent and move rows are offered (`CvsAccessory.ChangeParentAndMoveSettingVisible`): not for an empty slot (type
 // 120), nor when the item's list says `HideHair==1` or `Parent=="null"`; the second move group only when the model
 // has an `N_move2` node. All of these are display only (see the module comment).
 let mut accessories=serde_json::Map::new();
 let extra_slots=targets.iter().filter(|target|target.section=="accessory_extra").count()/10;
 for slot in 0..20+extra_slots {
  let base=format!("accessory.parts.{slot}.");
  let extra_suffix=format!(".xml.{slot}.");
  let Some(item)=(121..=130).find_map(|cat|worn_item(&selection,&items,&format!("accessory{slot}_{cat}"))) else{
   let empty=!(121..=130).any(|cat|selection.get(format!("accessory{slot}_{cat}")).is_some());
   for row in props.iter_mut(){
    if let Some(field)=row["key"].as_str().and_then(|key|accessory_field(key,slot,&base,&extra_suffix)){
     if field=="parentKey"||field.starts_with("addMove")||
      (empty&&(field.starts_with("color")||matches!(field,"hideCategory"|"noShake"))){
      row["available"]=json!(false);
     }
    }
   }
   accessories.insert(slot.to_string(),json!({"parent_editable":false}));continue};
  let parent_editable=!(item.entry.info("HideHair").trim()=="1"||item.entry.info("Parent").trim()=="null");
  let shared=source(root,item);
  let palette=shared.as_ref().and_then(|s|match crate::unity::accessory_maker_palette_recorded(&s.0,&item.entry.main_data){
   Some(result)=>result,
   None=>crate::unity::parse_bundle_ref(&s.0).accessory_color_use(&item.entry.main_data).map(|u|crate::unity::AccessoryMakerPalette{
    enabled:[u.use01,u.use02,u.use03,!u.alpha.is_empty()],
    defaults:crate::unity::accessory_default_colors_recorded(&s.0,&item.entry.main_data).flatten(),
   }),
  });
  let use_color=palette.as_ref().map(|p|p.enabled);
  let default_colors=palette.and_then(|p|{
   let mut reset=p.defaults.or_else(||(!p.enabled.iter().any(|&enabled|enabled)).then_some([[1.;4];4]))?;
   for (enabled,color) in p.enabled.into_iter().zip(&mut reset){if !enabled{*color=[1.;4];}}
   Some(reset)
  });
  // None: the model was recorded before node names were kept for accessories; the second group's rows stay as they were.
  let move2=shared.as_ref().and_then(|s|crate::unity::prefab_node_names_recorded(&s.0,&item.entry.main_data)).map(|n|n.contains(SECOND_MOVE_NODE));
  for row in props.iter_mut(){
   let Some(field)=row["key"].as_str().and_then(|key|accessory_field(key,slot,&base,&extra_suffix)) else{continue};
   let color=if slot<20 {
    field.strip_prefix("color.").and_then(|path|path.split_once('.')).and_then(|(layer,channel)|Some((layer.parse::<usize>().ok()?,channel.parse::<usize>().ok()?)))
   }else{
    field.strip_prefix("color").and_then(|path|{let mut chars=path.chars();Some((chars.next()?.to_digit(10)? as usize,"rgba".find(chars.next()?)?))})
   };
   if let Some((layer,channel))=color.filter(|(layer,channel)|*layer<4&&*channel<4){
    if let Some(enabled)=use_color{row["available"]=json!(enabled[layer]);}
    if let Some(defaults)=default_colors{row["maker_default"]=json!(defaults[layer][channel]);}
    continue;
   }
   let available=if field=="parentKey"{Some(parent_editable)}
    else if let Some(path)=field.strip_prefix("addMove.2.") {
     path.split('.').next().and_then(|n|n.parse::<usize>().ok()).and_then(|index|if index<3{Some(parent_editable)}else{second_move_available(move2,parent_editable)})
    }else if let Some(path)=field.strip_prefix("addMove"){
     if path.starts_with('0'){Some(parent_editable)}else{second_move_available(move2,parent_editable)}
    }else{None};
   if let Some(available)=available{row["available"]=json!(available);}
  }
  accessories.insert(slot.to_string(),json!({"use_color":use_color,"parent_editable":parent_editable,"move2":move2,"default_colors":default_colors}));
 }
 Ok(json!({"clothes":summary,"accessories":accessories,"pages":pages(&selection,&items)}))
}

#[cfg(test)]
mod tests {
 use super::*;
 fn item(key:&str,cat:i32,info:&[(&str,&str)])->Item{
  Item{key:key.into(),guid:String::new(),source:String::new(),entry:crate::list::ListEntry{category_no:cat,extra:info.iter().map(|(k,v)|(k.to_string(),v.to_string())).collect(),..Default::default()}}
 }
 fn wear(pairs:&[(&str,&str)])->J{J::Object(pairs.iter().map(|(k,i)|(k.to_string(),json!({"item":i}))).collect())}

 #[test]
 fn sub_top_layers_and_defaults_stay_independent(){
  let outer=ClothesOptionGroups{use_color:[true,false,false],has_accessory_renderer:true,..Default::default()};
  let collar=ClothesOptionGroups{use_color:[false,true,false],..Default::default()};
  assert_eq!(sub_top_channels(&[outer,collar]).0,[true,true,false,true]);
  let mut rows=[
   json!({"key":"clothes.parts.0.colorInfo.3.baseColor.0","value":0.2}),
   json!({"key":"clothes.parts.0.colorInfo.3.patternColor.0","value":0.3}),
   json!({"key":"clothes.parts.0.colorInfo.2.baseColor.0","value":0.4}),
  ];
  for row in &mut rows{annotate_clothes_layer(row,"clothes.parts.0.colorInfo.3.",SUB_TOP_COLORS[3]);}
  assert!((rows[0]["maker_default"].as_f64().unwrap()-0.784).abs()<1e-6);
  assert_eq!(rows[1]["maker_default"],1.0);
  assert!(rows[2]["maker_default"].is_null());
  assert_eq!(rows[0]["value"],0.2);
 }

 #[test]
 fn pages_follow_the_list_entries_as_change_clothes_sets_them(){
  let items=vec![
   item("onepiece",105,&[("Coordinate","2"),("NotBra","1"),("Kind","0")]),
   item("sailor",105,&[("Kind","1"),("NotBra","0")]),item("sailor_a",106,&[("NotBra","1")]),
   item("jacket",105,&[("Kind","2"),("NotBra","1")]),item("jacket_a",106,&[("NotBra","0")]),item("jacket_b",106,&[("NotBra","1")]),
   item("swim",107,&[("Coordinate","2"),("Sex","3")]),item("bra",107,&[("Sex","99")]),
  ];
  let p=pages(&wear(&[("clothes0","onepiece"),("clothes2","swim")]),&items);
  assert_eq!((p["bot"].as_bool(),p["bra"].as_bool(),p["shorts"].as_bool()),(Some(false),Some(false),Some(false)));
  // A sailor top takes NotBra from sub-part a, not from itself.
  let p=pages(&wear(&[("clothes0","sailor"),("sub200","sailor_a")]),&items);assert_eq!(p["bra"],false);assert_eq!(p["bot"],true);
  // A jacket's own NotBra does not count; sub-part b does.
  let p=pages(&wear(&[("clothes0","jacket"),("sub210","jacket_a")]),&items);assert_eq!(p["bra"],true);
  let p=pages(&wear(&[("clothes0","jacket"),("sub210","jacket_a"),("sub211","jacket_b")]),&items);assert_eq!(p["bra"],false);
  // Every bra is Sex 3 or 99: no male bra page.
  assert_eq!(p["male_bra"],false);
  let mut more=items.clone();more.push(item("male",107,&[("Sex","0")]));
  assert_eq!(pages(&wear(&[]),&more)["male_bra"],true);
  assert_eq!(pages(&wear(&[]),&more)["shorts"],true);
 }

 /// The needle has to agree with **two** things, and the defect was that it agreed with only one of them: it must be
 /// the node the game looks for, and it must be spelled the way the query stores it. Asserting one alone is hollow --
 /// `"N_move2"` names the right node and never matches, `"n_move3"` is spelled right and names nothing. There is no
 /// producer to call here (`prefab_node_names_unity` needs a bundle), so the second half asserts the one line of it
 /// the needle must survive: `to_ascii_lowercase` at `unity.rs:1468`, whose output is what `:1490` inserts.
 #[test]
 fn the_second_move_needle_matches_the_stored_spelling(){
  // `ChaControl`: `objAcsMove[slot,1] = ... FindLoop("N_move2")` (KK `ChaControl.cs`, KKS the same name).
  assert!(SECOND_MOVE_NODE.eq_ignore_ascii_case("N_move2"),"the needle does not name the game's node: {SECOND_MOVE_NODE}");
  assert_eq!(SECOND_MOVE_NODE,SECOND_MOVE_NODE.to_ascii_lowercase(),
   "the stored set holds names put through to_ascii_lowercase (unity.rs:1468), so this needle can never match: {SECOND_MOVE_NODE}");
 }

 /// All three states of the recorded answer, `Some(true)` included -- it has never occurred on this tree (the needle
 /// asked in capitals, so every model answered `Some(false)`), which is exactly why the table is asserted here rather
 /// than from a sample. `None` must leave the rows alone (`available` is never a write limit, see the module comment);
 /// the one exception is a slot whose parent/move rows are off anyway, which does not depend on the model.
 #[test]
 fn the_second_move_group_follows_the_three_states_of_the_recorded_answer(){
  assert_eq!(second_move_available(Some(true),true),Some(true));
  assert_eq!(second_move_available(Some(true),false),Some(false));
  assert_eq!(second_move_available(Some(false),true),Some(false));
  assert_eq!(second_move_available(Some(false),false),Some(false));
  assert_eq!(second_move_available(None,true),None,"unknown must not hide rows the card may hold a value for");
  assert_eq!(second_move_available(None,false),Some(false));
 }
}
