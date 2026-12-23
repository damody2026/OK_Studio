//! **Her hair's colours on screen without opening her again.** (Docs/READER_LIVE_EDIT_BODY.md, 頭髮顏色)
//!
//! The game writes a card's hair colours (`ChaControl.ChangeSettingHairColor`, `ChangeAccessoryColor`, KK_HairAccessoryCustomizer)
//! into the material of every hair renderer. An open does the same where the shader reads them, and bakes them into the texture
//! where it does not. Which of the two, and which colour of which hair, is said by the code that does it (`mark`, `baked`,
//! `turned`); `attach` reads that off at the open's end and leaves it on the part (`SessionPart::dye`), so it goes where the part
//! goes when her clothes are changed. A part whose colours come out as anything else than expected is not guessed at: then the
//! whole hair is opened again, as before.
use crate::card::{CardInfo, HairPart};
use crate::session::{OkSession, SessionPart};
use crate::unity::ExtractedMesh;
use std::sync::{Arc, Mutex};

/// One of a hair's colours: base, start, end (the shader's `_Color`..`_Color3`), outline, gloss.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Of { slot: usize, field: usize }
const FIELDS: [&str; 5] = ["baseColor", "startColor", "endColor", "outlineColor", "glossColor"];
const COLOURS: [&str; 3] = ["_Color", "_Color2", "_Color3"];
const PROPERTIES: [&str; 5] = ["_Color", "_Color2", "_Color3", "_LineColor", "_GlossColor"];

fn of(part: &HairPart, field: usize) -> [f32; 4] {
    match field { 0 => part.color, 1 => part.start_color, 2 => part.end_color, 3 => part.outline_color, _ => part.gloss_color }
}

/// The material number that says it while the open runs; taken off at its end.
const MARK: &str = "_OKHairDye";
/// The same for a texture they are in: which `Bake`, negative where it was turned upside down since.
const IN_TEXTURE: &str = "_OKHairBake";
pub(crate) fn keeping() -> bool { crate::live_body::keeping() }
/// `colours`: which of the hair's fields each of the five properties holds (None: not a hair colour).
pub(crate) fn mark(mesh: &mut ExtractedMesh, slot: usize, colours: [Option<usize>; 5]) {
    if !keeping() || slot > 3 { return; }
    let Some(mat) = mesh.mat.as_mut() else { return };
    let code = colours.iter().enumerate().fold(0u32, |code, (i, f)| code | (f.map_or(0, |f| f as u32 + 1) << (3 * i)));
    if code == 0 { mat.floats.remove(MARK); return; }
    mat.floats.insert(MARK.into(), (code | (slot as u32) << 16) as f32);
}

/// A texture with hair colours in it: what it was made from. `made`: what came out.
pub(crate) struct Bake { main: Vec<u8>, mask: Option<Vec<u8>>, colours: [Result<Of, [f32; 4]>; 3], hair: bool, made: Key }
impl Bake {
    fn draw(&self, values: &[HairPart; 4], turned: bool) -> Option<Vec<u8>> {
        let c = self.colours.map(|c| match c { Ok(o) => of(&values[o.slot], o.field), Err(fixed) => fixed });
        let png = if self.hair { crate::unity::hair_get_diffuse(&self.main, self.mask.as_deref(), c[0], c[1], c[2])? } else {
            // As `apply_clothes_color_mask`, less its memory of every colour ever asked.
            crate::clothes_texture::apply_clothes_color_mask_sampled(&self.main, self.mask.as_deref()?, [c[0], c[1], c[2], [1.; 4]], &[],
                crate::unity::TextureSampling { srgb: false, ..Default::default() }, None)?
        };
        if turned { crate::flip_png_v(&png) } else { Some(png) }
    }
}
type Key = (u32, usize);
fn key(png: &[u8]) -> Key { (crc32fast::hash(png), png.len()) }
/// The textures baked by the opens now running, by number.
static BAKES: Mutex<Vec<(u32, std::time::Instant, Arc<Bake>)>> = Mutex::new(Vec::new());
/// `out`, `mesh`'s texture from now on, was made from `main` and `mask` with the hair's colours. `hair`: by `hair_get_diffuse`,
/// not the clothes' mask. The part is found again by the number in its material, not by the texture: with white hair, textures
/// of different masks come out the same. The number is of what it was made from, so the same accessory stays the same mesh to
/// the memo between two opens (push.rs).
pub(crate) fn baked(mesh: &mut ExtractedMesh, out: &[u8], main: &[u8], mask: Option<&[u8]>, colours: [Result<(usize, usize), [f32; 4]>; 3], hair: bool) {
    if !keeping() || colours.iter().all(Result::is_err) { return; }
    let Some(mat) = mesh.mat.as_mut() else { return };
    let colours = colours.map(|c| c.map(|(slot, field)| Of { slot, field }));
    let mut h = crc32fast::Hasher::new();
    for bytes in [main, mask.unwrap_or_default(), format!("{colours:?} {hair} {}", main.len()).as_bytes()] { h.update(bytes); }
    let number = (h.finalize() >> 8) + 1;
    mat.floats.insert(IN_TEXTURE.into(), number as f32);
    BAKES.lock().unwrap_or_else(|e| e.into_inner())
        .push((number, std::time::Instant::now(), Arc::new(Bake { main: main.to_vec(), mask: mask.map(<[u8]>::to_vec), colours, hair, made: key(out) })));
}
/// `mesh`'s texture was turned upside down.
pub(crate) fn turned(mesh: &mut ExtractedMesh) {
    if let Some(number) = mesh.mat.as_mut().and_then(|m| m.floats.get_mut(IN_TEXTURE)) { *number = -*number; }
}
/// Where a part of the session has hair colours: material values, or its texture.
#[derive(Clone, Default)]
pub(crate) struct Dye { values: Vec<(usize, Of)>, bake: Option<(Arc<Bake>, bool)> }

/// One character's hair as the sliders have it.
pub struct LiveHair { values: Mutex<[HairPart; 4]>, before: Mutex<Option<[HairPart; 4]>>, not: Option<String> }

/// The open's end: what was marked goes on the parts. Every open, so that nothing marked is left in a material.
pub(crate) fn attach(session: &mut OkSession, card: &CardInfo, outfit: i32) {
    session.live_hair = None;
    if !keeping() { return; }
    let bakes: Vec<_> = { let mut all = BAKES.lock().unwrap_or_else(|e| e.into_inner());
        let now = all.clone(); all.retain(|(_, at, _)| at.elapsed().as_secs() < 120); if all.len() > 512 { all.clear(); } now };
    let mut not = None;
    let mut dyed = [0usize; 2];
    for part in &mut session.parts {
        let code = part.source_material.as_mut().and_then(|m| m.floats.remove(MARK)).map(|v| v as u32);
        let number = part.source_material.as_mut().and_then(|m| m.floats.remove(IN_TEXTURE));
        // Its texture is still the one that was made (turned over, it is not looked at again).
        let bake = number.and_then(|n| { let k = part.png.as_deref().map(key)?;
            bakes.iter().rev().find(|(of, _, b)| *of == n.abs() as u32 && (n < 0. || b.made == k)).map(|(.., b)| (b.clone(), n < 0.)) });
        part.dye = None;
        let (object, slot) = (crate::me_object_type(&part.role), crate::me_slot(&part.role, part.source_property.as_deref()));
        let material = part.source_material.as_ref().map(|m| crate::card::me_mat_key(&m.name)).unwrap_or_default();
        let is = |k: &(i32, i32, i32, String, String), name: &str| Some(k.0) == object && k.1 == crate::me_coordinate(k.0, outfit) && Some(k.2) == slot
            && k.3 == material && k.4.trim_start_matches('_').eq_ignore_ascii_case(name.trim_start_matches('_'));
        let mut dye = Dye { values: Vec::new(), bake };
        for (i, name) in PROPERTIES.iter().enumerate() {
            let Some(field) = code.map(|c| c >> (3 * i) & 7).filter(|f| *f > 0) else { continue };
            let of_hair = Of { slot: (code.unwrap() >> 16) as usize & 3, field: field as usize - 1 };
            let Some(now) = part.source_material.as_ref().and_then(|m| m.color(name)) else { continue };
            // Material Editor's own colour stands, whatever the hair's is.
            let edited = card.me_color.iter().find(|(k, _)| is(k, name)).map(|(_, v)| *v);
            if now == of(&card.hair_parts[of_hair.slot], of_hair.field) { if edited != Some(now) { dye.values.push((i, of_hair)); } }
            else if edited.is_none() { not = Some(format!("{} {} {name}: {now:?} is not her hair's", part.role, part.name)); }
        }
        if number.is_some() && dye.bake.is_none() && !card.me_tex.keys().any(|k| is(k, "maintex")) {
            not = Some(format!("{} {}: its texture was changed after its colours", part.role, part.name));
        }
        if part.role.starts_with("hair") && code.is_none() && number.is_none() { not = Some(format!("{} {}: nothing says where its colours are", part.role, part.name)); }
        dyed[0] += usize::from(!dye.values.is_empty()); dyed[1] += usize::from(dye.bake.is_some());
        if !dye.values.is_empty() || dye.bake.is_some() { part.dye = Some(dye); }
    }
    crate::ok_log!("ok-extract: LIVEHAIR parts with her colours in the material={} in the texture={} not={not:?}", dyed[0], dyed[1]);
    session.live_hair = Some(Arc::new(LiveHair { values: Mutex::new(card.hair_parts.clone()), before: Mutex::new(None), not }));
}
/// Her hair is not as the card says any more (dyed at the salon, HairDeck hair).
pub(crate) fn other_hair(session: &mut OkSession) { session.live_hair = None; }

/// `hair.parts.<slot>.<field>.<channel>`.
fn place(key: &str) -> Option<(usize, usize, usize)> {
    let mut at = key.strip_prefix("hair.parts.")?.split('.');
    let (slot, field, channel) = (at.next()?.parse().ok()?, at.next()?, at.next()?.parse().ok()?);
    let field = FIELDS.iter().position(|f| *f == field)?;
    (at.next().is_none() && slot < 4 && channel < 4).then_some((slot, field, channel))
}
/// The colour as the card stores it; what the hair is drawn with follows from all three (`HairPart::settle`).
fn put(values: &mut [HairPart; 4], key: &str, value: f32) -> Option<()> {
    let (slot, field, channel) = place(key)?;
    let part = &mut values[slot];
    let now = of(part, field);
    match field {
        3 => part.outline_color[channel] = value,
        4 => part.gloss_color[channel] = value,
        _ => { part.raw[field].get_or_insert(now)[channel] = value; part.settle(); }
    }
    Some(())
}

impl LiveHair {
    #[cfg(test)]
    pub(crate) fn colours(&self) -> Vec<[f32; 4]> { let now = self.now(); (0..4).flat_map(|slot| (0..5).map(|f| of(&now[slot], f)).collect::<Vec<_>>()).collect() }
    fn now(&self) -> [HairPart; 4] { self.values.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    /// Whether these can be shown on this session; then they are what `values`, `draw` and `store` give.
    pub(crate) fn set(&self, edits: &[(&str, f32)]) -> Result<(), String> {
        if let Some(not) = &self.not { return Err(not.clone()); }
        let mut values = self.values.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = values.clone();
        for (key, value) in edits { if !value.is_finite() { return Err(format!("{key} {value}")); } put(&mut next, key, *value).ok_or_else(|| format!("{key} is not a colour of her hair"))?; }
        *self.before.lock().unwrap_or_else(|e| e.into_inner()) = Some(std::mem::replace(&mut *values, next));
        Ok(())
    }
    /// The last `set` was not to be shown after all.
    fn undo(&self) {
        let mut values = self.values.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(before) = self.before.lock().unwrap_or_else(|e| e.into_inner()).take() { *values = before; }
    }
    /// Material value `i` of a part that has her hair's colours: its property, its colour now.
    fn value(&self, part: &SessionPart, i: usize) -> Option<(&'static str, [f32; 4])> {
        let (property, o) = *part.dye.as_ref()?.values.get(i)?;
        Some((PROPERTIES[property], of(&self.now()[o.slot], o.field)))
    }
    /// The session keeps the values shown, for whatever is built from it later.
    pub(crate) fn store(&self, session: &mut OkSession) {
        for part in &mut session.parts {
            for i in 0.. {
                let Some((name, value)) = self.value(part, i) else { break };
                if let Some(mat) = part.source_material.as_mut() { mat.colors.retain(|k, _| !k.eq_ignore_ascii_case(name)); mat.colors.insert(name.into(), value); }
                if let (Some(at), Some(item)) = (COLOURS.iter().position(|c| *c == name), part.item_draw.as_mut()) { item.colors[at] = value; }
                if name == "_LineColor" { part.line_color = value; }
            }
        }
    }
    pub(crate) fn draw(&self, (bake, turned): &(Arc<Bake>, bool)) -> Option<Vec<u8>> { bake.draw(&self.now(), *turned) }
}
pub(crate) fn store_texture(part: &mut SessionPart, png: &[u8]) {
    if let Some(main) = part.shader_textures.get_mut("_MainTex") { *main = png.to_vec(); }
    part.png = Some(png.to_vec());
}

mod abi {
    use super::*;
    use std::ffi::{c_char, c_void, CStr};
    unsafe fn hair<'a>(s: *const OkSession) -> Option<&'a Arc<LiveHair>> { s.as_ref()?.live_hair.as_ref() }
    /// Shows `count` colour channels (`hair.parts.<slot>.<baseColor|startColor|endColor|outlineColor|glossColor>.<0..3>`): 0, or -1
    /// when she has to be opened again for them (`err`), and nothing was changed.
    #[no_mangle] pub unsafe extern "C" fn ok_session_live_hair_set(s: *const OkSession, keys: *const *const c_char, values: *const f32, count: i32, err: *mut c_char, cap: i32) -> i32 {
        let Some(live) = hair(s) else { crate::ffi::write_err(err, cap, "this hair was not opened for it"); return -1 };
        if keys.is_null() || values.is_null() || count <= 0 { return -1; }
        let keys: Vec<_> = (0..count as usize).map(|i| CStr::from_ptr(*keys.add(i)).to_string_lossy()).collect();
        let edits: Vec<_> = keys.iter().enumerate().map(|(i, k)| (k.as_ref(), *values.add(i))).collect();
        match live.set(&edits) { Ok(()) => 0, Err(e) => { crate::ffi::write_err(err, cap, &e); -1 } }
    }
    /// The last set turned out to be one only an open shows: as before it.
    #[no_mangle] pub unsafe extern "C" fn ok_session_live_hair_undo(s: *const OkSession) { if let Some(live) = hair(s) { live.undo(); } }
    /// Material colour `i` of session part `part` that is a colour of her hair: 1, or 0 past the last. `name` takes 32 bytes.
    #[no_mangle] pub unsafe extern "C" fn ok_session_live_hair_value(s: *const OkSession, part: i32, i: i32, name: *mut c_char, value: *mut f32) -> i32 {
        let (Some(live), Some(part)) = (hair(s), s.as_ref().and_then(|s| s.parts.get(usize::try_from(part).ok()?))) else { return 0 };
        let Some((property, v)) = live.value(part, i.max(0) as usize) else { return 0 };
        std::ptr::copy_nonoverlapping(property.as_ptr() as *const c_char, name, property.len());
        *name.add(property.len()) = 0;
        std::ptr::copy_nonoverlapping(v.as_ptr(), value, 4);
        1
    }
    /// The texture of session part `part` where it has her hair's colours in it, to be drawn on any thread; null: it has none.
    /// Drawn with the colours of the moment it is drawn. Free with `ok_live_hair_free`.
    #[no_mangle] pub unsafe extern "C" fn ok_session_live_hair_texture(s: *const OkSession, part: i32) -> *mut c_void {
        let (Some(live), Some(bake)) = (hair(s), s.as_ref().and_then(|s| s.parts.get(usize::try_from(part).ok()?)?.dye.as_ref()?.bake.clone())) else { return std::ptr::null_mut() };
        Box::into_raw(Box::new((live.clone(), bake))) as *mut c_void
    }
    #[no_mangle] pub unsafe extern "C" fn ok_live_hair_free(h: *mut c_void) { if !h.is_null() { drop(Box::from_raw(h as *mut (Arc<LiveHair>, (Arc<Bake>, bool)))); } }
    /// Its PNG to `take`: 0, or -1.
    #[no_mangle] pub unsafe extern "C" fn ok_live_hair_draw(h: *const c_void, take: Option<unsafe extern "C" fn(*mut c_void, *const u8, i64)>, user: *mut c_void) -> i32 {
        let (Some((live, bake)), Some(take)) = ((h as *const (Arc<LiveHair>, (Arc<Bake>, bool))).as_ref(), take) else { return -1 };
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| live.draw(bake))) { Ok(Some(png)) => { take(user, png.as_ptr(), png.len() as i64); 0 } _ => -1 }
    }
    /// The session keeps the colours shown; `png` (or null): the texture drawn for session part `part`.
    #[no_mangle] pub unsafe extern "C" fn ok_session_store_live_hair(s: *mut OkSession, part: i32, png: *const u8, length: i64) {
        let Some(s) = s.as_mut() else { return };
        if png.is_null() { if let Some(live) = s.live_hair.clone() { live.store(s); } return; }
        if let Some(part) = usize::try_from(part).ok().and_then(|i| s.parts.get_mut(i)) { store_texture(part, std::slice::from_raw_parts(png, length.max(0) as usize)); }
    }
    /// The colour with its HSV value moved by `by`, as the editor's operations write a hair's start and end colour.
    #[no_mangle] pub unsafe extern "C" fn ok_live_colour_shift(rgb: *mut f64, by: f64) {
        if rgb.is_null() { return; }
        let rgb = std::slice::from_raw_parts_mut(rgb, 3);
        rgb.copy_from_slice(&crate::appearance::shift_value([rgb[0], rgb[1], rgb[2]], by));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reverse: leave `settle` out of `put` -- a black base colour is then drawn black, where an open takes the next one.
    #[test]
    fn a_colour_is_what_the_card_with_it_is_drawn_with() {
        let mut one = HairPart { raw: [Some([0.5, 0.4, 0.3, 1.]), Some([0.2, 0.2, 0.2, 1.]), None], ..Default::default() };
        one.settle();
        let mut all = [one.clone(), one.clone(), one.clone(), one];
        for c in 0..3 { put(&mut all, &format!("hair.parts.1.baseColor.{c}"), 0.).unwrap(); }
        assert_eq!(all[1].color, [0.2, 0.2, 0.2, 1.]);
        assert_eq!(all[0].color, [0.5, 0.4, 0.3, 1.]);
        assert_eq!(all[1].end_color, all[1].color, "a colour the card has not is the base colour");
        put(&mut all, "hair.parts.3.glossColor.2", 0.25).unwrap();
        assert_eq!(all[3].gloss_color[2], 0.25);
        for wrong in ["hair.parts.4.baseColor.0", "hair.parts.0.baseColor.4", "hair.parts.0.baseColor", "hair.parts.0.length", "hair.parts.0.baseColor.0.1", "face.eyebrowColor.0"] {
            assert!(put(&mut all, wrong, 1.).is_none(), "{wrong}");
        }
    }

    fn open(card: &std::path::Path) -> OkSession {
        let (g, p) = (std::ffi::CString::new(crate::test_support::game_path("").to_string_lossy().as_ref()).unwrap(),
            std::ffi::CString::new(card.to_string_lossy().as_ref()).unwrap());
        let (mut out, mut err) = (std::ptr::null_mut(), vec![0i8; 2048]);
        let state = unsafe { crate::ffi::session_open(g.as_ptr(), p.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
        assert!(state == 0 && !out.is_null(), "{}: {}", card.display(), unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
        *unsafe { Box::from_raw(out) }
    }

    /// **Hair coloured live is the hair of the card opened with those colours**: for every card of `OK_LIVE_CARDS`, every colour
    /// of every hair is moved, the card written with them and opened, and every part of her compared -- material, texture,
    /// what is drawn from them. Reverse: `OK_LIVE_REVERSE=1` keeps the colours as opened -- it must fail.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn hair_coloured_live_is_the_card_opened_with_it() {
        let list = std::env::var("OK_LIVE_CARDS").expect("OK_LIVE_CARDS=<list file>");
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        crate::live_body::set_keep(true);
        let reverse = std::env::var_os("OK_LIVE_REVERSE").is_some();
        let scratch = std::env::temp_dir().join(format!("ok-live-hair-{}.png", std::process::id()));
        let (mut cards, mut values, mut textures, mut fixed, mut wrong) = (0, 0, 0, 0, Vec::new());
        let (mut shaders, mut refused) = (std::collections::BTreeMap::<String, usize>::new(), Vec::new());
        for card in std::fs::read_to_string(&list).unwrap().lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()) {
            let bytes = crate::oklib::strip_ok_chunks(&std::fs::read(card).unwrap()).unwrap();
            std::fs::write(&scratch, &bytes).unwrap();
            let mut shown = open(&scratch);
            let Some(live) = shown.live_hair.clone() else { refused.push(format!("{card}: no live hair")); continue };
            let rows: std::collections::BTreeSet<String> = crate::appearance::list_paths(&bytes, 0).unwrap().into_iter().map(|(k, _)| k).collect();
            let edits: Vec<(String, f32)> = (0..4).flat_map(|slot| FIELDS.iter().enumerate().flat_map(move |(f, field)| (0..3).map(move |c|
                (format!("hair.parts.{slot}.{field}.{c}"), ((slot * 5 + f * 3 + c * 7) % 11) as f32 / 10.)))).filter(|(k, _)| rows.contains(k)).collect();
            if let Err(e) = live.set(&edits.iter().map(|(k, v)| (k.as_str(), *v)).collect::<Vec<_>>()) { refused.push(format!("{card}: {e}")); continue; }
            if !reverse {
                live.store(&mut shown);
                for part in &mut shown.parts { if let Some(bake) = part.dye.as_ref().and_then(|d| d.bake.clone()) { let png = live.draw(&bake).expect("no texture"); store_texture(part, &png); textures += 1; } }
            }
            let changed: Vec<_> = edits.iter().map(|(k, v)| (k.clone(), serde_json::json!(v))).collect();
            std::fs::write(&scratch, crate::oklib::strip_ok_chunks(&crate::appearance::patch_paths(&bytes, 0, &changed).unwrap()).unwrap()).unwrap();
            let again = open(&scratch);
            assert_eq!(shown.parts.len(), again.parts.len(), "{card}");
            println!("CARD {card} in the material={} in the texture={}", shown.parts.iter().filter(|p| p.dye.as_ref().is_some_and(|d| !d.values.is_empty())).count(), shown.parts.iter().filter(|p| p.dye.as_ref().is_some_and(|d| d.bake.is_some())).count());
            for (a, b) in shown.parts.iter().zip(&again.parts) {
                if let Some(d) = &a.dye {
                    values += d.values.len();
                    *shaders.entry(format!("{}{}", a.source_material.as_ref().map_or("-", |m| m.shader.as_str()), if d.bake.is_some() { " (texture)" } else { "" })).or_default() += 1;
                } else if a.role.starts_with("hair") { fixed += 1; }
                let sorted = |p: &SessionPart| p.source_material.as_ref().map(|m| (m.colors.iter().map(|(k, v)| (k.clone(), v.map(f32::to_bits))).collect::<std::collections::BTreeMap<_, _>>(),
                    m.floats.iter().map(|(k, v)| (k.clone(), v.to_bits())).collect::<std::collections::BTreeMap<_, _>>()));
                let drawn = |p: &SessionPart| (p.item_draw.as_ref().map(|i| (i.colors, i.color_mask.clone())), p.line_color, p.overcolor, p.shadow_color, p.specular_color);
                let same = [a.name == b.name, sorted(a) == sorted(b), a.png == b.png, a.shader_textures == b.shader_textures, drawn(a) == drawn(b), a.hair_gloss == b.hair_gloss];
                if same.contains(&false) { wrong.push(format!("{card} {}/{} {:?}: name, material, texture, shader's, drawn, gloss = {same:?}", a.role, a.name, a.source_material.as_ref().map(|m| &m.shader))); }
            }
            cards += 1;
        }
        let _ = std::fs::remove_file(&scratch);
        println!("LIVEHAIR cards={cards} values={values} textures={textures} hair parts none of it reaches={fixed} shaders={shaders:?}");
        for r in &refused { println!("LIVEHAIR refused {r}"); }
        for w in &wrong { println!("LIVEHAIR wrong {w}"); }
        assert!(cards > 0 && values > 0, "nothing was compared");
        assert!(wrong.is_empty(), "{} parts are not the card's", wrong.len());
    }
}
