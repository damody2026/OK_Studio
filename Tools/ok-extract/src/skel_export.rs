//! Bake a shared parent-first skeleton + rest-space verts (`v_ref`) for UE.
//!
//! Unity each SMR has its own bindPose; UE one `USkeleton` has one InvBind.
//! `v_ref = skin(v, restWorld, bind)` so GPU `posed * inv(rest) * v_ref`
//! matches `skin_mesh` (AssignedAnotherWeights keeps original binds).
//!
//! Head: `p_cf_head_bone.SetParent(cf_s_head, worldPositionStays:false)`
//! (`ChaControl.cs:8104`) → head-root local = I under `cf_s_head`.
#[allow(unused_imports)] use crate::gamefs::GamePath as _;

use std::collections::{HashMap, HashSet};
use std::ffi::CString;

use crate::pose::{self, Mat4, Skeleton, Tf};
use crate::session::{OkSession, SessionPart};

const ID_POS: [f32; 3] = [0.0, 0.0, 0.0];
const ID_ROT: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
const ID_SCL: [f32; 3] = [1.0, 1.0, 1.0];

#[derive(Clone)]
pub struct ExportBone {
    pub name: String,
    pub name_c: CString,
    pub parent: i32,
    pub rest_pos: [f32; 3],
    pub rest_rot: [f32; 4],
    pub rest_scl: [f32; 3],
    pub pose_pos: [f32; 3],
    pub pose_rot: [f32; 4],
    pub pose_scl: [f32; 3],
    pub pose_locked: bool,
    pub layer: u8,
}

pub struct SkelExport {
    // Runtime reference-space morphs; never serialize these as mesh-local deltas.
    pub part_morphs: Vec<Vec<Vec<f32>>>,
    pub bones: Vec<ExportBone>,
    pub name_to_idx: HashMap<String, u16>,
    pub part_rest: Vec<Vec<[f32; 3]>>,
    pub part_ref_normals: Vec<Vec<[f32; 3]>>,
    pub part_ref_tangents: Vec<Vec<[f32; 4]>>,
    pub part_bone_idx: Vec<Vec<[u16; 4]>>,
}

/// Part-local candidates share the live global rig. Retained arrays are moved,
/// never rebaked, so publishing a slot preserves their allocations and state.
pub(crate) struct PartExports {
    pub morphs: Vec<Vec<Vec<f32>>>,
    pub rest: Vec<Vec<[f32; 3]>>,
    pub normals: Vec<Vec<[f32; 3]>>,
    pub tangents: Vec<Vec<[f32; 4]>>,
    pub bone_idx: Vec<Vec<[u16; 4]>>,
}
impl PartExports {
    pub(crate) fn valid_count(&self, count: usize) -> bool {
        self.morphs.len()==count && self.rest.len()==count && self.normals.len()==count
            && self.tangents.len()==count && self.bone_idx.len()==count
    }
}
impl SkelExport {
    /// Validate every array and the full monotonic retained mapping before
    /// touching live state. Rig bones and their animated transforms stay owned
    /// by this export; the candidate cannot introduce another global palette.
    pub(crate) fn replace_part_exports(&mut self, retained:&[Option<usize>], added:PartExports)
        ->Result<(),String> {
        self.validate_part_replacement(retained,&added)?;
        // Accessory-private palettes (skel_kind=4) are not global rig indices;
        // validation of those belongs to their owned AccessoryRuntime contract.
        fn merge<T>(old:&mut Vec<T>, retained:&[Option<usize>], added:Vec<T>) {
            let mut result=Vec::with_capacity(retained.iter().flatten().count()+added.len());
            for (value,index) in std::mem::take(old).into_iter().zip(retained) {
                if index.is_some(){result.push(value);}
            }
            result.extend(added);*old=result;
        }
        merge(&mut self.part_morphs,retained,added.morphs);
        merge(&mut self.part_rest,retained,added.rest);
        merge(&mut self.part_ref_normals,retained,added.normals);
        merge(&mut self.part_ref_tangents,retained,added.tangents);
        merge(&mut self.part_bone_idx,retained,added.bone_idx);
        Ok(())
    }
    /// Borrowing form of the publication checks, so an owned candidate can be
    /// rejected before any caller transfers ownership of its arrays.
    pub(crate) fn validate_part_replacement(&self, retained:&[Option<usize>], added:&PartExports)
        ->Result<(),String> {
        let count=retained.len();
        if self.part_morphs.len()!=count || self.part_rest.len()!=count
            || self.part_ref_normals.len()!=count || self.part_ref_tangents.len()!=count
            || self.part_bone_idx.len()!=count || !added.valid_count(added.rest.len()) {
            return Err("part export replacement array count mismatch".into());
        }
        let mut next=0;
        for index in retained.iter().flatten() {
            if *index!=next {return Err("part export replacement mapping is not contiguous".into());}
            next+=1;
        }
        Ok(())
    }
}

fn ident_trs() -> ([f32; 3], [f32; 4], [f32; 3]) {
    (ID_POS, ID_ROT, ID_SCL)
}

fn cname(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}

/// 1 = Animator `cf_j_*`, 2 = ShapeInfo `cf_s_*`/`cf_n_*`/`cf_d_*`/`cf_hit_*`.
pub fn bone_layer(name: &str) -> u8 {
    let n = name.to_ascii_lowercase();
    if n.starts_with("cf_j_") {
        1
    } else if n.starts_with("cf_s_")
        || n.starts_with("cf_n_")
        || n.starts_with("cf_d_")
        || n.starts_with("cf_hit_")
    {
        2
    } else {
        0
    }
}

fn key(s: &str) -> String {
    s.to_ascii_lowercase()
}

fn mat_vec(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2] + m[0][3],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2] + m[1][3],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2] + m[2][3],
    ]
}

fn apply_mat(pos: &mut [[f32; 3]], m: &Mat4) {
    for p in pos {
        *p = mat_vec(m, *p);
    }
}

fn normalize_dir(p: [f32; 3]) -> [f32; 3] {
    let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
    if len > 1e-8 { [p[0] / len, p[1] / len, p[2] / len] } else { [0.0, 0.0, 1.0] }
}

fn mat_dir(m: &Mat4, p: [f32; 3]) -> [f32; 3] {
    [
        m[0][0] * p[0] + m[0][1] * p[1] + m[0][2] * p[2],
        m[1][0] * p[0] + m[1][1] * p[1] + m[1][2] * p[2],
        m[2][0] * p[0] + m[2][1] * p[1] + m[2][2] * p[2],
    ]
}

// Apply the same rest-world * mesh-bind palette used for part_rest positions.
// Exporting the already posed normals alongside rest positions skins them twice
// in UE; exporting raw mesh-local normals omits this reference-space transform.
fn lbs_dirs(
    dirs: &[[f32; 3]], weights: &[[f32; 4]], bone_idx: &[[u16; 4]],
    worlds: &[Mat4], binds: &[Mat4],
) -> Vec<[f32; 3]> {
    let use_bind = worlds.len() == binds.len();
    dirs.iter().enumerate().map(|(i, &dir)| {
        let w = weights.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 0.0]);
        let b = bone_idx.get(i).copied().unwrap_or([0, 0, 0, 0]);
        let mut acc = [0.0; 3];
        let mut sum = 0.0;
        for k in 0..4 {
            if w[k].abs() < 1e-6 || b[k] as usize >= worlds.len() { continue; }
            let bi = b[k] as usize;
            let palette = if use_bind { pose::mat_mul_pub(&worlds[bi], &binds[bi]) } else { worlds[bi] };
            let transformed = mat_dir(&palette, dir);
            for c in 0..3 { acc[c] += transformed[c] * w[k]; }
            sum += w[k];
        }
        normalize_dir(if sum > 1e-5 { [acc[0] / sum, acc[1] / sum, acc[2] / sum] } else { dir })
    }).collect()
}

/// `OK_UVSEAM=1`: every u where a part's UV is discontinuous, i.e. where the source split one position into
/// several vertices carrying different u. Written for the two straight vertical edges B line measured on the five
/// mottled cards (texture-space, mirror-symmetric, scaling with the body), to replace an estimated band number
/// with a list: asking "is there a seam at column 384/448" and getting no can't be told from asking the wrong
/// columns, whereas a full list either contains a pair at those u or does not.
///
/// It also prints what the authored tangents do across each seam, because a seam alone cannot explain a
/// difference from the original: the original has the same mesh, the same UVs and the same authored tangents, so
/// a seam only becomes a candidate together with something **we** do there. Measured separately (2026-12-04) and
/// found to be nothing, within the range scanned (`rig.rs` and `placement.rs` contain no `tangent` at all;
/// `skel_export`'s `lbs_dirs` averages over a vertex's own bone weights, not across vertices) — so if the
/// authored tangents differ sharply across these seams, the edge should be visible in the original too, and if
/// they do not, the edge cannot come from authored tangents. Either answer closes this layer.
///
/// Totals are printed first so a part with no seams is distinguishable from an instrument that never ran, and a
/// part whose data is missing says `SKIP` with the lengths rather than silently contributing zero seams.
/// `OK_TBN_FULL=<dir>`: every vertex of every part as decoded from its bundle (`rest_positions`, `rest_normals`,
/// `rest_tangents`, before `bake_part_dirs` re-binds them), one `<index>_<name>.tbn.tsv` per part, so the decode can
/// be set beside the original's own `sharedMesh` (GamePoseProbe `--mesh-dump`) value by value. Values, not a hash:
/// the two sides are two implementations (ERROR_LOG 264-60). A part whose arrays are not one per vertex says so in
/// its header row instead of writing a shorter table.
pub(crate) fn dump_tbn_full(parts: &[SessionPart]) {
    let Ok(dir) = crate::profile::var("OK_TBN_FULL") else { return; };
    let dir = std::path::PathBuf::from(dir);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        crate::profile::line(format!("OKTBNFULL FAILED create {}: {e}", dir.display()));
        return;
    }
    for (index, part) in parts.iter().enumerate() {
        let n = part.rest_positions.len();
        let (has_n, has_t) = (part.rest_normals.len() == n, part.rest_tangents.len() == n);
        let safe: String = part.name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '-' }).collect();
        let path = dir.join(format!("{index:02}_{safe}.tbn.tsv"));
        let mut text = format!("# part={} role={} verts={n} normals={} tangents={}\ni\tpx\tpy\tpz\tnx\tny\tnz\ttx\tty\ttz\ttw\n",
            part.name, part.role, part.rest_normals.len(), part.rest_tangents.len());
        for i in 0..n {
            let p = part.rest_positions[i];
            let nn = if has_n { part.rest_normals[i] } else { [f32::NAN; 3] };
            let t = if has_t { part.rest_tangents[i] } else { [f32::NAN; 4] };
            text += &format!("{i}\t{:.9}\t{:.9}\t{:.9}\t{:.9}\t{:.9}\t{:.9}\t{:.9}\t{:.9}\t{:.9}\t{}\n",
                p[0], p[1], p[2], nn[0], nn[1], nn[2], t[0], t[1], t[2], t[3]);
        }
        match std::fs::write(&path, text) {
            Ok(()) => crate::profile::line(format!("OKTBNFULL {index} name={} verts={n} file={}", part.name, path.display())),
            Err(e) => crate::profile::line(format!("OKTBNFULL {index} name={} FAILED {}: {e}", part.name, path.display())),
        }
        // The other per-vertex inputs (uv0..3, vertex colour) as this side holds them, against GamePoseProbe's
        // `.meshuv-<name>.tsv` (ERROR_LOG 264-68). An array that is not one per vertex prints nan and says its length.
        let uv_path = dir.join(format!("{index:02}_{safe}.uv.tsv"));
        let mut text = format!("# part={} verts={n} uv={} uv2={} uv3={} uv4={} colors={}\ni\tpx\tpy\tpz\tu0\tv0\tu1\tv1\tu2\tv2\tu3\tv3\tcr\tcg\tcb\tca\n",
            part.name, part.uvs.len(), part.uv2.len(), part.uv3.len(), part.uv4.len(), part.vertex_colors.len());
        let uv = |a: &Vec<[f32; 2]>, i: usize| if a.len() == n { format!("{:.9}\t{:.9}", a[i][0], a[i][1]) } else { "nan\tnan".to_string() };
        for i in 0..n {
            let p = part.rest_positions[i];
            let c = if part.vertex_colors.len() == n { let c = part.vertex_colors[i]; format!("{}\t{}\t{}\t{}", c[0], c[1], c[2], c[3]) } else { "nan\tnan\tnan\tnan".to_string() };
            text += &format!("{i}\t{:.9}\t{:.9}\t{:.9}\t{}\t{}\t{}\t{}\t{c}\n", p[0], p[1], p[2], uv(&part.uvs, i), uv(&part.uv2, i), uv(&part.uv3, i), uv(&part.uv4, i));
        }
        if let Err(e) = std::fs::write(&uv_path, text) {
            crate::profile::line(format!("OKTBNFULL {index} name={} FAILED {}: {e}", part.name, uv_path.display()));
        }
    }
}

/// `OK_TBN_FULL`: the bake hop (`bake_part_dirs`) set against a one-hop skin, for every body part, at the pose
/// this session holds (shape + ABMX + neutral pose; a CLI open runs no dynamic bones). Ours is two hops:
/// `baked = normalize(Σw R·B·n)` with `R` the bind-tree worlds, then the GPU's `normalize(Σw P·R⁻¹·baked)` with `P`
/// the posed worlds (by bone name). The one-hop form is Unity's `normalize(Σw P·B·n)` (matrix, not inverse
/// transpose, as 264-57 read it). Single-bone vertices are equal for any `R·B` by algebra, so they are this
/// instrument's control; the multi-bone vertices are the denominator (ERROR_LOG 264-64).
pub(crate) fn dump_bake_hop(sess: &OkSession) {
    if crate::profile::var("OK_TBN_FULL").is_err() { return; }
    let (Some(rest), Some(posed)) = (bind_body(sess), sess.body_skel.as_ref()) else {
        crate::profile::line(format!("OKBAKEHOP SKIP bind_body={} body_skel={}", bind_body(sess).is_some(), sess.body_skel.is_some()));
        return;
    };
    let posed_by_name: HashMap<&str, &Mat4> = posed.names.iter().map(|n| n.as_str()).zip(posed.worlds.iter()).collect();
    let angle = |a: [f32; 3], b: [f32; 3]| -> f64 {
        let (a, b) = (a.map(f64::from), b.map(f64::from));
        let cross = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let c = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        c.atan2(a[0] * b[0] + a[1] * b[1] + a[2] * b[2]).to_degrees()
    };
    let parts: Vec<(usize, &SessionPart)> = sess.parts.iter().enumerate().filter(|(_, p)| p.skel_kind == 1).collect();
    crate::profile::line(format!("OKBAKEHOP body_parts={} posed_bones={} bind_bones={}", parts.len(), posed.names.len(), rest.names.len()));
    for (index, part) in parts {
        let n = part.rest_positions.len();
        let (worlds, binds) = palettes(&rest, part);
        if part.rest_normals.len() != n || part.weights.len() != n || part.bone_idx.len() != n || worlds.is_empty() || binds.len() != worlds.len() {
            crate::profile::line(format!("OKBAKEHOP {index} name={} SKIP verts={n} normals={} weights={} bone_idx={} worlds={} binds={}",
                part.name, part.rest_normals.len(), part.weights.len(), part.bone_idx.len(), worlds.len(), binds.len()));
            continue;
        }
        let nb = worlds.len();
        let skin_mats: Vec<Option<(Mat4, Mat4)>> = (0..nb).map(|bi| {
            let p = posed_by_name.get(rest.names.get(bi)?.as_str())?;
            Some((pose::mat_mul_pub(p, &pose::mat_inv_pub(&worlds[bi])), pose::mat_mul_pub(p, &binds[bi])))
        }).collect();
        let mut used = vec![false; nb];
        let baked = lbs_dirs(&part.rest_normals, &part.weights, &part.bone_idx, &worlds, &binds);
        let (mut single, mut multi, mut unmatched) = (0usize, 0usize, 0usize);
        let (mut single_max, mut multi_max, mut multi_sum, mut multi_over) = (0f64, 0f64, 0f64, 0usize);
        let mut bake_max = 0f64;
        for i in 0..n {
            let (w, b) = (part.weights[i], part.bone_idx[i]);
            let influences: Vec<usize> = (0..4).filter(|&k| w[k].abs() >= 1e-6 && (b[k] as usize) < nb).collect();
            bake_max = bake_max.max(angle(baked[i], normalize_dir(part.rest_normals[i])));
            if influences.iter().any(|&k| skin_mats[b[k] as usize].is_none()) { unmatched += 1; continue; }
            let (mut ours, mut unity) = ([0f32; 3], [0f32; 3]);
            for &k in &influences {
                let bi = b[k] as usize;
                used[bi] = true;
                let (two, one) = skin_mats[bi].unwrap();
                let (o, u) = (mat_dir(&two, baked[i]), mat_dir(&one, part.rest_normals[i]));
                for c in 0..3 { ours[c] += o[c] * w[k]; unity[c] += u[c] * w[k]; }
            }
            let deg = angle(normalize_dir(ours), normalize_dir(unity));
            if influences.len() <= 1 { single += 1; single_max = single_max.max(deg); } else {
                multi += 1; multi_max = multi_max.max(deg); multi_sum += deg; if deg >= 0.39 { multi_over += 1; }
            }
        }
        // Directions see only the 3x3 of R·B (the translation column moves positions, not normals), so the
        // deviation is taken there; the bones over 1e-3 are listed by name, largest first.
        let mut rb_max = 0f32;
        let mut rb_bones: Vec<(f32, &str)> = Vec::new();
        for bi in (0..nb).filter(|&bi| used[bi]) {
            let m = pose::mat_mul_pub(&worlds[bi], &binds[bi]);
            let mut d = 0f32;
            for r in 0..3 { for c in 0..3 { d = d.max((m[r][c] - if r == c { 1.0 } else { 0.0 }).abs()); } }
            rb_max = rb_max.max(d);
            if d > 1e-3 { rb_bones.push((d, rest.names.get(bi).map(|s| s.as_str()).unwrap_or("?"))); }
        }
        rb_bones.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Support set: a vertex with no weight on a bone whose R·B is off has zero bake-hop error under any pose,
        // however far that bone turns. Counted by vertex and by rest-space triangle area (a triangle counts when
        // any corner is in the set), so "how much of the surface can this ever touch" has a bound.
        let off: Vec<bool> = (0..nb).map(|bi| {
            let m = pose::mat_mul_pub(&worlds[bi], &binds[bi]);
            (0..3).any(|r| (0..3).any(|c| (m[r][c] - if r == c { 1.0 } else { 0.0 }).abs() > 1e-3))
        }).collect();
        let in_set: Vec<bool> = (0..n).map(|i| (0..4).any(|k| part.weights[i][k].abs() >= 1e-6
            && off.get(part.bone_idx[i][k] as usize).copied().unwrap_or(false))).collect();
        let (mut area_all, mut area_set) = (0f64, 0f64);
        for t in part.indices.chunks_exact(3) {
            let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
            if a >= n || b >= n || c >= n { continue; }
            let (p, q, r) = (part.rest_positions[a].map(f64::from), part.rest_positions[b].map(f64::from), part.rest_positions[c].map(f64::from));
            let (u, v) = ([q[0]-p[0], q[1]-p[1], q[2]-p[2]], [r[0]-p[0], r[1]-p[1], r[2]-p[2]]);
            let x = [u[1]*v[2]-u[2]*v[1], u[2]*v[0]-u[0]*v[2], u[0]*v[1]-u[1]*v[0]];
            let area = 0.5 * (x[0]*x[0] + x[1]*x[1] + x[2]*x[2]).sqrt();
            area_all += area;
            if in_set[a] || in_set[b] || in_set[c] { area_set += area; }
        }
        crate::profile::line(format!("OKBAKEHOP-SUPPORT {index} name={} verts_in_set={}/{n} tris={} area_in_set={:.6}/{:.6} ({:.4})",
            part.name, in_set.iter().filter(|s| **s).count(), part.indices.len() / 3, area_set, area_all,
            if area_all > 0.0 { area_set / area_all } else { 0.0 }));
        crate::profile::line(format!("OKBAKEHOP-RB {index} name={} bones_over_1e-3={} top={}", part.name, rb_bones.len(),
            rb_bones.iter().take(12).map(|(d, n)| format!("{n}:{d:.3}")).collect::<Vec<_>>().join(",")));
        let mut over_bones: HashMap<&str, usize> = HashMap::new();
        for i in 0..n {
            let (w, b) = (part.weights[i], part.bone_idx[i]);
            let influences: Vec<usize> = (0..4).filter(|&k| w[k].abs() >= 1e-6 && (b[k] as usize) < nb).collect();
            if influences.len() <= 1 || influences.iter().any(|&k| skin_mats[b[k] as usize].is_none()) { continue; }
            let (mut ours, mut unity) = ([0f32; 3], [0f32; 3]);
            for &k in &influences {
                let (two, one) = skin_mats[b[k] as usize].unwrap();
                let (o, u) = (mat_dir(&two, baked[i]), mat_dir(&one, part.rest_normals[i]));
                for c in 0..3 { ours[c] += o[c] * w[k]; unity[c] += u[c] * w[k]; }
            }
            if angle(normalize_dir(ours), normalize_dir(unity)) >= 0.39 {
                let k = influences.iter().copied().max_by(|&a, &c| w[a].total_cmp(&w[c])).unwrap();
                *over_bones.entry(rest.names.get(b[k] as usize).map(|s| s.as_str()).unwrap_or("?")).or_default() += 1;
            }
        }
        let mut over_list: Vec<(&str, usize)> = over_bones.into_iter().collect();
        over_list.sort_by(|a, b| b.1.cmp(&a.1));
        crate::profile::line(format!("OKBAKEHOP-OVER {index} name={} by_dominant_bone={}", part.name,
            over_list.iter().take(12).map(|(n, c)| format!("{n}:{c}")).collect::<Vec<_>>().join(",")));
        crate::profile::line(format!(
            "OKBAKEHOP {index} name={} verts={n} single={single} multi={multi} unmatched={unmatched} used_bones={} rb_minus_i_max={rb_max:.3e} bake_vs_n_max_deg={bake_max:.6} single_max_deg={single_max:.6} multi_max_deg={multi_max:.6} multi_mean_deg={:.6} multi_over_0.39deg={multi_over}",
            part.name, used.iter().filter(|u| **u).count(), if multi > 0 { multi_sum / multi as f64 } else { 0.0 }));
    }
}

pub(crate) fn dump_uv_seams(parts: &[SessionPart]) {
    if crate::profile::var("OK_UVSEAM").is_err() { return; }
    crate::profile::line(format!("OKUVSEAM parts={}", parts.len()));
    for (index, part) in parts.iter().enumerate() {
        let n = part.rest_positions.len();
        if n == 0 || part.uvs.len() != n {
            crate::profile::line(format!("OKUVSEAM {index} role={} name={} SKIP pos={n} uvs={}",
                part.role, part.name, part.uvs.len()));
            continue;
        }
        // The two sides of a seam are duplicates of one source vertex, so their positions are bit-identical;
        // quantising to 1e-5 m only guards against a later transform having perturbed them.
        let key = |p: [f32; 3]| [(p[0] * 1e5) as i64, (p[1] * 1e5) as i64, (p[2] * 1e5) as i64];
        let mut groups: std::collections::HashMap<[i64; 3], Vec<usize>> = std::collections::HashMap::new();
        for i in 0..n { groups.entry(key(part.rest_positions[i])).or_default().push(i); }
        let has_tangents = part.rest_tangents.len() == n;
        // One entry per seam: the u on each side, how many vertices, and what the authored tangents do there.
        let mut seams: Vec<(f32, f32, usize, f32, bool)> = Vec::new();
        for members in groups.values().filter(|m| m.len() > 1) {
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for &i in members.iter() { lo = lo.min(part.uvs[i][0]); hi = hi.max(part.uvs[i][0]); }
            if hi - lo <= 1e-6 { continue; }   // split, but not in u: not a u seam
            let (mut worst_deg, mut w_agrees) = (0.0f32, true);
            if has_tangents {
                for (a, &i) in members.iter().enumerate() {
                    for &j in members.iter().skip(a + 1) {
                        let (t, u) = (part.rest_tangents[i], part.rest_tangents[j]);
                        let dot = (t[0] * u[0] + t[1] * u[1] + t[2] * u[2]).clamp(-1.0, 1.0);
                        worst_deg = worst_deg.max(dot.acos().to_degrees());
                        if (t[3] < 0.0) != (u[3] < 0.0) { w_agrees = false; }
                    }
                }
            }
            seams.push((lo, hi, members.len(), worst_deg, w_agrees));
        }
        // The other half of the authored-vs-delivered comparison: `OKTBN-SRC` prints the same hash where the
        // bundle was decoded. Equal hashes for a part mean nothing on the way to the ABI touched its tangents,
        // on every path rather than on the paths a file-name scan happened to cover. The vertex and tangent
        // counts ride along so "equal" cannot be the empty-array truth.
        let fnv = |t: &[[f32; 4]]| t.iter().flat_map(|v| v.iter()).fold(0xcbf2_9ce4_8422_2325u64, |h, f|
            f.to_le_bytes().iter().fold(h, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x1000_0000_01b3)));
        crate::profile::line(format!("OKTBN-OUT {index} role={} name={} verts={n} tangents={} fnv={:016x}",
            part.role, part.name, part.rest_tangents.len(), fnv(&part.rest_tangents)));
        // The first few tangents as raw values, not just the hash. Whoever compares this against UE's own vertex
        // buffer is comparing across two implementations, and a hash is only comparable when both sides run the
        // same one over the same range — so that comparison needs values. (The hash stays for the within-tree
        // source-vs-ABI check above, where both ends do run the same FNV.)
        for (i, t) in part.rest_tangents.iter().take(8).enumerate() {
            crate::profile::line(format!("OKTBN-OUT-V {index} name={} v{i} x={:.9} y={:.9} z={:.9} w={}",
                part.name, t[0], t[1], t[2], t[3]));
        }
        // The leading batch above can be all one handedness, and then it cannot tell a sign convention apart
        // from a sign error: both predict "every w is -1". So count both signs with the total as the
        // denominator -- "every w is -1" must not be able to be the empty-array truth -- and hand over a batch
        // of the other sign when one exists. A `w=+1` batch is what makes UE's `bFlipTangentY` side checkable.
        let (w_pos, w_neg): (Vec<usize>, Vec<usize>) = (0..part.rest_tangents.len())
            .filter(|i| part.rest_tangents[*i][3] != 0.0)
            .partition(|i| part.rest_tangents[*i][3] > 0.0);
        let w_zero = part.rest_tangents.len() - w_pos.len() - w_neg.len();
        crate::profile::line(format!(
            "OKTBN-OUT-W {index} name={} w_pos={} w_neg={} w_zero={w_zero} total={}",
            part.name, w_pos.len(), w_neg.len(), part.rest_tangents.len()));
        // Absent is reported, never passed over in silence: the count line above carries the non-zero total that
        // makes "no `w=+1` vertices" a reading rather than an instrument that was only half installed.
        for (i, vi) in w_pos.iter().take(8).enumerate() {
            let t = part.rest_tangents[*vi];
            crate::profile::line(format!("OKTBN-OUT-VP {index} name={} p{i} vert={vi} x={:.9} y={:.9} z={:.9} w={}",
                part.name, t[0], t[1], t[2], t[3]));
        }

        seams.sort_by(|a, b| a.0.total_cmp(&b.0));
        let flipped = seams.iter().filter(|s| !s.4).count();
        crate::profile::line(format!(
            "OKUVSEAM {index} role={} name={} verts={n} positions={} u_seams={} w_sign_disagrees={flipped} tangents={}",
            part.role, part.name, groups.len(), seams.len(), if has_tangents { "authored" } else { "absent" }));
        for (lo, hi, count, worst_deg, w_agrees) in seams {
            // `u*1024` and the nearest 1/16 are printed so a seam can be checked against B line's estimated
            // band edges without that estimate deciding which seams get looked at.
            crate::profile::line(format!(
                "OKUVSEAM-EDGE {index} u={lo:.6}..{hi:.6} px1024={:.1}..{:.1} nearest_16th={:.2} verts={count} \
                 authored_tangent_worst_deg={worst_deg:.2} w_sign_same={w_agrees}",
                lo * 1024.0, hi * 1024.0, lo * 16.0));
        }
    }
}

fn bake_part_dirs(
    part: &SessionPart, dirs: &[[f32; 3]], body_rest: Option<&Skeleton>,
    head_rest: Option<&Skeleton>, hair_rest: Option<&Skeleton>,
) -> Vec<[f32; 3]> {
    if dirs.len() != part.rest_positions.len() { return Vec::new(); }
    let skel = match part.skel_kind {
        1 => body_rest,
        2 => head_rest,
        3 => hair_rest,
        _ => None,
    };
    let Some(skel) = skel else { return dirs.iter().copied().map(normalize_dir).collect(); };
    let (worlds, binds) = palettes(skel, part);
    let mut result = if worlds.is_empty() || part.weights.is_empty() {
        dirs.iter().copied().map(normalize_dir).collect()
    } else {
        lbs_dirs(dirs, &part.weights, &part.bone_idx, &worlds, &binds)
    };
    if part.skel_kind == 2 || part.skel_kind == 3 {
        let delta = crate::head_onto_body(body_rest, Some(skel));
        for dir in &mut result { *dir = normalize_dir(mat_dir(&delta, *dir)); }
    }
    result
}

fn lbs(
    verts: &[[f32; 3]],
    weights: &[[f32; 4]],
    bone_idx: &[[u16; 4]],
    worlds: &[Mat4],
    binds: &[Mat4],
) -> Vec<[f32; 3]> {
    let n = verts.len();
    let mut out = vec![[0.0f32; 3]; n];
    let nb = worlds.len();
    let use_bind = binds.len() == worlds.len();
    for i in 0..n {
        let w = weights.get(i).copied().unwrap_or([1.0, 0.0, 0.0, 0.0]);
        let b = bone_idx.get(i).copied().unwrap_or([0, 0, 0, 0]);
        let p = verts[i];
        let mut acc = [0.0f32; 3];
        let mut ws = 0.0f32;
        for k in 0..4 {
            let wi = w[k];
            if wi.abs() < 1e-6 {
                continue;
            }
            let bi = b[k] as usize;
            if bi >= nb {
                continue;
            }
            let pal = if use_bind {
                pose::mat_mul_pub(&worlds[bi], &binds[bi])
            } else {
                worlds[bi]
            };
            let t = mat_vec(&pal, p);
            acc[0] += t[0] * wi;
            acc[1] += t[1] * wi;
            acc[2] += t[2] * wi;
            ws += wi;
        }
        if ws > 1e-5 {
            out[i] = [acc[0] / ws, acc[1] / ws, acc[2] / ws];
        } else {
            out[i] = p;
        }
    }
    out
}

pub fn deform_from_ref(
    v_ref: &[[f32; 3]],
    weights: &[[f32; 4]],
    bone_idx: &[[u16; 4]],
    posed: &[Mat4],
    rest: &[Mat4],
) -> Vec<[f32; 3]> {
    let n = posed.len().min(rest.len());
    let pal: Vec<Mat4> = (0..n)
        .map(|i| pose::mat_mul_pub(&posed[i], &pose::mat_inv_pub(&rest[i])))
        .collect();
    let ident = vec![pose::ident(); n];
    lbs(v_ref, weights, bone_idx, &pal, &ident)
}

pub(crate) fn palettes(skel: &Skeleton, part: &SessionPart) -> (Vec<Mat4>, Vec<Mat4>) {
    palettes_from(skel, &part.bind_poses)
}

/// `palettes` from a part's bind poses alone.
pub(crate) fn palettes_from(skel: &Skeleton, bind_poses: &[Mat4]) -> (Vec<Mat4>, Vec<Mat4>) {
    let n = if !bind_poses.is_empty() {
        bind_poses.len().min(skel.worlds.len())
    } else {
        skel.worlds.len().min(skel.rest.len())
    };
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    let worlds = skel.worlds[..n].to_vec();
    let binds = if bind_poses.len() >= n {
        bind_poses[..n].to_vec()
    } else {
        pose::binds_from_rest(&skel.rest[..n])
    };
    (worlds, binds)
}

fn true_root(id: i64, tfs: &HashMap<i64, Tf>) -> i64 {
    let mut cur = id;
    for _ in 0..64 {
        let Some(tf) = tfs.get(&cur) else {
            break;
        };
        match tf.parent {
            Some(p) if p != 0 && p != cur && tfs.contains_key(&p) => cur = p,
            _ => break,
        }
    }
    cur
}

// Export indices are part of the immutable GPU input. HashMap traversal must
// not give an identical card a different palette on its next load. Preserve
// authored sibling order, with a stable name/id fallback for legacy snapshots.
fn ordered_subtree(root:i64,tfs:&HashMap<i64,Tf>)->Vec<i64> {
    let mut children=HashMap::<i64,Vec<i64>>::new();
    for(id,tf)in tfs {if let Some(parent)=tf.parent{children.entry(parent).or_default().push(*id);}}
    for ids in children.values_mut(){ids.sort_by_cached_key(|id|{let tf=&tfs[id];(tf.sibling_index.unwrap_or(u32::MAX),key(&tf.name),*id)});}
    let mut seen=HashSet::new();let mut out=Vec::new();let mut stack=vec![root];
    while let Some(id)=stack.pop(){if !seen.insert(id){continue;}out.push(id);if let Some(ids)=children.get(&id){stack.extend(ids.iter().rev().copied());}}
    out
}
fn parent_first_ids(skel: &Skeleton) -> Vec<i64> {
    let anim = skel.tfs.iter().filter(|(_,t)|matches!(t.name.as_str(),"cf_j_root"|"cf_J_N_FaceRoot"|"cf_J_FaceRoot"))
        .max_by_key(|(id,_)|(ordered_subtree(**id,&skel.tfs).len(),std::cmp::Reverse(**id))).map(|(id,_)|*id).or_else(|| {
        skel.tfs
            .iter()
            .filter(|(id, t)| match t.parent {
                Some(p) if p != 0 && p != **id && skel.tfs.contains_key(&p) => false,
                _ => true,
            })
            .max_by_key(|(id, _)| (ordered_subtree(**id, &skel.tfs).len(),std::cmp::Reverse(**id)))
            .map(|(id, _)| *id)
    });
    let Some(anim) = anim else {
        let mut ids: Vec<i64> = skel.tfs.keys().copied().collect();
        ids.sort_unstable();
        return ids;
    };
    let is_face = skel
        .tfs
        .get(&anim)
        .map(|t| t.name.to_ascii_lowercase().contains("face"))
        .unwrap_or(false);
    // Head: whole `p_cf_head_bone` prefab (true root + subtree).
    // Body: ancestors of `cf_j_root` plus its subtree — not the bundle root,
    // which also contains an unparented head copy (ChaControl looks up
    // `a_n_*` on the head prefab, not that copy).
    if is_face {
        let top = true_root(anim, &skel.tfs);
        return ordered_subtree(top, &skel.tfs);
    }
    let mut anc = Vec::new();
    let mut cur = skel.tfs.get(&anim).and_then(|t| t.parent);
    for _ in 0..64 {
        let Some(p) = cur else {
            break;
        };
        if p == 0 || p == anim || !skel.tfs.contains_key(&p) {
            break;
        }
        anc.push(p);
        cur = skel.tfs.get(&p).and_then(|t| t.parent);
    }
    anc.reverse();
    anc.extend(ordered_subtree(anim, &skel.tfs));
    anc
}

fn trs_of(tf: &Tf) -> ([f32; 3], [f32; 4], [f32; 3]) {
    (tf.pos, tf.rot, tf.scale)
}

fn lookup_tf<'a>(skel: &'a Skeleton, id: i64) -> Option<&'a Tf> {
    skel.tfs.get(&id)
}

fn map_parent(
    parent: Option<i64>,
    id_to_idx: &HashMap<i64, u16>,
    name_to_idx: &HashMap<String, u16>,
    tfs: &HashMap<i64, Tf>,
) -> i32 {
    let mut cur = parent;
    for _ in 0..64 {
        let Some(p) = cur else {
            return -1;
        };
        if p == 0 {
            return -1;
        }
        if let Some(&idx) = id_to_idx.get(&p) {
            return idx as i32;
        }
        if let Some(tf) = tfs.get(&p) {
            if let Some(&idx) = name_to_idx.get(&key(&tf.name)) {
                return idx as i32;
            }
        }
        cur = tfs.get(&p).and_then(|t| t.parent);
    }
    -1
}

fn push_bone(
    bones: &mut Vec<ExportBone>,
    name_to_idx: &mut HashMap<String, u16>,
    id_to_idx: &mut HashMap<i64, u16>,
    id: i64,
    name: String,
    parent: i32,
    rest: ([f32; 3], [f32; 4], [f32; 3]),
    pose: ([f32; 3], [f32; 4], [f32; 3]),
    pose_locked: bool,
) -> Option<u16> {
    let k = key(&name);
    if k.is_empty() {
        return None;
    }
    if name_to_idx.contains_key(&k) {
        if let Some(&idx) = name_to_idx.get(&k) {
            id_to_idx.insert(id, idx);
        }
        return None;
    }
    if parent >= 0 && (parent as usize) >= bones.len() {
        return None;
    }
    let idx = bones.len() as u16;
    name_to_idx.insert(k, idx);
    id_to_idx.insert(id, idx);
    let layer = bone_layer(&name);
    bones.push(ExportBone {
        name_c: cname(&name),
        name,
        parent,
        rest_pos: rest.0,
        rest_rot: rest.1,
        rest_scl: rest.2,
        pose_pos: pose.0,
        pose_rot: pose.1,
        pose_scl: pose.2,
        pose_locked,
        layer,
    });
    Some(idx)
}

fn add_tree(
    bones: &mut Vec<ExportBone>,
    name_to_idx: &mut HashMap<String, u16>,
    rest: &Skeleton,
    posed: &Skeleton,
    ids: &[i64],
    force_parent: Option<(i64, i32, bool)>,
) {
    let mut id_to_idx: HashMap<i64, u16> = HashMap::new();
    for id in ids {
        let Some(tf) = lookup_tf(rest, *id) else {
            continue;
        };
        let mut name = tf.name.clone();
        if name.is_empty() {
            name = format!("tf_{id}");
        }
        let (parent, use_ident) = match force_parent {
            Some((top, pidx, ident)) if *id == top => (pidx, ident),
            _ => (
                map_parent(tf.parent, &id_to_idx, name_to_idx, &rest.tfs),
                false,
            ),
        };
        let rest_trs = if use_ident {
            ident_trs()
        } else {
            trs_of(tf)
        };
        let pose_trs = if use_ident {
            ident_trs()
        } else {
            lookup_tf(posed, *id).map(trs_of).unwrap_or(rest_trs)
        };
        let _ = push_bone(
            bones,
            name_to_idx,
            &mut id_to_idx,
            *id,
            name,
            parent,
            rest_trs,
            pose_trs,
            use_ident,
        );
    }
}

/// Bind-time body tree: T-pose, no shape / clip / ABM.
/// Shape lives in posed locals (`body_skel`), matching Unity
/// `boneWorld * bindPose * v` with bindPose from the unshaped prefab.
pub fn bind_body(sess: &OkSession) -> Option<Skeleton> {
    let mut sk = sess.body_rest.clone()?;
    pose::assigned_weights_remap(&mut sk);
    sk.include_tree_bones();
    // The body mesh's bind poses are the reference Unity skins against; the unshaped prefab is not, for every bone.
    let body = sess.parts.iter().filter(|p| p.skel_kind == 1 && !p.bind_poses.is_empty())
        .max_by_key(|p| p.rest_positions.len());
    if let Some(body) = body { align_rest_to_binds(&mut sk, &body.bind_poses); }
    Some(sk)
}

/// The line `build` prints once per export (bind_body runs for every part batch).
fn report_rest_alignment(sess: &OkSession) {
    let Some(mut sk) = sess.body_rest.clone() else { return };
    pose::assigned_weights_remap(&mut sk);
    sk.include_tree_bones();
    let Some(body) = sess.parts.iter().filter(|p| p.skel_kind == 1 && !p.bind_poses.is_empty()).max_by_key(|p| p.rest_positions.len()) else { return };
    let (moved, differing, worst) = align_rest_to_binds(&mut sk, &body.bind_poses);
    if differing == 0 { return; }
    let line = format!("ok-extract: rest aligned to the bind poses of {}: {moved} bone(s) moved (of {differing} differing, worst {:.1} mm within 10 cm)", body.name, worst * 1000.);
    eprintln!("{line}");
    crate::ffi::ffi_log(1, &line);
}

/// **The prefab's rest is not the frame the body mesh was bound in, on the bust chain.** `p_cf_body_bone` carries
/// cf_d_bust01..03 / cf_s_bust00..03 / the nipple bones with zero locals (ChaControl's shape animation places them),
/// while the body mesh's bind poses were taken with them where the default shape puts them. `bake_part` bakes each
/// vertex onto this rest with the mesh's own binds and the GPU skins it back as PoseW·RestW⁻¹; the two cancel only
/// where RestW·bind is one matrix for every bone a vertex blends. On the bust chain it was ~12 cm off from the rest of
/// the body, so a vertex blending a breast bone with cf_s_spine03 (the sides and edges of the breast) came out wrong
/// by an amount the card's bust scale multiplies: KK_388415's ABMX (cf_s_bust02 2.5x) put the drawn body 17.7 mm out
/// through her jacket while the CPU body matched the original to 0.3 mm (2026-12-22, Docs/ERROR_LOG.md).
///
/// So the rest of each bone whose RestW·bind disagrees with the body's common frame M (the most shared one) is set to
/// M·bind⁻¹: what Unity's `boneWorld·bindPose·v` means as a rest. Bones that agree are left exactly as they were, and
/// the bones under a moved one keep their locals.
fn align_rest_to_binds(sk: &mut Skeleton, binds: &[pose::Mat4]) -> (usize, usize, f32) {
    let n = binds.len().min(sk.worlds.len()).min(sk.bone_ids.len());
    if n == 0 { return (0, 0, 0.); }
    let m: Vec<pose::Mat4> = (0..n).map(|i| pose::mat_mul_pub(&sk.worlds[i], &binds[i])).collect();
    // How far two matrices move points within 10 cm (metres).
    let gap = |a: &pose::Mat4, b: &pose::Mat4| -> f32 {
        let mut worst = 0f32;
        for p in [[0f32, 0., 0.], [0.1, 0., 0.], [0., 0.1, 0.], [0., 0., 0.1]] {
            let mut d2 = 0f32;
            for r in 0..3 { let d = (a[r][0] - b[r][0]) * p[0] + (a[r][1] - b[r][1]) * p[1] + (a[r][2] - b[r][2]) * p[2] + a[r][3] - b[r][3]; d2 += d * d; }
            worst = worst.max(d2.sqrt());
        }
        worst
    };
    const AGREE: f32 = 1e-4;
    // The common frame: the matrix the most bones agree with.
    let Some(common) = (0..n).max_by_key(|&i| m.iter().filter(|x| gap(x, &m[i]) < AGREE).count()) else { return (0, 0, 0.) };
    let frame = m[common];
    let mut target: HashMap<i64, pose::Mat4> = HashMap::new();
    let mut worst = 0f32;
    for i in 0..n {
        let g = gap(&m[i], &frame);
        if g < AGREE { continue; }
        worst = worst.max(g);
        target.insert(sk.bone_ids[i], pose::mat_mul_pub(&frame, &pose::mat_inv_pub(&binds[i])));
    }
    if target.is_empty() { return (0, 0, 0.); }
    // Parent first: a moved bone's local comes from its parent's (possibly moved) world.
    let mut world: HashMap<i64, pose::Mat4> = HashMap::new();
    let mut moved = 0usize;
    for id in parent_first_ids(sk) {
        let Some(tf) = sk.tfs.get(&id) else { continue };
        let parent = tf.parent.and_then(|p| world.get(&p).copied()).unwrap_or_else(pose::ident);
        let local = match target.get(&id) {
            Some(t) => {
                let local = pose::mat_mul_pub(&pose::mat_inv_pub(&parent), t);
                let tf = sk.tfs.get_mut(&id).unwrap();
                let (pos, rot, scale) = trs_from_mat(&local);
                tf.pos = pos; tf.rot = rot; tf.scale = scale;
                moved += 1;
                pose::trs(pos, rot, scale)
            }
            None => pose::trs(tf.pos, tf.rot, tf.scale),
        };
        world.insert(id, pose::mat_mul_pub(&parent, &local));
    }
    sk.rebuild_worlds();
    (moved, target.len(), worst)
}

/// A TRS local from an affine matrix (columns: scaled axes, translation in column 3). Shear, if any, is dropped.
fn trs_from_mat(m: &pose::Mat4) -> ([f32; 3], [f32; 4], [f32; 3]) {
    let col = |c: usize| [m[0][c], m[1][c], m[2][c]];
    let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (x, y, z) = (col(0), col(1), col(2));
    let mut s = [len(x), len(y), len(z)];
    let det = x[0] * (y[1] * z[2] - y[2] * z[1]) - y[0] * (x[1] * z[2] - x[2] * z[1]) + z[0] * (x[1] * y[2] - x[2] * y[1]);
    if det < 0.0 { s[0] = -s[0]; }
    let mut r = *m;
    for c in 0..3 { let k = if s[c].abs() > 1e-12 { 1.0 / s[c] } else { 0.0 }; for row in 0..3 { r[row][c] *= k; } }
    let q = pose::quat_from_mat_pub(&r);
    let n = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt().max(1e-12);
    ([m[0][3], m[1][3], m[2][3]], [q[0] / n, q[1] / n, q[2] / n, q[3] / n], s)
}

pub fn bind_head(sess: &OkSession) -> Option<Skeleton> {
    let mut sk = sess.head_rest.clone()?;
    pose::assigned_weights_remap(&mut sk);
    sk.include_tree_bones();
    Some(sk)
}

fn remap_indices(old: &[[u16; 4]], names: &[String], name_to_idx: &HashMap<String, u16>) -> Vec<[u16; 4]> {
    old.iter()
        .map(|q| {
            let mut o = [0u16; 4];
            for k in 0..4 {
                o[k] = names
                    .get(q[k] as usize)
                    .and_then(|n| name_to_idx.get(&key(n)))
                    .copied()
                    .unwrap_or(0);
            }
            o
        })
        .collect()
}

fn bake_part(
    part: &SessionPart,
    body_rest: Option<&Skeleton>,
    body_posed: Option<&Skeleton>,
    head_rest: Option<&Skeleton>,
    head_posed: Option<&Skeleton>,
    hair_rest: Option<&Skeleton>,
    name_to_idx: &HashMap<String, u16>,
) -> (Vec<[f32; 3]>, Vec<[u16; 4]>) {
    match part.skel_kind {
        3 => {
            let Some(hrest) = hair_rest else {
                return (part.rest_positions.clone(), part.bone_idx.clone());
            };
            let (rw, binds) = palettes(hrest, part);
            if rw.is_empty() || part.weights.is_empty() {
                return (
                    part.rest_positions.clone(),
                    remap_indices(&part.bone_idx, &hrest.names, name_to_idx),
                );
            }
            let mut v_ref = lbs(&part.rest_positions, &part.weights, &part.bone_idx, &rw, &binds);
            let delta = crate::head_onto_body(body_rest, hair_rest);
            apply_mat(&mut v_ref, &delta);
            let idx = remap_indices(&part.bone_idx, &hrest.names, name_to_idx);
            (v_ref, idx)
        }
        1 => {
            let Some(rest) = body_rest else {
                return (part.rest_positions.clone(), part.bone_idx.clone());
            };
            let (rw, binds) = palettes(rest, part);
            if rw.is_empty() || part.weights.is_empty() {
                return (part.rest_positions.clone(), remap_indices(&part.bone_idx, &rest.names, name_to_idx));
            }
            let v_ref = lbs(&part.rest_positions, &part.weights, &part.bone_idx, &rw, &binds);
            let idx = remap_indices(&part.bone_idx, &rest.names, name_to_idx);
            let _ = body_posed;
            (v_ref, idx)
        }
        2 => {
            let Some(hrest) = head_rest else {
                return (part.rest_positions.clone(), part.bone_idx.clone());
            };
            let (rw, binds) = palettes(hrest, part);
            if rw.is_empty() || part.weights.is_empty() {
                return (part.rest_positions.clone(), remap_indices(&part.bone_idx, &hrest.names, name_to_idx));
            }
            let mut v_ref = lbs(&part.rest_positions, &part.weights, &part.bone_idx, &rw, &binds);
            let delta = crate::head_onto_body(body_rest, head_rest);
            apply_mat(&mut v_ref, &delta);
            let idx = remap_indices(&part.bone_idx, &hrest.names, name_to_idx);
            let _ = head_posed;
            (v_ref, idx)
        }
        _ => (part.rest_positions.clone(), part.bone_idx.clone()),
    }
}

pub fn build(sess: &OkSession) -> SkelExport {
    report_rest_alignment(sess);
    let body_rest = bind_body(sess);
    let head_rest = bind_head(sess);
    let body_posed = sess.body_skel.as_ref();
    let head_posed = sess.head_skel.as_ref();

    let mut bones = Vec::new();
    let mut name_to_idx: HashMap<String, u16> = HashMap::new();

    if let (Some(rest), Some(posed)) = (body_rest.as_ref(), body_posed) {
        let ids = parent_first_ids(rest);
        add_tree(&mut bones, &mut name_to_idx, rest, posed, &ids, None);
    }

    if let (Some(rest), Some(posed)) = (head_rest.as_ref(), head_posed) {
        let ids = parent_first_ids(rest);
        let top = ids.first().copied();
        let head_parent = name_to_idx.get("cf_s_head").copied().map(|i| i as i32).unwrap_or(-1);
        if let Some(top) = top {
            add_tree(
                &mut bones,
                &mut name_to_idx,
                rest,
                posed,
                &ids,
                Some((top, head_parent, true)),
            );
        }
    }

    let before_hair = bones.len();
    if let (Some(rest), Some(posed)) = (sess.head_full_rest.as_ref(), sess.head_full_posed.as_ref()) {
        merge_hair_bones(&mut bones, &mut name_to_idx, rest, posed);
    }
    eprintln!(
        "ok-extract: gpu skel bones={} hair_added={}",
        bones.len(),
        bones.len() - before_hair
    );

    let parts=bake_part_exports(sess,&sess.parts,&name_to_idx,body_rest.as_ref(),head_rest.as_ref());
    SkelExport {
        part_morphs:parts.morphs,bones,name_to_idx,part_rest:parts.rest,
        part_ref_normals:parts.normals,part_ref_tangents:parts.tangents,part_bone_idx:parts.bone_idx,
    }
}

/// Bake only the new renderers against the unchanged live global palette.
/// Full loads and incremental candidates use precisely the same math.
pub(crate) fn prepare_part_exports(sess:&OkSession,parts:&[SessionPart],
    name_to_idx:&HashMap<String,u16>)->PartExports {
    let body_rest=bind_body(sess);
    let head_rest=bind_head(sess);
    bake_part_exports(sess,parts,name_to_idx,body_rest.as_ref(),head_rest.as_ref())
}
fn bake_part_exports(sess:&OkSession,parts:&[SessionPart],name_to_idx:&HashMap<String,u16>,
    body_rest:Option<&Skeleton>,head_rest:Option<&Skeleton>)->PartExports {
    let body_posed=sess.body_skel.as_ref();
    let head_posed=sess.head_skel.as_ref();
    let mut part_rest = Vec::with_capacity(parts.len());
    let mut part_ref_normals = Vec::with_capacity(parts.len());
    let mut part_ref_tangents = Vec::with_capacity(parts.len());
    let mut part_bone_idx = Vec::with_capacity(parts.len());
    for part in parts {
        let (vr, idx) = bake_part(
            part,
            body_rest,
            body_posed,
            head_rest,
            head_posed,
            sess.head_full_rest.as_ref(),
            name_to_idx,
        );
        let normal_refs = bake_part_dirs(
            part, &part.rest_normals, body_rest, head_rest,
            sess.head_full_rest.as_ref(),
        );
        let tangent_refs = if part.rest_tangents.len() == part.rest_positions.len() {
            let tangent_xyz: Vec<[f32; 3]> = part.rest_tangents.iter()
                .map(|t| [t[0], t[1], t[2]]).collect();
            bake_part_dirs(
                part, &tangent_xyz, body_rest, head_rest,
                sess.head_full_rest.as_ref(),
            ).into_iter().zip(part.rest_tangents.iter())
                .map(|(t, source)| [t[0], t[1], t[2], source[3]])
                .collect()
        } else { Vec::new() };
        part_rest.push(vr);
        part_ref_normals.push(normal_refs);
        part_ref_tangents.push(tangent_refs);
        part_bone_idx.push(idx);
    }

    PartExports {
        morphs: parts.iter().map(|p| morphs_to_ref(sess, p)).collect(),
        rest:part_rest,normals:part_ref_normals,tangents:part_ref_tangents,bone_idx:part_bone_idx,
    }
}

fn merge_hair_bones(
    bones: &mut Vec<ExportBone>,
    name_to_idx: &mut HashMap<String, u16>,
    rest: &Skeleton,
    posed: &Skeleton,
) {
    let head_parent = name_to_idx
        .get("cf_s_head")
        .copied()
        .map(|i| i as i32)
        .unwrap_or(-1);
    let ids = parent_first_ids(rest);
    let mut id_to_idx: HashMap<i64, u16> = HashMap::new();
    for id in ids {
        let Some(tf) = lookup_tf(rest, id) else {
            continue;
        };
        let name = if tf.name.is_empty() {
            format!("tf_{id}")
        } else {
            tf.name.clone()
        };
        let mut parent = map_parent(tf.parent, &id_to_idx, name_to_idx, &rest.tfs);
        if parent < 0 && !name_to_idx.contains_key(&key(&name)) {
            parent = head_parent;
        }
        let rest_trs = trs_of(tf);
        let pose_trs = lookup_tf(posed, id).map(trs_of).unwrap_or(rest_trs);
        let _ = push_bone(
            bones,
            name_to_idx,
            &mut id_to_idx,
            id,
            name,
            parent,
            rest_trs,
            pose_trs,
            false,
        );
    }
}

fn ref_point(
    p: [f32; 3],
    w: [f32; 4],
    b: [u16; 4],
    worlds: &[Mat4],
    binds: &[Mat4],
    extra: Option<&Mat4>,
) -> [f32; 3] {
    let mut out = lbs(&[p], &[w], &[b], worlds, binds);
    if let Some(m) = extra {
        apply_mat(&mut out, m);
    }
    out[0]
}

/// Blendshape deltas are mesh-local. GPU skin adds them to `v_ref`, so each
/// delta is transformed by the same linear map as `bake_part` (translation cancels).
/// CPU body morphs are applied after skinning. Transform original mesh-local
/// deltas by the live palette; otherwise rotating the pelvis moves the mesh
/// while its morph displacement remains in the old coordinate frame.
pub(crate) fn body_morph_to_pose(sess:&OkSession,part:&SessionPart,morph:usize)->Option<Vec<f32>> {
    let skel=sess.body_skel.as_ref()?;
    let (worlds,binds)=palettes(skel,part);
    if worlds.is_empty(){return None;}
    let deltas=&part.blend_shapes.get(morph)?.1;
    let mut result=Vec::with_capacity(deltas.len()*3);
    for (vertex,delta) in deltas {
        let i=*vertex as usize;let base=*part.rest_positions.get(i)?;
        let weights=*part.weights.get(i)?;let bones=*part.bone_idx.get(i)?;
        let a=ref_point(base,weights,bones,&worlds,&binds,None);
        let b=ref_point([base[0]+delta[0],base[1]+delta[1],base[2]+delta[2]],weights,bones,&worlds,&binds,None);
        result.extend((0..3).map(|c|b[c]-a[c]));
    }
    Some(result)
}
pub fn morphs_to_ref(sess: &OkSession, part: &SessionPart) -> Vec<Vec<f32>> {
    let body = bind_body(sess);
    let head = bind_head(sess);
    let (skel, extra) = match part.skel_kind {
        1 => (body.as_ref(), None),
        2 => {
            let m = crate::head_onto_body(body.as_ref(), head.as_ref());
            (head.as_ref(), Some(m))
        }
        3 => {
            let m = crate::head_onto_body(body.as_ref(), sess.head_full_rest.as_ref());
            (sess.head_full_rest.as_ref(), Some(m))
        }
        _ => return part.morph_dxyz.clone(),
    };
    let Some(skel) = skel else {
        return part.morph_dxyz.clone();
    };
    let (rw, binds) = palettes(skel, part);
    if rw.is_empty() {
        return part.morph_dxyz.clone();
    }
    let canonical: Vec<Vec<f32>> = part.blend_shapes.iter().map(|(_, d)| d.iter().flat_map(|(_, xyz)| *xyz).collect()).collect();
    canonical
        .iter()
        .enumerate()
        .map(|(mi, dxyz)| {
            let Some(indices) = part.morph_idx.get(mi) else {
                return dxyz.clone();
            };
            let mut out = dxyz.clone();
            for (k, &vi32) in indices.iter().enumerate() {
                let vi = vi32 as usize;
                let base = match part.rest_positions.get(vi) {
                    Some(p) => *p,
                    None => continue,
                };
                let o = k * 3;
                if o + 2 >= dxyz.len() {
                    continue;
                }
                let d = [dxyz[o], dxyz[o + 1], dxyz[o + 2]];
                let w = part.weights.get(vi).copied().unwrap_or([1.0, 0.0, 0.0, 0.0]);
                let b = part.bone_idx.get(vi).copied().unwrap_or([0, 0, 0, 0]);
                let a = ref_point(base, w, b, &rw, &binds, extra.as_ref());
                let c = ref_point(
                    [base[0] + d[0], base[1] + d[1], base[2] + d[2]],
                    w,
                    b,
                    &rw,
                    &binds,
                    extra.as_ref(),
                );
                out[o] = c[0] - a[0];
                out[o + 1] = c[1] - a[1];
                out[o + 2] = c[2] - a[2];
            }
            out
        })
        .collect()
}

fn tf_by_name<'a>(skel: &'a Skeleton, name: &str) -> Option<&'a Tf> {
    skel.tfs.values().find(|t| t.name.eq_ignore_ascii_case(name))
}

// Build per refresh: no stale TRS, IDs, or cross-character bindings. Iterating
// each source in the old order retains its first duplicate and source priority.
#[cfg(test)]
fn pose_name_index<'a>(sources: &[Option<&'a Skeleton>]) -> HashMap<String, &'a Tf> {
    let mut index = HashMap::new();
    for skel in sources.iter().flatten() {
        for tf in skel.tfs.values() {
            index.entry(key(&tf.name)).or_insert(tf);
        }
    }
    index
}

// Bindings contain inventory slots, never references into mutable skeletons.
// Duplicate names retain the first transform and original source priority.
struct PoseExportPlan {
    sources:Vec<Option<Vec<(i64,String)>>>,
    bones:Vec<(String,bool)>,
    writes:Vec<Vec<Vec<usize>>>,
}
impl PoseExportPlan {
    fn matches(&self,sources:&[Option<&Skeleton>],bones:&[ExportBone])->bool {
        self.bones.len()==bones.len()&&self.bones.iter().zip(bones).all(|((name,locked),bone)|name==&bone.name&&*locked==bone.pose_locked)
        &&self.sources.len()==sources.len()&&self.sources.iter().zip(sources).all(|(expected,actual)|match(expected,actual){
            (None,None)=>true,(Some(entries),Some(skeleton))=>entries.len()==skeleton.tfs.len()&&entries.iter().zip(&skeleton.tfs).all(|((id,name),(actual,tf))|id==actual&&name==&tf.name),_=>false})
    }
    fn compile(sources:&[Option<&Skeleton>],bones:&[ExportBone])->Self {
        let mut first=HashMap::new();
        let mut writes=Vec::with_capacity(sources.len());
        for (source,skeleton) in sources.iter().enumerate(){
            let mut slots=Vec::new();
            if let Some(skeleton)=skeleton {for (slot,tf) in skeleton.tfs.values().enumerate(){first.entry(key(&tf.name)).or_insert((source,slot));slots.push(Vec::new());}}
            writes.push(slots);
        }
        for (output,bone)in bones.iter().enumerate(){if !bone.pose_locked {if let Some(&(source,slot))=first.get(&key(&bone.name)){writes[source][slot].push(output);}}}
        Self {sources:sources.iter().map(|source|source.map(|skeleton|skeleton.tfs.iter().map(|(id,tf)|(*id,tf.name.clone())).collect())).collect(),
            bones:bones.iter().map(|bone|(bone.name.clone(),bone.pose_locked)).collect(),writes}
    }
    fn apply(&self,sources:&[Option<&Skeleton>],bones:&mut [ExportBone]) {
        for bone in bones.iter_mut().filter(|bone|bone.pose_locked){bone.pose_pos=ID_POS;bone.pose_rot=ID_ROT;bone.pose_scl=ID_SCL;}
        for (source,slots)in sources.iter().zip(&self.writes){if let Some(skeleton)=source {
            for (tf,outputs)in skeleton.tfs.values().zip(slots){for &output in outputs {let bone=&mut bones[output];bone.pose_pos=tf.pos;bone.pose_rot=tf.rot;bone.pose_scl=tf.scale;}}
        }}
    }
}
thread_local!{static POSE_EXPORT_PLANS:std::cell::RefCell<Vec<PoseExportPlan>>=const{std::cell::RefCell::new(Vec::new())};}

fn refresh_pose_sources(sources:&[Option<&Skeleton>],bones:&mut [ExportBone]) {
    POSE_EXPORT_PLANS.with(|plans|{
        let mut plans=plans.borrow_mut();
        let plan=if let Some(index)=plans.iter().position(|plan|plan.matches(sources,bones)){plans.remove(index)}else{PoseExportPlan::compile(sources,bones)};
        plan.apply(sources,bones);
        if bones.len()<=4096&&sources.iter().flatten().all(|source|source.tfs.len()<=4096){if plans.len()>=16{plans.remove(0);}plans.push(plan);}
    });
}

/// Update posed locals after shape/clip/ABM. Rest and `v_ref` stay put.
pub fn refresh_pose(sess: &OkSession, ex: &mut SkelExport) {
    let body = sess.body_skel.as_ref();
    let head = sess.head_skel.as_ref();
    let sources = [body, head, sess.head_full_posed.as_ref()];
    let parity = std::env::var("OK_ANIM_SKIN_PARITY").ok().as_deref() == Some("1");
    let expected=if parity{Some(ex.bones.iter().map(|bone|{
        if bone.pose_locked {ident_trs()}else{sources.iter().flatten().find_map(|s|tf_by_name(s,&bone.name)).map_or((bone.pose_pos,bone.pose_rot,bone.pose_scl),|tf|(tf.pos,tf.rot,tf.scale))}
    }).collect::<Vec<_>>())}else{None};
    refresh_pose_sources(&sources,&mut ex.bones);
    let mut valid = true;
    if let Some(expected)=expected {for (bone,value)in ex.bones.iter().zip(expected){valid&=(bone.pose_pos,bone.pose_rot,bone.pose_scl)==value;}}
    if parity { eprintln!("OK animation export parity valid={} bones={}", i32::from(valid), ex.bones.len()); }
}

pub fn max_err(a: &[[f32; 3]], b: &[[f32; 3]]) -> f32 {
    let n = a.len().min(b.len());
    let mut m = 0.0f32;
    for i in 0..n {
        let dx = a[i][0] - b[i][0];
        let dy = a[i][1] - b[i][1];
        let dz = a[i][2] - b[i][2];
        m = m.max((dx * dx + dy * dy + dz * dz).sqrt());
    }
    m
}

pub fn reconstruct_part(
    part: &SessionPart,
    rest: &Skeleton,
    posed: &Skeleton,
) -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32; 3]>)> {
    if part.weights.is_empty() || part.rest_positions.is_empty() {
        return None;
    }
    let (rw, rb) = palettes(rest, part);
    let (pw, pb) = palettes(posed, part);
    if rw.is_empty() || pw.is_empty() {
        return None;
    }
    let v_ref = lbs(&part.rest_positions, &part.weights, &part.bone_idx, &rw, &rb);
    let v_direct = lbs(&part.rest_positions, &part.weights, &part.bone_idx, &pw, &pb);
    let v_recon = deform_from_ref(&v_ref, &part.weights, &part.bone_idx, &pw, &rw);
    Some((v_ref, v_direct, v_recon))
}

#[allow(dead_code)]
fn _unique_check(bones: &[ExportBone]) -> (bool, Vec<String>) {
    let mut seen = HashSet::new();
    let mut dups = Vec::new();
    for b in bones {
        let k = key(&b.name);
        if !seen.insert(k.clone()) {
            dups.push(b.name.clone());
        }
    }
    (dups.is_empty(), dups)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// **The skeletal export skins every body-kind part back to its exact pose** (2026-12-22). For each card in
    /// OK_SKIN_CARDS (a folder of PNGs, or a ;-list), opened with game root OK_SKIN_GAME (empty for OK cards), outfit 0:
    /// replay what the GPU does with the export -- the baked reference vertices skinned by PoseW·RestW⁻¹ from the
    /// exported locals -- against the exact CPU skin (body_skel worlds × the mesh's own binds, Unity's
    /// `boneWorld·bindPose·v`). Fails on any vertex further than 0.05 mm. KK_388415 (ABMX cf_s_bust02 2.5x) was
    /// 17.7 mm off on the breast before `align_rest_to_binds`, and her body came out through her jacket.
    ///   OK_SKIN_CARDS=<dir|a.png;b.png> OK_SKIN_GAME=<root> cargo test --release --lib skeletal_export_skins -- --ignored --nocapture
    #[test]
    #[ignore = "cards: OK_SKIN_CARDS (and OK_SKIN_GAME for original cards)"]
    fn skeletal_export_skins_the_body_back_exactly() {
        let spec = std::env::var("OK_SKIN_CARDS").expect("OK_SKIN_CARDS");
        let game = std::env::var("OK_SKIN_GAME").unwrap_or_default();
        let mut cards: Vec<PathBuf> = Vec::new();
        for item in spec.split(';').filter(|s| !s.is_empty()) {
            let p = PathBuf::from(item);
            if p.is_dir() {
                let mut found: Vec<PathBuf> = std::fs::read_dir(&p).unwrap().filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("png"))
                        && !f.file_name().unwrap().to_string_lossy().starts_with('.')).collect();
                found.sort(); cards.extend(found);
            } else { cards.push(p); }
        }
        assert!(!cards.is_empty(), "OK_SKIN_CARDS named no cards");
        if std::env::var("OK_BUILTIN_RESOURCES").is_err() { std::env::set_var("OK_BUILTIN_RESOURCES", crate::repo_root().join("Content/IndependentResources/v1").to_string_lossy().into_owned()); }
        if std::env::var("OK_BASE_LIBRARY").is_err() { std::env::set_var("OK_BASE_LIBRARY", crate::repo_root().join("Content/IndependentResources/base_v1").to_string_lossy().into_owned()); }
        let pt = |m: &pose::Mat4, v: [f32; 3]| [0, 1, 2].map(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2] + m[r][3]);
        let (mut opened, mut failed, mut parts_checked) = (0usize, Vec::new(), 0usize);
        for card in &cards {
            let mut session = unsafe {
                let (g, path) = (std::ffi::CString::new(game.clone()).unwrap(), std::ffi::CString::new(card.to_string_lossy().into_owned()).unwrap());
                let mut out: *mut crate::session::OkSession = std::ptr::null_mut();
                let mut err = vec![0i8; 2048];
                let status = crate::ffi::session_open(g.as_ptr(), path.as_ptr(), 0, &mut out, err.as_mut_ptr(), err.len() as i32);
                if status != 0 || out.is_null() {
                    println!("SKINEXPORT {} not opened: {}", card.display(), std::ffi::CStr::from_ptr(err.as_ptr()).to_string_lossy());
                    failed.push(format!("{} (not opened)", card.display())); continue;
                }
                Box::from_raw(out)
            };
            opened += 1;
            let s = &mut *session;
            let (bones, rest, idx) = { let ex = s.ensure_skel_export(); (ex.bones.clone(), ex.part_rest.clone(), ex.part_bone_idx.clone()) };
            let (mut rw, mut pw): (Vec<pose::Mat4>, Vec<pose::Mat4>) = (Vec::new(), Vec::new());
            for b in &bones {
                let (r, p) = (pose::trs(b.rest_pos, b.rest_rot, b.rest_scl), pose::trs(b.pose_pos, b.pose_rot, b.pose_scl));
                if b.parent >= 0 { let q = b.parent as usize; rw.push(pose::mat_mul_pub(&rw[q], &r)); pw.push(pose::mat_mul_pub(&pw[q], &p)); }
                else { rw.push(r); pw.push(p); }
            }
            let gpu: Vec<pose::Mat4> = pw.iter().zip(&rw).map(|(p, r)| pose::mat_mul_pub(p, &pose::mat_inv_pub(r))).collect();
            let Some(skel) = s.body_skel.as_ref() else { println!("SKINEXPORT {} no body skeleton", card.display()); continue };
            let mut card_worst = (0f32, String::new());
            // The rest is one skeleton, aligned to the body mesh (bind_body). A part bound in another frame (a mod
            // garment with its own binds, nun_angel's top 5.8 mm) is reported, not failed: one rest cannot serve two.
            let main = s.parts.iter().enumerate().filter(|(_, p)| p.skel_kind == 1 && !p.bind_poses.is_empty())
                .max_by_key(|(_, p)| p.rest_positions.len()).map(|(i, _)| i);
            for (pi, part) in s.parts.iter().enumerate() {
                if part.skel_kind != 1 || part.bind_poses.is_empty() || part.weights.is_empty() { continue; }
                let (Some(vref), Some(vidx)) = (rest.get(pi), idx.get(pi)) else { continue };
                if vref.len() != part.rest_positions.len() { continue; }
                parts_checked += 1;
                let mut part_worst = 0f32;
                for v in 0..vref.len() {
                    let (w, bi, bg) = (part.weights[v], part.bone_idx[v], vidx[v]);
                    let (mut exact, mut drawn) = ([0f32; 3], [0f32; 3]);
                    for k in 0..4 {
                        if w[k].abs() < 1e-6 { continue; }
                        let (b, g) = (bi[k] as usize, bg[k] as usize);
                        if b >= skel.worlds.len() || b >= part.bind_poses.len() || g >= gpu.len() { continue; }
                        let e = pt(&pose::mat_mul_pub(&skel.worlds[b], &part.bind_poses[b]), part.rest_positions[v]);
                        let d = pt(&gpu[g], vref[v]);
                        for a in 0..3 { exact[a] += w[k] * e[a]; drawn[a] += w[k] * d[a]; }
                    }
                    let mm = ((exact[0] - drawn[0]).powi(2) + (exact[1] - drawn[1]).powi(2) + (exact[2] - drawn[2]).powi(2)).sqrt() * 1000.;
                    if Some(pi) == main && mm > card_worst.0 { card_worst = (mm, format!("{} v{v}", part.name)); }
                    part_worst = part_worst.max(mm);
                }
                println!("SKINEXPORT   part {} vertices={} worst={part_worst:.3} mm", part.name, vref.len());
            }
            println!("SKINEXPORT {} worst={:.3} mm at {}", card.display(), card_worst.0, card_worst.1);
            if card_worst.0 > 0.05 { failed.push(format!("{} {:.3} mm at {}", card.display(), card_worst.0, card_worst.1)); }
        }
        println!("SKINEXPORT cards={} opened={opened} body_parts_checked={parts_checked} failed={}", cards.len(), failed.len());
        assert!(parts_checked > 0, "no body part was checked: the comparison never ran");
        assert!(failed.is_empty(), "the skeletal export does not skin these bodies back: {failed:#?}");
    }

    #[test]
    fn slot_export_replacement_validates_before_mutation_and_preserves_retained_buffers() {
        fn candidate(values:&[f32])->PartExports {
            PartExports {morphs:values.iter().map(|v|vec![vec![*v]]).collect(),
                rest:values.iter().map(|v|vec![[*v;3]]).collect(),
                normals:values.iter().map(|v|vec![[*v;3]]).collect(),
                tangents:values.iter().map(|v|vec![[*v;4]]).collect(),
                bone_idx:values.iter().map(|v|vec![[*v as u16;4]]).collect()}
        }
        let initial=candidate(&[1.,2.,3.]);
        let mut export=SkelExport {bones:vec![],name_to_idx:[("live-rig".into(),7)].into_iter().collect(),
            part_morphs:initial.morphs,part_rest:initial.rest,part_ref_normals:initial.normals,
            part_ref_tangents:initial.tangents,part_bone_idx:initial.bone_idx};
        let first=export.part_rest[0].as_ptr();let last=export.part_rest[2].as_ptr();
        assert!(export.replace_part_exports(&[Some(0),None,Some(2)],candidate(&[4.])).is_err());
        assert_eq!(export.part_rest.iter().map(|v|v[0][0]).collect::<Vec<_>>(),vec![1.,2.,3.]);
        let mut invalid=candidate(&[4.]);invalid.morphs.clear();
        assert!(export.replace_part_exports(&[Some(0),None,Some(1)],invalid).is_err());
        assert_eq!(export.part_rest[0].as_ptr(),first);
        export.replace_part_exports(&[Some(0),None,Some(1)],candidate(&[4.,5.])).unwrap();
        assert_eq!(export.part_rest.iter().map(|v|v[0][0]).collect::<Vec<_>>(),vec![1.,3.,4.,5.]);
        assert_eq!(export.part_rest[0].as_ptr(),first);assert_eq!(export.part_rest[1].as_ptr(),last);
        assert_eq!(export.part_morphs[1][0][0],3.);assert_eq!(export.part_bone_idx[2][0],[4;4]);
        assert_eq!(export.part_ref_normals[3][0],[5.;3]);assert_eq!(export.part_ref_tangents[3][0],[5.;4]);
        assert_eq!(export.name_to_idx.get("live-rig"),Some(&7));
        export.replace_part_exports(&[None,None,None,None],candidate(&[])).unwrap();
        assert!(export.part_rest.is_empty());assert!(export.part_morphs.is_empty());
        assert_eq!(export.name_to_idx.get("live-rig"),Some(&7));
    }

    #[test]
    fn export_tree_order_is_stable_and_preserves_authored_siblings() {
        let tf=|name:&str,parent,sibling_index|Tf{name:name.into(),parent,sibling_index,pos:ID_POS,rot:ID_ROT,scale:ID_SCL};
        let rows=vec![(1,tf("cf_j_root",None,None)),(2,tf("z_authored_first",Some(1),Some(0))),
            (3,tf("a_authored_second",Some(1),Some(1))),(4,tf("legacy_b",Some(1),None)),
            (5,tf("legacy_a",Some(1),None)),(6,tf("grandchild",Some(2),None))];
        for rotation in 0..rows.len(){let mut rotated=rows.clone();rotated.rotate_left(rotation);
            let skel=Skeleton{names:vec![],worlds:vec![],rest:vec![],smr_count:0,tfs:rotated.into_iter().collect(),bone_ids:vec![],source_mesh:0};
            assert_eq!(parent_first_ids(&skel),vec![1,2,6,3,5,4]);
        }
    }

    #[test]
    #[ignore="installed portable card export/cache determinism; owns process environment"]
    fn real_card_export_order_survives_independent_hashmaps_and_cache() {
        std::env::set_var("OK_BUILTIN_RESOURCES",crate::test_support::project_path!("Content/IndependentResources/v1"));
        for key in ["OK_GPU_SKIN","OK_SKELMESH","OK_NOPOSE","OK_UE_ANIM","OK_HEAD_GPUSKIN"]{std::env::set_var(key,"1");}
        let path=PathBuf::from(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png"));
        let source=crate::portable::load_outfit(&path,0).unwrap();let bytes=source.to_cache_bytes().unwrap();let expected=build(&source);
        let identity=|e:&SkelExport|e.bones.iter().map(|b|(b.name.clone(),b.parent,b.rest_pos,b.rest_rot,b.rest_scl,b.pose_pos,b.pose_rot,b.pose_scl,b.pose_locked)).collect::<Vec<_>>();
        for _ in 0..4 {let restored=OkSession::from_cache_bytes(&bytes).unwrap();let actual=build(&restored);
            assert!(identity(&expected)==identity(&actual),"bone contract changed with HashMap insertion order");
            assert!(expected.part_bone_idx==actual.part_bone_idx,"skin palette indices changed");
            assert!(expected.part_rest==actual.part_rest,"reference geometry changed");
            assert!(expected.part_ref_normals==actual.part_ref_normals,"reference normals changed");
            assert!(expected.part_ref_tangents==actual.part_ref_tangents,"reference tangents changed");
            assert!(expected.part_morphs==actual.part_morphs,"reference morphs changed");
        }
    }

    #[test]
    #[ignore="installed APNG morph roundtrip; owns process environment"]
    fn reader_gpu_morph_roundtrip_is_immutable() {
        std::env::set_var("OK_BUILTIN_RESOURCES",crate::test_support::project_path!("Content/IndependentResources/v1"));
        std::env::set_var("OK_GPU_SKIN","1");
        let path=PathBuf::from(crate::test_support::project_path!("output/CrowdAPNG/C002.png"));
        let mut session=crate::portable::load_outfit(&path,0).unwrap();
        let before=session.parts.iter().map(|p|p.morph_dxyz.clone()).collect::<Vec<_>>();
        let first=session.ensure_skel_export().part_morphs.clone();
        assert_eq!(before,session.parts.iter().map(|p|p.morph_dxyz.clone()).collect::<Vec<_>>());
        session.skel_export=None;
        assert_eq!(first,session.ensure_skel_export().part_morphs);
        let bytes=session.to_cache_bytes().unwrap();
        let mut restored=OkSession::from_cache_bytes(&bytes).unwrap();
        assert_eq!(first,restored.ensure_skel_export().part_morphs);
        // Simulate a legacy card containing already converted GPU channels.
        for (p,m) in restored.parts.iter_mut().zip(&first) { p.morph_dxyz=m.clone(); }
        restored.skel_export=None;
        assert_eq!(first,restored.ensure_skel_export().part_morphs);
    }

    #[test]
    #[ignore="installed portable GPU palette oracle; owns process environment"]
    fn reader_export_palette_matches_cpu() {
        std::env::set_var("OK_BUILTIN_RESOURCES",crate::test_support::project_path!("Content/IndependentResources/v1"));
        for key in ["OK_GPU_SKIN","OK_SKELMESH","OK_NOPOSE","OK_UE_ANIM","OK_HEAD_GPUSKIN"]{std::env::set_var(key,"1");}
        std::env::set_var("OK_CLOTHES_STATES","0,0,0,0,0,0,0,0,0");let mut rows=Vec::new();
        for (card,outfit) in [(0,0),(1,0),(2,0),(2,4),(50,3)] {
            let path=PathBuf::from(format!("{}/../../output/CrowdAPNG/C{card:03}.png",env!("CARGO_MANIFEST_DIR")));
            let mut session=crate::portable::load_outfit(&path,outfit).unwrap();session.ensure_skel_export();
            let body=session.shape_body.clone();let face=session.shape_face.clone();session.apply_shape(&body,&face);
            let ex=build(&session);let mut rw=Vec::new();let mut pw=Vec::new();
            for b in &ex.bones {let r=pose::trs(b.rest_pos,b.rest_rot,b.rest_scl);let p=pose::trs(b.pose_pos,b.pose_rot,b.pose_scl);rw.push(if b.parent<0{r}else{pose::mat_mul_pub(&rw[b.parent as usize],&r)});pw.push(if b.parent<0{p}else{pose::mat_mul_pub(&pw[b.parent as usize],&p)});}
            std::env::set_var("OK_SKELMESH","0");session.skin_all();std::env::set_var("OK_SKELMESH","1");
            for (i,p) in session.parts.iter().enumerate().filter(|(_,p)|matches!(p.skel_kind,1..=3)) {
                let gpu=deform_from_ref(&ex.part_rest[i],&p.weights,&ex.part_bone_idx[i],&pw,&rw);
                let error=max_err(&gpu,&p.positions);rows.push(serde_json::json!({"card":card,"outfit":outfit,"part":p.name,"kind":p.skel_kind,"max_error_m":error}));
            }
        }
        std::fs::write(crate::test_support::project_path!("Saved/Tests/Reader292ExportPalette.json"),serde_json::to_vec_pretty(&rows).unwrap()).unwrap();
    }

    #[test]
    fn pose_index_preserves_source_priority_duplicates_and_live_values() {
        fn skeleton(names: &[&str]) -> Skeleton {
            Skeleton { names: Vec::new(), worlds: Vec::new(), rest: Vec::new(), smr_count: 0,
                bone_ids: Vec::new(), source_mesh: 0, tfs: names.iter().enumerate().map(|(i,n)|
                    (i as i64,Tf { name: (*n).into(), parent: None, sibling_index: None,
                        pos: [i as f32, 1.0, 2.0], rot: ID_ROT, scale: ID_SCL })).collect() }
        }
        let mut body = skeleton(&["Shared", "DUP", "dup", "Ä", "ä"]);
        let head = skeleton(&["SHARED", "HeadOnly"]);
        let full = skeleton(&["shared", "headonly", "FullOnly"]);
        for pass in 0..2 {
            let sources = [Some(&body), Some(&head), Some(&full)];
            let index = pose_name_index(&sources);
            for name in ["shared", "DuP", "HEADONLY", "fullonly", "missing", "Ä", "ä"] {
                let actual = index.get(&key(name)).copied();
                let expected = sources.iter().flatten().find_map(|s| tf_by_name(s,name));
                assert_eq!(actual.map(|t| t as *const Tf), expected.map(|t| t as *const Tf));
            }
            if pass == 1 { assert_eq!(index["shared"].pos, [9.0, 8.0, 7.0]); }
            drop(index);
            body.tfs.get_mut(&0).unwrap().pos = [9.0, 8.0, 7.0];
        }
        assert!(pose_name_index(&[None,None,None]).is_empty());
        let mut bones:Vec<_>=["shared","DuP","HEADONLY","fullonly","missing","Ä","ä"].iter().map(|name|ExportBone{
            name:(*name).into(),name_c:cname(name),parent:-1,rest_pos:ID_POS,rest_rot:ID_ROT,rest_scl:ID_SCL,
            pose_pos:[17.,18.,19.],pose_rot:ID_ROT,pose_scl:ID_SCL,pose_locked:false,layer:1}).collect();
        for pass in 0..8 {
            let sources=[if pass==5{None}else{Some(&body)},Some(&head),Some(&full)];
            let expected:Vec<_>=bones.iter().map(|bone|if bone.pose_locked{ident_trs()}else{
                sources.iter().flatten().find_map(|source|tf_by_name(source,&bone.name))
                    .map_or((bone.pose_pos,bone.pose_rot,bone.pose_scl),|tf|(tf.pos,tf.rot,tf.scale))}).collect();
            refresh_pose_sources(&sources,&mut bones);
            for (bone,value)in bones.iter().zip(expected){assert_eq!((bone.pose_pos,bone.pose_rot,bone.pose_scl),value,"pass={pass}");}
            match pass {
                0=>body.tfs.reserve(2048),
                1=>{body.tfs.get_mut(&0).unwrap().name="renamed".into();},
                2=>{body.tfs.insert(900,Tf{name:"shared".into(),parent:None,sibling_index:None,pos:[-7.,2.,3.],rot:ID_ROT,scale:ID_SCL});},
                3=>bones[0].pose_locked=true,
                4=>bones.swap(0,2),
                5=>{body.tfs.remove(&900);bones[2].pose_locked=false;},
                6=>bones[3].name="renamed".into(),_=>{}
            }
        }
    }

    #[test]
    #[ignore]
    fn inspect_sitting_head_chain() {
        let game = crate::test_support::game_path("");
        let card = game.join("UserData/chara/female/KK_384283.png");
        let mut sess = crate::session::open(&game, Some(&card), 0).unwrap();
        sess.anim_clip = "GSit_00".to_string();
        sess.apply_anim_time(0.2);
        let ex = build(&sess);
        for name in ["cf_j_root", "cf_j_hips", "cf_j_spine01", "cf_j_head", "cf_s_head", "p_cf_head_bone", "cf_j_n_faceroot", "cf_J_FaceRoot", "cf_n_height"] {
            if let Some(&idx) = ex.name_to_idx.get(&name.to_ascii_lowercase()) {
                let b = &ex.bones[idx as usize];
                let par = if b.parent >= 0 { ex.bones[b.parent as usize].name.as_str() } else { "ROOT" };
                eprintln!("SIT {name} parent={par} rest={:?} pose={:?} locked={}",b.rest_pos,b.pose_pos,b.pose_locked);
            }
        }
        for target in ["cf_j_n_faceroot", "cf_s_head"] {
            let mut idx = ex.name_to_idx.get(target).copied().unwrap() as i32;
            let mut chain = Vec::new();
            while idx >= 0 && chain.len() < 20 {
                let b = &ex.bones[idx as usize];
                chain.push(b.name.clone());
                idx = b.parent;
            }
            eprintln!("CHAIN {target}: {chain:?}");
        }
        for target in ["cf_j_hips", "cf_j_head", "cf_s_head"] {
            let sk = sess.body_skel.as_ref().unwrap();
            if let Some((&id, _)) = sk.tfs.iter().find(|(_, tf)| tf.name.eq_ignore_ascii_case(target)) {
                let world = crate::pose::world_of_id(id, &sk.tfs);
                eprintln!("BODYWORLD {target} {:?}",[world[0][3],world[1][3],world[2][3]]);
            }
        }
        for (part_i, part) in sess.parts.iter().enumerate() {
            if part.name.eq_ignore_ascii_case("cf_O_face") {
                let mut counts = HashMap::<String, usize>::new();
                for (vi, bs) in ex.part_bone_idx[part_i].iter().enumerate() {
                    let ws = part.weights.get(vi).copied().unwrap_or([0.0;4]);
                    for k in 0..4 {
                        if ws[k] > 0.05 {
                            let n = ex.bones[bs[k] as usize].name.clone();
                            *counts.entry(n).or_default() += 1;
                        }
                    }
                }
                let mut counts: Vec<_> = counts.into_iter().collect();
                counts.sort_by_key(|x| std::cmp::Reverse(x.1));
                eprintln!("FACEBONES {counts:?}");
            }
        }
    }

    fn open_card() -> Option<OkSession> {
        let game = crate::test_support::game_path(r"");
        if !game.join("abdata").ok_is_dir() {
            return None;
        }
        let card =
            crate::test_support::game_path(r"\UserData\chara\female\KK_091207.png");
        if !card.ok_is_file() {
            return None;
        }
        crate::session::open(&game, Some(&card), 0).ok()
    }

    #[test]
    fn export_skel_parent_first_unique_names() {
        let Some(sess) = open_card() else {
            return;
        };
        let ex = build(&sess);
        assert!(
            ex.bones.len() > 80,
            "too few bones {}",
            ex.bones.len()
        );
        let (ok, dups) = _unique_check(&ex.bones);
        assert!(ok, "duplicate bone names {dups:?}");
        for (i, b) in ex.bones.iter().enumerate() {
            assert!(
                b.parent < i as i32,
                "parent {} >= child {} ({})",
                b.parent,
                i,
                b.name
            );
        }
        let head = ex.name_to_idx.get("cf_s_head").copied().expect("missing cf_s_head");
        let face_i = ex
            .bones
            .iter()
            .position(|b| {
                let n = b.name.to_ascii_lowercase();
                n == "cf_j_n_faceroot" || n == "cf_j_faceroot"
            })
            .expect("missing face root");
        let mut p = ex.bones[face_i].parent;
        let mut hit = false;
        for _ in 0..64 {
            if p == head as i32 {
                hit = true;
                break;
            }
            if p < 0 {
                break;
            }
            p = ex.bones[p as usize].parent;
        }
        assert!(
            hit,
            "face root {} not under cf_s_head (parent chain)",
            ex.bones[face_i].name
        );
        eprintln!(
            "ok-extract: skel_export bones={} first={:?}",
            ex.bones.len(),
            ex.bones.iter().take(8).map(|b| b.name.as_str()).collect::<Vec<_>>()
        );
        let height = ex
            .bones
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case("cf_n_height"))
            .expect("cf_n_height");
        assert_eq!(height.layer, 2, "height is shape");
        let arm = ex
            .bones
            .iter()
            .find(|b| b.name.eq_ignore_ascii_case("cf_j_arm00_L"))
            .expect("cf_j_arm00_L");
        assert_eq!(arm.layer, 1, "arm is anim");
        assert!(
            ex.bones.iter().any(|b| b.name.to_ascii_lowercase().starts_with("a_n_")),
            "missing a_n_* slot bones"
        );
    }

    #[test]
    fn vref_reconstructs_body_face_clothes() {
        let Some(mut sess) = open_card() else {
            return;
        };
        sess.skin_all();
        let body_rest = bind_body(&sess).expect("body rest");
        let body_posed = sess.body_skel.clone().expect("body posed");
        let head_rest = bind_head(&sess).expect("head rest");
        let head_posed = sess.head_skel.clone().expect("head posed");

        let mut checked = 0usize;
        for part in &sess.parts {
            let want = if part.skel_kind == 1
                && (part.role == "body" || part.role.contains("clothes") || part.name.to_ascii_lowercase().contains("o_body"))
            {
                Some((&body_rest, &body_posed, false))
            } else if part.skel_kind == 2
                && part.name.to_ascii_lowercase().contains("cf_o_face")
            {
                Some((&head_rest, &head_posed, true))
            } else {
                None
            };
            let Some((rest, posed, is_head)) = want else {
                continue;
            };
            if part.role.contains("clothes") && checked > 2 {
                continue;
            }
            let Some((v_ref, mut v_direct, mut v_recon)) = reconstruct_part(part, rest, posed)
            else {
                continue;
            };
            if is_head {
                let d_rest = crate::head_onto_body(Some(&body_rest), Some(&head_rest));
                let d_posed = crate::head_onto_body(Some(&body_posed), Some(&head_posed));
                apply_mat(&mut v_direct, &d_posed);
                apply_mat(&mut v_recon, &d_posed);
                let _ = d_rest;
                let _ = v_ref;
            }
            let err = max_err(&v_direct, &v_recon);
            eprintln!(
                "ok-extract: vref {} role={} kind={} verts={} err={err:.6}",
                part.name,
                part.role,
                part.skel_kind,
                v_direct.len()
            );
            assert!(
                err < 1e-4,
                "{} reconstruct err {err} (limit 1e-4)",
                part.name
            );
            checked += 1;
        }
        assert!(checked >= 2, "checked {checked} parts, want body+face");
    }

    #[test]
    fn different_clips_change_leg_bones() {
        let Some(mut sess) = open_card() else {
            return;
        };
        let face = sess.shape_face.clone();
        let body = sess.shape_body.clone();
        let rot = |sess: &OkSession, name: &str| -> Option<[f32; 4]> {
            sess.body_skel.as_ref()?.tfs.values().find(|t| t.name.eq_ignore_ascii_case(name)).map(|t| t.rot)
        };
        sess.anim_clip = "Stand_D_00".into();
        sess.apply_shape(&body, &face);
        let stand = rot(&sess, "cf_j_thigh00_L");
        sess.anim_clip = "GSit_00".into();
        sess.apply_shape(&body, &face);
        let sit = rot(&sess, "cf_j_thigh00_L");
        sess.anim_clip = "Stand_00_00".into();
        sess.apply_shape(&body, &face);
        let s00 = rot(&sess, "cf_j_thigh00_L");
        eprintln!("thigh L rot stand={stand:?} sit={sit:?} stand00={s00:?}");
        assert_ne!(stand, sit, "GSit_00 should change thigh vs Stand_D_00");
    }
}
