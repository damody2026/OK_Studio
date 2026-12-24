//! **The face on screen follows a makeup slider without opening the card again** (the user, 2026-12-22: moving a face
//! paint must answer within two frames, not write the card, open it and show a progress bar).
//!
//! What such a slider changes is small: some constants of the game's own create shader (paint and mole place, size and
//! turn; the cheek, lip line, paint and mole colours) and a few values of the face's draw material (lip and eyeshadow
//! colour, gloss, detail). So an open that was asked to (`keep`) leaves here what it composited the face from -- the
//! shader, its textures and samplers, the constants -- and a live edit draws that again with the new constants, through
//! the same functions the open used (`face_create_source::card_constants`, `clothes_gpu.cpp` `draw_set`). There is no
//! second description of the face to drift away from the first; `Docs/READER_LIVE_EDIT.md`.
use crate::{card::CardInfo, face_create_gpu::Constants, session::OkSession};
use std::{collections::VecDeque, sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, RwLock}};

/// Everything of a card that a live face edit can change.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Values {
    pub skin: [f32; 4], pub skin_sub: [f32; 4],
    pub paint_colors: [[f32; 4]; 2], pub cheek: [f32; 4], pub lip_line: [f32; 4], pub mole: [f32; 4],
    pub paint_layouts: [[f32; 4]; 2], pub mole_layout: [f32; 4],
    pub lip: [f32; 4], pub eyeshadow: [f32; 4],
    pub detail_power: f32, pub cheek_gloss: f32, pub lip_gloss: f32,
    pub eyebrow: [f32; 4], pub eyeline: [f32; 4],
    /// The left eye's, the right eye's.
    pub pupils: [crate::card::PupilInfo; 2],
    pub white: [f32; 4], pub white_sub: [f32; 4],
    /// The upper and the lower highlight: colour, and place (x, y).
    pub highlights: [[f32; 4]; 2], pub highlight_places: [[f32; 2]; 2],
    /// Both pupils' place and size: x, y, width, height.
    pub pupil_place: [f32; 4],
}

/// What an edit moves: the composited texture, the draw material's values, or only parts of their own (`Tint`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Moves { Texture, Material, Parts }

impl Values {
    pub fn of(card: &CardInfo) -> Self {
        Values { skin: card.skin_color, skin_sub: card.skin_sub_color, paint_colors: card.paint_colors, cheek: card.cheek_color,
            lip_line: card.lip_line_color, mole: card.mole_color, paint_layouts: card.paint_layouts, mole_layout: card.mole_layout,
            lip: card.lip_color, eyeshadow: card.eyeshadow_color, detail_power: card.face_detail_power,
            cheek_gloss: card.cheek_gloss_power, lip_gloss: card.lip_gloss_power,
            eyebrow: card.eyebrow_color, eyeline: card.eyeline_color, pupils: card.pupils.clone(),
            white: card.white_base_color, white_sub: card.white_sub_color, highlights: [card.hl_up_color, card.hl_down_color],
            highlight_places: [[card.hl_up_x, card.hl_up_y], [card.hl_down_x, card.hl_down_y]],
            pupil_place: [card.pupil_x, card.pupil_y, card.pupil_width, card.pupil_height] }
    }
    /// The field a property key names (`face.baseMakeup.paintLayout.0.1`: the first paint's vertical place).
    fn field(&mut self, key: &str) -> Option<(&mut f32, Moves)> {
        use Moves::{Material, Parts, Texture};
        if let Some((side, what)) = key.strip_prefix("face.pupil.").and_then(|k| k.split_once('.')) {
            let pupil = self.pupils.get_mut(side.parse::<usize>().ok()?)?;
            let field = match what.split_once('.') {
                Some(("baseColor", at)) => pupil.base_color.get_mut(at.parse::<usize>().ok()?)?,
                Some(("subColor", at)) => pupil.sub_color.get_mut(at.parse::<usize>().ok()?)?,
                None if what == "gradBlend" => &mut pupil.grad_blend,
                None if what == "gradOffsetY" => &mut pupil.grad_offset_y,
                None if what == "gradScale" => &mut pupil.grad_scale,
                _ => return None,
            };
            return Some((field, Parts));
        }
        let mut parts = key.split('.');
        let (section, name) = (parts.next()?, parts.next()?);
        let name = if name == "baseMakeup" { parts.next()? } else { name };
        let rest: Vec<usize> = parts.map(|p| p.parse().ok()).collect::<Option<_>>()?;
        let (list, moves): (&mut [f32], Moves) = match (section, name, rest.as_slice()) {
            ("face", "detailPower", []) => return Some((&mut self.detail_power, Material)),
            ("face", "cheekGlossPower", []) => return Some((&mut self.cheek_gloss, Material)),
            ("face", "lipGlossPower", []) => return Some((&mut self.lip_gloss, Material)),
            ("face", "pupilX", []) => return Some((&mut self.pupil_place[0], Parts)),
            ("face", "pupilY", []) => return Some((&mut self.pupil_place[1], Parts)),
            ("face", "pupilWidth", []) => return Some((&mut self.pupil_place[2], Parts)),
            ("face", "pupilHeight", []) => return Some((&mut self.pupil_place[3], Parts)),
            ("face", "hlUpX", []) => return Some((&mut self.highlight_places[0][0], Parts)),
            ("face", "hlUpY", []) => return Some((&mut self.highlight_places[0][1], Parts)),
            ("face", "hlDownX", []) => return Some((&mut self.highlight_places[1][0], Parts)),
            ("face", "hlDownY", []) => return Some((&mut self.highlight_places[1][1], Parts)),
            ("face", "hlUpColor", [_]) => (&mut self.highlights[0], Parts),
            ("face", "hlDownColor", [_]) => (&mut self.highlights[1], Parts),
            ("face", "whiteBaseColor", [_]) => (&mut self.white, Parts),
            ("face", "whiteSubColor", [_]) => (&mut self.white_sub, Parts),
            ("face", "paintLayout", [layer, _]) => (self.paint_layouts.get_mut(*layer)?, Texture),
            ("face", "paintColor", [layer, _]) => (self.paint_colors.get_mut(*layer)?, Texture),
            ("face", "cheekColor", [_]) => (&mut self.cheek, Texture),
            ("face", "lipLineColor", [_]) => (&mut self.lip_line, Texture),
            ("face", "moleColor", [_]) => (&mut self.mole, Texture),
            ("face", "moleLayout", [_]) => (&mut self.mole_layout, Texture),
            ("face", "lipColor", [_]) => (&mut self.lip, Material),
            ("face", "eyeshadowColor", [_]) => (&mut self.eyeshadow, Material),
            ("face", "eyebrowColor", [_]) => (&mut self.eyebrow, Parts),
            ("face", "eyelineColor", [_]) => (&mut self.eyeline, Parts),
            ("body", "skinMainColor", [_]) => (&mut self.skin, Texture),
            ("body", "skinSubColor", [_]) => (&mut self.skin_sub, Texture),
            _ => return None,
        };
        list.get_mut(*rest.last()?).map(|v| (v, moves))
    }
    /// The draw material's values, in the order `flows` counts them. True: a colour property.
    fn material(&self) -> [(&'static str, [f32; 4], bool); 5] {
        let number = |v| [v, 0., 0., 0.];
        [("_overcolor1", self.lip, true), ("_overcolor3", self.eyeshadow, true),
         ("_DetailNormalMapScale", number(self.detail_power), false), ("_SpecularPower", number(self.cheek_gloss), false),
         ("_SpecularPowerNail", number(self.lip_gloss), false)]
    }
}

/// What read kinds may take in memory (`appearance/live_kind.rs`, `live_body_kind.rs`); less on a machine of little memory.
pub(crate) static KIND_BUDGET: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(192 << 20);
/// Another kind of makeup picked from the list, as its row draws it (`appearance/live_kind.rs` reads it).
pub(crate) struct Kind { pub target: String, pub what: What }
pub(crate) enum What {
    /// A texture of the composite (`LAYERS`); None: the row draws none.
    Layer(usize, Arc<Option<crate::clothes_gpu::Texture>>),
    /// A texture of the face's draw material: 0 the lip (`_overtex1`), 1 the eyeshadow (`_overtex3`).
    Over(usize, Option<Arc<Over>>),
    /// The skin's detail: its line mask and its normal (as numbers).
    Detail([Layer; 2]),
    /// The eyebrow, the lower eye line, the upper one and its shadow, the nose, or the eye white.
    Thin(Vec<Option<Arc<Thin>>>),
    /// The pupil of one side (`target` says which): its picture and whether that is linear; or its gradient.
    Pupil(usize, Arc<Vec<u8>>, bool),
    Gradient(usize, Option<Arc<Vec<u8>>>),
    /// The upper (0) or lower (1) highlight of both eyes.
    Highlight(usize, Option<Arc<Over>>),
    /// A position preset: horizontal, vertical, turn, size.
    Place([f32; 4]),
    /// The overlays of the card and outfit now: under the composite (KSOX kind 4) and over it (2); under and over each iris;
    /// in the place of the eyebrow's texture and the upper eye line's.
    Overlays([Option<Vec<u8>>; 2], [[Layer; 2]; 2], [Layer; 2]),
}
type Layer = Option<Arc<Vec<u8>>>;
type Mark = Option<(usize, u32)>;
fn mark(png: Option<&[u8]>) -> Mark { png.map(|p| (p.len(), crc32fast::hash(p))) }
/// `cell`'s value, made here when it has none. Not `get_or_init`: a pool thread that waits inside the making (it is parallel)
/// can take up another drawing that wants the same cell, and would then wait for itself. Two may make it; one is kept.
fn once<T>(cell: &std::sync::OnceLock<T>, make: impl FnOnce() -> T) -> &T {
    if cell.get().is_none() { let made = make(); let _ = cell.set(made); }
    cell.get().expect("set above")
}
/// Overlays changed since the open, decoded by the first drawing with them. `main`: the main texture over the lower one.
struct Overlays { png: [Option<Vec<u8>>; 2], main: std::sync::OnceLock<Option<crate::clothes_gpu::Texture>>, over: std::sync::OnceLock<Option<image::RgbaImage>>, samples: std::sync::OnceLock<Option<crate::clothes_texture::OverlaySamples>> }
/// `said`: what the session says of its sampling, when that is less than `settings`.
pub(crate) struct Over { pub png: Vec<u8>, pub settings: [i32; 5], pub said: Option<[i32; 5]> }
impl Over { pub fn new(png: Vec<u8>, settings: [i32; 5]) -> Self { Over { png, settings, said: Some(settings) } } }
impl Kind {
    pub fn bytes(&self) -> usize {
        1024 + match &self.what {
            What::Layer(_, t) => t.as_ref().as_ref().map_or(0, |t| t.data.len()),
            What::Over(_, o) => o.as_ref().map_or(0, |o| o.png.len()),
            What::Detail(both) => both.iter().flatten().map(|p| p.len()).sum(),
            What::Thin(all) => all.iter().flatten().map(|t| match &t.picture {
                Picture::Tinted { source, decoded } => source.len() + decoded.get().and_then(Option::as_ref).map_or(0, |i| i.as_raw().len()),
                Picture::White { source, size, made, .. } => source.len() + made.get().map_or(0, |_| (size * size * 16) as usize), _ => 0 }).sum(),
            What::Pupil(_, source, _) => source.len(),
            What::Gradient(_, picture) => picture.as_ref().map_or(0, |p| p.len()),
            What::Highlight(_, o) => o.as_ref().map_or(0, |o| o.png.len()),
            What::Place(_) => 0,
            What::Overlays(all, ..) => all.iter().flatten().map(Vec::len).sum(),
        }
    }
}
const OVER: [&str; 2] = ["_overtex1", "_overtex3"];
/// The highlights' textures on an iris's draw material.
const HIGHLIGHT: [&str; 2] = ["_overtex1", "_overtex2"];
/// The composite's textures a kind stands in for -- cheek, lip line, paint 1 and 2, mole: the place in
/// `compose`'s texture list and the KK shader's transform constant, (KKS, KK).
const LAYERS: [([usize; 2], usize); 5] = [([1, 2], 9), ([3, 3], 11), ([4, 4], 5), ([6, 6], 16), ([7, 7], 13)];
type Layers = [Option<Arc<Option<crate::clothes_gpu::Texture>>>; 5];

enum Inputs {
    /// As the open left them: main memory only, until somebody edits.
    Read { shader: Vec<u8>, textures: Box<[crate::clothes_gpu::Texture; 8]> },
    #[cfg(windows)]
    OnDevice { kept: crate::face_create_gpu::Kept, own: Box<[crate::clothes_gpu::Texture; 5]>, shown: Layers,
        /// The overlays the main texture has under it; None: as the open made it, `main`.
        under: Option<Arc<Overlays>>, main: Box<crate::clothes_gpu::Texture> },
    Failed,
}
/// The face composite of one open, ready to be drawn with other constants.
pub(crate) struct Recipe {
    inputs: Mutex<Inputs>, constants: Constants, forge_head: bool, size: u32, quality: u32,
    /// KSOX's overlay over the composite (kind 2).
    over: Option<image::RgbaImage>,
    over_samples: std::sync::OnceLock<Option<crate::clothes_texture::OverlaySamples>>,
    /// The card's skin colour is painted into the source texture (a head row the shader cannot tint): it cannot follow.
    skin_in_source: bool,
    /// KSOX's size limit as the open read it (`clothes_texture::ksox_size_limit_mult_active`).
    limit: u32,
    /// The KK shader's transform of each `LAYERS` texture.
    layer_st: [[f32; 4]; 5],
    /// The main texture without an overlay, and which two the open put on.
    bare: Option<crate::face_create_source::Bare>, marks: [Mark; 2],
}
/// One parallel step of a live drawing on the drawings' own threads: the common ones may be reading a whole mod catalogue
/// (the maker's pages do, for seconds after they open), and a drawing queued behind that is on screen frames late.
///
/// Only a step that takes no lock goes in here, never a whole drawing. A rayon thread that waits for its loop takes other
/// work of the pool meanwhile: with whole drawings in it, the thread making an iris (inside `made`'s OnceLock) took the
/// drawing of another part with the same iris and waited there for itself, and no drawing of hers ever came back (2026-12-23).
fn step<R: Send>(work: impl FnOnce() -> R + Send) -> R {
    static POOL: std::sync::OnceLock<Option<rayon::ThreadPool>> = std::sync::OnceLock::new();
    match POOL.get_or_init(|| rayon::ThreadPoolBuilder::new().num_threads(4).thread_name(|i| format!("ok-live-face-{i}")).build().ok()) {
        Some(pool) => pool.install(work), None => work(),
    }
}
impl Recipe {
    #[allow(clippy::too_many_arguments)]
    pub fn new(shader: Vec<u8>, textures: [crate::clothes_gpu::Texture; 8], constants: Constants, forge_head: bool,
        size: u32, quality: u32, over: Option<&[u8]>, skin_in_source: bool, layer_st: [[f32; 4]; 5]) -> Option<Self> {
        let over = match over { Some(png) => Some(crate::teximg::load_from_memory(png).ok()?.into_rgba8()), None => None };
        Some(Recipe { inputs: Mutex::new(Inputs::Read { shader, textures: Box::new(textures) }), constants, forge_head, size, quality, over, over_samples: Default::default(), skin_in_source, limit: crate::clothes_texture::ksox_size_limit_mult_active(), layer_st, bare: None, marks: [None; 2] })
    }
    pub fn overlaid(self, bare: Option<crate::face_create_source::Bare>, overlays: [Option<&[u8]>; 2]) -> Self { Recipe { bare, marks: overlays.map(mark), ..self } }
    fn draw(&self, values: &Values, layers: &Layers, overlays: Option<&Arc<Overlays>>) -> Result<image::RgbaImage, String> {
        let mut constants = self.constants;
        if self.forge_head {
            for ((layer, (_, at)), st) in layers.iter().zip(LAYERS).zip(self.layer_st) {
                if let Some(layer) = layer { constants[at] = if layer.is_some() { st } else { [1., 1., 0., 0.] }; }
            }
        }
        crate::face_create_source::card_constants(&mut constants, self.forge_head, values);
        #[cfg(not(windows))] { let _ = constants; return Err("D3D11 unavailable".into()); }
        #[cfg(windows)] {
            // Before the lock: it is laid over in parallel (`once`).
            let laid = overlays.and_then(|o| once(&o.main, || self.bare.as_ref()?.under(o.png[0].as_deref())).as_ref());
            let mut inputs = self.inputs.lock().unwrap_or_else(|e| e.into_inner());
            if let Inputs::Read { shader, textures } = &*inputs {
                let made = crate::face_create_gpu::Kept::new(shader, textures, self.size, self.size, self.quality, self.forge_head);
                let own = Box::new(LAYERS.map(|(at, _)| textures[at[usize::from(self.forge_head)]].clone()));
                let main = Box::new(textures[self.main_at()].clone());
                *inputs = match made {
                    Ok(kept) => Inputs::OnDevice { kept, own, shown: Default::default(), under: None, main },
                    Err(error) => { *inputs = Inputs::Failed; return Err(error); }
                };
            }
            let Inputs::OnDevice { kept, own, shown, under, main } = &mut *inputs else { return Err("the face composite could not be kept on the GPU".into()) };
            let began = std::time::Instant::now();
            // This composite can be another shown card's too: each drawing puts its own layers in first.
            let mut placed = Ok(());
            for i in 0..LAYERS.len() {
                if match (&layers[i], &shown[i]) { (Some(a), Some(b)) => Arc::ptr_eq(a, b), (None, None) => true, _ => false } { continue; }
                let texture = match &layers[i] { Some(layer) => layer.as_ref().clone().unwrap_or_else(crate::face_create_source::no_layer), None => own[i].clone() };
                placed = kept.replace(LAYERS[i].0[usize::from(self.forge_head)], &texture);
                if placed.is_err() { break; }
                shown[i] = layers[i].clone();
            }
            if match (overlays, &*under) { (Some(a), Some(b)) => !Arc::ptr_eq(a, b), (None, None) => false, _ => true } {
                let texture = match overlays {
                    Some(_) => laid.ok_or("the face's texture takes no such overlay")?,
                    None => &**main,
                };
                placed = placed.and_then(|()| kept.replace(self.main_at(), texture));
                *under = overlays.cloned();
            }
            let drawn = placed.and_then(|()| kept.draw(&constants));
            let gpu = began.elapsed().as_secs_f64() * 1000.;
            if drawn.is_err() { *inputs = Inputs::Failed; }
            drop(inputs);
            let mut image = drawn?;
            let (over, samples) = match overlays {
                Some(o) => (match &o.png[1] {
                    Some(png) => Some(once(&o.over, || Some(crate::teximg::load_from_memory(png).ok()?.into_rgba8())).as_ref().ok_or("the face overlay does not decode")?),
                    None => None,
                }, &o.samples),
                None => (self.over.as_ref(), &self.over_samples),
            };
            let sampled = over.and_then(|over| once(samples, || step(|| crate::clothes_texture::OverlaySamples::new(over, image.dimensions(), self.limit))).as_ref());
            let sampled = sampled.is_some_and(|s| step(|| s.over(&mut image)));
            if std::env::var_os("OK_LIVE_FACE_PROFILE").is_some() {
                let line = format!("ok-extract: LIVEFACE draw gpu={gpu:.2} ms overlay={:.2} ms sampled={sampled}", began.elapsed().as_secs_f64() * 1000. - gpu);
                crate::ok_log!("{line}"); println!("{line}");
            }
            if sampled { return Ok(image); }
            if let Some(over) = over { step(|| crate::clothes_texture::composite_overlay_rgba_at(&mut image, over, true, true, self.limit)).ok_or("the face overlay is empty")?; }
            Ok(image)
        }
    }
    /// Where the main texture is among the composite's (KK t0, KKS t2).
    fn main_at(&self) -> usize { if self.forge_head { 0 } else { 2 } }
}

static KEEP: AtomicBool = AtomicBool::new(false);
/// Whether the opens of this process leave their face composite for live edits (the card reader; never the street).
pub(crate) fn set_keep(on: bool) { KEEP.store(on, Ordering::Relaxed); }
pub(crate) fn keeping() -> bool { KEEP.load(Ordering::Relaxed) }

/// A face texture an open made, by its own bytes: the open's end finds it again whichever thread composited it and
/// whether or not this view had it already (`early_pictures`, `view_memo`), and a face that ended up with another
/// texture (Material Editor's, a mod's) finds nothing.
/// What another kind is read against: the card's head row (an eye line has a texture per head) and, for a Koikatsu 1
/// card, the root its own game's rows and textures came from (its base library), not the picker's installation.
#[derive(Clone, Debug, Default)]
pub(crate) struct From { pub head: i32, pub kk: Option<std::path::PathBuf> }
#[derive(Clone)]
struct Left { picture: (usize, u32, u32), digest: u64, values: Values, recipe: Option<Arc<Recipe>>, outfit_makeup: bool, limit: u32, from: From,
    /// Material Editor's textures on the head: material and property.
    edited: Vec<(String, String)>,
    /// The ones it moves or scales, with or without a texture of its own (C003's nose line).
    placed: Vec<(String, String)> }
static LEFT: Mutex<VecDeque<Left>> = Mutex::new(VecDeque::new());
/// The opens running at once (the shown card, the ones warmed behind it).
const KEPT_OPENS: usize = 6;

fn picture(png: &[u8]) -> (usize, u32, u32) {
    let (a, b) = png.split_at(png.len() / 2);
    (png.len(), crc32fast::hash(a), crc32fast::hash(b))
}
/// `recipe` None: the face draws Material Editor's texture instead, which no makeup slider changes.
pub(crate) fn leave(png: &[u8], game: &std::path::Path, card: &CardInfo, recipe: impl FnOnce() -> Option<Option<Recipe>>) {
    if !keeping() { return; }
    let Some(recipe) = recipe() else { return };
    let left = Left { picture: picture(png), digest: card.source_digest, values: Values::of(card), recipe: recipe.map(Arc::new), outfit_makeup: card.outfit_makeup, limit: crate::clothes_texture::ksox_size_limit_mult_active(), from: From { head: card.head_id, kk: crate::card::marker_is_kk(&card.marker).then(|| game.to_owned()) },
        edited: card.me_tex.keys().filter(|k| k.0 == 4).map(|k| (k.3.to_ascii_lowercase(), k.4.trim_start_matches('_').to_ascii_lowercase())).collect(),
        placed: card.me_float.iter().filter(|(k, v)| k.0 == 4 && [("_st_x", 1.), ("_st_y", 1.), ("_st_z", 0.), ("_st_w", 0.)].iter().any(|(end, plain)| k.4.ends_with(end) && **v != *plain))
            .map(|(k, _)| (k.3.to_ascii_lowercase(), k.4[..k.4.len() - 5].to_owned())).collect() };
    let mut all = LEFT.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|l| l.picture != left.picture);
    while all.len() >= KEPT_OPENS { all.pop_front(); }
    all.push_back(left);
}

/// A part of the face with colours of its own: the eyebrow, the eye lines and the eye line's shadow, which takes the
/// skin's (each one card colour, `head_body.rs` `head_detail_source_spec`); the eye whites; the iris of one side (0 left,
/// 1 right, as the card counts them), whose material holds the highlights.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tint { Eyebrow, Eyeline, Skin, Nose, White, Iris(usize) }
/// What a key moves of such a part (`Part::moved`).
#[derive(Clone, Copy, PartialEq)]
enum Change { Tinted, Texture, Highlight(usize), HighlightPlace(usize, usize), Place }
impl Tint {
    fn of(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        if name.contains("hitomi") { return Some(if !name.contains("02") { Tint::White } else { Tint::Iris(usize::from(name.contains("_r"))) }); }
        if name.contains("nose") { return Some(Tint::Nose); }
        if name.contains("mayuge") { Some(Tint::Eyebrow) } else if !name.contains("eyeline") { None }
        else if name.ends_with("_kage") { Some(Tint::Skin) } else { Some(Tint::Eyeline) }
    }
    fn change(self, key: &str) -> Option<Change> {
        let name = key.strip_prefix("face.").unwrap_or(key);
        match self {
            Tint::Eyebrow => name.starts_with("eyebrowColor.").then_some(Change::Tinted),
            Tint::Eyeline => name.starts_with("eyelineColor.").then_some(Change::Tinted),
            Tint::Skin => key.starts_with("body.skinMainColor.").then_some(Change::Tinted),
            Tint::Nose => None,
            Tint::White => (name.starts_with("whiteBaseColor.") || name.starts_with("whiteSubColor.")).then_some(Change::Texture),
            Tint::Iris(side) => Some(match name.split('.').next()? {
                "pupil" if name.strip_prefix("pupil.")?.split('.').next()?.parse() == Ok(side) => Change::Texture,
                "hlUpColor" => Change::Highlight(0), "hlDownColor" => Change::Highlight(1),
                "hlUpX" => Change::HighlightPlace(0, 0), "hlUpY" => Change::HighlightPlace(0, 1),
                "hlDownX" => Change::HighlightPlace(1, 0), "hlDownY" => Change::HighlightPlace(1, 1),
                "pupilX" | "pupilY" | "pupilWidth" | "pupilHeight" => Change::Place,
                _ => return None,
            }),
        }
    }
    /// Which picture of another `target` a part of this sort draws (`What::Thin`); `low`: a part of the lower eye line.
    fn shows(self, target: &str, low: bool) -> Option<usize> {
        match (target, self, low) {
            ("eyebrow", Tint::Eyebrow, _) | ("eyeline_down", Tint::Eyeline, true) | ("eyeline_up", Tint::Eyeline, false) | ("nose", Tint::Nose, _) | ("eye_white", Tint::White, _) => Some(0),
            ("eyeline_up", Tint::Skin, false) => Some(1),
            _ => None,
        }
    }
    /// As the open writes it: the alpha is the texture's, never the colour's.
    fn color(self, values: &Values) -> [f32; 4] {
        let c = match self { Tint::Eyebrow => values.eyebrow, Tint::Eyeline => values.eyeline, Tint::Skin => values.skin, Tint::Nose | Tint::White | Tint::Iris(_) => [1.; 4] };
        [c[0], c[1], c[2], 1.]
    }
}
/// How an open made such a part's picture: what it was before the card's colours were laid in.
enum Picture {
    Tinted { source: Vec<u8>, decoded: std::sync::OnceLock<Option<Pixels>> },
    White { source: Vec<u8>, linear: bool, flip: bool, size: u32, made: std::sync::OnceLock<Option<crate::WhiteBake>> },
    Iris(Box<IrisPicture>),
}
/// A picture's pixels, and the same made small, for while a hand is on the slider: a mod's eye line can be 4096 x 4096 (C003),
/// 85 MB to tint, mip and upload again for every frame of a drag.
struct Pixels { full: image::RgbaImage, small: std::sync::OnceLock<Option<image::RgbaImage>> }
impl std::ops::Deref for Pixels { type Target = image::RgbaImage; fn deref(&self) -> &image::RgbaImage { &self.full } }
impl Pixels {
    /// The longest side of a small one.
    const SMALL: u32 = 1024;
    fn read(source: &[u8]) -> Option<Self> { Some(Pixels { full: crate::teximg::load_from_memory(source).ok()?.into_rgba8(), small: Default::default() }) }
    /// None: it is no larger than that.
    fn small(&self) -> Option<&image::RgbaImage> {
        let (w, h) = self.full.dimensions();
        let k = w.max(h).div_ceil(Self::SMALL).next_power_of_two();
        if k < 2 { return None; }
        once(&self.small, || {
            use rayon::prelude::*;
            let (to_w, to_h) = ((w / k).max(1), (h / k).max(1));
            let mut out = image::RgbaImage::new(to_w, to_h);
            step(|| out.as_mut().par_chunks_mut(to_w as usize * 4).enumerate().for_each(|(y, line)| for (x, p) in line.chunks_exact_mut(4).enumerate() {
                let (mut sum, mut n) = ([0u32; 4], 0);
                for v in (y as u32 * k)..((y as u32 + 1) * k).min(h) { for u in (x as u32 * k)..((x as u32 + 1) * k).min(w) {
                    for (s, c) in sum.iter_mut().zip(self.full.get_pixel(u, v).0) { *s += u32::from(c); }
                    n += 1;
                } }
                for (c, s) in p.iter_mut().zip(sum) { *c = ((s + n / 2) / n) as u8; }
            }));
            Some(out)
        }).as_ref()
    }
}
/// What an iris is made of, and what it made. Whatever of it another kind, an overlay or the other eye replaces is replaced
/// here (`LiveFace::recompose`).
#[derive(Clone)]
struct IrisPicture { source: Arc<Vec<u8>>, linear: bool, gradient: Layer, highlights: [Layer; 2],
    /// KSOX's overlays: under the drawing, and over the drawn iris.
    under: Layer, over: Layer, limit: u32,
    /// The upper overlay decoded, kept from one pupil to the next: it can be far larger than the iris (2134 x 2134 on C012).
    laid: Arc<std::sync::OnceLock<Option<image::RgbaImage>>>, made: Arc<std::sync::OnceLock<Option<crate::IrisBake>>> }
impl IrisPicture {
    fn bake(&self) -> Option<crate::IrisBake> {
        let of = |l: &Layer| l.clone();
        let (gradient, up, down) = (of(&self.gradient), of(&self.highlights[0]), of(&self.highlights[1]));
        let under = self.under.as_ref().map(|u| crate::head_body::iris_over_its_underlay(self.source.to_vec(), self.linear, Some(u), self.limit));
        let (source, linear) = under.as_ref().map_or((self.source.as_slice(), self.linear), |(png, linear)| (png.as_slice(), *linear));
        step(|| crate::IrisBake::new(source, gradient.as_deref().map(Vec::as_slice), up.as_deref().map(Vec::as_slice), down.as_deref().map(Vec::as_slice), linear))
    }
    fn laid(&self) -> Result<Option<&image::RgbaImage>, String> {
        let Some(png) = &self.over else { return Ok(None) };
        once(&self.laid, || Some(crate::teximg::load_from_memory(png).ok()?.into_rgba8())).as_ref().map(Some).ok_or_else(|| "the iris overlay does not decode".into())
    }
}
pub(crate) struct Thin { picture: Picture, tint: Tint,
    /// Which of the two the card's colour is in: the texture, the material's `_Color`, both, or (Material Editor's) neither.
    texture: bool, color: bool,
    /// Material Editor's picture: picking another kind takes that away, and what is under it only an open knows.
    edited: bool,
    /// The colour laid into the texture where it is Material Editor's own, not the card's.
    by: Option<[f32; 4]>,
    /// KSOX's picture in the place of this one, as the open had it.
    cover: Option<Arc<Cover>> }
/// An overlay that takes the place of a line's texture (`clothes_texture::ksox_line_picture`).
struct Cover { png: Arc<Vec<u8>>, limit: u32, decoded: std::sync::OnceLock<Option<image::RgbaImage>>,
    /// What the texture's sampling was said to be before it (`runtime_textures`), and whether there was a texture at all.
    plain: Option<[i32; 5]>, alone: bool }
impl Cover {
    /// A render target of the plugin's (`Util.CreateRT`).
    const SAMPLING: Sampling = (Some([1; 5]), [1; 5]);
    /// Which of the two lines it is for.
    fn place(part: &Part) -> Option<usize> { crate::clothes_texture::ksox_line_kind(&part.name).map(|kind| usize::from(kind == 30)) }
    fn draw(&self, replaces: (u32, u32)) -> Option<image::RgbaImage> {
        let over = once(&self.decoded, || Some(crate::teximg::load_from_memory(&self.png).ok()?.into_rgba8())).as_ref()?;
        step(|| crate::clothes_texture::ksox_line_picture(over, (!self.alone).then_some(replaces), self.limit))
    }
}
impl Thin {
    /// A picked kind's picture; where the colour goes is the part's own (`LiveFace::pick`).
    pub fn picture(source: Vec<u8>) -> Self { Thin { picture: Picture::Tinted { source, decoded: Default::default() }, tint: Tint::Skin, texture: false, color: false, edited: false, by: None, cover: None } }
    pub fn white(source: Vec<u8>, linear: bool, flip: bool) -> Self {
        let size = if crate::character_hi_poly() { 512 } else { 256 };
        Thin { picture: Picture::White { source, linear, flip, size, made: Default::default() }, tint: Tint::White, texture: true, color: false, edited: false, by: None, cover: None }
    }
    /// Decodes what it is drawn from, once; not where memory is short, a page of them would be a hundred megabytes.
    fn warm(&self) {
        if KIND_BUDGET.load(Ordering::Relaxed) < 100 << 20 { return; }
        match &self.picture {
            Picture::Tinted { source, decoded } if !source.is_empty() => { once(decoded, || Pixels::read(source)); }
            Picture::White { source, linear, flip, size, made } => { once(made, || crate::WhiteBake::new(source, *linear, *size, *flip)); }
            _ => {}
        }
    }
    fn iris(&self) -> Option<&IrisPicture> { match &self.picture { Picture::Iris(iris) if !self.edited => Some(iris), _ => None } }
    /// The bytes of a picture one colour is laid over; None: an eye's, made of several.
    fn source(&self) -> Option<&[u8]> { match &self.picture { Picture::Tinted { source, .. } => Some(source), _ => None } }
    fn size(&self) -> Option<(u32, u32)> {
        let Picture::Tinted { source, decoded } = &self.picture else { return None };
        once(decoded, || Pixels::read(source)).as_ref().map(|i| i.dimensions())
    }
    /// `small`: a large one may come smaller (`Pixels::small`), to be drawn again whole.
    fn draw(&self, values: &Values, picked: Option<&Thin>, cover: Option<&Cover>, small: bool) -> Result<image::RgbaImage, String> {
        let broken = "the part's texture does not decode";
        Ok(match &picked.unwrap_or(self).picture {
            Picture::Tinted { source, decoded } => {
                let pixels = once(decoded, || Pixels::read(source)).as_ref().ok_or(broken)?;
                // Made with the first whole one, which nobody waits for.
                let less = if cover.is_none() { pixels.small() } else { None };
                let mut image = less.filter(|_| small).unwrap_or(&pixels.full).clone();
                if let Some(cover) = cover { image = cover.draw(image.dimensions()).ok_or("the overlay does not decode")?; }
                if let Some(factors) = self.texture.then(|| self.tint.color(values)).or(self.by).and_then(crate::unity::tint_factors) { step(|| crate::unity::tint_rgba(&mut image, factors)); }
                image
            }
            Picture::White { source, linear, flip, size, made } =>
                once(made, || crate::WhiteBake::new(source, *linear, *size, *flip)).as_ref().ok_or(broken)?.draw(values.white, values.white_sub),
            Picture::Iris(iris) => {
                let Tint::Iris(side) = self.tint else { return Err("an iris of no side".into()) };
                let (bake, over) = (once(&iris.made, || iris.bake()).as_ref().ok_or(broken)?, iris.laid()?);
                let mut image = step(|| bake.draw(&values.pupils[side], values.highlights, values.highlight_places.map(|p| p[1])));
                if let Some(over) = over { step(|| crate::clothes_texture::composite_overlay_rgba_at(&mut image, over, true, true, iris.limit)).ok_or("the iris overlay is empty")?; }
                image
            }
        })
    }
    fn baked_highlight(&self, at: usize) -> bool { matches!(&self.picture, Picture::Iris(iris) if iris.highlights[at].is_some()) }
}
static LEFT_THIN: Mutex<VecDeque<((usize, u32, u32), Arc<Thin>)>> = Mutex::new(VecDeque::new());
/// `drawn`: the picture an open gave part `name`, made from `source`.
pub(crate) fn leave_thin(drawn: &[u8], source: &[u8], name: &str, texture: bool, color: bool, edited: bool, by: Option<[f32; 4]>) {
    let Some(tint) = Tint::of(name).filter(|_| keeping()) else { return };
    leave_part(drawn, Thin { picture: Picture::Tinted { source: source.to_vec(), decoded: Default::default() }, tint, texture, color, edited, by, cover: None });
}
/// Whether the texture `drawn` of the head part `name` already has a colour other than white laid into it: Material Editor's own,
/// or the card's. Its material's `_Color` is then white, and a colour put there would be laid over the other.
pub(crate) fn has_colour_in_picture(name: &str, drawn: &[u8]) -> bool {
    let Some(tint) = Tint::of(name) else { return false };
    let mine = picture(drawn);
    let thin = LEFT_THIN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(p, t)| *p == mine && t.tint == tint).map(|(_, t)| t.clone());
    let Some(thin) = thin else { return false };
    if let Some(by) = thin.by { return crate::unity::tint_factors(by).is_some(); }
    // The card's colour is not kept beside it: a white one hands the picture on as it was (`tint_png`).
    thin.texture && thin.source().is_some_and(|source| !source.is_empty() && source != drawn)
}
/// A line drawn from KSOX's overlay `over` in the place of `source` (None: the list has nothing there).
#[allow(clippy::too_many_arguments)]
pub(crate) fn leave_line(drawn: &[u8], source: Option<&[u8]>, name: &str, texture: bool, color: bool, by: Option<[f32; 4]>, over: Vec<u8>, limit: u32, plain: Option<[i32; 5]>) {
    let Some(tint) = Tint::of(name).filter(|_| keeping()) else { return };
    let cover = Some(Arc::new(Cover { png: Arc::new(over), limit, decoded: Default::default(), plain, alone: source.is_none() }));
    let source = source.map(<[u8]>::to_vec).or_else(|| crate::unity::solid_png([0.; 4], 8, 8)).unwrap_or_default();
    leave_part(drawn, Thin { picture: Picture::Tinted { source, decoded: Default::default() }, tint, texture, color, edited: false, by, cover });
}
/// The eye white `drawn` from `source` (`bake_eye_white_create_rt`).
pub(crate) fn leave_white(drawn: &[u8], source: &[u8], name: &str, linear: bool, flip: bool) {
    if keeping() && Tint::of(name) == Some(Tint::White) { leave_part(drawn, Thin::white(source.to_vec(), linear, flip)); }
}
/// The iris `drawn` from `source` (`bake_iris_with_space`), with KSOX's overlays under and over it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn leave_iris(drawn: &[u8], source: &[u8], name: &str, gradient: Option<&[u8]>, highlights: [Option<&[u8]>; 2], linear: bool, under: Option<&[u8]>, over: Option<&[u8]>) {
    let Some(tint) = Tint::of(name).filter(|t| keeping() && matches!(t, Tint::Iris(_))) else { return };
    let own = |b: Option<&[u8]>| b.map(|b| Arc::new(b.to_vec()));
    leave_part(drawn, Thin { picture: Picture::Iris(Box::new(IrisPicture { source: Arc::new(source.to_vec()), gradient: own(gradient), highlights: highlights.map(own),
        linear, under: own(under), over: own(over), limit: crate::clothes_texture::ksox_size_limit_mult_active(), laid: Default::default(), made: Default::default() })), tint, texture: true, color: false, edited: false, by: None, cover: None });
}
/// Which of an iris material's two highlight colours are the card's (`source_eye_draw`), by card and part.
static LEFT_HIGHLIGHTS: Mutex<VecDeque<((u64, String), [bool; 2])>> = Mutex::new(VecDeque::new());
pub(crate) fn leave_highlights(card: &CardInfo, name: &str, mine: [bool; 2]) {
    if !keeping() { return; }
    let key = (card.source_digest, name.to_ascii_lowercase());
    let mut all = LEFT_HIGHLIGHTS.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|(k, _)| *k != key);
    while all.len() >= KEPT_OPENS * 4 { all.pop_front(); }
    all.push_back((key, mine));
}
fn leave_part(drawn: &[u8], thin: Thin) {
    let (picture, tint) = (picture(drawn), thin.tint);
    let mut all = LEFT_THIN.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|(p, t)| *p != picture || t.tint != tint);
    // A head can draw an eye part several times over (Material Editor's copies: C050 has fifteen such parts).
    while all.len() >= KEPT_OPENS * 40 { all.pop_front(); }
    all.push_back((picture, Arc::new(thin)));
}
#[derive(Clone)]
struct Part { index: usize, name: String, material: String, texture: bool, tint: Option<Tint>, thin: Option<Arc<Thin>>, flows: [bool; 5],
    /// An iris the look moves (`IrisRuntime`), and one whose material draws the highlights (`EyeDraw`).
    looks: bool, highlights: bool,
    /// Its texture waits to be drawn again (`take_moved`).
    moved: Arc<AtomicBool>,
    /// What draws it (`drawn_as`), its material as opened; and, once Material Editor's texture was taken off it, the sampling
    /// of its texture and the values of its material that are others without it (`LiveFace::uncover`).
    drawn: (i32, String), alpha: Option<Arc<Alpha>>, verdict: [bool; 2], own: Option<crate::unity::MeshMaterial>, main: Sampling, sampling: Option<Sampling>, fixed: Vec<(String, [f32; 4], bool)> }
impl Part {
    /// What `key` moves of this part, in the bits of `LiveFace::set`; Err: only an open can say what it becomes.
    fn moved(&self, key: &str) -> Result<i32, ()> {
        let Some(change) = self.tint.and_then(|t| t.change(key)) else { return Ok(0) };
        let texture = |yes: bool| if yes { self.moved.store(true, Ordering::Relaxed); 4 } else { 0 };
        if change == Change::Place { return if self.looks { Ok(8) } else { Err(()) }; }
        // A part this open left nothing about (its picture came another way) needs the open to say what it becomes.
        let thin = self.thin.as_ref().ok_or(())?;
        Ok(match change {
            Change::Tinted => texture(thin.texture) | if self.flows[0] { 2 } else { 0 },
            // Not where Material Editor's picture stands over it: the card opened again draws that one too (C050's eye whites).
            Change::Texture => texture(thin.texture),
            Change::Highlight(at) => texture(thin.baked_highlight(at)) | if self.highlights && self.flows[at] { 2 } else { 0 },
            Change::HighlightPlace(at, axis) => texture(axis == 1 && thin.baked_highlight(at)) | if self.highlights { 8 } else { 0 },
            Change::Place => 0,
        })
    }
    /// The material values this part has from the card: name, value, whether a colour, whether a slider reaches it here.
    fn values(&self, values: &Values) -> Vec<(std::borrow::Cow<'static, str>, [f32; 4], bool, bool)> {
        let mut fixed: Vec<_> = self.fixed.iter().map(|(name, value, colour)| (name.clone().into(), *value, *colour, true)).collect();
        match self.tint {
            Some(Tint::Iris(_)) => fixed.extend([("_overcolor1".into(), values.highlights[0], true, self.flows[0]), ("_overcolor2".into(), values.highlights[1], true, self.flows[1])]),
            Some(Tint::White | Tint::Nose) => return fixed,
            Some(tint) => fixed.push(("_Color".into(), tint.color(values), true, self.flows[0])),
            None => fixed.extend(values.material().into_iter().zip(self.flows).map(|((name, value, colour), flows)| (name.into(), value, colour, flows))),
        }
        fixed
    }
}
/// One shown character's face, as the sliders have it.
pub struct LiveFace { values: Mutex<Values>, opened: Values, recipe: RwLock<Option<Arc<Recipe>>>, parts: RwLock<Vec<Arc<Part>>>, outfit_makeup: bool, limit: u32,
    picked: Mutex<Picked>, pub from: From, edited: RwLock<Vec<(String, String)>>, placed: Vec<(String, String)>,
    /// Her head without Material Editor's textures (`bare`), and the textures of materials that are others than the open gave.
    bare: Mutex<Option<Arc<Vec<BarePart>>>>, slots: Mutex<Vec<Slot>>,
    /// The materials of her head's other parts.
    unseen: Vec<String> }
/// `Shader Forge/main_alpha` (the nose line): how opaque the picture is where the mesh samples it says which material draws the
/// part (`native_alpha_verdict`: wholly opaque, or opaque in places); `Part::verdict` is that of the picture it has now.
struct Alpha { mesh: crate::unity::ExtractedMesh }
impl Alpha {
    fn opened(part: &crate::session::SessionPart) -> [bool; 2] {
        ["_OKNativeAlphaOpaque", "_OKNativeAlphaDepth"].map(|key| part.source_material.as_ref().and_then(|m| m.float(key)) == Some(1.))
    }
    fn of(part: &crate::session::SessionPart) -> Option<Arc<Alpha>> {
        let mat = part.source_material.as_ref().filter(|m| m.shader.eq_ignore_ascii_case("Shader Forge/main_alpha"))?;
        Some(Arc::new(Alpha { mesh: crate::unity::ExtractedMesh { name: part.name.clone(), mat: Some(mat.clone()),
            uvs: part.uvs.clone(), indices: part.indices.clone(), alpha_mask_png: part.shader_textures.get("_AlphaMask").cloned(), ..Default::default() } }))
    }
    /// Worked out once a picture (`png_transform_cache`); none at all: neither.
    fn verdict(&self, thin: Option<&Thin>, cover: Option<&Cover>) -> [bool; 2] {
        let Some(source) = thin.and_then(Thin::source).filter(|s| !s.is_empty()) else { return [false; 2] };
        if let Some(cover) = cover {
            return thin.and_then(Thin::size).and_then(|size| cover.draw(size)).and_then(|drawn| crate::session::native_alpha_answer(&self.mesh, Some(&drawn))).unwrap_or([false; 2]);
        }
        let mesh = crate::unity::ExtractedMesh { texture_png: Some(source.to_vec()), ..self.mesh.clone() };
        crate::session::native_alpha_verdict(&mesh).map_or([false; 2], |v| [v[0] == 1, v[1] == 1])
    }
}
/// A texture parameter of these parts (places in `LiveFace::parts`) as it is now; None: the program's own default.
struct Slot { parts: Vec<usize>, name: &'static str, over: Option<Arc<Over>>, moved: bool }
/// A part of `LiveFace::parts` as it is without Material Editor's textures.
struct BarePart { part: Part, recipe: Option<Arc<Recipe>>, slots: Vec<(&'static str, Option<Arc<Over>>)>,
    /// It draws no picture of its own.
    empty: bool, gone: bool }
/// The kinds picked since the open.
#[derive(Clone, Default)]
struct Picked { layers: Layers, thin: std::collections::BTreeMap<usize, Arc<Thin>>, overlays: Option<Arc<Overlays>>, eyes: [Eye; 2],
    /// The lines' overlays (`What::Overlays`); None: as opened.
    covers: [Option<Option<Arc<Cover>>>; 2] }
impl Picked {
    /// What stands in the place of this part's own picture.
    fn cover(&self, part: &Part) -> Option<Arc<Cover>> {
        let thin = part.thin.as_ref().filter(|t| !t.edited)?;
        self.covers[Cover::place(part)?].clone().unwrap_or_else(|| thin.cover.clone())
    }
    /// `part` with the sampling its texture has under that; the open's own says nothing (`main`).
    fn sampled(&self, part: Part) -> Part {
        let Some(Some(cover)) = Cover::place(&part).map(|at| self.covers[at].clone()) else { return part };
        let sampling = match (cover, part.thin.as_ref().and_then(|t| t.cover.as_ref())) {
            (Some(_), _) => Cover::SAMPLING,
            (None, None) => part.main,
            (None, Some(opened)) => {
                let wrap = part.own.as_ref().and_then(|m| m.tex_wraps.get("_MainTex").copied()).unwrap_or(0);
                (opened.plain, opened.plain.unwrap_or([1, wrap, wrap, 1, 0]))
            }
        };
        Part { sampling: Some(sampling), ..part }
    }
}
/// What is another of one eye since the open.
#[derive(Clone, Default)]
struct Eye { source: Option<(Arc<Vec<u8>>, bool)>, gradient: Option<Layer>, overlays: Option<[Layer; 2]>, laid: Arc<std::sync::OnceLock<Option<image::RgbaImage>>> }

fn is_face(part: &crate::session::SessionPart) -> bool {
    let name = part.name.to_ascii_lowercase();
    part.role == "head" && (name == "cf_o_face" || name.starts_with("cf_o_face_material_layer_"))
}
/// How a texture is sampled: what the session says of it (`runtime_textures`), and what the renderer makes of that.
type Sampling = (Option<[i32; 5]>, [i32; 5]);
/// As KKRuntimeMaterial.cpp binds it: the replaced texture's settings, or the material's own wrapping.
fn sampling_of(part: &crate::session::SessionPart, name: &str, linear: bool) -> Sampling {
    let said = part.runtime_textures.get(name).copied();
    let wrap = part.source_material.as_ref().and_then(|m| m.tex_wraps.get(name).copied()).unwrap_or(0);
    (said, said.unwrap_or([1, wrap, wrap, i32::from(!linear), 0]))
}
fn material_of(part: &crate::session::SessionPart) -> String { part.source_material.as_ref().map(|m| crate::card::me_mat_key(&m.name).to_ascii_lowercase()).unwrap_or_default() }
fn drawn_as(part: &crate::session::SessionPart) -> (i32, String) { (part.shader_kind as i32, part.blend.clone()) }
/// The open's end: the session takes the composite its face came from.
pub(crate) fn attach(session: &mut OkSession) {
    session.live_face = None;
    if !keeping() { return; }
    let faces: Vec<_> = session.parts.iter().enumerate().filter(|(_, p)| is_face(p)).collect();
    let Some(left) = faces.iter().find_map(|(_, part)| {
        let mine = picture(part.png.as_deref()?);
        LEFT.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|l| l.picture == mine).cloned()
    }) else {
        if !faces.is_empty() { crate::ok_log!("ok-extract: LIVEFACE none: the face's texture is not one this open composited"); }
        return;
    };
    let parts = faces.iter().map(|(index, part)| {
        let mat = part.source_material.as_ref();
        // A value the card's own did not reach (Material Editor's stands over it, or the shader is no skin) does not
        // move with the slider: what the open delivered is the evidence, not a second reading of the override rules.
        let flows = left.values.material().map(|(name, value, colour)| if colour { mat.and_then(|m| m.color(name)) == Some(value) }
            else { mat.and_then(|m| m.float(name)) == Some(value[0]) });
        Part { material: material_of(part), drawn: drawn_as(part), verdict: Alpha::opened(part), alpha: Alpha::of(part), own: part.source_material.clone(), main: sampling_of(part, "_MainTex", false), sampling: None, fixed: Vec::new(),
            index: *index, name: part.name.to_ascii_lowercase(), texture: part.png.as_deref().map(picture) == Some(left.picture), tint: None, thin: None, flows, looks: false, highlights: false, moved: Default::default() }
    }).chain(session.parts.iter().enumerate().filter(|(_, p)| p.role == "head").filter_map(|(index, part)| {
        let tint = Tint::of(&part.name)?;
        let thin = part.png.as_deref().map(picture).and_then(|mine| LEFT_THIN.lock().unwrap_or_else(|e| e.into_inner()).iter()
            .find(|(p, t)| *p == mine && t.tint == tint).map(|(_, t)| t.clone()));
        // The eye line's shadow mostly has no texture at all: its colour is the material's, and only that.
        let thin = thin.or_else(|| {
            let color = tint.color(&left.values);
            (part.png.is_none() && !matches!(tint, Tint::White | Tint::Nose | Tint::Iris(_)) && color != [1.; 4] && part.source_material.as_ref().and_then(|m| m.color("_Color")) == Some(color))
                .then(|| Arc::new(Thin { picture: Picture::Tinted { source: Vec::new(), decoded: Default::default() }, tint, texture: false, color: true, edited: false, by: None, cover: None }))
        });
        let flows = thin.as_ref().is_some_and(|t| t.color) && part.source_material.as_ref().and_then(|m| m.color("_Color")) == Some(tint.color(&left.values));
        let mut flows = [flows; 5];
        if let (Tint::Iris(_), Some(eye)) = (tint, &part.eye_draw) {
            let key = (left.digest, part.name.to_ascii_lowercase());
            let mine = LEFT_HIGHLIGHTS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key).map_or([false; 2], |(_, m)| *m);
            for at in 0..2 { flows[at] = mine[at] && eye.colors[at] == left.values.highlights[at]; }
            if !(flows[0] && flows[1]) { crate::ok_log!("ok-extract: LIVEFACE highlights of {} are not all the card's: {mine:?} drawn={:?} card={:?}", part.name, eye.colors, left.values.highlights); }
        }
        Some(Part { material: material_of(part), drawn: drawn_as(part), verdict: Alpha::opened(part), alpha: Alpha::of(part), own: part.source_material.clone(), main: sampling_of(part, "_MainTex", false), sampling: None, fixed: Vec::new(), index, name: part.name.to_ascii_lowercase(), texture: false, tint: Some(tint), thin, flows, looks: part.iris_runtime.is_some(), highlights: part.eye_draw.is_some(), moved: Default::default() })
    })).collect::<Vec<_>>();
    let unseen = session.parts.iter().enumerate().filter(|(i, p)| p.role == "head" && !parts.iter().any(|own| own.index == *i)).map(|(_, p)| material_of(p)).collect();
    if !left.placed.is_empty() { crate::ok_log!("ok-extract: LIVEFACE placed by Material Editor: {:?}", left.placed); }
    // Which part's own texture is known (its number), and which could not be: the sliders of those open the card again.
    crate::ok_log!("ok-extract: LIVEFACE {} {}", if crate::looks::only() { "looks" } else { "parts" }, parts.iter().map(|p| format!("{}:{}{}", p.index, session.parts[p.index].name.trim_start_matches("cf_O"),
        if p.texture { "=face" } else { match &p.thin { None => "=unknown", Some(t) if t.texture => "=own", _ => "=colour" } })).collect::<Vec<_>>().join(" "));
    crate::ok_log!("ok-extract: LIVEFACE kept parts={} texture={} flows={:?} outfit_makeup={}", parts.len(),
        if left.recipe.is_some() { "composited" } else { "material editor" }, parts.first().map(|p| p.flows), left.outfit_makeup);
    session.live_face = Some(Arc::new(LiveFace { values: Mutex::new(left.values.clone()), opened: left.values, recipe: RwLock::new(left.recipe),
        parts: RwLock::new(parts.into_iter().map(Arc::new).collect()), outfit_makeup: left.outfit_makeup, limit: left.limit, picked: Default::default(), from: left.from,
        edited: RwLock::new(left.edited), placed: left.placed, bare: Default::default(), slots: Default::default(), unseen }));
}

/// Whether picking `target` takes Material Editor's texture `property` off `material`: the rows of `appearance.rs`
/// `clear_material_conflicts_value`, which writes the card.
fn clears(target: &str, material: &str, property: &str) -> bool {
    let low = material.contains("down") || material.contains("_low");
    match target {
        "eyebrow" => (material.contains("mayuge") || material.contains("eyebrow")) && matches!(property, "maintex" | "overtex" | "overtex2"),
        "eyeline_up" => material.contains("eyeline") && !low && matches!(property, "maintex" | "overtex" | "overtex2"),
        "eyeline_down" => material.contains("eyeline") && low && matches!(property, "maintex" | "overtex" | "overtex2"),
        "eye_white" => (material.contains("sirome") || material.contains("white")) && matches!(property, "maintex" | "overtex" | "overtex2"),
        "pupil0" | "pupil1" | "gradation0" | "gradation1" => (material.contains("hitomi") || material.contains("pupil")) && matches!(property, "maintex" | "gradmask" | "gradationmask"),
        "eye_hi_up" => (material.contains("hitomi") || material.contains("pupil")) && matches!(property, "overtex" | "overtex1" | "eyehighlight" | "eyehiuptex"),
        "eye_hi_down" => (material.contains("hitomi") || material.contains("pupil")) && matches!(property, "overtex2" | "eyehighlight2" | "eyehidowntex"),
        "face_detail" => material.contains("face") && matches!(property, "maintex" | "detailmask" | "normalmask"),
        "nose" => (material.contains("nose") || material.contains("face")) && matches!(property, "maintex" | "detailmask" | "normalmap"),
        _ => (material.contains("face") || target == "mole" && material.contains("mole")) && matches!(property, "maintex" | "overtex" | "overtex2"),
    }
}
/// The kinds whose picking can show what Material Editor's textures cover.
const COVERED: [&str; 12] = ["face_detail", "eyebrow", "eyeline_up", "eyeline_down", "eye_white", "pupil0", "pupil1", "gradation0", "gradation1", "nose", "cheek", "mole"];
/// The textures besides the main one that `clears` can uncover, and whether they are sampled as numbers.
const UNDER: [(&str, &str, bool); 4] = [("normalmask", "_NormalMask", true), ("overtex2", "_overtex2", false), ("detailmask", "_DetailMask", true), ("normalmap", "_NormalMap", true)];
fn slot_png<'a>(part: &'a crate::session::SessionPart, name: &str) -> Option<&'a Vec<u8>> {
    match name { "_DetailMask" => part.detail_mask.as_ref(), "_NormalMap" => part.normal_map.as_ref(), "_NormalMask" => part.normal_mask.as_ref(), _ => part.shader_textures.get(name) }
}

impl LiveFace {
    fn parts(&self) -> Vec<Arc<Part>> { self.parts.read().unwrap_or_else(|e| e.into_inner()).clone() }
    fn part(&self, at: usize) -> Option<Arc<Part>> { self.parts.read().unwrap_or_else(|e| e.into_inner()).get(at).cloned() }
    fn put_part(&self, at: usize, part: Part) { self.parts.write().unwrap_or_else(|e| e.into_inner())[at] = Arc::new(part); }
    fn recipe(&self) -> Option<Arc<Recipe>> { self.recipe.read().unwrap_or_else(|e| e.into_inner()).clone() }
    /// Bit 0: the face's texture is to be drawn again, bit 1: the materials' values moved, bit 2: textures of single parts (`take_moved` says which),
    /// bit 3: the irises' or highlights' places (`place_eyes`), bit 4: a part asks for another material (`ok_live_face_alpha`), 0: this card shows no difference
    /// (opened again it would look the same). None: not a value this can show.
    pub fn set(&self, key: &str, value: f32) -> Option<i32> {
        if !value.is_finite() { return None; }
        let (parts, recipe) = (self.parts(), self.recipe());
        let mut values = self.values.lock().unwrap_or_else(|e| e.into_inner());
        let (field, moves) = values.field(key)?;
        if key.starts_with("body.") && recipe.as_ref().is_some_and(|r| r.skin_in_source) { return None; }
        let own = parts.iter().try_fold(0, |bits, p| Some(bits | p.moved(key).ok()?))?;
        // Eyes this open knows nothing of (a head without them, or with parts named otherwise).
        if moves == Moves::Parts && !parts.iter().any(|p| p.tint.is_some_and(|t| t.change(key).is_some())) { return None; }
        *field = value;
        // The outfit wears a makeup of its own: the base makeup is written to the card and not seen in these clothes.
        if self.outfit_makeup && key.starts_with("face.baseMakeup.") {
            let (now, opened) = (&mut *values, &self.opened);
            (now.paint_colors, now.paint_layouts, now.cheek, now.lip, now.eyeshadow) =
                (opened.paint_colors, opened.paint_layouts, opened.cheek, opened.lip, opened.eyeshadow);
            return Some(0);
        }
        Some(own | match moves { Moves::Texture => i32::from(recipe.is_some()), Moves::Material => 2, Moves::Parts => 0 })
    }
    /// Whether part `at`'s own texture is to be drawn again since this was last asked.
    fn take_moved(&self, at: usize) -> bool { self.part(at).is_some_and(|p| p.moved.swap(false, Ordering::Relaxed)) }
    /// The irises' place and size and the highlights' places, into the session: its next look draws them (the look itself
    /// stays where it is).
    pub fn place_eyes(&self, session: &mut OkSession) {
        let values = self.values.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for at in self.parts().iter().filter(|p| matches!(p.tint, Some(Tint::Iris(_)))) {
            let Some(part) = session.parts.get_mut(at.index) else { continue };
            if let Some(eye) = part.eye_draw.as_mut() { eye.offsets = crate::eye_gaze::highlight_offsets(values.highlight_places); }
            if let Some(iris) = part.iris_runtime.as_mut() {
                iris.place(values.pupil_place);
                // A dance's small pupils scale the card's size, which this now is.
                for (index, size) in &mut session.face_runtime.iris_base_settings { if *index == at.index { *size = [iris.settings[12], iris.settings[13]]; } }
            }
        }
    }
    fn covered(&self) -> Vec<(String, String)> { self.edited.read().unwrap_or_else(|e| e.into_inner()).clone() }
    /// What the first drawing with this kind would work out, done on the thread that read it: its pictures decoded, and which
    /// material each asks for (`Alpha`).
    fn weigh(&self, kind: &Kind) {
        let What::Thin(pictures) = &kind.what else { return };
        for (at, picture) in pictures.iter().enumerate() {
            for part in self.parts() {
                if let (Some(alpha), Some(_)) = (&part.alpha, part.tint.filter(|t| t.shows(&kind.target, part.name.contains("low")) == Some(at))) { alpha.verdict(picture.as_deref(), None); }
            }
            if let Some(picture) = picture { picture.warm(); }
        }
    }
    /// Whether picking `target` shows what a texture of Material Editor's covers, and that is not known yet (`read_bare`).
    /// The highlights' own pictures are the covered ones, so theirs is always known.
    pub fn needs_bare(&self, target: &str) -> bool {
        !target.starts_with("eye_hi") && self.bare.lock().unwrap_or_else(|e| e.into_inner()).is_none() && self.covered().iter().any(|(m, p)| clears(target, m, p))
    }
    /// Her head as the card has it without those textures: the card opened once more for its looks, in the background, after
    /// she is shown. What was picked or moved since her open is not asked of it: that lies in here, over whatever is under it.
    pub fn read_bare(&self, root: &std::path::Path, cache: &std::path::Path, card: &std::path::Path, outfit: i32) -> Result<(), String> {
        // First of all: the next save takes this card away.
        let bytes = std::fs::read(card).map_err(|e| e.to_string())?;
        static ONE: Mutex<u32> = Mutex::new(0);
        let mut one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        if !COVERED.iter().any(|t| self.needs_bare(t)) { return Ok(()); }
        *one += 1;
        let bytes = crate::appearance::without_face_textures(&bytes, outfit.max(0) as usize, &COVERED)?;
        std::fs::create_dir_all(cache).map_err(|e| e.to_string())?;
        let bare = cache.join(format!("bare-{}-{one}.png", std::process::id()));
        std::fs::write(&bare, bytes).map_err(|e| e.to_string())?;
        let session = {
            let _looks = crate::looks::Scope::begin(false);
            let text = |p: &std::path::Path| std::ffi::CString::new(p.to_string_lossy().as_ref()).map_err(|e| e.to_string());
            let (mut out, mut err) = (std::ptr::null_mut(), vec![0; 1024]);
            let state = unsafe { crate::ffi::session_open(text(root)?.as_ptr(), text(&bare)?.as_ptr(), outfit, &mut out, err.as_mut_ptr(), err.len() as i32) };
            let _ = std::fs::remove_file(&bare);
            if state != 0 || out.is_null() { return Err(unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy().into_owned()); }
            unsafe { Box::from_raw(out) }
        };
        let live = session.live_face.as_ref().ok_or("her face without them is not one this composited")?;
        let mut left: Vec<Option<Arc<Part>>> = live.parts().into_iter().map(Some).collect();
        let parts = self.parts().iter().map(|part| {
            // A part there is only because of the texture (the shadow of an eye line whose mod her folder has not): what takes
            // that one off is hers to see through an open, and the rest of her face is not kept from showing for it.
            let Some(mine) = left.iter_mut().find(|p| p.as_ref().is_some_and(|p| p.name == part.name && p.material == part.material)).and_then(Option::take)
                else { return Ok(BarePart { recipe: None, slots: Vec::new(), part: (**part).clone(), empty: false, gone: true }) };
            let shown = &session.parts[mine.index];
            let slots = UNDER.iter().map(|&(_, name, linear)| (name, slot_png(shown, name)
                .map(|png| Arc::new(Over { png: png.clone(), settings: sampling_of(shown, name, linear).1, said: shown.runtime_textures.get(name).copied() })))).collect();
            Ok(BarePart { recipe: live.recipe().filter(|_| mine.texture), slots, part: Part { index: part.index, ..(*mine).clone() }, empty: shown.png.is_none(), gone: false })
        }).collect::<Result<Vec<_>, String>>()?;
        *self.bare.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(parts));
        Ok(())
    }
    /// Takes off what picking `target` takes off the card. As `set` answers, and bit 7: a slot; None: what is under it is not known.
    fn uncover(&self, target: &str) -> Option<i32> {
        // Where a texture is sampled is no value the shown materials take (`main_tex_st`): her looks, once, and then the row is gone.
        if self.placed.iter().any(|(m, p)| clears(target, m, p)) { return None; }
        let gone: Vec<_> = self.covered().into_iter().filter(|(m, p)| clears(target, m, p)).collect();
        if gone.is_empty() { return Some(0); }
        let mut bits = 0;
        if !target.starts_with("eye_hi") {
            let bare = self.bare.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
            if gone.iter().any(|(m, _)| self.unseen.contains(m)) { return None; }
            let parts = self.parts();
            let of = |part: &Part| gone.iter().filter(|(m, _)| *m == part.material).map(|(_, p)| p.as_str()).collect::<Vec<_>>();
            if parts.iter().zip(bare.iter()).any(|(part, bare)| !of(part).is_empty() && (bare.gone || part.drawn != bare.part.drawn)) { return None; }
            for (at, (part, bare)) in parts.iter().zip(bare.iter()).enumerate() {
                let off = of(part);
                for (_, name, _) in UNDER.iter().filter(|(property, ..)| off.contains(property)) {
                    self.put_slot(vec![at], name, bare.slots.iter().find(|(n, _)| n == name).and_then(|(_, over)| over.clone()));
                    bits |= 128;
                }
                if !off.contains(&"maintex") { continue; }
                if part.verdict != bare.part.verdict { bits |= 16; }
                let mut now = bare.part.clone();
                if now.tint.is_some() && now.thin.is_none() && !bare.empty { return None; }
                now.moved = part.moved.clone();
                now.sampling = Some(now.main);
                // Material Editor's own values stay on; what the texture's own way of drawing set otherwise is as without it.
                if let (Some(was), Some(is)) = (&part.own, &now.own) {
                    now.fixed = is.colors.iter().filter(|(k, v)| was.colors.get(*k) != Some(v)).map(|(k, v)| (k.clone(), *v, true))
                        .chain(is.floats.iter().filter(|(k, v)| was.floats.get(*k) != Some(v)).map(|(k, v)| (k.clone(), [*v, 0., 0., 0.], false)))
                        .filter(|(k, ..)| k.len() < 32 && !k.starts_with("_OKNative") && !(now.tint.is_some() && k == "_Color" && now.flows[0])).collect();
                }
                bits |= 2;
                if now.tint.is_none() {
                    if let Some(recipe) = &bare.recipe { *self.recipe.write().unwrap_or_else(|e| e.into_inner()) = Some(recipe.clone()); bits |= 1; }
                    else { return None; }
                } else if bare.empty { self.put_slot(vec![at], "_MainTex", None); bits |= 128; }
                else { now.moved.store(true, Ordering::Relaxed); bits |= 4; }
                let now = self.picked.lock().unwrap_or_else(|e| e.into_inner()).sampled(now);
                self.put_part(at, now);
            }
        }
        self.edited.write().unwrap_or_else(|e| e.into_inner()).retain(|e| !gone.contains(e));
        Some(bits)
    }
    fn put_slot(&self, parts: Vec<usize>, name: &'static str, over: Option<Arc<Over>>) {
        let mut slots = self.slots.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(slot) = slots.iter_mut().find(|s| s.name == name && s.parts == parts) { (slot.over, slot.moved) = (over, true); return; }
        for slot in slots.iter_mut().filter(|s| s.name == name) { slot.parts.retain(|p| !parts.contains(p)); }
        slots.push(Slot { parts, name, over, moved: true });
    }
    /// The number a live key stands at.
    pub fn value(&self, key: &str) -> Option<f32> { self.values.lock().unwrap_or_else(|e| e.into_inner()).field(key).map(|(v, _)| *v) }
    /// The irises of `side` from what the open made them of and what was picked for that eye since. None: this open left nothing about one.
    fn recompose(&self, picked: &mut Picked, side: usize) -> Option<i32> {
        let (eye, mut made, mut bits) = (picked.eyes[side].clone(), Vec::<(*const Thin, Arc<Thin>)>::new(), 0);
        for (at, part) in self.parts().iter().enumerate().filter(|(_, p)| p.tint == Some(Tint::Iris(side))) {
            let thin = part.thin.as_ref()?;
            if thin.edited { continue; }	// Material Editor's picture stays over it
            let iris = thin.iris()?;
            let own = made.iter().find(|(of, _)| *of == Arc::as_ptr(thin)).map(|(_, t)| t.clone()).unwrap_or_else(|| {
                let mut iris = IrisPicture { made: Default::default(), ..iris.clone() };
                if let Some((source, linear)) = &eye.source { (iris.source, iris.linear) = (source.clone(), *linear); }
                if let Some(gradient) = &eye.gradient { iris.gradient = gradient.clone(); }
                if let Some([under, over]) = &eye.overlays { 
                    if iris.over != *over { iris.laid = eye.laid.clone(); }
                    (iris.under, iris.over) = (under.clone(), over.clone());
                }
                let own = Arc::new(Thin { picture: Picture::Iris(Box::new(iris)), tint: thin.tint, texture: true, color: false, edited: false, by: None, cover: None });
                made.push((Arc::as_ptr(thin), own.clone()));
                own
            });
            picked.thin.insert(at, own);
            part.moved.store(true, Ordering::Relaxed);
            bits |= 4;
        }
        Some(bits)
    }
    /// What eye `side` is made of now: the picture and its colour space, the gradient.
    fn eye_of(&self, picked: &Picked, side: usize) -> Option<(Arc<Vec<u8>>, bool, Layer)> {
        let parts = self.parts();
        let iris = parts.iter().filter(|p| p.tint == Some(Tint::Iris(side))).find_map(|p| p.thin.as_ref()?.iris().cloned())?;
        let eye = &picked.eyes[side];
        let (source, linear) = eye.source.clone().unwrap_or_else(|| (iris.source.clone(), iris.linear));
        Some((source, linear, eye.gradient.clone().unwrap_or_else(|| iris.gradient.clone())))
    }
    /// One eye's pupil copied to the other (`ops.rs` `eye_copy`): its picture, gradient and colours.
    pub fn copy_eye(&self, from: usize) -> Option<i32> {
        if from > 1 { return None; }
        let mut picked = self.picked.lock().unwrap_or_else(|e| e.into_inner());
        let (source, linear, gradient) = self.eye_of(&picked, from)?;
        picked.eyes[1 - from].source = Some((source, linear));
        picked.eyes[1 - from].gradient = Some(gradient);
        let mut values = self.values.lock().unwrap_or_else(|e| e.into_inner());
        values.pupils[1 - from] = values.pupils[from].clone();
        drop(values);
        self.recompose(&mut picked, 1 - from)
    }
    /// Another kind picked. As `set` answers, and bit 7: textures of the materials (`slots`). None: opened again is the only way to see it.
    pub fn pick(&self, kind: &Kind) -> Option<i32> {
        if let What::Place(values) = &kind.what {
            let prefix = match kind.target.as_str() { "mole_layout" => "face.moleLayout".to_string(),
                other => format!("face.baseMakeup.paintLayout.{}", other.strip_prefix("facepaint_layout")?) };
            return values.iter().enumerate().try_fold(0, |all, (axis, v)| Some(all | self.set(&format!("{prefix}.{axis}"), *v)?));
        }
        let mut bits = if matches!(kind.what, What::Overlays(..)) { 0 } else { self.uncover(&kind.target)? };
        let parts = self.parts();
        let with = |which: &dyn Fn(&Part) -> bool| parts.iter().enumerate().filter(|(_, p)| which(p)).map(|(at, _)| at).collect::<Vec<_>>();
        let mut picked = self.picked.lock().unwrap_or_else(|e| e.into_inner());
        match &kind.what {
            What::Layer(at, layer) => { self.recipe()?; picked.layers[*at] = Some(layer.clone()); bits |= 1; }
            What::Over(at, over) => {
                // Material Editor's own texture stays over whatever the card picks.
                let name = OVER[*at].trim_start_matches('_');
                if self.covered().iter().any(|(material, property)| material.contains("face") && property == name) { return Some(bits); }
                self.put_slot(with(&|p| p.tint.is_none()), OVER[*at], over.clone());
                bits |= 128;
            }
            What::Detail([line, normal]) => {
                let covered = self.covered();
                for at in with(&|p| p.tint.is_none()) {
                    let part = &parts[at];
                    let wrap = |name: &str| part.own.as_ref().and_then(|m| m.tex_wraps.get(name).copied()).unwrap_or(0);
                    // Material Editor's own line mask stays over whatever the card picks.
                    if !covered.iter().any(|(m, p)| *m == part.material && p == "linemask") {
                        let wrap = wrap("_LineMask");
                        self.put_slot(vec![at], "_LineMask", line.as_ref().map(|png| Arc::new(Over { png: png.to_vec(), settings: [1, wrap, wrap, 0, 0], said: None })));
                    }
                    self.put_slot(vec![at], "_NormalMapDetail", normal.as_ref().map(|values| {
                        let (png, said) = crate::head_body::face_detail_normal(part.own.as_ref(), values.to_vec());
                        let wrap = wrap("_NormalMapDetail");
                        Arc::new(Over { png, settings: said.unwrap_or([1, wrap, wrap, 0, 0]), said })
                    }));
                }
                bits |= 128;
            }
            What::Highlight(at, over) => {
                let irises = with(&|p| matches!(p.tint, Some(Tint::Iris(_))));
                // An iris of an unknown program has them drawn into its own picture.
                if irises.is_empty() || irises.iter().any(|i| !parts[*i].highlights) { return None; }
                self.put_slot(irises, HIGHLIGHT[*at], over.clone());
                bits |= 128;
            }
            What::Pupil(side, source, linear) => {
                picked.eyes[*side].source = Some((source.clone(), *linear));
                for side in 0..2 { bits |= self.recompose(&mut picked, side)?; }
            }
            What::Gradient(side, gradient) => {
                picked.eyes[*side].gradient = Some(gradient.clone());
                for side in 0..2 { bits |= self.recompose(&mut picked, side)?; }
            }
            What::Thin(pictures) => {
                let mut any = false;
                for (at, part) in parts.iter().enumerate() {
                    let Some((tint, picture)) = part.tint.and_then(|t| Some((t, t.shows(&kind.target, part.name.contains("low"))?))) else { continue };
                    let picture = pictures.get(picture)?;
                    any = true;
                    let had = part.thin.as_ref().map(|t| t.source().is_none_or(|s| !s.is_empty()));
                    if part.thin.as_ref().is_some_and(|t| t.edited) || had.is_none() && picture.is_some() { return None; }
                    match picture {
                        Some(picture) => {
                            if had == Some(false) {
                                // A part that had no picture takes one: tinted with the card's colour, unless that is not the card's.
                                if !part.flows[0] { return None; }
                                let mut now = (**part).clone();
                                now.sampling = Some(now.main);
                                now.thin = Some(Arc::new(Thin { picture: Picture::Tinted { source: vec![0], decoded: Default::default() }, tint, texture: true, color: true, edited: false, by: None, cover: None }));
                                self.put_part(at, now);
                                for slot in self.slots.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().filter(|s| s.name == "_MainTex") { slot.parts.retain(|p| *p != at); }
                            }
                            picked.thin.insert(at, picture.clone());
                            part.moved.store(true, Ordering::Relaxed);
                            bits |= 4;
                        }
                        None if had == Some(true) => {
                            let mut now = (**part).clone();
                            now.thin = Some(Arc::new(Thin { picture: Picture::Tinted { source: Vec::new(), decoded: Default::default() }, tint, texture: false, color: part.flows[0], edited: false, by: None, cover: None }));
                            now.moved.store(false, Ordering::Relaxed);
                            self.put_part(at, now);
                            picked.thin.remove(&at);
                            self.put_slot(vec![at], "_MainTex", None);
                            bits |= 128;
                        }
                        None => {}
                    }
                    if let (Some(alpha), Some(part)) = (&part.alpha, self.part(at)) {
                        let verdict = alpha.verdict(picture.as_deref(), picked.cover(&part).as_deref());
                        if verdict != part.verdict { self.put_part(at, Part { verdict, ..(*part).clone() }); bits |= 16; }
                    }
                }
                if !any { return None; }
            }
            What::Place(_) => return None,
            What::Overlays(png, eyes, lines) => {
                let marks = png.each_ref().map(|p| mark(p.as_deref()));
                let laid = Arc::new(Overlays { png: png.clone(), main: Default::default(), over: Default::default(), samples: Default::default() });
                match self.recipe() {
                    None => picked.overlays = Some(laid),	// Material Editor's picture is drawn over the whole of it
                    Some(recipe) if marks == picked.overlays.as_ref().map_or(recipe.marks, |o| o.png.each_ref().map(|p| mark(p.as_deref()))) => {}
                    Some(recipe) => {
                        if recipe.bare.is_none() || recipe.skin_in_source { return None; }
                        picked.overlays = Some(laid);
                        bits |= 1;
                    }
                }
                for side in 0..2 {
                    let was = picked.eyes[side].overlays.clone().or_else(|| parts.iter().filter(|p| p.tint == Some(Tint::Iris(side)))
                        .find_map(|p| p.thin.as_ref()?.iris().map(|i| [i.under.clone(), i.over.clone()])));
                    if was.as_ref() == Some(&eyes[side]) || was.is_none() && eyes[side].iter().all(Option::is_none) { continue; }
                    picked.eyes[side].overlays = Some(eyes[side].clone());
                    picked.eyes[side].laid = Default::default();
                    bits |= self.recompose(&mut picked, side)?;
                }
                for (line, png) in lines.iter().enumerate() {
                    let mine: Vec<_> = parts.iter().enumerate().filter(|(_, p)| Cover::place(p) == Some(line)).collect();
                    let opened = || mine.iter().find_map(|(_, p)| p.thin.as_ref()?.cover.clone());
                    let was = picked.covers[line].clone().unwrap_or_else(opened);
                    if was.as_ref().map(|c| &c.png) == png.as_ref() { continue; }
                    // What the list has there, and how it is sampled, is only known where the open saw it.
                    if mine.iter().any(|(_, p)| p.thin.as_ref().is_none_or(|t| !t.edited && t.source().is_none_or(<[u8]>::is_empty)))
                        || opened().is_some_and(|c| c.alone) { return None; }
                    picked.covers[line] = Some(png.as_ref().map(|png| Arc::new(Cover { png: png.clone(), limit: self.limit, decoded: Default::default(), plain: None, alone: false })));
                    for (at, part) in mine.into_iter().filter(|(_, p)| p.thin.as_ref().is_some_and(|t| !t.edited)) {
                        let mut now = picked.sampled((**part).clone());
                        if let Some(alpha) = &part.alpha {
                            let shown = picked.thin.get(&at).or(part.thin.as_ref()).cloned();
                            now.verdict = alpha.verdict(shown.as_deref(), picked.cover(&now).as_deref());
                            if now.verdict != part.verdict { bits |= 16; }
                        }
                        self.put_part(at, now);
                        part.moved.store(true, Ordering::Relaxed);
                        bits |= 4;
                    }
                }
            }
        }
        Some(bits)
    }
    /// The texture of face part `at` alone (an eyebrow, an eye line).
    fn draw_thin(&self, at: usize, small: bool) -> Result<image::RgbaImage, String> {
        let values = self.values.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // Taken out first: a guard among the arguments lives until the drawing ends, and a pool thread that waits inside it
        // (the tint is parallel) takes up the next part's drawing, which then waits for the guard this same thread holds.
        let part = self.part(at).ok_or("no such part")?;
        let (picked, cover) = { let picked = self.picked.lock().unwrap_or_else(|e| e.into_inner()); (picked.thin.get(&at).cloned(), picked.cover(&part)) };
        part.thin.as_ref().ok_or("this part has no texture of its own")?.draw(&values, picked.as_deref(), cover.as_deref(), small)
    }
    /// Whether `drawn` is thin part `at` made small.
    fn full_width(&self, at: usize, drawn: &image::RgbaImage) -> Option<u32> {
        let part = self.part(at)?;
        let (picked, cover) = { let picked = self.picked.lock().unwrap_or_else(|e| e.into_inner()); (picked.thin.get(&at).cloned(), picked.cover(&part)) };
        if cover.is_some() { return None; }
        picked.as_deref().or(part.thin.as_deref())?.size().map(|(w, _)| w).filter(|w| *w > drawn.width())
    }
    fn store_thin(&self, session: &mut OkSession, at: usize, png: &[u8]) {
        let Some(part) = self.part(at) else { return };
        let Some(own) = session.parts.get_mut(part.index) else { return };
        if let Some(main) = own.shader_textures.get_mut("_MainTex") { *main = png.to_vec(); }
        own.png = Some(png.to_vec());
    }
    pub fn draw(&self) -> Result<image::RgbaImage, String> {
        let values = self.values.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let (layers, overlays) = { let picked = self.picked.lock().unwrap_or_else(|e| e.into_inner()); (picked.layers.clone(), picked.overlays.clone()) };
        self.recipe().ok_or("this face is not composited")?.draw(&values, &layers, overlays.as_ref())
    }
    /// The session keeps what is shown, for whatever is built from it later.
    pub fn store(&self, session: &mut OkSession, png: Option<&[u8]>) {
        let values = self.values.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let parts = self.parts();
        for slot in self.slots.lock().unwrap_or_else(|e| e.into_inner()).iter() {
            for part in slot.parts.iter().filter_map(|at| parts.get(*at)) {
                let Some(own) = session.parts.get_mut(part.index) else { continue };
                let picture = slot.over.as_ref().map(|o| o.png.clone());
                if let (Some(Tint::Iris(_)), Some(at), Some(eye)) = (part.tint, HIGHLIGHT.iter().position(|n| *n == slot.name), own.eye_draw.as_mut()) { eye.textures[at] = picture; continue; }
                match slot.over.as_ref().and_then(|o| o.said) { Some(said) => { own.runtime_textures.insert(slot.name.into(), said); } None => { own.runtime_textures.remove(slot.name); } }
                match slot.name {
                    "_DetailMask" => own.detail_mask = picture, "_NormalMap" => own.normal_map = picture, "_NormalMask" => own.normal_mask = picture,
                    "_LineMask" => own.line_mask = picture, "_NormalMapDetail" => own.normal_detail = picture,
                    name => {
                        match &picture { Some(p) => { own.shader_textures.insert(name.into(), p.clone()); } None => { own.shader_textures.remove(name); } }
                        if name == "_MainTex" { own.png = picture; }
                    }
                }
            }
        }
        for face in &parts {
            let Some(part) = session.parts.get_mut(face.index) else { continue };
            if let Some((said, _)) = face.sampling {
                match said { Some(said) => { part.runtime_textures.insert("_MainTex".into(), said); } None => { part.runtime_textures.remove("_MainTex"); } }
            }
            if let Some(Tint::Iris(_)) = face.tint {
                if let Some(eye) = part.eye_draw.as_mut() { for at in 0..2 { if face.flows[at] { eye.colors[at] = values.highlights[at]; } } }
                continue;
            }
            if let Some(mat) = part.source_material.as_mut() {
                if face.alpha.is_some() {
                    mat.floats.insert("_OKNativeAlphaOpaque".into(), f32::from(face.verdict[0]));
                    if face.verdict[1] { mat.floats.insert("_OKNativeAlphaDepth".into(), 1.); } else { mat.floats.remove("_OKNativeAlphaDepth"); }
                }
                for (name, value, colour, _) in face.values(&values).into_iter().filter(|v| v.3) {
                    if colour { mat.colors.retain(|k, _| !k.eq_ignore_ascii_case(&name)); mat.colors.insert(name.into(), value); }
                    else { mat.floats.retain(|k, _| !k.eq_ignore_ascii_case(&name)); mat.floats.insert(name.into(), value[0]); }
                }
            }
            if let Some(png) = png.filter(|_| face.texture) {
                if let Some(main) = part.shader_textures.get_mut("_MainTex") { *main = png.to_vec(); }
                part.png = Some(png.to_vec());
            }
        }
    }
    /// Whether part `at` draws a texture of its own, and of what sort (`ok_live_face_part`).
    fn sort(&self, at: usize) -> i32 {
        let Some(part) = self.part(at) else { return 0 };
        let thin = part.thin.as_ref();
        if part.texture { 1 }
        else if thin.is_some_and(|t| t.texture) { if matches!(part.tint, Some(Tint::White | Tint::Iris(_))) && !thin.is_some_and(|t| t.edited) { 5 } else { 2 } }
        else if thin.is_some_and(|t| t.source().is_some_and(|s| !s.is_empty())) { 3 }
        else if part.tint.is_some() { 4 } else { 0 }
    }
}

mod abi {
    use super::*;
    use std::os::raw::{c_char, c_void};
    /// 1: from now on this process's opens leave their face composite for live edits.
    #[no_mangle] pub extern "C" fn ok_live_face_keep(on: i32) { set_keep(on != 0); }
    /// The shown character's live face (null: this open left none). Free with `ok_live_face_free`.
    #[no_mangle] pub unsafe extern "C" fn ok_session_live_face(s: *const OkSession) -> *mut c_void {
        s.as_ref().and_then(|s| s.live_face.clone()).map_or(std::ptr::null_mut(), |f| Arc::into_raw(f) as *mut c_void)
    }
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_free(face: *mut c_void) { if !face.is_null() { drop(Arc::from_raw(face as *const LiveFace)); } }
    unsafe fn face<'a>(face: *const c_void) -> Option<&'a LiveFace> { (face as *const LiveFace).as_ref() }
    /// See `LiveFace::set`; -1: not a value this can show.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_set(h: *const c_void, key: *const c_char, value: f32) -> i32 {
        let (Some(live), Some(key)) = (face(h), crate::ffi::cstr_opt(key)) else { return -1 };
        live.set(&key, value).unwrap_or(-1)
    }
    /// The side of the composited texture; 0: none (Material Editor's texture is drawn).
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_size(h: *const c_void) -> i32 {
        face(h).and_then(|f| f.recipe()).map_or(0, |r| r.size as i32)
    }
    /// The face texture with the values as they are: BGRA, top row first, as the open's PNG decodes. `width`/`height`
    /// `part`: -1 the face's, else the one of that face part alone (`ok_live_face_part` says which have one).
    /// can exceed `ok_live_face_size` (an overlay finer than the base). `png`: 1 as a PNG, 2 as pixels, a large thin part's
    /// smaller than it is (then drawn again with 0; 1 is returned). `take` is called once with the pixels.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_draw(h: *const c_void, part: i32, png: i32,
        take: Option<unsafe extern "C" fn(*mut c_void, *const u8, i64, i32, i32)>, user: *mut c_void) -> i32 {
        let (Some(live), Some(take)) = (face(h), take) else { return -1 };
        let draw = || if part < 0 { live.draw() } else { live.draw_thin(part as usize, png == 2) };
        let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(draw)).unwrap_or_else(|_| Err("the composite panicked".into()));
        match drawn {
            Ok(image) => {
                let (w, h) = (image.width() as i32, image.height() as i32);
                let less = png == 2 && usize::try_from(part).ok().and_then(|at| live.full_width(at, &image)).is_some();
                let bytes = if png == 1 { match step(|| crate::encode_png(&image)) { Some(b) => b, None => return -1 } }
                    else { let mut b = image.into_raw(); for p in b.chunks_exact_mut(4) { p.swap(0, 2); } b };
                take(user, bytes.as_ptr(), bytes.len() as i64, w, h);
                i32::from(less)
            }
            Err(error) => { crate::ok_log!("ok-extract: LIVEFACE draw failed: {error}"); -1 }
        }
    }
    /// The session part number `i` of the face is drawn on; -1 past the last. `texture`: 1 it draws the composite, 2 a
    /// texture of its own that a colour is in, 3 one of its own no colour is in (only another kind changes it), 4 a thin part with neither, 0 the face
    /// without the composite, 5 as 2 for an eye's white or iris (mipped as the game's render targets are).
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_part(h: *const c_void, i: i32, texture: *mut i32) -> i32 {
        let Some((live, at)) = face(h).zip(usize::try_from(i).ok()) else { return -1 };
        let Some(part) = live.part(at) else { return -1 };
        if let Some(t) = texture.as_mut() { *t = live.sort(at); }
        part.index as i32
    }
    /// Which of its shader's materials face part `i` is drawn with now (`Alpha`): bit 0 wholly opaque, bit 1 opaque in places;
    /// -1: its shader has one for all.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_alpha(h: *const c_void, i: i32) -> i32 {
        face(h).zip(usize::try_from(i).ok()).and_then(|(f, i)| f.part(i)).filter(|p| p.alpha.is_some()).map_or(-1, |p| i32::from(p.verdict[0]) | i32::from(p.verdict[1]) << 1)
    }
    /// The `value`th material value of face part `i` (`name`: 32 bytes): 1 a colour as authored (sRGB), 0 a number,
    /// -1 past the last, -2 one this card's slider does not reach.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_material(h: *const c_void, i: i32, value: i32, name: *mut c_char, out: *mut f32) -> i32 {
        let Some(live) = face(h) else { return -1 };
        let (Some(part), Ok(at)) = (usize::try_from(i).ok().and_then(|i| live.part(i)), usize::try_from(value)) else { return -1 };
        let values = part.values(&live.values.lock().unwrap_or_else(|e| e.into_inner()));
        let Some((key, v, colour, flows)) = values.get(at) else { return -1 };
        if !flows { return -2; }
        std::ptr::copy_nonoverlapping(key.as_ptr().cast(), name, key.len());
        *name.add(key.len()) = 0;
        std::ptr::copy_nonoverlapping(v.as_ptr(), out, 4);
        i32::from(*colour)
    }
    /// The kind `key` of `target` ("" for none), read for this face: null when it has to be opened again to be seen (`err`
    /// says why). `wait` 0: only what this process has read already. `cache`: the appearance requests' folder. Free with
    /// `ok_live_kind_free`.
    /// `opened`: the game folder her card is opened from, where that is another than `root`, the list's (else null).
    #[no_mangle] pub unsafe extern "C" fn ok_live_kind_read(h: *const c_void, root: *const c_char, opened: *const c_char, cache: *const c_char, target: *const c_char, key: *const c_char,
        wait: i32, err: *mut c_char, cap: i32) -> *mut c_void {
        let (Some(live), Some(root), Some(cache), Some(target), Some(key)) = (face(h), crate::ffi::cstr_opt(root), crate::ffi::cstr_opt(cache), crate::ffi::cstr_opt(target),
            (!key.is_null()).then(|| std::ffi::CStr::from_ptr(key).to_string_lossy().into_owned())) else { return std::ptr::null_mut() };
        let cache = std::path::Path::new(&cache);
        let (root, key) = match crate::appearance::live_kind::where_opened(std::path::Path::new(&root), crate::ffi::cstr_opt(opened).as_deref(), cache, &target, &key, wait != 0) {
            Ok(found) => found, Err(error) => { crate::ffi::write_err(err, cap, &error); return std::ptr::null_mut(); }
        };
        let root = root.as_path();
        if wait == 0 { return crate::appearance::live_kind::read_already(root, &target, &key, &live.from).map_or(std::ptr::null_mut(), |k| Arc::into_raw(k) as *mut c_void); }
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::appearance::live_kind::read(root, cache, &target, &key, &live.from)))
            .unwrap_or_else(|_| Err("reading the kind panicked".into()));
        match read { Ok(kind) => { live.weigh(&kind); Arc::into_raw(kind) as *mut c_void } Err(error) => { crate::ffi::write_err(err, cap, &error); std::ptr::null_mut() } }
    }
    /// How much of the budget it takes (`ok_live_kind_budget`).
    #[no_mangle] pub unsafe extern "C" fn ok_live_kind_bytes(kind: *const c_void) -> i64 { (kind as *const Kind).as_ref().map_or(0, |k| k.bytes() as i64) }
    /// How much of what was read for other kinds stays in memory, the face's and the body's each.
    #[no_mangle] pub extern "C" fn ok_live_kind_budget(bytes: i64) { KIND_BUDGET.store(bytes.max(1 << 20) as usize, Ordering::Relaxed); }
    #[no_mangle] pub unsafe extern "C" fn ok_live_kind_free(kind: *mut c_void) { if !kind.is_null() { drop(Arc::from_raw(kind as *const Kind)); } }
    /// See `LiveFace::pick`; -1: opened again is the only way to see it.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_pick(h: *const c_void, kind: *const c_void) -> i32 {
        let (Some(live), Some(kind)) = (face(h), (kind as *const Kind).as_ref()) else { return -1 };
        live.pick(kind).unwrap_or(-1)
    }
    /// The number a live key stands at (a preset moved four of them); 0: not a live key.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_value(h: *const c_void, key: *const c_char, out: *mut f32) -> i32 {
        let (Some(live), Some(key), Some(out)) = (face(h), crate::ffi::cstr_opt(key), out.as_mut()) else { return 0 };
        live.value(&key).map_or(0, |v| { *out = v; 1 })
    }
    /// Slot `at` (a texture parameter that is another since the open): its name (32 bytes) and whether it moved since this was
    /// last asked; the number of its parts, or -1 past the last. `ok_live_face_slot_part`: the session part of the `k`th.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_slot(h: *const c_void, at: i32, name: *mut c_char, moved: *mut i32) -> i32 {
        let Some(live) = face(h) else { return -1 };
        let mut slots = live.slots.lock().unwrap_or_else(|e| e.into_inner());
        let Some(slot) = usize::try_from(at).ok().and_then(|at| slots.get_mut(at)) else { return -1 };
        std::ptr::copy_nonoverlapping(slot.name.as_ptr().cast(), name, slot.name.len());
        *name.add(slot.name.len()) = 0;
        *moved = i32::from(std::mem::take(&mut slot.moved));
        slot.parts.len() as i32
    }
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_slot_part(h: *const c_void, at: i32, k: i32) -> i32 {
        let Some(live) = face(h) else { return -1 };
        let part = live.slots.lock().unwrap_or_else(|e| e.into_inner()).get(at as usize).and_then(|s| s.parts.get(k as usize).copied());
        part.and_then(|p| live.part(p)).map_or(-1, |p| p.index as i32)
    }
    /// The sampling of part `i`'s main texture (-1: the composite's); 1 when it is another than the opened texture's, else 2.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_sampling(h: *const c_void, i: i32, out: *mut i32) -> i32 {
        let Some(live) = face(h) else { return 0 };
        let part = if i < 0 { live.parts().into_iter().find(|p| p.texture) } else { live.part(i as usize) };
        part.map_or(0, |p| { std::ptr::copy_nonoverlapping(p.sampling.unwrap_or(p.main).1.as_ptr(), out, 5); if p.sampling.is_some() { 1 } else { 2 } })
    }
    /// 1: picking `target` needs `ok_live_face_bare` first (null: whether any kind does).
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_covered(h: *const c_void, target: *const c_char) -> i32 {
        let Some(live) = face(h) else { return 0 };
        i32::from(match crate::ffi::cstr_opt(target) { Some(target) => live.needs_bare(&target), None => COVERED.iter().any(|t| live.needs_bare(t)) })
    }
    /// See `LiveFace::read_bare`; a worker. 0, or -1 and why.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_bare(h: *const c_void, root: *const c_char, cache: *const c_char, card: *const c_char, outfit: i32, err: *mut c_char, cap: i32) -> i32 {
        let (Some(live), Some(cache), Some(card)) = (face(h), crate::ffi::cstr_opt(cache), crate::ffi::cstr_opt(card)) else { return -1 };
        let root = crate::ffi::cstr_opt(root).unwrap_or_default();
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| live.read_bare(root.as_ref(), cache.as_ref(), card.as_ref(), outfit)))
            .unwrap_or_else(|_| Err("reading what is under it panicked".into()));
        match read { Ok(()) => 0, Err(error) => { crate::ffi::write_err(err, cap, &error); -1 } }
    }
    /// See `LiveFace::copy_eye`; -1: opened again is the only way to see it.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_copy_eye(h: *const c_void, from: i32) -> i32 {
        face(h).zip(usize::try_from(from).ok()).and_then(|(f, from)| f.copy_eye(from)).unwrap_or(-1)
    }
    /// Her double teeth shown or not, in the session; the number of parts that are them.
    #[no_mangle] pub unsafe extern "C" fn ok_session_show_double_teeth(s: *mut OkSession, on: i32) -> i32 {
        let Some(session) = s.as_mut() else { return -1 };
        session.parts.iter_mut().filter(|p| p.role == "head" && p.name.eq_ignore_ascii_case("cf_O_canine")).map(|p| p.render_visible = on != 0).count() as i32
    }
    /// The texture of slot `at`: its PNG to `take` and its sampling (filter, wrap u, wrap v, sRGB, mip policy); 1, or 0 when it
    /// draws nothing, or -1 when there is no such slot.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_over(h: *const c_void, at: i32, settings: *mut i32,
        take: Option<unsafe extern "C" fn(*mut c_void, *const u8, i64, i32, i32)>, user: *mut c_void) -> i32 {
        let (Some(live), Some(take)) = (face(h), take) else { return -1 };
        let over = live.slots.lock().unwrap_or_else(|e| e.into_inner()).get(at as usize).map(|s| s.over.clone());
        match over {
            None => -1,
            Some(None) => 0,
            Some(Some(over)) => {
                std::ptr::copy_nonoverlapping(over.settings.as_ptr(), settings, 5);
                take(user, over.png.as_ptr(), over.png.len() as i64, 0, 0);
                1
            }
        }
    }
    /// 1: `ok_live_face_draw` of `part` is to be called again (asked once).
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_moved(h: *const c_void, part: i32) -> i32 {
        i32::from(face(h).is_some_and(|f| usize::try_from(part).is_ok_and(|at| f.take_moved(at))))
    }
    /// See `LiveFace::place_eyes`; the caller sets the gaze it has again to see it.
    #[no_mangle] pub unsafe extern "C" fn ok_session_place_live_eyes(s: *mut OkSession, h: *const c_void) -> i32 {
        let (Some(session), Some(live)) = (s.as_mut(), face(h)) else { return -1 };
        live.place_eyes(session);
        0
    }
    /// The shown values into the session (`LiveFace::store`); `png` the texture as `ok_live_face_draw` gave it, or null.
    #[no_mangle] pub unsafe extern "C" fn ok_session_store_live_face(s: *mut OkSession, h: *const c_void, part: i32, png: *const u8, len: i64) -> i32 {
        let (Some(session), Some(live)) = (s.as_mut(), face(h)) else { return -1 };
        let png = (!png.is_null() && len > 0).then(|| std::slice::from_raw_parts(png, len as usize));
        if part < 0 { live.store(session, png); } else if let Some(png) = png { live.store_thin(session, part as usize, png); }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_with_a_colour_in_its_picture_takes_no_other_over_it() {
        let was = keeping(); set_keep(true);
        let plain = crate::unity::solid_png([0.5, 0.6, 0.7, 1.], 8, 8).unwrap();
        let red = crate::unity::tint_png_uncached(&plain, [0.9, 0.3, 0.4]).unwrap();
        let blue = crate::unity::tint_png_uncached(&plain, [0.2, 0.4, 0.9]).unwrap();
        leave_thin(&red, &plain, "cf_O_eyeline", false, false, true, Some([0.9, 0.3, 0.4, 1.])); // Material Editor's own
        leave_thin(&blue, &plain, "cf_O_mayuge", true, false, true, None); // the card's
        leave_thin(&plain, &plain, "cf_O_noseline", true, false, true, None);
        assert!(has_colour_in_picture("cf_O_eyeline", &red));
        assert!(has_colour_in_picture("cf_O_mayuge", &blue));
        assert!(!has_colour_in_picture("cf_O_noseline", &plain), "white leaves the picture as it was");
        assert!(!has_colour_in_picture("cf_O_eyeline", &blue), "another picture of hers");
        assert!(!has_colour_in_picture("cf_O_face", &red), "no line");
        set_keep(was);
    }

    const KEYS: [&str; 50] = ["face.pupil.0.baseColor.0", "face.pupil.1.baseColor.1", "face.pupil.0.subColor.2", "face.pupil.1.subColor.0", "face.pupil.0.gradBlend",
        "face.pupil.1.gradBlend", "face.pupil.0.gradOffsetY", "face.pupil.1.gradOffsetY", "face.pupil.0.gradScale", "face.pupil.1.gradScale",
        "face.whiteBaseColor.0", "face.whiteSubColor.1", "face.hlUpColor.0", "face.hlDownColor.3", "face.hlUpY", "face.hlDownY",
        "face.pupilX", "face.pupilY", "face.pupilWidth", "face.pupilHeight",
        "face.baseMakeup.paintLayout.0.0", "face.baseMakeup.paintLayout.0.1", "face.baseMakeup.paintLayout.0.2",
        "face.baseMakeup.paintLayout.0.3", "face.baseMakeup.paintLayout.1.0", "face.baseMakeup.paintLayout.1.1",
        "face.baseMakeup.paintLayout.1.2", "face.baseMakeup.paintLayout.1.3", "face.baseMakeup.paintColor.0.0",
        "face.baseMakeup.paintColor.1.3", "face.baseMakeup.cheekColor.1", "face.baseMakeup.cheekColor.3", "face.baseMakeup.lipColor.0",
        "face.baseMakeup.lipColor.3", "face.baseMakeup.eyeshadowColor.2", "face.baseMakeup.eyeshadowColor.3", "face.lipLineColor.0",
        "face.lipLineColor.3", "face.moleColor.2", "face.moleColor.3", "face.moleLayout.0", "face.moleLayout.1", "face.moleLayout.3",
        "face.detailPower", "face.cheekGlossPower", "face.lipGlossPower", "face.eyelineColor.1", "face.eyebrowColor.1", "body.skinMainColor.0", "body.skinSubColor.1"];

    fn open(card: &std::path::Path) -> OkSession { open_of(&crate::test_support::game_path(""), card) }
    fn open_of(game: &std::path::Path, card: &std::path::Path) -> OkSession {
        let (g, p) = (std::ffi::CString::new(game.to_string_lossy().as_ref()).unwrap(),
            std::ffi::CString::new(card.to_string_lossy().as_ref()).unwrap());
        let (mut out, mut err) = (std::ptr::null_mut(), vec![0i8; 2048]);
        let state = unsafe { crate::ffi::session_open(g.as_ptr(), p.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
        assert!(state == 0 && !out.is_null(), "{}: {}", card.display(), unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
        *unsafe { Box::from_raw(out) }
    }

    /// While a colour is dragged a large line is drawn small: the same picture, a side of at most `SMALL`, and the full one is
    /// what it always was. Reverse: `SMALL` 4096 -- nothing is smaller.
    #[test]
    fn a_large_line_is_dragged_small() {
        let values = Values { skin: [0.5, 1., 1., 1.], ..Values::of(&CardInfo::default()) };
        let thin = |side: u32| Thin { picture: Picture::Tinted { source: crate::encode_png(&image::RgbaImage::from_pixel(side, side / 2, image::Rgba([200, 100, 50, 80]))).unwrap(), decoded: Default::default() },
            tint: Tint::Skin, texture: true, color: false, edited: false, by: None, cover: None };
        let large = thin(4096);
        let (full, small) = (large.draw(&values, None, None, false).unwrap(), large.draw(&values, None, None, true).unwrap());
        assert_eq!((full.dimensions(), small.dimensions()), ((4096, 2048), (1024, 512)));
        assert_eq!((full.get_pixel(9, 9), small.get_pixel(9, 9)), (small.get_pixel(0, 0), full.get_pixel(0, 0)));
        assert_ne!(full.get_pixel(0, 0).0[0], 200);
        assert_eq!(thin(1024).draw(&values, None, None, true).unwrap().dimensions(), (1024, 512));
    }

    /// Every key names one field of its own. Reverse: read `paintLayout`'s layer as its axis -- two keys share a field.
    #[test]
    fn every_key_moves_its_own_value() {
        let (c, n) = ([0.5; 4], 0.5);
        let start = Values { skin: c, skin_sub: c, paint_colors: [c; 2], cheek: c, lip_line: c, mole: c, paint_layouts: [c; 2], mole_layout: c,
            lip: c, eyeshadow: c, detail_power: n, cheek_gloss: n, lip_gloss: n, eyebrow: [0.; 4], eyeline: [0.; 4], pupils: Default::default(), white: c, white_sub: c,
            highlights: [c; 2], highlight_places: [[n; 2]; 2], pupil_place: c };
        let mut seen: Vec<Values> = Vec::new();
        for key in KEYS.into_iter().chain(["face.hlUpX", "face.hlDownX"]) {
            let mut v = start.clone();
            *v.field(key).unwrap_or_else(|| panic!("{key} is not known")).0 = 0.123;
            assert!(v != start && !seen.contains(&v), "{key} moves nothing, or what another key moves");
            seen.push(v);
        }
        for key in ["face.baseMakeup.paintLayout.2.0", "face.baseMakeup.paintLayout.0.4", "face.baseMakeup.paintLayout.0", "face.pupil.2.gradBlend", "face.pupil.0", "face.pupil.0.id", "face.pupil.1.baseColor.4", "face.headId", "face", "", "body.paintLayout.0.0"] {
            assert!(start.clone().field(key).is_none(), "{key}");
        }
    }

    /// One side's pupil keys reach that side's iris alone. Reverse: `usize::from(!...)` in `Tint::of` -- the sides swap.
    #[test]
    fn a_pupil_key_moves_its_own_eye() {
        let (left, right) = (Tint::of("cf_Ohitomi_L02").unwrap(), Tint::of("cf_Ohitomi_R02").unwrap());
        assert!(left == Tint::Iris(0) && right == Tint::Iris(1) && Tint::of("cf_Ohitomi_R") == Some(Tint::White));
        assert!(left.change("face.pupil.0.gradBlend").is_some() && left.change("face.pupil.1.gradBlend").is_none());
        assert!(right.change("face.pupil.1.baseColor.0").is_some() && right.change("face.pupil.0.baseColor.0").is_none());
        assert!(left.change("face.pupilX") == Some(Change::Place) && right.change("face.hlDownX") == Some(Change::HighlightPlace(1, 0)));
    }

    /// **A live edit's face is the face of the card opened again with that value**: for every card of `OK_LIVE_CARDS`
    /// and every key, the card is changed as the slider's save changes it, opened, and its face texture and draw
    /// material compared with the live ones (greatest difference of any channel: 0). `OK_TEST_GAME_ROOT`,
    /// `OK_BASE_LIBRARY`. Reverse: `OK_LIVE_REVERSE=1` leaves the live value unset -- every card must then differ.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn a_live_edit_is_the_card_opened_again() {
        let list = std::env::var("OK_LIVE_CARDS").expect("OK_LIVE_CARDS=<list file>");
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        set_keep(true);
        let reverse = std::env::var_os("OK_LIVE_REVERSE").is_some();
        let scratch = std::env::temp_dir().join(format!("ok-live-face-{}.png", std::process::id()));
        let (mut compared, mut worst_all, mut differing, mut thin_wrong, mut eyes_wrong, mut eyes_same) = (0, 0u8, 0, 0, 0, 0);
        for card in std::fs::read_to_string(&list).unwrap().lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()) {
            let path = std::path::Path::new(card);
            let session = open(path);
            let Some(live) = session.live_face.clone() else { println!("LIVE {card}: no live face"); continue };
            let bytes = std::fs::read(path).unwrap();
            let mut taken: Vec<serde_json::Value> = Vec::new();
            for (at, key) in KEYS.iter().enumerate() {
                // Every key moves on top of the ones before it, as in a session of dragging.
                // As a slider sends it: hundredths, in the f64 the card is written with (which rounds to the row's decimals).
                let value = ((0.15 + 0.7 * ((at * 7 % 11) as f64 / 10.)) * 100.).round() / 100.;
                let said = if reverse { Some(0) } else { live.set(key, value as f32) };
                if said.is_none() { println!("LIVE {card} {key}: not live"); continue }
                taken.push(serde_json::json!({"key": key, "value": value}));
                if at % 5 != 4 && at + 1 != KEYS.len() { continue }
                let changed = crate::appearance::live_test_apply(&bytes, &taken).unwrap();
                std::fs::write(&scratch, changed).unwrap();
                let again = open(&scratch);
                let face = |s: &OkSession| s.parts.iter().find(|p| is_face(p)).map(|p| (p.png.clone().unwrap(), p.source_material.clone().unwrap())).unwrap();
                let (png, material) = face(&again);
                let want = crate::teximg::load_from_memory(&png).unwrap().into_rgba8();
                let mut shown = open_like(&session);
                let drawn = live.recipe().map(|_| live.draw().unwrap());
                if let Some(drawn) = &drawn {
                    assert_eq!(drawn.dimensions(), want.dimensions(), "{card} {key}");
                    let worst = drawn.as_raw().iter().zip(want.as_raw()).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
                    let pixels = drawn.pixels().zip(want.pixels()).filter(|(a, b)| a != b).count();
                    println!("LIVE {card} up to {key}: texture max error {worst} ({pixels} pixels)");
                    worst_all = worst_all.max(worst); differing += pixels;
                }
                live.store(&mut shown, None);
                for at in 0..live.parts().len() {
                    if live.part(at).unwrap().thin.as_ref().is_some_and(|t| t.texture) { let png = crate::encode_png(&live.draw_thin(at, false).unwrap()).unwrap(); live.store_thin(&mut shown, at, &png); }
                }
                let mine = shown.parts.iter().find(|p| is_face(p)).unwrap().source_material.clone().unwrap();
                for (name, _, colour) in live.values.lock().unwrap().material() {
                    if colour { if !reverse { assert_eq!(mine.color(name), material.color(name), "{card} {key} {name}"); } }
                    else if !reverse { assert_eq!(mine.float(name), material.float(name), "{card} {key} {name}"); }
                }
                // The thin parts: their texture and their colour, whichever of the two a card's shader has it in.
                let kept = |t: Tint| KEYS[..=at].iter().any(|k| t.change(k).is_some());
                // The eyes: each side's picture, highlights and where a look (not straight on) samples them.
                live.place_eyes(&mut shown);
                let mut again = again;
                for s in [&mut shown, &mut again] { s.set_eye_gaze_rates(0.3, -0.2, 0.15); }
                for (a, b) in shown.parts.iter().zip(&again.parts).filter(|(a, _)| a.role == "head" && matches!(Tint::of(&a.name), Some(Tint::Iris(_) | Tint::White))) {
                    let pixels = |p: &crate::session::SessionPart| p.png.as_deref().and_then(|b| crate::teximg::load_from_memory(b).ok()).map(|i| i.into_rgba8());
                    let eye = |p: &crate::session::SessionPart| p.eye_draw.as_ref().map(|e| (e.colors, e.offsets, e.sample_uvs.clone()));
                    let place = (&a.uvs, &a.uv2, &a.uv3, a.iris_runtime.as_ref().map(|i| i.settings)) == (&b.uvs, &b.uv2, &b.uv3, b.iris_runtime.as_ref().map(|i| i.settings));
                    let (texture, highlights) = (pixels(a) == pixels(b), eye(a) == eye(b));
                    let same = a.name == b.name && texture && highlights && place;
                    println!("LIVE {card} {} eye {}: texture {texture}, highlights {highlights}, place {place}", a.name, if same { "same" } else { "DIFFERS" });
                    if !same { println!("LIVE   {:?} opened again {:?}", (a.iris_runtime.as_ref().map(|i| i.settings), eye(a).map(|e| (e.0, e.1))), (b.iris_runtime.as_ref().map(|i| i.settings), eye(b).map(|e| (e.0, e.1)))); }
                    if same { eyes_same += 1; } else { eyes_wrong += 1; }
                }
                for (a, b) in shown.parts.iter().zip(&again.parts).filter(|(a, _)| a.role == "head" && Tint::of(&a.name).is_some_and(|t| !matches!(t, Tint::Iris(_) | Tint::White) && kept(t))) {
                    let colour = |p: &crate::session::SessionPart| p.source_material.as_ref().and_then(|m| m.color("_Color"));
                    let pixels = |p: &crate::session::SessionPart| p.png.as_deref().and_then(|b| crate::teximg::load_from_memory(b).ok()).map(|i| i.into_rgba8());
                    let texture = pixels(a) == pixels(b);
                    let same = a.name == b.name && texture && colour(a) == colour(b);
                    println!("LIVE {card} {} {}: colour {:?} opened again {:?}, same texture {}", a.name, if same { "same" } else { "DIFFERS" }, colour(a), colour(b), texture);
                    let refused = live.parts().iter().any(|p| p.tint == Tint::of(&a.name) && p.thin.is_none());
                    if !reverse && !same && !refused { thin_wrong += 1; }
                    if reverse && !same { thin_wrong += 1; }
                }
                compared += 1;
            }
        }
        let _ = std::fs::remove_file(&scratch);
        println!("LIVE compared={compared} max_error={worst_all} differing_pixels={differing} thin_parts_wrong={thin_wrong} eyes_same={eyes_same} eyes_wrong={eyes_wrong}");
        assert!(compared > 0, "nothing was compared");
        if reverse { assert!(differing > 0 && thin_wrong > 0 && eyes_wrong > 0, "the comparison cannot tell a face from another"); } else { assert!(eyes_same > 0); assert_eq!((worst_all, thin_wrong, eyes_wrong), (0, 0, 0)); }
    }
    /// Several of her face's pictures drawn at once, over and over, as the reader draws them. Reverse: the picked kind's guard
    /// left among `draw_thin`'s arguments -- a drawing never comes back within a few rounds.
    #[test]
    fn drawings_at_once_all_come_back() {
        let c = [0.5f32, 0.7, 0.9, 1.];
        let values = Values { eyebrow: c, eyeline: c, ..Values::of(&CardInfo::default()) };
        let source = crate::encode_png(&image::RgbaImage::from_pixel(1024, 1024, image::Rgba([200, 100, 50, 255]))).unwrap();
        // More pictures than the pool has threads, as when one is drawn for the screen and one for the session.
        let parts = (0..10).map(|i| Part { material: String::new(), drawn: Default::default(), alpha: None, verdict: [false; 2], own: None, main: Default::default(), sampling: None, fixed: Vec::new(), index: i, name: "cf_o_eyeline".into(), texture: false, tint: Some(Tint::Eyeline), flows: [true; 5], looks: false, highlights: false, moved: Default::default(),
            thin: Some(Arc::new(Thin { picture: Picture::Tinted { source: source.clone(), decoded: Default::default() }, tint: Tint::Eyeline, texture: true, color: false, edited: false, by: None, cover: None })) }).map(Arc::new).collect();
        let live = Arc::new(LiveFace { values: Mutex::new(values.clone()), opened: values, recipe: Default::default(), parts: RwLock::new(parts), limit: 2, outfit_makeup: false, picked: Default::default(),
            from: From { head: 0, kk: None }, edited: Default::default(), placed: Vec::new(), bare: Default::default(), slots: Default::default(), unseen: Vec::new() });
        let (told, back) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            unsafe extern "C" fn take(_: *mut std::ffi::c_void, _: *const u8, _: i64, _: i32, _: i32) {}
            // One after another within a drawing's length: some thread is free to take half of it, so the first has to wait.
            for round in 0..400u64 { std::thread::scope(|s| for part in 0..10 { let live = &live; s.spawn(move || {
                std::thread::sleep(std::time::Duration::from_micros(part as u64 * (round * 37 % 900)));
                assert_eq!(unsafe { abi::ok_live_face_draw(Arc::as_ptr(live) as *const _, part, 0, Some(take), std::ptr::null_mut()) }, 0);
            }); }); }
            let _ = told.send(());
        });
        back.recv_timeout(std::time::Duration::from_secs(60)).expect("a drawing did not come back");
    }

    /// **A picked kind is the card opened again with it**: every target the face shows live, a few of the game's items, a
    /// few mods' and "none", each on top of the ones before, then a colour or place moved. Compared: the composite, every
    /// thin part's picture, the lip's and eyeshadow's textures with their sampling. `OK_LIVE_CARDS`, `OK_TEST_GAME_ROOT`;
    /// `OK_LIVE_EACH` items of each sort (3). Reverse: `OK_LIVE_REVERSE=1` picks nothing -- the comparison must find it.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn a_live_pick_is_the_card_opened_again() {
        const TARGETS: [(&str, i32); 22] = [("face_detail", 400), ("cheek", 402), ("facepaint0", 405), ("facepaint1", 405), ("mole", 415), ("lipline", 404), ("lip", 403),
            ("eyeshadow", 401), ("facepaint_layout0", 7), ("facepaint_layout1", 7), ("mole_layout", 8), ("eyebrow", 406), ("eyeline_up", 412), ("eyeline_down", 413),
            ("nose", 414), ("eye_white", 407), ("pupil0", 408), ("pupil1", 408), ("gradation0", 409), ("gradation1", 409), ("eye_hi_up", 410), ("eye_hi_down", 411)];
        let list = std::env::var("OK_LIVE_CARDS").expect("OK_LIVE_CARDS=<list file>");
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        set_keep(true);
        let reverse = std::env::var_os("OK_LIVE_REVERSE").is_some();
        let each: usize = std::env::var("OK_LIVE_EACH").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
        let (root, cache) = (crate::test_support::game_path(""), crate::repo_root().join("Saved/AppearanceEditor/cache"));
        let scratch = std::env::temp_dir().join(format!("ok-live-pick-{}.png", std::process::id()));
        let (mut other_material, mut compared, mut shown_live, mut refused, mut wrong) = (0, 0, 0, 0, Vec::new());
        let (mut first_ms, mut again_ms) = (Vec::new(), Vec::new());
        for card in std::fs::read_to_string(&list).unwrap().lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()) {
            let work = std::env::temp_dir().join(format!("ok-live-pick-of-{}.png", std::process::id()));
            crate::appearance::live_test_working(&std::fs::read(card).unwrap(), &work).unwrap();
            let bytes = std::fs::read(&work).unwrap();
            let session = open(&work);
            let Some(live) = session.live_face.clone() else { println!("PICK {card}: no live face"); continue };
            let mut picks: Vec<(String, String)> = Vec::new();
            let only = std::env::var("OK_LIVE_TARGETS").unwrap_or_default();
            for (target, category) in TARGETS.into_iter().filter(|(t, _)| only.is_empty() || only.split(',').any(|o| o == *t)) {
                let items = crate::appearance::live_test_items(&root, &cache, category);
                let spread = |of: Vec<&(String, bool)>| -> Vec<String> { let n = of.len(); (0..each.min(n)).map(|i| of[i * n / each.min(n)].0.clone()).collect() };
                let mut chosen = spread(items.iter().filter(|i| !i.1).collect());
                chosen.extend(spread(items.iter().filter(|i| i.1).collect()));
                if !matches!(category, 7 | 8) { chosen.insert(1.min(chosen.len()), String::new()); }
                for (at, key) in chosen.iter().enumerate() {
                    let began = std::time::Instant::now();
                    let kind = crate::appearance::live_kind::read(&root, &cache, target, key, &live.from);
                    first_ms.push(began.elapsed().as_secs_f64() * 1000.);
                    let began = std::time::Instant::now();
                    if kind.is_ok() { assert!(crate::appearance::live_kind::read_already(&root, target, key, &live.from).is_some()); }
                    again_ms.push(began.elapsed().as_secs_f64() * 1000.);
                    if live.needs_bare(target) {
                        let began = std::time::Instant::now();
                        let read = live.read_bare(&root, &cache, &work, 0);
                        println!("PICK {card} {target}: under Material Editor's read in {:.0} ms {read:?}", began.elapsed().as_secs_f64() * 1000.);
                    }
                    let said = kind.as_ref().map_err(|e| e.clone()).and_then(|k| if reverse { Ok(1) } else { live.pick(k).ok_or("this face does not take it".into()) });
                    if said.is_err() { println!("PICK   edited {:?} thin {:?}", live.covered(), live.parts().iter().filter(|p| p.tint.is_some()).map(|p| (p.name.as_str(), p.thin.as_ref().map(|t| (t.source().map_or(0, <[u8]>::len), t.texture, t.color, t.edited)))).collect::<Vec<_>>()); }
                    let Ok(moved) = said else { refused += 1; println!("PICK {card} {target} {key}: opened again ({})", said.unwrap_err()); continue };
                    if moved & 16 != 0 {
                        other_material += 1;
                        println!("PICK {target}: item {} of the list asks for another material: {:?}", items.iter().position(|i| &i.0 == key).map_or(0, |i| i + 1),
                            live.parts().iter().filter(|p| p.alpha.is_some()).map(|p| p.verdict).collect::<Vec<_>>());
                    }
                    shown_live += 1;
                    picks.retain(|(t, _)| t != target);
                    picks.push((target.to_string(), key.clone()));
                    if at + 1 != chosen.len() && at % 2 == 0 { continue }
                    std::fs::write(&scratch, crate::appearance::live_test_picks(&root, &cache, &bytes, &picks).unwrap()).unwrap();
                    let again = open(&scratch);
                    let mut mine = open_like(&session);
                    let composed = live.recipe().map(|_| crate::encode_png(&live.draw().unwrap()).unwrap());
                    live.store(&mut mine, composed.as_deref());
                    for at in 0..live.parts().len() {
                        if matches!(live.sort(at), 2 | 3 | 5) { let png = crate::encode_png(&live.draw_thin(at, false).unwrap()).unwrap(); live.store_thin(&mut mine, at, &png); }
                    }
                    let pixels = |b: Option<&[u8]>| b.and_then(|b| crate::teximg::load_from_memory(b).ok()).map(|i| i.into_rgba8());
                    let of = |s: &OkSession| -> Vec<crate::session::SessionPart> { s.parts.iter().filter(|a| is_face(a) || a.role == "head" && Tint::of(&a.name).is_some()).cloned().collect() };
                    let (hers, mut theirs) = (of(&mine), of(&again));
                    let pairs: Vec<_> = hers.iter().filter_map(|a| { let at = theirs.iter().position(|b| a.name == b.name);
                        if at.is_none() { println!("PICK {card} {target} {key}: {} is GONE", a.name); wrong.push(format!("{target} {} is gone", a.name)); }
                        at.map(|at| (a, theirs.remove(at))) }).collect();
                    for b in &theirs { println!("PICK {card} {target} {key}: {} is NEW", b.name); wrong.push(format!("{target} {} is new", b.name)); }
                    for (a, b) in pairs.iter().map(|(a, b)| (*a, b)) {
                        let mut say = |what: &str| { println!("PICK {card} {target} {key}: {} {what} DIFFERS", a.name); wrong.push(format!("{target} {} {what}", a.name)); };
                        if a.name != b.name { say("name"); }
                        if pixels(a.png.as_deref()) != pixels(b.png.as_deref()) {
                            say("picture");
                            let facts = |p: &crate::session::SessionPart| pixels(p.png.as_deref()).map(|i| { let n = i.pixels().len() as u64; let mut sum = [0u64; 4]; for q in i.pixels() { for c in 0..4 { sum[c] += q.0[c] as u64; } } (i.dimensions(), sum.map(|v| v / n)) });
                            println!("PICK   live {:?} opened {:?}", facts(a), facts(b));
                            if let (Some(x), Some(y)) = (pixels(a.png.as_deref()), pixels(b.png.as_deref())) { if x.dimensions() == y.dimensions() {
                                let flipped = image::imageops::flip_vertical(&x) == y;
                                let far: Vec<_> = x.enumerate_pixels().zip(y.pixels()).filter(|((_, _, p), q)| p != q).map(|((u, v, p), q)| (u, v, p.0, q.0)).collect();
                                println!("PICK   {} pixels differ, flipped {flipped}: {:?}", far.len(), &far[..far.len().min(4)]);
                            } }
                        }
                        for slot in OVER.into_iter().chain(["_MainTex"]) {
                            if slot != "_MainTex" && pixels(a.shader_textures.get(slot).map(Vec::as_slice)) != pixels(b.shader_textures.get(slot).map(Vec::as_slice)) { say(slot); }
                            if a.runtime_textures.get(slot) != b.runtime_textures.get(slot) { say(&format!("{slot} sampling")); }
                        }
                        // And everything else a renderer draws it with, once the pictures of both are known to be the same.
                        let (mut x, mut y) = (a.clone(), b.clone());
                        for p in [&mut x, &mut y] {
                            p.png = p.png.take().map(|_| Vec::new());
                            for slot in OVER.into_iter().chain(HIGHLIGHT).chain(["_MainTex"]) { if let Some(t) = p.shader_textures.get_mut(slot) { t.clear(); } }
                        }
                        if let Some(what) = crate::looks::same_fields(&x, &y).or_else(|| crate::looks::eyes_differ(a, b)) { 
                            if let (Some(p), Some(q)) = (&a.source_material, &b.source_material) {
                                println!("PICK   materials: {} {:?} {:?} | {} {:?} {:?}", p.shader, p.render_queue, p.keywords, q.shader, q.render_queue, q.keywords);
                                let near = |x: &[f32], y: &[f32]| x.iter().zip(y).all(|(x, y)| x == y);
                                for k in p.colors.keys().chain(q.colors.keys()) { let (x, y) = (p.colors.get(k), q.colors.get(k)); if !matches!((x, y), (Some(x), Some(y)) if near(x, y)) { println!("PICK   {k}: {x:?} {y:?}"); } }
                                for k in p.floats.keys().chain(q.floats.keys()) { let (x, y) = (p.floats.get(k), q.floats.get(k)); if x != y { println!("PICK   {k}: {x:?} {y:?}"); } }
                                if p.tex_slots != q.tex_slots || p.tex_wraps != q.tex_wraps { println!("PICK   slots {:?} {:?} | {:?} {:?}", p.tex_slots, p.tex_wraps, q.tex_slots, q.tex_wraps); }
                            }
                            say(&format!("[{what}]"));
                        }
                        for (name, v) in a.source_material.iter().flat_map(|m| m.colors.iter()) { if b.source_material.as_ref().and_then(|m| m.color(name)) != Some(*v) { say(name); } }
                    }
                    compared += 1;
                }
            }
        }
        let _ = std::fs::remove_file(&scratch);
        for v in [&mut first_ms, &mut again_ms] { v.sort_by(f64::total_cmp); }
        let at = |v: &[f64], p: f64| v[((v.len() - 1) as f64 * p) as usize];
        println!("PICK live={shown_live} other_material={other_material} opened_again={refused} compared={compared} wrong={} first read ms p50={:.1} p95={:.1} max={:.1}, again max={:.3}",
            wrong.len(), at(&first_ms, 0.5), at(&first_ms, 0.95), at(&first_ms, 1.), at(&again_ms, 1.));
        assert!(compared > 0 && shown_live > 0, "nothing was compared");
        if reverse { assert!(!wrong.is_empty(), "the comparison cannot tell a kind from another"); } else { assert!(wrong.is_empty(), "{wrong:?}"); }
    }
    /// **A mod's kind on a card opened from another game folder is what an open there shows**: a folder with some of the
    /// list's mods, whose own copy is read; a mod it does not have is refused, and the card is opened for it.
    /// `OK_LIVE_CARDS`, `OK_TEST_GAME_ROOT`. Reverse: `OK_LIVE_REVERSE=1` picks nothing.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn a_mod_kind_of_another_game_folder_is_the_card_opened_there() {
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        set_keep(true);
        let reverse = std::env::var_os("OK_LIVE_REVERSE").is_some();
        let (root, cache) = (crate::test_support::game_path(""), crate::repo_root().join("Saved/AppearanceEditor/cache"));
        let dir = std::env::temp_dir().join(format!("ok-other-game-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("mods")).unwrap();
        let (work, scratch) = (dir.join("work.png"), dir.join("again.png"));
        // Two mods a target, of which the other folder has the first.
        let mut asked: Vec<(&str, String)> = Vec::new();
        for (target, category) in [("eyebrow", 406), ("eyeshadow", 401), ("cheek", 402), ("pupil0", 408), ("nose", 414)] {
            let mods = crate::appearance::live_test_sources(&root, &cache, category);
            let Some((key, zip)) = mods.first() else { continue };
            std::fs::copy(zip, dir.join("mods").join(std::path::Path::new(zip).file_name().unwrap())).unwrap();
            asked.push((target, key.clone()));
            if let Some((key, _)) = mods.iter().rev().find(|(_, z)| z != zip) { asked.push((target, key.clone())); }
        }
        // As the reader has it for a game folder it opens cards of.
        crate::modsindex::prepare_installation(&dir.join("mods"), true).unwrap();
        let there = |zip: &str| dir.join("mods").join(std::path::Path::new(zip).file_name().unwrap()).is_file();
        let (mut compared, mut refused, mut wrong) = (0, 0, Vec::new());
        for card in std::fs::read_to_string(std::env::var("OK_LIVE_CARDS").unwrap()).unwrap().lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()) {
            crate::appearance::live_test_working(&std::fs::read(card).unwrap(), &work).unwrap();
            let bytes = std::fs::read(&work).unwrap();
            let session = open_of(&dir, &work);
            let live = session.live_face.clone().unwrap();
            let mut picks: Vec<(String, String)> = Vec::new();
            for (target, key) in &asked {
                let zip = crate::appearance::live_test_sources(&root, &cache, 0).into_iter().find(|(k, _)| k == key).map(|(_, z)| z).unwrap();
                let place = crate::appearance::live_kind::where_opened(&root, dir.to_str(), &cache, target, key, true);
                assert_eq!(place.is_ok(), there(&zip), "{target} {zip}: {place:?}");
                let Ok((of, own)) = place else { refused += 1; continue };
                assert!(crate::appearance::live_kind::where_opened(&root, dir.to_str(), &cache, target, key, false).is_ok(), "known from now on");
                let kind = crate::appearance::live_kind::read(&of, &cache, target, &own, &live.from).unwrap();
                // A part of a mod that folder lacks is not there without Material Editor's textures: only an open shows her then.
                if live.needs_bare(target) { if let Err(why) = live.read_bare(&dir, &cache, &work, 0) { println!("OTHER {card} {target}: opened again ({why})"); continue; } }
                if !reverse && live.pick(&kind).is_none() { println!("OTHER {card} {target}: opened again"); continue; }
                picks.retain(|(t, _)| t != target);
                picks.push((target.to_string(), key.clone()));
                std::fs::write(&scratch, crate::appearance::live_test_picks(&root, &cache, &bytes, &picks).unwrap()).unwrap();
                let again = open_of(&dir, &scratch);
                let mut mine = open_like(&session);
                let composed = live.recipe().map(|_| crate::encode_png(&live.draw().unwrap()).unwrap());
                live.store(&mut mine, composed.as_deref());
                for at in 0..live.parts().len() { if matches!(live.sort(at), 2 | 3 | 5) { let png = crate::encode_png(&live.draw_thin(at, false).unwrap()).unwrap(); live.store_thin(&mut mine, at, &png); } }
                let pixels = |b: Option<&[u8]>| b.and_then(|b| crate::teximg::load_from_memory(b).ok()).map(|i| i.into_rgba8());
                for part in live.parts() {
                    let a = &mine.parts[part.index];
                    let Some(b) = again.parts.iter().find(|b| b.role == a.role && b.name == a.name && material_of(b) == material_of(a)) else { wrong.push(format!("{target}: {} is gone", a.name)); continue };
                    if pixels(a.png.as_deref()) != pixels(b.png.as_deref()) { wrong.push(format!("{target}: {} picture", a.name)); }
                    for slot in OVER { if pixels(a.shader_textures.get(slot).map(Vec::as_slice)) != pixels(b.shader_textures.get(slot).map(Vec::as_slice)) { wrong.push(format!("{target}: {} {slot}", a.name)); } }
                    if Alpha::opened(a) != Alpha::opened(b) { wrong.push(format!("{target}: {} material", a.name)); }
                }
                compared += 1;
            }
        }
        if let Some(index) = crate::modsindex::installed_cache(&dir.join("mods")) { let _ = std::fs::remove_dir_all(index); }
        let _ = std::fs::remove_dir_all(&dir);
        println!("OTHER compared={compared} refused={refused} wrong={}", wrong.len());
        assert!(compared > 2 && refused > 0);
        if reverse { assert!(!wrong.is_empty()); } else { assert!(wrong.is_empty(), "{wrong:#?}"); }
    }
    /// **An eye overlay, and one eye copied to the other, are the card opened again**: each of KSOX's eye layers laid on and
    /// taken off, then both copies, after another pupil on one side. `OK_LIVE_CARDS`, `OK_TEST_GAME_ROOT`, `OK_LIVE_PNG` (an
    /// overlay). Reverse: `OK_LIVE_REVERSE=1` shows nothing.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT, OK_LIVE_PNG)"]
    fn eye_layers_and_copies_are_the_card_opened_again() {
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        set_keep(true);
        let reverse = std::env::var_os("OK_LIVE_REVERSE").is_some();
        let png = std::path::PathBuf::from(std::env::var("OK_LIVE_PNG").expect("OK_LIVE_PNG"));
        let (root, cache) = (crate::test_support::game_path(""), crate::repo_root().join("Saved/AppearanceEditor/cache"));
        let (work, scratch) = (std::env::temp_dir().join(format!("ok-live-eyes-of-{}.png", std::process::id())), std::env::temp_dir().join(format!("ok-live-eyes-{}.png", std::process::id())));
        let (mut compared, mut wrong, mut moved) = (0, Vec::new(), 0);
        for card in std::fs::read_to_string(std::env::var("OK_LIVE_CARDS").unwrap()).unwrap().lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()) {
            // Twice: as she is, and opened with the lines' overlays on already.
            for laid in [false, true] {
            crate::appearance::live_test_working(&std::fs::read(card).unwrap(), &work).unwrap();
            if laid { for kind in [20, 30, 7] { let b = crate::appearance::live_test_overlay(&std::fs::read(&work).unwrap(), kind, Some(&png)).unwrap(); std::fs::write(&work, b).unwrap(); } }
            let session = open(&work);
            let Some(live) = session.live_face.clone() else { println!("EYES {card}: no live face"); continue };
            let (brows, lines) = (crate::appearance::live_test_items(&root, &cache, 406), crate::appearance::live_test_items(&root, &cache, 412));
            let mut bytes = std::fs::read(&work).unwrap();
            let pupils = crate::appearance::live_test_items(&root, &cache, 408);
            let mut steps: Vec<(String, i64, i32)> = Vec::new();
            for kind in [7, 10, 5] { steps.push(("overlay".into(), kind, 1)); }
            steps.push((format!("pupil0:{}", pupils[pupils.len() / 3].0), 0, 0));
            steps.extend([("copy".into(), 0, 0), ("overlay".into(), 6, 1), ("overlay".into(), 5, 0), (format!("pupil1:{}", pupils[pupils.len() / 2].0), 0, 0), ("copy".into(), 1, 0), ("overlay".into(), 4, 1), ("overlay".into(), 6, 0)]);
            if laid { steps.truncate(1); }
            steps.extend([("overlay".into(), 20, 1), ("overlay".into(), 30, 1), (format!("eyebrow:{}", brows[brows.len() / 3].0), 0, 0), ("overlay".into(), 20, 0), (format!("eyebrow:{}", brows[brows.len() / 2].0), 0, 0),
                ("overlay".into(), 30, 0), ("overlay".into(), 20, 1),
                // (most cards' eye lines are under Material Editor's: another kind takes that off)
                (format!("eyeline_up:{}", lines[lines.len() / 3].0), 0, 0), ("overlay".into(), 30, 1), (format!("eyeline_up:{}", lines[lines.len() / 2].0), 0, 0), ("overlay".into(), 30, 0), ("overlay".into(), 30, 1)]);
            for (step, n, on) in steps {
                let said = if let Some((target, key)) = step.split_once(':') {
                    bytes = crate::appearance::live_test_picks(&root, &cache, &bytes, &[(target.into(), key.into())]).unwrap();
                    if live.needs_bare(target) { live.read_bare(&root, &cache, &work, 0).unwrap(); }
                    let kind = crate::appearance::live_kind::read(&root, &cache, target, key, &live.from).unwrap();
                    if reverse { Some(0) } else { live.pick(&kind) }
                } else if step == "copy" {
                    bytes = crate::appearance::live_test_eye_copy(&bytes, n as usize).unwrap();
                    if reverse { Some(0) } else { live.copy_eye(n as usize) }
                } else {
                    bytes = crate::appearance::live_test_overlay(&bytes, n, (on == 1).then_some(png.as_path())).unwrap();
                    std::fs::write(&scratch, &bytes).unwrap();
                    let kind = crate::appearance::live_kind::read(&root, &cache, "overlays:0", &scratch.to_string_lossy(), &live.from).unwrap();
                    if reverse { Some(0) } else { live.pick(&kind) }
                };
                let Some(bits) = said else { wrong.push(format!("{step} {n}: not live")); println!("EYES {card} {step} {n}: opened again"); continue };
                moved += i32::from(bits != 0);
                std::fs::write(&scratch, &bytes).unwrap();
                let again = open(&scratch);
                let mut mine = open_like(&session);
                let composed = live.recipe().map(|_| crate::encode_png(&live.draw().unwrap()).unwrap());
                live.store(&mut mine, composed.as_deref());
                for at in 0..live.parts().len() { if matches!(live.sort(at), 2 | 3 | 5) { let t = std::time::Instant::now(); let drawn = live.draw_thin(at, false).unwrap(); println!("EYES draw {} {:.1} ms", live.part(at).unwrap().name, t.elapsed().as_secs_f64() * 1000.); let png = crate::encode_png(&drawn).unwrap(); live.store_thin(&mut mine, at, &png); } }
                let pixels = |b: Option<&[u8]>| b.and_then(|b| crate::teximg::load_from_memory(b).ok()).map(|i| i.into_rgba8());
                if let Some(dir) = std::env::var_os("OK_LIVE_DUMP") {
                    for p in again.parts.iter().filter(|p| crate::clothes_texture::ksox_line_kind(&p.name).is_some()) {
                        if let Some(i) = pixels(p.png.as_deref()) { i.save(std::path::Path::new(&dir).join(format!("{}-{laid}-{compared}-{}{n}-{on}.png", p.name, step.split(':').next().unwrap()))).unwrap(); }
                    }
                }
                for (a, b) in mine.parts.iter().zip(&again.parts).filter(|(a, _)| is_face(a) || a.role == "head" && Tint::of(&a.name).is_some()) {
                    if Alpha::of(b).is_some() {
                        println!("EYES {step} {n} {on} verdict {:?} {:?}", Alpha::opened(a), Alpha::opened(b));
                        if Alpha::opened(a) != Alpha::opened(b) { wrong.push(format!("{step} {n} {}: how opaque it is", a.name)); }
                    }
                    if a.name != b.name || pixels(a.png.as_deref()) != pixels(b.png.as_deref()) || crate::looks::eyes_differ(a, b).is_some() || a.runtime_textures.get("_MainTex") != b.runtime_textures.get("_MainTex") {
                        println!("EYES sampling {:?} {:?}", a.runtime_textures.get("_MainTex"), b.runtime_textures.get("_MainTex"));
                        let at = pixels(a.png.as_deref()).zip(pixels(b.png.as_deref())).map(|(x, y)| (x.dimensions(), y.dimensions(), x.pixels().zip(y.pixels()).filter(|(p, q)| p != q).count(), x.pixels().zip(y.pixels()).find(|(p, q)| p != q).map(|(p, q)| (p.0, q.0))));
                        println!("EYES {card} {step} {n} {on}: {} DIFFERS (bits {bits}) {at:?} {:?} name {}", a.name, crate::looks::eyes_differ(a, b), b.name);
                        wrong.push(format!("{step} {n} {}", a.name));
                    }
                }
                compared += 1;
            }
            }
        }
        for f in [&work, &scratch] { let _ = std::fs::remove_file(f); }
        println!("EYES compared={compared} moved={moved} wrong={}", wrong.len());
        assert!(compared > 0);
        if reverse { assert!(!wrong.is_empty(), "the comparison cannot tell one eye from another"); } else { assert!(moved > 0 && wrong.is_empty(), "{wrong:?}"); }
    }
    /// Material Editor's copies of an iris are parts with one picture between them, all drawn at once the first time. With
    /// `OK_LIVE_REVERSE` each whole drawing is work of the pool, as it was: then they wait for each other for ever.
    #[test]
    fn parts_with_one_iris_draw_at_the_same_time() {
        let source = crate::encode_png(&image::RgbaImage::from_fn(256, 256, |x, y| image::Rgba([x as u8, y as u8, 90, 255]))).unwrap();
        let reverse = std::env::var_os("OK_LIVE_REVERSE").is_some();
        let values = Arc::new(Values::of(&CardInfo::default()));
        let (say, hear) = std::sync::mpsc::channel();
        for _ in 0..400 {
            let iris = Arc::new(Thin { picture: Picture::Iris(Box::new(IrisPicture { source: Arc::new(source.clone()), gradient: None, highlights: [None, None], linear: false, under: None, over: None, limit: 2, laid: Default::default(), made: Default::default() })),
                tint: Tint::Iris(0), texture: true, color: false, edited: false, by: None, cover: None });
            // Between them parts of one colour: their threads are free to take pieces of the iris being made, which is when
            // its own thread has to wait.
            for at in 0..12 {
                let brow = Thin { picture: Picture::Tinted { source: source.clone(), decoded: Default::default() }, tint: Tint::Eyebrow, texture: true, color: false, edited: false, by: None, cover: None };
                let (iris, values, say) = (if at % 3 == 0 { iris.clone() } else { Arc::new(brow) }, values.clone(), say.clone());
                std::thread::spawn(move || {
                    let draw = || iris.draw(&values, None, None, false).map(|_| ());
                    let _ = say.send(if reverse { step(draw) } else { draw() });
                });
            }
            for _ in 0..12 { assert_eq!(hear.recv_timeout(std::time::Duration::from_secs(20)).expect("a drawing never came back"), Ok(())); }
        }
    }
    fn open_like(s: &OkSession) -> OkSession { OkSession::from_preview_bytes(&s.to_preview_bytes().unwrap()).unwrap() }
}
