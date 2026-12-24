#[allow(unused_imports)] use crate::gamefs::GamePath as _;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[path="mods_migration_cache.rs"]
mod migration_cache;

/// One zipmod bundle read once for every thread (each used to read and keep its own copy). Owned bytes are
/// bounded (`zip_ab_limits`); mapped stored entries cost no private memory.
type ZipAbCache = (HashMap<(PathBuf, String), Option<Arc<(String, crate::unity::SourceBytes)>>>, usize);
static ZIP_AB_CACHE: std::sync::Mutex<Option<ZipAbCache>> = std::sync::Mutex::new(None);
/// Bundles being read (zipmod_one_unity3d_arc): a second asker waits for the first read.
static ZIP_AB_LOADING: std::sync::LazyLock<std::sync::Mutex<HashMap<(PathBuf, String), Arc<std::sync::Mutex<()>>>>> = std::sync::LazyLock::new(Default::default);
/// Past either limit bundles give way until the new one fits (zip_ab_cache_put). A conversion (a card pack being recorded) opens a card 42 times: at 256 MiB /
/// 128 entries it emptied twice a card (then the whole cache went), each time reading its zipmod bundles again (~0.3 s); it keeps 768 MiB / 1024
/// and empties the cache between cards. Other opens keep the smaller limits.
fn zip_ab_limits() -> (usize, usize) {
    if crate::oklib::recording_card_pack() { (768 << 20, 1024) } else { (256 << 20, 128) }
}

/// Between independent card opens (`unity::release_bundle_caches`): the zipmod bundle cache.
pub(crate) fn clear_zip_bundle_cache() {
    *ZIP_AB_CACHE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn guid_cache_path(mods_dir: &Path) -> PathBuf {
    mods_dir.join(".ok_guid_index_v2.txt")
}

/// Native MigrateData gives StripAll precedence over individual/MigrateAll
/// rules, even when the old GUID is still installed. Preserve the saved numeric
/// fields and let normal compatibility resolution select the internal list.
fn strip_all_manifest(xml:&str)->Vec<String> {
    strip_all_manifest_for_game(xml,false)
}

/// Whether a manifest's `<game>` list lets a generation load the archive. Sideloader skips an archive whose list
/// names none of its games (PlatformNotSupportedException, `me_shader_game_loads`); an **empty** list names no
/// game and is never skipped, so empty means "any", not "none".
///
/// One place for the two spelling lists. Three sites held their own copy (`strip_all_manifest_for_game`,
/// `migrate_all_manifest_for_game`, `accessories::me_shader_game_loads`) and a fourth was about to be written
/// with `こいかつ` for `koikatu party` -- a hand-written name list drifts, and a missing spelling here reads as
/// "this archive is for the other game" (2026-12-08).
pub(crate) fn manifest_games_allow(games: &[&str], kk: bool) -> bool {
    let allowed: &[&str] = if kk {
        &["koikatsu", "koikatu", "コイカツ", "koikatsu party", "koikatu party"]
    } else {
        &["koikatsu sunshine", "koikatu sunshine", "コイカツ sunshine"]
    };
    games.is_empty() || games.iter().any(|s| allowed.iter().any(|g| s.eq_ignore_ascii_case(g)))
}

fn strip_all_manifest_for_game(xml:&str,kk:bool)->Vec<String> {
    let Ok(doc)=roxmltree::Document::parse(xml) else{return vec![]};
    let root=doc.root_element();
    if root.tag_name().name()!="manifest"||root.attribute("schema-ver")!=Some("1"){return vec![];}
    let games:Vec<_>=root.children().filter(|n|n.has_tag_name("game"))
        .filter_map(|n|n.text()).map(str::trim).filter(|s|!s.is_empty()).collect();
    if !manifest_games_allow(&games,kk){return vec![];}
    root.children().filter(|n|n.has_tag_name("migrationInfo")).flat_map(|n|n.children())
        .filter(|n|n.has_tag_name("info")&&n.attribute("migrationType")==Some("StripAll"))
        .filter_map(|n|n.attribute("guidOld")).map(str::trim).filter(|s|!s.is_empty()).map(str::to_owned).collect()
}

/// Every migration an archive declares: `(guidOld, migrationType)`. The library's index carries these for the whole
/// tree, so that an open can tell a legacy id the installation migrates away (`kks.co_bra_00` is `StripAll`-ed by
/// `[KKS]KK_Backport_Compatibilty.zipmod`) from a mod that is really missing. Not the game filter of
/// `strip_all_manifest_for_game`: this is for saying what an unresolved id *is*, so both games' entries are listed.
/// One `<migrationInfo><info …>` with every field Sideloader reads. The index used to keep only
/// `(guidOld, migrationType)`, which is all `StripAll` needs; `Migrate` also needs the category and both ids, and
/// `MigrateAll` needs the new GUID, so an id a mod migrates read as "this mod is not installed" while the game
/// resolved it (2026-12-17: 871 entries over 75 archives, 780 of them of a kind we ignored).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MigrationEntry {
    pub kind: String,
    pub guid_old: String,
    /// Empty is allowed: Manifest.cs only requires it for `Migrate`, and Sideloader then does nothing at all,
    /// because its `Sideloader.GetManifest("")` is null (`UniversalAutoResolver.cs`). Do not read empty as "strip".
    pub guid_new: String,
    /// `-1` when the attribute is absent (only `Migrate` is required to carry them).
    pub category: i32,
    pub id_old: i32,
    pub id_new: i32,
}

pub(crate) fn migration_entries_from_zipmod(path:&Path)->Vec<MigrationEntry> {
    let mut out=Vec::new();
    for xml in zipmod_manifests(path).iter() {
        let Ok(doc)=roxmltree::Document::parse(xml) else{continue};
        let root=doc.root_element();
        if root.tag_name().name()!="manifest" {continue;}
        // The manifest's own GUID: a blank `guidNew` means THIS mod (`Manifest.cs` LoadMigrationInfo:
        // `if (NullCheck.IsNullOrWhiteSpace(text2)) text2 = GUID;`).
        let own_guid=root.children().find(|n|n.has_tag_name("guid")).and_then(|n|n.text()).map(str::trim).unwrap_or("").to_owned();
        for info in root.children().filter(|n|n.has_tag_name("migrationInfo")).flat_map(|n|n.children())
            .filter(|n|n.has_tag_name("info")) {
            let Some(old)=info.attribute("guidOld") else{continue};
            let old=old.trim();
            if old.is_empty() {continue;}
            let num=|name:&str| info.attribute(name).and_then(|v|v.trim().parse::<i32>().ok()).unwrap_or(-1);
            // The category is written as a number **or as its name** (`category="co_bra"`). Absent means "any", as
            // Sideloader has it; a name is resolved; a name nothing knows makes the entry **inert**, never "any" --
            // that fallback is what moved a gloves slot with a bra migration and lost her glove (list::category_no).
            let category=match info.attribute("category").map(str::trim).filter(|v|!v.is_empty()) {
                None=>-1,
                Some(v)=>match v.parse::<i32>().ok().or_else(||crate::list::category_no(v)) {
                    Some(c)=>c,
                    None=>{
                        eprintln!("ok-extract: migrationInfo category {v:?} in {} is neither a number nor a category \
                            name; that entry is ignored (applying it to every category is how a bra migration once \
                            moved a gloves slot)", path.display());
                        continue;
                    }
                },
            };
            out.push(MigrationEntry{
                // Sideloader's default when the attribute is missing (`Manifest.cs`).
                kind:info.attribute("migrationType").map(|k|k.trim().to_owned()).unwrap_or_else(||"Migrate".to_owned()),
                guid_old:old.to_owned(),
                // **A blank `guidNew` is the manifest's own GUID, not "nothing"** (`Manifest.cs:162-165`). We read it as
                // "migrates nothing" until 2026-12-22, and `com.DeathWeasel.AccessoryHairBack`'s
                // `<info category="ao_head" guidOld=".." idOld="498" idNew="1"/>` -- no guidNew -- never moved
                // KK_103523's back-hair accessory, which the game draws (`Migrating 498 -> com.DeathWeasel.AccessoryHairBack:1`).
                guid_new:info.attribute("guidNew").map(str::trim).filter(|g|!g.is_empty()).unwrap_or(&own_guid).to_owned(),
                category,
                id_old:num("idOld"),
                id_new:num("idNew"),
            });
        }
    }
    out
}

pub(crate) fn migrations_from_zipmod(path:&Path)->Vec<(String,String)> {
    let mut out=Vec::new();
    for xml in zipmod_manifests(path).iter() {
        let Ok(doc)=roxmltree::Document::parse(xml) else{continue};
        let root=doc.root_element();
        if root.tag_name().name()!="manifest" {continue;}
        for info in root.children().filter(|n|n.has_tag_name("migrationInfo")).flat_map(|n|n.children())
            .filter(|n|n.has_tag_name("info")) {
            let (Some(old),Some(kind))=(info.attribute("guidOld"),info.attribute("migrationType")) else{continue};
            let old=old.trim();
            if old.is_empty() {continue;}
            out.push((old.to_owned(),kind.trim().to_owned()));
        }
    }
    out
}

fn read_manifest(reader:&mut impl Read)->std::io::Result<String> {
    let mut bytes=Vec::new();reader.read_to_end(&mut bytes)?;
    let invalid=||std::io::Error::new(std::io::ErrorKind::InvalidData,"invalid manifest encoding");
    if bytes.starts_with(&[0xff,0xfe])||bytes.starts_with(&[0xfe,0xff]) {
        let little=bytes[0]==0xff;let data=&bytes[2..];
        if data.len()%2!=0 {return Err(invalid());}
        let units:Vec<u16>=data.chunks_exact(2).map(|b|if little {u16::from_le_bytes([b[0],b[1]])}else{u16::from_be_bytes([b[0],b[1]])}).collect();
        String::from_utf16(&units).map_err(|_|invalid())
    }else{
        let data=bytes.strip_prefix(&[0xef,0xbb,0xbf]).unwrap_or(&bytes);
        String::from_utf8(data.to_vec()).map_err(|_|invalid())
    }
}

fn strip_all_enabled(game:&Path)->bool {
    let config=crate::gamefs::read_to_string(game.join("BepInEx/config/com.bepis.bepinex.sideloader.cfg")).unwrap_or_default();
    !config.lines().filter_map(|line|line.split_once('=')).any(|(k,v)|k.trim()=="Migration enabled"&&v.trim().eq_ignore_ascii_case("false"))
}

pub(crate) fn prepare_strip_all_migrations(game:&Path) {
    if strip_all_enabled(game){let _=strip_all_guids(&game.join("mods"));}
}

pub(crate) fn apply_strip_all_migrations(game:&Path,card:&mut crate::card::CardInfo) {
    if !strip_all_enabled(game){return;}
    if card.resolves.is_empty(){return;}
    // An OK card's answer (tree_answers.rs): which of its GUIDs a StripAll migration removes, without the tree.
    let mut question:Vec<&str>=card.resolves.iter().map(|r|r.mod_id.trim()).collect();
    question.sort_unstable();question.dedup();
    let question=question.join("\n");
    let stripped:HashSet<String>=match crate::tree_answers::lookup_covered::<String>("strip-all",question.as_bytes()) {
        Some(answer)=>answer.into_iter().collect(),
        None if crate::tree_answers::unanswered("strip-all",question.as_bytes())=>HashSet::new(),
        None=>{
            let all=crate::okstrict::scanning(||strip_all_guids(&game.join("mods")));
            let mut answer:Vec<String>=question.split('\n').filter(|g|all.contains(*g)).map(str::to_owned).collect();
            answer.sort();
            crate::tree_answers::record("strip-all",question.as_bytes(),&answer);
            answer.into_iter().collect()
        }
    };
    card.resolves.retain(|r| {
        let keep=!stripped.contains(r.mod_id.trim());
        if !keep {eprintln!("ok-extract: native StripAll guid={} property={} slot={}",r.mod_id,r.property,r.slot);}
        keep
    });
    apply_guid_migrations(game,card);
}

/// `CompatibilityResolve`'s second step (`UniversalAutoResolver.cs:1231`), for the items a card stores with **no**
/// GUID at all: the original asks `TryGetResolutionInfo(id, property, category)`, which is "any installed mod
/// declaring that category and that original id", and wears what it finds.
///
/// Such an item is not rare and it is not harmless. `辉夜大小姐想让我告白 - 四宫辉夜.png` stores `408:7977` and
/// `408:7978` (her irises) and `412:9992` (her upper eyeline) as bare ids, and `[DEF] Kaguya Eye Set.zipmod`
/// (`8246asdf.Kaguya_eye`) is installed and declares exactly those three. With no answer the whole catalogue row is
/// missing, the textures resolve to nothing, and the renderer's stand-in for a missing texture is `T_black` at
/// alpha 1 -- so her eyes came out as two solid black blocks, not as "an eyeline is missing" (2026-12-17).
///
/// Three conditions, all read off the installed `KKS_Sideloader.dll` (decompiled 2026-12-17, not from memory):
///   ① an id the loaded lists already hold is left alone (`CompatibilityResolve`'s first line,
///      `if (Lists.InternalDataList[kv.Key.Category].ContainsKey(id)) return;`), so a vanilla id is never
///      redirected at a mod that happens to declare the same number. **`InternalDataList` is the game's own live
///      `dictListInfo`** (`Lists.cs` `LoadAllLists` takes the field itself) and mod lists are loaded into that same
///      dictionary -- but keyed by the row's id **after** resolution (`LoadListInternal`: `dictData[val.Id]`, and
///      `val.Id` was rewritten to `newSlot`). So a card's bare id is only ever held here by a VANILLA row, which is
///      why asking the vanilla catalogue alone is right for a low id as well, not only for a high one;
///   ② only an item with **no** ext record (or one whose GUID a `StripAll` emptied) comes here -- an item that
///      names a GUID which is not installed is a missing part to the original, never a search by id;
///   ③ the answer is the first of `_resolveInfoLookupSlot[slot]`, i.e. load order, i.e. manifest-GUID order
///      (`modsindex::list_slot_archive` does that part).
/// **No category is excluded and no id range is special** -- clothes and accessories go through it as much as the
/// face does. The original's lookup also compares `x.Property == property`, against the mod's own unprefixed
/// `CategoryProperty.ToString()` (`outfit<N>.` exists only in what a CARD stores, added at save time), so the
/// prefix is no reason for a category to stay out; `card::id_slots_all` notes where that comparison is narrower
/// than our own.
/// The resolve this writes is the same shape the card would have carried, so every later lookup -- meshes through
/// `lookup_entry`, textures through `catalog_texture_rows` -- finds the archive without knowing where it came from.
pub(crate) fn apply_compatibility_resolve(game:&Path,card:&mut crate::card::CardInfo) {
    // Opened as an older program opens it: another character for the memos that go by the card (`source_digest`).
    if crate::oklib::ids_left_unresolved() {card.source_digest^=0x0b5e_1d5a_5bef_07e5;return;}
    // An OK card's open answers from its own pack; asking the tree there is itself a gap. While CONVERTING a card
    // the tree is the game's, and the answer is recorded with everything else (`okLt` "compat", 2026-12-23), by category and
    // id alone: that is all the answer depends on, and an outfit keeps it when it is moved or worn by another card. A card
    // without such a record opens as it always did.
    if let Some(tree)=crate::oklib::pack_scope().and_then(|s|s.tree.clone()).filter(|t|t.keys().any(|(kind,_)|kind==COMPAT_ANSWER)) {
        for r in recorded_compatibility(card,&tree) {
            crate::tree_answers::record(COMPAT_ANSWER,&compat_key(r.category_no,r.slot_before_migration.unwrap_or(r.slot)),&(&r.mod_id,r.slot,r.slot_before_migration));
            eprintln!("ok-extract: CompatibilityResolve cat={} id={} -> {} property={} (the card's record)",r.category_no,r.slot,r.mod_id,r.property);
            card.resolves.push(r);
        }
        return;
    }
    if crate::okstrict::active().is_some() && !crate::okstrict::converting() {return;}
    // **`game` here can be the library**, not the installation: `extract_session_from_info` is given the library as
    // its root when a card is opened against one, and the mods tree is reached from it the way every other point
    // query reaches it -- `modsindex::effective_tree` maps the one to the other. A `mods.is_dir()` guard on the raw
    // path is therefore wrong, and it silently turned this whole step off for the card it was written for
    // (2026-12-17). The vanilla lists come from `root_for_card`, which does the same mapping for `abdata`.
    for (resolve,archive) in compatibility_resolves(game,card) {
        eprintln!("ok-extract: native CompatibilityResolve cat={} id={} -> {} property={} archive={}",
            resolve.category_no,resolve.slot,resolve.mod_id,resolve.property,archive.display());
        crate::tree_answers::record(COMPAT_ANSWER,&compat_key(resolve.category_no,resolve.slot_before_migration.unwrap_or(resolve.slot)),
            &(&resolve.mod_id,resolve.slot,resolve.slot_before_migration));
        card.resolves.push(resolve);
    }
}

/// The `okLt` question "which mod answers this id that has no GUID": (GUID, its id, the card's id when a migration moved it).
pub(crate) const COMPAT_ANSWER:&str="compat";
fn compat_key(category:i32,id:i32)->Vec<u8> {format!("{category} {id}").into_bytes()}
/// What the card's record says of its ids without a GUID, as `compatibility_resolves` said it when the card was made.
fn recorded_compatibility(card:&crate::card::CardInfo,tree:&crate::tree_answers::Table)->Vec<crate::card::ResolveInfo> {
    let mut out=Vec::new();
    for (_,category,id,property) in card.id_slots_all() {
        let Some((mod_id,slot,before))=tree.get(&(COMPAT_ANSWER.to_owned(),compat_key(category,id)))
            .and_then(|v|bincode::deserialize::<(String,i32,Option<i32>)>(v).ok()) else {continue};
        if slot_has_own_record(card,category,id,&property) {continue;}
        out.push(crate::card::ResolveInfo{mod_id,slot,local_slot:slot,property,category_no:category,name:String::new(),
            migrated_from:None,slot_before_migration:before,by_number:before.is_none()});
    }
    out
}

/// **The one place that decides what a `CompatibilityResolve` will use.** The resolve step pushes these and the
/// card's zipmod view (`oklib::card_zipmods`) holds their archives; computing it in two places is how the step came
/// to name a GUID whose archive the view then refused, which drops a part instead of falling back (2026-12-17).
/// Archives a compatibility resolve has named, so `gamefs::narrow_allows_archive` can say out loud when the view
/// refuses one of them: **that combination is always our bug**, never the card's -- we filled the GUID in and then
/// locked its file out, and what the player sees is a part drawn with no material or missing altogether.
static COMPAT_ARCHIVES:std::sync::Mutex<Option<std::collections::HashSet<String>>>=std::sync::Mutex::new(None);
pub(crate) fn note_compatibility_archive(path:&Path) {
    let key=crate::gamefs::normalize(path).to_ascii_lowercase();
    COMPAT_ARCHIVES.lock().unwrap_or_else(|e|e.into_inner()).get_or_insert_with(Default::default).insert(key);
}
pub(crate) fn is_compatibility_archive(normalized_lower:&str)->bool {
    COMPAT_ARCHIVES.lock().unwrap_or_else(|e|e.into_inner()).as_ref()
        .is_some_and(|set|set.contains(normalized_lower))
}

/// Condition ② of `compatibility_resolves`: whether the card carries its own record for this slot, so the slot is not
/// a bare id. An accessory asks the original's question exactly -- a record **of this property** with a GUID
/// (`ResolveStructure`, `UniversalAutoResolver.cs:1160-1174`); every other group keeps the category-and-id test.
pub(crate) fn slot_has_own_record(card:&crate::card::CardInfo,category:i32,id:i32,property:&str)->bool {
    if (121..=130).contains(&category) {
        card.resolves.iter().any(|r|r.property==property&&!r.mod_id.trim().is_empty())
    } else {
        card.resolves.iter().any(|r|r.category_no==category&&r.names_card_id(id))
    }
}

#[cfg(test)]
mod compat_record_tests {
    /// **An OK card's ids without a GUID are what its own record says**, whatever outfit they are in; one with a GUID of its own
    /// is left alone, and an id with no record stays bare. Reverse: drop the `slot_has_own_record` line, or key by property.
    #[test]
    fn an_ok_cards_record_answers_its_bare_ids() {
        let answer=|guid:&str,slot:i32,before:Option<i32>|bincode::serialize(&(guid,slot,before)).unwrap();
        let mut tree=crate::tree_answers::Table::new();
        tree.insert((super::COMPAT_ANSWER.into(),super::compat_key(101,500)),answer("yamadamod.nohairB",500,None));
        tree.insert((super::COMPAT_ANSWER.into(),super::compat_key(122,498)),answer("com.DeathWeasel.AccessoryHairBack",1,Some(498)));
        let mut card=crate::card::CardInfo::default();
        card.hair_ids=[500,7,0,0];card.outfit_index=3;
        card.accessory=vec![Default::default();2];
        for a in card.accessory.iter_mut() {a.type_id=122;a.id=498;}
        card.resolves=vec![crate::card::ResolveInfo{mod_id:"some.mod".into(),slot:498,local_slot:498,property:"outfit3.accessory0.ChaFileAccessory.PartsInfo.id".into(),
            category_no:122,name:String::new(),migrated_from:None,slot_before_migration:None, by_number: false}];
        let got:Vec<_>=super::recorded_compatibility(&card,&tree).into_iter().map(|r|(r.property,r.mod_id,r.slot,r.slot_before_migration,r.by_number)).collect();
        assert_eq!(got,[("ChaFileHair.HairBack".to_string(),"yamadamod.nohairB".to_string(),500,None,true),
            ("outfit3.accessory1.ChaFileAccessory.PartsInfo.id".to_string(),"com.DeathWeasel.AccessoryHairBack".to_string(),1,Some(498),false)]);
        assert!(super::recorded_compatibility(&card,&Default::default()).is_empty(),"a card without a record opens as it did");
    }

    /// **An accessory slot is bare unless ITS OWN property carries a GUID** (the original's `ResolveStructure`).
    /// Reverse: test the accessory with category and id instead of property -- the first case comes back "has a
    /// record" because another slot holds one of the same category and id.
    #[test]
    fn an_accessorys_record_is_the_one_for_its_own_property() {
        let r=|property:&str,guid:&str|crate::card::ResolveInfo{mod_id:guid.into(),slot:610,local_slot:610,
            property:property.into(),category_no:123,name:String::new(),migrated_from:None,slot_before_migration:None, by_number: false};
        let p0="outfit0.accessory0.ChaFileAccessory.PartsInfo.id";
        let p1="outfit0.accessory1.ChaFileAccessory.PartsInfo.id";
        let mut card=crate::card::CardInfo::default();
        card.resolves=vec![r(p1,"some.mod")];
        assert!(!super::slot_has_own_record(&card,123,610,p0),"another slot's record of the same id is not this slot's");
        assert!(super::slot_has_own_record(&card,123,610,p1),"this slot's own record with a GUID");
        card.resolves=vec![r(p0,"  ")];
        assert!(!super::slot_has_own_record(&card,123,610,p0),"a blank GUID goes on to CompatibilityResolve");
        // Faces, hair and clothes: unchanged, category and id.
        card.resolves=vec![crate::card::ResolveInfo{category_no:101,slot:990,local_slot:990,..r("x","g")}];
        assert!(super::slot_has_own_record(&card,101,990,"ChaFileHair.HairBack"));
    }
}

pub(crate) fn compatibility_resolves(game:&Path,card:&crate::card::CardInfo)
    -> Vec<(crate::card::ResolveInfo,std::path::PathBuf)> {
    let mods=game.join("mods");
    let root=crate::oklib::root_for_card(game,None);
    let vanilla=crate::list::load_characustom_dir_shared(&root.join("abdata/list/characustom"));
    // Every GUID this card names anywhere, for condition ③ below.
    let own:std::collections::HashSet<String>=
        card.resolves.iter().map(|r|r.mod_id.trim().to_ascii_lowercase()).filter(|g|!g.is_empty()).collect();
    let mut out=Vec::new();
    for (category,id,property) in card.bare_texture_slots() {
        // ①: the original's own lists answer it, so nothing is resolved.
        if vanilla.get(category,id).is_some() {continue;}
        // ②: an item that already has a resolve is not a bare id. **For an accessory this is the original's own test,
        // and nothing wider** (2026-12-22): `ResolveStructure` asks `extInfo.FirstOrDefault(x.Property == property)`
        // with the slot's full property (`outfit<N>.accessory<I>.ChaFileAccessory.PartsInfo.id`), and only a record
        // whose GUID is blank sends it on to `CompatibilityResolve` anyway (`UniversalAutoResolver.cs:1160-1174`). A
        // record of the same category and id in ANOTHER accessory slot is not this slot's record. Faces, hair and
        // clothes keep the category-and-id test they have shipped with (their stored property spellings are not all
        // the card's own, see `card::id_slots_all`).
        let accessory=(121..=130).contains(&category);
        if slot_has_own_record(card,category,id,&property) {continue;}
        // **No third condition.** One was tried and removed the same evening: "a mod the card itself names also
        // declares this id, so leave the slot alone". It was written for `RWBY - RubyRose`, whose five `hair_b`
        // meshes disappear when her bare 101/3045 is resolved -- and the diagnostic then said
        // `declarers=["TeaDrinkingIntensifies.PyraAccessories"] named-by-card=false`: her card names no declarer at
        // all, so the rule was answering a question that was not the one being asked. Whether those five meshes
        // SHOULD be there is not a thing a part count can settle: this very file records the mirror case, where a
        // slot that resolved to nothing fell back to the game's default id and **drew** five `cf_hair_idol_b_*`
        // back-hair meshes that did not belong (`ResolveInfo::slot_before_migration`, 拾光). That one needs the
        // picture, and guessing at it in code is how a wrong default becomes permanent.
        let declarers=crate::modsindex::list_slot_guids(&mods,category,id);
        // **Asked without the view's filter, on purpose** (`list_slot_archive_unfiltered`). The filtered query makes
        // the answer depend on whether this card's view is already up on this thread, and the view is built from
        // this answer -- so the same card resolved differently in the reader (winner chosen, file then refused) and
        // in a library-rooted open (`index=None`, nothing resolved). One answer, asked before the view exists and
        // again inside the open, has to be the same answer.
        let found=crate::modsindex::list_slot_archive_unfiltered(&mods,category,id);
        if std::env::var("OK_DIAG").is_ok() {
            let named_by_card=declarers.iter().any(|g|own.contains(&g.to_ascii_lowercase()));
            eprintln!("ok-extract: CompatibilityResolve ask cat={category} id={id} declarers={declarers:?} \
                named-by-card={named_by_card} index={:?}",found.as_ref().map(|(g,p)|(g,p.display().to_string())));
        }
        if let Some((guid,archive))=found {
            note_compatibility_archive(&archive);
            out.push((crate::card::ResolveInfo{
                mod_id:guid,slot:id,local_slot:id,property,category_no:category,name:String::new(),
                migrated_from:None,slot_before_migration:None,by_number:true},archive));
            continue;
        }
        // **No mod declares the id: the original's migration step** (`UniversalAutoResolver.cs:1252-1266`): the first
        // `Migrate` (load order) of this category's id, then the new GUID's row for the new id; if that GUID does not
        // declare it, nothing (the original logs and leaves the id). Accessories only for now, the scope the
        // coordinator decided (2026-12-22); the other groups' resolve stays what shipped.
        if !accessory {continue;}
        let Some((guid_new,id_new))=crate::modsindex::first_migration_of_id(&mods,category,id) else {continue};
        let Some((guid,archive))=crate::modsindex::list_slot_archive_of_guid(&mods,category,id_new,&guid_new) else {continue};
        note_compatibility_archive(&archive);
        out.push((crate::card::ResolveInfo{
            mod_id:guid,slot:id_new,local_slot:id_new,property,category_no:category,name:String::new(),
            migrated_from:None,slot_before_migration:Some(id), by_number: false},archive));
    }
    out
}

/// `Migrate` and `MigrateAll`, after `StripAll` and in the original's order (`UniversalAutoResolver.cs`
/// `ResolveStructure`'s migration block):
///   ① any `StripAll` for this GUID wins and the resolve is gone (done by the caller above);
///   ② a `Migrate` whose `category` and `idOld` match this slot rewrites **both** GUID and id, and returns;
///   ③ otherwise the first `MigrateAll` rewrites the GUID alone.
/// Both ② and ③ only fire when the NEW GUID is itself installed -- Sideloader guards each with
/// `if (Sideloader.GetManifest(item.GUIDNew) != null)`. **A blank `guidNew` in the manifest is that mod's own GUID**
/// (`Manifest.cs:162-165`), filled in where the entries are read (`migration_entries_from_zipmod`, and the index query
/// for an index written before 2026-12-22): `kks.backport.clothes`'s 78 blank rows move their GUIDs to
/// `kks.backport.clothes` itself. Until 2026-12-22 we read them as "migrates nothing", which was wrong.
pub(crate) fn apply_guid_migrations(game:&Path,card:&mut crate::card::CardInfo) {
    // An OK card's open migrates too, as the game does. It looked for a while as if it must not: once the shared
    // mods' listings became readable (`okstrict::library_listing`) the open could see
    // `Migrate ZMX008:71 -> ZMX008.co_bra.AltSlot:71` and `CrowdAPNG/C014` lost her left maid glove, which the pack
    // holds under `ZMX008`. **That was not migration being wrong at open time, it was one migration being applied to
    // the wrong category** -- `category="co_bra"` parsed as a number failed and read as "any category", so a bra
    // migration moved a gloves slot carrying the same id (`migration_entries_from_zipmod`, 2026-12-17). With the
    // category honoured, measured on the same three cards, migrating at open costs nothing and gains: C014 105 either
    // way, C083 35 -> 40 parts with no gaps. `OK_OKCARD_MIGRATE=0` turns it off, so one exe can be measured both ways.
    if crate::profile::var("OK_OKCARD_MIGRATE").as_deref()==Ok("0")
        && crate::okstrict::active().is_some() && !crate::okstrict::converting() {return;}
    if !strip_all_enabled(game) {return;}
    if card.resolves.is_empty() {return;}
    let mods=game.join("mods");
    for r in card.resolves.iter_mut() {
        let guid=r.mod_id.trim().to_owned();
        if guid.is_empty() {continue;}
        let entries=crate::modsindex::migration_entries(&mods,&guid);
        if entries.is_empty() {continue;}
        // A `StripAll` anywhere for this GUID means the caller already dropped it; nothing to migrate.
        if entries.iter().any(|m|m.kind.eq_ignore_ascii_case("StripAll")) {continue;}
        let installed=|g:&str| !g.is_empty() && crate::modsindex::guid_archive(&mods,g).is_some();
        match choose_migration(&entries,r.slot,r.category_no,installed) {
            chosen=>{migrate_one_resolve(r,chosen);}
        }
    }
}

/// Move one resolve as `MigrateData` moves one `ResolveInfo`; `true` when something moved. Split out so the move
/// itself -- which fields change and which are remembered -- can be tested without an installation.
pub(crate) fn migrate_one_resolve(r:&mut crate::card::ResolveInfo,chosen:Option<(&MigrationEntry,bool)>) -> bool {
    match chosen {
        Some((m,true))=>{
            eprintln!("ok-extract: native Migrate {}:{} -> {}:{} property={}",
                m.guid_old,m.id_old,m.guid_new,m.id_new,r.property);
            // Keep what the card wrote: questions about "the GUIDs this card names" must still be asked with
            // it, or every OK card naming a migrated mod stops opening (see `ResolveInfo::migrated_from`).
            r.migrated_from=Some(std::mem::replace(&mut r.mod_id,m.guid_new.clone()));
            // The card's own blocks still hold the old id; `names_card_id` is what lets them find this resolve.
            r.slot_before_migration=Some(std::mem::replace(&mut r.slot,m.id_new));
            true
        }
        Some((m,false))=>{
            eprintln!("ok-extract: native MigrateAll guid {} -> {} property={}",m.guid_old,m.guid_new,r.property);
            r.migrated_from=Some(std::mem::replace(&mut r.mod_id,m.guid_new.clone()));
            true
        }
        None=>false,
    }
}

/// **A migration whose new GUID this open cannot place is not made**, when the GUID the card wrote is placed. Sideloader migrates only
/// to a GUID whose manifest is loaded (UniversalAutoResolver.cs 1322/1332); an OK card made before a migration was known holds the part
/// under the GUID it wrote and has no answer for the new one. Clothes went back on their own since 2026-12-22 (C048/C049,
/// `unmigrated_placement`); hair did not: 拾光, klara, lan and others, whose back hair is `enimaroah.TwilekHead:990` (none at all),
/// got the game's default back hair instead, a brown cap above their own (2026-12-23). Done once here, for every kind of part and for
/// the list of what is missing. `OK_KEEP_UNPLACED_MIGRATIONS=1`: as before.
pub(crate) fn unmake_unplaced_migrations(card:&mut crate::card::CardInfo,index:&std::collections::HashMap<String,PathBuf>) {
    if crate::profile::var("OK_KEEP_UNPLACED_MIGRATIONS").as_deref()==Ok("1") {return;}
    for r in card.resolves.iter_mut() {
        let Some(old)=r.migrated_from.as_deref().filter(|g|!g.trim().is_empty()) else {continue;};
        if crate::guid_path(index,&r.mod_id).is_some()||crate::guid_path(index,old).is_none() {continue;}
        eprintln!("ok-extract: migration undone, {} is not in this open: {}:{} property={}",r.mod_id,old,r.slot_before_migration.unwrap_or(r.slot),r.property);
        r.mod_id=r.migrated_from.take().unwrap_or_default();
        if let Some(slot)=r.slot_before_migration.take() {r.slot=slot;}
    }
}

/// Which entry applies to one slot, and whether it moves the id too (`true` for `Migrate`). Split out so the rule
/// can be tested without an installation: the index lookup around it is plain SQL, the decision is the part that has
/// to match `UniversalAutoResolver.cs`.
pub(crate) fn choose_migration<'a>(entries:&'a [MigrationEntry],slot:i32,category:i32,installed:impl Fn(&str)->bool)
    -> Option<(&'a MigrationEntry,bool)> {
    if entries.iter().any(|m|m.kind.eq_ignore_ascii_case("StripAll")) {return None;}
    // **The empty-`guidNew` rule belongs here, not in the caller's `installed`.** Sideloader asks
    // `GetManifest(GUIDNew)`, and there is no manifest with an empty GUID, so such an entry moves nothing -- a test
    // that passed "everything is installed" migrated to the empty GUID until this check sat next to the rule.
    let usable=|m:&&MigrationEntry| !m.guid_new.trim().is_empty() && installed(m.guid_new.trim());
    // **Strict category equality, with no "any category" at all.** `MigrateData` filters
    // `x.IDOld == extResolve.Slot && x.Category == extResolve.CategoryNo` (UniversalAutoResolver.cs:1314 of this
    // installation's decompiled Sideloader) -- and `Manifest.cs` *requires* the attribute on a `Migrate`, throwing
    // "Category must be specified for migration." when it is absent, so an entry without one could never have loaded
    // in the game. This used to read `m.category < 0 || ...`, where -1 (an absent **or unparsable** attribute) meant
    // "every category": `category="co_bra"` failed to parse as a number and a bra migration moved a gloves slot
    // carrying the same id, losing C014's glove (2026-12-17). A category we cannot place therefore matches nothing.
    // `MigrateAll` and `StripAll` carry no category or ids at all (`Manifest.cs` builds them from the GUIDs alone),
    // so they are chosen by their own branches below and never lean on this.
    if let Some(m)=entries.iter().find(|m|m.kind.eq_ignore_ascii_case("Migrate")
        && m.id_old==slot && m.category==category && usable(m)) {
        return Some((m,true));
    }
    entries.iter().find(|m|m.kind.eq_ignore_ascii_case("MigrateAll")&&usable(m)).map(|m|(m,false))
}

pub(crate) fn strip_all_guids(mods:&Path)->Arc<HashSet<String>> {
    // A real directory keeps the watched cache (it sees same-size rewrites a size/time signature can miss). The OK
    // base library's recorded tree cannot be canonicalized or watched, so that cache never published and every
    // open rescanned all zipmods (~0.25 s); its archives cannot change while the library is active, so key it by
    // the zip list signature (and what a mounted card pack adds under mods/) instead.
    if mods.canonicalize().is_ok() {
        if let Some(archives)=crate::modsindex::strip_all_archives(mods) { return strip_all_guids_of(mods,&archives); }
        return migration_cache::get(mods,read_strip_all_guids);
    }
    use std::sync::Mutex;
    static MEMO: Mutex<Vec<(String, Arc<HashSet<String>>)>> = Mutex::new(Vec::new());
    let kk = mods.parent().is_some_and(crate::is_kk_installation);
    let key = format!("{}\n{:016x}\n{}\nkk={kk}", mods.display(), crate::list::zip_list_sig(mods), crate::oklib::mounted_pack_mods_identity());
    if let Some((_, hit)) = MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key) { return hit.clone(); }
    if std::env::var_os("OK_PROFILE").is_some() { eprintln!("ok-extract: MEMO miss strip_all key={}", key.replace('\n', " | ")); }
    let value = Arc::new(read_strip_all_guids(mods).0);
    let mut memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
    memo.retain(|(k, _)| *k != key);
    if memo.len() >= 8 { memo.remove(0); }
    memo.push((key, value.clone()));
    value
}

/// `strip_all_guids` when an index names the few archives that declare a StripAll: only those are read, by the same
/// rule. Reading the manifest of every archive instead ran for ~40 s behind the opens of a reader's first minutes
/// (the picker's warm-up, `appearance::catalog_cache::migrations_work`): each archive an open's gate refused also took a
/// backtrace, 5,645 of them in one run, and the cards opened meanwhile were slower for it (2026-12-22).
/// `physical_index_read`: a card opening on another thread hides nothing of this from us, as for the index itself.
fn strip_all_guids_of(mods:&Path,archives:&[PathBuf])->Arc<HashSet<String>> {
    use std::sync::Mutex;
    static MEMO:Mutex<Vec<(String,Arc<HashSet<String>>)>>=Mutex::new(Vec::new());
    let kk=mods.parent().is_some_and(crate::is_kk_installation);
    let mut key=format!("{} kk={kk}",mods.display());
    for p in archives {
        let m=std::fs::metadata(p).ok();
        key.push_str(&format!("\n{}|{}|{:?}",p.display(),m.as_ref().map_or(0,|m|m.len()),m.and_then(|m|m.modified().ok())));
    }
    if let Some((_,hit))=MEMO.lock().unwrap_or_else(|e|e.into_inner()).iter().find(|(k,_)|*k==key) {return hit.clone();}
    let value:HashSet<String>=crate::gamefs::physical_index_read(||archives.iter().flat_map(|p|zipmod_migrations(p,kk).0.strip_all).collect());
    let value=Arc::new(value);
    let mut memo=MEMO.lock().unwrap_or_else(|e|e.into_inner());
    if memo.len()>=8 {memo.remove(0);}
    memo.push((key,value.clone()));
    value
}

fn read_strip_all_guids(mods:&Path)->(HashSet<String>,bool) {let _spot=crate::profile::spot("read_strip_all_guids");
    let kk=mods.parent().is_some_and(crate::is_kk_installation);
    let mut stripped=HashSet::new();let mut complete=true;
    let paths=match collect_zipmods_checked(mods){Ok((paths,trackable))=>{complete&=trackable;paths},Err(_)=>{complete=false;Vec::new()}};
    for path in paths {
        let (m,ok)=zipmod_migrations_memo(&path,kk);
        stripped.extend(m.strip_all.iter().cloned());complete&=ok;
    }
    (stripped,complete)
}

/// One root manifest's migrations for this game: StripAll and MigrateAll `guidOld`s.
#[derive(Clone,Default)]
struct ZipMigrations {strip_all:Vec<String>,migrate_all:Vec<String>}

/// Read once per zip and process (both lists come from the same manifest read).
fn zipmod_migrations_memo(path:&Path,kk:bool)->(Arc<ZipMigrations>,bool) {
    // An archive refused at this moment is not remembered as empty (`gamefs::zip_memo`, 2026-12-21).
    let memo_kind=if kk{"migrations_kk"}else{"migrations"};
    crate::gamefs::zip_memo(memo_kind,path,||{let (m,ok)=zipmod_migrations(path,kk);(Arc::new(m),ok)})
}

/// One zipmod's migrations, and whether it could be read.
fn zipmod_migrations(path:&Path,kk:bool)->(ZipMigrations,bool) {
    let Some(mut zip) = crate::gamefs::open_zip(path) else{return (ZipMigrations::default(),false)};
    // Sideloader reads the root manifest, not arbitrary embedded manifests.
    let mut entry=match zip.by_name("manifest.xml") {Ok(entry)=>entry,Err(zip::result::ZipError::FileNotFound)=>return (ZipMigrations::default(),true),Err(_)=>return (ZipMigrations::default(),false)};
    match read_manifest(&mut entry) {
        Ok(xml)=>(ZipMigrations{strip_all:strip_all_manifest_for_game(&xml,kk),migrate_all:migrate_all_manifest_for_game(&xml,kk)},true),
        Err(error) if error.kind()==std::io::ErrorKind::InvalidData=>(ZipMigrations::default(),true),
        Err(_)=>(ZipMigrations::default(),false),
    }
}

/// The `MigrateAll` `guidOld`s of a manifest this game loads (same game filter as StripAll).
fn migrate_all_manifest_for_game(xml:&str,kk:bool)->Vec<String> {
    let Ok(doc)=roxmltree::Document::parse(xml) else{return vec![]};
    let root=doc.root_element();
    if root.tag_name().name()!="manifest"||root.attribute("schema-ver")!=Some("1"){return vec![];}
    let games:Vec<_>=root.children().filter(|n|n.has_tag_name("game"))
        .filter_map(|n|n.text()).map(str::trim).filter(|s|!s.is_empty()).collect();
    if !manifest_games_allow(&games,kk){return vec![];}
    root.children().filter(|n|n.has_tag_name("migrationInfo")).flat_map(|n|n.children())
        .filter(|n|n.has_tag_name("info")&&n.attribute("migrationType")==Some("MigrateAll"))
        .filter_map(|n|n.attribute("guidOld")).map(str::trim).filter(|s|!s.is_empty()).map(str::to_owned).collect()
}

/// Where the tree scan places a legacy id no archive declares itself: the first archive, in walk order, declaring
/// `MigrateAll` for it -- unless any archive `StripAll`s it (that wins, as in native MigrateData). The library's index
/// did this (`modsindex::migrated_archive`); the tree scan did not, so with a game root the same card wore the vanilla
/// item of that id instead (2026-12-02: `kks.trial.clothes`, MigrateAll-ed by `kks.backport.clothes.zipmod`, C046/C047).
/// `OK_TREE_MIGRATE_ALL=0` turns it off (the reverse test).
pub(crate) fn tree_migrated_archive(mods:&Path,guid:&str)->Option<PathBuf> {
    if std::env::var("OK_TREE_MIGRATE_ALL").ok().as_deref()==Some("0") {return None;}
    let kk=mods.parent().is_some_and(crate::is_kk_installation);
    let paths=collect_zipmods_checked(mods).map(|(p,_)|p).unwrap_or_default();
    let mut first=None;
    for path in paths {
        let (m,_)=zipmod_migrations_memo(&path,kk);
        if m.strip_all.iter().any(|g|g.eq_ignore_ascii_case(guid)) {return None;}
        if first.is_none()&&m.migrate_all.iter().any(|g|g.eq_ignore_ascii_case(guid)) {first=Some(path);}
    }
    first
}

#[cfg(test)]
mod manifest_text_tests {
    /// `[N3x7xp] Bikini Bottoms & Panties Projects G-02` declares `<guid>n3x7xp.bottom&amp;pantiesg02</guid>`; the
    /// cards (C065) name `n3x7xp.bottom&pantiesg02`, and Sideloader matches them. Reverse: `OK_MANIFEST_UNESCAPE=0`
    /// reads the raw text and this fails.
    #[test]
    fn manifest_guid_is_xml_unescaped_like_sideloader() {
        let xml = "<manifest schema-ver='1'><guid> n3x7xp.bottom&amp;pantiesg02 </guid><name>A &lt;B&gt; &#x41;&#66; &bogus; & x</name></manifest>";
        assert_eq!(super::extract_tag(xml, "guid").as_deref(), Some("n3x7xp.bottom&pantiesg02"));
        assert_eq!(super::extract_tag(xml, "name").as_deref(), Some("A <B> AB &bogus; & x"));
        // What an index or cache built before this stored, so that it is still asked.
        assert_eq!(super::xml_escaped_form("n3x7xp.bottom&pantiesg02").as_deref(), Some("n3x7xp.bottom&amp;pantiesg02"));
        assert_eq!(super::xml_escaped_form("plain.guid"), None);
        assert_eq!(super::xml_unescape(&super::xml_escaped_form("a&<b>\"c'").unwrap()), "a&<b>\"c'");
    }
}

#[cfg(test)]
mod migration_tests {
    use crate::gamefs::GamePath;
    #[test]fn manifest_bom_decoding_preserves_xml_rules() {
        let xml="<manifest schema-ver='1'><game>Koikatsu Sunshine</game><guid>mod.guid</guid><migrationInfo><info migrationType='StripAll' guidOld='old'/></migrationInfo></manifest>";
        for little in [true,false] {
            let mut bytes=if little {vec![0xff,0xfe]}else{vec![0xfe,0xff]};
            for unit in xml.encode_utf16(){bytes.extend(if little{unit.to_le_bytes()}else{unit.to_be_bytes()});}
            let decoded=super::read_manifest(&mut bytes.as_slice()).unwrap();assert_eq!(decoded,xml);
            assert_eq!(super::strip_all_manifest(&decoded),vec!["old"]);
            assert_eq!(super::extract_tag(&decoded,"guid").as_deref(),Some("mod.guid"));
        }
        let mut bytes=vec![0xef,0xbb,0xbf];bytes.extend(xml.as_bytes());
        assert_eq!(super::read_manifest(&mut bytes.as_slice()).unwrap(),xml);
        assert!(super::read_manifest(&mut [0xff,0xfe,1].as_slice()).is_err());
        assert!(super::read_manifest(&mut [0xff,0xfe,0,0xd8].as_slice()).is_err());
    }
    #[test]
    #[ignore="installed zipmod inventory timing"]
    fn installed_strip_all_inventory_profile() {
        let root=&crate::test_support::game_path("/mods");
        assert!(root.ok_is_dir());let start=std::time::Instant::now();
        let first=super::strip_all_guids(root);let cold=start.elapsed();
        let trackable=super::collect_zipmods_checked(root).unwrap().1;
        let runs=if trackable{20}else{2};
        let start=std::time::Instant::now();
        for _ in 0..runs {let next=super::strip_all_guids(root);assert_eq!(*first,*next);if cfg!(windows)&&trackable{assert!(std::sync::Arc::ptr_eq(&first,&next));}}
        eprintln!("StripAll installed guids={} cacheable={trackable} first_ms={:.3} watch_validated_mean_ms={:.3}",first.len(),cold.as_secs_f64()*1000.,start.elapsed().as_secs_f64()*1000./runs as f64);
    }
    /// A card names a legacy GUID that no archive declares, and an installed archive `MigrateAll`-s it
    /// (`kks.trial.clothes` in `kks.backport.clothes.zipmod`, 2026-12-02). The tree scan must place it on that archive,
    /// as Sideloader and the library's index do -- not leave it unplaced, which wears the vanilla item of the same id.
    /// A `StripAll` of the same id elsewhere wins. Reverse: `OK_TREE_MIGRATE_ALL=0` leaves it unplaced (checked last).
    /// **The StripAll list worked out in the background must not keep what an original card's open hid.**
    /// `appearance::catalog_cache::prepare_migrations_later` computes it on a pool thread after the maker's catalogue
    /// is handed back; an original card opening meanwhile refuses every archive its view does not name
    /// (`gamefs::may_really_open`), and `gamefs::zip_memo` keeps each archive's answer for the life of the process,
    /// keyed by the archive alone -- not by the view it was read through. So: the background job beside a stand-in
    /// open (`oklib::beside_a_stand_in_original_open`), then, with nothing open, the list as everything else asks for
    /// it; it has to equal the list read straight from disk (`gamefs::physical_index_read`, its own memo key, no
    /// refusal). Run in a process of its own -- the point is what the process remembers.
    #[test]
    #[ignore="sets the process-wide zipmod fallback, narrow view and open count (a stand-in original open); needs the \
        installation: run alone (`-- --ignored the_background_strip_all_list_keeps`)"]
    fn the_background_strip_all_list_keeps_nothing_an_original_card_open_hid() {
        let game=crate::test_support::game_path("");let mods=game.join("mods");
        assert!(mods.is_dir(),"STRIPBESIDE needs an installation's mods/ (OK_TEST_GAME_ROOT): {}",mods.display());
        let install=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../Saved/Tests/StripBesideAnOpen_{}",
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(install.join("mods")).unwrap();
        let g=game.clone();
        crate::oklib::beside_a_stand_in_original_open(&install,std::time::Duration::from_secs(60),move||crate::appearance::prepare_migrations_now(&g));
        let _=std::fs::remove_dir_all(&install);
        let later=super::strip_all_guids(&mods);
        let truth=crate::gamefs::physical_index_read(||super::read_strip_all_guids(&mods).0);
        eprintln!("STRIPBESIDE later={} truth={}",later.len(),truth.len());
        assert!(!truth.is_empty(),"the installation has StripAll migrations, or this checks nothing");
        assert_eq!(*later,truth,"the StripAll list kept what an original card's open hid while it was worked out in the background");
    }
    /// The StripAll list of an indexed installation is the one reading every manifest gives, and it reads only the
    /// archives the index names. Reverse: take the `strip_all_archives` branch out of `strip_all_guids`.
    ///   cargo test --release --lib -- --ignored --nocapture an_indexed_installations_strip_all_list
    #[test]
    #[ignore="reads every manifest of the installation (OK_TEST_GAME_ROOT)"]
    fn an_indexed_installations_strip_all_list_reads_only_the_archives_that_declare_one() {
        let mods=crate::test_support::game_path("").join("mods");
        assert!(mods.is_dir(),"{}",mods.display());
        crate::modsindex::prepare_installation(&mods,false).expect("the installation's index");
        let _no_open=crate::oklib::library_reads_of_no_open();
        crate::gamefs::watch_root(Some(&mods));
        let t=std::time::Instant::now();
        let list=super::strip_all_guids(&mods);
        let (ms,opened)=(t.elapsed().as_secs_f64()*1000.,crate::gamefs::watched_real_opens());
        crate::gamefs::watch_root(None);
        let named=crate::modsindex::strip_all_archives(&mods).map_or(0,|a|a.len());
        let archives=super::all_zipmods(&mods).len();
        let truth=crate::gamefs::physical_index_read(||super::read_strip_all_guids(&mods).0);
        println!("STRIPINDEX list={} truth={} named={named} opened={opened} of {archives} ms={ms:.1}",list.len(),truth.len());
        assert!(!truth.is_empty(),"the installation has StripAll migrations, or this checks nothing");
        assert_eq!(*list,truth);
        assert!(named>0&&named<archives/10,"the index names the few that declare one: {named} of {archives}");
        assert!(opened<=named,"opened {opened} archives for the {named} the index names");
    }
    #[test]fn tree_scan_places_a_migrate_all_legacy_guid() {
        use std::io::Write;
        let _no_open=crate::oklib::library_reads_of_no_open(); // reads of no open, so no original card's open (or a test standing in for one) narrows them: `oklib::library_reads_of_no_open`
        let unique=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("ok-migrate-all-{unique}"));std::fs::create_dir_all(&root).unwrap();
        let package=|path:&std::path::Path,guid:&str,migrations:&str| {
            let mut zip=zip::ZipWriter::new(std::fs::File::create(path).unwrap());
            zip.start_file("manifest.xml",zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            write!(zip,"<manifest schema-ver='1'><guid>{guid}</guid><game>Koikatsu Sunshine</game><migrationInfo>{migrations}</migrationInfo></manifest>").unwrap();zip.finish().unwrap();
        };
        let backport=root.join("backport.zipmod");
        package(&backport,"test.backport","<info migrationType='MigrateAll' guidOld='test.trial'/><info migrationType='MigrateAll' guidOld='test.stripped'/>");
        package(&root.join("compat.zipmod"),"test.compat","<info migrationType='StripAll' guidOld='test.stripped'/>");
        let wanted:std::collections::HashSet<String>=["test.trial","test.stripped","test.backport"].iter().map(|s|s.to_string()).collect();
        let found=super::find_guids(&root,Some(&wanted));
        assert_eq!(found.get("test.backport"),Some(&backport),"the archive's own GUID");
        assert_eq!(found.get("test.trial"),Some(&backport),"a MigrateAll-ed legacy id goes to the archive that migrates it");
        assert!(!found.contains_key("test.stripped"),"StripAll wins over MigrateAll");
        assert_eq!(super::tree_migrated_archive(&root,"TEST.TRIAL"),Some(backport.clone()),"matched case-insensitively");
        std::env::set_var("OK_TREE_MIGRATE_ALL","0");
        let off=super::tree_migrated_archive(&root,"test.trial");
        std::env::remove_var("OK_TREE_MIGRATE_ALL");
        assert_eq!(off,None,"switched off, the legacy id is unplaced again");
        let _=std::fs::remove_dir_all(&root);
    }
    /// `Migrate`／`MigrateAll` exactly as `UniversalAutoResolver.cs` applies them, with the cases that must NOT move
    /// anything -- those are the point: 780 of this installation's 871 entries are of these two kinds, and only 2
    /// actually move an id a card asks for, because of the `GetManifest(GUIDNew) != null` guard and empty `guidNew`.
    #[test]fn migrate_and_migrate_all_follow_the_originals_conditions() {
        use crate::mods::MigrationEntry as M;
        let e=|kind:&str,new:&str,cat:i32,old:i32,id_new:i32| M{
            kind:kind.into(),guid_old:"old.guid".into(),guid_new:new.into(),category:cat,id_old:old,id_new:id_new};
        let have=|g:&str| g=="new.guid";                    // only this one is installed
        let none=|_:&str| false;                            // nothing installed
        // ① Migrate: category and idOld both match, target installed -> GUID *and* id move.
        let rows=vec![e("Migrate","new.guid",106,5199471,792)];
        let (m,moves_id)=super::choose_migration(&rows,5199471,106,have).expect("a matching Migrate applies");
        assert!(moves_id); assert_eq!((m.guid_new.as_str(),m.id_new),("new.guid",792));
        // ② …but not for another slot, and not for another category.
        assert!(super::choose_migration(&rows,999,106,have).is_none(),"a different id must not be migrated");
        assert!(super::choose_migration(&rows,5199471,105,have).is_none(),"a different category must not be migrated");
        // ③ **The negative the coordinator asked for: the new GUID is not installed -> nothing changes.**
        assert!(super::choose_migration(&rows,5199471,106,none).is_none(),"GetManifest(GUIDNew)==null: no migration");
        // ④ MigrateAll moves the GUID alone, and only when the target is installed.
        let all=vec![e("MigrateAll","new.guid",-1,-1,-1)];
        let (m,moves_id)=super::choose_migration(&all,1,122,have).expect("MigrateAll applies to any id");
        assert!(!moves_id); assert_eq!(m.guid_new,"new.guid");
        assert!(super::choose_migration(&all,1,122,none).is_none(),"target not installed: no migration");
        // ⑤ An empty guidNew is legal for MigrateAll and migrates NOTHING (kks.backport.clothes has 78 such rows).
        let empty=vec![e("MigrateAll","",-1,-1,-1)];
        assert!(super::choose_migration(&empty,1,122,have).is_none(),"empty guidNew is not a migration");
        assert!(super::choose_migration(&empty,1,122,|_|true).is_none(),"and not even when everything is installed");
        // ⑥ StripAll anywhere for the GUID wins over both.
        let mixed=vec![e("MigrateAll","new.guid",-1,-1,-1),e("StripAll","",-1,-1,-1)];
        assert!(super::choose_migration(&mixed,1,122,have).is_none(),"StripAll wins");
        // ⑦ Migrate is preferred over MigrateAll when both match.
        let both=vec![e("MigrateAll","new.guid",-1,-1,-1),e("Migrate","new.guid",106,5,7)];
        let (m,moves_id)=super::choose_migration(&both,5,106,have).unwrap();
        assert!(moves_id,"the id-moving entry wins"); assert_eq!(m.id_new,7);
        // ⑧ **A `Migrate` whose category we could not place matches NOTHING -- it is not "any category".**
        // `MigrateData` compares `x.Category == extResolve.CategoryNo` and `Manifest.cs` makes the attribute
        // mandatory for `Migrate`, so there is no such thing as a category-less `Migrate` in the game. Reading -1 as
        // "any" is what moved a gloves slot with a `co_bra` migration and lost C014's glove (2026-12-17).
        let catless=vec![e("Migrate","new.guid",-1,71,71)];
        assert!(super::choose_migration(&catless,71,109,have).is_none(),
            "a Migrate with no placeable category must not fire on a gloves slot");
        assert!(super::choose_migration(&catless,71,107,have).is_none(), "nor on the bra slot it might have meant");
        // And the same entry **with** the category it meant does fire, on that category only.
        let bra=vec![e("Migrate","new.guid",107,71,71)];
        assert!(super::choose_migration(&bra,71,109,have).is_none(),"co_bra (107) is not co_gloves (109)");
        assert!(super::choose_migration(&bra,71,107,have).is_some(),"on its own category it still applies");
    }

    /// **A migration to a GUID this open cannot place is taken back**, for hair as for clothes, when what the card wrote is placed;
    /// left alone when the new one is placed, or neither is. Reverse: return at once from `unmake_unplaced_migrations`.
    #[test]fn a_migration_to_a_mod_not_in_this_open_is_taken_back() {
        use std::{collections::HashMap,path::PathBuf};
        let dir=std::env::temp_dir().join(format!("ok-unmake-{}",std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let archive=|n:&str|{let p=dir.join(n);std::fs::write(&p,b"x").unwrap();p};
        let hair=crate::card::ResolveInfo{mod_id:"yamadamod.nohairB".into(),name:String::new(),property:"ChaFileHair.HairBack".into(),
            slot:500,local_slot:100022281,category_no:101,migrated_from:Some("enimaroah.TwilekHead".into()),slot_before_migration:Some(990), by_number: false};
        let after=|names:&[&str]|{
            let index:HashMap<String,PathBuf>=names.iter().map(|n|(n.to_string(),archive(n))).collect();
            let mut card=crate::card::CardInfo{resolves:vec![hair.clone()],..Default::default()};
            super::unmake_unplaced_migrations(&mut card,&index);
            let r=card.resolves.remove(0);(r.mod_id,r.slot,r.migrated_from.is_some())
        };
        assert_eq!(after(&["enimaroah.TwilekHead"]),("enimaroah.TwilekHead".to_string(),990,false));
        assert_eq!(after(&["enimaroah.TwilekHead","yamadamod.nohairB"]),("yamadamod.nohairB".to_string(),500,true));
        assert_eq!(after(&[]),("yamadamod.nohairB".to_string(),500,true));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A migration moves the slot as well as the GUID, and the card's own blocks keep the id they were saved with --
    /// so the resolve must still answer to that id, and the catalogue must be asked with the **new** slot. Getting
    /// either half wrong makes the slot read as "absent from the catalogue", and an absent hair slot is not a bald
    /// head: the open falls back to the game's default id and **draws** it. That is how `ref/png/拾光.png` grew five
    /// `cf_hair_idol_b_*` back-hair meshes on a card whose back hair migrates to `yamadamod.nohairB:500` = なし =
    /// nothing at all, 15 parts becoming 20 (2026-12-17).
    #[test]fn a_migrated_resolve_still_answers_to_the_id_the_card_stores() {
        use crate::card::ResolveInfo;
        let mut resolves=vec![ResolveInfo{
            mod_id:"enimaroah.TwilekHead".into(),name:"Twilek Head".into(),
            property:"ChaFileHair.HairBack".into(),slot:990,local_slot:100029432,category_no:101,
            migrated_from:None,slot_before_migration:None, by_number: false}];
        let card_stores=990;                                  // ChaFileHair.parts[0].id, as saved
        assert!(resolves[0].names_card_id(card_stores),"before any migration, by its own slot");
        let rows=vec![crate::mods::MigrationEntry{kind:"Migrate".into(),guid_old:"enimaroah.TwilekHead".into(),
            guid_new:"yamadamod.nohairB".into(),category:101,id_old:990,id_new:500}];
        let chosen=super::choose_migration(&rows,resolves[0].slot,resolves[0].category_no,|g|g=="yamadamod.nohairB");
        let moved=super::migrate_one_resolve(&mut resolves[0],chosen);
        assert!(moved,"the migration applies: idOld, category and an installed target all match");
        let r=&resolves[0];
        assert_eq!((r.mod_id.as_str(),r.slot),("yamadamod.nohairB",500),"GUID and slot both move, as MigrateData does");
        assert_eq!(r.slot_before_migration,Some(990),"the slot it came from is remembered");
        assert!(r.names_card_id(card_stores),
            "the card still stores 990: lose this and the hair slot finds no resolve and the default hair is drawn");
        assert!(r.names_card_id(500),"and the new slot answers too");
        assert!(!r.names_card_id(991),"but not a slot that is neither");
    }

    /// The manifest fields themselves, including the shapes this installation really ships.
    #[test]fn migration_entries_read_every_field_the_original_reads() {
        use std::io::Write;
        let _no_open=crate::oklib::library_reads_of_no_open(); // reads of no open, so no original card's open (or a test standing in for one) narrows them: `oklib::library_reads_of_no_open`
        let unique=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("ok-migentry-{unique}"));std::fs::create_dir_all(&root).unwrap();
        let zip_path=root.join("m.zipmod");
        {
            let mut zip=zip::ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
            zip.start_file("manifest.xml",zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            write!(zip,"{}","<manifest schema-ver='1'><guid>a.b</guid><game>Koikatsu Sunshine</game><migrationInfo>\
                <info migrationType='Migrate' category='106' guidOld=' old.one ' guidNew=' new.one ' idOld='5199471' idNew='792'/>\
                <info migrationType='MigrateAll' guidOld='kks.co_top_30'/>\
                <info guidOld='defaulted.kind' guidNew='x' category='105' idOld='1' idNew='2'/>\
                <info migrationType='Migrate' category='co_bra' guidOld='named.cat' guidNew='named.new' idOld='71' idNew='71'/>\
                <info migrationType='Migrate' category='co_nonsense' guidOld='bad.cat' guidNew='bad.new' idOld='9' idNew='9'/>\
                <info migrationType='StripAll' guidOld='gone'/></migrationInfo></manifest>").unwrap();
            zip.finish().unwrap();
        }
        let got=super::migration_entries_from_zipmod(&zip_path);
        // Five of the six: the one whose category is neither a number nor a name is dropped, **not** kept as "any".
        assert_eq!(got.len(),5,"{got:?}");
        // A category written as its name is the number it stands for (`co_bra` = 107). Before this it parsed as -1,
        // which `choose_migration` reads as "no category given" -- so a bra migration moved a gloves slot that
        // carried the same id and the glove vanished (2026-12-17, C014's `o_gloves_maid_01`).
        let named=got.iter().find(|m|m.guid_old=="named.cat").expect("the named category is kept");
        assert_eq!(named.category,107,"co_bra is 107, not -1: {named:?}");
        assert!(!got.iter().any(|m|m.guid_old=="bad.cat"),
            "an unreadable category must make the entry inert, never 'applies to every category': {got:?}");
        assert_eq!((got[0].kind.as_str(),got[0].guid_old.as_str(),got[0].guid_new.as_str()),("Migrate","old.one","new.one"),
            "ends trimmed like Sideloader's MigrationInfo.cs");
        assert_eq!((got[0].category,got[0].id_old,got[0].id_new),(106,5199471,792));
        // The shape that fills most of this installation: no guidNew, no ids. **No guidNew is this manifest's own GUID**
        // (`Manifest.cs:162-165`), not "nothing" -- read as "" until 2026-12-22, which is what left KK_103523's
        // `ao_head` 498/562 (migrated to `com.DeathWeasel.AccessoryHairBack`) undrawn.
        assert_eq!((got[1].kind.as_str(),got[1].guid_new.as_str(),got[1].id_old),("MigrateAll","a.b",-1));
        // No migrationType at all means `Migrate` (Manifest.cs's default), not "ignore it".
        assert_eq!(got[2].kind,"Migrate");
        // By name, not by index: entries added to the fixture must not silently renumber these.
        assert_eq!(got.iter().find(|m|m.guid_old=="gone").map(|m|m.kind.as_str()),Some("StripAll"));
        // The legacy two-tuple the old table keeps drops an entry with **no** `migrationType` (it requires the
        // attribute), where the original defaults it to `Migrate`. Harmless for what that table is for -- a
        // defaulted kind is never `StripAll` -- but worth pinning so the difference is not read as a bug later.
        let legacy=super::migrations_from_zipmod(&zip_path);
        assert_eq!(legacy.len(),5,"the legacy parser needs the attribute: {legacy:?}");
        assert!(legacy.contains(&("gone".to_string(),"StripAll".to_string())),"{legacy:?}");
        // It keeps the unreadable category too, because it does not read categories at all -- harmless for what that
        // table answers (is this id `StripAll`-ed), and pinned so the difference is not read as a bug later.
        assert!(legacy.iter().any(|(g,_)|g=="bad.cat"),"{legacy:?}");
        let _=std::fs::remove_dir_all(&root);
    }

    #[test]fn strip_all_inventory_cache_invalidates_on_changes_and_root() {
        use std::io::Write;
        let _no_open=crate::oklib::library_reads_of_no_open(); // reads of no open, so no original card's open (or a test standing in for one) narrows them: `oklib::library_reads_of_no_open`
        let unique=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("ok-migration-{unique}"));std::fs::create_dir_all(&root).unwrap();
        let package=|path:&std::path::Path,guid:&str| {
            let mut zip=zip::ZipWriter::new(std::fs::File::create(path).unwrap());
            zip.start_file("manifest.xml",zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            write!(zip,"<manifest schema-ver='1'><game>Koikatsu Sunshine</game><migrationInfo><info migrationType='StripAll' guidOld='{guid}'/></migrationInfo></manifest>").unwrap();zip.finish().unwrap();
        };
        let first=root.join("first.zipmod");package(&first,"old");
        let original=super::strip_all_guids(&root);assert!(original.contains("old"));
        let same=super::strip_all_guids(&root);assert_eq!(*original,*same);
        if cfg!(windows){assert!(std::sync::Arc::ptr_eq(&original,&same));}
        let threaded=root.clone();let reused=std::thread::spawn(move||super::strip_all_guids(&threaded)).join().unwrap();
        assert_eq!(*original,*reused);
        if cfg!(windows){assert!(std::sync::Arc::ptr_eq(&original,&reused),"new background workers share immutable migration results");}
        let size=crate::gamefs::metadata(&first).unwrap().len();
        // Each change is read back immediately, and the watch needs a couple of milliseconds to report one
        // (catalog_watch::Tree), so each one waits for delivery first.
        crate::appearance::catalog_watch::settle(&root,||package(&first,"new"));
        assert_eq!(crate::gamefs::metadata(&first).unwrap().len(),size);
        let changed=super::strip_all_guids(&root);assert!(changed.contains("new")&&!changed.contains("old"));
        assert!(original.contains("old"),"existing callers retain immutable prior generation");
        let second=root.join("second.zipmod");crate::appearance::catalog_watch::settle(&root,||package(&second,"another"));
        assert!(super::strip_all_guids(&root).contains("another"));
        crate::appearance::catalog_watch::settle(&root,||package(&first,"replacement_longer"));let updated=super::strip_all_guids(&root);
        assert!(!updated.contains("old"));assert!(updated.contains("replacement_longer"));
        crate::appearance::catalog_watch::settle(&root,||{std::fs::remove_file(&second).unwrap();});assert!(!super::strip_all_guids(&root).contains("another"));
        let other=root.join("other");std::fs::create_dir(&other).unwrap();assert!(super::strip_all_guids(&other).is_empty());
        assert!(super::strip_all_guids(&root).contains("replacement_longer"));
        std::fs::remove_file(first).unwrap();std::fs::remove_dir(other).unwrap();std::fs::remove_dir(root).unwrap();
    }
    /// The generation an archive declares, which `mods_index.db` has no column for: the open's cross-generation
    /// line reads it per archive (`extract::report_guid_generations`). Three things each have a reverse arm here:
    /// the union over a zipmod's several manifests, the empty `<game>` value that must not become a name, and
    /// `koikatu party` -- the spelling a fourth hand-written copy of the list dropped, which would have read a
    /// KK archive as `unknown-game` while every assertion about the other spellings still passed (2026-12-08).
    #[test]fn an_archives_declared_games_decide_which_generation_may_load_it() {
        use std::io::Write;
        let _no_open=crate::oklib::library_reads_of_no_open(); // reads of no open, so no original card's open (or a test standing in for one) narrows them: `oklib::library_reads_of_no_open`
        let unique=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let root=std::env::temp_dir().join(format!("ok-archive-games-{unique}"));std::fs::create_dir_all(&root).unwrap();
        let package=|name:&str,manifests:&[&str]| {
            let path=root.join(name);
            let mut zip=zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            for (index,xml) in manifests.iter().enumerate() {
                let entry=if index==0 {"manifest.xml".to_owned()} else {format!("abdata/{index}/manifest.xml")};
                zip.start_file(entry,zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
                write!(zip,"{xml}").unwrap();
            }
            zip.finish().unwrap();
            path
        };
        let wrap=|games:&str| format!("<manifest schema-ver=\"1\">{games}<guid>test.guid</guid></manifest>");
        // An empty value is not a name, and two manifests are one union without duplicates.
        let kks=package("kks.zipmod",&[&wrap("<game> </game><game>Koikatsu Sunshine</game>"),&wrap("<game>Koikatsu Sunshine</game>")]);
        assert_eq!(super::archive_games(&kks),vec!["Koikatsu Sunshine".to_owned()],"the empty value dropped, the duplicate merged");
        let both=package("both.zipmod",&[&wrap("<game>Koikatu</game>"),&wrap("<game>Koikatsu Sunshine</game>")]);
        assert_eq!(super::archive_games(&both),vec!["Koikatu".to_owned(),"Koikatsu Sunshine".to_owned()],"the union, in archive order");
        let silent=package("silent.zipmod",&[&wrap("")]);
        assert!(super::archive_games(&silent).is_empty(),"no <game> at all");
        // Sideloader's own test: an empty list is never skipped, so it passes for both generations.
        assert!(super::manifest_games_allow(&[],true)&&super::manifest_games_allow(&[],false),"empty means any game");
        assert!(super::manifest_games_allow(&["Koikatsu Sunshine"],false)&&!super::manifest_games_allow(&["Koikatsu Sunshine"],true));
        assert!(super::manifest_games_allow(&["koikatu"],true)&&!super::manifest_games_allow(&["koikatu"],false));
        assert!(super::manifest_games_allow(&["Koikatu Party"],true),"the spelling a fourth hand-written list dropped");
        assert!(super::manifest_games_allow(&["Koikatsu Party"],true),"the other party spelling");
        assert!(!super::manifest_games_allow(&["AI Girl"],true)&&!super::manifest_games_allow(&["AI Girl"],false),
            "a third game's archive is neither generation's");
        let _=std::fs::remove_dir_all(&root);
    }
    #[test]fn strip_all_obeys_native_manifest_and_game_scope() {
        let xml=r#"<manifest schema-ver="1"><game> </game><game>Koikatsu Sunshine</game><migrationInfo><info migrationType='StripAll' guidOld='old'/><info migrationType="MigrateAll" guidOld="old"/><info migrationType="StripAll" guidOld="other"/></migrationInfo><!-- <info migrationType="StripAll" guidOld="comment"/> --></manifest>"#;
        assert_eq!(super::strip_all_manifest(xml),vec!["old","other"]);
        assert!(super::strip_all_manifest(&xml.replace("Koikatsu Sunshine","Koikatsu")).is_empty());
        assert_eq!(super::strip_all_manifest_for_game(&xml.replace("Koikatsu Sunshine","Koikatsu"),true),vec!["old","other"]);
        assert!(super::strip_all_manifest_for_game(xml,true).is_empty());
        assert!(super::strip_all_manifest(&xml.replace("schema-ver=\"1\"","schema-ver=\"2\"")).is_empty());
        assert!(super::strip_all_manifest("broken XML").is_empty());
    }
    #[cfg(windows)]
    #[test]
    fn linked_mod_sources_remain_fresh_without_publishing_root_only_cache(){
        use std::{io::Write,os::windows::process::CommandExt};
        // These reads belong to no open. An original card opening in another test meanwhile puts up its process-wide
        // narrow view, which refused this fixture's archive ("this card's open does not name it") and turned the
        // test red only beside others (2026-12-21); wait that open out instead (`library_reads_of_no_open`).
        let _no_open=crate::oklib::library_reads_of_no_open();
        let base=std::env::temp_dir().join(format!("ok-migration-junction-{}",std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let root=base.join("mods");let external=base.join("external");std::fs::create_dir_all(&root).unwrap();std::fs::create_dir_all(&external).unwrap();
        let linked=root.join("linked");
        let result=std::process::Command::new("cmd.exe").args(["/D","/C","mklink","/J"]).arg(&linked).arg(&external).creation_flags(0x08000000).output().unwrap();
        assert!(result.status.success(),"fixture junction failed: {}",String::from_utf8_lossy(&result.stderr));
        let package=|guid:&str|{
            let mut zip=zip::ZipWriter::new(std::fs::File::create(external.join("source.zipmod")).unwrap());
            zip.start_file("manifest.xml",zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            write!(zip,"<manifest schema-ver='1'><migrationInfo><info migrationType='StripAll' guidOld='{guid}'/></migrationInfo></manifest>").unwrap();zip.finish().unwrap();
        };
        package("old");let(paths,trackable)=super::collect_zipmods_checked(&root).unwrap();
        assert_eq!(paths.len(),1);assert!(!trackable,"root watcher cannot cover external junction writes");
        let before=super::strip_all_guids(&root);assert!(before.contains("old"));
        let again=super::strip_all_guids(&root);assert_eq!(*before,*again);assert!(!std::sync::Arc::ptr_eq(&before,&again));
        package("new");let after=super::strip_all_guids(&root);assert!(after.contains("new")&&!after.contains("old"));assert!(before.contains("old"));
    }
    #[test]
    fn duplicate_guid_prefers_highest_manifest_version() {
        use std::{collections::HashSet, io::Write};
        let _no_open = crate::oklib::library_reads_of_no_open(); // reads of no open, so no original card's open (or a test standing in for one) narrows them: `oklib::library_reads_of_no_open`
        assert!(super::parse_manifest_version("1.24") > super::parse_manifest_version("1.11"));
        assert!(super::parse_manifest_version("1.11") > super::parse_manifest_version("1.4"));
        assert_eq!(super::parse_manifest_version("1.2"), super::parse_manifest_version("v1.2.0"));
        let base = std::env::temp_dir().join(format!("ok-dup-guid-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let mods = base.join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        let write_zip = |name: &str, guid: &str, version: &str| -> std::path::PathBuf {
            let p = mods.join(name);
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
            zip.start_file("manifest.xml", zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            write!(zip, "<manifest schema-ver='1'><guid>{guid}</guid><version>{version}</version></manifest>").unwrap();
            zip.finish().unwrap();
            p
        };
        let _v111 = write_zip("[Phantom]Hairs_v1.11.zipmod", "Phantom.Hairs", "1.11");
        let v124 = write_zip("[Phantom]Hairs_v1.24.zipmod", "Phantom.Hairs", "1.24");
        let _v117 = write_zip("[Phantom]Hairs_v1.99_typo.zipmod", "Phantom.Hairs", "1.17");
        let wanted = HashSet::from(["Phantom.Hairs".to_string()]);
        // SQL-backed path (when library is inactive on this thread)
        crate::sqlcache::TEST_IGNORE_LIBRARY.with(|c| c.set(true));
        let sql_hit = super::find_guids(&mods, Some(&wanted));
        crate::sqlcache::TEST_IGNORE_LIBRARY.with(|c| c.set(false));
        assert_eq!(sql_hit.get("Phantom.Hairs"), Some(&v124));
        // Tree GUID index path (library / OK_NOCACHE mode)
        let tree = super::tree_guid_index(&mods).expect("tree index");
        assert_eq!(tree.get("phantom.hairs"), Some(&v124));
        let _ = std::fs::remove_dir_all(&base);
    }
}

fn load_guid_cache(mods_dir: &Path) -> (HashMap<String, (PathBuf, String)>, bool) {
    let mut out = HashMap::new();
    let Ok(text) = crate::gamefs::read_to_string(guid_cache_path(mods_dir)) else {
        return (out, false);
    };
    let mut full = false;
    // Only archives under this mods folder: the cache file travels with a copied installation (D:\KoikatuSunshinezz's
    // named D:/XKoikatuSunshine for every GUID, 2026-12-01). Those rows answered nothing, yet `__FULL__` stopped the
    // scan that would have found the archives here. A dropped row makes the cache incomplete, so it is rebuilt.
    let norm = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_ascii_lowercase();
    let root = format!("{}/", norm(&mods_dir.to_string_lossy()));
    let mut foreign = false;
    for line in text.lines() {
        let Some((g, rest)) = line.split_once('\t') else { continue };
        if g == "__FULL__" {
            full = true;
            continue;
        }
        let (p, ver) = match rest.split_once('\t') {
            Some((p, v)) => (p, v.to_string()),
            None => (rest, String::new()),
        };
        if !norm(p).starts_with(&root) { foreign = true; continue; }
        // Written before manifests were XML-unescaped: `a&amp;b` is the GUID `a&b` (xml_unescape).
        out.insert(xml_unescape(g), (PathBuf::from(p), ver));
    }
    if foreign {
        eprintln!("ok-extract: {} names archives outside {}: those rows dropped, the index is rebuilt", guid_cache_path(mods_dir).display(), mods_dir.display());
        full = false;
    }
    (out, full)
}

#[cfg(test)]
#[test]
fn guid_cache_drops_rows_of_another_installation() {
    let _no_open = crate::oklib::library_reads_of_no_open(); // reads of no open, so no original card's open (or a test standing in for one) narrows them: `oklib::library_reads_of_no_open`
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let mods = std::env::temp_dir().join(format!("ok_guid_cache_{unique}")).join("mods");
    fs::create_dir_all(&mods).unwrap();
    let here = mods.join("a.zipmod");
    fs::write(guid_cache_path(&mods), format!("__FULL__\t1\nhere.mod\t{}\t1.0\nthere.mod\tD:/XKoikatuSunshine\\mods\\b.zipmod\t1.0\n",
        here.to_string_lossy().replace('/', "\\"))).unwrap();
    let (map, full) = load_guid_cache(&mods);
    assert!(map.contains_key("here.mod"), "a row under this mods folder is kept");
    assert!(!map.contains_key("there.mod"), "a copied installation's row is dropped");
    assert!(!full, "with a row dropped the cache is not complete: the scan has to run");
    // An index of this folder only stays complete.
    fs::write(guid_cache_path(&mods), format!("__FULL__\t1\nhere.mod\t{}\t1.0\n", here.to_string_lossy())).unwrap();
    assert!(load_guid_cache(&mods).1);
    let _ = fs::remove_dir_all(mods.parent().unwrap());
}

fn save_guid_cache(mods_dir: &Path, map: &HashMap<String, (PathBuf, String)>, full: bool) {
    let mut s = String::new();
    if full {
        s.push_str("__FULL__\t1\n");
    }
    for (g, (p, ver)) in map {
        s.push_str(g);
        s.push('\t');
        s.push_str(&p.to_string_lossy());
        s.push('\t');
        s.push_str(ver);
        s.push('\n');
    }
    let _ = fs::write(guid_cache_path(mods_dir), s);
}

/// find_guids, remembered for the process per mods tree (zip list, mounted card pack) and wanted set: a GUID that is
/// not in the on-disk cache otherwise makes every card open read every zipmod's manifest again (~0.5 s).
/// Folders the user pointed at to complete a card whose zipmods this machine does not have (`fill_gaps`). Empty by
/// default and **only** consulted for GUIDs the normal lookup could not resolve, so an ordinary open scans nothing
/// extra: a card that needs none of them never touches these folders. This is an in-memory list of candidate
/// archives, **not** a card-open disk cache (that one stays off forever).
static EXTRA_ZIPMOD_DIRS: std::sync::RwLock<Vec<PathBuf>> = std::sync::RwLock::new(Vec::new());

/// Replaces the extra folders. Empty restores "nothing extra is searched".
pub fn set_extra_zipmod_dirs(dirs: Vec<PathBuf>) {
    *EXTRA_ZIPMOD_DIRS.write().unwrap_or_else(|e| e.into_inner()) = dirs;
}

pub fn extra_zipmod_dirs() -> Vec<PathBuf> {
    EXTRA_ZIPMOD_DIRS.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// A folder the user named that is no longer there. The caller says so instead of letting the card look broken:
/// "the path I remembered is gone" and "this card is missing parts" are different things to the person reading it.
pub fn missing_extra_zipmod_dirs() -> Vec<PathBuf> {
    extra_zipmod_dirs().into_iter().filter(|d| !d.is_dir() && !d.is_file()).collect()
}

/// Which archive under the extra folders declares each still-wanted GUID. Scans only those folders, only for the
/// GUIDs left over, and only when the user supplied some.
pub fn find_guids_in_extra(wanted: &std::collections::HashSet<String>) -> HashMap<String, PathBuf> {
    let dirs = extra_zipmod_dirs();
    if dirs.is_empty() || wanted.is_empty() { return HashMap::new(); }
    let mut out = HashMap::new();
    for dir in dirs {
        let zips: Vec<PathBuf> = if dir.is_file() { vec![dir.clone()] } else { all_zipmods(&dir) };
        for zip in zips {
            for guid in guids_from_zipmod(&zip) {
                if wanted.contains(&guid) || wanted.iter().any(|w| w.eq_ignore_ascii_case(&guid)) {
                    out.entry(guid).or_insert_with(|| zip.clone());
                }
            }
        }
    }
    out
}

/// What a chosen game directory offers, for the settings page to say so before a card is ever opened: how many
/// archives its `mods/` holds. `dir` is the installation (or a folder named `mods` itself, as `zipmod_source` takes
/// it). Err when there is no directory there, or no `mods/` under it -- the page should say that, not wait for a card
/// to open without its clothes.
pub fn zipmod_count(dir: &Path) -> Result<usize, String> {
    if !dir.is_dir() { return Err(format!("{} is not a directory", dir.display())); }
    let mods = if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("mods")) { dir.to_path_buf() } else { dir.join("mods") };
    if !mods.is_dir() { return Err(format!("{} has no mods/", dir.display())); }
    collect_zipmods(&mods).map(|z| z.len()).map_err(|e| format!("{}: {e}", mods.display()))
}

pub fn find_guids(mods_dir: &Path, wanted: Option<&std::collections::HashSet<String>>) -> HashMap<String, PathBuf> {
    find_guids_with_reporting(mods_dir, wanted, true)
}

pub(crate) fn find_optional_guids(mods_dir: &Path, wanted: &std::collections::HashSet<String>) -> HashMap<String, PathBuf> {
    find_guids_with_reporting(mods_dir, Some(wanted), false)
}

fn find_guids_with_reporting(mods_dir: &Path, wanted: Option<&std::collections::HashSet<String>>, report_missing: bool) -> HashMap<String, PathBuf> {
    let found = find_guids_inner(mods_dir, wanted, report_missing);
    let Some(w) = wanted else { return found };
    if extra_zipmod_dirs().is_empty() { return found }
    // Only what the tree could not answer, so the extra folders never change a card that already resolves.
    let left: std::collections::HashSet<String> = w.iter().filter(|g| !found.contains_key(*g)).cloned().collect();
    if left.is_empty() { return found }
    let mut found = found;
    found.extend(find_guids_in_extra(&left));
    found
}

fn find_guids_inner(mods_dir: &Path, wanted: Option<&std::collections::HashSet<String>>, report_missing: bool) -> HashMap<String, PathBuf> {
    let Some(w) = wanted else {
        if crate::tree_answers::unanswered("guids", b"(every guid)") { return HashMap::new(); }
        if crate::modsindex::serves(mods_dir) {
            return crate::modsindex::all_guids(mods_dir).into_iter()
                .filter_map(|g| crate::modsindex::guid_archive(mods_dir, &g).map(|p| (g, p))).collect();
        }
        if crate::modsindex::tree_scan_forbidden(mods_dir) { crate::modsindex::refuse("guids", "(every guid)"); return HashMap::new(); }
        return crate::okstrict::scanning(|| find_guids_uncached(mods_dir, None));
    };
    let mut names: Vec<&String> = w.iter().collect();
    names.sort();
    // An OK card's answer (tree_answers.rs): which archive declares each GUID, without the tree's manifests.
    let question = names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n");
    if let Some(rows) = crate::tree_answers::lookup_covered::<(String, String)>("guids", question.as_bytes()) {
        return rows.into_iter().filter(|(guid, _)| w.contains(guid)).map(|(guid, zip)| (guid, crate::tree_answers::rebase(mods_dir, &zip))).collect();
    }
    if crate::tree_answers::unanswered("guids", question.as_bytes()) { return HashMap::new(); }
    // The library carries the tree's GUID index (modsindex.rs, written by `--oklib shared-ignore`): the card's few
    // GUIDs are answered from it, and the installation's ~7300 manifests are not read. A GUID it does not name is a
    // gap we report; walking the tree to find it is exactly what an open may never do (the user, 2026-11-24).
    if crate::modsindex::serves(mods_dir) {
        let mut out = HashMap::new();
        for g in w {
            match crate::modsindex::guid_archive(mods_dir, g) {
                Some(p) => { out.insert(g.clone(), p); }
                // Not placed: say what it is (a migrated legacy id, an UncensorSelector part, or a real gap).
                None if report_missing => { crate::modsindex::report_unplaced(mods_dir, g); }
                None => {}
            }
        }
        // Recorded like the tree scan's answer. A strict open never asks the library's index (`unanswered` above
        // comes first): the card has to carry the answer. Since the library gained the index (2026-11-24) this
        // branch answered the recording open and wrote nothing down, so every OK card made after it had no `guids`
        // row at all, and sealing anything built from one (a bred child of an original card) failed with
        // "okLt guids (7)" (2026-11-25, Docs/OK_BREEDING.md).
        record_guids(&out, &question);
        return out;
    }
    if crate::modsindex::tree_scan_forbidden(mods_dir) {
        if report_missing { crate::modsindex::refuse("guids", &format!("{} wanted, library has no index", names.len())); }
        return HashMap::new();
    }
    // A tree the library's index was **not** built from -- a player's installation, or a test's fake one. The old
    // code fell through to the scan below, which opens every archive of that tree to read its manifest: on this
    // machine the index serves the tree so it never showed, and on anybody else's it is the whole-tree walk the user
    // forbade. The index still knows which file NAME carries which GUID, and names can be matched against a listing
    // without opening anything.
    if crate::oklib::card_open_in_progress() && !crate::modsindex::serves(mods_dir) && crate::modsindex::available() {
        let found = find_guids_by_indexed_names(mods_dir, w, &names);
        record_guids(&found, &question);
        return found;
    }
    let mut found = crate::okstrict::scanning(|| find_guids_wanted(mods_dir, w, &names));
    // A legacy id no archive declares: the archive that MigrateAll-s it serves it, as the library's index does.
    let unplaced: Vec<&String> = names.iter().copied().filter(|g| !found.contains_key(g.as_str())).collect();
    for g in unplaced {
        if let Some(p) = crate::okstrict::scanning(|| tree_migrated_archive(mods_dir, g)) {
            eprintln!("ok-extract: MigrateAll guid={g} -> {}", p.display());
            found.insert(g.clone(), p);
        }
    }
    record_guids(&found, &question);
    found
}

/// The answer to one `guids` question written into the card being recorded (nothing when not recording, or when an
/// archive lies outside the mods folder and cannot be named relative to it).
fn record_guids(found: &HashMap<String, PathBuf>, question: &str) {
    if std::env::var_os("OK_DIAG").is_some() {
        eprintln!("ok-extract: OKGUIDREC call recording={} found={} question={}",
            crate::tree_answers::recording(), found.len(), &question[..question.len().min(120)]);
    }
    if !crate::tree_answers::recording() { return; }
    let rows: Option<Vec<(String, String)>> = found.iter().map(|(g, p)| crate::tree_answers::relative(p).map(|z| (g.clone(), z))).collect();
    if let Some(mut rows) = rows { rows.sort(); crate::tree_answers::record("guids", question.as_bytes(), &rows); }
    else {
        // The alarm that was missing. One archive whose path the recorder cannot express takes the **whole** answer
        // down, and the conversion still reports the card as made: what comes out opens with
        // `okLt guids (N, never asked: <all of them>)` and draws nothing of what the card names. Said in both logs,
        // because the CLI never sees `ffi_log` and the reader never sees `eprintln!`; capped, because before the fix
        // it was 90 lines for one card.
        use std::sync::atomic::{AtomicU64, Ordering};
        static SAID: AtomicU64 = AtomicU64::new(0);
        let nth = SAID.fetch_add(1, Ordering::Relaxed);
        // The cap keeps 90 identical lines out of one conversion's log; the running total keeps the fourth and every
        // one after it from being invisible, which is the same mistake in the other direction.
        if nth == 3 {
            let line = format!("ok-extract: OKGUIDREC (further drops are counted, not listed; {} so far)", nth + 1);
            eprintln!("{line}");
            crate::ffi::ffi_log(1, &line);
        }
        if nth > 3 && (nth + 1) % 100 == 0 {
            let line = format!("ok-extract: OKGUIDREC {} answers dropped so far in this process", nth + 1);
            eprintln!("{line}");
            crate::ffi::ffi_log(1, &line);
        }
        if nth < 3 {
            let outside: Vec<String> = found.iter().filter(|(_, p)| crate::tree_answers::relative(p).is_none())
                .map(|(g, p)| format!("{g}={}", p.display())).collect();
            let line = format!("ok-extract: OKGUIDREC nothing recorded for {} guid(s) -- the card being made will not \
                open: {} archive(s) under no mods folder this recording knows: {}",
                found.len(), outside.len(), outside.join(" "));
            eprintln!("{line}");
            crate::ffi::ffi_log(1, &line);
        }
    }
}

/// The GUIDs of a card on a tree the index does not serve: the index gives the file names, one listing of the tree
/// gives where those names are, and **only those archives are opened** -- each one checked against its own manifest,
/// because a file name is a hint and the person may have renamed or replaced it.
///
/// What is not found is not found: it is a missing mod, the card opens without that part, and nothing else is read.
fn find_guids_by_indexed_names(mods_dir: &Path, w: &std::collections::HashSet<String>, names: &[&String])
    -> HashMap<String, PathBuf> {
    let by_guid = crate::modsindex::indexed_names_for(mods_dir, w);
    if by_guid.is_empty() {
        crate::profile::line(format!("ok-extract: the library's index knows none of this card's {} mod id(s) and \
            {} is not the tree it was built from: those parts will be missing (rebuild the index on this \
            installation to change that)", names.len(), mods_dir.display()));
        return HashMap::new();
    }
    // One listing. `collect_zipmods` lists names through the gateway; it opens no archive.
    let mut by_name: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for p in collect_zipmods(mods_dir).unwrap_or_default() {
        if let Some(n) = p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()) {
            by_name.entry(n).or_default().push(p);
        }
    }
    let mut out = HashMap::new();
    let mut missing: Vec<&str> = Vec::new();
    for guid in names {
        let Some(candidates) = by_guid.get(&guid.to_ascii_lowercase()) else { missing.push(guid); continue };
        let mut placed = false;
        for name in candidates {
            for path in by_name.get(name).into_iter().flatten() {
                // The name matched; the manifest has to agree before it counts.
                if guids_and_versions_from_zipmod(path).iter().any(|(g, _)| g.eq_ignore_ascii_case(guid)) {
                    out.insert((*guid).clone(), path.clone());
                    placed = true;
                    break;
                }
            }
            if placed { break; }
        }
        if !placed { missing.push(guid); }
    }
    if !missing.is_empty() {
        crate::profile::line(format!("ok-extract: {} of this card's mod(s) are not in {}, by name: {} -- those \
            parts will be missing", missing.len(), mods_dir.display(), missing.join(" ")));
    }
    out
}

fn find_guids_wanted(mods_dir: &Path, w: &std::collections::HashSet<String>, names: &[&String]) -> HashMap<String, PathBuf> {
    use std::sync::Mutex;
    let wanted = Some(w);
    let key = format!("{}\n{:016x}\n{}\n{}", mods_dir.display(), crate::list::zip_list_sig(mods_dir), crate::oklib::mounted_pack_mods_identity(),
        names.iter().map(|s| s.as_str()).collect::<Vec<_>>().join("\n"));
    static MEMO: Mutex<Vec<(String, HashMap<String, PathBuf>)>> = Mutex::new(Vec::new());
    use crate::memosnap::{RES,get,put};
    let memo_key = format!("guids\n{key}");
    if let Some((_, hit)) = MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key) {
        // A remembered hit still has to exist (a zipmod removed while the process runs).
        if hit.values().all(|p| p.ok_is_file()) { put(RES, memo_key.as_bytes(), || bincode::serialize(hit).ok()); return hit.clone(); }
    }
    // Replayed from the card (OK_CARD_MEMO=res).
    let replayed = get(RES, memo_key.as_bytes()).and_then(|b| bincode::deserialize::<HashMap<String, PathBuf>>(&b).ok())
        .filter(|hit| hit.values().all(|p| p.ok_is_file()));
    let out = match replayed { Some(hit) => hit, None => find_guids_uncached(mods_dir, wanted) };
    put(RES, memo_key.as_bytes(), || bincode::serialize(&out).ok());
    let mut memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
    memo.retain(|(k, _)| *k != key);
    if memo.len() >= 64 { memo.remove(0); }
    memo.push((key, out.clone()));
    out
}

/// A real mods tree's zipmods in walk order and their signature, reused while a directory watch reports no change.
/// Walking and stating an installation's ~7000 zipmods cost ~0.35 s, and an original card's open did it several
/// times (GUID lookups, list and manifest memos). None for a library's recorded tree (cheap to list) or a tree a
/// root watch cannot cover (junctions); those are walked every time as before.
pub(crate) fn watched_tree_zips(mods_dir: &Path) -> Option<Arc<(Vec<PathBuf>, u64)>> {
    use std::sync::Mutex;
    use crate::appearance::catalog_watch::Watch;
    let root = mods_dir.canonicalize().ok()?;
    Watch::trace(&root); // OK_WATCH_TRACE=1 only: names what changes under this tree (`changed=1` per open).
    static MEMO: Mutex<Vec<(PathBuf, Watch, Arc<(Vec<PathBuf>, u64)>)>> = Mutex::new(Vec::new());
    {
        let mut memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = memo.iter().position(|(r, _, _)| *r == root) {
            let (_, watch, tree) = &mut memo[i];
            let available = watch.available();
            let changed = available && watch.changed();
            if available && !changed { return Some(tree.clone()); }
            // OK_PROFILE: the tree is walked again (~0.2 s for an installation), so this line should appear once per
            // real change, never once per open. It did appear per open until 2026-11-25, when the watch was built on
            // a notification created by the opening worker: Windows cancels a thread's pending I/O when the thread
            // ends, and a cancelled directory watch comes back signalled (`OK_WATCH_TRACE=1`, and §十四 of
            // Docs/CARD_OPEN_PERF_20261117.md).
            if std::env::var_os("OK_PROFILE").is_some() {
                crate::profile::line(format!("ok-extract: PROFILE mods tree rewalk {} available={} changed={}",
                    root.display(), available as u8, changed as u8));
            }
            memo.remove(i);
        }
    }
    // Watch first: a change during the walk is then reported on the next call.
    let watch = Watch::for_directory(&root);
    // The stat-keeping walk: a real tree (this function only serves one) goes straight to it, where
    // `collect_zipmods_checked`'s memo does not apply anyway -- it is for the library's synthesized tree.
    let (walked, trackable) = collect_zipmods_walk_stat(mods_dir).ok()?;
    let walk: Vec<PathBuf> = walked.iter().map(|(path, _)| path.clone()).collect();
    if !trackable || !watch.available() {
        // OK_PROFILE: why this tree gets a walk per ask instead of one per change. `zip_list_sig` has its own memo
        // for that case, but a tree that could be watched should be (one walk for the whole process).
        if std::env::var_os("OK_PROFILE").is_some() {
            static SAID: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
            let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
            if !said.contains(&root) {
                said.push(root.clone());
                let why = match (trackable, watch.available()) {
                    (false, false) => "a linked entry under it, and no change notification",
                    (false, true) => "a linked entry under it",
                    _ => "no change notification",
                };
                crate::profile::line(format!("ok-extract: mods tree not watchable ({why}): {} ({} archives)", root.display(), walk.len()));
            }
        }
        return None;
    }
    let mut sorted = walked;
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let tree = Arc::new((walk, crate::list::catalog_sig_stats(&sorted)));
    // Tried and reverted (2026-11-25): draining one notification here (`watch.changed()`), on the theory that the
    // walk and the signature above -- which read every directory and stat every archive under the watched root --
    // set it themselves. It changed nothing, because the false signal came later still: at the moment this worker
    // thread ended (§十四). Nothing to drain here.
    let mut memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
    if memo.len() >= 4 { memo.remove(0); }
    memo.push((root, watch, tree.clone()));
    Some(tree)
}

/// Every GUID a mods tree declares (lower case) -> the first zipmod in walk order declaring it, built once per tree
/// signature with the archives' manifests read in parallel (each archive's once per generation, `zip_memo`). An
/// original card's open asks for its few GUIDs; when one is not installed, the per-card walk read ~7000 manifests.
fn tree_guid_index(mods_dir: &Path) -> Option<Arc<HashMap<String, PathBuf>>> {let _spot=crate::profile::spot("view: tree_guid_index");
    use std::sync::Mutex;
    let watched = watched_tree_zips(mods_dir);
    let walk = match &watched { Some(tree) => tree.0.clone(), None => collect_zipmods(mods_dir).ok()? };
    let sig = watched.as_ref().map_or_else(|| crate::list::zip_list_sig(mods_dir), |tree| tree.1);
    let key = format!("{}\n{:016x}\n{}", mods_dir.display(), sig, crate::oklib::mounted_pack_mods_identity());
    static MEMO: Mutex<Vec<(String, Arc<HashMap<String, PathBuf>>)>> = Mutex::new(Vec::new());
    if let Some((_, hit)) = MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key) { return Some(hit.clone()); }
    // An installation's own tree (a real folder, not the library's recorded one): each archive's GUIDs from the
    // previous process, by path, size and modification time; only archives added or changed since are read. Reading
    // ~7000 manifests took ~11 s at the start of every process (each okcard-check, each ok-card-warm worker), and the
    // reader paid ~0.5 s of it for the first original card of every run: the index was kept only while no library
    // was active, and the reader always has one -- the one place an original card's open still read every mod
    // (2026-11-22).
    let installed = crate::oklib::active().is_none() && crate::oklib::mounted_pack_mods_identity().is_empty();
    let real_tree = installed || (mods_dir.canonicalize().is_ok() && crate::gamefs::library_records_zips(&walk).iter().all(|r| !r)
        && mods_dir.parent().is_none_or(|g| !crate::gamefs::serves_from_library(g)));
    let saved: HashMap<PathBuf, (u64, u64, Vec<(String, String)>)> = if real_tree { load_tree_guid_index(mods_dir) } else { HashMap::new() };
    let stamp = |p: &Path| fs::metadata(p).ok().map(|m| (m.len(), m.modified().ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos() as u64)));
    // An archive the active library records cannot change: its GUIDs and versions are kept by path, so a card pack's new view
    // only reads the archives it adds (looking each of ~7000 up through `zip_memo` again cost ~0.3 s per view).
    static RECORDED: Mutex<Option<HashMap<PathBuf, Vec<(String, String)>>>> = Mutex::new(None);
    let recorded = crate::gamefs::library_records_zips(&walk);
    let known: Vec<Option<Vec<(String, String)>>> = {
        let mut map = RECORDED.lock().unwrap_or_else(|e| e.into_inner());
        // The previous process's answers for this library (oklib::library_scan_load).
        if map.is_none() { *map = crate::oklib::library_scan_load::<HashMap<PathBuf, Vec<(String, String)>>>("zip-guids-v2"); }
        walk.iter().zip(&recorded).map(|(p, r)| if *r { map.as_ref().and_then(|m| m.get(p).cloned()) } else { None }).collect()
    };
    let fresh_recorded = recorded.iter().zip(&known).any(|(r, k)| *r && k.is_none());
    // (path's stamp, its GUIDs, whether they were read now)
    let rows: Vec<(Option<(u64, u64)>, Vec<(String, String)>, bool)> = { use rayon::prelude::*; crate::oklib::pack_parallel(|| walk.par_iter().zip(known.into_par_iter()).map(|(p, k)| {
        if let Some(k) = k { return (None, k, false); }
        if !real_tree { return (None, guids_and_versions_from_zipmod(p), true); }
        let now = stamp(p);
        match saved.get(p).filter(|(len, time, _)| now == Some((*len, *time))) {
            Some((_, _, g)) => (now, g.clone(), false),
            None => (now, guids_and_versions_from_zipmod(p), true),
        }
    }).collect()) };
    if real_tree && (rows.iter().any(|r| r.2) || saved.len() != walk.len()) {
        let read = rows.iter().filter(|r| r.2).count();
        if std::env::var_os("OK_PROFILE").is_some() { eprintln!("ok-extract: tree guid index {} read {read} of {} archives", mods_dir.display(), walk.len()); }
        save_tree_guid_index(mods_dir, walk.iter().zip(&rows).filter_map(|(p, (st, g, _))| st.map(|(l, t)| (p, l, t, g))).collect());
    }
    let guids: Vec<Vec<(String, String)>> = rows.into_iter().map(|r| r.1).collect();
    {
        let mut map = RECORDED.lock().unwrap_or_else(|e| e.into_inner());
        let map = map.get_or_insert_with(HashMap::new);
        for ((p, r), g) in walk.iter().zip(&recorded).zip(&guids) { if *r { map.entry(p.clone()).or_insert_with(|| g.clone()); } }
        if fresh_recorded { crate::oklib::library_scan_save("zip-guids-v2", &*map); }
    }
    let unbacked = crate::gamefs::library_zips_unbacked(&walk);
    let mut index = HashMap::new();
    let mut best_ver: HashMap<String, (bool, ParsedModVersion)> = HashMap::new();
    for ((path, gv), is_unbacked) in walk.iter().zip(guids).zip(unbacked) {
        for (g, ver) in gv {
            let key_lc = g.to_ascii_lowercase();
            let rank = guid_candidate_rank(is_unbacked, &ver);
            let replace = match best_ver.get(&key_lc) {
                None => true,
                Some(cur) => rank > *cur,
            };
            if replace {
                best_ver.insert(key_lc.clone(), rank);
                index.insert(key_lc, path.clone());
            }
        }
    }
    let index = Arc::new(index);
    let mut memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
    memo.retain(|(k, _)| *k != key);
    if memo.len() >= 4 { memo.remove(0); }
    memo.push((key, index.clone()));
    Some(index)
}

fn guid_candidate_rank(is_unbacked: bool, ver: &str) -> GuidRank {
    (!is_unbacked, parse_manifest_version(ver))
}

/// How two archives declaring the same GUID are ranked: a backed archive over an unbacked one, then the higher
/// declared version. `modsindex::build` ranks with it too, so the library's index picks the archive the tree scan
/// used to pick.
pub(crate) type GuidRank = (bool, ParsedModVersion);
pub(crate) fn guid_rank_for(ver: &str) -> GuidRank { (true, parse_manifest_version(ver)) }
pub(crate) fn guid_rank_with(is_unbacked: bool, ver: &str) -> GuidRank { guid_candidate_rank(is_unbacked, ver) }

/// An installation's GUIDs kept between processes: each archive's path, size, modification time (ns) and the GUIDs
/// and versions its manifest declares. An archive whose size or time changed is read again.
fn tree_guid_index_path(mods_dir: &Path) -> PathBuf { mods_dir.join(".ok_tree_guid_index.bin") }
const TREE_GUID_INDEX_VERSION: u32 = 4;
type SavedGuids = Vec<(PathBuf, u64, u64, Vec<(String, String)>)>;
fn load_tree_guid_index(mods_dir: &Path) -> HashMap<PathBuf, (u64, u64, Vec<(String, String)>)> {
    let Ok(bytes) = fs::read(tree_guid_index_path(mods_dir)) else { return HashMap::new() };
    match bincode::deserialize::<(u32, SavedGuids)>(&bytes) {
        // Rows saved before manifests were XML-unescaped hold `a&amp;b` for the GUID `a&b` (xml_unescape).
        Ok((TREE_GUID_INDEX_VERSION, rows)) => rows.into_iter().map(|(p, l, t, g)| {
            (p, (l, t, g.into_iter().map(|(guid, ver)| (xml_unescape(&guid), ver)).collect()))
        }).collect(),
        _ => HashMap::new(),
    }
}
fn save_tree_guid_index(mods_dir: &Path, rows: Vec<(&PathBuf, u64, u64, &Vec<(String, String)>)>) {
    let Ok(bytes) = bincode::serialize(&(TREE_GUID_INDEX_VERSION, rows)) else { return };
    let path = tree_guid_index_path(mods_dir);
    let tmp = path.with_extension(format!("bin.{}.tmp", std::process::id()));
    if fs::write(&tmp, bytes).is_ok() && fs::rename(&tmp, &path).is_err() { let _ = fs::remove_file(&tmp); }
}

// `prewarm_guid_index` is gone (2026-11-24): nothing prewarms a whole-tree index any more, because no open reads
// one. `tree_guid_index` below stays for the commands that BUILD the library (no library is active then) and for
// an installation used without one; `modsindex::tree_scan_forbidden` keeps every open out of it.

fn find_guids_uncached(mods_dir: &Path, wanted: Option<&std::collections::HashSet<String>>) -> HashMap<String, PathBuf> {
    // A library session (no SQL cache): the tree's GUID index answers every wanted GUID at once.
    if let (Some(w), true) = (wanted, crate::sqlcache::disabled()) {
        if let Some(index) = tree_guid_index(mods_dir) {
            return w.iter().filter_map(|g| index.get(&g.to_ascii_lowercase()).map(|p| (g.clone(), p.clone()))).collect();
        }
    }
    // What the SQL index did resolve, kept when it falls through below: a card that also names a zipmod this machine
    // has not got (any GUID left over) used to lose every SQL answer here, and the text cache's answers were all that
    // came back (2026-12-01, C051: its pantyhose and bra became the vanilla items of the same id).
    let mut sql_hits = HashMap::new();
    // Shared index: copying all of it for the few GUIDs a card asks for cost ~0.5 s per open.
    if let Some(all) = crate::sqlcache::guid_index_shared(mods_dir) {
        let Some(w) = wanted else {
            return (*all).clone();
        };
        let mut out = HashMap::new();
        for g in w {
            if let Some(p) = all.get(g).cloned().or_else(|| {
                all.iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(g))
                    .map(|(_, p)| p.clone())
            }) {
                if p.ok_is_file() {
                    out.insert(g.clone(), p);
                }
            }
        }
        if w.iter().all(|g| out.contains_key(g)) {
            return out;
        }
        // SQL index is missing a wanted GUID (stale seed). Fall through and
        // scan zipmods, then the next sync will pick the new files up.
        sql_hits = out;
    }
    let (mut cache, cache_full) = load_guid_cache(mods_dir);
    let mut out = HashMap::new();
    // The SQL answers first; the text cache and a scan only fill in what it left open (`or_insert` below keeps them).
    let found = |out: &mut HashMap<String, PathBuf>, sql: &HashMap<String, PathBuf>| for (g, p) in sql { out.entry(g.clone()).or_insert_with(|| p.clone()); };
    let lookup_cached = |cache: &HashMap<String, (PathBuf, String)>, g: &str| -> Option<PathBuf> {
        cache
            .get(g)
            .map(|(p, _)| p.clone())
            .or_else(|| {
                cache
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(g))
                    .map(|(_, (p, _))| p.clone())
            })
            .filter(|p| p.ok_is_file())
    };
    let merge_zip_guids = |cache: &mut HashMap<String, (PathBuf, String)>, path: &Path| {
        for (g, ver) in guids_and_versions_from_zipmod(path) {
            let new_ver = parse_manifest_version(&ver);
            let existing_key = if cache.contains_key(&g) {
                Some(g.clone())
            } else {
                cache.keys().find(|k| k.eq_ignore_ascii_case(&g)).cloned()
            };
            match existing_key {
                Some(k) => {
                    let (cur_path, cur_ver) = &cache[&k];
                    if !cur_path.ok_is_file() || new_ver > parse_manifest_version(cur_ver) {
                        if k != g {
                            cache.remove(&k);
                        }
                        cache.insert(g, (path.to_path_buf(), ver));
                    }
                }
                None => {
                    cache.insert(g, (path.to_path_buf(), ver));
                }
            }
        }
    };
    // Never open unused zipmods when the cache already resolves all wanted GUIDs.
    if let Some(w) = wanted {
        for g in w {
            if let Some(p) = lookup_cached(&cache, g) {
                out.insert(g.clone(), p);
            }
        }
        found(&mut out, &sql_hits);
        if w.iter().all(|g| out.contains_key(g)) || cache_full {
            return out;
        }
        let Ok(walk) = collect_zipmods(mods_dir) else {
            return out;
        };
        // Resolve the remaining GUIDs by reading each zipmod's manifest.xml and
        // matching the GUID + highest <version> as Sideloader does.
        for path in &walk {
            merge_zip_guids(&mut cache, path);
        }
        out.clear();
        for g in w {
            if let Some(p) = lookup_cached(&cache, g) {
                out.insert(g.clone(), p);
            }
        }
        found(&mut out, &sql_hits);
        save_guid_cache(mods_dir, &cache, true);
        return out;
    }
    if cache_full {
        return cache.into_iter().map(|(g, (p, _))| (g, p)).collect();
    }
    let Ok(walk) = collect_zipmods(mods_dir) else {
        return out;
    };
    for path in walk {
        merge_zip_guids(&mut cache, &path);
    }
    save_guid_cache(mods_dir, &cache, true);
    cache.into_iter().map(|(g, (p, _))| (g, p)).collect()
}

pub fn all_zipmods(root: &Path) -> Vec<PathBuf> {
    collect_zipmods(root).unwrap_or_default()
}

pub(crate) fn index_zipmods(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    crate::gamefs::physical_index_read(|| collect_zipmods_walk(root).map(|(paths, _)| paths))
}

fn override_cache_path(mods_dir: &Path) -> PathBuf {
    mods_dir.join(".ok_override_index.tsv")
}

/// Map of lowercased `abdata/...` assetbundle path -> zipmod that provides it.
/// Sideloader lets mods replace vanilla assetbundles, so the game loads the
/// modded file (e.g. `chara/bo_head_00.unity3d`) instead of the disk one.
pub fn override_index(mods_dir: &Path) -> HashMap<String, PathBuf> {
    // A library session's mods tree is the recorded one (plus the card's own zipmods): it cannot change while the
    // library is active, but neither SQL nor the on-disk cache applies to it, and rebuilding opened every recorded
    // zip (about 1.3 s) on each lookup — dozens per card.
    if mods_dir.parent().is_some_and(crate::gamefs::serves_from_library) {
        return crate::gamefs::library_memo("override_index", mods_dir, || std::sync::Arc::new(build_override_index(mods_dir))).as_ref().clone();
    }
    if let Some(m) = crate::sqlcache::override_index(mods_dir) {
        if !m.is_empty() {
            return m;
        }
    }
    let cache = override_cache_path(mods_dir);
    if let Ok(text) = crate::gamefs::read_to_string(&cache) {
        let mut m = HashMap::new();
        for line in text.lines() {
            if let Some((ab, z)) = line.split_once('\t') {
                m.insert(ab.to_string(), PathBuf::from(z));
            }
        }
        if !m.is_empty() {
            return m;
        }
    }
    let m = build_override_index(mods_dir);
    let mut s = String::new();
    for (k, v) in &m {
        s.push_str(k);
        s.push('\t');
        s.push_str(&v.to_string_lossy());
        s.push('\n');
    }
    let _ = fs::write(&cache, s);
    m
}

/// `abdata/...unity3d` path -> first zipmod (sorted walk) that ships it. Names only: no entry is read.
fn build_override_index(mods_dir: &Path) -> HashMap<String, PathBuf> {let _spot=crate::profile::spot("build_override_index");
    let mut m: HashMap<String, PathBuf> = HashMap::new();
    for zip in all_zipmods(mods_dir) {
        let names = crate::gamefs::zip_memo("names", &zip, || std::sync::Arc::new(crate::gamefs::open_zip(&zip).map(|z| z.file_names()).unwrap_or_default()));
        for name in names.iter() {
            let n = name.replace('\\', "/").to_ascii_lowercase();
            if n.ends_with(".unity3d") && n.starts_with("abdata/") {
                m.entry(n).or_insert_with(|| zip.clone());
            }
        }
    }
    m
}

/// Lowercased `abdata/...unity3d` paths this zipmod replaces.
pub(crate) fn zipmod_override_keys(zip: &Path) -> Vec<String> {let _spot=crate::profile::spot("zipmod_override_keys");
    crate::gamefs::zip_memo("override_keys", zip, || zipmod_override_keys_uncached(zip))
}
fn zipmod_override_keys_uncached(zip: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Some(mut za) = crate::gamefs::open_zip(zip) else {
        return out;
    };
    for i in 0..za.len() {
        let Ok(f) = za.by_index(i) else {
            continue;
        };
        let n = f.name().replace('\\', "/").to_ascii_lowercase();
        if n.ends_with(".unity3d") && n.starts_with("abdata/") {
            out.push(n);
        }
    }
    out
}

pub fn override_bundle(mods_dir: &Path, ab: &str) -> Option<Vec<u8>> {let _spot=crate::profile::spot("override_bundle");
    override_bundle_with_source(mods_dir,ab).map(|(_,bytes)|bytes)
}
pub(crate) fn override_bundle_with_source(mods_dir:&Path,ab:&str)->Option<(PathBuf,Vec<u8>)> {
    let zip=override_bundle_source(mods_dir,ab)?;
    let want = format!("abdata/{}", ab.replace('\\', "/")).to_ascii_lowercase();
    let fname = want.rsplit('/').next().unwrap_or(&want).to_string();
    collect_zipmod_bundle(&zip, &want, &fname).map(|bytes|(zip,bytes.to_vec()))
}
/// `override_bundle_with_source` for a bundle this pipeline started asking about after cards were already
/// converted. A strict open replays the card's own recorded answers, and a card sealed before the question has
/// none: asking raises an `okLt override abdata/<path>` gap (`override_lookup` -> `tree_answers::unanswered`) and
/// the card stops opening. Answer `None` there instead -- which is the behaviour those cards were converted
/// under -- so the new question is optional on existing assets (AGENTS). A conversion (recording) and a
/// non-strict open ask it for real, so cards converted from now on carry the answer and get the override.
pub(crate) fn override_bundle_with_source_optional(mods_dir:&Path,ab:&str)->Option<(PathBuf,Vec<u8>)> {
    let want = format!("abdata/{}", ab.replace('\\', "/")).to_ascii_lowercase();
    if crate::okstrict::active().is_some() && !crate::tree_answers::recording()
        && crate::tree_answers::lookup::<Option<String>>("override", want.as_bytes()).is_none() {
        return None;
    }
    override_bundle_with_source(mods_dir,ab)
}
pub(crate) fn override_bundle_source(mods_dir:&Path,ab:&str)->Option<PathBuf> {
    let want = format!("abdata/{}", ab.replace('\\', "/")).to_ascii_lowercase();
    Some(match crate::sqlcache::override_source(mods_dir,&want) {
        Some(source)=>source?,
        None=>override_lookup(mods_dir,&want)?,
    })
}
/// One override_index entry without copying the index: every bundle a card reads asks once, and copying the whole
/// library index for each (~0.15 s) set a floor under every mesh load.
fn override_lookup(mods_dir:&Path,want:&str)->Option<PathBuf> {
    // An OK card's answer (tree_answers.rs): which archive overrides this bundle, without the tree's listings.
    if let Some(answer)=crate::tree_answers::lookup::<Option<String>>("override",want.as_bytes()) {
        return answer.map(|zip|crate::tree_answers::rebase(mods_dir,&zip));
    }
    if crate::okstrict::active().is_some() && crate::tree_answers::plain_bundles() { return None; }
    // Asked only to build a cache key (`okstrict::for_key`): the same `None` either way, so the only thing the gap
    // did was report the card as unsealed over an answer that never reached the image. Before this line the early
    // return has to come **above** `unanswered`, not inside it: `unanswered` is what raises the gap.
    if crate::okstrict::active().is_some() && crate::okstrict::keying() { return None; }
    if crate::tree_answers::unanswered("override",want.as_bytes()) { return None; }
    let found=crate::okstrict::scanning(||override_lookup_in_tree(mods_dir,want));
    if crate::tree_answers::recording() {
        match &found {
            None=>crate::tree_answers::record("override",want.as_bytes(),&None::<String>),
            Some(zip)=>if let Some(zip)=crate::tree_answers::relative(zip) { crate::tree_answers::record("override",want.as_bytes(),&Some(zip)); },
        }
    }
    found
}
/// `OK_DEBUG_BUNDLE_SOURCE=1`: which archive a part of the open took one `abdata/...unity3d` from, and the model id
/// of those bytes. Two archives can ship the same bundle with different bytes, and a model's id is the length and
/// CRC of them (`oklib::id_of`), so a card whose meshes come from one copy and whose textures come from the other
/// records textures no replay can ask for (Docs/MOD_CATALOG_SUPPORT_20261126.md §4). Record once, open once
/// strictly, diff the two outputs: the first line where they differ is the branch that disagrees.
pub(crate) fn debug_bundle_source(site:&str,ab:&str,entry:&crate::list::ListEntry,zip:Option<&str>,bytes:&[u8]) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var("OK_DEBUG_BUNDLE_SOURCE").is_ok_and(|v| v != "0")) { return; }
    eprintln!("ok-extract: BUNDLESRC {site} cat={} id={} ab={ab} model={} zip={}",
        entry.category_no, entry.id, crate::oklib::hex(&crate::oklib::content_id(bytes)), zip.unwrap_or("-"));
}

fn override_lookup_in_tree(mods_dir:&Path,want:&str)->Option<PathBuf> {
    // The library's own index (modsindex.rs), for the same reason as the GUIDs above: building the whole-tree
    // override map opened every archive's central directory and kept the result in mods/.ok_override_index.tsv.
    if crate::modsindex::serves(mods_dir) { return crate::modsindex::override_archive(mods_dir, want); }
    if crate::modsindex::tree_scan_forbidden(mods_dir) { crate::modsindex::refuse("override", want); return None; }
    if mods_dir.parent().is_some_and(crate::gamefs::serves_from_library) {
        let index=crate::gamefs::library_memo("override_index", mods_dir, || std::sync::Arc::new(build_override_index(mods_dir)));
        return index.get(want).cloned();
    }
    override_index(mods_dir).get(want).cloned()
}

fn collect_zipmods(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    collect_zipmods_checked(root).map(|(paths,_)|paths)
}

fn collect_zipmods_checked(root: &Path) -> std::io::Result<(Vec<PathBuf>,bool)> {
    // The OK base library's recorded tree is not a real directory, so `watched_tree_zips` can never cache it and
    // every consumer of an open walked it again (the StripAll list, the override index, the GUID index, the list
    // signature): ~7000 synthesized entries, several times per open. It only changes with the zipmod fallback and the
    // mounted pack, which is exactly what the fallback generation counts, so one walk per generation serves them all.
    // A real directory keeps the unmemoized walk: it can change under us without a generation of its own.
    // OK_NO_TREE_WALK_MEMO=1: every consumer walks it again (to compare with the memo).
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if root.canonicalize().is_err() && !*OFF.get_or_init(|| std::env::var_os("OK_NO_TREE_WALK_MEMO").is_some()) {
        use std::sync::Mutex;
        type Walk = std::io::Result<(Vec<PathBuf>, bool)>;
        static MEMO: std::sync::OnceLock<Mutex<(u64, Vec<(PathBuf, std::sync::Arc<(Vec<PathBuf>, bool)>)>)>> = std::sync::OnceLock::new();
        let generation = crate::gamefs::fallback_generation();
        let memo = MEMO.get_or_init(|| Mutex::new((generation, Vec::new())));
        {
            let mut memo = memo.lock().unwrap_or_else(|e| e.into_inner());
            if memo.0 != generation { *memo = (generation, Vec::new()); }
            if let Some((_, hit)) = memo.1.iter().find(|(r, _)| r == root) { return Ok((**hit).clone()); }
        }
        let walked: Walk = collect_zipmods_walk(root);
        if let Ok(value) = walked {
            let value = std::sync::Arc::new(value);
            let mut memo = memo.lock().unwrap_or_else(|e| e.into_inner());
            if memo.0 == generation {
                memo.1.retain(|(r, _)| r != root);
                if memo.1.len() >= 8 { memo.1.remove(0); }
                memo.1.push((root.to_path_buf(), value.clone()));
            }
            return Ok((*value).clone());
        }
        return walked;
    }
    collect_zipmods_walk(root)
}

/// How many times this process walked an installation's real `mods/` while a base library was active (the reader, the
/// packaged game): the walk an open must never do. A library's own `mods/` is recorded, not walked on disk.
pub(crate) static INSTALLATION_WALKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn note_installation_walk(root: &Path) {
    if crate::oklib::active_dir().is_none() || !root.file_name().is_some_and(|n| n.eq_ignore_ascii_case("mods")) || !root.is_dir()
        || root.parent().is_some_and(|p| p.join("oklib.json").is_file()) { return; }
    INSTALLATION_WALKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let who = if crate::oklib::is_outside_opens() { "a thread of no open" } else { "an open's thread, or one after it" };
    crate::profile::line(format!("OKMODS WHOLE TREE WALK {} by {who} (OK_TREE_TRACE=1 names the caller)", root.display()));
}

/// OK_TREE_TRACE=1: who walks a whole mods tree, and who opens many archives (the ok_extract frames of the stack,
/// once per distinct stack). Finds what still reads every mod when an original card opens.
pub(crate) fn tree_trace(what: &str) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if !*ON.get_or_init(|| std::env::var_os("OK_TREE_TRACE").is_some()) { return; }
    let bt = std::backtrace::Backtrace::force_capture().to_string();
    let frames: Vec<&str> = bt.lines().map(str::trim).filter(|l| l.contains("ok_extract::") && !l.contains("tree_trace")
        && !l.contains("gamefs::open_zip") && !l.contains("zip_memo")).take(10).collect();
    let key = frames.join("\n");
    static SEEN: std::sync::Mutex<Option<HashMap<String, usize>>> = std::sync::Mutex::new(None);
    let n = { let mut g = SEEN.lock().unwrap_or_else(|e| e.into_inner()); let c = g.get_or_insert_with(HashMap::new).entry(key.clone()).or_insert(0); *c += 1; *c };
    // `profile::line`: the card reader's game process inherits a stderr nobody keeps, so an `eprintln!` here never
    // reached the Unreal log -- the one place this trace is needed (2026-11-25).
    if [1, 20, 200, 2000].contains(&n) { crate::profile::line(format!("ok-extract: tree-trace #{n} {what}\n{key}")); }
}
pub(crate) fn tree_trace_zip(path: &Path) { tree_trace(&format!("zip {}", path.display())); }

/// An archive's size and modification time as the walk was handed them (`catalog_sig` hashes exactly these two).
/// `None` for a linked entry or one whose metadata the walk could not read: the signature then asks the gateway for
/// it, as it always did. A tree with a linked entry is not watchable anyway (`watched_tree_zips`).
pub(crate) type ZipStat = Option<(u64, u64)>;

fn collect_zipmods_walk(root: &Path) -> std::io::Result<(Vec<PathBuf>,bool)> {
    let (walk, trackable) = collect_zipmods_walk_stat(root)?;
    Ok((walk.into_iter().map(|(path, _)| path).collect(), trackable))
}

/// The walk, keeping each archive's size and time. The walk already reads every entry's metadata to tell directories
/// and links apart, so the tree signature does not have to stat all ~7300 of them a second time (§十五 of
/// Docs/CARD_OPEN_PERF_20261117.md).
fn collect_zipmods_walk_stat(root: &Path) -> std::io::Result<(Vec<(PathBuf, ZipStat)>,bool)> {
    tree_trace(&format!("walk {}", root.display()));
    note_installation_walk(root);
    let mut out = Vec::new();
    let mut trackable=true;
    fn rec(dir: &Path, out: &mut Vec<(PathBuf, ZipStat)>,trackable:&mut bool) -> std::io::Result<()> {
        for entry in crate::gamefs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            let metadata=entry.metadata().ok();
            let linked=metadata.as_ref().map(|m|{
                #[cfg(windows)]
                {m.file_attributes()&0x400!=0}
                #[cfg(not(windows))]
                {m.file_type().is_symlink()}
            }).unwrap_or(true);
            if linked{*trackable=false;}
            // Preserve the old traversal's link-following behavior. A root
            // notification cannot guarantee coverage of linked external data.
            let directory=if linked{path.ok_is_dir()}else{metadata.as_ref().is_some_and(|m|m.ok_is_dir())};
            if directory {
                rec(&path, out,trackable)?;
            } else if path
                .extension()
                .and_then(|e| e.to_str())
                // `.zip` too, as every other archive check in this project does (gamefs.rs, oklib_convert.rs,
                // unity/references.rs) and as the archives shipped beside cards are named: ref/九泉_洛天依_AI.zip is
                // a zipmod in everything but its extension, and the walk was the one place that dropped it, so the
                // card beside it opened without its clothes. An archive with no manifest declares no GUID and lists
                // nothing, so it costs a look and changes nothing.
                .map(|e| e.eq_ignore_ascii_case("zipmod") || e.eq_ignore_ascii_case("zip"))
                .unwrap_or(false)
            {
                // A linked entry reports the link, not the archive, so its size and time are left to the gateway.
                let stat = metadata.as_ref().filter(|_| !linked).and_then(|m| Some((m.len(),
                    m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs())));
                out.push((path, stat));
            }
        }
        Ok(())
    }
    rec(root, &mut out,&mut trackable)?;
    Ok((out,trackable))
}

fn guid_from_zipmod(path: &Path) -> Option<String> {let _spot=crate::profile::spot("guid_from_zipmod");
    crate::gamefs::zip_memo("guid", path, || guid_from_zipmod_uncached(path))
}
fn guid_from_zipmod_uncached(path: &Path) -> Option<String> {
    let mut zip = crate::gamefs::open_zip(path)?;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).ok()?;
        let name = f.name().replace('\\', "/");
        if !name.to_ascii_lowercase().ends_with("manifest.xml") {
            continue;
        }
        let xml = read_manifest(&mut f).ok()?;
        return extract_tag(&xml, "guid");
    }
    None
}

pub(crate) type ParsedModVersion = Vec<(u64, String)>;

/// Parses a Sideloader manifest `<version>` tag into comparable segments so `"1.24" > "1.11"` and `"1.2" == "1.2.0"`.
pub(crate) fn parse_manifest_version(ver: &str) -> ParsedModVersion {
    let trimmed = ver.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut parts: ParsedModVersion = trimmed
        .split('.')
        .map(|seg| {
            let s = seg.trim();
            let digit_bytes = s.bytes().take_while(|b| b.is_ascii_digit()).count();
            let num = s[..digit_bytes].parse::<u64>().unwrap_or(0);
            let suffix = s[digit_bytes..].trim().to_ascii_lowercase();
            (num, suffix)
        })
        .collect();
    while matches!(parts.last(), Some((0, suf)) if suf.is_empty()) {
        parts.pop();
    }
    parts
}

/// Every `(<guid>, <version>)` pair declared by any manifest.xml inside the zipmod.
pub(crate) fn guids_and_versions_from_zipmod(path: &Path) -> Vec<(String, String)> {
    let _spot = crate::profile::spot("guids_and_versions_from_zipmod");
    zipmod_manifests(path)
        .iter()
        .filter_map(|xml| {
            let guid = extract_tag(xml, "guid")?;
            let ver = extract_tag(xml, "version").unwrap_or_default();
            Some((guid, ver))
        })
        .collect()
}

/// Highest `<version>` declared for `guid` (case-insensitive) inside `path`.
pub(crate) fn zipmod_version_for_guid(path: &Path, guid: &str) -> ParsedModVersion {
    guids_and_versions_from_zipmod(path)
        .into_iter()
        .filter(|(g, _)| g.eq_ignore_ascii_case(guid))
        .map(|(_, v)| parse_manifest_version(&v))
        .max()
        .unwrap_or_default()
}

/// Every `<guid>` declared by any manifest.xml inside the zipmod.
pub(crate) fn guids_from_zipmod(path: &Path) -> Vec<String> {let _spot=crate::profile::spot("guids_from_zipmod");
    zipmod_manifests(path).iter().filter_map(|xml| extract_tag(xml, "guid")).collect()
}
#[allow(dead_code)]
fn guids_from_zipmod_uncached(path: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let Some(mut zip) = crate::gamefs::open_zip(path) else {
        return out;
    };
    for i in 0..zip.len() {
        let Ok(mut f) = zip.by_index(i) else {
            continue;
        };
        let name = f.name().replace('\\', "/");
        if !name.to_ascii_lowercase().ends_with("manifest.xml") {
            continue;
        }
        if let Ok(xml) = read_manifest(&mut f) {
            if let Some(g) = extract_tag(&xml, "guid") {
                out.push(g);
            }
        }
    }
    out
}

/// Find the zipmod declaring an UncensorSelector body `guid` and return the
/// raw `.unity3d` bytes of its `oo_base` body file.
pub fn uncensor_body_bytes(mods_dir: &Path, guid: &str) -> Option<(String, Vec<u8>)> {let _spot=crate::profile::spot("uncensor_body_bytes");
    let walk = collect_zipmods(mods_dir).ok()?;
    let tag = format!("<guid>{guid}</guid>");
    for path in walk {
        let Some(mut zip) = crate::gamefs::open_zip(&path) else { continue };
        let mut xml = String::new();
        let mut got = false;
        for i in 0..zip.len() {
            let Ok(mut f) = zip.by_index(i) else { continue };
            let name = f.name().replace('\\', "/");
            if !name.to_ascii_lowercase().ends_with("manifest.xml") {
                continue;
            }
            if let Ok(decoded) = read_manifest(&mut f) {
                xml=decoded;
                got = true;
            }
            break;
        }
        if !got {
            continue;
        }
        let Some(idx) = xml.find(&tag) else { continue };
        let Some(body_start) = xml[..idx].rfind("<body>") else {
            continue;
        };
        let Some(body_end) = xml[idx..].find("</body>").map(|x| idx + x) else {
            continue;
        };
        let block = &xml[body_start..body_end];
        let Some(rel) = extract_tag(block, "file") else {
            continue;
        };
        let want = format!("abdata/{}", rel.replace('\\', "/")).to_ascii_lowercase();
        let fname = want.rsplit('/').next().unwrap_or(&want).to_string();
        for i in 0..zip.len() {
            let Ok(mut f) = zip.by_index(i) else { continue };
            let name = f.name().replace('\\', "/");
            let n = name.to_ascii_lowercase();
            if n.ends_with(&want) || n.ends_with(&fname) {
                let mut bytes = Vec::new();
                if f.read_to_end(&mut bytes).is_ok() && bytes.len() > 16 {
                    return Some((name, bytes));
                }
            }
        }
    }
    None
}

#[derive(Clone, Debug)]
pub(crate) struct UncensorBodySource {
    pub guid: String,
    pub display_name: String,
    pub sex: i32,
    pub file: String,
    pub asset: String,
    pub mm_base: String,
    pub body_material: String,
    pub main_texture: String,
    pub color_mask: String,
    pub(crate) zipmod: PathBuf,
}

fn uncensor_body_descriptors(xml: &str, zipmod: &Path) -> Vec<UncensorBodySource> {
    let mut out = Vec::new();
    let mut remainder = xml;
    while let Some(start) = remainder.find("<body>") {
        remainder = &remainder[start + 6..];
        let Some(end) = remainder.find("</body>") else { break };
        let block = &remainder[..end];
        if let (Some(guid), Some(file)) = (extract_tag(block, "guid"), extract_tag(block, "file")) {
            let sex = if extract_tag(block,"sex").is_some_and(|s|s.eq_ignore_ascii_case("female")) {1} else {0};
            let asset = extract_tag(block,"asset").unwrap_or_else(||
                if sex==1 {"p_cf_body_00".into()} else {"p_cm_body_00".into()});
            out.push(UncensorBodySource {display_name:extract_tag(block,"displayName").unwrap_or_else(||guid.clone()),
                mm_base:extract_tag(block,"oo_base").and_then(|b|extract_tag(&b,"mm_base")).filter(|v|!v.trim().is_empty()).unwrap_or_else(||"chara/mm_base.unity3d".into()),
                body_material:extract_tag(block,"oo_base").and_then(|b|extract_tag(&b,"material")).filter(|v|!v.trim().is_empty()).unwrap_or_else(||if sex==1 {"cf_m_body".into()} else {"cm_m_body".into()}),
                main_texture:extract_tag(block,"oo_base").and_then(|b|extract_tag(&b,"mainTex")).filter(|v|!v.trim().is_empty()).unwrap_or_else(||"cf_body_00_t".into()),
                color_mask:extract_tag(block,"oo_base").and_then(|b|extract_tag(&b,"colorMask")).filter(|v|!v.trim().is_empty()).unwrap_or_else(||if sex==1 {"cf_body_00_mc".into()} else {"cm_body_00_mc".into()}),
                guid,sex,file,asset,zipmod:zipmod.to_path_buf()});
        }
        remainder = &remainder[end + 7..];
    }
    out
}

pub(crate) fn uncensor_draw_bundle(game:&Path,source:&UncensorBodySource)->Option<std::sync::Arc<crate::unity::ParsedBundle>> {
    let bytes=zipmod_bundle_named(&source.zipmod,&source.mm_base).map(crate::unity::SourceBytes::from)
        .or_else(||crate::gamefs::read_source(game.join("abdata").join(&source.mm_base)).ok())?;
    Some(crate::unity::parse_bundle_cached(bytes))
}

pub(crate) fn uncensor_draw_material(game:&Path,source:&UncensorBodySource)->Option<crate::unity::MeshMaterial> {
    uncensor_draw_bundle(game,source)?.material_named(&source.body_material)
}

const UNCENSOR_CONFIG: &str = "BepInEx/config/com.deathweasel.bepinex.uncensorselector.cfg";

/// Where a library session looks for the UncensorSelector configuration, in order: the installation given
/// with the card, the card's directory, the project's `Config/UncensorSelector.cfg` (`OK_UNCENSOR_CONFIG`
/// overrides it). Neither the library's recorded copy (one machine's settings) nor anything else is used.
pub(crate) fn uncensor_config_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(game) = crate::gamefs::settings_installation() { out.push(game.join(UNCENSOR_CONFIG)); }
    // (nor from where the card lies, when it says what its settings were)
    if let Some(dir) = crate::gamefs::fallback_card_dir().filter(|_| crate::gamefs::card_settings().is_none()) {
        out.push(dir.join("com.deathweasel.bepinex.uncensorselector.cfg"));
        out.push(dir.join("UncensorSelector.cfg"));
    }
    if let Some(p) = std::env::var_os("OK_UNCENSOR_CONFIG") { out.push(PathBuf::from(p)); }
    // The library is <project>/Content/IndependentResources/base_v1. A packaged game reaches it through a junction
    // (<stage>/Content/IndependentResources -> the project's): three levels up from that path is the stage, which has
    // no Config, and the card fell back to the censored base body. The library's real location names the project.
    if let Some(dir) = crate::oklib::active_dir() {
        for lib in [Some(dir.clone()), std::fs::canonicalize(&dir).ok()].into_iter().flatten() {
            if let Some(project) = lib.parent().and_then(Path::parent).and_then(Path::parent) {
                let config = project.join("Config").join("UncensorSelector.cfg");
                if !out.contains(&config) { out.push(config); }
            }
        }
    }
    out
}

/// What a library session reads as the UncensorSelector configuration right now (the OK card's own, else the first
/// candidate that exists): where it came from (the card, a file) and its contents, or "none". An open-cache entry stores it and counts only while it
/// is the same, so a body chosen without the configuration (or with another one) is never reused.
pub(crate) fn uncensor_config_identity() -> String {
    use sha2::Digest;
    let path = crate::oklib::active_dir().unwrap_or_default().join(UNCENSOR_CONFIG);
    let (from, text) = match crate::gamefs::overlay_bytes(&path) {
        Some(bytes) => ("card".to_string(), bytes),
        None => match uncensor_config_candidates().into_iter().find_map(|p| std::fs::read(&p).ok().map(|t| (p, t))) {
            // By contents, not path: C, E and a packaged stage find the same file at different places.
            Some((_, t)) => ("file".to_string(), t),
            None => return "uncensor-config:none".into(),
        },
    };
    let mut text = text;
    text.retain(|&b| b != b'\r');
    format!("uncensor-config:{from}:{}", crate::oklib::hex(&sha2::Sha256::digest(&text)[..16]))
}

fn uncensor_config_text(game_root: &Path) -> Option<String> {let _spot=crate::profile::spot("uncensor_config_text");
    let path = game_root.join(UNCENSOR_CONFIG);
    if !crate::gamefs::serves_from_library(game_root) {
        // An installation (game mode): its own configuration.
        return crate::gamefs::read_to_string(path).ok();
    }
    // An OK card carries the configuration it was made with.
    if let Some(bytes) = crate::gamefs::overlay_bytes(&path) {
        crate::gamefs::record_overlay_bytes(&path, &bytes);
        return String::from_utf8(bytes).ok();
    }
    // An original card: the configuration of where it is opened from; recorded into the card being made.
    let candidates = uncensor_config_candidates();
    let Some((from, text)) = candidates.iter().find_map(|p| std::fs::read_to_string(p).ok().map(|t| (p.clone(), t))) else {
        eprintln!("ok-extract: no UncensorSelector configuration (looked in {candidates:?})");
        return None;
    };
    eprintln!("ok-extract: UncensorSelector configuration from {}", from.display());
    crate::gamefs::record_overlay_bytes(&path, text.as_bytes());
    Some(text)
}

fn zipmod_identity(path: &Path) -> String {
    // `file_index` is still unstable. Hardlinks of one zipmod share this index,
    // so the pack and the game copy are scanned once.
    #[cfg(windows)]
    {
        #[repr(C)]
        struct ByHandleFileInformation {
            _attributes: u32,
            _creation_low: u32,
            _creation_high: u32,
            _access_low: u32,
            _access_high: u32,
            _write_low: u32,
            _write_high: u32,
            serial: u32,
            _size_high: u32,
            _size_low: u32,
            _links: u32,
            index_high: u32,
            index_low: u32,
        }
        extern "system" {
            fn CreateFileW(name: *const u16, access: u32, share: u32, security: *mut u8, disposition: u32, flags: u32, template: *mut u8) -> isize;
            fn GetFileInformationByHandle(handle: isize, info: *mut ByHandleFileInformation) -> i32;
            fn CloseHandle(handle: isize) -> i32;
        }
        use std::os::windows::ffi::OsStrExt;
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        unsafe {
            let handle = CreateFileW(wide.as_mut_ptr(), 0x8000_0000, 1 | 2 | 4, std::ptr::null_mut(), 3, 0x0200_0000, std::ptr::null_mut());
            if handle != -1 {
                let mut info = std::mem::zeroed::<ByHandleFileInformation>();
                let ok = GetFileInformationByHandle(handle, &mut info);
                CloseHandle(handle);
                if ok != 0 {
                    return format!("{}:{}:{}", info.serial, info.index_high, info.index_low);
                }
            }
        }
    }
    crate::gamefs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()).to_string_lossy().into_owned()
}

/// The `mods` tree's zipmods (the OK base library's recorded tree for library sessions), each file once: hardlinked
/// copies share an identity.
fn uncensor_zipmod_paths(game_root: &Path) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut paths = collect_zipmods(&game_root.join("mods")).unwrap_or_default();
    paths.retain(|path| seen.insert(zipmod_identity(path)));
    paths
}

fn with_zipmod_manifests(path: &Path, mut visit: impl FnMut(&str)) {let _spot=crate::profile::spot("with_zipmod_manifests");
    for xml in zipmod_manifests(path).iter() { visit(xml); }
}

/// The archive's UncensorSelector manifests: the ones declaring a body, penis or balls. One place for the predicate,
/// because two of them now ask it -- the library build (`modsindex::build`, which records these rows) and the open's
/// own fallback for an archive the index does not name.
pub(crate) fn uncensor_manifest_xmls(path: &Path) -> Vec<String> {
    let mut xmls = Vec::new();
    with_zipmod_manifests(path, |xml| {
        let lower = xml.to_ascii_lowercase();
        if lower.contains("<body>") || lower.contains("<penis>") || lower.contains("<balls>") { xmls.push(xml.to_string()); }
    });
    xmls
}

/// Every manifest.xml inside the zipmod (decoded), in archive order; read once per archive generation.
fn zipmod_manifests(path: &Path) -> Arc<Vec<String>> {
    crate::gamefs::zip_memo("manifests", path, || {
        let mut out = Vec::new();
        if let Some(mut zip) = crate::gamefs::open_zip(path) {
            for index in 0..zip.len() {
                let Ok(mut entry) = zip.by_index(index) else { continue };
                if !entry.name().to_ascii_lowercase().ends_with("manifest.xml") { continue; }
                if let Ok(xml) = read_manifest(&mut entry) { out.push(xml); }
            }
        }
        Arc::new(out)
    })
}

/// The games an archive's manifests declare (`<game>`), as written, in archive order without duplicates.
/// **Empty means it declares none**, and Sideloader then never skips it, so empty is "any game", not "no game"
/// (`manifest_games_allow`, which is what decides whether a generation may load it).
///
/// The union over the zipmod's manifests, because a zipmod may carry several. No `schema-ver` filter: this
/// reports what an archive says, and a manifest the loader would reject still says which game it is for.
///
/// Reads through `zipmod_manifests`, the per-archive memo an open already uses, so this costs one decode per
/// archive and never walks the tree. It is still a read of that archive: an OK card's open must not call it
/// (the card carries no answer for it), which is why its one caller asks only when nothing is being replayed.
pub(crate) fn archive_games(zip: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for xml in zipmod_manifests(zip).iter() {
        let Ok(doc) = roxmltree::Document::parse(xml) else { continue };
        let root = doc.root_element();
        if root.tag_name().name() != "manifest" { continue; }
        for game in root.children().filter(|n| n.has_tag_name("game")) {
            let value = game.text().unwrap_or_default().trim();
            if !value.is_empty() && !out.iter().any(|g| g == value) { out.push(value.to_owned()); }
        }
    }
    out
}

fn uncensor_config_default(text:&str,sex:i32)->Option<String> {
    let wanted=if sex==0 {"Default Male Body"} else {"Default Female Body"};
    let mut section="";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {section=&line[1..line.len()-1];continue;}
        if section!="Config" || line.starts_with('#') {continue;}
        if let Some((key,value))=line.split_once('=') {
            if key.trim()==wanted {return Some(value.trim().to_string());}
        }
    }
    None
}

/// Whether the mods tree `game_root` shows (an original card's narrow view: its archives and the shared mods) has an
/// UncensorSelector body or genital with this GUID (oklib::with_zipmods).
pub(crate) fn uncensor_guid_known(game_root: &Path, guid: &str) -> bool {
    let sources = uncensor_sources(game_root);
    sources.0.iter().any(|s| s.guid == guid) || sources.1.iter().any(|s| s.guid == guid)
}

/// Which archives of this installation declare an UncensorSelector part with this GUID, **from the library's index
/// alone** -- not one archive of the tree is opened.
///
/// This exists so that a body the narrow view does not hold can be fetched by adding that one archive, instead of
/// giving up the view and reading every zipmod of the tree one at a time (`oklib::with_zipmods_view`). That walk cost
/// the user 169.5 seconds on one card and about 6 seconds of CPU -- it was all waiting on 7,364 `CreateFileW`
/// (2026-12-17, Docs/ERROR_LOG.md).
///
/// **The comparison is case-sensitive**, as the original's `BodyDictionary` is a case-sensitive `Dictionary`
/// (`kks_decomp .../UncensorSelector.cs:1457`): a card naming `bp.profundis` does not get `BP.profundis`, it gets the
/// default body -- and the body the game draws for that card is the default one, so matching loosely here would
/// change what the player sees.
///
/// Empty means either "nothing declares it" or "the index cannot say" (no library, an index that does not serve this
/// tree, or one built before the uncensor table). The caller treats both the same: keep the narrow view and let the
/// default body stand. Reading the tree to tell them apart is the thing this replaces.
pub(crate) fn uncensor_archives_for_guid(game_root: &Path, guid: &str) -> Vec<PathBuf> {
    let mods_dir = game_root.join("mods");
    let Some(map) = crate::modsindex::uncensor_manifests(&mods_dir) else { return Vec::new() };
    let mut out: Vec<PathBuf> = Vec::new();
    for (rel, xmls) in &map.parts {
        let path = mods_dir.join(rel);
        let declares = xmls.iter().any(|xml| {
            uncensor_body_descriptors(xml, &path).iter().any(|s| s.guid == guid)
                || uncensor_genital_descriptors(xml, &path).iter().any(|s| s.guid == guid)
        });
        if declares { out.push(path); }
    }
    out.sort();
    out
}

fn select_uncensor_body<'a>(sources:&'a [UncensorBodySource],explicit:Option<&str>,default:Option<&str>)->Option<&'a UncensorBodySource> {
    // UncensorSelectorController.BodyData: a valid saved GUID precedes the
    // configured display name; a missing/uninstalled GUID takes the default.
    explicit.filter(|s|!s.trim().is_empty()).and_then(|guid|sources.iter().find(|s|s.guid==guid))
        .or_else(||default.and_then(|name|sources.iter().find(|s|
            format!("[{}] {}",if s.sex==0 {"Male"} else {"Female"},s.display_name)==name)))
}

/// The installed UncensorSelector bodies and genitals, from every zipmod manifest of the mods tree. Remembered per
/// process for the tree (zip list signature, mounted card pack): scanning all manifests cost ~1 s on every card open.
/// Bodies: the first zipmod naming a GUID provides it. Genitals: one GUID is one candidate and, over the sorted
/// paths, the last one wins (what `select_uncensor_genital` used to find).
pub(crate) fn uncensor_sources(game_root: &Path) -> Arc<(Vec<UncensorBodySource>, Vec<UncensorGenitalSource>)> {
    // An OK card's answer (tree_answers.rs): the tree's UncensorSelector manifests, without reading its archives.
    if let Some(rows) = crate::tree_answers::lookup::<Vec<(String, Vec<String>)>>("uncensor", b"") {
        let mods = game_root.join("mods");
        let manifests: Vec<(PathBuf, Vec<String>)> = rows.into_iter().map(|(zip, xmls)| (crate::tree_answers::rebase(&mods, &zip), xmls)).collect();
        return Arc::new(uncensor_sources_of(&manifests));
    }
    if crate::tree_answers::unanswered("uncensor", b"") { return Arc::new((Vec::new(), Vec::new())); }
    let (out, manifests) = crate::okstrict::scanning(|| uncensor_sources_in_tree(game_root));
    if crate::tree_answers::recording() {
        let rows: Option<Vec<(String, Vec<String>)>> = manifests.iter().map(|(p, x)| crate::tree_answers::relative(p).map(|z| (z, x.clone()))).collect();
        if let Some(rows) = rows { crate::tree_answers::record("uncensor", b"", &rows); }
    }
    out
}

type UncensorSources = Arc<(Vec<UncensorBodySource>, Vec<UncensorGenitalSource>)>;
/// `uncensor_sources` from the tree, with the manifests it was built from (archives with UncensorSelector parts).
fn uncensor_sources_in_tree(game_root: &Path) -> (UncensorSources, Arc<Vec<(PathBuf, Vec<String>)>>) {
    use std::sync::Mutex;
    let key = format!("{}\n{:016x}\n{}", game_root.display(), crate::list::zip_list_sig(&game_root.join("mods")),
        crate::oklib::mounted_pack_mods_identity());
    static MEMO: Mutex<Vec<(String, UncensorSources, Arc<Vec<(PathBuf, Vec<String>)>>)>> = Mutex::new(Vec::new());
    if let Some((_, hit, manifests)) = MEMO.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _, _)| *k == key) {
        if hit.0.iter().map(|s| &s.zipmod).chain(hit.1.iter().map(|s| &s.zipmod)).all(|p| p.ok_is_file()) { return (hit.clone(), manifests.clone()); }
    }
    if std::env::var_os("OK_PROFILE").is_some() { eprintln!("ok-extract: MEMO miss uncensor_sources key={}", key.replace('\n', " | ")); }
    // The library's index answers which archives declare a body/penis/balls, so no archive of the tree is opened for
    // this (the rule of 2026-11-24). The walk still decides order and visibility -- the first archive naming a body
    // provides it, the last genital wins, and an original card sees only its narrow view -- but it is a listing,
    // memoized per fallback generation, not ~7300 archive reads. Only an archive the index does not name is read
    // here, which is a zipmod beside the card. `OK_NO_UNCENSOR_INDEX=1` measures the difference.
    let mods_dir = game_root.join("mods");
    if let Some(map) = crate::modsindex::uncensor_manifests(&mods_dir) {
        let mut seen = HashSet::new();
        let (mut paths, mut found, mut read) = (Vec::new(), Vec::new(), 0usize);
        for path in collect_zipmods(&mods_dir).unwrap_or_default() {
            let rel = path.strip_prefix(&mods_dir).unwrap_or(&path).to_string_lossy().replace('\\', "/").to_ascii_lowercase();
            let xmls = match map.get(&rel) { Some(xmls) => xmls.to_vec(), None => { read += 1; uncensor_manifest_xmls(&path) } };
            // Identity dedupe (one `CreateFileW` each) over the few archives that declare parts, not over all ~7300.
            if xmls.is_empty() || !seen.insert(zipmod_identity(&path)) { continue; }
            paths.push(path);
            found.push(xmls);
        }
        if std::env::var_os("OK_PROFILE").is_some() {
            eprintln!("ok-extract: uncensor sources from the library index: {} archive(s) declare parts, {read} read here", paths.len());
        }
        let manifests: Vec<(PathBuf, Vec<String>)> = paths.into_iter().zip(found).collect();
        let out = Arc::new(uncensor_sources_of(&manifests));
        let manifests = Arc::new(manifests);
        let mut memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
        memo.retain(|(k, _, _)| *k != key);
        if memo.len() >= 8 { memo.remove(0); }
        memo.push((key, out.clone(), manifests.clone()));
        return (out, manifests);
    }
    // **No index to answer with, and a card is being opened: nothing is read.** This fallback opens every archive of
    // the installation to look for UncensorSelector manifests -- 7,357 of them on one Koikatsu 1 card, which is the
    // 169-second walk the whole of 2026-12-17 went into removing. An open may never do it (the user: 「不管怎樣都不能
    // 掃整棵mods才對」); without the table the answer is simply "this installation declares no part we know of", which
    // costs the uncensor body and says so. The offline tools that build the library still walk, on purpose.
    if crate::oklib::card_open_in_progress() {
        let line = format!("ok-extract: {} has no UncensorSelector table for {}, so this open cannot tell which \
            archive declares a body: the card keeps the default body. Rebuild it with: ok-extract <game> --oklib \
            mods-index <library>", crate::oklib::active_dir().unwrap_or_default().display(), mods_dir.display());
        crate::profile::line(line);
        let empty: UncensorSources = Arc::new((Vec::new(), Vec::new()));
        return (empty, Arc::new(Vec::new()));
    }
    let paths = uncensor_zipmod_paths(game_root);
    // Each archive's UncensorSelector manifests, read at once; an archive the active library records cannot change,
    // so its answer is kept by path, across processes too (oklib::library_scan_load): the first card of a process
    // read ~7000 archives for this (~0.5 s).
    static RECORDED: Mutex<Option<HashMap<PathBuf, Vec<String>>>> = Mutex::new(None);
    let recorded = crate::gamefs::library_records_zips(&paths);
    let known: Vec<Option<Vec<String>>> = {
        let mut map = RECORDED.lock().unwrap_or_else(|e| e.into_inner());
        if map.is_none() { *map = crate::oklib::library_scan_load::<HashMap<PathBuf, Vec<String>>>("uncensor-manifests-v1"); }
        paths.iter().zip(&recorded).map(|(p, r)| if *r { map.as_ref().and_then(|m| m.get(p).cloned()) } else { None }).collect()
    };
    let fresh_recorded = recorded.iter().zip(&known).any(|(r, k)| *r && k.is_none());
    let found: Vec<Vec<String>> = { use rayon::prelude::*; crate::oklib::pack_parallel(|| paths.par_iter().zip(known.into_par_iter()).map(|(path, k)| k.unwrap_or_else(|| {
        let mut xmls = Vec::new();
        with_zipmod_manifests(path, |xml| {
            let lower = xml.to_ascii_lowercase();
            if lower.contains("<body>") || lower.contains("<penis>") || lower.contains("<balls>") { xmls.push(xml.to_string()); }
        });
        xmls
    })).collect()) };
    {
        let mut map = RECORDED.lock().unwrap_or_else(|e| e.into_inner());
        let map = map.get_or_insert_with(HashMap::new);
        for ((p, r), xmls) in paths.iter().zip(&recorded).zip(&found) { if *r { map.entry(p.clone()).or_insert_with(|| xmls.clone()); } }
        if fresh_recorded { crate::oklib::library_scan_save("uncensor-manifests-v1", &*map); }
    }
    let manifests: Vec<(PathBuf, Vec<String>)> = paths.iter().cloned().zip(found).filter(|(_, x)| !x.is_empty()).collect();
    let out = Arc::new(uncensor_sources_of(&manifests));
    let manifests = Arc::new(manifests);
    let mut memo = MEMO.lock().unwrap_or_else(|e| e.into_inner());
    memo.retain(|(k, _, _)| *k != key);
    if memo.len() >= 8 { memo.remove(0); }
    memo.push((key, out.clone(), manifests.clone()));
    (out, manifests)
}

/// The installed bodies and genitals the manifests declare (archives in walk order).
fn uncensor_sources_of(manifests: &[(PathBuf, Vec<String>)]) -> (Vec<UncensorBodySource>, Vec<UncensorGenitalSource>) {
    let mut bodies: Vec<UncensorBodySource> = Vec::new();
    for (path, xmls) in manifests {
        for xml in xmls {
            for source in uncensor_body_descriptors(xml, path) {
                if bodies.iter().any(|have| have.guid == source.guid) { continue; }
                bodies.push(source);
            }
        }
    }
    let mut sorted: Vec<&(PathBuf, Vec<String>)> = manifests.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut genitals: Vec<UncensorGenitalSource> = Vec::new();
    for (path, xmls) in sorted {
        for xml in xmls {
            for source in uncensor_genital_descriptors(xml, path) {
                if let Some(index) = genitals.iter().position(|have| have.kind == source.kind && have.guid == source.guid) {
                    genitals[index] = source;
                } else {
                    genitals.push(source);
                }
            }
        }
    }
    (bodies, genitals)
}

/// The body `Default.Body.Female` / `Default.Body.Male` names, or `None` for any other GUID.
///
/// **The sex is the GUID's, not the card's.** That is the only reason the pair exists, and getting it
/// from the card is how c12 (a male card naming `Default.Body.Female`) ended up with the stock male
/// body. Kept pure so the mapping can be gated without a game: the bundle read happens in the caller.
fn default_body_source(explicit: Option<&str>, game_root: &Path) -> Option<UncensorBodySource> {
    let guid = explicit.filter(|g| matches!(*g, "Default.Body.Female" | "Default.Body.Male"))?;
    let female = guid == "Default.Body.Female";
    Some(UncensorBodySource {
        guid: guid.to_owned(),
        display_name: if female { "Default Body F".into() } else { "Default Body M".into() },
        sex: i32::from(female),
        file: "chara/oo_base.unity3d".into(),
        asset: if female { "p_cf_body_00".into() } else { "p_cm_body_00".into() },
        mm_base: "chara/mm_base.unity3d".into(),
        body_material: if female { "cf_m_body".into() } else { "cm_m_body".into() },
        main_texture: "cf_body_00_t".into(),
        color_mask: if female { "cf_body_00_mc".into() } else { "cm_body_00_mc".into() },
        zipmod: game_root.join("abdata/chara/oo_base.unity3d"),
    })
}

/// The sex whose body **assets** this card gets -- **the resolved body's, not the card's**.
///
/// `UncensorSelector.cs:1209-1223` registers the asset (`p_cf_body_00` / `p_cm_body_00`), the body
/// material (`cf_m_body` / `cm_m_body`) and the colour mask (`cf_body_00_mc` / `cm_body_00_mc`) **per
/// registered body**, and `:157` keeps a cross-sex GUID while Genderbender is allowed (this
/// installation) -- so a male card naming `Default.Body.Female` is drawn with the **female** body,
/// material and mask. Asking the card's own `sex` at those call sites is what drew c12 as a male body
/// under female clothes: the female-UV `OverBodyMask` covered its chest and not its belly, so the belly
/// showed through both the shirt and the jacket (`Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md` §AR122,
/// and the original's own c12 body renderer carries `cf_m_body`).
///
/// Memoised per view: the resolution's log lines are printed once per open, and every caller agrees.
pub(crate) fn body_sex_for_card(game_root:&Path,explicit:Option<&str>,card_sex:i32)->i32 {
    body_source_for_card(game_root,explicit,card_sex).map_or(card_sex,|source|source.sex)
}

/// The body this card resolves to (the card's GUID, else the configured default), or `None` to keep the
/// base mesh. Memoised per view so both this and `body_sex_for_card` ask it once, and the lines below
/// are printed once per open.
pub(crate) fn body_source_for_card(game_root:&Path,explicit:Option<&str>,sex:i32)->Option<UncensorBodySource> {
    crate::view_memo(format!("body_source_for_card|{}|{explicit:?}|{sex}",game_root.display()),
        ||body_source_for_card_uncached(game_root,explicit,sex))
}

fn body_source_for_card_uncached(game_root:&Path,explicit:Option<&str>,sex:i32)->Option<UncensorBodySource> {let _spot=crate::profile::spot("body_source_for_card");
    // **`Default.Body.Female` / `Default.Body.Male` are registered bodies, not "no choice".**
    //
    // Until 2026-12-04 this only printed a line reading "card body guid is the mosaic default; using
    // the installed uncensor" and then fell through, so a card that **names** one of them was treated
    // as naming nothing: `select_uncensor_body` cannot match a GUID no zipmod declares, the
    // configuration's default took over, and for a male card that is `Random` -> unresolved -> the base
    // male mesh. c12's extended data says `BodyGUID=Default.Body.Female`, KK draws it with
    // `p_cf_body_00` (`o_body_a` 8302 vertices), and we drew the stock male body (6823): the body came
    // out through the front of its clothes. **That log line was the misreading itself** -- it says what
    // the program thinks, and the program thought wrong, so two sessions took it at face value and
    // looked for a random-body resolver instead of reading the card's own field.
    //
    // What they are, in KK (`plugins/KK_Plugins/KK_UncensorSelector/KK_Plugins/UncensorSelector.cs`):
    //   `:1911` / `:1914`  both are put in `BodyDictionary` with `AllowRandom = false`
    //   `:1013-1025`       the base bundle with the **sex's own** asset, mask and material:
    //                      `OOBase chara/oo_base.unity3d` (`:1205`), `MMBase` (`:1207`),
    //                      `Asset p_cm_body_00` / `p_cf_body_00` (`:1209`/`:1211`),
    //                      `BodyMainTex cf_body_00_t` (`:1213`),
    //                      `BodyColorMask cm_body_00_mc` / `cf_body_00_mc` (`:1215`/`:1217`),
    //                      `BodyMaterial cm_m_body` / `cf_m_body` (`:1221`/`:1223`)
    //   `:157`             the saved GUID is dropped on a sex mismatch **only** when
    //                      `!StudioAPI.InsideStudio && !GenderBender`; with Genderbender Allowed=true
    //                      (this installation) `Default.Body.Female` on a male card survives
    //   `:43`              `GetDefaultOrRandomBody`: only when no GUID resolves does it go config
    //                      default -> Random -> the sex's own `Default.Body.*`
    // So the sex here is the **GUID's**, not the card's: that is the whole point of the pair existing.
    //
    // And "the mosaic default" was the wrong family's name: the mosaic ones are `Default.Penis`
    // ("Mosaic Penis", `:1918`) and `Default.Balls` ("Mosaic Balls", `:1922`). There is no mosaic
    // *body*. Those two paths are left alone here -- for them "follow the configured selector" may well
    // be right, and that is unmeasured either way.
    if let Some(source) = default_body_source(explicit, game_root) {
        // The GUID string itself, because the line it replaces named none: "the mosaic default" was a
        // conclusion, and a conclusion in a log line cannot be checked against its own input.
        eprintln!("ok-extract: card names body guid {} (sex {}, asset {}): the base body of that sex, \
            as the selector registers it -- not the configured body (card sex {sex})",
            source.guid, source.sex, source.asset);
        return Some(source);
    }
    let config=uncensor_config_text(game_root);
    let default=config.as_deref().and_then(|text|uncensor_config_default(text,sex));
    if explicit.is_none() && default.is_none() {
        eprintln!("ok-extract: base body kept: the card names no body and the configuration none (sex {sex}, configuration {})",
            if config.is_some() {"read"} else {"missing"});
        return None;
    }
    let installed=uncensor_sources(game_root);
    let sources=&installed.0;
    let Some(selected)=select_uncensor_body(sources,explicit,default.as_deref()).cloned() else {
        // Random needs the game's seeded choice and registration order. Do
        // not pretend the first installed mod or a captured mesh is that choice.
        if default.as_deref()==Some("Random") {eprintln!("ok-extract: UncensorSelector Random body choice is unresolved; keeping base mesh");}
        else {eprintln!("ok-extract: base body kept: card body {explicit:?} / configured {default:?} not among {} installed bodies", sources.len());}
        return None;
    };
    Some(selected)
}

/// That body's bundle bytes. `Default.Body.*` is the game's own `abdata/chara/oo_base.unity3d`; every other
/// registered body is an entry inside its zipmod.
pub(crate) fn uncensor_body_for_card(game_root:&Path,explicit:Option<&str>,sex:i32)->Option<(UncensorBodySource,Vec<u8>)> {
    let _spot=crate::profile::spot("uncensor_body_for_card");
    let source=body_source_for_card(game_root,explicit,sex)?;
    if matches!(source.guid.as_str(),"Default.Body.Female"|"Default.Body.Male") {
        return crate::gamefs::read_source(&source.zipmod).ok().map(|b| (source, b.to_vec()));
    }
    let want=format!("abdata/{}",source.file.replace('\\',"/")).to_ascii_lowercase();
    let Some(bytes)=zipmod_entry_suffix(&source.zipmod,&want) else {
        crate::ok_log!("ok-extract: base body kept: {} ({}) has no {want}", source.guid, source.zipmod.display());
        return None;
    };
    Some((source,(*bytes).clone()))
}

/// The bytes of the zipmod entry named `want` (lower case, `/`), or ending in `/want`; read once per archive
/// generation (the uncensor bundles every card opens cost ~0.2 s to inflate each time).
fn zipmod_entry_suffix(zipmod: &Path, want: &str) -> Option<Arc<Vec<u8>>> {
    crate::gamefs::zip_memo(&format!("entry_suffix {want}"), zipmod, || {
        let mut zip = crate::gamefs::open_zip(zipmod)?;
        for index in 0..zip.len() {
            let Ok(mut entry) = zip.by_index(index) else { continue };
            let name = entry.name().replace('\\', "/").to_ascii_lowercase();
            if name == want || name.ends_with(&format!("/{want}")) {
                let mut bytes = Vec::new();
                entry.read_to_end(&mut bytes).ok()?;
                return Some(Arc::new(bytes));
            }
        }
        None
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UncensorGenitalKind { Penis, Balls }

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct UncensorColorMatch {
    pub object: String,
    pub material: String,
    pub material_create: String,
    pub main_tex: String,
    pub color_mask: String,
}

#[derive(Clone, Debug)]
pub(crate) struct UncensorGenitalSource {
    pub kind: UncensorGenitalKind,
    pub guid: String,
    pub display_name: String,
    pub file: String,
    pub asset: String,
    pub allow_random: bool,
    pub color_matches: Vec<UncensorColorMatch>,
    pub zipmod: PathBuf,
}

pub(crate) fn mosaic_uncensor(guid: &str, display: &str) -> bool {
    let guid = guid.trim();
    let display = display.trim();
    guid.eq_ignore_ascii_case("Default.Penis")
        || guid.eq_ignore_ascii_case("Default.Balls")
        || display.eq_ignore_ascii_case("Mosaic Penis")
        || display.eq_ignore_ascii_case("Mosaic Balls")
        || display.to_ascii_lowercase().contains("mosaic")
}

fn uncensor_config_value(text: &str, key: &str) -> Option<String> {
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            section = &line[1..line.len() - 1];
            continue;
        }
        if !section.eq_ignore_ascii_case("Config") || line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some((found, value)) = line.split_once('=') {
            if found.trim() == key {
                let value = value.trim();
                if !value.is_empty() { return Some(value.to_string()); }
            }
        }
    }
    None
}

fn uncensor_excluded_guids(text: &str, key: &str) -> Vec<String> {
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') && line.ends_with(']') {
            section = &line[1..line.len() - 1];
            continue;
        }
        if !section.eq_ignore_ascii_case("Random Excluded") || line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some((found, value)) = line.split_once('=') {
            if found.trim() == key {
                return value.split([',', ';']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
            }
        }
    }
    Vec::new()
}

fn genital_blocks(xml: &str, tag: &str) -> Vec<String> {
    let mut out = Vec::new();
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let lower = xml.to_ascii_lowercase();
    let mut from = 0;
    while let Some(at) = lower[from..].find(&open.to_ascii_lowercase()) {
        let start = from + at + open.len();
        let Some(end) = lower[start..].find(&close.to_ascii_lowercase()) else { break };
        out.push(xml[start..start + end].to_string());
        from = start + end + close.len();
    }
    out
}

fn color_matches_in(block: &str) -> Vec<UncensorColorMatch> {
    genital_blocks(block, "colorMatch").into_iter().filter_map(|part| {
        let object = extract_tag(&part, "object")?;
        let material = extract_tag(&part, "material")?;
        let material_create = extract_tag(&part, "materialCreate")?;
        let main_tex = extract_tag(&part, "mainTex")?;
        let color_mask = extract_tag(&part, "colorMask")?;
        if object.is_empty() || material.is_empty() || material_create.is_empty()
            || main_tex.is_empty() || color_mask.is_empty() {
            return None;
        }
        Some(UncensorColorMatch { object, material, material_create, main_tex, color_mask })
    }).collect()
}

fn uncensor_genital_descriptors(xml: &str, zipmod: &Path) -> Vec<UncensorGenitalSource> {
    let mut out = Vec::new();
    for (tag, kind) in [("penis", UncensorGenitalKind::Penis), ("balls", UncensorGenitalKind::Balls)] {
        for block in genital_blocks(xml, tag) {
            let Some(guid) = extract_tag(&block, "guid").filter(|s| !s.is_empty()) else { continue };
            let Some(file) = extract_tag(&block, "file").filter(|s| !s.is_empty()) else { continue };
            let Some(asset) = extract_tag(&block, "asset").filter(|s| !s.is_empty()) else { continue };
            let display_name = extract_tag(&block, "displayName").filter(|s| !s.is_empty()).unwrap_or_else(|| guid.clone());
            let allow = extract_tag(&block, "allowRandom").map(|s| {
                let s = s.to_ascii_lowercase();
                s != "false" && s != "0"
            }).unwrap_or(true);
            out.push(UncensorGenitalSource {
                kind, guid, display_name, file, asset, allow_random: allow,
                color_matches: color_matches_in(&block), zipmod: zipmod.to_path_buf(),
            });
        }
    }
    out
}

/// .NET Framework `System.Random`, the generator UncensorSelector seeds with
/// `birthDay + personality + (int)(voicePitch * 100)`.
fn dotnet_random_ints(seed: i32, maxima: &[i32]) -> Vec<i32> {
    const MBIG: i32 = i32::MAX;
    const MSEED: i32 = 161803398;
    let subtraction = if seed == i32::MIN { i32::MAX } else { seed.abs() };
    let mut seed_array = [0i32; 56];
    let mut mj: i32 = MSEED - subtraction;
    seed_array[55] = mj;
    let mut mk: i32 = 1;
    for i in 1..55 {
        let ii = (21 * i) % 55;
        seed_array[ii] = mk;
        let mut diff = mj as i64 - mk as i64;
        if diff < 0 { diff += MBIG as i64; }
        mk = diff as i32;
        mj = seed_array[ii];
    }
    for _ in 1..5 {
        for i in 1..56 {
            let mut value = seed_array[i] as i64 - seed_array[1 + (i + 30) % 55] as i64;
            if value < 0 { value += MBIG as i64; }
            seed_array[i] = value as i32;
        }
    }
    let mut inext = 0i32;
    let mut inextp = 21i32;
    let mut sample = || -> i32 {
        inext += 1;
        inextp += 1;
        if inext >= 56 { inext = 1; }
        if inextp >= 56 { inextp = 1; }
        let mut ret = seed_array[inext as usize] - seed_array[inextp as usize];
        if ret == MBIG { ret -= 1; }
        if ret < 0 { ret += MBIG; }
        seed_array[inext as usize] = ret;
        ret
    };
    maxima.iter().map(|max| (sample() as f64 * (1.0 / MBIG as f64) * *max as f64) as i32).collect()
}

fn select_uncensor_genital<'a>(
    sources: &'a [UncensorGenitalSource],
    kind: UncensorGenitalKind,
    explicit: Option<&str>,
    configured: Option<&str>,
    excluded: &[String],
    seed: i32,
) -> Option<&'a UncensorGenitalSource> {
    let same: Vec<&UncensorGenitalSource> = sources.iter().filter(|s| s.kind == kind).collect();
    let usable = |s: &UncensorGenitalSource| !mosaic_uncensor(&s.guid, &s.display_name);
    if let Some(guid) = explicit.map(str::trim).filter(|s| !s.is_empty() && !mosaic_uncensor(s, "")) {
        if let Some(found) = same.iter().rev().find(|s| s.guid == guid && usable(s)) {
            return Some(*found);
        }
    }
    if let Some(name) = configured.map(str::trim).filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("Random")) {
        if let Some(found) = same.iter().rev().find(|s| s.display_name.eq_ignore_ascii_case(name) && usable(s)) {
            return Some(*found);
        }
    }
    let mut pool: Vec<&UncensorGenitalSource> = same.into_iter().filter(|s| s.allow_random && usable(s)
        && !excluded.iter().any(|g| g.eq_ignore_ascii_case(&s.guid))).collect();
    if pool.is_empty() { return None; }
    pool.sort_by(|a, b| a.guid.cmp(&b.guid).then_with(|| a.zipmod.cmp(&b.zipmod)));
    let index = dotnet_random_ints(seed, &[pool.len() as i32])[0];
    pool.get(index as usize).copied()
}

/// Whether the part is shown at all, as `UncensorSelector` decides it (KK_UncensorSelector `OnReload`, read from
/// the decompiled plugin 2026-12-04):
///
/// ```text
/// DisplayPenis = sex == 0;                                        // the default, before the card is read
/// DisplayBalls = sex == 0 || DefaultFemaleDisplayBalls.Value;
/// … the card's own "DisplayPenis" / "DisplayBalls" then override them …
/// if (!GenderBender && !InsideStudio) { DisplayPenis = DisplayBalls = sex == 0; }  // the config switch wins
/// ```
///
/// So a **female card that says nothing shows no penis**: the configured `Default Female Penis` answers "which
/// one", never "whether". Until 2026-12-04 the open attached one to every card, which put `o_dankon` on every
/// female KK card (the config's `Default Female Penis = Random` then picked one by guid order).
/// This is only the **first** of the two gates; `genital_shown` is the decision that runs.
/// It can be tested without an installation, which is why the config arrives as text.
fn genital_displayed_with(config: Option<&str>, kind: UncensorGenitalKind, sex: i32, card: Option<bool>) -> bool {
    // "Genderbender Allowed = false" means girls never have a penis and boys always do, whatever the card says.
    if config.and_then(|text| uncensor_config_flag(text, "Genderbender Allowed")) == Some(false) {
        return sex == 0;
    }
    let default = match kind {
        UncensorGenitalKind::Penis => sex == 0,
        UncensorGenitalKind::Balls => sex == 0
            || config.and_then(|text| uncensor_config_flag(text, "Default Female Balls Display")).unwrap_or(false),
    };
    card.unwrap_or(default)
}

#[test]
fn genital_display_follows_the_card_then_the_sex_never_the_configured_default() {
    use UncensorGenitalKind::{Balls, Penis};
    let on = "[Config]\nGenderbender Allowed = true\nDefault Female Penis = Random\nDefault Female Balls Display = false\n";
    let balls_on = "[Config]\nGenderbender Allowed = true\nDefault Female Balls Display = true\n";
    let off = "[Config]\nGenderbender Allowed = false\nDefault Female Balls Display = true\n";
    // A female card that says nothing shows neither, however the defaults name one ("which", not "whether").
    assert!(!genital_displayed_with(Some(on), Penis, 1, None));
    assert!(!genital_displayed_with(Some(on), Balls, 1, None));
    // A male card shows both by default.
    assert!(genital_displayed_with(Some(on), Penis, 0, None));
    assert!(genital_displayed_with(Some(on), Balls, 0, None));
    // The card's own value wins either way (a genderbender female, or a male who hides them).
    assert!(genital_displayed_with(Some(on), Penis, 1, Some(true)));
    assert!(!genital_displayed_with(Some(on), Penis, 0, Some(false)));
    // Female balls follow `Default Female Balls Display`, and only when the card says nothing.
    assert!(genital_displayed_with(Some(balls_on), Balls, 1, None));
    assert!(!genital_displayed_with(Some(balls_on), Balls, 1, Some(false)));
    // Genderbender off: the sex decides, whatever the card or the other keys say.
    for (kind, sex, card, want) in [(Penis, 1, Some(true), false), (Balls, 1, Some(true), false),
        (Penis, 0, Some(false), true), (Balls, 0, Some(false), true)] {
        assert_eq!(genital_displayed_with(Some(off), kind, sex, card), want, "{kind:?} sex={sex} card={card:?}");
    }
    // No configuration at all: the sex decides, and female balls stay off (the plugin's own default is false).
    assert!(!genital_displayed_with(None, Penis, 1, None));
    assert!(!genital_displayed_with(None, Balls, 1, None));
    assert!(genital_displayed_with(None, Penis, 0, None));
}

/// **The decision that actually runs**: both gates, in the order `extract.rs` applies them -- the plugin's
/// `DisplayPenis`/`DisplayBalls` and the game's `fileStatus.visibleSonAlways`. The two conjuncts have a gate
/// each (`genital_display_follows_the_card_then_the_sex_never_the_configured_default`,
/// `card::the_son_gate_is_open_outside_studio_and_closed_for_a_studio_add`), **and neither of them covers the
/// conjunction**: drop `&& son_is_drawn` and both stay green while the answer changes.
/// `studio`: this open is a Studio add (`card::son_gate_is_studio`); `visible_son`: the `OK_VISIBLE_SON` test override.
pub(crate) fn genital_shown(
    game_root: &Path,
    kind: UncensorGenitalKind,
    sex: i32,
    card: Option<bool>,
    visible_son: Option<&str>,
    studio: bool,
) -> bool {
    genital_shown_with(uncensor_config_text(game_root).as_deref(), kind, sex, card, visible_son, studio)
}

fn genital_shown_with(
    config: Option<&str>,
    kind: UncensorGenitalKind,
    sex: i32,
    card: Option<bool>,
    visible_son: Option<&str>,
    studio: bool,
) -> bool {
    genital_displayed_with(config, kind, sex, card) && crate::card::son_is_drawn_with(visible_son, studio)
}

#[test]
fn the_genital_shown_decision_needs_both_gates() {
    use UncensorGenitalKind::{Balls, Penis};
    let on = "[Config]\nGenderbender Allowed = true\nDefault Female Penis = Random\nDefault Female Balls Display = false\n";
    // The claim: a female card that does not write `DisplayPenis`/`DisplayBalls` is not shown either part.
    // `visible_son = Some("1")` on purpose: with the second conjunct **true**, this leg can only pass because
    // the first one refused, so it says which half did the work. (With `None` it would pass for both reasons at
    // once, and could not tell them apart.)
    //
    // `Default Female Balls Display = false` is **not** a convenience: with that key true a silent female card
    // really is shown balls, by the plugin's own `OnReload`, so "a silent female card gets neither" is only true
    // for this half of the key. The first draft of this gate set it `true` and asserted false anyway -- the gate
    // caught the assertion, not the code. The key's own two answers stay pinned by
    // `genital_display_follows_the_card_then_the_sex_never_the_configured_default`; this gate is about the
    // conjunction, and it uses the value the measured installation has (12/12 cards, `Balls displayed=false`).
    // Both cases of the second gate: the first gate must refuse a silent female card in Studio and outside it.
    for studio in [false, true] {
        for kind in [Penis, Balls] {
            assert!(!genital_shown_with(Some(on), kind, 1, None, Some("1"), studio), "female {kind:?} {studio}");
            assert!(!genital_shown_with(Some(on), kind, 1, None, None, studio), "female unforced {kind:?} {studio}");
        }
    }
    // And the balls key really can outvote the card's silence, so the leg above is not passing for free.
    let balls_on = "[Config]\nGenderbender Allowed = true\nDefault Female Balls Display = true\n";
    assert!(genital_shown_with(Some(balls_on), Balls, 1, None, Some("1"), false));
    assert!(!genital_shown_with(Some(balls_on), Penis, 1, None, Some("1"), false));
    // Outside Studio a male card is shown both with **nothing** asking -- the maker, normal play, the H scene and
    // the one-on-one (`UncensorSelector.cs:468` writes `DisplayPenis` there). This is the leg the 12-04 cut had wrong:
    // it answered false here, and the one-on-one's man had no son (2026-12-16).
    for kind in [Penis, Balls] {
        assert!(genital_shown_with(Some(on), kind, 0, None, None, false), "male, not Studio {kind:?}");
    }
    // Reverse test, second conjunct: a Studio add with nothing overriding is not shown -- the leg that fails if
    // `&& son_is_drawn` is dropped from the conjunction, which is the whole reason this gate exists.
    for kind in [Penis, Balls] {
        assert!(!genital_shown_with(Some(on), kind, 0, None, None, true), "male, Studio add {kind:?}");
    }
    // And in Studio the card's own value still cannot outvote the second gate (c12: `DisplayPenis = true`, no son
    // drawn); the test override can.
    assert!(!genital_shown_with(Some(on), Penis, 0, Some(true), None, true));
    assert!(genital_shown_with(Some(on), Penis, 0, Some(true), Some("1"), true));
    // The override also closes it outside Studio, so a test can ask for the Studio picture anywhere.
    assert!(!genital_shown_with(Some(on), Penis, 0, None, Some("0"), false));
}

fn genital_config_key(kind: UncensorGenitalKind, sex: i32) -> &'static str {
    match (kind, sex) {
        (UncensorGenitalKind::Penis, 0) => "Default Male Penis",
        (UncensorGenitalKind::Penis, _) => "Default Female Penis",
        (UncensorGenitalKind::Balls, 0) => "Default Male Balls",
        (UncensorGenitalKind::Balls, _) => "Default Female Balls",
    }
}

fn genital_exclude_key(kind: UncensorGenitalKind, sex: i32) -> &'static str {
    match (kind, sex) {
        (UncensorGenitalKind::Penis, 0) => "Male Penis",
        (UncensorGenitalKind::Penis, _) => "Female Penis",
        (UncensorGenitalKind::Balls, 0) => "Male Balls",
        (UncensorGenitalKind::Balls, _) => "Female Balls",
    }
}

/// One `UncensorSelector` configuration flag of an installation, for saying in the log which input decided
/// something (`extract.rs`'s `uncensor … displayed=` line). None when the file or the key is not there.
pub(crate) fn uncensor_config_flag_of(game_root: &Path, key: &str) -> Option<bool> {
    uncensor_config_text(game_root).as_deref().and_then(|text| uncensor_config_flag(text, key))
}

pub(crate) fn uncensor_config_flag(text: &str, key: &str) -> Option<bool> {
    uncensor_config_value(text, key).map(|value| {
        let value = value.to_ascii_lowercase();
        value != "false" && value != "0"
    })
}

/// The installed penis or balls prefab. A saved mosaic GUID and the built-in
/// Mosaic Penis / Mosaic Balls defaults are never returned.
pub(crate) fn uncensor_genital_for_card(
    game_root: &Path,
    kind: UncensorGenitalKind,
    explicit: Option<&str>,
    sex: i32,
    seed: i32,
) -> Option<(UncensorGenitalSource, Vec<u8>)> {let _spot=crate::profile::spot("uncensor_genital_for_card");
    let config = uncensor_config_text(game_root);
    let configured = config.as_deref().and_then(|text| uncensor_config_value(text, genital_config_key(kind, sex)));
    let excluded = config.as_deref().map(|text| uncensor_excluded_guids(text, genital_exclude_key(kind, sex))).unwrap_or_default();
    if explicit.is_some_and(|g| mosaic_uncensor(g, "")) {
        eprintln!("ok-extract: card {:?} guid is the mosaic default; using the installed uncensor", kind);
    }
    let installed = uncensor_sources(game_root);
    let sources = &installed.1;
    let selected = select_uncensor_genital(sources, kind, explicit, configured.as_deref(), &excluded, seed)?.clone();
    if configured.as_deref().is_some_and(|name| name.eq_ignore_ascii_case("Random"))
        && explicit.map(str::trim).filter(|s| !s.is_empty() && !mosaic_uncensor(s, "")).is_none() {
        eprintln!("ok-extract: uncensor {:?} random guid={} display={} (candidates sorted by guid; the game registry order is not stored)",
            kind, selected.guid, selected.display_name);
    }
    let want = format!("abdata/{}", selected.file.replace('\\', "/")).to_ascii_lowercase();
    if let Some(bytes) = zipmod_entry_suffix(&selected.zipmod, &want) { return Some((selected, (*bytes).clone())); }
    eprintln!("ok-extract: uncensor {:?} bundle missing file={}", kind, selected.file);
    None
}

#[test]
fn body_sex_follows_the_resolved_body_not_the_card() {
    // `UncensorSelector.cs:1209-1223` registers the asset, the body material and the colour mask per
    // registered body, and `:157` keeps a cross-sex GUID while Genderbender is allowed, so **a male card
    // naming `Default.Body.Female` is drawn with the female body**. Taking it from the card is what put
    // c12's male belly through its female jacket. `default_body_source` is pure, so no game is needed.
    let no_game = Path::new("X:/NoGame");
    let female = default_body_source(Some("Default.Body.Female"), no_game).expect("registered body");
    assert_eq!((female.sex, female.asset.as_str(), female.body_material.as_str(), female.color_mask.as_str()),
        (1, "p_cf_body_00", "cf_m_body", "cf_body_00_mc"), "a male card's named female body stays female");
    let male = default_body_source(Some("Default.Body.Male"), no_game).expect("registered body");
    assert_eq!((male.sex, male.asset.as_str(), male.body_material.as_str(), male.color_mask.as_str()),
        (0, "p_cm_body_00", "cm_m_body", "cm_body_00_mc"), "and the male one stays male");
    // The other arm: a card that names no registered body keeps its own sex (nothing resolves, so there
    // is no body to follow). Without this line the assertions above also pass if the rule ignored the GUID.
    assert!(default_body_source(None, no_game).is_none(), "no GUID resolves to no registered body");
    assert!(default_body_source(Some("bp.sac_innie"), no_game).is_none(), "a third-party body is not this pair");
    // **And the rule as the call sites ask it.** The assertions above only describe the descriptor table,
    // which was already right before the fix: flipping `body_sex_for_card` back to the card's sex left
    // them all green (2026-12-12, the negative arm), so they are not a gate for what the six call sites
    // read. These two are: `Default.Body.Female` on a male card answers 1, and a card that names no
    // registered body answers its own sex. `default_body_source` touches no file, so X:/NoGame is enough.
    assert_eq!(body_sex_for_card(no_game, Some("Default.Body.Female"), 0), 1,
        "a male card naming the female body is drawn with the female body's assets");
    assert_eq!(body_sex_for_card(no_game, Some("Default.Body.Male"), 1), 0, "and the other way round");
    assert_eq!(body_sex_for_card(no_game, None, 0), 0, "a card that names no body keeps its own sex");
}

#[test]
fn uncensor_draw_source_uses_nested_metadata_and_sex_defaults() {
    let xml="<body><guid>a</guid><sex>female</sex><oo_base><file>chara/a.unity3d</file><mm_base>chara/custom.unity3d</mm_base><material>custom_draw</material></oo_base></body><body><guid>b</guid><sex>male</sex><oo_base><file>chara/b.unity3d</file><mm_base> </mm_base><material></material></oo_base></body>";
    let sources=uncensor_body_descriptors(xml,Path::new("test.zipmod"));
    assert_eq!(sources.len(),2);
    assert_eq!(sources[0].mm_base,"chara/custom.unity3d");
    assert_eq!(sources[0].body_material,"custom_draw");
    assert_eq!(sources[1].mm_base,"chara/mm_base.unity3d");
    assert_eq!(sources[1].body_material,"cm_m_body");
    assert_eq!(sources[1].color_mask,"cm_body_00_mc");
    let source=uncensor_body_descriptors("<body><guid>custom</guid><sex>female</sex><oo_base><file>chara/body.unity3d</file><mainTex>custom_skin</mainTex><colorMask>custom_mask</colorMask></oo_base></body>",Path::new("test.zipmod"));
    assert_eq!(source[0].main_texture,"custom_skin");
    assert_eq!(source[0].color_mask,"custom_mask");
}

#[test]
fn uncensor_saved_guid_precedes_configured_body_and_uses_exact_sex_key() {
    let sources=uncensor_body_descriptors("<body><guid>a</guid><displayName>Saved</displayName><sex>female</sex><oo_base><file>chara/a.unity3d</file></oo_base></body><body><guid>b</guid><displayName>Configured</displayName><sex>female</sex><oo_base><file>chara/b.unity3d</file><asset>custom_body</asset></oo_base></body>",Path::new("test.zipmod"));
    let config="[Config]\nDefault Male Body = Random\nDefault Female Body = [Female] Configured\nDefault Female Body In Maker = [Female] Saved\n[Random Excluded]\nDefault Female Body = Wrong";
    assert_eq!(uncensor_config_default(config,1).as_deref(),Some("[Female] Configured"));
    assert_eq!(select_uncensor_body(&sources,Some("a"),Some("[Female] Configured")).unwrap().guid,"a");
    assert_eq!(select_uncensor_body(&sources,None,Some("[Female] Configured")).unwrap().asset,"custom_body");
    assert_eq!(select_uncensor_body(&sources,Some("missing"),Some("[Female] Configured")).unwrap().guid,"b");
    assert_eq!(select_uncensor_body(&sources,Some("Default.Body.Female"),Some("[Female] Configured")).unwrap().guid,"b");
    assert!(select_uncensor_body(&sources,None,Some("Random")).is_none());
}

#[test]
#[ignore="installed card body GUID and configured UncensorSelector source"]
fn new_cards_uncensor_body_sources() {
    let game=&crate::test_support::game_path("");
    for name in ["KK_226176.png","KK_384914.png","KK_398302.png","弹丸论破 - 七海千秋3.png"] {
        let card=crate::card::parse_card(&game.join("UserData/chara/female").join(name)).unwrap();
        let config=crate::gamefs::read_to_string(game.join("BepInEx/config/com.deathweasel.bepinex.uncensorselector.cfg")).unwrap();
        eprintln!("BODY SOURCE card={name} saved={:?} sex={} configured={:?}",card.body_guid,card.sex,uncensor_config_default(&config,card.sex));
        let (selected,bytes)=uncensor_body_for_card(game,card.body_guid.as_deref(),card.sex).expect("installed body choice");
        eprintln!("BODY SELECTED {} {} bytes={}",selected.guid,selected.asset,bytes.len());
        assert_eq!(selected.guid,if name=="KK_226176.png" {"SAC.innie2"} else {"BP.profundis"});
        let bundle=crate::unity::parse_bundle_ref(&bytes);
        let (meshes,_)=bundle.meshes_for_maindata(&selected.asset);
        let body:Vec<_>=meshes.iter().filter(|m|m.name=="o_body_a").collect();
        eprintln!("BODY MESHES count={} body={:?}",meshes.len(),body.iter().map(|m|(m.positions.len(),m.weights.len(),m.bone_names.len())).collect::<Vec<_>>());
        assert!(body.iter().any(|m|m.positions.len()==if name=="KK_226176.png" {9080} else {9823} && !m.weights.is_empty()),"selected prefab must include native body geometry and skin weights");
        let native_root=game.join("mesh_dump").join(name);
        let native_path=crate::gamefs::read_dir(&native_root).unwrap().filter_map(Result::ok)
            .filter(|entry|entry.path().ok_is_dir()).flat_map(|entry|crate::gamefs::read_dir(entry.path()).unwrap().filter_map(Result::ok))
            .map(|entry|entry.path()).find(|path|path.file_name().unwrap().to_string_lossy().ends_with("_o_body_a.json")).unwrap();
        let native:serde_json::Value=serde_json::from_slice(&crate::gamefs::read(native_path).unwrap()).unwrap();
        let mesh=body.iter().find(|m|m.positions.len()==native["mesh"]["vertexCount"].as_u64().unwrap() as usize).unwrap();
        let weights=native["mesh"]["boneWeights"].as_array().unwrap();
        assert_eq!(weights.len(),mesh.weights.len());
        let mut max_error=0f32;
        for (i,row) in weights.iter().enumerate() {for axis in 0..4 {
            let weight=row[format!("w{axis}")].as_f64().unwrap() as f32;
            max_error=max_error.max((weight-mesh.weights[i][axis]).abs());
            if weight>1e-6 {assert_eq!(row[format!("i{axis}")].as_u64().unwrap() as u16,mesh.bone_idx[i][axis],"native skin index vertex={i} axis={axis}");}
        }}
        assert!(max_error<1e-6,"native source skin weight error {max_error}");
        for (i,row) in native["bones"].as_array().unwrap().iter().enumerate() {
            assert_eq!(row["transform"]["name"].as_str().unwrap(),mesh.bone_names[i],"native SMR bone order index={i}");
        }
        eprintln!("BODY NATIVE weights={} max_error={max_error} bones={}",weights.len(),mesh.bone_names.len());
    }
}

#[test]
fn uncensor_genital_selects_named_penis_and_never_mosaic() {
    let xml = r#"<KK_UncensorSelector>
        <penis><guid>SoS</guid><displayName>SoS</displayName><file>chara/sos.unity3d</file><asset>sos_dick</asset>
            <colorMatch><object>o_dankon</object><material>cm_m_dankon</material><materialCreate>cm_m_dankon_create</materialCreate><mainTex>cm_dankon_00_t</mainTex><colorMask>cm_dankon_00_mc</colorMask></colorMatch>
        </penis>
        <penis><guid>animal42069.BP_Cartoon</guid><displayName>BP Cartoon</displayName><file>chara/bp_cartoon.unity3d</file><asset>cartoon_uncensor</asset><allowRandom>true</allowRandom>
            <colorMatch><object>o_dankon</object><material>cm_m_dankon</material><materialCreate>cm_m_dankon_create</materialCreate><mainTex>cm_dankon_00_t</mainTex><colorMask>cm_dankon_00_mc</colorMask></colorMatch>
        </penis>
        <penis><guid>Default.Penis</guid><displayName>Mosaic Penis</displayName><file>chara/oo_base.unity3d</file><asset>p_cm_body_00</asset></penis>
        <balls><guid>bp.balls.color_match</guid><displayName>BP Balls</displayName><file>chara/bp_balls.unity3d</file><asset>balls</asset>
            <colorMatch><object>o_dan_f</object><material>cm_m_dan_f</material><materialCreate>cm_m_dan_f_create</materialCreate><mainTex>cm_dan_f_00_t</mainTex><colorMask>cm_dan_f_00_mc</colorMask></colorMatch>
        </balls>
        <balls><guid>mosaic.balls</guid><displayName>Mosaic Balls</displayName><file>chara/oo_base.unity3d</file><asset>p_cm_body_00</asset></balls>
    </KK_UncensorSelector>"#;
    let sources = uncensor_genital_descriptors(xml, Path::new("pack.zipmod"));
    assert_eq!(sources.len(), 5);
    assert_eq!(sources[1].color_matches[0].main_tex, "cm_dankon_00_t");
    let config = "[Config]\nDefault Male Penis = BP Cartoon\nDefault Male Balls = Random\nDefault Female Penis = Mosaic Penis\n[Random Excluded]\nMale Penis = SoS\n";
    assert_eq!(uncensor_config_value(config, "Default Male Penis").as_deref(), Some("BP Cartoon"));
    let excluded = uncensor_excluded_guids(config, "Male Penis");
    let named = select_uncensor_genital(&sources, UncensorGenitalKind::Penis, None, Some("BP Cartoon"), &excluded, 72).unwrap();
    assert_eq!(named.guid, "animal42069.BP_Cartoon");
    let saved = select_uncensor_genital(&sources, UncensorGenitalKind::Penis, Some("SoS"), Some("BP Cartoon"), &excluded, 72).unwrap();
    assert_eq!(saved.guid, "SoS");
    let mosaic_card = select_uncensor_genital(&sources, UncensorGenitalKind::Penis, Some("Default.Penis"), Some("BP Cartoon"), &excluded, 72).unwrap();
    assert_eq!(mosaic_card.guid, "animal42069.BP_Cartoon");
    let female_mosaic_config = select_uncensor_genital(&sources, UncensorGenitalKind::Penis, None, Some("Mosaic Penis"), &excluded, 72).unwrap();
    assert_eq!(female_mosaic_config.guid, "animal42069.BP_Cartoon");
    let balls = select_uncensor_genital(&sources, UncensorGenitalKind::Balls, Some("mosaic.balls"), Some("Mosaic Balls"), &[], 1).unwrap();
    assert_eq!(balls.guid, "bp.balls.color_match");
    let only_mosaic: Vec<_> = sources.iter().filter(|s| mosaic_uncensor(&s.guid, &s.display_name)).cloned().collect();
    assert!(select_uncensor_genital(&only_mosaic, UncensorGenitalKind::Penis, None, Some("Mosaic Penis"), &[], 1).is_none());
}

#[test]
fn dotnet_random_matches_framework_system_random() {
    assert_eq!(dotnet_random_ints(42, &[10, 100]), vec![6, 14]);
    assert_eq!(dotnet_random_ints(1, &[5, 5]), vec![1, 0]);
    assert_eq!(dotnet_random_ints(72, &[8]), vec![2]);
}

#[test]
#[ignore = "installed KoikatuSunshine uncensor skin"]
fn installed_uncensor_penis_and_body_skin_are_not_black() {
    let game = &crate::test_support::game_path("");
    let config = crate::gamefs::read_to_string(game.join("BepInEx/config/com.deathweasel.bepinex.uncensorselector.cfg")).unwrap();
    let (penis, bytes) = uncensor_genital_for_card(game, UncensorGenitalKind::Penis, None, 0, 0).expect("male penis");
    assert!(!mosaic_uncensor(&penis.guid, &penis.display_name));
    if uncensor_config_value(&config, "Default Male Penis").as_deref() == Some("BP Cartoon") {
        assert_eq!(penis.guid, "animal42069.BP_Cartoon");
    }
    let bundle = crate::unity::parse_bundle_cached(bytes);
    let part = penis.color_matches.first().expect("penis color match");
    let main = bundle.texture_png_named(&part.main_tex).expect("penis main texture");
    let mask = bundle.texture_png_named(&part.color_mask).expect("penis color mask");
    let skin = [0.78f32, 0.56, 0.46, 1.0];
    let baked = crate::unity::apply_body_create_colors_sampled(&main, &mask, skin, skin, [1.0; 4], false).expect("penis bake");
    let image = crate::teximg::load_from_memory(&baked).unwrap().into_rgba8();
    let mut sum = 0u64;
    let mut lit = 0u64;
    for pixel in image.pixels() {
        sum += pixel[0] as u64 + pixel[1] as u64 + pixel[2] as u64;
        if pixel[0] > 40 || pixel[1] > 30 { lit += 1; }
    }
    let count = image.pixels().len() as u64;
    let mean = sum as f64 / (count as f64 * 3.0);
    let (meshes, _) = bundle.meshes_for_maindata(&penis.asset);
    let dick = meshes.iter().find(|m| m.name.eq_ignore_ascii_case("o_dankon")).expect("o_dankon");
    eprintln!("PENIS guid={} mean={mean:.1} lit={lit}/{count} verts={} weights={} shader={}",
        penis.guid, dick.positions.len(), dick.weights.len(),
        dick.mat.as_ref().map(|m| m.shader.as_str()).unwrap_or("none"));
    assert!(mean > 20.0, "penis skin mean {mean} is black");
    assert!(lit * 5 > count, "penis skin is mostly black");
    assert!(!dick.weights.is_empty(), "penis mesh is not skinned");
    let (balls, ball_bytes) = uncensor_genital_for_card(game, UncensorGenitalKind::Balls, None, 0, 72).expect("balls");
    assert!(!mosaic_uncensor(&balls.guid, &balls.display_name));
    let ball_bundle = crate::unity::parse_bundle_cached(ball_bytes);
    let ball_part = balls.color_matches.first().expect("balls color match");
    let ball_main = ball_bundle.texture_png_named(&ball_part.main_tex).expect("balls main");
    let ball_mask = ball_bundle.texture_png_named(&ball_part.color_mask).expect("balls mask");
    let ball_baked = crate::unity::apply_body_create_colors_sampled(&ball_main, &ball_mask, skin, skin, [1.0; 4], false).expect("balls bake");
    let ball_image = crate::teximg::load_from_memory(&ball_baked).unwrap().into_rgba8();
    let ball_mean = ball_image.pixels().map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64).sum::<u64>() as f64
        / (ball_image.pixels().len() as f64 * 3.0);
    eprintln!("BALLS guid={} display={} mean={ball_mean:.1}", balls.guid, balls.display_name);
    assert!(ball_mean > 20.0, "balls skin mean {ball_mean} is black");
    let (body, body_bytes) = uncensor_body_for_card(game, None, 1).expect("female body");
    let body_bundle = crate::unity::parse_bundle_ref(&body_bytes);
    let body_main = body_bundle.texture_png_named(&body.main_texture).expect("vagina body main");
    let body_mask = body_bundle.texture_png_named(&body.color_mask).expect("vagina body mask");
    let vanilla = crate::unity::parse_bundle_cached(crate::gamefs::read(game.join("abdata/chara/oo_base.unity3d")).unwrap());
    let vanilla_main = vanilla.texture_png_named("cf_body_00_t");
    eprintln!("BODY guid={} main_bytes={} mask_bytes={} same_as_vanilla={}",
        body.guid, body_main.len(), body_mask.len(), vanilla_main.as_ref().is_some_and(|v| v == &body_main));
    let body_baked = crate::unity::apply_body_create_colors_sampled(&body_main, &body_mask, skin, skin, [1.0; 4], false).unwrap();
    let body_image = crate::teximg::load_from_memory(&body_baked).unwrap().into_rgba8();
    let body_mean = body_image.pixels().map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64).sum::<u64>() as f64
        / (body_image.pixels().len() as f64 * 3.0);
    assert!(body_mean > 20.0, "vagina/body skin mean {body_mean} is black");
    let (body_meshes, _) = body_bundle.meshes_for_maindata(&body.asset);
    let body_mesh = body_meshes.iter().find(|m| m.name.eq_ignore_ascii_case("o_body_a")).expect("o_body_a");
    let mut u0 = 1f32;
    let mut u1 = 0f32;
    let mut v0 = 1f32;
    let mut v1 = 0f32;
    let mut crotch = 0usize;
    for (i, weights) in body_mesh.weights.iter().enumerate() {
        let influenced = (0..4).any(|axis| weights[axis] > 0.2 && body_mesh.bone_names.get(body_mesh.bone_idx[i][axis] as usize)
            .is_some_and(|name| {
                let n = name.to_ascii_lowercase();
                n.contains("kokan") || n.contains("vagina")
            }));
        if !influenced { continue; }
        crotch += 1;
        let uv = body_mesh.uvs[i];
        u0 = u0.min(uv[0]); u1 = u1.max(uv[0]); v0 = v0.min(uv[1]); v1 = v1.max(uv[1]);
    }
    assert!(crotch > 0, "uncensor body has no vagina-weighted vertices");
    let w = body_image.width() as f32;
    let h = body_image.height() as f32;
    let x0 = (u0.clamp(0.0, 1.0) * (w - 1.0)).floor() as u32;
    let x1 = (u1.clamp(0.0, 1.0) * (w - 1.0)).ceil().min(w - 1.0) as u32;
    let y_top = ((1.0 - v1.clamp(0.0, 1.0)) * (h - 1.0)).floor() as u32;
    let y_bot = ((1.0 - v0.clamp(0.0, 1.0)) * (h - 1.0)).ceil().min(h - 1.0) as u32;
    let crop = image::imageops::crop_imm(&body_image, x0, y_top.min(y_bot), x1.saturating_sub(x0).max(1), y_bot.saturating_sub(y_top).max(1)).to_image();
    let crotch_mean = crop.pixels().map(|p| p[0] as u64 + p[1] as u64 + p[2] as u64).sum::<u64>() as f64
        / (crop.pixels().len() as f64 * 3.0);
    let dark = crop.pixels().filter(|p| p[0] < 20 && p[1] < 20 && p[2] < 20).count();
    eprintln!("CROTCH verts={crotch} uv=({u0:.3},{v0:.3})-({u1:.3},{v1:.3}) crop={}x{} mean={crotch_mean:.1}",
        crop.width(), crop.height());
    assert!(crotch_mean > 80.0 && crotch_mean < 220.0, "vagina island mean {crotch_mean} is not the uncensor skin bake");
    assert!(dark * 20 < crop.pixels().len(), "vagina island is mostly black");
}

fn extract_tag(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let lower = xml.to_ascii_lowercase();
    let o = lower.find(&open.to_ascii_lowercase())?;
    let start = o + open.len();
    let c = lower[start..].find(&close.to_ascii_lowercase())?;
    Some(xml_unescape(xml[start..start + c].trim()))
}

/// Text of an XML element as Sideloader reads it (`XDocument`): `&amp;` `&lt;` `&gt;` `&quot;` `&apos;` and numeric
/// references decoded. A manifest's `<guid>n3x7xp.bottom&amp;pantiesg02</guid>` is the GUID cards name as
/// `n3x7xp.bottom&pantiesg02`; read raw it matched nothing and the part fell back to the vanilla item of the same id
/// (C065's skirt, 2026-12-02). `OK_MANIFEST_UNESCAPE=0` reads the raw text, as before.
pub(crate) fn manifest_unescape_on() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("OK_MANIFEST_UNESCAPE").as_deref() != Ok("0"))
}
pub(crate) fn xml_unescape(text: &str) -> String {
    if !text.contains('&') || !manifest_unescape_on() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let decoded = rest.find(';').filter(|&end| end <= 12).and_then(|end| {
            let name = &rest[1..end];
            let ch = match name {
                "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''),
                _ => name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")).map(|h| u32::from_str_radix(h, 16))
                    .or_else(|| name.strip_prefix('#').map(|d| d.parse::<u32>()))
                    .and_then(|n| n.ok()).and_then(char::from_u32),
            }?;
            Some((ch, end + 1))
        });
        match decoded {
            Some((ch, len)) => { out.push(ch); rest = &rest[len..]; }
            None => { out.push('&'); rest = &rest[1..]; }
        }
    }
    out.push_str(rest);
    out
}

/// How a manifest text was stored before `xml_unescape` (indexes and caches built then still hold it), when that
/// differs from `text`: the five named entities escaped.
pub(crate) fn xml_escaped_form(text: &str) -> Option<String> {
    if !manifest_unescape_on() || !text.contains(['&', '<', '>', '"', '\'']) { return None; }
    Some(text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;"))
}

pub fn zipmod_unity3d_bytes(path: &Path) -> Vec<(String, Vec<u8>)> {
    zipmod_one_unity3d(path, "").into_iter().collect()
}

/// Read a single non-thumb .unity3d from a zipmod. Prefer `main_ab` when set.
pub fn zipmod_one_unity3d(path: &Path, main_ab: &str) -> Option<(String, Vec<u8>)> {
    zipmod_one_unity3d_arc(path, main_ab).map(|a| (a.0.clone(), a.1.to_vec()))
}

/// `zipmod_one_unity3d` without a copy of the bundle (a stored entry is mapped).
pub(crate) fn zipmod_one_unity3d_source(path: &Path, main_ab: &str) -> Option<(String, crate::unity::SourceBytes)> {
    zipmod_one_unity3d_arc(path, main_ab).map(|a| (a.0.clone(), a.1.clone()))
}

/// The cache key of one archive lookup. An archive under `mods/` is served by the library's own recorded index **and**
/// by the mounted card pack's overlay (gamefs::open_zip), and only the second varies: the library records
/// `[nashi]Babydoll.zipmod`'s entry names but not its bundle, because that bundle is a third-party model the library
/// does not keep, so the archive reads as empty with no pack mounted and whole with C000's pack mounted. The mount
/// therefore belongs in the key (`entries::memo_scope`, the same three parts `pack_memo` keys on).
fn zip_ab_key(path: &Path, want: &str, named: bool) -> (PathBuf, String) {
    (path.to_path_buf(), format!("{}{}{want}", crate::entries::memo_scope(), if named { "\nnamed\n" } else { "\n" }))
}

#[cfg(test)]
mod zip_ab_key_tests {
    use super::*;
    /// The symptom this key exists for: the same archive looked up under two mounts must not share one answer.
    /// The first three asserts say what two mounts must do; the fourth is the one that holds `zip_ab_key` to it,
    /// because the mount comes from process state a unit test cannot set.
    /// (Negative test, by hand: drop `memo_scope()` from `zip_ab_key` and the fourth assert fails -- checked
    /// 2026-12-02, `assertion left == right failed` at this test. End to end, the reader's 1-on-1 then fails to open
    /// C000 outfit 2 again with `okLt override abdata/chara/nashi/ns_babydoll.unity3d`, Docs/ERROR_LOG.md.)
    #[test]
    fn one_mount_does_not_answer_for_another() {
        let path = Path::new("X:/lib/mods/Sideloader Modpack/nashi/[nashi]Babydoll.zipmod");
        let want = "chara/nashi/ns_babydoll.unity3d";
        let under = |scope: &str| (path.to_path_buf(), format!("{scope}\n{want}"));
        assert_ne!(under("packA||1|"), under("||1|"), "no pack mounted must not answer for a mounted pack");
        assert_ne!(under("packA||1|"), under("packB||1|"), "another card's pack must not answer for this one");
        assert_eq!(under("packA||1|"), under("packA||1|"), "one card's own opens still share the read");
        // The live key carries the scope and the two shapes stay apart.
        let scope = crate::entries::memo_scope();
        assert_eq!(zip_ab_key(path, want, false), (path.to_path_buf(), format!("{scope}\n{want}")));
        assert_ne!(zip_ab_key(path, want, false), zip_ab_key(path, want, true));
    }
}

fn zipmod_one_unity3d_arc(path: &Path, main_ab: &str) -> Option<Arc<(String, crate::unity::SourceBytes)>> {
    let want = main_ab.replace('\\', "/").to_ascii_lowercase();
    let key = zip_ab_key(path, &want, false);
    let cached = || ZIP_AB_CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|c| c.0.get(&key).cloned());
    if let Some(hit) = cached() { return hit; }
    // One read per bundle: the open and its entry prefetch helpers ask for the same bundles at once, and each used to
    // read its own (a card's conversion read 859 MB of zipmod bundles for 38 bundles).
    let loading = ZIP_AB_LOADING.lock().unwrap_or_else(|e| e.into_inner()).entry(key.clone()).or_default().clone();
    let _one = loading.lock().unwrap_or_else(|e| e.into_inner());
    let found = match cached() {
        Some(hit) => hit,
        None => {
            let gaps = crate::okstrict::gaps_on_thread();
            let found = zipmod_one_unity3d_uncached(path, &want).map(Arc::new);
            if crate::okstrict::gaps_on_thread() == gaps { zip_ab_cache_put(key.clone(), found) } else { found }
        }
    };
    let mut loads = ZIP_AB_LOADING.lock().unwrap_or_else(|e| e.into_inner());
    if loads.get(&key).is_some_and(|l| Arc::ptr_eq(l, &loading)) && Arc::strong_count(&loading) <= 2 { loads.remove(&key); }
    found
}

/// Stores a zipmod bundle read for `key` unless another thread stored one meanwhile (that one is kept).
///
/// Two things keep one lookup's answer from being given to a lookup it does not answer, and the same bug arrived
/// twice before both were in place. The key carries the mount it was read under (`zip_ab_key`): without it, a read
/// made while no card pack was mounted said "no such bundle" about an archive only a card's own pack holds, and that
/// card's own open took the answer (`ns_babydoll`, C000 outfit 2, 2026-12-02). And the callers keep nothing read
/// while a strict open met a gap (okstrict::gaps_on_thread): an edited OK card's failed remake (its pack stripped,
/// the zipmod absent) left "no such bundle" for the card's own next open, which then lacked
/// `okLt override abdata/chara/hibari/hibari.unity3d` (tester's alice, 2026-11-16). The first fix only added the
/// second guard; the key stayed wrong for another two weeks.
fn zip_ab_cache_put(key: (PathBuf, String), found: Option<Arc<(String, crate::unity::SourceBytes)>>) -> Option<Arc<(String, crate::unity::SourceBytes)>> {
    let mut cache = ZIP_AB_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let (m, owned) = cache.get_or_insert_with(Default::default);
    // Another thread may have read it meanwhile: keep the first.
    if let Some(hit) = m.get(&key) { return hit.clone(); }
    let size = found.as_ref().filter(|f| !f.1.is_mapped()).map_or(0, |f| f.1.len());
    let (owned_limit, entry_limit) = zip_ab_limits();
    // Past a limit, bundles give way until the new one fits (emptying the whole cache had the next open of the same
    // card read all of them again).
    while !m.is_empty() && (m.len() >= entry_limit || *owned + size > owned_limit) {
        let Some(old) = m.keys().next().cloned() else { break };
        if let Some(Some(gone)) = m.remove(&old) { if !gone.1.is_mapped() { *owned -= gone.1.len().min(*owned); } }
    }
    *owned += size;
    m.insert(key, found.clone());
    found
}

fn zipmod_one_unity3d_uncached(path: &Path, want: &str) -> Option<(String, crate::unity::SourceBytes)> {let _spot=crate::profile::spot("zipmod_one_unity3d_uncached");
    let mut zip = crate::gamefs::open_zip(path)?;
    let file_name = want.rsplit('/').next().unwrap_or(want).to_string();
    let mut names = Vec::with_capacity(zip.len());
    for i in 0..zip.len() {
        match zip.by_index(i) {
            Ok(f) => names.push(f.name().replace('\\', "/")),
            Err(_) => names.push(String::new()),
        }
    }
    let mut hit_idx: Option<usize> = None;
    let mut fallback_idx: Option<usize> = None;
    for (i, name) in names.iter().enumerate() {
        let n = name.to_ascii_lowercase();
        if !n.ends_with(".unity3d") || n.contains("/thumb/") {
            continue;
        }
        let hit = !want.is_empty()
            && (n.ends_with(want) || n.rsplit('/').next() == Some(file_name.as_str()));
        if hit {
            hit_idx = Some(i);
            break;
        }
        if fallback_idx.is_none() {
            fallback_idx = Some(i);
        }
    }
    let idx = hit_idx.or(fallback_idx)?;
    zip_entry_source(&mut zip, path, idx).map(|bytes| (names[idx].clone(), bytes))
}

/// A zipmod entry's bytes (more than 16): a large stored entry is mapped from the archive, others are read.
fn zip_entry_source(zip: &mut crate::gamefs::Zip, path: &Path, idx: usize) -> Option<crate::unity::SourceBytes> {
    if let Some((start, len)) = zip.stored_range(idx).filter(|(_, len)| *len >= crate::unity::MAP_AT_LEAST) {
        if let Some(mapped) = crate::unity::SourceBytes::map(path, start, len) { return Some(mapped); }
    }
    if let Some(bytes) = inflate_whole(zip, path, idx) {
        zip.note_read(idx, &bytes);
        return Some(bytes.into());
    }
    // Read whole into a buffer of its size: a recording logs it, and an entry the library holds is handed over without
    // a copy (grown by doubling, and copied once more into a buffer of its own, a large entry was allocated anew
    // several times over: C030 ~0.8 GB of fresh pages a card).
    let mut f = zip.by_index(idx).ok()?;
    let mut bytes = Vec::with_capacity(f.size() as usize);
    if f.read_to_end(&mut bytes).is_err() || bytes.len() <= 16 {
        return None;
    }
    Some(bytes.into())
}

/// **A large deflated entry inflated in one go** (2026-12-22): its compressed bytes read straight from the archive and
/// inflated into a buffer of its known size by `zune-inflate`, then checked against the archive's own length and
/// CRC-32 -- anything that does not match, and anything that fails, returns `None` and the caller reads it the
/// ordinary way. The streaming reader (`zip` over miniz_oxide) took 922 ms for the 670 MB of bundles in ai_内衣's
/// zipmod; this takes 374 ms with the check. `OK_ZIP_STREAM_INFLATE=1` turns it off.
fn inflate_whole(zip: &mut crate::gamefs::Zip, path: &Path, idx: usize) -> Option<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *OFF.get_or_init(|| std::env::var_os("OK_ZIP_STREAM_INFLATE").is_some()) { return None; }
    let (start, compressed, size, crc) = zip.deflated_range(idx)?;
    if size < 1 << 20 || size > 4 << 30 { return None; }
    let mut file = std::fs::File::open(path).ok()?;
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut raw = vec![0u8; usize::try_from(compressed).ok()?];
    file.read_exact(&mut raw).ok()?;
    let options = zune_inflate::DeflateOptions::default().set_size_hint(size as usize).set_limit(size as usize + 1);
    let bytes = zune_inflate::DeflateDecoder::new_with_options(&raw, options).decode_deflate().ok()?;
    (bytes.len() as u64 == size && crc32fast::hash(&bytes) == crc).then_some(bytes)
}

#[cfg(test)]
mod inflate_whole_tests {
    use super::*;
    use std::io::{Read, Write};

    /// **The one-go inflate hands back exactly the entry's bytes, and nothing when the archive's check fails.**
    /// A 2 MiB entry of noise (deflate stores it, so a flipped byte still inflates -- only the CRC can tell).
    /// Reverse: drop the `crc32fast::hash(..) == crc` check -- the corrupted archive's bytes come back.
    #[test]
    fn a_large_deflated_entry_inflates_whole_and_a_bad_one_falls_back() {
        let dir = std::env::temp_dir().join(format!("ok-inflate-whole-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("big.zipmod");
        let mut seed = 0x2545_f491_u32;
        let noise: Vec<u8> = (0..(2 << 20)).map(|_| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed >> 3) as u8 }).collect();
        let mut data = noise.clone();
        data.extend(std::iter::repeat_n(b'k', 1 << 20));
        {
            let mut w = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            let deflated = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
            w.start_file("abdata/chara/big.unity3d", deflated).unwrap();
            w.write_all(&data).unwrap();
            w.start_file("abdata/chara/small.unity3d", deflated).unwrap();
            w.write_all(b"small").unwrap();
            w.finish().unwrap();
        }
        let mut zip = crate::gamefs::open_zip(&path).expect("open");
        assert_eq!(inflate_whole(&mut zip, &path, 0).as_deref(), Some(data.as_slice()), "the whole entry, byte for byte");
        let mut streamed = Vec::new();
        zip.by_index(0).unwrap().read_to_end(&mut streamed).unwrap();
        assert_eq!(streamed, data);
        assert!(inflate_whole(&mut zip, &path, 1).is_none(), "a small entry is read the ordinary way");
        // One byte of the stored noise flipped: it still inflates, to the wrong bytes.
        let (start, ..) = zip.deflated_range(0).unwrap();
        drop(zip);
        let mut bytes = std::fs::read(&path).unwrap();
        bytes[start as usize + 4096] ^= 0x5a;
        std::fs::write(&path, &bytes).unwrap();
        let mut zip = crate::gamefs::open_zip(&path).expect("open");
        assert!(inflate_whole(&mut zip, &path, 0).is_none(), "a corrupted entry must fall back, not come back wrong");
        drop(zip);
        std::fs::remove_dir_all(&dir).ok();
    }
}

pub fn zipmod_list_files(path: &Path) -> Vec<(String, Vec<u8>)> {
    zipmod_files(path, |name| {
        let n = name.to_ascii_lowercase();
        (n.ends_with(".unity3d") && n.contains("list") && n.contains("characustom"))
            || (n.ends_with(".csv") && (n.contains("list") || n.contains("characustom")))
    })
}

#[allow(dead_code)]
/// Sideloader `GetPng`: a loose png inside any zipmod, matched by path suffix
/// (`abdata/sideloader/mt_eyeline_up_00/cw_t_eyeline_up_055.png`).
pub fn zipmod_file_suffix(path: &Path, suffix: &str) -> Option<Vec<u8>> {let _spot=crate::profile::spot("zipmod_file_suffix");
    let want = suffix.replace('\\', "/").trim_start_matches('/').to_ascii_lowercase();
    if want.is_empty() {
        return None;
    }
    // Manifests are asked of every zipmod (MaterialEditor shader registrations): read each archive's once.
    if want == "manifest.xml" {
        return crate::gamefs::zip_memo("suffix_manifest", path, || zipmod_file_suffix_uncached(path, &want));
    }
    zipmod_file_suffix_uncached(path, &want)
}
fn zipmod_file_suffix_uncached(path: &Path, want: &str) -> Option<Vec<u8>> {
    let mut zip = crate::gamefs::open_zip(path)?;
    for i in 0..zip.len() {
        let Ok(mut f) = zip.by_index(i) else { continue };
        let name = f.name().replace('\\', "/").to_ascii_lowercase();
        if name.ends_with(&want) {
            let mut bytes = Vec::new();
            if f.read_to_end(&mut bytes).is_ok() && bytes.len() > 16 {
                return Some(bytes);
            }
        }
    }
    None
}

/// The zipmod's bundle named `main_ab`, shared with every other reader of it (a stored entry is mapped).
pub fn zipmod_bundle_named(path: &Path, main_ab: &str) -> Option<crate::unity::SourceBytes> {
    if main_ab.is_empty() {
        return None;
    }
    let want = main_ab.replace('\\', "/").to_ascii_lowercase();
    let file_name = want.rsplit('/').next().unwrap_or(&want).to_string();
    let key = zip_ab_key(path, &want, true);
    if let Some(hit) = ZIP_AB_CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|c| c.0.get(&key).cloned()) {
        return hit.map(|h| h.1.clone());
    }
    let gaps = crate::okstrict::gaps_on_thread();
    let found = collect_zipmod_bundle(path, &want, &file_name).map(|b| Arc::new((String::new(), b)));
    // (as zipmod_one_unity3d_arc: a read that met a strict gap is not kept)
    if crate::okstrict::gaps_on_thread() != gaps { return found.map(|h| h.1.clone()); }
    zip_ab_cache_put(key, found).map(|h| h.1.clone())
}

fn collect_zipmod_bundle(path: &Path, want: &str, file_name: &str) -> Option<crate::unity::SourceBytes> {let _spot=crate::profile::spot("collect_zipmod_bundle");
    let mut zip = crate::gamefs::open_zip(path)?;
    for i in 0..zip.len() {
        let Ok(mut f) = zip.by_index(i) else { continue };
        let name = f.name().replace('\\', "/");
        let n = name.to_ascii_lowercase();
        if !n.ends_with(".unity3d") || n.contains("/thumb/") {
            continue;
        }
        if n.ends_with(want) || n.rsplit('/').next() == Some(file_name) {
            if f.size() > 16 {
                drop(f);
                match zip_entry_source(&mut zip, path, i) { Some(bytes) => return Some(bytes), None => continue }
            }
            let mut bytes = Vec::new();
            if f.read_to_end(&mut bytes).is_ok() && bytes.len() > 16 {
                return Some(bytes.into());
            }
        }
    }
    None
}

/// The zipmod's bundle that holds a list row's picker thumbnail. `zipmod_bundle_named` passes over everything under a
/// `thumb/` folder -- right for a part's own bundle, which it also finds by file name alone, and a thumbnail bundle may
/// carry the same one -- but that is where most mods keep their thumbnails, so the picker drew those tiles blank
/// (2026-12-22). Here the row's own path decides: the entry of that path first, then one of that file name.
pub(crate) fn zipmod_thumb_bundle(path: &Path, thumb_ab: &str) -> Option<crate::unity::SourceBytes> {
    let want = thumb_ab.replace('\\', "/").trim_matches('/').to_ascii_lowercase();
    if want.is_empty() { return None; }
    let key = zip_ab_key(path, &format!("thumb\n{want}"), true);
    if let Some(hit) = ZIP_AB_CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|c| c.0.get(&key).cloned()) {
        return hit.map(|h| h.1.clone());
    }
    let found = read_thumb_bundle(path, &want).map(|b| Arc::new((String::new(), b)));
    zip_ab_cache_put(key, found).map(|h| h.1.clone())
}
fn read_thumb_bundle(path: &Path, want: &str) -> Option<crate::unity::SourceBytes> {
    let mut zip = crate::gamefs::open_zip(path)?;
    let index = thumb_entry(zip.file_names().iter().map(String::as_str), want)
        .and_then(|name| zip.index_for_name(&name))?;
    if zip.by_index(index).ok()?.size() <= 16 { return None; }
    zip_entry_source(&mut zip, path, index)
}
/// Which entry of an archive a list row's `ThumbAB` (lower case, `/`) names.
fn thumb_entry<'a>(names: impl Iterator<Item = &'a str>, want: &str) -> Option<String> {
    let file = want.rsplit('/').next().unwrap_or(want);
    let mut by_name = None;
    for name in names {
        let lower = name.replace('\\', "/").to_ascii_lowercase();
        if lower == want || lower.strip_suffix(want).is_some_and(|head| head.ends_with('/')) { return Some(name.to_string()); }
        if by_name.is_none() && lower.rsplit('/').next() == Some(file) { by_name = Some(name.to_string()); }
    }
    by_name
}
#[cfg(test)]
#[test]
fn a_thumbnail_bundle_is_found_where_the_row_says() {
    let entries = ["manifest.xml", "abdata/chara/hana/shoes.unity3d", "abdata/chara/thumb/hana/shoes.unity3d", "abdata/chara/thumb/Other.unity3d"];
    let find = |want: &str| thumb_entry(entries.iter().copied(), want);
    // Under thumb/, and never the part's own bundle of the same file name.
    assert_eq!(find("chara/thumb/hana/shoes.unity3d").as_deref(), Some(entries[2]));
    assert_eq!(find("chara/hana/shoes.unity3d").as_deref(), Some(entries[1]));
    // A row whose folder is not the archive's: by file name.
    assert_eq!(find("chara/thumb/elsewhere/other.unity3d").as_deref(), Some(entries[3]));
    assert_eq!(find("chara/thumb/none.unity3d"), None);
    // A path is matched by whole folder names.
    assert_eq!(find("umb/other.unity3d").as_deref(), Some(entries[3]));
}

fn zipmod_files(path: &Path, keep: impl Fn(&str) -> bool) -> Vec<(String, Vec<u8>)> {let _spot=crate::profile::spot("zipmod_files");
    let mut out = Vec::new();
    let Some(mut zip) = crate::gamefs::open_zip(path) else {
        return out;
    };
    for i in 0..zip.len() {
        let Ok(mut f) = zip.by_index(i) else {
            continue;
        };
        let name = f.name().replace('\\', "/");
        if !keep(&name) {
            continue;
        }
        let mut bytes = Vec::new();
        if f.read_to_end(&mut bytes).is_ok() && bytes.len() > 16 {
            out.push((name, bytes));
        }
    }
    out
}

#[cfg(test)]
mod guid_rank_tests {
    use super::*;

    #[test]
    fn backed_zipmod_beats_unbacked_ghost_even_at_same_or_lower_version() {
        assert!(guid_candidate_rank(false, "1.0") > guid_candidate_rank(true, "1.0"));
        assert!(guid_candidate_rank(false, "1.0") > guid_candidate_rank(true, "2.0"));
        assert!(guid_candidate_rank(false, "1.1") > guid_candidate_rank(false, "1.0"));
        assert!(guid_candidate_rank(true, "1.1") > guid_candidate_rank(true, "1.0"));
    }
}

#[cfg(test)]
mod extra_zipmod_tests {
    use super::*;

    /// The folders the user points at are searched **only** for GUIDs the tree could not answer, and a folder that is
    /// gone is reported as gone instead of reading as "this card lacks parts". Needs the local reference zipmods
    /// (third-party, not in version control), so it is ignored by default.
    #[test]
    #[ignore = "local reference zipmods (ref/*.zipmod), not in version control"]
    fn extra_folders_answer_only_what_is_left_over() {
        let dir = Path::new(crate::test_support::project_path!("ref"));
        assert!(dir.is_dir(), "no ref folder at {}", dir.display());
        set_extra_zipmod_dirs(Vec::new());
        let wanted: std::collections::HashSet<String> = ["[B2.2]Klara_head".to_string()].into_iter().collect();
        assert!(find_guids_in_extra(&wanted).is_empty(), "nothing is searched while no folder is set");

        set_extra_zipmod_dirs(vec![dir.to_path_buf()]);
        let found = find_guids_in_extra(&wanted);
        let zip = found.get("[B2.2]Klara_head").expect("the reference folder declares this GUID");
        assert!(zip.is_file() && zip.extension().is_some_and(|e| e == "zipmod"), "{}", zip.display());

        // A GUID nothing there declares stays unanswered: the extra folders never invent a result.
        let absent: std::collections::HashSet<String> = ["no.such.mod".to_string()].into_iter().collect();
        assert!(find_guids_in_extra(&absent).is_empty());

        // A path that no longer exists is named, so the caller can say so instead of blaming the card.
        set_extra_zipmod_dirs(vec![dir.join("no-such-folder")]);
        assert_eq!(missing_extra_zipmod_dirs().len(), 1);
        set_extra_zipmod_dirs(Vec::new());
    }
}

#[cfg(test)]
mod default_body_guid_tests {
    use std::path::Path;

    /// **A card that names `Default.Body.Female` gets the female base body, on a male card too.**
    ///
    /// The sex of the pair is the GUID's. Taking it from the card is the defect this gate exists for:
    /// c12 is `sex=0` and names `Default.Body.Female`, KK draws it with `p_cf_body_00` (`o_body_a`
    /// 8302 vertices) and we drew the stock male body (6823), so the body came out through the front
    /// of its clothes. The values are KK's, not ours: `UncensorSelector.cs:1013-1025` with
    /// `:1209`/`:1211` (assets), `:1213` (main texture), `:1215`/`:1217` (masks),
    /// `:1221`/`:1223` (materials), `:1205`/`:1207` (bundles).
    ///
    /// Pure, so no game is needed; the 8302 itself is a measured run, not this gate.
    #[test]
    fn the_default_body_pair_takes_its_own_sex_not_the_cards() {
        let game = Path::new("X:/NoGame");
        let f = super::default_body_source(Some("Default.Body.Female"), game).expect("female default");
        let m = super::default_body_source(Some("Default.Body.Male"), game).expect("male default");

        // The whole point: the female GUID is female whatever card named it.
        assert_eq!(f.sex, 1, "Default.Body.Female is sex 1 ({}): the card's sex must not reach this", f.guid);
        assert_eq!(m.sex, 0, "Default.Body.Male is sex 0");
        assert_eq!((f.asset.as_str(), f.color_mask.as_str(), f.body_material.as_str()),
            ("p_cf_body_00", "cf_body_00_mc", "cf_m_body"), "the female trio (UncensorSelector.cs:1024-1025)");
        assert_eq!((m.asset.as_str(), m.color_mask.as_str(), m.body_material.as_str()),
            ("p_cm_body_00", "cm_body_00_mc", "cm_m_body"), "the male trio");
        // The two must differ in every one of those, or "it takes its own sex" is unobservable.
        assert_ne!(f.asset, m.asset);
        assert_ne!(f.color_mask, m.color_mask);
        assert_ne!(f.body_material, m.body_material);
        // Shared by both: the base bundle and the one main texture.
        for s in [&f, &m] {
            assert_eq!(s.file, "chara/oo_base.unity3d");
            assert_eq!(s.mm_base, "chara/mm_base.unity3d");
            assert_eq!(s.main_texture, "cf_body_00_t", "one texture for both sexes (Defaults.BodyMainTex)");
            assert_eq!(s.zipmod, game.join("abdata/chara/oo_base.unity3d"));
        }

        // And nothing else is this pair: a zipmod GUID, the mosaic penis default, and no GUID at all
        // must all fall through to the installed selector, or this branch would swallow every card.
        for other in [Some("SAC.ucspack"), Some("Default.Penis"), Some(""), None] {
            assert!(super::default_body_source(other, game).is_none(), "{other:?} must fall through");
        }
    }
}
