//! Native single-garment transitions, kept separate from UpdateClothesStateAll.
#[allow(unused_imports)] use crate::gamefs::GamePath as _;
use std::{fs, path::Path};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Rules {
    types: [Option<u8>; 9],
    not_bot: bool,
    not_shorts: bool,
}
impl Rules {
    pub(crate) fn transition(&self, previous: [u8; 9], kind: i32) -> Result<[u8; 9], String> {
        if previous.iter().any(|v| *v > 3) { return Err("invalid clothing state".into()); }
        let mut states = crate::resolve_clothes_states(previous, self.types, self.not_bot, self.not_shorts);
        match kind {
            0..=8 => {
                let index=kind as usize; let value=(states[index]+1)%4;
                crate::set_clothes_state(&mut states,index,value,self.types[index],self.not_bot,self.not_shorts,[self.types[7],self.types[8]]);
            },
            100 => states=[0;9],
            101 | 102 => {
                let end=if kind==101 {4}else{9}; let value=if kind==101 {1}else{3};
                for index in 0..end {crate::set_clothes_state(&mut states,index,value,self.types[index],self.not_bot,self.not_shorts,[self.types[7],self.types[8]]);}
            },
            _ => return Err("unknown clothing action".into()),
        }
        Ok(states)
    }
}

fn native(game:&Path,path:&Path,outfit:i32)->Result<Rules,String> {native_with(game,path,outfit,false)}
/// `whole_tree`: with the merged lists of every archive of the installation, as it was until 2026-12-22 (the test).
fn native_with(game:&Path,path:&Path,outfit:i32,whole_tree:bool)->Result<Rules,String> {
    // A background caller (the reader's clothing-rules warm-up) gives way to a card the user opens: it holds the
    // original-card lock, so the open waits for it. `Err` here is not kept (`load` caches only an answer).
    crate::check_preempted()?;
    let card=crate::card::parse_card_bytes_mode(&crate::gamefs::read(path).map_err(|e|e.to_string())?,outfit,false)?;
    let vanilla=crate::list::load_characustom_dir(&game.join("abdata/list/characustom"));
    let mods_dir=game.join("mods");
    let wanted=card.resolves.iter().map(|r|r.mod_id.clone()).collect();
    let guids=crate::mods::find_guids(&mods_dir,Some(&wanted));
    // An installation with an index: the lists of the archives the card names, as its open sees them. The merged lists
    // of all ~7300 walked and stated the tree and copied the catalogue after every card, holding the lock the next
    // card's open waits for (177 walks in a run of 154 cards, 2026-12-22).
    let mods=if !whole_tree&&mods_dir.is_dir()&&crate::modsindex::serves(&mods_dir) {
        let mut zips:Vec<_>=guids.values().cloned().collect();zips.sort();zips.dedup();
        crate::list::named_mods_catalog(&zips)
    }else{crate::list::load_mods_catalog(&mods_dir)};
    let slots=crate::select_card_clothes(&card,outfit,&vanilla,&mods,&guids);
    let mut types=std::array::from_fn(|i|slots[i].as_ref().and_then(|(e,_,_)|e.info("StateType").trim().parse::<u8>().ok()));
    let not_bot=slots[0].as_ref().is_some_and(|(e,_,_)|e.info("Coordinate").trim()=="2");
    let not_shorts=slots[2].as_ref().is_some_and(|(e,_,_)|e.info("Coordinate").trim()=="2");
    let top_type=slots[0].as_ref().and_then(|(e,_,_)|e.info("Kind").parse().ok()).unwrap_or(0);
    let sub=crate::select_card_top_subparts(&card,outfit,top_type,&vanilla,&mods,&guids);
    let top_not_bra=slots[0].as_ref().is_some_and(|(e,_,_)|e.info("NotBra").trim()=="1");
    let sub_not_bra:[Option<bool>;2]=std::array::from_fn(|i|sub[i].as_ref().and_then(|(_,e,_,_)|(!crate::is_dummy_part(&e.main_data,Some(&e.name))).then(||e.info("NotBra").trim()=="1")));
    let not_bra=match top_type {1=>sub_not_bra[0].unwrap_or(top_not_bra),2 if sub_not_bra.iter().any(Option::is_some)=>sub_not_bra.iter().any(|v|*v==Some(true)),_=>top_not_bra};
    crate::check_preempted()?;
    types=crate::adjust_clothes_state_types(types,crate::selected_clothes_reference_flags(game,&slots)?,not_bra,not_shorts);
    Ok(Rules{types,not_bot,not_shorts})
}

impl Rules {
    /// Her top is a one-piece: no bottoms show with it.
    pub(crate) fn hides_bottoms(&self)->bool {self.not_bot}
}

#[derive(Serialize,Deserialize)]
struct Prepared {schema:u32,resource_sha256:String,rules:Rules}
pub(crate) fn validate(bytes:&[u8],digest:&str)->Result<Rules,String>{
    if bytes.len()>4096{return Err("clothing rules exceed size limit".into());}
    let data:Prepared=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
    if data.schema!=1||data.resource_sha256!=digest||data.rules.types.iter().flatten().any(|v|*v>3){return Err("clothing rule metadata mismatch".into());}Ok(data.rules)
}
/// One card's rules per process, by its file (path, size, time) and outfit: working them out reads her card, the item
/// lists and the mods (about 0.8 s, trace 2026-11-12), and a pose undoing five pieces asked five times on the game thread.
type CacheKey=(std::path::PathBuf,std::path::PathBuf,u64,std::time::SystemTime,i32);
fn cache()->&'static std::sync::Mutex<std::collections::HashMap<CacheKey,Rules>>{
    static CACHE:std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<CacheKey,Rules>>>=std::sync::OnceLock::new();
    CACHE.get_or_init(Default::default)
}
pub(crate) fn load(game:&Path,path:&Path,outfit:i32)->Result<Rules,String>{
    let key=fs::metadata(path).ok().and_then(|m|Some((game.to_path_buf(),path.to_path_buf(),m.len(),m.modified().ok()?,outfit)));
    if let Some(key)=&key{if let Some(rules)=cache().lock().unwrap_or_else(|e|e.into_inner()).get(key){return Ok(rules.clone());}}
    let rules=load_uncached(game,path,outfit)?;
    if let Some(key)=key{let mut map=cache().lock().unwrap_or_else(|e|e.into_inner());if map.len()>256{map.clear();}map.insert(key,rules.clone());}
    Ok(rules)
}
pub(crate) fn load_uncached(game:&Path,path:&Path,outfit:i32)->Result<Rules,String>{
    use sha2::{Digest,Sha256};
    let bytes=crate::gamefs::read(path).map_err(|e|e.to_string())?;
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n")||crate::portable::png_snapshot(&bytes)?.1.is_none(){
        let game=crate::oklib::root_for_card(game,Some(path));
        // A card's rules are worked out for no open: no original card's open may reconfigure the process meanwhile --
        // lend this thread its zipmod fallback and narrow view, or switch the library off for a card the library must
        // not answer (`oklib::library_reads_of_no_open`). An OK card's rules read the library; an original card's read
        // the installation's mods, which another card's narrow view hid: 10 of 12 of the game's cards came out with
        // other rules beside a stand-in open (`an_original_cards_rules_ignore_another_original_card_opening_beside_them`,
        // 2026-12-21). This thread is never inside an open of its own here, so nothing of its own is hidden.
        let _no_open=crate::oklib::library_reads_of_no_open();
        let _library=crate::oklib::hold_library(&game)?;
        return native(&game,path,outfit);
    }
    let digest=crate::portable::clothing_resource_digest(&bytes)?;
    let cache=path.parent().ok_or("card directory missing")?.join(".okstates").join(&digest).join(format!("outfit{outfit}_rules.json"));
    if cache.ok_is_file(){return validate(&crate::gamefs::read(&cache).map_err(|e|e.to_string())?,&digest);}
    let receipt:serde_json::Value=serde_json::from_slice(&crate::gamefs::read(path.with_extension("verified.json")).map_err(|_|"Clothing rules have not been prepared; original conversion provenance is required once")?).map_err(|e|e.to_string())?;
    if receipt["apng_sha256"].as_str()!=Some(format!("{:x}",Sha256::digest(&bytes)).as_str()){return Err("clothing rule receipt hash mismatch".into());}
    let (root,source)=crate::portable::clothing_source(path,&bytes,&receipt)?;
    let rules=native(&root,&source,outfit)?;
    crate::portable::publish_clothing_cache(&cache,&serde_json::to_vec_pretty(&Prepared{schema:1,resource_sha256:digest,rules:rules.clone()}).map_err(|e|e.to_string())?)?;
    Ok(rules)
}

#[cfg(test)]mod tests {
    use super::*;
    #[test]fn explicit_requests_are_nested_thread_local_and_restore_on_unwind(){
        let previous=crate::unity::requested_clothes_states();
        let outer=crate::unity::request_clothes_states([1;9]);
        assert_eq!(crate::unity::requested_clothes_states(),[1;9]);
        let worker=std::thread::spawn(||{
            let _own=crate::unity::request_clothes_states([3;9]);
            assert_eq!(crate::unity::requested_clothes_states(),[3;9]);
        });worker.join().unwrap();
        assert_eq!(crate::unity::requested_clothes_states(),[1;9]);
        let _=std::panic::catch_unwind(||{let _nested=crate::unity::request_clothes_states([2;9]);assert_eq!(crate::unity::requested_clothes_states(),[2;9]);panic!("test scope unwind");});
        assert_eq!(crate::unity::requested_clothes_states(),[1;9]);
        drop(outer);assert_eq!(crate::unity::requested_clothes_states(),previous);
    }
    /// The rules worked out from the archives a card names are the ones worked out from every archive of the
    /// installation, and nothing walks its `mods/`. Cards: OK_RULE_CARDS, a file of paths.
    ///   cargo test --release --lib -- --ignored --nocapture rules_from_the_named_archives
    #[test]
    #[ignore="reads the installation (OK_TEST_GAME_ROOT) and the cards listed in OK_RULE_CARDS"]
    fn rules_from_the_named_archives_are_the_rules_of_the_whole_tree(){
        use std::sync::atomic::Ordering::Relaxed;
        let game=crate::test_support::game();
        let list=std::fs::read_to_string(std::env::var("OK_RULE_CARDS").expect("OK_RULE_CARDS")).unwrap();
        if std::env::var_os("OK_BASE_LIBRARY").is_none(){std::env::set_var("OK_BASE_LIBRARY",crate::repo_root().join("Content/IndependentResources/base_v1"));}
        crate::modsindex::prepare_installation(&game.join("mods"),false).expect("the installation's index");
        let (mut checked,mut walks,mut other)=(0,0,Vec::new());
        for card in list.lines().map(|l|l.trim_start_matches('\u{feff}').trim()).filter(|l|!l.is_empty()) {
            let path=Path::new(card);let root=crate::oklib::root_for_card(&game,Some(path));
            let _no_open=crate::oklib::library_reads_of_no_open();
            if crate::oklib::ensure_library(&root).is_err(){continue;}
            let before=crate::mods::INSTALLATION_WALKS.load(Relaxed);
            let named=native_with(&root,path,0,false).map(|r|format!("{r:?}"));
            walks+=crate::mods::INSTALLATION_WALKS.load(Relaxed)-before;
            let whole=native_with(&root,path,0,true).map(|r|format!("{r:?}"));
            checked+=1;
            if named!=whole{println!("RULES {card}\n  named {named:?}\n  whole {whole:?}");other.push(card.to_owned());}
        }
        println!("RULES checked={checked} different={} walks={walks}",other.len());
        assert!(checked>0);assert_eq!(walks,0);assert!(other.is_empty(),"{other:#?}");
    }
    #[test]fn native_linked_and_independent_transitions(){
        let linked=Rules{types:[Some(0);9],not_bot:true,not_shorts:true};
        let half=linked.transition([0;9],0).unwrap();assert_eq!(&half[..2],&[1,0]);
        let off=linked.transition(half,0).unwrap();assert_eq!(&off[..2],&[3,3]);
        assert_eq!(&linked.transition(off,0).unwrap()[..2],&[0,0]);
        let off=linked.transition(linked.transition([0;9],2).unwrap(),2).unwrap();assert_eq!(&off[2..4],&[3,3]);
        let independent=Rules{types:[Some(2);9],not_bot:false,not_shorts:false};
        assert_eq!(&independent.transition([0;9],0).unwrap()[..2],&[1,0]);
        assert_eq!(linked.transition([0;9],102).unwrap(),[3;9]);
        assert_eq!(linked.transition([3;9],100).unwrap(),[0;9]);
        assert!(linked.transition([0;9],-1).is_err());
    }
    /// An OK card's rules do not change because an original card is opening on another thread. That open sets the
    /// process-wide zipmod fallback and narrow view; this sets the same two by hand -- an installation with no mods,
    /// and a view that holds no archive -- under the lock every original open holds, so no real open runs beside it,
    /// then works out C000's rules on this thread, which belongs to no open. Before `outside_opens_scope` they came out
    /// as if C000 wore none of her mods (`not_bot` false): the red that
    /// `portable_rules_are_native_and_remain_available_offline` showed only when other tests ran beside it.
    /// What the scope promises, without touching any process-wide state (so it can run beside every other test):
    /// inside it this thread is outside every open, and leaving it puts back what was there -- including a thread that
    /// was already marked, which must stay marked.
    #[test]fn the_outside_opens_scope_is_set_inside_and_put_back_after(){
        std::thread::spawn(||{
            assert!(!crate::oklib::is_outside_opens(),"a fresh thread starts inside the opens");
            {let _s=crate::oklib::outside_opens_scope();assert!(crate::oklib::is_outside_opens(),"inside the scope");
             {let _t=crate::oklib::outside_opens_scope();assert!(crate::oklib::is_outside_opens());}
             assert!(crate::oklib::is_outside_opens(),"a nested scope ending does not end the outer one");}
            assert!(!crate::oklib::is_outside_opens(),"put back after the scope");
            crate::oklib::mark_outside_opens();
            {let _s=crate::oklib::outside_opens_scope();}
            assert!(crate::oklib::is_outside_opens(),"a thread marked for good stays marked after a scope");
        }).join().unwrap();
        // The lock half: taken and given back, and a thread that already holds it (an open working out rules inside
        // itself) does not wait for itself -- this would hang rather than fail if it did.
        std::thread::spawn(||{
            {let _r=crate::oklib::library_reads_of_no_open();assert!(crate::oklib::holds_original_open());
             let _again=crate::oklib::library_reads_of_no_open();assert!(crate::oklib::holds_original_open());}
            assert!(!crate::oklib::holds_original_open(),"given back after the reads");
            let _open=crate::oklib::hold_original_open();
            {let _r=crate::oklib::library_reads_of_no_open();}
            assert!(crate::oklib::holds_original_open(),"reads inside an open leave the open's own lock alone");
        }).join().unwrap();
    }
    #[test]
    #[ignore="sets the process-wide zipmod fallback and narrow view itself, which every thread outside an open sees: \
        run alone (`-- --ignored an_ok_cards_rules_ignore`), never beside other tests"]
    fn an_ok_cards_rules_ignore_an_original_card_opening_beside_them(){
        let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/CrowdAPNG");let card=root.join("C000.png");
        if !card.is_file(){return;}
        if std::env::var_os("OK_BASE_LIBRARY").is_none(){std::env::set_var("OK_BASE_LIBRARY",Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/base_v1"));}
        if !crate::oklib::is_library_card(&card){return;}
        let alone=load_uncached(Path::new(""),&card,0).unwrap();
        assert!(alone.not_bot,"C000's top is a one-piece when nothing else is open");
        let _one=crate::oklib::hold_original_open();
        let unique=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let install=Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../Saved/Tests/ClothingRulesBesideAnOpen_{unique}"));
        fs::create_dir_all(install.join("mods")).unwrap();
        struct Put;impl Drop for Put{fn drop(&mut self){crate::gamefs::set_narrow_mods(None);crate::gamefs::set_fallback(Vec::new());}}
        let _put=Put;
        crate::gamefs::set_fallback(vec![crate::gamefs::Fallback{root:install.clone(),loose_mods:false,files:Vec::new(),installation:true,settings:true}]);
        crate::gamefs::set_narrow_mods(Some(crate::gamefs::NarrowMods::new(&install,&[],&[])));
        assert!(crate::gamefs::fallback_installation().is_some(),"the stand-in open's fallback is visible here, or this test checks nothing");
        let beside=load_uncached(Path::new(""),&card,0).unwrap();
        assert_eq!((beside.types,beside.not_bot,beside.not_shorts),(alone.types,alone.not_bot,alone.not_shorts),
            "an OK card's rules changed because an original card was opening on another thread");
        let _=fs::remove_dir_all(&install);
    }
    /// The original-card half of the one above: an original card's rules read the installation's mods (its list
    /// catalogue and the GUID index), and an original card opening on another thread meanwhile must not decide them.
    /// Up to twelve of the game's own cards that wear mod clothes, each worked out alone first and then again beside a
    /// stand-in open (`oklib::beside_a_stand_in_original_open`); every answer has to be the same.
    #[test]
    #[ignore="sets the process-wide zipmod fallback and narrow view (a stand-in original open); needs the game's cards: \
        run alone (`-- --ignored an_original_cards_rules_ignore`)"]
    fn an_original_cards_rules_ignore_another_original_card_opening_beside_them(){
        let game=crate::test_support::game_path("");let dir=game.join("UserData/chara/female");
        // Run on purpose, so no game is a failure, not a green that checked nothing.
        let entries=fs::read_dir(&dir).unwrap_or_else(|e|panic!("RULESBESIDE needs the game's cards (OK_TEST_GAME_ROOT): {}: {e}",dir.display()));
        // Not the dot-files: a remake's scratch copies (`.okremake-*.png`) are left there by other tools.
        let mut pngs:Vec<_>=entries.flatten().map(|e|e.path()).filter(|p|p.extension().is_some_and(|e|e.eq_ignore_ascii_case("png"))
            && !p.file_name().is_some_and(|n|n.to_string_lossy().starts_with('.'))).collect();
        pngs.sort();
        // Cards whose outfit 0 names a mod for one of its clothes: the ones a narrowed mods view could change.
        let cards:Vec<_>=pngs.into_iter().filter(|p|crate::card::parse_card(p).is_ok_and(|c|c.resolves.iter()
            .any(|r|!r.mod_id.is_empty()&&r.property.contains("ChaFileClothes")))).take(12).collect();
        assert!(!cards.is_empty(),"no card of {} wears mod clothes, so this checks nothing",dir.display());
        let alone:Vec<_>=cards.iter().map(|c|load_uncached(&game,c,0).map(|r|(r.types,r.not_bot,r.not_shorts))).collect();
        let install=Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../Saved/Tests/RulesBesideAnOpen_{}",
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(install.join("mods")).unwrap();
        let (g,cs)=(game.clone(),cards.clone());
        let beside=crate::oklib::beside_a_stand_in_original_open(&install,std::time::Duration::from_secs(20),move||
            cs.iter().map(|c|load_uncached(&g,c,0).map(|r|(r.types,r.not_bot,r.not_shorts))).collect::<Vec<_>>());
        let _=fs::remove_dir_all(&install);
        let differ:Vec<String>=cards.iter().zip(alone.iter().zip(&beside)).filter(|(_,(a,b))|a!=b)
            .map(|(c,(a,b))|format!("{}: alone {a:?} beside {b:?}",c.display())).collect();
        eprintln!("RULESBESIDE cards={} differ={}",cards.len(),differ.len());
        assert!(differ.is_empty(),"an original card's rules changed because another original card was opening:\n{}",differ.join("\n"));
    }
    #[test]fn portable_rules_are_native_and_remain_available_offline(){
        let root=Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/CrowdAPNG");let card=root.join("C000.png");
        if std::env::var_os("OK_BASE_LIBRARY").is_none(){std::env::set_var("OK_BASE_LIBRARY",Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/base_v1"));}
        let rules=load(Path::new(""),&card,0).unwrap();
        // Which roots answered, said when it goes wrong: red only beside other tests, it has to name what they changed.
        let lib=crate::oklib::root_for_card(Path::new(""),Some(&card));
        assert!(rules.not_bot,"C000's one-piece top read as not one: {rules:?}; library={} active={:?} index_for_library_mods={:?} \
            fallback_installation={:?} narrow_view={}",lib.display(),crate::oklib::active_dir(),
            crate::modsindex::for_tree(&lib.join("mods")).map(|d|d.built_from().to_owned()),
            crate::gamefs::fallback_installation(),crate::gamefs::narrow_mods_active());
        let half=rules.transition([0;9],0).unwrap();let off=rules.transition(half,0).unwrap();assert_eq!(&off[..2],&[3,3]);
        // An OK card's rules come from the OK base library; the offline cache below belongs to legacy okPv cards.
        if crate::oklib::is_library_card(&card){return;}
        let digest=crate::portable::clothing_resource_digest(&crate::gamefs::read(&card).unwrap()).unwrap();
        let bytes=crate::gamefs::read(root.join(".okstates").join(&digest).join("outfit0_rules.json")).unwrap();
        let offline=validate(&bytes,&digest).unwrap();assert_eq!(offline.transition(half,0).unwrap(),off);
        assert!(validate(&bytes,"wrong resource").is_err());
        let unique=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let target=root.join(format!("../../../Saved/Tests/EditorClothingOffline_{unique}"));fs::create_dir_all(&target).unwrap();
        let saved=target.join("saved.png");fs::copy(&card,&saved).unwrap();
        assert!(crate::portable::copy_clothing_states(&card,&saved).unwrap()>0);
        fs::rename(saved.with_extension("verified.json"),target.join("provenance.saved.json")).unwrap();
        assert_eq!(load(Path::new("__no_original_game__"),&saved,0).unwrap().transition(half,0).unwrap(),off);
    }
}
