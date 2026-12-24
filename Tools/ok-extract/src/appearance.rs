//! Maker image selectors. Source identities never collapse across zipmods.
#[allow(unused_imports)] use crate::gamefs::GamePath as _;
use std::{collections::BTreeMap,fs,io::Cursor,path::{Path,PathBuf}};
use serde::{Serialize,Deserialize};
use serde_json::{Value as J,json};
use rmpv::Value;
use sha2::{Digest,Sha256};
mod properties;
pub(crate) use properties::{patch_paths,list_paths};
mod extra;
mod eye_overlay;
mod ops;
pub(crate) use ops::shift_value;
mod accessory_ops;
mod coordinate_ops;
mod character_load;
mod material_ops;
mod material_ui;
mod maker_preview;
mod acc_parent;
mod textures;
mod overlays;
mod model_flags;
pub(crate) mod live_head;
pub(crate) mod live_body_kind;
pub(crate) mod live_kind;
pub(crate) mod timings;
mod live_head_ffi;
pub(crate) mod catalog_watch;
mod catalog_cache;
/// `catalog_cache::prepare_migrations_later`'s job, run here and now (its test drives it beside a stand-in open).
#[cfg(test)]
pub(crate) fn prepare_migrations_now(root:&Path){catalog_cache::migrations_work(root)}
#[cfg(test)]
mod single_slot_tests;
#[derive(Clone,Serialize,Deserialize)]
struct Item {key:String,guid:String,source:String,entry:crate::list::ListEntry}
#[derive(Clone,Serialize,Deserialize)]
pub struct Target {pub key:String,pub label:String,
 /// The text-table id of `label`, and the arguments it takes. The reader draws `label_id` (so the name follows the
 /// chosen language) and keeps `label` as the fallback for a table that has not got the id -- the id is the word, the
 /// `key` is the identity. An argument whose value is itself an id ("reader.…") is resolved first, so
 /// 「配件欄 3：髮飾」 is one row in each table instead of two hundred.
 pub label_id:String,
 #[serde(default,skip_serializing_if="serde_json::Map::is_empty")] pub label_args:serde_json::Map<String,J>,
 pub category:i32,block:String,section:String,path:String,property:String}
fn target(key:&str,label:&str,id:&str,cat:i32,section:&str,path:&str)->Target {
 Target{key:key.into(),label:label.into(),label_id:format!("reader.appearance.{id}"),label_args:serde_json::Map::new(),
  category:cat,block:"Custom".into(),section:section.into(),path:path.into(),property:format!("{section}.{path}")}
}
impl Target {
 fn with(mut self,name:&str,value:J)->Self {self.label_args.insert(name.into(),value);self}
}
/// The `Custom` block section and path ("face", "pupil.0.id") a Sideloader `Property` names (None: not a Custom field).
pub fn custom_field_of_property(property:&str)->Option<(String,String)>{
 targets().into_iter().find(|t|t.block=="Custom"&&t.property==property).map(|t|(t.section,t.path))
}
/// The `Custom` block fields (section, path) that select an entry of this list category.
pub fn custom_fields_of_category(category:i32)->Vec<(String,String)>{
 targets().into_iter().filter(|t|t.block=="Custom"&&t.category==category).map(|t|(t.section,t.path)).collect()
}
/// The text-table id of each clothes part (0..9), used as `{part}` of the pattern and emblem rows.
pub(crate) const CLOTHES_PART_IDS:[&str;9]=["reader.appearance.part_top","reader.appearance.part_bottom",
 "reader.appearance.part_bra","reader.appearance.part_shorts","reader.appearance.part_gloves",
 "reader.appearance.part_pantyhose","reader.appearance.part_socks","reader.appearance.part_shoes_inner",
 "reader.appearance.part_shoes_outer"];
/// Each original accessory category (121..130): its number, the text-table id used as `{category}` of the slot
/// rows, and the fallback name for a consumer with no text table of its own (OK Studio's panel is drawn in one
/// language). **One list**: `targets()` below reads the names from here instead of keeping a second copy beside
/// the ids, and the `accessory_items` action hands the same three columns to the panel, so a panel never writes
/// its own list of the ten (plan §E.2c-b; same reason the attach points come from `properties`' `parents`).
pub(crate) const ACCESSORY_CATEGORY_IDS:[(i32,&str,&str);10]=[
 (121,"reader.appearance.acs_hair","髮飾"),(122,"reader.appearance.acs_head","頭飾"),
 (123,"reader.appearance.acs_face","臉部配件"),(124,"reader.appearance.acs_neck","頸部配件"),
 (125,"reader.appearance.acs_body","身體配件"),(126,"reader.appearance.acs_waist","腰部配件"),
 (127,"reader.appearance.acs_leg","腿部配件"),(128,"reader.appearance.acs_arm","手臂配件"),
 (129,"reader.appearance.acs_hand","手部配件"),(130,"reader.appearance.acs_private","私密部位配件")];
/// The card after one of a page's operations (ops.rs), as `properties_apply` writes it.
#[cfg(test)]
pub(crate) fn live_test_op(card:&[u8],op:&str)->Result<Vec<u8>,String>{
  let (rows,paths)=ops::expand(card,0,&[serde_json::json!({"op":op})])?;
  if !paths.is_empty(){return Err(format!("{op} writes more than properties"));}
  properties::patch_properties(card,0,&rows)
}
/// The materials of the Material Editor page, and one change of theirs written as the page writes it.
#[cfg(test)]
pub(crate) fn live_test_materials(root:&Path,card:&Path)->Result<J,String>{let b=fs::read(card).map_err(|e|e.to_string())?;material_ui::catalog(root,card,0,&blocks_from_card(&b)?)}
#[cfg(test)]
pub(crate) fn live_test_renderer_rows(card:&[u8])->Result<Vec<(i64,String,i64,String)>,String>{material_ui::renderer_rows(blocks_from_card(card)?)}
#[cfg(test)]
pub(crate) fn live_test_keyword_rows(card:&[u8])->Result<Vec<(i64,i64,i64,String,String,String)>,String>{material_ui::keyword_rows(blocks_from_card(card)?)}
#[cfg(test)]
pub(crate) fn live_test_plain(card:&[u8])->Result<Option<Vec<u8>>,String>{material_ui::plain(card,blocks_from_card(card)?)}
#[cfg(test)]
pub(crate) fn live_test_material(card:&[u8],change:&J)->Result<Vec<u8>,String>{material_ui::apply(card,blocks_from_card(card)?,0,change)}
#[cfg(test)]
pub(crate) fn live_test_apply(card:&[u8],edits:&[J])->Result<Vec<u8>,String>{properties::patch_properties(card,0,edits)}
/// A kind picked as the grid picks it: the `nth` stock item of `target`'s own category, not the one worn.
#[cfg(test)]
pub(crate) fn live_test_pick(card:&[u8],library:&Path,target:&str,nth:usize)->Result<Vec<u8>,String>{
 let t=targets().into_iter().find(|t|t.key==target).ok_or("no such target")?;
 let lists=crate::list::load_characustom_dir_shared(&library.join("abdata/list/characustom"));
 let mut entries:Vec<_>=(0..2000).filter_map(|id|lists.get(t.category,id)).cloned().collect();
 if entries.len()<2{return Err(format!("{} stock items",entries.len()));}
 let entry=entries.swap_remove(1+nth%(entries.len()-1));
 patch(card,&t,Some(&Item{key:format!("stock{}",entry.id),guid:String::new(),source:String::new(),entry}),0)
}
#[cfg(test)]
pub(crate) fn live_test_pick_mod(card:&[u8],game:&Path,target:&str,nth:usize)->Result<Vec<u8>,String>{
 let t=targets().into_iter().find(|t|t.key==target).ok_or("no such target")?;
 let cache=std::env::temp_dir().join("ok-looks-catalog-mods");fs::create_dir_all(&cache).map_err(|e|e.to_string())?;
 let items=catalog(game,&cache)?;let mine:Vec<_>=items.iter().filter(|i|i.entry.category_no==t.category&&!i.guid.is_empty()).collect();
 if mine.is_empty(){return Err("no mod item".into());}
 patch(card,&t,Some(mine[(nth*37+5)%mine.len()]),0)
}
pub fn targets()->Vec<Target>{
 let mut t=Vec::new();
 for (key,label,cat,section,path) in [
 ("head","頭型",100,"face","headId"),("face_detail","臉部皮膚細節",400,"face","detailId"),
 ("eyebrow","眉毛種類",406,"face","eyebrowId"),("eyeline_up","上眼線種類",412,"face","eyelineUpId"),
 ("eyeline_down","下眼線種類",413,"face","eyelineDownId"),("eye_white","眼白種類",407,"face","whiteId"),
 ("eye_hi_up","上眼睛高光",410,"face","hlUpId"),("eye_hi_down","下眼睛高光",411,"face","hlDownId"),
 ("nose","鼻子種類",414,"face","noseId"),("lipline","唇線種類",404,"face","lipLineId"),
 ("mole","痣的種類",415,"face","moleId"),("eyeshadow","眼影種類",401,"face","baseMakeup.eyeshadowId"),
 ("cheek","腮紅種類",402,"face","baseMakeup.cheekId"),("lip","唇彩種類",403,"face","baseMakeup.lipId"),
 ("body_detail","身體皮膚細節",420,"body","detailId"),("sunburn","曬痕種類",422,"body","sunburnId"),
 ("nipple","乳頭種類",423,"body","nipId"),("underhair","陰毛種類",424,"body","underhairId"),
 ("hair_gloss","頭髮光澤種類",433,"hair","glossId")]{t.push(target(key,label,key,cat,section,path));}
 let mut mole_layout=target("mole_layout","痣位置預設","mole_layout",8,"face","moleLayout");
 mole_layout.block="Preset".into();
 t.push(mole_layout);
 for (i,label,id,cat) in [(0,"後髮","hair_back",101),(1,"前髮","hair_front",102),(2,"側髮","hair_side",103),(3,"附加頭髮","hair_option",104)]{
  t.push(target(&format!("hair{i}"),label,id,cat,"hair",&format!("parts.{i}.id")));}
 for i in 0..2 {
  let side=if i==0{"左"}else{"右"};
  let side_id=J::from(if i==0{"reader.appearance.side_left"}else{"reader.appearance.side_right"});
  t.push(target(&format!("pupil{i}"),&format!("{side}瞳孔種類"),"pupil",408,"face",&format!("pupil.{i}.id")).with("side",side_id.clone()));
  t.push(target(&format!("gradation{i}"),&format!("{side}瞳孔漸層"),"gradation",409,"face",&format!("pupil.{i}.gradMaskId")).with("side",side_id));
  t.push(target(&format!("facepaint{i}"),&format!("臉部彩繪 {}",i+1),"facepaint",405,"face",&format!("baseMakeup.paintId.{i}")).with("n",J::from(i+1)));
  let mut paint_layout=target(&format!("facepaint_layout{i}"),&format!("臉部彩繪 {} 位置預設",i+1),
   "facepaint_layout",7,"face",&format!("baseMakeup.paintLayout.{i}")).with("n",J::from(i+1));
  paint_layout.block="Preset".into();
  t.push(paint_layout);
  let mut body_paint=target(&format!("bodypaint{i}"),&format!("身體彩繪 {}",i+1),"bodypaint",421,"body",&format!("paintId.{i}")).with("n",J::from(i+1));
  body_paint.property=format!("ChaFileBody.PaintID{}", i+1);
  t.push(body_paint);
  let mut body_layout=target(&format!("bodypaint_layout{i}"),&format!("身體彩繪 {} 位置預設",i+1),
   "bodypaint_layout",3,"body",&format!("paintLayoutId.{i}")).with("n", J::from(i+1));
  body_layout.block="Preset".into();
  body_layout.property=format!("ChaFileBody.PaintLayoutID{}", i+1);
  t.push(body_layout);
 }
 for (i,label,cat) in [(0,"上衣",105),(1,"下裝",106),(2,"胸罩",107),(3,"內褲",108),(4,"手套",109),(5,"褲襪",110),(6,"襪子",111),(7,"室內鞋",112),(8,"室外鞋",112)]{
  let part=J::from(CLOTHES_PART_IDS[i]);
  let mut c=target(&format!("clothes{i}"),label,"",cat,"clothes",&format!("parts.{i}.id"));
  c.label_id=CLOTHES_PART_IDS[i].into();c.block="Coordinate".into();t.push(c);
  for channel in 0..4 {let mut c=target(&format!("pattern{i}_{channel}"),&format!("{label}花紋 {}",channel+1),"pattern",430,"clothes",&format!("parts.{i}.colorInfo.{channel}.pattern"))
   .with("part",part.clone()).with("n",J::from(channel+1));c.block="Coordinate".into();t.push(c);}
  for emblem in 0..2 {let mut c=target(&format!("emblem{i}_{emblem}"),&format!("{label}徽章 {}",emblem+1),"emblem",431,"clothes",&format!("parts.{i}.{}",if emblem==0{"emblemeId"}else{"emblemeId2"}))
   .with("part",part.clone()).with("n",J::from(emblem+1));c.block="Coordinate".into();t.push(c);}
 }
 for (i,label,cat) in [(0,"水手服上衣",200),(1,"水手服領口",201),(2,"水手服裝飾",202),(0,"外套上衣",210),(1,"外套領口",211),(2,"外套裝飾",212)]{
  let mut c=target(&format!("sub{cat}"),label,&format!("sub{cat}"),cat,"clothes",&format!("subPartsId.{i}"));c.block="Coordinate".into();t.push(c);
 }
 // Every original accessory slot can select every original accessory category.
 for i in 0..20 {for (cat,id,label) in ACCESSORY_CATEGORY_IDS {
  let mut c=target(&format!("accessory{i}_{cat}"),&format!("配件欄 {}：{label}",i+1),"accessory",cat,"accessory",&format!("parts.{i}.id"))
   .with("n",J::from(i+1)).with("category",J::from(id));c.block="Coordinate".into();t.push(c);
 }}
 for v in &mut t {
  let parts=v.path.split('.').collect::<Vec<_>>();
  v.property=if v.section=="face" {
   if parts[0]=="pupil"{format!("ChaFileFace.{}{}",if parts[2]=="id"{"Pupil"}else{"PupilGradient"},parts[1].parse::<usize>().unwrap()+1)}
   else if parts[0]=="baseMakeup"{if parts[1]=="paintId"{format!("ChaFileMakeup.PaintID{}",parts[2].parse::<usize>().unwrap()+1)}else{format!("ChaFileMakeup.{}",parts[1])}}
   else{format!("ChaFileFace.{}",v.path)}
  }else if v.section=="body" {
   // As Sideloader names them (and `body_paint::resolve` asks): a preset saved as "paintLayoutId.1" left the old row in
   // force, and a mod's preset was drawn with the old one's reach (C090, 2026-12-23).
   match parts[0]{"paintId"=>format!("ChaFileBody.PaintID{}",parts[1].parse::<usize>().unwrap()+1),
    "paintLayoutId"=>format!("ChaFileBody.PaintLayoutID{}",parts[1].parse::<usize>().unwrap()+1),_=>format!("ChaFileBody.{}",v.path)}
  }else if v.section=="hair"{if parts[0]=="parts"{format!("ChaFileHair.{}",["HairBack","HairFront","HairSide","HairOption"][parts[1].parse::<usize>().unwrap()])}else{format!("ChaFileHair.{}",v.path)}}
  else if v.section=="accessory"{format!("accessory{}.ChaFileAccessory.PartsInfo.id",parts[1])}
  else if parts[0]=="subPartsId"{format!("ChaFileClothes.Clothes{}Sub{}",if v.category<210{"Sailor"}else{"Jacket"},["A","B","C"][parts[1].parse::<usize>().unwrap()])}
  else {let prefix=["ClothesTop","ClothesBot","ClothesBra","ClothesShorts","ClothesGloves","ClothesPants","ClothesSocks","ClothesShoesInner","ClothesShoesOuter"][parts[1].parse::<usize>().unwrap()];
   format!("ChaFileClothes.{prefix}{}",if parts[2]=="id"{String::new()}else if parts[2]=="colorInfo"{format!("Pattern{}",parts[3])}else if parts[2]=="emblemeId"{"Emblem".into()}else{"Emblem2".into()})};
 }t
}
/// What the card has in each target's field right now: the stored id, the mod it came from (the sideloader
/// resolve row whose `Property` is this target's) and the catalogue item that matches, when one does. A UI that
/// lists the pictures needs this to mark the current one; the catalogue alone never said which was chosen, so the
/// old grid only highlighted what the user had clicked in that session (2026-11-18).
/// Extra MoreAccessories slots are left out: their id lives in the KKEx XML, not in a card field.
fn current_selection(original:&[u8],outfit:usize,targets:&[Target],items:&[Item])->Result<J,String>{
 let values:BTreeMap<String,String>=list_paths(original,outfit)?.into_iter().collect();
 let card=crate::card::parse_card_bytes(original,outfit as i32).ok();
 let mut out=serde_json::Map::new();
 for t in targets {
  let stored=if t.section=="accessory_extra" {
   let Some(slot)=t.path.split('.').nth(1).and_then(|n|n.parse::<usize>().ok()) else {continue};
   let Some(part)=card.as_ref().and_then(|card|card.accessory.get(slot)).filter(|part|part.type_id==t.category) else {continue};
   part.id
  } else {
   let Some(raw)=values.get(&format!("{}.{}",t.section,t.path)) else {continue};
   let Ok(value)=raw.parse::<i32>() else {continue};
   value
  };
  // An accessory slot wears one category at a time; the other nine targets of that slot are not what it holds.
  if t.section=="accessory" {
   let worn=t.path.split('.').nth(1).and_then(|i|values.get(&format!("accessory.parts.{i}.type"))).and_then(|v|v.parse::<i32>().ok());
   if worn!=Some(t.category) {continue}
  }
  // An accessory's resolve row is written per outfit ("outfit2.accessory3.ChaFileAccessory.PartsInfo.id",
  // push.rs outfit_prefix); the face/body/hair ones are not prefixed.
  let prefixed=format!("outfit{outfit}.{}",t.property);
  let resolve=card.as_ref().and_then(|c|c.resolves.iter().find(|r|r.property==t.property||r.property==prefixed));
  // The field holds the resolved slot; which of Slot/LocalSlot is the mod's own id differs by card, so both are
  // offered, in the order `ChaListCatalog::get_slot` (list.rs) tries them.
  let (guid,ids,item)=find_current_item(items,t.category,stored,resolve);
  out.insert(t.key.clone(),json!({"stored_id":stored,"ids":ids,"guid":guid,"item":item.map(|i|i.key.as_str()),
   "name":item.map(|i|i.entry.name.as_str()).or_else(||resolve.map(|r|r.name.as_str()))}));
 }
 Ok(J::Object(out))
}
fn find_current_item<'a>(items:&'a [Item],category:i32,stored:i32,resolve:Option<&crate::card::ResolveInfo>)->(String,Vec<i32>,Option<&'a Item>){
 let (guid,ids)=match resolve {Some(r)=>(r.mod_id.clone(),vec![r.slot,r.local_slot]),None=>(String::new(),vec![stored])};
 let item=ids.iter().find_map(|id|items.iter().find(|i|i.entry.category_no==category&&i.entry.id==*id&&i.guid.eq_ignore_ascii_case(&guid)));
 (guid,ids,item)
}
fn hash(data:&[u8])->String{format!("{:x}",Sha256::digest(data))}
fn retain_active_sources(items:&mut Vec<Item>,index:&std::collections::HashMap<String,PathBuf>){
 let normal=|p:&str|p.replace('\\',"/").to_ascii_lowercase();
 items.retain(|item|item.guid.is_empty()||index.get(&item.guid).or_else(||index.iter().find(|(g,_)|g.eq_ignore_ascii_case(&item.guid)).map(|(_,p)|p)).is_some_and(|path|normal(&item.source)==normal(&path.to_string_lossy())));
}
fn active_catalog(root:&Path,mut items:Vec<Item>)->Vec<Item>{
 let wanted=items.iter().filter(|i|!i.guid.is_empty()).map(|i|i.guid.clone()).collect();
 // Answered for no open: an original card opening on another thread meanwhile puts up its narrow view process-wide,
 // and read through it the grid lost a mod item that card does not wear (1 of 40 beside a stand-in open,
 // `the_maker_grid_keeps_its_mod_items_while_an_original_card_opens`, 2026-12-21). Only the index lookup waits.
 let index={let _no_open=crate::oklib::library_reads_of_no_open();crate::mods::find_guids(&root.join("mods"),Some(&wanted))};
 retain_active_sources(&mut items,&index);items
}
struct CachedCatalog {root:PathBuf,watch:catalog_watch::Watch,items:std::sync::Arc<Vec<Item>>}
/// The one line that says how many items the panel is answered with. **A zero here used to be silent**: the request
/// came back `valid:true` with `items: []`, every picker page drew blank and nothing anywhere said the number -- and
/// the reader's own four-case check (`GameRootProblem`, `OKGalleryAppearance.cpp:292`) cannot see this one, because
/// it only asks whether `abdata/` and `mods/` are there, not whether they answered with anything. So the zero case
/// also names the two things it read, which is what tells a root apart from a half-installed one.
fn catalog_line(root:&Path,items:&[Item])->String{
 let modded=items.iter().filter(|i|!i.guid.is_empty()).count();
 if items.is_empty(){
  let lists=crate::gamefs::read_dir(&root.join("abdata/list/characustom")).map(|rd|rd.flatten().count()).unwrap_or(0);
  let zips=crate::mods::all_zipmods(&root.join("mods")).len();
  format!("ok-extract: appearance catalog root={} items=0 -- nothing to pick: abdata/list/characustom entries={lists}, mods zipmods={zips}",root.display())
 } else {
  let guids=items.iter().filter(|i|!i.guid.is_empty()).map(|i|i.guid.to_ascii_lowercase()).collect::<std::collections::HashSet<_>>().len();
  format!("ok-extract: appearance catalog root={} items={} original={} zipmod={} guids={}",root.display(),items.len(),items.len()-modded,modded,guids)
 }
}
/// Both halves, because they are read by different people: `ffi_log` never reaches the CLI (no callback is
/// registered there) and `eprintln!` never reaches Unreal's log (it collects the callback, not raw stderr)
/// -- AGENTS.md, 「兩邊都要讀的診斷就兩邊都寫」.
fn announce_catalog(root:&Path,items:&[Item]){
 let line=catalog_line(root,items);
 crate::ffi::ffi_log(if items.is_empty(){1}else{0},&line);
 eprintln!("{line}");
}
fn catalog(root:&Path,cache:&Path)->Result<std::sync::Arc<Vec<Item>>,String>{
 // Two folders, not one: a card opened from the other game's folder asks for its own list and the set folder's by turns,
 // and each turn read the whole list again (2.2 s before the first makeup kind showed, 2026-12-23).
 static CURRENT:std::sync::Mutex<Vec<CachedCatalog>>=std::sync::Mutex::new(Vec::new());
 let mut current=CURRENT.lock().map_err(|_|"外觀目錄快取鎖定失敗")?;
 let canonical=root.canonicalize().map_err(|e|e.to_string())?;
 // A cache hit says nothing when there is something to pick (one line per rebuild is enough, and the panel asks
 // once per card); an empty catalogue says it every time, because every one of those is a page drawn blank.
 if let Some(at)=current.iter().position(|e|e.root==canonical){let mut entry=current.remove(at);if !entry.watch.changed(){let items=entry.items.clone();current.push(entry);drop(current);catalog_cache::prepare_migrations_later(root);if items.is_empty(){announce_catalog(root,&items);}return Ok(items);}}
 let mut watch=catalog_watch::Watch::new(&canonical);
 for _ in 0..3 {
  // One installation-level store, per zipmod (appearance/catalog_cache.rs): only new and changed archives are read.
  let allowed=targets().iter().map(|t|t.category).collect::<std::collections::HashSet<_>>();
  let (built,timing)=catalog_cache::build(root,cache,&allowed)?;
  let t=std::time::Instant::now();let items=active_catalog(root,built);let active_ms=t.elapsed().as_millis();
  let items=std::sync::Arc::new(items);
  let line=format!("ok-extract: appearance catalog timing list={}ms store_load={}ms read={}ms (archives read={} reused={} dropped={} waited_for_opens={}ms) store_write={}ms active={}ms store={}",
   timing.list_ms,timing.load_ms,timing.read_ms,timing.read,timing.reused,timing.dropped,timing.waited_ms,timing.write_ms,active_ms,timing.store);
  crate::ffi::ffi_log(0,&line);eprintln!("{line}");
  if !watch.available()||!watch.changed(){announce_catalog(root,&items);if current.len()>1{current.remove(0);}current.push(CachedCatalog{root:canonical,watch,items:items.clone()});drop(current);catalog_cache::prepare_migrations_later(root);return Ok(items);}
 }
 Err("素材目錄持續變更，請等檔案更新完成後再試".into())
}
/// The page size the picker asks for, capped. Same 48 as `thumbnails`, and for the same reason: the panel shows a
/// page at a time, and a page is what crosses the ABI.
pub(crate) const ITEM_PAGE_MAX:usize=48;

/// **One category, one page, and only the fields the change op needs.** Measured on 2026-12-08 against
/// `D:/KoikatuSunshinezz` (39133 items, 53 categories): the `catalog` action hands back the whole `Vec<Item>` --
/// **45,564,490 bytes** -- every time it is called, while the panel shows 48 rows. One category of full `Item`s is
/// 6,609,861 (cat 122, n=8052); the same category with only four of these fields is 1,192,432. The cost is not
/// `catalog()` (a process pays it once: 7.44 s cold, 1.94 s warm-on-disk, then an `Arc` clone) -- it is that
/// payload.
///
/// **One page, measured after landing: 10,452 bytes** -- the gate below prints it (worst of ten categories x four
/// pages, the whole report, this action's wrapper included). The 6,076 that the pre-landing note predicted was a
/// different quantity: four fields, rows only, one page of one category. Both are real; only the first is this
/// shape's, and only the first is reproducible by running the gate.
///
/// **Which six, and why those**: exactly what `accessory_ops::changes` reads out of an op, plus `key` for
/// `thumbnails`. So the panel can build the op from one row with no second round trip, and nothing here is
/// decided by taste. What it leaves out is what made the payload large: `source` (the zipmod's full path) and
/// `entry`'s `extra` map, `main_ab`, `main_data`, `main_tex` -- the picker needs none of them.
///
/// Returns `(total in this category, the rows of this page)`.
/// The ten accessory categories as the picker needs them: the number, the text-table id, and the name for a
/// consumer with no text table of its own. **The one list** is `ACCESSORY_CATEGORY_IDS`, which `targets()` reads
/// too -- a panel that kept its own copy is what this exists to prevent (plan §E.2c-b).
fn accessory_categories()->Vec<J>{
 ACCESSORY_CATEGORY_IDS.iter().map(|(id,label_id,label)|json!({"id":id,"label_id":label_id,"label":label})).collect()
}
fn accessory_item_rows(items:&[Item],category:i32,page:usize,page_size:usize)->(usize,Vec<J>){
 let page_size=page_size.clamp(1,ITEM_PAGE_MAX);
 let of_category=||items.iter().filter(|i|i.entry.category_no==category);
 let total=of_category().count();
 let rows=of_category().skip(page.saturating_mul(page_size)).take(page_size)
  .map(|i|json!({"key":i.key,"id":i.entry.id,"name":i.entry.name,"guid":i.guid,
                 "parent":i.entry.info("Parent"),"hide_hair":i.entry.info("HideHair").trim()=="1"}))
  .collect();
 (total,rows)
}

fn thumb(root:&Path,cache:&Path,item:&Item)->Result<Option<PathBuf>,String>{
 let folder=cache.join("thumbnails");fs::create_dir_all(&folder).map_err(|e|e.to_string())?;let path=folder.join(format!("{}.png",item.key));if path.ok_exists(){return Ok(Some(path));}
 let Some(png)=thumb_png(root,item) else {return Ok(None);};
 fs::write(&path,png).map_err(|e|e.to_string())?;Ok(Some(path))
}
/// The bundle and the asset a list row names for its thumbnail; none when the row names no picture.
fn thumb_source(item:&Item)->Option<(String,String)>{
 let (ab,tex)=(item.entry.info("ThumbAB"),item.entry.info("ThumbTex"));
 (!ab.is_empty()&&!tex.is_empty()&&ab!="0"&&tex!="0").then(||(ab.to_string(),tex.to_string()))
}
fn thumb_png(root:&Path,item:&Item)->Option<Vec<u8>>{
 let (ab,tex)=thumb_source(item)?;
 let zip=(!item.source.is_empty()).then_some(item.source.as_str());
 if let Some(png)=crate::sideloader_png(zip,root,&ab,&[tex.as_str()]) {return Some(png);}
 let picture=|bytes:&[u8]|crate::unity::sprite_png_from_ref(bytes,&tex)
  .or_else(||crate::unity::exact_png_from_ref(bytes,&tex).map(crate::flip_runtime_blit_v));
 // The archive's bundle of that name need not hold every row's picture: a mod may point at the game's own.
 let in_archive=|ab:&str|zip.and_then(|z|crate::mods::zipmod_thumb_bundle(Path::new(z),ab)).and_then(|b|picture(&b));
 in_archive(&ab)
  // Rows that name only the folder keep one bundle per picture in it, under the picture's name.
  .or_else(||if ab.ends_with(".unity3d") {None} else {in_archive(&format!("{}/{tex}.unity3d",ab.trim_end_matches('/')))})
  .or_else(||crate::gamefs::read(root.join("abdata").join(&ab)).ok().and_then(|b|picture(&b)))
  // Or in another mod's archive, as a part added to someone's set does: the index's one point query, no tree walk.
  .or_else(||zip.and_then(|_|crate::mods::override_bundle_source(&root.join("mods"),&ab)).and_then(|other|crate::mods::zipmod_thumb_bundle(&other,&ab)).and_then(|b|picture(&b)))
}
/// The pictures of a page of keys, a few archives at a time (each may be hundreds of MB), in the order asked. One that
/// cannot be read or written is an item with no picture, not a page with none.
fn thumbs(root:&Path,cache:&Path,items:&[Item],keys:&[&str])->Vec<J>{
 let wanted:Vec<&Item>=keys.iter().filter_map(|key|items.iter().find(|i|i.key==*key)).collect();
 let mut paths:Vec<Option<PathBuf>>=vec![None;wanted.len()];
 let next=std::sync::atomic::AtomicUsize::new(0);let done=std::sync::Mutex::new(&mut paths);
 std::thread::scope(|scope|for _ in 0..wanted.len().min(4) {scope.spawn(||{
  let _outside=crate::oklib::outside_opens_scope();
  loop {
   let at=next.fetch_add(1,std::sync::atomic::Ordering::Relaxed);let Some(item)=wanted.get(at) else {break;};
   let path=thumb(root,cache,item).unwrap_or_else(|e|{let line=format!("ok-extract: thumbnail of {} not written: {e}",item.entry.name);crate::ffi::ffi_log(1,&line);eprintln!("{line}");None});
   done.lock().unwrap_or_else(|e|e.into_inner())[at]=path;
  }
 });});
 wanted.iter().zip(paths).map(|(item,path)|json!({"key":item.key,"path":path})).collect()
}
fn decode(bytes:&[u8])->Result<Value,String>{rmpv::decode::read_value(&mut Cursor::new(bytes)).map_err(|e|e.to_string())}
fn encode(v:&Value)->Result<Vec<u8>,String>{let mut b=Vec::new();rmpv::encode::write_value(&mut b,v).map_err(|e|e.to_string())?;Ok(b)}
fn at<'a>(v:&'a mut Value,path:&str)->Result<&'a mut Value,String>{
 if path.is_empty(){return Ok(v);}let (key,rest)=path.split_once('.').unwrap_or((path,""));
 let child=match v {Value::Map(m)=>m.iter_mut().find(|(k,_)|k.as_str()==Some(key)).map(|(_,v)|v),Value::Array(a)=>key.parse::<usize>().ok().and_then(|i|a.get_mut(i)),_=>None}.ok_or_else(||format!("卡片缺少外觀欄位：{key}"))?;
 at(child,rest)
}
fn set(v:&mut Value,key:&str,value:Value)->Result<(),String>{let Value::Map(m)=v else{return Err("外觀資料不是欄位表".into());};if let Some((_,v))=m.iter_mut().find(|(k,_)|k.as_str()==Some(key)){*v=value;}else{m.push((key.into(),value));}Ok(())}
pub(crate) fn blocks_from_card(bytes:&[u8])->Result<BTreeMap<String,Vec<u8>>,String>{
 let (end,_)=crate::portable::png_snapshot(bytes)?;let extra=&bytes[end+12..];let mut c=Cursor::new(extra);crate::card::read_i32_le(&mut c)?;crate::card::read_dotnet_string(&mut c)?;crate::card::read_dotnet_string(&mut c)?;
 let n=crate::card::read_i32_le(&mut c)?;if n<0{return Err("預覽資料長度錯誤".into());}c.set_position(c.position()+n as u64);let n=crate::card::read_i32_le(&mut c)?;if n<0{return Err("區塊表長度錯誤".into());}let p=c.position() as usize;let table=decode(extra.get(p..p+n as usize).ok_or("區塊表截斷")?)?;c.set_position((p+n as usize) as u64);crate::card::read_i64_le(&mut c)?;let base=c.position() as usize;
 crate::card::lst_blocks(&table).into_iter().map(|(name,pos,len)|{if pos<0||len<0{return Err("區塊位置錯誤".into());}Ok((name,extra.get(base+pos as usize..base+pos as usize+len as usize).ok_or("區塊截斷")?.to_vec()))}).collect()
}

// ChaFileControl.LoadFacePreset resolves category 416 by the current headId
// and deserializes the TextAsset as a complete ChaFileFace.
fn apply_face_preset(root:&Path, original:&[u8], metadata:Option<Vec<u8>>)->Result<Vec<u8>,String>{
 let mut blocks=blocks_from_card(original)?;
 let custom=blocks.get_mut("Custom").ok_or("Missing Custom card data")?;
 let (mut face, wrapped, tail)=if let Ok(mut block @ Value::Map(_))=decode(custom) {
  if let Ok(face)=at(&mut block,"face"){(face.clone(),Some(block),None)}
  else{(block,None,None)}
 }else{
  let len=u32::from_le_bytes(custom.get(..4).ok_or("Truncated Custom block")?.try_into().unwrap()) as usize;
  let end=len.checked_add(4).filter(|end|*end<=custom.len()).ok_or("Truncated Face section")?;
  (decode(&custom[4..end])?,None,Some(end))
 };
 let head=at(&mut face,"headId")?.as_i64().and_then(|id|i32::try_from(id).ok()).ok_or("Invalid head ID")?;
 let catalog=crate::list::load_characustom_dir_shared(&root.join("abdata/list/characustom"));
 let entry=catalog.get(416,head).ok_or_else(||format!("No face preset for head {head} in {}",root.display()))?;
 let assets=crate::list::text_assets_from_bundle(&root.join("abdata").join(&entry.main_ab));
 let (_,bytes)=assets.into_iter().find(|(name,_)|name.eq_ignore_ascii_case(&entry.main_data)).ok_or("Face preset TextAsset is missing")?;
 let mut preset=decode(&bytes)?;
 if at(&mut preset,"headId")?.as_i64().is_none() || at(&mut preset,"shapeValueFace")?.as_array().is_none_or(|a|a.len()!=52){
  return Err("Face preset has an unexpected head ID or shape count".into());
 }
 *custom=if let Some(mut block)=wrapped{
  *at(&mut block,"face")?=preset;
  encode(&block)?
 }else if let Some(end)=tail{
  let mut result=(bytes.len() as u32).to_le_bytes().to_vec();
  result.extend(bytes);
  result.extend_from_slice(&custom[end..]);
  result
 }else{bytes};
 if let Some(data)=metadata{blocks.insert("KKEx".into(),data);}
 if let Some(data)=blocks.get_mut("KKEx"){
  let mut extended=decode(data)?;
  for target in targets().into_iter().filter(|target|target.block=="Custom"&&target.section=="face"){
   resolver_value(&mut extended,&target.property,None)?;
  }
  *data=encode(&extended)?;
 }
 write_blocks(original,blocks)
}
fn appearance_fingerprint(blocks:&BTreeMap<String,Vec<u8>>)->Result<String,String>{
 fn clean(v:&mut Value){match v{Value::Map(m)=>{m.retain(|(k,_)|!matches!(k.as_str(),Some("shapeValueFace"|"shapeValueBody"|"bustSoftness"|"bustWeight")));for(_,v)in m.iter_mut(){clean(v)}m.sort_by(|(a,_),(b,_)|a.to_string().cmp(&b.to_string()));},Value::Array(a)=>for v in a{clean(v)},_=>{}}}
 let raw=blocks.get("Custom").ok_or("缺少身體資料")?;let mut values=Vec::new();
 if let Ok(mut v)=decode(raw){if v.is_map(){if v.as_map().is_some_and(|m|m.iter().any(|(k,_)|k.as_str()==Some("face"))){for key in ["face","body","hair"]{let mut section=at(&mut v,key)?.clone();clean(&mut section);values.push(section);}}else{clean(&mut v);values.push(v);}}}
 if values.is_empty(){let mut p=0;while p<raw.len(){let n=u32::from_le_bytes(raw.get(p..p+4).ok_or("身體資料截斷")?.try_into().unwrap()) as usize;p+=4;let mut v=decode(raw.get(p..p+n).ok_or("身體資料截斷")?)?;p+=n;if values.is_empty()&&v.as_map().is_some_and(|m|m.iter().any(|(k,_)|k.as_str()==Some("face"))){let mut sections=Vec::new();for key in ["face","body","hair"]{let mut section=at(&mut v,key)?.clone();clean(&mut section);sections.push(section);}values=sections;}else{clean(&mut v);values.push(v);}}}
 let mut bytes=encode(&Value::Array(values))?;bytes.extend(blocks.get("Coordinate").ok_or("缺少服裝資料")?);let mut parameter=decode(blocks.get("Parameter").ok_or("缺少角色識別資料")?)?;for key in ["lastname","firstname","sex"]{bytes.extend(encode(at(&mut parameter,key)?)?);}Ok(hash(&bytes))
}
/// Index only small appearance blocks. Skip PNG pixels and KKEx texture blobs
/// with file seeks; installed libraries can contain hundreds of GB of cards.
fn appearance_blocks_from_file(path:&Path)->Result<BTreeMap<String,Vec<u8>>,String>{
 use std::io::{Read,Seek,SeekFrom};
 let mut file=fs::File::open(path).map_err(|e|e.to_string())?;
 fn read(file:&mut fs::File,n:usize)->Result<Vec<u8>,String>{if n>32*1024*1024{return Err("索引區塊過大".into());}let mut b=vec![0;n];file.read_exact(&mut b).map_err(|e|e.to_string())?;Ok(b)}
 let magic=read(&mut file,8)?;if magic!=b"\x89PNG\r\n\x1a\n"{return Err("不是角色 PNG".into());}
 loop{let h=read(&mut file,8)?;let n=u32::from_be_bytes(h[..4].try_into().unwrap()) as u64;file.seek(SeekFrom::Current((n+4) as i64)).map_err(|e|e.to_string())?;if &h[4..]==b"IEND"{break;}}
 read(&mut file,4)?;for _ in 0..2{let mut n=0u32;let mut shift=0;loop{let b=read(&mut file,1)?[0];if shift>28{return Err("字串長度錯誤".into());}n|=((b&127) as u32)<<shift;shift+=7;if b<128{break;}}file.seek(SeekFrom::Current(n as i64)).map_err(|e|e.to_string())?;}
 let n=u32::from_le_bytes(read(&mut file,4)?.try_into().unwrap());file.seek(SeekFrom::Current(n as i64)).map_err(|e|e.to_string())?;
 let n=u32::from_le_bytes(read(&mut file,4)?.try_into().unwrap()) as usize;let table=decode(&read(&mut file,n)?)?;read(&mut file,8)?;let base=file.stream_position().map_err(|e|e.to_string())?;
 let mut blocks=BTreeMap::new();for(name,pos,len)in crate::card::lst_blocks(&table){if !matches!(name.as_str(),"Custom"|"Coordinate"|"Parameter"){continue;}if pos<0||len<0{return Err("外觀區塊位置錯誤".into());}file.seek(SeekFrom::Start(base+pos as u64)).map_err(|e|e.to_string())?;blocks.insert(name,read(&mut file,len as usize)?);}Ok(blocks)
}
const PROVENANCE:&str="OpenKoikatsu.AppearanceSource";
/// Old lean PNGs omitted KKEx. Recover only an exact, unambiguous original;
/// guessing from a name or a shared numeric mod ID would change untouched parts.
fn original_metadata(root:&Path,cache:&Path,bytes:&[u8])->Result<Option<Vec<u8>>,String>{
 let portable=crate::portable::png_snapshot(bytes)?.1.is_some();
 let current=blocks_from_card(bytes)?;
 if current.get("KKEx").and_then(|b|decode(b).ok()).is_some_and(|v|v.as_map().is_some_and(|m|m.iter().any(|(k,_)|k.as_str()==Some(PROVENANCE)))){return Ok(None);}
 let fingerprint=appearance_fingerprint(&current)?;
 if !portable{let mut data=current.get("KKEx").map(|b|decode(b)).transpose()?.unwrap_or(Value::Map(Vec::new()));set(&mut data,PROVENANCE,Value::Array(vec![1.into(),Value::Map(vec![("fingerprint".into(),fingerprint.into())])]))?;return Ok(Some(encode(&data)?));}
 fn walk(p:&Path,files:&mut Vec<PathBuf>){if let Ok(rd)=crate::gamefs::read_dir(p){for e in rd.flatten(){let p=e.path();if p.ok_is_dir(){walk(&p,files)}else if p.extension().is_some_and(|e|e.eq_ignore_ascii_case("png")){files.push(p);}}}}
 let mut files=Vec::new();walk(&root.join("UserData/chara"),&mut files);files.sort();
 let stamp=hash(files.iter().filter_map(|p|crate::gamefs::metadata(p).ok().map(|m|format!("{}:{}:{:?}",p.display(),m.len(),m.modified().ok()))).collect::<Vec<_>>().join("\n").as_bytes());
 let index_path=cache.join(format!("source-index-v3-{stamp}.json"));
 let index:BTreeMap<String,Vec<PathBuf>>=if let Ok(b)=crate::gamefs::read(&index_path){serde_json::from_slice(&b).map_err(|e|e.to_string())?}else{let mut index=BTreeMap::<String,Vec<PathBuf>>::new();for p in files{if let Ok(b)=appearance_blocks_from_file(&p){if let Ok(key)=appearance_fingerprint(&b){index.entry(key).or_default().push(p);}}}let tmp=index_path.with_extension(format!("{}.tmp",std::process::id()));fs::write(&tmp,serde_json::to_vec(&index).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;if let Err(e)=fs::rename(&tmp,&index_path){if !index_path.ok_exists(){return Err(e.to_string());}let _=fs::remove_file(tmp);}index};
 let paths=index.get(&fingerprint).ok_or("舊版獨立卡缺少素材來源，找不到外觀資料完全相符的原始卡；已保留目前角色")?;
 let mut candidates=BTreeMap::new();for p in paths{let data=crate::gamefs::read(p).map_err(|e|e.to_string())?;let blocks=blocks_from_card(&data)?;if appearance_fingerprint(&blocks)?!=fingerprint{continue;}let kkex=blocks.get("KKEx").cloned().unwrap_or_else(||encode(&Value::Map(Vec::new())).unwrap());candidates.entry(hash(&kkex)).or_insert((p,kkex));}
 if candidates.len()!=1{return Err("舊版獨立卡符合多個不同模組來源，無法安全決定素材；已保留目前角色".into());}
 let (_, (path,raw))=candidates.into_iter().next().unwrap();let mut merged=decode(&raw)?;
 // Legacy APNG conversion normalized editable bone/pregnancy state. Missing
 // runtime modifiers mean empty, not permission to re-enable the source card's
 // old modifiers. Restore appearance sources while retaining the current
 // card's exact editor state (including intentionally absent plugin records).
 if let Value::Map(entries)=&mut merged{entries.retain(|(key,_)|!matches!(key.as_str(),Some("KKABMPlugin.ABMData"|"KK_PregnancyPlus")));}
 if let Some(b)=current.get("KKEx"){if let Value::Map(m)=decode(b)?{for(k,v)in m{if let Some(k)=k.as_str(){set(&mut merged,k,v)?;}}}}
 set(&mut merged,PROVENANCE,Value::Array(vec![1.into(),Value::Map(vec![("source".into(),path.to_string_lossy().to_string().into()),("fingerprint".into(),fingerprint.into())])]))?;Ok(Some(encode(&merged)?))
}
fn custom(raw:&[u8],t:&Target,id:i32)->Result<Vec<u8>,String>{
 if let Ok(mut v)=decode(raw){if at(&mut v,&t.section).is_ok(){*at(&mut v,&format!("{}.{}",t.section,t.path))?=id.into();return encode(&v);}}
 let index=match t.section.as_str(){"face"=>0,"body"=>1,"hair"=>2,_=>return Err("不支援此外觀區段".into())};
 let mut pos=0;let mut out=Vec::new();let mut i=0;let mut changed=false;
 while pos<raw.len(){let end=pos.checked_add(4).ok_or("外觀資料長度溢位")?;let n=u32::from_le_bytes(raw.get(pos..end).ok_or("外觀資料截斷")?.try_into().unwrap()) as usize;pos=end;
  let b=raw.get(pos..pos+n).ok_or("外觀資料截斷")?;let mut v=decode(b)?;
  // Some Custom blocks wrap one face/body/hair map rather than three maps.
  if i==0&&at(&mut v,&t.section).is_ok(){*at(&mut v,&format!("{}.{}",t.section,t.path))?=id.into();changed=true;}
  else if i==index{*at(&mut v,&t.path)?=id.into();changed=true;}
  let b=encode(&v)?;out.extend((b.len() as u32).to_le_bytes());out.extend(b);pos+=n;i+=1;
 }if !changed{return Err("外觀資料區段不足".into());}Ok(out)
}
/// Write the picked id into the outfit, plus what the maker changes along with it when the id really changes
/// (`CvsClothes.UpdateSelectClothes`／`CvsAccessory.UpdateSelectAccessoryKind`): a new top starts at sleeve type 0;
/// a new accessory whose list says `HideHair==1` drops its parent (`parentKey=""`, the list default), whatever the
/// maker's "keep parent" setting. Reapplying the same id changes nothing, so `verify` stays idempotent.
fn coordinate(raw:&[u8],t:&Target,id:i32,outfit:usize,reset:bool,hide_hair:bool)->Result<Vec<u8>,String>{
 let mut v=decode(raw)?;let slot=match &mut v {Value::Array(a)=>a.get_mut(outfit).ok_or("服裝索引超出範圍")?,v=>v};
 let Value::Binary(bin)=slot else{return Err("服裝資料格式不支援".into());};let mut pos=0;let mut out=Vec::new();
 for section in ["clothes","accessory","makeup"]{
  if section=="makeup" {out.push(*bin.get(pos).ok_or("服裝化妝資料截斷")?);pos+=1;}
  let n=u32::from_le_bytes(bin.get(pos..pos+4).ok_or("服裝資料截斷")?.try_into().unwrap()) as usize;pos+=4;
  let bytes=bin.get(pos..pos+n).ok_or("服裝資料截斷")?;let mut data=decode(bytes)?;
  if section==t.section {
   let field=at(&mut data,&t.path)?;let changed=field.as_i64()!=Some(id as i64);*field=id.into();
   if changed&&section=="clothes"&&t.path=="parts.0.id" {if let Ok(f)=at(&mut data,"parts.0.sleevesType"){*f=0.into();}}
   if section=="accessory"{let slot=t.path.split('.').nth(1).ok_or("配件欄位缺少索引")?;*at(&mut data,&format!("parts.{slot}.type"))?=if reset{120}else{t.category}.into();
    if changed&&hide_hair {if let Ok(f)=at(&mut data,&format!("parts.{slot}.parentKey")){*f="".into();}}}}
  let b=encode(&data)?;out.extend((b.len() as u32).to_le_bytes());out.extend(b);pos+=n;
 }out.extend(&bin[pos..]);*bin=out;encode(&v)
}
/// `parents` (editor_accessory_parents.json) is the list of parent bones we know, not what a card may hold: a plugin
/// (KKS_MoreAccessoryParents, a mod's own bones) adds keys the list does not name, and the card keeps them. So a parent
/// row whose value is not in the list is marked `out_of_range` and still accepted (properties.rs `"parent"` only refuses
/// control characters or an over-long name). `""` is a real value: the list default (`ChangeAccessory` reads the list's
/// `Parent` then), the first entry of the list.
fn mark_unknown_parents(props:&mut [J],parents:&J){
 let known:std::collections::HashSet<&str>=parents.as_array().into_iter().flatten().filter_map(|p|p["key"].as_str()).collect();
 for p in props.iter_mut(){if p["kind"]=="parent"{if let Some(v)=p["value"].as_str(){if !known.contains(v){p["out_of_range"]=json!(true);}}}}
}
fn resolver(kkex:&[u8],property:&str,item:Option<&Item>)->Result<Vec<u8>,String>{
 let mut v=if kkex.is_empty(){Value::Map(Vec::new())}else{decode(kkex)?};
 resolver_value(&mut v,property,item)?;encode(&v)
}
fn resolver_rows(v:&mut Value)->Result<&mut Vec<Value>,String>{
 let key=if !v.as_map().is_some_and(|m|m.iter().any(|(k,_)|k.as_str()==Some("com.bepis.sideloader.universalautoresolver")))&&v.as_map().is_some_and(|m|m.iter().any(|(k,_)|k.as_str()==Some("EC.Core.Sideloader.UniversalAutoResolver"))){"EC.Core.Sideloader.UniversalAutoResolver"}else{"com.bepis.sideloader.universalautoresolver"};
 
 if !v.as_map().is_some_and(|m|m.iter().any(|(k,_)|k.as_str()==Some(key))){set(v,key,Value::Array(vec![1.into(),Value::Map(vec![("info".into(),Value::Array(Vec::new()))])]))?;}
 // Resolver keys contain dots; use the literal top-level map key.
 let Value::Map(map)=v else{return Err("模組資料格式不支援".into());};
 let plugin=map.iter_mut().find(|(k,_)|k.as_str()==Some(key)).map(|(_,v)|v).unwrap();
 let data=match plugin{Value::Array(a)=>a.get_mut(1).ok_or("解析器資料不足")?,v if v.as_map().is_some_and(|m|m.iter().any(|(k,_)|k.as_str()==Some("info")))=>v,Value::Map(m)=>m.iter_mut().find(|(k,_)|k.as_str()==Some("1")||k.as_i64()==Some(1)).map(|(_,v)|v).ok_or("解析器資料不足")?,v=>v};
 let info=at(data,"info")?;let Value::Array(list)=info else{return Err("解析器清單格式不支援".into());};
 Ok(list)
}
fn resolver_value(v:&mut Value,property:&str,item:Option<&Item>)->Result<(),String>{
 let list=resolver_rows(v)?;
 list.retain(|v|{let decoded=if let Value::Binary(b)=v{decode(b).ok()}else{Some(v.clone())};!decoded.and_then(|mut v|at(&mut v,"Property").ok().and_then(|v|v.as_str().map(str::to_owned))).is_some_and(|p|p==property)});
 if let Some(item)=item.filter(|i|!i.guid.is_empty()) {let row=Value::Map(vec![("ModID".into(),item.guid.clone().into()),("Slot".into(),item.entry.id.into()),("LocalSlot".into(),item.entry.id.into()),("Property".into(),property.into()),("CategoryNo".into(),item.entry.category_no.into()),("Name".into(),item.entry.name.clone().into())]);list.push(Value::Binary(encode(&row)?));}
 Ok(())
}

fn copy_pupil_resolver(original:&[u8],patched:&[u8],ops:&[J])->Result<Vec<u8>,String>{
 let copies:Vec<_>=ops.iter().filter(|op|op["op"]=="eye_copy").filter_map(|op|op["from"].as_u64().filter(|side|*side<2)).collect();
 if copies.is_empty(){return Ok(patched.to_vec());}
 let mut blocks=blocks_from_card(patched)?;
 let Some(bytes)=blocks.get("KKEx") else{return Ok(patched.to_vec());};
 let mut source=decode(blocks_from_card(original)?.get("KKEx").ok_or("缺少瞳孔来源区段")?)?;
 if !source.as_map().is_some_and(|m|m.iter().any(|(key,_)|matches!(key.as_str(),
  Some("com.bepis.sideloader.universalautoresolver"|"EC.Core.Sideloader.UniversalAutoResolver")))){
  return Ok(patched.to_vec());
 }
 let mut target=decode(bytes)?;
 let source=resolver_rows(&mut source)?;
 let target_rows=resolver_rows(&mut target)?;
 let definitions=targets();
 for side in copies {
  for prefix in ["pupil","gradation"] {
   let property=|side|definitions.iter().find(|t|t.key==format!("{prefix}{side}")).map(|t|t.property.as_str());
   let (Some(from),Some(to))=(property(side),property(1-side)) else{continue;};
   let unpack=|row:&Value| if let Some(bin)=row.as_slice(){decode(bin).ok()}else{Some(row.clone())};
   let matches=|row:&Value,name:&str|textures::mget(row,"Property").and_then(Value::as_str)==Some(name);
   target_rows.retain(|row|!unpack(row).is_some_and(|row|matches(&row,to)));
   for row in source.iter().filter_map(unpack).filter(|row|matches(row,from)) {
    let mut row=row;
    set(&mut row,"Property",to.into())?;
    target_rows.push(Value::Binary(encode(&row)?));
   }
  }
 }
 blocks.insert("KKEx".into(),encode(&target)?);
 write_blocks(patched,blocks)
}
/// A type selection replaces the selected slot's authored texture. A saved
/// MaterialEditor MainTex must not silently keep drawing the previous type.
/// Geometry slot changes follow MaterialEditor's own maker reset scopes.
fn clear_material_conflicts(bytes:&[u8],t:&Target,outfit:usize)->Result<Vec<u8>,String>{
 let mut root=decode(bytes)?;clear_material_conflicts_value(&mut root,t,outfit)?;encode(&root)
}
/// The card without the textures of Material Editor's that picking one of these kinds takes off it (live_face.rs `read_bare`).
pub(crate) fn without_face_textures(card:&[u8],outfit:usize,kinds:&[&str])->Result<Vec<u8>,String>{
 // As an edited OK card is: opened from the library and the installation, whose answers its own pack need not hold.
 let stripped;let card=if crate::oklib::png_has_chunk(card,crate::oklib::CARD_CHUNK)&&crate::oklib::configured_library().is_some(){stripped=crate::oklib::working_card(card)?;&stripped[..]}else{card};
 let mut blocks=blocks_from_card(card)?;
 if let Some(bytes)=blocks.get("KKEx"){
  let mut root=decode(bytes)?;
  for t in targets().iter().filter(|t|kinds.contains(&t.key.as_str())){clear_material_conflicts_value(&mut root,t,outfit)?;}
  let bytes=encode(&root)?;blocks.insert("KKEx".into(),bytes);
 }
 write_blocks(card,blocks)
}
fn clear_material_conflicts_value(root:&mut Value,t:&Target,outfit:usize)->Result<(),String>{
 let Value::Map(map)=root else{return Err("模組資料格式錯誤".into());};
 for(key,plugin)in map{if !key.as_str().is_some_and(|k|k.to_ascii_lowercase().contains("materialeditor")){continue;}
  let data=match plugin{Value::Array(a)=>a.get_mut(1),v=>Some(v)};let Some(Value::Map(data))=data else{continue;};
  for(key,value)in data{let name=key.as_str().unwrap_or("");if !(name.ends_with("PropertyList")||matches!(name,"MaterialShaderList"|"MaterialCopyList")){continue;}
   let Value::Binary(raw)=value else{continue;};let mut list=decode(raw)?;let Value::Array(rows)=&mut list else{continue;};
   rows.retain(|row|{
    let get=|key:&str|row.as_map().and_then(|m|m.iter().find(|(k,_)|k.as_str()==Some(key)).map(|(_,v)|v));
    let kind=get("ObjectType").and_then(Value::as_i64).unwrap_or(-1);let coord=get("CoordinateIndex").and_then(Value::as_i64).unwrap_or(0);let slot=get("Slot").and_then(Value::as_i64).unwrap_or(0);
    let material=get("MaterialName").or_else(||get("RendererName")).and_then(Value::as_str).unwrap_or("").to_ascii_lowercase();let prop=get("Property").and_then(Value::as_str).unwrap_or("").trim_start_matches('_').to_ascii_lowercase();
    let index=t.path.split('.').nth(1).and_then(|s|s.parse::<i64>().ok()).unwrap_or(0);
    let geometry=matches!(t.category,100..=112|121..=130|200..=212);
    let scoped=if t.section=="clothes"{kind==1&&coord==outfit as i64&&slot==if t.path.starts_with("subPartsId"){0}else{index}}
     else if matches!(t.section.as_str(),"accessory"|"accessory_extra"){kind==2&&coord==outfit as i64&&slot==index}
     else if t.section=="hair"{kind==3&&(t.category==433||slot==index)}
     else if kind==4{match t.category{
      100=>["face","head","hitomi","sirome","mayuge","eyeline","nose","mole","tooth","teeth","tongue"].iter().any(|s|material.contains(s)),
      406=>material.contains("mayuge")||material.contains("eyebrow"),
      412=>material.contains("eyeline")&&!material.contains("down")&&!material.contains("_low"),413=>material.contains("eyeline")&&(material.contains("down")||material.contains("_low")),
      407=>material.contains("sirome")||material.contains("white"),408..=411=>material.contains("hitomi")||material.contains("pupil"),
      414=>material.contains("nose")||material.contains("face"),415=>material.contains("mole")||material.contains("face"),
      400..=405=>material.contains("face"),420..=423=>material.contains("body")||material.contains("nip"),424=>material.contains("underhair"),_=>false}}
     else{false};
    if !scoped{return true;}if geometry{return false;}
    if name!="MaterialTexturePropertyList"{return true;}
    !match t.category{410=>matches!(prop.as_str(),"overtex"|"overtex1"|"eyehighlight"|"eyehiuptex"),411=>matches!(prop.as_str(),"overtex2"|"eyehighlight2"|"eyehidowntex"),433=>prop.contains("hairgloss"),430|431=>prop.starts_with("maintex"),408|409=>matches!(prop.as_str(),"maintex"|"gradmask"|"gradationmask"),400|420=>matches!(prop.as_str(),"maintex"|"detailmask"|"normalmask"),414=>matches!(prop.as_str(),"maintex"|"detailmask"|"normalmap"),_=>matches!(prop.as_str(),"maintex"|"overtex"|"overtex2")}
   });*raw=encode(&list)?;
  }
 }Ok(())
}
// Sparse overlays retain borrowed image/plugin buffers until the single final
// write. Map positions preserve duplicate keys and authored entry ordering.
enum ExtendedPatch {
 Replace(Value),
 Map(Vec<(usize,ExtendedPatch)>,Vec<(Value,Value)>),
 Element(usize,Box<ExtendedPatch>),
}
fn overlay_extended<'a>(base:&rmpv::ValueRef<'a>,patch:&'a ExtendedPatch)->Result<rmpv::ValueRef<'a>,String>{
 use rmpv::ValueRef as R;
 Ok(match patch{
  ExtendedPatch::Replace(value)=>value.as_ref(),
  ExtendedPatch::Map(changes,append)=>{
   let R::Map(entries)=base else{return Err("extended map overlay shape mismatch".into());};
   if changes.iter().any(|(i,_)|*i>=entries.len()){return Err("extended map overlay index out of range".into());}
   let mut result=Vec::with_capacity(entries.len()+append.len());
   for(i,(key,value))in entries.iter().enumerate(){result.push((key.clone(),match changes.iter().find(|(index,_)|*index==i){Some((_,p))=>overlay_extended(value,p)?,None=>value.clone()}));}
   result.extend(append.iter().map(|(k,v)|(k.as_ref(),v.as_ref())));R::Map(result)
  },
  ExtendedPatch::Element(index,change)=>{
   let R::Array(entries)=base else{return Err("extended array overlay shape mismatch".into());};
   if *index>=entries.len(){return Err("extended array overlay index out of range".into());}
   let mut result=entries.clone();result[*index]=overlay_extended(&entries[*index],change)?;R::Array(result)
  },
 })
}
fn patch_extended_data(bytes:&[u8],property:&str,item:Option<&Item>,t:&Target,outfit:usize)->Result<Vec<u8>,String>{
 use rmpv::ValueRef as R;
 let root=if bytes.is_empty(){R::Map(Vec::new())}else{rmpv::decode::read_value_ref(&mut Cursor::new(bytes)).map_err(|e|e.to_string())?};
 let R::Map(entries)=&root else{return Err("模組資料格式錯誤".into());};
 let mut sparse=Vec::new();let mut locations=Vec::new();let mut material_fields=BTreeMap::new();
 for(index,(key,value))in entries.iter().enumerate(){
  let name=match key{R::String(name)=>name.as_str().unwrap_or(""),_=>""};
  if matches!(name,"com.bepis.sideloader.universalautoresolver"|"EC.Core.Sideloader.UniversalAutoResolver"){
   sparse.push((key.to_owned(),value.to_owned()));locations.push(index);
  }else if name.to_ascii_lowercase().contains("materialeditor"){
   let body=match value{R::Array(values)=>values.get(1),v=>Some(v)};
   let Some(R::Map(fields))=body else{continue;};
   let mut selected=Vec::new();let mut indices=Vec::new();
   for(i,(key,value))in fields.iter().enumerate(){
    let name=match key{R::String(name)=>name.as_str().unwrap_or(""),_=>""};
    if (name.ends_with("PropertyList")||matches!(name,"MaterialShaderList"|"MaterialCopyList"))&&matches!(value,R::Binary(_)){
     selected.push((key.to_owned(),value.to_owned()));indices.push(i);
    }
   }
   material_fields.insert(index,indices);sparse.push((key.to_owned(),Value::Map(selected)));locations.push(index);
  }
 }
 let mut edited=Value::Map(sparse);resolver_value(&mut edited,property,item)?;clear_material_conflicts_value(&mut edited,t,outfit)?;
 let Value::Map(edited)=edited else{unreachable!()};let mut changes=Vec::new();let mut append=Vec::new();
 for(i,(key,value))in edited.into_iter().enumerate(){
  let Some(&index)=locations.get(i) else{append.push((key,value));continue;};
  let patch=if let Some(indices)=material_fields.get(&index){
   let Value::Map(fields)=value else{return Err("material overlay shape mismatch".into());};
   let change=ExtendedPatch::Map(indices.iter().copied().zip(fields.into_iter().map(|(_,v)|ExtendedPatch::Replace(v))).collect(),Vec::new());
   if matches!(&entries[index].1,R::Array(_)){ExtendedPatch::Element(1,Box::new(change))}else{change}
  }else{ExtendedPatch::Replace(value)};
  changes.push((index,patch));
 }
 let patch=ExtendedPatch::Map(changes,append);let merged=overlay_extended(&root,&patch)?;
 let mut output=Vec::with_capacity(bytes.len().saturating_add(1024));
 rmpv::encode::write_value_ref(&mut output,&merged).map_err(|e|e.to_string())?;Ok(output)
}
/// Rebuild the block directory, preserving every unrelated block and unknown key.
/// `ChaFileDefine.topPartsDefaultId`: the sub-part a sailor (row 0) or jacket (row 1) top falls back to when the
/// stored one is not in the list (`ChaControl.ChangeClothesTopParts` → `LoadCharaFbxData(..., defaultId)`).
const TOP_PARTS_DEFAULT_ID:[[i32;3];2]=[[0,0,1],[0,1,1]];
/// What the maker writes to `subPartsId` after a NEW top (`CvsClothes.UpdateSelectClothes`: `FuncUpdateClothesTop`
/// settles `nowCoordinate.clothes.subPartsId` in `ChangeClothesTopParts`, then `setClothes.subPartsId[i] =
/// clothes.subPartsId[i]` copies it into `chaFile.coordinate[...]`). A top whose Kind is not 1 (sailor) or 2 (jacket)
/// gets 0 in all three; otherwise a slot whose stored part is in the new kind's list (`found`) keeps it and the others
/// get `topPartsDefaultId`. `None` = leave the slot as it is. Reading a card without changing the top writes nothing:
/// the maker only settles `nowCoordinate` then, never the file (see [`apply_item`]).
fn top_sub_parts_plan(kind:i32,found:[bool;3])->[Option<i32>;3]{
 match kind {
  1|2=>{let row=(kind-1) as usize;std::array::from_fn(|k|if found[k]{None}else{Some(TOP_PARTS_DEFAULT_ID[row][k])})}
  _=>[Some(0);3],
 }
}
/// Write [`top_sub_parts_plan`] into `raw` (already wearing the new top) through [`patch`], so a mod sub-part's resolve
/// row goes with it: a slot set to an original id loses its row, a kept slot keeps it.
fn settle_top_sub_parts(mut raw:Vec<u8>,top:Option<&Item>,outfit:usize,items:&[Item])->Result<Vec<u8>,String>{
 let kind:i32=top.and_then(|i|i.entry.info("Kind").trim().parse().ok()).unwrap_or(0);
 let all=targets();let base=if kind==2{210}else{200};
 let subs:Vec<&Target>=(0..3).map(|k|all.iter().find(|t|t.key==format!("sub{}",base+k))).collect::<Option<_>>().ok_or("找不到上衣子部件欄位")?;
 let owned:Vec<Target>=subs.iter().map(|t|(*t).clone()).collect();
 let selection=current_selection(&raw,outfit,&owned,items)?;
 let found:[bool;3]=std::array::from_fn(|k|selection[&subs[k].key]["item"].is_string());
 for (k,id) in top_sub_parts_plan(kind,found).into_iter().enumerate(){
  let Some(id)=id else{continue};
  let item=if id==0{None}else{Some(items.iter().find(|i|i.entry.category_no==subs[k].category&&i.entry.id==id&&i.guid.is_empty()).ok_or("找不到原作預設的上衣子部件")?)};
  raw=patch(&raw,subs[k],item,outfit)?;
 }
 Ok(raw)
}
/// The appearance `apply` write: the picked item, plus what the maker changes with it. A new top (only when it really
/// changed — the worn top again writes nothing beyond itself, so `verify` stays idempotent) settles `subPartsId`.
fn apply_item(original:&[u8],t:&Target,item:Option<&Item>,outfit:usize,metadata:Option<Vec<u8>>,items:&[Item])->Result<Vec<u8>,String>{
 let top=t.section=="clothes"&&t.path=="parts.0.id";
 let changed=top&&{let sel=current_selection(original,outfit,std::slice::from_ref(t),items)?;sel[&t.key]["item"].as_str()!=item.map(|i|i.key.as_str())};
 let raw=patch_with_metadata(original,t,item,outfit,metadata)?;
 if changed {settle_top_sub_parts(raw,item,outfit,items)} else {Ok(raw)}
}
fn apply_picks(root:&Path,cache:&Path,mut raw:Vec<u8>,outfit:usize,picks:&[(String,String)])->Result<Vec<u8>,String>{
 let items=catalog(root,cache)?;
 for (target,key) in picks{
  let t=extra::targets_for(&blocks_from_card(&raw)?,outfit)?.into_iter().find(|t|t.key==*target).ok_or("找不到外觀種類")?;
  let item=if key.is_empty(){None}else{Some(items.iter().find(|i|i.key==*key&&i.entry.category_no==t.category).ok_or("找不到此外觀素材")?)};
  if item.is_some_and(|i|!i.source.is_empty()&&i.guid.is_empty()){return Err("此模組沒有可辨識的識別碼，無法安全套用素材".into());}
  raw=apply_item(&raw,&t,item,outfit,None,&items)?;
 }
 Ok(raw)
}
/// The working card the reader writes of this one: without the pack an OK card opens from.
#[cfg(test)]
pub(crate) fn live_test_working(card:&[u8],output:&Path)->Result<(),String>{
 fs::write(output,if crate::oklib::png_has_chunk(card,crate::oklib::CARD_CHUNK){crate::oklib::working_card(card)?}else{card.to_vec()}).map_err(|e|e.to_string())
}
/// The card with one eye copied to the other, as the pupil page's button writes it.
#[cfg(test)]
pub(crate) fn live_test_eye_copy(card:&[u8],from:usize)->Result<Vec<u8>,String>{
 let list=[json!({"op":"eye_copy","from":from})];
 let (rows,paths)=ops::expand_with_edits(card,0,&list,&[])?;
 copy_pupil_resolver(card,&properties::patch_properties(&properties::patch_paths(card,0,&paths)?,0,&rows)?,&list)
}
/// The card with a skin or eye overlay of KSOX's (`kind`) laid on, or taken off.
#[cfg(test)]
pub(crate) fn live_test_overlay(card:&[u8],kind:i64,png:Option<&Path>)->Result<Vec<u8>,String>{
 overlays::apply(card,0,&[match png{Some(png)=>json!({"plugin":"KSOX","type":kind,"png":png}),None=>json!({"plugin":"KSOX","type":kind,"clear":true})}])
}
#[cfg(test)]
pub(crate) fn live_test_picks(root:&Path,cache:&Path,card:&[u8],picks:&[(String,String)])->Result<Vec<u8>,String>{
 let mut blocks=blocks_from_card(card)?;if let Some(b)=original_metadata(root,cache,card)?{blocks.insert("KKEx".into(),b);}
 apply_picks(root,cache,write_blocks(card,blocks)?,0,picks)
}
#[cfg(test)]
/// The keys of a category's items: (key, from a mod).
pub(crate) fn live_test_items(root:&Path,cache:&Path,category:i32)->Vec<(String,bool)>{
 catalog(root,cache).unwrap().iter().filter(|i|i.entry.category_no==category&&(i.source.is_empty()||!i.guid.is_empty())).map(|i|(i.key.clone(),!i.source.is_empty())).collect()
}
/// The keys of a category's mod items and their zipmods (0: of all).
#[cfg(test)]
pub(crate) fn live_test_sources(root:&Path,cache:&Path,category:i32)->Vec<(String,String)>{
 catalog(root,cache).unwrap().iter().filter(|i|(category==0||i.entry.category_no==category)&&!i.source.is_empty()&&!i.guid.is_empty()).map(|i|(i.key.clone(),i.source.clone())).collect()
}
fn reset_replacement_accessory(root:&Path,raw:Vec<u8>,t:&Target,item:&Item,outfit:usize,reset_parent:bool,reset_color:bool)->Result<Vec<u8>,String>{
 let slot=t.path.split('.').nth(1).and_then(|s|s.parse::<usize>().ok()).ok_or("配件欄位缺少索引")?;
 let colors=if reset_color{
  Some(model_flags::accessory_colors(root,item).ok_or("找不到新配件的原生默认颜色")?)
 }else{None};
 let mut edits=Vec::new();
 if reset_parent{edits.push((format!("accessory.parts.{slot}.parentKey"),json!("")));}
 if let Some(colors)=colors{for(i,color)in colors.iter().enumerate(){edits.push((format!("accessory.parts.{slot}.color.{i}"),json!(color)));}}
 if slot<20{return properties::patch_paths(&raw,outfit,&edits);}

 let mut blocks=blocks_from_card(&raw)?;
 let mut attrs=Vec::new();
 if reset_parent{attrs.push(("parentKey".to_string(),"".to_string()));}
 if let Some(colors)=colors{for(i,color)in colors.iter().enumerate(){for(channel,n)in ["r","g","b","a"].into_iter().zip(color){attrs.push((format!("color{i}{channel}"),n.to_string()));}}}
 let kkex=extra::set(blocks.get("KKEx").ok_or("缺少額外飾品資料")?,slot,outfit,&attrs)?;
 blocks.insert("KKEx".into(),kkex);
 let result=write_blocks(&raw,blocks)?;
 let prefix=format!("accessory.parts.{slot}.");
 if list_paths(&result,outfit)?.iter().any(|(key,_)|key.starts_with(&prefix)){
  properties::patch_paths(&result,outfit,&edits)
 }else{Ok(result)}
}
/// `ChaAccessoryDefine.CheckPartsOfHead`: the parents 1..14 of `AccessoryParentKey` (a_n_hair_pony .. a_n_mouth) are
/// on the head.
fn parts_of_head(parent:&str)->bool{
 matches!(parent,"a_n_hair_pony"|"a_n_hair_twin_L"|"a_n_hair_twin_R"|"a_n_hair_pin"|"a_n_hair_pin_R"|"a_n_headtop"|
  "a_n_headflont"|"a_n_head"|"a_n_headside"|"a_n_earrings_L"|"a_n_earrings_R"|"a_n_megane"|"a_n_nose"|"a_n_mouth")
}
/// What the maker writes into the slot once a new accessory is on: `ChaControl.ChangeAccessory` (kks_decomp
/// ChaControl.cs 7027) takes the list's `Parent` when the slot's `parentKey` is empty, and `ChangeAccessoryParent`
/// (2407–2408) writes that parent and `partsOfHead` back into the coordinate. Without this a slot that was empty (or
/// whose parent was reset by "keep parent" off, or by HideHair) is saved with `parentKey=""`: the reader drew it on
/// the list's bone, the card said nothing (2026-12-21, B4). A slot that already has a parent keeps it -- that is the
/// maker's "keep parent" -- and only its `partsOfHead` is brought in line. A list `Parent` of "0" means the item has
/// no bone (ChangeAccessoryParent returns early, 2394), so nothing is written for it either.
fn settle_accessory_parent(raw:Vec<u8>,t:&Target,item:&Item,outfit:usize)->Result<Vec<u8>,String>{
 let slot=t.path.split('.').nth(1).and_then(|s|s.parse::<usize>().ok()).ok_or("配件欄位缺少索引")?;
 let listed=item.entry.parent.trim();
 if slot<20{
  let paths=properties::list_paths(&raw,outfit)?;
  let field=|name:&str|paths.iter().find(|(k,_)|*k==format!("accessory.parts.{slot}.{name}")).map(|(_,v)|v.trim_matches('"').to_string());
  let Some(now)=field("parentKey") else{return Ok(raw)};
  let parent=if now.is_empty(){if listed.is_empty()||listed=="0"{return Ok(raw);}listed.to_string()}else{now.clone()};
  let mut edits:Vec<(String,J)>=Vec::new();
  if parent!=now{edits.push((format!("accessory.parts.{slot}.parentKey"),json!(parent)));}
  if field("partsOfHead").is_some(){edits.push((format!("accessory.parts.{slot}.partsOfHead"),json!(parts_of_head(&parent))));}
  return if edits.is_empty(){Ok(raw)}else{properties::patch_paths(&raw,outfit,&edits)};
 }
 let mut blocks=blocks_from_card(&raw)?;
 let Some(now)=extra::worn(&blocks,outfit)?.into_iter().find(|(i,_,_)|*i==slot).map(|(_,_,p)|p) else{return Ok(raw)};
 let parent=if now.is_empty(){if listed.is_empty()||listed=="0"{return Ok(raw);}listed.to_string()}else{now.clone()};
 let mut attrs=vec![("partsOfHead".to_string(),if parts_of_head(&parent){"true"}else{"false"}.to_string())];
 if parent!=now{attrs.push(("parentKey".to_string(),parent));}
 let kkex=extra::set(blocks.get("KKEx").ok_or("缺少額外飾品資料")?,slot,outfit,&attrs)?;
 blocks.insert("KKEx".into(),kkex);
 write_blocks(&raw,blocks)
}
fn patch(original:&[u8],t:&Target,item:Option<&Item>,outfit:usize)->Result<Vec<u8>,String>{
 patch_with_metadata(original,t,item,outfit,None)
}
fn patch_with_metadata(original:&[u8],t:&Target,item:Option<&Item>,outfit:usize,metadata:Option<Vec<u8>>)->Result<Vec<u8>,String>{
 if t.block=="Preset" {
  let item=item.ok_or("请选择位置预设")?;
  if let Some(slot)=t.path.strip_prefix("paintLayoutId.").filter(|_|t.section=="body") {
   if current_selection(original,outfit,std::slice::from_ref(t),std::slice::from_ref(item))?
    .get(&t.key).and_then(|entry|entry["item"].as_str())==Some(item.key.as_str()) {
    return Ok(original.to_vec());
   }
   let pose=crate::body_paint::default_rates(&item.entry).ok_or("身体彩绘位置预设缺少有效的坐标范围")?;
   let mut blocks=blocks_from_card(original)?;
   let extended=metadata.as_deref().or_else(||blocks.get("KKEx").map(Vec::as_slice)).unwrap_or_default();
   if !extended.is_empty() || !item.guid.is_empty() {
    let patched=patch_extended_data(extended,&t.property,Some(item),t,outfit)?;
    blocks.insert("KKEx".into(),patched);
   }
   let base=write_blocks(original,blocks)?;
   return properties::patch_paths(&base,outfit,&[(format!("body.paintLayoutId.{slot}"),json!(item.entry.id)),
    (format!("body.paintLayout.{slot}"),json!(pose))]);
  }
  let number=|column|item.entry.info(column).trim().parse::<f64>().ok().filter(|v|(*v as f32).is_finite())
    .ok_or_else(||format!("位置预设缺少有效的 {column} 数值"));
  let rotation=if t.key=="mole_layout"{0.0}else{number("Rot")?};
  let pose=[number("PosX")?,number("PosY")?,rotation,number("Scale")?];
  let base=if let Some(metadata)=metadata {
   let mut blocks=blocks_from_card(original)?;
   blocks.insert("KKEx".into(),metadata);
   Some(write_blocks(original,blocks)?)
  } else {None};
  let path=format!("{}.{}",t.section,t.path);
  return properties::patch_paths(base.as_deref().unwrap_or(original),outfit,&[(path,json!(pose))]);
 }
 use std::borrow::Cow;
 let (iend,snapshot)=crate::portable::png_snapshot(original)?;let mut png=original[..iend+12].to_vec();
 if let Some(span)=snapshot {png.drain(span.start-8..span.end+4);}
 let extra=&original[iend+12..];let mut cur=Cursor::new(extra);crate::card::read_i32_le(&mut cur)?;crate::card::read_dotnet_string(&mut cur)?;crate::card::read_dotnet_string(&mut cur)?;
 let n=crate::card::read_i32_le(&mut cur)?;if n<0{return Err("臉部預覽長度錯誤".into());}cur.set_position(cur.position()+n as u64);
 let prefix=cur.position() as usize;let n=crate::card::read_i32_le(&mut cur)?;if n<0{return Err("區塊表長度錯誤".into());}let start=cur.position() as usize;let mut table=decode(extra.get(start..start+n as usize).ok_or("區塊表截斷")?)?;
 cur.set_position((start+n as usize) as u64);crate::card::read_i64_le(&mut cur)?;let base=cur.position() as usize;
 let mut blocks:BTreeMap<String,Cow<'_,[u8]>>=BTreeMap::new();for (name,pos,len) in crate::card::lst_blocks(&table){if pos<0||len<0{return Err("區塊位置錯誤".into());}blocks.insert(name,Cow::Borrowed(extra.get(base+pos as usize..base+pos as usize+len as usize).ok_or("區塊截斷")?));}
 if let Some(metadata)=metadata{blocks.insert("KKEx".into(),Cow::Owned(metadata));}
 let mut effective=t.clone();
 if t.path.starts_with("baseMakeup.") {if let Some(raw)=blocks.get("Coordinate") {let value=decode(raw)?;let slot=match &value{Value::Array(a)=>a.get(outfit),v=>Some(v)};if let Some(Value::Binary(b))=slot{let mut pos=0;for _ in 0..2{let n=u32::from_le_bytes(b.get(pos..pos+4).ok_or("服裝資料截斷")?.try_into().unwrap()) as usize;pos+=4+n;}if b.get(pos).copied().unwrap_or(0)!=0{effective.block="Coordinate".into();effective.section="makeup".into();effective.path=t.path.trim_start_matches("baseMakeup.").into();}}}}
 let t=&effective;
 let id=item.map(|i|i.entry.id).unwrap_or(0);let raw=blocks.get(&t.block).ok_or("角色缺少外觀資料")?;
 let changed=if t.section=="accessory_extra"{extra::patch(raw,t,item,outfit)?}else if t.block=="Custom"{custom(raw,t,id)?}else{coordinate(raw,t,id,outfit,item.is_none(),item.is_some_and(|i|i.entry.info("HideHair").trim()=="1"))?};blocks.insert(t.block.clone(),Cow::Owned(changed));
 let property=if t.block=="Custom"{t.property.clone()}else{format!("outfit{outfit}.{}",t.property)};
 let kkex=patch_extended_data(blocks.get("KKEx").map(|b|b.as_ref()).unwrap_or(&[]),&property,item,t,outfit)?;blocks.insert("KKEx".into(),Cow::Owned(kkex));
 let original_rows=at(&mut table,"lstInfo")?.as_array().ok_or("區塊表格式錯誤")?.clone();
 let mut rows=Vec::new();let mut payload_len=0usize;
 for (name,bytes) in &blocks {let mut row=original_rows.iter().find(|v|v.as_map().is_some_and(|m|m.iter().any(|(k,v)|k.as_str()==Some("name")&&v.as_str()==Some(name)))).cloned().unwrap_or_else(||Value::Map(vec![("name".into(),name.clone().into()),("version".into(),"3".into())]));set(&mut row,"pos",(payload_len as i64).into())?;set(&mut row,"size",(bytes.len() as i64).into())?;rows.push(row);payload_len=payload_len.checked_add(bytes.len()).ok_or("區塊大小溢出")?;}
 set(&mut table,"lstInfo",Value::Array(rows))?;let header=encode(&table)?;
 png.reserve(prefix+header.len()+12+payload_len);
 png.extend(&extra[..prefix]);png.extend((header.len() as i32).to_le_bytes());png.extend(header);png.extend((payload_len as i64).to_le_bytes());for(_,bytes)in blocks{png.extend(bytes.as_ref());}Ok(png)
}
fn text<'a>(r:&'a J,key:&str)->Result<&'a str,String>{r[key].as_str().ok_or_else(||format!("缺少請求欄位：{key}"))}
pub(crate) fn write_blocks(original:&[u8],blocks:BTreeMap<String,Vec<u8>>)->Result<Vec<u8>,String>{
 let (iend,snapshot)=crate::portable::png_snapshot(original)?;let mut png=original[..iend+12].to_vec();if let Some(span)=snapshot{png.drain(span.start-8..span.end+4);}
 let extra=&original[iend+12..];let mut c=Cursor::new(extra);crate::card::read_i32_le(&mut c)?;crate::card::read_dotnet_string(&mut c)?;crate::card::read_dotnet_string(&mut c)?;let n=crate::card::read_i32_le(&mut c)?;if n<0{return Err("預覽長度錯誤".into());}c.set_position(c.position()+n as u64);let prefix=c.position() as usize;let n=crate::card::read_i32_le(&mut c)?;if n<0{return Err("區塊表長度錯誤".into());}let start=c.position() as usize;let mut table=decode(extra.get(start..start+n as usize).ok_or("區塊表截斷")?)?;
 let original_rows=at(&mut table,"lstInfo")?.as_array().ok_or("區塊表格式錯誤")?.clone();let mut rows=Vec::new();let mut payload=Vec::new();
 for(name,bytes)in blocks{let mut row=original_rows.iter().find(|v|v.as_map().is_some_and(|m|m.iter().any(|(k,v)|k.as_str()==Some("name")&&v.as_str()==Some(&name)))).cloned().unwrap_or_else(||Value::Map(vec![("name".into(),name.clone().into()),("version".into(),"3".into())]));set(&mut row,"pos",(payload.len() as i64).into())?;set(&mut row,"size",(bytes.len() as i64).into())?;rows.push(row);payload.extend(bytes);}
 set(&mut table,"lstInfo",Value::Array(rows))?;let header=encode(&table)?;png.extend(&extra[..prefix]);png.extend((header.len() as i32).to_le_bytes());png.extend(header);png.extend((payload.len() as i64).to_le_bytes());png.extend(payload);Ok(png)
}
fn export_edited(root:&Path,r:&J,raw:&[u8],output:&Path)->Result<J,String>{
   // Legacy extraction still temporarily selects process-wide renderer
   // options. All appearance checkpoint/request exports share this guard;
   // independent contexts must never restore one another's environment.
   static EXPORT_LOCK:std::sync::Mutex<()>=std::sync::Mutex::new(());
   let _export=EXPORT_LOCK.lock().map_err(|_|"appearance export lock poisoned".to_string())?;
   // `raw_card`: write the patched card exactly as it is -- strip nothing, build no preview snapshot. OK Studio's
   // work card for a character with appearance edits (Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md §E.1a): the scene
   // keeps pointing at the person's own card and carries the edits as ops, and the build applies them to a throwaway
   // card it opens instead. The branch below is the reader's SAVE path, which strips the OK chunks so the card can be
   // made again (`ok_okcard_make`) -- measured 2026-12-08 on C001 with one accessory parent edit: stripping and
   // remaking costs 16.2 s, grows the card 51.8 -> 71.3 MB, breaks the size rule (137.7%) and **drops the two
   // accessories whose zipmods this machine lacks**, because the pack it threw away was what carried them. Writing
   // the patched bytes as they are costs 0.30 s and loses nothing: the patch keeps every PNG chunk before IEND
   // (only a legacy `okPv` snapshot is dropped), so an OK card stays one -- pack, tree answers and `okId` included.
   // Its recorded session digest (`okLb`) goes stale by construction, and nothing on the open path reads it (only
   // `--oklib okcard-check` and a test do), so a work card must never be saved as the person's card.
   // A working card an edit already stripped (the branch below) holds no preview snapshot to keep right, and gets none: it is
   // written as it came. Building one cost 15 s an edit (2026-12-22, C050), and the card then opened from finished
   // textures, which no slider can move live (live_face.rs, live_body.rs).
   let stripped=crate::oklib::configured_library().is_some()
       &&!crate::oklib::png_has_chunk(raw,crate::oklib::CARD_CHUNK)&&!crate::oklib::png_has_chunk(raw,b"okPv");
   if r["raw_card"]==true||stripped {
       fs::write(output,raw).map_err(|e|e.to_string())?;
       return Ok(json!({"valid":true,"output":output,"raw_card":true,"bytes":raw.len(),
           "ok_card":crate::oklib::png_has_chunk(raw,crate::oklib::CARD_CHUNK)}));
   }
   // An OK card is edited as the original card data it carries: the preview opens it from the OK base library plus the
   // installation's zipmods (no legacy okPv snapshot is built), and saving makes it an OK card again (ok_okcard_make).
   if crate::oklib::png_has_chunk(raw,crate::oklib::CARD_CHUNK)&&crate::oklib::configured_library().is_some(){
       fs::write(output,crate::oklib::working_card(raw)?).map_err(|e|e.to_string())?;
       return Ok(json!({"valid":true,"output":output,"ok_card_source":true}));
   }
   let started=std::time::Instant::now();
   let input=output.with_extension("source.png");let mut f=fs::OpenOptions::new().create_new(true).write(true).open(&input).map_err(|e|e.to_string())?;use std::io::Write;f.write_all(&raw).map_err(|e|e.to_string())?;drop(f);
   let source_written=started.elapsed().as_secs_f64()*1000.;
   struct Restore(Vec<(&'static str,Option<std::ffi::OsString>)>);impl Drop for Restore{fn drop(&mut self){for(k,v)in &self.0{if let Some(v)=v{std::env::set_var(k,v)}else{std::env::remove_var(k)}}}}
   let _restore=Restore(["OK_GPU_SKIN","OK_SKELMESH","OK_NOPOSE","OK_UE_ANIM","OK_HEAD_GPUSKIN"].into_iter().map(|k|(k,std::env::var_os(k))).collect());
   let _clothes=crate::unity::request_clothes_states([0;9]);
   // Only an original card needs the split shared pack (Content/IndependentResources/v1): an OK card returned above,
   // from its own okLc plus the base library. A package does not carry v1 (4.8 GB, and no OK card wants it), so the
   // reader leaves the field out there -- say which card and what is missing instead of failing on a path that is
   // not there (measured 2026-11-28: an OK card edits and saves fine with no v1 anywhere).
   let resources=match r["resources"].as_str().filter(|p|!p.is_empty()){
       Some(p) if Path::new(p).is_dir()=>Path::new(p),
       Some(p)=>return Err(crate::tr::m("needs_split_pack_missing",&[("path",p)])),
       None=>return Err(crate::tr::t("needs_split_pack")),
   };
   // Scope follows the data registry, not the visible target's naming prefix.
   // Patterns, emblems and sailor/jacket subparts are Coordinate edits too.
   let coordinate_only=r["action"]=="accessory_slot_add" || (r["action"]=="apply" &&
       r["target"].as_str().is_some_and(|key|key.starts_with("accessory")||
           targets().iter().any(|t|t.key==key&&t.block=="Coordinate")));
   let unchanged=if r["action"]=="accessory_slot_add"{crate::portable::reuse_card_snapshot(raw,Path::new(text(&r,"card")?),output)?}else{None};
   let single_slot=if r["action"]=="apply"{r["target"].as_str().and_then(|t|t.strip_prefix("accessory"))
       .and_then(|t|t.split('_').next()).and_then(|t|t.parse::<usize>().ok())}else{None};
   let delta=if unchanged.is_none(){if let Some(slot)=single_slot{
       crate::portable::shared_edited_accessory(root,&input,Path::new(text(&r,"card")?),resources,output,r["outfit"].as_u64().unwrap_or(0) as usize,slot)?
   }else{None}}else{None};
   let head_texture=if unchanged.is_none()&&delta.is_none()&&r["head_categories"].is_array(){
       let categories=r["head_categories"].as_array().unwrap().iter().map(|v|v.as_i64().and_then(|c|i32::try_from(c).ok()).ok_or("invalid head checkpoint category")).collect::<Result<Vec<_>,_>>()?;
       crate::portable::shared_edited_head_textures(root,&input,Path::new(text(&r,"card")?),resources,output,&categories)?
   }else if unchanged.is_none()&&delta.is_none()&&r["action"]=="apply"{
       targets().into_iter().find(|t|Some(t.key.as_str())==r["target"].as_str()).map(|t|
           crate::portable::shared_edited_head_texture(root,&input,Path::new(text(&r,"card")?),resources,output,t.category)).transpose()?.flatten()
   }else{None};
   let reused=if unchanged.is_some(){unchanged}else if delta.is_some(){delta}else if head_texture.is_some(){head_texture}else if coordinate_only {crate::portable::shared_edited_outfit(root,&input,Path::new(text(&r,"card")?),resources,output,r["outfit"].as_u64().unwrap_or(0) as usize)?}else{None};
   let built=match reused{Some(b)=>b,None=>crate::portable::shared(root,&input,resources,output)?};
   let preview_built=started.elapsed().as_secs_f64()*1000.;
   // shared exports lean metadata; retain the full edited original card payload.
   let portable=crate::gamefs::read(output).map_err(|e|e.to_string())?;let (end,_)=crate::portable::png_snapshot(&portable)?;
   let (source_end,_)=crate::portable::png_snapshot(&raw)?;
   let mut complete=portable[..end+12].to_vec();complete.extend(&raw[source_end+12..]);
   // The rebuilt preview PNG does not carry the source's chunks: keep its per-component physics (okPh).
   if crate::oklib::png_chunk(raw,crate::okphysics::CHUNK).is_some(){complete=crate::okphysics::write_card(&complete,&crate::okphysics::CardPhysics::read_card(raw))?;}
   // ... and the HairDeck hair she keeps (okHk).
   if let Some(p)=crate::portable::hairdeck::card_payload(raw){complete=crate::cardbake::with_chunk(&complete,crate::portable::hairdeck::CHUNK,p)?;}
   let source_hash=hash(&raw);let apng_hash=hash(&complete);
   fs::write(output,complete).map_err(|e|e.to_string())?;
   let card_written=started.elapsed().as_secs_f64()*1000.;
   let receipt=json!({"source":input,"source_sha256":source_hash,"apng_sha256":apng_hash,
       "source_embedded":true,"game_root":root,"outfit_count":built["outfit_count"],
       "outfits_rebuilt":built.get("outfits_rebuilt").cloned().unwrap_or_else(||built["outfit_count"].clone()),
       "unchanged_outfits_reused":built.get("unchanged_outfits_reused").cloned().unwrap_or(json!(0)),
       "single_slot":built.get("single_slot"),"parts_rebuilt":built.get("parts_rebuilt"),"parts_reused":built.get("parts_reused"),
       "single_slot_timings_ms":built.get("single_slot_timings_ms"),
       "head_texture_outfits_updated":built.get("head_texture_outfits_updated"),
       "head_texture_parts_updated":built.get("head_texture_parts_updated"),
       "geometry_rebuilt":built.get("geometry_rebuilt"),
       "timings_ms":{"source_write":source_written,"preview_build":preview_built-source_written,
           "metadata_hash_write":card_written-preview_built,"through_card_write":card_written}});
   fs::write(output.with_extension("verified.json"),serde_json::to_vec_pretty(&receipt).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
 Ok(json!({"valid":true,"output":output}))
}
pub fn request(root:&Path,path:&Path)->Result<J,String>{
 let r:J=serde_json::from_slice(&crate::gamefs::read(path).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
 if text(&r,"action")?=="maker_preview_catalog" { return maker_preview::kept_catalog(root,&r); }
 if text(&r,"action")?=="maker_voice_sample" { return maker_preview::voice_sample(root,path,&r); }
 if text(&r,"action")?=="maker_character_load" { return character_load::request(root,&r); }
 // **`in_place` 的白名单，由码强制。**
 //
 // `in_place` **跳过预览重建**。对挂点是对的（**挂点不改任何部件** ⇒ 没有东西需要重建），
 // **而对任何会改变外观的编辑就是错的**：那张卡会留着一张**与内容不符的预览**，
 // 症状是「**卡看起来没变、打开才发现变了**」—— 半年後才咬人的那一种。
 //
 // ⇒ **一个「跳过重建」的捷径，正确性取决于呼叫端的种类 ⇒ 那个条件必须由码强制，不能靠记得。**
 // 放在这里（而不是那个分支里）是因为：**任何**带 `in_place` 的请求都会经过这里。
 if r["in_place"].as_bool()==Some(true){
  const SKIPS_REBUILD_SAFELY:&[&str]=&["accessory_bone_parent"]; // 只改 parentKey 与 okAp，不动部件
  let action=text(&r,"action")?;
  if !SKIPS_REBUILD_SAFELY.contains(&action){
   return Err(format!("`{action}` 会改变外观，不能用 `in_place` 跳过预览重建 —— 那会留下一张与内容不符的预览。可以这样用的只有：{SKIPS_REBUILD_SAFELY:?}"));
  }
 }
 // The street's clinics and salon: a copy of her card with someone else's face shape and/or dyed hair (properties::restyle).
 // No game root or cache: the card alone. Request: card, output, donor (a card path, optional), hair_rgb ("#rrggbb", optional),
 // dress ([{outfit, part, id, color}], the shops' clothes, or [{outfit, accessory, id, parent, colors}], their accessories,
 // properties::dress; outfit -1 is `outfit`, the one she goes out in).
 // Whether the salon can dye this card's hair (hair_dye.rs). Request: card.
 if text(&r,"action")?=="hair_dyeable"{
  let card=Path::new(text(&r,"card")?);let session=crate::session::open(&crate::oklib::root_for_card(root,Some(card)),Some(card),0)?;
  return Ok(json!({"valid":true,"dyeable":crate::hair_dye::dyeable(&session)}));
 }
 if text(&r,"action")?=="restyle"{
  let card=crate::gamefs::read(text(&r,"card")?).map_err(|e|e.to_string())?;
  let donor=match r["donor"].as_str().filter(|d|!d.is_empty()){Some(d)=>Some(crate::gamefs::read(d).map_err(|e|e.to_string())?),None=>None};
  let hex=|h:&str|->Result<[f32;3],String>{let h=h.trim_start_matches('#');if h.len()!=6||!h.is_ascii(){return Err("顏色格式錯誤".into());}
   let c=|i:usize|u8::from_str_radix(&h[i..i+2],16).map(|v|v as f32/255.0).map_err(|_|"顏色格式錯誤".to_string());Ok([c(0)?,c(2)?,c(4)?])};
  let rgb=match r["hair_rgb"].as_str().filter(|h|!h.is_empty()){Some(h)=>Some(hex(h)?),None=>None};
  let mut out=properties::restyle(&card,donor.as_deref(),rgb)?;
  if let Some(list)=r["dress"].as_array(){let worn=r["outfit"].as_u64().unwrap_or(0) as usize;let (mut pieces,mut accessories)=(Vec::new(),Vec::new());
   for p in list {let outfit=p["outfit"].as_i64().filter(|o|*o>=0).map_or(worn,|o|o as usize);
    // An accessory: {outfit, accessory (its category 121..130), id, parent, colors ([[r,g,b,a]...], optional)}.
    if let Some(category)=p["accessory"].as_i64(){
     let colors=p["colors"].as_array().map(|l|l.iter().map(|c|{let v:Vec<f32>=c.as_array().map(|a|a.iter().filter_map(|x|x.as_f64()).map(|x|x as f32).collect()).unwrap_or_default();
      if v.len()!=4{Err("配件顏色要四個數".to_string())}else{Ok([v[0],v[1],v[2],v[3]])}}).collect::<Result<Vec<_>,_>>()).transpose()?.unwrap_or_default();
     accessories.push(properties::Accessory{outfit,category:category as i32,id:p["id"].as_i64().ok_or("缺少配件編號")? as i32,parent:p["parent"].as_str().ok_or("缺少配件掛點")?.to_string(),colors});continue;}
    let color=match p["color"].as_str().filter(|c|!c.is_empty()){Some(c)=>Some(hex(c)?),None=>None};
    pieces.push((outfit,p["part"].as_u64().ok_or("缺少服裝部位")? as usize,p["id"].as_i64().ok_or("缺少服裝編號")? as i32,color));}
   out=properties::dress(&out,&pieces,&accessories)?;}
  let output=Path::new(text(&r,"output")?);if let Some(dir)=output.parent(){std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;}
  std::fs::write(output,&out).map_err(|e|e.to_string())?;
  return Ok(json!({"valid":true,"output":output.to_string_lossy(),"bytes":out.len()}));
 }
 // The eye pages' Material Editor overlay textures. They are addressed by material and property,
 // not by a catalogue id, so they take neither the catalogue nor a target (appearance/eye_overlay.rs).
 if text(&r,"action")?=="eye_overlays"{return eye_overlay::list(root,&r);}
 if text(&r,"action")?=="eye_overlay_set"{return eye_overlay::apply(root,&r);}
 if matches!(r["action"].as_str(),Some("material_ui"|"material_ui_apply"|"material_ui_copy"|"material_ui_plain")){
  let card=Path::new(text(&r,"card")?);
  let outfit=r["outfit"].as_u64().unwrap_or(0) as usize;
  let bytes=crate::gamefs::read(card).map_err(|e|e.to_string())?;
  let mut blocks=blocks_from_card(&bytes)?;
  if let Some(metadata)=original_metadata(root,Path::new(text(&r,"cache")?),&bytes)?{blocks.insert("KKEx".into(),metadata);}
  if r["action"]=="material_ui_plain"{
   // Opened once, for her looks, and thrown away: of an OK card only the original's data it carries, as the working card of an edit has.
   let output=Path::new(text(&r,"output")?);
   let Some(card)=material_ui::plain(&bytes,blocks)? else{return Ok(json!({"valid":true,"nothing":true}));};
   fs::write(output,crate::oklib::strip_ok_chunks(&card)?).map_err(|e|e.to_string())?;
   return Ok(json!({"valid":true,"output":output}));
  }
  if r["action"]=="material_ui"{return material_ui::catalog(root,card,outfit,&blocks);}
  if r["action"]=="material_ui_copy"{return material_ops::copy_snapshot(&blocks,outfit,&r["material"]);}
  let (patch,refused)=material_ui::apply_all(&bytes,blocks,outfit,&r)?;
  let output=Path::new(text(&r,"output")?);
  if output.ok_exists(){return Err("材质输出已存在".into());}
  let mut written=export_edited(root,&r,&patch,output)?;
  if let Some(why)=refused{written["refused"]=json!(why);}
  return Ok(written);
 }
 if text(&r,"action")?=="reset_face_preset"{
  let original=crate::gamefs::read(text(&r,"card")?).map_err(|e|e.to_string())?;
  let output=Path::new(text(&r,"output")?);
  if output.ok_exists(){return Err("Appearance output already exists".into());}
  let metadata=original_metadata(root,Path::new(text(&r,"cache")?),&original)?;
  let raw=apply_face_preset(root,&original,metadata)?;
  return export_edited(root,&r,&raw,output);
 }
 // MaterialEditor 的贴图：PNG 不是属性值，所以不走 `properties` 的键／值清单，自己一个动作。
 // 身分是那一列的 5 个栏位，不是列号 —— 列的顺序是每张卡自己的事（和外挂栏位改成身分式键同一个理由）。
 if matches!(text(&r,"action")?,"textures"|"textures_apply"){
  let original=crate::gamefs::read(text(&r,"card")?).map_err(|e|e.to_string())?;let outfit=r["outfit"].as_u64().unwrap_or(0) as usize;
  let cache=Path::new(text(&r,"cache")?);let metadata=original_metadata(root,cache,&original)?;
  let mut blocks=blocks_from_card(&original)?;if let Some(metadata)=metadata{blocks.insert("KKEx".into(),metadata);}
  let original=write_blocks(&original,blocks)?;
  if text(&r,"action")?=="textures"{return Ok(json!({"valid":true,"textures":textures::list(&original,outfit)?}));}
  let output=Path::new(text(&r,"output")?);if output.ok_exists(){return Err("外觀輸出已存在".into());}
  let raw=textures::apply(&original,outfit,r["changes"].as_array().ok_or("缺少修改清单")?)?;
  return export_edited(root,&r,&raw,output);
 }
 // 把一个材质的 ME 编辑整组贴到另一个材质上（痛点 #3）。身分是材质的 4 栏位，不是列号。
 // 语意、以及「为什么非得是就地 upsert 而不是附加一列」写在 `material_ops.rs` 的 `paste` 上。
 // **挂到另一个饰品的骨（`okAp`）**：`parentKey` 写最近的合法祖先、复合键进 `okAp`。
 // 这是那个格式的**第一个生产者** —— 在这之前 `acc_parents` 永远是空的、循序段从来没跑过。
 if text(&r,"action")?=="accessory_bone_parent"{
  let original=crate::gamefs::read(text(&r,"card")?).map_err(|e|e.to_string())?;let outfit=r["outfit"].as_u64().unwrap_or(0) as usize;
  let output=Path::new(text(&r,"output")?);if output.ok_exists(){return Err("外觀輸出已存在".into());}
  let raw=acc_parent::apply(&original,outfit,&r)?;
  // `in_place`：**不重建预览、直接写卡**。OK 卡要的就是这条 —— 它自己带着资源（`okLc`），
  // 重建会把它当原作卡、要遊戲的 abdata，产出的又是引用 `v1` 的 portable 卡。
  // 而挂点这件事**不改任何部件**（只改 `parentKey` 与 `okAp`）⇒ 没有东西需要重建。
  if r["in_place"].as_bool()==Some(true){
   std::fs::write(output,&raw).map_err(|e|e.to_string())?;
   return Ok(json!({"valid":true,"card":text(&r,"output")?,"in_place":true,"bytes":raw.len()}));
  }
  return export_edited(root,&r,&raw,output);
 }
 if text(&r,"action")?=="material_paste"{
  let original=crate::gamefs::read(text(&r,"card")?).map_err(|e|e.to_string())?;let outfit=r["outfit"].as_u64().unwrap_or(0) as usize;
  let cache=Path::new(text(&r,"cache")?);let metadata=original_metadata(root,cache,&original)?;
  let mut blocks=blocks_from_card(&original)?;if let Some(metadata)=metadata{blocks.insert("KKEx".into(),metadata);}
  let original=write_blocks(&original,blocks)?;
  let output=Path::new(text(&r,"output")?);if output.ok_exists(){return Err("外觀輸出已存在".into());}
  let raw=material_ops::apply(&original,outfit,&r)?;
  return export_edited(root,&r,&raw,output);
 }
 // KoiSkinOverlayX／KoiClothesOverlayX 的覆盖图：和 MaterialEditor 贴图同一个形状（读一支、写一支），身分是
 // （外挂, 服装号, 覆盖种类／物件名），不是列号。语意与体积见 `overlays.rs`。
 if matches!(text(&r,"action")?,"overlays"|"overlays_apply"|"ksox_export"){
  let original=crate::gamefs::read(text(&r,"card")?).map_err(|e|e.to_string())?;let outfit=r["outfit"].as_u64().unwrap_or(0) as usize;
  let cache=Path::new(text(&r,"cache")?);let metadata=original_metadata(root,cache,&original)?;
  let mut blocks=blocks_from_card(&original)?;if let Some(metadata)=metadata{blocks.insert("KKEx".into(),metadata);}
  let original=write_blocks(&original,blocks)?;
  if r["action"]=="ksox_export"{
   return overlays::export_ksox(&original,outfit,r["type"].as_i64().ok_or("缺少覆盖种类 type")?,Path::new(text(&r,"export")?));
  }
  if text(&r,"action")?=="overlays"{let mut out=overlays::list(&original,outfit)?;out["valid"]=json!(true);return Ok(out);}
  let output=Path::new(text(&r,"output")?);if output.ok_exists(){return Err("外觀輸出已存在".into());}
  let raw=overlays::apply(&original,outfit,r["changes"].as_array().ok_or("缺少修改清单")?)?;
  return export_edited(root,&r,&raw,output);
 }
 if matches!(text(&r,"action")?,"properties"|"properties_apply"|"accessory_slot_add"|"coordinate_add"|"coordinate_copy"){
  let original=crate::gamefs::read(text(&r,"card")?).map_err(|e|e.to_string())?;let outfit=r["outfit"].as_u64().unwrap_or(0) as usize;
  let accessory_additions=r["maker_ui"]=="kks"&&crate::card::card_marker(&original).as_deref()==Some("【KoiKatuCharaSun】")
   && maker_preview::accessory_additions_installed(root);
  let cache=Path::new(text(&r,"cache")?);let metadata=original_metadata(root,cache,&original)?;let mut blocks=blocks_from_card(&original)?;if let Some(metadata)=metadata{blocks.insert("KKEx".into(),metadata);}
  if text(&r,"action")?=="accessory_slot_add"{extra::append(&mut blocks,outfit)?;}
  let original=write_blocks(&original,blocks)?;
  if text(&r,"action")?=="properties"{let parents:J=serde_json::from_str(include_str!("../data/editor_accessory_parents.json")).map_err(|e|e.to_string())?;
   // `unknown_plugin_sections`: KKEx sections this build does not know. They are not walked (we do not know their
   // shape), but they are named, because a section that disappears without a word goes unnoticed for months — that
   // is exactly how KoiSkinOverlayX's `KSOX` stayed unreachable (2026-11-19).
   let (mut props,unknown)=properties::catalog_properties_with_unknown(&original,outfit)?;
   if accessory_additions {properties::maker_additions_ranges(&mut props);}
   if r["maker_defaults"]==true{properties::annotate_maker_defaults(root,&original,outfit,&mut props);}
   // The worn models' switches (colour layers, options, sleeves, emblems): a failure leaves the rows unmarked.
   let model=model_flags::annotate(root,cache,&original,outfit,&mut props).unwrap_or_else(|e|json!({"error":e}));
   mark_unknown_parents(&mut props,&parents);
   // `outfits`: how many wardrobe slots the card has. The panel needs it to offer "copy this slot from outfit k"
   // (and a future "add an outfit" button): the number is the card's, not a constant -- `coordinate_ops` says why.
   let outfits=coordinate_ops::count(&original)?;
   return Ok(json!({"valid":true,"properties":props,"parents":parents,"model":model,"outfits":outfits,"unknown_plugin_sections":unknown,"accessory_additions":accessory_additions}));}
  let output=Path::new(text(&r,"output")?);if output.ok_exists(){return Err("外觀輸出已存在".into());}
  // `picks`: kinds the person chose while the face showed them live (live_kind.rs), written as `apply` writes one; before
  // `edits`, so a number moved after a position preset stands.
  let original=match r["picks"].as_array().filter(|p|!p.is_empty()){
   Some(picks)=>{let picks=picks.iter().map(|p|Ok((text(p,"target")?.to_string(),text(p,"item")?.to_string()))).collect::<Result<Vec<_>,String>>()?;
    apply_picks(root,cache,original,outfit,&picks)?}
   None=>original};
  if r["picks"].as_array().is_some_and(|p|!p.is_empty())&&r["edits"].as_array().is_some_and(|e|e.is_empty())&&r["ops"].is_null(){return export_edited(root,&r,&original,output);}
  // `ops`: one action of the original editor (a hair colour with its four settings, "reflect to eyebrow", a reset
  // button, copying one eye to the other) expanded into the fields it writes, then patched in ONE call -- so the
  // card never holds a half-applied action and the open happens once. `edits` is still the plain per-field list.
  let raw=if text(&r,"action")?=="accessory_slot_add"{original}
   // Adding a wardrobe slot (appearance/coordinate_ops.rs): one more entry at the END of the `Coordinate` array,
   // copied from `from` (default: the last outfit). Append only -- the outfit number is the key MaterialEditor's
   // texture rows and MoreAccessories' extra slots are kept under, so inserting would renumber them. It is not in
   // the snapshot-reuse list above on purpose: the new outfit needs its own entries in the portable pack, so this
   // takes the ordinary conversion rather than reusing the old card's snapshot.
   else if text(&r,"action")?=="coordinate_add"{coordinate_ops::append(&original,r["from"].as_u64().map(|n|n as usize))?}
   // Copying one outfit's clothes onto another that already exists (the original's 服裝複製 window). The
   // destination keeps its number, so nothing keyed by outfit number moves.
   else if text(&r,"action")?=="coordinate_copy"{coordinate_ops::copy(&original,r["from"].as_u64().ok_or("缺少來源服裝")? as usize,outfit,r["accessories"].as_bool().unwrap_or(false))?}
   // Picking another accessory for a slot (appearance/accessory_ops.rs `CHANGE`): the op carries the five things
   // `patch` needs, so this runs above the `catalog(root,cache)?` below and asks for no game folder. Alone in the
   // list, like the copy/transfer windows, because each one rewrites a whole slot.
   else if let Some(list)=r["ops"].as_array().filter(|l|l.iter().any(|o|o["op"].as_str()==Some(accessory_ops::CHANGE))){
    if r["edits"].as_array().is_some_and(|e|!e.is_empty()){return Err("換飾品要單獨送出".into());}
    let changes=accessory_ops::changes(list)?;
    let mut raw=original;
    for (key,item) in &changes {
     let t=extra::targets_for(&blocks_from_card(&raw)?,outfit)?.into_iter().find(|t|&t.key==key).ok_or_else(||format!("找不到飾品欄：{key}"))?;
     raw=patch(&raw,&t,item.as_ref(),outfit)?;
    }
    raw}
   // The accessory copy and transfer windows: whole slots, not fields (appearance/accessory_ops.rs); alone in the list.
   else if let Some(list)=r["ops"].as_array().filter(|l|l.iter().any(|o|o["op"].as_str().is_some_and(|n|accessory_ops::NAMES.contains(&n)))){
    if r["edits"].as_array().is_some_and(|e|!e.is_empty())||!list.iter().all(|o|o["op"].as_str().is_some_and(|n|accessory_ops::NAMES.contains(&n))){return Err("飾品複製／轉移要單獨送出".into());}
    let mut result=accessory_ops::apply(&original,outfit,list)?;
    let mut parents=Vec::new();
    for op in list.iter().filter(|op|op["op"]=="accessory_transfer"&&op["parent"].is_string()){
     let slot=op["to"].as_u64().ok_or("目標飾品欄位錯誤")?;
     let key=if slot<20{format!("accessory.parts.{slot}.parentKey")}
      else{
       let suffix=format!(".xml.{slot}.parentKey");
       properties::catalog_properties(&result,outfit)?.iter()
        .find_map(|row|row["key"].as_str().filter(|key|key.starts_with("plugins.MoreAccessories.")&&key.ends_with(&suffix)).map(str::to_owned))
        .ok_or("找不到額外飾品掛點")?
      };
     parents.push(json!({"key":key,"value":op["parent"]}));
    }
    if !parents.is_empty(){result=properties::patch_properties(&result,outfit,&parents)?;}
    result}
   else if let Some(list)=r["ops"].as_array(){
    // Both together is the editor's normal case, not a mistake: the person drags the main hair colour (a staged
    // `edits` row, which is what they see) and applying it runs the action that colour implies. The staged row wins.
    let edits=r["edits"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    // 兩種寫法：可編輯清單上的欄位走 `patch_properties`（有允許清單與範圍檢查），整數欄位
    // （瞳孔圖樣與漸層遮罩 id，可編輯清單裡沒有）走 `patch_paths`，型別保持整數。先寫整數再寫其餘，
    // 兩者不重疊，所以順序只影響「寫在同一張卡的哪一步」，不影響結果。
    let (rows,paths)=ops::expand_with_edits(&original,outfit,list,edits)?;
    let base=if paths.is_empty(){original.clone()}else{properties::patch_paths(&original,outfit,&paths)?};
    let patched=properties::patch_properties_with_maker_additions(&base,outfit,&rows,accessory_additions)?;
    if list.iter().any(|op|op["op"]=="eye_copy"){copy_pupil_resolver(&original,&patched,list)?}else{patched}}
   else{properties::patch_properties_with_maker_additions(&original,outfit,r["edits"].as_array().ok_or("缺少修改清單")?,accessory_additions)?};
  return export_edited(root,&r,&raw,output);
 }
 // 外觀目錄是「一個 process 付一次」的共用快取，但**到底有沒有付第二次**，以前看不出來：
 // 它只在真的重掃時印一行。換款式要 9～23 秒（2026-12-18 走查 B2），所以這裡與下面每一段都計時，
 // 不然就只能猜。`ffi_log` 是給遊戲看的，CLI 另外走 stderr（AGENTS.md：兩邊都要讀的診斷就兩邊都寫）。
 let catalog_started=std::time::Instant::now();
 let cache=Path::new(text(&r,"cache")?);let items=catalog(root,cache)?;
 let catalog_ms=catalog_started.elapsed().as_secs_f64()*1000.;
 if catalog_ms>50. {
  let line=format!("ok-extract: appearance catalog ready in {catalog_ms:.0} ms ({} items)",items.len());
  crate::ffi::ffi_log(0,&line);eprintln!("{line}");
 }
 match text(&r,"action")? {
  "catalog"=>{let t=if let Some(card)=r["card"].as_str(){let original=crate::gamefs::read(card).map_err(|e|e.to_string())?;let mut blocks=blocks_from_card(&original)?;if let Some(metadata)=original_metadata(root,cache,&original)?{blocks.insert("KKEx".into(),metadata);}extra::targets_for(&blocks,r["outfit"].as_u64().unwrap_or(0) as usize)?}else{targets()};
   let current=if let Some(card)=r["card"].as_str(){let original=crate::gamefs::read(card).map_err(|e|e.to_string())?;current_selection(&original,r["outfit"].as_u64().unwrap_or(0) as usize,&t,&items)?}else{J::Object(serde_json::Map::new())};
   Ok(json!({"valid":true,"targets":t,"items":items.as_ref(),"current":current}))},
  "accessory_outfit_names"=>{
   let original=crate::gamefs::read(text(&r,"card")?).map_err(|e|e.to_string())?;
   let blocks=blocks_from_card(&original)?;
   let count=overlays::coordinate_count(&blocks);
   let mut outfits=Vec::with_capacity(count);
   for outfit in 0..count{
    let card=crate::card::parse_card_bytes_mode(&original,outfit as i32,false)?;
    let mut names=vec![None;card.accessory.len().max(20)];
    for (slot,row) in card.accessory.iter().enumerate(){
     let category=row.type_id;
     if !(121..=130).contains(&category){continue;}
     let stored=row.id;
     let property=accessory_ops::resolve_property(outfit,slot);
     let resolve=card.resolves.iter().find(|r|r.property==property);
     let (_,_,item)=find_current_item(&items,category,stored,resolve);
     names[slot]=Some(item.map(|i|i.entry.name.as_str()).or_else(||resolve.map(|r|r.name.as_str()))
      .filter(|name|!name.is_empty()).map(str::to_owned).unwrap_or_else(||format!("#{stored}")));
    }
    outfits.push(json!(names));
   }
   Ok(json!({"valid":true,"outfits":outfits}))
  },
  // The picker half of the accessory panel (plan §L). `catalog(root,cache)` above is the shared-resource cache a
  // process pays once -- not a per-card cache, which this project forbids: it is keyed by the game root and a file
  // watch, and the disk half is one `catalog-v1-<sig>.json` for that root.
  "accessory_items"=>{
   let category=r["category"].as_i64().map(|n|n as i32).ok_or("缺少飾品分類")?;
   if !ACCESSORY_CATEGORY_IDS.iter().any(|(c,_,_)|*c==category){return Err(format!("不是飾品分類：{category}"));}
   let page=r["page"].as_u64().unwrap_or(0) as usize;
   let page_size=r["page_size"].as_u64().unwrap_or(ITEM_PAGE_MAX as u64) as usize;
   let (total,rows)=accessory_item_rows(&items,category,page,page_size);
   // The ten categories ride along so the panel can offer them without a list of its own, and without the
   // `catalog` action (43.5 MiB) whose targets would otherwise be the only place they are named.
   Ok(json!({"valid":true,"category":category,"total":total,"page":page,
             "page_size":page_size.clamp(1,ITEM_PAGE_MAX),"items":rows,"categories":accessory_categories()}))},
  "thumbnails"=>{let keys=r["keys"].as_array().ok_or("缺少縮圖清單")?;if keys.len()>48{return Err("縮圖分頁超過上限".into());}let keys=keys.iter().map(|k|k.as_str().ok_or("縮圖識別碼錯誤")).collect::<Result<Vec<_>,_>>()?;let out=thumbs(root,cache,&items,&keys);Ok(json!({"valid":true,"thumbnails":out}))},
  "verify"=>{
   let original=crate::gamefs::read(text(&r,"card")?).map_err(|e|e.to_string())?;
   let blocks=blocks_from_card(&original)?;let outfit=r["outfit"].as_u64().unwrap_or(0) as usize;
   let t=extra::targets_for(&blocks,outfit)?.into_iter().find(|t|Some(t.key.as_str())==r["target"].as_str()).ok_or("找不到外觀種類")?;
   let key=text(&r,"item")?;let item=if key.is_empty(){None}else{Some(items.iter().find(|i|i.key==key&&i.entry.category_no==t.category).ok_or("找不到此外觀素材")?)};
   // Reapplying a saved selection must be idempotent in both the real field
   // and its source resolver/material overrides. No preview/resource export.
   let expected=blocks_from_card(&patch(&original,&t,item,outfit)?)?;
   if blocks!=expected{return Err("保存卡片的外觀欄位或來源識別與選取素材不符".into());}
   Ok(json!({"valid":true,"target":t.key,"item":key,"saved_field_and_source_verified":true}))
  },
  "apply"=>{let target=text(&r,"target")?;
   let step=std::time::Instant::now();
   let original=crate::gamefs::read(text(&r,"card")?).map_err(|e|e.to_string())?;let read_ms=step.elapsed().as_secs_f64()*1000.;
   let step=std::time::Instant::now();let metadata=original_metadata(root,cache,&original)?;let metadata_ms=step.elapsed().as_secs_f64()*1000.;
   let step=std::time::Instant::now();let mut blocks=blocks_from_card(&original)?;if let Some(b)=&metadata{blocks.insert("KKEx".into(),b.clone());}let t=extra::targets_for(&blocks,r["outfit"].as_u64().unwrap_or(0) as usize)?.into_iter().find(|t|t.key==target).ok_or("找不到外觀種類")?;
   let key=text(&r,"item")?;let item=if key.is_empty(){None}else{Some(items.iter().find(|i|i.key==key&&i.entry.category_no==t.category).ok_or("找不到此外觀素材")?)};
   if item.is_some_and(|i|!i.source.is_empty()&&i.guid.is_empty()){return Err("此模組沒有可辨識的識別碼，無法安全套用素材".into());}
   let output=Path::new(text(&r,"output")?);if output.ok_exists(){return Err("外觀輸出已存在".into());}
   let targets_ms=step.elapsed().as_secs_f64()*1000.;
   let step=std::time::Instant::now();
   let outfit=r["outfit"].as_u64().unwrap_or(0) as usize;
   let mut raw=apply_item(&original,&t,item,outfit,metadata,&items)?;
   if r["link_pupils"]==true {
    let opposite=match target{"pupil0"=>"pupil1","gradation0"=>"gradation1",_=>return Err("此素材选择不能联动双眼".into())};
    let linked=targets().into_iter().find(|t|t.key==opposite).ok_or("缺少对侧瞳孔素材目录")?;
    raw=patch(&raw,&linked,item,outfit)?;
   }
   if let Some(item)=item.filter(|_|matches!(t.section.as_str(),"accessory"|"accessory_extra")){
    let reset_parent=r["keep_accessory_parent"].as_bool()==Some(false);
    let reset_color=r["keep_accessory_color"].as_bool()==Some(false);
    let replaced=current_selection(&original,outfit,std::slice::from_ref(&t),&items)?[&t.key]["item"].as_str()!=Some(key);
    if (reset_parent||reset_color)&&replaced{
     raw=reset_replacement_accessory(root,raw,&t,item,outfit,reset_parent,reset_color)?;
    }
    if replaced{raw=settle_accessory_parent(raw,&t,item,outfit)?;}
   }
   let patch_ms=step.elapsed().as_secs_f64()*1000.;
   let step=std::time::Instant::now();
   export_edited(root,&r,&raw,output)?;
   let line=format!("ok-extract: appearance apply {target} read={read_ms:.0} kkex={metadata_ms:.0} targets={targets_ms:.0} patch={patch_ms:.0} export={:.0} ms (card {} MiB)",
    step.elapsed().as_secs_f64()*1000.,original.len()/1048576);
   crate::ffi::ffi_log(0,&line);eprintln!("{line}");
   Ok(json!({"valid":true,"output":output,"target":target,"item":key}))},
  _=>Err("不支援的圖片選擇請求".into())
 }
}

#[cfg(test)]mod tests{
 use super::*;

 #[test]
 #[ignore = "requires a local original character card"]
 fn eye_copy_replaces_only_the_destination_pupil_sources(){
  let path=crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png");
  let original=fs::read(path).unwrap();
  let targets=targets();
  let pick=|name|targets.iter().find(|t|t.key==name).unwrap();
  let item=|category,id:i32,guid:&str|Item{key:id.to_string(),guid:guid.into(),source:String::new(),
   entry:crate::list::ListEntry{id,category_no:category,..Default::default()}};
  let base=patch(&original,pick("pupil0"),Some(&item(408,18_i32,"local.fixture.eye_left")),0).unwrap();
  let base=patch(&base,pick("pupil1"),Some(&item(408,24_i32,"local.fixture.eye_right")),0).unwrap();
  let base=patch(&base,pick("gradation0"),None,0).unwrap();
  let base=patch(&base,pick("gradation1"),Some(&item(409,7_i32,"local.fixture.gradient_right")),0).unwrap();
  let base=patch(&base,pick("eye_white"),Some(&item(407,5_i32,"local.fixture.sclera")),0).unwrap();
  let operation=json!({"op":"eye_copy","from":0});
  let (rows,paths)=ops::expand(&base,0,std::slice::from_ref(&operation)).unwrap();
  let numeric=properties::patch_paths(&base,0,&paths).unwrap();
  let numeric=properties::patch_properties(&numeric,0,&rows).unwrap();
  let result=copy_pupil_resolver(&base,&numeric,&[operation]).unwrap();
  let card=crate::card::parse_card_bytes_mode(&result,0,false).unwrap();
  assert_eq!(card.pupil_ids,[18,18]);
  let resolved=|key|card.resolves.iter().find(|entry|entry.property==pick(key).property).map(|entry|entry.mod_id.as_str());
  assert_eq!(resolved("pupil0"),Some("local.fixture.eye_left"));
  assert_eq!(resolved("pupil1"),Some("local.fixture.eye_left"));
  assert_eq!(resolved("gradation1"),None);
  assert_eq!(resolved("eye_white"),Some("local.fixture.sclera"));
 }

 #[test]
 #[ignore = "requires both Maker installations and a local test card"]
 fn native_mole_layout_presets_write_only_the_position_vector(){
  let source=fs::read(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png")).unwrap();
  let before=crate::card::parse_card_bytes_mode(&source,0,false).unwrap();
  let target=targets().into_iter().find(|t|t.key=="mole_layout").unwrap();
  for name in ["OK_MAKER_KK","OK_MAKER_KKS"]{
   let root=PathBuf::from(std::env::var_os(name).expect("Set the path to the installed game"));
   let catalog=crate::list::load_characustom_dir_shared(&root.join("abdata/list/characustom"));
   let entry=catalog.by_id.values().find(|e|e.category_no==8).unwrap_or_else(||panic!("No mole layout presets in {name}")).clone();
   let expected=[entry.info("PosX").parse::<f32>().unwrap(),entry.info("PosY").parse::<f32>().unwrap(),0.0,
    entry.info("Scale").parse::<f32>().unwrap()];
   let item=Item{key:"native-preset".into(),guid:String::new(),source:String::new(),entry};
   let changed=patch(&source,&target,Some(&item),0).unwrap();
   let updated=crate::card::parse_card_bytes_mode(&changed,0,false).unwrap();
   assert_eq!(updated.mole_layout,expected);
   assert_eq!(updated.mole_id,before.mole_id);
   assert_eq!(updated.mole_color,before.mole_color);
   assert_eq!(updated.pupil_ids,before.pupil_ids);
   let original_blocks=blocks_from_card(&source).unwrap();
   let patched_blocks=blocks_from_card(&changed).unwrap();
   assert_eq!(patched_blocks.get("KKEx"),original_blocks.get("KKEx"));
  }
 }

 /// **`accessory_change` reaches `patch` without a catalogue, so it needs no game folder.** That is the whole point
 /// **The picker's row carries only what the op needs, and a page is a page.** This is the payload gate's pure
 /// half: the `catalog` action's 45,564,490 bytes are large because every row is a whole `Item` -- `source` (the
 /// zipmod's full path) and `entry`'s `extra`/`main_ab`/`main_data`/`main_tex`. Pinning the key set is what keeps
 /// them out; the measured bytes live in the oracle below, which needs a game folder, so this one has to hold the
 /// shape on a machine without one.
 ///
 /// Arms (2026-12-08, each one run and its output read, `EXIT=101` with its own message): add `"source"` to the
 /// row -> `the row carries only what the op needs`, with `left` gaining `"source"`; drop the `clamp` in
 /// `accessory_item_rows` -> `an unbounded page_size is clamped, not honoured`, left 201 right 48; drop the
 /// `.skip().take()` -> `a page is a page`, left 201 right 48.
 #[test]
 fn an_accessory_item_row_carries_only_what_the_op_needs(){
  let item=|cat:i32,id:i32,name:&str,guid:&str,parent:&str,hide:bool|{
   let mut extra=std::collections::HashMap::new();
   if hide{extra.insert("HideHair".to_string(),"1".to_string());}
   Item{key:format!("k{cat}-{id}"),guid:guid.into(),source:"C:/some/very/long/path/to/a.zipmod".into(),
    entry:crate::list::ListEntry{category_no:cat,id,name:name.into(),parent:parent.into(),extra,..Default::default()}}};
  let mut items=vec![item(122,1,"Hat","a.mod","a_n_headtop",true),item(123,2,"Mask","b.mod","a_n_head",false)];
  for i in 3..203 {items.push(item(122,i,"Filler","c.mod","a_n_headtop",false));}
  // The six fields are exactly what `accessory_ops::changes` reads out of an op, plus `key` for `thumbnails`.
  let (total,rows)=accessory_item_rows(&items,122,0,ITEM_PAGE_MAX);
  assert_eq!(total,201,"every row of this category counts, not just the page");
  assert_eq!(rows.len(),ITEM_PAGE_MAX,"a page is a page");
  let keys:Vec<&str>=rows[0].as_object().unwrap().keys().map(String::as_str).collect();
  assert_eq!(keys,["guid","hide_hair","id","key","name","parent"],
   "the row carries only what the op needs; `source` and the `extra` map are what made the catalog payload large");
  assert_eq!(rows[0]["id"],json!(1));
  assert_eq!(rows[0]["name"],json!("Hat"));
  assert_eq!(rows[0]["guid"],json!("a.mod"));
  assert_eq!(rows[0]["parent"],json!("a_n_headtop"),"`info(\"Parent\")` falls back to the entry's own parent");
  assert_eq!(rows[0]["hide_hair"],json!(true));
  assert_eq!(rows[1]["hide_hair"],json!(false),"only the HideHair=1 rows say true");
  // A page is capped whatever the caller asks for, and paging really pages.
  let (_,big)=accessory_item_rows(&items,122,0,10_000);
  assert_eq!(big.len(),ITEM_PAGE_MAX,"an unbounded page_size is clamped, not honoured");
  let (_,p1)=accessory_item_rows(&items,122,1,ITEM_PAGE_MAX);
  assert_ne!(rows[0]["key"],p1[0]["key"],"page 1 is not page 0");
  let (_,last)=accessory_item_rows(&items,122,4,ITEM_PAGE_MAX);
  assert_eq!(last.len(),201-4*ITEM_PAGE_MAX,"the last page is short, and it is not empty");
  let (other,_)=accessory_item_rows(&items,123,0,ITEM_PAGE_MAX);
  assert_eq!(other,1,"a category is a category");
 }

 /// **The ten categories the picker offers are the list `targets()` already names them by, not a second one.**
 ///
 /// OK Studio's panel is drawn in one language and has no text table, so it needs the names; before this it would
 /// have had to keep its own ten, and then the Studio's 頭飾 and the reader's 頭飾 could drift apart with nothing
 /// noticing. So the names ride on the action, and the assertion that keeps them one list is the last one here:
 /// every accessory target's label ends with its category's name. A second list in `targets()` fails it.
 ///
 /// Arms (2026-12-10, each one run and its output read, `EXIT=101` with its own message): `take(9)` in
 /// `accessory_categories` -> `ten original accessory categories, left: 9 right: 10`; empty the name of 123 ->
 /// `category 123 has no name for a consumer without a text table`; give `targets()` its own ten names again with
 /// 頭飾 spelled 頭部飾品 -> `target accessory0_122 is named 配件欄 1：頭部飾品 but the picker is told 頭飾`.
 /// That last one is the arm that matters: it is a second list, and it is what this gate is here to refuse.
 #[test]
 fn the_picker_is_offered_the_one_list_of_accessory_categories(){
  let categories=accessory_categories();
  assert_eq!(categories.len(),10,"ten original accessory categories");
  let ids:Vec<i64>=categories.iter().map(|c|c["id"].as_i64().unwrap()).collect();
  assert_eq!(ids,(121..=130).collect::<Vec<i64>>(),"121..130, in order");
  let targets=targets();
  for c in &categories {
   let (id,label_id,label)=(c["id"].as_i64().unwrap() as i32,c["label_id"].as_str().unwrap_or(""),c["label"].as_str().unwrap_or(""));
   assert!(!label.is_empty(),"category {id} has no name for a consumer without a text table");
   assert!(label_id.starts_with("reader.appearance.acs_"),"category {id} label id is {label_id}");
   // The agreement: slot 1's target for this category is named 「配件欄 1：<name>」 by `targets()`.
   let t=targets.iter().find(|t|t.key==format!("accessory0_{id}")).unwrap_or_else(||panic!("no target for category {id}"));
   assert!(t.label.ends_with(label),"target {} is named {} but the picker is told {label}",t.key,t.label);
   assert_eq!(t.label_args.get("category").and_then(|v|v.as_str()),Some(label_id),"target {} names another id",t.key);
  }
 }

 /// **The measured bound on one page's payload, and it must not grow across repeated calls.** The second half is
 /// the one this project has already been bitten by: a count that creeps with each open (`posts` grew 2->3->4->5
 /// because every `SetupStudioView` spawned a volume and destroyed none). A single call cannot see that.
 ///
 /// The numbers, measured against `D:/KoikatuSunshinezz` (39,133 items, 53 categories, 17,595 of them in the ten
 /// accessory categories): the worst 48-row report over every accessory category and page is **11,203 bytes**
 /// (category 129, page 3; that is the whole report, this action's wrapper included), while the same page built
 /// from whole `Item`s is **51,534** -- arm D below, same ruler, same page -- and the whole `catalog` action is
 /// **45,564,490**. So the cap sits between the lean shape and the full one: **1.46x** above what this gate
 /// measures, **3.14x** under what the regression costs. It is not a round number picked by hand.
 ///
 /// 11,203 is 2026-12-11, after the ten categories started riding along (E2c-b needs them, and a panel with no
 /// text table of its own would otherwise keep a second list): **751 bytes** more than the 10,452 this same gate
 /// printed on 2026-12-08. Both came out of this gate, so the difference is the `categories` block and nothing
 /// else; the cap did not move.
 ///
 /// A standalone script written while drafting this reported **11,038** for the same category and page. That
 /// script is gone; the two differ by 586 bytes and the difference is unread. The cap is set against the number
 /// this gate prints, because that one comes out of the shipped path and `cargo test` reproduces it.
 ///
 /// Arms (2026-12-08, each one run and its output read, `EXIT=101` with its own message): put `source` and the
 /// whole `entry` in the row -> `the worst page was 51534 bytes (cat 129 page 3), over the 16384-byte cap`; make
 /// the row carry a pad that grows a byte per call -> `round 1: cat=121 page=0 payload grew 8400 -> 10320 bytes
 /// across calls in one process`. Paging is `accessory_item_rows`, so the page cap's own arms are the pure gate's
 /// above, not this one's. A first attempt at the pad arm left the pad out of the row and so did not fire -- that
 /// is the no-op it was by construction, not a gate without teeth.
 #[test]
 #[ignore = "needs a game installation (OK_TEST_GAME_ROOT): the measured payload bound"]
 fn one_page_of_accessory_items_stays_under_the_measured_bound_across_repeats(){
  const CAP:usize=16*1024;
  let root=crate::test_support::game_path("");
  if !root.join("mods").is_dir(){panic!("this oracle needs a game root with mods/, got {}",root.display());}
  let dir=std::env::temp_dir().join(format!("ok-accessory-items-{}",std::process::id()));
  let _=fs::remove_dir_all(&dir);fs::create_dir_all(&dir).unwrap();
  let mut worst=(0usize,0i32,0usize);let mut totals=0usize;
  let mut first:std::collections::BTreeMap<(i32,usize),usize>=Default::default();
  // Four rounds in one process, which is how the panel calls it: round 1 fills the catalogue, 2..4 must cost the
  // same bytes. A leak would make the later rounds bigger.
  for round in 0..4 {
   for (category,_,_) in ACCESSORY_CATEGORY_IDS {
    for page in 0..4 {
     let body=json!({"action":"accessory_items","cache":dir.join("cache"),"category":category,"page":page});
     let path=dir.join("request.json");fs::write(&path,serde_json::to_vec(&body).unwrap()).unwrap();
     let report=request(&root,&path).unwrap_or_else(|e|panic!("accessory_items cat={category} page={page}: {e}"));
     let bytes=serde_json::to_vec(&report).unwrap().len();
     let rows=report["items"].as_array().map(Vec::len).unwrap_or(0);
     if round==0 {
      totals+=report["total"].as_u64().unwrap_or(0) as usize;
      assert!(rows<=ITEM_PAGE_MAX,"cat={category} page={page} returned {rows} rows");
      if bytes>worst.0 {worst=(bytes,category,page);}
      first.insert((category,page),bytes);
     } else {
      assert_eq!(first[&(category,page)],bytes,
       "round {round}: cat={category} page={page} payload grew {} -> {bytes} bytes across calls in one process",
       first[&(category,page)]);
     }
    }
   }
  }
  // Activity: a bound on empty pages is an empty truth. These ten categories really hold items on this machine.
  assert!(totals>1000,"the ten accessory categories reported only {totals} items in total");
  assert!(worst.0<=CAP,"the worst page was {} bytes (cat {} page {}), over the {CAP}-byte cap",worst.0,worst.1,worst.2);
  eprintln!("ACCITEMS worst_page_bytes={} cat={} page={} accessory_items_total={} cap={CAP}",worst.0,worst.1,worst.2,totals);
  let _=fs::remove_dir_all(&dir);
 }

 /// of writing the item's five fields into the op (`accessory_ops::CHANGE`): only *choosing* the item needs
 /// `catalog()`. The arm that proves this gate has teeth is to move the branch below the `catalog(root,cache)?`
 /// line -- then this empty root makes the request fail instead.
 #[test]
 #[ignore = "needs Content/CharacterCards/CrowdAPNG/C000.png"]
 fn a_change_op_applies_with_no_game_folder(){
  let card=Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png"));
  if !card.ok_exists(){panic!("this oracle needs {}", card.display());}
  let dir=std::env::temp_dir().join(format!("ok-accessory-change-{}",std::process::id()));
  let _=fs::remove_dir_all(&dir);fs::create_dir_all(&dir).unwrap();
  let out=dir.join("out.png");
  let body=json!({"action":"properties_apply","card":card,"outfit":0,"raw_card":true,
   "cache":dir.join("cache"),"output":&out,
   "ops":[{"op":"accessory_change","slot":3,"category":122,"id":77,"guid":"test.mod","name":"Test Hat"}]});
  let path=dir.join("request.json");fs::write(&path,serde_json::to_vec(&body).unwrap()).unwrap();
  // An empty root: the folder does not exist, so nothing can come from a game installation.
  let report=request(Path::new("X:/NoGameHere"),&path).expect("the change op must apply with no game folder");
  assert_eq!(report["valid"],json!(true),"{report}");
  let after=blocks_from_card(&crate::gamefs::read(&out).unwrap()).unwrap();
  let before=blocks_from_card(&crate::gamefs::read(card).unwrap()).unwrap();
  let slot=|b:&BTreeMap<String,Vec<u8>>|{let mut c=b.clone();let mut got=None;
   properties::sections(&mut c,0,|name,v|{if name=="accessory"{got=Some(at(v,"parts.3")?.clone());}Ok(())}).unwrap();got.unwrap()};
  let (b,a)=(slot(&before),slot(&after));
  assert_ne!(b,a,"the slot must have changed");
  let field=|v:&Value,k:&str|{let mut v=v.clone();at(&mut v,k).unwrap().clone()};
  assert_eq!(field(&a,"id"),Value::from(77));
  assert_eq!(field(&a,"type"),Value::from(122));
  // And the resolve row that says which zipmod that id is, without which another mod's id 77 would open as
  // whatever another mod numbers 77. The card already has a resolver section, so "a section exists" would be an
  // empty assertion: look for this row, and check it was not there before.
  fn rows(v:&Value,out:&mut Vec<(String,String)>){
   match v{
    Value::Binary(b)=>{if let Ok(d)=decode(b){let mut d=d;
     if let (Ok(p),Ok(m))=(at(&mut d,"Property").map(|v|v.as_str().unwrap_or("").to_string()),
                           at(&mut d,"ModID").map(|v|v.as_str().unwrap_or("").to_string())){out.push((p,m));}}}
    Value::Array(a)=>for v in a{rows(v,out)},
    Value::Map(m)=>for (_,v) in m{rows(v,out)},
    _=>{}
   }
  }
  let resolve=|b:&BTreeMap<String,Vec<u8>>|{let mut out=Vec::new();if let Some(k)=b.get("KKEx"){rows(&decode(k).unwrap(),&mut out);}out};
  let want=("outfit0.accessory3.ChaFileAccessory.PartsInfo.id".to_string(),"test.mod".to_string());
  let (rb,ra)=(resolve(&before),resolve(&after));
  assert!(!rb.contains(&want),"the row must not be there before");
  assert!(ra.contains(&want),"the resolve row must name the zipmod; rows after = {ra:?}");
  // Activity: the walker really reads this card's rows, so the "not before" above is not an empty truth.
  assert!(!rb.is_empty(),"this card has resolver rows to begin with");
  let _=fs::remove_dir_all(&dir);
 }
 /// **OK Studio's work card: the patched card written as it is keeps the whole OK card.** The scene points at the
 /// person's own card and carries their accessory edits as ops; the build applies the ops to a throwaway card and
 /// opens that (§E.1a). This pins the premise the whole shape rests on -- that patching the card's blocks leaves
 /// every OK chunk in place, so no conversion is needed and nothing the pack carried is lost. The alternative the
 /// plan first wrote down (strip the OK chunks, then make the card again) was measured on this same card and this
 /// same edit on 2026-12-08: **16.2 s instead of 0.30 s, and two accessories gone**, because the pack it stripped
 /// was what held the zipmods this machine lacks.
 ///
 /// It needs no base library: the `raw_card` branch returns before the one that asks for one, which is itself the
 /// point -- a work card is written on a machine with no game folder and no split pack as well.
 ///
 /// Which assertion guards which half: `written == raw` guards the product branch (arm 2026-12-08: write
 /// `strip_ok_chunks(raw)` there and it fires). The `ok_card` report field and the three per-chunk assertions
 /// guard the premise instead -- that patching the blocks keeps the OK chunks (arm: strip the test's own input
 /// and `ok_card` fires first; the three per-chunk ones sit behind it and would catch a partial loss, which no
 /// arm here constructs). Neither guards the other.
 ///
 /// Each assertion carries its own liveness, because this test has two ways of passing while measuring nothing: an
 /// edit that changes no value (so `parentKey` reads the same before and after and the card would be identical
 /// whatever `raw_card` did), and a card that is not an OK card (so "the chunks survive" is a statement about
 /// chunks that were never there). Both are asserted, with the values printed.
 #[test]
 fn the_studio_work_card_keeps_the_ok_card_whole(){
  let base=c001();
  let original=crate::gamefs::read(&base).unwrap();
  // Liveness of the fixture: it IS an OK card, so "the chunks survive" is about chunks that exist.
  assert!(crate::oklib::png_has_chunk(&original,crate::oklib::CARD_CHUNK),"C001 is not an OK card; this test would be about chunks that are not there");
  assert!(crate::oklib::png_has_chunk(&original,crate::oklib::PACK_CHUNK),"C001 carries no pack");
  let identity=crate::oklib::card_identity(&original).expect("C001 has an identity");
  let key="accessory.parts.0.parentKey";
  let before=properties::catalog_properties(&original,0).unwrap().into_iter()
   .find(|p|p["key"]==key).expect("C001 has accessory slot 0").get("value").cloned().unwrap_or(J::Null);
  // Liveness of the edit: the value it sets is not the value that is there.
  let want="a_n_hand_L";
  assert_ne!(before.as_str(),Some(want),"the edit sets the value the card already has, so nothing would move");
  let blocks=blocks_from_card(&original).unwrap();
  let whole=write_blocks(&original,blocks).unwrap();
  let raw=properties::patch_properties(&whole,0,&[json!({"key":key,"value":want})]).unwrap();
  let dir=Path::new(crate::test_support::project_path!("")).join("Saved/Tests/StudioWorkCard")
   .join(format!("{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  fs::create_dir_all(&dir).unwrap();
  let output=dir.join("work.png");
  let request=json!({"action":"properties_apply","card":base,"outfit":0,"raw_card":true});
  let report=export_edited(Path::new("X:/NoGame"),&request,&raw,&output).unwrap();
  assert_eq!(report["raw_card"],json!(true));
  assert_eq!(report["ok_card"],json!(true),"the work card is not an OK card any more");
  let written=std::fs::read(&output).unwrap();
  assert_eq!(written,raw,"the work card is not the patched bytes");
  // The three that decide whether it opens from its own data: the library record, the pack, and the identity.
  for (name,chunk) in [("okLb",crate::oklib::CARD_CHUNK),("okLc",crate::oklib::PACK_CHUNK),("okId",crate::oklib::IDENTITY_CHUNK)] {
   assert!(crate::oklib::png_has_chunk(&written,chunk),"the work card lost {name}");
  }
  assert_eq!(crate::oklib::card_identity(&written).as_deref(),Some(identity.as_str()),"the work card is a different character");
  let after=properties::catalog_properties(&written,0).unwrap().into_iter()
   .find(|p|p["key"]==key).unwrap().get("value").cloned().unwrap_or(J::Null);
  assert_eq!(after.as_str(),Some(want),"the edit is not in the work card");
  println!("STUDIO WORK CARD key={key} before={before} after={after} original_bytes={} work_bytes={} identity={identity} valid=1",
   original.len(),written.len());
  let _=std::fs::remove_dir_all(&dir);
 }
 /// Does an accessory-parent edit reach the model an OK card opens? A diagnostic, not a gate. Set
 /// `OK_DIAG_WORK_CARD` to the work card the studio wrote (or any patched copy) and it prints, for both it and
 /// C001, every accessory part with its `parent_bone` and the centroid of its vertices. 2026-12-08: the Studio
 /// oracle edited slot 0 (worn: `type_id=122 id=28 parent="a_n_headside"`) and no part moved more than 0.53 cm,
 /// with every one of the 83 parts in the comparison -- so either the edit does not reach the opened model, or
 /// the placement an OK card replays was baked when the card was made. This read is what separates those.
 #[test]
 #[ignore="diagnostic: needs OK_DIAG_WORK_CARD"]
 fn diag_accessory_parent_reaches_the_model(){
  let Ok(work)=std::env::var("OK_DIAG_WORK_CARD") else {eprintln!("DIAGSKIP set OK_DIAG_WORK_CARD");return;};
  for (label,path) in [("own",c001()),("work",std::path::PathBuf::from(&work))]{
   // The door the reader uses for an OK card (ffi.rs session_open): root_for_card maps a game root that is
   // not there onto the base library, then session::open. `portable::load_outfit` is the legacy okPv door and
   // errors with "PNG has no portable snapshot" on an OK card -- a wrong door, not a broken card.
   // The studio opens through ok_session_open_status, which wraps the open in a clothes-state scope (all nine
   // states zero) -- the one structural difference left between this read and the studio's, now that the actor,
   // the wait, the card, the hair deck and the slot are all ruled out. OK_DIAG_STATES=1 puts this read in the
   // same scope, so the two doors differ in nothing else.
   let _states=std::env::var("OK_DIAG_STATES").is_ok().then(||crate::unity::request_clothes_states([0;9]));
   let root=crate::oklib::root_for_card(std::path::Path::new("X:/NoGame"),Some(&path));
   let s=crate::session::open(&root,Some(&path),0).unwrap();
   let mut accs=0;
   for part in s.parts.iter(){
    if part.role!="accessory" {continue;}
    accs+=1;
    let n=part.positions.len().max(1) as f64;
    let mut c=[0f64;3];
    for v in &part.positions {for k in 0..3 {c[k]+=f64::from(v[k]);}}
    let m=part.rest_positions.len().max(1) as f64;
    let mut r=[0f64;3];
    for v in &part.rest_positions {for k in 0..3 {r[k]+=f64::from(v[k]);}}
    eprintln!("DIAGPART {label} name={} parent={:?} verts={} centroid=({:.3},{:.3},{:.3}) rest=({:.3},{:.3},{:.3})",
     part.name,part.parent_bone,part.positions.len(),c[0]/n,c[1]/n,c[2]/n,r[0]/m,r[1]/m,r[2]/m);
   }
   eprintln!("DIAGPARTS {label} parts={} accessory={}",s.parts.len(),accs);
  }
 }
 /// Which accessory slots C001 outfit 0 actually wears, and what each one hangs from. A diagnostic, not a gate:
 /// the `properties` report lists an editable row for every slot (51 of them) whether or not it is worn, and it
 /// carries no `type`, so "slot 0 has a parentKey" does not say an accessory is there. `type_id == 120` is none
 /// (`appearance.rs:277` writes 120 to clear a slot). 2026-12-08: the Studio oracle edited slot 0 and nothing in
 /// the opened character moved; this read says whether that slot is worn at all -- the input, before the pipeline.
 #[test]
 #[ignore="diagnostic: prints C001's worn accessory slots"]
 fn diag_c001_worn_accessory_slots(){
  let info=crate::card::parse_card(&c001()).unwrap();
  let mut worn=0;
  for (i,a) in info.accessory.iter().enumerate(){
   if a.type_id!=120 {worn+=1;}
   eprintln!("ACCSLOT {i} type_id={} id={} parent={:?} worn={}",a.type_id,a.id,a.parent_key,a.type_id!=120);
  }
  eprintln!("ACCSLOTS slots={} worn={}",info.accessory.len(),worn);
 }
 /// The maker's item grid keeps a mod item only while its archive is the one the GUID index places
 /// (`active_catalog` -> `mods::find_guids`). An original card opening on another thread meanwhile puts up its narrow
 /// view, process-wide; that answer must not be read through it, or the grid loses every mod item that card does not
 /// wear. Forty of the installation's GUIDs, kept alone first, then again beside a stand-in open
 /// (`oklib::beside_a_stand_in_original_open`): the same items have to stay.
 #[test]
 #[ignore="sets the process-wide zipmod fallback and narrow view (a stand-in original open); needs the installation: \
  run alone (`-- --ignored the_maker_grid_keeps_its_mod_items`)"]
 fn the_maker_grid_keeps_its_mod_items_while_an_original_card_opens(){
  let game=crate::test_support::game_path("");let mods=game.join("mods");
  // Run on purpose, so no installation is a failure, not a green that checked nothing.
  let db=crate::modsindex::installed_db(&mods).or_else(||crate::modsindex::for_tree(&mods))
   .unwrap_or_else(||panic!("GRIDBESIDE needs an installation with a mods index (OK_TEST_GAME_ROOT): {}",mods.display()));
  let wanted:std::collections::HashSet<String>=db.guid_table().into_iter().map(|(g,_,_)|g).take(40).collect();
  let index=crate::mods::find_guids(&mods,Some(&wanted));
  let items:Vec<Item>=index.iter().map(|(g,p)|Item{key:g.clone(),guid:g.clone(),source:p.to_string_lossy().into_owned(),
   entry:crate::list::ListEntry::default()}).collect();
  let alone=active_catalog(&game,items.clone()).len();
  assert!(alone>0&&alone==items.len(),"alone, every placed item stays ({alone} of {}), or this checks nothing",items.len());
  let install=Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../Saved/Tests/GridBesideAnOpen_{}",
   std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  std::fs::create_dir_all(install.join("mods")).unwrap();
  let g=game.clone();
  let beside=crate::oklib::beside_a_stand_in_original_open(&install,std::time::Duration::from_secs(10),move||active_catalog(&g,items).len());
  let _=std::fs::remove_dir_all(&install);
  eprintln!("GRIDBESIDE items={alone} beside={beside}");
  assert_eq!(beside,alone,"the maker grid lost mod items because an original card was opening on another thread");
 }
 fn c001()->std::path::PathBuf{Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/CrowdAPNG/C001.png")}
 /// **The card layer's denominator for `N_move2`, and the fixture for its end-to-end check.** The library
 /// layer is known (2026-11-19: 84 prefabs / 24 bundles hold `n_move2`, an upper bound on "should be true
 /// and is false by construction"); **how many of the 101 OK cards wear such an accessory was never counted**,
 /// and that count is what decides whether the needle fix has an observable arm on this family or is a
 /// measured no-op.
 ///
 /// Every count it prints carries its own liveness, because each one has a way of being zero for a reason
 /// that is not the data: no catalogue (the item lists did not resolve for this root), no worn accessory,
 /// no bundle, or the model recorded before node names were kept (`move2` null). A bare `move2_true=0`
 /// would be indistinguishable from all four.
 ///
 /// It also writes the whole report per card (`props` plus the model summary) to `OK_MOVE2_DUMP`, so the
 /// needle change can be compared as a file diff: the claim to check is that **only `available` on
 /// `accessory.parts.<slot>.addMove.2.{3..5}.` and `accessories.<slot>.move2` move**, which is stronger
 /// than the three-state unit gate and turns "display only" from the module's documented contract into a
 /// measurement.
 #[test]
 #[ignore="card oracle: 101 OK cards + the base library (set OK_MOVE2_DUMP to keep the reports)"]
 fn how_many_cards_wear_an_accessory_whose_prefab_has_the_second_move_node(){
  let dir=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/CrowdAPNG");
  if !dir.ok_exists(){eprintln!("MOVE2 SKIPPED: no CrowdAPNG");return;}
  if std::env::var_os("OK_BASE_LIBRARY").is_none(){
   std::env::set_var("OK_BASE_LIBRARY",Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/base_v1"));
  }
  let dump=std::env::var_os("OK_MOVE2_DUMP").map(std::path::PathBuf::from);
  if let Some(d)=&dump{std::fs::create_dir_all(d).unwrap();}
  let cache=Path::new(crate::test_support::project_path!("Saved/AppearanceEditor/cache"));
  let mut cards:Vec<std::path::PathBuf>=std::fs::read_dir(&dir).unwrap().flatten().map(|e|e.path())
   .filter(|p|p.extension().and_then(|x|x.to_str())==Some("png")).collect();
  cards.sort();
  // **The root decides whether anything resolves at all, and the first version of this got it wrong.**
  // An OK card's own root is the base library (`oklib::root_for_card`, `oklib.rs:3425`), and the item
  // catalogue is built from `root/abdata/list/characustom` plus `root/mods` (`catalog_disk`, `:165-167`)
  // -- neither of which a library has. So with that root the catalogue is empty, nothing is worn, and
  // every count below is zero for a reason that has nothing to do with `n_move2`. The installed game
  // tree is what the property editor actually runs against, so that is the root; `OK_TEST_GAME_ROOT`
  // names it and this prints which one was used.
  let game=crate::test_support::game_path("");
  let root=if game.ok_exists(){game}else{crate::oklib::root_for_card(Path::new(""),Some(&cards[0]))};
  let items=catalog(&root,cache).map(|i|i.len()).unwrap_or(0);
  eprintln!("MOVE2 root={} catalog_items={items}",root.display());
  let (mut ok,mut err)=(0usize,0usize);
  let (mut slots,mut editable,mut empty,mut null,mut f,mut t)=(0usize,0usize,0usize,0usize,0usize,0usize);
  let mut worn=0usize;
  let mut with_true=Vec::new();
  for card in &cards {
   let Ok(raw)=std::fs::read(card) else {err+=1;continue};
   let props=properties::catalog_properties_with_unknown(&raw,0);
   let Ok((mut props,_))=props else {err+=1;continue};
   match model_flags::annotate(&root,cache,&raw,0,&mut props){
    Err(e)=>{err+=1;eprintln!("MOVE2 {} annotate error: {e}",card.file_name().unwrap().to_string_lossy());}
    Ok(model)=>{
     ok+=1;
     let mut card_true=0usize;
     if let Some(map)=model["accessories"].as_object(){
      for (_slot,v) in map {
       slots+=1;
       // An empty slot gets `{"parent_editable":false}` and nothing else (`model_flags.rs:96-98`), so
       // `use_color` being present is what says a worn item resolved -- `slots` counts the loop, not the data.
       let has=v.get("move2").is_some();
       if !v["use_color"].is_null()||has{worn+=1;}
       if v["parent_editable"].as_bool()==Some(true){editable+=1;}
       // **Named categories, not one `null`.** "no key at all" (empty slot) and "key present, no record"
       // (worn, but the model was recorded before node names were kept) are different findings with
       // different fixes, and a single `move2_null` is the same shape as any merged count: it can say
       // neither how many nor which. The four sum to `slots`, which is the free check on the split.
       match (has,v["move2"].as_bool()){
        (false,_)=>empty+=1,(true,None)=>null+=1,(true,Some(false))=>f+=1,(true,Some(true))=>{t+=1;card_true+=1;}}
      }
     }
     if card_true>0 {with_true.push(format!("{}:{card_true}",card.file_name().unwrap().to_string_lossy()));}
     if let Some(d)=&dump{
      let name=card.file_stem().unwrap().to_string_lossy().to_string();
      std::fs::write(d.join(format!("{name}.json")),serde_json::to_vec_pretty(&json!({"props":props,"model":model})).unwrap()).unwrap();
     }
    }
   }
  }
  eprintln!("MOVE2 cards={} ok={ok} err={err} slots={slots} worn={worn} parent_editable={editable} empty={empty} worn_null={null} move2_false={f} move2_true={t}",cards.len());
  eprintln!("MOVE2 cards_with_true={} [{}]",with_true.len(),with_true.join(" "));
  // Liveness, so that each zero above says which zero it is. **`slots` is not one of them**: it counts
  // the 0..20 loop, which runs whatever the catalogue holds, so `slots=2020` is true even when nothing
  // resolved (measured, first version of this gate, 2026-12-08). `worn` is the one with teeth.
  assert!(ok>0,"no card annotated: every count above would be the instrument, not the data");
  assert!(items>0,"the item catalogue is empty for root {}: nothing can be worn, so move2_* says nothing",root.display());
  assert!(worn>0,"no slot resolved a worn accessory (catalog_items={items}): move2_* is the instrument, not the data");
  assert_eq!(empty+null+f+t,slots,"the four categories must account for every slot, or they are not a split of it");
  assert_eq!(null+f+t,worn,"a slot carries the move2 key exactly when a worn item resolved (model_flags.rs:96-98)");
 }
 #[test]
 fn head_texture_commit_preserves_live_state_and_rejects_geometry(){
  let path=c001();let path=path.as_path();if !path.ok_exists(){return;}
  let mut source=crate::oklib::open_test_card(path,0).unwrap();
  let mut live=crate::session::OkSession::from_cache_bytes(&source.to_cache_bytes().unwrap()).unwrap();
  // C001 wears a Pushup garment, on purpose: the opened card keeps raw sliders plus `pushup`, the cache round-trip
  // keeps the pushed sliders and no `pushup`, so this test walks head_texture_changes' Pushup path. Keep a Pushup card.
  assert!(source.pushup.is_some()&&live.pushup.is_none()&&source.shape_body!=live.shape_body,"C001 must exercise the Pushup comparison");
  assert_eq!(source.shaping_body(&source.shape_body),live.shaping_body(&live.shape_body));
  let index=source.parts.iter().position(|p|p.name.to_ascii_lowercase().contains("mayuge")).unwrap();
  source.parts[index].png=Some(vec![11,22,33]);
  live.anim_time=42.;let uv=live.parts[index].uvs[0];live.parts[index].uvs[0]=[0.123,0.456];
  let indices=live.head_texture_changes(&source).unwrap();assert_eq!(indices,vec![index]);
  live.copy_head_textures(&source,&indices);assert_eq!(live.parts[index].png,source.parts[index].png);
  assert_eq!(live.anim_time,42.);assert_eq!(live.parts[index].uvs[0],[0.123,0.456]);assert_ne!(uv,live.parts[index].uvs[0]);
  source.parts[index].rest_positions[0][0]+=0.1;
  assert!(live.head_texture_changes(&source).is_err());
  assert_eq!(live.parts[index].png,Some(vec![11,22,33]));
 }
 #[test]
 fn head_texture_rejects_transparency_change_on_opaque_main_alpha(){
  let path=c001();let path=path.as_path();
  let mut live=crate::oklib::open_test_card(path,0).unwrap();
  let index=live.parts.iter().position(|p|p.role=="head"&&p.shader_kind==11).unwrap();
  let opaque=crate::unity::solid_png([1.;4],1,1).unwrap();
  let transparent=crate::unity::solid_png([1.,1.,1.,0.],1,1).unwrap();
  live.parts[index].png=Some(opaque.clone());
  live.parts[index].source_material.as_mut().unwrap().floats.insert("_OKNativeAlphaOpaque".into(),1.);
  let mut source=crate::session::OkSession::from_cache_bytes(&live.to_cache_bytes().unwrap()).unwrap();
  source.parts[index].png=Some(transparent.clone());
  assert!(live.head_texture_changes(&source).is_err());
  let mut delta=crate::session::HeadTextureDelta{part_count:live.parts.len(),shape_body:live.shape_body.clone(),shape_face:live.shape_face.clone(),
   parts:vec![crate::session::HeadTextureDeltaPart{index,name:live.parts[index].name.clone(),shader_kind:11,png:transparent,
    runtime_textures:live.parts[index].runtime_textures.clone(),eye_textures:None}]};
  assert!(live.apply_head_texture_delta(&delta).is_err());assert_eq!(live.parts[index].png.as_ref(),Some(&opaque));
  delta.parts[0].png=crate::unity::solid_png([0.4,0.6,0.8,1.],1,1).unwrap();
  live.apply_head_texture_delta(&delta).unwrap();
  assert_eq!(live.parts[index].shader_textures.get("_MainTex"),Some(&delta.parts[0].png));
 }
 #[test]
 #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
 fn restoring_legacy_appearance_sources_preserves_current_editor_modifiers(){
  let root=&crate::test_support::game_path("");
  let path=c001();let path=path.as_path();if !root.ok_exists()||!path.ok_exists(){return;}
  let raw=crate::gamefs::read(path).unwrap();let before=blocks_from_card(&raw).unwrap();
  let current=crate::editor_mods::decode(before.get("KKEx").map(Vec::as_slice).unwrap_or(&[])).unwrap();
  let restored=original_metadata(root,Path::new(crate::test_support::project_path!("Saved/AppearanceEditor/cache")),&raw).unwrap().unwrap();
  let after=crate::editor_mods::decode(&restored).unwrap();
  assert_eq!(serde_json::to_value(&current).unwrap(),serde_json::to_value(&after).unwrap());
  assert!(decode(&restored).unwrap().as_map().unwrap().len()>before.get("KKEx").and_then(|v|decode(v).ok()).and_then(|v|v.as_map().map(Vec::len)).unwrap_or(0));
 }

 /// B4 (2026-12-21): a new accessory in an empty slot was saved with `parentKey=""` -- the reader drew it on the
 /// list's bone, the card said nothing. The maker writes the list's `Parent` back (ChaControl.cs 7027, 2407). And a
 /// slot that already has a parent keeps it ("keep parent", the maker's default). Negative half: the same write
 /// without settle_accessory_parent leaves the empty parent, so this test would catch the bug coming back.
 #[test]
 fn a_new_accessory_takes_its_list_parent_and_a_kept_one_stays(){
  let base=Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C001.png"));
  let Ok(original)=crate::gamefs::read(base) else{return};
  let paths=properties::list_paths(&original,0).unwrap();
  let field=|p:&[(String,String)],slot:usize,name:&str|p.iter().find(|(k,_)|*k==format!("accessory.parts.{slot}.{name}")).map(|(_,v)|v.trim_matches('"').to_string());
  let empty=(0..20).find(|s|field(&paths,*s,"type").as_deref()==Some("120")&&field(&paths,*s,"parentKey").as_deref()==Some("")).expect("C001 has an empty slot");
  let t=targets().into_iter().find(|t|t.key==format!("accessory{empty}_121")).unwrap();
  let item=Item{key:"b4".into(),guid:String::new(),source:String::new(),entry:crate::list::ListEntry{id:1,category_no:121,parent:"a_n_hair_pin".into(),..Default::default()}};
  let written=patch(&original,&t,Some(&item),0).unwrap();
  // Without the settle the slot has the item and no parent: the bug.
  assert_eq!(field(&properties::list_paths(&written,0).unwrap(),empty,"parentKey").as_deref(),Some(""));
  let settled=settle_accessory_parent(written,&t,&item,0).unwrap();
  assert_eq!(field(&properties::list_paths(&settled,0).unwrap(),empty,"parentKey").as_deref(),Some("a_n_hair_pin"));
  // A slot that holds a parent keeps it, whatever the new item's list says.
  let worn=(0..20).find(|s|field(&paths,*s,"type").as_deref()!=Some("120")&&field(&paths,*s,"parentKey").is_some_and(|p|!p.is_empty())).expect("C001 wears an accessory");
  let before=field(&paths,worn,"parentKey").unwrap();
  let t=targets().into_iter().find(|t|t.key==format!("accessory{worn}_121")).unwrap();
  let kept=settle_accessory_parent(patch(&original,&t,Some(&item),0).unwrap(),&t,&item,0).unwrap();
  assert_eq!(field(&properties::list_paths(&kept,0).unwrap(),worn,"parentKey").as_deref(),Some(before.as_str()));
 }
 #[test]
 #[ignore="installed legacy APNG display regression"]
 fn legacy_texture_edit_keeps_display_geometry(){
  let project=Path::new(crate::test_support::project_path!(""));let game=&crate::test_support::game_path("");
  let base=project.join("Content/CharacterCards/CrowdAPNG/C001.png");let original=crate::gamefs::read(&base).unwrap();
  let metadata=original_metadata(game,&project.join("Saved/AppearanceEditor/cache"),&original).unwrap();
  let t=targets().into_iter().find(|t|t.key=="eyebrow").unwrap();
  let item=Item{key:"audit".into(),guid:String::new(),source:String::new(),entry:crate::list::ListEntry{id:7,category_no:406,..Default::default()}};
  let raw=patch_with_metadata(&original,&t,Some(&item),0,metadata).unwrap();
  let dir=project.join("Saved/Tests/AppearanceSelectors20261010").join(format!("geometry-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&dir).unwrap();
  let output=dir.join("eyebrow.png");let request=json!({"action":"apply","card":base,"resources":project.join("Content/IndependentResources/v1"),"target":"eyebrow"});export_edited(game,&request,&raw,&output).unwrap();
  let count=crate::card::parse_card_bytes_mode(&raw,0,false).unwrap().coordinate_count;
  for outfit in 0..count{
   let before=crate::portable::load_outfit(&base,outfit as i32).unwrap();let after=crate::portable::load_outfit(&output,outfit as i32).unwrap();
   assert_eq!(before.parts.len(),after.parts.len());
   for(a,b)in before.parts.iter().zip(&after.parts){
    assert_eq!(a.name,b.name);assert_eq!(a.rest_positions,b.rest_positions,"rest outfit={outfit} part={}",a.name);
    assert_eq!(a.positions,b.positions,"display outfit={outfit} part={}",a.name);
    assert_eq!(a.render_visible,b.render_visible);
   }
  }
  fs::write(dir.join("acceptance.json"),serde_json::to_vec_pretty(&json!({"valid":true,"outfits":count,"posed_geometry_preserved":true})).unwrap()).unwrap();
  eprintln!("legacy display geometry parity report {}",dir.display());
 }
 #[test]
 fn extended_overlay_matches_full_tree_for_every_target(){
  let row=|material:&str,property:&str|Value::Map(vec![("ObjectType".into(),4.into()),("MaterialName".into(),material.into()),("Property".into(),property.into())]);
  let lists=encode(&Value::Array(vec![row("cf_m_hitomi_00","_overtex1"),row("cf_m_hitomi_00","_overtex2"),row("cf_m_mayuge_00","_MainTex"),row("cf_m_nose_00","_DetailMask")])).unwrap();
  let data=Value::Map(vec![("TextureDictionary".into(),Value::Binary(vec![73;1024*1024])),
   ("MaterialTexturePropertyList".into(),Value::Binary(lists.clone())),
   ("MaterialTexturePropertyList".into(),Value::Binary(encode(&Value::Array(vec![row("cf_m_sirome_00","_MainTex")])).unwrap())),
   ("unknown".into(),Value::Ext(7,vec![9;1024]))]);
  let root=Value::Map(vec![("opaque.plugin".into(),Value::Binary(vec![51;1024*1024])),
   ("KK_Plugins.MaterialEditor".into(),Value::Array(vec![42.into(),data.clone(),"retained extra".into()])),
   ("Other.MaterialEditor".into(),data),
   ("EC.Core.Sideloader.UniversalAutoResolver".into(),Value::Array(vec![1.into(),Value::Map(vec![("info".into(),Value::Array(Vec::new()))])]))]);
  let bytes=encode(&root).unwrap();
  for target in targets(){
   let mut expected=decode(&bytes).unwrap();resolver_value(&mut expected,&target.property,None).unwrap();clear_material_conflicts_value(&mut expected,&target,2).unwrap();
   assert_eq!(patch_extended_data(&bytes,&target.property,None,&target,2).unwrap(),encode(&expected).unwrap(),"{}",target.key);
  }
  let target=targets().remove(2);let raw=encode(&Value::Map(vec![("opaque".into(),Value::Binary(vec![1;1024]))])).unwrap();
  let mut expected=decode(&raw).unwrap();resolver_value(&mut expected,&target.property,None).unwrap();
  assert_eq!(patch_extended_data(&raw,&target.property,None,&target,0).unwrap(),encode(&expected).unwrap());
  assert_eq!(patch_extended_data(&[],&target.property,None,&target,0).unwrap(),resolver(&[],&target.property,None).unwrap());
 }
 #[test]
 fn upper_highlight_type_clears_native_overtex1_without_removing_lower(){
  let row=|property:&str|Value::Map(vec![("ObjectType".into(),4.into()),("MaterialName".into(),"cf_m_hitomi_00".into()),("Property".into(),property.into())]);
  let rows=Value::Array(vec![row("_overtex1"),row("_overtex2"),row("_MainTex")]);
  let plugin=Value::Map(vec![("MaterialTexturePropertyList".into(),Value::Binary(encode(&rows).unwrap()))]);
  let root=Value::Map(vec![("KK_Plugins.MaterialEditor".into(),Value::Array(vec![1.into(),plugin]))]);
  let t=targets().into_iter().find(|t|t.key=="eye_hi_up").unwrap();
  let mut result=decode(&clear_material_conflicts(&encode(&root).unwrap(),&t,0).unwrap()).unwrap();
  let Value::Map(map)=&mut result else{panic!()};let Value::Array(plugin)=&mut map[0].1 else{panic!()};
  let rows=decode(at(&mut plugin[1],"MaterialTexturePropertyList").unwrap().as_slice().unwrap()).unwrap();
  assert_eq!(rows.as_array().unwrap().len(),2);
  for name in ["_overtex2","_MainTex"]{assert!(rows.as_array().unwrap().iter().any(|v|v.as_map().unwrap().iter().any(|(k,v)|k.as_str()==Some("Property")&&v.as_str()==Some(name))));}
 }
 #[test]
 fn eye_gradient_lookup_does_not_use_the_other_eyes_mod(){
  let path=c001();let path=path.as_path();if !path.ok_exists(){return;}
  let mut card=crate::card::parse_card_bytes_mode(&crate::gamefs::read(path).unwrap(),0,false).unwrap();
  card.resolves=vec![crate::card::ResolveInfo{mod_id:"other.eye.mod".into(),slot:999,local_slot:1,property:"ChaFileFace.PupilGradient2".into(),category_no:409,name:"right only".into(),migrated_from:None,slot_before_migration:None, by_number: false}];
  let mut vanilla=crate::list::ChaListCatalog::default();vanilla.insert_all(vec![crate::list::ListEntry{category_no:409,id:1,name:"vanilla left".into(),..Default::default()}]);
  let resolved=crate::face_detail_entry_for_property(&vanilla,&Default::default(),&card,&Default::default(),409,1,Some("ChaFileFace.PupilGradient1")).unwrap();
  assert_eq!(resolved.name,"vanilla left");
 }
 /// A preset row as the catalogue gives it: the four positions (`PosX`/`PosY`/`Rot`/`Scale`) and, for body paint,
 /// the slider ranges (`CenterX`/`MoveX`, `CenterY`/`MoveY`, `CenterScale`/`AddScale`, `body_paint::limits`).
 fn preset_entry(category:i32)->crate::list::ListEntry{
  let extra=[("PosX","0.25"),("PosY","-0.1"),("Rot","15"),("Scale","0.8"),("CenterX","0"),("MoveX","0.5"),
   ("CenterY","0"),("MoveY","0.5"),("CenterScale","1"),("AddScale","0.5")]
   .into_iter().map(|(k,v)|(k.to_owned(),v.to_owned())).collect();
  crate::list::ListEntry{id:17,category_no:category,extra,..Default::default()}
 }
 /// Every selector patches and resets its own field -- **each kind by its own contract**. An image selector takes
 /// any row of its category and can be reset to none. A *position preset* (`block == "Preset"`: the mole and the
 /// face/body paint layouts, added to `targets()` on 2026-12-21) is a different thing: it writes the catalogue's
 /// position columns, so a row without them must be refused, and it has no "none" -- the original's maker always
 /// has one selected -- so a reset must be refused too. This test predates the presets and fed them the
 /// image-selector fixture (a row with no columns, then a reset), which fails for the right reason; it now checks
 /// both of those refusals *and* that a row carrying the columns patches, parses and is idempotent.
 #[test]
 fn every_image_selector_patches_and_resets_its_own_field(){
  let path=c001();let path=path.as_path();
  if !path.ok_exists(){return;}
  let original=crate::gamefs::read(path).unwrap();let mut failures=Vec::new();let mut checked=0;let mut presets=0;
  for t in targets(){
   if t.block=="Preset"{
    presets+=1;
    let bare=Item{key:"audit".into(),guid:String::new(),source:String::new(),entry:crate::list::ListEntry{id:17,category_no:t.category,..Default::default()}};
    if patch(&original,&t,Some(&bare),0).is_ok(){failures.push(format!("{}: a preset row with no position columns was accepted",t.key));}
    if patch(&original,&t,None,0).is_ok(){failures.push(format!("{}: a position preset was reset to none",t.key));}
    let item=Item{key:"audit".into(),guid:String::new(),source:String::new(),entry:preset_entry(t.category)};
    match patch(&original,&t,Some(&item),0){
     Err(error)=>failures.push(format!("{} (preset with its columns): {error}",t.key)),
     Ok(bytes)=>{
      if let Err(error)=crate::card::parse_card_bytes_mode(&bytes,0,false){failures.push(format!("{}: {error}",t.key));}
      let repeated=patch(&bytes,&t,Some(&item),0).unwrap();
      assert_eq!(blocks_from_card(&bytes).unwrap(),blocks_from_card(&repeated).unwrap(),"saved verification is not idempotent: {}",t.key);
      checked+=1;
     }
    }
    continue;
   }
   let item=Item{key:"audit".into(),guid:String::new(),source:String::new(),entry:crate::list::ListEntry{id:17,category_no:t.category,..Default::default()}};
   for selected in [Some(&item),None]{
    match patch(&original,&t,selected,0){
     Err(error)=>failures.push(format!("{} reset={}: {error}",t.key,selected.is_none())),
     Ok(bytes)=>{
      if let Err(error)=crate::card::parse_card_bytes_mode(&bytes,0,false){failures.push(format!("{}: {error}",t.key));}
      let repeated=patch(&bytes,&t,selected,0).unwrap();
      assert_eq!(blocks_from_card(&bytes).unwrap(),blocks_from_card(&repeated).unwrap(),"saved verification is not idempotent: {}",t.key);
      checked+=1;
     }
    }
   }
  }
  eprintln!("image selector field transactions checked={checked} presets={presets}");
  assert!(presets>0,"no position preset reached this test, so its arm checks nothing");
  assert!(failures.is_empty(),"{}",failures.join("\n"));
 }
 #[test]
 #[ignore="installed catalog sequential ten-selection metadata audit; not renderer acceptance"]
 fn installed_catalog_ten_per_type_sequential_metadata(){
  let project=Path::new(crate::test_support::project_path!(""));let root=&crate::test_support::game_path("");
  let base=project.join("Content/CharacterCards/CrowdAPNG/C001.png");
  let cache=project.join("Saved/AppearanceEditor/cache");
  let original=crate::gamefs::read(&base).unwrap();let mut blocks=blocks_from_card(&original).unwrap();
  if let Some(metadata)=original_metadata(root,&cache,&original).unwrap(){blocks.insert("KKEx".into(),metadata);}
  // Carry the result into the next click and next type, exactly as the editor
  // does. This catches resolver/coordinate interactions across transactions.
  // Resource extraction and render timing are explicitly outside this audit.
  let mut current=write_blocks(&original,blocks).unwrap();
  let types=extra::targets_for(&blocks_from_card(&current).unwrap(),0).unwrap();
  let items=catalog(root,&cache).unwrap();let mut rows=Vec::new();let mut count=0;
  let output=project.join("Saved/Tests/AppearanceSelectors20261010/ten-per-type-metadata.json");
  for (type_index,t) in types.iter().enumerate(){
   let selected=items.iter().filter(|i|i.entry.category_no==t.category).take(10).collect::<Vec<_>>();
   let available=items.iter().filter(|i|i.entry.category_no==t.category).count();
   let mut cases=Vec::new();
   for (selection_index,item) in selected.iter().enumerate(){
    assert!(item.source.is_empty()||!item.guid.is_empty(),"unselectable source type={} item={}",t.key,item.key);
    let started=std::time::Instant::now();
    current=patch(&current,t,Some(item),0).unwrap_or_else(|e|panic!("{} / {}: {e}",t.key,item.key));
    crate::card::parse_card_bytes_mode(&current,0,false).unwrap();
    let actual=blocks_from_card(&current).unwrap();
    let expected=blocks_from_card(&patch(&current,t,Some(item),0).unwrap()).unwrap();
    assert_eq!(actual,expected,"saved source mismatch: {} / {}",t.key,item.key);
    cases.push(json!({"selection_index":selection_index,"item":item.key,"source":item.source,
     "saved_field_and_source_verified":true,"metadata_transaction_ms":started.elapsed().as_secs_f64()*1000.}));count+=1;
   }
   rows.push(json!({"target_index":type_index,"target":t.key,"category":t.category,"available":available,"cases":cases}));
   fs::write(&output,serde_json::to_vec_pretty(&json!({"data_layer_only":true,"renderer_verified":false,
    "complete":type_index+1==types.len(),"target_count":types.len(),"case_count":count,"types":rows})).unwrap()).unwrap();
  }
  eprintln!("sequential catalog metadata targets={} cases={count}; no renderer/timing acceptance claimed",types.len());
 }
 #[test]
 #[ignore="installed native eye highlight and RT parity"]
 fn eye_highlight_delta_matches_native_source(){
  let project=Path::new(crate::test_support::project_path!(""));let game=&crate::test_support::game_path("");
  let base=project.join("Content/CharacterCards/CrowdAPNG/C001.png");let original=crate::gamefs::read(&base).unwrap();
  let metadata=original_metadata(game,&project.join("Saved/AppearanceEditor/cache"),&original).unwrap();
  let t=targets().into_iter().find(|t|t.key=="eye_hi_down").unwrap();
  let item=Item{key:"audit".into(),guid:String::new(),source:String::new(),entry:crate::list::ListEntry{id:5,category_no:411,..Default::default()}};
  let raw=patch_with_metadata(&original,&t,Some(&item),0,metadata).unwrap();
  let dir=project.join("Saved/Tests/AppearanceSelectors20261010").join(format!("eye-native-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&dir).unwrap();
  let output=dir.join("delta.png");let resources=project.join("Content/IndependentResources/v1");
  let request=json!({"action":"apply","card":base,"resources":resources,"target":"eye_hi_down"});
  export_edited(game,&request,&raw,&output).unwrap();
  let receipt:J=serde_json::from_slice(&crate::gamefs::read(output.with_extension("verified.json")).unwrap()).unwrap();
  assert_eq!(receipt["geometry_rebuilt"],false,"eye delta fell back to full rebuild");
  let source=dir.join("delta.source.png");let full=dir.join("full.png");crate::portable::shared(game,&source,&resources,&full).unwrap();
  let count=crate::card::parse_card_bytes_mode(&raw,0,false).unwrap().coordinate_count;
  for outfit in 0..count {
   let a=crate::portable::load_outfit(&output,outfit as i32).unwrap();let b=crate::portable::load_outfit(&full,outfit as i32).unwrap();
   let eyes=a.parts.iter().filter(|p|p.name.to_ascii_lowercase().contains("hitomi")&&p.name.contains("02")).collect::<Vec<_>>();
   assert!(!eyes.is_empty());
   for eye in eyes {let native=b.parts.iter().find(|p|p.name==eye.name).unwrap();
    assert_eq!(eye.png,native.png,"eye RT mismatch outfit={outfit} part={}",eye.name);
    assert_eq!(eye.eye_draw.as_ref().map(|e|&e.textures),native.eye_draw.as_ref().map(|e|&e.textures),"eye highlights mismatch outfit={outfit} part={}",eye.name);
    assert_eq!(eye.eye_draw.as_ref().map(|e|&e.raw_uvs),native.eye_draw.as_ref().map(|e|&e.raw_uvs),"eye UV changed outfit={outfit} part={}",eye.name);
   }
  }
  fs::write(dir.join("acceptance.json"),serde_json::to_vec_pretty(&json!({"valid":true,"outfits":count,"native_eye_rt_and_highlights_match":true,"receipt":receipt})).unwrap()).unwrap();
  eprintln!("eye highlight native parity report {}",dir.display());
 }
 #[test]
 #[ignore="installed source/APNG parity; set OK_APPEARANCE_NATIVE_BASELINE"]
 fn head_texture_delta_matches_full_source_for_every_outfit(){
  let game=&crate::test_support::game_path("");
  let project=Path::new(crate::test_support::project_path!(""));
  let base=project.join("Saved/AppearanceEditor/F2CC7DA14D83469B0813EFBEBA4A4AD2.input.png");
  let native=PathBuf::from(std::env::var("OK_APPEARANCE_NATIVE_BASELINE").unwrap());
  let original=crate::gamefs::read(&base).unwrap();let cache=project.join("Saved/AppearanceEditor/cache");
  let t=targets().into_iter().find(|t|t.key=="eyebrow").unwrap();
  let metadata=original_metadata(game,&cache,&original).unwrap();
  let item=Item{key:"audit".into(),guid:String::new(),source:String::new(),entry:crate::list::ListEntry{id:7,category_no:406,..Default::default()}};
  let raw=patch_with_metadata(&original,&t,Some(&item),0,metadata).unwrap();
  let dir=project.join("Saved/Tests/AppearanceSelectors20261010").join(format!("delta-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));fs::create_dir_all(&dir).unwrap();
  let output=dir.join("eyebrow.png");let request=json!({"action":"apply","card":base,"resources":project.join("Content/IndependentResources/v1"),"target":"eyebrow"});
  let started=std::time::Instant::now();export_edited(game,&request,&raw,&output).unwrap();
  let receipt:J=serde_json::from_slice(&crate::gamefs::read(output.with_extension("verified.json")).unwrap()).unwrap();
  assert_eq!(receipt["outfits_rebuilt"],0,"fast path not exercised");
  let info=crate::card::parse_card_bytes_mode(&raw,0,false).unwrap();
  let mut rows=Vec::new();
  for outfit in 0..info.coordinate_count{
   let before=crate::portable::load_outfit(&base,outfit as i32).unwrap();
   let delta=crate::portable::load_outfit(&output,outfit as i32).unwrap();
   let full=crate::portable::load_outfit(&native,outfit as i32).unwrap();
   assert_eq!(delta.parts.len(),before.parts.len());
   let mut changed=0;
   for(a,b)in before.parts.iter().zip(&delta.parts){
    assert_eq!(a.name,b.name);assert_eq!(a.rest_positions,b.rest_positions);assert_eq!(a.weights,b.weights);assert_eq!(a.bind_poses,b.bind_poses);
    if a.name.to_ascii_lowercase().contains("mayuge"){
     let expected=full.parts.iter().find(|p|p.name==a.name).unwrap();assert_eq!(b.png,expected.png,"native parity outfit={outfit} part={}",b.name);
     assert_ne!(a.png,b.png);changed+=1;
    }else{assert_eq!(a.png,b.png,"unrelated texture changed: {}",a.name);}
   }
   assert!(changed>0);rows.push(json!({"outfit":outfit,"native_texture_parity":true,"unrelated_geometry_and_textures_preserved":true}));
  }
  fs::write(dir.join("acceptance.json"),serde_json::to_vec_pretty(&json!({"valid":true,"elapsed_seconds":started.elapsed().as_secs_f64(),"receipt":receipt,"outfits":rows})).unwrap()).unwrap();
  eprintln!("head texture parity report {}",dir.display());
 }
 #[test]#[ignore="local normal-hair position diagnosis; requires OK_TEST_EDITED_CARD"]
 fn diagnose_unedited_wig_bounds(){
  for name in [crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png").to_string(),std::env::var("OK_TEST_EDITED_CARD").unwrap()]{
   let mut s=crate::portable::load_outfit(Path::new(&name),0).unwrap();let anchor=crate::bone_world(s.body_skel.as_ref(),s.head_skel.as_ref(),"a_n_headtop");eprintln!("ANCHOR {anchor:?}");for index in 0..s.parts.len(){if s.parts[index].name.contains("爱莉希雅"){let mut hash=[0u8;32];unsafe{crate::ffi::ok_part_skin_source_hash_v2(&mut s,index as i32,hash.as_mut_ptr());}eprintln!("WIG_SOURCE {}",hash.iter().map(|b|format!("{b:02x}")).collect::<String>());}}let info=crate::card::parse_card(Path::new(&name)).unwrap();eprintln!("CARD {name} parent0={} parent1={} abmx={}",info.accessory[0].parent_key,info.accessory[1].parent_key,s.abm.len());
   for p in s.parts.iter().filter(|p|p.name.contains("爱莉希雅")){for(label,positions)in [("rest",&p.rest_positions),("posed",&p.positions)]{let mut lo=[f32::INFINITY;3];let mut hi=[f32::NEG_INFINITY;3];for v in positions{for k in 0..3{lo[k]=lo[k].min(v[k]);hi[k]=hi[k].max(v[k]);}}eprintln!("WIG {} {label} {:?} {:?} parent={:?}",p.name,lo,hi,p.parent_bone);}}
  }
 }
 #[test]#[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]fn empty_extra_slot_reuses_every_outfit_and_keeps_wig_binding(){
  let base=Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png"));if !base.ok_exists(){return;}
  let original=crate::gamefs::read(base).unwrap();let mut blocks=blocks_from_card(&original).unwrap();
  let root=&crate::test_support::game_path("");let cache=Path::new(crate::test_support::project_path!("Saved/AppearanceEditor/cache"));
  if let Some(metadata)=original_metadata(root,cache,&original).unwrap(){blocks.insert("KKEx".into(),metadata);}
  let before_raw=write_blocks(&original,blocks.clone()).unwrap();let before=crate::card::parse_card_bytes_mode(&before_raw,0,false).unwrap();
  extra::append(&mut blocks,0).unwrap();let raw=write_blocks(&original,blocks).unwrap();
  let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
  let output=PathBuf::from(format!("{}/../../Saved/Tests/editor-empty-slot-{stamp}.png",env!("CARGO_MANIFEST_DIR")));
  let report=crate::portable::reuse_card_snapshot(&raw,base,&output).unwrap().unwrap();assert_eq!(report["outfits_rebuilt"],0);
  let bytes=crate::gamefs::read(&output).unwrap();let(_,a)=crate::portable::png_snapshot(&original).unwrap();let(_,b)=crate::portable::png_snapshot(&bytes).unwrap();assert_eq!(&original[a.unwrap()],&bytes[b.unwrap()]);
  let after=crate::card::parse_card_bytes_mode(&bytes,0,false).unwrap();assert_eq!(after.accessory.len(),before.accessory.len()+1);assert_eq!(after.accessory[0].parent_key,before.accessory[0].parent_key);for(a,b)in after.accessory[0].add_move.iter().zip(&before.accessory[0].add_move){assert_eq!(a.pos,b.pos);assert_eq!(a.rot,b.rot);assert_eq!(a.scale,b.scale);}assert_eq!(after.shape_body,before.shape_body);assert_eq!(after.coordinate_count,before.coordinate_count);
  for index in 1..before.coordinate_count{let unchanged=crate::card::parse_card_bytes_mode(&bytes,index as i32,false).unwrap();let old=crate::card::parse_card_bytes_mode(&before_raw,index as i32,false).unwrap();assert_eq!(unchanged.accessory.len(),old.accessory.len());}
 }
 #[test]fn duplicate_guid_catalog_uses_the_runtime_resolver_source(){
  let item=|guid:&str,path:&str|Item{key:path.into(),guid:guid.into(),source:path.into(),entry:Default::default()};let mut items=vec![item("",""),item("mod.test","C:/Mods/active.zipmod"),item("mod.test","C:/Mods/inactive.zipmod"),item("mod.other","C:/Mods/other.zipmod")];
  let index=std::collections::HashMap::from([("mod.test".into(),PathBuf::from("c:/mods/active.zipmod")),("mod.other".into(),PathBuf::from("C:/Mods/other.zipmod"))]);retain_active_sources(&mut items,&index);assert_eq!(items.len(),3);assert!(!items.iter().any(|i|i.source.contains("inactive")));assert!(items.iter().any(|i|i.guid=="mod.other"));
 }
 #[test]fn material_reset_scopes_keep_other_slots_and_highlights(){
  let row=|material:&str,prop:&str|Value::Map(vec![("ObjectType".into(),4.into()),("MaterialName".into(),material.into()),("Property".into(),prop.into())]);
  let rows=Value::Array(vec![row("cf_m_eyeline_00_up","MainTex"),row("cf_m_eyeline_00_down","MainTex"),row("cf_m_eyeline_low","MainTex"),row("cf_m_body","MainTex"),row("cf_m_eyeline_00_up","OverTex")]);
  let data=Value::Map(vec![("MaterialTexturePropertyList".into(),Value::Binary(encode(&rows).unwrap()))]);let root=Value::Map(vec![("KK_Plugins.MaterialEditor".into(),Value::Array(vec![1.into(),data]))]);
  let t=targets().into_iter().find(|t|t.key=="eyeline_up").unwrap();let mut decoded=decode(&clear_material_conflicts(&encode(&root).unwrap(),&t,0).unwrap()).unwrap();let Value::Map(map)=&mut decoded else{panic!()};let Value::Array(plugin)=&mut map[0].1 else{panic!()};let raw=at(&mut plugin[1],"MaterialTexturePropertyList").unwrap().as_slice().unwrap();let result=decode(raw).unwrap();assert_eq!(result.as_array().unwrap().len(),3);for name in ["cf_m_eyeline_00_down","cf_m_eyeline_low","cf_m_body"]{assert!(result.as_array().unwrap().iter().any(|v|v.as_map().unwrap().iter().any(|(k,v)|k.as_str()==Some("MaterialName")&&v.as_str()==Some(name))));}
 }
 #[test]fn fused_extended_patch_preserves_serialized_result_for_all_targets(){
  let row=|material:&str,prop:&str|Value::Map(vec![("ObjectType".into(),4.into()),("MaterialName".into(),material.into()),("Property".into(),prop.into())]);
  let properties=Value::Binary(encode(&Value::Array(vec![row("cf_m_eyeline_00_up","MainTex"),row("cf_m_hitomi","OverTex1"),row("cf_m_hitomi","OverTex2"),row("cf_m_body","MainTex")])).unwrap());
  let root=encode(&Value::Map(vec![("unknown.plugin".into(),Value::Binary(vec![7;65537])),("KK_Plugins.MaterialEditor".into(),Value::Array(vec![1.into(),Value::Map(vec![("MaterialTexturePropertyList".into(),properties),("opaqueTextureDictionary".into(),Value::Binary(vec![9;131073]))])]))])).unwrap();
  for t in targets(){
   let mut entry=crate::list::ListEntry::default();entry.id=17;entry.category_no=t.category;entry.name="source".into();
   let item=Item{key:"test".into(),guid:"test.mod".into(),source:"test.zipmod".into(),entry};
   let property=if t.block=="Custom"{t.property.clone()}else{format!("outfit2.{}",t.property)};
   for selection in [None,Some(&item)]{
    let old=clear_material_conflicts(&resolver(&root,&property,selection).unwrap(),&t,2).unwrap();
    let fused=patch_extended_data(&root,&property,selection,&t,2).unwrap();
    assert_eq!(fused,old,"{} changed serialized metadata",t.key);
   }
  }
 }
 #[test]fn registry_unique_and_covers_original_surfaces(){let t=targets();let keys=t.iter().map(|t|&t.key).collect::<std::collections::HashSet<_>>();assert_eq!(keys.len(),t.len());for category in [100,101,102,103,104,105,112,121,130,200,212,400,401,406,408,409,412,413,420,421,422,423,424,430,431,433]{assert!(t.iter().any(|t|t.category==category));}}
 #[test]fn every_target_has_real_card_field(){let p=Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png"));if !p.ok_exists(){return;}let original=crate::gamefs::read(p).unwrap();let mut errors=Vec::new();for t in targets(){
  let preset=(t.block=="Preset").then(||Item{key:"preset-test".into(),guid:String::new(),source:String::new(),entry:crate::list::ListEntry{
   category_no:t.category,extra:[("PosX","0.2"),("PosY","0.7"),("Rot","0.3"),("Scale","0.8")].into_iter()
    .map(|(key,value)|(key.into(),value.into())).collect(),..Default::default()}});
  if let Err(e)=patch(&original,&t,preset.as_ref(),0){errors.push(format!("{}: {e}",t.key));}
 }assert!(errors.is_empty(),"{}",errors.join("\n"));}
 #[test]fn resolver_preserves_other_mods_and_unknown_data(){for key in ["com.bepis.sideloader.universalautoresolver","EC.Core.Sideloader.UniversalAutoResolver"]{let row=Value::Map(vec![("Property".into(),"untouched.property".into()),("ModID".into(),"other.mod".into())]);let v=Value::Map(vec![("unknown.plugin".into(),Value::Binary(vec![1,2,3])),(key.into(),Value::Array(vec![1.into(),Value::Map(vec![("info".into(),Value::Array(vec![Value::Binary(encode(&row).unwrap())]))])]))]);let result=decode(&resolver(&encode(&v).unwrap(),"ChaFileFace.eyebrowId",None).unwrap()).unwrap();assert_eq!(v,result);}}
 #[test]#[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]fn sprite_atlas_reads_distinct_original_thumbnails(){let p=&crate::test_support::game_path("/abdata/chara/thumb/mt_eyebrow_00.unity3d");if !p.ok_exists(){return;}let bytes=crate::gamefs::read(p).unwrap();let a=crate::unity::sprite_png_from_ref(&bytes,"thumb_mayuge_000").expect("first sprite");let b=crate::unity::sprite_png_from_ref(&bytes,"thumb_mayuge_001").expect("second sprite");assert_ne!(a,b);let image=crate::teximg::load_from_memory(&a).unwrap();assert!(image.width()>=100&&image.height()>=100);}
 #[test]fn wrapped_custom_body_and_accessory_reset(){let t=targets().into_iter().find(|t|t.key=="body_detail").unwrap();let v=Value::Map(vec![("body".into(),Value::Map(vec![("detailId".into(),9.into())]))]);let b=encode(&v).unwrap();let mut wrapped=(b.len() as u32).to_le_bytes().to_vec();wrapped.extend(b);let result=custom(&wrapped,&t,2).unwrap();let mut decoded=decode(&result[4..]).unwrap();assert_eq!(at(&mut decoded,"body.detailId").unwrap().as_i64(),Some(2));
 let t=targets().into_iter().find(|t|t.key=="accessory0_123").unwrap();let c=Value::Map(Vec::new());let a=Value::Map(vec![("parts".into(),Value::Array(vec![Value::Map(vec![("id".into(),88.into()),("type".into(),123.into()),("unknown".into(),"keep".into())])]))]);let mut raw=Vec::new();for v in [&c,&a]{let b=encode(v).unwrap();raw.extend((b.len() as u32).to_le_bytes());raw.extend(b);}raw.push(0);let b=encode(&c).unwrap();raw.extend((b.len() as u32).to_le_bytes());raw.extend(b);let result=coordinate(&encode(&Value::Array(vec![Value::Binary(raw)])).unwrap(),&t,0,0,true,false).unwrap();let v=decode(&result).unwrap();let b=v.as_array().unwrap()[0].as_slice().unwrap();let n=u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;let p=4+n;let n=u32::from_le_bytes(b[p..p+4].try_into().unwrap()) as usize;let mut a=decode(&b[p+4..p+4+n]).unwrap();assert_eq!(at(&mut a,"parts.0.type").unwrap().as_i64(),Some(120));assert_eq!(at(&mut a,"parts.0.unknown").unwrap().as_str(),Some("keep"));}
 #[test]fn new_top_starts_at_sleeve_zero_and_hide_hair_accessory_drops_parent(){
  // One outfit: clothes (top id 5, sleeve 2), accessory (slot 0: id 88 type 123 parent a_n_head), makeup.
  let c=Value::Map(vec![("parts".into(),Value::Array(vec![Value::Map(vec![("id".into(),5.into()),("sleevesType".into(),2.into())])]))]);
  let a=Value::Map(vec![("parts".into(),Value::Array(vec![Value::Map(vec![("id".into(),88.into()),("type".into(),123.into()),("parentKey".into(),"a_n_head".into())])]))]);
  let mut raw=Vec::new();for v in [&c,&a]{let b=encode(v).unwrap();raw.extend((b.len() as u32).to_le_bytes());raw.extend(b);}raw.push(0);let b=encode(&c).unwrap();raw.extend((b.len() as u32).to_le_bytes());raw.extend(b);
  let outfit=encode(&Value::Array(vec![Value::Binary(raw)])).unwrap();
  let read=|bytes:&[u8],section:usize,path:&str|->Value{let v=decode(bytes).unwrap();let Value::Array(o)=v else{panic!()};let Value::Binary(bin)=&o[0] else{panic!()};let mut pos=0;for i in 0..=section{let n=u32::from_le_bytes(bin[pos..pos+4].try_into().unwrap()) as usize;if i==section{let mut d=decode(&bin[pos+4..pos+4+n]).unwrap();return at(&mut d,path).unwrap().clone();}pos+=4+n;}unreachable!()};
  let top=targets().into_iter().find(|t|t.section=="clothes"&&t.path=="parts.0.id").unwrap();
  assert_eq!(read(&coordinate(&outfit,&top,6,0,false,false).unwrap(),0,"parts.0.sleevesType").as_i64(),Some(0));
  // Reapplying the worn top keeps the sleeve type (verify must stay idempotent).
  assert_eq!(read(&coordinate(&outfit,&top,5,0,false,false).unwrap(),0,"parts.0.sleevesType").as_i64(),Some(2));
  let acc=targets().into_iter().find(|t|t.key=="accessory0_123").unwrap();
  assert_eq!(read(&coordinate(&outfit,&acc,89,0,false,true).unwrap(),1,"parts.0.parentKey").as_str(),Some(""));
  assert_eq!(read(&coordinate(&outfit,&acc,89,0,false,false).unwrap(),1,"parts.0.parentKey").as_str(),Some("a_n_head"));
  assert_eq!(read(&coordinate(&outfit,&acc,88,0,false,true).unwrap(),1,"parts.0.parentKey").as_str(),Some("a_n_head"));
 }
 #[test]fn top_sub_parts_follow_change_clothes_top_parts(){
  // Not a sailor／jacket: all three slots 0, whatever was there.
  assert_eq!(top_sub_parts_plan(0,[true,true,true]),[Some(0);3]);
  // A sailor keeps the parts its list has and falls back to topPartsDefaultId row 0 (0,0,1) for the others.
  assert_eq!(top_sub_parts_plan(1,[true,false,false]),[None,Some(0),Some(1)]);
  // A jacket: row 1 (0,1,1).
  assert_eq!(top_sub_parts_plan(2,[false,false,true]),[Some(0),Some(1),None]);
  assert_eq!(top_sub_parts_plan(2,[true;3]),[None;3]);
 }
 // An ignored game oracle, not an early `return`: a test that returns when its data is missing prints "ok" exactly like
 // one that ran and passed, so nobody sees it was skipped (the first run of this test, 2026-11-19, was such a pass).
 // Ignored shows up as ignored; run with `OK_TEST_GAME_ROOT=<game> cargo test -- --ignored`, and missing data fails.
 #[test]#[ignore="game oracle: needs OK_TEST_GAME_ROOT (catalog) and Content/CharacterCards/CrowdAPNG/C000.png"]
 fn reapplying_the_worn_top_writes_nothing_more(){
  // apply must not quietly change a card: the worn top again leaves the card as `patch` alone would (no sub-part
  // settling).
  let root=&crate::test_support::game_path("");let p=Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png"));
  assert!(root.ok_exists(),"OK_TEST_GAME_ROOT is not set or does not exist: {}",root.display());assert!(p.ok_exists(),"missing local card {}",p.display());
  let cache=Path::new(crate::test_support::project_path!("Saved/AppearanceEditor/cache"));fs::create_dir_all(cache).unwrap();
  let items=catalog(root,cache).unwrap();let original=crate::gamefs::read(p).unwrap();
  let t=targets().into_iter().find(|t|t.key=="clothes0").unwrap();
  let sel=current_selection(&original,0,std::slice::from_ref(&t),&items).unwrap();
  let key=sel["clothes0"]["item"].as_str().expect("C000's outfit 0 top is not in the catalog: pick another card");let worn=items.iter().find(|i|i.key==key).unwrap();
  assert_eq!(apply_item(&original,&t,Some(worn),0,None,&items).unwrap(),patch(&original,&t,Some(worn),0).unwrap());
 }
 #[test]fn parent_outside_the_known_list_is_marked_not_refused(){
  let parents:J=serde_json::from_str(include_str!("../data/editor_accessory_parents.json")).unwrap();
  let mut rows=vec![json!({"kind":"parent","value":"a_n_head"}),json!({"kind":"parent","value":""}),json!({"kind":"parent","value":"a_n_plugin_added_bone"})];
  mark_unknown_parents(&mut rows,&parents);
  assert!(rows[0].get("out_of_range").is_none());assert!(rows[1].get("out_of_range").is_none());assert_eq!(rows[2]["out_of_range"],true);
 }
 #[test]fn accessory_parent_reverse_pairs_are_symmetric(){
  // `reverse` mirrors ChaAccessoryDefine.GetReverseParent (18 pairs; `a_n_hair_pin` pairs with `a_n_hair_pin_R`).
  let parents:J=serde_json::from_str(include_str!("../data/editor_accessory_parents.json")).unwrap();
  let rows=parents.as_array().unwrap();let rev=|k:&str|rows.iter().find(|r|r["key"]==k).and_then(|r|r["reverse"].as_str()).map(str::to_string);
  let pairs:Vec<_>=rows.iter().filter_map(|r|Some((r["key"].as_str()?.to_string(),r["reverse"].as_str()?.to_string()))).collect();
  // 36 before the body joints of 痛点 §8a(i) (34 of the 36 added names come in L/R pairs: the two spine bones do not).
  assert_eq!(pairs.len(),70);
  for (k,r) in &pairs {assert_eq!(rev(r).as_deref(),Some(k.as_str()),"{k} -> {r}");}
  assert_eq!(rev("a_n_hair_pin").as_deref(),Some("a_n_hair_pin_R"));assert_eq!(rev("a_n_hair_pin_R").as_deref(),Some("a_n_hair_pin"));assert_eq!(rev("a_n_head"),None);
  // Swapping `_L`／`_R` in the string is not the mapping: it leaves the left hair pin (no `_L`) unchanged.
  let naive=|k:&str|if k.ends_with("_L"){format!("{}_R",&k[..k.len()-2])}else if k.ends_with("_R"){format!("{}_L",&k[..k.len()-2])}else{k.to_string()};
  assert_ne!(naive("a_n_hair_pin"),rev("a_n_hair_pin").unwrap());assert_ne!(naive("a_n_hair_pin_R"),rev("a_n_hair_pin_R").unwrap());
 }
 #[test]fn legacy_portable_restores_exact_original_mod_metadata(){let root=&crate::test_support::game_path("");let p=Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png"));if !root.ok_exists()||!p.ok_exists(){return;}let bytes=crate::gamefs::read(p).unwrap();let cache=Path::new(crate::test_support::project_path!("Saved/AppearanceEditor/cache"));fs::create_dir_all(cache).unwrap();let metadata=original_metadata(root,cache,&bytes).unwrap().expect("legacy metadata restored");let t=targets().into_iter().find(|t|t.key=="eyebrow").unwrap();let result=patch_with_metadata(&bytes,&t,None,0,Some(metadata)).unwrap();let card=crate::card::parse_card_bytes_mode(&result,0,false).unwrap();assert!(card.resolves.len()>10,"original mod references missing");assert!(!card.me_tex.keys().any(|k|k.3.contains("mayuge")&&k.4=="maintex"),"old eyebrow texture override survived");assert!(card.me_tex.keys().any(|k|k.3.contains("body")),"unrelated body textures were removed");assert_eq!(card.eyebrow_id,0);let data=blocks_from_card(&result).unwrap();let kkex=decode(&data["KKEx"]).unwrap();assert!(kkex.as_map().unwrap().iter().any(|(k,_)|k.as_str()==Some(PROVENANCE)));}
 #[test]fn patch_preserves_other_blocks_and_values(){let path=Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png"));if !path.ok_exists(){return;}let original=crate::gamefs::read(path).unwrap();let before=crate::card::parse_card_bytes_mode(&original,0,false).unwrap();let t=targets().into_iter().find(|t|t.key=="eyebrow").unwrap();let item=Item{key:"test".into(),guid:String::new(),source:String::new(),entry:crate::list::ListEntry{id:3,category_no:406,..Default::default()}};let patched=patch(&original,&t,Some(&item),0).unwrap();let after=crate::card::parse_card_bytes_mode(&patched,0,false).unwrap();assert_eq!(after.eyebrow_id,3);assert_eq!(after.shape_face,before.shape_face);assert_eq!(after.shape_body,before.shape_body);assert_eq!(after.clothes_ids,before.clothes_ids);assert_eq!(after.hair_ids,before.hair_ids);assert_eq!(after.pupil_ids,before.pupil_ids);}
}

#[cfg(test)]
mod label_id_tests {
 use super::*;
 /// Every `label_id` (and every argument that is itself an id) a target carries, in all three tables.
 #[test]
 fn every_target_label_id_is_in_all_three_tables(){
  let tables=crate::tr::ids_under("reader.appearance.");
  let mut asked=std::collections::BTreeSet::new();
  let mut all=targets();
  // The MoreAccessories slots get their own id, which plain `targets()` never reaches.
  all.push({let mut t=targets().into_iter().find(|t|t.key=="accessory0_121").unwrap();
   t.label_id="reader.appearance.accessory_extra".into();t});
  all.push({let mut t=targets().into_iter().find(|t|t.key=="accessory0_121").unwrap();
   t.label_id="reader.appearance.accessory_slot".into();t});
  all.push({let mut t=targets().into_iter().find(|t|t.key=="accessory0_121").unwrap();
   t.label_id="reader.appearance.accessory_slot_extra".into();t});
  for t in &all {
   asked.insert(t.label_id.clone());
   for (_,v) in &t.label_args {if let Some(s)=v.as_str(){if s.starts_with("reader."){asked.insert(s.to_string());}}}
   assert!(!t.label.is_empty(),"{} has no fallback label",t.key);
  }
  for (lang,have) in &tables {
   for id in &asked {assert!(have.contains(id),"{lang} has no {id}");}
  }
  // No check the other way round here: `[reader.appearance]` also holds the picker's own buttons and notices,
  // which the reader asks for itself. The property words have a section of their own, so that side checks both.
 }
}

/// Why `--appearance`'s report path must not be written to, if it must not. The two arguments are
/// `<request JSON> <report JSON>`, and on 2026-11-28 a `--appearance overlays <card>` -- `overlays` read as the
/// request, the card as the report -- overwrote `Content/CharacterCards/StreetHeroines/alice.png` and `megumin.png`
/// with a 72-byte error object (Docs/ERROR_LOG.md). Character cards are not in version control, so there is nothing
/// to check out. The report is JSON: a path that names a picture, or that lives among the cards, is a mistake, and
/// so is an existing file that begins with a PNG signature.
pub fn refuse_report_path(path: &std::path::Path) -> Option<String> {
    let says = |why: &str| Some(format!("--appearance writes its report here and would overwrite {}: {why}. \
        Its two arguments are <request JSON> <report JSON>; write the report under Saved/.", path.display()));
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if matches!(ext.as_str(), "png" | "apng" | "jpg" | "jpeg") { return says("that is a picture, not a report") }
    if path.components().any(|c| c.as_os_str().eq_ignore_ascii_case("CharacterCards")) {
        return says("it is inside CharacterCards, where the character cards live");
    }
    let mut head = [0u8; 8];
    if std::fs::File::open(path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head)).is_ok()
        && head == *b"\x89PNG\r\n\x1a\n" { return says("the file already there is a PNG") }
    None
}

#[cfg(test)]
mod report_path_tests {
    use std::path::Path;
    #[test]
    fn a_card_is_never_taken_for_the_report_to_write() {
        // What actually happened: the card's own path in the report slot.
        assert!(super::refuse_report_path(Path::new("Content/CharacterCards/StreetHeroines/alice.png")).is_some());
        // Either reason alone is enough: a picture anywhere, and anything inside CharacterCards.
        assert!(super::refuse_report_path(Path::new("Saved/whatever.png")).is_some());
        assert!(super::refuse_report_path(Path::new("Content/CharacterCards/notes.json")).is_some());
        assert!(super::refuse_report_path(Path::new("content/charactercards/x.json")).is_some(), "the check ignores case");
        // An ordinary report path is left alone, whether or not it exists yet.
        assert!(super::refuse_report_path(Path::new("Saved/Reports/appearance.json")).is_none());
        // An existing PNG under another name is still refused (the third reason: what is already there).
        let dir = std::env::temp_dir().join("ok-report-path-test");
        let _ = std::fs::create_dir_all(&dir);
        let card = dir.join("looks-like-a-report.json");
        std::fs::write(&card, b"\x89PNG\r\n\x1a\nrest of a card").unwrap();
        assert!(super::refuse_report_path(&card).is_some(), "an existing PNG is refused whatever it is called");
        let plain = dir.join("real-report.json");
        std::fs::write(&plain, b"{\"valid\":true}").unwrap();
        assert!(super::refuse_report_path(&plain).is_none(), "an existing JSON report is overwritten as before");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// **The number of items is a number that gets said.** Before this, a root whose `abdata/` and `mods/` are both
/// there but answer with nothing came back `valid:true` with `items: []`, and not one line anywhere carried that
/// zero: the reader drew every picker page blank, the CLI printed only `sql mods entries=0`, and the reader's own
/// four-case check cannot see this case at all (it asks whether the two folders exist, not whether they answered).
/// Measured on 2026-12-16 with a shell root (`abdata/list/characustom/` and `mods/` both present and empty):
/// report 170,943 bytes, `items: []`, 22 stderr lines and none of them about the catalogue.
///
/// Arms (each run and its message read): drop the `items.is_empty()` branch so the healthy wording is used for an
/// empty catalogue -> `the zero says what it read`, left has no `nothing to pick`; count `guids` over all items
/// instead of the modded ones -> `only the mods are counted by guid`, left 2 right 1.
#[cfg(test)]
mod catalog_line_tests {
    use super::*;
    fn row(id: i32, guid: &str) -> Item {
        Item { key: format!("k{id}"), guid: guid.into(), source: String::new(),
            entry: crate::list::ListEntry { category_no: 122, id, name: format!("n{id}"), ..Default::default() } }
    }
    #[test]
    fn the_item_count_is_a_number_that_gets_said() {
        let root = std::path::Path::new("X:/NoGame");
        // Something to pick: the breakdown is what tells "the game is there" from "the mods are not".
        let line = catalog_line(root, &[row(1, ""), row(2, "a.mod"), row(3, "A.MOD"), row(4, "b.mod")]);
        assert!(line.contains("items=4"), "{line}");
        assert!(line.contains("original=1"), "{line}");
        assert!(line.contains("zipmod=3"), "{line}");
        assert!(line.contains("guids=2"), "only the mods are counted by guid, and case is one guid: {line}");
        // Nothing to pick: the zero itself, plus the two things it read -- that pair is what separates a root that
        // is not a game folder from a game folder whose mods are simply not installed.
        let zero = catalog_line(root, &[]);
        assert!(zero.contains("items=0"), "{zero}");
        assert!(zero.contains("nothing to pick"), "the zero says what it read: {zero}");
        assert!(zero.contains("characustom entries=0") && zero.contains("zipmods=0"), "{zero}");
        assert!(zero.contains("X:/NoGame") || zero.contains("X:\\NoGame"), "the root is named: {zero}");
    }
}
/// How many of the picker's items get their picture, category by category: a row that names a thumbnail must give one.
/// `OK_THUMB_SAMPLE` items of each category (default 12, spread evenly over it; 0 = all), the misses written to
/// `OK_THUMB_MISSES`. Reverse: read the archive's bundle with `zipmod_bundle_named` in `thumb_png`.
///   OK_TEST_GAME_ROOT=<game> cargo test --release --lib -- --ignored --nocapture picker_items_that_name_a_picture
#[cfg(test)]#[test]#[ignore="game oracle: reads the original installation and its mods (set OK_TEST_GAME_ROOT)"]
fn picker_items_that_name_a_picture_have_one(){
 use rayon::prelude::*;
 let root=PathBuf::from(crate::test_support::game_path(""));
 let cache=crate::repo_root().join("Saved/AppearanceEditor/cache");
 let items=catalog(&root,&cache).unwrap();
 let sample=std::env::var("OK_THUMB_SAMPLE").ok().and_then(|v|v.parse::<usize>().ok()).unwrap_or(12);
 let mut groups:BTreeMap<i32,Vec<&Item>>=BTreeMap::new();
 for item in items.iter() {groups.entry(item.entry.category_no).or_default().push(item);}
 let _outside=crate::oklib::outside_opens_scope();
 let (mut named,mut got,mut misses)=(0,0,Vec::new());
 eprintln!("category total sampled named got");
 for (category,group) in &groups {
  let step=if sample==0 {1} else {group.len().div_ceil(sample)};
  let picked:Vec<&Item>=group.iter().copied().step_by(step.max(1)).collect();
  let read:Vec<(bool,bool)>=picked.par_iter().map(|item|{let _outside=crate::oklib::outside_opens_scope();
   (thumb_source(item).is_some(),thumb_png(&root,item).is_some())}).collect();
  let (n,g)=(read.iter().filter(|r|r.0).count(),read.iter().filter(|r|r.1).count());
  eprintln!("THUMB {category} {} {} {n} {g}",group.len(),picked.len());
  named+=n;got+=g;
  misses.extend(picked.iter().zip(&read).filter(|(_,r)|r.0&&!r.1).map(|(i,_)|format!("{category}\t{}\t{}\t{}\t{}",i.entry.name,i.entry.info("ThumbAB"),i.entry.info("ThumbTex"),i.source)));
 }
 if let Ok(path)=std::env::var("OK_THUMB_MISSES") {fs::write(path,misses.join("\n")).unwrap();}
 eprintln!("THUMB all named {named} got {got}");
 // (What is left names a bundle or a picture its archive does not have: blank in the original too.)
 assert!(got*100>=named*95,"{} of {named} items that name a picture have none:\n{}",named-got,misses.iter().take(40).cloned().collect::<Vec<_>>().join("\n"));
}
