//! **The body on screen follows the body page's sliders without opening the card again** (the user, 2026-12-22: a body
//! value must answer within two frames, not write the card, open it and show a progress bar). The face's half is
//! `live_face`; the page, the frame budget and what still opens the card are in `Docs/READER_LIVE_EDIT_BODY.md`.
//!
//! An open asked to (`keep`) leaves here what it composited the body texture from, still packed: the base texture, the
//! colour mask, the overlays and the paints. A live edit runs the same create pass over them
//! (`unity::body_create_rows`) with the new colours and places. Values of the draw material are the card's own numbers.
//! **What the open delivered decides what follows**: a texture that is not the one these inputs make (Material Editor's,
//! a mod's) and a value something else was written over do not move with the slider, as they would not opened again.
use crate::{body_paint::BodyPaint, card::CardInfo, session::{OkSession, SessionPart}};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex};

/// Everything of a card that a live body edit can change.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Values {
    pub skin: [f32; 4], pub skin_sub: [f32; 4], pub nail: [f32; 4],
    pub paint_colors: [[f32; 4]; 2], pub paint_layouts: [[f32; 4]; 2],
    pub nip: [f32; 4], pub underhair: [f32; 4],
    pub detail_power: f32, pub skin_gloss: f32, pub nail_gloss: f32, pub areola: f32, pub nip_gloss: f32,
    pub add_line: bool, pub type_bone: i32,
    /// `ChaFileStatus.skinTuyaRate`, which the skin's gloss is raised by; no slider of this page.
    tuya: f32,
}

/// What an edit moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Moves { Texture, Material, Bones, Nothing }

/// The draw material's values: name, value, whether it is a colour.
type Material = [(&'static str, [f32; 4], bool); 8];
/// `_overcolor2`'s place in it.
const UNDERHAIR: usize = 7;

impl Values {
    pub fn of(card: &CardInfo) -> Self {
        Values { skin: card.skin_color, skin_sub: card.skin_sub_color, nail: card.nail_color, paint_colors: card.body_paint_colors,
            paint_layouts: card.body_paint_layouts, nip: card.nip_color, underhair: card.underhair_color, detail_power: card.body_detail_power,
            skin_gloss: card.skin_gloss_power, nail_gloss: card.nail_gloss_power, areola: card.areola_size, nip_gloss: card.nip_gloss_power,
            add_line: card.body_draw_add_line, type_bone: card.type_bone, tuya: card.skin_tuya_rate }
    }
    /// Puts a property key's value in (`body.paintLayout.0.1`: the first paint's vertical place). None: not one of these.
    fn put(&mut self, key: &str, value: f32) -> Option<Moves> {
        use Moves::{Material, Texture};
        let mut parts = key.strip_prefix("body.")?.split('.');
        let name = parts.next()?;
        let rest: Vec<usize> = parts.map(|p| p.parse().ok()).collect::<Option<_>>()?;
        let (list, moves): (&mut [f32], Moves) = match (name, rest.as_slice()) {
            ("detailPower", []) => (std::slice::from_mut(&mut self.detail_power), Material),
            ("skinGlossPower", []) => (std::slice::from_mut(&mut self.skin_gloss), Material),
            ("nailGlossPower", []) => (std::slice::from_mut(&mut self.nail_gloss), Material),
            ("areolaSize", []) => (std::slice::from_mut(&mut self.areola), Material),
            ("nipGlossPower", []) => (std::slice::from_mut(&mut self.nip_gloss), Material),
            ("drawAddLine", []) => { self.add_line = value != 0.; return Some(Material); }
            ("typeBone", []) => { if !matches!(value as i32, 0 | 1) { return None; } self.type_bone = value as i32; return Some(Moves::Bones); }
            // No renderer of ours, live or opened, draws a tan line yet (Docs/READER_LIVE_EDIT_BODY.md): written, not seen.
            ("sunburnColor", [0..=3]) => return Some(Moves::Nothing),
            ("nipColor", [_]) => (&mut self.nip, Material),
            ("underhairColor", [_]) => (&mut self.underhair, Material),
            ("skinMainColor", [_]) => (&mut self.skin, Texture),
            ("skinSubColor", [_]) => (&mut self.skin_sub, Texture),
            ("nailColor", [_]) => (&mut self.nail, Texture),
            ("paintColor", [layer, _]) => (self.paint_colors.get_mut(*layer)?, Texture),
            ("paintLayout", [layer, _]) => (self.paint_layouts.get_mut(*layer)?, Texture),
            _ => return None,
        };
        *list.get_mut(rest.last().copied().unwrap_or(0))? = value;
        Some(moves)
    }
    /// As `accessories::apply_native_skin_draw_settings` writes them.
    fn material(&self) -> Material {
        let number = |v| [v, 0., 0., 0.];
        [("_DetailNormalMapScale", number(self.detail_power), false),
         ("_SpecularPower", number(self.skin_gloss + (1. - self.skin_gloss) * self.tuya.clamp(0., 1.)), false),
         ("_SpecularPowerNail", number(self.nail_gloss), false), ("_nipsize", number(self.areola), false),
         ("_nip_specular", number(self.nip_gloss), false), ("_linetexon", number(f32::from(u8::from(self.add_line))), false),
         ("_overcolor1", self.nip, true), ("_overcolor2", self.underhair, true)]
    }
}

/// What one texture was composited from, as the open had it (`head_body::compose_body_texture`).
pub(crate) struct Inputs {
    pub base: Vec<u8>, pub mask: Option<Vec<u8>>,
    /// KSOX's overlays before and after the create pass.
    pub under: Option<Vec<u8>>, pub over: Option<Vec<u8>>,
    pub paint: Option<BodyPaint>,
}
struct Decoded { base: image::RgbaImage, srgb: bool, mask: Option<image::RgbaImage>, over: Option<image::RgbaImage> }
pub(crate) struct Recipe { inputs: Inputs, decoded: Mutex<Option<Arc<Decoded>>> }

impl Recipe {
    pub fn new(inputs: Inputs) -> Self { Recipe { inputs, decoded: Mutex::new(None) } }
    fn decoded(&self) -> Result<Arc<Decoded>, String> {
        let mut kept = self.decoded.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(d) = kept.as_ref() { return Ok(d.clone()); }
        let read = |png: &[u8]| crate::teximg::load_from_memory(png).map(|i| i.into_rgba8()).map_err(|e| e.to_string());
        let mut base = read(&self.inputs.base)?;
        if let Some(under) = &self.inputs.under {
            let mut under = read(under)?;
            image::imageops::flip_vertical_in_place(&mut under);
            crate::clothes_texture::composite_overlay_rgba(&mut base, &under, false, true).ok_or("the body's overlay is empty")?;
        }
        let d = Arc::new(Decoded { base, srgb: self.inputs.under.is_some(), mask: self.inputs.mask.as_deref().map(read).transpose()?,
            over: self.inputs.over.as_deref().map(read).transpose()? });
        *kept = Some(d.clone());
        Ok(d)
    }
    /// The steps of `compose_body_texture_chained`, and KSOX's overlay over them.
    pub(crate) fn draw(&self, values: &Values) -> Result<image::RgbaImage, String> {
        let d = self.decoded()?;
        let mut out;
        if let Some(mask) = &d.mask {
            let (w, h) = d.base.dimensions();
            out = image::RgbaImage::new(w, h);
            let paint = self.inputs.paint.as_ref().map(|p| p.placed(&values.paint_layouts, &values.paint_colors));
            crate::unity::body_create_rows(&mut out, w, h, Some(d.base.as_raw()), mask, values.skin, values.skin_sub, values.nail, d.srgb, paint.as_ref())
                .ok_or("the body's create pass has no pixels")?;
        } else {
            out = d.base.clone();
            crate::unity::overlay_skin_rgba(&mut out, values.skin);
            image::imageops::flip_vertical_in_place(&mut out);
        }
        if let Some(over) = &d.over { crate::clothes_texture::composite_overlay_rgba(&mut out, over, true, true).ok_or("the overlay is empty")?; }
        Ok(out)
    }
}

static KEEP: AtomicBool = AtomicBool::new(false);
/// Whether the opens of this process leave their body composite for live edits (the card reader; never the street).
pub(crate) fn set_keep(on: bool) { KEEP.store(on, Ordering::Relaxed); }
/// `OK_LIVE_BODY=1` / `0`: on or off whatever the opener asked, for measuring what keeping costs an open.
pub(crate) fn keeping() -> bool {
    match std::env::var("OK_LIVE_BODY").as_deref() { Ok("1") => true, Ok("0") => false, _ => KEEP.load(Ordering::Relaxed) }
}

/// How a skin part's texture answers the colours.
#[derive(Clone)]
pub(crate) enum Texture {
    Composited(Arc<Recipe>),
    /// Material Editor's own texture is drawn: no slider changes it, live or opened again.
    Fixed,
    /// Something this cannot redo (a mod's post-processing, no colour mask of ours): the card is opened as before.
    Unknown,
}
/// One skin part as the open leaves it: its number in the session, its texture.
pub(crate) struct Left { pub part: usize, pub texture: Texture }

struct Part { index: usize, recipe: Option<usize>, flows: [bool; 8], under: bool }
/// One shown character's body, as the sliders have it.
pub struct LiveBody { values: Mutex<Values>, recipes: Vec<Arc<Recipe>>, parts: Vec<Part>, unknown: bool, paints: [Paint; 2] }
/// A paint layer of the card: none chosen (or one this body never draws), here, or chosen and not read.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Paint { None, Here, Unread }

/// The open's end. `left`: the skin parts it built from the card's body colours.
pub(crate) fn attach(session: &mut OkSession, card: &CardInfo, left: Vec<Left>) {
    session.live_body = None;
    if !keeping() || left.is_empty() { return; }
    let values = Values::of(card);
    let mut live = LiveBody { recipes: Vec::new(), parts: Vec::new(), unknown: false, paints: [Paint::None; 2], values: Mutex::new(values.clone()) };
    for one in &left {
        let Some(part) = session.parts.get(one.part) else { continue };
        let mat = part.source_material.as_ref();
        let key = mat.map(|m| crate::card::me_mat_key(&m.name)).unwrap_or_default();
        let edited = |name: &str| {
            let is = |object: i32, material: &str, property: &str| object == 4 && material == key
                && property.trim_start_matches('_').eq_ignore_ascii_case(name.trim_start_matches('_'));
            card.me_float.keys().any(|k| is(k.0, &k.3, &k.4)) || card.me_color.keys().any(|k| is(k.0, &k.3, &k.4))
        };
        let flows = values.material().map(|(name, value, colour)| !edited(name) && if colour { mat.and_then(|m| m.color(name)) == Some(value) }
            else { mat.and_then(|m| m.float(name)) == Some(value[0]) });
        let recipe = match &one.texture {
            Texture::Fixed => None,
            Texture::Unknown => { live.unknown = true; None }
            Texture::Composited(recipe) => Some(live.recipes.iter().position(|r| Arc::ptr_eq(r, recipe)).unwrap_or_else(|| {
                live.recipes.push(recipe.clone());
                live.recipes.len() - 1
            })),
        };
        // As `SessionPart::from_mesh`: a body without an under-hair texture is handed on with no colour for it.
        let under = part.overtex2_png.is_some() || part.overcolor2 != [0.; 4];
        live.parts.push(Part { index: one.part, recipe, flows, under });
    }
    for (i, paint) in live.paints.iter_mut().enumerate() {
        // The same card conditions as `body_paint::resolve`.
        if card.body_paint_ids[i] <= 0 || (card.sex == 0 && card.ex_type == 1) { continue; }
        *paint = if live.recipes.iter().any(|r| r.inputs.paint.as_ref().is_some_and(|p| p.has(i))) { Paint::Here } else { Paint::Unread };
    }
    crate::ok_log!("ok-extract: LIVEBODY kept parts={} textures={} unknown={} paints={:?} flows={:?}", live.parts.len(), live.recipes.len(),
        live.unknown, live.paints, live.parts.first().map(|p| p.flows));
    session.live_body = Some(Arc::new(live));
}

impl LiveBody {
    /// Bit 0: the texture is to be drawn again, bit 1: the material's values moved, bit 2: the bones; 0: no difference to
    /// see (opened again it would look the same). None: not a value this can show, and nothing was changed.
    pub fn set(&self, key: &str, value: f32) -> Option<i32> {
        if !value.is_finite() { return None; }
        let mut values = self.values.lock().unwrap_or_else(|e| e.into_inner());
        let mut next = values.clone();
        let moves = next.put(key, value)?;
        let mut bits = match moves {
            Moves::Texture if self.unknown => return None,
            Moves::Texture => i32::from(!self.recipes.is_empty()),
            Moves::Material => 2, Moves::Bones => 4, Moves::Nothing => 0,
        };
        if let Some(layer) = key.strip_prefix("body.paint").and_then(|k| k.split('.').nth(1)).and_then(|l| l.parse::<usize>().ok()) {
            match self.paints[layer] {
                Paint::Here => {}
                Paint::None => bits = 0,
                // Chosen, and at no opacity when she was opened, so its texture was not read. It has to be once it shows.
                Paint::Unread if next.paint_colors[layer][3] > 0. && bits != 0 => return None,
                Paint::Unread => bits = 0,
            }
        }
        *values = next;
        Some(bits)
    }
    /// Whether draw value `i` of `Values::material` moves on this part.
    fn follows(part: &Part, i: usize) -> bool { part.flows[i] && (i != UNDERHAIR || part.under) }
    pub(crate) fn values(&self) -> Values { self.values.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn draw(&self, recipe: usize) -> Result<image::RgbaImage, String> {
        self.recipes.get(recipe).ok_or("no such texture")?.draw(&self.values())
    }
    /// The session keeps the material values shown, for whatever is built from it later.
    pub fn store(&self, session: &mut OkSession) {
        let material = self.values().material();
        for one in &self.parts {
            let Some(part) = session.parts.get_mut(one.index) else { continue };
            for ((name, value, colour), _) in material.iter().zip(one.flows).filter(|(_, flows)| *flows) { write(part, name, *value, *colour); }
        }
    }
    /// The same for one drawn texture.
    pub fn store_texture(&self, session: &mut OkSession, recipe: usize, png: &[u8]) {
        for one in self.parts.iter().filter(|p| p.recipe == Some(recipe)) {
            let Some(part) = session.parts.get_mut(one.index) else { continue };
            if let Some(main) = part.shader_textures.get_mut("_MainTex") { *main = png.to_vec(); }
            part.png = Some(png.to_vec());
        }
    }
}

/// A value of the draw material, and the fields of the part `SessionPart::from_mesh` read out of it.
fn write(part: &mut SessionPart, name: &str, value: [f32; 4], colour: bool) {
    if let Some(mat) = part.source_material.as_mut() {
        if colour { mat.colors.retain(|k, _| !k.eq_ignore_ascii_case(name)); mat.colors.insert(name.into(), value); }
        else { mat.floats.retain(|k, _| !k.eq_ignore_ascii_case(name)); mat.floats.insert(name.into(), value[0]); }
    }
    match name {
        "_DetailNormalMapScale" => part.normal_detail_scale = value[0],
        "_SpecularPower" => part.specular_power = value[0],
        "_SpecularPowerNail" => part.specular_power_nail = value[0],
        "_nipsize" => part.nip_size = value[0],
        "_nip_specular" => part.nip_specular = value[0],
        "_linetexon" => part.line_tex_on = value[0],
        "_overcolor1" => part.overcolor = value,
        "_overcolor2" if part.overtex2_png.is_some() || part.overcolor2 != [0.; 4] => part.overcolor2 = value,
        _ => {}
    }
}

impl OkSession {
    #[cfg(test)]
    fn reset_accessory_swing(&mut self) {
        for part in &mut self.parts { if let Some(runtime) = part.runtime_accessory.as_mut() { runtime.reset_swing(); } }
    }
    /// The maker's bone type (`ChaFileBody.typeBone`): the head and body shapes are worked out again from their rest
    /// poses, as an open does it.
    pub fn set_type_bone_live(&mut self, type_bone: i32) {
        if self.type_bone == type_bone { return; }
        self.type_bone = type_bone;
        self.head_shaped = None; // shaped under the other type; `apply_shape_impl` reuses it otherwise
        let (body, face) = (self.shape_body.clone(), self.shape_face.clone());
        self.apply_shape_live(&body, &face);
    }
}

mod abi {
    use super::*;
    use std::os::raw::{c_char, c_void};
    /// 1: from now on this process's opens leave their body composite for live edits.
    #[no_mangle] pub extern "C" fn ok_live_body_keep(on: i32) { set_keep(on != 0); }
    /// The shown character's live body (null: this open left none). Free with `ok_live_body_free`.
    #[no_mangle] pub unsafe extern "C" fn ok_session_live_body(s: *const OkSession) -> *mut c_void {
        s.as_ref().and_then(|s| s.live_body.clone()).map_or(std::ptr::null_mut(), |b| Arc::into_raw(b) as *mut c_void)
    }
    #[no_mangle] pub unsafe extern "C" fn ok_live_body_free(body: *mut c_void) { if !body.is_null() { drop(Arc::from_raw(body as *const LiveBody)); } }
    unsafe fn body<'a>(body: *const c_void) -> Option<&'a LiveBody> { (body as *const LiveBody).as_ref() }
    /// See `LiveBody::set`; -1: not a value this can show.
    #[no_mangle] pub unsafe extern "C" fn ok_live_body_set(h: *const c_void, key: *const c_char, value: f32) -> i32 {
        let (Some(live), Some(key)) = (body(h), crate::ffi::cstr_opt(key)) else { return -1 };
        live.set(&key, value).unwrap_or(-1)
    }
    /// How many textures follow (the body's, and one for each uncensor part with its own).
    #[no_mangle] pub unsafe extern "C" fn ok_live_body_textures(h: *const c_void) -> i32 { body(h).map_or(0, |b| b.recipes.len() as i32) }
    /// Texture `recipe` with the values as they are: BGRA, top row first, as the open's PNG decodes; or as a PNG. `take` is
    /// called once with the bytes.
    #[no_mangle] pub unsafe extern "C" fn ok_live_body_draw(h: *const c_void, recipe: i32, png: i32,
        take: Option<unsafe extern "C" fn(*mut c_void, *const u8, i64, i32, i32)>, user: *mut c_void) -> i32 {
        let (Some(live), Some(take)) = (body(h), take) else { return -1 };
        let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| live.draw(recipe.max(0) as usize))).unwrap_or_else(|_| Err("the composite panicked".into()));
        match drawn {
            Ok(image) => {
                let (w, h) = (image.width() as i32, image.height() as i32);
                let bytes = if png != 0 { match crate::encode_png(&image) { Some(b) => b, None => return -1 } } else {
                    use rayon::prelude::*;
                    let mut b = image.into_raw();
                    b.par_chunks_mut(1 << 16).for_each(|part| for p in part.chunks_exact_mut(4) { p.swap(0, 2); });
                    b
                };
                take(user, bytes.as_ptr(), bytes.len() as i64, w, h);
                0
            }
            Err(error) => { crate::ok_log!("ok-extract: LIVEBODY draw failed: {error}"); -1 }
        }
    }
    /// The session part number `i` of these is drawn on; -1 past the last. `texture`: which of the textures (-1: none).
    #[no_mangle] pub unsafe extern "C" fn ok_live_body_part(h: *const c_void, i: i32, texture: *mut i32) -> i32 {
        let Some(part) = usize::try_from(i).ok().and_then(|i| body(h)?.parts.get(i)) else { return -1 };
        if let Some(t) = texture.as_mut() { *t = part.recipe.map_or(-1, |r| r as i32); }
        part.index as i32
    }
    /// Draw material value `i` of part `part`: -1 past the last, -2 not one that follows, 0 a number, 1 a colour. `name`
    /// takes 32 bytes, `value` four floats.
    #[no_mangle] pub unsafe extern "C" fn ok_live_body_material(h: *const c_void, part: i32, i: i32, name: *mut c_char, value: *mut f32) -> i32 {
        let Some(live) = body(h) else { return -1 };
        let material = live.values().material();
        let (Some(part), Some((key, v, colour))) = (live.parts.get(part.max(0) as usize), material.get(i.max(0) as usize)) else { return -1 };
        if name.is_null() || value.is_null() { return -1; }
        if !LiveBody::follows(part, i as usize) { return -2; }
        std::ptr::copy_nonoverlapping(key.as_ptr() as *const c_char, name, key.len());
        *name.add(key.len()) = 0;
        std::ptr::copy_nonoverlapping(v.as_ptr(), value, 4);
        i32::from(*colour)
    }
    /// The session keeps the shown values: the material's and the bone type (`recipe` < 0), or one texture's PNG.
    #[no_mangle] pub unsafe extern "C" fn ok_session_store_live_body(s: *mut OkSession, h: *const c_void, recipe: i32, png: *const u8, len: i64) -> i32 {
        let (Some(session), Some(live)) = (s.as_mut(), body(h)) else { return -1 };
        if recipe < 0 { live.store(session); return 0; }
        if png.is_null() || len <= 0 { return -1; }
        live.store_texture(session, recipe as usize, std::slice::from_raw_parts(png, len as usize));
        0
    }
    /// The bones follow the live body's bone type (bit 2 of `ok_live_body_set`).
    #[no_mangle] pub unsafe extern "C" fn ok_session_live_type_bone(s: *mut OkSession, h: *const c_void) -> i32 {
        let (Some(session), Some(live)) = (s.as_mut(), body(h)) else { return -1 };
        session.set_type_bone_live(live.values().type_bone);
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXTURE: [&str; 21] = ["body.skinMainColor.0", "body.skinMainColor.1", "body.skinMainColor.2", "body.skinSubColor.0",
        "body.skinSubColor.1", "body.skinSubColor.3", "body.nailColor.0", "body.nailColor.2", "body.paintColor.0.0", "body.paintColor.0.2",
        "body.paintColor.0.3", "body.paintColor.1.1", "body.paintColor.1.3", "body.paintLayout.0.0", "body.paintLayout.0.1",
        "body.paintLayout.0.2", "body.paintLayout.0.3", "body.paintLayout.1.0", "body.paintLayout.1.1", "body.paintLayout.1.2", "body.paintLayout.1.3"];
    const MATERIAL: [&str; 11] = ["body.detailPower", "body.skinGlossPower", "body.nailGlossPower", "body.areolaSize", "body.nipGlossPower",
        "body.nipColor.0", "body.nipColor.3", "body.underhairColor.1", "body.underhairColor.3", "body.drawAddLine", "body.typeBone"];

    fn plain() -> Values {
        let (c, n) = ([0.5; 4], 0.5);
        Values { skin: c, skin_sub: c, nail: c, paint_colors: [c; 2], paint_layouts: [c; 2], nip: c, underhair: c, detail_power: n, skin_gloss: n,
            nail_gloss: n, areola: n, nip_gloss: n, add_line: false, type_bone: 0, tuya: 0. }
    }

    /// Every key names one field of its own. Reverse: read `paintLayout`'s layer as its axis -- two keys share a field.
    #[test]
    fn every_key_moves_its_own_value() {
        let start = plain();
        let mut seen: Vec<Values> = Vec::new();
        for key in TEXTURE.iter().chain(&MATERIAL) {
            let mut v = start.clone();
            assert!(v.put(key, 1.).is_some(), "{key} is not known");
            assert!(v != start && !seen.contains(&v), "{key} moves nothing, or what another key moves");
            seen.push(v);
        }
        for key in ["body.paintLayout.2.0", "body.paintLayout.0.4", "body.paintLayout.0", "body.typeBone.0", "body.detailId", "body", "",
            "face.detailPower", "body.skinMainColor", "body.skinMainColor.4", "body.paintColor.0.1.2"] {
            assert!(start.clone().put(key, 1.).is_none(), "{key}");
        }
        assert!(start.clone().put("body.typeBone", 2.).is_none(), "a bone type there is not");
    }

    /// The table gives the byte the expression gives: around every step of it, and over the whole range.
    /// Reverse: take the last value of the step below instead of the first of this one.
    #[test]
    fn the_srgb_table_is_the_srgb_expression() {
        let byte = |v: f32| (crate::linear_channel_to_srgb(v) * 255.).clamp(0., 255.).round() as u8;
        let check = |v: f32| assert_eq!(crate::linear_to_srgb_unorm8(v), byte(v), "{v} ({:08x})", v.to_bits());
        for v in [0., -0., -1., 1., 1.5, 100., f32::MIN_POSITIVE, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] { check(v); }
        for i in 0..=2_000_000 { check(i as f32 / 1_900_000.); }
        for level in 1..=255u32 {
            let near = crate::srgb_channel_to_linear((level as f32 - 0.5) / 255.).to_bits();
            for at in near - 400..near + 400 { check(f32::from_bits(at)); }
        }
    }

    /// `apply_body_create_colors_and_paint` as it was.
    fn create_before(
        out: &mut image::RgbaImage, mask: &image::RgbaImage, skin: [f32; 4], sub: [f32; 4], nail: [f32; 4],
        main_srgb: bool, paint: Option<&crate::body_paint::BodyPaint>,
    ) -> Option<()> {
        let (w, h) = out.dimensions();
        let (mw, mh) = mask.dimensions();
        if w == 0 || h == 0 || mw == 0 || mh == 0 {
            return None;
        }
        // Same arithmetic per texel as before, without recomputing the card colours' and the u8 texels' transfer
        // functions for every channel of every texel, and with the rows in parallel (~0.3 s for a 2048 body).
        let linear=|v:f32,c:usize| if c<3 {crate::srgb_channel_to_linear(v)} else {v};
        let (sub_l,nail_l,skin_l):([f32;4],[f32;4],[f32;4])=(std::array::from_fn(|c|linear(sub[c],c)),std::array::from_fn(|c|linear(nail[c],c)),std::array::from_fn(|c|linear(skin[c],c)));
        let base_lut:[f32;256]=std::array::from_fn(|i|{let base=i as f32/255.;if main_srgb {crate::srgb_channel_to_linear(base)} else {base}});
        let raw_lut:[f32;256]=std::array::from_fn(|i|i as f32/255.);
        {
            use rayon::prelude::*;
            let row=w as usize*4;
            out.as_mut().par_chunks_mut(row).enumerate().for_each(|(y,line)|{
                for x in 0..w as usize {
                    let m=crate::sample_rgba_clamped(mask,(x as f32+0.5)/w as f32,(y as f32+0.5)/h as f32);
                    let sub_weight=m[1]*sub[3];
                    let nail_weight=m[2];
                    let p=&mut line[x*4..x*4+4];
                    let mut color: [f32; 4] = std::array::from_fn(|c| {
                        let sub_tint = 1.0 + sub_weight * (sub_l[c] - 1.0);
                        let base=if c<3 {base_lut[p[c] as usize]} else {raw_lut[p[c] as usize]};
                        base * skin_l[c] * sub_tint
                    });
                    if let Some(paint) = paint {
                        // The base bundle decoder's row zero is Unity v=0 here. The final body Blit reverses it.
                        if let Some(over) = paint.colors_at([(x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32], || color) { color = over; }
                    }
                    for c in 0..4 {
                        let nail_tint = 1.0 + nail_weight * (nail_l[c] - 1.0);
                        let value = color[c] * nail_tint;
                        let value=if c<3 {crate::linear_channel_to_srgb(value)}else{value};
                        p[c]=(value*255.).clamp(0.,255.).round() as u8;
                    }
                }
            });
        }
        Some(())
    }

    fn noise(w: u32, h: u32, mut s: u32) -> image::RgbaImage {
        image::RgbaImage::from_fn(w, h, |_, _| image::Rgba(std::array::from_fn(|_| { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 24) as u8 })))
    }

    /// The create pass gives the bytes it gave before it was made fast enough to follow a slider, in place and from a kept
    /// input (then upside down). Reverse: take the mask's texel to the left, or leave out the turn of the rows.
    #[test]
    fn the_create_pass_draws_what_it_drew() {
        for (at, ((w, h), (mw, mh), srgb)) in [((64, 48), (64, 48), false), ((96, 96), (32, 64), true), ((50, 70), (128, 33), false)].into_iter().enumerate() {
            let (base, mask) = (noise(w, h, 7 + at as u32), noise(mw, mh, 99 + at as u32));
            let colours = ([0.93, 0.71, 0.6, 1.], [0.8, 0.3, 0.45, 0.7], [0.2, 0.9, 0.4, 1.]);
            let (mut before, mut now) = (base.clone(), base.clone());
            create_before(&mut before, &mask, colours.0, colours.1, colours.2, srgb, None).unwrap();
            crate::unity::apply_body_create_colors_and_paint(&mut now, &mask, colours.0, colours.1, colours.2, srgb, None).unwrap();
            assert_eq!(now.as_raw(), before.as_raw(), "case {at}");
            let mut kept = image::RgbaImage::new(w, h);
            crate::unity::body_create_rows(&mut kept, w, h, Some(base.as_raw()), &mask, colours.0, colours.1, colours.2, srgb, None).unwrap();
            image::imageops::flip_vertical_in_place(&mut before);
            assert_eq!(kept.as_raw(), before.as_raw(), "case {at}, from a kept input");
        }
    }

    /// So does the overlay composite. Reverse: let a texel with any clear corner count as bare.
    #[test]
    fn the_overlay_draws_what_it_drew() {
        for (at, ((w, h), (ow, oh))) in [((64, 48), (64, 48)), ((96, 96), (32, 64)), ((50, 70), (33, 20))].into_iter().enumerate() {
            let base = noise(w, h, 5 + at as u32);
            let mut over = noise(ow, oh, 77 + at as u32);
            for (x, y, p) in over.enumerate_pixels_mut() { if (x / 5 + y / 7) % 2 == 0 { p.0[3] = 0; } }
            for (from, to) in [(true, true), (false, true), (true, false), (false, false)] {
                let (mut now, mut before) = (base.clone(), base.clone());
                crate::clothes_texture::composite_overlay_rgba(&mut now, &over, from, to).unwrap();
                assert_eq!(now.dimensions(), (w, h));
                for (x, y, d) in before.enumerate_pixels_mut() {
                    let p = crate::sample_rgba_linear(&over, (x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
                    let d = &mut d.0;
                    let alpha = d[3] as f32 / 255.0;
                    let source_alpha = alpha.max(p[3]);
                    for c in 0..3 {
                        let base = d[c] as f32 / 255.;
                        let base = if from { crate::srgb_channel_to_linear(base) } else { base };
                        let value = crate::lerp_f(base, p[c], p[3] * source_alpha);
                        d[c] = crate::to_unorm8(if to { crate::linear_channel_to_srgb(value) } else { value });
                    }
                    d[3] = crate::to_unorm8(crate::lerp_f(alpha, source_alpha, source_alpha));
                }
                assert_eq!(now.as_raw(), before.as_raw(), "case {at} {from} {to}");
            }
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
    const SETTLE: usize = 300;
    type Worlds = std::collections::HashMap<String, crate::pose::Mat4>;
    fn world(s: &OkSession, bone: &str) -> Option<crate::pose::Mat4> {
        crate::bone_world(s.body_skel.as_ref(), s.head_skel.as_ref(), bone)
    }
    /// Where the bones that carry rigid accessories stood when she was opened (`AKKPreviewActor::CaptureRigidFollowerNeutral`).
    fn follow_neutral(s: &OkSession) -> Worlds {
        s.parts.iter().filter_map(|p| p.rigid_follow_bone.clone()).filter_map(|b| Some((b.clone(), world(s, &b)?))).collect()
    }
    /// A part's vertices as drawn: a rigid accessory's are where it hung at the open, moved as its bone has moved since.
    fn followed(s: &OkSession, part: &SessionPart, neutral: &Worlds) -> Vec<[f32; 3]> {
        let Some((from, to)) = part.rigid_follow_bone.as_ref().and_then(|b| Some((neutral.get(b)?, world(s, b)?))) else { return part.positions.clone() };
        let m = crate::pose::mat_mul_pub(&to, &crate::pose::mat_inv_pub(from));
        part.positions.iter().map(|p| std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3])).collect()
    }
    /// The value key number `at` is moved to.
    fn value(at: usize, key: &str, before: i32) -> f32 {
        match key { "body.drawAddLine" => 1., "body.typeBone" => (1 - before) as f32, _ => 0.15 + 0.7 * ((at * 7 % 11) as f32 / 10.) }
    }

    /// **A live edit's body is the body of the card opened again with those values**, for every card of `OK_LIVE_CARDS`:
    /// all keys are moved, the card changed as a save changes it and opened, and every skin texture (per pixel), draw
    /// value, bone and vertex compared. What else of her differs is printed by part: the face half of the skin colour is
    /// `live_face`'s. `OK_TEST_GAME_ROOT`. Reverse: `OK_LIVE_REVERSE=1` leaves the live values as opened -- it must fail.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn a_live_edit_is_the_card_opened_again() {
        let list = std::env::var("OK_LIVE_CARDS").expect("OK_LIVE_CARDS=<list file>");
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        set_keep(true);
        let reverse = std::env::var_os("OK_LIVE_REVERSE").is_some();
        let scratch = std::env::temp_dir().join(format!("ok-live-body-{}.png", std::process::id()));
        let (mut cards, mut textures, mut worst, mut pixels, mut bones, mut verts, mut wrong) = (0, 0, 0u8, 0usize, 0f32, 0f32, Vec::<String>::new());
        let (mut followers, mut swinging) = (0f32, 0f32);
        for card in std::fs::read_to_string(&list).unwrap().lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()) {
            // OK_LIVE_PAINT=1: the card is given two paints first (few wear any), the second at no opacity.
            let painted = scratch.with_extension("painted.png");
            let mut path = std::path::Path::new(card);
            if std::env::var_os("OK_LIVE_PAINT").is_some() {
                let give: Vec<_> = [("body.paintId.0", 1.), ("body.paintId.1", 2.), ("body.paintLayoutId.0", 1.), ("body.paintLayoutId.1", 2.),
                    ("body.paintColor.0.3", 0.8), ("body.paintColor.1.3", 0.6)].map(|(k, v)| (k.to_string(), serde_json::json!(v))).to_vec();
                std::fs::write(&painted, crate::appearance::patch_paths(&std::fs::read(card).unwrap(), 0, &give).unwrap()).unwrap();
                path = &painted;
            }
            let mut shown = open(path);
            let shown_at = follow_neutral(&shown);
            if std::env::var_os("OK_LIVE_PAINT").is_some() {
                assert!(shown.live_body.as_ref().is_some_and(|l| l.recipes.is_empty() || l.paints == [Paint::Here; 2]), "{card}: the paints were not read");
            }
            let Some(live) = shown.live_body.clone() else { println!("LIVEBODY {card}: none"); wrong.push(format!("{card}: no live body")); continue };
            let (mut edits, mut refused, before) = (Vec::new(), Vec::new(), live.values().type_bone);
            for (at, key) in TEXTURE.iter().chain(&MATERIAL).enumerate() {
                let v = value(at, key, before);
                if std::env::var_os("OK_LIVE_HEIGHT").is_some() { continue; }
                if reverse { edits.push((key.to_string(), v)); continue; }
                match live.set(key, v) { Some(_) => edits.push((key.to_string(), v)), None => refused.push(*key) }
            }
            // OK_LIVE_HEIGHT=1: only the height, which was live before these, as the measure of what live hair can be.
            if std::env::var_os("OK_LIVE_HEIGHT").is_some() { edits.push(("body.shapeValueBody.0".into(), (shown.shape_body[0] + 0.25).min(1.))); }
            let bytes = std::fs::read(path).unwrap();
            let edits: Vec<_> = edits.into_iter().map(|(k, v)| { let v = if k == "body.drawAddLine" { serde_json::json!(v != 0.) } else { serde_json::json!(v) }; (k, v) }).collect();
            std::fs::write(&scratch, crate::appearance::patch_paths(&bytes, 0, &edits).unwrap()).unwrap();
            let mut again = open(&scratch);
            let again_at = follow_neutral(&again);
            assert_eq!(shown.parts.len(), again.parts.len(), "{card}");
            for recipe in 0..live.recipes.len() {
                let started = std::time::Instant::now();
                let drawn = live.draw(recipe).unwrap();
                let first = started.elapsed();
                let started = std::time::Instant::now();
                let _ = live.draw(recipe).unwrap();
                println!("LIVEBODY {card} texture {recipe}: {}x{} first {:.1} ms, again {:.1} ms", drawn.width(), drawn.height(), first.as_secs_f64() * 1000., started.elapsed().as_secs_f64() * 1000.);
                for one in live.parts.iter().filter(|p| p.recipe == Some(recipe)) {
                    let want = crate::teximg::load_from_memory(again.parts[one.index].png.as_deref().unwrap()).unwrap().into_rgba8();
                    assert_eq!(drawn.dimensions(), want.dimensions(), "{card} {}", again.parts[one.index].name);
                    worst = worst.max(drawn.as_raw().iter().zip(want.as_raw()).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0));
                    pixels += drawn.pixels().zip(want.pixels()).filter(|(a, b)| a != b).count();
                    textures += 1;
                }
                let png = crate::encode_png(&drawn).unwrap();
                live.store_texture(&mut shown, recipe, &png);
            }
            live.store(&mut shown);
            shown.set_type_bone_live(live.values().type_bone);
            let (body, face) = (again.shape_body.clone(), again.shape_face.clone());
            for s in [&mut shown, &mut again] { s.apply_shape_live(&body, &face); }
            // OK_LIVE_RESWING=1: the chains start over where she stands now, as an open starts them; what is then left apart is
            // no history of the swing.
            if std::env::var_os("OK_LIVE_RESWING").is_some() { for s in [&mut shown, &mut again] { s.reset_accessory_swing(); } }
            // Hair and hanging accessories swing: both are left to come to rest in one held pose before they are compared.
            // (an opened session has no game root, and an animation frame without one returns at once)
            for s in [&mut shown, &mut again] { s.game_root = crate::test_support::game_path(""); }
            for s in [&mut shown, &mut again] { for _ in 0..SETTLE { s.apply_anim_frame(0., 1. / 60.); }
                s.skin_all();
                for i in 0..s.parts.len() { if s.parts[i].runtime_accessory.is_some() { assert!(s.query_private_geometry(i) || !s.parts[i].render_visible, "{}", s.parts[i].name); } }

            }
            for (a, b) in [(&shown.body_skel, &again.body_skel), (&shown.head_skel, &again.head_skel)] {
                let (Some(a), Some(b)) = (a, b) else { continue };
                assert_eq!(a.names, b.names, "{card}");
                for name in &a.names { if let (Some(a), Some(b)) = (a.world_tf(name), b.world_tf(name)) {
                    bones = a.iter().flatten().zip(b.iter().flatten()).fold(bones, |m, (a, b)| m.max((a - b).abs()));
                } }
            }
            let mut others = Vec::new();
            for (index, (a, b)) in shown.parts.iter().zip(&again.parts).enumerate() {
                assert_eq!((&a.name, a.positions.len()), (&b.name, b.positions.len()), "{card}");
                let (at, bt) = (followed(&shown, a, &shown_at), followed(&again, b, &again_at));
                let apart = at.iter().flatten().zip(bt.iter().flatten()).fold(0f32, |m, (a, b)| m.max((a - b).abs()));
                if apart != 0. { println!("LIVEBODY {card} {}/{}: vertices {apart:e} apart, rest {:e}, bone {:?}", a.role, a.name,
                    a.rest_positions.iter().flatten().zip(b.rest_positions.iter().flatten()).fold(0f32, |m, (a, b)| m.max((a - b).abs())), a.rigid_follow_bone); }
                if a.runtime_accessory.is_some() { swinging = swinging.max(apart); } else if a.rigid_follow_bone.is_some() { followers = followers.max(apart); } else { verts = verts.max(apart); }
                let numbers = |p: &SessionPart| (p.normal_detail_scale, p.specular_power, p.specular_power_nail, p.nip_size, p.nip_specular, p.line_tex_on, p.overcolor, p.overcolor2);
                let mat = |p: &SessionPart| p.source_material.as_ref().map(|m| (m.floats.iter().map(|(k, v)| (k.clone(), v.to_bits())).collect::<std::collections::BTreeMap<_, _>>(),
                    m.colors.iter().map(|(k, v)| (k.clone(), v.map(f32::to_bits))).collect::<std::collections::BTreeMap<_, _>>()));
                let same = (a.png == b.png, numbers(a) == numbers(b) && mat(a) == mat(b), a.shader_textures == b.shader_textures);
                if let Some(part) = live.parts.iter().find(|p| p.index == index) {
                    let (_, value, _) = live.values().material()[UNDERHAIR];
                    if LiveBody::follows(part, UNDERHAIR) != (b.overcolor2 == value) { wrong.push(format!("{card} {}: under-hair colour {:?} opened again", a.name, b.overcolor2)); }
                }
                if same != (true, true, true) {
                    others.push(format!("{}/{} texture={} values={} shader={}", a.role, a.name, same.0, same.1, same.2));
                    if live.parts.iter().any(|p| p.index == index) { wrong.push(format!("{card} {}: {same:?}", a.name)); }
                }
            }
            println!("LIVEBODY {card}: refused={refused:?} other parts differing={others:?}");
            cards += 1;
        }
        let _ = std::fs::remove_file(&scratch);
        println!("LIVEBODY cards={cards} textures={textures} max_error={worst} differing_pixels={pixels} bones={bones:e} vertices={verts:e} followers={followers:e} swinging={swinging:e} wrong={wrong:?}");
        assert!(cards > 0 && textures > 0, "nothing was compared");
        // Body, head and garments are the same bits; what swings has come to rest within a fifth of a millimetre.
        assert!(worst == 0 && bones == 0. && verts == 0. && followers < 2e-4 && swinging < 2e-4 && wrong.is_empty(), "a live edit is not the card opened again");
    }
}