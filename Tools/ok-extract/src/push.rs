//! Parts into the session: the push context and batch (rig, texture transforms, emit in parallel), push_meshes and list entry lookups.
use super::*;

/// One push_meshes call kept for a PushBatch: what its rig, texture transforms and emit read (OK_FIRSTLOAD=A2).
pub(crate) struct PushCtx<'a, 's> {
    out_dir: Option<&'a Path>,
    game_root: &'a Path,
    role: String,
    slot: Option<i32>,
    category_no: Option<i32>,
    guid: Option<String>,
    property: Option<String>,
    name: Option<String>,
    // Borrowed for an immediate call; a kept call owns them, since a later pass can change the body (clothes).
    body_skel: Option<std::borrow::Cow<'s, crate::pose::Skeleton>>,
    head_skel: Option<std::borrow::Cow<'s, crate::pose::Skeleton>>,
    parent_key: Option<String>,
    hair_color: Option<[[f32; 4]; 3]>,
    part_skel: Option<crate::pose::Skeleton>,
    part_local: Option<crate::pose::Mat4>,
    me_tex: Option<&'a crate::card::MeTexMap>,
    me_color: Option<&'a crate::card::MeColorMap>,
    outfit: i32,
    alpha_mask: Option<(Vec<u8>, f32, f32)>,
    accessory_assignment: Option<crate::unity::AccessoryBodyBinding>,
    convert_normals: bool,
    // This thread's state when the call was made: the accessory moves (begin_acc_place), the clothes states and the
    // profile switches, re-applied on the worker that runs the item.
    acc_place: Option<[crate::pose::Mat4; 2]>,
    clothes_active: Option<[u8; 9]>,
    clothes_requested: Option<[u8; 9]>,
    overrides: Vec<(&'static str, Option<&'static str>)>,
    // The hair gloss texture's sampling for the emitted parts that carry one (accessory_extract).
    hair_gloss_sampling: Option<[i32; 5]>,
    // Her body's DynamicBoneColliders and KKS_Colliders flags for this open (open_colliders), taken when the call was made.
    colliders: Option<std::sync::Arc<OpenColliders>>,
}

/// The character colliders a part's DynamicBones get when it is loaded: ChaControl.LoadCharaFbxData replaces every
/// DynamicBone's m_Colliders with all of objBodyBone's DynamicBoneColliders before the prefab simulates once
/// (ChaControl.cs:7199-7206). The open-time warm-up ran with none, so C006's long necktie (j_acs chain under
/// a_n_bust_f) settled straight through her breasts, 5-8 cm behind her shirt, and the idle reader showed only the bow.
pub(crate) type OpenColliders = (crate::dbone::BodyColliderSet, crate::dbone::game_colliders::Flags);
thread_local! {
    static OPEN_COLLIDERS: std::cell::RefCell<Option<std::sync::Arc<OpenColliders>>> = const { std::cell::RefCell::new(None) };
}
/// Until dropped, push calls made on this thread warm their DynamicBones against these colliders.
pub(crate) struct OpenCollidersScope(Option<std::sync::Arc<OpenColliders>>);
pub(crate) fn open_colliders(set: crate::dbone::BodyColliderSet, flags: crate::dbone::game_colliders::Flags) -> OpenCollidersScope {
    OpenCollidersScope(OPEN_COLLIDERS.with(|c| c.replace(Some(std::sync::Arc::new((set, flags))))))
}
impl Drop for OpenCollidersScope {
    fn drop(&mut self) { let previous = self.0.take(); OPEN_COLLIDERS.with(|c| *c.borrow_mut() = previous); }
}
/// The last field: a hair slot MaterialEditor switched into the `main_item_studio` family (`me_studio_hair`).
pub(crate) type PushWork = (usize, ExtractedMesh, bool, bool, bool);
pub(crate) type PushDone = (usize, ExtractedMesh, Option<crate::session::AccessoryRuntime>);

/// OK_FIRSTLOAD=A2: push_meshes calls of one card open, kept until `flush`. A call has only a mesh or two, so
/// running its own meshes in parallel gained nothing; the batch runs every kept mesh's rig and texture transforms
/// (PNG decode/re-encode, flips, tints, masks, normal conversion) at once, then emits them in call order, which keeps
/// the output identical. Nothing between the calls reads the emitted parts.
#[derive(Default)]
pub(crate) struct PushBatch<'a> {
    groups: Vec<(PushCtx<'a, 'static>, Vec<PushWork>)>,
    /// Accessory slots whose colour bake and push wait for the flush (accessory_extract::emit), each with the number of
    /// groups kept before it (its place among the calls).
    slots: Vec<(usize, crate::accessory_extract::Deferred<'a>)>,
}
impl<'a> PushBatch<'a> {
    pub(crate) fn defer_accessory(&mut self, slot: crate::accessory_extract::Deferred<'a>) {
        self.slots.push((self.groups.len(), slot));
    }
    pub(crate) fn flush(&mut self, parts: &mut Vec<ManifestPart>, session_parts: &mut Vec<crate::session::SessionPart>,
        seen: &mut std::collections::HashSet<String>) -> Result<(), String> {
        use rayon::prelude::*;
        // OK_PROFILE: which phase of the batch the time goes to (the parallel ones and the serial ones between them).
        let t_phase = std::time::Instant::now();
        // The kept accessory slots: their colour bakes at once, then their pushes in their places, in call order.
        let mut slots = std::mem::take(&mut self.slots);
        if !slots.is_empty() {
            crate::session::native_parallel_work(|| slots.par_iter_mut().for_each(|(_, slot)| slot.color()));
            crate::profile_tick("batch: slot colour (par)", t_phase);
            let t_phase = std::time::Instant::now();
            let kept = std::mem::take(&mut self.groups);
            let mut kept = kept.into_iter();
            let mut taken = 0;
            for (at, slot) in slots {
                while taken < at { if let Some(g) = kept.next() { self.groups.push(g); } taken += 1; }
                slot.finish(parts, session_parts, seen, self)?;
            }
            self.groups.extend(kept);
            crate::profile_tick("batch: slot finish (serial)", t_phase);
        }
        let t_phase = std::time::Instant::now();
        let groups = std::mem::take(&mut self.groups);
        let (ctxs, works): (Vec<PushCtx<'a, 'static>>, Vec<Vec<PushWork>>) = groups.into_iter().unzip();
        let items: Vec<(usize, PushWork)> = works.into_iter().enumerate().flat_map(|(g, w)| w.into_iter().map(move |item| (g, item))).collect();
        // An accessory item's transform depends only on the mesh and the call's inputs: the same item in the view's next
        // opens (a conversion opens every outfit in six garment states, the accessories mostly the same each time) takes
        // the transformed mesh kept by content (~1500 transforms a card, ~5 s, before).

        let ctx_keys: Vec<Option<[u64; 2]>> = ctxs.iter().map(|ctx| ctx.memo_fingerprint()).collect();
        let keys: Vec<Option<String>> = crate::session::native_parallel_work(|| items.par_iter().map(|(g, item)| ctx_keys[*g].map(|c| {
            let mut h = StreamHash::default();
            {
                let mut w = std::io::BufWriter::with_capacity(1 << 16, &mut h);
                // (obj and texture_plan are not serialized with the mesh)
                let _ = bincode::serialize_into(&mut w, &(c, item.2, item.3, &item.1, &item.1.obj, &item.1.texture_plan));
                let _ = std::io::Write::flush(&mut w);
            }
            let [a, b] = h.finish();
            format!("push_acc|{a:016x}{b:016x}")
        })).collect());
        let mut done: Vec<Option<(usize, PushDone)>> = Vec::with_capacity(items.len());
        let mut todo = Vec::new();
        for (n, ((g, item), key)) in items.into_iter().zip(keys).enumerate() {
            match key.as_deref().and_then(crate::view_memo_get::<(ExtractedMesh, Option<crate::session::AccessoryRuntime>)>) {
                Some((mesh, runtime)) => done.push(Some((g, (item.0, mesh, runtime)))),
                None => { done.push(None); todo.push((n, g, item, key)); }
            }
        }
        crate::profile_tick("batch: keys+memo (par+serial)", t_phase);
        let t_phase = std::time::Instant::now();
        if profile_enabled() { eprintln!("ok-extract: PUSHMEMO hits={} misses={} keyed_misses={}", done.iter().filter(|d| d.is_some()).count(), todo.len(), todo.iter().filter(|t| t.3.is_some()).count()); }
        let ran: Vec<(usize, usize, Option<String>, PushDone)> = crate::session::native_parallel_work(||
            todo.into_par_iter().map(|(n, g, item, key)| (n, g, key, ctxs[g].run_on_worker(item))).collect());
        crate::profile_tick("batch: transform (par)", t_phase);
        let t_phase = std::time::Instant::now();
        let t_sub = std::time::Instant::now();
        for (n, g, key, d) in ran {
            if let Some(key) = key { crate::view_memo_put(key, (d.1.clone(), d.2.clone())); }
            done[n] = Some((g, d));
        }
        crate::profile_tick("batch: emit/memo_put", t_sub);
        let t_sub = std::time::Instant::now();
        let mut by_group: Vec<Vec<PushDone>> = (0..ctxs.len()).map(|_| Vec::new()).collect();
        for (g, d) in done.into_iter().flatten() { by_group[g].push(d); }
        crate::profile_tick("batch: emit/regroup", t_sub);
        // **The `main_alpha` parts' alpha verdicts on the pool first** (`session::native_alpha_verdict`, kept by
        // content): the output below is sequential and each verdict rasterises the part's UVs over its texture --
        // Loreley's 8 such parts were 6.9 s one after another (2026-12-22). A verdict asked here for a texture `emit`
        // then changes (a clothes part with no main texture, a mod's post-processing) is simply asked again there.
        let t_sub = std::time::Instant::now();
        if std::env::var_os("OK_ALPHA_VERDICT_SERIAL").is_none() {
            let alpha: Vec<&ExtractedMesh> = by_group.iter().flatten().map(|d| &d.1).filter(|m| m.texture_png.is_some()
                && m.mat.as_ref().is_some_and(|mat| mat.shader.eq_ignore_ascii_case("Shader Forge/main_alpha"))).collect();
            if alpha.len() > 1 {
                crate::session::native_parallel_work(|| alpha.par_iter().for_each(|m| { crate::session::native_alpha_verdict(m); }));
            }
        }
        crate::profile_tick("batch: alpha verdicts (par)", t_sub);
        let t_sub = std::time::Instant::now();
        for (ctx, done) in ctxs.iter().zip(by_group) { ctx.emit(done, parts, session_parts)?; }
        crate::profile_tick("batch: emit/ctx.emit", t_sub);
        crate::profile_tick("batch: emit (serial)", t_phase);
        Ok(())
    }
}

/// A streamed 96-bit content hash (CRC-32 and a four-lane multiply-rotate mix, with the length) for memo keys of
/// large values: bincode writes the value straight into it.
#[derive(Default)]
pub(crate) struct StreamHash { crc: crc32fast::Hasher, lanes: [u64; 4], buf: [u8; 32], n: usize, total: u64 }
impl StreamHash {
    fn block(&mut self, b: &[u8; 32]) {
        for (i, lane) in self.lanes.iter_mut().enumerate() {
            let w = u64::from_le_bytes(b[i * 8..i * 8 + 8].try_into().unwrap());
            *lane = (*lane ^ w).wrapping_add(0x9E37_79B9_7F4A_7C15 ^ i as u64).wrapping_mul(0xFF51_AFD7_ED55_8CCD).rotate_left(29);
        }
    }
    pub(crate) fn finish(mut self) -> [u64; 2] {
        let mut last = [0u8; 32];
        last[..self.n].copy_from_slice(&self.buf[..self.n]);
        last[24..].copy_from_slice(&(self.total ^ ((self.n as u64) << 56)).to_le_bytes());
        self.block(&last);
        let mut h = self.lanes[0];
        for lane in &self.lanes[1..] { h = (h ^ lane.rotate_left(17)).wrapping_mul(0xC4CE_B9FE_1A85_EC53); }
        [h, ((self.crc.finalize() as u64) << 32) | (self.total & 0xFFFF_FFFF)]
    }
}
impl std::io::Write for StreamHash {
    fn write(&mut self, mut data: &[u8]) -> std::io::Result<usize> {
        let len = data.len();
        self.crc.update(data);
        self.total += len as u64;
        if self.n > 0 {
            let take = (32 - self.n).min(data.len());
            self.buf[self.n..self.n + take].copy_from_slice(&data[..take]);
            self.n += take; data = &data[take..];
            if self.n < 32 { return Ok(len); }
            let b = self.buf; self.block(&b); self.n = 0;
        }
        let mut chunks = data.chunks_exact(32);
        for c in &mut chunks { self.block(c.try_into().unwrap()); }
        let rest = chunks.remainder();
        self.buf[..rest.len()].copy_from_slice(rest); self.n = rest.len();
        Ok(len)
    }
    fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
}

impl<'a, 's> PushCtx<'a, 's> {
    /// Hash of everything an accessory item's transform reads besides the mesh (None: not kept, see flush). The garment
    /// states are not in it: an accessory's transform reads them only for an outer garment's alpha mask, which an
    /// accessory call does not carry. Nor are the outfit and the card property: the transform reads them only to find
    /// the slot's MaterialEditor rows, which are in it (the same hair in every outfit transforms once).
    fn memo_fingerprint(&self) -> Option<[u64; 2]> {
        if !self.role.contains("acc") || self.alpha_mask.is_some() || self.out_dir.is_some() { return None; }
        // The MaterialEditor rows me_texture / me_maintex and the colour pass read: (object type, coordinate, slot).
        let (ot, slot) = (me_object_type(&self.role), me_slot(&self.role, self.property.as_deref()));
        let coord = if ot == Some(4) { 0 } else { self.outfit };
        let matches = |&(t, c, s, _, _): &(i32, i32, i32, String, String)| Some(t) == ot && c == coord && Some(s) == slot;
        let mut tex: Vec<_> = self.me_tex.into_iter().flatten().filter(|(k, _)| matches(k))
            .map(|(k, v)| (&k.3, &k.4, serde_bytes::Bytes::new(v.as_slice()))).collect();
        tex.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
        let mut color: Vec<_> = self.me_color.into_iter().flatten().filter(|(k, _)| matches(k)).map(|(k, v)| (&k.3, &k.4, *v)).collect();
        color.sort_by(|a, b| (a.0, a.1).cmp(&(b.0, b.1)));
        let mut h = StreamHash::default();
        let mut w = std::io::BufWriter::with_capacity(1 << 16, &mut h);
        bincode::serialize_into(&mut w, &((self.game_root.to_string_lossy(), &self.role, self.category_no, &self.guid, ot, slot,
            self.me_tex.is_some(), self.me_color.is_some(), tex, color, self.body_skel.as_deref(), self.head_skel.as_deref()),
            (&self.parent_key, self.hair_color, &self.part_skel, self.part_local,
            &self.accessory_assignment, self.convert_normals, &self.acc_place, &self.overrides, self.hair_gloss_sampling,
            self.colliders.as_deref()))).ok()?;
        std::io::Write::flush(&mut w).ok()?;
        drop(w);
        Some(h.finish())
    }
    fn run_on_worker(&self, item: PushWork) -> PushDone {
        let _profile = crate::profile::scope(&self.overrides);
        let _active = self.clothes_active.map(crate::unity::set_session_clothes_states);
        let _requested = self.clothes_requested.map(crate::unity::request_clothes_states);
        let (t, name) = (std::time::Instant::now(), item.1.name.clone());
        let done = self.transform(item);
        if std::env::var_os("OK_A2_TRACE").is_some() { eprintln!("ok-extract: A2 item {} {} {:.1}ms thread={:?}", self.role, name, t.elapsed().as_secs_f64()*1000., std::thread::current().id()); }
        done
    }
    /// The runtime rig and texture transforms of one mesh.
    fn transform(&self, (i, mut mesh, source_program, native_hair_color, me_studio_hair): PushWork) -> PushDone {
        let (role, property, game_root, outfit) = (self.role.as_str(), &self.property, self.game_root, self.outfit);
        let (body_skel, head_skel, part_skel, part_local) = (self.body_skel.as_deref(), self.head_skel.as_deref(), self.part_skel.as_ref(), self.part_local.as_ref());
        let (parent_key, hair_color, me_tex, me_color) = (self.parent_key.as_deref(), self.hair_color, self.me_tex, self.me_color);
        let (accessory_assignment, acc_place, convert_normals) = (self.accessory_assignment.as_ref(), &self.acc_place, self.convert_normals);
        let alpha_mask = self.alpha_mask.as_ref().map(|(mask, scale, offset)| (mask.as_slice(), *scale, *offset));
            let mut runtime_accessory = if role.contains("acc")
                && std::env::var("OK_RUNTIME_ACCESSORY").ok().as_deref() != Some("0") {
                let key = parent_key.unwrap_or("");
                let parent = bone_world(body_skel, head_skel, key);
                let locals = acc_place.clone()
                    .or_else(|| part_local.map(|l| [*l, identity_move()]));
                match (parent, locals) {
                    (Some(parent), Some(locals)) => {
                        if let Some(binding)=accessory_assignment.filter(|binding|ids_hit(&mesh.renderer_ids,&binding.renderers)) {
                            crate::session::AccessoryRuntime::from_assigned_accessory(&mesh,part_skel,key,&locals,&parent,binding.armature_root)
                        } else {crate::session::AccessoryRuntime::from_source(&mesh,part_skel,key,&locals,&parent)}
                    },
                    _ => None,
                }
            } else if role.contains("hair") {
                bone_world(body_skel, head_skel, "cf_J_FaceUp_ty").and_then(|parent|
                    crate::session::AccessoryRuntime::from_hair_source(&mesh, part_skel, &parent))
            } else if role.starts_with("clothes") {
                let (copy_dynamic, component) = clothes_load_settings(property.as_deref().unwrap_or(""));
                let rig = |mesh: &crate::unity::ExtractedMesh| body_skel.and_then(|body| crate::session::AccessoryRuntime::from_clothes_source(
                    mesh, part_skel, body, copy_dynamic, component, part_local, crate::dbone::implant::installed(game_root)));
                let built = rig(&mesh);
                // Where the garment will be PhysX cloth, more triangles (its region is known from the rig: a grafted
                // garment's chains), and the rig built again from them.
                match built {
                    Some(r) if crate::cloth_px::refine_mesh(&mut mesh, role, &r) > 0 => rig(&mesh),
                    other => other,
                }
            } else { None };
            if role.starts_with("clothes") {if let Some(runtime)=&mut runtime_accessory {runtime.coordinate_clothes();}}
            if let Some(runtime) = &mut runtime_accessory {
                let none = crate::dbone::BodyColliderSet::default();
                let (native, flags) = self.colliders.as_deref().map_or((&none, crate::dbone::game_colliders::Flags::default()), |(set, flags)| (set, *flags));
                if let Some((positions, normals,tangents)) = runtime.update_render(body_skel, head_skel, native, flags, 0.0) {
                    mesh.positions = positions; mesh.normals = normals;mesh.tangents=tangents;
                }
            } else {
                rig_mesh(&mut mesh, role, body_skel, head_skel, parent_key, part_skel, part_local, None, acc_place.clone());
            }
            if std::env::var("OK_MATDIAG").is_ok() {
                if let Some(mm) = mesh.mat.as_ref() {
                    let slots: Vec<&str> = mm.tex_slots.iter().map(|(k, _)| k.as_str()).collect();
                    eprintln!(
                        "ok-extract: MAT {} role={} shader={} q={} kw={} colors={:?} slots={:?}",
                        mesh.name,
                        role,
                        mm.shader,
                        mm.render_queue,
                        mm.keywords.join(","),
                        mm.colors,
                        slots
                    );
                }
            }
            // Accessory colour is baked in `color_accessory_meshes`. A second
            // name-contains-hair tint here would multiply ColorMatch / ME again.
            let hair_like = role.contains("hair") && !role.contains("acc");
            if hair_like && std::env::var("OK_HAIR_DUMP").is_ok() {
                let stem: String = mesh
                    .name
                    .chars()
                    .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                    .collect();
                if let Some(t) = mesh.texture_png.as_deref() {
                    let _ = std::fs::write(
                        crate::dump_path(&format!("hd_main_{stem}.png")),
                        t,
                    );
                }
                if let Some(t) = mesh.color_mask_png.as_deref() {
                    let _ = std::fs::write(
                        crate::dump_path(&format!("hd_mask_{stem}.png")),
                        t,
                    );
                }
            }
            let allow_me_color = false;
            let is_glasses = mesh.mat.as_ref().is_some_and(|m| matches!(
                m.shader.to_ascii_lowercase().as_str(),
                "koikano/main_clothes_item_glasses" | "shader forge/toon_glasses_lod0"
            ));
            let is_kkuts = mesh.mat.as_ref().is_some_and(|m| crate::is_kkuts_shader(&m.shader));
            if me_studio_hair && hair_like {
                // `me_studio_hair`: the game writes the card's hair colours into the material (ChangeSettingHairColor),
                // and the studio item program multiplies them through `_ColorMask` -- baking them into the texture below
                // left the prefab's own `_Color` (C095 / 023 outfit 7 `U_Char4`: brown) for that program to draw.
                crate::profile::line(format!("ok-extract: hair colours into the material of an ME main_item_studio hair part={} cols={hair_color:?}", mesh.name));
            }
            // Her own hair, not an ornament: which of the four (its colours go on being hers, live_hair.rs).
            let own_hair = self.category_no.filter(|c| hair_like && (101..=104).contains(c)).map(|c| (c - 101) as usize);
            if source_program || is_kkuts || allow_me_color || native_hair_color || is_glasses || (me_studio_hair && hair_like) {
                // Both shader families sample the original full-resolution mask;
                // glasses shaders likewise consume raw _Color.._Color4 directly.
                if hair_like {
                    if let Some(cols) = hair_color {
                        for (key, color) in ["_Color", "_Color2", "_Color3"].iter().zip(cols.iter()) {
                            set_material_color(&mut mesh, key, *color);
                        }
                        if let Some(slot) = own_hair { crate::live_hair::mark(&mut mesh, slot, [Some(0), Some(1), Some(2), Some(3), Some(4)]); }
                    }
                    if mesh.texture_png.is_none() && !is_glasses {
                        mesh.texture_png = crate::unity::solid_png([1.0; 4], 8, 8);
                    }
                } else if is_glasses && role.starts_with("clothes") {
                    if let Some(cols) = hair_color {
                        set_material_color(&mut mesh, "_Color", cols[0]);
                    }
                }
            } else if hair_like && std::env::var("OK_HAIR_RAW").is_ok() {
                // diagnostic: keep the raw hair texture (skip the colour-mask tint)
            } else if hair_like {
                if let Some(cols) = hair_color {
                    let white = crate::unity::solid_png([1.0, 1.0, 1.0, 1.0], 8, 8);
                    let png = mesh.texture_png.as_deref().or(white.as_deref());
                    if let Some(png) = png {
                        if let Some(tinted) = crate::unity::hair_get_diffuse(
                            png,
                            mesh.color_mask_png.as_deref(),
                            cols[0],
                            cols[1],
                            cols[2],
                        ) {
                            if let Some(slot) = own_hair {
                                let (main, mask) = (png.to_vec(), mesh.color_mask_png.clone());
                                crate::live_hair::baked(&mut mesh, &tinted, &main, mask.as_deref(), std::array::from_fn(|f| Ok((slot, f))), true);
                                crate::live_hair::mark(&mut mesh, slot, [None, None, None, Some(3), Some(4)]);
                            }
                            mesh.texture_png = Some(tinted);
                        }
                    } else {
                        mesh.texture_png = crate::unity::solid_png(cols[0], 64, 64);
                    }
                }
            } else if role.starts_with("clothes") {
                if let Some(cols) = hair_color {
                    if let Some(png) = mesh.texture_png.as_ref() {
                        if let Some(tinted) = crate::unity::tint_png(png, cols[0]) {
                            mesh.texture_png = Some(tinted);
                        }
                    }
                }
            }
            // Accessories already swapped ME MainTex inside `color_accessory_meshes`
            // and baked ColorMask on top. Replacing again would drop that bake.
            if role.contains("acc") {
                // already baked
            } else if let Some(png) = me_maintex(me_tex, outfit, role, property.as_deref(), &mesh) {
                eprintln!(
                    "ok-extract: ME MainTex role={role} name={} mat={} bytes={}",
                    mesh.name,
                    mesh.mat.as_ref().map(|m| m.name.as_str()).unwrap_or(""),
                    png.len()
                );
                mesh.texture_png = Some(png.to_vec());
                mark_material_editor_main_texture(&mut mesh);
            }
            let is_kkuss = mesh.mat.as_ref().is_some_and(|m| crate::is_kkuss_shader(&m.shader));
            let allow_me_color = is_kkuss;
            if let Some(png) = me_texture(me_tex, outfit, role, property.as_deref(), &mesh, "detailmask") {
                mesh.detail_mask_png = Some(png.to_vec());
                if source_program || is_kkuts || is_kkuss {mark_material_editor_texture(&mut mesh,"_DetailMask");}
                else {mesh.runtime_textures.remove("_DetailMask");crate::material_editor::log_rt_site("push.non-source-program",&mesh.name,"_DetailMask",None);}
            }
            if let Some(png) = me_texture(me_tex, outfit, role, property.as_deref(), &mesh, "linemask") {
                mesh.line_mask_png = Some(png.to_vec());
                if source_program || is_kkuts || is_kkuss {mark_material_editor_texture(&mut mesh,"_LineMask");}
            }
            // A resolved material's null NormalMap is authoritative. A decoded
            // normal retained from an earlier renderer/material must not survive
            // a null binding. A later ME assignment still replaces it below.
            clear_unbound_normal_map(&mut mesh);
            if let Some(png) = me_texture(me_tex, outfit, role, property.as_deref(), &mesh, "normalmap") {
                mesh.normal_map_png = Some(png.to_vec());
                if source_program || is_glasses {mark_material_editor_texture(&mut mesh,"_NormalMap");}
            }
            let me_alpha_mask = me_texture(me_tex, outfit, role, property.as_deref(), &mesh, "alphamask").is_some();
            if let Some(png) = me_texture(me_tex, outfit, role, property.as_deref(), &mesh, "alphamask") {
                mesh.alpha_mask_png = Some(png.to_vec());
                if source_program || is_kkuts || is_kkuss {mark_material_editor_texture(&mut mesh,"_AlphaMask");}
            }
            // MaterialEditor replaces _NormalMap with a blitted RenderTexture after
            // it applies texture overrides. Its normal_convert fragment writes
            // (1, source.g, source.b, source.a), not just a vertically flipped
            // source texture. Match the texture actually sampled by the game.
            if convert_normals {
                if let Some(png) = mesh.normal_map_png.take() {
                    let overridden=me_texture(me_tex,outfit,role,property.as_deref(),&mesh,"normalmap").is_some();
                    let srgb=overridden || mesh.runtime_textures.get("_OKSourceNormalMap").is_some_and(|s|s[3]==1);
                    // MaterialEditor blits a linear normal source into a sRGB
                    // RenderTexture. Its stored RGB is sRGB encoded, then the
                    // native shader samples it through a sRGB sampler. Keep the
                    // legacy normal representation unchanged.
                    mesh.normal_map_png=Some(if source_program || is_glasses {
                        mark_native_runtime_normal_texture(&mut mesh,"_NormalMap");
                        normal_map_stored_png_from(png,srgb,!overridden,overridden,"_NormalMap")
                    } else {convert_runtime_normal_map_rows(png,srgb,!overridden)});
                    if let Some(p)=mesh.normal_map_png.as_ref() {
                        crate::clothes_texture::note_normal_map(role,&mesh.name,p,srgb);
                    }
                }
            }
            if role.contains("acc") {
                // Static Unity Texture2D rows are bottom-up. Accessory colour
                // baking preserves those rows; card ME PNGs are already top-down.
                // Normalize at the rendering boundary, before paired alpha masks,
                // because UE sends (u,1-v) for the native mesh UVs.
                if me_maintex(me_tex, outfit, role, property.as_deref(), &mesh).is_none() {
                    if let Some(png) = mesh.texture_png.take() {
                        mesh.texture_png = Some(match flip_png_v(&png) { Some(out) => { crate::live_hair::turned(&mut mesh); out } None => png });
                    }
                }
                let flip: [bool; 4] = ["detailmask", "linemask", "alphamask", "normalmap"]
                    .map(|key| me_texture(me_tex, outfit, role, property.as_deref(), &mesh, key).is_none());
                for (needs_flip, data) in [
                    // ParsedBundle already calls orient_raw_mask for these
                    // authored Texture2D slots. The legacy accessory bake expects
                    // its old orientation; the native shader samples the source
                    // UV and must not reverse the rows for a second time.
                    (flip[0] && !source_program, &mut mesh.detail_mask_png),
                    (flip[1] && !source_program, &mut mesh.line_mask_png),
                    (flip[2] && !source_program, &mut mesh.alpha_mask_png),
                    (flip[3] && !convert_normals, &mut mesh.normal_map_png),
                    (true, &mut mesh.hair_gloss_png),
                ] {
                    if needs_flip {
                        if let Some(png) = data.take() {
                            *data = Some(flip_png_v(&png).unwrap_or(png));
                        }
                    }
                }
            }
            let is_kkuts = mesh.mat.as_ref().is_some_and(|m| crate::is_kkuts_shader(&m.shader));
            // A clothes material MaterialEditor switched to a Studio item shader (main_item_studio, _alpha; xukmi's
            // Plus versions) samples _Color.._Color3 live through its ColorMask, so the card's ME colours have to reach
            // the material: before 2026-12-01 they did not, and the prefab's own _Color (red for the china dresses)
            // tinted the create texture — C074, C078, C079, C085, C087, C089 red where the game draws them with the
            // card's white _Color (CrowdAPNG rescan, Saved/Reports/yvonne-20261130/rescan/FINDINGS.md).
            let me_studio_item = mesh.mat.as_ref().is_some_and(|m| { let family = shader_family(&m.shader); family.contains("main_item_studio") && !family.contains("_add") });
            // `IBL_Shader` / `IBL_Shader_alpha` (the installed IBL programs, M_IBLOpaque / M_IBLAlpha) read `_Color` and its
            // alpha live, and nothing bakes a colour into their texture, so a card's ME colour has to land in the material
            // like it does in the game (`MaterialAPI.SetColor` writes whatever the shader). Without it 058 / 029's
            // `cf_m_panst_02.MECopy1` kept the clothes colour 0.31 with alpha 1 where the card says (1,1,1,0.0947): an opaque
            // black layer over sheer tights, the skin showing only at the silhouette as a burnt-orange rim (B2, 2026-12-21).
            let me_ibl = mesh.mat.as_ref().is_some_and(|m| m.shader.eq_ignore_ascii_case("IBL_Shader_alpha") || m.shader.eq_ignore_ascii_case("IBL_Shader"));
            // The game's own programs too: `MaterialAPI.SetColor` writes whatever property the material has. Only what is drawn
            // from somewhere else stays out: `_Color`.. are in the picture, the shade and line colours are the part's own fields
            // (below). Until 2026-12-24 all of them stayed out, and the colour of a garment's shine was the prefab's whatever
            // the card said. `OK_ME_NATIVE_COLORS=0`: as before.
            let whole = source_program || is_kkuts || allow_me_color || native_hair_color || is_glasses || me_studio_item || me_ibl;
            if whole || crate::profile::var("OK_ME_NATIVE_COLORS").as_deref() != Ok("0") {
                if let Some(overrides)=me_color {
                    if let (Some(ot),Some(s),Some(mat))=(me_object_type(role),me_slot(role,property.as_deref()),mesh.mat.as_mut()) {
                        let material=crate::card::me_mat_key(&mat.name);
                        for ((t,coord,slot,name,prop),value) in overrides {
                            if *t==ot && *coord==(if ot==4 {0}else{outfit}) && *slot==s && *name==material {
                                if !whole && !own_colour_of_native_program(&mat.shader,prop,|key|mat.colors.keys().any(|k|k.trim_start_matches('_').eq_ignore_ascii_case(key))) {continue;}
                                let requested=if prop.starts_with('_'){prop.clone()}else{format!("_{prop}")};
                                // MeColorMap intentionally normalizes names. Replace
                                // the authored canonical key so exact-case lookup
                                // cannot keep the pre-ME value instead.
                                let key=mat.colors.keys().filter(|k|k.eq_ignore_ascii_case(&requested)).min().cloned().unwrap_or(requested);
                                if !whole && std::env::var_os("OK_ME_NATIVE_LOG").is_some() {eprintln!("OKMENATIVE\t{role}\t{}\t{}\t{key}\t{:?}\t{value:?}",mat.name,mat.shader,mat.colors.get(&key));}
                                mat.colors.insert(key,*value);
                            }
                        }
                    }
                }
            }
            if source_program || (native_hair_color && !is_glasses) {
                let me_color_mask = me_texture(me_tex,outfit,role,property.as_deref(),&mesh,"colormask");
                if let Some(png) = me_color_mask {
                    mesh.color_mask_png = Some(png.to_vec());
                    // SetTexture changes the source to a runtime texture.
                    if source_program || is_kkuts || is_kkuss {mark_material_editor_texture(&mut mesh,"_ColorMask");}
                    else {mesh.runtime_textures.remove("_ColorMask");}
                }
                if let Some(png)=mesh.color_mask_png.take() {
                    mesh.color_mask_png=Some(if me_color_mask.is_some() {
                        png
                    } else {flip_png_v(&png).unwrap_or(png)});
                }
            }
            if is_glasses {
                if !role.contains("acc") {
                    let c4 = crate::accessories::mat_color(&mesh, "_Color4");
                    set_material_color(&mut mesh, "_Color4", c4);
                    let main_from_me = me_maintex(me_tex, outfit, role, property.as_deref(), &mesh).is_some();
                    let null_main = mesh.mat.as_ref().is_some_and(|mat| mat.slot("_MainTex").is_none_or(str::is_empty));
                    let native_main = if null_main && !main_from_me {
                        crate::unity::solid_png([1.; 4], 1, 1)
                    } else if main_from_me || role.starts_with("clothes") {
                        mesh.texture_png.clone().or_else(|| crate::unity::solid_png([1.; 4], 1, 1))
                    } else {
                        mesh.texture_png.as_deref().and_then(flip_png_v).or_else(|| mesh.texture_png.clone()).or_else(|| crate::unity::solid_png([1.; 4], 1, 1))
                    };
                    if let Some(png) = native_main {
                        mesh.shader_extra_textures.insert("_MainTex".into(), png);
                    }
                    let base = mesh.shader_extra_textures.get("_MainTex").map(Vec::as_slice);
                    mesh.texture_png = crate::accessories::bake_accessory_glass_color(base, c4);
                }
                let override_png = me_texture(me_tex, outfit, role, property.as_deref(), &mesh, "glassramp").map(|png| png.to_vec());
                let is_override = override_png.is_some();
                if let Some(data) = override_png.or_else(|| mesh.shader_extra_textures.remove("_GlassRamp")) {
                    if is_override { mark_material_editor_texture(&mut mesh, "_GlassRamp"); }
                    let data = if is_override { data } else { flip_png_v(&data).unwrap_or(data) };
                    mesh.shader_extra_textures.insert("_GlassRamp".into(), data);
                }
                if let Some(png) = mesh.normal_map_png.as_ref() {
                    mesh.shader_extra_textures.insert("_NormalMap".into(), png.clone());
                }
            }
            // **The three terms a Forge garment is clipped on, for the part that goes missing.**
            // `ForgeAlphaProgram.inl:14-31` (and `ForgeOpaqueProgram.inl:16-26`, the same shape) computes
            //   `r0.x = (v6.x != 0) ? 1 : 1 - _outline`
            //   `keep = min(max(1-_alpha_a, _AlphaMask.x), max(1-_alpha_b, _AlphaMask.y)) * _MainTex.w`
            //   clip when `min(r0.x, 10*keep) < 0.5`
            // The registers come from `struct FOKForgeTexture {Name; Index, Sampler, Dim;}`
            // (`KKRuntimeSharedMaterial.cpp:48`): the **first** number is the register, so Texture4 is
            // `_MainTex` and Texture5 is `_AlphaMask` in both recipes. I first read the second column as the
            // register and concluded the clip ran on `_Texture2`/`_Texture3` -- it does not, and the struct is
            // what settles it; `_Texture2`/`_Texture3` are the liquid pattern and its normal (`liquid01_t`,
            // `liquid01_n`, measured on a card), which the clip never reads.
            // So the three ways a garment can vanish here are: `_AlphaMask`'s A/B channels, *enabled* by
            // `_alpha_a`/`_alpha_b` being 1 (unbound `_AlphaMask` is declared **white** and passes);
            // `_MainTex`'s alpha; and `_outline` where the facing flag `v6.x` is 0.
            // The gate value is on the line on purpose: these slots are delivered only when
            // `source_program || is_kkuts || is_kkuss`, and `source_program` (`push.rs:752`) is a whitelist of
            // shader names -- printing inside the branch would leave the one case worth measuring silent.
            if let Some(mat) = mesh.mat.as_ref() {
                let dims = |p: &str| -> String {
                    match mesh.shader_extra_textures.get(p) {
                        None => "absent".to_owned(),
                        Some(b) if b.len() >= 24 && &b[1..4] == b"PNG" => {
                            let n = |o: usize| u32::from_be_bytes([b[o], b[o+1], b[o+2], b[o+3]]);
                            format!("{}x{}", n(16), n(20))
                        }
                        Some(b) => format!("{}B not-a-png", b.len()),
                    }
                };
                crate::ok_log!("ok-extract: CLOTHESCLIP part={} role={role} shader={} gate={} \
                    _alpha_a={:?} _alpha_b={:?} _outline={:?} _AlphaMask_slot={:?} alphamask_tex={} \
                    maintex={} liquid=[{} {}]",
                    mesh.name, mat.shader, source_program || is_kkuts || is_kkuss,
                    mat.float("_alpha_a"), mat.float("_alpha_b"), mat.float("_outline"),
                    mat.slot("_AlphaMask").map(str::to_string),
                    if mesh.alpha_mask_png.is_some() { "bound" } else { "absent (declared white: passes)" },
                    if mesh.texture_png.is_some() { "bound" } else { "absent" },
                    dims("_Texture2"), dims("_Texture3"));
            }
            if source_program || is_kkuts || is_kkuss {
                for name in ["_NormalMapDetail","_AnotherRamp","_EmissionMask","_ReflectionMapCap","_ReflectMapDetail","_Texture2","_Texture3","_liquidmask"].into_iter().chain(if is_kkuts || is_kkuss { crate::KKUTS_EXTRA_TEXTURE_SLOTS } else { &[] }.iter().copied()).chain(if is_kkuts || is_kkuss { ["_overtex1","_overtex2","_overtex3","_expression"].as_slice() } else { &[] }.iter().copied()) {
                    let property_name=name.trim_start_matches('_').to_ascii_lowercase();
                    let override_png=me_texture(me_tex,outfit,role,property.as_deref(),&mesh,&property_name).map(|png|png.to_vec());
                    let is_override=override_png.is_some();
                    let data=override_png.or_else(||mesh.shader_extra_textures.remove(name));
                    if let Some(data)=data {
                        if is_override {mark_material_editor_texture(&mut mesh,name);}
                        let data=if matches!(name,"_NormalMapDetail"|"_NormalMapForMatCap"|"_NormalMapa") && convert_normals {
                            let srgb=is_override || mesh.runtime_textures.get(&format!("_OKSource{}",name.trim_start_matches('_'))).is_some_and(|s|s[3]==1);
                            mark_native_runtime_normal_texture(&mut mesh,name);
                            normal_map_stored_png_from(data,srgb,!is_override,is_override,name)
                        }else if is_override {data}else{flip_png_v(&data).unwrap_or(data)};
                        // The matcap/detail normal landings of this part, hashed like `_NormalMap` at :415 and with
                        // the SLOT in the name. Without the slot the two landings of one part print the same label,
                        // so "the same payload is treated two ways" cannot be read off the log -- and until now this
                        // loop printed nothing at all, so the body's `_NormalMapForMatCap` was invisible while the
                        // hair's (logged by `accessories.rs:847`, which does append the slot) looked like the body's.
                        // That mistake is exactly what this line is here to stop.
                        if matches!(name,"_NormalMapDetail"|"_NormalMapForMatCap"|"_NormalMapa") {
                            crate::clothes_texture::note_normal_map(role,&format!("{}{name}",mesh.name),&data,false);
                        }
                        mesh.shader_extra_textures.insert(name.into(),data);
                    }
                }
                if source_program && mesh.texture_png.is_none() {mesh.texture_png=crate::unity::solid_png([1.;4],8,8);}
            } else if mesh.mat.as_ref().is_some_and(|mat| matches!(mat.shader.as_str(), "Shader Forge/main_StandardMDK_studio" | "Standard" | "Standard (Specular setup)" | "Legacy Shaders/Particles/Additive")) {
                // Like MainTex above, every MDK slot follows the native mesh's
                // (u, 1-v) rendering UV convention. Keep their rows aligned.
                // Studio props have role "part", so the accessory-only MainTex
                // normalization above did not run for them.
                if !role.contains("acc") && me_maintex(me_tex, outfit, role, property.as_deref(), &mesh).is_none() {
                    if let Some(png) = mesh.texture_png.take() {
                        mesh.texture_png = Some(flip_png_v(&png).unwrap_or(png));
                    }
                }
                for name in ["_BumpMap", "_ParallaxMap", "_MetallicGlossMap", "_EmissionMap"] {
                    if let Some(png) = mesh.shader_extra_textures.remove(name) {
                        mesh.shader_extra_textures.insert(name.into(), flip_png_v(&png).unwrap_or(png));
                    }
                }
            } else if !role.contains("acc") && mesh.mat.as_ref().is_some_and(|mat| { let family = shader_family(&mat.shader); family.contains("main_item_studio") && !family.contains("_add") }) {
                // Studio items (role "part") drawn by main_item_studio: like the MDK slots above and the accessory MainTex,
                // the main texture and colour mask follow the native mesh's (u, 1-v) UV convention (the parasol's canopy
                // sampled its wood finial and ColorMask's black half before; native: the coloured canopy). Not the light
                // effects (main_item_studio_add): their rows were already right (0001's sword light sampled the texture's
                // filled lower half, a yellow wash, once flipped here; native: the streaked upper half, a rainbow).
                if me_maintex(me_tex, outfit, role, property.as_deref(), &mesh).is_none() {
                    if let Some(png) = mesh.texture_png.take() { mesh.texture_png = Some(flip_png_v(&png).unwrap_or(png)); }
                }
                if me_texture(me_tex, outfit, role, property.as_deref(), &mesh, "colormask").is_none() {
                    if let Some(png) = mesh.color_mask_png.take() { mesh.color_mask_png = Some(flip_png_v(&png).unwrap_or(png)); }
                }
            } else if !is_glasses && (mesh.hair_shader_hint || mesh.mat.as_ref().is_some_and(|mat| is_native_hair_shader(&mat.shader))) {
                // Forge hair samples _AnotherRamp with N dot view. Preserve a
                // MaterialEditor replacement and the original texture's sampling
                // provenance independently of the global _RampG. Match the
                // session's hair_shader_hint fallback for unresolved Shader PPtrs.
                let override_png = me_texture(me_tex,outfit,role,property.as_deref(),&mesh,"anotherramp")
                    .map(|png|png.to_vec());
                let replaced = override_png.is_some();
                let data = override_png.or_else(||mesh.shader_extra_textures.remove("_AnotherRamp"));
                if let Some(data) = data {
                    if replaced { mesh.runtime_textures.remove("_AnotherRamp"); }
                    let data = if replaced { data } else { flip_png_v(&data).unwrap_or(data) };
                    mesh.shader_extra_textures.insert("_AnotherRamp".into(), data);
                }
            }
            // Baked atlases use the same (u, 1-v) UV convention as main textures.
            // Reflection atlases are constructed in sampling order, not source Texture2D order.
            for name in ["_OKLightmap", "_OKLightmapDirection"] {
                if let Some(png) = mesh.shader_extra_textures.remove(name) {
                    mesh.shader_extra_textures.insert(name.into(), flip_png_v(&png).unwrap_or(png));
                }
            }
            let material_mask = if role.starts_with("clothes") && !is_glasses {
                mesh.alpha_mask_png.as_deref().map(|mask| (mask, 1.0, 0.0))
            } else { None };
            // MaterialEditor sets its textures after ChaControl gave the bra/inner the outer layer's mask, so a Material
            // Editor AlphaMask is the one drawn (extra.png: white over the skin-tight top's OverBraMask, which cut its
            // suit's lower half away, 2026-11-12).
            let alpha_mask = if me_alpha_mask { None } else { alpha_mask };
            if source_program || is_kkuts || is_kkuss {
                // ChaControl assigns the equipped outer layer's mask to the
                // inner/bra renderer. Native shaders must receive that binding;
                // skipping CPU alpha baking must not drop the dynamic mask.
                if let Some((mask, v_scale, v_offset)) = alpha_mask {
                    apply_native_clothes_over_mask(&mut mesh, mask, v_scale, v_offset,
                        clothes_alpha_state(crate::unity::clothes_states()[0]));
                }
            } else if !is_glasses {
                if let (Some((mask, v_scale, v_offset)), Some(png)) = (alpha_mask.or(material_mask), mesh.texture_png.as_deref()) {
                    let dynamic_alpha = role == "clothes_bra"
                        || property.as_deref().is_some_and(|p| p.ends_with("clothesTopParts0"));
                    let flags = if dynamic_alpha {
                        clothes_alpha_state(crate::unity::clothes_states()[0])
                    } else {
                        [true, true]
                    };
                    mesh.texture_png = apply_clothes_over_mask(png, mask, v_scale, v_offset, flags);
                } else if mesh.mat.as_ref().is_some_and(|mat| is_native_hair_shader(&mat.shader)) {
                    if let (Some(mask), Some(png)) = (mesh.alpha_mask_png.as_deref(), mesh.texture_png.as_deref()) {
                        mesh.texture_png = apply_hair_alpha_mask(png, mask);
                    }
                }
            }
        (i, mesh, runtime_accessory)
    }
    /// The transformed meshes as parts, in order.
    fn emit(&self, done: Vec<PushDone>, parts: &mut Vec<ManifestPart>, session_parts: &mut Vec<crate::session::SessionPart>) -> Result<(), String> {
        let (role, property, slot, outfit, out_dir, me_color) = (self.role.as_str(), &self.property, self.slot, self.outfit, self.out_dir, self.me_color);
        let (guid, category_no, name) = (&self.guid, self.category_no, &self.name);
        for (i, mut mesh, runtime_accessory) in done {
        // Include the card property in the stem: two accessory slots can share
        // the same item id (slot 14/15 = the two Hachikuji headband halves), so
        // without it both write to the same OBJ and the first is overwritten.
        let stem = match property.as_deref() {
            Some(p) if !p.is_empty() => format!(
                "{}_{}_{}_{}_{}_sub{}",
                role,
                slot.unwrap_or(0),
                i,
                sanitize(&mesh.name),
                sanitize(p),
                mesh.submesh_index,
            ),
            _ => format!("{}_{}_{}_{}_sub{}", role, slot.unwrap_or(0), i, sanitize(&mesh.name), mesh.submesh_index),
        };
        if role.starts_with("clothes") { apply_clothes_default_main_texture(&mut mesh); }
        // Mods' texture post-processing, the last step for every card kind (original, OK card, portable) before the
        // texture reaches the session; nothing to do when no mod subscribed to material.post_texture.
        crate::mod_forward::post_texture(role, &mesh.name, outfit, &mut mesh.texture_png);
        let (blend, unlit) = blend_for_mesh(role, &mesh);
        let (pth, tex) = emit_part(out_dir, session_parts, &stem, role, &mesh, &blend, unlit)?;
        if let Some(part)=session_parts.last_mut(){part.source_property=property.clone();}
        if let (Some(runtime), Some(part)) = (runtime_accessory, session_parts.last_mut()) {
            part.runtime_accessory = Some(runtime);
            part.rigid_follow_bone = None;
            part.rigid_follow_c = std::ffi::CString::new("").unwrap();
            // 4 = accessory skinned by its own persistent DynamicBone rig.
            part.skel_kind = 4;
        }
        let me_shadow = me_shadow_color(me_color, outfit, role, property.as_deref(), &mesh);
        if let Some(color) = me_shadow {
            if let Some(part) = session_parts.last_mut() {
                part.shadow_color = color;
            }
        }
        // **What the hair actually hands over as its shadow colour, and where that value came from.**
        //
        // The reference machine draws hair with (0.830, 0.866, 0.941) and we draw it with (1, 1, 1), while
        // the shader's own declared default is 0.628 and the card carries **no** hair MaterialEditor colour
        // at all (c12: 412 colour records, 0 of them `ot=3`). That number is the literal `_DefaultColor` of
        // the KK_HairShadowColorControl plugin, whose only writer is a maker slider -- so either the
        // reference pushes that plugin default at load, or the two sides load hair materials with different
        // serialized values. This line tells those apart from our side alone: `from=me` is the card's
        // record, `from=material` the asset's own value, `from=default` the 0.628 fallback (2026-12-12).
        if role.contains("hair") && !role.contains("acc") {
            if let Some(part) = session_parts.last() {
                let asset = mesh.mat.as_ref().and_then(|m| m.color("_ShadowColor"));
                let from = if me_shadow.is_some() { "me" } else if asset.is_some() { "material" } else { "default" };
                crate::profile::line(format!(
                    "ok-extract: HAIRSHADOW part={} material={} from={from} delivered={:?} asset={asset:?} \
                     me={me_shadow:?} (shader's declared default is 0.628)",
                    mesh.name, mesh.mat.as_ref().map_or("-", |m| m.name.as_str()), part.shadow_color));
                // **And what we hand over as the hair's albedo, on the same line's path.** The reference
                // binds a *null* `_MainTex` on `cf_m_hair_b_01_00` at runtime while we deliver a 1024
                // texture, and the white-8x8 substitute for a null slot lives on the **accessory** path
                // (`accessories.rs` `color_accessory_meshes`), which a `hair_b` part never enters -- so a
                // missing `HAIRALBEDO` there says nothing about this one. `slot_name=-` would mean the
                // serialized material authored no `_MainTex` either; a name means the asset records one
                // and only the running game drops it (2026-12-12).
                crate::profile::line(format!(
                    "ok-extract: HAIRTEX part={} material={} slot_name={} texture_name={} png_bytes={}",
                    mesh.name, mesh.mat.as_ref().map_or("-", |m| m.name.as_str()),
                    mesh.mat.as_ref().and_then(|m| m.slot("_MainTex")).unwrap_or("-"),
                    if mesh.texture_name.is_empty() { "-" } else { mesh.texture_name.as_str() },
                    mesh.texture_png.as_ref().map_or(0, Vec::len)));
            }
        }
        if let Some(color) = me_material_color(me_color, outfit, role, property.as_deref(), &mesh, "linecolor") {
            if let Some(part) = session_parts.last_mut() {
                part.line_color = color;
            }
        }
        parts.push(ManifestPart {
            #[cfg(test)]
            source_mesh: Some(mesh.name.clone()),
            role: role.into(),
            path: pth,
            guid: guid.clone(),
            mesh: mesh.name.clone(),
            slot,
            property: property.clone(),
            category_no,
            name: name.clone(),
            texture: tex,
            blend,
            unlit,
        });
            if let (Some(sampling), Some(part)) = (self.hair_gloss_sampling, session_parts.last_mut()) {
                if part.hair_gloss.is_some() { part.runtime_textures.insert("_HairGloss".into(), sampling); }
            }
        }
        Ok(())
    }
}

/// A card hair slot (not an accessory) whose shader MaterialEditor switched into the `main_item_studio` family.
///
/// `ChaControl.ChangeSettingHairColor` (KKS `ChaControl.cs:4303`) writes the card's base / start / end hair colours
/// into the material of every `rendHair` renderer, whatever its shader, and `main_item_studio` mixes `_Color`..`_Color3`
/// through `_ColorMask`. Our colour branch in `transform` does that only for the shaders it lists, so this part had the
/// colours baked into its texture instead and kept the prefab material's own colours: card 023 / C095 (兔田佩克拉)
/// outfit 7, back hair `U_Char4`, drew the prefab's brown (0.69,0.56,0.53) beside the twin tail where the original's
/// material reads the card's 1 / 0.7 / 1 (Docs/ERROR_LOG.md 2026-12-21).
///
/// **Narrow on purpose (coordinator, 2026-12-21).** Only this one case joins the colour branch; `source_program` and
/// every other part are untouched. Census: one such part over the 101 CrowdAPNG OK cards (4184 parts), C095's.
/// No new question is asked: the shaders before and after are what `apply_me_shader` already decided.
fn me_studio_hair(role: &str, shader_before: Option<&str>, mesh: &ExtractedMesh) -> bool {
    if !role.contains("hair") || role.contains("acc") { return false; }
    let Some(after) = mesh.mat.as_ref().map(|m| m.shader.to_ascii_lowercase()) else { return false };
    after.starts_with("shader forge/main_item_studio") && shader_before.is_some_and(|b| b != after)
}

/// `OK_HAIR_PREDICATE=1` turns on the per-part hair-shader predicate log in `push_meshes`.
pub(crate) fn hair_predicate_log() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("OK_HAIR_PREDICATE").as_deref() == Ok("1"))
}

pub(crate) fn push_meshes<'a>(
    parts: &mut Vec<ManifestPart>,
    session_parts: &mut Vec<crate::session::SessionPart>,
    out_dir: Option<&'a Path>,
    game_root: &'a Path,
    role: &str,
    meshes: Vec<ExtractedMesh>,
    slot: Option<i32>,
    category_no: Option<i32>,
    guid: Option<String>,
    property: Option<String>,
    name: Option<String>,
    body_skel: Option<&crate::pose::Skeleton>,
    head_skel: Option<&crate::pose::Skeleton>,
    parent_key: Option<&str>,
    hair_color: Option<[[f32; 4]; 3]>,
    seen_meshes: &mut std::collections::HashSet<String>,
    part_skel: Option<&crate::pose::Skeleton>,
    part_local: Option<&crate::pose::Mat4>,
    me_off: Option<&std::collections::HashSet<(i32, i32, i32, String)>>,
    me_tex: Option<&'a crate::card::MeTexMap>,
    me_color: Option<&'a crate::card::MeColorMap>,
    me_shader: Option<&crate::card::MeShaderMap>,
    me_float: Option<&crate::card::MeFloatMap>,
    outfit: i32,
    alpha_mask: Option<(&[u8], f32, f32)>,
    accessory_assignment: Option<&crate::unity::AccessoryBodyBinding>,
    hair_gloss_sampling: Option<[i32; 5]>,
    batch: Option<&mut PushBatch<'a>>,
) -> Result<(), String> {let _spot=crate::profile::spot("push_meshes");
    check_preempted()?;
    // A census of every part's SHADER, per role, for the whole open -- the one place where every pushed
    // mesh passes. The UE side picks its material recipe from the shader name
    // (`OKRuntimeSharedMaterialRecipe`, 72 recipes), so "which recipes does a card actually reach" is a
    // question only the shader names answer, and answering it by enumerating the 72 would give the
    // possible set rather than the reached one. The eye diagnostics in `placement.rs` cover four parts;
    // this covers all of them, which is what a per-card scope needs (2026-12-12).
    if std::env::var("OK_SHADERS").is_ok() {
        for m in &meshes {
            let (mat_name, shader) = match m.mat.as_ref() {
                Some(mat) => (mat.name.clone(), mat.shader.clone()),
                None => (String::from("-"), String::from("-")),
            };
            crate::profile::line(format!(
                "ok-extract: SHADERCENSUS role={role} part={} material={mat_name} shader={shader}",
                m.name));
        }
    }
    let convert_normals = material_editor_converts_normals(game_root);
    let remove_rim = material_editor_removes_rim(game_root);
    let mut work = Vec::with_capacity(meshes.len());
    for (i, mut mesh) in meshes.into_iter().enumerate() {
        if is_dummy_part(&mesh.name, name.as_deref()) || is_hidden_part(&mesh.name) {
            continue;
        }
        if me_hides_mesh(me_off, outfit, role, property.as_deref(), &mesh) {
            eprintln!(
                "ok-extract: skip material-editor off role={role} name={} renderers={:?}",
                mesh.name, mesh.renderer_names
            );
            continue;
        }
        crate::rig::align_bones_to_bind_poses(&mut mesh);
        let shader_before = mesh.mat.as_ref().map(|m| m.shader.to_ascii_lowercase());
        apply_me_shader(game_root, me_shader, outfit, role, property.as_deref(), &mut mesh);
        let me_studio_hair = me_studio_hair(role, shader_before.as_deref(), &mesh);
        if let Some(overrides)=me_float { apply_me_floats(overrides,outfit,role,property.as_deref(),&mut mesh); }
        if let Some(amount)=crate::accessories::me_tess_displacement(game_root,me_shader,me_tex,outfit,role,property.as_deref(),&mesh) {
            crate::accessories::displace_along_normals(&mut mesh,amount);
            eprintln!("ok-extract: xukmi tess displacement role={role} name={} amount={amount}",mesh.name);
        }
        crate::accessories::mark_main_opaque_plus(me_shader, me_color, outfit, role, property.as_deref(), &mut mesh);
        apply_material_editor_remove_rim(remove_rim, me_float, outfit, role, property.as_deref(), &mut mesh);
        let source_program=mesh.mat.as_ref().is_some_and(|m|crate::is_kkuts_surface_shader(&m.shader)||crate::is_kkuts_hair_shader(&m.shader)||crate::is_kkuss_item_shader(&m.shader)||crate::is_kkuss_hair_shader(&m.shader)||matches!(m.shader.to_ascii_lowercase().as_str(),"xukmi/mainitemplus"|"shader forge/main_item"|"shader forge/main_alpha"|"shader forge/main_opaque"));
        let native_hair_color=mesh.mat.as_ref().is_some_and(|m|
            is_native_hair_shader(&m.shader)||crate::is_kkuts_hair_shader(&m.shader)||crate::is_kkuss_hair_shader(&m.shader)) || mesh.hair_shader_hint;
        // `OK_HAIR_PREDICATE=1`: one line per part that reaches here, so the denominator of
        // "does any card put a hair shader on a non-hair part" is in the output and not counted by
        // hand. A part with no material says so, because an absent row must not read as an absent
        // shader name. Off by default: this is an instrument, not a diagnostic anyone needs daily.
        if hair_predicate_log() {
            let (shader, native) = match mesh.mat.as_ref() {
                Some(m) => (m.shader.clone(), is_native_hair_shader(&m.shader)),
                None => ("(no material)".to_string(), false),
            };
            crate::profile::line(format!("ok-extract: hair predicate role={role} name={} cat={} slot={} property={} guid={} shader={shader} native_hair={native} hint={} decided_hair={native_hair_color}",
                mesh.name, category_no.map_or(-1, |c| c), slot.map_or(-1, |s| s),
                property.as_deref().unwrap_or("-"), guid.as_deref().unwrap_or("-"), mesh.hair_shader_hint));
        }
        // Head/face renderers are emitted from the head prefab. An accessory
        // or a second SMR with the same name (head mod + vanilla, or a
        // disabled colour variant that slipped through) must not be drawn again.
        // `cf_O_face` is only emitted by the face block below, with the composed
        // texture. A later clothes/head-mod pass used to emit the same name with
        // the bundle's raw texture and the editor drew that one.
        let bare = mesh.name.to_ascii_lowercase();
        if bare == "cf_o_face" {
            continue;
        }
        if is_head_detail(&mesh.name) && seen_meshes.contains(&bare) {
            continue;
        }
        // Key duplicates by mesh name AND the card property. Two accessory
        // slots can share the same mesh (e.g. the two Hachikuji headbands at
        // slots 14/15 are the left/right halves) and both must be emitted;
        // without the property the second slot is dropped and the accessory
        // renders as half.
        let material_key = mesh.mat.as_ref().map(|m| crate::card::me_mat_key(&m.name)).unwrap_or_default();
        // A garment prefab draws every renderer its state nodes show, and two of them can carry meshes of the same
        // name and material (GF Ricca Bunnysuit: top_a under n_top_a, the crotch under n_bot_a, both "bunny_top_a"):
        // a garment slot keys by the mesh asset too, so only the same mesh twice is a duplicate.
        let mesh_asset = if role.starts_with("clothes") { format!("|mesh{}", mesh.path_id) } else { String::new() };
        let mesh_key = match property.as_deref() {
            Some(p) if !p.is_empty() => format!("{}|{p}|sub{}|{material_key}{mesh_asset}", mesh.name.to_ascii_lowercase(), mesh.submesh_index),
            _ => format!("{}|sub{}|{material_key}{mesh_asset}", mesh.name.to_ascii_lowercase(), mesh.submesh_index),
        };
        if std::env::var("OK_DEDUPDIAG").is_ok() { eprintln!("ok-extract: DEDUP key={mesh_key} renderers={:?} verts={}", mesh.renderer_names, mesh.positions.len()); }
        if !seen_meshes.insert(mesh_key) {
            continue;
        }
        work.push((i, mesh, source_program, native_hair_color, me_studio_hair));
    }
    // The call's inputs, the skeletons borrowed (immediate) or owned (kept by the batch).
    macro_rules! push_ctx {($body:expr, $head:expr) => {PushCtx { out_dir, game_root, role: role.to_string(), slot, category_no,
        guid: guid.clone(), property: property.clone(), name: name.clone(), body_skel: $body, head_skel: $head,
        parent_key: parent_key.map(str::to_string), hair_color, part_skel: part_skel.cloned(), part_local: part_local.copied(),
        me_tex, me_color, outfit, alpha_mask: alpha_mask.map(|(mask, scale, offset)| (mask.to_vec(), scale, offset)),
        accessory_assignment: accessory_assignment.cloned(), convert_normals,
        acc_place: ACC_PLACE.with(|c| c.borrow().clone()), clothes_active: crate::unity::active_clothes_states(),
        clothes_requested: crate::unity::explicit_requested_clothes_states(), overrides: crate::profile::snapshot(), hair_gloss_sampling,
        colliders: OPEN_COLLIDERS.with(|c| c.borrow().clone()) }}}
    if first_load_option("A2") {
        if let Some(batch) = batch {
            use std::borrow::Cow;
            batch.groups.push((push_ctx!(body_skel.map(|s| Cow::Owned(s.clone())), head_skel.map(|s| Cow::Owned(s.clone()))), work));
            return Ok(());
        }
    }
    let ctx = push_ctx!(body_skel.map(std::borrow::Cow::Borrowed), head_skel.map(std::borrow::Cow::Borrowed));
    let done: Vec<PushDone> = work.into_iter().map(|item| ctx.transform(item)).collect();
    ctx.emit(done, parts, session_parts)
}

pub(crate) fn lookup_entry(
    vanilla: &ChaListCatalog,
    zip_lists: &mut std::collections::HashMap<String, std::sync::Arc<ChaListCatalog>>,
    zip_path: Option<&Path>,
    guid: &str,
    category_no: i32,
    slot: i32,
    local_slot: i32,
) -> Option<ListEntry> {
    if let Some(zp) = zip_path {
        let cat = zip_lists
            .entry(guid.to_string())
            // (once per view and archive, crate::pack_memo: callers often pass a fresh map, and every open of a conversion's 45 parsed the
            // card's zipmod lists again; the view's first open read them)
            .or_insert_with(|| crate::list::zipmod_catalog(zp));
        let hit = cat.get_slot(category_no, slot, local_slot).cloned();
        if std::env::var("OK_DIAG").is_ok() {
            // What the catalogue we just asked actually holds for that category, so "no hit" can be read against
            // it: an empty list means the archive's lists were not read at all, a list without this id means the
            // id is not in this version of the mod, and a list WITH it means the lookup, not the file, is wrong.
            let mut have: Vec<i32> = cat.entries().filter(|e| e.category_no == category_no).map(|e| e.id).collect();
            have.sort_unstable();
            eprintln!(
                "ok-extract: lookup guid={guid} cat={category_no} slot={slot} local={local_slot} zip_hit={:?} \
                 cat_has={:?}{} zip={}",
                hit.as_ref().map(|e| (&e.name, &e.main_data, &e.main_ab)),
                have.iter().take(16).collect::<Vec<_>>(),
                if have.len() > 16 { format!(" (+{} more)", have.len() - 16) } else { String::new() },
                zp.display()
            );
        }
        if let Some(e) = hit {
            return Some(e);
        }
        // A KKEx resolve pins this slot to a mod. Do NOT silently fall back to
        // the vanilla catalog: that loads a same-named vanilla mesh instead of
        // the mod prefab and hides the mistake. Report and skip.
        eprintln!(
            "ok-extract: ERROR KKEx entry missing guid={guid} cat={category_no} slot={slot} local={local_slot} zip={}",
            zp.display()
        );
        return None;
    }
    let hit = vanilla.get_slot(category_no, slot, local_slot).cloned();
    // `get_slot` answers across categories when no row of this category has the id (list.rs: "then the lowest
    // category"). Such an answer is a **number collision, never the item**, and it is refused here rather than by
    // each caller: the two accessory callers did filter it, the prefetch pass did not, and a KK card's missing
    // head-side accessory `cat 123 id 216` came out as the china dress `top id 216` -- eight meshes with blank
    // textures, on 9 of 12 KK cards (`outfit_gaps::report_cross_category` quotes the whole case).
    if let Some(e) = hit.as_ref().filter(|e| e.category_no != category_no) {
        crate::outfit_gaps::report_cross_category(category_no, slot, guid, e.category_no, &e.name);
        return None;
    }
    // A GUID named and not installed: what the original does with the id it stored depends on the list row it
    // lands on (`list::id_is_a_vanilla_coincidence`, which quotes the rule). A plain vanilla item of that id is
    // **not** what the card asked for: the original takes the part off (99999999) and the slot falls back to its
    // default. Only a row that is not a plain vanilla bundle is really worn, and that one is said, not silent.
    // (Only an answer of the asked category: one from another category is dropped by the callers, never worn.)
    if let Some(e) = hit.as_ref().filter(|e| !guid.trim().is_empty() && e.category_no == category_no) {
        if crate::list::id_is_a_vanilla_coincidence(e, category_no) {
            crate::outfit_gaps::report_missing_mod_part(category_no, e.id, guid, &e.name);
            return None;
        }
        crate::outfit_gaps::report_vanilla_stand_in(e.category_no, e.id, guid, &e.name);
    }
    hit
}

pub(crate) fn outfit_prefix(outfit: i32) -> String {
    format!("outfit{outfit}.")
}

/// Of the colours Material Editor may set on one of the game's own garment and item programs, those the program reads from the
/// material itself: not the ones painted into its picture, nor the shade and line colours, which are fields of the part. One
/// left from another program (`BaseColor` on `Koikano/main_clothes_alpha`) is no property of it, and `SetColor` skips it.
fn own_colour_of_native_program(shader: &str, prop: &str, has: impl Fn(&str) -> bool) -> bool {
    let (shader, prop) = (shader.to_ascii_lowercase(), prop.trim_start_matches('_').to_ascii_lowercase());
    if prop.starts_with("color") || matches!(prop.as_str(), "shadowcolor" | "linecolor" | "glosscolor") { return false; }
    let games = shader.starts_with("koikano/") || shader.starts_with("shader forge/");
    !games || matches!(prop.as_str(), "specularcolor" | "liquidtiling") || has(&prop)
}

#[cfg(test)]
mod native_colour_tests {
    #[test]
    fn a_garments_shine_is_the_cards_and_its_painted_colours_stay_in_the_picture() {
        let own = |shader: &str, prop: &str| super::own_colour_of_native_program(shader, prop, |key| key == "clock");
        let game = "Koikano/main_clothes_opaque";
        for yes in ["SpecularColor", "_specularcolor", "LiquidTiling", "Clock"] { assert!(own(game, yes), "{yes}"); }
        for not in ["Color", "_Color2", "color1_2", "ShadowColor", "linecolor", "BaseColor"] { assert!(!own(game, not), "{not}"); }
        assert!(own("Goo", "Albedo"), "a mod's program: its properties are not known here, and nothing else draws them");
    }
}
