//! In-memory extract session: rest mesh + keys + skeleton, no OBJ on disk.
#[allow(unused_imports)] use crate::gamefs::GamePath as _;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

// Experimental exporter is opt-in; the Unreal static library is unchanged.
#[cfg(feature = "three-export")]
#[path = "../../../three/exporter/src/export.rs"]
pub mod three_export;

#[cfg(test)]
#[path = "session_external_tests.rs"]
mod external_tests;
#[cfg(test)]
#[path = "session_animator_tests.rs"]
mod animator_tests;
#[cfg(test)]
#[path = "session_yure_tests.rs"]
mod yure_tests;
#[cfg(test)]
#[path = "session_pv_tests.rs"]
mod pv_tests;
#[cfg(test)]
#[path = "session_renderer_tests.rs"]
mod renderer_tests;

use crate::pose::Skeleton;
use crate::shape::{CorrectInfo, Keyframe};
use crate::unity::ExtractedMesh;

pub(crate) fn native_parallel_work<F,R>(work:F)->R where F:FnOnce()->R+Send,R:Send {
    // The card being opened goes with the work to the pool thread (mod_forward::CardScope is per thread): its emit
    // runs there and material.post_texture names the card.
    let card=crate::mod_forward::current_card();
    let work=move||{let _card=crate::mod_forward::CardScope::named(card);work()};
    // A card opening with its own pack: its own pool, whose threads read that pack (oklib::pack_parallel).
    if crate::oklib::pack_scope_here() { return crate::oklib::pack_parallel(work); }
    match native_pool(true) {Some(pool)=>pool.install(work),None=>work()}
}
/// Runs `f` once on every native worker thread (their per-thread caches), if the pool was started.
pub(crate) fn native_workers_broadcast(f:impl Fn()+Sync) {
    if let Some(pool)=native_pool(false) { pool.broadcast(|_|f()); }
}
/// Each accessory part's solve and cover push last frame (microseconds), by session and part: the order its next frame's
/// parts start in (update_dynamic_accessories_pass, longest first).
static ACC_COST:std::sync::LazyLock<std::sync::Mutex<HashMap<(u64,usize),u64>>>=std::sync::LazyLock::new(Default::default);
fn native_pool(start:bool)->Option<&'static rayon::ThreadPool> {
    static POOL:std::sync::OnceLock<Option<rayon::ThreadPool>>=std::sync::OnceLock::new();
    if !start { return POOL.get()?.as_ref(); }
    POOL.get_or_init(||{
        // Bound native work alongside Unreal's task workers. Nested accessory
        // jobs and the two independent actors share this same pool.
        let workers=std::env::var("OK_NATIVE_WORKERS").ok().and_then(|v|v.parse::<usize>().ok())
            .unwrap_or_else(||std::num::NonZeroUsize::new(crate::cpu_threads()).map_or(2,|n|{
                // Keep the established small-machine limit; larger machines
                // can overlap both roles without consuming every UE worker.
                let available=n.get();available.div_ceil(2).max(4).min(available).min(8)
            }));
        if !(1..=64).contains(&workers){return None;}
        rayon::ThreadPoolBuilder::new().num_threads(workers).thread_name(|i|format!("OKNativeWorker{i}")).build().ok()
    }).as_ref()
}

/// Read global renderer controls once per synchronous accessory pass. This
/// remains a live frame snapshot, not a process-wide cache: audit profiling and
/// diagnostic/renderer toggles continue to take effect on the next frame.
#[derive(Clone, Copy)]
pub(crate) struct AccessoryFramePolicy { profiling:bool, rigid_clothes:bool, parity:bool, optional_skin:bool,
    /// This garment's skirt is PhysX cloth (cloth_px): skinned without its DynamicBones, as rigid_clothes does.
    cloth_rigid:bool }
impl AccessoryFramePolicy {
    pub(crate) fn read()->Self {
        Self {
            profiling:std::env::var("OK_ANIM_PROFILE").ok().as_deref()==Some("1"),
            rigid_clothes:std::env::var("OK_NO_CLOTH_DYNAMICS").ok().as_deref()==Some("1"),
            cloth_rigid:false,
            parity:std::env::var("OK_ANIM_SKIN_PARITY").ok().as_deref()==Some("1"),
            optional_skin:std::env::var("OK_SMOOTH").ok().and_then(|v|v.parse::<usize>().ok()).unwrap_or(0)>0||
                ["OK_DQS","OK_DQSH","OK_RELAX","OK_DIAG","OK_SKINDIAG","OK_BONEDIAG"].iter().any(|key|std::env::var(key).is_ok()),
        }
    }
    pub(crate) fn supports_private_gpu(&self)->bool{!self.optional_skin}
    pub(crate) fn with_cloth_rigid(self,on:bool)->Self{Self{cloth_rigid:on,..self}}
}

/// Immutable, scoped to one solved body pose. Missing names are cached too;
/// private renderer fallback decisions still belong to effective_worlds.
struct AssignedWorldFrame { worlds:HashMap<String,Option<crate::pose::Mat4>> }

/// Which of her accessories a pass solves (OkSession::update_dynamic_accessories_pass).
#[derive(Clone,Copy)]
enum AccPass<'a> { All, Early(&'a [bool]), Late(&'a [bool]) }
impl AccPass<'_> {
    fn wants(&self,index:usize)->bool {
        match self { AccPass::All=>true, AccPass::Early(s)=>s.get(index).copied().unwrap_or(false), AccPass::Late(s)=>!s.get(index).copied().unwrap_or(false) }
    }
    fn early(&self)->bool {matches!(self,AccPass::Early(_))}
}
/// The body bones her body proxy for PhysX is made of (dbone::body_proxy_capsules).
const PROXY_BONES:[&str;16]=["cf_j_arm00_l","cf_j_forearm01_l","cf_j_hand_l","cf_j_thigh00_l","cf_j_leg01_l","cf_j_leg03_l",
    "cf_j_arm00_r","cf_j_forearm01_r","cf_j_hand_r","cf_j_thigh00_r","cf_j_leg01_r","cf_j_leg03_r","cf_j_spine01","cf_j_spine03","cf_j_neck","cf_j_head"];
impl AssignedWorldFrame {
    fn prepare(body:Option<&Skeleton>,parts:&[SessionPart],coordinated:bool)->Option<Self> {
        // Exact oracle passes, but normal-RHI ABA did not improve frame time.
        if std::env::var("OK_ASSIGNED_WORLD_FRAME").ok().as_deref()!=Some("1"){return None;}
        let body=body?;
        let mut requests=std::collections::HashSet::new();
        for runtime in parts.iter().filter_map(|p|p.runtime_accessory.as_ref())
            .filter(|r|r.copy_weights_body&&r.coordinated==coordinated) {
            let private=runtime.state.as_ref().map(|s|&s.skel).or(runtime.source.smr_skel.as_ref())?;
            for (name,id) in private.names.iter().zip(&private.bone_ids) {
                if runtime.implanted_bones.contains(id) {
                    if runtime.coordinated {requests.insert(crate::dbone::implant::rig::key(&runtime.clothes_component,*id));}
                } else {requests.insert(name.clone());}
            }
        }
        if requests.is_empty(){return None;}
        let names=crate::pose::rig_name_index(body,false);
        let mut ancestors=HashMap::new();
        let worlds=requests.into_iter().map(|name|{
            let world=names.get(&name).map(|id|crate::pose::world_of(*id,&body.tfs,&mut ancestors));
            (name,world)
        }).collect();
        Some(Self{worlds})
    }
}

fn authored_rig_bytes(skel: &Skeleton, bridges: &[(i64,String)]) -> Result<Vec<u8>, bincode::Error> {
    let mut transforms: Vec<_> = skel.tfs.iter().map(|(id,tf)| {
        // Implant.sync overwrites these TRS values from the validated body rig.
        // Their names/parents and bridge assignments remain source contracts.
        let trs=if bridges.iter().any(|(bridge,_)|bridge==id){None}else{Some((tf.pos,tf.rot,tf.scale))};
        (*id,&tf.name,tf.parent,tf.sibling_index,trs)
    }).collect();
    transforms.sort_unstable_by_key(|tf| tf.0);
    // worlds are evaluated state; rest and authored hierarchy are source data.
    bincode::serialize(&(&skel.names, &skel.rest, skel.smr_count, &skel.bone_ids, transforms))
}

/// Prefab-space renderer plus its own DynamicBone chain. Static card data is
/// cached; particle history is deliberately rebuilt when a session opens.
// Rest geometry is immutable while published. Pose/physics changes may mutate
// the rig, but replacing/extracting geometry must invalidate this cache. Clones
// own a new revision: a token never identifies another session by its address.
#[derive(Default)]
struct PrivateSourceValidation(std::sync::Mutex<Option<(usize, u64, bool)>>,
    #[cfg(test)] std::sync::atomic::AtomicUsize);
impl Clone for PrivateSourceValidation {
    fn clone(&self) -> Self { Self::default() }
}
static PRIVATE_SOURCE_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct AccessoryRuntime {
    source: ExtractedMesh,
    #[serde(skip)]
    source_validation: PrivateSourceValidation,
    parent_key: String,
    local_placement: crate::pose::Mat4,
    /// **挂到另一个饰品的骨（`okAp`）时，父饰品那个挂点的世界变换。**
    ///
    /// `None` ＝ 这个饰品挂在身体／头的骨上（既有那条路，**一个字都没动**）。
    /// `Some` 只会由每帧那段循序前置设上去，而循序段跑在并行段**之後**
    /// ⇒ 设上去的那个值是父饰品**解算後**的（它的动态骨已经动过 `bone`）。
    #[serde(skip)]
    ext_parent_world: Option<crate::pose::Mat4>,
    /// AssignedWeightsAndSetBounds replaces only exact matching SMR slots.
    /// The remaining slots skin against the surviving private prefab rig.
    copy_weights_body: bool,
    implants_active: bool,
    #[serde(serialize_with="crate::ordered::set")]
    implanted_bones: std::collections::HashSet<i64>,
    body_bridges: Vec<(i64,String)>,
    clothes_component: String,
    coordinated: bool,
    #[serde(serialize_with="crate::ordered::set")]
    removed_accessory_bones: std::collections::HashSet<i64>,
    #[serde(skip)]
    collider_flags: Option<crate::dbone::game_colliders::Flags>,
    #[serde(skip)]
    state: Option<crate::dbone::AttachedDynamicSet>,
}

/// An accessory runtime keeps only geometry and rig data: the SessionPart already owns every image and material, so
/// duplicating them in the cache wastes many MB.
fn drop_part_images(source: &mut ExtractedMesh) {
    source.obj.clear();
    source.mat = None;
    source.shader_extra_textures.clear();
    source.texture_png = None;
    source.color_mask_png = None;
    source.alpha_mask_png = None;
    source.detail_mask_png = None;
    source.line_mask_png = None;
    source.normal_map_png = None;
    source.normal_mask_png = None;
    source.hair_gloss_png = None;
}

/// **为什么这个网格没能成为 runtime 饰品。**
///
/// 「刚性」不是一个选择，是 `from_placed_source` 回 `None` 的结果 ——
/// 而 (a) 的两条做法（走 runtime 那条／每帧重烘焙）要由**这个原因**决定，不是由偏好决定
/// （**两条实作之间的选择由「那个分支为什么被选中」决定，而那是一个读数，不是一个偏好**）。
/// `OK_ACCNONE=1` 打开。
fn acc_none(mesh: &str, why: &str) {
    if std::env::var("OK_ACCNONE").is_err() { return }
    // **两边都要有**：UE 里只有注册的 callback 进得了 log，而 CLI 里只有 stderr 看得到。
    // （2026-12-11 这一个教训收了两次：先是「大声报」用 `eprintln!` 在 UE 里一声都没有，
    // 接着这支诊断用 `ffi_log` 在 CLI 里一声都没有。⇒ **诊断要在你打算读它的那个行程里有效。**）
    crate::ffi::ffi_log(0, &format!("accNone mesh={mesh} why={why}"));
    eprintln!("ok-extract: accNone mesh={mesh} why={why}");
}
impl AccessoryRuntime {
    /// The part's own rig: bones implanted on hers, its DynamicBone components.
    #[cfg(test)]
    pub(crate) fn rig_size(&self)->(usize,usize){(if self.implants_active{self.implanted_bones.len()}else{0},self.dynamic_probe().0)}
    /// Diagnostics: (deferred DynamicBone components on the source, live particles (pos, prev)) when simulated.
    #[cfg(test)]
    pub(crate) fn dynamic_probe(&self)->(usize,Option<Vec<([f32;3],[f32;3])>>){
        (self.source.deferred_dbones.as_ref().map_or(0,|d|d.len()),self.state.as_ref().map(|s|s.particle_snapshot()))
    }
    pub(crate) fn from_head_local_hair(raw:&ExtractedMesh,head_world:&crate::pose::Mat4)->Option<Self> {
        Self::from_placed_source(raw,raw.smr_skel.as_ref(),"cf_s_head",head_world,*head_world,true)
    }
    pub(crate) fn replace_source(&mut self, source: ExtractedMesh) {
        self.source = source;
        self.source_validation = PrivateSourceValidation::default();
    }
    /// O(vertices) only for a new source/palette layout. The source is borrowed
    /// for this call; callers must copy it before any subsequent session edit.
    pub(crate) fn private_source_revision(&self, palette_count: usize) -> Option<u64> {
        let mut cached = self.source_validation.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((count, revision, valid)) = *cached {
            if count == palette_count { return valid.then_some(revision); }
        }
        let mesh = &self.source;
        #[cfg(test)]
        self.source_validation.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let n = mesh.rest_positions.len();
        let valid = n > 0 && n <= i32::MAX as usize && (2..=65535).contains(&palette_count)
            && mesh.weights.len() == n && mesh.bone_idx.len() == n
            && mesh.rest_positions.iter().flatten().all(|v| v.is_finite())
            && mesh.rest_normals.iter().flatten().all(|v| v.is_finite())
            && mesh.tangents.iter().flatten().all(|v| v.is_finite())
            && mesh.weights.iter().zip(&mesh.bone_idx).all(|(weights, bones)|
                weights.iter().all(|w| w.is_finite()) && weights.iter().zip(bones)
                    .all(|(w,b)| w.abs() < 1e-6 || (*b as usize) < palette_count - 1));
        let revision = PRIVATE_SOURCE_REVISION.fetch_update(std::sync::atomic::Ordering::Relaxed,
            std::sync::atomic::Ordering::Relaxed, |v| v.checked_add(1)).expect("source revision exhausted");
        *cached = Some((palette_count, revision, valid));
        valid.then_some(revision)
    }
    #[cfg(test)]
    pub(crate) fn dynamic_state_for_test(&self)->Option<&crate::dbone::AttachedDynamicSet>{self.state.as_ref()}
    pub(crate) fn source_mesh(&self) -> &ExtractedMesh { &self.source }
    /// The garment's own bones grafted onto the body rig (its DynamicBone chains, run by the body-level clothes set).
    pub(crate) fn implanted_bones(&self) -> &std::collections::HashSet<i64> { &self.implanted_bones }
    /// The anchor an accessory hangs on (a_n_elbo_L, ...; empty for clothes). Only cloth_px describe_cards reads it.
    #[cfg(test)]
    pub(crate) fn parent_key(&self) -> &str { &self.parent_key }
    // Coordinated implanted clothes use the solved shared clothes rig.
    pub(crate) fn editor_bind_source(&self,body:&Skeleton)->Option<(&ExtractedMesh,Vec<crate::pose::Mat4>)>{
        let mut policy=AccessoryFramePolicy::read();policy.rigid_clothes=true;
        let parent=self.private_skin_parent_key().and_then(|key|crate::bone_world(Some(body),None,key)).unwrap_or_else(crate::pose::ident);
        let(mesh,mut matrices,post)=self.export_skin_stages_for_parent(Some(body),policy,parent)?;
        for matrix in &mut matrices{*matrix=crate::pose::mat_mul_pub(&post,matrix);}Some((mesh,matrices))
    }
    pub(crate) fn skin_body<'a>(&self, body:Option<&'a Skeleton>, clothes:Option<&'a Skeleton>)->Option<&'a Skeleton> {
        if self.coordinated {clothes.or(body)} else {body}
    }
    pub(crate) fn gpu_stream_policy_supported(&self)->bool { !AccessoryFramePolicy::read().optional_skin }
    // Ownership concerns immutable streams/layout, not this frame's matrices.
    // Stage reads still validate current affine matrices before GPU publication.
    pub(crate) fn current_private_source_revision(&self)->Option<u64>{
        let policy=AccessoryFramePolicy::read();if policy.optional_skin{return None;}
        let rigid=self.copy_weights_body&&policy.rigid_clothes;
        if !rigid&&self.state.is_none()&&self.source.deferred_dbones.as_ref().is_some_and(|d|!d.is_empty()){return None;}
        let private=if let Some(state)=self.state.as_ref().filter(|_|!rigid){&state.skel}else{self.source.smr_skel.as_ref()?};
        let count=if !self.source.bind_poses.is_empty(){self.source.bind_poses.len().min(private.worlds.len())}else{private.worlds.len().min(private.rest.len())};
        if count==0{return None;}self.private_source_revision(count+1)
    }
    pub(crate) fn clothes_component(&self) -> &str { &self.clothes_component }
    /// Authored private rig in skin (`bone_idx`) order and the body bone it
    /// hangs from. Exporters remap it onto the shared skeleton by name.
    pub(crate) fn private_rig(&self) -> Option<(&Skeleton, &str)> {
        self.source.smr_skel.as_ref().map(|rig| (rig, self.parent_key.as_str()))
    }
    pub(crate) fn fbx_slot_skeleton(
        &self,
        body: Option<&Skeleton>,
        head: Option<&Skeleton>,
    ) -> Option<(&Skeleton, Vec<crate::pose::Mat4>, &str, bool)> {
        let parent = match self.private_skin_parent_key() {
            Some(key) => crate::bone_world(body, head, key).unwrap_or_else(crate::pose::ident),
            None => crate::pose::ident(),
        };
        let placement = crate::pose::mat_mul_pub(&parent, &self.local_placement);
        let (private, correction) = if let Some(state) = self.state.as_ref() {
            (&state.skel, state.placement_correction())
        } else {
            (self.source.smr_skel.as_ref()?, placement)
        };
        let worlds: Vec<crate::pose::Mat4> = if self.copy_weights_body {
            self.effective_worlds(private, &correction, body, false, None, None)
                .into_owned()
        } else {
            private
                .worlds
                .iter()
                .map(|w| crate::pose::mat_mul_pub(&correction, w))
                .collect()
        };
        Some((private, worlds, self.parent_key.as_str(), self.copy_weights_body))
    }
    pub(crate) fn skin_contract(&self) -> Result<Vec<u8>, bincode::Error> {
        let mut implanted: Vec<_> = self.implanted_bones.iter().copied().collect();
        let mut removed: Vec<_> = self.removed_accessory_bones.iter().copied().collect();
        implanted.sort_unstable(); removed.sort_unstable();
        let rig=self.source.smr_skel.as_ref().map(|rig|authored_rig_bytes(rig,&self.body_bridges)).transpose()?;
        bincode::serialize(&(rig, &self.parent_key, &self.local_placement,
            self.copy_weights_body, self.implants_active, implanted, &self.body_bridges,
            &self.clothes_component, self.coordinated, removed))
    }
    pub(crate) fn from_source(
        raw: &ExtractedMesh,
        part_skel: Option<&Skeleton>,
        parent_key: &str,
        locals: &[crate::pose::Mat4; 2],
        parent_world: &crate::pose::Mat4,
    ) -> Option<Self> {
        // A SkinnedMeshRenderer still evaluates its private bone palette when
        // it has no DynamicBone component. Falling back to a baked rigid mesh
        // loses the authored tangent basis and stretches scaled accessories.
        if let Some(skel) = crate::accessory_skeleton_with_moves(raw, part_skel, locals) {
            let mut source = raw.clone(); source.smr_skel = Some(skel);
            Self::from_placed_source(&source, part_skel, parent_key, parent_world, *parent_world, true)
        } else {
            Self::from_placed_source(raw, part_skel, parent_key, parent_world,
                crate::accessory_placement_matrix(raw, parent_world, part_skel, locals), true)
        }
    }

    pub(crate) fn from_assigned_accessory(raw:&ExtractedMesh,part_skel:Option<&Skeleton>,parent_key:&str,
        locals:&[crate::pose::Mat4;2],parent_world:&crate::pose::Mat4,armature_root:i64)->Option<Self> {
        let mut runtime=Self::from_source(raw,part_skel,parent_key,locals,parent_world)?;
        let private=runtime.source.smr_skel.as_ref()?;
        if !private.tfs.contains_key(&armature_root) {return None;}
        runtime.removed_accessory_bones=crate::pose::subtree_ids_pub(armature_root,&private.tfs).into_iter().collect();
        runtime.copy_weights_body=true;
        // ChaAccessoryClothes destroys the private Armature after assignment.
        runtime.source.deferred_dbones=Some(Default::default());runtime.state=None;
        Some(runtime)
    }

    pub(crate) fn from_hair_source(raw: &ExtractedMesh, part_skel: Option<&Skeleton>, parent_world: &crate::pose::Mat4) -> Option<Self> {
        // ChangeHair uses copyWeights=0: SetParent(HairParent, false), keeping
        // the prefab's local root and private bone hierarchy, including mods.
        Self::from_placed_source(raw, part_skel, "cf_J_FaceUp_ty", parent_world, *parent_world, true)
    }

    pub(crate) fn from_clothes_source(raw: &ExtractedMesh, part_skel: Option<&Skeleton>, body: &Skeleton,
        copy_dynamic: bool, component_name: &str, parent_world: Option<&crate::pose::Mat4>, implant_enabled: bool) -> Option<Self> {
        if !raw.uses_skin_renderer() || raw.weights.is_empty() { return None; }
        let mut rig = raw.smr_skel.as_ref().or(part_skel)?.clone();
        crate::dbone::implant::rename_prefab_root(&mut rig,component_name);
        let implants_active = implant_enabled && !raw.bone_implants.is_empty();
        let (implanted_bones,body_bridges)=if implants_active {
            crate::dbone::implant::prepare(&mut rig,body,&raw.bone_implants,parent_world)
        } else {Default::default()};
        let skel = &rig;
        // OK_CLOTHBONES=<mesh name part>: the garment's bones, how many vertices each carries (and where they are at
        // rest), whether the body has it and where the body bone is.
        if std::env::var("OK_CLOTHBONES").is_ok_and(|filter| raw.name.to_ascii_lowercase().contains(&filter.to_ascii_lowercase())) {
            // The mesh bone indices name raw.bone_names (its renderer's bones), not the rig.
            let mut count = vec![(0usize, [0f32; 3]); raw.bone_names.len()];
            let rest = if raw.rest_positions.len() == raw.weights.len() { &raw.rest_positions } else { &raw.positions };
            for ((b, w), p) in raw.bone_idx.iter().zip(&raw.weights).zip(rest) {
                let k = (0..4).max_by(|&x, &y| w[x].total_cmp(&w[y])).unwrap_or(0);
                if let Some(c) = count.get_mut(b[k] as usize) { c.0 += 1; for a in 0..3 { c.1[a] += p[a]; } }
            }
            for (i, n) in raw.bone_names.iter().enumerate() {
                let (c, s) = count[i];
                let m = s.map(|v| v / c.max(1) as f32);
                let at = body.world_tf(n).map(|w| format!("[{:.3},{:.3},{:.3}]", w[0][3], w[1][3], w[2][3])).unwrap_or_default();
                let bind = raw.bind_poses.get(i).map(|b| { let w = crate::pose::mat_inv_pub(b); format!("[{:.3},{:.3},{:.3}]", w[0][3], w[1][3], w[2][3]) }).unwrap_or_default();
                // bind: the bone's rest position by the mesh's own bind pose (it should be at that bone).
                eprintln!("ok-extract: CLOTHBONES {} [{i}] {n} verts={c} mean=[{:.3},{:.3},{:.3}] body={at} bind={bind}", raw.name, m[0], m[1], m[2]);
            }
        }
        let mut owned = raw.deferred_dbones.clone().unwrap_or_default()
            .private_clothes(skel, body, copy_dynamic, component_name);
        if implants_active {owned.add_implanted_colliders(&raw.bone_implants,&implanted_bones);}
        // AssignedWeightsAndSetBounds matches body Transform names, including
        // helpers outside the body's SMR palette. Keep the clothes' authored
        // slots/binds even when there are no private dynamics. Flattening these
        // slots onto the nearest SMR ancestor loses helper offsets (skirt bones).
        // (without the images from_placed_source drops: it copies this source again)
        let mut source = raw.clone(); drop_part_images(&mut source); source.deferred_dbones = Some(owned); source.bone_names=rig.names.clone(); source.smr_skel=Some(rig);
        let identity = crate::pose::ident();
        let mut runtime = Self::from_placed_source(&source, part_skel, "", &identity,
            if implants_active {identity} else {parent_world.copied().unwrap_or(identity)}, true)?;
        runtime.copy_weights_body = true;
        runtime.implants_active=implants_active; runtime.implanted_bones=implanted_bones; runtime.body_bridges=body_bridges;
        runtime.clothes_component=component_name.into();
        Some(runtime)
    }

    pub(crate) fn coordinate_clothes(&mut self) {
        if self.copy_weights_body && self.implants_active {
            self.coordinated=true; self.state=None;
            self.source.deferred_dbones=Some(Default::default());
        }
    }

    fn from_placed_source(raw: &ExtractedMesh, part_skel: Option<&Skeleton>, parent_key: &str,
        parent_world: &crate::pose::Mat4, placement: crate::pose::Mat4, allow_rigid: bool) -> Option<Self> {
        if !raw.uses_skin_renderer() { acc_none(&raw.name, "not-a-skinned-mesh-renderer"); return None; }
        let mut source = raw.clone();
        let Some(mut skel) = source.smr_skel.clone().or_else(|| part_skel.cloned()) else { acc_none(&raw.name, "no-private-rig (neither smr_skel nor part_skel)"); return None };
        let dbones = source.deferred_dbones.clone().unwrap_or_default().for_skeleton(&skel);
        if (!allow_rigid && dbones.is_empty()) || source.weights.is_empty() {
            acc_none(&raw.name, if source.weights.is_empty() { "no-skin-weights" } else { "no-dynamic-bones (and rigid not allowed)" });
            return None; }
        if !source.bone_names.is_empty() && skel.names != source.bone_names { skel.set_bone_order(&source.bone_names); }
        let local_placement = crate::pose::mat_mul_pub(
            &crate::pose::mat_inv_pub(parent_world), &placement);
        // Warm up only after the live socket ancestry and character colliders
        // have been supplied by update_render, not under an approximate TRS.
        let mut state = crate::dbone::AttachedDynamicSet::new_unsettled(&dbones, &skel, &placement);
        if !dbones.is_empty() && state.is_none() { acc_none(&raw.name, "dynamic-bone-state-failed"); return None; }
        if let Some(state) = state.as_mut() { state.classify_chains(parent_key, &source.name); }
        drop_part_images(&mut source);
        source.smr_skel = Some(skel);
        source.deferred_dbones = Some(dbones);
        source.rest_positions = source.positions.clone();
        source.rest_normals = source.normals.clone();
        Some(Self { source, source_validation: Default::default(), parent_key: parent_key.into(), local_placement, ext_parent_world: None, copy_weights_body: false,
            implants_active:false,implanted_bones:Default::default(),body_bridges:Vec::new(),
            clothes_component:String::new(),coordinated:false,removed_accessory_bones:Default::default(),
            state, collider_flags: None })
    }

    pub(crate) fn update(&mut self, body: Option<&Skeleton>, head: Option<&Skeleton>, native: &crate::dbone::BodyColliderSet,
        flags: crate::dbone::game_colliders::Flags, dt: f32)
        -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>)>
    {
        self.update_render(body,head,native,flags,dt).map(|(p,n,_)|(p,n))
    }

    pub(crate) fn update_render(&mut self, body: Option<&Skeleton>, head: Option<&Skeleton>, native: &crate::dbone::BodyColliderSet,
        flags: crate::dbone::game_colliders::Flags, dt: f32)
        -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32;4]>)>
    {
        self.update_render_impl(body, head, native, flags, dt, true, None,AccessoryFramePolicy::read(),None)
    }

    fn update_palette_pose(&mut self, body: Option<&Skeleton>, head: Option<&Skeleton>, native: &crate::dbone::BodyColliderSet,
        flags: crate::dbone::game_colliders::Flags, dt: f32)
    {
        let _ = self.update_render_impl(body, head, native, flags, dt, false, None,AccessoryFramePolicy::read(),None);
    }

    fn update_render_impl(&mut self, body: Option<&Skeleton>, head: Option<&Skeleton>, native: &crate::dbone::BodyColliderSet,
        flags: crate::dbone::game_colliders::Flags, dt: f32, emit_geometry: bool, prepared:Option<&crate::dbone::CharacterColliderFrame>,policy:AccessoryFramePolicy,assigned:Option<&AssignedWorldFrame>)
        -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32;4]>)>
    {
        // Clothes are parented to objTop, outside the animated cf_j_root.
        // **锚放在顶点生产这一步上**（2026-12-11 协调者那一问）：
        // 前一个锚放在「写挂接点」那条分支上、它响了，而画出来的没动
        // ⇒ **一个响了的锚只排除一半** ⇒ 这个锚答的是「这个部件有没有经过顶点生产」。
        if std::env::var("OK_OKAP_TRACE").is_ok() {
            crate::ffi::ffi_log(0, &format!("okAp vtx name={} ext={} emit={}",
                self.source.name, self.ext_parent_world.is_some() as u8, emit_geometry as u8));
        }
        let profiling=policy.profiling;
        let phase_start=std::time::Instant::now();
        let sync_trace=crate::native_profile::Scope::new(8);
        // **挂到别的饰品那一格的真正入口**（2026-12-11 二分出来的）：
        // 下面两条 early return（`deferred_dbones` 是 None、或 `dbones.is_empty()`）
        // 直接拿 `placement` 去蒙皮 ⇒ **顶点位置由这一行决定**，
        // 而我原本那两道接缝在动态骨那一段（再往下），**这个部件永远到不了**
        // ⇒ 实机读到「两支接缝各 0 次」就是这个。
        // ⇒ 所以挂点**要在这里进到那次解算里**，不是事後套一个变换。
        // **挂到别的饰品那一格的真正入口。**下面两条 early return 直接拿 `placement`
        // 去蒙皮 ⇒ **顶点位置由这一行决定**，而它原本只查身体＋头。
        //
        // 2026-12-11 第一次这样改，读数说「子没动、父掉了 23.7 cm」⇒ 当成回归退掉了；
        // **而那是读错了是谁** —— UE 的 `Parts` 比 Rust 的 `parts` 少一个 head，
        // 从那之後整段差 1 ⇒ 我读的「父」其实是子。对齐之後重读才放回来。
        let parent = match &self.ext_parent_world {
            Some(w) => *w,
            None => if self.copy_weights_body && self.parent_key.is_empty() { crate::pose::ident() }
                else { crate::bone_world(body, head, &self.parent_key)? },
        };
        let placement = crate::pose::mat_mul_pub(&parent, &self.local_placement);
        // KKS_Colliders updates ordinary collider references/freeze axis in
        // place; it does not restart all hair/skirt particle chains. The live
        // state below rebinds its collider set for the new scene every frame.
        self.collider_flags = Some(flags);
        if let Some(body)=body {
            if let Some(skel)=&mut self.source.smr_skel {crate::dbone::implant::sync(skel,body,&self.body_bridges);}
            if let Some(state)=&mut self.state {crate::dbone::implant::sync(&mut state.skel,body,&self.body_bridges);}
        }
        let dbones = self.source.deferred_dbones.as_ref()?;
        // Gameplay bake policy: retain authored private bindings and animated
        // body assignment, but do not integrate clothing spring particles.
        if (self.copy_weights_body && policy.rigid_clothes) || policy.cloth_rigid {
            self.state=None;
            if !emit_geometry {return None;}
            return self.skin_palette_with_policy(self.source.smr_skel.as_ref()?, &placement, body,policy,assigned);
        }
        let synced=phase_start.elapsed();
        drop(sync_trace);
        if dbones.is_empty() {
            if !emit_geometry { return None; }
            return self.skin_palette_with_policy(self.source.smr_skel.as_ref()?, &placement, body,policy,assigned);
        }
        let physics_trace=crate::native_profile::Scope::new(9);
        let attachment_chain=if self.copy_weights_body {None}
            else if let Some(w)=&self.ext_parent_world {crate::placement::ext_accessory_chain(w,&self.local_placement)}
            else {crate::attachment_transform_chain(body,head,&self.parent_key,&self.local_placement)};
        // 另一支的同一个问题（上一支读到 0 次）。连 `copy_weights_body` 一起印：
        // 它为真时**整条链被跳过**，那也是一种「带着挂点却没用上」。
        if self.ext_parent_world.is_some() && std::env::var("OK_OKAP_TRACE").is_ok() {
            crate::ffi::ffi_log(0, &format!("okAp render-impl ext=1 copy_body={} chain={:?} dbones={}",
                self.copy_weights_body, attachment_chain.as_ref().map(|c| c.len()), dbones.len()));
        }
        // A state built from a placement alone (from_placed_source: hair under cf_J_FaceUp_ty, head-local hair) has no
        // attachment ancestry; once the live chain is known it could never be bound (length mismatch), every update
        // returned no geometry and the hair stayed in its local frame at the origin (card reader T-pose). Rebuild it
        // on the chain, as a first update would.
        if let (Some(state),Some(chain))=(&self.state,&attachment_chain) {if state.attachment_len()!=chain.len(){self.state=None;}}
        if self.state.is_none() {
            let skel = self.source.smr_skel.as_ref()?;
            self.state = if let Some(chain)=&attachment_chain {
                crate::dbone::AttachedDynamicSet::new_unsettled_with_chain(dbones,skel,chain)
            } else {crate::dbone::AttachedDynamicSet::new_unsettled(dbones, skel, &placement)};
            if let Some(state) = &mut self.state {
                state.set_mesh_radii(&self.source);
                state.classify_chains(&self.parent_key, &self.source.name);
                if let Some(frame)=prepared {state.configure_prepared_character_colliders(frame);}
                else if let Some(body) = body { state.configure_character_colliders(body, native, flags); }
                for _ in 0..240 { state.step(1.0 / 60.0); }
                if let Ok(path) = std::env::var("OK_PX_CHAINS") {
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) { let _ = write!(f, "accessory {}\n{}", self.parent_key, state.describe_chains()); }
                }
            }
        } else if let Some(state) = &mut self.state {
            // The solver reads current Tf locals and publishes worlds at its
            // end. Collider rebinding below also reads Tf directly. Preserve
            // immediate publication for queries without a valid following step.
            let step_follows=dt.is_finite()&&dt>0.;
            if let Some(chain)=&attachment_chain {if !state.set_attachment_chain_for_step(chain,step_follows){return None;}}
            else if !state.set_placement_for_step(&placement,step_follows) { return None; }
        }
        if let Some(state) = &mut self.state {
            if let Some(frame)=prepared {state.configure_prepared_character_colliders(frame);}
            else if let Some(body) = body { state.configure_character_colliders(body, native, flags); }
            if dt > 0.0 {let _trace=crate::native_profile::Scope::new(10);state.step(dt);}
        }
        drop(physics_trace);
        if profiling {eprintln!("OK animation attachment name={} sync_ms={:.3} physics_ms={:.3}",self.source.name,synced.as_secs_f64()*1000.,(phase_start.elapsed()-synced).as_secs_f64()*1000.);}
        // Shared assets are skinned by Unreal from export_skin_palette. Keep
        // identical private rig/particle state, without cloning textures and
        // baking CPU positions that the shared player never consumes.
        if !emit_geometry { return None; }
        let state = self.state.as_ref()?;
        let correction = state.placement_correction();
        self.skin_palette_with_policy(&state.skel, &correction, body,policy,assigned)
    }

    /// `update_render_impl` for a renderer of a prefab another renderer already solved this frame (same socket, same
    /// simulated bones): the game runs the prefab's DynamicBones once for all its renderers. Places the rig as a step
    /// would, takes the leader's solved bone locals and skins. None in the outer option: not followable (no settled
    /// state, changed attachment), solve on its own instead.
    fn update_render_follow(&mut self, body: Option<&Skeleton>, head: Option<&Skeleton>, flags: crate::dbone::game_colliders::Flags,
        emit_geometry: bool, ids:&[i64], locals:&[([f32;3],[f32;4])], policy:AccessoryFramePolicy, assigned:Option<&AssignedWorldFrame>)
        -> Option<Option<(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32;4]>)>>
    {
        if self.state.is_none() || self.copy_weights_body {return None;}
        // 挂在另一个饰品的骨上时，父是**那个饰品解算後的挂点**，不是身体／头的骨。
        let parent = match &self.ext_parent_world { Some(w) => *w,
            None => crate::bone_world(body, head, &self.parent_key)? };
        let placement = crate::pose::mat_mul_pub(&parent, &self.local_placement);
        self.collider_flags = Some(flags);
        if let Some(body)=body {
            if let Some(skel)=&mut self.source.smr_skel {crate::dbone::implant::sync(skel,body,&self.body_bridges);}
            if let Some(state)=&mut self.state {crate::dbone::implant::sync(&mut state.skel,body,&self.body_bridges);}
        }
        let attachment_chain=match &self.ext_parent_world {
            Some(w)=>crate::placement::ext_accessory_chain(w,&self.local_placement),
            None=>crate::attachment_transform_chain(body,head,&self.parent_key,&self.local_placement)};
        // **二分那条「画的路吃不吃挂点」**：这里有一道长度闸（下面那行），
        // 而我那条扩展链是 2 个 `Tf` —— **长度对不上就整支 return，挂点静默失效**。
        // 同管线（`ffi_log` ＋ 同一个环境变数），而活性锚是「有 ext 就一定印」。
        if self.ext_parent_world.is_some() && std::env::var("OK_OKAP_TRACE").is_ok() {
            crate::ffi::ffi_log(0, &format!("okAp render ext=1 chain={:?} state_len={:?}",
                attachment_chain.as_ref().map(|c| c.len()),
                self.state.as_ref().map(|s| s.attachment_len())));
        }
        let state=self.state.as_mut()?;
        if let Some(chain)=&attachment_chain {if state.attachment_len()!=chain.len()||!state.set_attachment_chain_for_step(chain,true){return None;}}
        else if !state.set_placement_for_step(&placement,true) {return None;}
        state.take_particle_locals(ids,locals);
        if !emit_geometry {return Some(None);}
        let state=self.state.as_ref()?;
        let correction=state.placement_correction();
        Some(self.skin_palette_with_policy(&state.skel,&correction,body,policy,assigned))
    }

    // Both the native renderer and independent animation exporter must use
    // precisely the same AssignedWeights/implant/destroyed-slot decisions.
    fn effective_worlds<'a>(&self, private: &'a Skeleton, correction: &crate::pose::Mat4, body: Option<&Skeleton>,parity:bool,assigned:Option<&AssignedWorldFrame>,body_names:Option<&HashMap<String,i64>>) -> std::borrow::Cow<'a,[crate::pose::Mat4]> {
        if self.copy_weights_body {
            let mut names=None;
            let mut cache=std::collections::HashMap::new();
            let mut max_error=0.0f32;
            let mut body_world=|name:&str| {
                let body=body?;
                let prepared=assigned.and_then(|frame|frame.worlds.get(name));
                let world=if let Some(world)=prepared {(*world)?} else {
                    let id=if let Some(index)=body_names{*index.get(name)?}else{
                        let index=names.get_or_insert_with(||crate::pose::rig_name_index(body,false));*index.get(name)?
                    };crate::pose::world_of(id,&body.tfs,&mut cache)
                };
                if parity&&prepared.is_some(){
                    let index=crate::pose::rig_name_index(body,false);
                    let reference=crate::pose::world_of(*index.get(name)?,&body.tfs,&mut cache);
                    assert_eq!(world,reference,"assigned frame differs from exact legacy world: {name}");
                }
                if parity {if let Some(reference)=crate::dbone::implant::world_exact(body,name) {for (a,b) in world.iter().flatten().zip(reference.iter().flatten()) {max_error=max_error.max((a-b).abs());}}}Some(world)
            };
            // Keep the original SMR slot order and bind poses. Distinct slots
            // may reference one shared bone but carry different bind matrices.
            let mut worlds = private.worlds.clone();
            for ((name, id), world) in private.names.iter().zip(&private.bone_ids).zip(&mut worlds) {
                *world = if self.implanted_bones.contains(id) {
                    if self.coordinated {
                        body_world(&crate::dbone::implant::rig::key(&self.clothes_component,*id))
                            .unwrap_or_else(||crate::pose::mat_mul_pub(correction,world))
                    } else {crate::pose::mat_mul_pub(correction,world)}
                }
                    else {body_world(name)
                    .unwrap_or_else(|| if self.implants_active || self.removed_accessory_bones.contains(id) || crate::dbone::DBoneSet::removed_clothes_transform(private, *id) {
                        // Game BakeMesh: a destroyed SMR bone slot contributes
                        // identity before its bind pose, not its former Transform.
                        crate::pose::ident()
                    } else { crate::pose::mat_mul_pub(correction, world) })};
            }
            if parity {eprintln!("OK animation world parity valid={} max_abs={max_error:.9}",i32::from(max_error<=1e-6));}
            std::borrow::Cow::Owned(worlds)
        } else {
            std::borrow::Cow::Borrowed(&private.worlds)
        }
    }

    /// Its DynamicBone state (the GPU rig exports the chains; None: no simulated bones).
    pub(crate) fn dynamic_state(&self) -> Option<&crate::dbone::AttachedDynamicSet> { self.state.as_ref() }
    pub(crate) fn dynamic_state_mut(&mut self) -> Option<&mut crate::dbone::AttachedDynamicSet> { self.state.as_mut() }
    /// The body bone each palette matrix follows, by name (export_skin_palette order), for an accessory skinned onto the
    /// body (copy_weights_body); None for one with its own rig. A coordinated implanted bone follows the clothes set's
    /// bone of that key (true), as effective_worlds reads it; any other implanted bone's name is its private one.
    pub(crate) fn body_palette_names(&self) -> Option<Vec<(String,bool)>> {
        if !self.copy_weights_body {return None;}
        let rigid_clothes=AccessoryFramePolicy::read().rigid_clothes;
        let private=match self.state.as_ref().filter(|_|!rigid_clothes){Some(state)=>&state.skel,None=>self.source.smr_skel.as_ref()?};
        Some(private.names.iter().zip(&private.bone_ids).map(|(name,id)|
            if self.implanted_bones.contains(id)&&self.coordinated {(crate::dbone::implant::rig::key(&self.clothes_component,*id),true)} else {(name.clone(),false)}).collect())
    }

    pub(crate) fn export_skin_palette(&self, body:Option<&Skeleton>, head:Option<&Skeleton>) -> Option<(&ExtractedMesh,Vec<crate::pose::Mat4>)> {
        let (mesh,mut matrices,correction)=self.export_skin_stages(body,head)?;
        // Staged consumers always receive an explicit identity fallback. The
        // legacy flattened ABI retains its original conditional fallback/count.
        matrices.pop();
        if !self.copy_weights_body {for skin in &mut matrices {*skin=crate::pose::mat_mul_pub(&correction,skin);}}
        if mesh.weights.iter().any(|w|w.iter().sum::<f32>()<=1e-5){
            matrices.push(if self.copy_weights_body{crate::pose::ident()}else{correction});
        }
        Some((mesh,matrices))
    }

    /// Native stream order: skin/normalize, then placement/rot_normal. Keeping
    /// the stages separate preserves collapsed-direction fallback semantics.
    pub(crate) fn export_skin_stages(&self, body:Option<&Skeleton>, head:Option<&Skeleton>) -> Option<(&ExtractedMesh,Vec<crate::pose::Mat4>,crate::pose::Mat4)> {
        self.export_skin_stages_for_frame(body,head,AccessoryFramePolicy::read())
    }
    pub(crate) fn export_skin_stages_for_frame(&self, body:Option<&Skeleton>, head:Option<&Skeleton>,policy:AccessoryFramePolicy) -> Option<(&ExtractedMesh,Vec<crate::pose::Mat4>,crate::pose::Mat4)> {
        let parent=match self.private_skin_parent_key(){Some(key)=>crate::bone_world(body,head,key)?,None=>crate::pose::ident()};
        self.export_skin_stages_for_parent(body,policy,parent)
    }

    pub(crate) fn private_skin_parent_key(&self)->Option<&str> {
        if self.copy_weights_body && self.parent_key.is_empty(){None}else{Some(&self.parent_key)}
    }

    /// Parent matrices are immutable within one read-only palette batch. The
    /// caller still resolves missing parents through the original bone lookup.
    pub(crate) fn export_skin_stages_for_parent(&self,body:Option<&Skeleton>,policy:AccessoryFramePolicy,parent:crate::pose::Mat4) -> Option<(&ExtractedMesh,Vec<crate::pose::Mat4>,crate::pose::Mat4)> {
        self.export_skin_stages_for_parent_indexed(body,policy,parent,None)
    }
    pub(crate) fn export_skin_stages_for_parent_indexed(&self,body:Option<&Skeleton>,policy:AccessoryFramePolicy,parent:crate::pose::Mat4,body_names:Option<&HashMap<String,i64>>) -> Option<(&ExtractedMesh,Vec<crate::pose::Mat4>,crate::pose::Mat4)> {
        let rigid_clothes=self.copy_weights_body && policy.rigid_clothes;
        if !rigid_clothes && self.state.is_none() && self.source.deferred_dbones.as_ref().is_some_and(|d|!d.is_empty()){return None;}
        let placement=crate::pose::mat_mul_pub(&parent,&self.local_placement);
        let (private,correction)=if let Some(state)=self.state.as_ref().filter(|_|!rigid_clothes) {(&state.skel,state.placement_correction())}
            else{(self.source.smr_skel.as_ref()?,placement)};
        let palette=self.effective_worlds(private,&correction,body,policy.parity,None,body_names);
        let count=if !self.source.bind_poses.is_empty(){self.source.bind_poses.len().min(palette.len())}
            else{palette.len().min(private.rest.len())};
        if count==0{return None;}
        let binds=if self.source.bind_poses.len()>=count{std::borrow::Cow::Borrowed(&self.source.bind_poses[..count])}
            else{std::borrow::Cow::Owned(crate::pose::binds_from_rest(&private.rest[..count]))};
        let mut matrices=Vec::with_capacity(count+1);
        matrices.extend(palette[..count].iter().zip(binds.iter()).map(|(world,bind)|crate::pose::mat_mul_pub(world,bind)));
        matrices.push(crate::pose::ident());
        Some((&self.source,matrices,if self.copy_weights_body{crate::pose::ident()}else{correction}))
    }

    /// Geometry-only consumption of the pose already solved by Animator / LateUpdate.
    /// No collider preparation, attachment rebind, or particle state mutation.
    fn render_solved(&self, body:Option<&Skeleton>,head:Option<&Skeleton>,policy:AccessoryFramePolicy,assigned:Option<&AssignedWorldFrame>)
        -> Option<(Vec<[f32;3]>,Vec<[f32;3]>,Vec<[f32;4]>)> {
        let rigid_clothes=(self.copy_weights_body && policy.rigid_clothes)||policy.cloth_rigid;
        // Match export_skin_palette: an unsupported/uninitialized spring rig
        // must not silently fall back to a different authored palette.
        if !rigid_clothes&&self.state.is_none()&&self.source.deferred_dbones.as_ref().is_some_and(|d|!d.is_empty()){return None;}
        let (private,correction)=if let Some(state)=self.state.as_ref().filter(|_|!rigid_clothes){(&state.skel,state.placement_correction())}
            else{
                let parent=if self.copy_weights_body&&self.parent_key.is_empty(){crate::pose::ident()}
                    else{crate::bone_world(body,head,&self.parent_key)?};
                (self.source.smr_skel.as_ref()?,crate::pose::mat_mul_pub(&parent,&self.local_placement))
            };
        self.skin_palette_with_policy(private,&correction,body,policy,assigned)
    }

    #[cfg(test)]
    fn skin_palette(&self,private:&Skeleton,correction:&crate::pose::Mat4,body:Option<&Skeleton>)
        -> Option<(Vec<[f32;3]>,Vec<[f32;3]>,Vec<[f32;4]>)> {
        self.skin_palette_with_policy(private,correction,body,AccessoryFramePolicy::read(),None)
    }

    fn skin_palette_with_policy(&self, private: &Skeleton, correction: &crate::pose::Mat4, body: Option<&Skeleton>,policy:AccessoryFramePolicy,assigned:Option<&AssignedWorldFrame>)
        -> Option<(Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<[f32;4]>)> {
        let profiling=policy.profiling;let start=std::time::Instant::now();
        let prep_trace=crate::native_profile::Scope::new(11);
        let worlds=self.effective_worlds(private,correction,body,policy.parity,assigned,None);
        let count=if !self.source.bind_poses.is_empty(){self.source.bind_poses.len().min(worlds.len())}else{worlds.len().min(private.rest.len())};
        if count==0||self.source.weights.is_empty(){return None;}
        let binds=if self.source.bind_poses.len()>=count{self.source.bind_poses[..count].to_vec()}else{crate::pose::binds_from_rest(&private.rest[..count])};
        let prepared=start.elapsed();
        drop(prep_trace);
        // Optional skinning policies retain their original mutable path. Normal
        // native LBS reads immutable source buffers without cloning the mesh/rig.
        let optional=policy.optional_skin;
        let skin_trace=crate::native_profile::Scope::new(12);
        let (mut positions,mut normals,mut tangents)=if optional {
          let mut mesh = ExtractedMesh {
            name:self.source.name.clone(),positions:self.source.positions.clone(),
            normals:self.source.normals.clone(),rest_positions:self.source.rest_positions.clone(),
            rest_normals:self.source.rest_normals.clone(),weights:self.source.weights.clone(),
            bone_idx:self.source.bone_idx.clone(),bind_poses:self.source.bind_poses.clone(),
            indices:self.source.indices.clone(),..Default::default()
        };
          let mut palette=private.clone();palette.worlds=worlds.to_vec();
          if !crate::skin_mesh_geometry(&mut mesh,&palette){return None;}
          let tangents=crate::pose::skin_tangents(&self.source,&worlds[..count],&binds);(mesh.positions,mesh.normals,tangents)
        } else {
          let rest=if self.source.rest_normals.len()==self.source.normals.len(){&self.source.rest_normals}else{&self.source.normals};
          crate::pose::skin_streams(&self.source,rest,&worlds[..count],&binds)?
        };
        let skinned=start.elapsed();
        drop(skin_trace);
        let _correction_trace=crate::native_profile::Scope::new(13);
        if policy.parity {
            let mut palette=private.clone();palette.worlds=worlds.to_vec();
            let mut oracle=self.source.clone();let valid=crate::skin_mesh_geometry(&mut oracle,&palette)&&oracle.positions==positions&&oracle.normals==normals;
            assert!(valid,"borrowed native skin buffers differ from legacy geometry");
            eprintln!("OK animation skin parity valid={} vertices={}",i32::from(valid),positions.len());
        }
        if !self.copy_weights_body {
            crate::pose::apply_mat(&mut positions, correction);
            for normal in &mut normals { *normal = crate::pose::rot_normal(correction, *normal); }
        }
        if !self.copy_weights_body {for t in &mut tangents {
            let d=crate::pose::rot_normal(correction,[t[0],t[1],t[2]]);t[..3].copy_from_slice(&d);
        }}
        if profiling {eprintln!("OK animation skin name={} prep_ms={:.3} skin_ms={:.3} rest_ms={:.3}",self.source.name,prepared.as_secs_f64()*1000.,(skinned-prepared).as_secs_f64()*1000.,(start.elapsed()-skinned).as_secs_f64()*1000.);}
        Some((positions,normals,tangents))
    }

    fn reset(&mut self) { self.state = None; }
    #[cfg(test)]
    pub(crate) fn reset_swing(&mut self) { self.reset(); }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ItemDrawMaterial {
    pub color_count: u8,
    pub colors: [[f32; 4]; 4],
    pub color_mask: Option<Vec<u8>>,
    pub color_mask_st: [f32; 4],
}

fn validate_part_origin(property:&str)->Result<(),String>{
    if property.is_empty()||property.len()>4096||property.contains('\0') {return Err("invalid part origin".into());}
    Ok(())
}

#[derive(Clone)]
#[allow(dead_code)]
pub struct SessionPart {
    /// Exact card property which emitted this renderer; names and mesh hashes are not slot identities.
    pub(crate) source_property: Option<String>,
    pub(crate) source_renderer_names: Vec<String>,
    pub runtime_textures: std::collections::BTreeMap<String, [i32; 5]>,
    /// Resolved material data for source-program renderers (not role/card heuristics).
    pub source_material: Option<crate::unity::MeshMaterial>,
    pub shader_textures: std::collections::BTreeMap<String, Vec<u8>>,
    pub role: String,
    pub name: String,
    /// Source GameObject visibility; inactive targets retain their FBS data.
    pub render_visible: bool,
    /// A garment that draws the body's own material (`copy_body_material`): the body's live edits are its too.
    pub(crate) draws_body: bool,
    /// Where it has her hair's colours (`live_hair`).
    pub(crate) dye: Option<crate::live_hair::Dye>,
    /// Draw order among parts drawing the very same surface (0 first), from `assign_draw_layers`; not stored in
    /// snapshots: recomputed whenever a session is built or its parts change.
    pub draw_layer: u16,
    /// Head main_clothes_item keeps draw colours separate from MainTex.
    pub item_draw: Option<ItemDrawMaterial>,
    pub(crate) eye_draw: Option<crate::eye_gaze::EyeDraw>,
    pub rest_positions: Vec<[f32; 3]>,
    pub positions: Vec<[f32; 3]>,
    pub rest_normals: Vec<[f32; 3]>,
    pub rest_tangents: Vec<[f32; 4]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub uv2: Vec<[f32; 2]>,
    pub uv3: Vec<[f32; 2]>,
    pub uv4: Vec<[f32; 2]>,
    pub vertex_colors: Vec<[u8; 4]>,
    pub overtex_png: Option<Vec<u8>>,
    pub overcolor: [f32; 4],
    pub overtex2_png: Option<Vec<u8>>,
    pub overcolor2: [f32; 4],
    pub nip_size: f32,
    pub nip_specular: f32,
    pub nip_toggle: f32,
    pub tex1_mask: f32,
    pub texcoord2_st: [f32; 4],
    pub texcoord3_st: [f32; 4],
    pub shadow_color: [f32; 4],
    pub line_color: [f32; 4],
    pub source_outline_enabled: bool,
    pub shadow_extend: f32,
    pub shadow_extend_another: f32,
    pub main_tex_st: [f32; 4],
    pub alpha_mask_st: [f32; 4],
    pub normal_map_st: [f32; 4],
    pub normal_detail_st: [f32; 4],
    pub normal_mask_st: [f32; 4],
    pub detail_mask_st: [f32; 4],
    pub line_mask_st: [f32; 4],
    pub normal_detail_scale: f32,
    pub face_normal: f32,
    pub face_shadow: f32,
    /// Koikano/main_skin chooses its line/diffuse tail with this material toggle.
    pub line_tex_on: f32,
    /// Koikano/main_skin Outline scales its extrusion by this material property.
    pub skin_line_width: f32,
    pub hair_gloss_st: [f32; 4],
    pub spec_height: f32,
    pub specular_power: f32,
    pub specular_power_nail: f32,
    pub specular_color: [f32; 4],
    pub no_tex_specular: f32,
    pub metallic: f32,
    pub smoothness: f32,
    /// 1 main_hair, 2 main_opaque, 3 main_clothes, 4 studio primitive,
    /// 5 main_skin, 6 IBL_Shader_alpha, 7 head skin, 8 glasses,
    /// 9 native MainItemPlus, 10 Koikano hair_main_sun; 0 other.
    pub shader_kind: u8,
    pub indices: Vec<u32>,
    pub weights: Vec<[f32; 4]>,
    pub bone_idx: Vec<[u16; 4]>,
    pub bind_poses: Vec<crate::pose::Mat4>,
    pub png: Option<Vec<u8>>,
    pub alpha_mask: Option<Vec<u8>>,
    pub hair_gloss: Option<Vec<u8>>,
    pub detail_mask: Option<Vec<u8>>,
    pub line_mask: Option<Vec<u8>>,
    pub normal_map: Option<Vec<u8>>,
    pub normal_detail: Option<Vec<u8>>,
    pub normal_mask: Option<Vec<u8>>,
    pub blend: String,
    pub unlit: bool,
    pub parent_bone: Option<String>,
    pub rigid_follow_bone: Option<String>,
    /// **换父之前**那根跟随骨（`okAp` 的 retarget 会覆盖 `rigid_follow_bone`）。
    /// **「搬过去」要用它**：子相对旧父的 offset，就是它该相对新父保持的那个 offset。
    pub(crate) rigid_follow_orig: Option<String>,
    pub(crate) runtime_accessory: Option<AccessoryRuntime>,
    pub mouth_patterns: Vec<(i32, i32)>,
    pub eye_patterns: Vec<(i32, i32)>,
    pub eyebrow_patterns: Vec<(i32, i32)>,
    /// Weights already baked into the draw mesh, in percent. Runtime FBS
    /// subtracts this baseline once before adding the desired controller state.
    pub face_baseline_weights: Vec<f32>,
    pub face_default_rates: [f32; 2],
    pub face_runtime_settings: [f32; 12],
    pub(crate) iris_runtime: Option<crate::eye_gaze::IrisRuntime>,
    /// 0 none, 1 body, 2 head
    pub skel_kind: u8,
    pub role_c: std::ffi::CString,
    pub name_c: std::ffi::CString,
    pub blend_c: std::ffi::CString,
    pub parent_c: std::ffi::CString,
    pub rigid_follow_c: std::ffi::CString,
    pub blend_shapes: Vec<(std::ffi::CString, Vec<(u32, [f32; 3])>)>,
    pub morph_idx: Vec<Vec<u32>>,
    pub morph_dxyz: Vec<Vec<f32>>,
}

/// The albedo a studio-alpha material draws: its pass multiplies the sampled alpha by `_alpha`. Accessories with the
/// Shader Forge shader already have it baked into their texture (`color_accessory_meshes`); hair and xukmi's
/// "…StudioAlphaPlus" copies did not, so a 0.6 hair-shadow overlay drew as solid dark patches on the forehead.
fn studio_alpha_texture(role: &str, mesh: &ExtractedMesh) -> Option<Vec<u8>> {
    let png = mesh.texture_png.as_ref()?;
    let Some(mat) = mesh.mat.as_ref() else { return Some(png.clone()) };
    let baked = role.contains("acc") && mat.shader.to_ascii_lowercase().contains("main_item_studio_alpha");
    let alpha = mat.float("_alpha").unwrap_or(1.0);
    let out = if baked || alpha >= 1.0 || !crate::shader_family(&mat.shader).contains("main_item_studio_alpha") { png.clone() }
        else { crate::unity::scale_png_alpha(png, alpha.max(0.0)).unwrap_or_else(|| png.clone()) };
    // AlphaToMask On, from the material's own shader or the shader_states.json catalog (still that shader: its state
    // key; KKS's own main_item_studio_alpha has it too): under the game's 8x MSAA a texel covers round(alpha x 8) of
    // the samples (alpha_to_coverage_png). 83572034_p1's moon (H_enry's main_item_studio_alpha) has alpha 0.17 over
    // the dark side: drawn blended it showed a dim blue full moon where Studio has a crescent. Cutting below half alpha
    // instead lost 83283571_p1's soft light beams (ビーム・扇, alpha 0.3..0.5), which Studio shows.
    // Only where the pass outputs the texture's alpha (main_item_studio_alpha: o0.w = _MainTex.a · _alpha); the opaque
    // main_item_studio carries the same AlphaToMask with alpha 1, and its texture alpha is a mask of its own (cutting
    // it turned 83572034_p1's piston caps solid white).
    let own_state = mat.float("_OKShaderState") == Some(crate::unity::shader_state_key(&mat.shader) as f32);
    if own_state && crate::shader_family(&mat.shader).contains("main_item_studio_alpha") && mat.float("_OKShaderAlphaToMask").is_some_and(|v| v > 0.5) {
        return crate::unity::alpha_to_coverage_png(&out).or(Some(out));
    }
    Some(out)
}

impl SessionPart {
    /// `ChaCopyBodyMaterial.CopyMaterial`: this renderer draws `ChaControl.customMatBody` (the body's material with its
    /// textures, overlays and draw settings) with `_alpha_a`/`_alpha_b` at 0, so the body's clothes alpha mask never
    /// clips it, and `customRenderQueue` when it lies in 0..=5000. The renderer keeps its own mesh.
    pub(crate) fn copy_body_material(&mut self, body: &SessionPart, custom_render_queue: i32) {
        let mut mat = body.source_material.clone();
        if let Some(m) = mat.as_mut() {
            m.floats.insert("_alpha_a".into(), 0.);
            m.floats.insert("_alpha_b".into(), 0.);
            if (0..=5000).contains(&custom_render_queue) { m.render_queue = custom_render_queue as _; }
        }
        self.source_material = mat;
        self.draws_body = true;
        self.runtime_textures = body.runtime_textures.clone();
        self.shader_textures = body.shader_textures.clone();
        self.shader_textures.remove("_AlphaMask");
        self.alpha_mask = None;
        self.item_draw = None;
        self.overtex_png = body.overtex_png.clone();
        self.overcolor = body.overcolor;
        self.overtex2_png = body.overtex2_png.clone();
        self.overcolor2 = body.overcolor2;
        self.nip_size = body.nip_size;
        self.nip_specular = body.nip_specular;
        self.nip_toggle = body.nip_toggle;
        self.tex1_mask = body.tex1_mask;
        self.texcoord2_st = body.texcoord2_st;
        self.texcoord3_st = body.texcoord3_st;
        self.shadow_color = body.shadow_color;
        self.line_color = body.line_color;
        self.source_outline_enabled = body.source_outline_enabled;
        self.shadow_extend = body.shadow_extend;
        self.shadow_extend_another = body.shadow_extend_another;
        self.main_tex_st = body.main_tex_st;
        self.alpha_mask_st = body.alpha_mask_st;
        self.normal_map_st = body.normal_map_st;
        self.normal_detail_st = body.normal_detail_st;
        self.normal_mask_st = body.normal_mask_st;
        self.detail_mask_st = body.detail_mask_st;
        self.line_mask_st = body.line_mask_st;
        self.normal_detail_scale = body.normal_detail_scale;
        self.face_normal = body.face_normal;
        self.face_shadow = body.face_shadow;
        self.line_tex_on = body.line_tex_on;
        self.skin_line_width = body.skin_line_width;
        self.hair_gloss_st = body.hair_gloss_st;
        self.spec_height = body.spec_height;
        self.specular_power = body.specular_power;
        self.specular_power_nail = body.specular_power_nail;
        self.specular_color = body.specular_color;
        self.no_tex_specular = body.no_tex_specular;
        self.metallic = body.metallic;
        self.smoothness = body.smoothness;
        self.shader_kind = body.shader_kind;
        self.png = body.png.clone();
        self.hair_gloss = body.hair_gloss.clone();
        self.detail_mask = body.detail_mask.clone();
        self.line_mask = body.line_mask.clone();
        self.normal_map = body.normal_map.clone();
        self.normal_detail = body.normal_detail.clone();
        self.normal_mask = body.normal_mask.clone();
        self.blend = body.blend.clone();
        self.blend_c = std::ffi::CString::new(self.blend.clone()).unwrap_or_default();
        self.unlit = body.unlit;
    }

    /// Native face overlays are already customized in source_material. Legacy
    /// body overlay fields retain neutral defaults on old face snapshots.
    /// Resolve at the view boundary so existing portable cards are corrected too.
    pub(crate) fn draw_overlay_color(&self, slot:usize)->[f32;4] {
        let (key,fallback)=if slot==0{("_overcolor1",self.overcolor)}else{("_overcolor2",self.overcolor2)};
        if self.role=="head" && matches!(self.shader_kind,5|7) {
            self.source_material.as_ref().and_then(|m|m.color(key)).unwrap_or(fallback)
        }else{fallback}
    }
    pub fn from_mesh(role: &str, mesh: &ExtractedMesh, blend: &str, unlit: bool) -> Self {
        let rest = if mesh.rest_positions.len() == mesh.positions.len() {
            mesh.rest_positions.clone()
        } else {
            mesh.positions.clone()
        };
        let rest_n = if mesh.rest_normals.len() == mesh.normals.len() {
            mesh.rest_normals.clone()
        } else {
            mesh.normals.clone()
        };
        let is_forge_opaque = mesh.mat.as_ref().is_some_and(|m| {
            let s = m.shader.to_ascii_lowercase();
            s.contains("main_opaque") || matches!(s.as_str(), "kkussitem" | "kkuss" | "kkusshair")
                || (m.shader.is_empty() && role.starts_with("clothes")
                    && m.slot("_Texture3").is_some())
        });
        let hair_shader_name = mesh.mat.as_ref().map(|m| m.shader.to_ascii_lowercase()).unwrap_or_default();
        let is_hair_shader = crate::is_native_hair_shader(&hair_shader_name) || (hair_shader_name.is_empty() && mesh.hair_shader_hint);
        let is_hair_front = hair_shader_name.contains("main_hair_front") || hair_shader_name=="koikano/hair_main_sun_front";
        // `OK_HAIR_PREDICATE=1`: the same instrument as in `push::push_meshes`, but here. Every part
        // crosses this function, body and head included, while `push_meshes` never sees those two
        // (they are emitted from the head/body path) -- so the push-side log alone has a denominator
        // that leaves out exactly the roles a hair shader on a non-hair part would be worst on.
        if crate::push::hair_predicate_log() {
            crate::profile::line(format!("ok-extract: hair predicate stage=session role={role} name={} shader={} native_hair={} hint={} decided_hair={is_hair_shader}",
                mesh.name, if hair_shader_name.is_empty() { "(empty)" } else { hair_shader_name.as_str() },
                crate::is_native_hair_shader(&hair_shader_name), mesh.hair_shader_hint));
        }
        // Studio items (Shader Forge/main_item_studio and _alpha) mix their three colours, and the Studio patterns,
        // through the ColorMask like the game. The light effects (_add) have no ColorMask: texture times colour, added.
        // A Studio item part, also after Material Editor gave it another shader (okmodel_view: _OKStudioItemColors).
        let is_studio_item = hair_shader_name.contains("main_item_studio") && !hair_shader_name.contains("_add")
            || mesh.mat.as_ref().and_then(|m| m.float("_OKStudioItemColors")).is_some_and(|v| v > 0.5);
        // A library prefab's Koikano/main_clothes_item kept live (okmodel_view: _OKItemColors), all four colours.
        let live_item_colors = mesh.mat.as_ref().and_then(|m| m.float("_OKItemColors")).is_some_and(|v| v > 0.5);
        // `OK_STKEYS=1`: for every `_ST` field below, whether the material actually carried the four per-axis
        // keys. Those fields are built with `unwrap_or([1.0, 1.0, 0.0, 0.0])`, so an identity value cannot be
        // told apart from an absent key -- and identity is exactly what a reader concludes "the card authored
        // no tiling" from. A parse (or a lookup) that fails must not hand back a value that reads as a pass.
        // The decision UE makes still comes from `P.Values`' own `<Name>_x..w` through
        // `KKRuntimeSharedMaterial.cpp:362`, not from these fields; this line is about what we can honestly
        // say when we report them.
        if crate::profile::var("OK_STKEYS").is_ok() {
            let present = |base: &str| -> String {
                let axes = ["x", "y", "z", "w"];
                let found: Vec<&str> = axes.iter().copied()
                    .filter(|a| mesh.mat.as_ref().and_then(|m| m.float(&format!("{base}_{a}"))).is_some())
                    .collect();
                format!("{base}={}/4{}", found.len(), if found.is_empty() { " (all defaulted)" } else { "" })
            };
            crate::profile::line(format!(
                "OKSTKEYS role={role} name={} {} {} {} {} {} {} {}",
                mesh.name,
                present("_MainTex_ST"), present("_AlphaMask_ST"), present("_NormalMap_ST"),
                present("_NormalMapDetail_ST"), present("_NormalMask_ST"), present("_DetailMask_ST"),
                present("_LineMask_ST")));
        }
        Self {
            source_property: None,
            draw_layer: 0,
            source_renderer_names: mesh.renderer_names.clone(),
            runtime_textures: {
                let mut runtime = mesh.runtime_textures.clone();
                if crate::material_editor::maker_renderer_defaults_requested() {
                    if let Some(skinned) = mesh.renderer_skinned {
                        for renderer in &mesh.renderer_names {
                            runtime.entry(crate::material_editor::maker_renderer_defaults_key(renderer))
                                .or_insert([-1, -1, -1, -1, i32::from(skinned)]);
                        }
                    }
                }
                runtime
            },
            source_material: {
                let mut material=mesh.mat.clone();
                if let Some(mat)=material.as_mut().filter(|m|m.shader.eq_ignore_ascii_case("Shader Forge/main_alpha")) {
                    // Proven alpha=1 permits the native SrcAlpha pass to use
                    // UE's depth-writing opaque path without changing blending.
                    // A pure function of the two textures and the two switches, decoded for every open of every
                    // outfit before (~0.2–0.3 s a card conversion): kept by content (png_transform_cache).
                    let verdict=native_alpha_verdict(mesh);
                    let (opaque,mixed)=(verdict.as_deref()==Some(&[1,0][..]),verdict.as_deref()==Some(&[0,1][..]));
                    mat.floats.insert("_OKNativeAlphaOpaque".into(),if opaque {1.}else{0.});
                    if mixed { mat.floats.insert("_OKNativeAlphaDepth".into(),1.); }
                }
                // Material Editor gave it another shader after its state was recorded: that shader's state
                // (its depth write above all, which the renderer's draw-order test needs).
                if let Some(mat)=material.as_mut() { crate::shader_states::complete_swapped(mat); }
                material
            },
            shader_textures: {
                let mut textures=mesh.shader_extra_textures.clone();
                if mesh.mat.as_ref().is_some_and(|m|matches!(m.shader.to_ascii_lowercase().as_str(),"xukmi/mainitemplus"|"shader forge/main_item"|"shader forge/main_alpha"|"shader forge/main_opaque")) {
                    for (name,png) in [("_MainTex",&mesh.texture_png),("_ColorMask",&mesh.color_mask_png),
                        ("_AlphaMask",&mesh.alpha_mask_png),("_DetailMask",&mesh.detail_mask_png),
                        ("_LineMask",&mesh.line_mask_png),("_NormalMap",&mesh.normal_map_png)] {
                        if let Some(png)=png {textures.insert(name.into(),png.clone());}
                    }
                    // Exact MainOpaque has a white ShaderLab MainTex default.
                    // Keep its native path selected even for a null binding.
                    if mesh.mat.as_ref().is_some_and(|m|m.shader.eq_ignore_ascii_case("Shader Forge/main_opaque"))
                        && !textures.contains_key("_MainTex") {
                        if let Some(png)=crate::unity::solid_png([1.;4],1,1) {textures.insert("_MainTex".into(),png);}
                    }
                } else if mesh.mat.as_ref().is_some_and(|m| matches!(m.shader.to_ascii_lowercase().as_str(),
                    "koikano/main_clothes_item_glasses" | "shader forge/toon_glasses_lod0")) {
                    // The exact draw consumes native texture / Color4 separately.
                    textures.retain(|name, _| matches!(name.as_str(), "_MainTex" | "_GlassRamp" | "_NormalMap"));
                } else if mesh.mat.as_ref().is_some_and(|m| m.shader == "Shader Forge/main_StandardMDK_studio") {
                    // MDK reads emission regardless of Standard's _EMISSION
                    // keyword, and its normal slot is _BumpMap.
                    textures.retain(|name, _| matches!(name.as_str(), "_BumpMap" | "_ParallaxMap" | "_MetallicGlossMap" | "_EmissionMap" | "_OKLightmap" | "_OKLightmapDirection" | "_OKReflection"));
                } else if mesh.mat.as_ref().is_some_and(|m| m.shader == "StylizedWater/Desktop" || m.shader.starts_with("Lux Water/")) {
                    // Drawn by the renderer's own water graph (AKKPreviewActor): its normals, mask and reflection cube atlas.
                    textures.retain(|name, _| matches!(name.as_str(), "_Normals" | "_BumpMap" | "_Shadermap" | "_Reflection" | "_OKLightmap" | "_OKLightmapDirection"));
                } else if is_hair_shader {
                    textures.retain(|name, _| name == "_AnotherRamp");
                } else if role == "head" && matches!(hair_shader_name.as_str(), "koikano/main_skin" | "shader forge/main_skin" | "xukmi/skinplus") {
                    // The face's liquid (ChaControl siruLv `_liquidface`) samples its region mask and pattern.
                    textures.retain(|name, _| matches!(name.as_str(), "_overtex1" | "_overtex2" | "_overtex3" | "_liquidmask" | "_Texture2" | "_Texture3"));
                } else {
                    // Unity Standard-family emission (keyword _EMISSION): the map is kept, the renderer adds _EmissionColor x map.
                    let emits=mesh.mat.as_ref().is_some_and(|m|m.keywords.iter().any(|k|k=="_EMISSION"));
                    // A baked lightmap (`_OKLightmap`, okmodel_view::bake_lightmap) is kept for any shader.
                    // An eye set's pupil expression (`_expression`, eye_set::expression_png) too.
                    // A Studio map stage effect (`_OKStageEffect`, unity::stage_effect_kind) keeps its colour and mask textures.
                    // A Standard material's metallic map (keyword _METALLICGLOSSMAP: metallic and smoothness of its lightmap
                    // and reflection terms) and its baked reflection probe atlas (`_OKReflection`,
                    // okmodel_view::assign_reflection_probes). A sky dome's cube atlas (`_OKSkyCube`, unity: Skybox/Cubemap).
                    let stage=mesh.mat.as_ref().is_some_and(|m|m.floats.contains_key("_OKStageEffect"));
                    let metal_map=mesh.mat.as_ref().is_some_and(|m|m.keywords.iter().any(|k|k=="_METALLICGLOSSMAP"));
                    let standard_normal=mesh.mat.as_ref().is_some_and(|m|m.shader.starts_with("Standard")&&m.keywords.iter().any(|k|k=="_NORMALMAP"));
                    let is_kkuss=crate::is_kkuss_shader(&hair_shader_name);
                    let is_kkuts=crate::is_kkuts_shader(&hair_shader_name);
                    // The character shaders' liquid (ChaControl siruLv, the H scene's semen) samples its region mask
                    // `_liquidmask`, pattern `_Texture2` and (Forge) normal `_Texture3`: kept so the skin and clothes show it.
                    textures.retain(|name,_|name=="_DetailAlbedoMap" || (standard_normal && name=="_BumpMap") || (emits && name=="_EmissionMap") || (metal_map && name=="_MetallicGlossMap") || name=="_OKLightmap" || name=="_OKLightmapDirection" || name=="_OKReflection" || name=="_OKSkyCube" || name=="_expression"
                        || matches!(name.as_str(),"_liquidmask"|"_Texture2"|"_Texture3")
                        || (is_kkuss && (matches!(name.as_str(),"_NormalMapDetail"|"_AnotherRamp"|"_overtex1"|"_overtex2"|"_overtex3") || crate::KKUTS_EXTRA_TEXTURE_SLOTS.contains(&name.as_str())))
                        || (is_kkuts && (matches!(name.as_str(),"_NormalMapDetail"|"_AnotherRamp"|"_overtex1"|"_overtex2"|"_overtex3") || crate::KKUTS_EXTRA_TEXTURE_SLOTS.contains(&name.as_str())))
                        || (stage && matches!(name.as_str(),"_color"|"_mask"|"_Emission"|"_MaskFast"|"_MaskSlow"|"_MaskFull")));
                    // KKUTS / KKUTSItem / KKUTSAlpha mix 1 -> _Color -> _Color2 -> _Color3 by _ColorMask's R, G, B before
                    // _BaseColor and the MainTex (KKUTSProgram: Texture21). push.rs puts the card's ME mask, or the source's,
                    // in color_mask_png, but only item draws carried it to the renderer: a KKUTS clothes part sampled the
                    // black default and drew its MainTex white (C057/C063/C064/C065's black fur coat, 2026-12-01).
                    if crate::is_kkuts_surface_shader(&hair_shader_name) {
                        if let Some(png)=mesh.color_mask_png.as_ref() {textures.insert("_ColorMask".into(),png.clone());}
                    }
                }
                textures
            },
            role: role.to_string(),
            name: crate::unity::head_part_name(role, mesh),
            render_visible: true, draws_body: false, dye: None,
            eye_draw: None,
            item_draw: (role == "head" && crate::head_uses_item_draw(mesh)
                || is_hair_shader || is_studio_item || live_item_colors).then(|| ItemDrawMaterial {
                color_count: if mesh.mat.as_ref().is_some_and(|m| m.shader.eq_ignore_ascii_case("Shader Forge/main_item"))
                    || is_hair_shader || is_studio_item {3}else{4},
                colors: std::array::from_fn(|i| {
                    let key = if i == 0 { "_Color".into() } else { format!("_Color{}", i + 1) };
                    let default = if is_hair_shader && i == 1 { [0.7843137, 0.7843137, 0.7843137, 1.0] }
                        else if is_hair_shader && i == 2 { [0.5, 0.5, 0.5, 1.0] }
                        else { [1.0; 4] };
                    mesh.mat.as_ref().and_then(|m| m.color(&key)).unwrap_or(default)
                }),
                color_mask: mesh.color_mask_png.clone(),
                color_mask_st: {
                    let keys = ["_ColorMask_ST_x", "_ColorMask_ST_y", "_ColorMask_ST_z", "_ColorMask_ST_w"];
                    let defaults = [1.0, 1.0, 0.0, 0.0];
                    std::array::from_fn(|i| mesh.mat.as_ref().and_then(|m| m.float(keys[i])).unwrap_or(defaults[i]))
                },
            }),
            rest_positions: rest,
            positions: mesh.positions.clone(),
            rest_normals: rest_n,
            rest_tangents: mesh.tangents.clone(),
            normals: mesh.normals.clone(),
            uvs: if mesh.mat.as_ref().is_some_and(|m| crate::shader_samples_flipped_v(&m.shader)) { mesh.uvs.iter().map(|uv| [uv[0], 1.0 - uv[1]]).collect() }
                else { mesh.uvs.clone() },
            uv2: mesh.uv2.clone(),
            uv3: mesh.uv3.clone(),
            uv4: mesh.uv4.clone(),
            vertex_colors: mesh.vertex_colors.clone(),
            overtex_png: None,
            overcolor: [1.0, 1.0, 1.0, 0.0],
            overtex2_png: None,
            overcolor2: [0.0, 0.0, 0.0, 0.0],
            nip_size: mesh.mat.as_ref().and_then(|m| m.float("_nipsize")).unwrap_or(0.5),
            nip_specular: mesh.mat.as_ref().and_then(|m| m.float("_nip_specular")).unwrap_or(0.5),
            nip_toggle: mesh.mat.as_ref().and_then(|m| m.float("_nip")).unwrap_or(0.0),
            tex1_mask: mesh.mat.as_ref().and_then(|m| m.float("_tex1mask")).unwrap_or(0.0),
            texcoord2_st: {
                let k = ["_texcoord2_ST_x", "_texcoord2_ST_y", "_texcoord2_ST_z", "_texcoord2_ST_w"];
                let d = [1.0, 1.0, 0.0, 0.0];
                std::array::from_fn(|i| mesh.mat.as_ref().and_then(|m| m.float(k[i])).unwrap_or(d[i]))
            },
            texcoord3_st: {
                let k = ["_texcoord3_ST_x", "_texcoord3_ST_y", "_texcoord3_ST_z", "_texcoord3_ST_w"];
                let d = [1.0, 1.0, 0.0, 0.0];
                std::array::from_fn(|i| mesh.mat.as_ref().and_then(|m| m.float(k[i])).unwrap_or(d[i]))
            },
            // Unity's Unlit/* and the CM3D2 ports of mod maps (lib::blend_for_mesh draws them unlit) have no toon shadow
            // side: white keeps the ramp from darkening them (CM3D2/Lighted's _ShadowColor is near black).
            shadow_color: if mesh.mat.as_ref().is_some_and(|m| { let s = m.shader.to_ascii_lowercase(); s.starts_with("unlit/") || s.starts_with("cm3d2/") }) { [1.0; 4] }
                else { mesh.mat.as_ref().and_then(|m| m.color("_ShadowColor")).unwrap_or([0.628, 0.628, 0.628, 1.0]) },
            line_color: mesh.mat.as_ref().and_then(|m| m.color("_LineColor")
                .or_else(|| {
                    // MaterialEditor.LoadShader exposes the replacement
                    // shader's property defaults even when the old material
                    // did not serialize that property. Both Forge hair shaders
                    // declare _LineColor=(0.5,0.5,0.5,1) in EC_Shaders.
                    m.shader.to_ascii_lowercase().starts_with("shader forge/main_hair")
                        .then_some([0.5, 0.5, 0.5, 1.0])
                }))
                .unwrap_or([0.0, 0.0, 0.0, 1.0]),
            shadow_extend: mesh.mat.as_ref().and_then(|m| m.float("_ShadowExtend"))
                .unwrap_or(if is_hair_shader { 0.5 } else { 1.0 }),
            source_outline_enabled: mesh.mat.as_ref().is_none_or(|m|
                if m.shader.eq_ignore_ascii_case("xukmi/MainItemPlus") {m.float("_OutlineOn").unwrap_or(1.)!=0.}
                else if crate::is_kkuts_shader(&m.shader) {crate::is_kkuts_outline_shader(&m.shader) && m.float("_OutlineAdjust").unwrap_or(3.)>0.}
                else if crate::is_kkuss_shader(&m.shader) {crate::is_kkuss_outline_shader(&m.shader)}
                else {m.keywords.iter().any(|k|k.eq_ignore_ascii_case("_OUTLINE_ON"))}),
            shadow_extend_another: mesh.mat.as_ref().and_then(|m| m.float("_ShadowExtendAnother")).unwrap_or(0.0),
            main_tex_st: {
                let keys = ["_MainTex_ST_x", "_MainTex_ST_y", "_MainTex_ST_z", "_MainTex_ST_w"];
                let defaults = [1.0, 1.0, 0.0, 0.0];
                std::array::from_fn(|i| mesh.mat.as_ref().and_then(|m| m.float(keys[i])).unwrap_or(defaults[i]))
            },
            alpha_mask_st: {
                let keys = ["_AlphaMask_ST_x", "_AlphaMask_ST_y", "_AlphaMask_ST_z", "_AlphaMask_ST_w"];
                let defaults = [1.0, 1.0, 0.0, 0.0];
                std::array::from_fn(|i| mesh.mat.as_ref().and_then(|m| m.float(keys[i])).unwrap_or(defaults[i]))
            },
            normal_map_st: {
                let keys = ["_NormalMap_ST_x", "_NormalMap_ST_y", "_NormalMap_ST_z", "_NormalMap_ST_w"];
                let defaults = [1.0, 1.0, 0.0, 0.0];
                std::array::from_fn(|i| mesh.mat.as_ref().and_then(|m| m.float(keys[i])).unwrap_or(defaults[i]))
            },
            normal_detail_st: {
                let keys = ["_NormalMapDetail_ST_x", "_NormalMapDetail_ST_y", "_NormalMapDetail_ST_z", "_NormalMapDetail_ST_w"];
                let defaults = [1.0, 1.0, 0.0, 0.0];
                std::array::from_fn(|i| mesh.mat.as_ref().and_then(|m| m.float(keys[i])).unwrap_or(defaults[i]))
            },
            normal_mask_st: {
                let keys = ["_NormalMask_ST_x", "_NormalMask_ST_y", "_NormalMask_ST_z", "_NormalMask_ST_w"];
                let defaults = [1.0, 1.0, 0.0, 0.0];
                std::array::from_fn(|i| mesh.mat.as_ref().and_then(|m| m.float(keys[i])).unwrap_or(defaults[i]))
            },
            detail_mask_st: {
                let keys = ["_DetailMask_ST_x", "_DetailMask_ST_y", "_DetailMask_ST_z", "_DetailMask_ST_w"];
                let defaults = [1.0, 1.0, 0.0, 0.0];
                std::array::from_fn(|i| mesh.mat.as_ref().and_then(|m| m.float(keys[i])).unwrap_or(defaults[i]))
            },
            line_mask_st: {
                let keys = ["_LineMask_ST_x", "_LineMask_ST_y", "_LineMask_ST_z", "_LineMask_ST_w"];
                let defaults = [1.0, 1.0, 0.0, 0.0];
                std::array::from_fn(|i| mesh.mat.as_ref().and_then(|m| m.float(keys[i])).unwrap_or(defaults[i]))
            },
            // **The value as delivered, read at the consumer and self-reporting its stage.**
            // `_DetailNormalMapScale` has **four** writers on the body material -- `extract.rs`'s
            // unconditional write, `accessories::apply_native_skin_draw_settings`,
            // `accessories::apply_me_floats` (only when the card's ME float map names the key) and
            // `skin_source.rs` -- so no one of them prints the final value, and the `body normal
            // detail unavailable` miss log least of all: it runs before three of the others.
            // 2026-12-04 a reading from that miss log (c03 = 1.534) was set against the original's
            // **material-final** 1 and written down as "the two sides differ"; the two numbers were
            // never the same stage, so that divergence was never measured. This line is the one
            // place every writer, named or not, has already run -- it is what crosses the ABI.
            // `role` and `mesh` are both in the key, because a value with no owner is not a reading:
            // this function builds every part, not just the body.
            normal_detail_scale: {
                let v = mesh.mat.as_ref().and_then(|m| m.float("_DetailNormalMapScale"));
                // Absence is the interesting case on skin, so those two roles print either way;
                // other parts print only when they carry the key, or this would be ~100 lines an open.
                if role == "body" || role == "head" || v.is_some() {
                    crate::profile::line(format!("ok-extract: normal detail scale stage=as_delivered \
                        role={role} mesh={} present={} value={:.6}", mesh.name, v.is_some(), v.unwrap_or(0.0)));
                }
                v.unwrap_or(0.0)
            },
            face_normal: mesh.mat.as_ref().and_then(|m| m.float("_FaceNormalG")).unwrap_or(0.0),
            face_shadow: mesh.mat.as_ref().and_then(|m| m.float("_FaceShadowG")).unwrap_or(0.0),
            line_tex_on: mesh.mat.as_ref().and_then(|m| m.float("_linetexon")).unwrap_or(1.0),
            skin_line_width: mesh.mat.as_ref().and_then(|m| m.float("_LineWidthS")).unwrap_or(1.0),
            hair_gloss_st: {
                let st = ["_HairGloss_ST_x", "_HairGloss_ST_y", "_HairGloss_ST_z", "_HairGloss_ST_w"];
                let defaults = [1.0, 1.0, 0.0, 0.0];
                std::array::from_fn(|i| mesh.mat.as_ref().and_then(|m| m.float(st[i])).unwrap_or(defaults[i]))
            },
            spec_height: mesh.mat.as_ref().and_then(|m| m.float("_SpeclarHeight"))
                .unwrap_or(if is_hair_front { 0.985 } else if is_hair_shader { 0.85 } else { 0.95 }),
            specular_power: mesh.mat.as_ref().and_then(|m| m.float("_SpecularPower")).unwrap_or(0.0),
            specular_power_nail: mesh.mat.as_ref().and_then(|m| m.float("_SpecularPowerNail")).unwrap_or(0.0),
            specular_color: mesh.mat.as_ref().and_then(|m| m.color("_SpecularColor"))
                .unwrap_or([1.0, 1.0, 1.0, 0.0]),
            no_tex_specular: mesh.mat.as_ref().and_then(|m| m.float("_notusetexspecular")).unwrap_or(0.0),
            metallic: mesh.mat.as_ref().and_then(|m| m.float("_Metallic")).unwrap_or(0.0),
            smoothness: mesh.mat.as_ref().and_then(|m| m.float("_Glossiness")).unwrap_or(0.5),
            shader_kind: {
                let shader = mesh.mat.as_ref().map(|m| m.shader.to_ascii_lowercase()).unwrap_or_default();
                let mat_name = mesh.mat.as_ref().map(|m| m.name.to_ascii_lowercase()).unwrap_or_default();
                if shader == "xukmi/mainitemplus" { 9 }
                // A resolved shader overrides renderer-role and inherited hair
                // hints. Forge MainItem has one Forward program for all roles.
                else if shader == "shader forge/main_item" { 8 }
                else if shader == "shader forge/main_alpha" { 11 }
                else if shader == "shader forge/main_opaque" { 2 }
                else if crate::shader_family(mesh.mat.as_ref().map_or("", |m| m.shader.as_str())).contains("main_item_studio") { 4 }
                else if shader == "ibl_shader_alpha" { 6 }
                else if matches!(shader.as_str(),"koikano/hair_main_sun"|"koikano/hair_main_sun_front") { 10 }
                else if crate::is_native_hair_shader(&shader) || (shader.is_empty() && mesh.hair_shader_hint) { 1 }
                // The extracted Forge ForwardBase pass is Cull Off, while
                // Koikano/main_skin is Cull Back. Keep the shader families
                // distinct so the renderer can reproduce their pass state.
                // External shader PPtrs in head mods can leave the shader
                // name unresolved. Both families may retain Forge rim
                // properties, but Koikano's face also has _FaceNormalG.
                else if shader == "shader forge/main_skin"
                    || (shader.is_empty()
                        && role == "head" && crate::unity::is_face_skin_part_name(&mesh.name)
                        && mesh.mat.as_ref().is_some_and(|m|
                            m.float("_rimV").is_some() && m.float("_rimpower").is_some()
                            && m.float("_FaceNormalG").is_none())) { 7 }
                // The body shader may be an external PPtr in the base bundle,
                // leaving its resolved name empty; the body role still names
                // Koikano/main_skin's renderer in the KKS prefab.
                else if shader.contains("main_skin")
                    || (shader.is_empty() && role == "body")
                    || (role == "head" && crate::unity::is_face_skin_part_name(&mesh.name)
                        && mat_name.starts_with("cf_m_face_00")) { 5 }
                else if is_forge_opaque { 2 }
                else if role == "head" && crate::head_uses_item_draw(mesh) { 3 }
                else if shader.contains("main_clothes") || (shader.is_empty()
                    && role.starts_with("clothes")
                    && mesh.mat.as_ref().is_some_and(|m| m.slot("_Texture3").is_none())
                    && mesh.mat.as_ref().is_some_and(|m|
                        m.keywords.iter().any(|k| k.starts_with("_COLORMASKUSE_"))
                        || ((mesh.detail_mask_png.is_some() || mesh.normal_map_png.is_some())
                            && (m.slot("_DetailMask").is_some() || m.slot("_NormalMap").is_some())))) { 3 }
                else if mat_name.starts_with("mf_m_primmaterial") { 4 }
                else { 0 }
            },
            indices: mesh.indices.clone(),
            weights: mesh.weights.clone(),
            bone_idx: mesh.bone_idx.clone(),
            bind_poses: mesh.bind_poses.clone(),
            png: studio_alpha_texture(role, mesh),
            alpha_mask: mesh.alpha_mask_png.clone(),
            hair_gloss: mesh.hair_gloss_png.clone(),
            detail_mask: mesh.detail_mask_png.clone(),
            line_mask: mesh.line_mask_png.clone(),
            // Forge opaque now uses the Maker camera light; the three-card
            // render check passed with its UV-derived tangent normals.
            // Koikano clothes still use an incomplete light path, so retain
            // the authored-tangent gate there until that family is aligned.
            normal_map: if mesh.source_tangents == Some(false) && !is_forge_opaque {
                None
            } else {
                mesh.normal_map_png.clone()
            },
            normal_detail: None,
            normal_mask: mesh.normal_mask_png.clone(),
            blend: blend.to_string(),
            unlit,
            parent_bone: mesh.parent_bone.clone(),
            rigid_follow_bone: mesh.rigid_follow_bone.clone(),
            rigid_follow_orig: None,
            runtime_accessory: None,
            mouth_patterns: Vec::new(),
            eye_patterns: Vec::new(),
            eyebrow_patterns: Vec::new(),
            face_baseline_weights: Vec::new(),
            face_default_rates: [0.92, 1.0],
            face_runtime_settings: [30.,0.15,1.,1.,0.,0.,-0.1,-0.1,0.1,0.3,0.1,0.],
            iris_runtime: None,
            skel_kind: mesh.skel_kind,
            role_c: std::ffi::CString::new(role).unwrap_or_default(),
            // **The same name the part got**, not the mesh asset's. These are two fields of one part and UE reads
            // this one (`OkMeshView.name`): normalising only `name` left the CLI calling a head mod's iris
            // `cf_Ohitomi_L02` while the reader called it `eye_l_02`, so every name-keyed step on that side -- the
            // iris contract included -- missed it, and the packaged build drew the eye as an eye white
            // (2026-12-17, the reader's own log on `Koikatu_F_20230402223052486_Haruno Chika.png`).
            name_c: std::ffi::CString::new(crate::unity::head_part_name(role, mesh).as_str()).unwrap_or_default(),
            blend_c: std::ffi::CString::new(blend).unwrap_or_default(),
            parent_c: std::ffi::CString::new(mesh.parent_bone.as_deref().unwrap_or(""))
                .unwrap_or_default(),
            rigid_follow_c: std::ffi::CString::new(mesh.rigid_follow_bone.as_deref().unwrap_or(""))
                .unwrap_or_default(),
            blend_shapes: {
                mesh.blend_shapes
                    .iter()
                    .map(|(n, d)| {
                        (
                            std::ffi::CString::new(n.as_str()).unwrap_or_default(),
                            d.clone(),
                        )
                    })
                    .collect()
            },
            morph_idx: mesh
                .blend_shapes
                .iter()
                .map(|(_, d)| d.iter().map(|(i, _)| *i).collect())
                .collect(),
            morph_dxyz: mesh
                .blend_shapes
                .iter()
                .map(|(_, d)| {
                    let mut f = Vec::with_capacity(d.len() * 3);
                    for (_, xyz) in d {
                        f.extend_from_slice(xyz);
                    }
                    f
                })
                .collect(),
        }
    }
}

/// Results of the accessory pass that depend on her parts only (which are worn, hidden, settled, their rigs and
/// placement), not on the pose: `OkSession::acc_fingerprint` of the parts they were worked out for, and the result.
/// The same parts give the same result, so it is kept across frames. OK_ACC_CACHE=0: worked out every frame.
#[derive(Default)]
pub(crate) struct AccCache {
    early: Option<(u64, Option<Vec<bool>>)>,
    radii: Option<u64>,
    leaders: Option<(u64, Vec<Option<usize>>, HashMap<usize, Vec<i64>>)>,
    /// 挂到别的饰品的骨（`okAp`）时，父先算的那个顺序。**不每帧算**：
    /// 键是 `acc_fingerprint`（它已含 `ext_fingerprint`）⇒ 集合改变时才重算。
    /// 和上面几格一样是**执行期**的（不写档、不按卡片 id 建索引、session 一关就没）。
    order: Option<(u64, Vec<usize>)>,
}

/// How many dynamic accessories a character needs before its accessory pass is solved on the pool (8, as before).
/// OK_ACC_PARALLEL_MIN: in the H scene his 7 went one after another, 2.4 ms on the pair frame's critical path, his shirt
/// 1.84 of it (2026-12-16, Docs/H_SCENE_120FPS_PLAN.md); measured with this before any default changes.
fn acc_parallel_min() -> usize {
    static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *N.get_or_init(|| std::env::var("OK_ACC_PARALLEL_MIN").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(8))
}
fn acc_cache_on() -> bool { std::env::var("OK_ACC_CACHE").ok().as_deref() != Some("0") }

pub struct OkSession {
    /// What her face was composited from, for the reader's makeup sliders (live_face.rs); None unless the opener keeps it.
    pub(crate) live_face:Option<std::sync::Arc<crate::live_face::LiveFace>>,
    /// A garment draws the body's own material (ChaCopyBodyMaterial): the body's looks are not hers alone (looks.rs).
    pub(crate) copies_body:bool,
    /// Her skin is cut under her top (body_cover.rs), which draws her body masked whatever its program.
    pub(crate) body_cut:bool,
    /// The rig its parts are to be built for, another session's (looks.rs `on_rig`); none: its own.
    pub(crate) rig_of:Option<std::sync::Arc<Vec<crate::skel_export::ExportBone>>>,
    /// Of an edited card opened for its looks: only the materials copied on her body are others (`looks::head_fits`).
    pub(crate) layers:Option<crate::looks::Layers>,
    /// On the female of a pair: the second heroine solved in the same frame (3P).
    pub(crate) pair_third:Option<crate::h_playback::PairThird>,
    pub(crate) accessory_context:Option<std::sync::Arc<crate::accessory_extract::Context>>,
    pub editor_pregnancy:crate::pregnancy::Runtime,
    pub(crate) pv_config:Option<crate::pv::Config>,
    pub(crate) pv_mask:u8,
    pub(crate) pv_fk:bool,
    pub(crate) eye_look_config:Option<crate::eye_look::Config>,
    pub(crate) eye_look_runtime:Option<crate::eye_look::Runtime>,
    pub(crate) head_look:crate::head_look::HeadLook,
    /// PhysX secondary dynamics (OKPhysXSecondary) for this character (`ok_session_set_physx_secondary`).
    /// On for the gallery physics menu, one-to-one interaction and paired playback; crowd and street NPCs stay off
    /// and keep the built-in DynamicBone solver.
    pub(crate) physx_secondary:bool,
    /// Whether an Unreal animation drives this body (`ok_session_set_external_animation`); None follows OK_UE_ANIM.
    /// The process environment is shared: another actor loading (a clothing warm-up) set it and this character's
    /// game animation stopped sampling and fell back to the T-pose.
    pub(crate) external_animation:Option<bool>,
    /// Parts an owner draws on the GPU from their skin palettes (OK Studio): the frame's hair/cloth pass still solves
    /// them but does not skin their vertices on the CPU (`ok_session_set_scene_gpu_parts`, sorted).
    pub(crate) scene_gpu_parts:Vec<usize>,
    /// The card's per-component solvers (`okPh`); read from the card at open, not cached.
    pub(crate) physics:crate::okphysics::CardPhysics,
    pub(crate) body_interaction:Option<crate::hit_reaction::Interaction>,
    pub game_root: PathBuf,
    pub ramp_png: Option<Vec<u8>>,
    /// Effective Studio `_ambientshadowG.a`, computed by
    /// SystemButtonCtrl.SetAmbientShadow as 1 - sceneInfo.ambientShadowG.
    /// The field retains its FFI name for compatibility.
    pub shadow_depth: f32,
    /// Character.UpdateGlobalShader sets `_linewidthG` from GraphicData.lineWidth.
    pub line_width: f32,
    /// `_LineColorG.a = 1 - GraphicData.lineDepth` in ChaShader.
    pub line_depth: f32,
    /// ChaShader.ChangeShaderType sets _KanoVerShift from GraphicData.shaderType.
    pub kano_ver_shift: f32,
    pub body_rest: Option<Skeleton>,
    pub body_dynamics: crate::dbone::ver02::BodyDynamicSet,
    pub body_dynamic_runtime: Option<crate::dbone::ver02::BodyDynamicRuntime>,
    pub(crate) yure_policy: Option<crate::anim::yure::Policy>,
    /// Body dynamics an H caress holds still (HandCtrl.EnableDynamicBone), per DynamicBoneKind.
    pub(crate) dynamics_held: [bool; 4],
    pub(crate) body_colliders: crate::dbone::BodyColliderSet,
    pub(crate) clothes_dynamics: crate::dbone::DBoneSet,
    pub(crate) clothes_dynamic_runtime: Option<(crate::dbone::game_colliders::Flags, crate::dbone::AttachedDynamicSet)>,
    pub bust_softness: f32,
    pub bust_weight: f32,
    pub collider_settings: crate::dbone::game_colliders::Settings,
    pub collider_overrides: crate::dbone::game_colliders::CardOverrides,
    pub head_rest: Option<Skeleton>,
    pub body_skel: Option<Skeleton>,
    pub head_skel: Option<Skeleton>,
    pub body_keys: HashMap<String, Vec<Keyframe>>,
    pub head_keys: HashMap<String, Vec<Keyframe>>,
    pub(crate) hand_shapes: crate::shape::hand::HandShapes,
    /// Studio FK: absolute local rotations (Unity Euler degrees, as KK Studio stores them) that replace the animated
    /// rotation of these bones of the body Animator tree after sampling.
    pub(crate) user_fk: Vec<(String, [f32; 3])>,
    pub(crate) user_fk_ids: BoneIdCache,
    /// His penis longer / bigger in the H scene (belly_bulge::apply_penis_size).
    pub(crate) penis_size: crate::belly_bulge::PenisSize,
    /// Her skin round her entrance read by belly_bulge::skin_check (vertex, rest distance from her entrance), found once.
    pub(crate) skin_probe: std::sync::OnceLock<Vec<(u32, f32)>>,
    /// KKPE / Timeline bone position (Unity local metres) and scale overrides on body/head/item bones.
    pub(crate) user_bone_pos_scale: Vec<(String, Option<[f32; 3]>, Option<[f32; 3]>)>,
    pub(crate) user_bone_ps_ids: BoneIdCache,
    pub(crate) hand_shape_ids: BoneIdCache,
    /// Studio IK: FullBodyBipedIK (the game's body-bone setup) and its position targets (effector index 0 body, 1/2
    /// shoulders, 3/4 thighs, 5/6 hands, 7/8 feet; skeleton space). Solved after FK.
    pub(crate) studio_ik_solver: Option<crate::finalik::IKSolverFullBodyBiped>,
    pub(crate) studio_ik: Vec<(usize, [f32; 3])>,
    pub(crate) studio_ik_rotations: Vec<(usize, [f32;4])>,
    /// Studio IK weights, one per `studio_ik` target (missing: 1, the target is reached).
    pub(crate) studio_ik_weights: Vec<f32>,
    /// The arms' authored FBBIK pull (left, right) and the hands' body pull (vertical, horizontal), kept while
    /// set_studio_ik_arm_pull changes them.
    pub(crate) studio_ik_arm_pull_saved: Option<[f32; 4]>,
    /// A Studio character's ExpressionBone categories (pose::EXPRESSION_ALL bits, Studio's joint correction toggles).
    /// Studio gives every character the component, so a set mask runs it whatever the clip or source; None keeps
    /// the clip-scene rule (all categories, Studio clips with a game source only).
    pub(crate) expression_mask: Option<u16>,
    pub correct: Vec<CorrectInfo>,
    pub sex: i32,
    pub type_bone: i32,
    pub nip_stand_rate: f32,
    /// The Pushup setting of the garments she wears (`CardInfo::pushup`): `shape_body` holds the sliders without it, as the
    /// editor shows and sends them, and her bones are shaped with it (`shaping_body`).
    pub(crate) pushup: Option<crate::card::PushupCloth>,
    pub shape_body: Vec<f32>,
    pub shape_face: Vec<f32>,
    pub abm: Vec<crate::abmx::AbmBone>,
    /// The card's bone modifiers while a style's are on top of them (`set_style_bones`).
    pub(crate) style_card_abm: Option<Vec<crate::abmx::AbmBone>>,
    pub parts: Vec<SessionPart>,
    /// Number of outfit coordinate slots in the card (>= 1).
    pub coordinate_count: usize,
    pub skel_export: Option<crate::skel_export::SkelExport>,
    pub anim_time: f32,
    /// Live solver state is per role; never persisted in a card/snapshot.
    pub(crate) paired_ik_runtime: Option<crate::h_playback::PairIkRuntime>,
    /// Runtime clip selection is per session and deliberately not serialized.
    pub anim_clip: String,
    pub(crate) anim_parameters: HashMap<String,f32>,
    pub(crate) anim_clock: crate::anim::crossfade::Clock,
    pub(crate) anim_crossfade: Option<crate::anim::crossfade::CrossFade>,
    pub(crate) anim_layer_crossfades: std::collections::BTreeMap<usize,crate::anim::crossfade::CrossFade>,
    /// 0 = source default; 1 = Maker; 2 = normal gameplay; 3 = H/esthetic; 4 = Studio.
    pub anim_scene_mode: i32,
    /// The scene whose *limb size corrections* apply, overriding `anim_scene_mode` for that one
    /// decision and nothing else. 0 = follow `anim_scene_mode` (the behaviour before 2026-12-04).
    ///
    /// KK writes `enableCorrectArmSize` / `enableCorrectHandSize` once on entering a scene
    /// (`CustomScene.cs:66-67` sets true/true for the character maker; `Manager\Character.cs:289`
    /// leaves arm unset ⇒ C# `bool` default false), so they are a property of the *host screen*,
    /// not of the clip. Our `anim_scene_mode` is one knob over two decisions: the limb corrections
    /// and whether the ExpressionBone component exists at all (`InitializeExpression` is called by
    /// Studio's factory only). Pinning both to Maker to stop a card's proportions changing by 8%
    /// when the user picks an animation would also turn the expression bone off for every Studio
    /// clip -- a second behaviour change nobody asked for. This field separates them: pin the body
    /// proportions, let the expression bone keep following the clip's own scene.
    ///
    /// **A host that pins this is deliberately leaving KK's per-scene semantics, not fixing an
    /// unfaithfulness.** In KK, picking a Studio animation really does change the proportions,
    /// because Studio does not apply the maker's arm correction -- following the clip *is* "as the
    /// original does it". What a viewer shows instead is one character whose forearm shortens by 8%
    /// when the user clicks an animation, and body proportions are an authored property of the
    /// card, so a maker-like host pins them. Anyone who later "fixes" a pinned host back to
    /// following the clip will have a reasonable-sounding argument ("the original does it this
    /// way") and will be undoing a product decision, not a bug.
    pub limb_scene_mode: i32,
    /// True when the active animation comes from MMDD (`DefWeightSyncMode=global`): locks `cf_j_*` world rotations
    /// across ExpressionBone and ABMX intermediate deform bone updates.
    pub(crate) mmdd_world_lock: bool,
    /// True when `apply_mmdd_face_bone_curves` modified `cf_J_Mayu_ty` / `cf_J_MouthBase_ty` on `head_skel` / `head_full_posed`.
    pub(crate) mmdd_face_bone_dirty: bool,
    /// Active shoe metadata `(entry_name, main_data, mod_guid)` for the outfit's `shoesType` slot.
    pub(crate) active_shoe_meta: Option<(String, String, String)>,
    /// `active_shoe_meta` was decided by the extraction that made this session, so `None` means "no shoes". False on
    /// a session restored without one (`SessionBlob` does not store it): only then is the card asked again.
    pub(crate) shoe_meta_known: bool,
    /// The card file the session was opened from (ffi session_open): HairDeck reads its hair accessory slots.
    pub(crate) card_path: Option<std::path::PathBuf>,
    /// On a wardrobe donor (`wardrobe.rs`): the mask this outfit gives her body.
    pub(crate) wardrobe_body_mask: Option<Vec<u8>>,
    /// Her clothes chains were just replaced on a live model: the game starts them where she stands, with no warm-up.
    pub(crate) wardrobe_quick_settle: bool,
    /// Parts the display hides (clothes states over every state kept, a piece taken off): their chains are not solved
    /// or skinned while hidden, and start again from where she stands when shown (set_parts_hidden).
    pub(crate) hidden_parts: Vec<bool>,
    /// The cover field built beside her clothes chains this frame (finish_paired_dynamics_filtered), for the accessories
    /// that follow; None: built there as before.
    pub(crate) cover_ready: Option<Option<crate::belly_bulge::CoverField>>,
    /// What the body page's live edits redraw from; only an open asked to leaves one (`live_body`).
    pub(crate) live_body: Option<std::sync::Arc<crate::live_body::LiveBody>>,
    /// The same for her hair's colours.
    pub(crate) live_hair: Option<std::sync::Arc<crate::live_hair::LiveHair>>,
    /// What the accessory pass works out from her parts alone, kept while they stay the same (AccCache).
    pub(crate) acc_cache: AccCache,
    /// 卡片 `okAp` 区段里的「挂到别的饰品的骨」。**今天永远是空的** ——
    /// 开卡还没读 `okAp`（那是存卡那一刀）⇒ 空的时候整条每帧解算走的是
    /// **和这一刀之前逐位元相同**的那条路（`partition_for_solve` 的空集合分支，
    /// 而 `attachment_transform_chain` 一个字都没动）。
    pub(crate) acc_parents: Vec<crate::acc_parent_ext::AccBoneParent>,
    pub(crate) face_runtime: FaceRuntimeState,
    pub body_shaped: Option<Skeleton>,
    // Runtime-only allocation reuse; restored from the complete current shaped
    // skeleton before ABMX/reference evaluation. Never serialized or history.
    pub(crate) shape_reference_scratch: Option<Skeleton>,
    pub head_shaped: Option<Skeleton>,
    /// Full head tree (`cf_J_hairF_top` and the joints the 45-bone face SMR drops).
    /// Rest is unshaped; posed is after head shape. GPU hair binds against rest.
    pub head_full_rest: Option<Skeleton>,
    pub head_full_posed: Option<Skeleton>,
}

pub(crate) struct PreviewPartReplacement {
    pub snapshot:crate::portable_resources::SplitSnapshot,
    pub retained_indices:Vec<Option<usize>>,
    pub added_range:std::ops::Range<usize>,
}

#[derive(Clone)]
pub(crate) struct HeadTextureDeltaPart {
    pub index:usize, pub name:String, pub shader_kind:u8,
    pub png:Vec<u8>, pub runtime_textures:std::collections::BTreeMap<String,[i32;5]>,
    pub eye_textures:Option<[Option<Vec<u8>>;2]>,
}
pub(crate) struct HeadTextureDelta {
    pub part_count:usize, pub shape_body:Vec<f32>, pub shape_face:Vec<f32>,
    pub parts:Vec<HeadTextureDeltaPart>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct FaceRuntimeState {
    pub iris_base_settings: Vec<(usize, [f32; 2])>,
    pub iris_small_rate: f32,
    pub last_eye_gaze: [f32; 3],
    /// The rates `step_eye_look` gave and where its unlimited look puts the irises for them: they are given back to
    /// `set_eye_gaze_rates` to be drawn, and past ±1 they would roll her eyes.
    pub eye_look_shown: Option<([f32; 3], [f32; 3])>,
    /// How many times as large her pupils are drawn (0 and 1: as on her card; `set_pupil_scale`).
    pub pupil_scale: f32,
    /// Where her pupils are drawn off their place, in iris texture units (`set_pupil_offset`).
    pub pupil_offset: [f32; 2],
    /// Her pupils across and down, on top of `pupil_scale` (`set_pupil_stretch`; 0 as 1).
    pub pupil_stretch: [f32; 2],
    pub blush_rate: Option<f32>,
}

// The body proxies are published under the session's address: the host keeps them until told, and a closed session's
// body stayed as a phantom partner (a reloaded card's breasts were pushed square or flat by the old one).
/// cloth_gpu (ok_cloth_gpu_set): a garment drawn on the GPU route that the cover or the jiggle moves. Skinned here as the
/// CPU route would draw it (render_solved: no physics step), pushed over her skin and moved with her thighs as there, and
/// only its moves kept for the GPU to add.
fn cloth_gpu_moves(key:usize,index:usize,part:&SessionPart,body:Option<&Skeleton>,head:Option<&Skeleton>,policy:AccessoryFramePolicy,
    assigned:Option<&AssignedWorldFrame>,cover:Option<&crate::belly_bulge::CoverField>) {
    // ok.ClothGpu 2: the GPU works it out (ClothCover.usf) once the maps it needs are found; until then, as below (which
    // finds them).
    let mut verify=false;
    if crate::cloth_gpu::on_gpu() {
        if let Some(revision)=crate::cloth_gpu::gpu_ready(key,index,part,cover.is_some_and(|c|c.follows_any())) {
            crate::cloth_gpu::put_gpu(key,index,revision);
            // ok.ClothGpuVerify: the garment stays the GPU's (the job above is what Unreal draws), and the CPU route is
            // worked out as well below, kept apart (put_verify), so the gate compares the two **in the one frame**: two
            // runs cannot be aligned, her clock and her hair keep moving (H_SCENE_120FPS_PLAN 2026-11-14 A/B).
            if !crate::cloth_gpu::verifying() {return;}
            verify=true;
        }
    }
    // Not `put` when verifying: it takes the garment off the GPU route (put_cpu), which is the behaviour being measured.
    let keep=|moves|if verify{crate::cloth_gpu::put_verify(key,index,moves)}else{crate::cloth_gpu::put(key,index,moves)};
    let Some(runtime)=part.runtime_accessory.as_ref() else{return;};
    let Some((positions,normals,_))=runtime.render_solved(body,head,policy,assigned) else{keep(Vec::new());return;};
    // The gate needs the positions the moves are measured from as well: the GPU pushes from its own skinned positions.
    if verify {crate::cloth_gpu::put_verify_base(key,index,positions.clone());}
    let mut moved=positions.clone();
    if verify {crate::cloth_gpu::halve_begin(positions.len());crate::cloth_gpu::lift_begin(positions.len());}
    if let Some(cover)=cover{cover.cover(index,part,&mut moved);}
    // The flip rounds' halvings per vertex, and the follow / lift the push worked from, for the gate to put beside the
    // GPU's own (comparing only the two ends cannot say which stage the difference comes from).
    if let Some(counts)=crate::cloth_gpu::halve_take(){crate::cloth_gpu::put_verify_halve(key,index,counts);}
    // With the field's serial, so "the two are a frame apart" is a reading and not a guess.
    if let Some(mut both)=crate::cloth_gpu::lift_take(){both.serial=crate::cloth_gpu::field_serial(key);crate::cloth_gpu::put_verify_lift(key,index,both);}
    crate::thigh_jiggle::follow_own(key,index,part,&mut moved,&normals);
    crate::squeeze::follow_own(key,index,part,&mut moved);
    keep(crate::cloth_gpu::diff(&positions,&moved));
}
impl Drop for OkSession {
    fn drop(&mut self) { crate::px::release_group(self as *const Self as u64); crate::cloth_gpu::forget(self as *const Self as usize); crate::cloth_px::forget(self as *const Self as usize); }
}

impl OkSession {
    pub fn set_eye_gaze_rates(&mut self, left: f32, right: f32, vertical: f32) -> bool {
        if !left.is_finite() || !right.is_finite() || !vertical.is_finite() {
            return false;
        }
        let look = self.face_runtime.eye_look_shown.filter(|(rates, _)| *rates == [left, right, vertical]).map(|(_, look)| look);
        // Vertical past ±1 rolls her eyes on past the limit (IrisRuntime::st_rolled); the look's rates stay in -1..1.
        let most = crate::eye_look::most();
        let lh = left.clamp(-most, most);
        let rh = right.clamp(-most, most);
        let v = vertical.clamp(-2.0, 2.0);
        self.face_runtime.last_eye_gaze = [lh, rh, v];
        let pupil = self.face_runtime.pupil_scale;
        let [pupil_x, pupil_y] = self.face_runtime.pupil_offset;
        let [across, down] = self.face_runtime.pupil_stretch;
        for part in &mut self.parts {
            if let Some(runtime) = part.iris_runtime.as_ref() {
                let right_eye = runtime.settings[0] == 1.0;
                let h = if right_eye { rh } else { lh };
                // Which of the two mappings ran, and what the other one would have given, under
            // `OK_IRISUV`. They are not the same mapping and only one of them is the original's:
            // `st_rolled` is `EyeLookMaterialControll.Update`'s chain (waits x power, verified
            // against the KK decomp item for item), while `st_look` is ours -- its gain is the raw
            // UV extent of this eye, which the original never divides by. `look` is `Some` only
            // when the rates handed in are exactly the ones the eye-look solver itself last
            // published (`:1697`), so an outside pin of `v` takes `st_rolled` and normal play takes
            // `st_look`. That means a measurement that pins `v` and one that watches her look
            // around are reading two different functions, and nothing in the output said so
            // before this line (2026-12-12).
            let st = look.map_or_else(|| runtime.st_rolled(h, v), |l| runtime.st_look(l[right_eye as usize], l[2]));
            if std::env::var("OK_IRISUV").is_ok() {
                let other = look.map_or_else(
                    || runtime.st_look(if right_eye { rh } else { lh }, v),
                    |_| runtime.st_rolled(h, v));
                crate::profile::line(format!(
                    "ok-extract: IRISUV-PATH part={} right={right_eye} h={h:.6} v={v:.6} \
                     path={} st=({:.6}, {:.6}, {:.6}, {:.6}) other_st3={:.6} dst3={:.6}",
                    part.name, if look.is_some() {"st_look(ours)"} else {"st_rolled(original)"},
                    st[0], st[1], st[2], st[3], other[3], st[3]-other[3]));
            }
                let mut st = crate::eye_gaze::stretched(crate::eye_gaze::enlarged(st, pupil), across, down);
                st[2] += pupil_x;
                st[3] += pupil_y;
                runtime.apply_st(&mut part.uvs, st);
                if let Some(draw) = part.eye_draw.as_mut() {
                    draw.apply(st, &runtime.raw_uvs, &mut part.uv2, &mut part.uv3);
                }
            }
        }
        true
    }

    /// Her pupils drawn `scale` times as large as they look now. Not `set_iris_small`: that scales the card's pupil
    /// width, which is capped at 1 and is not the size seen.
    pub fn set_pupil_offset(&mut self, x: f32, y: f32) -> bool {
        if !x.is_finite() || !y.is_finite() {
            return false;
        }
        self.face_runtime.pupil_offset = [x.clamp(-0.25, 0.25), y.clamp(-0.25, 0.25)];
        let [lh, rh, v] = self.face_runtime.last_eye_gaze;
        self.set_eye_gaze_rates(lh, rh, v)
    }

    pub fn set_pupil_stretch(&mut self, across: f32, down: f32) -> bool {
        if !across.is_finite() || !down.is_finite() || across <= 0.0 || down <= 0.0 {
            return false;
        }
        self.face_runtime.pupil_stretch = [across.clamp(0.1, 3.0), down.clamp(0.1, 3.0)];
        let [lh, rh, v] = self.face_runtime.last_eye_gaze;
        self.set_eye_gaze_rates(lh, rh, v)
    }

    pub fn set_pupil_scale(&mut self, scale: f32) -> bool {
        if !scale.is_finite() || scale <= 0.0 {
            return false;
        }
        self.face_runtime.pupil_scale = scale.clamp(0.5, 2.0);
        let [lh, rh, v] = self.face_runtime.last_eye_gaze;
        self.set_eye_gaze_rates(lh, rh, v)
    }

    /// KKS MMDD `get_iris_size_kk` / `set_iris_size_kk` (`瞳小` / `瞳大`):
    /// At `rate` in `0..=1`, scales card baseline `(pupilWidth, pupilHeight)` by `1.0 - 0.99 * rate`
    /// (`rate = 1.0` -> `0.01x` baseline, zooming UV tiling out toward `sx = sy ≈ 2.79`).
    /// Negative `rate` in `-1..0` (`瞳大`) enlarges pupil scale up to `1.8x`.
    pub fn set_iris_small(&mut self, rate: f32) -> bool {
        if !rate.is_finite() {
            return false;
        }
        let r = rate.clamp(-1.0, 1.0);
        if self.face_runtime.iris_base_settings.is_empty() {
            for (idx, part) in self.parts.iter().enumerate() {
                if let Some(runtime) = part.iris_runtime.as_ref() {
                    self.face_runtime
                        .iris_base_settings
                        .push((idx, [runtime.settings[12], runtime.settings[13]]));
                }
            }
        }
        let scale = if r >= 0.0 {
            (1.0 - 0.99 * r).clamp(0.01, 1.0)
        } else {
            1.0 - 0.8 * r
        };
        let mut any = false;
        for &(idx, [base_s12, base_s13]) in &self.face_runtime.iris_base_settings {
            if let Some(runtime) = self.parts.get_mut(idx).and_then(|p| p.iris_runtime.as_mut()) {
                let base_w = ((1.8 - base_s12) * 0.5).clamp(0.02, 1.0);
                let base_h = ((1.8 - base_s13) * 0.5).clamp(0.02, 1.0);
                runtime.settings[12] = 1.8 - 2.0 * (base_w * scale).clamp(0.0, 1.0);
                runtime.settings[13] = 1.8 - 2.0 * (base_h * scale).clamp(0.0, 1.0);
                any = true;
            }
        }
        self.face_runtime.iris_small_rate = r;
        let [lh, rh, v] = self.face_runtime.last_eye_gaze;
        self.set_eye_gaze_rates(lh, rh, v);
        any || self.parts.is_empty()
    }

    /// KKS `ChaControl.ChangeHohoAkaRate` (`照れ` / `赤面`):
    /// Updates head skin `_overcolor2.a = 0.2 * rate.clamp(0.0, 1.0)`.
    pub fn set_blush(&mut self, rate: f32) -> bool {
        if !rate.is_finite() {
            return false;
        }
        let r = rate.clamp(0.0, 1.0);
        let alpha = 0.2 * r;
        for part in &mut self.parts {
            if part.role == "head" && matches!(part.shader_kind, 5 | 7) {
                part.overcolor2[3] = alpha;
                if let Some(mat) = part.source_material.as_mut() {
                    if let Some(col) = mat.colors.get_mut("_overcolor2") {
                        col[3] = alpha;
                    }
                }
            }
        }
        self.face_runtime.blush_rate = Some(r);
        true
    }

    pub fn blush_alpha(&self) -> Option<f32> {
        self.parts
            .iter()
            .find(|p| p.role == "head" && matches!(p.shader_kind, 5 | 7))
            .map(|p| p.overcolor2[3])
    }

    /// Applies MMDD facial bone morphs (`上`/`下` -> `cf_J_Mayu_ty` Y offset, `口横広げ` -> `cf_J_MouthBase_ty` X scale)
    /// onto `head_skel` (and mirrors onto `head_full_posed`) after `ok_begin_frame` resets `head_skel` from `head_shaped`.
    pub(crate) fn apply_mmdd_face_bone_curves(&mut self, brow_offset_y: f32, mouth_wider: f32) {
        if brow_offset_y.abs() <= 1e-5 && mouth_wider.abs() <= 1e-5 {
            return;
        }
        let mut synced: Vec<(&'static str, [f32; 3], [f32; 4], [f32; 3])> = Vec::new();
        if let Some(skel) = self.head_skel.as_mut() {
            for tf in skel.tfs.values_mut() {
                if brow_offset_y.abs() > 1e-5 && tf.name.eq_ignore_ascii_case("cf_J_Mayu_ty") {
                    tf.pos[1] += brow_offset_y;
                    synced.push(("cf_J_Mayu_ty", tf.pos, tf.rot, tf.scale));
                } else if mouth_wider.abs() > 1e-5 && tf.name.eq_ignore_ascii_case("cf_J_MouthBase_ty") {
                    tf.scale[0] *= 1.0 + 0.2 * mouth_wider;
                    synced.push(("cf_J_MouthBase_ty", tf.pos, tf.rot, tf.scale));
                }
            }
            if !synced.is_empty() {
                skel.rebuild_worlds();
            }
        }
        if !synced.is_empty() {
            if let Some(full) = self.head_full_posed.as_mut() {
                let mut full_changed = false;
                for tf in full.tfs.values_mut() {
                    for &(bname, pos, rot, scale) in &synced {
                        if tf.name.eq_ignore_ascii_case(bname) {
                            tf.pos = pos;
                            tf.rot = rot;
                            tf.scale = scale;
                            full_changed = true;
                        }
                    }
                }
                if full_changed {
                    full.rebuild_worlds();
                }
            }
            self.mmdd_face_bone_dirty = true;
        }
    }

    /// Evaluates desired FBS + asymmetric wink + compound mouth/brow morph weights (in `0..=100` percent)
    /// for a head part from an `OkAnim` face curve map, and returns deformed part vertices.
    pub fn evaluate_part_face_vertices(
        &self,
        part_index: usize,
        curves: &std::collections::BTreeMap<String, f32>,
    ) -> Option<Vec<[f32; 3]>> {
        let part = self.parts.get(part_index)?;
        if part.positions.is_empty() {
            return None;
        }
        let n_morphs = part.blend_shapes.len();
        let mut desired: Vec<Option<f32>> = vec![None; n_morphs];
        let morph_names: Vec<String> = part
            .blend_shapes
            .iter()
            .map(|(n, _)| n.to_string_lossy().to_ascii_lowercase())
            .collect();
        let find_suffix = |suf: &str| -> Option<usize> {
            morph_names.iter().position(|n| n.ends_with(suf))
        };

        // 1. Eyebrow controller
        if !part.eyebrow_patterns.is_empty() {
            for &(c, o) in &part.eyebrow_patterns {
                for idx in [c, o] {
                    if idx >= 0 {
                        if let Some(slot) = desired.get_mut(idx as usize) {
                            *slot = Some(0.0);
                        }
                    }
                }
            }
            let ptn = curves
                .get("face.brow_pattern")
                .map_or(0, |v| v.round() as isize)
                .clamp(0, part.eyebrow_patterns.len() as isize - 1) as usize;
            let w_brow = curves.get("face.brow_weight").copied().unwrap_or(1.0).clamp(0.0, 1.0);
            let open_pct = crate::face_shapes::fbs_integer_open_percent(part.face_default_rates[1]) as f32;
            let mut add_brow = |p: usize, blend: f32| {
                if blend <= 0.0 {
                    return;
                }
                if let Some(&(c, o)) = part.eyebrow_patterns.get(p) {
                    if c >= 0 {
                        if let Some(Some(w)) = desired.get_mut(c as usize) {
                            *w += blend * (100.0 - open_pct);
                        }
                    }
                    if o >= 0 {
                        if let Some(Some(w)) = desired.get_mut(o as usize) {
                            *w += blend * open_pct;
                        }
                    }
                }
            };
            if ptn > 0 && w_brow < 0.999 {
                add_brow(0, 1.0 - w_brow);
                add_brow(ptn, w_brow);
            } else {
                add_brow(ptn, 1.0);
            }
        }

        // 2. Eyes controller (independent L/R openness + normal vs happy wink + smooth expr blend)
        let wink_l_norm = find_suffix("_winkl_op").or_else(|| {
            part.eye_patterns
                .get(5)
                .and_then(|&(_, o)| (o >= 0).then_some(o as usize))
        });
        let wink_r_norm = find_suffix("_winkr_op").or_else(|| {
            part.eye_patterns
                .get(6)
                .and_then(|&(_, o)| (o >= 0).then_some(o as usize))
        });
        let wink_l_happy = find_suffix("_gyul_op").or(wink_l_norm);
        let wink_r_happy = find_suffix("_gyur_op").or(wink_r_norm);
        let happy_both_cl = find_suffix("_egao_cl").or_else(|| {
            part.eye_patterns
                .get(3)
                .and_then(|&(c, _)| (c >= 0).then_some(c as usize))
        });

        if !part.eye_patterns.is_empty() || wink_l_norm.is_some() || wink_r_norm.is_some() {
            for &(c, o) in &part.eye_patterns {
                for idx in [c, o] {
                    if idx >= 0 {
                        if let Some(slot) = desired.get_mut(idx as usize) {
                            *slot = Some(0.0);
                        }
                    }
                }
            }
            for aux in [wink_l_norm, wink_r_norm, wink_l_happy, wink_r_happy, happy_both_cl]
                .into_iter()
                .flatten()
            {
                if let Some(slot) = desired.get_mut(aux) {
                    *slot = Some(0.0);
                }
            }

            let has_asym = curves.contains_key("face.eye_open_l") || curves.contains_key("face.eye_open_r");
            let ptn = curves
                .get("face.eye_pattern")
                .map_or(0, |v| v.round() as isize)
                .clamp(0, part.eye_patterns.len().saturating_sub(1) as isize) as usize;
            if has_asym {
                let open_l = curves.get("face.eye_open_l").copied().unwrap_or(1.0).clamp(0.0, 1.0);
                let open_r = curves.get("face.eye_open_r").copied().unwrap_or(1.0).clamp(0.0, 1.0);
                let happy_l = curves
                    .get("face.eye_wink_l_happy")
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);
                let happy_r = curves
                    .get("face.eye_wink_r_happy")
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);
                let expr_w = curves
                    .get("face.eye_expr_weight")
                    .copied()
                    .unwrap_or(if ptn > 0 { 1.0 } else { 0.0 })
                    .clamp(0.0, 1.0);
                let wide_w = curves
                    .get("face.eye_wide")
                    .copied()
                    .unwrap_or(0.0)
                    .clamp(0.0, 1.0);

                let c_l = 1.0 - open_l;
                let c_r = 1.0 - open_r;
                let m = c_l.min(c_r);
                let d_l = c_l - m;
                let d_r = c_r - m;
                let o_both = (1.0 - c_l.max(c_r)).max(0.0);

                let base_rate = part.face_default_rates[0] + (1.0 - part.face_default_rates[0]) * wide_w;
                let base_open_pct = crate::face_shapes::fbs_integer_open_percent(base_rate) as f32;
                let mut add_eye_ptn = |p: usize, open_pct: f32, weight: f32| {
                    if weight <= 0.0 {
                        return;
                    }
                    if let Some(&(c, o)) = part.eye_patterns.get(p) {
                        if c >= 0 {
                            if let Some(Some(w)) = desired.get_mut(c as usize) {
                                *w += weight * (100.0 - open_pct);
                            }
                        }
                        if o >= 0 {
                            if let Some(Some(w)) = desired.get_mut(o as usize) {
                                *w += weight * open_pct;
                            }
                        }
                    }
                };
                if ptn > 0 && expr_w > 1e-4 {
                    add_eye_ptn(0, base_open_pct, o_both * (1.0 - expr_w));
                    add_eye_ptn(ptn, base_open_pct, o_both * expr_w);
                } else {
                    add_eye_ptn(0, base_open_pct, o_both);
                }
                let def_cl = part
                    .eye_patterns
                    .first()
                    .and_then(|&(c, _)| (c >= 0).then_some(c as usize));
                if d_l > 1e-5 {
                    if let Some(idx) = wink_l_norm {
                        if let Some(Some(w)) = desired.get_mut(idx) {
                            *w += d_l * (1.0 - happy_l) * base_open_pct;
                        }
                    }
                    if let Some(idx) = wink_l_happy {
                        if let Some(Some(w)) = desired.get_mut(idx) {
                            *w += d_l * happy_l * base_open_pct;
                        }
                    }
                    if let Some(idx) = def_cl {
                        if let Some(Some(w)) = desired.get_mut(idx) {
                            *w += d_l * (100.0 - base_open_pct);
                        }
                    }
                }
                if d_r > 1e-5 {
                    if let Some(idx) = wink_r_norm {
                        if let Some(Some(w)) = desired.get_mut(idx) {
                            *w += d_r * (1.0 - happy_r) * base_open_pct;
                        }
                    }
                    if let Some(idx) = wink_r_happy {
                        if let Some(Some(w)) = desired.get_mut(idx) {
                            *w += d_r * happy_r * base_open_pct;
                        }
                    }
                    if let Some(idx) = def_cl {
                        if let Some(Some(w)) = desired.get_mut(idx) {
                            *w += d_r * (100.0 - base_open_pct);
                        }
                    }
                }
                if m > 1e-5 {
                    let happy_both = happy_l.min(happy_r);
                    let base_cl = part
                        .eye_patterns
                        .get(ptn)
                        .or_else(|| part.eye_patterns.first())
                        .and_then(|&(c, _)| (c >= 0).then_some(c as usize));
                    if let Some(idx) = base_cl {
                        if let Some(Some(w)) = desired.get_mut(idx) {
                            *w += m * (1.0 - happy_both) * 100.0;
                        }
                    }
                    if let Some(idx) = happy_both_cl.or(base_cl) {
                        if let Some(Some(w)) = desired.get_mut(idx) {
                            *w += m * happy_both * 100.0;
                        }
                    }
                }
            } else if let Some(&(c, o)) = part.eye_patterns.get(ptn) {
                let open = curves
                    .get("face.eye_open")
                    .copied()
                    .unwrap_or(part.face_default_rates[0]);
                let open_pct = crate::face_shapes::fbs_integer_open_percent(open) as f32;
                if c >= 0 {
                    if let Some(Some(w)) = desired.get_mut(c as usize) {
                        *w += 100.0 - open_pct;
                    }
                }
                if o >= 0 {
                    if let Some(Some(w)) = desired.get_mut(o as usize) {
                        *w += open_pct;
                    }
                }
            }
        }

        // 3. Mouth controller + compound corner smile/frown
        let corner_up_idx = part
            .mouth_patterns
            .get(2)
            .and_then(|&(c, _)| (c >= 0).then_some(c as usize))
            .or_else(|| find_suffix("_uresi_cl"));
        let corner_down_idx = part
            .mouth_patterns
            .get(8)
            .and_then(|&(c, _)| (c >= 0).then_some(c as usize))
            .or_else(|| find_suffix("_ikari_cl"));

        if !part.mouth_patterns.is_empty() {
            for &(c, o) in &part.mouth_patterns {
                for idx in [c, o] {
                    if idx >= 0 {
                        if let Some(slot) = desired.get_mut(idx as usize) {
                            *slot = Some(0.0);
                        }
                    }
                }
            }
            for aux in [corner_up_idx, corner_down_idx].into_iter().flatten() {
                if let Some(slot) = desired.get_mut(aux) {
                    *slot = Some(0.0);
                }
            }
            let ptn = curves
                .get("face.mouth_pattern")
                .map_or(0, |v| v.round() as isize)
                .clamp(0, part.mouth_patterns.len() as isize - 1) as usize;
            let open = curves.get("face.mouth_open").copied().unwrap_or(0.0).clamp(0.0, 1.0);
            let mouth_w = curves.get("face.mouth_weight").copied().unwrap_or(1.0).clamp(0.0, 1.0);
            let corner_up = curves
                .get("face.mouth_corner_up")
                .copied()
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            let corner_down = curves
                .get("face.mouth_corner_down")
                .copied()
                .unwrap_or(0.0)
                .clamp(0.0, 1.0);
            let corner_sum = (corner_up + corner_down).min(1.0);
            let close_scale = 1.0 - corner_sum * (1.0 - open);
            let open_pct = crate::face_shapes::fbs_integer_open_percent(open) as f32;

            let mut add_mouth = |p: usize, blend: f32, p_open: f32| {
                if blend <= 0.0 {
                    return;
                }
                if let Some(&(c, o)) = part.mouth_patterns.get(p) {
                    if c >= 0 {
                        if let Some(Some(w)) = desired.get_mut(c as usize) {
                            *w += blend * (100.0 - p_open) * close_scale;
                        }
                    }
                    if o >= 0 {
                        if let Some(Some(w)) = desired.get_mut(o as usize) {
                            *w += blend * p_open;
                        }
                    }
                }
            };
            if ptn > 0 && mouth_w < 0.999 {
                add_mouth(0, 1.0 - mouth_w, 0.0);
                add_mouth(ptn, mouth_w, open_pct);
            } else {
                add_mouth(ptn, 1.0, open_pct);
            }
            let damp = 1.0 - 0.35 * open;
            if corner_up > 1e-4 {
                if let Some(idx) = corner_up_idx {
                    if let Some(Some(w)) = desired.get_mut(idx) {
                        *w += corner_up * damp * 100.0;
                    }
                }
            }
            if corner_down > 1e-4 {
                if let Some(idx) = corner_down_idx {
                    if let Some(Some(w)) = desired.get_mut(idx) {
                        *w += corner_down * damp * 100.0;
                    }
                }
            }
        }

        let mut verts = part.positions.clone();
        for (m_idx, ((_, deltas), wanted)) in part.blend_shapes.iter().zip(desired.iter()).enumerate() {
            let Some(wanted_pct) = *wanted else { continue };
            let base_pct = part.face_baseline_weights.get(m_idx).copied().unwrap_or(0.0);
            let w = (wanted_pct - base_pct) / 100.0;
            if w.abs() < 1e-6 {
                continue;
            }
            for &(v_idx, d) in deltas {
                if let Some(pos) = verts.get_mut(v_idx as usize) {
                    pos[0] += d[0] * w;
                    pos[1] += d[1] * w;
                    pos[2] += d[2] * w;
                }
            }
        }
        Some(verts)
    }

    pub(crate) fn replace_accessory_parts(&mut self,outfit:usize,slot:usize,
        retained:&[Option<usize>],added:Vec<SessionPart>,exports:crate::skel_export::PartExports)
        ->Result<(),String> {
        let next=self.validate_accessory_replacement(outfit,slot,retained,&added,&exports)?;
        let export=self.skel_export.as_mut().ok_or("accessory publication requires a prepared live rig")?;
        export.replace_part_exports(retained,exports)?;
        let mut parts=Vec::with_capacity(next+added.len());
        for(part,mapped)in std::mem::take(&mut self.parts).into_iter().zip(retained) {
            if mapped.is_some(){parts.push(part);}
        }
        parts.extend(added);crate::assign_draw_layers(&mut parts);self.parts=parts;
        Ok(())
    }
    /// All publication checks without taking ownership, so a C ABI candidate
    /// survives every foreseeable rejection. Returns the retained part count.
    pub(crate) fn validate_accessory_replacement(&self,outfit:usize,slot:usize,
        retained:&[Option<usize>],added:&[SessionPart],exports:&crate::skel_export::PartExports)
        ->Result<usize,String> {
        if outfit>=self.coordinate_count || retained.len()!=self.parts.len()
            || !exports.valid_count(added.len()) {
            return Err("accessory publication counts/outfit mismatch".into());
        }
        let property=format!("outfit{outfit}.accessory{slot}");
        let mut next=0;
        for(part,mapped)in self.parts.iter().zip(retained) {
            if part.role=="accessory" && part.source_property.as_deref()
                .and_then(crate::accessory_slot_from_property).is_none() {
                return Err("accessory publication requires exact legacy provenance upgrade".into());
            }
            let remove=part.role=="accessory" && part.source_property.as_deref()==Some(property.as_str());
            if remove {
                if mapped.is_some(){return Err("accessory publication retained a replaced slot".into());}
            } else {
                if *mapped!=Some(next){return Err("accessory publication removed or reordered another renderer".into());}
                next+=1;
            }
        }
        if added.iter().any(|part|part.role!="accessory"
            || part.source_property.as_deref()!=Some(property.as_str())) {
            return Err("accessory publication contains another source property".into());
        }
        let export=self.skel_export.as_ref().ok_or("accessory publication requires a prepared live rig")?;
        // This validates all export arrays/map before changing either state.
        export.validate_part_replacement(retained,exports)?;
        Ok(next)
    }

    #[cfg(test)]
    pub(crate) fn preview_residue_value(bytes:&[u8])->Result<serde_json::Value,String>{
        use bincode::Options;
        let snapshot:PreviewSnapshot=bincode::DefaultOptions::new().with_fixint_encoding()
            .with_limit(crate::portable::MAX_BYTES).reject_trailing_bytes().deserialize(bytes).map_err(|e|e.to_string())?;
        let mut value=serde_json::to_value(snapshot).map_err(|e|e.to_string())?;
        // These two typed fields are HashSets, so JSON represents their
        // membership as randomly ordered arrays. All actual ordered arrays
        // (bones, weights, vertices and UVs) must retain their exact order.
        for part in value["session"]["parts"].as_array_mut().ok_or("missing snapshot parts")?{
            if let Some(runtime)=part.get_mut("runtime_accessory").and_then(|v|v.as_object_mut()){
                for field in ["implanted_bones","removed_accessory_bones"]{
                    runtime.get_mut(field).and_then(|v|v.as_array_mut()).ok_or("missing accessory membership set")?
                        .sort_by_key(|v|v.as_i64().expect("serialized i64 membership"));
                }
            }
        }
        Ok(value)
    }
    fn head_main_alpha_compatible(material:Option<&crate::unity::MeshMaterial>,png:&[u8])->bool {
        // An opaque specialization may only retain its depth-writing blend
        // state when the replacement MainTex still proves alpha=1.
        if !material.is_some_and(|m|m.float("_OKNativeAlphaOpaque")==Some(1.)){return true;}
        crate::teximg::load_from_memory(png).ok().is_some_and(|p|p.to_rgba8().pixels().all(|v|v[3]==255))
    }
    pub(crate) fn head_texture_snapshot_delta(before:&crate::portable_resources::SplitSnapshot,
        after:&crate::portable_resources::SplitSnapshot)->Result<HeadTextureDelta,String>{
        use bincode::Options;
        let decode=|s:&crate::portable_resources::SplitSnapshot|bincode::DefaultOptions::new().with_fixint_encoding()
            .with_limit(crate::portable::MAX_BYTES).reject_trailing_bytes().deserialize::<PreviewSnapshot>(&s.residue).map_err(|e|e.to_string());
        let old=decode(before)?;let new=decode(after)?;
        if old.session.parts.len()!=new.session.parts.len()||old.session.shape_body!=new.session.shape_body||old.session.shape_face!=new.session.shape_face{
            return Err("head texture preparation changed model layout".into());
        }
        let reference=|s:&crate::portable_resources::SplitSnapshot,index:usize,field:&str|
            s.references.iter().find(|r|r.part==Some(index)&&r.field==field).map(|r|r.id.clone());
        let texture=|index:usize,field:&str|->Result<Option<Vec<u8>>,String>{
            let Some(id)=reference(after,index,field)else{return Ok(None)};
            let bytes=after.unique.get(&id).or_else(||before.unique.get(&id)).ok_or("head patch texture is not prepared")?;
            bincode::deserialize(bytes).map(Some).map_err(|e|e.to_string())
        };
        let mut parts=Vec::new();
        for(index,(a,b))in old.session.parts.iter().zip(&new.session.parts).enumerate(){
            let same=["png","shader_textures:_MainTex","eye_texture_0","eye_texture_1"].iter().all(|f|reference(before,index,f)==reference(after,index,f));
            if same&&a.runtime_textures==b.runtime_textures{continue;}
            if a.role!="head"||a.name!=b.name||a.shader_kind!=b.shader_kind||!matches!(a.shader_kind,0|6|11)||a.item_draw.is_some(){
                return Err(format!("head patch requires a new source program: {}",a.name));
            }
            parts.push(HeadTextureDeltaPart{index,name:b.name.clone(),shader_kind:b.shader_kind,
                png:texture(index,"png")?.ok_or("head patch has no main texture")?,runtime_textures:b.runtime_textures.clone(),
                eye_textures:if b.eye_draw.is_some(){Some([texture(index,"eye_texture_0")?,texture(index,"eye_texture_1")?])}else{None}});
        }
        Ok(HeadTextureDelta{part_count:new.session.parts.len(),shape_body:new.session.shape_body,
            shape_face:new.session.shape_face,parts})
    }
    pub(crate) fn validate_head_texture_delta(&self,delta:&HeadTextureDelta)->Result<(),String>{
        if self.parts.len()!=delta.part_count||self.shape_body!=delta.shape_body||self.shape_face!=delta.shape_face{
            return Err("head patch belongs to a different character shape/layout".into());
        }
        let mut indices=std::collections::BTreeSet::new();
        for d in &delta.parts{
            let p=self.parts.get(d.index).ok_or("head patch index out of bounds")?;
            if !indices.insert(d.index)||p.role!="head"||p.name!=d.name||p.shader_kind!=d.shader_kind||
                p.eye_draw.is_some()!=d.eye_textures.is_some()||p.item_draw.is_some()||!matches!(p.shader_kind,0|6|11)||d.png.is_empty(){
                return Err(format!("head patch renderer mismatch: {}",d.name));
            }
            if p.shader_kind==11&&!Self::head_main_alpha_compatible(p.source_material.as_ref(),&d.png){
                return Err("head texture changes opaque MainAlpha specialization".into());
            }
        }
        Ok(())
    }
    pub(crate) fn apply_head_texture_delta(&mut self,delta:&HeadTextureDelta)->Result<(),String>{
        self.validate_head_texture_delta(delta)?;
        for d in &delta.parts{let p=&mut self.parts[d.index];p.png=Some(d.png.clone());p.runtime_textures=d.runtime_textures.clone();
            if p.shader_kind==11{p.shader_textures.insert("_MainTex".into(),d.png.clone());}
            if let(Some(eye),Some(textures))=(&mut p.eye_draw,&d.eye_textures){eye.textures=textures.clone();}}
        Ok(())
    }
    /// Texture-only Maker edits retain the live skeleton, morphs, animation
    /// clocks, solver state and GPU stream identities. Validate the complete
    /// source transaction before committing any replacement.
    pub(crate) fn head_texture_changes(&self,source:&Self)->Result<Vec<usize>,String>{
        // Compare the sliders each side is shaped with, not the stored `shape_body`: the two may hold different kinds
        // of value for the same character (b98a5edcb). An opened card keeps the raw sliders and its `pushup`
        // (applied when shaping); a session read back from cache bytes (`SessionBlob`) keeps the sliders with Pushup
        // already applied and `pushup: None`. `shaping_body` applies each side's own Pushup once (none for the cached
        // one), so a Pushup card compares equal either way. Applying one side's Pushup to the other would push twice.
        if self.parts.len()!=source.parts.len()||self.shaping_body(&self.shape_body)!=source.shaping_body(&source.shape_body)||self.shape_face!=source.shape_face {
            return Err("appearance changed model layout or shape".into());
        }
        let mut changed=Vec::new();
        for(index,(a,b))in self.parts.iter().zip(&source.parts).enumerate(){
            if a.role!=b.role||a.name!=b.name||a.rest_positions!=b.rest_positions||a.indices!=b.indices||
                a.shader_kind!=b.shader_kind||a.blend!=b.blend||a.render_visible!=b.render_visible {
                return Err(format!("appearance changed geometry/material layout: {}",a.name));
            }
            if a.png==b.png&&a.runtime_textures==b.runtime_textures&&
                (a.shader_kind!=11||a.shader_textures.get("_MainTex")==b.shader_textures.get("_MainTex"))&&
                a.eye_draw.as_ref().map(|e|&e.textures)==b.eye_draw.as_ref().map(|e|&e.textures){continue;}
            if a.role!="head"||a.item_draw.is_some()||a.eye_draw.is_some()!=b.eye_draw.is_some()||!matches!(a.shader_kind,0|6|11){
                return Err(format!("appearance requires a full renderer replacement: {}",a.name));
            }
            if a.shader_kind==11&&(a.source_material.as_ref().and_then(|m|m.float("_OKNativeAlphaOpaque"))!=b.source_material.as_ref().and_then(|m|m.float("_OKNativeAlphaOpaque"))||
                !b.png.as_ref().is_some_and(|png|Self::head_main_alpha_compatible(a.source_material.as_ref(),png))){
                return Err("appearance changes opaque MainAlpha specialization".into());
            }
            changed.push(index);
        }
        Ok(changed)
    }
    pub(crate) fn copy_head_textures(&mut self,source:&Self,indices:&[usize]){
        for &index in indices {let a=&mut self.parts[index];let b=&source.parts[index];
            a.png=b.png.clone();a.runtime_textures=b.runtime_textures.clone();
            if a.shader_kind==11{if let Some(png)=&b.png{a.shader_textures.insert("_MainTex".into(),png.clone());}}
            if let(Some(a),Some(b))=(&mut a.eye_draw,&b.eye_draw){a.textures=b.textures.clone();}
        }
    }
    /// The body dynamics that run: the Yure policy's (all without one) less those the scene holds off.
    pub(crate) fn dynamics_active(&self)->[bool;4] {
        std::array::from_fn(|k|self.yure_policy.map_or(true,|p|p.active[k])&&!self.dynamics_held[k])
    }
    /// ChaControl.playDynamicBoneBust(kind, enabled): holds a bust or hip chain still (on the animated pose) or lets it
    /// move again (its particle history restarted on the current pose). `false` for a kind outside 0..=3.
    pub fn set_body_dynamic_enabled(&mut self,kind:usize,enabled:bool)->bool {
        if kind>3 {return false;}
        self.dynamics_held[kind]=!enabled;
        let active=self.dynamics_active();
        if let (Some(runtime),Some(body))=(&mut self.body_dynamic_runtime,&mut self.body_skel) {runtime.set_actives(body,active);}
        true
    }
    pub(crate) fn set_yure_policy(&mut self,policy:crate::anim::yure::Policy) {
        if let (Some(runtime),Some(body))=(&mut self.body_dynamic_runtime,&mut self.body_skel) {
            runtime.set_actives(body,[true;4]); // LoadExcel.ResetShape precedes Proc.
            runtime.set_actives(body,std::array::from_fn(|k|policy.active[k]&&!self.dynamics_held[k]));
        }
        self.yure_policy=Some(policy);
        // The first Studio action can be H, before any Animator/shape frame.
        // A body-only baseline would make reset_animator_pose erase the head.
        if self.shaped_baselines_missing() {
            let body=self.shape_body.clone();let face=self.shape_face.clone();
            self.apply_shape(&body,&face);
            return;
        }
        let Some(mut shaped)=self.body_rest.clone() else {return;};
        let shaping=self.shaping_body(&self.shape_body);
        crate::shape::apply_body_shape_keys_masked(&mut shaped,&self.body_keys,&shaping,&self.correct,
            self.sex,self.type_bone,self.nip_stand_rate,policy.shapes);
        crate::pose::assigned_weights_remap(&mut shaped);
        self.body_shaped=Some(shaped.clone());
        if let Some(runtime)=&mut self.body_dynamic_runtime {
            let names:Vec<String>=self.abm.iter().map(|b|b.name.clone()).collect();
            let base=crate::pose::capture_baseline(&shaped,&names);
            crate::pose::apply_abm(&mut shaped,&self.abm,0,&base);
            let fresh=self.body_dynamics.runtime(&mut shaped,self.sex,self.bust_softness,self.bust_weight,
                self.shape_body.get(4).copied().unwrap_or(0.5));
            runtime.refresh_breast_references(fresh);
        }
    }
    pub(crate) fn step_eye_look(&mut self,target:[f32;3],pattern:usize,dt:f32,enabled:bool)->Option<[f32;3]> {
        let c=self.eye_look_config.as_ref()?;
        let basis=crate::eye_look::Basis::from_session(self,c)?;
        if self.eye_look_runtime.is_none() {self.eye_look_runtime=crate::eye_look::Runtime::from_session(self,c);}
        let runtime=self.eye_look_runtime.as_mut()?;
        if !runtime.step(c,&basis,target,pattern,dt,enabled,None) {return None;}
        // Only source-referenced auxiliary transforms rotate. They are siblings
        // of the actual iris bones in the selected rigs, not face overrides.
        if let Some(head)=self.head_skel.as_mut() {
            for (i,eye) in c.eyes.iter().enumerate() {
                if let Some(t)=head.tfs.values_mut().find(|t|t.name==eye.name) {t.rot=runtime.fixed[i];}
            }
            crate::pose::assigned_weights_remap(head);
        }
        self.face_runtime.eye_look_shown=runtime.look().map(|look|(runtime.rates,look));
        Some(runtime.rates)
    }
    /// Clothes thickness per body capsule for the clothed collision layer; recomputed only when the worn meshes change.
    fn cloth_thickness(&self) -> (Vec<f32>, [f32; 3]) {
        use std::hash::{Hash, Hasher};
        // (outfit signature, result, calls left before a retry: garments not skinned yet measure as nothing).
        static CACHE: std::sync::OnceLock<std::sync::Mutex<HashMap<u64, (u64, (Vec<f32>, [f32; 3]), u32)>>> = std::sync::OnceLock::new();
        // Measured once per outfit in the current pose: capsules and meshes from the same live skeleton.
        let Some(skel) = self.body_skel.as_ref() else { return (Vec::new(), [-2.0, 0.0, 0.0]); };
        let is_skin = |p: &SessionPart| p.name.to_ascii_lowercase().starts_with("o_body");
        let excluded = |p: &SessionPart| { let n = p.name.to_ascii_lowercase();
            ["o_tang", "o_tooth", "o_mnpa", "o_mnpb", "o_mnpk", "o_dankon", "o_gomu", "o_shadowcaster"].iter().any(|x| n.starts_with(x)) };
        // On the body skeleton: GPU-skinned body/garments (skel_kind 1), and garments with their own dynamic rig that
        // follow the clothes (coordinated private rigs, CPU-skinned every frame). Hair/accessories are not clothes.
        // The skin (body mesh on the body skeleton) and the garments (role clothes_*: their own rigs, CPU-skinned every
        // frame). Hair and accessories are what rests on them, not part of them.
        let worn: Vec<&SessionPart> = self.parts.iter().filter(|p| p.render_visible && !excluded(p)
            // Shoes only cover the far end of the shin capsule: counting them would thicken the whole shin.
            && ((p.runtime_accessory.is_none() && p.skel_kind == 1 && is_skin(p)) || (p.role.starts_with("clothes") && p.role != "clothes_shoes"))).collect();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        for p in &worn { p.role.hash(&mut h); p.name.hash(&mut h); p.rest_positions.len().hash(&mut h); p.positions.is_empty().hash(&mut h); }
        let signature = h.finish();
        let key = self as *const Self as u64;
        let cache = CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()));
        if let Ok(mut c) = cache.lock() {
            if let Some((sig, t, retry)) = c.get_mut(&key) {
                if *sig == signature && *retry == 0 { return t.clone(); }
                if *sig == signature { *retry -= 1; if *retry > 0 { return t.clone(); } }
            }
        }
        let skinned: Vec<(bool, Vec<[f32; 3]>)> = worn.iter().map(|p| {
            if p.runtime_accessory.is_some() { return (true, p.positions.clone()); } // a garment rig: skinned this frame
            // Same palette as the renderer: bone world x the mesh's own bind pose.
            let (worlds, binds) = (&skel.worlds, &p.bind_poses);
            let positions = p.rest_positions.iter().enumerate().filter_map(|(i, v)| {
                let (w, b) = (p.weights.get(i)?, p.bone_idx.get(i)?);
                let mut out = [0.0f32; 3]; let mut total = 0.0;
                for k in 0..4 {
                    let bone = b[k] as usize;
                    if w[k] <= 0.0 || bone >= worlds.len() || bone >= binds.len() { continue; }
                    let q = crate::pose::mat_vec(&crate::pose::mat_mul_pub(&worlds[bone], &binds[bone]), *v);
                    for a in 0..3 { out[a] += q[a] * w[k]; }
                    total += w[k];
                }
                (total > 0.5).then(|| [out[0] / total, out[1] / total, out[2] / total])
            }).collect();
            (!is_skin(p), positions)
        }).collect();
        let parts: Vec<(bool, &[[f32; 3]])> = skinned.iter().map(|(c, v)| (*c, v.as_slice())).collect();
        let thickness = crate::dbone::cloth_layer_thickness(skel, &parts);
        // Garments worn but none of their vertices measured: their rigs have not been skinned yet; measure again later.
        let unready = thickness.1[2] < 1.0 && worn.iter().any(|p| p.role.starts_with("clothes"));
        if let Ok(mut c) = cache.lock() { c.insert(key, (signature, thickness.clone(), if unready { 30 } else { 0 })); }
        thickness
    }
    /// Her posed colliders, for the read-only overlay. The flags are resolved the way the dynamics pass
    /// resolves them every frame (`update_dynamic_accessories_pass`), not read off the configured defaults:
    /// the overlay has to draw what the solver is colliding against. Reads nothing else and writes nothing.
    pub(crate) fn body_collider_report(&self) -> crate::dbone::ColliderReport {
        let studio = crate::anim::clip_expression_bone_mode(&self.game_root, &self.anim_clip, self.anim_scene_mode);
        let flags = self.collider_settings.resolve(studio, self.collider_overrides);
        crate::dbone::collider_report(self.body_skel.as_ref(), &self.body_colliders, flags)
    }
    fn update_clothes_dynamics(&mut self, dt: f32) {self.update_clothes_dynamics_from(dt,false)}
    /// `carry`: a still character's body was edited, the chains go along with their bones instead of swinging to them.
    fn update_clothes_dynamics_from(&mut self, dt: f32, carry: bool) {
        if std::env::var("OK_NODB").is_ok() || std::env::var("OK_NO_CLOTH_DYNAMICS").ok().as_deref()==Some("1") || self.clothes_dynamics.is_empty() { return; }
        let studio = crate::anim::clip_expression_bone_mode(&self.game_root, &self.anim_clip, self.anim_scene_mode);
        let flags = self.collider_settings.resolve(studio, self.collider_overrides);
        let group = self as *const Self as u64;
        let physx = self.physx_secondary;
        let cloth = self.cloth_thickness();
        let Some(body) = &mut self.body_skel else { return; };
        let _group = crate::px::enter_group(group, physx);
        let _solver = crate::px::enter_solver(self.physics.solver(Some(crate::okphysics::CLOTHES), crate::px::PhysicsComponent::Clothes));
        crate::dbone::publish_body_proxy(group, body, &cloth);
        // KKS_Colliders edits the live component; it does not restart its particles.
        if let Some((old,_))=&mut self.clothes_dynamic_runtime {*old=flags;}
        if self.clothes_dynamic_runtime.is_none() {
            let mut setup = self.body_shaped.clone().unwrap_or_else(|| body.clone());
            let names: Vec<String> = self.abm.iter().map(|b| b.name.clone()).collect();
            let base = crate::pose::capture_baseline(&setup, &names);
            crate::pose::apply_abm(&mut setup, &self.abm, 0, &base);
            if let Some(mut state) = crate::dbone::AttachedDynamicSet::new_unsettled(&self.clothes_dynamics, &setup, &crate::pose::ident()) {
                state.mark_skin_chains();
                state.configure_shared_clothes_colliders(body, &self.body_colliders, flags);
                // A few steps only bring them from their setup pose to where she is.
                let steps = if std::mem::take(&mut self.wardrobe_quick_settle) { 12 } else { 240 };
                for _ in 0..steps {
                    state.sync_shared_pose(body); state.configure_shared_clothes_colliders(body, &self.body_colliders, flags);
                    state.step_on_animated_pose(1.0 / 60.0);
                }
                if let Ok(path) = std::env::var("OK_PX_CHAINS") {
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) { let _ = write!(f, "session {group:x}\n{}", state.describe_chains()); }
                }
                self.clothes_dynamic_runtime = Some((flags, state));
            }
        }
        if let Some((_, state)) = &mut self.clothes_dynamic_runtime {
            use crate::okanim::prof;
            let t = std::time::Instant::now();
            state.sync_shared_pose(body);
            prof::add(22, t);
            let t = std::time::Instant::now();
            state.configure_shared_clothes_colliders(body, &self.body_colliders, flags);
            prof::add(23, t);
            let t = std::time::Instant::now();
            if carry {
                // Along with their bones first; then a few steps, for what only a step does: a waist, hip or thigh made
                // wider pushes the skirt out through its colliders.
                state.carry_to_pose();
                for _ in 0..clothes_edit_steps() {
                    state.step_on_animated_pose(1.0 / 60.0);
                    state.sync_shared_pose(body);
                    state.configure_shared_clothes_colliders(body, &self.body_colliders, flags);
                }
            }
            state.step_on_animated_pose(dt);
            prof::add(24, t);
            let t = std::time::Instant::now();
            state.copy_simulated_pose_filtered(body, dt == 0.0);
            prof::add(25, t);
        }
    }
    /// IllusionFixes skips Ver02's phantom iteration when a frame has no
    /// elapsed time. Portable playback clears game_root, so a DLL lookup
    /// cannot run; treating that as "plugin absent" wrote the warmed
    /// particle pose onto every body chain during static ApplyShape.
    /// T-pose is that rebuild. An empty root honors the skip. A real
    /// game directory still follows its own plugin, and dt>0 still simulates.
    fn ver02_honors_dynamic_bones_fix(&self) -> bool {
        if self.game_root.as_os_str().is_empty() { return true; }
        crate::dbone::dynamic_bones_fix_enabled(&self.game_root)
    }
    fn update_body_dynamics(&mut self, dt: f32) { self.update_body_dynamics_from(dt, false); }
    /// `settle`: she stands still and was edited, so a bust given another weight hangs as that at once.
    fn update_body_dynamics_from(&mut self, dt: f32, settle: bool) {
        if std::env::var("OK_NODB").is_ok() { return; }
        let studio = crate::anim::clip_expression_bone_mode(&self.game_root, &self.anim_clip, self.anim_scene_mode);
        let flags = self.collider_settings.resolve(studio, self.collider_overrides);
        if self.body_dynamic_runtime.as_ref().is_some_and(|r| r.collider_flags() != Some(flags)) {
            if let (Some(runtime),Some(shaped))=(&mut self.body_dynamic_runtime,&self.body_shaped) {
                runtime.configure_colliders(shaped,flags,self.shape_body.get(4).copied().unwrap_or(0.5));
            }
        }
        let honors_dynamic_bones_fix = self.ver02_honors_dynamic_bones_fix();
        let group = self as *const Self as u64;
        let physx = self.physx_secondary;
        let cloth = self.cloth_thickness();
        let held = (self.yure_policy.is_some()||self.dynamics_held.contains(&true)).then(||self.dynamics_active());
        let Some(sk) = self.body_skel.as_mut() else { return; };
        if self.body_dynamics.len() == 0 { return; }
        let _group = crate::px::enter_group(group, physx);
        let _solver = crate::px::enter_solver(self.physics.solver(Some(crate::okphysics::BODY), crate::px::PhysicsComponent::Body));
        crate::dbone::publish_body_proxy(group, sk, &cloth);
        if self.body_dynamic_runtime.is_none() {
            let mut shaped = self.body_shaped.clone().unwrap_or_else(|| sk.clone());
            let names: Vec<String> = self.abm.iter().map(|b| b.name.clone()).collect();
            let base = crate::pose::capture_baseline(&shaped, &names);
            crate::pose::apply_abm(&mut shaped, &self.abm, 0, &base);
            let mut runtime = self.body_dynamics.runtime(&mut shaped, self.sex, self.bust_softness,
                self.bust_weight, self.shape_body.get(4).copied().unwrap_or(0.5));
            runtime.suppress_skip_update(honors_dynamic_bones_fix);
            runtime.configure_colliders(&shaped, flags, self.shape_body.get(4).copied().unwrap_or(0.5));
            if let Some(active)=held {runtime.set_actives(&mut shaped,active);}
            let animated = sk.clone();
            for _ in 0..crate::dbone::ver02::SETTLE_STEPS {
                *sk = animated.clone(); runtime.step(sk, 1.0 / 60.0);
            }
            *sk = animated;
            self.body_dynamic_runtime = Some(runtime);
        }
        let runtime=self.body_dynamic_runtime.as_mut().unwrap();
        if settle {runtime.settle_retuned(sk);}
        runtime.step(sk, dt);
        crate::dbone::step_ragdoll(group, sk, dt);
    }

    pub(crate) fn reset_dynamic_accessories(&mut self) {
        for part in &mut self.parts {
            if let Some(runtime) = &mut part.runtime_accessory { runtime.reset(); }
        }
    }

    /// Her clothes' and accessories' DynamicBone chains as simulated now (ok_session_dynamic_chains_json): each with the
    /// part (or "clothes" for the shared clothes set) it belongs to.
    pub(crate) fn dynamic_chains_report(&self) -> serde_json::Value {
        let body = self.body_skel.as_ref();
        let mut out = Vec::new();
        if let Some((_, set)) = &self.clothes_dynamic_runtime {
            for chain in set.report(body) { out.push(serde_json::json!({"owner": "clothes", "chain": chain})); }
        }
        for part in &self.parts {
            let Some(set) = part.runtime_accessory.as_ref().and_then(|r| r.state.as_ref()) else { continue; };
            for chain in set.report(body) { out.push(serde_json::json!({"owner": part.name, "chain": chain})); }
        }
        serde_json::Value::Array(out)
    }

    pub(crate) fn update_dynamic_accessories(&mut self, dt: f32) {
        self.update_dynamic_accessories_impl(dt, crate::anim::is_shared_root(&self.game_root));
    }

    fn update_dynamic_accessories_impl(&mut self, dt: f32, palette_only: bool) {
        self.update_dynamic_accessories_dispatch(dt,palette_only,true);
    }

    fn update_dynamic_accessories_dispatch(&mut self, dt:f32,palette_only:bool,parallel:bool) {
        self.update_dynamic_accessories_dispatch_observed(dt,palette_only,parallel,None);
    }

    fn update_dynamic_accessories_dispatch_observed(&mut self,dt:f32,palette_only:bool,parallel:bool,observer:Option<crate::ffi::PrivateSkinObserver>) {
        self.update_dynamic_accessories_filtered(dt,palette_only,parallel,observer,&[]);
    }
    /// The display's hidden parts (one byte a part, nonzero hidden). A part shown again has its chains started over.
    pub(crate) fn set_parts_hidden(&mut self,mask:&[u8]) {
        let was=std::mem::take(&mut self.hidden_parts);
        self.hidden_parts=(0..self.parts.len()).map(|i|mask.get(i).is_some_and(|&m|m!=0)).collect();
        for (index,part) in self.parts.iter_mut().enumerate() {
            if was.get(index).copied().unwrap_or(false)&&!self.hidden_parts[index] {if let Some(runtime)=part.runtime_accessory.as_mut(){runtime.reset();}}
        }
    }
    fn update_dynamic_accessories_filtered(&mut self,dt:f32,palette_only:bool,parallel:bool,observer:Option<crate::ffi::PrivateSkinObserver>,excluded:&[usize]) {
        self.update_dynamic_accessories_pass(dt,palette_only,parallel,observer,excluded,AccPass::All,None);
    }

    /// Her accessories that read none of the bones her clothes chains move (those particles and all under them): what
    /// they do this frame does not wait on her clothes, so they are solved while those run (finish_paired_dynamics_filtered).
    /// None: none of them, or her colliders or her body proxy hang on such a bone (they would differ). OK_ACC_EARLY=0: none.
    /// Her parts as the accessory pass reads them apart from the pose: which are worn and hidden, settled, their rigs,
    /// sockets and placement, her colliders' layout, her clothes chains (AccCache).
    fn acc_fingerprint(&self,flags:crate::dbone::game_colliders::Flags)->u64 {
        use std::hash::{Hash,Hasher};
        let mut h=std::collections::hash_map::DefaultHasher::new();
        self.parts.len().hash(&mut h);self.hidden_parts.hash(&mut h);flags.hash(&mut h);
        for p in &self.parts {
            p.role.hash(&mut h);p.source_property.hash(&mut h);p.rest_positions.len().hash(&mut h);
            let Some(r)=&p.runtime_accessory else {0u8.hash(&mut h);continue;};
            1u8.hash(&mut h);r.coordinated.hash(&mut h);r.copy_weights_body.hash(&mut h);r.parent_key.hash(&mut h);
            for row in &r.local_placement {for v in row {v.to_bits().hash(&mut h);}}
            r.body_bridges.hash(&mut h);
            r.source.deferred_dbones.as_ref().map(|d|d.is_empty()).hash(&mut h);
            r.source.smr_skel.as_ref().map(|s|s.names.len()).hash(&mut h);
            r.state.as_ref().map(|s|(s.chain_count(),s.skel.names.len())).hash(&mut h);
        }
        // 扩展挂点（`okAp`）也是这一组饰品组态的一部分：改了它，父先算的那个顺序要跟着失效。
        // 空的时候这只是多 hash 一个固定值（键整体换一次，快取失效一次，不影响正确性）。
        crate::acc_parent_ext::ext_fingerprint_rows(&self.acc_parents).hash(&mut h);
        self.body_colliders.layout_hash(&mut h);
        self.body_skel.as_ref().map(|b|b.tfs.len()).hash(&mut h);
        self.clothes_dynamic_runtime.as_ref().map(|(_,s)|s.particle_ids()).hash(&mut h);
        h.finish()
    }

    fn early_accessories(&mut self,dt:f32,flags:crate::dbone::game_colliders::Flags)->Option<Vec<bool>> {
        if !(dt>0.)||std::env::var("OK_ACC_EARLY").ok().as_deref()==Some("0")||std::env::var("OK_NODB").is_ok()
            ||std::env::var("OK_NO_CLOTH_DYNAMICS").ok().as_deref()==Some("1")||self.clothes_dynamics.is_empty() {return None;}
        let t=std::time::Instant::now();
        let key=acc_cache_on().then(||self.acc_fingerprint(flags));
        if let (Some(key),Some((was,early)))=(key,self.acc_cache.early.as_ref()) {
            if *was==key {let early=early.clone();crate::okanim::prof::add(35,t);return early;}
        }
        let early=self.early_accessories_now(flags);
        if let Some(key)=key {self.acc_cache.early=Some((key,early.clone()));}
        crate::okanim::prof::add(35,t);
        early
    }

    fn early_accessories_now(&self,flags:crate::dbone::game_colliders::Flags)->Option<Vec<bool>> {
        let (_,state)=self.clothes_dynamic_runtime.as_ref()?;
        let body=self.body_skel.as_ref()?;
        let mut children:HashMap<i64,Vec<i64>>=HashMap::new();
        for (id,tf) in &body.tfs {if let Some(p)=tf.parent.filter(|p|p!=id) {children.entry(p).or_default().push(*id);}}
        let mut moved:std::collections::HashSet<i64>=std::collections::HashSet::new();
        let mut stack=state.particle_ids();
        while let Some(id)=stack.pop() {if moved.insert(id) {if let Some(c)=children.get(&id) {stack.extend(c.iter().copied());}}}
        if moved.is_empty() {return None;}
        let names:std::collections::HashSet<String>=moved.iter().filter_map(|id|body.tfs.get(id)).map(|tf|tf.name.to_ascii_lowercase()).collect();
        let hit=|n:&str|names.contains(&n.to_ascii_lowercase());
        if PROXY_BONES.iter().any(|n|hit(n)) {return None;}
        if crate::dbone::CharacterColliderFrame::new(body,&self.body_colliders,flags).bone_ids().iter().any(|id|moved.contains(id)) {return None;}
        let hidden=|index:usize|self.hidden_parts.get(index).copied().unwrap_or(false);
        // Why each is not early (None: it is).
        let why:Vec<Option<String>>=self.parts.iter().enumerate().map(|(index,part)|{
            let Some(r)=&part.runtime_accessory else {return Some("no runtime".into());};
            if r.coordinated {return Some("coordinated".into());}
            if hidden(index)||r.state.is_none()||r.source.deferred_dbones.is_none() {return Some("hidden or unsettled".into());}
            if hit(&r.parent_key)||hit("cf_s_head") {return Some(format!("parent {}",r.parent_key));}
            if let Some((_,n))=r.body_bridges.iter().find(|(_,n)|hit(n)) {return Some(format!("bridge {n}"));}
            // Only the slots its vertices are weighted to (a garment's rig lists her skirt bones it never uses).
            if r.copy_weights_body {
                let Some(smr)=r.source.smr_skel.as_ref() else {return Some("no rig".into());};
                let mut used=vec![false;smr.names.len()];
                for (b,w) in r.source.bone_idx.iter().zip(&r.source.weights) {for (b,w) in b.iter().zip(w) {if *w>0. {let Some(u)=used.get_mut(*b as usize) else {return Some("slot out of rig".into());};*u=true;}}}
                let slot_hit=|names:&[String]|if names.len()!=used.len() {Some("rig size".to_string())} else {names.iter().zip(&used).find(|(n,u)|**u&&hit(n)).map(|(n,_)|format!("slot {n}"))};
                if let Some(w)=r.state.as_ref().and_then(|s|slot_hit(&s.skel.names)).or_else(||slot_hit(&smr.names)) {return Some(w);}
            }
            None
        }).collect();
        let early:Vec<bool>=why.iter().map(Option::is_none).collect();
        if let Ok(path)=std::env::var("OK_ACC_EARLY_LOG") {
            static LOGGED:std::sync::Mutex<Vec<usize>>=std::sync::Mutex::new(Vec::new());
            let key=self as *const Self as usize;
            if !LOGGED.lock().unwrap().contains(&key) {LOGGED.lock().unwrap().push(key);
                use std::io::Write;
                if let Ok(mut f)=std::fs::OpenOptions::new().create(true).append(true).open(path) {
                    for (index,part) in self.parts.iter().enumerate().filter(|(_,p)|p.runtime_accessory.is_some()) {
                        let _=writeln!(f,"session={key:x} index={index} early={} role={} name={} why={}",early[index],part.role,part.name,why[index].as_deref().unwrap_or("-"));
                    }
                }
            }
        }
        early.iter().any(|e|*e).then_some(early)
    }

    /// Her clothes chains one step on `pose` (her body as it is before they move it), without writing it back.
    fn step_clothes_alone(state:&mut crate::dbone::AttachedDynamicSet,pose:&Skeleton,colliders:&crate::dbone::BodyColliderSet,
        flags:crate::dbone::game_colliders::Flags,dt:f32,group:u64,physx:bool,solver:crate::px::Solver) {
        use crate::okanim::prof;
        let _group=crate::px::enter_group(group,physx);
        let _solver=crate::px::enter_solver(solver);
        let t=std::time::Instant::now();state.sync_shared_pose(pose);prof::add(22,t);
        let t=std::time::Instant::now();state.configure_shared_clothes_colliders(pose,colliders,flags);prof::add(23,t);
        let t=std::time::Instant::now();state.step_on_animated_pose(dt);prof::add(24,t);
    }

    /// One pass over her accessories: all of them, the ones `early_accessories` chose (while her clothes chains run), or
    /// the rest after them.
    fn update_dynamic_accessories_pass(&mut self,dt:f32,palette_only:bool,parallel:bool,observer:Option<crate::ffi::PrivateSkinObserver>,excluded:&[usize],pass:AccPass,lent:Option<(&Skeleton,&crate::dbone::BodyColliderSet)>) {
        // Native trace (-OKNativeTrace) covers this pass end to end, so a gap in it is provably *between* scopes and the
        // waits are named on their own (65..73, KKRustExtract.cpp NativeTraceNames): AccPrepare, AccCoverSetup, AccItem
        // (one accessory's solve), AccJoinWait (this thread in rayon::scope_fifo: its exclusive time is waiting for the
        // pool, the items it ran itself are AccItem under it), AccSerial, AccSequential, AccFollow, AccFollowWait,
        // AccFollowItem; inside an item (74..78): AccRender (its physics and skinning), AccCover, AccJiggleFollow, AccClothPx,
        // AccClothGpuMoves. A pair frame's critical path ran 2 ms here with no name (2026-12-16, Docs/H_SCENE_120FPS_PLAN.md).
        let prepare_trace=crate::native_profile::Scope::new(65);
        let t_prepare=std::time::Instant::now();
        let policy=AccessoryFramePolicy::read();
        let studio = crate::anim::clip_expression_bone_mode(&self.game_root, &self.anim_clip, self.anim_scene_mode);
        let flags = self.collider_settings.resolve(studio, self.collider_overrides);
        let group = self as *const Self as u64;
        let physx = self.physx_secondary;
        let body = lent.map(|l|l.0).or(self.body_skel.as_ref());let collider_set=lent.map_or(&self.body_colliders,|l|l.1);
        // The early pass: published before her clothes chains ran (the same capsules: none of them moves).
        if let Some(sk) = body.filter(|_|!pass.early()) { let _group = crate::px::enter_group(group, physx); crate::dbone::publish_body_proxy(group, sk, &self.cloth_thickness()); }
        let clothes_body=self.clothes_dynamic_runtime.as_ref().map(|(_,state)|&state.skel).or(body);
        let head = self.head_full_posed.as_ref().or(self.head_skel.as_ref());
        // Private rigs own independent particle histories. Prepare immutable
        // character colliders once, then solve each renderer on the pool.
        let needs_frame=|coordinated|self.parts.iter().any(|p|p.runtime_accessory.as_ref().is_some_and(|r|r.coordinated==coordinated&&r.source.deferred_dbones.as_ref().is_some_and(|d|!d.is_empty())));
        let frames_trace=crate::native_profile::Scope::new(44);
        let body_frame=body.filter(|_|needs_frame(false)).map(|sk|crate::dbone::CharacterColliderFrame::new(sk,collider_set,flags));
        let clothes_frame=clothes_body.filter(|_|!pass.early()&&needs_frame(true)).map(|sk|crate::dbone::CharacterColliderFrame::new(sk,collider_set,flags));
        let colliders=collider_set;
        // Body pose is immutable throughout the joined renderer pass. Palette-only
        // dynamics do not consume skin matrices and must not pay this preparation.
        let assigned_body=if palette_only{None}else{AssignedWorldFrame::prepare(body,&self.parts,false)};
        let assigned_clothes=if palette_only||pass.early(){None}else{AssignedWorldFrame::prepare(clothes_body,&self.parts,true)};
        drop(frames_trace);
        // One accessory drawn by several renderers simulates the same bones once per renderer. Each measured the
        // mesh thickness of its own renderer only; with different radii against the partner's body the copies of a
        // strand parted and crossed each other (bangs "fighting"). Every copy uses the largest thickness of the bone.
        // Done in the early pass for all of them, before any is solved.
        // AccCache: her parts as they were the last time these were worked out (None: OK_ACC_CACHE=0).
        let t_key=std::time::Instant::now();
        let key=acc_cache_on().then(||self.acc_fingerprint(flags));
        crate::okanim::prof::add(36,t_key);
        // Once the largest is on every copy, doing it again changes nothing until her parts change.
        if !matches!(pass,AccPass::Late(_))&&(key.is_none()||self.acc_cache.radii!=key) {
            self.acc_cache.radii=key;
            let _trace=crate::native_profile::Scope::new(45);
            let mut radii: HashMap<(String, String), f32> = HashMap::new();
            for runtime in self.parts.iter().filter_map(|p| p.runtime_accessory.as_ref()) {
                let Some(state) = runtime.state.as_ref() else { continue };
                for (bone, r) in state.mesh_radii() {
                    let slot = radii.entry((runtime.parent_key.clone(), bone)).or_insert(0.0);
                    *slot = slot.max(r);
                }
            }
            if !radii.is_empty() {
                for runtime in self.parts.iter_mut().filter_map(|p| p.runtime_accessory.as_mut()) {
                    let key = runtime.parent_key.clone();
                    let Some(state) = runtime.state.as_mut() else { continue };
                    let own: HashMap<String, f32> = radii.iter().filter(|((k, _), _)| *k == key).map(|((_, b), r)| (b.clone(), *r)).collect();
                    state.apply_mesh_radii(&own);
                }
            }
        }
        // Renderers of one prefab (same socket and placement, same simulated bones, same part) share one solve: the
        // first solves, the others take its bone locals (update_render_follow). OK_ACC_SHARED_SOLVE=0: each solves.
        let hidden=&self.hidden_parts;let hidden=|index:usize|hidden.get(index).copied().unwrap_or(false);
        let mut leader_of:Vec<Option<usize>>=vec![None;self.parts.len()];
        let mut particle_ids:HashMap<usize,Vec<i64>>=HashMap::new();
        let shared_solve=dt>0.0&&acc_shared_solve();
        // Taken out of AccCache and put back when the pass ends (keep_leaders).
        let cached=shared_solve&&key.is_some()&&self.acc_cache.leaders.as_ref().is_some_and(|(was,_,_)|Some(*was)==key);
        if cached {let (_,l,ids)=self.acc_cache.leaders.take().expect("cached leaders");leader_of=l;particle_ids=ids;}
        else if shared_solve {
            let _trace=crate::native_profile::Scope::new(46);
            let mut leaders:HashMap<(String,String,Option<String>,[u32;16],Vec<i64>),usize>=HashMap::new();
            for (index,part) in self.parts.iter().enumerate() {
                let Some(runtime)=&part.runtime_accessory else {continue;};
                let Some(state)=&runtime.state else {continue;};
                if runtime.copy_weights_body || runtime.coordinated || hidden(index) {continue;}
                let ids=state.particle_ids();if ids.is_empty(){continue;}
                let placement:[u32;16]=std::array::from_fn(|i|runtime.local_placement[i/4][i%4].to_bits());
                match leaders.entry((runtime.parent_key.clone(),part.role.clone(),part.source_property.clone(),placement,ids.clone())) {
                    std::collections::hash_map::Entry::Occupied(leader)=>{leader_of[index]=Some(*leader.get());particle_ids.insert(index,ids);}
                    std::collections::hash_map::Entry::Vacant(slot)=>{slot.insert(index);particle_ids.insert(index,ids);}
                }
            }
        }
        let (leaders_owned,particle_ids)=(leader_of,particle_ids);
        let leader_of=&leaders_owned;
        let keep=match key {Some(key) if shared_solve=>Some(key),_=>None};
        // **挂到别的饰品的骨（`okAp`）：父先算的那几个槽循序解算，其余照旧。**
        // 下面那一段是**并行**的（`rayon::scope_fifo`，还按上一帧耗时排序抢吞吐），
        // 而「父先算完」是循序依赖 ⇒ 两者冲突 ⇒ 参与的拿出来先跑。
        // **`acc_parents` 空（今天的每一张卡）⇒ `ext_order` 空 ⇒ 这一段整个跳过，
        // 下面那条路一个字都没动** —— 这一刀的风险在那 99% 不用这个功能的卡，所以这样切。
        let ext_order: Vec<usize> = if self.acc_parents.is_empty() { Vec::new() } else {
            let fp = key.unwrap_or_else(|| self.acc_fingerprint(flags));
            match self.acc_cache.order.as_ref() {
                Some((was, cached)) if *was == fp => cached.clone(),
                _ => {
                    // 环 ⇒ 拒绝整套的扩展挂点（`solve_order` 回 None），不是挂死也不是崩。
                    let outfit = self.acc_parents.first().map(|e| e.outfit).unwrap_or(0);
                    // `solve_order` 回的是**槽号**（卡片那一侧），而这一段下面用的是
                    // **`parts` 的索引**（渲染器那一侧）—— **两个索引空间**，换算在这里做一次，
                    // 换算後的结果才进快取（快取键已经含 `ext_fingerprint_rows`）。
                    // 一个槽可以有好几个 renderer ⇒ 每一个都要进循序段，顺序照槽的拓扑序。
                    let by_slot = crate::acc_parent_ext::solve_order(outfit, &self.acc_parents)
                        .unwrap_or_default();
                    // **依赖安全是槽号那一侧的性质**，所以断言在这里 —— 换算成 part 索引之後
                    // 再比，它会一条也找不到、永远 Ok（又一个空转的门，2026-12-11 差点留下）。
                    debug_assert!(crate::acc_parent_ext::schedule_is_dependency_safe(
                        &by_slot, &self.acc_parents).is_ok(), "排程不满足依赖：{:?}",
                        crate::acc_parent_ext::schedule_is_dependency_safe(&by_slot, &self.acc_parents));
                    let computed: Vec<usize> = by_slot.iter()
                        .flat_map(|slot| self.parts_of_accessory_slot(*slot)).collect();
                    self.acc_cache.order = Some((fp, computed.clone()));
                    computed
                }
            }
        };
        let physics=&self.physics;
        crate::okanim::prof::add(18,t_prepare);
        drop(prepare_trace);
        let cover_setup_trace=crate::native_profile::Scope::new(66);
        let t_parts=std::time::Instant::now();
        let skinned=std::sync::atomic::AtomicU64::new(0);
        // Her clothes kept over her skin while the H scene has it on (belly_bulge::CoverField).
        // Her thighs' jiggle stepped with this pose before her clothes are skinned over it (thigh_jiggle::solve_step).
        if self.cover_ready.is_none(){if let Some(b)=body{crate::thigh_jiggle::solve_step(&*self,b,dt);}}
        let jiggle_key=self as *const Self as usize;
        let cover_field=match self.cover_ready.take(){Some(built)=>built,None=>{let _trace=crate::native_profile::Scope::new(47);let t=std::time::Instant::now();let f=crate::belly_bulge::CoverField::for_frame(self as *const Self as usize,&self.parts,body);if f.is_some(){crate::okanim::prof::add(26,t);}f}};let cover=&cover_field;
        if crate::cloth_gpu::on_gpu()&&!pass.early(){crate::cloth_gpu::build_field(jiggle_key,cover.as_ref());}
        // Her skin posed for the PhysX cloth to keep out of (cloth_skin), when any of her garments is cloth.
        crate::cloth_skin::prepare(jiggle_key,&self.parts,body);
        drop(cover_setup_trace);
        let update=|(index,part):(usize,&mut SessionPart)| {
            if leader_of[index].is_some()||hidden(index)||!pass.wants(index) {return;}
            let _item_trace=crate::native_profile::Scope::new(67);
            // Its skirt as PhysX cloth: its DynamicBones stay off (cloth_px).
            let cloth_rigid=crate::cloth_px::takes_over_dynamics(jiggle_key,index,part);
            let Some(runtime) = &mut part.runtime_accessory else { return; };
            let _group = crate::px::enter_group(group, physx);
            // Hair and accessories are worn over the clothes: they collide with the clothed body surface. Garments
            // (skirts...) rest on the skin.
            let _outer = crate::px::enter_outer(!part.role.starts_with("clothes"));
            let key = crate::okphysics::part_key(&part.role, part.source_property.as_deref());
            let _solver = crate::px::enter_solver(physics.solver(key.as_deref(), crate::px::PhysicsComponent::from_role(&part.role)));
            // Accessory chains are classified one by one (hair, tail...); the card's choice for the part still wins.
            let _card = crate::px::enter_card_solver(physics.card_choice(key.as_deref()));
            let source=if runtime.coordinated {clothes_body}else{body};
            let frame=if runtime.coordinated {&clothes_frame}else{&body_frame};
            let assigned=if runtime.coordinated{assigned_clothes.as_ref()}else{assigned_body.as_ref()};
            let t_part=std::time::Instant::now();
            let rendered={let _trace=crate::native_profile::Scope::new(74);runtime.update_render_impl(source,head,colliders,flags,dt,!palette_only&&excluded.binary_search(&index).is_err(),frame.as_ref(),policy.with_cloth_rigid(cloth_rigid),assigned)};
            let render_us=t_part.elapsed().as_micros() as u64;let start_us=t_part.duration_since(t_parts).as_micros() as u64;let mut cover_us=0u64;
            if let Some((mut positions, mut normals,tangents)) = rendered {
                skinned.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
                if let Some(cover)=cover {let _trace=crate::native_profile::Scope::new(75);let t_cover=std::time::Instant::now();cover.cover(index,part,&mut positions);cover_us=t_cover.elapsed().as_micros() as u64;}
                {let _trace=crate::native_profile::Scope::new(76);crate::thigh_jiggle::follow_own(jiggle_key,index,part,&mut positions,&normals);crate::squeeze::follow_own(jiggle_key,index,part,&mut positions);}
                {let _trace=crate::native_profile::Scope::new(77);crate::cloth_px::apply(jiggle_key,index,part,source,&mut positions,&mut normals,dt);}
                part.positions = positions;
                part.normals = normals;
                part.rest_tangents=tangents;
                if let Some(observer)=observer{observer.emit(index,part);}
            }
            if (palette_only||excluded.binary_search(&index).is_ok())&&crate::cloth_gpu::wants(jiggle_key,index){
                let _trace=crate::native_profile::Scope::new(78);let t_cover=std::time::Instant::now();cloth_gpu_moves(jiggle_key,index,part,source,head,policy,assigned,cover.as_ref());cover_us+=t_cover.elapsed().as_micros() as u64;}
            // What it took, for the order of the next frame's parts (longest first).
            if let Ok(mut costs)=ACC_COST.lock(){if costs.len()>4096{costs.clear();}costs.insert((group,index),render_us+cover_us);}
            // OK_ACC_PART_PROFILE=<frames>: every that many frames of a part, when it started after the parts began, its solve
            // (physics and skinning) and its cover push, averaged; to stderr, and to OK_ACC_PART_PROFILE_FILE when set.
            if let Some(every)=acc_part_profile_every() {
                static TIMES:std::sync::Mutex<Option<HashMap<(u64,usize),(u32,u64,u64,u64)>>>=std::sync::Mutex::new(None);
                let mut times=TIMES.lock().unwrap();let slot=times.get_or_insert_with(HashMap::new).entry((group,index)).or_insert((0,0,0,0));
                slot.0+=1;slot.1+=render_us;slot.2+=cover_us;slot.3+=start_us;
                if slot.0%every==0 {
                    let line=format!("OK acc part session={group:x} index={index} role={} name={} start_us={} avg_us={} cover_us={}",part.role,part.name,slot.3/every as u64,slot.1/every as u64,slot.2/every as u64);
                    eprintln!("{line}");
                    if let Ok(path)=std::env::var("OK_ACC_PART_PROFILE_FILE"){use std::io::Write;if let Ok(mut file)=std::fs::OpenOptions::new().create(true).append(true).open(path){let _=writeln!(file,"{line}");}}
                    slot.1=0;slot.2=0;slot.3=0;
                }
            }
        };
        if parallel&&self.parts.iter().filter(|p|p.runtime_accessory.is_some()).count()>=acc_parallel_min() {
            // The biggest first (longest job first): her body tights, at index 35 of 36, started 0.6 ms after the others and
            // its cover push ended the whole solve (OK_ACC_PART_PROFILE, 2026-11-10). Each part is still solved on its own.
            // 参与扩展挂点的槽**不进并行段** —— 它们在并行段之後按拓扑序循序跑（(a)）。
            // 筛子在这里、**不在 `update` 里面**：放在 `update` 里会把循序段自己那一趟也挡掉
            // （2026-12-11 的真 bug：那些槽会整帧没人解算）。`ext_order` 空时这个 filter 恒为 true。
            let order:Vec<(usize,&mut SessionPart)>=self.parts.iter_mut().enumerate()
                .filter(|(i,p)|p.runtime_accessory.is_some()&&!ext_order.contains(i)).collect();
            // By what each took last frame (its solve and its cover push), else its size: a fully dressed heroine's top,
            // started 2.6 ms in by its size, took 1.9 ms pushing her clothes over her skin and ended the solve 5 ms in
            // (OK_ACC_PART_PROFILE, 2026-11-13). Only the order changes: each part is solved as before.
            let costs=ACC_COST.lock().ok().map(|c|order.iter().map(|(index,_)|c.get(&(group,*index)).copied().unwrap_or(0)).collect::<Vec<u64>>()).unwrap_or_default();
            let mut keyed:Vec<(u64,usize,(usize,&mut SessionPart))>=order.into_iter().enumerate().map(|(k,e)|(costs.get(k).copied().unwrap_or(0),e.1.rest_positions.len(),e)).collect();
            keyed.sort_by_key(|(cost,size,(index,_))|(std::cmp::Reverse(*cost),std::cmp::Reverse(*size),*index));
            let order:Vec<(usize,&mut SessionPart)>=keyed.into_iter().map(|(_,_,e)|e).collect();
            // Started in that order (FIFO): a parallel iterator splits the list in halves and the workers took the back half
            // first, so her bras, second in line, still started 2.3 ms in (2026-11-13).
            let update=&update;
            let _wait_trace=crate::native_profile::Scope::new(68);
            native_parallel_work(||rayon::scope_fifo(|s|for item in order {s.spawn_fifo(move|_|update(item));}));
        } else {let _serial_trace=crate::native_profile::Scope::new(69);self.parts.iter_mut().enumerate().filter(|(i,_)|!ext_order.contains(i)).for_each(update);}
        // **循序段跑在并行段之後**（协调者 2026-12-11 的 (a)）：
        // 父饰品若**不带** `okAp` 条目，它留在并行段 ⇒ 循序段若先跑，读到的是**还没解算的它**。
        // 放在之後，父饰品已经解完；循序段只需要在「参与的槽」之间维持拓扑序。
        // (b)「`involved` 取传递闭包」也正确，但会把父饰品从并行段抽走 ——
        // 而父饰品可能正是耗时大的那几个（那条按耗时排序的注解讲的就是这个代价）。
        if std::env::var("OK_OKAP_TRACE").is_ok() {
            crate::ffi::ffi_log(0, &format!("okAp trace rows={} ext_order={ext_order:?}", self.acc_parents.len()));
        }
        if !ext_order.is_empty() {
            let _sequential_trace=crate::native_profile::Scope::new(70);
            // 这一帧要解算的那些（和下面同一个筛法）。
            let here: Vec<usize> = self.parts.iter().enumerate()
                .filter(|(i,p)| p.runtime_accessory.is_some() && leader_of[*i].is_none() && !hidden(*i) && pass.wants(*i))
                .map(|(i,_)| i).collect();
            let (sequential, parallel_seen) = crate::acc_parent_ext::partition_for_solve(&ext_order, &here);
            if std::env::var("OK_OKAP_TRACE").is_ok() {
                crate::ffi::ffi_log(0, &format!("okAp trace ext_order={ext_order:?} here={here:?} sequential={sequential:?}"));
            }
            debug_assert!(crate::acc_parent_ext::schedule_solves_each_once(&parallel_seen, &sequential, &here).is_ok(),
                "{:?}", crate::acc_parent_ext::schedule_solves_each_once(&parallel_seen, &sequential, &here));
            for index in sequential {
                // **父饰品解算後的挂点**交给子饰品。父在并行段已经解完（循序段跑在它之後），
                // 或在循序段里更前面（拓扑序）⇒ 这里读到的是**解算後**的它。
                //
                // 读不出来（父这一帧没解算、骨名不在它的私有骨架里）⇒ **留 `None`**，
                // 那这个饰品就走既有那条路（挂在自己 `parentKey` 那个身体／头的骨上，
                // 也就是存卡时写进去的**合法降级值**）—— **失败要回「没有」，不要回一个看起来像成功的值。**
                let ext = self.acc_parents.iter()
                    // **槽号 → part 索引**（两个索引空间，见 `parts_of_accessory_slot`）。
                    .find(|e| self.parts_of_accessory_slot(e.slot).contains(&index))
                    .and_then(|e| {
                        // 父槽的第一个 renderer 带那个骨架（一个槽可以有好几个）。
                        let target = self.parts.get(*self.parts_of_accessory_slot(e.target_slot).first()?)?;
                        let t = target.runtime_accessory.as_ref()?;
                        let rig = t.solved_rig()?;
                        // **已解算的 rig 就是世界空间的** —— 再乘 `parent_world · x_local`
                        // 会多算一次（2026-12-11 实机：骨自己 1.1491 m，乘完 2.2560 m）。
                        // 两条路（静止那支与这一支）要用同一个结论，否则接缝会跳。
                        crate::acc_parent_ext::bone_in_private_rig(rig, &e.bone)
                    });
                let Some(part) = self.parts.get_mut(index) else { continue };
                if let Some(r) = part.runtime_accessory.as_mut() { r.ext_parent_world = ext; }
                update((index, part));
            }
        }

        // The early pass leaves the followers and the cover field to the pass after her clothes.
        if pass.early() {self.cover_ready=Some(cover_field);if let Some(k)=keep {self.acc_cache.leaders=Some((k,leaders_owned,particle_ids));}crate::okanim::prof::add(19,t_parts);return;}
        if leader_of.iter().any(Option::is_some) {
            let _follow_trace=crate::native_profile::Scope::new(71);
            // The leaders' solved locals, then the followers; one that cannot follow solves on its own.
            let mut solved:HashMap<usize,Vec<([f32;3],[f32;4])>>=HashMap::new();
            for leader in leader_of.iter().flatten() {
                if solved.contains_key(leader) {continue;}
                let locals=self.parts[*leader].runtime_accessory.as_ref().and_then(|r|r.state.as_ref()).and_then(|s|s.particle_locals(&particle_ids[leader]));
                if let Some(locals)=locals {solved.insert(*leader,locals);}
            }
            let follow=|(index,part):(usize,&mut SessionPart)| {
                let Some(leader)=leader_of[index] else {return;};
                if hidden(index) {return;}
                let _item_trace=crate::native_profile::Scope::new(73);
                let Some(runtime)=&mut part.runtime_accessory else {return;};
                let source=if runtime.coordinated {clothes_body}else{body};
                let assigned=if runtime.coordinated{assigned_clothes.as_ref()}else{assigned_body.as_ref()};
                let emit=!palette_only&&excluded.binary_search(&index).is_err();
                let followed=solved.get(&leader).and_then(|locals|runtime.update_render_follow(source,head,flags,emit,&particle_ids[&index],locals,policy,assigned));
                let rendered=match followed {
                    Some(rendered)=>rendered,
                    None=>{
                        let _group=crate::px::enter_group(group, physx);
                        let _outer=crate::px::enter_outer(!part.role.starts_with("clothes"));
                        let key=crate::okphysics::part_key(&part.role, part.source_property.as_deref());
                        let _solver=crate::px::enter_solver(physics.solver(key.as_deref(), crate::px::PhysicsComponent::from_role(&part.role)));
                        let _card=crate::px::enter_card_solver(physics.card_choice(key.as_deref()));
                        let frame=if runtime.coordinated {&clothes_frame}else{&body_frame};
                        runtime.update_render_impl(source,head,colliders,flags,dt,emit,frame.as_ref(),policy,assigned)
                    }
                };
                if let Some((mut positions,mut normals,tangents))=rendered {
                    skinned.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
                    if let Some(cover)=cover {cover.cover(index,part,&mut positions);}
                    crate::thigh_jiggle::follow_own(jiggle_key,index,part,&mut positions,&normals);crate::squeeze::follow_own(jiggle_key,index,part,&mut positions);
                    crate::cloth_px::apply(jiggle_key,index,part,source,&mut positions,&mut normals,dt);
                    part.positions=positions;part.normals=normals;part.rest_tangents=tangents;
                    if let Some(observer)=observer{observer.emit(index,part);}
                }
                if !emit&&crate::cloth_gpu::wants(jiggle_key,index){cloth_gpu_moves(jiggle_key,index,part,source,head,policy,assigned,cover.as_ref());}
            };
            if parallel&&leader_of.iter().filter(|l|l.is_some()).count()>=8 {
                use rayon::prelude::*;
                let _wait_trace=crate::native_profile::Scope::new(72);
                native_parallel_work(||self.parts.par_iter_mut().enumerate().for_each(follow));
            } else {self.parts.iter_mut().enumerate().for_each(follow);}
        }
        if let Some(k)=keep {self.acc_cache.leaders=Some((k,leaders_owned,particle_ids));}
        crate::okanim::prof::add(19,t_parts);
        crate::okanim::prof::add_us(20,skinned.load(std::sync::atomic::Ordering::Relaxed));
        crate::okanim::prof::add_us(21,palette_only as u64);
    }

    pub(crate) fn render_solved_accessories(&mut self) {self.render_solved_accessories_observed(None);}

    fn render_solved_accessories_observed(&mut self,observer:Option<crate::ffi::PrivateSkinObserver>) {
        self.render_solved_accessories_filtered(observer,&[]);
    }
    fn render_solved_accessories_filtered(&mut self,observer:Option<crate::ffi::PrivateSkinObserver>,excluded:&[usize]) {
        let policy=AccessoryFramePolicy::read();
        // Explicit queries immediately after a resource reset still initialize
        // the authored rig. Steady playback has already solved it at frame dt.
        let rigid_clothes=policy.rigid_clothes;
        if self.parts.iter().filter_map(|p|p.runtime_accessory.as_ref()).any(|r|
            r.state.is_none()&&!(r.copy_weights_body&&rigid_clothes)&&r.source.deferred_dbones.as_ref().is_some_and(|d|!d.is_empty())) {
            self.update_dynamic_accessories_impl(0.,false);return;
        }
        let body=self.body_skel.as_ref();
        let clothes=self.clothes_dynamic_runtime.as_ref().map(|(_,state)|&state.skel).or(body);
        let head=self.head_full_posed.as_ref().or(self.head_skel.as_ref());
        let assigned_body=AssignedWorldFrame::prepare(body,&self.parts,false);
        let assigned_clothes=AssignedWorldFrame::prepare(clothes,&self.parts,true);
        let cover=crate::belly_bulge::CoverField::for_frame(self as *const Self as usize,&self.parts,body);
        let jiggle_key=self as *const Self as usize;
        if crate::cloth_gpu::on_gpu(){crate::cloth_gpu::build_field(jiggle_key,cover.as_ref());}
        crate::cloth_skin::prepare(jiggle_key,&self.parts,body);
        let render=|(index,part):(usize,&mut SessionPart)| {
            let Some(runtime)=part.runtime_accessory.as_ref() else{return;};
            let assigned=if runtime.coordinated{assigned_clothes.as_ref()}else{assigned_body.as_ref()};
            if excluded.binary_search(&index).is_ok(){
                if crate::cloth_gpu::wants(jiggle_key,index){let source=if runtime.coordinated{clothes}else{body};cloth_gpu_moves(jiggle_key,index,part,source,head,policy,assigned,cover.as_ref());}
                return;}
            let cloth_rigid=crate::cloth_px::takes_over_dynamics(jiggle_key,index,part);
            let source=if runtime.coordinated{clothes}else{body};
            if let Some((mut positions,mut normals,tangents))=runtime.render_solved(source,head,policy.with_cloth_rigid(cloth_rigid),assigned) {
                if let Some(cover)=&cover {cover.cover(index,part,&mut positions);}
                crate::thigh_jiggle::follow_own(jiggle_key,index,part,&mut positions,&normals);crate::squeeze::follow_own(jiggle_key,index,part,&mut positions);
                crate::cloth_px::apply(jiggle_key,index,part,source,&mut positions,&mut normals,0.);
                part.positions=positions;part.normals=normals;part.rest_tangents=tangents;
                if let Some(observer)=observer{observer.emit(index,part);}
            }
        };
        if self.parts.iter().filter(|p|p.runtime_accessory.is_some()).count()>=8 {
            use rayon::prelude::*;native_parallel_work(||self.parts.par_iter_mut().enumerate().for_each(render));
        } else {self.parts.iter_mut().enumerate().for_each(render);}
    }

    /// A style's bone modifiers on top of the card's (scales and lengths multiply, offsets add): they take effect with the
    /// next shape or pose. Empty gives the card's back.
    pub(crate) fn set_style_bones(&mut self,bones:&[crate::abmx::AbmBone]) {
        let card=self.style_card_abm.get_or_insert_with(||self.abm.clone()).clone();
        let mut merged=card;
        for bone in bones {
            let style=bone.for_coord(0);
            if let Some(found)=merged.iter_mut().find(|b|b.name==bone.name) {
                for data in &mut found.coord {
                    for axis in 0..3 {data.scale[axis]*=style.scale[axis];data.pos[axis]+=style.pos[axis];data.rot[axis]+=style.rot[axis];}
                    data.length*=style.length;
                }
            } else {merged.push(bone.clone());}
        }
        // A live shape keeps the particles where the old body had them, and a still pose never steps them: a jump of the
        // style (0 to -1) left the breasts up at the collarbone. The next shape settles fresh dynamics on the new body.
        if merged!=self.abm {self.body_dynamic_runtime=None;self.clothes_dynamic_runtime=None;}
        self.abm=merged;
        if bones.is_empty() {self.style_card_abm=None;}
    }
    pub fn apply_shape(&mut self, body: &[f32], face: &[f32]) {self.apply_shape_impl(body,face,false,false,true);}

    /// The body sliders her bones are shaped from: `body` (the card's, as the editor sends them) with the Pushup of the
    /// garments she wears. The editor's sliders came in without it and replaced the shape the open had pushed, so a
    /// nipple the card's Pushup flattens came through a close top (Jeanne Alter, March 7th; user, 2026-11-09).
    pub(crate) fn shaping_body<'a>(&self,body:&'a [f32])->std::borrow::Cow<'a,[f32]> {
        let Some(pushup)=self.pushup else {return std::borrow::Cow::Borrowed(body);};
        let mut pushed=body.to_vec();pushup.push_body(&mut pushed);std::borrow::Cow::Owned(pushed)
    }

    /// Maker live parameter edits do not call ResetDynamicBoneAll.
    pub fn apply_shape_live(&mut self,body:&[f32],face:&[f32]) {self.apply_shape_impl(body,face,true,false,true);}

    pub fn prepare_shape_live(&mut self,body:&[f32],face:&[f32]) {self.apply_shape_impl(body,face,true,true,true);}
    #[cfg(test)]
    pub(crate) fn prepare_shape_live_oracle(&mut self,body:&[f32],face:&[f32]) {self.apply_shape_impl(body,face,true,true,false);}

    fn apply_shape_impl(&mut self, body: &[f32], face: &[f32],live:bool,defer_dynamics:bool,reuse_preparation:bool) {
        let same_face=live&&self.shape_face==face;
        let body_edited=live&&self.shape_body!=body;
        let previous_head_scale=self.body_shaped.as_ref().and_then(|s|s.world_tf("cf_s_head")).map(|m|crate::shape::world_scale(&m));
        self.shape_body = body.to_vec();
        self.shape_face = face.to_vec();
        if !live {self.body_dynamic_runtime = None;self.clothes_dynamic_runtime = None;}
        let restore_trace=crate::native_profile::Scope::new(25);
        match (&mut self.body_skel,&self.body_rest) {(Some(current),Some(rest))=>current.restore_from(rest),(_,rest)=>self.body_skel=rest.clone()};
        drop(restore_trace);
        let body_trace=crate::native_profile::Scope::new(26);
        let mut head_scale = [1.0f32; 3];
        let external_animation=self.external_animation();
        let shaping=self.shaping_body(&self.shape_body).into_owned();
        if let Some(sk) = self.body_skel.as_mut() {
            if !self.shape_body.is_empty() && !self.body_keys.is_empty() {
                head_scale = crate::shape::apply_body_shape_keys_masked(
                    sk,
                    &self.body_keys,
                    &shaping,
                    &self.correct,
                    self.sex,
                    self.type_bone,
                    self.nip_stand_rate,
                    self.yure_policy.map_or([[true;9];2],|p|p.shapes),
                );
            }
            #[cfg(test)]
            if reuse_preparation {crate::pose::assigned_weights_remap(sk);}else{crate::pose::assigned_weights_remap_oracle(sk);}
            #[cfg(not(test))]
            crate::pose::assigned_weights_remap(sk);
            if let Some(current)=self.body_shaped.as_mut(){current.restore_from(sk);}else{self.body_shaped=Some(sk.clone());}
            if !defer_dynamics {
            let mut locals = false;
            if !self.game_root.as_os_str().is_empty() && !external_animation {
                crate::anim::apply_clip_at_parameters(&self.game_root, sk, &self.anim_clip, self.anim_time,&self.anim_parameters);
                if self.sex == 1 {
                    crate::shape::apply_body_shape_always_locals(sk, self.body_shaped.as_ref().unwrap());
                    locals = true;
                    let scene = crate::anim::limb_scene_of(self.limb_scene_mode, self.anim_scene_mode);
                    let (arm, hand) = crate::anim::clip_limb_corrections_mode(&self.game_root, &self.anim_clip, scene);
                    crate::pose::log_limb_correction_flags(&self.anim_clip, scene, arm, hand);
                    crate::pose::apply_scene_limb_size_corrections_locals(sk, arm, hand);
                }
            }
            locals |= self.hand_shapes.apply_cached_locals(sk, &mut self.hand_shape_ids);
            locals |= apply_user_fk_locals(sk, &self.user_fk, &mut self.user_fk_ids);
            locals |= crate::belly_bulge::apply_penis_size(sk, &mut self.penis_size);
            locals |= apply_user_bone_pos_scale_locals(sk, &self.user_bone_pos_scale, &mut self.user_bone_ps_ids);
            // Shape, limb sizes, hand shapes and FK change local transforms only: the worlds are published once.
            if locals { sk.rebuild_worlds(); }
            // OCIChar.ActiveKinematicMode disables Preparation.pvCopy for all
            // limbs while FK is enabled, even when only fingers are selected.
            let run_expr = crate::anim::clip_expression_bone_mode(&self.game_root, &self.anim_clip, self.anim_scene_mode);
            finish_deform_and_abm_on_body(
                sk,
                run_expr,
                self.pv_fk || !self.user_fk.is_empty(),
                &self.pv_config,
                self.pv_mask,
                &self.abm,
                self.mmdd_world_lock && self.user_fk.is_empty(),
                self.expression_mask,
            );
            // Studio IK after the bone modifiers: a target is where the limb ends up.
            apply_studio_ik(sk, &mut self.studio_ik_solver, &self.studio_ik, &self.studio_ik_rotations, &self.studio_ik_weights);
            if !self.game_root.as_os_str().is_empty() && std::env::var("OK_FINALIK").is_ok() {
                crate::finalik::apply_final_ik(
                    &self.game_root,
                    &self.shape_body,
                    sk,
                    "Stand_D_00",
                    "p_cf_body_bone",
                );
            }
            // Static shape rebuilds also publish a pose; retain saved FIX locals without advancing a tracking clock.
            if self.head_look.fixed.is_some() { self.head_look.apply_preserving_fk(sk,0.,&self.user_fk); }
            }
        }
        // Live sliders do not mutate source keys, typeBone, correct or ABMX.
        drop(body_trace);
        let head_trace=crate::native_profile::Scope::new(27);
        // The head shape depends on face values and the body's parent scale.
        let reuse_head=same_face&&previous_head_scale==Some(head_scale)&&self.head_shaped.is_some()&&self.head_full_posed.is_some();
        // The deferred caller publishes only after Animator restores this same
        // head baseline and applies ABMX. Do not build a posed head which that
        // mandatory reset immediately overwrites. Changed baselines still run.
        if !(reuse_preparation&&defer_dynamics&&reuse_head) {
        let head_source=if reuse_head {&self.head_shaped}else{&self.head_rest};
        match (&mut self.head_skel,head_source) {(Some(current),Some(rest))=>current.restore_from(rest),(_,rest)=>self.head_skel=rest.clone()};
        if let Some(sk) = self.head_skel.as_mut() {
            if !reuse_head {
            if !self.shape_face.is_empty() && !self.head_keys.is_empty() {
                let head_correct =
                    1.0 / (1.0 + self.correct.get(2).map(|c| c.scl[1]).unwrap_or(0.0));
                crate::shape::apply_head_shape_keys(
                    sk,
                    &self.head_keys,
                    &self.shape_face,
                    head_scale,
                    head_correct,
                    self.type_bone,
                );
            }
            #[cfg(test)]
            if reuse_preparation {crate::pose::assigned_weights_remap(sk);}else{crate::pose::assigned_weights_remap_oracle(sk);}
            #[cfg(not(test))]
            crate::pose::assigned_weights_remap(sk);
            if let Some(current)=self.head_shaped.as_mut(){current.restore_from(sk);}else{self.head_shaped=Some(sk.clone());}
            }
            // ABM/ABMX head modifiers (e.g. `cf_J_ChinTip_Base`, cheek/neck
            // bones) are stored in the card and applied by the plugin to the
            // head skeleton too; without this the chin/cheeks keep the vanilla
            // shape.
            let abm_names: Vec<String> = self.abm.iter().map(|b| b.name.clone()).collect();
            let abm_base = crate::pose::capture_baseline(sk, &abm_names);
            crate::pose::apply_abm(sk, &self.abm, 0, &abm_base);
            sk.include_tree_bones();
            apply_user_overrides_on_head(sk, &self.user_fk, &self.user_bone_pos_scale);
        }
        }
        // Hair and head accessories use the full prefab tree, not the face
        drop(head_trace);
        let full_head_trace=crate::native_profile::Scope::new(28);
        // SMR tree. Rebuild it with the same current parent scale and sliders
        // used for the face; retaining the imported pose detaches the hair
        // when height/head-size/face values change.
        if !reuse_head {
        match (&mut self.head_full_posed,&self.head_full_rest) {(Some(current),Some(rest))=>current.restore_from(rest),(_,rest)=>self.head_full_posed=rest.clone()};
        if let Some(sk)=self.head_full_posed.as_mut() {
            if !self.shape_face.is_empty() && !self.head_keys.is_empty() {
                let head_correct=1.0/(1.0+self.correct.get(2).map(|c|c.scl[1]).unwrap_or(0.0));
                crate::shape::apply_head_shape_keys(sk,&self.head_keys,&self.shape_face,
                    head_scale,head_correct,self.type_bone);
            }
            let names:Vec<String>=self.abm.iter().map(|b|b.name.clone()).collect();
            let baseline=crate::pose::capture_baseline(sk,&names);
            crate::pose::apply_abm(sk,&self.abm,0,&baseline);
            apply_user_overrides_on_head(sk, &self.user_fk, &self.user_bone_pos_scale);
        }
        }
        drop(full_head_trace);
        let references_trace=crate::native_profile::Scope::new(29);
        if live {
            // Rebuild changed breast reference locals / parameters, retaining
            // the particles and hip chains as Ver02.ResetPosition does.
            if let (Some(runtime),Some(base))=(&mut self.body_dynamic_runtime,&self.body_shaped) {
                let mut shaped=if reuse_preparation {let mut scratch=self.shape_reference_scratch.take().unwrap_or_else(||base.clone());scratch.restore_from(base);scratch}else{base.clone()};
                let names:Vec<String>=self.abm.iter().map(|b|b.name.clone()).collect();
                let base=crate::pose::capture_baseline(&shaped,&names);crate::pose::apply_abm(&mut shaped,&self.abm,0,&base);
                if reuse_preparation {
                self.body_dynamics.refresh_live_breast_references(&shaped,self.bust_softness,self.bust_weight,self.shape_body.get(4).copied().unwrap_or(0.5),runtime);
                }else{
                #[cfg(test)]
                let fresh=self.body_dynamics.breast_references_oracle(&mut shaped,self.sex,self.bust_softness,self.bust_weight,self.shape_body.get(4).copied().unwrap_or(0.5));
                #[cfg(not(test))]
                let fresh=self.body_dynamics.breast_references(&mut shaped,self.sex,self.bust_softness,self.bust_weight,self.shape_body.get(4).copied().unwrap_or(0.5));
                runtime.refresh_breast_references(fresh);
                }
                let studio=crate::anim::clip_expression_bone_mode(&self.game_root,&self.anim_clip,self.anim_scene_mode);
                runtime.configure_colliders(&shaped,self.collider_settings.resolve(studio,self.collider_overrides),self.shape_body.get(4).copied().unwrap_or(0.5));
                if reuse_preparation {self.shape_reference_scratch=Some(shaped);}
            }
        }
        // Animator will publish the changed pose and physics once this frame.
        drop(references_trace);
        // A still character: whatever moved an anchor (a body slider, a bone modifier), its chain goes along.
        if live && !defer_dynamics {
            if let (Some(runtime), Some(sk)) = (&mut self.body_dynamic_runtime, &mut self.body_skel) {
                runtime.reanchor_chains(sk);
            }
        }
        if defer_dynamics {return;}
        self.update_body_dynamics_from(0.0,live);
        self.update_clothes_dynamics_from(0.0,body_edited);
        if let Some(mut ex) = self.skel_export.take() {
            crate::skel_export::refresh_pose(self, &mut ex);
            self.skel_export = Some(ex);
        }
        if !live {self.reset_dynamic_accessories();}
        self.update_dynamic_accessories(0.0);
    }

    pub fn apply_anim_time(&mut self, t: f32) {
        // Compatibility for timestamp-only callers. Playback must supply its
        // actual frame delta: a wrapped sample cannot reveal elapsed loops.
        let sample_time = t.max(0.0);
        let dt = if sample_time >= self.anim_time {
            sample_time - self.anim_time
        } else {
            (self.anim_duration() - self.anim_time + sample_time).max(0.0)
        };
        self.apply_anim_frame(sample_time, dt);
    }

    pub(crate) fn set_hand_shape(&mut self, side: usize, enabled: bool, a: usize, b: usize, blend: f32) -> bool {
        self.hand_shapes.set(side, enabled, a, b, blend)
    }

    /// Animator sampling and DynamicBone's Time.deltaTime are separate clocks.
    /// Keep particle history across loops, repeated samples and timeline seeks.
    /// The shaped baselines `reset_animator_pose` makes when they are missing (portable packs saved without them), made
    /// now: off the game thread while the session is opened, rather than in the frame a one-on-one comes up (168 ms there,
    /// 2026-11-12).
    pub(crate) fn prepare_shaped_baselines(&mut self) {
        if self.shaped_baselines_missing() {
            let body=self.shape_body.clone();let face=self.shape_face.clone();
            self.apply_shape(&body,&face);
        }
    }

    fn shaped_baselines_missing(&self)->bool {
        (self.body_rest.is_some()&&self.body_shaped.is_none()) ||
        (self.head_rest.is_some()&&self.head_shaped.is_none())
    }

    pub fn apply_anim_frame(&mut self,t:f32,delta_seconds:f32){
        if self.game_root.as_os_str().is_empty(){return;}
        let start=std::time::Instant::now();
        self.sample_paired_frame(t);let sampled=start.elapsed();self.apply_body_interaction(delta_seconds);self.finish_paired_dynamics(delta_seconds);
        if std::env::var("OK_ANIM_PROFILE").ok().as_deref()==Some("1") {eprintln!("OK animation frame sample_ms={:.3} dynamics_ms={:.3}",sampled.as_secs_f64()*1000.,(start.elapsed()-sampled).as_secs_f64()*1000.);}
    }
    pub(crate) fn external_animation(&self)->bool {
        self.external_animation.unwrap_or_else(||crate::profile::var("OK_UE_ANIM").ok().as_deref()==Some("1"))
    }
    pub(crate) fn sample_paired_frame(&mut self, t: f32) {
        if self.game_root.as_os_str().is_empty() { return; }
        self.mmdd_world_lock = false;
        self.anim_time = t.max(0.0);
        if self.shaped_baselines_missing() {
            let body = self.shape_body.clone();
            let face = self.shape_face.clone();
            self.apply_shape(&body, &face);
            self.sample_paired_frame(t);
            return;
        }
        let profile=std::env::var("OK_ANIM_PROFILE").ok().as_deref()==Some("1");let start=std::time::Instant::now();
        {let _trace=crate::native_profile::Scope::new(15);self.reset_animator_pose();}let reset=start.elapsed();
        // OK_UE_ANIM is process-wide: another actor rebuilding its neutral pose sets
        // it, which must not freeze an installed video clip on this session.
        let sampled = crate::anim::is_shared_root(&self.game_root) || self.anim_clip.starts_with("video|") || !self.external_animation();
        if sampled {
            let _trace=crate::native_profile::Scope::new(16);
            if let Some(sk) = self.body_skel.as_mut() {
                if let Some(fade)=&self.anim_crossfade {fade.sample(&self.game_root,sk,self.anim_time,&self.anim_parameters);}
                else if !self.anim_layer_crossfades.is_empty() {crate::anim::crossfade::sample_layers(&self.game_root,sk,&self.anim_clip,self.anim_time,&self.anim_parameters,&self.anim_layer_crossfades);}
                else {crate::anim::crossfade::sample(&self.game_root,sk,&self.anim_clip,self.anim_time,&self.anim_parameters,self.anim_clock);}
            }
            if self.anim_crossfade.as_ref().is_some_and(|f|f.weight(self.anim_time)==1.) {self.anim_crossfade=None;}
            self.anim_layer_crossfades.retain(|_,f|f.weight(self.anim_time)<1.);
        }
        let sample=start.elapsed();{let _trace=crate::native_profile::Scope::new(17);self.finish_animator_transforms(sampled,0.,1);}
        if profile {eprintln!("OK animation sample reset_ms={:.3} curves_ms={:.3} modifiers_ms={:.3}",reset.as_secs_f64()*1000.,(sample-reset).as_secs_f64()*1000.,(start.elapsed()-sample).as_secs_f64()*1000.);}
    }

    /// OK animation player: start a frame from the card's reset baseline (the shaped rest of every Animator bone).
    pub(crate) fn ok_begin_frame(&mut self, t: f32) {
        self.anim_time = t.max(0.0);
        if self.shaped_baselines_missing() { let (b, f) = (self.shape_body.clone(), self.shape_face.clone()); self.apply_shape(&b, &f); }
        self.reset_animator_pose();
    }
    /// OK animation player: the character's own finishing pass on the written pose, in the animation's source scene
    /// (limb size corrections, expression bones), then ABMX, interaction and hair/cloth physics.
    pub(crate) fn ok_finish_frame(&mut self, dt: f32, scene: i32) {
        self.ok_finish_frame_ex(dt, scene, false);
    }
    pub(crate) fn ok_finish_frame_ex(&mut self, dt: f32, scene: i32, mmdd_world_lock: bool) {
        let saved = self.anim_scene_mode;
        let saved_pv_fk = self.pv_fk;
        self.mmdd_world_lock = mmdd_world_lock;
        self.anim_scene_mode = if (1..=4).contains(&scene) { scene } else if saved != 0 { saved } else { 2 };
        // OkAnim tracks only drive `cf_j_*` bones (not `cf_pv_*`), so Studio PVCopy must not
        // overwrite the solved `cf_j_hand_*` / `cf_j_leg03_*` pose with un-animated T-pose `cf_pv_*` helpers.
        self.pv_fk = true;
        let saved_head_fixed = self.head_look.fixed; if scene == 4 && self.user_fk.is_empty() { self.head_look.fixed = None; } self.finish_animator_pose(dt.max(0.0), true); self.head_look.fixed = saved_head_fixed;
        self.pv_fk = saved_pv_fk;
        self.anim_scene_mode = saved;
    }
    /// The Animator's own output at `t` for the selected clip (no shape, corrections, IK or physics): what the OK
    /// converter records.
    pub(crate) fn ok_sample_animator(&mut self, t: f32) -> bool {
        if self.game_root.as_os_str().is_empty() { return false; }
        self.ok_begin_frame(t);
        let Some(sk) = self.body_skel.as_mut() else { return false; };
        crate::anim::crossfade::sample(&self.game_root, sk, &self.anim_clip, self.anim_time, &self.anim_parameters, self.anim_clock);
        sk.rebuild_worlds();
        true
    }

    pub(crate) fn refresh_static_interaction(&mut self,dt:f32) {
        // As finish_animator_pose, timed: the one-on-one's entry spent 160 ms here (2026-11-12).
        let t0=std::time::Instant::now();
        self.reset_animator_pose();
        let t1=std::time::Instant::now();
        self.finish_animator_transforms(false,dt,0);
        let t2=std::time::Instant::now();
        self.apply_body_interaction(dt);
        let t3=std::time::Instant::now();
        self.finish_paired_dynamics(dt);
        let ms=|a:std::time::Instant,b:std::time::Instant|(b-a).as_secs_f64()*1000.;
        let total=ms(t0,std::time::Instant::now());
        if total>20.{crate::ffi::ffi_log(0,&format!("static interaction frame {total:.0} ms: reset {:.0}, transforms {:.0}, body interaction {:.0}, dynamics {:.0}",ms(t0,t1),ms(t1,t2),ms(t2,t3),ms(t3,std::time::Instant::now())));}
    }

    fn reset_animator_pose(&mut self) {
        // Portable packs saved without shaped baselines must not reset the
        // live skeleton to None: clothes skinned on it collapse to the origin.
        if self.shaped_baselines_missing() {
            let body=self.shape_body.clone();let face=self.shape_face.clone();
            self.apply_shape(&body,&face);
        }
        match (&mut self.body_skel,&self.body_shaped){(Some(current),Some(base))=>current.restore_from(base),(_,Some(base))=>self.body_skel=Some(base.clone()),_=>{}};
        match (&mut self.head_skel,&self.head_shaped){(Some(current),Some(base))=>current.restore_from(base),(_,Some(base))=>self.head_skel=Some(base.clone()),_=>{}};
        // head_shaped is captured BEFORE ABMX in apply_shape. The game applies
        // BoneController after animation every frame; resetting this tree must
        // restore the head modifiers too, including non-rendered EyeTargets.
        if let Some(head)=self.head_skel.as_mut() {
            let baseline=crate::pose::capture_abm_baseline(head,&self.abm);
            crate::pose::apply_abm(head,&self.abm,0,&baseline);
            apply_user_overrides_on_head(head, &self.user_fk, &self.user_bone_pos_scale);
        }
        if self.mmdd_face_bone_dirty {
            self.mmdd_face_bone_dirty = false;
            let mut reset_tfs: Vec<(&'static str, [f32; 3], [f32; 4], [f32; 3])> = Vec::new();
            if let Some(head) = self.head_skel.as_ref() {
                for tf in head.tfs.values() {
                    if tf.name.eq_ignore_ascii_case("cf_J_Mayu_ty") {
                        reset_tfs.push(("cf_J_Mayu_ty", tf.pos, tf.rot, tf.scale));
                    } else if tf.name.eq_ignore_ascii_case("cf_J_MouthBase_ty") {
                        reset_tfs.push(("cf_J_MouthBase_ty", tf.pos, tf.rot, tf.scale));
                    }
                }
            }
            if !reset_tfs.is_empty() {
                if let Some(full) = self.head_full_posed.as_mut() {
                    let mut full_changed = false;
                    for tf in full.tfs.values_mut() {
                        for &(bname, pos, rot, scale) in &reset_tfs {
                            if tf.name.eq_ignore_ascii_case(bname) {
                                tf.pos = pos;
                                tf.rot = rot;
                                tf.scale = scale;
                                full_changed = true;
                            }
                        }
                    }
                    if full_changed {
                        full.rebuild_worlds();
                    }
                }
            }
        }
    }

    fn finish_animator_pose(&mut self,delta_seconds:f32,sampled:bool){
        self.finish_animator_transforms(sampled,delta_seconds,0);
        let t=std::time::Instant::now();
        self.apply_body_interaction(delta_seconds);
        crate::okanim::prof::add(17,t);
        self.finish_paired_dynamics(delta_seconds);
    }

    pub(crate) fn apply_body_interaction(&mut self,dt:f32){
        let (Some(interaction),Some(body))=(&mut self.body_interaction,&mut self.body_skel) else{return;};
        if !interaction.reaction.is_playing(){return;}
        let mut sk=crate::finalik::IkSkeleton::new_batched(body);
        let root=sk.world_rot("cf_j_root").unwrap_or(crate::finalik::IDENTITY);
        let offsets=interaction.offsets(dt,root);
        // A standalone reaction preserves the sampled animation pose. Paired
        // playback instead adds these offsets to its existing contact solver.
        let solver=&mut interaction.solver;
        for (effector,offset) in solver.effectors.iter_mut().zip(offsets){
            effector.position_weight=0.;effector.rotation_weight=0.;effector.position_offset=offset;
        }
        solver.update(&mut sk);
        // Batched IK changes local TRS without publishing world matrices.
        // Standalone playback must publish before physics and skin export,
        // exactly as the paired solver does after removing its proxies.
        sk.sk.rebuild_worlds();
    }

    /// `dt` and `kind` only reach the mods' frame (crate::mod_frame): 0 for a lone character, 1 in a pair frame (whose
    /// sampling passes no frame time, dt 0).
    fn finish_animator_transforms(&mut self, sampled: bool, dt: f32, kind: u32) {
        use crate::okanim::prof;
        // The character's id for mods: the same key the dynamics use for it (crate::px::current_group).
        let (character, sex, anim_time) = (self as *const Self as u64, self.sex as i32, self.anim_time);
        if let Some(sk) = self.body_skel.as_mut() {
            let mut locals = false;
            let t = std::time::Instant::now();
            if sampled {
                if self.sex == 1 {
                    crate::shape::apply_body_shape_always_locals(sk, self.body_shaped.as_ref().unwrap());
                    locals = true;
                    let scene = crate::anim::limb_scene_of(self.limb_scene_mode, self.anim_scene_mode);
                    let (arm, hand) = crate::anim::clip_limb_corrections_mode(&self.game_root, &self.anim_clip, scene);
                    crate::pose::log_limb_correction_flags(&self.anim_clip, scene, arm, hand);
                    crate::pose::apply_scene_limb_size_corrections_locals(sk, arm, hand);
                }
            }
            prof::add(12, t);
            let t = std::time::Instant::now();
            locals |= self.hand_shapes.apply_cached_locals(sk, &mut self.hand_shape_ids);
            locals |= apply_user_fk_locals(sk, &self.user_fk, &mut self.user_fk_ids);
            locals |= crate::belly_bulge::apply_penis_size(sk, &mut self.penis_size);
            locals |= apply_user_bone_pos_scale_locals(sk, &self.user_bone_pos_scale, &mut self.user_bone_ps_ids);
            // Shape, limb sizes, hand shapes and FK change local transforms only: the worlds are published once.
            if locals { sk.rebuild_worlds(); }
            prof::add(13, t);
            let t = std::time::Instant::now();
            let run_expr = crate::anim::clip_expression_bone_mode(&self.game_root, &self.anim_clip, self.anim_scene_mode);
            let lock_mmdd = self.mmdd_world_lock && self.user_fk.is_empty();
            let locked = lock_mmdd.then(|| capture_mmdd_cf_j_rel_world_rots(sk));
            if run_expr {
                if let Some(config) = &self.pv_config { config.apply(sk, self.pv_mask, self.pv_fk || !self.user_fk.is_empty()); }
                if self.expression_mask.is_none() { crate::pose::apply_expression_bone(sk); }
            }
            if let Some(mask) = self.expression_mask { crate::pose::apply_expression_bone_masked(sk, mask); }
            prof::add(14, t);
            let t = std::time::Instant::now();
            let base = crate::pose::capture_abm_baseline(sk, &self.abm);
            crate::pose::apply_abm(sk, &self.abm, 0, &base);
            if let Some((root_id, root_rot, saved)) = locked {
                apply_mmdd_world_lock_post_deform(sk, root_id, root_rot, &saved, run_expr, &base, &self.abm);
            }
            prof::add(15, t);
            // Mods' post-pose bones (crate::mod_frame; one atomic load without a mod host).
            if crate::mod_frame::active() {
                let t = std::time::Instant::now();
                crate::mod_frame::post_pose(sk, character, sex, kind, dt, anim_time);
                prof::add(41, t);
            }
            let t = std::time::Instant::now();
            // Studio IK after the bone modifiers: a target is where the limb ends up.
            apply_studio_ik(sk, &mut self.studio_ik_solver, &self.studio_ik, &self.studio_ik_rotations, &self.studio_ik_weights);
            prof::add(16, t);
        }
    }
    /// Builds the Studio IK solver from the shared resources (FullBodyBipedIK config and body-bone prefab).
    pub(crate) fn prepare_studio_ik(&mut self, root: &std::path::Path) -> Result<(), String> {
        if self.studio_ik_solver.is_none() {
            let mut solver = crate::h_playback::body_reaction_solver(self, root)?;
            // Studio posing places limbs exactly; the game prefab iteration count is tuned for animated contacts.
            solver.iterations = solver.iterations.max(12);
            self.studio_ik_solver = Some(solver);
        }
        Ok(())
    }
    /// Skeleton-space position of an IK effector's bone in the current pose.
    pub(crate) fn ik_effector_position(&self, effector: usize) -> Option<[f32; 3]> {
        let solver = self.studio_ik_solver.as_ref()?;
        // Bend goals sit at the limb's middle joint (elbow / knee).
        let bone = if effector >= STUDIO_BEND_FIRST { solver.bend_constraints.get(effector - STUDIO_BEND_FIRST + 1)?.bone2.clone()? } else { solver.effectors.get(effector)?.bone.clone()? };
        let sk = self.body_skel.as_ref()?;
        let id = body_bone_id(sk, &bone)?;
        let i = sk.tfs.get(&id).map(|t| t.name.clone())?;
        sk.world_tf(&i).map(|m| [m[0][3], m[1][3], m[2][3]])
    }
    /// Local rotation (Unity Euler degrees) of a body bone as currently posed (FK editing starts from it).
    pub(crate) fn body_bone_euler(&self, name: &str) -> Option<[f32; 3]> {
        let sk = self.body_skel.as_ref()?;
        let id = body_bone_id(sk, name)?;
        Some(crate::pose::quat_to_unity_euler(sk.tfs.get(&id)?.rot))
    }
    pub(crate) fn finish_paired_dynamics(&mut self,delta_seconds:f32){
        // Parts the owner draws on the GPU (scene_gpu_parts) are solved but not skinned on the CPU.
        let gpu=std::mem::take(&mut self.scene_gpu_parts);
        self.finish_paired_dynamics_filtered(delta_seconds,None,&gpu);
        self.scene_gpu_parts=gpu;
    }

    pub(crate) fn finish_paired_dynamics_observed(&mut self,delta_seconds:f32,observer:Option<crate::ffi::PrivateSkinObserver>){
        self.finish_paired_dynamics_filtered(delta_seconds,observer,&[]);
    }
    pub(crate) fn finish_paired_dynamics_filtered(&mut self,delta_seconds:f32,observer:Option<crate::ffi::PrivateSkinObserver>,excluded:&[usize]){
        let profiling=std::env::var("OK_ANIM_PROFILE").ok().as_deref()==Some("1");let start=std::time::Instant::now();
        {let _trace=crate::native_profile::Scope::new(4);
        if let Some(body)=self.body_skel.as_mut() { self.head_look.apply_preserving_fk(body,delta_seconds,&self.user_fk); crate::dbone::apply_head_tilt(body, crate::px::debug_head_tilt()); }
        self.update_body_dynamics(delta_seconds);}
        let body=start.elapsed();
        // Her clothes over her skin (belly_bulge::CoverField) is built while her clothes chains run: 0.9 ms of her
        // accessories' part of the pair frame, on its longest path (trace 2026-11-08).
        let prep=crate::belly_bulge::CoverField::prepare(self as *const Self as usize,&self.parts,self.body_skel.as_ref());
        let palette_only=crate::anim::is_shared_root(&self.game_root);
        let studio=crate::anim::clip_expression_bone_mode(&self.game_root,&self.anim_clip,self.anim_scene_mode);
        let flags=self.collider_settings.resolve(studio,self.collider_overrides);
        // Her accessories that do not read what her clothes chains move are solved while those run (1.4 ms of the pair
        // frame's longest path, her clothes chains alone with the pool idle, trace 2026-11-10): the chains step on a copy
        // of her pose and are written back after; the rest of her accessories after that, as before.
        let early=self.early_accessories(delta_seconds,flags);
        {let _trace=crate::native_profile::Scope::new(5);
            // (early_accessories is Some only with her clothes runtime and her body.)
            if let (Some(sel),true)=(early.as_deref(),self.clothes_dynamic_runtime.is_some()&&self.body_skel.is_some()) {
                let (_,mut state)=self.clothes_dynamic_runtime.take().expect("clothes runtime");
                // Her pose and colliders are only read while both run: lent to both, not copied.
                let pose=self.body_skel.take().expect("body");let colliders=std::mem::take(&mut self.body_colliders);
                let group=self as *const Self as u64;let physx=self.physx_secondary;
                let solver=self.physics.solver(Some(crate::okphysics::CLOTHES),crate::px::PhysicsComponent::Clothes);
                {let _group=crate::px::enter_group(group,physx);let _solver=crate::px::enter_solver(solver);crate::dbone::publish_body_proxy(group,&pose,&self.cloth_thickness());}
                // The cover field is built beside them unless a garment among them is kept over her skin (it needs it).
                let garment=sel.iter().zip(&self.parts).any(|(e,p)|*e&&p.role.starts_with("clothes")&&p.role!="clothes_shoes");
                let (pose_ref,colliders_ref)=(&pose,&colliders);
                let (_,built)=rayon::join(||{let _trace=crate::native_profile::Scope::new(63);Self::step_clothes_alone(&mut state,pose_ref,colliders_ref,flags,delta_seconds,group,physx,solver)},||{
                    let (now,later)=if garment {(prep.and_then(crate::belly_bulge::CoverField::build),None)} else {(None,prep)};
                    self.cover_ready=Some(now);
                    let early_pass=||{let _trace=crate::native_profile::Scope::new(7);
                        self.update_dynamic_accessories_pass(delta_seconds,palette_only,true,observer,excluded,AccPass::Early(sel),Some((pose_ref,colliders_ref)));};
                    rayon::join(early_pass,move||later.and_then(crate::belly_bulge::CoverField::build)).1
                });
                if !garment {self.cover_ready=Some(built);}
                self.body_colliders=colliders;self.body_skel=Some(pose);
                let t=std::time::Instant::now();
                if let Some(body)=self.body_skel.as_mut() {state.copy_simulated_pose_filtered(body,delta_seconds==0.0);}
                crate::okanim::prof::add(25,t);
                self.clothes_dynamic_runtime=Some((flags,state));
            } else {
            let built=match prep {
                Some(prep)=>{let (_,built)=rayon::join(||self.update_clothes_dynamics(delta_seconds),move||crate::belly_bulge::CoverField::build(prep));built}
                None=>{self.update_clothes_dynamics(delta_seconds);None}
            };
            self.cover_ready=Some(built);}}
        let clothes=start.elapsed();
        {let _trace=crate::native_profile::Scope::new(6);if let Some(mut ex) = self.skel_export.take() {
            crate::skel_export::refresh_pose(self, &mut ex);
            self.skel_export = Some(ex);
        }}
        let exported=start.elapsed();
        {let _trace=crate::native_profile::Scope::new(7);
            let pass=match early.as_deref() {Some(sel)=>AccPass::Late(sel),None=>AccPass::All};
            self.update_dynamic_accessories_pass(delta_seconds,palette_only,true,observer,excluded,pass,None);}
        crate::okanim::prof::add_us(7, body.as_micros() as u64);
        crate::okanim::prof::add_us(8, (clothes - body).as_micros() as u64);
        crate::okanim::prof::add_us(9, (exported - clothes).as_micros() as u64);
        crate::okanim::prof::add_us(10, (start.elapsed() - exported).as_micros() as u64);
        if profiling {eprintln!("OK animation dynamics body_ms={:.3} clothes_ms={:.3} export_ms={:.3} accessories_ms={:.3} rest_ms={:.3}",body.as_secs_f64()*1000.,(clothes-body).as_secs_f64()*1000.,(exported-clothes).as_secs_f64()*1000.,(start.elapsed()-exported).as_secs_f64()*1000.,(start.elapsed()-clothes).as_secs_f64()*1000.);}
    }

    /// External Animator locals, before ShapeBody.UpdateAlways and ABMX.
    /// Validate the entire frame before touching either pose or particle history.
    pub fn apply_external_body_frame(&mut self, t: f32, dt: f32, poses: &[crate::ffi::OkBodyPose]) -> bool {
        if !t.is_finite() || !dt.is_finite() || dt < 0.0 { return false; }
        let Some(shaped) = self.body_shaped.as_ref() else { return false; };
        let Some(export) = self.skel_export.as_ref() else { return false; };
        let mut resolved = Vec::with_capacity(poses.len());
        let mut seen = std::collections::HashSet::new();
        for p in poses {
            let Some(b) = export.bones.get(p.bone as usize) else { return false; };
            if b.pose_locked || !seen.insert(p.bone) { return false; }
            let Some((&id, _)) = shaped.tfs.iter().find(|(_,tf)|tf.name.eq_ignore_ascii_case(&b.name)) else { return false; };
            let q2: f32 = p.rotation.iter().map(|v|v*v).sum();
            if !p.position.iter().chain(&p.rotation).chain(&p.scale).all(|v|v.is_finite()) ||
                !q2.is_finite() || q2 < 1e-12 || p.scale.iter().any(|v|v.abs()<1e-8) { return false; }
            resolved.push((id,p,q2.sqrt()));
        }
        self.mmdd_world_lock = false;
        self.anim_time = t.max(0.0);
        self.reset_animator_pose();
        let body = self.body_skel.as_mut().unwrap();
        for (id,p,length) in resolved {
            let tf = body.tfs.get_mut(&id).unwrap();
            tf.pos = p.position;
            // Preserve source float quaternions that are already unit length.
            // Renormalizing them perturbs long collision-chain histories.
            tf.rot = if (length-1.).abs()<=1e-6 {p.rotation} else {p.rotation.map(|v|v/length)};
            tf.scale = p.scale;
        }
        // An external UE clip has no Unity source scene. Auto follows this
        // preview's Studio policy; explicit Maker/normal/H/Studio still wins.
        let selected_scene = self.anim_scene_mode;
        if selected_scene == 0 { self.anim_scene_mode = 4; }
        self.finish_animator_pose(dt, true);
        self.anim_scene_mode = selected_scene;
        true
    }

    pub fn anim_duration(&self) -> f32 {
        if let Some(fade)=self.anim_crossfade.as_ref().filter(|f|f.layer.is_none()) {return fade.source_length;}
        crate::anim::clip_duration_parameters(&self.game_root, &self.anim_clip,&self.anim_parameters)
    }

    pub(crate) fn set_anim_float(&mut self,name:&str,value:f32)->bool {
        // A native pair clip (H scene) has no controller entry to list its floats: the pair setup seeds the ones its blend
        // trees read (h_playback::set_native_pair_parameters: height, motion), and those stay settable. The pair's clock is
        // its own (the playback's elapsed), so nothing here rescales it.
        if value.is_finite()&&!self.is_anim_transitioning()&&self.anim_parameters.contains_key(name)
            &&crate::anim::animation_float_parameters(&self.game_root,&self.anim_clip).is_empty()&&!crate::anim::crossfade::declared_float(&self.game_root,&self.anim_clip,name) {
            self.anim_parameters.insert(name.to_string(),value);return true;
        }
        if self.is_anim_transitioning()||!value.is_finite()||!(crate::anim::animation_float_parameters(&self.game_root,&self.anim_clip).iter().any(|p|p.name==name)||crate::anim::crossfade::declared_float(&self.game_root,&self.anim_clip,name)) {return false;}
        let previous=self.anim_duration();
        let mut candidate=self.anim_parameters.clone();
        candidate.insert(name.to_string(),value);
        if !crate::anim::valid_animation_clock(&self.game_root,&self.anim_clip,&candidate) {return false;}
        let current=crate::anim::clip_duration_parameters(&self.game_root,&self.anim_clip,&candidate);
        // A nonpositive/overflowing state clock is not a usable playback
        // duration. Reject it before mutating parameters or particle history.
        if !current.is_finite()||current<=0. {return false;}
        let mut clock=self.anim_clock;
        if clock!=crate::anim::crossfade::Clock::default() {
            let phase=((self.anim_time as f64-self.anim_clock.epoch as f64)/previous as f64+self.anim_clock.phase as f64) as f32;
            if !phase.is_finite(){return false;}
            clock=crate::anim::crossfade::Clock{epoch:self.anim_time,phase};
        }
        self.anim_parameters=candidate;self.anim_clock=clock;
        if clock==crate::anim::crossfade::Clock::default()&&previous>0. {self.anim_time*=current/previous;}
        true
    }

    pub(crate) fn crossfade(&mut self,to:&str,blend:f32,offset:f32)->bool {
        if self.is_anim_transitioning() {return false;}
        let Some(fade)=crate::anim::crossfade::CrossFade::new(&self.game_root,&self.anim_clip,to,&self.anim_parameters,self.anim_clock,self.anim_time,blend,offset) else{return false;};
        self.anim_clip=to.into();self.anim_clock=fade.to_clock;
        self.anim_crossfade=(fade.seconds>0.).then_some(fade);true
    }

    /// The scene the limb size corrections are answered from: `limb_scene_mode` when it names one
    /// (1..=4), else `anim_scene_mode`. See `limb_scene_mode` for why the two are separable.
    pub(crate) fn limb_scene(&self) -> i32 {
        crate::anim::limb_scene_of(self.limb_scene_mode, self.anim_scene_mode)
    }

    /// `(correct_arm, correct_hand)` for the active clip under `limb_scene`.
    pub(crate) fn limb_corrections(&self) -> (bool, bool) {
        crate::anim::clip_limb_corrections_mode(&self.game_root, &self.anim_clip, self.limb_scene())
    }

    pub(crate) fn reset_anim_clock(&mut self) {self.anim_clock=Default::default();self.anim_crossfade=None;self.anim_layer_crossfades.clear();}
    pub(crate) fn is_anim_transitioning(&self)->bool {self.anim_crossfade.is_some()||!self.anim_layer_crossfades.is_empty()}
    pub(crate) fn anim_layer_transition(&self,index:usize)->Option<&crate::anim::crossfade::CrossFade> {
        if index==0 {self.anim_crossfade.as_ref()}else{self.anim_layer_crossfades.get(&index)}
    }

    pub(crate) fn crossfade_layer(&mut self,to:&str,index:usize,blend:f32,offset:f32)->bool {
        if self.anim_crossfade.is_some()||self.anim_clock!=Default::default()||self.anim_layer_crossfades.contains_key(&index) {return false;}
        let Some(fade)=crate::anim::crossfade::CrossFade::new_layer(&self.game_root,&self.anim_clip,to,index,&self.anim_parameters,self.anim_time,blend,offset) else{return false;};
        let mut parameters=self.anim_parameters.clone();
        parameters.insert(crate::anim::layer_start_time_name(index),fade.to_clock.epoch);
        parameters.insert(crate::anim::layer_start_phase_name(index),fade.to_clock.phase);
        if !crate::anim::valid_animation_clock(&self.game_root,to,&parameters) {return false;}
        self.anim_clip=to.into();self.anim_parameters=parameters;
        if fade.seconds>0. {self.anim_layer_crossfades.insert(index,fade);}true
    }

    pub(crate) fn set_anim_trigger(&mut self,name:&str)->bool {
        if self.is_anim_transitioning() {return false;}
        let Some(candidate)=crate::anim::animation_trigger_parameters(&self.game_root,&self.anim_clip,&self.anim_parameters,name,self.anim_time) else {return false;};
        let duration=crate::anim::clip_duration_parameters(&self.game_root,&self.anim_clip,&candidate);
        if !duration.is_finite()||duration<=0. {return false;}
        self.anim_parameters=candidate;
        // Re-entry consumes the event immediately. The caller samples at this
        // same elapsed time; base/sync clocks, layer weights and physics stay.
        true
    }

    pub fn skin_all(&mut self) {self.skin_all_impl(true);}
    pub(crate) fn skin_display_except(&mut self,excluded:&[usize]) {self.skin_all_impl_filtered(true,None,excluded);}
    pub(crate) fn query_private_geometry(&mut self,index:usize)->bool {
        let policy=AccessoryFramePolicy::read();
        let body=self.body_skel.as_ref();
        let clothes=self.clothes_dynamic_runtime.as_ref().map(|(_,state)|&state.skel).or(body);
        let head=self.head_full_posed.as_ref().or(self.head_skel.as_ref());
        let Some(part)=self.parts.get_mut(index) else{return false;};
        let Some(runtime)=part.runtime_accessory.as_ref() else{return false;};
        let Some((positions,normals,tangents))=runtime.render_solved(runtime.skin_body(body,clothes),head,policy,None) else{return false;};
        part.positions=positions;part.normals=normals;part.rest_tangents=tangents;true
    }
    pub(crate) fn query_private_geometries(&mut self,indices:&[usize])->bool {
        let mut unique=std::collections::HashSet::new();
        if indices.iter().any(|i|!unique.insert(*i)||self.parts.get(*i).and_then(|p|p.runtime_accessory.as_ref()).is_none()){return false;}
        let policy=AccessoryFramePolicy::read();let body=self.body_skel.as_ref();
        let clothes=self.clothes_dynamic_runtime.as_ref().map(|(_,state)|&state.skel).or(body);
        let head=self.head_full_posed.as_ref().or(self.head_skel.as_ref());
        let read=|index:&usize| {let runtime=self.parts[*index].runtime_accessory.as_ref()?;runtime.render_solved(runtime.skin_body(body,clothes),head,policy,None)};
        // All workers read the same solved pose. Publish only after every query
        // succeeds; this path never advances animation or particle histories.
        let results:Option<Vec<_>>=if indices.len()>=4 {use rayon::prelude::*;native_parallel_work(||indices.par_iter().map(read).collect())}else{indices.iter().map(read).collect()};
        let Some(results)=results else{return false;};
        for(index,(positions,normals,tangents))in indices.iter().zip(results){let part=&mut self.parts[*index];part.positions=positions;part.normals=normals;part.rest_tangents=tangents;}
        true
    }

    fn skin_all_impl(&mut self,reuse_buffers:bool) {self.skin_all_impl_observed(reuse_buffers,None);}

    pub(crate) fn skin_all_observed(&mut self,observer:Option<crate::ffi::PrivateSkinObserver>){self.skin_all_impl_observed(true,observer);}

    fn skin_all_impl_observed(&mut self,reuse_buffers:bool,observer:Option<crate::ffi::PrivateSkinObserver>) {
        self.skin_all_impl_filtered(reuse_buffers,observer,&[]);
    }
    fn skin_all_impl_filtered(&mut self,reuse_buffers:bool,observer:Option<crate::ffi::PrivateSkinObserver>,excluded:&[usize]) {
        let profile=std::env::var("OK_ANIM_PROFILE").ok().as_deref()==Some("1");
        let mut prep_ms=0.;let mut skin_ms=0.;let mut vertices=0usize;let mut count=0usize;
        // Explicit CPU geometry queries remain supported for shared sessions;
        // refresh render vertices from the already solved pose, without time
        // advancement. Ordinary shared playback only consumes the palette.
        if crate::anim::is_shared_root(&self.game_root) {
            self.render_solved_accessories_filtered(observer,excluded);
        }
        // Smoothing mutates weights/indices in the temporary mesh. Preserve
        // the authored inputs when this optional diagnostic mode is enabled.
        let reuse_weights=reuse_buffers && std::env::var("OK_SMOOTH").ok().and_then(|s|s.parse::<usize>().ok()).unwrap_or(0)==0;
        let skip_gpu = crate::profile::var("OK_SKELMESH").ok().as_deref() == Some("1");
        for part in &mut self.parts {
            if part.runtime_accessory.is_some() { continue; }
            if skip_gpu && (part.skel_kind == 1 || part.skel_kind == 2 || part.skel_kind == 3) {
                continue;
            }
            let begin=std::time::Instant::now();
            part.positions.clone_from(&part.rest_positions);
            part.normals.clone_from(&part.rest_normals);
            let mut mesh = ExtractedMesh {
                runtime_textures: Default::default(), texture_plan: Vec::new(),
                shader_extra_textures: Default::default(),
                name: part.name.clone(),
                obj: String::new(),
                path_id: 0,
                renderer_ids: Vec::new(),
                renderer_names: Vec::new(),
                renderer_skinned: None,
                mat: None,
                submesh_ranges: Vec::new(),
                submesh_index: 0,
                hair_shader_hint: false,
                texture_png: None,
                texture_name: String::new(),
                color_mask_png: None,
                alpha_mask_png: None,
                detail_mask_png: None,
                line_mask_png: None,
                normal_map_png: None,
                normal_mask_png: None,
                source_tangents: None,
                tangents: Vec::new(),
                hair_gloss_png: None,
                positions: if reuse_buffers {std::mem::take(&mut part.positions)} else {part.positions.clone()},
                normals: if reuse_buffers {std::mem::take(&mut part.normals)} else {part.normals.clone()},
                rest_normals: if reuse_buffers {std::mem::take(&mut part.rest_normals)} else {part.rest_normals.clone()},
                uvs: if reuse_buffers {Vec::new()} else {part.uvs.clone()},
                uv2: if reuse_buffers {Vec::new()} else {part.uv2.clone()},
                uv3: if reuse_buffers {Vec::new()} else {part.uv3.clone()},
                uv4: if reuse_buffers {Vec::new()} else {part.uv4.clone()},
                vertex_colors: if reuse_buffers {Vec::new()} else {part.vertex_colors.clone()},
                indices: if reuse_buffers {std::mem::take(&mut part.indices)} else {part.indices.clone()},
                weights: if reuse_weights {std::mem::take(&mut part.weights)} else {part.weights.clone()},
                bone_idx: if reuse_weights {std::mem::take(&mut part.bone_idx)} else {part.bone_idx.clone()},
                bind_poses: if reuse_buffers {std::mem::take(&mut part.bind_poses)} else {part.bind_poses.clone()},
                bone_names: Vec::new(),
                smr_skel: None,
                bone_implants: Vec::new(),
                rest_positions: if reuse_buffers {std::mem::take(&mut part.rest_positions)} else {part.rest_positions.clone()},
                parent_bone: part.parent_bone.clone(),
                rigid_follow_bone: part.rigid_follow_bone.clone(),
                skel_kind: part.skel_kind,
                blend_shapes: Vec::new(),
                prefab_local: None,
                move_nodes: [None, None],
                deferred_dbones: None,
            };
            let prepared=std::time::Instant::now();
            match part.skel_kind {
                1 => {
                    if let Some(sk) = self.body_skel.as_ref() {
                        let _ = crate::skin_mesh_geometry(&mut mesh, sk);
                    }
                }
                2 => {
                    if let Some(sk) = self.head_skel.as_ref() {
                        let _ = crate::skin_mesh_geometry(&mut mesh, sk);
                    }
                    let delta = crate::head_onto_body(self.body_skel.as_ref(), self.head_skel.as_ref());
                    crate::apply_parent_geometry(&mut mesh, &delta);
                }
                3 => {
                    // Full head/hair meshes use their own prefab skeleton.
                    // Leaving these at rest while the face follows the walk
                    // produces a false CPU/GPU comparison and detached hair.
                    if let Some(sk) = self.head_full_posed.as_ref() {
                        let _ = crate::skin_mesh_geometry(&mut mesh, sk);
                        let delta = crate::head_onto_body(self.body_skel.as_ref(), Some(sk));
                        crate::apply_parent_geometry(&mut mesh, &delta);
                    }
                }
                _ => {}
            }
            if let Some(bone) = part.parent_bone.as_deref() {
                if let Some(m) = crate::bone_world(self.body_skel.as_ref(), self.head_skel.as_ref(), bone)
                {
                    crate::apply_parent_geometry(&mut mesh, &m);
                }
            }
            if profile {prep_ms+=(prepared-begin).as_secs_f64()*1000.;skin_ms+=prepared.elapsed().as_secs_f64()*1000.;vertices+=mesh.positions.len();count+=1;}
            if reuse_buffers {
                part.rest_positions=mesh.rest_positions;
                part.rest_normals=mesh.rest_normals;
                part.indices=mesh.indices;
                part.bind_poses=mesh.bind_poses;
            }
            if reuse_weights {part.weights=mesh.weights;part.bone_idx=mesh.bone_idx;}
            part.positions = mesh.positions;
            part.normals = mesh.normals;
        }
        if profile {eprintln!("OK animation cpu_mesh parts={count} vertices={vertices} cloning_ms={prep_ms:.3} skin_ms={skin_ms:.3}");}
    }

    /// Portable captures may have been exported by a palette-only crowd host.
    /// Their private-rig vertices are prefab-local until evaluated for the CPU
    /// procedural display. Solve the captured pose without advancing time.
    pub(crate) fn refresh_portable_render(&mut self) {
        self.update_dynamic_accessories_impl(0.0, false);
    }

    /// Split immutable assets from character parameters without changing the game cache layout.
    pub(crate) fn split_preview_resources(&self, card: &crate::card::CardInfo,
        save: impl FnMut(Option<usize>, &str, &str, Vec<u8>, bool) -> Result<(),String>) -> Result<Vec<u8>,String> {
        self.split_preview_resources_selected(card,true,save)
    }

    /// A renderer patch retains the base globals. Do not clone or serialize
    /// global extraction inputs just to discard them in the resource callback.
    pub(crate) fn split_preview_part_resources(&self, card: &crate::card::CardInfo,
        save: impl FnMut(Option<usize>, &str, &str, Vec<u8>, bool) -> Result<(),String>) -> Result<Vec<u8>,String> {
        self.split_preview_resources_selected(card,false,save)
    }

    fn split_preview_resources_selected(&self, card: &crate::card::CardInfo, include_globals:bool,
        mut save: impl FnMut(Option<usize>, &str, &str, Vec<u8>, bool) -> Result<(),String>) -> Result<Vec<u8>,String> {
        fn take<T: serde::Serialize + Default>(value: &mut T) -> Result<Option<Vec<u8>>,String> {
            let raw=bincode::serialize(value).map_err(|e|e.to_string())?;
            let default=bincode::serialize(&T::default()).map_err(|e|e.to_string())?;
            *value=T::default(); Ok((raw!=default).then_some(raw))
        }
        let mut snapshot=PreviewSnapshot {session:SessionBlob::from_session_selected(self,include_globals),
            collider_settings:if include_globals {self.collider_settings} else {Default::default()},
            hand_shapes:if include_globals {self.hand_shapes.clone()} else {Default::default()}};
        snapshot.session.game_root=PathBuf::new();
        macro_rules! global {($field:ident) => {
            if let Some(raw)=take(&mut snapshot.session.$field)? {save(None,stringify!($field),stringify!($field),raw,true)?;}
        };}
        if include_globals {
        global!(pv_config);
        global!(eye_look_config);
        global!(ramp_png);
        global!(body_rest);
        global!(body_dynamics);
        global!(body_colliders);
        global!(clothes_dynamics);
        global!(head_rest);
        global!(body_keys);
        global!(head_keys);
        global!(correct);
        global!(head_full_rest);
        if let Some(context)=self.accessory_context.as_deref(){
            save(None,"accessory_context","accessory_context",bincode::serialize(context).map_err(|e|e.to_string())?,true)?;
        }
        save(None,"collider_settings","collider_settings",bincode::serialize(&snapshot.collider_settings).map_err(|e|e.to_string())?,true)?;
        snapshot.collider_settings=Default::default();
        save(None,"hand_shapes","hand_shapes",bincode::serialize(&snapshot.hand_shapes).map_err(|e|e.to_string())?,true)?;
        snapshot.hand_shapes=Default::default();
        }
        let custom:Vec<&[u8]>=card.me_tex.values().map(|v|v.as_slice())
            .chain(card.ksox.values().map(Vec::as_slice)).chain(card.clothes_masks.values().map(Vec::as_slice))
            .chain(card.clothes_overlays.values().map(|v|v.0.as_slice())).collect();
        for (i,p) in snapshot.session.parts.iter_mut().enumerate() {
            if let Some(property)=&self.parts[i].source_property {
                validate_part_origin(property)?;
                save(Some(i),"part_origin","part_origin",bincode::serialize(property).map_err(|e|e.to_string())?,true)?;
            }
            macro_rules! model {($field:ident) => {
                if let Some(raw)=take(&mut p.$field)? {save(Some(i),stringify!($field),stringify!($field),raw,true)?;}
            };}
            if let Some(raw)=take(&mut p.positions)? {
                let shared=self.parts[i].positions==self.parts[i].rest_positions;
                save(Some(i),"positions",if shared {"rest_positions"} else {"positions"},raw,shared)?;
            }
            if let Some(raw)=take(&mut p.normals)? {
                let shared=self.parts[i].normals==self.parts[i].rest_normals;
                save(Some(i),"normals",if shared {"rest_normals"} else {"normals"},raw,shared)?;
            }
            if let Some(runtime)=p.runtime_accessory.as_mut() {
                runtime.source_validation = PrivateSourceValidation::default();
                if let Some(raw)=take(&mut runtime.source)? {save(Some(i),"accessory_source","accessory_model",raw,true)?;}
            }
            model!(rest_positions);
            model!(rest_normals);
            model!(rest_tangents);
            model!(uvs);
            model!(uv2);
            model!(uv3);
            model!(uv4);
            model!(vertex_colors);
            model!(indices);
            model!(weights);
            model!(bone_idx);
            model!(bind_poses);
            model!(blend_names);
            model!(blend_deltas);
            model!(morph_idx);
            model!(morph_dxyz);
            if let Some(mat)=p.source_material.as_mut() {
                let mut definition=mat.clone();definition.colors.clear();definition.floats.clear();
                let colors=std::mem::take(&mut mat.colors);let floats=std::mem::take(&mut mat.floats);
                *mat=crate::unity::MeshMaterial::default();mat.colors=colors;mat.floats=floats;
                save(Some(i),"material_definition","material",bincode::serialize(&definition).map_err(|e|e.to_string())?,true)?;
            }
            let material=self.parts[i].source_material.as_ref().map(|m|crate::card::me_mat_key(&m.name)).unwrap_or_default();
            let is_unique=|slot:&str,bytes:&[u8]| {
                let overrides=card.me_tex.keys().any(|(_,_,_,mat,property)|
                    mat==&material && property.eq_ignore_ascii_case(slot));
                let generated=slot=="_MainTex" && p.runtime_textures.contains_key(slot) &&
                    (p.role=="body" || p.role=="head" || p.role.starts_with("clothes"));
                let mask=slot=="_AlphaMask" && !card.clothes_masks.is_empty() &&
                    (p.role=="body" || p.role.starts_with("clothes"));
                overrides || generated || mask || custom.iter().any(|source|*source==bytes)
            };
            macro_rules! texture {($field:ident,$slot:literal) => {
                if let Some(bytes)=p.$field.take() {
                    let shared=!is_unique($slot,&bytes);
                    save(Some(i),stringify!($field),"texture",bincode::serialize(&bytes).map_err(|e|e.to_string())?,shared)?;
                }
            };}
            texture!(png,"_MainTex");
            texture!(alpha_mask,"_AlphaMask");
            texture!(hair_gloss,"_HairGloss");
            texture!(detail_mask,"_DetailMask");
            texture!(line_mask,"_LineMask");
            texture!(normal_map,"_NormalMap");
            texture!(normal_detail,"_NormalMapDetail");
            texture!(normal_mask,"_NormalMask");
            texture!(overtex_png,"_overtex");
            texture!(overtex2_png,"_overtex2");
            for (slot,bytes) in std::mem::take(&mut p.shader_textures) {
                let shared=!is_unique(&slot,&bytes);
                save(Some(i),&format!("shader_textures:{slot}"),"texture",bincode::serialize(&bytes).map_err(|e|e.to_string())?,shared)?;
            }
            if let Some(eye)=p.eye_draw.as_mut() {
                if let Some(raw)=take(&mut eye.raw_uvs)? {save(Some(i),"eye_raw_uvs","eye_raw_uvs",raw,true)?;}
                for layer in 0..2 {if let Some(bytes)=eye.textures[layer].take() {
                    let slot=if layer==0 {"overtex1"} else {"overtex2"};
                    save(Some(i),&format!("eye_texture_{layer}"),"texture",bincode::serialize(&bytes).map_err(|e|e.to_string())?,!is_unique(slot,&bytes))?;
                }}
            }
            if let Some(iris)=p.iris_runtime.as_mut() {
                if let Some(raw)=take(&mut iris.raw_uvs)? {save(Some(i),"iris_raw_uvs","uvs",raw,true)?;}
            }
            if let Some(item)=p.item_draw.as_mut() {if let Some(bytes)=item.color_mask.take() {
                let shared=!is_unique("_ColorMask",&bytes);
                save(Some(i),"item_color_mask","texture",bincode::serialize(&bytes).map_err(|e|e.to_string())?,shared)?;
            }}
        }
        bincode::serialize(&snapshot).map_err(|e|e.to_string())
    }

    pub(crate) fn audit_preview_residue(residue:&[u8])->Result<(),String> {
        use bincode::Options;
        let snapshot:PreviewSnapshot=bincode::DefaultOptions::new().with_fixint_encoding()
            .with_limit(crate::portable::MAX_BYTES).reject_trailing_bytes().deserialize(residue).map_err(|e|e.to_string())?;
        for p in snapshot.session.parts {
            if p.runtime_accessory.as_ref().is_some_and(|r|!r.source.positions.is_empty() || !r.source.indices.is_empty()) {
                return Err("card residue contains an accessory model".into());
            }
            if !p.positions.is_empty() || !p.normals.is_empty() || !p.rest_positions.is_empty() || !p.rest_normals.is_empty() || !p.rest_tangents.is_empty() || !p.uvs.is_empty() || !p.uv2.is_empty() || !p.uv3.is_empty() || !p.uv4.is_empty() || !p.vertex_colors.is_empty() || !p.indices.is_empty() || !p.weights.is_empty() || !p.bone_idx.is_empty() || !p.bind_poses.is_empty() || !p.blend_names.is_empty() || !p.blend_deltas.is_empty() || !p.morph_idx.is_empty() || !p.morph_dxyz.is_empty() || p.png.is_some() || p.alpha_mask.is_some() || p.hair_gloss.is_some() || p.detail_mask.is_some() || p.line_mask.is_some() || p.normal_map.is_some() || p.normal_detail.is_some() || p.normal_mask.is_some() || p.overtex_png.is_some() || p.overtex2_png.is_some() || !p.shader_textures.is_empty() {return Err("card residue contains embedded model or texture assets".into());}
            if p.source_material.as_ref().is_some_and(|m|!m.shader.is_empty() || !m.tex_slots.is_empty()) {
                return Err("card residue contains a material definition".into());
            }
            if p.eye_draw.as_ref().is_some_and(|eye|eye.textures.iter().any(Option::is_some) || eye.raw_uvs.iter().any(|uv|!uv.is_empty())) ||
                p.iris_runtime.as_ref().is_some_and(|iris|!iris.raw_uvs.is_empty()) {
                return Err("card residue contains shared eye assets".into());
            }
            if p.item_draw.as_ref().is_some_and(|m|m.color_mask.is_some()) {return Err("card residue contains a color mask".into());}
        }
        if snapshot.session.body_rest.is_some() || snapshot.session.head_rest.is_some() ||
            !snapshot.session.body_keys.is_empty() || !snapshot.session.head_keys.is_empty() || snapshot.session.ramp_png.is_some() {
            return Err("card residue contains shared rig/shape/ramp assets".into());
        }
        Ok(())
    }

    pub(crate) fn merge_preview_resources(residue:&[u8], references:&[crate::portable_resources::ResourceRef],
        mut resolve:impl FnMut(&crate::portable_resources::ResourceRef)->Result<Vec<u8>,String>) -> Result<Self,String> {
        use bincode::Options;
        fn read<T:serde::de::DeserializeOwned>(raw:&[u8])->Result<T,String> {
            bincode::DefaultOptions::new().with_fixint_encoding().with_limit(crate::portable::MAX_BYTES)
                .reject_trailing_bytes().deserialize(raw).map_err(|e|e.to_string())
        }
        let mut snapshot:PreviewSnapshot=read(residue)?;
        let mut origins=std::collections::BTreeMap::new();
        let mut accessory_context=None;
        if !snapshot.session.game_root.as_os_str().is_empty() {return Err("shared card has a game root".into());}
        for reference in references {
            let raw=resolve(reference)?;
            if let Some(i)=reference.part {
                let p=snapshot.session.parts.get_mut(i).ok_or("resource part index out of range")?;
                match reference.field.as_str() {
                    "part_origin" => {let property:String=read(&raw)?;validate_part_origin(&property)?;if origins.insert(i,property).is_some(){return Err("duplicate part origin".into());}},
                    "positions" => p.positions=read(&raw)?,
                    "normals" => p.normals=read(&raw)?,
                    "accessory_source" => p.runtime_accessory.as_mut().ok_or("accessory placement missing")?.replace_source(read(&raw)?),
                    "rest_positions" => p.rest_positions=read(&raw)?,
                    "rest_normals" => p.rest_normals=read(&raw)?,
                    "rest_tangents" => p.rest_tangents=read(&raw)?,
                    "uvs" => p.uvs=read(&raw)?,
                    "uv2" => p.uv2=read(&raw)?,
                    "uv3" => p.uv3=read(&raw)?,
                    "uv4" => p.uv4=read(&raw)?,
                    "vertex_colors" => p.vertex_colors=read(&raw)?,
                    "indices" => p.indices=read(&raw)?,
                    "weights" => p.weights=read(&raw)?,
                    "bone_idx" => p.bone_idx=read(&raw)?,
                    "bind_poses" => p.bind_poses=read(&raw)?,
                    "blend_names" => p.blend_names=read(&raw)?,
                    "blend_deltas" => p.blend_deltas=read(&raw)?,
                    "morph_idx" => p.morph_idx=read(&raw)?,
                    "morph_dxyz" => p.morph_dxyz=read(&raw)?,
                    "png" => p.png=Some(read(&raw)?),
                    "alpha_mask" => p.alpha_mask=Some(read(&raw)?),
                    "hair_gloss" => p.hair_gloss=Some(read(&raw)?),
                    "detail_mask" => p.detail_mask=Some(read(&raw)?),
                    "line_mask" => p.line_mask=Some(read(&raw)?),
                    "normal_map" => p.normal_map=Some(read(&raw)?),
                    "normal_detail" => p.normal_detail=Some(read(&raw)?),
                    "normal_mask" => p.normal_mask=Some(read(&raw)?),
                    "overtex_png" => p.overtex_png=Some(read(&raw)?),
                    "overtex2_png" => p.overtex2_png=Some(read(&raw)?),
                    "material_definition" => {
                        let mut definition:crate::unity::MeshMaterial=read(&raw)?;
                        let parameters=p.source_material.as_mut().ok_or("material parameters missing")?;
                        definition.colors=std::mem::take(&mut parameters.colors);definition.floats=std::mem::take(&mut parameters.floats);
                        *parameters=definition;
                    }
                    "eye_raw_uvs" => p.eye_draw.as_mut().ok_or("eye material missing")?.raw_uvs=read(&raw)?,
                    "eye_texture_0" => p.eye_draw.as_mut().ok_or("eye material missing")?.textures[0]=Some(read(&raw)?),
                    "eye_texture_1" => p.eye_draw.as_mut().ok_or("eye material missing")?.textures[1]=Some(read(&raw)?),
                    "iris_raw_uvs" => p.iris_runtime.as_mut().ok_or("iris parameters missing")?.raw_uvs=read(&raw)?,
                    "item_color_mask" => p.item_draw.as_mut().ok_or("item material missing")?.color_mask=Some(read(&raw)?),
                    field if field.starts_with("shader_textures:") => {
                        p.shader_textures.insert(field[16..].into(),read(&raw)?);
                    }
                    _ => return Err("unsupported part resource field".into()),
                }
            } else {match reference.field.as_str() {
                "accessory_context" => {
                    let context:crate::accessory_extract::Context=read(&raw)?;
                    if context.schema!=1{return Err("unsupported accessory context schema".into());}
                    accessory_context=Some(std::sync::Arc::new(context));
                },
                "pv_config" => snapshot.session.pv_config=read(&raw)?,
                "eye_look_config" => snapshot.session.eye_look_config=read(&raw)?,
                "ramp_png" => snapshot.session.ramp_png=read(&raw)?,
                "body_rest" => snapshot.session.body_rest=read(&raw)?,
                "body_dynamics" => snapshot.session.body_dynamics=read(&raw)?,
                "body_colliders" => snapshot.session.body_colliders=read(&raw)?,
                "clothes_dynamics" => snapshot.session.clothes_dynamics=read(&raw)?,
                "head_rest" => snapshot.session.head_rest=read(&raw)?,
                "body_keys" => snapshot.session.body_keys=read(&raw)?,
                "head_keys" => snapshot.session.head_keys=read(&raw)?,
                "correct" => snapshot.session.correct=read(&raw)?,
                "head_full_rest" => snapshot.session.head_full_rest=read(&raw)?,
                "collider_settings" => snapshot.collider_settings=read(&raw)?,
                "hand_shapes" => snapshot.hand_shapes=read(&raw)?,
                _ => return Err("unsupported global resource field".into()),
            }}
        }
        let mut session=snapshot.session.into_session_with_settings(snapshot.collider_settings,snapshot.hand_shapes);
        session.accessory_context=accessory_context;
        for (i,property) in origins {session.parts[i].source_property=Some(property);}
        session.anim_clip.clear();session.coordinate_count=1;Ok(session)
    }

    pub(crate) fn preview_accessory_parts(base:&crate::portable_resources::SplitSnapshot)
        ->Result<std::collections::BTreeSet<usize>,String>{
        use bincode::Options;
        let snapshot:PreviewSnapshot=bincode::DefaultOptions::new().with_fixint_encoding()
            .with_limit(crate::portable::MAX_BYTES).reject_trailing_bytes().deserialize(&base.residue).map_err(|e|e.to_string())?;
        Ok(snapshot.session.parts.iter().enumerate().filter(|(_,p)|p.role.starts_with("acc")).map(|(i,_)|i).collect())
    }

    /// Replay direct head texture assignments without rebuilding unrelated meshes.
    /// Unsupported material programs retain the full source extraction path.
    pub(crate) fn patch_preview_head_texture(base:&mut crate::portable_resources::SplitSnapshot,
        category:i32, game:&Path, card:&crate::card::CardInfo,
        vanilla:&crate::list::ChaListCatalog, mods:&crate::list::ChaListCatalog,
        guids:&std::collections::HashMap<String,PathBuf>,
        mut resolve:impl FnMut(&crate::portable_resources::ResourceRef)->Result<Vec<u8>,String>)
        ->Result<Option<usize>,String>{
        Self::patch_preview_head_texture_cached(base,category,game,card,vanilla,mods,guids,&mut resolve,&mut std::collections::HashMap::new())
    }
    // Cache lifetime is exactly one card/category preparation. Source inputs
    // from different cards, revisions or game roots can never share a bake.
    pub(crate) fn patch_preview_head_texture_cached(base:&mut crate::portable_resources::SplitSnapshot,
        category:i32, game:&Path, card:&crate::card::CardInfo,
        vanilla:&crate::list::ChaListCatalog, mods:&crate::list::ChaListCatalog,
        guids:&std::collections::HashMap<String,PathBuf>,
        mut resolve:impl FnMut(&crate::portable_resources::ResourceRef)->Result<Vec<u8>,String>,
        cache:&mut std::collections::HashMap<Vec<u8>,(Option<crate::eye_gaze::EyeDraw>,crate::unity::ExtractedMesh)>)
        ->Result<Option<usize>,String>{
        use bincode::Options;
        let profile=std::env::var_os("OK_APPEARANCE_PROFILE").is_some();
        let profile_start=std::time::Instant::now();
        let mut snapshot:PreviewSnapshot=bincode::DefaultOptions::new().with_fixint_encoding()
            .with_limit(crate::portable::MAX_BYTES).reject_trailing_bytes().deserialize(&base.residue).map_err(|e|e.to_string())?;
        if profile{eprintln!("APPEARANCE_PROFILE category={category} phase=residue_decode ms={:.3} bytes={}",profile_start.elapsed().as_secs_f64()*1000.,base.residue.len());}
        let mut changes=Vec::new();
        for(index,part)in snapshot.session.parts.iter_mut().enumerate(){
            if part.role!="head"{continue;}
            let name=part.name.to_ascii_lowercase();
            if !crate::head_detail_source_spec(card,&name).is_some_and(|(cat,_,_,_)|cat==category||(cat==408&&matches!(category,409..=411))){continue;}
            let Some(reference)=base.references.iter().find(|r|r.part==Some(index)&&r.field=="material_definition")else{return Ok(None)};
            // The immutable resource ID owns the source definition; residue
            // parameters own its overrides. Check the per-preparation cache
            // before resolving/deserializing the same material in every outfit.
            let parameters=part.source_material.as_ref().map(|material|(
                material.colors.iter().collect::<std::collections::BTreeMap<_,_>>(),
                material.floats.iter().collect::<std::collections::BTreeMap<_,_>>()));
            let key=bincode::serialize(&(category,&part.name,part.shader_kind,part.eye_draw.is_some(),
                &reference.id,parameters)).map_err(|e|e.to_string())?;
            let cached=cache.get(&key);
            let mut mesh=if let Some((_,prepared))=cached {prepared.clone()}else{
                let mut material:crate::unity::MeshMaterial=bincode::deserialize(&resolve(reference)?).map_err(|e|e.to_string())?;
                if let Some(values)=&part.source_material{material.colors=values.colors.clone();material.floats=values.floats.clone();}
                let mesh=crate::unity::ExtractedMesh{name:part.name.clone(),mat:Some(material),..Default::default()};
                if crate::head_uses_item_draw(&mesh)||mesh.mat.as_ref().is_some_and(|m|m.shader.eq_ignore_ascii_case("xukmi/MainItemPlus")){return Ok(None)}
                mesh
            };
            // Native iris highlights are independent draw textures. They must
            // change along with the create-eye RT; rebaking MainTex alone is
            // invisible on the native eye shader. Keep all gaze/UV state.
            let source_start=std::time::Instant::now();
            let eye=if let Some((eye,_))=cached {eye.clone()}
                else {crate::appearance::timings::measure("eye.resolve",||crate::source_eye_draw(game,vanilla,mods,card,&mesh,guids))};
            if profile{eprintln!("APPEARANCE_PROFILE category={category} part={} phase=eye_source ms={:.3}",part.name,source_start.elapsed().as_secs_f64()*1000.);}
            if part.eye_draw.is_some()!=eye.is_some(){return Ok(None)}
            let cache_miss=cached.is_none();
            let prepared_eye=eye.clone();
            if let Some(eye)=eye{
                for (slot,png) in eye.textures.into_iter().enumerate(){
                    let field=format!("eye_texture_{slot}");
                    base.references.retain(|r|!(r.part==Some(index)&&r.field==field));
                    if let Some(png)=png{
                        let raw=bincode::serialize(&png).map_err(|e|e.to_string())?;
                        let id=crate::portable_resources::id("texture",&raw);
                        base.references.push(crate::portable_resources::ResourceRef{part:Some(index),field,kind:"texture".into(),id:id.clone()});
                        base.unique.insert(id,raw);
                    }
                }
            }
            let detail_start=std::time::Instant::now();
            if cache_miss{
                crate::appearance::timings::measure("detail.resolve",||crate::resolve_head_detail_texture(game,vanilla,mods,card,guids,0,&mut mesh,&[],&[]));
                // Cache only complete successful preparation, never a missing
                // source or a partial source-program transition.
                if mesh.texture_png.is_some(){cache.insert(key,(prepared_eye,mesh.clone()));}
            }
            if profile{eprintln!("APPEARANCE_PROFILE category={category} part={} phase=detail_source ms={:.3}",part.name,detail_start.elapsed().as_secs_f64()*1000.);}
            let Some(png)=mesh.texture_png else{return Err(format!("Selected head texture could not be resolved: {} category={category}",part.name))};
            if part.shader_kind==11&&!Self::head_main_alpha_compatible(part.source_material.as_ref(),&png){return Ok(None)}
            // Catalog assignments replace only MainTex; preserve normal maps,
            // source material, UVs, bones, FBS and all other texture references.
            part.runtime_textures.extend(mesh.runtime_textures);
        crate::material_editor::log_rt_site("session.appearance-extend",&part.name,"_DetailMask",part.runtime_textures.get("_DetailMask").copied());
            let raw=bincode::serialize(&png).map_err(|e|e.to_string())?;
            let id=crate::portable_resources::id("texture",&raw);
            changes.push((index,id,raw));
        }
        if changes.is_empty(){return Ok(None)}
        let count=changes.len();
        for(index,id,raw)in changes{
            base.references.retain(|r|!(r.part==Some(index)&&r.field=="png"));
            base.references.push(crate::portable_resources::ResourceRef{part:Some(index),field:"png".into(),kind:"texture".into(),id:id.clone()});
            // MainAlpha samples its native input table, not the convenience
            // preview PNG. Both references must move in the same transaction.
            if snapshot.session.parts[index].shader_kind==11{
                base.references.retain(|r|!(r.part==Some(index)&&r.field=="shader_textures:_MainTex"));
                base.references.push(crate::portable_resources::ResourceRef{part:Some(index),field:"shader_textures:_MainTex".into(),kind:"texture".into(),id:id.clone()});
            }
            base.unique.insert(id,raw);
        }
        // Only referenced resources belong to this immutable outfit revision.
        // Otherwise every texture ever selected stays in subsequent clones
        // and checkpoints, so editing cost and saved APNG size grow forever.
        let needed:std::collections::BTreeSet<_>=base.references.iter().map(|r|r.id.clone()).collect();
        base.unique.retain(|id,_|needed.contains(id));
        let serialize_start=std::time::Instant::now();
        base.residue=bincode::serialize(&snapshot).map_err(|e|e.to_string())?;
        if profile{eprintln!("APPEARANCE_PROFILE category={category} phase=residue_encode ms={:.3} total_ms={:.3}",serialize_start.elapsed().as_secs_f64()*1000.,profile_start.elapsed().as_secs_f64()*1000.);}
        Ok(Some(count))
    }

    /// Restore only global extraction state; no unrelated mesh/texture is read.
    pub(crate) fn preview_globals(base:&crate::portable_resources::SplitSnapshot,
        mut resolve:impl FnMut(&crate::portable_resources::ResourceRef)->Result<Vec<u8>,String>)
        ->Result<Self,String>{
        use bincode::Options;
        Self::audit_preview_residue(&base.residue)?;
        let mut snapshot:PreviewSnapshot=bincode::DefaultOptions::new().with_fixint_encoding()
            .with_limit(crate::portable::MAX_BYTES).reject_trailing_bytes().deserialize(&base.residue).map_err(|e|e.to_string())?;
        snapshot.session.parts.clear();
        let refs:Vec<_>=base.references.iter().filter(|r|r.part.is_none()).cloned().collect();
        let mut fields=std::collections::BTreeSet::new();
        for r in &refs{if !fields.insert(&r.field){return Err("duplicate global resource".into());}}
        Self::merge_preview_resources(&bincode::serialize(&snapshot).map_err(|e|e.to_string())?,&refs,|r|resolve(r))
    }

    /// Replace renderer records and their resource references while retaining
    /// the exact original global parameters, rig and all untouched parts.
    /// The caller identifies removals by validated card-property provenance.
    pub(crate) fn replace_preview_parts(base:&crate::portable_resources::SplitSnapshot,
        removed:&std::collections::BTreeSet<usize>,added:crate::portable_resources::SplitSnapshot)
        ->Result<crate::portable_resources::SplitSnapshot,String> {
        Self::prepare_preview_part_replacement(base,removed,added).map(|prepared|prepared.snapshot)
    }

    /// The same validated mapping is consumed by native state and UE renderer
    /// publication. Removed indices have no successor; retained parts keep their
    /// order and newly prepared parts occupy the final contiguous range.
    pub(crate) fn prepare_preview_part_replacement(base:&crate::portable_resources::SplitSnapshot,
        removed:&std::collections::BTreeSet<usize>,added:crate::portable_resources::SplitSnapshot)
        ->Result<PreviewPartReplacement,String> {
        use bincode::Options;
        let read=|bytes:&[u8]|bincode::DefaultOptions::new().with_fixint_encoding()
            .with_limit(crate::portable::MAX_BYTES).reject_trailing_bytes()
            .deserialize::<PreviewSnapshot>(bytes).map_err(|e|e.to_string());
        if base.schema!=1||added.schema!=1{return Err("unsupported part patch schema".into());}
        let mut original=read(&base.residue)?;
        let replacement=read(&added.residue)?;
        for(snapshot,count)in [(base,original.session.parts.len()),(&added,replacement.session.parts.len())] {
            let mut targets=std::collections::BTreeSet::new();
            for r in &snapshot.references {
                if r.part.is_some_and(|i|i>=count){return Err("part patch input resource index out of range".into());}
                if !targets.insert((r.part,r.field.clone())){return Err("duplicate part patch input resource".into());}
            }
            Self::audit_preview_residue(&snapshot.residue)?;
        }
        let count=original.session.parts.len();
        if removed.iter().any(|i|*i>=count){return Err("removed part index out of range".into());}
        let mut remap=vec![None;count];let mut retained=Vec::new();
        for (i,part) in std::mem::take(&mut original.session.parts).into_iter().enumerate(){
            if !removed.contains(&i){remap[i]=Some(retained.len());retained.push(part);}
        }
        let offset=retained.len();let new_count=replacement.session.parts.len();
        retained.extend(replacement.session.parts);original.session.parts=retained;
        let mut references=Vec::new();
        for reference in &base.references {
            let mut reference=reference.clone();
            if let Some(i)=reference.part {
                let mapped=remap.get(i).ok_or("base resource part index out of range")?;
                let Some(index)=mapped else{continue};reference.part=Some(*index);
            }
            references.push(reference);
        }
        for mut reference in added.references {
            // All globals remain from the base. A slot edit must never silently
            // replace its skeleton, shape, dynamics or lighting with the delta.
            let Some(i)=reference.part else{continue};
            if i>=new_count{return Err("added resource part index out of range".into());}
            reference.part=Some(offset+i);references.push(reference);
        }
        let needed:std::collections::BTreeSet<_>=references.iter().map(|r|r.id.clone()).collect();
        let mut unique=base.unique.iter().filter(|(id,_)|needed.contains(*id))
            .map(|(id,raw)|(id.clone(),raw.clone())).collect::<std::collections::BTreeMap<_,_>>();
        for(id,raw)in added.unique {
            if !needed.contains(&id){continue;}
            if unique.get(&id).is_some_and(|existing|existing!=&raw){return Err("conflicting part patch resources".into());}
            unique.insert(id,raw);
        }
        let mut targets=std::collections::BTreeSet::new();
        for r in &references {if !targets.insert((r.part,r.field.clone())){return Err("duplicate part patch resource".into());}}
        let residue=bincode::serialize(&original).map_err(|e|e.to_string())?;
        Self::audit_preview_residue(&residue)?;
        Ok(PreviewPartReplacement{
            snapshot:crate::portable_resources::SplitSnapshot{schema:1,residue,references,unique},
            retained_indices:remap,added_range:offset..offset+new_count,
        })
    }

    pub(crate) fn to_preview_bytes(&self) -> Result<Vec<u8>, String> {
        bincode::serialize(&self.preview_snapshot()).map_err(|e| e.to_string())
    }
    /// The bytes of to_preview_bytes, written to `out` as they are made.
    pub(crate) fn write_preview(&self, out: &mut impl std::io::Write) -> Result<(), String> {
        bincode::serialize_into(out, &self.preview_snapshot()).map_err(|e| e.to_string())
    }
    /// What to_preview_bytes serializes, owned (serialized elsewhere).
    pub(crate) fn preview_snapshot(&self) -> PreviewSnapshot {
        let mut blob = SessionBlob::from_session(self);
        blob.game_root = PathBuf::new();
        PreviewSnapshot { session: blob, collider_settings: self.collider_settings, hand_shapes: self.hand_shapes.clone() }
    }

    /// Unreal already owns the renderer's textures. Its animation evaluator
    /// needs the original rig, geometry, morphs and dynamics, not a second set
    /// of albedo/normal/mask images. Keep the full portable/APNG exporter above.
    pub(crate) fn to_animation_bytes(&self) -> Result<Vec<u8>, String> {
        let mut blob = SessionBlob::from_session(self);
        blob.game_root = PathBuf::new();
        blob.ramp_png = None;
        for p in &mut blob.parts {
            p.shader_textures.clear();
            p.png = None;
            p.alpha_mask = None;
            p.hair_gloss = None;
            p.detail_mask = None;
            p.line_mask = None;
            p.normal_map = None;
            p.normal_detail = None;
            p.normal_mask = None;
            p.overtex_png = None;
            p.overtex2_png = None;
            // Eye/item controller state remains intact: those components may
            // consult their authored images while updating animation state.
        }
        let snapshot = PreviewSnapshot { session: blob, collider_settings: self.collider_settings,
            hand_shapes: self.hand_shapes.clone() };
        let raw = bincode::serialize(&snapshot).map_err(|e| e.to_string())?;
        if raw.len() as u64 > crate::portable::MAX_BYTES { return Err("animation snapshot too large".into()); }
        let mut out = b"OKAN0001".to_vec();
        out.extend((raw.len() as u64).to_le_bytes());
        out.extend(crate::portable::crc(&raw).to_le_bytes());
        out.extend(lz4_flex::block::compress(&raw));
        Ok(out)
    }

    pub(crate) fn from_animation_bytes(bytes: &[u8]) -> Result<Self, String> {
        if !bytes.starts_with(b"OKAN0001") { return Self::from_preview_bytes(bytes); }
        if bytes.len() < 20 { return Err("truncated animation header".into()); }
        let size = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
        if size == 0 || size > crate::portable::MAX_BYTES { return Err("animation size limit".into()); }
        let raw = lz4_flex::block::decompress(&bytes[20..], size as usize).map_err(|e| e.to_string())?;
        if crate::portable::crc(&raw) != u32::from_le_bytes(bytes[16..20].try_into().unwrap()) {
            return Err("animation checksum mismatch".into());
        }
        Self::from_preview_bytes(&raw)
    }

    pub(crate) fn from_preview_bytes(bytes: &[u8]) -> Result<Self, String> {
        use bincode::Options;
        let snapshot: PreviewSnapshot = bincode::DefaultOptions::new().with_fixint_encoding()
            .with_limit(crate::portable::MAX_BYTES).reject_trailing_bytes()
            .deserialize(bytes).map_err(|e| e.to_string())?;
        if !snapshot.session.game_root.as_os_str().is_empty() {
            return Err("portable snapshot must not contain a game root".into());
        }
        let mut session = snapshot.session.into_session_with_settings(snapshot.collider_settings, snapshot.hand_shapes);
        session.anim_clip.clear();
        session.coordinate_count = 1;
        Ok(session)
    }

    pub fn to_cache_bytes(&self) -> Result<Vec<u8>, String> {
        let origins:Vec<_>=self.parts.iter().map(|p|p.source_property.clone()).collect();
        for property in origins.iter().flatten(){validate_part_origin(property)?;}
        let mut bytes=b"OKSC0003".to_vec();
        bytes.extend(bincode::serialize(&(SessionBlob::from_session(self),origins,self.accessory_context.as_deref())).map_err(|e|e.to_string())?);
        Ok(bytes)
    }

    pub fn from_cache_bytes(bytes: &[u8]) -> Result<Self, String> {
        use bincode::Options;
        let reader=bincode::DefaultOptions::new().with_fixint_encoding()
            .with_limit(crate::portable::MAX_BYTES).reject_trailing_bytes();
        let modern=bytes.strip_prefix(b"OKSC0003");
        if let Some(raw)=modern.or_else(||bytes.strip_prefix(b"OKSC0002")) {
            let (blob,origins,context):(SessionBlob,Vec<Option<String>>,Option<crate::accessory_extract::Context>)=
                if modern.is_some(){reader.deserialize(raw).map_err(|e|e.to_string())?}
                else{let (blob,origins)=reader.deserialize(raw).map_err(|e|e.to_string())?;(blob,origins,None)};
            if context.as_ref().is_some_and(|c|c.schema!=1){return Err("unsupported cached accessory context".into());}
            let mut session=blob.into_session();
            session.accessory_context=context.map(std::sync::Arc::new);
            if origins.len()!=session.parts.len(){return Err("part origin count mismatch".into());}
            for (part,property) in session.parts.iter_mut().zip(origins) {
                if let Some(value)=&property {validate_part_origin(value)?;}
                part.source_property=property;
            }
            Ok(session)
        }else{
            // Old session blobs keep their exact binary layout and remain readable.
            let blob:SessionBlob=reader.deserialize(bytes).map_err(|e|e.to_string())?;
            Ok(blob.into_session())
        }
    }

    pub fn ensure_skel_export(&mut self) -> &crate::skel_export::SkelExport {
        if self.skel_export.is_none() {
            self.skel_export = Some(crate::skel_export::build(self));
            if let (Some(rig), Some(export)) = (self.rig_of.clone(), self.skel_export.as_mut()) { crate::looks::on_rig(export, &rig); }

        }
        self.skel_export.as_ref().unwrap()
    }
}

fn is_mmdd_world_locked_cf_j(name: &str) -> bool {
    name.starts_with("cf_j_")
        && name != "cf_j_root"
        && !name.starts_with("cf_j_bust")
        && !name.starts_with("cf_j_bnip")
        && !name.starts_with("cf_j_siri")
        && !name.starts_with("cf_j_kokan")
        && !name.starts_with("cf_j_ana")
        && !name.starts_with("cf_j_dan")
        && !name.starts_with("cf_j_tama")
}

fn capture_mmdd_cf_j_rel_world_rots(
    sk: &Skeleton,
) -> (Option<i64>, crate::finalik::Quat, Vec<(i64, crate::finalik::Quat)>) {
    let root_id = crate::pose::animator_root_id(sk);
    let root_rot = root_id
        .map(|rid| crate::pose::world_rotation_of(rid, &sk.tfs))
        .unwrap_or(crate::finalik::IDENTITY);
    let inv_root = crate::finalik::qinv(root_rot);
    let allowed: Option<std::collections::HashSet<i64>> =
        root_id.map(|rid| crate::pose::subtree_ids_pub(rid, &sk.tfs).into_iter().collect());
    let depth_of = |mut id: i64| -> usize {
        let mut d = 0usize;
        while let Some(p) = sk.tfs.get(&id).and_then(|t| t.parent) {
            if p == 0 || p == id || !sk.tfs.contains_key(&p) {
                break;
            }
            id = p;
            d += 1;
            if d > 128 {
                break;
            }
        }
        d
    };
    let mut items: Vec<(usize, i64, crate::finalik::Quat)> = sk
        .tfs
        .iter()
        .filter(|(&id, tf)| {
            allowed.as_ref().map_or(true, |set| set.contains(&id))
                && Some(id) != root_id
                && is_mmdd_world_locked_cf_j(&tf.name)
        })
        .map(|(&id, _)| {
            let w = crate::pose::world_rotation_of(id, &sk.tfs);
            let rel = crate::finalik::qnorm(crate::finalik::qmul(inv_root, w));
            (depth_of(id), id, rel)
        })
        .collect();
    items.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let saved = items.into_iter().map(|(_, id, rel)| (id, rel)).collect();
    (root_id, root_rot, saved)
}

fn enforce_mmdd_cf_j_rel_world_rots(
    sk: &mut Skeleton,
    root_id: Option<i64>,
    fallback_root_rot: crate::finalik::Quat,
    saved: &[(i64, crate::finalik::Quat)],
) {
    let cur_root_rot = root_id
        .map(|rid| crate::pose::world_rotation_of(rid, &sk.tfs))
        .unwrap_or(fallback_root_rot);
    for &(id, rel_q) in saved {
        let target_w = crate::finalik::qmul(cur_root_rot, rel_q);
        let parent_w = sk
            .tfs
            .get(&id)
            .and_then(|t| t.parent)
            .filter(|&p| p != 0 && p != id && sk.tfs.contains_key(&p))
            .map(|p| crate::pose::world_rotation_of(p, &sk.tfs))
            .unwrap_or(crate::finalik::IDENTITY);
        if let Some(tf) = sk.tfs.get_mut(&id) {
            tf.rot = crate::finalik::qnorm(crate::finalik::qmul(crate::finalik::qinv(parent_w), target_w));
        }
    }
}

fn apply_mmdd_world_lock_post_deform(
    sk: &mut Skeleton,
    root_id: Option<i64>,
    root_rot: crate::finalik::Quat,
    saved: &[(i64, crate::finalik::Quat)],
    run_expr: bool,
    pre_abm_base: &HashMap<i64, ([f32; 3], [f32; 4], [f32; 3])>,
    abm: &[crate::abmx::AbmBone],
) {
    if saved.is_empty() {
        return;
    }
    enforce_mmdd_cf_j_rel_world_rots(sk, root_id, root_rot, saved);
    if run_expr {
        for (&id, &(bp, br, bs)) in pre_abm_base {
            if sk
                .tfs
                .get(&id)
                .is_some_and(|tf| crate::pose::is_leaf_corrective_expression_bone(&tf.name))
            {
                if let Some(tf) = sk.tfs.get_mut(&id) {
                    tf.pos = bp;
                    tf.rot = br;
                    tf.scale = bs;
                }
            }
        }
        crate::pose::apply_expression_bone_leaf_twists(sk);
        if abm
            .iter()
            .any(|b| crate::pose::is_leaf_corrective_expression_bone(&b.name))
        {
            let leaf_abm: Vec<crate::abmx::AbmBone> = abm
                .iter()
                .filter(|b| crate::pose::is_leaf_corrective_expression_bone(&b.name))
                .cloned()
                .collect();
            let leaf_base = crate::pose::capture_abm_baseline(sk, &leaf_abm);
            crate::pose::apply_abm(sk, &leaf_abm, 0, &leaf_base);
        }
    }
    sk.rebuild_worlds();
}

fn finish_deform_and_abm_on_body(
    sk: &mut Skeleton,
    run_expr: bool,
    pv_fk: bool,
    pv_config: &Option<crate::pv::Config>,
    pv_mask: u8,
    abm: &[crate::abmx::AbmBone],
    lock_mmdd_cf_j: bool,
    expression_mask: Option<u16>,
) {
    let locked = lock_mmdd_cf_j.then(|| capture_mmdd_cf_j_rel_world_rots(sk));
    if run_expr {
        if let Some(config) = pv_config {
            config.apply(sk, pv_mask, pv_fk);
        }
        if expression_mask.is_none() { crate::pose::apply_expression_bone(sk); }
    }
    // Studio's joint correction toggles (OICharInfo.expression), whatever the clip's mode.
    if let Some(mask) = expression_mask { crate::pose::apply_expression_bone_masked(sk, mask); }
    let base = crate::pose::capture_abm_baseline(sk, abm);
    crate::pose::apply_abm(sk, abm, 0, &base);
    if let Some((root_id, root_rot, saved)) = locked {
        apply_mmdd_world_lock_post_deform(sk, root_id, root_rot, &saved, run_expr, &base, abm);
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct PartBlob {
    runtime_textures: std::collections::BTreeMap<String, [i32; 5]>,
    source_material: Option<crate::unity::MeshMaterial>,
    shader_textures: std::collections::BTreeMap<String, Vec<u8>>,
    role: String,
    name: String,
    render_visible: bool,
    item_draw: Option<ItemDrawMaterial>,
    eye_draw: Option<crate::eye_gaze::EyeDraw>,
    rest_positions: Vec<[f32; 3]>,
    positions: Vec<[f32; 3]>,
    rest_normals: Vec<[f32; 3]>,
    rest_tangents: Vec<[f32; 4]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    uv2: Vec<[f32; 2]>,
    uv3: Vec<[f32; 2]>,
    uv4: Vec<[f32; 2]>,
    vertex_colors: Vec<[u8; 4]>,
    overtex_png: Option<Vec<u8>>,
    overcolor: [f32; 4],
    overtex2_png: Option<Vec<u8>>,
    overcolor2: [f32; 4],
    nip_size: f32,
    nip_specular: f32,
    nip_toggle: f32,
    tex1_mask: f32,
    texcoord2_st: [f32; 4],
    texcoord3_st: [f32; 4],
    shadow_color: [f32; 4],
    line_color: [f32; 4],
    source_outline_enabled: bool,
    shadow_extend: f32,
    shadow_extend_another: f32,
    main_tex_st: [f32; 4],
    alpha_mask_st: [f32; 4],
    normal_map_st: [f32; 4],
    normal_detail_st: [f32; 4],
    normal_mask_st: [f32; 4],
    detail_mask_st: [f32; 4],
    line_mask_st: [f32; 4],
    normal_detail_scale: f32,
    face_normal: f32,
    face_shadow: f32,
    line_tex_on: f32,
    skin_line_width: f32,
    hair_gloss_st: [f32; 4],
    spec_height: f32,
    specular_power: f32,
    specular_power_nail: f32,
    specular_color: [f32; 4],
    no_tex_specular: f32,
    metallic: f32,
    smoothness: f32,
    shader_kind: u8,
    indices: Vec<u32>,
    weights: Vec<[f32; 4]>,
    bone_idx: Vec<[u16; 4]>,
    bind_poses: Vec<crate::pose::Mat4>,
    png: Option<Vec<u8>>,
    alpha_mask: Option<Vec<u8>>,
    hair_gloss: Option<Vec<u8>>,
    detail_mask: Option<Vec<u8>>,
    line_mask: Option<Vec<u8>>,
    normal_map: Option<Vec<u8>>,
    normal_detail: Option<Vec<u8>>,
    normal_mask: Option<Vec<u8>>,
    blend: String,
    unlit: bool,
    parent_bone: Option<String>,
    rigid_follow_bone: Option<String>,
    runtime_accessory: Option<AccessoryRuntime>,
    mouth_patterns: Vec<(i32, i32)>,
    eye_patterns: Vec<(i32, i32)>,
    eyebrow_patterns: Vec<(i32, i32)>,
    face_baseline_weights: Vec<f32>,
    face_default_rates: [f32; 2],
    face_runtime_settings: [f32; 12],
    iris_runtime: Option<crate::eye_gaze::IrisRuntime>,
    skel_kind: u8,
    blend_names: Vec<String>,
    blend_deltas: Vec<Vec<(u32, [f32; 3])>>,
    morph_idx: Vec<Vec<u32>>,
    morph_dxyz: Vec<Vec<f32>>,
}

/// Preview bytes as a JSON tree (OK base library parity reports).
pub(crate) fn preview_json(bytes: &[u8]) -> Result<serde_json::Value, String> {
    use bincode::Options;
    let snapshot: PreviewSnapshot = bincode::DefaultOptions::new().with_fixint_encoding()
        .with_limit(crate::portable::MAX_BYTES).deserialize(bytes).map_err(|e| e.to_string())?;
    serde_json::to_value(&snapshot).map_err(|e| e.to_string())
}

#[derive(serde::Serialize, serde::Deserialize)]
pub(crate) struct PreviewSnapshot {
    session: SessionBlob,
    collider_settings: crate::dbone::game_colliders::Settings,
    hand_shapes: crate::shape::hand::HandShapes,
}

/// A session holding only these parts at their authored rest geometry
/// (OK model editor preview: no character, skeleton or card).
pub(crate) fn preview_session(parts: &[SessionPart], game_root: &Path) -> OkSession {
    let none = game_root;
    let vanilla = crate::list::load_characustom_dir_shared(&game_root.join("abdata/list/characustom"));
    let ramp_png = crate::configured_ramp_png(game_root, &vanilla);
    SessionBlob {
        pv_config: None, eye_look_config: None, game_root: game_root.to_owned(), ramp_png,
        shadow_depth: crate::configured_shadow_depth(none), line_width: crate::configured_line_width(none),
        line_depth: crate::configured_line_depth(none), kano_ver_shift: crate::configured_kano_ver_shift(none),
        body_rest: None, body_dynamics: Default::default(), body_colliders: Default::default(), clothes_dynamics: Default::default(),
        bust_softness: 0.5, bust_weight: 0.5, collider_overrides: Default::default(),
        head_rest: None, body_skel: None, head_skel: None, body_keys: HashMap::new(), head_keys: HashMap::new(), correct: Vec::new(),
        sex: 1, type_bone: 0, nip_stand_rate: 0.0, shape_body: Vec::new(), shape_face: Vec::new(), abm: Vec::new(),
        parts: parts.iter().map(PartBlob::from_part).collect(), coordinate_count: 1, anim_time: 0.0,
        body_shaped: None, head_shaped: None, head_full_rest: None, head_full_posed: None,
    }.into_session_with_settings(Default::default(), Default::default())
}

#[derive(serde::Serialize, serde::Deserialize)]
struct SessionBlob {
    pv_config:Option<crate::pv::Config>,
    eye_look_config:Option<crate::eye_look::Config>,
    game_root: PathBuf,
    ramp_png: Option<Vec<u8>>,
    shadow_depth: f32,
    line_width: f32,
    line_depth: f32,
    kano_ver_shift: f32,
    body_rest: Option<Skeleton>,
    body_dynamics: crate::dbone::ver02::BodyDynamicSet,
    body_colliders: crate::dbone::BodyColliderSet,
    clothes_dynamics: crate::dbone::DBoneSet,
    bust_softness: f32,
    bust_weight: f32,
    collider_overrides: crate::dbone::game_colliders::CardOverrides,
    head_rest: Option<Skeleton>,
    body_skel: Option<Skeleton>,
    head_skel: Option<Skeleton>,
    #[serde(serialize_with="crate::ordered::map")]
    body_keys: HashMap<String, Vec<crate::shape::Keyframe>>,
    #[serde(serialize_with="crate::ordered::map")]
    head_keys: HashMap<String, Vec<crate::shape::Keyframe>>,
    correct: Vec<crate::shape::CorrectInfo>,
    sex: i32,
    type_bone: i32,
    nip_stand_rate: f32,
    shape_body: Vec<f32>,
    shape_face: Vec<f32>,
    abm: Vec<crate::abmx::AbmBone>,
    parts: Vec<PartBlob>,
    coordinate_count: usize,
    anim_time: f32,
    body_shaped: Option<Skeleton>,
    head_shaped: Option<Skeleton>,
    head_full_rest: Option<Skeleton>,
    head_full_posed: Option<Skeleton>,
}

impl SessionBlob {
    fn from_session(s: &OkSession) -> Self {
        Self::from_session_selected(s,true)
    }

    fn from_session_selected(s: &OkSession, include_globals:bool) -> Self {
        // A blob keeps the sliders she is shaped with (its Pushup in them): it reopens without the card's Pushup record.
        let pushed=s.shaping_body(&s.shape_body).into_owned();
        macro_rules! global {($field:ident) => {if include_globals {s.$field.clone()} else {Default::default()}};}
        let mut body_shaped=global!(body_shaped);
        // Yure is transient Studio state, like anim_clip/particle history.
        // A cache reload must start from the original card shape again.
        if include_globals && s.yure_policy.is_some_and(|p|p.shapes!=[[true;9];2]) {
            if let Some(mut neutral)=s.body_rest.clone() {
                crate::shape::apply_body_shape_keys(&mut neutral,&s.body_keys,&pushed,&s.correct,s.sex,s.type_bone,s.nip_stand_rate);
                crate::pose::assigned_weights_remap(&mut neutral);body_shaped=Some(neutral);
            }
        }
        // A session that never ran apply_shape (e.g. the editor's appearance
        // rebuild) has no shaped baselines. Writing None makes every reader
        // reset its live skeleton to nothing; persist the card shape instead.
        let mut head_shaped=global!(head_shaped);
        if include_globals && (body_shaped.is_none()||head_shaped.is_none()) {
            let mut head_scale=[1.0f32;3];
            if let Some(mut body)=s.body_rest.clone() {
                if !s.shape_body.is_empty()&&!s.body_keys.is_empty() {
                    head_scale=crate::shape::apply_body_shape_keys(&mut body,&s.body_keys,&pushed,&s.correct,s.sex,s.type_bone,s.nip_stand_rate);
                }
                crate::pose::assigned_weights_remap(&mut body);
                if body_shaped.is_none(){body_shaped=Some(body);}
            }
            if head_shaped.is_none() {if let Some(mut head)=s.head_rest.clone() {
                if !s.shape_face.is_empty()&&!s.head_keys.is_empty() {
                    let head_correct=1.0/(1.0+s.correct.get(2).map(|c|c.scl[1]).unwrap_or(0.0));
                    crate::shape::apply_head_shape_keys(&mut head,&s.head_keys,&s.shape_face,head_scale,head_correct,s.type_bone);
                }
                crate::pose::assigned_weights_remap(&mut head);head_shaped=Some(head);
            }}
        }
        Self {
            pv_config:global!(pv_config),
            eye_look_config:global!(eye_look_config),
            game_root: global!(game_root),
            ramp_png: global!(ramp_png),
            shadow_depth: s.shadow_depth,
            line_width: s.line_width,
            line_depth: s.line_depth,
            kano_ver_shift: s.kano_ver_shift,
            body_rest: global!(body_rest),
            body_dynamics: global!(body_dynamics),
            body_colliders: global!(body_colliders),
            clothes_dynamics: global!(clothes_dynamics),
            bust_softness: s.bust_softness,
            bust_weight: s.bust_weight,
            collider_overrides: s.collider_overrides,
            head_rest: global!(head_rest),
            body_skel: global!(body_skel),
            head_skel: global!(head_skel),
            body_keys: global!(body_keys),
            head_keys: global!(head_keys),
            correct: global!(correct),
            sex: s.sex,
            type_bone: s.type_bone,
            nip_stand_rate: s.nip_stand_rate,
            shape_body: pushed.clone(),
            shape_face: s.shape_face.clone(),
            abm: global!(abm),
            parts: s.parts.iter().map(PartBlob::from_part).collect(),
            coordinate_count: s.coordinate_count,
            anim_time: s.anim_time,
            body_shaped,
            head_shaped,
            head_full_rest: global!(head_full_rest),
            head_full_posed: global!(head_full_posed),
        }
    }

    fn into_session(self) -> OkSession {
        let collider_settings = crate::dbone::game_colliders::Settings::load(&self.game_root);
        let hand_shapes = crate::shape::hand::HandShapes::load(&self.game_root);
        self.into_session_with_settings(collider_settings, hand_shapes)
    }

    fn into_session_with_settings(self, collider_settings: crate::dbone::game_colliders::Settings,
        hand_shapes: crate::shape::hand::HandShapes) -> OkSession {
        OkSession {
            accessory_context:None,
                        acc_parents: Vec::new(),
            editor_pregnancy:Default::default(),
            pv_config:self.pv_config,pv_mask:15,pv_fk:false,
            eye_look_config:self.eye_look_config,
            eye_look_runtime:None,
            pair_third:None,
            head_look:crate::head_look::HeadLook::default(),
            physx_secondary:false,
            external_animation:None,
            scene_gpu_parts:Vec::new(),
            physics:Default::default(),
            body_interaction:None,
            game_root: self.game_root,
            ramp_png: self.ramp_png,
            shadow_depth: self.shadow_depth,
            line_width: self.line_width,
            line_depth: self.line_depth,
            kano_ver_shift: self.kano_ver_shift,
            body_rest: self.body_rest,
            body_dynamics: self.body_dynamics,
            body_dynamic_runtime: None,
            yure_policy:None,dynamics_held:[false;4],
            body_colliders: self.body_colliders,
            clothes_dynamics: self.clothes_dynamics,
            clothes_dynamic_runtime: None,
            bust_softness: self.bust_softness,
            bust_weight: self.bust_weight,
            collider_settings,
            collider_overrides: self.collider_overrides,
            head_rest: self.head_rest,
            body_skel: self.body_skel,
            head_skel: self.head_skel,
            body_keys: self.body_keys,
            head_keys: self.head_keys,
            hand_shapes,
            user_fk: Vec::new(),
            user_fk_ids: BoneIdCache::default(),
            penis_size: Default::default(),
            skin_probe: Default::default(),
            user_bone_pos_scale: Vec::new(),
            user_bone_ps_ids: BoneIdCache::default(),
            hand_shape_ids: BoneIdCache::default(),
            studio_ik_solver: None,
            studio_ik: Vec::new(),
            studio_ik_rotations: Vec::new(),
            studio_ik_weights: Vec::new(),
            studio_ik_arm_pull_saved: None,
            expression_mask: None,
            correct: self.correct,
            sex: self.sex,
            type_bone: self.type_bone,
            nip_stand_rate: self.nip_stand_rate,
            pushup: None,
            shape_body: self.shape_body,
            shape_face: self.shape_face,
            abm: self.abm,
            style_card_abm: None,
            parts: { let mut parts: Vec<SessionPart> = self.parts.into_iter().map(PartBlob::into_part).collect(); crate::assign_draw_layers(&mut parts); parts },
            coordinate_count: self.coordinate_count,
            skel_export: None,
            anim_time: self.anim_time,
            paired_ik_runtime: None,
            anim_clip: std::env::var("OK_POSE").unwrap_or_else(|_| "Stand_D_00".to_string()),
            anim_parameters: HashMap::new(),
            anim_clock:Default::default(),anim_crossfade:None,anim_layer_crossfades:Default::default(),
            anim_scene_mode: 0,
            limb_scene_mode: 0,
            mmdd_world_lock: false,
            mmdd_face_bone_dirty: false,
            active_shoe_meta: None,
            shoe_meta_known: false,
            card_path: None,
            live_face: None,
            copies_body: false,
            body_cut: false,
            rig_of: None, layers: None,
            wardrobe_body_mask: None,
            wardrobe_quick_settle: false,
            hidden_parts: Vec::new(),
            cover_ready: None, live_body: None, live_hair: None,
            acc_cache: Default::default(),
            face_runtime: Default::default(),
            body_shaped: self.body_shaped,
            shape_reference_scratch: None,
            head_shaped: self.head_shaped,
            head_full_rest: self.head_full_rest,
            head_full_posed: self.head_full_posed,
        }
    }
}

impl PartBlob {
    fn from_part(p: &SessionPart) -> Self {
        let (blend_names, blend_deltas) = p
            .blend_shapes
            .iter()
            .map(|(n, d)| (n.to_string_lossy().into_owned(), d.clone()))
            .unzip();
        Self {
            role: p.role.clone(),
            runtime_textures: p.runtime_textures.clone(),
            source_material: p.source_material.clone(),
            shader_textures: p.shader_textures.clone(),
            name: p.name.clone(),
            render_visible: p.render_visible,
            item_draw: p.item_draw.clone(),
            eye_draw: p.eye_draw.clone(),
            rest_positions: p.rest_positions.clone(),
            positions: p.positions.clone(),
            rest_normals: p.rest_normals.clone(),
            rest_tangents: p.rest_tangents.clone(),
            normals: p.normals.clone(),
            uvs: p.uvs.clone(),
            uv2: p.uv2.clone(),
            uv3: p.uv3.clone(),
            uv4: p.uv4.clone(),
            vertex_colors: p.vertex_colors.clone(),
            overtex_png: p.overtex_png.clone(),
            overcolor: p.overcolor,
            overtex2_png: p.overtex2_png.clone(),
            overcolor2: p.overcolor2,
            nip_size: p.nip_size,
            nip_specular: p.nip_specular,
            nip_toggle: p.nip_toggle,
            tex1_mask: p.tex1_mask,
            texcoord2_st: p.texcoord2_st,
            texcoord3_st: p.texcoord3_st,
            shadow_color: p.shadow_color,
            line_color: p.line_color,
            source_outline_enabled: p.source_outline_enabled,
            shadow_extend: p.shadow_extend,
            shadow_extend_another: p.shadow_extend_another,
            main_tex_st: p.main_tex_st,
            alpha_mask_st: p.alpha_mask_st,
            normal_map_st: p.normal_map_st,
            normal_detail_st: p.normal_detail_st,
            normal_mask_st: p.normal_mask_st,
            detail_mask_st: p.detail_mask_st,
            line_mask_st: p.line_mask_st,
            normal_detail_scale: p.normal_detail_scale,
            face_normal: p.face_normal,
            face_shadow: p.face_shadow,
            line_tex_on: p.line_tex_on,
            skin_line_width: p.skin_line_width,
            hair_gloss_st: p.hair_gloss_st,
            spec_height: p.spec_height,
            specular_power: p.specular_power,
            specular_power_nail: p.specular_power_nail,
            specular_color: p.specular_color,
            no_tex_specular: p.no_tex_specular,
            metallic: p.metallic,
            smoothness: p.smoothness,
            shader_kind: p.shader_kind,
            indices: p.indices.clone(),
            weights: p.weights.clone(),
            bone_idx: p.bone_idx.clone(),
            bind_poses: p.bind_poses.clone(),
            png: p.png.clone(),
            alpha_mask: p.alpha_mask.clone(),
            hair_gloss: p.hair_gloss.clone(),
            detail_mask: p.detail_mask.clone(),
            line_mask: p.line_mask.clone(),
            normal_map: p.normal_map.clone(),
            normal_detail: p.normal_detail.clone(),
            normal_mask: p.normal_mask.clone(),
            blend: p.blend.clone(),
            unlit: p.unlit,
            parent_bone: p.parent_bone.clone(),
            rigid_follow_bone: p.rigid_follow_bone.clone(),
            runtime_accessory: p.runtime_accessory.clone(),
            mouth_patterns: p.mouth_patterns.clone(),
            eye_patterns: p.eye_patterns.clone(),
            eyebrow_patterns: p.eyebrow_patterns.clone(),
            face_baseline_weights: p.face_baseline_weights.clone(),
            face_default_rates: p.face_default_rates,
            face_runtime_settings: p.face_runtime_settings,
            iris_runtime: p.iris_runtime.clone(),
            skel_kind: p.skel_kind,
            blend_names,
            blend_deltas,
            morph_idx: p.morph_idx.clone(),
            morph_dxyz: p.morph_dxyz.clone(),
        }
    }

    fn into_part(self) -> SessionPart {
        let blend_shapes = self
            .blend_names
            .iter()
            .zip(self.blend_deltas.iter())
            .map(|(n, d)| (std::ffi::CString::new(n.as_str()).unwrap_or_default(), d.clone()))
            .collect();
        SessionPart {
            source_property: None,
            draw_layer: 0,
            source_renderer_names: Vec::new(),
            runtime_textures: self.runtime_textures,
            source_material: self.source_material,
            shader_textures: self.shader_textures,
            role_c: std::ffi::CString::new(self.role.as_str()).unwrap_or_default(),
            name_c: std::ffi::CString::new(self.name.as_str()).unwrap_or_default(),
            blend_c: std::ffi::CString::new(self.blend.as_str()).unwrap_or_default(),
            parent_c: std::ffi::CString::new(self.parent_bone.as_deref().unwrap_or(""))
                .unwrap_or_default(),
            rigid_follow_c: std::ffi::CString::new(self.rigid_follow_bone.as_deref().unwrap_or(""))
                .unwrap_or_default(),
            role: self.role,
            name: self.name,
            render_visible: self.render_visible, draws_body: false, dye: None,
            item_draw: self.item_draw,
            eye_draw: self.eye_draw,
            rest_positions: self.rest_positions,
            positions: self.positions,
            rest_normals: self.rest_normals,
            rest_tangents: self.rest_tangents,
            normals: self.normals,
            uvs: self.uvs,
            uv2: self.uv2,
            uv3: self.uv3,
            uv4: self.uv4,
            vertex_colors: self.vertex_colors,
            overtex_png: self.overtex_png,
            overcolor: self.overcolor,
            overtex2_png: self.overtex2_png,
            overcolor2: self.overcolor2,
            nip_size: self.nip_size,
            nip_specular: self.nip_specular,
            nip_toggle: self.nip_toggle,
            tex1_mask: self.tex1_mask,
            texcoord2_st: self.texcoord2_st,
            texcoord3_st: self.texcoord3_st,
            shadow_color: self.shadow_color,
            line_color: self.line_color,
            source_outline_enabled: self.source_outline_enabled,
            shadow_extend: self.shadow_extend,
            shadow_extend_another: self.shadow_extend_another,
            main_tex_st: self.main_tex_st,
            alpha_mask_st: self.alpha_mask_st,
            normal_map_st: self.normal_map_st,
            normal_detail_st: self.normal_detail_st,
            normal_mask_st: self.normal_mask_st,
            detail_mask_st: self.detail_mask_st,
            line_mask_st: self.line_mask_st,
            normal_detail_scale: self.normal_detail_scale,
            face_normal: self.face_normal,
            face_shadow: self.face_shadow,
            line_tex_on: self.line_tex_on,
            skin_line_width: self.skin_line_width,
            hair_gloss_st: self.hair_gloss_st,
            spec_height: self.spec_height,
            specular_power: self.specular_power,
            specular_power_nail: self.specular_power_nail,
            specular_color: self.specular_color,
            no_tex_specular: self.no_tex_specular,
            metallic: self.metallic,
            smoothness: self.smoothness,
            shader_kind: self.shader_kind,
            indices: self.indices,
            weights: self.weights,
            bone_idx: self.bone_idx,
            bind_poses: self.bind_poses,
            png: self.png,
            alpha_mask: self.alpha_mask,
            hair_gloss: self.hair_gloss,
            detail_mask: self.detail_mask,
            line_mask: self.line_mask,
            normal_map: self.normal_map,
            normal_detail: self.normal_detail,
            normal_mask: self.normal_mask,
            blend: self.blend,
            unlit: self.unlit,
            parent_bone: self.parent_bone,
            rigid_follow_bone: self.rigid_follow_bone,
            rigid_follow_orig: None,
            runtime_accessory: self.runtime_accessory,
            mouth_patterns: self.mouth_patterns,
            eye_patterns: self.eye_patterns,
            eyebrow_patterns: self.eyebrow_patterns,
            face_baseline_weights: self.face_baseline_weights,
            face_default_rates: self.face_default_rates,
            face_runtime_settings: self.face_runtime_settings,
            iris_runtime: self.iris_runtime,
            skel_kind: self.skel_kind,
            blend_shapes,
            morph_idx: self.morph_idx,
            morph_dxyz: self.morph_dxyz,
        }
    }
}

pub fn open(game: &Path, card: Option<&Path>, outfit: i32) -> Result<OkSession, String> {
    let mut sess = open_unconfigured(game, card, outfit)?;
    crate::looks::step("unmounted");
    if let Some(bytes) = card.and_then(|c| crate::card::card_file_bytes(c).ok()) {
        sess.physics = crate::okphysics::CardPhysics::read_card(&bytes);
        // 挂到另一个饰品的骨（`okAp`）：只收**这一套**的条目 —— 槽按套各自一份。
        // 坏掉的 chunk **不当成空的**：开卡就报错（那是「失败要回『没有』」的同族 ——
        // 静默吞掉会让饰品挂在降级值上，而使用者以为自己设的那个挂点生效了）。
        // `OK_NO_OKAP=1`：**明确地扮演一个不懂 `okAp` 的读取端**（`OK_NOCACHE` 那一族的开关）。
        // 通则七的另一半（「原作读到会怎么办」）要靠它验，而不是靠「手边刚好有一支旧 exe」——
        // 2026-12-11 那行读数是两个 target dir 的巧合拿到的：**结果有效，取得方式不可重复**。
        let ignore_okap = std::env::var("OK_NO_OKAP").is_ok_and(|v| v != "0");
        if let Some(raw) = crate::oklib::png_chunk(&bytes, crate::acc_parent_ext::CHUNK)
            .filter(|_| !ignore_okap) {
            let rows = crate::acc_parent_ext::decode(raw)?;
            let want = outfit.max(0) as usize;
            sess.acc_parents = rows.into_iter().filter(|e| e.outfit == want).collect();
            // **(i)：换掉跟随源，不是换掉机制。**
            // `RigidFollowBone` 那个跟随机制**本身已经是每帧的**（它每帧跟随一个变换），
            // 先前「结构上做不到」讲的是**一次性烘焙 ＋ 跟随一根身体骨**这个组合。
            // ⇒ 缺的是**解析器**：`ok_bone_world_matrix` 只查身体＋头。
            // 这里把刚性子饰品的跟随源改成那根**饰品**骨，解析那一半在 `ffi.rs`。
            //
            // **边界写在脸上**：这一刀**只覆盖 CPU 那条路**（`skel_kind == 0`，
            // 走 `Session.BoneWorldMatrix`）。**骨架／GPU 那条仍然指不到私有 rig**
            // （它走 `BodySkel->GetBoneIndex`，只有身体那一份）。
            // **2026-12-11 修**：原本这里用 `parts_of_accessory_slot` 去挑，
            // **而那个查找自己先 `runtime_accessory.is_some()`**，外层再 `.is_none()`
            // ⇒ **两个条件互斥 ⇒ 恒为空集 ⇒ (i) 从 `00ee69314` 起一次都没跑过**。
            // 现在走 `rigid_retarget_plan`（纯函式，门断言它的大小 ≥ 1）。
            let slots_runtime: Vec<(Option<usize>, bool)> = sess.parts.iter()
                .map(|p| (p.source_property.as_deref()
                    .and_then(crate::accessory_slot_from_property),
                    p.runtime_accessory.is_some()))
                .collect();
            let retarget = crate::acc_parent_ext::rigid_retarget_plan(
                &sess.acc_parents, &slots_runtime);
            // **而那个空集要自己吵**（今天的教训：门验源码文字时，空集静静通过）。
            if retarget.is_empty() && !sess.acc_parents.is_empty()
                && slots_runtime.iter().any(|(slot, rt)| !*rt && slot.is_some()) {
                crate::ffi::ffi_log(1, "okAp WARN: 有 okAp 列与刚性饰品，而 retarget 是空的");
                eprintln!("okAp WARN: retarget empty with rigid accessories present");
            }
            for (i, bone) in retarget {
                let Some(part) = sess.parts.get_mut(i) else { continue };
                // **先存旧名**（2026-12-11）：「搬过去」要拿它算子相对旧父的 offset。
                if part.rigid_follow_orig.is_none() {
                    part.rigid_follow_orig = part.rigid_follow_bone.clone();
                }
                part.rigid_follow_bone = Some(bone.clone());
                part.rigid_follow_c = std::ffi::CString::new(bone).unwrap_or_default();
            }
        // **活性锚**：这一行印在一个**我知道一定发生**的条件上（开卡读到了 `okAp`）。
        // 没有它，下面那条每帧 trace 的沉默有**两个**原因（那段没跑／trace 没接上），
        // 而「没有警报」的两个原因正是 2026-12-11 咬了我一次的那件事。
        if std::env::var("OK_OKAP_TRACE").is_ok() {
            crate::ffi::ffi_log(0, &format!("okAp trace OPEN outfit={want} rows={} (活性锚：这一行一定会有)",
                sess.acc_parents.len()));
        }
        }
        // An OK character card (okCh) replaces the base character's renderers with its authored parts.
        crate::okchara::apply(&mut sess, &bytes)?;
        // (HairDeck hair the card keeps, okHk, goes on where the display puts the reader's own: ok_session_apply_card_hairdeck;
        // not here, where every strict open of a seal or digest would make it again)
    }
    Ok(sess)
}

fn open_unconfigured(game: &Path, card: Option<&Path>, outfit: i32) -> Result<OkSession, String> {
    // A game root that is an OK base library needs no installation. The
    // session it builds is a portable one: no game root afterwards, so every
    // later feature (animation, pairing) treats it like an okPv card.
    let library = crate::oklib::hold_library(game)?;
    if library.is_some() {
        crate::gamefs::reset_fallback_used();
        // Recording a card pack must visit source models/queries, including an explicitly
        // selected nonzero outfit. A cached final session cannot record those dependencies.
        let t_key = std::time::Instant::now();
        // (the key hashes the whole card: only worked out when something is looked up by it)
        let keyed = !crate::looks::only() && (crate::oklib::session_cache_enabled() || crate::cardbake::enabled() || crate::memosnap::replay_kinds() != 0);
        let key = if crate::oklib::recording_card_pack() || !keyed { None }
            else { card.and_then(|c| crate::oklib::session_cache_key(game, c, outfit)) };
        if std::env::var_os("OK_PROFILE").is_some() { crate::profile::line(format!("ok-extract: PROFILE open cache key {:>8.1}ms", t_key.elapsed().as_secs_f64() * 1e3)); }
        crate::oklib::LAST_FROM_CACHE.store(false, std::sync::atomic::Ordering::Relaxed);
        // A card that carries this open baked in (okBk, OK_CARD_BAKED=1) needs neither its pack nor the cache.
        if crate::cardbake::enabled() {
            if let (Some(c), Some(k)) = (card, key.as_ref()) {
                let t = std::time::Instant::now();
                if let Some(sess) = crate::cardbake::load(c, k).and_then(|b| OkSession::from_preview_bytes(&b).ok()) {
                    crate::oklib::LAST_FROM_CACHE.store(true, std::sync::atomic::Ordering::Relaxed);
                    if std::env::var_os("OK_PROFILE").is_some() { crate::profile::line(format!("ok-extract: PROFILE baked open {:>8.1}ms", t.elapsed().as_secs_f64() * 1e3)); }
                    return Ok(sess);
                }
            }
        }
        // An OK card carrying its own resources: mounted over the library while it opens.
        crate::looks::step("library");
        let t = std::time::Instant::now();
        let _pack = match card { Some(c) => crate::oklib::mount_card_pack(c)?, None => None };
        if std::env::var_os("OK_PROFILE").is_some() { crate::profile::line(format!("ok-extract: PROFILE mount card pack {:>8.1}ms", t.elapsed().as_secs_f64() * 1e3)); }
        crate::looks::step("mounted");
        // A background warm process (ok-card-warm) already building this entry finishes it sooner than a new build.
        for attempt in 0..2 {
            if let Some(bytes) = key.as_ref().and_then(|k| crate::oklib::session_cache_load(k)) {
                if let Ok(sess) = OkSession::from_preview_bytes(&bytes) {
                    crate::oklib::LAST_FROM_CACHE.store(true, std::sync::atomic::Ordering::Relaxed);
                    return Ok(sess);
                }
            }
            if attempt == 1 || !key.as_ref().is_some_and(|k| crate::oklib::wait_for_warming(k)) { break; }
        }
        // Claimed while building, so a warm process does not build the same entry meanwhile.
        let claim = key.as_ref().and_then(|k| crate::oklib::claim_warming(k));
        // Memo results recorded into the card (okMm, OK_CARD_MEMO=kinds) stand in for that work during this build.
        let kinds = crate::memosnap::replay_kinds();
        let _memo = if kinds == 0 { None } else {
            card.zip(key.as_ref()).and_then(|(c, k)| crate::cardbake::load_kind(c, crate::cardbake::MEMO_CHUNK, k))
                .and_then(|b| crate::memosnap::seed(&b, kinds))
        };
        let made = crate::extract_session(game, card, outfit, None);
        // An OK card's strict open (okstrict.rs) that needed what neither the card nor the shared resources hold used
        // to **fail the whole open**. It no longer does: the user's rule is that opening a card always draws her and a
        // mod part nothing can answer for is simply missing (AGENTS.md). One unrecorded question used to take the
        // whole character away -- on 2026-12-17 a conversion bug did exactly that to every freshly converted card, and
        // to three of the cards shipped in CrowdAPNG. The gaps are said in both logs and kept for the tools that must
        // still treat them as failures (`--oklib verify`, `hair-check`), because a gap is a conversion bug; what it is
        // not is a reason to show the user nothing.
        if let (Some(strict), Some(c)) = (_pack.as_ref().and_then(crate::oklib::PackMount::strict), card) {
            let mut gaps = strict.gaps();
            // The parts the card was converted without (okAb: their zipmods were not on the converting machine) are
            // not gaps: the open reads nothing there, as the conversion did, and the character shows without them.
            if !gaps.is_empty() {
                let absent = crate::card::card_file_bytes(c).map(|b| crate::oklib::absent_parts(&b)).unwrap_or_default();
                gaps.retain(|g| !absent.contains(g));
            }
            if !gaps.is_empty() { crate::okstrict::report_open_gaps(c, &gaps); }
        }
        let mut sess = made?;
        sess.game_root = std::path::PathBuf::new();
        // Dyed hair, before the open cache stores the session.
        if let Some(bytes) = card.and_then(|c| crate::card::card_file_bytes(c).ok()) { crate::hair_dye::apply(&mut sess, &bytes); }
        log_shader_inputs(&sess);
        // The key covers the library, the card (and its pack) and the zipmods the fallback can serve.
        // An open that read installed zipmods is only valid while they are unchanged (checked on load).
        let fallback = if crate::gamefs::fallback_used() { crate::gamefs::fallback_identity() } else { String::new() };
        let t = std::time::Instant::now();
        // (OK_NOCACHE: nothing is written, so the session is not serialized for it either)
        if let Some(k) = key.filter(|_| crate::oklib::session_cache_enabled()) {
            if crate::oklib::defer_cache_store() && crate::oklib::session_cache_location().is_some() {
                // The entry is written on its own thread (the claim held until then); what it records about this open
                // is read here, where the card pack is mounted.
                let (inputs, preview) = (crate::oklib::session_cache_inputs(&fallback), sess.preview_snapshot());
                std::thread::spawn(move || { let _claim = claim; if let Ok(bytes) = bincode::serialize(&preview) { crate::oklib::session_cache_store_prepared(&k, &bytes, &inputs); } });
            } else { drop(claim); if let Ok(bytes) = sess.to_preview_bytes() { crate::oklib::session_cache_store(&k, &bytes, &fallback); } }
        }
        if std::env::var_os("OK_PROFILE").is_some() { crate::profile::line(format!("ok-extract: PROFILE open cache store {:>8.1}ms", t.elapsed().as_secs_f64() * 1e3)); }
        sess.apply_acc_parents_at_rest();  // ①：静止态也要对
        return Ok(sess);
    }
    // An original card on the installation is built every time: its SQL session cache never answered an open (the
    // key moved with every signature it covers) and storing an entry doubled the session in memory (a 257 MB
    // buffer for one card) and wrote tens of MB into the installation's .ok_cache.sqlite per open.
    let mut sess = crate::extract_session(game, card, outfit, None)?;
    sess.apply_acc_parents_at_rest();  // ①：原作卡这条路也走同一步
    log_shader_inputs(&sess);
    Ok(sess)
}

fn log_shader_inputs(sess: &OkSession) {
    if std::env::var_os("OK_SHADER_DIAG").is_none() { return; }
    let dump_dir = std::env::var_os("OK_SHADER_DIAG_DUMP").map(PathBuf::from);
    if let Some(dir) = dump_dir.as_ref() {
        let _ = std::fs::create_dir_all(dir);
        if let Some(png) = sess.ramp_png.as_ref() { let _ = std::fs::write(dir.join("toon_ramp.png"), png); }
    }
    for p in &sess.parts {
        eprintln!("ok-extract: SHADER_INPUT role={} name={} family={} albedo={} alpha={} detail={} line={} normal={} normal_detail={}",
            p.role, p.name, p.shader_kind,
            p.png.as_ref().map_or(0, Vec::len),
            p.alpha_mask.as_ref().map_or(0, Vec::len),
            p.detail_mask.as_ref().map_or(0, Vec::len),
            p.line_mask.as_ref().map_or(0, Vec::len),
            p.normal_map.as_ref().map_or(0, Vec::len),
            p.normal_detail.as_ref().map_or(0, Vec::len));
        if let Some(dir) = dump_dir.as_ref() {
            let stem: String = p.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
            for (suffix, png) in [("albedo", &p.png), ("alpha", &p.alpha_mask), ("detail", &p.detail_mask), ("line", &p.line_mask), ("normal", &p.normal_map), ("normal_detail", &p.normal_detail)] {
                if let Some(png) = png { let _ = std::fs::write(dir.join(format!("{stem}_{suffix}.png")), png); }
            }
        }
    }
}

/// Whether `ok` holds for every texel a triangle of `uvs`/`indices` can sample: texel centres inside a triangle,
/// texels its edges and corners touch, and their eight neighbours (bilinear footprint). Unity UV, so row
/// `(1-v)*h` of a PNG. A UV outside [0,1] (tiling, wrap), a bad index or no triangle: every texel, as before.
/// A `Shader Forge/main_alpha` part's `[opaque, mixed]` verdict (None: no main texture, or not that shader).
///
/// Proven alpha=1 permits the native SrcAlpha pass to use UE's depth-writing opaque path without changing blending.
/// A pure function of the two textures and the two switches: kept by content (png_transform_cache). Only the texels
/// this mesh's UVs sample count: an atlas shared with other parts may be transparent elsewhere (2026-12-02, C056).
/// mixed = not wholly opaque, yet some sampled texel is (main alpha 255, and the switched-on mask channels somewhere
/// 255): only those parts get the depth pass (_OKNativeAlphaDepth, OKForgeAlphaWantsDepthPass); a wholly see-through
/// part stays translucent only. `push::PushBatch::emit` asks it for a batch's parts on the pool first, so the
/// sequential output finds every answer kept (2026-12-22: 8 such parts were 6.9 s of Loreley's open, one after another).
pub(crate) fn native_alpha_verdict(mesh:&crate::unity::ExtractedMesh)->Option<Vec<u8>> {
    let [use_a,use_b]=native_alpha_masks(mesh)?;
    let main_png=mesh.texture_png.as_ref()?;
    let mut parameters=vec![use_a as u8,use_b as u8,mesh.alpha_mask_png.is_some() as u8];
    parameters.extend_from_slice(&(mesh.alpha_mask_png.as_ref().map_or(0,|p|p.len()) as u64).to_le_bytes());
    parameters.extend_from_slice(mesh.alpha_mask_png.as_deref().unwrap_or_default());
    parameters.extend_from_slice(&(mesh.indices.len() as u64).to_le_bytes());
    parameters.extend(mesh.indices.iter().flat_map(|i|i.to_le_bytes()));
    parameters.extend(mesh.uvs.iter().flat_map(|uv|uv.iter().flat_map(|c|c.to_le_bytes())));
    crate::png_transform_cache::transform("native_alpha_opaque_v3",main_png,&parameters,||{
        let _spot=crate::profile::spot("emit_part: native alpha verdict");
        let main=crate::teximg::load_from_memory(main_png).ok().map(|p|p.to_rgba8());
        native_alpha_answer(mesh,main.as_ref()).map(|v|v.map(u8::from).to_vec())
    })
}
fn native_alpha_masks(mesh:&crate::unity::ExtractedMesh)->Option<[bool;2]> {
    let mat=mesh.mat.as_ref().filter(|m|m.shader.eq_ignore_ascii_case("Shader Forge/main_alpha"))?;
    Some(["_alpha_a","_alpha_b"].map(|n|mat.float(n).unwrap_or(1.)!=0.))
}
/// `native_alpha_verdict` of a main texture that is pixels already (a live edit's): nothing kept.
pub(crate) fn native_alpha_answer(mesh:&crate::unity::ExtractedMesh,main:Option<&image::RgbaImage>)->Option<[bool;2]> {
        let [use_a,use_b]=native_alpha_masks(mesh)?;
        let mask=mesh.alpha_mask_png.as_ref().and_then(|p|crate::teximg::load_from_memory(p).ok()).map(|p|p.to_rgba8());
        let mask_ok=|v:&image::Rgba<u8>|(!use_a || v[0]==255) && (!use_b || v[1]==255);
        // One coverage per texture size, shared by the (up to) four questions below (`native_alpha_coverage`); main
        // and mask are usually the same size.
        let covers:std::cell::RefCell<Vec<((u32,u32),std::rc::Rc<Option<Vec<(u32,u32,u32)>>>)>>=Default::default();
        let cover=|w:u32,h:u32|->std::rc::Rc<Option<Vec<(u32,u32,u32)>>>{
            if let Some((_,c))=covers.borrow().iter().find(|(k,_)|*k==(w,h)) { return c.clone(); }
            let t=std::time::Instant::now();
            let c=std::rc::Rc::new(native_alpha_coverage(w,h,&mesh.uvs,&mesh.indices));
            if crate::profile_enabled() { crate::profile::line(format!("ok-extract: PROFILE alpha coverage {} {w}x{h} tris={} runs={:?} {:.1}ms",
                mesh.name,mesh.indices.len()/3,c.as_ref().as_ref().map(Vec::len),t.elapsed().as_secs_f64()*1e3)); }
            covers.borrow_mut().push(((w,h),c.clone()));
            c
        };
        let all=|w:u32,h:u32,ok:&dyn Fn(u32,u32)->bool|if std::env::var_os("OK_ALPHA_VERDICT_OLD").is_some() {
            native_alpha_sampled_all_old(w,h,&mesh.uvs,&mesh.indices,ok)
        } else { native_alpha_all_in(w,h,&cover(w,h),ok) };
        let opaque=(mesh.alpha_mask_png.is_none() || mask.is_some()) &&
            main.as_ref().is_some_and(|p|all(p.width(),p.height(),&|x,y|p.get_pixel(x,y)[3]==255)) &&
            mask.as_ref().is_none_or(|p|all(p.width(),p.height(),&|x,y|mask_ok(p.get_pixel(x,y))));
        // Some sampled texel passes: the check stopping at the first that does (`ok` false ends it).
        let some=|w:u32,h:u32,pass:&dyn Fn(u32,u32)->bool|!all(w,h,&|x,y|!pass(x,y));
        let mixed=!opaque && main.as_ref().is_some_and(|p|some(p.width(),p.height(),&|x,y|p.get_pixel(x,y)[3]==255)) &&
            mask.as_ref().is_none_or(|p|some(p.width(),p.height(),&|x,y|mask_ok(p.get_pixel(x,y))));
        Some([opaque,mixed])
}

/// **The texels `native_alpha_sampled_all` looks at, computed once** (2026-12-22): the verdict asks up to four
/// questions of one part (main texture and mask, "all opaque" and "some opaque"), and each used to rasterise every
/// triangle again -- 6.9 s of Loreley's 7.0 s of part output went there. `None` means the whole texture (a UV outside
/// 0..1, or no triangle), as in the function below. The texels are runs of a row, `(y, first x, end x)`, each texel in
/// one run: the questions are "all" and "any", so their order does not matter, and listing 4 M texels one by one with
/// nine neighbour checks each was half a second of 洛天依公式服's open.
pub(crate) fn native_alpha_coverage(w:u32,h:u32,uvs:&[[f32;2]],indices:&[u32])->Option<Vec<(u32,u32,u32)>> {
    if w==0 || h==0 { return Some(Vec::new()); }
    let in_range=|uv:&[f32;2]|uv.iter().all(|c|c.is_finite() && (-1e-4..=1.0+1e-4).contains(c));
    let mut tris=Vec::with_capacity(indices.len()/3);
    for t in indices.chunks_exact(3) {
        let Some(c)=t.iter().map(|&i|uvs.get(i as usize).copied()).collect::<Option<Vec<_>>>() else { return None; };
        if !c.iter().all(in_range) { return None; }
        tris.push(c.iter().map(|uv|[uv[0]*w as f32,(1.0-uv[1])*h as f32]).collect::<Vec<_>>());
    }
    if tris.is_empty() { return None; }
    let (wi,hi)=(w as i64,h as i64);
    let mut hit=vec![false;(w*h) as usize];
    let texelwise=std::env::var_os("OK_ALPHA_COVERAGE_TEXELS").is_some();
    for p in &tris {
        for k in 0..3 {
            let (a,b)=(p[k],p[(k+1)%3]);
            let steps=((b[0]-a[0]).abs().max((b[1]-a[1]).abs())*2.0).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let f=s as f32/steps as f32;
                let (x,y)=(a[0]+(b[0]-a[0])*f,a[1]+(b[1]-a[1])*f);
                let (x,y)=((x.floor() as i64).clamp(0,wi-1),(y.floor() as i64).clamp(0,hi-1));
                hit[(y*wi+x) as usize]=true;
            }
        }
        // A run is a slice fill: the overlapping triangles of a part like Loreley's veil cover most of the texture
        // many times over, and marking texel by texel was most of what was left of its 2.4 s.
        triangle_interior(p,w,h,texelwise,&mut |y,a,b|hit[(y*wi+a) as usize..(y*wi+b) as usize].fill(true));
    }
    // A texel is sampled when it or one of its eight neighbours is hit: the three rows together, then one either side.
    let (n,mut out,mut row)=(w as usize,Vec::new(),vec![false;w as usize]);
    for y in 0..h as usize {
        row.copy_from_slice(&hit[y*n..(y+1)*n]);
        for other in [y.checked_sub(1),(y+1<h as usize).then_some(y+1)].into_iter().flatten() {
            for (r,o) in row.iter_mut().zip(&hit[other*n..(other+1)*n]) { *r|=*o; }
        }
        let mut x=0;
        while let Some(first)=row[x..].iter().position(|v|*v).map(|i|x+i) {
            let end=row[first..].iter().position(|v|!*v).map_or(n,|i|first+i);
            let (a,b)=(first.saturating_sub(1) as u32,(end+1).min(n) as u32);
            match out.last_mut() { Some((ly,_,lb)) if *ly==y as u32 && *lb>=a => *lb=b, _=>out.push((y as u32,a,b)) }
            x=end;
        }
    }
    Some(out)
}

/// The texels of a `w`x`h` texture whose centres lie in triangle `p` (texel units, either winding), clipped to its
/// bounding box: `mark(x, y)` for each.
///
/// **A row at a time, not a texel at a time** (2026-12-22): one of Loreley's parts has 256 triangles that each span most
/// of a 2048x2048 texture, and testing every texel of every bounding box took 2.4 s. On one row each edge function is
/// monotone in x (every float step in it is), so "all three >= 0" and "all three <= 0" are each one run of x, found
/// by bisection -- the same texels as the texel-by-texel test (`texelwise`, `OK_ALPHA_COVERAGE_TEXELS=1`).
fn triangle_interior(p:&[[f32;2]],w:u32,h:u32,texelwise:bool,mark:&mut dyn FnMut(i64,i64,i64)) {
    let edge=|a:[f32;2],b:[f32;2],x:f32,y:f32|(b[0]-a[0])*(y-a[1])-(b[1]-a[1])*(x-a[0]);
    let (x0,x1)=(p.iter().map(|q|q[0]).fold(f32::MAX,f32::min).floor().max(0.) as i64,p.iter().map(|q|q[0]).fold(f32::MIN,f32::max).ceil().min(w as f32) as i64);
    let (y0,y1)=(p.iter().map(|q|q[1]).fold(f32::MAX,f32::min).floor().max(0.) as i64,p.iter().map(|q|q[1]).fold(f32::MIN,f32::max).ceil().min(h as f32) as i64);
    for y in y0..y1 {
        let cy=y as f32+0.5;
        if texelwise {
            for x in x0..x1 {
                let cx=x as f32+0.5;
                let e=[edge(p[0],p[1],cx,cy),edge(p[1],p[2],cx,cy),edge(p[2],p[0],cx,cy)];
                if e.iter().all(|v|*v>=0.0) || e.iter().all(|v|*v<=0.0) { mark(y,x,x+1); }
            }
            continue;
        }
        let e=|k:usize,x:i64|{let cx=x as f32+0.5;match k {0=>edge(p[0],p[1],cx,cy),1=>edge(p[1],p[2],cx,cy),_=>edge(p[2],p[0],cx,cy)}};
        for positive in [true,false] {
            let mut run=(x0,x1);
            for k in 0..3 {
                let pass=|x:i64|if positive {e(k,x)>=0.0} else {e(k,x)<=0.0};
                let (a,b)=monotone_run(x0,x1,&pass);
                run=(run.0.max(a),run.1.min(b));
                if run.0>=run.1 { break; }
            }
            // (The two runs overlap only where all three are 0; marking twice is harmless.)
            if run.0<run.1 { mark(y,run.0,run.1); }
        }
    }
}

/// Where a predicate that is monotone over `lo..hi` (true on a prefix, or on a suffix) holds, as `(start, end)`;
/// empty as `(lo, lo)`.
fn monotone_run(lo:i64,hi:i64,pass:&dyn Fn(i64)->bool)->(i64,i64) {
    if lo>=hi { return (lo,lo); }
    let (first,last)=(pass(lo),pass(hi-1));
    match (first,last) {
        (true,true)=>(lo,hi),
        (false,false)=>(lo,lo),
        // true on a prefix: the first false in (lo, hi-1].
        (true,false)=>{ let (mut a,mut b)=(lo,hi-1); while b-a>1 { let m=a+(b-a)/2; if pass(m) {a=m} else {b=m} } (lo,b) }
        // true on a suffix: the first true in (lo, hi-1].
        (false,true)=>{ let (mut a,mut b)=(lo,hi-1); while b-a>1 { let m=a+(b-a)/2; if pass(m) {b=m} else {a=m} } (b,hi) }
    }
}

/// `native_alpha_sampled_all` over a coverage `native_alpha_coverage` already computed.
pub(crate) fn native_alpha_all_in(w:u32,h:u32,coverage:&Option<Vec<(u32,u32,u32)>>,ok:impl Fn(u32,u32)->bool)->bool {
    if w==0 || h==0 { return false; }
    match coverage {
        None=>(0..h).all(|y|(0..w).all(|x|ok(x,y))),
        Some(runs)=>runs.iter().all(|&(y,a,b)|(a..b).all(|x|ok(x,y))),
    }
}

pub(crate) fn native_alpha_sampled_all(w:u32,h:u32,uvs:&[[f32;2]],indices:&[u32],ok:impl Fn(u32,u32)->bool)->bool {
    if std::env::var_os("OK_ALPHA_VERDICT_OLD").is_none() {
        return native_alpha_all_in(w,h,&native_alpha_coverage(w,h,uvs,indices),ok);
    }
    native_alpha_sampled_all_old(w,h,uvs,indices,ok)
}

#[cfg(test)]
mod alpha_coverage_tests {
    /// **Row runs mark exactly the texels the texel-by-texel test marks**, for random triangles of both windings,
    /// slivers and degenerate ones. Reverse: end a prefix run at the last texel that passed instead of after it --
    /// one texel per row goes missing and the sets differ.
    #[test]
    fn row_runs_equal_texel_tests() {
        let mut seed=0x2545f4914f6cdd1du64;
        let mut rnd=||{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed};
        let mut nonempty=0;
        for round in 0..3000 {
            let (w,h)=(1+(rnd()%260) as u32,1+(rnd()%260) as u32);
            let pt=|r:u64,s:u64|[(r%100000) as f32/100000.*w as f32,(s%100000) as f32/100000.*h as f32];
            let mut p=vec![pt(rnd(),rnd()),pt(rnd(),rnd()),pt(rnd(),rnd())];
            if round%10==0 { p[2]=p[1]; }                       // degenerate: two corners the same
            if round%10==1 { p[2]=[p[0][0]*0.5+p[1][0]*0.5,p[0][1]*0.5+p[1][1]*0.5]; } // collinear
            let set=|texelwise:bool|{let mut v=Vec::new();super::triangle_interior(&p,w,h,texelwise,&mut |y,a,b|v.extend((a..b).map(|x|(x,y))));v.sort();v.dedup();v};
            let (a,b)=(set(true),set(false));
            assert_eq!(a,b,"round {round} triangle {p:?} {w}x{h}");
            if !a.is_empty() { nonempty+=1; }
        }
        assert!(nonempty>2000,"the triangles must cover texels ({nonempty})");
    }

    /// **The shared coverage gives the same verdicts as rasterising per question.** Random meshes (in range, out of
    /// range, degenerate), random textures, three predicates each, against the old function. Reverse: drop the
    /// neighbour dilation from `native_alpha_coverage` -- a texel just outside a triangle is then not asked, and a
    /// mesh whose only bad texel sits there comes out "all pass".
    #[test]
    fn shared_coverage_matches_per_question_rasterising() {
        let mut seed=0x9e3779b97f4a7c15u64;
        let mut rnd=||{seed^=seed<<13;seed^=seed>>7;seed^=seed<<17;seed};
        let (mut cases, mut differ_from_trivial)=(0,0);
        for round in 0..1000 {
            // Large textures too, so most triangles are wider than 16 texels and take the row-run path.
            let size=if round%2==0 {48} else {300};
            let (w,h)=(1+(rnd()%size) as u32,1+(rnd()%size) as u32);
            let nv=3+(rnd()%12) as usize;
            let spread=if round%7==0 {1.3} else {1.0};
            let uvs:Vec<[f32;2]>=(0..nv).map(|_|[(rnd()%10000) as f32/10000.*spread,(rnd()%10000) as f32/10000.*spread]).collect();
            let indices:Vec<u32>=(0..3*(1+(rnd()%4) as usize)).map(|_|(rnd()%nv as u64) as u32).collect();
            let tex:Vec<u8>=(0..w*h).map(|_|if rnd()%9==0 {0} else {255}).collect();
            let cov=super::native_alpha_coverage(w,h,&uvs,&indices);
            for pred in 0..3 {
                let ok=|x:u32,y:u32|{let v=tex[(y*w+x) as usize];match pred {0=>v==255,1=>v!=255,_=>(x+y)%3!=0||v==255}};
                let old=super::native_alpha_sampled_all_old(w,h,&uvs,&indices,ok);
                let new=super::native_alpha_all_in(w,h,&cov,ok);
                assert_eq!(old,new,"round {round} pred {pred} w={w} h={h}");
                cases+=1;
                if old != (0..h).all(|y|(0..w).all(|x|ok(x,y))) { differ_from_trivial+=1; }
            }
        }
        assert!(cases==3000 && differ_from_trivial>40, "the cases must exercise the coverage, not just the whole texture ({differ_from_trivial})");
    }
}

/// The function as it was before the coverage was shared (kept for the equivalence test and `OK_ALPHA_VERDICT_OLD`).
pub(crate) fn native_alpha_sampled_all_old(w:u32,h:u32,uvs:&[[f32;2]],indices:&[u32],ok:impl Fn(u32,u32)->bool)->bool {
    if w==0 || h==0 { return false; }
    let whole=||(0..h).all(|y|(0..w).all(|x|ok(x,y)));
    let in_range=|uv:&[f32;2]|uv.iter().all(|c|c.is_finite() && (-1e-4..=1.0+1e-4).contains(c));
    let mut tris=Vec::with_capacity(indices.len()/3);
    for t in indices.chunks_exact(3) {
        let Some(c)=t.iter().map(|&i|uvs.get(i as usize).copied()).collect::<Option<Vec<_>>>() else { return whole(); };
        if !c.iter().all(in_range) { return whole(); }
        tris.push(c.iter().map(|uv|[uv[0]*w as f32,(1.0-uv[1])*h as f32]).collect::<Vec<_>>());
    }
    if tris.is_empty() { return whole(); }
    let (wi,hi)=(w as i64,h as i64);
    let mut hit=vec![false;(w*h) as usize];
    let mut mark=|x:f32,y:f32|{
        let (x,y)=((x.floor() as i64).clamp(0,wi-1),(y.floor() as i64).clamp(0,hi-1));
        hit[(y*wi+x) as usize]=true;
    };
    for p in &tris {
        for k in 0..3 {
            let (a,b)=(p[k],p[(k+1)%3]);
            let steps=((b[0]-a[0]).abs().max((b[1]-a[1]).abs())*2.0).ceil().max(1.0) as usize;
            for s in 0..=steps { let f=s as f32/steps as f32; mark(a[0]+(b[0]-a[0])*f,a[1]+(b[1]-a[1])*f); }
        }
        let edge=|a:[f32;2],b:[f32;2],x:f32,y:f32|(b[0]-a[0])*(y-a[1])-(b[1]-a[1])*(x-a[0]);
        let (x0,x1)=(p.iter().map(|q|q[0]).fold(f32::MAX,f32::min).floor().max(0.) as i64,p.iter().map(|q|q[0]).fold(f32::MIN,f32::max).ceil().min(w as f32) as i64);
        let (y0,y1)=(p.iter().map(|q|q[1]).fold(f32::MAX,f32::min).floor().max(0.) as i64,p.iter().map(|q|q[1]).fold(f32::MIN,f32::max).ceil().min(h as f32) as i64);
        for y in y0..y1 { for x in x0..x1 {
            let (cx,cy)=(x as f32+0.5,y as f32+0.5);
            let e=[edge(p[0],p[1],cx,cy),edge(p[1],p[2],cx,cy),edge(p[2],p[0],cx,cy)];
            if e.iter().all(|v|*v>=0.0) || e.iter().all(|v|*v<=0.0) { mark(cx,cy); }
        }}
    }
    let mut seen=vec![false;(w*h) as usize];
    for y in 0..hi { for x in 0..wi {
        if !hit[(y*wi+x) as usize] { continue; }
        for ny in (y-1).max(0)..=(y+1).min(hi-1) { for nx in (x-1).max(0)..=(x+1).min(wi-1) {
            let i=(ny*wi+nx) as usize;
            if seen[i] { continue; }
            seen[i]=true;
            if !ok(nx as u32,ny as u32) { return false; }
        }}
    }}
    true
}

#[cfg(test)]
mod native_alpha_sampled_tests {
    use super::native_alpha_sampled_all;
    // 8x8 atlas: the left half (u<0.5) opaque, the right half transparent.
    fn left_opaque(x:u32,_y:u32)->bool { x<4 }
    #[test]
    fn only_the_sampled_texels_count() {
        // A quad in the left quarter, away from the transparent half (and its one-texel bilinear border).
        let uvs=[[0.0,0.0],[0.25,0.0],[0.25,1.0],[0.0,1.0]];
        assert!(native_alpha_sampled_all(8,8,&uvs,&[0,1,2,0,2,3],left_opaque));
        // Reverse: the same quad reaching into the transparent half is not opaque.
        let wide=[[0.0,0.0],[0.75,0.0],[0.75,1.0],[0.0,1.0]];
        assert!(!native_alpha_sampled_all(8,8,&wide,&[0,1,2,0,2,3],left_opaque));
        // Bilinear border: a quad ending on the last opaque texel's centre still samples its transparent neighbour.
        let edge=[[0.0,0.0],[0.4375,0.0],[0.4375,1.0],[0.0,1.0]];
        assert!(!native_alpha_sampled_all(8,8,&edge,&[0,1,2,0,2,3],left_opaque));
    }
    #[test]
    fn a_thin_triangle_across_the_transparent_half_is_seen() {
        // No texel centre inside, only its edge crosses the transparent half.
        let uvs=[[0.05,0.5],[0.95,0.5],[0.95,0.5001]];
        assert!(!native_alpha_sampled_all(8,8,&uvs,&[0,1,2],left_opaque));
    }
    /// OK_ALPHA_CARD=<card> [OK_ALPHA_GAME=<game>]: one line per main_alpha part, its opaque verdict.
    #[test]
    #[ignore="a card and installed assets"]
    fn print_main_alpha_verdicts() {
        let card=std::path::PathBuf::from(std::env::var("OK_ALPHA_CARD").unwrap());
        let game=std::path::PathBuf::from(std::env::var("OK_ALPHA_GAME").unwrap_or("X:/NoGame".into()));
        let s=crate::extract_session(&game,Some(&card),0,None).unwrap();
        for p in &s.parts {
            let Some(m)=p.source_material.as_ref().filter(|m|m.shader.eq_ignore_ascii_case("Shader Forge/main_alpha")) else { continue };
            // Sampled texels / those below 255 (main alpha, mask R, mask G); whole texture the same.
            let count=|png:&Option<Vec<u8>>,ch:usize|->String{
                let Some(img)=png.as_ref().and_then(|b|crate::teximg::load_from_memory(b).ok()).map(|i|i.to_rgba8()) else { return "-".into() };
                let (n,bad)=(std::cell::Cell::new(0u64),std::cell::Cell::new(0u64));
                native_alpha_sampled_all(img.width(),img.height(),&p.uvs,&p.indices,|x,y|{n.set(n.get()+1);if img.get_pixel(x,y)[ch]<255{bad.set(bad.get()+1);}true});
                let whole=img.pixels().filter(|v|v[ch]<255).count();
                // Sampled texels per alpha band: 0, 1-127, 128-239, 240-254, 255.
                let bands=std::cell::RefCell::new([0u64;5]);
                native_alpha_sampled_all(img.width(),img.height(),&p.uvs,&p.indices,|x,y|{let a=img.get_pixel(x,y)[ch];bands.borrow_mut()[match a{0=>0,1..=127=>1,128..=239=>2,240..=254=>3,_=>4}]+=1;true});
                format!("{}x{} sampled={} below255={} whole_below255={} bands(0|<128|<240|<255|255)={:?}",img.width(),img.height(),n.get(),bad.get(),whole,bands.borrow())
            };
            println!("OKALPHA\t{}\t{}\topaque={}\tdepth={:?}\tmain[{}]\tmaskR[{}]\tmaskG[{}]\talpha_a={:?} alpha_b={:?}",p.name,p.role,m.float("_OKNativeAlphaOpaque").unwrap_or(-1.),m.float("_OKNativeAlphaDepth"),
                count(&p.png,3),count(&p.alpha_mask,0),count(&p.alpha_mask,1),m.float("_alpha_a"),m.float("_alpha_b"));
        }
    }
    #[test]
    fn tiling_or_no_triangles_check_the_whole_texture() {
        let tiled=[[0.0,0.0],[2.0,0.0],[0.0,0.1]];
        assert!(!native_alpha_sampled_all(8,8,&tiled,&[0,1,2],|x,_|x!=7));
        assert!(!native_alpha_sampled_all(8,8,&[],&[],left_opaque));
        assert!(native_alpha_sampled_all(8,8,&[],&[],|_,_|true));
        // A bad index: whole texture.
        assert!(!native_alpha_sampled_all(8,8,&[[0.0,0.0]],&[0,1,2],left_opaque));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore="prepared local APNG; verifies backwards-compatible slot provenance, run alone"]
    fn part_origins_survive_cache_and_split_resources_without_name_identity() {
        use super::*;
        let path=std::path::Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C000.png"));
        let mut source=crate::portable::load(path).unwrap();
        assert!(source.parts.len()>2);
        // Identical renderer names must remain independently addressable.
        source.parts[0].name="duplicate_renderer".into();
        source.parts[1].name="duplicate_renderer".into();
        source.parts[0].source_property=Some("outfit0.accessory0".into());
        source.parts[1].source_property=Some("outfit0.accessory20".into());
        let bytes=source.to_cache_bytes().unwrap();assert!(bytes.starts_with(b"OKSC0003"));
        let cached=OkSession::from_cache_bytes(&bytes).unwrap();
        for (a,b) in source.parts.iter().zip(&cached.parts){assert_eq!(a.source_property,b.source_property);assert_eq!(a.positions,b.positions);}
        let legacy=bincode::serialize(&SessionBlob::from_session(&source)).unwrap();
        let old=OkSession::from_cache_bytes(&legacy).unwrap();
        assert!(old.parts.iter().all(|p|p.source_property.is_none()));
        assert_eq!(old.parts[0].positions,source.parts[0].positions);
        let mut trailing=bytes.clone();trailing.push(0);assert!(OkSession::from_cache_bytes(&trailing).is_err());
        let card=crate::card::parse_card(path).unwrap();
        let mut references=Vec::new();let mut resources=std::collections::BTreeMap::new();
        let residue=source.split_preview_resources(&card,|part,field,kind,raw,_|{
            let id=crate::portable_resources::id(kind,&raw);resources.insert(id.clone(),raw);
            references.push(crate::portable_resources::ResourceRef{part,field:field.into(),kind:kind.into(),id});Ok(())
        }).unwrap();
        let restored=OkSession::merge_preview_resources(&residue,&references,|r|Ok(resources[&r.id].clone())).unwrap();
        for (a,b) in source.parts.iter().zip(&restored.parts){assert_eq!(a.source_property,b.source_property);assert_eq!(a.positions,b.positions);assert_eq!(a.png,b.png);}
        // Patch duplicate names by index, retaining all original global resources.
        use crate::portable_resources::{ResourceRef,SplitSnapshot};
        let split=|session:&OkSession| {
            let mut references=Vec::new();let mut unique=std::collections::BTreeMap::new();
            let residue=session.split_preview_resources(&card,|part,field,kind,raw,_|{
                let id=crate::portable_resources::id(kind,&raw);unique.insert(id.clone(),raw);
                references.push(ResourceRef{part,field:field.into(),kind:kind.into(),id});Ok(())
            }).unwrap();SplitSnapshot{schema:1,residue,references,unique}
        };
        let mut delta=OkSession::from_cache_bytes(&bytes).unwrap();
        let first=delta.parts.remove(0);let second=delta.parts.remove(0);delta.parts=vec![second,first];
        delta.shape_body[0]=0.123;
        let base=split(&source);let removed=[0,1].into_iter().collect();
        let prepared=OkSession::prepare_preview_part_replacement(&base,&removed,split(&delta)).unwrap();
        assert_eq!(prepared.retained_indices.len(),source.parts.len());
        assert_eq!(&prepared.retained_indices[..2],&[None,None]);
        for (old,new) in prepared.retained_indices.iter().enumerate().skip(2){assert_eq!(*new,Some(old-2));}
        assert_eq!(prepared.added_range,(source.parts.len()-2)..source.parts.len());
        let patched=OkSession::replace_preview_parts(&base,&removed,split(&delta)).unwrap();
        assert_eq!(OkSession::preview_residue_value(&prepared.snapshot.residue).unwrap(),OkSession::preview_residue_value(&patched.residue).unwrap());
        assert_eq!(prepared.snapshot.unique,patched.unique);
        let patched_session=OkSession::merge_preview_resources(&patched.residue,&patched.references,|r|Ok(patched.unique[&r.id].clone())).unwrap();
        let expected=source.parts.iter().skip(2).chain(delta.parts.iter()).collect::<Vec<_>>();
        assert_eq!(patched_session.parts.len(),expected.len());
        for(a,b)in patched_session.parts.iter().zip(expected){
            assert_eq!(a.source_property,b.source_property);
            let left=PartBlob::from_part(a);let right=PartBlob::from_part(b);
            let l=serde_json::to_value(&left).unwrap();let r=serde_json::to_value(&right).unwrap();
            let differences=l.as_object().unwrap().iter().filter(|(key,value)|r.get(*key)!=Some(*value)).map(|(key,_)|key.as_str()).collect::<Vec<_>>();
            assert!(l==r,"part {} differing fields {:?}",a.name,differences);
        }
        let mut original_globals=SessionBlob::from_session(&restored);original_globals.parts.clear();
        let mut patched_globals=SessionBlob::from_session(&patched_session);patched_globals.parts.clear();
        assert!(serde_json::to_value(&original_globals).unwrap()==serde_json::to_value(&patched_globals).unwrap(),"global parameters changed");
        assert!(OkSession::replace_preview_parts(&base,&[source.parts.len()].into_iter().collect(),split(&delta)).is_err());
        let mut invalid_delta=split(&delta);invalid_delta.references[0].part=Some(99999);
        assert!(OkSession::replace_preview_parts(&base,&removed,invalid_delta).is_err());
        let mut invalid_delta=split(&delta);invalid_delta.references.push(invalid_delta.references[0].clone());
        assert!(OkSession::replace_preview_parts(&base,&removed,invalid_delta).is_err());
        delta.parts.clear();
        let prepared_empty=OkSession::prepare_preview_part_replacement(&base,&removed,split(&delta)).unwrap();
        assert!(prepared_empty.added_range.is_empty());
        assert_eq!(prepared_empty.retained_indices,prepared.retained_indices);
        let empty=OkSession::replace_preview_parts(&base,&removed,split(&delta)).unwrap();
        let empty=OkSession::merge_preview_resources(&empty.residue,&empty.references,|r|Ok(base.unique[&r.id].clone())).unwrap();
        assert_eq!(empty.parts.len(),source.parts.len()-2);
        let mut invalid=source;invalid.parts[0].source_property=Some("bad\0origin".into());
        assert!(invalid.to_cache_bytes().is_err());
        let mismatch=bincode::serialize(&(SessionBlob::from_session(&invalid),vec![None::<String>])).unwrap();
        let mut bad=b"OKSC0002".to_vec();bad.extend(mismatch);assert!(OkSession::from_cache_bytes(&bad).is_err());
    }

    #[test]
    #[ignore="installed March 7th gameplay clothing fixture; run alone"]
    fn gameplay_rigid_clothes_keep_body_motion_and_private_bindings() {
        struct Policy(Option<String>);
        impl Drop for Policy {fn drop(&mut self){match &self.0 {Some(v)=>std::env::set_var("OK_NO_CLOTH_DYNAMICS",v),None=>std::env::remove_var("OK_NO_CLOTH_DYNAMICS")}}}
        let _restore=Policy(std::env::var("OK_NO_CLOTH_DYNAMICS").ok());
        std::env::remove_var("OK_NO_CLOTH_DYNAMICS");
        let root=&crate::test_support::game_path("");
        let card=root.join("UserData/chara/female/[Card] March_7th_keiyuu.png");
        let mut session=open(root,Some(&card),0).unwrap();
        session.anim_clip="studio/anime/00.unity3d|f_aruki_00_00_01".into();
        let bindings:Vec<_>=session.parts.iter().filter_map(|p|p.runtime_accessory.as_ref().map(|a|a.skin_contract().unwrap())).collect();
        std::env::set_var("OK_NO_CLOTH_DYNAMICS","1");
        session.reset_dynamic_accessories();
        session.apply_anim_frame(0.,0.);
        let before=session.body_skel.as_ref().unwrap().clone();
        for frame in 1..=30 {session.apply_anim_frame(frame as f32/60.,1./60.);}
        let after=session.body_skel.as_ref().unwrap();
        let motion=before.worlds.iter().zip(&after.worlds).map(|(a,b)|a.iter().flatten().zip(b.iter().flatten()).map(|(x,y)|(x-y).abs()).fold(0f32,f32::max)).fold(0f32,f32::max);
        assert!(motion>0.001,"walking body must remain animated");
        let mut clothes=0;let mut hair=0;
        for runtime in session.parts.iter().filter_map(|p|p.runtime_accessory.as_ref()) {
            if runtime.copy_weights_body {clothes+=1;assert!(runtime.state.is_none());assert!(runtime.export_skin_palette(session.body_skel.as_ref(),session.head_skel.as_ref()).is_some());}
            else if runtime.state.is_some(){hair+=1;}
        }
        assert!(clothes>0);assert!(hair>0,"non-clothing secondary dynamics must remain enabled");
        let current:Vec<_>=session.parts.iter().filter_map(|p|p.runtime_accessory.as_ref().map(|a|a.skin_contract().unwrap())).collect();
        assert_eq!(bindings,current,"cloth policy must preserve private rigs and assignment");
        assert!(session.clothes_dynamic_runtime.is_none());
        eprintln!("rigid clothes validated parts={clothes} other_dynamic_parts={hair} body_motion={motion}");
    }
    #[test]
    #[ignore="installed prepared collider exact oracle"]
    fn installed_prepared_colliders_match_legacy_binding_and_particles() {
        let game=&crate::test_support::game_path("");
        let card=game.join("UserData/chara/female/[Card] March_7th_keiyuu.png");
        let mut s=open(game,Some(&card),0).unwrap();
        s.anim_clip="states:studio/anime/00.unity3d|walk_run / Base Layer.f_aruki_00_00_01".into();s.apply_anim_frame(0.15,0.15);
        let mut checked=0;
        for runtime in s.parts.iter().filter_map(|p|p.runtime_accessory.as_ref()) {
            let Some(state)=runtime.state.as_ref()else{continue;};
            let body=if runtime.coordinated{s.clothes_dynamic_runtime.as_ref().map(|(_,state)|&state.skel).or(s.body_skel.as_ref())}else{s.body_skel.as_ref()}.unwrap();
            for flags in [crate::dbone::game_colliders::Flags::default(),
                crate::dbone::game_colliders::Flags{installed:true,breast:true,floor:true,skirt:true},
                crate::dbone::game_colliders::Flags{installed:true,breast:false,floor:true,skirt:false},
                crate::dbone::game_colliders::Flags{installed:true,breast:false,floor:false,skirt:true}] {
                state.verify_prepared_colliders(body,&s.body_colliders,flags);checked+=1;
            }
        }
        assert!(checked>0);eprintln!("OK prepared colliders exact cases={checked} matrices=exact order=exact particles=exact");
    }
    #[test]
    #[ignore="installed native animation particle lifetime regression"]
    fn installed_animation_switch_preserves_private_particles() {
        let game=&crate::test_support::game_path("");
        let card=game.join("UserData/chara/female/[Card] March_7th_keiyuu.png");
        let mut s=open(game,Some(&card),0).unwrap();
        let clip=std::ffi::CString::new("states:studio/anime/00.unity3d|walk_run / Base Layer.f_aruki_00_00_01").unwrap();
        unsafe {assert_eq!(crate::ffi::set_anim_clip(&mut s,clip.as_ptr()),0);}
        s.apply_anim_frame(0.15,0.15);
        let states=|s:&OkSession|s.parts.iter().map(|p|p.runtime_accessory.as_ref().and_then(|a|a.state.as_ref()).map(|state|state.skel.worlds.clone())).collect::<Vec<_>>();
        let before=states(&s);assert!(before.iter().any(Option::is_some));
        let mut checked=0;
        for runtime in s.parts.iter().filter_map(|p|p.runtime_accessory.as_ref()).filter(|r|r.state.is_some()) {
            let mut probe=runtime.clone();let particles=probe.state.as_ref().unwrap().particle_snapshot();
            let mut flags=probe.collider_flags.unwrap();flags.floor=!flags.floor;
            let body=if probe.coordinated {s.clothes_dynamic_runtime.as_ref().map(|(_,state)|&state.skel).or(s.body_skel.as_ref())}else{s.body_skel.as_ref()};
            probe.update_render(body,s.head_full_posed.as_ref().or(s.head_skel.as_ref()),&s.body_colliders,flags,0.0);
            assert_eq!(probe.state.as_ref().unwrap().particle_snapshot(),particles,"ordinary collider flags must not rerun 240 warmup steps");checked+=1;
        }
        assert!(checked>0);
        let invalid=std::ffi::CString::new("states:studio/anime/00.unity3d|missing").unwrap();
        unsafe {assert_ne!(crate::ffi::set_anim_clip(&mut s,invalid.as_ptr()),0);}
        assert_eq!(s.anim_time,0.15);assert_eq!(states(&s),before);
        unsafe {assert_eq!(crate::ffi::set_anim_clip(&mut s,clip.as_ptr()),0);}
        assert_eq!(s.anim_time,0.0);assert_eq!(states(&s),before,"Animator switch must preserve warm private rig/particles");
        let encoded=serde_json::to_vec(&["studio/anime/00.unity3d","walk_run","",""]).unwrap().iter().map(|b|format!("{b:02X}")).collect::<String>();
        let studio=std::ffi::CString::new(format!("states:studio@{encoded}|walk_run / [Studio layer 0] Base Layer.f_aruki_00_00_01")).unwrap();
        let particles=|s:&OkSession|s.parts.iter().map(|p|p.runtime_accessory.as_ref().and_then(|a|a.state.as_ref()).map(|state|state.particle_snapshot())).collect::<Vec<_>>();
        let previous_particles=particles(&s);
        unsafe {assert_eq!(crate::ffi::set_studio_animation(&mut s,studio.as_ptr(),0,0.,0.,0,0.),0);}
        assert_eq!(states(&s),before,"Studio selection must preserve existing accessory rigs");
        assert_eq!(particles(&s),previous_particles,"Studio selection must preserve private particle history");
        let body=s.body_skel.as_ref().unwrap();
        let mut body_runtime=s.body_dynamic_runtime.as_ref().unwrap().clone();
        let body_before=body_runtime.particle_snapshot();
        for mode in [4,2,4,2] {
            let flags=s.collider_settings.resolve(mode==4,s.collider_overrides);
            body_runtime.configure_colliders(body,flags,s.shape_body.get(4).copied().unwrap_or(0.5));
            assert_eq!(body_runtime.particle_snapshot(),body_before,"body collider changes must preserve history and timers");
            if let Some((_,state))=&s.clothes_dynamic_runtime {
                let mut probe=state.clone();let before=probe.particle_snapshot();
                probe.configure_character_colliders(body,&s.body_colliders,flags);
                assert_eq!(probe.particle_snapshot(),before,"clothes collider changes must preserve history and timers");
            }
        }
        eprintln!("OK Studio body/clothes collider lifetime exact=1 switches=4");
        eprintln!("OK Studio private lifetime exact=1 rig=1 particles=1");
        s.reset_dynamic_accessories();assert!(states(&s).iter().all(Option::is_none),"explicit resource reset remains available");
    }
    use super::*;
    use std::path::PathBuf;

    #[test]
    #[ignore="explicit APNG via OK_TEST_LEGACY_PORTABLE; independent native stream oracle"]
    fn private_skin_stages_match_solved_geometry() {
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let mut session=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut checked=0usize;let mut vertices=0usize;let mut max_error=0f32;let mut missing_stream_parts=0usize;
        for dt in [0.,1./120.,0.017] {
            session.update_dynamic_accessories_impl(dt,false);
            for part in &session.parts {
                let Some(runtime)=&part.runtime_accessory else{continue;};
                let body=runtime.skin_body(session.body_skel.as_ref(),session.clothes_dynamic_runtime.as_ref().map(|(_,state)|&state.skel));let head=session.head_full_posed.as_ref().or(session.head_skel.as_ref());
                let Some((mesh,matrices,post))=runtime.export_skin_stages(body,head) else{continue;};
                let Some((positions,normals,tangents))=runtime.render_solved(body,head,AccessoryFramePolicy::read(),None) else{continue;};
                assert_eq!(mesh.positions,mesh.rest_positions,"staged source must be the same rest points used by native skinning");
                let rest_normals=if mesh.rest_normals.len()==mesh.normals.len(){&mesh.rest_normals}else{&mesh.normals};
                if rest_normals.len()!=positions.len()||mesh.tangents.len()!=positions.len(){missing_stream_parts+=1;}
                let normalize=|v:[f32;3]|{let l=(v[0]*v[0]+v[1]*v[1]+v[2]*v[2]).sqrt();if l>1e-8{[v[0]/l,v[1]/l,v[2]/l]}else{[0.,0.,1.]}};
                for i in 0..positions.len() {
                    let point=mesh.rest_positions[i];let normal=rest_normals.get(i).copied().unwrap_or([0.;3]);let tangent=mesh.tangents.get(i).copied().unwrap_or([0.;4]);
                    let mut p=[0.;3];let mut n=[0.;3];let mut t=[0.;3];let mut total=0.;
                    for k in 0..4 {
                        let w=mesh.weights[i][k];let b=mesh.bone_idx[i][k] as usize;
                        if w.abs()<1e-6||b>=matrices.len()-1{continue;}
                        let m=&matrices[b];
                        for axis in 0..3 {
                            p[axis]+=(m[axis][0]*point[0]+m[axis][1]*point[1]+m[axis][2]*point[2]+m[axis][3])*w;
                            n[axis]+=(m[axis][0]*normal[0]+m[axis][1]*normal[1]+m[axis][2]*normal[2])*w;
                            t[axis]+=(m[axis][0]*tangent[0]+m[axis][1]*tangent[1]+m[axis][2]*tangent[2])*w;
                        }total+=w;
                    }
                    if total>1e-5 {for axis in 0..3{p[axis]/=total;n[axis]/=total;t[axis]/=total;}}
                    else {p=point;n=normal;t=[tangent[0],tangent[1],tangent[2]];}
                    n=normalize(n);t=normalize(t);
                    if !runtime.copy_weights_body {crate::pose::apply_mat(std::slice::from_mut(&mut p),&post);n=crate::pose::rot_normal(&post,n);t=crate::pose::rot_normal(&post,t);}
                    for axis in 0..3 {
                        let mut compare=vec![(p[axis],positions[i][axis])];
                        if let Some(normal)=normals.get(i){compare.push((n[axis],normal[axis]));}
                        if let Some(tangent)=tangents.get(i){compare.push((t[axis],tangent[axis]));}
                        for (a,b) in compare {assert!(a.is_finite()&&b.is_finite());max_error=max_error.max((a-b).abs());}
                    }
                    if let Some(actual)=tangents.get(i){assert_eq!(tangent[3],actual[3]);}vertices+=1;
                }checked+=1;
            }
        }
        assert!(checked>0&&vertices>10000,"actual APNG must cover private geometry");
        assert!(max_error<=1e-5,"staged native streams differ from independent renderer: {max_error}");
        // Exercise the exported count/copy ABI and failed-read atomicity too.
        let mut copied=0;let mut revision_reads=0;
        for index in 0..session.parts.len() {unsafe {
            let count=crate::ffi::ok_part_private_skin_stages(&mut session,index as i32,std::ptr::null_mut(),std::ptr::null_mut(),0,std::ptr::null_mut());
            if count<=0{continue;}
            let mut values=vec![9f32;count as usize*16];let mut post=[9f32;16];let mut view:crate::ffi::OkSkinPaletteView=std::mem::zeroed();view.n_verts=-73;
            assert_eq!(crate::ffi::ok_part_private_skin_stages(&mut session,index as i32,&mut view,values.as_mut_ptr(),count-1,post.as_mut_ptr()),-1);
            assert!(values.iter().all(|v|*v==9.)&&post.iter().all(|v|*v==9.)&&view.n_verts==-73);
            assert_eq!(crate::ffi::ok_part_private_skin_stages(&mut session,index as i32,&mut view,values.as_mut_ptr(),count,post.as_mut_ptr()),count);
            assert!(view.n_verts>0);assert_eq!(&values[values.len()-16..],crate::pose::ident().as_flattened());copied+=1;
            let revision=crate::ffi::ok_part_private_skin_source_revision(&mut session,index as i32);assert_ne!(revision,0);
            let runtime=session.parts[index].runtime_accessory.as_ref().unwrap();
            assert_eq!(runtime.current_private_source_revision(),Some(revision),"source ownership must equal staged layout without rebuilding pose");
            assert_eq!(runtime.source_validation.1.load(std::sync::atomic::Ordering::Relaxed),1);
            let expected_values=values.clone();let expected_post=post;
            for _ in 0..8 {
                assert_eq!(crate::ffi::ok_part_private_skin_stages_revision(&mut session,index as i32,revision,&mut view,values.as_mut_ptr(),count,post.as_mut_ptr()),count);
                assert_eq!(values,expected_values);assert_eq!(post,expected_post);revision_reads+=1;
            }
            assert_eq!(session.parts[index].runtime_accessory.as_ref().unwrap().source_validation.1.load(std::sync::atomic::Ordering::Relaxed),1,"warm reads must not rescan vertices");
            assert_eq!(crate::ffi::ok_part_private_skin_stages_revision(&mut session,index as i32,revision+1,&mut view,values.as_mut_ptr(),count,post.as_mut_ptr()),-1);
            assert_eq!(values,expected_values);assert_eq!(post,expected_post);
            let clone=session.parts[index].runtime_accessory.as_ref().unwrap().clone();
            assert_ne!(clone.private_source_revision(count as usize).unwrap(),revision);
            let runtime=session.parts[index].runtime_accessory.as_mut().unwrap();let replacement=runtime.source.clone();runtime.replace_source(replacement);
            assert_eq!(crate::ffi::ok_part_private_skin_stages_revision(&mut session,index as i32,revision,&mut view,values.as_mut_ptr(),count,post.as_mut_ptr()),-1);
            assert_eq!(values,expected_values);assert_eq!(post,expected_post);
        }}
        assert!(copied>0);eprintln!("private staged native oracle parts={checked} vertices={vertices} ffi_parts={copied} revision_reads={revision_reads} source_scans_per_layout=1 missing_stream_parts={missing_stream_parts} max_error={max_error}");
    }

    #[test]
    fn private_skin_source_revision_lifecycle() {
        let source=ExtractedMesh {rest_positions:vec![[1.,2.,3.]],rest_normals:vec![[0.,0.,1.]],
            tangents:vec![[1.,0.,0.,-1.]],weights:vec![[1.5,-0.5,0.,0.]],bone_idx:vec![[0,1,65535,65535]],..Default::default()};
        let mut runtime=AccessoryRuntime {ext_parent_world:None,source,source_validation:Default::default(),
            parent_key:String::new(),local_placement:crate::pose::ident(),copy_weights_body:false,
            implants_active:false,implanted_bones:Default::default(),body_bridges:Vec::new(),
            clothes_component:String::new(),coordinated:false,removed_accessory_bones:Default::default(),state:None,collider_flags:None};
        let revision=runtime.private_source_revision(3).unwrap();
        for _ in 0..20 {assert_eq!(runtime.private_source_revision(3),Some(revision));}
        assert_eq!(runtime.source_validation.1.load(std::sync::atomic::Ordering::Relaxed),1);
        // Pose placement changes do not modify rest streams or bone slots.
        runtime.local_placement[0][3]=7.;
        assert_eq!(runtime.private_source_revision(3),Some(revision));
        assert_ne!(runtime.clone().private_source_revision(3).unwrap(),revision);
        let restored:AccessoryRuntime=bincode::deserialize(&bincode::serialize(&runtime).unwrap()).unwrap();
        assert_ne!(restored.private_source_revision(3).unwrap(),revision);
        let expanded=runtime.private_source_revision(4).unwrap();assert_ne!(expanded,revision);
        assert_ne!(runtime.private_source_revision(3).unwrap(),revision,"returning layout cannot revive old token");
        let mut replacement=runtime.source.clone();replacement.rest_positions[0][0]=42.;runtime.replace_source(replacement);
        assert_ne!(runtime.private_source_revision(3).unwrap(),revision);
        let valid=runtime.source.clone();let mut broken=valid.clone();broken.weights[0][0]=f32::NAN;runtime.replace_source(broken);
        assert_eq!(runtime.private_source_revision(3),None);assert_eq!(runtime.private_source_revision(3),None);
        assert_eq!(runtime.source_validation.1.load(std::sync::atomic::Ordering::Relaxed),1,"invalid source is cached too");
        runtime.replace_source(valid.clone());assert_eq!(runtime.private_source_revision(2),None,"authored slot cannot address fallback");
        runtime.replace_source(valid.clone());runtime.source.rest_positions[0][0]=f32::INFINITY;
        assert_eq!(runtime.private_source_revision(3),None);
        runtime.replace_source(valid);assert!(runtime.private_source_revision(3).is_some());
    }

    #[test]
    #[ignore="explicit APNG via OK_TEST_LEGACY_PORTABLE; exact serial geometry and particle oracle"]
    fn private_geometry_batch_matches_serial_and_rejects_partial_queries() {
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();let mut session=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let indices=session.parts.iter().enumerate().filter_map(|(i,p)|p.runtime_accessory.as_ref().map(|_|i)).collect::<Vec<_>>();assert!(indices.len()>=4);
        for dt in [0.,1./120.,0.017] {
            session.update_dynamic_accessories_impl(dt,false);
            for index in &indices {assert!(session.query_private_geometry(*index));}
            let expected=indices.iter().map(|i|{let p=&session.parts[*i];(p.positions.clone(),p.normals.clone(),p.rest_tangents.clone())}).collect::<Vec<_>>();
            let history=session.parts.iter().filter_map(|p|p.runtime_accessory.as_ref().and_then(|r|r.state.as_ref()).map(|s|s.particle_snapshot())).collect::<Vec<_>>();
            assert!(session.query_private_geometries(&indices));
            for(index,expected)in indices.iter().zip(&expected){let p=&session.parts[*index];assert_eq!((&p.positions,&p.normals,&p.rest_tangents),(&expected.0,&expected.1,&expected.2));}
            assert_eq!(history,session.parts.iter().filter_map(|p|p.runtime_accessory.as_ref().and_then(|r|r.state.as_ref()).map(|s|s.particle_snapshot())).collect::<Vec<_>>());
            assert!(!session.query_private_geometries(&[indices[0],usize::MAX]));assert!(!session.query_private_geometries(&[indices[0],indices[0]]));
            for(index,expected)in indices.iter().zip(&expected){let p=&session.parts[*index];assert_eq!((&p.positions,&p.normals,&p.rest_tangents),(&expected.0,&expected.1,&expected.2));}
        }
        unsafe {assert_eq!(crate::ffi::ok_query_private_skin_geometry_batch(std::ptr::null_mut(),std::ptr::null(),0),1);assert_eq!(crate::ffi::ok_query_private_skin_geometry_batch(&mut session,std::ptr::null(),1),1);assert_eq!(crate::ffi::ok_query_private_skin_geometry_batch(&mut session,std::ptr::null(),0),0);}
        eprintln!("private batch exact positions/normals/tangents parts={} samples=3 particle_history_unchanged=1 invalid_atomic=1",indices.len());
    }

    #[test]
    #[ignore="read-only existing portable fixture via OK_TEST_LEGACY_PORTABLE"]
    fn legacy_portable_source_contract_remains_loadable() {
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let source=crate::gamefs::read(&path).unwrap();
        let session=crate::portable::load(std::path::Path::new(&path)).unwrap();
        assert!(!session.parts.is_empty());
        for part in &session.parts {
            if let Some(runtime)=&part.runtime_accessory {assert!(!runtime.skin_contract().unwrap().is_empty());}
        }
        assert_eq!(source,crate::gamefs::read(&path).unwrap());
    }

    #[test]
    #[ignore="read-only portable fixture via OK_TEST_LEGACY_PORTABLE"]
    fn pose_only_accessories_match_render_and_explicit_geometry() {
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let mut cpu=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut palette=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut checked=0;
        for dt in [0.,1./60.,0.017,0.025] {
            cpu.update_dynamic_accessories_impl(dt,false);
            palette.update_dynamic_accessories_impl(dt,true);
            for (a,b) in cpu.parts.iter().zip(&palette.parts) {
                if let (Some(a),Some(b))=(&a.runtime_accessory,&b.runtime_accessory) {
                    let left=a.export_skin_palette(cpu.body_skel.as_ref(),cpu.head_full_posed.as_ref().or(cpu.head_skel.as_ref()));
                    let right=b.export_skin_palette(palette.body_skel.as_ref(),palette.head_full_posed.as_ref().or(palette.head_skel.as_ref()));
                    if let (Some((_,a)),Some((_,b)))=(left,right) {assert_eq!(a,b);checked+=1;}
                }
            }
        }
        assert!(checked>0,"fixture must cover private palettes");
        // A caller can request CPU positions after pose-only stepping. This
        // must preserve the same solved particles, not advance dynamics again.
        palette.update_dynamic_accessories_impl(0.,false);
        let mut vertices=0;
        for (a,b) in cpu.parts.iter().zip(&palette.parts) {
            if a.runtime_accessory.is_some() {
                assert_eq!(a.positions,b.positions);assert_eq!(a.normals,b.normals);
                vertices+=a.positions.len();
            }
        }
        assert!(vertices>0);
        eprintln!("pose-only accessory parity palettes={checked} explicit_cpu_vertices={vertices}");
    }

    #[test]
    #[ignore="read-only portable fixture via OK_TEST_LEGACY_PORTABLE"]
    fn solved_accessory_render_matches_legacy_refresh_history() {
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let mut old=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut new=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut compared=0;
        for frame in 0..40 {
            let dt=[0.,1./60.,0.017,0.025][frame%4];
            for s in [&mut old,&mut new] {
                let body=s.body_skel.as_mut().unwrap();
                for tf in body.tfs.values_mut().filter(|tf|tf.parent.is_none()){tf.pos[0]=frame as f32*0.003;tf.rot=[0.,0.,(frame as f32*0.01).sin(),(frame as f32*0.01).cos()];}
                body.rebuild_worlds();s.update_dynamic_accessories_impl(dt,true);
            }
            old.update_dynamic_accessories_impl(0.,false);
            let before:Vec<_>=new.parts.iter().map(|p|p.runtime_accessory.as_ref().and_then(|r|r.state.as_ref()).map(|state|state.particle_snapshot())).collect();
            new.render_solved_accessories();new.render_solved_accessories();
            let after:Vec<_>=new.parts.iter().map(|p|p.runtime_accessory.as_ref().and_then(|r|r.state.as_ref()).map(|state|state.particle_snapshot())).collect();
            assert_eq!(before,after,"render consumption must not mutate particles");
            for (a,b) in old.parts.iter().zip(&new.parts) {
                if let (Some(ar),Some(br))=(&a.runtime_accessory,&b.runtime_accessory){
                    assert_eq!(a.positions,b.positions,"positions {} frame={frame}",a.name);
                    assert_eq!(a.normals,b.normals,"normals {} frame={frame}",a.name);
                    assert_eq!(a.rest_tangents,b.rest_tangents,"tangents {} frame={frame}",a.name);
                    assert_eq!(ar.state.as_ref().map(|s|s.particle_snapshot()),br.state.as_ref().map(|s|s.particle_snapshot()));
                    assert_eq!(ar.state.as_ref().map(|s|&s.skel.worlds),br.state.as_ref().map(|s|&s.skel.worlds));compared+=a.positions.len();
                }
            }
        }
        old.reset_dynamic_accessories();new.reset_dynamic_accessories();
        old.update_dynamic_accessories_impl(0.,false);new.render_solved_accessories();
        for (a,b) in old.parts.iter().zip(&new.parts) {if let (Some(ar),Some(br))=(&a.runtime_accessory,&b.runtime_accessory){
            assert_eq!(a.positions,b.positions,"reset geometry {}",a.name);
            assert_eq!(a.normals,b.normals);assert_eq!(a.rest_tangents,b.rest_tangents);
            assert_eq!(ar.state.as_ref().map(|s|s.particle_snapshot()),br.state.as_ref().map(|s|s.particle_snapshot()));
        }}
        assert!(compared>0);eprintln!("solved accessory exact geometry and particle history vertices={compared}");
    }

    #[test]
    #[ignore="read-only portable fixture via OK_TEST_LEGACY_PORTABLE"]
    fn live_shape_baselines_and_body_seams_match_full_shape() {
        std::env::set_var("OK_SKELMESH","0");
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let mut live=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut full=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut staged=crate::portable::load(std::path::Path::new(&path)).unwrap();
        staged.apply_shape(&staged.shape_body.clone(),&staged.shape_face.clone());
        live.apply_shape(&live.shape_body.clone(),&live.shape_face.clone());live.skin_all();
        let mut seams=Vec::new();
        for (part,p) in live.parts.iter().enumerate().filter(|(_,p)|p.skel_kind==1&&p.role=="body") {
            let mut points=HashMap::<[i32;3],usize>::new();
            for (i,pos) in p.rest_positions.iter().enumerate(){let key=pos.map(|v|(v*1e6).round() as i32);
                if let Some(j)=points.insert(key,i){if p.positions[i].iter().zip(p.positions[j]).all(|(a,b)|(a-b).abs()<1e-5){seams.push((part,i,j));}}
            }
        }
        assert!(!seams.is_empty(),"fixture must cover body UV seam duplicates");
        let original=live.shape_body.clone();let face=live.shape_face.clone();let mut max_seam=0f32;let mut worst_ms=0f64;
        for index in 0..original.len() {
            let mut body=original.clone();body[index]=if index%2==0 {0.3}else{0.7};
            let particles:Vec<_>=live.parts.iter().map(|p|p.runtime_accessory.as_ref().and_then(|r|r.state.as_ref()).map(|s|s.particle_snapshot())).collect();
            let begin=std::time::Instant::now();live.apply_shape_live(&body,&face);live.skin_all();worst_ms=worst_ms.max(begin.elapsed().as_secs_f64()*1000.);
            full.apply_shape(&body,&face);
            assert_eq!(live.body_shaped.as_ref().map(|s|&s.worlds),full.body_shaped.as_ref().map(|s|&s.worlds),"body shape {index}");
            assert_eq!(live.head_shaped.as_ref().map(|s|&s.worlds),full.head_shaped.as_ref().map(|s|&s.worlds),"head shape {index}");
            let after:Vec<_>=live.parts.iter().map(|p|p.runtime_accessory.as_ref().and_then(|r|r.state.as_ref()).map(|s|s.particle_snapshot())).collect();assert_eq!(particles,after,"live edit reset private particle history {index}");
            for (part,a,b) in &seams {let p=&live.parts[*part];let d=p.positions[*a].iter().zip(p.positions[*b]).map(|(a,b)|(a-b).powi(2)).sum::<f32>().sqrt();max_seam=max_seam.max(d);assert!(d<0.0005,"body seam split index={index} part={} vertices={a}/{b} distance_m={d}",p.name);}
            let staged_particles:Vec<_>=staged.parts.iter().map(|p|p.runtime_accessory.as_ref().and_then(|r|r.state.as_ref()).map(|s|s.particle_snapshot())).collect();
            staged.prepare_shape_live(&body,&face);
            assert_eq!(staged.body_shaped.as_ref().map(|s|&s.worlds),full.body_shaped.as_ref().map(|s|&s.worlds));
            assert_eq!(staged.head_shaped.as_ref().map(|s|&s.worlds),full.head_shaped.as_ref().map(|s|&s.worlds));
            assert_eq!(staged.head_full_posed.as_ref().map(|s|&s.worlds),full.head_full_posed.as_ref().map(|s|&s.worlds),"cached full head shape {index}");
            assert_eq!(staged_particles,staged.parts.iter().map(|p|p.runtime_accessory.as_ref().and_then(|r|r.state.as_ref()).map(|s|s.particle_snapshot())).collect::<Vec<_>>());
            let time=(index+1) as f32/60.;
            staged.apply_anim_frame(time,1./60.);staged.skin_all();
            for p in &staged.parts {assert!(p.positions.iter().flatten().chain(p.normals.iter().flatten()).all(|v|v.is_finite()),"nonfinite staged shape {index} {}",p.name);}
            for (part,a,b) in &seams {let p=&staged.parts[*part];let d=p.positions[*a].iter().zip(p.positions[*b]).map(|(a,b)|(a-b).powi(2)).sum::<f32>().sqrt();assert!(d<0.0005,"animated seam split index={index} part={} distance_m={d}",p.name);}
        }
        live.apply_shape_live(&original,&face);assert_eq!(live.shape_body,original);
        eprintln!("live shape parameters={} seam_pairs={} max_seam_m={max_seam:.9} native_update_and_skin_max_ms={worst_ms:.6}",original.len(),seams.len());
    }

    #[test]
    #[ignore="read-only portable fixture via OK_TEST_LEGACY_PORTABLE"]
    fn borrowed_skin_buffers_match_clone_oracle() {
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let mut oracle=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut reused=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut checked=0;
        for frame in 0..30 {
            for session in [&mut oracle,&mut reused] {
                if let Some(body)=&mut session.body_skel {
                    for tf in body.tfs.values_mut().filter(|tf|tf.parent.is_none()) {tf.pos[0]=frame as f32*0.003;tf.rot=[0.,0.,(frame as f32*0.01).sin(),(frame as f32*0.01).cos()];}
                    body.rebuild_worlds();
                }
            }
            oracle.skin_all_impl(false);reused.skin_all_impl(true);
            for (a,b) in oracle.parts.iter().zip(&reused.parts) {
                assert_eq!(a.positions,b.positions,"positions {} frame={frame}",a.name);
                assert_eq!(a.normals,b.normals,"normals {} frame={frame}",a.name);
                assert_eq!(a.rest_positions,b.rest_positions);assert_eq!(a.rest_normals,b.rest_normals);
                assert_eq!(a.indices,b.indices);assert_eq!(a.weights,b.weights);assert_eq!(a.bone_idx,b.bone_idx);assert_eq!(a.bind_poses,b.bind_poses);
                assert_eq!(a.uvs,b.uvs);assert_eq!(a.uv2,b.uv2);assert_eq!(a.uv3,b.uv3);assert_eq!(a.uv4,b.uv4);assert_eq!(a.vertex_colors,b.vertex_colors);
                if a.runtime_accessory.is_none(){checked+=a.positions.len();}
            }
        }
        assert!(checked>0);eprintln!("borrowed skin exact parity vertices={checked}");
    }

    #[test]
    #[ignore="read-only portable fixture via OK_TEST_LEGACY_PORTABLE"]
    fn parallel_private_dynamics_matches_serial_history() {
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let mut serial=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut parallel=crate::portable::load(std::path::Path::new(&path)).unwrap();
        assert!(serial.parts.iter().filter(|p|p.runtime_accessory.is_some()).count()>=8);
        for frame in 0..30 {
            for session in [&mut serial,&mut parallel] {
                if let Some(body)=&mut session.body_skel {
                    for tf in body.tfs.values_mut().filter(|tf|tf.parent.is_none()) {tf.pos[0]=frame as f32*0.001;}
                    body.rebuild_worlds();
                }
            }
            let dt=[1./120.,1./60.,1./30.][frame%3];
            serial.update_dynamic_accessories_dispatch(dt,false,false);
            parallel.update_dynamic_accessories_dispatch(dt,false,true);
            for (a,b) in serial.parts.iter().zip(&parallel.parts) {
                assert_eq!(a.positions,b.positions);assert_eq!(a.normals,b.normals);assert_eq!(a.rest_tangents,b.rest_tangents);
                if let (Some(a),Some(b))=(&a.runtime_accessory,&b.runtime_accessory) {
                    assert_eq!(a.state.as_ref().map(|s|s.particle_snapshot()),b.state.as_ref().map(|s|s.particle_snapshot()));
                }
            }
        }
    }

    #[test]
    #[ignore="read-only portable fixture via OK_TEST_LEGACY_PORTABLE"]
    fn assigned_world_frame_matches_legacy_and_refreshes() {
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let mut session=crate::portable::load(std::path::Path::new(&path)).unwrap();
        session.update_dynamic_accessories_dispatch(1./120.,false,true);
        let mut checked=0;let mut previous=None;
        for frame in 0..6 {
            let body=session.body_skel.as_mut().unwrap();
            for tf in body.tfs.values_mut().filter(|tf|tf.parent.is_none()) {
                tf.pos[0]=frame as f32*0.013;tf.rot=[0.,0.,(frame as f32*0.03).sin(),(frame as f32*0.03).cos()];
                tf.scale=[1.+frame as f32*0.01,0.9,1.1];
            }
            body.rebuild_worlds();
            // Exercise coordinated/missing implanted slots without changing physics.
            if frame==3 {for part in &mut session.parts {if let Some(r)=part.runtime_accessory.as_mut().filter(|r|r.copy_weights_body){
                r.coordinated=true;
                if let Some(id)=r.source.smr_skel.as_ref().and_then(|s|s.bone_ids.first()){r.implanted_bones.insert(*id);}
            }}}
            let body=session.body_skel.as_ref();
            let normal=AssignedWorldFrame::prepare(body,&session.parts,false);
            let coordinated=AssignedWorldFrame::prepare(body,&session.parts,true);
            let empty=AssignedWorldFrame{worlds:HashMap::new()};
            for r in session.parts.iter().filter_map(|p|p.runtime_accessory.as_ref()).filter(|r|r.copy_weights_body) {
                let private=r.state.as_ref().map(|s|&s.skel).or(r.source.smr_skel.as_ref()).unwrap();
                let correction=crate::pose::ident();
                let cache=if r.coordinated{coordinated.as_ref()}else{normal.as_ref()};
                assert!(cache.is_some());
                let reference=r.effective_worlds(private,&correction,body,false,None,None);
                assert_eq!(r.effective_worlds(private,&correction,body,true,cache,None),reference);
                assert_eq!(r.effective_worlds(private,&correction,body,false,Some(&empty),None),reference,"uncached inventory fallback");
                let names=body.map(|body|crate::pose::rig_name_index(body,false));
                assert_eq!(r.effective_worlds(private,&correction,body,false,None,names.as_deref()),reference,"batch body name index must preserve live world evaluation");
                let policy=AccessoryFramePolicy::read();
                assert_eq!(r.skin_palette_with_policy(private,&correction,body,policy,cache),
                    r.skin_palette_with_policy(private,&correction,body,policy,None),"all geometry streams");
                checked+=reference.len();
            }
            let maps=(normal.map(|v|v.worlds),coordinated.map(|v|v.worlds));
            if let Some(old)=previous {assert_ne!(maps,old,"new pose reused stale worlds");}previous=Some(maps);
        }
        assert!(checked>0);eprintln!("assigned world frame exact matrices={checked}; changing pose/coordinated/missing/fallback PASS");
    }

    #[test]
    #[ignore="read-only portable fixture via OK_TEST_LEGACY_PORTABLE"]
    fn private_skin_observer_matches_legacy_and_is_scoped() {
        type Record=(i32,usize,Vec<f32>,Vec<f32>,Vec<f32>);
        unsafe extern "C" fn capture(context:*mut std::ffi::c_void,role:i32,index:i32,count:i32,p:*const f32,n:*const f32,t:*const f32){
            let records=&*(context as *const std::sync::Mutex<Vec<Record>>);
            records.lock().unwrap().push((role,index as usize,std::slice::from_raw_parts(p,count as usize*3).to_vec(),
                std::slice::from_raw_parts(n,count as usize*3).to_vec(),if t.is_null(){vec![]}else{std::slice::from_raw_parts(t,count as usize*4).to_vec()}));
        }
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let mut oracle=crate::portable::load(std::path::Path::new(&path)).unwrap();let mut observed=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let records=std::sync::Mutex::new(Vec::<Record>::new());
        let observer=crate::ffi::PrivateSkinObserver{callback:capture,context:&records as *const _ as usize,role:1};
        let mut checked=0;
        for frame in 0..4 {
            for s in [&mut oracle,&mut observed]{
                if let Some(body)=&mut s.body_skel{for tf in body.tfs.values_mut().filter(|tf|tf.parent.is_none()){tf.pos[0]=frame as f32*0.003;}body.rebuild_worlds();}
                s.update_dynamic_accessories_dispatch(1./120.,true,true);
            }
            oracle.render_solved_accessories();observed.render_solved_accessories_observed(Some(observer));
            let mut captured=records.lock().unwrap();assert!(!captured.is_empty());
            let mut seen=std::collections::HashSet::new();
            for (role,index,p,n,t) in captured.iter(){assert_eq!(*role,1);assert!(seen.insert(*index));let part=&observed.parts[*index];
                assert_eq!(*p,part.positions.iter().flatten().copied().collect::<Vec<_>>());
                assert_eq!(*n,part.normals.iter().flatten().copied().collect::<Vec<_>>());
                assert_eq!(*t,part.rest_tangents.iter().flatten().copied().collect::<Vec<_>>());checked+=part.positions.len();}
            for (a,b) in oracle.parts.iter().zip(&observed.parts){assert_eq!(a.positions,b.positions);assert_eq!(a.normals,b.normals);assert_eq!(a.rest_tangents,b.rest_tangents);}
            captured.clear();drop(captured);
            // Ordinary queries and clones must not retain the observer/context.
            observed.render_solved_accessories();
            let mut copied=OkSession::from_animation_bytes(&observed.to_animation_bytes().unwrap()).unwrap();copied.render_solved_accessories();
            assert!(records.lock().unwrap().is_empty());
        }
        // Non-shared sessions emit during dynamics; shared palette-only sessions
        // emit during render consumption. Neither branch may miss completion.
        oracle.update_dynamic_accessories_dispatch(1./120.,false,true);
        observed.update_dynamic_accessories_dispatch_observed(1./120.,false,true,Some(observer));
        let captured=records.lock().unwrap();assert!(!captured.is_empty());let mut seen=std::collections::HashSet::new();
        for (role,index,p,n,t) in captured.iter(){assert_eq!(*role,1);assert!(seen.insert(*index));let part=&observed.parts[*index];
            assert_eq!(*p,part.positions.iter().flatten().copied().collect::<Vec<_>>());assert_eq!(*n,part.normals.iter().flatten().copied().collect::<Vec<_>>());
            assert_eq!(*t,part.rest_tangents.iter().flatten().copied().collect::<Vec<_>>());checked+=part.positions.len();}
        for (a,b) in oracle.parts.iter().zip(&observed.parts){assert_eq!(a.positions,b.positions);assert_eq!(a.normals,b.normals);assert_eq!(a.rest_tangents,b.rest_tangents);}
        assert!(checked>0);eprintln!("private observer exact vertices={checked}, both completion branches and scoped queries/clones PASS");
    }

    #[test]
    #[ignore="explicit APNG; native resource renderer exclusion preserves full solver"]
    fn private_gpu_native_dynamics_exclusions_match_full_solver(){
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let mut oracle=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut gpu=crate::portable::load(std::path::Path::new(&path)).unwrap();
        for s in [&mut oracle,&mut gpu]{s.update_dynamic_accessories_dispatch(0.,false,true);}
        let excluded=gpu.parts.iter().enumerate().filter_map(|(i,p)|p.runtime_accessory.as_ref().filter(|r|r.current_private_source_revision().is_some()).map(|_|i)).filter(|i|i%2==0).collect::<Vec<_>>();
        assert!(!excluded.is_empty());let mut vertices=0;
        let particles=|s:&OkSession|s.parts.iter().filter_map(|p|p.runtime_accessory.as_ref().and_then(|r|r.dynamic_state_for_test()).map(|d|d.particle_snapshot())).collect::<Vec<_>>();
        for frame in 0..6{
            let before=gpu.parts.iter().map(|p|p.positions.clone()).collect::<Vec<_>>();
            for s in [&mut oracle,&mut gpu]{if let Some(body)=&mut s.body_skel{for tf in body.tfs.values_mut().filter(|t|t.parent.is_none()){tf.pos[0]=frame as f32*0.003;}body.rebuild_worlds();}}
            oracle.update_dynamic_accessories_dispatch(1./120.,false,true);
            gpu.update_dynamic_accessories_filtered(1./120.,false,true,None,&excluded);
            assert_eq!(particles(&gpu),particles(&oracle),"GPU exclusions must retain identical 120Hz physics");
            for (i,p) in gpu.parts.iter().enumerate(){assert_eq!(&p.positions,if excluded.contains(&i){&before[i]}else{&oracle.parts[i].positions});}
            let history=particles(&gpu);
            for &i in &excluded{assert!(gpu.query_private_geometry(i));assert_eq!(gpu.parts[i].positions,oracle.parts[i].positions);assert_eq!(gpu.parts[i].normals,oracle.parts[i].normals);assert_eq!(gpu.parts[i].rest_tangents,oracle.parts[i].rest_tangents);vertices+=gpu.parts[i].positions.len();}
            assert_eq!(history,particles(&gpu));
        }
        assert!(vertices>10000);eprintln!("Native GPU excluded geometry vertices={vertices}; solver/particles/queries exact at120Hz");
    }
    #[test]
    #[ignore="read-only portable fixture; owns test-only implant oracle switch"]
    fn implant_empty_sync_matches_unconditional_rebuild_history() {
        use crate::dbone::implant::FORCE_SYNC_REBUILD;
        use std::sync::atomic::Ordering;
        struct Reset;impl Drop for Reset {fn drop(&mut self){FORCE_SYNC_REBUILD.store(false,Ordering::Relaxed);}}
        let _reset=Reset;
        let path=std::env::var("OK_TEST_LEGACY_PORTABLE").unwrap();
        let mut oracle=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let mut reused=crate::portable::load(std::path::Path::new(&path)).unwrap();
        let empty=reused.parts.iter().filter_map(|p|p.runtime_accessory.as_ref()).filter(|r|r.body_bridges.is_empty()).count();
        assert!(empty>0,"fixture must exercise an unimplanted private rig");
        for frame in 0..60 {
            for session in [&mut oracle,&mut reused] {
                if let Some(body)=&mut session.body_skel {
                    for tf in body.tfs.values_mut().filter(|tf|tf.parent.is_none()) {tf.pos[0]=frame as f32*0.001;}
                    body.rebuild_worlds();
                }
            }
            let dt=[1./120.,1./60.,1./30.][frame%3];
            FORCE_SYNC_REBUILD.store(true,Ordering::Relaxed);oracle.update_dynamic_accessories_dispatch(dt,false,false);
            FORCE_SYNC_REBUILD.store(false,Ordering::Relaxed);reused.update_dynamic_accessories_dispatch(dt,false,false);
            for (a,b) in oracle.parts.iter().zip(&reused.parts) {
                assert_eq!(a.positions,b.positions,"positions {} frame={frame}",a.name);
                assert_eq!(a.normals,b.normals);assert_eq!(a.rest_tangents,b.rest_tangents);
                if let (Some(a),Some(b))=(&a.runtime_accessory,&b.runtime_accessory) {
                    assert_eq!(a.state.as_ref().map(|s|s.particle_snapshot()),b.state.as_ref().map(|s|s.particle_snapshot()));
                    assert_eq!(a.source.smr_skel.as_ref().map(|s|&s.worlds),b.source.smr_skel.as_ref().map(|s|&s.worlds));
                    assert_eq!(a.state.as_ref().map(|s|&s.skel.worlds),b.state.as_ref().map(|s|&s.skel.worlds));
                }
            }
        }
        eprintln!("empty implant rebuild oracle exact frames=60 rigs={empty}");
    }

    #[test]
    fn immutable_skin_contract_detects_private_rig_changes() {
        let tf=crate::pose::Tf{name:"root".into(),parent:None,sibling_index:Some(0),
            pos:[0.;3],rot:[0.,0.,0.,1.],scale:[1.;3]};
        let rig=Skeleton{names:vec!["root".into()],worlds:vec![crate::pose::ident()],
            rest:vec![crate::pose::ident()],smr_count:1,
            tfs:[(2,tf.clone()),(1,tf)].into(),bone_ids:vec![2],source_mesh:0};
        let original=authored_rig_bytes(&rig,&[]).unwrap();
        let mut reordered=rig.clone();
        let mut entries:Vec<_>=rig.tfs.iter().map(|(id,tf)|(*id,tf.clone())).collect();
        entries.reverse();reordered.tfs=entries.into_iter().collect();
        assert_eq!(original,authored_rig_bytes(&reordered,&[]).unwrap());
        for field in 0..4 {
            let mut changed=rig.clone();let tf=changed.tfs.get_mut(&2).unwrap();
            match field {0=>tf.parent=Some(1),1=>tf.pos[0]=0.2,
                2=>tf.scale[0]=2.,_=>tf.name="changed".into()};
            assert_ne!(original,authored_rig_bytes(&changed,&[]).unwrap());
        }
        let runtime=AccessoryRuntime{ext_parent_world:None,source:ExtractedMesh{smr_skel:Some(rig),..Default::default()},source_validation:Default::default(),
            parent_key:"socket".into(),local_placement:crate::pose::ident(),
            copy_weights_body:false,implants_active:false,implanted_bones:[1,2].into(),
            body_bridges:vec![(2,"body-root".into())],clothes_component:String::new(),coordinated:false,
            removed_accessory_bones:[3,4].into(),state:None,collider_flags:None};
        let baseline=runtime.skin_contract().unwrap();
        let mut live=runtime.clone();
        live.source.smr_skel.as_mut().unwrap().tfs.get_mut(&2).unwrap().pos[0]=42.;
        live.source.smr_skel.as_mut().unwrap().worlds[0][0][3]=99.;
        live.implanted_bones=[2,1].into();live.removed_accessory_bones=[4,3].into();
        assert_eq!(baseline,live.skin_contract().unwrap(),"playback and set order are not source changes");
        let restored:AccessoryRuntime=bincode::deserialize(&bincode::serialize(&live).unwrap()).unwrap();
        assert_eq!(baseline,restored.skin_contract().unwrap());
        for field in 0..4 {
            let mut changed=runtime.clone();match field {0=>changed.parent_key="other".into(),
                1=>changed.local_placement[0][3]=0.2,2=>changed.copy_weights_body=true,
                _=>{changed.removed_accessory_bones.insert(5);}};
            assert_ne!(baseline,changed.skin_contract().unwrap());
        }
    }

    #[test]
    fn studio_mdk_keeps_native_slots_without_emission_keyword() {
        let mesh = ExtractedMesh {
            mat: Some(crate::unity::MeshMaterial {
                shader: "Shader Forge/main_StandardMDK_studio".into(),
                keywords: vec!["_NORMALMAP".into()],
                ..Default::default()
            }),
            shader_extra_textures: ["_BumpMap", "_ParallaxMap", "_MetallicGlossMap", "_EmissionMap"]
                .into_iter().map(|name| (name.into(), vec![1, 2, 3])).collect(),
            ..Default::default()
        };
        let part = SessionPart::from_mesh("part", &mesh, "masked", false);
        let restored = bincode::deserialize::<PartBlob>(
            &bincode::serialize(&PartBlob::from_part(&part)).unwrap()
        ).unwrap().into_part();
        assert_eq!(restored.shader_textures, mesh.shader_extra_textures);
    }

    #[test]
    fn forge_hair_another_ramp_survives_session_cache() {
        for (shader, hint) in [
            ("Shader Forge/main_hair", false),
            ("Shader Forge/main_hair_front", false),
            ("", true),
        ] {
            let mesh = ExtractedMesh {
                mat: Some(crate::unity::MeshMaterial { shader: shader.into(), ..Default::default() }),
                hair_shader_hint: hint,
                shader_extra_textures: [
                    ("_AnotherRamp".into(), vec![1, 2, 3]),
                    ("_EmissionMask".into(), vec![4, 5, 6]),
                ].into(),
                runtime_textures: [("_AnotherRamp".into(), [1, 1, 1, 0, 9])].into(),
                ..Default::default()
            };
            let part = SessionPart::from_mesh("hair_front", &mesh, "masked", true);
            let restored = bincode::deserialize::<PartBlob>(
                &bincode::serialize(&PartBlob::from_part(&part)).unwrap()
            ).unwrap().into_part();
            assert_eq!(restored.shader_textures.get("_AnotherRamp"), Some(&vec![1, 2, 3]));
            assert!(!restored.shader_textures.contains_key("_EmissionMask"));
            assert_eq!(restored.runtime_textures.get("_AnotherRamp"), Some(&[1, 1, 1, 0, 9]));
        }
    }

    /// KKUTS surface shaders mix their colours through `_ColorMask` (KKUTSProgram, Texture21): a clothes part's mask
    /// reaches the renderer, also through the session cache. Without it the black default kept the MainTex white
    /// (C057/C063/C064/C065's black coat, 2026-12-01). The hair variant is not part of this.
    #[test]
    fn kkuts_clothes_pass_their_color_mask() {
        for shader in ["KKUTS","KKUTSItem","KKUTSalpha"] {
            let mut mat=crate::unity::MeshMaterial {shader:shader.into(),..Default::default()};
            mat.colors.insert("_Color".into(),[0.416,0.444,0.446,1.]);
            let mesh=ExtractedMesh {mat:Some(mat),texture_png:Some(vec![1,2,3]),color_mask_png:Some(vec![4,5,6]),..Default::default()};
            let (blend,unlit)=crate::blend_for_mesh("clothes_gloves",&mesh);
            let part=SessionPart::from_mesh("clothes_gloves",&mesh,&blend,unlit);
            assert!(part.item_draw.is_none(),"{shader}: not an item draw, so only shader_textures can carry the mask");
            assert_eq!(part.shader_textures.get("_ColorMask"),Some(&vec![4,5,6]),"{shader}");
            let restored=bincode::deserialize::<PartBlob>(&bincode::serialize(&PartBlob::from_part(&part)).unwrap()).unwrap().into_part();
            assert_eq!(restored.shader_textures.get("_ColorMask"),Some(&vec![4,5,6]),"{shader} after the session cache");
        }
        let mesh=ExtractedMesh {mat:Some(crate::unity::MeshMaterial {shader:"Koikano/main_skin".into(),..Default::default()}),
            color_mask_png:Some(vec![4,5,6]),..Default::default()};
        assert!(!SessionPart::from_mesh("clothes_top",&mesh,"opaque",false).shader_textures.contains_key("_ColorMask"));
    }

    #[test]
    fn forge_item_keeps_unbaked_inputs_across_session_cache() {
        for role in ["accessory","head","clothes_top"] {
            let mut mat=crate::unity::MeshMaterial {shader:"Shader Forge/main_item".into(),..Default::default()};
            mat.colors.insert("_ShadowColor".into(),[0.,0.,0.,1.]);
            mat.colors.insert("_Color2".into(),[0.2,0.6,0.9,1.]);
            let mesh=ExtractedMesh {mat:Some(mat),texture_png:Some(vec![1,2,3]),
                color_mask_png:Some(vec![4,5,6]),normal_map_png:Some(vec![7,8,9]),
                shader_extra_textures:[("_AnotherRamp".into(),vec![10,11,12])].into(),..Default::default()};
            let (blend,unlit)=crate::blend_for_mesh(role,&mesh);
            assert_eq!(blend,"masked");assert!(unlit);
            let part=SessionPart::from_mesh(role,&mesh,&blend,unlit);
            assert_eq!(part.shader_kind,8);
            let restored=bincode::deserialize::<PartBlob>(&bincode::serialize(&PartBlob::from_part(&part)).unwrap()).unwrap().into_part();
            for (name,bytes) in [("_MainTex",vec![1,2,3]),("_ColorMask",vec![4,5,6]),("_NormalMap",vec![7,8,9]),("_AnotherRamp",vec![10,11,12])] {
                assert_eq!(restored.shader_textures.get(name),Some(&bytes),"{role}/{name}");
            }
            assert_eq!(restored.source_material.as_ref().unwrap().color("_ShadowColor"),Some([0.,0.,0.,1.]));
        }
    }

    #[test]
    fn accessory_glasses_keep_unbaked_inputs_across_session_cache() {
        for shader in ["Koikano/main_clothes_item_glasses", "Shader Forge/toon_glasses_lod0"] {
            let native = crate::unity::solid_png([1.;4],1,1).unwrap();
            let baked = crate::unity::solid_png([0.,0.16,0.19,0.197],1,1).unwrap();
            let mesh = ExtractedMesh {
                mat:Some(crate::unity::MeshMaterial {shader:shader.into(),
                    colors:[("_Color4".into(),[0.,0.16,0.19,0.197])].into(),..Default::default()}),
                texture_png:Some(baked.clone()),
                shader_extra_textures:[("_MainTex".into(),native.clone()),("_GlassRamp".into(),vec![1,2,3])].into(),
                ..Default::default()};
            let part=SessionPart::from_mesh("accessory",&mesh,"translucent",true);
            let restored=bincode::deserialize::<PartBlob>(&bincode::serialize(&PartBlob::from_part(&part)).unwrap()).unwrap().into_part();
            assert_eq!(restored.shader_textures.get("_MainTex"),Some(&native));
            assert_eq!(restored.shader_textures.get("_GlassRamp"),Some(&vec![1,2,3]));
            assert_eq!(restored.png,Some(baked));
            assert_eq!(restored.source_material.unwrap().color("_Color4").unwrap()[3],0.197);
        }
    }

    #[test]
    fn forge_opaque_cache_preserves_authored_draw_inputs_for_all_roles() {
        for role in ["accessory","clothes_top","head"] {
            let mesh=ExtractedMesh {mat:Some(crate::unity::MeshMaterial {
                shader:"Shader Forge/main_opaque".into(),
                colors:[("_ShadowColor".into(),[0.,0.,0.,1.])].into(),..Default::default()}),
                texture_png:Some(vec![1,2]),detail_mask_png:Some(vec![3,4]),
                shader_extra_textures:[("_AnotherRamp".into(),vec![5,6]),("_Texture3".into(),vec![7,8])].into(),
                hair_shader_hint:true,..Default::default()};
            let p=SessionPart::from_mesh(role,&mesh,"masked",true);
            let restored=bincode::deserialize::<PartBlob>(&bincode::serialize(&PartBlob::from_part(&p)).unwrap()).unwrap().into_part();
            assert_eq!(restored.shader_kind,2);
            assert_eq!(restored.source_material.as_ref().unwrap().color("_ShadowColor"),Some([0.,0.,0.,1.]));
            for (key,png) in [("_MainTex",vec![1,2]),("_DetailMask",vec![3,4]),("_AnotherRamp",vec![5,6]),("_Texture3",vec![7,8])] {
                assert_eq!(restored.shader_textures.get(key),Some(&png));
            }
            let mut null=mesh;null.texture_png=None;
            let p=SessionPart::from_mesh(role,&null,"masked",true);
            let image=crate::teximg::load_from_memory(&p.shader_textures["_MainTex"]).unwrap().into_rgba8();
            assert_eq!(image.get_pixel(0,0).0,[255;4]);
        }
    }

    #[test]
    fn forge_alpha_cache_keeps_liquid_inputs_and_proven_opaque_alpha() {
        for (alpha,red,disable_red,expected) in [(1.,1.,false,1.),(0.3,1.,false,0.),(1.,0.,false,0.),(1.,0.,true,1.)] {
            let mut mat=crate::unity::MeshMaterial {shader:"Shader Forge/main_alpha".into(),..Default::default()};
            mat.floats.insert("_alpha_a".into(),if disable_red {0.}else{1.});
            let mesh=ExtractedMesh {mat:Some(mat),texture_png:crate::unity::solid_png([1.,1.,1.,alpha],2,2),
                alpha_mask_png:crate::unity::solid_png([red,1.,1.,1.],2,2),
                shader_extra_textures:[("_Texture3".into(),vec![7,8,9]),("_liquidmask".into(),vec![4,5,6])].into(),..Default::default()};
            let p=SessionPart::from_mesh("clothes_top",&mesh,"translucent",true);
            let restored=bincode::deserialize::<PartBlob>(&bincode::serialize(&PartBlob::from_part(&p)).unwrap()).unwrap().into_part();
            assert_eq!(restored.shader_kind,11);
            assert_eq!(restored.source_material.as_ref().unwrap().float("_OKNativeAlphaOpaque"),Some(expected));
            // Uniform textures are never mixed: wholly opaque, or no texel that passes.
            assert_eq!(restored.source_material.as_ref().unwrap().float("_OKNativeAlphaDepth"),None);
            assert_eq!(restored.shader_textures.get("_Texture3"),Some(&vec![7,8,9]));
            assert_eq!(restored.shader_textures.get("_liquidmask"),Some(&vec![4,5,6]));
            assert_eq!(restored.shader_textures.get("_AlphaMask"),mesh.alpha_mask_png.as_ref());
        }
    }

    #[test]
    fn forge_alpha_depth_pass_only_for_mixed_parts() {
        // 8x8: left half alpha 255, right half 128.
        let mut img=image::RgbaImage::new(8,8);
        for (x,_,p) in img.enumerate_pixels_mut() { *p=image::Rgba([200,200,200,if x<4 {255}else{128}]); }
        let mut png=Vec::new();img.write_to(&mut std::io::Cursor::new(&mut png),image::ImageFormat::Png).unwrap();
        let part=|uvs:Vec<[f32;2]>|{
            let mat=crate::unity::MeshMaterial {shader:"Shader Forge/main_alpha".into(),..Default::default()};
            let mesh=ExtractedMesh {mat:Some(mat),texture_png:Some(png.clone()),uvs,indices:vec![0,1,2,0,2,3],..Default::default()};
            let m=SessionPart::from_mesh("clothes_top",&mesh,"translucent",true).source_material.unwrap();
            (m.float("_OKNativeAlphaOpaque"),m.float("_OKNativeAlphaDepth"))
        };
        // Both halves sampled: mixed, the depth pass.
        assert_eq!(part(vec![[0.,0.],[1.,0.],[1.,1.],[0.,1.]]),(Some(0.),Some(1.)));
        // Reverse: only the opaque quarter sampled: opaque, no depth pass.
        assert_eq!(part(vec![[0.,0.],[0.25,0.],[0.25,1.],[0.,1.]]),(Some(1.),None));
        // Only the see-through quarter sampled: translucent, no depth pass.
        assert_eq!(part(vec![[0.75,0.],[1.,0.],[1.,1.],[0.75,1.]]),(Some(0.),None));
    }

    #[test]
    fn native_item_program_keeps_material_and_masks_across_cache() {
        for role in ["accessory","hair_front","clothes_top","head"] {
            for toggle in [None,Some(0.),Some(1.)] {
                let mut mat=crate::unity::MeshMaterial {shader:"xukmi/MainItemPlus".into(),render_queue:4000,
                    keywords:vec!["_ALPHAPREMULTIPLY_ON".into()],..Default::default()};
                mat.colors.insert("_Color2".into(),[0.2,0.8,1.0,0.7]);
                mat.colors.insert("_ShadowHSV".into(),[0.13,-0.2,0.1,0.]);
                mat.floats.insert("_Cutoff".into(),0.73);
                if let Some(toggle)=toggle {mat.floats.insert("_OutlineOn".into(),toggle);}
                let mesh=ExtractedMesh {mat:Some(mat),hair_shader_hint:true,
                    color_mask_png:Some(vec![1,2,3]),texture_png:Some(vec![4,5,6]),
                    shader_extra_textures:[("_EmissionMask".into(),vec![7,8,9])].into(),..Default::default()};
                let (blend,unlit)=crate::blend_for_mesh(role,&mesh);
                assert_eq!(blend,"masked");assert!(unlit);
                let part=SessionPart::from_mesh(role,&mesh,&blend,unlit);
                assert_eq!(part.shader_kind,9);assert_eq!(part.source_outline_enabled,toggle!=Some(0.));
                assert_eq!(part.png,mesh.texture_png,"the source albedo must not be tinted twice");
                let bytes=bincode::serialize(&PartBlob::from_part(&part)).unwrap();
                let restored=bincode::deserialize::<PartBlob>(&bytes).unwrap().into_part();
                assert_eq!(restored.shader_textures.get("_ColorMask"),mesh.color_mask_png.as_ref());
                assert_eq!(restored.shader_textures.get("_EmissionMask"),Some(&vec![7,8,9]));
                assert_eq!(restored.source_material.as_ref().unwrap().color("_Color2"),Some([0.2,0.8,1.0,0.7]));
                assert_eq!(restored.source_material.as_ref().unwrap().float("_Cutoff"),Some(0.73));
            }
        }
    }

    #[test]
    fn source_outline_pass_flag_survives_cache() {
        for enabled in [false,true] {
            let mesh=ExtractedMesh {mat:Some(crate::unity::MeshMaterial {
                shader:"Koikano/main_clothes_opaque".into(),
                keywords:if enabled {vec!["_OUTLINE_ON".into()]}else{vec!["_ALPHA_A_ON".into()]},
                ..Default::default()}),..Default::default()};
            let part=SessionPart::from_mesh("clothes_top",&mesh,"masked",true);
            let bytes=bincode::serialize(&PartBlob::from_part(&part)).unwrap();
            assert_eq!(bincode::deserialize::<PartBlob>(&bytes).unwrap().into_part().source_outline_enabled,enabled);
        }
    }

    #[test]
    fn skin_outline_material_width_survives_cache() {
        let mut mat = crate::unity::MeshMaterial {shader:"Koikano/main_skin".into(),..Default::default()};
        for width in [0.0,0.37,1.0,1.8] {
            mat.floats.insert("_LineWidthS".into(),width);
            let mesh=ExtractedMesh {name:"arbitrary_mod_skin".into(),mat:Some(mat.clone()),..Default::default()};
            let part=SessionPart::from_mesh("head",&mesh,"opaque",true);
            assert_eq!(part.shader_kind,5);
            let bytes=bincode::serialize(&PartBlob::from_part(&part)).unwrap();
            let restored=bincode::deserialize::<PartBlob>(&bytes).unwrap().into_part();
            assert_eq!(restored.skin_line_width,width);
        }
    }

    #[test]
    fn face_controller_metadata_survives_cache() {
        let mesh=ExtractedMesh {name:"renamed_mod_head".into(),..Default::default()};
        let mut part=SessionPart::from_mesh("head",&mesh,"opaque",true);
        part.eye_patterns=vec![(3,1),(-1,2),(7,7)];
        part.eyebrow_patterns=vec![(2,4),(4,-1)];
        part.face_baseline_weights=vec![0.,92.,61.,8.,0.,0.,0.,0.];
        part.face_default_rates=[0.92,0.61337];
        part.face_runtime_settings=[123.,0.27,0.,0.,0.2,0.3,0.4,0.5,0.13,0.24,0.35,1.];
        part.iris_runtime=Some(crate::eye_gaze::IrisRuntime {
            settings:[1.,-57.,93.,-77.,86.,-0.08,0.12,-0.06,0.09,0.0007,0.23,-0.18,1.8,-0.2],
            raw_uvs:vec![[-0.3,0.7],[1.4,1.2]],
        });
        let bytes=bincode::serialize(&PartBlob::from_part(&part)).unwrap();
        let restored=bincode::deserialize::<PartBlob>(&bytes).unwrap().into_part();
        assert_eq!(restored.eye_patterns,part.eye_patterns);
        assert_eq!(restored.eyebrow_patterns,part.eyebrow_patterns);
        assert_eq!(restored.face_baseline_weights,part.face_baseline_weights);
        assert_eq!(restored.face_default_rates,part.face_default_rates);
        assert_eq!(restored.face_runtime_settings,part.face_runtime_settings);
        let source=part.iris_runtime.as_ref().unwrap();let cached=restored.iris_runtime.as_ref().unwrap();
        assert_eq!(cached.settings,source.settings);assert_eq!(cached.raw_uvs,source.raw_uvs);
        assert_eq!(cached.st(0.73,-0.67),source.st(0.73,-0.67));
    }

    #[test]
    fn eye_draw_material_cache_preserves_three_streams() {
        let mesh=ExtractedMesh {name:"mod_renamed_eye".into(),..Default::default()};
        let mut part=SessionPart::from_mesh("head",&mesh,"translucent",true);
        part.eye_draw=Some(crate::eye_gaze::EyeDraw {
            kind:2,textures:[Some(vec![9,8,7]),None],colors:[[0.2,0.3,0.4,0.7],[0.8,0.6,0.4,0.9]],
            offsets:[[0.12,-0.034],[-0.07,0.056]],rotations:[0.013,0.5,0.5],color:[1.;4],enabled:0.7,
            raw_uvs:[vec![[0.1,0.2]],vec![[0.7,0.9]]],texcoord_st:[[1.,1.,0.,0.];2],
            main_texcoord_st:[1.,1.,0.,0.],sample_uvs:vec![],
        });
        let mut source=part.eye_draw.as_ref().unwrap().clone();
        let bytes=bincode::serialize(&PartBlob::from_part(&part)).unwrap();
        let restored=bincode::deserialize::<PartBlob>(&bytes).unwrap().into_part();
        let mut cached=restored.eye_draw.unwrap();
        let (mut a,mut b,mut c,mut d)=(vec![],vec![],vec![],vec![]);
        source.apply([1.7,0.8,-0.1,0.03],&[[0.3,0.8]],&mut a,&mut b);
        cached.apply([1.7,0.8,-0.1,0.03],&[[0.3,0.8]],&mut c,&mut d);
        assert_eq!(a,c);assert_eq!(b,d);assert_eq!(source.sample_uvs,cached.sample_uvs);
        assert_eq!(source.textures,cached.textures);assert_eq!(source.colors,cached.colors);assert_eq!(cached.kind,2);
    }

    #[test]
    fn runtime_texture_provenance_survives_both_caches() {
        let mut mesh = ExtractedMesh::default();
        mesh.runtime_textures.insert("_MainTex".into(), [1,1,1,1,1]);
        let decoded: ExtractedMesh = bincode::deserialize(&bincode::serialize(&mesh).unwrap()).unwrap();
        let part = SessionPart::from_mesh("arbitrary_mod_role", &decoded, "opaque", true);
        let restored = bincode::deserialize::<PartBlob>(&bincode::serialize(&PartBlob::from_part(&part)).unwrap()).unwrap().into_part();
        assert_eq!(restored.runtime_textures.get("_MainTex"), Some(&[1,1,1,1,1]));
        assert!(restored.runtime_textures.get("_NormalMap").is_none());
        assert!(SessionPart::from_mesh("body", &ExtractedMesh::default(), "opaque", true).runtime_textures.is_empty());
    }

    #[test]
    fn head_item_draw_cache_preserves_material_and_uvs() {
        let mut mat = crate::unity::MeshMaterial { shader: "Koikano/main_clothes_item".into(), ..Default::default() };
        mat.colors.insert("_Color".into(), [0.94, 0.75514644, 0.71794444, 1.0]);
        mat.colors.insert("_Color4".into(), [0.2, 0.4, 0.8, 0.3]);
        mat.floats.insert("_ColorMask_ST_x".into(), 0.37);
        mat.floats.insert("_ColorMask_ST_w".into(), -0.2);
        let mesh = ExtractedMesh { name: "mod_renamed_surface".into(), mat: Some(mat),
            texture_png: Some(vec![1,2,3]), color_mask_png: Some(vec![4,5,6]), ..Default::default() };
        let part = SessionPart::from_mesh("head", &mesh, "opaque", true);
        assert_eq!(part.shader_kind, 3);
        let bytes = bincode::serialize(&PartBlob::from_part(&part)).unwrap();
        let restored = bincode::deserialize::<PartBlob>(&bytes).unwrap().into_part();
        let draw = restored.item_draw.unwrap();
        assert_eq!(draw.color_count,4);
        assert_eq!(draw.colors[0], [0.94, 0.75514644, 0.71794444, 1.0]);
        assert_eq!(draw.colors[1], [1.0;4]);
        assert_eq!(draw.colors[3], [0.2, 0.4, 0.8, 0.3]);
        assert_eq!(draw.color_mask_st, [0.37, 1.0, 0.0, -0.2]);
        assert_eq!(draw.color_mask, mesh.color_mask_png);
        assert_eq!(restored.png, mesh.texture_png);
        // Other roles already bake their create shader and must not tint twice.
        assert!(SessionPart::from_mesh("accessory", &mesh, "opaque", true).item_draw.is_none());
        let mut forge = mesh.clone();
        forge.mat.as_mut().unwrap().shader="Shader Forge/main_item".into();
        let part=SessionPart::from_mesh("head",&forge,"opaque",true);
        assert_eq!(part.shader_kind,8);
        let bytes=bincode::serialize(&PartBlob::from_part(&part)).unwrap();
        let restored=bincode::deserialize::<PartBlob>(&bytes).unwrap().into_part();
        assert_eq!(restored.shader_textures.get("_ColorMask"),forge.color_mask_png.as_ref());
        assert_eq!(restored.source_material.as_ref().unwrap().float("_ColorMask_ST_x"),Some(0.37));
        assert_eq!(restored.source_material.as_ref().unwrap().float("_ColorMask_ST_w"),Some(-0.2));
        let draw=restored.item_draw.unwrap();
        assert_eq!(draw.color_count,3);
        assert_eq!(draw.colors[3],[0.2,0.4,0.8,0.3]);
        assert_eq!(draw.color_mask_st,[0.37,1.0,0.0,-0.2]);
    }

    #[test]
    fn hair_fragment_receives_full_source_mask_and_colors_after_cache() {
        let mut mat = crate::unity::MeshMaterial {
            shader: "Shader Forge/main_hair".into(), ..Default::default()
        };
        mat.colors.insert("_Color".into(), [0.99, 0.92, 0.66, 1.0]);
        let mesh = ExtractedMesh {
            mat: Some(mat), texture_png: Some(vec![1, 2, 3]),
            color_mask_png: Some(vec![4, 5, 6, 7]),
            runtime_textures: [("_ColorMask".into(), [1, 0, 0, 0, 11])].into(),
            ..Default::default()
        };
        for role in ["hair_b", "accessory"] {
            let part = SessionPart::from_mesh(role, &mesh, "opaque", true);
            assert_eq!(part.shader_kind, 1);
            let restored = bincode::deserialize::<PartBlob>(
                &bincode::serialize(&PartBlob::from_part(&part)).unwrap()
            ).unwrap().into_part();
            let draw = restored.item_draw.unwrap();
            assert_eq!(draw.color_count, 3);
            assert_eq!(draw.color_mask, mesh.color_mask_png);
            assert_eq!(draw.colors[0], [0.99, 0.92, 0.66, 1.0]);
            assert_eq!(draw.colors[1], [0.7843137, 0.7843137, 0.7843137, 1.0]);
            assert_eq!(draw.colors[2], [0.5, 0.5, 0.5, 1.0]);
            assert_eq!(restored.runtime_textures["_ColorMask"], [1, 0, 0, 0, 11]);
            assert_eq!(restored.png, mesh.texture_png);
            assert_eq!(restored.shadow_extend, 0.5);
            assert_eq!(restored.spec_height, 0.85);
        }
        for shader in ["Koikano/hair_main_sun", "Koikano/hair_main_sun_front"] {
            let mut sun = mesh.clone();
            sun.mat.as_mut().unwrap().shader = shader.into();
            sun.mat.as_mut().unwrap().keywords = vec!["_REVERSECOLOR01_ON".into()];
            sun.mat.as_mut().unwrap().floats.insert("_Color2onoff".into(),0.0);
            let part=SessionPart::from_mesh("accessory", &sun, "masked", true);
            assert_eq!(part.shader_kind,10);
            let restored=bincode::deserialize::<PartBlob>(&bincode::serialize(&PartBlob::from_part(&part)).unwrap()).unwrap().into_part();
            assert_eq!(restored.item_draw.as_ref().unwrap().color_mask,sun.color_mask_png);
            assert_eq!(restored.png,sun.texture_png);
            let source=restored.source_material.unwrap();
            assert_eq!(source.keywords,vec!["_REVERSECOLOR01_ON"]);
            assert_eq!(source.float("_Color2onoff"),Some(0.0));
        }
        let mut front = mesh.clone();
        front.mat.as_mut().unwrap().shader = "Shader Forge/main_hair_front".into();
        assert_eq!(SessionPart::from_mesh("hair_f", &front, "alpha", true).spec_height, 0.985);
    }

    #[test]
    fn source_visibility_cache_retains_inactive_mouth_targets() {
        let mesh = ExtractedMesh { name: "custom_canine_mesh".into(),
            positions: vec![[1.0, 2.0, 3.0]], ..Default::default() };
        let mut part = SessionPart::from_mesh("head", &mesh, "opaque", true);
        part.mouth_patterns = vec![(0, 1)];
        part.blend_shapes = vec![(std::ffi::CString::new("mod.closed").unwrap(), vec![(0, [0.0; 3])]),
            (std::ffi::CString::new("mod.open").unwrap(), vec![(0, [0.0, 0.1, 0.0])])];
        for visible in [false, true] {
            part.render_visible = visible;
            let bytes = bincode::serialize(&PartBlob::from_part(&part)).unwrap();
            let restored = bincode::deserialize::<PartBlob>(&bytes).unwrap().into_part();
            assert_eq!(restored.render_visible, visible);
            assert_eq!(restored.positions, part.positions);
            assert_eq!(restored.mouth_patterns, part.mouth_patterns);
            assert_eq!(restored.blend_shapes, part.blend_shapes);
        }
    }

    #[test]
    fn skin_normal_detail_survives_part_cache() {
        let mesh = ExtractedMesh::default();
        let mut part = SessionPart::from_mesh("body", &mesh, "opaque", true);
        part.normal_detail = Some(vec![11, 22, 33, 44]);
        part.normal_detail_st = [0.8, 0.9, 0.1, 0.2];
        let restored = PartBlob::from_part(&part).into_part();
        assert_eq!(restored.normal_detail, part.normal_detail);
        assert_eq!(restored.normal_detail_st, part.normal_detail_st);
    }

    #[test]
    fn normal_texture_uses_forge_camera_light_or_authored_tangents() {
        let mut mesh = ExtractedMesh::default();
        mesh.normal_map_png = Some(vec![1, 2, 3]);
        mesh.source_tangents = Some(false);
        assert!(SessionPart::from_mesh("clothes_top", &mesh, "opaque", true).normal_map.is_none());
        mesh.mat = Some(crate::unity::MeshMaterial {
            shader: "Shader Forge/main_opaque".into(),
            ..Default::default()
        });
        assert_eq!(SessionPart::from_mesh("clothes_top", &mesh, "opaque", true).normal_map, Some(vec![1, 2, 3]));
        mesh.mat = None;
        mesh.source_tangents = Some(true);
        assert!(SessionPart::from_mesh("clothes_top", &mesh, "opaque", true).normal_map.is_some());
    }

    #[test]
    fn hair_shader_line_color_default_is_used_only_when_unserialized() {
        let mut mesh = ExtractedMesh {
            mat: Some(crate::unity::MeshMaterial {
                shader: "Shader Forge/main_hair".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        assert_eq!(SessionPart::from_mesh("accessory", &mesh, "masked", true).line_color,
            [0.5, 0.5, 0.5, 1.0]);
        mesh.mat.as_mut().unwrap().shader = "Shader Forge/main_hair_front".into();
        assert_eq!(SessionPart::from_mesh("accessory", &mesh, "masked", true).line_color,
            [0.5, 0.5, 0.5, 1.0]);
        mesh.mat.as_mut().unwrap().colors.insert("_LineColor".into(), [0.6, 0.4, 0.3, 1.0]);
        assert_eq!(SessionPart::from_mesh("accessory", &mesh, "masked", true).line_color,
            [0.6, 0.4, 0.3, 1.0]);
        mesh.mat.as_mut().unwrap().colors.clear();
        mesh.mat.as_mut().unwrap().shader = "Shader Forge/main_item_studio_alpha".into();
        assert_eq!(SessionPart::from_mesh("accessory", &mesh, "translucent", true).line_color,
            [0.0, 0.0, 0.0, 1.0]);
    }

    /// C087 (2026-12-01): Material Editor gave the qipao main_item_studio_alpha (ZWrite On, queue 3000) over a record of
    /// its old shader; the renderer saw no depth write and her garter stockings (queue 3060) drew over the dress. The
    /// swapped material takes the new shader's state from the library's shader_states.json; its own shader's record and
    /// a material of another shader keep theirs.
    #[test]
    fn swapped_shader_takes_its_state_from_the_library() {
        let lib = crate::test_support::library();
        if !lib.join("shader_states.json").is_file() { eprintln!("skip: no shader_states.json in {}", lib.display()); return; }
        let studio_alpha = "Shader Forge/main_item_studio_alpha";
        let old_key = crate::unity::shader_state_key("Koikano/main_clothes_opaque") as f32;
        let mut material = crate::unity::MeshMaterial { shader: studio_alpha.into(), ..Default::default() };
        material.floats.insert("_OKShaderState".into(), old_key);
        material.floats.insert("_OKShaderCull".into(), 0.0);
        let mesh = ExtractedMesh { mat: Some(material.clone()), ..Default::default() };
        let part = SessionPart::from_mesh("clothes_top", &mesh, "translucent", true);
        let mat = part.source_material.as_ref().unwrap();
        assert_eq!(mat.float("_OKShaderState"), Some(crate::unity::shader_state_key(studio_alpha) as f32));
        assert_eq!(mat.float("_OKShaderZWrite"), Some(1.0));
        assert_eq!(mat.float("_OKShaderCull"), Some(2.0));
        // No record at all (C087's OK card): the same.
        material.floats.clear();
        let mesh = ExtractedMesh { mat: Some(material.clone()), ..Default::default() };
        let part = SessionPart::from_mesh("clothes_top", &mesh, "translucent", true);
        assert_eq!(part.source_material.as_ref().unwrap().float("_OKShaderZWrite"), Some(1.0));
        // Another shader keeps what it has: its outline and cull are not this fix's to change.
        material.shader = "Koikano/main_clothes_alpha".into();
        let mesh = ExtractedMesh { mat: Some(material), ..Default::default() };
        let part = SessionPart::from_mesh("clothes_top", &mesh, "translucent", true);
        assert_eq!(part.source_material.as_ref().unwrap().float("_OKShaderZWrite"), None);
    }

    #[test]
    fn authored_hair_alpha_mask_and_uv_transform_reach_session() {
        let mut material = crate::unity::MeshMaterial {
            shader: "Shader Forge/main_hair".into(),
            ..Default::default()
        };
        material.floats.insert("_AlphaMask_ST_x".into(), 0.75);
        material.floats.insert("_AlphaMask_ST_w".into(), -0.125);
        let mesh = ExtractedMesh {
            mat: Some(material),
            alpha_mask_png: Some(vec![137, 80, 78, 71]),
            ..Default::default()
        };
        let part = SessionPart::from_mesh("accessory", &mesh, "masked", true);
        assert_eq!(part.alpha_mask.as_deref(), Some(&[137, 80, 78, 71][..]));
        assert_eq!(part.alpha_mask_st, [0.75, 1.0, 0.0, -0.125]);
    }

    #[test]
    fn shader_family_comes_from_material_even_for_accessories() {
        let mut mesh = ExtractedMesh::default();
        mesh.name = "44_mesh".into();
        mesh.mat = Some(crate::unity::MeshMaterial {
            shader: "Shader Forge/main_hair".into(),
            ..Default::default()
        });
        assert_eq!(SessionPart::from_mesh("accessory", &mesh, "masked", true).shader_kind, 1);
        mesh.mat.as_mut().unwrap().shader = "Shader Forge/main_opaque".into();
        assert_eq!(SessionPart::from_mesh("clothes_bot", &mesh, "masked", true).shader_kind, 2);
        mesh.mat.as_mut().unwrap().shader.clear();
        mesh.mat.as_mut().unwrap().keywords = vec!["_COLORMASKUSE_COLOROFF".into()];
        assert_eq!(SessionPart::from_mesh("clothes_bot", &mesh, "opaque", true).shader_kind, 3);
        mesh.mat.as_mut().unwrap().tex_slots.push(("_Texture3".into(), "paint".into()));
        assert_eq!(SessionPart::from_mesh("clothes_top", &mesh, "masked", true).shader_kind, 2);
        mesh.mat.as_mut().unwrap().tex_slots.clear();
        mesh.mat.as_mut().unwrap().name = "mf_m_primmaterial".into();
        assert_eq!(SessionPart::from_mesh("accessory", &mesh, "translucent", true).shader_kind, 4);
        mesh.mat.as_mut().unwrap().shader = "Shader Forge/main_item".into();
        assert_eq!(SessionPart::from_mesh("accessory", &mesh, "masked", true).shader_kind, 8);
        mesh.mat.as_mut().unwrap().shader = "Koikano/main_skin".into();
        assert_eq!(SessionPart::from_mesh("body", &mesh, "opaque", true).shader_kind, 5);
        mesh.mat.as_mut().unwrap().shader = "Shader Forge/main_skin".into();
        assert_eq!(SessionPart::from_mesh("head", &mesh, "opaque", true).shader_kind, 7);
        mesh.mat.as_mut().unwrap().shader.clear();
        mesh.name = "cf_O_face".into();
        mesh.mat.as_mut().unwrap().name = "cf_m_face_00".into();
        mesh.mat.as_mut().unwrap().floats.insert("_rimV".into(), 0.4);
        mesh.mat.as_mut().unwrap().floats.insert("_rimpower".into(), 0.1);
        assert_eq!(SessionPart::from_mesh("head", &mesh, "opaque", true).shader_kind, 7);
        mesh.mat.as_mut().unwrap().floats.insert("_FaceNormalG".into(), 0.4);
        assert_eq!(SessionPart::from_mesh("head", &mesh, "opaque", true).shader_kind, 5);
        mesh.mat.as_mut().unwrap().floats.remove("_FaceNormalG");
        assert_eq!(SessionPart::from_mesh("body", &mesh, "opaque", true).shader_kind, 5);
        mesh.mat.as_mut().unwrap().floats.clear();
        assert_eq!(SessionPart::from_mesh("body", &mesh, "opaque", true).shader_kind, 5);
        assert_eq!(SessionPart::from_mesh("head", &mesh, "opaque", true).shader_kind, 5);
        mesh.name = "cf_O_eyeline".into();
        assert_eq!(SessionPart::from_mesh("head", &mesh, "opaque", true).shader_kind, 0);
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn accessory_prefab_renderer_order_and_skeleton_are_stable() {
        let Ok(index) = crate::gamefs::read_to_string(crate::test_support::game_path(r"\mods\.ok_guid_index.txt")) else {
            return;
        };
        let Some(path) = index.lines().find_map(|line| line.strip_prefix("aa001\t")) else {
            return;
        };
        let bytes = crate::mods::zipmod_one_unity3d(std::path::Path::new(path), "chara/aa1_acc_hair_f.unity3d")
            .expect("hair bundle").1;
        let mut first_move = None;
        let mut first_order = None;
        let mut first_skel = None;
        for _ in 0..4 {
            crate::unity::clear_bundle_cache();
            let parsed = crate::unity::parse_bundle_cached(bytes.clone());
            let (meshes, skel) = parsed.meshes_for_maindata_including_disabled("f_08L");
            let mesh = meshes.iter().find(|m| m.name == "AS01_O_kami_05F_0.001").expect("hair mesh");
            let order: Vec<_> = meshes.iter().map(|m| (
                m.path_id,
                m.renderer_ids.clone(),
                m.renderer_names.clone(),
                m.mat.as_ref().map(|mat| (mat.name.clone(), mat.shader.clone(), mat.color("_LineColor"))),
            )).collect();
            let skel_id = skel.as_ref().map(|s| s.source_mesh).expect("skinned renderer");
            if let Some(prior) = first_move {
                assert_eq!(prior, mesh.move_nodes, "N_move transform changes across parse");
            } else {
                first_move = Some(mesh.move_nodes);
            }
            if let Some(prior) = &first_order {
                assert_eq!(prior, &order, "prefab mesh order changes across parse");
            } else {
                first_order = Some(order);
            }
            if let Some(prior) = first_skel {
                assert_eq!(prior, skel_id, "prefab skeleton changes across parse");
            } else {
                first_skel = Some(skel_id);
            }
        }
    }


    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn session_open_body_head_and_height_moves() {
        let game = crate::test_support::game_path(r"");
        if !game.join("abdata").ok_is_dir() {
            return;
        }
        let card =
            crate::test_support::game_path(r"\UserData\chara\female\KK_091207.png");
        if !card.ok_is_file() {
            return;
        }
        let mut s = open(&game, Some(&card), 0).expect("session open");
        assert!(
            s.parts.iter().any(|p| p.role == "body"),
            "missing body part roles={:?}",
            s.parts.iter().map(|p| p.role.as_str()).collect::<Vec<_>>()
        );
        assert!(s.parts.iter().any(|p| p.role == "head"));
        let body = s.parts.iter().find(|p| p.role == "body").unwrap();
        assert!(
            body.positions.len() > 6000,
            "body verts {}",
            body.positions.len()
        );
        let y0 = body
            .positions
            .iter()
            .fold(f32::MIN, |m, p| m.max(p[1]));
        let mut body_shape = s.shape_body.clone();
        if body_shape.is_empty() {
            body_shape.resize(32, 0.5);
        }
        body_shape[0] = 1.0;
        let face = s.shape_face.clone();
        s.apply_shape(&body_shape, &face);
        s.skin_all();
        let body = s.parts.iter().find(|p| p.role == "body").unwrap();
        let y1 = body
            .positions
            .iter()
            .fold(f32::MIN, |m, p| m.max(p[1]));
        eprintln!("session height maxY {y0:.3} -> {y1:.3}");
        assert!(
            (y1 - y0).abs() > 0.01,
            "height slider did not move mesh y {y0} vs {y1}"
        );
    }

    #[test]
    #[ignore = "manual real-card check of scene-dependent Animator post-corrections"]
    fn game_scene_mode_rewrites_arm_and_hand_after_animation() {
        let game = crate::test_support::game_path(r"");
        let card = game.join(r"UserData\chara\female\[Card] March_7th_keiyuu.png");
        if !card.ok_is_file() { return; }
        let mut s = open(&game, Some(&card), 0).expect("session open");
        let body = s.shape_body.clone();
        let face = s.shape_face.clone();
        s.apply_shape(&body, &face);
        let scale = |s: &OkSession, name: &str| {
            s.body_skel.as_ref().unwrap().tfs.values()
                .find(|tf| tf.name == name).unwrap().scale
        };
        s.anim_clip = "GSit_00".into();
        s.anim_scene_mode = 0;
        s.apply_anim_time(0.25);
        let maker_arm = scale(&s, "cf_j_forearm01_L");
        let maker_hand = scale(&s, "cf_j_hand_L");
        s.anim_scene_mode = 3;
        s.apply_anim_time(0.25);
        let h_arm = scale(&s, "cf_j_forearm01_L");
        let h_hand = scale(&s, "cf_j_hand_L");
        assert!((maker_arm[0] / h_arm[0] - 0.92).abs() < 0.005,
            "maker_arm={maker_arm:?} h_arm={h_arm:?}");
        for axis in 1..3 {
            assert!((maker_hand[axis] / h_hand[axis] - 0.9).abs() < 0.005,
                "maker_hand={maker_hand:?} h_hand={h_hand:?}");
        }
        s.anim_clip = "f_aruki_00_00_01".into();
        s.anim_scene_mode = 0;
        s.apply_anim_time(0.25);
        let normal_arm = scale(&s, "cf_j_forearm01_L");
        let normal_hand = scale(&s, "cf_j_hand_L");
        assert!((normal_arm[0] / h_arm[0] - 1.0).abs() < 0.005,
            "normal_arm={normal_arm:?} h_arm={h_arm:?}");
        for axis in 1..3 {
            assert!((normal_hand[axis] / h_hand[axis] - 0.9).abs() < 0.005,
                "normal_hand={normal_hand:?} h_hand={h_hand:?}");
        }
    }

    #[test]
    #[ignore = "manual K091 necklace attachment audit against card and prefab"]
    fn k091_necklace_attachment_audit() {
        let game = crate::test_support::game_path(r"");
        let card = game.join(r"UserData\chara\female\KK_091207.png");
        if !card.ok_is_file() { return; }
        let info = crate::card::parse_card_outfit(&card, 0).expect("card parse");
        eprintln!("NECK CARD slot19={:?}", info.accessory.get(19).map(|p| (p.type_id, p.id, p.parent_key.as_str(), p.no_shake)));
        let mut s = open(&game, Some(&card), 0).expect("session open");
        let dynamic_neck_parts: Vec<&str> = s.parts.iter()
            .filter(|p| p.name.contains("necklace") || p.name.contains("neck_star"))
            .filter(|p| p.runtime_accessory.is_some())
            .map(|p| p.name.as_str()).collect();
        assert_eq!(dynamic_neck_parts.len(), 2, "both necklace renderers need runtime skinning");
        eprintln!("NECK RUNTIME {dynamic_neck_parts:?}");
        let baked_neutral: Vec<_> = s.parts.iter()
            .filter(|p| p.runtime_accessory.is_some())
            .map(|p| (p.name.clone(), p.positions.clone(),
                p.runtime_accessory.as_ref().unwrap().parent_key.clone(),
                crate::bone_world(s.body_skel.as_ref(), s.head_skel.as_ref(),
                    &p.runtime_accessory.as_ref().unwrap().parent_key).unwrap())).collect();
        s.apply_shape(&s.shape_body.clone(), &s.shape_face.clone());
        for (name, baked, parent_key, anchor_before) in &baked_neutral {
            let current = &s.parts.iter().find(|p| &p.name == name).unwrap().positions;
            assert_eq!(baked.len(), current.len(), "{name}");
            let anchor_after = crate::bone_world(s.body_skel.as_ref(), s.head_skel.as_ref(), parent_key).unwrap();
            let anchor_delta = crate::pose::mat_mul_pub(&anchor_after,
                &crate::pose::mat_inv_pub(anchor_before));
            let max_delta = baked.iter().zip(current).map(|(a, b)| {
                ((a[0]-b[0]).powi(2) + (a[1]-b[1]).powi(2)
                    + (a[2]-b[2]).powi(2)).sqrt()
            }).fold(0.0f32, f32::max);
            let max_local = baked.iter().zip(current).map(|(a, b)| {
                let pa = [anchor_delta[0][0]*a[0]+anchor_delta[0][1]*a[1]+anchor_delta[0][2]*a[2]+anchor_delta[0][3],
                    anchor_delta[1][0]*a[0]+anchor_delta[1][1]*a[1]+anchor_delta[1][2]*a[2]+anchor_delta[1][3],
                    anchor_delta[2][0]*a[0]+anchor_delta[2][1]*a[1]+anchor_delta[2][2]*a[2]+anchor_delta[2][3]];
                ((pa[0]-b[0]).powi(2)+(pa[1]-b[1]).powi(2)+(pa[2]-b[2]).powi(2)).sqrt()
            }).fold(0.0f32, f32::max);
            eprintln!("NECK NEUTRAL {name} max_bake_delta_m={max_delta:.6} max_after_anchor_m={max_local:.6}");
            assert!(max_local < 0.01, "{name}: neutral local drift {max_local} m");
        }
        let neutral = s.parts.iter().find(|p| p.name == "on_star_necklace_base").unwrap()
            .positions.clone();
        let anchor0 = s.body_skel.as_ref().unwrap().world_tf("a_n_neck").unwrap();
        for t in [0.0f32, 0.25, 0.75] {
            if t > 0.0 {
                s.anim_clip = "f_aruki_00_00_01".into();
                let mut step = if t == 0.25 { 0.0 } else { 0.25 };
                while step < t {
                    step = (step + 1.0 / 60.0).min(t);
                    s.apply_anim_time(step);
                }
            }
            if let Some(sk) = &s.body_skel {
                for name in ["a_n_neck", "cf_j_head", "cf_j_neck", "cf_s_head", "cf_j_spine03"] {
                    let tf = sk.tfs.iter().find(|(_, tf)| tf.name == name);
                    eprintln!("NECK BONE t={t} {name} local={:?} parent={:?} world={:?}",
                        tf.map(|(_, tf)| (tf.pos, tf.rot, tf.scale)),
                        tf.and_then(|(_, tf)| tf.parent).and_then(|id| sk.tfs.get(&id)).map(|tf| tf.name.as_str()),
                        sk.world_tf(name).map(|m| crate::pose::mat_pos(&m)));
                }
            }
        }
        let moved = s.parts.iter().find(|p| p.name == "on_star_necklace_base").unwrap();
        let anchor1 = s.body_skel.as_ref().unwrap().world_tf("a_n_neck").unwrap();
        let delta = crate::pose::mat_mul_pub(&anchor1, &crate::pose::mat_inv_pub(&anchor0));
        let max_nonrigid = neutral.iter().zip(&moved.positions).map(|(before, after)| {
            let rigid = [
                delta[0][0]*before[0] + delta[0][1]*before[1] + delta[0][2]*before[2] + delta[0][3],
                delta[1][0]*before[0] + delta[1][1]*before[1] + delta[1][2]*before[2] + delta[1][3],
                delta[2][0]*before[0] + delta[2][1]*before[1] + delta[2][2]*before[2] + delta[2][3],
            ];
            ((rigid[0]-after[0]).powi(2) + (rigid[1]-after[1]).powi(2)
                + (rigid[2]-after[2]).powi(2)).sqrt()
        }).fold(0.0f32, f32::max);
        eprintln!("NECK RUNTIME max_nonrigid_m={max_nonrigid:.6}");
        assert!(max_nonrigid > 0.0001, "animated necklace must not collapse to rigid follow");
        for part in &s.parts {
            let name = part.name.to_ascii_lowercase();
            if !name.contains("neck") && !name.contains("star") { continue; }
            let mut weighted = std::collections::HashMap::<u16, usize>::new();
            for (ids, weights) in part.bone_idx.iter().zip(&part.weights) {
                for i in 0..4 {
                    if weights[i] > 0.001 { *weighted.entry(ids[i]).or_default() += 1; }
                }
            }
            eprintln!("NECK PART {} role={} kind={} parent={:?} follow={:?} verts={} weighted={:?} bindposes={}",
                part.name, part.role, part.skel_kind, part.parent_bone, part.rigid_follow_bone,
                part.positions.len(), weighted, part.bind_poses.len());
        }
    }

    #[test]
    #[ignore = "manual real-card frame clock regression; owns process environment"]
    fn runtime_hair_frame_clock_is_independent_of_clip_time() {
        for key in ["OK_GPU_SKIN", "OK_SKELMESH", "OK_NOPOSE", "OK_UE_ANIM"] {
            std::env::set_var(key, "1");
        }
        let game = crate::test_support::game_path(r"");
        let card = game.join(r"UserData\chara\female\KK_384283.png");
        assert!(card.ok_is_file(), "real-card clock regression requires K384");
        let mut source = open(&game, Some(&card), 0).expect("session open");
        source.apply_shape(&source.shape_body.clone(), &source.shape_face.clone());
        let bytes = source.to_cache_bytes().unwrap();
        let mut sessions: Vec<_> = (0..5).map(|_| {
            let mut s = OkSession::from_cache_bytes(&bytes).unwrap();
            s.anim_time = 0.0;
            s.apply_shape(&s.shape_body.clone(), &s.shape_face.clone());
            s
        }).collect();
        let head_id = source.body_shaped.as_ref().unwrap().tfs.iter()
            .find(|(_, tf)| tf.name == "cf_j_head").map(|(id, _)| *id)
            .expect("animated head joint");
        let head_x = source.body_shaped.as_ref().unwrap().tfs[&head_id].pos[0];
        let dt = 1.0 / 30.0;
        let mut max_clock_error = 0.0f32;
        let mut max_frozen_difference = 0.0f32;
        for frame in 1..=24 {
            // Apply identical external socket motion while Animator is held.
            // A 120 Hz clip loops four times per 30 Hz physical frame.
            for s in &mut sessions {
                let sk = s.body_shaped.as_mut().unwrap();
                sk.tfs.get_mut(&head_id).unwrap().pos[0] = head_x
                    + 0.04 * (frame as f32 * 0.3).sin();
                sk.rebuild_worlds();
            }
            // Reference uses the physical clock directly after sampling.
            sessions[0].apply_anim_time(0.0);
            sessions[0].update_dynamic_accessories(dt);
            // Repeated phase, multiple-loop aliasing, and backward seeking.
            for (i, sample) in [(1, 0.0), (2, (frame as f32 * dt) % (1.0 / 120.0)),
                (3, if frame % 2 == 0 { 0.1 } else { 0.4 })] {
                assert_eq!(unsafe { crate::ffi::apply_anim_frame(&mut sessions[i], sample, dt) }, 0);
            }
            sessions[4].apply_anim_time(0.0); // Deliberately frozen negative control.
            let mut dynamic_parts = 0;
            for (index, expected) in sessions[0].parts.iter().enumerate() {
                if expected.runtime_accessory.is_none() { continue; }
                dynamic_parts += 1;
                for i in 1..=4 {
                    let actual = &sessions[i].parts[index].positions;
                    assert_eq!(actual.len(), expected.positions.len());
                    let error = actual.iter().zip(&expected.positions).flat_map(|(a, b)|
                        (0..3).map(move |axis| (a[axis] - b[axis]).abs()))
                        .fold(0.0f32, f32::max);
                    if i == 4 { max_frozen_difference = max_frozen_difference.max(error); }
                    else { max_clock_error = max_clock_error.max(error); }
                }
            }
            assert!(dynamic_parts >= 9, "test must exercise K384 runtime hair");
        }
        eprintln!("frame clock: sample-dependent error={max_clock_error:.7} m, frozen control={max_frozen_difference:.7} m");
        assert!(max_frozen_difference > 0.001, "socket motion must excite hair physics");
        assert!(max_clock_error < 1e-6, "clip time changed the physical frame clock");
    }

    #[test]
    #[ignore = "manual K091 bent-elbow CPU/GPU palette diagnostic; owns environment"]
    fn k091_controller_elbow_skin_diagnostic() {
        std::env::set_var("OK_GPU_SKIN", "1");
        std::env::set_var("OK_NOPOSE", "1");
        std::env::set_var("OK_SKELMESH", "1");
        std::env::remove_var("OK_UE_ANIM");
        let game = crate::test_support::game_path("");
        let card = game.join("UserData/chara/female/KK_091207.png");
        let mut s = open(&game, Some(&card), 0).expect("session open");
        s.apply_shape(&s.shape_body.clone(), &s.shape_face.clone());
        let _ = s.ensure_skel_export();
        s.anim_clip = "states:action/animator/00.unity3d|c33 / Base Layer.Main.Idle".into();
        s.apply_anim_frame(0.5, 0.0);
        std::env::remove_var("OK_SKELMESH");
        s.skin_all();
        let part_index = s.parts.iter().position(|p| p.role == "body").unwrap();
        let skel = s.body_skel.as_ref().unwrap();
        let mut bones = Vec::new();
        for (id, tf) in &skel.tfs {
            if tf.name.contains("forearm") || tf.name.contains("elbo") || tf.name.contains("arm00") {
                bones.push(serde_json::json!({ "id": id, "tf": tf,
                    "parent_name": tf.parent.and_then(|p| skel.tfs.get(&p)).map(|p| &p.name),
                    "world": crate::pose::world_of_id(*id, &skel.tfs) }));
            }
        }
        let ex = s.skel_export.as_ref().unwrap();
        let worlds = |posed: bool| {
            let tfs: HashMap<i64, crate::pose::Tf> = ex.bones.iter().enumerate().map(|(i, b)| {
                let (pos, rot, scale) = if posed { (b.pose_pos, b.pose_rot, b.pose_scl) }
                    else { (b.rest_pos, b.rest_rot, b.rest_scl) };
                (i as i64 + 1, crate::pose::Tf { sibling_index: None, name: b.name.clone(),
                    parent: (b.parent >= 0).then_some(b.parent as i64 + 1), pos, rot, scale })
            }).collect();
            (0..ex.bones.len()).map(|i| crate::pose::world_of_id(i as i64 + 1, &tfs)).collect::<Vec<_>>()
        };
        let body = &s.parts[part_index];
        let gpu = crate::skel_export::deform_from_ref(&ex.part_rest[part_index], &body.weights,
            &ex.part_bone_idx[part_index], &worlds(true), &worlds(false));
        let error = body.positions.iter().zip(&gpu).map(|(a, b)|
            ((a[0]-b[0]).powi(2)+(a[1]-b[1]).powi(2)+(a[2]-b[2]).powi(2)).sqrt())
            .fold(0.0f32, f32::max);
        eprintln!("K091 bent elbow CPU/GPU max difference {error:.7} m");
        let all_bones: Vec<_> = skel.tfs.iter().map(|(id, tf)| serde_json::json!({
            "id": id, "tf": tf, "parent_name": tf.parent.and_then(|p| skel.tfs.get(&p)).map(|p| &p.name)
        })).collect();
        let value = serde_json::json!({ "bones": bones, "all_bones": all_bones, "cpu": body.positions,
            "gpu": gpu, "triangles": body.indices, "max_cpu_gpu": error });
        std::fs::write("../../Saved/Logs/K091ControllerElbowScene.json", serde_json::to_vec(&value).unwrap()).unwrap();
        // Shared-palette reconstruction differs slightly from each SMR's
        // authored bind matrices. Keep a sub-millimetre spatial gate.
        assert!(error < 2e-4, "GPU reference palette differs from CPU skin: {error} m");
        let mut variants = serde_json::Map::new();
        for preset in ["none", "studio_default", "studio_full"] {
            let mut sk = s.body_shaped.clone().unwrap();
            crate::anim::apply_clip_at(&game, &mut sk, &s.anim_clip, 0.5);
            crate::shape::apply_body_shape_always(&mut sk, s.body_shaped.as_ref().unwrap());
            crate::pose::apply_scene_limb_size_corrections(&mut sk, false, true);
            if preset == "studio_default" {
                crate::pose::apply_expression_bone_bust(&mut sk);
                crate::pose::apply_expression_bone_acs_null(&mut sk);
            }
            if preset == "studio_full" { crate::pose::apply_expression_bone(&mut sk); }
            let names: Vec<String> = s.abm.iter().map(|b| b.name.clone()).collect();
            let base = crate::pose::capture_baseline(&sk, &names);
            crate::pose::apply_abm(&mut sk, &s.abm, 0, &base);
            s.body_skel = Some(sk);
            s.skin_all();
            let tfs = &s.body_skel.as_ref().unwrap().tfs;
            variants.insert(preset.to_string(), serde_json::json!({ "positions": s.parts[part_index].positions,
                "bones": tfs.values().collect::<Vec<_>>() }));
        }
        std::fs::write("../../Saved/Logs/K091ControllerElbowSceneVariants.json", serde_json::to_vec(&variants).unwrap()).unwrap();
    }

    #[test]
    #[ignore = "real KKS mod cards, body physics and cache; owns process environment"]
    fn runtime_body_ver02_mod_cards_and_cache() {
        for key in ["OK_GPU_SKIN", "OK_SKELMESH", "OK_NOPOSE"] { std::env::set_var(key, "1"); }
        for key in ["OK_UE_ANIM", "OK_NODB", "OK_POSE"] { std::env::remove_var(key); }
        let game = crate::test_support::game_path("");
        for card_name in ["KK_091207.png", "KK_384283.png"] {
            let card = game.join("UserData/chara/female").join(card_name);
            let mut s = open(&game, Some(&card), 0).unwrap();
            assert_eq!(s.body_dynamics.len(), 4);
            if card_name == "KK_091207.png" {
                assert!((s.bust_softness - 0.85).abs() < 1e-6);
                assert_eq!(s.bust_weight, 0.0);
            }
            s.anim_clip = "states:action/animator/00.unity3d|c33 / Base Layer.Main.Idle".into();
            s.anim_time = 0.5;
            s.apply_shape(&s.shape_body.clone(), &s.shape_face.clone());
            let _ = s.ensure_skel_export();
            for frame in 0..30 { s.apply_anim_frame(frame as f32 / 60.0, 1.0 / 60.0); }
            assert!(s.body_dynamic_runtime.is_some());
            let sk = s.body_skel.as_ref().unwrap();
            let ex = s.skel_export.as_ref().unwrap();
            for name in ["cf_j_siri_L", "cf_j_siri_R", "cf_j_bust02_L", "cf_j_bust02_R"] {
                let tf = sk.tfs.values().find(|tf| tf.name == name).unwrap();
                assert!(tf.pos.iter().chain(tf.rot.iter()).chain(tf.scale.iter()).all(|v| v.is_finite()));
                let exported = ex.bones.iter().find(|b| b.name == name).unwrap();
                for i in 0..3 { assert!((exported.pose_pos[i] - tf.pos[i]).abs() < 1e-6,
                    "GPU palette refreshed before body physics: {name}"); }
            }
            let blob = s.to_cache_bytes().unwrap();
            let mut restored = OkSession::from_cache_bytes(&blob).unwrap();
            assert_eq!(restored.body_dynamics.len(), 4);
            assert_eq!(restored.bust_softness, s.bust_softness);
            assert_eq!(restored.bust_weight, s.bust_weight);
            assert_eq!(restored.collider_overrides, s.collider_overrides);
            assert!(restored.body_dynamic_runtime.is_none(), "particle history is not a disk cache pose");
            restored.anim_clip = s.anim_clip.clone();
            restored.apply_shape(&restored.shape_body.clone(), &restored.shape_face.clone());
            restored.apply_anim_frame(0.5, 1.0 / 60.0);
            for mode in [4, 2] {
                restored.anim_scene_mode = mode;
                restored.apply_anim_frame(0.5, 1.0 / 60.0);
                assert_eq!(restored.body_dynamic_runtime.as_ref().unwrap().collider_flags(),
                    Some(restored.collider_settings.resolve(mode == 4, restored.collider_overrides)),
                    "scene changes must update collider policy after cache reload");
            }
            eprintln!("Ver02 mod card {card_name}: 4 components, softness={}, weight={}, live GPU palette and cache pass", s.bust_softness, s.bust_weight);
        }
    }

    #[test]
    #[ignore = "real native hair, mod cards and shared cloth physics; owns process environment"]
    fn ordinary_runtime_cards_and_cache() {
        for key in ["OK_GPU_SKIN", "OK_SKELMESH", "OK_NOPOSE"] { std::env::set_var(key, "1"); }
        for key in ["OK_UE_ANIM", "OK_NODB", "OK_POSE"] { std::env::remove_var(key); }
        let game = crate::test_support::game_path("");
        let mut total_cloth = 0; let mut total_hair = 0;
        for name in ["[Card] March_7th_keiyuu.png", "Alice_keiyuu.png", "Hayase_yuuka_keiyuu_V1_02 For KKS.png", "KK_091207.png", "KK_384283.png"] {
            let mut s = open(&game, Some(&game.join("UserData/chara/female").join(name)), 0).unwrap();
            s.anim_scene_mode = 2;
            s.anim_clip = "states:action/animator/00.unity3d|c33 / Base Layer.Main.Idle".into();
            s.apply_shape(&s.shape_body.clone(), &s.shape_face.clone());
            let _ = s.ensure_skel_export();
            for frame in 0..30 { s.apply_anim_frame(frame as f32 / 60.0, 1.0 / 60.0); }
            let hair = s.parts.iter().filter(|p| p.role.contains("hair") && !p.role.contains("acc") && p.runtime_accessory.is_some()).count();
            let mixed = s.parts.iter().filter(|p| p.role.starts_with("clothes")
                && p.runtime_accessory.as_ref().is_some_and(|r| r.copy_weights_body)).count();
            let cloth = s.clothes_dynamics.len(); total_hair += hair; total_cloth += cloth;
            for p in s.parts.iter().filter(|p| p.runtime_accessory.is_some()) {
                assert_eq!(p.skel_kind, 4); assert!(p.rigid_follow_bone.is_none());
                assert!(p.positions.iter().flatten().all(|x| x.is_finite()));
                let runtime = p.runtime_accessory.as_ref().unwrap();
                assert!(runtime.source.smr_skel.is_some(), "keep each prefab's private rig");
            }
            if cloth > 0 {
                let body = s.body_skel.as_ref().unwrap();
                let state = &s.clothes_dynamic_runtime.as_ref().unwrap().1;
                let mut copy = body.clone(); state.copy_simulated_pose(&mut copy);
                assert!(copy.tfs.iter().all(|(id, a)| body.tfs.get(id).is_some_and(|b| a.pos == b.pos && a.rot == b.rot)));
            }
            let mut cached = OkSession::from_cache_bytes(&s.to_cache_bytes().unwrap()).unwrap();
            assert_eq!(cached.clothes_dynamics.len(), cloth); assert!(cached.clothes_dynamic_runtime.is_none());
            assert!(cached.parts.iter().filter_map(|p| p.runtime_accessory.as_ref()).all(|r| r.state.is_none()));
            cached.anim_clip = s.anim_clip.clone();
            for mode in [4, 2] {
                cached.anim_scene_mode = mode;
                cached.apply_anim_frame(0.5, 1.0 / 60.0);
                let flags = cached.collider_settings.resolve(mode == 4, cached.collider_overrides);
                assert!(cached.parts.iter().filter_map(|p| p.runtime_accessory.as_ref()).all(|r| r.collider_flags == Some(flags)));
                if cloth > 0 { assert_eq!(cached.clothes_dynamic_runtime.as_ref().unwrap().0, flags); }
            }
            eprintln!("ordinary card {name}: private hair renderers={hair}, shared cloth chains={cloth}, mixed cloth renderers={mixed}, 30 frames/cache/scene pass");
        }
        assert!(total_hair > 0 && total_cloth > 0, "regression must cover both routes");
    }

    #[test]
    #[ignore = "five actual dump cards with all hand shapes, cache and GPU palettes; owns process environment"]
    fn all_dump_cards_hand_shapes_cache_and_palette() {
        for key in ["OK_GPU_SKIN", "OK_SKELMESH", "OK_NOPOSE"] { std::env::set_var(key, "1"); }
        for key in ["OK_UE_ANIM", "OK_NODB", "OK_POSE"] { std::env::remove_var(key); }
        let game = crate::test_support::game_path("");
        for name in ["[Card] March_7th_keiyuu.png", "Alice_keiyuu.png", "Hayase_yuuka_keiyuu_V1_02 For KKS.png", "KK_091207.png", "KK_384283.png"] {
            let mut s = open(&game, Some(&game.join("UserData/chara/female").join(name)), 0).unwrap();
            assert_eq!(s.hand_shapes.count(), 24);
            s.anim_scene_mode = 4;
            s.anim_clip = "states:studio/anime/00.unity3d|walk_run / Base Layer.f_aruki_00_00_01".into();
            s.apply_anim_frame(0.4, 0.0);
            let _ = s.ensure_skel_export();
            let body = s.body_skel.as_ref().unwrap();
            let root = crate::pose::animator_root_id(body).unwrap();
            let ids = crate::pose::subtree_ids_pub(root, &body.tfs);
            let targets: Vec<_> = crate::shape::hand::TARGETS.iter().map(|name|
                *ids.iter().find(|id| body.tfs[id].name == *name).unwrap()).collect();
            let baseline: Vec<_> = targets.iter().map(|id| body.tfs[id].clone()).collect();
            for side in 0..2 {
                for pattern in 0..s.hand_shapes.count() {
                    assert!(s.set_hand_shape(side, true, pattern, 23, 0.3));
                    s.apply_anim_frame(0.4, 0.0);
                    let body = s.body_skel.as_ref().unwrap();
                    for (i, id) in targets.iter().enumerate() {
                        let tf = &body.tfs[id];
                        assert_eq!(tf.pos, baseline[i].pos); assert_eq!(tf.scale, baseline[i].scale);
                        if i / 15 != side { assert_eq!(tf.rot, baseline[i].rot, "opposite hand {name}"); }
                        assert!(tf.rot.iter().all(|v| v.is_finite()));
                        let bone = s.skel_export.as_ref().unwrap().bones.iter().find(|b| b.name == tf.name).unwrap();
                        assert!(bone.pose_rot.iter().zip(tf.rot).all(|(a,b)| (*a-b).abs() < 1e-6), "GPU hand palette {}", tf.name);
                    }
                    assert_eq!(s.anim_time, 0.4);
                }
                assert!(s.set_hand_shape(side, false, 0, 0, 0.0));
                s.apply_anim_frame(0.4, 0.0);
                for (i,id) in targets.iter().enumerate() { assert_eq!(s.body_skel.as_ref().unwrap().tfs[id].rot, baseline[i].rot); }
            }
            assert!(s.set_hand_shape(0, true, 1, 23, 0.3));
            let mut cached = OkSession::from_cache_bytes(&s.to_cache_bytes().unwrap()).unwrap();
            assert_eq!(cached.hand_shapes.count(), 24);
            cached.anim_clip = s.anim_clip.clone(); cached.anim_scene_mode = 4;
            cached.apply_anim_frame(0.4, 0.0);
            for (i,id) in targets.iter().enumerate() { assert_eq!(cached.body_skel.as_ref().unwrap().tfs[id].rot, baseline[i].rot, "cache does not persist user hand selection"); }
            assert!(cached.set_hand_shape(0, true, 1, 23, 0.3));
            s.apply_anim_frame(0.4, 0.0); cached.apply_anim_frame(0.4, 0.0);
            for id in &targets { assert_eq!(cached.body_skel.as_ref().unwrap().tfs[id].rot, s.body_skel.as_ref().unwrap().tfs[id].rot); }
            eprintln!("Hand shapes {name}: 48 selections/30 finger targets/GPU palette/disable/cache/clock pass");
        }
    }

    #[test]
    #[ignore = "native March FBS geometry diagnostic; owns process environment"]
    fn native_mouth_geometry_fixture() {
        use std::io::Write;
        for key in ["OK_GPU_SKIN", "OK_SKELMESH", "OK_NOPOSE", "OK_UE_ANIM"] { std::env::set_var(key, "1"); }
        let game = crate::test_support::game_path("");
        let mut session = open(&game, Some(&game.join("UserData/chara/female/[Card] March_7th_keiyuu.png")), 0).unwrap();
        session.ensure_skel_export();
        let mut writer = std::io::BufWriter::new(std::fs::File::create("../../Saved/Tests/MouthShapes276/RustMouthMarch.tsv").unwrap());
        let attach = crate::head_onto_body(session.body_skel.as_ref(),session.head_skel.as_ref());
        if let Some(head) = session.head_skel.as_ref() {
            for (name, world) in head.names.iter().zip(&head.worlds) {
                let attached = crate::pose::mat_mul_pub(&attach,world);
                write!(writer,"bone_world\t{name}").unwrap();
                for row in attached { for v in row { write!(writer,"\t{v}").unwrap(); } }
                writeln!(writer).unwrap();
            }
        }
        for part in &session.parts {
            if part.mouth_patterns.is_empty() { continue; }
            writeln!(writer, "target\t{}\t{}", part.name, part.positions.len()).unwrap();
            for pattern in [0usize,8] { for percent in [0,80,61,100] {
                let mut vertices = part.positions.clone();
                let pair = part.mouth_patterns[pattern];
                for (channel, weight) in [(part.mouth_patterns[0].0, -1.0f32),
                    (pair.0, (100-percent) as f32/100.0), (pair.1,percent as f32/100.0)] {
                    if channel < 0 { continue; }
                    let indices = &part.morph_idx[channel as usize];
                    let deltas = &part.morph_dxyz[channel as usize];
                    for (i, &vertex) in indices.iter().enumerate() {
                        for axis in 0..3 { vertices[vertex as usize][axis] += deltas[i*3+axis]*weight; }
                    }
                }
                for (index, v) in vertices.iter().enumerate() {
                    writeln!(writer, "vertex\t{}\t{pattern}\t{percent}\t{index}\t{}\t{}\t{}", part.name, v[0],v[1],v[2]).unwrap();
                }
            }}
        }
    }

    #[test]
    #[ignore = "manual K384 dynamic hair attachment audit"]
    fn k384_runtime_hair_attachment_audit() {
        std::env::set_var("OK_GPU_SKIN", "1");
        std::env::set_var("OK_SKELMESH", "1");
        std::env::set_var("OK_NOPOSE", "1");
        std::env::set_var("OK_UE_ANIM", "1");
        let game = crate::test_support::game_path(r"");
        let card = game.join(r"UserData\chara\female\KK_384283.png");
        if !card.ok_is_file() { return; }
        let mut s = open(&game, Some(&card), 0).expect("session open");
        let baked: Vec<_> = s.parts.iter().enumerate().filter_map(|(index, p)| {
            let runtime = p.runtime_accessory.as_ref()?;
            let anchor = crate::bone_world(s.body_skel.as_ref(), s.head_skel.as_ref(),
                &runtime.parent_key)?;
            Some((index, p.name.clone(), p.positions.clone(), runtime.parent_key.clone(), anchor))
        }).collect();
        assert!(!baked.is_empty(), "K384 should exercise runtime dynamic hair");
        for (index, part) in s.parts.iter().enumerate() {
            if part.role.contains("hair") || part.role.contains("acc")
                || part.name.eq_ignore_ascii_case("cf_O_face") {
                eprintln!("K384 PART idx={index} name={} role={} follow={:?} parent={:?} kind={} runtime={}",
                    part.name, part.role, part.rigid_follow_bone, part.parent_bone,
                    part.skel_kind, part.runtime_accessory.is_some());
            }
        }
        s.apply_shape(&s.shape_body.clone(), &s.shape_face.clone());
        // The dump's OBJ/worldVertices are BakeMesh vertices transformed a
        // second time by renderer.localToWorld. Renderer.bounds is Unity's
        // actual rendered world AABB and the valid geometry reference.
        let dump_json = game.join(r"mesh_dump\KK_384283.png\outfit0-tpose\不知火 舞_0\mesh_18_cf_hair_ext_34_01.json");
        if let Ok(bytes) = crate::gamefs::read(&dump_json) {
            let dump: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            let part = s.parts.iter().find(|p| p.name == "34_mesh")
                .expect("K384 mod hair renderer");
            assert_eq!(part.positions.len(), dump["mesh"]["vertexCount"].as_u64().unwrap() as usize);
            let (preview_min, preview_max) = crate::pose::aabb(&part.positions);
            for field in ["rendererWorldBounds", "manualSkinnedWorldBounds"] {
                let point = |bound: &str| -> [f32; 3] {
                    let p = &dump[field][bound];
                    ["x", "y", "z"].map(|axis| p[axis].as_f64().unwrap() as f32)
                };
                let (actual_min, actual_max) = (point("min"), point("max"));
                let max_bound_error = (0..3).flat_map(|axis| [
                    (preview_min[axis] - actual_min[axis]).abs(),
                    (preview_max[axis] - actual_max[axis]).abs(),
                ]).fold(0.0f32, f32::max);
                eprintln!("K384 {field} preview={preview_min:?}..{preview_max:?} game={actual_min:?}..{actual_max:?} max_error_m={max_bound_error:.6}");
                assert!(max_bound_error < 0.002, "K384 rendered hair bounds differ from {field}");
            }
        }
        for (index, name, before, key, anchor_before) in &baked {
            let after = &s.parts[*index].positions;
            let anchor_after = crate::bone_world(s.body_skel.as_ref(), s.head_skel.as_ref(), key).unwrap();
            let delta = crate::pose::mat_mul_pub(&anchor_after,
                &crate::pose::mat_inv_pub(anchor_before));
            let max_local = before.iter().zip(after).map(|(a, b)| {
                let p = [delta[0][0]*a[0]+delta[0][1]*a[1]+delta[0][2]*a[2]+delta[0][3],
                    delta[1][0]*a[0]+delta[1][1]*a[1]+delta[1][2]*a[2]+delta[1][3],
                    delta[2][0]*a[0]+delta[2][1]*a[1]+delta[2][2]*a[2]+delta[2][3]];
                ((p[0]-b[0]).powi(2)+(p[1]-b[1]).powi(2)+(p[2]-b[2]).powi(2)).sqrt()
            }).fold(0.0f32, f32::max);
            eprintln!("K384 HAIR NEUTRAL idx={index} {name} parent={key} max_local_m={max_local:.6}");
        }
        std::env::remove_var("OK_UE_ANIM");
        s.anim_clip = "f_aruki_00_00_01".into();
        s.anim_time = 0.0;
        s.reset_dynamic_accessories();
        s.apply_anim_time(0.0);
        for name in ["a_n_headside", "cf_s_head", "cf_J_FaceUp_ty"] {
            let body_pos = s.body_skel.as_ref().and_then(|sk| sk.world_tf(name))
                .map(|m| crate::pose::mat_pos(&m));
            let attached_pos = crate::bone_world(s.body_skel.as_ref(), s.head_skel.as_ref(), name)
                .map(|m| crate::pose::mat_pos(&m));
            eprintln!("K384 ANCHOR start {name} body={body_pos:?} attached={attached_pos:?}");
        }
        let walk_start: Vec<_> = baked.iter().map(|(index, _, _, key, _)| {
            (s.parts[*index].positions.clone(),
                crate::bone_world(s.body_skel.as_ref(), s.head_skel.as_ref(), key).unwrap())
        }).collect();
        for frame in 1..=30 { s.apply_anim_time(frame as f32 / 60.0); }
        for name in ["a_n_headside", "cf_s_head", "cf_J_FaceUp_ty"] {
            let body_pos = s.body_skel.as_ref().and_then(|sk| sk.world_tf(name))
                .map(|m| crate::pose::mat_pos(&m));
            let attached_pos = crate::bone_world(s.body_skel.as_ref(), s.head_skel.as_ref(), name)
                .map(|m| crate::pose::mat_pos(&m));
            eprintln!("K384 ANCHOR walk {name} body={body_pos:?} attached={attached_pos:?}");
        }
        for ((index, name, _, key, _), (before, anchor_before)) in baked.iter().zip(&walk_start) {
            let part = &s.parts[*index];
            let anchor_after = crate::bone_world(s.body_skel.as_ref(), s.head_skel.as_ref(), key).unwrap();
            let delta = crate::pose::mat_mul_pub(&anchor_after,
                &crate::pose::mat_inv_pub(anchor_before));
            let max_nonrigid = before.iter().zip(&part.positions).map(|(a, b)| {
                let p = [delta[0][0]*a[0]+delta[0][1]*a[1]+delta[0][2]*a[2]+delta[0][3],
                    delta[1][0]*a[0]+delta[1][1]*a[1]+delta[1][2]*a[2]+delta[1][3],
                    delta[2][0]*a[0]+delta[2][1]*a[1]+delta[2][2]*a[2]+delta[2][3]];
                ((p[0]-b[0]).powi(2)+(p[1]-b[1]).powi(2)+(p[2]-b[2]).powi(2)).sqrt()
            }).fold(0.0f32, f32::max);
            let runtime = part.runtime_accessory.as_ref().unwrap();
            let root_bone = runtime.source.deferred_dbones.as_ref()
                .and_then(|set| set.first_root())
                .and_then(|db| runtime.source.smr_skel.as_ref()
                    .and_then(|sk| sk.tfs.get(&db)))
                .map(|tf| tf.name.clone()).unwrap_or_default();
            if !root_bone.is_empty() {
                let source_root = runtime.source.smr_skel.as_ref().unwrap()
                    .world_tf(&root_bone).unwrap();
                let state = runtime.state.as_ref().unwrap();
                let current_root = crate::pose::mat_mul_pub(&state.placement_correction(),
                    &state.skel.world_tf(&root_bone).unwrap());
                let placement = crate::pose::mat_mul_pub(&anchor_after, &runtime.local_placement);
                let expected_root = crate::pose::mat_mul_pub(&placement, &source_root);
                let anchor_error = (0..3).flat_map(|row| (0..4).map(move |col| (row, col)))
                    .map(|(row, col)| (expected_root[row][col]-current_root[row][col]).abs())
                    .fold(0.0f32, f32::max);
                let position_error = (0..3).map(|row|
                    (expected_root[row][3]-current_root[row][3]).abs())
                    .fold(0.0f32, f32::max);
                eprintln!("K384 HAIR ROOT idx={index} {name} position_error={position_error:.7} matrix_error={anchor_error:.7}");
                assert!(position_error < 0.0001, "{name}: DynamicBone root left its attachment");
            }
            let root_index = runtime.source.bone_names.iter()
                .position(|n| n.eq_ignore_ascii_case(&root_bone));
            let mut max_root = 0.0f32;
            let mut root_count = 0usize;
            if let Some(root_index) = root_index {
                for (v, (a, b)) in before.iter().zip(&part.positions).enumerate() {
                    let Some(weights) = runtime.source.weights.get(v) else { continue; };
                    let Some(ids) = runtime.source.bone_idx.get(v) else { continue; };
                    let root_weight: f32 = (0..4).filter(|&i| ids[i] as usize == root_index)
                        .map(|i| weights[i]).sum();
                    if root_weight < 0.99 { continue; }
                    let p = [delta[0][0]*a[0]+delta[0][1]*a[1]+delta[0][2]*a[2]+delta[0][3],
                        delta[1][0]*a[0]+delta[1][1]*a[1]+delta[1][2]*a[2]+delta[1][3],
                        delta[2][0]*a[0]+delta[2][1]*a[1]+delta[2][2]*a[2]+delta[2][3]];
                    max_root = max_root.max(((p[0]-b[0]).powi(2)+(p[1]-b[1]).powi(2)
                        +(p[2]-b[2]).powi(2)).sqrt());
                    root_count += 1;
                }
            }
            eprintln!("K384 HAIR WALK idx={index} {name} root={root_bone} root_verts={root_count} max_root_m={max_root:.6} max_nonrigid_m={max_nonrigid:.6}");
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn kk_091207_emits_named_face_not_eyeline() {
        let game = crate::test_support::game_path(r"");
        let card = PathBuf::from(crate::test_support::game_path(r"\UserData\chara\female\KK_091207.png"),
        );
        if !card.ok_is_file() {
            return;
        }
        std::env::set_var("OK_NOCACHE", "1");
        let sess = crate::extract_session(&game, Some(&card), 0, None).expect("session");
        let face = sess
            .parts
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case("cf_O_face"));
        let face = face.expect("cf_O_face missing");
        let n = face.png.as_ref().map(|b| b.len()).unwrap_or(0);
        eprintln!(
            "091207 face role={} png={} verts={} blend={} unlit={}",
            face.role,
            n,
            face.positions.len(),
            face.blend,
            face.unlit
        );
        assert!(face.positions.len() > 1000, "face mesh too small");
        assert!(n > 1000, "face has no texture");
        let eyeline = sess
            .parts
            .iter()
            .find(|p| p.name.eq_ignore_ascii_case("cf_O_eyeline"))
            .expect("eyeline");
        let en = eyeline.png.as_ref().map(|b| b.len()).unwrap_or(0);
        eprintln!(
            "091207 eyeline png={} verts={} blend={}",
            en,
            eyeline.positions.len(),
            eyeline.blend
        );
        assert!(
            en < 20_000,
            "eyeline has the face texture ({en} bytes)"
        );
        assert_ne!(eyeline.blend, "opaque", "eyeline must not be the face slot");
        let aabb = |p: &[[f32; 3]]| {
            let mut mn = [f32::MAX; 3];
            let mut mx = [f32::MIN; 3];
            for v in p {
                for k in 0..3 {
                    mn[k] = mn[k].min(v[k]);
                    mx[k] = mx[k].max(v[k]);
                }
            }
            (mn, mx)
        };
        for name in ["cf_O_face", "cf_Ohitomi_L", "cf_O_mayuge", "o_body_a"] {
            if let Some(p) = sess.parts.iter().find(|p| p.name.eq_ignore_ascii_case(name)) {
                let (mn, mx) = aabb(&p.positions);
                let (rn, rx) = aabb(&p.rest_positions);
                eprintln!(
                    "PLACE {name} kind={} pos y[{:.3},{:.3}] rest y[{:.3},{:.3}] pos0={:?} rest0={:?}",
                    p.skel_kind, mn[1], mx[1], rn[1], rx[1], p.positions.first(), p.rest_positions.first()
                );
            }
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn diag_march7_chinbones() {
        let zip = PathBuf::from(crate::test_support::game_path(r"\mods\Sideloader Modpack - Exclusive KKS\i\[i] Modified headmod v2.2.zipmod"),
        );
        let Some(bytes) = crate::mods::zipmod_bundle_named(&zip, "chara/modified_headmod.unity3d") else {
            eprintln!("no head bundle");
            return;
        };
        let (meshes, skel) = crate::unity::meshes_skel_for_maindata_ref(&bytes, "p_cf_head_00");
        let Some(face) = meshes.iter().find(|m| m.name.eq_ignore_ascii_case("cf_O_face")) else {
            eprintln!("no face");
            return;
        };
        eprintln!("face bones={}", face.bone_names.len());
        for n in ["cf_J_ChinLow", "cf_J_Chin_Base", "cf_J_ChinTip_Base", "cf_J_Chin_s", "cf_J_FaceLow_sx", "cf_J_FaceBase"] {
            let idx = face.bone_names.iter().position(|b| b == n);
            eprintln!("  mesh bone {n} idx={idx:?}");
        }
        if let Some(sk) = skel.as_ref() {
            for n in ["cf_J_ChinLow", "cf_J_Chin_Base", "cf_J_ChinTip_Base", "cf_J_Chin_s"] {
                eprintln!("  skel {n} = {}", sk.index_of(n).is_some());
            }
        }
        let mut wsum = [0.0f32; 6];
        let names = ["cf_J_ChinLow", "cf_J_Chin_Base", "cf_J_ChinTip_Base", "cf_J_Chin_s", "cf_J_FaceLow_sx", "cf_J_FaceBase"];
        let idxs: Vec<Option<usize>> = names.iter().map(|n| face.bone_names.iter().position(|b| b == n)).collect();
        for (bi, w) in face.bone_idx.iter().zip(face.weights.iter()) {
            for k in 0..4 {
                if let Some(slot) = idxs.iter().position(|ix| ix == &Some(bi[k] as usize)) {
                    wsum[slot] += w[k];
                }
            }
        }
        for (n, s) in names.iter().zip(wsum) {
            eprintln!("  weight {n} = {s:.1}");
        }
        let chin_s = face.bone_names.iter().position(|b| b == "cf_J_Chin_s");
        let mut low: Vec<(f32, [f32; 3], [u16; 4], [f32; 4])> = face
            .positions
            .iter()
            .zip(face.bone_idx.iter())
            .zip(face.weights.iter())
            .map(|((p, b), w)| (p[1], *p, *b, *w))
            .collect();
        low.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        for (y, p, b, w) in low.iter().take(5) {
            let bn = |i: u16| face.bone_names.get(i as usize).map(|s| s.as_str()).unwrap_or("?");
            eprintln!(
                "  low y={y:.4} p={p:?} bones={} {} {} {} w={w:?}",
                bn(b[0]), bn(b[1]), bn(b[2]), bn(b[3])
            );
        }
        if let Some(ci) = chin_s {
            let mut n = 0;
            let mut mn = [f32::MAX; 3];
            let mut mx = [f32::MIN; 3];
            for ((p, b), w) in face.positions.iter().zip(face.bone_idx.iter()).zip(face.weights.iter()) {
                let hit = (0..4).any(|k| b[k] as usize == ci && w[k] > 0.5);
                if !hit {
                    continue;
                }
                n += 1;
                for k in 0..3 {
                    mn[k] = mn[k].min(p[k]);
                    mx[k] = mx[k].max(p[k]);
                }
            }
            eprintln!("  chin_s bind verts={n} y[{:.4},{:.4}] z[{:.4},{:.4}]", mn[1], mx[1], mn[2], mx[2]);
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn diag_march7_mouth() {
        let zip = PathBuf::from(crate::test_support::game_path(r"\mods\Sideloader Modpack - Exclusive KKS\i\[i] Modified headmod v2.2.zipmod"),
        );
        let Some(bytes) = crate::mods::zipmod_bundle_named(&zip, "chara/modified_headmod.unity3d") else {
            eprintln!("no head bundle");
            return;
        };
        let (meshes, _) = crate::unity::meshes_skel_for_maindata_ref(&bytes, "p_cf_head_00");
        let Some(face) = meshes.iter().find(|m| m.name.eq_ignore_ascii_case("cf_O_face")) else {
            eprintln!("no face meshes={}", meshes.len());
            return;
        };
        eprintln!("face shapes={} verts={}", face.blend_shapes.len(), face.positions.len());
        for i in 24..40 {
            if let Some((n, d)) = face.blend_shapes.get(i) {
                let mut mx = 0.0f32;
                for (_, p) in d {
                    mx = mx.max((p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt());
                }
                eprintln!("  [{i}] {n} n={} max={mx:.4}", d.len());
            }
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn diag_march7_hairtex() {
        let zip = PathBuf::from(crate::test_support::game_path(r"\mods\KKSImportedMods\付费作者系列含mod\keiyuuK佬\mod\[Creamstar] COM3D2 Hair v5.5.zipmod"),
        );
        let Some(bytes) = crate::mods::zipmod_bundle_named(&zip, "chara/com3d2_hair_f.unity3d") else {
            eprintln!("no bundle");
            return;
        };
        for want in ["Hair_F143", "HairF", "hair_f143", "cf_m_hair_f_143"] {
            if let Some((n, png)) = crate::unity::named_png_from_bytes(bytes.clone(), &[want]) {
                eprintln!("named {want} -> {n} {}", png.len());
            }
        }
        let (meshes, _) = crate::unity::meshes_skel_for_maindata_ref(&bytes, "f143L");
        eprintln!("meshes={}", meshes.len());
        for m in meshes.iter().take(6) {
            let n = m.texture_png.as_ref().map(|b| b.len()).unwrap_or(0);
            eprintln!("mesh {} png={n} shader={}", m.name, m.mat.as_ref().map(|x| x.shader.as_str()).unwrap_or(""));
            if let Some(png) = &m.texture_png {
                let path = crate::dump_path(&format!("hf_{}.png", m.name.replace(['/', '\\', ' '], "_")));
                let _ = std::fs::write(&path, png);
            }
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn diag_march7_parts() {
        let game = crate::test_support::game_path(r"");
        let card = game.join(r"UserData\chara\female\[Card] March_7th_keiyuu.png");
        let info = crate::card::parse_card(&card).expect("card");
        eprintln!(
            "MARCH head={} white={} eye={:?} eye_c={:?} eye_sub={:?} eyeline_up={} eyeline_down={} hair={:?}",
            info.head_id, info.white_id, info.pupil_ids, info.eye_color, info.eye_sub_color, info.eyeline_up_id, info.eyeline_down_id, info.hair_ids
        );
        for (i, p) in info.hair_parts.iter().enumerate() {
            eprintln!("  hairpart {i} c={:?} start={:?} end={:?}", p.color, p.start_color, p.end_color);
        }
        for (i, a) in info.accessory.iter().enumerate() {
            if a.id == 0 {
                continue;
            }
            eprintln!(
                "  acc{i} id={} parent={} pos={:?} rot={:?} scl={:?}",
                a.id, a.parent_key, a.add_pos, a.add_rot, a.add_scale
            );
        }
        for b in info.abm.iter().filter(|b| {
            let n = b.name.to_ascii_lowercase();
            n.contains("chin") || n.contains("facelow") || n.contains("facebase")
        }) {
            let d = b.for_coord(0);
            eprintln!("  abm {} loc={} pos={:?} scl={:?} rot={:?}", b.name, b.location, d.pos, d.scale, d.rot);
        }
        for r in info.resolves.iter().filter(|r| {
            matches!(r.category_no, 100 | 101 | 102 | 121 | 122 | 123 | 407 | 408 | 412 | 413)
        }) {
            eprintln!(
                "  res cat={} slot={} local={} name={} guid={} prop={}",
                r.category_no, r.slot, r.local_slot, r.name, r.mod_id, r.property
            );
        }
        std::env::set_var("OK_NOCACHE", "1");
        std::env::set_var("OK_GPU_SKIN", "1");
        std::env::set_var("OK_SKELMESH", "1");
        std::env::set_var("OK_DIAG", "1");
        let sess = open(&game, Some(&card), 0).expect("session");
        let mut hair = 0;
        let mut acc = 0;
        let aabb = |pts: &[[f32; 3]]| {
            let mut mn = [f32::MAX; 3];
            let mut mx = [f32::MIN; 3];
            for p in pts {
                for k in 0..3 {
                    mn[k] = mn[k].min(p[k]);
                    mx[k] = mx[k].max(p[k]);
                }
            }
            (mn, mx)
        };
        for p in &sess.parts {
            let ln = p.name.to_ascii_lowercase();
            if ln == "cf_o_face" {
                let (mn, mx) = aabb(&p.positions);
                let tip = p.positions.iter().min_by(|a, b| a[1].partial_cmp(&b[1]).unwrap());
                eprintln!("FACE pos y[{:.3},{:.3}] x[{:.3},{:.3}] z[{:.3},{:.3}] kind={} tip={tip:?}", mn[1], mx[1], mn[0], mx[0], mn[2], mx[2], p.skel_kind);
                let mut obj = String::new();
                for v in &p.positions {
                    obj.push_str(&format!("v {} {} {}\n", v[0], v[1], v[2]));
                }
                let _ = std::fs::write(crate::dump_path("our_face.obj"), obj);
            }
            if p.role.contains("hair") || ln.contains("hair") || ln.contains("kami") {
                hair += 1;
                let (mn, mx) = aabb(&p.positions);
                let (rn, rx) = aabb(&p.rest_positions);
                eprintln!(
                    "HAIR role={} name={} parent={:?} kind={} pos y[{:.3},{:.3}] x[{:.3},{:.3}] rest y[{:.3},{:.3}] n={}",
                    p.role, p.name, p.parent_bone, p.skel_kind, mn[1], mx[1], mn[0], mx[0], rn[1], rx[1], p.positions.len()
                );
            } else if p.role.contains("acc") {
                acc += 1;
                if acc <= 8 {
                    eprintln!("ACC role={} name={} parent={:?}", p.role, p.name, p.parent_bone);
                }
            }
        }
        eprintln!("counts hair={hair} acc={acc} parts={}", sess.parts.len());
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn diag_emit_eye_388415() {
        let game = crate::test_support::game_path(r"");
        let card = game.join(r"UserData\chara\female\KK_388415.png");
        std::env::set_var("OK_NOCACHE", "1");
        let sess = open(&game, Some(&card), 0).expect("session");
        let dump = crate::dump_path("");
        for p in &sess.parts {
            let ln = p.name.to_ascii_lowercase();
            if ln.contains("eyeline") || ln.contains("hitomi") {
                if let Some(png) = &p.png {
                    let path = dump.join(format!("emit388_{}.png", p.name));
                    let _ = std::fs::write(&path, png);
                    eprintln!("EMIT {} bytes={} -> {}", p.name, png.len(), path.display());
                }
            }
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn diag_eye_uv_vs_tex() {
        fn band(png: &[u8]) -> String {
            let im = crate::teximg::load_from_memory(png).unwrap().into_rgba8();
            let (w, h) = im.dimensions();
            let mean = |y0: u32, y1: u32| {
                let mut s = [0u64; 4];
                let mut c = 0u64;
                for y in y0..y1 {
                    for x in (0..w).step_by(4) {
                        let p = im.get_pixel(x, y).0;
                        for k in 0..4 {
                            s[k] += p[k] as u64;
                        }
                        c += 1;
                    }
                }
                (
                    s[0] as f32 / c.max(1) as f32,
                    s[3] as f32 / c.max(1) as f32,
                )
            };
            let top = mean(0, h / 4);
            let bot = mean(h * 3 / 4, h);
            let max_a = |y0: u32, y1: u32| {
                let mut m = 0u8;
                for y in y0..y1 {
                    for x in (0..w).step_by(2) {
                        m = m.max(im.get_pixel(x, y).0[3]);
                    }
                }
                m
            };
            format!(
                "{w}x{h} topRGB/A={top:?} botRGB/A={bot:?} maxA top={} bot={}",
                max_a(0, h / 5),
                max_a(h * 4 / 5, h)
            )
        }
        let game = crate::test_support::game_path(r"");
        let eye = crate::gamefs::read(game.join(r"abdata\chara\mt_eye_00.unity3d")).unwrap();
        if let Some((n, png)) = crate::unity::named_png_from_bytes(eye, &["cw_t_hitomi_030"]) {
            eprintln!("TEX {n} {}", band(&png));
            let _ = std::fs::write(crate::dump_path("src_hitomi_030.png"), &png);
        }
        let upper = PathBuf::from(crate::test_support::game_path(r"\mods\Sideloader Modpack\DEF\[DEF] Upper Eyes v1.0.zipmod"),
        );
        if let Some(png) = crate::mods::zipmod_file_suffix(
            &upper,
            "abdata/sideloader/mt_eyeline_up_00/cw_t_eyeline_up_055.png",
        ) {
            eprintln!("TEX eyeline_up_055 {}", band(&png));
        }
        let indo = PathBuf::from(crate::test_support::game_path(r"\mods\Sideloader Modpack\LeiseHG\[LeiseHG] Indomitable v1.0.zipmod"),
        );
        if let Some(bytes) = crate::mods::zipmod_bundle_named(&indo, "chara/indomitable_eyeline_up.unity3d") {
            if let Some((n, png)) = crate::unity::named_png_from_bytes(bytes.clone(), &["indomitable_eyeline_up_1"]) {
                eprintln!("TEX _1 {n} {}", band(&png));
                let _ = std::fs::write(crate::dump_path("src_indomitable_1.png"), &png);
            } else {
                eprintln!("TEX _1 missing");
            }
            if let Some((n, png)) = crate::unity::named_png_from_bytes(bytes.clone(), &["indomitable_eyeline_up_low"]) {
                eprintln!("TEX LOW {n} {}", band(&png));
            } else {
                eprintln!("TEX LOW indomitable_eyeline_up_low missing");
            }
            if let Some((n, png)) = crate::unity::named_png_from_bytes(bytes, &["indomitable_eyeline_up"]) {
                eprintln!("TEX {n} {}", band(&png));
                let _ = std::fs::write(crate::dump_path("src_indomitable_eyeline.png"), &png);
            }
        }
        let gf = PathBuf::from(crate::test_support::game_path(r"\mods\Sideloader Modpack\GF\[GF] Character Texture Pack v1.7.3.zipmod"),
        );
        if let Some(bytes) = crate::mods::zipmod_bundle_named(&gf, "chara/gf_eyeline_up.unity3d") {
            if let Some((n, png)) = crate::unity::named_png_from_bytes(bytes, &["eri"]) {
                eprintln!("TEX {n} {}", band(&png));
                let _ = std::fs::write(crate::dump_path("src_eri.png"), &png);
            } else {
                eprintln!("TEX eri missing in gf_eyeline_up");
            }
        } else {
            eprintln!("TEX gf_eyeline_up bundle missing");
        }
        let tolove = PathBuf::from(crate::test_support::game_path(r"\mods\Sideloader Modpack\[Rem27]To Love-Ru Modpack.zipmod"),
        );
        if let Some(bytes) = crate::mods::zipmod_bundle_named(&tolove, "chara/tolove_eyeline_up.unity3d") {
            if let Some((n, png)) = crate::unity::named_png_from_bytes(bytes, &["yami"]) {
                eprintln!("TEX {n} {} bytes={}", band(&png), png.len());
            }
        }
        if let Some(bytes) = crate::mods::zipmod_bundle_named(&gf, "chara/gf_eye.unity3d") {
            if let Some((n, png)) = crate::unity::named_png_from_bytes(bytes, &["korone_l"]) {
                eprintln!("TEX {n} {}", band(&png));
                let _ = std::fs::write(crate::dump_path("src_korone_l.png"), &png);
            }
        }
        let headmod = crate::mods::zipmod_bundle_named(
            &crate::test_support::game_path(r"\mods\Sideloader Modpack - Exclusive KK KKS\minih\[minih] headmod v4.zipmod"),
            "chara/head_mod.unity3d",
        )
        .unwrap_or_default().to_vec();
        let fangs = crate::mods::zipmod_bundle_named(
            &crate::test_support::game_path(r"\mods\Sideloader Modpack - Exclusive KKS\DeathWeasel\[DeathWeasel] Fangs v1.2.zipmod"),
            "chara/deathweasel/head_with_fangs.unity3d",
        )
        .unwrap_or_default().to_vec();
        let heads: Vec<(&str, Vec<u8>, &str)> = vec![
            (
                "vanilla",
                crate::gamefs::read(game.join(r"abdata\chara\bo_head_00.unity3d")).unwrap_or_default(),
                "p_cf_head_00",
            ),
            ("headmod", headmod, "p_cf_head_00"),
            ("fangs", fangs, "p_cf_head_00"),
            (
                "modhead",
                crate::mods::zipmod_bundle_named(
                    &crate::test_support::game_path(r"\mods\Sideloader Modpack - Exclusive KKS\i\[i] Modified headmod v2.2.zipmod"),
                    "chara/modified_headmod.unity3d",
                )
                .unwrap_or_default().to_vec(),
                "p_cf_head_00",
            ),
        ];
        for (tag, bytes, main) in heads {
            if bytes.len() < 32 {
                eprintln!("UV {tag} bundle missing");
                continue;
            }
            let parsed = crate::unity::parse_bundle_cached(bytes);
            let (ms, _) = parsed.meshes_for_maindata(main);
            for want in ["cf_O_eyeline", "cf_Ohitomi_L", "cf_Ohitomi_L02"] {
                if let Some(m) = crate::unity::pick_named(&ms, want) {
                    let mut v0 = f32::MAX;
                    let mut v1 = f32::MIN;
                    let mut top_i = 0usize;
                    let mut top_y = f32::MIN;
                    for (i, p) in m.positions.iter().enumerate() {
                        if p[1] > top_y {
                            top_y = p[1];
                            top_i = i;
                        }
                    }
                    for uv in &m.uvs {
                        v0 = v0.min(uv[1]);
                        v1 = v1.max(uv[1]);
                    }
                    let top_uv = m.uvs.get(top_i).copied().unwrap_or([0.0, 0.0]);
                    eprintln!(
                        "UV {tag} {want} n={} v[{v0:.3},{v1:.3}] topVert y={top_y:.4} uv=({:.3},{:.3})",
                        m.uvs.len(),
                        top_uv[0],
                        top_uv[1]
                    );
                } else {
                    eprintln!("UV {tag} {want} missing");
                }
            }
        }
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn diag_eye_orient() {
        let game = crate::test_support::game_path(r"");
        let bundle = game.join(r"abdata\chara\mt_eye_white_00.unity3d");
        for n in [
            "cw_t_sirome_kage_000",
            "cw_t_sirome_kage_001",
            "cw_t_sirome_kage_003",
            "cw_t_sirome_kage_004",
        ] {
            let bytes = crate::gamefs::read(&bundle).expect("bundle");
            if let Some((name, png)) = crate::unity::named_png_from_bytes(bytes, &[n]) {
                let out = crate::dump_path(&format!("{name}.png"));
                let _ = std::fs::write(&out, &png);
                if let Ok(im) = crate::teximg::load_from_memory(&png) {
                    let im = im.to_rgba8();
                    let (w, h) = im.dimensions();
                    let band = |y0: u32, y1: u32| {
                        let mut s = 0u64;
                        let mut c = 0u64;
                        for y in y0..y1 {
                            for x in (0..w).step_by(4) {
                                s += im.get_pixel(x, y).0[0] as u64;
                                c += 1;
                            }
                        }
                        s as f32 / c.max(1) as f32
                    };
                    eprintln!(
                        "KAGE {name} {w}x{h} topR={:.0} botR={:.0}",
                        band(0, h / 4),
                        band(h * 3 / 4, h)
                    );
                }
            } else {
                eprintln!("KAGE {n} missing");
            }
        }
        let vanilla = crate::list::load_characustom_dir(&game.join("abdata/list/characustom"));
        let mod_catalog = crate::list::load_mods_catalog(&game.join("mods"));
        let cards = [
            "KK_091207.png",
            "KK_384283.png",
            "KK_226176.png",
            "KK_388415.png",
        ];
        for name in cards {
            let path = game.join(r"UserData\chara\female").join(name);
            let info = crate::card::parse_card(&path).expect("card");
            eprintln!(
                "CARD {name} head={} white={} eyeline_up={} eyeline_down={} pupil={:?}",
                info.head_id, info.white_id, info.eyeline_up_id, info.eyeline_down_id, info.pupil_ids
            );
            for r in info.resolves.iter().filter(|r| {
                matches!(r.category_no, 100 | 407 | 408 | 412 | 413)
            }) {
                eprintln!(
                    "  resolve cat={} slot={} local={} prop={} guid={}",
                    r.category_no, r.slot, r.local_slot, r.property, r.mod_id
                );
            }
            let wanted: std::collections::HashSet<String> =
                info.resolves.iter().map(|r| r.mod_id.clone()).collect();
            let guids = crate::mods::find_guids(&game.join("mods"), Some(&wanted));
            for (cat, id, key) in [
                (407, info.white_id, "EyeWhiteTex"),
                (412, info.eyeline_up_id, "EyelineUpTex"),
                (408, info.pupil_ids[0], "EyeTex"),
            ] {
                let resolved = info.resolves.iter().find(|r| r.category_no == cat);
                let from_zip = resolved.and_then(|r| {
                    let zip = guids.get(&r.mod_id)?;
                    let catl = crate::list::catalog_from_zipmod(zip);
                    catl.get_slot(cat, r.slot, r.local_slot).cloned()
                });
                let e = from_zip
                    .or_else(|| mod_catalog.get(cat, id).cloned())
                    .or_else(|| vanilla.get(cat, id).cloned());
                match e {
                    Some(e) => eprintln!(
                        "  cat={cat} id={id} name={} ab={} {key}={} zip={}",
                        e.name,
                        e.main_ab,
                        e.info(key),
                        e.extra.get("__zip").map(|s| s.as_str()).unwrap_or("vanilla")
                    ),
                    None => eprintln!("  cat={cat} id={id} MISSING"),
                }
            }
        }
    }

    #[test]
    fn diag_upper_eyes_list() {
        let zip = PathBuf::from(crate::test_support::game_path(r"\mods\Sideloader Modpack\DEF\[DEF] Upper Eyes v1.0.zipmod"),
        );
        let cat = crate::list::catalog_from_zipmod(&zip);
        eprintln!("upper eyes entries={}", cat.by_id.len());
        if let Some(e) = cat.get(412, 9997) {
            eprintln!(
                "HIT ab={} up={} kage={} zip={:?}",
                e.main_ab,
                e.info("EyelineUpTex"),
                e.info("EyelineShadowTex"),
                e.extra.get("__zip")
            );
        } else {
            eprintln!("MISS 412/9997");
            for ((c, id), e) in cat.by_id.iter().take(8) {
                eprintln!("  cat={c} id={id} ab={} name={}", e.main_ab, e.name);
            }
        }
        let png = crate::mods::zipmod_file_suffix(
            &zip,
            "abdata/sideloader/mt_eyeline_up_00/cw_t_eyeline_up_055.png",
        );
        eprintln!("png={}", png.as_ref().map(|b| b.len()).unwrap_or(0));
        let mods = crate::test_support::game_path(r"\mods");
        let mut wanted = std::collections::HashSet::new();
        wanted.insert("8246asdf.UpperEyes".to_string());
        let idx = crate::mods::find_guids(&mods, Some(&wanted));
        eprintln!("find_guids={:?}", idx.get("8246asdf.UpperEyes"));
    }

    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn diag_kk384283_face_tex() {
        let game = crate::test_support::game_path(r"");
        let card = PathBuf::from(crate::test_support::game_path(r"\UserData\chara\female\KK_384283.png"),
        );
        if !card.ok_is_file() {
            return;
        }
        let info = crate::card::parse_card(&card).expect("card");
        eprintln!(
            "head_id={} skin={:?} skin_sub={:?} coords={} white_id={} white_base={:?} white_sub={:?} brow={} eyeline_up={} eyeline_down={} eye={:?} eye_sub={:?} lip={} lip_color={:?} nose={}",
            info.head_id, info.skin_color, info.skin_sub_color, info.coordinate_count,
            info.white_id, info.white_base_color, info.white_sub_color,
            info.eyebrow_id, info.eyeline_up_id, info.eyeline_down_id,
            info.eye_color, info.eye_sub_color, info.lip_id, info.lip_color, info.nose_id
        );
        for r in info.resolves.iter().filter(|r| (400..=415).contains(&r.category_no)) {
            eprintln!(
                "face-resolve cat={} slot={} local={} prop={} name={} guid={}",
                r.category_no, r.slot, r.local_slot, r.property, r.name, r.mod_id
            );
        }
        if let Some((n, png)) = crate::unity::named_png_from_bundle(
            &game.join(r"abdata\chara\mt_eye_white_00.unity3d"),
            &["cw_t_sirome_kage_003", "cw_t_sirome_kage_001"],
        ) {
            let path = crate::dump_path(&format!("{n}.png"));
            let _ = std::fs::write(&path, &png);
            eprintln!("dumped eye white {n} bytes={} -> {}", png.len(), path.display());
        }
        for r in info.resolves.iter().filter(|r| r.category_no == 100 || r.property.to_ascii_lowercase().contains("head")) {
            eprintln!(
                "resolve cat={} slot={} local={} prop={} name={} guid={}",
                r.category_no, r.slot, r.local_slot, r.property, r.name, r.mod_id
            );
        }
        std::env::set_var("OK_FACE_RAW", "1");
        let sess = open(&game, Some(&card), 0).expect("session");
        let dump = crate::dump_path("");
        for p in &sess.parts {
            let ln = p.name.to_ascii_lowercase();
            if p.role == "head" || ln.contains("face") || ln.contains("hitomi") || ln.contains("eyeline") || ln.contains("mayuge") || ln.contains("nose") {
                if let Some(png) = &p.png {
                    let path = dump.join(format!("part_{}.png", p.name.replace(['/', '\\'], "_")));
                    let _ = std::fs::write(&path, png);
                    eprintln!(
                        "PART {} role={} blend={} unlit={} png={} uv={}",
                        p.name, p.role, p.blend, p.unlit, png.len(), p.uvs.len()
                    );
                } else {
                    eprintln!("PART {} role={} NO PNG blend={}", p.name, p.role, p.blend);
                }
            }
        }
        for p in &sess.parts {
            if p.name.eq_ignore_ascii_case("cf_Ohitomi_L") {
                if let Some(png) = &p.png {
                    let path = crate::dump_path("baked_hitomi_L.png");
                    let _ = std::fs::write(path, png);
                    if let Ok(im) = crate::teximg::load_from_memory(png) {
                        let im = im.to_rgba8();
                        let p0 = im.get_pixel(im.width() / 2, im.height() / 2).0;
                        let p1 = im.get_pixel(im.width() / 2, im.height() / 5).0;
                        eprintln!("hitomi center={p0:?} top={p1:?} bytes={}", png.len());
                    }
                }
                if let Some(uv) = p.uvs.first() {
                    eprintln!("hitomi uv0={uv:?} n={}", p.uvs.len());
                }
            }
        }
        for p in &sess.parts {
            if p.name.to_ascii_lowercase().contains("face") || p.role == "head" && p.name.to_ascii_lowercase().contains("cf_o_face") {
                let n = p.png.as_ref().map(|b| b.len()).unwrap_or(0);
                let mean = p.png.as_ref().and_then(|b| {
                    crate::teximg::load_from_memory(b).ok().map(|im| {
                        let im = im.to_rgba8();
                        let (w, h) = im.dimensions();
                        let mut s = [0f64; 4];
                        let mut c = 0f64;
                        for px in im.pixels().step_by(16) {
                            for k in 0..4 {
                                s[k] += px.0[k] as f64;
                            }
                            c += 1.0;
                        }
                        (w, h, [s[0] / c, s[1] / c, s[2] / c, s[3] / c])
                    })
                });
                eprintln!(
                    "FACE part role={} name={} png={} mean={:?} uv={} uv4={} blend={} unlit={}",
                    p.role, p.name, n, mean, p.uvs.len(), p.uv4.len(), p.blend, p.unlit
                );
                assert!(n > 1000, "cf_O_face has no texture");
                if let Some((_, _, m)) = mean {
                    assert!(m[0] > 40.0 && m[1] > 30.0, "face texture is black {:?}", m);
                }
            }
        }
    }

    /// KK_384283 outfits 0-6 must open like the game dump: one face, Material
    /// Editor-disabled renderers omitted, worn meshes present. Accessory hair
    /// is parented to a_n_headside in the game; that is not a failure.
    #[test]
    #[ignore="game oracle: reads the original KKS installation (set OK_TEST_GAME_ROOT)"]
    fn kk_384283_outfits_0_through_6_load() {
        let game = crate::test_support::game_path(r"");
        let card = PathBuf::from(crate::test_support::game_path(r"\UserData\chara\female\KK_384283.png"),
        );
        let dump = crate::test_support::game_path(r"\mesh_dump\KK_384283.png");
        if !game.join("abdata").ok_is_dir() || !card.ok_is_file() {
            eprintln!("skip: game or card missing");
            return;
        }
        let mut failures = Vec::new();
        for outfit in 0..=6 {
            let started = std::time::Instant::now();
            let sess = match open(&game, Some(&card), outfit) {
                Ok(s) => s,
                Err(e) => {
                    failures.push(format!("outfit{outfit} open failed: {e}"));
                    continue;
                }
            };
            let ms = started.elapsed().as_secs_f64() * 1000.0;
            let body = sess.parts.iter().filter(|p| p.role == "body").count();
            let head = sess.parts.iter().filter(|p| p.role == "head").count();
            let mut head_names = std::collections::HashSet::new();
            let mut dup_head = Vec::new();
            let mut junk = Vec::new();
            for p in &sess.parts {
                let n = p.name.to_ascii_lowercase();
                if p.role == "head" && !head_names.insert(n.clone()) {
                    dup_head.push(p.name.clone());
                }
                if n.contains("highlight_")
                    || n.contains("height bar")
                    || n.contains("silhouette")
                    || n == "background"
                    || n == "o_dan_f"
                {
                    junk.push(format!("{}:{}", p.role, p.name));
                }
            }
            let (enabled, disabled) = dump_mesh_names(&dump.join(format!("outfit{outfit}")));
            let loaded: Vec<String> = sess
                .parts
                .iter()
                .map(|p| p.name.to_ascii_lowercase())
                .collect();
            let mut disabled_loaded = Vec::new();
            for d in &disabled {
                let dl = d.to_ascii_lowercase();
                if loaded.iter().any(|n| n == &dl)
                    && !enabled.iter().any(|e| e.eq_ignore_ascii_case(d))
                {
                    disabled_loaded.push(d.clone());
                }
            }
            let mut missing_worn = Vec::new();
            for e in &enabled {
                let el = e.to_ascii_lowercase();
                if !loaded.iter().any(|n| n == &el) {
                    missing_worn.push(e.clone());
                }
            }
            eprintln!(
                "outfit{outfit} parts={} body={body} head={head} dup_head={} junk={} disabled_loaded={} missing_worn={} {:.0}ms",
                sess.parts.len(),
                dup_head.len(),
                junk.len(),
                disabled_loaded.len(),
                missing_worn.len(),
                ms
            );
            if body == 0 {
                failures.push(format!("outfit{outfit} missing body"));
            }
            if head == 0 {
                failures.push(format!("outfit{outfit} missing head"));
            }
            if !dup_head.is_empty() {
                failures.push(format!("outfit{outfit} duplicate head {:?}", dup_head));
            }
            if !junk.is_empty() {
                failures.push(format!("outfit{outfit} studio junk {:?}", junk));
            }
            if !disabled_loaded.is_empty() {
                failures.push(format!(
                    "outfit{outfit} loaded disabled renderers {:?}",
                    disabled_loaded
                ));
            }
            if !missing_worn.is_empty() {
                failures.push(format!(
                    "outfit{outfit} missing worn dump meshes {:?}",
                    missing_worn
                ));
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    fn dump_mesh_names(outfit_dir: &std::path::Path) -> (Vec<String>, Vec<String>) {
        let mut enabled = Vec::new();
        let mut disabled = Vec::new();
        let Ok(rd) = crate::gamefs::read_dir(outfit_dir) else {
            return (enabled, disabled);
        };
        for ent in rd.flatten() {
            let path = ent.path();
            if path.ok_is_dir() {
                let dir_name = ent.file_name().to_string_lossy().to_string();
                if dir_name.starts_with("outfit") {
                    continue;
                }
                let (e, d) = dump_mesh_names(&path);
                enabled.extend(e);
                disabled.extend(d);
                continue;
            }
            let name = ent.file_name().to_string_lossy().to_string();
            if !name.starts_with("mesh_") || !name.ends_with(".json") || name.contains(".materials.")
            {
                continue;
            }
            let Ok(text) = crate::gamefs::read_to_string(&path) else {
                continue;
            };
            let head: String = text.chars().take(12000).collect();
            let mesh_name = head
                .split("\"mesh\":{\"name\":\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .unwrap_or("")
                .to_string();
            if mesh_name.is_empty() {
                continue;
            }
            let go = head
                .split("\"gameObject\":\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .unwrap_or("");
            let parent = head
                .split("\"parentPath\":\"")
                .nth(1)
                .and_then(|s| s.split('"').next())
                .unwrap_or("");
            let off_nodes = [
                "n_top_b", "n_bot_b", "n_bot_c", "n_panst_b", "n_socks_b", "n_uwt_b",
                "n_uwb_b", "n_uwb_c", "o_inner_b", "o_bra_b", "n_shoes_b",
            ];
            let off_state = parent.split('/').any(|seg| {
                let s = seg.to_ascii_lowercase();
                off_nodes.iter().any(|n| s == *n)
            });
            let ln = mesh_name.to_ascii_lowercase();
            let go_l = go.to_ascii_lowercase();
            let studio = ln.contains("highlight_")
                || ln.contains("height bar")
                || ln.contains("silhouette")
                || ln == "background"
                || go_l.contains("highlight_")
                || go_l.contains("height bar")
                || go_l.contains("silhouette")
                || go_l == "n_tang"
                || go_l == "n_tang_silhouette"
                || go_l == "background";
            // o_gomu / o_dankon are body parts the card preview hides on purpose.
            let hidden_body = ln == "o_gomu" || ln == "o_dankon" || ln == "o_dan_f";
            if head.contains("\"renderer\":{\"enabled\":false") {
                disabled.push(mesh_name);
            } else if head.contains("\"renderer\":{\"enabled\":true")
                && !off_state
                && !studio
                && !hidden_body
            {
                enabled.push(mesh_name);
            }
        }
        (enabled, disabled)
    }
}

#[cfg(test)]
#[test]
fn native_face_draw_three_slots_cache_roundtrip() {
    let mesh=ExtractedMesh {mat:Some(crate::unity::MeshMaterial {
        shader:"Koikano/main_skin".into(),colors:[("_overcolor3".into(),[0.2,0.4,0.6,0.8])].into(),..Default::default()}),
        shader_extra_textures:[("_overtex1".into(),vec![1,2]),("_overtex2".into(),vec![3,4]),("_overtex3".into(),vec![5,6])].into(),
        runtime_textures:[("_overtex3".into(),[1,1,1,0,11])].into(),..Default::default()};
    let part=SessionPart::from_mesh("head",&mesh,"opaque",false);
    let bytes=bincode::serialize(&PartBlob::from_part(&part)).unwrap();
    let restored=bincode::deserialize::<PartBlob>(&bytes).unwrap().into_part();
    assert_eq!(restored.shader_textures,mesh.shader_extra_textures);
    assert_eq!(restored.runtime_textures,mesh.runtime_textures);
    assert_eq!(restored.source_material.unwrap().color("_overcolor3"),Some([0.2,0.4,0.6,0.8]));
    assert!(SessionPart::from_mesh("body",&mesh,"opaque",false).shader_textures.is_empty());
}

#[cfg(test)]
#[path="wardrobe_height_audit.rs"]
mod wardrobe_height_audit;

#[cfg(test)]
#[test]
#[ignore="installed original card and source assets; run in an isolated process"]
fn single_accessory_extraction_preserves_full_source_contract() {
    let game=&crate::test_support::game_path("");
    let card=game.join("UserData/chara/female/19重绘爱莉希雅女仆v1.1.png");
    for key in ["OK_GPU_SKIN","OK_SKELMESH","OK_NOPOSE","OK_UE_ANIM","OK_HEAD_GPUSKIN"]{std::env::set_var(key,"1");}
    let full=crate::session::open(game,Some(&card),0).unwrap();
    let mut info=crate::card::parse_card_outfit(&card,0).unwrap();
    crate::mods::apply_strip_all_migrations(game,&mut info);
    let context=full.accessory_context.as_deref().expect("full source must capture exact extraction inputs");
    assert!(context.matches(&info,0).unwrap());
    {let _worn=crate::unity::request_clothes_states([0;9]);assert!(context.matches(&info,0).unwrap(),"default and explicit worn states are equivalent");}
    let equal=|a:&SessionPart,b:&SessionPart| {
        let a=serde_json::to_value(PartBlob::from_part(a)).unwrap();
        let b=serde_json::to_value(PartBlob::from_part(b)).unwrap();
        if a!=b {for (key,value) in a.as_object().unwrap(){if b.get(key)!=Some(value){eprintln!("single accessory contract differs: {key}");}}}
        assert!(a==b,"all geometry, source rigs, placement, materials and texture fields must agree");
    };
    let mut tested=0;
    for slot in [0usize,1,20] {
        let start=std::time::Instant::now();
        let delta=crate::accessory_extract::extract_slot(game,&info,0,slot,context).unwrap();
        let expected:Vec<_>=full.parts.iter().filter(|p|p.source_property.as_deref()
            .and_then(crate::accessory_slot_from_property)==Some(slot)).collect();
        assert_eq!(delta.len(),expected.len(),"single slot renderer count");
        for (a,b) in expected.iter().zip(&delta){assert_eq!(a.source_property,b.source_property);equal(a,b);}
        eprintln!("OK single accessory slot={slot} renderers={} elapsed_ms={:.3}",delta.len(),start.elapsed().as_secs_f64()*1000.);
        tested+=1;
    }
    let mut changed=info.clone();changed.shape_body[0]+=0.01;
    assert!(!context.matches(&changed,0).unwrap());
    assert!(crate::accessory_extract::extract_slot(game,&changed,0,1,context).is_err());
    // This wig has HideHair=1: the original game deliberately resets both
    // placement layers. Use a stock necklace to exercise editable movement.
    let mut ordinary=info.clone();ordinary.resolves.retain(|r|crate::accessory_slot_from_property(&r.property)!=Some(1));
    ordinary.accessory[1]=ordinary.accessory[0].clone();ordinary.accessory[1].type_id=124;
    ordinary.accessory[1].id=14;ordinary.accessory[1].parent_key.clear();
    let mut moved=ordinary.clone();moved.accessory[1].add_move[0].rot[1]+=45.;
    assert!(context.matches(&moved,0).unwrap(),"slot edits do not invalidate immutable source context");
    let moved=crate::accessory_extract::extract_slot(game,&moved,0,1,context).unwrap();
    assert!(!moved.is_empty());
    let original=crate::accessory_extract::extract_slot(game,&ordinary,0,1,context).unwrap();
    assert!(moved.iter().zip(&original).any(|(a,b)|serde_json::to_value(PartBlob::from_part(a)).unwrap()!=serde_json::to_value(PartBlob::from_part(b)).unwrap()));
    let cached=OkSession::from_cache_bytes(&full.to_cache_bytes().unwrap()).unwrap();
    assert_eq!(cached.accessory_context.as_ref().unwrap().dependencies,context.dependencies);
    let origins:Vec<_>=full.parts.iter().map(|p|p.source_property.clone()).collect();
    let mut legacy=b"OKSC0002".to_vec();legacy.extend(bincode::serialize(&(SessionBlob::from_session(&full),origins)).unwrap());
    let legacy=OkSession::from_cache_bytes(&legacy).unwrap();assert!(legacy.accessory_context.is_none());
    assert_eq!(legacy.parts.len(),full.parts.len());
    let mut raw=std::collections::BTreeMap::new();let mut refs=Vec::new();
    let residue=full.split_preview_resources(&info,|part,field,kind,bytes,_|{
        let id=crate::portable_resources::id(kind,&bytes);raw.insert(id.clone(),bytes);
        refs.push(crate::portable_resources::ResourceRef{part,field:field.into(),kind:kind.into(),id});Ok(())
    }).unwrap();
    let restored=OkSession::merge_preview_resources(&residue,&refs,|r|Ok(raw[&r.id].clone())).unwrap();
    let restored_context=restored.accessory_context.as_deref().unwrap();
    assert!(restored_context.matches(&info,0).unwrap());
    let after=crate::accessory_extract::extract_slot(game,&info,0,0,restored_context).unwrap();
    let before=crate::accessory_extract::extract_slot(game,&info,0,0,context).unwrap();
    for (a,b) in before.iter().zip(&after){equal(a,b);}
    eprintln!("OK single accessory contract cases={tested} exact=1 invalidation=1 cache_v3=1 cache_v2=1 portable_context=1");
}

#[cfg(test)]
#[test]
#[ignore="installed original card and assets; exact renderer-only serialization contract"]
fn part_resource_split_preserves_full_renderer_contract(){
    use bincode::Options;
    let game=&crate::test_support::game_path("");
    let card=game.join("UserData/chara/female/19重绘爱莉希雅女仆v1.1.png");
    for key in ["OK_GPU_SKIN","OK_SKELMESH","OK_NOPOSE","OK_UE_ANIM","OK_HEAD_GPUSKIN"]{std::env::set_var(key,"1");}
    std::env::set_var("OK_BUILTIN_RESOURCES",crate::test_support::project_path!("Content/IndependentResources/v1"));
    let mut source=open(game,Some(&card),0).unwrap();let info=crate::card::parse_card_outfit(&card,0).unwrap();
    assert!(source.accessory_context.is_some()&&source.body_rest.is_some()&&!source.parts.is_empty());
    let mut full=Vec::new();let start=std::time::Instant::now();
    let full_residue=source.split_preview_resources(&info,|part,field,kind,bytes,shared|{
        if let Some(part)=part{full.push((part,field.to_owned(),kind.to_owned(),bytes,shared));}Ok(())
    }).unwrap();let full_ms=start.elapsed().as_secs_f64()*1000.;
    let mut delta=Vec::new();let start=std::time::Instant::now();
    let part_residue=source.split_preview_part_resources(&info,|part,field,kind,bytes,shared|{
        delta.push((part.expect("part scope must never serialize globals"),field.to_owned(),kind.to_owned(),bytes,shared));Ok(())
    }).unwrap();let part_ms=start.elapsed().as_secs_f64()*1000.;
    assert_eq!(full,delta,"every resource byte, role, kind and sharing flag must agree");
    let read=|bytes:&[u8]|bincode::DefaultOptions::new().with_fixint_encoding().with_limit(crate::portable::MAX_BYTES)
        .reject_trailing_bytes().deserialize::<PreviewSnapshot>(bytes).unwrap();
    let a=read(&full_residue);let b=read(&part_residue);
    assert_eq!(serde_json::to_value(&a.session.parts).unwrap(),serde_json::to_value(&b.session.parts).unwrap(),"all renderer metadata and dynamic source definitions exact");
    assert!(b.session.body_rest.is_none()&&b.session.head_rest.is_none()&&b.session.body_shaped.is_none()&&b.session.head_shaped.is_none());
    assert!(b.session.body_skel.is_none()&&b.session.head_skel.is_none()&&b.session.body_keys.is_empty()&&b.session.head_keys.is_empty());
    OkSession::audit_preview_residue(&part_residue).unwrap();
    assert!(source.accessory_context.is_some()&&source.body_rest.is_some(),"immutable source inputs retained");
    eprintln!("OK part resource contract parts={} resources={} full_ms={full_ms:.3} part_ms={part_ms:.3}",source.parts.len(),delta.len());
    source.parts.clear();let mut calls=0;
    let empty=source.split_preview_part_resources(&info,|_,_,_,_,_|{calls+=1;Ok(())}).unwrap();
    assert_eq!(calls,0);assert!(read(&empty).session.parts.is_empty());
}

/// A bone of the body Animator tree by name (private mod rigs with the same joint names are not FK targets).
fn body_bone_id(sk: &crate::pose::Skeleton, name: &str) -> Option<i64> {
    let ids = crate::pose::animator_root_id(sk).map(|root| crate::pose::subtree_ids_pub(root, &sk.tfs)).unwrap_or_else(|| sk.bone_ids.clone());
    ids.into_iter().find(|id| sk.tfs.get(id).is_some_and(|t| t.name.eq_ignore_ascii_case(name)))
}

/// Bone ids looked up by name on one skeleton (a Studio FK list, the hand shapes), found once instead of every frame.
#[derive(Default)]
pub(crate) struct BoneIdCache { pub(crate) key: u64, pub(crate) ids: Vec<Option<i64>> }

pub(crate) fn apply_user_bone_pos_scale_locals(
    sk: &mut crate::pose::Skeleton,
    list: &[(String, Option<[f32; 3]>, Option<[f32; 3]>)],
    cache: &mut BoneIdCache,
) -> bool {
    if list.is_empty() { return false; }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (name, _, _) in list { name.hash(&mut h); }
    sk.bone_ids.hash(&mut h);
    let key = h.finish();
    if cache.key != key || cache.ids.len() != list.len() {
        let ids = crate::pose::animator_root_id(sk).map(|root| crate::pose::subtree_ids_pub(root, &sk.tfs)).unwrap_or_else(|| sk.bone_ids.clone());
        let mut by_name: HashMap<String, i64> = HashMap::with_capacity(ids.len());
        for id in ids { if let Some(t) = sk.tfs.get(&id) { by_name.entry(t.name.to_ascii_lowercase()).or_insert(id); } }
        cache.ids = list.iter().map(|(name, _, _)| by_name.get(&name.to_ascii_lowercase()).copied()).collect();
        cache.key = key;
    }
    let mut any = false;
    for ((_, pos, scale), id) in list.iter().zip(&cache.ids) {
        if let Some(tf) = id.and_then(|id| sk.tfs.get_mut(&id)) {
            if let Some(p) = pos { tf.pos = *p; any = true; }
            if let Some(s) = scale { tf.scale = *s; any = true; }
        }
    }
    any
}

pub(crate) fn apply_user_overrides_on_head(
    sk: &mut crate::pose::Skeleton,
    fk: &[(String, [f32; 3])],
    ps: &[(String, Option<[f32; 3]>, Option<[f32; 3]>)],
) {
    if fk.is_empty() && ps.is_empty() { return; }
    let mut changed = false;
    for tf in sk.tfs.values_mut() {
        if let Some((_, euler)) = fk.iter().find(|(n, _)| tf.name.eq_ignore_ascii_case(n)) {
            tf.rot = crate::pose::euler_deg_to_quat(*euler);
            changed = true;
        }
        if let Some((_, pos, scale)) = ps.iter().find(|(n, _, _)| tf.name.eq_ignore_ascii_case(n)) {
            if let Some(p) = pos { tf.pos = *p; changed = true; }
            if let Some(s) = scale { tf.scale = *s; changed = true; }
        }
    }
    if changed {
        sk.rebuild_worlds();
    }
}

/// `apply_user_fk` with the bone lookup kept across frames (the key covers the FK names and the skeleton's bones), local
/// rotations only: the caller rebuilds the world matrices when this returns true. A name starting with '+' turns that
/// bone by the rotation on top of the animated one (her trembling as she comes) instead of replacing it.
pub(crate) fn apply_user_fk_locals(sk: &mut crate::pose::Skeleton, fk: &[(String, [f32; 3])], cache: &mut BoneIdCache) -> bool {
    if fk.is_empty() { return false; }
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for (name, _) in fk { name.hash(&mut h); }
    sk.bone_ids.hash(&mut h);
    let key = h.finish();
    if cache.key != key || cache.ids.len() != fk.len() {
        let ids = crate::pose::animator_root_id(sk).map(|root| crate::pose::subtree_ids_pub(root, &sk.tfs)).unwrap_or_else(|| sk.bone_ids.clone());
        let mut by_name: HashMap<String, i64> = HashMap::with_capacity(ids.len());
        for id in ids { if let Some(t) = sk.tfs.get(&id) { by_name.entry(t.name.to_ascii_lowercase()).or_insert(id); } }
        cache.ids = fk.iter().map(|(name, _)| by_name.get(&name.trim_start_matches('+').to_ascii_lowercase()).copied()).collect();
        cache.key = key;
    }
    for ((name, euler), id) in fk.iter().zip(&cache.ids) {
        if let Some(tf) = id.and_then(|id| sk.tfs.get_mut(&id)) {
            let turn = crate::pose::euler_deg_to_quat(*euler);
            tf.rot = if name.starts_with('+') { crate::pose::quat_mul(tf.rot, turn) } else { turn };
        }
    }
    true
}

/// Studio FK: the listed bones take these local rotations (Unity Euler degrees) instead of the animated ones.
pub(crate) fn apply_user_fk(sk: &mut crate::pose::Skeleton, fk: &[(String, [f32; 3])]) {
    if fk.is_empty() { return; }
    // The bones by name as body_bone_id finds them (the first of the Animator subtree, any case), looked up once for
    // the whole list: a Studio FK pose names dozens of bones every frame, and walking the subtree for each took ~9 ms.
    let ids = crate::pose::animator_root_id(sk).map(|root| crate::pose::subtree_ids_pub(root, &sk.tfs)).unwrap_or_else(|| sk.bone_ids.clone());
    let mut by_name: HashMap<String, i64> = HashMap::with_capacity(ids.len());
    for id in ids { if let Some(t) = sk.tfs.get(&id) { by_name.entry(t.name.to_ascii_lowercase()).or_insert(id); } }
    for (name, euler) in fk {
        if let Some(id) = by_name.get(&name.to_ascii_lowercase()) { if let Some(tf) = sk.tfs.get_mut(id) { tf.rot = crate::pose::euler_deg_to_quat(*euler); } }
    }
    sk.rebuild_worlds();
}

#[cfg(test)]
mod user_fk_tests {
    #[test]
    fn unity_euler_round_trip() {
        for e in [[10.0f32, 20.0, 30.0], [-45.0, 80.0, 5.0], [0.0, -170.0, 60.0], [89.0, 0.0, -30.0]] {
            let q = crate::pose::euler_deg_to_quat(e);
            let back = crate::pose::euler_deg_to_quat(crate::pose::quat_to_unity_euler(q));
            let dot: f32 = (0..4).map(|i| q[i] * back[i]).sum();
            assert!(dot.abs() > 0.9999, "{e:?} -> {:?}", crate::pose::quat_to_unity_euler(q));
        }
    }
}

#[cfg(test)]
mod user_fk_card_tests {
    #[test]
    #[ignore = "OK base library + OK card: FK replaces the static pose rotation"]
    fn fk_on_ok_card() {
        let card = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/CrowdAPNG/C002.png");
        let mut s = crate::oklib::open_test_card(&card, 0).unwrap();
        s.refresh_static_interaction(0.);
        let before = s.body_bone_euler("cf_j_arm00_L");
        s.user_fk = vec![("cf_j_arm00_L".into(), [10., 25., -50.])];
        s.refresh_static_interaction(0.);
        let after = s.body_bone_euler("cf_j_arm00_L");
        let names: Vec<String> = s.body_skel.as_ref().map(|sk| sk.tfs.values().filter(|t| t.name.contains("arm00_L")).map(|t| t.name.clone()).collect()).unwrap_or_default();
        println!("before={before:?} after={after:?} arm tfs={names:?} root={:?}", s.body_skel.as_ref().and_then(crate::pose::animator_root_id));
        let a = after.unwrap();
        assert!((a[0] - 10.).abs() < 0.05 && (a[1] - 25.).abs() < 0.05 && (a[2] + 50.).abs() < 0.05);
    }
}

/// Studio IK: the listed effectors reach their positions (full weight); the others follow the solve.
/// Studio IK targets: 0..8 the FBBIK effectors, then the bend goals (left elbow, right elbow, left knee, right knee).
pub(crate) const STUDIO_BEND_FIRST: usize = 9;
pub(crate) const STUDIO_IK_TARGETS: usize = 13;

pub(crate) fn apply_studio_ik(sk: &mut crate::pose::Skeleton, solver: &mut Option<crate::finalik::IKSolverFullBodyBiped>, targets: &[(usize, [f32; 3])], rotations: &[(usize,[f32;4])], weights: &[f32]) {
    let Some(solver) = solver.as_mut() else { return; };
    if targets.is_empty() { return; }
    let mut ik = crate::finalik::IkSkeleton::new_batched(sk);
    // The game prefab binds effectors to its IK target objects; Studio IK gives the positions itself.
    for effector in solver.effectors.iter_mut() { effector.target = None; effector.position_weight = 0.; effector.rotation_weight = 0.; effector.position_offset = [0.; 3]; }
    // 9..12: elbow / knee targets bend the limbs (left arm, right arm, left leg, right leg = bend constraints 1..4).
    for bend in solver.bend_constraints.iter_mut() { bend.goal_position = None; bend.weight = 0.; }
    // HS2Studio6 IK weights: a target pulls (and turns its hand / foot) only that far. Twice as many weights as targets:
    // the second half are the rotation weights (HS2Studio6 位置／旋轉權重), otherwise a target turns as far as it pulls.
    let weight_of = |index: usize| targets.iter().position(|(i, _)| *i == index).and_then(|n| weights.get(n)).copied().unwrap_or(1.).clamp(0., 1.);
    let rotation_weight_of = |index: usize| {
        if weights.len() != 2 * targets.len() { return weight_of(index); }
        targets.iter().position(|(i, _)| *i == index).and_then(|n| weights.get(targets.len() + n)).copied().unwrap_or(1.).clamp(0., 1.)
    };
    for (index, position) in targets {
        let w = weight_of(*index);
        if *index >= STUDIO_BEND_FIRST {
            if let Some(bend) = solver.bend_constraints.get_mut(*index - STUDIO_BEND_FIRST + 1) { bend.goal_position = Some(*position); bend.weight = w; }
        } else if let Some(effector) = solver.effectors.get_mut(*index) { effector.position = *position; effector.position_weight = w; }
    }
    for (index, rotation) in rotations {
        if let Some(effector)=solver.effectors.get_mut(*index) { effector.rotation=*rotation; effector.rotation_weight=rotation_weight_of(*index); }
    }
    solver.update(&mut ik);
    ik.sk.rebuild_worlds();
}

#[cfg(test)]
mod studio_ik_card_tests {
    #[test]
    #[ignore = "OK base library + OK card + shared resources: an IK target moves the hand there"]
    fn left_hand_reaches_target() {
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let card = manifest.join("../../Content/CharacterCards/CrowdAPNG/C002.png");
        let root = manifest.join("../../Content/IndependentResources/base_v1/paired");
        let mut s = crate::oklib::open_test_card(&card, 0).unwrap();
        s.refresh_static_interaction(0.);
        s.prepare_studio_ik(&root).unwrap();
        let hand = s.ik_effector_position(5).unwrap();
        let foot = s.ik_effector_position(8).unwrap();
        let target = [hand[0] + 0.10, hand[1] + 0.05, hand[2] - 0.08];
        s.studio_ik = vec![(5, target)];
        s.refresh_static_interaction(0.);
        let reached = s.ik_effector_position(5).unwrap();
        let foot_after = s.ik_effector_position(8).unwrap();
        let d = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        println!("hand {hand:?} -> {reached:?} target {target:?} miss {:.4} m; right foot moved {:.4} m", d(reached, target), d(foot, foot_after));
        assert!(d(reached, target) < 0.01);
        s.studio_ik.clear();
        s.refresh_static_interaction(0.);
        assert!(d(s.ik_effector_position(5).unwrap(), hand) < 0.001, "clearing IK restores the hand");
        // A bend goal (9: left elbow) turns the elbow towards it while the hand stays on its target.
        let elbow = s.ik_effector_position(9).unwrap();
        s.studio_ik = vec![(5, target)];
        s.refresh_static_interaction(0.);
        let free = s.ik_effector_position(9).unwrap();
        s.studio_ik = vec![(5, target), (9, [elbow[0], elbow[1] - 0.3, elbow[2] - 0.3])];
        s.refresh_static_interaction(0.);
        let bent = s.ik_effector_position(9).unwrap();
        let hand_bent = s.ik_effector_position(5).unwrap();
        println!("elbow {elbow:?}: free {free:?}, with bend goal {bent:?} (moved {:.4} m), hand miss {:.4} m", d(free, bent), d(hand_bent, target));
        assert!(d(free, bent) > 0.01 && d(hand_bent, target) < 0.01);
    }
}


#[cfg(test)]
mod hair_parent_chain_tests {
    /// Hair parented under cf_J_FaceUp_ty (ChaFileHair parts) is solved on the attachment chain at open: its vertices
    /// are at head height, not in the head-local frame at the origin (the card reader drew them at the feet).
    #[test]
    fn vanilla_hair_is_placed_on_the_head_at_open() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/CrowdAPNG");
        let mut checked = 0;
        for n in 0..30 {
            let card = dir.join(format!("C{n:03}.png"));
            if !card.is_file() { continue; }
            let Ok(s) = crate::oklib::open_test_card(&card, 0) else { continue };
            for p in s.parts.iter().filter(|p| p.role.starts_with("hair") && p.runtime_accessory.as_ref().is_some_and(|r| r.parent_key == "cf_J_FaceUp_ty")) {
                let top = p.positions.iter().map(|v| v[1]).fold(f32::MIN, f32::max);
                assert!(top > 1.0, "{} {}: hair top at {top} m", card.display(), p.name);
                checked += 1;
            }
            if checked > 0 { break; }
        }
        assert!(checked > 0, "no crowd card with ChaFileHair hair under cf_J_FaceUp_ty");
    }
}

#[cfg(test)]
mod studio_pose_rotation_tests {
    #[test]
    #[ignore = "OK base library and C002 card: wrist orientation and saved neck"]
    fn rotations_survive_pose_and_clear() {
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut s = crate::oklib::open_test_card(
            &manifest.join("../../Content/CharacterCards/CrowdAPNG/C002.png"),
            0,
        )
        .unwrap();
        s.refresh_static_interaction(0.);
        s.prepare_studio_ik(&manifest.join("../../Content/IndependentResources/base_v1/paired"))
            .unwrap();
        let target = s.ik_effector_position(5).unwrap();
        let q = crate::pose::euler_deg_to_quat([34., -55., 72.]);
        s.studio_ik = vec![(5, target)];
        s.studio_ik_rotations = vec![(5, q)];
        s.refresh_static_interaction(0.);
        let mut ik = crate::finalik::IkSkeleton::new(s.body_skel.as_mut().unwrap());
        let got = ik.world_rot("cf_j_hand_L").unwrap();
        let dot = |a: [f32; 4], b: [f32; 4]| (0..4).map(|i| a[i] * b[i]).sum::<f32>().abs();
        println!("wrist expected {q:?} actual {got:?}");
        assert!(dot(q, got) > 0.9999);
        let reached = s.ik_effector_position(5).unwrap();
        assert!(
            (0..3)
                .map(|i| (reached[i] - target[i]).powi(2))
                .sum::<f32>()
                .sqrt()
                < 0.01
        );
        let fixed = [
            crate::pose::euler_deg_to_quat([-15., 25., 8.]),
            crate::pose::euler_deg_to_quat([12., -18., -7.]),
        ];
        s.head_look.fixed = Some(fixed);
        s.refresh_static_interaction(0.);
        for (name, q) in ["cf_j_neck", "cf_j_head"].into_iter().zip(fixed) {
            assert!(
                dot(
                    q,
                    s.body_skel
                        .as_ref()
                        .unwrap()
                        .tfs
                        .values()
                        .find(|tf| tf.name == name)
                        .unwrap()
                        .rot
                ) > 0.99999
            );
        }
        for live in [false, true] {
            let mut body = s.shape_body.clone();
            let face = s.shape_face.clone();
            assert!(!body.is_empty());
            body[0] = if body[0] > 0.5 {
                body[0] - 0.02
            } else {
                body[0] + 0.02
            };
            if live {
                s.apply_shape_live(&body, &face);
            } else {
                s.apply_shape(&body, &face);
            }
            for (name, q) in ["cf_j_neck", "cf_j_head"].into_iter().zip(fixed) {
                assert!(
                    dot(
                        q,
                        s.body_skel
                            .as_ref()
                            .unwrap()
                            .tfs
                            .values()
                            .find(|tf| tf.name == name)
                            .unwrap()
                            .rot
                    ) > 0.99999,
                    "shape rebuild lost FIX for {name}, live={live}"
                );
            }
        }
        let before = s.studio_ik.clone();
        let s_ptr = &mut s as *mut _;
        let bad = [0.; 4];
        let enabled = [1u8];
        let index = [5i32];
        assert_eq!(
            unsafe {
                crate::ffi::ok_session_set_studio_ik_pose(
                    s_ptr,
                    index.as_ptr(),
                    target.as_ptr(),
                    bad.as_ptr(),
                    enabled.as_ptr(),
                    1,
                )
            },
            -1
        );
        assert_eq!(s.studio_ik, before);
        assert_eq!(s.studio_ik_rotations, vec![(5, q)]);
        assert_eq!(
            unsafe { crate::ffi::ok_session_set_studio_fixed_neck(s_ptr, std::ptr::null(), 0) },
            0
        );
        assert_eq!(
            unsafe {
                crate::ffi::ok_session_set_studio_ik(s_ptr, std::ptr::null(), std::ptr::null(), 0)
            },
            0
        );
        assert!(s.studio_ik_rotations.is_empty());
        s.refresh_static_interaction(0.);
        assert!(s.head_look.fixed.is_none());
        let head = s
            .body_skel
            .as_ref()
            .unwrap()
            .tfs
            .values()
            .find(|tf| tf.name == "cf_j_head")
            .unwrap()
            .rot;
        assert!(dot(head, fixed[1]) < 0.999);
    }
}

#[cfg(test)]
#[test]
#[ignore="base library: 3800 saved neck FK and source camera"]
fn scene_3800_neck_fk_overrides_saved_fix() {
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../");
    let lib=root.join("Content/IndependentResources/base_v1");
    let bytes=std::fs::read(lib.join("studio/samples/koikatu_cs0003800.png")).unwrap();
    let scene=crate::studio_scene::read(&bytes).unwrap();
    let camera=scene.camera.as_ref().unwrap();
    assert!((camera.fov-27.3473415).abs()<0.00001);
    assert!((camera.rotate[2]-55.250511).abs()<0.00001);
    let object=scene.objects.iter().find(|o|matches!(o,crate::studio_scene::Object::Character{key:37,..})).unwrap();
    let crate::studio_scene::Object::Character{fk,neck,active_fk,enable_fk,..}=object else{unreachable!()};
    assert!(*enable_fk&&active_fk[1]);
    let fixed:&[[f32;4]]= &neck.as_ref().unwrap().rotations;
    let path=root.join("Saved/OKStudio/3800-neck-source.png");std::fs::write(&path,crate::studio_scene::card_bytes(&bytes,object).unwrap()).unwrap();
    let mut s=open(&lib,Some(&path),0).unwrap();
    s.head_look.fixed=Some(fixed.try_into().unwrap());
    s.user_fk=[(1,"cf_j_head"),(2,"cf_j_neck")].into_iter().map(|(id,name)|
        (name.to_owned(),fk.iter().find(|(n,_)|*n==id).unwrap().1.rot)).collect();
    let expected=s.user_fk.clone();
    for mode in 0..3 {
        if mode==0{s.refresh_static_interaction(0.);}
        else {let mut values=s.shape_body.clone();values[0]=(values[0]+0.03).min(0.99);let face=s.shape_face.clone();if mode==1{s.apply_shape(&values,&face);}else{s.apply_shape_live(&values,&face);}}
        let sk=s.body_skel.as_ref().unwrap();
        for (name,euler) in &expected {
            let actual=sk.tfs.values().find(|t|t.name==*name).unwrap().rot;let q=crate::pose::euler_deg_to_quat(*euler);
            assert!(actual.iter().zip(q).map(|(a,b)|a*b).sum::<f32>().abs()>0.99999,"mode={mode} {name}");
            println!("3800 mode={mode} {name} expected={q:?} actual={actual:?}");
        }
    }
    s.user_fk.clear();s.refresh_static_interaction(0.);
    for (name,q) in ["cf_j_neck","cf_j_head"].into_iter().zip(fixed) {
        let actual=s.body_skel.as_ref().unwrap().tfs.values().find(|t|t.name==name).unwrap().rot;
        assert!(actual.iter().zip(q).map(|(a,b)|a*b).sum::<f32>().abs()>0.99999,"FIX resumes after clearing FK");
    }
}

#[cfg(test)]
#[test]
fn native_face_overlay_colors_survive_legacy_snapshot_transport() {
    let lip=[0.8864779,0.6661562,0.7498654,0.08616342];let cheek=[1.,0.6862745,0.6862745,0.12];
    for shader in ["Koikano/main_skin","Shader Forge/main_skin"] {
        let mesh=ExtractedMesh{name:"cf_O_face".into(),mat:Some(crate::unity::MeshMaterial{shader:shader.into(),
            colors:[("_overcolor1".into(),lip),("_overcolor2".into(),cheek)].into(),..Default::default()}),..Default::default()};
        let part=SessionPart::from_mesh("head",&mesh,"opaque",false);
        assert_eq!(part.overcolor,[1.,1.,1.,0.]);
        assert_eq!(part.draw_overlay_color(0),lip);assert_eq!(part.draw_overlay_color(1),cheek);
        let bytes=bincode::serialize(&PartBlob::from_part(&part)).unwrap();
        let mut restored=bincode::deserialize::<PartBlob>(&bytes).unwrap().into_part();
        assert_eq!(restored.draw_overlay_color(0),lip);assert_eq!(restored.draw_overlay_color(1),cheek);
        restored.source_material.as_mut().unwrap().colors.remove("_overcolor1");
        assert_eq!(restored.draw_overlay_color(0),restored.overcolor);
        let mut body=SessionPart::from_mesh("body",&mesh,"opaque",false);body.overcolor=[0.4,0.2,0.1,0.3];
        assert_eq!(body.draw_overlay_color(0),body.overcolor,"body nipple transport remains authoritative");
    }
}

/// OK_ACC_PART_PROFILE=<frames>: print each accessory part's average solve time every that many of its frames.
fn acc_part_profile_every() -> Option<u32> {
    static EVERY: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *EVERY.get_or_init(|| std::env::var("OK_ACC_PART_PROFILE").ok().and_then(|v| v.parse().ok()).filter(|&n: &u32| n > 0))
}

/// OK_ACC_SHARED_SOLVE=0: every renderer of a multi-renderer prefab solves its DynamicBones on its own (diagnostic).
fn acc_shared_solve() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("OK_ACC_SHARED_SOLVE").ok().as_deref() != Some("0"))
}

#[cfg(test)]
mod jump_probe_tests {

    /// Digest of everything a part draws with (material values, textures, visibility, draw order), one line per part.
    pub(crate) fn part_material_digests(s: &crate::session::OkSession) -> Vec<String> {
        use std::hash::{Hash, Hasher};
        let h = |b: &[u8]| { let mut x = std::collections::hash_map::DefaultHasher::new(); b.hash(&mut x); x.finish() };
        let ho = |b: &Option<Vec<u8>>| b.as_deref().map(h).unwrap_or(0);
        s.parts.iter().map(|p| {
            let mut tex = String::new();
            for (k, v) in &p.shader_textures { tex += &format!("{k}:{:016x},", h(v)); }
            let mat = p.source_material.as_ref().map(|m| serde_json::to_string(m).unwrap_or_default()).unwrap_or_default();
            let vals = format!("{:?}", ((p.render_visible, p.draw_layer, &p.blend, p.shader_kind, p.unlit, p.overcolor, p.overcolor2,
                p.shadow_color, p.line_color), (p.main_tex_st, p.alpha_mask_st, p.specular_color, p.metallic, p.smoothness,
                p.specular_power, p.tex1_mask, p.line_tex_on, &p.runtime_textures)));
            format!("{} {} vals={:016x} mat={:016x} png={:016x} amask={:016x} over={:016x}/{:016x} vc={:016x} tex=[{tex}]",
                p.role, p.name, h(vals.as_bytes()), h(mat.as_bytes()), ho(&p.png), ho(&p.alpha_mask), ho(&p.overtex_png),
                ho(&p.overtex2_png), h(&p.vertex_colors.iter().flatten().copied().collect::<Vec<u8>>()))
        }).collect()
    }

    /// Opening the same card and outfit again gives the same parts: material values, textures, visibility and draw order
    /// (each HashMap gets new random keys, so an iteration-order dependence shows up within one process too). Cards:
    /// OK_DET_CARDS="<card>|<outfit index>;..." or a few CrowdAPNG ones (qipao, nine tails, bunny pantyhose layers).
    #[test]
    #[ignore="local OK cards (CrowdAPNG) or OK_DET_CARDS"]
    fn reopening_a_card_gives_the_same_parts() {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Content/CharacterCards/CrowdAPNG/");
        let list = std::env::var("OK_DET_CARDS").unwrap_or_else(|_| ["C074.png|0", "C011.png|0", "C088.png|6", "C006.png|3", "C000.png|4"]
            .iter().map(|c| format!("{root}{c}")).collect::<Vec<_>>().join(";"));
        let runs: usize = std::env::var("OK_DET_RUNS").ok().and_then(|v| v.parse().ok()).unwrap_or(3);
        let mut bad = Vec::new();
        for item in list.split(';').filter(|s| !s.is_empty()) {
            let (card, outfit) = item.rsplit_once('|').map(|(c, o)| (c, o.parse().unwrap_or(0))).unwrap_or((item, 0));
            let mut first: Option<Vec<String>> = None;
            for run in 0..runs {
                let game = std::ffi::CString::new("").unwrap(); let c = std::ffi::CString::new(card).unwrap();
                let mut out = std::ptr::null_mut(); let mut err = [0i8; 512];
                let r = unsafe { crate::ffi::session_open(game.as_ptr(), c.as_ptr(), outfit, &mut out, err.as_mut_ptr(), 512) };
                assert_eq!(r, 0, "{card}: {}", unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
                let d = part_material_digests(unsafe { &*out });
                unsafe { crate::ffi::session_free(out); }
                match &first {
                    None => first = Some(d),
                    Some(f) if *f != d => {
                        let diff: Vec<_> = f.iter().zip(&d).filter(|(a, b)| a != b).map(|(a, b)| format!("{a}\n  vs {b}")).take(3).collect();
                        bad.push(format!("{card} outfit {outfit} run {run}: {} parts vs {}\n{}", f.len(), d.len(), diff.join("\n")));
                        break;
                    }
                    _ => {}
                }
            }
            eprintln!("DET {card} outfit {outfit}: {} parts, {runs} opens", first.as_ref().map_or(0, |f| f.len()));
        }
        assert!(bad.is_empty(), "reopening differs:\n{}", bad.join("\n"));
    }

    /// A failed save of an edited OK card (the reader's 另存: remake from the library, its zipmods absent) must not stop the
    /// card itself from opening afterwards in the same process (tester 2026-11-16: alice outfit 0 then lacked
    /// `okLt override abdata/chara/hibari/hibari.unity3d`). OK_REMAKE_CARD overrides the card.
    #[test]
    /// Set OK_BASE_LIBRARY to the base library, or `configured_library()` finds none, the first open
    /// returns r=1 and this fails in 0.08 s at the `before` assert — which reads exactly like a
    /// regression in the code under test (f-sceneload lost time to this on 2026-11-17).
    #[ignore="local OK card (StreetHeroines/alice.png) and OK_BASE_LIBRARY=<base_v1>"]
    fn failed_remake_leaves_the_card_openable() {
        let card = std::env::var("OK_REMAKE_CARD").unwrap_or_else(|_|
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../Content/CharacterCards/StreetHeroines/alice.png").to_owned());
        let open = |what: &str| {
            let game = std::ffi::CString::new("").unwrap(); let c = std::ffi::CString::new(card.as_str()).unwrap();
            let mut out = std::ptr::null_mut(); let mut err = [0i8; 1024];
            let r = unsafe { crate::ffi::session_open(game.as_ptr(), c.as_ptr(), 0, &mut out, err.as_mut_ptr(), 1024) };
            let msg = unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy().into_owned();
            if r == 0 { unsafe { crate::ffi::session_free(out); } }
            eprintln!("REMAKE {what}: r={r} {msg}");
            (r, msg)
        };
        assert_eq!(open("before").0, 0);
        let dir = std::env::temp_dir().join(format!("ok-remake-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let edited = dir.join("edited.png");
        std::fs::copy(&card, &edited).unwrap();
        // (made from the card data alone, as a save did before an edited OK card kept its own pack: fails without the
        // card's zipmods)
        let lib = crate::oklib::configured_library().unwrap();
        let r = crate::oklib::remake_from_card_data(&lib, std::path::Path::new("X:/NoGame"), &edited);
        eprintln!("REMAKE save: {:?}", r.as_ref().map(|m| m.0.clone()));
        assert!(r.is_err(), "the remake from card data alone was expected to fail without the zipmods");
        let (after, text) = open("after");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(after, 0, "the card no longer opens after the failed save: {text}");
    }

    /// The reader's save of an edited OK card (ok_okcard_make) on a machine without the card's third-party zipmods: the
    /// card keeps its own pack and answers, and every outfit of the saved card opens. OK_REMAKE_CARD overrides the card.
    #[test]
    #[ignore="local OK card (StreetHeroines/alice.png) and base library"]
    fn edited_ok_card_saves_without_its_zipmods() {
        std::env::set_var("OK_GAME_ROOT", "X:/NoGame");
        let card = std::env::var("OK_REMAKE_CARD").unwrap_or_else(|_|
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../Content/CharacterCards/StreetHeroines/alice.png").to_owned());
        let dir = std::env::temp_dir().join(format!("ok-resave-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (edited, out) = (dir.join("edited.png"), dir.join("out.png"));
        std::fs::copy(&card, &edited).unwrap();
        let (c, o) = (std::ffi::CString::new(edited.to_string_lossy().as_ref()).unwrap(), std::ffi::CString::new(out.to_string_lossy().as_ref()).unwrap());
        let mut msg = [0i8; 2048];
        let r = unsafe { crate::ffi::ok_okcard_make(std::ptr::null(), c.as_ptr(), o.as_ptr(), msg.as_mut_ptr(), 2048) };
        let text = unsafe { std::ffi::CStr::from_ptr(msg.as_ptr()) }.to_string_lossy().into_owned();
        eprintln!("RESAVE save: r={r} {text}");
        assert_eq!(r, 0, "{text}");
        let (src, made) = (std::fs::read(&card).unwrap(), std::fs::read(&out).unwrap());
        for kind in [crate::oklib::PACK_CHUNK, crate::tree_answers::CHUNK] {
            assert!(crate::oklib::png_chunk(&src, kind) == crate::oklib::png_chunk(&made, kind), "{} changed", String::from_utf8_lossy(kind));
        }
        assert_eq!(crate::oklib::card_identity(&src), crate::oklib::card_identity(&made), "identity changed");
        let outfits = crate::tree_answers::outfit_count(&made) as i32;
        for outfit in 0..outfits {
            let game = std::ffi::CString::new("").unwrap();
            let mut s = std::ptr::null_mut(); let mut err = [0i8; 1024];
            let r = unsafe { crate::ffi::session_open(game.as_ptr(), o.as_ptr(), outfit, &mut s, err.as_mut_ptr(), 1024) };
            assert_eq!(r, 0, "outfit {outfit}: {}", unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
            unsafe { crate::ffi::session_free(s); }
        }
        eprintln!("RESAVE {outfits} outfits open");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// OK_DET_CARD=<OK card> OK_DET_OUTFIT=<index>: prints the part material digests of one open (run it in several processes
    /// and compare: HashMap iteration order differs between processes).
    #[test]
    #[ignore="local OK card via OK_DET_CARD"]
    fn material_digest_dump() {
        let card = std::env::var("OK_DET_CARD").unwrap();
        let outfit: i32 = std::env::var("OK_DET_OUTFIT").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        let game = std::ffi::CString::new("").unwrap(); let c = std::ffi::CString::new(card).unwrap();
        let mut out = std::ptr::null_mut(); let mut err = [0i8; 512];
        let r = unsafe { crate::ffi::session_open(game.as_ptr(), c.as_ptr(), outfit, &mut out, err.as_mut_ptr(), 512) };
        assert_eq!(r, 0, "{}", unsafe { std::ffi::CStr::from_ptr(err.as_ptr()) }.to_string_lossy());
        for l in part_material_digests(unsafe { &*out }) { eprintln!("DIGEST {l}"); }
        if let Ok(w) = std::env::var("OK_DET_PART") { for p in &unsafe { &*out }.parts { if p.name == w { eprintln!("PART {} layer={} blend={} kind={} mat={}", p.name, p.draw_layer, p.blend, p.shader_kind, p.source_material.as_ref().map(|m| serde_json::to_string(m).unwrap_or_default()).unwrap_or_default()); } } }
        unsafe { crate::ffi::session_free(out); }
    }

    /// The qipao of C074 outfit index 0 (the reader's 服裝 1; CrowdAPNG; OK_SKIRT_CARD overrides): standing at rest, its back skirt chain settles as
    /// the game's does (CharaStudio, kks encore.png outfit 0, transforms after WaitForEndOfFrame, frames 1..60 equal).
    /// The game bends it low (-16.2° at the third joint); PhysX bent every joint about -7° and her buttocks showed
    /// through the back panel. Any change to the clothes' solver must keep these angles.
    #[test]
    #[ignore="local OK card C074 (CrowdAPNG) or OK_SKIRT_CARD"]
    fn qipao_back_skirt_settles_as_the_game() {
        let card=std::env::var("OK_SKIRT_CARD").unwrap_or_else(|_|concat!(env!("CARGO_MANIFEST_DIR"),"/../../Content/CharacterCards/CrowdAPNG/C074.png").to_string());
        let game=std::ffi::CString::new("").unwrap();let c=std::ffi::CString::new(card.clone()).unwrap();
        let mut out=std::ptr::null_mut();let mut err=[0i8;512];
        let r=unsafe{crate::ffi::session_open(game.as_ptr(),c.as_ptr(),0,&mut out,err.as_mut_ptr(),512)};
        assert_eq!(r,0,"{}",unsafe{std::ffi::CStr::from_ptr(err.as_ptr())}.to_string_lossy());
        let s=unsafe{&mut *out};
        // Her rest pose each frame, then her clothes chains (as the reader's T-pose): the game's DynamicBone without a host.
        for _ in 0..120 { s.reset_animator_pose(); s.update_clothes_dynamics(1.0/60.0); }
        let native=[("cf_j_sk_04_00",-2.2337f32),("cf_j_sk_04_01",-3.1237),("cf_j_sk_04_02",-16.2113),("cf_j_sk_04_03",0.0)];
        let mut bad=Vec::new();
        for (bone,want) in native {
            let got=s.body_bone_euler(bone).unwrap_or_else(||panic!("{bone} missing"));
            eprintln!("QIPAO {bone} x={:.4} (game {want:.4})",got[0]);
            if (got[0]-want).abs()>0.05 { bad.push(format!("{bone} {:.4} vs game {want:.4}",got[0])); }
        }
        unsafe{crate::ffi::session_free(out);}
        assert!(bad.is_empty(),"back skirt chain differs from the game: {bad:?}");
    }

    /// OK_JUMP_CARD / OK_JUMP_OUTFIT as jump_probe: after two frames of the jump, every DynamicBone chain (clothes and
    /// private accessory/hair rigs) whose frames are flattened (dbone::frame_flatness under OK_FLAT_REPORT, default 0.3)
    /// and the outfit's ABMX scales near 0.
    #[test]
    #[ignore="local OK card via OK_JUMP_CARD"]
    fn flat_chain_scan() {
        let card=std::env::var("OK_JUMP_CARD").unwrap();
        let outfit:i32=std::env::var("OK_JUMP_OUTFIT").ok().and_then(|v|v.parse().ok()).unwrap_or(0);
        let report:f32=std::env::var("OK_FLAT_REPORT").ok().and_then(|v|v.parse().ok()).unwrap_or(0.3);
        let game=std::ffi::CString::new("").unwrap();let c=std::ffi::CString::new(card.clone()).unwrap();
        let mut out=std::ptr::null_mut();let mut err=[0i8;512];
        let r=unsafe{crate::ffi::session_open(game.as_ptr(),c.as_ptr(),outfit,&mut out,err.as_mut_ptr(),512)};
        assert_eq!(r,0,"{}",unsafe{std::ffi::CStr::from_ptr(err.as_ptr())}.to_string_lossy());
        let s=unsafe{&mut *out};
        for b in &s.abm { let d=b.for_coord(0); if d.scale.iter().any(|v|v.abs()<0.1) { eprintln!("SCAN abm {} scale={:?}",b.name,d.scale); } }
        let clip=std::ffi::CString::new("states:controller@5B22637573746F6D2F637573746F6D706F73652E756E6974793364222C22637573746F6D5F706F7365222C22222C22225D|custom_pose / [Controller layer 0] Base Layer.Stand_D_01").unwrap();
        let root=std::ffi::CString::new(std::env::var("OK_BASE_LIBRARY").unwrap()+"/paired").unwrap();unsafe{assert_eq!(crate::ffi::ok_select_common_animation(s,root.as_ptr(),clip.as_ptr()),0);}
        for f in 1..=2 { s.apply_anim_frame(f as f32/60.0,1.0/60.0); }
        let mut sets:Vec<(String,&crate::dbone::AttachedDynamicSet)>=Vec::new();
        if let Some((_,st))=s.clothes_dynamic_runtime.as_ref() { sets.push(("clothes".into(),st)); }
        for p in &s.parts { if let Some(st)=p.runtime_accessory.as_ref().and_then(|r|r.state.as_ref()) { sets.push((p.name.clone(),st)); } }
        let mut chains=0;
        for (part,st) in sets { for (name,flat,shortest) in st.chain_flatness() { chains+=1; if flat<report { eprintln!("SCAN chain part={part} root={name} flat={flat:.4} shortest={shortest:.4} collapsed={}",flat<crate::dbone::COLLAPSED_FLATNESS); } } }
        eprintln!("SCAN chains={chains}");
        unsafe{crate::ffi::session_free(out);}
    }
    /// OK_TIE_CARD=<OK card> (OK_BASE_LIBRARY set): open as the reader does, step OK_TIE_FRAMES frames, then print each
    /// accessory chain (colliders it really has) and, for the parts named in OK_TIE_PARTS (comma, substring), the
    /// front-most vertex near the midline per 2 cm height band: is an accessory in front of the clothes over it?
    #[test]
    #[ignore="local OK card via OK_TIE_CARD"]
    fn tie_probe() {
        let card=std::env::var("OK_TIE_CARD").unwrap();
        let game=std::ffi::CString::new("").unwrap();let c=std::ffi::CString::new(card).unwrap();
        let mut out=std::ptr::null_mut();let mut err=[0i8;512];
        let r=unsafe{crate::ffi::session_open(game.as_ptr(),c.as_ptr(),0,&mut out,err.as_mut_ptr(),512)};
        assert_eq!(r,0,"{}",unsafe{std::ffi::CStr::from_ptr(err.as_ptr())}.to_string_lossy());
        let s=unsafe{&mut *out};
        let frames:usize=std::env::var("OK_TIE_FRAMES").ok().and_then(|v|v.parse().ok()).unwrap_or(120);
        let dt=1.0/60.0;let mut t=0.0f32;
        let rt:Vec<usize>=(0..s.parts.len()).filter(|i|s.parts[*i].runtime_accessory.is_some()).collect();
        for _ in 0..frames { t+=dt;s.update_dynamic_accessories(dt); }
        let _=t;s.skin_all();let _=s.query_private_geometries(&rt);
        let flags=s.collider_settings.resolve(false,s.collider_overrides);
        eprintln!("BODY colliders={} flags={:?} body_skel={}",s.body_colliders.count(),flags,s.body_skel.is_some());
        if let Some(b)=s.body_skel.as_ref() {
            let has=|n:&str|b.tfs.values().any(|t|t.name==n);
            eprintln!("BODY tfs={} cf_j_root={} cf_hit_bust02_L={} cf_hit_spine03={} frame_bones={}",b.tfs.len(),has("cf_j_root"),has("cf_hit_bust02_L"),has("cf_hit_spine03"),
                crate::dbone::CharacterColliderFrame::new(b,&s.body_colliders,flags).bone_ids().len());
        }
        for p in &s.parts { if let Some(st)=p.runtime_accessory.as_ref().and_then(|r|r.state.as_ref()) {
            if p.name.contains(&std::env::var("OK_TIE_CHAIN").unwrap_or("necktie".into())) { eprintln!("CHAINS {}\n{}",p.name,st.describe_chains()); }
        } }
        let wanted=std::env::var("OK_TIE_PARTS").unwrap_or("necktie,inner,jacket".into());
        for p in &s.parts {
            if !wanted.split(',').any(|w|p.name.contains(w)) { continue; }
            let mut bands:std::collections::BTreeMap<i32,f32>=Default::default();
            for v in &p.positions { if v[0].abs()<0.02 { let b=(v[1]/0.02).floor() as i32; let e=bands.entry(b).or_insert(f32::MIN); *e=e.max(v[2]); } }
            eprintln!("FRONT {} {}",p.name,bands.iter().map(|(b,z)|format!("{:.2}:{z:.3}",*b as f32*0.02)).collect::<Vec<_>>().join(" "));
        }
        unsafe{crate::ffi::session_free(out);}
    }
    /// OK_SCAN_DIR=<folder of OK cards> OK_SCAN_OUT=<file> (OK_BASE_LIBRARY set): open each card as the reader does and
    /// keep where every part with dynamics (hair, accessories, tails) is after the open. Run once per setting (e.g.
    /// OK_OPEN_COLLIDERS=0 and 1, separate processes), then OK_SCAN_A/OK_SCAN_B=<files> in `dynamics_open_compare`.
    #[test]
    #[ignore="local OK cards via OK_SCAN_DIR"]
    fn dynamics_open_scan() {
        let dir=std::path::PathBuf::from(std::env::var("OK_SCAN_DIR").unwrap());
        let mut cards:Vec<_>=std::fs::read_dir(&dir).unwrap().filter_map(|e|e.ok().map(|e|e.path())).filter(|p|p.extension().is_some_and(|x|x.eq_ignore_ascii_case("png"))).collect();
        cards.sort();
        // OK_SCAN_ONLY=C010,C027: those cards; OK_SCAN_FRAMES=N: then N frames of her accessory dynamics (1/60 s).
        if let Ok(only)=std::env::var("OK_SCAN_ONLY") {cards.retain(|p|only.split(',').any(|o|p.file_stem().is_some_and(|s|s.to_string_lossy()==o)));}
        let frames:usize=std::env::var("OK_SCAN_FRAMES").ok().and_then(|v|v.parse().ok()).unwrap_or(0);
        let mut all:Vec<(String,Vec<(usize,String,Vec<[f32;3]>)>)>=Vec::new();
        for card in cards {
            let game=std::ffi::CString::new("").unwrap();let c=std::ffi::CString::new(card.to_string_lossy().as_bytes()).unwrap();
            let mut out=std::ptr::null_mut();let mut err=[0i8;512];
            let r=unsafe{crate::ffi::session_open(game.as_ptr(),c.as_ptr(),0,&mut out,err.as_mut_ptr(),512)};
            let name=card.file_name().unwrap().to_string_lossy().into_owned();
            if r!=0 {eprintln!("SCAN {name} open failed: {}",unsafe{std::ffi::CStr::from_ptr(err.as_ptr())}.to_string_lossy());continue;}
            let s=unsafe{&mut *out};
            let rt:Vec<usize>=(0..s.parts.len()).filter(|i|s.parts[*i].runtime_accessory.is_some()).collect();
            for _ in 0..frames {s.update_dynamic_accessories(1.0/60.0);}
            s.skin_all();let _=s.query_private_geometries(&rt);
            let parts=rt.iter().map(|i|(*i,s.parts[*i].name.clone(),s.parts[*i].positions.clone())).collect();
            all.push((name,parts));
            unsafe{crate::ffi::session_free(out);}
        }
        std::fs::write(std::env::var("OK_SCAN_OUT").unwrap(),bincode::serialize(&all).unwrap()).unwrap();
        eprintln!("SCAN cards={}",all.len());
    }
    /// OK_BONES_CARD=<OK card> OK_BONES_NAMES=joint,_yure (OK_BASE_LIBRARY set): after the open (OK_BONES_FRAMES more frames of
    /// accessory dynamics), the world position of every simulated-set bone whose name contains one of the names, per part:
    /// to compare with the original's Studio dump (GamePoseProbe CardSweep .world.tsv).
    #[test]
    #[ignore="local OK card via OK_BONES_CARD"]
    fn dynamics_bone_dump() {
        let card=std::env::var("OK_BONES_CARD").unwrap();
        let names=std::env::var("OK_BONES_NAMES").unwrap_or("joint".into());
        let frames:usize=std::env::var("OK_BONES_FRAMES").ok().and_then(|v|v.parse().ok()).unwrap_or(0);
        let game=std::ffi::CString::new("").unwrap();let c=std::ffi::CString::new(card).unwrap();
        let mut out=std::ptr::null_mut();let mut err=[0i8;512];
        let r=unsafe{crate::ffi::session_open(game.as_ptr(),c.as_ptr(),0,&mut out,err.as_mut_ptr(),512)};
        assert_eq!(r,0,"{}",unsafe{std::ffi::CStr::from_ptr(err.as_ptr())}.to_string_lossy());
        let s=unsafe{&mut *out};
        for _ in 0..frames {s.update_dynamic_accessories(1.0/60.0);}
        if let Some(b)=s.body_skel.as_ref() {
            let listed=std::env::var("OK_BONES_BODY").ok();
            let body_names:Vec<&str>=match listed.as_deref() {Some(l)=>l.split(',').collect(),None=>vec!["cf_hit_bust02_L","cf_hit_bust02_R","cf_hit_bust00","cf_hit_shoulder_L","cf_hit_spine03","cf_hit_neck","cf_j_arm00_L","cf_j_head",
                "cf_d_bust00","cf_j_bust01_L","cf_j_bust02_L","cf_j_bust03_L","cf_s_bust01_L","cf_s_bust02_L","cf_s_bust03_L","cf_d_hit_bust_L"]};
            for n in body_names {
                for t in b.tfs.values().filter(|t|t.name==n) {
                    let parent=t.parent.and_then(|p|b.tfs.get(&p)).map(|p|p.name.as_str()).unwrap_or("-");
                    eprintln!("LOCAL {n} parent={parent} pos={:?} rot={:?} scale={:?}",t.pos,t.rot,t.scale);
                }
                if let Some(m)=b.world_tf(n) {
                    let col=|k:usize|(m[0][k]*m[0][k]+m[1][k]*m[1][k]+m[2][k]*m[2][k]).sqrt();
                    eprintln!("COLLIDERBONE {n} pos=({:.4}, {:.4}, {:.4}) scale=({:.4}, {:.4}, {:.4}) z_axis=({:.3}, {:.3}, {:.3})",m[0][3],m[1][3],m[2][3],col(0),col(1),col(2),m[0][2]/col(2),m[1][2]/col(2),m[2][2]/col(2));
                }
            }
        }
        for (i,p) in s.parts.iter().enumerate() {
            let Some(st)=p.runtime_accessory.as_ref().and_then(|r|r.dynamic_state()) else {continue};
            let mut rows:Vec<(String,[f32;3])>=st.skel.tfs.values().filter(|t|names.split(',').any(|n|t.name.contains(n))).map(|t|t.name.clone()).collect::<std::collections::BTreeSet<_>>()
                .into_iter().filter_map(|n|st.skel.world_tf(&n).map(|m|(n,[m[0][3],m[1][3],m[2][3]]))).collect();
            rows.sort_by(|a,b|a.0.cmp(&b.0));
            for (n,w) in rows {eprintln!("BONE part={i} {} {n} ({:.4}, {:.4}, {:.4})",p.name,w[0],w[1],w[2]);}
        }
        unsafe{crate::ffi::session_free(out);}
    }
    #[test]
    #[ignore="files from dynamics_open_scan via OK_SCAN_A/OK_SCAN_B"]
    fn dynamics_open_compare() {
        type Scan=Vec<(String,Vec<(usize,String,Vec<[f32;3]>)>)>;
        let read=|k:&str|->Scan{bincode::deserialize(&std::fs::read(std::env::var(k).unwrap()).unwrap()).unwrap()};
        let (a,b)=(read("OK_SCAN_A"),read("OK_SCAN_B"));
        let mut rows=Vec::new();
        for (card,parts) in &a {
            let Some((_,other))=b.iter().find(|(c,_)|c==card) else {eprintln!("CMP {card} missing in B");continue;};
            for (index,name,pa) in parts {
                let Some((_,_,pb))=other.iter().find(|(i,n,_)|i==index&&n==name) else {eprintln!("CMP {card} part {index} {name} missing in B");continue;};
                if pa.len()!=pb.len() {eprintln!("CMP {card} {name} vertex count {} vs {}",pa.len(),pb.len());continue;}
                let d:Vec<f32>=pa.iter().zip(pb).map(|(p,q)|((p[0]-q[0]).powi(2)+(p[1]-q[1]).powi(2)+(p[2]-q[2]).powi(2)).sqrt()).collect();
                let max=d.iter().copied().fold(0f32,f32::max);let moved=d.iter().filter(|v|**v>0.01).count();
                let finite=pb.iter().all(|v|v.iter().all(|x|x.is_finite()));
                rows.push((max,card.clone(),*index,name.clone(),moved,pa.len(),finite));
            }
        }
        rows.sort_by(|x,y|y.0.total_cmp(&x.0));
        for (max,card,index,name,moved,n,finite) in &rows {
            if *max>0.005||!finite {eprintln!("CMP max={max:.3} card={card} part={index} {name} moved>1cm={moved}/{n} finite={finite}");}
        }
        eprintln!("CMP parts={} changed>5mm={}",rows.len(),rows.iter().filter(|r|r.0>0.005).count());
    }
    /// OK_JUMP_CARD=<OK card> OK_JUMP_OUTFIT=<n> (OK_BASE_LIBRARY set): open as the reader does (no game root), play the
    /// jump demo ("Demo：蹦跳"; OK_JUMP_CLIP another) for OK_JUMP_FRAMES frames with the built-in solver, and report each
    /// part's farthest vertex from the hips. OK_JUMP_DESCRIBE=1 prints the clothes chains and skirt bone frames.
    #[test]
    #[ignore="local OK card via OK_JUMP_CARD"]
    fn jump_probe() {
        let card=std::env::var("OK_JUMP_CARD").unwrap();
        let outfit:i32=std::env::var("OK_JUMP_OUTFIT").ok().and_then(|v|v.parse().ok()).unwrap_or(0);
        let game=std::ffi::CString::new("").unwrap();let c=std::ffi::CString::new(card.clone()).unwrap();
        let mut out=std::ptr::null_mut();let mut err=[0i8;512];
        let r=unsafe{crate::ffi::session_open(game.as_ptr(),c.as_ptr(),outfit,&mut out,err.as_mut_ptr(),512)};
        assert_eq!(r,0,"{}",unsafe{std::ffi::CStr::from_ptr(err.as_ptr())}.to_string_lossy());
        let s=unsafe{&mut *out};
        for b in &s.abm { if b.name.contains("sk_") { eprintln!("abm {} {:?}",b.name,b.coord); } }
        let clip=std::ffi::CString::new(std::env::var("OK_JUMP_CLIP").unwrap_or("states:controller@5B22637573746F6D2F637573746F6D706F73652E756E6974793364222C22637573746F6D5F706F7365222C22222C22225D|custom_pose / [Controller layer 0] Base Layer.Stand_D_01".into())).unwrap();
        let root=std::ffi::CString::new(std::env::var("OK_BASE_LIBRARY").unwrap()+"/paired").unwrap();unsafe{assert_eq!(crate::ffi::ok_select_common_animation(s,root.as_ptr(),clip.as_ptr()),0);}
        let frames:usize=std::env::var("OK_JUMP_FRAMES").ok().and_then(|v|v.parse().ok()).unwrap_or(400);
        let dt=1.0/60.0;let mut t=0.0f32;
        let rt:Vec<usize>=(0..s.parts.len()).filter(|i|s.parts[*i].runtime_accessory.is_some()).collect();
        let mut worst:Vec<f32>=vec![0.;s.parts.len()];
        for f in 0..frames {
            t+=dt;s.apply_anim_frame(t,dt);
            if f==1 && std::env::var("OK_JUMP_DESCRIBE").is_ok() { if let Some((_,st))=s.clothes_dynamic_runtime.as_ref() {
                eprintln!("CLOTHES CHAINS\n{}",st.describe_chains());
                let mut names:Vec<&String>=st.skel.tfs.values().map(|t|&t.name).filter(|n|n.contains("_sk_")).collect();names.sort();names.dedup();
                for n in names { if let Some(m)=st.skel.world_tf(n) { let c=|k:usize|(m[0][k]*m[0][k]+m[1][k]*m[1][k]+m[2][k]*m[2][k]).sqrt(); eprintln!("BONE {n} pos=[{:.3},{:.3},{:.3}] scale=[{:.3},{:.3},{:.3}]",m[0][3],m[1][3],m[2][3],c(0),c(1),c(2)); } }
            } }
            s.skin_all();let _=s.query_private_geometries(&rt);
            let hip=crate::placement::bone_world(s.body_skel.as_ref(),s.head_skel.as_ref(),"cf_j_hips").map(|m|[m[0][3],m[1][3],m[2][3]]).unwrap_or([0.;3]);
            for (i,p) in s.parts.iter().enumerate() {
                let d=p.positions.iter().map(|v|((v[0]-hip[0]).powi(2)+(v[1]-hip[1]).powi(2)+(v[2]-hip[2]).powi(2)).sqrt()).fold(0f32,f32::max);
                if !d.is_finite()||d>worst[i]*1.5&&d>2.0 { eprintln!("frame {f} t={t:.3} part[{i}] {} far={d:.3} (prev worst {:.3})",p.name,worst[i]); }
                if d.is_finite()&&d>worst[i]{worst[i]=d;}
            }
        }
        for (i,p) in s.parts.iter().enumerate() { eprintln!("worst part[{i}] {} rt={} {:.3}",p.name,p.runtime_accessory.is_some(),worst[i]); }
        unsafe{crate::ffi::session_free(out);}
    }
}

impl OkSession {
    /// **饰品槽号 → `parts` 的索引。**
    ///
    /// `okAp` 里的槽号是**卡片**那一侧的（`Coordinate.accessory.parts[i]`），
    /// 而 `self.parts` 是**渲染器**那一侧的 —— **两个不同的索引空间**，
    /// 一个槽还可以有好几个 renderer。2026-12-11 第一版把两者当成同一个，
    /// 读数出口当场回 `why: "slot-not-an-accessory"` ⇒ 那正是它存在的理由。
    /// **只收 runtime 饰品的 parts**（每帧由动态骨那条路更新的那些）。
    /// **要「这一槽的所有 part，刚性的也算」用 [`Self::parts_of_accessory_slot_any`]**
    /// —— 2026-12-11：(i) 的 retarget 用了这一支去找刚性 part，与外层的
    /// `runtime_accessory.is_none()` 互斥 ⇒ 恒为空集 ⇒ 它从落地那天起一次都没跑过。
    pub(crate) fn parts_of_accessory_slot(&self, slot: usize) -> Vec<usize> {
        self.parts.iter().enumerate()
            .filter(|(_, p)| p.runtime_accessory.is_some())
            .filter(|(_, p)| p.source_property.as_deref()
                .and_then(crate::accessory_slot_from_property) == Some(slot))
            .map(|(i, _)| i).collect()
    }

    /// **这一槽的所有 part，刚性的也算。**
    /// 诊断与报告要用这一支：用上面那一支时，刚性槽回空，而
    /// `part_index`／`vtx_centroid`／`part_role` 全是 `null`
    /// ⇒ 读的人会以为「Rust 这一侧没有这个部件」，而其实有。
    pub(crate) fn parts_of_accessory_slot_any(&self, slot: usize) -> Vec<usize> {
        self.parts.iter().enumerate()
            .filter(|(_, p)| p.source_property.as_deref()
                .and_then(crate::accessory_slot_from_property) == Some(slot))
            .map(|(i, _)| i).collect()
    }
}

impl AccessoryRuntime {
    /// 这个饰品**解算後**的私有骨架（动态骨已经动过它的骨）。
    ///
    /// `state` 是这一帧步进过的那个；没有 `state`（还没建起来、或这一帧没解算）就回 `None`
    /// —— 回 `source.smr_skel` 那个**未解算**的会让子饰品挂在旧位置上，
    /// 而那正是「回一个看起来像成功的值」。
    pub(crate) fn solved_rig(&self) -> Option<&Skeleton> {
        self.state.as_ref().map(|s| &s.skel)
    }
}

impl OkSession {
    /// **挂到别的饰品那一格的读数出口**（完成定义的第三条腿）。
    ///
    /// 理由：**「画面上看得到」若是唯一证据，那一格就只有一个证据** ——
    /// 画面可以因为任何别的原因看起来对（位置巧合、被挡住、我们画了另一个东西）
    /// ⇒ 要有一个**与画面独立**的读数指着同一件事。
    ///
    /// `rows` 是这一套收进来的条目数；`solved` 是其中**真的拿到父饰品解算後挂点**的那几个
    /// （拿不到就留 `None`、走既有那条路 ⇒ 两个数不一样时，画面上那几个没有挂上去）。
    /// **①：静止时也套用一次。**
    ///
    /// **挂接是几何的、不是动态的** ⇒ 父饰品在静止姿势下那根骨也有明确位置。
    /// 而读卡器的**预设状态就是静止**（开一张卡、翻一张卡，多数时候没有动画在播）
    /// ⇒ 不做这一刀，这个功能**对多数使用者在多数时候什么都不做**。
    ///
    /// **接缝**：这里呼叫的 `acc_parent_bone_world` **正是每帧那条路用的同一支几何**
    /// ⇒ 静止时的位置与「开始播放後第一帧」的位置**由构造相同**，
    /// 使用者按下播放的瞬间不会看到子饰品跳一下。（而那一条仍要量，不是只靠构造。）
    /// 有几个 part 身上带着 `ext_parent_world` —— 给上面那支 FFI 回报用，
    /// **而「写进去了」与「画出来动了」是两件事**，所以它只报前者。
    /// 顶点质心 —— 给上面那条验收腿用。空的回 `[0,0,0]`，而 `vtx_count` 会说它是空的
    /// （**一个 `[0,0,0]` 有两个意思，所以数量一起印**）。
    /// UE 用这个数决定「要不要重传一帧」。
    ///
    /// **2026-12-11：它原本只数 runtime 子 ⇒ 只有刚性子的那张卡回 0**
    /// ⇒ UE 那个 `if (Rested > 0)` 的 refresh 分支不进
    /// （`okAp reparent` 锚响了 3 次，而 `OK okAp applied at rest` 一行都没印 ⇒ 就是这样来的）
    /// ⇒ **把搬过的刚性子也算进去**。
    pub(crate) fn ext_parent_part_count(&self) -> i32 {
        let runtime = self.parts.iter().filter(|p| p.runtime_accessory.as_ref()
            .is_some_and(|r| r.ext_parent_world.is_some())).count();
        let moved = self.parts.iter().filter(|p| p.rigid_follow_orig.is_some()).count();
        (runtime + moved) as i32
    }

    pub(crate) fn apply_acc_parents_at_rest(&mut self) {
        if self.acc_parents.is_empty() { return }
        let want: Vec<(usize, crate::pose::Mat4)> = self.acc_parents.iter()
            .filter_map(|e| {
                let w = self.acc_parent_bone_world(&e.bone)?;
                Some(self.parts_of_accessory_slot(e.slot).into_iter().map(move |i| (i, w)))
            })
            .flatten()
            .collect();
        for (i, w) in want {
            if let Some(r) = self.parts.get_mut(i).and_then(|p| p.runtime_accessory.as_mut()) {
                r.ext_parent_world = Some(w);
            }
        }
    }

    /// **「搬过去」那一半**（2026-12-11，**第二版：不动顶点、不用旗标**）。
    ///
    /// 第一版把 `M = new_parent × old_parent⁻¹` 套在 `positions` 上，并用一个旗标防重
    /// ⇒ **开卡流程会重新生成 `positions`，而旗标把重建之後真正需要的那一次挡掉**
    /// （同一张卡两次执行，一次量到搬後、一次量到搬前）。
    ///
    /// 第二版照 runtime 那一侧的形状（`placement = parent × local_placement`，**每次都重算**）：
    /// **Rust 只回答「这个刚性子的旧父在哪」**，而 UE 把它当 neutral
    /// ⇒ `delta = neutral⁻¹ × new_bone_world` ＝ 那个 `M`，**每帧重算**
    /// ⇒ **按构造幂等，任何重建都自动带上它。**
    pub(crate) fn rigid_reparent_neutral(&self, follow_bone: &str) -> Option<crate::pose::Mat4> {
        let p = self.parts.iter().find(|p| {
            p.runtime_accessory.is_none()
                && p.rigid_follow_bone.as_deref() == Some(follow_bone)
                && p.rigid_follow_orig.is_some()
        })?;
        let orig = p.rigid_follow_orig.as_deref()?;
        crate::bone_world(self.body_skel.as_ref(), self.head_skel.as_ref(), orig)
    }


    /// **(i) 的解析那一半**：一根**饰品**骨的世界变换。
    ///
    /// `okAp` 已经指名了是哪一个 part 的 rig ⇒ **不会有同名骨的歧义**。
    /// `None` 的时候呼叫端要照旧（身体＋头那条），**不要猜**。
    pub(crate) fn acc_parent_bone_world(&self, bone: &str) -> Option<crate::pose::Mat4> {
        let e = self.acc_parents.iter().find(|e| e.bone == bone)?;
        let idx = *self.parts_of_accessory_slot(e.target_slot).first()?;
        let t = self.parts.get(idx)?.runtime_accessory.as_ref()?;
        let rig = t.solved_rig()?;
        // **已解算的 rig 本身就是世界空间的** —— 2026-12-11 实机量到：
        // 那根骨在 rig 里自己的平移是 1.1491 m（≈114.9 cm，角色尺度），
        // 而再乘一次 `parent_world · x_local` 得到 2.2560 ≈ 1.1491 + 1.1069 ⇒ **多乘了一次**。
        // （`attach_point_on_accessory` 的前提是**作者给的**本地 rig；
        // 我把 `solved_rig()` 喂进去，前提就不成立了。）
        let _ = &t.local_placement;
        crate::acc_parent_ext::bone_in_private_rig(rig, bone)
    }

    pub fn acc_parents_report(&self) -> serde_json::Value {
        let solved = self.parts.iter().filter(|p| p.runtime_accessory.as_ref()
            .is_some_and(|r| r.ext_parent_world.is_some())).count();
        // **而「没挂上」要说得出是哪一种** —— 一个只回 `solved: 0` 的读数，
        // 和「画面看起来不对」一样说不出下一步该查什么。
        let why = |e: &crate::acc_parent_ext::AccBoneParent| -> String {
            // **分清三件事**：这个槽完全没有 part／有 part 但不是每帧解算的（刚性饰品，
            // 开卡时就烘焙进身体空间、`rigid_follow_bone` 指的是身体或头的骨）／有而且是 runtime。
            let any: Vec<usize> = self.parts.iter().enumerate()
                .filter(|(_, p)| p.source_property.as_deref()
                    .and_then(crate::accessory_slot_from_property) == Some(e.slot))
                .map(|(i, _)| i).collect();
            let kids = self.parts_of_accessory_slot_any(e.slot);
            let Some(&kid) = kids.first() else {
                return if any.is_empty() { "slot-has-no-part".into() }
                    else { format!("slot-is-a-rigid-accessory ({} part(s), not solved per frame)", any.len()) };
            };
            let Some(child) = self.parts.get(kid) else { return "slot-missing".into() };
            // **刚性子（不走 Rust 每帧那条）**。
            // 旧的那一句留在这里，它是「(i) 曾经从未生效」那段历史的一部分：
            //   `slot-is-a-rigid-accessory (N part(s), not solved per frame)`
            // 它描述的是 **Rust 的 `parts`**（刚性的确实不走每帧那条路），
            // **而 2026-12-11 之後 UE 侧每帧用 `Session.BoneWorldMatrix` 跟上了**
            // （`e087b300e`：`loc_z` +4.848 对挂接点 +4.588）⇒ 那句话会让读的人
            // 以为刚性子没有每帧更新 ⇒ 改成下面这句。
            // **而「静止那一帧停在旧位置」那句话我写过一次，它是错的**（同日撤回）：
            // `UpdateRigidFollowers` 在 `pose_mode 0` 确实不被呼叫，**而它不需要被呼叫** ——
            // neutral 与顶点烘焙在**同一个姿势**拍，所以静止那一帧的 delta 本来就是 identity。
            // 量到的（同一次执行）：**绘制 − 挂点 静止 16.905 cm、播放 17.005 cm，差 1.0 mm**
            // ⇒ **偏差恒定 ⇒ 两格都在正确的相对位置上**（那 16.9 cm 是这个包的几何离那根骨的距离）。
            if child.runtime_accessory.is_none() {
                return format!("rigid-child ({} part(s); UE follows it per frame since 2026-12-11; \
                    verified by bone_local_at_apply_EXACT_cm (the component origin in the follow bone's frame, from the SAME matrix the apply used AND with that matrix's full inverse): identical to 4 decimals across rest, a standing clip and a jumping clip on two cards -- 0.00000 mm, the follow is exact. Read the exact one only. bone_local_at_apply_cm builds its frame with FTransform(matrix), which CANNOT hold the shear these bones have (exact_fits=0) -- a lossy frame drifts with the rotation, and that is the whole of the 0.58 mm seen on C003 and the 0.013 mm on C001. drawn_xyz and bone_local_cm are worse still: an AABB origin is not invariant under rotation, and the live matrix is sampled at another moment than the apply (the 3-4 mm of 2026-12-11))", any.len());
            }
            let targets = self.parts_of_accessory_slot_any(e.target_slot);
            let Some(&ti) = targets.first() else { return "target-has-no-renderer".into() };
            let Some(target) = self.parts.get(ti) else { return "target-missing".into() };
            let Some(t) = target.runtime_accessory.as_ref() else { return "target-not-an-accessory".into() };
            let Some(rig) = t.solved_rig() else { return "target-not-solved".into() };
            if crate::acc_parent_ext::bone_in_private_rig(rig, &e.bone).is_none() {
                let names: Vec<&str> = rig.tfs.values().map(|t| t.name.as_str()).take(12).collect();
                return format!("bone-not-in-target-rig (has: {})", names.join(","));
            }
            if child.runtime_accessory.as_ref().is_some_and(|r| r.ext_parent_world.is_some()) {
                "ok".into()
            } else { "not-handed-off-this-frame".into() }
        };
        // **`solved < rows` 要大声报**（协调者 2026-12-11）：
        // 存卡那一侧的拒绝**今天没有输入**（(a) 没有「做不到的组合」）⇒ **不为它建门**
        // （那是「一个今天没有输入的守门，它的错找不到」的近亲）。
        // 改成这样：**挂不上就吵** ⇒ 「设了、存了、画面上什么都没发生」永远不会是安静的。
        if solved < self.acc_parents.len() {
            for e in &self.acc_parents {
                // **在 UE 里 `eprintln!` 不会进 log** —— 那些 `LogOkExtract:` 行走的是**注册的 callback**。
                // （2026-12-11：我用 `eprintln!` 写了这条「大声报」，而它在读卡器里一声都没有。）
                crate::ffi::ffi_log(0, &format!("okAp NOT ATTACHED slot={} target={} bone={} why={}",
                    e.slot, e.target_slot, e.bone, why(e)));
            }
        }
        // **到底是哪些 part 身上带着那个值** —— 2026-12-11 把挂点喂进渲染那一行时，
        // **动的是父不是子** ⇒ 在知道这个之前不要再改那一行。
        // 同时印每个槽解出来的 part 索引，**两个索引空间的错今天已经栽过四次**。
        let ext_parts: Vec<i64> = self.parts.iter().enumerate()
            .filter(|(_, p)| p.runtime_accessory.as_ref().is_some_and(|r| r.ext_parent_world.is_some()))
            .map(|(i, _)| i as i64).collect();
        let slot_parts: Vec<serde_json::Value> = self.acc_parents.iter().map(|e| serde_json::json!({
            "slot": e.slot, "parts": self.parts_of_accessory_slot_any(e.slot),
            "target_slot": e.target_slot, "target_parts": self.parts_of_accessory_slot_any(e.target_slot),
        })).collect();
        serde_json::json!({
            // **两边的 part 数**：UE 的 `Parts` 与 Rust 的 `parts` 是不是同一个索引空间，
            // 在这之前没人验过 —— 而这一刀的读数就是靠那个索引去拿位置的。
            "parts_len": self.parts.len() as i64,
            // **两边各一串 role 序列** —— 差在哪一格一看就知道，
            // 而这比去读载入器里每一个 `continue` 便宜得多（那些分支今天已经找错过一次）。
            "roles": self.parts.iter().map(|p| p.role.clone()).collect::<Vec<_>>(),
            // **多出来的那一个是谁**：两边差的是一个 `head`（Rust 16 个、UE 15 个）
            // ⇒ 把 head 那一段的名字点出来，而这一笔与饰品那个功能无关，是主线的。
            "head_parts": self.parts.iter().filter(|p| p.role == "head")
                .map(|p| p.name.clone()).collect::<Vec<_>>(),
            "ext_parts": ext_parts,
            "slot_parts": slot_parts,
            "rows": self.acc_parents.len(),
            "solved": solved,
            "entries": self.acc_parents.iter().map(|e| serde_json::json!({
                "slot": e.slot, "target_slot": e.target_slot, "bone": e.bone, "why": why(e),
            // **新的第一条腿**（协调者 2026-12-11 改的判准）：
            // **一个与姿势无关的输出侧读数，在 on／off 之间有差。**
            // 截图在这一格**两个方向都骗过人**（画面说成了而读数说没有；读数说成了而画面
            // 说不出来）⇒ 截图降级成 sanity check，判准换成这个位移。`null` = 算不出来。
            // **那个部件最後落在哪，要由画它的那一侧说** —— 「算出来了」与
            // 「被画出来的那个东西在那里」是两件事（2026-12-11 栽过两次）。
            // UE 用这个索引去拿 component 的世界位置，填成 `drawn_xyz`。
            "part_index": self.parts_of_accessory_slot_any(e.slot).first().map(|i| *i as i64),
            // **那根骨在父的 rig 里自己的平移** —— 一个读数就定得了
            // 「`parent_world · x_local` 是不是多乘的」：
            // 若它本身已经接近世界高度，那个 rig 就是世界空间的，组合就错了。
            // **分母**：这张卡头部骨的 world —— 让「挂接点高过头」从一句观察
            // 变成一个有分母的读数（协调者 2026-12-11）。
            "head_xyz": crate::bone_world(self.body_skel.as_ref(), self.head_skel.as_ref(), "cf_j_head")
                .map(|m| serde_json::json!([m[0][3], m[1][3], m[2][3]])),
            "bone_raw_xyz": self.parts_of_accessory_slot_any(e.target_slot).first()
                .and_then(|i| self.parts.get(*i))
                .and_then(|p| p.runtime_accessory.as_ref())
                .and_then(|t| t.solved_rig())
                .and_then(|rig| crate::acc_parent_ext::bone_in_private_rig(rig, &e.bone))
                .map(|b| serde_json::json!([b[0][3], b[1][3], b[2][3]])),
            // **父自己画在哪** —— 用来分辨两个候选：画的那条路没吃挂点，
            // 还是**挂点本身算在错的空间**（父是头发饰品，它该在头附近）。
            "target_part_index": self.parts_of_accessory_slot_any(e.target_slot).first().map(|i| *i as i64),
            // **第三个索引空间**：UE 的 `Parts` 与 Rust 的 `parts` 对不对齐，没人验过。
            // 用名字对一次 —— 上一刀「父掉了 23.7 cm」而那个值接近挂接点，
            // **嫌疑是我读错了是谁**。
            // **稳定对应**：序号在两边不是同一个空间（UE 少一个 head ⇒ 整段差 1）
            // ⇒ 改报「role ＋ 它在该 role 里的第几个」，UE 照这个找。
            // **分得开的那条验收腿**：`part.positions` 是蒙皮後的顶点本身。
            // 包围盒原点在静止态分辨不出顶点变化（骨骼不动、它不重算），
            // 而这个质心在同一次跑里的 on／off 两个状态都印得到 ⇒ 对齐，而且分得开。
            "vtx_centroid": self.parts_of_accessory_slot_any(e.slot).first()
                .and_then(|i| self.parts.get(*i)).map(|p| crate::acc_parent_ext::centroid_of(&p.positions)),
            "vtx_count": self.parts_of_accessory_slot_any(e.slot).first()
                .and_then(|i| self.parts.get(*i)).map(|p| p.positions.len() as i64),
            "target_vtx_centroid": self.parts_of_accessory_slot_any(e.target_slot).first()
                .and_then(|i| self.parts.get(*i)).map(|p| crate::acc_parent_ext::centroid_of(&p.positions)),
            "part_nth": self.parts_of_accessory_slot_any(e.slot).first().map(|i|
                self.parts[..*i].iter().filter(|p| p.role == self.parts[*i].role).count() as i64),
            "target_part_nth": self.parts_of_accessory_slot_any(e.target_slot).first().map(|i|
                self.parts[..*i].iter().filter(|p| p.role == self.parts[*i].role).count() as i64),
            "target_role": self.parts_of_accessory_slot_any(e.target_slot).first()
                .and_then(|i| self.parts.get(*i)).map(|p| p.role.clone()),
            "part_role": self.parts_of_accessory_slot_any(e.slot).first()
                .and_then(|i| self.parts.get(*i)).map(|p| p.role.clone()),
            "part_name": self.parts_of_accessory_slot_any(e.slot).first()
                .and_then(|i| self.parts.get(*i)).map(|p| p.name.clone()),
            "target_part_name": self.parts_of_accessory_slot_any(e.target_slot).first()
                .and_then(|i| self.parts.get(*i)).map(|p| p.name.clone()),
            "attach_xyz": self.acc_parent_bone_world(&e.bone).map(|m| serde_json::json!(
                [m[0][3], m[1][3], m[2][3]])),
            // **而 on／off 要在同一次跑里读得出来**：跨两次跑的截图比不了（相位不同），
            // 而换成「挂接点 vs 降级点」两个数字，**一次跑就有差值**，且与姿势无关。
            // 降级点 = 卡片自己那个合法 `parentKey`（原作认得的那 54 个之一）解出来的位置。
            "downgrade_xyz": self.parts_of_accessory_slot_any(e.slot).first()
                .and_then(|i| self.parts.get(*i))
                .and_then(|p| p.runtime_accessory.as_ref().map(|r| r.parent_key.clone())
                    .or_else(|| p.rigid_follow_bone.clone()))
                .and_then(|k| crate::bone_world(self.body_skel.as_ref(), self.head_skel.as_ref(), &k))
                .map(|m| serde_json::json!([m[0][3], m[1][3], m[2][3]])),
            })).collect::<Vec<_>>(),
        })
    }
}

#[cfg(test)]
mod rigid_vs_runtime_diag {
    /// **分母**：被当作「挂到饰品骨上」那一端的饰品，**刚性**与 **runtime** 各几笔。
    ///
    /// 协调者 2026-12-11 的裁决：先量这个再决定下一刀 ——
    /// 若**刚性是多数**，那条一次性摆放才是主路，而每帧那条是特例（我这一刀接的是特例）。
    ///
    /// `OK_ACCMIX_GAME=<遊戲根>`、`OK_ACCMIX_CARDS=<卡片资料夹>`、`OK_ACCMIX_N=<张数>`。
    /// 输出 `ACCMIX <卡> slot=<n> runtime=<0|1> bones=<n>`，最後一行 `ACCMIXSUM ...`。
    #[test]
    #[ignore]
    fn diag_rigid_vs_runtime_accessories() {
        let game = std::env::var("OK_ACCMIX_GAME").unwrap_or_default();
        let dir = std::env::var("OK_ACCMIX_CARDS").unwrap_or_default();
        let n: usize = std::env::var("OK_ACCMIX_N").ok().and_then(|v| v.parse().ok()).unwrap_or(12);
        if game.is_empty() || dir.is_empty() { println!("ACCMIX no-input"); return }

        let mut cards: Vec<std::path::PathBuf> = std::fs::read_dir(&dir).map(|rd| rd.flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("png"))
            .filter(|p| !p.file_name().unwrap().to_string_lossy().starts_with('.'))
            .collect()).unwrap_or_default();
        cards.sort();
        cards.truncate(n);
        // **活性证明在输入那一侧**（规矩四之④）：读到 0 张就说出来，不要回一个 0 的分布。
        println!("ACCMIX cards-read={}", cards.len());
        assert!(!cards.is_empty(), "一张卡都没读到：{dir}");

        let (mut rigid, mut runtime, mut opened, mut failed) = (0usize, 0usize, 0usize, 0usize);
        let mut with_bones = 0usize;
        // **那条未覆盖的路的分母**：`deferred_dbones` 非空的饰品走
        // `update_render_follow` 的 `attachment_chain` 那一段（不是两条 early return）
        // ⇒ 挂接点那一刀**没覆盖它** ⇒ 先量它有多常见。
        let mut dchain = 0usize;
        for card in &cards {
            let s = match crate::session::open(std::path::Path::new(&game), Some(card), 0) {
                Ok(s) => s,
                Err(e) => { failed += 1; println!("ACCMIX {} open-failed {}", card.display(), e.chars().take(60).collect::<String>()); continue }
            };
            opened += 1;
            let name = card.file_name().unwrap().to_string_lossy().to_string();
            let mut seen: std::collections::BTreeMap<usize, (bool, usize, usize)> = Default::default();
            for p in &s.parts {
                let Some(slot) = p.source_property.as_deref()
                    .and_then(crate::accessory_slot_from_property) else { continue };
                let is_runtime = p.runtime_accessory.is_some();
                let bones = p.runtime_accessory.as_ref().map(|r| r.source.bone_names.len()).unwrap_or(0);
                let dch = p.runtime_accessory.as_ref()
                    .and_then(|r| r.source.deferred_dbones.as_ref())
                    .map(|d| d.len()).unwrap_or(0);
                let e = seen.entry(slot).or_insert((false, 0, 0));
                e.0 |= is_runtime;
                e.1 = e.1.max(bones);
                e.2 = e.2.max(dch);
            }
            for (slot, (is_runtime, bones, dch)) in seen {
                println!("ACCMIX {name} slot={slot} runtime={} bones={bones} dchain={dch}",
                    if is_runtime {1} else {0});
                if dch > 0 { dchain += 1 }
                if is_runtime { runtime += 1; if bones > 0 { with_bones += 1; } } else { rigid += 1; }
            }
        }
        let total = rigid + runtime;
        println!("ACCMIXSUM cards={} opened={opened} failed={failed} slots={total} rigid={rigid} runtime={runtime} dchain={dchain} runtime_with_bones={with_bones}",
            cards.len());
    }
}

#[cfg(test)]
/// **挂点候选骨的清单**（2026-12-11，为独立样本找「另一个饰品 rig 上的骨」）。
///
/// **谁在什麼时候跑它**：要为一张新卡写 `okAp` 之前，手动跑一次，
/// 从输出里挑一根**与 C001_B 用的 `_yure_hair_02d` 不同**的骨。
///
/// **为什麼查身体／头骨架**：刚性那条路的骨名最後是由 `rigid_reparent_neutral`
/// → `crate::bone_world(body_skel, head_skel, name)` 查的 ——
/// `placement::accessory_attachment_chain` 那条**没有生产呼叫端**（只有定义与源码门）。
/// ⇒ **所以候选集合就是这两副骨架里的骨名**，不是某个 part 自己的 rig。
#[cfg(test)]
mod acc_bone_list_diag {
    /// `OK_BONELIST_CARD` 指卡，`OK_BONELIST_GAME` 指游戏，`OK_BONELIST_FILTER`
    /// 是子字串过滤（预设 `yure`）。
    #[test]
    #[ignore]
    fn list_candidate_bones() {
        let game = std::env::var("OK_BONELIST_GAME")
            .unwrap_or_else(|_| "D:/KoikatuSunshinezz".to_string());
        let card = std::env::var("OK_BONELIST_CARD").expect("OK_BONELIST_CARD");
        let filter = std::env::var("OK_BONELIST_FILTER").unwrap_or_else(|_| "yure".into());
        let s = crate::session::open(std::path::Path::new(&game),
            Some(std::path::Path::new(&card)), 0).expect("开卡失败");
        for (label, skel) in [("body", s.body_skel.as_ref()), ("head", s.head_skel.as_ref())] {
            let Some(sk) = skel else { eprintln!("BONELIST {label} 没有骨架"); continue };
            let all: Vec<&str> = sk.names.iter().map(|x| x.as_str()).collect();
            let hit: Vec<&str> = all.iter().copied()
                .filter(|n| n.contains(filter.as_str())).collect();
            eprintln!("BONELIST {label} total={} matching_{filter}={}", all.len(), hit.len());
            for n in hit.iter().take(40) { eprintln!("   {n}"); }
        }
        // 而饰品 part 各自挂在哪根骨上，一起印 —— 挑 target_slot 时要看它。
        // **候选骨在各饰品自己的 rig 里，不在身体／头骨架**（这一跑量到：
        // body 604 ＋ head 97 根，`yure` 命中 0 ⇒ C001_B 那根 `_yure_hair_02d`
        // 是**那个头发饰品自己的** 动态骨，最後由 UE 在该 part 的私有 rig 里查）
        // ⇒ 所以这里印 part 自己的骨名。
        // **候选骨的来源，读碼读出来的**（`ffi::ok_bone_world_matrix`）：
        // 身体＋头查不到时回退 `acc_parent_bone_world` ⇒ 它取
        // **`target_slot` 那个 part 的 `runtime_accessory.solved_rig()`**
        // ⇒ **所以候选骨 ＝ 那个 runtime 饰品已解算 rig 里的骨名**
        // ⇒ **而只有 runtime 的饰品有 rig**（刚性的开卡时就烘进身体空间）。
        for p in s.parts.iter().filter(|p| p.role.contains("accessor")) {
            let rt = p.runtime_accessory.as_ref();
            let rig = rt.and_then(|r| r.solved_rig());
            let n = rig.map(|r| r.names.len()).unwrap_or(0);
            let hit: Vec<&str> = rig.map(|r| r.names.iter().map(|x| x.as_str())
                .filter(|b| b.contains(filter.as_str())).collect()).unwrap_or_default();
            eprintln!("ACCPART {} runtime={} rig_bones={} matching_{filter}={} rigid_follow={:?}",
                p.name, rt.is_some(), n, hit.len(), p.rigid_follow_bone);
            for b in hit.iter().take(5) { eprintln!("     {b}"); }
        }
    }
}

mod eye_lid_gap_diag {
    //! **眼睑开口**（2026-12-11，协调者的眼睑那一刀）：
    //! 在**脸网格**上量上下眼睑边缘的垂直间距，**权重 0 与 0.92 并排**，
    //! 而**来源端与交付端两端都印**。
    //!
    //! **那组「眼睑边缘顶点」是怎么选的**（这一句是读数的一部分）：
    //! **＝ 在 `OK_EYES_OPEN_MAX=0` 与预设（0.92）两次开卡之间，位置有差的那些顶点**
    //! ——**定义上就是眼开合那个 morph 动到的那一组**，不靠人挑、不靠座标范围猜。
    //! 再按那个差的**垂直分量的正负**分成上睑簇与下睑簇
    //! （上睑往上、下睑往下），**各取簇内垂直座标的平均**，两者之差就是开口。
    //!
    //! **量级判准（协调者）**：参考端与我们差 +9／+10 px ＝ **4.5–5 mm**
    //! ⇒ **一个候选要解释得了这个量级**；0.5 mm 或 50 mm 都不是它。
    //!
    //! **诚实的边界**：「来源端」是 `rest_positions`（我们解码出来的 rest 几何，
    //! 而 `rest_positions` 里**也含 FBS**，§AR 已记）⇒ 抓得到解码之後的处理，
    //! **抓不到解码本身的偏差**。
    //! 用法：`OK_EYELID_GAME`／`OK_EYELID_CARD`，`cargo test --release --lib -- 
    //! eye_lid_gap_diag --ignored --nocapture`。

    fn face_positions(game: &str, card: &str, open_max: Option<&str>)
        -> (Vec<[f32; 3]>, Vec<[f32; 3]>, Vec<(String, Vec<[f32; 3]>)>) {
        match open_max {
            Some(v) => std::env::set_var("OK_EYES_OPEN_MAX", v),
            None => std::env::remove_var("OK_EYES_OPEN_MAX"),
        }
        let s = crate::session::open(std::path::Path::new(game),
            Some(std::path::Path::new(card)), 0).expect("开卡失败");
        let face = s.parts.iter().find(|p| p.name == "cf_O_face")
            .expect("没有 cf_O_face —— 活性证明不成立，停");
        // **B 线量的是哪一条边**（2026-12-11）：画面上的「上睫毛线」与「下睑线」
        // 是 `cf_O_eyeline`／`cf_O_eyeline_low` 这些**独立部件**，
        // 而不是 `cf_O_face` 上被 morph 动到的顶点 ⇒ **两把尺要量到同一条边才能比。**
        // 这里印那两个部件的垂直范围（交付与来源两端），好让它与画面侧的 px 对上。
        for name in ["cf_O_eyeline", "cf_O_eyeline_low"] {
            if let Some(p) = s.parts.iter().find(|p| p.name == name) {
                let span = |v: &[[f32; 3]]| {
                    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                    for q in v { if q[1] < lo { lo = q[1] } if q[1] > hi { hi = q[1] } }
                    (lo, hi)
                };
                let (dlo, dhi) = span(&p.positions);
                let (rlo, rhi) = span(&p.rest_positions);
                eprintln!("EYELINE {name} verts={} delivered_lo_mm={:.4} delivered_hi_mm={:.4} \
rest_lo_mm={:.4} rest_hi_mm={:.4}",
                    p.positions.len(), dlo * 1000.0, dhi * 1000.0, rlo * 1000.0, rhi * 1000.0);
            } else {
                eprintln!("EYELINE {name} 不在这张卡的 parts 里 —— 这把尺对它不具分辨力");
            }
        }
        // **那条边的身分不能假设**（协调者 2026-12-11）：画面侧量的是
        // 「眼内部从哪里开始可见」＝ 开口的边界，而挡出它的几何可能是脸网格的睑缘，
        // **也可能是这些独立部件** ⇒ 把它们的顶点带出去，在窗口里取最上缘。
        let eyeline: Vec<(String, Vec<[f32; 3]>)> = s.parts.iter()
            .filter(|p| p.name == "cf_O_eyeline" || p.name == "cf_O_eyeline_low")
            .map(|p| (p.name.clone(), p.positions.clone()))
            .collect();
        // **窄带的中心**：虹膜（`cf_Ohitomi_L`）的质心 x。
        // **一团点的平均不是一条线**（§AR57）⇒ 要在单眼的一个窄带里取最高／最低。
        if let Some(iris) = s.parts.iter().find(|p| p.name == "cf_Ohitomi_L") {
            let n = iris.positions.len().max(1) as f64;
            let cx: f64 = iris.positions.iter().map(|q| q[0] as f64).sum::<f64>() / n;
            let cy: f64 = iris.positions.iter().map(|q| q[1] as f64).sum::<f64>() / n;
            eprintln!("EYEIRIS cf_Ohitomi_L verts={} cx_mm={:.4} cy_mm={:.4}",
                iris.positions.len(), cx * 1000.0, cy * 1000.0);
        } else {
            eprintln!("EYEIRIS 没有 cf_Ohitomi_L —— 窄带没有中心可用");
        }
        (face.positions.clone(), face.rest_positions.clone(), eyeline)
    }

    /// 上睑簇与下睑簇的**各自平均高度**，以及两者之差（公尺）。
    ///
    /// **两栏要分开报**（协调者 2026-12-11）：**开口是两者的差，而差相同不代表位置相同**
    /// ⇒ 「上睑抬高」与「整只眼睛上移」在「开口」这一个数上长得一样。
    /// 回 `(上睑 y, 下睑 y, 差, 上睑点数, 下睑点数)`。
    fn lid_ys(pos: &[[f32; 3]], moved: &[(usize, f32)], axis: usize)
        -> (f32, f32, f32, usize, usize) {
        let (mut up, mut up_n) = (0.0f64, 0usize);
        let (mut dn, mut dn_n) = (0.0f64, 0usize);
        for (i, dv) in moved {
            if *i >= pos.len() { continue }
            if *dv > 0.0 { up += pos[*i][axis] as f64; up_n += 1 }
            else { dn += pos[*i][axis] as f64; dn_n += 1 }
        }
        if up_n == 0 || dn_n == 0 { return (f32::NAN, f32::NAN, f32::NAN, up_n, dn_n) }
        let (u, d) = ((up / up_n as f64) as f32, (dn / dn_n as f64) as f32);
        (u, d, u - d, up_n, dn_n)
    }

    #[test]
    /// **谁在什麼时候跑它**（2026-12-11，协调者）：**它挡不了任何东西**（`#[ignore]`，
    /// 需要原作游戏与一张卡）⇒ **它是一把尺，不是一道门**。
    /// **触发者**：动到 FBS／开眼权重／脸形缩放／`apply_default_fbs` 的人，
    /// 在那一笔的验收时手动跑它，**并把读数贴进**
    /// `Docs/PAIN_POINTS_IMPL_1_4_5_9_20261207.md` 的眼睑那一格。
    /// 不贴读数就等於没跑 —— 它没有别的痕迹。
    #[ignore = "需要原作游戏与一张卡；触发者见上面那段注解"]
    fn eyelid_opening_at_zero_and_default_weight() {
        let game = std::env::var("OK_EYELID_GAME").unwrap_or_default();
        let card = std::env::var("OK_EYELID_CARD").unwrap_or_default();
        assert!(!game.is_empty() && !card.is_empty(), "要 OK_EYELID_GAME 与 OK_EYELID_CARD");

        let (p_open, r_open, eyeline_open) = face_positions(&game, &card, None);        // 预设 ＝ 0.92
        let (p_zero, r_zero, _ez) = face_positions(&game, &card, Some("0"));   // 权重 0
        assert_eq!(p_open.len(), p_zero.len(), "两次开卡的脸网格顶点数不同 —— 不能逐点比");

        // **那一组顶点**：两次之间位置有差的（> 0.01 mm），带着差的垂直分量。
        let moved: Vec<(usize, f32)> = (0..p_open.len())
            .filter_map(|i| {
                let d = [p_open[i][0] - p_zero[i][0], p_open[i][1] - p_zero[i][1],
                         p_open[i][2] - p_zero[i][2]];
                let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                if n > 1.0e-5 { Some((i, d[1])) } else { None }
            })
            .collect();
        // **活性证明**：动到的顶点数 > 0，否则这把尺什么都没量。
        assert!(!moved.is_empty(),
            "EYELID: 权重 0 与 0.92 之间脸网格一个顶点都没动 ⇒ 这把尺不具分辨力，停");
        eprintln!("EYELID verts total={} moved={}", p_open.len(), moved.len());
        // **把那一组的 index 清单导出来**（协调者③-1，2026-12-11）：
        // B 线要拿它在原作 BakeMesh 的档里配对同样那两个睑缘顶点。
        // **而行序（index 空间）一致不是定义上成立的** ⇒ 那个配对本身就是在验它
        // ⇒ 通不过就停在「index 空间不同」，不要去配对顶点算 mm。
        if let Ok(path) = std::env::var("OK_EYELID_DUMP") {
            let mut out = String::from("index\tdx_mm\tdy_mm\tdz_mm\tcluster\t\
y_at_0.92_mm\ty_at_0_mm\n");
            for (i, dv) in &moved {
                let d = [p_open[*i][0] - p_zero[*i][0], p_open[*i][1] - p_zero[*i][1],
                         p_open[*i][2] - p_zero[*i][2]];
                out += &format!("{}\t{:.4}\t{:.4}\t{:.4}\t{}\t{:.4}\t{:.4}\n",
                    i, d[0] * 1000.0, d[1] * 1000.0, d[2] * 1000.0,
                    if *dv > 0.0 { "upper" } else { "lower" },
                    p_open[*i][1] * 1000.0, p_zero[*i][1] * 1000.0);
            }
            match std::fs::write(&path, out) {
                Ok(()) => eprintln!("EYELID dumped {} rows to {path}", moved.len()),
                Err(e) => eprintln!("EYELID dump 失败 {path}: {e}"),
            }
        }
        crate::ffi::ffi_log(1, &format!("EYELID moved={}", moved.len()));

        for (label, pos) in [("delivered@0.92", &p_open), ("delivered@0", &p_zero),
                             ("rest@0.92", &r_open), ("rest@0", &r_zero)] {
            let (u, d, gap, up_n, dn_n) = lid_ys(pos, &moved, 1);
            let line = format!(
                "EYELID {label} upper_mm={:.4} lower_mm={:.4} gap_mm={:.4} upper_n={} lower_n={}",
                u * 1000.0, d * 1000.0, gap * 1000.0, up_n, dn_n);
            eprintln!("{line}");
            crate::ffi::ffi_log(1, &line);
        }

        // 并排的那个差：0.92 相对 0 把眼睛开了多少。
        // **四个端点的上睑与下睑各自的位移**，而不是只报开口 ——
        // 「上睑抬高」与「整只眼睛上移」在开口这一个数上长得一样。
        let (u_open, d_open, g_open, ..) = lid_ys(&p_open, &moved, 1);
        let (u_zero, d_zero, g_zero, ..) = lid_ys(&p_zero, &moved, 1);
        let (u_ropen, d_ropen, g_ropen, ..) = lid_ys(&r_open, &moved, 1);
        let (u_rzero, d_rzero, g_rzero, ..) = lid_ys(&r_zero, &moved, 1);
        eprintln!("EYELID by_weight delivered upper={:.4} lower={:.4} gap={:.4} (mm)",
            (u_open - u_zero) * 1000.0, (d_open - d_zero) * 1000.0, (g_open - g_zero) * 1000.0);
        eprintln!("EYELID by_weight rest      upper={:.4} lower={:.4} gap={:.4} (mm)",
            (u_ropen - u_rzero) * 1000.0, (d_ropen - d_rzero) * 1000.0, (g_ropen - g_rzero) * 1000.0);
        // **判准要下在「来源与交付之差」上，不是「上睑的行程」上**（2026-12-11）：
        // 上睑的绝对行程约 10 mm，而与画面侧那 9 px ≈ 4.5 mm 同量级的是两端之差。
        eprintln!("EYELID rest_minus_delivered upper={:.4} lower={:.4} gap={:.4} (mm, @0.92)",
            (u_ropen - u_open) * 1000.0, (d_ropen - d_open) * 1000.0, (g_ropen - g_open) * 1000.0);

        // **候选 2，量对**（先前用整个部件的 bbox ⇒ 两个部件 364 顶点、范围几乎相同
        // ⇒ 不具分辨力）：窗口 ＝ 上睑簇的 x／z 范围，在窗口内取最上缘与最下缘。
        let mut lo = [f32::MAX; 3];
        let mut hi = [f32::MIN; 3];
        for (i, dv) in &moved {
            if *dv <= 0.0 || *i >= p_open.len() { continue }
            for k in 0..3 {
                if p_open[*i][k] < lo[k] { lo[k] = p_open[*i][k] }
                if p_open[*i][k] > hi[k] { hi[k] = p_open[*i][k] }
            }
        }
        eprintln!("EYEWIN window x=[{:.1},{:.1}] y=[{:.1},{:.1}] z=[{:.1},{:.1}] (mm)",
            lo[0] * 1000.0, hi[0] * 1000.0, lo[1] * 1000.0, hi[1] * 1000.0,
            lo[2] * 1000.0, hi[2] * 1000.0);
        // **窄带：一条真正的睑缘线**（§AR57 的下一刀）。
        // 中心用虹膜质心的 x（上面 EYEIRIS 那一行印了它），半宽 5 mm；
        // 在带内取「被 morph 动到的顶点」的**最高与最低**，而不是一团点的平均。
        {
            let iris_cx = std::env::var("OK_EYELID_IRIS_CX_MM").ok()
                .and_then(|v| v.parse::<f32>().ok());
            if let Some(cx) = iris_cx {
                let half = 5.0f32;
                for (label, pos) in [("delivered@0.92", &p_open), ("delivered@0", &p_zero)] {
                    let mut top = f32::MIN;
                    let mut bot = f32::MAX;
                    let mut n = 0usize;
                    for (i, _) in &moved {
                        if *i >= pos.len() { continue }
                        let x = pos[*i][0] * 1000.0;
                        if (x - cx).abs() > half { continue }
                        let y = pos[*i][1] * 1000.0;
                        if y > top { top = y }
                        if y < bot { bot = y }
                        n += 1;
                    }
                    if n == 0 {
                        eprintln!("EYEBAND {label} 带内 0 个顶点 —— 不具分辨力");
                    } else {
                        eprintln!("EYEBAND {label} n={n} top_mm={top:.4} bottom_mm={bot:.4} \
gap_mm={:.4}", top - bot);
                    }
                }
            } else {
                eprintln!("EYEBAND 要 OK_EYELID_IRIS_CX_MM（从上面 EYEIRIS 那一行的 cx 取）");
            }
        }
        for (name, pos) in &eyeline_open {
            let inside: Vec<&[f32; 3]> = pos.iter()
                .filter(|q| q[0] >= lo[0] && q[0] <= hi[0] && q[2] >= lo[2] && q[2] <= hi[2])
                .collect();
            if inside.is_empty() {
                eprintln!("EYEWIN {name} 窗口内 0 个顶点 —— 不具分辨力");
                continue;
            }
            let (mut ylo, mut yhi) = (f32::MAX, f32::MIN);
            for q in &inside { if q[1] < ylo { ylo = q[1] } if q[1] > yhi { yhi = q[1] } }
            eprintln!("EYEWIN {name} in_window={} top_mm={:.4} bottom_mm={:.4}",
                inside.len(), yhi * 1000.0, ylo * 1000.0);
        }
    }
}
#[cfg(test)]
mod eye_white_range_diag {
    //! **两端都印**（2026-12-11 协调者派的样式）：眼白网格在**我们处理之前**与**交付时**
    //! 的顶点范围。`OK_EYEW_GAME`／`OK_EYEW_CARD`。
    //!
    //! **诚实的边界**：这里的「来源端」是 `rest_positions`
    //! —— 它是**我们从 bundle 解码出来的 rest 几何**，不是独立再读一次 bundle。
    //! 所以它抓得到「解码之後的任何处理改了范围」，**抓不到解码本身的偏差**。

    fn bbox(v: &[[f32; 3]]) -> Option<([f32; 3], [f32; 3])> {
        let first = *v.first()?;
        let mut lo = first;
        let mut hi = first;
        for p in v {
            for k in 0..3 {
                if p[k] < lo[k] { lo[k] = p[k] }
                if p[k] > hi[k] { hi[k] = p[k] }
            }
        }
        Some((lo, hi))
    }

    #[test]
    #[ignore = "需要原作游戏与一张卡"]
    fn eye_white_source_and_delivered_ranges() {
        let game = std::env::var("OK_EYEW_GAME").unwrap_or_default();
        let card = std::env::var("OK_EYEW_CARD").unwrap_or_default();
        let s = crate::session::open(std::path::Path::new(&game),
            Some(std::path::Path::new(&card)), 0).expect("开卡失败");
        // **活性证明在输入那一侧**：印出看到几个眼睛部件，0 个就喊出来。
        let eyes: Vec<&crate::session::SessionPart> = s.parts.iter()
            .filter(|p| p.name.starts_with("cf_Ohitomi") || p.name.starts_with("cf_O_eyeline"))
            .collect();
        println!("EYEW parts-seen={}", eyes.len());
        assert!(!eyes.is_empty(), "一个眼睛部件都没看到");
        // **仪器的活性证明**：捏人一定会改身体与脸，所以这两个部件的 bbox 在
        // `apply_shape` 前後**必须动** —— 不动就是那个呼叫无效，而不是「与捏人无关」。
        let witness = |s: &crate::session::OkSession, tag: &str| {
            for p in s.parts.iter().filter(|p| p.name == "cf_O_face"
                || p.name.starts_with("o_body")) {
                if let Some((lo, hi)) = bbox(&p.positions) {
                    println!("EYEWW {} name={} wh=({:.3},{:.3})", tag, p.name,
                        (hi[0] - lo[0]) * 1000.0, (hi[1] - lo[1]) * 1000.0);
                }
            }
        };
        let shot = |s: &crate::session::OkSession, tag: &str| {
            for p in s.parts.iter().filter(|p| p.name.starts_with("cf_Ohitomi")
                || p.name.starts_with("cf_O_eyeline")) {
                let mm = |a: f32, b: f32| (b - a) * 1000.0;
                if let (Some((rl, rh)), Some((dl, dh))) =
                    (bbox(&p.rest_positions), bbox(&p.positions)) {
                    let (rw, rh2) = (mm(rl[0], rh[0]), mm(rl[1], rh[1]));
                    let (dw, dh2) = (mm(dl[0], dh[0]), mm(dl[1], dh[1]));
                    println!("EYEW2 {} name={} rest_wh=({:.2},{:.2}) delivered_wh=({:.2},{:.2}) \
                        w_ratio={:.4} h_ratio={:.4} aspect={:.4}",
                        tag, p.name, rw, rh2, dw, dh2, dw / rw, dh2 / rh2, dw / dh2);
                }
            }
        };
        shot(&s, "eyes-open-0.92");
        witness(&s, "card-shape");
        // **把 rig 与 morph 分开**（2026-12-11 协调者派的分解）。
        // `apply_default_fbs` 把 FBS 位移**直接加进 `mesh.positions`**
        // （`face_shapes.rs:217`）⇒ **交付那一端含 0.92 的开眼 morph**
        // ⇒ 所以上面那组比值是 **rig × morph**，不是纯 rig。
        // 这里把开眼上限设成 0 再开一次同一张卡：
        //   **0 那一组相对 rest 的比值 ＝ rig 的贡献**；
         //  **0 与 0.92 之间的差 ＝ morph 的贡献**。
        {
            // **直接 store 这个 atomic 没有用**：`extract.rs` 在开卡流程里会覆盖它
            // （第一次这样写，两组读数一模一样 ⇒ 实验无效，而不是「morph 没贡献」）
            // ⇒ 走那个与 `OK_MOUTH_PTN` 同族的覆写。
            std::env::set_var("OK_EYES_OPEN_MAX", "0");
            let s0 = crate::session::open(std::path::Path::new(&game),
                Some(std::path::Path::new(&card)), 0).expect("第二次开卡失败");
            // **活性证明**：若这一组与上面完全相同，那就是这个 atomic 没流到 morph 上
            // （而不是「morph 没有贡献」）⇒ 两组都印，让差自己说话。
            shot(&s0, "eyes-open-0");
            std::env::remove_var("OK_EYES_OPEN_MAX");
        }
        // **「全 0.5」，不叫「中性」** —— 不是每个滑杆的中点都是 0.5；
        // 这一刀只问「换一组完全不同的捏人值，那三个比值会不会动」。
        {
            let mut s2 = s;
            let nb = s2.shape_body.len();
            let nf = s2.shape_face.len();
            println!("EYEW2 shape-lens body={} face={}", nb, nf);
            s2.apply_shape(&vec![0.5f32; nb], &vec![0.5f32; nf]);
            witness(&s2, "all-half");
            shot(&s2, "all-half");
            return;
        }
        #[allow(unreachable_code)]
        for p in eyes {
            let mm = |a: f32, b: f32| (b - a) * 1000.0; // m → mm
            match (bbox(&p.rest_positions), bbox(&p.positions)) {
                (Some((rl, rh)), Some((dl, dh))) => println!(
                    "EYEW name={} verts={} rest_mm=({:.2},{:.2},{:.2}) delivered_mm=({:.2},{:.2},{:.2})",
                    p.name, p.positions.len(),
                    mm(rl[0], rh[0]), mm(rl[1], rh[1]), mm(rl[2], rh[2]),
                    mm(dl[0], dh[0]), mm(dl[1], dh[1]), mm(dl[2], dh[2])),
                _ => println!("EYEW name={} verts={} bbox=none（rest {} / delivered {}）",
                    p.name, p.positions.len(), p.rest_positions.len(), p.positions.len()),
            }
        }
    }
}


#[cfg(test)]
mod rigid_offset_selfcheck {
    //! **自洽那一半**（2026-12-11 协调者派）：那个包的网格相对**它自己原本那根挂点骨**
    //! 的 rest 偏移是多少？⇒ 若 ≈ 实机量到的 16.9 cm，**那我们的摆放与它自己的几何一致**
    //! （剩下的才是「原作是不是也这样摆」，那一问很贵，延後）。
    //! `OK_RIGID_GAME`／`OK_RIGID_CARD`／`OK_RIGID_PART`（预设 `MP40_bag`）。

    #[test]
    #[ignore = "需要原作游戏与一张带刚性饰品的卡"]
    fn the_rigid_part_sits_where_its_own_geometry_puts_it() {
        let game = std::env::var("OK_RIGID_GAME").unwrap_or_default();
        let card = std::env::var("OK_RIGID_CARD").unwrap_or_default();
        let want = std::env::var("OK_RIGID_PART").unwrap_or_else(|_| "MP40_bag".into());
        // **OK_NO_OKAP=1：不读 okAp** ⇒ 这是那个包**原本**挂在哪里的状态。
        // 两趟：**不读 okAp**（原本挂在哪里）与**读 okAp**（搬过去之後）。
        // 第二趟的 `okAp reparent` 那一行带两个父的缩放与父局部 offset ——
        // **那就是协调者钉的验收腿**。
        if std::env::var("OK_RIGID_WITH_OKAP").is_ok() {
            std::env::set_var("OK_OKAP_TRACE", "1");
            let mut s2 = crate::session::open(std::path::Path::new(&game),
                Some(std::path::Path::new(&card)), 0).expect("开卡失败（带 okAp）");
            s2.apply_acc_parents_at_rest();
            if let Some(p) = s2.parts.iter().find(|p| p.name == want) {
                let c = crate::acc_parent_ext::centroid_of(&p.positions);
                println!("RIGOFF with-okAp centroid_cm=({:.3},{:.3},{:.3}) follow={:?} moved={}",
                    c[0] * 100.0, c[1] * 100.0, c[2] * 100.0, p.rigid_follow_bone,
                    p.rigid_follow_orig.is_some());
            }
            std::env::remove_var("OK_OKAP_TRACE");
        }
        std::env::set_var("OK_NO_OKAP", "1");
        let s = crate::session::open(std::path::Path::new(&game),
            Some(std::path::Path::new(&card)), 0).expect("开卡失败");
        std::env::remove_var("OK_NO_OKAP");
        let Some(p) = s.parts.iter().find(|p| p.name == want) else {
            panic!("找不到部件 {want}（有的是：{:?}）",
                s.parts.iter().map(|p| p.name.clone()).take(90).collect::<Vec<_>>())
        };
        let c = crate::acc_parent_ext::centroid_of(&p.positions);
        println!("RIGOFF part={} verts={} centroid_cm=({:.3},{:.3},{:.3}) follow={:?}",
            p.name, p.positions.len(), c[0] * 100.0, c[1] * 100.0, c[2] * 100.0,
            p.rigid_follow_bone);
        assert!(!p.positions.is_empty(), "那个部件没有顶点 ⇒ 质心的 0 是假的");
        // 它原本那根骨，以及几个常见的降级点，一起印 —— **不猜，让读数挑**。
        let mut names: Vec<String> = p.rigid_follow_bone.iter().cloned().collect();
        for n in ["a_n_headside", "a_n_bust", "a_n_back", "cf_j_head"] {
            if !names.iter().any(|x| x == n) { names.push(n.to_string()) }
        }
        for n in &names {
            match crate::bone_world(s.body_skel.as_ref(), s.head_skel.as_ref(), n) {
                Some(m) => {
                    let b = [m[0][3] * 100.0, m[1][3] * 100.0, m[2][3] * 100.0];
                    let d = ((c[0] * 100.0 - b[0]).powi(2) + (c[1] * 100.0 - b[1]).powi(2)
                        + (c[2] * 100.0 - b[2]).powi(2)).sqrt();
                    println!("RIGOFF bone={n} xyz_cm=({:.3},{:.3},{:.3}) dist_cm={:.3}",
                        b[0], b[1], b[2], d);
                }
                None => println!("RIGOFF bone={n} not-in-body-or-head"),
            }
        }
    }
}


#[cfg(test)]
mod eye_white_rig_input {
    //! **眼白那个纯 rig 的非等比，输入是什么**（2026-12-11 协调者派，而答法是跑多张卡）。
    //! 比值随卡片变 ⇒ 输入是卡片的脸型参数 ⇒ **那个非等比很可能本来就对**；
    //! 比值完全相同 ⇒ 与卡片无关 ⇒ 常数或写死的缩放 ⇒ 缺陷。
    //!
    //! **而这一趟带见证**（我自己立的那条）：**先印两张卡的脸型参数确实不同** ——
    //! 否则「比值相同」分不开「与卡片无关」与「这两张卡的脸其实一样」，
    //! **而那个警报会指向错的方向**。
    //! `OK_EYEW_GAME`／`OK_EYEW_CARDS`（逗号分隔，至少两张）。

    #[test]
    #[ignore = "需要原作游戏与几张卡"]
    fn the_eye_white_rig_ratio_follows_the_card() {
        let game = std::env::var("OK_EYEW_GAME").unwrap_or_default();
        let list = std::env::var("OK_EYEW_CARDS").unwrap_or_default();
        let cards: Vec<&str> = list.split(',').filter(|s| !s.is_empty()).collect();
        assert!(cards.len() >= 2, "至少要两张卡（读到 {}）", cards.len());
        let mut first_face: Option<Vec<f32>> = None;
        for card in &cards {
            let s = crate::session::open(std::path::Path::new(&game),
                Some(std::path::Path::new(card)), 0).expect("开卡失败");
            let short = std::path::Path::new(card).file_stem()
                .map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
            // **见证**：这张卡的脸型参数与第一张差几项、差多少。
            let face = s.shape_face.clone();
            let (diff_n, diff_max) = match &first_face {
                None => (usize::MAX, f32::NAN),
                Some(f0) => {
                    let mut n = 0;
                    let mut m = 0.0f32;
                    for (a, b) in f0.iter().zip(face.iter()) {
                        let d = (a - b).abs();
                        if d > 1e-4 { n += 1 }
                        if d > m { m = d }
                    }
                    (n, m)
                }
            };
            if diff_n == usize::MAX {
                println!("EYEIN card={short} face_len={} (这是基准卡)", face.len());
            } else {
                println!("EYEIN card={short} face_len={} diff_vs_first={} max_diff={:.4}",
                    face.len(), diff_n, diff_max);
            }
            if first_face.is_none() { first_face = Some(face) }
            for p in s.parts.iter().filter(|p| p.name.starts_with("cf_Ohitomi_L")) {
                let bb = |v: &[[f32; 3]], k: usize| {
                    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
                    for q in v { if q[k] < lo { lo = q[k] } if q[k] > hi { hi = q[k] } }
                    (hi - lo) * 1000.0
                };
                if p.positions.is_empty() || p.rest_positions.is_empty() { continue }
                let (rw, rh) = (bb(&p.rest_positions, 0), bb(&p.rest_positions, 1));
                let (dw, dh) = (bb(&p.positions, 0), bb(&p.positions, 1));
                println!("EYEIN   {} name={} rest=({:.2},{:.2}) delivered=({:.2},{:.2}) \
                    w_ratio={:.4} h_ratio={:.4}", short, p.name, rw, rh, dw, dh, dw / rw, dh / rh);
            }
        }
    }
}

/// Steps the clothes chains take when a still character's body was edited (`update_clothes_dynamics_from`).
fn clothes_edit_steps()->usize {
    #[cfg(test)]
    if let Some(n)=std::env::var("OK_CLOTHES_EDIT_STEPS").ok().and_then(|v|v.parse().ok()) {return n;}
    CLOTHES_EDIT_STEPS
}
/// C050's skirt against a rebuilt character: 12 steps left it 19 mm off, 18 3 mm, 40 0.6 mm; one step is about 0.25 ms.
const CLOTHES_EDIT_STEPS:usize=18;

#[cfg(test)]
#[test]
#[ignore = "requires Demo/C050 and base_v1"]
fn live_height_follows() {
    std::env::set_var("OK_SKELMESH","0");
    let card=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/Demo/C050.png");
    let mut s=crate::oklib::open_test_card(&card,0).unwrap();
    s.external_animation=Some(true);
    let mut body=s.shape_body.clone();
    let face=s.shape_face.clone();
    let mut samples = Vec::new();
    for (h,live) in [(0.,false),(1.,true),(0.,true),(1.,false)] {
        body[0]=h;
        if live {s.apply_shape_live(&body,&face)} else {s.apply_shape(&body,&face)}
        s.skin_all();
        let sk=s.body_skel.as_ref().unwrap();
        let y=|n:&str| sk.world_tf(n).unwrap()[1][3];
        let mut sum=0.;
        let mut weight=0.;
        for p in s.parts.iter().filter(|p|p.skel_kind==1 && p.role=="body") {
            for ((v,ids),ws) in p.positions.iter().zip(&p.bone_idx).zip(&p.weights) {
                for (&id,&w) in ids.iter().zip(ws) {
                    if w>0. && sk.names[id as usize].contains("bust") {sum+=v[1]*w;weight+=w;}
                }
            }
        }
        assert!(weight > 0. && s.body_dynamic_runtime.is_some());
        samples.push([y("cf_j_spine03"), y("cf_j_bust03_L"), y("cf_j_bust03_R"), sum / weight]);
        eprintln!("h={h} live={live} spine={} L={} R={} mesh={} weight={weight} physics={}",y("cf_j_spine03"),y("cf_j_bust03_L"),y("cf_j_bust03_R"),sum/weight,s.body_dynamic_runtime.is_some());
    }
    for (actual, reference) in [(samples[1], samples[3]), (samples[2], samples[0])] {
        for (value, expected) in actual.into_iter().zip(reference) {
            assert!((value - expected).abs() < 0.01, "live {actual:?} vs rebuilt {reference:?}");
        }
    }
    assert!(samples[1][0] - samples[0][0] > 0.15);
}

/// Every body slider dragged to both ends and back on a still character: what the live edit shows is what the same values
/// give when the character is built again, for all four Ver02 chains (bust and hips) and every body vertex.
/// Her clothes too. Reverse: skip the hips (`kind` 2 / 3) in `reanchor_chains`; `OK_CLOTHES_EDIT_STEPS=0`.
#[cfg(test)]
#[test]
#[ignore = "requires Demo/C050 and base_v1"]
fn live_body_sliders_carry_all_four_chains() {
    std::env::set_var("OK_SKELMESH","0");
    let card=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/CharacterCards/Demo/C050.png");
    let mut s=crate::oklib::open_test_card(&card,0).unwrap();
    s.external_animation=Some(true);
    let original=s.shape_body.clone();
    let face=s.shape_face.clone();
    s.apply_shape(&original,&face);
    let shot=|s:&mut OkSession| {
        s.skin_all();
        let sk=s.body_skel.as_ref().unwrap();
        let bones=s.body_dynamic_runtime.as_ref().unwrap().bone_positions(sk);
        let vertices:Vec<[f32;3]>=s.parts.iter().filter(|p|p.skel_kind==1&&p.role=="body").flat_map(|p|p.positions.iter().copied()).collect();
        let worn:Vec<(String,Vec<[f32;3]>)>=s.parts.iter().filter(|p|p.role.starts_with("clothes")).map(|p|(p.name.clone(),p.positions.clone())).collect();
        (bones,vertices,worn)
    };
    let (start,rest,_)=shot(&mut s);
    for kind in 0..4 {assert!(start.iter().any(|(k,_)|*k==kind),"chain {kind} is not in this body");}
    let far=|a:&[f32;3],b:&[f32;3]|(0..3).map(|k|(a[k]-b[k]).powi(2)).sum::<f32>().sqrt();
    let mut live=Vec::new();
    let mut spent=std::time::Duration::ZERO;
    for index in 0..original.len() {
        for value in [0.0,1.0,original[index]] {
            let mut body=original.clone();body[index]=value;
            let t=std::time::Instant::now();s.apply_shape_live(&body,&face);spent+=t.elapsed();
            live.push((index,value,body,shot(&mut s)));
        }
    }
    eprintln!("live edit {:.2} ms",spent.as_secs_f64()*1000.0/live.len() as f64);
    let mut bad=Vec::new();
    let mut moved=std::collections::BTreeSet::new();
    for (index,value,body,(bones,vertices,worn)) in &live {
        let travel=vertices.iter().zip(&rest).map(|(a,b)|far(a,b)).fold(0f32,f32::max);
        let hip=bones.iter().zip(&start).filter(|((k,_),_)|*k>1).map(|((_,a),(_,b))|far(a,b)).fold(0f32,f32::max);
        if travel>0.005 {moved.insert(*index);}
        s.apply_shape(body,&face);
        let (want_bones,want_vertices,want_worn)=shot(&mut s);
        assert!(!vertices.is_empty()&&vertices.len()==want_vertices.len());
        let mut chain=[0f32;4];
        for ((kind,a),(_,b)) in bones.iter().zip(&want_bones) {chain[*kind]=chain[*kind].max(far(a,b));}
        let vertex=vertices.iter().zip(&want_vertices).map(|(a,b)|far(a,b)).fold(0f32,f32::max);
        let line=format!("body[{index}]={value:.2}: vertex {vertex:.5}, bust {:.5} {:.5}, hips {:.5} {:.5}; moved {travel:.4}, hip bones {hip:.4}",chain[0],chain[1],chain[2],chain[3]);
        let mut garment=(0f32,String::new());
        for ((name,a),(_,b)) in worn.iter().zip(&want_worn) {
            let off=a.iter().zip(b).map(|(a,b)|far(a,b)).fold(0f32,f32::max);
            if off>garment.0 {garment=(off,name.clone());}
        }
        let line=format!("{line}; clothes {:.5} {}",garment.0,garment.1);
        eprintln!("{line}");
        if vertex>=0.01||garment.0>=0.01||chain[0].max(chain[1])>=0.01||chain[2].max(chain[3])>=0.001 {bad.push(line);}
    }
    // Equal because nothing moved would prove nothing.
    assert!(moved.len()>=20,"only these sliders move the body: {moved:?}");
    assert!(bad.is_empty(),"{} live edits differ from a rebuilt character:\n{}",bad.len(),bad.join("\n"));
}
