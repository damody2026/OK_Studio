//! **Skin that comes out through her top is cut away with the body's `_AlphaMask`, as the original does for the skin its
//! garments' masks name** (user, 2026-12-22: after the bind-pose fix of 01d2bc644 a few spots of skin still showed at the
//! sides of KK_388415's bust, and her nipples stood out of her jacket -- the original shows the same, the reader must not).
//!
//! The cloth push (`belly_bulge::cover`) lifts cloth over her breasts, but a garment's vertices are a centimetre or two
//! apart: no push of them covers a nipple 2 cm out between them (on that card it moved the jacket 11 mm and every nipple
//! vertex was still seen). So the skin itself goes, the way `ChaControl.ChangeAlphaMask` does it: `Koikano/main_skin`
//! clips `min(max(r, 1-_alpha_a), max(g, 1-_alpha_b))`, `_alpha_a` on while her top is fully worn and `_alpha_b` while
//! it is worn at all (`ChaFileDefine.alphaState`). Into the red channel goes the skin poking out of the top she wears in
//! state 0, into the green the skin poking out of what she wears half undressed (state 1); her own card's mask is kept
//! (min). Undressed, both channels are off and nothing is cut, as in the original.
//!
//! What is cut, per body vertex, her pose and shape as she opens (only her top's opaque cloth counts: its MainTex alpha):
//! - **breast skin that pokes out** (led by a breast or nipple bone, `cf_s_bust01..03`/`bnip`): the top's surface lies
//!   behind the skin along its normal, within `BUST_POKE_M`, facing the same way (`AGREE`; an arm beside a top faces it).
//!   Not within `EDGE_KEEP_M` of the garment's open border (a neckline, a collar, a cuff), unless it is her breast well out
//!   of the cloth (the fold under KK_388415's breast: the cloth is right behind it).
//! - **breast skin just under the cloth** (`SLACK_M`): her breasts settle outward under it once her physics runs, which
//!   the pose she opens in does not show.
//! - **torso skin shut in**: within `SHUT_NEAR_M` of the cloth, `SHUT` of its outward rays meet it (her sides under the
//!   jacket, which her breasts' physics brings into sight through its seams).
//! - skin just under the cloth next to any of those (`TUCK_M`, one ring), so the cut ends under the cloth and not in a
//!   sliver along the seam.
//! - **never next to bare skin one can see** (the last three kinds): a triangle from a cut vertex to a kept one is
//!   clipped up to half way, and beside visible skin that opens a hole showing the inside of the cloth. Skin is seen when a
//!   look from the side or from above reaches it past no cloth (`SEEN_FACING`, `SEEN_REACH_M`).
//! Why not torso pokes, why the border and the seen test (2026-12-22, the 101 CrowdAPNG cards): cutting torso skin that
//! poked out, or skin by a neckline, darkened C090's V neck, C031's kimono V, the collars of C088 and C000, the necklines
//! of C013 and C029 and C051's cuff. Keeping skin near any border instead left KK_388415's side spots (the armhole).
//! KK_388415 (2026-12-22): ~1970 of her 9437 body vertices; the cut costs 20..60 ms of an open.
use crate::pose::{mat_mul_pub, Mat4};
use crate::session::{OkSession, SessionPart};

/// The farthest the top may lie behind skin that comes out through it (a nipple stands about 2 cm out of it).
const POKE_M: f32 = 0.025;
/// Skin this near under the cloth, next to skin that pokes out, is cut with it.
const TUCK_M: f32 = 0.004;
/// Pokes out at least this far (class 6, for the dump; the edge rule is the same for both).
const EDGE_POKE_M: f32 = 0.004;
/// Nothing this near the cloth's own edge (its open border, in space) is cut.
const EDGE_KEEP_M: f32 = 0.015;
/// Bare skin is seen when a look this much towards it (cosine) reaches it past no cloth within this far.
const SEEN_FACING: f32 = 0.2;
const SEEN_REACH_M: f32 = 0.3;
/// Torso skin within `SHUT_NEAR_M` of cloth is shut in when at least `SHUT` of its outward rays meet the cloth within
/// `SHUT_REACH_M`.
const SHUT_NEAR_M: f32 = 0.06;
const SHUT: f32 = 0.9;
const SHUT_REACH_M: f32 = 0.15;
/// Directions over the sphere (Fibonacci).
fn sphere(n: usize) -> Vec<[f32; 3]> {
    let golden = std::f32::consts::PI * (3. - 5f32.sqrt());
    (0..n).map(|i| { let y = 1. - 2. * (i as f32 + 0.5) / n as f32; let r = (1. - y * y).max(0.).sqrt(); let a = golden * i as f32; [r * a.cos(), y, r * a.sin()] }).collect()
}
/// Her breasts come out further: KK_388415's lower outer breast lies 2.6..4.5 cm, her under-breast 5.9 cm, out of her jacket as she opens.
const BUST_POKE_M: f32 = 0.07;
/// Breast skin this near under the cloth is cut too: her breasts settle outward under it as her physics runs (KK_388415:
/// 2..8 mm out at the lower outer side, the spots seen from behind).
const SLACK_M: f32 = 0.02;
/// Cosine between her skin's normal and the top's at the hit: the top wraps that skin.
const AGREE: f32 = 0.3;
/// Texture alpha below this is a hole in the cloth (the masked clothes cutoff).
const OPAQUE: f32 = 0.5;
/// Mask size when her card brings none.
const MASK_SIZE: u32 = 1024;

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn unit(a: [f32; 3]) -> [f32; 3] { let l = dot(a, a).sqrt(); if l > 1e-12 { [a[0] / l, a[1] / l, a[2] / l] } else { [0.; 3] } }
fn point(m: &Mat4, v: [f32; 3]) -> [f32; 3] { [0, 1, 2].map(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3]) }
fn along(m: &Mat4, v: [f32; 3]) -> [f32; 3] { [0, 1, 2].map(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2]) }

/// Posed positions and normals from per-vertex blended skin matrices.
fn skin(rest: &[[f32; 3]], normals: &[[f32; 3]], bones: &[[u16; 4]], weights: &[[f32; 4]], skins: &[Mat4]) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let mut p = Vec::with_capacity(rest.len());
    let mut n = Vec::with_capacity(rest.len());
    for v in 0..rest.len() {
        let (Some(b), Some(w)) = (bones.get(v), weights.get(v)) else { p.push(rest[v]); n.push([0.; 3]); continue };
        let (mut a, mut d) = ([0f32; 3], [0f32; 3]);
        for k in 0..4 {
            if w[k] <= 0. { continue; }
            let Some(m) = skins.get(b[k] as usize) else { continue };
            let q = point(m, rest[v]);
            let r = normals.get(v).map(|x| along(m, *x)).unwrap_or([0.; 3]);
            for i in 0..3 { a[i] += w[k] * q[i]; d[i] += w[k] * r[i]; }
        }
        p.push(a); n.push(unit(d));
    }
    (p, n)
}

/// A garment as it is drawn as she opens: positions and normals in her skeleton space.
fn posed_garment(session: &OkSession, part: &SessionPart) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>)> {
    if let Some(runtime) = part.runtime_accessory.as_ref() {
        let head = session.head_full_posed.as_ref().or(session.head_skel.as_ref());
        let (mesh, palette) = runtime.export_skin_palette(runtime.skin_body(session.body_skel.as_ref(), None), head)?;
        if mesh.rest_positions.len() != part.rest_positions.len() { return None; }
        return Some(skin(&mesh.rest_positions, &part.rest_normals, &mesh.bone_idx, &mesh.weights, &palette));
    }
    if part.skel_kind == 1 && !part.bind_poses.is_empty() {
        let skel = session.body_skel.as_ref()?;
        let skins: Vec<Mat4> = part.bind_poses.iter().enumerate().map(|(i, b)| skel.worlds.get(i).map(|w| mat_mul_pub(w, b)).unwrap_or(*b)).collect();
        return Some(skin(&part.rest_positions, &part.rest_normals, &part.bone_idx, &part.weights, &skins));
    }
    None
}

/// Möller–Trumbore, both faces: (t, u, v).
fn ray_tri(o: [f32; 3], d: [f32; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> Option<(f32, f32, f32)> {
    let (e1, e2) = (sub(b, a), sub(c, a));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-14 { return None; }
    let inv = 1. / det;
    let s = sub(o, a);
    let u = dot(s, p) * inv;
    if !(0.0..=1.0).contains(&u) { return None; }
    let q = cross(s, e1);
    let v = dot(d, q) * inv;
    if v < 0. || u + v > 1. { return None; }
    Some((dot(e2, q) * inv, u, v))
}

/// One state's cloth: its triangles (positions, normals, uv, which garment's alpha) in cells `CELL` wide.
struct Cloth { tri: Vec<([f32; 3], [f32; 3], [f32; 3], [f32; 3], [[f32; 2]; 3], usize)>, grid: std::collections::HashMap<[i32; 3], Vec<u32>>, alpha: Vec<Option<image::RgbaImage>>,
    /// The garments' open border (edges of one triangle only, copies of one place welded), in cells like `grid`.
    border: Vec<([f32; 3], [f32; 3])>, border_grid: std::collections::HashMap<[i32; 3], Vec<u32>> }
const CELL: f32 = 0.02;
fn key(p: [f32; 3]) -> [i32; 3] { p.map(|v| (v / CELL).floor() as i32) }

impl Cloth {
    /// The nearest opaque cloth along `d` from `o` within (0, reach], facing as `n` does: its distance.
    fn hit(&self, o: [f32; 3], d: [f32; 3], n: [f32; 3], reach: f32) -> Option<f32> {
        let (a, b) = (key(o), key([o[0] + d[0] * reach, o[1] + d[1] * reach, o[2] + d[2] * reach]));
        let mut best: Option<f32> = None;
        let mut seen = std::collections::HashSet::new();
        for x in a[0].min(b[0])..=a[0].max(b[0]) { for y in a[1].min(b[1])..=a[1].max(b[1]) { for z in a[2].min(b[2])..=a[2].max(b[2]) {
            let Some(list) = self.grid.get(&[x, y, z]) else { continue };
            for &i in list {
                if !seen.insert(i) { continue; }
                let (p0, p1, p2, tn, uv, g) = &self.tri[i as usize];
                let Some((t, u, v)) = ray_tri(o, d, *p0, *p1, *p2) else { continue };
                if t <= 1e-5 || t > reach || best.is_some_and(|b| t >= b) { continue; }
                if dot(*tn, n) < AGREE { continue; }
                if let Some(img) = self.alpha[*g].as_ref() {
                    let w = 1. - u - v;
                    let s = [uv[0][0] * w + uv[1][0] * u + uv[2][0] * v, uv[0][1] * w + uv[1][1] * u + uv[2][1] * v];
                    let (iw, ih) = (img.width() as f32, img.height() as f32);
                    let px = ((s[0].rem_euclid(1.)) * iw).floor().clamp(0., iw - 1.) as u32;
                    let py = (((1. - s[1]).rem_euclid(1.)) * ih).floor().clamp(0., ih - 1.) as u32;
                    if (img.get_pixel(px, py)[3] as f32 / 255.) < OPAQUE { continue; }
                }
                best = Some(t);
            }
        } } }
        best
    }

    /// Whether any opaque cloth (either face) lies along `d` from `o` within `reach`, walking the cells the ray crosses
    /// (triangles are listed in every cell their box meets).
    fn blocks(&self, o: [f32; 3], d: [f32; 3], reach: f32) -> bool {
        let steps = (reach / (CELL * 0.3)).ceil() as usize;
        let mut last = [i32::MIN; 3];
        let mut seen = std::collections::HashSet::new();
        for s in 0..=steps {
            let f = reach * s as f32 / steps as f32;
            let k = key([o[0] + d[0] * f, o[1] + d[1] * f, o[2] + d[2] * f]);
            if k == last { continue; }
            last = k;
            let Some(list) = self.grid.get(&k) else { continue };
            for &i in list {
                if !seen.insert(i) { continue; }
                let (p0, p1, p2, _, uv, g) = &self.tri[i as usize];
                let Some((t, u, v)) = ray_tri(o, d, *p0, *p1, *p2) else { continue };
                if t <= 1e-4 || t > reach { continue; }
                if let Some(img) = self.alpha[*g].as_ref() {
                    let w = 1. - u - v;
                    let s = [uv[0][0] * w + uv[1][0] * u + uv[2][0] * v, uv[0][1] * w + uv[1][1] * u + uv[2][1] * v];
                    let (iw, ih) = (img.width() as f32, img.height() as f32);
                    let px = ((s[0].rem_euclid(1.)) * iw).floor().clamp(0., iw - 1.) as u32;
                    let py = (((1. - s[1]).rem_euclid(1.)) * ih).floor().clamp(0., ih - 1.) as u32;
                    if (img.get_pixel(px, py)[3] as f32 / 255.) < OPAQUE { continue; }
                }
                return true;
            }
        }
        false
    }

    /// Whether cloth lies within `r` of `p` at all (cells).
    fn near(&self, p: [f32; 3], r: f32) -> bool {
        let n = (r / CELL).ceil() as i32;
        let k = key(p);
        for x in k[0] - n..=k[0] + n { for y in k[1] - n..=k[1] + n { for z in k[2] - n..=k[2] + n {
            if self.grid.contains_key(&[x, y, z]) { return true; }
        } } }
        false
    }

    /// Whether the garments' open border passes within `r` of `p`.
    fn near_border(&self, p: [f32; 3], r: f32) -> bool {
        let n = (r / CELL).ceil() as i32;
        let k = key(p);
        for x in k[0] - n..=k[0] + n { for y in k[1] - n..=k[1] + n { for z in k[2] - n..=k[2] + n {
            let Some(list) = self.border_grid.get(&[x, y, z]) else { continue };
            for &i in list {
                let (a, b) = self.border[i as usize];
                let (ab, ap) = (sub(b, a), sub(p, a));
                let t = (dot(ap, ab) / dot(ab, ab).max(1e-12)).clamp(0., 1.);
                let d = sub(ap, [ab[0] * t, ab[1] * t, ab[2] * t]);
                if dot(d, d) <= r * r { return true; }
            }
        } } }
        false
    }
}

/// Her top's garments shown with her top in `top_state` (the rest of her clothes worn), drawn as she opens.
fn cloth_for(session: &OkSession, body: usize, top_state: u8, decoded: &mut std::collections::HashMap<usize, Option<image::RgbaImage>>) -> Option<Cloth> {
    let states = [top_state, 0, 0, 0, 0, 0, 0, 0, 0];
    let mut cloth = Cloth { tri: Vec::new(), grid: Default::default(), alpha: Vec::new(), border: Vec::new(), border_grid: Default::default() };
    for (i, part) in session.parts.iter().enumerate() {
        if i == body || part.role != "clothes_top" || part.shader_kind == 5 { continue; }
        if matches!(part.blend.as_str(), "translucent" | "alphacomposite" | "additive") { continue; }
        if !crate::unity::state_nodes_shown(&part.runtime_textures, &states) { continue; }
        let Some((p, n)) = posed_garment(session, part) else { continue };
        let g = cloth.alpha.len();
        let alpha = decoded.entry(i).or_insert_with(|| {
            if part.blend != "masked" { return None; }
            part.png.as_ref().and_then(|png| crate::teximg::load_from_memory(png).ok()).map(|i| i.into_rgba8())
        }).clone();
        cloth.alpha.push(alpha);
        let st = part.main_tex_st;
        let uv = |j: usize| part.uvs.get(j).map(|t| [t[0] * st[0] + st[2], t[1] * st[1] + st[3]]).unwrap_or([0.; 2]);
        for t in part.indices.chunks_exact(3) {
            let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
            if a >= p.len() || b >= p.len() || c >= p.len() { continue; }
            // The garment's own normal there (its vertices', so a two-sided cloth still says which way is out).
            let tn = unit([n[a][0] + n[b][0] + n[c][0], n[a][1] + n[b][1] + n[c][1], n[a][2] + n[b][2] + n[c][2]]);
            let index = cloth.tri.len() as u32;
            cloth.tri.push((p[a], p[b], p[c], tn, [uv(a), uv(b), uv(c)], g));
            let (lo, hi) = (key([p[a][0].min(p[b][0]).min(p[c][0]), p[a][1].min(p[b][1]).min(p[c][1]), p[a][2].min(p[b][2]).min(p[c][2])]),
                key([p[a][0].max(p[b][0]).max(p[c][0]), p[a][1].max(p[b][1]).max(p[c][1]), p[a][2].max(p[b][2]).max(p[c][2])]));
            for x in lo[0]..=hi[0] { for y in lo[1]..=hi[1] { for z in lo[2]..=hi[2] { cloth.grid.entry([x, y, z]).or_default().push(index); } } }
        }
        // Its open border: weld copies of one place (UV seams), then the edges only one triangle has.
        let weld: Vec<[i64; 3]> = p.iter().map(|q| q.map(|v| (v * 10000.).round() as i64)).collect();
        let mut edges: std::collections::HashMap<([i64; 3], [i64; 3]), (u32, usize, usize)> = Default::default();
        for t in part.indices.chunks_exact(3) {
            for (a, b) in [(t[0] as usize, t[1] as usize), (t[1] as usize, t[2] as usize), (t[2] as usize, t[0] as usize)] {
                if a >= p.len() || b >= p.len() || weld[a] == weld[b] { continue; }
                let k = if weld[a] < weld[b] { (weld[a], weld[b]) } else { (weld[b], weld[a]) };
                let e = edges.entry(k).or_insert((0, a, b)); e.0 += 1;
            }
        }
        for (count, a, b) in edges.into_values() {
            if count != 1 { continue; }
            let index = cloth.border.len() as u32;
            cloth.border.push((p[a], p[b]));
            let (lo, hi) = (key([p[a][0].min(p[b][0]), p[a][1].min(p[b][1]), p[a][2].min(p[b][2])]), key([p[a][0].max(p[b][0]), p[a][1].max(p[b][1]), p[a][2].max(p[b][2])]));
            for x in lo[0]..=hi[0] { for y in lo[1]..=hi[1] { for z in lo[2]..=hi[2] { cloth.border_grid.entry([x, y, z]).or_default().push(index); } } }
        }
    }
    (!cloth.tri.is_empty()).then_some(cloth)
}

/// Which of her body's vertices this cloth cuts (see the module).
fn cut(cloth: &Cloth, p: &[[f32; 3]], n: &[[f32; 3]], indices: &[u32], chest: &[bool], torso: &[bool], bust: &[bool], breast: &[bool], names: &[String]) -> Vec<bool> {
    use rayon::prelude::*;
    let dirs = sphere(48);
    // 0 bare (no cloth near either way), 1 under the cloth within TUCK_M, 2 pokes out a little, 3 under it deeper,
    // 4 shut in, 5 breast skin within SLACK_M under it, 6 pokes out EDGE_POKE_M or more.
    let class: Vec<u8> = crate::session::native_parallel_work(|| (0..p.len()).into_par_iter().map(|v| {
        if dot(n[v], n[v]) < 0.5 { return 0; }
        let back = [-n[v][0], -n[v][1], -n[v][2]];
        if cloth.hit(p[v], n[v], n[v], POKE_M).is_some_and(|t| t <= TUCK_M) { return 1; }
        let on_bust = bust.get(v).copied().unwrap_or(false);
        // Only her breasts' skin is cut where it pokes out or lies just under: past a cuff or a collar the cloth's
        // inside (or its outline) would show.
        let under_at = if chest.get(v).copied().unwrap_or(false) {
            if let Some(t) = cloth.hit(p[v], back, n[v], if on_bust { BUST_POKE_M } else { POKE_M }) { return if t >= EDGE_POKE_M { 6 } else { 2 }; }
            let under_at = cloth.hit(p[v], n[v], n[v], POKE_M);
            // Her breasts move under the cloth once her physics settles (they sag): skin of hers this near under it goes too.
            if on_bust && under_at.is_some_and(|t| t <= SLACK_M) { return 5; }
            under_at
        } else { None };
        // Her torso's skin the cloth closes off all round (KK_388415's sides under her jacket, which her breasts'
        // physics brings into sight through its seams).
        if torso.get(v).copied().unwrap_or(false) && cloth.near(p[v], SHUT_NEAR_M) {
            let o = [p[v][0] + n[v][0] * 1e-3, p[v][1] + n[v][1] * 1e-3, p[v][2] + n[v][2] * 1e-3];
            let (mut total, mut shut) = (0usize, 0usize);
            for d in dirs.iter().filter(|d| dot(**d, n[v]) > 0.1) {
                total += 1;
                if cloth.blocks(o, *d, SHUT_REACH_M) { shut += 1; } else if (total - shut) as f32 > (1. - SHUT) * 24. { break; }
            }
            if total >= 12 && shut as f32 >= SHUT * total as f32 { return 4; }
        }
        if under_at.is_some() { 3 } else { 0 }
    }).collect());
    // Neighbours; copies of one place (UV seams) count as one another's.
    let mut nbr: Vec<Vec<u32>> = vec![Vec::new(); p.len()];
    for t in indices.chunks_exact(3) {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if (a as usize) < p.len() && (b as usize) < p.len() { nbr[a as usize].push(b); nbr[b as usize].push(a); }
        }
    }
    let mut same: std::collections::HashMap<[i64; 3], Vec<u32>> = Default::default();
    for (j, q) in p.iter().enumerate() { same.entry(q.map(|v| (v * 20000.).round() as i64)).or_default().push(j as u32); }
    for group in same.values().filter(|g| g.len() > 1) { for &a in group { for &b in group { if a != b { nbr[a as usize].push(b); } } } }
    // Bare skin next to skin that pokes out: open (the cloth's own edge: past a cuff, above a neckline -- most of its
    // outward half sees no cloth), or closed in (the fold under her breast, the jacket in front of it and below).
    // Nothing within EDGE_KEEP_M of the cloth's own edge (a neckline, a collar, a cuff, a hem: the garment mesh's open
    // border) is cut, or the cut shows the inside of the cloth there -- its lining, its binding (C013, C029, C088, C000,
    // C090, 2026-12-22).
    let near_edge: Vec<bool> = crate::session::native_parallel_work(|| (0..p.len()).into_par_iter().map(|v| matches!(class[v], 2 | 6) && cloth.near_border(p[v], EDGE_KEEP_M)).collect());
    let mut out = vec![false; p.len()];
    for v in 0..p.len() {
        let away = !near_edge[v];
        // Poking out, away from the cloth's own edge.
        if matches!(class[v], 2 | 6) && away { out[v] = true; }
        // Her breast itself well out of the cloth: the cloth is right behind it, whatever lies beside (under her breast
        // the skin below opens to the jacket's hem).
        if class[v] == 6 && breast.get(v).copied().unwrap_or(false) { out[v] = true; }
        // Shut in by the cloth all round.
        if class[v] == 4 { out[v] = true; }
        // Breast skin just under the cloth, away from its edge.
        if class[v] == 5 && away && !nbr[v].iter().any(|&j| class[j as usize] == 0) { out[v] = true; }
    }
    let poked = out.clone();
    for v in 0..p.len() { if class[v] == 1 && !near_edge[v] && nbr[v].iter().any(|&j| poked[j as usize]) { out[v] = true; } }
    // Copies of one place agree.
    for group in same.values().filter(|g| g.len() > 1) { if group.iter().any(|&j| out[j as usize]) { for &j in group { out[j as usize] = true; } } }
    // A triangle from a cut vertex to a kept one is clipped up to half way: next to bare skin one can see, that opens a
    // hole in her visible skin and shows the inside of the cloth past it (dark marks at C029's neckline, C013's, C090's V
    // neck, the collars of C088 and C000, C051's cuff; 2026-12-22). So a cut vertex stays only if, towards each bare
    // neighbour, the half edge the clip reaches (its middle) is out of sight: a look from the side or from above (the
    // reader's camera) meets cloth first -- a lapel over it, or it faces down under her breast.
    let views: Vec<[f32; 3]> = (0..16).map(|i| { let a = std::f32::consts::TAU * (i % 8) as f32 / 8.; let up = if i < 8 { 0f32 } else { 0.5 }; let r = (1. - up * up).sqrt(); [r * a.cos(), up, r * a.sin()] }).collect();
    let seen = |q: [f32; 3], m: [f32; 3]| -> bool {
        let l = dot(m, m).sqrt();
        if l < 1e-6 { return false; }
        let m = [m[0] / l, m[1] / l, m[2] / l];
        let o = [q[0] + m[0] * 1e-3, q[1] + m[1] * 1e-3, q[2] + m[2] * 1e-3];
        views.iter().any(|d| dot(*d, m) > SEEN_FACING && !cloth.blocks(o, *d, SEEN_REACH_M))
    };
    let mut bare: Vec<usize> = (0..p.len()).filter(|&v| out[v] && matches!(class[v], 1 | 4 | 5)).flat_map(|v| nbr[v].iter().map(|&j| j as usize))
        .filter(|&j| class[j] == 0 && dot(n[j], n[j]) >= 0.5).collect();
    bare.sort_unstable();
    bare.dedup();
    let seen_bare: Vec<usize> = crate::session::native_parallel_work(|| bare.par_iter().copied().filter(|&j| seen(p[j], n[j])).collect());
    let mut is_seen = vec![false; p.len()];
    for j in seen_bare { is_seen[j] = true; }
    for v in 0..p.len() { if out[v] && matches!(class[v], 1 | 4 | 5) && nbr[v].iter().any(|&j| is_seen[j as usize]) { out[v] = false; } }
    for group in same.values().filter(|g| g.len() > 1) { if group.iter().any(|&j| !out[j as usize]) { for &j in group { out[j as usize] = false; } } }
    // OK_BODY_COVER_DUMP=<file>: every cut vertex, its class and where it is (diagnosis).
    if let Some(file) = std::env::var_os("OK_BODY_COVER_DUMP") {
        let text: String = (0..p.len()).filter(|&v| out[v]).map(|v| format!("{v}\t{}\t{:.4}\t{:.4}\t{:.4}\t{}\t{:.4}\n", class[v], p[v][0], p[v][1], p[v][2], names.get(v).map_or("", |s| s.as_str()), cloth.border.iter().map(|(a, b)| { let (ab, ap) = (sub(*b, *a), sub(p[v], *a)); let t = (dot(ap, ab) / dot(ab, ab).max(1e-12)).clamp(0., 1.); let d = sub(ap, [ab[0] * t, ab[1] * t, ab[2] * t]); dot(d, d).sqrt() }).fold(f32::MAX, f32::min))).collect();
        let _ = std::fs::write(file, text);
    }
    out
}

/// Paints `cut` (0) into `channel` of `mask` over her body's UVs (`st`: the mask's _AlphaMask_ST); the rest untouched.
fn paint(mask: &mut image::RgbaImage, channel: usize, uvs: &[[f32; 2]], st: [f32; 4], indices: &[u32], cut: &[bool]) {
    let (w, h) = (mask.width() as f32, mask.height() as f32);
    let at = |j: usize| { let t = uvs[j]; [(t[0] * st[0] + st[2]) * w, (1. - (t[1] * st[1] + st[3])) * h] };
    for t in indices.chunks_exact(3) {
        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
        if a >= uvs.len() || b >= uvs.len() || c >= uvs.len() { continue; }
        let k = [cut[a], cut[b], cut[c]];
        if !k.iter().any(|x| *x) { continue; }
        let (pa, pb, pc) = (at(a), at(b), at(c));
        let area = (pb[0] - pa[0]) * (pc[1] - pa[1]) - (pc[0] - pa[0]) * (pb[1] - pa[1]);
        if area.abs() < 1e-9 { continue; }
        let x0 = pa[0].min(pb[0]).min(pc[0]).floor().max(0.) as i32;
        let x1 = pa[0].max(pb[0]).max(pc[0]).ceil().min(w - 1.) as i32;
        let y0 = pa[1].min(pb[1]).min(pc[1]).floor().max(0.) as i32;
        let y1 = pa[1].max(pb[1]).max(pc[1]).ceil().min(h - 1.) as i32;
        for y in y0..=y1 { for x in x0..=x1 {
            let q = [x as f32 + 0.5, y as f32 + 0.5];
            let wa = ((pb[0] - q[0]) * (pc[1] - q[1]) - (pc[0] - q[0]) * (pb[1] - q[1])) / area;
            let wb = ((pc[0] - q[0]) * (pa[1] - q[1]) - (pa[0] - q[0]) * (pc[1] - q[1])) / area;
            let wc = 1. - wa - wb;
            // A texel's footprint past the edge still belongs to the triangle (no cracks along it).
            let pad = 1.5 / (area.abs().sqrt().max(1.));
            if wa < -pad || wb < -pad || wc < -pad { continue; }
            // Kept-ness interpolated: cut where the cut corners outweigh (the boundary mid-edge, as the GPU would).
            let keep = (if k[0] { 0. } else { wa.max(0.) }) + (if k[1] { 0. } else { wb.max(0.) }) + (if k[2] { 0. } else { wc.max(0.) });
            let value = ((keep / (wa.max(0.) + wb.max(0.) + wc.max(0.)).max(1e-6)).clamp(0., 1.) * 255.).round() as u8;
            let px = mask.get_pixel_mut(x as u32, y as u32);
            px[channel] = px[channel].min(value);
        } }
    }
}

/// KK_388415 fully dressed (2026-12-22): her nipples stand out of her jacket; the mask must cut every nipple vertex the
/// jacket lies behind, and leave her bare legs alone. Needs the game (`OK_COVER_GAME`, `OK_COVER_CARD` override it).
/// Reverse test: `OK_NO_BODY_COVER=1` makes it fail (no mask is made).
#[test]
#[ignore]
fn body_cover_cuts_the_nipples_out_of_her_jacket() {
    let game = std::env::var("OK_COVER_GAME").unwrap_or_else(|_| "D:/KoikatuSunshinezz".into());
    let card = std::env::var("OK_COVER_CARD").unwrap_or_else(|_| format!("{game}/UserData/chara/female/KK_388415.png"));
    if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
    if std::env::var("OK_BUILTIN_RESOURCES").is_err() { std::env::set_var("OK_BUILTIN_RESOURCES", crate::repo_root().join("Content/IndependentResources/v1").to_string_lossy().into_owned()); }
    let session = unsafe {
        let (g, path) = (std::ffi::CString::new(game).unwrap(), std::ffi::CString::new(card).unwrap());
        let mut out: *mut OkSession = std::ptr::null_mut();
        let mut err = vec![0i8; 2048];
        let st = crate::ffi::session_open(g.as_ptr(), path.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32);
        assert!(st == 0 && !out.is_null(), "{}", std::ffi::CStr::from_ptr(err.as_ptr()).to_string_lossy());
        Box::from_raw(out)
    };
    let body = session.parts.iter().enumerate().filter(|(_, p)| p.role == "body" && p.skel_kind == 1 && p.runtime_accessory.is_none()).max_by_key(|(_, p)| p.rest_positions.len()).unwrap().0;
    let skel = session.body_skel.as_ref().unwrap();
    let part = &session.parts[body];
    let mask = crate::teximg::load_from_memory(part.alpha_mask.as_ref().expect("her body has no _AlphaMask: nothing was cut")).unwrap().into_rgba8();
    let st = part.alpha_mask_st;
    let red = |v: usize| { let t = part.uvs[v]; let (w, h) = (mask.width() as f32, mask.height() as f32);
        let x = ((t[0] * st[0] + st[2]) * w).floor().clamp(0., w - 1.) as u32; let y = ((1. - (t[1] * st[1] + st[3])) * h).floor().clamp(0., h - 1.) as u32; mask.get_pixel(x, y)[0] };
    let skins: Vec<Mat4> = part.bind_poses.iter().enumerate().map(|(i, b)| skel.worlds.get(i).map(|w| mat_mul_pub(w, b)).unwrap_or(*b)).collect();
    let (p, n) = skin(&part.rest_positions, &part.rest_normals, &part.bone_idx, &part.weights, &skins);
    let mut decoded = Default::default();
    let cloth = cloth_for(&session, body, 0, &mut decoded).expect("her jacket");
    let lead = |v: usize| { let (b, w) = (part.bone_idx[v], part.weights[v]); let k = (0..4).max_by(|x, y| w[*x].total_cmp(&w[*y])).unwrap(); skel.names.get(b[k] as usize).cloned().unwrap_or_default() };
    let nipples: Vec<usize> = (0..p.len()).filter(|&v| lead(v).contains("bnip") && cloth.hit(p[v], [-n[v][0], -n[v][1], -n[v][2]], n[v], BUST_POKE_M).is_some()).collect();
    let kept: Vec<usize> = nipples.iter().copied().filter(|&v| red(v) >= 128).collect();
    println!("nipple vertices out of her jacket: {}, still drawn: {}", nipples.len(), kept.len());
    assert!(nipples.len() >= 50, "too few nipple vertices out of her jacket ({}): is this KK_388415 dressed?", nipples.len());
    assert!(kept.is_empty(), "nipple vertices her jacket lies behind are still drawn: {:?}", &kept[..kept.len().min(10)]);
    let legs: Vec<usize> = (0..p.len()).filter(|&v| { let l = lead(v); l.contains("leg") || l.contains("knee") }).collect();
    let cut_legs = legs.iter().filter(|&&v| red(v) < 128).count();
    assert!(!legs.is_empty() && cut_legs == 0, "{cut_legs} of her {} bare leg vertices are cut", legs.len());
}

/// As she opens: her body's `_AlphaMask` also cuts the skin that comes out through her top. Logs what it cut.
pub(crate) fn apply(session: &mut OkSession, top_state: u8) {
    if std::env::var_os("OK_NO_BODY_COVER").is_some() { return; }
    session.body_cut = false;
    let started = std::time::Instant::now();
    let Some(body) = session.parts.iter().enumerate().filter(|(_, p)| p.role == "body" && p.skel_kind == 1 && p.runtime_accessory.is_none())
        .max_by_key(|(_, p)| p.rest_positions.len()).map(|(i, _)| i) else { return };
    let Some(skel) = session.body_skel.as_ref() else { return };
    let part = &session.parts[body];
    if part.bind_poses.is_empty() || part.uvs.len() != part.rest_positions.len() { return; }
    let skins: Vec<Mat4> = part.bind_poses.iter().enumerate().map(|(i, b)| skel.worlds.get(i).map(|w| mat_mul_pub(w, b)).unwrap_or(*b)).collect();
    let (p, n) = skin(&part.rest_positions, &part.rest_normals, &part.bone_idx, &part.weights, &skins);
    // Her torso's skin (led mostly by a spine, breast, nipple or waist bone): the only skin `cut` closes off as shut in,
    // so arms in sleeves and legs in trousers keep their skin, seen past a cuff or a hem.
    let torso: Vec<bool> = (0..part.rest_positions.len()).map(|v| {
        let (Some(b), Some(w)) = (part.bone_idx.get(v), part.weights.get(v)) else { return false };
        let k = (0..4).max_by(|x, y| w[*x].total_cmp(&w[*y])).unwrap_or(0);
        skel.names.get(b[k] as usize).is_some_and(|name| { let l = name.to_ascii_lowercase(); ["spine", "bust", "bnip", "waist"].iter().any(|t| l.contains(t)) })
    }).collect();
    let bust: Vec<bool> = (0..part.rest_positions.len()).map(|v| {
        let (Some(b), Some(w)) = (part.bone_idx.get(v), part.weights.get(v)) else { return false };
        (0..4).any(|k| w[k] > 0.3 && skel.names.get(b[k] as usize).is_some_and(|name| { let l = name.to_ascii_lowercase(); l.contains("bust") || l.contains("bnip") }))
    }).collect();
    // Each vertex's leading bone, and whether that is her breast itself (not cf_s_bust00, the root on her chest).
    let names: Vec<String> = (0..part.rest_positions.len()).map(|v| {
        let (Some(b), Some(w)) = (part.bone_idx.get(v), part.weights.get(v)) else { return String::new() };
        let k = (0..4).max_by(|x, y| w[*x].total_cmp(&w[*y])).unwrap_or(0);
        skel.names.get(b[k] as usize).cloned().unwrap_or_default()
    }).collect();
    let breast: Vec<bool> = names.iter().map(|name| { let l = name.to_ascii_lowercase(); l.contains("bnip") || ["bust01", "bust02", "bust03"].iter().any(|t| l.contains(t)) }).collect();
    let mut decoded = Default::default();
    // Red: what she wears fully dressed; green: half undressed (alphaState 1 and 2 share it).
    let mut cuts: Vec<(usize, Vec<bool>)> = Vec::new();
    // Half undressed she often still shows the same cloth (a top with no open state): the same cut, not worked out twice.
    let mut last: Option<(Vec<[f32; 3]>, Vec<bool>)> = None;
    for (channel, state) in [(0usize, 0u8), (1, 1)] {
        let Some(cloth) = cloth_for(session, body, state, &mut decoded) else { continue };
        let corners: Vec<[f32; 3]> = cloth.tri.iter().map(|t| t.0).collect();
        let c = match &last {
            Some((seen, c)) if *seen == corners => c.clone(),
            _ => cut(&cloth, &p, &n, &part.indices, &breast, &torso, &bust, &breast, &names),
        };
        if c.iter().any(|x| *x) { cuts.push((channel, c.clone())); }
        last = Some((corners, c));
    }
    let counts: Vec<usize> = cuts.iter().map(|(_, c)| c.iter().filter(|x| **x).count()).collect();
    let classified = started.elapsed().as_secs_f64() * 1000.;
    let say = |mask_ms: f64| {
        let line = format!("ok-extract: body cover mask: vertices cut under her top full={} half={} ({classified:.1} ms + mask {mask_ms:.1} ms)",
            cuts.iter().find(|c| c.0 == 0).map_or(0, |c| c.1.iter().filter(|x| **x).count()),
            cuts.iter().find(|c| c.0 == 1).map_or(0, |c| c.1.iter().filter(|x| **x).count()));
        eprintln!("{line}");
        crate::ffi::ffi_log(1, &line);
    };
    if counts.iter().all(|c| *c == 0) { say(0.); return; }
    let enabled = crate::clothes_texture::clothes_alpha_state(top_state);
    let part = &mut session.parts[body];
    let (mut mask, st) = match part.alpha_mask.as_ref().and_then(|m| crate::teximg::load_from_memory(m).ok()) {
        Some(img) => (img.into_rgba8(), part.alpha_mask_st),
        None => (image::RgbaImage::from_pixel(MASK_SIZE, MASK_SIZE, image::Rgba([255, 255, 255, 255])), [1., 1., 0., 0.]),
    };
    for (channel, c) in &cuts {
        // A channel this state has switched off stays white (body_mask_for_alpha_state), as the card's own does.
        if !enabled[*channel] { continue; }
        paint(&mut mask, *channel, &part.uvs, st, &part.indices, c);
    }
    let Some(png) = crate::texture_bake::encode_png(&mask) else { return };
    if part.alpha_mask.is_none() { part.alpha_mask_st = st; }
    part.alpha_mask = Some(png.clone());
    if let Some(slot) = part.shader_textures.get_mut("_AlphaMask") { *slot = png; }
    say(started.elapsed().as_secs_f64() * 1000. - classified);
    if part.blend != "masked" {
        part.blend = "masked".into();
        part.blend_c = std::ffi::CString::new("masked").unwrap_or_default();
    }
    // A material copied on her body is the same skin once more: cut in one and not in the other, it is still seen.
    let (name, mask, st) = (part.name.clone(), part.alpha_mask.clone(), part.alpha_mask_st);
    for (_, other) in session.parts.iter_mut().enumerate().filter(|(i, p)| *i != body && p.role == "body" && p.name == name) {
        other.alpha_mask.clone_from(&mask);
        other.alpha_mask_st = st;
        if let (Some(slot), Some(png)) = (other.shader_textures.get_mut("_AlphaMask"), &mask) { slot.clone_from(png); }
        other.blend = "masked".into();
        other.blend_c = std::ffi::CString::new("masked").unwrap_or_default();
    }
    session.body_cut = true;
}
