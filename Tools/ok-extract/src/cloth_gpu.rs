//! Her garments with their own rig drawn on the GPU while her clothes are pushed out over her skin (belly_bulge cover)
//! and follow her thighs' jiggle (thigh_jiggle::follow_own) (user, 2026-11-14: all of Lan's clothes on the GPU, 120 FPS).
//!
//! Without this, a garment either of them moves is drawn from its CPU vertices: the whole mesh skinned, pushed and uploaded
//! every frame. With it on (`ok_cloth_gpu_set`), Unreal keeps such a garment on its GPU route (palette skinning) and adds
//! each vertex's move: the solve skins the garment as the CPU route would (`render_solved`, no physics step), pushes and
//! follows it exactly as there, and keeps only what moved (vertex, move in the session's Unity space, metres). The GPU adds
//! it after the placement correction, where the CPU route's positions are, so the drawn vertices are the same; normals are
//! the skinned ones on both routes (neither push nor jiggle turns them).
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static ON: AtomicBool = AtomicBool::new(false);
/// ok.ClothGpu 2: the push and the jiggle worked out on the GPU too (ClothCover.usf); 1 only the moves added there.
static GPU: AtomicBool = AtomicBool::new(false);
/// Per session: the garments the cover, the jiggle and the squeeze would draw from CPU vertices ([cover, jiggle, squeeze]).
static WANTED: Mutex<Option<HashMap<usize, [Vec<usize>; 3]>>> = Mutex::new(None);
/// Per (session, part): this pose's moves.
static MOVES: Mutex<Option<HashMap<(usize, usize), Vec<(u32, [f32; 3])>>>> = Mutex::new(None);

/// ok.ClothGpuVerify: the CPU route's moves worked out as well for a garment the GPU has taken, kept apart from `MOVES`
/// (which is what Unreal draws), so the gate can compare the two **in the one frame**. Diagnosis only, default off: it
/// costs what the CPU route costs, so the frame rate falls back to ok.ClothGpu 0's.
static VERIFY: AtomicBool = AtomicBool::new(false);
/// Per (session, part): this pose's moves as the CPU route works them out, while the GPU does the same garment.
static VERIFY_MOVES: Mutex<Option<HashMap<(usize, usize), Vec<(u32, [f32; 3])>>>> = Mutex::new(None);
/// Per (session, part): and the positions those moves are **measured from** (render_solved, before the push and the
/// jiggle). The GPU pushes from its own skinned positions (ClothCover.usf `Moved`), so the two sets of moves are only
/// comparable where the two baselines agree: the gate has to see both (2026-12-16; a push lands the cloth on her skin,
/// so a different baseline gives a different move and the **same** drawn position).
static VERIFY_BASE: Mutex<Option<HashMap<(usize, usize), Vec<[f32; 3]>>>> = Mutex::new(None);

pub fn set_on(on: bool) { ON.store(on, Ordering::Relaxed); }
pub fn set_verify(on: bool) { VERIFY.store(on, Ordering::Relaxed); }
pub fn verifying() -> bool { VERIFY.load(Ordering::Relaxed) }
pub fn put_verify(session: usize, part: usize, moves: Vec<(u32, [f32; 3])>) {
    VERIFY_MOVES.lock().unwrap().get_or_insert_with(HashMap::new).insert((session, part), moves);
}
/// What the CPU route worked out this pose for a garment the GPU has. None: nothing was worked out (not verifying, or the
/// flag was turned on after this pose's solve) -- which is **not** the same as "it moved nothing" (Some, empty), and the
/// gate must not read the one as the other: every vertex the GPU moved would count as a difference.
pub fn verify_moves(session: usize, part: usize) -> Option<Vec<(u32, [f32; 3])>> {
    VERIFY_MOVES.lock().unwrap().as_ref().and_then(|m| m.get(&(session, part)).cloned())
}
// ---- ok.ClothGpuVerify: how often each vertex's push was halved (cover.rs pushes_from's flip rounds)
// Halving is the only `* 0.5` either route does, and 0.5 is exact in binary floating point, so a GPU move that is the CPU's
// times 2^k means the two counted k different flipped triangles round that vertex (2026-12-16). The gate prints both counts
// to see whether that is really what happens. Per worker thread: the garment's `cover` runs on one.
thread_local! { static HALVE: std::cell::RefCell<Option<Vec<u32>>> = const { std::cell::RefCell::new(None) }; }
pub fn halve_begin(n: usize) { HALVE.with(|h| *h.borrow_mut() = Some(vec![0; n])); }
pub fn halve_note(j: usize) {
    HALVE.with(|h| { if let Ok(mut b) = h.try_borrow_mut() { if let Some(v) = b.as_mut() { if let Some(c) = v.get_mut(j) { *c += 1; } } } });
}
pub fn halve_take() -> Option<Vec<u32>> { HALVE.with(|h| h.borrow_mut().take()) }
// ---- ok.ClothGpuVerify: the stage between the skinned positions and the push (cover.rs `pushes`: the cloth that hugs her
// skin follows it, what hangs loose is lifted over it). The push works from `position + follow + lift`, so two routes whose
// skinned positions agree to 0.3 µm can still push differently if this stage differs -- and nobody had compared it
// (2026-12-16: comparing only the two ends cannot say which stage broke).
/// `(follow, lift, which of the two this garment worked out at all)`: a stage the CPU route never ran leaves zeroes
/// behind, which reads exactly like "it ran and moved nothing" -- and a garment with no follow (`follows()` gave None)
/// would otherwise be compared against whatever was there, so say which ran (2026-12-16).
pub struct LiftNote { pub follow: Vec<[f32; 3]>, pub lift: Vec<[f32; 3]>, pub has_follow: bool, pub has_lift: bool, pub serial: u32 }
thread_local! { static LIFT: std::cell::RefCell<Option<LiftNote>> = const { std::cell::RefCell::new(None) }; }
pub fn lift_begin(n: usize) {
    LIFT.with(|l| *l.borrow_mut() = Some(LiftNote { follow: vec![[0.; 3]; n], lift: vec![[0.; 3]; n], has_follow: false, has_lift: false, serial: 0 }));
}
/// `which`: 0 the cloth's follow, 1 the lift. Called only when that stage worked something out; not calling it is the
/// other answer, and the gate is told which.
pub fn lift_note(which: usize, v: &[[f32; 3]]) {
    LIFT.with(|l| { if let Ok(mut b) = l.try_borrow_mut() { if let Some(t) = b.as_mut() {
        let dst = if which == 0 { &mut t.follow } else { &mut t.lift };
        for (d, s) in dst.iter_mut().zip(v) { *d = *s; }
        if which == 0 { t.has_follow = true } else { t.has_lift = true }
    } } });
}
pub fn lift_take() -> Option<LiftNote> { LIFT.with(|l| l.borrow_mut().take()) }
/// Per (session, part): what the cloth's follow and the lift moved it by, and which of them ran, for the gate.
static VERIFY_LIFT: Mutex<Option<HashMap<(usize, usize), LiftNote>>> = Mutex::new(None);
pub fn put_verify_lift(session: usize, part: usize, both: LiftNote) {
    VERIFY_LIFT.lock().unwrap().get_or_insert_with(HashMap::new).insert((session, part), both);
}
pub fn verify_lift(session: usize, part: usize) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>, bool, bool, u32)> {
    VERIFY_LIFT.lock().unwrap().as_ref().and_then(|m| m.get(&(session, part)))
        .map(|n| (n.follow.clone(), n.lift.clone(), n.has_follow, n.has_lift, n.serial))
}
/// Per (session, part): that count per vertex, for the gate.
static VERIFY_HALVE: Mutex<Option<HashMap<(usize, usize), Vec<u32>>>> = Mutex::new(None);
pub fn put_verify_halve(session: usize, part: usize, counts: Vec<u32>) {
    VERIFY_HALVE.lock().unwrap().get_or_insert_with(HashMap::new).insert((session, part), counts);
}
pub fn verify_halve(session: usize, part: usize) -> Option<Vec<u32>> {
    VERIFY_HALVE.lock().unwrap().as_ref().and_then(|m| m.get(&(session, part)).cloned())
}
pub fn put_verify_base(session: usize, part: usize, positions: Vec<[f32; 3]>) {
    VERIFY_BASE.lock().unwrap().get_or_insert_with(HashMap::new).insert((session, part), positions);
}
/// The positions this pose's verify moves were measured from (None: nothing was worked out, as above).
pub fn verify_base(session: usize, part: usize) -> Option<Vec<[f32; 3]>> {
    VERIFY_BASE.lock().unwrap().as_ref().and_then(|m| m.get(&(session, part)).cloned())
}
pub fn set_mode(mode: i32) { ON.store(mode >= 1, Ordering::Relaxed);GPU.store(mode >= 2, Ordering::Relaxed); }
pub fn on_gpu() -> bool { on() && GPU.load(Ordering::Relaxed) }
pub fn on() -> bool { ON.load(Ordering::Relaxed) }

/// The parts one of them (0 cover, 1 jiggle, 2 squeeze: her pressed skin's garments) would put on the CPU route now.
pub fn note(session: usize, kind: usize, parts: &[usize]) {
    let mut w = WANTED.lock().unwrap();
    let e = w.get_or_insert_with(HashMap::new).entry(session).or_default();
    if e[kind] != parts { e[kind] = parts.to_vec(); }
}
pub fn wants(session: usize, part: usize) -> bool {
    on() && WANTED.lock().unwrap().as_ref().and_then(|w| w.get(&session)).is_some_and(|e| e[0].contains(&part) || e[1].contains(&part) || e[2].contains(&part))
}
pub fn put(session: usize, part: usize, moves: Vec<(u32, [f32; 3])>) {
    MOVES.lock().unwrap().get_or_insert_with(HashMap::new).insert((session, part), moves);
    put_cpu(session, part);
}
/// This pose's moves of a part (empty: none, or not wanted).
pub fn moves(session: usize, part: usize) -> Vec<(u32, [f32; 3])> {
    if !wants(session, part) { return Vec::new(); }
    MOVES.lock().unwrap().as_ref().and_then(|m| m.get(&(session, part)).cloned()).unwrap_or_default()
}
pub fn forget(session: usize) {
    if let Some(f) = FIELD.lock().unwrap().as_mut() { f.remove(&session); }
    if let Some(j) = JOBS.lock().unwrap().as_mut() { j.retain(|(s, _), _| *s != session); }
    if let Some(w) = WANTED.lock().unwrap().as_mut() { w.remove(&session); }
    if let Some(m) = MOVES.lock().unwrap().as_mut() { m.retain(|(s, _), _| *s != session); }
    if let Some(m) = VERIFY_MOVES.lock().unwrap().as_mut() { m.retain(|(s, _), _| *s != session); }
    if let Some(m) = VERIFY_BASE.lock().unwrap().as_mut() { m.retain(|(s, _), _| *s != session); }
    if let Some(m) = VERIFY_HALVE.lock().unwrap().as_mut() { m.retain(|(s, _), _| *s != session); }
    if let Some(m) = VERIFY_LIFT.lock().unwrap().as_mut() { m.retain(|(s, _), _| *s != session); }
}
/// The moves from `before` to `after` (every vertex that moved at all: the GPU adds exactly these).
pub fn diff(before: &[[f32; 3]], after: &[[f32; 3]]) -> Vec<(u32, [f32; 3])> {
    before.iter().zip(after).enumerate().filter_map(|(j, (a, b))| {
        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        (d[0] != 0. || d[1] != 0. || d[2] != 0.).then_some((j as u32, d))
    }).collect()
}

// ---- ok.ClothGpu 2
/// Per session: this frame's field (outer header 16 words: [0] the cover field's start or ~0, [1] jiggle slots, [2] their
/// start (xyz, 0 each), [4..13) the cover constants; then the cover field, then the jiggle moves).
static FIELD: Mutex<Option<HashMap<usize, std::sync::Arc<Vec<u32>>>>> = Mutex::new(None);
/// Per (session, part): done on the GPU this frame (its data's revision: 1 + which maps it has).
static JOBS: Mutex<Option<HashMap<(usize, usize), u32>>> = Mutex::new(None);

/// The serial of the field each garment's verify capture was taken against (header word [3]). The GPU reads a field
/// blob and the CPU route works the same frame out again: if the two are ever a frame apart, that has to be **read**
/// off the two serials, not inferred from the readings looking odd (2026-12-16).
static FIELD_SERIAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The serial of the field this session built last, for the verify capture to carry.
static FIELD_NOW: Mutex<Option<HashMap<usize, u32>>> = Mutex::new(None);
pub fn field_serial(session: usize) -> u32 { FIELD_NOW.lock().unwrap().as_ref().and_then(|m| m.get(&session).copied()).unwrap_or(0) }

pub fn build_field(session: usize, cover: Option<&crate::belly_bulge::CoverField>) {
    let mut out = vec![0u32; 16];
    for (i, c) in crate::belly_bulge::GPU_CONSTS.iter().enumerate() { out[4 + i] = c.to_bits(); }
    let serial = FIELD_SERIAL.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
    out[3] = serial;
    FIELD_NOW.lock().unwrap().get_or_insert_with(HashMap::new).insert(session, serial);
    match cover { Some(c) => { out[0] = out.len() as u32;c.gpu_field(&mut out); } None => out[0] = u32::MAX }
    if let Some(m) = crate::thigh_jiggle::gpu_moves(session) {
        out[1] = m.len() as u32;out[2] = out.len() as u32;
        for v in m { out.extend([v[0].to_bits(), v[1].to_bits(), v[2].to_bits(), 0]); }
    }
    FIELD.lock().unwrap().get_or_insert_with(HashMap::new).insert(session, std::sync::Arc::new(out));
}
pub fn field(session: usize) -> Option<std::sync::Arc<Vec<u32>>> { FIELD.lock().unwrap().as_ref()?.get(&session).cloned() }

/// Whether a garment can be done on the GPU this frame: the maps the field needs are found (else the CPU route this once,
/// which finds them). Some(revision) when it can.
pub fn gpu_ready(session: usize, index: usize, part: &crate::session::SessionPart, follows_any: bool) -> Option<u32> {
    // Over her pressed skin (squeeze): the GPU's push and jiggle know nothing of the press, the CPU route does it.
    if crate::squeeze::follows(session, index, part) { return None; }
    let cover_map = crate::belly_bulge::gpu_has_follow_map(part);
    // Asked every frame: only whether the jiggle map is there (writing it out cost ~1 ms a frame over her garments).
    let jiggle_map = crate::thigh_jiggle::gpu_has_map(session, index, part.rest_positions.len());
    if follows_any && !cover_map { return None; }
    if crate::thigh_jiggle::gpu_any(session) && !jiggle_map { return None; }
    Some(1 + cover_map as u32 + 2 * jiggle_map as u32)
}
pub fn put_gpu(session: usize, part: usize, revision: u32) {
    JOBS.lock().unwrap().get_or_insert_with(HashMap::new).insert((session, part), revision);
    if let Some(m) = MOVES.lock().unwrap().as_mut() { m.remove(&(session, part)); }
}
pub fn put_cpu(session: usize, part: usize) { if let Some(j) = JOBS.lock().unwrap().as_mut() { j.remove(&(session, part)); } }
/// -1 not wanted, 0 its moves (`moves`), >0 done on the GPU (the revision of its data: `garment`).
pub fn job(session: usize, part: usize) -> i32 {
    if !wants(session, part) { return -1; }
    JOBS.lock().unwrap().as_ref().and_then(|j| j.get(&(session, part)).copied()).map_or(0, |r| r as i32)
}
/// A garment's still data (cover.rs gpu_garment, then the jiggle map: header words 8, 9).
pub fn garment(session: usize, index: usize, part: &crate::session::SessionPart) -> Vec<u32> {
    let mut out = Vec::new();
    if !crate::belly_bulge::gpu_garment(part, &mut out) { return out; }
    let at = out.len() as u32;
    if crate::thigh_jiggle::gpu_map(session, index, part.rest_positions.len(), &mut out) { out[8] = 1;out[9] = at; }
    out
}