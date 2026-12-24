//! Her clothes go along with her skin where it is pressed (Docs/SOFT_BODY_SQUEEZE_PLAN.md 12.5).
//!
//! `squeeze::solve` calls it after her skin's lag (so her clothes lag with her skin), and hands the result out through
//! `ok_squeeze_cloth`.
//!
//! A garment on her body skeleton, where it lies within `FOLLOW_M` of the pressed region's skin, takes the moves of the
//! skin under it: all of them where it lies on her (`HUG_M`), less the further off it hangs. In or out alike; a garment
//! is not pushed off her as `belly_bulge::cover` does, it stays where it was against the skin. The map from its vertices
//! to her skin is made once a garment, from the pose they are in then (no card's map is kept anywhere).

type V3 = [f32; 3];
type Mat4 = [[f32; 4]; 4];

/// A garment's vertex follows skin this near, fully when this near.
pub(crate) const FOLLOW_M: f32 = 0.04;
pub(crate) const HUG_M: f32 = 0.015;
/// As `squeeze::LEAST_MOVE_M`: a morph whose every move is under Unreal's tolerance has no batch.
const LEAST_MOVE_M: f32 = 50e-6;
/// The skin vertices a garment's vertex goes by.
const NEAR: usize = 4;

fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
fn scale(a: V3, s: f32) -> V3 { [a[0] * s, a[1] * s, a[2] * s] }
fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
/// For `follow`'s `own`: a move in her skeleton's space by a garment vertex's inverse skin.
pub(crate) fn vector(m: &Mat4, p: V3) -> V3 { std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2]) }
fn smooth(e0: f32, e1: f32, x: f32) -> f32 { let t = ((x - e0) / (e1 - e0)).clamp(0., 1.); t * t * (3. - 2. * t) }

/// One vertex of a garment over her pressed skin: the skin vertices it goes by (body vertex index, share; shares sum to
/// how much it follows, 1 lying on her, 0 at `FOLLOW_M`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tie { pub vert: u32, pub by: [(u32, f32); NEAR] }

/// The garment's vertices within `FOLLOW_M` of the skin: `skin` her region's vertices as they stand (body vertex index,
/// place), `cloth` the garment's as they stand.
pub(crate) fn tie(skin: &[(u32, V3)], cloth: &[V3]) -> Vec<Tie> {
    if skin.is_empty() { return Vec::new(); }
    let cell = |p: V3| -> (i32, i32, i32) { ((p[0] / FOLLOW_M).floor() as i32, (p[1] / FOLLOW_M).floor() as i32, (p[2] / FOLLOW_M).floor() as i32) };
    let mut grid: std::collections::HashMap<(i32, i32, i32), Vec<u32>> = std::collections::HashMap::new();
    for (i, (_, p)) in skin.iter().enumerate() { if p.iter().all(|v| v.is_finite()) { grid.entry(cell(*p)).or_default().push(i as u32); } }
    let mut out = Vec::new();
    for (j, p) in cloth.iter().enumerate() {
        if !p.iter().all(|v| v.is_finite()) { continue; }
        let c = cell(*p);
        // The nearest few, nearest first.
        let mut best: [(f32, u32); NEAR] = [(f32::MAX, u32::MAX); NEAR];
        for x in -1..=1 { for y in -1..=1 { for z in -1..=1 {
            let Some(list) = grid.get(&(c.0 + x, c.1 + y, c.2 + z)) else { continue; };
            for &i in list {
                let d = sub(skin[i as usize].1, *p);
                let far = dot(d, d);
                if far > FOLLOW_M * FOLLOW_M || far >= best[NEAR - 1].0 { continue; }
                let mut at = NEAR - 1;
                while at > 0 && best[at - 1].0 > far { best[at] = best[at - 1]; at -= 1; }
                best[at] = (far, i);
            }
        } } }
        if best[0].1 == u32::MAX { continue; }
        let follows = 1. - smooth(HUG_M, FOLLOW_M, best[0].0.sqrt());
        if follows <= 0. { continue; }
        // Nearer skin counts for more; one right under it for nearly all.
        let weight = |far: f32| 1. / (far + 1e-6);
        let sum: f32 = best.iter().filter(|b| b.1 != u32::MAX).map(|b| weight(b.0)).sum();
        let by = best.map(|(far, i)| if i == u32::MAX { (u32::MAX, 0.) } else { (skin[i as usize].0, follows * weight(far) / sum) });
        out.push(Tie { vert: j as u32, by });
    }
    out
}

/// The garment's moves for her skin's: `skin_moves` by body vertex index (sorted, as the squeeze hands them out), each
/// already in her skeleton's space (`world_of` the body vertex's skin applied); `own` turns a move in her skeleton's
/// space into the garment mesh's own, for the garment vertex given (its posed skin's inverse).
///
/// And never further in than the skin nearest under it: a blend of the skin round it goes in deeper than that skin does
/// where the press falls off steeply (the plate's edge, the bulge round it), which put her skin through her cloth by up
/// to 2 mm (C087, C091; 2026-12-24). So what the nearest skin vertex moves along `out` (her region's outward axis) more
/// than the blend does, the cloth moves too. `out` zero: the blend alone.
pub(crate) fn follow(ties: &[Tie], skin_moves: &[(u32, V3)], out: V3, own: impl Fn(u32, V3) -> V3) -> Vec<(u32, V3)> {
    let of = |j: u32| skin_moves.binary_search_by_key(&j, |m| m.0).ok().map(|at| skin_moves[at].1);
    let mut moves = Vec::new();
    for t in ties {
        let mut d = [0f32; 3];
        for &(j, share) in &t.by { if share > 0. { if let Some(m) = of(j) { d = add(d, scale(m, share)); } } }
        // (Nearest skin that did not move at all counts as much: the cloth over it stays out with it.)
        if t.by[0].0 != u32::MAX { let over = dot(sub(of(t.by[0].0).unwrap_or([0.; 3]), d), out); if over > 0. { d = add(d, scale(out, over)); } }
        if dot(d, d) < LEAST_MOVE_M * LEAST_MOVE_M { continue; }
        moves.push((t.vert, own(t.vert, d)));
    }
    moves
}

/// A skinned vertex's matrix: its bones' by its weights.
pub(crate) fn blended(skins: &[Mat4], bones: &[u16; 4], weights: &[f32; 4]) -> Mat4 {
    let mut m = [[0f32; 4]; 4];
    for (b, w) in bones.iter().zip(weights) {
        let Some(s) = skins.get(*b as usize).filter(|_| *w > 0.) else { continue; };
        for a in 0..4 { for c in 0..4 { m[a][c] += s[a][c] * w; } }
    }
    m
}

/// How many of her skin's vertices stand outside the garment where it lies on her: each tied garment vertex that hugs her
/// (follows fully) is taken as the cloth over the skin it goes by most; the skin is out when it is further along `out`
/// (her region's outward axis) than that cloth. Counted before and after a press, it may not grow.
pub(crate) fn poking(ties: &[Tie], cloth: &[V3], skin: &dyn Fn(u32) -> Option<V3>, out: V3) -> u32 {
    let mut seen = std::collections::HashSet::new();
    for t in ties {
        let (j, share) = t.by[0];
        if j == u32::MAX || share <= 0. { continue; }
        let (Some(c), Some(s)) = (cloth.get(t.vert as usize), skin(j)) else { continue; };
        if dot(sub(s, *c), out) > 1e-4 { seen.insert(j); }
    }
    seen.len() as u32
}

/// How much of her skin a press has put through her cloth: the skin vertices that now stand out past the cloth tied to
/// them (along `out`) by `GROWN_M` more than they did unpressed, and the most any does. `cloth` the garment's vertices
/// as moved, `along` those moves (by vertex, as `follow` gives them), `skin` her skin unpressed and `moved` its move.
/// Unlike `poking`'s plain count -- which is in the hundreds on a dressed card with nothing pressed, the garment's
/// vertices do not lie exactly over the skin vertices they are tied to -- this is what the press itself did.
pub(crate) const GROWN_M: f32 = 0.0005;
pub(crate) fn grown(ties: &[Tie], cloth: &[V3], along: &[(u32, V3)], skin: &dyn Fn(u32) -> Option<V3>, moved: &dyn Fn(u32) -> V3, out: V3) -> (u32, f32) {
    let mut seen = std::collections::HashSet::new();
    let mut most = 0f32;
    for t in ties {
        let (j, share) = t.by[0];
        if j == u32::MAX || share <= 0. { continue; }
        let (Some(now), Some(s)) = (cloth.get(t.vert as usize), skin(j)) else { continue; };
        let d = along.binary_search_by_key(&t.vert, |m| m.0).ok().map_or([0.; 3], |at| along[at].1);
        let before = dot(sub(s, sub(*now, d)), out);
        let after = dot(sub(add(s, moved(j)), *now), out);
        if after > 1e-4 && after - before > GROWN_M { seen.insert(j); most = most.max(after - before); }
    }
    (seen.len() as u32, most)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat patch of skin, 1 cm apart, 9 x 9 at z = 0 (body vertices 100..181), and cloth over it at `gap`.
    fn patch() -> Vec<(u32, V3)> { (0..81).map(|i| (100 + i as u32, [0.01 * (i % 9) as f32, 0.01 * (i / 9) as f32, 0.])).collect() }
    fn cloth(gap: f32) -> Vec<V3> { (0..16).map(|i| [0.005 + 0.02 * (i % 4) as f32, 0.005 + 0.02 * (i / 4) as f32, gap]).collect() }

    #[test]
    fn cloth_on_her_skin_is_tied_to_the_skin_under_it() {
        let ties = tie(&patch(), &cloth(0.002));
        assert_eq!(ties.len(), 16);
        for t in &ties {
            let all: f32 = t.by.iter().map(|b| b.1).sum();
            assert!((all - 1.).abs() < 1e-4, "lying on her it follows fully: {all}");
            assert!(t.by.iter().all(|b| (100..181).contains(&b.0)));
        }
        // Hanging off her it follows less, and past FOLLOW_M not at all.
        let off = tie(&patch(), &cloth(0.028));
        let some: f32 = off[5].by.iter().map(|b| b.1).sum();
        assert!(some > 0.05 && some < 0.95, "{some}");
        assert!(tie(&patch(), &cloth(0.05)).is_empty());
        assert!(tie(&[], &cloth(0.002)).is_empty());
    }

    #[test]
    fn it_takes_the_moves_of_the_skin_under_it_in_or_out() {
        let ties = tie(&patch(), &cloth(0.002));
        // All her skin 1 cm in: the cloth goes 1 cm in with it.
        let dent: Vec<(u32, V3)> = (100..181).map(|j| (j, [0., 0., -0.01])).collect();
        let moved = follow(&ties, &dent, [0.; 3], |_, d| d);
        assert_eq!(moved.len(), 16);
        assert!(moved.iter().all(|(_, d)| (d[2] + 0.01).abs() < 1e-5 && d[0].abs() < 1e-6));
        // And out as well (a bulge), which belly_bulge::cover's push would also do; in is what it could not.
        let bulge: Vec<(u32, V3)> = (100..181).map(|j| (j, [0., 0., 0.004])).collect();
        assert!(follow(&ties, &bulge, [0.; 3], |_, d| d).iter().all(|(_, d)| (d[2] - 0.004).abs() < 1e-5));
        // Only one corner of her skin moves: only the cloth over it does.
        let corner: Vec<(u32, V3)> = vec![(100, [0., 0., -0.01]), (101, [0., 0., -0.01]), (109, [0., 0., -0.01]), (110, [0., 0., -0.01])];
        let part = follow(&ties, &corner, [0.; 3], |_, d| d);
        assert!(!part.is_empty() && part.len() < 16 && part.iter().any(|(v, _)| *v == 0), "{part:?}");
        // Nothing of her skin moves: nothing is handed out. Nor for moves under the least a morph takes.
        assert!(follow(&ties, &[], [0.; 3], |_, d| d).is_empty());
        let tiny: Vec<(u32, V3)> = (100..181).map(|j| (j, [0., 0., 1e-5])).collect();
        assert!(follow(&ties, &tiny, [0.; 3], |_, d| d).is_empty());
        // The garment's own space: what `own` makes of it.
        let turned = follow(&ties, &dent, [0.; 3], |_, d| [d[2], d[0], d[1]]);
        assert!(turned.iter().all(|(_, d)| (d[0] + 0.01).abs() < 1e-5));
    }

    #[test]
    fn skin_pushed_out_past_its_cloth_is_counted() {
        let skin = patch();
        let ties = tie(&skin, &cloth(0.002));
        let at = |moves: &[(u32, V3)]| { let (moves, skin) = (moves.to_vec(), skin.clone()); move |j: u32| skin.iter().find(|s| s.0 == j).map(|s| add(s.1, moves.iter().find(|m| m.0 == j).map_or([0.; 3], |m| m.1))) };
        let skin2 = patch();
        let rest = move |j: u32| skin2.iter().find(|s| s.0 == j).map(|s| s.1);
        assert_eq!(poking(&ties, &cloth(0.002), &rest, [0., 0., 1.]), 0);
        // Her skin 5 mm out and the cloth left where it was: it stands through it.
        let bulge: Vec<(u32, V3)> = (100..181).map(|j| (j, [0., 0., 0.005])).collect();
        assert!(poking(&ties, &cloth(0.002), &at(&bulge), [0., 0., 1.]) > 0);
        // The cloth taken along: it does not.
        let moved = follow(&ties, &bulge, [0.; 3], |_, d| d);
        let mut worn = cloth(0.002);
        for (v, d) in &moved { worn[*v as usize] = add(worn[*v as usize], *d); }
        assert_eq!(poking(&ties, &worn, &at(&bulge), [0., 0., 1.]), 0);
        // What the press itself did: nothing where the cloth went along, all of it where the cloth was left.
        let skin3 = patch();
        let rest3 = move |j: u32| skin3.iter().find(|s| s.0 == j).map(|s| s.1);
        let up = |_: u32| [0., 0., 0.005];
        assert_eq!(grown(&ties, &worn, &moved, &rest3, &up, [0., 0., 1.]).0, 0);
        let (left, most) = grown(&ties, &cloth(0.002), &[], &rest3, &up, [0., 0., 1.]);
        assert!(left > 0 && (most - 0.005).abs() < 1e-5, "{left} {most}");
        // Where the press falls off steeply: one row of her skin 1 cm in, the next not at all. The blend takes the cloth
        // over the row that stayed some of the way in, through that skin; kept over its nearest skin, it does not.
        // (Cloth a little to one side, so each of its vertices has one nearest column of her skin: 0, 2, 4, 6.)
        let aside: Vec<V3> = (0..16).map(|i| [0.004 + 0.02 * (i % 4) as f32, 0.005 + 0.02 * (i / 4) as f32, 0.002]).collect();
        let ties2 = tie(&patch(), &aside);
        let step: Vec<(u32, V3)> = (100..181).filter(|j| (j - 100) % 9 >= 3).map(|j| (j, [0., 0., -0.01])).collect();
        let stepped = |j: u32| step.iter().find(|m| m.0 == j).map_or([0.; 3], |m| m.1);
        let wear = |along: &[(u32, V3)]| { let mut c = aside.clone(); for (v, d) in along { c[*v as usize] = add(c[*v as usize], *d); } c };
        let blend = follow(&ties2, &step, [0.; 3], |_, d| d);
        assert!(grown(&ties2, &wear(&blend), &blend, &rest3, &stepped, [0., 0., 1.]).0 > 0, "the case does not show what it is for");
        let kept = follow(&ties2, &step, [0., 0., 1.], |_, d| d);
        assert_eq!(grown(&ties2, &wear(&kept), &kept, &rest3, &stepped, [0., 0., 1.]).0, 0);
        // (And it still goes in where her skin does.)
        assert!(kept.iter().any(|(_, d)| d[2] < -0.009));
        // Skin that stood out past its cloth before, and no further now, is not the press's doing.
        assert_eq!(grown(&ties, &cloth(-0.002), &[], &rest3, &|_| [0.; 3], [0., 0., 1.]).0, 0);
    }

    #[test]
    fn a_vertexs_matrix_is_its_bones_by_their_weights() {
        let id = [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 1.]];
        let mut moved = id; moved[0][3] = 2.;
        let m = blended(&[id, moved], &[0, 1, 0, 0], &[0.25, 0.75, 0., 0.]);
        assert!((m[0][3] - 1.5).abs() < 1e-6 && (m[0][0] - 1.).abs() < 1e-6);
    }
}
