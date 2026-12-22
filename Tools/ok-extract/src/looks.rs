//! **A face or body setting without the model loaded again** (the user, 2026-12-23: picking a makeup reloaded the whole
//! character; no setting of the face or the body may).
//!
//! After such a setting the card is opened once more for its *looks* only: the very code of a full open, stopping short of
//! hair, accessories and clothes. What it makes of her head and body is compared part by part with the session on screen
//! (`changes`), and only what differs is taken over (`take`): textures, material values, what is shown. Her meshes, bones,
//! physics, pose and gaze are not touched. A setting that does change a mesh (another head) answers so, and is loaded.
//! `Docs/READER_LIVE_EDIT.md`.
use crate::session::{OkSession, SessionPart};
use std::cell::Cell;

thread_local! { static ONLY: Cell<bool> = const { Cell::new(false) }; }
/// Whether this thread's open wants her head and body only.
thread_local! { static STEPS: std::cell::RefCell<(Option<std::time::Instant>, String)> = const { std::cell::RefCell::new((None, String::new())) }; }
/// Where a looks open's time goes: named steps of the opening thread, one log line at the end (`done`).
pub(crate) fn step(name: &str) {
    if !only() { return; }
    STEPS.with(|s| { let mut s = s.borrow_mut();
        let ms = s.0.map_or(0., |t| t.elapsed().as_secs_f64() * 1e3);
        if s.0.is_none() { s.0 = Some(std::time::Instant::now()); s.1.clear(); }
        s.1.push_str(&format!(" {name}@{ms:.0}")); });
}
pub(crate) fn done() {
    if only() { STEPS.with(|s| { let mut s = s.borrow_mut(); s.0 = None; crate::ok_log!("ok-extract: LOOKS open steps (ms):{}", std::mem::take(&mut s.1)); }); }
}
pub(crate) fn only() -> bool { ONLY.with(Cell::get) }
pub(crate) struct Scope(bool);
impl Scope { pub fn begin() -> Self { Scope(ONLY.with(|o| o.replace(true))) } }
impl Drop for Scope { fn drop(&mut self) { ONLY.with(|o| o.set(self.0)); } }

fn of_her(part: &SessionPart) -> bool { !["clothes", "acc", "hair"].iter().any(|r| part.role.starts_with(r)) }

/// The fields of a part that are how it looks: compared, and taken over. Every other field is its shape (`SHAPE`);
/// `every_field_is_a_look_or_a_shape` keeps the two lists complete.
macro_rules! looks { ($($field:ident)*) => {
    #[cfg(test)] const LOOKS: &[&str] = &[$(stringify!($field)),*];
    fn same_fields(a: &SessionPart, b: &SessionPart) -> Option<&'static str> { $(if a.$field != b.$field { return Some(stringify!($field)); })* None }
    fn take_fields(to: &mut SessionPart, from: &SessionPart) { $(to.$field.clone_from(&from.$field);)* }
} }
looks! { runtime_textures source_material shader_textures render_visible item_draw overtex_png overcolor overtex2_png overcolor2
    nip_size nip_specular nip_toggle tex1_mask texcoord2_st texcoord3_st shadow_color line_color source_outline_enabled
    shadow_extend shadow_extend_another main_tex_st alpha_mask_st normal_map_st normal_detail_st normal_mask_st detail_mask_st
    line_mask_st normal_detail_scale face_normal face_shadow line_tex_on skin_line_width hair_gloss_st spec_height
    specular_power specular_power_nail specular_color no_tex_specular metallic smoothness shader_kind png alpha_mask
    hair_gloss detail_mask line_mask normal_map normal_detail normal_mask blend unlit blend_c }
/// `eye_draw` and `iris_runtime` are looks too, less the part of them that follows her gaze.
#[cfg(test)]
const EYES: &[&str] = &["eye_draw", "iris_runtime"];
#[cfg(test)]
const SHAPE: &[&str] = &["source_property", "source_renderer_names", "role", "name", "draw_layer", "rest_positions", "positions",
    "rest_normals", "rest_tangents", "normals", "uvs", "uv2", "uv3", "uv4", "vertex_colors", "indices", "weights", "bone_idx",
    "bind_poses", "parent_bone", "rigid_follow_bone", "rigid_follow_orig", "runtime_accessory", "mouth_patterns", "eye_patterns",
    "eyebrow_patterns", "face_baseline_weights", "face_default_rates", "face_runtime_settings", "skel_kind", "role_c", "name_c",
    "parent_c", "rigid_follow_c", "blend_shapes", "morph_idx", "morph_dxyz"];

fn eyes_differ(a: &SessionPart, b: &SessionPart) -> Option<&'static str> {
    let draw = |p: &SessionPart| p.eye_draw.as_ref().map(|e| (e.kind, e.textures.clone(), e.colors, e.offsets, e.rotations, e.color, e.enabled, e.texcoord_st, e.main_texcoord_st));
    if draw(a) != draw(b) { return Some("eye_draw"); }
    (a.iris_runtime.as_ref().map(|i| i.settings) != b.iris_runtime.as_ref().map(|i| i.settings)).then_some("iris_runtime")
}
/// What of the mesh itself differs: this part cannot be taken over by its looks. Which bones move it is not asked: a picture
/// lies on the surface, and an OK card's own head can be weighted otherwise than the installation's of the same shape (klara.png).
fn shape_differs(a: &SessionPart, b: &SessionPart) -> Option<&'static str> {
    if a.indices != b.indices { return Some("indices"); }
    if a.rest_positions.len() != b.rest_positions.len() { return Some("vertices"); }
    if a.eye_draw.is_some() != b.eye_draw.is_some() || a.iris_runtime.is_some() != b.iris_runtime.is_some() { return Some("eye"); }
    if a.iris_runtime.is_none() && a.uvs != b.uvs { return Some("uvs"); }
    // Another program or blend is another material, which only a load builds.
    if a.shader_kind != b.shader_kind { return Some("shader_kind"); }
    (a.blend != b.blend).then_some("blend")
}

/// Where her body is cut away is her clothes' doing (their list masks and what they cover, body_cover.rs), which a looks open
/// does not have: her body keeps the mask she is shown with.
fn keep_clothes_mask(now: &mut SessionPart, live: &SessionPart) {
    now.alpha_mask.clone_from(&live.alpha_mask);
    now.alpha_mask_st = live.alpha_mask_st;
    now.blend.clone_from(&live.blend);
    now.blend_c.clone_from(&live.blend_c);
    let of_mask = |name: &str| name.to_ascii_lowercase().starts_with("_alphamask") || matches!(name, "_alpha_a" | "_alpha_b");
    now.shader_textures.retain(|k, _| !of_mask(k));
    now.shader_textures.extend(live.shader_textures.iter().filter(|(k, _)| of_mask(k)).map(|(k, v)| (k.clone(), v.clone())));
    now.runtime_textures.retain(|k, _| !of_mask(k));
    now.runtime_textures.extend(live.runtime_textures.iter().filter(|(k, _)| of_mask(k)).map(|(k, v)| (k.clone(), *v)));
    if let (Some(to), Some(from)) = (now.source_material.as_mut(), live.source_material.as_ref()) {
        to.floats.retain(|k, _| !of_mask(k));
        to.floats.extend(from.floats.iter().filter(|(k, _)| of_mask(k)).map(|(k, v)| (k.clone(), *v)));
    }
}

/// The parts of `live` that `now` draws differently, as (index in live, index in now); or why she has to be loaded.
/// `face_only`: the edit was of her face, so her body is not asked about. An OK card can have been shown with the body its own
/// pack holds, and the edited card opens with the installation's: another mesh, which this edit has nothing to do with
/// (klara.png, 8387 and 8302 vertices, 2026-12-23).
pub(crate) fn changes(live: &OkSession, now: &mut OkSession, face_only: bool) -> Result<Vec<(usize, usize)>, String> {
    if (live.sex, live.type_bone, live.nip_stand_rate) != (now.sex, now.type_bone, now.nip_stand_rate) { return Err("her bones are others".into()); }
    let of_her = |p: &SessionPart| of_her(p) && !(face_only && p.role == "body");
    let mut left: Vec<usize> = (0..live.parts.len()).filter(|i| of_her(&live.parts[*i])).collect();
    let mut found = Vec::new();
    for (index, part) in now.parts.iter_mut().enumerate().filter(|(_, p)| of_her(p)) {
        let Some(at) = left.iter().position(|i| live.parts[*i].role == part.role && live.parts[*i].name == part.name) else {
            return Err(format!("{} {} is new", part.role, part.name));
        };
        let mine = left.remove(at);
        let was = &live.parts[mine];
        if part.role == "body" { keep_clothes_mask(part, was); }
        let part = &*part;
        if let Some(what) = shape_differs(was, part) { return Err(format!("{} {}: other {what}", part.role, part.name)); }
        let Some(what) = same_fields(was, part).or_else(|| eyes_differ(was, part)) else { continue };
        crate::ok_log!("ok-extract: LOOKS {} {} differs from {what}", part.role, part.name);
        found.push((mine, index));
    }
    if let Some(gone) = left.first() { return Err(format!("{} {} is gone", live.parts[*gone].role, live.parts[*gone].name)); }
    // Garments drawn with the body's own material (ChaCopyBodyMaterial) would keep the old one.
    if live.copies_body && found.iter().any(|(i, _)| live.parts[*i].role == "body") { return Err("a garment draws the body's material".into()); }
    Ok(found)
}

/// Takes those parts' looks over into the session on screen; her makeup sliders go on from there.
pub(crate) fn take(live: &mut OkSession, now: &OkSession, changed: &[(usize, usize)]) {
    for &(to, from) in changed {
        let (to, from) = (&mut live.parts[to], &now.parts[from]);
        take_fields(to, from);
        if let (Some(a), Some(b)) = (&mut to.eye_draw, &from.eye_draw) {
            let samples = std::mem::take(&mut a.sample_uvs);
            *a = b.clone();
            a.sample_uvs = samples;
        }
        if let (Some(a), Some(b)) = (&mut to.iris_runtime, &from.iris_runtime) { a.settings = b.settings; }
    }
    crate::live_face::attach(live);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reverse: take a name out of `looks!` -- it is in neither list.
    #[test]
    fn every_field_is_a_look_or_a_shape() {
        let text = include_str!("session.rs");
        let body = text.split("pub struct SessionPart {").nth(1).unwrap().split("\n}").next().unwrap();
        let fields: Vec<&str> = body.lines().map(str::trim).filter(|l| !l.starts_with("//") && !l.starts_with('#'))
            .filter_map(|l| l.trim_start_matches("pub(crate) ").trim_start_matches("pub ").split_once(':').map(|(n, _)| n)).collect();
        assert!(fields.len() > 80, "{} fields read", fields.len());
        for f in &fields { assert_eq!([LOOKS, EYES, SHAPE].iter().filter(|l| l.contains(f)).count(), 1, "{f}"); }
        for f in [LOOKS, EYES, SHAPE].concat() { assert!(fields.contains(&f), "{f} is no field"); }
    }

    fn open(card: &std::path::Path, looks: bool) -> OkSession {
        let _looks = looks.then(Scope::begin);
        let (g, p) = (std::ffi::CString::new(crate::test_support::game_path("").to_string_lossy().as_ref()).unwrap(),
            std::ffi::CString::new(card.to_string_lossy().as_ref()).unwrap());
        let (mut out, mut err) = (std::ptr::null_mut(), vec![0i8; 2048]);
        let state = unsafe { crate::ffi::session_open(g.as_ptr(), p.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32) };
        assert!(state == 0 && !out.is_null(), "{}: {}", card.display(), unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
        *unsafe { Box::from_raw(out) }
    }

    /// Every kind grid of the face and the body pages (another head is another mesh, and is loaded).
    const PICKS: [(&str, usize); 25] = [("eyeshadow", 2), ("cheek", 1), ("lip", 1), ("facepaint0", 4), ("facepaint1", 6), ("facepaint_layout0", 1),
        ("mole", 0), ("mole_layout", 1), ("lipline", 0), ("nose", 1), ("face_detail", 1), ("eyebrow", 3), ("eyeline_up", 2), ("eyeline_down", 1),
        ("eye_white", 0), ("eye_hi_up", 2), ("eye_hi_down", 1), ("pupil0", 4), ("gradation1", 1), ("body_detail", 1), ("sunburn", 1), ("nipple", 1),
        ("underhair", 2), ("bodypaint0", 3), ("bodypaint_layout0", 1)];

    /// **Her looks taken over are those of the card opened in full.** For every card of `OK_LIVE_CARDS`: the unchanged card
    /// changes nothing; then each pick, one on top of another, is taken over and the session compared with a full open of
    /// the changed card. `OK_TEST_GAME_ROOT`. Reverse: `OK_LOOKS_REVERSE=1` takes nothing over -- every pick must differ.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn looks_taken_over_are_the_card_opened_in_full() {
        let list = std::env::var("OK_LIVE_CARDS").expect("OK_LIVE_CARDS=<list file>");
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        crate::live_face::set_keep(true);
        let reverse = std::env::var_os("OK_LOOKS_REVERSE").is_some();
        let scratch = std::env::temp_dir().join(format!("ok-looks-{}.png", std::process::id()));
        let (mut wrong, mut compared, mut moved) = (0, 0, 0);
        for card in std::fs::read_to_string(&list).unwrap().lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty()) {
            let path = std::path::Path::new(card);
            let began = std::time::Instant::now();
            let mut live = open(path, false);
            let full = began.elapsed().as_secs_f64() * 1000.;
            let same = changes(&live, &mut open(path, true), false);
            let mask = |s: &OkSession| s.parts.iter().find(|p| p.role == "body").map(|p| (p.alpha_mask.as_ref().map(Vec::len), p.blend.clone()));
            println!("LOOKS {card}: two full opens {:?}, masks {:?} {:?} {:?}", changes(&live, &mut open(path, false), false), mask(&live), mask(&open(path, false)), mask(&open(path, true)));
            println!("LOOKS {card}: full open {full:.0} ms, unchanged {same:?}");
            if same != Ok(Vec::new()) { wrong += 1; }
            let mut bytes = std::fs::read(path).unwrap();
            let library = std::path::PathBuf::from(std::env::var("OK_BASE_LIBRARY").unwrap());
            for (key, nth) in PICKS {
                let before = bytes.clone();
                match crate::appearance::live_test_pick(&bytes, &library, key, nth) { Ok(b) => bytes = b, Err(e) => { println!("LOOKS {card} {key}: not picked: {e}"); continue } };
                std::fs::write(&scratch, &bytes).unwrap();
                let began = std::time::Instant::now();
                let mut now = open(&scratch, true);
                let took = began.elapsed().as_secs_f64() * 1000.;
                assert!(now.parts.iter().all(of_her), "a looks open made hair, accessories or clothes");
                let found = match changes(&live, &mut now, false) { Ok(f) => f, Err(e) => { println!("LOOKS {card} {key}: {took:.0} ms, to be loaded: {e}"); wrong += 1; bytes = before; continue } };
                let names: Vec<_> = found.iter().map(|(i, _)| live.parts[*i].name.clone()).collect();
                if !reverse { take(&mut live, &now, &found); }
                let left = changes(&live, &mut open(&scratch, false), false);
                println!("LOOKS {card} {key}: {took:.0} ms, parts {names:?}, left {left:?}, sliders {}", live.live_face.is_some());
                compared += 1; moved += usize::from(!found.is_empty());
                if left != Ok(Vec::new()) || (!reverse && live.live_face.is_none()) { wrong += 1; }
            }
        }
        let _ = std::fs::remove_file(&scratch);
        println!("LOOKS compared={compared} moved={moved} wrong={wrong}");
        assert!(moved > 0, "no pick moved anything");
        if reverse { assert!(wrong >= moved, "the comparison cannot tell"); } else { assert_eq!(wrong, 0); }
    }
}
