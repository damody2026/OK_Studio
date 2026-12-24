//! Her soft tissue pressed by rigid colliders (Docs/SOFT_BODY_SQUEEZE_PLAN.md; the C side is include/ok_extract.h, "Squeeze").

/// One rigid collider where the caller says it is this frame: her skeleton space, Unity metres.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct OkSqueezeCollider {
    /// 1 a rounded box, 2 a capsule along its own y, 0 skipped.
    pub kind: i32,
    pub id: i32,
    pub center: [f32; 3],
    /// Unit quaternion x, y, z, w.
    pub rot: [f32; 4],
    pub half: [f32; 3],
    pub radius: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct OkSqueezeParams {
    pub volume_keep: f32,
    /// Below 0: her card's.
    pub softness: f32,
    /// Phase 2.
    pub friction: f32,
    /// Times her softness, the card's or the one given (0.25..3); 0: 1.
    pub softness_scale: f32,
    /// Seconds her skin takes to give way under a press (the time constant): 0 means 0.03; below 0 no lag at all, what the
    /// press asks for is drawn at once (and `release_tau_s`, `creep` are not read).
    pub press_tau_s: f32,
    /// Seconds it takes to come back: 0 means 0.03 + 0.02 x her softness.
    pub release_tau_s: f32,
    /// How much of a long press stays a while after it lets go (0..0.5): 0 means 0.15, below 0 none.
    pub creep: f32,
    /// Phase 2, not read yet: her clothes follow (1), do not (-1).
    pub cloth: f32,
}
impl Default for OkSqueezeParams {
    fn default() -> Self { OkSqueezeParams { volume_keep: 0.9, softness: -1., friction: 0., softness_scale: 0., press_tau_s: 0., release_tau_s: 0., creep: 0., cloth: 0. } }
}
/// The softness a solve uses, 0..1.5: her card's (or the one given, 0 and above) times the scale (0: 1).
pub fn softness_of(params: &OkSqueezeParams, card: f32) -> f32 {
    let scale = if params.softness_scale > 0. { params.softness_scale.clamp(0.25, 3.) } else { 1. };
    ((if params.softness < 0. { card } else { params.softness }) * scale).clamp(0., 1.5)
}

pub const REGIONS: usize = 8;

/// What the last solve did: metres, cubic metres, milliseconds.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct OkSqueezeStats {
    pub struct_size: u32,
    pub body_part: i32,
    pub body_verts: u32,
    pub colliders: u32,
    pub solves: u32,
    pub revision: u32,
    pub contact_verts: u32,
    pub moved_verts: u32,
    pub region_verts: [u32; REGIONS],
    pub region_moved: [u32; REGIONS],
    pub max_depth_m: f32,
    pub max_move_m: f32,
    pub residual_depth_m: f32,
    pub cap_m: f32,
    pub dent_volume_m3: f32,
    pub bulge_volume_m3: f32,
    pub region_volume_m3: [f32; REGIONS],
    pub region_rest_m3: [f32; REGIONS],
    pub prepare_ms: f32,
    pub solve_ms: f32,
    /// The softness the last solve used (softness_of).
    pub softness: f32,
    /// The largest move handed out: what is drawn, behind `max_move_m` (what the press asks for) by the lag.
    pub filtered_move_m: f32,
    /// How much of a long press has built up, 0..1 (it goes up while she is touched, down after).
    pub creep_charge: f32,
    /// How far the skin held on a collider is dragged along with it: the mean over the held vertices, and the most.
    pub tangent_mean_m: f32,
    pub tangent_max_m: f32,
    /// Held vertices dragged as far as the friction holds them, the collider sliding on over them.
    pub slipping_verts: u32,
    /// Her garments on her body skeleton that lie over her pressed skin, and their vertices moved with it now.
    pub cloth_parts: u32,
    pub cloth_moved_verts: u32,
    /// Her garments that cannot follow yet: those with a rig of their own.
    pub cloth_unfollowed_parts: u32,
    /// Skin vertices standing out past the cloth lying on them, now and (`cloth_poke_rest`) with nothing pressed.
    pub cloth_poke_verts: u32,
    pub cloth_poke_rest: u32,
    pub cloth_ms: f32,
}

use crate::pose::{mat_inv_pub, mat_mul_pub, Mat4};
use crate::session::{OkSession, SessionPart};

type V3 = [f32; 3];
fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn scale(a: V3, s: f32) -> V3 { [a[0] * s, a[1] * s, a[2] * s] }
fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
fn len(a: V3) -> f32 { dot(a, a).sqrt() }
fn unit(a: V3) -> V3 { let l = len(a); if l > 1e-12 { scale(a, 1. / l) } else { [0.; 3] } }
fn point(m: &Mat4, p: V3) -> V3 { std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3]) }
fn vector(m: &Mat4, p: V3) -> V3 { std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2]) }
fn smooth(e0: f32, e1: f32, x: f32) -> f32 { let t = ((x - e0) / (e1 - e0)).clamp(0., 1.); t * t * (3. - 2. * t) }
fn turned(q: [f32; 4], v: V3) -> V3 {
    let u = [q[0], q[1], q[2]];
    let t = scale(cross(u, v), 2.);
    add(add(v, scale(t, q[3])), cross(u, t))
}

/// Moves shorter than this are not handed out: a morph whose every move is under Unreal's tolerance (20 micrometres) has no
/// batch, and the render thread asserts (plan 11.1).
const LEAST_MOVE_M: f32 = 50e-6;
/// A vertex is the breast's from this much of its weight on her breast's bones; it gives way fully from `MASK_FULL`.
const MASK_FROM: f32 = 0.02;
const MASK_FULL: f32 = 0.35;
/// How much of the flesh over her chest wall may be pressed away.
const FLESH_SHARE: f32 = 0.9;

/// The mesh the solver cuts its regions from: her body part, or a test's.
struct Mesh<'a> { rest: &'a [V3], normals: &'a [V3], indices: &'a [u32], bones: &'a [[u16; 4]], weights: &'a [[f32; 4]] }
impl<'a> Mesh<'a> {
    fn of(p: &'a SessionPart) -> Self { Mesh { rest: &p.rest_positions, normals: &p.rest_normals, indices: &p.indices, bones: &p.bone_idx, weights: &p.weights } }
}

/// One region: its skin as nodes (the vertices of one place, split along a UV seam, are one node), and the ring of still skin
/// round it, so its border does not open.
struct Region {
    id: usize,
    /// Each node's vertices.
    verts: Vec<Vec<u32>>,
    /// How far each node gives way (0 on the ring).
    mask: Vec<f32>,
    tris: Vec<[u32; 3]>,
    near: Vec<Vec<u32>>,
    /// Vertices of the region itself.
    count: u32,
}

/// Her regions as cut at open, and what was handed out last.
struct Body { part: usize, place: (usize, usize), verts: usize, regions: Vec<Region>, prepare_ms: f32 }

#[derive(Default)]
struct State { colliders: Vec<OkSqueezeCollider>, params: OkSqueezeParams, body: Option<Body>, moves: Vec<(u32, [f32; 6])>, stats: OkSqueezeStats, lag: Lag, drags: Drags, cloth: Cloth }

/// A garment lying over her pressed skin: what its vertices go by (made once), and where they stood then.
struct Worn { part: usize, ties: Vec<crate::squeeze_cloth::Tie>, at: Vec<V3> }
/// Her garments as last looked at (part, its vertices' place and count: another garment, another look), those over her
/// pressed skin, where her skin stood then, and their moves now.
#[derive(Default)]
struct Cloth { seen: Vec<(usize, usize, usize)>, worn: Vec<Worn>, skin: std::sync::Arc<Vec<(u32, V3)>>, out: V3, unfollowed: u32, rest_poke: u32, moves: Vec<(usize, Vec<(u32, V3)>)> }

/// Where the skin held on a collider first met it: by region, then by (node, the collider's id), in the collider's own space.
/// The collider sliding on takes the node with it, as far as the friction holds.
type Drags = Vec<(usize, std::collections::HashMap<(u32, i32), V3>)>;
fn unit_rot(c: &OkSqueezeCollider) -> [f32; 4] {
    let l = len([c.rot[0], c.rot[1], c.rot[2]]).hypot(c.rot[3]);
    if l > 1e-6 { c.rot.map(|v| v / l) } else { [0., 0., 0., 1.] }
}
fn to_own(c: &OkSqueezeCollider, p: V3) -> V3 { let q = unit_rot(c); turned([-q[0], -q[1], -q[2], q[3]], sub(p, c.center)) }
fn from_own(c: &OkSqueezeCollider, p: V3) -> V3 { add(c.center, turned(unit_rot(c), p)) }

type Moves = Vec<(u32, [f32; 6])>;
/// What is drawn follows what the press asks for: quickly in, slower out, and a long press leaves its dent a while.
#[derive(Default)]
struct Lag {
    /// Where each vertex is now (by index; kept below `LEAST_MOVE_M` too, or a small move could never start).
    shown: Moves,
    /// What the press asked for while she was last touched, and how much of a long press has built up (0..1).
    held: Moves,
    charge: f32,
}
/// Seconds a long press takes to build up, and to go once she is let go.
const CREEP_IN_S: f32 = 3.;
const CREEP_OUT_S: f32 = 1.5;
/// The lag's three numbers as a solve reads them: press (None no lag), release, creep.
fn lag_of(params: &OkSqueezeParams, soft: f32) -> Option<(f32, f32, f32)> {
    if params.press_tau_s < 0. { return None; }
    let press = if params.press_tau_s > 0. { params.press_tau_s.clamp(0.005, 0.5) } else { 0.03 };
    let release = if params.release_tau_s > 0. { params.release_tau_s.clamp(0.01, 1.) } else { 0.03 + 0.02 * soft };
    let creep = if params.creep > 0. { params.creep.min(0.5) } else if params.creep < 0. { 0. } else { 0.15 };
    Some((press, release, creep))
}
/// a x wa + b x wb, both by vertex index.
fn blend(a: &[(u32, [f32; 6])], wa: f32, b: &[(u32, [f32; 6])], wb: f32) -> Moves {
    let (mut i, mut j, mut out) = (0, 0, Vec::with_capacity(a.len().max(b.len())));
    while i < a.len() || j < b.len() {
        let ka = a.get(i).map_or(u32::MAX, |m| m.0); let kb = b.get(j).map_or(u32::MAX, |m| m.0);
        let k = ka.min(kb);
        let x = if ka == k { i += 1; a[i - 1].1 } else { [0.; 6] };
        let y = if kb == k { j += 1; b[j - 1].1 } else { [0.; 6] };
        out.push((k, std::array::from_fn(|n| x[n] * wa + y[n] * wb)));
    }
    out
}
/// `dt` seconds on: the moves to hand out now, `target` what the press asks for this frame (by vertex index).
fn lag_step(lag: &mut Lag, target: &[(u32, [f32; 6])], touching: bool, dt: f32, taus: Option<(f32, f32, f32)>) -> Moves {
    let Some((press, release, creep)) = taus else { *lag = Lag { shown: target.to_vec(), ..Default::default() }; return target.to_vec(); };
    let dt = dt.clamp(0., 0.1);
    if touching { lag.charge += (1. - lag.charge) * (1. - (-dt / CREEP_IN_S).exp()); lag.held = target.to_vec(); }
    else { lag.charge *= (-dt / CREEP_OUT_S).exp(); if lag.charge < 1e-3 { lag.charge = 0.; lag.held.clear(); } }
    let left = if touching { 0. } else { creep * lag.charge };
    let want = if left > 0. { blend(target, 1. - left, &lag.held, left) } else { target.to_vec() };
    let (ain, aout) = (1. - (-dt / press).exp(), 1. - (-dt / release).exp());
    let long = |d: &[f32; 6]| d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let (mut i, mut j, mut shown, mut out) = (0, 0, Vec::with_capacity(want.len().max(lag.shown.len())), Vec::new());
    while i < lag.shown.len() || j < want.len() {
        let ka = lag.shown.get(i).map_or(u32::MAX, |m| m.0); let kb = want.get(j).map_or(u32::MAX, |m| m.0);
        let k = ka.min(kb);
        let u = if ka == k { i += 1; lag.shown[i - 1].1 } else { [0.; 6] };
        let g = if kb == k { j += 1; want[j - 1].1 } else { [0.; 6] };
        let a = if long(&g) >= long(&u) { ain } else { aout };
        let v: [f32; 6] = std::array::from_fn(|n| u[n] + (g[n] - u[n]) * a);
        if long(&v) >= 1e-12 { shown.push((k, v)); }
        if long(&v) >= LEAST_MOVE_M * LEAST_MOVE_M { out.push((k, v)); }
    }
    lag.shown = shown;
    out
}

/// By session: gone with it (`forget`, ok_session_close).
static ALL: std::sync::Mutex<Vec<(usize, State)>> = std::sync::Mutex::new(Vec::new());
fn with<R>(session: usize, f: impl FnOnce(&mut State) -> R) -> R {
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    let at = match all.iter().position(|(k, _)| *k == session) {
        Some(at) => at,
        None => { all.push((session, State { stats: OkSqueezeStats { body_part: -1, ..Default::default() }, ..Default::default() })); all.len() - 1 }
    };
    f(&mut all[at].1)
}
pub fn forget(session: usize) { ALL.lock().unwrap_or_else(|e| e.into_inner()).retain(|(k, _)| *k != session); own_clear(session); }

use std::collections::HashMap;
// ---- Her garments with a rig of their own (most of what she wears): they are not on her body's skeleton, their vertices
// are worked out in the session's own garment solve (session.rs, beside thigh_jiggle::follow_own), in her skeleton's space.
// `solve` leaves her pressed skin's moves here, and that solve takes them from here the next time it runs.
/// What one such garment did the last time it was solved: (vertices tied to her skin, moved, skin past its cloth unpressed,
/// skin the press put through it (squeeze_cloth::grown), the furthest of those).
type OwnSeen = (u32, u32, u32, u32, f32);
struct Own { skin: std::sync::Arc<Vec<(u32, V3)>>, world: std::sync::Arc<Vec<(u32, V3)>>, out: V3, ties: HashMap<(usize, usize), std::sync::Arc<Vec<crate::squeeze_cloth::Tie>>>, seen: HashMap<usize, OwnSeen> }
/// How many sessions have pressed skin for their garments to follow. Zero (ok.Squeeze off, or nobody pressed): the garment
/// solve's `follow_own` and `follows` are this one load and nothing else.
static OWN_ACTIVE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static OWN: std::sync::Mutex<Option<HashMap<usize, Own>>> = std::sync::Mutex::new(None);
fn own_clear(session: usize) {
    if OWN_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) == 0 { return; }
    let mut own = OWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(map) = own.as_mut() { map.remove(&session); OWN_ACTIVE.store(map.len(), std::sync::atomic::Ordering::Relaxed); }
}
fn own_put(session: usize, skin: &std::sync::Arc<Vec<(u32, V3)>>, world: Vec<(u32, V3)>, out: V3) {
    let mut own = OWN.lock().unwrap_or_else(|e| e.into_inner());
    let map = own.get_or_insert_with(HashMap::new);
    let e = map.entry(session).or_insert_with(|| Own { skin: skin.clone(), world: Default::default(), out, ties: HashMap::new(), seen: HashMap::new() });
    // Her skin looked at anew (she wears something else, she was let go and pressed again): the ties are of the old look.
    if !std::sync::Arc::ptr_eq(&e.skin, skin) { e.skin = skin.clone(); e.out = out; e.ties.clear(); e.seen.clear(); }
    e.world = std::sync::Arc::new(world);
    OWN_ACTIVE.store(map.len(), std::sync::atomic::Ordering::Relaxed);
}
fn own_seen(session: usize) -> Vec<(usize, OwnSeen)> {
    if OWN_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) == 0 { return Vec::new(); }
    let own = OWN.lock().unwrap_or_else(|e| e.into_inner());
    let mut seen: Vec<(usize, OwnSeen)> = own.as_ref().and_then(|m| m.get(&session)).map(|e| e.seen.iter().map(|(k, v)| (*k, *v)).collect()).unwrap_or_default();
    seen.sort_unstable_by_key(|s| s.0);
    seen
}
fn wears(p: &SessionPart) -> bool { p.render_visible && p.role.starts_with("clothes") && p.role != "clothes_shoes" }
/// Whether a garment with its own rig has pressed skin to follow now: one that does is worked out on the CPU (cloth_gpu),
/// the GPU's own push and jiggle know nothing of the press. False for a garment found to lie nowhere near her pressed skin.
pub(crate) fn follows(session: usize, index: usize, part: &SessionPart) -> bool {
    if OWN_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) == 0 { return false; }
    if part.runtime_accessory.is_none() || !wears(part) { return false; }
    let own = OWN.lock().unwrap_or_else(|e| e.into_inner());
    own.as_ref().and_then(|m| m.get(&session)).is_some_and(|e| !e.world.is_empty() && e.seen.get(&index).map_or(true, |s| s.0 > 0))
}
/// Her garments with their own rig that follow her pressed skin now (session parts): to be drawn from what the garment
/// solve works out.
pub fn own_parts(session: &OkSession) -> Vec<usize> {
    let key = session as *const _ as usize;
    if OWN_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) == 0 { return Vec::new(); }
    session.parts.iter().enumerate().filter(|(i, p)| follows(key, *i, p)).map(|(i, _)| i).collect()
}
/// The garment solve's step: `positions` the garment's vertices as just worked out (her skeleton's space), moved with her
/// pressed skin under them. Nothing pressed anywhere: untouched, at the cost of one atomic load.
pub(crate) fn follow_own(session: usize, index: usize, part: &SessionPart, positions: &mut [V3]) {
    if OWN_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) == 0 { return; }
    if part.runtime_accessory.is_none() || !wears(part) { return; }
    use crate::squeeze_cloth as sc;
    let key = (index, positions.len());
    let (skin, world, out, ties) = {
        let own = OWN.lock().unwrap_or_else(|e| e.into_inner());
        let Some(e) = own.as_ref().and_then(|m| m.get(&session)) else { return; };
        (e.skin.clone(), e.world.clone(), e.out, e.ties.get(&key).cloned())
    };
    if world.is_empty() { return; }
    let rest = |j: u32| skin.binary_search_by_key(&j, |s| s.0).ok().map(|at| skin[at].1);
    // Tied once, from where it and her skin stand when she is first pressed.
    let (ties, fresh) = match ties { Some(t) => (t, None), None => { let t = std::sync::Arc::new(sc::tie(&skin, positions)); let poke = sc::poking(&t, positions, &rest, out); (t, Some(poke)) } };
    let along = if ties.is_empty() { Vec::new() } else { sc::follow(&ties, &world, out, |_, d| d) };
    for (v, d) in &along { if let Some(p) = positions.get_mut(*v as usize) { *p = add(*p, *d); } }
    let moved = |j: u32| world.binary_search_by_key(&j, |m| m.0).ok().map_or([0.; 3], |k| world[k].1);
    let (poke, most) = if ties.is_empty() { (0, 0.) } else { sc::grown(&ties, positions, &along, &rest, &moved, out) };
    let mut own = OWN.lock().unwrap_or_else(|e| e.into_inner());
    let Some(e) = own.as_mut().and_then(|m| m.get_mut(&session)) else { return; };
    if !std::sync::Arc::ptr_eq(&e.skin, &skin) { return; }
    let rest_poke = fresh.unwrap_or_else(|| e.seen.get(&index).map_or(0, |s| s.2));
    if fresh.is_some() { e.ties.insert(key, ties.clone()); }
    e.seen.insert(index, (ties.len() as u32, along.len() as u32, rest_poke, poke, most));
}

/// The breast's own bones: `cf_j_bust01_L`, `cf_s_bust02_L`, `cf_s_bnip01_L`.. (not `cf_d_bust00`, her whole chest's).
fn breast_side(name: &str) -> Option<usize> {
    let n = name.to_ascii_lowercase();
    if !n.contains("bust") && !n.contains("bnip") { return None; }
    if n.contains("hit") { return None; }
    if n.ends_with("_l") { Some(BUST_L) } else if n.ends_with("_r") { Some(BUST_R) } else { None }
}
pub const BUST_L: usize = 0;
pub const BUST_R: usize = 1;

fn cut(mesh: &Mesh, side_of: &[Option<usize>]) -> Vec<Region> {
    let n = mesh.rest.len();
    if mesh.bones.len() != n || mesh.weights.len() != n { return Vec::new(); }
    // One node a place.
    let mut places: std::collections::HashMap<[i64; 3], u32> = std::collections::HashMap::with_capacity(n);
    let mut node = vec![0u32; n];
    let mut of: Vec<Vec<u32>> = Vec::new();
    for (j, p) in mesh.rest.iter().enumerate() {
        let k = *places.entry(p.map(|v| (v as f64 * 100_000.).round() as i64)).or_insert_with(|| { of.push(Vec::new()); of.len() as u32 - 1 });
        node[j] = k; of[k as usize].push(j as u32);
    }
    let mut on = vec![[0f32; 2]; of.len()];
    for (k, vs) in of.iter().enumerate() {
        for &j in vs {
            let mut w = [0f32; 2];
            for (b, x) in mesh.bones[j as usize].iter().zip(&mesh.weights[j as usize]) {
                if let Some(side) = side_of.get(*b as usize).copied().flatten() { w[side] += x.max(0.); }
            }
            // Seam vertices weighed apart by a hair stay together.
            for s in 0..2 { on[k][s] = on[k][s].max(w[s]); }
        }
    }
    let mut out = Vec::new();
    for side in [BUST_L, BUST_R] {
        let mine = |k: usize| on[k][side] >= MASK_FROM && on[k][side] > on[k][1 - side];
        let mut slot = vec![u32::MAX; of.len()];
        let mut r = Region { id: side, verts: Vec::new(), mask: Vec::new(), tris: Vec::new(), near: Vec::new(), count: 0 };
        for t in mesh.indices.chunks_exact(3) {
            let ks = [node[t[0] as usize] as usize, node[t[1] as usize] as usize, node[t[2] as usize] as usize];
            if ks[0] == ks[1] || ks[1] == ks[2] || ks[2] == ks[0] || !ks.iter().any(|&k| mine(k)) { continue; }
            r.tris.push(ks.map(|k| {
                if slot[k] == u32::MAX {
                    slot[k] = r.verts.len() as u32;
                    r.verts.push(of[k].clone());
                    r.mask.push(if mine(k) { smooth(MASK_FROM, MASK_FULL, on[k][side]) } else { 0. });
                    if mine(k) { r.count += of[k].len() as u32; }
                }
                slot[k]
            }));
        }
        if r.count < 32 { continue; }
        r.near = vec![Vec::new(); r.verts.len()];
        for t in &r.tris { for a in 0..3 { for b in 0..3 { if a != b && !r.near[t[a] as usize].contains(&t[b]) { r.near[t[a] as usize].push(t[b]); } } } }
        out.push(r);
    }
    out
}

/// A region as she stands now.
struct Posed { at: Vec<V3>, normal: Vec<V3>, skin: Vec<Mat4>, axis: V3, base: V3, apex: V3, flesh: Vec<f32>, cap: f32, across: f32 }

fn normals_of(tris: &[[u32; 3]], at: &[V3]) -> (Vec<V3>, Vec<f32>) {
    let mut sum = vec![[0f32; 3]; at.len()];
    for t in tris {
        let [a, b, c] = t.map(|k| at[k as usize]);
        let n = cross(sub(b, a), sub(c, a));
        for k in t { sum[*k as usize] = add(sum[*k as usize], n); }
    }
    // Twice each triangle's area, a third of it a corner.
    (sum.iter().map(|n| unit(*n)).collect(), sum.iter().map(|n| len(*n) / 6.).collect())
}

fn pose(mesh: &Mesh, r: &Region, skins: &[Mat4]) -> Option<Posed> {
    let mut skin = Vec::with_capacity(r.verts.len());
    let mut at = Vec::with_capacity(r.verts.len());
    for vs in &r.verts {
        let j = vs[0] as usize;
        let mut m = [[0f32; 4]; 4];
        for (b, w) in mesh.bones[j].iter().zip(&mesh.weights[j]) {
            let Some(s) = skins.get(*b as usize).filter(|_| *w > 0.) else { continue; };
            for a in 0..4 { for c in 0..4 { m[a][c] += s[a][c] * w; } }
        }
        at.push(point(&m, mesh.rest[j])); skin.push(m);
    }
    if at.iter().any(|p| p.iter().any(|v| !v.is_finite())) { return None; }
    let (mut normal, area) = normals_of(&r.tris, &at);
    // Outward as the mesh's own normals say, whichever way its triangles are wound.
    let agree: f32 = r.verts.iter().zip(&normal).zip(&skin).filter_map(|((vs, n), m)| mesh.normals.get(vs[0] as usize).map(|own| dot(*n, unit(vector(m, *own))))).sum();
    if agree < 0. { for n in &mut normal { *n = scale(*n, -1.); } }
    let mut axis = [0f32; 3];
    for k in 0..at.len() { axis = add(axis, scale(normal[k], area[k] * r.mask[k])); }
    let axis = unit(axis);
    if axis == [0.; 3] { return None; }
    // Her chest wall under it: the plane through the ring.
    let ring: Vec<V3> = (0..at.len()).filter(|&k| r.mask[k] <= 0.).map(|k| at[k]).collect();
    if ring.is_empty() { return None; }
    let base = scale(ring.iter().fold([0.; 3], |s, p| add(s, *p)), 1. / ring.len() as f32);
    let apex = *(0..at.len()).filter(|&k| r.mask[k] > 0.).map(|k| &at[k]).max_by(|a, b| dot(**a, axis).total_cmp(&dot(**b, axis)))?;
    let flesh: Vec<f32> = at.iter().map(|p| (dot(sub(*p, base), axis) * FLESH_SHARE).max(0.)).collect();
    let cap = flesh.iter().zip(&r.mask).filter(|(_, m)| **m > 0.).map(|(f, _)| *f).fold(0f32, f32::max);
    let mut wide: Vec<f32> = (0..at.len()).filter(|&k| r.mask[k] >= 1.).map(|k| { let d = sub(at[k], apex); len(sub(d, scale(axis, dot(d, axis)))) }).collect();
    wide.sort_by(f32::total_cmp);
    let across = wide.get(wide.len() * 9 / 10).copied().unwrap_or(0.);
    Some(Posed { at, normal, skin, axis, base, apex, flesh, cap, across })
}

/// A collider as this region meets it: which way it presses, and its shape seen that way. A box presses with the face her flesh is
/// in front of, a capsule with its side (or its end) towards the flesh. Whatever stands beyond it along that way has been gone
/// through: a plate is thinner than it presses deep, so asking only for what lies inside it would let her come out behind it.
struct Press { way: V3, across: [V3; 2], half: [f32; 2], deep: f32, round: f32, center: V3 }
impl Press {
    fn of(c: &OkSqueezeCollider, core: V3) -> Option<Press> {
        let l = len([c.rot[0], c.rot[1], c.rot[2]]).hypot(c.rot[3]);
        let q = if l > 1e-6 { c.rot.map(|v| v / l) } else { [0., 0., 0., 1.] };
        let e = [turned(q, [1., 0., 0.]), turned(q, [0., 1., 0.]), turned(q, [0., 0., 1.])];
        let to = sub(core, c.center);
        let at = e.map(|a| dot(to, a));
        match c.kind {
            1 => {
                let half = c.half.map(|h| h.max(0.));
                let round = c.radius.max(0.).min(half[0]).min(half[1]).min(half[2]);
                // The face whose side of the box her flesh's middle is on: by how far out it is against the box's size that way, so a
                // plate presses with its flat face until it is truly beside her. (By the distance past each face it turned to
                // its edge once slid 8 cm, and what it pressed jumped.)
                let f = (0..3).max_by(|&a, &b| (at[a].abs() / half[a].max(1e-4)).total_cmp(&(at[b].abs() / half[b].max(1e-4))))?;
                let (a, b) = ((f + 1) % 3, (f + 2) % 3);
                Some(Press { way: scale(e[f], if at[f] < 0. { -1. } else { 1. }), across: [e[a], e[b]], half: [half[a] - round, half[b] - round], deep: half[f] - round, round, center: c.center })
            }
            2 => {
                let (hl, r) = (c.half[1].max(0.), c.radius.max(0.));
                if r <= 0. { return None; }
                let side = sub(to, scale(e[1], at[1]));
                if at[1].abs() - hl > len(side) {
                    return Some(Press { way: scale(e[1], at[1].signum()), across: [e[0], e[2]], half: [0., 0.], deep: hl, round: r, center: c.center });
                }
                let way = if len(side) > 1e-6 { unit(side) } else { e[2] };
                Some(Press { way, across: [e[1], cross(way, e[1])], half: [hl, 0.], deep: 0., round: r, center: c.center })
            }
            _ => None,
        }
    }
    /// How far `p` has to go along `way` to be on the far face; None beside it. Negative: it is in front of it.
    fn depth(&self, p: V3) -> Option<f32> {
        let d = sub(p, self.center);
        let over: [f32; 2] = std::array::from_fn(|i| (dot(d, self.across[i]).abs() - self.half[i]).max(0.));
        let left = self.round * self.round - over[0] * over[0] - over[1] * over[1];
        if left < 0. || (self.round == 0. && over != [0.; 2]) { return None; }
        Some(self.deep + left.max(0.).sqrt() - dot(d, self.way))
    }
    /// Its thickness along `way`.
    fn thick(&self) -> f32 { 2. * (self.deep + self.round) }
}

/// The volume each triangle sweeps going from `at` to `to`, pressed in and pushed out: together exactly what the region gains.
fn swept(tris: &[[u32; 3]], at: &[V3], moves: &[V3], out: f32) -> (f32, f32) {
    let (mut dent, mut bulge) = (0f64, 0f64);
    for t in tris {
        let [i, j, k] = t.map(|v| v as usize);
        if moves[i] == [0.; 3] && moves[j] == [0.; 3] && moves[k] == [0.; 3] { continue; }
        let area = |f: f32| { let p = |v: usize| add(at[v], scale(moves[v], f)); let a = p(i); cross(sub(p(j), a), sub(p(k), a)) };
        // The area is quadratic over the way: Simpson is exact.
        let n = scale(add(add(area(0.), scale(area(0.5), 4.)), area(1.)), 1. / 12.);
        let v = (dot(add(add(moves[i], moves[j]), moves[k]), n) / 3. * out) as f64;
        if v < 0. { dent -= v } else { bulge += v }
    }
    (dent as f32, bulge as f32)
}

/// How far along her skin each node is from the nearest held one, up to `reach`.
fn along_skin(r: &Region, at: &[V3], held: &[bool], reach: f32) -> Vec<f32> {
    #[derive(PartialEq)]
    struct Far(f32, u32);
    impl Eq for Far {}
    impl PartialOrd for Far { fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> { Some(self.cmp(o)) } }
    impl Ord for Far { fn cmp(&self, o: &Self) -> std::cmp::Ordering { o.0.total_cmp(&self.0).then(o.1.cmp(&self.1)) } }
    let mut far = vec![f32::MAX; at.len()];
    let mut heap = std::collections::BinaryHeap::new();
    for k in 0..at.len() { if held[k] { far[k] = 0.; heap.push(Far(0., k as u32)); } }
    while let Some(Far(d, k)) = heap.pop() {
        if d > far[k as usize] { continue; }
        for &m in &r.near[k as usize] {
            let next = d + len(sub(at[k as usize], at[m as usize]));
            if next < far[m as usize] && next <= reach { far[m as usize] = next; heap.push(Far(next, m)); }
        }
    }
    far
}

struct Solved { moves: Vec<V3>, held: u32, depth: f32, residual: f32, dent: f32, bulge: f32, tangent: f32, tangent_max: f32, slipping: u32 }

fn solve_region(r: &Region, p: &Posed, colliders: &[OkSqueezeCollider], keep: f32, soft: f32, drag: Option<(&mut std::collections::HashMap<(u32, i32), V3>, f32)>) -> Option<Solved> {
    let n = p.at.len();
    // Her flesh's middle: what a collider presses towards.
    let core = add(p.base, scale(p.axis, 0.3 * p.cap));
    let made: Vec<(usize, Press)> = colliders.iter().enumerate().filter_map(|(i, c)| Press::of(c, core).map(|p| (i, p))).collect();
    let from: Vec<usize> = made.iter().map(|(i, _)| *i).collect();
    let presses: Vec<Press> = made.into_iter().map(|(_, p)| p).collect();
    // How far through each node each collider is. One that would have to come from further than her flesh is thick is not pressing
    // on it: it is behind her, or inside her.
    let into = |press: &Press, q: V3| press.depth(q).filter(|d| *d > 0. && *d <= press.thick() + p.cap);
    let mut moves = vec![[0f32; 3]; n];
    let mut held = vec![false; n];
    let mut depth = 0f32;
    let mut order: Vec<usize> = Vec::new();
    for k in 0..n {
        if r.mask[k] <= 0. { continue; }
        let deepest = presses.iter().filter_map(|c| into(c, p.at[k])).fold(0f32, f32::max);
        if deepest > 0. { depth = depth.max(deepest); held[k] = true; order.push(k); }
    }
    if order.is_empty() { if let Some((anchors, _)) = drag { anchors.clear(); } return None; }
    // A few rounds: pushed out of one finger it may be in the next.
    let push = |k: usize, d: V3| -> V3 {
        let mut q = add(p.at[k], d);
        for _ in 0..3 {
            let mut any = false;
            for c in &presses { if let Some(t) = into(c, q) { if t > 1e-6 { q = add(q, scale(c.way, t)); any = true; } } }
            if !any { break; }
        }
        let d = sub(q, p.at[k]);
        let l = len(d);
        // Only so much flesh is there to be pressed.
        let most = p.flesh[k].min(p.cap);
        if l > most { scale(d, most / l) } else { d }
    };
    for &k in &order { moves[k] = push(k, [0.; 3]); }
    // Held skin goes along with a collider that slides: as far as it has moved since they met, up to what the friction
    // holds at this depth; past that the collider slides on and the meeting place moves with it.
    let (mut tangent, mut tangent_max, mut slipping) = (0f32, 0f32, 0u32);
    if let Some((anchors, friction)) = drag {
        let mut met = std::collections::HashSet::new();
        for &k in &order {
            let Some((i, deep)) = presses.iter().enumerate().filter_map(|(i, c)| into(c, p.at[k]).map(|d| (i, d))).max_by(|a, b| a.1.total_cmp(&b.1)) else { continue; };
            let which = from[i];
            let c = &colliders[which];
            let key = (k as u32, c.id);
            met.insert(key);
            let first = *anchors.entry(key).or_insert_with(|| to_own(c, p.at[k]));
            if friction <= 0. { continue; }
            let way = presses[i].way;
            let mut t = sub(from_own(c, first), p.at[k]);
            t = sub(t, scale(way, dot(t, way)));
            let (l, limit) = (len(t), (friction * deep).min(p.across * 0.25));
            let count = r.verts[k].len() as u32;
            if l > limit {
                t = scale(t, limit / l);
                anchors.insert(key, to_own(c, add(p.at[k], t)));
                slipping += count;
            }
            // Out of the collider again where going along took it under another part of it (a plate's rounded edge).
            moves[k] = push(k, add(moves[k], t));
            tangent += len(t) * count as f32;
            tangent_max = tangent_max.max(len(t));
        }
        anchors.retain(|key, _| met.contains(key));
    }
    // The dent runs out into the skin round it.
    let rounds = 6 + (soft * 10.) as usize;
    let fade = 0.80 + 0.08 * soft.min(1.5);
    let reach = 0.05 + 0.03 * soft;
    let far = along_skin(r, &p.at, &held, reach * 2.);
    let free: Vec<usize> = (0..n).filter(|&k| !held[k] && r.mask[k] > 0. && far[k] < f32::MAX).collect();
    for _ in 0..rounds {
        for &k in &free {
            let s = r.near[k].iter().fold([0.; 3], |s, m| add(s, moves[*m as usize]));
            moves[k] = scale(s, r.mask[k] * fade / r.near[k].len().max(1) as f32);
        }
    }
    let dented = moves.clone();
    // What was pressed away comes up round it: most next to the contact, none where it is held, less where her chest wall is near.
    let lift: Vec<f32> = (0..n).map(|k| if held[k] || far[k] == f32::MAX { 0. } else { r.mask[k] * smooth(0., 0.012, far[k]) * (-(far[k] / reach) * (far[k] / reach)).exp() }).collect();
    let most = depth.min(p.cap) * 0.9;
    let shape = |amount: f32, moves: &mut Vec<V3>| {
        moves.copy_from_slice(&dented);
        for &k in &free {
            if lift[k] <= 0. { continue; }
            // Never further than the contact goes in: it levels off instead.
            let up = most * (1. - (-amount * lift[k] / most.max(1e-6)).exp());
            moves[k] = push(k, add(dented[k], scale(p.normal[k], up)));
        }
    };
    // Outward as the triangles are wound.
    let out = { let (n0, _) = normals_of(&r.tris, &p.at); if n0.iter().zip(&p.normal).map(|(a, b)| dot(*a, *b)).sum::<f32>() < 0. { -1. } else { 1. } };
    let (mut low, mut high) = (0f32, None::<f32>);
    let mut amount = depth.min(p.cap);
    let mut found = (0f32, 0f32);
    for _ in 0..12 {
        shape(amount, &mut moves);
        found = swept(&r.tris, &p.at, &moves, out);
        let want = keep * found.0;
        if (found.1 - want).abs() <= 0.01 * found.0 { break; }
        if found.1 < want { low = amount; } else { high = Some(amount); }
        amount = match high { Some(h) => (low + h) * 0.5, None => amount * 2. };
        if amount > 1. { break; }
    }
    let residual = (0..n).filter(|&k| r.mask[k] > 0.).flat_map(|k| { let q = add(p.at[k], moves[k]); presses.iter().filter_map(move |c| c.depth(q).filter(|d| *d > 0. && *d <= c.thick() + p.cap)) }).fold(0f32, f32::max);
    Some(Solved { moves, held: order.iter().map(|&k| r.verts[k].len() as u32).sum(), depth, residual, dent: found.0, bulge: found.1, tangent, tangent_max, slipping })
}

/// The region's moves as the morph takes them: before the skin (the posed skin's inverse), and the turn of its normals.
fn hand_out(mesh: &Mesh, r: &Region, p: &Posed, moves: &[V3], out: &mut Vec<(u32, [f32; 6])>) -> (u32, f32) {
    let to: Vec<V3> = p.at.iter().zip(moves).map(|(a, d)| add(*a, *d)).collect();
    let (before, _) = normals_of(&r.tris, &p.at);
    let (after, _) = normals_of(&r.tris, &to);
    let (mut count, mut most) = (0, 0f32);
    for k in 0..to.len() {
        let l = len(moves[k]);
        if l < LEAST_MOVE_M { continue; }
        most = most.max(l);
        let inv = mat_inv_pub(&p.skin[k]);
        let d = vector(&inv, moves[k]);
        for &j in &r.verts[k] {
            // The mesh's own normal, turned as her skin turned.
            let own = mesh.normals.get(j as usize).copied().unwrap_or([0.; 3]);
            let posed = unit(vector(&p.skin[k], own));
            let (a, b) = (before[k], after[k]);
            let axis = cross(a, b); let (s, c) = (len(axis), dot(a, b));
            let turned = if s < 1e-7 { posed } else { let x = scale(axis, 1. / s); add(add(scale(posed, c), scale(cross(x, posed), s)), scale(x, dot(x, posed) * (1. - c))) };
            let back = unit(vector(&inv, turned));
            let turn = if back == [0.; 3] { [0.; 3] } else { sub(back, unit(own)) };
            out.push((j, [d[0], d[1], d[2], turn[0], turn[1], turn[2]])); count += 1;
        }
    }
    (count, most)
}

/// One solve of a mesh as `skins` stand it: the numbers and the moves.
fn solve_mesh(mesh: &Mesh, regions: &[Region], skins: &[Mat4], colliders: &[OkSqueezeCollider], keep: f32, soft: f32, mut drag: Option<(&mut Drags, f32)>, stats: &mut OkSqueezeStats) -> Vec<(u32, [f32; 6])> {
    let mut all = Vec::new();
    let mut dragged = 0f32;
    for r in regions {
        let Some(p) = pose(mesh, r, skins) else { continue; };
        let volume = |moves: Option<&[V3]>| -> f32 {
            let q = |k: u32| sub(moves.map_or(p.at[k as usize], |m| add(p.at[k as usize], m[k as usize])), p.base);
            (r.tris.iter().map(|t| dot(q(t[0]), cross(q(t[1]), q(t[2]))) as f64).sum::<f64>() / 6.).abs() as f32
        };
        stats.region_verts[r.id] = r.count;
        stats.region_rest_m3[r.id] = volume(None);
        stats.region_volume_m3[r.id] = stats.region_rest_m3[r.id];
        let own = drag.as_mut().map(|(all, friction)| {
            let at = match all.iter().position(|(id, _)| *id == r.id) { Some(at) => at, None => { all.push((r.id, Default::default())); all.len() - 1 } };
            (&mut all[at].1, *friction)
        });
        let Some(s) = solve_region(r, &p, colliders, keep, soft, own) else { continue; };
        dragged += s.tangent;
        stats.tangent_max_m = stats.tangent_max_m.max(s.tangent_max);
        stats.slipping_verts += s.slipping;
        let (count, most) = hand_out(mesh, r, &p, &s.moves, &mut all);
        stats.region_volume_m3[r.id] = volume(Some(&s.moves));
        stats.region_moved[r.id] = count;
        stats.contact_verts += s.held;
        stats.max_depth_m = stats.max_depth_m.max(s.depth);
        stats.max_move_m = stats.max_move_m.max(most);
        stats.residual_depth_m = stats.residual_depth_m.max(s.residual);
        stats.cap_m = stats.cap_m.max(p.cap);
        stats.dent_volume_m3 += s.dent;
        stats.bulge_volume_m3 += s.bulge;
    }
    all.sort_unstable_by_key(|(j, _)| *j);
    stats.tangent_mean_m = if stats.contact_verts > 0 { dragged / stats.contact_verts as f32 } else { 0. };
    stats.moved_verts = all.len() as u32;
    all
}

fn body_of(session: &OkSession) -> Option<(usize, &SessionPart)> {
    if session.sex == 0 { return None; }
    session.parts.iter().enumerate().filter(|(_, p)| p.role == "body" && p.skel_kind == 1 && p.runtime_accessory.is_none()).max_by_key(|(_, p)| p.rest_positions.len())
}

/// Her regions, cut once a body (another one when her body was built again).
fn regions<'a>(state: &'a mut State, session: &OkSession) -> Option<&'a Body> {
    let skel = session.body_skel.as_ref()?;
    let (part, p) = body_of(session)?;
    let place = (p.rest_positions.as_ptr() as usize, p.bone_idx.as_ptr() as usize);
    if !state.body.as_ref().is_some_and(|b| b.part == part && b.place == place && b.verts == p.rest_positions.len()) {
        let begin = std::time::Instant::now();
        let sides: Vec<Option<usize>> = skel.names.iter().take(if p.bind_poses.is_empty() { usize::MAX } else { p.bind_poses.len() }).map(|n| breast_side(n)).collect();
        let regions = cut(&Mesh::of(p), &sides);
        let prepare_ms = begin.elapsed().as_secs_f32() * 1000.;
        crate::ffi::ffi_log(0, &format!("squeeze: her body part={part} verts={} regions={:?} in {prepare_ms:.1} ms", p.rest_positions.len(), regions.iter().map(|r| (r.id, r.count)).collect::<Vec<_>>()));
        state.body = Some(Body { part, place, verts: p.rest_positions.len(), regions, prepare_ms });
        state.drags.clear();
        state.cloth = Cloth::default();
    }
    state.body.as_ref()
}
fn skins_of(session: &OkSession, p: &SessionPart) -> Option<Vec<Mat4>> {
    let (worlds, binds) = crate::skel_export::palettes(session.body_skel.as_ref()?, p);
    Some(worlds.iter().zip(&binds).map(|(w, b)| mat_mul_pub(w, b)).collect())
}

/// -1 a collider or a parameter that is no number.
pub fn set(session: &OkSession, colliders: &[OkSqueezeCollider], params: OkSqueezeParams) -> i32 {
    let fine = |c: &OkSqueezeCollider| (0..=2).contains(&c.kind) && c.center.iter().chain(&c.rot).chain(&c.half).chain([&c.radius]).all(|v| v.is_finite());
    if !colliders.iter().all(fine) || params.softness.is_nan() || params.friction.is_nan() || params.softness_scale.is_nan() || params.volume_keep.is_nan() || params.press_tau_s.is_nan() || params.release_tau_s.is_nan() || params.creep.is_nan() { return -1; }
    with(session as *const _ as usize, |s| { s.colliders = colliders.to_vec(); s.params = params; });
    colliders.len() as i32
}

/// None: no female body. Her body's part, the moves, their revision.
pub fn solve<R>(session: &OkSession, dt: f32, f: impl FnOnce(usize, &[(u32, [f32; 6])], u32) -> R) -> Option<R> {
    with(session as *const _ as usize, |state| {
        let begin = std::time::Instant::now();
        let (part, prepare_ms) = { let b = regions(state, session)?; (b.part, b.prepare_ms) };
        let p = &session.parts[part];
        let live: Vec<OkSqueezeCollider> = state.colliders.iter().filter(|c| c.kind != 0).copied().collect();
        let keep = if (0. ..=1.).contains(&state.params.volume_keep) { state.params.volume_keep } else { 0.9 };
        let soft = softness_of(&state.params, session.bust_softness);
        let mut stats = OkSqueezeStats { body_part: part as i32, body_verts: p.rest_positions.len() as u32, colliders: live.len() as u32,
            solves: state.stats.solves + 1, revision: state.stats.revision, prepare_ms, softness: soft, ..Default::default() };
        let skins = skins_of(session, p)?;
        let friction = if state.params.friction > 0. { state.params.friction.min(1.) } else { 0. };
        let target = solve_mesh(&Mesh::of(p), &state.body.as_ref()?.regions, &skins, &live, keep, soft, Some((&mut state.drags, friction)), &mut stats);
        // What is handed out lags behind it; the numbers above stay the press's own, these three are what is drawn.
        let moves = lag_step(&mut state.lag, &target, stats.contact_verts > 0, dt, lag_of(&state.params, soft));
        stats.moved_verts = moves.len() as u32;
        stats.filtered_move_m = moves.iter().map(|(_, d)| (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()).fold(0., f32::max);
        stats.creep_charge = state.lag.charge;
        if moves != state.moves { stats.revision += 1; }
        if state.params.cloth >= 0. { clothes(session, part, &skins, state.body.as_ref()?, &moves, &mut state.cloth, &mut stats); } else { state.cloth.moves.clear(); own_clear(session as *const _ as usize); }
        // Her garments with their own rig that follow: off the GPU's own push (cloth_gpu), which knows nothing of the press.
        if crate::cloth_gpu::on() { crate::cloth_gpu::note(session as *const _ as usize, 2, &own_parts(session)); }
        stats.solve_ms = begin.elapsed().as_secs_f32() * 1000.;
        state.moves = moves; state.stats = stats;
        Some(f(part, &state.moves, stats.revision))
    })
}
pub fn stats(session: &OkSession) -> OkSqueezeStats { with(session as *const _ as usize, |s| s.stats) }
/// Her clothes' moves of the last solve: by garment (session part), vertex and move in the garment mesh's own space.
pub fn cloth(session: &OkSession) -> Vec<(usize, Vec<(u32, V3)>)> { with(session as *const _ as usize, |s| s.cloth.moves.clone()) }

/// Her clothes over her pressed skin take its moves (squeeze_cloth). The garments on her body skeleton only; one with a
/// rig of its own is counted and left.
fn clothes(session: &OkSession, body: usize, skins: &[Mat4], cut: &Body, moves: &[(u32, [f32; 6])], cloth: &mut Cloth, stats: &mut OkSqueezeStats) {
    use crate::squeeze_cloth as sc;
    let begin = std::time::Instant::now();
    let key = session as *const _ as usize;
    let seen: Vec<(usize, usize, usize)> = session.parts.iter().enumerate().filter(|(i, p)| *i != body && wears(p)).map(|(i, p)| (i, p.rest_positions.as_ptr() as usize, p.rest_positions.len())).collect();
    // Looked at when she is first pressed, and again when what she wears has changed.
    if moves.is_empty() && seen != cloth.seen { *cloth = Cloth::default(); }
    if !moves.is_empty() && (seen != cloth.seen || cloth.skin.is_empty()) {
        *cloth = Cloth { seen: seen.clone(), ..Default::default() };
        let bp = &session.parts[body];
        let mesh = Mesh::of(bp);
        let mut skin = Vec::new();
        for r in &cut.regions {
            let Some(p) = pose(&mesh, r, skins) else { continue; };
            cloth.out = add(cloth.out, p.axis);
            for k in 0..p.at.len() { if r.mask[k] > 0. { skin.push((r.verts[k][0], p.at[k])); } }
        }
        cloth.out = unit(cloth.out);
        skin.sort_unstable_by_key(|s| s.0);
        cloth.skin = std::sync::Arc::new(skin);
        for &(i, _, _) in &seen {
            let g = &session.parts[i];
            if g.skel_kind != 1 || g.runtime_accessory.is_some() { cloth.unfollowed += 1; continue; }
            let Some(gs) = skins_of(session, g) else { continue; };
            let at: Vec<V3> = (0..g.rest_positions.len()).map(|j| match (g.bone_idx.get(j), g.weights.get(j)) {
                (Some(b), Some(w)) => point(&sc::blended(&gs, b, w), g.rest_positions[j]),
                _ => [f32::NAN; 3],
            }).collect();
            let ties = sc::tie(&cloth.skin, &at);
            if !ties.is_empty() { cloth.worn.push(Worn { part: i, ties, at }); }
        }
        let skin = &*cloth.skin;
        let rest = |j: u32| skin.binary_search_by_key(&j, |s| s.0).ok().map(|at| skin[at].1);
        cloth.rest_poke = cloth.worn.iter().map(|w| sc::poking(&w.ties, &w.at, &rest, cloth.out)).sum();
    }
    cloth.moves.clear();
    // What her garments with their own rig did with the last solve's moves (they are solved before this one).
    let own = own_seen(key);
    let tied = own.iter().filter(|(_, s)| s.0 > 0).count() as u32;
    stats.cloth_parts = cloth.worn.len() as u32 + tied;
    stats.cloth_moved_verts = own.iter().map(|(_, s)| s.1).sum();
    stats.cloth_unfollowed_parts = cloth.unfollowed.saturating_sub(own.len() as u32);
    stats.cloth_poke_rest = cloth.rest_poke + own.iter().map(|(_, s)| s.2).sum::<u32>();
    let own_poke: u32 = own.iter().map(|(_, s)| s.3).sum();
    stats.cloth_poke_verts = own_poke;
    if moves.is_empty() { own_clear(key); stats.cloth_moved_verts = 0; stats.cloth_poke_verts = 0; stats.cloth_ms = begin.elapsed().as_secs_f32() * 1000.; return; }
    // Her skin's moves in her skeleton's space, by body vertex.
    let bp = &session.parts[body];
    let world: Vec<(u32, V3)> = moves.iter().filter_map(|(j, d)| {
        let (b, w) = (bp.bone_idx.get(*j as usize)?, bp.weights.get(*j as usize)?);
        let (x, y, z) = (d[0], d[1], d[2]);
        Some((*j, vector(&sc::blended(skins, b, w), [x, y, z])))
    }).collect();
    if cloth.unfollowed > 0 { own_put(key, &cloth.skin, world.clone(), cloth.out); }
    if cloth.worn.is_empty() { stats.cloth_ms = begin.elapsed().as_secs_f32() * 1000.; return; }
    let skin = &*cloth.skin;
    let rest = |j: u32| skin.binary_search_by_key(&j, |s| s.0).ok().map(|at| skin[at].1);
    let moved = |j: u32| world.binary_search_by_key(&j, |m| m.0).ok().map_or([0.; 3], |k| world[k].1);
    let mut poke = 0;
    for w in &cloth.worn {
        let g = &session.parts[w.part];
        let Some(gs) = skins_of(session, g) else { continue; };
        let along = sc::follow(&w.ties, &world, cloth.out, |_, d| d);
        let mut worn = w.at.clone();
        for (v, d) in &along { if let Some(p) = worn.get_mut(*v as usize) { *p = add(*p, *d); } }
        poke += sc::grown(&w.ties, &worn, &along, &rest, &moved, cloth.out).0;
        let own: Vec<(u32, V3)> = along.iter().filter_map(|(v, d)| {
            let (b, wt) = (g.bone_idx.get(*v as usize)?, g.weights.get(*v as usize)?);
            Some((*v, vector(&mat_inv_pub(&sc::blended(&gs, b, wt)), *d)))
        }).collect();
        stats.cloth_moved_verts += own.len() as u32;
        if !own.is_empty() { cloth.moves.push((w.part, own)); }
    }
    stats.cloth_poke_verts = poke + own_poke;
    stats.cloth_ms = begin.elapsed().as_secs_f32() * 1000.;
}

/// Her region's apex, outward axis, radius and depth as she stands now. None: she has no such region.
pub fn probe(session: &OkSession, region: usize) -> Option<[f32; 9]> {
    with(session as *const _ as usize, |state| {
        let b = regions(state, session)?;
        let part = &session.parts[b.part];
        let r = b.regions.iter().find(|r| r.id == region)?;
        let p = pose(&Mesh::of(part), r, &skins_of(session, part)?)?;
        Some([p.apex[0], p.apex[1], p.apex[2], p.axis[0], p.axis[1], p.axis[2], p.across, p.cap / FLESH_SHARE, 0.])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_structs_are_as_the_header_says() {
        assert_eq!(std::mem::size_of::<OkSqueezeCollider>(), 52);
        assert_eq!(std::mem::size_of::<OkSqueezeParams>(), 32);
        assert_eq!(std::mem::size_of::<OkSqueezeStats>(), 4 * (8 + 16 + 6 + 16 + 14));
    }
    #[test]
    fn her_softness_is_the_cards_times_the_scale() {
        let with = |softness: f32, scale: f32| OkSqueezeParams { softness, softness_scale: scale, ..Default::default() };
        // No scale given is 1, not 0: the card's softness as it is.
        assert_eq!(softness_of(&OkSqueezeParams::default(), 0.6), 0.6);
        assert_eq!(softness_of(&with(-1., 1.), 0.6), 0.6);
        assert_eq!(softness_of(&with(-1., 0.5), 0.6), 0.3);
        assert_eq!(softness_of(&with(-1., 2.), 0.6), 1.2);
        // One given outright is scaled as well, and both ends are held.
        assert_eq!(softness_of(&with(0.4, 2.), 0.9), 0.8);
        assert_eq!(softness_of(&with(-1., 100.), 0.6), softness_of(&with(1.5, 1.), 0.6));
        assert_eq!(softness_of(&with(-1., 0.01), 1.), 0.25);
        assert_eq!(softness_of(&with(-1., 3.), 1.), 1.5);
    }

    /// Two half balls on a wall, 6 cm round, each split along a seam as a UV map splits it. Bone 0 the wall, 1 and 2 the balls.
    struct Balls { rest: Vec<V3>, normals: Vec<V3>, indices: Vec<u32>, bones: Vec<[u16; 4]>, weights: Vec<[f32; 4]>, seam: Vec<(u32, u32)> }
    const R: f32 = 0.06;
    const ID: Mat4 = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]];
    fn balls(flip: bool) -> Balls {
        let mut b = Balls { rest: vec![], normals: vec![], indices: vec![], bones: vec![], weights: vec![], seam: vec![] };
        let (up, round) = (30usize, 72usize);
        for side in 0..2 {
            let cx = if side == 0 { 0.09 } else { -0.09 };
            let first = b.rest.len() as u32;
            // From the top down the ball, then out along the wall.
            for i in 0..=up + 8 {
                for k in 0..=round {
                    let turn = (k % round) as f32 / round as f32 * std::f32::consts::TAU;
                    let (r, z, nr, nz) = if i <= up { let a = i as f32 / up as f32 * std::f32::consts::FRAC_PI_2; (R * a.sin(), R * a.cos(), a.sin(), a.cos()) }
                        else { (R + (i - up) as f32 * 0.003, 0., 0., 1.) };
                    b.rest.push([cx + r * turn.cos(), r * turn.sin(), z]);
                    b.normals.push([nr * turn.cos(), nr * turn.sin(), nz]);
                    let w = 1. - smooth(R, R + 0.02, r);
                    b.bones.push([1 + side as u16, 0, 0, 0]); b.weights.push([w, 1. - w, 0., 0.]);
                }
                b.seam.push((first + (i * (round + 1)) as u32, first + (i * (round + 1) + round) as u32));
            }
            for i in 0..up + 8 { for k in 0..round {
                let v = |i: usize, k: usize| first + (i * (round + 1) + k) as u32;
                for t in [[v(i, k), v(i + 1, k), v(i + 1, k + 1)], [v(i, k), v(i + 1, k + 1), v(i, k + 1)]] { b.indices.extend(if flip { [t[0], t[2], t[1]] } else { t }); }
            } }
        }
        b
    }
    impl Balls {
        fn mesh(&self) -> Mesh<'_> { Mesh { rest: &self.rest, normals: &self.normals, indices: &self.indices, bones: &self.bones, weights: &self.weights } }
        fn press(&self, skins: &[Mat4], colliders: &[OkSqueezeCollider], soft: f32) -> (OkSqueezeStats, Vec<(u32, [f32; 6])>) {
            let regions = cut(&self.mesh(), &[None, Some(BUST_L), Some(BUST_R)]);
            assert_eq!(regions.len(), 2);
            let mut s = OkSqueezeStats::default();
            let moves = solve_mesh(&self.mesh(), &regions, skins, colliders, 0.9, soft, None, &mut s);
            (s, moves)
        }
    }
    /// A plate over the first ball, its face `d` under the top (the plan's plate: 12 x 12 x 1 cm).
    fn plate(d: f32, slide: f32) -> OkSqueezeCollider {
        OkSqueezeCollider { kind: 1, id: 1, center: [0.09 + slide, 0., R - d + 0.005], rot: [0., 0., 0., 1.], half: [0.06, 0.06, 0.005], radius: 0.003 }
    }

    #[test]
    fn nothing_touching_nothing_moves() {
        let b = balls(false);
        for c in std::iter::once(vec![]).chain((-4..=4).map(|i| vec![plate(-0.02, i as f32 * 0.02)])).chain([vec![OkSqueezeCollider::default()]]) {
            let (s, moves) = b.press(&[ID; 3], &c, 0.5);
            assert!(moves.is_empty(), "{c:?}: {} moves", moves.len());
            assert_eq!((s.contact_verts, s.moved_verts), (0, 0));
            assert_eq!([s.max_move_m, s.max_depth_m, s.dent_volume_m3, s.bulge_volume_m3], [0.; 4]);
        }
        // Behind her, and far in front of her.
        for z in [-0.20, 0.30] { let mut c = plate(0., 0.); c.center[2] = z; assert!(b.press(&[ID; 3], &[c], 0.5).1.is_empty(), "a plate at {z}"); }
    }

    #[test]
    fn a_plate_presses_as_deep_as_it_goes_and_the_rest_comes_up_round_it() {
        for flip in [false, true] { for soft in [0., 0.5, 1.5] {
            let b = balls(flip);
            let mut last = (0., 0.);
            for d in [0.01f32, 0.02, 0.03] {
                let (s, moves) = b.press(&[ID; 3], &[plate(d, 0.)], soft);
                let what = format!("{d} soft {soft} flip {flip}: {s:?}");
                assert!(s.contact_verts > 0, "{what}");
                assert!((s.max_depth_m - d).abs() <= 0.001, "{what}");
                assert!(s.max_move_m >= 0.9 * d - 0.001 && s.max_move_m <= d + 0.001 && s.max_move_m <= s.cap_m, "{what}");
                assert!(s.residual_depth_m <= 0.0005, "{what}");
                let ratio = s.bulge_volume_m3 / s.dent_volume_m3;
                assert!((0.8..=1.0).contains(&ratio), "bulge {ratio}, {what}");
                assert!((s.region_volume_m3[0] / s.region_rest_m3[0] - 1.).abs() <= 0.05, "{what}");
                assert_eq!(s.region_moved[1], 0, "{what}");
                assert!(s.max_move_m >= last.0 && s.dent_volume_m3 > last.1, "{what}");
                last = (s.max_move_m, s.dent_volume_m3);
                // The two sides of the seam go together, and nothing shorter than 50 micrometres is handed out.
                let by: std::collections::HashMap<u32, [f32; 6]> = moves.iter().copied().collect();
                for (x, y) in &b.seam { assert_eq!(by.get(x).map(|m| [m[0], m[1], m[2]]), by.get(y).map(|m| [m[0], m[1], m[2]])); }
                assert!(moves.iter().all(|(_, m)| len([m[0], m[1], m[2]]) >= LEAST_MOVE_M * 0.999 && m.iter().all(|v| v.is_finite())));
                // Really flat under the plate and really out of it.
                for (j, m) in &moves { let q = add(b.rest[*j as usize], [m[0], m[1], m[2]]); assert!(q[2] <= R - d + 0.0006 || len([q[0] - 0.09, q[1], 0.]) > 0.0599, "{q:?} {what}"); }
            }
        } }
    }

    #[test]
    fn the_moves_are_in_the_meshs_own_space() {
        // Her skeleton turned a quarter about y and moved: the plate turns with it, and the moves handed out stay the same.
        let b = balls(false);
        let m: Mat4 = [[0., 0., 1., 0.3], [0., 1., 0., 1.2], [-1., 0., 0., 0.1], [0., 0., 0., 1.]];
        let still = b.press(&[ID; 3], &[plate(0.02, 0.)], 0.5).1;
        let mut c = plate(0.02, 0.); c.center = point(&m, c.center); c.rot = [0., std::f32::consts::FRAC_1_SQRT_2, 0., std::f32::consts::FRAC_1_SQRT_2];
        let turned = b.press(&[m; 3], &[c], 0.5).1;
        assert_eq!(still.len(), turned.len());
        for (a, b) in still.iter().zip(&turned) { assert_eq!(a.0, b.0); for i in 0..6 { assert!((a.1[i] - b.1[i]).abs() < 2e-3, "{a:?} {b:?}"); } }
    }

    #[test]
    fn fingers_press_and_her_flesh_stands_between_them() {
        let b = balls(false);
        let finger = |x: f32| OkSqueezeCollider { kind: 2, id: 0, center: [0.09 + x, 0., R - 0.012 + 0.008], rot: [0., 0., 0., 1.], half: [0., 0.03, 0.], radius: 0.008 };
        let (s, moves) = b.press(&[ID; 3], &[finger(-0.016), finger(0.016)], 0.5);
        assert!(s.contact_verts > 0 && s.residual_depth_m <= 0.0005, "{s:?}");
        let height = |x: f32| moves.iter().map(|(j, m)| add(b.rest[*j as usize], [m[0], m[1], m[2]])).filter(|q| (q[0] - 0.09 - x).abs() < 0.003 && q[1].abs() < 0.004).map(|q| q[2]).fold(0f32, f32::max);
        assert!(height(0.) > height(0.016) + 0.005, "between {} under {}", height(0.), height(0.016));
    }

    /// The cards the plan accepts it on, opened for real: `OK_SQUEEZE_CARDS=<card;card> cargo test --release --lib her_own_body -- --ignored --nocapture`.
    /// Her garments with their own rig (session.rs's garment solve): while nothing presses her they come out bit for bit
    /// as they do with the squeeze never touched -- a collider that does not reach her, a press with `cloth` off, and after
    /// she is let go -- and under a press those over her bust go in with her skin.
    #[test]
    #[ignore = "reads base_v1 and the cards of OK_SQUEEZE_CARDS"]
    fn her_clothes_are_as_they_were_unless_she_is_pressed() {
        let lib = std::path::PathBuf::from(crate::test_support::project_path!("Content/IndependentResources/base_v1"));
        let cards = std::env::var("OK_SQUEEZE_CARDS").expect("OK_SQUEEZE_CARDS");
        let mut wrong = Vec::new();
        for card in cards.split(';') {
            let mut s = crate::session::open(&lib, Some(std::path::Path::new(card)), 0).unwrap_or_else(|e| panic!("{card}: {e}"));
            let name = std::path::Path::new(card).file_stem().unwrap().to_string_lossy().into_owned();
            let worn = |s: &OkSession| -> Vec<(usize, Vec<[u32; 3]>)> { s.parts.iter().enumerate().filter(|(_, p)| p.runtime_accessory.is_some() && p.role.starts_with("clothes")).map(|(i, p)| (i, p.positions.iter().map(|v| v.map(f32::to_bits)).collect())).collect() };
            // The garment solve itself (skin_all runs it only for a shared session).
            s.render_solved_accessories(); let before = worn(&s);
            assert!(before.iter().any(|b| !b.1.is_empty()), "{name}: the garment solve worked nothing out: this test cannot tell anything");
            s.render_solved_accessories();
            assert!(before == worn(&s), "{name}: her garments differ from one solve to the next with the squeeze never touched: this test cannot tell anything");
            let at = probe(&s, BUST_L).expect("a breast");
            let (apex, n) = ([at[0], at[1], at[2]], [at[3], at[4], at[5]]);
            let k = cross([0., 0., 1.], n); let c = n[2]; let w = ((1. + c) * 0.5).sqrt(); let rot = [k[0] / (2. * w), k[1] / (2. * w), k[2] / (2. * w), w];
            let plate = |d: f32| [OkSqueezeCollider { kind: 1, id: 1, center: add(apex, scale(n, 0.005 - d)), rot, half: [0.06, 0.06, 0.005], radius: 0.003 }];
            let mut say = |good: bool, what: &str| if !good { wrong.push(format!("{name}: {what}")); };
            // A plate 2 cm short of her.
            set(&s, &plate(-0.02), OkSqueezeParams { press_tau_s: -1., ..Default::default() });
            for _ in 0..2 { solve(&s, 0., |_, _, _| ()).unwrap(); s.render_solved_accessories(); }
            say(before == worn(&s), "a plate that does not reach her changed her clothes");
            say(OWN_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) == 0, "something is kept for her clothes with nothing pressed");
            // Pressed 3 cm, her clothes told to stay.
            set(&s, &plate(0.03), OkSqueezeParams { press_tau_s: -1., cloth: -1., ..Default::default() });
            for _ in 0..2 { solve(&s, 0., |_, _, _| ()).unwrap(); s.render_solved_accessories(); }
            say(stats(&s).contact_verts > 0, "the plate does not press her");
            say(before == worn(&s), "pressed with cloth off, her clothes changed");
            // Pressed 3 cm: they go with her skin (the garment solve takes the moves of the solve before it).
            set(&s, &plate(0.03), OkSqueezeParams { press_tau_s: -1., ..Default::default() });
            for _ in 0..3 { solve(&s, 0., |_, _, _| ()).unwrap(); s.render_solved_accessories(); }
            let t = stats(&s);
            let after = worn(&s);
            let changed: Vec<(usize, usize, f32)> = before.iter().zip(&after).map(|(b, a)| {
                let moved: Vec<f32> = b.1.iter().zip(&a.1).filter(|(x, y)| x != y).map(|(x, y)| len(sub(x.map(f32::from_bits), y.map(f32::from_bits)))).collect();
                (b.0, moved.len(), moved.iter().copied().fold(0., f32::max))
            }).filter(|c| c.1 > 0).collect();
            eprintln!("{name}: garments with their own rig {}, over her bust {}, vertices moved {} (changed by part, count, most m: {changed:?}), unfollowed {}, skin the press put through its cloth {} (furthest by garment {:?}; past its cloth unpressed, plain count {}), her skin moved {:.4} m, clothes {:.2} ms", before.len(), t.cloth_parts, t.cloth_moved_verts, t.cloth_unfollowed_parts, t.cloth_poke_verts, own_seen(&s as *const _ as usize).iter().map(|o| (o.0, o.1 .3, o.1 .4)).collect::<Vec<_>>(), t.cloth_poke_rest, t.filtered_move_m, t.cloth_ms);
            say(t.cloth_parts > 0 && t.cloth_moved_verts > 0, "none of her clothes follows the press");
            say(!changed.is_empty() && changed.iter().map(|c| c.1).sum::<usize>() == t.cloth_moved_verts as usize, "the garments' vertices that changed are not the ones counted");
            // (Her skin's own move is counted in her mesh's space, a bone's scale off: the press is the measure here.)
            say(changed.iter().all(|c| c.2 <= 0.03 + 5e-4) && changed.iter().any(|c| c.2 >= 0.02), "her clothes do not go in as far as the press, or go further");
            say(t.cloth_poke_verts == 0, "the press put her skin through her cloth");
            say(own_parts(&s).len() == t.cloth_parts as usize, "the garments to draw from the solve are not the ones that follow");
            // Let go: as they were, and nothing kept.
            set(&s, &[], OkSqueezeParams { press_tau_s: -1., ..Default::default() });
            for _ in 0..2 { solve(&s, 0., |_, _, _| ()).unwrap(); s.render_solved_accessories(); }
            say(before == worn(&s), "let go, her clothes are not as they were");
            say(OWN_ACTIVE.load(std::sync::atomic::Ordering::Relaxed) == 0 && own_parts(&s).is_empty(), "let go, something is still kept for her clothes");
            forget(&s as *const _ as usize);
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
    #[test]
    #[ignore = "reads base_v1 and the cards of OK_SQUEEZE_CARDS"]
    fn her_own_body_gives_way() {
        let lib = std::path::PathBuf::from(crate::test_support::project_path!("Content/IndependentResources/base_v1"));
        let cards = std::env::var("OK_SQUEEZE_CARDS").expect("OK_SQUEEZE_CARDS");
        let mut wrong = Vec::new();
        for card in cards.split(';') {
            let s = crate::session::open(&lib, Some(std::path::Path::new(card)), 0).unwrap_or_else(|e| panic!("{card}: {e}"));
            let name = std::path::Path::new(card).file_stem().unwrap().to_string_lossy().into_owned();
            for side in [BUST_L, BUST_R] {
                let at = probe(&s, side).expect("a breast");
                let (apex, n) = ([at[0], at[1], at[2]], [at[3], at[4], at[5]]);
                eprintln!("{name} side {side}: apex {apex:.3?} axis {n:.3?} across {:.3} deep {:.3} soft {:.2}", at[6], at[7], s.bust_softness);
                // z onto the axis.
                let k = cross([0., 0., 1.], n); let c = n[2]; let w = ((1. + c) * 0.5).sqrt(); let rot = [k[0] / (2. * w), k[1] / (2. * w), k[2] / (2. * w), w];
                let mut last = 0.;
                for d in [-0.02f32, 0.01, 0.02, 0.03] {
                    let center = add(apex, scale(n, 0.005 - d));
                    set(&s, &[OkSqueezeCollider { kind: 1, id: 1, center, rot, half: [0.06, 0.06, 0.005], radius: 0.003 }], OkSqueezeParams { press_tau_s: -1., ..Default::default() });
                    let count = solve(&s, 0., |_, m, _| m.len()).unwrap(); let t = stats(&s);
                    let ratio = if t.dent_volume_m3 > 0. { t.bulge_volume_m3 / t.dent_volume_m3 } else { 0. };
                    eprintln!("  d {d:>5}: verts {} region {} contact {} moved {} depth {:.4} most {:.4} left {:.4} cap {:.3} bulge/dent {ratio:.2} volume {:+.1}% other {} cut {:.1} ms solve {:.2} ms", t.body_verts, t.region_verts[side], t.contact_verts,
                        t.moved_verts, t.max_depth_m, t.max_move_m, t.residual_depth_m, t.cap_m, (t.region_volume_m3[side] / t.region_rest_m3[side] - 1.) * 100., t.region_moved[1 - side], t.prepare_ms, t.solve_ms);
                    let mut say = |good: bool, what: &str| if !good { wrong.push(format!("{name} side {side} d {d}: {what}")); };
                    if d < 0. { say(count == 0 && t.contact_verts == 0, "moved without a touch"); continue; }
                    let hope = d.min(t.cap_m);
                    say((t.max_depth_m - d).abs() <= 0.001, "depth"); say(t.max_move_m >= 0.9 * hope - 0.001 && t.max_move_m <= hope + 0.001, "move");
                    say(d > t.cap_m || t.residual_depth_m <= 0.0005, "left in"); say((0.8..=1.).contains(&ratio), "bulge"); say(t.region_moved[1 - side] == 0, "the other side");
                    say((t.region_volume_m3[side] / t.region_rest_m3[side] - 1.).abs() <= 0.05, "volume"); say(t.max_move_m >= last, "less than before"); say(t.solve_ms <= 4., "slow"); last = t.max_move_m;
                }
                set(&s, &[], OkSqueezeParams { press_tau_s: -1., ..Default::default() }); let before = stats(&s).revision;
                assert_eq!(solve(&s, 0., |_, m, r| (m.len(), r)), Some((0, before + 1))); assert_eq!(solve(&s, 0., |_, m, r| (m.len(), r)), Some((0, before + 1)));
            }
            forget(&s as *const _ as usize);
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn a_plate_sliding_away_lets_go_little_by_little() {
        // Its flat face presses all the way: what it moves changes by steps, never by a jump (it used to turn to its edge
        // once slid 8 cm, the plan's section 9).
        let b = balls(false);
        let mut last = None::<f32>;
        let mut seen = Vec::new();
        for step in 0..=160 {
            let (s, _) = b.press(&[ID; 3], &[plate(0.02, 0.001 * step as f32)], 0.5);
            if let Some(l) = last { assert!((s.max_move_m - l).abs() <= 0.002, "slide {} mm: {} then {}", step, l, s.max_move_m); }
            last = Some(s.max_move_m); seen.push(s.max_move_m);
        }
        assert!((seen[0] - 0.02).abs() < 1e-3, "over her: {}", seen[0]);
        assert_eq!(*seen.last().unwrap(), 0., "16 cm away: {:?}", seen);
    }
    /// The same press solved again and again as the plate slides: (slide, friction) by step, her skin's lag left out.
    fn slide(b: &Balls, drags: &mut Drags, at: f32, friction: f32) -> OkSqueezeStats {
        let regions = cut(&b.mesh(), &[None, Some(BUST_L), Some(BUST_R)]);
        let mut s = OkSqueezeStats::default();
        solve_mesh(&b.mesh(), &regions, &[ID; 3], &[plate(0.02, at)], 0.9, 0.5, Some((drags, friction)), &mut s);
        s
    }
    #[test]
    fn her_skin_goes_along_with_a_plate_that_slides() {
        let b = balls(false);
        // Met and not moved: nothing is dragged.
        let mut drags = Drags::new();
        let still = slide(&b, &mut drags, 0., 0.5);
        assert!(still.contact_verts > 0 && still.tangent_mean_m == 0. && still.slipping_verts == 0, "{still:?}");
        // A little way, within what the friction holds (0.5 x 2 cm at the deepest): all of it, and back again to nothing.
        let near = slide(&b, &mut drags, 0.003, 0.5);
        assert!(near.tangent_max_m > 0.0025 && near.tangent_max_m <= 0.003 + 1e-5, "{near:?}");
        // (Not quite: at the rim of the contact the press is shallow, the skin there slid off on the way out and is now
        // taken a little the other way. Well under a millimetre.)
        let back = slide(&b, &mut drags, 0., 0.5);
        assert!(back.tangent_mean_m < 0.0005 && back.tangent_mean_m < 0.2 * near.tangent_mean_m, "{} after {}", back.tangent_mean_m, near.tangent_mean_m);
        // 2 cm in ten steps: taken along, and sliding off where it is past what the friction holds.
        let mut s = still;
        for step in 1..=10 { s = slide(&b, &mut drags, 0.002 * step as f32, 0.5); }
        assert!(s.tangent_mean_m > 0.002 && s.tangent_mean_m < 0.02, "{s:?}");
        assert!(s.tangent_max_m <= 0.5 * 0.02 + 1e-4 && s.slipping_verts > 0, "{s:?}");
        // The press itself is as deep as without friction.
        assert!((s.max_depth_m - 0.02).abs() < 1.5e-3 && s.residual_depth_m < 5e-4, "{s:?}");
        // More friction, more of it.
        let mut hard = Drags::new();
        slide(&b, &mut hard, 0., 1.);
        let mut h = s;
        for step in 1..=10 { h = slide(&b, &mut hard, 0.002 * step as f32, 1.); }
        assert!(h.tangent_mean_m > s.tangent_mean_m, "{} against {}", h.tangent_mean_m, s.tangent_mean_m);
        // The other way round: with none, the same slide drags nothing at all.
        let mut none = Drags::new();
        slide(&b, &mut none, 0., 0.);
        let mut z = s;
        for step in 1..=10 { z = slide(&b, &mut none, 0.002 * step as f32, 0.); }
        assert!(z.tangent_mean_m == 0. && z.tangent_max_m == 0. && z.slipping_verts == 0, "{z:?}");
        // Lifted off and put back: it meets her anew.
        slide(&b, &mut drags, 0.5, 0.5);
        let again = slide(&b, &mut drags, 0.02, 0.5);
        assert!(again.contact_verts > 0 && again.tangent_mean_m == 0., "{again:?}");
    }

    /// A press of 2 cm on three vertices, and one of 0.1 mm on a fourth.
    fn asked() -> Moves { vec![(3, [0.02, 0., 0., 0.1, 0., 0.]), (7, [0., 0.012, 0.016, 0., 0., 0.]), (9, [0., 0., 0.02, 0., 0., 0.]), (40, [0.0001, 0., 0., 0., 0., 0.])] }
    fn most(m: &[(u32, [f32; 6])]) -> f32 { m.iter().map(|(_, d)| len([d[0], d[1], d[2]])).fold(0., f32::max) }
    /// `seconds` on in steps of 10 ms.
    fn run(lag: &mut Lag, target: &[(u32, [f32; 6])], touching: bool, seconds: f32, taus: Option<(f32, f32, f32)>) -> Moves {
        let mut out = Vec::new();
        for _ in 0..(seconds / 0.01).round() as usize { out = lag_step(lag, target, touching, 0.01, taus); }
        out
    }
    #[test]
    fn her_skin_gives_way_quickly_and_comes_back_slower() {
        let taus = lag_of(&OkSqueezeParams::default(), 1.);
        let (press, release, creep) = taus.unwrap();
        assert!(press == 0.03 && (release - 0.05).abs() < 1e-6 && creep == 0.15);
        let mut lag = Lag::default();
        let at = most(&run(&mut lag, &asked(), true, 0.03, taus)) / 0.02;
        assert!((0.55..=0.72).contains(&at), "after 0.03 s {at}");
        assert!(most(&run(&mut lag, &asked(), true, 0.07, taus)) / 0.02 >= 0.93);
        let full = run(&mut lag, &asked(), true, 0.2, taus);
        assert!(most(&full) / 0.02 >= 0.99);
        // Every vertex of the press is there, the small one too (it starts under the least move handed out), and the turn
        // of a normal lags as its move does.
        assert_eq!(full.iter().map(|m| m.0).collect::<Vec<_>>(), vec![3, 7, 9, 40]);
        assert!((full[0].1[3] - 0.1).abs() < 1e-3);
        // A short press: 0.2 s after it lets go, under a twentieth of it is left.
        assert!(most(&run(&mut lag, &[], false, 0.2, taus)) <= 0.05 * 0.02);
    }
    #[test]
    fn a_long_press_leaves_its_dent_a_while() {
        let taus = lag_of(&OkSqueezeParams::default(), 1.);
        let mut lag = Lag::default();
        run(&mut lag, &asked(), true, 5., taus);
        assert!((0.75..=0.85).contains(&lag.charge), "charge {}", lag.charge);
        let left = most(&run(&mut lag, &[], false, 0.5, taus)) / 0.02;
        assert!((0.03..=0.20).contains(&left), "0.5 s after a 5 s press {left}");
        // And it goes: nothing is handed out, then nothing is kept.
        assert!(run(&mut lag, &[], false, 6., taus).is_empty());
        run(&mut lag, &[], false, 6., taus);
        assert!(lag.shown.is_empty() && lag.held.is_empty() && lag.charge == 0.);
        // The other way round: with no creep the same long press leaves nothing 0.5 s on, so what was left above is the
        // creep's and not the release still on its way.
        let none = lag_of(&OkSqueezeParams { creep: -1., ..Default::default() }, 1.);
        let mut lag = Lag::default();
        run(&mut lag, &asked(), true, 5., none);
        assert!(most(&run(&mut lag, &[], false, 0.5, none)) / 0.02 < 0.03);
    }
    #[test]
    fn with_no_lag_the_press_is_drawn_at_once() {
        let off = lag_of(&OkSqueezeParams { press_tau_s: -1., ..Default::default() }, 1.);
        assert_eq!(off, None);
        let mut lag = Lag::default();
        assert_eq!(lag_step(&mut lag, &asked(), true, 0., off), asked());
        assert!(lag_step(&mut lag, &[], false, 0., off).is_empty());
        // The numbers given are held to their ranges.
        assert_eq!(lag_of(&OkSqueezeParams { press_tau_s: 9., release_tau_s: 9., creep: 9., ..Default::default() }, 0.), Some((0.5, 1., 0.5)));
        // No time passing moves nothing.
        let taus = lag_of(&OkSqueezeParams::default(), 1.);
        assert!(lag_step(&mut Lag::default(), &asked(), true, 0., taus).is_empty());
    }

    /// A wall-clock measurement: beside the whole suite it read 4.7 ms where alone it is under 2 (2026-12-24), so it is
    /// run alone. The gate that counts is the reader's (Tools/tests/squeeze_smoke.lua, solve_ms on her own body).
    #[test]
    #[ignore = "a wall-clock measurement, run alone: cargo test --release --lib a_solve_is_quick -- --ignored"]
    fn a_solve_is_quick() {
        let b = balls(false);
        let mut best = f32::MAX;
        for _ in 0..8 { let t = std::time::Instant::now(); let regions = cut(&b.mesh(), &[None, Some(BUST_L), Some(BUST_R)]); let cutting = t.elapsed(); let t = std::time::Instant::now();
            solve_mesh(&b.mesh(), &regions, &[ID; 3], &[plate(0.03, 0.)], 0.9, 1.5, None, &mut OkSqueezeStats::default()); best = best.min(t.elapsed().as_secs_f32() * 1000.); eprintln!("cut {:.2} ms, solve {best:.2} ms, {} vertices", cutting.as_secs_f64() * 1000., b.rest.len()); }
        assert!(best <= 4., "{best} ms");
    }
}
