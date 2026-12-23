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

thread_local! { static ONLY: Cell<bool> = const { Cell::new(false) }; static HAIR: Cell<bool> = const { Cell::new(false) }; }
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
/// Not her hair and accessories either. An edit that colours her hair from a face or body page (`Asked::WithHair`) wants them too.
pub(crate) fn only_her() -> bool { only() && !HAIR.with(Cell::get) }
pub(crate) struct Scope(bool, bool);
impl Scope { pub fn begin(hair: bool) -> Self { Scope(ONLY.with(|o| o.replace(true)), HAIR.with(|o| o.replace(hair))) } }
impl Drop for Scope { fn drop(&mut self) { ONLY.with(|o| o.set(self.0)); HAIR.with(|o| o.set(self.1)); } }
/// What an edit was of, and so what is compared. The numbers are the reader's (`ok_session_open_looks`, OKGalleryLooks.cpp).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Asked { Her = 0, Face = 1, WithHair = 2 }
impl Asked { pub fn of(n: i32) -> Self { match n { 1 => Asked::Face, 2 => Asked::WithHair, _ => Asked::Her } } }

fn of_hair(part: &SessionPart) -> bool { part.role.starts_with("hair") || part.role.starts_with("acc") }
fn of_her(part: &SessionPart) -> bool { !["clothes", "acc", "hair", RETIRED].iter().any(|r| part.role.starts_with(r)) }

/// The fields of a part that are how it looks: compared, and taken over. Every other field is its shape (`SHAPE`);
/// `every_field_is_a_look_or_a_shape` keeps the two lists complete.
macro_rules! looks { ($($field:ident)*) => {
    #[cfg(test)] const LOOKS: &[&str] = &[$(stringify!($field)),*];
    pub(crate) fn same_fields(a: &SessionPart, b: &SessionPart) -> Option<&'static str> { $(if a.$field != b.$field { return Some(stringify!($field)); })* None }
    fn take_fields(to: &mut SessionPart, from: &SessionPart) { $(to.$field.clone_from(&from.$field);)* }
} }
looks! { runtime_textures source_material shader_textures render_visible item_draw overtex_png overcolor overtex2_png overcolor2
    nip_size nip_specular nip_toggle tex1_mask texcoord2_st texcoord3_st shadow_color line_color source_outline_enabled
    shadow_extend shadow_extend_another main_tex_st alpha_mask_st normal_map_st normal_detail_st normal_mask_st detail_mask_st
    line_mask_st normal_detail_scale face_normal face_shadow line_tex_on skin_line_width hair_gloss_st spec_height
    specular_power specular_power_nail specular_color no_tex_specular metallic smoothness shader_kind png alpha_mask
    hair_gloss detail_mask line_mask normal_map normal_detail normal_mask blend unlit blend_c }
/// `eye_draw` and `iris_runtime` are looks too, less the part of them that follows her gaze; `dye` says where the part has her
/// hair's colours, and is taken over with the colours (`take`).
#[cfg(test)]
const EYES: &[&str] = &["eye_draw", "iris_runtime", "dye"];
#[cfg(test)]
const SHAPE: &[&str] = &["draws_body", "dye", "source_property", "source_renderer_names", "role", "name", "draw_layer", "rest_positions", "positions",
    "rest_normals", "rest_tangents", "normals", "uvs", "uv2", "uv3", "uv4", "vertex_colors", "indices", "weights", "bone_idx",
    "bind_poses", "parent_bone", "rigid_follow_bone", "rigid_follow_orig", "runtime_accessory", "mouth_patterns", "eye_patterns",
    "eyebrow_patterns", "face_baseline_weights", "face_default_rates", "face_runtime_settings", "skel_kind", "role_c", "name_c",
    "parent_c", "rigid_follow_c", "blend_shapes", "morph_idx", "morph_dxyz"];

pub(crate) fn eyes_differ(a: &SessionPart, b: &SessionPart) -> Option<&'static str> {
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
    material_differs(a, b)
}
/// What `shape_differs` calls the mesh itself.
const MESH: [&str; 3] = ["indices", "vertices", "uvs"];
/// Another program or blend is another material.
fn material_differs(a: &SessionPart, b: &SessionPart) -> Option<&'static str> {
    if a.shader_kind != b.shader_kind { return Some("shader_kind"); }
    (a.blend != b.blend).then_some("blend")
}

/// Where her body is cut away is her clothes' doing (their list masks and what they cover, body_cover.rs), which a looks open
/// does not have: her body keeps the mask she is shown with.
/// How she is drawn follows from it as in a full open (extract.rs): masked where her top cuts her; else masked by her clothes'
/// mask, unless her own program is a transparent one.
fn keep_clothes_mask(now: &mut SessionPart, live: &SessionPart, cut: bool) {
    now.alpha_mask.clone_from(&live.alpha_mask);
    now.alpha_mask_st = live.alpha_mask_st;
    if cut || (live.alpha_mask.is_some() && now.blend == "opaque") {
        now.blend = "masked".into();
        now.blend_c = std::ffi::CString::new("masked").unwrap_or_default();
    }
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
/// `Asked::Face`: the edit was of her face, so her body is not asked about. An OK card can have been shown with the body its own
/// pack holds, and the edited card opens with the installation's: another mesh, which this edit has nothing to do with
/// (klara.png, 8387 and 8302 vertices, 2026-12-23).
pub(crate) fn changes(live: &OkSession, now: &mut OkSession, asked: Asked) -> Result<Vec<(usize, usize)>, String> {
    if (live.sex, live.type_bone, live.nip_stand_rate) != (now.sex, now.type_bone, now.nip_stand_rate) { return Err("her bones are others".into()); }
    let of_her = |p: &SessionPart| match asked { Asked::Her => of_her(p), Asked::Face => of_her(p) && p.role != "body", Asked::WithHair => of_her(p) || of_hair(p) };
    let mut left: Vec<usize> = (0..live.parts.len()).filter(|i| of_her(&live.parts[*i])).collect();
    let mut found = Vec::new();
    for (index, part) in now.parts.iter_mut().enumerate().filter(|(_, p)| of_her(p)) {
        let Some(at) = left.iter().position(|i| live.parts[*i].role == part.role && live.parts[*i].name == part.name) else {
            return Err(format!("{} {} is new", part.role, part.name));
        };
        let mine = left.remove(at);
        let was = &live.parts[mine];
        if part.role == "body" { keep_clothes_mask(part, was, live.body_cut); }
        let part = &*part;
        // Her body can be another mesh although no setting changes it: an OK card is shown with the one its own pack holds, and
        // the edited card opens with the installation's (klara.png). The pictures lie on it the same way: hers stays, drawn as
        // the edited card says (the reader puts another program's material in the place of hers).
        // Another program or way of blending is another material in the place of hers, for her hair and accessories too (C050.png: a pigtail of the
        // pack is drawn by another one than the installation's). A head goes the way of another head (`head_fits`).
        let shape = shape_differs(was, part).unwrap_or("");
        let other_mesh = part.role == "body" && MESH.contains(&shape);
        let other_program = matches!(shape, "shader_kind" | "blend") && (part.role == "body" || of_hair(part));
        if other_mesh { crate::ok_log!("ok-extract: LOOKS her body mesh is kept ({} vertices, program {:?}; the edited card opens with {}, {:?})", was.rest_positions.len(), was.shader_kind, part.rest_positions.len(), part.shader_kind); }
        if !shape.is_empty() && !other_mesh && !other_program { return Err(format!("{} {}: other {shape}", part.role, part.name)); }
        let Some(what) = same_fields(was, part).or_else(|| eyes_differ(was, part)) else { continue };
        crate::ok_log!("ok-extract: LOOKS {} {} differs from {what}", part.role, part.name);
        if was.blend != part.blend { crate::ok_log!("ok-extract: LOOKS drawn otherwise: {} {} -> {}", part.name, was.blend, part.blend); }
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
        to.dye.clone_from(&from.dye);
        if let (Some(a), Some(b)) = (&mut to.eye_draw, &from.eye_draw) {
            let samples = std::mem::take(&mut a.sample_uvs);
            *a = b.clone();
            a.sample_uvs = samples;
        }
        if let (Some(a), Some(b)) = (&mut to.iris_runtime, &from.iris_runtime) { a.settings = b.settings; }
    }
    // The hair colours' sliders go on from the edited card's.
    if now.live_hair.is_some() && changed.iter().any(|&(to, _)| of_hair(&live.parts[to])) { live.live_hair.clone_from(&now.live_hair); }
    if changed.iter().any(|&(to, _)| live.parts[to].role == "body") { crate::live_body::go_on_from(live, now); }
    // Her hair's sliders go on from the colours it has now, and from where that open put them.
    let hair: Vec<_> = changed.iter().filter(|&&(to, _)| of_hair(&live.parts[to])).collect();
    if !hair.is_empty() {
        for &&(to, from) in &hair { live.parts[to].dye = now.parts[from].dye.clone(); }
        live.live_hair = now.live_hair.clone();
    }
    crate::live_face::attach(live);
}

/// The bones of the character on screen, for parts to be built beside her.
pub(crate) fn rig(live: &OkSession) -> Option<std::sync::Arc<Vec<crate::skel_export::ExportBone>>> { live.skel_export.as_ref().map(|e| std::sync::Arc::new(e.bones.clone())) }
/// `export` on that rig: her list of bones in her order, placed as this card places them. An OK card can be shown with the body its
/// own pack holds, which has bones the installation's lacks (klara.png, 715 and 710): a renderer built for one list is refused by
/// the skeleton made of the other. A bone her rig does not have hands its vertices to the nearest one above it that it has.
pub(crate) fn on_rig(export: &mut crate::skel_export::SkelExport, rig: &[crate::skel_export::ExportBone]) {
    if export.bones.len() == rig.len() && export.bones.iter().zip(rig).all(|(a, b)| a.name == b.name && a.parent == b.parent) { return; }
    let at: std::collections::HashMap<&str, usize> = rig.iter().enumerate().rev().map(|(i, b)| (b.name.as_str(), i)).collect();
    let mut lacking = std::collections::BTreeSet::new();
    let map: Vec<u16> = (0..export.bones.len()).map(|i| {
        let mut up = i;
        loop {
            if let Some(&k) = at.get(export.bones[up].name.as_str()) { return k as u16; }
            lacking.insert(export.bones[i].name.clone());
            match usize::try_from(export.bones[up].parent) { Ok(p) if p != up => up = p, _ => return 0 }
        }
    }).collect();
    for part in &mut export.part_bone_idx { for v in part { for b in v { if let Some(&k) = map.get(*b as usize) { *b = k; } } } }
    let old: std::collections::HashMap<String, crate::skel_export::ExportBone> = export.bones.drain(..).map(|b| (b.name.clone(), b)).collect();
    export.bones = rig.iter().map(|b| { let mut own = b.clone(); if let Some(o) = old.get(&b.name) {
        (own.rest_pos, own.rest_rot, own.rest_scl) = (o.rest_pos, o.rest_rot, o.rest_scl);
        (own.pose_pos, own.pose_rot, own.pose_scl) = (o.pose_pos, o.pose_rot, o.pose_scl);
    } own }).collect();
    export.name_to_idx = rig.iter().enumerate().map(|(i, b)| (b.name.clone(), i as u16)).collect();
    crate::ok_log!("ok-extract: LOOKS built for her rig of {} bones (the card's has {}; not on hers: {lacking:?})", rig.len(), old.len());
}

// Another head (or a head part drawn by another program): its parts, its bones and its shape keys, on the character on
// screen. The parts of the head before stay in their places, empty, so that nothing else changes its number; the new ones
// come last. The rig is one list of bones for every head of the game (710 of 710 in the heads tried, 2026-12-23): her body,
// hair, clothes and what moves them stay as they are, and follow the new head's bones by name.
const RETIRED: &str = "retired";

/// Whether only her head is another: anything else that differs has to be loaded.
pub(crate) fn head_fits(live: &OkSession, now: &mut OkSession, face_only: bool) -> Result<(), String> {
    if (live.sex, live.type_bone, live.nip_stand_rate) != (now.sex, now.type_bone, now.nip_stand_rate) { return Err("her bones are others".into()); }
    if live.skel_export.is_none() { return Err("she has no rig".into()); }
    if !now.parts.iter().any(|p| p.role == "head") { return Err("the card has no head".into()); }
    now.rig_of = rig(live);
    if face_only { return Ok(()); }
    now.layers = body_layers(live, now);
    if now.layers.is_some() { return Ok(()); }
    others_same(&live.parts, &mut now.parts, live.body_cut)
}
/// Whether her body is drawn as it was. A material copied on it is another part of the same name: the n-th is compared with the
/// n-th (every one with the first, a body that had a copy was never the same, and a head part added then loaded her, 2026-12-23).
fn others_same(live: &[SessionPart], now: &mut [SessionPart], body_cut: bool) -> Result<(), String> {
    let mut left: Vec<&SessionPart> = live.iter().filter(|p| of_her(p) && p.role != "head").collect();
    for part in now.iter_mut().filter(|p| of_her(p) && p.role != "head") {
        let Some(at) = left.iter().position(|p| p.role == part.role && p.name == part.name) else { return Err(format!("{} {} is new", part.role, part.name)); };
        let was = left.remove(at);
        if part.role == "body" { keep_clothes_mask(part, was, body_cut); }
        if let Some(what) = same_fields(was, part) { return Err(format!("her head and {} {} ({what}) are both others", part.role, part.name)); }
    }
    left.first().map_or(Ok(()), |p| Err(format!("{} {} is gone", p.role, p.name)))
}
/// Materials copied on her body, or taken off it (Material Editor's copy): each is her body drawn once more, a part of the same
/// name after the others. `gone`: their numbers in her; `new`: in the edited card; `export`: hers, for the new ones.
pub(crate) struct Layers { gone: Vec<usize>, new: Vec<usize>, export: crate::skel_export::SkelExport,
    /// Something else of her is drawn otherwise too (an OK card's own pack and the installation can differ in a value): her looks are to
    /// be asked for once more when these are on her.
    pub more: bool }
/// What was copied or taken off, when every other part of her is one she has. The materials' names say which is which. The new ones get the mesh of the body she is shown with:
/// the edited card's can be the installation's where hers is an OK card's own (klara.png), and two skins would show through each other.
fn body_layers(live: &OkSession, now: &mut OkSession) -> Option<Layers> {
    let rest = |s: &OkSession| -> Vec<usize> { (0..s.parts.len()).filter(|i| of_her(&s.parts[*i]) && s.parts[*i].role != "body").collect() };
    let (hers, theirs) = (rest(live), rest(now));
    if hers.len() != theirs.len() { return None; }
    let mut more = false;
    for (a, b) in hers.iter().zip(&theirs).map(|(a, b)| (&live.parts[*a], &now.parts[*b])) {
        if (&a.role, &a.name) != (&b.role, &b.name) || shape_differs(a, b).is_some() { return None; }
        more |= same_fields(a, b).is_some() || eyes_differ(a, b).is_some();
    }
    let named = |p: &SessionPart| p.source_material.as_ref().map(|m| crate::card::me_mat_key(&m.name));
    let bodies: Vec<usize> = (0..live.parts.len()).filter(|i| live.parts[*i].role == "body").collect();
    let (mut at, mut kept, mut new) = (0, Vec::new(), Vec::new());
    for i in (0..now.parts.len()).filter(|i| now.parts[*i].role == "body").collect::<Vec<_>>() {
        let part = &mut now.parts[i];
        let same = (at..bodies.len()).find(|k| { let was = &live.parts[bodies[*k]];
            was.name == part.name && named(was) == named(part) });
        match same {
            // One after a new one would change its place among them.
            Some(k) if new.is_empty() => {
                let was = &live.parts[bodies[k]];
                keep_clothes_mask(part, was, live.body_cut);
                more |= same_fields(was, part).is_some();
                kept.push(bodies[k]); at = k + 1;
            }
            Some(_) => return None,
            None => new.push(i),
        }
    }
    // What it is copied on stays: the first of each name.
    let first = |name: &str| bodies.iter().copied().find(|b| live.parts[*b].name == name);
    let gone: Vec<usize> = bodies.iter().copied().filter(|b| !kept.contains(b)).collect();
    if (gone.is_empty() && new.is_empty()) || gone.iter().any(|g| first(&live.parts[*g].name) == Some(*g)) { return None; }
    let rig = live.skel_export.as_ref()?;
    let mut export = crate::skel_export::SkelExport { bones: rig.bones.clone(), name_to_idx: rig.name_to_idx.clone(), part_morphs: vec![], part_rest: vec![],
        part_ref_normals: vec![], part_ref_tangents: vec![], part_bone_idx: vec![] };
    for &i in &new {
        let base = first(&now.parts[i].name)?;
        keep_clothes_mask(&mut now.parts[i], &live.parts[base], live.body_cut);
        let mut part = live.parts[base].clone();
        take_fields(&mut part, &now.parts[i]);
        now.parts[i] = part;
        export.part_morphs.push(rig.part_morphs.get(base)?.clone());
        export.part_rest.push(rig.part_rest.get(base)?.clone());
        export.part_ref_normals.push(rig.part_ref_normals.get(base)?.clone());
        export.part_ref_tangents.push(rig.part_ref_tangents.get(base)?.clone());
        export.part_bone_idx.push(rig.part_bone_idx.get(base)?.clone());
    }
    crate::ok_log!("ok-extract: LOOKS materials copied on her body: {} more, {} no more{}", new.len(), gone.len(), if more { "; other looks of hers follow" } else { "" });
    Some(Layers { gone, new, export, more })
}
/// `now` cut down to its head (or to the materials copied on her body, `Layers`), with what a renderer needs of it. No other session is read: any thread.
pub(crate) fn head_keep(now: &mut OkSession) -> Result<(), String> {
    if let Some(layers) = now.layers.as_mut() {
        let export = std::mem::replace(&mut layers.export, crate::skel_export::SkelExport { bones: vec![], name_to_idx: Default::default(), part_morphs: vec![],
            part_rest: vec![], part_ref_normals: vec![], part_ref_tangents: vec![], part_bone_idx: vec![] });
        now.skel_export = Some(export);
        let mut at = 0;
        now.parts.retain(|_| { at += 1; layers.new.contains(&(at - 1)) });
        return Ok(());
    }
    now.skel_export = None;
    now.ensure_skel_export();
    let mut next = 0;
    let retained: Vec<Option<usize>> = now.parts.iter().map(|p| (p.role == "head").then(|| { next += 1; next - 1 })).collect();
    let none = crate::skel_export::PartExports { morphs: vec![], rest: vec![], normals: vec![], tangents: vec![], bone_idx: vec![] };
    now.skel_export.as_mut().ok_or("the card has no rig")?.replace_part_exports(&retained, none)?;
    now.parts.retain(|p| p.role == "head");
    Ok(())
}
fn retire(part: &mut SessionPart) {
    macro_rules! empty { ($($field:ident)*) => { $(part.$field = Default::default();)* } }
    empty! { source_property source_renderer_names rest_positions positions rest_normals rest_tangents normals uvs uv2 uv3 uv4 vertex_colors
        indices weights bone_idx bind_poses parent_bone rigid_follow_bone runtime_accessory mouth_patterns eye_patterns eyebrow_patterns
        face_baseline_weights blend_shapes morph_idx morph_dxyz runtime_textures source_material shader_textures item_draw overtex_png
        overtex2_png png alpha_mask hair_gloss detail_mask line_mask normal_map normal_detail normal_mask eye_draw iris_runtime }
    part.name = String::new();
    part.name_c = Default::default();
    part.role = RETIRED.into();
    part.role_c = std::ffi::CString::new(RETIRED).unwrap();
    part.render_visible = false;
}
/// Her head becomes `now`'s (`head_keep`), which is left empty. The numbers of the parts that are no more.
pub(crate) fn head_take(live: &mut OkSession, now: &mut OkSession) -> Result<Vec<usize>, String> {
    let (hers, other) = (live.skel_export.as_ref().ok_or("she has no rig")?, now.skel_export.as_ref().ok_or("the head has no rig")?);
    if hers.bones.len() != other.bones.len() || hers.bones.iter().zip(&other.bones).any(|(a, b)| a.name != b.name || a.parent != b.parent) {
        return Err("the head has other bones".into());
    }
    let count = |e: &crate::skel_export::SkelExport| [e.part_morphs.len(), e.part_rest.len(), e.part_ref_normals.len(), e.part_ref_tangents.len(), e.part_bone_idx.len()];
    if count(hers) != [live.parts.len(); 5] || count(other) != [now.parts.len(); 5] || now.parts.iter().any(|p| p.role != if now.layers.is_some() { "body" } else { "head" }) { return Err("part exports do not match the parts".into()); }
    let layers = now.layers.take();
    let gone: Vec<usize> = match &layers { Some(l) => l.gone.clone(), None => (0..live.parts.len()).filter(|i| live.parts[*i].role == "head").collect() };
    let mut other = now.skel_export.take().unwrap();
    let of_body: std::collections::HashSet<String> = live.body_rest.as_ref().map(|s| s.names.iter().map(|n| n.to_string()).collect()).unwrap_or_default();
    let hers = live.skel_export.as_mut().unwrap();
    for &i in &gone {
        retire(&mut live.parts[i]);
        hers.part_morphs[i].clear(); hers.part_rest[i].clear(); hers.part_ref_normals[i].clear(); hers.part_ref_tangents[i].clear(); hers.part_bone_idx[i].clear();
    }
    hers.part_morphs.append(&mut other.part_morphs);
    hers.part_rest.append(&mut other.part_rest);
    hers.part_ref_normals.append(&mut other.part_ref_normals);
    hers.part_ref_tangents.append(&mut other.part_ref_tangents);
    hers.part_bone_idx.append(&mut other.part_bone_idx);
    if layers.is_none() { for (to, from) in hers.bones.iter_mut().zip(other.bones) { if !of_body.contains(&from.name) { *to = from; } } }
    live.parts.append(&mut now.parts);
    crate::assign_draw_layers(&mut live.parts);
    if layers.is_some() {
        live.cover_ready = None;
        crate::live_body::go_on_from(live, now);
        return Ok(gone);
    }
    live.head_rest = now.head_rest.take();
    live.head_skel = now.head_skel.take();
    live.head_keys = std::mem::take(&mut now.head_keys);
    live.head_shaped = None;	// shaped by the caller (apply_shape_live), with the sliders as they stand on her
    live.head_full_rest = now.head_full_rest.take();
    live.head_full_posed = now.head_full_posed.take();
    live.eye_look_config = now.eye_look_config.take();
    live.eye_look_runtime = None;
    live.face_runtime.iris_base_settings.clear();
    live.acc_cache = Default::default();
    live.cover_ready = None;
    crate::live_face::attach(live);
    Ok(gone)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A body with a material copied on it is two parts of one name, drawn differently.
    #[test]
    fn a_copied_body_material_is_compared_with_itself() {
        let body = |v: f32| { let mut p = SessionPart::from_mesh("body", &crate::unity::ExtractedMesh::default(), "opaque", true); p.name = "o_body_a".into(); p.metallic = v; p };
        let live = [body(0.), body(1.)];
        assert_eq!(others_same(&live, &mut [body(0.), body(1.)], false), Ok(()));
        assert!(others_same(&live, &mut [body(0.), body(0.5)], false).unwrap_err().contains("both others"));
        assert!(others_same(&live, &mut [body(0.)], false).unwrap_err().contains("gone"));
        assert!(others_same(&live[..1], &mut [body(0.), body(1.)], false).unwrap_err().contains("new"));
    }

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
        let _looks = looks.then(|| Scope::begin(false));
        open_as_asked(card)
    }
    fn open_as_asked(card: &std::path::Path) -> OkSession {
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

    /// **Her hair coloured from her brows is her opened with that hair**, hair and accessories too. `OK_LIVE_CARDS`,
    /// `OK_TEST_GAME_ROOT`. Reverse: `OK_LOOKS_REVERSE=1` takes nothing over.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn hair_coloured_from_a_face_page_is_the_card_opened_with_it() {
        crate::live_face::set_keep(true);
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        let reverse = std::env::var_os("OK_LOOKS_REVERSE").is_some();
        let scratch = std::env::temp_dir().join(format!("ok-hair-{}.png", std::process::id()));
        let with_hair = |p: &std::path::Path| { let _looks = Scope::begin(true); open_as_asked(p) };
        let (mut wrong, mut moved, mut coloured) = (0, 0, 0);
        for card in std::fs::read_to_string(std::env::var("OK_LIVE_CARDS").unwrap()).unwrap().lines().map(str::trim).filter(|l| !l.is_empty()) {
            // As the reader has her after any edit: opened from the installation.
            std::fs::write(&scratch, crate::oklib::working_card(&std::fs::read(card).unwrap()).unwrap()).unwrap();
            // (OK_LOOKS_PACK=1: as the card's own pack shows her, before any edit.)
            let pack = std::env::var_os("OK_LOOKS_PACK").is_some();
            let mut live = open(if pack { std::path::Path::new(card) } else { &scratch }, false);
            let same = if pack { Ok(Vec::new()) } else { changes(&live, &mut with_hair(&scratch), Asked::WithHair) };
            println!("HAIR {card}: unchanged {same:?}");
            wrong += usize::from(same != Ok(Vec::new()));
            // Her brows another colour first: cards often have them in her hair's already.
            let bytes = std::fs::read(&scratch).unwrap();
            let edits: Vec<_> = [0.8, 0.2, 0.3].iter().enumerate().map(|(i, v)| serde_json::json!({ "key": format!("face.eyebrowColor.{i}"), "value": v })).collect();
            let bytes = crate::appearance::live_test_apply(&bytes, &edits).unwrap();
            for op in ["eyebrow_to_hair_and_underhair", "eyebrow_from_hair", "underhair_to_hair_and_eyebrow"] {
                std::fs::write(&scratch, crate::appearance::live_test_op(&bytes, op).unwrap()).unwrap();
                let began = std::time::Instant::now();
                let mut now = with_hair(&scratch);
                let took = began.elapsed().as_secs_f64() * 1000.;
                let found = match changes(&live, &mut now, Asked::WithHair) { Ok(f) => f, Err(e) => { println!("HAIR {card} {op}: to be loaded: {e}"); wrong += 1; continue } };
                let names: Vec<_> = found.iter().map(|(i, _)| format!("{} {}", live.parts[*i].role, live.parts[*i].name)).collect();
                if !reverse { take(&mut live, &now, &found); }
                let left = changes(&live, &mut open(&scratch, false), Asked::WithHair);
                // What her hair's sliders go on from: the colours of the card just taken over.
                let has = |s: &OkSession| s.live_hair.as_ref().map(|h| h.colours());
                if !reverse && has(&live) != has(&now) { println!("HAIR {card} {op}: the sliders kept the hair before"); wrong += 1; }
                println!("HAIR {card} {op}: {took:.0} ms, {names:?}, left {left:?}");
                moved += usize::from(!found.is_empty()); wrong += usize::from(left != Ok(Vec::new()));
                coloured += found.iter().filter(|(i, _)| of_hair(&live.parts[*i])).count();
            }
        }
        let _ = std::fs::remove_file(&scratch);
        println!("HAIR moved={moved} hair parts coloured={coloured} wrong={wrong}");
        assert!(coloured > 0, "no hair changed colour: these cards cannot tell (Material Editor colours)");
        if reverse { assert!(wrong > 0, "the comparison cannot tell"); } else { assert_eq!(wrong, 0); }
    }

    /// Which cards draw with the two variants of KKUTS that are not ported (Tools/generate_runtime_kkuts.lua takes one of each pass):
    /// moving emission (`_EMISSIVE_ANIMATION`) and the outline along positions (`_OUTLINE_POS`). The card's own rows; with
    /// `OK_OPEN=1` every card is opened too and what its materials came with is asked (`OK_LIVE_CARDS`, `OK_TEST_GAME_ROOT`).
    #[test]
    #[ignore = "reads local character cards (OK_LIVE_CARDS)"]
    fn cards_drawn_with_the_other_kkuts_variants() {
        use rayon::prelude::*;
        let list = std::fs::read_to_string(std::env::var("OK_LIVE_CARDS").unwrap()).unwrap();
        let cards: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let theirs = |k: &str| { let k = k.trim_start_matches('_').to_ascii_uppercase(); k == "EMISSIVE_ANIMATION" || k == "OUTLINE_POS" };
        let read: Vec<_> = cards.par_iter().map(|c| std::fs::read(c).map_err(|e| e.to_string()).and_then(|b| crate::appearance::live_test_keyword_rows(&b))).collect();
        let (mut unread, mut any, mut found) = (0, 0, 0);
        // That a row would be seen: one is written into the first card that takes it.
        let edit = |material: &str| serde_json::json!({"kind": "keyword", "object": 4, "coordinate": 0, "slot": 0, "material": material, "property": "EMISSIVE_ANIMATION", "value": true, "original": false});
        let seen = cards.iter().filter_map(|c| std::fs::read(c).ok()).find_map(|b| crate::appearance::live_test_material(&crate::oklib::strip_ok_chunks(&b).unwrap_or(b), &edit("cf_m_body")).ok()).expect("no card takes a keyword");
        assert!(crate::appearance::live_test_keyword_rows(&seen).unwrap().iter().any(|r| theirs(&r.4)), "a keyword written into a card is not read back");
        for (card, rows) in cards.iter().zip(&read) {
            match rows {
                Err(_) => unread += 1,
                Ok(rows) => {
                    any += usize::from(!rows.is_empty());
                    let own: Vec<_> = rows.iter().filter(|r| theirs(&r.4)).collect();
                    if !own.is_empty() { found += 1; println!("KKUTS row {card}: {own:?}"); }
                }
            }
        }
        println!("KKUTS cards={} unread={unread} with any keyword={any} with one of these={found}", cards.len());
        if std::env::var_os("OK_OPEN").is_none() { return; }
        let (mut kkuts, mut drawn) = (0, 0);
        for card in cards {
            println!("KKUTS open {card}");
            let her = open(std::path::Path::new(card), false);
            let of: Vec<_> = her.parts.iter().filter_map(|p| p.source_material.as_ref().map(|m| (p, m))).filter(|(_, m)| crate::is_kkuts_shader(&m.shader)).collect();
            kkuts += usize::from(!of.is_empty());
            let on: Vec<_> = of.iter().filter(|(_, m)| m.keywords.iter().any(|k| theirs(k)))
                .map(|(p, m)| format!("{} {} {} {:?} emission {:?} picture {}", p.role, p.name, m.shader, m.keywords.iter().filter(|k| theirs(k)).collect::<Vec<_>>(),
                    m.colors.get("_Emissive_Color"), p.shader_textures.keys().any(|k| k.eq_ignore_ascii_case("_Emissive_Tex")))).collect();
            if !on.is_empty() { drawn += 1; println!("KKUTS drawn {card}: {on:?}"); }
        }
        println!("KKUTS opened: with a KKUTS material={kkuts} with one of these={drawn}");
    }

    /// Which cards turn a part of her face or body off, or leave only its shadow (Material Editor renderer rows). Every card of
    /// `OK_LIVE_CARDS` is read; those with such a row are opened (looks only) and their marked parts are listed beside the rows, so
    /// a part put away without a row, and a row that puts nothing away, both show. The original compares names letter by letter.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn parts_the_cards_put_away() {
        use rayon::prelude::*;
        let list = std::fs::read_to_string(std::env::var("OK_LIVE_CARDS").unwrap()).unwrap();
        let cards: Vec<&str> = list.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let read: Vec<_> = cards.par_iter().map(|c| (*c, std::fs::read(c).map_err(|e| e.to_string()).and_then(|b| crate::appearance::live_test_renderer_rows(&b)))).collect();
        let (mut with, mut wrong, mut unread) = (0, 0, 0);
        for (card, rows) in read {
            let rows = match rows { Ok(r) => r, Err(e) => { unread += 1; println!("PUTAWAY unread {card}: {e}"); continue } };
            for r in rows.iter().filter(|r| r.0 != 0) { println!("PUTAWAY coordinate {card}: {r:?}"); }
            let mut said = std::collections::BTreeMap::new();
            for (_, name, property, value) in &rows { if matches!(property, 0 | 1) { said.insert((name.clone(), *property), value.clone()); } }
            let away: std::collections::BTreeSet<&str> = said.iter().filter(|((_, p), v)| (*p == 0 && *v != "1") || (*p == 1 && *v == "3")).map(|((n, _), _)| n.as_str()).collect();
            if away.is_empty() { continue; }
            with += 1;
            let now = open(std::path::Path::new(card), true);
            let of_part = |p: &SessionPart| p.source_renderer_names.join("+");
            let marked = |p: &SessionPart| p.source_material.as_ref().is_some_and(|m| m.float(crate::material_editor::TURNED_OFF) == Some(0.) || m.float("_OKRendererShadowMode") == Some(3.));
            let (gone, stay): (Vec<_>, Vec<_>) = now.parts.iter().filter(|p| of_her(p)).partition(|p| marked(p));
            let expected = |p: &SessionPart| !p.source_renderer_names.is_empty() && p.source_renderer_names.iter().all(|n| away.contains(n.as_str()));
            let mistaken: Vec<_> = gone.iter().filter(|p| !expected(p)).map(|p| of_part(p)).collect();
            let missed: Vec<_> = stay.iter().filter(|p| expected(p)).map(|p| of_part(p)).collect();
            let unmatched: Vec<_> = away.iter().filter(|n| !now.parts.iter().any(|p| p.source_renderer_names.iter().any(|r| r == *n))).collect();
            wrong += usize::from(!mistaken.is_empty() || !missed.is_empty());
            println!("PUTAWAY {card}\n    rows {said:?}\n    put away {:?}\n    stay {:?}\n    MISTAKEN {mistaken:?} MISSED {missed:?} on nothing of hers {unmatched:?}",
                gone.iter().map(|p| format!("{} {} [{}]", p.role, p.name, of_part(p))).collect::<Vec<_>>(), stay.iter().map(|p| p.name.as_str()).collect::<Vec<_>>());
        }
        println!("PUTAWAY cards={} with={with} unread={unread} wrong={wrong}", cards.len());
        assert_eq!(wrong, 0);
    }

    /// **A setting of the Material Editor page (body, face) is her opened with it.** Every kind of setting on every material of
    /// her own, and the skin programs that blend otherwise. What goes the way of another head (`head_fits`) is counted apart: its
    /// parts are compared by the test below. A body cut under its top is drawn masked whatever its program: with `OK_NO_BODY_COVER=1`
    /// it can blend otherwise. `OK_LOOKS_ONLY=cf_m_body`: one material. `OK_LIVE_CARDS`, `OK_TEST_GAME_ROOT`. Reverse: `OK_LOOKS_REVERSE=1`.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn material_settings_are_the_card_opened_with_them() {
        crate::live_face::set_keep(true);
        std::env::set_var("OK_NO_VIEW_MEMO", "1"); std::env::set_var("OK_NOCACHE", "1");
        let game = std::env::var("OK_TEST_GAME_ROOT").expect("OK_TEST_GAME_ROOT");
        let reverse = std::env::var_os("OK_LOOKS_REVERSE").is_some();
        let scratch = std::env::temp_dir().join(format!("ok-material-{}.png", std::process::id()));
        let (mut wrong, mut moved, mut heads, mut blends, mut copies, mut loads) = (0, 0, 0, 0, 0, Vec::new());
        for card in std::fs::read_to_string(std::env::var("OK_LIVE_CARDS").unwrap()).unwrap().lines().map(str::trim).filter(|l| !l.is_empty()) {
            let bytes = crate::oklib::working_card(&std::fs::read(card).unwrap()).unwrap();
            std::fs::write(&scratch, &bytes).unwrap();
            let mut live = open(&scratch, false);
            live.ensure_skel_export();
            let page = crate::appearance::live_test_materials(std::path::Path::new(&game), &scratch).unwrap();
            for material in page["materials"].as_array().unwrap().iter().filter(|m| m["object"] == 4 && std::env::var("OK_LOOKS_ONLY").map_or(true, |n| m["name"] == n.as_str())) {
                let name = material["name"].as_str().unwrap();
                let mut seen = std::collections::HashSet::new();
                let mut edits = Vec::new();
                for field in material["fields"].as_array().unwrap() {
                    let kind = field["kind"].as_str().unwrap_or("");
                    if !seen.insert(format!("{kind}{}", field["renderer_property"])) { continue; }
                    let was = &field["value"];
                    let values = match kind {
                        "shader" => ["KKUSSalpha", "KKUSS", "Koikano/main_skin"].iter().filter(|_| name.contains("body") || name.contains("face")).map(|s| serde_json::json!(s)).collect(),
                        "queue" => vec![serde_json::json!(3100)],
                        "float" => vec![serde_json::json!(was.as_f64().unwrap_or(0.) + 0.3)],
                        "color" => vec![serde_json::json!([0.9, 0.2, 0.3, 1.0])],
                        "keyword" | "renderer" => vec![serde_json::json!(!was.as_bool().unwrap_or(false))],
                        "renderer_state" => vec![serde_json::json!(if was.as_i64() == Some(0) { 1 } else { 0 })],
                        "rename" => vec![serde_json::json!("zz_other_name")],
                        "copy" => vec![serde_json::json!(true)],
                        _ => vec![],
                    };
                    for value in values {
                        let mut edit = field.clone();
                        for key in ["object", "coordinate", "slot"] { edit[key] = material[key].clone(); }
                        edit["material"] = serde_json::json!(name); edit["value"] = value;
                        edits.push(edit);
                    }
                }
                for edit in edits {
                    let what = format!("{name} {} {} = {}", edit["kind"], edit["property"], edit["value"]);
                    let written = match crate::appearance::live_test_material(&bytes, &edit) { Ok(b) => b, Err(e) => { println!("MATERIAL {what}: not written: {e}"); continue } };
                    // The edits before were each made on the card as it was: she is still drawn with the last.
                    if edit["kind"] == "copy" {
                        // OK_LOOKS_PACK=1: she is on screen as the OK card's own pack makes her.
                        std::fs::write(&scratch, &bytes).unwrap();
                        live = open(if std::env::var_os("OK_LOOKS_PACK").is_some() { std::path::Path::new(card) } else { &scratch }, false);
                        live.ensure_skel_export();
                    }
                    std::fs::write(&scratch, written).unwrap();
                    let mut now = open(&scratch, true);
                    // A material copied on her body and taken off again: her as the card opens.
                    if edit["kind"] == "copy" && changes(&live, &mut now, Asked::Her).is_err() && head_fits(&live, &mut now, false).is_ok() && now.layers.is_some() {
                        let mut put = |now: &mut OkSession, live: &mut OkSession| {
                            head_keep(now).unwrap();
                            let more = now.layers.as_ref().is_some_and(|l| l.more);
                            if !reverse { head_take(live, now).unwrap(); }
                            if more && !reverse { let mut again = open(&scratch, true); let found = changes(live, &mut again, Asked::Her).unwrap(); take(live, &again, &found); }
                            let left = changes(live, &mut open(&scratch, false), Asked::Her);
                            println!("MATERIAL {what}: {} bodies, left {left:?}", live.parts.iter().filter(|p| p.role == "body").count());
                            copies += 1; wrong += usize::from(left != Ok(Vec::new()));
                        };
                        println!("MATERIAL {what}: other looks follow: {}", now.layers.as_ref().is_some_and(|l| l.more));
                        put(&mut now, &mut live);
                        std::fs::write(&scratch, &bytes).unwrap();
                        let mut now = open(&scratch, true);
                        if !reverse {
                            assert!(changes(&live, &mut now, Asked::Her).is_err());
                            head_fits(&live, &mut now, false).unwrap();
                            put(&mut now, &mut live);
                        }
                        continue;
                    }
                    let found = match changes(&live, &mut now, Asked::Her) { Ok(f) => f, Err(e) => {
                        let head = head_fits(&live, &mut open(&scratch, true), false);
                        println!("MATERIAL {what}: {e}; as another head: {head:?}");
                        if head.is_ok() { heads += 1 } else { loads.push(what) }
                        continue
                    } };
                    let blend = found.iter().any(|(a, b)| live.parts[*a].blend != now.parts[*b].blend);
                    let names: Vec<_> = found.iter().map(|(i, _)| live.parts[*i].name.clone()).collect();
                    if !reverse { take(&mut live, &now, &found); }
                    // A renderer of hers that is turned off stays, marked, and the reader puts it away (KKPreviewPlainLooks.cpp).
                    let off = edit["kind"] == "renderer" && edit["value"] == false;
                    if off && !reverse {
                        let marked = live.parts.iter().filter(|p| p.source_material.as_ref().and_then(|m| m.float(crate::material_editor::TURNED_OFF)) == Some(0.)).count();
                        assert!(marked > 0, "{what}: nothing is marked as turned off");
                    }
                    let left = changes(&live, &mut open(&scratch, false), Asked::Her);
                    println!("MATERIAL {what}: {names:?} blend {blend}, left {left:?}");
                    blends += usize::from(blend); moved += usize::from(!found.is_empty()); wrong += usize::from(left != Ok(Vec::new()));
                }
            }
        }
        let _ = std::fs::remove_file(&scratch);
        println!("MATERIAL moved={moved} blends={blends} heads={heads} copies={copies} wrong={wrong} loads={loads:?}");
        assert!(moved > 0, "no setting moved anything");
        if std::env::var_os("OK_NO_BODY_COVER").is_some() { assert!(blends > 0, "nothing blended otherwise"); }
        if reverse { assert!(wrong > 0, "the comparison cannot tell"); } else { assert_eq!(wrong, 0); }
    }

    /// **Her with another head put on is her opened with that head.** Three heads of the installation's mods and the stock one after
    /// another on each card of `OK_LIVE_CARDS`: every part (what it is drawn with, its mesh, where it stands) and every bone against
    /// a full open. Reverse: `OK_LOOKS_REVERSE=1` puts none on -- every head must differ.
    #[test]
    #[ignore = "opens local character cards (OK_LIVE_CARDS, OK_TEST_GAME_ROOT)"]
    fn another_head_is_the_card_opened_with_it() {
        let game = std::env::var("OK_TEST_GAME_ROOT").expect("OK_TEST_GAME_ROOT");
        let library = std::path::PathBuf::from(std::env::var("OK_BASE_LIBRARY").expect("OK_BASE_LIBRARY"));
        crate::live_face::set_keep(true);
        std::env::set_var("OK_NOCACHE", "1");
        let reverse = std::env::var_os("OK_LOOKS_REVERSE").is_some();
        let scratch = std::env::temp_dir().join(format!("ok-head-{}.png", std::process::id()));
        let far = |a: &[[f32; 3]], b: &[[f32; 3]]| if a.len() != b.len() { f32::MAX } else { a.iter().zip(b).flat_map(|(a, b)| (0..3).map(move |i| (a[i] - b[i]).abs())).fold(0., f32::max) };
        let (mut wrong, mut compared) = (0, 0);
        for card in std::fs::read_to_string(std::env::var("OK_LIVE_CARDS").unwrap()).unwrap().lines().map(str::trim).filter(|l| !l.is_empty()) {
            let bytes = std::fs::read(card).unwrap();
            let write = |b: &[u8]| std::fs::write(&scratch, crate::oklib::working_card(b).unwrap()).unwrap();
            write(&bytes);
            // OK_LOOKS_PACK=1: she is on screen as the OK card's own pack makes her (another body, another list of bones): then only
            // her head is asked about.
            let pack = std::env::var_os("OK_LOOKS_PACK").is_some();
            let mut live = if pack { open(std::path::Path::new(card), false) } else { open(&scratch, false) };
            live.ensure_skel_export();
            let (face, body) = (live.shape_face.clone(), live.shape_body.clone());
            live.head_shaped = None; live.body_shaped = None; live.apply_shape(&body, &face);
            // Hair and accessories fixed to a bone keep the place they were opened in; they are drawn moved as far as that bone has
            // moved since (the reader's rigid sockets): so far, no more and no less.
            let bones: Vec<Option<crate::pose::Mat4>> = live.parts.iter().map(|p| p.rigid_follow_bone.as_deref().and_then(|b| crate::bone_world(live.body_skel.as_ref(), live.head_skel.as_ref(), b))).collect();
            println!("HEAD {card}: fixed head parts {:?}", live.parts.iter().filter(|p| p.role == "head" && p.rigid_follow_bone.is_some()).map(|p| p.name.clone()).collect::<Vec<_>>());
            for nth in 0..4 {
                let picked = if nth == 3 { crate::appearance::live_test_pick(&bytes, &library, "head", 0) } else { crate::appearance::live_test_pick_mod(&bytes, std::path::Path::new(&game), "head", nth) };
                match picked { Ok(b) => write(&b), Err(e) => { println!("HEAD {card} #{nth}: not picked: {e}"); continue } }
                let mut now = open(&scratch, true);
                if let Err(e) = changes(&live, &mut now, Asked::Her).map(|_| ()).and(Err::<(), _>(String::new())).or_else(|_| head_fits(&live, &mut now, pack)) { println!("HEAD {card} #{nth}: to be loaded: {e}"); wrong += 1; continue; }
                head_keep(&mut now).unwrap();
                if !reverse { if let Err(e) = head_take(&mut live, &mut now) { println!("HEAD {card} #{nth}: to be loaded: {e}"); wrong += 1; continue; } }
                let mut full = open(&scratch, false);
                full.ensure_skel_export();
                // As the reader puts it on: her body's and hair's physics go on (they hang on her body's bones), nothing is settled anew.
                live.apply_shape_live(&body, &face);
                full.head_shaped = None; full.body_shaped = None; full.apply_shape(&body, &face);
                let mut swinging = Vec::new();
                let (mut differ, mut left) = (Vec::new(), live.parts.iter().enumerate().filter(|(_, p)| p.role != RETIRED).collect::<Vec<_>>());
                for (at, n) in full.parts.iter().enumerate() {
                    let Some(k) = left.iter().position(|(_, p)| p.role == n.role && p.name == n.name && p.indices == n.indices) else { differ.push(format!("{} {} is missing", n.role, n.name)); continue };
                    let (i, p) = left.remove(k);
                    if pack && p.role != "head" { continue; }
                    // Her clothes' and hair's looks are not made here; where they stand is.
                    let looks = if of_her(p) { shape_differs(p, n).or_else(|| same_fields(p, n)).or_else(|| eyes_differ(p, n)) } else { None };
                    let carried = |from: &[[f32; 3]]| -> Vec<[f32; 3]> {
                        let mut at = from.to_vec();
                        if !of_her(p) { if let (Some(Some(was)), Some(is)) = (bones.get(i), p.rigid_follow_bone.as_deref().and_then(|b| crate::bone_world(live.body_skel.as_ref(), live.head_skel.as_ref(), b))) {
                            crate::pose::apply_mat(&mut at, &crate::pose::mat_mul_pub(&is, &crate::pose::mat_inv_pub(was)));
                        } }
                        at
                    };
                    let off = far(&carried(&p.positions), &n.positions);
                    let (a, b) = (live.skel_export.as_ref().unwrap(), full.skel_export.as_ref().unwrap());
                    // (What a renderer was built from is only asked of the new head: the others keep theirs, which goes with the rig they were built on.)
                    let drawn = if of_her(p) { far(&a.part_rest[i], &b.part_rest[at]) } else { 0. };
                    // A strand with physics of its own goes on swinging where the full open has settled it (C003: 0.6 mm): it has to be the
                    // same once it is settled too (below).
                    let swings = p.runtime_accessory.is_some() && off < 2e-3;
                    if swings && off > 2e-5 { swinging.push((i, at, off)); }
                    if looks.is_some() || (off > 2e-5 && !swings) || drawn > 2e-5 || p.weights != n.weights || p.bone_idx != n.bone_idx || a.part_bone_idx[i].iter().flatten().map(|b| &a.bones[*b as usize].name).ne(b.part_bone_idx[at].iter().flatten().map(|k| &b.bones[*k as usize].name)) || p.mouth_patterns != n.mouth_patterns || p.eye_patterns != n.eye_patterns {
                        differ.push(format!("{} {}: {looks:?} moved {off} drawn {drawn}", p.role, p.name));
                    }
                }
                if pack { differ.retain(|d| d.starts_with("head ") || d.starts_with("bone")); left.retain(|(_, p)| p.role == "head"); }
                differ.extend(left.iter().map(|(_, p)| format!("{} {} is left", p.role, p.name)));
                let of_body: Vec<String> = full.body_rest.as_ref().map(|s| s.names.iter().map(|n| n.to_string()).collect()).unwrap_or_default();
                for b in &full.skel_export.as_ref().unwrap().bones {
                    if pack && of_body.contains(&b.name) { continue; }
                    let Some(a) = live.skel_export.as_ref().unwrap().bones.iter().find(|a| a.name == b.name) else { differ.push(format!("bone {} is missing", b.name)); continue };
                    let off = |a: &[f32], b: &[f32]| a.iter().zip(b).any(|(a, b)| (a - b).abs() > 1e-4);
                    if a.name != b.name || off(&a.pose_pos, &b.pose_pos) || off(&a.pose_rot, &b.pose_rot) || off(&a.pose_scl, &b.pose_scl) || off(&a.rest_pos, &b.rest_pos) { differ.push(format!("bone {}", b.name)); }
                }
                if !swinging.is_empty() {
                    live.head_shaped = None; live.body_shaped = None; live.apply_shape(&body, &face);
                    for &(i, at, was) in &swinging {
                        let off = far(&live.parts[i].positions, &full.parts[at].positions);
                        if off > 2e-5 { differ.push(format!("{} {}: moved {was}, settled {off}", full.parts[at].role, full.parts[at].name)); }
                    }
                    println!("HEAD {card} #{nth}: {} parts still swinging, {:.2} mm at most", swinging.len(), swinging.iter().map(|s| s.2).fold(0., f32::max) * 1e3);
                }
                println!("HEAD {card} #{nth}: {} parts, {} differ {:?}, sliders {}", full.parts.len(), differ.len(), &differ[..differ.len().min(8)], live.live_face.is_some());
                compared += 1; wrong += usize::from(!differ.is_empty() || (!reverse && live.live_face.is_some() != full.live_face.is_some()));
            }
        }
        let _ = std::fs::remove_file(&scratch);
        println!("HEAD compared={compared} wrong={wrong}");
        assert!(compared > 0);
        if reverse { assert_eq!(wrong, compared, "the comparison cannot tell"); } else { assert_eq!(wrong, 0); }
    }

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
            let same = changes(&live, &mut open(path, true), Asked::Her);
            let mask = |s: &OkSession| s.parts.iter().find(|p| p.role == "body").map(|p| (p.alpha_mask.as_ref().map(Vec::len), p.blend.clone()));
            println!("LOOKS {card}: two full opens {:?}, masks {:?} {:?} {:?}", changes(&live, &mut open(path, false), Asked::Her), mask(&live), mask(&open(path, false)), mask(&open(path, true)));
            println!("LOOKS {card}: full open {full:.0} ms, unchanged {same:?}");
            if same != Ok(Vec::new()) { wrong += 1; }
            let mut bytes = std::fs::read(path).unwrap();
            let library = std::path::PathBuf::from(std::env::var("OK_BASE_LIBRARY").unwrap());
            for (key, nth) in PICKS {
                let before = bytes.clone();
                // OK_LOOKS_MODS=<game>: a mod's item of each kind instead, which the card's own pack knows nothing of.
                let picked = match std::env::var("OK_LOOKS_MODS") { Ok(game) => crate::appearance::live_test_pick_mod(&bytes, std::path::Path::new(&game), key, nth), _ => crate::appearance::live_test_pick(&bytes, &library, key, nth) };
                match picked { Ok(b) => bytes = b, Err(e) => { println!("LOOKS {card} {key}: not picked: {e}"); continue } };
                // As the reader writes it: without the pack, opened from the library and the installation (OK_LOOKS_PACK=1: with it).
                if std::env::var_os("OK_LOOKS_PACK").is_some() { std::fs::write(&scratch, &bytes) } else { std::fs::write(&scratch, crate::oklib::working_card(&bytes).unwrap()) }.unwrap();
                crate::okstrict::take_open_gaps();
                let began = std::time::Instant::now();
                let mut now = open(&scratch, true);
                let took = began.elapsed().as_secs_f64() * 1000.;
                println!("LOOKS {card} {key}: gaps {:?}", crate::okstrict::take_open_gaps());
                assert!(now.parts.iter().all(of_her), "a looks open made hair, accessories or clothes");
                let found = match changes(&live, &mut now, Asked::Her) { Ok(f) => f, Err(e) => { println!("LOOKS {card} {key}: {took:.0} ms, to be loaded: {e}"); wrong += 1; bytes = before; continue } };
                let names: Vec<_> = found.iter().map(|(i, _)| live.parts[*i].name.clone()).collect();
                if !reverse { take(&mut live, &now, &found); }
                let left = changes(&live, &mut open(&scratch, false), Asked::Her);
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
