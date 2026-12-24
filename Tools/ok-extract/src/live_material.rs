//! **A number or a colour of her face's or body's Material Editor page is on her the frame it is set** (the user, 2026-12-23).
//! The reader puts it into the materials she is drawn with (KKPreviewLiveMaterial.cpp); this says which parts are drawn with the
//! material named. The card is written behind it and her looks are opened as before (looks.rs): that open has the last word.
use crate::session::OkSession;

/// The parts of her (Material Editor's object 4) whose material is `name`, as the page names it, and her garments drawn with her
/// body's own.
fn parts(all: &[crate::session::SessionPart], name: &str) -> Vec<usize> {
    let key = |n: &str| crate::card::me_mat_key(n);
    let hers = |p: &&(usize, &crate::session::SessionPart)| crate::material_editor::me_object_type(&p.1.role) == Some(4);
    let first_body = all.iter().position(|p| p.role == "body");
    let all: Vec<_> = all.iter().enumerate().collect();
    let mut found: Vec<usize> = all.iter().filter(hers).filter(|(_, p)| p.source_material.as_ref().is_some_and(|m| key(&m.name) == key(name))).map(|(i, _)| *i).collect();
    // A head part's prefab can name its material otherwise than Material Editor's rows do.
    if found.is_empty() {
        found = all.iter().filter(hers).filter(|(_, p)| p.role == "head" && crate::material_editor::me_face_mat_names(&p.name).iter().any(|n| key(n) == key(name))).map(|(i, _)| *i).collect();
    }
    // They are drawn with the first body's.
    if first_body.is_some_and(|b| found.contains(&b)) { found.extend(all.iter().filter(|(_, p)| p.draws_body).map(|(i, _)| *i)); }
    found
}

/// The numbers of those parts; how many there are (which can be more than `cap`).
#[no_mangle]
pub unsafe extern "C" fn ok_session_live_material_parts(s: *const OkSession, name: *const std::ffi::c_char, out: *mut i32, cap: i32) -> i32 {
    let Some(s) = s.as_ref() else { return 0 };
    if name.is_null() || out.is_null() { return 0; }
    let found = parts(&s.parts, &std::ffi::CStr::from_ptr(name).to_string_lossy());
    for (k, i) in found.iter().take(cap.max(0) as usize).enumerate() { *out.add(k) = *i as i32; }
    found.len() as i32
}

/// Whether the colour of head part `part` is in its texture and not in its material (`live_face::has_colour_in_picture`).
/// OK_LINE_COLOUR_TWICE=1: never, as before 2026-12-24 (a second colour is laid over the first; what the smoke test must notice).
#[no_mangle]
pub unsafe extern "C" fn ok_session_live_colour_in_picture(s: *const OkSession, part: i32) -> i32 {
    if std::env::var_os("OK_LINE_COLOUR_TWICE").is_some() { return 0; }
    s.as_ref().and_then(|s| s.parts.get(part as usize)).filter(|p| p.role == "head")
        .and_then(|p| p.png.as_deref().map(|png| crate::live_face::has_colour_in_picture(&p.name, png))).unwrap_or(false) as i32
}

/// The parts of her drawn by the renderer the page calls `name`.
fn drawn_by(all: &[crate::session::SessionPart], name: &str) -> Vec<usize> {
    all.iter().enumerate().filter(|(_, p)| crate::material_editor::me_object_type(&p.role) == Some(4) && p.source_renderer_names.iter().any(|n| n.eq_ignore_ascii_case(name))).map(|(i, _)| i).collect()
}
/// As `ok_session_live_material_parts`, by renderer.
#[no_mangle]
pub unsafe extern "C" fn ok_session_live_renderer_parts(s: *const OkSession, name: *const std::ffi::c_char, out: *mut i32, cap: i32) -> i32 {
    let Some(s) = s.as_ref() else { return 0 };
    if name.is_null() || out.is_null() { return 0; }
    let found = drawn_by(&s.parts, &std::ffi::CStr::from_ptr(name).to_string_lossy());
    for (k, i) in found.iter().take(cap.max(0) as usize).enumerate() { *out.add(k) = *i as i32; }
    found.len() as i32
}

/// What each normal of `part` moves by from how its mesh was built to `to`.
fn turned(part: &crate::session::SessionPart, to: &[[f32; 3]]) -> Option<Vec<[f32; 3]>> {
    (to.len() == part.rest_normals.len()).then(|| to.iter().zip(&part.rest_normals).map(|(a, b)| [a[0] - b[0], a[1] - b[1], a[2] - b[2]]).collect())
}
/// Her part's normals with Material Editor's "recalculate normals", as moves of the mesh it was built with: worked out here
/// (`now` null) or taken from the part `at` of her looks as the card has them now. `out`: 3 floats a vertex. How many vertices;
/// 0: they do not fit.
#[no_mangle]
pub unsafe extern "C" fn ok_session_live_normals(live: *const OkSession, part: i32, now: *const OkSession, at: i32, out: *mut f32, cap: i32) -> i32 {
    let Some(p) = live.as_ref().and_then(|s| s.parts.get(part as usize)) else { return 0 };
    let moves = match now.as_ref() {
        Some(now) => now.parts.get(at as usize).and_then(|n| turned(p, &n.rest_normals)),
        None => turned(p, &crate::pregnancy::recalculate_normals(&p.rest_positions, &p.indices, &p.rest_normals)),
    };
    let Some(moves) = moves else { return 0 };
    if !out.is_null() && cap as usize >= moves.len() * 3 { for (k, v) in moves.iter().flatten().enumerate() { *out.add(k) = *v; } }
    moves.len() as i32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionPart;

    #[test]
    fn a_material_is_found_by_the_name_the_page_has_for_it() {
        let part = |role: &str, name: &str, material: &str| {
            let mut mesh = crate::unity::ExtractedMesh::default();
            mesh.mat = Some(crate::unity::MeshMaterial { name: material.into(), ..Default::default() });
            let mut p = SessionPart::from_mesh(role, &mesh, "opaque", true);
            p.name = name.into();
            p
        };

        let mut s = [part("body", "o_body_a", "cf_m_body"), part("body", "o_body_a", "cf_m_body.MECopy1"), part("head", "cf_O_face", "cf_m_face_00 (Instance)"),
            part("head", "cf_O_mayuge", "another"), part("clothes_top", "o_top", "cf_m_body"), part("clothes_socks", "o_thigh", "sock")];
        s[5].draws_body = true;
        assert_eq!(parts(&s, "cf_m_body"), [0, 5]);
        assert_eq!(parts(&s, "cf_m_body.MECopy1"), [1]);
        assert_eq!(parts(&s, "cf_m_face_00"), [2]);
        assert_eq!(parts(&s, "cf_m_mayuge_00"), [3]);
        assert!(parts(&s, "cf_m_eyeline_down").is_empty());
    }
}
