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
use std::{collections::VecDeque, sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex}};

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

/// Another kind of makeup picked from the list, as its row draws it (`appearance/live_kind.rs` reads it).
pub(crate) struct Kind { pub target: String, pub what: What }
pub(crate) enum What {
    /// A texture of the composite (`LAYERS`); None: the row draws none.
    Layer(usize, Arc<Option<crate::clothes_gpu::Texture>>),
    /// A texture of the face's draw material: 0 the lip (`_overtex1`), 1 the eyeshadow (`_overtex3`).
    Over(usize, Option<Arc<Over>>),
    /// The eyebrow, the lower eye line, or the upper one and its shadow.
    Thin(Vec<Option<Arc<Thin>>>),
    /// A position preset: horizontal, vertical, turn, size.
    Place([f32; 4]),
    /// The skin overlays of the card and outfit now: under the composite (KSOX kind 4) and over it (2).
    Overlays([Option<Vec<u8>>; 2]),
}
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
pub(crate) struct Over { pub png: Vec<u8>, pub settings: [i32; 5] }
impl Kind {
    pub fn bytes(&self) -> usize {
        1024 + match &self.what {
            What::Layer(_, t) => t.as_ref().as_ref().map_or(0, |t| t.data.len()),
            What::Over(_, o) => o.as_ref().map_or(0, |o| o.png.len()),
            What::Thin(all) => all.iter().flatten().map(|t| t.source().map_or(0, <[u8]>::len) * 8).sum(),
            What::Place(_) => 0,
            What::Overlays(all) => all.iter().flatten().map(Vec::len).sum(),
        }
    }
}
const OVER: [&str; 2] = ["_overtex1", "_overtex3"];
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
        Some(Recipe { inputs: Mutex::new(Inputs::Read { shader, textures: Box::new(textures) }), constants, forge_head, size, quality, over, over_samples: Default::default(), skin_in_source, layer_st, bare: None, marks: [None; 2] })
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
            let sampled = over.and_then(|over| once(samples, || step(|| crate::clothes_texture::OverlaySamples::new(over, image.dimensions()))).as_ref());
            let sampled = sampled.is_some_and(|s| step(|| s.over(&mut image)));
            if std::env::var_os("OK_LIVE_FACE_PROFILE").is_some() {
                let line = format!("ok-extract: LIVEFACE draw gpu={gpu:.2} ms overlay={:.2} ms sampled={sampled}", began.elapsed().as_secs_f64() * 1000. - gpu);
                crate::ok_log!("{line}"); println!("{line}");
            }
            if sampled { return Ok(image); }
            if let Some(over) = over { step(|| crate::clothes_texture::composite_overlay_rgba(&mut image, over, true, true)).ok_or("the face overlay is empty")?; }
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
struct Left { picture: (usize, u32, u32), digest: u64, values: Values, recipe: Option<Arc<Recipe>>, outfit_makeup: bool, from: From,
    /// Material Editor's textures on the head: material and property.
    edited: Vec<(String, String)> }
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
    let left = Left { picture: picture(png), digest: card.source_digest, values: Values::of(card), recipe: recipe.map(Arc::new), outfit_makeup: card.outfit_makeup, from: From { head: card.head_id, kk: crate::card::marker_is_kk(&card.marker).then(|| game.to_owned()) },
        edited: card.me_tex.keys().filter(|k| k.0 == 4).map(|k| (k.3.to_ascii_lowercase(), k.4.trim_start_matches('_').to_ascii_lowercase())).collect() };
    let mut all = LEFT.lock().unwrap_or_else(|e| e.into_inner());
    all.retain(|l| l.picture != left.picture);
    while all.len() >= KEPT_OPENS { all.pop_front(); }
    all.push_back(left);
}

/// A part of the face with colours of its own: the eyebrow, the eye lines and the eye line's shadow, which takes the
/// skin's (each one card colour, `head_body.rs` `head_detail_source_spec`); the eye whites; the iris of one side (0 left,
/// 1 right, as the card counts them), whose material holds the highlights.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tint { Eyebrow, Eyeline, Skin, White, Iris(usize) }
/// What a key moves of such a part (`Part::moved`).
#[derive(Clone, Copy, PartialEq)]
enum Change { Tinted, Texture, Highlight(usize), HighlightPlace(usize, usize), Place }
impl Tint {
    fn of(name: &str) -> Option<Self> {
        let name = name.to_ascii_lowercase();
        if name.contains("hitomi") { return Some(if !name.contains("02") { Tint::White } else { Tint::Iris(usize::from(name.contains("_r"))) }); }
        if name.contains("mayuge") { Some(Tint::Eyebrow) } else if !name.contains("eyeline") { None }
        else if name.ends_with("_kage") { Some(Tint::Skin) } else { Some(Tint::Eyeline) }
    }
    fn change(self, key: &str) -> Option<Change> {
        let name = key.strip_prefix("face.").unwrap_or(key);
        match self {
            Tint::Eyebrow => name.starts_with("eyebrowColor.").then_some(Change::Tinted),
            Tint::Eyeline => name.starts_with("eyelineColor.").then_some(Change::Tinted),
            Tint::Skin => key.starts_with("body.skinMainColor.").then_some(Change::Tinted),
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
    /// As the open writes it: the alpha is the texture's, never the colour's.
    fn color(self, values: &Values) -> [f32; 4] {
        let c = match self { Tint::Eyebrow => values.eyebrow, Tint::Eyeline => values.eyeline, Tint::Skin => values.skin, Tint::White | Tint::Iris(_) => [1.; 4] };
        [c[0], c[1], c[2], 1.]
    }
}
/// How an open made such a part's picture: what it was before the card's colours were laid in.
enum Picture {
    Tinted { source: Vec<u8>, decoded: std::sync::OnceLock<Option<image::RgbaImage>> },
    White { source: Vec<u8>, linear: bool, flip: bool, size: u32, made: std::sync::OnceLock<Option<crate::WhiteBake>> },
    Iris(Box<IrisPicture>),
}
struct IrisPicture { source: Vec<u8>, gradient: Option<Vec<u8>>, highlights: [Option<Vec<u8>>; 2], linear: bool,
    /// KSOX's overlay over the drawn iris.
    over: Option<Vec<u8>>, made: std::sync::OnceLock<Option<(crate::IrisBake, Option<image::RgbaImage>)>> }
pub(crate) struct Thin { picture: Picture, tint: Tint,
    /// Which of the two the card's colour is in: the texture, the material's `_Color`, both, or (Material Editor's) neither.
    texture: bool, color: bool,
    /// Material Editor's picture: picking another kind takes that away, and what is under it only an open knows.
    edited: bool }
impl Thin {
    /// A picked kind's picture; where the colour goes is the part's own (`LiveFace::pick`).
    pub fn picture(source: Vec<u8>) -> Self { Thin { picture: Picture::Tinted { source, decoded: Default::default() }, tint: Tint::Skin, texture: false, color: false, edited: false } }
    /// The bytes of a picture one colour is laid over; None: an eye's, made of several.
    fn source(&self) -> Option<&[u8]> { match &self.picture { Picture::Tinted { source, .. } => Some(source), _ => None } }
    fn draw(&self, values: &Values, picked: Option<&Thin>) -> Result<image::RgbaImage, String> {
        let broken = "the part's texture does not decode";
        Ok(match &picked.unwrap_or(self).picture {
            Picture::Tinted { source, decoded } => {
                let mut image = once(decoded, || Some(crate::teximg::load_from_memory(source).ok()?.into_rgba8())).clone().ok_or(broken)?;
                if let Some(factors) = self.texture.then(|| crate::unity::tint_factors(self.tint.color(values))).flatten() { step(|| crate::unity::tint_rgba(&mut image, factors)); }
                image
            }
            Picture::White { source, linear, flip, size, made } =>
                once(made, || crate::WhiteBake::new(source, *linear, *size, *flip)).as_ref().ok_or(broken)?.draw(values.white, values.white_sub),
            Picture::Iris(iris) => {
                let Tint::Iris(side) = self.tint else { return Err("an iris of no side".into()) };
                let (bake, over) = once(&iris.made, || {
                    let bake = step(|| crate::IrisBake::new(&iris.source, iris.gradient.as_deref(), iris.highlights[0].as_deref(), iris.highlights[1].as_deref(), iris.linear))?;
                    let over = match &iris.over { Some(png) => Some(crate::teximg::load_from_memory(png).ok()?.into_rgba8()), None => None };
                    Some((bake, over))
                }).as_ref().ok_or(broken)?;
                let mut image = step(|| bake.draw(&values.pupils[side], values.highlights, values.highlight_places.map(|p| p[1])));
                if let Some(over) = over { step(|| crate::clothes_texture::composite_overlay_rgba(&mut image, over, true, true)).ok_or("the iris overlay is empty")?; }
                image
            }
        })
    }
    fn baked_highlight(&self, at: usize) -> bool { matches!(&self.picture, Picture::Iris(iris) if iris.highlights[at].is_some()) }
}
static LEFT_THIN: Mutex<VecDeque<((usize, u32, u32), Arc<Thin>)>> = Mutex::new(VecDeque::new());
/// `drawn`: the picture an open gave part `name`, made from `source`.
pub(crate) fn leave_thin(drawn: &[u8], source: &[u8], name: &str, texture: bool, color: bool, edited: bool) {
    let Some(tint) = Tint::of(name).filter(|_| keeping()) else { return };
    leave_part(drawn, Thin { picture: Picture::Tinted { source: source.to_vec(), decoded: Default::default() }, tint, texture, color, edited });
}
/// The eye white `drawn` from `source` (`bake_eye_white_create_rt`).
pub(crate) fn leave_white(drawn: &[u8], source: &[u8], name: &str, linear: bool, flip: bool) {
    let Some(tint) = Tint::of(name).filter(|t| keeping() && *t == Tint::White) else { return };
    let size = if crate::character_hi_poly() { 512 } else { 256 };
    leave_part(drawn, Thin { picture: Picture::White { source: source.to_vec(), linear, flip, size, made: Default::default() }, tint, texture: true, color: false, edited: false });
}
/// The iris `drawn` from `source` (`bake_iris_with_space`), `over` laid on it.
pub(crate) fn leave_iris(drawn: &[u8], source: &[u8], name: &str, gradient: Option<&[u8]>, highlights: [Option<&[u8]>; 2], linear: bool, over: Option<&[u8]>) {
    let Some(tint) = Tint::of(name).filter(|t| keeping() && matches!(t, Tint::Iris(_))) else { return };
    let own = |b: Option<&[u8]>| b.map(<[u8]>::to_vec);
    leave_part(drawn, Thin { picture: Picture::Iris(Box::new(IrisPicture { source: source.to_vec(), gradient: own(gradient), highlights: highlights.map(own),
        linear, over: own(over), made: Default::default() })), tint, texture: true, color: false, edited: false });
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
struct Part { index: usize, name: String, texture: bool, tint: Option<Tint>, thin: Option<Arc<Thin>>, flows: [bool; 5],
    /// An iris the look moves (`IrisRuntime`), and one whose material draws the highlights (`EyeDraw`).
    looks: bool, highlights: bool,
    /// Its texture waits to be drawn again (`take_moved`).
    moved: AtomicBool }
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
    fn values(&self, values: &Values) -> Vec<(&'static str, [f32; 4], bool, bool)> {
        match self.tint {
            Some(Tint::Iris(_)) => return vec![("_overcolor1", values.highlights[0], true, self.flows[0]), ("_overcolor2", values.highlights[1], true, self.flows[1])],
            Some(Tint::White) => return Vec::new(),
            Some(tint) => return vec![("_Color", tint.color(values), true, self.flows[0])],
            None => {}
        }
        values.material().into_iter().zip(self.flows).map(|((name, value, colour), flows)| (name, value, colour, flows)).collect()
    }
}
/// One shown character's face, as the sliders have it.
pub struct LiveFace { values: Mutex<Values>, opened: Values, recipe: Option<Arc<Recipe>>, parts: Vec<Part>, outfit_makeup: bool,
    picked: Mutex<Picked>, pub from: From, edited: Vec<(String, String)> }
/// The kinds picked since the open.
#[derive(Clone, Default)]
struct Picked { layers: Layers, over: [Option<Option<Arc<Over>>>; 2], thin: std::collections::BTreeMap<usize, Arc<Thin>>, overlays: Option<Arc<Overlays>> }

fn is_face(part: &crate::session::SessionPart) -> bool {
    let name = part.name.to_ascii_lowercase();
    part.role == "head" && (name == "cf_o_face" || name.starts_with("cf_o_face_material_layer_"))
}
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
        Part { index: *index, name: part.name.to_ascii_lowercase(), texture: part.png.as_deref().map(picture) == Some(left.picture), tint: None, thin: None, flows, looks: false, highlights: false, moved: AtomicBool::new(false) }
    }).chain(session.parts.iter().enumerate().filter(|(_, p)| p.role == "head").filter_map(|(index, part)| {
        let tint = Tint::of(&part.name)?;
        let thin = part.png.as_deref().map(picture).and_then(|mine| LEFT_THIN.lock().unwrap_or_else(|e| e.into_inner()).iter()
            .find(|(p, t)| *p == mine && t.tint == tint).map(|(_, t)| t.clone()));
        // The eye line's shadow mostly has no texture at all: its colour is the material's, and only that.
        let thin = thin.or_else(|| {
            let color = tint.color(&left.values);
            (part.png.is_none() && !matches!(tint, Tint::White | Tint::Iris(_)) && color != [1.; 4] && part.source_material.as_ref().and_then(|m| m.color("_Color")) == Some(color))
                .then(|| Arc::new(Thin { picture: Picture::Tinted { source: Vec::new(), decoded: Default::default() }, tint, texture: false, color: true, edited: false }))
        });
        let flows = thin.as_ref().is_some_and(|t| t.color) && part.source_material.as_ref().and_then(|m| m.color("_Color")) == Some(tint.color(&left.values));
        let mut flows = [flows; 5];
        if let (Tint::Iris(_), Some(eye)) = (tint, &part.eye_draw) {
            let key = (left.digest, part.name.to_ascii_lowercase());
            let mine = LEFT_HIGHLIGHTS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(k, _)| *k == key).map_or([false; 2], |(_, m)| *m);
            for at in 0..2 { flows[at] = mine[at] && eye.colors[at] == left.values.highlights[at]; }
            if !(flows[0] && flows[1]) { crate::ok_log!("ok-extract: LIVEFACE highlights of {} are not all the card's: {mine:?} drawn={:?} card={:?}", part.name, eye.colors, left.values.highlights); }
        }
        Some(Part { index, name: part.name.to_ascii_lowercase(), texture: false, tint: Some(tint), thin, flows, looks: part.iris_runtime.is_some(), highlights: part.eye_draw.is_some(), moved: AtomicBool::new(false) })
    })).collect::<Vec<_>>();
    // Which part's own texture is known (its number), and which could not be: the sliders of those open the card again.
    crate::ok_log!("ok-extract: LIVEFACE parts {}", parts.iter().map(|p| format!("{}:{}{}", p.index, session.parts[p.index].name.trim_start_matches("cf_O"),
        if p.texture { "=face" } else { match &p.thin { None => "=unknown", Some(t) if t.texture => "=own", _ => "=colour" } })).collect::<Vec<_>>().join(" "));
    crate::ok_log!("ok-extract: LIVEFACE kept parts={} texture={} flows={:?} outfit_makeup={}", parts.len(),
        if left.recipe.is_some() { "composited" } else { "material editor" }, parts.first().map(|p| p.flows), left.outfit_makeup);
    session.live_face = Some(Arc::new(LiveFace { values: Mutex::new(left.values.clone()), opened: left.values, recipe: left.recipe, parts,
        outfit_makeup: left.outfit_makeup, picked: Default::default(), from: left.from, edited: left.edited }));
}

impl LiveFace {
    /// Bit 0: the face's texture is to be drawn again, bit 1: the materials' values moved, bit 2: textures of single parts (`take_moved` says which),
    /// bit 3: the irises' or highlights' places (`place_eyes`), 0: this card shows no difference
    /// (opened again it would look the same). None: not a value this can show.
    pub fn set(&self, key: &str, value: f32) -> Option<i32> {
        if !value.is_finite() { return None; }
        let mut values = self.values.lock().unwrap_or_else(|e| e.into_inner());
        let (field, moves) = values.field(key)?;
        if key.starts_with("body.") && self.recipe.as_ref().is_some_and(|r| r.skin_in_source) { return None; }
        let own = self.parts.iter().try_fold(0, |bits, p| Some(bits | p.moved(key).ok()?))?;
        // Eyes this open knows nothing of (a head without them, or with parts named otherwise).
        if moves == Moves::Parts && !self.parts.iter().any(|p| p.tint.is_some_and(|t| t.change(key).is_some())) { return None; }
        *field = value;
        // The outfit wears a makeup of its own: the base makeup is written to the card and not seen in these clothes.
        if self.outfit_makeup && key.starts_with("face.baseMakeup.") {
            let (now, opened) = (&mut *values, &self.opened);
            (now.paint_colors, now.paint_layouts, now.cheek, now.lip, now.eyeshadow) =
                (opened.paint_colors, opened.paint_layouts, opened.cheek, opened.lip, opened.eyeshadow);
            return Some(0);
        }
        Some(own | match moves { Moves::Texture => i32::from(self.recipe.is_some()), Moves::Material => 2, Moves::Parts => 0 })
    }
    /// Whether part `at`'s own texture is to be drawn again since this was last asked.
    fn take_moved(&self, at: usize) -> bool { self.parts.get(at).is_some_and(|p| p.moved.swap(false, Ordering::Relaxed)) }
    /// The irises' place and size and the highlights' places, into the session: its next look draws them (the look itself
    /// stays where it is).
    pub fn place_eyes(&self, session: &mut OkSession) {
        let values = self.values.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for at in self.parts.iter().filter(|p| matches!(p.tint, Some(Tint::Iris(_)))) {
            let Some(part) = session.parts.get_mut(at.index) else { continue };
            if let Some(eye) = part.eye_draw.as_mut() { eye.offsets = crate::eye_gaze::highlight_offsets(values.highlight_places); }
            if let Some(iris) = part.iris_runtime.as_mut() {
                iris.place(values.pupil_place);
                // A dance's small pupils scale the card's size, which this now is.
                for (index, size) in &mut session.face_runtime.iris_base_settings { if *index == at.index { *size = [iris.settings[12], iris.settings[13]]; } }
            }
        }
    }
    /// Whether picking `target` would also take something of Material Editor's off the head: the same rows as
    /// `appearance.rs` `clear_material_conflicts_value`. What is under it, only an open knows.
    fn clears_an_edit(&self, target: &str) -> bool {
        let on = |material: &str| match target {
            "eyebrow" => material.contains("mayuge") || material.contains("eyebrow"),
            "eyeline_up" => material.contains("eyeline") && !material.contains("down") && !material.contains("_low"),
            "eyeline_down" => material.contains("eyeline") && (material.contains("down") || material.contains("_low")),
            _ => material.contains("face") || target == "mole" && material.contains("mole"),
        };
        self.edited.iter().any(|(material, property)| on(material) && matches!(property.as_str(), "maintex" | "overtex" | "overtex2"))
    }
    /// The number a live key stands at.
    pub fn value(&self, key: &str) -> Option<f32> { self.values.lock().unwrap_or_else(|e| e.into_inner()).field(key).map(|(v, _)| *v) }
    /// Another kind picked. As `set` answers, and bit 4: the lip's texture, bit 5: the eyeshadow's, bit 6: the thin parts'
    /// textures even where no colour is in them. None: opened again is the only way to see it.
    pub fn pick(&self, kind: &Kind) -> Option<i32> {
        if let What::Place(values) = &kind.what {
            let prefix = match kind.target.as_str() { "mole_layout" => "face.moleLayout".to_string(),
                other => format!("face.baseMakeup.paintLayout.{}", other.strip_prefix("facepaint_layout")?) };
            return values.iter().enumerate().try_fold(0, |all, (axis, v)| Some(all | self.set(&format!("{prefix}.{axis}"), *v)?));
        }
        if !matches!(kind.what, What::Overlays(_)) && self.clears_an_edit(&kind.target) { return None; }
        let mut picked = self.picked.lock().unwrap_or_else(|e| e.into_inner());
        match &kind.what {
            What::Layer(at, layer) => { self.recipe.as_ref()?; picked.layers[*at] = Some(layer.clone()); Some(1) }
            What::Over(at, over) => {
                // Material Editor's own texture stays over whatever the card picks.
                let name = OVER[*at].trim_start_matches('_');
                if self.edited.iter().any(|(material, property)| material.contains("face") && property == name) { return Some(0); }
                picked.over[*at] = Some(over.clone());
                Some(16 << at)
            }
            What::Thin(pictures) => {
                let mut next = Vec::new();
                for (at, part) in self.parts.iter().enumerate() {
                    let (Some(tint), low) = (part.tint, part.name.contains("low")) else { continue };
                    let picture = match (kind.target.as_str(), tint, low) {
                        ("eyebrow", Tint::Eyebrow, _) | ("eyeline_down", Tint::Eyeline, true) | ("eyeline_up", Tint::Eyeline, false) => pictures.first()?,
                        ("eyeline_up", Tint::Skin, false) => pictures.get(1)?,
                        _ => continue,
                    };
                    let thin = part.thin.as_ref()?;
                    if thin.edited { return None; }
                    match picture {
                        Some(picture) if thin.source().is_some_and(|s| !s.is_empty()) => next.push((at, picture.clone())),
                        None if thin.source().is_some_and(<[u8]>::is_empty) => {}
                        _ => return None,
                    }
                }
                if next.is_empty() { return None; }
                picked.thin.extend(next);
                Some(64)
            }
            What::Place(_) => None,
            What::Overlays(png) => {
                let Some(recipe) = &self.recipe else { return Some(0) };	// Material Editor's picture is drawn over the whole of it
                let marks = png.each_ref().map(|p| mark(p.as_deref()));
                if marks == picked.overlays.as_ref().map_or(recipe.marks, |o| o.png.each_ref().map(|p| mark(p.as_deref()))) { return Some(0); }
                if recipe.bare.is_none() || recipe.skin_in_source { return None; }
                picked.overlays = Some(Arc::new(Overlays { png: png.clone(), main: Default::default(), over: Default::default(), samples: Default::default() }));
                Some(1)
            }
        }
    }
    /// The texture of face part `at` alone (an eyebrow, an eye line).
    fn draw_thin(&self, at: usize) -> Result<image::RgbaImage, String> {
        let values = self.values.lock().unwrap_or_else(|e| e.into_inner()).clone();
        // Taken out first: a guard among the arguments lives until the drawing ends, and a pool thread that waits inside it
        // (the tint is parallel) takes up the next part's drawing, which then waits for the guard this same thread holds.
        let picked = self.picked.lock().unwrap_or_else(|e| e.into_inner()).thin.get(&at).cloned();
        self.parts.get(at).and_then(|p| p.thin.as_ref()).ok_or("this part has no texture of its own")?.draw(&values, picked.as_deref())
    }
    fn store_thin(&self, session: &mut OkSession, at: usize, png: &[u8]) {
        let Some(part) = self.parts.get(at).and_then(|p| session.parts.get_mut(p.index)) else { return };
        if let Some(main) = part.shader_textures.get_mut("_MainTex") { *main = png.to_vec(); }
        part.png = Some(png.to_vec());
    }
    pub fn draw(&self) -> Result<image::RgbaImage, String> {
        let values = self.values.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let (layers, overlays) = { let picked = self.picked.lock().unwrap_or_else(|e| e.into_inner()); (picked.layers.clone(), picked.overlays.clone()) };
        self.recipe.as_ref().ok_or("this face is not composited")?.draw(&values, &layers, overlays.as_ref())
    }
    /// The lip's (0) or the eyeshadow's (1) picked texture. None: not picked; Some(None): one that draws nothing.
    fn over(&self, at: usize) -> Option<Option<Arc<Over>>> { self.picked.lock().unwrap_or_else(|e| e.into_inner()).over.get(at)?.clone() }
    /// The session keeps what is shown, for whatever is built from it later.
    pub fn store(&self, session: &mut OkSession, png: Option<&[u8]>) {
        let values = self.values.lock().unwrap_or_else(|e| e.into_inner()).clone();
        for face in &self.parts {
            let Some(part) = session.parts.get_mut(face.index) else { continue };
            for at in 0..OVER.len() {
                let (false, Some(over)) = (face.tint.is_some(), self.over(at)) else { continue };
                part.shader_textures.remove(OVER[at]);
                part.runtime_textures.remove(OVER[at]);
                if let Some(over) = over {
                    part.shader_textures.insert(OVER[at].into(), over.png.clone());
                    part.runtime_textures.insert(OVER[at].into(), over.settings);
                }
            }
            if let Some(Tint::Iris(_)) = face.tint {
                if let Some(eye) = part.eye_draw.as_mut() { for at in 0..2 { if face.flows[at] { eye.colors[at] = values.highlights[at]; } } }
                continue;
            }
            if let Some(mat) = part.source_material.as_mut() {
                for (name, value, colour, _) in face.values(&values).into_iter().filter(|v| v.3) {
                    if colour { mat.colors.retain(|k, _| !k.eq_ignore_ascii_case(name)); mat.colors.insert(name.into(), value); }
                    else { mat.floats.retain(|k, _| !k.eq_ignore_ascii_case(name)); mat.floats.insert(name.into(), value[0]); }
                }
            }
            if let Some(png) = png.filter(|_| face.texture) {
                if let Some(main) = part.shader_textures.get_mut("_MainTex") { *main = png.to_vec(); }
                part.png = Some(png.to_vec());
            }
        }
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
        face(h).and_then(|f| f.recipe.as_ref()).map_or(0, |r| r.size as i32)
    }
    /// The face texture with the values as they are: BGRA, top row first, as the open's PNG decodes. `width`/`height`
    /// `part`: -1 the face's, else the one of that face part alone (`ok_live_face_part` says which have one).
    /// can exceed `ok_live_face_size` (an overlay finer than the base). `take` is called once with the pixels.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_draw(h: *const c_void, part: i32, png: i32,
        take: Option<unsafe extern "C" fn(*mut c_void, *const u8, i64, i32, i32)>, user: *mut c_void) -> i32 {
        let (Some(live), Some(take)) = (face(h), take) else { return -1 };
        let draw = || if part < 0 { live.draw() } else { live.draw_thin(part as usize) };
        let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(draw)).unwrap_or_else(|_| Err("the composite panicked".into()));
        match drawn {
            Ok(image) => {
                let (w, h) = (image.width() as i32, image.height() as i32);
                let bytes = if png != 0 { match step(|| crate::encode_png(&image)) { Some(b) => b, None => return -1 } }
                    else { let mut b = image.into_raw(); for p in b.chunks_exact_mut(4) { p.swap(0, 2); } b };
                take(user, bytes.as_ptr(), bytes.len() as i64, w, h);
                0
            }
            Err(error) => { crate::ok_log!("ok-extract: LIVEFACE draw failed: {error}"); -1 }
        }
    }
    /// The session part number `i` of the face is drawn on; -1 past the last. `texture`: 1 it draws the composite, 2 a
    /// texture of its own that a colour is in, 3 one of its own no colour is in (only another kind changes it), 4 a thin part with neither, 0 the face
    /// without the composite, 5 as 2 for an eye's white or iris (mipped as the game's render targets are).
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_part(h: *const c_void, i: i32, texture: *mut i32) -> i32 {
        let Some(part) = face(h).and_then(|f| f.parts.get(usize::try_from(i).ok()?)) else { return -1 };
        if let Some(t) = texture.as_mut() { let thin = part.thin.as_ref();
            *t = if part.texture { 1 } else if thin.is_some_and(|t| t.texture) { if matches!(part.tint, Some(Tint::White | Tint::Iris(_))) { 5 } else { 2 } } else if thin.is_some_and(|t| t.source().is_some_and(|s| !s.is_empty())) { 3 } else if part.tint.is_some() { 4 } else { 0 }; }
        part.index as i32
    }
    /// The `value`th material value of face part `i` (`name`: 32 bytes): 1 a colour as authored (sRGB), 0 a number,
    /// -1 past the last, -2 one this card's slider does not reach.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_material(h: *const c_void, i: i32, value: i32, name: *mut c_char, out: *mut f32) -> i32 {
        let Some(live) = face(h) else { return -1 };
        let (Some(part), Ok(at)) = (usize::try_from(i).ok().and_then(|i| live.parts.get(i)), usize::try_from(value)) else { return -1 };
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
    #[no_mangle] pub unsafe extern "C" fn ok_live_kind_read(h: *const c_void, root: *const c_char, cache: *const c_char, target: *const c_char, key: *const c_char,
        wait: i32, err: *mut c_char, cap: i32) -> *mut c_void {
        let (Some(live), Some(root), Some(cache), Some(target), Some(key)) = (face(h), crate::ffi::cstr_opt(root), crate::ffi::cstr_opt(cache), crate::ffi::cstr_opt(target),
            (!key.is_null()).then(|| std::ffi::CStr::from_ptr(key).to_string_lossy().into_owned())) else { return std::ptr::null_mut() };
        let (root, cache) = (std::path::Path::new(&root), std::path::Path::new(&cache));
        if wait == 0 { return crate::appearance::live_kind::read_already(root, &target, &key, &live.from).map_or(std::ptr::null_mut(), |k| Arc::into_raw(k) as *mut c_void); }
        let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::appearance::live_kind::read(root, cache, &target, &key, &live.from)))
            .unwrap_or_else(|_| Err("reading the kind panicked".into()));
        match read { Ok(kind) => Arc::into_raw(kind) as *mut c_void, Err(error) => { crate::ffi::write_err(err, cap, &error); std::ptr::null_mut() } }
    }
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
    /// The picked lip (0) or eyeshadow (1) texture: its PNG to `take` and its sampling (filter, wrap u, wrap v, sRGB, mip
    /// policy); 1, or 0 when the picked one draws nothing, or -1 when none was picked.
    #[no_mangle] pub unsafe extern "C" fn ok_live_face_over(h: *const c_void, at: i32, settings: *mut i32,
        take: Option<unsafe extern "C" fn(*mut c_void, *const u8, i64, i32, i32)>, user: *mut c_void) -> i32 {
        let (Some(live), Some(take)) = (face(h), take) else { return -1 };
        match live.over(at as usize) {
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

    fn open(card: &std::path::Path) -> OkSession {
        let (g, p) = (std::ffi::CString::new(crate::test_support::game_path("").to_string_lossy().as_ref()).unwrap(),
            std::ffi::CString::new(card.to_string_lossy().as_ref()).unwrap());
        let (mut out, mut err) = (std::ptr::null_mut(), vec![0i8; 2048]);
        let state = unsafe { crate::ffi::session_open(g.as_ptr(), p.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
        assert!(state == 0 && !out.is_null(), "{}: {}", card.display(), unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
        *unsafe { Box::from_raw(out) }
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
                let drawn = live.recipe.as_ref().map(|_| live.draw().unwrap());
                if let Some(drawn) = &drawn {
                    assert_eq!(drawn.dimensions(), want.dimensions(), "{card} {key}");
                    let worst = drawn.as_raw().iter().zip(want.as_raw()).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
                    let pixels = drawn.pixels().zip(want.pixels()).filter(|(a, b)| a != b).count();
                    println!("LIVE {card} up to {key}: texture max error {worst} ({pixels} pixels)");
                    worst_all = worst_all.max(worst); differing += pixels;
                }
                live.store(&mut shown, None);
                for at in 0..live.parts.len() {
                    if live.parts[at].thin.as_ref().is_some_and(|t| t.texture) { let png = crate::encode_png(&live.draw_thin(at).unwrap()).unwrap(); live.store_thin(&mut shown, at, &png); }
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
                    let refused = live.parts.iter().any(|p| p.tint == Tint::of(&a.name) && p.thin.is_none());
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
        let parts = (0..10).map(|i| Part { index: i, name: "cf_o_eyeline".into(), texture: false, tint: Some(Tint::Eyeline), flows: [true; 5], looks: false, highlights: false, moved: AtomicBool::new(false),
            thin: Some(Arc::new(Thin { picture: Picture::Tinted { source: source.clone(), decoded: Default::default() }, tint: Tint::Eyeline, texture: true, color: false, edited: false })) }).collect();
        let live = Arc::new(LiveFace { values: Mutex::new(values.clone()), opened: values, recipe: None, parts, outfit_makeup: false, picked: Default::default(),
            from: From { head: 0, kk: None }, edited: Vec::new() });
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
        const TARGETS: [(&str, i32); 13] = [("cheek", 402), ("facepaint0", 405), ("facepaint1", 405), ("mole", 415), ("lipline", 404), ("lip", 403),
            ("eyeshadow", 401), ("facepaint_layout0", 7), ("facepaint_layout1", 7), ("mole_layout", 8), ("eyebrow", 406), ("eyeline_up", 412), ("eyeline_down", 413)];
        let list = std::env::var("OK_LIVE_CARDS").expect("OK_LIVE_CARDS=<list file>");
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        set_keep(true);
        let reverse = std::env::var_os("OK_LIVE_REVERSE").is_some();
        let each: usize = std::env::var("OK_LIVE_EACH").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
        let (root, cache) = (crate::test_support::game_path(""), crate::repo_root().join("Saved/AppearanceEditor/cache"));
        let scratch = std::env::temp_dir().join(format!("ok-live-pick-{}.png", std::process::id()));
        let (mut compared, mut shown_live, mut refused, mut wrong) = (0, 0, 0, Vec::new());
        let (mut first_ms, mut again_ms) = (Vec::new(), Vec::new());
        for card in std::fs::read_to_string(&list).unwrap().lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()) {
            let bytes = std::fs::read(card).unwrap();
            let session = open(std::path::Path::new(card));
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
                    let said = kind.as_ref().map_err(|e| e.clone()).and_then(|k| if reverse { Ok(1) } else { live.pick(k).ok_or("this face does not take it".into()) });
                    if said.is_err() { println!("PICK   edited {:?} thin {:?}", live.edited, live.parts.iter().filter(|p| p.tint.is_some()).map(|p| (p.name.as_str(), p.thin.as_ref().map(|t| (t.source().map_or(0, <[u8]>::len), t.texture, t.color, t.edited)))).collect::<Vec<_>>()); }
                    let Ok(_) = said else { refused += 1; println!("PICK {card} {target} {key}: opened again ({})", said.unwrap_err()); continue };
                    shown_live += 1;
                    picks.retain(|(t, _)| t != target);
                    picks.push((target.to_string(), key.clone()));
                    if at + 1 != chosen.len() && at % 2 == 0 { continue }
                    std::fs::write(&scratch, crate::appearance::live_test_picks(&root, &cache, &bytes, &picks).unwrap()).unwrap();
                    let again = open(&scratch);
                    let mut mine = open_like(&session);
                    let composed = live.recipe.as_ref().map(|_| crate::encode_png(&live.draw().unwrap()).unwrap());
                    live.store(&mut mine, composed.as_deref());
                    for at in 0..live.parts.len() {
                        if live.parts[at].thin.as_ref().is_some_and(|t| t.source().is_some_and(|s| !s.is_empty())) { let png = crate::encode_png(&live.draw_thin(at).unwrap()).unwrap(); live.store_thin(&mut mine, at, &png); }
                    }
                    let pixels = |b: Option<&[u8]>| b.and_then(|b| crate::teximg::load_from_memory(b).ok()).map(|i| i.into_rgba8());
                    for (a, b) in mine.parts.iter().zip(&again.parts).filter(|(a, _)| is_face(a) || a.role == "head" && Tint::of(&a.name).is_some()) {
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
                        for (name, v) in a.source_material.iter().flat_map(|m| m.colors.iter()) { if b.source_material.as_ref().and_then(|m| m.color(name)) != Some(*v) { say(name); } }
                    }
                    compared += 1;
                }
            }
        }
        let _ = std::fs::remove_file(&scratch);
        for v in [&mut first_ms, &mut again_ms] { v.sort_by(f64::total_cmp); }
        let at = |v: &[f64], p: f64| v[((v.len() - 1) as f64 * p) as usize];
        println!("PICK live={shown_live} opened_again={refused} compared={compared} wrong={} first read ms p50={:.1} p95={:.1} max={:.1}, again max={:.3}",
            wrong.len(), at(&first_ms, 0.5), at(&first_ms, 0.95), at(&first_ms, 1.), at(&again_ms, 1.));
        assert!(compared > 0 && shown_live > 0, "nothing was compared");
        if reverse { assert!(!wrong.is_empty(), "the comparison cannot tell a kind from another"); } else { assert!(wrong.is_empty(), "{wrong:?}"); }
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
            let iris = Arc::new(Thin { picture: Picture::Iris(Box::new(IrisPicture { source: source.clone(), gradient: None, highlights: [None, None], linear: false, over: None, made: Default::default() })),
                tint: Tint::Iris(0), texture: true, color: false, edited: false });
            // Between them parts of one colour: their threads are free to take pieces of the iris being made, which is when
            // its own thread has to wait.
            for at in 0..12 {
                let brow = Thin { picture: Picture::Tinted { source: source.clone(), decoded: Default::default() }, tint: Tint::Eyebrow, texture: true, color: false, edited: false };
                let (iris, values, say) = (if at % 3 == 0 { iris.clone() } else { Arc::new(brow) }, values.clone(), say.clone());
                std::thread::spawn(move || {
                    let draw = || iris.draw(&values, None).map(|_| ());
                    let _ = say.send(if reverse { step(draw) } else { draw() });
                });
            }
            for _ in 0..12 { assert_eq!(hear.recv_timeout(std::time::Duration::from_secs(20)).expect("a drawing never came back"), Ok(())); }
        }
    }
    fn open_like(s: &OkSession) -> OkSession { OkSession::from_preview_bytes(&s.to_preview_bytes().unwrap()).unwrap() }
}
