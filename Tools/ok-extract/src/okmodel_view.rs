//! OK model viewer/editor backend: open one `.okmodel` of an OK base library,
//! list what it holds and read it back exactly as character generation does
//! (replay through the library, texture references restored).
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::oklib::{self, Id};
use crate::unity::{ExtractedMesh, ParsedBundle};

/// A scene's Material Editor edits of one Studio item that change how its meshes are built (the colour, value and
/// texture edits are material parameters, applied by the renderer).
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct ItemMaterialEdits {
    /// MaterialShaderList: material (as Material Editor names it), shader, render queue (-1: unchanged).
    #[serde(default)]
    pub shaders: Vec<(String, String, i32)>,
    /// RendererPropertyList: renderer (GameObject) name, property (Enabled, ShadowCastingMode, ReceiveShadows), value.
    #[serde(default)]
    pub renderers: Vec<(String, String, f32)>,
    /// The item's Studio light cancel (OIItemInfo.lightCancel): ItemComponent writes it to the materials with _LightCancel.
    #[serde(default)]
    pub light_cancel: Option<f32>,
    /// Optional KKPE static bone local TRS overrides (`name`, `pos`, `rot` Euler degrees, `scale`).
    #[serde(default)]
    pub bone_trs: Vec<ItemBoneTrs>,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct ItemBoneTrs {
    pub name: String,
    #[serde(default)]
    pub pos: Option<[f32; 3]>,
    #[serde(default)]
    pub rot: Option<[f32; 3]>,
    #[serde(default)]
    pub scale: Option<[f32; 3]>,
}

impl ItemMaterialEdits {
    /// The shaders this renderer builds a material for; Material Editor keeps the old shader when the new one is not
    /// loaded, and so do we for the others.
    fn shader_supported(shader: &str) -> bool {
        let family = crate::shader_family(shader);
        family.contains("main_item_studio") || [
            "shader forge/main_item", "shader forge/main_opaque", "shader forge/main_alpha",
            "shader forge/main_standardmdk_studio", "standard", "shader forge/main_item_emission",
            "shader forge/main_item_ditherd", "shader forge/toon_glasses_lod0",
            "kkussitem", "kkuss", "kkussalpha", "kkusshair", "kkuts", "kkuts_tess", "kkutsitem", "kkutsitem_tess", "kkutsalpha", "kkutsalpha_tess",
            "kkutshair", "kkutshair_tess", "kkutseye", "kkutseyew", "ibl_shader", "ibl_shader_alpha", "goo", "bettermatcap", "da/chara/oil painting",
            "koikano/main_clothes_item_glasses", "koikano/main_clothes_opaque", "koikano/main_clothes_item",
            "koikano/main_clothes_alpha", "koikano/low_clothes_alpha",
            // Drawn by AKKPreviewActor's own graphs (OKXRayMaterial, OKGlitchMaterial).
            "harvexarc-xray", "harvexarc/xray", "unlit/glitch3dprojection",
        ].contains(&family.as_str())
    }

    fn apply_shaders(&self, meshes: &mut [ExtractedMesh]) {
        for mat in meshes.iter_mut().filter_map(|m| m.mat.as_mut()) {
            let key = crate::card::me_mat_key(mat.name.trim_end_matches(" (Instance)"));
            for (material, shader, queue) in self.shaders.iter().filter(|(material, _, _)| crate::card::me_mat_key(material) == key) {
                if Self::shader_supported(shader) {
                    // Studio's ItemComponent keeps writing the item's colours (_Color.._Color3, _ShadowColor) to its
                    // renderers whatever their shader: the part stays an item-colour part (SessionPart::item_draw).
                    let family = crate::shader_family(&mat.shader);
                    if family.contains("main_item_studio") && !family.contains("_add") { mat.floats.insert("_OKStudioItemColors".into(), 1.0); }
                    mat.shader = shader.clone();
                    mat.shader_has_rim = None;
                } else {
                    eprintln!("ok-extract: Material Editor shader {shader} of {material} not supported, kept {}", mat.shader);
                }
                if *queue >= 0 { mat.render_queue = *queue; }
            }
            if let Some(value) = self.light_cancel {
                if let Some(k) = mat.floats.keys().find(|k| k.eq_ignore_ascii_case("_LightCancel")).cloned() { mat.floats.insert(k, value); }
            }
        }
    }

    /// Renderer properties by the renderer's GameObject name: off, its shadow casting mode (0 off .. 3 shadows only), and
    /// whether it receives shadows.
    fn apply_renderer(&self, m: &mut ExtractedMesh, node_name: &str) {
        let Some(mat) = m.mat.as_mut() else { return };
        for (_, property, value) in self.renderers.iter().filter(|(renderer, _, _)| renderer == node_name) {
            // The renderer reads the renderer settings as a group, keyed by the shadow mode (Unity's default: on).
            mat.floats.entry("_OKRendererShadowMode".into()).or_insert(1.0);
            match property.as_str() {
                "Enabled" => { mat.floats.insert("_OKRendererEnabled".into(), if *value != 0.0 { 1.0 } else { 0.0 }); }
                "ShadowCastingMode" => { mat.floats.insert("_OKRendererShadowMode".into(), value.clamp(0.0, 3.0)); }
                "ReceiveShadows" => { mat.floats.insert("_OKRendererReceiveShadows".into(), if *value != 0.0 { 1.0 } else { 0.0 }); }
                _ => {}
            }
        }
    }
}

/// A lightmapped renderer instance (`lightmaps` entry of its hierarchy node): its lightmap UVs (Unity uv2, else uv,
/// times the renderer's scale-offset) go to `uv4` (free for Standard-family parts) and its material names the
/// lightmap (`_OKLightmapIndex`).
/// What a Standard part's own material brings besides `_MainTex`.
pub(crate) const STANDARD_NODE_SLOTS: &[&str] = &["_BumpMap", "_MetallicGlossMap", "_EmissionMap"];

/// Koikano/main_clothes_item mixes its _Color.._Color4 by the ColorMask's channels over _MainTex. A card's clothes and
/// accessories bake that mix (their colours come from the card); a library prefab keeps it live like a Studio item
/// (SessionPart::item_draw, all four colours), so what the scene writes to _Color reaches it, as HandCtrl.SetHandColor
/// gives the caressing hand his skin. Without either it was the shader's white default: H caress's hands and fingers
/// white, the tongue pale blue under its _ShadowColor.
fn mark_clothes_item_colors(m: &mut ExtractedMesh) {
    if m.color_mask_png.is_none() { return; }
    let Some(mat) = m.mat.as_mut() else { return };
    if mat.shader.eq_ignore_ascii_case("Koikano/main_clothes_item") && !mat.floats.contains_key("_OKStudioItemColors") { mat.floats.insert("_OKItemColors".into(), 1.0); }
}
fn bake_lightmap(m: &mut ExtractedMesh, lightmaps: &crate::unity::PrefabLightmaps, node: i32) {
    let Some(&(_, index, st)) = lightmaps.renderers.iter().find(|(n, _, _)| *n == node) else { return; };
    if !m.uv4.is_empty() || lightmaps.textures.get(index as usize).is_none_or(|t| t.is_empty()) { return; }
    let source = if m.uv2.len() == m.positions.len() { &m.uv2 } else { &m.uvs };
    if source.len() != m.positions.len() { return; }
    m.uv4 = source.iter().map(|uv| [uv[0] * st[0] + st[2], uv[1] * st[1] + st[3]]).collect();
    if let Some(mat) = m.mat.as_mut() { mat.floats.insert("_OKLightmapIndex".into(), index as f32); }
}

/// The settled Animator material values of the renderer at `node` (`ParsedBundle::prefab_animated_materials`) written
/// into the part's material: a colour component (4..7 = r..a) or a float, matched by the property name hash.
fn apply_animated_materials(m: &mut ExtractedMesh, animated: &crate::unity::PrefabAnimatedMaterials, node: i32) {
    let Some(mat) = m.mat.as_mut() else { return };
    let hash = |name: &str| crate::anim::unity_string_to_hash(name) as u32 & 0x0FFF_FFFF;
    for &(_, prop, component, value) in animated.values.iter().filter(|v| v.0 == node) {
        if (4..=7).contains(&component) {
            if let Some((_, c)) = mat.colors.iter_mut().find(|(k, _)| hash(k) == prop) { c[(component - 4) as usize] = value; }
        } else if let Some((_, f)) = mat.floats.iter_mut().find(|(k, _)| hash(k) == prop) { *f = value; }
    }
}

/// Unity Standard's indirect specular source for each Standard-family part (meshes placed in prefab space, Unity
/// metres): Unity picks the probes whose box intersects the renderer's bounds (not its centre: a wall lying on the
/// box's face, centre a few cm outside, still takes the room's probe), the highest importance first, then the one
/// overlapping the bounds most, then the smallest box; with none, the scene's skybox reflection (probe node -1).
/// The material names it (`_OKReflectionIndex`, with
/// `_OKReflectionMips` and `_OKReflectionIntensity`); each probe's atlas rides on the first part using it
/// (`_OKReflection`, as lightmaps do).
fn assign_reflection_probes(meshes: &mut [ExtractedMesh], probes: &crate::unity::PrefabReflectionProbes, worlds: &[crate::pose::Mat4]) {
    if probes.probes.is_empty() { return; }
    // Each probe's world box (Unity: the transform's position plus m_BoxOffset, axis-aligned m_BoxSize).
    let boxes: Vec<Option<([f32; 3], [f32; 3])>> = probes.probes.iter().map(|p| {
        let w = worlds.get(usize::try_from(p.node).ok()?)?;
        let c = crate::pose::mat_pos(w);
        let center = [c[0] + p.box_offset[0], c[1] + p.box_offset[1], c[2] + p.box_offset[2]];
        Some((center, p.box_size.map(|s| s * 0.5)))
    }).collect();
    let sky = probes.probes.iter().position(|p| p.node < 0);
    let mut carried = vec![false; probes.probes.len()];
    for m in meshes.iter_mut() {
        if !m.mat.as_ref().is_some_and(|mat| mat.shader.starts_with("Standard")) || m.positions.is_empty() { continue; }
        let (lo, hi) = m.positions.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p|
            ([lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])], [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])]));
        // Overlap of the renderer bounds with a probe box (per-axis extents multiplied; a flat part has no extent on
        // one axis, so each axis counts at least 1 mm); None when they do not touch.
        let overlap = |(center, half): &([f32; 3], [f32; 3])| -> Option<f32> {
            let mut measure = 1f32;
            for k in 0..3 {
                let d = hi[k].min(center[k] + half[k]) - lo[k].max(center[k] - half[k]);
                if d < 0. { return None; }
                measure *= d.max(1e-3);
            }
            Some(measure)
        };
        let chosen = boxes.iter().enumerate().filter_map(|(i, b)| b.as_ref().and_then(|b| overlap(b)).map(|o| (i, o)))
            .max_by(|(a, oa), (b, ob)| {
                let vol = |i: usize| boxes[i].map(|(_, h)| h[0] * h[1] * h[2]).unwrap_or(f32::MAX);
                probes.probes[*a].importance.cmp(&probes.probes[*b].importance).then(oa.total_cmp(ob)).then(vol(*b).total_cmp(&vol(*a)))
            }).map(|(i, _)| i).or(sky);
        let Some(index) = chosen else { continue };
        let probe = &probes.probes[index];
        let Some(mat) = m.mat.as_mut() else { continue };
        mat.floats.insert("_OKReflectionIndex".into(), index as f32);
        mat.floats.insert("_OKReflectionDefault".into(), if probe.node<0 {1.} else {0.});
        mat.floats.insert("_OKReflectionNode".into(),probe.node as f32);
        mat.floats.insert("_OKReflectionMips".into(), probe.mips as f32);
        mat.floats.insert("_OKReflectionIntensity".into(), probe.intensity);
        if probe.realtime {
            // A realtime probe: the viewer renders the scene from its node (prefab space, Unity metres) at this size.
            mat.floats.insert("_OKReflectionRealtime".into(), probe.size as f32);
            if let Some(w) = usize::try_from(probe.node).ok().and_then(|n| worlds.get(n)) {
                let c = crate::pose::mat_pos(w);
                for (k, axis) in ["X", "Y", "Z"].iter().enumerate() { mat.floats.insert(format!("_OKReflectionPos{axis}"), c[k]); }
            }
            continue;
        }
        if !carried[index] {
            m.shader_extra_textures.insert("_OKReflection".into(), probe.atlas.clone());
            carried[index] = true;
        }
    }
}

/// A renderer instance whose material samples a render-to-texture camera's RenderTexture (`PrefabRenderTextures::users`):
/// its material names the camera (`_OKRenderTexture`, index into the prefab's cameras) and carries it in prefab space
/// (Unity axes, metres): `_OKRTCamPos` (position, vertical fov), `_OKRTCamFwd` (+Z, near), `_OKRTCamUp` (+Y, far),
/// `_OKRTCamSize` (RenderTexture width, height, orthographic 0/1, orthographic size), `_OKRTCamClear` (background
/// colour, clear flags). A camera Unity never runs (disabled or inactive) is left out.
/// A map's SunLightInfo with its times numbered as Sunshine numbers them (0 morning, 1 day, 2 evening, 3 night). A
/// Koikatsu-era map (the school: `mo_koi_*`) has exactly types 0, 1, 2 meaning day, evening, night (`mo_koi_sky_hiru`,
/// `_yu`, `_yo`; `*_glass_e`, `*_glass_n`): read as Sunshine's they put the evening sun at noon and the night at dusk
/// (U138). They move up one, and morning is the day's.
fn scene_times(mut sun: crate::unity::PrefabSunLight) -> crate::unity::PrefabSunLight {
    let mut kinds: Vec<i32> = sun.infos.iter().map(|i| i.kind).collect();
    kinds.sort_unstable();
    if kinds == [0, 1, 2] {
        for i in &mut sun.infos { i.kind += 1; }
        if let Some(day) = sun.infos.iter().find(|i| i.kind == 1).cloned() { sun.infos.insert(0, crate::unity::PrefabSunInfo { kind: 0, ..day }); }
    }
    sun
}

/// The times of day (a bit per SunLightInfo.Info.Type) whose `visibleList` holds this node or one above it; 0: shown
/// whatever the time.
fn sun_mask(sun: &crate::unity::PrefabSunLight, h: &crate::pose::PrefabHierarchy, node: i32) -> u32 {
    let mut mask = 0;
    for info in &sun.infos {
        let mut i = node;
        while i >= 0 {
            if info.visible.contains(&i) { mask |= 1 << info.kind.clamp(0, 7); break; }
            i = h.nodes.get(i as usize).map_or(-1, |n| n.parent);
        }
    }
    mask
}

/// A part shown only at some times of day (SunLightInfo.Set hides every list, then shows the current time's):
/// `_OKSunVisible` = sun_mask.
fn mark_sun_visible(m: &mut ExtractedMesh, sun: &crate::unity::PrefabSunLight, h: &crate::pose::PrefabHierarchy, node: i32) {
    let mask = sun_mask(sun, h, node);
    if mask != 0 { if let Some(mat) = m.mat.as_mut() { mat.floats.insert("_OKSunVisible".into(), mask as f32); } }
}

fn mark_render_texture(m: &mut ExtractedMesh, rt: &crate::unity::PrefabRenderTextures, node: i32, h: &crate::pose::PrefabHierarchy, worlds: &[crate::pose::Mat4]) {
    let Some(mat) = m.mat.as_mut() else { return; };
    // A screen item: the RenderTexture is drawn by a camera of another item (the scene pairs them by key).
    if let Some((_, _, _, key, w, h)) = rt.shared.iter().find(|(n, name, ..)| *n == node && *name == mat.name) {
        mat.colors.insert("_OKRTShared".into(), [*key as f32, *w as f32, *h as f32, 0.]);
        return;
    }
    let Some(&(_, _, _, c)) = rt.users.iter().find(|(n, name, _, _)| *n == node && *name == mat.name) else { return; };
    let Some(cam) = rt.cameras.get(c as usize).filter(|c| c.enabled && c.active) else { return; };
    let Some(w) = worlds.get(cam.node as usize) else { return; };
    let Some((_, rot, _)) = h.node_world(cam.node as usize) else { return; };
    let pos = crate::pose::mat_pos(w);
    // The view turns with the camera's rotation only (Unity ignores a camera's scale; the live stage's is zero).
    let mut d = [[0., 0., 1.], [0., 1., 0.]];
    crate::pose::apply_mat(&mut d, &crate::pose::trs([0.; 3], rot, [1.; 3]));
    let [fwd, up] = d;
    mat.floats.insert("_OKRenderTexture".into(), c as f32);
    mat.colors.insert("_OKRTCamPos".into(), [pos[0], pos[1], pos[2], cam.fov]);
    mat.colors.insert("_OKRTCamFwd".into(), [fwd[0], fwd[1], fwd[2], cam.near]);
    mat.colors.insert("_OKRTCamUp".into(), [up[0], up[1], up[2], cam.far]);
    mat.colors.insert("_OKRTCamSize".into(), [cam.width as f32, cam.height as f32, if cam.orthographic { 1. } else { 0. }, cam.ortho_size]);
    mat.colors.insert("_OKRTCamClear".into(), [cam.background[0], cam.background[1], cam.background[2], cam.clear_flags as f32]);
}

/// Run with the library active in replay mode; a library that was not
/// active before is deactivated again (the host may open game-mode cards).
pub fn with_library<R>(lib: &Path, f: impl FnOnce() -> Result<R, String>) -> Result<R, String> {
    // The library stays active afterwards, as for OK cards: activating loads its whole source index (~800 MB, about a
    // minute), and the model editor makes many calls (info, preview session, every texture). Deactivating after each
    // one reloaded the index every time and kept the editor busy for tens of minutes.
    let t = std::time::Instant::now();
    let _library = oklib::hold_library(lib)?;
    if std::env::var_os("OK_PROFILE").is_some() { crate::profile::line(format!("ok-extract: PROFILE okmodel ensure_library {:.1}ms", t.elapsed().as_secs_f64() * 1000.0)); }
    f()
}

pub struct ModelView {
    pub lib: PathBuf,
    pub id: Id,
    parsed: Arc<ParsedBundle>,
    /// The model file's recorded (query, args) keys, read when first asked for (listings and prefab names): opening a
    /// view for a session does not need them, and reading the whole model file was most of an item's open (~100 ms of a
    /// ~160 ms cube; a Studio scene opens the same item a thousand times).
    records: std::sync::OnceLock<Vec<(String, Vec<u8>)>>,
}

/// `<lib>/models/xx/<id>.okmodel` (or the id hex) -> (library, id).
pub fn locate(path: &Path) -> Result<(PathBuf, Id), String> {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let id = oklib::id_from_hex_pub(stem).ok_or("not an .okmodel file name")?;
    let lib = path.parent().and_then(Path::parent).and_then(Path::parent).ok_or("model is not inside an OK base library")?;
    if !lib.join("oklib.json").is_file() { return Err(format!("{} is not an OK base library", lib.display())); }
    Ok((lib.to_owned(), id))
}

fn decode<T: serde::de::DeserializeOwned>(raw: &[u8]) -> Option<T> {
    crate::unity::with_texture_plans(|| bincode::deserialize(raw).ok())
}

impl ModelView {
    pub fn open(lib: &Path, id: Id) -> Result<ModelView, String> {
        let _library = oklib::hold_library(lib)?;
        if !oklib::model_file(lib, &id).is_file() { return Err(format!("{} not found", oklib::model_file(lib, &id).display())); }
        let parsed = crate::unity::parse_bundle_cached(oklib::token(&id));
        Ok(ModelView { lib: lib.to_owned(), id, parsed, records: std::sync::OnceLock::new() })
    }

    fn records(&self) -> &[(String, Vec<u8>)] {
        self.records.get_or_init(|| oklib::model_records(&self.lib, &self.id).unwrap_or_default())
    }

    fn args_of<T: serde::de::DeserializeOwned>(&self, query: &str) -> Vec<T> {
        self.records().iter().filter(|(q, _)| q == query).filter_map(|(_, a)| bincode::deserialize(a).ok()).collect()
    }

    /// Prefab names with recorded meshes (exact spellings the lists use).
    /// The first prefab with shown meshes (what a scene item shows by default), without listing the whole model.
    pub fn first_shown_prefab(&self) -> Option<String> {
        let names: BTreeSet<String> = self.args_of::<(String, bool)>("meshes_for_maindata").into_iter().map(|(n, _)| n).collect();
        names.into_iter().find(|n| !self.prefab_meshes(n, false).is_empty())
    }

    pub fn prefabs(&self) -> Vec<String> {
        let mut names: BTreeSet<String> = self.args_of::<(String, bool)>("meshes_for_maindata").into_iter().map(|(n, _)| n).collect();
        names.retain(|n| !self.prefab_meshes(n, false).is_empty() || !self.prefab_meshes(n, true).is_empty());
        names.into_iter().collect()
    }

    /// Recorded prefabs using a source shader, without retaining an entire
    /// bundle's geometry as `contents` does. Suitable for selective refreshes.
    pub fn prefabs_with_shader(&self, shader: &str) -> Vec<String> {
        let names: BTreeSet<String> = self.args_of::<(String, bool)>("meshes_for_maindata").into_iter().map(|(n, _)| n).collect();
        names.into_iter().filter(|name| self.prefab_meshes(name, true).iter()
            .any(|mesh| mesh.mat.as_ref().is_some_and(|mat| mat.shader == shader))).collect()
    }

    pub fn prefab_meshes(&self, prefab: &str, include_disabled: bool) -> Vec<ExtractedMesh> {
        if include_disabled { self.parsed.meshes_for_maindata_including_disabled(prefab).0 } else { self.parsed.meshes_for_maindata(prefab).0 }
    }

    pub fn texture_png(&self, name: &str) -> Option<Vec<u8>> { self.parsed.texture_png_named(name) }
    pub fn material(&self, name: &str) -> Option<crate::unity::MeshMaterial> { self.parsed.material_named(name) }

    /// Everything the model holds, for an editor's content tree.
    pub fn contents(&self) -> serde_json::Value {
        let mut queries: BTreeMap<&str, usize> = BTreeMap::new();
        for (q, _) in self.records() { *queries.entry(q.as_str()).or_default() += 1; }
        let tex = self.parsed.texture_directory();
        let textures: Vec<serde_json::Value> = tex.catalog.iter().map(|(n, px)| serde_json::json!({"name": n, "pixels": px})).collect();
        // Each prefab's meshes once (shown and all renderers): the listing used to rebuild them per material.
        let names: BTreeSet<String> = self.args_of::<(String, bool)>("meshes_for_maindata").into_iter().map(|(n, _)| n).collect();
        let mut by_prefab: Vec<(String, Vec<crate::ExtractedMesh>, Vec<crate::ExtractedMesh>)> = Vec::new();
        for name in names {
            let shown = self.prefab_meshes(&name, false);
            let all = self.prefab_meshes(&name, true);
            if !shown.is_empty() || !all.is_empty() { by_prefab.push((name, shown, all)); }
        }
        let mut material_names: BTreeSet<String> = self.args_of::<String>("material_named").into_iter().collect();
        let mut prefab_materials: BTreeMap<String, crate::unity::MeshMaterial> = BTreeMap::new();
        for (_, _, all) in &by_prefab { for m in all { if let Some(mat) = &m.mat { material_names.insert(mat.name.clone()); prefab_materials.entry(mat.name.clone()).or_insert_with(|| mat.clone()); } } }
        let materials: Vec<serde_json::Value> = material_names.iter().map(|n| {
            let m = self.material(n).or_else(|| prefab_materials.get(n).cloned());
            match m {
                Some(m) => serde_json::json!({"name": n, "shader": m.shader, "render_queue": m.render_queue, "keywords": m.keywords,
                    "colors": m.colors, "floats": m.floats, "textures": m.tex_slots.iter().map(|(k, v)| serde_json::json!([k, v])).collect::<Vec<_>>()}),
                None => serde_json::json!({"name": n}),
            }
        }).collect();
        let mut prefabs = Vec::new();
        for (name, shown, all) in &by_prefab {
            let name = name.clone();
            let meshes: Vec<serde_json::Value> = all.iter().map(|m| serde_json::json!({
                "name": m.name, "path_id": m.path_id, "vertices": m.positions.len(), "triangles": m.indices.len() / 3,
                "skinned": !m.bind_poses.is_empty(), "enabled": shown.iter().any(|s| s.path_id == m.path_id && s.name == m.name),
                "material": m.mat.as_ref().map(|x| x.name.clone()), "shader": m.mat.as_ref().map(|x| x.shader.clone()),
                "texture": m.texture_name,
            })).collect();
            let (role, categories) = self.prefab_role(&name);
            prefabs.push(serde_json::json!({"name": name, "role": role, "categories": categories, "meshes": meshes}));
        }
        let skeletons: Vec<String> = self.args_of::<String>("skeleton_for_prefab_name");
        serde_json::json!({
            "id": oklib::id_hex(&self.id),
            "sources": crate::gamefs::labels_for_model(&self.id),
            "prefabs": prefabs,
            "textures": textures,
            "materials": materials,
            "rigs": skeletons,
            "queries": queries,
            "edits": crate::okmodel_edit::path(&self.lib, &self.id).is_file(),
        })
    }
}

impl ModelView {
    /// The list categories that use this prefab of the model's sources, and the part role the game gives it
    /// (the library replays the game's list files: vanilla list, each source zipmod's list). A prefab no list
    /// names keeps the categories of its bundle; nothing listed falls back to the name rule.
    pub fn prefab_role(&self, prefab: &str) -> (String, Vec<i32>) {
        let (role, cats, _) = self.prefab_list_entry(prefab);
        (role, cats)
    }

    /// `prefab_role` plus the list entry naming the prefab (for the textures the game takes from the list).
    fn prefab_list_entry(&self, prefab: &str) -> (String, Vec<i32>, Option<crate::list::ListEntry>) {
        // The answer depends only on the library's lists and the model's labels: once per process (a Studio scene opens
        // the same item hundreds of times, and each scan of the whole list was ~17 ms).
        type Memo = std::sync::Mutex<std::collections::HashMap<(PathBuf, Id, String), (String, Vec<i32>, Option<crate::list::ListEntry>)>>;
        static MEMO: std::sync::OnceLock<Memo> = std::sync::OnceLock::new();
        let key = (self.lib.clone(), self.id, prefab.to_owned());
        if let Some(hit) = MEMO.get_or_init(Default::default).lock().unwrap().get(&key) { return hit.clone(); }
        let found = self.prefab_list_entry_uncached(prefab);
        MEMO.get_or_init(Default::default).lock().unwrap().insert(key, found.clone());
        found
    }

    fn prefab_list_entry_uncached(&self, prefab: &str) -> (String, Vec<i32>, Option<crate::list::ListEntry>) {
        let mut exact = BTreeSet::new();
        let mut bundle = BTreeSet::new();
        let mut entry: Option<crate::list::ListEntry> = None;
        for label in crate::gamefs::labels_for_model(&self.id) {
            let (zip, file) = match label.split_once('|') { Some((z, f)) => (Some(z.to_owned()), f.to_owned()), None => (None, label.clone()) };
            let file_name = file.rsplit('/').next().unwrap_or(&file).to_ascii_lowercase();
            let mut scan = |catalog: &crate::list::ChaListCatalog| {
                for e in catalog.by_id.values() {
                    let ab = e.main_ab.replace('\\', "/").to_ascii_lowercase();
                    if ab.rsplit('/').next() != Some(file_name.as_str()) || !crate::unity::is_mesh_category(e.category_no) { continue; }
                    bundle.insert(e.category_no);
                    if e.main_data.eq_ignore_ascii_case(prefab) || e.info("MainData").eq_ignore_ascii_case(prefab) {
                        exact.insert(e.category_no);
                        // Deterministic among several entries using the prefab: lowest (category, id).
                        if entry.as_ref().is_none_or(|x| (e.category_no, e.id) < (x.category_no, x.id)) { entry = Some(e.clone()); }
                    }
                }
            };
            if let Some(zip) = &zip { scan(&crate::list::catalog_from_zipmod(&self.lib.join(zip))); }
            scan(&crate::list::load_characustom_dir_shared(&self.lib.join("abdata/list/characustom")));
        }
        let cats: Vec<i32> = if exact.is_empty() { bundle.into_iter().collect() } else { exact.into_iter().collect() };
        let role = match cats.first() { Some(&c) => crate::unity::role_for_category(c, ""), None => crate::unity::role_for(prefab, "") };
        (role.to_owned(), cats, entry)
    }

    /// One prefab as a preview session (meshes at their authored geometry).
    pub fn prefab_session(&self, prefab: &str, include_disabled: bool) -> Result<crate::session::OkSession, String> {
        self.prefab_session_fk(prefab, include_disabled, &[])
    }

    /// Transform tree, mesh nodes and lights of a prefab (recorded by `studio-nodes`; empty when not recorded).
    pub fn hierarchy(&self, prefab: &str) -> crate::pose::PrefabHierarchy { self.parsed.prefab_hierarchy(prefab) }
    /// Baked lightmaps of a prefab (recorded by `studio-nodes`).
    pub fn prefab_lightmaps(&self, prefab: &str) -> crate::unity::PrefabLightmaps { self.parsed.prefab_lightmaps(prefab) }
    pub fn prefab_lightmap_directions(&self, prefab: &str) -> crate::unity::PrefabLightmaps { self.parsed.prefab_lightmap_directions(prefab) }
    pub fn prefab_renderer_settings(&self, prefab: &str) -> Vec<(i32,i32,i32,bool)> { self.parsed.prefab_renderer_settings(prefab) }
    /// A map's SunLightInfo (recorded by `studio-nodes`).
    pub fn parsed_sun_light(&self, prefab: &str) -> crate::unity::PrefabSunLight { scene_times(self.parsed.prefab_sun_light(prefab)) }
    /// Whether `scene_times` moved this map's times by one (a KK-era map's day, evening, night as 0, 1, 2): a KStudio
    /// scene's sunLightType is that raw number (native Studio finds the info of that type), OK's is one more (U274).
    pub fn sun_times_shifted(&self, prefab: &str) -> bool {
        let mut kinds: Vec<i32> = self.parsed.prefab_sun_light(prefab).infos.iter().map(|i| i.kind).collect();
        kinds.sort_unstable();
        kinds == [0, 1, 2]
    }

    /// Bones a prefab's shown skinned meshes follow: what Studio item FK can turn.
    /// The enabled cameras of a prefab drawing into a RenderTexture (a Studio camera item), with their node's
    /// prefab-space pose as `ok_okmodel_node_world` gives it (Unity: metres, quaternion xyzw).
    pub fn render_cameras(&self, prefab: &str) -> Vec<serde_json::Value> {
        let h = self.hierarchy(prefab);
        self.parsed.prefab_render_textures(prefab).cameras.iter().filter(|c| c.enabled && c.active && c.target_key != 0).filter_map(|c| {
            let (pos, rot, _) = h.node_world(c.node as usize)?;
            Some(serde_json::json!({"key": c.target_key, "target": c.target, "width": c.width, "height": c.height, "pos": pos, "rot": rot,
                "fov": c.fov, "near": c.near, "far": c.far, "orthographic": c.orthographic, "ortho_size": c.ortho_size,
                "clear_flags": c.clear_flags, "background": c.background}))
        }).collect()
    }
    /// The prefab's realtime lights (a Studio map's lamps): every enabled Light on an active GameObject that is not baked
    /// into the lightmaps (m_Lightmapping 2) and is not the map's sun (SunLightInfo, lit separately); Unity prefab-space
    /// position and rotation, LightType (0 spot, 1 directional, 2 point), colour, intensity, range, spot angle, culling
    /// mask, shadow type and the times of day it shows at (`sun_mask`, 0: always).
    pub fn map_lights(&self, prefab: &str) -> Vec<serde_json::Value> {
        let h = self.hierarchy(prefab);
        let sun = scene_times(self.parsed.prefab_sun_light(prefab));
        let modes = self.parsed.prefab_light_modes(prefab);
        let cookies = self.parsed.prefab_light_cookies(prefab);
        let maps = self.parsed.prefab_light_cookie_maps(prefab);
        h.lights.iter().filter(|l| l.enabled && l.node != sun.light_node).filter_map(|l| {
            let mode = modes.iter().find(|m| m.node == l.node)?;
            if !mode.active || mode.lightmapping == 2 || l.intensity <= 0. { return None; }
            let (pos, rot, _) = h.node_world(l.node as usize)?;
            Some(serde_json::json!({"node": l.node, "name": h.nodes[l.node as usize].name, "kind": l.kind, "pos": pos, "rot": rot,
                "color": l.color, "intensity": l.intensity, "range": l.range, "spot_angle": l.spot_angle,
                "culling_mask": mode.culling_mask, "shadows": mode.shadows, "lightmapping": mode.lightmapping, "cookie": cookies.contains(&l.node), "times": sun_mask(&sun, &h, l.node),
                "cookie_map": maps.iter().any(|c| c.node == l.node), "cookie_size": maps.iter().find(|c| c.node == l.node).map(|c| c.size),
                "cookie_clamp": maps.iter().any(|c| c.node == l.node && c.clamp)}))
        }).collect()
    }
    /// A map lamp's cookie texture (PNG), when `map_lights` gives it a `cookie_map`.
    pub fn map_light_cookie(&self, prefab: &str, node: i32) -> Option<Vec<u8>> {
        self.parsed.prefab_light_cookie_maps(prefab).into_iter().find(|c| c.node == node).map(|c| c.png)
    }
    pub fn fk_bones(&self, prefab: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for m in self.prefab_meshes(prefab, false) {
            if m.weights.is_empty() { continue; }
            for n in &m.bone_names { if !out.contains(n) { out.push(n.clone()); } }
        }
        // Rigid meshes turn with the nodes above them (recorded hierarchy): every ancestor below the prefab root.
        let h = self.hierarchy(prefab);
        for (_, node) in &h.mesh_nodes {
            let mut i = *node;
            while i > 0 {
                let Some(n) = h.nodes.get(i as usize) else { break; };
                if !out.contains(&n.name) { out.push(n.name.clone()); }
                i = n.parent;
            }
        }
        out
    }

    /// `prefab_session` with item FK: the listed bones (name, local Unity Euler degrees) turned before the meshes are baked.
    pub fn prefab_session_fk(&self, prefab: &str, include_disabled: bool, fk: &[(String, [f32; 3])]) -> Result<crate::session::OkSession, String> {
        self.prefab_session_edited(prefab, include_disabled, fk, &ItemMaterialEdits::default())
    }

    /// `prefab_session_fk` with a scene's Material Editor shader and renderer edits.
    pub fn prefab_session_edited(&self, prefab: &str, include_disabled: bool, fk: &[(String, [f32; 3])], edits: &ItemMaterialEdits) -> Result<crate::session::OkSession, String> {
        let profile = std::env::var_os("OK_PROFILE").is_some();
        let t = std::time::Instant::now();
        let mut meshes = self.prefab_meshes(prefab, include_disabled);
        edits.apply_shaders(&mut meshes);
        crate::shader_states::complete(&self.lib, &mut meshes);
        // MDK uses Standard-style slot names, not the character shader's
        // _NormalMap. Older model memos keep these bindings but omit their PNGs.
        // Resolve through the library's named-texture records at session time.
        // Shaders the renderer draws with their own graph (AKKPreviewActor) take their named textures the same way.
        const STANDARD: &[&str] = &["_MainTex", "_BumpMap", "_ParallaxMap", "_MetallicGlossMap", "_EmissionMap"];
        const STYLIZED_WATER: &[&str] = &["_Normals", "_Shadermap"];
        const LUX_WATER: &[&str] = &["_BumpMap"];
        const GLASSES: &[&str] = &["_GlassRamp"];
        for mesh in &mut meshes {
            let Some(mat) = mesh.mat.as_ref() else { continue };
            let properties = if mat.shader == "Shader Forge/main_StandardMDK_studio" || mat.shader.starts_with("Standard") { STANDARD }
                else if mat.shader == "StylizedWater/Desktop" { STYLIZED_WATER }
                else if mat.shader.starts_with("Lux Water/") { LUX_WATER }
                else if matches!(mat.shader.to_ascii_lowercase().as_str(), "koikano/main_clothes_item_glasses" | "shader forge/toon_glasses_lod0") { GLASSES }
                else { continue };
            for &property in properties {
                let Some(name) = mat.slot(property) else { continue };
                if let Some(png) = self.parsed.texture_png_named(name) {
                    if property!="_MainTex" {mesh.shader_extra_textures.insert(property.into(), png);}
                    if let Some(s) = self.parsed.texture_sampling_named(name) {
                        // Policy 1 means generated encoded RenderTexture mips,
                        // not the source asset's authored mip count. Do not
                        // synthesize RT mips for static alpha-tested textures.
                        let mip = if property == "_GlassRamp" { s.mip_count } else { 0 };
                        mesh.runtime_textures.insert(property.into(), [s.filter, s.wrap_u, s.wrap_v, i32::from(s.srgb), mip]);
                    }
                }
            }
        }
        // Cube slots (StylizedWater `_Reflection`, ...) as cube atlases, for the graphs that sample them by direction.
        self.parsed.cube_slot_atlases(&mut meshes);
        // Unity sorts a renderer's blended submeshes as one object (the renderer's bounds' centre) and draws them in
        // submesh order (a night sky shell before the moon billboard of the same mesh): `_OKRendererGroup` (the
        // renderer, numbered within this prefab) and `_OKSubmesh` let the scene rank them so.
        let mut groups: std::collections::HashMap<i64, usize> = std::collections::HashMap::new();
        for mesh in &mut meshes {
            let Some(&renderer) = mesh.renderer_ids.first() else { continue };
            let next = groups.len();
            let group = *groups.entry(renderer).or_insert(next);
            if let Some(mat) = mesh.mat.as_mut() {
                mat.floats.insert("_OKRendererGroup".into(), group as f32);
                mat.floats.insert("_OKSubmesh".into(), mesh.submesh_index as f32);
            }
        }
        // Studio map times of day (SunLightInfo): what a time shows may be inactive in the prefab, so those meshes come in
        // too; every part under a time's list is marked with the times it shows at (mark_sun_visible).
        let sun = scene_times(self.parsed.prefab_sun_light(prefab));
        let renderers = self.parsed.prefab_renderer_settings(prefab);
        let renderer_visibility = self.parsed.prefab_renderer_visibility(prefab);
        let has_time_parts = sun.infos.iter().any(|i| !i.visible.is_empty());
        let has_shadow_only = renderers.iter().any(|r| r.1 == 3 && r.3);
        if !include_disabled && (has_time_parts || has_shadow_only || renderer_visibility.iter().any(|(_, v)| *v)) {
            let h = self.hierarchy(prefab);
            let have: BTreeSet<(i64, usize)> = meshes.iter().map(|m| (m.path_id, m.submesh_index)).collect();
            for m in self.prefab_meshes(prefab, true) {
                if have.contains(&(m.path_id, m.submesh_index)) { continue; }
                if h.mesh_nodes.iter().any(|(id, n)| *id == m.path_id &&
                    (renderer_visibility.iter().any(|(node, v)| node == n && *v) || sun_mask(&sun, &h, *n) != 0 || renderers.iter().any(|r| r.0 == *n && r.1 == 3 && r.3))) { meshes.push(m); }
            }
        }
        if profile { crate::profile::line(format!("ok-extract: PROFILE okmodel meshes {:.1}ms", t.elapsed().as_secs_f64() * 1000.0)); }
        if meshes.is_empty() { return Err(format!("prefab {prefab} has no meshes")); }
        // Rendered with the role the game gives the part (shader paths depend on it) and the textures the
        // game builds from the list entry.
        let t = std::time::Instant::now();
        let (role, _, entry) = self.prefab_list_entry(prefab);
        if profile { crate::profile::line(format!("ok-extract: PROFILE okmodel list entry {:.1}ms", t.elapsed().as_secs_f64() * 1000.0)); }
        let t = std::time::Instant::now();
        if let Some(entry) = &entry { crate::preview_list_item(&self.lib, entry, prefab, &mut meshes); }
        if profile { crate::profile::line(format!("ok-extract: PROFILE okmodel list item {:.1}ms", t.elapsed().as_secs_f64() * 1000.0)); }
        let t = std::time::Instant::now();
        let mut meshes: Vec<ExtractedMesh> = meshes.iter().map(|m| posed_static_fk_trs(m, fk, &edits.bone_trs)).collect();
        // Rigid meshes (MeshFilter) keep mesh-space vertices: place them at their GameObject in the prefab, through the
        // recorded hierarchy with the FK nodes turned (without a recorded hierarchy, at the recorded prefab matrix).
        let h = self.hierarchy(prefab);
        let worlds = h.worlds_with_trs(&|i| {
            let name = &h.nodes[i].name;
            let fk_rot = fk.iter().find(|(n, _)| *n == *name).map(|(_, e)| crate::pose::euler_deg_to_quat(*e));
            if let Some(bt) = edits.bone_trs.iter().find(|b| b.name == *name) {
                (bt.pos, fk_rot.or_else(|| bt.rot.map(crate::pose::euler_deg_to_quat)), bt.scale)
            } else {
                (None, fk_rot, None)
            }
        });
        let place = |m: &mut ExtractedMesh, w: &crate::pose::Mat4| {
            crate::pose::apply_mat(&mut m.positions, w);
            let mut r = *w;
            for row in &mut r { row[3] = 0.; }
            crate::pose::apply_mat(&mut m.normals, &r);
            for n in &mut m.normals { let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt(); if l > 1e-8 { *n = n.map(|v| v / l); } }
            m.rest_positions = m.positions.clone();
            m.rest_normals = m.normals.clone();
            m.prefab_local = None;
            // A mirrored node (negative scale, e.g. a map built with -1 on one axis) turns the triangles inside out: Unity
            // flips the culling for it, so reverse their winding, or the outside of a room is drawn and its inside culled.
            let det = w[0][0] * (w[1][1] * w[2][2] - w[1][2] * w[2][1]) - w[0][1] * (w[1][0] * w[2][2] - w[1][2] * w[2][0])
                + w[0][2] * (w[1][0] * w[2][1] - w[1][1] * w[2][0]);
            if det < 0. { for t in m.indices.chunks_exact_mut(3) { t.swap(1, 2); } }
        };
        // A Mesh drawn by several GameObjects becomes one part per instance (the extra ones named `<mesh>#<n>`, as
        // parts are told apart by name).
        let lightmaps = self.parsed.prefab_lightmaps(prefab);
        let render_textures = self.parsed.prefab_render_textures(prefab);
        let animated = self.parsed.prefab_animated_materials(prefab);
        let mark_renderer = |m: &mut ExtractedMesh, node: i32| {
            // A shadow-only or switched-off renderer whose material is in another bundle still has to carry its flags, or
            // it is drawn.
            if m.mat.is_none() && renderers.iter().any(|r| r.0 == node && (r.1 == 3 || !r.3)) { m.mat = Some(crate::unity::MeshMaterial::default()); }
            let renderer = renderers.iter().find(|r| r.0 == node);
            // A mesh on a node with no Renderer (a MeshFilter kept for a collider) is never drawn: the classroom's
            // `o_koi_map08_tkabe00/01` walls (a grey "Cube" box round the room) hid every window (U132).
            if renderer.is_none() && !renderers.is_empty() && !m.uses_skin_renderer() {
                let mat = m.mat.get_or_insert_with(crate::unity::MeshMaterial::default);
                mat.floats.insert("_OKRendererShadowMode".into(), 0.);
                mat.floats.insert("_OKRendererEnabled".into(), 0.);
            }
            if let (Some(mat), Some((_, casting, layer, enabled))) = (m.mat.as_mut(), renderer) {
                mat.floats.insert("_OKRendererShadowMode".into(), *casting as f32);
                mat.floats.insert("_OKRendererLayer".into(), *layer as f32);
                mat.floats.insert("_OKRendererEnabled".into(), u8::from(*enabled && renderer_visibility.iter().find(|(n, _)| *n == node).is_none_or(|(_, v)| *v)) as f32);
            }
            if let Some(n) = usize::try_from(node).ok().and_then(|i| h.nodes.get(i)) { if !m.renderer_names.contains(&n.name) { m.renderer_names.push(n.name.clone()); } edits.apply_renderer(m, &n.name); }
        };
        // One mesh drawn by several renderers keeps one renderer's material: Lux Water takes its node's (U169: the lighthouse's
        // four seas are one mesh, each time of day with its own material; the sea was the night's all day).
        let node_materials: BTreeMap<i32, crate::unity::MeshMaterial> = if meshes.iter().any(|m| m.mat.as_ref().is_some_and(|mat| mat.shader.starts_with("Lux Water/"))) {
            self.parsed.prefab_water_materials(prefab).into_iter().collect()
        } else { BTreeMap::new() };
        // The same for Standard (U173): map 50's Planes are one mesh, grass and sand.
        let standard_materials: BTreeMap<i32, crate::unity::MeshMaterial> = if meshes.iter().any(|m| m.mat.as_ref().is_some_and(|mat| mat.shader.starts_with("Standard"))) {
            self.parsed.prefab_standard_materials(prefab).into_iter().collect()
        } else { BTreeMap::new() };
        // Renderers with several materials: the one of this submesh (U273: map 54's parasol instances, orange or blue).
        let standard_lists: BTreeMap<i32, Vec<crate::unity::MeshMaterial>> = if standard_materials.is_empty() && !meshes.iter().any(|m| m.mat.as_ref().is_some_and(|mat| mat.shader.starts_with("Standard"))) { BTreeMap::new() }
            else { self.parsed.prefab_standard_material_lists(prefab).into_iter().collect() };
        let node_material = |m: &mut ExtractedMesh, node: i32| {
            let listed = standard_lists.get(&node).and_then(|l| l.get(m.submesh_index)).filter(|own| own.shader.starts_with("Standard"));
            if let Some(own) = standard_materials.get(&node).or(listed).filter(|own| m.mat.as_ref().is_some_and(|mat| mat.shader.starts_with("Standard") && mat.name != own.name)) {
                m.texture_name = own.slot("_MainTex").unwrap_or_default().to_owned();
                m.texture_png = own.slot("_MainTex").and_then(|name| self.parsed.texture_png_named(name));
                for slot in STANDARD_NODE_SLOTS {
                    m.shader_extra_textures.remove(*slot);
                    if let Some(png) = own.slot(slot).and_then(|name| self.parsed.texture_png_named(name)) { m.shader_extra_textures.insert((*slot).into(), png); }
                }
                m.mat = Some(own.clone());
                return;
            }
            let Some(own) = node_materials.get(&node) else { return };
            if let Some(png) = own.slot("_BumpMap").and_then(|name| self.parsed.texture_png_named(name)) { m.shader_extra_textures.insert("_BumpMap".into(), png); }
            m.mat = Some(own.clone());
        };
        let mut instances: Vec<ExtractedMesh> = Vec::new();
        for m in meshes.iter_mut().filter(|m| !m.uses_skin_renderer()) {
            let nodes: Vec<(i32, crate::pose::Mat4)> = h.mesh_nodes.iter().filter(|(id, _)| *id == m.path_id)
                .filter_map(|(_, n)| worlds.get(*n as usize).map(|w| (*n, *w))).collect();
            for (k, (node, w)) in nodes.iter().enumerate().skip(1) {
                let mut extra = m.clone();
                extra.name = format!("{}#{}", m.name, k + 1);
                node_material(&mut extra, *node);
                place(&mut extra, w);
                bake_lightmap(&mut extra, &lightmaps, *node);
                mark_render_texture(&mut extra, &render_textures, *node, &h, &worlds);
                apply_animated_materials(&mut extra, &animated, *node);
                mark_sun_visible(&mut extra, &sun, &h, *node);
                mark_renderer(&mut extra, *node);
                instances.push(extra);
            }
            if let Some((node, _)) = nodes.first() { node_material(m, *node); bake_lightmap(m, &lightmaps, *node); mark_render_texture(m, &render_textures, *node, &h, &worlds); apply_animated_materials(m, &animated, *node); mark_sun_visible(m, &sun, &h, *node); mark_renderer(m, *node); }
            let Some(w) = nodes.first().map(|(_, w)| *w).or(m.prefab_local) else { continue; };
            place(m, &w);
        }
        for m in meshes.iter_mut().filter(|m| m.uses_skin_renderer()) {
            if let Some((_, node)) = h.mesh_nodes.iter().find(|(id, _)| *id == m.path_id) { mark_renderer(m, *node); }
        }
        meshes.extend(instances);
        // Koikano/main_item_map (the lighthouse's rocks) has no program here: without light they kept one colour at every
        // time. Standard's Lambert takes the map's sun, lamps and ambient.
        for mat in meshes.iter_mut().filter_map(|m| m.mat.as_mut()).filter(|mat| mat.shader.eq_ignore_ascii_case("Koikano/main_item_map")) {
            mat.shader = "Standard".into();
            mat.floats.insert("_Glossiness".into(), 0.0);
            mat.floats.insert("_Metallic".into(), 0.0);
        }
        // Standard's detail albedo (keyword _DETAIL_MULX2): map 50's sand has no _MainTex, only this.
        // An empty _MainTex is white in Unity; the renderer draws a part without a texture with its default material.
        for m in meshes.iter_mut() {
            if m.texture_png.is_none() && m.mat.as_ref().is_some_and(|mat| mat.shader.starts_with("Standard")) { m.texture_png = crate::unity::solid_png([1.; 4], 1, 1); }
            let detail = m.mat.as_ref().filter(|mat| mat.shader.starts_with("Standard") && mat.keywords.iter().any(|k| k == "_DETAIL_MULX2"))
                .and_then(|mat| mat.slot("_DetailAlbedoMap")).and_then(|name| self.parsed.texture_png_named(name));
            if let Some(png) = detail { m.shader_extra_textures.insert("_DetailAlbedoMap".into(), png); }
            mark_clothes_item_colors(m);
        }
        // A LODGroup draws one level at a time; the parts of every level drawn at once stacked the lighthouse's plants
        // three deep (U149). Levels above 0 go where the mesh's LOD0 is in the prefab (Unity's `<name>_LOD<n>` naming).
        let lod = |name: &str| -> Option<(String, u32)> {
            let base = name.split('#').next().unwrap_or(name);
            let (stem, level) = base.rsplit_once("_LOD")?;
            Some((stem.to_owned(), level.parse().ok()?))
        };
        let has_lod0: BTreeSet<String> = meshes.iter().filter_map(|m| lod(&m.name)).filter(|(_, l)| *l == 0).map(|(s, _)| s).collect();
        meshes.retain(|m| lod(&m.name).is_none_or(|(stem, level)| level == 0 || !has_lod0.contains(&stem)));
        // Unity's SpeedTree shader clips its leaf cards at _Cutoff; drawn opaque, their atlas's clear texels showed as
        // white and dark sheets (U149). Its bark has opaque alpha, so the clip leaves it whole.
        for mat in meshes.iter_mut().filter_map(|m| m.mat.as_mut()) {
            if mat.shader.to_ascii_lowercase().starts_with("nature/speedtree") && !mat.keywords.iter().any(|k| k == "_ALPHATEST_ON") {
                mat.keywords.push("_ALPHATEST_ON".into());
            }
        }
        // The map's sun for each time of day (Unity Euler angle, colour, intensity) and its culling mask, on every part
        // (the renderer reads them from any part of the map).
        if !sun.infos.is_empty() {
            for mat in meshes.iter_mut().filter_map(|m| m.mat.as_mut()) {
                for i in &sun.infos {
                    mat.colors.insert(format!("_OKSun{}Color", i.kind), [i.color[0], i.color[1], i.color[2], i.intensity]);
                    mat.colors.insert(format!("_OKSun{}Angle", i.kind), [i.angle[0], i.angle[1], i.angle[2], 1.]);
                }
                mat.floats.insert("_OKSunCulling".into(), (sun.culling_mask & 0x00FF_FFFF) as f32);
                mat.floats.insert("_OKSunCullingLo".into(), (sun.culling_mask & 0xFFFF) as f32);
                mat.floats.insert("_OKSunCullingHi".into(), (sun.culling_mask >> 16) as f32);
                mat.floats.insert("_OKSunLightmapping".into(), sun.lightmapping as f32);
            }
        }
        // Each lightmap texture rides on the first part that uses it; the others name it by index (no copies).
        for (index, png) in lightmaps.textures.iter().enumerate() {
            if png.is_empty() { continue; }
            if let Some(m) = meshes.iter_mut().find(|m| m.mat.as_ref().and_then(|x| x.floats.get("_OKLightmapIndex")).is_some_and(|v| *v as usize == index)) {
                m.shader_extra_textures.insert("_OKLightmap".into(), png.clone());
            }
        }
        if !lightmaps.textures.is_empty() {
        for (index, png) in self.parsed.prefab_lightmap_directions(prefab).textures.iter().enumerate() {
            if png.is_empty() { continue; }
            if let Some(m) = meshes.iter_mut().find(|m| m.mat.as_ref().and_then(|x| x.floats.get("_OKLightmapIndex")).is_some_and(|v| *v as usize == index)) {
                m.shader_extra_textures.insert("_OKLightmapDirection".into(), png.clone());
            }
        }
        }
        // OK_MAP_WHITE=1 (diagnostic, as the native probe's OK_PROBE_WHITE): a lightmapped prefab's (a map's)
        // _MainTex and _Color white, so the picture shows the light its surfaces receive.
        if !lightmaps.textures.is_empty() && std::env::var("OK_MAP_WHITE").is_ok_and(|v| v == "1") {
            let mut white = Vec::new();
            image::RgbaImage::from_pixel(4, 4, image::Rgba([255; 4])).write_to(&mut std::io::Cursor::new(&mut white), image::ImageFormat::Png).ok();
            for m in meshes.iter_mut() {
                if m.texture_png.is_some() { m.texture_png = Some(white.clone()); }
                if let Some(c) = m.mat.as_mut().and_then(|mat| mat.colors.get_mut("_Color")) { *c = [1.0; 4]; }
            }
        }
        assign_reflection_probes(&mut meshes, &self.parsed.prefab_reflection_probes(prefab), &worlds);
        let parts = crate::preview_session_parts(&self.lib, &role, meshes, entry.as_ref())?;
        if profile { crate::profile::line(format!("ok-extract: PROFILE okmodel parts {:.1}ms", t.elapsed().as_secs_f64() * 1000.0)); }
        if parts.is_empty() { return Err(format!("prefab {prefab} has no shown meshes")); }
        Ok(crate::session::preview_session(&parts, &self.lib))
    }
}

/// `model-diff <lib> <id> <prefab> <card>`: each preview part against the part of the same name in the
/// card's session (role, material, textures; geometry arrays summarised) — what the preview lacks.
pub fn diff_cli(lib: &Path, which: &str, prefab: &str, card: &Path) -> Result<(), String> {
    let id = oklib::id_from_hex_pub(which).or_else(|| locate(Path::new(which)).ok().map(|x| x.1)).ok_or("model id or path required")?;
    let view = ModelView::open(lib, id)?;
    let preview = crate::session::preview_json(&view.prefab_session(prefab, false)?.to_preview_bytes()?)?;
    let parts = |v: &serde_json::Value| v["session"]["parts"].as_array().cloned().unwrap_or_default();
    let brief = |v: &serde_json::Value| {
        let mut v = v.clone();
        if let Some(o) = v.as_object_mut() {
            for (_, x) in o.iter_mut() {
                if x.as_array().is_some_and(|a| a.len() > 16) { *x = serde_json::json!(format!("array len {}", x.as_array().unwrap().len())); }
            }
        }
        v
    };
    let a = parts(&preview);
    if card.as_os_str() == "-" {
        for p in &a { println!("{}", serde_json::to_string_pretty(&brief(p)).unwrap()); }
        return Ok(());
    }
    let session = crate::session::open(lib, Some(card), 0)?;
    let b = parts(&crate::session::preview_json(&session.to_preview_bytes()?)?);
    for p in &a {
        let name = p["name"].as_str().unwrap_or("");
        let Some(q) = b.iter().find(|q| q["name"].as_str() == Some(name)) else { println!("{name}: not in the card session"); continue };
        // Geometry and texel arrays are summarised by length (the preview is posed differently by design).
        let mut out = Vec::new();
        oklib::diff_json_pub(&brief(p), &brief(q), String::new(), &mut out);
        println!("{name}: preview role {} / card role {}, {} difference(s)", p["role"], q["role"], out.len());
        for line in out.iter().take(80) { println!("  {line}"); }
    }
    Ok(())
}

/// A model shown on its own has no character skeleton: skinned meshes are posed with the prefab's own
/// renderer skeleton (as the game does before parenting the part) and kept static; unskinned or
/// unposable meshes keep their mesh-space vertices.
/// `posed_static` after turning the skinned mesh's bones by item FK (the bone's local rotation becomes the Euler).
pub(crate) fn posed_static_fk(mesh: &ExtractedMesh, fk: &[(String, [f32; 3])]) -> ExtractedMesh {
    posed_static_fk_trs(mesh, fk, &[])
}

pub(crate) fn posed_static_fk_trs(mesh: &ExtractedMesh, fk: &[(String, [f32; 3])], bone_trs: &[ItemBoneTrs]) -> ExtractedMesh {
    if (fk.is_empty() && bone_trs.is_empty()) || mesh.weights.is_empty() || mesh.smr_skel.is_none() { return posed_static(mesh); }
    let mut m = mesh.clone();
    if let Some(skel) = m.smr_skel.as_mut() {
        for tf in skel.tfs.values_mut() {
            if let Some(bt) = bone_trs.iter().find(|b| b.name == tf.name) {
                if let Some(p) = bt.pos { tf.pos = p; }
                if let Some(r) = bt.rot { tf.rot = crate::pose::euler_deg_to_quat(r); }
                if let Some(s) = bt.scale { tf.scale = s; }
            }
            if let Some((_, e)) = fk.iter().find(|(n, _)| *n == tf.name) { tf.rot = crate::pose::euler_deg_to_quat(*e); }
        }
        skel.rebuild_worlds();
    }
    posed_static(&m)
}

#[allow(dead_code)]
fn posed_static_fk_legacy(mesh: &ExtractedMesh, fk: &[(String, [f32; 3])]) -> ExtractedMesh {
    if fk.is_empty() || mesh.weights.is_empty() || mesh.smr_skel.is_none() { return posed_static(mesh); }
    let mut m = mesh.clone();
    if let Some(skel) = m.smr_skel.as_mut() {
        for tf in skel.tfs.values_mut() {
            if let Some((_, e)) = fk.iter().find(|(n, _)| *n == tf.name) { tf.rot = crate::pose::euler_deg_to_quat(*e); }
        }
        skel.rebuild_worlds();
    }
    posed_static(&m)
}

pub(crate) fn posed_static(mesh: &ExtractedMesh) -> ExtractedMesh {
    let mut m = mesh.clone();
    if !m.weights.is_empty() {
        if let Some(mut skel) = m.smr_skel.clone() {
            if !m.bone_names.is_empty() { skel.set_bone_order(&m.bone_names); }
            crate::skin_mesh_geometry(&mut m, &skel);
        }
    }
    m.rest_positions = m.positions.clone();
    m.rest_normals = m.normals.clone();
    m.weights.clear();
    m.bone_idx.clear();
    m.skel_kind = 0;
    m
}

/// `model-view <lib> <id|path> [prefab]`: contents (or one prefab's meshes) as JSON.
pub fn cli(lib: &Path, which: &str, prefab: Option<&str>) -> Result<(), String> {
    let id = oklib::id_from_hex_pub(which).or_else(|| locate(Path::new(which)).ok().map(|x| x.1)).ok_or("model id or path required")?;
    let view = ModelView::open(lib, id)?;
    match prefab {
        Some(p) if p.starts_with("shader:") => {
            for name in view.prefabs_with_shader(&p[7..]) { println!("{name}"); }
        }
        None => println!("{}", serde_json::to_string_pretty(&view.contents()).unwrap()),
        Some(p) if p.starts_with("nodes:") => {
            let h = view.hierarchy(&p[6..]);
            for (i, n) in h.nodes.iter().enumerate() { println!("{i}\t{}\tparent={}\tpos={:?}\trot={:?}\tscale={:?}", n.name, n.parent, n.pos, n.rot, n.scale); }
        }
        Some(p) if p.starts_with("session:") => {
            // The preview session's parts and their shader textures (what the renderer's own graphs get).
            for part in &view.prefab_session(&p[8..], false)?.parts {
                println!("{}\t{:?}", part.name, part.shader_textures.iter().map(|(k, v)| (k.clone(), v.len())).collect::<Vec<_>>());
            }
        }
        Some(p) if p.starts_with("cameras:") => {
            println!("cameras {}", serde_json::to_string(&view.render_cameras(&p[8..])).unwrap());
            println!("screens {:?}", view.parsed.prefab_render_textures(&p[8..]).shared);
        }
        Some(p) => for (index, m) in view.prefab_meshes(p, true).into_iter().enumerate() {
            // OK_MODEL_VIEW_PNG=<folder> (diagnostic): each mesh's main texture written there.
            if let (Some(dir), Some(png)) = (std::env::var_os("OK_MODEL_VIEW_PNG"), m.texture_png.as_ref()) {
                let _ = std::fs::write(Path::new(&dir).join(format!("{index:03}_{}.png", m.texture_name)), png);
            }
            let shown = posed_static(&m);
            let (lo, hi) = crate::pose::aabb(&shown.positions);
            println!("{}\tverts={} tris={} tex={} {:?} detail={} normal={} mat={:?} skel={} bounds=[{:.3},{:.3},{:.3}]..[{:.3},{:.3},{:.3}]", m.name, m.positions.len(), m.indices.len() / 3, m.texture_name,
                m.texture_png.as_ref().map(|v| v.len()), m.detail_mask_png.is_some(), m.normal_map_png.is_some(), m.mat.as_ref().map(|x| (&x.name, &x.shader, x.render_queue)),
                m.smr_skel.as_ref().map(|k| k.names.len()).unwrap_or(0), lo[0], lo[1], lo[2], hi[0], hi[1], hi[2]);
            if !m.vertex_colors.is_empty() {
                let n = m.vertex_colors.len() as f32;
                let avg = (0..4).map(|c| m.vertex_colors.iter().map(|v| v[c] as f32).sum::<f32>() / n).collect::<Vec<_>>();
                println!("  vertex colours {} avg rgba {:?}", m.vertex_colors.len(), avg);
            }
            for (label, uv) in [("uv0", &m.uvs), ("uv1", &m.uv2)] {
                if uv.is_empty() { continue; }
                let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
                for p in uv.iter() { for c in 0..2 { lo[c] = lo[c].min(p[c]); hi[c] = hi[c].max(p[c]); } }
                println!("  {label} [{:.3},{:.3}]..[{:.3},{:.3}]", lo[0], lo[1], hi[0], hi[1]);
            }
            if !m.uv2.is_empty() { println!("  uv0 == uv1: {}", m.uvs == m.uv2); }
            let zero = m.normals.iter().filter(|n| n[0] * n[0] + n[1] * n[1] + n[2] * n[2] < 0.25).count();
            println!("  normals {} (near zero {zero})", m.normals.len());
            if let Some(mat) = m.mat.as_ref() { println!("  colors {:?} floats {:?}", mat.colors, mat.floats.iter().filter(|(k, _)| !k.ends_with("_ST_x") && !k.ends_with("_ST_y") && !k.ends_with("_ST_z") && !k.ends_with("_ST_w")).collect::<Vec<_>>()); }
        },
    }
    Ok(())
}

#[cfg(test)]
mod studio_item_timing {
    #[test]
    #[ignore = "reads the OK base library and an OK card"]
    fn model_prefab_session_after_ok_card_is_fast() {
        let lib = std::path::PathBuf::from(crate::test_support::project_path!("Content/IndependentResources/base_v1"));
        std::env::set_var("OK_BASE_LIBRARY", &lib);
        let card = std::path::Path::new(crate::test_support::project_path!("Content/CharacterCards/CrowdAPNG/C002.png"));
        let t = std::time::Instant::now();
        let s = crate::session::open(&crate::oklib::root_for_card(std::path::Path::new(""), Some(card)), Some(card), 0).unwrap();
        eprintln!("TIMING card open {:.1}s parts={}", t.elapsed().as_secs_f64(), s.parts.len());
        let id = crate::oklib::id_from_hex_pub("447f3c180000000045cc17684f4b4331").unwrap();
        for round in 0..2 {
            let t = std::time::Instant::now();
            let n = super::with_library(&lib, || super::ModelView::open(&lib, id)?.prefab_session("p_cf_hair_b_01", false)).unwrap().parts.len();
            eprintln!("TIMING prefab session round {round} {:.1}s parts={n}", t.elapsed().as_secs_f64());
        }
    }
}

#[cfg(test)]
mod source_mesh_uvs {
    /// OK_SOURCE_BUNDLE=<game bundle> OK_SOURCE_PREFAB=<prefab>: the meshes' UVs decoded straight from the game's bundle
    /// (what the base library recorded for them comes from this decode) (diagnostic).
    #[test]
    #[ignore = "diagnostic: game bundle named by OK_SOURCE_BUNDLE"]
    fn print_source_mesh_uvs() {
        let (Ok(bundle), Ok(prefab)) = (std::env::var("OK_SOURCE_BUNDLE"), std::env::var("OK_SOURCE_PREFAB")) else { return };
        let parsed = crate::unity::parse_bundle_cached(std::fs::read(&bundle).unwrap());
        let (meshes, _) = parsed.meshes_for_maindata(&prefab);
        for m in &meshes {
            println!("mesh {} vertices {} uv {:?} uv2 {:?}", m.name, m.positions.len(), &m.uvs[..m.uvs.len().min(6)], &m.uv2[..m.uv2.len().min(4)]);
        }
        // OK_SOURCE_TEXTURES=<dir>: the bundle's textures as decoded (with OK_TEXDIAG, their formats on stderr).
        if let Ok(dir) = std::env::var("OK_SOURCE_TEXTURES") {
            let (_, textures) = crate::unity::meshes_and_textures_from_memory(std::fs::read(&bundle).unwrap());
            for (name, png) in &textures { std::fs::write(std::path::Path::new(&dir).join(format!("src_{name}.png")), png).unwrap(); }
        }
    }
}

#[cfg(test)]
mod item_texture_dump {
    /// OK_ITEM_MODEL=<id hex> OK_ITEM_PREFAB=<prefab> [OK_ITEM_OUT=<dir>]: each part's main texture and colour mask as PNG
    /// files, and its UV range (diagnostic).
    #[test]
    #[ignore = "diagnostic: OK base library item named by OK_ITEM_MODEL / OK_ITEM_PREFAB"]
    fn dump_item_textures() {
        let (Ok(model), Ok(prefab)) = (std::env::var("OK_ITEM_MODEL"), std::env::var("OK_ITEM_PREFAB")) else { return };
        let out = std::path::PathBuf::from(std::env::var("OK_ITEM_OUT").unwrap_or_else(|_| ".".into()));
        let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/base_v1");
        let id = crate::oklib::id_from_hex_pub(&model).unwrap();
        super::with_library(&lib, || {
            let session = super::ModelView::open(&lib, id)?.prefab_session(&prefab, false)?;
            for (i, p) in session.parts.iter().enumerate() {
                let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
                for uv in &p.uvs { for k in 0..2 { lo[k] = lo[k].min(uv[k]); hi[k] = hi[k].max(uv[k]); } }
                println!("part {i} {} shader {} uv {lo:?}..{hi:?} png {} mask {}", p.name,
                    p.source_material.as_ref().map_or("?", |m| m.shader.as_str()), p.png.as_ref().map_or(0, Vec::len),
                    p.item_draw.as_ref().and_then(|d| d.color_mask.as_ref()).map_or(0, Vec::len));
                // The highest and lowest vertices with their UVs (where on the textures the top and bottom of the item are).
                let mut order: Vec<usize> = (0..p.positions.len().min(p.uvs.len())).collect();
                order.sort_by(|a, b| p.positions[*b][1].total_cmp(&p.positions[*a][1]));
                for k in order.iter().take(3).chain(order.iter().rev().take(3)) { println!("  pos {:?} uv {:?}", p.positions[*k], p.uvs[*k]); }
                println!("  {} of {} vertices with u > 1; runtime textures {:?}", p.uvs.iter().filter(|uv| uv[0] > 1.0).count(), p.uvs.len(), p.runtime_textures);
                if let Some(m) = &p.source_material {
                    let mut floats: Vec<_> = m.floats.iter().collect(); floats.sort_by(|a, b| a.0.cmp(b.0));
                    let mut colors: Vec<_> = m.colors.iter().collect(); colors.sort_by(|a, b| a.0.cmp(b.0));
                    println!("  keywords {:?}\n  floats {:?}\n  colors {:?}", m.keywords, floats, colors);
                }
                println!("  uv2 {} uv3 {} uv4 {} first positions {:?} uvs {:?}", p.uv2.len(), p.uv3.len(), p.uv4.len(), &p.positions[..p.positions.len().min(4)], &p.uvs[..p.uvs.len().min(4)]);
                // OK_ITEM_BOX=x0,y0,z0,x1,y1,z1: the UV range of the vertices inside that box (which part of the texture a
                // wall or surface uses).
                if let Some(b) = std::env::var("OK_ITEM_BOX").ok().map(|s| s.split(',').filter_map(|v| v.parse::<f32>().ok()).collect::<Vec<_>>()).filter(|b| b.len() == 6) {
                    let (mut lo, mut hi, mut n) = ([f32::MAX; 2], [f32::MIN; 2], 0);
                    for &i in &p.indices {
                        let (q, uv) = (p.positions[i as usize], p.uvs[i as usize]);
                        if (0..3).all(|k| q[k] >= b[k] && q[k] <= b[k + 3]) { n += 1; for k in 0..2 { lo[k] = lo[k].min(uv[k]); hi[k] = hi[k].max(uv[k]); } }
                    }
                    println!("  box: {n} vertices, uv {lo:?}..{hi:?}");
                }
                // Facing: the first triangle's winding normal (Unity is left-handed: clockwise seen from the front) against
                // the vertex normal.
                if p.indices.len() >= 3 {
                    let [a, b, c] = [p.indices[0] as usize, p.indices[1] as usize, p.indices[2] as usize];
                    let (pa, pb, pc) = (p.positions[a], p.positions[b], p.positions[c]);
                    let (u, v) = ([pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]], [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]]);
                    let cross = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                    println!("  first triangle cross {cross:?} vertex normal {:?} indices {:?}", p.normals.get(a), &p.indices[..p.indices.len().min(6)]);
                    // Every triangle: winding normal with or against its vertex normal, and how many face +/- each axis.
                    let (mut with, mut against, mut axis) = (0, 0, [[0usize; 2]; 3]);
                    for t in p.indices.chunks_exact(3) {
                        let [a, b, c] = [t[0] as usize, t[1] as usize, t[2] as usize];
                        let (pa, pb, pc) = (p.positions[a], p.positions[b], p.positions[c]);
                        let (u, v) = ([pb[0] - pa[0], pb[1] - pa[1], pb[2] - pa[2]], [pc[0] - pa[0], pc[1] - pa[1], pc[2] - pa[2]]);
                        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                        let vn = p.normals.get(a).copied().unwrap_or([0.; 3]);
                        if n[0] * vn[0] + n[1] * vn[1] + n[2] * vn[2] >= 0. { with += 1 } else { against += 1 }
                        let k = (0..3).max_by(|x, y| n[*x].abs().total_cmp(&n[*y].abs())).unwrap();
                        axis[k][usize::from(n[k] < 0.)] += 1;
                    }
                    println!("  winding with vertex normals {with}, against {against}; facing +-x {:?} +-y {:?} +-z {:?}", axis[0], axis[1], axis[2]);
                }
                // Each also upside down (for trying the other row direction).
                let write = |name: String, png: &[u8]| {
                    std::fs::write(out.join(&name), png).unwrap();
                    if let Ok(image) = image::load_from_memory(png) { image.flipv().save(out.join(name.replace(".png", "_flipv.png"))).unwrap(); }
                };
                if let Some(png) = &p.png { write(format!("part{i}_main.png"), png); }
                if let Some(mask) = p.item_draw.as_ref().and_then(|d| d.color_mask.as_ref()) { write(format!("part{i}_mask.png"), mask); }
            }
            Ok::<(), String>(())
        }).unwrap();
    }
}

#[cfg(test)]
mod item_fk_tests {
    #[test]
    #[ignore = "OK base library: Studio item FK turns a skinned item's bone before baking"]
    fn item_fk_turns_the_mesh() {
        let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/base_v1");
        let id = crate::oklib::id_from_hex_pub("1496300600000000d8e3d4984f4b4331").unwrap();
        super::with_library(&lib, || {
            let view = super::ModelView::open(&lib, id)?;
            let prefab = "p_koi_syu_FK_00_00";
            let bones = view.fk_bones(prefab);
            println!("{} FK bones: {:?}", bones.len(), &bones[..bones.len().min(8)]);
            assert!(!bones.is_empty(), "the FK item's meshes follow bones");
            let positions = |fk: &[(String, [f32; 3])]| -> Vec<[f32; 3]> {
                view.prefab_meshes(prefab, false).iter().flat_map(|m| super::posed_static_fk(m, fk).positions).collect()
            };
            let rest = positions(&[]);
            let plain: Vec<[f32; 3]> = view.prefab_meshes(prefab, false).iter().flat_map(|m| super::posed_static(m).positions).collect();
            assert_eq!(rest, plain, "no FK bakes the prefab pose");
            let turned = positions(&[(bones[bones.len() / 2].clone(), [0., 0., 60.])]);
            let moved = rest.iter().zip(&turned).filter(|(a, b)| (0..3).any(|i| (a[i] - b[i]).abs() > 1e-4)).count();
            println!("turning {} by 60 deg moves {moved} of {} vertices", bones[bones.len() / 2], rest.len());
            assert!(moved > 0 && moved < rest.len());
            Ok::<(), String>(())
        }).unwrap();
    }
}

#[cfg(test)]
#[test]
#[ignore = "installed game and base library: settled map visibility source oracle"]
fn stage_1901_renderer_visibility_matches_source() {
    let lib = std::env::var_os("OK_TEST_LIBRARY").map(PathBuf::from).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/base_v1"));
    let source = crate::unity::parse_bundle_cached(std::fs::read(crate::test_support::game_path("abdata/studio/map/livestage_s.unity3d")).unwrap());
    let expected = source.prefab_renderer_visibility("Map");
    assert!(expected.iter().any(|(_, visible)| *visible));
    assert!(expected.iter().filter(|(_, visible)| !visible).count() >= 114);
    with_library(&lib, || {
        let model = ModelView::open(&lib, crate::oklib::id_from_hex_pub("6eb3180200000000fb5732f44f4b4331").unwrap())?;
        assert_eq!(model.parsed.prefab_renderer_visibility("Map"), expected);
        let session = model.prefab_session("Map", false)?;
        let beam_parts: Vec<_> = session.parts.iter().filter(|p| p.source_material.as_ref().is_some_and(|m| m.shader == "Custom/StandardDouble")).collect();
        let disabled_beams = beam_parts.iter().filter(|p| p.source_material.as_ref().unwrap().floats.get("_OKRendererEnabled") == Some(&0.)).count();
        assert!(disabled_beams >= 6, "inactive beam instances are hidden");
        assert!(disabled_beams < beam_parts.len(), "shared shader is not globally disabled");
        println!("beam material parts={} disabled={disabled_beams}", beam_parts.len());
        assert!(session.parts.iter().any(|p| p.source_material.as_ref().is_some_and(|m| m.floats.get("_OKRendererEnabled") == Some(&1.))));
        println!("visibility source MATCH instances={} white-beam-parts={}", expected.len(), beam_parts.len());
        Ok(())
    }).unwrap();
}

#[cfg(test)]
mod reflection_probe_choice {
    /// Each Standard part of a map prefab (OK_MAP_MODEL, OK_MAP_PREFAB default "Map"): its bounds centre (prefab space,
    /// Unity metres) and the reflection probe node it took, with that node's name (-1: the skybox/default reflection).
    /// Compared against the native `renderer_reflection` rows of `run_scene_visual_audit.lua`.
    #[test]
    #[ignore = "OK base library: which reflection probe each map part takes"]
    fn map_part_reflection_probes() {
        let lib = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Content/IndependentResources/base_v1");
        let model = std::env::var("OK_MAP_MODEL").expect("OK_MAP_MODEL");
        let prefab = std::env::var("OK_MAP_PREFAB").unwrap_or_else(|_| "Map".into());
        super::with_library(&lib, || {
            let view = super::ModelView::open(&lib, crate::oklib::id_from_hex_pub(&model).unwrap())?;
            let h = view.parsed.prefab_hierarchy(&prefab);
            let session = view.prefab_session(&prefab, false)?;
            // OK_LIGHTMAP_OUT=<dir>: each lightmap and direction PNG as the parts carry them (lightmap<i>.png / dir<i>.png).
            if let Ok(out) = std::env::var("OK_LIGHTMAP_OUT") {
                std::fs::create_dir_all(&out).unwrap();
                for p in &session.parts {
                    let Some(index) = p.source_material.as_ref().and_then(|m| m.floats.get("_OKLightmapIndex")) else { continue };
                    for (slot, file) in [("_OKLightmap", "lightmap"), ("_OKLightmapDirection", "dir")] {
                        if let Some(png) = p.shader_textures.get(slot) { std::fs::write(std::path::Path::new(&out).join(format!("{file}{}.png", *index as i32)), png).unwrap(); }
                    }
                }
            }
            for p in &session.parts {
                let Some(m) = p.source_material.as_ref().filter(|m| m.shader.starts_with("Standard")) else { continue };
                let Some(node) = m.floats.get("_OKReflectionNode").map(|v| *v as i32) else { continue };
                let (lo, hi) = p.positions.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), q|
                    ([lo[0].min(q[0]), lo[1].min(q[1]), lo[2].min(q[2])], [hi[0].max(q[0]), hi[1].max(q[1]), hi[2].max(q[2])]));
                let name = usize::try_from(node).ok().and_then(|n| h.nodes.get(n)).map(|n| n.name.as_str()).unwrap_or("");
                let lightmap = m.floats.get("_OKLightmapIndex").map(|v| *v as i32).unwrap_or(-1);
                println!("PART\t{}\t{:.4}\t{:.4}\t{:.4}\t{node}\t{name}\t{lightmap}", p.name, (lo[0] + hi[0]) / 2., (lo[1] + hi[1]) / 2., (lo[2] + hi[2]) / 2.);
            }
            Ok::<(), String>(())
        }).unwrap();
    }
}

#[cfg(test)]
mod material_edit_shader_tests {
    use super::ItemMaterialEdits;
    use crate::unity::{ExtractedMesh, MeshMaterial};

    fn studio_alpha_cube_mesh() -> ExtractedMesh {
        let mut mat = MeshMaterial::default();
        mat.name = "m_koi_stu_kihon01_02 (Instance)".into();
        mat.shader = "Shader Forge/main_item_studio_alpha".into();
        mat.render_queue = 4907;
        mat.floats.insert("_LightCancel".into(), 0.0);
        let mut mesh = ExtractedMesh::default();
        mesh.name = "acs_O_cube".into();
        mesh.mat = Some(mat);
        mesh
    }

    #[test]
    fn kkussitem_shader_edit_overrides_stale_alpha_queue_and_preserves_item_colors() {
        let mut meshes = vec![studio_alpha_cube_mesh()];
        let edits = ItemMaterialEdits {
            shaders: vec![("m_koi_stu_kihon01_02".into(), "KKUSSitem".into(), -1)],
            renderers: Vec::new(),
            light_cancel: Some(0.25),
            bone_trs: Vec::new(),
        };
        edits.apply_shaders(&mut meshes);
        let mat = meshes[0].mat.as_ref().unwrap();
        assert_eq!(mat.shader, "KKUSSitem");
        assert_eq!(mat.render_queue, 4907, "queue -1 keeps serialized queue");
        assert_eq!(mat.floats.get("_OKStudioItemColors"), Some(&1.0));
        assert_eq!(mat.floats.get("_LightCancel"), Some(&0.25));
        let (blend, unlit) = crate::blend_for_mesh("acc_slot00", &meshes[0]);
        assert_eq!((blend.as_str(), unlit), ("masked", false));
    }

    #[test]
    fn unsupported_or_empty_shader_edit_keeps_original_shader_and_updates_explicit_queue() {
        let mut meshes = vec![studio_alpha_cube_mesh()];
        let edits = ItemMaterialEdits {
            shaders: vec![
                ("m_koi_stu_kihon01_02".into(), "Custom/UnknownModShader".into(), 2450),
                ("m_koi_stu_kihon01_02".into(), "".into(), -1),
            ],
            renderers: Vec::new(),
            light_cancel: None,
            bone_trs: Vec::new(),
        };
        edits.apply_shaders(&mut meshes);
        let mat = meshes[0].mat.as_ref().unwrap();
        assert_eq!(mat.shader, "Shader Forge/main_item_studio_alpha");
        assert_eq!(mat.render_queue, 2450);
        let (blend, unlit) = crate::blend_for_mesh("acc_slot00", &meshes[0]);
        assert_eq!((blend.as_str(), unlit), ("translucent", true));
    }
}

