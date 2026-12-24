//! C ABI + function-pointer tables (unreal-rust style).
#[allow(unused_imports)] use crate::gamefs::GamePath as _;

use std::ffi::{c_char, CStr};
use std::os::raw::c_int;
use std::ptr;
use std::sync::Mutex;

use crate::session::OkSession;

/// What the long job running right now is doing (progress.rs), for a UI to show while it waits: writes
/// `<generation>\t<running 0|1>\t<done 0..1>\t<label>` into `buf` and returns its length, -1 when nothing has run.
/// Safe to call from any thread at any time; it only copies a short string.
#[no_mangle]
pub unsafe extern "C" fn ok_progress_text(buf:*mut c_char,cap:i32)->i32 {
    let Some(p)=crate::progress::current() else{return -1;};
    let text=format!("{}\t{}\t{:.4}\t{}",p.generation,i32::from(p.running),p.done,p.label);
    if buf.is_null()||cap<=0{return text.len() as i32;}
    let bytes=text.as_bytes();
    let n=bytes.len().min(cap as usize-1);
    // Never cut a UTF-8 character in half: the UI would show a broken glyph.
    let n=(0..=n).rev().find(|&i| text.is_char_boundary(i)).unwrap_or(0);
    ptr::copy_nonoverlapping(bytes.as_ptr().cast::<c_char>(),buf,n);
    *buf.add(n)=0;
    n as i32
}

// Borrowed by one blocking call only. No pointer is retained in cloneable sessions.
#[no_mangle]
pub unsafe extern "C" fn ok_clothing_transition(root:*const c_char,card:*const c_char,outfit:i32,previous:*const u8,kind:i32,out:*mut u8,err:*mut c_char,cap:i32)->i32 {
    let result=(|| {
        let (Some(root),Some(card))=(cstr_opt(root),cstr_opt(card)) else{return Err("clothing root/card missing".into());};
        if previous.is_null()||out.is_null()||outfit<0{return Err("invalid clothing transition buffer".into());}
        let states: [u8;9]=std::slice::from_raw_parts(previous,9).try_into().unwrap();
        crate::clothing_rules::load(std::path::Path::new(&root),std::path::Path::new(&card),outfit)?.transition(states,kind)
    })();
    match result {Ok(states)=>{ptr::copy_nonoverlapping(states.as_ptr(),out,9);0},Err(error)=>{write_err(err,cap,&error);-1}}
}

/// OK clothes (.okclothes) for the editor. op 0: import a coordinate card (a = card, b unused); 1: export outfit `outfit`
/// of character card `a`; 2: wear .okclothes `b` as outfit `outfit` of card `a`, writing the new card to `out`.
/// Returns 0 and a one-line summary in `msg`, or -1 and the error.
#[no_mangle]
pub unsafe extern "C" fn ok_clothes_file(op:i32,a:*const c_char,b:*const c_char,outfit:i32,out:*const c_char,msg:*mut c_char,cap:i32)->i32 {
    let result=std::panic::catch_unwind(||{
        let (Some(a),Some(out))=(cstr_opt(a),cstr_opt(out)) else{return Err("okclothes: path missing".to_string());};
        let (a,out)=(std::path::Path::new(&a),std::path::Path::new(&out));
        let outfit=usize::try_from(outfit).map_err(|_|"okclothes: invalid outfit".to_string());
        match op {
            0=>crate::okclothes::file::import(a,out),
            1=>crate::okclothes::file::export(a,outfit?,out),
            // An OK card wearing new clothes gets the outfit's pack, is sealed and made again (okclothes::file::wear_into).
            // 2: her hair and head accessories kept (the reader's 套用服裝卡); 3: all her accessories kept; 5: everything
            // of the outfit (the game's coordinate load). 6/7 select clothes/accessories; 8–10 repeat 5–7 with KCOX off.
            2|3|5..=10=>{let b=cstr_opt(b).ok_or("okclothes: clothes path missing")?;
                use crate::okclothes::WearScope;
                let scope=match op {
                    2=>WearScope::KeepHair, 3=>WearScope::ClothesOnly,
                    _=>WearScope::Maker {clothes:!matches!(op,7|10),accessories:!matches!(op,6|9),overlays:op<=7},
                };
                crate::okclothes::file::wear_into(None,&installed_game_root(),a,std::path::Path::new(&b),outfit?,scope,out)}
            // 4: export outfit `outfit` of card `a` with picture `b` (a PNG of the outfit as shown).
            4=>{let b=cstr_opt(b).ok_or("okclothes: picture path missing")?;crate::okclothes::file::export_with_thumbnail(a,outfit?,std::path::Path::new(&b),out)}
            _=>Err(format!("okclothes: unknown op {op}")),
        }
    }).unwrap_or_else(|_|Err("okclothes: panic".into()));
    match result{Ok(summary)=>{write_err(msg,cap,&summary);0},Err(e)=>{write_err(msg,cap,&e);-1}}
}

/// Breeding (breed.rs) for the reader. op 0: the child of cards `a` (mother) and `b` (father) from `seed`, written to
/// `out`; 1: card `a` shown by picture `b` (a PNG), written to `out`; 2: child `a` exported as a whole card. Returns 0 and a one-line summary in `msg`, or -1
/// and the error.
#[no_mangle]
pub unsafe extern "C" fn ok_breed_file(op:i32,a:*const c_char,b:*const c_char,seed:u64,out:*const c_char,msg:*mut c_char,cap:i32)->i32 {
    let result=std::panic::catch_unwind(||{
        let (Some(a),Some(b),Some(out))=(cstr_opt(a),cstr_opt(b),cstr_opt(out)) else{return Err("breed: path missing".to_string());};
        let (a,b,out)=(std::path::Path::new(&a),std::path::Path::new(&b),std::path::Path::new(&out));
        match op {
            0=>crate::breed::file::breed_into(None,&installed_game_root(),a,b,seed,out),
            1=>crate::breed::file::repicture_into(a,b,out),
            // 2: the child `a` (depending on her parents) exported as a whole card to `out` (`b` unused)
            2=>crate::breed::file::export_into(None,&installed_game_root(),a,out),
            _=>Err(format!("breed: unknown op {op}")),
        }
    }).unwrap_or_else(|_|Err("breed: panic".into()));
    match result{Ok(summary)=>{write_err(msg,cap,&summary);0},Err(e)=>{write_err(msg,cap,&e);-1}}
}

/// The installation original cards and their zipmods come from: OK_GAME_ROOT (may be absent: then only the base
/// library and the card's own folder provide resources).
fn installed_game_root()->std::path::PathBuf {
    std::env::var_os("OK_GAME_ROOT").map(std::path::PathBuf::from).filter(|g|g.is_dir()).unwrap_or_default()
}
/// Make `card` (an edited OK card) again in place from the configured base library.
fn remake_card_in_place(card:&std::path::Path)->Result<(),String> {
    let lib=crate::oklib::configured_library().ok_or("OK base library not configured")?;
    let (_,_,bytes,_)=crate::oklib::remake_ok_card(&lib,&installed_game_root(),card)?;
    std::fs::write(card,bytes).map_err(|e|format!("{}: {e}",card.display()))
}

/// The mods an original card names that its open cannot find (oklib::card_absent_mods): 0 and the GUIDs one per line
/// in `msg` (empty for none), -1 and the error. Asks the installation OK_GAME_ROOT names; prefer
/// `ok_card_absent_mods_in`, which asks the one the open actually used.
#[no_mangle]
pub unsafe extern "C" fn ok_card_absent_mods(card:*const c_char,msg:*mut c_char,cap:i32)->i32 {
    ok_card_absent_mods_in(std::ptr::null(),card,msg,cap)
}
/// `ok_card_absent_mods` against a named installation (empty or null: OK_GAME_ROOT, as before).
///
/// The caller must pass **the installation its open used** (`FOkSession::Open`'s effective game root). Without this the
/// two answers come from different trees: a card kept inside another installation opens from that one (`bFromCard`)
/// while this question went to the configured one, so the list the user reads on screen was about a tree their card
/// never opened from (B 線 2026-12-04). A separate entry point rather than a changed signature, so the C++ that links
/// the previous one keeps building (AGENTS.md: a change must not break another group's build).
#[no_mangle]
pub unsafe extern "C" fn ok_card_absent_mods_in(game:*const c_char,card:*const c_char,msg:*mut c_char,cap:i32)->i32 {
    let result=std::panic::catch_unwind(||{
        let card=cstr_opt(card).ok_or("card path missing")?;
        let game=cstr_opt(game).filter(|g|!g.is_empty()).map(std::path::PathBuf::from).unwrap_or_else(installed_game_root);
        crate::oklib::card_absent_mods(&game,std::path::Path::new(&card))
    }).unwrap_or_else(|_|Err("card_absent_mods: panic".into()));
    match result{Ok(absent)=>{write_err(msg,cap,&absent.join("\n"));0},Err(e)=>{write_err(msg,cap,&e);-1}}
}

/// **Where the player's game is, when the settings do not say** (`oklib::discover_installation`). `card` may be null:
/// then only the library's own `meta.mods_dir` is asked. Writes `<game path>\n<which step found it>` into `msg` and
/// returns 0; -1 when nothing could be found (and `msg` says why there is nothing to say). Nothing here searches a
/// disk. The caller decides what to do with it -- the reader writes it into 設定 › 遊戲目錄 and says on screen which
/// step it came from (2026-12-17: a package's first open had no game and called five installed mods missing).
#[no_mangle]
pub unsafe extern "C" fn ok_discover_installation(card:*const c_char,lib:*const c_char,current:*const c_char,msg:*mut c_char,cap:i32)->i32 {
    let result=std::panic::catch_unwind(||{
        let lib=cstr_opt(lib).filter(|l|!l.is_empty()).ok_or("base library path required")?;
        let card=cstr_opt(card).filter(|c|!c.is_empty());
        // `current` is what the settings hold now: a real installation ends this with "nothing to find", anything else
        // (gone, moved, or never an installation) is searched past and replaced.
        let current=cstr_opt(current).filter(|c|!c.is_empty());
        crate::oklib::discover_installation(card.as_deref().map(std::path::Path::new),std::path::Path::new(&lib),
            current.as_deref().map(std::path::Path::new))
            .ok_or_else(||"no installation found: the card is not inside one and the mod index names none that is \
                on this machine".to_string())
    }).unwrap_or_else(|_|Err("discover_installation: panic".into()));
    match result{
        Ok((game,how))=>{write_err(msg,cap,&format!("{}\n{how}",game.display()));0}
        Err(e)=>{write_err(msg,cap,&e);-1}
    }
}

/// One mod's section of a card's `okMx` (Tools/ok-extract/src/okmods.rs; the mod host's card data, e.g. `pair-counter`
/// written when a one-on-one ends): its data bytes into `data` (up to `cap`) and its version into `version`. Returns the
/// data length (more than `cap`: nothing copied, call again with that much room), -2 when the card has no section for
/// the mod, -1 and the error in `err`.
#[no_mangle]
pub unsafe extern "C" fn ok_card_mod_section_get(card:*const c_char,mod_id:*const c_char,version:*mut u32,data:*mut u8,cap:i32,err:*mut c_char,err_cap:i32)->i32 {
    let result=std::panic::catch_unwind(||->Result<Option<crate::okmods::Section>,String>{
        let card=cstr_opt(card).ok_or("card path missing")?;
        let id=cstr_opt(mod_id).ok_or("mod id missing")?;
        let bytes=std::fs::read(&card).map_err(|e|format!("{card}: {e}"))?;
        crate::okmods::read_data(&bytes)?.get(&id).transpose()
    }).unwrap_or_else(|_|Err("card_mod_section_get: panic".into()));
    match result{
        Ok(None)=>-2,
        Ok(Some(section))=>{
            if !version.is_null(){*version=section.version;}
            let n=section.data.len();
            if n<=cap.max(0) as usize && !data.is_null(){std::ptr::copy_nonoverlapping(section.data.as_ptr(),data,n);}
            n as i32
        }
        Err(e)=>{write_err(err,err_cap,&e);-1}
    }
}

/// Sets (or with `remove` != 0 removes) one mod's section of a card's `okMx` in place: every other section and the
/// card's identity stay (okmods::with_data writes `okId` when the card had none). The file is replaced through a
/// temporary file next to it. 0, or -1 and the error in `err`.
#[no_mangle]
pub unsafe extern "C" fn ok_card_mod_section_set(card:*const c_char,mod_id:*const c_char,version:u32,data:*const u8,len:i32,remove:i32,err:*mut c_char,err_cap:i32)->i32 {
    let result=std::panic::catch_unwind(||->Result<(),String>{
        let card=cstr_opt(card).ok_or("card path missing")?;
        let id=cstr_opt(mod_id).ok_or("mod id missing")?;
        if id.is_empty(){return Err("mod id missing".into());}
        let bytes=std::fs::read(&card).map_err(|e|format!("{card}: {e}"))?;
        let mut mods=crate::okmods::read_data(&bytes)?;
        if remove!=0{
            if !mods.remove(&id){return Ok(());}
        }else{
            let payload=if data.is_null()||len<=0{Vec::new()}else{std::slice::from_raw_parts(data,len as usize).to_vec()};
            let requires=mods.get(&id).and_then(Result::ok).and_then(|s|s.requires);
            mods.set(&id,&crate::okmods::Section{version,requires,data:payload});
        }
        let out=crate::okmods::with_data(&bytes,&mods)?;
        let tmp=format!("{card}.okmx.tmp");
        std::fs::write(&tmp,&out).map_err(|e|format!("{tmp}: {e}"))?;
        std::fs::rename(&tmp,&card).map_err(|e|{let _=std::fs::remove_file(&tmp);format!("{card}: {e}")})
    }).unwrap_or_else(|_|Err("card_mod_section_set: panic".into()));
    match result{Ok(())=>0,Err(e)=>{write_err(err,err_cap,&e);-1}}
}

/// Convert a card to an OK card (`out`): an original KKS card with its zipmods (OK_GAME_ROOT, or `game`), or an
/// edited OK card made again. Uses the configured base library. Returns 0 and "digest parts pack-bytes" in `msg`.
#[no_mangle]
pub unsafe extern "C" fn ok_okcard_make(game:*const c_char,card:*const c_char,out:*const c_char,msg:*mut c_char,cap:i32)->i32 {
    okcard_make_impl(game,card,out,None,msg,cap)
}
/// Scene-selected outfit; preserve all original coordinate indices.
#[no_mangle]
pub unsafe extern "C" fn ok_okcard_make_outfit(game:*const c_char,card:*const c_char,out:*const c_char,outfit:i32,msg:*mut c_char,cap:i32)->i32 {
    okcard_make_impl(game,card,out,Some(outfit),msg,cap)
}
/// The OK card at `card`, opened from itself alone in another process (okcard_check.rs): its report as JSON in `out`.
/// Returns its length, -1 when it does not fit. Takes as long as opening every outfit does: call it off the game thread.
#[no_mangle]
pub unsafe extern "C" fn ok_okcard_check(card:*const c_char,out:*mut c_char,cap:i32)->i32 {
    let text=std::panic::catch_unwind(||{
        let Some(card)=cstr_opt(card) else{return String::new();};
        serde_json::to_string(&crate::okcard_check::check(std::path::Path::new(&card))).unwrap_or_default()
    }).unwrap_or_default();
    if text.len() as i64>=cap as i64 {return -1;}
    write_err(out,cap,&text);text.len() as i32
}
unsafe fn okcard_make_impl(game:*const c_char,card:*const c_char,out:*const c_char,outfit:Option<i32>,msg:*mut c_char,cap:i32)->i32 {
    let result=std::panic::catch_unwind(||{
        let (Some(card),Some(out))=(cstr_opt(card),cstr_opt(out)) else{return Err("okcard: path missing".to_string());};
        let lib=crate::oklib::configured_library().ok_or("OK base library not configured")?;
        let game=cstr_opt(game).filter(|g|!g.is_empty()).map(std::path::PathBuf::from).unwrap_or_else(installed_game_root);
        let (digest,parts,bytes,pack)=match outfit {
            Some(index)=>crate::oklib::remake_ok_card_for_outfit(&lib,&game,std::path::Path::new(&card),index)?,
            None=>crate::oklib::remake_ok_card(&lib,&game,std::path::Path::new(&card))?,
        };
        std::fs::write(&out,&bytes).map_err(|e|format!("{out}: {e}"))?;
        // `depends=parents` for a bred child kept dependent on her parents (oklib::refresh_dependent_child): the
        // reader says so on screen, because "saved" must never hide that the card either did or did not stop being
        // the small one that needs her parents.
        let depends=if crate::breed::is_dependent(&bytes){" depends=parents"}else{""};
        Ok(format!("{digest} parts={parts} pack={pack}{depends}"))
    }).unwrap_or_else(|_|Err("okcard: panic".into()));
    match result{Ok(summary)=>{write_err(msg,cap,&summary);0},Err(e)=>{write_err(msg,cap,&e);-1}}
}

#[no_mangle]
pub unsafe extern "C" fn ok_appearance_request(root:*const c_char,request:*const c_char,report:*const c_char,err:*mut c_char,cap:i32)->i32 {
    static LOCK:Mutex<()>=Mutex::new(());
    let result=std::panic::catch_unwind(||{
        let (Some(root),Some(request),Some(report))=(cstr_opt(root),cstr_opt(request),cstr_opt(report)) else{return Err("圖片選擇請求缺少路徑".into());};
        // The maker's scene lists only read the game folder, for 25 s the first time: nothing else waits for them.
        let reads_only=std::fs::read(&request).ok().and_then(|b|serde_json::from_slice::<serde_json::Value>(&b).ok())
            .is_some_and(|r|r["action"]=="maker_preview_catalog");
        let _guard=if reads_only{None}else{Some(LOCK.lock().map_err(|_|"圖片選擇工作鎖定失敗".to_string())?)};
        let result=crate::appearance::request(std::path::Path::new(&root),std::path::Path::new(&request))?;
        std::fs::write(report,serde_json::to_vec(&result).map_err(|e|e.to_string())?).map_err(|e|e.to_string())
    }).unwrap_or_else(|_|Err("圖片選擇資源處理失敗".into()));
    match result{Ok(())=>0,Err(e)=>{write_err(err,cap,&e);-1}}
}

#[no_mangle]
pub unsafe extern "C" fn ok_head_texture_changes(target:*mut OkSession,source:*const OkSession,indices:*mut i32,capacity:i32,apply:i32,err:*mut c_char,cap:i32)->i32 {
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
        if target.is_null()||source.is_null()||std::ptr::eq(target as *const OkSession,source){return Err("invalid appearance sessions".to_string());}
        let target=&mut *target;let source=&*source;let changed=target.head_texture_changes(source)?;
        if capacity<changed.len() as i32||(!changed.is_empty()&&indices.is_null()){return Err("appearance index buffer is too small".into());}
        for(i,index)in changed.iter().enumerate(){*indices.add(i)=*index as i32;}
        if apply!=0 {target.copy_head_textures(source,&changed);}
        Ok(changed.len() as i32)
    })).unwrap_or_else(|_|Err("appearance texture transaction failed".into()));
    match result {Ok(count)=>count,Err(error)=>{write_err(err,cap,&error);-1}}
}

pub type PrivateSkinCallback = unsafe extern "C" fn(*mut std::ffi::c_void,i32,i32,i32,*const f32,*const f32,*const f32);
#[derive(Clone,Copy)]
pub(crate) struct PrivateSkinObserver {pub callback:PrivateSkinCallback,pub context:usize,pub role:i32}
impl PrivateSkinObserver {
    pub(crate) fn emit(self,index:usize,part:&crate::session::SessionPart) {
        if part.positions.len()!=part.normals.len(){return;}
        unsafe {(self.callback)(self.context as *mut std::ffi::c_void,self.role,index as i32,part.positions.len() as i32,
            part.positions.as_ptr().cast(),part.normals.as_ptr().cast(),
            if part.rest_tangents.len()!=part.positions.len(){ptr::null()}else{part.rest_tangents.as_ptr().cast()});}
    }
}

#[no_mangle]
pub unsafe extern "C" fn ok_head_look_error(s:*mut OkSession,out:*mut f32)->i32 {
    // Last head-look check: out[0] = face vs limited desired direction, out[1] = desired vs target (degrees).
    let Some(s)=sess_ref(s) else{return -1;};
    if out.is_null() {return -1;}
    let Some((residual,excess))=s.head_look.last_error else{return 1;};
    *out=residual;*out.add(1)=excess;0
}
#[no_mangle]
pub unsafe extern "C" fn ok_penis_tip(s:*mut OkSession,out:*mut f32)->i32 {
    // The end of his penis mesh now (belly_bulge::penis_tip), his skeleton space, metres.
    let Some(s)=sess_ref(s) else{return -1;};
    if out.is_null() {return -1;}
    let Some(p)=crate::belly_bulge::penis_tip(s) else{
        // Said once a reason, not once a frame: the caller asks every frame, and a silent `None` is what let the belly
        // wrap stay switched off unnoticed.
        static SAID:std::sync::Mutex<Option<&'static str>>=std::sync::Mutex::new(None);
        let why=crate::belly_bulge::penis_tip_missing(s);
        if let Ok(mut said)=SAID.lock(){if said.as_deref()!=Some(why){*said=Some(why);
            ffi_log(1,&format!("ok_penis_tip: no glans read -- {why}"));}}
        return 1;};
    std::ptr::copy_nonoverlapping(p.as_ptr(),out,3);0
}
#[no_mangle]
pub unsafe extern "C" fn ok_belly_bulge_past(s:*mut OkSession,tip:*const f32,out:*mut f32,target:*mut c_char,cap:i32)->i32 {
    // How far a point (her skeleton space, metres) is outside her skin now (belly_bulge::past): out[0] past (negative
    // inside), out[1] how far the skin vertex that says so is, out[2] how far `target` (the swell that moves it most)
    // moves it at weight 100.
    let Some(s)=sess_ref(s) else{return -1;};
    if tip.is_null()||out.is_null()||target.is_null()||cap<=0 {return -1;}
    let Some((d,near,name,moves))=crate::belly_bulge::past(s,[*tip,*tip.add(1),*tip.add(2)]) else{return 1;};
    if name.len()>=cap as usize {return 1;}
    *out=d;*out.add(1)=near;*out.add(2)=moves;
    std::ptr::copy_nonoverlapping(name.as_ptr(),target as *mut u8,name.len());*target.add(name.len())=0;0
}
#[no_mangle]
pub unsafe extern "C" fn ok_belly_wrap_deltas(s:*mut OkSession,at:*const f32,radius:f32,out_idx:*mut u32,out_d:*mut f32,max:u32)->i32 {
    // How her body's skin moves this frame to wrap his penis in her (belly_bulge::wrap_deltas): at = her entrance, his
    // glans, the way her belly faces (her skeleton space, metres, 9 floats; that way zero: read off her skin), radius
    // his and a margin. Writes up to max (body vertex index, move in the mesh's own space, Unity metres, then the turn of
    // its normal there: 6 floats each); returns how many there are, -1 on bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if at.is_null()||out_idx.is_null()||out_d.is_null() {return -1;}
    let from=[*at,*at.add(1),*at.add(2)];let to=[*at.add(3),*at.add(4),*at.add(5)];let up=[*at.add(6),*at.add(7),*at.add(8)];
    let moves=crate::belly_bulge::wrap_deltas(s,from,to,up,radius);
    for (i,(j,d)) in moves.iter().take(max as usize).enumerate(){*out_idx.add(i)=*j;for k in 0..6{*out_d.add(i*6+k)=d[k];}}
    moves.len() as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_session_prepare_shaped_baselines(s:*mut OkSession) {
    // The baselines a static interaction frame would make first (OkSession::prepare_shaped_baselines); any thread that
    // owns the session.
    if let Some(s)=sess_ref(s){s.prepare_shaped_baselines();}
}
#[no_mangle]
pub unsafe extern "C" fn ok_belly_wrap_prepare(s:*mut OkSession) {
    // Her wrap's vertex table built ahead on a thread of its own (belly_bulge::wrap_prepare), the session idle.
    if let Some(s)=sess_ref(s){crate::belly_bulge::wrap_prepare(s);}
}
#[no_mangle]
pub unsafe extern "C" fn ok_belly_wrap_start(s:*mut OkSession,at:*const f32,radius:f32,wrap:i32,cover:i32)->i32 {
    // This frame's wrap and clothes on the wrap worker (belly_bulge::wrap_start), the session idle: at as
    // ok_belly_wrap_deltas, wrap 0 her skin left alone (her breasts still push her clothes), cover 0 her clothes left
    // alone. 1 started, 0 the last one still runs, -1 bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if at.is_null() {return -1;}
    let from=[*at,*at.add(1),*at.add(2)];let to=[*at.add(3),*at.add(4),*at.add(5)];let up=[*at.add(6),*at.add(7),*at.add(8)];
    crate::belly_bulge::wrap_start(s,wrap!=0,from,to,up,radius,cover!=0) as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_belly_wrap_take(s:*mut OkSession,cover:i32,out_idx:*mut u32,out_d:*mut f32,max:u32,cloth_part:*mut u32,cloth_idx:*mut u32,cloth_d:*mut f32,cloth_max:u32,cloth_n:*mut u32,cpu_parts:*mut i32,cpu_max:u32,cpu_n:*mut u32)->i32 {
    // The finished job of ok_belly_wrap_start, the session idle. Her body's moves as ok_belly_wrap_deltas (the count
    // returned; -2 none ready, -1 bad input), her garments' as ok_cover_deltas (cloth_n), the garments with their own rig
    // to draw from their CPU vertices as ok_set_cover (cpu_n; those are kept over her skin from here on, cover 1).
    let Some(s)=sess_ref(s) else{return -1;};
    if out_idx.is_null()||out_d.is_null()||cloth_part.is_null()||cloth_idx.is_null()||cloth_d.is_null()||cloth_n.is_null()||cpu_parts.is_null()||cpu_n.is_null() {return -1;}
    let Some(done)=crate::belly_bulge::wrap_take(s) else{return -2;};
    for (i,(j,d)) in done.body.iter().take(max as usize).enumerate(){*out_idx.add(i)=*j;for k in 0..6{*out_d.add(i*6+k)=d[k];}}
    let n=done.body.len() as i32;
    let mut k=0usize;
    for (part,list) in &done.cloth {for (j,d) in list{
        if k<cloth_max as usize{*cloth_part.add(k)=*part as u32;*cloth_idx.add(k)=*j;for a in 0..3{*cloth_d.add(k*3+a)=d[a];}k+=1;}}}
    *cloth_n=k as u32;
    let parts=crate::belly_bulge::keep_cover(s,cover!=0,done.body,done.field.as_deref());
    crate::cloth_gpu::note(&*s as *const OkSession as usize,0,&parts);
    for (i,p) in parts.iter().take(cpu_max as usize).enumerate(){*cpu_parts.add(i)=*p as i32;}
    *cpu_n=parts.len().min(cpu_max as usize) as u32;
    n
}
#[no_mangle]
pub unsafe extern "C" fn ok_belly_bone_deltas(s:*mut OkSession,at:*const f32,radius:f32,out_idx:*mut u32,out_d:*mut f32,max:u32)->i32 {
    // As ok_belly_wrap_deltas, her skin moved by the belly bones his penis pushes (belly_bulge::bone_deltas, ok.HScene.Wrap 3).
    let Some(s)=sess_ref(s) else{return -1;};
    if at.is_null()||out_idx.is_null()||out_d.is_null() {return -1;}
    let from=[*at,*at.add(1),*at.add(2)];let to=[*at.add(3),*at.add(4),*at.add(5)];let up=[*at.add(6),*at.add(7),*at.add(8)];
    let moves=crate::belly_bulge::bone_deltas(s,from,to,up,radius);
    for (i,(j,d)) in moves.iter().take(max as usize).enumerate(){*out_idx.add(i)=*j;for k in 0..6{*out_d.add(i*6+k)=d[k];}}
    moves.len() as i32
}

#[no_mangle]
pub unsafe extern "C" fn ok_set_cover(s:*mut OkSession,on:i32,body_idx:*const u32,body_d:*const f32,n:u32,out_parts:*mut i32,max:u32)->i32 {
    // Her garments with their own rig kept over her skin as they are skinned on the CPU (on 1), or no longer (0)
    // (belly_bulge::set_cover). body_idx/body_d her body's skin moves now, as ok_belly_wrap_deltas gave them (n, may be 0).
    // Writes up to max of the garments it moves (session part indices: to be drawn from their CPU vertices); returns how
    // many there are, -1 on bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if (n>0&&(body_idx.is_null()||body_d.is_null()))||(max>0&&out_parts.is_null()) {return -1;}
    let moves:Vec<(u32,[f32;6])>=(0..n as usize).map(|i|(*body_idx.add(i),std::array::from_fn(|k|*body_d.add(i*6+k)))).collect();
    let parts=crate::belly_bulge::set_cover(s,on!=0,moves);
    crate::cloth_gpu::note(&*s as *const OkSession as usize,0,&parts);
    for (i,p) in parts.iter().take(max as usize).enumerate(){*out_parts.add(i)=*p as i32;}
    parts.len() as i32
}
#[no_mangle]
pub extern "C" fn ok_cover_split(on:i32) {
    // Only the garments that reach her pushing skin drawn from the CPU (belly_bulge cover::COVER_SPLIT).
    crate::belly_bulge::set_cover_split(on!=0);
}
#[no_mangle]
pub unsafe extern "C" fn ok_cover_deltas(s:*mut OkSession,body_idx:*const u32,body_d:*const f32,n:u32,out_part:*mut u32,out_idx:*mut u32,out_d:*mut f32,max:u32)->i32 {
    // Her clothes kept over her skin this frame (belly_bulge::cover_deltas): her body's skin moves as ok_belly_wrap_deltas
    // gave them (n of them, may be 0). Writes up to max (session part index, vertex index, move in the mesh's own space,
    // Unity metres: 3 floats each); returns how many there are, -1 on bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if out_part.is_null()||out_idx.is_null()||out_d.is_null()||(n>0&&(body_idx.is_null()||body_d.is_null())) {return -1;}
    let moves:Vec<(u32,[f32;6])>=(0..n as usize).map(|i|(*body_idx.add(i),std::array::from_fn(|k|*body_d.add(i*6+k)))).collect();
    let mut k=0usize;
    for (part,list) in crate::belly_bulge::cover_deltas(s,&moves){for (j,d) in list{
        if k<max as usize{*out_part.add(k)=part as u32;*out_idx.add(k)=j;for a in 0..3{*out_d.add(k*3+a)=d[a];}}k+=1;}}
    k as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_thigh_jiggle(s:*mut OkSession,dt:f32,gain:f32,out_part:*mut i32,out_idx:*mut u32,out_d:*mut f32,max:u32)->i32 {
    // Her thighs' and buttocks' jiggle dt seconds on (thigh_jiggle; 0 steps nothing and gives the moves again, for a
    // larger buffer). gain scales the swing limits (0 turns it off and forgets her springs). out_part: her body's session
    // part index. Writes up to max (vertex index, move in the mesh's own space, Unity metres: 3 floats each); returns how
    // many there are, -2 none (no female body), -1 bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if out_part.is_null()||out_idx.is_null()||out_d.is_null()||!dt.is_finite()||!gain.is_finite() {return -1;}
    let Some((part,moves))=crate::thigh_jiggle::thigh_jiggle(s,dt,gain) else{return -2;};
    *out_part=part as i32;
    for (k,(j,d)) in moves.iter().enumerate().take(max as usize){*out_idx.add(k)=*j;for a in 0..3{*out_d.add(k*3+a)=d[a];}}
    moves.len() as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_squeeze_set(s:*mut OkSession,colliders:*const crate::squeeze::OkSqueezeCollider,n:u32,params:*const crate::squeeze::OkSqueezeParams)->i32 {
    // Her soft tissue pressed by rigid colliders (squeeze; Docs/SOFT_BODY_SQUEEZE_PLAN.md 11.1): the header says what each
    // of these four promises.
    let Some(s)=sess_ref(s) else{return -1;};
    if (n>0&&colliders.is_null())||n>4096 {return -1;}
    let list=if n==0{&[][..]}else{std::slice::from_raw_parts(colliders,n as usize)};
    crate::squeeze::set(s,list,if params.is_null(){Default::default()}else{*params})
}
#[no_mangle]
pub unsafe extern "C" fn ok_squeeze_solve(s:*mut OkSession,dt:f32,out_part:*mut i32,out_idx:*mut u32,out_d:*mut f32,max:u32,out_revision:*mut u32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    if out_part.is_null()||out_idx.is_null()||out_d.is_null()||out_revision.is_null()||!dt.is_finite() {return -1;}
    *out_part=-1;*out_revision=0;
    crate::squeeze::solve(s,dt,|part,moves,revision|{
        *out_part=part as i32;*out_revision=revision;
        let n=moves.len().min(max as usize);
        for (k,(j,d)) in moves[..n].iter().enumerate(){*out_idx.add(k)=*j;for a in 0..6{*out_d.add(k*6+a)=d[a];}}
        n as i32
    }).unwrap_or(-2)
}
#[no_mangle]
pub unsafe extern "C" fn ok_squeeze_cloth(s:*mut OkSession,out_part:*mut u32,out_idx:*mut u32,out_d:*mut f32,max:u32)->i32 {
    // Her clothes' share of the last ok_squeeze_solve (squeeze::cloth): (session part, vertex, move in the garment
    // mesh's own space, 3 floats). Writes up to max; returns how many there are, -1 bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if out_part.is_null()||out_idx.is_null()||out_d.is_null() {return -1;}
    let mut k=0usize;
    for (p,m) in crate::squeeze::cloth(s) {for (j,d) in m {if k<max as usize{*out_part.add(k)=p as u32;*out_idx.add(k)=j;for a in 0..3{*out_d.add(k*3+a)=d[a];}}k+=1;}}
    k as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_squeeze_cloth_own(s:*mut OkSession,out_part:*mut u32,max:u32)->i32 {
    // Her garments with their own rig that follow her pressed skin now (squeeze::own_parts): session parts, to be drawn
    // from what the session's garment solve works out (as ok_thigh_jiggle_cloth's 0xFFFFFFFF rows). Writes up to max;
    // returns how many there are, -1 bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if out_part.is_null() {return -1;}
    let parts=crate::squeeze::own_parts(s);
    for (k,p) in parts.iter().enumerate() {if k<max as usize{*out_part.add(k)=*p as u32;}}
    parts.len() as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_squeeze_stats(s:*mut OkSession,out:*mut crate::squeeze::OkSqueezeStats)->i32 {
    let size=std::mem::size_of::<crate::squeeze::OkSqueezeStats>() as u32;
    let Some(s)=sess_ref(s) else{return -1;};
    if out.is_null()||(*out).struct_size<size {return -1;}
    *out=crate::squeeze::OkSqueezeStats{struct_size:size,..crate::squeeze::stats(s)};
    1
}
#[no_mangle]
pub unsafe extern "C" fn ok_squeeze_probe(s:*mut OkSession,region:i32,out9:*mut f32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    if out9.is_null()||!(0..crate::squeeze::REGIONS as i32).contains(&region) {return -1;}
    let Some(at)=crate::squeeze::probe(s,region as usize) else{return 0;};
    std::ptr::copy_nonoverlapping(at.as_ptr(),out9,9);
    1
}
#[no_mangle]
pub unsafe extern "C" fn ok_thigh_jiggle_cloth(s:*mut OkSession,out_part:*mut u32,out_idx:*mut u32,out_d:*mut f32,max:u32)->i32 {
    // Her clothes' share of the jiggle (thigh_jiggle::cloth_moves): (part, vertex, move in the mesh's own space) for her
    // garments on her body skeleton; vertex u32::MAX marks a garment with its own rig to draw from its CPU vertices.
    // Writes up to max; returns how many there are, -1 bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if out_part.is_null()||out_idx.is_null()||out_d.is_null() {return -1;}
    let (cpu,moves)=crate::thigh_jiggle::cloth_moves(s);
    crate::cloth_gpu::note(&*s as *const OkSession as usize,1,&cpu);
    let all=cpu.iter().map(|&p|(p,u32::MAX,[0f32;3])).chain(moves.iter().flat_map(|(p,m)|m.iter().map(move|(j,d)|(*p,*j,*d))));
    let mut k=0usize;
    for (p,j,d) in all {if k<max as usize{*out_part.add(k)=p as u32;*out_idx.add(k)=j;for a in 0..3{*out_d.add(k*3+a)=d[a];}}k+=1;}
    k as i32
}
#[no_mangle]
pub extern "C" fn ok_cloth_gpu_set(on:i32) {
    // Her garments with their own rig stay on the GPU route while her clothes are pushed over her skin and follow her
    // thighs' jiggle: their moves come from ok_cloth_gpu_moves (cloth_gpu). 0 off (the CPU route, as before).
    // 2: the push and the jiggle themselves worked out on the GPU (ok_cloth_gpu_job / _field / _garment, ClothCover.usf).
    crate::cloth_gpu::set_mode(on);
}
#[no_mangle]
pub extern "C" fn ok_cloth_px_set(mode:i32) {
    // Skirts and sleeves as PhysX cloth (cloth_px): 0 off (their DynamicBones, as before), 1 both, 2 skirts, 3 sleeves.
    // A change starts every cloth over.
    if crate::cloth_px::mode()!=mode {crate::cloth_px::set_mode(mode);crate::cloth_px::reset_all();}
}
#[no_mangle]
pub extern "C" fn ok_cloth_px_solver(solver:i32) {
    // Which host simulates the cloth: 0 PhysX, 1 NVIDIA FleX. A change starts every cloth over (FleX's finer mesh needs
    // the garments loaded again: cloth_refine runs as they load).
    if crate::cloth_px::solver()!=solver {crate::cloth_px::set_solver(solver);crate::cloth_px::reset_all();}
}
#[no_mangle]
pub unsafe extern "C" fn ok_cloth_px_part(s:*mut OkSession,part:i32)->i32 {
    // 1 when this garment is PhysX cloth now: Unreal draws it from its CPU vertices.
    let Some(s)=sess_ref(s) else{return 0;};
    let Some(p)=usize::try_from(part).ok().and_then(|i|s.parts.get(i)) else{return 0;};
    crate::cloth_px::is_cloth(&*s as *const OkSession as usize,part as usize,p) as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_cloth_px_scene(s:*mut OkSession,shapes:*const crate::cloth_px::OkClothSceneShape,n:u32) {
    // The furniture round her (her skeleton space): her cloth is kept out of it, and loose of a pose that lies in it.
    let Some(s)=sess_ref(s) else{return;};
    let list=if shapes.is_null()||n==0 {&[][..]} else {std::slice::from_raw_parts(shapes,n as usize)};
    crate::cloth_px::set_scene(&*s as *const OkSession as usize,list);
}
#[no_mangle]
pub unsafe extern "C" fn ok_cloth_px_stats(out:*mut f32,max:u32)->i32 {
    // Since the last call: [cloths, particles, free particles, steps, mean step ms, largest offset mm, clamped, pushed].
    if out.is_null() {return 0;}
    let st=crate::cloth_px::take_stats();
    let v=[st.cloths as f32,st.particles as f32,st.free as f32,st.steps as f32,
        if st.steps>0{st.step_us as f32/st.steps as f32/1000.}else{0.},st.max_offset_mm,st.clamped as f32,st.pushed as f32];
    let n=v.len().min(max as usize);std::ptr::copy_nonoverlapping(v.as_ptr(),out,n);n as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_cloth_gpu_job(s:*mut OkSession,part:i32)->i32 {
    // A garment's route this pose (ok.ClothGpu): -1 none of this, 0 its moves (ok_cloth_gpu_moves), >0 done on the GPU
    // (the revision of its still data: ok_cloth_gpu_garment again when it changes).
    let Some(s)=sess_ref(s) else{return -1;};
    if part<0 {return -1;}
    crate::cloth_gpu::job(&*s as *const OkSession as usize,part as usize)
}
#[no_mangle]
pub unsafe extern "C" fn ok_cloth_gpu_field(s:*mut OkSession,out:*mut u32,max:u32)->i32 {
    // This pose's field of her skin for ClothCover.usf (cloth_gpu::build_field): up to max words; returns how many there
    // are, 0 none, -1 bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if max>0&&out.is_null() {return -1;}
    let Some(f)=crate::cloth_gpu::field(&*s as *const OkSession as usize) else{return 0;};
    for (i,w) in f.iter().take(max as usize).enumerate(){*out.add(i)=*w;}
    f.len() as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_cloth_gpu_garment(s:*mut OkSession,part:i32,out:*mut u32,max:u32)->i32 {
    // A garment's still data for ClothCover.usf (cloth_gpu::garment): up to max words; returns how many, 0 none, -1 bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if part<0||(max>0&&out.is_null()) {return -1;}
    let Some(p)=s.parts.get(part as usize) else{return -1;};
    let g=crate::cloth_gpu::garment(&*s as *const OkSession as usize,part as usize,p);
    for (i,w) in g.iter().take(max as usize).enumerate(){*out.add(i)=*w;}
    g.len() as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_cloth_gpu_moves(s:*mut OkSession,part:i32,out_idx:*mut u32,out_d:*mut f32,max:u32)->i32 {
    // This pose's moves of a garment kept on the GPU route (cloth_gpu): up to max (vertex, move in the session's Unity
    // space after the placement correction, metres: 3 floats each); returns how many there are, -1 bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if part<0||(max>0&&(out_idx.is_null()||out_d.is_null())) {return -1;}
    let moves=crate::cloth_gpu::moves(&*s as *const OkSession as usize,part as usize);
    for (k,(j,d)) in moves.iter().enumerate().take(max as usize){*out_idx.add(k)=*j;for a in 0..3{*out_d.add(k*3+a)=d[a];}}
    moves.len() as i32
}
#[no_mangle]
pub extern "C" fn ok_cloth_gpu_verify(on:i32) {
    // ok.ClothGpuVerify (diagnosis, default off): with ok.ClothGpu 2 the garment stays the GPU's, and the CPU route's moves
    // are worked out as well and kept apart (ok_cloth_gpu_verify_moves), so the gate compares the two in the one frame.
    // It costs what the CPU route costs: the frame rate falls back to ok.ClothGpu 0's while it is on.
    crate::cloth_gpu::set_verify(on!=0);
}
#[no_mangle]
pub unsafe extern "C" fn ok_cloth_gpu_verify_moves(s:*mut OkSession,part:i32,out_idx:*mut u32,out_d:*mut f32,max:u32)->i32 {
    // What the CPU route worked out this pose for a garment the GPU has (ok_cloth_gpu_verify): the same (vertex, move)
    // as ok_cloth_gpu_moves, in the same space. Up to max; returns how many there are, 0 it moved nothing, -1 bad input
    // **or nothing worked out this pose** (the flag was turned on after the solve): the gate must then compare nothing,
    // not read it as "it moved nothing".
    let Some(s)=sess_ref(s) else{return -1;};
    if part<0||(max>0&&(out_idx.is_null()||out_d.is_null())) {return -1;}
    let Some(moves)=crate::cloth_gpu::verify_moves(&*s as *const OkSession as usize,part as usize) else{return -1;};
    for (k,(j,d)) in moves.iter().enumerate().take(max as usize){*out_idx.add(k)=*j;for a in 0..3{*out_d.add(k*3+a)=d[a];}}
    moves.len() as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_cloth_gpu_verify_base(s:*mut OkSession,part:i32,out:*mut f32,max:u32)->i32 {
    // The positions this pose's verify moves were measured from (ok_cloth_gpu_verify): the garment skinned as the CPU
    // route draws it, before the push and the jiggle, 3 floats a vertex in the same space as the moves. Up to max
    // vertices; returns how many there are, -1 bad input or nothing worked out this pose.
    let Some(s)=sess_ref(s) else{return -1;};
    if part<0||(max>0&&out.is_null()) {return -1;}
    let Some(p)=crate::cloth_gpu::verify_base(&*s as *const OkSession as usize,part as usize) else{return -1;};
    for (k,v) in p.iter().enumerate().take(max as usize){for a in 0..3{*out.add(k*3+a)=v[a];}}
    p.len() as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_cloth_gpu_verify_halvings(s:*mut OkSession,part:i32,out:*mut u32,max:u32)->i32 {
    // How often the CPU route halved each vertex's push in the flip rounds (ok.ClothGpuVerify): a move 2^k times the GPU's
    // means the two counted k different flipped triangles. Up to max; returns how many, -1 bad input or none this pose.
    let Some(s)=sess_ref(s) else{return -1;};
    if part<0||(max>0&&out.is_null()) {return -1;}
    let Some(c)=crate::cloth_gpu::verify_halve(&*s as *const OkSession as usize,part as usize) else{return -1;};
    for (k,v) in c.iter().enumerate().take(max as usize){*out.add(k)=*v;}
    c.len() as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_cloth_gpu_verify_lift(s:*mut OkSession,part:i32,out_follow:*mut f32,out_lift:*mut f32,max:u32,out_ran:*mut u32,out_serial:*mut u32)->i32 {
    // The stage the push works from (ok_cloth_gpu_verify): how far the cloth's follow and the lift moved each vertex,
    // 3 floats each, in the same space. Up to max vertices; returns how many, -1 bad input or nothing this pose.
    // `out_ran`: bit 0 the follow ran this pose, bit 1 the lift did. **A stage that never ran leaves zeroes, which reads
    // exactly like "it ran and moved nothing"**, so the caller is told which, and compares only the ones that ran.
    // `out_serial`: the field this was worked out against (cloth_gpu::field_serial), to put beside the field the GPU
    // read -- so "a frame apart" is read off the two numbers instead of guessed from odd readings.
    let Some(s)=sess_ref(s) else{return -1;};
    if part<0||(max>0&&(out_follow.is_null()||out_lift.is_null())) {return -1;}
    let Some((f,l,has_f,has_l,serial))=crate::cloth_gpu::verify_lift(&*s as *const OkSession as usize,part as usize) else{return -1;};
    for (k,v) in f.iter().enumerate().take(max as usize){for a in 0..3{*out_follow.add(k*3+a)=v[a];}}
    for (k,v) in l.iter().enumerate().take(max as usize){for a in 0..3{*out_lift.add(k*3+a)=v[a];}}
    if !out_ran.is_null(){*out_ran=has_f as u32|((has_l as u32)<<1);}
    if !out_serial.is_null(){*out_serial=serial;}
    f.len().min(l.len()) as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_back_exit(s:*mut OkSession,at:*const f32,out:*mut f32)->i32 {
    // Where the line from her entrance to his glans comes out of her through her back (belly_bulge::back_exit): at = her
    // entrance, his glans, the way her belly faces (her skeleton space, metres, 9 floats); out = the place and her skin's
    // outward normal there (6). 0 found, 1 none (still in her, or out on her belly side), -1 bad input.
    let Some(s)=sess_ref(s) else{return -1;};
    if at.is_null()||out.is_null() {return -1;}
    let from=[*at,*at.add(1),*at.add(2)];let to=[*at.add(3),*at.add(4),*at.add(5)];let up=[*at.add(6),*at.add(7),*at.add(8)];
    let Some((p,n))=crate::belly_bulge::back_exit(s,from,to,up) else{return 1;};
    for k in 0..3{*out.add(k)=p[k];*out.add(3+k)=n[k];}0
}
#[no_mangle]
pub unsafe extern "C" fn ok_penis_clip_deltas(s:*mut OkSession,at:*const f32,out_idx:*mut u32,out_d:*mut f32,max:u32)->i32 {
    // His penis past her skin folded under it (belly_bulge::clip_deltas): at = where he comes out of her, her skin's
    // outward normal there, the way his penis points, how much further under her skin (his skeleton space, metres, 10 floats). Output as ok_belly_wrap_deltas,
    // for his penis part.
    let Some(s)=sess_ref(s) else{return -1;};
    if at.is_null()||out_idx.is_null()||out_d.is_null() {return -1;}
    let p=[*at,*at.add(1),*at.add(2)];let n=[*at.add(3),*at.add(4),*at.add(5)];let a=[*at.add(6),*at.add(7),*at.add(8)];
    let moves=crate::belly_bulge::clip_deltas(s,p,n,a,*at.add(9));
    for (i,(j,d)) in moves.iter().take(max as usize).enumerate(){*out_idx.add(i)=*j;for k in 0..6{*out_d.add(i*6+k)=d[k];}}
    moves.len() as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_aim_penis(s:*mut OkSession,dir:*const f32,out_degrees:*mut f32)->i32 {
    // His penis root turned so his penis points along dir (belly_bulge::aim_penis), his skeleton space, Unity.
    // 0 ok (out: degrees turned now), 1 no penis / root.
    let Some(s)=sess_ref(s) else{return -1;};
    if dir.is_null() {return -1;}
    let d=[*dir,*dir.add(1),*dir.add(2)];if !d.iter().all(|v|v.is_finite()) {return -1;}
    let Some(d)=crate::belly_bulge::aim_penis(s,d) else{return 1;};
    if !out_degrees.is_null(){*out_degrees=d;}0
}
#[no_mangle]
pub unsafe extern "C" fn ok_skin_check(s:*mut OkSession,at:*const f32,count:u32,out:*mut f32)->i32 {
    // For count points (her skeleton space, Unity, 3 each): how far out of her skin near her entrance (metres, below 0
    // inside; 1e9 with no skin near), the way out of her there (3, unit) and the nearest skin's distance from her entrance
    // at rest (belly_bulge::skin_check): out[count*5]. 0 ok.
    let Some(s)=sess_ref(s) else{return -1;};
    if at.is_null()||out.is_null() {return -1;}
    let pts:Vec<[f32;3]>=(0..count as usize).map(|i|[*at.add(i*3),*at.add(i*3+1),*at.add(i*3+2)]).collect();
    for (i,r) in crate::belly_bulge::skin_check(s,&pts).into_iter().enumerate(){
        let (d,n,rest)=r.unwrap_or((1e9,[0.;3],0.));
        let o=out.add(i*5);*o=d;*o.add(1)=n[0];*o.add(2)=n[1];*o.add(3)=n[2];*o.add(4)=rest;}
    0
}
#[no_mangle]
pub unsafe extern "C" fn ok_face_tear_path(s:*mut OkSession,from:*const f32,down:*const f32,step:f32,lift:f32,count:u32,out:*mut f32)->i32 {
    // Her tear's way down her face as she is posed now (face_shapes::tear_path; her skeleton space, Unity metres):
    // up to count points, each its position and her skin's normal there (out[count*6]). The number of points, -1 on error.
    let Some(s)=sess_ref(s) else{return -1;};
    if from.is_null()||down.is_null()||out.is_null()||!step.is_finite()||!lift.is_finite()||step<=0. {return -1;}
    let (f,d)=([*from,*from.add(1),*from.add(2)],[*down,*down.add(1),*down.add(2)]);
    if !f.iter().chain(d.iter()).all(|v|v.is_finite()) {return -1;}
    let path=crate::face_shapes::tear_path(s,f,d,step,lift,count as usize);
    for (i,(p,n)) in path.iter().enumerate(){let o=out.add(i*6);for c in 0..3{*o.add(c)=p[c];*o.add(3+c)=n[c];}}
    path.len() as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_set_penis_size(s:*mut OkSession,length:f32,scale:f32)->i32 {
    // His penis length (times along his dan bones) and size (his penis root scale) from the next frame on; 1 and 1 as
    // made (belly_bulge::apply_penis_size).
    let Some(s)=sess_ref(s) else{return -1;};
    if !length.is_finite()||!scale.is_finite()||length<=0.||scale<=0. {return -1;}
    s.penis_size.length=length;s.penis_size.scale=scale;0
}
#[no_mangle]
pub unsafe extern "C" fn ok_hang_hair(s:*mut OkSession,on:i32)->i32 {
    // Her hair chains hang under their weight (on 1) or keep the card's own parameters (0): dbone hang_hair. Returns the
    // chains changed now (a part whose dynamics are rebuilt later starts from the card's own; call it again then).
    let Some(s)=sess_ref(s) else{return -1;};
    s.parts.iter_mut().filter_map(|p|p.runtime_accessory.as_mut()).filter_map(|r|r.dynamic_state_mut()).map(|d|d.hang_hair(on!=0) as i32).sum()
}
#[no_mangle]
pub unsafe extern "C" fn ok_set_head_look(s:*mut OkSession,x:f32,y:f32,z:f32,mode:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    if mode==0 {s.head_look.reset();return 0;}
    if ![x,y,z].iter().all(|v|v.is_finite()) || !s.body_skel.as_ref().is_some_and(|sk|sk.tfs.values().any(|t|t.name=="cf_j_head")) {return -1;}
    s.head_look.set_target([x,y,z],mode==2);0
}
/// Studio FK: `names` is `count` NUL-terminated bone names back to back, `euler` 3 floats each (Unity local Euler
/// degrees). count 0 clears FK. Applied from the next pose frame on.
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_fk(s:*mut OkSession,names:*const c_char,euler:*const f32,count:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    if count<0 || count>0 && (names.is_null()||euler.is_null()) {return -1;}
    let mut fk=Vec::with_capacity(count as usize);
    let mut p=names;
    for i in 0..count as usize {
        let name=std::ffi::CStr::from_ptr(p);
        let e=std::slice::from_raw_parts(euler.add(i*3),3);
        if !e.iter().all(|v|v.is_finite()) {return -1;}
        fk.push((name.to_string_lossy().into_owned(),[e[0],e[1],e[2]]));
        p=p.add(name.to_bytes().len()+1);
    }
    s.user_fk=fk;0
}
/// KKPE / Timeline bone local position (Unity metres) and scale overrides.
/// `flags[i]` bit 1 = apply `pos[i*3..+3]`, bit 2 = apply `scale[i*3..+3]`. `count == 0` clears overrides.
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_bone_pos_scale(
    s: *mut OkSession,
    names: *const c_char,
    pos: *const f32,
    scale: *const f32,
    flags: *const u8,
    count: i32,
) -> i32 {
    let Some(s) = sess_ref(s) else { return -1; };
    if count < 0 || (count > 0 && (names.is_null() || flags.is_null())) {
        return -1;
    }
    let mut entries = Vec::with_capacity(count as usize);
    let mut p = names;
    for i in 0..count as usize {
        let name = std::ffi::CStr::from_ptr(p);
        let fl = *flags.add(i);
        let pos_opt = if (fl & 1) != 0 {
            if pos.is_null() { return -1; }
            let pv = std::slice::from_raw_parts(pos.add(i * 3), 3);
            if !pv.iter().all(|v| v.is_finite()) { return -1; }
            Some([pv[0], pv[1], pv[2]])
        } else {
            None
        };
        let scale_opt = if (fl & 2) != 0 {
            if scale.is_null() { return -1; }
            let sv = std::slice::from_raw_parts(scale.add(i * 3), 3);
            if !sv.iter().all(|v| v.is_finite()) { return -1; }
            Some([sv[0], sv[1], sv[2]])
        } else {
            None
        };
        if pos_opt.is_some() || scale_opt.is_some() {
            entries.push((name.to_string_lossy().into_owned(), pos_opt, scale_opt));
        }
        p = p.add(name.to_bytes().len() + 1);
    }
    s.user_bone_pos_scale = entries;
    s.user_bone_ps_ids = Default::default();
    0
}
/// Resolve all `SessionPart` indices belonging to a Unity `SkinnedMeshRenderer` name or hierarchy path
/// (e.g. `"cf_O_face"`, `"o_body_a"`, or `"BodyTop/.../ca_slot05/.../renderer"`).
/// Returns total matching part count (writes up to `cap` indices into `out_parts`), or -1 on invalid args.
#[no_mangle]
pub unsafe extern "C" fn ok_session_renderer_parts(
    s: *const OkSession,
    renderer: *const c_char,
    out_parts: *mut i32,
    cap: i32,
) -> i32 {
    if s.is_null() || renderer.is_null() || cap < 0 || (cap > 0 && out_parts.is_null()) {
        return -1;
    }
    let s = &*s;
    let query = std::ffi::CStr::from_ptr(renderer).to_string_lossy();
    let q = query.trim();
    if q.is_empty() {
        return 0;
    }
    let leaf = q.rsplit('/').next().unwrap_or(q);
    let slot_filter: Option<usize> = q.split('/').find_map(|seg| {
        seg.strip_prefix("ca_slot")
            .and_then(|num| num.parse::<usize>().ok())
    });
    let mut written = 0i32;
    let mut total = 0i32;
    for (idx, part) in s.parts.iter().enumerate() {
        if let Some(want_slot) = slot_filter {
            let matches_slot = part.source_property.as_deref().is_some_and(|prop| {
                prop.rsplit('.').next().and_then(|s| s.strip_prefix("accessory")).and_then(|n| n.parse::<usize>().ok()) == Some(want_slot)
            });
            if !matches_slot {
                continue;
            }
        }
        let base_part_name = part.name.rsplit_once("_s").and_then(|(b, suf)| suf.chars().all(|c| c.is_ascii_digit()).then_some(b)).unwrap_or(part.name.as_str());
        let name_hit = part.source_renderer_names.iter().any(|rn| {
            rn.eq_ignore_ascii_case(q) || rn.eq_ignore_ascii_case(leaf)
        }) || part.name.eq_ignore_ascii_case(leaf)
            || base_part_name.eq_ignore_ascii_case(leaf);
        if name_hit {
            if written < cap {
                *out_parts.add(written as usize) = idx as i32;
                written += 1;
            }
            total += 1;
        }
    }
    total
}
/// Studio IK: builds the solver from the shared resources root (once per session). 0 ok, 1 error (message in `err`).
/// Replaces her hair with a HairDeck result: `cards` is a `cards_seed<s>.json` (its `chains_seed<s>.json` beside it
/// gives the hair bones), `opts` a JSON object of `portable::hairdeck::HairDeckOpts` (empty: the defaults). Writes the
/// report JSON (or the error) to `out`; 0 on success. The caller rebuilds her meshes (LoadSession).
#[no_mangle]
pub unsafe extern "C" fn ok_session_apply_hairdeck(s:*mut OkSession,cards:*const c_char,opts:*const c_char,out:*mut c_char,cap:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    let cards=cstr_opt(cards).unwrap_or_default();
    let opts=cstr_opt(opts).filter(|o|!o.trim().is_empty()).unwrap_or_else(||"{}".into());
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
        let o:crate::portable::hairdeck::HairDeckOpts=serde_json::from_str(&opts).map_err(|e|format!("hairdeck opts: {e}"))?;
        crate::portable::hairdeck::apply_files(s,std::path::Path::new(&cards),&o)
    })).unwrap_or_else(|_|Err("HairDeck hair panicked".into()));
    match result { Ok(r)=>{write_err(out,cap,&r.to_string());0}, Err(e)=>{write_err(out,cap,&e);1} }
}
/// Puts the HairDeck hair her card keeps (`okHk`) on the session, as `ok_session_apply_hairdeck` does a file's: 0 put
/// on (report JSON in `out`, `"already":true` when it was), 2 the card keeps none, 1 error. The caller rebuilds her
/// meshes. Called where the display puts the reader's own HairDeck hair on (AKKPreviewActor::ApplyHairDeckToSession).
#[no_mangle]
pub unsafe extern "C" fn ok_session_apply_card_hairdeck(s:*mut OkSession,out:*mut c_char,cap:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    let Some(card)=s.card_path.clone() else{return 2;};
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
        let bytes=crate::card::card_file_bytes(&card).map_err(|e|format!("{}: {e}",card.display()))?;
        crate::portable::hairdeck::apply_card(s,&card,&bytes[..])
    })).unwrap_or_else(|_|Err("HairDeck hair panicked".into()));
    match result { Ok(Some(r))=>{write_err(out,cap,&r.to_string());0}, Ok(None)=>2, Err(e)=>{write_err(out,cap,&e);1} }
}
/// Session part indices of accessories that are not her hair (`portable::hairdeck::non_hair_accessory_parts`), up to
/// `cap` written to `out`; the count, or -1 without a session.
#[no_mangle]
pub unsafe extern "C" fn ok_session_non_hair_accessories(s:*mut OkSession,out:*mut i32,cap:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    let v=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||crate::portable::hairdeck::non_hair_accessory_parts(s))).unwrap_or_default();
    if !out.is_null(){for (k,i) in v.iter().take(cap.max(0) as usize).enumerate(){*out.add(k)=*i as i32;}}
    v.len() as i32
}
/// Keeps HairDeck hair in a card (`okHk`, `portable::hairdeck::with_hair`): `card` with the hair of `cards` (a
/// `cards_seed<s>.json`, chains beside it; empty: the card's own hair back) and `opts` (HairDeckOpts JSON, empty: the
/// defaults), written to `out` (may be `card`). 0 and a one-line summary in `msg`, or 1 and the error.
#[no_mangle]
pub unsafe extern "C" fn ok_card_hairdeck(card:*const c_char,cards:*const c_char,opts:*const c_char,out:*const c_char,msg:*mut c_char,cap:i32)->i32 {
    let result=std::panic::catch_unwind(||{
        let (Some(card),Some(out))=(cstr_opt(card),cstr_opt(out)) else{return Err("HairDeck card: path missing".to_string());};
        let cards=cstr_opt(cards).filter(|c|!c.trim().is_empty());
        let opts=cstr_opt(opts).filter(|o|!o.trim().is_empty()).unwrap_or_else(||"{}".into());
        let o:crate::portable::hairdeck::HairDeckOpts=serde_json::from_str(&opts).map_err(|e|format!("hairdeck opts: {e}"))?;
        crate::portable::hairdeck::put_into_card(std::path::Path::new(&card),cards.as_deref().map(std::path::Path::new),&o,std::path::Path::new(&out))
    }).unwrap_or_else(|_|Err("HairDeck card: panic".into()));
    match result{Ok(s)=>{write_err(msg,cap,&s);0},Err(e)=>{write_err(msg,cap,&e);1}}
}
#[no_mangle]
pub unsafe extern "C" fn ok_session_prepare_studio_ik(s:*mut OkSession,root:*const c_char,err:*mut c_char,cap:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    let root=cstr_opt(root).unwrap_or_default();
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||s.prepare_studio_ik(std::path::Path::new(&root)))).unwrap_or_else(|_|Err("IK setup panicked".into()));
    match result { Ok(())=>0, Err(e)=>{write_err(err,cap,&e);1} }
}
/// Studio IK targets: `count` effector indexes (0..8) with 3 floats each (skeleton space, Unity metres); 0 clears.
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_studio_ik(s:*mut OkSession,effectors:*const i32,positions:*const f32,count:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    if count<0 || count>0 && (effectors.is_null()||positions.is_null()) {return -1;}
    let mut targets=Vec::with_capacity(count as usize);
    for i in 0..count as usize {
        let e=*effectors.add(i);
        let p=std::slice::from_raw_parts(positions.add(i*3),3);
        if !(0..crate::session::STUDIO_IK_TARGETS as i32).contains(&e) || !p.iter().all(|v|v.is_finite()) {return -1;}
        targets.push((e as usize,[p[0],p[1],p[2]]));
    }
    s.studio_ik=targets;s.studio_ik_rotations.clear();s.studio_ik_weights.clear();0
}
/// Full Studio IK targets. Rotations are Unity skeleton-space quaternions; disabled targets retain position-only semantics.
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_studio_ik_pose(
    s: *mut OkSession,
    effectors: *const i32,
    positions: *const f32,
    rotations: *const f32,
    enabled: *const u8,
    count: i32,
) -> i32 {
    let Some(s) = sess_ref(s) else {
        return -1;
    };
    if !(0..=crate::session::STUDIO_IK_TARGETS as i32).contains(&count)
        || count > 0
            && (effectors.is_null()
                || positions.is_null()
                || rotations.is_null()
                || enabled.is_null())
    {
        return -1;
    }
    let mut targets = Vec::new();
    let mut angles = Vec::new();
    for i in 0..count as usize {
        let e = *effectors.add(i);
        let p = std::slice::from_raw_parts(positions.add(i * 3), 3);
        let q = std::slice::from_raw_parts(rotations.add(i * 4), 4);
        if !(0..crate::session::STUDIO_IK_TARGETS as i32).contains(&e)
            || !p.iter().all(|v| v.is_finite())
        {
            return -1;
        }
        targets.push((e as usize, [p[0], p[1], p[2]]));
        if *enabled.add(i) != 0 {
            let n = q.iter().map(|v| v * v).sum::<f32>();
            if !(5..=8).contains(&e)
                || !q.iter().all(|v| v.is_finite())
                || !n.is_finite()
                || n < 1e-12
            {
                return -1;
            }
            angles.push((e as usize, crate::finalik::qnorm([q[0], q[1], q[2], q[3]])));
        }
    }
    s.studio_ik = targets;
    s.studio_ik_rotations = angles;
    s.studio_ik_weights.clear();
    0
}
/// Studio IK weights 0..1, one per target of the last set_studio_ik(_pose) call, in its order; 0 count: all 1.
/// Twice the targets: the second half are the hand / foot rotation weights (otherwise rotation follows position).
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_studio_ik_weights(s: *mut OkSession, weights: *const f32, count: i32) -> i32 {
    let Some(s) = sess_ref(s) else { return -1; };
    if count < 0 || count > 0 && weights.is_null() { return -1; }
    let w = if count > 0 { std::slice::from_raw_parts(weights, count as usize) } else { &[] };
    if !w.iter().all(|v| v.is_finite()) { return -1; }
    s.studio_ik_weights = w.to_vec();
    0
}
/// Whether a Studio IK hand target drags the body along (FinalIK FBBIK arm chain pull): pull >= 0 sets both arms (0:
/// the arm alone reaches, the body stays where the pose and its mover put it; 1: the prefab's usual pull), < 0 puts the
/// authored values back. A hand pinned while the H scene moves his body for the thrust: with the arms pulling, the
/// hand and the alignment fought over his hips and the pair shook by tens of centimetres a frame (2026-11-12).
/// -1 when the session has no Studio IK yet.
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_studio_ik_arm_pull(s: *mut OkSession, pull: f32) -> i32 {
    let Some(s) = sess_ref(s) else { return -1; };
    let Some(solver) = s.studio_ik_solver.as_mut() else { return -1; };
    if solver.chains.len() < 3 { return -1; }
    let saved = *s.studio_ik_arm_pull_saved.get_or_insert([solver.chains[1].pull, solver.chains[2].pull, solver.pull_body_vertical, solver.pull_body_horizontal]);
    // The hands' body pull (FBBIK pullBodyVertical / Horizontal) goes with it: a hand target out of the arm's reach dragged
    // his body up and down 35 cm with the chain pull at 0 (his hands on her face, 2026-11-14), so it is scaled the same way.
    if pull.is_finite() && pull >= 0. {
        solver.chains[1].pull = pull.min(1.);
        solver.chains[2].pull = pull.min(1.);
        solver.pull_body_vertical = saved[2] * pull.min(1.);
        solver.pull_body_horizontal = saved[3] * pull.min(1.);
    } else {
        solver.chains[1].pull = saved[0];
        solver.chains[2].pull = saved[1];
        solver.pull_body_vertical = saved[2];
        solver.pull_body_horizontal = saved[3];
    }
    0
}
/// A Studio character's joint correction: ExpressionBone runs every frame with these categories, bit i =
/// ExpressionCategory i (0..9; 0x3ff all), whatever the clip or source (Studio gives every character the component).
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_expression_mask(s: *mut OkSession, mask: u32) -> i32 {
    let Some(s) = sess_ref(s) else { return -1; };
    if mask > crate::pose::EXPRESSION_ALL as u32 { return -1; }
    s.expression_mask = Some(mask as u16);
    0
}
/// EyeLookCalc.LoadAngle for a source NO_LOOK pattern; validate before publishing runtime state.
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_studio_fixed_eyes(
    s: *mut OkSession, values: *const f32, count: i32, pattern: i32, out_rates: *mut f32,
) -> i32 {
    if values.is_null() || out_rates.is_null() || count != 12 || pattern < 0 { return -1; }
    let input = std::slice::from_raw_parts(values, 12);
    if input.iter().any(|v| !v.is_finite()) { return -1; }
    let Some(session) = sess_ref(s) else { return -1; };
    let Some(config) = session.eye_look_config.as_ref() else { return -1; };
    if !config.patterns.get(pattern as usize).is_some_and(|p| p.kind == 0) { return -1; }
    let Some(basis) = crate::eye_look::Basis::from_session(session, config) else { return -1; };
    let Some(mut runtime) = crate::eye_look::Runtime::from_session(session, config) else { return -1; };
    for i in 0..2 {
        let q: [f32;4] = input[i*4..i*4+4].try_into().unwrap();
        let n = q.iter().map(|v|v*v).sum::<f32>();
        if !n.is_finite() || n < 1e-12 { return -1; }
        runtime.fixed[i] = crate::finalik::qnorm(q);
        runtime.angles[i] = [input[8+i],input[10+i]];
    }
    if !runtime.step(config,&basis,[0.;3],pattern as usize,1.,true,None) { return -1; }
    session.eye_look_runtime = Some(runtime);
    let Some(rates) = session.step_eye_look([0.;3],pattern as usize,1.,true) else { return -1; };
    std::ptr::copy_nonoverlapping(rates.as_ptr(),out_rates,3);
    set_eye_gaze(s,rates[0],rates[1],rates[2])
}

/// Saved NeckLookControllerVer2 FIX locals (native aBones order), count 0 clears; validates before mutation.
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_studio_fixed_neck(
    s: *mut OkSession,
    rotations: *const f32,
    count: i32,
) -> i32 {
    let Some(s) = sess_ref(s) else {
        return -1;
    };
    if count == 0 {
        s.head_look.fixed = None;
        return 0;
    }
    if count != 2 || rotations.is_null() {
        return -1;
    }
    let mut result = [[0.; 4]; 2];
    for (i, q) in result.iter_mut().enumerate() {
        q.copy_from_slice(std::slice::from_raw_parts(rotations.add(i * 4), 4));
        let n = q.iter().map(|v| v * v).sum::<f32>();
        if !q.iter().all(|v| v.is_finite()) || !n.is_finite() || n < 1e-12 {
            return -1;
        }
        *q = crate::finalik::qnorm(*q);
    }
    s.head_look.fixed = Some(result);
    0
}

/// Skeleton-space position (Unity metres) of an IK effector's bone in the current pose; -1 before prepare.
#[no_mangle]
pub unsafe extern "C" fn ok_session_ik_effector_position(s:*mut OkSession,effector:i32,out:*mut f32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    if out.is_null()||effector<0 {return -1;}
    let Some(p)=s.ik_effector_position(effector as usize) else{return -1;};
    std::ptr::copy_nonoverlapping(p.as_ptr(),out,3);0
}
/// Local rotation (Unity Euler degrees) of a body bone in the current pose; -1 when there is no such bone.
#[no_mangle]
pub unsafe extern "C" fn ok_session_bone_euler(s:*mut OkSession,name:*const c_char,out:*mut f32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    if name.is_null()||out.is_null() {return -1;}
    let Some(e)=s.body_bone_euler(&std::ffi::CStr::from_ptr(name).to_string_lossy()) else{return -1;};
    std::ptr::copy_nonoverlapping(e.as_ptr(),out,3);0
}
/// Her clothes changed on the same model (wardrobe.rs): as she opens, her worn parts to the end of her parts.
#[no_mangle]
pub unsafe extern "C" fn ok_session_wardrobe_prepare(s:*mut OkSession)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};s.wardrobe_prepare();s.wardrobe_first() as i32
}
/// A session opened in another outfit or garment state, cut down to what it puts on her.
#[no_mangle]
pub unsafe extern "C" fn ok_session_wardrobe_strip(s:*mut OkSession)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};s.wardrobe_strip();s.parts.len() as i32
}
/// Which of her parts these garment states show (1 each; `out` holds `cap`). Returns her part count.
#[no_mangle]
pub unsafe extern "C" fn ok_session_clothes_parts_shown(s:*mut OkSession,states:*const u8,out:*mut u8,cap:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};if states.is_null()||out.is_null(){return -1;}
    let values:[u8;9]=std::slice::from_raw_parts(states,9).try_into().unwrap();
    for(index,part)in s.parts.iter().enumerate().take(cap.max(0) as usize){*out.add(index)=crate::unity::state_nodes_shown(&part.runtime_textures,&values) as u8;}
    s.parts.len() as i32
}
/// `ok_session_wardrobe_body_mask` from her body's own mask (its top-state-0 mask), no session: thread-safe, so the
/// three states can be made ahead off the game thread (the result is kept by content, png_transform_cache).
#[no_mangle]
pub unsafe extern "C" fn ok_body_mask_for_top_state(mask:*const u8,len:i32,top_state:i32,out:*mut u8,cap:i32)->i32 {
    if mask.is_null()||len<=0{return -1;}
    let mask=std::slice::from_raw_parts(mask,len as usize);
    let Some(png)=crate::clothes_texture::body_mask_for_alpha_state(mask,crate::clothes_texture::clothes_alpha_state(top_state.clamp(0,3) as u8)) else{return 0;};
    if !out.is_null()&&cap as usize>=png.len(){std::ptr::copy_nonoverlapping(png.as_ptr(),out,png.len());}
    png.len() as i32
}
/// The mask her body takes with her top in this state (`ChaControl.ChangeAlphaMask`); its length, 0 when none, -1 when
/// `out` is too small for it.
#[no_mangle]
pub unsafe extern "C" fn ok_session_wardrobe_body_mask(s:*mut OkSession,top_state:i32,out:*mut u8,cap:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    let Some(mask)=s.wardrobe_mask_for(top_state as u8) else{return 0;};
    if !out.is_null()&&cap as usize>=mask.len(){std::ptr::copy_nonoverlapping(mask.as_ptr(),out,mask.len());}
    mask.len() as i32
}
/// The parts the display hides (`count` bytes, nonzero hidden; missing ones shown): not solved or skinned while hidden.
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_parts_hidden(s:*mut OkSession,mask:*const u8,count:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    let mask=if mask.is_null()||count<=0{&[][..]}else{std::slice::from_raw_parts(mask,count as usize)};
    s.set_parts_hidden(mask);0
}
#[no_mangle]
pub unsafe extern "C" fn ok_session_wardrobe_first(s:*mut OkSession)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};s.wardrobe_first() as i32
}
/// She wears the donor's parts and the donor holds what she took off. On an error neither changed.
#[no_mangle]
pub unsafe extern "C" fn ok_session_wardrobe_swap(live:*mut OkSession,donor:*mut OkSession,err:*mut c_char,cap:i32)->i32 {
    let (Some(live),Some(donor))=(sess_ref(live),sess_ref(donor)) else{write_err(err,cap,"wardrobe: no session");return -1;};
    match live.wardrobe_swap(donor) {Ok(())=>0,Err(e)=>{write_err(err,cap,&e);-1}}
}
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_physx_secondary(s:*mut OkSession,enabled:i32)->i32 {
    // PhysX secondary dynamics for this character (gallery menu, one-to-one, paired playback; off for crowd and street).
    let Some(s)=sess_ref(s) else{return -1;};
    s.physx_secondary=enabled!=0;0
}
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_external_animation(s:*mut OkSession,external:i32)->i32 {
    // 1: an Unreal animation drives this body, 0: the session samples its game animation, -1: follow OK_UE_ANIM.
    let Some(s)=sess_ref(s) else{return -1;};
    s.external_animation=if external<0 {None}else{Some(external!=0)};0
}
#[no_mangle]
pub unsafe extern "C" fn ok_static_interaction_frame(s:*mut OkSession,dt:f32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    if !dt.is_finite()||dt<0. {return -1;}
    s.refresh_static_interaction(dt);0
}

// Body reactions use shared authored data and per-session state. Preparation
// is explicit and transactional; the frame path performs no file IO.
#[no_mangle]
pub unsafe extern "C" fn ok_body_reaction_prepare(s:*mut OkSession,root:*const c_char,json:*const u8,len:i32,err:*mut c_char,cap:i32)->i32 {
    ok_body_reaction_prepare_mode(s,root,json,len,err,cap,0)
}
/// Sessions whose body reaction was prepared ahead (ok_body_reaction_prepare_ahead) and not yet asked for since.
static BODY_REACTION_AHEAD: std::sync::Mutex<Vec<usize>> = std::sync::Mutex::new(Vec::new());
/// ok_body_reaction_prepare made ahead by the thread that opened the session (89 ms in the frame a one-on-one came up,
/// 2026-11-12); the next ok_body_reaction_prepare of that session takes it as it is, once.
#[no_mangle]
pub unsafe extern "C" fn ok_body_reaction_prepare_ahead(s:*mut OkSession,root:*const c_char,json:*const u8,len:i32,err:*mut c_char,cap:i32)->i32 {
    ok_body_reaction_prepare_mode(s,root,json,len,err,cap,1)
}
unsafe fn ok_body_reaction_prepare_mode(s:*mut OkSession,root:*const c_char,json:*const u8,len:i32,err:*mut c_char,cap:i32,ahead:i32)->i32 {
    let key=s as usize;
    {let mut list=BODY_REACTION_AHEAD.lock().unwrap_or_else(|e|e.into_inner());
     if let Some(i)=list.iter().position(|k|*k==key){list.swap_remove(i);
        if ahead==0&&sess_ref(s).is_some_and(|s|s.body_interaction.is_some()){return 0;}}}
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
        let s=sess_ref(s).ok_or("missing session")?;
        let root=cstr_opt(root).ok_or("missing shared resource root")?;
        if json.is_null()||len<=0||len>1024*1024{return Err("invalid reaction definition buffer".to_string());}
        let value=serde_json::from_slice::<unity_asset_core::UnityValue>(std::slice::from_raw_parts(json,len as usize)).map_err(|e|e.to_string())?;
        let definition=crate::hit_reaction::Definition::parse(&value)?;
        let solver=crate::h_playback::body_reaction_solver(s,std::path::Path::new(&root))?;
        s.body_interaction=Some(crate::hit_reaction::Interaction{reaction:crate::hit_reaction::Runtime::new(definition),weight:1.,release_mask:0,solver});
        Ok(())
    })).unwrap_or_else(|_|Err("body reaction preparation failed".into()));
    match result{Ok(())=>{if ahead!=0{BODY_REACTION_AHEAD.lock().unwrap_or_else(|e|e.into_inner()).push(key);}0},Err(e)=>{write_err(err,cap,&e);-1}}
}
#[no_mangle]
pub unsafe extern "C" fn ok_body_reaction_hit(s:*mut OkSession,id:i32,forces:*const f32,count:i32,weight:f32)->i32 {
    if forces.is_null()||count<=0||count>32||!weight.is_finite()||!(0.0..=1.0).contains(&weight){return -1;}
    let Some(interaction)=sess_ref(s).and_then(|s|s.body_interaction.as_mut())else{return -1;};
    let forces=std::slice::from_raw_parts(forces.cast::<[f32;3]>(),count as usize);
    if !interaction.reaction.hit(id,forces){return -1;}
    interaction.weight=weight;0
}
#[no_mangle]
pub unsafe extern "C" fn ok_body_reaction_clear(s:*mut OkSession)->i32 {
    let Some(s)=sess_ref(s)else{return -1;};
    if let Some(i)=&mut s.body_interaction{i.reaction.clear();i.release_mask=0;}
    0
}
#[no_mangle]
pub unsafe extern "C" fn ok_body_reaction_hit_with_release(s:*mut OkSession,id:i32,forces:*const f32,count:i32,weight:f32,release_mask:u8)->i32{
    if forces.is_null()||count<=0||count>32||release_mask>15||!weight.is_finite()||!(0.0..=1.0).contains(&weight){return -1;}
    let Some(session)=sess_ref(s)else{return -1;};
    let source=std::slice::from_raw_parts(forces.cast::<[f32;3]>(),count as usize);
    let Some(i)=session.body_interaction.as_mut()else{return -1;};
    if !i.reaction.hit(id,source){return -1;}
    i.weight=weight;i.release_mask=release_mask;0
}
#[no_mangle]
pub unsafe extern "C" fn ok_body_reaction_is_playing(s:*mut OkSession)->i32 {
    sess_ref(s).is_some_and(|s|s.body_interaction.as_ref().is_some_and(|i|i.reaction.is_playing())) as i32
}

// Additive APIs: existing function tables and portable snapshot layouts remain
// unchanged. Query with null/zero, then copy into caller-owned storage.
pub(crate) unsafe fn copy_resource(bytes: &[u8], out: *mut u8, cap: i32) -> i32 {
    if bytes.len()>i32::MAX as usize || cap<0 {return -1;}
    if out.is_null() && cap==0 {return bytes.len() as i32;}
    if out.is_null() || (cap as usize)<bytes.len() {return -1;}
    ptr::copy_nonoverlapping(bytes.as_ptr(),out,bytes.len());bytes.len() as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_session_animation_snapshot(s:*mut OkSession,out:*mut u8,cap:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    match s.to_animation_bytes() {Ok(bytes)=>copy_resource(&bytes,out,cap),Err(_)=>-1}
}
/// Full appearance clone for an in-process stage. Animation-only snapshots omit
/// textures; using one here would silently lose native material inputs.
#[no_mangle]
pub unsafe extern "C" fn ok_session_clone_interaction(source:*const OkSession)->*mut OkSession {
    let Some(source)=source.as_ref() else{return ptr::null_mut();};
    match source.to_preview_bytes().and_then(|bytes|OkSession::from_preview_bytes(&bytes)) {
        Ok(session)=>Box::into_raw(Box::new(session)),Err(_)=>ptr::null_mut()
    }
}
#[no_mangle]
pub unsafe extern "C" fn ok_session_open_animation_snapshot(bytes:*const u8,len:i32)->*mut OkSession {
    if bytes.is_null() || len<=0 || len as u64>crate::portable::MAX_BYTES {return ptr::null_mut();}
    match OkSession::from_animation_bytes(std::slice::from_raw_parts(bytes,len as usize)) {
        Ok(s)=>Box::into_raw(Box::new(s)),Err(_)=>ptr::null_mut()
    }
}
#[no_mangle]
pub unsafe extern "C" fn ok_session_export_shared_clip(s:*mut OkSession,key:*const c_char,out:*mut u8,cap:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};let Some(key)=cstr_opt(key) else{return -1;};
    match crate::anim::export_shared_clip(&s.game_root,&key) {Ok(bytes)=>copy_resource(&bytes,out,cap),Err(_)=>-1}
}
#[no_mangle]
pub unsafe extern "C" fn ok_export_shared_clip(root:*const c_char,key:*const c_char,out:*mut u8,cap:i32)->i32 {
    let (Some(root),Some(key))=(cstr_opt(root),cstr_opt(key)) else{return -1;};
    match crate::anim::export_shared_clip(std::path::Path::new(&root),&key) {Ok(bytes)=>copy_resource(&bytes,out,cap),Err(_)=>-1}
}
#[no_mangle]
pub unsafe extern "C" fn ok_shared_clip_duration(bytes:*const u8,len:i32)->f32 {
    if bytes.is_null() || len<=0 || len>128*1024*1024 {return 0.;}
    let Ok((root,key))=crate::anim::install_shared_clip(std::slice::from_raw_parts(bytes,len as usize)) else{return 0.;};
    crate::anim::clip_duration(&root,&key)
}
#[no_mangle]
pub extern "C" fn ok_begin_animation_preparation(){crate::anim::begin_animation_preparation();}
#[no_mangle]
pub extern "C" fn ok_end_animation_preparation(){crate::anim::end_animation_preparation();}
#[no_mangle]
pub unsafe extern "C" fn ok_session_install_shared_clip(s:*mut OkSession,bytes:*const u8,len:i32)->i32 {
    let Some(s)=sess_ref(s) else{return 1;};if bytes.is_null() || len<=0 || len>128*1024*1024 {return 1;}
    let Ok((root,key))=crate::anim::install_shared_clip(std::slice::from_raw_parts(bytes,len as usize)) else{return 1;};
    s.game_root=root;s.anim_clip=key;s.anim_parameters.clear();s.anim_scene_mode=0;s.anim_time=0.;
    // A shared-curve selection has the same lifetime as a native clip switch:
    // keep the character's live private rig and particles across actions.
    s.reset_anim_clock();s.pv_mask=15;0
}

/// Offline bank/source initialization starts fresh private accessory particles.
/// Live clip selection keeps its existing continuous state through the API above.
#[no_mangle]
pub unsafe extern "C" fn ok_session_prepare_shared_clip(s:*mut OkSession,bytes:*const u8,len:i32)->i32 {
    let status=ok_session_install_shared_clip(s,bytes,len);if status!=0 {return status;}
    let Some(session)=sess_ref(s) else{return 1;};session.reset_dynamic_accessories();0
}

#[repr(C)]
pub struct OkSkinPaletteView {
    pub positions:*const f32,
    pub normals:*const f32,
    pub tangents:*const f32,
    pub weights:*const f32,
    pub bone_idx:*const u16,
    pub n_verts:i32,
}

#[no_mangle]
pub unsafe extern "C" fn ok_part_skin_palette(s:*mut OkSession,index:i32,out:*mut OkSkinPaletteView,matrices:*mut f32,capacity:i32)->i32 {
    if index<0||capacity<0{return -1;}
    let Some(s)=sess_ref(s) else{return -1;};
    let Some(part)=s.parts.get(index as usize) else{return -1;};
    let (positions,normals,tangents,weights,bone_idx,palette)=if let Some(runtime)=&part.runtime_accessory {
        let body=runtime.skin_body(s.body_skel.as_ref(),s.clothes_dynamic_runtime.as_ref().map(|(_,state)|&state.skel));
        let Some((mesh,palette))=runtime.export_skin_palette(body,s.head_full_posed.as_ref().or(s.head_skel.as_ref())) else{return -1;};
        (&mesh.rest_positions,&mesh.rest_normals,&mesh.tangents,&mesh.weights,&mesh.bone_idx,palette)
    }else{
        let skel=match part.skel_kind {1=>s.body_skel.as_ref(),2=>s.head_skel.as_ref(),3=>s.head_full_posed.as_ref(),_=>None};
        let Some(skel)=skel else{return -1;};
        let count=if part.bind_poses.is_empty(){skel.worlds.len().min(skel.rest.len())}else{part.bind_poses.len().min(skel.worlds.len())};
        let binds=if part.bind_poses.len()>=count{part.bind_poses[..count].to_vec()}else{crate::pose::binds_from_rest(&skel.rest[..count])};
        let mut extra=if part.skel_kind==2||part.skel_kind==3{crate::head_onto_body(s.body_skel.as_ref(),Some(skel))}else{crate::pose::ident()};
        if let Some(name)=part.parent_bone.as_deref(){let Some(parent)=crate::bone_world(s.body_skel.as_ref(),s.head_skel.as_ref(),name) else{return -1;};extra=crate::pose::mat_mul_pub(&parent,&extra);}
        let mut palette:Vec<_>=skel.worlds[..count].iter().zip(&binds).map(|(world,bind)|crate::pose::mat_mul_pub(&extra,&crate::pose::mat_mul_pub(world,bind))).collect();
        if part.weights.iter().any(|w|w.iter().sum::<f32>()<=1e-5){palette.push(extra);}
        (&part.rest_positions,&part.rest_normals,&part.rest_tangents,&part.weights,&part.bone_idx,palette)
    };
    let n=positions.len();
    if n==0||n>i32::MAX as usize||palette.is_empty()||palette.len()>i32::MAX as usize||weights.len()!=n||bone_idx.len()!=n
        ||palette.iter().flatten().flatten().any(|v|!v.is_finite()) {return -1;}
    for (weights,bones) in weights.iter().zip(bone_idx){
        // Mod SMRs can contain signed influences. Preserve them; the exact
        // importer uses a blended affine palette for each signed vertex.
        if weights.iter().any(|w|!w.is_finite()){return -1;}
        if weights.iter().zip(bones).any(|(w,b)|w.abs()>=1e-6&&*b as usize>=palette.len()){return -1;}
    }
    let count=palette.len() as i32;
    if matrices.is_null(){return if capacity==0{count}else{-1};}
    if out.is_null()||capacity<count{return -1;}
    for (i,m) in palette.iter().enumerate(){ptr::copy_nonoverlapping(m.as_ptr().cast::<f32>(),matrices.add(i*16),16);}
    // (The `PART-NORMALS` line used to sit here. `ok_part_skin_palette` **is** an ABI boundary -- just not the
    // one the reader crosses: its callers are `KKRuntimeMesh.cpp`, `KKRuntimeNativeSession.h`, the import
    // commandlet and `OKCrowdQuality.cpp`, while the reader takes part geometry through `Session.PartAt(...)`
    // -> `OkMeshView`. It produced **zero** lines on a correctly built run. Moved to that path; see
    // `OkMeshView` below. Rule: **before putting an instrument at "the moment it crosses", check which border
    // the live path crosses** -- a grep for the function's callers is the whole check.)
    ptr::write(out,OkSkinPaletteView{
        positions:positions.as_ptr().cast(),normals:if normals.len()==n{normals.as_ptr().cast()}else{ptr::null()},
        tangents:if tangents.len()==n{tangents.as_ptr().cast()}else{ptr::null()},
        weights:weights.as_ptr().cast(),bone_idx:bone_idx.as_ptr().cast(),n_verts:n as i32,
    });count
}

#[no_mangle]
pub unsafe extern "C" fn ok_bone_world_matrix(s:*mut OkSession,name:*const c_char,out:*mut f32)->i32 {
    if name.is_null()||out.is_null(){return -1;}
    let Some(s)=sess_ref(s) else{return -1;};let Ok(name)=CStr::from_ptr(name).to_str() else{return -1;};
    // **(i)**：身体＋头查不到时，回退到**已解算的私有 rig**（`okAp` 指名的那一个 part）。
    // ⇒ 这让 `RigidFollowBone` 那个**本来就是每帧的**机制指得到一根饰品骨。
    // **边界**：这条回退只救 CPU 那条路；骨架／GPU 路走 `BodySkel->GetBoneIndex`，仍只有身体。
    let Some(m)=crate::bone_world(s.body_skel.as_ref(),s.head_skel.as_ref(),name)
        .or_else(||s.acc_parent_bone_world(name)) else{return -1;};
    if m.iter().flatten().any(|v|!v.is_finite()){return -1;}
    ptr::copy_nonoverlapping(m.as_ptr().cast::<f32>(),out,16);0
}

/// Private renderer stages only; legacy flattened palette ABI is unchanged.
/// Last slot is the unweighted identity fallback, not an authored skin bone.
#[no_mangle]
pub unsafe extern "C" fn ok_part_private_skin_stages(s:*mut OkSession,index:i32,out:*mut OkSkinPaletteView,matrices:*mut f32,capacity:i32,post:*mut f32)->i32 {
    private_skin_stages(s,index,0,out,matrices,capacity,post)
}

/// Process-local source revision. No borrowed pointer or session address is a
/// persistent identity. Caller copies source streams before mutating session.
#[no_mangle]
pub unsafe extern "C" fn ok_part_private_skin_source_revision(s:*mut OkSession,index:i32)->u64 {
    if index<0{return 0;}
    let Some(s)=sess_ref(s) else{return 0;};
    let Some(runtime)=s.parts.get(index as usize).and_then(|p|p.runtime_accessory.as_ref()) else{return 0;};
    // Ownership is an immutable source/layout token. Asking for it must not
    // rebuild this frame's body name map, world transforms and skin palette.
    // The staged publication below still validates every current coefficient
    // before copying any output, including nonfinite-pose rejection.
    runtime.current_private_source_revision().unwrap_or(0)
}

#[no_mangle]
pub unsafe extern "C" fn ok_part_private_skin_stages_revision(s:*mut OkSession,index:i32,revision:u64,out:*mut OkSkinPaletteView,matrices:*mut f32,capacity:i32,post:*mut f32)->i32 {
    if revision==0{return -1;}
    private_skin_stages(s,index,revision,out,matrices,capacity,post)
}

/// Per-call renderer ownership. Validate every source before changing output;
/// ordinary skin/query APIs continue to publish full CPU geometry.
#[no_mangle]
pub unsafe extern "C" fn ok_skin_display_except_private(s:*mut OkSession,indices:*const i32,revisions:*const u64,count:i32)->i32 {
    if s.is_null()||count<0||count>65535||(count>0&&(indices.is_null()||revisions.is_null())){return 1;}
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
        let Some(excluded)=private_render_exclusions(&*s,indices,revisions,count) else{return false;};
        (&mut *s).skin_display_except(&excluded);true
    }));if matches!(result,Ok(true)){0}else{1}
}
/// The parts an owner draws on the GPU from their skin palettes from now on (validated like the display exclusions;
/// an invalid or stale list clears it): playback solves their hair/cloth but no longer skins their vertices on the CPU.
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_scene_gpu_parts(s:*mut OkSession,indices:*const i32,revisions:*const u64,count:i32)->i32 {
    if s.is_null(){return 1;}
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||private_render_exclusions(&*s,indices,revisions,count)));
    match result{Ok(Some(parts))=>{(&mut *s).scene_gpu_parts=parts;0},_=>{(&mut *s).scene_gpu_parts.clear();1}}
}
unsafe fn private_render_exclusions(s:&OkSession,indices:*const i32,revisions:*const u64,count:i32)->Option<Vec<usize>>{
    if count<0||count>65535||(count>0&&(indices.is_null()||revisions.is_null())){return None;}
    let mut excluded=Vec::with_capacity(count as usize);
    for n in 0..count as usize{let i=*indices.add(n);let revision=*revisions.add(n);if i<0||revision==0{return None;}
        let runtime=s.parts.get(i as usize)?.runtime_accessory.as_ref()?;
        // **Loud, because the whole list is refused here and the caller then falls back for every part.**
        // A stale revision means the native private source moved under the renderer (`replace_source`, e.g.
        // a Pregnancy+ apply): the garment keeps being drawn, so nothing on screen says this fired.
        if runtime.current_private_source_revision()!=Some(revision){
            crate::ok_log!("ok-extract: preg-upload exclusions refused part={i} staged_revision={revision} current_revision={:?}",
                runtime.current_private_source_revision());
            return None;
        }
        excluded.push(i as usize);
    }
    excluded.sort_unstable();if excluded.windows(2).any(|w|w[0]==w[1]){return None;}Some(excluded)
}
#[no_mangle]
pub unsafe extern "C" fn ok_query_private_skin_geometry(s:*mut OkSession,index:i32)->i32 {
    if s.is_null()||index<0{return 1;}
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||(&mut *s).query_private_geometry(index as usize)));
    if matches!(result,Ok(true)){0}else{1}
}
#[no_mangle]
pub unsafe extern "C" fn ok_query_private_skin_geometry_batch(s:*mut OkSession,indices:*const i32,count:i32)->i32 {
    if s.is_null()||count<0||count>65535||(count>0&&indices.is_null()){return 1;}
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let input=if count==0{&[][..]}else{std::slice::from_raw_parts(indices,count as usize)};
        if input.iter().any(|i|*i<0){return false;}let indices=input.iter().map(|i|*i as usize).collect::<Vec<_>>();
        (&mut *s).query_private_geometries(&indices)
    }));if matches!(result,Ok(true)){0}else{1}
}

unsafe fn private_skin_stages(s:*mut OkSession,index:i32,expected:u64,out:*mut OkSkinPaletteView,matrices:*mut f32,capacity:i32,post:*mut f32)->i32 {
    if index<0||capacity<0{return -1;}
    let Some(s)=sess_ref(s) else{return -1;};
    let Some(runtime)=s.parts.get(index as usize).and_then(|p|p.runtime_accessory.as_ref()) else{return -1;};
    if expected!=0&&!runtime.gpu_stream_policy_supported(){return -1;}
    let body=runtime.skin_body(s.body_skel.as_ref(),s.clothes_dynamic_runtime.as_ref().map(|(_,state)|&state.skel));
    let Some((mesh,palette,correction))=runtime.export_skin_stages(body,s.head_full_posed.as_ref().or(s.head_skel.as_ref())) else{return -1;};
    let n=mesh.rest_positions.len();
    let Some(revision)=runtime.private_source_revision(palette.len()) else{return -1;};
    if (expected!=0&&revision!=expected)||palette.iter().flatten().flatten().chain(correction.iter().flatten()).any(|v|!v.is_finite()){return -1;}
    let count=palette.len() as i32;
    if matrices.is_null(){return if capacity==0{count}else{-1};}
    if out.is_null()||post.is_null()||capacity<count{return -1;}
    for (i,m) in palette.iter().enumerate(){ptr::copy_nonoverlapping(m.as_ptr().cast::<f32>(),matrices.add(i*16),16);}
    ptr::copy_nonoverlapping(correction.as_ptr().cast::<f32>(),post,16);
    ptr::write(out,OkSkinPaletteView{
        positions:mesh.rest_positions.as_ptr().cast(),normals:if mesh.rest_normals.len()==n{mesh.rest_normals.as_ptr().cast()}else{ptr::null()},
        tangents:if mesh.tangents.len()==n{mesh.tangents.as_ptr().cast()}else{ptr::null()},
        weights:mesh.weights.as_ptr().cast(),bone_idx:mesh.bone_idx.as_ptr().cast(),n_verts:n as i32,
    });count
}

#[no_mangle]
pub unsafe extern "C" fn ok_private_skin_stages_batch(s:*const OkSession,parts:*const i32,revisions:*const u64,counts:*const i32,count:i32,matrices:*mut f32,matrix_count:i32,posts:*mut f32)->i32 {
    if s.is_null()||count<=0||count>65535||parts.is_null()||revisions.is_null()||counts.is_null()||matrices.is_null()||posts.is_null()||matrix_count<=0{return -1;}
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
        let session=&*s;
        let parts=std::slice::from_raw_parts(parts,count as usize);
        let revisions=std::slice::from_raw_parts(revisions,count as usize);
        let counts=std::slice::from_raw_parts(counts,count as usize);
        let mut seen=std::collections::HashSet::new();let mut total=0usize;
        for ((part,revision),size) in parts.iter().zip(revisions).zip(counts){
            if *part<0||*revision==0||!(2..=65535).contains(size)||!seen.insert(*part){return false;}
            let Some(next)=total.checked_add(*size as usize)else{return false;};total=next;
        }
        if total!=matrix_count as usize||total>8_388_608{return false;}
        let policy=crate::session::AccessoryFramePolicy::read();
        if !policy.supports_private_gpu(){return false;}
        let head=session.head_full_posed.as_ref().or(session.head_skel.as_ref());
        let prepare_trace=crate::native_profile::Scope::new(34);
        let mut parents=std::collections::HashMap::new();
        let mut body_indices=std::collections::HashMap::new();
        let mut inputs=Vec::with_capacity(count as usize);
        for part in parts {
            let Some(runtime)=session.parts.get(*part as usize).and_then(|part|part.runtime_accessory.as_ref())else{return false;};
            let body=runtime.skin_body(session.body_skel.as_ref(),session.clothes_dynamic_runtime.as_ref().map(|(_,state)|&state.skel));
            // Validate each immutable body inventory once per batch. Workers
            // retain their own live world caches and the same duplicate policy.
            let body_names=body.map(|body|body_indices.entry(body as *const _ as usize)
                .or_insert_with(||crate::pose::rig_name_index(body,false)).clone());
            let parent=if let Some(key)=runtime.private_skin_parent_key(){
                // Body source can differ for coordinated clothes. Pointer keys
                // exist only for this immutable call, never across frames.
                let identity=(body.map_or(0,|body|body as *const _ as usize),key);
                *parents.entry(identity).or_insert_with(||crate::bone_world(body,head,key))
            }else{Some(crate::pose::ident())};
            let Some(parent)=parent else{return false;};
            inputs.push((runtime,body,parent,body_names));
        }
        drop(prepare_trace);
        let read=|i:usize|{
            let _trace=crate::native_profile::Scope::new(35);
            let (runtime,body,parent,body_names)=&inputs[i];
            let (_,palette,post)=runtime.export_skin_stages_for_parent_indexed(*body,policy,*parent,body_names.as_deref())?;
            if palette.len()!=counts[i]as usize||runtime.private_source_revision(palette.len())?!=revisions[i]
                ||palette.iter().flatten().flatten().chain(post.iter().flatten()).any(|v|!v.is_finite()){return None;}
            Some((palette,post))
        };
        let stages=if count>=4{use rayon::prelude::*;crate::session::native_parallel_work(||(0..count as usize).into_par_iter().map(read).collect::<Vec<_>>())}
            else{(0..count as usize).map(read).collect::<Vec<_>>()};
        if stages.iter().any(Option::is_none){return false;}
        let _trace=crate::native_profile::Scope::new(36);
        let mut offset=0;
        for(i,stage)in stages.into_iter().enumerate(){let (palette,post)=stage.unwrap();
            for matrix in &palette{ptr::copy_nonoverlapping(matrix.as_ptr().cast::<f32>(),matrices.add(offset*16),16);offset+=1;}
            ptr::copy_nonoverlapping(post.as_ptr().cast::<f32>(),posts.add(i*16),16);
        }true
    }));if matches!(result,Ok(true)){0}else{-1}
}

#[no_mangle]
pub unsafe extern "C" fn ok_part_skin_source_hash(s:*mut OkSession,index:i32,out:*mut u8)->i32 {
    if index<0||out.is_null(){return -1;}
    let Some(s)=sess_ref(s) else{return -1;};let Some(part)=s.parts.get(index as usize) else{return -1;};
    let bytes=if let Some(r)=&part.runtime_accessory {
        let mesh=r.source_mesh();
        bincode::serialize(&(&mesh.rest_positions,&mesh.weights,&mesh.bone_idx,&mesh.bind_poses,&mesh.bone_names))
    }else{bincode::serialize(&(&part.rest_positions,&part.weights,&part.bone_idx,&part.bind_poses,&part.rigid_follow_bone))};
    let Ok(bytes)=bytes else{return -1;};use sha2::{Digest,Sha256};let hash=Sha256::digest(bytes);ptr::copy_nonoverlapping(hash.as_ptr(),out,32);0
}
#[no_mangle]
pub unsafe extern "C" fn ok_part_skin_source_hash_v2(s:*mut OkSession,index:i32,out:*mut u8)->i32 {
    if index<0||out.is_null(){return -1;}
    let Some(session)=sess_ref(s) else{return -1;};
    let Some(part)=session.parts.get(index as usize) else{return -1;};
    let mut original=[0u8;32];
    if ok_part_skin_source_hash(s,index,original.as_mut_ptr())!=0{return -1;}
    let contract=match &part.runtime_accessory {Some(r)=>r.skin_contract(),None=>bincode::serialize(&(&part.parent_bone,part.skel_kind))};
    let Ok(contract)=contract else{return -1;};
    use sha2::{Digest,Sha256};let mut digest=Sha256::new();
    digest.update(b"OpenKoikatsu.skin-source.v2\0");digest.update(original);digest.update(contract);
    let hash=digest.finalize();ptr::copy_nonoverlapping(hash.as_ptr(),out,32);0
}
#[no_mangle]
pub unsafe extern "C" fn ok_part_raw_morph(s:*mut OkSession,index:i32,morph:i32,name:*mut *const c_char,indices:*mut u32,deltas:*mut f32,capacity:i32)->i32 {
    if index<0||morph<0||capacity<0{return -1;}
    let Some(s)=sess_ref(s) else{return -1;};let Some((label,values))=s.parts.get(index as usize).and_then(|p|p.blend_shapes.get(morph as usize)) else{return -1;};
    if values.len()>i32::MAX as usize||values.iter().any(|(_,v)|v.iter().any(|x|!x.is_finite())){return -1;}
    let count=values.len() as i32;if capacity==0&&indices.is_null()&&deltas.is_null(){return count;}
    if name.is_null()||indices.is_null()||deltas.is_null()||capacity<count{return -1;}
    for (i,(index,value)) in values.iter().enumerate(){ptr::write(indices.add(i),*index);ptr::copy_nonoverlapping(value.as_ptr(),deltas.add(i*3),3);}
    ptr::write(name,label.as_ptr());count
}

#[repr(C)]
pub struct OkMeshView {
    pub role: *const c_char,
    pub name: *const c_char,
    pub positions: *const f32,
    pub n_verts: i32,
    pub normals: *const f32,
    pub indices: *const u32,
    pub n_idx: i32,
    pub uvs: *const f32,
    pub weights: *const f32,
    pub bone_idx: *const u16,
    pub png: *const u8,
    pub png_len: i32,
    pub alpha_mask: *const u8,
    pub alpha_mask_len: i32,
    pub hair_gloss: *const u8,
    pub hair_gloss_len: i32,
    pub detail_mask: *const u8,
    pub detail_mask_len: i32,
    pub line_mask: *const u8,
    pub line_mask_len: i32,
    pub normal_map: *const u8,
    pub normal_map_len: i32,
    pub normal_mask: *const u8,
    pub normal_mask_len: i32,
    pub ramp_png: *const u8,
    pub ramp_png_len: i32,
    pub shadow_depth: f32,
    pub line_width: f32,
    pub line_depth: f32,
    pub kano_ver_shift: f32,
    pub blend: *const c_char,
    pub unlit: i32,
    pub uv2: *const f32,
    pub uv4: *const f32,
    pub overtex_png: *const u8,
    pub overtex_png_len: i32,
    pub overcolor: [f32; 4],
    pub shadow_color: [f32; 4],
    pub line_color: [f32; 4],
    pub shadow_extend: f32,
    pub shadow_extend_another: f32,
    pub main_tex_st: [f32; 4],
    pub alpha_mask_st: [f32; 4],
    pub normal_map_st: [f32; 4],
    pub normal_mask_st: [f32; 4],
    pub detail_mask_st: [f32; 4],
    pub line_mask_st: [f32; 4],
    pub normal_detail_scale: f32,
    pub face_normal: f32,
    pub face_shadow: f32,
    pub line_tex_on: f32,
    pub hair_gloss_st: [f32; 4],
    pub spec_height: f32,
    pub specular_power: f32,
    pub specular_power_nail: f32,
    pub specular_color: [f32; 4],
    pub no_tex_specular: f32,
    pub metallic: f32,
    pub smoothness: f32,
    pub shader_kind: i32,
    pub rest_positions: *const f32,
    pub parent_bone: *const c_char,
    pub rigid_follow_bone: *const c_char,
    pub skel_kind: i32,
    pub rest_tangents: *const f32,
    pub reference_normals: *const f32,
    pub uv3: *const f32,
    pub vertex_colors: *const u8,
    pub overtex2_png: *const u8,
    pub overtex2_png_len: i32,
    pub overcolor2: [f32; 4],
    pub nip_size: f32,
    pub nip_specular: f32,
    pub nip_toggle: f32,
    pub tex1_mask: f32,
    pub texcoord2_st: [f32; 4],
    pub texcoord3_st: [f32; 4],
    pub normal_detail: *const u8,
    pub normal_detail_len: i32,
    pub normal_detail_st: [f32; 4],
    pub render_visible: i32,
    pub item_draw: i32,
    pub item_colors: [[f32; 4]; 4],
    pub color_mask: *const u8,
    pub color_mask_len: i32,
    pub color_mask_st: [f32; 4],
    pub skin_line_width: f32,
    pub eye_draw:i32,
    pub eye_textures:[*const u8;2],
    pub eye_texture_lens:[i32;2],
    pub eye_colors:[[f32;4];2],
    pub eye_rotations:[f32;3],
    pub eye_color:[f32;4],
    pub eye_highlight:f32,
    pub eye_sample_uvs:*const f32,
    pub draw_layer: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OkUnrealBindings {
    pub log: Option<unsafe extern "C" fn(i32, *const c_char)>,
}

#[repr(C)]
pub struct OkRustBindings {
    pub session_open: unsafe extern "C" fn(
        *const c_char,
        *const c_char,
        i32,
        *mut *mut OkSession,
        *mut c_char,
        i32,
    ) -> i32,
    pub session_free: unsafe extern "C" fn(*mut OkSession),
    pub part_count: unsafe extern "C" fn(*mut OkSession) -> i32,
    pub part_at: unsafe extern "C" fn(*mut OkSession, i32, *mut OkMeshView) -> i32,
    pub apply_shape: unsafe extern "C" fn(*mut OkSession, *const f32, i32, *const f32, i32) -> i32,
    pub skin: unsafe extern "C" fn(*mut OkSession) -> i32,
    pub shape_body: unsafe extern "C" fn(*mut OkSession, *mut f32, i32) -> i32,
    pub shape_face: unsafe extern "C" fn(*mut OkSession, *mut f32, i32) -> i32,
    pub coord_count: unsafe extern "C" fn(*mut OkSession) -> i32,
    pub skel_bone_count: unsafe extern "C" fn(*mut OkSession) -> i32,
    pub skel_bone_at: unsafe extern "C" fn(*mut OkSession, i32, *mut OkBoneView) -> i32,
    pub morph_count: unsafe extern "C" fn(*mut OkSession, i32) -> i32,
    pub morph_at: unsafe extern "C" fn(*mut OkSession, i32, i32, *mut OkMorphView) -> i32,
    pub mouth_pair: unsafe extern "C" fn(*mut OkSession, i32, i32, *mut i32, *mut i32) -> i32,
    pub mouth_pattern_count: unsafe extern "C" fn(*mut OkSession, i32) -> i32,
    pub apply_anim_time: unsafe extern "C" fn(*mut OkSession, f32) -> i32,
    pub anim_duration: unsafe extern "C" fn(*mut OkSession) -> f32,
    pub clip_count: unsafe extern "C" fn(*mut OkSession) -> i32,
    pub clip_name: unsafe extern "C" fn(*mut OkSession, i32, *mut c_char, i32) -> i32,
    pub set_anim_clip: unsafe extern "C" fn(*mut OkSession, *const c_char) -> i32,
    pub clip_source_count: unsafe extern "C" fn(*mut OkSession) -> i32,
    pub clip_source_name: unsafe extern "C" fn(*mut OkSession, i32, *mut c_char, i32) -> i32,
    pub clip_count_for_source: unsafe extern "C" fn(*mut OkSession, *const c_char) -> i32,
    pub clip_name_for_source: unsafe extern "C" fn(*mut OkSession, *const c_char, i32, *mut c_char, i32) -> i32,
    pub set_anim_scene_mode: unsafe extern "C" fn(*mut OkSession, i32) -> i32,
    pub apply_anim_frame: unsafe extern "C" fn(*mut OkSession, f32, f32) -> i32,
    pub anim_looping: unsafe extern "C" fn(*mut OkSession) -> i32,
    pub hand_shape_count: unsafe extern "C" fn(*mut OkSession) -> i32,
    pub set_hand_shape: unsafe extern "C" fn(*mut OkSession, i32, i32, i32, i32, f32) -> i32,
    pub face_pattern_count: unsafe extern "C" fn(*mut OkSession, i32, i32) -> i32,
    pub face_pair: unsafe extern "C" fn(*mut OkSession, i32, i32, i32, *mut i32, *mut i32) -> i32,
    pub face_baseline_weight: unsafe extern "C" fn(*mut OkSession, i32, i32) -> f32,
    pub face_default_rate: unsafe extern "C" fn(*mut OkSession, i32) -> f32,
    pub face_runtime_setting: unsafe extern "C" fn(*mut OkSession, i32) -> f32,
    pub eye_material_setting: unsafe extern "C" fn(*mut OkSession, i32, i32) -> f32,
    pub set_eye_gaze: unsafe extern "C" fn(*mut OkSession, f32, f32, f32) -> i32,
    pub eye_look_pattern_count: unsafe extern "C" fn(*mut OkSession) -> i32,
    pub step_eye_look: unsafe extern "C" fn(*mut OkSession,f32,f32,f32,i32,f32,i32,*mut f32) -> i32,
    pub external_body_pose_at: unsafe extern "C" fn(*mut OkSession,i32,*mut OkBodyPose) -> i32,
    pub apply_external_body_frame: unsafe extern "C" fn(*mut OkSession,f32,f32,*const OkBodyPose,i32) -> i32,
    pub anim_float_count: unsafe extern "C" fn(*mut OkSession) -> i32,
    pub anim_float_at: unsafe extern "C" fn(*mut OkSession,i32,*mut c_char,i32,*mut f32) -> i32,
    pub set_anim_float: unsafe extern "C" fn(*mut OkSession,*const c_char,f32) -> i32,
    pub set_studio_animation: unsafe extern "C" fn(*mut OkSession,*const c_char,i32,f32,f32,i32,f32) -> i32,
    pub set_studio_animation_profile: unsafe extern "C" fn(*mut OkSession,*const c_char,i32,f32,f32,i32,f32,*const c_char,*const c_char) -> i32,
    pub studio_yure_flag: unsafe extern "C" fn(*mut OkSession,i32) -> i32,
    pub set_studio_animation_pv_profile: unsafe extern "C" fn(*mut OkSession,*const c_char,i32,f32,f32,i32,f32,*const c_char,*const c_char,i32) -> i32,
    pub set_studio_pv: unsafe extern "C" fn(*mut OkSession,i32,i32) -> i32,
    pub studio_pv_flag: unsafe extern "C" fn(*mut OkSession,i32) -> i32,
    pub studio_pv_bone: unsafe extern "C" fn(*mut OkSession,i32,i32) -> i32,
    pub set_limb_scene_mode: unsafe extern "C" fn(*mut OkSession, i32) -> i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OkBodyPose {
    pub bone: i32,
    pub position: [f32;3],
    pub rotation: [f32;4],
    pub scale: [f32;3],
}

pub(crate) unsafe extern "C" fn external_body_pose_at(s:*mut OkSession,index:i32,out:*mut OkBodyPose) -> i32 {
    if out.is_null() || index < 0 { return 1; }
    let Some(sess)=sess_ref(s) else { return 1; };
    if sess.body_shaped.is_none() {
        let body=sess.shape_body.clone();let face=sess.shape_face.clone();
        sess.apply_shape(&body,&face);
    }
    let export=sess.ensure_skel_export();
    let Some(b)=export.bones.get(index as usize) else { return 1; };
    if b.pose_locked { return 1; }
    let name=b.name.clone();
    let Some(tf)=sess.body_shaped.as_ref().and_then(|sk|sk.tfs.values().find(|tf|tf.name.eq_ignore_ascii_case(&name))) else { return 1; };
    *out=OkBodyPose{bone:index,position:tf.pos,rotation:tf.rot,scale:tf.scale};
    0
}

pub(crate) unsafe extern "C" fn apply_external_body_frame(s:*mut OkSession,t:f32,dt:f32,poses:*const OkBodyPose,count:i32) -> i32 {
    if count < 0 || count > 65536 || (count>0 && poses.is_null()) { return 1; }
    let Some(sess)=sess_ref(s) else { return 1; };
    let frame=if count==0 { &[] } else { std::slice::from_raw_parts(poses,count as usize) };
    if sess.apply_external_body_frame(t,dt,frame) { 0 } else { 1 }
}

#[repr(C)]
pub struct OkMorphView {
    pub name: *const c_char,
    pub indices: *const u32,
    pub deltas: *const f32,
    pub n: i32,
}

#[repr(C)]
pub struct OkBoneView {
    pub name: *const c_char,
    pub parent: i32,
    pub rest_pos: [f32; 3],
    pub rest_rot: [f32; 4],
    pub rest_scl: [f32; 3],
    pub pose_pos: [f32; 3],
    pub pose_rot: [f32; 4],
    pub pose_scl: [f32; 3],
    pub layer: i32,
}

static UNREAL: Mutex<OkUnrealBindings> = Mutex::new(OkUnrealBindings { log: None });

pub(crate) fn ffi_log(level: i32, msg: &str) {
    if let Ok(b) = UNREAL.lock() {
        if let Some(log) = b.log {
            if let Ok(c) = std::ffi::CString::new(msg) {
                unsafe { log(level, c.as_ptr()) };
            }
        }
    }
}

pub(crate) unsafe fn cstr_opt(p: *const c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    CStr::from_ptr(p).to_str().ok().map(|s| s.to_string())
}

pub(crate) fn write_err(buf: *mut c_char, cap: i32, msg: &str) {
    crate::write_err(buf, cap as c_int, msg);
}

#[no_mangle]
pub unsafe extern "C" fn ok_animation_pairs(s:*mut OkSession,out:*mut c_char,cap:i32)->i32 {
    let Some(session)=sess_ref(s) else {return -1;};
    let Ok(Ok(json))=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| serde_json::to_string(&crate::h_playback::pairs(&session.game_root)))) else {return -1;};
    if out.is_null()||cap<=0 {return json.len() as i32+1;}
    if cap as usize<=json.len() {return -1;}
    write_err(out,cap,&json);0
}

/// Whether opening this OK card (outfit, clothes states; null states = all worn) is served by the open cache:
/// 1 cached, 0 not cached, -1 not an OK library card (no open cache) or no base library configured.
#[no_mangle]
pub unsafe extern "C" fn ok_session_cache_ready(card:*const c_char,outfit:i32,clothes:*const u8)->i32 {
    let Some(card)=cstr_opt(card) else{return -1;};
    let card=std::path::PathBuf::from(card);
    let Some(lib)=crate::oklib::configured_library() else{return -1;};
    // OK cards and original KKS cards (library + zipmods) share the open cache; a portable okPv card does not.
    if !crate::oklib::is_library_card(&card)&&std::fs::read(&card).ok().and_then(|b|crate::portable::png_snapshot(&b).ok()).is_none_or(|s|s.1.is_some()){return -1;}
    let states=if clothes.is_null(){[0u8;9]}else{let mut s=[0u8;9];std::ptr::copy_nonoverlapping(clothes,s.as_mut_ptr(),9);s};
    match crate::oklib_session_cache_key_states(&lib,&card,outfit,states) {Some(key)=>i32::from(crate::oklib::session_cache_has(&key)),None=>-1}
}

/// Called between independent scene loads, outside open/prepare jobs.
#[no_mangle]
pub extern "C" fn ok_release_source_caches() {
    crate::png_transform_cache::release();
    crate::entries::forget_pack_memos();
    if let Some(store) = crate::oklib::active() { store.forget_models(); }
    // Last: it gives the heap's free blocks back, those of the others too.
    crate::unity::release_bundle_caches();
}

/// 1: this thread's opens are background work that gives way to foreground opens (stops at a stage boundary with an
/// error while one runs); 0: foreground (default).
#[no_mangle]
pub extern "C" fn ok_set_thread_background(on:i32) { crate::set_thread_background(on!=0); }

/// 1: this thread's opens are a **Studio add** for the son gate (`fileStatus.visibleSonAlways`), 0: not (default).
/// Only that one gate: a man added in Studio has no son, everywhere else he has the card's `DisplayPenis`
/// (kk_decomp `UncensorSelector.cs:468`, `card::son_is_drawn` quotes the chain). Set it on the thread that calls
/// the open, right around that call, and clear it on every way out: pooled threads keep it otherwise.
#[no_mangle]
pub extern "C" fn ok_open_son_gate_studio(on:i32) { crate::card::set_son_gate_studio(on!=0); }

/// What language this library's on-screen sentences should be in ("zh-TW", "zh-CN", "en"). The caller owns this:
/// the card reader calls it when it starts and again whenever the player changes 設定 › 介面語言. Nothing in here
/// looks at the environment or the system locale -- it is linked into someone else's program and cannot know what
/// that program is showing (src/tr.rs). Returns 1 when the name is one this library has a table for, 0 when it
/// fell back to zh-TW, so a typo in the caller shows up.
#[no_mangle]
pub unsafe extern "C" fn ok_set_language(lang:*const c_char)->i32 {
    let name=if lang.is_null(){String::new()}else{CStr::from_ptr(lang).to_string_lossy().into_owned()};
    crate::tr::set_language(&name) as i32
}

/// Builds the per-process memos card opens share for this game folder / OK base library (see `prewarm`).
/// 0 on success. Meant for a background thread at reader start.
#[no_mangle]
pub unsafe extern "C" fn ok_prewarm(root:*const c_char)->i32 {
    // An empty root: the configured OK base library (what OK cards open from).
    let root=match cstr_opt(root).filter(|r|!r.is_empty()) {Some(r)=>std::path::PathBuf::from(r),None=>match crate::oklib::configured_library(){Some(l)=>l,None=>return -1}};
    match std::panic::catch_unwind(||crate::prewarm(&root)) {Ok(Ok(()))=>0,_=>1}
}

// Common authored resources have their own root; menu queries must never
// replace the live session's shared-clip root or reset its clock.
#[no_mangle]
pub unsafe extern "C" fn ok_common_animation_pairs(root:*const c_char,out:*mut c_char,cap:i32)->i32 {
    let Some(root)=cstr_opt(root) else{return -1;};
    let Ok(Ok(json))=std::panic::catch_unwind(||serde_json::to_string(&crate::h_playback::pairs(std::path::Path::new(&root)))) else{return -1;};
    if out.is_null()||cap<=0{return json.len() as i32+1;}if cap as usize<=json.len(){return -1;}write_err(out,cap,&json);0
}
#[no_mangle]
pub unsafe extern "C" fn ok_common_interaction_poses(root:*const c_char,out:*mut c_char,cap:i32)->i32 {
    let Some(root)=cstr_opt(root)else{return -1;};
    let Ok(Ok(json))=std::panic::catch_unwind(||serde_json::to_string(&crate::h_playback::interaction_poses(std::path::Path::new(&root))))else{return -1;};
    if out.is_null()||cap<=0{return json.len() as i32+1;}if cap as usize<=json.len(){return -1;}write_err(out,cap,&json);0
}
// Every outfit's gaps as JSON (outfit_gaps.rs). Reads her card again: for a background thread. A failure goes to the
// game's log (stderr does not reach it).
#[no_mangle]
pub unsafe extern "C" fn ok_card_outfit_gaps(game:*const c_char,card:*const c_char,out:*mut c_char,cap:i32)->i32 {
    let (Some(game),Some(card))=(cstr_opt(game),cstr_opt(card)) else{return -1;};
    let scanned=crate::run_no_panic(||crate::outfit_gaps::scan(std::path::Path::new(&game),std::path::Path::new(&card)));
    let outfits=match scanned {Ok(outfits)=>outfits,Err(e)=>{ffi_log(0,&format!("ok-extract: ERROR outfit gaps {card}: {e}"));return -1;}};
    let Ok(json)=serde_json::to_string(&outfits) else{return -1;};
    if out.is_null()||cap<=0||cap as usize<=json.len(){return -1;}write_err(out,cap,&json);0
}
/// The base library's mods index as `guid<TAB>version<TAB>path relative to mods/` lines, best archive first per GUID.
/// The reader's own installed-mods index is built from this: one read of the library's database (modsindex.rs), never
/// the installation's manifests. `out` null or `cap<=0`: the size to allocate.
#[no_mangle]
pub unsafe extern "C" fn ok_library_mod_guids(lib:*const c_char,out:*mut c_char,cap:i32)->i32 {
    let Some(lib)=cstr_opt(lib) else{return -1;};
    let Some(db)=crate::modsindex::open(std::path::Path::new(&lib)) else{return -1;};
    let mut text=String::new();
    for (guid,version,path) in db.guid_table() { text.push_str(&guid);text.push('\t');text.push_str(&version);text.push('\t');text.push_str(&path);text.push('\n'); }
    if out.is_null()||cap<=0{return text.len()as i32+1;}if cap as usize<=text.len(){return -1;}write_err(out,cap,&text);0
}
/// Rebuild the library's mods index from an installation's `mods/`, in this process (痛点 1: a mod installed while
/// the reader is open should be usable without restarting it). The whole library is rebuilt -- `archive.id` is the
/// walk position and every query ranks by it, so rows cannot be inserted -- and what this process remembered of the
/// old answer is dropped (`modsindex::reindex`).
///
/// Always writes JSON, so a failure arrives with its reason instead of only a code: on success
/// `{"archives":N,"guid_rows":G,"override_rows":O,"millis":T}`, otherwise `{"error":"..."}`. The capacity convention
/// of `ok_library_mod_guids` (`out` null or `cap<=0`: the size to allocate; 0 written; -1 only when there is nothing
/// to say at all). Slow -- 21 s on a 7,296-package installation -- so never on the game thread, and never while a
/// card open is in flight: Windows will not let the database be replaced while this process is reading it, which is
/// the caller's job to prevent (`UOKCharacterController::ReindexInstalledMods`).
#[no_mangle]
pub unsafe extern "C" fn ok_mods_reindex(lib: *const c_char, mods_dir: *const c_char, out: *mut c_char, cap: i32) -> i32 {
    let (Some(lib), Some(mods)) = (cstr_opt(lib), cstr_opt(mods_dir)) else { return -1; };
    let text = match crate::run_no_panic(|| crate::modsindex::reindex(std::path::Path::new(&lib), std::path::Path::new(&mods))) {
        Ok(r) => serde_json::json!({"archives": r.archives, "guid_rows": r.guid_rows, "override_rows": r.override_rows, "millis": r.millis}),
        Err(e) => serde_json::json!({"error": e}),
    }.to_string();
    if out.is_null() || cap <= 0 { return text.len() as i32 + 1; }
    if cap as usize <= text.len() { return -1; }
    write_err(out, cap, &text);
    0
}
/// When the library's mods index was built (`meta.built_at_unix`, seconds since the epoch), 0 when it has none and
/// -1 when there is no database at all: the reader shows it beside the rebuild button, because "when did this last
/// happen" is the one thing needed to decide whether to do it again.
#[no_mangle]
pub unsafe extern "C" fn ok_mods_index_built_at(lib: *const c_char) -> i64 {
    let Some(lib) = cstr_opt(lib) else { return -1; };
    match crate::modsindex::open(std::path::Path::new(&lib)) { Some(db) => db.built_at_unix(), None => -1 }
}

#[no_mangle]
pub unsafe extern "C" fn ok_installed_mods_prepare(mods: *const c_char, force: i32, out: *mut c_char, cap: i32) -> i32 {
    let Some(mods) = cstr_opt(mods) else { return -1 };
    if out.is_null() || cap <= 0 { return -1; }
    let text = match crate::run_no_panic(|| crate::modsindex::prepare_installation(
        std::path::Path::new(&mods), force != 0)) {
        Ok(r) => serde_json::json!({"archives": r.archives, "guid_rows": r.guid_rows, "override_rows": r.override_rows, "millis": r.millis}),
        Err(e) => serde_json::json!({"error": e}),
    }.to_string();
    if cap as usize <= text.len() { return -1; }
    write_err(out, cap, &text);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ok_installed_mods_guids(mods: *const c_char, out: *mut c_char, cap: i32) -> i32 {
    let Some(mods) = cstr_opt(mods) else { return -1 };
    let Some(db) = crate::modsindex::installed_db(std::path::Path::new(&mods)) else { return -1 };
    let mut text = String::new();
    for (guid, version, path) in db.guid_table() {
        use std::fmt::Write;
        let _ = writeln!(text, "{guid}\t{version}\t{path}");
    }
    if out.is_null() || cap <= 0 { return text.len() as i32 + 1; }
    if cap as usize <= text.len() { return -1; }
    write_err(out, cap, &text);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ok_installed_mods_built_at(mods: *const c_char) -> i64 {
    let Some(mods) = cstr_opt(mods) else { return -1 };
    crate::modsindex::installed_db(std::path::Path::new(&mods)).map_or(-1, |db| db.built_at_unix())
}
/// The resource pack / program compatibility gate as JSON (Tools/ok-extract/src/resources.rs §3.2): what the screen
/// has to say about this installation. `lib` null or empty: the configured base library. The gate itself is applied in
/// Rust when a library is activated -- this call exists only so the UE side can show *why*. `out` null or `cap<=0`:
/// the size to allocate (the capacity convention of `ok_library_mod_guids`).
#[no_mangle]
pub unsafe extern "C" fn ok_resources_check(lib:*const c_char,out:*mut c_char,cap:i32)->i32 {
    let lib=match cstr_opt(lib).filter(|l|!l.is_empty()){
        Some(l)=>std::path::PathBuf::from(l),
        None=>match crate::oklib::configured_library(){Some(l)=>l,None=>return -1},
    };
    let game=installed_game_root();
    let game=(game.join("mods").is_dir()).then_some(game);
    let want=(crate::resources::RESOURCES_MIN,crate::resources::RESOURCES_MAX);
    let Ok(json)=std::panic::catch_unwind(||serde_json::to_string(&crate::resources::check_json(&lib,game.as_deref(),want,false)).unwrap_or_default()) else{return -1;};
    if json.is_empty(){return -1;}
    if out.is_null()||cap<=0{return json.len()as i32+1;}if cap as usize<=json.len(){return -1;}write_err(out,cap,&json);0
}
#[no_mangle]
pub unsafe extern "C" fn ok_common_animation_pair_clip(root:*const c_char,key:*const c_char,layer:i32,out:*mut c_char,cap:i32)->i32 {
    let (Some(root),Some(key))=(cstr_opt(root),cstr_opt(key)) else{return -1;};
    let Ok(Some(clip))=std::panic::catch_unwind(||crate::anim::native_pair_clip(std::path::Path::new(&root),&key,layer)) else{return -1;};
    if out.is_null()||cap<=0{return clip.len()as i32+1;}if cap as usize<=clip.len(){return -1;}write_err(out,cap,&clip);0
}
#[no_mangle]
pub unsafe extern "C" fn ok_select_common_animation(s:*mut OkSession,root:*const c_char,key:*const c_char)->i32 {
    let (Some(s),Some(root),Some(key))=(sess_ref(s),cstr_opt(root),cstr_opt(key)) else{return 1;};
    let root=std::path::PathBuf::from(root);
    // The real file system: under a running base library, gamefs replays paths inside it (the animation root is not recorded).
    if !root.join("manifest.json").is_file(){return 1;}
    select_animation_at_root(s, root, key)
}

#[no_mangle]
pub unsafe extern "C" fn ok_select_native_preview_animation(s:*mut OkSession,root:*const c_char,key:*const c_char)->i32 {
    let (Some(s),Some(root),Some(key))=(sess_ref(s),cstr_opt(root),cstr_opt(key)) else{return 1;};
    let root=std::path::PathBuf::from(root);
    if !key.starts_with("states:") || !root.join("abdata/custom").is_dir(){return 1;}
    select_animation_at_root(s, root, key)
}

unsafe fn select_animation_at_root(s:&mut OkSession,root:std::path::PathBuf,key:String)->i32 {
    if !crate::anim::selectable_clip(&root,&key){return 1;}
    let previous=s.game_root.clone();s.game_root=root;
    let code=set_anim_clip(s,std::ffi::CString::new(key).unwrap().as_ptr());
    if code!=0{s.game_root=previous;}code
}

#[no_mangle]
pub unsafe extern "C" fn ok_animation_pair_clip(s:*mut OkSession,key:*const c_char,layer:i32,out:*mut c_char,cap:i32)->i32{
    let Some(session)=sess_ref(s)else{return -1;};let Some(key)=cstr_opt(key)else{return -1;};
    let Ok(Some(clip))=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||crate::anim::native_pair_clip(&session.game_root,&key,layer)))else{return -1;};
    if out.is_null()||cap<=0{return clip.len()as i32+1;}if cap as usize<=clip.len(){return -1;}write_err(out,cap,&clip);0
}

#[no_mangle]
pub unsafe extern "C" fn ok_animation_pair_frame(female:*mut OkSession,male:*mut OkSession,time:f32,dt:f32,state:*const c_char,female_motion:*const c_char,male_motion:*const c_char,err:*mut c_char,cap:i32)->i32 {
    animation_pair_frame_impl(female,male,time,dt,state,female_motion,male_motion,err,cap,None,(&[],&[]))
}
#[no_mangle]
pub unsafe extern "C" fn ok_animation_pair_frame_gpu(female:*mut OkSession,male:*mut OkSession,time:f32,dt:f32,state:*const c_char,female_motion:*const c_char,male_motion:*const c_char,
    female_parts:*const i32,female_revisions:*const u64,female_count:i32,male_parts:*const i32,male_revisions:*const u64,male_count:i32,err:*mut c_char,cap:i32)->i32 {
    if female.is_null()||male.is_null()||female==male{write_err(err,cap,"invalid paired handles");return 1;}
    let ownership=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
        Some((private_render_exclusions(&*female,female_parts,female_revisions,female_count)?,
            private_render_exclusions(&*male,male_parts,male_revisions,male_count)?))
    }));
    // Code 2 is exclusively a pre-frame ownership rejection: caller may safely
    // run the ordinary solver once. Other errors must never advance it twice.
    let Ok(Some((f,m)))=ownership else{write_err(err,cap,"GPU renderer ownership changed");return 2;};
    animation_pair_frame_impl(female,male,time,dt,state,female_motion,male_motion,err,cap,None,(&f,&m))
}

unsafe fn animation_pair_frame_impl(female:*mut OkSession,male:*mut OkSession,time:f32,dt:f32,state:*const c_char,female_motion:*const c_char,male_motion:*const c_char,err:*mut c_char,cap:i32,observer:Option<PrivateSkinObserver>,excluded:(&[usize],&[usize]))->i32 {
    // Do not create aliased mutable references from a repeated handle.
    if female.is_null()||male.is_null()||female==male||!time.is_finite()||time<0.||!dt.is_finite()||dt<0. {write_err(err,cap,"invalid paired frame input");return 1;}
    let (Some(state),Some(fm),Some(mm))=(cstr_opt(state),cstr_opt(female_motion),cstr_opt(male_motion)) else {write_err(err,cap,"invalid UTF-8 pair identity");return 1;};
    let female=&mut *female;let male=&mut *male;
    if female.sex!=1||male.sex!=0||female.game_root!=male.game_root {write_err(err,cap,"pair needs opposite roles from the same game");return 1;}
    // The second heroine of a 3P pose: set with ok_animation_pair_set_third, a third distinct session.
    let third_link=female.pair_third.clone();
    let mut third:Option<&mut OkSession>=third_link.as_ref().filter(|t|!t.session.is_null()&&!std::ptr::eq(t.session,&*female)&&!std::ptr::eq(t.session,&*male)).map(|t|&mut *t.session);
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let profile=std::env::var("OK_ANIM_PROFILE").ok().as_deref()==Some("1");let start=std::time::Instant::now();
        let setups={let _trace=crate::native_profile::Scope::new(0);crate::h_playback::validated_pair_setups(female,male,&state,&fm,&mm)?};
        let third_setup=match (&third,&third_link){(Some(_),Some(link))=>crate::h_playback::third_setup(&female.game_root,&link.motion,&state)?,_=>None};
        let swapped=third_link.as_ref().is_some_and(|l|l.swapped);
        let validated=start.elapsed();
        // Keep the established stage barriers/dispatch: an outer worker
        // transaction did not improve complete-frame measurements.
        let work=||{
        {let _trace=crate::native_profile::Scope::new(1);
        crate::h_playback::set_native_pair_parameters(female,male);
        if let Some(t)=third.as_deref_mut(){crate::h_playback::set_third_pair_parameters(female,male,t,swapped);}
        crate::session::native_parallel_work(||rayon::join(
            ||{let _trace=crate::native_profile::Scope::new(14);female.sample_paired_frame(time)},
            ||rayon::join(||{let _trace=crate::native_profile::Scope::new(14);male.sample_paired_frame(time)},
                ||if let Some(t)=third.as_deref_mut(){t.sample_paired_frame(time)})));}
        let sampled=start.elapsed();
        let contacts={let _trace=crate::native_profile::Scope::new(2);{let [f,m]=setups;crate::h_playback::apply_contacts_roles(female,male,third.as_deref_mut(),&state,[f,m,third_setup],swapped,false,true,dt)?}};
        // Studio IK once more after the contacts: MotionIK solves the whole body again and took back the knees that held
        // feet bend (one-on-one fitting of different heights keeps the taller one's feet on the floor).
        // His FK (his penis root turned toward her belly, belly_bulge::aim_penis) and hers (her body trembling as she comes,
        // OKHScene) over what the contacts set.
        // Each on its own skeleton: both at once (0.3 ms of the frame's longest path one after the other, trace 2026-11-10).
        let finish=|s:&mut OkSession|{
            if let Some(sk)=s.body_skel.as_mut() {
                let fk=!s.user_fk.is_empty()&&crate::session::apply_user_fk_locals(sk,&s.user_fk,&mut s.user_fk_ids);
                if crate::belly_bulge::apply_penis_size(sk,&mut s.penis_size)||fk {sk.rebuild_worlds();}
            }
            if !s.studio_ik.is_empty() {
                if let Some(sk)=s.body_skel.as_mut() {crate::session::apply_studio_ik(sk,&mut s.studio_ik_solver,&s.studio_ik,&s.studio_ik_rotations,&s.studio_ik_weights);}
            }
        };
        if std::env::var("OK_PAIR_FINISH_SERIAL").ok().as_deref()==Some("1") {finish(&mut *female);finish(&mut *male);}
        else {crate::session::native_parallel_work(||rayon::join(||finish(&mut *female),||finish(&mut *male)));}
        let contacted=start.elapsed();
        // Contact solving is a barrier: both sampled actors must be visible
        // to the coupled solver before either actor advances private physics.
        {let _trace=crate::native_profile::Scope::new(3);crate::session::native_parallel_work(||rayon::join(
            ||female.finish_paired_dynamics_filtered(dt,observer,excluded.0),||rayon::join(||male.finish_paired_dynamics_filtered(dt,observer.map(|o|PrivateSkinObserver{role:1,..o}),excluded.1),
                ||if let Some(t)=third.as_deref_mut(){t.finish_paired_dynamics_filtered(dt,None,&[])})));}
        if profile{eprintln!("OK animation pair validate_ms={:.3} sample_ms={:.3} contacts_ms={:.3} dynamics_ms={:.3}",validated.as_secs_f64()*1000.,(sampled-validated).as_secs_f64()*1000.,(contacted-sampled).as_secs_f64()*1000.,(start.elapsed()-contacted).as_secs_f64()*1000.);}
        // OKAnim.Profile: the whole solve on its own thread, its sampling and contacts, its dynamics.
        let total=start.elapsed();
        crate::okanim::prof::add_us(32,total.as_micros() as u64);
        crate::okanim::prof::add_us(33,(contacted-validated).as_micros() as u64);
        crate::okanim::prof::add_us(34,(total-contacted).as_micros() as u64);
        Ok::<usize,String>(contacts)
        };
        let _trace=crate::native_profile::Scope::new(24);
        work()
    }));
    match result {Ok(Ok(_))=>0,Ok(Err(message))=>{write_err(err,cap,&message);1},Err(_)=>{write_err(err,cap,"paired playback failed");1}}
}

/// The second heroine of a 3P pose: solved in the frames of the pair `female` is in, with her MotionIK `motion`; `swapped`
/// is an odd pose (the one he is with is her). A null `third` clears it, which the caller must do before closing that session.
#[no_mangle]
pub unsafe extern "C" fn ok_animation_pair_set_third(female:*mut OkSession,third:*mut OkSession,motion:*const c_char,swapped:i32)->i32 {
    if female.is_null()||female==third {return 1;}
    let female=&mut *female;
    female.pair_third=if third.is_null(){None}else{let Some(motion)=cstr_opt(motion) else{return 1;};Some(crate::h_playback::PairThird{session:third,motion,swapped:swapped!=0})};0
}

#[no_mangle]
pub unsafe extern "C" fn ok_animation_pair_frame_observed(female:*mut OkSession,male:*mut OkSession,time:f32,dt:f32,state:*const c_char,female_motion:*const c_char,male_motion:*const c_char,
    callback:PrivateSkinCallback,context:*mut std::ffi::c_void,err:*mut c_char,cap:i32)->i32 {
    let observer=PrivateSkinObserver{callback,context:context as usize,role:0};
    let result=animation_pair_frame_impl(female,male,time,dt,state,female_motion,male_motion,err,cap,Some(observer),(&[],&[]));
    if result!=0{return result;}
    // The successful paired-frame validation established distinct, non-null
    // handles. Capture their exclusive session borrows, not raw pointers,
    // across the scoped worker join (as in ok_animation_pair_frame).
    let female=&mut *female;let male=&mut *male;
    let result=std::panic::catch_unwind(std::panic::AssertUnwindSafe(||{
        crate::session::native_parallel_work(||rayon::join(
            ||female.skin_all_observed(Some(observer)),
            ||male.skin_all_observed(Some(PrivateSkinObserver{role:1,..observer}))));
    }));
    if result.is_err(){write_err(err,cap,"observed paired skin failed");return 1;}0
}

#[no_mangle]
pub unsafe extern "C" fn ok_session_open_clothes(game:*const c_char,card:*const c_char,outfit:i32,states:*const u8,out:*mut *mut OkSession,err:*mut c_char,cap:i32)->i32 {
    if states.is_null()||out.is_null(){write_err(err,cap,"missing clothing state or output");return 1;}
    *out=std::ptr::null_mut();
    let values:[u8;9]=std::slice::from_raw_parts(states,9).try_into().unwrap();
    // Every state 9: all her garment states kept, shown and hidden afterwards (clothes_states.rs).
    if values==[9;9] {let _all=crate::profile::scope(&[(crate::unity::ALL_STATES_SWITCH,Some("1"))]);return session_open(game,card,outfit,out,err,cap);}
    if values.iter().any(|v|*v>3){write_err(err,cap,"invalid clothing state");return 1;}
    let _scope=crate::unity::request_clothes_states(values);
    session_open(game,card,outfit,out,err,cap)
}

/// Whether opens keep what live edits of her need (`ok_live_face_keep`).
#[no_mangle]
pub extern "C" fn ok_live_face_keeping()->i32 {i32::from(crate::live_face::keeping())}
/// Her head and body of a card, as `ok_session_open_clothes` opens them, without hair, accessories and clothes (looks.rs).
/// `scope` 2: with her hair and accessories.
#[no_mangle]
pub unsafe extern "C" fn ok_session_open_looks(game:*const c_char,card:*const c_char,outfit:i32,states:*const u8,scope:i32,out:*mut *mut OkSession,err:*mut c_char,cap:i32)->i32 {
    let _looks=crate::looks::Scope::begin(crate::looks::Asked::of(scope)==crate::looks::Asked::WithHair);
    ok_session_open_clothes(game,card,outfit,states,out,err,cap)
}
/// Leaves in `now` (from `ok_session_open_looks`) only the parts `live` draws differently; `indices[k]` is the live index
/// of its part k. `scope`: 0 her head and body, 1 her head, 2 her hair and accessories too. The count, or -1 with the reason in `err`: she has to be loaded.
#[no_mangle]
pub unsafe extern "C" fn ok_session_look_changes(live:*const OkSession,now:*mut OkSession,scope:i32,indices:*mut i32,capacity:i32,err:*mut c_char,cap:i32)->i32 {
    let (Some(live),Some(now))=(live.as_ref(),now.as_mut()) else {write_err(err,cap,"no session");return -1;};
    match crate::looks::changes(live,now,crate::looks::Asked::of(scope)) {
        Ok(found) if found.len()<=capacity.max(0) as usize => {
            let mut at=0;
            now.parts.retain(|_|{let keep=found.iter().any(|(_,n)|*n==at);at+=1;keep});
            let mut order=found;order.sort_by_key(|(_,n)|*n);
            for (k,(l,_)) in order.iter().enumerate(){*indices.add(k)=*l as i32;}
            now.skel_export=None;
            now.rig_of=crate::looks::rig(live);
            order.len() as i32
        }
        Ok(_) => {write_err(err,cap,"more parts than asked for");-1}
        Err(e) => {write_err(err,cap,&e);-1}
    }
}
/// Those looks taken over into the session on screen.
#[no_mangle]
pub unsafe extern "C" fn ok_session_take_looks(live:*mut OkSession,now:*const OkSession,indices:*const i32,count:i32) {
    let (Some(live),Some(now))=(live.as_mut(),now.as_ref()) else {return;};
    if indices.is_null()||count<0||count as usize!=now.parts.len(){return;}
    let changed:Vec<_>=std::slice::from_raw_parts(indices,count as usize).iter().enumerate().map(|(k,l)|(*l as usize,k)).collect();
    if changed.iter().all(|(l,_)|*l<live.parts.len()){crate::looks::take(live,now,&changed);}
}

/// When `ok_session_look_changes` says no: whether only her head is another. 0: it can be put on her (`ok_session_head_keep` on
/// any thread, then `ok_session_head_take`). So can a material copied on her body or taken off it. 1: it can, and her other looks
/// are to be asked for once more after it.
#[no_mangle]
pub unsafe extern "C" fn ok_session_head_fits(live:*const OkSession,now:*mut OkSession,face_only:i32,err:*mut c_char,cap:i32)->i32 {
    let (Some(live),Some(now))=(live.as_ref(),now.as_mut()) else {write_err(err,cap,"no session");return -1;};
    match crate::looks::head_fits(live,now,face_only!=0) {Ok(())=>i32::from(now.layers.as_ref().is_some_and(|l|l.more)),Err(e)=>{write_err(err,cap,&e);-1}}
}
#[no_mangle]
pub unsafe extern "C" fn ok_session_head_keep(now:*mut OkSession,err:*mut c_char,cap:i32)->i32 {
    let Some(now)=now.as_mut() else {write_err(err,cap,"no session");return -1;};
    match crate::looks::head_keep(now) {Ok(())=>0,Err(e)=>{write_err(err,cap,&e);-1}}
}
/// `now`'s head on `live`: the new parts come last, `gone` are the numbers of those that are no more. Their count, or -1.
#[no_mangle]
pub unsafe extern "C" fn ok_session_head_take(live:*mut OkSession,now:*mut OkSession,gone:*mut i32,capacity:i32,err:*mut c_char,cap:i32)->i32 {
    let (Some(live),Some(now))=(live.as_mut(),now.as_mut()) else {write_err(err,cap,"no session");return -1;};
    if gone.is_null()||(capacity.max(0) as usize)<live.parts.len() {write_err(err,cap,"no room for the parts");return -1;}
    match crate::looks::head_take(live,now) {
        Ok(found)=>{for (k,i) in found.iter().enumerate(){*gone.add(k)=*i as i32;}found.len() as i32}
        Err(e)=>{write_err(err,cap,&e);-1}
    }
}

/// `session_open` for an OK Studio character: `status_json` is a `studio_status::StatusOverride` (tears, blush,
/// nipples, skin gloss, fluids, accessory slots); `states` (nullable) the clothing states as in `ok_session_open_clothes`.
#[no_mangle]
pub unsafe extern "C" fn ok_session_open_status(game:*const c_char,card:*const c_char,outfit:i32,states:*const u8,status_json:*const c_char,out:*mut *mut OkSession,err:*mut c_char,cap:i32)->i32 {
    if out.is_null(){write_err(err,cap,"missing output");return 1;}
    *out=std::ptr::null_mut();
    let status:crate::studio_status::StatusOverride=match serde_json::from_str(&cstr_opt(status_json).unwrap_or_else(||"{}".into())) {
        Ok(v)=>v, Err(e)=>{write_err(err,cap,&format!("character state: {e}"));return 1;}
    };
    let _status=crate::studio_status::request(status);
    if states.is_null() { return session_open(game,card,outfit,out,err,cap); }
    ok_session_open_clothes(game,card,outfit,states,out,err,cap)
}

pub(crate) unsafe extern "C" fn session_open(
    game_root_utf8: *const c_char,
    card_path_utf8: *const c_char,
    outfit: i32,
    out: *mut *mut OkSession,
    err_buf: *mut c_char,
    err_cap: i32,
) -> i32 {
    let card_for_meta = cstr_opt(card_path_utf8);
    crate::looks::step("begin");
    let run = crate::run_no_panic(|| {
        // A foreground open makes background opens (clothing variant warm-up) yield the card pack mount.
        let _foreground = crate::ForegroundOpen::begin();
        let _defer = crate::oklib::DeferCacheStore::begin();
        // Hooks inside this open (material.post_texture) name the card, whichever path opens it.
        let _card = crate::mod_forward::CardScope::new(card_for_meta.as_deref().map(std::path::Path::new));
        let game = cstr_opt(game_root_utf8).ok_or_else(|| "null game_root".to_string())?;
        let card = card_for_meta.clone();
        // Original KKS card with a base library configured: the library plus the card's zipmods.
        if let Some(card) = card.as_deref() {
            if let Some(result) = crate::oklib::open_original_card(std::path::Path::new(&game), std::path::Path::new(card), outfit) {
                if result.is_ok() { ffi_log(0, &format!("ok-extract: {card}: {}", crate::oklib::LAST_OPEN.lock().unwrap())); }
                return result;
            }
        }
        let game = crate::oklib::root_for_card(std::path::Path::new(&game), card.as_deref().map(std::path::Path::new)).to_string_lossy().into_owned();
        let library_card = card.as_deref().is_some_and(|c| crate::oklib::is_library_card(std::path::Path::new(c)));
        if game.is_empty() {
            let path = card.as_deref().ok_or("missing portable pack path")?;
            return crate::portable::load_outfit(std::path::Path::new(path),outfit);
        }
        crate::looks::step("root");
        let sess = crate::session::open(
            std::path::Path::new(&game),
            card.as_deref().map(std::path::Path::new),
            outfit,
        )?;
        if library_card && !crate::looks::only() {
            let pack = card.as_deref().and_then(|c| std::fs::read(c).ok()).is_some_and(|b| crate::oklib::png_chunk(&b, crate::oklib::PACK_CHUNK).is_some());
            ffi_log(0, &format!("ok-extract: {}: OK card from OK data only (card pack {}, models {}, zipmod data used {})",
                card.as_deref().unwrap_or_default(), if pack { "mounted" } else { "none" },
                if pack { crate::oklib::LAST_PACK_MODELS.load(std::sync::atomic::Ordering::Relaxed) } else { 0 }, crate::gamefs::fallback_used()));
        }
        Ok(sess)
    });
    match run {
        Ok(mut sess) => {
            crate::looks::step("opened");
            // Her belly bulge targets (belly_bulge.rs), on every way a body opens: original cards, OK cards, packs.
            if !crate::looks::only() { crate::belly_bulge::add(&mut sess); }
            sess.card_path = card_for_meta.as_deref().map(std::path::PathBuf::from);
            crate::live_face::attach(&mut sess);
            crate::looks::step("attached");
            if !sess.shoe_meta_known {
                if let Some(cp) = card_for_meta.as_deref() {
                    crate::mmdd::populate_session_shoe_meta(&mut sess, std::path::Path::new(cp), outfit);
                }
            }
            crate::looks::step("shoes"); crate::looks::done();
            if out.is_null() {
                write_err(err_buf, err_cap, "null out");
                return 1;
            }
            unsafe { *out = Box::into_raw(Box::new(sess)) };
            0
        }
        Err(e) => {
            ffi_log(2, &e);
            write_err(err_buf, err_cap, &e);
            1
        }
    }
}

/// 1 when the session reads the game installation (game mode), 0 when it holds everything itself
/// (portable packs and sessions built from the OK base library).
#[no_mangle]
pub unsafe extern "C" fn ok_session_has_game_root(s: *mut OkSession) -> i32 {
    sess_ref(s).map_or(0, |s| (!s.game_root.as_os_str().is_empty()) as i32)
}

pub(crate) unsafe extern "C" fn session_free(s: *mut OkSession) {
    if !s.is_null() {
        crate::squeeze::forget(s as usize);
        drop(Box::from_raw(s));
    }
}

unsafe fn sess_ref<'a>(s: *mut OkSession) -> Option<&'a mut OkSession> {
    if s.is_null() {
        None
    } else {
        Some(&mut *s)
    }
}

pub(crate) unsafe extern "C" fn part_count(s: *mut OkSession) -> i32 {
    sess_ref(s).map(|x| x.parts.len() as i32).unwrap_or(0)
}

pub(crate) unsafe extern "C" fn part_at(s: *mut OkSession, i: i32, out: *mut OkMeshView) -> i32 {
    if out.is_null() {
        return 1;
    }
    let Some(sess) = sess_ref(s) else {
        return 1;
    };
    let idx = i as usize;
    let (rest_ptr, ref_normal_ptr, ref_tangent_ptr, export_idx) = match sess.skel_export.as_ref() {
        Some(ex) => {
            let rp = ex
                .part_rest
                .get(idx)
                .filter(|v| !v.is_empty())
                .map(|v| v.as_ptr() as *const f32)
                .unwrap_or(ptr::null());
            let rn = ex.part_ref_normals.get(idx).filter(|v| !v.is_empty())
                .map(|v| v.as_ptr() as *const f32).unwrap_or(ptr::null());
            let rt = ex.part_ref_tangents.get(idx).filter(|v| !v.is_empty())
                .map(|v| v.as_ptr() as *const f32).unwrap_or(ptr::null());
            let bi = ex
                .part_bone_idx
                .get(idx)
                .filter(|v| !v.is_empty())
                .map(|v| v.as_ptr() as *const u16);
            (rp, rn, rt, bi)
        }
        None => (ptr::null(), ptr::null(), ptr::null(), None),
    };
    let Some(p) = sess.parts.get(idx) else {
        return 1;
    };
    // `OK_TEXABI=1`: the body `_NormalMap` as it crosses the ABI (the `normal_map` field below), hashed the same
    // way over the same range as `clothes_texture::note_normal_map`, which prints where the stored PNG is made.
    // Equal hashes mean nothing between those two points rewrote the picture -- on every path, including the ones
    // no file-name scan would think to cover. Unequal means the bytes UE samples are not the bytes that dump
    // described, and then a per-column sweep of the dumped PNG says nothing about what UE got.
    // The two landings do not even cross here the same way: this is a pushed struct field, while the matcap slot
    // is pulled by name in `ok_part_shader_texture`. Both are printed, because "the delivered bytes" has two
    // addresses, and the dump at production is neither of them.
    if crate::profile::var("OK_TEXABI").is_ok() {
        let shown = |b: &Option<Vec<u8>>| b.as_ref()
            .map(|v| format!("bytes={} fnv={:016x}", v.len(), crate::clothes_texture::png_fnv(v)))
            .unwrap_or_else(|| "absent".to_owned());
        // `shader_keys` is the denominator: it makes "no matcap normal pulled" a reading rather than an
        // instrument pointed at the wrong field, and it is listed so a missing key is visible here too.
        crate::profile::line(format!(
            "OKTEXABI-PUSH {idx} role={} name={} normal_map[{}] png[{}] shader_keys={} keys={:?}",
            p.role, p.name, shown(&p.normal_map), shown(&p.png), p.shader_textures.len(),
            p.shader_textures.keys().collect::<Vec<_>>()));
    }
    // **What crosses the ABI on the path the reader actually uses**, `OK_PART_NORMALS=1`. The family that draws
    // eyeline, kage and mayuge shades only through `N·L` into `_RampG` (`ForgeEyeWhiteLodProgram.inl:33-42`), so
    // a part arriving with null or single-direction normals is uniform by construction, and the CLI's OBJ writes
    // no `vn` at all, so the shoot cannot tell those apart from its side.
    //
    // **`delivered=` is read off the branch below, not copied from the other path**: here the condition is
    // `p.normals.is_empty()`, with **no count check** -- so a normals array that disagrees with `n_verts` is
    // still sent, which is a different hazard and gets its own `count=` field. (The skin-palette path nulls on
    // `len() != n`; printing that judgement here would state something this path never does.)
    if std::env::var_os("OK_PART_NORMALS").is_some() {
        let (spread, dirs) = crate::material_editor::normal_spread(&p.normals);
        crate::profile::say_once(format!(
            "ok-extract: PART-NORMALS part={} role={} verts={} normals={} delivered={} count={} \
             spread={spread:.1}deg dirs={dirs}",
            p.name, p.role, p.positions.len(), p.normals.len(),
            if p.normals.is_empty() { "empty (null)" } else { "sent" },
            if p.normals.len() == p.positions.len() { "matches" } else { "MISMATCH" }));
    }
    // **The delivered end of the forehead question** (`OK_FACE_NORMALS=1`), the same two regions the extract
    // prints as `as_emitted`. Only the head: the question is the face's forehead against its own cheek.
    if p.role == "head" {
        crate::material_editor::report_face_normal_regions(
            &p.name, "as_delivered", &p.positions, &p.normals);
    }
    // **The kage's delivered end**, the one the ring is actually drawn from. The configured ramp is a hard step
    // at u=0.5, so for this family the drawn *extent* is exactly the set of vertices with `N·L < 0.5` -- and the
    // normals are transformed between the part being prepared and the view being handed over, so the split read
    // at the prepare end (`extract.rs`, `stage=as_prepared`) is not a claim about this one. Two ends, because
    // "we compute the right extent" and "we deliver the right extent" have different fixes.
    {
        let n = p.name.to_ascii_lowercase();
        let wanted = n.contains("kage")
            || (std::env::var_os("OK_FACE_NORMALS").is_some()
                && (n.contains("mayuge") || p.role == "body" || p.role == "head"));
        // The kage unconditionally: it is the part whose extent the ramp's step actually governs, and one line
        // is what lets a shoot's own log say whether the extent we delivered is the extent we computed.
        if wanted {
            crate::material_editor::report_ndotl_split(&p.name, "as_delivered", &p.normals);
            crate::material_editor::report_ndotl_windows(&p.name, "as_delivered", &p.positions, &p.normals);
        }
    }
    // **The delivered line-pass flag, on the boundary the reader actually crosses.** The extract prints what it
    // *wrote* (`body line pass ... stage=as_written_here`), and that answers "what did we compute", never "what
    // did the material get" -- which is how a fix can look landed while every body MID still reads 1 (B line,
    // 2026-12-11). Everything in between is accounted for by reading: `SessionPart::from_mesh` takes the
    // material's `_linetexon` (absent -> 1), the view copies the part's field, `OKDescribeRuntimeMaterialPart`
    // sends it as `_LineTexOn`, and the C++ binding turns that into `_linetexon` (asserted by
    // `OpenKoikatsu.Runtime.LineTexOn.Delivery`, both arms). So this is the one number none of those can
    // explain away: whatever reaches here is what the material is built from.
    //
    // Always on for body and head, like the detail-scale line: absence is the interesting case on skin, and a
    // diagnostic that needs an environment variable is one nobody has set when the surprise arrives. An OK card
    // replays recorded answers, so a card converted before a fix still carries the old value -- that is exactly
    // the difference this line makes visible, because it prints per open, not per conversion.
    if p.role == "body" || p.role == "head" {
        crate::profile::line(format!(
            "ok-extract: line pass delivered role={} part={} line_tex_on={:.3} stage=as_delivered",
            p.role, p.name, p.line_tex_on));
    }
    *out = OkMeshView {
        role: p.role_c.as_ptr(),
        name: p.name_c.as_ptr(),
        positions: p.positions.as_ptr() as *const f32,
        n_verts: p.positions.len() as i32,
        normals: if p.normals.is_empty() {
            ptr::null()
        } else {
            p.normals.as_ptr() as *const f32
        },
        indices: p.indices.as_ptr(),
        n_idx: p.indices.len() as i32,
        uvs: if p.uvs.is_empty() {
            ptr::null()
        } else {
            p.uvs.as_ptr() as *const f32
        },
        weights: if p.weights.is_empty() {
            ptr::null()
        } else {
            p.weights.as_ptr() as *const f32
        },
        bone_idx: export_idx.unwrap_or_else(|| {
            if p.bone_idx.is_empty() {
                ptr::null()
            } else {
                p.bone_idx.as_ptr() as *const u16
            }
        }),
        png: p.png.as_ref().map(|b| b.as_ptr()).unwrap_or(ptr::null()),
        png_len: p.png.as_ref().map(|b| b.len() as i32).unwrap_or(0),
        alpha_mask: p.alpha_mask.as_ref().map(|b| b.as_ptr()).unwrap_or(ptr::null()),
        alpha_mask_len: p.alpha_mask.as_ref().map(|b| b.len() as i32).unwrap_or(0),
        hair_gloss: p
            .hair_gloss
            .as_ref()
            .map(|b| b.as_ptr())
            .unwrap_or(ptr::null()),
        hair_gloss_len: p.hair_gloss.as_ref().map(|b| b.len() as i32).unwrap_or(0),
        detail_mask: p.detail_mask.as_ref().map(|b| b.as_ptr()).unwrap_or(ptr::null()),
        detail_mask_len: p.detail_mask.as_ref().map(|b| b.len() as i32).unwrap_or(0),
        line_mask: p.line_mask.as_ref().map(|b| b.as_ptr()).unwrap_or(ptr::null()),
        line_mask_len: p.line_mask.as_ref().map(|b| b.len() as i32).unwrap_or(0),
        normal_map: p.normal_map.as_ref().map(|b| b.as_ptr()).unwrap_or(ptr::null()),
        normal_map_len: p.normal_map.as_ref().map(|b| b.len() as i32).unwrap_or(0),
        normal_mask: p.normal_mask.as_ref().map(|b| b.as_ptr()).unwrap_or(ptr::null()),
        normal_mask_len: p.normal_mask.as_ref().map(|b| b.len() as i32).unwrap_or(0),
        ramp_png: sess.ramp_png.as_ref().map(|b| b.as_ptr()).unwrap_or(ptr::null()),
        ramp_png_len: sess.ramp_png.as_ref().map(|b| b.len() as i32).unwrap_or(0),
        shadow_depth: sess.shadow_depth,
        line_width: sess.line_width,
        line_depth: sess.line_depth,
        kano_ver_shift: sess.kano_ver_shift,
        blend: p.blend_c.as_ptr(),
        unlit: if p.unlit { 1 } else { 0 },
        uv2: if p.uv2.is_empty() {
            ptr::null()
        } else {
            p.uv2.as_ptr() as *const f32
        },
        uv4: if p.uv4.is_empty() {
            ptr::null()
        } else {
            p.uv4.as_ptr() as *const f32
        },
        overtex_png: p
            .overtex_png
            .as_ref()
            .map(|b| b.as_ptr())
            .unwrap_or(ptr::null()),
        overtex_png_len: p.overtex_png.as_ref().map(|b| b.len() as i32).unwrap_or(0),
        overcolor: p.draw_overlay_color(0),
        shadow_color: p.shadow_color,
        line_color: p.line_color,
        shadow_extend: p.shadow_extend,
        shadow_extend_another: p.shadow_extend_another,
        main_tex_st: p.main_tex_st,
        alpha_mask_st: p.alpha_mask_st,
        normal_map_st: p.normal_map_st,
        normal_mask_st: p.normal_mask_st,
        detail_mask_st: p.detail_mask_st,
        line_mask_st: p.line_mask_st,
        normal_detail_scale: p.normal_detail_scale,
        face_normal: p.face_normal,
        face_shadow: p.face_shadow,
        line_tex_on: p.line_tex_on,
        hair_gloss_st: p.hair_gloss_st,
        spec_height: p.spec_height,
        specular_power: p.specular_power,
        specular_power_nail: p.specular_power_nail,
        specular_color: p.specular_color,
        no_tex_specular: p.no_tex_specular,
        metallic: p.metallic,
        smoothness: p.smoothness,
        shader_kind: p.shader_kind as i32,
        rest_positions: rest_ptr,
        parent_bone: if p.parent_c.as_bytes().is_empty() {
            ptr::null()
        } else {
            p.parent_c.as_ptr()
        },
        rigid_follow_bone: if p.rigid_follow_c.as_bytes().is_empty() {
            ptr::null()
        } else {
            p.rigid_follow_c.as_ptr()
        },
        skel_kind: p.skel_kind as i32,
        rest_tangents: if p.skel_kind==4 && p.rest_tangents.len()==p.positions.len() {
            p.rest_tangents.as_ptr() as *const f32
        } else if !ref_tangent_ptr.is_null() {
            ref_tangent_ptr
        } else if p.rest_tangents.len() == p.rest_positions.len() {
            p.rest_tangents.as_ptr() as *const f32
        } else {
            ptr::null()
        },
        reference_normals: ref_normal_ptr,
        uv3: if p.uv3.len() == p.positions.len() { p.uv3.as_ptr() as *const f32 } else { ptr::null() },
        vertex_colors: if p.vertex_colors.len() == p.positions.len() { p.vertex_colors.as_ptr() as *const u8 } else { ptr::null() },
        overtex2_png: p.overtex2_png.as_ref().map(|b| b.as_ptr()).unwrap_or(ptr::null()),
        overtex2_png_len: p.overtex2_png.as_ref().map(|b| b.len() as i32).unwrap_or(0),
        overcolor2: p.draw_overlay_color(1),
        nip_size: p.nip_size,
        nip_specular: p.nip_specular,
        nip_toggle: p.nip_toggle,
        tex1_mask: p.tex1_mask,
        texcoord2_st: p.texcoord2_st,
        texcoord3_st: p.texcoord3_st,
        normal_detail: p.normal_detail.as_ref().map(|b| b.as_ptr()).unwrap_or(ptr::null()),
        normal_detail_len: p.normal_detail.as_ref().map(|b| b.len() as i32).unwrap_or(0),
        normal_detail_st: p.normal_detail_st,
        render_visible: p.render_visible as i32,
        item_draw: p.item_draw.as_ref().map(|m| m.color_count as i32).unwrap_or(0),
        item_colors: p.item_draw.as_ref().map(|m| m.colors).unwrap_or([[1.0; 4]; 4]),
        color_mask: p.item_draw.as_ref().and_then(|m| m.color_mask.as_ref()).map(|b| b.as_ptr()).unwrap_or(ptr::null()),
        color_mask_len: p.item_draw.as_ref().and_then(|m| m.color_mask.as_ref()).map(|b| b.len() as i32).unwrap_or(0),
        color_mask_st: p.item_draw.as_ref().map(|m| m.color_mask_st).unwrap_or([1.0, 1.0, 0.0, 0.0]),
        skin_line_width: p.skin_line_width,
        eye_draw:p.eye_draw.as_ref().map_or(0,|d|d.kind),
        eye_textures:std::array::from_fn(|i|p.eye_draw.as_ref().and_then(|d|d.textures[i].as_ref()).map_or(ptr::null(),|b|b.as_ptr())),
        eye_texture_lens:std::array::from_fn(|i|p.eye_draw.as_ref().and_then(|d|d.textures[i].as_ref()).map_or(0,|b|b.len() as i32)),
        eye_colors:p.eye_draw.as_ref().map_or([[1.;4];2],|d|d.colors),
        eye_rotations:p.eye_draw.as_ref().map_or([0.,0.5,0.5],|d|d.rotations),
        eye_color:p.eye_draw.as_ref().map_or([1.;4],|d|d.color),
        eye_highlight:p.eye_draw.as_ref().map_or(0.,|d|d.enabled),
        eye_sample_uvs:p.eye_draw.as_ref().map_or(ptr::null(),|d|d.sample_uvs.as_ptr() as *const f32),
        draw_layer: p.draw_layer as i32,
    };
    0
}

pub(crate) unsafe extern "C" fn skel_bone_count(s: *mut OkSession) -> i32 {
    let Some(sess) = sess_ref(s) else {
        return 0;
    };
    sess.ensure_skel_export().bones.len() as i32
}

pub(crate) unsafe extern "C" fn skel_bone_at(
    s: *mut OkSession,
    i: i32,
    out: *mut OkBoneView,
) -> i32 {
    if out.is_null() {
        return 1;
    }
    let Some(sess) = sess_ref(s) else {
        return 1;
    };
    let ex = sess.ensure_skel_export();
    let Some(b) = ex.bones.get(i as usize) else {
        return 1;
    };
    *out = OkBoneView {
        name: b.name_c.as_ptr(),
        parent: b.parent,
        rest_pos: b.rest_pos,
        rest_rot: b.rest_rot,
        rest_scl: b.rest_scl,
        pose_pos: b.pose_pos,
        pose_rot: b.pose_rot,
        pose_scl: b.pose_scl,
        layer: b.layer as i32,
    };
    0
}

pub(crate) unsafe extern "C" fn morph_count(s: *mut OkSession, part: i32) -> i32 {
    sess_ref(s)
        .and_then(|x| x.parts.get(part as usize))
        .map(|p| p.blend_shapes.len() as i32)
        .unwrap_or(0)
}

pub(crate) unsafe extern "C" fn morph_at(
    s: *mut OkSession,
    part: i32,
    morph: i32,
    out: *mut OkMorphView,
) -> i32 {
    if out.is_null() {
        return 1;
    }
    if crate::profile::var("OK_GPU_SKIN").ok().as_deref()!=Some("1") {
        let transformed=sess_ref(s).and_then(|session| {
            let part=session.parts.get(part as usize)?;
            if part.role!="body" || part.skel_kind!=1{return None;}
            crate::skel_export::body_morph_to_pose(session,part,morph as usize)
        });
        if let Some(deltas)=transformed {
            if let Some(part)=sess_ref(s).and_then(|session|session.parts.get_mut(part as usize)) {
                if let Some(target)=part.morph_dxyz.get_mut(morph as usize){*target=deltas;}
            }
        }
    }
    let Some(session) = sess_ref(s) else { return 1; };
    let gpu = crate::profile::var("OK_GPU_SKIN").ok().as_deref() == Some("1");
    if gpu { session.ensure_skel_export(); }
    let Some(p) = session.parts.get(part as usize) else {
        return 1;
    };
    let i = morph as usize;
    let Some((name, _)) = p.blend_shapes.get(i) else {
        return 1;
    };
    let idx = p.morph_idx.get(i);
    let dxyz = if gpu { session.skel_export.as_ref().and_then(|e| e.part_morphs.get(part as usize)).and_then(|m| m.get(i)) } else { p.morph_dxyz.get(i) };
    let n = idx.map(|v| v.len()).unwrap_or(0) as i32;
    *out = OkMorphView {
        name: name.as_ptr(),
        indices: idx.map(|v| v.as_ptr()).unwrap_or(ptr::null()),
        deltas: dxyz.map(|v| v.as_ptr()).unwrap_or(ptr::null()),
        n,
    };
    0
}

fn face_patterns(p:&crate::session::SessionPart,control:i32)->Option<&[(i32,i32)]> {
    match control {0=>Some(&p.mouth_patterns),1=>Some(&p.eye_patterns),2=>Some(&p.eyebrow_patterns),_=>None}
}
pub(crate) unsafe extern "C" fn face_pattern_count(s:*mut OkSession,part:i32,control:i32)->i32 {
    sess_ref(s).and_then(|s|s.parts.get(part as usize)).and_then(|p|face_patterns(p,control)).map_or(0,|p|p.len() as i32)
}
pub(crate) unsafe extern "C" fn face_pair(s:*mut OkSession,part:i32,control:i32,pattern:i32,close:*mut i32,open:*mut i32)->i32 {
    if close.is_null() || open.is_null() {return 1;}
    let Some(&(c,o))=sess_ref(s).and_then(|s|s.parts.get(part as usize)).and_then(|p|face_patterns(p,control))
        .and_then(|p|p.get(pattern as usize)) else{return 1;};
    *close=c;*open=o;0
}
pub(crate) unsafe extern "C" fn face_baseline_weight(s:*mut OkSession,part:i32,morph:i32)->f32 {
    sess_ref(s).and_then(|s|s.parts.get(part as usize)).and_then(|p|p.face_baseline_weights.get(morph as usize)).copied().unwrap_or(0.)
}
pub(crate) unsafe extern "C" fn face_default_rate(s:*mut OkSession,control:i32)->f32 {
    if !(1..=2).contains(&control) {return 0.;}
    sess_ref(s).and_then(|s|s.parts.iter().find(|p|!p.eye_patterns.is_empty() || !p.eyebrow_patterns.is_empty()))
        .map_or(if control==1 {0.92} else {1.},|p|p.face_default_rates[control as usize-1])
}
pub(crate) unsafe extern "C" fn face_runtime_setting(s:*mut OkSession,setting:i32)->f32 {
    let defaults=[30.,0.15,1.,1.,0.,0.,-0.1,-0.1,0.1,0.3,0.1,0.];
    if !(0..12).contains(&setting) {return 0.;}
    sess_ref(s).and_then(|s|s.parts.iter().find(|p|!p.eye_patterns.is_empty() || !p.eyebrow_patterns.is_empty()))
        .map_or(defaults[setting as usize],|p|p.face_runtime_settings[setting as usize])
}

pub(crate) unsafe extern "C" fn eye_material_setting(s:*mut OkSession,part:i32,setting:i32)->f32 {
    let runtime=sess_ref(s).and_then(|s|s.parts.get(part as usize)).and_then(|p|p.iris_runtime.as_ref());
    if setting==-1 {return if runtime.is_some() {1.}else{0.};}
    runtime.and_then(|r|r.settings.get(setting as usize)).copied().unwrap_or(0.)
}
pub(crate) unsafe extern "C" fn set_eye_gaze(s:*mut OkSession,left:f32,right:f32,vertical:f32)->i32 {
    let Some(session)=sess_ref(s) else{return 1;};
    if session.set_eye_gaze_rates(left,right,vertical) {0} else {1}
}
unsafe extern "C" fn eye_look_pattern_count(s:*mut OkSession)->i32 {
    sess_ref(s).and_then(|s|s.eye_look_config.as_ref()).map_or(0,|c|c.patterns.len() as i32)
}
unsafe extern "C" fn step_eye_look(s:*mut OkSession,x:f32,y:f32,z:f32,pattern:i32,dt:f32,enabled:i32,out:*mut f32)->i32 {
    if out.is_null()||pattern<0 {return 1;}
    let Some(session)=sess_ref(s) else{return 1;};
    let Some(rates)=session.step_eye_look([x,y,z],pattern as usize,dt,enabled!=0) else{
        let detail=session.eye_look_config.as_ref().map(|c| {
            let names=std::iter::once(c.root.as_str()).chain(std::iter::once(c.center.as_str())).chain(c.eyes.iter().map(|e|e.name.as_str()));
            let references=names.map(|name| {
                let tf=session.head_skel.as_ref().and_then(|h|h.tfs.values().find(|t|t.name==name));
                format!("{name}:{} parent={}",tf.is_some(),tf.and_then(|t|t.parent).and_then(|id|session.head_skel.as_ref()?.tfs.get(&id)).map_or("missing",|p|p.name.as_str()))
            }).collect::<Vec<_>>();
            format!("basis={} init={} references={references:?}",crate::eye_look::Basis::from_session(session,c).is_some(),crate::eye_look::Runtime::from_session(session,c).is_some())
        });
        ffi_log(1,&format!("EyeLook source rejected pattern={pattern} dt={dt} head={} body={} body_head={} {detail:?}",session.head_skel.is_some(),session.body_skel.is_some(),session.body_skel.as_ref().is_some_and(|b|b.tfs.values().any(|t|t.name=="cf_s_head"))));
        return 1;
    };
    std::ptr::copy_nonoverlapping(rates.as_ptr(),out,3);
    set_eye_gaze(s,rates[0],rates[1],rates[2])
}

pub(crate) unsafe extern "C" fn mouth_pair(
    s: *mut OkSession, part: i32, pattern: i32, close: *mut i32, open: *mut i32,
) -> i32 {
    if close.is_null() || open.is_null() { return 1; }
    let Some(pair) = sess_ref(s)
        .and_then(|x| x.parts.get(part as usize))
        .and_then(|p| p.mouth_patterns.get(pattern as usize)) else { return 1; };
    *close = pair.0;
    *open = pair.1;
    0
}

pub(crate) unsafe extern "C" fn mouth_pattern_count(s: *mut OkSession, part: i32) -> i32 {
    sess_ref(s)
        .and_then(|x| x.parts.get(part as usize))
        .map(|p| p.mouth_patterns.len() as i32)
        .unwrap_or(0)
}

pub(crate) unsafe extern "C" fn apply_anim_time(s: *mut OkSession, t: f32) -> i32 {
    let Some(sess) = sess_ref(s) else {
        return 1;
    };
    sess.apply_anim_time(t);
    0
}

pub(crate) unsafe extern "C" fn apply_anim_frame(s: *mut OkSession, t: f32, dt: f32) -> i32 {
    if !t.is_finite() || !dt.is_finite() || dt < 0.0 { return 1; }
    let Some(sess) = sess_ref(s) else { return 1; };
    if std::env::var("OK_ANIM_PROFILE").ok().as_deref()==Some("1") {
        let start=std::time::Instant::now();sess.sample_paired_frame(t);let sampled=start.elapsed();
        sess.finish_paired_dynamics(dt);
        eprintln!("OK animation native sample_ms={:.3} dynamics_ms={:.3}",sampled.as_secs_f64()*1000.,start.elapsed().as_secs_f64()*1000.-sampled.as_secs_f64()*1000.);
    }else{sess.apply_anim_frame(t, dt);}
    0
}

pub(crate) unsafe extern "C" fn anim_duration(s: *mut OkSession) -> f32 {
    sess_ref(s).map(|x| x.anim_duration()).unwrap_or(1.0)
}

pub(crate) unsafe extern "C" fn anim_looping(s: *mut OkSession) -> i32 {
    sess_ref(s).map(|x| crate::anim::clip_looping(&x.game_root, &x.anim_clip) as i32).unwrap_or(0)
}

pub(crate) unsafe extern "C" fn hand_shape_count(s: *mut OkSession) -> i32 {
    sess_ref(s).map(|x| x.hand_shapes.count() as i32).unwrap_or(0)
}

pub(crate) unsafe extern "C" fn set_hand_shape(s: *mut OkSession, side: i32, enabled: i32, a: i32, b: i32, blend: f32) -> i32 {
    if !(0..=1).contains(&side) || !(0..=1).contains(&enabled) || a < 0 || b < 0 { return 1; }
    let Some(sess) = sess_ref(s) else { return 1; };
    if sess.set_hand_shape(side as usize, enabled != 0, a as usize, b as usize, blend) { 0 } else { 1 }
}

pub(crate) unsafe extern "C" fn clip_count(s: *mut OkSession) -> i32 {
    sess_ref(s).map(|x| crate::anim::clip_names(&x.game_root).len() as i32).unwrap_or(0)
}

pub(crate) unsafe extern "C" fn clip_name(s: *mut OkSession, index: i32, out: *mut c_char, cap: i32) -> i32 {
    if out.is_null() || cap <= 0 || index < 0 { return 1; }
    let Some(sess) = sess_ref(s) else { return 1; };
    let names = crate::anim::clip_names(&sess.game_root);
    let Some(name) = names.get(index as usize) else { return 1; };
    if name.len() >= cap as usize { return 1; }
    std::ptr::copy_nonoverlapping(name.as_ptr(), out as *mut u8, name.len());
    *out.add(name.len()) = 0;
    0
}

pub(crate) unsafe extern "C" fn set_anim_clip(s: *mut OkSession, name: *const c_char) -> i32 {
    if name.is_null() { return 1; }
    let Some(sess) = sess_ref(s) else { return 1; };
    let Ok(name) = std::ffi::CStr::from_ptr(name).to_str() else { return 1; };
    if !crate::anim::selectable_clip(&sess.game_root, name) { return 1; }
    sess.anim_clip = name.to_string();
    sess.anim_parameters.clear();
    if crate::anim::clip_expression_bone_mode(&sess.game_root,name,sess.anim_scene_mode) {
        // OCIChar.LoadAnime checks the full controller, preferring height1
        // even when only height is referenced by the selected state.
        if let Some(parameter)=crate::anim::studio_height_parameter(&sess.game_root,name) {
            sess.anim_parameters.insert(parameter,sess.shape_body.first().copied().unwrap_or(0.5));
        }
    }
    sess.anim_time = 0.0;
    sess.reset_anim_clock();
    sess.pv_mask=15;
    // Animator.Play/controller switching does not recreate or re-enable the
    // character's DynamicBone components. Keep their particle history; shape,
    // clothes and collider changes retain their explicit reset paths.
    0
}

pub(crate) unsafe extern "C" fn set_studio_animation(s:*mut OkSession,name:*const c_char,is_h:i32,
    height:f32,breast:f32,is_motion:i32,motion:f32)->i32 {
    set_studio_animation_profile(s,name,is_h,height,breast,is_motion,motion,c"".as_ptr(),c"".as_ptr())
}
pub(crate) unsafe extern "C" fn set_studio_animation_profile(s:*mut OkSession,name:*const c_char,is_h:i32,
    height:f32,breast:f32,is_motion:i32,motion:f32,yure_source:*const c_char,yure_owner:*const c_char)->i32 {
    set_studio_animation_pv_profile(s,name,is_h,height,breast,is_motion,motion,yure_source,yure_owner,15)
}
pub(crate) unsafe extern "C" fn set_studio_animation_pv_profile(s:*mut OkSession,name:*const c_char,is_h:i32,
    height:f32,breast:f32,is_motion:i32,motion:f32,yure_source:*const c_char,yure_owner:*const c_char,pv_mask:i32)->i32 {
    if !(0..=15).contains(&pv_mask) {return 1;}
    if name.is_null() || !(0..=1).contains(&is_h) || !(0..=1).contains(&is_motion) {return 1;}
    let Some(sess)=sess_ref(s) else {return 1;};
    let Ok(name)=std::ffi::CStr::from_ptr(name).to_str() else {return 1;};
    let profile=std::env::var("OK_MENU_PROFILE").ok().as_deref()==Some("1");let start=std::time::Instant::now();
    let Some(values)=crate::anim::studio_parameters(&sess.game_root,name,sess.shape_body.first().copied().unwrap_or(0.5),
        sess.shape_body.get(4).copied().unwrap_or(0.5),is_h==1,[height,breast],(is_motion==1).then_some(motion)) else {return 1;};
    let parameters_done=std::time::Instant::now();
    if yure_source.is_null()||yure_owner.is_null() {return 1;}
    let (Ok(source),Ok(owner))=(std::ffi::CStr::from_ptr(yure_source).to_str(),std::ffi::CStr::from_ptr(yure_owner).to_str()) else {return 1;};
    let policy=if is_h==1 {match crate::anim::yure::load(&sess.game_root,name,source,owner) {Ok(p)=>Some(p),Err(_)=>return 1,}} else {None};
    let yure_done=std::time::Instant::now();
    if let Some(policy)=policy {sess.set_yure_policy(policy);}
    sess.anim_clip=name.into();sess.anim_parameters=values;sess.anim_scene_mode=4;sess.anim_time=0.;sess.reset_anim_clock();
    sess.pv_mask=if is_h==1 {pv_mask as u8} else {15};
    if profile {eprintln!("ok-extract: Studio init parameters_ms={:.3} yure_ms={:.3} commit_ms={:.3}",parameters_done.duration_since(start).as_secs_f64()*1000.,yure_done.duration_since(parameters_done).as_secs_f64()*1000.,yure_done.elapsed().as_secs_f64()*1000.);}
    // OCIChar.LoadAnime changes Animator state/parameters, not accessory
    // component lifetime. Keep their warm rig/particles as set_anim_clip does.
    0
}

pub(crate) unsafe extern "C" fn set_studio_pv(s:*mut OkSession,mask:i32,fk:i32)->i32 {
    if !(0..=15).contains(&mask)||!(0..=1).contains(&fk) {return 1;}
    let Some(s)=sess_ref(s) else {return 1;};s.pv_mask=mask as u8;s.pv_fk=fk==1;0
}
pub(crate) unsafe extern "C" fn studio_pv_flag(s:*mut OkSession,index:i32)->i32 {
    let Some(s)=sess_ref(s) else {return -1;};
    if !(0..=3).contains(&index) {return -1;}((s.pv_mask&(1<<index))!=0&&!s.pv_fk&&s.user_fk.is_empty()) as i32
}
pub(crate) unsafe extern "C" fn studio_pv_bone(s:*mut OkSession,index:i32,source:i32)->i32 {
    let Some(s)=sess_ref(s) else {return -1;};if !(0..=3).contains(&index)||!(0..=1).contains(&source) {return -1;}
    s.ensure_skel_export();
    let Some(path)=s.pv_config.as_ref().and_then(|c|c.pairs.get(index as usize)).map(|p|&p[if source==1 {0}else{1}]) else {return -1;};
    let Some(sk)=s.body_skel.as_ref() else {return -1;};let Some(id)=crate::pv::resolve(sk,path) else {return -1;};
    s.skel_export.as_ref().and_then(|e|e.bones.iter().position(|b|b.name==sk.tfs[&id].name&&!b.pose_locked)).map_or(-1,|i|i as i32)
}

pub(crate) unsafe extern "C" fn anim_float_count(s:*mut OkSession)->i32 {
    let Some(sess)=sess_ref(s) else {return 0;};
    crate::anim::animation_float_parameters(&sess.game_root,&sess.anim_clip).len() as i32
}
pub(crate) unsafe extern "C" fn studio_yure_flag(s:*mut OkSession,index:i32)->i32 {
    let Some(s)=sess_ref(s) else {return -1;};let p=s.yure_policy.unwrap_or_default();
    match index {0..=3=>p.active[index as usize] as i32,4..=21=>p.shapes[(index as usize-4)/9][(index as usize-4)%9] as i32,_=>-1}
}
pub(crate) unsafe extern "C" fn anim_float_at(s:*mut OkSession,index:i32,out:*mut c_char,cap:i32,ranges:*mut f32)->i32 {
    if index<0||cap<=0||out.is_null()||ranges.is_null() {return 1;}
    let Some(sess)=sess_ref(s) else {return 1;};
    let entries=crate::anim::animation_float_parameters(&sess.game_root,&sess.anim_clip);
    let Some(p)=entries.get(index as usize) else {return 1;};
    if p.name.len()>=cap as usize {return 1;}
    std::ptr::copy_nonoverlapping(p.name.as_ptr(),out as *mut u8,p.name.len());*out.add(p.name.len())=0;
    *ranges=sess.anim_parameters.get(&p.name).copied().unwrap_or(p.default);*ranges.add(1)=p.min;*ranges.add(2)=p.max;0
}
pub(crate) unsafe extern "C" fn set_anim_float(s:*mut OkSession,name:*const c_char,value:f32)->i32 {
    if name.is_null() {return 1;}
    let Some(sess)=sess_ref(s) else {return 1;};
    let Ok(name)=std::ffi::CStr::from_ptr(name).to_str() else {return 1;};
    if sess.set_anim_float(name,value) {0} else {1}
}

// Additive exports keep the existing OkRustBindings allocation/layout intact.
#[repr(C)]
pub struct OkTextureSettings {
    pub filter: i32,
    pub wrap_u: i32,
    pub wrap_v: i32,
    pub srgb: i32,
    pub mip_policy: i32,
}

/// Additive ABI: draw pass availability survives session caching.
#[no_mangle]
pub unsafe extern "C" fn ok_part_outline_enabled(s: *mut OkSession, index: i32) -> i32 {
    if index < 0 { return -1; }
    let Some(s) = sess_ref(s) else { return -1; };
    s.parts.get(index as usize).map_or(-1, |p| i32::from(p.source_outline_enabled))
}

/// Shader keywords choose compile-time branches independently of float values.
#[no_mangle]
pub unsafe extern "C" fn ok_part_material_keyword(s:*mut OkSession,index:i32,keyword:*const c_char)->i32 {
    if index<0 || keyword.is_null() { return -1; }
    let Some(s)=sess_ref(s) else{return -1;};
    let Ok(name)=CStr::from_ptr(keyword).to_str() else{return -1;};
    let Some(mat)=s.parts.get(index as usize).and_then(|p|p.source_material.as_ref()) else{return -1;};
    i32::from(mat.keywords.iter().any(|k|k.eq_ignore_ascii_case(name)))
}

/// Additive source-material API: query exact gamma-space numeric values.
/// Absent properties return 1 without touching the caller's buffer.
#[no_mangle]
pub unsafe extern "C" fn ok_part_material_value(s:*mut OkSession,index:i32,property:*const c_char,out:*mut f32)->i32 {
    if index<0 || property.is_null() || out.is_null() {return 1;}
    let Some(s)=sess_ref(s) else{return 1;};
    let Ok(name)=CStr::from_ptr(property).to_str() else{return 1;};
    let Some(mat)=s.parts.get(index as usize).and_then(|p|p.source_material.as_ref()) else{return 1;};
    let value=mat.color(name).or_else(||mat.float(name).map(|v|[v,0.,0.,0.]))
        .or_else(||name.ends_with("_ST").then(|| {
            let defaults=[1.,1.,0.,0.];let axes=["x","y","z","w"];
            std::array::from_fn(|i|mat.float(&format!("{name}_{}",axes[i])).unwrap_or(defaults[i]))
        }))
        // The material's Unity render queue (-1: the shader's own).
        .or_else(||(name=="_OKRenderQueue").then(||[mat.render_queue as f32,0.,0.,0.]));
    let Some(value)=value.filter(|v|v.iter().all(|v|v.is_finite())) else{return 1;};
    std::ptr::copy_nonoverlapping(value.as_ptr(),out,4);0
}

/// An 8-bit RGBA PNG as BGRA8 rows, straight into the host's buffer: Unreal's texture preparation decodes every picture
/// of a card with it (its own PNG reader took 9.6 ns a texel, 4.8 s over the lanes for 秋无际, 2026-12-22).
#[no_mangle]
pub unsafe extern "C" fn ok_decode_png_bgra(bytes:*const u8,len:i32,out:*mut u8,cap:i32)->i32 {
    if bytes.is_null()||out.is_null()||len<=0||cap<=0 {return 0;}
    let (bytes,out)=(std::slice::from_raw_parts(bytes,len as usize),std::slice::from_raw_parts_mut(out,cap as usize));
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(||decode_png_bgra(bytes,out))).is_ok_and(|v|v.is_some()) as i32
}
fn decode_png_bgra(bytes:&[u8],out:&mut [u8])->Option<()> {
    use image::ImageDecoder;
    let decoder=image::codecs::png::PngDecoder::new(std::io::Cursor::new(bytes)).ok()?;
    if decoder.color_type()!=image::ColorType::Rgba8||decoder.total_bytes()!=out.len() as u64 {return None;}
    decoder.read_image(out).ok()?;
    for p in out.chunks_exact_mut(4) {p.swap(0,2);}
    Some(())
}
#[cfg(test)]
mod decode_png_tests {
    #[test]
    fn a_session_png_decodes_to_its_own_pixels_and_anything_else_is_refused() {
        let mut image=image::RgbaImage::new(37,19);
        for (i,p) in image.pixels_mut().enumerate() {*p=image::Rgba([(i*7) as u8,(i*13) as u8,(i*29) as u8,(i*3) as u8]);}
        for png in [crate::teximg::png_fast_bytes(&image).unwrap(),crate::teximg::png_bytes(&image).unwrap()] {
            let mut out=vec![0u8;37*19*4];
            assert!(super::decode_png_bgra(&png,&mut out).is_some());
            for (p,o) in image.pixels().zip(out.chunks_exact(4)) {assert_eq!([p[2],p[1],p[0],p[3]],[o[0],o[1],o[2],o[3]]);}
            assert!(super::decode_png_bgra(&png,&mut vec![0u8;37*19*4-4]).is_none(),"another size");
            assert!(super::decode_png_bgra(&png[..png.len()/2],&mut out).is_none(),"cut short");
        }
        let gray=image::DynamicImage::ImageRgba8(image).into_luma8();
        let mut png=Vec::new();gray.write_to(&mut std::io::Cursor::new(&mut png),image::ImageFormat::Png).unwrap();
        assert!(super::decode_png_bgra(&png,&mut vec![0u8;37*19*4]).is_none(),"grey");
    }
}

/// Complete material metadata, additive ABI; no PNG data or borrowed strings.
#[no_mangle]
pub unsafe extern "C" fn ok_part_material_metadata(s:*mut OkSession,index:i32,out:*mut u8,cap:i32)->i32 {
    if index<0 {return -1;}
    let Some(s)=sess_ref(s) else{return -1;};
    let Some(p)=s.parts.get(index as usize) else{return -1;};
    // source_property names the card slot an accessory came from (UE material overrides match on it).
    // The counts we hand over, so the host can measure its own parse. UE's `FJsonObject::Values` is a
    // case-insensitive map (`JsonObject.cpp:68-70`/`:159-161`, and `SparseSet.h.inl:496-512` replaces the
    // whole element), so two keys differing only in case arrive as **one** entry and the later one by byte
    // order wins -- `crate::ordered::map` sorts, so `_LineColor` loses to `_linecolor`. These two numbers
    // are the only way the host can see that from its side: `sent` minus its own `Values.Num()` is the
    // number of keys it folded away. 2026-12-08, `Docs/ERROR_LOG.md`.
    let (colors_n,floats_n)=p.source_material.as_ref().map_or((0,0),|m|(m.colors.len(),m.floats.len()));
    let value=serde_json::json!({"schema":1,"material":p.source_material,
        "colors_n":colors_n,"floats_n":floats_n,
        "shader_textures":p.shader_textures.keys().collect::<Vec<_>>(),"runtime_textures":p.runtime_textures,
        "no_material_reason":crate::unity::clothes_states::source_material_kind(&p.runtime_textures),
        "source_property":p.source_property});
    let Ok(bytes)=serde_json::to_vec(&value) else{return -1;};
    copy_resource(&bytes,out,cap)
}

/// Why this part has no material -- **ask before drawing it**, not after.
///
/// `0` nothing said: it has a material, or this answer was recorded by a build older than 2026-12-17.
/// `1` the renderer lists no material. `2` it lists one and that entry is a null reference (`0:0`).
/// `3` it lists a real reference we could not resolve (its dependency bundle is not installed here).
///
/// 1 and 2 are the asset's author saying "draw this with no material", and the original game does exactly that,
/// so a substitute material there **invents a part**: `cf_bot_succubus_n_base`, a piece of a hidden garment state,
/// arrived as a black board across her thighs and was taken for a missing cloth for most of a day (2026-12-17).
/// 3 is our own gap -- the original draws that renderer, so a substitute is what keeps the part visible. All three
/// reach UE as `material: null`, and no log line can be consulted from inside the decision that draws it.
///
/// `-1` for an index this session does not have.
#[no_mangle]
pub unsafe extern "C" fn ok_part_no_material_reason(s:*mut OkSession,index:i32)->i32 {
    if index<0 {return -1;}
    let Some(p)=sess_ref(s).and_then(|s|s.parts.get(index as usize)) else{return -1;};
    crate::unity::clothes_states::source_material_kind(&p.runtime_textures) as i32
}

/// Resolve each rendered part to its native outfit slot, then read that slot's hideCategory.
/// Returns the number of resolved parts. A part without origin data is left unclassified.
#[no_mangle]
pub unsafe extern "C" fn ok_part_accessory_categories(
    session: *mut OkSession, card: *const c_char, outfit: i32,
    out: *mut i32, capacity: i32,
) -> i32 {
    let Some(session) = sess_ref(session) else { return -1; };
    let Some(card) = cstr_opt(card) else { return -1; };
    if out.is_null() || capacity < 0 || (capacity as usize) < session.parts.len() { return -1; }
    crate::run_no_panic(|| {
        let categories = std::slice::from_raw_parts_mut(out, session.parts.len());
        categories.fill(-1);
        let bytes = std::fs::read(&card).map_err(|e| format!("read card: {e}"))?;
        let info = crate::card::parse_card_bytes_mode(&bytes, outfit, false)?;
        let mut count = 0;
        for (part, category) in session.parts.iter().zip(categories) {
            let slot = part.source_property.as_deref().and_then(crate::accessory_slot_from_property);
            if let Some(accessory) = slot.and_then(|slot| info.accessory.get(slot)) {
                *category = accessory.hide_category;
                count += 1;
            }
        }
        Ok(count)
    }).unwrap_or(-1)
}

/// Borrowed PNG remains valid until the session is closed/reloaded.
/// Copy the original expression varying, independent of pupil/EyeLook sampling.
/// Count-only query uses null output; invalid data never modifies caller output.
#[no_mangle]
pub unsafe extern "C" fn ok_part_eye_expression_uvs(s:*mut OkSession,index:i32,out:*mut f32,capacity:i32)->i32 {
    if index<0 || capacity<0 {return -1;}
    let Some(p)=sess_ref(s).and_then(|s|s.parts.get(index as usize)) else {return -1;};
    let (Some(draw),Some(iris))=(p.eye_draw.as_ref(),p.iris_runtime.as_ref()) else {return -1;};
    let n=iris.raw_uvs.len();if n>i32::MAX as usize || n!=p.uvs.len() || iris.raw_uvs.iter().any(|uv|draw.expression_uv(*uv).is_none()) {return -1;}
    if out.is_null(){return n as i32;}if (capacity as usize)<n{return -1;}
    for (i,raw) in iris.raw_uvs.iter().enumerate(){let uv=draw.expression_uv(*raw).unwrap();ptr::copy_nonoverlapping(uv.as_ptr(),out.add(i*2),2);}
    n as i32
}

/// Borrowed PNG remains valid until the session is closed/reloaded.
#[no_mangle]
pub unsafe extern "C" fn ok_part_shader_texture(s:*mut OkSession,index:i32,property:*const c_char,out:*mut *const u8,len:*mut i32)->i32 {
    if index<0 || property.is_null() || out.is_null() || len.is_null(){return 1;}
    let Some(s)=sess_ref(s) else{return 1;};let Ok(name)=CStr::from_ptr(property).to_str() else{return 1;};
    let Some(png)=s.parts.get(index as usize).and_then(|p|p.shader_textures.get(name)) else{return 1;};
    if png.len()>i32::MAX as usize{return 1;}
    // `OK_TEXABI=1`: the moment of delivery for every pulled texture, the matcap normal included. Printed here
    // rather than where the bytes were made, because this is the pointer UE actually reads. Same hash, same
    // range as `note_normal_map`, so the two can be compared directly.
    if crate::profile::var("OK_TEXABI").is_ok() {
        crate::profile::line(format!("OKTEXABI-PULL {index} name={name} bytes={} fnv={:016x}",
            png.len(), crate::clothes_texture::png_fnv(png)));
    }
    *out=png.as_ptr();*len=png.len() as i32;0
}

/// Returns 0 only when this property has explicit runtime provenance.
/// Unknown/static textures retain the caller's existing loading path.
#[no_mangle]
pub unsafe extern "C" fn ok_part_texture_settings(
    s: *mut OkSession, index: i32, property: *const c_char, out: *mut OkTextureSettings,
) -> i32 {
    if index < 0 || property.is_null() || out.is_null() { return 1; }
    let Some(s) = sess_ref(s) else { return 1; };
    let Ok(property) = CStr::from_ptr(property).to_str() else { return 1; };
    let Some(settings) = s.parts.get(index as usize)
        .and_then(|p| p.runtime_textures.get(property)) else { return 1; };
    *out = OkTextureSettings { filter: settings[0], wrap_u: settings[1],
        wrap_v: settings[2], srgb: settings[3], mip_policy: settings[4] };
    0
}

#[no_mangle]
pub unsafe extern "C" fn ok_animation_trigger_count(s:*mut OkSession)->i32 {
    sess_ref(s).map(|s|crate::anim::animation_trigger_names(&s.game_root,&s.anim_clip).len() as i32).unwrap_or(0)
}
#[no_mangle]
pub unsafe extern "C" fn ok_animation_trigger_at(s:*mut OkSession,index:i32,out:*mut c_char,cap:i32)->i32 {
    if index<0||out.is_null()||cap<=0 {return 1;}
    let Some(s)=sess_ref(s) else {return 1;};
    let names=crate::anim::animation_trigger_names(&s.game_root,&s.anim_clip);
    let Some(name)=names.get(index as usize).filter(|n|n.len()<cap as usize) else {return 1;};
    std::ptr::copy_nonoverlapping(name.as_ptr(),out as *mut u8,name.len());*out.add(name.len())=0;0
}
#[no_mangle]
pub unsafe extern "C" fn ok_set_animation_trigger(s:*mut OkSession,name:*const c_char)->i32 {
    if name.is_null() {return 1;}
    let Some(s)=sess_ref(s) else {return 1;};let Ok(name)=std::ffi::CStr::from_ptr(name).to_str() else {return 1;};
    if s.set_anim_trigger(name) {0}else{1}
}
#[no_mangle]
pub unsafe extern "C" fn ok_animation_crossfade(s:*mut OkSession,name:*const c_char,blend:f32,offset:f32)->i32 {
    if name.is_null(){return 1;}
    let Some(s)=sess_ref(s) else{return 1;};let Ok(name)=std::ffi::CStr::from_ptr(name).to_str() else{return 1;};
    if s.crossfade(name,blend,offset){0}else{1}
}
#[no_mangle]
pub unsafe extern "C" fn ok_animation_elapsed(s:*mut OkSession)->f32 {sess_ref(s).map(|s|s.anim_time).unwrap_or(0.)}
#[no_mangle]
pub unsafe extern "C" fn ok_animation_in_transition(s:*mut OkSession)->i32 {sess_ref(s).is_some_and(|s|s.is_anim_transitioning()) as i32}
#[no_mangle]
pub unsafe extern "C" fn ok_animation_transition_source_length(s:*mut OkSession)->f32 {
    sess_ref(s).and_then(|s|s.anim_crossfade.as_ref().or_else(||if s.anim_layer_crossfades.len()==1{s.anim_layer_crossfades.values().next()}else{None})).map(|f|f.source_length).unwrap_or(0.)
}
#[no_mangle]
pub unsafe extern "C" fn ok_animation_layer_in_transition(s:*mut OkSession,index:i32)->i32 {
    if index<0{return 0;}sess_ref(s).is_some_and(|s|s.anim_layer_transition(index as usize).is_some()) as i32
}
#[no_mangle]
pub unsafe extern "C" fn ok_animation_layer_transition_source_length(s:*mut OkSession,index:i32)->f32 {
    if index<0{return 0.;}sess_ref(s).and_then(|s|s.anim_layer_transition(index as usize)).map(|f|f.source_length).unwrap_or(0.)
}
#[no_mangle]
pub unsafe extern "C" fn ok_animation_crossfade_layer(s:*mut OkSession,index:i32,name:*const c_char,blend:f32,offset:f32)->i32 {
    if index<=0||name.is_null(){return 1;}
    let Some(s)=sess_ref(s) else{return 1;};let Ok(name)=std::ffi::CStr::from_ptr(name).to_str() else{return 1;};
    if s.crossfade_layer(name,index as usize,blend,offset){0}else{1}
}

pub(crate) unsafe extern "C" fn set_anim_scene_mode(s: *mut OkSession, mode: i32) -> i32 {
    if !(0..=4).contains(&mode) { return 1; }
    let Some(sess) = sess_ref(s) else { return 1; };
    sess.anim_scene_mode = mode;
    0
}

/// Pins the scene the *limb size corrections* are answered from, leaving every other per-scene
/// decision -- above all whether the ExpressionBone component exists -- following the clip.
/// 0 clears the pin (back to `set_anim_scene_mode`'s value); 1..=4 are Maker, normal gameplay,
/// H/esthetic, Studio, the same numbering as `set_anim_scene_mode`.
///
/// A host that *is* a character maker screen (the card reader: 44 body + 52 face sliders, no
/// scene of its own) pins 1, so picking an animation no longer changes the card's proportions
/// by 8% -- KK sets those flags once per screen, not per clip. Using `set_anim_scene_mode(1)`
/// for that would be one knob over two decisions and would also keep the expression bone off
/// for Studio clips; see `OkSession::limb_scene_mode`.
///
/// Pinning is a **deliberate departure from KK's per-scene semantics**, not a fidelity fix: in KK
/// a Studio animation really does change the proportions. A viewer pins because the proportions
/// are an authored property of the card; see `OkSession::limb_scene_mode` for the whole argument,
/// so that nobody "corrects" a pinned host back with a reasonable-sounding appeal to the original.
pub(crate) unsafe extern "C" fn set_limb_scene_mode(s: *mut OkSession, mode: i32) -> i32 {
    if !(0..=4).contains(&mode) { return 1; }
    let Some(sess) = sess_ref(s) else { return 1; };
    sess.limb_scene_mode = mode;
    0
}

pub(crate) unsafe extern "C" fn clip_source_count(s: *mut OkSession) -> i32 {
    sess_ref(s).map(|x| crate::anim::clip_sources(&x.game_root).len() as i32).unwrap_or(0)
}

pub(crate) unsafe extern "C" fn clip_source_name(s: *mut OkSession, index: i32, out: *mut c_char, cap: i32) -> i32 {
    if out.is_null() || cap <= 0 || index < 0 { return 1; }
    let Some(sess) = sess_ref(s) else { return 1; };
    let sources = crate::anim::clip_sources(&sess.game_root);
    let Some(name) = sources.get(index as usize) else { return 1; };
    if name.len() >= cap as usize { return 1; }
    std::ptr::copy_nonoverlapping(name.as_ptr(), out as *mut u8, name.len());
    *out.add(name.len()) = 0;
    0
}

pub(crate) unsafe extern "C" fn clip_count_for_source(s: *mut OkSession, source: *const c_char) -> i32 {
    if source.is_null() { return 0; }
    let Some(sess) = sess_ref(s) else { return 0; };
    let Ok(source) = std::ffi::CStr::from_ptr(source).to_str() else { return 0; };
    crate::anim::clip_count_for_source(&sess.game_root, source) as i32
}

#[no_mangle]
pub unsafe extern "C" fn ok_session_animation_names(session:*mut OkSession,source:*const c_char,sources:i32,out:*mut u8,cap:i32)->i32 {
    let (Some(session),Some(source))=(sess_ref(session),cstr_opt(source)) else{return -1;};
    std::panic::catch_unwind(|| {
        let names=if sources==1 {crate::anim::clip_sources(&session.game_root)}else if source.is_empty(){crate::anim::clip_names(&session.game_root)}else{crate::anim::clip_names_for_source(&session.game_root,&source)};
        match serde_json::to_vec(&names){Ok(bytes)=>copy_resource(&bytes,out,cap),Err(_)=>-1}
    }).unwrap_or(-1)
}
/// Her posed colliders as JSON, for the read-only overlay: one row per collider with the capsule the solver
/// collides against (`a`, `b`, `draw_radius`, `sphere`) in her Unity space, plus `counts` for all four groups
/// and `native_declared`. Read-only: it configures no solver and changes no collision. `out` null with `cap`
/// 0 returns the length needed, like the other JSON readers here.
#[no_mangle]
pub unsafe extern "C" fn ok_session_body_colliders(session:*mut OkSession,out:*mut u8,cap:i32)->i32 {
    let Some(session)=sess_ref(session) else {return -1;};
    std::panic::catch_unwind(||{
        match serde_json::to_vec(&session.body_collider_report()){Ok(bytes)=>copy_resource(&bytes,out,cap),Err(_)=>-1}
    }).unwrap_or(-1)
}
// Bulk labels for workers: no live session pointer and no indexed FFI loop.
#[no_mangle]
pub unsafe extern "C" fn ok_animation_source_labels(root:*const c_char,source:*const c_char,out:*mut u8,cap:i32)->i32 {
    let (Some(root),Some(source))=(cstr_opt(root),cstr_opt(source)) else{return -1;};
    std::panic::catch_unwind(|| {
        let game=std::path::Path::new(&root);
        let labels=if source.is_empty(){crate::anim::clip_names(game)}else{crate::anim::clip_names_for_source(game,&source)};
        match serde_json::to_vec(&labels){Ok(bytes)=>copy_resource(&bytes,out,cap),Err(_)=>-1}
    }).unwrap_or(-1)
}
#[no_mangle]
pub unsafe extern "C" fn ok_prepare_studio_animation(root:*const c_char,key:*const c_char,source:*const c_char,owner:*const c_char)->i32 {
    let (Some(root),Some(key),Some(source),Some(owner))=(cstr_opt(root),cstr_opt(key),cstr_opt(source),cstr_opt(owner)) else{return 0;};
    std::panic::catch_unwind(|| {
        let game=std::path::Path::new(&root);
        if !crate::anim::prepare_animation_clip(game,&key)||!crate::anim::prepare_studio_yure(game,&key,&source,&owner) {return 0;}
        // Native Studio options start at zero; the controller's authored default
        // parameters may select a different blend leaf/duration. Prepare both
        // optional-motion variants through the same parameter validation path.
        for motion in [None,Some(0.)] {let _=crate::anim::studio_parameters(game,&key,0.5,0.5,true,[0.,0.],motion);}
        1
    }).unwrap_or(0)
}
// Worker-safe immutable preparation. No live session/UObject is referenced.
#[no_mangle]
pub unsafe extern "C" fn ok_prepare_animation_source(root:*const c_char,source:*const c_char)->i32 {
    let (Some(root),Some(source))=(cstr_opt(root),cstr_opt(source)) else {return 0;};
    std::panic::catch_unwind(|| crate::anim::clip_count_for_source(std::path::Path::new(&root),&source) as i32).unwrap_or(0)
}
#[no_mangle]
pub unsafe extern "C" fn ok_prepare_animation_clip(root:*const c_char,key:*const c_char)->i32 {
    let (Some(root),Some(key))=(cstr_opt(root),cstr_opt(key)) else {return 0;};
    std::panic::catch_unwind(|| {
        let game=std::path::Path::new(&root);
        i32::from(crate::anim::prepare_animation_clip(game,&key))
    }).unwrap_or(0)
}
#[no_mangle]
pub unsafe extern "C" fn ok_prepare_animation_pair(root:*const c_char,state:*const c_char,female_motion:*const c_char,male_motion:*const c_char)->i32 {
    let (Some(root),Some(state),Some(fm),Some(mm))=(cstr_opt(root),cstr_opt(state),cstr_opt(female_motion),cstr_opt(male_motion)) else {return 0;};
    std::panic::catch_unwind(|| i32::from(crate::h_playback::prepare_pair(std::path::Path::new(&root),&state,&fm,&mm).is_ok())).unwrap_or(0)
}
#[no_mangle]
pub unsafe extern "C" fn ok_animation_has_clip(s:*mut OkSession,key:*const c_char)->i32 {
    let (Some(session),Some(key))=(sess_ref(s),cstr_opt(key)) else {return 0;};
    i32::from(crate::anim::selectable_clip(&session.game_root,&key))
}

pub(crate) unsafe extern "C" fn clip_name_for_source(s: *mut OkSession, source: *const c_char, index: i32, out: *mut c_char, cap: i32) -> i32 {
    if source.is_null() || index < 0 { return 1; }
    let Some(sess) = sess_ref(s) else { return 1; };
    let Ok(source) = std::ffi::CStr::from_ptr(source).to_str() else { return 1; };
    let Some(name) = crate::anim::clip_name_for_source_at(&sess.game_root, source, index as usize) else { return 1; };
    // Query the exact UTF-8 allocation size (including the terminator). Source
    // labels can include multiple controller owners; never truncate identities.
    if out.is_null() && cap == 0 { return i32::try_from(name.len() + 1).unwrap_or(1); }
    if out.is_null() || cap <= 0 { return 1; }
    if name.len() >= cap as usize { return 1; }
    std::ptr::copy_nonoverlapping(name.as_ptr(), out as *mut u8, name.len());
    *out.add(name.len()) = 0;
    0
}

pub(crate) unsafe extern "C" fn apply_shape(
    s: *mut OkSession,
    body: *const f32,
    n_body: i32,
    face: *const f32,
    n_face: i32,
) -> i32 {
    let Some(sess) = sess_ref(s) else {
        return 1;
    };
    let body = if body.is_null() || n_body <= 0 {
        &[][..]
    } else {
        std::slice::from_raw_parts(body, n_body as usize)
    };
    let face = if face.is_null() || n_face <= 0 {
        &[][..]
    } else {
        std::slice::from_raw_parts(face, n_face as usize)
    };
    sess.apply_shape(body, face);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ok_apply_shape_live(s:*mut OkSession,body:*const f32,n_body:i32,face:*const f32,n_face:i32)->i32 {
    let Some(sess)=sess_ref(s) else{return 1;};
    if body.is_null()||face.is_null()||n_body<0||n_face<0{return 1;}
    let body=std::slice::from_raw_parts(body,n_body as usize);let face=std::slice::from_raw_parts(face,n_face as usize);
    if body.len()!=sess.shape_body.len()||face.len()!=sess.shape_face.len()||body.iter().chain(face).any(|v|!v.is_finite()){return 1;}
    sess.apply_shape_live(body,face);
    // **①：静止时也套用一次。**开卡那一刻父的私有 rig 还没解算 ⇒ 在那里算不出来
    // （2026-12-11 实机：挂在开卡出口时静止态仍是 `not-handed-off-this-frame`）。
    // 这里是读卡器静止姿势走的那条（UE 的 `ApplyPoseFrame` → `ApplyShapeLive`）。
    sess.apply_acc_parents_at_rest();
    0
}

#[no_mangle]
pub unsafe extern "C" fn ok_prepare_shape_live(s:*mut OkSession,body:*const f32,n_body:i32,face:*const f32,n_face:i32)->i32 {
    let Some(sess)=sess_ref(s) else{return 1;};
    if body.is_null()||face.is_null()||n_body<0||n_face<0{return 1;}
    let body=std::slice::from_raw_parts(body,n_body as usize);let face=std::slice::from_raw_parts(face,n_face as usize);
    if body.len()!=sess.shape_body.len()||face.len()!=sess.shape_face.len()||body.iter().chain(face).any(|v|!v.is_finite()){return 1;}
    sess.prepare_shape_live(body,face);0
}

pub(crate) unsafe extern "C" fn skin(s: *mut OkSession) -> i32 {
    let Some(sess) = sess_ref(s) else {
        return 1;
    };
    sess.skin_all();
    0
}

fn copy_f32(src: &[f32], dst: *mut f32, cap: i32) -> i32 {
    if dst.is_null() || cap <= 0 {
        return src.len() as i32;
    }
    let n = src.len().min(cap as usize);
    unsafe {
        std::ptr::copy_nonoverlapping(src.as_ptr(), dst, n);
    }
    src.len() as i32
}

pub(crate) unsafe extern "C" fn shape_body(s: *mut OkSession, out: *mut f32, cap: i32) -> i32 {
    sess_ref(s)
        .map(|x| copy_f32(&x.shape_body, out, cap))
        .unwrap_or(0)
}

pub(crate) unsafe extern "C" fn shape_face(s: *mut OkSession, out: *mut f32, cap: i32) -> i32 {
    sess_ref(s)
        .map(|x| copy_f32(&x.shape_face, out, cap))
        .unwrap_or(0)
}

pub(crate) unsafe extern "C" fn coord_count(s: *mut OkSession) -> i32 {
    sess_ref(s)
        .map(|x| x.coordinate_count as i32)
        .unwrap_or(0)
}

/// How many zipmods the chosen game directory offers (`mods::zipmod_count`), for the settings page to answer
/// "is this the right folder?" without opening a card: -1 the path is unreadable or not a directory, -2 there is no
/// `mods/` under it, otherwise the number of archives. Declared in Unreal as
/// `extern "C" int32_t ok_zipmod_count(const char*)`; it needs no session and no bindings table.
#[no_mangle]
pub unsafe extern "C" fn ok_zipmod_count(path: *const c_char) -> i32 {
    let Some(path) = cstr_opt(path) else { return -1 };
    match crate::mods::zipmod_count(std::path::Path::new(&path)) {
        Ok(n) => n.min(i32::MAX as usize) as i32,
        Err(e) if e.ends_with("has no mods/") => -2,
        Err(_) => -1,
    }
}

#[no_mangle]
pub unsafe extern "C" fn ok_register_bindings(
    unreal: OkUnrealBindings,
    out_rust: *mut OkRustBindings,
) -> i32 {
    if out_rust.is_null() {
        return 1;
    }
    crate::limit_threads();
    if let Ok(mut g) = UNREAL.lock() {
        *g = unreal;
    }
    *out_rust = OkRustBindings {
        session_open,
        session_free,
        part_count,
        part_at,
        apply_shape,
        skin,
        shape_body,
        shape_face,
        coord_count,
        skel_bone_count,
        skel_bone_at,
        morph_count,
        morph_at,
        mouth_pair,
        mouth_pattern_count,
        apply_anim_time,
        anim_duration,
        clip_count,
        clip_name,
        set_anim_clip,
        clip_source_count,
        clip_source_name,
        clip_count_for_source,
        clip_name_for_source,
        set_anim_scene_mode,
        apply_anim_frame,
        anim_looping,
        hand_shape_count,
        set_hand_shape,
        face_pattern_count,
        face_pair,
        face_baseline_weight,
        face_default_rate,
        face_runtime_setting,
        eye_material_setting,
        set_eye_gaze,
        eye_look_pattern_count,
        step_eye_look,
        external_body_pose_at,
        apply_external_body_frame,
        anim_float_count,
        anim_float_at,
        set_anim_float,
        set_studio_animation,
        set_studio_animation_profile,
        studio_yure_flag,
        set_studio_animation_pv_profile,
        set_studio_pv,
        studio_pv_flag,
        studio_pv_bone,
        set_limb_scene_mode,
    };
    0
}

#[cfg(test)]
mod card_mod_section_tests {
    use super::*;
    use std::ffi::CString;

    fn png(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, data) in chunks {
            out.extend((data.len() as u32).to_be_bytes());
            let mut c = kind.to_vec();
            c.extend_from_slice(data);
            out.extend(&c);
            out.extend(crc32fast::hash(&c).to_be_bytes());
        }
        out
    }

    #[test]
    fn card_mod_section_round_trip_keeps_identity_and_others() {
        let dir = std::env::temp_dir().join(format!("ok_card_mod_section_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("card.png");
        let plain = png(&[(b"IHDR", &[0; 13]), (b"IDAT", b"pixels"), (b"IEND", b"")]);
        let id = crate::oklib::card_identity(&plain).unwrap();
        let mut others = crate::okmods::ModData::default();
        others.set("com.example.other", &crate::okmods::Section { version: 3, requires: None, data: b"keep".to_vec() });
        std::fs::write(&path, crate::okmods::with_data(&plain, &others).unwrap()).unwrap();
        let card = CString::new(path.to_string_lossy().as_ref()).unwrap();
        let me = CString::new("org.example.counter").unwrap();
        let mut err = [0 as c_char; 256];
        let mut version = 0u32;
        let mut buf = [0u8; 64];
        unsafe {
            assert_eq!(ok_card_mod_section_get(card.as_ptr(), me.as_ptr(), &mut version, buf.as_mut_ptr(), 64, err.as_mut_ptr(), 256), -2);
            assert_eq!(ok_card_mod_section_set(card.as_ptr(), me.as_ptr(), 2, b"{\"n\":1}".as_ptr(), 7, 0, err.as_mut_ptr(), 256), 0);
            assert_eq!(ok_card_mod_section_get(card.as_ptr(), me.as_ptr(), &mut version, buf.as_mut_ptr(), 64, err.as_mut_ptr(), 256), 7);
            assert_eq!((version, &buf[..7]), (2, &b"{\"n\":1}"[..]));
            // Too small a buffer: the length, nothing copied.
            assert_eq!(ok_card_mod_section_get(card.as_ptr(), me.as_ptr(), &mut version, buf.as_mut_ptr(), 3, err.as_mut_ptr(), 256), 7);
        }
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(crate::oklib::card_identity(&bytes).unwrap(), id, "identity kept");
        let data = crate::okmods::read_data(&bytes).unwrap();
        assert_eq!(data.get("com.example.other").unwrap().unwrap().data, b"keep", "other mods' sections kept");
        unsafe {
            assert_eq!(ok_card_mod_section_set(card.as_ptr(), me.as_ptr(), 0, ptr::null(), 0, 1, err.as_mut_ptr(), 256), 0);
            assert_eq!(ok_card_mod_section_get(card.as_ptr(), me.as_ptr(), &mut version, buf.as_mut_ptr(), 64, err.as_mut_ptr(), 256), -2);
            let missing = CString::new(dir.join("none.png").to_string_lossy().as_ref()).unwrap();
            assert_eq!(ok_card_mod_section_set(missing.as_ptr(), me.as_ptr(), 1, b"x".as_ptr(), 1, 0, err.as_mut_ptr(), 256), -1);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn common_animation_ffi_rejects_invalid_handles_and_roots() {
        unsafe {
            assert_eq!(ok_part_private_skin_stages(ptr::null_mut(),0,ptr::null_mut(),ptr::null_mut(),0,ptr::null_mut()),-1);
            assert_eq!(ok_part_private_skin_stages(ptr::null_mut(),-1,ptr::null_mut(),ptr::null_mut(),0,ptr::null_mut()),-1);
            assert_eq!(ok_part_private_skin_source_revision(ptr::null_mut(),0),0);
            assert_eq!(ok_part_private_skin_stages_revision(ptr::null_mut(),0,0,ptr::null_mut(),ptr::null_mut(),0,ptr::null_mut()),-1);
            assert_eq!(ok_part_private_skin_stages_revision(ptr::null_mut(),0,1,ptr::null_mut(),ptr::null_mut(),0,ptr::null_mut()),-1);
            assert_eq!(ok_common_animation_pairs(ptr::null(),ptr::null_mut(),0),-1);
            assert_eq!(ok_common_animation_pair_clip(ptr::null(),ptr::null(),0,ptr::null_mut(),0),-1);
            assert_eq!(ok_select_common_animation(ptr::null_mut(),ptr::null(),ptr::null()),1);
            let missing=std::ffi::CString::new("__missing_common_animation_root__").unwrap();
            let clip=std::ffi::CString::new("states:missing.unity3d|Idle").unwrap();
            assert_eq!(ok_common_animation_pair_clip(missing.as_ptr(),clip.as_ptr(),0,ptr::null_mut(),0),-1);
        }
    }
    #[test]
    #[ignore="explicit APNG and common curve inputs; no game-root dependency"]
    fn portable_shared_selection_preserves_private_particle_history() {
        let card=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let curves=std::env::var("OK_TEST_SHARED_CURVES").unwrap();
        let bytes=crate::gamefs::read(curves).unwrap();
        let mut session=crate::portable::load(std::path::Path::new(&card)).unwrap();
        unsafe {assert_eq!(ok_session_install_shared_clip(&mut session,bytes.as_ptr(),bytes.len() as i32),0);}
        for frame in 0..30 {session.apply_anim_frame(frame as f32/60.,1./60.);}
        let snapshot=|s:&OkSession|s.parts.iter().filter_map(|p|p.runtime_accessory.as_ref()
            .and_then(|r|r.dynamic_state_for_test()).map(|d|d.particle_snapshot())).collect::<Vec<_>>();
        let before=snapshot(&session);assert!(!before.is_empty());
        unsafe {assert_eq!(ok_session_install_shared_clip(&mut session,bytes.as_ptr(),bytes.len() as i32),0);}
        assert_eq!(before,snapshot(&session));
        assert!(crate::anim::is_shared_root(&session.game_root));
        eprintln!("APNG shared selection retained private particle histories rigs={}",before.len());
    }
    #[test]
    #[ignore="explicit APNG and shared curves; renderer exclusions and on-demand oracle"]
    fn private_gpu_display_exclusions_preserve_queries() {
        let card=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let curves=crate::gamefs::read(std::env::var("OK_TEST_SHARED_CURVES").unwrap()).unwrap();
        let mut session=crate::portable::load(std::path::Path::new(&card)).unwrap();
        let mut oracle=crate::portable::load(std::path::Path::new(&card)).unwrap();
        for s in [&mut session,&mut oracle]{unsafe{assert_eq!(ok_session_install_shared_clip(s,curves.as_ptr(),curves.len() as i32),0);}s.apply_anim_frame(0.,0.);s.skin_all();}
        let mut indices=Vec::new();let mut revisions=Vec::new();
        for i in 0..session.parts.len(){unsafe{let revision=ok_part_private_skin_source_revision(&mut session,i as i32);
            if revision!=0&&i%2==0{indices.push(i as i32);revisions.push(revision);}}}
        assert!(!indices.is_empty());
        let previous=session.parts.iter().map(|p|p.positions.clone()).collect::<Vec<_>>();
        session.apply_anim_frame(0.23,1./120.);
        oracle.apply_anim_frame(0.23,1./120.);oracle.skin_all();
        unsafe{assert_eq!(ok_skin_display_except_private(&mut session,indices.as_ptr(),revisions.as_ptr(),indices.len() as i32),0);}
        for (i,p) in session.parts.iter().enumerate(){
            if indices.contains(&(i as i32)){assert_eq!(p.positions,previous[i],"GPU-owned source must not publish CPU LBS");}
            else{assert_eq!(p.positions,oracle.parts[i].positions,"CPU-owned part must publish current pose");}
        }
        let particles=|s:&OkSession|s.parts.iter().filter_map(|p|p.runtime_accessory.as_ref().and_then(|r|r.dynamic_state_for_test()).map(|d|d.particle_snapshot())).collect::<Vec<_>>();
        let history=particles(&session);
        for &i in &indices{unsafe{assert_eq!(ok_query_private_skin_geometry(&mut session,i),0);}
            let p=&session.parts[i as usize];let wanted=&oracle.parts[i as usize];
            assert_eq!(p.positions,wanted.positions);assert_eq!(p.normals,wanted.normals);assert_eq!(p.rest_tangents,wanted.rest_tangents);
        }
        assert_eq!(history,particles(&session),"queries must not advance/reset particles");
        let stable=session.parts.iter().map(|p|p.positions.clone()).collect::<Vec<_>>();revisions[0]+=1;
        unsafe{assert_eq!(ok_skin_display_except_private(&mut session,indices.as_ptr(),revisions.as_ptr(),indices.len() as i32),1);
            assert_eq!(ok_skin_display_except_private(ptr::null_mut(),ptr::null(),ptr::null(),0),1);
            assert_eq!(ok_query_private_skin_geometry(ptr::null_mut(),0),1);}
        assert_eq!(stable,session.parts.iter().map(|p|p.positions.clone()).collect::<Vec<_>>());
        eprintln!("Private GPU display exclusions/query oracle parts={} current geometry exact; particles unchanged",indices.len());
    }
    #[test]
    fn animation_envelope_rejects_truncation_and_oversize() {
        assert!(OkSession::from_animation_bytes(b"OKAN0001").is_err());
        let mut bytes = b"OKAN0001".to_vec();
        bytes.extend((crate::portable::MAX_BYTES + 1).to_le_bytes());
        bytes.extend(0u32.to_le_bytes());
        assert!(OkSession::from_animation_bytes(&bytes).err().unwrap().contains("size limit"));
    }

    #[test]
    #[ignore = "installed KKS fixture; run alone"]
    fn compact_animation_snapshot_preserves_native_palettes_and_apng() {
        let root = &crate::test_support::game_path("");
        let card = root.join("UserData/chara/female/[Card] March_7th_keiyuu.png");
        let source = crate::session::open(root, Some(&card), 0).unwrap();
        let full = source.to_preview_bytes().unwrap();
        let compact = source.to_animation_bytes().unwrap();
        assert_eq!(full, source.to_preview_bytes().unwrap(), "animation export must not mutate portable/APNG data");
        let mut old = OkSession::from_animation_bytes(&full).unwrap();
        let mut new = OkSession::from_animation_bytes(&compact).unwrap();
        assert!(compact.len() < full.len());
        assert_eq!(old.parts.len(), new.parts.len());
        assert!(new.parts.iter().all(|p| p.png.is_none() && p.shader_textures.is_empty()));
        assert!(old.parts.iter().any(|p| p.png.is_some()));
        let mut damaged = compact.clone(); damaged[16] ^= 1;
        assert!(OkSession::from_animation_bytes(&damaged).err().unwrap().contains("checksum"));
        let clip = crate::anim::export_shared_clip(root, "studio/anime/00.unity3d|f_aruki_00_00_01").unwrap();
        unsafe {
            for s in [&mut old, &mut new] {
                assert_eq!(ok_session_install_shared_clip(s, clip.as_ptr(), clip.len() as i32), 0);
            }
            for frame in 0..=60 {
                let t = frame as f32 / 60.;
                for s in [&mut old, &mut new] { s.apply_anim_frame(t, if frame == 0 {0.} else {1./60.}); }
                assert_eq!(old.body_skel.as_ref().unwrap().worlds, new.body_skel.as_ref().unwrap().worlds);
                for index in 0..old.parts.len() as i32 {
                    let mut a = [0;32]; let mut b = [0;32];
                    assert_eq!(ok_part_skin_source_hash_v2(&mut old,index,a.as_mut_ptr()),0);
                    assert_eq!(ok_part_skin_source_hash_v2(&mut new,index,b.as_mut_ptr()),0);
                    assert_eq!(a,b);
                    let n = ok_part_skin_palette(&mut old,index,ptr::null_mut(),ptr::null_mut(),0);
                    assert_eq!(n,ok_part_skin_palette(&mut new,index,ptr::null_mut(),ptr::null_mut(),0));
                    if n > 0 {
                        let mut x=vec![0f32;n as usize*16]; let mut y=x.clone();
                        let mut view:OkSkinPaletteView=std::mem::zeroed();
                        assert_eq!(n,ok_part_skin_palette(&mut old,index,&mut view,x.as_mut_ptr(),n));
                        assert_eq!(n,ok_part_skin_palette(&mut new,index,&mut view,y.as_mut_ptr(),n));
                        assert_eq!(x,y,"frame={frame} part={index}");
                    }
                    assert_eq!(old.parts[index as usize].morph_idx,new.parts[index as usize].morph_idx);
                    assert_eq!(old.parts[index as usize].morph_dxyz,new.parts[index as usize].morph_dxyz);
                }
            }
        }
        eprintln!("Animation snapshot full={} compact={} native palettes matched 61 frames; APNG unchanged", full.len(), compact.len());
    }
    use super::*;
    use std::ffi::CString;
    use std::ptr;

    #[test]
    fn user_fk_disables_studio_pv_and_clear_restores_mask() {
        let mut s = crate::session::preview_session(&[], std::path::Path::new(""));
        s.pv_mask = 5;
        let name = CString::new("cf_j_hand_L").unwrap();
        let euler = [10.0f32, 20., 30.];
        unsafe {
            assert_eq!(studio_pv_flag(&mut s, 0), 1);
            assert_eq!(studio_pv_flag(&mut s, 1), 0);
            assert_eq!(ok_session_set_fk(&mut s, name.as_ptr(), euler.as_ptr(), 1), 0);
            for index in 0..4 { assert_eq!(studio_pv_flag(&mut s, index), 0); }
            assert_eq!(ok_session_set_fk(&mut s, ptr::null(), ptr::null(), 0), 0);
            for index in 0..4 { assert_eq!(studio_pv_flag(&mut s, index), (5 >> index) & 1); }
            assert_eq!(set_studio_pv(&mut s, 5, 1), 0);
            assert_eq!(studio_pv_flag(&mut s, 0), 0, "explicit host FK gate still applies");
        }
    }

    #[test]
    fn source_material_api_invalid_inputs_leave_output_untouched() {
        let name=CString::new("_Color").unwrap();let mut value=[7.;4];
        let mut png=std::ptr::dangling::<u8>();let mut size=91;
        unsafe {
            assert_eq!(ok_part_material_value(ptr::null_mut(),0,name.as_ptr(),value.as_mut_ptr()),1);
            assert_eq!(ok_part_material_value(ptr::null_mut(),-1,name.as_ptr(),value.as_mut_ptr()),1);
            assert_eq!(ok_part_shader_texture(ptr::null_mut(),0,name.as_ptr(),&mut png,&mut size),1);
        }
        assert_eq!(value,[7.;4]);assert_eq!(png,std::ptr::dangling::<u8>());assert_eq!(size,91);
    }

    #[test]
    fn register_null_out_fails() {
        let u = OkUnrealBindings { log: None };
        let rc = unsafe { ok_register_bindings(u, ptr::null_mut()) };
        assert_eq!(rc, 1);
    }

    #[test]
    fn session_open_missing_abdata_fails() {
        let mut rust = std::mem::MaybeUninit::<OkRustBindings>::uninit();
        let u = OkUnrealBindings { log: None };
        assert_eq!(unsafe { ok_register_bindings(u, rust.as_mut_ptr()) }, 0);
        let rust = unsafe { rust.assume_init() };
        let game = CString::new("X:/no_such_game").unwrap();  // deliberately nowhere, on no particular machine
        let mut sess: *mut OkSession = ptr::null_mut();
        let mut err = [0u8; 256];
        let rc = unsafe {
            (rust.session_open)(
                game.as_ptr(),
                ptr::null(),
                0,
                &mut sess,
                err.as_mut_ptr() as *mut c_char,
                err.len() as i32,
            )
        };
        assert_eq!(rc, 1);
        assert!(sess.is_null());
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn session_open_real_card_parts() {
        let game_p = &crate::test_support::game_path(r"");
        if !game_p.join("abdata").ok_is_dir() {
            return;
        }
        let card_p =
            &crate::test_support::game_path(r"\UserData\chara\female\KK_091207.png");
        if !card_p.ok_is_file() {
            return;
        }
        let mut rust = std::mem::MaybeUninit::<OkRustBindings>::uninit();
        let u = OkUnrealBindings { log: None };
        assert_eq!(unsafe { ok_register_bindings(u, rust.as_mut_ptr()) }, 0);
        let rust = unsafe { rust.assume_init() };
        let game = CString::new(game_p.to_string_lossy().as_ref()).unwrap();
        let card = CString::new(card_p.to_string_lossy().as_ref()).unwrap();
        let mut sess: *mut OkSession = ptr::null_mut();
        let mut err = [0u8; 512];
        let rc = unsafe {
            (rust.session_open)(
                game.as_ptr(),
                card.as_ptr(),
                0,
                &mut sess,
                err.as_mut_ptr() as *mut c_char,
                err.len() as i32,
            )
        };
        assert_eq!(rc, 0, "open failed");
        assert!(!sess.is_null());
        let n = unsafe { (rust.part_count)(sess) };
        assert!(n > 0, "part_count={n}");
        let mut view = std::mem::MaybeUninit::<OkMeshView>::zeroed();
        assert_eq!(unsafe { (rust.part_at)(sess, 0, view.as_mut_ptr()) }, 0);
        let view = unsafe { view.assume_init() };
        assert!(view.n_verts > 0);
        let n_body = unsafe { (rust.shape_body)(sess, ptr::null_mut(), 0) };
        let mut body = vec![0.0f32; n_body.max(1) as usize];
        unsafe { (rust.shape_body)(sess, body.as_mut_ptr(), body.len() as i32) };
        let n_face = unsafe { (rust.shape_face)(sess, ptr::null_mut(), 0) };
        let mut face = vec![0.0f32; n_face.max(1) as usize];
        unsafe { (rust.shape_face)(sess, face.as_mut_ptr(), face.len() as i32) };
        if !body.is_empty() {
            body[0] = 1.0;
        }
        assert_eq!(
            unsafe {
                (rust.apply_shape)(
                    sess,
                    body.as_ptr(),
                    body.len() as i32,
                    face.as_ptr(),
                    face.len() as i32,
                )
            },
            0
        );
        assert_eq!(unsafe { (rust.skin)(sess) }, 0);
        let mut view2 = std::mem::MaybeUninit::<OkMeshView>::zeroed();
        assert_eq!(unsafe { (rust.part_at)(sess, 0, view2.as_mut_ptr()) }, 0);
        let view2 = unsafe { view2.assume_init() };
        assert_eq!(view2.n_verts, view.n_verts);
        assert!(!view2.positions.is_null());
        unsafe { (rust.session_free)(sess) };
    }
}

#[no_mangle]
pub unsafe extern "C" fn ok_editor_decode_mods(data:*const u8,len:i32,out:*mut u8,cap:i32)->i32 {
    if len<0 || (len>0 && data.is_null()){return -1;}
    let bytes=if len==0 {&[][..]}else{std::slice::from_raw_parts(data,len as usize)};
    let Ok(mods)=crate::editor_mods::decode(bytes) else{return -1;};
    let Ok(json)=serde_json::to_vec(&mods) else{return -1;};copy_resource(&json,out,cap)
}
#[no_mangle]
pub unsafe extern "C" fn ok_editor_encode_mods(data:*const u8,len:i32,json:*const c_char,out:*mut u8,cap:i32)->i32 {
    if len<0 || (len>0 && data.is_null()) || json.is_null(){return -1;}
    let bytes=if len==0 {&[][..]}else{std::slice::from_raw_parts(data,len as usize)};
    let Ok(mods)=serde_json::from_slice::<crate::editor_mods::EditorMods>(CStr::from_ptr(json).to_bytes()) else{return -1;};
    let Ok(bytes)=crate::editor_mods::encode(bytes,&mods) else{return -1;};copy_resource(&bytes,out,cap)
}
#[no_mangle]
pub unsafe extern "C" fn ok_editor_apply_mods(s:*mut OkSession,json:*const c_char,coordinate:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};if json.is_null() || coordinate<0{return -1;}
    let Ok(mut mods)=serde_json::from_slice::<crate::editor_mods::EditorMods>(CStr::from_ptr(json).to_bytes()) else{return -1;};
    if !crate::editor_mods::valid(&mods){return -1;}
    for b in &mut mods.abm {let active=b.for_coord(coordinate as usize);b.coord=vec![active];}
    s.style_card_abm=None;
    if s.abm!=mods.abm{s.abm=mods.abm;let body=s.shape_body.clone();let face=s.shape_face.clone();s.apply_shape(&body,&face);}let changed=crate::pregnancy::apply(s,&mods.pregnancy);if changed{2}else{0}
}

/// `ok_editor_apply_mods` and then the card's sliders (`body`/`face`; empty = the session's), as a card's load applies
/// them. The mods' bone modifiers rebuild the shape, so the two calls built it twice (first with the session's
/// values, ~0.12 s each). With no pregnancy edit to apply (that one reads the shaped body) the bone modifiers are set
/// and the shape is built once with the card's values; otherwise the two steps run as before. Returns as
/// `ok_editor_apply_mods` (editor_mods::apply_with_shape).
#[no_mangle]
pub unsafe extern "C" fn ok_editor_apply_mods_shape(s:*mut OkSession,json:*const c_char,coordinate:i32,body:*const f32,n_body:i32,face:*const f32,n_face:i32)->i32 {
    let Some(sess)=sess_ref(s) else{return -1;};if json.is_null()||coordinate<0{return -1;}
    let Ok(mut mods)=serde_json::from_slice::<crate::editor_mods::EditorMods>(CStr::from_ptr(json).to_bytes()) else{return -1;};
    if !crate::editor_mods::valid(&mods){return -1;}
    for b in &mut mods.abm {let active=b.for_coord(coordinate as usize);b.coord=vec![active];}
    let slice=|p:*const f32,n:i32,own:&Vec<f32>|->Vec<f32>{if p.is_null()||n<=0{own.clone()}else{std::slice::from_raw_parts(p,n as usize).to_vec()}};
    let body=slice(body,n_body,&sess.shape_body);let face=slice(face,n_face,&sess.shape_face);
    if body.iter().chain(&face).any(|v|!v.is_finite()){return -1;}
    crate::editor_mods::apply_with_shape(sess,&mods,&body,&face)
}

/// A style's bone modifiers on top of the card's (JSON list of abmx::AbmBone; empty gives the card's back). They take effect
/// with the next shape or pose.
#[no_mangle]
pub unsafe extern "C" fn ok_set_style_bones(s:*mut OkSession,json:*const c_char)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};if json.is_null(){return -1;}
    let Ok(bones)=serde_json::from_slice::<Vec<crate::abmx::AbmBone>>(CStr::from_ptr(json).to_bytes()) else{return -1;};
    s.set_style_bones(&bones);0
}

/// How the bust (part 0) or the hips (part 1) move, for every character (dbone::ver02::PartPhysics): mode 0 the
/// original verlet, 1 pudding, 2 (hips) the prefab's values; softness < 0 the card's or the default. Takes effect when a
/// character's body dynamics are built again (`ok_session_refresh_body_physics`, a load or a shape change).
#[no_mangle]
pub extern "C" fn ok_set_body_part_physics(part:i32,mode:i32,softness:f32)->i32 {
 if !(0..=1).contains(&part){return -1;}
 if crate::dbone::ver02::set_part_physics(part as usize,crate::dbone::ver02::PartPhysics{mode,softness}){0}else{-1}
}
/// The eyes past the source's limits for every character (eye_look::set_unlimited; on by default): the look follows
/// past the pattern's angles and the iris moves on past them in proportion. 0 keeps the source's limits.
#[no_mangle]
pub extern "C" fn ok_set_eye_look_unlimited(enabled:i32,most:f32)->i32 {crate::eye_look::set_unlimited(enabled!=0);crate::eye_look::set_most(most);0}
/// Her skin where he lifts it cut finer (belly_bulge::refine), one-on-one only: once, after opening, before the mesh is
/// built. The vertices added, -1 without a session.
#[no_mangle]
pub unsafe extern "C" fn ok_session_refine_belly(s:*mut OkSession)->i32 {
 let Some(s)=sess_ref(s)else{return -1;};crate::belly_bulge::refine(s) as i32
}
/// Builds this character's body dynamics again with the settings now (ok_set_body_part_physics).
#[no_mangle]
pub unsafe extern "C" fn ok_session_refresh_body_physics(s:*mut OkSession)->i32 {
 // Built again on the next step from the new settings (the live shape refresh only renews the bust's references, and
 // only when the shape changed: the modes showed no difference in H, 2026-11-03).
 let Some(s)=sess_ref(s)else{return -1;};s.body_dynamic_runtime=None;0
}
/// Her clothes' and accessories' DynamicBone chains as simulated now, as JSON (the reader's ok.Debug.DynamicChains).
/// Query with a null `out` for the size, then copy; -1 on failure.
/// 挂到别的饰品那一格：这一套收进来的条目数、其中真的拿到父饰品解算後挂点的数目，与条目本身。
/// JSON。`out` 给 null 可以先问长度。完成定义的第三条腿（与画面独立的读数）。
/// **静止时也把挂点套上去。**开卡时鉴链还没解出来（那时算不出来），
/// 而载入全部做完之後可以 ⇒ 由 UE 在载入後显式呼叫一次。
///
/// 不这么做的话：静止画在降级点、播放画在挂点，**开始播放的瞬间会跳 ~20 cm**
/// （2026-12-11 实机：136.71 → 116.77）。
/// 回传真的写进去的 part 数，`-1` 表示 session 无效。
#[no_mangle]
pub unsafe extern "C" fn ok_session_apply_acc_parents_at_rest(s:*mut OkSession)->i32 {
    let Some(sess)=s.as_mut() else { return -1 };
    sess.apply_acc_parents_at_rest();
    sess.ext_parent_part_count()
}
/// **刚性子换父的 neutral**：回「这个跟随骨所属的刚性子，它**旧父**的世界矩阵」。
///
/// UE 的 `CaptureRigidFollowerNeutral` 拿它当 neutral ⇒
/// `delta = neutral⁻¹ × new_bone_world` ＝ 「搬过去 ＋ 跟着动」，**每帧重算、按构造幂等**。
/// 回 `0` ＝ 这根骨不是换父来的（照旧用当下的骨姿势当 neutral）。
#[no_mangle]
pub unsafe extern "C" fn ok_session_rigid_reparent_neutral(
    s: *mut OkSession, name: *const std::os::raw::c_char, out: *mut f32) -> i32 {
    let Some(sess) = sess_ref(s) else { return 0 };
    if name.is_null() || out.is_null() { return 0 }
    let Ok(n) = std::ffi::CStr::from_ptr(name).to_str() else { return 0 };
    let Some(m) = sess.rigid_reparent_neutral(n) else { return 0 };
    let dst = std::slice::from_raw_parts_mut(out, 16);
    for r in 0..4 { for c in 0..4 { dst[r * 4 + c] = m[r][c]; } }
    1
}
#[no_mangle]
pub unsafe extern "C" fn ok_session_acc_parents_json(s:*mut OkSession,out:*mut u8,cap:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    let Ok(bytes)=serde_json::to_vec(&s.acc_parents_report()) else{return -1;};
    copy_resource(&bytes,out,cap)
}
#[no_mangle]
pub unsafe extern "C" fn ok_session_dynamic_chains_json(s:*mut OkSession,out:*mut u8,cap:i32)->i32 {
    let Some(s)=sess_ref(s) else{return -1;};
    let Ok(bytes)=serde_json::to_vec(&s.dynamic_chains_report()) else{return -1;};
    copy_resource(&bytes,out,cap)
}
/// Her dynamics (accessory and hair chains, clothes chains, body) back to rest, built again on the next step: a replay
/// from a known start reaches the same pose at the same time (the reader's ok.Anim.SetTime). 0 on success.
#[no_mangle]
pub unsafe extern "C" fn ok_session_reset_dynamics(s:*mut OkSession)->i32 {
 let Some(s)=sess_ref(s)else{return -1;};s.reset_dynamic_accessories();s.body_dynamic_runtime=None;s.clothes_dynamic_runtime=None;0
}
/// ChaControl.playDynamicBoneBust: body dynamics of `kind` (0 bust L, 1 bust R, 2 hip L, 3 hip R) on (`enabled` != 0)
/// or held still on the animated pose. 0 done, -1 a bad session or kind.
#[no_mangle]
pub unsafe extern "C" fn ok_session_set_body_dynamic_enabled(s:*mut OkSession,kind:i32,enabled:i32)->i32 {
 let Some(s)=sess_ref(s)else{return -1;};if !(0..=3).contains(&kind){return -1;}
 if s.set_body_dynamic_enabled(kind as usize,enabled!=0){0}else{-1}
}
#[no_mangle]
pub unsafe extern "C" fn ok_editor_body_physics(s:*mut OkSession,softness:f32,weight:f32)->i32 {
 let Some(s)=sess_ref(s)else{return -1;};if !softness.is_finite()||!weight.is_finite(){return -1;}
 if s.bust_softness==softness&&s.bust_weight==weight{return 0;}
 s.bust_softness=softness;s.bust_weight=weight;let body=s.shape_body.clone();let face=s.shape_face.clone();s.apply_shape_live(&body,&face);0
}

/// Common contact recipe is evaluated between Animator helpers and physics.
/// This API owns no global state and cannot mutate another character's session.
#[no_mangle]
pub unsafe extern "C" fn ok_session_apply_contact_frame(s:*mut OkSession,t:f32,dt:f32,json:*const u8,len:i32)->i32 {
 let Some(s)=sess_ref(s)else{return -1;};
 if json.is_null()||len<=0||len>16384||!t.is_finite()||t<0.||!dt.is_finite()||dt<0.||dt>1.{return -1;}
 let Some(recipe)=crate::point_contact::Recipe::parse(std::slice::from_raw_parts(json,len as usize))else{return -1;};
 let duration=s.anim_duration();if !duration.is_finite()||duration<=0.{return -1;}
 s.sample_paired_frame(t);
 let Some(body)=s.body_skel.as_mut()else{return -1;};
 if !recipe.apply(body,(t/duration).clamp(0.,1.)){return -1;}
 s.finish_paired_dynamics(dt);0
}

/// Copy the live session for a low-poly companion export. Game thread only;
/// the returned handle owns no session state. Free with `ok_lowpoly_free`.
#[no_mangle]
pub unsafe extern "C" fn ok_lowpoly_capture(s:*mut OkSession,err:*mut c_char,cap:i32)->*mut std::ffi::c_void {
    let Some(s)=sess_ref(s)else{write_err(err,cap,"no session");return ptr::null_mut();};
    match crate::run_no_panic(std::panic::AssertUnwindSafe(||crate::lowpoly::capture(s))) {
        Ok(source)=>Box::into_raw(Box::new(source)) as *mut std::ffi::c_void,
        Err(e)=>{write_err(err,cap,&e);ptr::null_mut()}
    }
}

/// Remesh and write `<card>.lowpoly.glb` and `<card>.lowpoly.json`. Safe on a
/// worker thread; `budget<=0` uses the default whole-character budget.
#[no_mangle]
pub unsafe extern "C" fn ok_lowpoly_export(h:*const std::ffi::c_void,card:*const c_char,budget:i32,
    summary:*mut c_char,summary_cap:i32,err:*mut c_char,cap:i32)->i32 {
    if h.is_null()||card.is_null(){write_err(err,cap,"missing low-poly source or card path");return 1;}
    let source=&*(h as *const crate::lowpoly::Source);
    let Ok(card)=CStr::from_ptr(card).to_str()else{write_err(err,cap,"card path is not UTF-8");return 1;};
    let budget=if budget>0{budget as usize}else{crate::lowpoly::DEFAULT_TRIANGLE_BUDGET};
    let (glb,report)=crate::lowpoly::companion_paths(std::path::Path::new(card));
    match crate::run_no_panic(std::panic::AssertUnwindSafe(||crate::lowpoly::export(source,&glb,&report,budget))) {
        Ok(json)=>{
            let remeshed=json["parts"].as_array().map_or(0,|p|p.iter().filter(|r|r["method"]=="remeshed").count());
            write_err(summary,summary_cap,&format!("{} → {} triangles, {} bones, {} parts remeshed",
                json["source_triangles"],json["low_triangles"],json["bones"],remeshed));0
        }
        Err(e)=>{write_err(err,cap,&e);1}
    }
}

#[no_mangle]
pub unsafe extern "C" fn ok_lowpoly_free(h:*mut std::ffi::c_void) {
    if !h.is_null(){drop(Box::from_raw(h as *mut crate::lowpoly::Source));}
}

// ------------------------------------------------------------ OK model editor

fn okmodel_view(lib: *const c_char, id: *const c_char) -> Result<crate::okmodel_view::ModelView, String> {
    let lib = unsafe { cstr_opt(lib) }.ok_or("library path missing")?;
    let id = unsafe { cstr_opt(id) }.ok_or("model id missing")?;
    let id = crate::oklib::id_from_hex_pub(&id).ok_or("bad model id")?;
    crate::okmodel_view::ModelView::open(std::path::Path::new(&lib), id)
}
fn copy_text(text: &str, out: *mut u8, cap: i32) -> i32 {
    let bytes = text.as_bytes();
    if !out.is_null() && cap as usize >= bytes.len() { unsafe { ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()); } }
    bytes.len() as i32
}
/// Model contents as JSON. Returns the byte length (call again with a buffer
/// at least that large); -1 on error (message in `out`).
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_info(lib: *const c_char, id: *const c_char, out: *mut u8, cap: i32) -> i32 {
    let root = cstr_opt(lib).unwrap_or_default();
    match crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || okmodel_view(lib, id).map(|v| v.contents().to_string()))) {
        Ok(json) => copy_text(&json, out, cap),
        Err(e) => { copy_text(&e, out, cap); -1 }
    }
}
/// One prefab of a model as a preview session (render with the normal session path).
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_open_session(lib: *const c_char, id: *const c_char, prefab: *const c_char, include_disabled: i32,
    out: *mut *mut OkSession, err: *mut c_char, cap: i32) -> i32 {
    if out.is_null() { return 1; }
    *out = ptr::null_mut();
    let prefab = cstr_opt(prefab).unwrap_or_default();
    let root = cstr_opt(lib).unwrap_or_default();
    match crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || okmodel_view(lib, id)?.prefab_session(&prefab, include_disabled != 0))) {
        Ok(s) => { *out = Box::into_raw(Box::new(s)); 0 }
        Err(e) => { write_err(err, cap, &e); 1 }
    }
}
/// A prefab with an Animator of its own (`skinned_item`): its skinned meshes and transform tree from a library model.
/// Draw it with `ok_okmodel_open_session` of the same prefab and pose that session with `ok_skinned_item_pose_session`.
#[no_mangle]
pub unsafe extern "C" fn ok_skinned_item_open(lib: *const c_char, id: *const c_char, prefab: *const c_char,
    out: *mut *mut crate::skinned_item::SkinnedItem, err: *mut c_char, cap: i32) -> i32 {
    if out.is_null() { return 1; }
    *out = ptr::null_mut();
    let prefab = cstr_opt(prefab).unwrap_or_default();
    let root = cstr_opt(lib).unwrap_or_default();
    let id = cstr_opt(id).unwrap_or_default();
    match crate::run_no_panic(|| crate::skinned_item::open_library(std::path::Path::new(&root), &id, &prefab)) {
        Ok(item) => { *out = Box::into_raw(Box::new(item)); 0 }
        Err(e) => { write_err(err, cap, &e); 1 }
    }
}
#[no_mangle]
pub unsafe extern "C" fn ok_skinned_item_close(item: *mut crate::skinned_item::SkinnedItem) {
    if !item.is_null() { drop(Box::from_raw(item)); }
}
/// Poses the item at `t` seconds into `state` (a playable key of `anim_root`, e.g. from `ok_controller_layer_state`),
/// `values_json` = {"parameter": value, …} (nullable), and writes its vertices into `session`'s parts of the same names.
/// Returns the parts written, -1 on error.
#[no_mangle]
pub unsafe extern "C" fn ok_skinned_item_pose_session(item: *mut crate::skinned_item::SkinnedItem, session: *mut OkSession,
    anim_root: *const c_char, state: *const c_char, t: f32, values_json: *const c_char) -> i32 {
    if item.is_null() || session.is_null() || !t.is_finite() { return -1; }
    let (Some(root), Some(state)) = (cstr_opt(anim_root), cstr_opt(state)) else { return -1; };
    let values: std::collections::HashMap<String, f32> = cstr_opt(values_json).and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default();
    let (item, session) = (std::panic::AssertUnwindSafe(&mut *item), std::panic::AssertUnwindSafe(&mut *session));
    crate::run_no_panic(move || { let (std::panic::AssertUnwindSafe(item), std::panic::AssertUnwindSafe(session)) = (item, session);
        item.sample(std::path::Path::new(&root), &state, t, &values); Ok::<_, String>(item.write_session(session) as i32) }).unwrap_or(-1)
}
/// `key` with the controller's override layer `layer` switched on (`on` != 0) or off (`anim::key_with_layer`), as a
/// playable key into `out`; returns the byte length (larger than cap: nothing written), -1 when it does not compose.
#[no_mangle]
pub unsafe extern "C" fn ok_key_with_layer(anim_root: *const c_char, key: *const c_char, layer: i32, on: i32, out: *mut u8, cap: i32) -> i32 {
    let (Some(root), Some(key)) = (cstr_opt(anim_root), cstr_opt(key)) else { return -1; };
    if layer <= 0 { return -1; }
    match crate::run_no_panic(|| Ok::<_, String>(crate::anim::key_with_layer(std::path::Path::new(&root), &key, layer as usize, on != 0))) {
        Ok(Some(k)) => copy_text(&k, out, cap),
        _ => -1,
    }
}
/// A card's skin colour (ChaFileBody.skinMainColor, sRGB RGBA as the card stores it) into out[0..4]: 0, or -1 (no card).
/// HandCtrl.Init colours the caressing hand with his (SetHandColor -> the hand material's _Color).
#[no_mangle]
pub unsafe extern "C" fn ok_card_skin_color(card: *const c_char, out: *mut f32) -> i32 {
    let Some(card) = cstr_opt(card) else { return -1; };
    if out.is_null() { return -1; }
    match crate::run_no_panic(|| crate::card::parse_card(std::path::Path::new(&card))) {
        Ok(info) => { std::ptr::copy_nonoverlapping(info.skin_color.as_ptr(), out, 4); 0 }
        Err(_) => -1,
    }
}
/// The state of a controller in a `states:` source: on override layer `layer` (> 0, its index in the controller) or
/// its base state (`layer` <= 0), as `source|label` into `out`; returns the byte length (larger than cap: nothing
/// written), -1 when the controller has no such state.
#[no_mangle]
pub unsafe extern "C" fn ok_controller_layer_state(anim_root: *const c_char, source: *const c_char, owner: *const c_char, layer: i32, out: *mut u8, cap: i32) -> i32 {
    let (Some(root), Some(source), Some(owner)) = (cstr_opt(anim_root), cstr_opt(source), cstr_opt(owner)) else { return -1; };
    let root = std::path::Path::new(&root);
    let key = crate::run_no_panic(|| Ok::<_, String>(if layer > 0 { crate::anim::controller_layer_state(root, &source, &owner, layer as usize) } else { crate::anim::controller_base_state(root, &source, &owner) })).ok().flatten();
    match key { Some(k) => copy_text(&k, out, cap), None => -1 }
}
/// `ok_okmodel_open_session` with Studio item FK: `fk_json` = [[bone, [x, y, z]], …] (local Unity Euler degrees).
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_open_session_fk(lib: *const c_char, id: *const c_char, prefab: *const c_char, include_disabled: i32,
    fk_json: *const c_char, out: *mut *mut OkSession, err: *mut c_char, cap: i32) -> i32 {
    if out.is_null() { return 1; }
    *out = ptr::null_mut();
    let prefab = cstr_opt(prefab).unwrap_or_default();
    let root = cstr_opt(lib).unwrap_or_default();
    // An array is the FK alone; an object is {"fk": [...], "material": ItemMaterialEdits}.
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum Options { Fk(Vec<(String, [f32; 3])>), Full { #[serde(default)] fk: Vec<(String, [f32; 3])>, #[serde(default)] material: crate::okmodel_view::ItemMaterialEdits } }
    let (fk, edits) = match serde_json::from_str(&cstr_opt(fk_json).unwrap_or_else(|| "[]".into())) {
        Ok(Options::Fk(fk)) => (fk, Default::default()),
        Ok(Options::Full { fk, material }) => (fk, material),
        Err(e) => { write_err(err, cap, &format!("item FK: {e}")); return 1; }
    };
    match crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || okmodel_view(lib, id)?.prefab_session_edited(&prefab, include_disabled != 0, &fk, &edits))) {
        Ok(s) => { *out = Box::into_raw(Box::new(s)); 0 }
        Err(e) => { write_err(err, cap, &e); 1 }
    }
}
/// Bones a prefab's skinned meshes follow (item FK), JSON array of names; returns the byte length (larger than `cap`: nothing written).
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_fk_bones(lib: *const c_char, id: *const c_char, prefab: *const c_char, out: *mut u8, cap: i32) -> i32 {
    let prefab = cstr_opt(prefab).unwrap_or_default();
    let root = cstr_opt(lib).unwrap_or_default();
    let bones = crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || okmodel_view(lib, id).map(|v| v.fk_bones(&prefab)))).unwrap_or_default();
    copy_text(&serde_json::to_string(&bones).unwrap(), out, cap)
}
/// Studio item patterns of the OK base library as JSON [[id, name], ...] (`out` null / `cap` 0: the size).
#[no_mangle]
pub unsafe extern "C" fn ok_studio_patterns(lib: *const c_char, out: *mut u8, cap: i32) -> i32 {
    let root = cstr_opt(lib).unwrap_or_default();
    let list = crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || Ok(crate::studio_patterns(std::path::Path::new(&root))))).unwrap_or_default();
    crate::ffi::copy_resource(serde_json::to_string(&list).unwrap_or_default().as_bytes(), out, cap)
}
/// One Studio item pattern's mask texture (PNG) from the OK base library (`out` null / `cap` 0: the size; -1: none).
#[no_mangle]
pub unsafe extern "C" fn ok_studio_pattern_png(lib: *const c_char, id: i32, out: *mut u8, cap: i32) -> i32 {
    let root = cstr_opt(lib).unwrap_or_default();
    let png = crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || crate::studio_pattern_png(std::path::Path::new(&root), id).ok_or_else(|| "no pattern".to_string()))).ok();
    match png { Some(b) => crate::ffi::copy_resource(&b, out, cap), None => -1 }
}
/// PNG of texture `name` in game bundle `bundle` from the OK base library (e.g. a Studio filter LUT): the byte
/// count (copied when it fits `cap`), -1 when there is no such texture.
#[no_mangle]
pub unsafe extern "C" fn ok_studio_texture_png(lib: *const c_char, bundle: *const c_char, name: *const c_char, out: *mut u8, cap: i32) -> i32 {
    let (root, bundle, name) = (cstr_opt(lib).unwrap_or_default(), cstr_opt(bundle).unwrap_or_default(), cstr_opt(name).unwrap_or_default());
    let png = crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || crate::studio_items::texture_png(std::path::Path::new(&root), &bundle, &name).ok_or_else(|| "no texture".to_string()))).ok();
    match png { Some(b) => crate::ffi::copy_resource(&b, out, cap), None => -1 }
}
/// The eye set of eyes pattern `ptn` (cha_eyeset row, `eye_set::EyeSet` as JSON, plus "changes_parts") from the OK
/// base library's lists: the byte count (copied when it fits `cap`), -1 when the lists have no eye sets.
#[no_mangle]
pub unsafe extern "C" fn ok_eye_set_json(lib: *const c_char, ptn: i32, out: *mut u8, cap: i32) -> i32 {
    let root = cstr_opt(lib).unwrap_or_default();
    let json = crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || {
        let set = crate::eye_set::eye_set(std::path::Path::new(&root), ptn).ok_or_else(|| "no eye set".to_string())?;
        let mut v = serde_json::to_value(&set).map_err(|e| e.to_string())?;
        v["changes_parts"] = serde_json::Value::Bool(set.changes_parts());
        Ok(v.to_string())
    })).ok();
    match json { Some(s) => crate::ffi::copy_resource(s.as_bytes(), out, cap), None => -1 }
}
/// Prefab-space transform of a node of a library model's prefab (Unity: position metres, quaternion xyzw, scale):
/// `out` takes 10 floats. 0 found, 1 not found (or the model's hierarchy is not recorded: `--oklib studio-nodes`).
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_node_world(lib: *const c_char, id: *const c_char, prefab: *const c_char, node: *const c_char, out: *mut f32) -> i32 {
    if out.is_null() { return 1; }
    let (prefab, node, root) = (cstr_opt(prefab).unwrap_or_default(), cstr_opt(node).unwrap_or_default(), cstr_opt(lib).unwrap_or_default());
    let found = crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || okmodel_view(lib, id).map(|v| {
        let h = v.hierarchy(&prefab);
        h.find(&node).and_then(|i| h.node_world(i))
    }))).ok().flatten();
    let Some((p, r, s)) = found else { return 1; };
    let values = [p[0], p[1], p[2], r[0], r[1], r[2], r[3], s[0], s[1], s[2]];
    std::ptr::copy_nonoverlapping(values.as_ptr(), out, 10);
    0
}
/// Render-to-texture cameras of a library model's prefab (a Studio camera item) as JSON: `okmodel_view::render_cameras`.
/// Returns the byte length (larger than `cap`: nothing written).
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_render_cameras(lib: *const c_char, id: *const c_char, prefab: *const c_char, out: *mut u8, cap: i32) -> i32 {
    let (prefab, root) = (cstr_opt(prefab).unwrap_or_default(), cstr_opt(lib).unwrap_or_default());
    let cameras = crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || okmodel_view(lib, id).map(|v| v.render_cameras(&prefab)))).unwrap_or_default();
    copy_text(&serde_json::to_string(&cameras).unwrap(), out, cap)
}
/// Realtime lights of a prefab (a Studio map's lamps, okmodel_view::map_lights): JSON array; out null / cap 0: size.
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_map_lights(lib: *const c_char, id: *const c_char, prefab: *const c_char, out: *mut u8, cap: i32) -> i32 {
    let (prefab, root) = (cstr_opt(prefab).unwrap_or_default(), cstr_opt(lib).unwrap_or_default());
    let lights = crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || okmodel_view(lib, id).map(|v| v.map_lights(&prefab)))).unwrap_or_default();
    copy_text(&serde_json::to_string(&lights).unwrap(), out, cap)
}
/// 1 when a map prefab's SunLightInfo times are a KK-era map's (0, 1, 2 = day, evening, night) that OK numbers one higher
/// (okmodel_view::sun_times_shifted); 0 when not; -1 on error.
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_sun_times_shifted(lib: *const c_char, id: *const c_char, prefab: *const c_char) -> i32 {
    let (prefab, root) = (cstr_opt(prefab).unwrap_or_default(), cstr_opt(lib).unwrap_or_default());
    match crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || Ok(okmodel_view(lib, id)?.sun_times_shifted(&prefab)))) {
        Ok(true) => 1, Ok(false) => 0, Err(_) => -1,
    }
}
/// PNG of a map lamp's cookie (okmodel_view::map_light_cookie). Returns the length; -1 when the lamp has none.
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_map_light_cookie(lib: *const c_char, id: *const c_char, prefab: *const c_char, node: i32, out: *mut u8, cap: i32) -> i32 {
    let (prefab, root) = (cstr_opt(prefab).unwrap_or_default(), cstr_opt(lib).unwrap_or_default());
    match crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || okmodel_view(lib, id)?.map_light_cookie(&prefab, node).ok_or_else(|| "no cookie".to_string()))) {
        Ok(png) => { if !out.is_null() && cap as usize >= png.len() { ptr::copy_nonoverlapping(png.as_ptr(), out, png.len()); } png.len() as i32 }
        Err(_) => -1,
    }
}
/// Current edits (JSON) of a model.
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_edits_get(lib: *const c_char, id: *const c_char, out: *mut u8, cap: i32) -> i32 {
    let (Some(lib), Some(id)) = (cstr_opt(lib), cstr_opt(id).and_then(|i| crate::oklib::id_from_hex_pub(&i))) else { return -1 };
    copy_text(&serde_json::to_string_pretty(&crate::okmodel_edit::load(std::path::Path::new(&lib), &id)).unwrap(), out, cap)
}
/// Replace the edits of a model (JSON; an empty object removes them).
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_edits_set(lib: *const c_char, id: *const c_char, json: *const c_char, err: *mut c_char, cap: i32) -> i32 {
    let result = (|| {
        let lib = cstr_opt(lib).ok_or("library path missing")?;
        let id = cstr_opt(id).and_then(|i| crate::oklib::id_from_hex_pub(&i)).ok_or("bad model id")?;
        let edits: crate::okmodel_edit::ModelEdits = serde_json::from_str(&cstr_opt(json).ok_or("edits missing")?).map_err(|e| e.to_string())?;
        crate::okmodel_edit::save(std::path::Path::new(&lib), &id, edits)?;
        crate::unity::clear_bundle_cache();
        Ok::<_, String>(())
    })();
    match result { Ok(()) => 0, Err(e) => { write_err(err, cap, &e); 1 } }
}
/// The first prefab of a model with shown meshes (a scene item's default), written to `out`; 1 when there is none.
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_first_prefab(lib: *const c_char, id: *const c_char, out: *mut c_char, cap: i32) -> i32 {
    let root = cstr_opt(lib).unwrap_or_default();
    match crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || okmodel_view(lib, id)?.first_shown_prefab().ok_or_else(|| "the model has no prefab with meshes".to_string()))) {
        Ok(name) => { write_err(out, cap, &name); 0 }
        Err(e) => { write_err(out, cap, &e); 1 }
    }
}
/// Studio FK rotation handle: Unity local Euler degrees turned by `degrees` about the bone's own local axis
/// (0 X, 1 Y, 2 Z), written back as Unity Euler degrees (the order FK stores).
#[no_mangle]
pub unsafe extern "C" fn ok_unity_euler_rotate(euler: *const f32, axis: i32, degrees: f32, out: *mut f32) -> i32 {
    if euler.is_null() || out.is_null() || !(0..3).contains(&axis) || !degrees.is_finite() { return -1; }
    let e = std::slice::from_raw_parts(euler, 3);
    let mut unit = [0.0f32; 3];
    unit[axis as usize] = 1.0;
    let q = crate::pose::quat_mul(crate::pose::euler_deg_to_quat([e[0], e[1], e[2]]), crate::pose::quat_axis_angle(unit, degrees.to_radians()));
    let r = crate::pose::quat_to_unity_euler(q);
    std::ptr::copy_nonoverlapping(r.as_ptr(), out, 3);
    0
}
/// Timeline FK: the rotation `t` (0..1) of the way from Unity Euler degrees `a` to `b` (shortest arc), as Unity Euler degrees.
#[no_mangle]
pub unsafe extern "C" fn ok_unity_euler_slerp(a: *const f32, b: *const f32, t: f32, out: *mut f32) -> i32 {
    if a.is_null() || b.is_null() || out.is_null() || !t.is_finite() { return -1; }
    let (a, b) = (std::slice::from_raw_parts(a, 3), std::slice::from_raw_parts(b, 3));
    let qa = crate::pose::euler_deg_to_quat([a[0], a[1], a[2]]);
    let mut qb = crate::pose::euler_deg_to_quat([b[0], b[1], b[2]]);
    let mut dot: f32 = (0..4).map(|i| qa[i] * qb[i]).sum();
    if dot < 0.0 { qb = [-qb[0], -qb[1], -qb[2], -qb[3]]; dot = -dot; }
    let q = if dot > 0.9995 {
        let l: [f32; 4] = std::array::from_fn(|i| qa[i] + (qb[i] - qa[i]) * t);
        let n = l.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
        l.map(|v| v / n)
    } else {
        let th = dot.clamp(-1.0, 1.0).acos();
        let (sa, sb) = (((1.0 - t) * th).sin() / th.sin(), (t * th).sin() / th.sin());
        std::array::from_fn(|i| qa[i] * sa + qb[i] * sb)
    };
    let e = crate::pose::quat_to_unity_euler(q);
    std::ptr::copy_nonoverlapping(e.as_ptr(), out, 3);
    0
}
/// Convert a Unity quaternion `(x, y, z, w)` to Unity Euler degrees `(x, y, z)` (ZXY order).
#[no_mangle]
pub unsafe extern "C" fn ok_unity_quat_to_euler(q4: *const f32, out: *mut f32) -> i32 {
    if q4.is_null() || out.is_null() { return -1; }
    let q = std::slice::from_raw_parts(q4, 4);
    if !q.iter().all(|v| v.is_finite()) { return -1; }
    let e = crate::pose::quat_to_unity_euler([q[0], q[1], q[2], q[3]]);
    std::ptr::copy_nonoverlapping(e.as_ptr(), out, 3);
    0
}
/// KStudio scene import step 1 (`studio_scene::export`): JSON in `out` (needs a large buffer); 0 ok, 1 error.
#[no_mangle]
pub unsafe extern "C" fn ok_studio_scene_export(scene: *const c_char, out_dir: *const c_char, out: *mut c_char, cap: i32) -> i32 {
    let result = (|| {
        let scene = cstr_opt(scene).ok_or("scene path missing")?;
        let dir = cstr_opt(out_dir).ok_or("output folder missing")?;
        let json = crate::studio_scene::export(std::path::Path::new(&scene), std::path::Path::new(&dir))?;
        let text = serde_json::to_string(&json).map_err(|e| e.to_string())?;
        if text.len() + 1 > cap.max(0) as usize { return Err(format!("needs {} bytes", text.len() + 1)); }
        Ok(text)
    })();
    match result { Ok(json) => { write_err(out, cap, &json); 0 } Err(e) => { write_err(out, cap, &e); 1 } }
}
/// `shader_states::ensure_in_background` for the game folder and base library (either missing: nothing).
#[no_mangle]
pub unsafe extern "C" fn ok_studio_shader_states_ensure(game: *const c_char, lib: *const c_char) {
    if let (Some(game), Some(lib)) = (cstr_opt(game), cstr_opt(lib)) {
        crate::shader_states::ensure_in_background(std::path::PathBuf::from(game), std::path::PathBuf::from(lib));
    }
}
/// KK Studio pose file -> JSON (`studio_pose::Pose`) in `out`; 0 ok, 1 error (message in `out`).
#[no_mangle]
pub unsafe extern "C" fn ok_studio_pose_read(path: *const c_char, out: *mut c_char, cap: i32) -> i32 {
    let result = (|| {
        let path = cstr_opt(path).ok_or("pose path missing")?;
        let pose = crate::studio_pose::read(&std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?)?;
        serde_json::to_string(&pose).map_err(|e| e.to_string())
    })();
    match result { Ok(json) => { write_err(out, cap, &json); 0 } Err(e) => { write_err(out, cap, &e); 1 } }
}
/// JSON (`studio_pose::Pose`) -> KK Studio pose file; 0 ok, 1 error (message in `err`).
#[no_mangle]
pub unsafe extern "C" fn ok_studio_pose_write(path: *const c_char, json: *const c_char, err: *mut c_char, cap: i32) -> i32 {
    let result = (|| {
        let path = cstr_opt(path).ok_or("pose path missing")?;
        let pose: crate::studio_pose::Pose = serde_json::from_str(&cstr_opt(json).ok_or("pose JSON missing")?).map_err(|e| e.to_string())?;
        if let Some(dir) = std::path::Path::new(&path).parent() { std::fs::create_dir_all(dir).map_err(|e| e.to_string())?; }
        std::fs::write(&path, crate::studio_pose::write(&pose)).map_err(|e| format!("{path}: {e}"))
    })();
    match result { Ok(()) => 0, Err(e) => { write_err(err, cap, &e); 1 } }
}
/// Save a model with its edits as a new library model; the new id (32 hex) is written to `out`.
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_save_as(lib: *const c_char, id: *const c_char, out: *mut c_char, cap: i32) -> i32 {
    let result = (|| {
        let lib = cstr_opt(lib).ok_or("library path missing")?;
        let id = cstr_opt(id).and_then(|i| crate::oklib::id_from_hex_pub(&i)).ok_or("bad model id")?;
        let new = crate::okmodel_edit::save_as(std::path::Path::new(&lib), &id)?;
        crate::unity::clear_bundle_cache();
        Ok::<_, String>(crate::oklib::id_hex(&new))
    })();
    match result { Ok(hex) => { write_err(out, cap, &hex); 0 } Err(e) => { write_err(out, cap, &e); 1 } }
}
/// PNG of a texture of a model (edits applied). Returns the length (see ok_okmodel_info).
#[no_mangle]
pub unsafe extern "C" fn ok_okmodel_texture_png(lib: *const c_char, id: *const c_char, name: *const c_char, out: *mut u8, cap: i32) -> i32 {
    let name = cstr_opt(name).unwrap_or_default();
    let root = cstr_opt(lib).unwrap_or_default();
    match crate::run_no_panic(|| crate::okmodel_view::with_library(std::path::Path::new(&root), || okmodel_view(lib, id)?.texture_png(&name).ok_or_else(|| "no such texture".to_string()))) {
        Ok(png) => { if !out.is_null() && cap as usize >= png.len() { ptr::copy_nonoverlapping(png.as_ptr(), out, png.len()); } png.len() as i32 }
        Err(_) => -1,
    }
}

#[no_mangle]
pub unsafe extern "C" fn ok_session_set_blush(s: *mut OkSession, rate: f32) -> i32 {
    let Some(session) = sess_ref(s) else { return 1; };
    if session.set_blush(rate) { 0 } else { 1 }
}

/// `paint_out_iris_highlights` on an image of `width` x `height` four-byte pixels: 1 when it changed anything.
#[no_mangle]
pub unsafe extern "C" fn ok_iris_without_highlights(pixels: *mut u8, width: i32, height: i32) -> i32 {
    if pixels.is_null() || width <= 0 || height <= 0 { return 0; }
    let (w, h) = (width as usize, height as usize);
    i32::from(crate::texture_bake::paint_out_iris_highlights(std::slice::from_raw_parts_mut(pixels, w * h * 4), w, h))
}

/// `recolor_iris` on an image of `width` x `height` BGRA pixels.
#[no_mangle]
pub unsafe extern "C" fn ok_iris_recolor(pixels: *mut u8, width: i32, height: i32, hue: f32, saturation: f32, value: f32) -> i32 {
    if pixels.is_null() || width <= 0 || height <= 0 {
        return 1;
    }
    let (w, h) = (width as usize, height as usize);
    crate::texture_bake::recolor_iris(std::slice::from_raw_parts_mut(pixels, w * h * 4), hue, saturation, value);
    0
}

/// `mark_iris` on an image of `width` x `height` BGRA pixels.
#[no_mangle]
pub unsafe extern "C" fn ok_iris_mark(pixels: *mut u8, width: i32, height: i32, shape: i32, across: f32, down: f32, opacity: f32, hue: f32, saturation: f32, value: f32) -> i32 {
    if pixels.is_null() || width <= 0 || height <= 0 {
        return 1;
    }
    let (w, h) = (width as usize, height as usize);
    crate::texture_bake::mark_iris(std::slice::from_raw_parts_mut(pixels, w * h * 4), w, h, shape, across, down, opacity, [hue, saturation, value]);
    0
}

#[no_mangle]
pub unsafe extern "C" fn ok_session_set_pupil_stretch(s: *mut OkSession, across: f32, down: f32) -> i32 {
    let Some(session) = sess_ref(s) else { return 1; };
    if session.set_pupil_stretch(across, down) { 0 } else { 1 }
}

#[no_mangle]
pub unsafe extern "C" fn ok_session_set_pupil_offset(s: *mut OkSession, x: f32, y: f32) -> i32 {
    let Some(session) = sess_ref(s) else { return 1; };
    if session.set_pupil_offset(x, y) { 0 } else { 1 }
}

#[no_mangle]
pub unsafe extern "C" fn ok_session_set_pupil_scale(s: *mut OkSession, scale: f32) -> i32 {
    let Some(session) = sess_ref(s) else { return 1; };
    if session.set_pupil_scale(scale) { 0 } else { 1 }
}

#[no_mangle]
pub unsafe extern "C" fn ok_session_set_iris_small(s: *mut OkSession, rate: f32) -> i32 {
    let Some(session) = sess_ref(s) else { return 1; };
    if session.set_iris_small(rate) { 0 } else { 1 }
}

unsafe fn write_sized_cstr(text: &str, out: *mut c_char, cap: i32) -> i32 {
    let bytes = text.as_bytes();
    let needed = (bytes.len() + 1) as i32;
    if out.is_null() || cap <= 0 {
        return needed;
    }
    if cap < needed {
        return -1;
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), out as *mut u8, bytes.len());
    *out.add(bytes.len()) = 0;
    bytes.len() as i32
}

/// Reads a `Timeline.dll` single-file or scene XML (`path_or_xml`; `is_path != 0` reads from disk) into JSON (`TimelineSceneData`); size-then-copy (`out` null / `cap <= 0`: needed bytes incl. NUL; `-1` on error).
#[no_mangle]
pub unsafe extern "C" fn ok_studio_timeline_read_xml(
    path_or_xml: *const c_char,
    is_path: i32,
    target_dic_key: i32,
    out: *mut c_char,
    cap: i32,
) -> i32 {
    let result = (|| {
        let src = cstr_opt(path_or_xml).ok_or("timeline XML path/text missing")?;
        let xml = if is_path != 0 {
            std::fs::read_to_string(&src).map_err(|e| format!("{src}: {e}"))?
        } else {
            src
        };
        let parsed = if target_dic_key >= 0 {
            crate::studio_scene_plugins::parse_timeline_single_xml(&xml, target_dic_key)
        } else {
            crate::studio_scene_plugins::parse_timeline_xml(&xml, &[])
        }
        .ok_or_else(|| "no supported Timeline tracks in XML".to_string())?;
        serde_json::to_string(&parsed).map_err(|e| e.to_string())
    })();
    match result {
        Ok(json) => write_sized_cstr(&json, out, cap),
        Err(e) => { write_err(out, cap, &e); -1 }
    }
}

/// Writes `TimelineSceneData` JSON to a `Timeline.dll` XML file at `path` (`single_file != 0` writes `<root GUID="" ...>`); 0 ok, 1 error.
#[no_mangle]
pub unsafe extern "C" fn ok_studio_timeline_write_xml(
    path: *const c_char,
    json: *const c_char,
    single_file: i32,
    err: *mut c_char,
    cap: i32,
) -> i32 {
    let result = (|| {
        let path = cstr_opt(path).ok_or("timeline XML output path missing")?;
        let raw_json = cstr_opt(json).ok_or("timeline JSON missing")?;
        let data: crate::studio_scene_plugins::TimelineSceneData =
            serde_json::from_str(&raw_json).map_err(|e| e.to_string())?;
        let xml = crate::studio_scene_plugins::write_timeline_xml(&data, single_file != 0);
        if let Some(dir) = std::path::Path::new(&path).parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
        }
        std::fs::write(&path, xml.as_bytes()).map_err(|e| format!("{path}: {e}"))
    })();
    match result {
        Ok(()) => 0,
        Err(e) => { write_err(err, cap, &e); 1 }
    }
}

/// Reads a VNGE `PoseSaveState` `.png` or `.txt` preset into JSON (`VngePosePreset`); size-then-copy (`out` null / `cap <= 0`: needed bytes incl. NUL; `-1` on error).
#[no_mangle]
pub unsafe extern "C" fn ok_studio_vnge_pose_read(path: *const c_char, out: *mut c_char, cap: i32) -> i32 {
    let result = (|| {
        let path = cstr_opt(path).ok_or("VNGE pose path missing")?;
        let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
        let preset = crate::vnge_ext::read_vnge_pose_preset(&bytes)?;
        serde_json::to_string(&preset).map_err(|e| e.to_string())
    })();
    match result {
        Ok(json) => write_sized_cstr(&json, out, cap),
        Err(e) => { write_err(out, cap, &e); -1 }
    }
}

/// Writes a VNGE `PoseSaveState` `.png` preset at `path`; 0 ok, 1 error.
#[no_mangle]
pub unsafe extern "C" fn ok_studio_vnge_pose_write(
    path: *const c_char,
    category: *const c_char,
    json: *const c_char,
    png_bytes: *const u8,
    png_len: i32,
    err: *mut c_char,
    cap: i32,
) -> i32 {
    let result = (|| {
        let path = cstr_opt(path).ok_or("VNGE pose output path missing")?;
        let cat = cstr_opt(category).unwrap_or_else(|| "sss/fposes/".into());
        let payload = cstr_opt(json).ok_or("VNGE pose JSON missing")?;
        let thumb = if !png_bytes.is_null() && png_len > 0 {
            Some(std::slice::from_raw_parts(png_bytes, png_len as usize))
        } else {
            None
        };
        let encoded = crate::vnge_ext::write_vnge_pose_preset(&cat, &payload, thumb);
        if let Some(dir) = std::path::Path::new(&path).parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
        }
        std::fs::write(&path, encoded).map_err(|e| format!("{path}: {e}"))
    })();
    match result {
        Ok(()) => 0,
        Err(e) => { write_err(err, cap, &e); 1 }
    }
}
